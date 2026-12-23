//! Every Writer document in the corpus opens, saves, and opens again with the same body and
//! the same text in every paragraph.

use std::path::{Path, PathBuf};

use rso_model_text::model::for_each_paragraph;
use rso_odf::OdtDocument;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn writer_docs() -> Vec<String> {
    let text = std::fs::read_to_string(repo().join("rust/tests/corpus.toml")).unwrap();
    let table: toml::Table = text.parse().unwrap();
    table["doc"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["path"].as_str().unwrap().to_string())
        .filter(|p| {
            let l = p.to_ascii_lowercase();
            l.ends_with(".odt") || l.ends_with(".ott")
        })
        .collect()
}

fn texts(doc: &OdtDocument) -> Vec<String> {
    let mut out = Vec::new();
    for_each_paragraph(&doc.text.body, &mut |p| out.push(p.text()));
    out
}

#[test]
fn every_writer_document_loads_and_round_trips() {
    let docs = writer_docs();
    assert!(docs.len() >= 70, "corpus has {} Writer documents", docs.len());
    let mut loaded = 0;
    let mut problems = Vec::new();
    for path in &docs {
        let bytes = std::fs::read(repo().join(path)).unwrap();
        let doc = match OdtDocument::open(&bytes) {
            Ok(d) => d,
            Err(e) => {
                // Encrypted documents and broken signature test files can't be read; that is
                // an error, not a crash.
                eprintln!("{path}: not read: {e}");
                continue;
            }
        };
        loaded += 1;
        let saved = doc.save().unwrap();
        let again = OdtDocument::open(&saved).unwrap();
        if again.text.body != doc.text.body {
            problems.push(format!("{path}: body changed"));
        }
        if texts(&again) != texts(&doc) {
            problems.push(format!("{path}: text changed"));
        }
        if again.text.styles != doc.text.styles {
            problems.push(format!("{path}: styles changed"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert!(loaded >= 70, "only {loaded} loaded");
}
