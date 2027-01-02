//! One cell: its value, formula, displayed text, note and style.
//!
//! A cell keeps the attributes and children it was read with, so nothing in it is lost when it is
//! written back; the methods here read and change the ones AOO's model knows. Ported in spirit
//! from `main/sc/source/core/data/cell.cxx` and `main/sc/source/filter/xml/xmlcelli.cxx`.

use rso_model_core::{Element, Node};

/// What a cell holds, typed as ODF's `office:value-type` types it.
#[derive(Clone, Debug, PartialEq)]
pub enum CellValue {
    /// No value: an empty cell, or a formula with no stored result.
    Empty,
    Float(f64),
    Percent(f64),
    Currency {
        value: f64,
        currency: Option<String>,
    },
    /// `office:date-value`, as written (`2026-12-31` or `2026-12-31T08:30:00`).
    Date(String),
    /// `office:time-value`, as written (`PT08H30M00S`).
    Time(String),
    Bool(bool),
    /// A string cell: its text, from `office:string-value` or its paragraphs.
    Text(String),
}

impl CellValue {
    /// The number behind a numeric value (floats, percentages, currencies and booleans).
    pub fn number(&self) -> Option<f64> {
        match self {
            CellValue::Float(v) | CellValue::Percent(v) | CellValue::Currency { value: v, .. } => Some(*v),
            CellValue::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            CellValue::Date(d) => date_serial(d),
            CellValue::Time(t) => duration_days(t),
            _ => None,
        }
    }
}

/// Days from 1899-12-30, AOO's default null date, to a date or date and time
/// (`2026-12-31`, `2026-12-31T08:30:00`), as Calc stores it. `ScDocument::GetFormatTable`'s
/// null date can differ per document (`table:null-date`); this uses the default.
pub fn date_serial(s: &str) -> Option<f64> {
    let s = s.trim();
    let (date, time) = match s.split_once('T') {
        Some((d, t)) => (d, Some(t)),
        None => (s, None),
    };
    let neg = date.starts_with('-');
    let mut parts = date.trim_start_matches('-').splitn(3, '-');
    let mut y: i64 = parts.next()?.parse().ok()?;
    if neg {
        y = -y;
    }
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    let days = days_from_civil(y, m, d) - days_from_civil(1899, 12, 30);
    let mut v = days as f64;
    if let Some(t) = time {
        // As `SvXMLUnitConverter::convertDateTime` reads it: whole hours, minutes and seconds,
        // and the fraction of a second cut to hundredths, added in that order.
        let t = t.trim_end_matches('Z');
        let (hms, frac) = match t.find(['.', ',']) {
            Some(i) => (&t[..i], &t[i + 1..]),
            None => (t, ""),
        };
        let mut it = hms.split(':');
        let h: f64 = it.next()?.parse().ok()?;
        let mi: f64 = it.next().unwrap_or("0").parse().ok()?;
        let se: f64 = it.next().unwrap_or("0").parse().ok()?;
        let hundredths = format!("0.{frac}")
            .parse::<f64>()
            .map_or(0.0, |f| (f * 100.0).trunc());
        v += h / 24.0;
        v += mi / (24.0 * 60.0);
        v += se / (24.0 * 60.0 * 60.0);
        v += hundredths / (24.0 * 60.0 * 60.0 * 100.0);
    }
    Some(v)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// An ISO 8601 duration (`PT08H30M00S`, `-P1DT2H`) in days, as a time cell stores it.
pub fn duration_days(s: &str) -> Option<f64> {
    let s = s.trim();
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let s = s.strip_prefix('P')?;
    let mut secs = 0.0;
    let mut num = String::new();
    let mut in_time = false;
    for c in s.chars() {
        match c {
            'T' => in_time = true,
            '0'..='9' | '.' | ',' => num.push(if c == ',' { '.' } else { c }),
            _ => {
                let v: f64 = num.parse().ok()?;
                num.clear();
                secs += v * match (c, in_time) {
                    ('Y', false) => 365.0 * 86400.0,
                    ('M', false) => 30.0 * 86400.0,
                    ('W', false) => 7.0 * 86400.0,
                    ('D', false) => 86400.0,
                    ('H', true) => 3600.0,
                    ('M', true) => 60.0,
                    ('S', true) => 1.0,
                    _ => return None,
                };
            }
        }
    }
    let days = secs / 86400.0;
    Some(if neg { -days } else { days })
}

/// The attributes that hold a cell's value; they are replaced together when the value changes.
const VALUE_ATTRS: &[&str] = &[
    "office:value-type",
    "calcext:value-type",
    "office:value",
    "office:currency",
    "office:date-value",
    "office:time-value",
    "office:boolean-value",
    "office:string-value",
];

/// One cell. `attrs` are the cell element's attributes in their original order, without
/// `table:number-columns-repeated` (the row keeps repeat counts).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cell {
    /// A `table:covered-table-cell`: hidden under a merged cell.
    pub covered: bool,
    pub attrs: Vec<(String, String)>,
    /// The cell's children other than its note: paragraphs, and anything else it held.
    pub content: Vec<Node>,
    /// The cell's note, `office:annotation`.
    pub annotation: Option<Element>,
}

impl Cell {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    pub fn set_attr(&mut self, name: &str, value: impl Into<String>) {
        let value = value.into();
        match self.attrs.iter_mut().find(|(k, _)| k == name) {
            Some(slot) => slot.1 = value,
            None => self.attrs.push((name.to_string(), value)),
        }
    }

    pub fn remove_attr(&mut self, name: &str) -> Option<String> {
        let i = self.attrs.iter().position(|(k, _)| k == name)?;
        Some(self.attrs.remove(i).1)
    }

    /// Whether the cell holds nothing: no value, formula, text or note. Its style doesn't count.
    pub fn is_blank(&self) -> bool {
        self.annotation.is_none()
            && self.formula().is_none()
            && self.attr("office:value-type").is_none()
            && self
                .content
                .iter()
                .all(|n| matches!(n, Node::Text(t) if t.trim().is_empty()))
    }

    /// Whether the cell is blank and has no attributes at all, so it can merge with its
    /// neighbours into one repeated run.
    pub fn is_bare(&self) -> bool {
        !self.covered && self.attrs.is_empty() && self.is_blank()
    }

    /// The cell's style, `table:style-name`.
    pub fn style(&self) -> Option<&str> {
        self.attr("table:style-name")
    }

    pub fn set_style(&mut self, name: Option<&str>) {
        match name {
            Some(n) => self.set_attr("table:style-name", n),
            None => {
                self.remove_attr("table:style-name");
            }
        }
    }

    /// The formula as stored in the file, with its namespace prefix (`of:=SUM([.A1:.A3])`).
    pub fn formula(&self) -> Option<&str> {
        self.attr("table:formula")
    }

    /// How many columns and rows a merged cell spans (1, 1 for a normal cell).
    pub fn spans(&self) -> (u32, u32) {
        let n = |a: &str| {
            self.attr(a)
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(1u32)
                .max(1)
        };
        (n("table:number-columns-spanned"), n("table:number-rows-spanned"))
    }

    pub fn set_spans(&mut self, cols: u32, rows: u32) {
        if cols > 1 || rows > 1 {
            self.set_attr("table:number-columns-spanned", cols.to_string());
            self.set_attr("table:number-rows-spanned", rows.to_string());
        } else {
            self.remove_attr("table:number-columns-spanned");
            self.remove_attr("table:number-rows-spanned");
        }
    }

    /// The value, read from the `office:*` value attributes. A string cell's value is its
    /// `office:string-value`, or else its text.
    pub fn value(&self) -> CellValue {
        let num = |a: &str| self.attr(a).and_then(|v| v.trim().parse::<f64>().ok());
        match self.attr("office:value-type") {
            Some("float") => num("office:value").map_or(CellValue::Empty, CellValue::Float),
            Some("percentage") => num("office:value").map_or(CellValue::Empty, CellValue::Percent),
            Some("currency") => num("office:value").map_or(CellValue::Empty, |value| CellValue::Currency {
                value,
                currency: self.attr("office:currency").map(str::to_string),
            }),
            Some("date") => self
                .attr("office:date-value")
                .map_or(CellValue::Empty, |d| CellValue::Date(d.trim().to_string())),
            Some("time") => self
                .attr("office:time-value")
                .map_or(CellValue::Empty, |d| CellValue::Time(d.trim().to_string())),
            Some("boolean") => match self.attr("office:boolean-value").map(str::trim) {
                Some("true") => CellValue::Bool(true),
                Some("false") => CellValue::Bool(false),
                _ => CellValue::Empty,
            },
            Some("string") => CellValue::Text(
                self.attr("office:string-value")
                    .map(str::to_string)
                    .unwrap_or_else(|| self.text()),
            ),
            _ => CellValue::Empty,
        }
    }

    fn clear_value_attrs(&mut self) {
        self.attrs.retain(|(k, _)| !VALUE_ATTRS.contains(&k.as_str()));
    }

    /// Makes the cell a number with `text` as its displayed text, dropping any formula.
    pub fn set_number(&mut self, value: f64, text: &str) {
        self.remove_attr("table:formula");
        self.clear_value_attrs();
        self.set_attr("office:value-type", "float");
        self.set_attr("office:value", format_double(value));
        self.set_text_content(text);
    }

    /// Makes the cell a string, dropping any formula.
    pub fn set_string(&mut self, text: &str) {
        self.remove_attr("table:formula");
        self.clear_value_attrs();
        if text.is_empty() {
            self.content.retain(|n| !is_paragraph(n));
            return;
        }
        self.set_attr("office:value-type", "string");
        self.set_text_content(text);
    }

    /// Sets a formula as ODF writes it (`of:=…`). With no result yet the cell has no value, and
    /// an office reading the file calculates it.
    pub fn set_formula(&mut self, odf: &str) {
        self.clear_value_attrs();
        self.content.retain(|n| !is_paragraph(n));
        self.set_attr("table:formula", odf);
    }

    /// Stores a formula's result as a number with its displayed text.
    pub fn set_formula_result(&mut self, value: f64, text: &str) {
        self.clear_value_attrs();
        self.set_attr("office:value-type", "float");
        self.set_attr("office:value", format_double(value));
        self.set_text_content(text);
    }

    /// The drawing objects anchored to the cell: `draw:*` and `dr3d:*` elements in its content.
    pub fn shapes(&self) -> impl Iterator<Item = &Element> {
        self.content.iter().filter_map(|n| match n {
            Node::Element(e) if is_shape(e) => Some(e),
            _ => None,
        })
    }

    /// Removes the drawing objects anchored to the cell.
    pub fn clear_shapes(&mut self) {
        self.content
            .retain(|n| !matches!(n, Node::Element(e) if is_shape(e)));
    }

    /// Removes value, formula and text, keeping the note and style.
    pub fn clear_content(&mut self) {
        self.remove_attr("table:formula");
        self.clear_value_attrs();
        self.content.retain(|n| !is_paragraph(n));
    }

    /// Replaces the cell's paragraphs with `text`, one paragraph per line.
    pub fn set_text_content(&mut self, text: &str) {
        let rest: Vec<Node> = self.content.drain(..).filter(|n| !is_paragraph(n)).collect();
        self.content = text.split('\n').map(|l| Node::Element(paragraph(l))).collect();
        self.content.extend(rest);
    }

    /// The displayed text: each paragraph's text, lines joined with `\n`, as AOO's
    /// `XCell::getString` gives it.
    pub fn text(&self) -> String {
        paragraphs_text(&self.content)
    }

    /// The note's text, if the cell has one.
    pub fn annotation_text(&self) -> Option<String> {
        self.annotation.as_ref().map(|a| paragraphs_text(&a.children))
    }

    /// Whether the note shows all the time (`office:display="true"`).
    pub fn annotation_shown(&self) -> bool {
        self.annotation
            .as_ref()
            .and_then(|a| a.attr("office:display"))
            .is_some_and(|v| v.trim() == "true")
    }

    /// Gives the cell a note with `text`, keeping the author and date of one it already has.
    pub fn set_annotation(&mut self, text: &str) {
        let shown = self.annotation_shown();
        let mut a = self
            .annotation
            .take()
            .unwrap_or_else(|| Element::new("office:annotation"));
        a.children.retain(|n| !is_paragraph(n));
        a.children
            .extend(text.split('\n').map(|l| Node::Element(paragraph(l))));
        if shown {
            a.set_attr("office:display", "true");
        }
        self.annotation = Some(a);
    }

    pub fn set_annotation_shown(&mut self, shown: bool) {
        if let Some(a) = &mut self.annotation {
            if shown {
                a.set_attr("office:display", "true");
            } else {
                a.remove_attr("office:display");
            }
        }
    }
}

fn is_paragraph(n: &Node) -> bool {
    matches!(n, Node::Element(e) if e.name == "text:p" || e.name == "text:h" || e.name == "text:list")
}

/// A `text:p` holding `line`, with runs of spaces and tabs written as `text:s` and `text:tab` so
/// they survive ODF's whitespace rules.
pub fn paragraph(line: &str) -> Element {
    let mut p = Element::new("text:p");
    let mut run = String::new();
    let mut chars = line.chars().peekable();
    let mut at_start = true;
    while let Some(c) = chars.next() {
        match c {
            '\t' => {
                flush(&mut p, &mut run);
                p.children.push(Node::Element(Element::new("text:tab")));
                at_start = false;
            }
            ' ' => {
                let mut n = 1usize;
                while chars.peek() == Some(&' ') {
                    chars.next();
                    n += 1;
                }
                // One space between words stays text; a leading space, or more than one, needs
                // text:s for all but the first of a run in the middle.
                let trailing = chars.peek().is_none();
                if at_start || trailing {
                    flush(&mut p, &mut run);
                    let mut s = Element::new("text:s");
                    if n > 1 {
                        s.set_attr("text:c", n.to_string());
                    }
                    p.children.push(Node::Element(s));
                } else {
                    run.push(' ');
                    if n > 1 {
                        flush(&mut p, &mut run);
                        let mut s = Element::new("text:s");
                        if n > 2 {
                            s.set_attr("text:c", (n - 1).to_string());
                        }
                        p.children.push(Node::Element(s));
                    }
                }
                at_start = false;
            }
            c => {
                run.push(c);
                at_start = false;
            }
        }
    }
    flush(&mut p, &mut run);
    p
}

fn flush(p: &mut Element, run: &mut String) {
    if !run.is_empty() {
        p.children.push(Node::Text(std::mem::take(run)));
    }
}

/// The text of the paragraphs among `nodes`, joined with `\n`.
pub fn paragraphs_text(nodes: &[Node]) -> String {
    let mut lines = Vec::new();
    for n in nodes {
        if let Node::Element(e) = n {
            match e.name.as_str() {
                "text:p" | "text:h" => {
                    let mut s = String::new();
                    let mut prev_space = true;
                    inline_text(&e.children, &mut s, &mut prev_space);
                    lines.push(s);
                }
                "text:list" => {
                    for item in e.elements() {
                        let t = paragraphs_text(&item.children);
                        if !t.is_empty() {
                            lines.push(t);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    lines.join("\n")
}

fn inline_text(nodes: &[Node], out: &mut String, prev_space: &mut bool) {
    for n in nodes {
        match n {
            Node::Text(t) => {
                for c in t.chars() {
                    if matches!(c, ' ' | '\t' | '\n' | '\r') {
                        if !*prev_space {
                            out.push(' ');
                            *prev_space = true;
                        }
                    } else {
                        out.push(c);
                        *prev_space = false;
                    }
                }
            }
            Node::Element(e) => match e.name.as_str() {
                "text:s" => {
                    let n = e
                        .attr("text:c")
                        .and_then(|c| c.trim().parse().ok())
                        .unwrap_or(1usize);
                    out.push_str(&" ".repeat(n.max(1)));
                    *prev_space = false;
                }
                "text:tab" => {
                    out.push('\t');
                    *prev_space = false;
                }
                "text:line-break" => {
                    out.push('\n');
                    *prev_space = true;
                }
                // Notes' and ruby's hidden parts aren't displayed text.
                "text:note" | "office:annotation" | "text:ruby-text" | "text:bookmark-ref" => {
                    if e.name == "text:bookmark-ref" {
                        inline_text(&e.children, out, prev_space);
                    }
                }
                _ => inline_text(&e.children, out, prev_space),
            },
            _ => {}
        }
    }
}

/// A double as AOO writes `office:value`: the shortest text that reads back as the same number.
pub fn format_double(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    if v.fract() == 0.0 && v.abs() < 1e15 {
        return format!("{}", v as i64);
    }
    let s = format!("{v}");
    if s.contains('e') || s.len() <= 24 {
        s
    } else {
        format!("{v:e}")
    }
}

fn is_shape(e: &Element) -> bool {
    e.name.starts_with("draw:") || e.name.starts_with("dr3d:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_times_as_numbers() {
        assert_eq!(date_serial("1899-12-30"), Some(0.0));
        assert_eq!(date_serial("2008-01-01"), Some(39448.0));
        assert_eq!(date_serial("2008-01-01T12:00:00"), Some(39448.5));
        assert_eq!(duration_days("PT12H00M00S"), Some(0.5));
        assert_eq!(duration_days("PT36H"), Some(1.5));
    }

    #[test]
    fn spaces_survive_a_round_trip() {
        for line in ["a  b", " lead", "trail ", "a\tb", "x   y z", "  "] {
            let p = paragraph(line);
            assert_eq!(paragraphs_text(&[Node::Element(p)]), line, "{line:?}");
        }
    }

    #[test]
    fn values_by_type() {
        let mut c = Cell::default();
        c.set_number(13.42, "13.42");
        assert_eq!(c.value(), CellValue::Float(13.42));
        assert_eq!(c.text(), "13.42");
        c.set_string("two\nlines");
        assert_eq!(c.value(), CellValue::Text("two\nlines".into()));
        c.set_formula("of:=1+1");
        assert_eq!(c.value(), CellValue::Empty);
        assert_eq!(c.formula(), Some("of:=1+1"));
        assert!(!c.is_blank());
        c.clear_content();
        assert!(c.is_blank());
    }

    #[test]
    fn doubles() {
        assert_eq!(format_double(12.0), "12");
        assert_eq!(format_double(-0.2343123), "-0.2343123");
        assert_eq!(format_double(0.1 + 0.2), "0.30000000000000004");
    }
}
