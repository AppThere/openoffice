//! The order a cursor travels through a document: the paragraphs of the body and, where a
//! table stands, the paragraphs of its cells row by row, as Writer's cursor keys go through
//! them (`sw/source/core/crsr/crsrsh.cxx`, `SwCrsrShell::Left` / `Right` / `Up` / `Down`).

use crate::edit::{Pos, TextId, cell_name, tables};
use crate::model::{Block, Table, TextDocument, attr};

/// One paragraph in reading order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: TextId,
    pub para: usize,
}

/// Every paragraph of the document in reading order, through table cells.
pub fn lines(doc: &TextDocument) -> Vec<Line> {
    let mut out = Vec::new();
    let mut tables = 0;
    walk(&doc.body, &TextId::Body, &mut 0, &mut tables, &mut out);
    out
}

fn walk(blocks: &[Block], text: &TextId, para: &mut usize, table_no: &mut usize, out: &mut Vec<Line>) {
    for b in blocks {
        match b {
            Block::Para(_) => {
                out.push(Line {
                    text: text.clone(),
                    para: *para,
                });
                *para += 1;
            }
            Block::List(l) => {
                for i in &l.items {
                    walk(&i.blocks, text, para, table_no, out);
                }
            }
            Block::Section(s) => walk(&s.blocks, text, para, table_no, out),
            Block::Table(t) => {
                let me = *table_no;
                *table_no += 1;
                for (r, row) in t.rows().iter().enumerate() {
                    for (c, cell) in row.cells().enumerate() {
                        if cell.covered {
                            // Covered cells hold no text of their own, but nested tables in
                            // them still count in the document's order.
                            count_tables(&cell.blocks, table_no);
                            continue;
                        }
                        let id = TextId::Cell {
                            table: me,
                            cell: cell_name(c, r),
                        };
                        walk(&cell.blocks, &id, &mut 0, table_no, out);
                    }
                }
            }
            Block::Other(_) => {}
        }
    }
}

fn count_tables(blocks: &[Block], n: &mut usize) {
    let mut ignored = Vec::new();
    walk(blocks, &TextId::Body, &mut 0, n, &mut ignored);
}

/// Where a line sits in the list, if anywhere.
pub fn index_of(lines: &[Line], text: &TextId, para: usize) -> Option<usize> {
    lines.iter().position(|l| &l.text == text && l.para == para)
}

/// The cells of a table as a grid: for each row and grid column, the column and row of the
/// cell that covers that place (a spanned cell covers several).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    pub rows: usize,
    pub cols: usize,
    /// `origin[row][col]` = `(col, row)` of the cell shown there.
    pub origin: Vec<Vec<(usize, usize)>>,
}

impl Grid {
    pub fn of(t: &Table) -> Grid {
        let rows = t.rows();
        let cols = rows.iter().map(|r| r.cells().count()).max().unwrap_or(0);
        let mut origin: Vec<Vec<(usize, usize)>> = (0..rows.len())
            .map(|r| (0..cols).map(|c| (c, r)).collect())
            .collect();
        for (r, row) in rows.iter().enumerate() {
            for (c, cell) in row.cells().enumerate() {
                if cell.covered {
                    continue;
                }
                let span = |name: &str| {
                    attr(&cell.attrs, name)
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(1)
                        .max(1)
                };
                let (cs, rs) = (
                    span("table:number-columns-spanned"),
                    span("table:number-rows-spanned"),
                );
                for line in origin.iter_mut().skip(r).take(rs) {
                    for o in line.iter_mut().skip(c).take(cs) {
                        *o = (c, r);
                    }
                }
            }
        }
        Grid {
            rows: rows.len(),
            cols,
            origin,
        }
    }

    /// How many rows and columns the cell at `(col, row)` spans.
    pub fn span(&self, col: usize, row: usize) -> (usize, usize) {
        let mut cs = 0;
        while col + cs < self.cols && self.origin[row][col + cs] == (col, row) {
            cs += 1;
        }
        let mut rs = 0;
        while row + rs < self.rows && self.origin[row + rs][col] == (col, row) {
            rs += 1;
        }
        (cs.max(1), rs.max(1))
    }
}

/// Where a cell text is in its table: `(table, col, row)`.
pub fn cell_place(text: &TextId) -> Option<(usize, usize, usize)> {
    match text {
        TextId::Cell { table, cell } => {
            let (c, r) = crate::edit::parse_cell_name(cell)?;
            Some((*table, c, r))
        }
        TextId::Body => None,
    }
}

/// The line a cursor goes to with the Down key (`up` false) or Up key (`up` true) from
/// paragraph `para` of `text`; `None` at the end of the document. Without laid-out lines, a
/// paragraph counts as one line. Out of a table cell the cursor goes to the cell below or
/// above, and out of the table's last or first row to the text after or before it.
pub fn vertical(doc: &TextDocument, text: &TextId, para: usize, up: bool) -> Option<Line> {
    let all = lines(doc);
    let here = index_of(&all, text, para)?;
    // Inside the same text: the next or previous paragraph.
    let neighbour = if up {
        here.checked_sub(1).map(|i| &all[i])
    } else {
        all.get(here + 1)
    };
    if let Some(n) = neighbour
        && &n.text == text
    {
        return Some(n.clone());
    }
    match cell_place(text) {
        Some((t, c, r)) => {
            let table = *tables(doc).get(t)?;
            let grid = Grid::of(table);
            let (_, rs) = grid.span(c, r);
            let target_row = if up { r.checked_sub(1) } else { Some(r + rs) };
            match target_row.filter(|&row| row < grid.rows) {
                Some(row) => {
                    let (oc, or) = grid.origin[row][c.min(grid.cols - 1)];
                    let id = TextId::Cell {
                        table: t,
                        cell: cell_name(oc, or),
                    };
                    let paras: Vec<&Line> = all.iter().filter(|l| l.text == id).collect();
                    let l = if up { paras.last() } else { paras.first() };
                    l.map(|l| (*l).clone())
                }
                None => {
                    // Leave the table: the first line after its last cell, or the last line
                    // before its first cell.
                    let in_table = |l: &Line| {
                        matches!(cell_place(&l.text), Some((tt, _, _)) if tt == t)
                            || nested_in(doc, &l.text, t)
                    };
                    if up {
                        let first = all.iter().position(in_table)?;
                        first.checked_sub(1).map(|i| all[i].clone())
                    } else {
                        let last = all.iter().rposition(in_table)?;
                        all.get(last + 1).cloned()
                    }
                }
            }
        }
        None => neighbour.map(|n| {
            // Into a table from outside: its first cell going down, the first cell of its
            // last row going up.
            if let Some((t, _, _)) = cell_place(&n.text)
                && up
                && let Some(table) = tables(doc).get(t)
            {
                let grid = Grid::of(table);
                if grid.rows > 0 {
                    let (oc, or) = grid.origin[grid.rows - 1][0];
                    let id = TextId::Cell {
                        table: t,
                        cell: cell_name(oc, or),
                    };
                    if let Some(l) = all.iter().rfind(|l| l.text == id) {
                        return l.clone();
                    }
                }
            }
            n.clone()
        }),
    }
}

/// Whether a text lies in a table nested inside table `t`.
fn nested_in(doc: &TextDocument, text: &TextId, t: usize) -> bool {
    let Some((inner, _, _)) = cell_place(text) else {
        return false;
    };
    if inner <= t {
        return false;
    }
    let all = tables(doc);
    let Some(outer) = all.get(t) else { return false };
    let mut inside = Vec::new();
    for row in outer.rows() {
        for cell in row.cells() {
            collect(&cell.blocks, &mut inside);
        }
    }
    let target = all[inner] as *const Table;
    inside.iter().any(|p| std::ptr::eq(*p, target))
}

fn collect<'a>(blocks: &'a [Block], out: &mut Vec<&'a Table>) {
    for b in blocks {
        match b {
            Block::Table(t) => {
                out.push(t);
                for r in t.rows() {
                    for c in r.cells() {
                        collect(&c.blocks, out);
                    }
                }
            }
            Block::List(l) => l.items.iter().for_each(|i| collect(&i.blocks, out)),
            Block::Section(s) => collect(&s.blocks, out),
            _ => {}
        }
    }
}

/// A place at the start of a line.
pub fn start_of(l: &Line) -> (TextId, Pos) {
    (
        l.text.clone(),
        Pos {
            para: l.para,
            offset: 0,
        },
    )
}
