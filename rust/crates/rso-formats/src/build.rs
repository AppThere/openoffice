//! Building a Writer body from a plain format: paragraphs, headings, lists and tables, with the
//! automatic styles they need.

use std::collections::HashMap;

use rso_model_core::{Element, Node, Value, props};
use rso_model_text::format::Emphasis;
use rso_model_text::model::{
    Block, Cell, Inline, List, ListItem, Paragraph, Row, RowItem, Span, Table, TablePart, TextDocument,
};
use rso_model_text::styles;

/// Inline content gathered before it becomes a paragraph.
#[derive(Default)]
pub struct InlineBuf {
    items: Vec<(Option<String>, Emphasis, bool, Option<String>)>,
}

impl InlineBuf {
    /// Adds text with its formatting (`code` for the Source Text style, `link` for a hyperlink).
    pub fn text(&mut self, s: &str, e: Emphasis, code: bool, link: Option<String>) {
        if s.is_empty() {
            return;
        }
        if let Some((Some(t), le, lc, ll)) = self.items.last_mut()
            && *le == e
            && *lc == code
            && *ll == link
        {
            t.push_str(s);
            return;
        }
        self.items.push((Some(s.to_string()), e, code, link));
    }

    pub fn line_break(&mut self) {
        self.items.push((None, Emphasis::default(), false, None));
    }

    pub fn ends_with_space(&self) -> bool {
        match self.items.last() {
            Some((Some(t), ..)) => t.ends_with(' '),
            _ => true,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items
            .iter()
            .all(|(t, ..)| t.as_deref().is_some_and(|t| t.trim().is_empty()))
    }

    fn take(&mut self) -> Vec<(Option<String>, Emphasis, bool, Option<String>)> {
        std::mem::take(&mut self.items)
    }
}

struct RawCell {
    blocks: Vec<Block>,
    colspan: usize,
    rowspan: usize,
}

enum Frame {
    Root(Vec<Block>),
    List { ordered: bool, items: Vec<ListItem> },
    Item(Vec<Block>),
    Table(Vec<Vec<RawCell>>),
    Row(Vec<RawCell>),
    Cell(RawCell),
}

/// Builds a body into a document, replacing what it held.
pub struct Builder<'a> {
    doc: &'a mut TextDocument,
    frames: Vec<Frame>,
    text_styles: HashMap<(Emphasis, bool), String>,
    list_styles: HashMap<bool, String>,
    new_styles: Vec<Element>,
    used_named: Vec<String>,
    tables: usize,
}

impl<'a> Builder<'a> {
    pub fn new(doc: &'a mut TextDocument) -> Self {
        Self {
            doc,
            frames: vec![Frame::Root(Vec::new())],
            text_styles: HashMap::new(),
            list_styles: HashMap::new(),
            new_styles: Vec::new(),
            used_named: Vec::new(),
            tables: 0,
        }
    }

    fn free_name(&self, prefix: &str) -> String {
        let taken = |n: &str| {
            styles::content_auto(self.doc)
                .is_some_and(|a| a.elements().any(|e| e.attr("style:name") == Some(n)))
                || self.new_styles.iter().any(|e| e.attr("style:name") == Some(n))
        };
        (1..).map(|i| format!("{prefix}{i}")).find(|n| !taken(n)).unwrap()
    }

    fn text_style(&mut self, e: Emphasis, code: bool) -> Option<String> {
        if e == Emphasis::default() && !code {
            return None;
        }
        if let Some(n) = self.text_styles.get(&(e, code)) {
            return Some(n.clone());
        }
        let name = self.free_name("T");
        let mut st = Element::new("style:style")
            .with_attr("style:name", name.as_str())
            .with_attr("style:family", "text");
        if code {
            st.set_attr("style:parent-style-name", "Source_20_Text");
            self.use_named("Source_20_Text");
        }
        let mut set = |n: &str, v: Value| {
            let _ = props::set(&mut st, n, &v);
        };
        if e.bold {
            for n in ["CharWeight", "CharWeightAsian", "CharWeightComplex"] {
                set(n, Value::Float(150.0));
            }
        }
        if e.italic {
            for n in ["CharPosture", "CharPostureAsian", "CharPostureComplex"] {
                set(n, Value::Int(2));
            }
        }
        if e.underline {
            set("CharUnderline", Value::Int(1));
        }
        if e.strike {
            set("CharStrikeout", Value::Int(1));
        }
        if e.superscript {
            set("CharEscapement", Value::Int(101));
            set("CharEscapementHeight", Value::Int(58));
        }
        if e.subscript {
            set("CharEscapement", Value::Int(-101));
            set("CharEscapementHeight", Value::Int(58));
        }
        self.new_styles.push(st);
        self.text_styles.insert((e, code), name.clone());
        Some(name)
    }

    fn list_style(&mut self, ordered: bool) -> String {
        if let Some(n) = self.list_styles.get(&ordered) {
            return n.clone();
        }
        let name = self.free_name("L");
        let mut ls = Element::new("text:list-style").with_attr("style:name", name.as_str());
        const BULLETS: [&str; 3] = ["•", "◦", "▪"];
        for level in 1..=10usize {
            let indent = 0.635 * (level as f64 + 1.0);
            let mut lvl = if ordered {
                Element::new("text:list-level-style-number")
                    .with_attr("text:level", level.to_string())
                    .with_attr("style:num-suffix", ".")
                    .with_attr("style:num-format", "1")
            } else {
                Element::new("text:list-level-style-bullet")
                    .with_attr("text:level", level.to_string())
                    .with_attr("text:bullet-char", BULLETS[(level - 1) % 3])
            };
            lvl.children.push(Node::Element(
                Element::new("style:list-level-properties")
                    .with_attr("text:list-level-position-and-space-mode", "label-alignment")
                    .with_child(
                        Element::new("style:list-level-label-alignment")
                            .with_attr("text:label-followed-by", "listtab")
                            .with_attr("text:list-tab-stop-position", format!("{indent:.3}cm"))
                            .with_attr("fo:text-indent", "-0.635cm")
                            .with_attr("fo:margin-left", format!("{indent:.3}cm")),
                    ),
            ));
            ls.children.push(Node::Element(lvl));
        }
        self.new_styles.push(ls);
        self.list_styles.insert(ordered, name.clone());
        name
    }

    fn use_named(&mut self, name: &str) {
        if !self.used_named.iter().any(|n| n == name) {
            self.used_named.push(name.to_string());
        }
    }

    fn inlines(&mut self, items: Vec<(Option<String>, Emphasis, bool, Option<String>)>) -> Vec<Inline> {
        let mut out: Vec<Inline> = Vec::new();
        for (text, e, code, link) in items {
            let mut content = match text {
                Some(t) => rso_model_text::model::text_to_inlines(&t),
                None => vec![Inline::LineBreak],
            };
            if let Some(style) = self.text_style(e, code) {
                content = vec![Inline::Span(Span {
                    name: "text:span".into(),
                    attrs: vec![("text:style-name".into(), style)],
                    content,
                })];
            }
            if let Some(href) = link {
                let new = Inline::Span(Span {
                    name: "text:a".into(),
                    attrs: vec![
                        ("xlink:type".into(), "simple".into()),
                        ("xlink:href".into(), href.clone()),
                    ],
                    content,
                });
                // Join with the link just before when it goes to the same place.
                if let Some(Inline::Span(prev)) = out.last_mut()
                    && prev.name == "text:a"
                    && rso_model_text::model::attr(&prev.attrs, "xlink:href") == Some(href.as_str())
                    && let Inline::Span(n) = new
                {
                    prev.content.extend(n.content);
                    continue;
                }
                out.push(new);
            } else {
                out.extend(content);
            }
        }
        out
    }

    /// Turns gathered inline content into a paragraph: `style` is a heading level, or a named
    /// paragraph style; neither means body text.
    pub fn flush(&mut self, buf: &mut InlineBuf, style: Option<(Option<usize>, &'static str)>) {
        if buf.is_empty() {
            buf.take();
            return;
        }
        let mut items = buf.take();
        // Spaces at either end of a paragraph mean nothing in HTML and Markdown.
        if let Some((Some(t), ..)) = items.first_mut() {
            *t = t.trim_start().to_string();
        }
        if let Some((Some(t), ..)) = items.last_mut() {
            *t = t.trim_end().to_string();
        }
        let content = self.inlines(items);
        let mut p = Paragraph::new();
        p.content = content;
        match style {
            Some((Some(level), _)) => {
                let level = level.clamp(1, 10);
                let name = format!("Heading_20_{level}");
                self.use_named(&name);
                p.heading = true;
                p.attrs.push(("text:style-name".into(), name));
                p.attrs.push(("text:outline-level".into(), level.to_string()));
            }
            Some((None, name)) if !name.is_empty() => {
                self.use_named(name);
                p.attrs.push(("text:style-name".into(), name.into()));
            }
            _ => {
                let name = if matches!(self.frames.last(), Some(Frame::Cell(_))) {
                    "Table_20_Contents"
                } else {
                    "Text_20_body"
                };
                self.use_named(name);
                p.attrs.push(("text:style-name".into(), name.into()));
            }
        }
        self.push_block(Block::Para(p));
    }

    fn push_block(&mut self, b: Block) {
        match self.frames.last_mut() {
            Some(Frame::Root(v)) | Some(Frame::Item(v)) => v.push(b),
            Some(Frame::Cell(c)) => c.blocks.push(b),
            Some(Frame::List { .. }) => {
                self.open_item();
                self.push_block(b);
                self.close_item();
            }
            Some(Frame::Table(_)) | Some(Frame::Row(_)) => {
                self.open_cell(1, 1, false);
                self.push_block(b);
                self.close_cell();
            }
            None => {}
        }
    }

    pub fn open_list(&mut self, ordered: bool) {
        if matches!(self.frames.last(), Some(Frame::List { .. })) {
            self.open_item();
        }
        self.frames.push(Frame::List {
            ordered,
            items: Vec::new(),
        });
    }

    pub fn open_item(&mut self) {
        if !matches!(self.frames.last(), Some(Frame::List { .. })) {
            self.open_list(false);
        }
        self.frames.push(Frame::Item(Vec::new()));
    }

    pub fn close_item(&mut self) {
        if !matches!(self.frames.last(), Some(Frame::Item(_))) {
            return;
        }
        let Some(Frame::Item(blocks)) = self.frames.pop() else {
            return;
        };
        if let Some(Frame::List { items, .. }) = self.frames.last_mut() {
            items.push(ListItem {
                header: false,
                attrs: vec![],
                blocks,
            });
        }
    }

    pub fn close_list(&mut self) {
        self.close_item();
        if !matches!(self.frames.last(), Some(Frame::List { .. })) {
            return;
        }
        let Some(Frame::List { ordered, items }) = self.frames.pop() else {
            return;
        };
        let parent = self.frames.iter().rev().find_map(|f| match f {
            Frame::List { ordered, .. } => Some(*ordered),
            _ => None,
        });
        let mut attrs = vec![];
        // A nested list takes its parent's style unless it is the other kind.
        if parent != Some(ordered) {
            attrs.push(("text:style-name".into(), self.list_style(ordered)));
        }
        self.push_block(Block::List(List { attrs, items }));
    }

    pub fn open_table(&mut self) {
        self.frames.push(Frame::Table(Vec::new()));
    }

    pub fn open_row(&mut self) {
        if matches!(self.frames.last(), Some(Frame::Row(_))) {
            self.close_row();
        }
        if !matches!(self.frames.last(), Some(Frame::Table(_))) {
            self.open_table();
        }
        self.frames.push(Frame::Row(Vec::new()));
    }

    pub fn open_cell(&mut self, colspan: usize, rowspan: usize, _header: bool) {
        if matches!(self.frames.last(), Some(Frame::Cell(_))) {
            self.close_cell();
        }
        if !matches!(self.frames.last(), Some(Frame::Row(_))) {
            self.open_row();
        }
        self.frames.push(Frame::Cell(RawCell {
            blocks: Vec::new(),
            colspan: colspan.max(1),
            rowspan: rowspan.max(1),
        }));
    }

    pub fn close_cell(&mut self) {
        if !matches!(self.frames.last(), Some(Frame::Cell(_))) {
            return;
        }
        let Some(Frame::Cell(c)) = self.frames.pop() else {
            return;
        };
        if let Some(Frame::Row(r)) = self.frames.last_mut() {
            r.push(c);
        }
    }

    pub fn close_row(&mut self) {
        self.close_cell();
        if !matches!(self.frames.last(), Some(Frame::Row(_))) {
            return;
        }
        let Some(Frame::Row(r)) = self.frames.pop() else {
            return;
        };
        if let Some(Frame::Table(rows)) = self.frames.last_mut() {
            rows.push(r);
        }
    }

    pub fn close_table(&mut self) {
        self.close_row();
        if !matches!(self.frames.last(), Some(Frame::Table(_))) {
            return;
        }
        let Some(Frame::Table(rows)) = self.frames.pop() else {
            return;
        };
        if rows.is_empty() {
            return;
        }
        self.tables += 1;
        let table = layout_table(rows, format!("Table{}", self.tables), self);
        self.push_block(Block::Table(table));
    }

    /// Closes everything still open and puts the body and new styles into the document.
    pub fn finish(mut self) {
        while self.frames.len() > 1 {
            match self.frames.last() {
                Some(Frame::Cell(_)) => self.close_cell(),
                Some(Frame::Row(_)) => self.close_row(),
                Some(Frame::Table(_)) => self.close_table(),
                Some(Frame::Item(_)) => self.close_item(),
                Some(Frame::List { .. }) => self.close_list(),
                _ => break,
            }
        }
        let Some(Frame::Root(mut body)) = self.frames.pop() else {
            return;
        };
        if !body.iter().any(|b| !matches!(b, Block::Other(_))) {
            let mut p = Paragraph::new();
            p.attrs.push(("text:style-name".into(), "Standard".into()));
            body.push(Block::Para(p));
        }
        // Keep what the body held that isn't text, such as sequence declarations.
        let mut kept: Vec<Block> = self
            .doc
            .body
            .iter()
            .filter(|b| matches!(b, Block::Other(e) if e.is("text:sequence-decls") || e.is("text:variable-decls") || e.is("text:user-field-decls")))
            .cloned()
            .collect();
        kept.extend(body);
        self.doc.body = kept;
        let new_styles = std::mem::take(&mut self.new_styles);
        let auto = self.doc.content.root.child_or_insert("office:automatic-styles");
        auto.children.extend(new_styles.into_iter().map(Node::Element));
        for name in std::mem::take(&mut self.used_named) {
            ensure_named_style(self.doc, &name);
        }
    }
}

fn layout_table(rows: Vec<Vec<RawCell>>, name: String, b: &mut Builder<'_>) -> Table {
    // Place cells on a grid, leaving covered places for spans.
    let mut grid: Vec<Vec<Option<RowItem>>> = Vec::new();
    for (r, row) in rows.into_iter().enumerate() {
        if grid.len() <= r {
            grid.push(Vec::new());
        }
        let mut col = 0;
        for cell in row {
            while grid[r].get(col).is_some_and(Option::is_some) {
                col += 1;
            }
            let mut attrs = vec![("office:value-type".to_string(), "string".to_string())];
            if cell.colspan > 1 {
                attrs.push(("table:number-columns-spanned".into(), cell.colspan.to_string()));
            }
            if cell.rowspan > 1 {
                attrs.push(("table:number-rows-spanned".into(), cell.rowspan.to_string()));
            }
            let mut blocks = cell.blocks;
            if blocks.is_empty() {
                let mut p = Paragraph::new();
                p.attrs
                    .push(("text:style-name".into(), "Table_20_Contents".into()));
                b.use_named("Table_20_Contents");
                blocks.push(Block::Para(p));
            }
            for dr in 0..cell.rowspan {
                while grid.len() <= r + dr {
                    grid.push(Vec::new());
                }
                for dc in 0..cell.colspan {
                    let row = &mut grid[r + dr];
                    while row.len() <= col + dc {
                        row.push(None);
                    }
                    row[col + dc] = Some(RowItem::Cell(Cell {
                        covered: dr > 0 || dc > 0,
                        attrs: vec![],
                        blocks: vec![],
                    }));
                }
            }
            grid[r][col] = Some(RowItem::Cell(Cell {
                covered: false,
                attrs,
                blocks: std::mem::take(&mut blocks),
            }));
            col += cell.colspan;
        }
    }
    let cols = grid.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let mut parts = vec![TablePart::Other(
        Element::new("table:table-column").with_attr("table:number-columns-repeated", cols.to_string()),
    )];
    for row in grid {
        let mut cells: Vec<RowItem> = row
            .into_iter()
            .map(|c| {
                c.unwrap_or_else(|| {
                    RowItem::Cell(Cell {
                        covered: false,
                        attrs: vec![],
                        blocks: vec![Block::Para(Paragraph::new())],
                    })
                })
            })
            .collect();
        while cells.len() < cols {
            cells.push(RowItem::Cell(Cell {
                covered: false,
                attrs: vec![],
                blocks: vec![Block::Para(Paragraph::new())],
            }));
        }
        parts.push(TablePart::Row(Row { attrs: vec![], cells }));
    }
    Table {
        attrs: vec![("table:name".into(), name)],
        parts,
    }
}

/// Adds a named style the import used if the document lacks it, based on AOO's defaults.
fn ensure_named_style(doc: &mut TextDocument, name: &str) {
    let family = if name == "Source_20_Text" {
        "text"
    } else {
        "paragraph"
    };
    if styles::style(doc, family, name).is_some() {
        return;
    }
    let display = name.replace("_20_", " ");
    let mut st = Element::new("style:style")
        .with_attr("style:name", name)
        .with_attr("style:display-name", display.as_str())
        .with_attr("style:family", family);
    match name {
        "Source_20_Text" => {
            st.children.push(Node::Element(
                Element::new("style:text-properties")
                    .with_attr("style:font-name", "Courier New")
                    .with_attr("fo:font-family", "'Courier New'"),
            ));
        }
        n if n.starts_with("Heading_20_") => {
            let level = n.trim_start_matches("Heading_20_");
            st.set_attr("style:parent-style-name", "Heading");
            st.set_attr("style:next-style-name", "Text_20_body");
            st.set_attr("style:default-outline-level", level);
            st.set_attr("style:class", "text");
            let size = match level {
                "1" => "115%",
                "2" | "3" => "14pt",
                _ => "85%",
            };
            st.children.push(Node::Element(
                Element::new("style:text-properties")
                    .with_attr("fo:font-size", size)
                    .with_attr("fo:font-weight", "bold"),
            ));
        }
        "Preformatted_20_Text" => {
            st.set_attr("style:parent-style-name", "Standard");
            st.set_attr("style:class", "html");
            st.children.push(Node::Element(
                Element::new("style:paragraph-properties")
                    .with_attr("fo:margin-top", "0cm")
                    .with_attr("fo:margin-bottom", "0cm"),
            ));
            st.children.push(Node::Element(
                Element::new("style:text-properties")
                    .with_attr("style:font-name", "Courier New")
                    .with_attr("fo:font-family", "'Courier New'")
                    .with_attr("fo:font-size", "10pt"),
            ));
        }
        "Quotations" => {
            st.set_attr("style:parent-style-name", "Standard");
            st.set_attr("style:class", "html");
            st.children.push(Node::Element(
                Element::new("style:paragraph-properties")
                    .with_attr("fo:margin-left", "1cm")
                    .with_attr("fo:margin-right", "1cm")
                    .with_attr("fo:margin-top", "0cm")
                    .with_attr("fo:margin-bottom", "0.499cm"),
            ));
        }
        _ => {
            st.set_attr("style:parent-style-name", "Standard");
        }
    }
    if let Some(s) = doc.styles.root.child_mut("office:styles") {
        s.children.push(Node::Element(st));
    }
}
