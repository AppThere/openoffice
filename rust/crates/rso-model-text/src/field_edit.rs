//! Text fields and document properties, as `SwXTextField` and `SfxDocumentProperties` offer
//! them: date and time, page number and count, and the fields that show a document property
//! (title, subject and the like).
//!
//! Page numbers and counts need the page layout to know their value. Until it exists, a page
//! number shows what the file last stored and a new one shows 1; a page count shows the page
//! count in the document's statistics.

use rso_model_core::Value;
use rso_model_core::xml::{Element, Node, XmlDocument};

use crate::edit::{Cursor, EditError, add_auto_style, bad};
use crate::model::{Block, Inline, TablePart, TextDocument};

/// The field services this module makes, by the last part of their UNO name
/// (`com.sun.star.text.textfield.DateTime`, `…textfield.docinfo.Title`).
const SERVICES: &[(&str, &str)] = &[
    ("DateTime", "text:date"),
    ("PageNumber", "text:page-number"),
    ("PageCount", "text:page-count"),
    ("docinfo.Title", "text:title"),
    ("docinfo.Subject", "text:subject"),
    ("docinfo.Description", "text:description"),
    ("docinfo.Keywords", "text:keywords"),
    ("Author", "text:author-name"),
];

/// Elements that are text fields, for the enumeration of a document's fields.
pub const FIELD_ELEMENTS: &[&str] = &[
    "text:date",
    "text:time",
    "text:page-number",
    "text:page-count",
    "text:page-continuation",
    "text:title",
    "text:subject",
    "text:description",
    "text:keywords",
    "text:author-name",
    "text:author-initials",
    "text:initial-creator",
    "text:creator",
    "text:creation-date",
    "text:creation-time",
    "text:modification-date",
    "text:modification-time",
    "text:print-date",
    "text:print-time",
    "text:printed-by",
    "text:editing-cycles",
    "text:editing-duration",
    "text:user-defined",
    "text:file-name",
    "text:template-name",
    "text:chapter",
    "text:sender-firstname",
    "text:sender-lastname",
    "text:word-count",
    "text:character-count",
    "text:paragraph-count",
    "text:table-count",
    "text:image-count",
    "text:object-count",
    "text:sequence",
    "text:variable-set",
    "text:variable-get",
    "text:variable-input",
    "text:user-field-get",
    "text:user-field-input",
    "text:expression",
    "text:text-input",
    "text:placeholder",
    "text:hidden-text",
    "text:hidden-paragraph",
    "text:conditional-text",
    "text:database-display",
    "text:database-name",
    "text:database-next",
    "text:database-row-number",
    "text:database-row-select",
    "text:reference-ref",
    "text:bookmark-ref",
    "text:sequence-ref",
    "text:note-ref",
    "text:script",
    "text:execute-macro",
    "text:dde-connection",
    "text:sheet-name",
    "text:measure",
    "text:table-formula",
];

/// Document properties kept in `meta.xml`, by their `XDocumentProperties` names.
const META_PROPERTIES: &[(&str, &str)] = &[
    ("Title", "dc:title"),
    ("Subject", "dc:subject"),
    ("Description", "dc:description"),
    ("Author", "meta:initial-creator"),
    ("ModifiedBy", "dc:creator"),
    ("Generator", "meta:generator"),
    ("Language", "dc:language"),
];

/// Fields that show a document property, and which one.
const DOCINFO_FIELDS: &[(&str, &str)] = &[
    ("text:title", "dc:title"),
    ("text:subject", "dc:subject"),
    ("text:description", "dc:description"),
    ("text:initial-creator", "meta:initial-creator"),
    ("text:creator", "dc:creator"),
];

// com.sun.star.style.NumberingType and ODF's style:num-format.
const NUM_FORMATS: &[(i64, &str)] = &[(0, "A"), (1, "a"), (2, "I"), (3, "i"), (4, "1"), (5, "")];
const PAGE_DESCRIPTOR: i64 = 9;

fn is_field(e: &Element) -> bool {
    FIELD_ELEMENTS.contains(&e.name.as_str())
}

fn walk_inlines<'a>(content: &'a [Inline], out: &mut Vec<&'a Element>) {
    for i in content {
        match i {
            Inline::Span(s) => walk_inlines(&s.content, out),
            Inline::Atom(e) if is_field(e) => out.push(e),
            _ => {}
        }
    }
}

fn walk_blocks<'a>(blocks: &'a [Block], out: &mut Vec<&'a Element>) {
    for b in blocks {
        match b {
            Block::Para(p) => walk_inlines(&p.content, out),
            Block::List(l) => l.items.iter().for_each(|i| walk_blocks(&i.blocks, out)),
            Block::Section(s) => walk_blocks(&s.blocks, out),
            Block::Table(t) => walk_parts(&t.parts, out),
            _ => {}
        }
    }
}

fn walk_parts<'a>(parts: &'a [TablePart], out: &mut Vec<&'a Element>) {
    for p in parts {
        match p {
            TablePart::Row(r) => r.cells().for_each(|c| walk_blocks(&c.blocks, out)),
            TablePart::Group { parts, .. } => walk_parts(parts, out),
            TablePart::Other(_) => {}
        }
    }
}

fn walk_inlines_mut(content: &mut [Inline], f: &mut dyn FnMut(&mut Element)) {
    for i in content {
        match i {
            Inline::Span(s) => walk_inlines_mut(&mut s.content, f),
            Inline::Atom(e) if is_field(e) => f(e),
            _ => {}
        }
    }
}

fn walk_blocks_mut(blocks: &mut [Block], f: &mut dyn FnMut(&mut Element)) {
    for b in blocks {
        match b {
            Block::Para(p) => walk_inlines_mut(&mut p.content, f),
            Block::List(l) => l.items.iter_mut().for_each(|i| walk_blocks_mut(&mut i.blocks, f)),
            Block::Section(s) => walk_blocks_mut(&mut s.blocks, f),
            Block::Table(t) => walk_parts_mut(&mut t.parts, f),
            _ => {}
        }
    }
}

fn walk_parts_mut(parts: &mut [TablePart], f: &mut dyn FnMut(&mut Element)) {
    for p in parts {
        match p {
            TablePart::Row(r) => r.cells_mut().for_each(|c| walk_blocks_mut(&mut c.blocks, f)),
            TablePart::Group { parts, .. } => walk_parts_mut(parts, f),
            TablePart::Other(_) => {}
        }
    }
}

/// The shown text of a field element.
fn shown(e: &Element) -> String {
    let mut s = String::new();
    fn collect(e: &Element, s: &mut String) {
        for c in &e.children {
            match c {
                Node::Text(t) => s.push_str(t),
                Node::Element(x) => collect(x, s),
                _ => {}
            }
        }
    }
    collect(e, &mut s);
    s
}

fn set_shown(e: &mut Element, text: &str) {
    e.children = vec![Node::Text(text.to_string())];
}

fn meta_office(meta: &mut XmlDocument) -> &mut Element {
    meta.root.child_or_insert("office:meta")
}

/// `com.sun.star.util.DateTime` as AOO has it (with hundredths of a second).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct DateTime {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hours: i64,
    pub minutes: i64,
    pub seconds: i64,
    pub hundredths: i64,
}

impl DateTime {
    /// The local date and time now.
    pub fn now() -> Self {
        let z = jiff::ZonedDateTime::now();
        Self {
            year: i64::from(z.year()),
            month: i64::from(z.month()),
            day: i64::from(z.day()),
            hours: i64::from(z.hour()),
            minutes: i64::from(z.minute()),
            seconds: i64::from(z.second()),
            hundredths: i64::from(z.subsec_nanosecond() / 10_000_000),
        }
    }

    pub fn to_value(self) -> Value {
        Value::record([
            ("HundredthSeconds", Value::Int(self.hundredths)),
            ("Seconds", Value::Int(self.seconds)),
            ("Minutes", Value::Int(self.minutes)),
            ("Hours", Value::Int(self.hours)),
            ("Day", Value::Int(self.day)),
            ("Month", Value::Int(self.month)),
            ("Year", Value::Int(self.year)),
        ])
    }

    pub fn from_value(v: &Value) -> Option<Self> {
        let f = |k: &str| v.field(k).and_then(Value::as_int).unwrap_or(0);
        v.field("Year")?;
        Some(Self {
            year: f("Year"),
            month: f("Month"),
            day: f("Day"),
            hours: f("Hours"),
            minutes: f("Minutes"),
            seconds: f("Seconds"),
            hundredths: f("HundredthSeconds"),
        })
    }

    /// ODF's `xsd:dateTime` form, as AOO writes it.
    pub fn to_iso(self) -> String {
        let mut s = format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hours, self.minutes, self.seconds
        );
        if self.hundredths != 0 {
            s.push_str(&format!(".{:02}", self.hundredths));
        }
        s
    }

    /// Reads `2012-08-22T05:30:00.25`, a bare date, or a `PT05H30M00S` duration (older time
    /// fields).
    pub fn parse(s: &str) -> Option<Self> {
        if let Some(rest) = s.strip_prefix("PT") {
            let mut out = Self::default();
            let mut num = String::new();
            for c in rest.chars() {
                match c {
                    'H' => out.hours = num.parse().ok()?,
                    'M' => out.minutes = num.parse().ok()?,
                    'S' => {
                        let (sec, frac) = num.split_once('.').unwrap_or((&num, ""));
                        out.seconds = sec.parse().ok()?;
                        out.hundredths = hundredths(frac);
                    }
                    _ => {
                        num.push(c);
                        continue;
                    }
                }
                num.clear();
            }
            return Some(out);
        }
        let (date, time) = s.split_once('T').unwrap_or((s, ""));
        let mut d = date.splitn(3, '-');
        let mut out = Self {
            year: d.next()?.parse().ok()?,
            month: d.next()?.parse().ok()?,
            day: d.next()?.parse().ok()?,
            ..Self::default()
        };
        if !time.is_empty() {
            let time = time.trim_end_matches('Z');
            let mut t = time.splitn(3, ':');
            out.hours = t.next()?.parse().ok()?;
            out.minutes = t.next().unwrap_or("0").parse().ok()?;
            let sec = t.next().unwrap_or("0");
            let (sec, frac) = sec.split_once('.').unwrap_or((sec, ""));
            out.seconds = sec.parse().ok()?;
            out.hundredths = hundredths(frac);
        }
        Some(out)
    }

    /// The date as Writer shows it with the default short date format of the English locale.
    fn date_text(self) -> String {
        format!(
            "{:02}/{:02}/{:02}",
            self.month,
            self.day,
            self.year.rem_euclid(100)
        )
    }

    /// The time as Writer shows it with its default time format.
    fn time_text(self) -> String {
        format!("{:02}:{:02}:{:02}", self.hours, self.minutes, self.seconds)
    }
}

fn hundredths(frac: &str) -> i64 {
    let mut digits: String = frac.chars().take(2).collect();
    while digits.len() < 2 {
        digits.push('0');
    }
    digits.parse().unwrap_or(0)
}

/// The data style a date or time field uses: Writer's default short date (`MM/DD/YY`) or
/// time (`HH:MM:SS`).
fn data_style(doc: &mut TextDocument, is_date: bool) -> String {
    let text = |t: &str| Element::new("number:text").with_text(t);
    let mut st = if is_date {
        Element::new("number:date-style").with_attr("number:automatic-order", "true")
    } else {
        Element::new("number:time-style")
    };
    let parts: Vec<Element> = if is_date {
        vec![
            Element::new("number:month").with_attr("number:style", "long"),
            text("/"),
            Element::new("number:day").with_attr("number:style", "long"),
            text("/"),
            Element::new("number:year"),
        ]
    } else {
        vec![
            Element::new("number:hours").with_attr("number:style", "long"),
            text(":"),
            Element::new("number:minutes").with_attr("number:style", "long"),
            text(":"),
            Element::new("number:seconds").with_attr("number:style", "long"),
        ]
    };
    st.children.extend(parts.into_iter().map(Node::Element));
    add_auto_style(doc, st, "N")
}

fn num_format(numbering_type: i64) -> Option<&'static str> {
    NUM_FORMATS
        .iter()
        .find(|(t, _)| *t == numbering_type)
        .map(|(_, f)| *f)
}

fn numbering_type(e: &Element) -> i64 {
    match e.attr("style:num-format") {
        None => PAGE_DESCRIPTOR,
        Some(f) => NUM_FORMATS.iter().find(|(_, x)| *x == f).map_or(4, |(t, _)| *t),
    }
}

/// A number written in a numbering type (arabic, roman, letters).
fn format_number(n: i64, numbering_type: i64) -> String {
    fn roman(mut n: i64) -> String {
        const R: &[(i64, &str)] = &[
            (1000, "M"),
            (900, "CM"),
            (500, "D"),
            (400, "CD"),
            (100, "C"),
            (90, "XC"),
            (50, "L"),
            (40, "XL"),
            (10, "X"),
            (9, "IX"),
            (5, "V"),
            (4, "IV"),
            (1, "I"),
        ];
        let mut s = String::new();
        for (v, r) in R {
            while n >= *v {
                s.push_str(r);
                n -= v;
            }
        }
        s
    }
    fn letters(n: i64) -> String {
        // Writer repeats the letter: A..Z, AA..ZZ, AAA..
        let n = n.max(1) - 1;
        let c = char::from(b'A' + u8::try_from(n % 26).unwrap_or(0));
        std::iter::repeat_n(c, usize::try_from(n / 26 + 1).unwrap_or(1)).collect()
    }
    match numbering_type {
        0 => letters(n),
        1 => letters(n).to_lowercase(),
        2 => roman(n),
        3 => roman(n).to_lowercase(),
        5 => String::new(),
        _ => n.to_string(),
    }
}

impl TextDocument {
    /// A document property (`Title`, `Subject`, `Description`, `Author`, …) from `meta.xml`.
    pub fn document_property(&self, name: &str) -> Result<String, EditError> {
        let (_, el) = META_PROPERTIES
            .iter()
            .find(|(n, _)| *n == name)
            .ok_or_else(|| EditError::UnknownProperty(name.into()))?;
        Ok(self
            .meta
            .as_ref()
            .and_then(|m| m.root.child("office:meta"))
            .and_then(|m| m.child(el))
            .map(shown)
            .unwrap_or_default())
    }

    /// Sets a document property, and updates the fields that show it, as Writer does.
    pub fn set_document_property(&mut self, name: &str, value: &str) -> Result<(), EditError> {
        let (_, el) = *META_PROPERTIES
            .iter()
            .find(|(n, _)| *n == name)
            .ok_or_else(|| EditError::UnknownProperty(name.into()))?;
        let meta = self.meta.get_or_insert_with(|| XmlDocument {
            root: Element::new("office:document-meta")
                .with_attr("xmlns:office", "urn:oasis:names:tc:opendocument:xmlns:office:1.0")
                .with_attr("xmlns:meta", "urn:oasis:names:tc:opendocument:xmlns:meta:1.0")
                .with_attr("xmlns:dc", "http://purl.org/dc/elements/1.1/")
                .with_attr("office:version", "1.2"),
            ..XmlDocument::default()
        });
        let office = meta_office(meta);
        if value.is_empty() {
            office
                .children
                .retain(|c| !matches!(c, Node::Element(e) if e.is(el)));
        } else {
            set_shown(office.child_or_insert(el), value);
        }
        self.refresh_docinfo_fields();
        Ok(())
    }

    /// Shows the current document properties in every field that shows one and isn't fixed.
    fn refresh_docinfo_fields(&mut self) {
        let props: Vec<(&str, String)> = DOCINFO_FIELDS
            .iter()
            .map(|(field, el)| {
                let v = self
                    .meta
                    .as_ref()
                    .and_then(|m| m.root.child("office:meta"))
                    .and_then(|m| m.child(el))
                    .map(shown)
                    .unwrap_or_default();
                (*field, v)
            })
            .collect();
        walk_blocks_mut(&mut self.body, &mut |e| {
            if e.attr("text:fixed") == Some("true") {
                return;
            }
            if let Some((_, v)) = props.iter().find(|(f, _)| e.is(f)) {
                set_shown(e, v);
            }
        });
    }

    /// The page count from the document's statistics, or 1.
    fn stored_page_count(&self) -> i64 {
        self.meta
            .as_ref()
            .and_then(|m| m.root.child("office:meta"))
            .and_then(|m| m.child("meta:document-statistic"))
            .and_then(|s| s.attr("meta:page-count"))
            .and_then(|v| v.parse().ok())
            .unwrap_or(1)
    }

    /// Makes a field of `service` with `props` set and inserts it at the cursor, replacing the
    /// selection when `absorb`, as `createInstance` and `insertTextContent` do.
    pub fn insert_field(
        &mut self,
        c: &mut Cursor,
        service: &str,
        props: &[(&str, Value)],
        absorb: bool,
    ) -> Result<(), EditError> {
        let (_, name) = SERVICES
            .iter()
            .find(|(s, _)| *s == service)
            .ok_or_else(|| EditError::UnknownProperty(service.into()))?;
        let get = |k: &str| props.iter().find(|(n, _)| *n == k).map(|(_, v)| v);
        let mut e = Element::new(*name);
        match *name {
            "text:date" => {
                let is_date = match get("IsDate") {
                    Some(v) => v.as_bool().ok_or_else(|| bad("IsDate", v))?,
                    None => true,
                };
                let when = match get("DateTimeValue") {
                    Some(v) => DateTime::from_value(v).ok_or_else(|| bad("DateTimeValue", v))?,
                    None => DateTime::now(),
                };
                let style = data_style(self, is_date);
                e = if is_date {
                    Element::new("text:date")
                        .with_attr("style:data-style-name", style)
                        .with_attr("text:date-value", when.to_iso())
                        .with_text(when.date_text())
                } else {
                    Element::new("text:time")
                        .with_attr("style:data-style-name", style)
                        .with_attr("text:time-value", when.to_iso())
                        .with_text(when.time_text())
                };
                if let Some(v) = get("IsFixed")
                    && v.as_bool().ok_or_else(|| bad("IsFixed", v))?
                {
                    e.set_attr("text:fixed", "true");
                }
            }
            "text:page-number" | "text:page-count" => {
                let nt = match get("NumberingType") {
                    Some(v) => v.as_int().ok_or_else(|| bad("NumberingType", v))?,
                    None => PAGE_DESCRIPTOR,
                };
                if let Some(f) = num_format(nt) {
                    e.set_attr("style:num-format", f);
                }
                if *name == "text:page-number" {
                    e.set_attr("text:select-page", "current");
                    e.children = vec![Node::Text(format_number(1, nt))];
                } else {
                    e.children = vec![Node::Text(format_number(self.stored_page_count(), nt))];
                }
            }
            _ => {
                if let Some((_, el)) = DOCINFO_FIELDS.iter().find(|(f, _)| f == name) {
                    let v = self.document_property(
                        META_PROPERTIES
                            .iter()
                            .find(|(_, m)| m == el)
                            .map_or("", |(p, _)| *p),
                    )?;
                    e.children = vec![Node::Text(v)];
                }
            }
        }
        self.insert_atom(c, e, absorb)
    }

    /// How many fields the document's text holds (`XTextFieldsSupplier::getTextFields`).
    pub fn field_count(&self) -> usize {
        self.fields().len()
    }

    fn fields(&self) -> Vec<&Element> {
        let mut out = Vec::new();
        walk_blocks(&self.body, &mut out);
        out
    }

    /// The ODF element name of field `i`, such as `text:page-count`.
    pub fn field_kind(&self, i: usize) -> Option<&str> {
        self.fields().get(i).map(|e| e.name.as_str())
    }

    /// A property of field `i`, as `SwXTextField::getPropertyValue` gives it.
    pub fn field_property(&self, i: usize, name: &str) -> Result<Value, EditError> {
        let e = *self.fields().get(i).ok_or(EditError::NoText)?;
        let unknown = || EditError::UnknownProperty(name.into());
        Ok(match (e.name.as_str(), name) {
            (_, "CurrentPresentation") => Value::Str(shown(e)),
            ("text:date" | "text:time", "IsDate") => Value::Bool(e.is("text:date")),
            ("text:date" | "text:time", "IsFixed") => Value::Bool(e.attr("text:fixed") == Some("true")),
            ("text:date" | "text:time", "DateTimeValue") => {
                let raw = e.attr("text:date-value").or_else(|| e.attr("text:time-value"));
                raw.and_then(DateTime::parse).unwrap_or_default().to_value()
            }
            ("text:page-number" | "text:page-count", "NumberingType") => Value::Int(numbering_type(e)),
            ("text:page-number", "Offset") => Value::Int(
                e.attr("text:page-adjust")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0),
            ),
            (n, "Content") if DOCINFO_FIELDS.iter().any(|(f, _)| *f == n) => Value::Str(shown(e)),
            (n, "IsFixed") if DOCINFO_FIELDS.iter().any(|(f, _)| *f == n) => {
                Value::Bool(e.attr("text:fixed") == Some("true"))
            }
            _ => return Err(unknown()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_times_read_and_write() {
        let d = DateTime::parse("2012-08-22T08:57:32.25").unwrap();
        assert_eq!((d.year, d.month, d.day), (2012, 8, 22));
        assert_eq!((d.hours, d.minutes, d.seconds, d.hundredths), (8, 57, 32, 25));
        assert_eq!(d.to_iso(), "2012-08-22T08:57:32.25");
        let t = DateTime::parse("PT05H30M07S").unwrap();
        assert_eq!((t.hours, t.minutes, t.seconds), (5, 30, 7));
        assert_eq!(DateTime::from_value(&d.to_value()), Some(d));
    }

    #[test]
    fn numbers_in_each_numbering_type() {
        assert_eq!(format_number(3, 4), "3");
        assert_eq!(format_number(14, 2), "XIV");
        assert_eq!(format_number(4, 3), "iv");
        assert_eq!(format_number(28, 0), "BB");
        assert_eq!(format_number(2, 1), "b");
    }
}
