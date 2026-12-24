//! The document view: pages placed for the screen, the caret and selection drawn on them, and
//! clicks, keys and input-method text turned into editing commands.
//!
//! This is the part of AOO's `SwEditWin` (`sw/source/ui/docvw/edtwin.cxx`) and `SwViewShell` that
//! doesn't depend on a window system. A shell gives it pointer positions in canvas pixels, key
//! names and composed text, draws the page images it returns, and draws the caret, selection and
//! input-method text where it says. Coordinates are canvas pixels, from the top left of the
//! scrolled area before scrolling, at the view's zoom; the shell multiplies by its own device
//! scale when it draws.

use std::collections::HashMap;
use std::slice;

use rso_engine::CommandError;
use rso_engine::document::lay_out;
use rso_engine::session::Session;
use rso_engine::writer::writer_registry;
use rso_model_text::edit::{Pos, TextId, paragraphs, tables};
use rso_model_text::model::{Inline, inline_text};
use rso_render::Renderer;
use serde_json::{Map, Value, json};

use crate::menus::{Invoke, UI_COMMANDS, invoke_of};

/// Pixels between pages and around them.
pub const GAP: f64 = 16.0;
/// Screen pixels per inch at 100%.
pub const SCREEN_DPI: f64 = 96.0;
/// The zoom range AOO offers (`MINZOOM`, `MAXZOOM` in `sw/inc/view.hxx`).
pub const MIN_ZOOM: f64 = 0.2;
pub const MAX_ZOOM: f64 = 6.0;

/// A rectangle in canvas pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    pub fn intersects(&self, o: &Rect) -> bool {
        self.x < o.x + o.width
            && o.x < self.x + self.width
            && self.y < o.y + o.height
            && o.y < self.y + self.height
    }
}

/// A line of editable text as laid out, in points on its page.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub page: usize,
    pub text: TextId,
    pub para: usize,
    pub start: usize,
    pub end: usize,
    /// The x of each caret position from `start` to `end`.
    pub carets: Vec<f64>,
    pub top: f64,
    pub height: f64,
    pub baseline: f64,
}

impl Line {
    fn caret_x(&self, offset: usize) -> f64 {
        let i = offset.clamp(self.start, self.end) - self.start;
        self.carets.get(i).or(self.carets.last()).copied().unwrap_or(0.0)
    }

    fn offset_at(&self, x: f64) -> usize {
        let mut best = (f64::INFINITY, self.start);
        for (i, cx) in self.carets.iter().enumerate() {
            let d = (cx - x).abs();
            if d < best.0 {
                best = (d, self.start + i);
            }
        }
        best.1
    }

    fn left(&self) -> f64 {
        self.carets.iter().copied().fold(f64::INFINITY, f64::min)
    }

    fn right(&self) -> f64 {
        self.carets.iter().copied().fold(f64::NEG_INFINITY, f64::max)
    }
}

/// A key as the shell names it: a single character (`a`, `]`, `-`) or a key name (`Left`,
/// `Enter`, `Backspace`, `Tab`, `Home`, `PageDown`, `F12`, `Space`...), with its modifiers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub name: String,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Key {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            ctrl: false,
            shift: false,
            alt: false,
        }
    }

    pub fn ctrl(mut self) -> Self {
        self.ctrl = true;
        self
    }

    pub fn shift(mut self) -> Self {
        self.shift = true;
        self
    }

    /// Parses a shortcut as the command registry writes it, such as `Ctrl+Shift+Left`.
    pub fn parse(s: &str) -> Option<Key> {
        let (mods, name) = match s.rsplit_once('+') {
            Some((m, "")) => (m.strip_suffix('+')?, "+"),
            Some((m, n)) => (m, n),
            None => ("", s),
        };
        let mut k = Key::new(normal_name(name));
        for m in mods.split('+').filter(|m| !m.is_empty()) {
            match m {
                "Ctrl" => k.ctrl = true,
                "Shift" => k.shift = true,
                "Alt" => k.alt = true,
                _ => return None,
            }
        }
        Some(k)
    }

    fn lookup(&self) -> (bool, bool, bool, String) {
        (
            self.ctrl,
            self.shift,
            self.alt,
            normal_name(&self.name).to_lowercase(),
        )
    }
}

fn normal_name(n: &str) -> &str {
    match n {
        "plus" => "+",
        "minus" => "-",
        "Return" => "Enter",
        _ => n,
    }
}

/// What a key or click came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Not for the document: the shell can pass it on.
    Ignored,
    /// Done; the caret, the selection or the pages may have changed.
    Done,
    /// The shell has to carry out this command itself: it asks for something first (a form, a
    /// file name) or acts on the window (zoom, new, close).
    Invoke(&'static str),
}

/// Text around the caret for an input method: the caret's paragraph with objects as U+FFFC, and
/// the caret and selection anchor as byte offsets into it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Surrounding {
    pub text: String,
    pub cursor: usize,
    pub anchor: usize,
}

/// One page drawn: premultiplied RGBA, rows of `width * 4` bytes.
pub struct PageImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// A document open in a window.
pub struct DocumentView {
    session: Session,
    layout: rso_scene::Document,
    lines: Vec<Line>,
    zoom: f64,
    viewport: (f64, f64),
    renderer: Option<(f64, Renderer)>,
    /// Bumped on every new layout, so a shell knows to drop its page images.
    generation: u64,
    /// Where Up and Down aim, in points, kept while they repeat.
    goal_x: Option<f64>,
    preedit: Option<(String, usize)>,
    keys: HashMap<(bool, bool, bool, String), &'static str>,
}

fn key_map() -> HashMap<(bool, bool, bool, String), &'static str> {
    let mut m = HashMap::new();
    for u in UI_COMMANDS {
        if let Some(k) = u.shortcut.and_then(Key::parse) {
            m.insert(k.lookup(), u.id);
        }
    }
    let reg = writer_registry();
    for id in reg.ids() {
        if let Some(k) = reg.get(id).and_then(|s| s.shortcut).and_then(Key::parse) {
            m.insert(k.lookup(), id);
        }
    }
    m
}

impl DocumentView {
    pub fn new(session: Session) -> Self {
        let mut v = Self {
            session,
            layout: rso_scene::Document::default(),
            lines: vec![],
            zoom: 1.0,
            viewport: (800.0, 600.0),
            renderer: None,
            generation: 0,
            goal_x: None,
            preedit: None,
            keys: key_map(),
        };
        v.relayout();
        v
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The session, to change it directly; call [`DocumentView::relayout`] after a change to the
    /// document.
    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn layout(&self) -> &rso_scene::Document {
        &self.layout
    }

    /// Every line of editable text, page by page.
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// Lays the document out again and maps its lines back to paragraphs.
    pub fn relayout(&mut self) {
        let doc = self.session.document();
        self.layout = lay_out(doc);
        let mut by_addr: HashMap<usize, (TextId, usize)> = HashMap::new();
        for (i, p) in paragraphs(&doc.text, &TextId::Body).into_iter().enumerate() {
            by_addr.insert(std::ptr::from_ref(p) as usize, (TextId::Body, i));
        }
        for table in 0..tables(&doc.text).len() {
            for cell in doc.text.cell_names(table) {
                let id = TextId::Cell { table, cell };
                for (i, p) in paragraphs(&doc.text, &id).into_iter().enumerate() {
                    by_addr.insert(std::ptr::from_ref(p) as usize, (id.clone(), i));
                }
            }
        }
        self.lines = self
            .layout
            .pages
            .iter()
            .enumerate()
            .flat_map(|(page, pg)| {
                let by_addr = &by_addr;
                pg.text_lines().into_iter().filter_map(move |l| {
                    let (text, para) = by_addr.get(&l.para)?.clone();
                    Some(Line {
                        page,
                        text,
                        para,
                        start: l.start,
                        end: l.end,
                        carets: l.carets.clone(),
                        top: l.top,
                        height: l.height,
                        baseline: l.baseline,
                    })
                })
            })
            .collect();
        self.generation += 1;
    }

    // ----- Geometry -----

    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    pub fn set_zoom(&mut self, zoom: f64) {
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
    }

    /// Canvas pixels per point.
    pub fn scale(&self) -> f64 {
        self.zoom * SCREEN_DPI / 72.0
    }

    /// The visible size of the canvas, in pixels.
    pub fn set_viewport(&mut self, width: f64, height: f64) {
        self.viewport = (width, height);
    }

    /// The size of the whole canvas.
    pub fn content_size(&self) -> (f64, f64) {
        let s = self.scale();
        let w = self.layout.pages.iter().map(|p| p.width * s).fold(0.0, f64::max) + 2.0 * GAP;
        let h = self.layout.pages.iter().map(|p| p.height * s + GAP).sum::<f64>() + GAP;
        (w.ceil(), h.ceil())
    }

    /// Where each page sits on the canvas.
    pub fn page_rects(&self) -> Vec<Rect> {
        let s = self.scale();
        let width = self.content_size().0.max(self.viewport.0);
        let mut y = GAP;
        self.layout
            .pages
            .iter()
            .map(|p| {
                let r = Rect {
                    x: ((width - p.width * s) / 2.0).floor(),
                    y,
                    width: p.width * s,
                    height: p.height * s,
                };
                y += r.height + GAP;
                r
            })
            .collect()
    }

    fn to_canvas(&self, page: usize, x: f64, y: f64) -> (f64, f64) {
        let r = self.page_rects()[page];
        (r.x + x * self.scale(), r.y + y * self.scale())
    }

    /// The rectangle of a line on the canvas.
    pub fn line_rect(&self, line: &Line) -> Rect {
        let (x0, y0) = self.to_canvas(line.page, line.left(), line.top);
        let (x1, _) = self.to_canvas(line.page, line.right(), line.top);
        Rect {
            x: x0,
            y: y0,
            width: (x1 - x0).max(1.0),
            height: line.height * self.scale(),
        }
    }

    /// The rectangle of the characters from `a` to `b` on a line.
    pub fn span_rect(&self, line: &Line, a: usize, b: usize) -> Rect {
        let (x0, y0) = self.to_canvas(line.page, line.caret_x(a), line.top);
        let (x1, _) = self.to_canvas(line.page, line.caret_x(b), line.top);
        Rect {
            x: x0.min(x1),
            y: y0,
            width: (x1 - x0).abs(),
            height: line.height * self.scale(),
        }
    }

    /// Draws a page at the view's zoom times the shell's device scale.
    pub fn render_page(&mut self, page: usize, device_scale: f64) -> Option<PageImage> {
        let dpi = SCREEN_DPI * self.zoom * device_scale;
        if self.renderer.as_ref().is_none_or(|(d, _)| *d != dpi) {
            self.renderer = Some((dpi, Renderer::new(dpi)));
        }
        let (_, r) = self.renderer.as_ref()?;
        let p = self.layout.pages.get(page)?;
        let pixmap = r.render(p);
        Some(PageImage {
            width: pixmap.width(),
            height: pixmap.height(),
            data: pixmap.take(),
        })
    }

    // ----- Caret and selection -----

    fn line_of(&self, text: &TextId, pos: Pos) -> Option<usize> {
        let mut found = None;
        for (i, l) in self.lines.iter().enumerate() {
            if &l.text == text && l.para == pos.para && l.start <= pos.offset {
                found = Some(i);
            }
        }
        found
    }

    /// The caret, as a rectangle one pixel wide.
    pub fn caret_rect(&self) -> Option<Rect> {
        let c = self.session.cursor();
        let l = &self.lines[self.line_of(&c.text, c.point)?];
        let (x, y) = self.to_canvas(l.page, l.caret_x(c.point.offset), l.top);
        Some(Rect {
            x: x.round(),
            y,
            width: 1.0_f64.max(self.zoom.round()),
            height: l.height * self.scale(),
        })
    }

    /// What the selection covers, line by line.
    pub fn selection_rects(&self) -> Vec<Rect> {
        let sel = self.session.selection();
        let mut out = Vec::new();
        if let Some(cells) = &sel.cells {
            let ((c0, r0), (c1, r1)) = cells.bounds();
            for l in &self.lines {
                if let TextId::Cell { table, cell } = &l.text
                    && *table == cells.table
                    && let Some((c, r)) = rso_model_text::edit::parse_cell_name(cell)
                    && (c0..=c1).contains(&c)
                    && (r0..=r1).contains(&r)
                {
                    out.push(self.line_rect(l));
                }
            }
            return out;
        }
        for c in sel.more.iter().chain([&sel.cursor]) {
            if c.anchor == c.point {
                continue;
            }
            let (a, b) = if (c.anchor.para, c.anchor.offset) <= (c.point.para, c.point.offset) {
                (c.anchor, c.point)
            } else {
                (c.point, c.anchor)
            };
            for l in self
                .lines
                .iter()
                .filter(|l| l.text == c.text && (a.para..=b.para).contains(&l.para))
            {
                let from = if l.para == a.para {
                    a.offset.max(l.start)
                } else {
                    l.start
                };
                let to = if l.para == b.para {
                    b.offset.min(l.end)
                } else {
                    l.end
                };
                if from < to || (from == to && l.para < b.para && to == l.end) {
                    let mut r = self.span_rect(l, from, to);
                    // A paragraph end inside the selection shows as a little space.
                    if l.para < b.para && to == l.end {
                        r.width += 4.0 * self.zoom;
                    }
                    out.push(r);
                }
            }
        }
        out
    }

    /// The text being composed by the input method, and the caret inside it in characters.
    pub fn preedit(&self) -> Option<(&str, usize)> {
        self.preedit.as_ref().map(|(s, c)| (s.as_str(), *c))
    }

    // ----- Hit testing -----

    /// The text position nearest a canvas point.
    pub fn hit(&self, x: f64, y: f64) -> Option<(TextId, Pos)> {
        let rects = self.page_rects();
        let page = rects
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let da = (a.y - y).max(y - (a.y + a.height)).max(0.0);
                let db = (b.y - y).max(y - (b.y + b.height)).max(0.0);
                da.total_cmp(&db)
            })
            .map(|(i, _)| i)?;
        let r = rects[page];
        let (px, py) = ((x - r.x) / self.scale(), (y - r.y) / self.scale());
        let dist = |l: &Line| {
            let dy = (l.top - py).max(py - (l.top + l.height)).max(0.0);
            let dx = (l.left() - px).max(px - l.right()).max(0.0);
            (dy, dx)
        };
        let on_page: Vec<&Line> = self.lines.iter().filter(|l| l.page == page).collect();
        let pool: Vec<&Line> = if on_page.is_empty() {
            self.lines.iter().collect()
        } else {
            on_page
        };
        let l = pool
            .into_iter()
            .min_by(|a, b| dist(a).partial_cmp(&dist(b)).unwrap_or(std::cmp::Ordering::Equal))?;
        Some((
            l.text.clone(),
            Pos {
                para: l.para,
                offset: l.offset_at(px),
            },
        ))
    }

    fn goto_params(&self, text: &TextId, at: Pos, to: Option<Pos>) -> Option<Value> {
        let mut m = Map::new();
        if let TextId::Cell { table, cell } = text {
            let name = tables(&self.session.document().text)
                .get(*table)?
                .name()?
                .to_string();
            m.insert("Table".into(), json!(name));
            m.insert("Cell".into(), json!(cell));
        }
        m.insert("Paragraph".into(), json!(at.para));
        m.insert("Offset".into(), json!(at.offset));
        if let Some(to) = to {
            m.insert("ToParagraph".into(), json!(to.para));
            m.insert("ToOffset".into(), json!(to.offset));
        }
        Some(Value::Object(m))
    }

    /// Puts the caret at `pos`, or with `extend` selects from the selection's anchor to it.
    pub fn move_to(&mut self, text: &TextId, pos: Pos, extend: bool) -> bool {
        let c = self.session.cursor().clone();
        // Extending from one cell into another of the same table selects whole cells.
        if extend
            && c.text != *text
            && let (
                TextId::Cell {
                    table: t1,
                    cell: from,
                },
                TextId::Cell { table: t2, cell: to },
            ) = (&c.text, text)
            && t1 == t2
        {
            let Some(name) = tables(&self.session.document().text)
                .get(*t1)
                .and_then(|t| t.name())
                .map(str::to_string)
            else {
                return false;
            };
            let p = json!({ "Table": name, "Cell": from, "ToCell": to });
            return self.session.run("writer.nav.goto", &p).is_ok();
        }
        // A selection doesn't reach from one text into another yet (out of a table, or from
        // the body into a cell), so it stays where it is, as the engine's own Shift+Down does.
        if extend && c.text != *text {
            return false;
        }
        let params = if extend && c.text == *text {
            self.goto_params(text, c.anchor, Some(pos))
        } else {
            self.goto_params(text, pos, None)
        };
        params.is_some_and(|p| self.session.run("writer.nav.goto", &p).is_ok())
    }

    /// A press of the primary button: `clicks` counts presses in a row (2 selects a word, 3 the
    /// paragraph); `extend` is the Shift key.
    pub fn click(&mut self, x: f64, y: f64, clicks: u32, extend: bool) -> Outcome {
        self.goal_x = None;
        let Some((text, pos)) = self.hit(x, y) else {
            return Outcome::Ignored;
        };
        match clicks {
            2 => {
                self.move_to(&text, pos, false);
                let _ = self.session.run("writer.nav.select_word", &json!({}));
            }
            n if n >= 3 => {
                if let Some(mut p) = self.goto_params(
                    &text,
                    Pos {
                        para: pos.para,
                        offset: 0,
                    },
                    None,
                ) {
                    p["ToParagraph"] = json!(pos.para);
                    let _ = self.session.run("writer.nav.goto", &p);
                }
            }
            _ => {
                self.move_to(&text, pos, extend);
            }
        }
        Outcome::Done
    }

    /// The pointer moved with the button down.
    pub fn drag(&mut self, x: f64, y: f64) -> Outcome {
        match self.hit(x, y) {
            Some((text, pos)) => {
                self.move_to(&text, pos, true);
                Outcome::Done
            }
            None => Outcome::Ignored,
        }
    }

    // ----- Commands and keys -----

    /// Runs a command, laying the document out again if it changed.
    pub fn run(&mut self, id: &str, params: &Value) -> Result<Value, CommandError> {
        let mutates = writer_registry().get(id).is_some_and(|s| s.mutates);
        let v = self.session.run(id, params);
        if mutates && v.is_ok() {
            self.relayout();
        }
        v
    }

    /// Undo or redo, laying out again.
    pub fn undo(&mut self, redo: bool) -> bool {
        let done = if redo {
            self.session.redo()
        } else {
            self.session.undo()
        };
        if done {
            self.relayout();
        }
        done
    }

    /// A key press the input method didn't take.
    pub fn key(&mut self, key: &Key) -> Outcome {
        if !key.ctrl && !key.alt {
            let moved = match key.name.as_str() {
                "Up" => Some(self.move_line(false, key.shift)),
                "Down" => Some(self.move_line(true, key.shift)),
                "PageUp" => Some(self.move_page(false, key.shift)),
                "PageDown" => Some(self.move_page(true, key.shift)),
                "Home" => Some(self.line_edge(false, key.shift)),
                "End" => Some(self.line_edge(true, key.shift)),
                _ => None,
            };
            if let Some(m) = moved {
                return if m { Outcome::Done } else { Outcome::Ignored };
            }
        }
        self.goal_x = None;
        let Some(&id) = self.keys.get(&key.lookup()) else {
            return Outcome::Ignored;
        };
        if UI_COMMANDS.iter().any(|u| u.id == id) {
            return Outcome::Invoke(id);
        }
        // Tab outside a table types a tab.
        if (id == "writer.table.next_cell" || id == "writer.table.prev_cell") && !self.session.in_table() {
            if id == "writer.table.prev_cell" {
                return Outcome::Ignored;
            }
            return match self.run("writer.edit.insert_text", &json!({ "Text": "\t" })) {
                Ok(_) => Outcome::Done,
                Err(_) => Outcome::Ignored,
            };
        }
        match invoke_of(id) {
            Some(Invoke::Run) => {
                let _ = self.run(id, &json!({}));
                Outcome::Done
            }
            Some(_) => Outcome::Invoke(id),
            None => Outcome::Ignored,
        }
    }

    fn current_line(&self) -> Option<usize> {
        let c = self.session.cursor();
        self.line_of(&c.text, c.point)
    }

    fn line_edge(&mut self, end: bool, extend: bool) -> bool {
        self.goal_x = None;
        let Some(i) = self.current_line() else {
            return false;
        };
        let l = &self.lines[i];
        let wrapped = self
            .lines
            .get(i + 1)
            .is_some_and(|n| n.text == l.text && n.para == l.para && n.start == l.end);
        let offset = match (end, wrapped) {
            (false, _) => l.start,
            // At a soft line end the next line starts at the same offset; stop before the space
            // the line broke at so the caret stays on this line.
            (true, true) if l.end > l.start => l.end - 1,
            (true, _) => l.end,
        };
        let (text, para) = (l.text.clone(), l.para);
        self.move_to(&text, Pos { para, offset }, extend)
    }

    fn move_line(&mut self, down: bool, extend: bool) -> bool {
        let Some(i) = self.current_line() else {
            return false;
        };
        let cur = &self.lines[i];
        let goal = *self
            .goal_x
            .get_or_insert_with(|| cur.caret_x(self.session.cursor().point.offset));
        let here = (cur.page, cur.top);
        let eps = cur.height / 4.0;
        let candidates: Vec<&Line> = self
            .lines
            .iter()
            .filter(|l| {
                if down {
                    (l.page, l.top) > (here.0, here.1 + eps)
                } else {
                    (l.page, l.top + eps) < here
                }
            })
            .collect();
        let under: Vec<&Line> = candidates
            .iter()
            .copied()
            .filter(|l| l.left() - 1.0 <= goal && goal <= l.right() + 1.0)
            .collect();
        let pool = if under.is_empty() { candidates } else { under };
        let key = |l: &&Line| (l.page, l.top);
        let best = if down {
            pool.into_iter()
                .min_by(|a, b| key(a).partial_cmp(&key(b)).unwrap())
        } else {
            pool.into_iter()
                .max_by(|a, b| key(a).partial_cmp(&key(b)).unwrap())
        };
        let Some(t) = best else { return false };
        let (text, pos) = (
            t.text.clone(),
            Pos {
                para: t.para,
                offset: t.offset_at(goal),
            },
        );
        let goal_x = self.goal_x;
        let moved = self.move_to(&text, pos, extend);
        self.goal_x = goal_x;
        moved
    }

    fn move_page(&mut self, down: bool, extend: bool) -> bool {
        self.goal_x = None;
        let Some(c) = self.caret_rect() else { return false };
        let dy = self.viewport.1.max(40.0) - 20.0;
        let y = if down { c.y + dy } else { c.y - dy };
        match self.hit(c.x, y.max(0.0)) {
            Some((text, pos)) => self.move_to(&text, pos, extend),
            None => false,
        }
    }

    // ----- Input methods -----

    /// The input method is composing `text`, with its caret `cursor` characters in.
    pub fn set_preedit(&mut self, text: &str, cursor: usize) {
        self.preedit = (!text.is_empty()).then(|| (text.to_string(), cursor));
    }

    /// The input method committed `text`: it goes into the document as typing.
    pub fn commit(&mut self, text: &str) -> Outcome {
        self.preedit = None;
        self.goal_x = None;
        if text.is_empty() {
            return Outcome::Ignored;
        }
        // Writer starts a new paragraph for a typed line feed.
        let text = text.replace("\r\n", "\r").replace('\n', "\r");
        match self.run("writer.edit.insert_text", &json!({ "Text": text })) {
            Ok(_) => Outcome::Done,
            Err(_) => Outcome::Ignored,
        }
    }

    /// The caret's paragraph, for an input method that reads around the caret.
    pub fn surrounding(&self) -> Option<Surrounding> {
        let c = self.session.cursor();
        let p = *paragraphs(&self.session.document().text, &c.text).get(c.point.para)?;
        let chars = writer_chars(&p.content);
        let byte = |off: usize| chars.iter().take(off).map(|c| c.len_utf8()).sum::<usize>();
        let anchor = if c.anchor.para == c.point.para {
            c.anchor.offset
        } else {
            c.point.offset
        };
        Some(Surrounding {
            text: chars.iter().collect(),
            cursor: byte(c.point.offset),
            anchor: byte(anchor),
        })
    }

    /// Deletes `count` characters starting `offset` characters from the caret, for an input
    /// method that replaces what it already committed.
    pub fn delete_surrounding(&mut self, offset: isize, count: usize) -> Outcome {
        let c = self.session.cursor().clone();
        let Some(start) = c.point.offset.checked_add_signed(offset) else {
            return Outcome::Ignored;
        };
        let at = Pos {
            para: c.point.para,
            offset: start,
        };
        let to = Pos {
            para: c.point.para,
            offset: start + count,
        };
        if count == 0 || self.goto_params(&c.text, at, Some(to)).is_none() {
            return Outcome::Ignored;
        }
        let p = self.goto_params(&c.text, at, Some(to)).unwrap_or_default();
        if self.session.run("writer.nav.goto", &p).is_err() {
            return Outcome::Ignored;
        }
        match self.run("writer.edit.delete", &json!({})) {
            Ok(_) => Outcome::Done,
            Err(_) => Outcome::Ignored,
        }
    }

    /// Selects from `anchor` to `cursor`, offsets in characters into the caret's paragraph, for
    /// an input method that moves the selection itself; false when either is past the end.
    pub fn select_surrounding(&mut self, anchor: usize, cursor: usize) -> bool {
        let c = self.session.cursor().clone();
        let Some(len) = paragraphs(&self.session.document().text, &c.text)
            .get(c.point.para)
            .map(|p| writer_chars(&p.content).len())
        else {
            return false;
        };
        if anchor > len || cursor > len {
            return false;
        }
        let at = |offset| Pos {
            para: c.point.para,
            offset,
        };
        let params = if anchor == cursor {
            self.goto_params(&c.text, at(cursor), None)
        } else {
            self.goto_params(&c.text, at(anchor), Some(at(cursor)))
        };
        params.is_some_and(|p| self.session.run("writer.nav.goto", &p).is_ok())
    }

    /// The window title: the document's name, marked when it has unsaved changes.
    pub fn title(&self) -> String {
        let name = self.session.path().and_then(|p| p.file_name()).map_or_else(
            || self.session.title().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        if self.session.is_modified() {
            format!("\u{2022} {name}")
        } else {
            name
        }
    }
}

/// A paragraph's content as one character per Writer character: objects that aren't text show
/// as U+FFFC.
pub fn writer_chars(content: &[Inline]) -> Vec<char> {
    let mut out = Vec::new();
    for i in content {
        match i {
            Inline::Span(s) => out.extend(writer_chars(&s.content)),
            _ => {
                let mut t = String::new();
                inline_text(slice::from_ref(i), &mut t);
                let w = i.width();
                if t.chars().count() == w {
                    out.extend(t.chars());
                } else {
                    out.extend(std::iter::repeat_n('\u{FFFC}', w));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> DocumentView {
        let mut v = DocumentView::new(Session::new_text_document());
        v.commit(text);
        v
    }

    #[test]
    fn shortcuts_parse() {
        assert_eq!(
            Key::parse("Ctrl+Shift+Left"),
            Some(Key::new("Left").ctrl().shift())
        );
        assert_eq!(Key::parse("Ctrl+]"), Some(Key::new("]").ctrl()));
        assert_eq!(Key::parse("Ctrl+plus"), Some(Key::new("+").ctrl()));
        assert_eq!(Key::parse("Ctrl++"), Some(Key::new("+").ctrl()));
        assert_eq!(Key::parse("F12"), Some(Key::new("F12")));
    }

    #[test]
    fn a_new_document_has_one_page_and_a_caret() {
        let v = DocumentView::new(Session::new_text_document());
        assert_eq!(v.layout().pages.len(), 1);
        let pages = v.page_rects();
        // A4 or Letter at 96 dpi is about 794 or 816 pixels wide.
        assert!((790.0..820.0).contains(&pages[0].width), "{:?}", pages[0]);
        let c = v.caret_rect().unwrap();
        assert!(pages[0].contains(c.x, c.y), "{c:?} {:?}", pages[0]);
        assert!(c.height > 10.0);
    }

    #[test]
    fn typing_moves_the_caret_right() {
        let mut v = DocumentView::new(Session::new_text_document());
        let x0 = v.caret_rect().unwrap().x;
        v.commit("Hello");
        assert_eq!(v.session().text().get_string(&TextId::Body), "Hello");
        let x1 = v.caret_rect().unwrap().x;
        assert!(x1 > x0 + 20.0, "{x0} {x1}");
    }

    #[test]
    fn clicking_puts_the_caret_where_the_click_was() {
        let mut v = typed("Hello world");
        let line = v.lines()[0].clone();
        let r = v.span_rect(&line, 0, 5);
        v.click(r.x + r.width - 1.0, r.y + r.height / 2.0, 1, false);
        assert_eq!(v.session().cursor().point, Pos { para: 0, offset: 5 });
        // Shift-click selects.
        v.click(r.x, r.y + 2.0, 1, true);
        assert_eq!(v.session().cursor().anchor.offset, 5);
        assert_eq!(v.session().cursor().point.offset, 0);
        assert_eq!(v.selection_rects().len(), 1);
        // A double click selects the word.
        v.click(r.x + 3.0, r.y + 2.0, 2, false);
        assert_eq!(v.session().clipboard_text(), None);
        let c = v.session().cursor();
        assert_eq!(
            (
                c.anchor.offset.min(c.point.offset),
                c.anchor.offset.max(c.point.offset)
            ),
            (0, 5)
        );
    }

    #[test]
    fn keys_run_their_commands() {
        let mut v = typed("Hello");
        assert_eq!(v.key(&Key::new("Left")), Outcome::Done);
        assert_eq!(v.session().cursor().point.offset, 4);
        assert_eq!(v.key(&Key::new("Home")), Outcome::Done);
        assert_eq!(v.session().cursor().point.offset, 0);
        assert_eq!(v.key(&Key::new("End").shift()), Outcome::Done);
        assert_eq!(v.session().cursor().anchor.offset, 0);
        assert_eq!(v.session().cursor().point.offset, 5);
        assert_eq!(v.key(&Key::new("b").ctrl()), Outcome::Done);
        let got = v
            .session_mut()
            .run("writer.format.get", &json!({ "Names": ["CharWeight"] }))
            .unwrap();
        assert_eq!(got["CharWeight"].as_f64(), Some(150.0));
        assert_eq!(v.key(&Key::new("Enter")), Outcome::Done);
        assert_eq!(v.session().text().get_string(&TextId::Body), "\n");
        assert_eq!(v.key(&Key::new("z").ctrl()), Outcome::Done);
        assert_eq!(
            v.key(&Key::new("h").ctrl()),
            Outcome::Invoke("writer.edit.find_replace")
        );
        assert_eq!(v.key(&Key::new("s").ctrl()), Outcome::Invoke("writer.file.save"));
        assert_eq!(v.key(&Key::new("+").ctrl()), Outcome::Invoke("view.zoom_in"));
        assert_eq!(
            v.key(&Key {
                alt: true,
                ..Key::new("q")
            }),
            Outcome::Ignored
        );
    }

    #[test]
    fn tab_types_a_tab_outside_tables_and_moves_inside() {
        let mut v = typed("a");
        v.key(&Key::new("Tab"));
        assert_eq!(v.session().text().get_string(&TextId::Body), "a\t");
        v.run("writer.insert.table", &json!({ "Columns": 2, "Rows": 1 }))
            .unwrap();
        assert!(v.session().in_table());
        assert_eq!(v.session().table_cell().as_deref(), Some("Table1:A1"));
        v.key(&Key::new("Tab"));
        assert_eq!(v.session().table_cell().as_deref(), Some("Table1:B1"));
    }

    #[test]
    fn up_and_down_follow_the_layout() {
        let words = "word ".repeat(60);
        let mut v = typed(words.trim_end());
        let lines: Vec<Line> = v.lines().iter().filter(|l| l.para == 0).cloned().collect();
        assert!(lines.len() >= 2, "the paragraph wraps");
        v.key(&Key::new("Home").ctrl());
        assert_eq!(v.session().cursor().point.offset, 0);
        v.key(&Key::new("Down"));
        let p = v.session().cursor().point;
        assert_eq!(p.para, 0);
        assert_eq!(p.offset, lines[1].start);
        v.key(&Key::new("End"));
        let end = v.session().cursor().point.offset;
        assert!(end > lines[1].start && end <= lines[1].end);
        assert_eq!(v.current_line(), v.lines().iter().position(|l| *l == lines[1]));
        v.key(&Key::new("Up"));
        assert_eq!(v.current_line(), v.lines().iter().position(|l| *l == lines[0]));
    }

    #[test]
    fn clicks_go_into_table_cells() {
        let mut v = DocumentView::new(Session::new_text_document());
        v.run("writer.insert.table", &json!({ "Columns": 2, "Rows": 2 }))
            .unwrap();
        v.commit("x");
        let cell_line = v
            .lines()
            .iter()
            .find(|l| matches!(&l.text, TextId::Cell { cell, .. } if cell == "B2"))
            .cloned()
            .unwrap();
        let r = v.line_rect(&cell_line);
        v.click(r.x + 1.0, r.y + r.height / 2.0, 1, false);
        assert_eq!(v.session().table_cell().as_deref(), Some("Table1:B2"));
    }

    #[test]
    fn input_methods_see_the_paragraph_and_can_delete_from_it() {
        let mut v = typed("née");
        v.set_preedit("x", 1);
        assert_eq!(v.preedit(), Some(("x", 1)));
        let s = v.surrounding().unwrap();
        assert_eq!(s.text, "née");
        assert_eq!(s.cursor, 4);
        assert_eq!(v.delete_surrounding(-2, 2), Outcome::Done);
        assert_eq!(v.session().text().get_string(&TextId::Body), "n");
        v.commit("ew");
        assert_eq!(v.preedit(), None);
        assert_eq!(v.session().text().get_string(&TextId::Body), "new");
    }

    #[test]
    fn zoom_scales_the_pages() {
        let mut v = DocumentView::new(Session::new_text_document());
        let w = v.page_rects()[0].width;
        v.set_zoom(2.0);
        assert!((v.page_rects()[0].width - 2.0 * w).abs() < 1.0);
        let img = v.render_page(0, 1.0).unwrap();
        assert_eq!(img.data.len(), (img.width * img.height * 4) as usize);
        assert!((f64::from(img.width) - 2.0 * w).abs() < 2.0);
        v.set_zoom(100.0);
        assert_eq!(v.zoom(), MAX_ZOOM);
    }
}
