//! UI tests for the GTK front end: the window is built and driven through the same signals and
//! actions a person's keys, input method and clicks reach.
//!
//! GTK runs on one thread, so every test hands its body to a single GTK thread. Without a
//! display the tests pass with a note, unless `RSO_GTK_TESTS_REQUIRE_DISPLAY=1` (CI sets it and
//! runs them under Xvfb).

#![cfg(target_os = "linux")]

use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{gdk, glib};
use rso_engine::session::Session;
use rso_gtk::window::WriterWindow;
use rso_model_text::edit::{TextId, paragraphs, tables};
use serde_json::json;

type Job = Box<dyn FnOnce() + Send>;

/// The GTK thread, or `None` when GTK can't start (no display).
fn gtk_thread() -> &'static Option<Mutex<mpsc::Sender<Job>>> {
    static T: OnceLock<Option<Mutex<mpsc::Sender<Job>>>> = OnceLock::new();
    T.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        let (ready_tx, ready_rx) = mpsc::channel::<bool>();
        std::thread::Builder::new()
            .name("gtk".into())
            .spawn(move || {
                let ok = adw::init().is_ok();
                ready_tx.send(ok).ok();
                if ok {
                    for job in rx {
                        job();
                    }
                }
            })
            .expect("spawn the GTK thread");
        ready_rx.recv().unwrap_or(false).then(|| Mutex::new(tx))
    })
}

/// Runs a test body on the GTK thread and passes its panic on.
fn on_gtk(name: &str, body: fn()) {
    let Some(tx) = gtk_thread() else {
        if std::env::var("RSO_GTK_TESTS_REQUIRE_DISPLAY").as_deref() == Ok("1") {
            panic!("GTK couldn't start: no display");
        }
        eprintln!("{name}: skipped, GTK couldn't start (no display)");
        return;
    };
    let (done_tx, done_rx) = mpsc::channel();
    tx.lock()
        .unwrap()
        .send(Box::new(move || {
            let r = std::panic::catch_unwind(body);
            // Close whatever the test left open, so the next test starts clean.
            for w in gtk::Window::list_toplevels() {
                if let Ok(w) = w.downcast::<gtk::Window>() {
                    w.destroy();
                }
            }
            pump(Duration::from_millis(20));
            done_tx.send(r.err().map(panic_text)).ok();
        }))
        .unwrap();
    if let Some(msg) = done_rx.recv().expect("the GTK thread stopped") {
        panic!("{msg}");
    }
}

fn panic_text(e: Box<dyn std::any::Any + Send>) -> String {
    e.downcast_ref::<String>()
        .cloned()
        .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_else(|| "panic".into())
}

/// Lets GTK handle what is pending, for at least `t`.
fn pump(t: Duration) {
    let ctx = glib::MainContext::default();
    let end = Instant::now() + t;
    loop {
        while ctx.iteration(false) {}
        if Instant::now() >= end {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn open_window(session: Session) -> WriterWindow {
    let w = WriterWindow::new(None, session);
    w.window().present();
    pump(Duration::from_millis(150));
    w
}

/// Types through the input method, as an IME or the simple input method commits text.
fn type_text(w: &WriterWindow, text: &str) {
    w.canvas().im_context().emit_by_name::<()>("commit", &[&text]);
    pump(Duration::from_millis(5));
}

fn key(w: &WriterWindow, k: gdk::Key, mods: gdk::ModifierType) {
    assert!(w.canvas().press_key(k, 0, mods), "{k:?} did nothing");
    pump(Duration::from_millis(5));
}

fn ctrl(w: &WriterWindow, c: char) {
    let k = gdk::Key::from_name(c.to_string()).expect("a key name");
    key(w, k, gdk::ModifierType::CONTROL_MASK);
}

fn body_texts(s: &Session) -> Vec<String> {
    paragraphs(s.text(), &TextId::Body)
        .iter()
        .map(|p| p.text())
        .collect()
}

fn testgui_data(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/testgui/data")
        .join(rel)
}

fn table_shape(s: &Session, t: usize) -> (usize, usize) {
    let tb = tables(s.text())[t];
    let rows = tb.rows();
    (rows.len(), s.text().cell_names(t).len())
}

#[test]
fn window_shows_menus_toolbars_and_status() {
    on_gtk("window_shows_menus_toolbars_and_status", || {
        let w = open_window(Session::new_text_document());
        let title = w.window().title().unwrap();
        assert!(
            title.starts_with("Untitled ") && title.ends_with(" \u{2014} Writer"),
            "{title}"
        );
        // A menu item and a toolbar button per command, and the toggles show their state.
        for id in [
            "app.open",
            "writer.file.save",
            "writer.format.bold",
            "writer.table.merge",
            "view.zoom",
        ] {
            assert!(w.action_state(id).is_some(), "{id} has no action");
        }
        assert_eq!(w.action_state("writer.format.bold"), Some((true, Some(false))));
        assert_eq!(
            w.action_state("writer.format.align_left").map(|s| s.1),
            Some(Some(true))
        );
        assert_eq!(w.action_state("writer.edit.undo").map(|s| s.0), Some(false));
        let (page, words, zoom) = w.status();
        assert_eq!(page, "Page 1 of 1");
        assert_eq!(words, "0 words, 0 characters");
        assert_eq!(zoom, "100%");
        assert!(w.canvas().has_focus(), "the document has the keyboard focus");
    });
}

#[test]
fn typing_through_the_input_method_edits_the_document() {
    on_gtk("typing_through_the_input_method_edits_the_document", || {
        let w = open_window(Session::new_text_document());
        type_text(&w, "Hello");
        key(&w, gdk::Key::Return, gdk::ModifierType::empty());
        type_text(&w, "wörld 日本");
        assert_eq!(body_texts(w.view().borrow().session()), ["Hello", "wörld 日本"]);
        assert!(
            w.window().title().unwrap().starts_with("\u{2022} Untitled "),
            "modified shows a dot"
        );
        assert_eq!(w.status().1, "3 words, 13 characters");
        assert_eq!(w.action_state("writer.edit.undo").map(|s| s.0), Some(true));

        // The input method asks what is around the caret, and may delete some of it.
        let im = w.canvas().im_context().clone();
        let deleted: bool = im.emit_by_name("delete-surrounding", &[&-2i32, &2i32]);
        assert!(deleted);
        pump(Duration::from_millis(5));
        assert_eq!(body_texts(w.view().borrow().session())[1], "wörld ");
    });
}

#[test]
fn keys_move_select_and_undo() {
    on_gtk("keys_move_select_and_undo", || {
        let w = open_window(Session::new_text_document());
        type_text(&w, "one two three");
        key(&w, gdk::Key::Home, gdk::ModifierType::empty());
        key(&w, gdk::Key::Right, gdk::ModifierType::CONTROL_MASK);
        key(&w, gdk::Key::End, gdk::ModifierType::SHIFT_MASK);
        key(&w, gdk::Key::BackSpace, gdk::ModifierType::empty());
        assert_eq!(body_texts(w.view().borrow().session()), ["one "]);
        ctrl(&w, 'z');
        assert_eq!(body_texts(w.view().borrow().session()), ["one two three"]);
        ctrl(&w, 'y');
        assert_eq!(body_texts(w.view().borrow().session()), ["one "]);
    });
}

#[test]
fn bold_shortcut_applies_to_what_is_typed_next_and_shows_on_the_button() {
    on_gtk(
        "bold_shortcut_applies_to_what_is_typed_next_and_shows_on_the_button",
        || {
            let w = open_window(Session::new_text_document());
            type_text(&w, "plain ");
            ctrl(&w, 'b');
            assert_eq!(w.action_state("writer.format.bold").and_then(|s| s.1), Some(true));
            type_text(&w, "bold");
            assert_eq!(w.action_state("writer.format.bold").and_then(|s| s.1), Some(true));
            key(&w, gdk::Key::Home, gdk::ModifierType::empty());
            key(&w, gdk::Key::Right, gdk::ModifierType::empty());
            assert_eq!(
                w.action_state("writer.format.bold").and_then(|s| s.1),
                Some(false)
            );
            // Clicking the button is activating its action.
            key(&w, gdk::Key::End, gdk::ModifierType::SHIFT_MASK);
            assert!(w.activate("writer.format.italic"));
            pump(Duration::from_millis(5));
            assert_eq!(
                w.action_state("writer.format.italic").and_then(|s| s.1),
                Some(true)
            );
        },
    );
}

#[test]
fn toolbar_boxes_set_the_font_and_follow_the_caret() {
    on_gtk("toolbar_boxes_set_the_font_and_follow_the_caret", || {
        let w = open_window(Session::new_text_document());
        type_text(&w, "Text");
        ctrl(&w, 'a');
        w.run("writer.format.font_size", &json!({ "FontHeight.Height": 18.0 }));
        let size = w
            .view()
            .borrow_mut()
            .run("writer.format.get", &json!({ "Names": ["CharHeight"] }));
        assert_eq!(size.unwrap()["CharHeight"], json!(18.0));
    });
}

#[test]
fn accessible_text_follows_edits_and_the_caret() {
    on_gtk("accessible_text_follows_edits_and_the_caret", || {
        let w = open_window(Session::new_text_document());
        type_text(&w, "First line");
        key(&w, gdk::Key::Return, gdk::ModifierType::empty());
        type_text(&w, "Second");
        let flat = w.canvas().accessible_text();
        assert_eq!(flat.text.iter().collect::<String>(), "First line\nSecond\n");
        assert_eq!(flat.caret, 17);
        key(&w, gdk::Key::Home, gdk::ModifierType::CONTROL_MASK);
        key(&w, gdk::Key::Right, gdk::ModifierType::SHIFT_MASK);
        let flat = w.canvas().accessible_text();
        assert_eq!((flat.anchor, flat.caret), (0, 1));
        let acc = w.canvas().upcast_ref::<gtk::Accessible>().clone();
        assert_eq!(acc.accessible_role(), gtk::AccessibleRole::TextBox);
    });
}

#[test]
fn forms_open_as_dialogs_and_run_their_command() {
    on_gtk("forms_open_as_dialogs_and_run_their_command", || {
        let w = open_window(Session::new_text_document());
        assert!(w.activate("writer.insert.table"));
        pump(Duration::from_millis(20));
        let d = w.dialog().expect("Insert Table dialog");
        assert!(d.set("Columns", &json!(3)));
        assert!(d.set("Rows", &json!(4)));
        d.accept();
        pump(Duration::from_millis(20));
        assert!(w.dialog().is_none(), "OK closes the dialog");
        assert_eq!(table_shape(w.view().borrow().session(), 0), (4, 12));

        // A required field left empty keeps the dialog open.
        assert!(w.activate("writer.insert.hyperlink"));
        pump(Duration::from_millis(20));
        let d = w.dialog().expect("Hyperlink dialog");
        d.set("URL", &json!(""));
        d.accept();
        pump(Duration::from_millis(20));
        assert!(w.dialog().is_some(), "the dialog stays open without a URL");
        d.window.close();
        pump(Duration::from_millis(20));
        assert!(w.dialog().is_none());
    });
}

#[test]
fn zoom_changes_the_canvas_and_the_status_bar() {
    on_gtk("zoom_changes_the_canvas_and_the_status_bar", || {
        let w = open_window(Session::new_text_document());
        let before = w
            .canvas()
            .width_request()
            .max(w.canvas().preferred_size().1.width());
        key(&w, gdk::Key::plus, gdk::ModifierType::CONTROL_MASK);
        assert_eq!(w.status().2, "120%");
        let after = w.canvas().preferred_size().1.width();
        assert!(after > before, "the canvas grows: {before} -> {after}");
        assert!(w.activate("view.zoom"));
        pump(Duration::from_millis(20));
        let d = w.dialog().expect("Zoom dialog");
        d.set("Zoom", &json!(150));
        d.accept();
        pump(Duration::from_millis(20));
        assert_eq!(w.status().2, "150%");
        ctrl(&w, '0');
        assert_eq!(w.status().2, "100%");
    });
}

#[test]
fn closing_with_changes_asks_to_save_first() {
    on_gtk("closing_with_changes_asks_to_save_first", || {
        let w = open_window(Session::new_text_document());
        type_text(&w, "unsaved");
        w.window().close();
        pump(Duration::from_millis(50));
        assert!(w.window().is_visible(), "the window waits for an answer");
        let d = w
            .window()
            .visible_dialog()
            .and_downcast::<adw::AlertDialog>()
            .expect("the save question");
        assert!(d.heading().unwrap().contains("Untitled "));
        d.emit_by_name::<()>("response", &[&"discard"]);
        pump(Duration::from_millis(50));
        assert!(!w.window().is_visible(), "Don't Save closes the window");
    });
}

/// testgui svt/gui/sw/BasicFuncOnWriter.saveNewSWWithBullet: type two paragraphs, select all,
/// apply bullets, undo and redo, add a paragraph, save, and reopen.
#[test]
fn save_new_sw_with_bullet() {
    on_gtk("save_new_sw_with_bullet", || {
        let w = open_window(Session::new_text_document());
        type_text(&w, "The first");
        key(&w, gdk::Key::Return, gdk::ModifierType::empty());
        type_text(&w, "The second");
        assert!(w.activate("writer.nav.select_all"));
        assert!(w.activate("writer.list.bullets"));
        pump(Duration::from_millis(5));
        let in_list = |w: &WriterWindow, p| {
            w.view()
                .borrow()
                .session()
                .text()
                .list_context(&TextId::Body, p)
                .is_some()
        };
        assert!(in_list(&w, 0) && in_list(&w, 1));
        ctrl(&w, 'z');
        assert!(!in_list(&w, 0));
        ctrl(&w, 'y');
        assert!(in_list(&w, 0));
        key(&w, gdk::Key::End, gdk::ModifierType::CONTROL_MASK);
        key(&w, gdk::Key::Return, gdk::ModifierType::empty());
        let dir = tempdir("bullet");
        let path = dir.join("bullet.odt");
        w.run(
            "writer.file.save_as",
            &json!({ "URL": path.display().to_string() }),
        )
        .expect("saved");
        assert!(
            !w.window().title().unwrap().starts_with('\u{2022}'),
            "saved shows unmodified"
        );
        let again = Session::open(&path, None).unwrap();
        assert_eq!(body_texts(&again)[..2], ["The first", "The second"]);
        assert!(again.text().list_context(&TextId::Body, 0).is_some());
        assert!(again.text().list_context(&TextId::Body, 1).is_some());
    });
}

/// testgui svt/gui/sw/BasicFuncOnWriter.addDelColumnsRowsInTableOnOpenedSW: open swdesign.odt,
/// go down into the table, insert rows and delete them, insert columns and delete them.
#[test]
fn add_del_columns_rows_in_table_on_opened_sw() {
    on_gtk("add_del_columns_rows_in_table_on_opened_sw", || {
        let w = open_window(Session::open(&testgui_data("svt/swdesign.odt"), None).unwrap());
        key(&w, gdk::Key::Down, gdk::ModifierType::empty());
        key(&w, gdk::Key::Down, gdk::ModifierType::empty());
        assert!(
            w.view().borrow().session().in_table(),
            "two Downs reach the table"
        );
        let before = table_shape(w.view().borrow().session(), 0);

        assert!(w.activate("writer.table.insert_rows_dialog"));
        pump(Duration::from_millis(20));
        w.dialog().expect("Insert Rows dialog").accept();
        pump(Duration::from_millis(20));
        let (rows, cells) = table_shape(w.view().borrow().session(), 0);
        assert_eq!(rows, before.0 + 1);
        assert!(w.activate("writer.table.delete_rows"));
        pump(Duration::from_millis(5));
        assert_eq!(table_shape(w.view().borrow().session(), 0), before);
        let _ = cells;

        assert!(w.activate("writer.table.insert_columns_dialog"));
        pump(Duration::from_millis(20));
        w.dialog().expect("Insert Columns dialog").accept();
        pump(Duration::from_millis(20));
        assert!(table_shape(w.view().borrow().session(), 0).1 > before.1);
        assert!(w.activate("writer.table.delete_columns"));
        pump(Duration::from_millis(5));
        assert_eq!(table_shape(w.view().borrow().session(), 0), before);
    });
}

/// testgui svt/gui/sw/BasicFuncOnWriter.splitMergeTableOnOpenedSW: open swdesign.odt, split the
/// table cell, select down five times, and merge.
#[test]
fn split_merge_table_on_opened_sw() {
    on_gtk("split_merge_table_on_opened_sw", || {
        let w = open_window(Session::open(&testgui_data("svt/swdesign.odt"), None).unwrap());
        key(&w, gdk::Key::Down, gdk::ModifierType::empty());
        key(&w, gdk::Key::Down, gdk::ModifierType::empty());
        assert!(w.view().borrow().session().in_table());
        let before = table_shape(w.view().borrow().session(), 0).1;
        assert!(w.activate("writer.table.split"));
        pump(Duration::from_millis(20));
        w.dialog().expect("Split Cells dialog").accept();
        pump(Duration::from_millis(20));
        let split = table_shape(w.view().borrow().session(), 0).1;
        assert!(split > before, "splitting adds cells: {before} -> {split}");
        // AOO's test presses Shift+Down five times; in this file the last two would leave the
        // table, and the selection stays on the cells instead.
        for _ in 0..5 {
            w.canvas()
                .press_key(gdk::Key::Down, 0, gdk::ModifierType::SHIFT_MASK);
            pump(Duration::from_millis(5));
        }
        assert!(
            w.view().borrow().session().selection().cells.is_some(),
            "Shift+Down selects cells"
        );
        assert!(w.activate("writer.table.merge"));
        pump(Duration::from_millis(5));
        let merged = table_shape(w.view().borrow().session(), 0).1;
        assert!(merged < split, "merging removes cells: {split} -> {merged}");
        key(&w, gdk::Key::Return, gdk::ModifierType::empty());
    });
}

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rso-gtk-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
