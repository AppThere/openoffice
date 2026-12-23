//! The Insert menu: tables, bookmarks, links, fields, notes and comments
//! (`sw/source/ui/shells/textsh.cxx`, `textfld.cxx`).

use rso_model_core::{Element, Value as MV};
use rso_model_text::edit::{Cursor, TextId};
use serde_json::{Value, json};

use super::{def, failed, invalid, now, ok};
use crate::session::Session;
use crate::{CommandError, CommandSpec};

pub(crate) fn commands() -> Vec<CommandSpec<Session>> {
    const I: &str = "Insert";
    const F: &str = "Insert/Fields";
    vec![
        def(
            "writer.insert.table",
            "Table",
            ".uno:InsertTable",
            "Table/Insert",
            insert_table,
        )
        .key("Ctrl+F12")
        .param("Columns", "number", "Columns (default 2).")
        .param("Rows", "number", "Rows (default 2).")
        .param("TableName", "string", "A name for the table (default TableN).")
        .done(),
        def(
            "writer.insert.bookmark",
            "Bookmark",
            ".uno:InsertBookmark",
            I,
            |s, p| {
                const ID: &str = "writer.insert.bookmark";
                let taken = s.doc.text.bookmark_names();
                let name = match p["Bookmark"].as_str() {
                    Some(n) if taken.iter().any(|t| t == n) => {
                        return Err(invalid(ID, format!("there is already a bookmark named `{n}`")));
                    }
                    Some(n) => n.to_string(),
                    None => (1..)
                        .map(|i| format!("Bookmark {i}"))
                        .find(|n| !taken.contains(n))
                        .unwrap_or_default(),
                };
                let c = s.sel.cursor.clone();
                s.doc.text.insert_bookmark(&c, &name).map_err(|e| failed(ID, e))?;
                Ok(json!({ "name": name }))
            },
        )
        .param("Bookmark", "string", "The bookmark's name (default Bookmark N).")
        .done(),
        def(
            "writer.insert.hyperlink",
            "Hyperlink",
            ".uno:SetHyperlink",
            I,
            hyperlink,
        )
        .required("Hyperlink.URL", "string", "Where the link goes.")
        .param(
            "Hyperlink.Text",
            "string",
            "Text to insert as the link; leave out to link the selection.",
        )
        .param("Hyperlink.Target", "string", "The frame to open it in.")
        .param("Hyperlink.Name", "string", "The link's name.")
        .done(),
        def("writer.insert.date", "Date", ".uno:InsertDateField", F, |s, _| {
            s.field("writer.insert.date", "DateTime", vec![("IsDate", MV::Bool(true))])
        })
        .done(),
        def("writer.insert.time", "Time", ".uno:InsertTimeField", F, |s, _| {
            s.field(
                "writer.insert.time",
                "DateTime",
                vec![("IsDate", MV::Bool(false))],
            )
        })
        .done(),
        def(
            "writer.insert.page_number",
            "Page Number",
            ".uno:InsertPageNumberField",
            F,
            |s, _| s.field("writer.insert.page_number", "PageNumber", vec![]),
        )
        .done(),
        def(
            "writer.insert.page_count",
            "Page Count",
            ".uno:InsertPageCountField",
            F,
            |s, _| s.field("writer.insert.page_count", "PageCount", vec![]),
        )
        .done(),
        def(
            "writer.insert.title",
            "Title",
            ".uno:InsertTitleField",
            F,
            |s, _| s.field("writer.insert.title", "docinfo.Title", vec![]),
        )
        .done(),
        def(
            "writer.insert.subject",
            "Subject",
            ".uno:InsertTopicField",
            F,
            |s, _| s.field("writer.insert.subject", "docinfo.Subject", vec![]),
        )
        .done(),
        def(
            "writer.insert.author",
            "Author",
            ".uno:InsertAuthorField",
            F,
            |s, _| s.field("writer.insert.author", "Author", vec![]),
        )
        .done(),
        def(
            "writer.insert.footnote",
            "Footnote",
            ".uno:InsertFootnote",
            I,
            |s, p| s.note(false, p),
        )
        .param("Text", "string", "The note's text.")
        .done(),
        def(
            "writer.insert.endnote",
            "Endnote",
            ".uno:InsertEndnote",
            I,
            |s, p| s.note(true, p),
        )
        .param("Text", "string", "The note's text.")
        .done(),
        def(
            "writer.insert.comment",
            "Comment",
            ".uno:InsertAnnotation",
            I,
            comment,
        )
        .key("Ctrl+Alt+C")
        .param("Text", "string", "The comment.")
        .param("Author", "string", "Who wrote it (default the session's author).")
        .param("Date", "string", "When, as an ISO date and time (default now).")
        .done(),
    ]
}

fn insert_table(s: &mut Session, p: &Value) -> Result<Value, CommandError> {
    const ID: &str = "writer.insert.table";
    let cols = p["Columns"].as_u64().unwrap_or(2) as usize;
    let rows = p["Rows"].as_u64().unwrap_or(2) as usize;
    if cols == 0 || rows == 0 || cols > 64 || rows > 4096 {
        return Err(invalid(ID, "a table has 1 to 64 columns and at least one row"));
    }
    if s.has_selection() {
        s.delete_selection().map_err(|e| failed(ID, e))?;
    }
    let c = s.sel.cursor.clone();
    let t = s
        .doc
        .text
        .insert_table(&c, rows, cols)
        .map_err(|e| failed(ID, e))?;
    if let Some(name) = p["TableName"].as_str() {
        s.doc.text.set_table_name(t, name).map_err(|e| invalid(ID, e))?;
    }
    s.doc.text.ensure_paragraph_after(t).map_err(|e| failed(ID, e))?;
    s.set_cursor(Cursor::new(TextId::Cell {
        table: t,
        cell: "A1".into(),
    }));
    let name = rso_model_text::edit::tables(&s.doc.text)
        .get(t)
        .and_then(|t| t.name().map(str::to_string));
    Ok(json!({ "table": name }))
}

fn hyperlink(s: &mut Session, p: &Value) -> Result<Value, CommandError> {
    const ID: &str = "writer.insert.hyperlink";
    let url = p["Hyperlink.URL"].as_str().unwrap_or_default();
    if url.is_empty() {
        return Err(invalid(ID, "a link needs a URL"));
    }
    let text = p["Hyperlink.Text"].as_str().map(str::to_string);
    if text.is_some() || !s.has_selection() {
        let t = text.unwrap_or_else(|| url.to_string());
        let from = s.sel.cursor.range().0;
        s.type_text(&t).map_err(|e| failed(ID, e))?;
        s.sel.cursor.anchor = from;
    }
    let c = s.sel.cursor.clone();
    s.doc
        .text
        .set_property(&c, "HyperLinkURL", &MV::Str(url.into()))
        .map_err(|e| failed(ID, e))?;
    for (arg, prop) in [
        ("Hyperlink.Target", "HyperLinkTarget"),
        ("Hyperlink.Name", "HyperLinkName"),
    ] {
        if let Some(v) = p[arg].as_str() {
            s.doc
                .text
                .set_property(&c, prop, &MV::Str(v.into()))
                .map_err(|e| failed(ID, e))?;
        }
    }
    s.sel.cursor.collapse_to_end();
    ok()
}

fn comment(s: &mut Session, p: &Value) -> Result<Value, CommandError> {
    const ID: &str = "writer.insert.comment";
    let author = p["Author"]
        .as_str()
        .map_or_else(|| s.author.clone(), str::to_string);
    let date = p["Date"].as_str().map_or_else(now, str::to_string);
    let mut e = Element::new("office:annotation");
    e.children
        .push(Element::new("dc:creator").with_text(&author).into());
    e.children.push(Element::new("dc:date").with_text(&date).into());
    for line in p["Text"].as_str().unwrap_or_default().split('\n') {
        e.children.push(Element::new("text:p").with_text(line).into());
    }
    s.sel.cursor.collapse_to_end();
    let mut c = s.sel.cursor.clone();
    s.doc
        .text
        .insert_atom(&mut c, e, false)
        .map_err(|e| failed(ID, e))?;
    s.set_cursor(c);
    ok()
}

impl Session {
    fn field(&mut self, id: &str, service: &str, props: Vec<(&str, MV)>) -> Result<Value, CommandError> {
        if self.has_selection() {
            self.delete_selection().map_err(|e| failed(id, e))?;
        }
        let mut c = self.sel.cursor.clone();
        self.doc
            .text
            .insert_field(&mut c, service, &props, false)
            .map_err(|e| failed(id, e))?;
        c.collapse_to_end();
        self.set_cursor(c);
        ok()
    }

    /// A footnote or endnote at the cursor, numbered after the notes of its kind before it.
    fn note(&mut self, endnote: bool, p: &Value) -> Result<Value, CommandError> {
        let id = if endnote {
            "writer.insert.endnote"
        } else {
            "writer.insert.footnote"
        };
        let class = if endnote { "endnote" } else { "footnote" };
        let existing = count_notes(&self.doc.text.body, class);
        let n = existing + 1;
        let mut note = Element::new("text:note")
            .with_attr("text:id", format!("{}{}", if endnote { "edn" } else { "ftn" }, n))
            .with_attr("text:note-class", class);
        note.children
            .push(Element::new("text:note-citation").with_text(n.to_string()).into());
        let mut body = Element::new("text:note-body");
        let style = if endnote { "Endnote" } else { "Footnote" };
        body.children.push(
            Element::new("text:p")
                .with_attr("text:style-name", style)
                .with_text(p["Text"].as_str().unwrap_or_default())
                .into(),
        );
        note.children.push(body.into());
        self.sel.cursor.collapse_to_end();
        let mut c = self.sel.cursor.clone();
        self.doc
            .text
            .insert_atom(&mut c, note, false)
            .map_err(|e| failed(id, e))?;
        self.set_cursor(c);
        Ok(json!({ "number": n }))
    }
}

fn count_notes(blocks: &[rso_model_text::model::Block], class: &str) -> usize {
    use rso_model_text::model::{Block, Inline};
    fn inl(content: &[Inline], class: &str) -> usize {
        content
            .iter()
            .map(|i| match i {
                Inline::Atom(e) if e.is("text:note") && e.attr("text:note-class") == Some(class) => 1,
                Inline::Span(s) => inl(&s.content, class),
                _ => 0,
            })
            .sum()
    }
    blocks
        .iter()
        .map(|b| match b {
            Block::Para(p) => inl(&p.content, class),
            Block::List(l) => l.items.iter().map(|i| count_notes(&i.blocks, class)).sum(),
            Block::Section(s) => count_notes(&s.blocks, class),
            Block::Table(t) => t
                .rows()
                .iter()
                .flat_map(|r| r.cells())
                .map(|c| count_notes(&c.blocks, class))
                .sum(),
            Block::Other(_) => 0,
        })
        .sum()
}
