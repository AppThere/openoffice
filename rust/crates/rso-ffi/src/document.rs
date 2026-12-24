//! A document open in a shell's window.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use rso_a11y::DocText;
use rso_engine::session::Session;
use rso_engine::writer::writer_registry;
use rso_ui_model::forms::form;
use rso_ui_model::menus::{Invoke, invoke_of, is_ui_command, writer_menubar, writer_toolbars};
use rso_ui_model::state::StateTracker;
use rso_ui_model::view::{self, DocumentView, Key};
use serde_json::{Value, json};

use crate::text::{chars_at, units, units_of_bytes};
use crate::types::*;
use crate::ui::{form_spec, from_field_value, to_field_value};

/// Told after every key, click, command or input that may have changed something, with what
/// changed. Called on the thread that made the call, after the document is unlocked, so it may
/// call back into the document.
#[uniffi::export(callback_interface)]
pub trait DocumentListener: Send + Sync {
    fn changed(&self, update: StateUpdate);
}

struct Inner {
    view: DocumentView,
    tracker: StateTracker,
}

/// A document and its view: what one window shows.
#[derive(uniffi::Object)]
pub struct Document {
    inner: Mutex<Inner>,
    listener: Mutex<Option<Box<dyn DocumentListener>>>,
}

/// Every command a menu or toolbar shows, as the GTK window tracks them.
fn tracked() -> Vec<&'static str> {
    static IDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    IDS.get_or_init(|| {
        let mut ids: Vec<&'static str> = writer_menubar()
            .iter()
            .flat_map(|m| m.items().into_iter().map(|i| i.command).collect::<Vec<_>>())
            .collect();
        for b in writer_toolbars() {
            ids.extend(b.items().iter().map(|i| i.command));
        }
        ids.sort_unstable();
        ids.dedup();
        ids
    })
    .clone()
}

fn outcome(o: view::Outcome) -> Outcome {
    match o {
        view::Outcome::Ignored => Outcome::Ignored,
        view::Outcome::Done => Outcome::Done,
        view::Outcome::Invoke(id) => Outcome::Invoke {
            command: id.to_string(),
        },
    }
}

fn rect(r: view::Rect) -> CanvasRect {
    CanvasRect {
        x: r.x,
        y: r.y,
        width: r.width,
        height: r.height,
    }
}

fn command_error(e: impl std::fmt::Display) -> RsoError {
    RsoError::Command {
        detail: e.to_string(),
    }
}

fn label_of(id: &str) -> String {
    writer_registry()
        .get(id)
        .map_or(id, |s| s.label)
        .replace('~', "")
        .trim_end_matches("...")
        .to_string()
}

impl Inner {
    fn status(&mut self) -> Status {
        let v = &self.view;
        let page = v
            .caret_rect()
            .and_then(|c| v.page_rects().iter().position(|r| c.y < r.y + r.height))
            .unwrap_or(0);
        let folder = v
            .session()
            .path()
            .and_then(Path::parent)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let (title, modified, pages, zoom) = (
            v.title().trim_start_matches("\u{2022} ").to_string(),
            v.session().is_modified(),
            v.layout().pages.len(),
            v.zoom(),
        );
        let count = self
            .view
            .session_mut()
            .run("writer.tools.word_count", &json!({}))
            .unwrap_or(Value::Null);
        let n = |k: &str| count["document"][k].as_u64().unwrap_or(0);
        Status {
            title,
            folder,
            modified,
            page: page as u32 + 1,
            pages: pages as u32,
            words: n("words"),
            characters: n("characters"),
            zoom_percent: (zoom * 100.0).round() as u32,
        }
    }

    fn changes(&mut self) -> StateUpdate {
        let c = self.tracker.update(self.view.session_mut());
        StateUpdate {
            commands: c
                .commands
                .into_iter()
                .map(|(id, s)| CommandState {
                    command: id.to_string(),
                    enabled: s.enabled,
                    checked: s.checked,
                })
                .collect(),
            boxes: c.boxes.map(|b| BoxValues {
                style: b.style,
                font: b.font,
                size: b.size,
            }),
            status: self.status(),
            generation: self.view.generation(),
        }
    }

    fn run(&mut self, id: &str, params: &Value) -> Result<Value, RsoError> {
        self.view.run(id, params).map_err(command_error)
    }

    fn suggested_name(&self, pdf: bool) -> String {
        let stem = self.view.session().path().and_then(Path::file_stem).map_or_else(
            || self.view.session().title().to_string(),
            |s| s.to_string_lossy().into_owned(),
        );
        format!("{stem}.{}", if pdf { "pdf" } else { "odt" })
    }

    fn set_zoom(&mut self, z: f64) -> ShellAction {
        self.view.set_zoom(z);
        ShellAction::Done
    }

    fn show_form(&mut self, id: &str, values: Option<Vec<Value>>) -> ShellAction {
        let Some(f) = form(id) else {
            return ShellAction::Failed {
                message: format!("no dialog called {id}"),
            };
        };
        let values = values.unwrap_or_else(|| f.initial(self.view.session_mut()));
        ShellAction::ShowForm {
            form: form_spec(f),
            values: f
                .fields
                .iter()
                .zip(&values)
                .map(|(field, v)| to_field_value(field.kind, v))
                .collect(),
        }
    }

    fn invoke(&mut self, id: &str) -> ShellAction {
        match id {
            "view.zoom_in" => return self.set_zoom(self.view.zoom() * 1.2),
            "view.zoom_out" => return self.set_zoom(self.view.zoom() / 1.2),
            "view.zoom_100" => return self.set_zoom(1.0),
            "view.zoom" => {
                let percent = (self.view.zoom() * 100.0).round();
                return self.show_form("zoom", Some(vec![json!(percent)]));
            }
            _ if is_ui_command(id) => {
                return ShellAction::Window {
                    command: id.to_string(),
                };
            }
            _ => {}
        }
        let failed = |e: RsoError| ShellAction::Failed {
            message: e.to_string(),
        };
        match invoke_of(id) {
            Some(Invoke::Run) => self
                .run(id, &json!({}))
                .map_or_else(failed, |_| ShellAction::Done),
            Some(Invoke::Form(f)) => self.show_form(f, None),
            Some(Invoke::Save) if self.view.session().path().is_some() => self
                .run("writer.file.save", &json!({}))
                .map_or_else(failed, |_| ShellAction::Done),
            Some(Invoke::Save) => ShellAction::AskSavePath {
                command: "writer.file.save_as".to_string(),
                param: "URL".to_string(),
                pdf: false,
                suggested_name: self.suggested_name(false),
            },
            Some(Invoke::SaveFile { param, pdf }) => ShellAction::AskSavePath {
                command: id.to_string(),
                param: param.to_string(),
                pdf,
                suggested_name: self.suggested_name(pdf),
            },
            Some(Invoke::Report) => match self.run(id, &json!({})) {
                Ok(v) => ShellAction::Report {
                    title: label_of(id),
                    text: report_text(id, &v),
                },
                Err(e) => failed(e),
            },
            None => ShellAction::Failed {
                message: format!("{id} can't run from a menu yet"),
            },
        }
    }

    fn submit_form(&mut self, id: &str, values: &[FieldValue]) -> Result<ShellAction, RsoError> {
        let f = form(id).ok_or_else(|| RsoError::Invalid {
            detail: format!("no dialog called {id}"),
        })?;
        if values.len() != f.fields.len() {
            return Err(RsoError::Invalid {
                detail: format!("{id} has {} fields, got {} values", f.fields.len(), values.len()),
            });
        }
        let values: Vec<Value> = f
            .fields
            .iter()
            .zip(values)
            .map(|(field, v)| from_field_value(field.kind, v))
            .collect();
        let missing = f.missing(&values);
        if !missing.is_empty() {
            return Err(RsoError::Invalid {
                detail: format!("Fill in {}", missing.join(", ").replace('~', "")),
            });
        }
        let params = f.params(&values);
        if f.command == "view.zoom" {
            let percent = params["Zoom"].as_f64().unwrap_or(100.0);
            return Ok(self.set_zoom(percent / 100.0));
        }
        self.run(f.command, &params)?;
        Ok(ShellAction::Done)
    }
}

fn report_text(id: &str, v: &Value) -> String {
    if id == "writer.tools.word_count" {
        let line = |k: &str| format!("{} (selection {})", v["document"][k], v["selection"][k]);
        format!(
            "Words: {}\nCharacters including spaces: {}\nCharacters excluding spaces: {}",
            line("words"),
            line("characters"),
            line("charactersWithoutSpaces"),
        )
    } else {
        v.to_string()
    }
}

impl Document {
    fn with(session: Session) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(Inner {
                view: DocumentView::new(session),
                tracker: StateTracker::new(tracked()),
            }),
            listener: Mutex::new(None),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Tells the listener, if there is one, what changed; the document is unlocked by now.
    fn notify(&self) {
        let listener = self.listener.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(l) = listener.as_ref() {
            let update = self.lock().changes();
            l.changed(update);
        }
    }

    fn then_notify<T>(&self, f: impl FnOnce(&mut Inner) -> T) -> T {
        let r = f(&mut self.lock());
        self.notify();
        r
    }
}

#[uniffi::export]
impl Document {
    /// A new, empty text document.
    #[uniffi::constructor]
    pub fn new_text() -> Arc<Self> {
        Self::with(Session::new_text_document())
    }

    /// Opens a file: ODT, OTT, text, HTML or Markdown.
    #[uniffi::constructor]
    pub fn open(path: String) -> Result<Arc<Self>, RsoError> {
        Session::open(Path::new(&path), None)
            .map(Self::with)
            .map_err(|e| RsoError::File {
                detail: format!("Couldn't open {path}: {e}"),
            })
    }

    /// Sets or clears the listener told about every change.
    pub fn set_listener(&self, listener: Option<Box<dyn DocumentListener>>) {
        *self.listener.lock().unwrap_or_else(|e| e.into_inner()) = listener;
    }

    /// What changed since the last call (or the listener's last update); everything the first
    /// time.
    pub fn changes(&self) -> StateUpdate {
        self.lock().changes()
    }

    /// Every command's state, the boxes and the status, as a new window needs them.
    pub fn state(&self) -> StateUpdate {
        let mut i = self.lock();
        i.tracker = StateTracker::new(tracked());
        i.changes()
    }

    pub fn status(&self) -> Status {
        self.lock().status()
    }

    /// Carries out a menu item, button or shortcut, and says what the shell does next.
    pub fn invoke(&self, command: String) -> ShellAction {
        self.then_notify(|i| i.invoke(&command))
    }

    /// Runs the dialog's command with the values the person gave.
    pub fn submit_form(&self, form: String, values: Vec<FieldValue>) -> Result<ShellAction, RsoError> {
        self.then_notify(|i| i.submit_form(&form, &values))
    }

    /// Saves or exports to the path the save dialog gave, for an `AskSavePath` action.
    pub fn save_to(&self, command: String, param: String, path: String) -> Result<(), RsoError> {
        self.then_notify(|i| i.run(&command, &json!({ param: path })).map(|_| ()))
    }

    /// Runs any command with JSON parameters and returns its JSON result.
    pub fn run(&self, command: String, params_json: String) -> Result<String, RsoError> {
        let params: Value = serde_json::from_str(&params_json).map_err(|e| RsoError::Invalid {
            detail: format!("parameters aren't JSON: {e}"),
        })?;
        self.then_notify(|i| i.run(&command, &params).map(|v| v.to_string()))
    }

    /// Applies what was typed in a toolbar box to the selection, as pressing Enter in it does.
    pub fn set_box(&self, kind: BoxKind, value: String) -> Result<(), RsoError> {
        let (command, params) = match kind {
            BoxKind::Style => ("writer.format.style", json!({ "Style": value })),
            BoxKind::FontName => (
                "writer.format.font_name",
                json!({ "CharFontName.FamilyName": value }),
            ),
            BoxKind::FontSize => {
                let points: f64 = value.trim().parse().map_err(|_| RsoError::Invalid {
                    detail: format!("“{value}” isn't a size in points"),
                })?;
                ("writer.format.font_size", json!({ "FontHeight.Height": points }))
            }
        };
        self.then_notify(|i| i.run(command, &params).map(|_| ()))
    }

    /// Undo, or redo; false when there was nothing to undo.
    pub fn undo(&self, redo: bool) -> bool {
        self.then_notify(|i| i.view.undo(redo))
    }

    /// The text the engine's own clipboard holds after Cut or Copy, for the system clipboard.
    pub fn clipboard_text(&self) -> Option<String> {
        self.lock().view.session().clipboard_text()
    }

    // ----- The canvas -----

    /// The visible size of the canvas, in pixels.
    pub fn set_viewport(&self, width: f64, height: f64) {
        self.lock().view.set_viewport(width, height);
    }

    pub fn zoom(&self) -> f64 {
        self.lock().view.zoom()
    }

    /// Sets the zoom (1.0 is 100%), within AOO's 20% to 600%.
    pub fn set_zoom(&self, zoom: f64) {
        self.then_notify(|i| i.view.set_zoom(zoom));
    }

    /// The size of the whole canvas at this zoom.
    pub fn content_size(&self) -> CanvasSize {
        let (width, height) = self.lock().view.content_size();
        CanvasSize { width, height }
    }

    /// Where each page sits on the canvas.
    pub fn page_rects(&self) -> Vec<CanvasRect> {
        self.lock().view.page_rects().into_iter().map(rect).collect()
    }

    /// Bumped on every new layout; page images drawn before are stale.
    pub fn generation(&self) -> u64 {
        self.lock().view.generation()
    }

    /// Draws a page at the zoom times `device_scale` (2.0 on a Retina or 200% screen).
    pub fn render_page(&self, page: u32, device_scale: f64, format: PixelFormat) -> Option<PageImage> {
        let img = self.lock().view.render_page(page as usize, device_scale)?;
        let mut data = img.data;
        if format == PixelFormat::Bgra {
            for px in data.as_chunks_mut::<4>().0 {
                px.swap(0, 2);
            }
        }
        Some(PageImage {
            page,
            width: img.width,
            height: img.height,
            stride: img.width * 4,
            data,
        })
    }

    /// The caret, one pixel wide.
    pub fn caret_rect(&self) -> Option<CanvasRect> {
        self.lock().view.caret_rect().map(rect)
    }

    pub fn selection_rects(&self) -> Vec<CanvasRect> {
        self.lock().view.selection_rects().into_iter().map(rect).collect()
    }

    // ----- Input -----

    /// A key the input method didn't take.
    pub fn key(&self, key: KeyEvent) -> Outcome {
        let k = Key {
            name: key.name,
            ctrl: key.ctrl,
            shift: key.shift,
            alt: key.alt,
        };
        self.then_notify(|i| outcome(i.view.key(&k)))
    }

    /// A press of the primary button; `clicks` counts presses in a row, `extend` is Shift.
    pub fn click(&self, x: f64, y: f64, clicks: u32, extend: bool) -> Outcome {
        self.then_notify(|i| outcome(i.view.click(x, y, clicks, extend)))
    }

    /// The pointer moved with the button down.
    pub fn drag(&self, x: f64, y: f64) -> Outcome {
        self.then_notify(|i| outcome(i.view.drag(x, y)))
    }

    /// Typed or committed text.
    pub fn commit(&self, text: String) -> Outcome {
        self.then_notify(|i| outcome(i.view.commit(&text)))
    }

    /// The input method is composing `text`, its caret `cursor` UTF-16 units in; empty to end.
    pub fn set_preedit(&self, text: String, cursor: u32) {
        let chars: Vec<char> = text.chars().collect();
        self.then_notify(|i| i.view.set_preedit(&text, chars_at(&chars, cursor)));
    }

    pub fn preedit(&self) -> Option<Preedit> {
        let i = self.lock();
        let (text, cursor) = i.view.preedit()?;
        let chars: Vec<char> = text.chars().collect();
        Some(Preedit {
            text: text.to_string(),
            cursor: units(&chars, cursor),
        })
    }

    /// The caret's paragraph, for an input method that reads around the caret.
    pub fn surrounding(&self) -> Option<Surrounding> {
        let s = self.lock().view.surrounding()?;
        Some(Surrounding {
            cursor: units_of_bytes(&s.text, s.cursor),
            anchor: units_of_bytes(&s.text, s.anchor),
            text: s.text,
        })
    }

    /// Deletes `count` UTF-16 units starting `offset` units from the caret.
    pub fn delete_surrounding(&self, offset: i32, count: u32) -> Outcome {
        self.then_notify(|i| {
            let Some(s) = i.view.surrounding() else {
                return Outcome::Ignored;
            };
            let chars: Vec<char> = s.text.chars().collect();
            let caret = s.text[..s.cursor].chars().count();
            let at = i64::from(units(&chars, caret)) + i64::from(offset);
            if at < 0 {
                return Outcome::Ignored;
            }
            let start = chars_at(&chars, at as u32);
            let end_units = at as u32 + count;
            let mut end = chars_at(&chars, end_units);
            if units(&chars, end) < end_units && end < chars.len() {
                end += 1;
            }
            outcome(
                i.view
                    .delete_surrounding(start as isize - caret as isize, end.saturating_sub(start)),
            )
        })
    }

    /// Selects from `anchor` to `cursor`, UTF-16 units into the caret's paragraph (the text
    /// `surrounding` gives); false when either is past its end.
    pub fn select_surrounding(&self, anchor: u32, cursor: u32) -> bool {
        self.then_notify(|i| {
            let Some(s) = i.view.surrounding() else {
                return false;
            };
            let chars: Vec<char> = s.text.chars().collect();
            let total = units(&chars, chars.len());
            if anchor > total || cursor > total {
                return false;
            }
            i.view
                .select_surrounding(chars_at(&chars, anchor), chars_at(&chars, cursor))
        })
    }

    // ----- Accessibility -----

    /// The document as one text, for the platform's text accessibility interface.
    pub fn accessible_text(&self) -> AccessibleText {
        let flat = DocText::new(&self.lock().view).flat();
        let mut at = Vec::with_capacity(flat.text.len() + 1);
        let mut u = 0u32;
        at.push(0);
        for c in &flat.text {
            u += c.len_utf16() as u32;
            at.push(u);
        }
        let unit = |i: usize| at[i.min(flat.text.len())];
        let ranges = |r: &[(usize, usize)]| {
            r.iter()
                .map(|&(a, b)| TextRange {
                    start: unit(a),
                    end: unit(b),
                })
                .collect()
        };
        AccessibleText {
            text: flat.text.iter().collect(),
            caret: unit(flat.caret),
            anchor: unit(flat.anchor),
            lines: ranges(&flat.lines),
            paragraphs: ranges(&flat.paragraphs),
        }
    }
}
