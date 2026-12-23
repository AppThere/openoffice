//! Tables: column widths, rows sized to their cells, cell borders, padding and backgrounds.
//!
//! Ported in spirit from `main/sw/source/core/layout/tabfrm.cxx` and
//! `main/sw/source/filter/xml/xmltbli.cxx` (column widths).

use rso_model_core::Element;
use rso_model_text::model::{RowItem, Table, TablePart, attr};
use rso_model_text::styles;
use rso_scene::Item;

use crate::fmt::{BoxFmt, Break, prop, twips};
use crate::para::{draw_borders, rect};
use crate::{BlockBox, Compat, Flow};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VAlign {
    Top,
    Middle,
    Bottom,
}

#[derive(Clone, Debug)]
pub struct CellBox {
    pub x: f64,
    pub width: f64,
    pub rowspan: usize,
    pub boxf: BoxFmt,
    pub content: Vec<BlockBox>,
    pub content_h: f64,
    pub valign: VAlign,
}

#[derive(Clone, Debug)]
pub struct RowBox {
    pub height: f64,
    pub cells: Vec<CellBox>,
    /// Rows this one must stay with because a cell spans into them.
    pub joined: usize,
}

#[derive(Clone, Debug)]
pub struct TableBox {
    /// From the frame's left edge.
    pub x: f64,
    pub width: f64,
    pub rows: Vec<RowBox>,
    pub header_rows: usize,
    pub top: f64,
    pub bottom: f64,
    pub break_before: Break,
    pub break_after: Break,
    pub keep_with_next: bool,
    pub master_page: Option<String>,
    pub page_number: Option<u32>,
    pub background: Option<rso_scene::Color>,
}

impl TableBox {
    pub fn height(&self) -> f64 {
        self.rows.iter().map(|r| r.height).sum()
    }

    /// Draws rows `range` with the first one's top at `y`.
    pub fn render_rows(
        &self,
        range: std::ops::Range<usize>,
        frame_x: f64,
        y: f64,
        compat: Compat,
        out: &mut Vec<Item>,
    ) {
        let x0 = frame_x + self.x;
        let total: f64 = self.rows[range.clone()].iter().map(|r| r.height).sum();
        if let Some(bg) = self.background {
            out.push(Item::Fill {
                rect: rect(x0, y, self.width, total),
                color: bg,
            });
        }
        let mut ry = y;
        for ri in range.clone() {
            let row = &self.rows[ri];
            for c in &row.cells {
                let span_end = (ri + c.rowspan).min(range.end);
                let h: f64 = self.rows[ri..span_end].iter().map(|r| r.height).sum();
                let cx = x0 + c.x;
                if let Some(bg) = c.boxf.background {
                    out.push(Item::Fill {
                        rect: rect(cx, ry, c.width, h),
                        color: bg,
                    });
                }
                let inner = h - c.boxf.top() - c.boxf.bottom();
                let off = match c.valign {
                    VAlign::Top => 0.0,
                    VAlign::Middle => ((inner - c.content_h) / 2.0).max(0.0),
                    VAlign::Bottom => (inner - c.content_h).max(0.0),
                };
                crate::render_stack(
                    &c.content,
                    cx + c.boxf.left(),
                    ry + c.boxf.top() + off,
                    compat,
                    out,
                );
                draw_borders(&c.boxf, cx, ry, c.width, h, true, true, out);
            }
            ry += row.height;
        }
    }
}

fn columns(t: &Table) -> Vec<&Element> {
    fn walk<'a>(parts: &'a [TablePart], out: &mut Vec<&'a Element>) {
        for p in parts {
            match p {
                TablePart::Other(e) if e.is("table:table-column") => {
                    let n = e
                        .attr("table:number-columns-repeated")
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(1)
                        .min(1024);
                    for _ in 0..n {
                        out.push(e);
                    }
                }
                TablePart::Other(e)
                    if e.is("table:table-columns")
                        || e.is("table:table-header-columns")
                        || e.is("table:table-column-group") =>
                {
                    for c in e.elements().filter(|c| c.is("table:table-column")) {
                        let n = c
                            .attr("table:number-columns-repeated")
                            .and_then(|v| v.parse::<usize>().ok())
                            .unwrap_or(1)
                            .min(1024);
                        for _ in 0..n {
                            out.push(c);
                        }
                    }
                }
                TablePart::Group { parts, .. } => walk(parts, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&t.parts, &mut out);
    out
}

fn header_rows(t: &Table) -> usize {
    t.parts
        .iter()
        .filter_map(|p| match p {
            TablePart::Group { name, parts, .. } if name == "table:table-header-rows" => {
                Some(parts.iter().filter(|p| matches!(p, TablePart::Row(_))).count())
            }
            _ => None,
        })
        .sum()
}

/// Lays out a table in a frame `avail` twips wide.
pub fn layout(flow: &Flow<'_>, t: &Table, avail: f64) -> TableBox {
    let doc = flow.ctx.doc;
    let tchain = styles::chain(doc, "table", attr(&t.attrs, "table:style-name"));
    let tchain: Vec<&Element> = tchain.into_iter().filter(|e| e.is("style:style")).collect();
    let tp = |n: &str| prop(&tchain, "style:table-properties", n);
    let ml = tp("fo:margin-left").and_then(twips).unwrap_or(0.0);
    let mr = tp("fo:margin-right").and_then(twips).unwrap_or(0.0);
    let align = tp("table:align").unwrap_or("margins");
    let width = if align == "margins" {
        avail - ml - mr
    } else if let Some(w) = tp("style:width").and_then(twips) {
        w
    } else if let Some(r) = tp("style:rel-width").and_then(|v| v.trim_end_matches('%').parse::<f64>().ok()) {
        avail * r / 100.0
    } else {
        avail - ml - mr
    }
    .max(1.0);
    let x = match align {
        "right" => avail - width - mr,
        "center" => (avail - width) / 2.0,
        _ => ml,
    };
    let rows = t.rows();
    let ncols_cells = rows
        .iter()
        .map(|r| {
            r.cells
                .iter()
                .map(|c| match c {
                    RowItem::Cell(c) => attr(&c.attrs, "table:number-columns-repeated")
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(1)
                        .min(1024),
                    RowItem::Other(_) => 0,
                })
                .sum::<usize>()
        })
        .max()
        .unwrap_or(1);
    let cols = columns(t);
    let n = cols.len().max(ncols_cells).max(1);
    let mut abs = vec![0.0; n];
    let mut rel = vec![0.0; n];
    for (i, c) in cols.iter().enumerate() {
        let cs = c
            .attr("table:style-name")
            .and_then(|s| styles::style(doc, "table-column", s));
        let chain: Vec<&Element> = cs.into_iter().collect();
        abs[i] = prop(&chain, "style:table-column-properties", "style:column-width")
            .and_then(twips)
            .unwrap_or(0.0);
        rel[i] = prop(&chain, "style:table-column-properties", "style:rel-column-width")
            .and_then(|v| v.trim_end_matches('*').parse().ok())
            .unwrap_or(0.0);
    }
    let widths: Vec<f64> = if rel.iter().all(|r| *r > 0.0) {
        let s: f64 = rel.iter().sum();
        rel.iter().map(|r| width * r / s).collect()
    } else if abs.iter().all(|a| *a > 0.0) {
        let s: f64 = abs.iter().sum();
        abs.iter().map(|a| width * a / s).collect()
    } else {
        vec![width / n as f64; n]
    };
    let mut col_x = vec![0.0; n + 1];
    for i in 0..n {
        col_x[i + 1] = col_x[i] + widths[i];
    }
    let mut out_rows: Vec<RowBox> = Vec::new();
    for r in &rows {
        let rs = attr(&r.attrs, "table:style-name").and_then(|s| styles::style(doc, "table-row", s));
        let rchain: Vec<&Element> = rs.into_iter().collect();
        let rp = |n: &str| prop(&rchain, "style:table-row-properties", n).and_then(twips);
        let min_h = rp("style:min-row-height").unwrap_or(0.0);
        let fixed = rp("style:row-height");
        let repeat = attr(&r.attrs, "table:number-rows-repeated")
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(1)
            .min(1024);
        let mut cells = Vec::new();
        let mut col = 0;
        let mut content_max: f64 = 0.0;
        for item in &r.cells {
            let RowItem::Cell(c) = item else { continue };
            let rep = attr(&c.attrs, "table:number-columns-repeated")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(1)
                .min(1024);
            for _ in 0..rep {
                if c.covered {
                    col += 1;
                    continue;
                }
                let span = attr(&c.attrs, "table:number-columns-spanned")
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(1)
                    .max(1);
                let rowspan = attr(&c.attrs, "table:number-rows-spanned")
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(1)
                    .max(1);
                let c0 = col.min(n - 1);
                let c1 = (col + span).min(n);
                let cx = col_x[c0];
                let cw = (col_x[c1.max(c0 + 1)] - cx).max(1.0);
                let cs = attr(&c.attrs, "table:style-name").and_then(|s| styles::style(doc, "table-cell", s));
                let mut cchain: Vec<&Element> = cs.into_iter().collect();
                if let Some(d) = styles::default_style(doc, "table-cell") {
                    cchain.push(d);
                }
                let boxf = BoxFmt::read(&cchain, "style:table-cell-properties");
                let valign = match prop(&cchain, "style:table-cell-properties", "style:vertical-align") {
                    Some("middle") => VAlign::Middle,
                    Some("bottom") => VAlign::Bottom,
                    _ => VAlign::Top,
                };
                let inner_w = (cw - boxf.left() - boxf.right()).max(1.0);
                let content = flow.layout_blocks(&c.blocks, inner_w);
                let content_h = crate::stack_height(&content, flow.compat, true);
                if rowspan == 1 {
                    content_max = content_max.max(content_h + boxf.top() + boxf.bottom());
                }
                cells.push(CellBox {
                    x: cx,
                    width: cw,
                    rowspan,
                    boxf,
                    content,
                    content_h,
                    valign,
                });
                col += span;
            }
        }
        let height = match fixed {
            Some(h) => h,
            None => content_max.max(min_h).max(1.0),
        };
        for _ in 0..repeat {
            out_rows.push(RowBox {
                height,
                cells: cells.clone(),
                joined: 0,
            });
        }
    }
    // Cells spanning rows: grow the last row they cover, and keep the rows together.
    for ri in 0..out_rows.len() {
        for ci in 0..out_rows[ri].cells.len() {
            let c = &out_rows[ri].cells[ci];
            if c.rowspan <= 1 {
                continue;
            }
            let end = (ri + c.rowspan).min(out_rows.len());
            let need = c.content_h + c.boxf.top() + c.boxf.bottom();
            let have: f64 = out_rows[ri..end].iter().map(|r| r.height).sum();
            if need > have {
                out_rows[end - 1].height += need - have;
            }
            let j = end - ri - 1;
            if out_rows[ri].joined < j {
                out_rows[ri].joined = j;
            }
        }
    }
    let brk = |v: Option<&str>| match v {
        Some("page") => Break::Page,
        Some("column") => Break::Column,
        _ => Break::None,
    };
    let master_page = tchain
        .first()
        .and_then(|s| s.attr("style:master-page-name"))
        .filter(|m| !m.is_empty())
        .map(str::to_string);
    TableBox {
        x,
        width,
        rows: out_rows,
        header_rows: header_rows(t),
        top: tp("fo:margin-top").and_then(twips).unwrap_or(0.0),
        bottom: tp("fo:margin-bottom").and_then(twips).unwrap_or(0.0),
        break_before: brk(tp("fo:break-before")),
        break_after: brk(tp("fo:break-after")),
        keep_with_next: tp("fo:keep-with-next") == Some("always"),
        master_page,
        page_number: tp("style:page-number")
            .and_then(|v| v.parse().ok())
            .filter(|n| *n > 0),
        background: tp("fo:background-color").and_then(crate::fmt::color),
    }
}
