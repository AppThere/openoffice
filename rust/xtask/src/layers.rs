//! Checks that crates only depend downward: a crate's `package.metadata.oo.layer` must be higher
//! than the layer of every workspace crate it depends on.

use std::path::Path;

/// `(crate, layer, workspace dependencies)` → violations.
pub fn violations(crates: &[(String, Option<u64>, Vec<String>)]) -> Vec<String> {
    let _ = crates;
    todo!("check layers")
}

pub fn run(workspace: &Path) -> Result<(), String> {
    let _ = workspace;
    todo!("read cargo metadata")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(name: &str, layer: Option<u64>, deps: &[&str]) -> (String, Option<u64>, Vec<String>) {
        (name.into(), layer, deps.iter().map(|d| d.to_string()).collect())
    }

    #[test]
    fn downward_dependencies_pass() {
        let crates = [c("oo-base", Some(0), &[]), c("oo-geom", Some(1), &["oo-base"]), c("xtask", None, &[])];
        assert!(violations(&crates).is_empty());
    }

    #[test]
    fn upward_or_sideways_dependencies_fail() {
        let crates = [c("oo-base", Some(0), &["oo-geom"]), c("oo-geom", Some(1), &[]), c("oo-x", Some(1), &["oo-geom"])];
        assert_eq!(violations(&crates).len(), 2);
    }

    #[test]
    fn crates_without_a_layer_fail_unless_xtask() {
        let crates = [c("oo-new", None, &[]), c("xtask", None, &[])];
        assert_eq!(violations(&crates), vec!["oo-new has no package.metadata.oo.layer".to_string()]);
    }
}
