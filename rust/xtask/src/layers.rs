//! Checks that crates only depend downward: a crate's `package.metadata.oo.layer` must be higher
//! than the layer of every workspace crate it depends on. A crate may also depend on a crate in
//! its own layer when it names that crate in `package.metadata.oo.same-layer`, so every sideways
//! edge is declared where reviewers see it. Cargo already rejects cycles.

use std::path::Path;

/// A workspace crate: name, layer, workspace dependencies, and the same-layer crates it declares.
pub type Crate = (String, Option<u64>, Vec<String>, Vec<String>);

/// Crates → violations.
pub fn violations(crates: &[Crate]) -> Vec<String> {
    let layers: std::collections::HashMap<&str, Option<u64>> = crates
        .iter()
        .map(|(name, layer, _, _)| (name.as_str(), *layer))
        .collect();
    let mut out = Vec::new();
    for (name, layer, deps, same_layer) in crates {
        let Some(layer) = layer else {
            if name != "xtask" {
                out.push(format!("{name} has no package.metadata.oo.layer"));
            }
            continue;
        };
        for dep in deps {
            let Some(Some(dep_layer)) = layers.get(dep.as_str()) else {
                continue;
            };
            if dep_layer == layer && same_layer.contains(dep) {
                continue;
            }
            if dep_layer >= layer {
                out.push(format!(
                    "{name} (layer {layer}) depends on {dep} (layer {dep_layer})"
                ));
            }
        }
    }
    out
}

/// The crates of the plan's section 4.2 and their layers. Apps sit above every library layer.
pub const PLANNED: &[(&str, u64)] = &[
    ("oo-base", 0),
    ("oo-i18n", 0),
    ("oo-fonts", 0),
    ("oo-geom", 1),
    ("oo-model-core", 1),
    ("oo-model-text", 1),
    ("oo-model-sheet", 1),
    ("oo-formula", 1),
    ("oo-numfmt", 1),
    ("oo-model-draw", 1),
    ("oo-model-chart", 1),
    ("oo-odf", 2),
    ("oo-odf-package", 2),
    ("oo-ooxml", 2),
    ("oo-formats", 2),
    ("oo-legacy", 2),
    ("oo-layout-text", 3),
    ("oo-layout-sheet", 3),
    ("oo-scene", 3),
    ("oo-render", 3),
    ("oo-pdf", 3),
    ("oo-engine", 4),
    ("oo-control", 5),
    ("oo-mcp", 5),
    ("oo-ui-model", 6),
    ("oo-ffi", 6),
    ("oo-surface", 6),
    ("oo-a11y", 6),
    ("oo-cli", 7),
];

/// Planned crates that are missing or sit in another layer than the plan gives them.
pub fn missing(planned: &[(&str, u64)], crates: &[Crate]) -> Vec<String> {
    let layers: std::collections::HashMap<&str, Option<u64>> = crates
        .iter()
        .map(|(name, layer, _, _)| (name.as_str(), *layer))
        .collect();
    planned
        .iter()
        .filter_map(|&(name, want)| match layers.get(name) {
            None => Some(format!("{name} is in the plan but not in the workspace")),
            Some(Some(have)) if *have != want => Some(format!(
                "{name} is in layer {have}, the plan puts it in layer {want}"
            )),
            _ => None,
        })
        .collect()
}

pub fn run(workspace: &Path) -> Result<(), String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let output = std::process::Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(workspace)
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let meta: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let packages = meta["packages"].as_array().cloned().unwrap_or_default();
    let names: std::collections::HashSet<String> = packages
        .iter()
        .filter_map(|p| p["name"].as_str().map(String::from))
        .collect();
    let crates: Vec<_> = packages
        .iter()
        .map(|p| {
            let name = p["name"].as_str().unwrap_or_default().to_string();
            let layer = p["metadata"]["oo"]["layer"].as_u64();
            let deps = p["dependencies"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|d| d["kind"].is_null()) // normal dependencies; tests may reach anywhere
                .filter_map(|d| d["name"].as_str().map(String::from))
                .filter(|d| names.contains(d))
                .collect();
            let same_layer = p["metadata"]["oo"]["same-layer"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|d| d.as_str().map(String::from))
                .collect();
            (name, layer, deps, same_layer)
        })
        .collect();
    let mut problems = violations(&crates);
    problems.extend(missing(PLANNED, &crates));
    if problems.is_empty() {
        for (name, layer, _, _) in &crates {
            if let Some(layer) = layer {
                println!("layer {layer}  {name}");
            }
        }
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(name: &str, layer: Option<u64>, deps: &[&str]) -> Crate {
        (
            name.into(),
            layer,
            deps.iter().map(|d| d.to_string()).collect(),
            Vec::new(),
        )
    }

    fn sideways(name: &str, layer: u64, deps: &[&str], declared: &[&str]) -> Crate {
        let mut k = c(name, Some(layer), deps);
        k.3 = declared.iter().map(|d| d.to_string()).collect();
        k
    }

    #[test]
    fn declared_same_layer_dependencies_pass() {
        let crates = [
            c("oo-model-core", Some(1), &[]),
            sideways("oo-model-text", 1, &["oo-model-core"], &["oo-model-core"]),
        ];
        assert!(violations(&crates).is_empty());
    }

    #[test]
    fn undeclared_same_layer_dependencies_fail() {
        let crates = [
            c("oo-model-core", Some(1), &[]),
            sideways("oo-model-text", 1, &["oo-model-core"], &[]),
        ];
        assert_eq!(
            violations(&crates),
            vec!["oo-model-text (layer 1) depends on oo-model-core (layer 1)".to_string()]
        );
    }

    #[test]
    fn declaring_an_upward_dependency_does_not_allow_it() {
        let crates = [
            c("oo-odf", Some(2), &[]),
            sideways("oo-model-text", 1, &["oo-odf"], &["oo-odf"]),
        ];
        assert_eq!(violations(&crates).len(), 1);
    }

    #[test]
    fn downward_dependencies_pass() {
        let crates = [
            c("oo-base", Some(0), &[]),
            c("oo-geom", Some(1), &["oo-base"]),
            c("xtask", None, &[]),
        ];
        assert!(violations(&crates).is_empty());
    }

    #[test]
    fn upward_or_sideways_dependencies_fail() {
        let crates = [
            c("oo-base", Some(0), &["oo-geom"]),
            c("oo-geom", Some(1), &[]),
            c("oo-x", Some(1), &["oo-geom"]),
        ];
        assert_eq!(violations(&crates).len(), 2);
    }

    #[test]
    fn every_planned_crate_exists_in_its_layer() {
        let planned = [("oo-base", 0), ("oo-geom", 1), ("oo-odf", 2)];
        let crates = [
            c("oo-base", Some(0), &[]),
            c("oo-geom", Some(2), &[]),
            c("xtask", None, &[]),
        ];
        assert_eq!(
            missing(&planned, &crates),
            vec![
                "oo-geom is in layer 2, the plan puts it in layer 1".to_string(),
                "oo-odf is in the plan but not in the workspace".to_string(),
            ]
        );
    }

    #[test]
    fn crates_without_a_layer_fail_unless_xtask() {
        let crates = [c("oo-new", None, &[]), c("xtask", None, &[])];
        assert_eq!(
            violations(&crates),
            vec!["oo-new has no package.metadata.oo.layer".to_string()]
        );
    }
}
