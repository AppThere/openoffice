//! A paragraph: its content gathered into text and formats, shaped, broken into lines and
//! drawn.
//!
//! Ported in spirit from `main/sw/source/core/text` (`SwTxtFormatter`, `SwTxtAdjuster`,
//! `SwTabPortion`, `SwTxtFormatter::CalcRealHeight`).

use std::collections::HashMap;
use std::sync::Arc;

use icu_segmenter::LineSegmenter;
use icu_segmenter::options::LineBreakOptions;
use rso_fonts::FontDb;
use rso_model_core::Element;
use rso_model_text::model::{Attrs, Block, Inline, ZERO_WIDTH, attr};
use rso_model_text::numbering::{Label, Place, format_number};
use rso_model_text::{Paragraph, TextDocument, styles};
use rso_scene::{Color, Glyph, GlyphRun, Image, Item, Rect, TextLine};

use crate::fmt::{
    self, Align, BoxFmt, CharFmt, LineSpacing, ParaFmt, TabKind, TabStop, char_chain, para_chain, twips,
};
use crate::shape::{self, Cluster, Kind, SegKind, Segment, Shaped, SizedFont};

/// What fields and objects need to know while a paragraph is built.
pub struct Ctx<'a> {
    pub doc: &'a TextDocument,
    pub db: &'a FontDb,
    /// The page the paragraph is on, as shown (after restarts), and the page count.
    pub page: u32,
    pub page_count: u32,
    pub page_format: String,
    pub resources: &'a dyn Fn(&str) -> Option<Arc<Vec<u8>>>,
    /// Fonts' line gap counts in line heights.
    pub external_leading: bool,
    /// Tab positions count from the left indent rather than the frame's edge.
    pub tabs_relative_to_indent: bool,
    /// What text is measured on.
    pub device: shape::Device,
}

/// A footnote or endnote anchored in a paragraph.
#[derive(Clone, Debug)]
pub struct Note {
    pub endnote: bool,
    pub citation: String,
    pub body: Vec<Block>,
    /// Byte offset of the anchor in the paragraph's text.
    pub at: usize,
}

/// An inline object.
#[derive(Clone, Debug)]
pub struct Object {
    pub image: Option<Arc<Vec<u8>>>,
    pub boxf: BoxFmt,
}

/// One laid-out line.
#[derive(Clone, Debug)]
pub struct Line {
    pub start: usize,
    pub end: usize,
    /// Each cluster's left edge, from the paragraph's content box.
    pub xs: Vec<f64>,
    /// Each cluster's width as laid out (tabs and justified spaces stretch).
    pub widths: Vec<f64>,
    /// Baseline from the line's top.
    pub ascent: f64,
    /// The distance to the next line.
    pub height: f64,
    /// Notes anchored in this line, as indexes into [`ParaBox::notes`].
    pub notes: Vec<usize>,
    /// Where text starts on the line after alignment, for a line with nothing on it.
    pub origin: f64,
    /// The model offsets the line covers: its first, and the one after its last character.
    pub model: (usize, usize),
    /// The caret's x for each model offset in `model`, from the paragraph's content box.
    pub carets: Vec<f64>,
}

/// Where a stretch of the shown text comes from in the paragraph's model, for carets and hit
/// testing. List labels and note numbers have none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Src {
    /// Bytes of the shown text.
    pub start: usize,
    pub end: usize,
    /// The model offset where the stretch starts.
    pub model: usize,
    /// How many model characters the stretch stands for as a whole (a field shows several
    /// characters for one), or `None` when each shown character is one model character.
    pub atom: Option<usize>,
}

/// A laid-out paragraph.
#[derive(Clone, Debug)]
pub struct ParaBox {
    pub fmt: ParaFmt,
    pub shaped: Shaped,
    pub fmts: Vec<CharFmt>,
    pub lines: Vec<Line>,
    pub notes: Vec<Note>,
    pub objects: Vec<Object>,
    /// The width of the frame the paragraph was laid out in.
    pub width: f64,
    /// The paragraph shows a page number or count.
    pub page_fields: bool,
    /// Style name, for contextual spacing.
    pub style: Option<String>,
    /// The source paragraph's address, which text lines carry so a view can find it.
    pub key: usize,
    /// Where the shown text comes from in the model.
    pub src: Vec<Src>,
}

impl ParaBox {
    /// Height of the lines alone.
    pub fn lines_height(&self) -> f64 {
        self.lines.iter().map(|l| l.height).sum()
    }

    /// Height including borders and padding, without the spacing above and below.
    pub fn inner_height(&self) -> f64 {
        self.lines_height() + self.fmt.boxf.top() + self.fmt.boxf.bottom()
    }

    /// Draws lines `range` with the first one's top at `y` (twips), in a frame starting at `x`.
    /// `first_part` and `last_part` say whether the paragraph's top and bottom edges are in this
    /// piece, for borders.
    pub fn render(
        &self,
        range: std::ops::Range<usize>,
        x: f64,
        y: f64,
        first_part: bool,
        last_part: bool,
        out: &mut Vec<Item>,
    ) {
        let b = &self.fmt.boxf;
        let lines_h: f64 = self.lines[range.clone()].iter().map(|l| l.height).sum();
        let top_pad = if first_part { b.top() } else { 0.0 };
        let bottom_pad = if last_part { b.bottom() } else { 0.0 };
        let bx = x + self.fmt.left;
        let bw = self.width - self.fmt.left - self.fmt.right;
        let bh = lines_h + top_pad + bottom_pad;
        if let Some(bg) = b.background {
            out.push(Item::Fill {
                rect: rect(bx, y, bw, bh),
                color: bg,
            });
        }
        draw_borders(b, bx, y, bw, bh, first_part, last_part, out);
        let cx = bx + b.left();
        let mut ly = y + top_pad;
        for i in range {
            self.render_line(i, cx, ly, out);
            ly += self.lines[i].height;
        }
    }

    fn render_line(&self, li: usize, cx: f64, top: f64, out: &mut Vec<Item>) {
        let line = &self.lines[li];
        let base = top + line.ascent;
        let cl = &self.shaped.clusters;
        out.push(Item::TextLine(TextLine {
            para: self.key,
            start: line.model.0,
            end: line.model.1,
            carets: line.carets.iter().map(|x| (cx + x) / 20.0).collect(),
            top: top / 20.0,
            height: line.height / 20.0,
            baseline: base / 20.0,
        }));
        let mut i = line.start;
        while i < line.end {
            let c = &cl[i];
            let x0 = cx + line.xs[i - line.start];
            match c.kind {
                Kind::Text | Kind::Space => {
                    // A run: clusters of one font, format and rise.
                    let mut j = i;
                    let mut glyphs = Vec::new();
                    let mut text = String::new();
                    while j < line.end {
                        let d = &cl[j];
                        if !matches!(d.kind, Kind::Text | Kind::Space)
                            || d.font != c.font
                            || d.fmt != c.fmt
                            || d.rise != c.rise
                        {
                            break;
                        }
                        let dx = cx + line.xs[j - line.start] - x0;
                        let t0 = text.len() as u32;
                        text.push_str(&self.shaped.text[d.start..d.end]);
                        let t1 = text.len() as u32;
                        for g in &d.glyphs {
                            glyphs.push(Glyph {
                                id: g.id,
                                x: (dx + g.x) / 20.0,
                                y: g.y / 20.0,
                                advance: g.advance / 20.0,
                                text: (t0, t1),
                            });
                        }
                        j += 1;
                    }
                    let fmt = &self.fmts[c.fmt];
                    let font = &self.shaped.fonts[c.font];
                    let color = fmt.color.unwrap_or(Color::BLACK);
                    let last = j;
                    let end_x = if last < line.end {
                        cx + line.xs[last - line.start]
                    } else {
                        // Leave trailing spaces out of underlines.
                        let mut k = last;
                        while k > i && cl[k - 1].kind == Kind::Space {
                            k -= 1;
                        }
                        if k == i {
                            x0
                        } else {
                            cx + line.xs[k - 1 - line.start] + line.widths[k - 1 - line.start]
                        }
                    };
                    let y = base - c.rise;
                    if let Some(h) = fmt.highlight {
                        out.push(Item::Fill {
                            rect: rect(x0, base - font.ascent, end_x - x0, font.ascent + font.descent),
                            color: h,
                        });
                    }
                    let has_ink = glyphs.iter().any(|g| g.id != 0) && !text.trim().is_empty();
                    if has_ink {
                        out.push(Item::Glyphs(GlyphRun {
                            face: font.face.clone(),
                            size: font.size,
                            color,
                            x: x0 / 20.0,
                            y: y / 20.0,
                            glyphs,
                            text,
                        }));
                    }
                    decorate(fmt, font, x0, end_x, y, color, out);
                    i = j;
                }
                Kind::Tab => {
                    let w = line.widths[i - line.start];
                    if let Some(leader) = self.tab_leader(li, i) {
                        self.draw_leader(c, leader, x0, w, base, out);
                    }
                    let fmt = &self.fmts[c.fmt];
                    if fmt.underline {
                        let font = &self.shaped.fonts[c.font];
                        decorate(
                            fmt,
                            font,
                            x0,
                            x0 + w,
                            base - c.rise,
                            fmt.color.unwrap_or(Color::BLACK),
                            out,
                        );
                    }
                    i += 1;
                }
                Kind::Object { width, height, index } => {
                    let o = &self.objects[index];
                    let r = rect(x0, base - height, width, height);
                    if let Some(bg) = o.boxf.background {
                        out.push(Item::Fill { rect: r, color: bg });
                    }
                    if let Some(data) = &o.image {
                        let inner = rect(
                            x0 + o.boxf.left(),
                            base - height + o.boxf.top(),
                            width - o.boxf.left() - o.boxf.right(),
                            height - o.boxf.top() - o.boxf.bottom(),
                        );
                        out.push(Item::Image {
                            rect: inner,
                            image: Image { data: data.clone() },
                        });
                    }
                    draw_borders(&o.boxf, x0, base - height, width, height, true, true, out);
                    i += 1;
                }
                Kind::Break | Kind::Hidden => i += 1,
            }
        }
    }

    fn tab_leader(&self, li: usize, ci: usize) -> Option<char> {
        // The stop a tab goes to is the first one past where it starts, as in `next_tab`; for a
        // right, centre or decimal stop that is past the tab's own end.
        let line = &self.lines[li];
        let x_start = line.xs[ci - line.start] + self.line_origin(li);
        self.fmt
            .tabs
            .iter()
            .find(|t| t.pos > x_start + 0.5)
            .and_then(|t| t.leader)
    }

    /// Lines are measured from the content box; tab positions from the left indent.
    fn line_origin(&self, _li: usize) -> f64 {
        0.0
    }

    fn draw_leader(&self, c: &Cluster, leader: char, x0: f64, w: f64, base: f64, out: &mut Vec<Item>) {
        let font = &self.shaped.fonts[c.font];
        let Some(gid) = font.face.glyph(leader) else {
            return;
        };
        let adv = font.advance(font.face.advance(gid));
        if adv <= 0.0 || w < adv * 2.0 {
            return;
        }
        // Leaders sit on a grid of their own width, as Writer draws them.
        let start = ((x0 / adv).ceil()) * adv;
        let mut glyphs = Vec::new();
        let mut text = String::new();
        let mut x = start;
        while x + adv <= x0 + w + 0.01 {
            let t0 = text.len() as u32;
            text.push(leader);
            glyphs.push(Glyph {
                id: gid,
                x: (x - start) / 20.0,
                y: 0.0,
                advance: adv / 20.0,
                text: (t0, text.len() as u32),
            });
            x += adv;
        }
        if glyphs.is_empty() {
            return;
        }
        let fmt = &self.fmts[c.fmt];
        out.push(Item::Glyphs(GlyphRun {
            face: font.face.clone(),
            size: font.size,
            color: fmt.color.unwrap_or(Color::BLACK),
            x: start / 20.0,
            y: base / 20.0,
            glyphs,
            text,
        }));
    }
}

/// What a page number or page count field shows on page `page` of `count`.
pub fn page_field_text(e: &Element, page: u32, count: u32, default_format: &str) -> Option<String> {
    let f = e.attr("style:num-format").unwrap_or(default_format);
    match e.name.as_str() {
        "text:page-number" => {
            let adjust: i64 = e
                .attr("text:page-adjust")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let n = match e.attr("text:select-page") {
                Some("previous") => i64::from(page) - 1,
                Some("next") => i64::from(page) + 1,
                _ => i64::from(page),
            } + adjust;
            if n < 1 || (e.attr("text:select-page") == Some("next") && n > i64::from(count)) {
                Some(String::new())
            } else {
                Some(format_number(n as u32, f, false))
            }
        }
        "text:page-count" => Some(format_number(count, f, false)),
        _ => None,
    }
}

pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect {
        x: x / 20.0,
        y: y / 20.0,
        w: w / 20.0,
        h: h / 20.0,
    }
}

fn line(x0: f64, y0: f64, x1: f64, y1: f64, width: f64, color: Color) -> Item {
    Item::Line {
        x0: x0 / 20.0,
        y0: y0 / 20.0,
        x1: x1 / 20.0,
        y1: y1 / 20.0,
        width: width / 20.0,
        color,
    }
}

/// Draws a box's borders inside the rectangle `x, y, w, h` (twips).
#[allow(clippy::too_many_arguments)]
pub fn draw_borders(
    b: &BoxFmt,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    top: bool,
    bottom: bool,
    out: &mut Vec<Item>,
) {
    let [t, bo, l, r] = b.border;
    if let Some(e) = t.filter(|_| top) {
        out.push(line(
            x,
            y + e.width / 2.0,
            x + w,
            y + e.width / 2.0,
            e.width,
            e.color,
        ));
    }
    if let Some(e) = bo.filter(|_| bottom) {
        out.push(line(
            x,
            y + h - e.width / 2.0,
            x + w,
            y + h - e.width / 2.0,
            e.width,
            e.color,
        ));
    }
    if let Some(e) = l {
        out.push(line(
            x + e.width / 2.0,
            y,
            x + e.width / 2.0,
            y + h,
            e.width,
            e.color,
        ));
    }
    if let Some(e) = r {
        out.push(line(
            x + w - e.width / 2.0,
            y,
            x + w - e.width / 2.0,
            y + h,
            e.width,
            e.color,
        ));
    }
}

fn decorate(fmt: &CharFmt, font: &SizedFont, x0: f64, x1: f64, y: f64, color: Color, out: &mut Vec<Item>) {
    if x1 <= x0 {
        return;
    }
    let m = font.face.metrics;
    let s = font.size * 20.0 / f64::from(m.units_per_em.max(1));
    if fmt.underline {
        let th = (f64::from(m.underline_thickness) * s).max(10.0);
        let pos = -f64::from(m.underline_position) * s;
        let c = fmt.underline_color.unwrap_or(color);
        out.push(line(x0, y + pos, x1, y + pos, th, c));
        if fmt.double_underline {
            out.push(line(x0, y + pos + th * 2.0, x1, y + pos + th * 2.0, th, c));
        }
    }
    if fmt.strike {
        let th = (f64::from(m.strikeout_thickness) * s).max(10.0);
        let pos = if m.strikeout_position != 0 {
            f64::from(m.strikeout_position) * s
        } else {
            f64::from(m.x_height) * s / 2.0
        };
        out.push(line(x0, y - pos, x1, y - pos, th, color));
    }
}

/// Gathers a paragraph's text and formats.
struct Builder<'a, 'c> {
    ctx: &'c Ctx<'a>,
    para_chain: Vec<&'a Element>,
    text: String,
    segs: Vec<Segment>,
    fmts: Vec<CharFmt>,
    fmt_keys: HashMap<Vec<String>, usize>,
    notes: Vec<Note>,
    objects: Vec<Object>,
    page_fields: bool,
    /// The model offset the next content starts at; `None` while labels are pushed.
    model: Option<usize>,
    src: Vec<Src>,
}

impl<'a, 'c> Builder<'a, 'c> {
    /// Records that the text pushed since byte `from` stands for `width` model characters.
    fn mark(&mut self, from: usize, atom: bool, width: usize) {
        let Some(m) = self.model else { return };
        if self.text.len() > from {
            self.src.push(Src {
                start: from,
                end: self.text.len(),
                model: m,
                atom: atom.then_some(width),
            });
        }
        self.model = Some(m + width);
    }

    fn fmt_of(&mut self, extra: &[&'a Element], spans: &[&Attrs]) -> usize {
        let mut key: Vec<String> = extra
            .iter()
            .map(|e| format!("{:p}", *e as *const Element))
            .collect();
        for s in spans {
            key.push(attr(s, "text:style-name").unwrap_or("").to_string());
        }
        if let Some(&i) = self.fmt_keys.get(&key) {
            return i;
        }
        let mut chain: Vec<&Element> = extra.to_vec();
        chain.extend(char_chain(self.ctx.doc, spans, &self.para_chain));
        self.fmts.push(CharFmt::read(self.ctx.doc, &chain));
        let i = self.fmts.len() - 1;
        self.fmt_keys.insert(key, i);
        i
    }

    fn push(&mut self, s: &str, fmt: usize, kind: SegKind) {
        if s.is_empty() {
            return;
        }
        let start = self.text.len();
        self.text.push_str(s);
        self.segs.push(Segment {
            start,
            end: self.text.len(),
            fmt,
            kind,
        });
    }

    fn inlines(&mut self, content: &'a [Inline], spans: &mut Vec<&'a Attrs>) {
        for i in content {
            let from = self.text.len();
            match i {
                Inline::Text(t) => {
                    let f = self.fmt_of(&[], spans);
                    self.push(t, f, SegKind::Text);
                    self.mark(from, false, t.chars().count());
                }
                Inline::Tab => {
                    let f = self.fmt_of(&[], spans);
                    self.push("\t", f, SegKind::Tab);
                    self.mark(from, false, 1);
                }
                Inline::LineBreak => {
                    let f = self.fmt_of(&[], spans);
                    self.push("\u{2028}", f, SegKind::Break);
                    self.mark(from, false, 1);
                }
                Inline::Span(s) => {
                    spans.push(&s.attrs);
                    self.inlines(&s.content, spans);
                    spans.pop();
                }
                Inline::Atom(e) => {
                    self.atom(e, spans);
                    // Ruby shows its base text, character for character.
                    let shown = self.text[from..].chars().count();
                    let width = i.width();
                    self.mark(from, !(e.is("text:ruby") && shown == width), width);
                }
            }
        }
    }

    fn atom(&mut self, e: &'a Element, spans: &mut Vec<&'a Attrs>) {
        let name = e.name.as_str();
        if ZERO_WIDTH.contains(&name) {
            return;
        }
        match name {
            "text:page-number" | "text:page-count" => {
                self.page_fields = true;
                let s = page_field_text(e, self.ctx.page, self.ctx.page_count, &self.ctx.page_format)
                    .unwrap_or_default();
                let f = self.fmt_of(&[], spans);
                self.push(&s, f, SegKind::Text);
            }
            "text:note" => {
                let endnote = e.attr("text:note-class") == Some("endnote");
                let cit = e.child("text:note-citation");
                let citation = cit
                    .and_then(|c| c.attr("text:label").map(str::to_string))
                    .unwrap_or_else(|| cit.map(Element::text).unwrap_or_default());
                let body = e
                    .child("text:note-body")
                    .map(rso_odf::text::blocks_of)
                    .unwrap_or_default();
                let at = self.text.len();
                self.notes.push(Note {
                    endnote,
                    citation: citation.clone(),
                    body,
                    at,
                });
                let style = note_style(self.ctx.doc, endnote, "text:citation-style-name");
                let extra: Vec<&Element> = style;
                let f = if extra.is_empty() {
                    let f = self.fmt_of(&[], spans);
                    let mut cf = self.fmts[f].clone();
                    cf.escapement = 33.0;
                    cf.esc_size = 58.0;
                    self.fmts.push(cf);
                    self.fmts.len() - 1
                } else {
                    self.fmt_of(&extra, spans)
                };
                self.push(&citation, f, SegKind::Text);
            }
            "draw:a" => {
                for c in e.elements() {
                    self.atom(c, spans);
                }
            }
            "draw:frame" => {
                if e.attr("text:anchor-type") != Some("as-char") {
                    return;
                }
                let width = e.attr("svg:width").and_then(twips).unwrap_or(0.0);
                let height = e.attr("svg:height").and_then(twips).unwrap_or(0.0);
                let image = e
                    .child("draw:image")
                    .and_then(|i| i.attr("xlink:href"))
                    .and_then(|h| (self.ctx.resources)(h));
                let boxf = e
                    .attr("draw:style-name")
                    .and_then(|n| styles::style(self.ctx.doc, "graphic", n))
                    .map(|s| {
                        let chain = styles::chain(self.ctx.doc, "graphic", s.attr("style:name"));
                        BoxFmt::read(&chain, "style:graphic-properties")
                    })
                    .unwrap_or_default();
                self.objects.push(Object { image, boxf });
                let f = self.fmt_of(&[], spans);
                self.push(
                    "\u{FFFC}",
                    f,
                    SegKind::Object {
                        width,
                        height,
                        index: self.objects.len() - 1,
                    },
                );
            }
            "text:ruby" => {
                if let Some(b) = e.child("text:ruby-base") {
                    let f = self.fmt_of(&[], spans);
                    self.push(&b.text(), f, SegKind::Text);
                }
            }
            "office:annotation"
            | "text:hidden-text"
            | "text:hidden-paragraph"
            | "text:toc-mark"
            | "text:toc-mark-start"
            | "text:toc-mark-end"
            | "text:alphabetical-index-mark"
            | "text:alphabetical-index-mark-start"
            | "text:alphabetical-index-mark-end"
            | "text:user-index-mark"
            | "text:bibliography-mark" => {}
            n if n.starts_with("draw:") || n.starts_with("dr3d:") || n.starts_with("form:") => {}
            _ => {
                // Fields keep the text Writer last showed for them.
                let t = e.text();
                let f = self.fmt_of(&[], spans);
                self.push(&t, f, SegKind::Text);
            }
        }
    }
}

/// The styles a note's citation or body takes, from the notes configuration.
pub fn note_style<'a>(doc: &'a TextDocument, endnote: bool, which: &str) -> Vec<&'a Element> {
    let class = if endnote { "endnote" } else { "footnote" };
    let conf = styles::named(doc).and_then(|n| {
        n.elements()
            .find(|e| e.is("text:notes-configuration") && e.attr("text:note-class") == Some(class))
    });
    let family = if which == "text:citation-style-name" {
        "text"
    } else {
        "paragraph"
    };
    let default = match (endnote, family) {
        (false, "text") => "Footnote_20_anchor",
        (true, "text") => "Endnote_20_anchor",
        (false, _) => "Footnote",
        (true, _) => "Endnote",
    };
    let name = conf.and_then(|c| c.attr(which)).unwrap_or(default);
    let chain = styles::chain(doc, family, Some(name));
    if styles::style(doc, family, name).is_none() {
        return Vec::new();
    }
    // Only the named style and its parents, not the family default.
    chain.into_iter().filter(|e| e.is("style:style")).collect()
}

/// How a list label is followed.
enum Follow {
    Tab(Option<f64>),
    /// The older list layout: the text starts at the indent, or this far after the label if that
    /// is further.
    Gap(f64),
    Space,
    Nothing,
}

/// List indentation and label for a paragraph in a list.
fn list_layout<'a>(
    doc: &'a TextDocument,
    place: &Place,
    pfmt: &mut ParaFmt,
    own_indent: bool,
) -> Option<(&'a Element, Follow)> {
    let list = match &place.style {
        Some(s) => styles::list_style(doc, s)?,
        None => styles::outline_style(doc)?,
    };
    let lvl = styles::level_style(list, place.level)?;
    let props = lvl.child("style:list-level-properties");
    let mode = props.and_then(|p| p.attr("text:list-level-position-and-space-mode"));
    if mode == Some("label-alignment") {
        let la = props.and_then(|p| p.child("style:list-level-label-alignment"));
        let g = |n: &str| la.and_then(|a| a.attr(n)).and_then(twips);
        if !own_indent {
            pfmt.left = g("fo:margin-left").unwrap_or(0.0);
            pfmt.indent = g("fo:text-indent").unwrap_or(0.0);
        }
        let follow = match la.and_then(|a| a.attr("text:label-followed-by")) {
            Some("space") => Follow::Space,
            Some("nothing") => Follow::Nothing,
            _ => Follow::Tab(g("text:list-tab-stop-position").map(|p| p - pfmt.left)),
        };
        Some((lvl, follow))
    } else {
        let g = |n: &str| props.and_then(|p| p.attr(n)).and_then(twips).unwrap_or(0.0);
        let before = g("text:space-before");
        let min_w = g("text:min-label-width");
        if place.style.is_some() || min_w > 0.0 || before > 0.0 {
            pfmt.left += before + min_w;
            pfmt.indent = -min_w;
        }
        // The text follows the label after at least the minimum distance, and no sooner than the
        // indent.
        Some((lvl, Follow::Gap(g("text:min-label-distance"))))
    }
}

/// Lays out a paragraph in a frame `width` twips wide.
pub fn layout(
    ctx: &Ctx<'_>,
    p: &Paragraph,
    list: Option<&(Option<Label>, Option<Place>)>,
    width: f64,
    prefix: Option<(&str, &[&Element])>,
) -> ParaBox {
    let doc = ctx.doc;
    let pchain = para_chain(doc, p);
    let mut pfmt = ParaFmt::read(doc, &pchain);
    pfmt.style_name = p.style_name().map(str::to_string);
    // The paragraph's own automatic style setting indents wins over its list's.
    let own_indent = p
        .style_name()
        .is_some_and(|n| styles::is_automatic(doc, "paragraph", n))
        && pchain.first().is_some_and(|s| {
            s.child("style:paragraph-properties")
                .is_some_and(|pp| pp.attr("fo:margin-left").is_some())
        });
    let mut b = Builder {
        ctx,
        para_chain: pchain.clone(),
        text: String::new(),
        segs: Vec::new(),
        fmts: Vec::new(),
        fmt_keys: HashMap::new(),
        notes: Vec::new(),
        objects: Vec::new(),
        page_fields: false,
        model: None,
        src: Vec::new(),
    };
    let mut label_tab: Option<(f64, Option<f64>)> = None;
    if let Some((label, Some(place))) = list
        && let Some((lvl, follow)) = list_layout(doc, place, &mut pfmt, own_indent)
        && let Some(label) = label
    {
        let mut extra: Vec<&Element> = vec![lvl];
        if let Some(ts) = lvl
            .attr("text:style-name")
            .and_then(|n| styles::style(doc, "text", n))
        {
            extra.extend(
                styles::chain(doc, "text", ts.attr("style:name"))
                    .into_iter()
                    .filter(|e| e.is("style:style")),
            );
        }
        let f = b.fmt_of(&extra, &[]);
        if label.bullet {
            // Bullets in symbol fonts we don't carry draw from the text font.
            let fam = &b.fmts[f].western.family;
            if fam.eq_ignore_ascii_case("OpenSymbol") || fam.eq_ignore_ascii_case("StarSymbol") {
                let mut cf = b.fmts[f].clone();
                cf.western.family = "DejaVu Sans".to_string();
                b.fmts.push(cf);
                let nf = b.fmts.len() - 1;
                b.push(&label.text, nf, SegKind::Text);
            } else {
                b.push(&label.text, f, SegKind::Text);
            }
        } else {
            b.push(&label.text, f, SegKind::Text);
        }
        match follow {
            Follow::Tab(pos) => {
                label_tab = pos.map(|p| (p, None));
                b.push("\t", f, SegKind::Tab);
            }
            Follow::Gap(gap) => {
                label_tab = Some((0.0, Some(gap)));
                b.push("\t", f, SegKind::Tab);
            }
            Follow::Space => b.push(" ", f, SegKind::Text),
            Follow::Nothing => {}
        }
    }
    if let Some((text, chain)) = prefix {
        let f = b.fmt_of(chain, &[]);
        b.push(text, f, SegKind::Text);
    }
    let mut spans = Vec::new();
    b.model = Some(0);
    b.inlines(&p.content, &mut spans);
    let model_len = b.model.unwrap_or(0);
    let end_fmt = b.fmt_of(&[], &[]);
    let Builder {
        text,
        segs,
        fmts,
        notes,
        objects,
        page_fields,
        src,
        ..
    } = b;
    let mut shaped = shape::shape(ctx.db, ctx.device, &text, &segs, &fmts);
    let mut end_font = {
        let f = &fmts[end_fmt];
        SizedFont::new(
            shape::face_for(ctx.db, f, fmt::ScriptKind::Western),
            f.western.size,
            ctx.device,
        )
    };
    if !ctx.external_leading {
        end_font.leading = 0.0;
        for f in &mut shaped.fonts {
            f.leading = 0.0;
        }
    }
    if !ctx.tabs_relative_to_indent {
        // Tab positions count from the frame's edge: move them to the indent's frame.
        for t in &mut pfmt.tabs {
            t.pos -= pfmt.left;
        }
    }
    let mut pb = ParaBox {
        fmt: pfmt,
        shaped,
        fmts,
        lines: Vec::new(),
        notes,
        objects,
        width,
        page_fields,
        style: p.style_name().map(str::to_string),
        key: p as *const Paragraph as usize,
        src,
    };
    break_lines(&mut pb, &end_font, label_tab);
    map_carets(&mut pb, model_len);
    pb
}

/// Works out each line's model offsets and the caret's x at each of them.
fn map_carets(pb: &mut ParaBox, model_len: usize) {
    let text = &pb.shaped.text;
    let cl = &pb.shaped.clusters;
    let mut prev_end = 0;
    for line in &mut pb.lines {
        let mut pts: Vec<(usize, f64)> = Vec::new();
        for i in line.start..line.end {
            let c = &cl[i];
            let x0 = line.xs[i - line.start];
            let w = line.widths[i - line.start];
            let Some(s) = pb.src.iter().find(|s| s.start <= c.start && c.start < s.end) else {
                continue;
            };
            match s.atom {
                None => {
                    let m0 = s.model + text[s.start..c.start].chars().count();
                    let n = text[c.start..c.end.min(s.end)].chars().count().max(1);
                    for k in 0..n {
                        pts.push((m0 + k, x0 + w * k as f64 / n as f64));
                    }
                    pts.push((m0 + n, x0 + w));
                }
                Some(width) => {
                    if c.start == s.start {
                        pts.push((s.model, x0));
                    }
                    if c.end >= s.end {
                        pts.push((s.model + width, x0 + w));
                    }
                }
            }
        }
        let (ms, me) = match (pts.iter().map(|p| p.0).min(), pts.iter().map(|p| p.0).max()) {
            (Some(a), Some(b)) => (a, b),
            _ => (prev_end, prev_end),
        };
        let mut carets = vec![f64::NAN; me - ms + 1];
        for (m, x) in pts {
            let c = &mut carets[m - ms];
            if c.is_nan() {
                *c = x;
            }
        }
        let mut last = line.origin;
        for c in &mut carets {
            if c.is_nan() {
                *c = last;
            }
            last = *c;
        }
        line.model = (ms, me);
        line.carets = carets;
        prev_end = me;
    }
    // Characters that show nothing at the paragraph's end belong to its last line.
    if let Some(last) = pb.lines.last_mut()
        && last.model.1 < model_len
    {
        let x = last.carets.last().copied().unwrap_or(last.origin);
        last.carets.resize(model_len - last.model.0 + 1, x);
        last.model.1 = model_len;
    }
}

/// Lays out a paragraph made of a label and plain text, as for a note's number.
fn break_points(text: &str) -> Vec<bool> {
    let mut ok = vec![false; text.len() + 1];
    let seg = LineSegmenter::new_auto(LineBreakOptions::default());
    for b in seg.segment_str(text) {
        if b <= text.len() {
            ok[b] = true;
        }
    }
    ok
}

fn next_tab(
    fmt: &ParaFmt,
    x: f64,
    label_tab: Option<(f64, Option<f64>)>,
    first: bool,
) -> (f64, TabKind, char) {
    if let Some((p, gap)) = label_tab {
        if let Some(gap) = gap {
            return (p.max(x + gap), TabKind::Left, '.');
        }
        if p > x + 0.5 {
            return (p, TabKind::Left, '.');
        }
    }
    if first && fmt.indent < 0.0 && x < -0.5 {
        // A hanging indent has a tab stop at the left margin.
        return (0.0, TabKind::Left, '.');
    }
    if let Some(t) = fmt.tabs.iter().find(|t| t.pos > x + 0.5) {
        return (t.pos, t.kind, t.ch);
    }
    let d = if fmt.tab_distance > 0.0 {
        fmt.tab_distance
    } else {
        709.0
    };
    let last_user = fmt.tabs.last().map_or(f64::MIN, |t: &TabStop| t.pos);
    let mut n = ((x.max(last_user) + 0.5) / d).floor() + 1.0;
    if n * d <= x + 0.5 {
        n += 1.0;
    }
    (n * d, TabKind::Left, '.')
}

fn break_lines(pb: &mut ParaBox, end_font: &SizedFont, label_tab: Option<(f64, Option<f64>)>) {
    let avail = pb.width - pb.fmt.left - pb.fmt.right - pb.fmt.boxf.left() - pb.fmt.boxf.right();
    let avail = avail.max(1.0);
    let breaks = break_points(&pb.shaped.text);
    let n = pb.shaped.clusters.len();
    let mut start = 0;
    let mut first = true;
    let mut lines = Vec::new();
    loop {
        let indent = if first { pb.fmt.indent } else { 0.0 };
        let width = avail - indent;
        // Greedy fill.
        let mut x = indent;
        let mut last_break: Option<usize> = None;
        let mut end = start;
        let mut forced = false;
        let cl = &pb.shaped.clusters;
        while end < n {
            let c = &cl[end];
            if end > start && breaks.get(c.start).copied().unwrap_or(false) && c.kind != Kind::Space {
                last_break = Some(end);
            }
            let w = match c.kind {
                Kind::Tab => {
                    let (pos, kind, ch) = next_tab(&pb.fmt, x, if first { label_tab } else { None }, first);
                    // Right, centred and decimal tabs pull the text after them back, up to the
                    // next tab or break.
                    let mut seg = 0.0;
                    let mut before: Option<f64> = None;
                    for d in &cl[end + 1..] {
                        if matches!(d.kind, Kind::Tab | Kind::Break) {
                            break;
                        }
                        if before.is_none() && pb.shaped.text[d.start..d.end].contains(ch) {
                            before = Some(seg);
                        }
                        seg += d.width;
                    }
                    let pull = match kind {
                        TabKind::Left => 0.0,
                        TabKind::Right => seg,
                        TabKind::Center => seg / 2.0,
                        TabKind::Decimal => before.unwrap_or(seg),
                    };
                    (pos - x - pull).max(0.0)
                }
                _ => c.width,
            };
            if c.kind == Kind::Break {
                end += 1;
                forced = true;
                break;
            }
            if c.kind != Kind::Space && x + w > indent + width + 0.5 && end > start {
                break;
            }
            x += w;
            end += 1;
        }
        if end < n && !forced {
            // Overflowed: go back to the last break opportunity, if any.
            if let Some(b) = last_break.filter(|b| *b > start) {
                end = b;
            }
            // Spaces at the end of a line hang in the margin.
            while end < n && cl[end].kind == Kind::Space {
                end += 1;
            }
        }
        if end == start {
            end = (start + 1).min(n);
        }
        let last = end >= n;
        let line = place_line(pb, start, end, first, last || forced, label_tab, avail, end_font);
        lines.push(line);
        start = end;
        first = false;
        if start >= n {
            break;
        }
    }
    if lines.is_empty() || n == 0 {
        lines.clear();
        lines.push(place_line(pb, 0, 0, true, true, label_tab, avail, end_font));
    }
    // A manual break at the very end leaves an empty last line, as in Writer.
    if n > 0 && pb.shaped.clusters[n - 1].kind == Kind::Break {
        lines.push(place_line(pb, n, n, false, true, None, avail, end_font));
    }
    pb.lines = lines;
}

#[allow(clippy::too_many_arguments)]
fn place_line(
    pb: &ParaBox,
    start: usize,
    end: usize,
    first: bool,
    last: bool,
    label_tab: Option<(f64, Option<f64>)>,
    avail: f64,
    end_font: &SizedFont,
) -> Line {
    let cl = &pb.shaped.clusters;
    let fmt = &pb.fmt;
    let indent = if first { fmt.indent } else { 0.0 };
    let mut widths: Vec<f64> = cl[start..end].iter().map(|c| c.width).collect();
    let mut xs = vec![0.0; end - start];
    // Tabs, segment by segment.
    let mut x = indent;
    let mut i = start;
    while i < end {
        let c = &cl[i];
        if c.kind == Kind::Tab {
            let (pos, kind, ch) = next_tab(fmt, x, if first { label_tab } else { None }, first);
            // The text after the tab up to the next tab or the line's end.
            let mut j = i + 1;
            let mut seg = 0.0;
            let mut before_char: Option<f64> = None;
            while j < end && cl[j].kind != Kind::Tab {
                if kind == TabKind::Decimal
                    && before_char.is_none()
                    && pb.shaped.text[cl[j].start..cl[j].end].contains(ch)
                {
                    before_char = Some(seg);
                }
                seg += cl[j].width;
                j += 1;
            }
            let mut k = j;
            while k > i + 1 && cl[k - 1].kind == Kind::Space {
                k -= 1;
                seg -= cl[k].width;
            }
            let w = match kind {
                TabKind::Left => pos - x,
                TabKind::Right => pos - x - seg,
                TabKind::Center => pos - x - seg / 2.0,
                TabKind::Decimal => pos - x - before_char.unwrap_or(seg),
            };
            widths[i - start] = w.max(0.0);
        }
        xs[i - start] = x;
        x += widths[i - start];
        i += 1;
    }
    // Width without trailing spaces and breaks.
    let mut used_end = end;
    while used_end > start && matches!(cl[used_end - 1].kind, Kind::Space | Kind::Break) {
        used_end -= 1;
    }
    let used = if used_end > start {
        xs[used_end - 1 - start] + widths[used_end - 1 - start]
    } else {
        indent
    };
    let free = (avail - used).max(0.0);
    let ends_with_break = end > start && cl[end - 1].kind == Kind::Break;
    let align = if last && !ends_with_break {
        if fmt.align == Align::Justify {
            fmt.align_last
        } else {
            fmt.align
        }
    } else {
        fmt.align
    };
    let last_tab = (start..used_end).rev().find(|&k| cl[k].kind == Kind::Tab);
    let origin = indent
        + match align {
            Align::End => free,
            Align::Center => free / 2.0,
            Align::Start | Align::Justify => 0.0,
        };
    match align {
        Align::Start => {}
        Align::End | Align::Center => {
            let shift = if align == Align::End { free } else { free / 2.0 };
            for v in &mut xs {
                *v += shift;
            }
        }
        Align::Justify => {
            // Only spaces after the last tab stretch.
            let from = last_tab.map_or(start, |t| t + 1);
            let spaces: Vec<usize> = (from..used_end).filter(|&k| cl[k].kind == Kind::Space).collect();
            if !spaces.is_empty() && free > 0.0 {
                let add = free / spaces.len() as f64;
                let mut shift = 0.0;
                for k in start..end {
                    xs[k - start] += shift;
                    if spaces.contains(&k) {
                        widths[k - start] += add;
                        shift += add;
                    }
                }
            }
        }
    }
    // Height.
    let mut asc: f64 = 0.0;
    let mut desc: f64 = 0.0;
    let mut any = false;
    for c in &cl[start..end] {
        match c.kind {
            Kind::Object { height, .. } => {
                asc = asc.max(height + c.rise);
                any = true;
            }
            Kind::Hidden => {}
            _ => {
                let f = &pb.shaped.fonts[c.font];
                asc = asc.max(f.ascent + c.rise);
                desc = desc.max(f.descent + f.leading - c.rise);
                any = true;
            }
        }
    }
    if !any {
        asc = end_font.ascent;
        desc = end_font.descent + end_font.leading;
    }
    let natural = asc + desc;
    let (height, ascent) = match fmt.spacing {
        LineSpacing::Single => (natural, asc),
        LineSpacing::Prop(p) => {
            let p = if p < 50.0 {
                if p == 0.0 { 100.0 } else { 50.0 }
            } else {
                p
            };
            ((natural * p / 100.0).max(1.0), asc)
        }
        LineSpacing::Fixed(v) => (v, (v * 4.0 / 5.0).max(0.0)),
        LineSpacing::AtLeast(v) => {
            if v > natural {
                (v, asc + (v - natural))
            } else {
                (natural, asc)
            }
        }
        LineSpacing::Leading(v) => (natural + v, asc),
    };
    let notes = pb
        .notes
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            let s = cl.get(start).map_or(usize::MAX, |c| c.start);
            let e = if end > start { cl[end - 1].end } else { 0 };
            n.at >= s && n.at < e
        })
        .map(|(i, _)| i)
        .collect();
    Line {
        start,
        end,
        xs,
        widths,
        ascent,
        height,
        notes,
        origin,
        model: (0, 0),
        carets: Vec::new(),
    }
}
