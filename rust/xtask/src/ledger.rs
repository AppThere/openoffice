//! `tests/ledger.toml`: every test in AOO's suites and where its Rust replacement stands.

use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;

use serde::{Deserialize, Serialize};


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

/// Builds the entry list from AOO's sources under `repo`, keeping status, rust and note from `old`.
pub fn build(repo: &Path, old: &Ledger) -> Result<Ledger, String> {
    let _ = (repo, old);
    todo!("build the ledger")
}

/// The default status and note for a newly found test.
pub fn default_status(id: &str) -> (&'static str, Option<&'static str>) {
    let _ = id;
    todo!("default status")
}

/// Problems with `ledger`: unknown statuses, and green entries whose Rust test is missing.
pub fn check_entries(ledger: &Ledger, workspace: &Path) -> Vec<String> {
    let _ = (ledger, workspace);
    todo!("check ledger entries")
}

pub fn run(workspace: &Path, args: &[String]) -> Result<(), String> {
    let _ = (workspace, args);
    todo!("run the ledger task")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sal_tests_are_retired_and_others_start_as_todo() {
        assert_eq!(default_status("gtest:sal/rtl_OUString/foo.bar").0, "retired");
        assert!(default_status("gtest:sal/rtl_OUString/foo.bar").1.is_some());
        assert_eq!(default_status("gtest:basegfx/basegfx2d/b2dhommatrix.equal"), ("todo", None));
        assert_eq!(default_status("testuno:fvt/uno/sw/x/A.b"), ("todo", None));
    }

    #[test]
    fn green_entries_must_point_at_a_real_test() {
        let ws = PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
        let entry = |status: &str, rust: Option<&str>| Entry {
            id: "gtest:x/y/a.b".into(),
            source: "main/x/y.cxx:1".into(),
            status: status.into(),
            rust: rust.map(Into::into),
            note: None,
        };
        let good = Ledger { test: vec![entry("green", Some("oo-geom/tests/basegfx2d.rs::b2dhommatrix_equal"))] };
        assert_eq!(check_entries(&good, &ws), Vec::<String>::new());
        let missing = Ledger { test: vec![entry("green", Some("oo-geom/tests/basegfx2d.rs::no_such_test"))] };
        assert_eq!(check_entries(&missing, &ws).len(), 1);
        let unported = Ledger { test: vec![entry("green", None)] };
        assert_eq!(check_entries(&unported, &ws).len(), 1);
        let bad_status = Ledger { test: vec![entry("done", None)] };
        assert_eq!(check_entries(&bad_status, &ws).len(), 1);
    }
}
