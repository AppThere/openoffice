//! Commands that act on files rather than an open window: the version, and inspecting and
//! converting Writer documents.

use std::path::Path;

use serde_json::{Value, json};

use crate::document::{self, Format};
use crate::{CommandError, CommandSpec, ParamSpec, Registry};

/// State for commands that run without a document open.
#[derive(Debug, Default)]
pub struct AppContext;

/// The application-level commands every front end has.
pub fn app_registry() -> Registry<AppContext> {
    let mut registry = Registry::new();
    for spec in [version_spec(), inspect_spec(), convert_spec(), formats_spec()] {
        registry.register(spec).expect("built-in command ids are unique");
    }
    registry
}

fn failed(id: &str, message: impl ToString) -> CommandError {
    CommandError::Failed {
        id: id.to_string(),
        message: message.to_string(),
    }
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

fn inspect(_: &mut AppContext, p: &Value) -> Result<Value, CommandError> {
    const ID: &str = "document.inspect";
    let path = p["path"].as_str().unwrap_or_default();
    let doc = document::open(Path::new(path), p["format"].as_str()).map_err(|e| failed(ID, e))?;
    Ok(document::inspect(&doc, p["text"].as_bool().unwrap_or(false)))
}

fn inspect_spec() -> CommandSpec<AppContext> {
    CommandSpec {
        id: "document.inspect",
        label: "Properties",
        uno: Some(".uno:SetDocumentProperties"),
        location: "File",
        shortcut: None,
        params: vec![
            ParamSpec {
                name: "path",
                kind: "string",
                required: true,
                help: "The document to read.",
            },
            ParamSpec {
                name: "format",
                kind: "string",
                required: false,
                help: "Read it as this format (odt, ott, txt, html, md) whatever its extension.",
            },
            ParamSpec {
                name: "text",
                kind: "boolean",
                required: false,
                help: "Also return the plain text.",
            },
        ],
        mutates: false,
        enabled: None,
        run: inspect,
    }
}

fn convert(_: &mut AppContext, p: &Value) -> Result<Value, CommandError> {
    const ID: &str = "document.convert";
    let input = p["input"].as_str().unwrap_or_default();
    let output = p["output"].as_str().unwrap_or_default();
    let (from, to) = document::convert(
        Path::new(input),
        Path::new(output),
        p["from"].as_str(),
        p["to"].as_str(),
    )
    .map_err(|e| failed(ID, e))?;
    Ok(json!({ "input": input, "from": from.name(), "output": output, "to": to.name() }))
}

fn convert_spec() -> CommandSpec<AppContext> {
    CommandSpec {
        id: "document.convert",
        label: "Export",
        uno: Some(".uno:ExportTo"),
        location: "File",
        shortcut: None,
        params: vec![
            ParamSpec {
                name: "input",
                kind: "string",
                required: true,
                help: "The document to read.",
            },
            ParamSpec {
                name: "output",
                kind: "string",
                required: true,
                help: "Where to write the result; an existing file is replaced.",
            },
            ParamSpec {
                name: "from",
                kind: "string",
                required: false,
                help: "The input's format, if its extension doesn't say.",
            },
            ParamSpec {
                name: "to",
                kind: "string",
                required: false,
                help: "The output's format, if its extension doesn't say.",
            },
        ],
        mutates: true,
        enabled: None,
        run: convert,
    }
}

fn formats(_: &mut AppContext, _: &Value) -> Result<Value, CommandError> {
    Ok(json!(Format::ALL.iter().map(|f| f.name()).collect::<Vec<_>>()))
}

fn formats_spec() -> CommandSpec<AppContext> {
    CommandSpec {
        id: "document.formats",
        label: "File Formats",
        uno: None,
        location: "File",
        shortcut: None,
        params: vec![],
        mutates: false,
        enabled: None,
        run: formats,
    }
}
