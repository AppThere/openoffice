//! The window read over AT-SPI by an outside process, as Orca reads it: the document's text,
//! lines and words, focus, and typing on the keyboard arriving through the input method.
//!
//! Needs a display, a session bus and Python with the Atspi introspection data
//! (`gir1.2-atspi-2.0`). Without them the test passes with a note, unless
//! `RSO_GTK_ATSPI_REQUIRED=1` (CI sets it).

#![cfg(target_os = "linux")]

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn required() -> bool {
    std::env::var("RSO_GTK_ATSPI_REQUIRED").as_deref() == Ok("1")
}

fn skip(why: &str) {
    if required() {
        panic!("{why}");
    }
    eprintln!("screen_readers_read_the_document_over_at_spi: skipped, {why}");
}

#[test]
fn screen_readers_read_the_document_over_at_spi() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return skip("no display");
    }
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        return skip("no session bus");
    }
    let python = std::env::var("RSO_PYTHON").unwrap_or_else(|_| "python3".into());
    let has_atspi = Command::new(&python)
        .args(["-c", "import gi; gi.require_version('Atspi', '2.0')"])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !has_atspi {
        return skip("Python can't load Atspi");
    }

    let dir = std::env::temp_dir().join(format!("rso-atspi-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let doc = dir.join("read me.txt");
    let text = "Hello accessible world.\nSecond paragraph here.\n";
    std::fs::write(&doc, text).unwrap();
    let expected = dir.join("expected.txt");
    std::fs::write(&expected, text).unwrap();

    let mut app = Command::new(env!("CARGO_BIN_EXE_rso-writer"))
        .arg(&doc)
        .env("GTK_A11Y", "atspi")
        .env("NO_AT_BRIDGE", "0")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start rso-writer");
    let probe = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/atspi_probe.py");
    let start = Instant::now();
    let out = Command::new(&python)
        .arg(probe)
        .arg(&expected)
        .output()
        .expect("run the probe");
    let _ = app.kill();
    let _ = app.wait();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(said.contains("ok"));
    assert!(start.elapsed() < Duration::from_secs(60));
}
