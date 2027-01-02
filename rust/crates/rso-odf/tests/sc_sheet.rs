//! Ports of `test/testuno/source/fvt/uno/sc/sheet/SheetBasicTest`: inserting, renaming,
//! deleting, copying, moving, hiding and colouring sheets, through an ODS round trip. Three
//! of the Java tests save as `.xls` only; their ports take the same steps through ODS.

mod sc_common;

use rso_model_sheet::{CellAddr, Sheet};
use sc_common::*;

const VALUES: [[&str; 6]; 3] = [
    ["", "Jan", "Feb", "Mar", "Apr", "Mai"],
    ["Profit", "12.3", "43.2", "5.1", "76", "56.8"],
    ["Rival in business", "12.2", "12.6", "17.7", "20.4", "100"],
];

/// `SCUtil.setTextToCellRange`: each text typed into its cell, so numbers become numbers.
fn type_values(s: &mut Sheet) {
    for (r, row) in VALUES.iter().enumerate() {
        for (c, t) in row.iter().enumerate() {
            let a = CellAddr::new(c as u32, r as u32);
            match t.parse::<f64>() {
                Ok(v) => s.cell_mut(a).set_number(v, t),
                Err(_) if t.is_empty() => {}
                Err(_) => s.cell_mut(a).set_string(t),
            }
        }
    }
}

/// `SCUtil.getTextFromCellRange` over A1:F3.
fn read_values(s: &Sheet) -> Vec<Vec<String>> {
    (0..3)
        .map(|r| {
            (0..6)
                .map(|c| s.cell(CellAddr::new(c, r)).map(|c| c.text()).unwrap_or_default())
                .collect()
        })
        .collect()
}

fn expected() -> Vec<Vec<String>> {
    VALUES
        .iter()
        .map(|r| r.iter().map(|t| t.to_string()).collect())
        .collect()
}

fn name_at(d: &rso_odf::OdsDocument, i: usize) -> &str {
    &d.sheet.sheets[i].name
}

#[test]
fn insert_rename_delete_sheet() {
    let mut d = new_book();
    d.sheet.insert_sheet("aa", 1).unwrap();
    assert_eq!(name_at(&d, 1), "aa");
    d.sheet.rename_sheet("aa", "SpeadsheetAfterChange").unwrap();
    let mut d = reload(&d);
    assert_eq!(name_at(&d, 1), "SpeadsheetAfterChange");
    d.sheet.remove_sheet("SpeadsheetAfterChange").unwrap();
    assert!(d.sheet.sheet("SpeadsheetAfterChange").is_none());
}

#[test]
fn copy_sheet_ods() {
    let mut d = new_book();
    d.sheet.rename_sheet("Sheet1", "sourcesheet").unwrap();
    type_values(d.sheet.sheet_mut("sourcesheet").unwrap());
    d.sheet.copy_sheet("sourcesheet", "copysheet", 2).unwrap();
    let d = reload(&d);
    assert_eq!(name_at(&d, 2), "copysheet");
    assert_eq!(read_values(&d.sheet.sheets[2]), expected());
}

#[test]
fn move_sheet_ods() {
    let mut d = new_book();
    d.sheet.rename_sheet("Sheet1", "sourcesheet").unwrap();
    type_values(d.sheet.sheet_mut("sourcesheet").unwrap());
    let second = name_at(&d, 1).to_string();
    // XSpreadsheets::moveByName(name, 2) puts it before the sheet now at 2.
    d.sheet.move_sheet("sourcesheet", 2).unwrap();
    let d = reload(&d);
    assert_eq!(name_at(&d, 0), second);
    assert_eq!(name_at(&d, 1), "sourcesheet");
    assert_eq!(read_values(&d.sheet.sheets[1]), expected());
}

#[test]
fn hide_show_sheet_ods() {
    let mut d = new_book();
    d.sheet.insert_sheet("hide sheet", 1).unwrap();
    assert_eq!(name_at(&d, 1), "hide sheet");
    d.sheet.set_sheet_visible("hide sheet", false).unwrap();
    let mut d = reload(&d);
    assert_eq!(d.sheet.sheet_visible("hide sheet"), Some(false));
    d.sheet.set_sheet_visible("hide sheet", true).unwrap();
    let d = reload(&d);
    assert_eq!(d.sheet.sheet_visible("hide sheet"), Some(true));
}

#[test]
fn sheet_color() {
    let mut d = new_book();
    d.sheet.set_tab_color("Sheet1", 111).unwrap();
    d.sheet.copy_sheet("Sheet1", "newsheet", 3).unwrap();
    let d = reload(&d);
    assert_eq!(d.sheet.tab_color(name_at(&d, 0)), Some(111));
    assert_eq!(d.sheet.tab_color(name_at(&d, 3)), Some(111));
}
