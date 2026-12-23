//! Edit > Track Changes, the File commands that write the document, Tools > Macros > Record
//! Macro, Tools > Word Count and File > Properties.

use std::path::PathBuf;

use rso_model_core::{Element, Node, XmlDocument};
use serde_json::{Value, json};

use super::{def, failed, invalid, ok};
use crate::recorder::Recorder;
use crate::session::{Session, is_word_char};
use crate::{CommandError, CommandSpec};

pub(crate) fn commands() -> Vec<CommandSpec<Session>> {
    const CH: &str = "Edit/Track Changes";
    const FI: &str = "File";
    vec![
        def(
            "writer.changes.record",
            "Record Changes",
            ".uno:TrackChanges",
            CH,
            |s, p| {
                let on = p["TrackChanges"].as_bool().unwrap_or(!s.doc.text.track_changes());
                s.doc.text.set_track_changes(on);
                Ok(json!({ "on": on }))
            },
        )
        .key("Ctrl+Shift+C")
        .param("TrackChanges", "boolean", "On or off; leave out to switch.")
        .done(),
        def(
            "writer.changes.show",
            "Show Changes",
            ".uno:ShowTrackedChanges",
            CH,
            |s, p| {
                s.show_changes = p["ShowTrackedChanges"].as_bool().unwrap_or(!s.show_changes);
                Ok(json!({ "on": s.show_changes }))
            },
        )
        .reads()
        .param("ShowTrackedChanges", "boolean", "On or off; leave out to switch.")
        .done(),
        def(
            "writer.changes.accept",
            "Accept Change",
            ".uno:AcceptTracedChange",
            CH,
            |s, p| s.decide(p, true),
        )
        .param(
            "Id",
            "string",
            "The change to accept; leave out for the one at the cursor.",
        )
        .done(),
        def(
            "writer.changes.reject",
            "Reject Change",
            ".uno:RejectTracedChange",
            CH,
            |s, p| s.decide(p, false),
        )
        .param(
            "Id",
            "string",
            "The change to reject; leave out for the one at the cursor.",
        )
        .done(),
        def(
            "writer.changes.accept_all",
            "Accept All Changes",
            "",
            CH,
            |s, _| {
                s.doc.text.accept_all_changes();
                ok()
            },
        )
        .done(),
        def(
            "writer.changes.reject_all",
            "Reject All Changes",
            "",
            CH,
            |s, _| {
                s.doc.text.reject_all_changes();
                ok()
            },
        )
        .done(),
        def("writer.changes.list", "List Changes", "", CH, |s, _| {
            let list: Vec<Value> = s
                .doc
                .text
                .changes()
                .into_iter()
                .map(|c| {
                    json!({
                        "id": c.id,
                        "kind": format!("{:?}", c.kind).to_lowercase(),
                        "author": c.author,
                        "date": c.date,
                        "text": c.text,
                    })
                })
                .collect();
            Ok(json!({ "recording": s.doc.text.track_changes(), "changes": list }))
        })
        .reads()
        .done(),
        def("writer.file.save", "Save", ".uno:Save", FI, |s, _| {
            let path = s.save().map_err(|e| failed("writer.file.save", e))?;
            Ok(json!({ "path": path.display().to_string() }))
        })
        .key("Ctrl+S")
        .done(),
        def("writer.file.save_as", "Save As", ".uno:SaveAs", FI, |s, p| {
            const ID: &str = "writer.file.save_as";
            let path = url_path(ID, p)?;
            let fmt = s
                .save_as(&path, p["FilterName"].as_str())
                .map_err(|e| failed(ID, e))?;
            Ok(json!({ "path": path.display().to_string(), "format": fmt.name() }))
        })
        .key("Ctrl+Shift+S")
        .required("URL", "string", "Where to save, as a path or file URL.")
        .param(
            "FilterName",
            "string",
            "The format: odt, ott, txt, html or md (default from the name).",
        )
        .done(),
        def(
            "writer.file.export_pdf",
            "Export as PDF",
            ".uno:ExportToPDF",
            FI,
            |s, p| s.pdf(p),
        )
        .required("URL", "string", "Where to write the PDF, as a path or file URL.")
        .done(),
        def(
            "writer.file.export_pdf_direct",
            "Export Directly as PDF",
            ".uno:ExportDirectToPDF",
            FI,
            |s, p| s.pdf(p),
        )
        .required("URL", "string", "Where to write the PDF, as a path or file URL.")
        .done(),
        def(
            "writer.file.properties",
            "Properties",
            ".uno:SetDocumentProperties",
            FI,
            properties,
        )
        .param("Title", "string", "The document's title.")
        .param("Subject", "string", "Its subject.")
        .param("Keywords", "string", "Keywords, separated by commas.")
        .param("Description", "string", "Comments.")
        .done(),
        def(
            "writer.tools.record_macro",
            "Record Macro",
            ".uno:MacroRecorder",
            "Tools/Macros",
            |s, _| {
                s.recorder = Some(Recorder::new());
                ok()
            },
        )
        .reads()
        .done(),
        def(
            "writer.tools.stop_recording",
            "Stop Recording",
            ".uno:StopRecording",
            "Tools/Macros",
            |s, p| {
                const ID: &str = "writer.tools.stop_recording";
                let Some(r) = s.recorder.take() else {
                    return Err(failed(ID, "no macro is being recorded"));
                };
                let name = p["Name"].as_str().unwrap_or("Main");
                if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || name.is_empty() {
                    return Err(invalid(ID, "a macro's name is letters, digits and _"));
                }
                Ok(json!({ "steps": r.len(), "basic": r.to_basic(name), "json": r.to_json() }))
            },
        )
        .reads()
        .param("Name", "string", "The Basic macro's name (default Main).")
        .when(|s| s.recorder.is_some())
        .done(),
        def(
            "writer.tools.word_count",
            "Word Count",
            ".uno:WordCountDialog",
            "Tools",
            |s, _| {
                let doc = count(&s.all_text());
                let sel = count(&s.selected_text());
                Ok(json!({ "document": doc, "selection": sel }))
            },
        )
        .reads()
        .done(),
    ]
}

/// A path from a `URL` argument: a plain path or a `file:` URL.
fn url_path(id: &str, p: &Value) -> Result<PathBuf, CommandError> {
    let url = p["URL"].as_str().unwrap_or_default();
    if url.is_empty() {
        return Err(invalid(id, "URL names the file"));
    }
    if let Some(rest) = url.strip_prefix("file://") {
        let decoded = percent_decode(rest);
        return Ok(PathBuf::from(decoded));
    }
    if url.contains("://") {
        return Err(invalid(id, "only files can be written, not other URLs"));
    }
    Ok(PathBuf::from(url))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Words, characters and characters without spaces, as the Word Count dialog counts them.
fn count(text: &str) -> Value {
    let words = text
        .split(|c: char| c.is_whitespace())
        .filter(|w| w.chars().any(|c| is_word_char(c) || !c.is_ascii_punctuation()))
        .count();
    let chars = text.chars().filter(|&c| c != '\n').count();
    let no_spaces = text.chars().filter(|c| !c.is_whitespace()).count();
    json!({ "words": words, "characters": chars, "charactersWithoutSpaces": no_spaces })
}

fn properties(s: &mut Session, p: &Value) -> Result<Value, CommandError> {
    const FIELDS: &[(&str, &str)] = &[
        ("Title", "dc:title"),
        ("Subject", "dc:subject"),
        ("Description", "dc:description"),
        ("Keywords", "meta:keyword"),
    ];
    let meta_doc = s.doc.text.meta.get_or_insert_with(|| XmlDocument {
        namespaces: vec![],
        root: Element::new("office:document-meta").with_attr("office:version", "1.2"),
    });
    let meta = meta_doc.root.child_or_insert("office:meta");
    for (arg, tag) in FIELDS {
        let Some(v) = p[*arg].as_str() else { continue };
        meta.children
            .retain(|n| !matches!(n, Node::Element(e) if e.is(tag)));
        if *tag == "meta:keyword" {
            for k in v.split(',').map(str::trim).filter(|k| !k.is_empty()) {
                meta.children.push(Element::new(*tag).with_text(k).into());
            }
        } else if !v.is_empty() {
            meta.children.push(Element::new(*tag).with_text(v).into());
        }
    }
    let mut out = serde_json::Map::new();
    for (arg, tag) in FIELDS {
        let vals: Vec<String> = meta
            .children
            .iter()
            .filter_map(|n| match n {
                Node::Element(e) if e.is(tag) => Some(e.text()),
                _ => None,
            })
            .collect();
        out.insert((*arg).into(), json!(vals.join(", ")));
    }
    Ok(Value::Object(out))
}

impl Session {
    fn decide(&mut self, p: &Value, accept: bool) -> Result<Value, CommandError> {
        let id = if accept {
            "writer.changes.accept"
        } else {
            "writer.changes.reject"
        };
        let change = match p["Id"].as_str() {
            Some(c) => c.to_string(),
            None => {
                let c = &self.sel.cursor;
                let at = c.range().0;
                self.doc
                    .text
                    .change_at(&c.text, at)
                    .or_else(|| self.doc.text.change_at(&c.text, c.range().1))
                    .ok_or_else(|| failed(id, "there is no tracked change at the cursor"))?
            }
        };
        let r = if accept {
            self.doc.text.accept_change(&change)
        } else {
            self.doc.text.reject_change(&change)
        };
        r.map_err(|e| failed(id, e))?;
        ok()
    }

    fn pdf(&mut self, p: &Value) -> Result<Value, CommandError> {
        const ID: &str = "writer.file.export_pdf";
        let path = url_path(ID, p)?;
        self.save_copy(&path, Some("pdf")).map_err(|e| failed(ID, e))?;
        Ok(json!({ "path": path.display().to_string() }))
    }

    /// The whole document's text, a line a paragraph.
    pub(crate) fn all_text(&self) -> String {
        let mut out = String::new();
        for l in rso_model_text::flow::lines(&self.doc.text) {
            if let Some(p) = self.paragraph(&l.text, l.para) {
                out.push_str(&p.text());
            }
            out.push('\n');
        }
        out
    }
}
