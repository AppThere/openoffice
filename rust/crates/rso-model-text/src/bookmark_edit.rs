//! Bookmarks, as `SwXBookmark` and `XBookmarksSupplier` offer them: a named point
//! (`text:bookmark`) or range (`text:bookmark-start` … `text:bookmark-end`) in the text.

use rso_model_core::xml::Element;

use crate::edit::{Cursor, EditError, Pos, TextId, paragraphs};
use crate::model::Inline;

/// Where each bookmark element sits: its paragraph, offset and element.
fn marks(doc: &crate::model::TextDocument, text: &TextId) -> Vec<(Pos, Element)> {
    fn walk(content: &[Inline], para: usize, offset: &mut usize, out: &mut Vec<(Pos, Element)>) {
        for i in content {
            match i {
                Inline::Span(s) => walk(&s.content, para, offset, out),
                Inline::Atom(e)
                    if e.is("text:bookmark") || e.is("text:bookmark-start") || e.is("text:bookmark-end") =>
                {
                    out.push((
                        Pos {
                            para,
                            offset: *offset,
                        },
                        e.clone(),
                    ));
                }
                other => *offset += other.width(),
            }
        }
    }
    let mut out = Vec::new();
    for (para, p) in paragraphs(doc, text).into_iter().enumerate() {
        let mut offset = 0;
        walk(&p.content, para, &mut offset, &mut out);
    }
    out
}

impl crate::model::TextDocument {
    /// Inserts a bookmark called `name` over the cursor's selection, or at the cursor when
    /// nothing is selected.
    pub fn insert_bookmark(&mut self, c: &Cursor, name: &str) -> Result<(), EditError> {
        if self.bookmark_names().iter().any(|n| n == name) {
            return Err(EditError::BadValue {
                name: "bookmark name".into(),
                value: name.into(),
            });
        }
        let (s, e) = c.range();
        let at = |p: Pos| Cursor {
            text: c.text.clone(),
            anchor: p,
            point: p,
        };
        if s == e {
            let mark = Element::new("text:bookmark").with_attr("text:name", name);
            return self.insert_atom(&mut at(s), mark, false);
        }
        // The end first, so the start's position stays put.
        let end = Element::new("text:bookmark-end").with_attr("text:name", name);
        self.insert_atom(&mut at(e), end, false)?;
        let start = Element::new("text:bookmark-start").with_attr("text:name", name);
        self.insert_atom(&mut at(s), start, false)
    }

    /// The names of the body's bookmarks, in the order they start.
    pub fn bookmark_names(&self) -> Vec<String> {
        marks(self, &TextId::Body)
            .into_iter()
            .filter(|(_, e)| !e.is("text:bookmark-end"))
            .filter_map(|(_, e)| e.attr("text:name").map(str::to_string))
            .collect()
    }

    /// The text a bookmark covers (`getAnchor().getString()`), paragraphs joined with `\n`.
    pub fn bookmark_text(&self, name: &str) -> Option<String> {
        let ms = marks(self, &TextId::Body);
        let find = |kind: &str| {
            ms.iter()
                .find(|(_, e)| e.is(kind) && e.attr("text:name") == Some(name))
                .map(|(p, _)| *p)
        };
        if find("text:bookmark").is_some() {
            return Some(String::new());
        }
        let (s, e) = (find("text:bookmark-start")?, find("text:bookmark-end")?);
        let c = Cursor {
            text: TextId::Body,
            anchor: s,
            point: e.max(s),
        };
        Some(self.selected_string(&c))
    }

    /// Removes a bookmark, leaving its text.
    pub fn remove_bookmark(&mut self, name: &str) -> bool {
        fn strip(content: &mut Vec<Inline>, name: &str) -> bool {
            let before = content.len();
            content.retain(|i| {
                !matches!(i, Inline::Atom(e)
                    if (e.is("text:bookmark") || e.is("text:bookmark-start") || e.is("text:bookmark-end"))
                        && e.attr("text:name") == Some(name))
            });
            let mut changed = content.len() != before;
            for i in content.iter_mut() {
                if let Inline::Span(s) = i {
                    changed |= strip(&mut s.content, name);
                }
            }
            changed
        }
        let mut changed = false;
        crate::edit::for_each_paragraph_mut(self, &TextId::Body, &mut |p| {
            changed |= strip(&mut p.content, name)
        });
        changed
    }
}
