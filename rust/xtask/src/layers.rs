//! Checks that crates only depend downward: a crate's `package.metadata.oo.layer` must be higher
//! than the layer of every workspace crate it depends on.

use std::path::Path;

/// `(crate, layer, workspace dependencies)` → violations.
pub fn violations(crates: &[(String, Option<u64>, Vec<String>)]) -> Vec<String> {
    let layers: std::collections::HashMap<&str, Option<u64>> = crates
        .iter()
        .map(|(name, layer, _)| (name.as_str(), *layer))
        .collect();
    let mut out = Vec::new();
    for (name, layer, deps) in crates {
        let Some(layer) = layer else {
            if name != "xtask" {
                out.push(format!("{name} has no package.metadata.oo.layer"));
            }
            continue;
        };
        for dep in deps {
            if let Some(Some(dep_layer)) = layers.get(dep.as_str())
                && dep_layer >= layer
            {
                out.push(format!(
                    "{name} (layer {layer}) depends on {dep} (layer {dep_layer})"
                ));
            }
        }
    }
    out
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
            (name, layer, deps)
        })
        .collect();
    let problems = violations(&crates);
    if problems.is_empty() {
        for (name, layer, _) in &crates {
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

    fn c(name: &str, layer: Option<u64>, deps: &[&str]) -> (String, Option<u64>, Vec<String>) {
        (name.into(), layer, deps.iter().map(|d| d.to_string()).collect())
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
    fn crates_without_a_layer_fail_unless_xtask() {
        let crates = [c("oo-new", None, &[]), c("xtask", None, &[])];
        assert_eq!(
            violations(&crates),
            vec!["oo-new has no package.metadata.oo.layer".to_string()]
        );
    }
}
