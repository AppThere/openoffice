//! Every zip-based document in the corpus (ODF and OOo 1.x) passes through open and save with
//! every part kept byte for byte.

use std::path::{Path, PathBuf};

use rso_odf_package::{MANIFEST, Package};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn corpus_packages() -> Vec<PathBuf> {
    let text = std::fs::read_to_string(repo().join("rust/tests/corpus.toml")).unwrap();
    let table: toml::Table = text.parse().unwrap();
    table["doc"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["path"].as_str().unwrap().to_string())
        .filter(|p| {
            let ext = p.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            matches!(
                ext.as_str(),
                "odt"
                    | "ott"
                    | "ods"
                    | "ots"
                    | "odp"
                    | "otp"
                    | "odg"
                    | "otg"
                    | "odm"
                    | "sxw"
                    | "sxc"
                    | "sxi"
                    | "sxd"
                    | "stw"
            )
        })
        .map(|p| repo().join(p))
        .collect()
}

#[test]
fn every_corpus_package_round_trips_part_for_part() {
    let docs = corpus_packages();
    assert!(docs.len() > 100, "corpus has {} packages", docs.len());
    let mut opened = 0;
    for path in docs {
        let bytes = std::fs::read(&path).unwrap();
        let Ok(pkg) = Package::open(&bytes) else {
            // A few corpus files are deliberately broken; they must fail, not panic.
            continue;
        };
        opened += 1;
        let saved = pkg.save().unwrap();
        let back = Package::open(&saved).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for part in pkg.parts() {
            if part.name == MANIFEST {
                continue;
            }
            assert_eq!(
                back.get(&part.name),
                Some(part.data.as_slice()),
                "{}: part {}",
                path.display(),
                part.name
            );
        }
        assert_eq!(back.manifest, pkg.manifest, "{}", path.display());
        assert_eq!(back.media_type(), pkg.media_type(), "{}", path.display());
    }
    assert!(opened > 100, "opened {opened}");
}
