//! List and outline numbering: the label (`1.2`, `a)`, `•`) Writer shows in front of each
//! numbered paragraph.
//!
//! Lists count per level. A `text:list` starts a new list unless it continues an earlier one
//! (`text:continue-numbering`, `text:continue-list`); nested lists belong to their parent's list.
//! Only the first paragraph of a list item carries a label, and list headers carry none. Headings
//! outside lists take their label from the document's outline style.
//!
//! Ported in spirit from `main/sw/source/core/doc/number.cxx` (`SwNumRule::MakeNumString`) and
//! `main/xmloff/source/text/txtlists.cxx`.

use std::collections::HashMap;

use rso_model_core::Element;

use crate::model::{Block, List, Paragraph, RowItem, TablePart, TextDocument, attr};
use crate::styles;

const MAX_LEVEL: usize = 10;

#[derive(Default, Clone)]
struct Counters {
    values: [Option<u32>; MAX_LEVEL + 1],
}

/// Where a paragraph sits in a list.
#[derive(Clone)]
struct ListCtx {
    list: usize,
    level: usize,
    style: Option<String>,
}

/// Walks a document's paragraphs in order, working out each one's label.
pub struct Numbering<'a> {
    doc: &'a TextDocument,
    lists: Vec<Counters>,
    last_by_style: HashMap<String, usize>,
    by_id: HashMap<String, usize>,
    by_para_style: HashMap<String, usize>,
    outline: Counters,
}

impl<'a> Numbering<'a> {
    pub fn new(doc: &'a TextDocument) -> Self {
        Self {
            doc,
            lists: Vec::new(),
            last_by_style: HashMap::new(),
            by_id: HashMap::new(),
            by_para_style: HashMap::new(),
            outline: Counters::default(),
        }
    }

    /// Calls `f` for every paragraph in document order with its label, if it has one.
    pub fn walk(self, f: &mut dyn FnMut(&'a Paragraph, Option<Label>)) {
        self.walk_placed(&mut |p, label, _| f(p, label));
    }

    /// Like [`Numbering::walk`], also saying which list and level each paragraph sits in (a
    /// paragraph in a list item keeps its item's indent even without a label).
    pub fn walk_placed(mut self, f: &mut dyn FnMut(&'a Paragraph, Option<Label>, Option<Place>)) {
        let doc = self.doc;
        self.blocks(&doc.body, None, f);
    }

    /// Walks the paragraphs of `blocks` that are not part of the body, such as a header's, with
    /// numbering of their own.
    pub fn walk_blocks(
        mut self,
        blocks: &'a [Block],
        f: &mut dyn FnMut(&'a Paragraph, Option<Label>, Option<Place>),
    ) {
        self.blocks(blocks, None, f);
    }

    fn blocks(
        &mut self,
        blocks: &'a [Block],
        ctx: Option<&ListCtx>,
        f: &mut dyn FnMut(&'a Paragraph, Option<Label>, Option<Place>),
    ) {
        for b in blocks {
            match b {
                Block::Para(p) => {
                    let (label, place) = self.free_paragraph(p);
                    f(p, label, place);
                }
                Block::List(l) => self.list(l, ctx, f),
                Block::Table(t) => self.table(&t.parts, f),
                Block::Section(s) => self.blocks(&s.blocks, ctx, f),
                Block::Other(_) => {}
            }
        }
    }

    fn table(
        &mut self,
        parts: &'a [TablePart],
        f: &mut dyn FnMut(&'a Paragraph, Option<Label>, Option<Place>),
    ) {
        for part in parts {
            match part {
                TablePart::Row(r) => {
                    for c in &r.cells {
                        if let RowItem::Cell(c) = c {
                            self.blocks(&c.blocks, None, f);
                        }
                    }
                }
                TablePart::Group { parts, .. } => self.table(parts, f),
                TablePart::Other(_) => {}
            }
        }
    }

    fn list(
        &mut self,
        l: &'a List,
        parent: Option<&ListCtx>,
        f: &mut dyn FnMut(&'a Paragraph, Option<Label>, Option<Place>),
    ) {
        let own_style = attr(&l.attrs, "text:style-name").map(str::to_string);
        let ctx = match parent {
            Some(p) => ListCtx {
                list: p.list,
                level: (p.level + 1).min(MAX_LEVEL),
                style: own_style.or_else(|| p.style.clone()),
            },
            None => {
                let continued = attr(&l.attrs, "text:continue-list")
                    .and_then(|id| self.by_id.get(id).copied())
                    .or_else(|| {
                        if attr(&l.attrs, "text:continue-numbering") == Some("true") {
                            own_style
                                .as_ref()
                                .and_then(|s| self.last_by_style.get(s).copied())
                        } else {
                            None
                        }
                    });
                let list = continued.unwrap_or_else(|| {
                    self.lists.push(Counters::default());
                    self.lists.len() - 1
                });
                if let Some(s) = &own_style {
                    self.last_by_style.insert(s.clone(), list);
                }
                ListCtx {
                    list,
                    level: 1,
                    style: own_style,
                }
            }
        };
        if let Some(id) = attr(&l.attrs, "xml:id") {
            self.by_id.insert(id.to_string(), ctx.list);
        }
        for item in &l.items {
            let start = attr(&item.attrs, "text:start-value").and_then(|v| v.parse::<u32>().ok());
            let mut first = true;
            for b in &item.blocks {
                match b {
                    Block::Para(p) => {
                        let style = ctx.style.clone().or_else(|| {
                            styles::paragraph_list_style(self.doc, p.style_name()).map(str::to_string)
                        });
                        let label = if first && !item.header {
                            style
                                .as_ref()
                                .and_then(|s| self.count(Target::List(ctx.list), s, ctx.level, start))
                        } else {
                            None
                        };
                        first = false;
                        let place = style.map(|s| Place {
                            style: Some(s),
                            level: ctx.level,
                        });
                        f(p, label, place);
                    }
                    Block::List(inner) => {
                        first = false;
                        self.list(inner, Some(&ctx), f);
                    }
                    other => {
                        first = false;
                        self.blocks(std::slice::from_ref(other), Some(&ctx), f);
                    }
                }
            }
        }
    }

    /// A paragraph or heading outside any list.
    fn free_paragraph(&mut self, p: &Paragraph) -> (Option<Label>, Option<Place>) {
        if p.heading {
            if attr(&p.attrs, "text:is-list-header") == Some("true") {
                return (None, None);
            }
            let level = attr(&p.attrs, "text:outline-level")
                .and_then(|l| l.parse::<usize>().ok())
                .unwrap_or(1);
            if level == 0 {
                return (None, None);
            }
            let start = if attr(&p.attrs, "text:restart-numbering") == Some("true") {
                Some(
                    attr(&p.attrs, "text:start-value")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(1),
                )
            } else {
                None
            };
            let level = level.min(MAX_LEVEL);
            let label = self.count(Target::Outline, "", level, start);
            return (label, Some(Place { style: None, level }));
        }
        let Some(style) = styles::paragraph_list_style(self.doc, p.style_name()) else {
            return (None, None);
        };
        let style = style.to_string();
        let next = self.lists.len();
        let list = *self.by_para_style.entry(style.clone()).or_insert(next);
        if list == next {
            self.lists.push(Counters::default());
        }
        let level = attr(&p.attrs, "text:outline-level")
            .and_then(|l| l.parse::<usize>().ok())
            .unwrap_or(1)
            .clamp(1, MAX_LEVEL);
        let label = self.count(Target::List(list), &style, level, None);
        (
            label,
            Some(Place {
                style: Some(style),
                level,
            }),
        )
    }

    /// Counts one paragraph at `level` and builds its label.
    fn count(&mut self, target: Target, style: &str, level: usize, start: Option<u32>) -> Option<Label> {
        let doc = self.doc;
        let list_style = match target {
            Target::Outline => styles::outline_style(doc)?,
            Target::List(_) => styles::list_style(doc, style)?,
        };
        let lvl = styles::level_style(list_style, level)?;
        let counters = match target {
            Target::Outline => &mut self.outline,
            Target::List(i) => &mut self.lists[i],
        };
        let start_of = |e: Option<&Element>| -> u32 {
            e.and_then(|e| e.attr("text:start-value"))
                .and_then(|v| v.parse().ok())
                .unwrap_or(1)
        };
        // Levels above that were never counted count as their start value, as in Writer.
        for (l, v) in counters.values.iter_mut().enumerate().take(level).skip(1) {
            if v.is_none() {
                *v = Some(start_of(styles::level_style(list_style, l)));
            }
        }
        let value = match (start, counters.values[level]) {
            (Some(s), _) => s,
            (None, Some(v)) => v + 1,
            (None, None) => start_of(Some(lvl)),
        };
        counters.values[level] = Some(value);
        for v in counters.values.iter_mut().skip(level + 1) {
            *v = None;
        }
        if lvl.is("text:list-level-style-bullet") {
            return lvl
                .attr("text:bullet-char")
                .filter(|c| !c.is_empty())
                .map(|c| Label {
                    text: c.to_string(),
                    bullet: true,
                });
        }
        if lvl.is("text:list-level-style-image") {
            return None;
        }
        let shown = lvl
            .attr("text:display-levels")
            .and_then(|d| d.parse::<usize>().ok())
            .unwrap_or(1)
            .clamp(1, level);
        let mut parts = Vec::new();
        let first = level + 1 - shown;
        for (l, value) in counters.values.iter().enumerate().take(level + 1).skip(first) {
            let ls = styles::level_style(list_style, l);
            let format = ls.and_then(|e| e.attr("style:num-format")).unwrap_or("");
            if ls.is_some_and(|e| !e.is("text:list-level-style-number") && !e.is("text:outline-level-style"))
            {
                continue;
            }
            let n = value.unwrap_or_else(|| start_of(ls));
            let sync = ls.and_then(|e| e.attr("style:num-letter-sync")) == Some("true");
            let s = format_number(n, format, sync);
            if !s.is_empty() {
                parts.push(s);
            }
        }
        let prefix = lvl.attr("style:num-prefix").unwrap_or("");
        let suffix = lvl.attr("style:num-suffix").unwrap_or("");
        let label = format!("{prefix}{}{suffix}", parts.join("."));
        if label.is_empty() {
            None
        } else {
            Some(Label {
                text: label,
                bullet: false,
            })
        }
    }
}

/// The list a paragraph sits in: its list style (`None` for the outline numbering of
/// headings) and level, from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub style: Option<String>,
    pub level: usize,
}

/// A paragraph's list label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub text: String,
    /// A bullet character rather than a number.
    pub bullet: bool,
}

#[derive(Clone, Copy)]
enum Target {
    Outline,
    List(usize),
}

/// Formats `n` in an ODF number format: `1`, `a`, `A`, `i`, `I`. An empty format shows nothing.
pub fn format_number(n: u32, format: &str, letter_sync: bool) -> String {
    match format {
        "" => String::new(),
        "a" | "A" => {
            let base = if format == "a" { b'a' } else { b'A' };
            if n == 0 {
                return String::new();
            }
            if letter_sync {
                // a…z, aa…zz, aaa…
                let c = (base + ((n - 1) % 26) as u8) as char;
                std::iter::repeat_n(c, ((n - 1) / 26 + 1) as usize).collect()
            } else {
                // a…z, aa, ab… (spreadsheet columns)
                let mut n = n;
                let mut s = Vec::new();
                while n > 0 {
                    n -= 1;
                    s.push(base + (n % 26) as u8);
                    n /= 26;
                }
                s.reverse();
                String::from_utf8(s).unwrap()
            }
        }
        "i" | "I" => {
            let r = roman(n);
            if format == "i" { r.to_lowercase() } else { r }
        }
        _ => n.to_string(),
    }
}

fn roman(mut n: u32) -> String {
    const T: &[(u32, &str)] = &[
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut s = String::new();
    for (v, r) in T {
        while n >= *v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_formats() {
        assert_eq!(format_number(3, "1", false), "3");
        assert_eq!(format_number(28, "a", false), "ab");
        assert_eq!(format_number(28, "a", true), "bb");
        assert_eq!(format_number(14, "I", false), "XIV");
        assert_eq!(format_number(4, "i", false), "iv");
        assert_eq!(format_number(4, "", false), "");
    }
}
