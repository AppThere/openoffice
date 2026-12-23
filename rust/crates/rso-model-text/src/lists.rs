//! Putting paragraphs into a list and taking them out, as Format > Bullets and Numbering and
//! the Bullets On/Off and Numbering On/Off buttons do (`SwWrtShell::NumOrBulletOn`).

use rso_model_core::Value;

use crate::edit::{EditError, TextId, blocks_mut, count_paras};
use crate::model::{Block, List, ListItem, TextDocument, set_attr};

impl TextDocument {
    /// Puts paragraphs `first..=last` of a text into one list with a new list style built from
    /// `rules`, or, with no rules, takes them out of any list. Paragraphs already in a list keep
    /// their place in it and take the new style. Tables between them split the list.
    pub fn set_list(
        &mut self,
        text: &TextId,
        first: usize,
        last: usize,
        rules: Option<&Value>,
    ) -> Result<(), EditError> {
        let style = match rules {
            Some(r) => Some(self.add_list_style(r)?),
            None => None,
        };
        let blocks = blocks_mut(self, text).ok_or(EditError::NoText)?;
        let old = std::mem::take(blocks);
        let mut out: Vec<Block> = Vec::new();
        let mut run: Vec<ListItem> = Vec::new();
        let mut idx = 0;
        let flush = |run: &mut Vec<ListItem>, out: &mut Vec<Block>| {
            if let (Some(name), false) = (&style, run.is_empty()) {
                out.push(Block::List(List {
                    attrs: vec![("text:style-name".into(), name.clone())],
                    items: std::mem::take(run),
                }));
            }
        };
        for b in old {
            let n = count_paras(std::slice::from_ref(&b));
            let inside = n > 0 && idx <= last && idx + n > first;
            idx += n;
            if !inside {
                flush(&mut run, &mut out);
                out.push(b);
                continue;
            }
            match (b, &style) {
                (Block::Para(p), Some(_)) => run.push(ListItem {
                    header: false,
                    attrs: vec![],
                    blocks: vec![Block::Para(p)],
                }),
                (Block::List(l), Some(_)) => run.extend(l.items),
                (Block::List(l), None) => {
                    for item in l.items {
                        out.extend(item.blocks);
                    }
                }
                (other, _) => {
                    flush(&mut run, &mut out);
                    out.push(other);
                }
            }
        }
        flush(&mut run, &mut out);
        *self_blocks(self, text)? = out;
        Ok(())
    }
}

fn self_blocks<'a>(doc: &'a mut TextDocument, text: &TextId) -> Result<&'a mut Vec<Block>, EditError> {
    blocks_mut(doc, text).ok_or(EditError::NoText)
}

/// Sets the style of a list block (used by tests and the reader of list styles).
pub fn set_list_style(l: &mut List, name: &str) {
    set_attr(&mut l.attrs, "text:style-name", name);
}
