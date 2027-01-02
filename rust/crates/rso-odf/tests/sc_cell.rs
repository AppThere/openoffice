//! Ports of `test/testuno/source/fvt/uno/sc/cell`: cell formatting set through cell properties,
//! saved as ODS and read back, and cell insertion, deletion and clearing. The Java tests also
//! save as `.xls`; that half waits for the Excel filter.

mod sc_common;

use rso_model_core::Value;
use rso_model_sheet::{CellAddr, Range, Shift, flags};
use sc_common::*;

/// Fills the first four of `n` cells going down from `at` as the Java tests do (a number, a
/// text, a formula and a negative number), sets `props` on all `n`, saves, reloads and returns
/// each cell's value of `read`.
fn round_trip<'a>(
    at: CellAddr,
    n: u32,
    formula: &str,
    props: &dyn Fn(u32) -> Vec<(&'a str, Value)>,
    read: &[&str],
) -> Vec<Vec<Value>> {
    let mut d = new_book();
    let cells: Vec<CellAddr> = (0..n).map(|i| CellAddr::new(at.col, at.row + i)).collect();
    fill_four(&mut d, &cells, formula);
    for (i, &a) in cells.iter().enumerate() {
        for (k, v) in props(i as u32) {
            d.sheet
                .set_cell_property("Sheet1", Range::cell(a), k, &v)
                .unwrap_or_else(|e| panic!("{k}: {e}"));
        }
    }
    let d = reload(&d);
    cells
        .iter()
        .map(|&a| {
            read.iter()
                .map(|k| {
                    d.sheet
                        .cell_property("Sheet1", a, k)
                        .unwrap_or_else(|e| panic!("{k}: {e}"))
                })
                .collect()
        })
        .collect()
}

#[test]
fn cell_alignment_ods() {
    // CellHoriJustify STANDARD..REPEAT, then CellVertJustify STANDARD..BOTTOM.
    let cases = (0..6)
        .map(|v| ("HoriJustify", v))
        .chain((0..4).map(|v| ("VertJustify", v)));
    let mut rng = Rng(7);
    for (prop, v) in cases {
        let got = round_trip(
            rng.cell(20, 50),
            5,
            "=SUM(A100:B100)",
            &|_| vec![(prop, Value::Int(v))],
            &[prop],
        );
        for (i, g) in got.iter().enumerate() {
            assert_eq!(g[0], Value::Int(v), "{prop} = {v}, cell {i}");
        }
    }
}

fn border(color: i64, inner: f64, dist: f64, outer: f64) -> Value {
    let hmm = |pt: f64| Value::Int((2540.0 / 72.0 * pt).round() as i64);
    Value::record([
        ("Color", Value::Int(color)),
        ("InnerLineWidth", hmm(inner)),
        ("OuterLineWidth", hmm(outer)),
        ("LineDistance", hmm(dist)),
    ])
}

fn same_border(a: &Value, b: &Value) -> bool {
    ["Color", "InnerLineWidth", "OuterLineWidth", "LineDistance"]
        .iter()
        .all(|k| a.field(k).and_then(Value::as_int) == b.field(k).and_then(Value::as_int))
}

#[test]
fn cell_border_ods() {
    let mut rng = Rng(11);
    let colors = rng.colors(3);
    let cases = [
        (0.0, 0.0, 1.0, 0xFF0000),
        (0.0, 0.0, 0.5, 0x00FF00),
        (0.0, 0.0, 2.5, 0x0000FF),
        (0.0, 0.0, 5.0, 0x0000FF),
        (0.05, 0.05, 0.05, colors[0]),
        (1.0, 0.5, 1.0, colors[1]),
        (5.0, 2.0, 5.0, colors[2]),
    ];
    let sides = ["LeftBorder", "RightBorder", "TopBorder", "BottomBorder"];
    for (inner, dist, outer, color) in cases {
        let line = border(color, inner, dist, outer);
        let got = round_trip(
            rng.cell(10, 10),
            10,
            "=2^6",
            &|_| sides.iter().map(|s| (*s, line.clone())).collect(),
            &sides,
        );
        for (i, g) in got.iter().enumerate() {
            for (s, v) in sides.iter().zip(g) {
                assert!(same_border(v, &line), "{s} of cell {i}: {v:?}, expected {line:?}");
            }
        }
    }
}

#[test]
fn cell_color_ods() {
    let mut rng = Rng(13);
    for prop in ["CellBackColor", "CharColor"] {
        for n in [30, 56, 5] {
            let colors = rng.colors(n);
            let got = round_trip(
                rng.cell(256, 100),
                n as u32,
                "=100*23/5",
                &|i| vec![(prop, Value::Int(colors[i as usize]))],
                &[prop],
            );
            let got: Vec<i64> = got.iter().map(|g| g[0].as_int().unwrap()).collect();
            assert_eq!(got, colors, "{prop}");
        }
    }
}

fn line_effect(kind: &str) {
    let (style, has, color) = (
        format!("Char{kind}"),
        format!("Char{kind}HasColor"),
        format!("Char{kind}Color"),
    );
    let mut rng = Rng(17);
    let colors = rng.colors(19);
    for v in 0..19i64 {
        // FontUnderline::DONTKNOW (4) can't be written and comes back as NONE.
        let expected = if v == 4 { 0 } else { v };
        let c = colors[v as usize];
        let (s, h, k) = (style.as_str(), has.as_str(), color.as_str());
        let got = round_trip(
            rng.cell(100, 100),
            5,
            "=10/0",
            &|_| {
                let mut p = vec![(s, Value::Int(v))];
                if v > 0 {
                    p.push((h, Value::Bool(true)));
                    p.push((k, Value::Int(c)));
                }
                p
            },
            &[s, h, k],
        );
        for (i, g) in got.iter().enumerate() {
            assert_eq!(g[0], Value::Int(expected), "{s} = {v}, cell {i}");
            if v > 0 {
                assert_eq!(g[1], Value::Bool(true), "{h} with {s} = {v}, cell {i}");
                assert_eq!(g[2], Value::Int(c), "{k} with {s} = {v}, cell {i}");
            }
        }
    }
}

#[test]
fn cell_overline_ods() {
    line_effect("Overline");
}

#[test]
fn cell_underline_ods() {
    line_effect("Underline");
}

#[test]
fn cell_font_size_ods() {
    let mut rng = Rng(19);
    for (n, max) in [(30, 409), (10, 76), (5, 20), (20, 999)] {
        let sizes = rng.font_sizes(n, max);
        let got = round_trip(
            rng.cell(256, 100),
            n as u32,
            "=TRUE()",
            &|i| vec![("CharHeight", Value::Float(sizes[i as usize]))],
            &["CharHeight"],
        );
        for (i, g) in got.iter().enumerate() {
            let v = match g[0] {
                Value::Float(f) => f as f32 as f64,
                ref v => panic!("CharHeight is {v:?}"),
            };
            assert_eq!(v, sizes[i], "cell {i}");
        }
    }
}

#[test]
fn cell_protection_ods() {
    let p = |l, f, h, pr| {
        Value::record([
            ("IsLocked", Value::Bool(l)),
            ("IsFormulaHidden", Value::Bool(f)),
            ("IsHidden", Value::Bool(h)),
            ("IsPrintHidden", Value::Bool(pr)),
        ])
    };
    // (expected, set): hiding the cell also locks it and hides its formula.
    let cases = [
        (p(true, false, false, false), p(true, false, false, false)),
        (p(false, true, false, false), p(false, true, false, false)),
        (p(true, true, true, false), p(false, false, true, false)),
        (p(false, false, false, true), p(false, false, false, true)),
    ];
    let mut rng = Rng(23);
    for (expected, set) in cases {
        let at = rng.cell(10, 10);
        let mut d = new_book();
        let cells: Vec<CellAddr> = (0..5).map(|i| CellAddr::new(at.col + i, at.row)).collect();
        fill_four(&mut d, &cells, "=Average(A1:A10)");
        for &a in &cells {
            d.sheet
                .set_cell_property("Sheet1", Range::cell(a), "CellProtection", &set)
                .unwrap();
        }
        let d = reload(&d);
        for (i, &a) in cells.iter().enumerate() {
            let got = d.sheet.cell_property("Sheet1", a, "CellProtection").unwrap();
            for k in ["IsLocked", "IsFormulaHidden", "IsHidden", "IsPrintHidden"] {
                assert_eq!(
                    got.field(k),
                    expected.field(k),
                    "{k} of cell {i} after setting {set:?}"
                );
            }
        }
    }
}

#[test]
#[allow(clippy::approx_constant)] // the sample holds 3.14
fn delete_contents() {
    let mut d = open_sample("test/testuno/data/uno/sc/cell/TestDeleteContents.ods");
    let s = d.sheet.sheet_mut("Sheet1").unwrap();
    let r = Range::new(CellAddr::new(1, 4), CellAddr::new(2, 14));
    let value = |s: &rso_model_sheet::Sheet, c, r| number(s, CellAddr::new(c, r));
    s.clear(r, flags::STRING);
    assert_eq!(value(s, 1, 4), 0.0, "text cleared");
    s.clear(r, flags::DATETIME);
    assert_eq!(value(s, 1, 6), 0.0, "date cleared");
    s.clear(r, flags::FORMULA);
    assert_eq!(value(s, 1, 7), 0.0, "formula cleared");
    s.clear(r, flags::ANNOTATION);
    assert_eq!(s.annotations().len(), 0, "notes cleared");
    assert_eq!(value(s, 1, 5), 3.14, "numbers stay until they are cleared");
    s.clear(r, flags::VALUE);
    assert_eq!(value(s, 1, 5), 0.0, "number in B6 cleared");
    assert_eq!(value(s, 1, 9), 0.0, "number in B10 cleared");
    assert_eq!(s.shape_count(), 1);
    s.clear(r, flags::OBJECTS);
    assert_eq!(s.shape_count(), 0, "drawing object cleared");
}

/// A new book with 0..9 in A2:C4, column by column, as both cell tests make it.
fn nine() -> rso_model_sheet::Sheet {
    let mut s = rso_model_sheet::Sheet::new("Sheet1");
    let mut v = 0.0;
    for col in 0..3 {
        for row in 1..4 {
            set_value(&mut s, CellAddr::new(col, row), v);
            v += 1.0;
        }
    }
    s
}

#[test]
fn insert_cells() {
    let mut s = nine();
    let r = Range::new(CellAddr::new(0, 1), CellAddr::new(1, 1));
    let v = |s: &rso_model_sheet::Sheet, a: &str| number(s, CellAddr::parse(a).unwrap());
    assert!(s.insert(r, Shift::Rows));
    assert_eq!((v(&s, "A2"), v(&s, "B2"), v(&s, "C2")), (0.0, 0.0, 6.0));
    assert!(s.insert(r, Shift::Cols));
    assert_eq!(
        (v(&s, "C2"), v(&s, "D2"), v(&s, "E2"), v(&s, "C3")),
        (0.0, 0.0, 6.0, 7.0)
    );
    assert!(s.insert(r, Shift::EntireRows));
    assert_eq!((v(&s, "E2"), v(&s, "E3"), v(&s, "C3")), (0.0, 6.0, 0.0));
    assert!(s.insert(r, Shift::EntireCols));
    assert_eq!((v(&s, "C4"), v(&s, "C5"), v(&s, "C6")), (0.0, 1.0, 2.0));
}

#[test]
fn delete_cells() {
    let mut s = nine();
    let r = Range::new(CellAddr::new(0, 1), CellAddr::new(1, 1));
    let v = |s: &rso_model_sheet::Sheet, a: &str| number(s, CellAddr::parse(a).unwrap());
    s.remove(r, Shift::Rows);
    assert_eq!((v(&s, "A2"), v(&s, "B2"), v(&s, "C2")), (1.0, 4.0, 6.0));
    s.remove(r, Shift::Cols);
    assert_eq!((v(&s, "A2"), v(&s, "B2"), v(&s, "C2")), (6.0, 0.0, 0.0));
    s.remove(r, Shift::EntireRows);
    assert_eq!((v(&s, "A2"), v(&s, "B2"), v(&s, "C2")), (2.0, 5.0, 7.0));
    s.remove(r, Shift::EntireCols);
    assert_eq!((v(&s, "A2"), v(&s, "B2"), v(&s, "C2")), (7.0, 0.0, 0.0));
}
