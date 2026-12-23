//! Formatting in effect for text, paragraphs, pages, tables and cells, read from ODF style
//! properties along each style's chain of parents (nearest first), as Writer's attribute sets
//! inherit them.
//!
//! Lengths come out in twips, as Writer keeps them.

use rso_fonts::Generic;
use rso_model_core::{Element, units};
use rso_model_text::model::{Attrs, attr};
use rso_model_text::{Paragraph, TextDocument, styles};
use rso_scene::Color;

/// An ODF length in twips, rounded as Writer's import rounds it.
pub fn twips(s: &str) -> Option<f64> {
    let mm100 = units::parse_length(s)?;
    Some((mm100 as f64 * 1440.0 / 2540.0).round())
}

/// The first value of `name` on the `group` properties element along `chain`.
pub fn prop<'a>(chain: &[&'a Element], group: &str, name: &str) -> Option<&'a str> {
    chain
        .iter()
        .find_map(|s| s.child(group).and_then(|g| g.attr(name)))
}

fn prop_len(chain: &[&Element], group: &str, name: &str) -> Option<f64> {
    prop(chain, group, name).and_then(twips)
}

pub fn color(s: &str) -> Option<Color> {
    let v = units::parse_color(s)?;
    Some(Color::from_u32(v as u32))
}

/// A border edge: its width in twips and colour.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Edge {
    pub width: f64,
    pub color: Color,
    /// Double lines, drawn as two.
    pub double: bool,
}

impl Edge {
    /// Parses `0.06pt solid #000000`.
    pub fn parse(s: &str) -> Option<Edge> {
        let mut width = None;
        let mut col = Color::BLACK;
        let mut double = false;
        let mut none = false;
        for part in s.split_whitespace() {
            match part {
                "none" | "hidden" => none = true,
                "double" => double = true,
                "solid" | "dotted" | "dashed" | "groove" | "ridge" | "inset" | "outset" => {}
                "thin" => width = Some(1.0),
                "medium" => width = Some(2.0 * 20.0 / 2.0),
                "thick" => width = Some(5.0 * 20.0 / 2.0),
                p if p.starts_with('#') => col = color(p).unwrap_or(Color::BLACK),
                p => {
                    if let Some(w) = twips(p) {
                        width = Some(w.max(1.0));
                    }
                }
            }
        }
        if none {
            return None;
        }
        Some(Edge {
            width: width?,
            color: col,
            double,
        })
    }
}

/// Borders and padding of a box.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct BoxFmt {
    /// Top, bottom, left, right.
    pub border: [Option<Edge>; 4],
    pub padding: [f64; 4],
    pub background: Option<Color>,
    pub shadow: Option<(Color, f64, f64)>,
}

const SIDES: [&str; 4] = ["top", "bottom", "left", "right"];

impl BoxFmt {
    pub fn read(chain: &[&Element], group: &str) -> BoxFmt {
        let mut b = BoxFmt::default();
        let all = prop(chain, group, "fo:border");
        let pad = prop_len(chain, group, "fo:padding");
        for (i, side) in SIDES.iter().enumerate() {
            let own = prop(chain, group, &format!("fo:border-{side}"));
            b.border[i] = own.or(all).and_then(Edge::parse);
            b.padding[i] = prop_len(chain, group, &format!("fo:padding-{side}"))
                .or(pad)
                .unwrap_or(0.0);
            if b.border[i].is_some()
                && let Some(lw) = prop(chain, group, &format!("style:border-line-width-{side}"))
                    .or_else(|| prop(chain, group, "style:border-line-width"))
            {
                let w: f64 = lw.split_whitespace().filter_map(twips).sum();
                if let Some(e) = b.border[i].as_mut()
                    && w > 0.0
                {
                    e.width = w;
                }
            }
        }
        b.background = prop(chain, group, "fo:background-color").and_then(color);
        if let Some(s) = prop(chain, group, "style:shadow")
            && s != "none"
        {
            let mut parts = s.split_whitespace();
            let c = parts.next().and_then(color).unwrap_or(Color::rgb(128, 128, 128));
            let dx = parts.next().and_then(twips).unwrap_or(0.0);
            let dy = parts.next().and_then(twips).unwrap_or(0.0);
            b.shadow = Some((c, dx, dy));
        }
        b
    }

    pub fn top(&self) -> f64 {
        self.border[0].map_or(0.0, |e| e.width) + self.padding[0]
    }
    pub fn bottom(&self) -> f64 {
        self.border[1].map_or(0.0, |e| e.width) + self.padding[1]
    }
    pub fn left(&self) -> f64 {
        self.border[2].map_or(0.0, |e| e.width) + self.padding[2]
    }
    pub fn right(&self) -> f64 {
        self.border[3].map_or(0.0, |e| e.width) + self.padding[3]
    }
    pub fn has_border(&self) -> bool {
        self.border.iter().any(Option::is_some)
    }
}

/// Which script's font a character takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScriptKind {
    Western,
    Asian,
    Complex,
}

impl ScriptKind {
    pub fn of(c: char) -> ScriptKind {
        let u = c as u32;
        match u {
            0x0590..=0x08FF
            | 0x0900..=0x0DFF
            | 0x0E00..=0x0EFF
            | 0x0F00..=0x0FFF
            | 0x1000..=0x109F
            | 0x1780..=0x17FF
            | 0xFB1D..=0xFDFF
            | 0xFE70..=0xFEFF => ScriptKind::Complex,
            0x1100..=0x11FF
            | 0x2E80..=0x2FFF
            | 0x3000..=0x30FF
            | 0x3100..=0x31FF
            | 0x3200..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xA960..=0xA97F
            | 0xAC00..=0xD7FF
            | 0xF900..=0xFAFF
            | 0xFE30..=0xFE4F
            | 0xFF00..=0xFFEF
            | 0x20000..=0x3FFFF => ScriptKind::Asian,
            _ => ScriptKind::Western,
        }
    }
}

/// The font for one script.
#[derive(Clone, Debug, PartialEq)]
pub struct FontSpec {
    pub family: String,
    pub generic: Generic,
    /// In points.
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Caps {
    #[default]
    None,
    Upper,
    Lower,
    Capitalize,
    SmallCaps,
}

/// Character formatting.
#[derive(Clone, Debug, PartialEq)]
pub struct CharFmt {
    pub western: FontSpec,
    pub asian: FontSpec,
    pub complex: FontSpec,
    /// `None` is Writer's automatic colour (black on light backgrounds).
    pub color: Option<Color>,
    pub underline: bool,
    pub double_underline: bool,
    pub underline_color: Option<Color>,
    pub strike: bool,
    /// Raise (positive) or lower the text by this percentage of the font height.
    pub escapement: f64,
    /// The size of raised or lowered text, as a percentage.
    pub esc_size: f64,
    pub hidden: bool,
    pub caps: Caps,
    /// Extra space after each character, in twips.
    pub letter_spacing: f64,
    pub kerning: bool,
    pub highlight: Option<Color>,
    /// Horizontal scale, percent.
    pub scale: f64,
}

impl CharFmt {
    pub fn spec(&self, kind: ScriptKind) -> &FontSpec {
        match kind {
            ScriptKind::Western => &self.western,
            ScriptKind::Asian => &self.asian,
            ScriptKind::Complex => &self.complex,
        }
    }
}

/// The font size along a chain, following percentages to the parents.
fn font_size(chain: &[&Element], attr_name: &str) -> f64 {
    for (i, s) in chain.iter().enumerate() {
        if let Some(v) = s.child("style:text-properties").and_then(|t| t.attr(attr_name)) {
            let v = v.trim();
            if let Some(p) = v.strip_suffix('%') {
                let pct: f64 = p.trim().parse().unwrap_or(100.0);
                return font_size(&chain[i + 1..], attr_name) * pct / 100.0;
            }
            if let Some(pt) = units::parse_points(v) {
                return pt;
            }
        }
    }
    12.0
}

fn font_spec(doc: &TextDocument, chain: &[&Element], suffix: &str) -> FontSpec {
    let name_attr = format!("style:font-name{suffix}");
    let fam_attr = if suffix.is_empty() {
        "fo:font-family".to_string()
    } else {
        format!("style:font-family{suffix}")
    };
    let mut family = None;
    let mut generic = None;
    for s in chain {
        let Some(t) = s.child("style:text-properties") else {
            continue;
        };
        if let Some(n) = t.attr(&name_attr) {
            let decl = font_decl(doc, n);
            family = Some(
                decl.and_then(|d| d.attr("svg:font-family"))
                    .unwrap_or(n)
                    .trim_matches(['\'', '"'])
                    .to_string(),
            );
            generic = decl
                .and_then(|d| d.attr("style:font-family-generic"))
                .map(|g| Generic::from_odf(Some(g)));
            break;
        }
        if let Some(f) = t.attr(&fam_attr) {
            family = Some(
                f.split(',')
                    .next()
                    .unwrap_or(f)
                    .trim()
                    .trim_matches(['\'', '"'])
                    .to_string(),
            );
            generic = t
                .attr(&format!("style:font-family-generic{suffix}"))
                .map(|g| Generic::from_odf(Some(g)));
            break;
        }
    }
    let (weight_attr, style_attr) = if suffix.is_empty() {
        ("fo:font-weight".to_string(), "fo:font-style".to_string())
    } else {
        (
            format!("style:font-weight{suffix}"),
            format!("style:font-style{suffix}"),
        )
    };
    let weight = prop(chain, "style:text-properties", &weight_attr);
    let style = prop(chain, "style:text-properties", &style_attr);
    let size_attr = if suffix.is_empty() {
        "fo:font-size".to_string()
    } else {
        format!("style:font-size{suffix}")
    };
    FontSpec {
        family: family.unwrap_or_else(|| "Times New Roman".to_string()),
        generic: generic.unwrap_or(Generic::Other),
        size: font_size(chain, &size_attr),
        bold: weight.is_some_and(|w| w == "bold" || w.parse::<u32>().is_ok_and(|n| n >= 600)),
        italic: style.is_some_and(|s| s == "italic" || s == "oblique"),
    }
}

fn font_decl<'a>(doc: &'a TextDocument, name: &str) -> Option<&'a Element> {
    for root in [&doc.content.root, &doc.styles.root] {
        if let Some(decls) = root.child("office:font-face-decls")
            && let Some(f) = decls
                .elements()
                .find(|e| e.is("style:font-face") && e.attr("style:name") == Some(name))
        {
            return Some(f);
        }
    }
    None
}

impl CharFmt {
    pub fn read(doc: &TextDocument, chain: &[&Element]) -> CharFmt {
        let t = |n: &str| prop(chain, "style:text-properties", n);
        let underline = t("style:text-underline-style").is_some_and(|v| v != "none");
        let esc = t("style:text-position").unwrap_or("0% 100%");
        let mut parts = esc.split_whitespace();
        let first = parts.next().unwrap_or("0%");
        let escapement = match first {
            "super" => 33.0,
            "sub" => -33.0,
            p => p.trim_end_matches('%').parse().unwrap_or(0.0),
        };
        let esc_size = parts
            .next()
            .and_then(|p| p.trim_end_matches('%').parse().ok())
            .unwrap_or(if escapement != 0.0 { 58.0 } else { 100.0 });
        let caps = match (t("fo:text-transform"), t("fo:font-variant")) {
            (_, Some("small-caps")) => Caps::SmallCaps,
            (Some("uppercase"), _) => Caps::Upper,
            (Some("lowercase"), _) => Caps::Lower,
            (Some("capitalize"), _) => Caps::Capitalize,
            _ => Caps::None,
        };
        let fg = match t("fo:color") {
            _ if t("style:use-window-font-color") == Some("true") => None,
            Some(c) => color(c),
            None => None,
        };
        let highlight = t("fo:background-color").and_then(color);
        CharFmt {
            western: font_spec(doc, chain, ""),
            asian: font_spec(doc, chain, "-asian"),
            complex: font_spec(doc, chain, "-complex"),
            color: fg,
            underline,
            double_underline: t("style:text-underline-type") == Some("double"),
            underline_color: t("style:text-underline-color").and_then(color),
            strike: t("style:text-line-through-style").is_some_and(|v| v != "none"),
            escapement,
            esc_size,
            hidden: t("text:display") == Some("none"),
            caps,
            letter_spacing: t("fo:letter-spacing")
                .filter(|v| *v != "normal")
                .and_then(twips)
                .unwrap_or(0.0),
            kerning: t("style:letter-kerning") == Some("true"),
            highlight,
            scale: t("style:text-scale")
                .and_then(|v| v.trim_end_matches('%').parse().ok())
                .unwrap_or(100.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Start,
    End,
    Center,
    Justify,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum LineSpacing {
    #[default]
    Single,
    /// Percent of the font's line height.
    Prop(f64),
    /// Exactly this tall, in twips.
    Fixed(f64),
    AtLeast(f64),
    /// Extra space between lines, in twips.
    Leading(f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabKind {
    Left,
    Right,
    Center,
    Decimal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabStop {
    pub pos: f64,
    pub kind: TabKind,
    pub ch: char,
    pub leader: Option<char>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Break {
    #[default]
    None,
    Page,
    Column,
}

/// Paragraph formatting.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ParaFmt {
    pub left: f64,
    pub right: f64,
    pub indent: f64,
    pub top: f64,
    pub bottom: f64,
    pub align: Align,
    pub align_last: Align,
    pub spacing: LineSpacing,
    pub tabs: Vec<TabStop>,
    pub tab_distance: f64,
    pub break_before: Break,
    pub break_after: Break,
    pub keep_with_next: bool,
    pub keep_together: bool,
    pub widows: usize,
    pub orphans: usize,
    pub boxf: BoxFmt,
    pub master_page: Option<String>,
    pub page_number: Option<u32>,
    pub contextual: bool,
    pub style_name: Option<String>,
    pub rtl: bool,
}

fn align(v: Option<&str>, rtl: bool) -> Option<Align> {
    Some(match v? {
        "start" => Align::Start,
        "end" => Align::End,
        "left" => {
            if rtl {
                Align::End
            } else {
                Align::Start
            }
        }
        "right" => {
            if rtl {
                Align::Start
            } else {
                Align::End
            }
        }
        "center" => Align::Center,
        "justify" => Align::Justify,
        _ => return None,
    })
}

fn percent_or_len(v: &str, base: f64) -> Option<f64> {
    if let Some(p) = v.trim().strip_suffix('%') {
        return p.trim().parse::<f64>().ok().map(|p| base * p / 100.0);
    }
    twips(v)
}

/// A paragraph margin along the chain: a percentage is relative to the parent style's value.
fn para_len(chain: &[&Element], name: &str) -> f64 {
    for (i, s) in chain.iter().enumerate() {
        if let Some(v) = s.child("style:paragraph-properties").and_then(|p| p.attr(name)) {
            let base = para_len(&chain[i + 1..], name);
            if let Some(l) = percent_or_len(v, base) {
                return l;
            }
        }
    }
    0.0
}

impl ParaFmt {
    pub fn read(doc: &TextDocument, chain: &[&Element]) -> ParaFmt {
        let p = |n: &str| prop(chain, "style:paragraph-properties", n);
        let rtl = matches!(p("style:writing-mode"), Some("rl-tb" | "rl"));
        let spacing = if let Some(v) = p("fo:line-height") {
            if v == "normal" {
                LineSpacing::Single
            } else if let Some(pc) = v.strip_suffix('%') {
                let pc: f64 = pc.parse().unwrap_or(100.0);
                if (pc - 100.0).abs() < 0.01 {
                    LineSpacing::Single
                } else {
                    LineSpacing::Prop(pc)
                }
            } else {
                twips(v).map_or(LineSpacing::Single, LineSpacing::Fixed)
            }
        } else if let Some(v) = p("style:line-height-at-least").and_then(twips) {
            LineSpacing::AtLeast(v)
        } else if let Some(v) = p("style:line-spacing").and_then(twips) {
            LineSpacing::Leading(v)
        } else {
            LineSpacing::Single
        };
        let tabs_el = chain.iter().find_map(|s| {
            s.child("style:paragraph-properties")
                .and_then(|pp| pp.child("style:tab-stops"))
        });
        let mut tabs = Vec::new();
        if let Some(ts) = tabs_el {
            for t in ts.elements().filter(|e| e.is("style:tab-stop")) {
                let Some(pos) = t.attr("style:position").and_then(twips) else {
                    continue;
                };
                let kind = match t.attr("style:type") {
                    Some("right") => TabKind::Right,
                    Some("center") => TabKind::Center,
                    Some("char") => TabKind::Decimal,
                    _ => TabKind::Left,
                };
                let ch = t.attr("style:char").and_then(|c| c.chars().next()).unwrap_or('.');
                let leader = t
                    .attr("style:leader-text")
                    .and_then(|c| c.chars().next())
                    .filter(|c| *c != ' ')
                    .or_else(|| match t.attr("style:leader-style") {
                        Some("dotted") => Some('.'),
                        Some("solid") => Some('_'),
                        Some("dash") => Some('-'),
                        _ => None,
                    });
                tabs.push(TabStop {
                    pos,
                    kind,
                    ch,
                    leader,
                });
            }
            tabs.sort_by(|a, b| a.pos.total_cmp(&b.pos));
        }
        let brk = |v: Option<&str>| match v {
            Some("page") | Some("even-page") | Some("odd-page") => Break::Page,
            Some("column") => Break::Column,
            _ => Break::None,
        };
        let master_page = chain
            .first()
            .filter(|s| s.attr("style:family") == Some("paragraph"))
            .and_then(|_| chain.iter().find_map(|s| s.attr("style:master-page-name")))
            .filter(|m| !m.is_empty())
            .map(str::to_string);
        let _ = doc;
        ParaFmt {
            left: para_len(chain, "fo:margin-left"),
            right: para_len(chain, "fo:margin-right"),
            indent: if p("style:auto-text-indent") == Some("true") {
                0.0
            } else {
                para_len(chain, "fo:text-indent")
            },
            top: para_len(chain, "fo:margin-top"),
            bottom: para_len(chain, "fo:margin-bottom"),
            align: align(p("fo:text-align"), rtl).unwrap_or(Align::Start),
            align_last: align(p("fo:text-align-last"), rtl).unwrap_or(Align::Start),
            spacing,
            tabs,
            tab_distance: p("style:tab-stop-distance").and_then(twips).unwrap_or(709.0),
            break_before: brk(p("fo:break-before")),
            break_after: brk(p("fo:break-after")),
            keep_with_next: p("fo:keep-with-next") == Some("always"),
            keep_together: p("fo:keep-together") == Some("always"),
            widows: p("fo:widows").and_then(|v| v.parse().ok()).unwrap_or(0),
            orphans: p("fo:orphans").and_then(|v| v.parse().ok()).unwrap_or(0),
            boxf: BoxFmt::read(chain, "style:paragraph-properties"),
            master_page,
            page_number: p("style:page-number")
                .and_then(|v| v.parse().ok())
                .filter(|n| *n > 0),
            contextual: p("style:contextual-spacing") == Some("true"),
            style_name: None,
            rtl,
        }
    }
}

/// The chain of paragraph styles for a paragraph.
pub fn para_chain<'a>(doc: &'a TextDocument, p: &Paragraph) -> Vec<&'a Element> {
    styles::chain(doc, "paragraph", p.style_name())
}

/// The chain of styles for text inside spans `spans` (outermost first).
pub fn char_chain<'a>(doc: &'a TextDocument, spans: &[&Attrs], para: &[&'a Element]) -> Vec<&'a Element> {
    let mut out = Vec::new();
    for attrs in spans.iter().rev() {
        if let Some(name) = attr(attrs, "text:style-name") {
            out.extend(styles::chain(doc, "text", Some(name)));
        }
    }
    out.extend_from_slice(para);
    out
}

/// A page style: its page layout and the master page's headers and footers.
#[derive(Clone, Debug)]
pub struct PageStyle {
    pub name: String,
    pub width: f64,
    pub height: f64,
    /// Top, bottom, left, right.
    pub margin: [f64; 4],
    pub boxf: BoxFmt,
    pub header: Option<HeaderFooter>,
    pub footer: Option<HeaderFooter>,
    pub next: Option<String>,
    pub num_format: String,
    pub mirrored: bool,
    pub footnote_max: Option<f64>,
    pub sep: Separator,
    pub columns: usize,
    pub column_gap: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Separator {
    pub width: f64,
    /// Percent of the body width.
    pub rel_width: f64,
    pub color: Color,
    pub align: Align,
    pub before: f64,
    pub after: f64,
}

#[derive(Clone, Debug)]
pub struct HeaderFooter {
    /// The content element (`style:header`), and its version for left pages.
    pub content: Element,
    pub left: Option<Element>,
    pub min_height: f64,
    /// A fixed height when the layout gives `svg:height`.
    pub height: Option<f64>,
    /// The space between the header and the body (or the body and the footer).
    pub spacing: f64,
    pub margin_left: f64,
    pub margin_right: f64,
    pub boxf: BoxFmt,
    pub dynamic: bool,
}

/// The master page named `name`, or the document's default one.
pub fn master_page<'a>(doc: &'a TextDocument, name: Option<&str>) -> Option<&'a Element> {
    let ms = doc.styles.root.child("office:master-styles")?;
    let pages = || ms.elements().filter(|e| e.is("style:master-page"));
    if let Some(n) = name
        && let Some(p) = pages().find(|p| p.attr("style:name") == Some(n))
    {
        return Some(p);
    }
    pages()
        .find(|p| p.attr("style:name") == Some("Standard"))
        .or_else(|| pages().next())
}

pub fn page_style(doc: &TextDocument, name: Option<&str>) -> PageStyle {
    let mp = master_page(doc, name);
    let layout = mp.and_then(|m| m.attr("style:page-layout-name")).and_then(|n| {
        styles::styles_auto(doc)?
            .elements()
            .find(|e| e.is("style:page-layout") && e.attr("style:name") == Some(n))
    });
    let chain: Vec<&Element> = layout.into_iter().collect();
    let g = "style:page-layout-properties";
    let len = |n: &str, d: f64| prop_len(&chain, g, n).unwrap_or(d);
    let all = prop_len(&chain, g, "fo:margin");
    let m = |n: &str| prop_len(&chain, g, n).or(all).unwrap_or(1134.0);
    let hf = |kind: &str| -> Option<HeaderFooter> {
        let content = mp?.child(&format!("style:{kind}"))?;
        if content.attr("style:display") == Some("false") {
            return None;
        }
        let left = mp?
            .child(&format!("style:{kind}-left"))
            .filter(|l| l.attr("style:display") != Some("false"))
            .cloned();
        let st = layout.and_then(|l| l.child(&format!("style:{kind}-style")));
        let hchain: Vec<&Element> = st.into_iter().collect();
        let hg = "style:header-footer-properties";
        let spacing_attr = if kind == "header" {
            "fo:margin-bottom"
        } else {
            "fo:margin-top"
        };
        Some(HeaderFooter {
            content: content.clone(),
            left,
            min_height: prop_len(&hchain, hg, "fo:min-height").unwrap_or(0.0),
            height: prop_len(&hchain, hg, "svg:height"),
            spacing: prop_len(&hchain, hg, spacing_attr).unwrap_or(0.0),
            margin_left: prop_len(&hchain, hg, "fo:margin-left").unwrap_or(0.0),
            margin_right: prop_len(&hchain, hg, "fo:margin-right").unwrap_or(0.0),
            boxf: BoxFmt::read(&hchain, hg),
            dynamic: prop(&hchain, hg, "style:dynamic-spacing") == Some("true"),
        })
    };
    let sep_el = layout
        .and_then(|l| l.child(g))
        .and_then(|p| p.child("style:footnote-sep"));
    let sa = |n: &str| sep_el.and_then(|s| s.attr(n));
    let sep = Separator {
        width: sa("style:width").and_then(twips).unwrap_or(14.0).max(0.0),
        rel_width: sa("style:rel-width")
            .and_then(|v| v.trim_end_matches('%').parse().ok())
            .unwrap_or(25.0),
        color: sa("style:color").and_then(color).unwrap_or(Color::BLACK),
        align: match sa("style:adjustment") {
            Some("center") => Align::Center,
            Some("right") => Align::End,
            _ => Align::Start,
        },
        before: sa("style:distance-before-sep").and_then(twips).unwrap_or(57.0),
        after: sa("style:distance-after-sep").and_then(twips).unwrap_or(57.0),
    };
    let cols = layout
        .and_then(|l| l.child(g))
        .and_then(|p| p.child("style:columns"));
    PageStyle {
        name: mp
            .and_then(|m| m.attr("style:name"))
            .unwrap_or("Standard")
            .to_string(),
        width: len("fo:page-width", 12240.0),
        height: len("fo:page-height", 15840.0),
        margin: [
            m("fo:margin-top"),
            m("fo:margin-bottom"),
            m("fo:margin-left"),
            m("fo:margin-right"),
        ],
        boxf: BoxFmt::read(&chain, g),
        header: hf("header"),
        footer: hf("footer"),
        next: mp
            .and_then(|m| m.attr("style:next-style-name"))
            .filter(|n| !n.is_empty())
            .map(str::to_string),
        num_format: prop(&chain, g, "style:num-format").unwrap_or("1").to_string(),
        mirrored: layout.and_then(|l| l.attr("style:page-usage")) == Some("mirrored"),
        footnote_max: prop_len(&chain, g, "style:footnote-max-height").filter(|h| *h > 0.0),
        sep,
        columns: cols
            .and_then(|c| c.attr("fo:column-count"))
            .and_then(|c| c.parse().ok())
            .unwrap_or(1)
            .max(1),
        column_gap: cols
            .and_then(|c| c.attr("fo:column-gap"))
            .and_then(twips)
            .unwrap_or(0.0),
    }
}
