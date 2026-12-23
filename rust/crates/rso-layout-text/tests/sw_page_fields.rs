//! Ports of the page number and page count checks in `test/testuno/source/fvt/uno/sw/field`:
//! a field inserted into AOO's sample shows the page it lands on, or how many pages there are,
//! once the document is laid out, and again after a save. The Java tests also save as `.doc`;
//! that half waits for the binary Word filter.

use rso_fonts::FontDb;
use rso_layout_text::{Compat, Options, update_page_fields};
use rso_model_core::Value;
use rso_model_text::edit::TextId;
use rso_odf::text::OdtDocument;

// com.sun.star.style.NumberingType
const ARABIC: i64 = 4;

fn sample(path: &str) -> OdtDocument {
    let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/testuno/data")
        .join(path);
    let bytes = std::fs::read(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()));
    OdtDocument::open(&bytes).unwrap_or_else(|e| panic!("{}: {e}", full.display()))
}

fn reload(d: &OdtDocument) -> OdtDocument {
    OdtDocument::open(&d.save().expect("saves")).expect("opens what it saved")
}

/// Lays the document out as Writer does on load, which fills in its page fields.
fn format(d: &mut OdtDocument) {
    let fonts = FontDb::bundled();
    let settings = d.package.read("settings.xml").ok().flatten().map(<[u8]>::to_vec);
    let opts = Options {
        fonts: &fonts,
        resources: &|_| None,
        compat: Compat::from_settings(settings.as_deref()),
    };
    update_page_fields(&mut d.text, &opts);
}

fn text(d: &OdtDocument) -> String {
    d.text.get_string(&TextId::Body).trim().to_string()
}

fn has_arabic_field(d: &OdtDocument, kind: &str) -> bool {
    d.text.field_count() == 1
        && d.text.field_kind(0) == Some(kind)
        && d.text.field_property(0, "NumberingType").ok() == Some(Value::Int(ARABIC))
}

/// `PageCountField.testPageCountFieldODT`: a page count field at the start of a three-page
/// sample shows 3, before and after a save.
#[test]
fn page_count_field_odt() {
    let mut d = sample("uno/sw/field/PageCountField.odt");
    let mut c = d.text.create_cursor();
    d.text
        .insert_field(
            &mut c,
            "PageCount",
            &[("NumberingType", Value::Int(ARABIC))],
            true,
        )
        .unwrap();
    format(&mut d);
    assert!(text(&d).starts_with('3'), "{}", &text(&d)[..20]);
    let mut d = reload(&d);
    assert!(has_arabic_field(&d, "text:page-count"));
    format(&mut d);
    assert!(text(&d).starts_with('3'));
}

/// `PageNumberField.testPageNumberFieldODT`: a page number field at the end of the sample
/// shows 3, the page it lands on, before and after a save.
#[test]
fn page_number_field_odt() {
    let mut d = sample("uno/sw/field/PageNumberFieldTest.odt");
    let mut c = d.text.create_cursor();
    c.goto_end(&d.text, false);
    d.text
        .insert_field(
            &mut c,
            "PageNumber",
            &[("NumberingType", Value::Int(ARABIC))],
            true,
        )
        .unwrap();
    format(&mut d);
    assert!(text(&d).ends_with('3'), "{}", text(&d));
    let mut d = reload(&d);
    assert!(has_arabic_field(&d, "text:page-number"));
    format(&mut d);
    assert!(text(&d).ends_with('3'));
}
