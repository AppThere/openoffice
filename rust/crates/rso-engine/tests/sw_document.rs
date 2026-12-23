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
