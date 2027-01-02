//! Helpers shared by the ports of AOO's Calc UNO tests (`test/testuno/source/fvt/uno/sc`).
//! Each port edits a new spreadsheet, saves it as ODS, opens the saved bytes again and checks
//! what came back, as the Java tests do with `storeToURL` and `loadDocument`.

#![allow(dead_code)]

use rso_model_sheet::{CellAddr, Sheet};
use rso_odf::OdsDocument;

/// A new spreadsheet, as `unoApp.newDocument("scalc")` makes one: Sheet1 to Sheet3.
pub fn new_book() -> OdsDocument {
    OdsDocument::new()
}

/// Saves as ODS and opens the result.
pub fn reload(d: &OdsDocument) -> OdsDocument {
    let bytes = d.save().expect("saves");
    OdsDocument::open(&bytes).expect("opens what it saved")
}

/// Opens a file from the repository.
pub fn open_sample(rel: &str) -> OdsDocument {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join(rel);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    OdsDocument::open(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `XCell::setValue`.
pub fn set_value(s: &mut Sheet, a: CellAddr, v: f64) {
    let text = rso_numfmt::formatter::Formatter::new()
        .general(rso_numfmt::formatter::LANGUAGE_ENGLISH_US)
        .output(v)
        .text;
    s.cell_mut(a).set_number(v, &text);
}

/// `XCell::getValue`: the number behind the cell, 0 for text and empty cells.
pub fn number(s: &Sheet, a: CellAddr) -> f64 {
    s.cell(a).and_then(|c| c.value().number()).unwrap_or(0.0)
}

/// The four cells most property tests fill before formatting: a number, a text, a formula
/// (in AOO's own grammar, as `XCell::setFormula` takes it) and a small negative number.
pub fn fill_four(d: &mut OdsDocument, cells: &[CellAddr], formula: &str) {
    let s = d.sheet.sheet_mut("Sheet1").unwrap();
    set_value(s, cells[0], 13.42);
    s.cell_mut(cells[1]).set_string("formatted");
    s.cell_mut(cells[2])
        .set_formula(&rso_formula::odf::to_odf(formula));
    set_value(s, cells[3], -0.2343123);
}

/// The Java tests pick cells and values with `java.util.Random`; these ports use a fixed
/// seed so a failure can be repeated.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self, below: u64) -> u64 {
        // xorshift64*
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) % below
    }

    /// `TestUtil.randCell(colTop, rowTop)`.
    pub fn cell(&mut self, cols: u32, rows: u32) -> CellAddr {
        CellAddr::new(self.next(cols as u64) as u32, self.next(rows as u64) as u32)
    }

    /// `TestUtil.randColorList`.
    pub fn colors(&mut self, n: usize) -> Vec<i64> {
        (0..n).map(|_| self.next(0x100_0000) as i64).collect()
    }

    /// `TestUtil.randFontSizeList`: halves from 1 to `max`.
    pub fn font_sizes(&mut self, n: usize, max: u64) -> Vec<f64> {
        (0..n)
            .map(|_| match self.next(max * 2) {
                b if b < 2 => 1.0,
                b => b as f64 / 2.0,
            })
            .collect()
    }
}
