//! Typing, deleting, the clipboard, undo and Find & Replace (`sw/source/ui/shells/textsh*.cxx`,
//! `basesh.cxx`, `uiview/srchtxt.cxx`).

use rso_model_text::clip::Fragment;
use rso_model_text::edit::{Cursor, Pos, TextId, cell_name};
use rso_model_text::flow;
use rso_model_text::model::{Block, Paragraph};
use serde_json::{Value, json};

use super::{count, def, failed, invalid, now, ok, writer_registry};
use crate::session::{Selection, Session, is_word_char};
use crate::{CommandError, CommandSpec};

pub(crate) fn commands() -> Vec<CommandSpec<Session>> {
    const E: &str = "Edit";
    const I: &str = "Insert/Formatting Mark";
    vec![
        def(
            "writer.edit.insert_text",
            "Insert Text",
            ".uno:InsertText",
            E,
            |s, p| {
                let t = p["Text"].as_str().unwrap_or_default();
                s.type_text(t).map_err(|e| failed("writer.edit.insert_text", e))?;
                ok()
            },
        )
        .required(
            "Text",
            "string",
            "The text to type. A carriage return (\\r) starts a new paragraph.",
        )
        .done(),
        def(
            "writer.edit.new_paragraph",
            "New Paragraph",
            ".uno:InsertPara",
            E,
            |s, _| {
                s.new_paragraph()
                    .map_err(|e| failed("writer.edit.new_paragraph", e))?;
                ok()
            },
        )
        .key("Enter")
        .done(),
        def(
            "writer.edit.line_break",
            "Insert Manual Row Break",
            ".uno:InsertLinebreak",
            E,
            |s, _| {
                s.type_text("\n")
                    .map_err(|e| failed("writer.edit.line_break", e))?;
                ok()
            },
        )
        .key("Shift+Enter")
        .done(),
        def(
            "writer.edit.page_break",
            "Insert Page Break",
            ".uno:InsertPagebreak",
            E,
            |s, _| {
                s.break_before(4)
                    .map_err(|e| failed("writer.edit.page_break", e))?;
                ok()
            },
        )
        .key("Ctrl+Enter")
        .done(),
        def(
            "writer.edit.column_break",
            "Insert Column Break",
            ".uno:InsertColumnBreak",
            E,
            |s, _| {
                s.break_before(1)
                    .map_err(|e| failed("writer.edit.column_break", e))?;
                ok()
            },
        )
        .key("Ctrl+Shift+Enter")
        .done(),
        def("writer.edit.delete", "Delete", ".uno:Delete", E, |s, _| {
            s.delete_key(true).map_err(|e| failed("writer.edit.delete", e))?;
            ok()
        })
        .key("Delete")
        .done(),
        def(
            "writer.edit.backspace",
            "Backspace",
            ".uno:SwBackspace",
            E,
            |s, _| {
                s.delete_key(false)
                    .map_err(|e| failed("writer.edit.backspace", e))?;
                ok()
            },
        )
        .key("Backspace")
        .done(),
        def(
            "writer.edit.delete_to_word_end",
            "Delete to End of Word",
            ".uno:DelToEndOfWord",
            E,
            |s, _| {
                s.word(true, true);
                s.delete_selection()
                    .map_err(|e| failed("writer.edit.delete_to_word_end", e))?;
                ok()
            },
        )
        .key("Ctrl+Delete")
        .done(),
        def(
            "writer.edit.delete_to_word_start",
            "Delete to Begin of Word",
            ".uno:DelToStartOfWord",
            E,
            |s, _| {
                s.word(false, true);
                s.delete_selection()
                    .map_err(|e| failed("writer.edit.delete_to_word_start", e))?;
                ok()
            },
        )
        .key("Ctrl+Backspace")
        .done(),
        def(
            "writer.edit.delete_to_para_end",
            "Delete to End of Paragraph",
            ".uno:DelToEndOfPara",
            E,
            |s, _| {
                s.para_edge(true, true);
                s.delete_selection()
                    .map_err(|e| failed("writer.edit.delete_to_para_end", e))?;
                ok()
            },
        )
        .key("Ctrl+Shift+Delete")
        .done(),
        def(
            "writer.edit.delete_to_para_start",
            "Delete to Begin of Paragraph",
            ".uno:DelToStartOfPara",
            E,
            |s, _| {
                s.para_edge(false, true);
                s.delete_selection()
                    .map_err(|e| failed("writer.edit.delete_to_para_start", e))?;
                ok()
            },
        )
        .key("Ctrl+Shift+Backspace")
        .done(),
        def(
            "writer.edit.delete_to_line_end",
            "Delete to End of Line",
            ".uno:DelToEndOfLine",
            E,
            |s, _| {
                s.para_edge(true, true);
                s.delete_selection()
                    .map_err(|e| failed("writer.edit.delete_to_line_end", e))?;
                ok()
            },
        )
        .done(),
        def(
            "writer.edit.delete_to_line_start",
            "Delete to Begin of Line",
            ".uno:DelToStartOfLine",
            E,
            |s, _| {
                s.para_edge(false, true);
                s.delete_selection()
                    .map_err(|e| failed("writer.edit.delete_to_line_start", e))?;
                ok()
            },
        )
        .done(),
        def("writer.edit.cut", "Cut", ".uno:Cut", E, |s, _| {
            s.copy();
            s.delete_selection().map_err(|e| failed("writer.edit.cut", e))?;
            ok()
        })
        .key("Ctrl+X")
        .when(Session::has_selection)
        .done(),
        def("writer.edit.copy", "Copy", ".uno:Copy", E, |s, _| {
            s.copy();
            Ok(json!({ "text": s.clipboard_text() }))
        })
        .key("Ctrl+C")
        .reads()
        .when(Session::has_selection)
        .done(),
        def("writer.edit.paste", "Paste", ".uno:Paste", E, |s, _| {
            s.paste(false).map_err(|e| failed("writer.edit.paste", e))?;
            ok()
        })
        .key("Ctrl+V")
        .when(|s| s.clipboard.is_some())
        .done(),
        def(
            "writer.edit.paste_unformatted",
            "Paste Unformatted Text",
            ".uno:PasteUnformatted",
            E,
            |s, _| {
                s.paste(true)
                    .map_err(|e| failed("writer.edit.paste_unformatted", e))?;
                ok()
            },
        )
        .key("Ctrl+Alt+Shift+V")
        .when(|s| s.clipboard.is_some())
        .done(),
        def("writer.edit.undo", "Undo", ".uno:Undo", E, |s, p| {
            let mut n = 0;
            for _ in 0..count(p) {
                n += usize::from(s.undo());
            }
            Ok(json!({ "undone": n }))
        })
        .key("Ctrl+Z")
        .param("Count", "number", "How many steps to take back (default 1).")
        .when(|s| !s.undo_labels().is_empty())
        .done(),
        def("writer.edit.redo", "Redo", ".uno:Redo", E, |s, p| {
            let mut n = 0;
            for _ in 0..count(p) {
                n += usize::from(s.redo());
            }
            Ok(json!({ "redone": n }))
        })
        .key("Ctrl+Y")
        .param("Count", "number", "How many steps to do again (default 1).")
        .when(|s| !s.redo_labels().is_empty())
        .done(),
        def("writer.edit.repeat", "Repeat", ".uno:RepeatAction", E, repeat)
            .key("Ctrl+Shift+Y")
            .when(|s| s.last.is_some())
            .done(),
        def(
            "writer.edit.find_replace",
            "Find & Replace",
            ".uno:ExecuteSearch",
            E,
            search,
        )
        .key("Ctrl+H")
        .required("SearchItem.SearchString", "string", "What to look for.")
        .param("SearchItem.ReplaceString", "string", "What to put in its place.")
        .param(
            "SearchItem.Command",
            "number",
            "0 find next, 1 find all, 2 replace, 3 replace all.",
        )
        .param("SearchItem.Backward", "boolean", "Search towards the start.")
        .param(
            "SearchItem.AlgorithmType",
            "number",
            "0 plain text, 1 regular expression.",
        )
        .param(
            "SearchItem.SearchFlags",
            "number",
            "65536 (WHOLE_WORDS) for whole words only.",
        )
        .param(
            "SearchItem.TransliterateFlags",
            "number",
            "256 (IGNORE_CASE) ignores case; 0 matches case.",
        )
        .done(),
        def(
            "writer.insert.non_breaking_space",
            "Non-breaking Space",
            ".uno:InsertNonBreakingSpace",
            I,
            |s, _| {
                s.type_text("\u{a0}")
                    .map_err(|e| failed("writer.insert.non_breaking_space", e))?;
                ok()
            },
        )
        .key("Ctrl+Shift+Space")
        .done(),
        def(
            "writer.insert.hard_hyphen",
            "Non-breaking Hyphen",
            ".uno:InsertHardHyphen",
            I,
            |s, _| {
                s.type_text("\u{2011}")
                    .map_err(|e| failed("writer.insert.hard_hyphen", e))?;
                ok()
            },
        )
        .key("Ctrl+Shift+-")
        .done(),
        def(
            "writer.insert.soft_hyphen",
            "Optional Hyphen",
            ".uno:InsertSoftHyphen",
            I,
            |s, _| {
                s.type_text("\u{ad}")
                    .map_err(|e| failed("writer.insert.soft_hyphen", e))?;
                ok()
            },
        )
        .key("Ctrl+-")
        .done(),
        def(
            "writer.insert.zero_width_space",
            "No-width Optional Break",
            ".uno:InsertZWSP",
            I,
            |s, _| {
                s.type_text("\u{200b}")
                    .map_err(|e| failed("writer.insert.zero_width_space", e))?;
                ok()
            },
        )
        .key("Ctrl+/")
        .done(),
        def(
            "writer.insert.word_joiner",
            "No-width No Break",
            ".uno:InsertZWNBSP",
            I,
            |s, _| {
                s.type_text("\u{2060}")
                    .map_err(|e| failed("writer.insert.word_joiner", e))?;
                ok()
            },
        )
        .done(),
    ]
}

fn repeat(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    let (id, params) = s
        .last
        .clone()
        .ok_or_else(|| failed("writer.edit.repeat", "nothing to repeat"))?;
    let spec = writer_registry()
        .get(id)
        .ok_or_else(|| CommandError::Unknown(id.into()))?;
    (spec.run)(s, &params)
}

impl Session {
    pub(crate) fn has_selection(&self) -> bool {
        self.sel.cells.is_some() || !self.sel.cursor.is_collapsed() || !self.sel.more.is_empty()
    }

    fn tracking(&self) -> bool {
        self.doc.text.track_changes()
    }

    /// Types text at the cursor, replacing what is selected, as the keyboard does. With
    /// changes being recorded, the text is recorded as an insertion.
    pub(crate) fn type_text(&mut self, t: &str) -> Result<(), String> {
        if t.is_empty() {
            return Ok(());
        }
        if self.sel.cells.is_some() {
            self.sel.cells = None;
        }
        self.sel.more.clear();
        if !self.sel.cursor.is_collapsed() {
            self.delete_selection()?;
        }
        let mut c = self.sel.cursor.clone();
        let from = c.point;
        self.doc
            .text
            .insert_string(&mut c, t, false)
            .map_err(|e| e.to_string())?;
        c.collapse_to_end();
        if let Some((at, props)) = self.pending.take()
            && at.text == c.text
            && at.point == from
        {
            let typed = Cursor {
                text: c.text.clone(),
                anchor: from,
                point: c.point,
            };
            for (k, v) in &props {
                self.doc
                    .text
                    .set_property(&typed, k, v)
                    .map_err(|e| e.to_string())?;
            }
            // Typing on at the same place keeps the formatting going, as Writer's cursor
            // attributes do.
            let mut next = c.clone();
            next.anchor = next.point;
            self.pending = Some((next, props));
        }
        if self.tracking() {
            let author = self.author.clone();
            self.doc
                .text
                .record_insertion(&c.text, from, c.point, &author, &now())
                .map_err(|e| e.to_string())?;
        }
        if !t.contains('\r') {
            let first = t.chars().next().unwrap_or(' ');
            self.typed = Some((is_word_char(first), c.text.clone(), c.point));
        }
        self.sel = Selection {
            cursor: c,
            cells: None,
            more: vec![],
        };
        Ok(())
    }

    /// Deletes what is selected: text (as a recorded deletion when changes are recorded), or
    /// the contents of selected cells.
    pub(crate) fn delete_selection(&mut self) -> Result<(), String> {
        if let Some(r) = self.sel.cells.take() {
            let ((c0, r0), (c1, r1)) = r.bounds();
            for row in r0..=r1 {
                for col in c0..=c1 {
                    let cell = TextId::Cell {
                        table: r.table,
                        cell: cell_name(col, row),
                    };
                    let _ = self.doc.text.set_string(&cell, "");
                }
            }
            self.sel.cursor = Cursor::new(TextId::Cell {
                table: r.table,
                cell: cell_name(c0, r0),
            });
            return Ok(());
        }
        let mut ranges: Vec<Cursor> = std::mem::take(&mut self.sel.more);
        ranges.push(self.sel.cursor.clone());
        // Later ranges first, so earlier offsets stay right.
        ranges.sort_by_key(|c| std::cmp::Reverse(c.range().0));
        let mut last = self.sel.cursor.clone();
        for mut c in ranges {
            if c.is_collapsed() {
                last = c;
                continue;
            }
            if self.tracking() {
                let author = self.author.clone();
                self.doc
                    .text
                    .delete_tracked(&mut c, &author, &now())
                    .map_err(|e| e.to_string())?;
            } else {
                self.doc.text.delete_range(&mut c).map_err(|e| e.to_string())?;
            }
            c.collapse_to_start();
            last = c;
        }
        self.sel.cursor = last;
        Ok(())
    }

    pub(crate) fn new_paragraph(&mut self) -> Result<(), String> {
        self.type_text("\r")
    }

    /// A page or column break: a new paragraph that starts on a new page or column.
    fn break_before(&mut self, kind: i64) -> Result<(), String> {
        self.new_paragraph()?;
        let c = self.sel.cursor.clone();
        self.doc
            .text
            .set_property(&c, "BreakType", &rso_model_core::Value::Int(kind))
            .map_err(|e| e.to_string())
    }

    /// Delete or Backspace: the selection, or the character after or before the cursor,
    /// joining paragraphs at their ends.
    pub(crate) fn delete_key(&mut self, forward: bool) -> Result<(), String> {
        if self.has_selection() {
            return self.delete_selection();
        }
        let c = self.sel.cursor.clone();
        let p = c.point;
        let len = self.para_len(&c.text, p.para);
        let other = if forward {
            if p.offset < len {
                Pos {
                    para: p.para,
                    offset: p.offset + 1,
                }
            } else if p.para + 1 < self.para_count(&c.text) {
                Pos {
                    para: p.para + 1,
                    offset: 0,
                }
            } else {
                return Ok(());
            }
        } else if p.offset > 0 {
            Pos {
                para: p.para,
                offset: p.offset - 1,
            }
        } else if p.para > 0 {
            Pos {
                para: p.para - 1,
                offset: self.para_len(&c.text, p.para - 1),
            }
        } else {
            return Ok(());
        };
        self.sel.cursor.anchor = other;
        self.delete_selection()
    }

    /// Copies the selection to the clipboard.
    pub(crate) fn copy(&mut self) {
        if let Some(r) = &self.sel.cells {
            let (from, to) = r.bounds();
            if let Some(t) = self.doc.text.copy_cells(r.table, from, to) {
                self.clipboard = Some(Fragment::Table(t));
            }
            return;
        }
        if self.sel.more.is_empty() {
            self.clipboard = Some(self.doc.text.copy_range(&self.sel.cursor));
            return;
        }
        // A multiple selection copies as one run of text, the ranges one after another.
        let mut p = Paragraph::new();
        for c in self.sel.more.iter().chain(std::iter::once(&self.sel.cursor)) {
            if let Fragment::Text(blocks) = self.doc.text.copy_range(c) {
                for b in blocks {
                    if let Block::Para(q) = b {
                        p.content.extend(q.content);
                    }
                }
            }
        }
        self.clipboard = Some(Fragment::Text(vec![Block::Para(p)]));
    }

    /// Pastes the clipboard at the cursor. Cells pasted into a table fill the cells from the
    /// cursor's on; elsewhere they come in as a table of their own.
    fn paste(&mut self, unformatted: bool) -> Result<(), String> {
        let frag = self.clipboard.clone().ok_or("the clipboard is empty")?;
        if unformatted {
            let t = frag.plain_text().replace('\n', "\r");
            return self.type_text(t.strip_suffix('\r').unwrap_or(&t));
        }
        if let (Fragment::Table(t), Some((table, col, row))) =
            (&frag, flow::cell_place(&self.sel.cursor.text))
        {
            for (r, row_cells) in t.rows().iter().enumerate() {
                for (c, cell) in row_cells.cells().filter(|c| !c.covered).enumerate() {
                    let target = TextId::Cell {
                        table,
                        cell: cell_name(col + c, row + r),
                    };
                    if !self
                        .doc
                        .text
                        .cell_names(table)
                        .contains(&cell_name(col + c, row + r))
                    {
                        continue;
                    }
                    let text: Vec<String> = cell
                        .blocks
                        .iter()
                        .filter_map(|b| match b {
                            Block::Para(p) => Some(p.text()),
                            _ => None,
                        })
                        .collect();
                    self.doc
                        .text
                        .set_string(&target, &text.join("\r"))
                        .map_err(|e| e.to_string())?;
                }
            }
            return Ok(());
        }
        self.sel.cells = None;
        self.sel.more.clear();
        if !self.sel.cursor.is_collapsed() {
            self.delete_selection()?;
        }
        let mut c = self.sel.cursor.clone();
        let from = c.point;
        self.doc.text.paste(&mut c, &frag).map_err(|e| e.to_string())?;
        if self.tracking() && matches!(frag, Fragment::Text(_)) {
            let author = self.author.clone();
            self.doc
                .text
                .record_insertion(&c.text, from, c.point, &author, &now())
                .map_err(|e| e.to_string())?;
        }
        self.set_cursor(c);
        Ok(())
    }

    /// Every match of a search, in reading order.
    fn matches(&self, re: &regex::Regex) -> Vec<Cursor> {
        let mut out = Vec::new();
        for line in flow::lines(&self.doc.text) {
            let chars = self.para_chars(&line.text, line.para);
            let s: String = chars.iter().collect();
            let char_at = |byte: usize| s[..byte].chars().count();
            for m in re.find_iter(&s) {
                if m.start() == m.end() {
                    continue;
                }
                out.push(Cursor {
                    text: line.text.clone(),
                    anchor: Pos {
                        para: line.para,
                        offset: char_at(m.start()),
                    },
                    point: Pos {
                        para: line.para,
                        offset: char_at(m.end()),
                    },
                });
            }
        }
        out
    }
}

/// The text a match is replaced with. With regular expressions on, as in AOO's dialog, `$1`
/// to `$9` are the groups, `&` the whole match (`\&` a plain one), `\n` a new paragraph and
/// `\t` a tab.
fn replacement(matched: &str, re: &regex::Regex, with: &str, regexp: bool) -> String {
    if !regexp {
        return with.to_string();
    }
    let caps = re.captures(matched);
    let group = |i: usize| -> String {
        caps.as_ref()
            .and_then(|c| c.get(i))
            .map(|m| m.as_str().to_string())
            .unwrap_or_default()
    };
    let mut out = String::new();
    let mut it = with.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '$' if it.peek().is_some_and(char::is_ascii_digit) => {
                let d = it.next().and_then(|d| d.to_digit(10)).unwrap_or(0);
                out.push_str(&group(d as usize));
            }
            '&' => out.push_str(&group(0)),
            '\\' => match it.next() {
                Some('n') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(o) => out.push(o),
                None => out.push('\\'),
            },
            _ => out.push(c),
        }
    }
    out
}

/// Where a cursor sits in reading order, to compare matches with the cursor.
fn order(lines: &[flow::Line], c: &Cursor, p: Pos) -> (usize, usize) {
    (flow::index_of(lines, &c.text, p.para).unwrap_or(0), p.offset)
}

fn search(s: &mut Session, p: &Value) -> Result<Value, CommandError> {
    const ID: &str = "writer.edit.find_replace";
    let what = p["SearchItem.SearchString"].as_str().unwrap_or_default();
    if what.is_empty() {
        return Err(invalid(ID, "nothing to search for"));
    }
    let with = p["SearchItem.ReplaceString"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let command = p["SearchItem.Command"].as_u64().unwrap_or(0);
    let backward = p["SearchItem.Backward"].as_bool().unwrap_or(false);
    let regexp = p["SearchItem.AlgorithmType"].as_u64() == Some(1);
    let whole = p["SearchItem.SearchFlags"]
        .as_u64()
        .is_some_and(|f| f & 0x10000 != 0);
    // The Find & Replace dialog starts with Match Case off, which AOO records as IGNORE_CASE.
    let ignore_case = p["SearchItem.TransliterateFlags"]
        .as_u64()
        .is_none_or(|f| f & 256 != 0);
    let mut pattern = if regexp {
        what.to_string()
    } else {
        regex::escape(what)
    };
    if whole {
        pattern = format!(r"\b{pattern}\b");
    }
    if ignore_case {
        pattern = format!("(?i){pattern}");
    }
    let re = regex::Regex::new(&pattern).map_err(|e| invalid(ID, e))?;
    let found = s.matches(&re);
    let lines = flow::lines(&s.doc.text);
    let here = {
        let c = &s.sel.cursor;
        let (a, b) = c.range();
        if backward {
            order(&lines, c, a)
        } else {
            order(&lines, c, b)
        }
    };
    let next = |found: &[Cursor], here: (usize, usize)| -> Option<Cursor> {
        if backward {
            found
                .iter()
                .rev()
                .find(|m| order(&lines, m, m.range().1) <= here)
                .or(found.last())
                .cloned()
        } else {
            found
                .iter()
                .find(|m| order(&lines, m, m.range().0) >= here)
                .or(found.first())
                .cloned()
        }
    };
    match command {
        0 => match next(&found, here) {
            Some(m) => {
                s.set_cursor(m);
                Ok(json!({ "found": 1, "selected": s.selected_text() }))
            }
            None => Ok(json!({ "found": 0 })),
        },
        1 => {
            let n = found.len();
            if let Some((last, rest)) = found.split_last() {
                s.sel = Selection {
                    cursor: last.clone(),
                    cells: None,
                    more: rest.to_vec(),
                };
            }
            Ok(json!({ "found": n, "selected": s.selected_text() }))
        }
        2 => {
            // Replace: the selection if it is a match, then find the next one.
            let current = s.sel.cursor.clone();
            let mut replaced = 0;
            if found
                .iter()
                .any(|m| m.text == current.text && m.range() == current.range())
            {
                let r = replacement(&s.selected_text(), &re, &with, regexp);
                s.type_text(&r).map_err(|e| failed(ID, e))?;
                replaced = 1;
            }
            let found = s.matches(&re);
            let lines = flow::lines(&s.doc.text);
            let c = &s.sel.cursor;
            let here = order(&lines, c, c.range().1);
            if let Some(m) = found
                .iter()
                .find(|m| order(&lines, m, m.range().0) >= here)
                .or(found.first())
                .cloned()
            {
                s.set_cursor(m);
            }
            Ok(json!({ "replaced": replaced }))
        }
        3 => {
            let n = found.len();
            for m in found.into_iter().rev() {
                s.set_cursor(m);
                let r = replacement(&s.selected_text(), &re, &with, regexp);
                s.type_text(&r).map_err(|e| failed(ID, e))?;
            }
            Ok(json!({ "replaced": n }))
        }
        other => Err(invalid(ID, format!("unknown search command {other}"))),
    }
}
