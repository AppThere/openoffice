//! Copying a selection out of a document and putting it back in, with its formatting, as
//! Writer's clipboard does with its own documents (`sw/source/ui/dochdl/swdtflvr.cxx`): a
//! selection inside one paragraph is a run of text; a longer one takes whole paragraphs and
//! the tables between them.

use crate::edit::{
    Cursor, EditError, Item, Leaf, Pos, TextId, blocks, blocks_mut, flatten, insert_at_para, leaves,
    paragraphs, paragraphs_mut, regroup, split_at,
};
use crate::model::{Block, Inline, Paragraph, Table, TextDocument};

/// What a copy holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Fragment {
    /// Part of a text: the first and last paragraphs may be pieces of paragraphs; blocks in
    /// between (whole paragraphs and tables) come along.
    Text(Vec<Block>),
    /// Cells copied out of a table, as a table of their own.
    Table(Table),
}

impl Fragment {
    /// The fragment as plain text, as it goes on the system clipboard: paragraphs end with a
    /// line end except the last, table cells are joined with tabs.
    pub fn plain_text(&self) -> String {
        match self {
            Fragment::Text(blocks) => {
                let mut out = Vec::new();
                for b in blocks {
                    block_text(b, &mut out);
                }
                out.join("\n")
            }
            Fragment::Table(t) => {
                let mut s = String::new();
                for r in t.rows() {
                    let cells: Vec<String> = r
                        .cells()
                        .filter(|c| !c.covered)
                        .map(|c| {
                            let mut v = Vec::new();
                            c.blocks.iter().for_each(|b| block_text(b, &mut v));
                            v.join("\n")
                        })
                        .collect();
                    s.push_str(&cells.join("\t"));
                    s.push('\n');
                }
                s
            }
        }
    }
}

fn block_text(b: &Block, out: &mut Vec<String>) {
    match b {
        Block::Para(p) => out.push(p.text()),
        Block::List(l) => l
            .items
            .iter()
            .flat_map(|i| i.blocks.iter())
            .for_each(|b| block_text(b, out)),
        Block::Section(s) => s.blocks.iter().for_each(|b| block_text(b, out)),
        Block::Table(t) => {
            for r in t.rows() {
                for c in r.cells().filter(|c| !c.covered) {
                    c.blocks.iter().for_each(|b| block_text(b, out));
                }
            }
        }
        Block::Other(_) => {}
    }
}

fn piece(p: &Paragraph, from: usize, to: usize) -> Paragraph {
    let mut ls = leaves(p);
    split_at(&mut ls, from);
    split_at(&mut ls, to);
    let mut off = 0;
    let mut kept = Vec::new();
    for l in ls {
        let w = l.width();
        let inside = if w == 0 {
            off > from && off < to
        } else {
            off >= from && off + w <= to
        };
        // Marks of tracked changes stay with the document.
        let change = matches!(&l.item, Item::Atom(e) if e.name.starts_with("text:change"));
        if inside && !change {
            kept.push(l);
        }
        off += w;
    }
    Paragraph {
        heading: p.heading,
        attrs: p.attrs.clone(),
        content: regroup(&kept, 0),
    }
}

/// Blocks of `blocks` from paragraph `first` to `last` (both counted through lists and
/// sections): the paragraphs in that range and the tables between them.
fn blocks_between(all: &[Block], first: usize, last: usize) -> Vec<Block> {
    fn go(blocks: &[Block], idx: &mut usize, first: usize, last: usize, out: &mut Vec<Block>) {
        for b in blocks {
            match b {
                Block::Para(p) => {
                    if *idx >= first && *idx <= last {
                        out.push(Block::Para(p.clone()));
                    }
                    *idx += 1;
                }
                Block::List(l) => l.items.iter().for_each(|i| go(&i.blocks, idx, first, last, out)),
                Block::Section(s) => go(&s.blocks, idx, first, last, out),
                Block::Table(t) => {
                    if *idx > first && *idx <= last {
                        out.push(Block::Table(t.clone()));
                    }
                }
                Block::Other(_) => {}
            }
        }
    }
    let mut out = Vec::new();
    go(all, &mut 0, first, last, &mut out);
    out
}

impl TextDocument {
    /// A copy of what the cursor selects.
    pub fn copy_range(&self, c: &Cursor) -> Fragment {
        let (s, e) = c.range();
        let ps = paragraphs(self, &c.text);
        let Some(first) = ps.get(s.para) else {
            return Fragment::Text(vec![]);
        };
        if s.para == e.para {
            return Fragment::Text(vec![Block::Para(piece(first, s.offset, e.offset))]);
        }
        let mut out = vec![Block::Para(piece(first, s.offset, usize::MAX))];
        if let Some(all) = blocks(self, &c.text) {
            let mut middle = blocks_between(all, s.para + 1, e.para);
            // The last paragraph comes as a piece, not whole.
            if let Some(pos) = middle.iter().rposition(|b| matches!(b, Block::Para(_))) {
                middle.remove(pos);
            }
            out.extend(middle);
        }
        if let Some(last) = ps.get(e.para) {
            out.push(Block::Para(piece(last, 0, e.offset)));
        }
        Fragment::Text(out)
    }

    /// Puts a fragment in at the cursor, replacing its selection, and leaves the cursor after it.
    pub fn paste(&mut self, c: &mut Cursor, frag: &Fragment) -> Result<(), EditError> {
        if !c.is_collapsed() {
            self.delete_range(c)?;
        }
        let at = c.point;
        match frag {
            Fragment::Table(t) => {
                let len = paragraphs(self, &c.text).get(at.para).map_or(0, |p| p.len());
                let mut para = at.para;
                if at.offset > 0 && at.offset < len {
                    self.split_paragraph(&c.text, at)?;
                    para += 1;
                } else if at.offset > 0 {
                    // At the end of a paragraph the table goes after it, before a new one.
                    self.split_paragraph(&c.text, at)?;
                    para += 1;
                }
                self.insert_table_block(&c.text, para, t.clone())?;
                c.anchor = Pos { para, offset: 0 };
                c.point = c.anchor;
                Ok(())
            }
            Fragment::Text(blocks) => {
                let paras: Vec<usize> = blocks
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| matches!(b, Block::Para(_)))
                    .map(|(i, _)| i)
                    .collect();
                if paras.len() <= 1 && blocks.len() <= 1 {
                    let content = match blocks.first() {
                        Some(Block::Para(p)) => p.content.clone(),
                        _ => vec![],
                    };
                    let width: usize = content.iter().map(Inline::width).sum();
                    {
                        let mut ps = paragraphs_mut(self, &c.text);
                        let p = ps.get_mut(at.para).ok_or(EditError::NoText)?;
                        put_inlines(p, at.offset, &content);
                    }
                    c.point = Pos {
                        para: at.para,
                        offset: at.offset + width,
                    };
                    c.anchor = c.point;
                    return Ok(());
                }
                self.split_paragraph(&c.text, at)?;
                let first = match blocks.first() {
                    Some(Block::Para(p)) => Some(p.clone()),
                    _ => None,
                };
                let last = match blocks.last() {
                    Some(Block::Para(p)) if blocks.len() > 1 => Some(p.clone()),
                    _ => None,
                };
                let start = usize::from(first.is_some());
                let end = blocks.len() - usize::from(last.is_some());
                let middle: Vec<Block> = blocks[start..end.max(start)].to_vec();
                if let Some(f) = &first {
                    let mut ps = paragraphs_mut(self, &c.text);
                    let p = ps.get_mut(at.para).ok_or(EditError::NoText)?;
                    let len = p.len();
                    put_inlines(p, len, &f.content);
                }
                let middle_paras = middle.iter().filter(|b| matches!(b, Block::Para(_))).count();
                {
                    let all = blocks_mut(self, &c.text).ok_or(EditError::NoText)?;
                    // Each goes right after the head paragraph, the last first, so they end up
                    // in order.
                    for b in middle.into_iter().rev() {
                        let mut target = at.para;
                        let mut new = Some(b);
                        insert_at_para(all, &mut target, true, &mut new);
                    }
                }
                let para = at.para + middle_paras;
                let tail_para = para + 1;
                let mut end_offset = 0;
                if let Some(l) = &last {
                    let mut ps = paragraphs_mut(self, &c.text);
                    let p = ps.get_mut(tail_para).ok_or(EditError::NoText)?;
                    put_inlines(p, 0, &l.content);
                    end_offset = l.content.iter().map(Inline::width).sum();
                }
                c.point = Pos {
                    para: tail_para,
                    offset: end_offset,
                };
                c.anchor = c.point;
                Ok(())
            }
        }
    }

    /// Takes direct character formatting off the selected text (Format > Clear Direct
    /// Formatting): the text leaves its `text:span`s; links, notes and other marks stay.
    pub fn clear_direct_formatting(&mut self, c: &Cursor) -> Result<(), EditError> {
        let (s, e) = c.range();
        let mut ps = paragraphs_mut(self, &c.text);
        for (i, p) in ps.iter_mut().enumerate().take(e.para + 1).skip(s.para) {
            let from = if i == s.para { s.offset } else { 0 };
            let to = if i == e.para { e.offset } else { usize::MAX };
            let mut ls = leaves(p);
            split_at(&mut ls, from);
            if to != usize::MAX {
                split_at(&mut ls, to);
            }
            let mut off = 0;
            for l in &mut ls {
                let w = l.width();
                if w > 0 && off >= from && off + w <= to {
                    l.frames.retain(|f| f.name != "text:span");
                }
                off += w;
            }
            p.content = regroup(&ls, 0);
        }
        Ok(())
    }

    /// Replaces the characters from `from` on in a paragraph with `chars`, one for one,
    /// keeping the formatting around each (for changing case).
    pub fn overwrite_chars(
        &mut self,
        text: &TextId,
        para: usize,
        from: usize,
        chars: &[char],
    ) -> Result<(), EditError> {
        let mut ps = paragraphs_mut(self, text);
        let p = ps.get_mut(para).ok_or(EditError::NoText)?;
        let mut ls = leaves(p);
        let mut off = 0;
        let mut k = 0;
        for l in &mut ls {
            let w = l.width();
            if let Item::Text(t) = &mut l.item {
                let mut s = String::new();
                for (i, ch) in t.chars().enumerate() {
                    let at = off + i;
                    if at >= from && k < chars.len() {
                        s.push(chars[at - from]);
                        k = at - from + 1;
                    } else {
                        s.push(ch);
                    }
                }
                *t = s;
            }
            off += w;
        }
        p.content = regroup(&ls, 0);
        Ok(())
    }
}

/// Puts inline content into a paragraph at `offset`, keeping its own spans.
fn put_inlines(p: &mut Paragraph, offset: usize, content: &[Inline]) {
    let mut ls = leaves(p);
    split_at(&mut ls, offset);
    let mut off = 0;
    let mut idx = ls.len();
    for (i, l) in ls.iter().enumerate() {
        if off >= offset && (l.width() > 0 || off > offset) {
            idx = i;
            break;
        }
        off += l.width();
    }
    let mut new: Vec<Leaf> = Vec::new();
    flatten(content, &mut Vec::new(), &mut new);
    ls.splice(idx..idx, new);
    p.content = regroup(&ls, 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rso_model_core::Element;

    fn doc(text: &str) -> TextDocument {
        let mut d = TextDocument::default();
        d.content.root = Element::new("office:document-content");
        d.styles.root = Element::new("office:document-styles").with_child(Element::new("office:styles"));
        d.set_string(&TextId::Body, text).unwrap();
        d
    }

    #[test]
    fn copy_and_paste_across_paragraphs() {
        let mut d = doc("abc\rdef\rghi");
        let mut c = d.create_cursor();
        c.go_right(&d, 1, false);
        c.go_right(&d, 5, true); // "bc\nde"
        let f = d.copy_range(&c);
        assert_eq!(f.plain_text(), "bc\nde");
        let mut at = d.create_cursor();
        at.goto_end(&d, false);
        d.paste(&mut at, &f).unwrap();
        assert_eq!(d.get_string(&TextId::Body), "abc\ndef\nghibc\nde");
        assert_eq!(at.point, Pos { para: 3, offset: 2 });
    }

    #[test]
    fn paste_inside_a_paragraph() {
        let mut d = doc("ad");
        let f = Fragment::Text(vec![Block::Para(Paragraph::with_text("bc"))]);
        let mut c = d.create_cursor();
        c.go_right(&d, 1, false);
        d.paste(&mut c, &f).unwrap();
        assert_eq!(d.get_string(&TextId::Body), "abcd");
        assert_eq!(c.point.offset, 3);
    }

    #[test]
    fn overwrite_keeps_length() {
        let mut d = doc("hello");
        d.overwrite_chars(&TextId::Body, 0, 1, &['E', 'L']).unwrap();
        assert_eq!(d.get_string(&TextId::Body), "hELlo");
    }
}
