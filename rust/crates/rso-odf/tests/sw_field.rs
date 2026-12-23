//! Ports of `test/testuno/source/fvt/uno/sw/field`: date, time, page and document property
//! fields inserted through the API, saved as ODT and read back. The Java tests also save as
//! `.doc`; that half waits for the binary Word filter.

mod common;

use common::*;
use rso_model_core::Value;
use rso_model_text::edit::TextId;
use rso_model_text::field_edit::DateTime;
use rso_odf::text::OdtDocument;

// com.sun.star.style.NumberingType
const ARABIC: i64 = 4;

fn field(d: &OdtDocument, i: usize, name: &str) -> Value {
    d.text
        .field_property(i, name)
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn part(v: &Value, name: &str) -> i64 {
    v.field(name)
        .and_then(Value::as_int)
        .unwrap_or_else(|| panic!("no {name} in {v:?}"))
}

/// Inserts a date or time field at the end of a new document, as `createDateFiled` and
/// `createTimeFiled` do, and returns the document and the field's value.
fn date_time_field(is_date: bool) -> (OdtDocument, Value) {
    let mut d = new_doc("");
    let mut c = d.text.create_cursor();
    c.goto_end(&d.text, false);
    d.text
        .insert_field(&mut c, "DateTime", &[("IsDate", Value::Bool(is_date))], false)
        .unwrap();
    let v = field(&d, 0, "DateTimeValue");
    (d, v)
}

#[test]
fn date_field_odt() {
    let (d, v) = date_time_field(true);
    let shown = d.text.get_string(&TextId::Body);
    assert!(shown.contains(&part(&v, "Month").to_string()), "{shown}");
    assert!(shown.contains(&part(&v, "Day").to_string()), "{shown}");
    let today = DateTime::now().day;
    assert_eq!(part(&v, "Day"), today);
    let d = reload(&d);
    assert_eq!(d.text.field_count(), 1);
    for i in 0..d.text.field_count() {
        assert_eq!(part(&field(&d, i, "DateTimeValue"), "Day"), today);
    }
}

#[test]
fn time_field_odt() {
    let (d, v) = date_time_field(false);
    let shown = d.text.get_string(&TextId::Body);
    assert!(shown.contains(&part(&v, "Hours").to_string()), "{shown}");
    assert!(shown.contains(&part(&v, "Minutes").to_string()), "{shown}");
    let hour = DateTime::now().hours;
    assert_eq!(part(&v, "Hours"), hour);
    let d = reload(&d);
    assert_eq!(d.text.field_count(), 1);
    for i in 0..d.text.field_count() {
        assert_eq!(part(&field(&d, i, "DateTimeValue"), "Hours"), hour);
    }
}

/// Inserts a page count field at the start of AOO's sample. The value check (3 pages) needs
/// pagination; this checks that the field and its numbering type survive a save.
#[test]
fn page_count_field_round_trips() {
    let mut d = sample("uno/sw/field/PageCountField.odt");
    let mut c = d.text.create_cursor();
    d.text
        .insert_field(&mut c, "PageCount", &[("NumberingType", int(ARABIC))], true)
        .unwrap();
    let d = reload(&d);
    assert_eq!(d.text.field_count(), 1);
    assert_eq!(d.text.field_kind(0), Some("text:page-count"));
    assert_eq!(field(&d, 0, "NumberingType"), int(ARABIC));
}

/// Inserts a page number field at the end of AOO's sample. The value check (page 3) needs
/// pagination; this checks that the field and its numbering type survive a save.
#[test]
fn page_number_field_round_trips() {
    let mut d = sample("uno/sw/field/PageNumberFieldTest.odt");
    let mut c = d.text.create_cursor();
    c.goto_end(&d.text, false);
    d.text
        .insert_field(&mut c, "PageNumber", &[("NumberingType", int(ARABIC))], true)
        .unwrap();
    let d = reload(&d);
    assert_eq!(d.text.field_count(), 1);
    assert_eq!(d.text.field_kind(0), Some("text:page-number"));
    assert_eq!(field(&d, 0, "NumberingType"), int(ARABIC));
}

/// Inserts a document property field at the start, checks it shows the stored property,
/// changes the property, then checks the field and the text before and after a save.
fn docinfo_field(path: &str, service: &str, property: &str, stored: &str, new: &str) {
    let mut d = sample(path);
    let mut c = d.text.create_cursor();
    d.text.insert_field(&mut c, service, &[], true).unwrap();
    let starts = |d: &OdtDocument, s: &str| d.text.get_string(&TextId::Body).trim().starts_with(s);
    assert_eq!(field(&d, 0, "Content"), s(stored));
    assert!(starts(&d, stored));
    d.text.set_document_property(property, new).unwrap();
    assert!(starts(&d, new));
    let d = reload(&d);
    assert_eq!(field(&d, 0, "Content"), s(new));
    assert!(starts(&d, new));
    assert_eq!(d.text.document_property(property).unwrap(), new);
}

#[test]
fn subject_field_odt() {
    docinfo_field(
        "uno/sw/field/SubjectField.odt",
        "docinfo.Subject",
        "Subject",
        "UNO API Subject",
        "Test Subject Field",
    );
}

#[test]
fn title_field_odt() {
    docinfo_field(
        "uno/sw/field/Test_Sample.odt",
        "docinfo.Title",
        "Title",
        "Title Test",
        "Title Test",
    );
}
