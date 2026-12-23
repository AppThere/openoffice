//! The records, enums and errors that cross to Swift, Kotlin and C#.

#![forbid(unsafe_code)]

/// Why a call failed.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum RsoError {
    /// A document couldn't be opened or saved.
    #[error("{message}")]
    File { message: String },
    /// A command refused or failed.
    #[error("{message}")]
    Command { message: String },
    /// The call itself was wrong: bad JSON, an unknown form.
    #[error("{message}")]
    Invalid { message: String },
}

/// A key as the shell names it: one character (`a`, `]`) or a key name (`Left`, `Enter`,
/// `Backspace`, `Tab`, `Home`, `PageDown`, `F12`...), with its modifiers. On macOS, Command maps
/// to `ctrl`.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct KeyEvent {
    pub name: String,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// What a key, click or text input came to.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Outcome {
    /// Not for the document: the shell can pass it on.
    Ignored,
    /// Done; the caret, selection or pages may have changed.
    Done,
    /// The shell should call [`crate::Document::invoke`] with this command (a shortcut for
    /// something that asks first or acts on the window).
    Invoke { command: String },
}

/// A rectangle in canvas pixels, before the shell's device scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, uniffi::Record)]
pub struct CanvasRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, uniffi::Record)]
pub struct CanvasSize {
    pub width: f64,
    pub height: f64,
}

/// Byte order of page images. Both are premultiplied alpha: Bgra is what WinUI's
/// `WriteableBitmap` and Android's `ARGB_8888` on little-endian take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PixelFormat {
    Rgba,
    Bgra,
}

/// One page drawn: premultiplied, `stride` bytes per row.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PageImage {
    pub page: u32,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub data: Vec<u8>,
}

/// Text an input method is composing, with its caret in UTF-16 units.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct Preedit {
    pub text: String,
    pub cursor: u32,
}

/// The caret's paragraph for an input method, objects as U+FFFC; offsets in UTF-16 units.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct Surrounding {
    pub text: String,
    pub cursor: u32,
    pub anchor: u32,
}

/// A range of the accessible text, UTF-16 units, end exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct TextRange {
    pub start: u32,
    pub end: u32,
}

/// The document as one text for a platform's text accessibility interface (UI Automation's
/// TextPattern, `NSAccessibility`, Android's `AccessibilityNodeInfo`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct AccessibleText {
    pub text: String,
    pub caret: u32,
    pub anchor: u32,
    pub lines: Vec<TextRange>,
    pub paragraphs: Vec<TextRange>,
}

/// The status bar and title.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Status {
    /// The document's file name, or its title when it has none.
    pub title: String,
    /// The folder it was opened from, or empty.
    pub folder: String,
    pub modified: bool,
    /// The caret's page, from 1.
    pub page: u32,
    pub pages: u32,
    pub words: u64,
    pub characters: u64,
    pub zoom_percent: u32,
}

/// Whether a command can be used and, for toggles, shows on.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CommandState {
    pub command: String,
    pub enabled: bool,
    pub checked: Option<bool>,
}

/// One of the toolbar's entry boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BoxKind {
    Style,
    FontName,
    /// Points, as typed: `12` or `10.5`.
    FontSize,
}

/// What the formatting toolbar's boxes show.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BoxValues {
    pub style: String,
    pub font: String,
    /// Points.
    pub size: f64,
}

/// What changed since the shell last asked: the commands whose state changed, the boxes if they
/// changed, and the status as it is now. `generation` grows with every new layout, so the shell
/// knows to drop its page images.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct StateUpdate {
    pub commands: Vec<CommandState>,
    pub boxes: Option<BoxValues>,
    pub status: Status,
    pub generation: u64,
}

/// How a menu item or button gets what it needs.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum InvokeKind {
    Run,
    Form {
        form: String,
    },
    SaveFile {
        param: String,
        pdf: bool,
    },
    Save,
    Report,
    /// The shell does it: new, open, close, quit, about, full screen, status bar.
    Window,
}

/// A menu item or toolbar button.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct UiItem {
    pub command: String,
    pub uno: String,
    /// The label with its mnemonic marked by `~`, as AOO writes it.
    pub label: String,
    pub plain_label: String,
    /// The label with the mnemonic marked by `_` (GTK, Android).
    pub underscore_label: String,
    /// The mnemonic letter, for WinUI's `AccessKey`.
    pub access_key: Option<String>,
    /// As the command registry writes it: `Ctrl+Shift+Left`.
    pub shortcut: Option<String>,
    pub invoke: InvokeKind,
    pub toggle: bool,
    /// A freedesktop icon name (`format-text-bold`); each shell maps it to its own symbol.
    pub icon: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum UiMenuEntryKind {
    Item,
    Separator,
    /// The entries that follow with a greater depth belong to it.
    Submenu,
}

/// An entry of a menu, flattened: a submenu's entries follow it one level deeper.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct UiMenuEntry {
    pub depth: u32,
    pub kind: UiMenuEntryKind,
    /// The submenu's or item's plain label; empty for separators.
    pub plain_label: String,
    pub access_key: Option<String>,
    pub item: Option<UiItem>,
}

/// A menu of the menu bar.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct UiMenu {
    pub uno: String,
    pub label: String,
    pub plain_label: String,
    pub underscore_label: String,
    pub access_key: Option<String>,
    pub entries: Vec<UiMenuEntry>,
}

// Fetched once per window, and UniFFI has no boxed record fields to shrink it with.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum UiTool {
    Button { item: UiItem },
    StyleBox,
    FontName,
    FontSize,
    Separator,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct UiToolbar {
    pub name: String,
    pub tools: Vec<UiTool>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ChoiceOption {
    pub value: i64,
    pub label: String,
}

/// What a dialog field holds. Numbers are shown as given here: lengths in centimetres.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum FieldKind {
    Text,
    Integer {
        min: i64,
        max: i64,
    },
    Length {
        min_cm: f64,
        max_cm: f64,
    },
    Points {
        min: f64,
        max: f64,
    },
    Bool,
    Choice {
        options: Vec<ChoiceOption>,
    },
    /// `0xRRGGBB`, as a number.
    Color,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormField {
    pub name: String,
    pub label: String,
    pub kind: FieldKind,
    pub required: bool,
}

/// A dialog, described once and drawn by each shell.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormSpec {
    pub id: String,
    pub title: String,
    pub plain_title: String,
    pub command: String,
    pub fields: Vec<FormField>,
}

/// A field's value as shown: numbers in display units (centimetres for lengths).
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum FieldValue {
    Empty,
    Text { value: String },
    Number { value: f64 },
    Bool { value: bool },
}

/// What the shell does next for a menu item, button or shortcut.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum ShellAction {
    /// Done; refresh.
    Done,
    /// Show this dialog with these values, then call `submit_form`.
    ShowForm { form: FormSpec, values: Vec<FieldValue> },
    /// Ask for a file with the platform's save dialog, then call `save_to`.
    AskSavePath {
        command: String,
        param: String,
        pdf: bool,
        suggested_name: String,
    },
    /// Show a message (Word Count).
    Report { title: String, text: String },
    /// The shell does it itself.
    Window { command: String },
    /// It failed; show the message.
    Failed { message: String },
}
