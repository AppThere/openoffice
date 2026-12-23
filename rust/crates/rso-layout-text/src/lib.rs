//! Writer's page layout: paragraphs shaped and broken into lines, tables, lists, headers and
//! footers, footnotes and endnotes, flowed onto pages, as a display list.
//!
//! Lengths are twips inside the layout, as in Writer; the display list is in points.
//!
//! Ported in spirit from `main/sw/source/core/layout` and `main/sw/source/core/text`.

pub mod fmt;
pub mod para;
pub mod shape;
pub mod table;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

use rso_fonts::FontDb;
use rso_model_core::Element;
use rso_model_text::model::{Block, Inline, Table, attr};
use rso_model_text::numbering::{Label, Numbering, Place};
use rso_model_text::{Paragraph, TextDocument};
use rso_scene::Item;

use crate::fmt::{Align, Break, PageStyle, page_style};
use crate::para::{Ctx, ParaBox, rect};
use crate::table::TableBox;

/// Writer's compatibility options that change layout, from a document's `settings.xml`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Compat {
    /// Spacing between paragraphs is the sum of the two (else the larger).
    pub para_space_sum: bool,
    /// Spacing above a paragraph or table at the top of a page counts.
    pub space_at_page_top: bool,
    /// Fonts' line gap goes into line heights.
    pub external_leading: bool,
    /// The last paragraph's spacing below counts in table cells.
    pub spacing_in_cells: bool,
    /// Tab positions count from the paragraph's indent, not the page margin.
    pub tabs_relative_to_indent: bool,
    /// Text is measured on the printer, not the reference device (`PrinterIndependentLayout`
    /// set to `disabled`).
    pub printer_metrics: bool,
}

impl Default for Compat {
    /// A new document's settings.
    fn default() -> Self {
        Compat {
            para_space_sum: true,
            space_at_page_top: true,
            external_leading: true,
            spacing_in_cells: true,
            tabs_relative_to_indent: true,
            printer_metrics: false,
        }
    }
}

impl Compat {
    /// Reads the options from `settings.xml`. Settings missing from a document that has a
    /// settings part take the values older versions laid out with, as Writer's import does.
    pub fn from_settings(xml: Option<&[u8]>) -> Compat {
        let Some(doc) = xml.and_then(|x| rso_odf::xml::parse(x).ok()) else {
            return Compat::default();
        };
        let mut items: HashMap<String, String> = HashMap::new();
        fn walk(e: &Element, items: &mut HashMap<String, String>) {
            for c in e.elements() {
                if c.is("config:config-item")
                    && let Some(n) = c.attr("config:name")
                {
                    items.entry(n.to_string()).or_insert_with(|| c.text());
                } else {
                    walk(c, items);
                }
            }
        }
        walk(&doc.root, &mut items);
        if items.is_empty() {
            return Compat::default();
        }
        let get = |n: &str| items.get(n).map(|v| v.trim() == "true");
        Compat {
            para_space_sum: get("AddParaTableSpacing").unwrap_or(true),
            space_at_page_top: get("AddParaTableSpacingAtStart").unwrap_or(true),
            // Documents saved on Unix by some versions ask for no line gap there.
            external_leading: get("AddExternalLeading").unwrap_or(false)
                && !get("UnxForceZeroExtLeading").unwrap_or(false),
            spacing_in_cells: get("AddParaSpacingToTableCells").unwrap_or(false),
            tabs_relative_to_indent: get("TabsRelativeToIndent").unwrap_or(true),
            printer_metrics: items
                .get("PrinterIndependentLayout")
                .is_some_and(|v| v.trim() == "disabled"),
        }
    }
}

/// What layout needs besides the document.
pub struct Options<'a> {
    pub fonts: &'a FontDb,
    /// Package files by path (`Pictures/1.png`), for images.
    pub resources: &'a dyn Fn(&str) -> Option<Arc<Vec<u8>>>,
    pub compat: Compat,
}

/// A laid-out block.
#[derive(Clone, Debug)]
pub enum BlockBox {
    Para(Box<ParaBox>),
    Table(Box<TableBox>),
}

impl BlockBox {
    fn top(&self) -> f64 {
        match self {
            BlockBox::Para(p) => p.fmt.top,
            BlockBox::Table(t) => t.top,
        }
    }
    fn bottom(&self) -> f64 {
        match self {
            BlockBox::Para(p) => p.fmt.bottom,
            BlockBox::Table(t) => t.bottom,
        }
    }
    fn height(&self) -> f64 {
        match self {
            BlockBox::Para(p) => p.inner_height(),
            BlockBox::Table(t) => t.height(),
        }
    }
    fn style(&self) -> (Option<&str>, bool) {
        match self {
            BlockBox::Para(p) => (p.style.as_deref(), p.fmt.contextual),
            BlockBox::Table(_) => (None, false),
        }
    }
}

/// Spacing between two blocks, the upper's bottom and the lower's top.
///
/// A first block (in a cell, header, footer or note) keeps its spacing above only when the
/// document adds spacing at the top of pages, as in `SwFlowFrm::CalcUpperSpace`.
fn between(prev: Option<&BlockBox>, next: &BlockBox, compat: Compat) -> f64 {
    let Some(prev) = prev else {
        return if compat.space_at_page_top { next.top() } else { 0.0 };
    };
    let (ps, pc) = prev.style();
    let (ns, nc) = next.style();
    let same = ps.is_some() && ps == ns;
    let b = if pc && same { 0.0 } else { prev.bottom() };
    let t = if nc && same { 0.0 } else { next.top() };
    if compat.para_space_sum { b + t } else { b.max(t) }
}

/// The height of blocks stacked as in a table cell or a header.
pub fn stack_height(boxes: &[BlockBox], compat: Compat, cell: bool) -> f64 {
    let mut h = 0.0;
    let mut prev: Option<&BlockBox> = None;
    for b in boxes {
        h += between(prev, b, compat) + b.height();
        prev = Some(b);
    }
    if let Some(p) = prev
        && (!cell || compat.spacing_in_cells)
    {
        h += p.bottom();
    }
    h
}

/// Draws stacked blocks with the first one's spacing top at `y`.
pub fn render_stack(boxes: &[BlockBox], x: f64, y: f64, compat: Compat, out: &mut Vec<Item>) {
    let mut cy = y;
    let mut prev: Option<&BlockBox> = None;
    for b in boxes {
        cy += between(prev, b, compat);
        match b {
            BlockBox::Para(p) => p.render(0..p.lines.len(), x, cy, true, true, out),
            BlockBox::Table(t) => t.render_rows(0..t.rows.len(), x, cy, compat, out),
        }
        cy += b.height();
        prev = Some(b);
    }
}

/// A block of the flow, after lists and sections are opened.
#[derive(Clone, Copy)]
enum FlowRef<'b> {
    Para(&'b Paragraph),
    Table(&'b Table),
}

fn flatten<'b>(blocks: &'b [Block], out: &mut Vec<FlowRef<'b>>) {
    for b in blocks {
        match b {
            Block::Para(p) => out.push(FlowRef::Para(p)),
            Block::Table(t) => out.push(FlowRef::Table(t)),
            Block::List(l) => {
                for item in &l.items {
                    flatten(&item.blocks, out);
                }
            }
            Block::Section(s) => {
                if attr(&s.attrs, "text:display") == Some("none") {
                    continue;
                }
                flatten(&s.blocks, out);
            }
            Block::Other(_) => {}
        }
    }
}

type Lists = HashMap<*const Paragraph, (Option<Label>, Option<Place>)>;

/// Lays out blocks: the context paragraphs and tables need.
pub struct Flow<'a> {
    pub ctx: Ctx<'a>,
    pub compat: Compat,
    lists: RefCell<Lists>,
    page: Cell<u32>,
}

impl<'a> Flow<'a> {
    fn para(&self, p: &Paragraph, width: f64, prefix: Option<(&str, &[&Element])>) -> ParaBox {
        let ctx = Ctx {
            doc: self.ctx.doc,
            db: self.ctx.db,
            page: self.page.get(),
            page_count: self.ctx.page_count,
            page_format: self.ctx.page_format.clone(),
            resources: self.ctx.resources,
            external_leading: self.compat.external_leading,
            tabs_relative_to_indent: self.compat.tabs_relative_to_indent,
            device: self.ctx.device,
        };
        let lists = self.lists.borrow();
        para::layout(&ctx, p, lists.get(&(p as *const Paragraph)), width, prefix)
    }

    fn add_lists(&self, blocks: &[Block]) {
        let doc = self.ctx.doc;
        let mut lists = self.lists.borrow_mut();
        Numbering::new(doc).walk_blocks(blocks, &mut |p, label, place| {
            lists.insert(p as *const Paragraph, (label, place));
        });
    }

    /// Lays out blocks in a frame `width` twips wide, without pages.
    pub fn layout_blocks(&self, blocks: &[Block], width: f64) -> Vec<BlockBox> {
        let mut flat = Vec::new();
        flatten(blocks, &mut flat);
        flat.iter()
            .map(|f| match f {
                FlowRef::Para(p) => BlockBox::Para(Box::new(self.para(p, width, None))),
                FlowRef::Table(t) => BlockBox::Table(Box::new(table::layout(self, t, width))),
            })
            .collect()
    }
}

/// A header or footer laid out for one page.
struct HfBox {
    boxes: Vec<BlockBox>,
    /// The whole area, spacing included.
    height: f64,
    spec: fmt::HeaderFooter,
}

struct PageOut {
    style: PageStyle,
    number: u32,
    body_x: f64,
    body_y: f64,
    body_w: f64,
    body_h: f64,
    y: f64,
    items: Vec<Item>,
    notes: Vec<Vec<BlockBox>>,
    notes_h: f64,
    has_content: bool,
    /// The page follows a page break (or is the first), as `SwFlowFrm::HasParaSpaceAtPages`
    /// asks.
    after_break: bool,
    prev: Option<BlockBox>,
    header: Option<HfBox>,
    footer: Option<HfBox>,
    left: bool,
}

impl PageOut {
    fn avail(&self) -> f64 {
        self.body_h - self.notes_h - self.y
    }
}

type HfBlocks = (Vec<Block>, Option<Vec<Block>>, Vec<Block>, Option<Vec<Block>>);

struct Pager<'a, 'f> {
    flow: &'f Flow<'a>,
    pages: Vec<PageOut>,
    hf_blocks: HashMap<String, Arc<HfBlocks>>,
    endnotes: Vec<(String, Vec<Block>)>,
    pending_break: bool,
    /// The next page starts because of a page break, so its first block keeps its spacing.
    break_next: bool,
    page_fields: bool,
    /// The page each body paragraph starts on, in reading order.
    para_pages: Vec<u32>,
}

/// Lays out a whole document.
pub fn layout(doc: &TextDocument, opts: &Options<'_>) -> rso_scene::Document {
    layout_with_pages(doc, opts).0
}

/// Lays out a whole document, with the page each body paragraph starts on, in reading order.
fn layout_with_pages(doc: &TextDocument, opts: &Options<'_>) -> (rso_scene::Document, Vec<u32>) {
    let mut count = 1;
    let mut out = (rso_scene::Document::default(), Vec::new());
    for _ in 0..4 {
        let (d, pages, fields) = run(doc, opts, count);
        let n = d.pages.len() as u32;
        out = (d, pages);
        if !fields || n == count {
            break;
        }
        count = n;
    }
    out
}

/// Lays out the document and stores what its page number and page count fields show, as
/// Writer does when it formats a document. Returns the layout.
pub fn update_page_fields(doc: &mut TextDocument, opts: &Options<'_>) -> rso_scene::Document {
    let (laid, pages) = layout_with_pages(doc, opts);
    let count = laid.pages.len() as u32;
    let mut i = 0;
    fn inlines(content: &mut [Inline], page: u32, count: u32) {
        for x in content {
            match x {
                Inline::Atom(e) => {
                    if let Some(t) = para::page_field_text(e, page, count, "1") {
                        e.children = vec![rso_model_core::Node::Text(t)];
                    }
                }
                Inline::Span(s) => inlines(&mut s.content, page, count),
                _ => {}
            }
        }
    }
    fn blocks(bs: &mut [Block], pages: &[u32], i: &mut usize, count: u32) {
        for b in bs {
            match b {
                Block::Para(p) => {
                    let page = pages.get(*i).copied().unwrap_or(1);
                    *i += 1;
                    inlines(&mut p.content, page, count);
                }
                Block::Table(_) | Block::Other(_) => {}
                Block::List(l) => {
                    for item in &mut l.items {
                        blocks(&mut item.blocks, pages, i, count);
                    }
                }
                Block::Section(s) => {
                    if attr(&s.attrs, "text:display") != Some("none") {
                        blocks(&mut s.blocks, pages, i, count);
                    }
                }
            }
        }
    }
    blocks(&mut doc.body, &pages, &mut i, count);
    laid
}

fn master_of<'d>(chain: &[&'d Element]) -> Option<&'d str> {
    chain
        .first()
        .and_then(|s| s.attr("style:master-page-name"))
        .filter(|m| !m.is_empty())
}

fn run(doc: &TextDocument, opts: &Options<'_>, page_count: u32) -> (rso_scene::Document, Vec<u32>, bool) {
    let flow = Flow {
        ctx: Ctx {
            doc,
            db: opts.fonts,
            page: 1,
            page_count,
            page_format: "1".to_string(),
            resources: opts.resources,
            external_leading: opts.compat.external_leading,
            tabs_relative_to_indent: opts.compat.tabs_relative_to_indent,
            device: if opts.compat.printer_metrics {
                shape::Device::Printer
            } else {
                shape::Device::Reference
            },
        },
        compat: opts.compat,
        lists: RefCell::new(HashMap::new()),
        page: Cell::new(1),
    };
    {
        let mut lists = flow.lists.borrow_mut();
        Numbering::new(doc).walk_placed(&mut |p, label, place| {
            lists.insert(p as *const Paragraph, (label, place));
        });
    }
    let mut flat = Vec::new();
    flatten(&doc.body, &mut flat);
    let mut pager = Pager {
        flow: &flow,
        pages: Vec::new(),
        hf_blocks: HashMap::new(),
        endnotes: Vec::new(),
        pending_break: false,
        break_next: true,
        page_fields: false,
        para_pages: Vec::new(),
    };
    // The first block's page style starts the document.
    let first_master = flat.first().and_then(|f| match f {
        FlowRef::Para(p) => master_of(&fmt::para_chain(doc, p)).map(str::to_string),
        FlowRef::Table(t) => master_of(&rso_model_text::styles::chain(
            doc,
            "table",
            attr(&t.attrs, "table:style-name"),
        ))
        .map(str::to_string),
    });
    pager.new_page(first_master.as_deref(), Some(1));
    for (i, f) in flat.iter().enumerate() {
        let next = flat.get(i + 1).copied();
        match f {
            FlowRef::Para(p) => {
                let n = pager.place_para(p, next, i == 0);
                pager.para_pages.push(n);
            }
            FlowRef::Table(t) => pager.place_table(t, i == 0),
        }
    }
    pager.place_endnotes();
    let fields = pager.page_fields;
    let para_pages = std::mem::take(&mut pager.para_pages);
    let pages = pager.finish();
    (rso_scene::Document { pages, title: None }, para_pages, fields)
}

impl<'a, 'f> Pager<'a, 'f> {
    fn cur(&mut self) -> &mut PageOut {
        self.pages.last_mut().expect("a page")
    }

    fn page(&self) -> &PageOut {
        self.pages.last().expect("a page")
    }

    fn hf_blocks(&mut self, style: &PageStyle) -> Arc<HfBlocks> {
        if let Some(b) = self.hf_blocks.get(&style.name) {
            return b.clone();
        }
        let get = |h: &Option<fmt::HeaderFooter>| -> (Vec<Block>, Option<Vec<Block>>) {
            match h {
                Some(h) => (
                    rso_odf::text::blocks_of(&h.content),
                    h.left.as_ref().map(rso_odf::text::blocks_of),
                ),
                None => (Vec::new(), None),
            }
        };
        let (h, hl) = get(&style.header);
        let (f, fl) = get(&style.footer);
        let blocks = Arc::new((h, hl, f, fl));
        self.flow.add_lists(&blocks.0);
        if let Some(b) = &blocks.1 {
            self.flow.add_lists(b);
        }
        self.flow.add_lists(&blocks.2);
        if let Some(b) = &blocks.3 {
            self.flow.add_lists(b);
        }
        self.hf_blocks.insert(style.name.clone(), blocks.clone());
        blocks
    }

    fn layout_hf(&self, blocks: &[Block], spec: &Option<fmt::HeaderFooter>, width: f64) -> Option<HfBox> {
        let spec = spec.as_ref()?;
        let w = width - spec.margin_left - spec.margin_right - spec.boxf.left() - spec.boxf.right();
        let boxes = self.flow.layout_blocks(blocks, w);
        let content_h = stack_height(&boxes, self.flow.compat, false);
        let need = content_h + spec.boxf.top() + spec.boxf.bottom() + spec.spacing;
        let height = match spec.height {
            Some(h) => h + spec.spacing,
            None => need.max(spec.min_height),
        };
        Some(HfBox {
            boxes,
            height,
            spec: spec.clone(),
        })
    }

    /// Starts a page with the master page `style` (else the next of the current page's).
    fn new_page(&mut self, style: Option<&str>, number: Option<u32>) {
        let doc = self.flow.ctx.doc;
        let (style_name, num) = match self.pages.last() {
            Some(p) => (
                style
                    .map(str::to_string)
                    .or_else(|| p.style.next.clone())
                    .unwrap_or_else(|| p.style.name.clone()),
                number.unwrap_or(p.number + 1),
            ),
            None => (style.unwrap_or("").to_string(), number.unwrap_or(1)),
        };
        let st = page_style(
            doc,
            if style_name.is_empty() {
                None
            } else {
                Some(&style_name)
            },
        );
        self.flow.page.set(num);
        let left = num % 2 == 0;
        let (ml, mr) = if st.mirrored && left {
            (st.margin[3], st.margin[2])
        } else {
            (st.margin[2], st.margin[3])
        };
        let body_x = ml + st.boxf.left();
        let body_w = st.width - ml - mr - st.boxf.left() - st.boxf.right();
        let blocks = self.hf_blocks(&st);
        let header_blocks = if left {
            blocks.1.as_ref().unwrap_or(&blocks.0)
        } else {
            &blocks.0
        };
        let footer_blocks = if left {
            blocks.3.as_ref().unwrap_or(&blocks.2)
        } else {
            &blocks.2
        };
        let header = self.layout_hf(header_blocks, &st.header, body_w);
        let footer = self.layout_hf(footer_blocks, &st.footer, body_w);
        // A page count in a header or footer needs the second pass as much as one in the body.
        self.page_fields |= [&header, &footer]
            .into_iter()
            .flatten()
            .any(|h| has_page_fields(&h.boxes));
        let top = st.margin[0] + st.boxf.top() + header.as_ref().map_or(0.0, |h| h.height);
        let bottom = st.margin[1] + st.boxf.bottom() + footer.as_ref().map_or(0.0, |h| h.height);
        let body_h = (st.height - top - bottom).max(100.0);
        self.pages.push(PageOut {
            style: st,
            number: num,
            body_x,
            body_y: top,
            body_w,
            body_h,
            y: 0.0,
            items: Vec::new(),
            notes: Vec::new(),
            notes_h: 0.0,
            has_content: false,
            after_break: std::mem::replace(&mut self.break_next, false) || self.pending_break,
            prev: None,
            header,
            footer,
            left,
        });
        self.pending_break = false;
    }

    /// Handles page breaks and page style changes before a block.
    fn breaks_before(&mut self, master: Option<&str>, number: Option<u32>, brk: Break, first: bool) {
        if let Some(m) = master {
            self.break_next = true;
            if first || !self.page().has_content {
                let restyle = self.page().style.name != m || number.is_some_and(|n| n != self.page().number);
                if restyle {
                    // Restyle the empty page in place.
                    let n = number.unwrap_or(self.page().number);
                    self.pages.pop();
                    self.new_page(Some(m), Some(n));
                }
            } else {
                self.new_page(Some(m), number);
            }
            return;
        }
        if (brk == Break::Page && self.page().has_content) || self.pending_break {
            self.break_next = true;
            self.new_page(None, number);
        } else if brk == Break::Page && !self.page().has_content {
            self.cur().after_break = true;
        }
    }

    fn spacing_before(&self, b: &BlockBox) -> f64 {
        let p = self.page();
        if !p.has_content {
            if self.flow.compat.space_at_page_top && p.after_break {
                b.top()
            } else {
                0.0
            }
        } else {
            between(p.prev.as_ref(), b, self.flow.compat)
        }
    }

    fn note_boxes(&self, citation: &str, body: &[Block], endnote: bool, width: f64) -> Vec<BlockBox> {
        let doc = self.flow.ctx.doc;
        self.flow.add_lists(body);
        let cit_style = para::note_style(doc, endnote, "text:citation-body-style-name");
        let mut out = Vec::new();
        let mut flat = Vec::new();
        flatten(body, &mut flat);
        for (i, f) in flat.into_iter().enumerate() {
            match f {
                FlowRef::Para(p) => {
                    let prefix = if i == 0 {
                        Some((citation, cit_style.as_slice()))
                    } else {
                        None
                    };
                    out.push(BlockBox::Para(Box::new(self.flow.para(p, width, prefix))));
                }
                FlowRef::Table(t) => out.push(BlockBox::Table(Box::new(table::layout(self.flow, t, width)))),
            }
        }
        out
    }

    /// Places a paragraph, and returns the number of the page it starts on.
    fn place_para(&mut self, p: &Paragraph, next: Option<FlowRef<'_>>, first: bool) -> u32 {
        self.flow.page.set(self.page().number);
        let width = self.page().body_w;
        let mut pb = self.flow.para(p, width, None);
        self.page_fields |= pb.page_fields;
        let master = pb.fmt.master_page.clone();
        let number = pb.fmt.page_number;
        self.breaks_before(master.as_deref(), number, pb.fmt.break_before, first);
        if (pb.width - self.page().body_w).abs() > 0.5
            || (pb.page_fields && self.flow.page.get() != self.page().number)
        {
            self.flow.page.set(self.page().number);
            pb = self.flow.para(p, self.page().body_w, None);
        }
        // Keep with next: move now if this and the start of the next block won't share the page.
        if pb.fmt.keep_with_next && self.page().has_content {
            let whole = self.spacing_before(&BlockBox::Para(Box::new(pb.clone()))) + pb.inner_height();
            let next_min = next.map_or(0.0, |n| self.min_height(n));
            if whole + pb.fmt.bottom + next_min > self.page().avail() + 0.5
                && whole + next_min < self.page().body_h
            {
                self.new_page(None, None);
                if pb.page_fields {
                    pb = self.flow.para(p, self.page().body_w, None);
                }
            }
        }
        let body_w = self.page().body_w;
        let footnotes: Vec<Option<Vec<BlockBox>>> = pb
            .notes
            .iter()
            .map(|n| (!n.endnote).then(|| self.note_boxes(&n.citation, &n.body, false, body_w)))
            .collect();
        for n in pb.notes.iter().filter(|n| n.endnote) {
            self.endnotes.push((n.citation.clone(), n.body.clone()));
        }
        let total = pb.lines.len();
        let mut from = 0;
        let mut start_page = None;
        let as_block = BlockBox::Para(Box::new(pb.clone()));
        loop {
            let first_part = from == 0;
            let upper = if first_part {
                self.spacing_before(&as_block)
            } else {
                0.0
            };
            let mut k = self.fit(&pb, from, upper, first_part, &footnotes);
            let remaining = total - from;
            let at_top = !self.page().has_content;
            if k < remaining {
                // Widows, orphans and keeping together.
                if pb.fmt.keep_together && first_part && !at_top {
                    k = 0;
                } else {
                    if first_part && k < pb.fmt.orphans.max(1) && !at_top {
                        k = 0;
                    }
                    let rest = remaining - k;
                    if k > 0 && rest < pb.fmt.widows {
                        k = k.saturating_sub(pb.fmt.widows - rest);
                        if first_part && k < pb.fmt.orphans.max(1) && !at_top {
                            k = 0;
                        }
                    }
                }
                if k == 0 && at_top {
                    k = 1;
                }
            }
            if k > 0 {
                let last_part = from + k == total;
                start_page.get_or_insert(self.page().number);
                let compat = self.flow.compat;
                let page = self.cur();
                page.y += upper;
                let y = page.body_y + page.y;
                pb.render(
                    from..from + k,
                    page.body_x,
                    y,
                    first_part,
                    last_part,
                    &mut page.items,
                );
                let h: f64 = pb.lines[from..from + k].iter().map(|l| l.height).sum::<f64>()
                    + if first_part { pb.fmt.boxf.top() } else { 0.0 }
                    + if last_part { pb.fmt.boxf.bottom() } else { 0.0 };
                page.y += h;
                page.has_content = true;
                for line in &pb.lines[from..from + k] {
                    for &ni in &line.notes {
                        if let Some(Some(nb)) = footnotes.get(ni) {
                            if page.notes.is_empty() {
                                let s = page.style.sep;
                                page.notes_h += s.before + s.width + s.after;
                            }
                            page.notes_h += stack_height(nb, compat, false);
                            page.notes.push(nb.clone());
                        }
                    }
                }
                page.prev = Some(as_block.clone());
                from += k;
            }
            if from >= total {
                break;
            }
            self.new_page(None, None);
        }
        if pb.fmt.break_after == Break::Page {
            self.pending_break = true;
        }
        start_page.unwrap_or(self.page().number)
    }

    /// How many lines of `pb` from `from` fit on the current page.
    fn fit(
        &self,
        pb: &ParaBox,
        from: usize,
        upper: f64,
        first_part: bool,
        notes: &[Option<Vec<BlockBox>>],
    ) -> usize {
        let page = self.page();
        let mut avail = page.avail() - upper;
        let mut h = if first_part { pb.fmt.boxf.top() } else { 0.0 };
        let mut any_notes = !page.notes.is_empty();
        let mut k = 0;
        for (i, l) in pb.lines.iter().enumerate().skip(from) {
            let last = i + 1 == pb.lines.len();
            let mut note_h = 0.0;
            for &ni in &l.notes {
                if let Some(Some(nb)) = notes.get(ni) {
                    if !any_notes {
                        let s = page.style.sep;
                        note_h += s.before + s.width + s.after;
                        any_notes = true;
                    }
                    note_h += stack_height(nb, self.flow.compat, false);
                }
            }
            let add = l.height + if last { pb.fmt.boxf.bottom() } else { 0.0 };
            if h + add + note_h > avail + 0.5 {
                break;
            }
            h += add;
            avail -= note_h;
            k += 1;
        }
        k
    }

    /// The least height of a block's start: its first lines (by orphans) or first rows.
    fn min_height(&self, f: FlowRef<'_>) -> f64 {
        let width = self.page().body_w;
        match f {
            FlowRef::Para(p) => {
                let pb = self.flow.para(p, width, None);
                let n = if pb.fmt.keep_together {
                    pb.lines.len()
                } else {
                    pb.fmt.orphans.max(1).min(pb.lines.len())
                };
                pb.fmt.top + pb.fmt.boxf.top() + pb.lines[..n].iter().map(|l| l.height).sum::<f64>()
            }
            FlowRef::Table(t) => {
                let tb = table::layout(self.flow, t, width);
                let n = (tb.header_rows + 1).min(tb.rows.len());
                tb.top + tb.rows[..n].iter().map(|r| r.height).sum::<f64>()
            }
        }
    }

    fn place_table(&mut self, t: &Table, first: bool) {
        self.flow.page.set(self.page().number);
        let width = self.page().body_w;
        let mut tb = table::layout(self.flow, t, width);
        let master = tb.master_page.clone();
        self.breaks_before(master.as_deref(), tb.page_number, tb.break_before, first);
        if (width - self.page().body_w).abs() > 0.5 {
            tb = table::layout(self.flow, t, self.page().body_w);
        }
        let compat = self.flow.compat;
        let bb = BlockBox::Table(Box::new(tb.clone()));
        let upper = self.spacing_before(&bb);
        self.cur().y += upper;
        let mut i = 0;
        let mut rows_on_page = 0;
        // Whether the page holds nothing but this table's repeated heading rows.
        let mut fresh = false;
        while i < tb.rows.len() {
            let end = (i + 1 + tb.rows[i].joined).min(tb.rows.len());
            let gh: f64 = tb.rows[i..end].iter().map(|r| r.height).sum();
            if gh > self.page().avail() + 0.5 && !fresh && (rows_on_page > 0 || self.page().has_content) {
                self.new_page(None, None);
                rows_on_page = 0;
                fresh = true;
                if tb.header_rows > 0 && i >= tb.header_rows {
                    let hh: f64 = tb.rows[..tb.header_rows].iter().map(|r| r.height).sum();
                    let page = self.cur();
                    let y = page.body_y + page.y;
                    tb.render_rows(0..tb.header_rows, page.body_x, y, compat, &mut page.items);
                    page.y += hh;
                    page.has_content = true;
                }
                continue;
            }
            let page = self.cur();
            let y = page.body_y + page.y;
            tb.render_rows(i..end, page.body_x, y, compat, &mut page.items);
            page.y += gh;
            page.has_content = true;
            fresh = false;
            rows_on_page += end - i;
            i = end;
        }
        let page = self.cur();
        page.has_content = true;
        page.prev = Some(bb);
        if tb.break_after == Break::Page {
            self.pending_break = true;
        }
    }

    fn place_endnotes(&mut self) {
        if self.endnotes.is_empty() {
            return;
        }
        let notes = std::mem::take(&mut self.endnotes);
        self.new_page(None, None);
        let compat = self.flow.compat;
        for (citation, body) in &notes {
            let width = self.page().body_w;
            for bb in self.note_boxes(citation, body, true, width) {
                let upper = self.spacing_before(&bb);
                if bb.height() + upper > self.page().avail() && self.page().has_content {
                    self.new_page(None, None);
                }
                let upper = self.spacing_before(&bb);
                let page = self.cur();
                page.y += upper;
                let y = page.body_y + page.y;
                match &bb {
                    BlockBox::Para(p) => {
                        p.render(0..p.lines.len(), page.body_x, y, true, true, &mut page.items)
                    }
                    BlockBox::Table(t) => {
                        t.render_rows(0..t.rows.len(), page.body_x, y, compat, &mut page.items)
                    }
                }
                page.y += bb.height();
                page.has_content = true;
                page.prev = Some(bb);
            }
        }
    }

    fn finish(self) -> Vec<rso_scene::Page> {
        let compat = self.flow.compat;
        let mut out = Vec::new();
        for p in self.pages {
            let st = &p.style;
            let mut items = Vec::new();
            if let Some(bg) = st.boxf.background {
                items.push(Item::Fill {
                    rect: rect(0.0, 0.0, st.width, st.height),
                    color: bg,
                });
            }
            let (ml, mr) = if st.mirrored && p.left {
                (st.margin[3], st.margin[2])
            } else {
                (st.margin[2], st.margin[3])
            };
            if st.boxf.has_border() {
                para::draw_borders(
                    &st.boxf,
                    ml,
                    st.margin[0],
                    st.width - ml - mr,
                    st.height - st.margin[0] - st.margin[1],
                    true,
                    true,
                    &mut items,
                );
            }
            if let Some(h) = &p.header {
                render_hf(h, ml, st.margin[0], st.width - ml - mr, true, compat, &mut items);
            }
            if let Some(f) = &p.footer {
                let top = st.height - st.margin[1] - f.height;
                render_hf(f, ml, top, st.width - ml - mr, false, compat, &mut items);
            }
            items.extend(p.items);
            if !p.notes.is_empty() {
                let s = st.sep;
                let top = p.body_y + p.body_h - p.notes_h;
                let len = p.body_w * s.rel_width / 100.0;
                let x0 = match s.align {
                    Align::Center => p.body_x + (p.body_w - len) / 2.0,
                    Align::End => p.body_x + p.body_w - len,
                    _ => p.body_x,
                };
                if s.width > 0.0 && len > 0.0 {
                    items.push(Item::Fill {
                        rect: rect(x0, top + s.before, len, s.width.max(1.0)),
                        color: s.color,
                    });
                }
                let mut y = top + s.before + s.width + s.after;
                for n in &p.notes {
                    render_stack(n, p.body_x, y, compat, &mut items);
                    y += stack_height(n, compat, false);
                }
            }
            out.push(rso_scene::Page {
                width: st.width / 20.0,
                height: st.height / 20.0,
                items,
            });
        }
        out
    }
}

fn has_page_fields(boxes: &[BlockBox]) -> bool {
    boxes.iter().any(|b| match b {
        BlockBox::Para(p) => p.page_fields,
        BlockBox::Table(t) => t
            .rows
            .iter()
            .any(|r| r.cells.iter().any(|c| has_page_fields(&c.content))),
    })
}

fn render_hf(
    h: &HfBox,
    page_x: f64,
    top: f64,
    width: f64,
    header: bool,
    compat: Compat,
    out: &mut Vec<Item>,
) {
    let s = &h.spec;
    let x = page_x + s.margin_left;
    let w = width - s.margin_left - s.margin_right;
    let frame_h = h.height - s.spacing;
    let y = if header { top } else { top + s.spacing };
    if let Some(bg) = s.boxf.background {
        out.push(Item::Fill {
            rect: rect(x, y, w, frame_h),
            color: bg,
        });
    }
    para::draw_borders(&s.boxf, x, y, w, frame_h, true, true, out);
    render_stack(&h.boxes, x + s.boxf.left(), y + s.boxf.top(), compat, out);
}
