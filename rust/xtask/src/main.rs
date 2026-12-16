//! `cargo xtask <task>`.
//!
//! - `ledger [--check] [--summary]`: rebuild `tests/ledger.toml` from AOO's own test suites, keeping
//!   each entry's status and Rust test. `--check` fails if the file is stale or a `green` entry
//!   points at a Rust test that does not exist.
//! - `layers`: fail if a crate depends on a crate in a higher layer.

mod layers;
mod ledger;
mod scan;

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = workspace_root();
    let result = match args.first().map(String::as_str) {
        Some("ledger") => ledger::run(&root, &args[1..]),
        Some("layers") => layers::run(&root),
        _ => Err("usage: cargo xtask ledger [--check] [--summary] | layers".to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The `rust/` directory.
fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits inside the workspace")
        .to_path_buf()
}
