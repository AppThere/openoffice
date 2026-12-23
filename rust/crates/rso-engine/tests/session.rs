//! The editing session: undo and redo, batches, the macro recorder, tracked changes and the
//! formatting commands, checked through the commands as a UI or an agent would run them.

use rso_engine::recorder;
use rso_engine::session::{Session, UNDO_STEPS};
use rso_engine::writer::writer_registry;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, params: Value) -> Value {
    s.run(name, &params).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn typed(text: &str) -> Session {
    let mut s = Session::new_text_document();
    run(&mut s, ".uno:InsertText", json!({ "Text": text }));
    s
}

fn all_text(s: &mut Session) -> String {
    run(s, ".uno:SelectAll", json!({}));
    let t = run(s, ".uno:Copy", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_string();
    run(s, ".uno:GoToEndOfDoc", json!({}));
    t
}

fn prop(s: &mut Session, name: &str) -> Value {
    run(s, "writer.format.get", json!({ "Names": [name] }))[name].clone()
}

#[test]
fn there_are_about_a_hundred_writer_commands_with_uno_names() {
    let reg = writer_registry();
    let ids = reg.ids();
    let with_uno = ids
        .iter()
        .filter(|id| reg.get(id).is_some_and(|c| c.uno.is_some()))
        .count();
    assert!(ids.len() >= 100, "{} commands", ids.len());
    assert!(with_uno >= 90, "{with_uno} have a .uno: name");
    // Every one can be found by its .uno: name too.
    for id in ids {
        if let Some(uno) = reg.get(id).unwrap().uno {
            assert_eq!(reg.get(uno).map(|c| c.id), Some(id));
        }
    }
}

#[test]
fn typing_undoes_a_word_at_a_time() {
    let mut s = Session::new_text_document();
    for ch in "Hello big world".chars() {
        run(&mut s, ".uno:InsertText", json!({ "Text": ch.to_string() }));
    }
    // "Hello", " ", "big", " ", "world": five groups.
    assert_eq!(s.undo_labels().len(), 5);
    run(&mut s, ".uno:Undo", json!({}));
    assert_eq!(all_text(&mut s), "Hello big ");
    run(&mut s, ".uno:Undo", json!({ "Count": 2 }));
    assert_eq!(all_text(&mut s), "Hello ");
    run(&mut s, ".uno:Redo", json!({}));
    assert_eq!(all_text(&mut s), "Hello big");
    // New typing drops what could be redone.
    run(&mut s, ".uno:InsertText", json!({ "Text": "x" }));
    assert!(s.redo_labels().is_empty());
}

#[test]
fn undo_keeps_a_hundred_steps() {
    let mut s = Session::new_text_document();
    for _ in 0..UNDO_STEPS + 20 {
        run(&mut s, ".uno:InsertPara", json!({}));
    }
    assert_eq!(s.undo_labels().len(), UNDO_STEPS);
}

#[test]
fn reading_commands_leave_no_undo_step() {
    let mut s = typed("abc");
    let before = s.undo_labels().len();
    run(&mut s, ".uno:GoLeft", json!({ "Count": 2 }));
    run(&mut s, ".uno:CharLeftSel", json!({}));
    run(&mut s, ".uno:Copy", json!({}));
    run(&mut s, "writer.nav.selection", json!({}));
    assert_eq!(s.undo_labels().len(), before);
}

#[test]
fn a_batch_is_one_step_and_all_or_nothing() {
    let mut s = typed("one");
    let steps = s.undo_labels().len();
    let cmds = vec![
        (".uno:InsertPara".to_string(), json!({})),
        (".uno:InsertText".to_string(), json!({ "Text": "two" })),
        (".uno:Bold".to_string(), json!({})),
    ];
    s.batch(&cmds).expect("runs");
    assert_eq!(s.undo_labels().len(), steps + 1);
    assert_eq!(all_text(&mut s), "one\ntwo");

    // A failing command takes the whole batch back.
    let bad = vec![
        (".uno:InsertText".to_string(), json!({ "Text": "three" })),
        (".uno:MergeCells".to_string(), json!({})),
    ];
    let (at, _) = s.batch(&bad).expect_err("merging outside a table fails");
    assert_eq!(at, 1);
    assert_eq!(all_text(&mut s), "one\ntwo");

    run(&mut s, ".uno:Undo", json!({}));
    assert_eq!(all_text(&mut s), "one");
}

#[test]
fn bad_parameters_are_refused() {
    let mut s = Session::new_text_document();
    assert!(s.run(".uno:InsertText", &json!({})).is_err(), "Text is required");
    assert!(
        s.run(".uno:InsertText", &json!({ "Text": 3 })).is_err(),
        "Text is a string"
    );
    assert!(s.run("writer.no.such", &json!({})).is_err());
    s.set_read_only(true);
    assert!(s.run(".uno:InsertText", &json!({ "Text": "x" })).is_err());
    assert!(
        s.run(".uno:GoLeft", &json!({})).is_ok(),
        "moving still works when read-only"
    );
}

#[test]
fn bold_switches_on_and_off_over_the_selection() {
    let mut s = typed("plain words");
    run(&mut s, ".uno:SelectAll", json!({}));
    run(&mut s, ".uno:Bold", json!({}));
    run(&mut s, ".uno:GoToStartOfDoc", json!({}));
    run(&mut s, ".uno:CharRightSel", json!({ "Count": 3 }));
    assert_eq!(prop(&mut s, "CharWeight"), 150.0);
    run(&mut s, ".uno:Bold", json!({}));
    assert_eq!(prop(&mut s, "CharWeight"), 100.0);
    run(&mut s, ".uno:Bold", json!({ "Bold": true }));
    assert_eq!(prop(&mut s, "CharWeight"), 150.0);
    run(&mut s, ".uno:ResetAttributes", json!({}));
    assert_eq!(prop(&mut s, "CharWeight"), 100.0);
}

#[test]
fn formatting_with_nothing_selected_takes_the_word() {
    let mut s = typed("one two three");
    run(&mut s, ".uno:GoToStartOfDoc", json!({}));
    run(&mut s, ".uno:GoToNextWord", json!({}));
    run(&mut s, ".uno:GoRight", json!({}));
    run(&mut s, ".uno:ChangeCaseToUpper", json!({}));
    assert_eq!(all_text(&mut s), "one TWO three");
    run(&mut s, ".uno:SelectAll", json!({}));
    run(&mut s, ".uno:ChangeCaseToTitleCase", json!({}));
    assert_eq!(all_text(&mut s), "One Two Three");
}

#[test]
fn paragraph_formats_and_lists() {
    let mut s = typed("first");
    run(&mut s, ".uno:InsertPara", json!({}));
    run(&mut s, ".uno:InsertText", json!({ "Text": "second" }));
    run(&mut s, ".uno:CenterPara", json!({}));
    assert_eq!(prop(&mut s, "ParaAdjust"), 3);
    run(&mut s, ".uno:IncrementIndent", json!({}));
    run(&mut s, ".uno:IncrementIndent", json!({}));
    run(&mut s, ".uno:DecrementIndent", json!({}));
    // 1.25 cm, kept in twips as Writer keeps it.
    let indent = prop(&mut s, "ParaLeftMargin").as_i64().unwrap();
    assert!((indent - 1250).abs() <= 1, "indent {indent}");
    run(&mut s, ".uno:SpacePara15", json!({}));
    assert_eq!(prop(&mut s, "ParaLineSpacing")["Height"], 150);

    run(&mut s, ".uno:SelectAll", json!({}));
    let on = run(&mut s, ".uno:DefaultNumbering", json!({}));
    assert_eq!(on["on"], true);
    assert!(
        !prop(&mut s, "NumberingStyleName")
            .as_str()
            .unwrap_or_default()
            .is_empty()
    );
    run(&mut s, ".uno:SelectAll", json!({}));
    let off = run(&mut s, ".uno:DefaultNumbering", json!({}));
    assert_eq!(off["on"], false);
    assert_eq!(all_text(&mut s), "first\nsecond");
}

#[test]
fn heading_styles_apply_to_whole_paragraphs() {
    let mut s = typed("A title");
    run(&mut s, ".uno:GoLeft", json!({ "Count": 2 }));
    run(&mut s, ".uno:StyleApply", json!({ "Style": "Heading 1" }));
    assert_eq!(prop(&mut s, "ParaStyleName"), "Heading 1");
}

#[test]
fn find_and_replace_with_patterns_and_whole_words() {
    let mut s = typed("cat catalog cat");
    let r = run(
        &mut s,
        ".uno:ExecuteSearch",
        json!({ "SearchItem.SearchString": "cat", "SearchItem.ReplaceString": "dog",
                "SearchItem.Command": 3, "SearchItem.SearchFlags": 0x10000 }),
    );
    assert_eq!(r["replaced"], 2);
    assert_eq!(all_text(&mut s), "dog catalog dog");
    let r = run(
        &mut s,
        ".uno:ExecuteSearch",
        json!({ "SearchItem.SearchString": "d(o)g", "SearchItem.ReplaceString": "l$1g",
                "SearchItem.Command": 3, "SearchItem.AlgorithmType": 1 }),
    );
    assert_eq!(r["replaced"], 2);
    assert_eq!(all_text(&mut s), "log catalog log");
}

#[test]
fn tracked_changes_through_commands() {
    let mut s = typed("keep ");
    run(&mut s, ".uno:TrackChanges", json!({ "TrackChanges": true }));
    run(&mut s, ".uno:InsertText", json!({ "Text": "added" }));
    let list = run(&mut s, "writer.changes.list", json!({}));
    assert_eq!(list["recording"], true);
    assert_eq!(list["changes"].as_array().unwrap().len(), 1);
    assert_eq!(list["changes"][0]["kind"], "insertion");
    assert_eq!(list["changes"][0]["author"], s.author);

    // Reject the insertion at the cursor: the text goes.
    run(&mut s, ".uno:GoLeft", json!({}));
    run(&mut s, ".uno:RejectTracedChange", json!({}));
    assert_eq!(all_text(&mut s), "keep ");

    // A tracked deletion keeps the text until it is accepted.
    run(&mut s, ".uno:GoToStartOfDoc", json!({}));
    run(&mut s, ".uno:CharRightSel", json!({ "Count": 4 }));
    run(&mut s, ".uno:Delete", json!({}));
    let list = run(&mut s, "writer.changes.list", json!({}));
    assert_eq!(list["changes"][0]["kind"], "deletion");
    assert_eq!(list["changes"][0]["text"], "keep");
    run(&mut s, "writer.changes.accept_all", json!({}));
    assert_eq!(all_text(&mut s), " ");
    run(&mut s, ".uno:TrackChanges", json!({}));
    assert_eq!(run(&mut s, "writer.changes.list", json!({}))["recording"], false);
}

#[test]
fn a_recorded_macro_plays_back_the_same_edits() {
    let mut s = Session::new_text_document();
    run(&mut s, ".uno:MacroRecorder", json!({}));
    run(&mut s, ".uno:InsertText", json!({ "Text": "He said \"hi\"" }));
    run(&mut s, ".uno:InsertPara", json!({}));
    run(&mut s, ".uno:InsertText", json!({ "Text": "Total" }));
    run(&mut s, ".uno:SelectAll", json!({}));
    run(&mut s, ".uno:Bold", json!({}));
    run(&mut s, ".uno:GoToEndOfDoc", json!({}));
    run(&mut s, ".uno:InsertTable", json!({ "Columns": 3, "Rows": 1 }));
    let out = run(&mut s, ".uno:StopRecording", json!({}));
    let basic = out["basic"].as_str().unwrap();
    assert!(basic.contains("sub Main"), "{basic}");
    assert!(
        basic.contains("dispatcher.executeDispatch(document, \".uno:InsertText\""),
        "{basic}"
    );
    assert!(basic.contains("CHR$(34)"), "quotes go in as CHR$(34): {basic}");
    assert_eq!(out["steps"], 7);

    let want = all_text(&mut s);
    for text in [basic.to_string(), out["json"].to_string()] {
        let mut t = Session::new_text_document();
        let n = recorder::play(&mut t, &text).expect("plays");
        assert_eq!(n, 7);
        assert_eq!(all_text(&mut t), want);
        assert_eq!(rso_model_text::edit::tables(t.text()).len(), 1);
        run(&mut t, ".uno:GoToStartOfDoc", json!({}));
        run(&mut t, ".uno:CharRightSel", json!({}));
        assert_eq!(prop(&mut t, "CharWeight"), 150.0);
    }
}

#[test]
fn repeat_runs_the_last_edit_again() {
    let mut s = typed("x");
    run(&mut s, ".uno:InsertText", json!({ "Text": "-" }));
    run(&mut s, ".uno:RepeatAction", json!({}));
    run(&mut s, ".uno:RepeatAction", json!({}));
    assert_eq!(all_text(&mut s), "x---");
}

#[test]
fn notes_fields_and_links() {
    let mut s = typed("See ");
    run(
        &mut s,
        ".uno:SetHyperlink",
        json!({ "Hyperlink.URL": "https://example.org/", "Hyperlink.Text": "this" }),
    );
    run(&mut s, ".uno:GoLeft", json!({}));
    assert_eq!(prop(&mut s, "HyperLinkURL"), "https://example.org/");
    run(&mut s, ".uno:GoToEndOfDoc", json!({}));
    let n = run(&mut s, ".uno:InsertFootnote", json!({ "Text": "A note." }));
    assert_eq!(n["number"], 1);
    let n = run(&mut s, ".uno:InsertFootnote", json!({}));
    assert_eq!(n["number"], 2);
    run(&mut s, ".uno:InsertPageNumberField", json!({}));
    run(
        &mut s,
        ".uno:InsertAnnotation",
        json!({ "Text": "Check this", "Author": "Kim" }),
    );
    let b = run(&mut s, ".uno:InsertBookmark", json!({ "Bookmark": "end" }));
    assert_eq!(b["name"], "end");
    assert!(
        s.run(".uno:InsertBookmark", &json!({ "Bookmark": "end" }))
            .is_err(),
        "names are unique"
    );
    // The document still writes and reads back.
    let bytes = s.to_bytes(rso_engine::document::Format::Odt).expect("writes");
    let back =
        rso_engine::document::read(&bytes, rso_engine::document::Format::Odt, "notes.odt").expect("reads");
    assert_eq!(back.text.bookmark_names(), vec!["end".to_string()]);
}

#[test]
fn word_count_and_properties() {
    let mut s = typed("Three little words");
    let c = run(&mut s, ".uno:WordCountDialog", json!({}));
    assert_eq!(c["document"]["words"], 3);
    assert_eq!(c["document"]["characters"], 18);
    let p = run(
        &mut s,
        ".uno:SetDocumentProperties",
        json!({ "Title": "Count", "Keywords": "a, b" }),
    );
    assert_eq!(p["Title"], "Count");
    assert_eq!(p["Keywords"], "a, b");
}

#[test]
fn formatting_with_nothing_selected_applies_to_what_is_typed_next() {
    let mut s = Session::new_text_document();
    run(&mut s, "writer.format.bold", json!({}));
    assert_eq!(
        prop(&mut s, "CharWeight"),
        json!(150.0),
        "the toolbar shows bold on"
    );
    run(&mut s, "writer.edit.insert_text", json!({ "Text": "Bold" }));
    run(&mut s, "writer.format.bold", json!({}));
    assert_eq!(prop(&mut s, "CharWeight"), json!(100.0));
    run(&mut s, "writer.edit.insert_text", json!({ "Text": " plain" }));
    run(
        &mut s,
        "writer.nav.goto",
        json!({ "Paragraph": 0, "Offset": 0, "ToOffset": 4 }),
    );
    assert_eq!(prop(&mut s, "CharWeight"), json!(150.0));
    run(
        &mut s,
        "writer.nav.goto",
        json!({ "Paragraph": 0, "Offset": 5, "ToOffset": 10 }),
    );
    assert_eq!(prop(&mut s, "CharWeight"), json!(100.0));
    // Moving away drops formatting nobody typed with.
    run(&mut s, "writer.nav.doc_end", json!({}));
    run(&mut s, "writer.edit.insert_text", json!({ "Text": "\r" }));
    run(&mut s, "writer.format.italic", json!({}));
    run(&mut s, "writer.nav.doc_start", json!({}));
    run(&mut s, "writer.nav.doc_end", json!({}));
    run(&mut s, "writer.edit.insert_text", json!({ "Text": "x" }));
    assert_eq!(prop(&mut s, "CharPosture"), json!(0));
}

/// SwCursorShell starts the view cursor at the first content: a document that begins with a
/// table starts in its first cell.
#[test]
fn a_document_that_starts_with_a_table_opens_in_its_first_cell() {
    let mut s = Session::new_text_document();
    s.run("writer.insert.table", &json!({ "Columns": 2, "Rows": 2 }))
        .unwrap();
    let dir = std::env::temp_dir().join(format!("rso-first-cell-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("t.odt");
    s.run(
        "writer.file.save_as",
        &json!({ "URL": path.display().to_string() }),
    )
    .unwrap();
    let again = Session::open(&path, None).unwrap();
    assert!(again.in_table());
    assert_eq!(again.table_cell().as_deref(), Some("Table1:A1"));
}
