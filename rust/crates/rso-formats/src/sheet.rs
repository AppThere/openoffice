//! Spreadsheets as CSV and HTML: one sheet as comma-separated values (sc `ScImportExport::Doc2Text`
//! with AOO's default options) and every sheet as an HTML table (sc `ScHTMLExport`, simplified).

use rso_model_sheet::{Cell, CellAddr, CellValue, Sheet, SpreadsheetDocument};

/// What a cell shows. The stored text when the file has one, which is the formatted value
/// Calc wrote; otherwise the number in the General format.
pub fn display_text(cell: &Cell) -> String {
    let text = cell.text();
    if !text.is_empty() {
        return text;
    }
    match cell.value() {
        CellValue::Text(t) => t,
        CellValue::Bool(b) => if b { "TRUE" } else { "FALSE" }.to_string(),
        v => v.number().map(rso_numfmt::general).unwrap_or_default(),
    }
}

fn is_numeric(cell: &Cell) -> bool {
    !matches!(cell.value(), CellValue::Text(_) | CellValue::Empty)
}

/// The cells from A1 to the last cell with content, row by row: `grid[row][col]`. Like
/// `ScDocument::GetCellArea`, merges don't widen the area; covered cells with content count.
fn grid(sheet: &Sheet) -> Vec<Vec<Option<&Cell>>> {
    let cells = sheet.cells();
    let Some(rows) = cells.iter().map(|(a, _)| a.row as usize + 1).max() else {
        return Vec::new();
    };
    let cols = cells.iter().map(|(a, _)| a.col as usize + 1).max().unwrap_or(0);
    let mut g = vec![vec![None; cols]; rows];
    for (a, cell) in cells {
        g[a.row as usize][a.col as usize] = Some(cell);
    }
    g
}

fn csv_field(s: &str, out: &mut String) {
    // AOO quotes a field only when it holds the separator, the quote or a line break.
    if s.contains([',', '"', '\n', '\r']) {
        out.push('"');
        out.push_str(&s.replace('"', "\"\""));
        out.push('"');
    } else {
        out.push_str(s);
    }
}

/// One sheet as CSV: comma separated, text quoted where it must be, lines ending in `\n`,
/// covering the sheet's used area from A1.
pub fn to_csv(sheet: &Sheet) -> String {
    let mut out = String::new();
    for row in grid(sheet) {
        for (i, cell) in row.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            if let Some(cell) = cell
                && !cell.covered
            {
                csv_field(&display_text(cell), &mut out);
            }
        }
        out.push('\n');
    }
    out
}

fn escape(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("<br>"),
            c => out.push(c),
        }
    }
}

/// Every visible sheet as a heading and a table, merged cells as spans.
pub fn to_html(doc: &SpreadsheetDocument, title: &str) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<title>");
    escape(title, &mut out);
    out.push_str("</title>\n</head>\n<body>\n");
    for sheet in &doc.sheets {
        if doc.sheet_visible(&sheet.name) == Some(false) {
            continue;
        }
        out.push_str("<h1>");
        escape(&sheet.name, &mut out);
        out.push_str("</h1>\n<table border=\"1\" cellspacing=\"0\">\n");
        for (r, row) in grid(sheet).iter().enumerate() {
            out.push_str("<tr>");
            for (c, cell) in row.iter().enumerate() {
                let cell = match cell {
                    Some(cell) if cell.covered => continue,
                    Some(cell) => Some(*cell),
                    None if covered_by_merge(sheet, CellAddr::new(c as u32, r as u32)) => continue,
                    None => None,
                };
                out.push_str("<td");
                if let Some(cell) = cell {
                    let (cols, rows) = cell.spans();
                    if cols > 1 {
                        out.push_str(&format!(" colspan=\"{cols}\""));
                    }
                    if rows > 1 {
                        out.push_str(&format!(" rowspan=\"{rows}\""));
                    }
                    if is_numeric(cell) {
                        out.push_str(" align=\"right\"");
                    }
                }
                out.push('>');
                if let Some(cell) = cell {
                    escape(&display_text(cell), &mut out);
                }
                out.push_str("</td>");
            }
            out.push_str("</tr>\n");
        }
        out.push_str("</table>\n");
    }
    out.push_str("</body>\n</html>\n");
    out
}

/// Whether a blank position lies inside another cell's merge (covered cells that hold nothing
/// aren't listed by `Sheet::cells`).
fn covered_by_merge(sheet: &Sheet, a: CellAddr) -> bool {
    sheet.cell(a).is_some_and(|c| c.covered)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_quotes_only_what_needs_it() {
        let mut s = Sheet::new("S");
        s.cell_mut(CellAddr::new(0, 0)).set_string("plain");
        s.cell_mut(CellAddr::new(1, 0)).set_string("a, b");
        s.cell_mut(CellAddr::new(2, 0)).set_string("say \"hi\"");
        s.cell_mut(CellAddr::new(0, 1)).set_number(1.5, "1.50");
        s.cell_mut(CellAddr::new(2, 2)).set_number(0.1, "");
        assert_eq!(to_csv(&s), "plain,\"a, b\",\"say \"\"hi\"\"\"\n1.50,,\n,,0.1\n");
    }
}
