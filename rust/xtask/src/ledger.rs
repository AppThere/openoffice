//! `tests/ledger.toml`: every test in AOO's suites and where its Rust replacement stands.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::scan::{self, Found};

/// Where an AOO test stands in the port.
pub const STATUSES: &[&str] = &["todo", "red", "green", "pending-format", "retired", "differs"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ledger {
    #[serde(default)]
    pub test: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// `suite:module/file/group.name`.
    pub id: String,
    /// `path:line` from the repository root.
    pub source: String,
    pub status: String,
    /// `crate/tests/file.rs::fn_name` once ported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rust: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

const HEADER: &str = "\
# Every test in Apache OpenOffice's own suites and where its Rust replacement stands.
# Regenerate with `cargo xtask ledger`; status, rust and note survive regeneration.
#
# status: todo | red | green | pending-format | retired | differs
#   red, green: `rust` names the Rust test as crate/tests/file.rs::fn_name
#   retired:    a reused crate or the standard library owns this now (see note)
#   differs:    we deliberately behave differently (see note)

";

/// The AOO repository: the parent of the Rust workspace.
fn repo_root(workspace: &Path) -> PathBuf {
    workspace
        .parent()
        .expect("rust/ sits inside the AOO repository")
        .to_path_buf()
}

/// Every file under `dir` with one of `extensions`, sorted, skipping build output.
fn files(dir: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = fs::read_dir(&d) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if path.is_dir() {
                if !name.starts_with('.')
                    && !["unxlngx6.pro", "wntmsci12.pro", "solver", "target"].contains(&&*name)
                {
                    stack.push(path);
                }
            } else if path
                .extension()
                .is_some_and(|e| extensions.iter().any(|x| e == *x))
            {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn rel(repo: &Path, path: &Path) -> String {
    path.strip_prefix(repo)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Builds the entry list from AOO's sources under `repo`, keeping status, rust and note from `old`.
pub fn build(repo: &Path, old: &Ledger) -> Result<Ledger, String> {
    let mut found: Vec<(String, String)> = Vec::new(); // (id, source)
    let mut push = |prefix: String, path: &Path, f: Found| {
        found.push((
            format!("{prefix}{}.{}", f.group, f.name),
            format!("{}:{}", rel(repo, path), f.line),
        ));
    };

    let main = repo.join("main");
    if !main.is_dir() {
        return Err(format!(
            "{} not found: run from the AOO repository",
            main.display()
        ));
    }
    for path in files(&main, &["cxx", "hxx", "cpp"]) {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let r = rel(repo, &path);
        let module = r.split('/').nth(1).unwrap_or_default().to_string();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        if text.contains("TEST") {
            for f in scan::gtest(&text) {
                push(format!("gtest:{module}/{stem}/"), &path, f);
            }
        }
        if text.contains("CPPUNIT_TEST") {
            for f in scan::cppunit(&text) {
                push(format!("cppunit:{module}/{stem}/"), &path, f);
            }
        }
    }
    for suite in ["testuno", "testgui"] {
        let source_dir = repo.join("test").join(suite).join("source");
        for path in files(&source_dir, &["java"]) {
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let class_path = rel(&source_dir, &path);
            let class_path = class_path.trim_end_matches(".java");
            let package = class_path.rsplit_once('/').map_or("", |(p, _)| p);
            let prefix = if package.is_empty() {
                format!("{suite}:")
            } else {
                format!("{suite}:{package}/")
            };
            for f in scan::junit(&text, if suite == "testuno" { "testuno" } else { "testgui" }) {
                push(prefix.clone(), &path, f);
            }
        }
    }

    // The same name twice in one file (overloads, #ifdef branches) gets a #2, #3 suffix.
    let mut seen: HashMap<String, usize> = HashMap::new();
    let previous: HashMap<&str, &Entry> = old.test.iter().map(|e| (e.id.as_str(), e)).collect();
    let mut test = Vec::with_capacity(found.len());
    for (id, source) in found {
        let n = seen.entry(id.clone()).or_default();
        *n += 1;
        let id = if *n == 1 { id } else { format!("{id}#{n}") };
        let entry = match previous.get(id.as_str()) {
            Some(prev) => Entry {
                id,
                source,
                ..(*prev).clone()
            },
            None => {
                let (status, note) = default_status(&id);
                Entry {
                    id,
                    source,
                    status: status.into(),
                    rust: None,
                    note: note.map(Into::into),
                }
            }
        };
        test.push(entry);
    }
    test.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(Ledger { test })
}

/// The default status and note for a newly found test.
pub fn default_status(id: &str) -> (&'static str, Option<&'static str>) {
    let module = id
        .split_once(':')
        .map_or("", |(_, rest)| rest)
        .split('/')
        .next()
        .unwrap_or_default();
    match module {
        "sal" => (
            "retired",
            Some("sal is replaced by Rust's standard library (strings, files, threads, sockets)"),
        ),
        _ => ("todo", None),
    }
}

/// `crate/tests/file.rs::fn_name` → the file and function.
fn rust_location(workspace: &Path, rust: &str) -> Option<(PathBuf, String)> {
    let (file, func) = rust.split_once("::")?;
    let first = file.split('/').next()?;
    let base = if workspace.join("crates").join(first).is_dir() {
        workspace.join("crates")
    } else {
        workspace.to_path_buf()
    };
    Some((base.join(file), func.to_string()))
}

/// Problems with `ledger`: unknown statuses, and green entries whose Rust test is missing.
pub fn check_entries(ledger: &Ledger, workspace: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for e in &ledger.test {
        if !STATUSES.contains(&e.status.as_str()) {
            problems.push(format!("{}: unknown status `{}`", e.id, e.status));
            continue;
        }
        if e.status == "green" || e.status == "red" {
            let Some(rust) = &e.rust else {
                problems.push(format!("{}: status `{}` needs a `rust` test", e.id, e.status));
                continue;
            };
            let Some((file, func)) = rust_location(workspace, rust) else {
                problems.push(format!("{}: `{rust}` is not crate/tests/file.rs::fn_name", e.id));
                continue;
            };
            let found = fs::read_to_string(&file).is_ok_and(|text| text.contains(&format!("fn {func}(")));
            if !found {
                problems.push(format!("{}: Rust test `{rust}` not found", e.id));
            }
        }
        if (e.status == "retired" || e.status == "differs") && e.note.is_none() {
            problems.push(format!("{}: status `{}` needs a note saying why", e.id, e.status));
        }
    }
    problems
}

/// Whether the file on disk matches what `render` produced. Git on Windows may check the file out
/// with CRLF line endings, which is not a change.
pub fn up_to_date(rendered: &str, on_disk: &str) -> bool {
    rendered == on_disk || rendered == on_disk.replace("\r\n", "\n")
}

fn render(ledger: &Ledger) -> Result<String, String> {
    Ok(format!(
        "{HEADER}{}",
        toml::to_string(ledger).map_err(|e| e.to_string())?
    ))
}

pub fn run(workspace: &Path, args: &[String]) -> Result<(), String> {
    let check = args.iter().any(|a| a == "--check");
    let summary = args.iter().any(|a| a == "--summary");
    let path = workspace.join("tests").join("ledger.toml");
    let current = fs::read_to_string(&path).unwrap_or_default();
    let old: Ledger = if current.is_empty() {
        Ledger::default()
    } else {
        toml::from_str(&current).map_err(|e| format!("{}: {e}", path.display()))?
    };
    let new = build(&repo_root(workspace), &old)?;
    let rendered = render(&new)?;

    let mut problems = check_entries(&new, workspace);
    let dropped: Vec<_> = {
        let ids: std::collections::HashSet<_> = new.test.iter().map(|e| e.id.as_str()).collect();
        old.test
            .iter()
            .filter(|e| e.status != "todo" && !ids.contains(e.id.as_str()))
            .map(|e| e.id.clone())
            .collect()
    };
    for id in &dropped {
        problems.push(format!(
            "{id}: no longer found in AOO's sources, but has status set; review it"
        ));
    }

    if check {
        if !up_to_date(&rendered, &current) {
            problems.insert(
                0,
                "tests/ledger.toml is out of date: run `cargo xtask ledger`".to_string(),
            );
        }
    } else if !up_to_date(&rendered, &current) {
        fs::write(&path, &rendered).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {} ({} tests)", path.display(), new.test.len());
    }

    if summary || !check {
        let mut by_status: BTreeMap<&str, usize> = BTreeMap::new();
        let mut by_suite: BTreeMap<(&str, &str), usize> = BTreeMap::new();
        for e in &new.test {
            *by_status.entry(e.status.as_str()).or_default() += 1;
            let suite = e.id.split(':').next().unwrap_or_default();
            *by_suite.entry((suite, e.status.as_str())).or_default() += 1;
        }
        println!("{} tests", new.test.len());
        for (status, n) in &by_status {
            println!("  {status:<15}{n:>6}");
        }
        for ((suite, status), n) in &by_suite {
            println!("  {suite:<8}{status:<15}{n:>6}");
        }
    }

    if problems.is_empty() {
        Ok(())
    } else {
        for p in &problems {
            eprintln!("{p}");
        }
        Err(format!("{} ledger problem(s)", problems.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checkout_with_windows_line_endings_is_not_stale() {
        let rendered = "# header\n\n[[test]]\nid = \"a\"\n";
        let crlf = rendered.replace('\n', "\r\n");
        assert!(up_to_date(rendered, rendered));
        assert!(up_to_date(rendered, &crlf));
        assert!(!up_to_date(rendered, "# header\n"));
    }

    #[test]
    fn sal_tests_are_retired_and_others_start_as_todo() {
        assert_eq!(default_status("gtest:sal/rtl_OUString/foo.bar").0, "retired");
        assert!(default_status("gtest:sal/rtl_OUString/foo.bar").1.is_some());
        assert_eq!(
            default_status("gtest:basegfx/basegfx2d/b2dhommatrix.equal"),
            ("todo", None)
        );
        assert_eq!(default_status("testuno:fvt/uno/sw/x/A.b"), ("todo", None));
    }

    #[test]
    fn green_entries_must_point_at_a_real_test() {
        let ws = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        let entry = |status: &str, rust: Option<&str>| Entry {
            id: "gtest:x/y/a.b".into(),
            source: "main/x/y.cxx:1".into(),
            status: status.into(),
            rust: rust.map(Into::into),
            note: None,
        };
        let good = Ledger {
            test: vec![entry(
                "green",
                Some("rso-geom/tests/basegfx2d.rs::b2dhommatrix_equal"),
            )],
        };
        assert_eq!(check_entries(&good, &ws), Vec::<String>::new());
        let missing = Ledger {
            test: vec![entry("green", Some("rso-geom/tests/basegfx2d.rs::no_such_test"))],
        };
        assert_eq!(check_entries(&missing, &ws).len(), 1);
        let unported = Ledger {
            test: vec![entry("green", None)],
        };
        assert_eq!(check_entries(&unported, &ws).len(), 1);
        let bad_status = Ledger {
            test: vec![entry("done", None)],
        };
        assert_eq!(check_entries(&bad_status, &ws).len(), 1);
    }
}
