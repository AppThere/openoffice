//! Tracked changes, kept the way ODF and Writer keep them (`sw/source/core/doc/docredln.cxx`,
//! `xmloff/source/text/XMLRedlineExport.cxx`).
//!
//! The body always shows the text with every change made. A `text:tracked-changes` element
//! holds one `text:changed-region` per change, with who made it and when. An insertion is
//! marked in the text by `text:change-start` and `text:change-end`; a deletion leaves a
//! `text:change` mark where the text was, and its region keeps the deleted paragraphs.
//! Accepting a change drops its marks and region; rejecting one takes an insertion out or puts
//! deleted text back.

use rso_model_core::xml::{Element, Node};

use crate::edit::{
    Cursor, EditError, Item, Leaf, Pos, TextId, insert_items, leaves, paragraphs, paragraphs_mut, regroup,
};
use crate::model::{Block, Inline, Paragraph, SPAN_ELEMENTS, Span, TextDocument, collapse_into};

const TRACKED: &str = "text:tracked-changes";

/// What kind of change a region records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Insertion,
    Deletion,
    Format,
}

/// One tracked change, as Edit > Changes > Manage lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub id: String,
    pub kind: ChangeKind,
    pub author: String,
    pub date: String,
    /// The inserted or deleted text.
    pub text: String,
}

fn tracked(doc: &TextDocument) -> Option<&Element> {
    doc.body.iter().find_map(|b| match b {
        Block::Other(e) if e.is(TRACKED) => Some(e),
        _ => None,
    })
}

fn tracked_mut(doc: &mut TextDocument) -> &mut Element {
    let at = doc
        .body
        .iter()
        .position(|b| matches!(b, Block::Other(e) if e.is(TRACKED)));
    let idx = match at {
        Some(i) => i,
        None => {
            // Writer writes it first in the body, before the declarations.
            doc.body.insert(0, Block::Other(Element::new(TRACKED)));
            0
        }
    };
    match &mut doc.body[idx] {
        Block::Other(e) => e,
        _ => unreachable!("just found or made"),
    }
}

fn region_kind(r: &Element) -> Option<(ChangeKind, &Element)> {
    r.elements().find_map(|e| match e.name.as_str() {
        "text:insertion" => Some((ChangeKind::Insertion, e)),
        "text:deletion" => Some((ChangeKind::Deletion, e)),
        "text:format-change" => Some((ChangeKind::Format, e)),
        _ => None,
    })
}

fn region_id(r: &Element) -> &str {
    r.attr("text:id").or_else(|| r.attr("xml:id")).unwrap_or_default()
}

fn info(kind: &Element) -> (String, String) {
    let ci = kind.child("office:change-info");
    (
        ci.and_then(|c| c.child("dc:creator"))
            .map(Element::text)
            .unwrap_or_default(),
        ci.and_then(|c| c.child("dc:date"))
            .map(Element::text)
            .unwrap_or_default(),
    )
}

fn change_info(author: &str, date: &str) -> Element {
    Element::new("office:change-info")
        .with_child(Element::new("dc:creator").with_text(author))
        .with_child(Element::new("dc:date").with_text(date))
}

/// A mark atom with a change id.
fn mark(name: &str, id: &str) -> Element {
    Element::new(name).with_attr("text:change-id", id)
}

fn is_mark(l: &Leaf, name: &str, id: &str) -> bool {
    matches!(&l.item, Item::Atom(e) if e.is(name) && e.attr("text:change-id") == Some(id))
}

fn is_change_mark(l: &Leaf) -> bool {
    matches!(&l.item, Item::Atom(e) if matches!(e.name.as_str(), "text:change" | "text:change-start" | "text:change-end"))
}

/// Where a mark is: its text, paragraph and offset.
fn find_mark(doc: &TextDocument, name: &str, id: &str) -> Option<(TextId, Pos)> {
    for line in crate::flow::lines(doc) {
        let ps = paragraphs(doc, &line.text);
        let p = ps.get(line.para)?;
        let mut off = 0;
        for l in leaves(p) {
            if is_mark(&l, name, id) {
                return Some((
                    line.text.clone(),
                    Pos {
                        para: line.para,
                        offset: off,
                    },
                ));
            }
            off += l.width();
        }
    }
    None
}

fn remove_marks(doc: &mut TextDocument, id: &str) {
    for line in crate::flow::lines(doc) {
        let mut ps = paragraphs_mut(doc, &line.text);
        let Some(p) = ps.get_mut(line.para) else { continue };
        let ls = leaves(p);
        if ls.iter().any(
            |l| matches!(&l.item, Item::Atom(e) if e.attr("text:change-id") == Some(id) && is_change_mark(l)),
        ) {
            let kept: Vec<Leaf> = ls
                .into_iter()
                .filter(|l| {
                    !(is_change_mark(l)
                        && matches!(&l.item, Item::Atom(e) if e.attr("text:change-id") == Some(id)))
                })
                .collect();
            p.content = regroup(&kept, 0);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Paragraph content as XML, for the deleted text a region keeps

fn write_inlines(content: &[Inline], out: &mut Element, prev_space: &mut bool) {
    for i in content {
        match i {
            Inline::Text(t) => {
                let mut run = String::new();
                let mut spaces = 0usize;
                let flush_spaces =
                    |out: &mut Element, run: &mut String, spaces: &mut usize, prev: &mut bool| {
                        if *spaces == 0 {
                            return;
                        }
                        let mut n = *spaces;
                        if !*prev {
                            run.push(' ');
                            n -= 1;
                        }
                        if !run.is_empty() {
                            out.children.push(Node::Text(std::mem::take(run)));
                        }
                        if n > 0 {
                            let mut s = Element::new("text:s");
                            if n > 1 {
                                s.set_attr("text:c", n.to_string());
                            }
                            out.children.push(Node::Element(s));
                        }
                        *prev = true;
                        *spaces = 0;
                    };
                for ch in t.chars() {
                    if ch == ' ' {
                        spaces += 1;
                    } else {
                        flush_spaces(out, &mut run, &mut spaces, prev_space);
                        run.push(ch);
                        *prev_space = false;
                    }
                }
                flush_spaces(out, &mut run, &mut spaces, prev_space);
                if !run.is_empty() {
                    out.children.push(Node::Text(run));
                }
            }
            Inline::Tab => {
                out.children.push(Node::Element(Element::new("text:tab")));
                *prev_space = false;
            }
            Inline::LineBreak => {
                out.children.push(Node::Element(Element::new("text:line-break")));
                *prev_space = false;
            }
            Inline::Span(s) => {
                let mut e = Element::new(s.name.clone());
                for (k, v) in &s.attrs {
                    e.set_attr(k.clone(), v.clone());
                }
                write_inlines(&s.content, &mut e, prev_space);
                out.children.push(Node::Element(e));
            }
            Inline::Atom(a) => {
                out.children.push(Node::Element(a.clone()));
                *prev_space = false;
            }
        }
    }
}

fn paragraph_element(p: &Paragraph) -> Element {
    let mut e = Element::new(if p.heading { "text:h" } else { "text:p" });
    for (k, v) in &p.attrs {
        e.set_attr(k.clone(), v.clone());
    }
    // A paragraph starts as if after a space: leading spaces need `text:s`.
    let mut prev = true;
    write_inlines(&p.content, &mut e, &mut prev);
    e
}

fn read_inlines(e: &Element, out: &mut Vec<Inline>, prev_space: &mut bool) {
    for c in &e.children {
        match c {
            Node::Text(t) => {
                let mut s = String::new();
                collapse_into(t, &mut s, prev_space);
                if !s.is_empty() {
                    if let Some(Inline::Text(prev)) = out.last_mut() {
                        prev.push_str(&s);
                    } else {
                        out.push(Inline::Text(s));
                    }
                }
            }
            Node::Element(ch) => match ch.name.as_str() {
                "text:s" => {
                    let n = ch.attr("text:c").and_then(|v| v.parse().ok()).unwrap_or(1usize);
                    let s = " ".repeat(n);
                    if let Some(Inline::Text(prev)) = out.last_mut() {
                        prev.push_str(&s);
                    } else {
                        out.push(Inline::Text(s));
                    }
                    *prev_space = true;
                }
                "text:tab" => {
                    out.push(Inline::Tab);
                    *prev_space = false;
                }
                "text:line-break" => {
                    out.push(Inline::LineBreak);
                    *prev_space = false;
                }
                n if SPAN_ELEMENTS.contains(&n) => {
                    let mut content = Vec::new();
                    read_inlines(ch, &mut content, prev_space);
                    out.push(Inline::Span(Span {
                        name: ch.name.clone(),
                        attrs: ch.attrs.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                        content,
                    }));
                }
                _ => {
                    out.push(Inline::Atom(ch.clone()));
                    *prev_space = false;
                }
            },
            _ => {}
        }
    }
}

fn read_paragraph_element(e: &Element) -> Paragraph {
    let mut content = Vec::new();
    let mut prev = true;
    read_inlines(e, &mut content, &mut prev);
    Paragraph {
        heading: e.is("text:h"),
        attrs: e.attrs.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        content,
    }
}

impl TextDocument {
    /// Whether changes are being recorded (Edit > Changes > Record).
    pub fn track_changes(&self) -> bool {
        // ODF's default for `text:track-changes` is true once the element is there.
        tracked(self).is_some_and(|t| t.attr("text:track-changes") != Some("false"))
    }

    /// Starts or stops recording changes.
    pub fn set_track_changes(&mut self, on: bool) {
        if !on && tracked(self).is_none() {
            return;
        }
        let t = tracked_mut(self);
        t.set_attr("text:track-changes", if on { "true" } else { "false" });
    }

    /// The changes recorded so far, in the order they were made.
    pub fn changes(&self) -> Vec<Change> {
        let Some(t) = tracked(self) else { return vec![] };
        t.elements()
            .filter(|r| r.is("text:changed-region"))
            .filter_map(|r| {
                let (kind, k) = region_kind(r)?;
                let (author, date) = info(k);
                let id = region_id(r).to_string();
                let text = match kind {
                    ChangeKind::Deletion => k
                        .elements()
                        .filter(|e| e.is("text:p") || e.is("text:h"))
                        .map(|e| read_paragraph_element(e).text())
                        .collect::<Vec<_>>()
                        .join("\n"),
                    ChangeKind::Insertion => self.inserted_text(&id).unwrap_or_default(),
                    ChangeKind::Format => String::new(),
                };
                Some(Change {
                    id,
                    kind,
                    author,
                    date,
                    text,
                })
            })
            .collect()
    }

    fn insertion_range(&self, id: &str) -> Option<Cursor> {
        let (t1, start) = find_mark(self, "text:change-start", id)?;
        let (t2, end) = find_mark(self, "text:change-end", id)?;
        (t1 == t2).then_some(Cursor {
            text: t1,
            anchor: start,
            point: end,
        })
    }

    fn inserted_text(&self, id: &str) -> Option<String> {
        self.insertion_range(id).map(|c| self.selected_string(&c))
    }

    fn new_change_id(&self) -> String {
        let used: Vec<String> = tracked(self)
            .map(|t| {
                t.elements()
                    .filter(|r| r.is("text:changed-region"))
                    .map(|r| region_id(r).to_string())
                    .collect()
            })
            .unwrap_or_default();
        (1..)
            .map(|i| format!("ct{i}"))
            .find(|n| !used.contains(n))
            .expect("ids run out never")
    }

    fn region_mut(&mut self, id: &str) -> Option<&mut Element> {
        tracked_mut(self)
            .elements_mut()
            .find(|r| r.is("text:changed-region") && region_id(r) == id)
    }

    fn add_region(&mut self, id: &str, kind: Element) {
        let r = Element::new("text:changed-region")
            .with_attr("text:id", id)
            .with_child(kind);
        tracked_mut(self).children.push(Node::Element(r));
    }

    fn remove_region(&mut self, id: &str) {
        let t = tracked_mut(self);
        t.children
            .retain(|n| !matches!(n, Node::Element(r) if r.is("text:changed-region") && region_id(r) == id));
    }

    fn region_author(&self, id: &str) -> Option<(ChangeKind, String)> {
        let r = tracked(self)?
            .elements()
            .find(|r| r.is("text:changed-region") && region_id(r) == id)?;
        let (k, e) = region_kind(r)?;
        Some((k, info(e).0))
    }

    /// Records that `from..to` of `text` was just inserted by `author`. Typing on at the end
    /// of the same author's insertion makes it longer instead of starting a new change.
    pub fn record_insertion(
        &mut self,
        text: &TextId,
        from: Pos,
        to: Pos,
        author: &str,
        date: &str,
    ) -> Result<(), EditError> {
        if from == to {
            return Ok(());
        }
        // The end mark of an insertion by the same author right where this one starts.
        let joined = {
            let ps = paragraphs(self, text);
            let p = ps.get(from.para).ok_or(EditError::NoText)?;
            let mut off = 0;
            let mut found = None;
            for l in leaves(p) {
                if off == from.offset
                    && let Item::Atom(e) = &l.item
                    && e.is("text:change-end")
                    && let Some(id) = e.attr("text:change-id")
                    && self.region_author(id) == Some((ChangeKind::Insertion, author.to_string()))
                {
                    found = Some(id.to_string());
                }
                off += l.width();
                if off > from.offset {
                    break;
                }
            }
            found
        };
        let id = match joined {
            Some(id) => {
                let mut ps = paragraphs_mut(self, text);
                let p = ps.get_mut(from.para).ok_or(EditError::NoText)?;
                let kept: Vec<Leaf> = leaves(p)
                    .into_iter()
                    .filter(|l| !is_mark(l, "text:change-end", &id))
                    .collect();
                p.content = regroup(&kept, 0);
                id
            }
            None => {
                let id = self.new_change_id();
                {
                    let mut ps = paragraphs_mut(self, text);
                    let p = ps.get_mut(from.para).ok_or(EditError::NoText)?;
                    insert_before_text(p, from.offset, mark("text:change-start", &id));
                }
                let kind = Element::new("text:insertion").with_child(change_info(author, date));
                self.add_region(&id, kind);
                id
            }
        };
        let mut ps = paragraphs_mut(self, text);
        let p = ps.get_mut(to.para).ok_or(EditError::NoText)?;
        insert_items(p, to.offset, vec![Item::Atom(mark("text:change-end", &id))]);
        Ok(())
    }

    /// Deletes what the cursor selects and records the deletion. Text that is the same
    /// author's own insertion just goes, as Writer does.
    pub fn delete_tracked(&mut self, c: &mut Cursor, author: &str, date: &str) -> Result<(), EditError> {
        let (s, e) = c.range();
        if s == e {
            return Ok(());
        }
        if let Some(id) = self.own_insertion_around(&c.text, s, e, author) {
            self.delete_range(c)?;
            if self.inserted_text(&id).is_some_and(|t| t.is_empty()) {
                remove_marks(self, &id);
                self.remove_region(&id);
            }
            return Ok(());
        }
        // Keep what goes, paragraph by paragraph.
        let mut kept = Vec::new();
        {
            let ps = paragraphs(self, &c.text);
            for para in s.para..=e.para {
                let p = ps.get(para).ok_or(EditError::NoText)?;
                let from = if para == s.para { s.offset } else { 0 };
                let to = if para == e.para { e.offset } else { p.len() };
                let mut ls = leaves(p);
                crate::edit::split_at(&mut ls, from);
                crate::edit::split_at(&mut ls, to);
                let mut off = 0;
                let mut part = Vec::new();
                for l in ls {
                    let w = l.width();
                    if w > 0 && off >= from && off + w <= to {
                        part.push(l);
                    }
                    off += w;
                }
                kept.push(Paragraph {
                    heading: p.heading,
                    attrs: p.attrs.clone(),
                    content: regroup(&part, 0),
                });
            }
        }
        self.delete_range(c)?;
        let id = self.new_change_id();
        {
            let mut ps = paragraphs_mut(self, &c.text);
            let p = ps.get_mut(s.para).ok_or(EditError::NoText)?;
            insert_items(p, s.offset, vec![Item::Atom(mark("text:change", &id))]);
        }
        let mut kind = Element::new("text:deletion").with_child(change_info(author, date));
        for p in &kept {
            kind.children.push(Node::Element(paragraph_element(p)));
        }
        self.add_region(&id, kind);
        c.anchor = s;
        c.point = s;
        Ok(())
    }

    fn own_insertion_around(&self, text: &TextId, s: Pos, e: Pos, author: &str) -> Option<String> {
        if s.para != e.para {
            return None;
        }
        let ps = paragraphs(self, text);
        let p = ps.get(s.para)?;
        let mut open: Vec<(String, usize)> = Vec::new();
        let mut off = 0;
        for l in leaves(p) {
            if let Item::Atom(a) = &l.item
                && let Some(id) = a.attr("text:change-id")
            {
                if a.is("text:change-start") {
                    open.push((id.to_string(), off));
                } else if a.is("text:change-end")
                    && let Some(k) = open.iter().position(|(i, _)| i == id)
                {
                    let (id, start) = open.remove(k);
                    if start <= s.offset
                        && off >= e.offset
                        && self.region_author(&id) == Some((ChangeKind::Insertion, author.to_string()))
                    {
                        return Some(id);
                    }
                }
            }
            off += l.width();
        }
        None
    }

    /// Accepts one change: it becomes part of the text with nothing to show it was a change.
    pub fn accept_change(&mut self, id: &str) -> Result<(), EditError> {
        self.region_author(id).ok_or(EditError::NoText)?;
        remove_marks(self, id);
        self.remove_region(id);
        Ok(())
    }

    /// Rejects one change: an insertion comes out, a deletion goes back in.
    pub fn reject_change(&mut self, id: &str) -> Result<(), EditError> {
        let (kind, _) = self.region_author(id).ok_or(EditError::NoText)?;
        match kind {
            ChangeKind::Insertion => {
                if let Some(mut c) = self.insertion_range(id) {
                    self.delete_range(&mut c)?;
                }
            }
            ChangeKind::Deletion => {
                let deleted: Vec<Paragraph> = self
                    .region_mut(id)
                    .and_then(|r| r.child("text:deletion").cloned())
                    .map(|d| {
                        d.elements()
                            .filter(|e| e.is("text:p") || e.is("text:h"))
                            .map(read_paragraph_element)
                            .collect()
                    })
                    .unwrap_or_default();
                if let Some((text, at)) = find_mark(self, "text:change", id) {
                    self.restore(&text, at, deleted)?;
                }
            }
            ChangeKind::Format => {}
        }
        remove_marks(self, id);
        self.remove_region(id);
        Ok(())
    }

    fn restore(&mut self, text: &TextId, at: Pos, deleted: Vec<Paragraph>) -> Result<(), EditError> {
        let n = deleted.len();
        if n == 0 {
            return Ok(());
        }
        if n > 1 {
            self.split_paragraph(text, at)?;
        }
        let mut ps = paragraphs_mut(self, text);
        for (k, d) in deleted.iter().enumerate() {
            if k == 0 {
                let p = ps.get_mut(at.para).ok_or(EditError::NoText)?;
                insert_leaves(p, at.offset, &d.content);
            }
        }
        drop(ps);
        if n > 1 {
            // The middle paragraphs come back whole, and the last one's start goes before the
            // rest of its paragraph.
            let blocks = crate::edit::blocks_mut(self, text).ok_or(EditError::NoText)?;
            for (k, d) in deleted[1..n - 1].iter().enumerate() {
                let mut target = at.para + k;
                let mut new = Some(Block::Para(d.clone()));
                crate::edit::insert_at_para(blocks, &mut target, true, &mut new);
            }
            let mut ps = paragraphs_mut(self, text);
            let tail = ps.get_mut(at.para + n - 1).ok_or(EditError::NoText)?;
            insert_leaves(tail, 0, &deleted[n - 1].content);
            tail.attrs = deleted[n - 1].attrs.clone();
            tail.heading = deleted[n - 1].heading;
        }
        Ok(())
    }

    /// Accepts every change.
    pub fn accept_all_changes(&mut self) {
        for c in self.changes() {
            let _ = self.accept_change(&c.id);
        }
    }

    /// Rejects every change, the latest first.
    pub fn reject_all_changes(&mut self) {
        for c in self.changes().into_iter().rev() {
            let _ = self.reject_change(&c.id);
        }
    }

    /// The change at a place in the text: an insertion around it or a deletion mark there.
    pub fn change_at(&self, text: &TextId, at: Pos) -> Option<String> {
        let ps = paragraphs(self, text);
        let p = ps.get(at.para)?;
        let mut off = 0;
        let mut open: Vec<String> = Vec::new();
        for l in leaves(p) {
            if let Item::Atom(a) = &l.item
                && let Some(id) = a.attr("text:change-id")
            {
                match a.name.as_str() {
                    "text:change" if off == at.offset => return Some(id.to_string()),
                    "text:change-start" if off <= at.offset => open.push(id.to_string()),
                    "text:change-end" if off < at.offset => open.retain(|i| i != id),
                    "text:change-end" if off >= at.offset && open.iter().any(|i| i == id) => {
                        return Some(id.to_string());
                    }
                    _ => {}
                }
            }
            off += l.width();
        }
        // An insertion still open at the paragraph's end runs on into the next paragraph.
        open.pop()
    }
}

/// Puts a mark right before the text that starts at `offset`.
fn insert_before_text(p: &mut Paragraph, offset: usize, e: Element) {
    let mut ls = leaves(p);
    crate::edit::split_at(&mut ls, offset);
    let mut off = 0;
    let mut idx = ls.len();
    for (i, l) in ls.iter().enumerate() {
        if off >= offset && l.width() > 0 {
            idx = i;
            break;
        }
        off += l.width();
    }
    let frames = ls.get(idx).map(|l| l.frames.clone()).unwrap_or_default();
    ls.insert(
        idx,
        Leaf {
            item: Item::Atom(e),
            frames,
        },
    );
    p.content = regroup(&ls, 0);
}

/// Puts inline content back at `offset`, with its own spans.
fn insert_leaves(p: &mut Paragraph, offset: usize, content: &[Inline]) {
    let mut ls = leaves(p);
    crate::edit::split_at(&mut ls, offset);
    let mut off = 0;
    let mut idx = ls.len();
    for (i, l) in ls.iter().enumerate() {
        if off >= offset && l.width() > 0 {
            idx = i;
            break;
        }
        off += l.width();
    }
    let mut new = Vec::new();
    crate::edit::flatten(content, &mut Vec::new(), &mut new);
    ls.splice(idx..idx, new);
    p.content = regroup(&ls, 0);
}
