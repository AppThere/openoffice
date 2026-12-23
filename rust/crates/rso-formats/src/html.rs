//! HTML: a plain, semantic page out (headings, paragraphs, lists, tables, emphasis and links),
//! and the same subset back in.
//!
//! AOO's own HTML filter (`main/sw/source/filter/html`) writes every style as CSS; this one
//! keeps to structure so the page reads well anywhere.

use rso_model_text::format::Emphasis;
use rso_model_text::model::{Block, Paragraph, RowItem, TextDocument, attr};

use crate::build::{Builder, InlineBuf};
use crate::runs::{Piece, heading_level, list_is_numbered, list_style_of, runs};

/// Writes the body as an HTML page.
pub fn export(doc: &TextDocument, title: &str) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<title>");
    escape(title, &mut out);
    out.push_str("</title>\n</head>\n<body>\n");
    blocks(doc, &doc.body, None, 1, &mut out);
    out.push_str("</body>\n</html>\n");
    out
}

fn escape(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
}

fn blocks(doc: &TextDocument, blocks_: &[Block], list_style: Option<&str>, level: usize, out: &mut String) {
    for b in blocks_ {
        match b {
            Block::Para(p) => paragraph(doc, p, out),
            Block::List(l) => {
                let style = list_style_of(doc, l, list_style);
                let tag = if list_is_numbered(doc, style, level) {
                    "ol"
                } else {
                    "ul"
                };
                out.push_str(&format!("<{tag}>\n"));
                for it in &l.items {
                    out.push_str("<li>");
                    // A single paragraph goes straight into the item.
                    match it.blocks.as_slice() {
                        [Block::Para(p)] => inline(doc, p, out),
                        bs => {
                            out.push('\n');
                            blocks(doc, bs, style, level + 1, out);
                        }
                    }
                    out.push_str("</li>\n");
                }
                out.push_str(&format!("</{tag}>\n"));
            }
            Block::Table(t) => {
                out.push_str("<table>\n");
                for row in t.rows() {
                    out.push_str("<tr>");
                    for c in &row.cells {
                        let RowItem::Cell(c) = c else { continue };
                        if c.covered {
                            continue;
                        }
                        out.push_str("<td");
                        if let Some(n) = attr(&c.attrs, "table:number-columns-spanned").filter(|n| *n != "1")
                        {
                            out.push_str(&format!(" colspan=\"{n}\""));
                        }
                        if let Some(n) = attr(&c.attrs, "table:number-rows-spanned").filter(|n| *n != "1") {
                            out.push_str(&format!(" rowspan=\"{n}\""));
                        }
                        out.push('>');
                        match c.blocks.as_slice() {
                            [Block::Para(p)] => inline(doc, p, out),
                            bs => blocks(doc, bs, None, 1, out),
                        }
                        out.push_str("</td>");
                    }
                    out.push_str("</tr>\n");
                }
                out.push_str("</table>\n");
            }
            Block::Section(s) => blocks(doc, &s.blocks, list_style, level, out),
            Block::Other(_) => {}
        }
    }
}

fn paragraph(doc: &TextDocument, p: &Paragraph, out: &mut String) {
    let tag = match heading_level(p) {
        Some(n) => format!("h{n}"),
        None => "p".into(),
    };
    out.push_str(&format!("<{tag}>"));
    inline(doc, p, out);
    out.push_str(&format!("</{tag}>\n"));
}

fn inline(doc: &TextDocument, p: &Paragraph, out: &mut String) {
    for r in runs(doc, p) {
        let mut close = Vec::new();
        let mut open = |tag: &'static str, out: &mut String| {
            out.push('<');
            out.push_str(tag);
            out.push('>');
            close.push(tag);
        };
        if let Some(href) = &r.link {
            out.push_str("<a href=\"");
            escape(href, out);
            out.push_str("\">");
        }
        let e = r.emphasis;
        if e.bold {
            open("strong", out);
        }
        if e.italic {
            open("em", out);
        }
        if e.underline {
            open("u", out);
        }
        if e.strike {
            open("s", out);
        }
        if e.superscript {
            open("sup", out);
        }
        if e.subscript {
            open("sub", out);
        }
        if r.code {
            open("code", out);
        }
        match &r.piece {
            Piece::Text(t) => escape(t, out),
            Piece::Tab => out.push('\t'),
            Piece::Break => out.push_str("<br>"),
            Piece::Note(n) => {
                out.push_str("<sup>");
                escape(n, out);
                out.push_str("</sup>");
            }
        }
        for tag in close.iter().rev() {
            out.push_str("</");
            out.push_str(tag);
            out.push('>');
        }
        if r.link.is_some() {
            out.push_str("</a>");
        }
    }
}

// ---- reading ----

#[derive(Debug, PartialEq)]
enum Token {
    Open(String, Vec<(String, String)>),
    Close(String),
    Text(String),
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest[1..]
            .find(|c: char| c == ';' || c.is_whitespace() || c == '&')
            .map(|j| j + 1);
        let Some(end) = end.filter(|&e| rest.as_bytes().get(e) == Some(&b';')) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        let ch = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some('\u{a0}'),
            "ndash" => Some('–'),
            "mdash" => Some('—'),
            "hellip" => Some('…'),
            "copy" => Some('©'),
            "reg" => Some('®'),
            "lsquo" => Some('‘'),
            "rsquo" => Some('’'),
            "ldquo" => Some('“'),
            "rdquo" => Some('”'),
            n if n.starts_with("#x") || n.starts_with("#X") => {
                u32::from_str_radix(&n[2..], 16).ok().and_then(char::from_u32)
            }
            n if n.starts_with('#') => n[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn tokenize(src: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut rest = src;
    while !rest.is_empty() {
        let Some(lt) = rest.find('<') else {
            out.push(Token::Text(decode_entities(rest)));
            break;
        };
        if lt > 0 {
            out.push(Token::Text(decode_entities(&rest[..lt])));
        }
        rest = &rest[lt..];
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.find("-->").map(|i| &r[i + 3..]).unwrap_or("");
            continue;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            rest = rest.find('>').map(|i| &rest[i + 1..]).unwrap_or("");
            continue;
        }
        let Some(gt) = rest.find('>') else {
            out.push(Token::Text(decode_entities(rest)));
            break;
        };
        let inner = &rest[1..gt];
        rest = &rest[gt + 1..];
        if let Some(name) = inner.strip_prefix('/') {
            out.push(Token::Close(name.trim().to_ascii_lowercase()));
            continue;
        }
        let self_closing = inner.ends_with('/');
        let inner = inner.trim_end_matches('/');
        let name_end = inner.find(|c: char| c.is_whitespace()).unwrap_or(inner.len());
        let name = inner[..name_end].to_ascii_lowercase();
        let attrs = parse_attrs(&inner[name_end..]);
        // Script and style bodies are not text.
        if (name == "script" || name == "style") && !self_closing {
            let close = format!("</{name}");
            let lower = rest.to_ascii_lowercase();
            rest = lower.find(&close).map(|i| &rest[i..]).unwrap_or("");
            rest = rest.find('>').map(|i| &rest[i + 1..]).unwrap_or("");
            continue;
        }
        out.push(Token::Open(name.clone(), attrs));
        if self_closing {
            out.push(Token::Close(name));
        }
    }
    out
}

fn parse_attrs(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = s.trim_start();
    while !rest.is_empty() {
        let end = rest
            .find(|c: char| c == '=' || c.is_whitespace())
            .unwrap_or(rest.len());
        let name = rest[..end].to_ascii_lowercase();
        rest = rest[end..].trim_start();
        let mut value = String::new();
        if let Some(r) = rest.strip_prefix('=') {
            let r = r.trim_start();
            if let Some(q) = r.chars().next().filter(|c| *c == '"' || *c == '\'') {
                let body = &r[1..];
                let close = body.find(q).unwrap_or(body.len());
                value = decode_entities(&body[..close]);
                rest = body.get(close + 1..).unwrap_or("");
            } else {
                let close = r.find(char::is_whitespace).unwrap_or(r.len());
                value = decode_entities(&r[..close]);
                rest = &r[close..];
            }
        }
        if !name.is_empty() {
            out.push((name, value));
        }
        rest = rest.trim_start();
    }
    out
}

/// Reads HTML into `doc`'s body, replacing it. Styles the import needs are added to the
/// document's automatic styles.
pub fn import(doc: &mut TextDocument, src: &str) {
    let tokens = tokenize(src);
    let mut b = Builder::new(doc);
    let mut buf = InlineBuf::default();
    // Open inline formatting, as a stack of (tag, emphasis change, link).
    let mut em_stack: Vec<(String, Emphasis, bool, Option<String>)> = Vec::new();
    let mut block_style: Option<(Option<usize>, &'static str)> = None;
    let mut pre = 0usize;
    let mut in_body = !src.to_ascii_lowercase().contains("<body");
    let current = |stack: &[(String, Emphasis, bool, Option<String>)]| {
        let mut e = Emphasis::default();
        let mut code = false;
        let mut link = None;
        for (_, s, c, l) in stack {
            e.bold |= s.bold;
            e.italic |= s.italic;
            e.underline |= s.underline;
            e.strike |= s.strike;
            e.superscript |= s.superscript;
            e.subscript |= s.subscript;
            code |= *c;
            if l.is_some() {
                link = l.clone();
            }
        }
        (e, code, link)
    };
    for t in tokens {
        match t {
            Token::Open(name, attrs) => {
                let mut em = Emphasis::default();
                let mut code = false;
                let mut link = None;
                match name.as_str() {
                    "body" => in_body = true,
                    "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "pre" | "blockquote" | "dt"
                    | "dd" => {
                        b.flush(&mut buf, block_style.take());
                        block_style = match name.as_str() {
                            h if h.starts_with('h') && h.len() == 2 => Some((h[1..].parse().ok(), "")),
                            "pre" => {
                                pre += 1;
                                Some((None, "Preformatted_20_Text"))
                            }
                            "blockquote" => Some((None, "Quotations")),
                            _ => None,
                        };
                        continue;
                    }
                    "br" => {
                        buf.line_break();
                        continue;
                    }
                    "ul" | "ol" => {
                        b.flush(&mut buf, block_style.take());
                        b.open_list(name == "ol");
                        continue;
                    }
                    "li" => {
                        b.flush(&mut buf, block_style.take());
                        b.open_item();
                        continue;
                    }
                    "table" => {
                        b.flush(&mut buf, block_style.take());
                        b.open_table();
                        continue;
                    }
                    "tr" => {
                        b.open_row();
                        continue;
                    }
                    "td" | "th" => {
                        b.flush(&mut buf, block_style.take());
                        let span = |k: &str| {
                            attrs
                                .iter()
                                .find(|(n, _)| n == k)
                                .and_then(|(_, v)| v.trim().parse::<usize>().ok())
                        };
                        b.open_cell(
                            span("colspan").unwrap_or(1),
                            span("rowspan").unwrap_or(1),
                            name == "th",
                        );
                        if name == "th" {
                            em.bold = true;
                        }
                    }
                    "b" | "strong" => em.bold = true,
                    "i" | "em" | "cite" | "var" => em.italic = true,
                    "u" | "ins" => em.underline = true,
                    "s" | "strike" | "del" => em.strike = true,
                    "sup" => em.superscript = true,
                    "sub" => em.subscript = true,
                    "code" | "tt" | "kbd" | "samp" => code = true,
                    "a" => link = attrs.iter().find(|(n, _)| n == "href").map(|(_, v)| v.clone()),
                    "img" => {
                        if let Some((_, alt)) = attrs.iter().find(|(n, _)| n == "alt") {
                            let (e, c, l) = current(&em_stack);
                            buf.text(alt, e, c, l);
                        }
                        continue;
                    }
                    _ => {}
                }
                em_stack.push((name, em, code, link));
            }
            Token::Close(name) => match name.as_str() {
                "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" | "dt" | "dd" => {
                    b.flush(&mut buf, block_style.take())
                }
                "pre" => {
                    b.flush(&mut buf, block_style.take());
                    pre = pre.saturating_sub(1);
                }
                "li" => {
                    b.flush(&mut buf, block_style.take());
                    b.close_item();
                }
                "ul" | "ol" => {
                    b.flush(&mut buf, block_style.take());
                    b.close_list();
                }
                "td" | "th" => {
                    b.flush(&mut buf, block_style.take());
                    b.close_cell();
                    if let Some(i) = em_stack.iter().rposition(|(n, ..)| *n == name) {
                        em_stack.truncate(i);
                    }
                }
                "tr" => b.close_row(),
                "table" => {
                    b.flush(&mut buf, block_style.take());
                    b.close_table();
                }
                _ => {
                    if let Some(i) = em_stack.iter().rposition(|(n, ..)| *n == name) {
                        em_stack.truncate(i);
                    }
                }
            },
            Token::Text(s) => {
                if !in_body {
                    continue;
                }
                let (e, c, l) = current(&em_stack);
                if pre > 0 {
                    for (i, line) in s.split('\n').enumerate() {
                        if i > 0 {
                            buf.line_break();
                        }
                        buf.text(line, e, c, l.clone());
                    }
                } else {
                    let mut collapsed = String::new();
                    let mut prev = buf.ends_with_space();
                    for ch in s.chars() {
                        if ch.is_whitespace() && ch != '\u{a0}' {
                            if !prev {
                                collapsed.push(' ');
                                prev = true;
                            }
                        } else {
                            collapsed.push(ch);
                            prev = false;
                        }
                    }
                    buf.text(&collapsed, e, c, l);
                }
            }
        }
    }
    b.flush(&mut buf, block_style.take());
    b.finish();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_and_entities() {
        let t = tokenize("<P class=x>a &amp; b&#33;</p><br/>");
        assert_eq!(t[0], Token::Open("p".into(), vec![("class".into(), "x".into())]));
        assert_eq!(t[1], Token::Text("a & b!".into()));
        assert_eq!(t[3], Token::Open("br".into(), vec![]));
    }
}
