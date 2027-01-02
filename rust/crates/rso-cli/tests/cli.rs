//! New tests for the `rso` binary: commands, conversion and `info`.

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

fn repo_file(rel: &str) -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join(rel)
        .to_string_lossy()
        .into_owned()
}

fn scratch(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("rso-cli-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const XREF: &str = "test/testuno/data/uno/sw/CheckCrossReferences.odt";

#[test]
fn info_describes_a_document() {
    let (ok, out, err) = rso(&["info", &repo_file(XREF)]);
    assert!(ok, "{err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["counts"]["paragraphs"], 27);
    assert_eq!(v["meta"]["initial-creator"], "Oliver-Rainer Wittmann");
    assert!(v.get("text").is_none());
    let (_, out, _) = rso(&["info", "--text", &repo_file(XREF)]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(v["text"].as_str().unwrap().contains("XXX\n"));
}

#[test]
fn converts_through_every_format_and_back() {
    let d = scratch("formats");
    let odt = d.join("a.odt");
    let (ok, _, err) = rso(&["convert", &repo_file(XREF), odt.to_str().unwrap()]);
    assert!(ok, "{err}");
    for fmt in ["txt", "html", "md"] {
        let out = d.join(format!("a.{fmt}"));
        let (ok, _, err) = rso(&["convert", odt.to_str().unwrap(), out.to_str().unwrap()]);
        assert!(ok, "{fmt}: {err}");
        let back = d.join(format!("back-{fmt}.odt"));
        let (ok, _, err) = rso(&["convert", out.to_str().unwrap(), back.to_str().unwrap()]);
        assert!(ok, "{fmt} back: {err}");
        let (ok, out, err) = rso(&["info", "--text", back.to_str().unwrap()]);
        assert!(ok, "{err}");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        let text = v["text"].as_str().unwrap();
        assert!(
            text.contains("Testdokument for direct cross-references:"),
            "{fmt}: {text}"
        );
        assert!(text.contains("CCC cross-reference bookmark"), "{fmt}: {text}");
    }
    let txt = std::fs::read_to_string(d.join("a.txt")).unwrap();
    assert!(
        txt.starts_with("Testdokument for direct cross-references:\nXXX\n"),
        "{txt}"
    );
}

#[test]
fn convert_to_with_outdir_names_the_file() {
    let d = scratch("outdir");
    let out = d.join("nested");
    let (ok, _, err) = rso(&[
        "convert",
        &repo_file(XREF),
        "--convert-to",
        "markdown",
        "--outdir",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert!(out.join("CheckCrossReferences.md").is_file());
}

#[test]
fn convert_refuses_unknown_formats_and_missing_files() {
    let d = scratch("errors");
    let (ok, _, err) = rso(&["convert", &repo_file(XREF), d.join("x.xyz").to_str().unwrap()]);
    assert!(!ok);
    assert!(err.contains("can't tell the format"), "{err}");
    let (ok, _, err) = rso(&[
        "convert",
        d.join("missing.odt").to_str().unwrap(),
        d.join("x.md").to_str().unwrap(),
    ]);
    assert!(!ok);
    assert!(err.contains("missing.odt"), "{err}");
}

#[test]
fn convert_to_pdf() {
    let d = scratch("pdf");
    let out = d.join("x.pdf");
    let (ok, _, err) = rso(&["convert", &repo_file(XREF), out.to_str().unwrap()]);
    assert!(ok, "{err}");
    let bytes = std::fs::read(&out).expect("writes the PDF");
    assert!(bytes.starts_with(b"%PDF-"));
    // PDF is written, never read.
    let (ok, _, err) = rso(&[
        "convert",
        out.to_str().unwrap(),
        d.join("y.odt").to_str().unwrap(),
    ]);
    assert!(!ok);
    assert!(err.contains("can't read it"), "{err}");
}

#[test]
fn render_writes_a_png_per_page() {
    let d = scratch("render");
    let (ok, out, err) = rso(&[
        "render",
        &repo_file(XREF),
        "--outdir",
        d.to_str().unwrap(),
        "--dpi",
        "20",
        "--page",
        "1",
    ]);
    assert!(ok, "{err}");
    let png = d.join("CheckCrossReferences-1.png");
    assert!(png.is_file(), "{out}");
    assert!(out.contains("CheckCrossReferences-1.png"), "{out}");
}

#[test]
fn mcp_needs_headless_in_phase_1() {
    let (ok, _, err) = rso(&["mcp"]);
    assert!(!ok);
    assert!(err.contains("--headless"), "{err}");
}

#[test]
fn lists_writer_commands_with_uno_names() {
    let (ok, out, _) = rso(&["commands"]);
    assert!(ok);
    let v: serde_json::Value = serde_json::from_str(&out).expect("JSON");
    assert!(
        v.as_array()
            .unwrap()
            .iter()
            .any(|c| c["id"] == "writer.format.bold" && c["uno"] == ".uno:Bold")
    );
}

#[test]
fn runs_a_writer_command_and_saves_the_result() {
    let d = scratch("writer-run");
    let out = d.join("hello.odt");
    let out = out.to_str().unwrap();
    let (ok, stdout, err) = rso(&[
        "run",
        "--cmd",
        ".uno:InsertText",
        "--params",
        r#"{"Text": "Hello from rso"}"#,
        "--out",
        out,
    ]);
    assert!(ok, "{err}");
    assert!(
        stdout.trim_start().starts_with('{') || stdout.trim() == "null",
        "{stdout}"
    );
    let (ok, info, err) = rso(&["info", out, "--text"]);
    assert!(ok, "{err}");
    assert!(info.contains("Hello from rso"), "{info}");

    // Edit it again in place and save as text.
    let txt = d.join("hello.txt");
    let (ok, _, err) = rso(&[
        "run",
        "--doc",
        out,
        "--cmd",
        "writer.edit.insert_text",
        "--params",
        r#"{"Text": ">> "}"#,
        "--out",
        txt.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert_eq!(
        std::fs::read_to_string(&txt).unwrap().trim_end(),
        ">> Hello from rso"
    );
}

#[test]
fn plays_a_recorded_macro() {
    let d = scratch("macro");
    let m = d.join("steps.json");
    std::fs::write(
        &m,
        r#"[
            {"command": ".uno:InsertText", "params": {"Text": "one"}},
            {"command": ".uno:InsertPara"},
            {"command": ".uno:InsertText", "params": {"Text": "two"}}
        ]"#,
    )
    .unwrap();
    let out = d.join("played.txt");
    let (ok, stdout, err) = rso(&[
        "run",
        "--macro",
        m.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert!(stdout.contains("\"steps\": 3"), "{stdout}");
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "one\ntwo\n");
}

#[test]
fn doc_and_out_are_for_writer_commands_only() {
    let (ok, _, err) = rso(&["run", "--cmd", "app.version", "--out", "/tmp/x.odt"]);
    assert!(!ok);
    assert!(err.contains("Writer commands"), "{err}");
}

const SORT: &str = "test/testgui/data/bvt/sort.ods";

#[test]
fn info_describes_a_spreadsheet() {
    let (ok, out, err) = rso(&["info", &repo_file(SORT)]);
    assert!(ok, "{err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["media_type"], "application/vnd.oasis.opendocument.spreadsheet");
    assert_eq!(v["sheets"][0]["name"], "Sheet1");
    assert_eq!(v["sheets"][0]["used_range"], "A1:E10");
    assert_eq!(v["counts"]["cells"], 46);
}

#[test]
fn converts_a_spreadsheet_to_csv_html_and_ods() {
    let d = scratch("sheets");
    let csv = d.join("sort.csv");
    let (ok, _, err) = rso(&["convert", &repo_file(SORT), csv.to_str().unwrap()]);
    assert!(ok, "{err}");
    // What AOO 4.1.17 writes with its default CSV options (comma, quote, UTF-8, as shown).
    let csv = std::fs::read_to_string(csv).unwrap();
    assert!(
        csv.starts_with("10,FALSE,IBM,Monday,$200.00\n0,TRUE,,Thursday,$0.00\n"),
        "{csv}"
    );

    let html = d.join("sort.html");
    assert!(rso(&["convert", &repo_file(SORT), html.to_str().unwrap()]).0);
    let html = std::fs::read_to_string(html).unwrap();
    assert!(
        html.contains("<h1>Sheet1</h1>") && html.contains("<td>OpenOffice</td>"),
        "{html}"
    );

    let ods = d.join("copy.ods");
    assert!(rso(&["convert", &repo_file(SORT), ods.to_str().unwrap()]).0);
    let (ok, out, err) = rso(&["info", ods.to_str().unwrap()]);
    assert!(ok, "{err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["counts"]["cells"], 46);
}
