//! Ports of `test/testuno/source/fvt/uno/sw/bookmark`: bookmarks over text, and what editing
//! the text around them does to them. The Java tests check the open document; these also
//! check it again after a save and reload.

mod common;

use common::*;
use rso_odf::text::OdtDocument;

const NAMES: [&str; 3] = ["bookmark1", "bookmark2", "bookmark3"];
const CONTENTS: [&str; 3] = [
    "bookmark1 content",
    "bookmark2 content",
    "bookmark3 content!!!!!!!",
];

/// The Java `setUp`: "Contents", then a paragraph per bookmark with the bookmark over its
/// text.
fn setup() -> OdtDocument {
    let mut d = new_doc("Contents");
    for (name, content) in NAMES.iter().zip(CONTENTS) {
        let mut c = d.text.create_cursor();
        c.goto_end(&d.text, false);
        d.text.insert_string(&mut c, "\r", false).unwrap();
        c.goto_end(&d.text, false);
        let start = c.point;
        d.text.insert_string(&mut c, content, false).unwrap();
        // `setString` leaves the cursor over what it typed.
        c.anchor = start;
        d.text.insert_bookmark(&c, name).unwrap();
    }
    d
}

fn check(d: &OdtDocument, names: &[&str], contents: &[&str]) {
    for d in [d, &reload(d)] {
        assert_eq!(d.text.bookmark_names(), names);
        let got: Vec<String> = names
            .iter()
            .map(|n| d.text.bookmark_text(n).unwrap_or_else(|| panic!("no {n}")))
            .collect();
        assert_eq!(got, contents);
    }
}

#[test]
fn create_bookmark() {
    check(&setup(), &NAMES, &CONTENTS);
}

#[test]
fn update_bookmark_content() {
    let mut d = setup();
    let mut c = d.text.create_cursor();
    c.goto_end(&d.text, false);
    c.go_left(&d.text, 10, true);
    d.text.insert_string(&mut c, "new", true).unwrap();
    check(
        &d,
        &NAMES,
        &["bookmark1 content", "bookmark2 content", "bookmark3 cont"],
    );
}

#[test]
fn remove_bookmark() {
    let mut d = setup();
    let mut c = d.text.create_cursor();
    c.go_right(&d.text, 40, true);
    d.text.insert_string(&mut c, "", true).unwrap();
    check(
        &d,
        &["bookmark2", "bookmark3"],
        &["tent", "bookmark3 content!!!!!!!"],
    );
}
