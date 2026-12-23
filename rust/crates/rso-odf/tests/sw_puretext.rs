//! Ports of `test/testuno/source/fvt/uno/sw/puretext`: character formatting set through a text
//! cursor, saved as ODT and read back. The Java tests also save as `.doc`; that half waits for
//! the binary Word filter.

mod common;

use common::*;
use rso_model_text::edit::TextId;

// com.sun.star.style.CaseMap
const CASE_NONE: i64 = 0;
const CASE_UPPER: i64 = 1;
const CASE_LOWER: i64 = 2;
const CASE_TITLE: i64 = 3;
const CASE_SMALLCAPS: i64 = 4;

fn one(name: &str, n: usize, value: rso_model_core::Value) -> rso_model_core::Value {
    let d = set_and_reload(SAMPLE, n, &[(name, value)]);
    at_start(&d, name)
}

#[test]
fn character_back_color() {
    assert_eq!(one("CharBackColor", 102, int(0x00FF00)), int(0x00FF00));
}

#[test]
fn character_blink() {
    assert_eq!(one("CharFlash", 102, yes()), yes());
}

fn case_map(text: &str, n: usize, v: i64) {
    let d = set_and_reload(text, n, &[("CharCaseMap", int(v))]);
    assert_eq!(at_start(&d, "CharCaseMap"), int(v));
}

#[test]
fn character_lower_case() {
    case_map(SAMPLE, 102, CASE_LOWER);
}

#[test]
fn character_upper_case() {
    case_map(SAMPLE, 102, CASE_UPPER);
}

#[test]
fn character_small_caps() {
    case_map(SAMPLE, 102, CASE_SMALLCAPS);
}

#[test]
fn character_capital_every_word() {
    case_map(
        "we are Chinese they are American  we are all living in one earth and we all love our home very much!!!",
        110,
        CASE_TITLE,
    );
}

#[test]
fn character_no_case() {
    case_map(
        "we are Chinese they are American  we are all living in one earth and we all love our home very much!!!",
        110,
        CASE_NONE,
    );
}

#[test]
fn character_color() {
    assert_eq!(one("CharColor", 102, int(0x00FF00)), int(0x00FF00));
}

#[test]
fn character_font_name() {
    let fonts = [
        "Times New Roman",
        "Arial Black",
        "Aharoni",
        "Agency FB",
        "Algerian",
        "Andalus",
        "Bodoni MT Black",
        "BatangChe",
        "Britannic Bold",
        "Cooper Black",
        "DaunPenh",
        "Estrangelo Edessa",
        "Wingdings",
        "Rage Italic",
        "Symbol",
        "Tw Cen MT Condensed Extra Bold",
        "Vivaldi",
        "SimSun",
        "Lucida Bright",
    ];
    let values: Vec<_> = fonts.iter().map(|f| s(f)).collect();
    assert_eq!(pieces("CharFontName", 100, &values), values);
}

#[test]
fn character_hidden() {
    assert_eq!(one("CharHidden", 102, yes()), yes());
}

#[test]
fn character_hyperlink() {
    // AOO ignores this test for its `.doc` half (bug 120676); the ODT half is kept.
    let url = "file:///testspace/uno/Desert.jpg";
    let d = set_and_reload(
        SAMPLE,
        102,
        &[
            ("HyperLinkURL", s(url)),
            ("HyperLinkTarget", s("picture")),
            ("HyperLinkName", s("testCharacterHyperlink")),
        ],
    );
    assert_eq!(at_start(&d, "HyperLinkURL"), s(url));
    assert_eq!(at_start(&d, "HyperLinkTarget"), s("picture"));
    assert_eq!(at_start(&d, "HyperLinkName"), s("testCharacterHyperlink"));
    // The link covers the 102 characters and the text is whole.
    assert_eq!(d.text.get_string(&TextId::Body), SAMPLE);
}

#[test]
fn character_locale() {
    let d = reload(&rso_odf::text::OdtDocument::new());
    let loc = at_start(&d, "CharLocale");
    assert_eq!(loc.field("Language"), Some(&s("en")));
    assert_eq!(loc.field("Country"), Some(&s("US")));
}

#[test]
fn character_outline() {
    assert_eq!(one("CharContoured", 102, yes()), yes());
}

#[test]
fn character_superscript() {
    let d = set_and_reload(
        SAMPLE,
        102,
        &[("CharEscapement", int(29)), ("CharEscapementHeight", int(50))],
    );
    assert_eq!(at_start(&d, "CharEscapement"), int(29));
    assert_eq!(at_start(&d, "CharEscapementHeight"), int(50));
}

#[test]
fn character_default_position() {
    let d = set_and_reload(
        SAMPLE,
        102,
        &[("CharEscapement", int(0)), ("CharEscapementHeight", int(100))],
    );
    assert_eq!(at_start(&d, "CharEscapement"), int(0));
    assert_eq!(at_start(&d, "CharEscapementHeight"), int(100));
}

#[test]
fn character_relief() {
    // com.sun.star.text.FontRelief: NONE 0, EMBOSSED 1, ENGRAVED 2
    let values = [int(1), int(2), int(0)];
    assert_eq!(pieces("CharRelief", 102, &values), values);
}

fn rotation(angle: i64, scale: i64, fit: Option<bool>) {
    let mut props = vec![("CharRotation", int(angle)), ("CharScaleWidth", int(scale))];
    if let Some(f) = fit {
        props.push(("CharRotationIsFitToLine", rso_model_core::Value::Bool(f)));
    }
    let d = set_and_reload(SAMPLE, 102, &props);
    assert_eq!(at_start(&d, "CharRotation"), int(angle));
    assert_eq!(at_start(&d, "CharScaleWidth"), int(scale));
    if let Some(f) = fit {
        assert_eq!(
            at_start(&d, "CharRotationIsFitToLine"),
            rso_model_core::Value::Bool(f)
        );
    }
}

#[test]
fn character_rotation_zero() {
    rotation(0, 150, None);
}

#[test]
fn character_rotation_ninety() {
    rotation(900, 200, Some(true));
}

#[test]
fn character_rotation_define() {
    // AOO ignores this test for its `.doc` half (bug 120673); the ODT half is kept.
    rotation(2700, 300, None);
}

#[test]
fn character_shadow() {
    assert_eq!(one("CharShadowed", 102, yes()), yes());
}

#[test]
fn character_size() {
    assert_eq!(one("CharHeight", 102, int(20)), float(20.0));
}

#[test]
fn character_spacing_default() {
    assert_eq!(one("CharAutoKerning", 102, yes()), yes());
}

#[test]
fn character_spacing_expand() {
    assert_eq!(one("CharKerning", 102, int(101)), int(101));
}

#[test]
fn character_spacing_condens() {
    assert_eq!(one("CharKerning", 102, int(-101)), int(-101));
}

#[test]
fn character_strike_through() {
    // com.sun.star.awt.FontStrikeout: NONE 0, SINGLE 1, DOUBLE 2, DONTKNOW 3, BOLD 4, SLASH 5,
    // X 6. DONTKNOW is not a real line and reads back as NONE.
    let set = [int(4), int(3), int(2), int(0), int(1), int(5), int(6)];
    let expected = [int(4), int(0), int(2), int(0), int(1), int(5), int(6)];
    assert_eq!(pieces("CharStrikeout", 100, &set), expected);
}

#[test]
fn character_style() {
    // FontSlant.ITALIC is 2, FontWeight.BOLD is 150.
    let d = set_and_reload(
        SAMPLE,
        102,
        &[("CharPosture", int(2)), ("CharWeight", float(150.0))],
    );
    assert_eq!(at_start(&d, "CharPosture"), int(2));
    assert_eq!(at_start(&d, "CharWeight"), float(150.0));
}

#[test]
fn insert_character_to_table() {
    let mut d = rso_odf::text::OdtDocument::new();
    let c = d.text.create_cursor();
    let t = d.text.insert_table(&c, 4, 4).unwrap();
    for (cell, text) in [
        ("A1", "test"),
        ("C4", "123"),
        ("D2", "fsdf132134"),
        ("B3", "*^$%^$^$"),
    ] {
        d.text
            .set_string(
                &TextId::Cell {
                    table: t,
                    cell: cell.into(),
                },
                text,
            )
            .unwrap();
    }
    let d = reload(&d);
    let cell = |n: &str| {
        d.text.get_string(&TextId::Cell {
            table: 0,
            cell: n.into(),
        })
    };
    assert_eq!(cell("A1"), "test");
    assert_eq!(cell("B3"), "*^$%^$^$");
    assert_eq!(cell("C4"), "123");
    assert_eq!(cell("D2"), "fsdf132134");
}
