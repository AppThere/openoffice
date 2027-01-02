//! Every spreadsheet in the corpus saves as CSV the way AOO's Text CSV filter saves it
//! (the sheet a view shows first, in
//! `rust/tests/golden/<path>/sheet.csv`, written by `oracle/csv_oracle.py` with the options
//! comma, double quote, UTF-8 and contents as shown). Its first line names the sheet AOO saved.

use std::path::{Path, PathBuf};

use rso_model_sheet::{CellAddr, CellValue, Sheet};
use rso_odf::OdsDocument;

/// Splits CSV text into rows of fields, undoing AOO's quoting.
fn parse(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' => quoted = !quoted,
            ',' if !quoted => row.push(std::mem::take(&mut field)),
            '\n' if !quoted => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            c => field.push(c),
        }
    }
    rows
}

/// Formula cells AOO calculates again as it loads the file, so their results need the formula
/// interpreter: a cached result of 0, which `ScXMLTableRowCellContext` doesn't keep, volatile
/// functions, and Basic macro functions and links, which AOO recalculates to an error with
/// macros off (`ScFormulaCell::CalcAfterLoad`), along with the cells that use them.
fn recalculated(sheet: &Sheet, a: CellAddr, aoo: &str) -> bool {
    let Some(cell) = sheet.cell(a) else { return false };
    let Some(f) = cell.formula() else { return false };
    let volatile = ["NOW(", "TODAY(", "RAND(", "RANDBETWEEN(", "INFO(", "CELL("]
        .iter()
        .any(|v| f.to_ascii_uppercase().contains(v));
    let error = aoo.starts_with('#') || aoo.starts_with("Err:");
    volatile
        || error
        || !matches!(cell.value(), CellValue::Text(_) | CellValue::Empty)
            && cell.value().number() == Some(0.0)
}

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

#[test]
fn csv_matches_aoo() {
    let mut problems = Vec::new();
    let mut compared = 0;
    let mut skipped = 0;
    for path in sheet_docs() {
        let golden = repo().join("rust/tests/golden").join(&path).join("sheet.csv");
        let Ok(want) = std::fs::read_to_string(&golden) else {
            continue;
        };
        let (head, want) = want.split_once('\n').unwrap();
        let name = head.strip_prefix("# sheet: ").unwrap();
        let doc = OdsDocument::open(&std::fs::read(repo().join(&path)).unwrap()).unwrap();
        let sheet = &doc.sheet.sheets[doc.active_sheet()];
        if sheet.name != name {
            problems.push(format!("{path}: saves sheet {:?}, AOO {name:?}", sheet.name));
            continue;
        }
        compared += 1;
        let got = rso_formats::sheet::to_csv(&doc.sheet, sheet);
        let (g, w) = (parse(&got), parse(want));
        let skipped_before = skipped;
        if g.len() != w.len() || g.iter().zip(&w).any(|(a, b)| a.len() != b.len()) {
            problems.push(format!("{path}: {} rows, AOO {}", g.len(), w.len()));
            continue;
        }
        for (r, (gr, wr)) in g.iter().zip(&w).enumerate() {
            for (c, (gf, wf)) in gr.iter().zip(wr).enumerate() {
                if gf == wf {
                    continue;
                }
                let a = CellAddr::new(c as u32, r as u32);
                if recalculated(sheet, a, wf) {
                    skipped += 1;
                } else {
                    problems.push(format!(
                        "{path}: {}{}: {gf:?}, AOO {wf:?}",
                        rso_model_sheet::column_name(a.col),
                        r + 1
                    ));
                }
            }
        }
        // Quoting and line ends as AOO writes them, where the fields agree.
        if skipped == skipped_before && got != want {
            problems.push(format!("{path}: same fields, different quoting"));
        }
    }
    eprintln!("{compared} sheets compared; {skipped} formula results AOO recalculates on load left out");
    assert!(compared >= 25, "compared {compared} sheets");
    assert!(
        problems.is_empty(),
        "{} of {compared} differ:\n{}",
        problems.len(),
        problems.join("\n")
    );
}
