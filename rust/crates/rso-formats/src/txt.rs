//! Plain text, the way AOO's "Text (encoded)" filter writes it: one line per paragraph in the
//! body (table cells and sections included; headers, footers, frames and notes left out), each
//! field as its shown value, each note anchor as its number, and numbered paragraphs with their
//! label in front.
//!
//! Ported from `main/sw/source/filter/ascii`.

use std::collections::HashMap;

use rso_model_core::Element;
use rso_model_text::model::{Block, Inline, Paragraph, TextDocument, text_to_inlines};
use rso_model_text::numbering::Numbering;

/// One line of plain text per paragraph, each ending in `\n`.
pub fn export(doc: &TextDocument) -> String {
    let fields = Fields::of(doc);
    let mut out = String::new();
    Numbering::new(doc).walk(&mut |p, label| {
        // AOO's export writes numbers but not bullets.
        if let Some(l) = label.filter(|l| !l.bullet) {
            out.push_str(&l.text);
            out.push(' ');
        }
        inline_text(&p.content, &fields, &mut out);
        out.push('\n');
    });
    out
}

/// Values of the document's user fields, for fields that show no text of their own.
struct Fields {
    user: HashMap<String, String>,
}

impl Fields {
    fn of(doc: &TextDocument) -> Self {
        let mut user = HashMap::new();
        for b in &doc.body {
            if let Block::Other(e) = b
                && e.is("text:user-field-decls")
            {
                for d in e.elements().filter(|d| d.is("text:user-field-decl")) {
                    let Some(name) = d.attr("text:name") else { continue };
                    let value = d
                        .attr("office:string-value")
                        .or_else(|| d.attr("office:value"))
                        .or_else(|| d.attr("office:boolean-value"))
                        .unwrap_or("");
                    user.insert(name.to_string(), value.to_string());
                }
            }
        }
        Self { user }
    }
}

fn inline_text(content: &[Inline], fields: &Fields, out: &mut String) {
    for i in content {
        match i {
            Inline::Text(t) => out.push_str(t),
            Inline::Tab => out.push('\t'),
            Inline::LineBreak => out.push('\n'),
            Inline::Span(s) => inline_text(&s.content, fields, out),
            Inline::Atom(e) => atom_text(e, fields, out),
        }
    }
}

fn atom_text(e: &Element, fields: &Fields, out: &mut String) {
    match e.name.as_str() {
        // A hidden user field has no text in the file, but AOO's export shows its value.
        "text:user-field-get" | "text:user-field-input" if e.children.is_empty() => {
            if let Some(v) = e.attr("text:name").and_then(|n| fields.user.get(n)) {
                out.push_str(v);
            }
        }
        // A note shows its citation (the number, or the label the author typed).
        "text:note" => {
            if let Some(c) = e.child("text:note-citation") {
                out.push_str(&c.text());
            }
        }
        _ => {
            let p = Paragraph {
                content: vec![Inline::Atom(e.clone())],
                ..Default::default()
            };
            out.push_str(&p.text());
        }
    }
}

/// Paragraphs from plain text: one per line (`\n`, `\r\n` or `\r`), tabs kept.
pub fn import(text: &str) -> Vec<Block> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<&str> = text.split('\n').collect();
    // A final line end doesn't start another paragraph.
    if lines.len() > 1 && lines.last() == Some(&"") {
        lines.pop();
    }
    lines
        .into_iter()
        .map(|l| {
            let mut p = Paragraph::new();
            p.attrs.push(("text:style-name".into(), "Standard".into()));
            p.content = text_to_inlines(l);
            Block::Para(p)
        })
        .collect()
}
