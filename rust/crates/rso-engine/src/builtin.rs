//! Commands that act on files rather than an open window: the version, and inspecting and
//! converting documents.

use std::path::Path;

use serde_json::{Value, json};

use crate::document::{self, Format};
use crate::sheet;
use crate::{CommandError, CommandSpec, ParamSpec, Registry};

/// State for commands that run without a document open.
#[derive(Debug, Default)]
pub struct AppContext;

/// The application-level commands every front end has.
pub fn app_registry() -> Registry<AppContext> {
    let mut registry = Registry::new();
    for spec in [
        version_spec(),
        inspect_spec(),
        convert_spec(),
        render_spec(),
        formats_spec(),
    ] {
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
    if sheet::input_format(Path::new(path), p["format"].as_str()).is_some() {
        let doc = sheet::open(Path::new(path)).map_err(|e| failed(ID, e))?;
        return Ok(sheet::inspect(&doc, p["text"].as_bool().unwrap_or(false)));
    }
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
                help: "Read it as this format (odt, ott, txt, html, md, ods, ots, sxc) whatever its extension.",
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
    if let Some(fmt) = sheet::input_format(Path::new(input), p["from"].as_str()) {
        let (from, to) = sheet::convert(Path::new(input), Path::new(output), fmt, p["to"].as_str())
            .map_err(|e| failed(ID, e))?;
        return Ok(json!({ "input": input, "from": from.name(), "output": output, "to": to.name() }));
    }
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

fn render(_: &mut AppContext, p: &Value) -> Result<Value, CommandError> {
    const ID: &str = "document.render";
    let input = Path::new(p["input"].as_str().unwrap_or_default());
    let doc = document::open(input, p["format"].as_str()).map_err(|e| failed(ID, e))?;
    let outdir = Path::new(p["outdir"].as_str().unwrap_or("."));
    std::fs::create_dir_all(outdir).map_err(|e| failed(ID, format!("{}: {e}", outdir.display())))?;
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "page".into());
    let dpi = p["dpi"].as_f64().unwrap_or(96.0);
    if !(1.0..=2400.0).contains(&dpi) {
        return Err(failed(ID, "dpi must be between 1 and 2400"));
    }
    let pages: Vec<usize> = p["pages"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_u64()).map(|n| n as usize).collect())
        .unwrap_or_default();
    let written = document::render(&doc, outdir, &stem, dpi, &pages).map_err(|e| failed(ID, e))?;
    Ok(json!({
        "input": input.to_string_lossy(),
        "files": written.iter().map(|w| w.to_string_lossy()).collect::<Vec<_>>(),
    }))
}

fn render_spec() -> CommandSpec<AppContext> {
    CommandSpec {
        id: "document.render",
        label: "Export as Images",
        uno: None,
        location: "File",
        shortcut: None,
        params: vec![
            ParamSpec {
                name: "input",
                kind: "string",
                required: true,
                help: "The document to lay out.",
            },
            ParamSpec {
                name: "outdir",
                kind: "string",
                required: false,
                help: "The folder for the PNG files, `<name>-<page>.png`; the current folder by default.",
            },
            ParamSpec {
                name: "dpi",
                kind: "number",
                required: false,
                help: "Resolution in dots per inch; 96 by default.",
            },
            ParamSpec {
                name: "pages",
                kind: "array",
                required: false,
                help: "Page numbers to draw, from 1; all pages by default.",
            },
            ParamSpec {
                name: "format",
                kind: "string",
                required: false,
                help: "Read the input as this format whatever its extension.",
            },
        ],
        mutates: true,
        enabled: None,
        run: render,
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
