//! Markdown (CommonMark with tables and strikethrough): out and back in.

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use rso_model_text::format::Emphasis;
use rso_model_text::model::{Block, Paragraph, RowItem, TextDocument};

use crate::build::{Builder, InlineBuf};
use crate::runs::{Piece, heading_level, list_is_numbered, list_style_of, runs};

/// Writes the body as Markdown.
pub fn export(doc: &TextDocument) -> String {
    let mut out = String::new();
    blocks(doc, &doc.body, None, 1, "", &mut out);
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}

fn blank_line(out: &mut String) {
    if !out.is_empty() && !out.ends_with("\n\n") {
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push('\n');
    }
}

fn blocks(
    doc: &TextDocument,
    bs: &[Block],
    list_style: Option<&str>,
    level: usize,
    indent: &str,
    out: &mut String,
) {
    for b in bs {
        match b {
            Block::Para(p) => {
                let text = inline(doc, p);
                if text.trim().is_empty() && heading_level(p).is_none() {
                    continue;
                }
                blank_line(out);
                out.push_str(indent);
                if let Some(n) = heading_level(p) {
                    out.push_str(&"#".repeat(n));
                    out.push(' ');
                }
                out.push_str(&text.replace('\n', &format!("\n{indent}")));
                out.push('\n');
            }
            Block::List(l) => {
                let style = list_style_of(doc, l, list_style);
                let numbered = list_is_numbered(doc, style, level);
                blank_line(out);
                let mut n = 0;
                for it in &l.items {
                    n += 1;
                    let marker = if numbered {
                        format!("{n}. ")
                    } else {
                        "- ".to_string()
                    };
                    let inner_indent = format!("{indent}{}", " ".repeat(marker.len()));
                    let mut first = true;
                    for b in &it.blocks {
                        match b {
                            Block::Para(p) if first => {
                                out.push_str(indent);
                                out.push_str(&marker);
                                out.push_str(&inline(doc, p).replace('\n', &format!("\n{inner_indent}")));
                                out.push('\n');
                            }
                            Block::List(inner) => {
                                if first {
                                    out.push_str(indent);
                                    out.push_str(marker.trim_end());
                                    out.push('\n');
                                }
                                let mut sub = String::new();
                                blocks(
                                    doc,
                                    std::slice::from_ref(&Block::List(inner.clone())),
                                    style,
                                    level + 1,
                                    &inner_indent,
                                    &mut sub,
                                );
                                out.push_str(sub.trim_start_matches('\n'));
                            }
                            other => {
                                if first {
                                    out.push_str(indent);
                                    out.push_str(marker.trim_end());
                                    out.push('\n');
                                }
                                let mut sub = String::new();
                                blocks(
                                    doc,
                                    std::slice::from_ref(other),
                                    style,
                                    level + 1,
                                    &inner_indent,
                                    &mut sub,
                                );
                                out.push('\n');
                                out.push_str(sub.trim_start_matches('\n'));
                            }
                        }
                        first = false;
                    }
                    if it.blocks.is_empty() {
                        out.push_str(indent);
                        out.push_str(marker.trim_end());
                        out.push('\n');
                    }
                }
                blank_line(out);
            }
            Block::Table(t) => {
                blank_line(out);
                let rows: Vec<Vec<String>> = t
                    .rows()
                    .iter()
                    .map(|r| {
                        r.cells
                            .iter()
                            .filter_map(|c| match c {
                                RowItem::Cell(c) if !c.covered => Some(
                                    c.blocks
                                        .iter()
                                        .filter_map(|b| match b {
                                            Block::Para(p) => Some(inline(doc, p).replace('\n', " ")),
                                            _ => None,
                                        })
                                        .collect::<Vec<_>>()
                                        .join(" ")
                                        .replace('|', "\\|"),
                                ),
                                RowItem::Cell(_) => Some(String::new()),
                                RowItem::Other(_) => None,
                            })
                            .collect()
                    })
                    .collect();
                let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
                for (i, r) in rows.iter().enumerate() {
                    out.push_str(indent);
                    out.push('|');
                    for c in 0..cols {
                        out.push(' ');
                        out.push_str(r.get(c).map(String::as_str).unwrap_or(""));
                        out.push_str(" |");
                    }
                    out.push('\n');
                    if i == 0 {
                        out.push_str(indent);
                        out.push('|');
                        for _ in 0..cols {
                            out.push_str(" --- |");
                        }
                        out.push('\n');
                    }
                }
                out.push('\n');
            }
            Block::Section(s) => blocks(doc, &s.blocks, list_style, level, indent, out),
            Block::Other(_) => {}
        }
    }
}

fn escape(s: &str, at_start: bool) -> String {
    let mut out = String::with_capacity(s.len());
    // Digits then "." or ")" at the start of a line would start a numbered list.
    let digits = s.chars().take_while(char::is_ascii_digit).count();
    let list_dot = at_start && digits > 0 && matches!(s[digits..].chars().next(), Some('.' | ')'));
    for (i, c) in s.chars().enumerate() {
        match c {
            '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '>' | '|' | '&' | '~' => {
                out.push('\\');
                out.push(c);
            }
            '#' | '-' | '+' | '=' if i == 0 && at_start => {
                out.push('\\');
                out.push(c);
            }
            '.' | ')' if list_dot && i == digits => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out
}

fn inline(doc: &TextDocument, p: &Paragraph) -> String {
    let mut out = String::new();
    let mut all = runs(doc, p);
    // Line breaks at the end of a paragraph show nothing, and Markdown can't write them.
    while all.last().is_some_and(|r| matches!(r.piece, Piece::Break)) {
        all.pop();
    }
    // Neither can it keep spaces or tabs at the start.
    while all.first().is_some_and(|r| {
        matches!(r.piece, Piece::Tab) || matches!(&r.piece, Piece::Text(t) if !r.code && t.trim().is_empty())
    }) {
        all.remove(0);
    }
    if let Some(r) = all.first_mut()
        && let Piece::Text(t) = &mut r.piece
        && !r.code
    {
        *t = t.trim_start().to_string();
    }
    let mut i = 0;
    while i < all.len() {
        // Runs that go to the same place make one link.
        let link = all[i].link.clone().filter(|l| !l.is_empty());
        let mut j = i;
        let mut inner = String::new();
        while j < all.len() && all[j].link.as_deref().filter(|l| !l.is_empty()) == link.as_deref() {
            let at_start = if inner.is_empty() {
                out.is_empty() || out.ends_with('\n')
            } else {
                inner.ends_with('\n')
            };
            inner.push_str(&run_text(&all[j], at_start));
            j += 1;
        }
        match link {
            Some(href) => out.push_str(&format!(
                "[{inner}]({})",
                href.replace(' ', "%20").replace('(', "%28").replace(')', "%29")
            )),
            None => out.push_str(&inner),
        }
        i = j;
    }
    out
}

fn run_text(r: &crate::runs::Run, at_start: bool) -> String {
    let text = match &r.piece {
        Piece::Text(t) if r.code => format!("`{t}`"),
        Piece::Text(t) => escape(t, at_start),
        Piece::Tab => "\t".into(),
        Piece::Break => "\\\n".into(),
        Piece::Note(n) => format!("<sup>{n}</sup>"),
    };
    // Emphasis markers can't sit against spaces, so keep the spaces outside them.
    let core = text.trim();
    let lead = &text[..text.len() - text.trim_start().len()];
    let trail = &text[text.trim_end().len()..];
    let mut m = String::new();
    let e = r.emphasis;
    if e.bold {
        m.push_str("**");
    }
    if e.italic {
        m.push('*');
    }
    if e.strike {
        m.push_str("~~");
    }
    if core.is_empty() || m.is_empty() {
        return text;
    }
    let closing: String = m.chars().rev().collect();
    format!("{lead}{m}{core}{closing}{trail}")
}

/// Reads Markdown into `doc`'s body, replacing it.
pub fn import(doc: &mut TextDocument, src: &str) {
    let mut b = Builder::new(doc);
    let mut buf = InlineBuf::default();
    let mut em = Emphasis::default();
    let mut links: Vec<String> = Vec::new();
    let mut style: Option<(Option<usize>, &'static str)> = None;
    let mut quote = 0usize;
    let mut code_block = false;
    let mut in_table_head = false;
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    for ev in Parser::new_ext(src, opts) {
        let link = links.last().cloned();
        match ev {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {
                    b.flush(&mut buf, style.take());
                    style = (quote > 0).then_some((None, "Quotations"));
                }
                Tag::Heading { level, .. } => {
                    b.flush(&mut buf, style.take());
                    let n = match level {
                        HeadingLevel::H1 => 1,
                        HeadingLevel::H2 => 2,
                        HeadingLevel::H3 => 3,
                        HeadingLevel::H4 => 4,
                        HeadingLevel::H5 => 5,
                        HeadingLevel::H6 => 6,
                    };
                    style = Some((Some(n), ""));
                }
                Tag::BlockQuote(_) => {
                    b.flush(&mut buf, style.take());
                    quote += 1;
                }
                Tag::CodeBlock(_) => {
                    b.flush(&mut buf, style.take());
                    code_block = true;
                }
                Tag::List(start) => {
                    b.flush(&mut buf, style.take());
                    b.open_list(start.is_some());
                }
                Tag::Item => {
                    b.flush(&mut buf, style.take());
                    b.open_item();
                }
                Tag::Table(_) => {
                    b.flush(&mut buf, style.take());
                    b.open_table();
                }
                Tag::TableHead => {
                    in_table_head = true;
                    b.open_row();
                }
                Tag::TableRow => b.open_row(),
                Tag::TableCell => {
                    b.open_cell(1, 1, in_table_head);
                    if in_table_head {
                        em.bold = true;
                    }
                }
                Tag::Emphasis => em.italic = true,
                Tag::Strong => em.bold = true,
                Tag::Strikethrough => em.strike = true,
                Tag::Link { dest_url, .. } => links.push(dest_url.to_string()),
                Tag::Image { .. } => {}
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph | TagEnd::Heading(_) => b.flush(&mut buf, style.take()),
                TagEnd::BlockQuote(_) => {
                    b.flush(&mut buf, style.take());
                    quote = quote.saturating_sub(1);
                }
                TagEnd::CodeBlock => {
                    code_block = false;
                }
                TagEnd::List(_) => {
                    b.flush(&mut buf, style.take());
                    b.close_list();
                }
                TagEnd::Item => {
                    b.flush(&mut buf, style.take());
                    b.close_item();
                }
                TagEnd::Table => {
                    b.flush(&mut buf, style.take());
                    b.close_table();
                }
                TagEnd::TableHead => {
                    b.close_row();
                    in_table_head = false;
                }
                TagEnd::TableRow => b.close_row(),
                TagEnd::TableCell => {
                    b.flush(&mut buf, None);
                    b.close_cell();
                    if in_table_head {
                        em.bold = false;
                    }
                }
                TagEnd::Emphasis => em.italic = false,
                TagEnd::Strong => em.bold = in_table_head,
                TagEnd::Strikethrough => em.strike = false,
                TagEnd::Link => {
                    links.pop();
                }
                _ => {}
            },
            Event::Text(t) => {
                if code_block {
                    // Each line of a code block is a paragraph in Preformatted Text.
                    let text = t.strip_suffix('\n').unwrap_or(&t);
                    for line in text.split('\n') {
                        let mut lb = InlineBuf::default();
                        lb.text(
                            if line.is_empty() { "\u{a0}" } else { line },
                            Emphasis::default(),
                            false,
                            None,
                        );
                        b.flush(&mut lb, Some((None, "Preformatted_20_Text")));
                    }
                } else {
                    buf.text(&t, em, false, link);
                }
            }
            Event::Code(t) => buf.text(&t, em, true, link),
            Event::SoftBreak => buf.text(" ", em, false, link),
            Event::HardBreak => buf.line_break(),
            Event::Rule => {
                b.flush(&mut buf, style.take());
            }
            _ => {}
        }
    }
    b.flush(&mut buf, style.take());
    b.finish();
}
