//! One sheet: its columns, rows and cells, kept as the runs ODF writes them.
//!
//! Ported in spirit from `main/sc/source/core/data/table1.cxx`–`table6.cxx` (the sheet) and
//! `column*.cxx` (cell storage), over ODF's own table structure.

use rso_model_core::Node;

use crate::address::{CellAddr, MAX_COL, MAX_ROW, Range};
use crate::cell::Cell;
use crate::runs::{self, Group, Item, Run};

/// A run of identical columns, `table:table-column`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColRun {
    /// The element's attributes without `table:number-columns-repeated`.
    pub attrs: Vec<(String, String)>,
    pub repeat: u32,
}

/// A run of identical rows, `table:table-row`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RowRun {
    /// The element's attributes without `table:number-rows-repeated`.
    pub attrs: Vec<(String, String)>,
    pub repeat: u32,
    pub cells: Vec<Item<CellRun>>,
}

/// A run of identical cells in a row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellRun {
    pub cell: Cell,
    pub repeat: u32,
}

impl Run for ColRun {
    fn repeat(&self) -> u32 {
        self.repeat
    }
    fn set_repeat(&mut self, n: u32) {
        self.repeat = n;
    }
    fn same_as(&self, o: &Self) -> bool {
        self.attrs == o.attrs
    }
}

impl Run for RowRun {
    fn repeat(&self) -> u32 {
        self.repeat
    }
    fn set_repeat(&mut self, n: u32) {
        self.repeat = n;
    }
    fn same_as(&self, o: &Self) -> bool {
        self.attrs == o.attrs && self.cells == o.cells
    }
}

impl Run for CellRun {
    fn repeat(&self) -> u32 {
        self.repeat
    }
    fn set_repeat(&mut self, n: u32) {
        self.repeat = n;
    }
    fn same_as(&self, o: &Self) -> bool {
        self.cell == o.cell
    }
}

fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

fn set_attr(attrs: &mut Vec<(String, String)>, name: &str, value: Option<&str>) {
    match (attrs.iter().position(|(k, _)| k == name), value) {
        (Some(i), Some(v)) => attrs[i].1 = v.to_string(),
        (Some(i), None) => {
            attrs.remove(i);
        }
        (None, Some(v)) => attrs.push((name.to_string(), v.to_string())),
        (None, None) => {}
    }
}

impl ColRun {
    pub fn style(&self) -> Option<&str> {
        attr(&self.attrs, "table:style-name")
    }

    /// Whether the column shows (`table:visibility` is `visible` or missing).
    pub fn visible(&self) -> bool {
        attr(&self.attrs, "table:visibility").is_none_or(|v| v.trim() == "visible")
    }

    /// The style cells in this column use when they have none of their own.
    pub fn default_cell_style(&self) -> Option<&str> {
        attr(&self.attrs, "table:default-cell-style-name")
    }
}

impl RowRun {
    pub fn style(&self) -> Option<&str> {
        attr(&self.attrs, "table:style-name")
    }

    pub fn visible(&self) -> bool {
        attr(&self.attrs, "table:visibility").is_none_or(|v| v.trim() == "visible")
    }

    pub fn default_cell_style(&self) -> Option<&str> {
        attr(&self.attrs, "table:default-cell-style-name")
    }

    /// The cell in column `col`, if the row stores one there.
    pub fn cell(&self, col: u32) -> Option<&Cell> {
        runs::get(&self.cells, col as u64).map(|r| &r.cell)
    }

    fn blank_cells(&self) -> bool {
        runs::flatten(&self.cells).iter().all(|(_, r)| r.cell.is_blank())
    }
}

fn bare_cell() -> CellRun {
    CellRun {
        cell: Cell::default(),
        repeat: 1,
    }
}

/// One sheet, `table:table`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub name: String,
    /// The `table:table` element's attributes, `table:name` included, in their original order.
    pub attrs: Vec<(String, String)>,
    /// Children before the columns: `table:table-source`, `table:scenario`, `office:forms`,
    /// `table:shapes` and the like.
    pub lead: Vec<Node>,
    pub columns: Vec<Item<ColRun>>,
    pub rows: Vec<Item<RowRun>>,
    /// Children after the rows, such as the sheet's own `table:named-expressions`.
    pub tail: Vec<Node>,
}

/// Which way cells move when cells are inserted or removed
/// (`com.sun.star.sheet.CellInsertMode` and `CellDeleteMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shift {
    /// Insert: push cells down; remove: pull cells up.
    Rows,
    /// Insert: push cells right; remove: pull cells left.
    Cols,
    /// Whole rows.
    EntireRows,
    /// Whole columns.
    EntireCols,
}

/// What `clear` removes (`com.sun.star.sheet.CellFlags`).
pub mod flags {
    pub const VALUE: u32 = 1;
    pub const DATETIME: u32 = 2;
    pub const STRING: u32 = 4;
    pub const ANNOTATION: u32 = 8;
    pub const FORMULA: u32 = 16;
    pub const HARDATTR: u32 = 32;
    pub const STYLES: u32 = 64;
    pub const OBJECTS: u32 = 128;
    pub const EDITATTR: u32 = 256;
    pub const FORMATTED: u32 = 512;
}

impl Sheet {
    /// A new sheet as AOO makes one: one column run and one row run covering the whole sheet.
    pub fn new(name: &str) -> Self {
        Sheet {
            name: name.to_string(),
            attrs: vec![("table:name".into(), name.to_string())],
            lead: Vec::new(),
            columns: vec![Item::Run(ColRun {
                attrs: vec![],
                repeat: MAX_COL + 1,
            })],
            rows: vec![Item::Run(RowRun {
                attrs: vec![],
                repeat: MAX_ROW + 1,
                cells: vec![Item::Run(CellRun {
                    cell: Cell::default(),
                    repeat: MAX_COL + 1,
                })],
            })],
            tail: Vec::new(),
        }
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        attr(&self.attrs, name)
    }

    pub fn set_attr(&mut self, name: &str, value: Option<&str>) {
        set_attr(&mut self.attrs, name, value);
    }

    /// Renames the sheet.
    pub fn rename(&mut self, name: &str) {
        self.name = name.to_string();
        self.set_attr("table:name", Some(name));
    }

    /// The sheet's style, `table:style-name` (family `table`).
    pub fn style(&self) -> Option<&str> {
        self.attr("table:style-name")
    }

    pub fn row(&self, row: u32) -> Option<&RowRun> {
        runs::get(&self.rows, row as u64)
    }

    pub fn column(&self, col: u32) -> Option<&ColRun> {
        runs::get(&self.columns, col as u64)
    }

    /// How many rows the file lists (AOO lists all 1,048,576).
    pub fn row_count(&self) -> u64 {
        runs::total(&self.rows)
    }

    pub fn column_count(&self) -> u64 {
        runs::total(&self.columns)
    }

    /// The cell at `a`, if the sheet stores one there.
    pub fn cell(&self, a: CellAddr) -> Option<&Cell> {
        self.row(a.row)?.cell(a.col)
    }

    /// The cell at `a`, made on its own so it can change without changing its neighbours.
    pub fn cell_mut(&mut self, a: CellAddr) -> &mut Cell {
        let row = runs::single_mut(&mut self.rows, a.row as u64, &blank_row());
        &mut runs::single_mut(&mut row.cells, a.col as u64, &bare_cell()).cell
    }

    /// The row at `row`, split off on its own.
    pub fn row_mut(&mut self, row: u32) -> &mut RowRun {
        runs::single_mut(&mut self.rows, row as u64, &blank_row())
    }

    /// The column at `col`, split off on its own.
    pub fn column_mut(&mut self, col: u32) -> &mut ColRun {
        runs::single_mut(
            &mut self.columns,
            col as u64,
            &ColRun {
                attrs: vec![],
                repeat: 1,
            },
        )
    }

    /// Sets an attribute on every row from `from` to `to`, both included.
    pub fn set_row_attr(&mut self, from: u32, to: u32, name: &str, value: Option<&str>) {
        for r in runs::span_mut(&mut self.rows, from as u64, to as u64 + 1, &blank_row()) {
            set_attr(&mut r.attrs, name, value);
        }
        runs::merge_neighbours(&mut self.rows);
    }

    /// Sets an attribute on every column from `from` to `to`, both included.
    pub fn set_column_attr(&mut self, from: u32, to: u32, name: &str, value: Option<&str>) {
        for c in runs::span_mut(
            &mut self.columns,
            from as u64,
            to as u64 + 1,
            &ColRun {
                attrs: vec![],
                repeat: 1,
            },
        ) {
            set_attr(&mut c.attrs, name, value);
        }
        runs::merge_neighbours(&mut self.columns);
    }

    pub fn row_visible(&self, row: u32) -> bool {
        self.row(row).is_none_or(RowRun::visible)
    }

    pub fn column_visible(&self, col: u32) -> bool {
        self.column(col).is_none_or(ColRun::visible)
    }

    pub fn set_rows_visible(&mut self, from: u32, to: u32, visible: bool) {
        self.set_row_attr(from, to, "table:visibility", (!visible).then_some("collapse"));
    }

    pub fn set_columns_visible(&mut self, from: u32, to: u32, visible: bool) {
        self.set_column_attr(from, to, "table:visibility", (!visible).then_some("collapse"));
    }

    /// Every cell that holds something, with its address, in row order. A repeated run of
    /// non-blank cells gives each of its cells.
    pub fn cells(&self) -> Vec<(CellAddr, &Cell)> {
        let mut out = Vec::new();
        for (r0, row) in runs::flatten(&self.rows) {
            if row.blank_cells() {
                continue;
            }
            for dr in 0..row.repeat as u64 {
                for (c0, run) in runs::flatten(&row.cells) {
                    if run.cell.is_blank() {
                        continue;
                    }
                    for dc in 0..run.repeat as u64 {
                        out.push((CellAddr::new((c0 + dc) as u32, (r0 + dr) as u32), &run.cell));
                    }
                }
            }
        }
        out
    }

    /// The smallest range holding every non-blank cell, as `gotoEndOfUsedArea` finds it from A1.
    pub fn used_range(&self) -> Option<Range> {
        let mut end: Option<CellAddr> = None;
        for (r0, row) in runs::flatten(&self.rows) {
            if row.blank_cells() {
                continue;
            }
            let last_row = (r0 + row.repeat as u64 - 1) as u32;
            for (c0, run) in runs::flatten(&row.cells) {
                if run.cell.is_blank() {
                    continue;
                }
                let (spans_c, spans_r) = run.cell.spans();
                let last_col = (c0 + run.repeat as u64 - 1) as u32 + spans_c - 1;
                let e = end.get_or_insert(CellAddr::new(0, 0));
                e.col = e.col.max(last_col);
                e.row = e.row.max(last_row + spans_r - 1);
            }
        }
        end.map(|e| Range::new(CellAddr::new(0, 0), e))
    }

    /// Merges `r` into one cell (`XMergeable::merge(true)`): the top-left cell spans the range
    /// and the others become covered cells, keeping their content. With `merge` false, undoes a
    /// merge whose top-left cell is `r`'s.
    pub fn merge(&mut self, r: Range, merge: bool) {
        if merge {
            if r.cols() == 1 && r.rows() == 1 {
                return;
            }
            for row in r.start.row..=r.end.row {
                for col in r.start.col..=r.end.col {
                    let c = self.cell_mut(CellAddr::new(col, row));
                    c.covered = !(row == r.start.row && col == r.start.col);
                    if c.covered {
                        c.set_spans(1, 1);
                    }
                }
            }
            self.cell_mut(r.start).set_spans(r.cols(), r.rows());
        } else {
            let (cols, rows) = self.cell(r.start).map_or((1, 1), Cell::spans);
            self.cell_mut(r.start).set_spans(1, 1);
            for row in r.start.row..r.start.row + rows {
                for col in r.start.col..r.start.col + cols {
                    let a = CellAddr::new(col, row);
                    if self.cell(a).is_some_and(|c| c.covered) {
                        self.cell_mut(a).covered = false;
                    }
                }
            }
        }
        self.tidy();
    }

    /// Whether `r` is exactly one merged cell (`XMergeable::getIsMerged`).
    pub fn is_merged(&self, r: Range) -> bool {
        self.cell(r.start).is_some_and(|c| {
            let (cols, rows) = c.spans();
            (cols > 1 || rows > 1) && cols == r.cols() && rows == r.rows()
        })
    }

    /// Every merged area on the sheet.
    pub fn merges(&self) -> Vec<Range> {
        self.cells_with(|c| c.spans() != (1, 1))
            .into_iter()
            .map(|(a, c)| {
                let (cols, rows) = c.spans();
                Range::new(a, CellAddr::new(a.col + cols - 1, a.row + rows - 1))
            })
            .collect()
    }

    /// Every cell, blank or not, that `keep` accepts.
    pub fn cells_with(&self, keep: impl Fn(&Cell) -> bool) -> Vec<(CellAddr, &Cell)> {
        let mut out = Vec::new();
        for (r0, row) in runs::flatten(&self.rows) {
            let cells = runs::flatten(&row.cells);
            if !cells.iter().any(|(_, c)| keep(&c.cell)) {
                continue;
            }
            for dr in 0..row.repeat as u64 {
                for (c0, run) in &cells {
                    if keep(&run.cell) {
                        for dc in 0..run.repeat as u64 {
                            out.push((CellAddr::new((c0 + dc) as u32, (r0 + dr) as u32), &run.cell));
                        }
                    }
                }
            }
        }
        out
    }

    /// How many drawing objects the sheet's draw page holds: those anchored to cells and those
    /// in `table:shapes` (anchored to the page). Notes aren't counted.
    pub fn shape_count(&self) -> usize {
        let on_page: usize = self
            .lead
            .iter()
            .filter_map(|n| match n {
                Node::Element(e) if e.name == "table:shapes" => Some(e.elements().count()),
                _ => None,
            })
            .sum();
        on_page
            + self
                .cells()
                .iter()
                .map(|(_, c)| c.shapes().count())
                .sum::<usize>()
    }

    /// Every cell with a note, as `XSheetAnnotations` lists them.
    pub fn annotations(&self) -> Vec<(CellAddr, &Cell)> {
        self.cells_with(|c| c.annotation.is_some())
    }

    /// Removes what `what` names (see [`flags`]) from every cell in `r`
    /// (`XSheetOperation::clearContents`).
    pub fn clear(&mut self, r: Range, what: u32) {
        for row in r.start.row..=r.end.row {
            let Some(rr) = self.row(row) else { continue };
            // Skip cells the row doesn't store.
            if runs::total(&rr.cells) <= r.start.col as u64 {
                continue;
            }
            for col in r.start.col..=r.end.col {
                let a = CellAddr::new(col, row);
                let Some(c) = self.cell(a) else { break };
                if c.is_bare() {
                    continue;
                }
                clear_cell(self.cell_mut(a), what);
            }
        }
        self.tidy();
    }

    /// Inserts rows, columns or cells at `r` (`XCellRangeMovement::insertCells`). Cells pushed
    /// past the sheet's end are dropped, as AOO drops empty ones (it refuses to push content
    /// off; so does this, returning false and changing nothing).
    pub fn insert(&mut self, r: Range, shift: Shift) -> bool {
        match shift {
            Shift::EntireRows => self.insert_rows(r.start.row, r.rows()),
            Shift::EntireCols => self.insert_cols(r.start.col, r.cols()),
            Shift::Rows => {
                if !self.fits_after_push(r, true) {
                    return false;
                }
                for col in r.start.col..=r.end.col {
                    self.move_column_cells(col, r.start.row, r.rows() as i64);
                }
                self.tidy();
                true
            }
            Shift::Cols => {
                if !self.fits_after_push(r, false) {
                    return false;
                }
                for row in r.start.row..=r.end.row {
                    let rr = self.row_mut(row);
                    runs::insert(
                        &mut rr.cells,
                        r.start.col as u64,
                        CellRun {
                            cell: Cell::default(),
                            repeat: r.cols(),
                        },
                    );
                    runs::truncate(&mut rr.cells, MAX_COL as u64 + 1);
                }
                self.tidy();
                true
            }
        }
    }

    /// Removes rows, columns or cells at `r` (`XCellRangeMovement::removeRange`).
    pub fn remove(&mut self, r: Range, shift: Shift) {
        match shift {
            Shift::EntireRows => self.remove_rows(r.start.row, r.rows()),
            Shift::EntireCols => self.remove_cols(r.start.col, r.cols()),
            Shift::Rows => {
                for col in r.start.col..=r.end.col {
                    self.move_column_cells(col, r.start.row, -(r.rows() as i64));
                }
                self.tidy();
            }
            Shift::Cols => {
                for row in r.start.row..=r.end.row {
                    let rr = self.row_mut(row);
                    if runs::total(&rr.cells) > r.start.col as u64 {
                        runs::remove(&mut rr.cells, r.start.col as u64, r.end.col as u64 + 1);
                    }
                }
                self.tidy();
            }
        }
    }

    /// Whether pushing the cells of `r` down (or right) by its size would push any content off
    /// the sheet.
    fn fits_after_push(&self, r: Range, down: bool) -> bool {
        let n = if down { r.rows() } else { r.cols() };
        self.cells().iter().all(|(a, _)| {
            let inside = if down {
                (r.start.col..=r.end.col).contains(&a.col) && a.row >= r.start.row
            } else {
                (r.start.row..=r.end.row).contains(&a.row) && a.col >= r.start.col
            };
            !inside
                || if down {
                    a.row as u64 + n as u64 <= MAX_ROW as u64
                } else {
                    a.col as u64 + n as u64 <= MAX_COL as u64
                }
        })
    }

    /// Moves the cells of column `col` from row `from` down by `by` rows (up when negative,
    /// dropping the `-by` cells at `from`).
    fn move_column_cells(&mut self, col: u32, from: u32, by: i64) {
        let last = self
            .cells_with(|c| !c.is_bare())
            .iter()
            .filter(|(a, _)| a.col == col && a.row >= from)
            .map(|(a, _)| a.row)
            .max();
        let Some(last) = last else { return };
        let take = |s: &mut Sheet, row: u32| -> Cell {
            match s.cell(CellAddr::new(col, row)) {
                Some(c) if !c.is_bare() => std::mem::take(s.cell_mut(CellAddr::new(col, row))),
                _ => Cell::default(),
            }
        };
        if by > 0 {
            for row in (from..=last).rev() {
                let c = take(self, row);
                let to = row as i64 + by;
                if to <= MAX_ROW as i64 {
                    *self.cell_mut(CellAddr::new(col, to as u32)) = c;
                }
            }
        } else {
            let n = (-by) as u32;
            for row in from..=last {
                let c = take(self, row);
                if row >= from + n {
                    *self.cell_mut(CellAddr::new(col, row - n)) = c;
                }
            }
        }
    }

    /// Inserts `n` empty rows before `at`, like the rows at `at` in style.
    pub fn insert_rows(&mut self, at: u32, n: u32) -> bool {
        let last_used = self.used_range().map(|r| r.end.row);
        if last_used.is_some_and(|l| l >= at && l as u64 + n as u64 > MAX_ROW as u64) {
            return false;
        }
        let template = self.row(at).map(|r| RowRun {
            attrs: r.attrs.clone(),
            repeat: n,
            cells: vec![Item::Run(CellRun {
                cell: Cell::default(),
                repeat: MAX_COL + 1,
            })],
        });
        runs::insert(
            &mut self.rows,
            at as u64,
            template.unwrap_or_else(|| RowRun {
                repeat: n,
                ..blank_row()
            }),
        );
        runs::truncate(&mut self.rows, MAX_ROW as u64 + 1);
        self.tidy();
        true
    }

    pub fn remove_rows(&mut self, at: u32, n: u32) {
        let total = self.row_count();
        runs::remove(&mut self.rows, at as u64, (at as u64 + n as u64).min(total));
        // The sheet keeps its size: empty rows come in at the end.
        let now = self.row_count();
        if now < total {
            let mut filler = blank_row();
            filler.repeat = (total - now) as u32;
            self.rows.push(Item::Run(filler));
        }
        self.tidy();
    }

    /// Inserts `n` empty columns before `at`.
    pub fn insert_cols(&mut self, at: u32, n: u32) -> bool {
        let last_used = self.used_range().map(|r| r.end.col);
        if last_used.is_some_and(|l| l >= at && l as u64 + n as u64 > MAX_COL as u64) {
            return false;
        }
        let template = self
            .column(at)
            .map(|c| ColRun {
                attrs: c.attrs.clone(),
                repeat: n,
            })
            .unwrap_or(ColRun {
                attrs: vec![],
                repeat: n,
            });
        runs::insert(&mut self.columns, at as u64, template);
        runs::truncate(&mut self.columns, MAX_COL as u64 + 1);
        for_each_row(&mut self.rows, &mut |row| {
            if runs::total(&row.cells) > at as u64 {
                runs::insert(
                    &mut row.cells,
                    at as u64,
                    CellRun {
                        cell: Cell::default(),
                        repeat: n,
                    },
                );
                runs::truncate(&mut row.cells, MAX_COL as u64 + 1);
            }
        });
        self.tidy();
        true
    }

    pub fn remove_cols(&mut self, at: u32, n: u32) {
        let total = self.column_count();
        let to = (at as u64 + n as u64).min(total);
        runs::remove(&mut self.columns, at as u64, to);
        let now = self.column_count();
        if now < total {
            self.columns.push(Item::Run(ColRun {
                attrs: vec![],
                repeat: (total - now) as u32,
            }));
        }
        for_each_row(&mut self.rows, &mut |row| {
            let t = runs::total(&row.cells);
            if t > at as u64 {
                runs::remove(&mut row.cells, at as u64, to.min(t));
                let now = runs::total(&row.cells);
                if now < t {
                    row.cells.push(Item::Run(CellRun {
                        cell: Cell::default(),
                        repeat: (t - now) as u32,
                    }));
                }
            }
        });
        self.tidy();
    }

    /// Joins neighbouring identical runs again after an edit.
    pub fn tidy(&mut self) {
        for_each_row(&mut self.rows, &mut |row| runs::merge_neighbours(&mut row.cells));
        runs::merge_neighbours(&mut self.rows);
        runs::merge_neighbours(&mut self.columns);
    }
}

fn clear_cell(c: &mut Cell, what: u32) {
    use crate::cell::CellValue;
    if c.formula().is_some() {
        if what & flags::FORMULA != 0 {
            c.clear_content();
        }
    } else {
        let hit = match c.value() {
            CellValue::Float(_) | CellValue::Percent(_) | CellValue::Currency { .. } | CellValue::Bool(_) => {
                what & flags::VALUE != 0
            }
            CellValue::Date(_) | CellValue::Time(_) => what & flags::DATETIME != 0,
            CellValue::Text(_) => what & flags::STRING != 0,
            CellValue::Empty => what & flags::STRING != 0,
        };
        if hit {
            c.clear_content();
        }
    }
    if what & flags::ANNOTATION != 0 {
        c.annotation = None;
    }
    if what & flags::OBJECTS != 0 {
        c.clear_shapes();
    }
    if what & (flags::HARDATTR | flags::STYLES) != 0 {
        c.set_style(None);
    }
}

fn blank_row() -> RowRun {
    RowRun {
        attrs: vec![],
        repeat: 1,
        cells: vec![Item::Run(CellRun {
            cell: Cell::default(),
            repeat: MAX_COL + 1,
        })],
    }
}

fn for_each_row(items: &mut [Item<RowRun>], f: &mut dyn FnMut(&mut RowRun)) {
    for i in items {
        match i {
            Item::Run(r) => f(r),
            Item::Group(g) => for_each_row(&mut g.items, f),
        }
    }
}

/// A row group as [`Group`] keeps it.
pub type RowGroup = Group<RowRun>;
/// A column group as [`Group`] keeps it.
pub type ColGroup = Group<ColRun>;

#[cfg(test)]
mod tests {
    use super::*;

    fn a(s: &str) -> CellAddr {
        CellAddr::parse(s).unwrap()
    }

    #[test]
    fn cells_live_in_runs() {
        let mut s = Sheet::new("Sheet1");
        s.cell_mut(a("B2")).set_string("x");
        s.cell_mut(a("D5")).set_number(1.0, "1");
        assert_eq!(s.cell(a("B2")).unwrap().text(), "x");
        assert!(s.cell(a("C3")).unwrap().is_blank());
        assert_eq!(s.used_range(), Some(Range::new(a("A1"), a("D5"))));
        assert_eq!(s.row_count(), MAX_ROW as u64 + 1);
        assert_eq!(s.cells().len(), 2);
    }

    #[test]
    fn insert_and_remove_rows_and_columns() {
        let mut s = Sheet::new("S");
        s.cell_mut(a("A1")).set_string("a1");
        s.cell_mut(a("B2")).set_string("b2");
        assert!(s.insert_rows(1, 2));
        assert_eq!(s.cell(a("B4")).unwrap().text(), "b2");
        assert_eq!(s.row_count(), MAX_ROW as u64 + 1);
        assert!(s.insert_cols(0, 1));
        assert_eq!(s.cell(a("B1")).unwrap().text(), "a1");
        assert_eq!(s.cell(a("C4")).unwrap().text(), "b2");
        s.remove_rows(0, 3);
        assert_eq!(s.cell(a("C1")).unwrap().text(), "b2");
        s.remove_cols(0, 2);
        assert_eq!(s.cell(a("A1")).unwrap().text(), "b2");
        assert_eq!(s.column_count(), MAX_COL as u64 + 1);
    }

    #[test]
    fn shifting_cells() {
        let mut s = Sheet::new("S");
        for (i, t) in ["1", "2", "3"].iter().enumerate() {
            s.cell_mut(CellAddr::new(0, i as u32)).set_string(t);
        }
        assert!(s.insert(Range::parse("A2:A2").unwrap(), Shift::Rows));
        assert!(s.cell(a("A2")).unwrap().is_blank());
        assert_eq!(s.cell(a("A3")).unwrap().text(), "2");
        s.remove(Range::parse("A1:A2").unwrap(), Shift::Rows);
        assert_eq!(s.cell(a("A1")).unwrap().text(), "2");
        assert!(s.insert(Range::parse("A1").unwrap(), Shift::Cols));
        assert_eq!(s.cell(a("B1")).unwrap().text(), "2");
    }

    #[test]
    fn merging() {
        let mut s = Sheet::new("S");
        s.cell_mut(a("A1")).set_number(12.0, "12");
        let r = Range::parse("A1:B1").unwrap();
        s.merge(r, true);
        assert!(s.is_merged(r));
        assert!(s.cell(a("B1")).unwrap().covered);
        assert_eq!(s.merges(), vec![r]);
        s.merge(r, false);
        assert!(!s.is_merged(r));
        assert!(!s.cell(a("B1")).unwrap().covered);
    }
}
