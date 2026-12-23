//! `cargo xtask bindings`: builds `rso-ffi` and generates the native apps' bindings from it.
//!
//! ```text
//! cargo xtask bindings --lang swift,kotlin,csharp --out DIR [--release] [--target TRIPLE]
//! ```
//!
//! Swift and Kotlin come from uniffi's own generator (`rso-ffi`'s `uniffi-bindgen` binary), C#
//! from `uniffi-bindgen-cs`, which has to be on the PATH (see `apps/README.md`). Each reads the
//! built library's metadata ("library mode"), so the bindings always match the library.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The built library's file name for a target triple, or for this machine.
pub fn library_name(target: Option<&str>) -> &'static str {
    let os = match target {
        Some(t) if t.contains("windows") => "windows",
        Some(t) if t.contains("apple") => "macos",
        Some(_) => "linux",
        None if cfg!(windows) => "windows",
        None if cfg!(target_os = "macos") => "macos",
        None => "linux",
    };
    match os {
        "windows" => "rso_ffi.dll",
        "macos" => "librso_ffi.dylib",
        _ => "librso_ffi.so",
    }
}

/// Where cargo puts the library.
pub fn library_path(root: &Path, target: Option<&str>, release: bool) -> PathBuf {
    let mut p = root.join("target");
    if let Some(t) = target {
        p.push(t);
    }
    p.push(if release { "release" } else { "debug" });
    p.push(library_name(target));
    p
}

fn run(cmd: &mut Command) -> Result<(), String> {
    let status = cmd.status().map_err(|e| format!("couldn't start {cmd:?}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{cmd:?} failed: {status}"))
    }
}

pub fn run_bindings(root: &Path, args: &[String]) -> Result<(), String> {
    let mut langs: Vec<String> = Vec::new();
    let mut out: Option<PathBuf> = None;
    let mut target: Option<String> = None;
    let mut release = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--lang" => langs.extend(
                it.next()
                    .ok_or("--lang needs a value")?
                    .split(',')
                    .map(str::to_string),
            ),
            "--out" => out = Some(PathBuf::from(it.next().ok_or("--out needs a value")?)),
            "--target" => target = Some(it.next().ok_or("--target needs a value")?.clone()),
            "--release" => release = true,
            other => return Err(format!("unknown argument {other}")),
        }
    }
    let out = out.ok_or("--out DIR is required")?;
    if langs.is_empty() {
        return Err("--lang swift,kotlin,csharp is required".to_string());
    }
    for l in &langs {
        if !matches!(l.as_str(), "swift" | "kotlin" | "csharp") {
            return Err(format!("unknown language {l}"));
        }
    }
    let out = if out.is_absolute() {
        out
    } else {
        std::env::current_dir().map_err(|e| e.to_string())?.join(out)
    };
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());

    let mut build = Command::new(&cargo);
    build.current_dir(root).args(["build", "-p", "rso-ffi", "--lib"]);
    if release {
        build.arg("--release");
    }
    if let Some(t) = &target {
        build.args(["--target", t]);
    }
    run(&mut build)?;
    let lib = library_path(root, target.as_deref(), release);

    let uniffi: Vec<&str> = langs
        .iter()
        .map(String::as_str)
        .filter(|l| *l != "csharp")
        .collect();
    if !uniffi.is_empty() {
        let mut g = Command::new(&cargo);
        g.current_dir(root).args([
            "run",
            "-q",
            "-p",
            "rso-ffi",
            "--features",
            "bindgen",
            "--bin",
            "uniffi-bindgen",
            "--",
            "generate",
            "--no-format",
            "--library",
        ]);
        g.arg(&lib);
        for l in &uniffi {
            g.args(["--language", l]);
        }
        g.arg("--out-dir").arg(&out);
        run(&mut g)?;
    }
    if langs.iter().any(|l| l == "csharp") {
        let mut g = Command::new("uniffi-bindgen-cs");
        g.current_dir(root)
            .args(["--library", "--out-dir"])
            .arg(&out)
            .arg(&lib);
        run(&mut g)?;
    }
    println!("bindings for {} in {}", langs.join(", "), out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_names_follow_the_target() {
        assert_eq!(library_name(Some("x86_64-pc-windows-msvc")), "rso_ffi.dll");
        assert_eq!(library_name(Some("aarch64-apple-ios")), "librso_ffi.dylib");
        assert_eq!(library_name(Some("aarch64-linux-android")), "librso_ffi.so");
        let p = library_path(Path::new("/r"), Some("aarch64-linux-android"), true);
        assert_eq!(
            p,
            Path::new("/r/target/aarch64-linux-android/release/librso_ffi.so")
        );
    }
}
