//! Commands that need no document. Phase 1 adds Writer's.

use serde_json::{Value, json};

use crate::{CommandError, CommandSpec, Registry};

/// State for commands that run without a document.
#[derive(Debug, Default)]
pub struct AppContext;

/// The application-level commands every front end has.
pub fn app_registry() -> Registry<AppContext> {
    let mut registry = Registry::new();
    registry
        .register(version_spec())
        .expect("built-in command ids are unique");
    registry
}

fn version(_: &mut AppContext, _: &Value) -> Result<Value, CommandError> {
    Ok(json!({ "name": "rso", "version": env!("CARGO_PKG_VERSION") }))
}

fn version_spec() -> CommandSpec<AppContext> {
    CommandSpec {
        id: "app.version",
        label: "Version",
        uno: None,
        location: "Help",
        shortcut: None,
        params: vec![],
        mutates: false,
        enabled: None,
        run: version,
    }
}
