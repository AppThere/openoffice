//! Cell and range addresses: A1 names, and the forms ODF writes in attributes
//! (`Sheet1.A1:Sheet1.B2`, `'My sheet'.$A$1`).
//!
//! Ported in spirit from `main/sc/source/core/tool/address.cxx`.

use std::fmt;

/// The last column AOO 4 has: `AMJ`, 1024 columns.
pub const MAX_COL: u32 = 1023;
/// The last row AOO 4 has: 1,048,576 rows.
pub const MAX_ROW: u32 = 1_048_575;

/// A cell on a sheet, counted from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellAddr {
    pub row: u32,
    pub col: u32,
}

impl CellAddr {
    pub const fn new(col: u32, row: u32) -> Self {
        CellAddr { row, col }
    }

    /// Parses `A1` or `$A$1`.
    pub fn parse(s: &str) -> Option<Self> {
        let (col, row, rest) = parse_cell(s.as_bytes())?;
        rest.is_empty().then_some(CellAddr { col, row })
    }
}

impl fmt::Display for CellAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", column_name(self.col), self.row + 1)
    }
}

/// A rectangle of cells on one sheet, both corners included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Range {
    pub start: CellAddr,
    pub end: CellAddr,
}

impl Range {
    /// The range between two corners, in either order.
    pub fn new(a: CellAddr, b: CellAddr) -> Self {
        Range {
            start: CellAddr::new(a.col.min(b.col), a.row.min(b.row)),
            end: CellAddr::new(a.col.max(b.col), a.row.max(b.row)),
        }
    }

    pub fn cell(a: CellAddr) -> Self {
        Range { start: a, end: a }
    }

    pub fn contains(&self, a: CellAddr) -> bool {
        (self.start.col..=self.end.col).contains(&a.col) && (self.start.row..=self.end.row).contains(&a.row)
    }

    pub fn cols(&self) -> u32 {
        self.end.col - self.start.col + 1
    }

    pub fn rows(&self) -> u32 {
        self.end.row - self.start.row + 1
    }

    /// Parses `A1:B2` or `A1`.
    pub fn parse(s: &str) -> Option<Self> {
        match s.split_once(':') {
            Some((a, b)) => Some(Range::new(CellAddr::parse(a)?, CellAddr::parse(b)?)),
            None => CellAddr::parse(s).map(Range::cell),
        }
    }
}

impl fmt::Display for Range {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.start == self.end {
            write!(f, "{}", self.start)
        } else {
            write!(f, "{}:{}", self.start, self.end)
        }
    }
}

/// `A` for column 0, `Z` for 25, `AA` for 26.
pub fn column_name(col: u32) -> String {
    let mut n = col as u64 + 1;
    let mut out = Vec::new();
    while n > 0 {
        let r = ((n - 1) % 26) as u8;
        out.push(b'A' + r);
        n = (n - 1) / 26;
    }
    out.reverse();
    String::from_utf8(out).expect("ASCII")
}

/// Reads `$A$1` at the start of `s`: column, row and what follows. Columns past [`MAX_COL`] and
/// rows past [`MAX_ROW`] aren't addresses.
pub fn parse_cell(s: &[u8]) -> Option<(u32, u32, &[u8])> {
    let mut i = 0;
    if s.first() == Some(&b'$') {
        i += 1;
    }
    let mut col: u64 = 0;
    let letters = i;
    while i < s.len() && s[i].is_ascii_alphabetic() {
        col = col * 26 + (s[i].to_ascii_uppercase() - b'A' + 1) as u64;
        i += 1;
        if i - letters > 3 {
            return None;
        }
    }
    if i == letters {
        return None;
    }
    if s.get(i) == Some(&b'$') {
        i += 1;
    }
    let digits = i;
    let mut row: u64 = 0;
    while i < s.len() && s[i].is_ascii_digit() {
        row = row * 10 + (s[i] - b'0') as u64;
        i += 1;
        if i - digits > 7 {
            return None;
        }
    }
    if i == digits || row == 0 {
        return None;
    }
    let (col, row) = (col - 1, row - 1);
    if col > MAX_COL as u64 || row > MAX_ROW as u64 {
        return None;
    }
    Some((col as u32, row as u32, &s[i..]))
}

/// An address as ODF writes it in attributes such as `table:end-cell-address` and
/// `table:target-range-address`: an optional sheet name, a dot, and a cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetCell {
    pub sheet: Option<String>,
    pub cell: CellAddr,
}

/// Parses `Sheet1.A1`, `'My sheet'.$B$2` or `.A1`.
pub fn parse_odf_cell(s: &str) -> Option<SheetCell> {
    let s = s.trim();
    let (sheet, cell) = split_sheet(s)?;
    Some(SheetCell {
        sheet,
        cell: CellAddr::parse(cell)?,
    })
}

/// Parses an ODF range address, `Sheet1.A1:Sheet1.B2` or `Sheet1.A1:.B2`; a single cell is a
/// one-cell range. Returns the first corner's sheet.
pub fn parse_odf_range(s: &str) -> Option<(Option<String>, Range)> {
    let s = s.trim();
    let (a, b) = match split_range(s) {
        Some((a, b)) => (a, Some(b)),
        None => (s, None),
    };
    let first = parse_odf_cell(a)?;
    let end = match b {
        Some(b) => parse_odf_cell(b)?.cell,
        None => first.cell,
    };
    Some((first.sheet, Range::new(first.cell, end)))
}

/// Writes a sheet name the way ODF addresses need it: quoted when it holds anything but letters,
/// digits and `_`.
pub fn quote_sheet(name: &str) -> String {
    if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        name.to_string()
    } else {
        format!("'{}'", name.replace('\'', "''"))
    }
}

/// `Sheet1.A1` for a cell, quoting the sheet name where needed.
pub fn odf_cell(sheet: &str, cell: CellAddr) -> String {
    format!("{}.{}", quote_sheet(sheet), cell)
}

/// `Sheet1.A1:Sheet1.B2` for a range.
pub fn odf_range(sheet: &str, r: Range) -> String {
    format!("{}:{}", odf_cell(sheet, r.start), odf_cell(sheet, r.end))
}

fn split_sheet(s: &str) -> Option<(Option<String>, &str)> {
    let s = s.strip_prefix('$').unwrap_or(s);
    if let Some(rest) = s.strip_prefix('\'') {
        // 'it''s'.A1
        let mut name = String::new();
        let mut chars = rest.char_indices();
        while let Some((i, c)) = chars.next() {
            if c == '\'' {
                if rest[i + 1..].starts_with('\'') {
                    name.push('\'');
                    chars.next();
                    continue;
                }
                let after = rest[i + 1..].strip_prefix('.')?;
                return Some((Some(name), after));
            }
            name.push(c);
        }
        return None;
    }
    match s.rfind('.') {
        Some(0) => Some((None, &s[1..])),
        Some(i) => Some((Some(s[..i].to_string()), &s[i + 1..])),
        None => Some((None, s)),
    }
}

/// Splits `a:b` at the colon that isn't inside a quoted sheet name.
fn split_range(s: &str) -> Option<(&str, &str)> {
    let mut quoted = false;
    for (i, c) in s.char_indices() {
        match c {
            '\'' => quoted = !quoted,
            ':' if !quoted => return Some((&s[..i], &s[i + 1..])),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_names() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(1023), "AMJ");
    }

    #[test]
    fn cells_and_ranges() {
        assert_eq!(CellAddr::parse("$B$3"), Some(CellAddr::new(1, 2)));
        assert_eq!(CellAddr::parse("AMK1"), None);
        assert_eq!(CellAddr::parse("A0"), None);
        assert_eq!(Range::parse("B2:A1").unwrap().to_string(), "A1:B2");
    }

    #[test]
    fn odf_addresses() {
        let (sheet, r) = parse_odf_range("'it''s'.A1:'it''s'.C4").unwrap();
        assert_eq!(sheet.as_deref(), Some("it's"));
        assert_eq!(r, Range::new(CellAddr::new(0, 0), CellAddr::new(2, 3)));
        assert_eq!(parse_odf_cell("Sheet1.$B$2").unwrap().cell, CellAddr::new(1, 1));
        assert_eq!(odf_range("My sheet", r), "'My sheet'.A1:'My sheet'.C4");
    }
}
