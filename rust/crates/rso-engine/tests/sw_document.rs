//! Ports of `test/testuno/source/fvt/uno/sw/DocumentTest.java`, and checks of `rso render`.

use std::path::{Path, PathBuf};

use rso_engine::document;

fn sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../test/testuno/data/uno/sw/DocumentTest.odt")
}

/// A fresh folder of the test's own under the system's temporary folder.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rso-engine-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("makes a scratch folder");
    dir
}

/// `DocumentTest.testExportAsPDF`: the sample exports as a PDF file. We also check that the file
/// is a PDF with the sample's pages in it.
#[test]
fn export_as_pdf() {
    let dir = scratch("pdf");
    let doc = document::open(&sample(), None).expect("opens the sample");
    let out = dir.join("DocumentTest.odt.pdf");
    let fmt = document::save(&doc, &out, None).expect("exports");
    assert_eq!(fmt, document::Format::Pdf);
    assert!(out.exists(), "Export document as PDF.");
    let bytes = std::fs::read(&out).expect("reads the PDF");
    assert!(bytes.starts_with(b"%PDF-"), "the file is a PDF");
    assert!(!document::lay_out(&doc).pages.is_empty(), "the sample has pages");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `rso render` writes one PNG for each page asked for, named after the page.
#[test]
fn render_pages_as_png() {
    let dir = scratch("png");
    let doc = document::open(&sample(), None).expect("opens the sample");
    let written = document::render(&doc, &dir, "DocumentTest", 30.0, &[1]).expect("renders");
    assert_eq!(written, vec![dir.join("DocumentTest-1.png")]);
    let png = std::fs::read(&written[0]).expect("reads the PNG");
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "the file is a PNG");
    let _ = std::fs::remove_dir_all(&dir);
}

// --- DocumentTest through the editing session ---

use rso_engine::session::Session;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, params: Value) -> Value {
    s.run(name, &params).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The paragraph style where `XTextCursor.gotoEnd` lands.
fn style_at_end(s: &mut Session) -> String {
    run(s, ".uno:GoToEndOfDoc", json!({}));
    let v = run(s, "writer.format.get", json!({ "Names": ["ParaStyleName"] }));
    v["ParaStyleName"].as_str().unwrap_or_default().to_string()
}

/// A working copy of the sample, as the Java test makes in its setUp.
fn working_copy(name: &str, ext: &str) -> PathBuf {
    let dir = scratch(name);
    let to = dir.join(format!("DocumentTest.{ext}"));
    std::fs::copy(sample().with_extension(ext), &to).expect("copies the sample");
    to
}

#[test]
fn new_and_close_document() {
    let s = Session::new_text_document();
    assert!(
        s.title().starts_with("Untitled"),
        "New Document title start with \"Untitled\""
    );
    assert!(s.path().is_none());
    drop(s);
}

#[test]
fn new_document_from_template() {
    let template = working_copy("from-template", "ott");
    let mut s = Session::from_template(&template).expect("makes a document from the template");
    assert_eq!(
        style_at_end(&mut s),
        "Heading 1",
        "heading style in template is remained"
    );
    assert!(s.title().starts_with("Untitled"), "title start with \"Untitled\"");
    assert!(
        s.path().is_none(),
        "a document made from a template has no file yet"
    );
}

#[test]
fn save_document() {
    let path = working_copy("save", "odt");
    let mut s = Session::open(&path, None).expect("opens the copy");
    run(&mut s, ".uno:SelectAll", json!({}));
    run(
        &mut s,
        ".uno:StyleApply",
        json!({ "Style": "Heading 1", "FamilyName": "ParagraphStyles" }),
    );
    run(&mut s, ".uno:Save", json!({}));
    drop(s);
    let mut s = Session::open(&path, None).expect("opens it again");
    assert_eq!(
        style_at_end(&mut s),
        "Heading 1",
        "Modify plain text to heading 1 style."
    );
}

#[test]
fn save_as_template() {
    let path = working_copy("save-as-template", "odt");
    let mut s = Session::open(&path, None).expect("opens the copy");
    run(&mut s, ".uno:SelectAll", json!({}));
    run(&mut s, ".uno:StyleApply", json!({ "Style": "Heading 1" }));
    run(&mut s, ".uno:Save", json!({}));
    let ott = path.with_extension("odt.ott");
    s.save_copy(&ott, Some("ott")).expect("stores a template");
    assert!(ott.exists(), "Export document as ott.");
    // A copy is not a Save As: the session still works on the .odt.
    assert_eq!(s.path(), Some(path.as_path()));
    // And the copy really is a template.
    let bytes = std::fs::read(&ott).unwrap();
    let media = b"application/vnd.oasis.opendocument.text-template";
    assert!(
        bytes.windows(media.len()).any(|w| w == media),
        "names a template media type"
    );
    let mut t = Session::from_template(&ott).expect("opens the template");
    assert_eq!(style_at_end(&mut t), "Heading 1");
}
