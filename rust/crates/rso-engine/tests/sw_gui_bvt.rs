//! Writer's build verification tests from `test/testgui/source/bvt/gui`, run through the
//! session's commands: `BasicFunctionTest` (find and replace, PDF export, a table in a new
//! document) and `FileTypeTest` (typing in a new document, saving it and opening it again).

use std::path::{Path, PathBuf};

use rso_engine::session::Session;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, params: Value) -> Value {
    s.run(name, &params).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/testgui/data")
        .join(name)
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rso-bvt-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("makes a scratch folder");
    dir
}

/// The test harness's `copyAll()`: Select All, Copy, and what the clipboard holds.
fn copy_all(s: &mut Session) -> String {
    run(s, ".uno:SelectAll", json!({}));
    run(s, ".uno:Copy", json!({}))["text"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

fn search(s: &mut Session, command: i64, find: &str, replace: &str) -> Value {
    run(
        s,
        ".uno:ExecuteSearch",
        json!({
            "SearchItem.SearchString": find,
            "SearchItem.ReplaceString": replace,
            "SearchItem.Command": command,
        }),
    )
}

#[test]
fn find() {
    let mut s = Session::open(&data("bvt/find.odt"), None).expect("opens find.odt");
    search(&mut s, 0, "OpenOffice", "");
    assert_eq!(run(&mut s, ".uno:Copy", json!({}))["text"], "OpenOffice");
    search(&mut s, 1, "OpenOffice", "");
    assert_eq!(
        run(&mut s, ".uno:Copy", json!({}))["text"],
        "OpenOfficeOpenOfficeOpenOffice"
    );
    let r = search(&mut s, 3, "OpenOffice", "Awesome OpenOffice");
    assert_eq!(r["replaced"], 3, "Search key replaced 3 times.");
    assert_eq!(
        copy_all(&mut s),
        "Apache Awesome OpenOffice is comprised of six personal productivity applications: a word processor (and its web-authoring component), spreadsheet, presentation graphics, drawing, equation editor, and database. Awesome OpenOffice is released on Windows, Solaris, Linux and Macintosh operation systems, with more communities joining, including a mature FreeBSD port. Awesome OpenOffice is localized, supporting over 110 languages worldwide. "
    );
}

#[test]
fn export_as_pdf() {
    let dir = scratch("pdf");
    let mut s = Session::open(&data("bvt/pdf.odt"), None).expect("opens pdf.odt");
    let one = dir.join("1.pdf");
    let two = dir.join("2.pdf");
    run(
        &mut s,
        ".uno:ExportToPDF",
        json!({ "URL": one.to_str().unwrap() }),
    );
    assert_eq!(&std::fs::read(&one).unwrap()[..4], b"%PDF", "PDF is exported?");
    let url = format!("file://{}", two.display());
    run(&mut s, ".uno:ExportDirectToPDF", json!({ "URL": url }));
    assert_eq!(
        &std::fs::read(&two).unwrap()[..4],
        b"%PDF",
        "PDF is exported directly?"
    );
    // Exporting is not saving: the document keeps its own file.
    assert!(s.path().unwrap().ends_with("pdf.odt"));
}

#[test]
fn insert_table_in_document() {
    let mut s = Session::new_text_document();
    run(&mut s, ".uno:InsertTable", json!({}));
    run(&mut s, ".uno:InsertText", json!({ "Text": "3" }));
    assert!(s.in_table(), "Table Toolbar appears");
}

/// `FileTypeTest.saveNewDocument`: type into a new document, colour it in the character
/// dialog, save it under a name, close it, open it again and find the text.
fn save_new_document(file: &str) {
    let dir = scratch(file);
    let path = dir.join(file);
    let mut s = Session::new_text_document();
    run(&mut s, ".uno:InsertText", json!({ "Text": "@AOO" }));
    assert_eq!(copy_all(&mut s), "@AOO", "The typed text into writer");
    // Effects page, font colour number 6 of the palette.
    run(
        &mut s,
        ".uno:FontDialog",
        json!({ "Properties": { "CharColor": 0x008000 } }),
    );
    run(&mut s, ".uno:SaveAs", json!({ "URL": path.to_str().unwrap() }));
    assert!(!s.is_modified());
    drop(s);
    let mut s = Session::open(&path, None).expect("opens the saved file");
    assert_eq!(copy_all(&mut s), "@AOO", "The typed text into writer is saved!");
}

#[test]
fn save_new_odt() {
    save_new_document("helloworld_saveas.odt");
}

#[test]
fn save_new_ott() {
    save_new_document("helloworld_saveas.ott");
}

#[test]
fn save_new_txt() {
    save_new_document("helloworld_saveas.txt");
}
