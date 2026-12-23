//! Editing text tables the way `SwXTextTable`, `SwXTableRows`, `SwXTableColumns`,
//! `SwXTextTableRow` and `SwXCell` do: rows and columns in and out, and the properties of a
//! table, a row and a cell, kept in their automatic styles.

use rso_model_core::Value;
use rso_model_core::props::{self, TableObject};
use rso_model_core::units::{format_length, parse_length};
use rso_model_core::xml::{Element, Node};

use crate::edit::{
    EditError, add_auto_style, bad, ensure_master_page, master_page_display_name, parse_cell_name,
    read_graphic_location, table_mut, tables, write_graphic_location, writer_units,
};
use crate::model::{Block, Cell, Row, RowItem, Table, TablePart, TextDocument, attr, set_attr};
use crate::styles;

// com.sun.star.text.HoriOrientation
const HORI_NONE: i64 = 0;
const HORI_RIGHT: i64 = 1;
const HORI_CENTER: i64 = 2;
const HORI_LEFT: i64 = 3;
const HORI_FULL: i64 = 6;
const HORI_LEFT_AND_WIDTH: i64 = 7;

/// The four sides of `com.sun.star.table.TableBorder`, then the inner lines.
const BORDER_LINES: &[&str] = &[
    "TopLine",
    "BottomLine",
    "LeftLine",
    "RightLine",
    "HorizontalLine",
    "VerticalLine",
];

fn rows_in(parts: &[TablePart]) -> usize {
    parts
        .iter()
        .map(|p| match p {
            TablePart::Row(_) => 1,
            TablePart::Group { parts, .. } => rows_in(parts),
            TablePart::Other(_) => 0,
        })
        .sum()
}

/// Inserts `new` rows so the first of them becomes row `idx` of `parts` (rows counted through
/// groups). `idx` equal to the row count appends after the last row.
pub(crate) fn insert_rows_at(parts: &mut Vec<TablePart>, mut idx: usize, new: &mut Vec<Row>) -> bool {
    let mut last_row_part = None;
    let mut i = 0;
    while i < parts.len() {
        match &parts[i] {
            TablePart::Row(_) => {
                if idx == 0 {
                    for (k, r) in new.drain(..).enumerate() {
                        parts.insert(i + k, TablePart::Row(r));
                    }
                    return true;
                }
                idx -= 1;
                last_row_part = Some(i);
            }
            TablePart::Group { parts: g, .. } => {
                let n = rows_in(g);
                if idx < n
                    && let TablePart::Group { parts: g, .. } = &mut parts[i]
                {
                    return insert_rows_at(g, idx, new);
                }
                idx -= n;
                last_row_part = Some(i);
            }
            TablePart::Other(_) => {}
        }
        i += 1;
    }
    if idx != 0 {
        return false;
    }
    let at = last_row_part.map_or(parts.len(), |p| p + 1);
    for (k, r) in new.drain(..).enumerate() {
        parts.insert(at + k, TablePart::Row(r));
    }
    true
}

pub(crate) fn remove_rows_in(
    parts: &mut Vec<TablePart>,
    counter: &mut usize,
    range: &std::ops::Range<usize>,
) {
    parts.retain_mut(|p| match p {
        TablePart::Row(_) => {
            let k = *counter;
            *counter += 1;
            !range.contains(&k)
        }
        TablePart::Group { parts: g, .. } => {
            remove_rows_in(g, counter, range);
            true
        }
        TablePart::Other(_) => true,
    });
    // A row group left empty would be invalid ODF.
    parts.retain(|p| !matches!(p, TablePart::Group { parts, .. } if rows_in(parts) == 0));
}

/// A new, empty row shaped like `like`: the same styles, one empty paragraph per cell.
pub(crate) fn empty_row_like(like: &Row) -> Row {
    Row {
        attrs: like.attrs.clone(),
        cells: like
            .cells
            .iter()
            .map(|c| match c {
                RowItem::Cell(c) => RowItem::Cell(empty_cell_like(c)),
                other => other.clone(),
            })
            .collect(),
    }
}

pub(crate) fn empty_cell_like(c: &Cell) -> Cell {
    let mut p = crate::model::Paragraph::new();
    let style = first_paragraph_style(&c.blocks);
    if let Some(s) = style {
        p.attrs = vec![("text:style-name".into(), s)];
    }
    Cell {
        covered: false,
        attrs: c
            .attrs
            .iter()
            .filter(|(k, _)| k == "table:style-name" || k == "office:value-type" || k == "table:protected")
            .cloned()
            .collect(),
        blocks: vec![Block::Para(p)],
    }
}

fn first_paragraph_style(blocks: &[Block]) -> Option<String> {
    blocks.iter().find_map(|b| match b {
        Block::Para(p) => p.style_name().map(str::to_string),
        _ => None,
    })
}

/// Column positions of a row's cells: `(index into row.cells, columns it takes)`.
pub(crate) fn cell_slots(row: &Row) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, c) in row.cells.iter().enumerate() {
        if let RowItem::Cell(c) = c {
            let rep = attr(&c.attrs, "table:number-columns-repeated")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(1);
            out.extend(std::iter::repeat_n(i, rep));
        }
    }
    out
}

/// Splits repeated cells so each column has its own cell.
pub(crate) fn expand_repeated(row: &mut Row) {
    let mut out = Vec::new();
    for c in row.cells.drain(..) {
        match c {
            RowItem::Cell(mut cell) => {
                let rep = attr(&cell.attrs, "table:number-columns-repeated")
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(1);
                cell.attrs.retain(|(k, _)| k != "table:number-columns-repeated");
                for _ in 0..rep {
                    out.push(RowItem::Cell(cell.clone()));
                }
            }
            other => out.push(other),
        }
    }
    row.cells = out;
}

/// The column definitions of a table, one element per column, if they all sit directly in the
/// table (the case for every table Writer writes without header columns).
pub(crate) fn column_elements(t: &Table) -> Option<Vec<Element>> {
    let mut out = Vec::new();
    for p in &t.parts {
        if let TablePart::Other(e) = p {
            if e.is("table:table-column") {
                let rep = e
                    .attr("table:number-columns-repeated")
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(1);
                let mut one = e.clone();
                one.remove_attr("table:number-columns-repeated");
                out.extend(std::iter::repeat_n(one, rep));
            } else if e.is("table:table-columns")
                || e.is("table:table-header-columns")
                || e.is("table:table-column-group")
            {
                return None;
            }
        }
    }
    Some(out)
}

pub(crate) fn set_column_elements(t: &mut Table, cols: Vec<Element>) {
    let first = t
        .parts
        .iter()
        .position(|p| matches!(p, TablePart::Other(e) if e.is("table:table-column")))
        .unwrap_or_else(|| {
            t.parts
                .iter()
                .position(|p| !matches!(p, TablePart::Other(e) if e.is("table:title") || e.is("table:desc")))
                .unwrap_or(t.parts.len())
        });
    t.parts
        .retain(|p| !matches!(p, TablePart::Other(e) if e.is("table:table-column")));
    // Equal neighbours go back into one element with a repeat count.
    let mut merged: Vec<(Element, usize)> = Vec::new();
    for c in cols {
        match merged.last_mut() {
            Some((e, n)) if *e == c => *n += 1,
            _ => merged.push((c, 1)),
        }
    }
    for (k, (mut e, n)) in merged.into_iter().enumerate() {
        if n > 1 {
            e.set_attr("table:number-columns-repeated", n.to_string());
        }
        t.parts.insert(first + k, TablePart::Other(e));
    }
}

fn style_el<'a>(doc: &'a TextDocument, family: &str, name: Option<&str>) -> Option<&'a Element> {
    styles::style(doc, family, name?)
}

/// A copy of the automatic style an element uses, or a new one of `family`.
fn own_style(doc: &TextDocument, family: &str, name: Option<&str>) -> Element {
    match style_el(doc, family, name) {
        Some(s) if styles::is_automatic(doc, family, name.unwrap_or_default()) => {
            let mut s = s.clone();
            s.remove_attr("style:name");
            s
        }
        Some(_) => {
            let mut e = Element::new("style:style").with_attr("style:family", family);
            e.set_attr("style:parent-style-name", name.unwrap_or_default());
            e
        }
        None => Element::new("style:style").with_attr("style:family", family),
    }
}

fn no_fonts(_: &str) -> Option<String> {
    None
}

/// `com.sun.star.table.BorderLine` with every field zero: no line.
fn empty_line() -> Value {
    Value::record([
        ("Color", Value::Int(0)),
        ("InnerLineWidth", Value::Int(0)),
        ("OuterLineWidth", Value::Int(0)),
        ("LineDistance", Value::Int(0)),
    ])
}

/// Writer keeps border widths in twips; a line set in 1/100 mm reads back rounded.
fn round_line(v: &Value) -> Value {
    match v {
        Value::Struct(fields) => Value::Struct(
            fields
                .iter()
                .map(|(k, x)| match (k.as_str(), x) {
                    ("InnerLineWidth" | "OuterLineWidth" | "LineDistance" | "LineWidth", Value::Int(i)) => {
                        (k.clone(), Value::Int(crate::edit::to_twips_and_back(*i)))
                    }
                    _ => (k.clone(), x.clone()),
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

impl TextDocument {
    fn table(&self, t: usize) -> Result<&Table, EditError> {
        tables(self).get(t).copied().ok_or(EditError::NoText)
    }

    fn table_name_at(&self, t: usize) -> Result<String, EditError> {
        Ok(self.table(t)?.name().unwrap_or("Table").to_string())
    }

    /// `XTableRows::getCount`.
    pub fn table_rows(&self, t: usize) -> usize {
        self.table(t).map_or(0, |t| t.rows().len())
    }

    /// `XTableColumns::getCount`: the widest row.
    pub fn table_columns(&self, t: usize) -> usize {
        self.table(t).map_or(0, |t| {
            t.rows().iter().map(|r| cell_slots(r).len()).max().unwrap_or(0)
        })
    }

    /// `XTableRows::insertByIndex`: `count` new rows before row `index` (or after the last row
    /// when `index` is the row count), formatted like the row they are inserted next to.
    pub fn insert_rows(&mut self, t: usize, index: usize, count: usize) -> Result<(), EditError> {
        let table = table_mut(self, t).ok_or(EditError::NoText)?;
        let rows = table.rows();
        if index > rows.len() || rows.is_empty() {
            return Err(EditError::BadValue {
                name: "row index".into(),
                value: index.to_string(),
            });
        }
        let like = rows[index.min(rows.len() - 1)];
        let mut new: Vec<Row> = (0..count).map(|_| empty_row_like(like)).collect();
        if insert_rows_at(&mut table.parts, index, &mut new) {
            Ok(())
        } else {
            Err(EditError::NoText)
        }
    }

    /// `XTableRows::removeByIndex`.
    pub fn remove_rows(&mut self, t: usize, index: usize, count: usize) -> Result<(), EditError> {
        let table = table_mut(self, t).ok_or(EditError::NoText)?;
        let n = table.rows().len();
        if index >= n || count == 0 {
            return Err(EditError::BadValue {
                name: "row index".into(),
                value: index.to_string(),
            });
        }
        let mut counter = 0;
        remove_rows_in(&mut table.parts, &mut counter, &(index..(index + count).min(n)));
        Ok(())
    }

    /// `XTableColumns::insertByIndex`: `count` new columns before column `index` (or after the
    /// last column), each cell formatted like its neighbour.
    pub fn insert_columns(&mut self, t: usize, index: usize, count: usize) -> Result<(), EditError> {
        let columns = self.table_columns(t);
        if index > columns || columns == 0 {
            return Err(EditError::BadValue {
                name: "column index".into(),
                value: index.to_string(),
            });
        }
        let table = table_mut(self, t).ok_or(EditError::NoText)?;
        for row in table.rows_mut() {
            expand_repeated(row);
            let slots = cell_slots(row);
            if slots.is_empty() {
                continue;
            }
            let like_at = slots[index.min(slots.len() - 1)];
            let like = match &row.cells[like_at] {
                RowItem::Cell(c) => empty_cell_like(c),
                _ => continue,
            };
            let at = if index < slots.len() {
                slots[index]
            } else {
                slots[slots.len() - 1] + 1
            };
            for k in 0..count {
                row.cells.insert(at + k, RowItem::Cell(like.clone()));
            }
        }
        if let Some(mut cols) = column_elements(table)
            && !cols.is_empty()
        {
            let like = cols[index.min(cols.len() - 1)].clone();
            for _ in 0..count {
                cols.insert(index.min(cols.len()), like.clone());
            }
            set_column_elements(table, cols);
        }
        Ok(())
    }

    /// `XTableColumns::removeByIndex`.
    pub fn remove_columns(&mut self, t: usize, index: usize, count: usize) -> Result<(), EditError> {
        let columns = self.table_columns(t);
        if index >= columns || count == 0 {
            return Err(EditError::BadValue {
                name: "column index".into(),
                value: index.to_string(),
            });
        }
        let end = (index + count).min(columns);
        let table = table_mut(self, t).ok_or(EditError::NoText)?;
        for row in table.rows_mut() {
            expand_repeated(row);
            let slots = cell_slots(row);
            let doomed: Vec<usize> = (index..end).filter_map(|c| slots.get(c).copied()).collect();
            let mut i = 0;
            row.cells.retain(|_| {
                let keep = !doomed.contains(&i);
                i += 1;
                keep
            });
        }
        if let Some(mut cols) = column_elements(table)
            && cols.len() >= end
        {
            cols.drain(index..end);
            set_column_elements(table, cols);
        }
        Ok(())
    }

    fn table_style(&self, t: usize) -> Option<&Element> {
        style_el(
            self,
            "table",
            self.table(t)
                .ok()
                .and_then(|t| attr(&t.attrs, "table:style-name")),
        )
    }

    /// A property of a whole table, as `SwXTextTable::getPropertyValue` reads it.
    pub fn table_property(&self, t: usize, name: &str) -> Result<Value, EditError> {
        let st = self.table_style(t);
        let tp = st.and_then(|s| s.child("style:table-properties"));
        Ok(match name {
            "HoriOrient" => Value::Int(match tp.and_then(|p| p.attr("table:align")) {
                Some("left") => HORI_LEFT,
                Some("right") => HORI_RIGHT,
                Some("center") => HORI_CENTER,
                // Writer writes the margins of a table with `margins` alignment only when it
                // has none (NONE); without them it is a full-width table.
                Some("margins") | None => {
                    if tp.is_some_and(|p| {
                        p.attr("fo:margin-left").is_some() || p.attr("fo:margin-right").is_some()
                    }) {
                        HORI_NONE
                    } else {
                        HORI_FULL
                    }
                }
                Some(_) => HORI_FULL,
            }),
            "RepeatHeadline" => Value::Bool(self.header_rows(t) > 0),
            "HeaderRowCount" => Value::Int(self.header_rows(t) as i64),
            "TableBorder" => self.table_border(t)?,
            "BackGraphicURL" => Value::Str(
                background_image(tp)
                    .and_then(|b| b.attr("xlink:href"))
                    .unwrap_or_default()
                    .to_string(),
            ),
            "BackGraphicFilter" => Value::Str(
                background_image(tp)
                    .and_then(|b| b.attr("style:filter-name"))
                    .unwrap_or_default()
                    .to_string(),
            ),
            "BackGraphicLocation" => Value::Int(background_image(tp).map_or(0, read_graphic_location)),
            "PageDescName" => match st.and_then(|s| s.attr("style:master-page-name")) {
                Some(m) if !m.is_empty() => Value::Str(master_page_display_name(self, m)),
                _ => Value::Str(String::new()),
            },
            "TableName" | "Name" => Value::Str(self.table_name_at(t)?),
            _ => {
                let d = props::table_def(TableObject::Table, name)
                    .ok_or_else(|| EditError::UnknownProperty(name.into()))?;
                st.and_then(|s| props::get_def(s, d, &no_fonts))
                    .unwrap_or_else(|| table_default(name))
            }
        })
    }

    /// Sets a property of a whole table.
    pub fn set_table_property(&mut self, t: usize, name: &str, value: &Value) -> Result<(), EditError> {
        let value = &writer_units_table(name, value);
        match name {
            "RepeatHeadline" => {
                let on = value.as_bool().ok_or_else(|| bad(name, value))?;
                return self.set_header_rows(t, usize::from(on));
            }
            "HeaderRowCount" => {
                let n = value.as_int().ok_or_else(|| bad(name, value))?;
                return self.set_header_rows(t, n.max(0) as usize);
            }
            "TableBorder" => return self.set_table_border(t, value),
            _ => {}
        }
        let current = self.table(t)?.attrs.clone();
        let current_name = attr(&current, "table:style-name").map(str::to_string);
        let mut st = own_style(self, "table", current_name.as_deref());
        let tp_name = "style:table-properties";
        match name {
            "HoriOrient" => {
                let v = value.as_int().ok_or_else(|| bad(name, value))?;
                let tp = st.child_or_insert(tp_name);
                let align = match v {
                    HORI_LEFT | HORI_LEFT_AND_WIDTH => "left",
                    HORI_RIGHT => "right",
                    HORI_CENTER => "center",
                    _ => "margins",
                };
                tp.set_attr("table:align", align);
                // What Writer writes for each alignment: both margins for NONE, the left one
                // for LEFT_AND_WIDTH, none otherwise.
                match v {
                    HORI_NONE => {
                        for a in ["fo:margin-left", "fo:margin-right"] {
                            if tp.attr(a).is_none() {
                                tp.set_attr(a, "0cm");
                            }
                        }
                    }
                    HORI_LEFT_AND_WIDTH => {
                        tp.remove_attr("fo:margin-right");
                    }
                    _ => {
                        tp.remove_attr("fo:margin-left");
                        tp.remove_attr("fo:margin-right");
                    }
                }
            }
            "LeftMargin" | "RightMargin" => {
                let v = value.as_int().ok_or_else(|| bad(name, value))?;
                let tp = st.child_or_insert(tp_name);
                let a = if name == "LeftMargin" {
                    "fo:margin-left"
                } else {
                    "fo:margin-right"
                };
                let kept = match tp.attr("table:align").unwrap_or("margins") {
                    "margins" => tp.attr("fo:margin-left").is_some() || tp.attr("fo:margin-right").is_some(),
                    "left" => name == "LeftMargin",
                    _ => false,
                };
                if kept {
                    tp.set_attr(a, format_length(v));
                }
            }
            "BackGraphicURL" | "BackGraphicFilter" => {
                let v = value.as_str().ok_or_else(|| bad(name, value))?;
                let bi = st
                    .child_or_insert(tp_name)
                    .child_or_insert("style:background-image");
                let a = if name == "BackGraphicURL" {
                    "xlink:href"
                } else {
                    "style:filter-name"
                };
                if v.is_empty() {
                    bi.remove_attr(a);
                } else {
                    bi.set_attr(a, v);
                    if name == "BackGraphicURL" {
                        bi.set_attr("xlink:type", "simple");
                        bi.set_attr("xlink:actuate", "onLoad");
                    }
                }
            }
            "BackGraphicLocation" => {
                let v = value.as_int().ok_or_else(|| bad(name, value))?;
                let keep = background_image(st.child(tp_name)).cloned();
                write_graphic_location(&mut st, tp_name, v);
                // NONE drops the graphic, as Writer's brush does; other places keep it.
                if v != 0
                    && let Some(old) = keep
                {
                    let bi = st
                        .child_or_insert(tp_name)
                        .child_or_insert("style:background-image");
                    for a in ["xlink:href", "xlink:type", "xlink:actuate", "style:filter-name"] {
                        if let Some(x) = old.attr(a) {
                            bi.set_attr(a, x);
                        }
                    }
                }
            }
            "PageDescName" => {
                let api = value.as_str().ok_or_else(|| bad(name, value))?;
                if api.is_empty() {
                    st.remove_attr("style:master-page-name");
                } else {
                    let stored = ensure_master_page(self, api);
                    st.set_attr("style:master-page-name", stored);
                }
            }
            _ => {
                let d = props::table_def(TableObject::Table, name)
                    .ok_or_else(|| EditError::UnknownProperty(name.into()))?;
                props::set_def(&mut st, d, value)?;
            }
        }
        let tname = self.table_name_at(t)?;
        let new = add_auto_style(self, st, &format!("{tname}."));
        let table = table_mut(self, t).ok_or(EditError::NoText)?;
        set_attr(&mut table.attrs, "table:style-name", new);
        Ok(())
    }

    fn header_rows(&self, t: usize) -> usize {
        self.table(t).map_or(0, |t| {
            t.parts
                .iter()
                .map(|p| match p {
                    TablePart::Group { name, parts, .. } if name == "table:table-header-rows" => {
                        rows_in(parts)
                    }
                    _ => 0,
                })
                .sum()
        })
    }

    /// Makes the first `n` rows the repeated heading (`table:table-header-rows`).
    fn set_header_rows(&mut self, t: usize, n: usize) -> Result<(), EditError> {
        let table = table_mut(self, t).ok_or(EditError::NoText)?;
        // Take every row out of the header group, then put the first `n` back in.
        let mut flat: Vec<TablePart> = Vec::new();
        for p in table.parts.drain(..) {
            match p {
                TablePart::Group { name, parts, .. } if name == "table:table-header-rows" => {
                    flat.extend(parts)
                }
                other => flat.push(other),
            }
        }
        if n > 0 {
            let first_row = flat
                .iter()
                .position(|p| matches!(p, TablePart::Row(_) | TablePart::Group { .. }));
            if let Some(at) = first_row {
                let mut header = Vec::new();
                let mut taken = 0;
                while taken < n && at < flat.len() && matches!(flat[at], TablePart::Row(_)) {
                    header.push(flat.remove(at));
                    taken += 1;
                }
                flat.insert(
                    at,
                    TablePart::Group {
                        name: "table:table-header-rows".into(),
                        attrs: vec![],
                        parts: header,
                    },
                );
            }
        }
        table.parts = flat;
        Ok(())
    }

    /// The cell at `name` (`B2`): its row and the index into that row's items.
    fn cell_position(&self, t: usize, name: &str) -> Result<(usize, usize), EditError> {
        let (col, row) = parse_cell_name(name).ok_or_else(|| EditError::BadValue {
            name: "cell name".into(),
            value: name.into(),
        })?;
        let table = self.table(t)?;
        let rows = table.rows();
        let r = rows.get(row).ok_or(EditError::NoText)?;
        let slot = *cell_slots(r).get(col).ok_or(EditError::NoText)?;
        Ok((row, slot))
    }

    fn cell_at(&self, t: usize, row: usize, slot: usize) -> Result<&Cell, EditError> {
        let table = self.table(t)?;
        match table.rows().get(row).and_then(|r| r.cells.get(slot)) {
            Some(RowItem::Cell(c)) => Ok(c),
            _ => Err(EditError::NoText),
        }
    }

    fn cell_style(&self, t: usize, row: usize, slot: usize) -> Option<&Element> {
        let c = self.cell_at(t, row, slot).ok()?;
        style_el(self, "table-cell", attr(&c.attrs, "table:style-name"))
    }

    /// A property of the cell called `cell` (`A1`).
    pub fn cell_property(&self, t: usize, cell: &str, name: &str) -> Result<Value, EditError> {
        let (row, slot) = self.cell_position(t, cell)?;
        self.cell_property_at(t, row, slot, name)
    }

    fn cell_property_at(&self, t: usize, row: usize, slot: usize, name: &str) -> Result<Value, EditError> {
        let d = props::table_def(TableObject::Cell, name)
            .ok_or_else(|| EditError::UnknownProperty(name.into()))?;
        Ok(self
            .cell_style(t, row, slot)
            .and_then(|s| props::get_def(s, d, &no_fonts))
            .unwrap_or_else(|| cell_default(name)))
    }

    /// Sets a property of the cell called `cell` (`A1`).
    pub fn set_cell_property(
        &mut self,
        t: usize,
        cell: &str,
        name: &str,
        value: &Value,
    ) -> Result<(), EditError> {
        let (row, slot) = self.cell_position(t, cell)?;
        self.set_cell_property_at(t, row, slot, name, value)
    }

    fn set_cell_property_at(
        &mut self,
        t: usize,
        row: usize,
        slot: usize,
        name: &str,
        value: &Value,
    ) -> Result<(), EditError> {
        let d = props::table_def(TableObject::Cell, name)
            .ok_or_else(|| EditError::UnknownProperty(name.into()))?;
        let value = writer_units_table(name, value);
        let current = attr(&self.cell_at(t, row, slot)?.attrs, "table:style-name").map(str::to_string);
        let mut st = own_style(self, "table-cell", current.as_deref());
        props::set_def(&mut st, d, &value)?;
        let tname = self.table_name_at(t)?;
        let new = add_auto_style(self, st, &format!("{tname}."));
        let table = table_mut(self, t).ok_or(EditError::NoText)?;
        let mut rows = table.rows_mut();
        if let Some(RowItem::Cell(c)) = rows.get_mut(row).and_then(|r| r.cells.get_mut(slot)) {
            set_attr(&mut c.attrs, "table:style-name", new);
        }
        Ok(())
    }

    fn row_style(&self, t: usize, row: usize) -> Option<&Element> {
        let table = self.table(t).ok()?;
        let r = table.rows().get(row).copied()?;
        style_el(self, "table-row", attr(&r.attrs, "table:style-name"))
    }

    /// A property of row `row` (`XTableRows::getByIndex`).
    pub fn row_property(&self, t: usize, row: usize, name: &str) -> Result<Value, EditError> {
        if row >= self.table_rows(t) {
            return Err(EditError::NoText);
        }
        let rp = self
            .row_style(t, row)
            .and_then(|s| s.child("style:table-row-properties"));
        Ok(match name {
            "Height" => Value::Int(
                rp.and_then(|p| p.attr("style:row-height").or_else(|| p.attr("style:min-height")))
                    .and_then(parse_length)
                    .unwrap_or(0),
            ),
            "IsAutoHeight" => Value::Bool(rp.and_then(|p| p.attr("style:row-height")).is_none()),
            _ => {
                let d = props::table_def(TableObject::Row, name)
                    .ok_or_else(|| EditError::UnknownProperty(name.into()))?;
                self.row_style(t, row)
                    .and_then(|s| props::get_def(s, d, &no_fonts))
                    .unwrap_or(Value::Int(-1))
            }
        })
    }

    /// Sets a property of row `row`.
    pub fn set_row_property(
        &mut self,
        t: usize,
        row: usize,
        name: &str,
        value: &Value,
    ) -> Result<(), EditError> {
        if row >= self.table_rows(t) {
            return Err(EditError::NoText);
        }
        let value = &writer_units_table(name, value);
        let current = {
            let table = self.table(t)?;
            attr(&table.rows()[row].attrs, "table:style-name").map(str::to_string)
        };
        let mut st = own_style(self, "table-row", current.as_deref());
        let rp_name = "style:table-row-properties";
        match name {
            "Height" => {
                let h = value.as_int().ok_or_else(|| bad(name, value))?;
                let rp = st.child_or_insert(rp_name);
                if rp.attr("style:row-height").is_some() {
                    rp.set_attr("style:row-height", format_length(h));
                } else {
                    rp.set_attr("style:min-height", format_length(h));
                }
            }
            "IsAutoHeight" => {
                let auto = value.as_bool().ok_or_else(|| bad(name, value))?;
                let rp = st.child_or_insert(rp_name);
                let h = rp
                    .attr("style:row-height")
                    .or_else(|| rp.attr("style:min-height"))
                    .map(str::to_string);
                rp.remove_attr("style:row-height");
                rp.remove_attr("style:min-height");
                let key = if auto {
                    "style:min-height"
                } else {
                    "style:row-height"
                };
                rp.set_attr(key, h.unwrap_or_else(|| format_length(0)));
            }
            _ => {
                let d = props::table_def(TableObject::Row, name)
                    .ok_or_else(|| EditError::UnknownProperty(name.into()))?;
                props::set_def(&mut st, d, value)?;
            }
        }
        let tname = self.table_name_at(t)?;
        let new = add_auto_style(self, st, &format!("{tname}."));
        let table = table_mut(self, t).ok_or(EditError::NoText)?;
        if let Some(r) = table.rows_mut().get_mut(row) {
            set_attr(&mut r.attrs, "table:style-name", new);
        }
        Ok(())
    }

    /// The width of grid column `col` in 1/100 mm: its column style's width, or an equal share
    /// of the table's width (17 cm when the table has none) when no column style gives one.
    pub fn column_width(&self, t: usize, col: usize) -> Result<i64, EditError> {
        let table = self.table(t)?;
        let cols = column_elements(table).unwrap_or_default();
        let n = cols.len().max(self.table_columns(t)).max(1);
        if col >= n {
            return Err(EditError::NoText);
        }
        let own = cols
            .get(col)
            .and_then(|e| e.attr("table:style-name"))
            .and_then(|name| style_el(self, "table-column", Some(name)))
            .and_then(|s| s.child("style:table-column-properties"))
            .and_then(|p| p.attr("style:column-width"))
            .and_then(parse_length);
        if let Some(w) = own {
            return Ok(w);
        }
        let total = style_el(self, "table", attr(&table.attrs, "table:style-name"))
            .and_then(|s| s.child("style:table-properties"))
            .and_then(|p| p.attr("style:width"))
            .and_then(parse_length)
            .unwrap_or(17000);
        Ok(total / n as i64)
    }

    /// Sets the width of grid column `col` (1/100 mm), taking the difference from the column
    /// after it (before it, for the last), so the table keeps its width as Writer's Column
    /// Width dialog does.
    pub fn set_column_width(&mut self, t: usize, col: usize, width: i64) -> Result<(), EditError> {
        let n = self.table_columns(t);
        if col >= n || width <= 0 {
            return Err(EditError::NoText);
        }
        let width = crate::edit::to_twips_and_back(width);
        let widths: Vec<i64> = (0..n)
            .map(|c| self.column_width(t, c))
            .collect::<Result<_, _>>()?;
        let mut new = widths.clone();
        let diff = width - widths[col];
        new[col] = width;
        if n > 1 {
            let other = if col + 1 < n { col + 1 } else { col - 1 };
            new[other] = (widths[other] - diff).max(50);
        }
        let tname = self.table_name_at(t)?;
        let mut elements = column_elements(self.table(t)?).ok_or(EditError::NoText)?;
        while elements.len() < n {
            elements.push(Element::new("table:table-column"));
        }
        for (c, e) in elements.iter_mut().enumerate() {
            let mut st = own_style(self, "table-column", e.attr("table:style-name"));
            let cp = st.child_or_insert("style:table-column-properties");
            cp.remove_attr("style:rel-column-width");
            cp.set_attr("style:column-width", format_length(new[c]));
            let name = add_auto_style(self, st, &format!("{tname}."));
            e.set_attr("table:style-name", name);
        }
        let table = table_mut(self, t).ok_or(EditError::NoText)?;
        set_column_elements(table, elements);
        Ok(())
    }

    /// Every cell as `(row, slot, column, row count, column count of its row)`.
    fn cell_grid(&self, t: usize) -> Vec<(usize, usize, usize, usize, usize)> {
        let Ok(table) = self.table(t) else { return vec![] };
        let rows = table.rows();
        let n = rows.len();
        let mut out = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            let slots = cell_slots(row);
            let mut seen = std::collections::HashSet::new();
            for (col, slot) in slots.iter().enumerate() {
                if seen.insert(*slot) {
                    out.push((r, *slot, col, n, slots.len()));
                }
            }
        }
        out
    }

    /// `TableBorder`, read from the cells' borders the way Writer keeps them: each cell has
    /// its left and bottom line, the first row the top line, the last column the right line.
    fn table_border(&self, t: usize) -> Result<Value, EditError> {
        let rows = self.table_rows(t);
        let cols = self.table_columns(t);
        if rows == 0 || cols == 0 {
            return Err(EditError::NoText);
        }
        let at = |r: usize, c: usize, side: &str| -> Value {
            self.cell_position(t, &crate::edit::cell_name(c, r))
                .and_then(|(row, slot)| self.cell_property_at(t, row, slot, side))
                .unwrap_or_else(|_| empty_line())
        };
        let lines = [
            at(0, 0, "TopBorder"),
            at(rows - 1, 0, "BottomBorder"),
            at(0, 0, "LeftBorder"),
            at(0, cols - 1, "RightBorder"),
            if rows > 1 {
                at(0, 0, "BottomBorder")
            } else {
                empty_line()
            },
            if cols > 1 {
                at(0, 1, "LeftBorder")
            } else {
                empty_line()
            },
        ];
        let mut fields = Vec::new();
        for (name, line) in BORDER_LINES.iter().zip(lines) {
            fields.push(((*name).to_string(), line));
            fields.push((format!("Is{name}Valid"), Value::Bool(true)));
        }
        let dist = self
            .cell_position(t, "A1")
            .and_then(|(row, slot)| self.cell_property_at(t, row, slot, "LeftBorderDistance"))
            .unwrap_or(Value::Int(0));
        fields.push(("Distance".into(), dist));
        fields.push(("IsDistanceValid".into(), Value::Bool(true)));
        Ok(Value::Struct(fields))
    }

    fn set_table_border(&mut self, t: usize, v: &Value) -> Result<(), EditError> {
        let line = |name: &str| -> Option<Value> {
            let valid = v
                .field(&format!("Is{name}Valid"))
                .and_then(Value::as_bool)
                .unwrap_or(true);
            if valid {
                v.field(name).map(round_line)
            } else {
                None
            }
        };
        let [top, bottom, left, right, hori, vert] = [
            line("TopLine"),
            line("BottomLine"),
            line("LeftLine"),
            line("RightLine"),
            line("HorizontalLine"),
            line("VerticalLine"),
        ];
        let dist = v
            .field("IsDistanceValid")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            .then(|| v.field("Distance").cloned())
            .flatten();
        for (r, slot, col, nrows, ncols) in self.cell_grid(t) {
            let none = empty_line();
            let mut set = |side: &str, l: &Option<Value>| -> Result<(), EditError> {
                if let Some(l) = l {
                    self.set_cell_property_at(t, r, slot, side, l)?;
                }
                Ok(())
            };
            set(
                "TopBorder",
                &if r == 0 { top.clone() } else { Some(none.clone()) },
            )?;
            set(
                "BottomBorder",
                &if r + 1 == nrows {
                    bottom.clone()
                } else {
                    hori.clone()
                },
            )?;
            set("LeftBorder", &if col == 0 { left.clone() } else { vert.clone() })?;
            set(
                "RightBorder",
                &if col + 1 == ncols {
                    right.clone()
                } else {
                    Some(none.clone())
                },
            )?;
            if let Some(d) = &dist {
                for side in [
                    "LeftBorderDistance",
                    "RightBorderDistance",
                    "TopBorderDistance",
                    "BottomBorderDistance",
                ] {
                    self.set_cell_property_at(t, r, slot, side, d)?;
                }
            }
        }
        Ok(())
    }
}

fn background_image(tp: Option<&Element>) -> Option<&Element> {
    tp?.child("style:background-image")
}

fn table_default(name: &str) -> Value {
    match name {
        "BackColor" => Value::Int(-1),
        "KeepTogether" => Value::Bool(false),
        "Split" => Value::Bool(true),
        "BreakType" | "PageNumberOffset" => Value::Int(0),
        "ShadowFormat" => Value::record([
            ("Location", Value::Int(0)),
            ("ShadowWidth", Value::Int(0)),
            ("IsTransparent", Value::Bool(false)),
            ("Color", Value::Int(0)),
        ]),
        _ => Value::Int(0),
    }
}

fn cell_default(name: &str) -> Value {
    match name {
        "BackColor" => Value::Int(-1),
        "TopBorder" | "BottomBorder" | "LeftBorder" | "RightBorder" => empty_line(),
        _ => Value::Int(0),
    }
}

fn writer_units_table(name: &str, value: &Value) -> Value {
    match name {
        "TopBorder" | "BottomBorder" | "LeftBorder" | "RightBorder" => round_line(value),
        "LeftMargin"
        | "RightMargin"
        | "TopMargin"
        | "BottomMargin"
        | "Height"
        | "LeftBorderDistance"
        | "RightBorderDistance"
        | "TopBorderDistance"
        | "BottomBorderDistance" => match value {
            Value::Int(i) => Value::Int(crate::edit::to_twips_and_back(*i)),
            other => other.clone(),
        },
        "ShadowFormat" => match value {
            Value::Struct(_) => writer_units("ParaShadowFormat", value),
            other => other.clone(),
        },
        _ => value.clone(),
    }
}

/// The styles Writer gives a table it inserts through the API: the first row in "Table
/// Heading", the rest in "Table Contents", and thin black lines round every cell with a small
/// distance to the text.
pub(crate) fn writer_default_cells(
    doc: &mut TextDocument,
    table: &str,
    rows: usize,
    columns: usize,
) -> Vec<Vec<Cell>> {
    ensure_table_heading(doc);
    let line = "0.002cm solid #000000";
    let mut out = Vec::new();
    for r in 0..rows {
        let mut row = Vec::new();
        for c in 0..columns {
            let mut cp = Element::new("style:table-cell-properties").with_attr("fo:padding", "0.097cm");
            cp.set_attr("fo:border-left", line);
            cp.set_attr("fo:border-right", if c + 1 == columns { line } else { "none" });
            cp.set_attr("fo:border-top", if r == 0 { line } else { "none" });
            cp.set_attr("fo:border-bottom", line);
            let mut st = Element::new("style:style").with_attr("style:family", "table-cell");
            st.children.push(Node::Element(cp));
            let name = add_auto_style(doc, st, &format!("{table}."));
            let mut p = crate::model::Paragraph::new();
            let pstyle = if r == 0 {
                "Table_20_Heading"
            } else {
                "Table_20_Contents"
            };
            p.attrs = vec![("text:style-name".into(), pstyle.into())];
            row.push(Cell {
                covered: false,
                attrs: vec![
                    ("table:style-name".into(), name),
                    ("office:value-type".into(), "string".into()),
                ],
                blocks: vec![Block::Para(p)],
            });
        }
        out.push(row);
    }
    out
}

/// Adds Writer's "Table Heading" paragraph style if the document lacks it.
fn ensure_table_heading(doc: &mut TextDocument) {
    if styles::style(doc, "paragraph", "Table_20_Heading").is_some() {
        return;
    }
    let parent = if styles::style(doc, "paragraph", "Table_20_Contents").is_some() {
        "Table_20_Contents"
    } else {
        "Standard"
    };
    let mut st = Element::new("style:style")
        .with_attr("style:name", "Table_20_Heading")
        .with_attr("style:display-name", "Table Heading")
        .with_attr("style:family", "paragraph")
        .with_attr("style:parent-style-name", parent)
        .with_attr("style:class", "extra");
    st.children.push(Node::Element(
        Element::new("style:paragraph-properties")
            .with_attr("fo:text-align", "center")
            .with_attr("style:justify-single-word", "false"),
    ));
    st.children.push(Node::Element(
        Element::new("style:text-properties")
            .with_attr("fo:font-weight", "bold")
            .with_attr("style:font-weight-asian", "bold")
            .with_attr("style:font-weight-complex", "bold"),
    ));
    if let Some(s) = doc.styles.root.child_mut("office:styles") {
        s.children.push(Node::Element(st));
    }
}
