//! Ports of `test/testuno/source/fvt/uno/sw/breaks/CheckBreaks.java`: line breaks and page
//! breaks can be inserted and deleted in a new document, and again after a save as ODT. The Java
//! tests then save as `.doc` and check the same; that half waits for the binary Word filter.

use rso_fonts::FontDb;
use rso_layout_text::{Compat, Options, layout};
use rso_model_core::Value;
use rso_model_text::edit::TextId;
use rso_odf::text::OdtDocument;

// com.sun.star.style.BreakType
const PAGE_AFTER: i64 = 5;

fn reload(d: &OdtDocument) -> OdtDocument {
    OdtDocument::open(&d.save().expect("saves")).expect("opens what it saved")
}

fn page_count(d: &OdtDocument) -> usize {
    let fonts = FontDb::bundled();
    let opts = Options {
        fonts: &fonts,
        resources: &|_| None,
        compat: Compat::default(),
    };
    layout(&d.text, &opts).pages.len()
}

/// `insertNewLine`: a line break, unless it is the first line, then the text, at the end.
fn insert_new_line(d: &mut OdtDocument, line: &str, first: bool) {
    let mut c = d.text.create_cursor();
    c.goto_end(&d.text, false);
    let s = if first {
        line.to_string()
    } else {
        format!("\n{line}")
    };
    d.text.insert_string(&mut c, &s, false).expect("inserts");
}

/// `getLineCount`: line breaks show as `\n` in the text, so the lines are one more than those.
fn line_count(d: &OdtDocument) -> usize {
    d.text.get_string(&TextId::Body).matches('\n').count() + 1
}

/// `deleteLineBreak`: the text again with its first line break taken out.
fn delete_line_break(d: &mut OdtDocument) {
    let s = d.text.get_string(&TextId::Body).replacen('\n', "", 1);
    d.text.set_string(&TextId::Body, &s).expect("sets the text");
}

/// `insertNewPage`: unless it is the first page, a page break after the last paragraph and a new
/// paragraph, then the text.
fn insert_new_page(d: &mut OdtDocument, content: &str, first: bool) {
    let mut c = d.text.create_cursor();
    c.goto_end(&d.text, false);
    if !first {
        d.text
            .set_property(&c, "BreakType", &Value::Int(PAGE_AFTER))
            .expect("sets the break");
        d.text
            .insert_string(&mut c, "\r", false)
            .expect("starts a paragraph");
    }
    d.text.insert_string(&mut c, content, false).expect("inserts");
}

/// `deleteFirstPage`: clears what is on the first page, then the paragraph end after it, which
/// takes its page break away. Each page here holds one paragraph.
fn delete_first_page(d: &mut OdtDocument) {
    let mut c = d.text.create_cursor();
    c.goto_start(false);
    c.goto_end_of_paragraph(&d.text, true);
    d.text.delete_range(&mut c).expect("clears the page");
    c.collapse_to_start();
    if c.go_right(&d.text, 1, true) {
        d.text.delete_range(&mut c).expect("deletes the break");
    }
}

/// `CheckBreaks.testInsertDeleteLineBreak`, its new-document and ODT halves.
#[test]
fn insert_delete_line_break() {
    let mut d = OdtDocument::new();
    insert_new_line(&mut d, "Line1", true);
    insert_new_line(&mut d, "Line2", false);
    insert_new_line(&mut d, "Line3", false);
    insert_new_line(&mut d, "Line4", false);
    assert_eq!(line_count(&d), 4, "Line break is inserted when new document.");
    delete_line_break(&mut d);
    assert_eq!(line_count(&d), 3, "Line break is deleted when new document");

    let mut d = reload(&d);
    assert_eq!(line_count(&d), 3, "Line breaks when open saved odt file.");
    insert_new_line(&mut d, "Line added when open saved odt file", false);
    assert_eq!(
        line_count(&d),
        4,
        "Line break is inserted when open saved odt file."
    );
    delete_line_break(&mut d);
    assert_eq!(
        line_count(&d),
        3,
        "Line break is deleted when open saved odt file."
    );
}

/// `CheckBreaks.testInsertDeletePageBreak`, its new-document and ODT halves.
#[test]
fn insert_delete_page_break() {
    let mut d = OdtDocument::new();
    insert_new_page(&mut d, "Page1", true);
    insert_new_page(&mut d, "Page2", false);
    insert_new_page(&mut d, "Page3", false);
    assert_eq!(page_count(&d), 3, "page break is inserted when new document");
    delete_first_page(&mut d);
    assert_eq!(page_count(&d), 2, "page break is deleted when new document");

    let mut d = reload(&d);
    assert_eq!(page_count(&d), 2, "Page breaks after open saved odt file");
    insert_new_page(&mut d, "Page4", false);
    assert_eq!(
        page_count(&d),
        3,
        "page break is inserted after open saved odt file"
    );
    delete_first_page(&mut d);
    assert_eq!(
        page_count(&d),
        2,
        "page break is deleted after open saved odt file."
    );
}
