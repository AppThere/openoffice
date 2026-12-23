//! `tests/corpus.toml`: the documents in AOO's own test folders, which the oracle (AOO run
//! headless) converts into golden files and the Rust crates are checked against.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// What kind of document a file is, by extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Text,
    Sheet,
    Presentation,
    Drawing,
}

/// The document kind for `name`, or `None` if it is not an office document the oracle opens.
pub fn classify(name: &str) -> Option<Kind> {
    let (_, ext) = name.rsplit_once('.')?;
    Some(match ext.to_ascii_lowercase().as_str() {
        "odt" | "ott" | "sxw" | "stw" | "doc" | "dot" | "docx" | "rtf" => Kind::Text,
        "ods" | "ots" | "sxc" | "stc" | "xls" | "xlt" | "xlsx" => Kind::Sheet,
        "odp" | "otp" | "sxi" | "sti" | "ppt" | "pot" | "pptx" => Kind::Presentation,
        "odg" | "otg" | "sxd" | "std" => Kind::Drawing,
        _ => return None,
    })
}

/// Folder names that hold tests and their data in AOO's tree.
const TEST_FOLDERS: &[&str] = &[
    "qa",
    "test",
    "tests",
    "testdocs",
    "test_docs",
    "testdocuments",
    "document-pool",
    "smoketestdoc",
];

/// Whether `rel` (a path from the repository root, `/`-separated) lies in one of AOO's test
/// folders rather than among templates, examples or sources.
pub fn in_test_folder(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    let folders = &parts[..parts.len().saturating_sub(1)];
    folders.first() == Some(&"test") || folders.iter().skip(1).any(|f| TEST_FOLDERS.contains(f))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Corpus {
    #[serde(default)]
    pub doc: Vec<Doc>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Doc {
    /// From the repository root.
    pub path: String,
    pub kind: Kind,
    pub bytes: u64,
    pub sha256: String,
}

const HEADER: &str = "\
# Documents from Apache OpenOffice's own test folders. The oracle (AOO run headless, see
# rust/oracle/) converts each into golden files under tests/golden/.
# Regenerate with `cargo xtask corpus`.

";

fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if !name.starts_with('.') && !["solver", "target", "rust"].contains(&&*name) {
                walk(&path, out);
            }
        } else {
            out.push(path);
        }
    }
}

pub fn build(repo: &Path) -> Result<Corpus, String> {
    let mut files = Vec::new();
    for top in ["main", "test"] {
        walk(&repo.join(top), &mut files);
    }
    let mut doc = Vec::new();
    for path in files {
        let rel = path
            .strip_prefix(repo)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let name = rel.rsplit('/').next().unwrap_or_default();
        let Some(kind) = classify(name) else { continue };
        if !in_test_folder(&rel) {
            continue;
        }
        let bytes = fs::read(&path).map_err(|e| format!("{rel}: {e}"))?;
        doc.push(Doc {
            path: rel,
            kind,
            bytes: bytes.len() as u64,
            sha256: Sha256::digest(&bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect(),
        });
    }
    doc.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Corpus { doc })
}

pub fn run(workspace: &Path, args: &[String]) -> Result<(), String> {
    let check = args.iter().any(|a| a == "--check");
    let repo = workspace.parent().ok_or("rust/ sits inside the AOO repository")?;
    let path = workspace.join("tests").join("corpus.toml");
    let current = fs::read_to_string(&path).unwrap_or_default();
    let corpus = build(repo)?;
    let rendered = format!("{HEADER}{}", toml::to_string(&corpus).map_err(|e| e.to_string())?);
    let fresh = crate::ledger::up_to_date(&rendered, &current);
    let mut by_kind = std::collections::BTreeMap::new();
    for d in &corpus.doc {
        *by_kind.entry(format!("{:?}", d.kind)).or_insert(0usize) += 1;
    }
    println!("{} documents {by_kind:?}", corpus.doc.len());
    if check {
        return if fresh {
            Ok(())
        } else {
            Err("tests/corpus.toml is out of date: run `cargo xtask corpus`".into())
        };
    }
    if !fresh {
        fs::write(&path, rendered).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {}", path.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn office_documents_are_classified_by_extension() {
        assert_eq!(classify("a.odt"), Some(Kind::Text));
        assert_eq!(classify("B.DOCX"), Some(Kind::Text));
        assert_eq!(classify("old.sxw"), Some(Kind::Text));
        assert_eq!(classify("x.rtf"), Some(Kind::Text));
        assert_eq!(classify("s.ods"), Some(Kind::Sheet));
        assert_eq!(classify("s.xls"), Some(Kind::Sheet));
        assert_eq!(classify("p.pptx"), Some(Kind::Presentation));
        assert_eq!(classify("p.sxi"), Some(Kind::Presentation));
        assert_eq!(classify("d.odg"), Some(Kind::Drawing));
        assert_eq!(classify("readme.txt"), None);
        assert_eq!(classify("base.odb"), None);
        assert_eq!(classify("noext"), None);
    }

    #[test]
    fn only_test_folders_count() {
        assert!(in_test_folder("test/testuno/data/a.odt"));
        assert!(in_test_folder("main/writerfilter/qa/documents/a.docx"));
        assert!(in_test_folder("main/qadevOOo/testdocs/a.sxw"));
        assert!(in_test_folder("main/xmlsecurity/test_docs/a.odt"));
        assert!(in_test_folder("main/sc/qa/unoapi/testdocuments/a.ods"));
        assert!(in_test_folder("main/testgraphical/document-pool/a.odt"));
        assert!(!in_test_folder("main/extras/source/templates/a.ott"));
        assert!(!in_test_folder("main/odk/examples/a.odt"));
        assert!(!in_test_folder("main/xmerge/source/a.sxw"));
    }
}
