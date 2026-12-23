//! The GTK 4 front end for Writer: the native shell around the engine and its view model.
//!
//! Everything here is Linux-only for now; on other systems the crate is empty and the
//! binary says so.

#[cfg(target_os = "linux")]
pub mod app;
#[cfg(target_os = "linux")]
pub mod canvas;
#[cfg(target_os = "linux")]
pub mod dialogs;
#[cfg(target_os = "linux")]
pub mod keys;
#[cfg(target_os = "linux")]
pub mod window;
