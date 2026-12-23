//! Every XML part of every ODF document in the corpus reads, writes and reads back to the same
//! element tree.

use std::path::{Path, PathBuf};

use rso_odf_package::Package;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn corpus(exts: &[&str]) -> Vec<PathBuf> {
    let text = std::fs::read_to_string(repo().join("rust/tests/corpus.toml")).unwrap();
    let table: toml::Table = text.parse().unwrap();
    table["doc"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["path"].as_str().unwrap().to_string())
        .filter(|p| {
            let ext = p.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            exts.contains(&ext.as_str())
        })
        .map(|p| repo().join(p))
        .collect()
}

#[test]
fn every_odf_xml_part_round_trips() {
    let docs = corpus(&["odt", "ott", "ods", "ots", "odp", "otp", "odg", "otg", "odm"]);
    let mut parts = 0;
    let mut failures = Vec::new();
    for path in &docs {
        let pkg = match Package::open(&std::fs::read(path).unwrap()) {
            Ok(p) => p,
            Err(_) => continue,
        };
        for name in pkg.names() {
            if !name.ends_with(".xml") || pkg.is_encrypted(name) {
                continue;
            }
            let Some(bytes) = pkg.read(name).unwrap() else {
                continue;
            };
            // Configurations2/accelerator/current.xml is often an empty file.
            if bytes.is_empty() {
                continue;
            }
            let doc = match rso_odf::parse(bytes) {
                Ok(d) => d,
                Err(e) => {
                    failures.push(format!("{}:{name}: {e}", path.display()));
                    continue;
                }
            };
            let again = rso_odf::parse(&rso_odf::write(&doc)).unwrap();
            if again != doc {
                failures.push(format!("{}:{name}: changed after writing", path.display()));
            }
            parts += 1;
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(parts > 300, "only {parts} parts read");
}
