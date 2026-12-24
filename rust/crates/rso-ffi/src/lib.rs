//! The one interface the WinUI, SwiftUI and Compose apps call.
//!
//! The surface is deliberately narrow (plan section 4.5): open and save documents, run a command,
//! hear about state changes, fetch the menus, toolbars and dialogs as data, draw pages, and send
//! keys, clicks and input-method text. uniffi generates the Swift and Kotlin bindings from this
//! crate, and `uniffi-bindgen-cs` the C# ones.
//!
//! The model is the GTK app's: [`Document`] wraps `rso-ui-model`'s `DocumentView` and
//! `StateTracker`, and does the window logic of `rso-gtk`'s `WriterWindow` that isn't about
//! widgets (which commands need a form, a file name or the shell), so each shell only maps data
//! onto its own controls.
//!
//! Text offsets that cross this interface (input methods, accessibility) count UTF-16 code units,
//! the unit of Windows, Java and `NSString`.

uniffi::setup_scaffolding!();

mod document;
mod text;
mod types;
mod ui;

pub use document::{Document, DocumentListener};
pub use types::*;
pub use ui::{menubar, mobile_toolbar, toolbars, version};
