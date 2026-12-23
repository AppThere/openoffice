//! Paragraph content flattened into runs of uniform formatting, for the plain formats.

use rso_model_core::Element;
use rso_model_text::format::{Emphasis, char_chain};
use rso_model_text::model::{Attrs, Block, Inline, List, Paragraph, TextDocument, attr};
use rso_model_text::styles;

/// What a run holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Text(String),
    Tab,
    Break,
    /// A note's citation.
    Note(String),
}

/// A stretch of content with one formatting.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub piece: Piece,
    pub emphasis: Emphasis,
    /// Formatted with the "Source Text" character style.
    pub code: bool,
    pub link: Option<String>,
}

/// The paragraph's content as runs, adjacent text with the same formatting joined.
pub fn runs(doc: &TextDocument, p: &Paragraph) -> Vec<Run> {
    let mut out = Vec::new();
    let mut stack: Vec<&Attrs> = Vec::new();
    walk(doc, p, &p.content, &mut stack, None, &mut out);
    // A heading's own style is usually bold; that belongs to the heading, not to its text.
    if heading_level(p).is_some() {
        let base = Emphasis::of(doc, &char_chain(doc, &[], p));
        for r in &mut out {
            let e = &mut r.emphasis;
            e.bold &= !base.bold;
            e.italic &= !base.italic;
            e.underline &= !base.underline;
        }
        let mut merged: Vec<Run> = Vec::new();
        for r in out {
            if let (Some(last), Piece::Text(t)) = (merged.last_mut(), &r.piece)
                && let Piece::Text(lt) = &mut last.piece
                && last.emphasis == r.emphasis
                && last.code == r.code
                && last.link == r.link
            {
                lt.push_str(t);
                continue;
            }
            merged.push(r);
        }
        return merged;
    }
    out
}

fn walk<'a>(
    doc: &TextDocument,
    p: &Paragraph,
    content: &'a [Inline],
    stack: &mut Vec<&'a Attrs>,
    link: Option<&'a str>,
    out: &mut Vec<Run>,
) {
    for i in content {
        let piece = match i {
            Inline::Span(s) => {
                let link = if s.name == "text:a" {
                    attr(&s.attrs, "xlink:href").or(link)
                } else {
                    link
                };
                stack.push(&s.attrs);
                walk(doc, p, &s.content, stack, link, out);
                stack.pop();
                continue;
            }
            Inline::Text(t) => Piece::Text(t.clone()),
            Inline::Tab => Piece::Tab,
            Inline::LineBreak => Piece::Break,
            Inline::Atom(e) if e.is("text:note") => Piece::Note(
                e.child("text:note-citation")
                    .map(Element::text)
                    .unwrap_or_default(),
            ),
            Inline::Atom(e) => {
                let t = Paragraph {
                    content: vec![Inline::Atom(e.clone())],
                    ..Default::default()
                }
                .text();
                if t.is_empty() {
                    continue;
                }
                Piece::Text(t)
            }
        };
        let chain = char_chain(doc, stack, p);
        let code = chain.iter().any(|s| {
            s.attr("style:name") == Some("Source_20_Text") && s.attr("style:family") == Some("text")
        });
        let run = Run {
            piece,
            emphasis: Emphasis::of(doc, &chain),
            code,
            link: link.map(str::to_string),
        };
        if let (Some(last), Piece::Text(t)) = (out.last_mut(), &run.piece)
            && let Piece::Text(lt) = &mut last.piece
            && last.emphasis == run.emphasis
            && last.code == run.code
            && last.link == run.link
        {
            lt.push_str(t);
            continue;
        }
        out.push(run);
    }
}

/// The heading level of a paragraph, if it is a heading.
pub fn heading_level(p: &Paragraph) -> Option<usize> {
    if !p.heading {
        return None;
    }
    Some(
        attr(&p.attrs, "text:outline-level")
            .and_then(|l| l.parse::<usize>().ok())
            .unwrap_or(1)
            .clamp(1, 6),
    )
}

/// Whether a list at `level` shows numbers (rather than bullets).
pub fn list_is_numbered(doc: &TextDocument, style: Option<&str>, level: usize) -> bool {
    let Some(ls) = style.and_then(|s| styles::list_style(doc, s)) else {
        return false;
    };
    styles::level_style(ls, level).is_some_and(|l| {
        l.is("text:list-level-style-number") && l.attr("style:num-format").is_some_and(|f| !f.is_empty())
    })
}

/// The list style a list uses: its own, or the one it inherits.
pub fn list_style_of<'a>(doc: &'a TextDocument, l: &'a List, inherited: Option<&'a str>) -> Option<&'a str> {
    attr(&l.attrs, "text:style-name").or(inherited).or_else(|| {
        l.items.iter().find_map(|it| {
            it.blocks.iter().find_map(|b| match b {
                Block::Para(p) => styles::paragraph_list_style(doc, p.style_name()),
                _ => None,
            })
        })
    })
}
