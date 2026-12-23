//! The Table menu and the table toolbar (`sw/source/ui/shells/tabsh.cxx`).

use rso_model_core::Value as MV;
use rso_model_text::edit::{Cursor, Pos, TextId, cell_name};
use serde_json::{Map, Value, json};

use super::{def, failed, flag, invalid, ok, to_json, to_model};
use crate::session::{CellRange, Session};
use crate::{CommandError, CommandSpec};

/// The largest spacing to contents and shadow width the table dialog takes (5 cm).
const MAX_DISTANCE: i64 = 5000;

fn in_table(s: &Session) -> bool {
    s.in_table()
}

pub(crate) fn commands() -> Vec<CommandSpec<Session>> {
    const T: &str = "Table";
    let rows = |id, label, uno| {
        def(id, label, uno, "Table/Insert", |s, p| s.insert_lines(p, true))
            .param("Count", "number", "How many rows (default 1).")
            .param(
                "After",
                "boolean",
                "Below the current row (the default) or above it.",
            )
            .when(in_table)
            .done()
    };
    let cols = |id, label, uno| {
        def(id, label, uno, "Table/Insert", |s, p| s.insert_lines(p, false))
            .param("Count", "number", "How many columns (default 1).")
            .param(
                "After",
                "boolean",
                "After the current column (the default) or before it.",
            )
            .when(in_table)
            .done()
    };
    vec![
        rows("writer.table.insert_rows", "Insert Rows", ".uno:InsertRows"),
        rows(
            "writer.table.insert_rows_dialog",
            "Insert Rows...",
            ".uno:InsertRowDialog",
        ),
        cols(
            "writer.table.insert_columns",
            "Insert Columns",
            ".uno:InsertColumns",
        ),
        cols(
            "writer.table.insert_columns_dialog",
            "Insert Columns...",
            ".uno:InsertColumnDialog",
        ),
        def(
            "writer.table.delete_rows",
            "Delete Rows",
            ".uno:DeleteRows",
            "Table/Delete",
            |s, _| s.delete_lines(true),
        )
        .when(in_table)
        .done(),
        def(
            "writer.table.delete_columns",
            "Delete Columns",
            ".uno:DeleteColumns",
            "Table/Delete",
            |s, _| s.delete_lines(false),
        )
        .when(in_table)
        .done(),
        def(
            "writer.table.delete",
            "Delete Table",
            ".uno:DeleteTable",
            "Table/Delete",
            |s, _| {
                let (t, ..) = s.here("writer.table.delete")?;
                s.drop_table(t, "writer.table.delete")
            },
        )
        .when(in_table)
        .done(),
        def(
            "writer.table.merge",
            "Merge Cells",
            ".uno:MergeCells",
            T,
            |s, _| {
                const ID: &str = "writer.table.merge";
                let Some(r) = s.sel.cells.clone() else {
                    return Err(failed(ID, "select the cells to merge first"));
                };
                let (a, b) = r.bounds();
                s.doc.text.merge_cells(r.table, a, b).map_err(|e| failed(ID, e))?;
                s.goto_cell(r.table, a.0, a.1);
                ok()
            },
        )
        .when(|s| s.sel.cells.is_some())
        .done(),
        def(
            "writer.table.split",
            "Split Cells",
            ".uno:SplitCell",
            T,
            |s, p| {
                const ID: &str = "writer.table.split";
                let amount = p["Amount"].as_u64().unwrap_or(2) as usize;
                if !(2..=99).contains(&amount) {
                    return Err(invalid(
                        ID,
                        "Amount is the number of cells to split into, 2 to 99",
                    ));
                }
                let horizontal = p["Horizontal"].as_bool().unwrap_or(true);
                let (t, col, row) = s.here(ID)?;
                s.doc
                    .text
                    .split_cell(t, col, row, amount, !horizontal)
                    .map_err(|e| failed(ID, e))?;
                s.goto_cell(t, col, row);
                ok()
            },
        )
        .param("Amount", "number", "How many cells to split into (default 2).")
        .param(
            "Horizontal",
            "boolean",
            "Stack the new cells (the default), or put them side by side.",
        )
        .param(
            "Proportional",
            "boolean",
            "Split into equal sizes (always the case here).",
        )
        .when(in_table)
        .done(),
        def(
            "writer.table.split_table",
            "Split Table",
            ".uno:SplitTable",
            T,
            |s, _| {
                const ID: &str = "writer.table.split_table";
                let (t, _, row) = s.here(ID)?;
                if row == 0 {
                    return Err(failed(
                        ID,
                        "the cursor is in the first row, so there is nothing to split off",
                    ));
                }
                let new = s.doc.text.split_table(t, row).map_err(|e| failed(ID, e))?;
                s.goto_cell(new, 0, 0);
                ok()
            },
        )
        .param(
            "Type",
            "number",
            "How headings go to the new table (only plain splits are made here).",
        )
        .when(in_table)
        .done(),
        def(
            "writer.table.select_row",
            "Select Row",
            ".uno:EntireRow",
            "Table/Select",
            |s, _| {
                let (t, _, row) = s.here("writer.table.select_row")?;
                let last = s.grid_cols(t).saturating_sub(1);
                s.select_cells(t, (0, row), (last, row));
                ok()
            },
        )
        .when(in_table)
        .done(),
        def(
            "writer.table.select_column",
            "Select Column",
            ".uno:EntireColumn",
            "Table/Select",
            |s, _| {
                let (t, col, _) = s.here("writer.table.select_column")?;
                let last = s.doc.text.table_rows(t).saturating_sub(1);
                s.select_cells(t, (col, 0), (col, last));
                ok()
            },
        )
        .when(in_table)
        .done(),
        def(
            "writer.table.select_cell",
            "Select Cell",
            ".uno:EntireCell",
            "Table/Select",
            |s, _| {
                let (t, col, row) = s.here("writer.table.select_cell")?;
                s.select_cells(t, (col, row), (col, row));
                ok()
            },
        )
        .when(in_table)
        .done(),
        def(
            "writer.table.select",
            "Select Table",
            ".uno:SelectTable",
            "Table/Select",
            |s, _| {
                let (t, ..) = s.here("writer.table.select")?;
                let last_col = s.grid_cols(t).saturating_sub(1);
                let last_row = s.doc.text.table_rows(t).saturating_sub(1);
                s.select_cells(t, (0, 0), (last_col, last_row));
                ok()
            },
        )
        .when(in_table)
        .done(),
        def(
            "writer.table.to_text",
            "Table to Text",
            ".uno:ConvertTableToText",
            "Table/Convert",
            |s, p| {
                const ID: &str = "writer.table.to_text";
                let (t, ..) = s.here(ID)?;
                let delim = p["Delimiter"].as_str().unwrap_or("\t");
                let (text, first, _) = s.doc.text.table_to_text(t, delim).map_err(|e| failed(ID, e))?;
                s.set_cursor(Cursor {
                    text,
                    anchor: Pos {
                        para: first,
                        offset: 0,
                    },
                    point: Pos {
                        para: first,
                        offset: 0,
                    },
                });
                ok()
            },
        )
        .param(
            "Delimiter",
            "string",
            "What goes between the cells' text (default a tab).",
        )
        .when(in_table)
        .done(),
        def(
            "writer.table.from_text",
            "Text to Table",
            ".uno:ConvertTextToTable",
            "Table/Convert",
            |s, p| {
                const ID: &str = "writer.table.from_text";
                let delim = p["Delimiter"]
                    .as_str()
                    .and_then(|d| d.chars().next())
                    .unwrap_or('\t');
                let c = s.sel.cursor.clone();
                if c.is_collapsed() {
                    return Err(failed(ID, "select the paragraphs to convert first"));
                }
                let (a, b) = c.range();
                let t = s
                    .doc
                    .text
                    .text_to_table(&c.text, a.para, b.para, delim)
                    .map_err(|e| failed(ID, e))?;
                s.goto_cell(t, 0, 0);
                ok()
            },
        )
        .param(
            "Delimiter",
            "string",
            "The character that separates cells (default a tab).",
        )
        .when(|s| !s.in_table() && !s.sel.cursor.is_collapsed())
        .done(),
        def(
            "writer.table.row_height",
            "Row Height",
            ".uno:SetRowHeight",
            T,
            |s, p| {
                const ID: &str = "writer.table.row_height";
                let (t, _, row) = s.here(ID)?;
                let rows = s.selected_rows(t, row);
                if let Some(h) = p["Height"].as_i64() {
                    if h <= 0 {
                        return Err(invalid(ID, "Height must be more than 0"));
                    }
                    for r in rows.clone() {
                        s.doc
                            .text
                            .set_row_property(t, r, "Height", &MV::Int(h))
                            .map_err(|e| failed(ID, e))?;
                    }
                }
                let h = s
                    .doc
                    .text
                    .row_property(t, *rows.start(), "Height")
                    .map_err(|e| failed(ID, e))?;
                Ok(json!({ "Height": to_json(&h) }))
            },
        )
        .param(
            "Height",
            "number",
            "The height in 1/100 mm; leave out to read it.",
        )
        .when(in_table)
        .done(),
        def(
            "writer.table.column_width",
            "Column Width",
            ".uno:SetColumnWidth",
            T,
            |s, p| {
                const ID: &str = "writer.table.column_width";
                let (t, col, _) = s.here(ID)?;
                if let Some(w) = p["Width"].as_i64() {
                    s.doc
                        .text
                        .set_column_width(t, col, w)
                        .map_err(|e| invalid(ID, e))?;
                }
                let w = s.doc.text.column_width(t, col).map_err(|e| failed(ID, e))?;
                Ok(json!({ "Width": w }))
            },
        )
        .param("Width", "number", "The width in 1/100 mm; leave out to read it.")
        .when(in_table)
        .done(),
        def(
            "writer.table.properties",
            "Table Properties",
            ".uno:TableDialog",
            T,
            table_dialog,
        )
        .param(
            "BorderLine",
            "object",
            "A line for every border: Color, InnerLineWidth, OuterLineWidth, LineDistance.",
        )
        .param(
            "Distance",
            "number",
            "Spacing to contents on all four sides, in 1/100 mm.",
        )
        .param(
            "LeftDistance",
            "number",
            "Spacing to contents on the left, in 1/100 mm.",
        )
        .param("RightDistance", "number", "Spacing to contents on the right.")
        .param("TopDistance", "number", "Spacing to contents at the top.")
        .param("BottomDistance", "number", "Spacing to contents at the bottom.")
        .param(
            "Shadow",
            "object",
            "The table's shadow: Location, ShadowWidth, Color.",
        )
        .param(
            "Properties",
            "object",
            "Other table properties by their API names, such as HoriOrient or BackColor.",
        )
        .when(in_table)
        .done(),
        def(
            "writer.table.repeat_heading",
            "Repeat Heading",
            ".uno:HeadingRowsRepeat",
            T,
            |s, p| {
                const ID: &str = "writer.table.repeat_heading";
                let (t, ..) = s.here(ID)?;
                let on = match p["HeadingRowsRepeat"].as_bool() {
                    Some(b) => b,
                    None => !matches!(s.doc.text.table_property(t, "RepeatHeadline"), Ok(MV::Bool(true))),
                };
                s.doc
                    .text
                    .set_table_property(t, "RepeatHeadline", &MV::Bool(on))
                    .map_err(|e| failed(ID, e))?;
                Ok(json!({ "on": on }))
            },
        )
        .param("HeadingRowsRepeat", "boolean", "On or off; leave out to switch.")
        .when(in_table)
        .done(),
        def(
            "writer.table.distribute_columns",
            "Distribute Columns Evenly",
            ".uno:DistributeColumns",
            T,
            |s, _| {
                const ID: &str = "writer.table.distribute_columns";
                let (t, col, _) = s.here(ID)?;
                let cols: Vec<usize> = match &s.sel.cells {
                    Some(r) if r.table == t => {
                        let ((c0, _), (c1, _)) = r.bounds();
                        (c0..=c1).collect()
                    }
                    _ => (0..s.doc.text.table_columns(t)).collect(),
                };
                let _ = col;
                let widths: Vec<i64> = cols
                    .iter()
                    .map(|&c| s.doc.text.column_width(t, c))
                    .collect::<Result<_, _>>()
                    .map_err(|e| failed(ID, e))?;
                let each = widths.iter().sum::<i64>() / cols.len().max(1) as i64;
                // Setting each but the last takes the difference from the next, so the last ends right.
                for &c in cols.iter().take(cols.len().saturating_sub(1)) {
                    s.doc
                        .text
                        .set_column_width(t, c, each)
                        .map_err(|e| failed(ID, e))?;
                }
                ok()
            },
        )
        .when(in_table)
        .done(),
        def(
            "writer.table.distribute_rows",
            "Distribute Rows Evenly",
            ".uno:DistributeRows",
            T,
            |s, _| {
                const ID: &str = "writer.table.distribute_rows";
                let (t, _, row) = s.here(ID)?;
                let rows = match &s.sel.cells {
                    Some(r) if r.table == t => s.selected_rows(t, row),
                    _ => 0..=s.doc.text.table_rows(t).saturating_sub(1),
                };
                let tallest = rows
                    .clone()
                    .filter_map(|r| {
                        s.doc
                            .text
                            .row_property(t, r, "Height")
                            .ok()
                            .and_then(|v| v.as_int())
                    })
                    .max()
                    .unwrap_or(0);
                if tallest > 0 {
                    for r in rows {
                        s.doc
                            .text
                            .set_row_property(t, r, "Height", &MV::Int(tallest))
                            .map_err(|e| failed(ID, e))?;
                    }
                }
                ok()
            },
        )
        .when(in_table)
        .done(),
        def("writer.table.next_cell", "Next Cell", "", T, |s, _| {
            s.step_cell(true)
        })
        .key("Tab")
        .when(in_table)
        .done(),
        def("writer.table.prev_cell", "Previous Cell", "", T, |s, _| {
            s.step_cell(false)
        })
        .key("Shift+Tab")
        .when(in_table)
        .done(),
    ]
}

/// Table > Properties, the Borders page and the rest: sets what is given, then returns what
/// the dialog shows.
fn table_dialog(s: &mut Session, p: &Value) -> Result<Value, CommandError> {
    const ID: &str = "writer.table.properties";
    let (t, ..) = s.here(ID)?;
    let cells = s.doc.text.cell_names(t);
    if let Some(line) = p.get("BorderLine") {
        if !line.is_object() {
            return Err(invalid(ID, "BorderLine must be an object"));
        }
        let line = to_model(line);
        for cell in &cells {
            for side in ["TopBorder", "BottomBorder", "LeftBorder", "RightBorder"] {
                s.doc
                    .text
                    .set_cell_property(t, cell, side, &line)
                    .map_err(|e| failed(ID, e))?;
            }
        }
    }
    let all = p["Distance"].as_i64();
    for (arg, prop) in [
        ("LeftDistance", "LeftBorderDistance"),
        ("RightDistance", "RightBorderDistance"),
        ("TopDistance", "TopBorderDistance"),
        ("BottomDistance", "BottomBorderDistance"),
    ] {
        if let Some(d) = p[arg].as_i64().or(all) {
            let d = d.clamp(0, MAX_DISTANCE);
            for cell in &cells {
                s.doc
                    .text
                    .set_cell_property(t, cell, prop, &MV::Int(d))
                    .map_err(|e| failed(ID, e))?;
            }
        }
    }
    if let Some(shadow) = p.get("Shadow") {
        let Some(o) = shadow.as_object() else {
            return Err(invalid(ID, "Shadow must be an object"));
        };
        let width = o
            .get("ShadowWidth")
            .and_then(Value::as_i64)
            .unwrap_or(176)
            .clamp(0, MAX_DISTANCE);
        let v = MV::Struct(vec![
            (
                "Location".into(),
                MV::Int(o.get("Location").and_then(Value::as_i64).unwrap_or(4)),
            ),
            ("ShadowWidth".into(), MV::Int(width)),
            ("IsTransparent".into(), MV::Bool(flag(shadow, "IsTransparent"))),
            (
                "Color".into(),
                MV::Int(o.get("Color").and_then(Value::as_i64).unwrap_or(0x808080)),
            ),
        ]);
        s.doc
            .text
            .set_table_property(t, "ShadowFormat", &v)
            .map_err(|e| failed(ID, e))?;
    }
    if let Some(props) = p.get("Properties") {
        let Some(props) = props.as_object() else {
            return Err(invalid(ID, "Properties must be an object"));
        };
        for (k, v) in props {
            let r = if k == "Name" || k == "TableName" {
                let name = v.as_str().unwrap_or_default();
                s.doc.text.set_table_name(t, name)
            } else {
                s.doc.text.set_table_property(t, k, &to_model(v))
            };
            r.map_err(|e| invalid(ID, e))?;
        }
    }
    // What the dialog shows.
    let first = cells.first().cloned().unwrap_or_else(|| "A1".into());
    let mut out = Map::new();
    for name in [
        "Name",
        "HoriOrient",
        "BackColor",
        "RepeatHeadline",
        "ShadowFormat",
    ] {
        if let Ok(v) = s.doc.text.table_property(t, name) {
            out.insert(name.into(), to_json(&v));
        }
    }
    if let Ok(v) = s.doc.text.cell_property(t, &first, "TopBorder") {
        out.insert("BorderLine".into(), to_json(&v));
    }
    let mut dists = Vec::new();
    for (key, prop) in [
        ("LeftDistance", "LeftBorderDistance"),
        ("RightDistance", "RightBorderDistance"),
        ("TopDistance", "TopBorderDistance"),
        ("BottomDistance", "BottomBorderDistance"),
    ] {
        let v = s
            .doc
            .text
            .cell_property(t, &first, prop)
            .map_err(|e| failed(ID, e))?;
        dists.push(v.as_int().unwrap_or(0));
        out.insert(key.into(), to_json(&v));
    }
    out.insert(
        "SynchronizeDistances".into(),
        json!(dists.windows(2).all(|w| w[0] == w[1])),
    );
    Ok(Value::Object(out))
}

impl Session {
    /// The table and grid cell the cursor is in.
    fn here(&self, id: &str) -> Result<(usize, usize, usize), CommandError> {
        self.cell_position()
            .ok_or_else(|| failed(id, "the cursor isn't in a table"))
    }

    fn grid_cols(&self, t: usize) -> usize {
        self.doc.text.table_grid(t).map_or(0, |g| g.cols)
    }

    pub(crate) fn goto_cell(&mut self, t: usize, col: usize, row: usize) {
        let names = self.doc.text.cell_names(t);
        let want = cell_name(col, row);
        let cell = if names.contains(&want) {
            want
        } else {
            // A covered or missing cell: the cell shown there, or the table's first.
            self.doc
                .text
                .table_grid(t)
                .and_then(|g| g.origin.get(row).and_then(|r| r.get(col)).copied())
                .map(|(c, r)| cell_name(c, r))
                .filter(|n| names.contains(n))
                .or_else(|| names.first().cloned())
                .unwrap_or_else(|| "A1".into())
        };
        self.set_cursor(Cursor::new(TextId::Cell { table: t, cell }));
    }

    fn select_cells(&mut self, t: usize, anchor: (usize, usize), point: (usize, usize)) {
        self.goto_cell(t, anchor.0, anchor.1);
        self.sel.cells = Some(CellRange {
            table: t,
            anchor,
            point,
        });
    }

    fn selected_rows(&self, t: usize, row: usize) -> std::ops::RangeInclusive<usize> {
        match &self.sel.cells {
            Some(r) if r.table == t => {
                let ((_, r0), (_, r1)) = r.bounds();
                r0..=r1
            }
            _ => row..=row,
        }
    }

    fn insert_lines(&mut self, p: &Value, rows: bool) -> Result<Value, CommandError> {
        let id = if rows {
            "writer.table.insert_rows"
        } else {
            "writer.table.insert_columns"
        };
        let n = p["Count"].as_u64().unwrap_or(1) as usize;
        if n == 0 || n > 99 {
            return Err(invalid(id, "Count must be 1 to 99"));
        }
        let after = p["After"].as_bool().unwrap_or(true);
        let (t, col, row) = self.here(id)?;
        let (lo, hi) = match &self.sel.cells {
            Some(r) if r.table == t => {
                let (a, b) = r.bounds();
                if rows { (a.1, b.1) } else { (a.0, b.0) }
            }
            _ => {
                if rows {
                    (row, row)
                } else {
                    (col, col)
                }
            }
        };
        let at = if after { hi + 1 } else { lo };
        if rows {
            self.doc.text.insert_rows(t, at, n).map_err(|e| failed(id, e))?;
        } else {
            self.doc
                .text
                .insert_columns(t, at, n)
                .map_err(|e| failed(id, e))?;
        }
        // The cursor stays in its cell, which moves along when the new lines come before it.
        let (c, r) = match (rows, after) {
            (true, false) => (col, row + n),
            (false, false) => (col + n, row),
            _ => (col, row),
        };
        self.goto_cell(t, c, r);
        ok()
    }

    fn delete_lines(&mut self, rows: bool) -> Result<Value, CommandError> {
        let id = if rows {
            "writer.table.delete_rows"
        } else {
            "writer.table.delete_columns"
        };
        let (t, col, row) = self.here(id)?;
        let (lo, hi) = match &self.sel.cells {
            Some(r) if r.table == t => {
                let (a, b) = r.bounds();
                if rows { (a.1, b.1) } else { (a.0, b.0) }
            }
            _ => {
                if rows {
                    (row, row)
                } else {
                    (col, col)
                }
            }
        };
        let total = if rows {
            self.doc.text.table_rows(t)
        } else {
            self.grid_cols(t)
        };
        if lo == 0 && hi + 1 >= total {
            return self.drop_table(t, id);
        }
        if rows {
            self.doc
                .text
                .remove_rows(t, lo, hi - lo + 1)
                .map_err(|e| failed(id, e))?;
            let left = self.doc.text.table_rows(t);
            self.goto_cell(t, col, lo.min(left - 1));
        } else {
            self.doc
                .text
                .remove_columns(t, lo, hi - lo + 1)
                .map_err(|e| failed(id, e))?;
            let left = self.grid_cols(t);
            self.goto_cell(t, lo.min(left - 1), row);
        }
        ok()
    }

    fn drop_table(&mut self, t: usize, id: &str) -> Result<Value, CommandError> {
        let (text, at) = self.doc.text.delete_table(t).map_err(|e| failed(id, e))?;
        self.set_cursor(Cursor {
            text,
            anchor: at,
            point: at,
        });
        ok()
    }

    /// Tab and Shift+Tab: the next or previous cell, row by row. Tab in the last cell adds a
    /// row, as Writer does.
    fn step_cell(&mut self, forward: bool) -> Result<Value, CommandError> {
        const ID: &str = "writer.table.next_cell";
        let (t, ..) = self.here(ID)?;
        let names = self.doc.text.cell_names(t);
        let TextId::Cell { cell, .. } = &self.sel.cursor.text else {
            return ok();
        };
        let i = names.iter().position(|n| n == cell).unwrap_or(0);
        let next = if forward {
            if i + 1 == names.len() {
                let rows = self.doc.text.table_rows(t);
                self.doc.text.insert_rows(t, rows, 1).map_err(|e| failed(ID, e))?;
                self.goto_cell(t, 0, rows);
                return ok();
            }
            i + 1
        } else if i == 0 {
            return ok();
        } else {
            i - 1
        };
        let cell = names[next].clone();
        let text = TextId::Cell { table: t, cell };
        let last = self.para_count(&text).saturating_sub(1);
        let end = Pos {
            para: last,
            offset: self.para_len(&text, last),
        };
        // Writer selects the whole content of the cell it moves to.
        self.set_cursor(Cursor {
            text,
            anchor: Pos::default(),
            point: end,
        });
        ok()
    }
}
