//! Accessibility trees for every front end, through AccessKit.
//!
//! The document canvas is drawn by Rust, so no toolkit knows what text is on it. This crate
//! describes it: [`DocText`] reads the laid-out lines of a [`DocumentView`], and gives
//!
//! - an AccessKit [`TreeUpdate`] (document, tables, rows, cells, paragraphs, and a text run per
//!   line with each character's position), for AccessKit's Windows, macOS and Android adapters;
//! - a flat text with line, word and paragraph boundaries ([`Flat`]), for toolkits whose own
//!   text interface wants one string, such as GTK 4's `GtkAccessibleText`, which carries it to
//!   AT-SPI on Linux.
//!
//! In the spirit of `sw/source/core/access` (`SwAccessibleParagraph`), which gives each paragraph
//! its text, caret and character bounds.

use std::collections::BTreeMap;

use accesskit::{
    Node, NodeId, Rect as AkRect, Role, TextPosition, TextSelection, TreeId, TreeInfo, TreeUpdate,
};
use rso_model_text::edit::{Pos, TextId, paragraphs, parse_cell_name};
use rso_ui_model::view::{DocumentView, Line, writer_chars};

/// One laid-out line of a paragraph.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    /// Writer offsets the line covers.
    pub start: usize,
    pub end: usize,
    /// The line's characters, with `\n` after the paragraph's last line.
    pub text: Vec<char>,
    /// Each character's x and width in canvas pixels, relative to `bounds`.
    pub positions: Vec<f32>,
    pub widths: Vec<f32>,
    /// Canvas pixels: x, y, width, height.
    pub bounds: (f64, f64, f64, f64),
}

/// A paragraph and its lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Para {
    pub text_id: TextId,
    pub para: usize,
    pub runs: Vec<Run>,
}

/// The document's text as a screen reader sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct DocText {
    pub title: String,
    pub paras: Vec<Para>,
    /// The selection as (anchor, focus): a paragraph index in `paras` and a Writer offset.
    pub selection: Option<((usize, usize), (usize, usize))>,
}

fn word_starts(chars: &[char]) -> Vec<u8> {
    (1..chars.len().min(256))
        .filter(|&i| chars[i - 1].is_whitespace() && !chars[i].is_whitespace())
        .map(|i| i as u8)
        .collect()
}

impl DocText {
    /// Reads the view as laid out now.
    pub fn new(view: &DocumentView) -> Self {
        let doc = &view.session().document().text;
        let mut paras: Vec<Para> = Vec::new();
        let lines: Vec<&Line> = view.lines().iter().collect();
        let mut chars: Vec<char> = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            let first_of_para = paras
                .last()
                .is_none_or(|p| p.text_id != l.text || p.para != l.para);
            if first_of_para {
                chars = paragraphs(doc, &l.text)
                    .get(l.para)
                    .map(|p| writer_chars(&p.content))
                    .unwrap_or_default();
            }
            let last_of_para = lines
                .get(i + 1)
                .is_none_or(|n| n.text != l.text || n.para != l.para);
            let end = l.end.min(chars.len());
            let start = l.start.min(end);
            let mut text: Vec<char> = chars[start..end].to_vec();
            let r = view.line_rect(l);
            let scale = view.scale();
            let x0 = l.carets.iter().copied().fold(f64::INFINITY, f64::min);
            let x0 = if x0.is_finite() { x0 } else { 0.0 };
            let mut positions = Vec::new();
            let mut widths = Vec::new();
            for k in 0..text.len() {
                let a = l.carets.get(k).copied().unwrap_or(x0);
                let b = l.carets.get(k + 1).copied().unwrap_or(a);
                positions.push(((a.min(b) - x0) * scale) as f32);
                widths.push(((b - a).abs() * scale) as f32);
            }
            if last_of_para {
                text.push('\n');
                let a = l.carets.last().copied().unwrap_or(x0);
                positions.push(((a - x0) * scale) as f32);
                widths.push(0.0);
            }
            let run = Run {
                start,
                end,
                text,
                positions,
                widths,
                bounds: (r.x, r.y, r.width, r.height),
            };
            if first_of_para {
                paras.push(Para {
                    text_id: l.text.clone(),
                    para: l.para,
                    runs: vec![run],
                });
            } else if let Some(p) = paras.last_mut() {
                p.runs.push(run);
            }
        }
        let c = view.session().cursor();
        let find = |pos: Pos| {
            paras
                .iter()
                .position(|p| p.text_id == c.text && p.para == pos.para)
                .map(|i| (i, pos.offset))
        };
        let selection = find(c.anchor).zip(find(c.point));
        Self {
            title: view.title(),
            paras,
            selection,
        }
    }

    /// The run and character index a Writer position falls on.
    fn run_at(&self, para: usize, offset: usize) -> Option<(usize, usize)> {
        let p = self.paras.get(para)?;
        let r = p.runs.iter().rposition(|r| r.start <= offset).unwrap_or(0);
        let run = &p.runs[r];
        let i = offset.saturating_sub(run.start);
        Some((r, i.min(run.text.len().saturating_sub(1))))
    }

    /// The AccessKit tree, replacing the whole document.
    pub fn tree_update(&self) -> TreeUpdate {
        const ROOT: NodeId = NodeId(1);
        let mut next = 1u64;
        let mut id = || {
            next += 1;
            NodeId(next)
        };
        let mut nodes: Vec<(NodeId, Node)> = Vec::new();
        let mut root_children = Vec::new();
        let mut run_ids: Vec<Vec<NodeId>> = Vec::new();
        // Table cells group by row: table, then row, then cell, then paragraphs.
        type Rows = BTreeMap<usize, (NodeId, BTreeMap<usize, NodeId>)>;
        let mut tables: BTreeMap<usize, (NodeId, Rows)> = BTreeMap::new();
        let mut cell_children: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
        for p in &self.paras {
            let pid = id();
            let mut runs = Vec::new();
            for r in &p.runs {
                let rid = id();
                let mut n = Node::new(Role::TextRun);
                n.set_character_lengths(r.text.iter().map(|c| c.len_utf8() as u8).collect::<Vec<_>>());
                n.set_character_positions(r.positions.clone());
                n.set_character_widths(r.widths.clone());
                n.set_word_starts(word_starts(&r.text));
                n.set_value(r.text.iter().collect::<String>());
                n.set_bounds(AkRect::new(
                    r.bounds.0,
                    r.bounds.1,
                    r.bounds.0 + r.bounds.2,
                    r.bounds.1 + r.bounds.3,
                ));
                nodes.push((rid, n));
                runs.push(rid);
            }
            let mut pn = Node::new(Role::Paragraph);
            pn.set_children(runs.clone());
            nodes.push((pid, pn));
            run_ids.push(runs);
            match &p.text_id {
                TextId::Body => root_children.push(pid),
                TextId::Cell { table, cell } => {
                    let (col, row) = parse_cell_name(cell).unwrap_or((0, 0));
                    let t = tables.entry(*table).or_insert_with(|| {
                        let tid = id();
                        root_children.push(tid);
                        (tid, BTreeMap::new())
                    });
                    let rw = t.1.entry(row).or_insert_with(|| (id(), BTreeMap::new()));
                    let cid = *rw.1.entry(col).or_insert_with(&mut id);
                    cell_children.entry(cid).or_default().push(pid);
                }
            }
        }
        for (tid, rows) in tables.values() {
            let mut tn = Node::new(Role::Table);
            tn.set_children(rows.values().map(|(r, _)| *r).collect::<Vec<_>>());
            nodes.push((*tid, tn));
            for (rid, cells) in rows.values() {
                let mut rn = Node::new(Role::Row);
                rn.set_children(cells.values().copied().collect::<Vec<_>>());
                nodes.push((*rid, rn));
                for cid in cells.values() {
                    let mut cn = Node::new(Role::Cell);
                    cn.set_children(cell_children.remove(cid).unwrap_or_default());
                    nodes.push((*cid, cn));
                }
            }
        }
        let mut root = Node::new(Role::Document);
        root.set_label(self.title.clone());
        root.set_children(root_children);
        if let Some(((ap, ao), (fp, fo))) = self.selection
            && let (Some((ar, ai)), Some((fr, fi))) = (self.run_at(ap, ao), self.run_at(fp, fo))
        {
            root.set_text_selection(TextSelection {
                anchor: TextPosition {
                    node: run_ids[ap][ar],
                    character_index: ai,
                },
                focus: TextPosition {
                    node: run_ids[fp][fr],
                    character_index: fi,
                },
            });
        }
        nodes.push((ROOT, root));
        TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus: ROOT,
        }
    }

    /// The whole document as one text.
    pub fn flat(&self) -> Flat {
        let mut text = Vec::new();
        let mut lines = Vec::new();
        let mut paragraphs = Vec::new();
        let mut para_starts = Vec::new();
        for p in &self.paras {
            let ps = text.len();
            para_starts.push(ps);
            for r in &p.runs {
                let s = text.len();
                text.extend(r.text.iter().copied());
                lines.push((s, text.len()));
            }
            paragraphs.push((ps, text.len()));
        }
        let to_flat = |(p, off): (usize, usize)| {
            self.run_at(p, off).map(|(r, i)| {
                let before: usize = self.paras[p].runs[..r].iter().map(|r| r.text.len()).sum();
                para_starts[p] + before + i
            })
        };
        let (caret, anchor) = match self.selection {
            Some((a, f)) => {
                let f = to_flat(f).unwrap_or(0);
                (f, to_flat(a).unwrap_or(f))
            }
            None => (0, 0),
        };
        Flat {
            text,
            lines,
            paragraphs,
            caret,
            anchor,
        }
    }
}

/// The document as one string of characters, for a toolkit's text interface.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flat {
    pub text: Vec<char>,
    /// Character ranges, end exclusive.
    pub lines: Vec<(usize, usize)>,
    pub paragraphs: Vec<(usize, usize)>,
    pub caret: usize,
    pub anchor: usize,
}

/// How much text around an offset a reader asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Granularity {
    Character,
    Word,
    Sentence,
    Line,
    Paragraph,
}

impl Flat {
    /// The text from `start` to `end` (characters, end exclusive, clamped).
    pub fn slice(&self, start: usize, end: usize) -> String {
        let end = end.min(self.text.len());
        self.text[start.min(end)..end].iter().collect()
    }

    /// The selection, start before end, if there is one.
    pub fn selection(&self) -> Option<(usize, usize)> {
        (self.caret != self.anchor).then(|| (self.caret.min(self.anchor), self.caret.max(self.anchor)))
    }

    /// The range around `offset` at a granularity.
    pub fn range_at(&self, offset: usize, g: Granularity) -> (usize, usize) {
        let n = self.text.len();
        let offset = offset.min(n);
        let within = |ranges: &[(usize, usize)]| {
            ranges
                .iter()
                .copied()
                .find(|(a, b)| *a <= offset && offset < *b)
                .or_else(|| ranges.last().copied())
                .unwrap_or((0, n))
        };
        match g {
            Granularity::Character => (offset, (offset + 1).min(n)),
            Granularity::Line => within(&self.lines),
            Granularity::Paragraph => within(&self.paragraphs),
            Granularity::Word => {
                // A word and the spaces after it, as AT-SPI's word-start boundary has it.
                let mut a = offset;
                while a > 0 && a < n && !(self.text[a - 1].is_whitespace() && !self.text[a].is_whitespace()) {
                    a -= 1;
                }
                let mut b = offset;
                while b < n && !self.text[b].is_whitespace() {
                    b += 1;
                }
                while b < n && self.text[b].is_whitespace() && self.text[b] != '\n' {
                    b += 1;
                }
                (a, b.max((a + 1).min(n)))
            }
            Granularity::Sentence => {
                let (pa, pb) = within(&self.paragraphs);
                let mut a = offset.max(pa);
                while a > pa && !matches!(self.text[a - 1], '.' | '!' | '?') {
                    a -= 1;
                }
                while a < offset && self.text[a].is_whitespace() {
                    a += 1;
                }
                let mut b = offset;
                while b < pb && !matches!(self.text[b], '.' | '!' | '?') {
                    b += 1;
                }
                (a, (b + 1).min(pb))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rso_engine::session::Session;
    use serde_json::json;

    fn view(text: &str) -> DocumentView {
        let mut v = DocumentView::new(Session::new_text_document());
        v.commit(text);
        v
    }

    fn root(u: &TreeUpdate) -> &Node {
        &u.nodes.iter().find(|(id, _)| *id == NodeId(1)).unwrap().1
    }

    #[test]
    fn each_line_is_a_text_run_with_its_characters() {
        let v = view("Hello world\rSecond");
        let d = DocText::new(&v);
        assert_eq!(d.paras.len(), 2);
        let run = &d.paras[0].runs[0];
        assert_eq!(run.text.iter().collect::<String>(), "Hello world\n");
        assert_eq!(run.positions.len(), run.text.len());
        assert!(run.positions.windows(2).all(|w| w[0] <= w[1]));
        let u = d.tree_update();
        assert_eq!(root(&u).role(), Role::Document);
        assert_eq!(root(&u).children().len(), 2);
        for (_, n) in u.nodes.iter().filter(|(_, n)| n.role() == Role::TextRun) {
            let total: usize = n.character_lengths().iter().map(|l| *l as usize).sum();
            assert_eq!(total, n.value().unwrap().len());
        }
        // The caret is at the end of "Second".
        assert_eq!(root(&u).text_selection().unwrap().focus.character_index, 6);
        assert_eq!(d.flat().caret, "Hello world\nSecond".chars().count());
    }

    #[test]
    fn tables_nest_rows_and_cells() {
        let mut v = view("Above");
        v.run("writer.insert.table", &json!({ "Columns": 2, "Rows": 2 }))
            .unwrap();
        v.commit("x");
        let u = DocText::new(&v).tree_update();
        let count = |r: Role| u.nodes.iter().filter(|(_, n)| n.role() == r).count();
        assert_eq!(count(Role::Table), 1);
        assert_eq!(count(Role::Row), 2);
        assert_eq!(count(Role::Cell), 4);
        let focus = root(&u).text_selection().unwrap().focus;
        let run = &u.nodes.iter().find(|(id, _)| *id == focus.node).unwrap().1;
        assert_eq!(run.value(), Some("x\n"));
        assert_eq!(focus.character_index, 1);
    }

    #[test]
    fn flat_text_reports_lines_words_and_the_selection() {
        let mut v = view("One two. Three\rNext");
        v.run(
            "writer.nav.goto",
            &json!({ "Paragraph": 0, "Offset": 4, "ToOffset": 7 }),
        )
        .unwrap();
        let f = DocText::new(&v).flat();
        assert_eq!(f.slice(0, f.text.len()), "One two. Three\nNext\n");
        assert_eq!(f.selection(), Some((4, 7)));
        assert_eq!(f.range_at(5, Granularity::Word), (4, 9));
        assert_eq!(f.range_at(16, Granularity::Line), (15, 20));
        assert_eq!(f.range_at(2, Granularity::Paragraph), (0, 15));
        assert_eq!(f.range_at(10, Granularity::Sentence), (9, 15));
    }
}
