//! Working out the formatting in effect at a point of the text: spans' styles, then the
//! paragraph's style and its parents, then the document defaults.

use rso_model_core::{Element, Value, props};

use crate::model::{Attrs, Paragraph, TextDocument, attr};
use crate::styles;

/// The styles that format text inside `spans` (outermost first) in paragraph `para`, nearest
/// first.
pub fn char_chain<'a>(doc: &'a TextDocument, spans: &[&Attrs], para: &Paragraph) -> Vec<&'a Element> {
    let mut out = Vec::new();
    for attrs in spans.iter().rev() {
        if let Some(name) = attr(attrs, "text:style-name") {
            for s in styles::chain(doc, "text", Some(name)) {
                out.push(s);
            }
        }
    }
    out.extend(styles::chain(doc, "paragraph", para.style_name()));
    out
}

/// A property's value from the first style in `chain` that sets it.
pub fn resolve(doc: &TextDocument, chain: &[&Element], name: &str) -> Option<Value> {
    let fonts = |n: &str| styles::font_family(doc, n).map(|f| f.trim_matches(['\'', '"']).to_string());
    chain.iter().find_map(|s| props::get(s, name, &fonts))
}

/// The emphasis plain formats can carry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Emphasis {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub superscript: bool,
    pub subscript: bool,
}

impl Emphasis {
    /// Reads the emphasis in effect from a style chain.
    pub fn of(doc: &TextDocument, chain: &[&Element]) -> Self {
        let f = |n: &str| resolve(doc, chain, n);
        let esc = f("CharEscapement").and_then(|v| v.as_int()).unwrap_or(0);
        Emphasis {
            bold: f("CharWeight")
                .and_then(|v| v.as_float())
                .is_some_and(|w| w >= 150.0),
            italic: f("CharPosture").and_then(|v| v.as_int()).is_some_and(|p| p != 0),
            underline: f("CharUnderline")
                .and_then(|v| v.as_int())
                .is_some_and(|u| u != 0),
            strike: f("CharStrikeout")
                .and_then(|v| v.as_int())
                .is_some_and(|s| s != 0),
            superscript: esc > 0,
            subscript: esc < 0,
        }
    }
}
