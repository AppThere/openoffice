//! The native shells' view of a document, through the same Rust API the generated Swift, Kotlin
//! and C# bindings call. These follow what AOO's Writer GUI tests do through a window
//! (`test/testgui/source/fvt/gui/sw`), with the shell's part left as calls.

use std::sync::{Arc, Mutex};

use rso_ffi::{
    BoxKind, Document, DocumentListener, FieldValue, InvokeKind, KeyEvent, Outcome, PixelFormat, ShellAction,
    StateUpdate, UiMenuEntryKind, UiTool, menubar, mobile_toolbar, toolbars,
};

fn key(name: &str) -> KeyEvent {
    KeyEvent {
        name: name.to_string(),
        ctrl: false,
        shift: false,
        alt: false,
    }
}

fn ctrl(name: &str) -> KeyEvent {
    KeyEvent {
        ctrl: true,
        ..key(name)
    }
}

#[test]
fn typing_goes_into_the_document_and_undo_takes_it_back() {
    let d = Document::new_text();
    assert_eq!(d.commit("Hello".into()), Outcome::Done);
    assert_eq!(d.accessible_text().text, "Hello\n");
    assert!(d.status().modified);
    assert_eq!(d.key(ctrl("z")), Outcome::Done);
    assert_eq!(d.accessible_text().text, "\n");
}

#[test]
fn menus_and_toolbars_come_from_aoo_configuration() {
    let menus = menubar();
    let labels: Vec<String> = menus.iter().map(|m| m.plain_label.clone()).collect();
    assert_eq!(&labels[..3], &["File", "Edit", "View"]);
    let file = &menus[0];
    assert_eq!(file.access_key.as_deref(), Some("F"));
    let open = file
        .entries
        .iter()
        .find_map(|e| e.item.as_ref().filter(|i| i.command == "app.open"))
        .expect("File > Open");
    assert_eq!(open.shortcut.as_deref(), Some("Ctrl+O"));
    assert_eq!(open.invoke, InvokeKind::Window);
    // Submenus come as a flat list with depths.
    let entries: Vec<_> = menus.iter().flat_map(|m| m.entries.iter()).collect();
    assert!(entries.iter().any(|e| e.kind == UiMenuEntryKind::Submenu));
    assert!(entries.iter().any(|e| e.depth == 1));
    let bars = toolbars();
    assert!(bars.iter().any(|b| b.tools.contains(&UiTool::FontName)));
    let bold = bars
        .iter()
        .flat_map(|b| b.tools.iter())
        .find_map(|t| match t {
            UiTool::Button { item } if item.command == "writer.format.bold" => Some(item.clone()),
            _ => None,
        })
        .expect("Bold button");
    assert!(bold.toggle);
    assert_eq!(bold.icon.as_deref(), Some("format-text-bold"));
}

#[test]
fn the_mobile_bar_is_buttons_the_document_tracks() {
    let bar = mobile_toolbar();
    let commands: Vec<String> = bar
        .tools
        .iter()
        .filter_map(|t| match t {
            UiTool::Button { item } => Some(item.command.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(commands.first().map(String::as_str), Some("writer.edit.undo"));
    assert!(commands.iter().any(|c| c == "writer.format.bold"));
    let d = Document::new_text();
    let tracked: Vec<String> = d.state().commands.into_iter().map(|c| c.command).collect();
    for c in &commands {
        assert!(tracked.contains(c), "{c} isn't tracked");
    }
}

#[test]
fn state_reports_toggles_and_the_font_boxes() {
    let d = Document::new_text();
    let first = d.changes();
    assert!(
        first
            .commands
            .iter()
            .any(|c| c.command == "writer.format.bold" && c.checked == Some(false))
    );
    assert!(first.boxes.as_ref().is_some_and(|b| b.size > 0.0));
    // Nothing changed since.
    assert!(d.changes().commands.is_empty());
    assert_eq!(d.invoke("writer.format.bold".into()), ShellAction::Done);
    d.commit("x".into());
    let next = d.changes();
    let bold = next
        .commands
        .iter()
        .find(|c| c.command == "writer.format.bold")
        .unwrap();
    assert_eq!(bold.checked, Some(true));
    assert_eq!(next.status.words, 1);
}

#[test]
fn the_style_font_and_size_boxes_set_the_selection() {
    let d = Document::new_text();
    d.commit("Heading".into());
    d.set_box(BoxKind::Style, "Heading 1".into()).unwrap();
    d.set_box(BoxKind::FontName, "DejaVu Serif".into()).unwrap();
    d.set_box(BoxKind::FontSize, "18".into()).unwrap();
    let b = d.state().boxes.expect("boxes");
    assert_eq!(b.style, "Heading 1");
    assert_eq!(b.font, "DejaVu Serif");
    assert_eq!(b.size, 18.0);
    // A size box holds a number of points; anything else is refused, not run.
    assert!(matches!(
        d.set_box(BoxKind::FontSize, "big".into()),
        Err(rso_ffi::RsoError::Invalid { .. })
    ));
}

struct Recorder(Mutex<Vec<StateUpdate>>);

impl DocumentListener for Recorder {
    fn changed(&self, update: StateUpdate) {
        self.0.lock().unwrap().push(update);
    }
}

#[test]
fn a_listener_hears_every_change() {
    let d = Document::new_text();
    let rec = Arc::new(Recorder(Mutex::new(vec![])));
    struct Fwd(Arc<Recorder>);
    impl DocumentListener for Fwd {
        fn changed(&self, update: StateUpdate) {
            self.0.changed(update);
        }
    }
    d.set_listener(Some(Box::new(Fwd(rec.clone()))));
    d.commit("abc".into());
    d.key(key("Left"));
    let got = rec.0.lock().unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].status.characters, 3);
    assert!(got[1].generation >= got[0].generation);
}

#[test]
fn a_dialog_opens_as_a_form_and_its_values_run_the_command() {
    let d = Document::new_text();
    let ShellAction::ShowForm { form, values } = d.invoke("writer.insert.table".into()) else {
        panic!("Insert Table asks with a form");
    };
    assert_eq!(form.id, "insert_table");
    assert_eq!(values.len(), form.fields.len());
    let mut values = values;
    for (f, v) in form.fields.iter().zip(values.iter_mut()) {
        match f.name.as_str() {
            "Columns" => *v = FieldValue::Number { value: 3.0 },
            "Rows" => *v = FieldValue::Number { value: 2.0 },
            _ => {}
        }
    }
    assert_eq!(d.submit_form(form.id.clone(), values).unwrap(), ShellAction::Done);
    // Six cells, each a paragraph, and the body's paragraph after the table.
    assert_eq!(d.accessible_text().paragraphs.len(), 7);
}

#[test]
fn zoom_commands_change_the_view_and_the_zoom_form_shows_the_percent() {
    let d = Document::new_text();
    let w = d.content_size().width;
    assert_eq!(d.invoke("view.zoom_in".into()), ShellAction::Done);
    assert!(d.content_size().width > w);
    assert_eq!(d.status().zoom_percent, 120);
    let ShellAction::ShowForm { values, .. } = d.invoke("view.zoom".into()) else {
        panic!("Zoom asks with a form");
    };
    assert_eq!(values, vec![FieldValue::Number { value: 120.0 }]);
    d.submit_form("zoom".into(), vec![FieldValue::Number { value: 50.0 }])
        .unwrap();
    assert_eq!(d.status().zoom_percent, 50);
}

#[test]
fn save_asks_for_a_path_until_the_document_has_one() {
    let dir = std::env::temp_dir().join(format!("rso-ffi-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let d = Document::new_text();
    d.commit("Saved".into());
    let ShellAction::AskSavePath {
        command,
        param,
        pdf,
        suggested_name,
    } = d.invoke("writer.file.save".into())
    else {
        panic!("Save asks where first");
    };
    assert_eq!(
        (command.as_str(), param.as_str(), pdf),
        ("writer.file.save_as", "URL", false)
    );
    assert!(suggested_name.ends_with(".odt"));
    let path = dir.join("saved.odt");
    d.save_to(command, param, path.display().to_string()).unwrap();
    assert!(!d.status().modified);
    assert_eq!(d.status().title, "saved.odt");
    let again = Document::open(path.display().to_string()).unwrap();
    assert_eq!(again.accessible_text().text, "Saved\n");
    d.commit("!".into());
    assert_eq!(d.invoke("writer.file.save".into()), ShellAction::Done);
    let ShellAction::AskSavePath { pdf: true, .. } = d.invoke("writer.file.export_pdf".into()) else {
        panic!("Export as PDF asks where");
    };
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn opening_a_missing_file_is_an_error_not_a_crash() {
    let e = Document::open("/nonexistent/rso/missing.odt".into())
        .err()
        .unwrap();
    assert!(e.to_string().contains("missing.odt"), "{e}");
}

#[test]
fn window_commands_go_back_to_the_shell() {
    let d = Document::new_text();
    for id in ["app.new", "app.open", "app.close", "app.about", "view.status_bar"] {
        assert_eq!(d.invoke(id.into()), ShellAction::Window { command: id.into() });
    }
    assert_eq!(
        d.key(ctrl("o")),
        Outcome::Invoke {
            command: "app.open".into()
        }
    );
}

#[test]
fn word_count_reports_back() {
    let d = Document::new_text();
    d.commit("one two three".into());
    let ShellAction::Report { title, text } = d.invoke("writer.tools.word_count".into()) else {
        panic!("Word Count reports");
    };
    assert_eq!(title, "Word Count");
    assert!(text.starts_with("Words: 3"), "{text}");
}

#[test]
fn pages_render_in_the_shells_pixel_order() {
    let d = Document::new_text();
    d.commit("Page".into());
    let rects = d.page_rects();
    assert_eq!(rects.len(), 1);
    let rgba = d.render_page(0, 1.0, PixelFormat::Rgba).unwrap();
    let bgra = d.render_page(0, 1.0, PixelFormat::Bgra).unwrap();
    assert_eq!((rgba.width as f64 - rects[0].width).abs().round(), 0.0);
    assert_eq!(rgba.stride, rgba.width * 4);
    assert_eq!(rgba.data.len(), (rgba.stride * rgba.height) as usize);
    // Swapped red and blue, same alpha.
    for (a, b) in rgba.data.chunks(4).zip(bgra.data.chunks(4)).take(1000) {
        assert_eq!((a[0], a[1], a[2], a[3]), (b[2], b[1], b[0], b[3]));
    }
    // Twice the device scale, twice the pixels.
    let hi = d.render_page(0, 2.0, PixelFormat::Rgba).unwrap();
    assert!((hi.width as i64 - 2 * rgba.width as i64).abs() <= 2);
    assert!(d.render_page(5, 1.0, PixelFormat::Rgba).is_none());
}

#[test]
fn clicks_place_the_caret_and_selection_has_rectangles() {
    let d = Document::new_text();
    d.commit("Hello world".into());
    let caret = d.caret_rect().unwrap();
    // Double-click on the first word selects it.
    assert_eq!(
        d.click(caret.x - 2.0, caret.y + caret.height / 2.0, 2, false),
        Outcome::Done
    );
    assert!(!d.selection_rects().is_empty());
    let a = d.accessible_text();
    assert_eq!((a.anchor.min(a.caret), a.anchor.max(a.caret)), (6, 11));
}

#[test]
fn input_methods_see_utf16_offsets() {
    let d = Document::new_text();
    // An emoji is one character in Writer and two UTF-16 units.
    d.commit("a\u{1F600}b".into());
    let s = d.surrounding().unwrap();
    assert_eq!(s.text, "a\u{1F600}b");
    assert_eq!((s.cursor, s.anchor), (4, 4));
    // Composing text: the caret two units in sits after the emoji's two units.
    d.set_preedit("\u{1F600}x".into(), 2);
    let p = d.preedit().unwrap();
    assert_eq!((p.text.as_str(), p.cursor), ("\u{1F600}x", 2));
    d.set_preedit(String::new(), 0);
    assert!(d.preedit().is_none());
    // Delete the emoji and the b: three units, starting three back from the caret.
    assert_eq!(d.delete_surrounding(-3, 3), Outcome::Done);
    assert_eq!(d.surrounding().unwrap().text, "a");
}

#[test]
fn input_methods_can_select_in_the_caret_paragraph() {
    let d = Document::new_text();
    d.commit("one \u{1F600} two".into());
    // "two" is units 7..10: o, n, e, space, the emoji's two units, space.
    assert!(d.select_surrounding(7, 10));
    let s = d.surrounding().unwrap();
    assert_eq!((s.anchor, s.cursor), (7, 10));
    // Typing replaces the selection, as autocorrect does.
    d.commit("2".into());
    assert_eq!(d.surrounding().unwrap().text, "one \u{1F600} 2");
    // A caret alone; past the end is refused.
    assert!(d.select_surrounding(0, 0));
    assert_eq!(d.surrounding().unwrap().cursor, 0);
    assert!(!d.select_surrounding(0, 99));
}

#[test]
fn accessible_text_gives_lines_and_paragraphs_in_utf16() {
    let d = Document::new_text();
    d.commit("One\r\u{1F600} two".into());
    let a = d.accessible_text();
    assert_eq!(a.text, "One\n\u{1F600} two\n");
    assert_eq!(a.paragraphs.len(), 2);
    // The emoji is two units: 4 + 2 + 1 + 3 + 1.
    assert_eq!((a.paragraphs[1].start, a.paragraphs[1].end), (4, 11));
    assert_eq!(a.caret, 10);
    assert_eq!(a.lines.len(), 2);
}

#[test]
fn a_command_that_fails_says_why() {
    let d = Document::new_text();
    let e = d.run("writer.no_such".into(), "{}".into()).unwrap_err();
    assert!(e.to_string().contains("writer.no_such"), "{e}");
    let e = d
        .run("writer.edit.insert_text".into(), "not json".into())
        .unwrap_err();
    assert!(e.to_string().to_lowercase().contains("json"), "{e}");
}
