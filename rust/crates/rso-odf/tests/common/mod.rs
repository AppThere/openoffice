//! Helpers shared by the ports of AOO's Writer UNO tests (`test/testuno/source/fvt/uno/sw`).
//! Each port edits a new document, saves it as ODT, opens the saved bytes again and checks
//! what came back, as the Java tests do with `storeToURL` and `loadDocument`.

#![allow(dead_code)]

use rso_model_core::Value;
use rso_model_text::edit::{Cursor, TextId};
use rso_odf::text::OdtDocument;

/// The text most of the tests type.
pub const SAMPLE: &str =
    "we are Chinese,they are American.We are all living in one earth!and we all love our home very much!!!";

/// A long text for the tests that format it in many 100-character pieces.
pub fn long_text() -> String {
    "We are Chinese,they are American. We are all living in one earth!".repeat(30)
}

/// A new document with `text` typed into its body.
pub fn new_doc(text: &str) -> OdtDocument {
    let mut d = OdtDocument::new();
    d.text.set_string(&TextId::Body, text).unwrap();
    d
}

/// Saves as ODT and opens the result.
pub fn reload(d: &OdtDocument) -> OdtDocument {
    let bytes = d.save().expect("saves");
    OdtDocument::open(&bytes).expect("opens what it saved")
}

/// A cursor that selects the first `n` characters of the body.
pub fn select_first(d: &OdtDocument, n: usize) -> Cursor {
    let mut c = d.text.create_cursor();
    c.goto_start(false);
    c.go_right(&d.text, n, true);
    c
}

/// Sets character properties on the first `n` characters, saves, reloads and returns the
/// reloaded document.
pub fn set_and_reload(text: &str, n: usize, props: &[(&str, Value)]) -> OdtDocument {
    let mut d = new_doc(text);
    let c = select_first(&d, n);
    for (k, v) in props {
        d.text
            .set_property(&c, k, v)
            .unwrap_or_else(|e| panic!("{k}: {e}"));
    }
    reload(&d)
}

/// A property where a new cursor in the body sits (the start of the text).
pub fn at_start(d: &OdtDocument, name: &str) -> Value {
    let c = d.text.create_cursor();
    d.text
        .get_property(&c, name)
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Formats `values.len()` pieces of `step` characters one after the other, the way the Java
/// tests do with `gotoRange(cursor, false)` and `goRight(step, true)`, then saves, reloads and
/// reads each piece back the same way.
pub fn pieces(name: &str, step: usize, values: &[Value]) -> Vec<Value> {
    let mut d = new_doc(&long_text());
    let mut c = d.text.create_cursor();
    c.goto_start(false);
    for v in values {
        c.go_right(&d.text, step, true);
        d.text
            .set_property(&c, name, v)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        c.goto_own_range();
    }
    let d = reload(&d);
    let mut c = d.text.create_cursor();
    c.goto_start(false);
    let mut out = Vec::new();
    for _ in values {
        c.go_right(&d.text, step, true);
        out.push(d.text.get_property(&c, name).unwrap());
        c.goto_own_range();
    }
    out
}

pub fn int(i: i64) -> Value {
    Value::Int(i)
}

pub fn float(f: f64) -> Value {
    Value::Float(f)
}

pub fn yes() -> Value {
    Value::Bool(true)
}

pub fn s(t: &str) -> Value {
    Value::Str(t.to_string())
}

/// Opens a sample from AOO's UNO test data (`test/testuno/data/…`).
pub fn sample(path: &str) -> OdtDocument {
    let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/testuno/data")
        .join(path);
    let bytes = std::fs::read(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()));
    OdtDocument::open(&bytes).unwrap_or_else(|e| panic!("{}: {e}", full.display()))
}
