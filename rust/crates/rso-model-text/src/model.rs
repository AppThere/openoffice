//! The Writer document tree: blocks (paragraphs, lists, tables, sections) holding inline content.
//!
//! The tree is shaped like ODF's own `office:text` so a document saves back the way it came:
//! every element and attribute the model doesn't interpret stays on the node, and anything it
//! doesn't know at all is kept whole as an [`Element`].

use rso_model_core::{Element, XmlDocument};

/// Attributes in file order.
pub type Attrs = Vec<(String, String)>;

/// Looks up one attribute.
pub fn attr<'a>(attrs: &'a Attrs, name: &str) -> Option<&'a str> {
    attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

/// Sets one attribute, keeping its place if it was already there.
pub fn set_attr(attrs: &mut Attrs, name: &str, value: impl Into<String>) {
    let value = value.into();
    match attrs.iter_mut().find(|(k, _)| k == name) {
        Some(slot) => slot.1 = value,
        None => attrs.push((name.to_string(), value)),
    }
}

/// Removes one attribute.
pub fn remove_attr(attrs: &mut Attrs, name: &str) -> Option<String> {
    let i = attrs.iter().position(|(k, _)| k == name)?;
    Some(attrs.remove(i).1)
}

/// A Writer text document.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextDocument {
    /// The body: what `office:text` holds.
    pub body: Vec<Block>,
    /// `content.xml` with the body taken out (its `office:text` element is kept, empty, with its
    /// attributes). Holds automatic styles, font declarations and scripts.
    pub content: XmlDocument,
    /// `styles.xml`: named styles, page layouts, master pages and their automatic styles.
    pub styles: XmlDocument,
    /// `meta.xml`: the document's properties (title, subject, author, dates, statistics), when
    /// the file has one.
    pub meta: Option<XmlDocument>,
}

/// Something that stands on its own line in the text flow.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Para(Paragraph),
    List(List),
    Table(Table),
    /// A section, or an index (table of contents, bibliography…) and its body and title.
    Section(Section),
    /// Anything else, kept whole: sequence declarations, forms, page-anchored frames…
    Other(Element),
}

/// A paragraph (`text:p`) or heading (`text:h`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paragraph {
    pub heading: bool,
    pub attrs: Attrs,
    pub content: Vec<Inline>,
}

/// Inline content of a paragraph.
#[derive(Clone, Debug, PartialEq)]
pub enum Inline {
    /// Text, with spaces as they are shown (ODF's whitespace rules already applied).
    Text(String),
    Tab,
    LineBreak,
    /// A span, hyperlink or text metadata wrapped around more inline content.
    Span(Span),
    /// A field, note, frame, bookmark or any other element, kept whole.
    Atom(Element),
}

/// An inline element that wraps inline content: `text:span`, `text:a`, `text:meta`,
/// `text:meta-field`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    pub name: String,
    pub attrs: Attrs,
    pub content: Vec<Inline>,
}

/// `text:list`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    pub attrs: Attrs,
    pub items: Vec<ListItem>,
}

/// `text:list-item`, or `text:list-header` when `header` is set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListItem {
    pub header: bool,
    pub attrs: Attrs,
    pub blocks: Vec<Block>,
}

/// `table:table`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub attrs: Attrs,
    pub parts: Vec<TablePart>,
}

/// A child of a table or of a row group.
#[derive(Clone, Debug, PartialEq)]
pub enum TablePart {
    Row(Row),
    /// `table:table-header-rows`, `table:table-rows` or `table:table-row-group`.
    Group {
        name: String,
        attrs: Attrs,
        parts: Vec<TablePart>,
    },
    /// Columns, titles and anything else, kept whole.
    Other(Element),
}

/// `table:table-row`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub attrs: Attrs,
    pub cells: Vec<RowItem>,
}

/// A child of a row.
#[derive(Clone, Debug, PartialEq)]
pub enum RowItem {
    Cell(Cell),
    Other(Element),
}

/// `table:table-cell`, or `table:covered-table-cell` when `covered` is set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cell {
    pub covered: bool,
    pub attrs: Attrs,
    pub blocks: Vec<Block>,
}

/// A section or index: an element that holds blocks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    pub name: String,
    pub attrs: Attrs,
    pub blocks: Vec<Block>,
}

/// Elements read as [`Block::Section`]: they hold blocks the reader walks into.
pub const SECTION_ELEMENTS: &[&str] = &[
    "text:section",
    "text:table-of-content",
    "text:illustration-index",
    "text:table-index",
    "text:object-index",
    "text:user-index",
    "text:alphabetical-index",
    "text:bibliography",
    "text:index-body",
    "text:index-title",
];

/// Elements read as [`Inline::Span`].
pub const SPAN_ELEMENTS: &[&str] = &["text:span", "text:a", "text:meta", "text:meta-field"];

/// Inline elements that take no place in the text: marks and page-break hints.
pub const ZERO_WIDTH: &[&str] = &[
    "text:bookmark",
    "text:bookmark-start",
    "text:bookmark-end",
    "text:reference-mark",
    "text:reference-mark-start",
    "text:reference-mark-end",
    "text:soft-page-break",
    "text:change",
    "text:change-start",
    "text:change-end",
    "office:annotation-end",
];

impl Inline {
    /// How many characters this takes in the paragraph's text, as Writer counts them.
    pub fn width(&self) -> usize {
        match self {
            Inline::Text(t) => t.chars().count(),
            Inline::Tab | Inline::LineBreak => 1,
            Inline::Span(s) => s.content.iter().map(Inline::width).sum(),
            Inline::Atom(e) if ZERO_WIDTH.contains(&e.name.as_str()) => 0,
            // Ruby annotates its base text, which stays ordinary text in Writer.
            Inline::Atom(e) if e.is("text:ruby") => {
                let mut s = String::new();
                atom_text(e, &mut s);
                s.chars().count()
            }
            Inline::Atom(_) => 1,
        }
    }
}

impl Paragraph {
    pub fn new() -> Self {
        Self::default()
    }

    /// A plain paragraph holding `text`.
    pub fn with_text(text: &str) -> Self {
        let mut p = Self::new();
        p.content = text_to_inlines(text);
        p
    }

    /// The paragraph's style name, if it has one.
    pub fn style_name(&self) -> Option<&str> {
        attr(&self.attrs, "text:style-name")
    }

    /// The text as Writer's `getString` gives it: tabs as `\t`, line breaks as `\n`, each field
    /// as its shown value, and other objects left out.
    pub fn text(&self) -> String {
        let mut s = String::new();
        inline_text(&self.content, &mut s);
        s
    }

    /// Length in Writer characters.
    pub fn len(&self) -> usize {
        self.content.iter().map(Inline::width).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Splits a string into text, tabs and line breaks.
pub fn text_to_inlines(text: &str) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in text.chars() {
        match c {
            '\t' | '\n' | '\u{2028}' => {
                if !cur.is_empty() {
                    out.push(Inline::Text(std::mem::take(&mut cur)));
                }
                out.push(if c == '\t' { Inline::Tab } else { Inline::LineBreak });
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(Inline::Text(cur));
    }
    out
}

/// Fields and other atoms whose shown text counts in the paragraph's string.
fn atom_text(e: &Element, out: &mut String) {
    match e.name.as_str() {
        n if ZERO_WIDTH.contains(&n) => {}
        // Objects and notes: Writer shows them but `getString` and the text export leave them
        // out (a note shows only its citation, handled by the text export).
        "draw:frame"
        | "draw:a"
        | "draw:custom-shape"
        | "draw:rect"
        | "draw:line"
        | "draw:g"
        | "draw:control"
        | "draw:ellipse"
        | "draw:circle"
        | "draw:polygon"
        | "draw:polyline"
        | "draw:path"
        | "draw:connector"
        | "draw:caption"
        | "draw:measure"
        | "office:annotation"
        | "text:note"
        | "text:toc-mark"
        | "text:toc-mark-start"
        | "text:toc-mark-end"
        | "text:alphabetical-index-mark"
        | "text:alphabetical-index-mark-start"
        | "text:alphabetical-index-mark-end"
        | "text:user-index-mark"
        | "text:user-index-mark-start"
        | "text:user-index-mark-end" => {}
        "text:s" => {
            let n = e.attr("text:c").and_then(|c| c.parse().ok()).unwrap_or(1usize);
            out.extend(std::iter::repeat_n(' ', n));
        }
        "text:tab" => out.push('\t'),
        "text:line-break" => out.push('\n'),
        "text:ruby" => {
            if let Some(base) = e.child("text:ruby-base") {
                atom_text(base, out);
            }
        }
        _ => {
            // A field shows its content; read it with the same whitespace rules as a paragraph.
            let mut tmp = Vec::new();
            let mut space = false;
            collect_field_text(e, &mut tmp, &mut space);
            out.push_str(&tmp.concat());
        }
    }
}

fn collect_field_text(e: &Element, out: &mut Vec<String>, prev_space: &mut bool) {
    use rso_model_core::Node;
    for c in &e.children {
        match c {
            Node::Text(t) => {
                let mut s = String::new();
                collapse_into(t, &mut s, prev_space);
                out.push(s);
            }
            Node::Element(ch) => {
                let mut s = String::new();
                atom_text(ch, &mut s);
                *prev_space = s.ends_with(' ');
                out.push(s);
            }
            _ => {}
        }
    }
}

/// Appends `src` to `out` with ODF whitespace rules: every run of space, tab, CR and LF becomes
/// one space, and a run right after a space is dropped.
pub fn collapse_into(src: &str, out: &mut String, prev_space: &mut bool) {
    for c in src.chars() {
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

/// Appends the `getString` text of inline content.
pub fn inline_text(content: &[Inline], out: &mut String) {
    for i in content {
        match i {
            Inline::Text(t) => out.push_str(t),
            Inline::Tab => out.push('\t'),
            Inline::LineBreak => out.push('\n'),
            Inline::Span(s) => inline_text(&s.content, out),
            Inline::Atom(e) => atom_text(e, out),
        }
    }
}

/// Visits every paragraph in document order, tables and sections included.
pub fn for_each_paragraph<'a>(blocks: &'a [Block], f: &mut dyn FnMut(&'a Paragraph)) {
    for b in blocks {
        match b {
            Block::Para(p) => f(p),
            Block::List(l) => {
                for it in &l.items {
                    for_each_paragraph(&it.blocks, f);
                }
            }
            Block::Table(t) => for_each_table_paragraph(&t.parts, f),
            Block::Section(s) => for_each_paragraph(&s.blocks, f),
            Block::Other(_) => {}
        }
    }
}

fn for_each_table_paragraph<'a>(parts: &'a [TablePart], f: &mut dyn FnMut(&'a Paragraph)) {
    for part in parts {
        match part {
            TablePart::Row(r) => {
                for c in &r.cells {
                    if let RowItem::Cell(c) = c {
                        for_each_paragraph(&c.blocks, f);
                    }
                }
            }
            TablePart::Group { parts, .. } => for_each_table_paragraph(parts, f),
            TablePart::Other(_) => {}
        }
    }
}

impl Table {
    /// The rows in order, through header rows and row groups.
    pub fn rows(&self) -> Vec<&Row> {
        fn walk<'a>(parts: &'a [TablePart], out: &mut Vec<&'a Row>) {
            for p in parts {
                match p {
                    TablePart::Row(r) => out.push(r),
                    TablePart::Group { parts, .. } => walk(parts, out),
                    TablePart::Other(_) => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.parts, &mut out);
        out
    }

    /// The rows in order, for changing.
    pub fn rows_mut(&mut self) -> Vec<&mut Row> {
        fn walk<'a>(parts: &'a mut [TablePart], out: &mut Vec<&'a mut Row>) {
            for p in parts {
                match p {
                    TablePart::Row(r) => out.push(r),
                    TablePart::Group { parts, .. } => walk(parts, out),
                    TablePart::Other(_) => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&mut self.parts, &mut out);
        out
    }

    pub fn name(&self) -> Option<&str> {
        attr(&self.attrs, "table:name")
    }
}

impl Row {
    pub fn cells(&self) -> impl Iterator<Item = &Cell> {
        self.cells.iter().filter_map(|c| match c {
            RowItem::Cell(c) => Some(c),
            RowItem::Other(_) => None,
        })
    }

    pub fn cells_mut(&mut self) -> impl Iterator<Item = &mut Cell> {
        self.cells.iter_mut().filter_map(|c| match c {
            RowItem::Cell(c) => Some(c),
            RowItem::Other(_) => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_count_tabs_fields_and_not_bookmarks() {
        let p = Paragraph {
            content: vec![
                Inline::Text("ab".into()),
                Inline::Tab,
                Inline::Atom(Element::new("text:bookmark").with_attr("text:name", "x")),
                Inline::Atom(Element::new("text:page-number").with_text("3")),
                Inline::Span(Span {
                    name: "text:span".into(),
                    attrs: vec![],
                    content: vec![Inline::Text("cd".into())],
                }),
            ],
            ..Default::default()
        };
        assert_eq!(p.len(), 6);
        assert_eq!(p.text(), "ab\t3cd");
    }

    #[test]
    fn whitespace_collapses_across_runs() {
        let mut s = String::new();
        let mut sp = true;
        collapse_into("  a \n b ", &mut s, &mut sp);
        collapse_into(" c", &mut s, &mut sp);
        assert_eq!(s, "a b c");
    }
}
