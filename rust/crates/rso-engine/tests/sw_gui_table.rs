//! Ports of `test/testgui/source/fvt/gui/sw/table/TableGeneral.java`. The GUI tests drive
//! Writer with keys and dialogs and look at whether the table toolbar shows; here the same
//! steps go through the session's commands, by their `.uno:` names where AOO's GUI used one,
//! and "the table toolbar shows" is "the cursor is in a table".

use rso_engine::session::Session;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, params: Value) -> Value {
    s.run(name, &params).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Every TableGeneral test starts with a new text document and Table > Insert Table's
/// defaults, two columns and two rows, with the cursor in the first cell.
fn with_table(cols: u64, rows: u64) -> Session {
    let mut s = Session::new_text_document();
    run(
        &mut s,
        ".uno:InsertTable",
        json!({ "Columns": cols, "Rows": rows }),
    );
    assert_eq!(s.table_cell().as_deref(), Some("Table1:A1"));
    s
}

/// Presses a key `n` times and checks the cursor is still in the table after each press.
fn press_in_table(s: &mut Session, key: &str, n: usize) {
    for i in 0..n {
        run(s, key, json!({}));
        assert!(s.in_table(), "{key} number {} left the table", i + 1);
    }
}

#[test]
fn table_size() {
    let mut s = with_table(3, 4);
    press_in_table(&mut s, ".uno:GoDown", 3);
    run(&mut s, ".uno:GoDown", json!({}));
    assert!(!s.in_table());
}

#[test]
fn table_border() {
    // Choosing "no borders" in the dialog's arrangement box.
    let mut s = with_table(2, 2);
    let none = json!({ "Color": 0, "InnerLineWidth": 0, "OuterLineWidth": 0, "LineDistance": 0 });
    run(&mut s, ".uno:TableDialog", json!({ "BorderLine": none }));
    let shown = run(&mut s, ".uno:TableDialog", json!({}));
    assert_eq!(shown["BorderLine"]["OuterLineWidth"], 0);
}

#[test]
fn table_border_line_style() {
    let mut s = with_table(2, 2);
    const MAGENTA: i64 = 0x800080;
    // Style 8 of the line style box: a double line, 2.60 pt across.
    let line = json!({ "Color": MAGENTA, "OuterLineWidth": 2, "InnerLineWidth": 2, "LineDistance": 88 });
    run(
        &mut s,
        ".uno:TableDialog",
        json!({
            "BorderLine": line,
            "Distance": 1270,
            "Shadow": { "Location": 4, "ShadowWidth": 5080, "Color": MAGENTA },
        }),
    );
    let shown = run(&mut s, ".uno:TableDialog", json!({}));
    let l = &shown["BorderLine"];
    assert_eq!(l["Color"], MAGENTA);
    let width = l["OuterLineWidth"].as_i64().unwrap()
        + l["InnerLineWidth"].as_i64().unwrap()
        + l["LineDistance"].as_i64().unwrap();
    // 2.60 pt is 92/100 mm; Writer keeps lines in twips, so allow a twip either way.
    assert!((width - 92).abs() <= 2, "line is {width}/100 mm across");
    for side in ["LeftDistance", "RightDistance", "TopDistance", "BottomDistance"] {
        assert_eq!(inches(&shown[side]), "0.50", "{side}");
    }
    // A 2" shadow goes in at the dialog's largest, 1.97".
    assert_eq!(inches(&shown["ShadowFormat"]["ShadowWidth"]), "1.97");
    assert_eq!(shown["ShadowFormat"]["Color"], MAGENTA);
    assert_eq!(shown["SynchronizeDistances"], true);

    // Each side on its own.
    run(
        &mut s,
        ".uno:TableDialog",
        json!({ "LeftDistance": 1270, "RightDistance": 2032, "TopDistance": 2540, "BottomDistance": 5080 }),
    );
    let shown = run(&mut s, ".uno:TableDialog", json!({}));
    assert_eq!(inches(&shown["LeftDistance"]), "0.50");
    assert_eq!(inches(&shown["RightDistance"]), "0.80");
    assert_eq!(inches(&shown["TopDistance"]), "1.00");
    assert_eq!(inches(&shown["BottomDistance"]), "1.97");
    assert_eq!(shown["SynchronizeDistances"], false);
    assert!(s.in_table());
}

/// A length in 1/100 mm as the dialog shows it in inches.
fn inches(v: &Value) -> String {
    format!("{:.2}", v.as_f64().unwrap() / 2540.0)
}

#[test]
fn table_row_height() {
    let mut s = with_table(2, 2);
    run(&mut s, ".uno:SetRowHeight", json!({ "Height": 1270 }));
    let shown = run(&mut s, ".uno:SetRowHeight", json!({}));
    assert_eq!(inches(&shown["Height"]), "0.50");
}

/// Select Row (or Column), copy, go below the table, start a new paragraph and paste: the
/// copied cells come in as a table of their own, so going up lands in a table.
fn copy_and_paste_cells(select: &str) {
    let mut s = with_table(2, 2);
    run(&mut s, select, json!({}));
    run(&mut s, ".uno:Copy", json!({}));
    run(&mut s, ".uno:GoDown", json!({}));
    run(&mut s, ".uno:GoDown", json!({}));
    assert!(!s.in_table());
    run(&mut s, ".uno:InsertPara", json!({}));
    run(&mut s, ".uno:Paste", json!({}));
    run(&mut s, ".uno:GoUp", json!({}));
    assert!(s.in_table());
    assert_eq!(rso_model_text::edit::tables(s.text()).len(), 2);
}

#[test]
fn table_select_row() {
    copy_and_paste_cells(".uno:EntireRow");
}

#[test]
fn table_column_select() {
    copy_and_paste_cells(".uno:EntireColumn");
}

#[test]
fn table_insert_row() {
    let mut s = with_table(2, 2);
    run(&mut s, ".uno:InsertRowDialog", json!({ "Count": 3 }));
    press_in_table(&mut s, ".uno:GoDown", 4);
    run(&mut s, ".uno:GoDown", json!({}));
    assert!(!s.in_table());
}

#[test]
fn table_row_delete() {
    let mut s = with_table(2, 2);
    run(&mut s, ".uno:DeleteRows", json!({}));
    assert!(s.in_table());
    run(&mut s, ".uno:GoDown", json!({}));
    assert!(!s.in_table());
}

#[test]
fn table_column_width() {
    let mut s = with_table(2, 2);
    run(&mut s, ".uno:SetColumnWidth", json!({ "Width": 5080 }));
    let shown = run(&mut s, ".uno:SetColumnWidth", json!({}));
    assert_eq!(inches(&shown["Width"]), "2.00");
}

#[test]
fn table_column_insert() {
    let mut s = with_table(2, 2);
    run(&mut s, ".uno:InsertColumnDialog", json!({ "Count": 3 }));
    press_in_table(&mut s, ".uno:GoRight", 9);
    run(&mut s, ".uno:GoRight", json!({}));
    assert!(!s.in_table());
}

#[test]
fn table_column_delete() {
    let mut s = with_table(2, 2);
    run(&mut s, ".uno:DeleteColumns", json!({}));
    // One column of two cells is left.
    press_in_table(&mut s, ".uno:GoRight", 1);
    run(&mut s, ".uno:GoRight", json!({}));
    assert!(!s.in_table());
}

#[test]
fn table_cell_split() {
    let mut s = with_table(2, 2);
    // A1 into two cells, one above the other, then the top one into two side by side.
    run(
        &mut s,
        ".uno:SplitCell",
        json!({ "Amount": 2, "Horizontal": true }),
    );
    run(
        &mut s,
        ".uno:SplitCell",
        json!({ "Amount": 2, "Horizontal": false }),
    );
    // Six cells: five Right presses stay in the table, the sixth leaves it.
    press_in_table(&mut s, ".uno:GoRight", 5);
    run(&mut s, ".uno:GoRight", json!({}));
    assert!(!s.in_table());
}

#[test]
fn convert_table_to_text() {
    let mut s = with_table(2, 2);
    for (i, t) in ["1", "2", "3", "4"].iter().enumerate() {
        if i > 0 {
            run(&mut s, ".uno:GoRight", json!({}));
        }
        run(&mut s, ".uno:InsertText", json!({ "Text": t }));
    }
    run(&mut s, ".uno:ConvertTableToText", json!({}));
    run(&mut s, ".uno:SelectAll", json!({}));
    let copied = run(&mut s, ".uno:Copy", json!({}));
    assert_eq!(copied["text"], "1\t2\n3\t4\n");
}
