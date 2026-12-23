//! A Writer document open for editing: the document, where the cursor is and what it selects,
//! undo and redo, the clipboard and the macro recorder.
//!
//! This is what AOO's view shell and its `SwWrtShell` hold for a document window. Every change
//! goes through [`Session::run`], which runs a command from the Writer registry, keeps the
//! state before it for undo, and records the command when the recorder is on.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use rso_model_text::clip::Fragment;
use rso_model_text::edit::{Cursor, Pos, TextId, paragraphs, parse_cell_name};
use rso_model_text::flow;
use rso_model_text::model::{Inline, Paragraph, TextDocument};
use rso_odf::OdtDocument;
use rso_odf_package::media::TEXT;
use serde_json::{Value, json};

use crate::document::{self, DocError, Format};
use crate::recorder::Recorder;
use crate::writer::writer_registry;
use crate::{CommandError, CommandSpec};

/// AOO keeps 100 undo steps unless told otherwise (`Undo/Steps` in the configuration).
pub const UNDO_STEPS: usize = 100;

static UNTITLED: AtomicUsize = AtomicUsize::new(1);

fn next_untitled() -> String {
    format!("Untitled {}", UNTITLED.fetch_add(1, Ordering::Relaxed))
}

/// A block of table cells selected together, as Writer's table cursor selects them. Cells are
/// `(column, row)` positions in the table's grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellRange {
    pub table: usize,
    pub anchor: (usize, usize),
    pub point: (usize, usize),
}

impl CellRange {
    /// The top-left and bottom-right cells.
    pub fn bounds(&self) -> ((usize, usize), (usize, usize)) {
        (
            (self.anchor.0.min(self.point.0), self.anchor.1.min(self.point.1)),
            (self.anchor.0.max(self.point.0), self.anchor.1.max(self.point.1)),
        )
    }
}

/// What is selected: a text cursor, a block of table cells, or several text ranges at once
/// (what Find All leaves).
#[derive(Clone, Debug, PartialEq)]
pub struct Selection {
    pub cursor: Cursor,
    pub cells: Option<CellRange>,
    /// Further ranges of a multiple selection, in document order before `cursor`'s.
    pub more: Vec<Cursor>,
}

impl Selection {
    fn at(cursor: Cursor) -> Self {
        Self {
            cursor,
            cells: None,
            more: vec![],
        }
    }
}

#[derive(Clone, Debug)]
struct Snapshot {
    text: TextDocument,
    sel: Selection,
}

/// One undo step: the state before it, and for typing, what it can still take in.
#[derive(Clone, Debug)]
struct Step {
    label: String,
    before: Snapshot,
    typing: Option<Typing>,
}

/// Typing goes into one undo step while it stays in one class of characters, word or not, and
/// carries on where it stopped (`SwUndoInsert::CanGrouping`).
#[derive(Clone, Debug, PartialEq)]
struct Typing {
    word: bool,
    end: (TextId, Pos),
}

/// The class of a character for grouping typing: letters and digits, or anything else.
pub(crate) fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// A Writer document open for editing.
pub struct Session {
    pub(crate) doc: OdtDocument,
    path: Option<PathBuf>,
    format: Format,
    title: String,
    pub(crate) sel: Selection,
    undo: Vec<Step>,
    redo: Vec<Step>,
    modified: bool,
    pub(crate) clipboard: Option<Fragment>,
    pub(crate) recorder: Option<Recorder>,
    /// The name tracked changes are recorded under.
    pub author: String,
    /// The last command that changed the document, for Repeat.
    pub(crate) last: Option<(&'static str, Value)>,
    /// Typing that the command now running added, for undo grouping.
    pub(crate) typed: Option<(bool, TextId, Pos)>,
    /// Whether tracked changes are shown (View > Changes); they are always kept.
    pub(crate) show_changes: bool,
    /// Whether the session refuses commands that change the document.
    read_only: bool,
    /// Character formatting chosen with nothing selected, outside a word: the next text typed
    /// at this cursor takes it (Writer keeps it as the cursor's attributes, `SwWrtShell`'s
    /// `SetAttrItem` with no selection).
    pub(crate) pending: Option<(Cursor, Vec<(String, rso_model_core::Value)>)>,
}

impl Session {
    fn with(doc: OdtDocument, path: Option<PathBuf>, format: Format, title: String) -> Self {
        let mut s = Self {
            sel: Selection::at(doc.text.create_cursor()),
            doc,
            path,
            format,
            title,
            undo: vec![],
            redo: vec![],
            modified: false,
            clipboard: None,
            recorder: None,
            author: "rso".into(),
            last: None,
            typed: None,
            show_changes: true,
            read_only: false,
            pending: None,
        };
        // The view cursor starts at the first text in reading order: a document that begins
        // with a table starts in its first cell, as SwCursorShell places it.
        s.sel.cursor.goto_start(false);
        s.doc_edge(false, false);
        s.last = None;
        s
    }

    /// A new, empty Writer document (File > New > Text Document).
    pub fn new_text_document() -> Self {
        Self::with(OdtDocument::new(), None, Format::Odt, next_untitled())
    }

    /// A new document made from a template: the template's content and styles, untitled and
    /// with no file yet (`SfxObjectShell` loading with `AsTemplate`).
    pub fn from_template(path: &Path) -> Result<Self, DocError> {
        let mut doc = document::open(path, Some("ott"))?;
        doc.package.set_media_type(TEXT);
        Ok(Self::with(doc, None, Format::Odt, next_untitled()))
    }

    /// Opens a file. Templates open as templates; [`Session::from_template`] makes a new
    /// document from one.
    pub fn open(path: &Path, format: Option<&str>) -> Result<Self, DocError> {
        let doc = document::open(path, format)?;
        let format = match format {
            Some(f) => Format::from_name(f).unwrap_or(Format::Odt),
            None => Format::of_path(path).unwrap_or(Format::Odt),
        };
        let title = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(next_untitled);
        Ok(Self::with(doc, Some(path.to_path_buf()), format, title))
    }

    /// A session on a document already read.
    pub fn from_document(doc: OdtDocument, title: Option<&str>) -> Self {
        let title = title.map_or_else(next_untitled, str::to_string);
        Self::with(doc, None, Format::Odt, title)
    }

    /// The window title: the file's name, or "Untitled N" for a new document.
    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn format(&self) -> Format {
        self.format
    }

    /// Whether tracked changes are shown (View > Changes).
    pub fn show_changes(&self) -> bool {
        self.show_changes
    }

    pub fn is_modified(&self) -> bool {
        self.modified
    }

    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    pub fn document(&self) -> &OdtDocument {
        &self.doc
    }

    pub fn text(&self) -> &TextDocument {
        &self.doc.text
    }

    pub fn selection(&self) -> &Selection {
        &self.sel
    }

    pub fn cursor(&self) -> &Cursor {
        &self.sel.cursor
    }

    /// Whether the cursor is in a table, as the table toolbar shows.
    pub fn in_table(&self) -> bool {
        matches!(self.sel.cursor.text, TextId::Cell { .. })
    }

    /// Where the cursor is in a table, as the status bar shows it: `Table1:A1`.
    pub fn table_cell(&self) -> Option<String> {
        let TextId::Cell { table, cell } = &self.sel.cursor.text else {
            return None;
        };
        let name = rso_model_text::edit::tables(&self.doc.text)
            .get(*table)
            .and_then(|t| t.name().map(str::to_string))
            .unwrap_or_default();
        Some(format!("{name}:{cell}"))
    }

    /// The table and the grid position of the cell the cursor is in.
    pub fn cell_position(&self) -> Option<(usize, usize, usize)> {
        let TextId::Cell { table, cell } = &self.sel.cursor.text else {
            return None;
        };
        let (c, r) = parse_cell_name(cell)?;
        Some((*table, c, r))
    }

    /// Labels of the steps Undo would take back, the most recent first.
    pub fn undo_labels(&self) -> Vec<&str> {
        self.undo.iter().rev().map(|s| s.label.as_str()).collect()
    }

    pub fn redo_labels(&self) -> Vec<&str> {
        self.redo.iter().rev().map(|s| s.label.as_str()).collect()
    }

    pub fn clipboard_text(&self) -> Option<String> {
        self.clipboard.as_ref().map(Fragment::plain_text)
    }

    /// Runs a Writer command by id or `.uno:` name. A command that changes the document is one
    /// undo step; a command that fails leaves the document as it was.
    pub fn run(&mut self, name: &str, params: &Value) -> Result<Value, CommandError> {
        let reg = writer_registry();
        let spec: &CommandSpec<Session> = reg
            .get(name)
            .ok_or_else(|| CommandError::Unknown(name.to_string()))?;
        let (id, label, mutates) = (spec.id, spec.label, spec.mutates);
        if self.read_only && mutates {
            return Err(CommandError::ReadOnly { id: id.to_string() });
        }
        let undoable = mutates && !NOT_UNDONE.contains(&id);
        let before = undoable.then(|| self.snapshot());
        self.typed = None;
        let empty = json!({});
        let params = if params.is_null() { &empty } else { params };
        match reg.execute(id, self, params) {
            Err(e) => {
                if let Some(b) = before {
                    self.restore(b);
                }
                Err(e)
            }
            Ok(v) => {
                if let Some(b) = before
                    && b.text != self.doc.text
                {
                    let typed = self.typed.take();
                    self.push_undo(label, b, typed);
                    self.redo.clear();
                    self.modified = true;
                    if id != "writer.edit.repeat" {
                        self.last = Some((id, params.clone()));
                    }
                }
                if let Some(r) = &mut self.recorder
                    && !NOT_RECORDED.contains(&id)
                {
                    r.record(spec, params);
                }
                if self.pending.as_ref().is_some_and(|(c, _)| *c != self.sel.cursor) {
                    self.pending = None;
                }
                Ok(v)
            }
        }
    }

    /// Runs commands one after another as one undo step: all of them, or none if one fails.
    pub fn batch(&mut self, commands: &[(String, Value)]) -> Result<Vec<Value>, (usize, CommandError)> {
        let before = self.snapshot();
        let undo_len = self.undo.len();
        let redo = self.redo.clone();
        let modified = self.modified;
        let recorded = self.recorder.as_ref().map(Recorder::len);
        let mut out = Vec::new();
        for (i, (name, params)) in commands.iter().enumerate() {
            match self.run(name, params) {
                Ok(v) => out.push(v),
                Err(e) => {
                    self.restore(before);
                    self.undo.truncate(undo_len);
                    self.redo = redo;
                    self.modified = modified;
                    if let (Some(r), Some(n)) = (&mut self.recorder, recorded) {
                        r.truncate(n);
                    }
                    return Err((i, e));
                }
            }
        }
        if self.undo.len() > undo_len {
            self.undo.truncate(undo_len);
            if before.text != self.doc.text {
                self.push_undo("Batch", before, None);
            }
        }
        Ok(out)
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.doc.text.clone(),
            sel: self.sel.clone(),
        }
    }

    fn restore(&mut self, s: Snapshot) {
        self.doc.text = s.text;
        self.sel = s.sel;
    }

    fn push_undo(&mut self, label: &str, before: Snapshot, typed: Option<(bool, TextId, Pos)>) {
        if let Some((word, text, end)) = typed {
            let start = (before.sel.cursor.text.clone(), before.sel.cursor.point);
            if let Some(top) = self.undo.last_mut()
                && let Some(t) = &mut top.typing
                && t.word == word
                && t.end == start
                && before.sel.cursor.is_collapsed()
            {
                t.end = (text, end);
                return;
            }
            self.undo.push(Step {
                label: label.to_string(),
                before,
                typing: Some(Typing {
                    word,
                    end: (text, end),
                }),
            });
        } else {
            self.undo.push(Step {
                label: label.to_string(),
                before,
                typing: None,
            });
        }
        if self.undo.len() > UNDO_STEPS {
            self.undo.remove(0);
        }
    }

    /// Takes back the last change.
    pub fn undo(&mut self) -> bool {
        let Some(step) = self.undo.pop() else { return false };
        let now = self.snapshot();
        self.redo.push(Step {
            label: step.label,
            before: now,
            typing: None,
        });
        self.restore(step.before);
        self.modified = true;
        true
    }

    /// Does again what Undo took back.
    pub fn redo(&mut self) -> bool {
        let Some(step) = self.redo.pop() else { return false };
        let now = self.snapshot();
        self.undo.push(Step {
            label: step.label,
            before: now,
            typing: None,
        });
        self.restore(step.before);
        self.modified = true;
        true
    }

    /// Saves to the file the document came from, in its format.
    pub fn save(&mut self) -> Result<PathBuf, DocError> {
        let path = self.path.clone().ok_or(DocError::NoPath)?;
        document::save(&self.doc, &path, Some(self.format.name()))?;
        self.modified = false;
        Ok(path)
    }

    /// Saves under a new name and keeps working on that file, as Save As does. Saving to a
    /// format the document can't be read back from (PDF) is an export and changes nothing.
    pub fn save_as(&mut self, path: &Path, format: Option<&str>) -> Result<Format, DocError> {
        let fmt = document::save(&self.doc, path, format)?;
        if fmt != Format::Pdf {
            self.path = Some(path.to_path_buf());
            self.format = fmt;
            self.title = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| self.title.clone());
            self.modified = false;
        }
        Ok(fmt)
    }

    /// Writes a copy elsewhere and goes on working on this file (`storeToURL`).
    pub fn save_copy(&self, path: &Path, format: Option<&str>) -> Result<Format, DocError> {
        document::save(&self.doc, path, format)
    }

    /// The document in a format, as bytes.
    pub fn to_bytes(&self, format: Format) -> Result<Vec<u8>, String> {
        document::write(&self.doc, format, &self.title)
    }

    // --- helpers the commands share ---

    pub(crate) fn set_cursor(&mut self, c: Cursor) {
        self.sel = Selection::at(c);
    }

    pub(crate) fn paragraph(&self, text: &TextId, para: usize) -> Option<&Paragraph> {
        paragraphs(&self.doc.text, text).get(para).copied()
    }

    pub(crate) fn para_len(&self, text: &TextId, para: usize) -> usize {
        self.paragraph(text, para).map_or(0, Paragraph::len)
    }

    pub(crate) fn para_count(&self, text: &TextId) -> usize {
        paragraphs(&self.doc.text, text).len()
    }

    /// The characters of a paragraph, one for each Writer position.
    pub(crate) fn para_chars(&self, text: &TextId, para: usize) -> Vec<char> {
        let mut out = Vec::new();
        if let Some(p) = self.paragraph(text, para) {
            chars_of(&p.content, &mut out);
        }
        out
    }

    /// The reading-order line the cursor is on.
    pub(crate) fn line_index(&self) -> Option<(Vec<flow::Line>, usize)> {
        let lines = flow::lines(&self.doc.text);
        let i = flow::index_of(&lines, &self.sel.cursor.text, self.sel.cursor.point.para)?;
        Some((lines, i))
    }
}

fn chars_of(content: &[Inline], out: &mut Vec<char>) {
    for i in content {
        match i {
            Inline::Text(t) => out.extend(t.chars()),
            Inline::Tab => out.push('\t'),
            Inline::LineBreak => out.push('\n'),
            Inline::Span(s) => chars_of(&s.content, out),
            other => out.extend(std::iter::repeat_n('\u{fffc}', other.width())),
        }
    }
}

/// Commands that change the document but aren't undo steps themselves.
const NOT_UNDONE: &[&str] = &[
    "writer.edit.undo",
    "writer.edit.redo",
    "writer.file.save",
    "writer.file.save_as",
];

/// Commands the macro recorder leaves out, as AOO's recorder does with its own controls.
const NOT_RECORDED: &[&str] = &["writer.tools.record_macro", "writer.tools.stop_recording"];
