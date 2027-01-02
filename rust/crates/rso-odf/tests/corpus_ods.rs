//! Every ODS and SXC spreadsheet in the corpus opens, saves and opens again unchanged, and
//! holds the cells AOO reads from it (`rust/tests/golden/<path>/cells.json`, written by
//! `oracle/aoo_export.py`): the same sheets, the same text in every text cell, the same number
//! in every value cell, and the same formula text in every formula cell.

use std::io::Read;
use std::path::{Path, PathBuf};

use rso_model_sheet::{CellAddr, CellValue, column_name};
use rso_odf::OdsDocument;
use serde_json::Value as Json;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn sheet_docs() -> Vec<String> {
    let text = std::fs::read_to_string(repo().join("rust/tests/corpus.toml")).unwrap();
    let table: toml::Table = text.parse().unwrap();
    table["doc"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["path"].as_str().unwrap().to_string())
        .filter(|p| {
            let l = p.to_ascii_lowercase();
            l.ends_with(".ods") || l.ends_with(".ots") || l.ends_with(".sxc")
        })
        .collect()
}

fn golden(path: &str) -> Option<Json> {
    let dir = repo().join("rust/tests/golden").join(path);
    let plain = dir.join("cells.json");
    let text = if plain.exists() {
        std::fs::read_to_string(plain).ok()?
    } else {
        let gz = std::fs::read(dir.join("cells.json.gz")).ok()?;
        let mut s = String::new();
        flate2::read::GzDecoder::new(&gz[..])
            .read_to_string(&mut s)
            .ok()?;
        s
    };
    serde_json::from_str(&text).ok()
}

#[test]
fn every_spreadsheet_loads_and_round_trips() {
    let docs = sheet_docs();
    assert!(docs.len() >= 38, "corpus has {} ODS and SXC sheets", docs.len());
    let mut problems = Vec::new();
    for path in &docs {
        let bytes = std::fs::read(repo().join(path)).unwrap();
        let doc = match OdsDocument::open(&bytes) {
            Ok(d) => d,
            Err(e) => {
                problems.push(format!("{path}: not read: {e}"));
                continue;
            }
        };
        let again = OdsDocument::open(&doc.save().unwrap()).unwrap();
        if again.sheet != doc.sheet {
            problems.push(format!("{path}: changed on a round trip"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

fn close(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

/// Compares one document's cells with AOO's. Returns the problems found.
fn compare(path: &str, doc: &OdsDocument, gold: &Json) -> (Vec<String>, usize) {
    let mut problems = Vec::new();
    let mut checked = 0;
    let sheets = gold["sheets"].as_array().unwrap();
    let names: Vec<&str> = sheets.iter().map(|s| s["name"].as_str().unwrap()).collect();
    let ours: Vec<&str> = doc.sheet.sheets.iter().map(|s| s.name.as_str()).collect();
    if names != ours {
        problems.push(format!("{path}: sheets {ours:?}, AOO has {names:?}"));
        return (problems, 0);
    }
    let mut formats = rso_odf::numfmt::CellFormats::new(&doc.sheet);
    for (gs, s) in sheets.iter().zip(&doc.sheet.sheets) {
        let mut expected = std::collections::BTreeSet::new();
        for c in gs["cells"].as_array().unwrap() {
            let addr = c["cell"].as_str().unwrap();
            expected.insert(addr.to_string());
            let a = CellAddr::parse(addr).unwrap();
            let cell = s.cell(a);
            let kind = c["type"].as_str().unwrap();
            let at = format!("{path}: {}.{addr}", s.name);
            checked += 1;
            let Some(cell) = cell else {
                problems.push(format!("{at}: missing"));
                continue;
            };
            match kind {
                "text" => {
                    let want = c["text"].as_str().unwrap();
                    if cell.text() != want {
                        problems.push(format!("{at}: text {:?}, AOO {want:?}", cell.text()));
                    }
                }
                "value" => {
                    let want: f64 = c["value"].as_str().unwrap().parse().unwrap();
                    match cell.value().number() {
                        Some(v) if close(v, want) => {}
                        other => problems.push(format!("{at}: value {other:?}, AOO {want}")),
                    }
                    // What the cell shows, through its number format.
                    let want = c["text"].as_str().unwrap();
                    let shown = formats.display_text(s, a, cell);
                    if shown != want {
                        problems.push(format!("{at}: shows {shown:?}, AOO {want:?}"));
                    }
                }
                _ => {
                    let want = c["formula"].as_str().unwrap();
                    match cell.formula() {
                        Some(f) if rso_formula::odf::from_odf(f) == want => {}
                        other => problems.push(format!(
                            "{at}: formula {:?}, AOO {want:?}",
                            other.map(rso_formula::odf::from_odf)
                        )),
                    }
                }
            }
        }
        // Nothing AOO reads as empty holds content here.
        for (a, cell) in s.cells() {
            let name = format!("{}{}", column_name(a.col), a.row + 1);
            let has = cell.formula().is_some() || cell.value() != CellValue::Empty || !cell.text().is_empty();
            if has && !cell.covered && !expected.contains(&name) {
                problems.push(format!("{path}: {}.{name}: content AOO doesn't see", s.name));
            }
        }
    }
    (problems, checked)
}

#[test]
fn spreadsheets_hold_the_cells_aoo_reads() {
    let mut problems = Vec::new();
    let mut compared = 0;
    let mut cells = 0;
    for path in sheet_docs() {
        let Some(gold) = golden(&path) else { continue };
        let bytes = std::fs::read(repo().join(&path)).unwrap();
        let doc = OdsDocument::open(&bytes).unwrap();
        let (p, n) = compare(&path, &doc, &gold);
        problems.extend(p);
        compared += 1;
        cells += n;
    }
    eprintln!("compared {cells} cells in {compared} documents");
    assert!(compared >= 25, "only {compared} goldens");
    let shown: Vec<_> = problems.iter().take(400).cloned().collect();
    assert!(
        problems.is_empty(),
        "{} problems:\n{}",
        problems.len(),
        shown.join("\n")
    );
}
