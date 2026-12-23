//! Every `.uno:` name a Writer command keeps is one AOO declares: a slot in an `.sdi` file under
//! `main/*/sdi`, or a command in the UI configuration under `main/officecfg`. A recorded macro
//! or a toolbar file from AOO then finds the same command here.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rso_engine::writer::writer_registry;

fn main_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../main")
}

fn files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, ext, out);
        } else if p.extension().is_some_and(|x| x == ext) {
            out.push(p);
        }
    }
}

/// Slot names from the `.sdi` files: the word after the item type at the start of a
/// declaration, as in `SfxBoolItem Bold SID_ATTR_CHAR_WEIGHT`.
fn declared() -> HashSet<String> {
    let mut names = HashSet::new();
    let main = main_dir();
    let mut sdi = Vec::new();
    for e in std::fs::read_dir(&main).expect("main/ is there").flatten() {
        files(&e.path().join("sdi"), "sdi", &mut sdi);
    }
    for f in sdi {
        let text = String::from_utf8_lossy(&std::fs::read(&f).unwrap()).into_owned();
        for line in text.lines() {
            let mut words = line.split_whitespace();
            if let (Some(kind), Some(name)) = (words.next(), words.next())
                && kind.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            {
                let name = name.split('(').next().unwrap_or_default();
                if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    names.insert(name.to_string());
                }
            }
        }
    }
    let mut xcu = Vec::new();
    files(
        &main.join("officecfg/registry/data/org/openoffice/Office/UI"),
        "xcu",
        &mut xcu,
    );
    for f in xcu {
        let text = String::from_utf8_lossy(&std::fs::read(&f).unwrap()).into_owned();
        for part in text.split(".uno:").skip(1) {
            let name: String = part
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            names.insert(name);
        }
    }
    names
}

#[test]
fn writer_uno_names_are_aoo_commands() {
    let known = declared();
    assert!(
        known.len() > 1000,
        "read {} names; is the AOO source there?",
        known.len()
    );
    let reg = writer_registry();
    let mut unknown = Vec::new();
    for id in reg.ids() {
        if let Some(uno) = reg.get(id).unwrap().uno {
            let name = uno.strip_prefix(".uno:").expect("names start with .uno:");
            if !known.contains(name) {
                unknown.push(format!("{id} {uno}"));
            }
        }
    }
    assert!(unknown.is_empty(), "not AOO commands: {unknown:?}");
}
