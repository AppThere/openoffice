//! Editing a document the way AOO's text API does: texts, cursors and properties.
//!
//! A [`TextId`] names a text (the body or a table cell), a [`Cursor`] marks a position or a
//! selection in it, and [`TextDocument::set_property`] / [`TextDocument::get_property`] set and
//! read character and paragraph properties by their API names. Formatting goes into automatic
//! styles, as Writer writes it to ODF, so a document edited here saves the way Writer saves.
//! The behaviour follows `sw/source/core/unocore` (`unotext.cxx`, `unoobj.cxx`, `unocrsrhelper.cxx`).

use rso_model_core::{Element, Node, Value, props};

use crate::format;
use crate::model::{Attrs, Block, Inline, Paragraph, Span, TextDocument, attr, set_attr, text_to_inlines};
use crate::styles;

/// A text in the document: the body, or a cell of a table (tables counted in document order).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextId {
    Body,
    Cell { table: usize, cell: String },
}

/// A place in a text: a paragraph (counted through lists and sections, not into tables) and a
/// character offset in it, counted as Writer counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub para: usize,
    pub offset: usize,
}

/// A text cursor: a point and, when it has a selection, an anchor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub text: TextId,
    pub anchor: Pos,
    pub point: Pos,
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum EditError {
    #[error("there is no such text")]
    NoText,
    #[error("unknown property `{0}`")]
    UnknownProperty(String),
    #[error("property `{name}` can't take {value}")]
    BadValue { name: String, value: String },
}

impl From<props::PropError> for EditError {
    fn from(e: props::PropError) -> Self {
        match e {
            props::PropError::Unknown(n) => EditError::UnknownProperty(n),
            props::PropError::BadValue { name, value } => EditError::BadValue { name, value },
        }
    }
}

pub(crate) fn bad(name: &str, v: &Value) -> EditError {
    EditError::BadValue {
        name: name.to_string(),
        value: format!("{v:?}"),
    }
}

// ---------------------------------------------------------------------------------------------
// Finding texts and paragraphs

/// Every table in document order, as paths of block indices.
fn collect_tables<'a>(blocks: &'a [Block], out: &mut Vec<&'a crate::model::Table>) {
    for b in blocks {
        match b {
            Block::Table(t) => {
                out.push(t);
                for r in t.rows() {
                    for c in r.cells() {
                        collect_tables(&c.blocks, out);
                    }
                }
            }
            Block::List(l) => l.items.iter().for_each(|i| collect_tables(&i.blocks, out)),
            Block::Section(s) => collect_tables(&s.blocks, out),
            _ => {}
        }
    }
}

fn tables_in(b: &Block) -> usize {
    let mut v = Vec::new();
    collect_tables(std::slice::from_ref(b), &mut v);
    v.len()
}

fn nth_table_mut(blocks: &mut [Block], mut n: usize) -> Option<&mut crate::model::Table> {
    for b in blocks.iter_mut() {
        let count = tables_in(b);
        if n >= count {
            n -= count;
            continue;
        }
        return match b {
            Block::Table(t) => {
                if n == 0 {
                    return Some(t);
                }
                n -= 1;
                for r in t.rows_mut() {
                    for c in r.cells_mut() {
                        let inner: usize = c.blocks.iter().map(tables_in).sum();
                        if n < inner {
                            return nth_table_mut(&mut c.blocks, n);
                        }
                        n -= inner;
                    }
                }
                None
            }
            Block::List(l) => {
                for i in &mut l.items {
                    let inner: usize = i.blocks.iter().map(tables_in).sum();
                    if n < inner {
                        return nth_table_mut(&mut i.blocks, n);
                    }
                    n -= inner;
                }
                None
            }
            Block::Section(s) => nth_table_mut(&mut s.blocks, n),
            _ => None,
        };
    }
    None
}

/// The tables of the document in order.
pub fn tables(doc: &TextDocument) -> Vec<&crate::model::Table> {
    let mut v = Vec::new();
    collect_tables(&doc.body, &mut v);
    v
}

/// The `n`th table of the document (in document order).
pub fn table_mut(doc: &mut TextDocument, n: usize) -> Option<&mut crate::model::Table> {
    nth_table_mut(&mut doc.body, n)
}

/// The name of a cell from its column and row (0-based): `A1`, `B3`, `AA12`.
pub fn cell_name(col: usize, row: usize) -> String {
    let mut c = col;
    let mut letters = Vec::new();
    loop {
        // Writer counts A..Z then a..z, then AA...
        let d = c % 52;
        letters.push(if d < 26 {
            (b'A' + d as u8) as char
        } else {
            (b'a' + (d - 26) as u8) as char
        });
        if c < 52 {
            break;
        }
        c = c / 52 - 1;
    }
    letters.reverse();
    format!("{}{}", letters.into_iter().collect::<String>(), row + 1)
}

/// Column and row (0-based) from a cell name.
pub fn parse_cell_name(name: &str) -> Option<(usize, usize)> {
    let split = name.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = name.split_at(split);
    if letters.is_empty() {
        return None;
    }
    let row: usize = digits.parse().ok()?;
    let mut col = 0usize;
    for (i, ch) in letters.chars().enumerate() {
        let d = match ch {
            'A'..='Z' => ch as usize - 'A' as usize,
            'a'..='z' => ch as usize - 'a' as usize + 26,
            _ => return None,
        };
        col = if i == 0 { d } else { (col + 1) * 52 + d };
    }
    Some((col, row.checked_sub(1)?))
}

pub(crate) fn blocks_mut<'a>(doc: &'a mut TextDocument, text: &TextId) -> Option<&'a mut Vec<Block>> {
    match text {
        TextId::Body => Some(&mut doc.body),
        TextId::Cell { table, cell } => {
            let (col, row) = parse_cell_name(cell)?;
            let t = table_mut(doc, *table)?;
            let r = t.rows_mut().into_iter().nth(row)?;
            let c = r.cells_mut().nth(col)?;
            Some(&mut c.blocks)
        }
    }
}

pub(crate) fn blocks<'a>(doc: &'a TextDocument, text: &TextId) -> Option<&'a Vec<Block>> {
    match text {
        TextId::Body => Some(&doc.body),
        TextId::Cell { table, cell } => {
            let (col, row) = parse_cell_name(cell)?;
            let t = *tables(doc).get(*table)?;
            let r = t.rows().into_iter().nth(row)?;
            let c = r.cells().nth(col)?;
            Some(&c.blocks)
        }
    }
}

pub(crate) fn paras<'a>(blocks: &'a [Block], out: &mut Vec<&'a Paragraph>) {
    for b in blocks {
        match b {
            Block::Para(p) => out.push(p),
            Block::List(l) => l.items.iter().for_each(|i| paras(&i.blocks, out)),
            Block::Section(s) => paras(&s.blocks, out),
            _ => {}
        }
    }
}

pub(crate) fn paras_mut<'a>(blocks: &'a mut [Block], out: &mut Vec<&'a mut Paragraph>) {
    for b in blocks {
        match b {
            Block::Para(p) => out.push(p),
            Block::List(l) => l.items.iter_mut().for_each(|i| paras_mut(&mut i.blocks, out)),
            Block::Section(s) => paras_mut(&mut s.blocks, out),
            _ => {}
        }
    }
}

/// The paragraphs of a text in order.
pub fn paragraphs<'a>(doc: &'a TextDocument, text: &TextId) -> Vec<&'a Paragraph> {
    let mut v = Vec::new();
    if let Some(b) = blocks(doc, text) {
        paras(b, &mut v);
    }
    v
}

/// Calls `f` on each paragraph of a text, for changing.
pub(crate) fn for_each_paragraph_mut(
    doc: &mut TextDocument,
    text: &TextId,
    f: &mut dyn FnMut(&mut Paragraph),
) {
    for p in paragraphs_mut(doc, text) {
        f(p);
    }
}

pub(crate) fn paragraphs_mut<'a>(doc: &'a mut TextDocument, text: &TextId) -> Vec<&'a mut Paragraph> {
    let mut v = Vec::new();
    if let Some(b) = blocks_mut(doc, text) {
        paras_mut(b, &mut v);
    }
    v
}

// ---------------------------------------------------------------------------------------------
// Inline content as leaves with the spans around them

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Frame {
    pub(crate) name: String,
    pub(crate) attrs: Attrs,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Item {
    Text(String),
    Tab,
    LineBreak,
    Atom(Element),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Leaf {
    pub(crate) item: Item,
    /// Spans around the leaf, outermost first.
    pub(crate) frames: Vec<Frame>,
}

impl Leaf {
    pub(crate) fn width(&self) -> usize {
        match &self.item {
            Item::Text(t) => t.chars().count(),
            Item::Tab | Item::LineBreak => 1,
            Item::Atom(e) => Inline::Atom(e.clone()).width(),
        }
    }
}

pub(crate) fn flatten(content: &[Inline], frames: &mut Vec<Frame>, out: &mut Vec<Leaf>) {
    for i in content {
        let item = match i {
            Inline::Span(s) => {
                frames.push(Frame {
                    name: s.name.clone(),
                    attrs: s.attrs.clone(),
                });
                flatten(&s.content, frames, out);
                frames.pop();
                continue;
            }
            Inline::Text(t) => Item::Text(t.clone()),
            Inline::Tab => Item::Tab,
            Inline::LineBreak => Item::LineBreak,
            Inline::Atom(e) => Item::Atom(e.clone()),
        };
        out.push(Leaf {
            item,
            frames: frames.clone(),
        });
    }
}

/// Puts `items` into `p` at `offset`, formatted like the leaf before them, as typing does.
pub(crate) fn insert_items(p: &mut Paragraph, offset: usize, items: Vec<Item>) {
    let mut ls = leaves(p);
    split_at(&mut ls, offset);
    let mut idx = 0;
    let mut at = 0;
    while idx < ls.len() && at + ls[idx].width() <= offset && (at < offset || ls[idx].width() == 0) {
        at += ls[idx].width();
        idx += 1;
    }
    let frames = if idx > 0 {
        ls[idx - 1].frames.clone()
    } else {
        ls.first().map(|l| l.frames.clone()).unwrap_or_default()
    };
    let new: Vec<Leaf> = items
        .into_iter()
        .map(|item| Leaf {
            item,
            frames: frames.clone(),
        })
        .collect();
    ls.splice(idx..idx, new);
    p.content = regroup(&ls, 0);
}

pub(crate) fn leaves(p: &Paragraph) -> Vec<Leaf> {
    let mut out = Vec::new();
    flatten(&p.content, &mut Vec::new(), &mut out);
    out
}

/// Rebuilds inline content from leaves, joining neighbours under equal spans.
pub(crate) fn regroup(leaves: &[Leaf], depth: usize) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::new();
    let mut i = 0;
    while i < leaves.len() {
        let l = &leaves[i];
        if l.frames.len() <= depth {
            let inline = match &l.item {
                Item::Text(t) => {
                    if let Some(Inline::Text(prev)) = out.last_mut() {
                        prev.push_str(t);
                        i += 1;
                        continue;
                    }
                    Inline::Text(t.clone())
                }
                Item::Tab => Inline::Tab,
                Item::LineBreak => Inline::LineBreak,
                Item::Atom(e) => Inline::Atom(e.clone()),
            };
            out.push(inline);
            i += 1;
            continue;
        }
        let frame = &l.frames[depth];
        let mut j = i + 1;
        while j < leaves.len() && leaves[j].frames.len() > depth && &leaves[j].frames[depth] == frame {
            j += 1;
        }
        out.push(Inline::Span(Span {
            name: frame.name.clone(),
            attrs: frame.attrs.clone(),
            content: regroup(&leaves[i..j], depth + 1),
        }));
        i = j;
    }
    out
}

/// Splits leaves so that `at` falls between two of them.
pub(crate) fn split_at(leaves: &mut Vec<Leaf>, at: usize) {
    let mut pos = 0;
    for i in 0..leaves.len() {
        let w = leaves[i].width();
        if pos < at && at < pos + w {
            if let Item::Text(t) = &leaves[i].item {
                let k = at - pos;
                let byte = t.char_indices().nth(k).map_or(t.len(), |(b, _)| b);
                let (a, b) = t.split_at(byte);
                let (a, b) = (a.to_string(), b.to_string());
                let mut second = leaves[i].clone();
                second.item = Item::Text(b);
                leaves[i].item = Item::Text(a);
                leaves.insert(i + 1, second);
            }
            return;
        }
        pos += w;
        if pos >= at {
            return;
        }
    }
}

/// Indices of the leaves inside `[from, to)`. A zero-width leaf counts when it sits inside.
/// Zero-width atoms (marks) between two offsets: strictly inside unless `from_incl` /
/// `to_incl` take in those at the ends.
pub(crate) fn zero_width_between(
    leaves: &[Leaf],
    from: usize,
    to: usize,
    from_incl: bool,
    to_incl: bool,
) -> Vec<usize> {
    let mut out = Vec::new();
    let mut pos = 0;
    for (i, l) in leaves.iter().enumerate() {
        let w = l.width();
        if w == 0 && matches!(l.item, Item::Atom(_)) {
            let after_from = if from_incl { pos >= from } else { pos > from };
            let before_to = if to_incl { pos <= to } else { pos < to };
            if after_from && before_to {
                out.push(i);
            }
        }
        pos += w;
    }
    out
}

fn atom(l: &Leaf) -> Element {
    match &l.item {
        Item::Atom(a) => a.clone(),
        _ => Element::new("text:span"),
    }
}

fn offset_of(leaves: &[Leaf], idx: usize) -> usize {
    leaves[..idx].iter().map(Leaf::width).sum()
}

fn first_wide_after(leaves: &[Leaf], from: usize) -> usize {
    (from..leaves.len())
        .find(|&i| leaves[i].width() > 0)
        .unwrap_or(leaves.len())
}

/// For a mark that comes in two halves (`text:bookmark-start` and `-end`, reference marks,
/// change and comment ranges): its kind and the name that pairs the halves.
fn mark_half(e: &Element) -> Option<(&str, bool, &str)> {
    let (base, start) = if let Some(b) = e.name.strip_suffix("-start") {
        (b, true)
    } else {
        (e.name.strip_suffix("-end")?, false)
    };
    let id = e
        .attr("text:name")
        .or_else(|| e.attr("text:change-id"))
        .or_else(|| e.attr("office:name"))
        .unwrap_or_default();
    Some((base, start, id))
}

/// The halves among `inside` whose other half is not among them.
fn surviving_halves(inside: &[Element]) -> Vec<Element> {
    inside
        .iter()
        .filter(|e| match mark_half(e) {
            Some((base, start, id)) => !inside
                .iter()
                .any(|o| mark_half(o).is_some_and(|(b, s2, i2)| b == base && s2 != start && i2 == id)),
            None => false,
        })
        .cloned()
        .collect()
}

/// Of the marks at `inside` (indexes into `leaves`), those a deletion removes: whole marks
/// and both halves of a pair that both lie inside.
fn marks_to_remove(leaves: &[Leaf], inside: &[usize]) -> Vec<usize> {
    let els: Vec<Element> = inside.iter().map(|&i| atom(&leaves[i])).collect();
    let keep = surviving_halves(&els);
    inside
        .iter()
        .zip(&els)
        .filter(|(_, e)| !keep.contains(e))
        .map(|(&i, _)| i)
        .collect()
}

pub(crate) fn leaves_in(leaves: &[Leaf], from: usize, to: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let mut pos = 0;
    for (i, l) in leaves.iter().enumerate() {
        let w = l.width();
        if w > 0 && pos >= from && pos + w <= to {
            out.push(i);
        }
        pos += w;
    }
    out
}

/// The leaf whose formatting shows at an offset: the character before it, or the first one at
/// the start of the paragraph.
pub(crate) fn leaf_at(leaves: &[Leaf], offset: usize) -> Option<&Leaf> {
    let target = offset.saturating_sub(1);
    let mut pos = 0;
    for l in leaves {
        let w = l.width();
        if w > 0 && target < pos + w {
            return Some(l);
        }
        pos += w;
    }
    leaves.iter().rev().find(|l| l.width() > 0)
}

// ---------------------------------------------------------------------------------------------
// Automatic styles

/// The `office:automatic-styles` of `content.xml`, created if missing.
pub(crate) fn auto_styles(doc: &mut TextDocument) -> &mut Element {
    doc.content.root.child_or_insert("office:automatic-styles")
}

fn same_style(a: &Element, b: &Element) -> bool {
    let strip = |e: &Element| {
        let mut e = e.clone();
        e.remove_attr("style:name");
        e
    };
    strip(a) == strip(b)
}

/// Adds an automatic style, or finds an equal one, and returns its name.
pub fn add_auto_style(doc: &mut TextDocument, mut style: Element, prefix: &str) -> String {
    let auto = auto_styles(doc);
    if let Some(found) = auto
        .elements()
        .find(|e| e.name == style.name && same_style(e, &style))
        .and_then(|e| e.attr("style:name"))
    {
        return found.to_string();
    }
    let taken = |n: &str| auto.elements().any(|e| e.attr("style:name") == Some(n));
    let name = (1..).map(|i| format!("{prefix}{i}")).find(|n| !taken(n)).unwrap();
    style.set_attr("style:name", name.as_str());
    auto.children.push(Node::Element(style));
    name
}

/// A fresh automatic style for `family` based on `from`: a copy of it if it is automatic,
/// else a new style whose parent it is.
fn derive_style(doc: &TextDocument, family: &str, from: Option<&str>) -> Element {
    if let Some(name) = from
        && styles::is_automatic(doc, family, name)
        && let Some(s) = styles::style(doc, family, name)
    {
        return s.clone();
    }
    let mut e = Element::new("style:style").with_attr("style:family", family);
    if let Some(parent) = from {
        e.set_attr("style:parent-style-name", parent);
    }
    e
}

/// ODF's encoding of style names: characters other than letters, digits, `.`, `-` and `_`
/// become `_xx_` in hex (a space is `_20_`).
pub fn encode_style_name(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        let ok = c.is_alphanumeric() && (i > 0 || !c.is_ascii_digit()) || (i > 0 && matches!(c, '.' | '-'));
        if ok || (c == '_' && i > 0) {
            out.push(c);
        } else {
            out.push_str(&format!("_{:x}_", c as u32));
        }
    }
    out
}

/// The display name an encoded style name stands for.
pub fn decode_style_name(name: &str) -> String {
    let mut out = String::new();
    let mut rest = name;
    while let Some(i) = rest.find('_') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        if let Some(j) = after.find('_')
            && j > 0
            && let Ok(code) = u32::from_str_radix(&after[..j], 16)
            && let Some(c) = char::from_u32(code)
        {
            out.push(c);
            rest = &after[j + 1..];
        } else {
            out.push('_');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// A style's API name: its display name, or its decoded name.
fn display_name(doc: &TextDocument, family: &str, name: &str) -> String {
    styles::style(doc, family, name)
        .and_then(|s| s.attr("style:display-name"))
        .map(str::to_string)
        .unwrap_or_else(|| decode_style_name(name))
}

/// Writer's programmatic name for a pool style the API was given by its UI name (the setter
/// takes either; the getter returns the programmatic one), after `SwStyleNameMapper`.
pub fn programmatic_name<'a>(family: &str, api: &'a str) -> &'a str {
    const TEXT: &[(&str, &str)] = &[
        ("Footnote Characters", "Footnote Symbol"),
        ("Caption Characters", "Caption characters"),
        ("Bullets", "Bullet Symbols"),
        ("Internet Link", "Internet link"),
        ("Endnote Characters", "Endnote Symbol"),
        ("Quotation", "Citation"),
    ];
    const PAGE: &[(&str, &str)] = &[("Default", "Standard")];
    const PARA: &[(&str, &str)] = &[("Default", "Standard")];
    let table = match family {
        "text" => TEXT,
        "page" => PAGE,
        "paragraph" => PARA,
        _ => &[],
    };
    table
        .iter()
        .find(|(ui, _)| *ui == api)
        .map_or(api, |(_, prog)| *prog)
}

/// Writer keeps lengths in twips, so a length set in 1/100 mm comes back as the nearest value a
/// whole number of twips gives (4000 reads 4001). This applies that rounding as the value is set.
pub fn to_twips_and_back(mm100: i64) -> i64 {
    let twips = if mm100 >= 0 {
        (mm100 * 72 + 63) / 127
    } else {
        (mm100 * 72 - 63) / 127
    };
    if twips >= 0 {
        (twips * 127 + 36) / 72
    } else {
        (twips * 127 - 36) / 72
    }
}

pub(crate) fn writer_units(name: &str, value: &Value) -> Value {
    use rso_model_core::props::{Conv, def};
    let round_field = |v: &Value, field: &str| -> Value {
        match v {
            Value::Struct(fields) => Value::Struct(
                fields
                    .iter()
                    .map(|(k, x)| match (k == field, x) {
                        (true, Value::Int(i)) => (k.clone(), Value::Int(to_twips_and_back(*i))),
                        _ => (k.clone(), x.clone()),
                    })
                    .collect(),
            ),
            other => other.clone(),
        }
    };
    match name {
        // Proportional spacing (mode 0) is a percentage, not a length.
        "ParaLineSpacing" if value.field("Mode").and_then(Value::as_int).unwrap_or(0) != 0 => {
            round_field(value, "Height")
        }
        "ParaTabStops" => match value {
            Value::Seq(stops) => Value::Seq(stops.iter().map(|t| round_field(t, "Position")).collect()),
            other => other.clone(),
        },
        "DropCapFormat" => round_field(value, "Distance"),
        _ => match (def(name).map(|d| d.conv), value) {
            (Some(Conv::Length(_) | Conv::LengthOrNormal(_)), Value::Int(i)) => {
                Value::Int(to_twips_and_back(*i))
            }
            _ => value.clone(),
        },
    }
}

/// The stored name of a named style from its API name.
pub(crate) fn stored_name(doc: &TextDocument, family: &str, api: &str) -> String {
    let api = programmatic_name(family, api);
    if let Some(n) = styles::named(doc).and_then(|s| {
        s.elements()
            .find(|e| {
                e.attr("style:family") == Some(family)
                    && (e.attr("style:display-name") == Some(api) || e.attr("style:name") == Some(api))
            })
            .and_then(|e| e.attr("style:name"))
    }) {
        return n.to_string();
    }
    encode_style_name(api)
}

fn ensure_font(doc: &mut TextDocument, family: &str) {
    for root in [&mut doc.content.root, &mut doc.styles.root] {
        let decls = root.child_or_insert("office:font-face-decls");
        if decls.elements().any(|e| e.attr("style:name") == Some(family)) {
            continue;
        }
        let quoted = if family.contains(' ') {
            format!("'{family}'")
        } else {
            family.to_string()
        };
        decls.children.push(Node::Element(
            Element::new("style:font-face")
                .with_attr("style:name", family)
                .with_attr("svg:font-family", quoted),
        ));
    }
}

// ---------------------------------------------------------------------------------------------
// Properties

/// Which object a property belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Char,
    Para,
}

const CHAR_SPECIAL: &[&str] = &[
    "CharStyleName",
    "HyperLinkURL",
    "HyperLinkTarget",
    "HyperLinkName",
];

const PARA_SPECIAL: &[&str] = &[
    "ParaStyleName",
    "ParaTabStops",
    "DropCapFormat",
    "DropCapWholeWord",
    "DropCapCharStyleName",
    "OutlineLevel",
    "NumberingRules",
    "NumberingStartValue",
    "ParaIsNumberingRestart",
    "NumberingLevel",
    "NumberingIsNumber",
    "ParaBackGraphicLocation",
    "PageDescName",
];

fn kind(name: &str) -> Option<Kind> {
    if CHAR_SPECIAL.contains(&name) {
        return Some(Kind::Char);
    }
    if PARA_SPECIAL.contains(&name) {
        return Some(Kind::Para);
    }
    let d = props::def(name)?;
    Some(match d.group {
        props::Group::Text => Kind::Char,
        _ => Kind::Para,
    })
}

/// What a property reads as when no style sets it: the defaults of Writer's item pool.
pub fn default_value(name: &str) -> Option<Value> {
    use Value::*;
    Some(match name {
        "CharBackColor" | "CharColor" | "CharUnderlineColor" | "CharOverlineColor" | "ParaBackColor" => {
            Int(-1)
        }
        "CharWeight" | "CharWeightAsian" | "CharWeightComplex" => Float(100.0),
        "CharHeight" | "CharHeightAsian" | "CharHeightComplex" => Float(12.0),
        "CharPosture"
        | "CharPostureAsian"
        | "CharPostureComplex"
        | "CharUnderline"
        | "CharOverline"
        | "CharStrikeout"
        | "CharEscapement"
        | "CharCaseMap"
        | "CharRelief"
        | "CharRotation"
        | "CharKerning"
        | "CharEmphasis"
        | "ParaAdjust"
        | "ParaLastLineAdjust"
        | "ParaLeftMargin"
        | "ParaRightMargin"
        | "ParaTopMargin"
        | "ParaBottomMargin"
        | "ParaFirstLineIndent"
        | "ParaVertAlignment"
        | "BreakType"
        | "ParaLineNumberStartValue"
        | "OutlineLevel"
        | "TopBorderDistance"
        | "BottomBorderDistance"
        | "LeftBorderDistance"
        | "RightBorderDistance" => Int(0),
        "CharEscapementHeight" | "CharScaleWidth" => Int(100),
        "CharHidden"
        | "CharFlash"
        | "CharContoured"
        | "CharShadowed"
        | "CharWordMode"
        | "CharUnderlineHasColor"
        | "CharOverlineHasColor"
        | "CharRotationIsFitToLine"
        | "ParaIsAutoFirstLineIndent"
        | "ParaExpandSingleWord"
        | "ParaKeepTogether"
        | "ParaIsNumberingRestart"
        | "DropCapWholeWord" => Bool(false),
        "CharAutoKerning" | "ParaSplit" | "ParaLineNumberCount" => Bool(true),
        "ParaWidows" | "ParaOrphans" => Int(2),
        "ParaLineSpacing" => Value::record([("Mode", Int(0)), ("Height", Int(100))]),
        "CharStyleName"
        | "HyperLinkURL"
        | "HyperLinkTarget"
        | "HyperLinkName"
        | "PageDescName"
        | "NumberingStyleName"
        | "DropCapCharStyleName" => Str(String::new()),
        "DropCapFormat" => Value::record([("Lines", Int(0)), ("Count", Int(0)), ("Distance", Int(0))]),
        "ParaTabStops" => Seq(vec![]),
        "NumberingStartValue" => Int(-1),
        _ => return None,
    })
}

impl Cursor {
    /// A collapsed cursor at the start of a text.
    pub fn new(text: TextId) -> Self {
        Cursor {
            text,
            anchor: Pos::default(),
            point: Pos::default(),
        }
    }

    pub fn is_collapsed(&self) -> bool {
        self.anchor == self.point
    }

    /// The selection as `(start, end)`.
    pub fn range(&self) -> (Pos, Pos) {
        if self.anchor <= self.point {
            (self.anchor, self.point)
        } else {
            (self.point, self.anchor)
        }
    }

    fn moved(&mut self, to: Pos, expand: bool) {
        self.point = to;
        if !expand {
            self.anchor = to;
        }
    }

    pub fn goto_start(&mut self, expand: bool) {
        self.moved(Pos::default(), expand);
    }

    pub fn goto_end(&mut self, doc: &TextDocument, expand: bool) {
        let ps = paragraphs(doc, &self.text);
        let end = ps.last().map_or(Pos::default(), |p| Pos {
            para: ps.len() - 1,
            offset: p.len(),
        });
        self.moved(end, expand);
    }

    /// Moves right `n` characters; a paragraph end counts as one. Returns false if the text
    /// ended first, leaving the cursor as far as it got.
    pub fn go_right(&mut self, doc: &TextDocument, n: usize, expand: bool) -> bool {
        let ps = paragraphs(doc, &self.text);
        let mut p = self.point;
        let mut ok = true;
        for _ in 0..n {
            let len = ps.get(p.para).map_or(0, |x| x.len());
            if p.offset < len {
                p.offset += 1;
            } else if p.para + 1 < ps.len() {
                p = Pos {
                    para: p.para + 1,
                    offset: 0,
                };
            } else {
                ok = false;
                break;
            }
        }
        self.moved(p, expand);
        ok
    }

    pub fn go_left(&mut self, doc: &TextDocument, n: usize, expand: bool) -> bool {
        let ps = paragraphs(doc, &self.text);
        let mut p = self.point;
        let mut ok = true;
        for _ in 0..n {
            if p.offset > 0 {
                p.offset -= 1;
            } else if p.para > 0 {
                p.para -= 1;
                p.offset = ps.get(p.para).map_or(0, |x| x.len());
            } else {
                ok = false;
                break;
            }
        }
        self.moved(p, expand);
        ok
    }

    pub fn goto_end_of_paragraph(&mut self, doc: &TextDocument, expand: bool) {
        let len = paragraphs(doc, &self.text)
            .get(self.point.para)
            .map_or(0, |p| p.len());
        self.moved(
            Pos {
                para: self.point.para,
                offset: len,
            },
            expand,
        );
    }

    pub fn goto_start_of_paragraph(&mut self, expand: bool) {
        self.moved(
            Pos {
                para: self.point.para,
                offset: 0,
            },
            expand,
        );
    }

    pub fn goto_next_paragraph(&mut self, doc: &TextDocument, expand: bool) -> bool {
        if self.point.para + 1 < paragraphs(doc, &self.text).len() {
            self.moved(
                Pos {
                    para: self.point.para + 1,
                    offset: 0,
                },
                expand,
            );
            true
        } else {
            false
        }
    }

    /// `gotoRange(self, false)` in AOO: the cursor's own range is copied onto itself, and
    /// setting the mark copies the point first, so the cursor collapses to its point.
    pub fn goto_own_range(&mut self) {
        self.anchor = self.point;
    }

    pub fn collapse_to_start(&mut self) {
        let (s, _) = self.range();
        self.anchor = s;
        self.point = s;
    }

    pub fn collapse_to_end(&mut self) {
        let (_, e) = self.range();
        self.anchor = e;
        self.point = e;
    }
}

impl TextDocument {
    /// A cursor at the start of the body.
    pub fn create_cursor(&self) -> Cursor {
        Cursor::new(TextId::Body)
    }

    /// The whole text of a text, paragraphs joined with Writer's paragraph separator (`\n`
    /// between paragraphs in `getString`).
    pub fn get_string(&self, text: &TextId) -> String {
        paragraphs(self, text)
            .iter()
            .map(|p| p.text())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The text a cursor selects.
    pub fn selected_string(&self, c: &Cursor) -> String {
        let ps = paragraphs(self, &c.text);
        let (s, e) = c.range();
        let mut out = Vec::new();
        for (i, p) in ps.iter().enumerate().take(e.para + 1).skip(s.para) {
            let t: Vec<char> = p.text().chars().collect();
            let from = if i == s.para { s.offset.min(t.len()) } else { 0 };
            let to = if i == e.para {
                e.offset.min(t.len())
            } else {
                t.len()
            };
            out.push(t[from..to].iter().collect::<String>());
        }
        out.join("\n")
    }

    /// Replaces a text with `s`: `\r` and `\n` followed by... start new paragraphs as
    /// `XText::setString` does (`\r` ends a paragraph; `\n` is a line break). The first
    /// paragraph's attributes go to every new paragraph.
    pub fn set_string(&mut self, text: &TextId, s: &str) -> Result<(), EditError> {
        let template = paragraphs(self, text)
            .first()
            .map(|p| p.attrs.clone())
            .unwrap_or_else(|| {
                let style = if matches!(text, TextId::Body) {
                    "Standard"
                } else {
                    "Table_20_Contents"
                };
                vec![("text:style-name".to_string(), style.to_string())]
            });
        let blocks = blocks_mut(self, text).ok_or(EditError::NoText)?;
        let kept: Vec<Block> = blocks
            .drain(..)
            .filter(|b| {
                matches!(b, Block::Other(e) if e.is("text:sequence-decls") || e.is("text:variable-decls")
                    || e.is("text:user-field-decls") || e.is("office:forms"))
            })
            .collect();
        *blocks = kept;
        for line in s.split('\r') {
            let mut p = Paragraph::new();
            p.attrs = template.clone();
            p.content = text_to_inlines(line);
            blocks.push(Block::Para(p));
        }
        Ok(())
    }

    /// Inserts an object that sits in the text as one character, such as a field, at the
    /// cursor (replacing its selection when `absorb`), and leaves the cursor after it.
    pub fn insert_atom(&mut self, c: &mut Cursor, e: Element, absorb: bool) -> Result<(), EditError> {
        if absorb && !c.is_collapsed() {
            self.delete_range(c)?;
        }
        let pos = c.point;
        let width = Inline::Atom(e.clone()).width();
        {
            let mut ps = paragraphs_mut(self, &c.text);
            let p = ps.get_mut(pos.para).ok_or(EditError::NoText)?;
            insert_items(p, pos.offset, vec![Item::Atom(e)]);
        }
        let point = Pos {
            para: pos.para,
            offset: pos.offset + width,
        };
        c.anchor = point;
        c.point = point;
        Ok(())
    }

    /// Inserts `s` at the cursor (replacing its selection when `absorb`), then leaves the
    /// cursor after it. `\r` starts a new paragraph.
    pub fn insert_string(&mut self, c: &mut Cursor, s: &str, absorb: bool) -> Result<(), EditError> {
        if absorb && !c.is_collapsed() {
            self.delete_range(c)?;
        }
        let pos = c.point;
        let mut parts = s.split('\r');
        let first = parts.next().unwrap_or_default();
        {
            let mut ps = paragraphs_mut(self, &c.text);
            let p = ps.get_mut(pos.para).ok_or(EditError::NoText)?;
            let items = text_to_inlines(first)
                .into_iter()
                .map(|i| match i {
                    Inline::Text(t) => Item::Text(t),
                    Inline::Tab => Item::Tab,
                    _ => Item::LineBreak,
                })
                .collect();
            insert_items(p, pos.offset, items);
        }
        let mut point = Pos {
            para: pos.para,
            offset: pos.offset + first.chars().count(),
        };
        for part in parts {
            self.split_paragraph(&c.text, point)?;
            point = Pos {
                para: point.para + 1,
                offset: 0,
            };
            if !part.is_empty() {
                let mut tmp = Cursor {
                    text: c.text.clone(),
                    anchor: point,
                    point,
                };
                self.insert_string(&mut tmp, part, false)?;
                point = tmp.point;
            }
        }
        c.anchor = point;
        c.point = point;
        Ok(())
    }

    /// Splits a paragraph at a position; the new paragraph gets the same attributes.
    pub fn split_paragraph(&mut self, text: &TextId, at: Pos) -> Result<(), EditError> {
        let blocks = blocks_mut(self, text).ok_or(EditError::NoText)?;
        fn go(blocks: &mut Vec<Block>, target: &mut usize, at: usize) -> bool {
            let mut i = 0;
            while i < blocks.len() {
                match &mut blocks[i] {
                    Block::Para(p) => {
                        if *target == 0 {
                            let mut ls = leaves(p);
                            split_at(&mut ls, at);
                            let mut pos = 0;
                            let mut k = 0;
                            while k < ls.len()
                                && pos + ls[k].width() <= at
                                && (pos < at || ls[k].width() == 0)
                            {
                                pos += ls[k].width();
                                k += 1;
                            }
                            let tail = ls.split_off(k);
                            p.content = regroup(&ls, 0);
                            let mut q = Paragraph {
                                heading: p.heading,
                                attrs: p.attrs.clone(),
                                content: regroup(&tail, 0),
                            };
                            // A new paragraph after a heading is not a list restart.
                            q.attrs
                                .retain(|(k, _)| k != "text:restart-numbering" && k != "text:start-value");
                            blocks.insert(i + 1, Block::Para(q));
                            return true;
                        }
                        *target -= 1;
                    }
                    Block::List(l) => {
                        for item in &mut l.items {
                            if go(&mut item.blocks, target, at) {
                                return true;
                            }
                        }
                    }
                    Block::Section(s) => {
                        if go(&mut s.blocks, target, at) {
                            return true;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            false
        }
        let mut t = at.para;
        if go(blocks, &mut t, at.offset) {
            Ok(())
        } else {
            Err(EditError::NoText)
        }
    }

    /// Deletes the selected text and collapses the cursor.
    pub fn delete_range(&mut self, c: &mut Cursor) -> Result<(), EditError> {
        let (s, e) = c.range();
        if s.para == e.para {
            let mut ps = paragraphs_mut(self, &c.text);
            let p = ps.get_mut(s.para).ok_or(EditError::NoText)?;
            let mut ls = leaves(p);
            split_at(&mut ls, s.offset);
            split_at(&mut ls, e.offset);
            let mut drop = leaves_in(&ls, s.offset, e.offset);
            // Marks inside the range go with it unless the other half of a bookmark or
            // reference lies outside; those stay, at the start of the range.
            let inside = zero_width_between(&ls, s.offset, e.offset, false, false);
            let gone = marks_to_remove(&ls, &inside);
            drop.extend(gone);
            drop.sort_unstable();
            for i in drop.into_iter().rev() {
                ls.remove(i);
            }
            p.content = regroup(&ls, 0);
        } else {
            let mut inside: Vec<Element> = Vec::new();
            let mut at_start: Vec<Element> = Vec::new();
            // Keep the start of the first paragraph and the rest of the last, joined.
            let tail = {
                let ps = paragraphs(self, &c.text);
                for p in ps.iter().take(e.para).skip(s.para + 1) {
                    let ls = leaves(p);
                    inside.extend(
                        zero_width_between(&ls, 0, usize::MAX, true, true)
                            .iter()
                            .map(|&i| atom(&ls[i])),
                    );
                }
                let last = ps.get(e.para).ok_or(EditError::NoText)?;
                let mut ls = leaves(last);
                split_at(&mut ls, e.offset);
                let cut = leaves_in(&ls, 0, e.offset).last().map_or(0, |i| i + 1);
                inside.extend(
                    zero_width_between(&ls, 0, e.offset, true, false)
                        .into_iter()
                        .filter(|&i| i < cut)
                        .map(|i| atom(&ls[i])),
                );
                ls.split_off(cut)
            };
            {
                let mut ps = paragraphs_mut(self, &c.text);
                let p = ps.get_mut(s.para).ok_or(EditError::NoText)?;
                let mut ls = leaves(p);
                split_at(&mut ls, s.offset);
                let keep = leaves_in(&ls, 0, s.offset).last().map_or(0, |i| i + 1);
                for (i, l) in ls.iter().enumerate().skip(keep) {
                    if let Item::Atom(a) = &l.item
                        && l.width() == 0
                    {
                        if offset_of(&ls, i) == s.offset && i < first_wide_after(&ls, keep) {
                            at_start.push(a.clone());
                        } else {
                            inside.push(a.clone());
                        }
                    }
                }
                let frames = ls
                    .get(keep.saturating_sub(1))
                    .map(|l| l.frames.clone())
                    .unwrap_or_default();
                ls.truncate(keep);
                // Marks that sat where the range starts stay there, and so do the halves of
                // bookmarks whose other half is outside the range.
                let survivors: Vec<Element> = surviving_halves(&inside);
                for a in at_start.into_iter().chain(survivors) {
                    ls.push(Leaf {
                        item: Item::Atom(a),
                        frames: frames.clone(),
                    });
                }
                ls.extend(tail);
                p.content = regroup(&ls, 0);
            }
            let blocks = blocks_mut(self, &c.text).ok_or(EditError::NoText)?;
            remove_paragraphs(blocks, s.para + 1, e.para, true);
        }
        c.anchor = s;
        c.point = s;
        Ok(())
    }

    /// Sets a character or paragraph property on what the cursor covers.
    pub fn set_property(&mut self, c: &Cursor, name: &str, value: &Value) -> Result<(), EditError> {
        let rounded = writer_units(name, value);
        let value = &rounded;
        match kind(name).ok_or_else(|| EditError::UnknownProperty(name.to_string()))? {
            Kind::Char => self.set_char_property(c, name, value),
            Kind::Para => {
                let (s, e) = c.range();
                for para in s.para..=e.para {
                    self.set_para_property(&c.text, para, name, value)?;
                }
                Ok(())
            }
        }
    }

    /// Reads a character or paragraph property where the cursor is.
    pub fn get_property(&self, c: &Cursor, name: &str) -> Result<Value, EditError> {
        let k = kind(name).ok_or_else(|| EditError::UnknownProperty(name.to_string()))?;
        let ps = paragraphs(self, &c.text);
        let (s, _) = c.range();
        let Some(p) = ps.get(s.para) else {
            return Err(EditError::NoText);
        };
        match k {
            Kind::Char => {
                if c.is_collapsed() {
                    let ls = leaves(p);
                    let leaf = leaf_at(&ls, s.offset);
                    return Ok(self
                        .char_value(p, leaf, name)
                        .unwrap_or(Value::Str(String::new())));
                }
                // A selection reads one value when every character has it, else the default,
                // as Writer's merged attribute sets do.
                let (_, e) = c.range();
                let mut found: Option<Value> = None;
                for (i, q) in ps.iter().enumerate().take(e.para + 1).skip(s.para) {
                    let ls = leaves(q);
                    let len: usize = ls.iter().map(Leaf::width).sum();
                    let from = if i == s.para { s.offset } else { 0 };
                    let to = if i == e.para { e.offset } else { len };
                    let mut split = ls.clone();
                    split_at(&mut split, from);
                    split_at(&mut split, to);
                    for k in leaves_in(&split, from, to) {
                        let v = self
                            .char_value(q, Some(&split[k]), name)
                            .unwrap_or(Value::Str(String::new()));
                        match &found {
                            None => found = Some(v),
                            Some(f) if *f == v => {}
                            Some(_) => {
                                return Ok(default_value(name).unwrap_or(Value::Str(String::new())));
                            }
                        }
                    }
                }
                Ok(match found {
                    Some(v) => v,
                    None => self
                        .char_value(p, leaf_at(&leaves(p), s.offset), name)
                        .unwrap_or(Value::Str(String::new())),
                })
            }
            Kind::Para => self.para_value(&c.text, s.para, p, name),
        }
    }

    fn char_value(&self, p: &Paragraph, leaf: Option<&Leaf>, name: &str) -> Option<Value> {
        let frames: &[Frame] = leaf.map_or(&[], |l| &l.frames);
        let link = frames.iter().rev().find(|f| f.name == "text:a");
        match name {
            "HyperLinkURL" => {
                return Some(Value::Str(
                    link.and_then(|f| attr(&f.attrs, "xlink:href"))
                        .unwrap_or("")
                        .into(),
                ));
            }
            "HyperLinkTarget" => {
                return Some(Value::Str(
                    link.and_then(|f| attr(&f.attrs, "office:target-frame-name"))
                        .unwrap_or("")
                        .into(),
                ));
            }
            "HyperLinkName" => {
                return Some(Value::Str(
                    link.and_then(|f| attr(&f.attrs, "office:name"))
                        .unwrap_or("")
                        .into(),
                ));
            }
            "CharStyleName" => {
                for f in frames.iter().rev() {
                    if let Some(sn) = attr(&f.attrs, "text:style-name") {
                        let named = if styles::is_automatic(self, "text", sn) {
                            styles::style(self, "text", sn).and_then(|s| s.attr("style:parent-style-name"))
                        } else {
                            Some(sn)
                        };
                        if let Some(n) = named {
                            return Some(Value::Str(display_name(self, "text", n)));
                        }
                    }
                }
                return Some(Value::Str(String::new()));
            }
            _ => {}
        }
        let span_attrs: Vec<&Attrs> = frames.iter().map(|f| &f.attrs).collect();
        let chain = format::char_chain(self, &span_attrs, p);
        format::resolve(self, &chain, name).or_else(|| default_value(name))
    }

    fn set_char_property(&mut self, c: &Cursor, name: &str, value: &Value) -> Result<(), EditError> {
        let (s, e) = c.range();
        if name == "CharFontName"
            && let Some(f) = value.as_str()
        {
            ensure_font(self, f);
        }
        // Check the value once, on a scratch style, before touching the text.
        if props::def(name).is_some() {
            let mut scratch = Element::new("style:style");
            props::set(&mut scratch, name, value)?;
        } else if !matches!(value, Value::Str(_)) {
            return Err(bad(name, value));
        }
        let text = c.text.clone();
        let count = paragraphs(self, &text).len();
        for para in s.para..=e.para.min(count.saturating_sub(1)) {
            let mut ls = {
                let ps = paragraphs(self, &text);
                leaves(ps[para])
            };
            let len: usize = ls.iter().map(Leaf::width).sum();
            let from = if para == s.para { s.offset } else { 0 };
            let to = if para == e.para { e.offset } else { len };
            if from >= to {
                continue;
            }
            split_at(&mut ls, from);
            split_at(&mut ls, to);
            for i in leaves_in(&ls, from, to) {
                let mut frames = std::mem::take(&mut ls[i].frames);
                self.apply_char(&mut frames, name, value);
                ls[i].frames = frames;
            }
            let mut ps = paragraphs_mut(self, &text);
            ps[para].content = regroup(&ls, 0);
        }
        Ok(())
    }

    /// Changes one leaf's spans so that the property holds for it.
    fn apply_char(&mut self, frames: &mut Vec<Frame>, name: &str, value: &Value) {
        let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
        match name {
            "HyperLinkURL" | "HyperLinkTarget" | "HyperLinkName" => {
                let i = match frames.iter().position(|f| f.name == "text:a") {
                    Some(i) => i,
                    None => {
                        frames.insert(
                            0,
                            Frame {
                                name: "text:a".into(),
                                attrs: vec![("xlink:type".into(), "simple".into())],
                            },
                        );
                        0
                    }
                };
                let key = match name {
                    "HyperLinkURL" => "xlink:href",
                    "HyperLinkTarget" => "office:target-frame-name",
                    _ => "office:name",
                };
                set_attr(&mut frames[i].attrs, key, s(value));
                if key == "office:target-frame-name" {
                    set_attr(
                        &mut frames[i].attrs,
                        "xlink:show",
                        if s(value) == "_blank" { "new" } else { "replace" },
                    );
                }
                if attr(&frames[i].attrs, "xlink:href").is_none_or(str::is_empty) && name == "HyperLinkURL" {
                    frames.remove(i);
                }
            }
            "CharStyleName" => {
                let api = s(value);
                let stored = if api.is_empty() {
                    None
                } else {
                    Some(stored_name(self, "text", &api))
                };
                match frames.last_mut() {
                    Some(f)
                        if f.name == "text:span"
                            && attr(&f.attrs, "text:style-name")
                                .is_some_and(|n| styles::is_automatic(self, "text", n)) =>
                    {
                        let old = attr(&f.attrs, "text:style-name").unwrap().to_string();
                        let mut st = styles::style(self, "text", &old).cloned().unwrap();
                        match &stored {
                            Some(n) => st.set_attr("style:parent-style-name", n.as_str()),
                            None => {
                                st.remove_attr("style:parent-style-name");
                            }
                        }
                        let n = add_auto_style(self, st, "T");
                        set_attr(&mut f.attrs, "text:style-name", n);
                    }
                    Some(f) if f.name == "text:span" && attr(&f.attrs, "text:style-name").is_some() => {
                        match &stored {
                            Some(n) => set_attr(&mut f.attrs, "text:style-name", n.clone()),
                            None => {
                                frames.pop();
                            }
                        }
                    }
                    _ => {
                        if let Some(n) = stored {
                            frames.push(Frame {
                                name: "text:span".into(),
                                attrs: vec![("text:style-name".into(), n)],
                            });
                        }
                    }
                }
            }
            _ => {
                // The innermost span's style, copied (if automatic) or as parent (if named).
                let innermost = frames
                    .iter()
                    .rposition(|f| f.name == "text:span" && attr(&f.attrs, "text:style-name").is_some());
                let current = innermost
                    .and_then(|i| attr(&frames[i].attrs, "text:style-name"))
                    .map(str::to_string);
                let mut st = derive_style(self, "text", current.as_deref());
                let _ = props::set(&mut st, name, value);
                let n = add_auto_style(self, st, "T");
                match innermost {
                    Some(i) if i + 1 == frames.len() => set_attr(&mut frames[i].attrs, "text:style-name", n),
                    _ => frames.push(Frame {
                        name: "text:span".into(),
                        attrs: vec![("text:style-name".into(), n)],
                    }),
                }
            }
        }
    }

    fn para_value(&self, text: &TextId, para: usize, p: &Paragraph, name: &str) -> Result<Value, EditError> {
        let chain = styles::chain(self, "paragraph", p.style_name());
        let found = |n: &str| format::resolve(self, &chain, n);
        Ok(match name {
            "ParaStyleName" => {
                let s = p.style_name().unwrap_or("Standard");
                let named = if styles::is_automatic(self, "paragraph", s) {
                    styles::style(self, "paragraph", s)
                        .and_then(|e| e.attr("style:parent-style-name"))
                        .unwrap_or("Standard")
                } else {
                    s
                };
                Value::Str(display_name(self, "paragraph", named))
            }
            "OutlineLevel" => {
                let lvl = if p.heading {
                    attr(&p.attrs, "text:outline-level")
                        .and_then(|l| l.parse().ok())
                        .unwrap_or(1)
                } else {
                    0
                };
                Value::Int(lvl)
            }
            "ParaTabStops" => chain
                .iter()
                .find_map(|s| s.child("style:paragraph-properties")?.child("style:tab-stops"))
                .map(read_tab_stops)
                .unwrap_or(Value::Seq(vec![])),
            "DropCapFormat" | "DropCapWholeWord" | "DropCapCharStyleName" => {
                let dc = chain
                    .iter()
                    .find_map(|s| s.child("style:paragraph-properties")?.child("style:drop-cap"));
                read_drop_cap(self, dc, name)
            }
            "ParaBackGraphicLocation" => Value::Int(
                chain
                    .iter()
                    .find_map(|s| {
                        s.child("style:paragraph-properties")?
                            .child("style:background-image")
                    })
                    .map_or(0, read_graphic_location),
            ),
            "PageDescName" => match chain.iter().find_map(|s| s.attr("style:master-page-name")) {
                Some(m) if !m.is_empty() => Value::Str(master_page_display_name(self, m)),
                _ => Value::Str(String::new()),
            },
            "NumberingRules" => self.numbering_rules_at(text, para).unwrap_or(Value::Seq(vec![])),
            "NumberingStyleName" => {
                let n = self
                    .list_context(text, para)
                    .and_then(|ctx| ctx.style)
                    .or_else(|| styles::paragraph_list_style(self, p.style_name()).map(str::to_string));
                Value::Str(n.map(|n| display_name_list(self, &n)).unwrap_or_default())
            }
            "NumberingLevel" => Value::Int(self.list_context(text, para).map_or(0, |c| c.level as i64 - 1)),
            "NumberingStartValue" => Value::Int(
                attr(&p.attrs, "text:start-value")
                    .and_then(|v| v.parse().ok())
                    .or_else(|| self.list_context(text, para).and_then(|c| c.start_value))
                    .unwrap_or(-1),
            ),
            "ParaIsNumberingRestart" => Value::Bool(
                attr(&p.attrs, "text:restart-numbering") == Some("true")
                    || self.list_context(text, para).is_some_and(|c| c.restart),
            ),
            "NumberingIsNumber" => Value::Bool(self.list_context(text, para).is_some_and(|c| !c.header)),
            _ => found(name)
                .or_else(|| default_value(name))
                .ok_or_else(|| EditError::UnknownProperty(name.into()))?,
        })
    }

    fn set_para_property(
        &mut self,
        text: &TextId,
        para: usize,
        name: &str,
        value: &Value,
    ) -> Result<(), EditError> {
        match name {
            "OutlineLevel" => {
                let lvl = value.as_int().ok_or_else(|| bad(name, value))?;
                let mut ps = paragraphs_mut(self, text);
                let p = ps.get_mut(para).ok_or(EditError::NoText)?;
                if lvl > 0 {
                    p.heading = true;
                    set_attr(&mut p.attrs, "text:outline-level", lvl.to_string());
                } else {
                    p.heading = false;
                    p.attrs.retain(|(k, _)| k != "text:outline-level");
                }
                return Ok(());
            }
            "NumberingRules" => return self.set_numbering_rules(text, para, value),
            "NumberingStartValue" => {
                let v = value.as_int().ok_or_else(|| bad(name, value))?;
                return self.with_list_item(text, para, |item| {
                    set_attr(&mut item.attrs, "text:start-value", v.to_string());
                });
            }
            "ParaIsNumberingRestart" => {
                let v = value.as_bool().ok_or_else(|| bad(name, value))?;
                return self.with_list_item(text, para, |item| {
                    if v {
                        if attr(&item.attrs, "text:start-value").is_none() {
                            set_attr(&mut item.attrs, "text:start-value", "1");
                        }
                    } else {
                        item.attrs.retain(|(k, _)| k != "text:start-value");
                    }
                });
            }
            _ => {}
        }
        let current = paragraphs(self, text)
            .get(para)
            .ok_or(EditError::NoText)?
            .style_name()
            .map(str::to_string);
        if name == "ParaStyleName" {
            let api = value.as_str().ok_or_else(|| bad(name, value))?;
            let stored = stored_name(self, "paragraph", api);
            let new = match &current {
                Some(c) if styles::is_automatic(self, "paragraph", c) => {
                    let mut st = styles::style(self, "paragraph", c).cloned().unwrap();
                    st.set_attr("style:parent-style-name", stored.as_str());
                    add_auto_style(self, st, "P")
                }
                _ => stored,
            };
            let mut ps = paragraphs_mut(self, text);
            set_attr(&mut ps[para].attrs, "text:style-name", new);
            return Ok(());
        }
        let mut st = derive_style(self, "paragraph", Some(current.as_deref().unwrap_or("Standard")));
        match name {
            "ParaTabStops" => write_tab_stops(&mut st, value).ok_or_else(|| bad(name, value))?,
            "ParaBackGraphicLocation" => write_graphic_location(
                &mut st,
                "style:paragraph-properties",
                value.as_int().ok_or_else(|| bad(name, value))?,
            ),
            "PageDescName" => {
                let api = value.as_str().ok_or_else(|| bad(name, value))?;
                if api.is_empty() {
                    st.attrs.retain(|(k, _)| k != "style:master-page-name");
                } else {
                    let stored = ensure_master_page(self, api);
                    st.set_attr("style:master-page-name", stored);
                }
            }
            "DropCapFormat" | "DropCapWholeWord" | "DropCapCharStyleName" => {
                let stored = if name == "DropCapCharStyleName" {
                    Some(stored_name(self, "text", value.as_str().unwrap_or_default()))
                } else {
                    None
                };
                write_drop_cap(&mut st, name, value, stored).ok_or_else(|| bad(name, value))?;
            }
            _ => props::set(&mut st, name, value)?,
        }
        let n = add_auto_style(self, st, "P");
        let mut ps = paragraphs_mut(self, text);
        set_attr(&mut ps[para].attrs, "text:style-name", n);
        Ok(())
    }
}

fn display_name_list(doc: &TextDocument, name: &str) -> String {
    styles::list_style(doc, name)
        .and_then(|s| s.attr("style:display-name"))
        .map(str::to_string)
        .unwrap_or_else(|| decode_style_name(name))
}

pub(crate) fn remove_paragraphs(blocks: &mut Vec<Block>, first: usize, last: usize, with_tables: bool) {
    fn go(blocks: &mut Vec<Block>, idx: &mut usize, first: usize, last: usize, with_tables: bool) {
        let mut i = 0;
        while i < blocks.len() {
            match &mut blocks[i] {
                Block::Para(_) => {
                    let n = *idx;
                    *idx += 1;
                    if n >= first && n <= last {
                        blocks.remove(i);
                        continue;
                    }
                }
                Block::List(l) => {
                    for item in &mut l.items {
                        go(&mut item.blocks, idx, first, last, with_tables);
                    }
                    l.items.retain(|it| !it.blocks.is_empty());
                    if l.items.is_empty() {
                        blocks.remove(i);
                        continue;
                    }
                }
                Block::Section(s) => go(&mut s.blocks, idx, first, last, with_tables),
                // A table between two paragraphs of the range goes with them, as a selection
                // over it deletes it in Writer.
                Block::Table(_) if with_tables && *idx >= first && *idx <= last && first <= last => {
                    blocks.remove(i);
                    continue;
                }
                _ => {}
            }
            i += 1;
        }
    }
    let mut idx = 0;
    go(blocks, &mut idx, first, last, with_tables);
}

// ---------------------------------------------------------------------------------------------
// Tab stops and drop caps

const TAB_TYPES: &[(&str, i64)] = &[("left", 0), ("center", 1), ("right", 2), ("char", 3)];

fn read_tab_stops(e: &Element) -> Value {
    Value::Seq(
        e.elements()
            .filter(|t| t.is("style:tab-stop"))
            .map(|t| {
                let pos = t
                    .attr("style:position")
                    .and_then(rso_model_core::units::parse_length)
                    .unwrap_or(0);
                let align = t
                    .attr("style:type")
                    .and_then(|ty| TAB_TYPES.iter().find(|(n, _)| *n == ty).map(|(_, v)| *v))
                    .unwrap_or(0);
                let fill = match t.attr("style:leader-text") {
                    Some(c) => c.to_string(),
                    None if t.attr("style:leader-style").is_some_and(|s| s != "none") => ".".into(),
                    None => " ".into(),
                };
                Value::record([
                    ("Position", Value::Int(pos)),
                    ("Alignment", Value::Int(align)),
                    (
                        "DecimalChar",
                        Value::Str(t.attr("style:char").unwrap_or(".").into()),
                    ),
                    ("FillChar", Value::Str(fill)),
                ])
            })
            .collect(),
    )
}

fn write_tab_stops(style: &mut Element, v: &Value) -> Option<()> {
    let Value::Seq(stops) = v else { return None };
    let mut out = Element::new("style:tab-stops");
    for s in stops {
        let pos = s.field("Position").and_then(Value::as_int)?;
        let align = s.field("Alignment").and_then(Value::as_int).unwrap_or(0);
        let mut t = Element::new("style:tab-stop")
            .with_attr("style:position", rso_model_core::units::format_length(pos));
        // DEFAULT (4) is written as left, as Writer does.
        let ty = TAB_TYPES
            .iter()
            .find(|(_, n)| *n == align)
            .map_or("left", |(n, _)| *n);
        if ty != "left" {
            t.set_attr("style:type", ty);
        }
        if ty == "char" {
            t.set_attr(
                "style:char",
                s.field("DecimalChar").and_then(Value::as_str).unwrap_or("."),
            );
        }
        if let Some(f) = s.field("FillChar").and_then(Value::as_str)
            && !f.is_empty()
            && f != " "
        {
            t.set_attr("style:leader-style", if f == "." { "dotted" } else { "solid" });
            t.set_attr("style:leader-text", f);
        }
        out.children.push(Node::Element(t));
    }
    let pp = style.child_or_insert("style:paragraph-properties");
    pp.children
        .retain(|n| !matches!(n, Node::Element(e) if e.is("style:tab-stops")));
    pp.children.push(Node::Element(out));
    Some(())
}

/// `com.sun.star.style.GraphicLocation` against `style:position` of a background image:
/// NONE 0, LEFT_TOP 1 .. RIGHT_BOTTOM 9, AREA 10 (stretch), TILED 11 (repeat).
const GRAPHIC_POSITIONS: &[(&str, i64)] = &[
    ("left top", 1),
    ("center top", 2),
    ("right top", 3),
    ("left center", 4),
    ("center center", 5),
    ("right center", 6),
    ("left bottom", 7),
    ("center bottom", 8),
    ("right bottom", 9),
];

pub(crate) fn read_graphic_location(bi: &Element) -> i64 {
    let has_image =
        bi.attr("xlink:href").is_some_and(|h| !h.is_empty()) || bi.child("office:binary-data").is_some();
    if !has_image {
        return 0;
    }
    match bi.attr("style:repeat").unwrap_or("repeat") {
        "stretch" => 10,
        "repeat" => 11,
        _ => {
            let pos = bi.attr("style:position").unwrap_or("center center");
            GRAPHIC_POSITIONS
                .iter()
                .find(|(p, _)| *p == pos)
                .map_or(5, |(_, v)| *v)
        }
    }
}

pub(crate) fn write_graphic_location(style: &mut Element, props: &str, loc: i64) {
    let pp = style.child_or_insert(props);
    if loc == 0 {
        // No graphic: keep an empty background image so the paragraph overrides any image its
        // style has, the way Writer writes it.
        pp.children
            .retain(|n| !matches!(n, Node::Element(e) if e.is("style:background-image")));
        pp.children
            .push(Node::Element(Element::new("style:background-image")));
        return;
    }
    let bi = pp.child_or_insert("style:background-image");
    bi.attrs
        .retain(|(k, _)| k != "style:repeat" && k != "style:position");
    match loc {
        10 => bi.set_attr("style:repeat", "stretch"),
        11 => bi.set_attr("style:repeat", "repeat"),
        _ => {
            bi.set_attr("style:repeat", "no-repeat");
            if let Some((p, _)) = GRAPHIC_POSITIONS.iter().find(|(_, v)| *v == loc) {
                bi.set_attr("style:position", *p);
            }
        }
    }
}

fn master_pages(doc: &TextDocument) -> impl Iterator<Item = &Element> {
    doc.styles
        .root
        .child("office:master-styles")
        .into_iter()
        .flat_map(|m| m.elements().filter(|e| e.is("style:master-page")))
}

pub(crate) fn master_page_display_name(doc: &TextDocument, stored: &str) -> String {
    master_pages(doc)
        .find(|m| m.attr("style:name") == Some(stored))
        .and_then(|m| m.attr("style:display-name"))
        .map(str::to_string)
        .unwrap_or_else(|| decode_style_name(stored))
}

/// The stored name of the master page a page style name (`PageDescName`) refers to. Writer's
/// pool page styles a document doesn't have yet are added, on the default page's layout.
pub(crate) fn ensure_master_page(doc: &mut TextDocument, api: &str) -> String {
    let api = programmatic_name("page", api);
    if let Some(n) = master_pages(doc)
        .find(|m| m.attr("style:display-name") == Some(api) || m.attr("style:name") == Some(api))
        .and_then(|m| m.attr("style:name"))
    {
        return n.to_string();
    }
    let stored = encode_style_name(api);
    let layout = master_pages(doc)
        .find(|m| m.attr("style:name") == Some("Standard"))
        .or_else(|| master_pages(doc).next())
        .and_then(|m| m.attr("style:page-layout-name"))
        .map(str::to_string);
    let mut mp = Element::new("style:master-page").with_attr("style:name", stored.as_str());
    if stored != api {
        mp.set_attr("style:display-name", api);
    }
    if let Some(l) = layout {
        mp.set_attr("style:page-layout-name", l);
    }
    let root = &mut doc.styles.root;
    if root.child("office:master-styles").is_none() {
        root.children
            .push(Node::Element(Element::new("office:master-styles")));
    }
    if let Some(ms) = root.child_mut("office:master-styles") {
        ms.children.push(Node::Element(mp));
    }
    stored
}

fn read_drop_cap(doc: &TextDocument, dc: Option<&Element>, name: &str) -> Value {
    let Some(dc) = dc else {
        return default_value(name).unwrap_or(Value::Str(String::new()));
    };
    let int = |a: &str| dc.attr(a).and_then(|v| v.parse::<i64>().ok());
    match name {
        "DropCapWholeWord" => Value::Bool(dc.attr("style:length") == Some("word")),
        "DropCapCharStyleName" => Value::Str(
            dc.attr("style:style-name")
                .map(|n| display_name(doc, "text", n))
                .unwrap_or_default(),
        ),
        _ => Value::record([
            ("Lines", Value::Int(int("style:lines").unwrap_or(1))),
            ("Count", Value::Int(int("style:length").unwrap_or(1))),
            (
                "Distance",
                Value::Int(
                    dc.attr("style:distance")
                        .and_then(rso_model_core::units::parse_length)
                        .unwrap_or(0),
                ),
            ),
        ]),
    }
}

fn write_drop_cap(style: &mut Element, name: &str, v: &Value, char_style: Option<String>) -> Option<()> {
    let pp = style.child_or_insert("style:paragraph-properties");
    let dc = pp.child_or_insert("style:drop-cap");
    match name {
        "DropCapWholeWord" => {
            if v.as_bool()? {
                dc.set_attr("style:length", "word");
            } else if dc.attr("style:length") == Some("word") {
                dc.set_attr("style:length", "1");
            }
        }
        "DropCapCharStyleName" => {
            dc.set_attr("style:style-name", char_style?);
        }
        _ => {
            let lines = v.field("Lines").and_then(Value::as_int)?;
            let count = v.field("Count").and_then(Value::as_int)?;
            let dist = v.field("Distance").and_then(Value::as_int).unwrap_or(0);
            dc.set_attr("style:lines", lines.to_string());
            if dc.attr("style:length") != Some("word") {
                dc.set_attr("style:length", count.to_string());
            }
            dc.set_attr("style:distance", rso_model_core::units::format_length(dist));
        }
    }
    Some(())
}

// ---------------------------------------------------------------------------------------------
// Lists and numbering rules

/// Where a paragraph sits in lists.
#[derive(Clone, Debug, Default)]
pub struct ListContext {
    /// The list style in effect (the innermost list that names one).
    pub style: Option<String>,
    /// 1-based level.
    pub level: usize,
    pub header: bool,
    pub start_value: Option<i64>,
    pub restart: bool,
}

fn find_list_context(blocks: &[Block], target: &mut usize, ctx: &ListContext) -> Option<Option<ListContext>> {
    for b in blocks {
        match b {
            Block::Para(_) => {
                if *target == 0 {
                    return Some(if ctx.level == 0 { None } else { Some(ctx.clone()) });
                }
                *target -= 1;
            }
            Block::List(l) => {
                let style = attr(&l.attrs, "text:style-name")
                    .map(str::to_string)
                    .or_else(|| ctx.style.clone());
                for item in &l.items {
                    let inner = ListContext {
                        style: style.clone(),
                        level: ctx.level + 1,
                        header: item.header,
                        start_value: attr(&item.attrs, "text:start-value").and_then(|v| v.parse().ok()),
                        restart: attr(&item.attrs, "text:start-value").is_some(),
                    };
                    if let Some(found) = find_list_context(&item.blocks, target, &inner) {
                        return Some(found);
                    }
                }
            }
            Block::Section(s) => {
                if let Some(found) = find_list_context(&s.blocks, target, ctx) {
                    return Some(found);
                }
            }
            _ => {}
        }
    }
    None
}

/// The NumberingType values of `com.sun.star.style.NumberingType`.
const NUM_FORMATS: &[(&str, i64)] = &[("A", 0), ("a", 1), ("I", 2), ("i", 3), ("1", 4), ("", 5)];

fn num_type(format: Option<&str>) -> i64 {
    let f = format.unwrap_or("");
    NUM_FORMATS.iter().find(|(n, _)| *n == f).map_or(4, |(_, v)| *v)
}

/// `Adjust` values: HoriOrientation RIGHT 1, CENTER 2, LEFT 3.
fn adjust_value(a: Option<&str>) -> i64 {
    match a {
        Some("end" | "right") => 1,
        Some("center") => 2,
        _ => 3,
    }
}

/// The properties of one level of a numbering rule, in the order `SwXNumberingRules` gives them.
fn read_level(doc: &TextDocument, lvl: Option<&Element>, level: usize) -> Value {
    let props_el = lvl.and_then(|l| l.child("style:list-level-properties"));
    let align_el = props_el.and_then(|p| p.child("style:list-level-label-alignment"));
    let length = |e: Option<&Element>, a: &str| {
        e.and_then(|e| e.attr(a))
            .and_then(rso_model_core::units::parse_length)
    };
    let indent_default = 1270 + 635 * level as i64;
    let mode_alignment = props_el
        .and_then(|p| p.attr("text:list-level-position-and-space-mode"))
        .is_none_or(|m| m == "label-alignment")
        || lvl.is_none();
    let mut out: Vec<(String, Value)> = Vec::new();
    let mut push = |k: &str, v: Value| out.push((k.to_string(), v));
    push(
        "Adjust",
        Value::Int(adjust_value(props_el.and_then(|p| p.attr("fo:text-align")))),
    );
    push(
        "ParentNumbering",
        Value::Int(
            lvl.and_then(|l| l.attr("text:display-levels"))
                .and_then(|v| v.parse().ok())
                .unwrap_or(1),
        ),
    );
    let is_number = lvl.is_none_or(|l| l.is("text:list-level-style-number"));
    let (prefix, suffix) = if lvl.is_none() {
        ("", ".")
    } else {
        (
            lvl.and_then(|l| l.attr("style:num-prefix")).unwrap_or(""),
            lvl.and_then(|l| l.attr("style:num-suffix")).unwrap_or(""),
        )
    };
    push("Prefix", Value::Str(prefix.into()));
    push("Suffix", Value::Str(suffix.into()));
    push(
        "CharStyleName",
        Value::Str(
            lvl.and_then(|l| l.attr("text:style-name"))
                .map(|n| display_name(doc, "text", n))
                .unwrap_or_default(),
        ),
    );
    push(
        "StartWith",
        Value::Int(
            lvl.and_then(|l| l.attr("text:start-value"))
                .and_then(|v| v.parse().ok())
                .unwrap_or(1),
        ),
    );
    if !mode_alignment {
        push(
            "LeftMargin",
            Value::Int(length(props_el, "text:space-before").unwrap_or(0)),
        );
        push(
            "SymbolTextDistance",
            Value::Int(length(props_el, "text:min-label-distance").unwrap_or(0)),
        );
        push(
            "FirstLineOffset",
            Value::Int(-length(props_el, "text:min-label-width").unwrap_or(0)),
        );
    }
    push(
        "PositionAndSpaceMode",
        Value::Int(if mode_alignment { 1 } else { 0 }),
    );
    if mode_alignment {
        let follow = match align_el.and_then(|a| a.attr("text:label-followed-by")) {
            Some("space") => 1,
            Some("nothing") => 2,
            _ => 0,
        };
        push("LabelFollowedBy", Value::Int(follow));
        push(
            "ListtabStopPosition",
            Value::Int(
                length(align_el, "text:list-tab-stop-position").unwrap_or(if lvl.is_none() {
                    indent_default
                } else {
                    0
                }),
            ),
        );
        push(
            "FirstLineIndent",
            Value::Int(length(align_el, "fo:text-indent").unwrap_or(if lvl.is_none() { -635 } else { 0 })),
        );
        push(
            "IndentAt",
            Value::Int(length(align_el, "fo:margin-left").unwrap_or(if lvl.is_none() {
                indent_default
            } else {
                0
            })),
        );
    }
    let ty = match lvl {
        Some(l) if l.is("text:list-level-style-bullet") => 6,
        Some(l) if l.is("text:list-level-style-image") => 8,
        Some(l) => num_type(l.attr("style:num-format")),
        None => 4,
    };
    push("NumberingType", Value::Int(ty));
    if ty == 6 {
        let ch = lvl.and_then(|l| l.attr("text:bullet-char")).unwrap_or("\u{2022}");
        push("BulletId", Value::Int(ch.chars().next().map_or(0, |c| c as i64)));
        push("BulletChar", Value::Str(ch.into()));
        let font = lvl
            .and_then(|l| l.child("style:text-properties"))
            .and_then(|t| {
                t.attr("style:font-name")
                    .map(|n| {
                        styles::font_family(doc, n)
                            .unwrap_or(n)
                            .trim_matches(['\'', '"'])
                            .to_string()
                    })
                    .or_else(|| {
                        t.attr("fo:font-family")
                            .map(|f| f.trim_matches(['\'', '"']).to_string())
                    })
            })
            .unwrap_or_default();
        push("BulletFontName", Value::Str(String::new()));
        push("BulletFont", Value::record([("Name", Value::Str(font))]));
    }
    if ty == 8 {
        let img = lvl.and_then(|l| l.attr("xlink:href")).unwrap_or("");
        push("GraphicURL", Value::Str(img.into()));
        let w = length(props_el, "fo:width").unwrap_or(0);
        let h = length(props_el, "fo:height").unwrap_or(0);
        push(
            "GraphicSize",
            Value::record([("Width", Value::Int(w)), ("Height", Value::Int(h))]),
        );
        if let Some(v) = props_el.and_then(|p| p.attr("style:vertical-pos")) {
            let orient = match v {
                "top" => 1,
                "middle" | "center" => 2,
                "bottom" => 3,
                _ => 0,
            };
            push("VertOrient", Value::Int(orient));
        }
    }
    let _ = is_number;
    Value::Struct(out)
}

fn write_level(doc: &mut TextDocument, level: usize, props_v: &Value) -> Element {
    let get = |k: &str| props_v.field(k);
    let int = |k: &str| get(k).and_then(Value::as_int);
    let ty = int("NumberingType").unwrap_or(4);
    let mut e = match ty {
        6 => Element::new("text:list-level-style-bullet"),
        8 => Element::new("text:list-level-style-image"),
        _ => Element::new("text:list-level-style-number"),
    };
    e.set_attr("text:level", (level + 1).to_string());
    if let Some(cs) = get("CharStyleName").and_then(Value::as_str)
        && !cs.is_empty()
    {
        let stored = stored_name(doc, "text", cs);
        ensure_char_style(doc, &stored, programmatic_name("text", cs));
        e.set_attr("text:style-name", stored);
    }
    match ty {
        6 => {
            let ch = get("BulletChar")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| {
                    int("BulletId")
                        .and_then(|c| char::from_u32(c as u32))
                        .map(String::from)
                })
                .unwrap_or_else(|| "\u{2022}".into());
            e.set_attr("text:bullet-char", ch);
        }
        8 => {
            if let Some(u) = get("GraphicURL").and_then(Value::as_str) {
                e.set_attr("xlink:href", u);
                e.set_attr("xlink:type", "simple");
                e.set_attr("xlink:show", "embed");
                e.set_attr("xlink:actuate", "onLoad");
            }
        }
        _ => {
            let fmt = NUM_FORMATS
                .iter()
                .find(|(_, v)| *v == ty)
                .map_or("1", |(n, _)| *n);
            e.set_attr("style:num-format", fmt);
            if let Some(sw) = int("StartWith")
                && sw != 1
            {
                e.set_attr("text:start-value", sw.to_string());
            }
            if let Some(pl) = int("ParentNumbering")
                && pl > 1
            {
                e.set_attr("text:display-levels", pl.to_string());
            }
        }
    }
    if ty != 8 {
        if let Some(p) = get("Prefix").and_then(Value::as_str)
            && !p.is_empty()
        {
            e.set_attr("style:num-prefix", p);
        }
        if let Some(s) = get("Suffix").and_then(Value::as_str)
            && !s.is_empty()
        {
            e.set_attr("style:num-suffix", s);
        }
    }
    let mut lp = Element::new("style:list-level-properties");
    match int("Adjust") {
        Some(1) => lp.set_attr("fo:text-align", "end"),
        Some(2) => lp.set_attr("fo:text-align", "center"),
        _ => {}
    }
    if ty == 8
        && let Some(size) = get("GraphicSize")
    {
        let w = size.field("Width").and_then(Value::as_int).unwrap_or(0);
        let h = size.field("Height").and_then(Value::as_int).unwrap_or(0);
        lp.set_attr("fo:width", rso_model_core::units::format_length(w));
        lp.set_attr("fo:height", rso_model_core::units::format_length(h));
        if let Some(v) = int("VertOrient") {
            let pos = match v {
                1 => "top",
                2 => "middle",
                3 => "bottom",
                _ => "from-top",
            };
            lp.set_attr("style:vertical-pos", pos);
            lp.set_attr("style:vertical-rel", "line");
        }
    }
    if int("PositionAndSpaceMode").unwrap_or(1) == 1 {
        lp.set_attr("text:list-level-position-and-space-mode", "label-alignment");
        let follow = match int("LabelFollowedBy").unwrap_or(0) {
            1 => "space",
            2 => "nothing",
            _ => "listtab",
        };
        let indent_default = 1270 + 635 * level as i64;
        let mut la =
            Element::new("style:list-level-label-alignment").with_attr("text:label-followed-by", follow);
        if follow == "listtab" {
            la.set_attr(
                "text:list-tab-stop-position",
                rso_model_core::units::format_length(int("ListtabStopPosition").unwrap_or(indent_default)),
            );
        }
        la.set_attr(
            "fo:text-indent",
            rso_model_core::units::format_length(int("FirstLineIndent").unwrap_or(-635)),
        );
        la.set_attr(
            "fo:margin-left",
            rso_model_core::units::format_length(int("IndentAt").unwrap_or(indent_default)),
        );
        lp.children.push(Node::Element(la));
    } else {
        lp.set_attr(
            "text:space-before",
            rso_model_core::units::format_length(int("LeftMargin").unwrap_or(0)),
        );
        lp.set_attr(
            "text:min-label-width",
            rso_model_core::units::format_length(-int("FirstLineOffset").unwrap_or(0)),
        );
        lp.set_attr(
            "text:min-label-distance",
            rso_model_core::units::format_length(int("SymbolTextDistance").unwrap_or(0)),
        );
    }
    e.children.push(Node::Element(lp));
    if ty == 6 {
        let font = get("BulletFont")
            .and_then(|f| f.field("Name"))
            .and_then(Value::as_str)
            .filter(|f| !f.is_empty())
            .or_else(|| {
                get("BulletFontName")
                    .and_then(Value::as_str)
                    .filter(|f| !f.is_empty())
            })
            .map(str::to_string);
        if let Some(f) = font {
            ensure_font(doc, &f);
            e.children.push(Node::Element(
                Element::new("style:text-properties").with_attr("style:font-name", f),
            ));
        }
    }
    e
}

/// Adds a named character style Writer would have in its pool, if the document lacks it, so a
/// list level that names it still finds it after a reload.
fn ensure_char_style(doc: &mut TextDocument, stored: &str, display: &str) {
    if styles::style(doc, "text", stored).is_some() {
        return;
    }
    let mut st = Element::new("style:style")
        .with_attr("style:name", stored)
        .with_attr("style:family", "text");
    if stored != display {
        st.set_attr("style:display-name", display);
    }
    if let Some(s) = doc.styles.root.child_mut("office:styles") {
        s.children.push(Node::Element(st));
    }
}

impl TextDocument {
    /// The list a paragraph is in, with its level and style.
    pub fn list_context(&self, text: &TextId, para: usize) -> Option<ListContext> {
        let b = blocks(self, text)?;
        let mut t = para;
        find_list_context(b, &mut t, &ListContext::default()).flatten()
    }

    /// A numbering rule as `NumberingRules` reads: ten levels of property lists.
    pub fn numbering_rules(&self, list_style: Option<&str>) -> Value {
        let ls = list_style.and_then(|n| styles::list_style(self, n));
        Value::Seq(
            (0..10)
                .map(|i| read_level(self, ls.and_then(|l| styles::level_style(l, i + 1)), i))
                .collect(),
        )
    }

    /// `XIndexReplace::replaceByIndex` on a numbering rule: the given properties replace
    /// those of level `index`; the level's other properties stay as they were.
    pub fn replace_level(rules: &mut Value, index: usize, props: &[(&str, Value)]) -> Result<(), EditError> {
        let Value::Seq(levels) = rules else {
            return Err(bad("NumberingRules", rules));
        };
        let Some(Value::Struct(level)) = levels.get_mut(index) else {
            return Err(EditError::BadValue {
                name: "NumberingRules".into(),
                value: format!("level {index}"),
            });
        };
        for (k, v) in props {
            match level.iter_mut().find(|(n, _)| n == k) {
                Some(slot) => slot.1 = v.clone(),
                None => level.push(((*k).to_string(), v.clone())),
            }
        }
        Ok(())
    }

    /// The numbering rule a fresh `com.sun.star.text.NumberingRules` instance holds.
    pub fn new_numbering_rules(&self) -> Value {
        self.numbering_rules(None)
    }

    fn numbering_rules_at(&self, text: &TextId, para: usize) -> Option<Value> {
        let name = self.list_context(text, para).and_then(|c| c.style).or_else(|| {
            let ps = paragraphs(self, text);
            styles::paragraph_list_style(self, ps.get(para)?.style_name()).map(str::to_string)
        })?;
        Some(self.numbering_rules(Some(&name)))
    }

    /// Adds an automatic list style built from a `NumberingRules` value and returns its name.
    pub fn add_list_style(&mut self, rules: &Value) -> Result<String, EditError> {
        let Value::Seq(levels) = rules else {
            return Err(bad("NumberingRules", rules));
        };
        let mut ls = Element::new("text:list-style");
        for (i, lv) in levels.iter().enumerate().take(10) {
            let e = write_level(self, i, lv);
            ls.children.push(Node::Element(e));
        }
        Ok(add_auto_style(self, ls, "L"))
    }

    fn set_numbering_rules(&mut self, text: &TextId, para: usize, rules: &Value) -> Result<(), EditError> {
        let name = self.add_list_style(rules)?;
        let blocks = blocks_mut(self, text).ok_or(EditError::NoText)?;
        // A paragraph already in a list changes that list's style; otherwise it goes into a
        // new one-item list.
        fn go(blocks: &mut [Block], target: &mut usize, name: &str) -> bool {
            for b in blocks.iter_mut() {
                match b {
                    Block::Para(_) => {
                        if *target == 0 {
                            let Block::Para(p) = std::mem::replace(b, Block::Other(Element::new("tmp")))
                            else {
                                unreachable!()
                            };
                            *b = Block::List(crate::model::List {
                                attrs: vec![("text:style-name".into(), name.into())],
                                items: vec![crate::model::ListItem {
                                    header: false,
                                    attrs: vec![],
                                    blocks: vec![Block::Para(p)],
                                }],
                            });
                            return true;
                        }
                        *target -= 1;
                    }
                    Block::List(l) => {
                        let before = *target;
                        let count =
                            count_paras(&l.items.iter().flat_map(|i| i.blocks.clone()).collect::<Vec<_>>());
                        if before < count {
                            set_attr(&mut l.attrs, "text:style-name", name);
                            return true;
                        }
                        *target -= count;
                    }
                    Block::Section(s) => {
                        if go(&mut s.blocks, target, name) {
                            return true;
                        }
                    }
                    _ => {}
                }
            }
            false
        }
        let mut t = para;
        if go(blocks, &mut t, &name) {
            Ok(())
        } else {
            Err(EditError::NoText)
        }
    }

    fn with_list_item(
        &mut self,
        text: &TextId,
        para: usize,
        f: impl FnOnce(&mut crate::model::ListItem),
    ) -> Result<(), EditError> {
        let blocks = blocks_mut(self, text).ok_or(EditError::NoText)?;
        if let Some(item) = find_item(blocks, para) {
            f(item);
        }
        Ok(())
    }
}

/// The list item whose own paragraph is the `target`th paragraph of `blocks`.
fn find_item_ref(blocks: &[Block], mut target: usize) -> Option<&crate::model::ListItem> {
    for b in blocks {
        let c = count_paras(std::slice::from_ref(b));
        if target >= c {
            target -= c;
            continue;
        }
        return match b {
            Block::List(l) => {
                for item in &l.items {
                    let ci = count_paras(&item.blocks);
                    if target < ci {
                        return find_item_ref(&item.blocks, target).or(Some(item));
                    }
                    target -= ci;
                }
                None
            }
            Block::Section(s) => find_item_ref(&s.blocks, target),
            _ => None,
        };
    }
    None
}

fn find_item(blocks: &mut [Block], mut target: usize) -> Option<&mut crate::model::ListItem> {
    for b in blocks.iter_mut() {
        let c = count_paras(std::slice::from_ref(b));
        if target >= c {
            target -= c;
            continue;
        }
        return match b {
            Block::List(l) => {
                for item in &mut l.items {
                    let ci = count_paras(&item.blocks);
                    if target < ci {
                        if find_item_ref(&item.blocks, target).is_some() {
                            return find_item(&mut item.blocks, target);
                        }
                        return Some(item);
                    }
                    target -= ci;
                }
                None
            }
            Block::Section(s) => find_item(&mut s.blocks, target),
            _ => None,
        };
    }
    None
}

// ---------------------------------------------------------------------------------------------
// Tables

pub(crate) fn insert_at_para(
    blocks: &mut Vec<Block>,
    target: &mut usize,
    after: bool,
    new: &mut Option<Block>,
) -> bool {
    let mut i = 0;
    while i < blocks.len() {
        match &mut blocks[i] {
            Block::Para(_) => {
                if *target == 0 {
                    let at = if after { i + 1 } else { i };
                    blocks.insert(at, new.take().unwrap());
                    return true;
                }
                *target -= 1;
            }
            Block::List(l) => {
                for item in &mut l.items {
                    if insert_at_para(&mut item.blocks, target, after, new) {
                        return true;
                    }
                }
            }
            Block::Section(s) => {
                if insert_at_para(&mut s.blocks, target, after, new) {
                    return true;
                }
            }
            _ => {}
        }
        i += 1;
    }
    false
}

impl TextDocument {
    /// Inserts a new table of `rows` × `columns` empty cells at the cursor, as
    /// `insertTextContent` does with a `TextTable`: before the cursor's paragraph when the
    /// cursor is at its start, else after the part of the paragraph before the cursor.
    /// Returns the table's index among the document's tables.
    pub fn insert_table(&mut self, c: &Cursor, rows: usize, columns: usize) -> Result<usize, EditError> {
        let taken: Vec<String> = tables(self)
            .iter()
            .filter_map(|t| t.name().map(str::to_string))
            .collect();
        let name = (1..)
            .map(|i| format!("Table{i}"))
            .find(|n| !taken.contains(n))
            .unwrap();
        let mut style = Element::new("style:style")
            .with_attr("style:name", name.as_str())
            .with_attr("style:family", "table");
        style.children.push(Node::Element(
            Element::new("style:table-properties")
                .with_attr("style:width", "17cm")
                .with_attr("table:align", "margins"),
        ));
        auto_styles(self).children.push(Node::Element(style));
        let mut parts = vec![crate::model::TablePart::Other(
            Element::new("table:table-column")
                .with_attr("table:number-columns-repeated", columns.to_string()),
        )];
        // Writer's defaults for a table inserted through the API: a heading row and thin
        // black lines round every cell.
        let grid = crate::table_edit::writer_default_cells(self, &name, rows, columns);
        for cells in grid {
            parts.push(crate::model::TablePart::Row(crate::model::Row {
                attrs: vec![],
                cells: cells.into_iter().map(crate::model::RowItem::Cell).collect(),
            }));
        }
        let table = Block::Table(crate::model::Table {
            attrs: vec![
                ("table:name".into(), name.clone()),
                ("table:style-name".into(), name.clone()),
            ],
            parts,
        });
        let pos = c.point;
        let len = paragraphs(self, &c.text).get(pos.para).map_or(0, |p| p.len());
        let after = if pos.offset == 0 {
            false
        } else {
            if pos.offset < len {
                self.split_paragraph(&c.text, pos)?;
            }
            true
        };
        let blocks = blocks_mut(self, &c.text).ok_or(EditError::NoText)?;
        let mut t = pos.para;
        let mut new = Some(table);
        if !insert_at_para(blocks, &mut t, after, &mut new) {
            return Err(EditError::NoText);
        }
        Ok(tables(self)
            .iter()
            .position(|t| t.name() == Some(name.as_str()))
            .unwrap_or(0))
    }

    /// A table's index by its name.
    pub fn table_by_name(&self, name: &str) -> Option<usize> {
        tables(self).iter().position(|t| t.name() == Some(name))
    }

    /// The names of a table's cells, row by row (covered cells left out).
    pub fn cell_names(&self, table: usize) -> Vec<String> {
        let Some(t) = tables(self).get(table).copied() else {
            return vec![];
        };
        let mut out = Vec::new();
        for (r, row) in t.rows().iter().enumerate() {
            for (col, cell) in row.cells().enumerate() {
                if !cell.covered {
                    out.push(cell_name(col, r));
                }
            }
        }
        out
    }
}

pub(crate) fn count_paras(blocks: &[Block]) -> usize {
    let mut v = Vec::new();
    paras(blocks, &mut v);
    v.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> TextDocument {
        let mut d = TextDocument::default();
        d.content.root = Element::new("office:document-content");
        d.styles.root = Element::new("office:document-styles").with_child(Element::new("office:styles"));
        d
    }

    #[test]
    fn cell_names_round_trip() {
        for (c, r, n) in [
            (0, 0, "A1"),
            (1, 2, "B3"),
            (25, 0, "Z1"),
            (26, 0, "a1"),
            (52, 0, "AA1"),
        ] {
            assert_eq!(cell_name(c, r), n);
            assert_eq!(parse_cell_name(n), Some((c, r)));
        }
    }

    #[test]
    fn style_names_encode_like_odf() {
        assert_eq!(encode_style_name("Strong Emphasis"), "Strong_20_Emphasis");
        assert_eq!(decode_style_name("Strong_20_Emphasis"), "Strong Emphasis");
        assert_eq!(decode_style_name("Rubies"), "Rubies");
    }

    #[test]
    fn set_string_splits_paragraphs_and_cursor_moves() {
        let mut d = doc();
        d.set_string(&TextId::Body, "ab\rcd").unwrap();
        assert_eq!(d.get_string(&TextId::Body), "ab\ncd");
        let mut c = d.create_cursor();
        assert!(c.go_right(&d, 3, true));
        assert_eq!(c.point, Pos { para: 1, offset: 0 });
        assert!(!c.go_right(&d, 5, true));
        assert_eq!(c.point, Pos { para: 1, offset: 2 });
        assert_eq!(d.selected_string(&c), "ab\ncd");
    }

    #[test]
    fn char_properties_go_into_spans() {
        let mut d = doc();
        d.set_string(&TextId::Body, "hello world").unwrap();
        let mut c = d.create_cursor();
        c.go_right(&d, 5, true);
        d.set_property(&c, "CharWeight", &Value::Float(150.0)).unwrap();
        let mut at = d.create_cursor();
        assert_eq!(d.get_property(&at, "CharWeight").unwrap(), Value::Float(150.0));
        at.go_right(&d, 7, false);
        assert_eq!(d.get_property(&at, "CharWeight").unwrap(), Value::Float(100.0));
        // A second property on part of the run keeps the first.
        let mut c2 = d.create_cursor();
        c2.go_right(&d, 2, true);
        d.set_property(&c2, "CharPosture", &Value::Int(2)).unwrap();
        let start = d.create_cursor();
        assert_eq!(d.get_property(&start, "CharWeight").unwrap(), Value::Float(150.0));
        assert_eq!(d.get_property(&start, "CharPosture").unwrap(), Value::Int(2));
        assert_eq!(d.get_string(&TextId::Body), "hello world");
    }

    #[test]
    fn insert_string_and_delete() {
        let mut d = doc();
        d.set_string(&TextId::Body, "ac").unwrap();
        let mut c = d.create_cursor();
        c.go_right(&d, 1, false);
        d.insert_string(&mut c, "b\rx", false).unwrap();
        assert_eq!(d.get_string(&TextId::Body), "ab\nxc");
        let mut c = d.create_cursor();
        c.go_right(&d, 1, false);
        c.go_right(&d, 3, true);
        d.delete_range(&mut c).unwrap();
        assert_eq!(d.get_string(&TextId::Body), "ac");
    }
}
