//! Calc's half of `FileTypeTest` from `test/testgui/source/bvt/gui`: type into a new
//! spreadsheet, save it under a name, close it, open it again and find the text.

use std::path::{Path, PathBuf};

use rso_engine::sheet::{self, SheetFormat};
use rso_model_sheet::CellAddr;
use rso_odf::OdsDocument;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rso-bvt-sc-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("makes a scratch folder");
    dir
}

/// `FileTypeTest.saveNewSpreadsheet`: "@AOO" typed into A65536.
fn save_new_spreadsheet(file: &str) {
    let path = scratch(file).join(file);
    let a = CellAddr::parse("A65536").unwrap();
    let mut doc = OdsDocument::new();
    doc.sheet.sheets[0].cell_mut(a).set_string("@AOO");
    let fmt = SheetFormat::from_name(Path::new(file).extension().unwrap().to_str().unwrap()).unwrap();
    std::fs::write(&path, sheet::write(&doc, fmt, "").expect("saves")).unwrap();
    drop(doc);
    let doc = sheet::open(&path).expect("opens the saved file");
    let text = doc.sheet.sheets[0].cell(a).map(|c| c.text());
    assert_eq!(text.as_deref(), Some("@AOO"), "The typed text is saved!");
    let template = fmt == SheetFormat::Ots;
    assert_eq!(
        doc.package.media_type().unwrap().ends_with("-template"),
        template,
        "saved as {file}"
    );
}

#[test]
fn save_new_ods() {
    save_new_spreadsheet("helloworld_saveas.ods");
}

#[test]
fn save_new_ots() {
    save_new_spreadsheet("helloworld_saveas.ots");
}
