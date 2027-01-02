//! Opening, converting and describing Calc documents for the file commands.

use std::collections::BTreeSet;
use std::path::Path;

use rso_odf::OdsDocument;
use rso_odf_package::media::{SPREADSHEET, SPREADSHEET_TEMPLATE};
use serde_json::{Value, json};

use crate::document::{DocError, meta_json};

/// The formats a spreadsheet can be read from or written to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetFormat {
    Ods,
    Ots,
    /// Read only: OpenOffice.org 1.x `.sxc` and `.stc`, which come up to ODF on opening.
    Sxc,
    /// Written only, from the first sheet.
    Csv,
    /// Written only.
    Html,
}

impl SheetFormat {
    pub fn name(self) -> &'static str {
        match self {
            SheetFormat::Ods => "ods",
            SheetFormat::Ots => "ots",
            SheetFormat::Sxc => "sxc",
            SheetFormat::Csv => "csv",
            SheetFormat::Html => "html",
        }
    }

    /// Looks a format up by name or extension, ignoring case. `html` is ambiguous with Writer's;
    /// the caller decides by the input.
    pub fn from_name(name: &str) -> Option<SheetFormat> {
        match name.to_ascii_lowercase().trim_start_matches('.') {
            "ods" => Some(SheetFormat::Ods),
            "ots" => Some(SheetFormat::Ots),
            "sxc" | "stc" => Some(SheetFormat::Sxc),
            "csv" => Some(SheetFormat::Csv),
            "html" | "htm" | "xhtml" => Some(SheetFormat::Html),
            _ => None,
        }
    }

    fn readable(self) -> bool {
        matches!(self, SheetFormat::Ods | SheetFormat::Ots | SheetFormat::Sxc)
    }
}

fn ext(path: &Path) -> Option<&str> {
    path.extension().and_then(|e| e.to_str())
}

/// The spreadsheet format to read `path` as, if it is one: `explicit` first, then the extension.
pub fn input_format(path: &Path, explicit: Option<&str>) -> Option<SheetFormat> {
    explicit
        .or_else(|| ext(path))
        .and_then(SheetFormat::from_name)
        .filter(|f| f.readable())
}

/// Opens a Calc file.
pub fn open(path: &Path) -> Result<OdsDocument, DocError> {
    let bytes = std::fs::read(path).map_err(|source| DocError::Io {
        path: path.display().to_string(),
        source,
    })?;
    OdsDocument::open(&bytes).map_err(|source| DocError::Ods {
        path: path.display().to_string(),
        source,
    })
}

fn title(doc: &OdsDocument, path: &Path) -> String {
    let t = doc
        .sheet
        .meta
        .as_ref()
        .and_then(|m| m.root.child("office:meta")?.child("dc:title").map(|e| e.text()))
        .filter(|t| !t.trim().is_empty());
    t.unwrap_or_else(|| {
        path.file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    })
}

/// The document in a format, as bytes.
pub fn write(doc: &OdsDocument, format: SheetFormat, title: &str) -> Result<Vec<u8>, String> {
    Ok(match format {
        SheetFormat::Ods | SheetFormat::Ots => {
            let media = if format == SheetFormat::Ots {
                SPREADSHEET_TEMPLATE
            } else {
                SPREADSHEET
            };
            if doc.package.media_type().as_deref() == Some(media) {
                doc.save().map_err(|e| e.to_string())?
            } else {
                let mut doc = doc.clone();
                doc.package.set_media_type(media);
                doc.save().map_err(|e| e.to_string())?
            }
        }
        SheetFormat::Sxc => return Err("rso reads SXC but writes ODS; save as .ods".into()),
        SheetFormat::Csv => match doc.sheet.sheets.get(doc.active_sheet()) {
            Some(s) => rso_formats::sheet::to_csv(&doc.sheet, s).into_bytes(),
            None => Vec::new(),
        },
        SheetFormat::Html => rso_formats::sheet::to_html(&doc.sheet, title).into_bytes(),
    })
}

/// Converts a spreadsheet file. Returns the input and output formats.
pub fn convert(
    input: &Path,
    output: &Path,
    from: SheetFormat,
    to: Option<&str>,
) -> Result<(SheetFormat, SheetFormat), DocError> {
    let out_fmt = match to {
        Some(name) => SheetFormat::from_name(name).ok_or_else(|| DocError::BadFormat(name.to_string()))?,
        None => ext(output)
            .and_then(SheetFormat::from_name)
            .ok_or_else(|| DocError::UnknownFormat(output.display().to_string()))?,
    };
    let doc = open(input)?;
    let bytes = write(&doc, out_fmt, &title(&doc, output)).map_err(|message| DocError::Save {
        path: output.display().to_string(),
        message,
    })?;
    std::fs::write(output, bytes).map_err(|source| DocError::Io {
        path: output.display().to_string(),
        source,
    })?;
    Ok((from, out_fmt))
}

/// What `rso info` reports for a spreadsheet: metadata, and per sheet its used area and counts.
pub fn inspect(doc: &OdsDocument, with_text: bool) -> Value {
    let book = &doc.sheet;
    let mut totals = [0usize; 4];
    let mut styles = BTreeSet::new();
    let sheets: Vec<Value> = book
        .sheets
        .iter()
        .map(|s| {
            let (mut cells, mut formulas, mut merges, mut comments) = (0, 0, 0, 0);
            for (_, c) in s.cells() {
                if c.covered {
                    continue;
                }
                cells += 1;
                formulas += usize::from(c.formula().is_some());
                merges += usize::from(c.spans() != (1, 1));
                comments += usize::from(c.annotation.is_some());
                if let Some(st) = c.style() {
                    let shown = book
                        .automatic_style("table-cell", st)
                        .and_then(|e| e.attr("style:parent-style-name"))
                        .unwrap_or(st);
                    styles.insert(shown.replace("_20_", " "));
                }
            }
            for (t, n) in totals.iter_mut().zip([cells, formulas, merges, comments]) {
                *t += n;
            }
            let mut v = json!({
                "name": s.name,
                "visible": book.sheet_visible(&s.name).unwrap_or(true),
                "used_range": s.used_range().map(|r| r.to_string()),
                "cells": cells,
                "formulas": formulas,
                "merges": merges,
                "comments": comments,
            });
            if with_text {
                v["csv"] = json!(rso_formats::sheet::to_csv(book, s));
            }
            v
        })
        .collect();
    let parts: Vec<Value> = doc
        .package
        .names()
        .map(|n| json!({ "name": n, "encrypted": doc.package.is_encrypted(n) }))
        .collect();
    json!({
        "media_type": doc.package.media_type(),
        "meta": meta_json(book.meta.as_ref()),
        "counts": {
            "sheets": book.sheets.len(),
            "cells": totals[0],
            "formulas": totals[1],
            "merges": totals[2],
            "comments": totals[3],
        },
        "sheets": sheets,
        "cell_styles": styles,
        "parts": parts,
    })
}
