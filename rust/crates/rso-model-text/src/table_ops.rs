//! What Writer's Table menu does to a table as a whole: merging and splitting cells,
//! splitting and deleting the table, turning it into text and text into a table
//! (`sw/source/core/doc/tblrwcl.cxx`, `ndtbl.cxx`, `swnewtable.cxx`).
//!
//! Cells are worked on as a grid the way ODF stores them: a spanned cell carries
//! `table:number-columns-spanned` / `table:number-rows-spanned`, and the places it covers hold
//! `table:covered-table-cell`s. Writer writes its tables the same way.

use rso_model_core::xml::Element;

use crate::edit::{
    EditError, Item, Leaf, Pos, TextId, blocks_mut, cell_name, count_paras, insert_at_para, leaves, regroup,
    tables,
};
use crate::flow::Grid;
use crate::model::{
    Attrs, Block, Cell, Paragraph, Row, RowItem, Table, TablePart, TextDocument, attr, set_attr,
};
use crate::table_edit::{column_elements, empty_cell_like, expand_repeated, set_column_elements};

const COLS: &str = "table:number-columns-spanned";
const ROWS: &str = "table:number-rows-spanned";

/// A step on the way from the body to a table.
#[derive(Clone, Copy, Debug)]
enum Step {
    Block(usize),
    Item(usize),
    Cell(usize, usize),
}

fn find_path(blocks: &[Block], target: &mut usize, path: &mut Vec<Step>) -> bool {
    for (i, b) in blocks.iter().enumerate() {
        path.push(Step::Block(i));
        match b {
            Block::Table(t) => {
                if *target == 0 {
                    return true;
                }
                *target -= 1;
                for (r, row) in t.rows().iter().enumerate() {
                    for (c, cell) in row.cells().enumerate() {
                        path.push(Step::Cell(r, c));
                        if find_path(&cell.blocks, target, path) {
                            return true;
                        }
                        path.pop();
                    }
                }
            }
            Block::List(l) => {
                for (k, item) in l.items.iter().enumerate() {
                    path.push(Step::Item(k));
                    if find_path(&item.blocks, target, path) {
                        return true;
                    }
                    path.pop();
                }
            }
            Block::Section(s) if find_path(&s.blocks, target, path) => return true,
            _ => {}
        }
        path.pop();
    }
    false
}

/// The blocks that hold table `t` and its index among them.
fn table_slot(doc: &mut TextDocument, t: usize) -> Option<(&mut Vec<Block>, usize)> {
    let mut path = Vec::new();
    let mut n = t;
    if !find_path(&doc.body, &mut n, &mut path) {
        return None;
    }
    let (last, rest) = path.split_last()?;
    let Step::Block(idx) = *last else { return None };
    let mut blocks = &mut doc.body;
    let mut i = 0;
    while i < rest.len() {
        let Step::Block(b) = rest[i] else { return None };
        match (&mut blocks[b], rest.get(i + 1)) {
            (Block::Table(tb), Some(Step::Cell(r, c))) => {
                let row = tb.rows_mut().into_iter().nth(*r)?;
                let cell = row.cells_mut().nth(*c)?;
                blocks = &mut cell.blocks;
                i += 2;
            }
            (Block::List(l), Some(Step::Item(k))) => {
                blocks = &mut l.items.get_mut(*k)?.blocks;
                i += 2;
            }
            (Block::Section(s), _) => {
                blocks = &mut s.blocks;
                i += 1;
            }
            _ => return None,
        }
    }
    Some((blocks, idx))
}

/// The text a table sits in and the paragraph after it there.
fn text_of_table(doc: &TextDocument, t: usize) -> Option<(TextId, usize)> {
    // The table's position: count the paragraphs of its own text that come before it.
    let lines = crate::flow::lines(doc);
    let first_cell = lines
        .iter()
        .position(|l| matches!(crate::flow::cell_place(&l.text), Some((tt, _, _)) if tt == t))?;
    // The paragraph before the table's first cell in reading order may belong to a nested
    // text; walk back to the nearest line not in this table or tables after it.
    let outer = outer_text(doc, t);
    let before = lines[..first_cell].iter().filter(|l| l.text == outer).count();
    Some((outer, before))
}

/// The text (body or cell) that directly holds table `t`.
fn outer_text(doc: &TextDocument, t: usize) -> TextId {
    let mut path = Vec::new();
    let mut n = t;
    if !find_path(&doc.body, &mut n, &mut path) {
        return TextId::Body;
    }
    // The last cell step on the way names the cell; the table before it counts in order.
    let mut text = TextId::Body;
    let mut blocks: &[Block] = &doc.body;
    let mut table_no = 0usize;
    let mut i = 0;
    while i + 1 < path.len() {
        let Step::Block(b) = path[i] else { break };
        // Tables in the blocks before this one come first in document order.
        table_no += blocks[..b].iter().map(count_tables).sum::<usize>();
        match (&blocks[b], path.get(i + 1)) {
            (Block::Table(tb), Some(Step::Cell(r, c))) => {
                let me = table_no;
                table_no += 1;
                for (rr, row) in tb.rows().iter().enumerate() {
                    for (cc, cell) in row.cells().enumerate() {
                        if (rr, cc) < (*r, *c) {
                            table_no += cell.blocks.iter().map(count_tables).sum::<usize>();
                        }
                    }
                }
                text = TextId::Cell {
                    table: me,
                    cell: cell_name(*c, *r),
                };
                let row = tb.rows()[*r];
                blocks = row.cells().nth(*c).map(|c| &c.blocks[..]).unwrap_or(&[]);
                i += 2;
            }
            (Block::List(l), Some(Step::Item(k))) => {
                table_no += l.items[..*k]
                    .iter()
                    .flat_map(|it| it.blocks.iter())
                    .map(count_tables)
                    .sum::<usize>();
                blocks = &l.items[*k].blocks;
                i += 2;
            }
            (Block::Section(s), _) => {
                blocks = &s.blocks;
                i += 1;
            }
            _ => break,
        }
    }
    text
}

fn count_tables(b: &Block) -> usize {
    match b {
        Block::Table(t) => {
            1 + t
                .rows()
                .iter()
                .flat_map(|r| r.cells())
                .flat_map(|c| c.blocks.iter())
                .map(count_tables)
                .sum::<usize>()
        }
        Block::List(l) => l
            .items
            .iter()
            .flat_map(|i| i.blocks.iter())
            .map(count_tables)
            .sum(),
        Block::Section(s) => s.blocks.iter().map(count_tables).sum(),
        _ => 0,
    }
}

// ---------------------------------------------------------------------------------------------
// The grid

#[derive(Clone, Debug)]
struct MRow {
    /// The row it came from, or `None` for a new row (placed after the row before it).
    src: Option<usize>,
    attrs: Attrs,
    cells: Vec<Cell>,
}

fn span(c: &Cell, name: &str) -> usize {
    attr(&c.attrs, name)
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(1)
        .max(1)
}

fn set_span(c: &mut Cell, name: &str, n: usize) {
    if n <= 1 {
        c.attrs.retain(|(k, _)| k != name);
    } else {
        set_attr(&mut c.attrs, name, n.to_string());
    }
}

fn covered_cell() -> Cell {
    Cell {
        covered: true,
        attrs: vec![],
        blocks: vec![],
    }
}

fn read_matrix(t: &mut Table) -> Vec<MRow> {
    for r in t.rows_mut() {
        expand_repeated(r);
    }
    let rows = t.rows();
    let width = rows.iter().map(|r| r.cells().count()).max().unwrap_or(0);
    rows.iter()
        .enumerate()
        .map(|(i, r)| {
            let mut cells: Vec<Cell> = r.cells().cloned().collect();
            while cells.len() < width {
                cells.push(covered_cell());
            }
            MRow {
                src: Some(i),
                attrs: r.attrs.clone(),
                cells,
            }
        })
        .collect()
}

fn write_matrix(t: &mut Table, m: Vec<MRow>) {
    let n = t.rows().len();
    let mut per_src: Vec<Vec<Row>> = vec![Vec::new(); n];
    let mut last = 0;
    let mut leading: Vec<Row> = Vec::new();
    for r in m {
        let row = Row {
            attrs: r.attrs,
            cells: r.cells.into_iter().map(RowItem::Cell).collect(),
        };
        match r.src {
            Some(s) if s < n => {
                last = s;
                per_src[s].push(row);
            }
            _ if n == 0 => leading.push(row),
            _ => per_src[last].push(row),
        }
    }
    fn go(parts: &mut Vec<TablePart>, idx: &mut usize, per_src: &mut [Vec<Row>]) {
        let mut i = 0;
        while i < parts.len() {
            match &mut parts[i] {
                TablePart::Row(_) => {
                    let new = std::mem::take(&mut per_src[*idx]);
                    *idx += 1;
                    parts.remove(i);
                    let k = new.len();
                    for (j, r) in new.into_iter().enumerate() {
                        parts.insert(i + j, TablePart::Row(r));
                    }
                    i += k;
                    continue;
                }
                TablePart::Group { parts: inner, .. } => go(inner, idx, per_src),
                TablePart::Other(_) => {}
            }
            i += 1;
        }
    }
    let mut idx = 0;
    go(&mut t.parts, &mut idx, &mut per_src);
    t.parts.extend(leading.into_iter().map(TablePart::Row));
    // Row groups left without rows go.
    t.parts
        .retain(|p| !matches!(p, TablePart::Group { parts, .. } if parts.iter().all(|p| !matches!(p, TablePart::Row(_) | TablePart::Group { .. }))));
}

fn is_empty_cell(c: &Cell) -> bool {
    c.blocks.iter().all(|b| match b {
        Block::Para(p) => p.content.is_empty(),
        _ => false,
    })
}

impl TextDocument {
    /// The grid of table `t`.
    /// Adds an empty paragraph after a table that ends its text, since Writer's cursor needs a
    /// paragraph to go to after a table.
    pub fn ensure_paragraph_after(&mut self, t: usize) -> Result<(), EditError> {
        let (blocks, i) = table_slot(self, t).ok_or(EditError::NoText)?;
        if !blocks[i + 1..]
            .iter()
            .any(|b| count_paras(std::slice::from_ref(b)) > 0)
        {
            let mut p = Paragraph::new();
            p.attrs = vec![("text:style-name".into(), "Standard".into())];
            blocks.insert(i + 1, Block::Para(p));
        }
        Ok(())
    }

    /// Renames a table; the name must not be taken by another table.
    pub fn set_table_name(&mut self, t: usize, name: &str) -> Result<(), EditError> {
        if name.is_empty() || self.table_by_name(name).is_some_and(|other| other != t) {
            return Err(EditError::BadValue {
                name: "TableName".into(),
                value: name.into(),
            });
        }
        let table = crate::edit::table_mut(self, t).ok_or(EditError::NoText)?;
        crate::model::set_attr(&mut table.attrs, "table:name", name);
        Ok(())
    }

    pub fn table_grid(&self, t: usize) -> Option<Grid> {
        tables(self).get(t).map(|tb| Grid::of(tb))
    }

    /// Merges the cells from `(c0, r0)` to `(c1, r1)` (grid columns and rows) into one, as
    /// Table > Merge Cells does: the range grows to take in spanned cells it cuts through,
    /// and the text of every cell that has any goes into the first, paragraph after paragraph.
    pub fn merge_cells(
        &mut self,
        t: usize,
        from: (usize, usize),
        to: (usize, usize),
    ) -> Result<(), EditError> {
        let grid = self.table_grid(t).ok_or(EditError::NoText)?;
        let (mut c0, mut c1) = (from.0.min(to.0), from.0.max(to.0));
        let (mut r0, mut r1) = (from.1.min(to.1), from.1.max(to.1));
        if c1 >= grid.cols || r1 >= grid.rows {
            return Err(EditError::NoText);
        }
        // Grow to whole spanned cells.
        loop {
            let (mut nc0, mut nc1, mut nr0, mut nr1) = (c0, c1, r0, r1);
            for r in r0..=r1 {
                for c in c0..=c1 {
                    let (oc, or) = grid.origin[r][c];
                    let (cs, rs) = grid.span(oc, or);
                    nc0 = nc0.min(oc);
                    nr0 = nr0.min(or);
                    nc1 = nc1.max(oc + cs - 1);
                    nr1 = nr1.max(or + rs - 1);
                }
            }
            if (nc0, nc1, nr0, nr1) == (c0, c1, r0, r1) {
                break;
            }
            (c0, c1, r0, r1) = (nc0, nc1, nr0, nr1);
        }
        let table = crate::edit::table_mut(self, t).ok_or(EditError::NoText)?;
        let mut m = read_matrix(table);
        let mut content: Vec<Block> = Vec::new();
        for (r, row) in m.iter_mut().enumerate().take(r1 + 1).skip(r0) {
            for (c, cell) in row.cells.iter_mut().enumerate().take(c1 + 1).skip(c0) {
                if cell.covered {
                    continue;
                }
                if (c, r) == (c0, r0) || !is_empty_cell(cell) {
                    content.append(&mut cell.blocks);
                }
                if (c, r) != (c0, r0) {
                    *cell = Cell {
                        covered: true,
                        attrs: cell
                            .attrs
                            .iter()
                            .filter(|(k, _)| k == "table:style-name")
                            .cloned()
                            .collect(),
                        blocks: vec![],
                    };
                }
            }
        }
        // An empty first cell gives way to the text after it.
        if content.len() > 1 && matches!(content.first(), Some(Block::Para(p)) if p.content.is_empty()) {
            content.remove(0);
        }
        let first = &mut m[r0].cells[c0];
        first.blocks = content;
        set_span(first, COLS, c1 - c0 + 1);
        set_span(first, ROWS, r1 - r0 + 1);
        write_matrix(table, m);
        Ok(())
    }

    /// Splits the cell at `(col, row)` into `count` cells, side by side when `vertical`, one
    /// above the other when not, as Table > Split Cells does (`SwTable::SplitCol` /
    /// `NewSplitRow`). The other cells of the table stretch across the new column or row.
    pub fn split_cell(
        &mut self,
        t: usize,
        col: usize,
        row: usize,
        count: usize,
        vertical: bool,
    ) -> Result<(), EditError> {
        if count < 2 {
            return Ok(());
        }
        let grid = self.table_grid(t).ok_or(EditError::NoText)?;
        if col >= grid.cols || row >= grid.rows {
            return Err(EditError::NoText);
        }
        let (c, r) = grid.origin[row][col];
        let (cs, rs) = grid.span(c, r);
        let extra = count - 1;
        let table = crate::edit::table_mut(self, t).ok_or(EditError::NoText)?;
        let mut m = read_matrix(table);
        let like = empty_cell_like(&m[r].cells[c]);
        let mut grown = std::collections::HashSet::new();
        if vertical {
            let after = c + cs; // new grid columns go here
            for (rr, mrow) in m.iter_mut().enumerate() {
                let inside = rr >= r && rr < r + rs;
                let mut new_cells = Vec::new();
                for _ in 0..extra {
                    if inside && rr == r {
                        let mut n = like.clone();
                        set_span(&mut n, ROWS, rs);
                        new_cells.push(n);
                    } else {
                        new_cells.push(covered_cell());
                    }
                }
                if !inside {
                    grown.insert(grid.origin[rr][after - 1]);
                }
                let at = after.min(mrow.cells.len());
                for (k, n) in new_cells.into_iter().enumerate() {
                    mrow.cells.insert(at + k, n);
                }
            }
            // Cells outside the split cell's rows that cover the last column of it stretch.
            for (oc, or) in grown {
                let cell = &mut m[or].cells[oc];
                let n = span(cell, COLS) + extra;
                set_span(cell, COLS, n);
            }
            if let Some(mut cols) = column_elements(table)
                && !cols.is_empty()
            {
                let like = cols[(after - 1).min(cols.len() - 1)].clone();
                for _ in 0..extra {
                    cols.insert(after.min(cols.len()), like.clone());
                }
                set_column_elements(table, cols);
            }
        } else {
            let after = r + rs; // new rows go before this row
            let width = m.first().map_or(0, |x| x.cells.len());
            let mut new_rows = Vec::new();
            for k in 0..extra {
                let mut cells = Vec::new();
                for (cc, &(oc, or)) in grid.origin[after - 1].iter().enumerate().take(width) {
                    if cc >= c && cc < c + cs {
                        if cc == c {
                            let mut n = like.clone();
                            set_span(&mut n, COLS, cs);
                            cells.push(n);
                        } else {
                            cells.push(covered_cell());
                        }
                    } else {
                        if k == 0 {
                            grown.insert((oc, or));
                        }
                        cells.push(covered_cell());
                    }
                }
                new_rows.push(MRow {
                    src: None,
                    attrs: m[after - 1].attrs.clone(),
                    cells,
                });
            }
            for (oc, or) in grown {
                let cell = &mut m[or].cells[oc];
                let n = span(cell, ROWS) + extra;
                set_span(cell, ROWS, n);
            }
            for (k, nr) in new_rows.into_iter().enumerate() {
                m.insert(after + k, nr);
            }
        }
        write_matrix(table, m);
        Ok(())
    }

    /// Deletes table `t`. Returns the text and paragraph the cursor goes to: the one after the
    /// table, made if there is none.
    pub fn delete_table(&mut self, t: usize) -> Result<(TextId, Pos), EditError> {
        let (text, para) = text_of_table(self, t).unwrap_or((outer_text(self, t), 0));
        let (blocks, idx) = table_slot(self, t).ok_or(EditError::NoText)?;
        blocks.remove(idx);
        if count_paras(blocks) == 0
            || !blocks[idx..]
                .iter()
                .any(|b| count_paras(std::slice::from_ref(b)) > 0)
        {
            let mut p = Paragraph::new();
            p.attrs = vec![("text:style-name".into(), "Standard".into())];
            blocks.insert(idx, Block::Para(p));
        }
        Ok((text, Pos { para, offset: 0 }))
    }

    /// Splits table `t` before grid row `row`: the rows from there on make a new table right
    /// after it (`SwDoc::SplitTable`, split mode "Copy heading" off).
    pub fn split_table(&mut self, t: usize, row: usize) -> Result<usize, EditError> {
        let taken: Vec<String> = tables(self)
            .iter()
            .filter_map(|tb| tb.name().map(str::to_string))
            .collect();
        let name = (1..)
            .map(|i| format!("Table{i}"))
            .find(|n| !taken.contains(n))
            .unwrap_or_default();
        let (blocks, idx) = table_slot(self, t).ok_or(EditError::NoText)?;
        let Block::Table(table) = &mut blocks[idx] else {
            return Err(EditError::NoText);
        };
        let n = table.rows().len();
        if row == 0 || row >= n {
            return Err(EditError::NoText);
        }
        // Spans that cross the split are cut where it falls.
        let mut m = read_matrix(table);
        let grid = Grid::of(table);
        for c in 0..grid.cols {
            let (oc, or) = grid.origin[row][c];
            if or < row && oc == c {
                let (_, rs) = grid.span(oc, or);
                let keep = row - or;
                let moved = rs - keep;
                let mut top = m[or].cells[oc].clone();
                set_span(&mut top, ROWS, keep);
                let mut bottom = empty_cell_like(&top);
                bottom.attrs = top.attrs.clone();
                set_span(&mut bottom, ROWS, moved);
                m[or].cells[oc] = top;
                m[row].cells[oc] = bottom;
            }
        }
        let tail: Vec<MRow> = m.split_off(row);
        write_matrix(table, m);
        let mut second = Table {
            attrs: table.attrs.clone(),
            parts: table
                .parts
                .iter()
                .filter(|p| matches!(p, TablePart::Other(_)))
                .cloned()
                .collect(),
        };
        set_attr(&mut second.attrs, "table:name", name);
        for r in tail {
            second.parts.push(TablePart::Row(Row {
                attrs: r.attrs,
                cells: r.cells.into_iter().map(RowItem::Cell).collect(),
            }));
        }
        blocks.insert(idx + 1, Block::Table(second));
        Ok(t + 1 + count_tables(&blocks[idx]) - 1)
    }

    /// Turns table `t` into paragraphs, one a row, the cells' text joined by `delimiter`
    /// (Table > Convert > Table to Text). Returns the text and first paragraph it became.
    pub fn table_to_text(&mut self, t: usize, delimiter: &str) -> Result<(TextId, usize, usize), EditError> {
        let (text, para) = text_of_table(self, t).unwrap_or((outer_text(self, t), 0));
        let (blocks, idx) = table_slot(self, t).ok_or(EditError::NoText)?;
        let Block::Table(table) = blocks.remove(idx) else {
            return Err(EditError::NoText);
        };
        let mut out: Vec<Block> = Vec::new();
        for row in table.rows() {
            let mut row_paras: Vec<Paragraph> = Vec::new();
            let mut first = true;
            for cell in row.cells().filter(|c| !c.covered) {
                let mut refs = Vec::new();
                crate::edit::paras(&cell.blocks, &mut refs);
                let mut ps: Vec<Paragraph> = refs.into_iter().cloned().collect();
                if ps.is_empty() {
                    ps.push(Paragraph::new());
                }
                if first {
                    row_paras = ps;
                    first = false;
                } else {
                    let mut it = ps.into_iter();
                    if let Some(head) = it.next() {
                        let last = row_paras.last_mut().expect("a row has a paragraph");
                        for ch in delimiter.chars() {
                            if ch == '\t' {
                                last.content.push(crate::model::Inline::Tab);
                            } else {
                                last.content.push(crate::model::Inline::Text(ch.to_string()));
                            }
                        }
                        last.content.extend(head.content);
                    }
                    row_paras.extend(it);
                }
            }
            for mut p in row_paras {
                // Rows become ordinary text: the cell paragraph styles give way to the body's.
                if matches!(p.style_name(), Some("Table_20_Contents" | "Table_20_Heading")) {
                    set_attr(&mut p.attrs, "text:style-name", "Standard");
                }
                let leaves: Vec<Leaf> = leaves(&p);
                p.content = regroup(&leaves, 0);
                out.push(Block::Para(p));
            }
        }
        let n = out.len();
        for (k, b) in out.into_iter().enumerate() {
            blocks.insert(idx + k, b);
        }
        Ok((text, para, n))
    }

    /// Turns paragraphs `first..=last` of `text` into a table, splitting each at `delimiter`
    /// (Table > Convert > Text to Table). Returns the new table's index.
    pub fn text_to_table(
        &mut self,
        text: &TextId,
        first: usize,
        last: usize,
        delimiter: char,
    ) -> Result<usize, EditError> {
        let paras: Vec<Paragraph> = crate::edit::paragraphs(self, text)
            .get(first..=last)
            .ok_or(EditError::NoText)?
            .iter()
            .map(|p| (*p).clone())
            .collect();
        let rows: Vec<Vec<Vec<crate::model::Inline>>> = paras
            .iter()
            .map(|p| {
                let mut cells: Vec<Vec<Leaf>> = vec![Vec::new()];
                for l in leaves(p) {
                    let split = match &l.item {
                        Item::Tab => delimiter == '\t',
                        Item::Text(s) if delimiter != '\t' && s.contains(delimiter) => {
                            let mut parts = s.split(delimiter).peekable();
                            while let Some(part) = parts.next() {
                                if !part.is_empty() {
                                    cells.last_mut().expect("a cell").push(Leaf {
                                        item: Item::Text(part.to_string()),
                                        frames: l.frames.clone(),
                                    });
                                }
                                if parts.peek().is_some() {
                                    cells.push(Vec::new());
                                }
                            }
                            continue;
                        }
                        _ => false,
                    };
                    if split {
                        cells.push(Vec::new());
                    } else {
                        cells.last_mut().expect("a cell").push(l);
                    }
                }
                cells.into_iter().map(|c| regroup(&c, 0)).collect()
            })
            .collect();
        let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let cursor = crate::edit::Cursor {
            text: text.clone(),
            anchor: Pos {
                para: first,
                offset: 0,
            },
            point: Pos {
                para: first,
                offset: 0,
            },
        };
        let t = self.insert_table(&cursor, rows.len(), columns)?;
        {
            let table = crate::edit::table_mut(self, t).ok_or(EditError::NoText)?;
            // Text made into a table has no heading row.
            for (r, row) in table.rows_mut().into_iter().enumerate() {
                for (c, cell) in row.cells_mut().enumerate() {
                    if let Some(Block::Para(p)) = cell.blocks.first_mut() {
                        set_attr(&mut p.attrs, "text:style-name", "Table_20_Contents");
                        if let Some(content) = rows.get(r).and_then(|x| x.get(c)) {
                            p.content = content.clone();
                        }
                    }
                }
            }
        }
        // The paragraphs that went into the table go.
        let blocks = blocks_mut(self, text).ok_or(EditError::NoText)?;
        crate::edit::remove_paragraphs(blocks, first, last, false);
        if !has_para_after_table(blocks) {
            let mut p = Paragraph::new();
            p.attrs = vec![("text:style-name".into(), "Standard".into())];
            blocks.push(Block::Para(p));
        }
        Ok(t)
    }

    /// The text of the cells from `(c0, r0)` to `(c1, r1)`: cells joined by tabs, rows by
    /// line ends, as Writer puts a cell selection on the clipboard as text.
    pub fn cells_text(&self, t: usize, from: (usize, usize), to: (usize, usize)) -> String {
        let Some(table) = tables(self).get(t).copied() else {
            return String::new();
        };
        let mut out = String::new();
        for (r, row) in table.rows().iter().enumerate() {
            if r < from.1.min(to.1) || r > from.1.max(to.1) {
                continue;
            }
            let mut cells = Vec::new();
            for (c, cell) in row.cells().enumerate() {
                if c < from.0.min(to.0) || c > from.0.max(to.0) || cell.covered {
                    continue;
                }
                let mut ps = Vec::new();
                crate::edit::paras(&cell.blocks, &mut ps);
                cells.push(ps.iter().map(|p| p.text()).collect::<Vec<_>>().join("\n"));
            }
            out.push_str(&cells.join("\t"));
            out.push('\n');
        }
        out
    }

    /// A copy of the cells from `(c0, r0)` to `(c1, r1)` as a table of their own, for the
    /// clipboard.
    pub fn copy_cells(&self, t: usize, from: (usize, usize), to: (usize, usize)) -> Option<Table> {
        let table = tables(self).get(t).copied()?;
        let (c0, c1) = (from.0.min(to.0), from.0.max(to.0));
        let (r0, r1) = (from.1.min(to.1), from.1.max(to.1));
        let mut parts: Vec<TablePart> = Vec::new();
        if let Some(cols) = column_elements(table) {
            let picked: Vec<Element> = cols.into_iter().skip(c0).take(c1 - c0 + 1).collect();
            let mut tmp = Table::default();
            set_column_elements(&mut tmp, picked);
            parts.extend(tmp.parts);
        }
        for (r, row) in table.rows().iter().enumerate() {
            if r < r0 || r > r1 {
                continue;
            }
            let cells: Vec<RowItem> = row
                .cells()
                .enumerate()
                .filter(|(c, _)| *c >= c0 && *c <= c1)
                .map(|(_, cell)| RowItem::Cell(cell.clone()))
                .collect();
            parts.push(TablePart::Row(Row {
                attrs: row.attrs.clone(),
                cells,
            }));
        }
        Some(Table {
            attrs: table.attrs.clone(),
            parts,
        })
    }

    /// Puts a copied table into the document before paragraph `para` of `text`, under a name
    /// of its own. Returns its index.
    pub fn insert_table_block(
        &mut self,
        text: &TextId,
        para: usize,
        mut table: Table,
    ) -> Result<usize, EditError> {
        let taken: Vec<String> = tables(self)
            .iter()
            .filter_map(|tb| tb.name().map(str::to_string))
            .collect();
        let name = (1..)
            .map(|i| format!("Table{i}"))
            .find(|n| !taken.contains(n))
            .unwrap_or_default();
        set_attr(&mut table.attrs, "table:name", name.clone());
        let blocks = blocks_mut(self, text).ok_or(EditError::NoText)?;
        let mut target = para;
        let mut new = Some(Block::Table(table));
        if !insert_at_para(blocks, &mut target, false, &mut new) {
            return Err(EditError::NoText);
        }
        Ok(tables(self)
            .iter()
            .position(|t| t.name() == Some(name.as_str()))
            .unwrap_or(0))
    }
}

fn has_para_after_table(blocks: &[Block]) -> bool {
    match blocks.iter().rposition(|b| matches!(b, Block::Table(_))) {
        Some(i) => count_paras(&blocks[i + 1..]) > 0,
        None => true,
    }
}
