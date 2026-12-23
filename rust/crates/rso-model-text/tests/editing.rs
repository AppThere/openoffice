//! Cursor travel through tables, table merge/split/convert, and tracked changes, on the
//! model alone.

use rso_model_core::Element;
use rso_model_text::edit::{Pos, TextId};
use rso_model_text::flow::{self, Line};
use rso_model_text::model::TextDocument;
use rso_model_text::redline::ChangeKind;

fn doc(text: &str) -> TextDocument {
    let mut d = TextDocument::default();
    d.content.root = Element::new("office:document-content");
    d.styles.root = Element::new("office:document-styles").with_child(Element::new("office:styles"));
    d.set_string(&TextId::Body, text).unwrap();
    d
}

fn cell(name: &str) -> TextId {
    TextId::Cell {
        table: 0,
        cell: name.into(),
    }
}

/// "a", a 2x2 table, "b".
fn with_table() -> TextDocument {
    let mut d = doc("a\rb");
    let mut c = d.create_cursor();
    c.goto_next_paragraph(&d, false);
    d.insert_table(&c, 2, 2).unwrap();
    d
}

#[test]
fn lines_run_through_table_cells() {
    let d = with_table();
    let ls = flow::lines(&d);
    let names: Vec<String> = ls
        .iter()
        .map(|l| match &l.text {
            TextId::Body => format!("body{}", l.para),
            TextId::Cell { cell, .. } => cell.clone(),
        })
        .collect();
    assert_eq!(names, ["body0", "A1", "B1", "A2", "B2", "body1"]);
}

#[test]
fn up_and_down_move_between_rows() {
    let d = with_table();
    let down = flow::vertical(&d, &cell("B1"), 0, false).unwrap();
    assert_eq!(
        down,
        Line {
            text: cell("B2"),
            para: 0
        }
    );
    let out = flow::vertical(&d, &cell("B2"), 0, false).unwrap();
    assert_eq!(
        out,
        Line {
            text: TextId::Body,
            para: 1
        }
    );
    let into = flow::vertical(&d, &TextId::Body, 1, true).unwrap();
    assert_eq!(into.text, cell("A2"));
    let above = flow::vertical(&d, &cell("A1"), 0, true).unwrap();
    assert_eq!(
        above,
        Line {
            text: TextId::Body,
            para: 0
        }
    );
}

#[test]
fn split_and_merge_cells() {
    let mut d = with_table();
    d.split_cell(0, 0, 0, 2, false).unwrap();
    let g = d.table_grid(0).unwrap();
    assert_eq!((g.cols, g.rows), (2, 3));
    assert_eq!(g.span(1, 0), (1, 2), "B1 now spans the new row");
    d.split_cell(0, 0, 0, 2, true).unwrap();
    let g = d.table_grid(0).unwrap();
    assert_eq!((g.cols, g.rows), (3, 3));
    // Six cells: two from A1's row split, then A1 split again, B1, the new A-row cell, A2, B2.
    assert_eq!(flow::lines(&d).len() - 2, 6);
    d.merge_cells(0, (0, 2), (2, 2)).unwrap();
    assert_eq!(d.table_grid(0).unwrap().span(0, 2), (3, 1));
}

#[test]
fn table_to_text_and_back() {
    let mut d = with_table();
    for (name, v) in [("A1", "1"), ("B1", "2"), ("A2", "3"), ("B2", "4")] {
        d.set_string(&cell(name), v).unwrap();
    }
    let (_, first, count) = d.table_to_text(0, "\t").unwrap();
    assert_eq!((first, count), (1, 2));
    assert_eq!(d.get_string(&TextId::Body), "a\n1\t2\n3\t4\nb");
    let t = d.text_to_table(&TextId::Body, 1, 2, '\t').unwrap();
    assert_eq!(d.cells_text(t, (0, 0), (1, 1)), "1\t2\n3\t4\n");
    assert_eq!(d.get_string(&TextId::Body), "a\nb");
}

#[test]
fn tracked_insertion_and_deletion() {
    let mut d = doc("hello world");
    d.set_track_changes(true);
    assert!(d.track_changes());
    let mut c = d.create_cursor();
    c.goto_end_of_paragraph(&d, false);
    let from = c.point;
    d.insert_string(&mut c, "!", false).unwrap();
    d.record_insertion(&TextId::Body, from, c.point, "Kim", "2026-01-01T00:00:00")
        .unwrap();
    let ch = d.changes();
    assert_eq!(ch.len(), 1);
    assert_eq!(ch[0].kind, ChangeKind::Insertion);
    assert_eq!(ch[0].text, "!");

    // Someone else deletes "hello ".
    let mut c = d.create_cursor();
    c.go_right(&d, 6, true);
    d.delete_tracked(&mut c, "Lee", "2026-01-02T00:00:00").unwrap();
    assert_eq!(d.get_string(&TextId::Body), "world!");
    let ch = d.changes();
    assert_eq!(ch.len(), 2);
    assert_eq!(
        (ch[1].kind, ch[1].text.as_str()),
        (ChangeKind::Deletion, "hello ")
    );

    let del = ch[1].id.clone();
    d.reject_change(&del).unwrap();
    assert_eq!(d.get_string(&TextId::Body), "hello world!");
    let ins = ch[0].id.clone();
    d.reject_change(&ins).unwrap();
    assert_eq!(d.get_string(&TextId::Body), "hello world");
    assert!(d.changes().is_empty());
}

#[test]
fn accepting_keeps_the_text() {
    let mut d = doc("abc");
    d.set_track_changes(true);
    let mut c = d.create_cursor();
    c.go_right(&d, 1, true);
    d.delete_tracked(&mut c, "Kim", "2026-01-01T00:00:00").unwrap();
    assert!(d.change_at(&TextId::Body, Pos { para: 0, offset: 0 }).is_some());
    d.accept_all_changes();
    assert_eq!(d.get_string(&TextId::Body), "bc");
    assert!(d.changes().is_empty());
}
