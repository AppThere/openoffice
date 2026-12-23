//! Menus, toolbars and dialogs as data, command state and the document view model.
//!
//! Everything a native shell needs that isn't a native control lives here, so the GTK, WinUI,
//! SwiftUI and Compose shells draw the same menus, run the same commands and edit the document the
//! same way. A shell maps this crate's types onto its own widgets and its own input events.

pub mod forms;
pub mod menus;
pub mod state;
pub mod view;
