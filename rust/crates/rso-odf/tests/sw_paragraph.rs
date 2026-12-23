//! Ports of `test/testuno/source/fvt/uno/sw/paragraph`: paragraph formatting and numbering set
//! through a text cursor, saved as ODT and read back. The Java tests also save as `.doc`; that
//! half waits for the binary Word filter.

mod common;

use common::*;
use rso_model_core::Value;
use rso_model_text::model::TextDocument;
use rso_odf::text::OdtDocument;

/// The text the paragraph tests type: one paragraph of 160 characters.
fn para_text() -> String {
    format!(
        "we are Chinese,they are American.we are all living in one earth!{}",
        "Hello,world!".repeat(8)
    )
}

/// Sets paragraph properties through a collapsed cursor at the start, saves, reloads and
/// returns the reloaded document.
fn para(props: &[(&str, Value)]) -> OdtDocument {
    let mut d = new_doc(&para_text());
    let c = d.text.create_cursor();
    for (k, v) in props {
        d.text
            .set_property(&c, k, v)
            .unwrap_or_else(|e| panic!("{k}: {e}"));
    }
    reload(&d)
}

fn field(v: &Value, name: &str) -> Value {
    v.field(name)
        .cloned()
        .unwrap_or_else(|| panic!("no {name} in {v:?}"))
}

fn rec(fields: &[(&str, Value)]) -> Value {
    Value::Struct(
        fields
            .iter()
            .map(|(k, v)| ((*k).to_string(), v.clone()))
            .collect(),
    )
}

// com.sun.star.style.ParagraphAdjust
const ADJUST_LEFT: i64 = 0;
const ADJUST_RIGHT: i64 = 1;
const ADJUST_CENTER: i64 = 3;

fn alignment(v: i64) {
    let mut d = new_doc(&para_text());
    let c = select_first(&d, 180);
    d.text.set_property(&c, "ParaAdjust", &int(v)).unwrap();
    let d = reload(&d);
    assert_eq!(at_start(&d, "ParaAdjust"), int(v));
}

#[test]
fn alignment_left() {
    alignment(ADJUST_LEFT);
}

#[test]
fn alignment_right() {
    alignment(ADJUST_RIGHT);
}

#[test]
fn alignment_center() {
    alignment(ADJUST_CENTER);
}

#[test]
fn back_color() {
    let d = para(&[("ParaBackColor", int(0x00FF00))]);
    assert_eq!(at_start(&d, "ParaBackColor"), int(0x00FF00));
}

#[test]
fn back_graphic_none() {
    // com.sun.star.style.GraphicLocation.NONE
    let d = para(&[("ParaBackGraphicLocation", int(0))]);
    assert_eq!(at_start(&d, "ParaBackGraphicLocation"), int(0));
}

fn drop_cap_text() -> String {
    format!(
        "we are Chinese,they are American.we are all living in one earth!{}",
        "Hello,world!".repeat(22)
    )
}

#[test]
fn drop_cap() {
    let mut d = new_doc(&drop_cap_text());
    let c = d.text.create_cursor();
    let fmt = rec(&[("Lines", int(3)), ("Count", int(9)), ("Distance", int(101))]);
    d.text.set_property(&c, "DropCapFormat", &fmt).unwrap();
    let d = reload(&d);
    let got = at_start(&d, "DropCapFormat");
    assert_eq!(field(&got, "Count"), int(9));
    assert_eq!(field(&got, "Lines"), int(3));
    assert_eq!(field(&got, "Distance"), int(101));
}

#[test]
fn drop_cap_whole_word() {
    let mut d = new_doc(&drop_cap_text());
    let c = d.text.create_cursor();
    let fmt = rec(&[("Lines", int(3)), ("Count", int(0)), ("Distance", int(101))]);
    d.text.set_property(&c, "DropCapFormat", &fmt).unwrap();
    d.text.set_property(&c, "DropCapWholeWord", &yes()).unwrap();
    let d = reload(&d);
    assert_eq!(at_start(&d, "DropCapWholeWord"), yes());
    let got = at_start(&d, "DropCapFormat");
    assert_eq!(field(&got, "Lines"), int(3));
    assert_eq!(field(&got, "Distance"), int(101));
}

#[test]
fn indent_and_spacing() {
    let d = para(&[
        ("ParaLeftMargin", int(2000)),
        ("ParaRightMargin", int(3000)),
        ("ParaTopMargin", int(1000)),
        ("ParaBottomMargin", int(4000)),
        ("ParaFirstLineIndent", int(4000)),
    ]);
    assert_eq!(at_start(&d, "ParaLeftMargin"), int(2000));
    assert_eq!(at_start(&d, "ParaRightMargin"), int(3000));
    assert_eq!(at_start(&d, "ParaTopMargin"), int(1000));
    // Writer keeps lengths in twips: 4000 comes back as 4001.
    assert_eq!(at_start(&d, "ParaBottomMargin"), int(4001));
    assert_eq!(at_start(&d, "ParaFirstLineIndent"), int(4001));
    assert_eq!(at_start(&d, "ParaIsAutoFirstLineIndent"), Value::Bool(false));
}

// com.sun.star.style.BreakType
const PAGE_BEFORE: i64 = 4;

#[test]
fn page_break_no_split_keep_together() {
    let d = para(&[
        ("BreakType", int(PAGE_BEFORE)),
        ("ParaSplit", Value::Bool(false)),
        ("ParaKeepTogether", yes()),
    ]);
    assert_eq!(at_start(&d, "BreakType"), int(PAGE_BEFORE));
    assert_eq!(at_start(&d, "ParaSplit"), Value::Bool(false));
    assert_eq!(at_start(&d, "ParaKeepTogether"), yes());
}

#[test]
fn page_break_orphan_widow_control() {
    let d = para(&[
        ("BreakType", int(PAGE_BEFORE)),
        ("ParaOrphans", int(2)),
        ("ParaWidows", int(2)),
    ]);
    assert_eq!(at_start(&d, "BreakType"), int(PAGE_BEFORE));
    assert_eq!(at_start(&d, "ParaOrphans"), int(2));
    assert_eq!(at_start(&d, "ParaWidows"), int(2));
}

#[test]
fn page_break_first_page() {
    let d = para(&[
        ("BreakType", int(PAGE_BEFORE)),
        ("PageDescName", s("First Page")),
        ("PageNumberOffset", int(3)),
    ]);
    assert_eq!(at_start(&d, "BreakType"), int(PAGE_BEFORE));
    assert_eq!(at_start(&d, "PageDescName"), s("First Page"));
    assert_eq!(at_start(&d, "PageNumberOffset"), int(3));
}

// com.sun.star.style.LineSpacingMode
const SPACING_PROP: i64 = 0;
const SPACING_MINIMUM: i64 = 1;
const SPACING_FIX: i64 = 3;

fn line_spacing(mode: i64, height: i64) -> Value {
    let d = para(&[(
        "ParaLineSpacing",
        rec(&[("Mode", int(mode)), ("Height", int(height))]),
    )]);
    at_start(&d, "ParaLineSpacing")
}

#[test]
fn line_spacing_fix() {
    let got = line_spacing(SPACING_FIX, 5000);
    assert_eq!(field(&got, "Mode"), int(SPACING_FIX));
    assert_eq!(field(&got, "Height"), int(5001));
}

#[test]
fn line_spacing_minimum() {
    let got = line_spacing(SPACING_MINIMUM, 5000);
    assert_eq!(field(&got, "Mode"), int(SPACING_MINIMUM));
    assert_eq!(field(&got, "Height"), int(5001));
}

#[test]
fn line_spacing_prop() {
    let got = line_spacing(SPACING_PROP, 150);
    assert_eq!(field(&got, "Mode"), int(SPACING_PROP));
    assert_eq!(field(&got, "Height"), int(150));
}

#[test]
fn line_spacing_double() {
    assert_eq!(field(&line_spacing(SPACING_PROP, 200), "Height"), int(200));
}

#[test]
fn line_spacing_user_define() {
    assert_eq!(field(&line_spacing(SPACING_PROP, 150), "Height"), int(150));
}

#[test]
fn shadow_none() {
    // com.sun.star.table.ShadowLocation.NONE
    let shadow = rec(&[
        ("Location", int(0)),
        ("ShadowWidth", int(101)),
        ("IsTransparent", Value::Bool(false)),
        ("Color", int(0xFF00FF)),
    ]);
    let d = para(&[("ParaShadowFormat", shadow)]);
    assert_eq!(field(&at_start(&d, "ParaShadowFormat"), "Location"), int(0));
}

#[test]
fn spacing_to_border() {
    let line = |color: i64, inner: i64, outer: i64, dist: i64| {
        rec(&[
            ("Color", int(color)),
            ("InnerLineWidth", int(inner)),
            ("OuterLineWidth", int(outer)),
            ("LineDistance", int(dist)),
        ])
    };
    let d = para(&[
        ("LeftBorder", line(0xFF0000, 101, 19, 100)),
        ("RightBorder", line(0xFFFF00, 101, 19, 101)),
        ("TopBorder", line(0x00FF00, 150, 19, 101)),
        ("BottomBorder", line(0x00FF00, 150, 19, 101)),
        ("LeftBorderDistance", int(499)),
        ("RightBorderDistance", int(499)),
        ("TopBorderDistance", int(499)),
        ("BottomBorderDistance", int(499)),
    ]);
    for side in ["Left", "Right", "Top", "Bottom"] {
        assert_eq!(at_start(&d, &format!("{side}BorderDistance")), int(499), "{side}");
    }
}

// com.sun.star.style.TabAlign
const TAB_LEFT: i64 = 0;
const TAB_CENTER: i64 = 1;
const TAB_RIGHT: i64 = 2;
const TAB_DECIMAL: i64 = 3;

fn tab(align: i64, fill: &str, decimal: Option<&str>) -> Value {
    let mut stop = vec![
        ("Position", int(5001)),
        ("Alignment", int(align)),
        ("FillChar", s(fill)),
    ];
    if let Some(dc) = decimal {
        stop.push(("DecimalChar", s(dc)));
    }
    let mut d = new_doc(&format!(
        "we are Chinese,they are American.we are all living in one earth!{}",
        "Hello,world!".repeat(2)
    ));
    let c = d.text.create_cursor();
    d.text
        .set_property(&c, "ParaTabStops", &Value::Seq(vec![rec(&stop)]))
        .unwrap();
    let d = reload(&d);
    match at_start(&d, "ParaTabStops") {
        Value::Seq(stops) => stops.first().cloned().expect("one tab stop"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn tabs_center() {
    let t = tab(TAB_CENTER, "_", None);
    assert_eq!(field(&t, "Alignment"), int(TAB_CENTER));
    assert_eq!(field(&t, "FillChar"), s("_"));
    assert_eq!(field(&t, "Position"), int(5001));
}

#[test]
fn tabs_left() {
    let t = tab(TAB_LEFT, ".", None);
    assert_eq!(field(&t, "Alignment"), int(TAB_LEFT));
    assert_eq!(field(&t, "FillChar"), s("."));
    assert_eq!(field(&t, "Position"), int(5001));
}

#[test]
fn tabs_right() {
    let t = tab(TAB_RIGHT, "-", None);
    assert_eq!(field(&t, "Alignment"), int(TAB_RIGHT));
    assert_eq!(field(&t, "FillChar"), s("-"));
    assert_eq!(field(&t, "Position"), int(5001));
}

#[test]
fn tabs_decimal() {
    let t = tab(TAB_DECIMAL, "-", Some("."));
    assert_eq!(field(&t, "Alignment"), int(TAB_DECIMAL));
    assert_eq!(field(&t, "FillChar"), s("-"));
    assert_eq!(field(&t, "Position"), int(5001));
    assert_eq!(field(&t, "DecimalChar"), s("."));
}

fn vert_alignment(v: i64) {
    let d = para(&[("ParaVertAlignment", int(v))]);
    assert_eq!(at_start(&d, "ParaVertAlignment"), int(v));
}

// com.sun.star.text.ParagraphVertAlign
#[test]
fn text_to_text_automatic() {
    vert_alignment(0);
}

#[test]
fn text_to_text_baseline() {
    vert_alignment(1);
}

#[test]
fn text_to_text_top() {
    vert_alignment(2);
}

#[test]
fn text_to_text_center() {
    vert_alignment(3);
}

#[test]
fn text_to_text_bottom() {
    vert_alignment(4);
}

// ---------------------------------------------------------------------------------------------
// Numbering and bullets: a NumberingRules instance gets level 0 replaced, is set on the
// paragraph, and level 0 is read back from a new cursor after the reload.

// com.sun.star.style.NumberingType
const ROMAN_UPPER: i64 = 2;
const ROMAN_LOWER: i64 = 3;
const ARABIC: i64 = 4;
const CHAR_SPECIAL: i64 = 6;

// com.sun.star.text.HoriOrientation
const HORI_RIGHT: i64 = 1;
const HORI_CENTER: i64 = 2;
const HORI_LEFT: i64 = 3;

/// Level 0 of the numbering rule after setting `props` on it, saving and reloading.
fn numbering(props: &[(&str, Value)]) -> Vec<(String, Value)> {
    let mut d = new_doc(&para_text());
    let c = d.text.create_cursor();
    let mut rules = d.text.new_numbering_rules();
    TextDocument::replace_level(&mut rules, 0, props).unwrap();
    d.text.set_property(&c, "NumberingRules", &rules).unwrap();
    let d = reload(&d);
    match at_start(&d, "NumberingRules") {
        Value::Seq(levels) => match levels.into_iter().next() {
            Some(Value::Struct(l)) => l,
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
}

/// The Java tests check a property by its place in the list, so the port does too.
fn check(level: &[(String, Value)], index: usize, name: &str, value: Value) {
    let (n, v) = &level[index];
    assert_eq!(n, name, "property {index}");
    assert_eq!(v, &value, "{name}");
}

fn numbering_alignment(adjust: i64) {
    let l = numbering(&[("Adjust", int(adjust)), ("NumberingType", int(ARABIC))]);
    check(&l, 0, "Adjust", int(adjust));
    check(&l, 11, "NumberingType", int(ARABIC));
}

#[test]
fn numbering_align_right() {
    numbering_alignment(HORI_RIGHT);
}

#[test]
fn numbering_align_left() {
    numbering_alignment(HORI_LEFT);
}

#[test]
fn numbering_align_center() {
    numbering_alignment(HORI_CENTER);
}

/// Sets a list level's character style by its UI name; it reads back by Writer's programmatic
/// name.
fn numbering_char_style(ui: &str, programmatic: &str) {
    let l = numbering(&[("NumberingType", int(ARABIC)), ("CharStyleName", s(ui))]);
    check(&l, 4, "CharStyleName", s(programmatic));
    check(&l, 11, "NumberingType", int(ARABIC));
}

#[test]
fn numbering_char_style_rubies() {
    numbering_char_style("Rubies", "Rubies");
}

#[test]
fn numbering_char_style_emphasis() {
    numbering_char_style("Emphasis", "Emphasis");
}

#[test]
fn numbering_char_style_footnote_characters() {
    numbering_char_style("Footnote Characters", "Footnote Symbol");
}

#[test]
fn numbering_char_style_page_number() {
    numbering_char_style("Page Number", "Page Number");
}

#[test]
fn numbering_char_style_caption_characters() {
    numbering_char_style("Caption Characters", "Caption characters");
}

#[test]
fn numbering_char_style_drop_caps() {
    numbering_char_style("Drop Caps", "Drop Caps");
}

#[test]
fn numbering_char_style_numbering_symbols() {
    numbering_char_style("Numbering Symbols", "Numbering Symbols");
}

#[test]
fn numbering_char_style_bullets() {
    numbering_char_style("Bullets", "Bullet Symbols");
}

#[test]
fn numbering_char_style_internet_link() {
    numbering_char_style("Internet Link", "Internet link");
}

#[test]
fn numbering_char_style_visited_internet_link() {
    numbering_char_style("Visited Internet Link", "Visited Internet Link");
}

#[test]
fn numbering_char_style_placeholder() {
    numbering_char_style("Placeholder", "Placeholder");
}

#[test]
fn numbering_char_style_index_link() {
    numbering_char_style("Index Link", "Index Link");
}

#[test]
fn numbering_char_style_endnote_characters() {
    numbering_char_style("Endnote Characters", "Endnote Symbol");
}

#[test]
fn numbering_char_style_line_numbering() {
    numbering_char_style("Line numbering", "Line numbering");
}

#[test]
fn numbering_char_style_main_index_entry() {
    numbering_char_style("Main index entry", "Main index entry");
}

#[test]
fn numbering_char_style_footnote_anchor() {
    numbering_char_style("Footnote anchor", "Footnote anchor");
}

#[test]
fn numbering_char_style_endnote_anchor() {
    numbering_char_style("Endnote anchor", "Endnote anchor");
}

#[test]
fn numbering_char_style_vertical_numbering_symbols() {
    numbering_char_style("Vertical Numbering Symbols", "Vertical Numbering Symbols");
}

#[test]
fn numbering_char_style_quotation() {
    numbering_char_style("Quotation", "Citation");
}

#[test]
fn numbering_char_style_strong_emphasis() {
    numbering_char_style("Strong Emphasis", "Strong Emphasis");
}

#[test]
fn numbering_char_style_variable() {
    numbering_char_style("Variable", "Variable");
}

#[test]
fn numbering_char_style_example() {
    numbering_char_style("Example", "Example");
}

#[test]
fn numbering_char_style_user_entry() {
    numbering_char_style("User Entry", "User Entry");
}

#[test]
fn numbering_char_style_source_text() {
    numbering_char_style("Source Text", "Source Text");
}

#[test]
fn numbering_char_style_definition() {
    numbering_char_style("Definition", "Definition");
}

#[test]
fn numbering_char_style_teletype() {
    numbering_char_style("Teletype", "Teletype");
}

#[test]
fn numbering_indent_at_and_align_at() {
    let l = numbering(&[
        ("NumberingType", int(ARABIC)),
        ("IndentAt", int(499)),
        ("FirstLineIndent", int(199)),
    ]);
    check(&l, 10, "IndentAt", int(499));
    check(&l, 11, "NumberingType", int(ARABIC));
    check(&l, 9, "FirstLineIndent", int(199));
}

#[test]
fn numbering_tab_stop() {
    let l = numbering(&[("ListtabStopPosition", int(5001))]);
    check(&l, 8, "ListtabStopPosition", int(5001));
}

fn character_bullet(id: i64) {
    let l = numbering(&[("NumberingType", int(CHAR_SPECIAL)), ("BulletId", int(id))]);
    check(&l, 11, "NumberingType", int(CHAR_SPECIAL));
    check(&l, 12, "BulletId", int(id));
}

#[test]
fn numbering_character_bullet_1() {
    character_bullet(8226);
}

#[test]
fn numbering_character_bullet_2() {
    character_bullet(9679);
}

#[test]
fn numbering_before_and_after_character() {
    let l = numbering(&[("Suffix", s("abcd")), ("Prefix", s("#$%&"))]);
    check(&l, 2, "Prefix", s("#$%&"));
    check(&l, 3, "Suffix", s("abcd"));
}

#[test]
fn numbering_start_with() {
    let l = numbering(&[("StartWith", int(5)), ("NumberingType", int(ARABIC))]);
    check(&l, 5, "StartWith", int(5));
    check(&l, 11, "NumberingType", int(ARABIC));
}

#[test]
fn numbering_arabic() {
    let l = numbering(&[("NumberingType", int(ARABIC))]);
    check(&l, 11, "NumberingType", int(ARABIC));
}

#[test]
fn numbering_arabic_suffix() {
    let l = numbering(&[("NumberingType", int(ARABIC)), ("Suffix", s(")"))]);
    check(&l, 11, "NumberingType", int(ARABIC));
    check(&l, 3, "Suffix", s(")"));
}

#[test]
fn numbering_arabic_prefix_suffix() {
    let l = numbering(&[
        ("NumberingType", int(ARABIC)),
        ("Suffix", s(")")),
        ("Prefix", s("(")),
    ]);
    check(&l, 11, "NumberingType", int(ARABIC));
    check(&l, 3, "Suffix", s(")"));
    check(&l, 2, "Prefix", s("("));
}

#[test]
fn numbering_roman_lower() {
    let l = numbering(&[("NumberingType", int(ROMAN_LOWER))]);
    check(&l, 11, "NumberingType", int(ROMAN_LOWER));
}

#[test]
fn numbering_roman_upper() {
    let l = numbering(&[("NumberingType", int(ROMAN_UPPER))]);
    check(&l, 11, "NumberingType", int(ROMAN_UPPER));
}
