//! New tests for the `rso` binary. AOO's `-headless` options are covered when conversion lands.

use std::process::Command;

fn rso(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_rso"))
        .args(args)
        .output()
        .expect("run rso");
    (
        out.status.success(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn prints_version() {
    let (ok, out, _) = rso(&["--version"]);
    assert!(ok);
    assert_eq!(out.trim(), format!("rso {}", env!("CARGO_PKG_VERSION")));
}

#[test]
fn lists_commands_as_json() {
    let (ok, out, _) = rso(&["commands"]);
    assert!(ok);
    let v: serde_json::Value = serde_json::from_str(&out).expect("JSON");
    assert!(v.as_array().unwrap().iter().any(|c| c["id"] == "app.version"));
}

#[test]
fn runs_a_command() {
    let (ok, out, _) = rso(&["run", "--cmd", "app.version"]);
    assert!(ok);
    let v: serde_json::Value = serde_json::from_str(&out).expect("JSON");
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
}

#[test]
fn unknown_command_fails_with_a_message() {
    let (ok, _, err) = rso(&["run", "--cmd", "no.such"]);
    assert!(!ok);
    assert!(err.contains("unknown command `no.such`"), "{err}");
}

#[test]
fn bad_params_json_fails() {
    let (ok, _, err) = rso(&["run", "--cmd", "app.version", "--params", "{"]);
    assert!(!ok);
    assert!(err.contains("--params"), "{err}");
}
