//! Moving the cursor and selecting (`sw/source/ui/shells/basesh.cxx`, `wrtsh/move.cxx`).
//!
//! Lines are paragraphs here: without a laid-out view there are no line ends to move to, so
//! Up and Down move a paragraph and Home and End go to the paragraph's ends. Moving out of a
//! table cell goes to the next cell in reading order, as in Writer.

use rso_model_text::edit::{Cursor, Pos, TextId, cell_name, parse_cell_name};
use rso_model_text::flow;
use serde_json::{Value, json};

use super::{count, def, flag, invalid, ok};
use crate::session::{CellRange, Selection, Session, is_word_char};
use crate::{CommandError, CommandSpec};

fn sel(p: &Value) -> bool {
    flag(p, "Select")
}

pub(crate) fn commands() -> Vec<CommandSpec<Session>> {
    const L: &str = "Navigate";
    let count_help = "How many times to move (default 1).";
    let sel_help = "Extend the selection instead of moving the cursor.";
    vec![
        def("writer.nav.left", "Character Left", ".uno:GoLeft", L, |s, p| {
            s.move_h(count(p), sel(p), false);
            ok()
        })
        .key("Left")
        .reads()
        .param("Count", "number", count_help)
        .param("Select", "boolean", sel_help)
        .done(),
        def(
            "writer.nav.right",
            "Character Right",
            ".uno:GoRight",
            L,
            |s, p| {
                s.move_h(count(p), sel(p), true);
                ok()
            },
        )
        .key("Right")
        .reads()
        .param("Count", "number", count_help)
        .param("Select", "boolean", sel_help)
        .done(),
        def("writer.nav.up", "Line Up", ".uno:GoUp", L, |s, p| {
            s.move_v(count(p), sel(p), true);
            ok()
        })
        .key("Up")
        .reads()
        .param("Count", "number", count_help)
        .param("Select", "boolean", sel_help)
        .done(),
        def("writer.nav.down", "Line Down", ".uno:GoDown", L, |s, p| {
            s.move_v(count(p), sel(p), false);
            ok()
        })
        .key("Down")
        .reads()
        .param("Count", "number", count_help)
        .param("Select", "boolean", sel_help)
        .done(),
        def(
            "writer.nav.select_left",
            "Select to Left",
            ".uno:CharLeftSel",
            L,
            |s, p| {
                s.move_h(count(p), true, false);
                ok()
            },
        )
        .key("Shift+Left")
        .reads()
        .param("Count", "number", count_help)
        .done(),
        def(
            "writer.nav.select_right",
            "Select to Right",
            ".uno:CharRightSel",
            L,
            |s, p| {
                s.move_h(count(p), true, true);
                ok()
            },
        )
        .key("Shift+Right")
        .reads()
        .param("Count", "number", count_help)
        .done(),
        def(
            "writer.nav.select_up",
            "Select Line Up",
            ".uno:LineUpSel",
            L,
            |s, p| {
                s.move_v(count(p), true, true);
                ok()
            },
        )
        .key("Shift+Up")
        .reads()
        .param("Count", "number", count_help)
        .done(),
        def(
            "writer.nav.select_down",
            "Select Line Down",
            ".uno:LineDownSel",
            L,
            |s, p| {
                s.move_v(count(p), true, false);
                ok()
            },
        )
        .key("Shift+Down")
        .reads()
        .param("Count", "number", count_help)
        .done(),
        def(
            "writer.nav.line_start",
            "To Line Begin",
            ".uno:GoToStartOfLine",
            L,
            |s, p| {
                s.para_edge(false, sel(p));
                ok()
            },
        )
        .key("Home")
        .reads()
        .param("Select", "boolean", sel_help)
        .done(),
        def(
            "writer.nav.line_end",
            "To Line End",
            ".uno:GoToEndOfLine",
            L,
            |s, p| {
                s.para_edge(true, sel(p));
                ok()
            },
        )
        .key("End")
        .reads()
        .param("Select", "boolean", sel_help)
        .done(),
        def(
            "writer.nav.select_to_line_start",
            "Select to Begin of Line",
            ".uno:StartOfLineSel",
            L,
            |s, _| {
                s.para_edge(false, true);
                ok()
            },
        )
        .key("Shift+Home")
        .reads()
        .done(),
        def(
            "writer.nav.select_to_line_end",
            "Select to End of Line",
            ".uno:EndOfLineSel",
            L,
            |s, _| {
                s.para_edge(true, true);
                ok()
            },
        )
        .key("Shift+End")
        .reads()
        .done(),
        def(
            "writer.nav.doc_start",
            "To Document Begin",
            ".uno:GoToStartOfDoc",
            L,
            |s, p| {
                s.doc_edge(false, sel(p));
                ok()
            },
        )
        .key("Ctrl+Home")
        .reads()
        .param("Select", "boolean", sel_help)
        .done(),
        def(
            "writer.nav.doc_end",
            "To Document End",
            ".uno:GoToEndOfDoc",
            L,
            |s, p| {
                s.doc_edge(true, sel(p));
                ok()
            },
        )
        .key("Ctrl+End")
        .reads()
        .param("Select", "boolean", sel_help)
        .done(),
        def(
            "writer.nav.select_to_doc_start",
            "Select to Document Begin",
            ".uno:StartOfDocumentSel",
            L,
            |s, _| {
                s.doc_edge(false, true);
                ok()
            },
        )
        .key("Ctrl+Shift+Home")
        .reads()
        .done(),
        def(
            "writer.nav.select_to_doc_end",
            "Select to Document End",
            ".uno:EndOfDocumentSel",
            L,
            |s, _| {
                s.doc_edge(true, true);
                ok()
            },
        )
        .key("Ctrl+Shift+End")
        .reads()
        .done(),
        def(
            "writer.nav.next_word",
            "To Word Right",
            ".uno:GoToNextWord",
            L,
            |s, p| {
                for _ in 0..count(p) {
                    s.word(true, sel(p));
                }
                ok()
            },
        )
        .key("Ctrl+Right")
        .reads()
        .param("Count", "number", count_help)
        .param("Select", "boolean", sel_help)
        .done(),
        def(
            "writer.nav.prev_word",
            "To Word Left",
            ".uno:GoToPrevWord",
            L,
            |s, p| {
                for _ in 0..count(p) {
                    s.word(false, sel(p));
                }
                ok()
            },
        )
        .key("Ctrl+Left")
        .reads()
        .param("Count", "number", count_help)
        .param("Select", "boolean", sel_help)
        .done(),
        def(
            "writer.nav.select_next_word",
            "Select to Word Right",
            ".uno:WordRightSel",
            L,
            |s, p| {
                for _ in 0..count(p) {
                    s.word(true, true);
                }
                ok()
            },
        )
        .key("Ctrl+Shift+Right")
        .reads()
        .param("Count", "number", count_help)
        .done(),
        def(
            "writer.nav.select_prev_word",
            "Select to Word Left",
            ".uno:WordLeftSel",
            L,
            |s, p| {
                for _ in 0..count(p) {
                    s.word(false, true);
                }
                ok()
            },
        )
        .key("Ctrl+Shift+Left")
        .reads()
        .param("Count", "number", count_help)
        .done(),
        def(
            "writer.nav.para_start",
            "To Paragraph Begin",
            ".uno:GoToStartOfPara",
            L,
            |s, p| {
                s.para_edge(false, sel(p));
                ok()
            },
        )
        .reads()
        .param("Select", "boolean", sel_help)
        .done(),
        def(
            "writer.nav.para_end",
            "To Paragraph End",
            ".uno:GoToEndOfPara",
            L,
            |s, p| {
                s.para_edge(true, sel(p));
                ok()
            },
        )
        .reads()
        .param("Select", "boolean", sel_help)
        .done(),
        def(
            "writer.nav.select_to_para_start",
            "Select to Paragraph Begin",
            ".uno:StartOfParaSel",
            L,
            |s, _| {
                s.para_edge(false, true);
                ok()
            },
        )
        .reads()
        .done(),
        def(
            "writer.nav.select_to_para_end",
            "Select to Paragraph End",
            ".uno:EndOfParaSel",
            L,
            |s, _| {
                s.para_edge(true, true);
                ok()
            },
        )
        .reads()
        .done(),
        def(
            "writer.nav.next_para",
            "To Next Paragraph",
            ".uno:GoToNextPara",
            L,
            |s, p| {
                for _ in 0..count(p) {
                    s.next_para(true, sel(p));
                }
                ok()
            },
        )
        .key("Ctrl+Down")
        .reads()
        .param("Count", "number", count_help)
        .param("Select", "boolean", sel_help)
        .done(),
        def(
            "writer.nav.prev_para",
            "To Previous Paragraph",
            ".uno:GoToPrevPara",
            L,
            |s, p| {
                for _ in 0..count(p) {
                    s.next_para(false, sel(p));
                }
                ok()
            },
        )
        .key("Ctrl+Up")
        .reads()
        .param("Count", "number", count_help)
        .param("Select", "boolean", sel_help)
        .done(),
        def(
            "writer.nav.select_all",
            "Select All",
            ".uno:SelectAll",
            L,
            |s, _| {
                s.select_all();
                ok()
            },
        )
        .key("Ctrl+A")
        .reads()
        .done(),
        def(
            "writer.nav.select_word",
            "Select Word",
            ".uno:SelectWord",
            L,
            |s, _| {
                if let Some(c) = s.word_at() {
                    s.set_cursor(c);
                }
                ok()
            },
        )
        .reads()
        .done(),
        def("writer.nav.goto", "Go To", "", L, goto)
            .reads()
            .param("Table", "string", "A table's name, to go into one of its cells.")
            .param("Cell", "string", "The cell, such as A1 (with Table).")
            .param(
                "Paragraph",
                "number",
                "The paragraph in the body or cell, counting from 0.",
            )
            .param("Offset", "number", "The character offset in the paragraph.")
            .param("ToParagraph", "number", "Select up to this paragraph.")
            .param("ToOffset", "number", "Select up to this offset.")
            .param(
                "ToCell",
                "string",
                "With Table and Cell: select the cells from Cell (or the cell selection's anchor) to this one.",
            )
            .done(),
        def("writer.nav.selection", "Selection", "", L, |s, _| {
            Ok(s.describe_selection())
        })
        .reads()
        .done(),
    ]
}

fn goto(s: &mut Session, p: &Value) -> Result<Value, CommandError> {
    const ID: &str = "writer.nav.goto";
    let text = match p["Table"].as_str() {
        Some(t) => {
            let table = s
                .doc
                .text
                .table_by_name(t)
                .ok_or_else(|| invalid(ID, format!("no table named `{t}`")))?;
            let cell = p["Cell"].as_str().unwrap_or("A1").to_string();
            if parse_cell_name(&cell).is_none() || !s.doc.text.cell_names(table).contains(&cell) {
                return Err(invalid(ID, format!("{t} has no cell {cell}")));
            }
            TextId::Cell { table, cell }
        }
        None => TextId::Body,
    };
    if let (TextId::Cell { table, cell }, Some(to)) = (&text, p["ToCell"].as_str()) {
        let point = parse_cell_name(to)
            .filter(|_| s.doc.text.cell_names(*table).iter().any(|c| c == to))
            .ok_or_else(|| invalid(ID, format!("no cell {to}")))?;
        let anchor = match &s.sel.cells {
            Some(r) if r.table == *table => r.anchor,
            _ => parse_cell_name(cell).unwrap_or(point),
        };
        let (table, to) = (*table, to.to_string());
        s.set_cursor(Cursor::new(TextId::Cell { table, cell: to }));
        if anchor != point {
            s.sel.cells = Some(CellRange { table, anchor, point });
        }
        return Ok(s.describe_selection());
    }
    let n = s.para_count(&text);
    let clamp = |para: usize, off: usize| {
        let para = para.min(n.saturating_sub(1));
        Pos {
            para,
            offset: off.min(s.para_len(&text, para)),
        }
    };
    let at = clamp(
        p["Paragraph"].as_u64().unwrap_or(0) as usize,
        p["Offset"].as_u64().unwrap_or(0) as usize,
    );
    let to = if p["ToParagraph"].is_u64() || p["ToOffset"].is_u64() {
        clamp(
            p["ToParagraph"].as_u64().map_or(at.para, |v| v as usize),
            p["ToOffset"].as_u64().map_or(usize::MAX, |v| v as usize),
        )
    } else {
        at
    };
    s.set_cursor(Cursor {
        text,
        anchor: at,
        point: to,
    });
    Ok(s.describe_selection())
}

impl Session {
    fn place(&mut self, text: TextId, pos: Pos, select: bool) {
        let c = &mut self.sel.cursor;
        if select && c.text == text {
            c.point = pos;
        } else {
            *c = Cursor {
                text,
                anchor: pos,
                point: pos,
            };
        }
        self.sel.more.clear();
        if !select {
            self.sel.cells = None;
        }
    }

    /// Left or right by characters; at a paragraph's end, on to the next line in reading
    /// order. A selection stays in its own text.
    pub(crate) fn move_h(&mut self, n: usize, select: bool, right: bool) {
        if !select && !self.sel.cursor.is_collapsed() && self.sel.cells.is_none() {
            // As in Writer, an arrow first moves from where the selection ends.
            let p = self.sel.cursor.point;
            let t = self.sel.cursor.text.clone();
            self.place(t, p, false);
        }
        for _ in 0..n {
            let text = self.sel.cursor.text.clone();
            let p = self.sel.cursor.point;
            let len = self.para_len(&text, p.para);
            if right && p.offset < len {
                self.place(
                    text,
                    Pos {
                        para: p.para,
                        offset: p.offset + 1,
                    },
                    select,
                );
                continue;
            }
            if !right && p.offset > 0 {
                self.place(
                    text,
                    Pos {
                        para: p.para,
                        offset: p.offset - 1,
                    },
                    select,
                );
                continue;
            }
            let Some((lines, i)) = self.line_index() else {
                break;
            };
            let next = if right {
                lines.get(i + 1)
            } else {
                i.checked_sub(1).and_then(|j| lines.get(j))
            };
            let Some(line) = next else { break };
            if select && line.text != text {
                break;
            }
            let offset = if right {
                0
            } else {
                self.para_len(&line.text, line.para)
            };
            let (t, para) = (line.text.clone(), line.para);
            self.place(t, Pos { para, offset }, select);
        }
    }

    /// Up or down a line (a paragraph here). In a table, the cell above or below; with Select,
    /// moving between cells selects them.
    pub(crate) fn move_v(&mut self, n: usize, select: bool, up: bool) {
        for _ in 0..n {
            let text = self.sel.cursor.text.clone();
            let p = self.sel.cursor.point;
            let Some(line) = flow::vertical(&self.doc.text, &text, p.para, up) else {
                break;
            };
            if select && line.text != text {
                match (flow::cell_place(&text), flow::cell_place(&line.text)) {
                    (Some((t1, c1, r1)), Some((t2, c2, r2))) if t1 == t2 => {
                        let anchor = match &self.sel.cells {
                            Some(r) if r.table == t1 => r.anchor,
                            _ => (c1, r1),
                        };
                        self.sel.cursor = Cursor::new(line.text.clone());
                        self.sel.cells = Some(CellRange {
                            table: t1,
                            anchor,
                            point: (c2, r2),
                        });
                        continue;
                    }
                    _ => break,
                }
            }
            let offset = p.offset.min(self.para_len(&line.text, line.para));
            self.place(
                line.text,
                Pos {
                    para: line.para,
                    offset,
                },
                select,
            );
        }
    }

    pub(crate) fn para_edge(&mut self, end: bool, select: bool) {
        let text = self.sel.cursor.text.clone();
        let para = self.sel.cursor.point.para;
        let offset = if end { self.para_len(&text, para) } else { 0 };
        self.place(text, Pos { para, offset }, select);
    }

    /// The start or end of the document: the first or last line in reading order. A selection
    /// goes to the start or end of its own text.
    pub(crate) fn doc_edge(&mut self, end: bool, select: bool) {
        if select {
            let text = self.sel.cursor.text.clone();
            let para = if end {
                self.para_count(&text).saturating_sub(1)
            } else {
                0
            };
            let offset = if end { self.para_len(&text, para) } else { 0 };
            self.place(text, Pos { para, offset }, true);
            return;
        }
        let lines = flow::lines(&self.doc.text);
        let line = if end { lines.last() } else { lines.first() };
        if let Some(l) = line.cloned() {
            let offset = if end { self.para_len(&l.text, l.para) } else { 0 };
            self.place(l.text, Pos { para: l.para, offset }, false);
        }
    }

    /// To the start of the next word, or back to the start of this or the previous one.
    pub(crate) fn word(&mut self, forward: bool, select: bool) {
        let text = self.sel.cursor.text.clone();
        let p = self.sel.cursor.point;
        let chars = self.para_chars(&text, p.para);
        let mut i = p.offset;
        if forward {
            if i >= chars.len() {
                self.move_h(1, select, true);
                return;
            }
            let word = is_word_char(chars[i]);
            while i < chars.len() && is_word_char(chars[i]) == word && !chars[i].is_whitespace() {
                i += 1;
            }
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
        } else {
            if i == 0 {
                self.move_h(1, select, false);
                return;
            }
            while i > 0 && chars[i - 1].is_whitespace() {
                i -= 1;
            }
            if i > 0 {
                let word = is_word_char(chars[i - 1]);
                while i > 0 && is_word_char(chars[i - 1]) == word && !chars[i - 1].is_whitespace() {
                    i -= 1;
                }
            }
        }
        self.place(
            text,
            Pos {
                para: p.para,
                offset: i,
            },
            select,
        );
    }

    /// The word the cursor is in or touches, as a selection.
    pub(crate) fn word_at(&self) -> Option<Cursor> {
        let c = &self.sel.cursor;
        let chars = self.para_chars(&c.text, c.point.para);
        let at = c.point.offset;
        let is_w = |i: usize| chars.get(i).is_some_and(|&ch| is_word_char(ch));
        if !is_w(at) && !(at > 0 && is_w(at - 1)) {
            return None;
        }
        let mut from = at;
        while from > 0 && is_w(from - 1) {
            from -= 1;
        }
        let mut to = at;
        while is_w(to) {
            to += 1;
        }
        Some(Cursor {
            text: c.text.clone(),
            anchor: Pos {
                para: c.point.para,
                offset: from,
            },
            point: Pos {
                para: c.point.para,
                offset: to,
            },
        })
    }

    pub(crate) fn next_para(&mut self, forward: bool, select: bool) {
        let text = self.sel.cursor.text.clone();
        let p = self.sel.cursor.point;
        if forward {
            if p.para + 1 < self.para_count(&text) {
                self.place(
                    text,
                    Pos {
                        para: p.para + 1,
                        offset: 0,
                    },
                    select,
                );
            } else {
                self.para_edge(true, select);
            }
        } else if p.offset > 0 {
            self.para_edge(false, select);
        } else if p.para > 0 {
            self.place(
                text,
                Pos {
                    para: p.para - 1,
                    offset: 0,
                },
                select,
            );
        }
    }

    /// Select All: in a table cell, first the cell's text; then the whole body.
    pub(crate) fn select_all(&mut self) {
        let c = self.sel.cursor.clone();
        let whole = |s: &Session, text: &TextId| {
            let last = s.para_count(text).saturating_sub(1);
            Cursor {
                text: text.clone(),
                anchor: Pos::default(),
                point: Pos {
                    para: last,
                    offset: s.para_len(text, last),
                },
            }
        };
        if matches!(c.text, TextId::Cell { .. }) && self.sel.cells.is_none() {
            let w = whole(self, &c.text);
            if c.range() != w.range() {
                self.sel = Selection {
                    cursor: w,
                    cells: None,
                    more: vec![],
                };
                return;
            }
        }
        let w = whole(self, &TextId::Body);
        self.sel = Selection {
            cursor: w,
            cells: None,
            more: vec![],
        };
    }

    /// Where the cursor is and what it selects, for `writer.nav.selection`.
    pub(crate) fn describe_selection(&self) -> Value {
        let c = &self.sel.cursor;
        let text = match &c.text {
            TextId::Body => json!("body"),
            TextId::Cell { table, cell } => {
                let name = rso_model_text::edit::tables(&self.doc.text)
                    .get(*table)
                    .and_then(|t| t.name().map(str::to_string))
                    .unwrap_or_default();
                json!({ "table": name, "cell": cell })
            }
        };
        let cells = self.sel.cells.as_ref().map(|r| {
            let ((c0, r0), (c1, r1)) = r.bounds();
            format!("{}:{}", cell_name(c0, r0), cell_name(c1, r1))
        });
        json!({
            "text": text,
            "anchor": { "paragraph": c.anchor.para, "offset": c.anchor.offset },
            "point": { "paragraph": c.point.para, "offset": c.point.offset },
            "cells": cells,
            "ranges": self.sel.more.len() + 1,
            "selected": self.selected_text(),
        })
    }

    /// The selected text as Copy would put it on the clipboard.
    pub(crate) fn selected_text(&self) -> String {
        if let Some(r) = &self.sel.cells {
            let (from, to) = r.bounds();
            return self.doc.text.cells_text(r.table, from, to);
        }
        let mut s = String::new();
        for c in self.sel.more.iter().chain(std::iter::once(&self.sel.cursor)) {
            s.push_str(&self.doc.text.selected_string(c));
        }
        s
    }
}
