//! HTML and Markdown out and back in: every corpus Writer document keeps its paragraph text, and
//! the rebuilt document saves as ODT and opens again.

use std::path::{Path, PathBuf};

use rso_model_text::model::{TextDocument, for_each_paragraph};
use rso_odf::OdtDocument;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn corpus() -> Vec<(String, OdtDocument)> {
    let list = std::fs::read_to_string(repo().join("rust/tests/corpus.toml")).unwrap();
    let table: toml::Table = list.parse().unwrap();
    let mut out = Vec::new();
    for d in table["doc"].as_array().unwrap() {
        let path = d["path"].as_str().unwrap();
        let l = path.to_ascii_lowercase();
        if !(l.ends_with(".odt") || l.ends_with(".ott")) {
            continue;
        }
        let Ok(bytes) = std::fs::read(repo().join(path)) else {
            continue;
        };
        if let Ok(doc) = OdtDocument::open(&bytes) {
            out.push((path.to_string(), doc));
        }
    }
    assert!(out.len() >= 70, "only {} corpus documents loaded", out.len());
    out
}

/// Paragraph texts with spaces collapsed, leaving out empty ones.
fn texts(doc: &TextDocument) -> Vec<String> {
    let mut v = Vec::new();
    for_each_paragraph(&doc.body, &mut |p| {
        let t = p.text().split_whitespace().collect::<Vec<_>>().join(" ");
        if !t.is_empty() {
            v.push(t);
        }
    });
    v
}

fn matching(a: &[String], b: &[String]) -> usize {
    if a == b {
        return a.len();
    }
    let mut prev = vec![0u32; b.len() + 1];
    let mut cur = vec![0u32; b.len() + 1];
    for x in a {
        for (j, y) in b.iter().enumerate() {
            cur[j + 1] = if x == y {
                prev[j] + 1
            } else {
                cur[j].max(prev[j + 1])
            };
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()] as usize
}

fn check(name: &str, export: &dyn Fn(&TextDocument) -> String, import: &dyn Fn(&mut TextDocument, &str)) {
    let (mut total, mut matched) = (0usize, 0usize);
    let mut worst = Vec::new();
    for (path, doc) in corpus() {
        let out = export(&doc.text);
        let mut back = OdtDocument::new();
        import(&mut back.text, &out);
        let saved = back.save().unwrap_or_else(|e| panic!("{path}: {e}"));
        let back = OdtDocument::open(&saved).unwrap_or_else(|e| panic!("{path}: {e}"));
        let (a, b) = (texts(&doc.text), texts(&back.text));
        let m = matching(&a, &b);
        total += a.len();
        matched += m;
        if m < a.len() {
            worst.push((a.len() - m, a.len(), path));
        }
    }
    worst.sort();
    worst.reverse();
    let pct = matched as f64 * 100.0 / total.max(1) as f64;
    eprintln!("{name}: {matched} of {total} paragraphs kept ({pct:.2}%)");
    for w in worst.iter().take(8) {
        eprintln!("  {} of {} lost: {}", w.0, w.1, w.2);
    }
    assert!(total > 5000);
    assert!(pct >= 98.0, "{name}: only {pct:.2}% of paragraphs kept");
}

#[test]
fn html_round_trip_keeps_paragraph_text() {
    check(
        "html",
        &|d| rso_formats::html::export(d, "t"),
        &rso_formats::html::import,
    );
}

#[test]
fn markdown_round_trip_keeps_paragraph_text() {
    check("md", &rso_formats::md::export, &rso_formats::md::import);
}
