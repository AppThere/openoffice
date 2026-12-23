//! Writer documents: `content.xml` and `styles.xml` to and from the text model.
//!
//! Ported in spirit from `main/xmloff/source/text` (txtimp, txtparai, txtparae) and
//! `main/sw/source/filter/xml`.

use rso_model_core::{Element, Node, XmlDocument};
use rso_model_text::model::{
    Block, Cell, Inline, List, ListItem, Paragraph, Row, RowItem, SECTION_ELEMENTS, SPAN_ELEMENTS, Section,
    Span, Table, TablePart, TextDocument, collapse_into,
};
use rso_odf_package::{Package, PackageError, media};

use crate::xml::{self, XmlError};

/// Why a Writer document couldn't be read.
#[derive(Debug, thiserror::Error)]
pub enum OdtError {
    #[error(transparent)]
    Package(#[from] PackageError),
    #[error("{part}: {source}")]
    Xml { part: String, source: XmlError },
    #[error("the document has no {0}")]
    Missing(&'static str),
    #[error("this is not a text document (it is {0})")]
    NotText(String),
}

/// A Writer document and the package it came in. Parts the model doesn't read (pictures,
/// settings, macros, embedded objects) stay in the package as they were.
#[derive(Clone, Debug)]
pub struct OdtDocument {
    pub package: Package,
    pub text: TextDocument,
}

const CONTENT: &str = "content.xml";
const STYLES: &str = "styles.xml";
const META: &str = "meta.xml";

fn parse_part(pkg: &Package, part: &str) -> Result<Option<XmlDocument>, OdtError> {
    match pkg.read(part)? {
        Some(bytes) => xml::parse(bytes).map(Some).map_err(|source| OdtError::Xml {
            part: part.to_string(),
            source,
        }),
        None => Ok(None),
    }
}

impl OdtDocument {
    /// Reads an `.odt` or `.ott` file.
    pub fn open(bytes: &[u8]) -> Result<Self, OdtError> {
        let package = Package::open(bytes)?;
        let mt = package.media_type().unwrap_or_default().to_string();
        if !mt.is_empty() && mt != media::TEXT && mt != media::TEXT_TEMPLATE && !mt.starts_with(media::TEXT) {
            return Err(OdtError::NotText(mt));
        }
        let content = parse_part(&package, CONTENT)?.ok_or(OdtError::Missing("content.xml"))?;
        let styles = parse_part(&package, STYLES)?.unwrap_or_else(blank_styles);
        let mut text = from_xml(content, styles)?;
        text.meta = parse_part(&package, META).ok().flatten();
        Ok(Self { package, text })
    }

    /// A new, empty document with AOO's default styles.
    pub fn new() -> Self {
        let mut package = Package::new(media::TEXT);
        package.set(META, blank_meta(), media::XML);
        let content = xml::parse(BLANK_CONTENT.as_bytes()).expect("built-in content.xml");
        let mut text = from_xml(content, blank_styles()).expect("built-in document");
        text.meta = xml::parse(&blank_meta()).ok();
        Self { package, text }
    }

    /// The bytes of the saved file.
    pub fn save(&self) -> Result<Vec<u8>, PackageError> {
        let mut pkg = self.package.clone();
        let (content, styles) = to_xml(&self.text);
        pkg.set(CONTENT, xml::write(&content), media::XML);
        pkg.set(STYLES, xml::write(&styles), media::XML);
        // meta.xml is written again only when the model changed it, so a document whose
        // properties nobody touched keeps its file byte for byte.
        if let Some(meta) = &self.text.meta
            && parse_part(&self.package, META).ok().flatten().as_ref() != Some(meta)
        {
            pkg.set(META, xml::write(meta), media::XML);
        }
        pkg.save()
    }

    /// `meta.xml`, if the document has one that reads.
    pub fn meta(&self) -> Option<XmlDocument> {
        self.text.meta.clone()
    }
}

impl Default for OdtDocument {
    fn default() -> Self {
        Self::new()
    }
}

fn text_element_mut(content: &mut XmlDocument) -> Option<&mut Element> {
    content.root.child_mut("office:body")?.child_mut("office:text")
}

/// Builds the model from `content.xml` and `styles.xml`.
pub fn from_xml(mut content: XmlDocument, styles: XmlDocument) -> Result<TextDocument, OdtError> {
    let text = text_element_mut(&mut content).ok_or(OdtError::Missing("office:text body"))?;
    let children = std::mem::take(&mut text.children);
    let body = read_blocks(children);
    Ok(TextDocument {
        body,
        content,
        styles,
        meta: None,
    })
}

/// Puts the body back into `content.xml`.
pub fn to_xml(doc: &TextDocument) -> (XmlDocument, XmlDocument) {
    let mut content = doc.content.clone();
    if let Some(text) = text_element_mut(&mut content) {
        text.children = write_blocks(&doc.body);
    }
    (content, doc.styles.clone())
}

// ---- reading ----

/// Reads the block content of an element that holds text, such as a master page's
/// `style:header` or a note's `text:note-body`.
pub fn blocks_of(e: &Element) -> Vec<Block> {
    read_blocks(e.children.clone())
}

fn read_blocks(children: Vec<Node>) -> Vec<Block> {
    let mut out = Vec::new();
    for c in children {
        if let Node::Element(e) = c {
            out.push(read_block(e));
        }
    }
    out
}

fn read_block(e: Element) -> Block {
    match e.name.as_str() {
        "text:p" | "text:h" => Block::Para(read_paragraph(e)),
        "text:list" => Block::List(read_list(e)),
        "table:table" => Block::Table(read_table(e)),
        n if SECTION_ELEMENTS.contains(&n) => Block::Section(Section {
            name: e.name,
            attrs: e.attrs,
            blocks: read_blocks(e.children),
        }),
        _ => Block::Other(e),
    }
}

/// Reads a paragraph's content with ODF's whitespace rules.
pub fn read_paragraph(e: Element) -> Paragraph {
    let heading = e.name == "text:h";
    let mut prev_space = true;
    let content = read_inlines(e.children, &mut prev_space);
    Paragraph {
        heading,
        attrs: e.attrs,
        content,
    }
}

fn push_text(out: &mut Vec<Inline>, s: &str) {
    if s.is_empty() {
        return;
    }
    if let Some(Inline::Text(t)) = out.last_mut() {
        t.push_str(s);
    } else {
        out.push(Inline::Text(s.to_string()));
    }
}

fn read_inlines(children: Vec<Node>, prev_space: &mut bool) -> Vec<Inline> {
    let mut out = Vec::new();
    for c in children {
        match c {
            Node::Text(t) => {
                let mut s = String::new();
                collapse_into(&t, &mut s, prev_space);
                push_text(&mut out, &s);
            }
            Node::Element(e) => match e.name.as_str() {
                "text:s" => {
                    let n = e
                        .attr("text:c")
                        .and_then(|c| c.trim().parse().ok())
                        .unwrap_or(1usize);
                    push_text(&mut out, &" ".repeat(n.max(1)));
                    *prev_space = false;
                }
                "text:tab" if e.attrs.is_empty() && e.children.is_empty() => {
                    out.push(Inline::Tab);
                    *prev_space = false;
                }
                "text:line-break" if e.attrs.is_empty() && e.children.is_empty() => {
                    out.push(Inline::LineBreak);
                    *prev_space = false;
                }
                n if SPAN_ELEMENTS.contains(&n) => {
                    let content = read_inlines(e.children, prev_space);
                    out.push(Inline::Span(Span {
                        name: e.name,
                        attrs: e.attrs,
                        content,
                    }));
                }
                _ => {
                    let atom = Inline::Atom(e);
                    if atom.width() > 0 {
                        *prev_space = false;
                    }
                    out.push(atom);
                }
            },
            Node::Comment(_) | Node::Pi(_) => {}
        }
    }
    out
}

fn read_list(e: Element) -> List {
    let mut items = Vec::new();
    for c in e.children {
        if let Node::Element(it) = c {
            match it.name.as_str() {
                "text:list-item" | "text:list-header" => items.push(ListItem {
                    header: it.name == "text:list-header",
                    attrs: it.attrs,
                    blocks: read_blocks(it.children),
                }),
                // Not allowed by the schema; keep it in an item of its own so it isn't lost.
                _ => items.push(ListItem {
                    header: true,
                    attrs: vec![],
                    blocks: vec![Block::Other(it)],
                }),
            }
        }
    }
    List {
        attrs: e.attrs,
        items,
    }
}

fn read_table(e: Element) -> Table {
    Table {
        attrs: e.attrs,
        parts: read_table_parts(e.children),
    }
}

fn read_table_parts(children: Vec<Node>) -> Vec<TablePart> {
    let mut out = Vec::new();
    for c in children {
        if let Node::Element(e) = c {
            out.push(match e.name.as_str() {
                "table:table-row" => TablePart::Row(read_row(e)),
                "table:table-header-rows" | "table:table-rows" | "table:table-row-group" => {
                    TablePart::Group {
                        name: e.name,
                        attrs: e.attrs,
                        parts: read_table_parts(e.children),
                    }
                }
                _ => TablePart::Other(e),
            });
        }
    }
    out
}

fn read_row(e: Element) -> Row {
    let mut cells = Vec::new();
    for c in e.children {
        if let Node::Element(c) = c {
            cells.push(match c.name.as_str() {
                "table:table-cell" | "table:covered-table-cell" => RowItem::Cell(Cell {
                    covered: c.name == "table:covered-table-cell",
                    attrs: c.attrs,
                    blocks: read_blocks(c.children),
                }),
                _ => RowItem::Other(c),
            });
        }
    }
    Row {
        attrs: e.attrs,
        cells,
    }
}

// ---- writing ----

fn element(name: &str, attrs: &[(String, String)], children: Vec<Node>) -> Node {
    Node::Element(Element {
        name: name.to_string(),
        attrs: attrs.to_vec(),
        children,
    })
}

fn write_blocks(blocks: &[Block]) -> Vec<Node> {
    blocks.iter().map(write_block).collect()
}

fn write_block(b: &Block) -> Node {
    match b {
        Block::Para(p) => write_paragraph(p),
        Block::List(l) => element(
            "text:list",
            &l.attrs,
            l.items
                .iter()
                .map(|it| {
                    // An item holding only a stray element was made by the reader to keep it.
                    if it.header
                        && it.attrs.is_empty()
                        && let [Block::Other(e)] = it.blocks.as_slice()
                        && e.name != "text:p"
                        && e.name != "text:h"
                    {
                        return Node::Element(e.clone());
                    }
                    let name = if it.header {
                        "text:list-header"
                    } else {
                        "text:list-item"
                    };
                    element(name, &it.attrs, write_blocks(&it.blocks))
                })
                .collect(),
        ),
        Block::Table(t) => element("table:table", &t.attrs, write_table_parts(&t.parts)),
        Block::Section(s) => element(&s.name, &s.attrs, write_blocks(&s.blocks)),
        Block::Other(e) => Node::Element(e.clone()),
    }
}

fn write_table_parts(parts: &[TablePart]) -> Vec<Node> {
    parts
        .iter()
        .map(|p| match p {
            TablePart::Row(r) => element(
                "table:table-row",
                &r.attrs,
                r.cells
                    .iter()
                    .map(|c| match c {
                        RowItem::Cell(c) => element(
                            if c.covered {
                                "table:covered-table-cell"
                            } else {
                                "table:table-cell"
                            },
                            &c.attrs,
                            write_blocks(&c.blocks),
                        ),
                        RowItem::Other(e) => Node::Element(e.clone()),
                    })
                    .collect(),
            ),
            TablePart::Group { name, attrs, parts } => element(name, attrs, write_table_parts(parts)),
            TablePart::Other(e) => Node::Element(e.clone()),
        })
        .collect()
}

/// Writes a paragraph, turning runs of spaces back into `text:s`.
pub fn write_paragraph(p: &Paragraph) -> Node {
    let mut prev_space = true;
    let children = write_inlines(&p.content, &mut prev_space);
    element(if p.heading { "text:h" } else { "text:p" }, &p.attrs, children)
}

fn push_node_text(out: &mut Vec<Node>, s: &str) {
    if s.is_empty() {
        return;
    }
    if let Some(Node::Text(t)) = out.last_mut() {
        t.push_str(s);
    } else {
        out.push(Node::Text(s.to_string()));
    }
}

fn write_inlines(content: &[Inline], prev_space: &mut bool) -> Vec<Node> {
    let mut out = Vec::new();
    for i in content {
        match i {
            Inline::Text(t) => write_text(t, &mut out, prev_space),
            Inline::Tab => {
                out.push(element("text:tab", &[], vec![]));
                *prev_space = false;
            }
            Inline::LineBreak => {
                out.push(element("text:line-break", &[], vec![]));
                *prev_space = false;
            }
            Inline::Span(s) => {
                let children = write_inlines(&s.content, prev_space);
                out.push(element(&s.name, &s.attrs, children));
            }
            Inline::Atom(e) => {
                if Inline::Atom(e.clone()).width() > 0 {
                    *prev_space = false;
                }
                out.push(Node::Element(e.clone()));
            }
        }
    }
    out
}

fn write_text(t: &str, out: &mut Vec<Node>, prev_space: &mut bool) {
    let mut buf = String::new();
    let mut spaces = 0usize;
    let flush_spaces = |buf: &mut String, out: &mut Vec<Node>, spaces: &mut usize, prev: &mut bool| {
        if *spaces == 0 {
            return;
        }
        let mut n = *spaces;
        if !*prev {
            buf.push(' ');
            n -= 1;
        }
        if n > 0 {
            push_node_text(out, buf);
            buf.clear();
            let mut s = Element::new("text:s");
            if n > 1 {
                s.set_attr("text:c", n.to_string());
            }
            out.push(Node::Element(s));
        }
        *prev = true;
        *spaces = 0;
    };
    for c in t.chars() {
        match c {
            ' ' => spaces += 1,
            // Line ends and tabs inside text would be read back as spaces; keep them as what
            // they mean.
            '\t' | '\n' | '\r' => {
                flush_spaces(&mut buf, out, &mut spaces, prev_space);
                push_node_text(out, &buf);
                buf.clear();
                out.push(element(
                    if c == '\t' { "text:tab" } else { "text:line-break" },
                    &[],
                    vec![],
                ));
                *prev_space = false;
            }
            c => {
                flush_spaces(&mut buf, out, &mut spaces, prev_space);
                // Characters XML 1.0 can't carry are dropped.
                if (c as u32) >= 0x20 || c == '\u{9}' {
                    buf.push(c);
                }
                *prev_space = false;
            }
        }
    }
    flush_spaces(&mut buf, out, &mut spaces, prev_space);
    push_node_text(out, &buf);
}

// ---- a blank document ----

const BLANK_CONTENT: &str = include_str!("blank/content.xml");

const BLANK_STYLES: &str = include_str!("blank/styles.xml");

fn blank_styles() -> XmlDocument {
    xml::parse(BLANK_STYLES.as_bytes()).expect("built-in styles.xml")
}

fn blank_meta() -> Vec<u8> {
    br#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-meta xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:meta="urn:oasis:names:tc:opendocument:xmlns:meta:1.0" xmlns:dc="http://purl.org/dc/elements/1.1/" office:version="1.2"><office:meta><meta:generator>rso</meta:generator></office:meta></office:document-meta>"#
        .to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rso_model_text::model::Paragraph;

    fn para(xml_body: &str) -> Paragraph {
        let src = format!(
            r#"<text:p xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0">{xml_body}</text:p>"#
        );
        read_paragraph(xml::parse(src.as_bytes()).unwrap().root)
    }

    #[test]
    fn spaces_read_and_write_back() {
        let p = para("  a  <text:s text:c=\"2\"/>b <text:span>  c</text:span>");
        assert_eq!(p.text(), "a   b c");
        let Node::Element(e) = write_paragraph(&p) else {
            panic!()
        };
        assert_eq!(read_paragraph(e), p);
    }

    #[test]
    fn leading_and_repeated_spaces_become_text_s() {
        let p = Paragraph::with_text("  two  spaces");
        let Node::Element(e) = write_paragraph(&p) else {
            panic!()
        };
        assert_eq!(e.elements().filter(|c| c.is("text:s")).count(), 2);
        assert_eq!(read_paragraph(e).text(), "  two  spaces");
    }

    #[test]
    fn a_new_document_saves_and_opens() {
        let doc = OdtDocument::new();
        let again = OdtDocument::open(&doc.save().unwrap()).unwrap();
        assert_eq!(again.text.body, doc.text.body);
    }
}
