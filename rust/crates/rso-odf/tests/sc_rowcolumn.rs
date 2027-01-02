//! Ports of `test/testuno/source/fvt/uno/sc/rowcolumn`: merging, notes, inserting and deleting
//! rows and columns, and column widths and row heights through an ODS round trip.

mod sc_common;

use rso_model_sheet::{CellAddr, Range, Sheet};
use sc_common::*;

fn a(s: &str) -> CellAddr {
    CellAddr::parse(s).unwrap()
}

#[test]
fn cell_merge() {
    let mut s = Sheet::new("Sheet1");
    set_value(&mut s, a("A1"), 12.0);
    let r = Range::new(a("A1"), a("B1"));
    s.merge(r, true);
    assert!(s.is_merged(r), "A1:B1 is merged");
    s.merge(r, false);
    assert!(!s.is_merged(r), "A1:B1 is no longer merged");
}

#[test]
fn create_edit_delete_comments() {
    let mut s = Sheet::new("Sheet1");
    for row in 1..5 {
        set_value(&mut s, CellAddr::new(0, row), row as f64);
        s.cell_mut(CellAddr::new(0, row))
            .set_annotation("This is an annotation");
    }
    assert_eq!(s.annotations().len(), 4);
    // XSheetAnnotations::removeByIndex(1)
    let second = s.annotations()[1].0;
    s.cell_mut(second).annotation = None;
    assert_eq!(s.annotations().len(), 3);
}

#[test]
fn show_hide_comments() {
    let mut s = Sheet::new("Sheet1");
    let b2 = a("B2");
    s.cell_mut(b2).set_annotation("This is an annotation");
    s.cell_mut(b2).set_annotation_shown(true);
    assert!(s.cell(b2).unwrap().annotation_shown(), "note in B2 shows");
    s.cell_mut(b2).set_annotation_shown(false);
    assert!(!s.cell(b2).unwrap().annotation_shown(), "note in B2 is hidden");
}

/// A sheet with 1..7 down a column from row 2, as both row and column tests fill it.
fn seven(col: u32) -> Sheet {
    let mut s = Sheet::new("Sheet1");
    for row in 1..8 {
        set_value(&mut s, CellAddr::new(col, row), row as f64);
    }
    s
}

#[test]
fn insert_delete_rows() {
    let mut s = seven(0);
    assert!(s.insert_rows(2, 1));
    assert_eq!(number(&s, a("A3")), 0.0, "inserted row is empty");
    s.remove_rows(2, 2);
    assert_eq!((number(&s, a("A3")), number(&s, a("A4"))), (3.0, 4.0));
}

#[test]
fn insert_delete_columns() {
    let mut s = seven(1);
    assert!(s.insert_cols(0, 1));
    assert_eq!(number(&s, a("C2")), 1.0, "column B moved to C");
    s.remove_cols(0, 1);
    assert_eq!((number(&s, a("B3")), number(&s, a("B4"))), (2.0, 3.0));
}

/// A new book with a sheet "AddTest" inserted first, as the resize tests start.
fn add_test() -> rso_odf::OdsDocument {
    let mut d = new_book();
    d.sheet.insert_sheet("AddTest", 0).unwrap();
    d
}

#[test]
fn resize_column() {
    let mut d = add_test();
    let sheet = &mut d.sheet;
    assert!(
        sheet.sheet("AddTest").unwrap().column_visible(0),
        "visible by default"
    );
    sheet.set_column_width("AddTest", 0, 0, 6001).unwrap();
    let mut d = reload(&d);
    assert_eq!(d.sheet.column_width("AddTest", 0), Some(6001));
    assert!(d.sheet.sheet("AddTest").unwrap().column_visible(0));
    d.sheet
        .sheet_mut("AddTest")
        .unwrap()
        .set_columns_visible(0, 0, false);
    let d = reload(&d);
    assert!(
        !d.sheet.sheet("AddTest").unwrap().column_visible(0),
        "column A is hidden"
    );
    assert_eq!(
        d.sheet.column_width("AddTest", 0),
        Some(6001),
        "width kept while hidden"
    );
}

/// The Java test saves this one as .xls only; these are the same steps through ODS.
#[test]
fn resize_row_ods() {
    let mut d = add_test();
    assert!(
        d.sheet.sheet("AddTest").unwrap().row_visible(0),
        "visible by default"
    );
    d.sheet.set_row_height("AddTest", 0, 0, 5001).unwrap();
    let mut d = reload(&d);
    assert_eq!(d.sheet.row_height("AddTest", 0), Some(5001));
    assert!(d.sheet.sheet("AddTest").unwrap().row_visible(0));
    d.sheet
        .sheet_mut("AddTest")
        .unwrap()
        .set_rows_visible(0, 0, false);
    let d = reload(&d);
    assert_eq!(
        d.sheet.row_height("AddTest", 0),
        Some(5001),
        "height kept while hidden"
    );
    assert!(
        !d.sheet.sheet("AddTest").unwrap().row_visible(0),
        "row 1 is hidden"
    );
}
