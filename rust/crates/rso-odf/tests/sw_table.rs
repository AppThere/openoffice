//! Ports of `test/testuno/source/fvt/uno/sw/table`: tables inserted through the API, their
//! rows, columns, cells and table properties, saved as ODT and read back.

mod common;

use common::*;
use rso_model_core::Value;
use rso_odf::text::OdtDocument;

// com.sun.star.text.HoriOrientation
const NONE: i64 = 0;
const RIGHT: i64 = 1;
const CENTER: i64 = 2;
const LEFT: i64 = 3;
const FULL: i64 = 6;
const LEFT_AND_WIDTH: i64 = 7;

/// A new, empty document with one `rows` × `columns` table, as the tests make with
/// `createInstance("com.sun.star.text.TextTable")`, `initialize` and `insertTextContent`.
fn with_table(rows: usize, columns: usize) -> OdtDocument {
    let mut d = new_doc("");
    let c = d.text.create_cursor();
    d.text.insert_table(&c, rows, columns).unwrap();
    d
}

/// A document with `n` tables of Writer's default 2 × 2 size (a table inserted without
/// `initialize`).
fn with_tables(n: usize) -> OdtDocument {
    let mut d = new_doc("");
    for _ in 0..n {
        let mut c = d.text.create_cursor();
        c.goto_end(&d.text, false);
        d.text.insert_table(&c, 2, 2).unwrap();
    }
    d
}

fn set_table(d: &mut OdtDocument, t: usize, props: &[(&str, Value)]) {
    for (k, v) in props {
        d.text
            .set_table_property(t, k, v)
            .unwrap_or_else(|e| panic!("{k}: {e}"));
    }
}

fn table(d: &OdtDocument, t: usize, name: &str) -> Value {
    d.text
        .table_property(t, name)
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn rec(fields: &[(&str, Value)]) -> Value {
    Value::Struct(
        fields
            .iter()
            .map(|(k, v)| ((*k).to_string(), v.clone()))
            .collect(),
    )
}

fn field(v: &Value, name: &str) -> Value {
    v.field(name)
        .cloned()
        .unwrap_or_else(|| panic!("no {name} in {v:?}"))
}

#[test]
fn create_table() {
    let d = reload(&with_table(5, 4));
    assert_eq!(d.text.table_rows(0), 5);
    assert_eq!(d.text.table_columns(0), 4);
}

#[test]
fn insert_and_delete_rows_and_columns() {
    let mut d = with_table(5, 4);
    assert_eq!(d.text.table_rows(0), 5);
    assert_eq!(d.text.table_columns(0), 4);
    d.text.insert_rows(0, 0, 2).unwrap();
    assert_eq!(d.text.table_rows(0), 7);
    d.text.insert_columns(0, 3, 4).unwrap();
    assert_eq!(d.text.table_columns(0), 8);
    d.text.remove_rows(0, 0, 3).unwrap();
    assert_eq!(d.text.table_rows(0), 4);
    d.text.remove_columns(0, 3, 2).unwrap();
    assert_eq!(d.text.table_columns(0), 6);
    // And it still saves as a table of that shape.
    let d = reload(&d);
    assert_eq!(d.text.table_rows(0), 4);
    assert_eq!(d.text.table_columns(0), 6);
}

#[test]
fn set_row_height() {
    let mut d = with_tables(1);
    d.text
        .set_row_property(0, 0, "IsAutoHeight", &Value::Bool(false))
        .unwrap();
    d.text.set_row_property(0, 0, "Height", &int(5001)).unwrap();
    let d = reload(&d);
    assert_eq!(d.text.row_property(0, 0, "Height").unwrap(), int(5001));
    assert_eq!(
        d.text.row_property(0, 0, "IsAutoHeight").unwrap(),
        Value::Bool(false)
    );
}

#[test]
fn set_table_back_color() {
    let mut d = with_tables(1);
    set_table(&mut d, 0, &[("BackColor", int(0x00FF00))]);
    let d = reload(&d);
    assert_eq!(table(&d, 0, "BackColor"), int(0x00FF00));
}

#[test]
fn set_table_back_graphic() {
    // The test's picture: a file URL, which the saved document links to.
    let url = "file:///testdata/uno/sw/Desert.jpg";
    let filter = "draw_jpg_Export";
    // com.sun.star.style.GraphicLocation
    let places = [7, 4, 1, 8, 5, 2, 0, 9, 6, 3, 10];
    let mut d = with_tables(places.len());
    for (t, place) in places.iter().enumerate() {
        set_table(
            &mut d,
            t,
            &[
                ("BackGraphicURL", s(url)),
                ("BackGraphicFilter", s(filter)),
                ("BackGraphicLocation", int(*place)),
            ],
        );
    }
    let d = reload(&d);
    for (t, place) in places.iter().enumerate() {
        assert_eq!(table(&d, t, "BackGraphicLocation"), int(*place), "table {t}");
        if *place != 0 {
            assert_eq!(table(&d, t, "BackGraphicFilter"), s(filter), "table {t}");
            assert_eq!(table(&d, t, "BackGraphicURL"), s(url), "table {t}");
        }
    }
}

fn line(color: i64, inner: i64, outer: i64, distance: i64) -> Value {
    rec(&[
        ("Color", int(color)),
        ("InnerLineWidth", int(inner)),
        ("OuterLineWidth", int(outer)),
        ("LineDistance", int(distance)),
    ])
}

#[test]
fn set_table_border() {
    let mut d = with_tables(1);
    let border = rec(&[
        ("TopLine", line(0xFF0000, 101, 19, 100)),
        ("IsTopLineValid", yes()),
        ("BottomLine", line(0xFFFF00, 101, 19, 101)),
        ("IsBottomLineValid", yes()),
        ("LeftLine", line(0x00FF00, 150, 19, 101)),
        ("IsLeftLineValid", yes()),
        ("RightLine", line(0x00FF00, 150, 19, 101)),
        ("IsRightLineValid", yes()),
        ("HorizontalLine", line(0x00FF00, 150, 19, 101)),
        ("IsHorizontalLineValid", yes()),
        ("VerticalLine", line(0x00FF00, 150, 19, 101)),
        ("IsVerticalLineValid", yes()),
    ]);
    set_table(&mut d, 0, &[("TableBorder", border)]);
    let d = reload(&d);
    let got = table(&d, 0, "TableBorder");
    let check = |name: &str, want: Value| {
        let l = field(&got, name);
        for f in ["Color", "InnerLineWidth", "OuterLineWidth", "LineDistance"] {
            assert_eq!(field(&l, f), field(&want, f), "{name}.{f}");
        }
    };
    // Writer keeps lines in twips: a distance of 100 comes back as 101.
    check("TopLine", line(0xFF0000, 101, 19, 101));
    check("BottomLine", line(0xFFFF00, 101, 19, 101));
    check("LeftLine", line(0x00FF00, 150, 19, 101));
    check("RightLine", line(0x00FF00, 150, 19, 101));
    check("HorizontalLine", line(0x00FF00, 150, 19, 101));
    check("VerticalLine", line(0x00FF00, 150, 19, 101));
}

#[test]
fn set_table_repeat_heading() {
    let mut d = with_tables(1);
    set_table(
        &mut d,
        0,
        &[("RepeatHeadline", yes()), ("HeaderRowCount", int(1))],
    );
    let d = reload(&d);
    assert_eq!(table(&d, 0, "HeaderRowCount"), int(1));
    assert_eq!(table(&d, 0, "RepeatHeadline"), yes());
    assert_eq!(d.text.table_rows(0), 2);
}

#[test]
fn set_table_shadow() {
    // com.sun.star.table.ShadowLocation
    let places = [4, 3, 0, 1, 2];
    let mut d = with_tables(places.len());
    for (t, place) in places.iter().enumerate() {
        let shadow = rec(&[
            ("Location", int(*place)),
            ("ShadowWidth", int(100)),
            ("Color", int(0xFF00FF)),
            ("IsTransparent", Value::Bool(false)),
        ]);
        set_table(&mut d, t, &[("ShadowFormat", shadow)]);
    }
    let d = reload(&d);
    for (t, place) in places.iter().enumerate() {
        let got = table(&d, t, "ShadowFormat");
        assert_eq!(field(&got, "Location"), int(*place), "table {t}");
        if *place != 0 {
            assert_eq!(field(&got, "ShadowWidth"), int(100), "table {t}");
            assert_eq!(field(&got, "Color"), int(0xFF00FF), "table {t}");
        }
    }
}

#[test]
fn set_table_alignment_and_margin_to_page() {
    let mut d = with_tables(6);
    set_table(
        &mut d,
        0,
        &[
            ("HoriOrient", int(FULL)),
            ("LeftMargin", int(2591)),
            ("RightMargin", int(3000)),
            ("TopMargin", int(2000)),
            ("BottomMargin", int(2000)),
        ],
    );
    set_table(
        &mut d,
        1,
        &[
            ("HoriOrient", int(NONE)),
            ("LeftMargin", int(2591)),
            ("RightMargin", int(3000)),
            ("TopMargin", int(2000)),
            ("BottomMargin", int(2000)),
        ],
    );
    set_table(
        &mut d,
        2,
        &[
            ("HoriOrient", int(CENTER)),
            ("LeftMargin", int(2000)),
            ("RightMargin", int(3000)),
            ("TopMargin", int(2000)),
            ("BottomMargin", int(2000)),
        ],
    );
    set_table(
        &mut d,
        3,
        &[
            ("HoriOrient", int(LEFT)),
            ("KeepTogether", yes()),
            ("RightMargin", int(2000)),
            ("TopMargin", int(2000)),
            ("BottomMargin", int(2000)),
        ],
    );
    set_table(
        &mut d,
        4,
        &[
            ("HoriOrient", int(LEFT_AND_WIDTH)),
            ("TopMargin", int(2000)),
            ("BottomMargin", int(2000)),
        ],
    );
    set_table(
        &mut d,
        5,
        &[
            ("HoriOrient", int(RIGHT)),
            ("TopMargin", int(2000)),
            ("BottomMargin", int(2000)),
        ],
    );
    let d = reload(&d);
    assert_eq!(table(&d, 0, "HoriOrient"), int(FULL));
    assert_eq!(table(&d, 0, "LeftMargin"), int(0));
    assert_eq!(table(&d, 0, "RightMargin"), int(0));
    assert_eq!(table(&d, 0, "TopMargin"), int(2000));
    assert_eq!(table(&d, 0, "BottomMargin"), int(2000));
    assert_eq!(table(&d, 1, "HoriOrient"), int(NONE));
    assert_eq!(table(&d, 1, "LeftMargin"), int(2591));
    assert_eq!(table(&d, 1, "RightMargin"), int(3000));
    assert_eq!(table(&d, 1, "TopMargin"), int(2000));
    assert_eq!(table(&d, 1, "BottomMargin"), int(2000));
    assert_eq!(table(&d, 2, "HoriOrient"), int(CENTER));
    assert_eq!(table(&d, 2, "TopMargin"), int(2000));
    assert_eq!(table(&d, 2, "BottomMargin"), int(2000));
    assert_eq!(table(&d, 3, "HoriOrient"), int(LEFT));
    assert_eq!(table(&d, 3, "KeepTogether"), yes());
    assert_eq!(table(&d, 3, "TopMargin"), int(2000));
    assert_eq!(table(&d, 3, "BottomMargin"), int(2000));
    assert_eq!(table(&d, 4, "HoriOrient"), int(LEFT));
    assert_eq!(table(&d, 4, "TopMargin"), int(2000));
    assert_eq!(table(&d, 4, "BottomMargin"), int(2000));
    assert_eq!(table(&d, 5, "HoriOrient"), int(RIGHT));
    assert_eq!(table(&d, 5, "TopMargin"), int(2000));
    assert_eq!(table(&d, 5, "BottomMargin"), int(2000));
}

#[test]
fn table_border_spacing_to_content() {
    let mut d = with_tables(1);
    let cells = d.text.cell_names(0);
    for cell in &cells {
        for side in [
            "LeftBorderDistance",
            "RightBorderDistance",
            "TopBorderDistance",
            "BottomBorderDistance",
        ] {
            d.text.set_cell_property(0, cell, side, &int(499)).unwrap();
        }
    }
    let d = reload(&d);
    for cell in &cells {
        for side in [
            "LeftBorderDistance",
            "RightBorderDistance",
            "TopBorderDistance",
            "BottomBorderDistance",
        ] {
            assert_eq!(
                d.text.cell_property(0, cell, side).unwrap(),
                int(499),
                "{cell} {side}"
            );
        }
    }
}

#[test]
fn table_insert_page_break_first_page() {
    // com.sun.star.style.BreakType PAGE_BEFORE
    let mut d = with_tables(1);
    set_table(
        &mut d,
        0,
        &[
            ("BreakType", int(4)),
            ("PageDescName", s("First Page")),
            ("PageNumberOffset", int(3)),
        ],
    );
    let d = reload(&d);
    assert_eq!(table(&d, 0, "BreakType"), int(4));
    assert_eq!(table(&d, 0, "PageDescName"), s("First Page"));
    assert_eq!(table(&d, 0, "PageNumberOffset"), int(3));
}

/// Sets `VertOrient` on every cell of a default table and reads it back.
fn vertical_alignment(v: i64) {
    let mut d = with_tables(1);
    let cells = d.text.cell_names(0);
    for cell in &cells {
        d.text.set_cell_property(0, cell, "VertOrient", &int(v)).unwrap();
    }
    let d = reload(&d);
    for cell in &cells {
        assert_eq!(
            d.text.cell_property(0, cell, "VertOrient").unwrap(),
            int(v),
            "{cell}"
        );
    }
}

// com.sun.star.text.VertOrientation
#[test]
fn vertical_alignment_bottom() {
    vertical_alignment(3);
}

#[test]
fn vertical_alignment_center() {
    vertical_alignment(2);
}

#[test]
fn vertical_alignment_top() {
    vertical_alignment(1);
}
