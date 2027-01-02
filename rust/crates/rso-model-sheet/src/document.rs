//! A whole spreadsheet: its sheets, and the styles and settings parts around them.
//!
//! Ported in spirit from `main/sc/source/core/data/document.cxx` (sheets) and
//! `main/sc/source/ui/unoobj/cellsuno.cxx`, `docuno.cxx` (the properties the UNO tests use).

use rso_model_core::{Element, Node, Value, XmlDocument, props};

use crate::address::{CellAddr, Range};
use crate::props as cellprops;
use crate::sheet::Sheet;

/// Why an edit was refused.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SheetError {
    #[error("there is no sheet {0}")]
    NoSheet(String),
    #[error("a sheet called `{0}` already exists")]
    Duplicate(String),
    #[error("a sheet name can't be empty or hold any of []*?:/\\")]
    BadName,
    #[error("the last visible sheet can't be removed or hidden")]
    LastSheet,
    #[error(transparent)]
    Prop(#[from] props::PropError),
}

/// A spreadsheet document. `content` is `content.xml` with the sheets taken out of
/// `office:spreadsheet`; `sheet_pos` is where among that element's children they go back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpreadsheetDocument {
    pub sheets: Vec<Sheet>,
    pub content: XmlDocument,
    pub sheet_pos: usize,
    pub styles: XmlDocument,
    pub meta: Option<XmlDocument>,
}

/// Characters AOO doesn't allow in a sheet name (`ScDocument::ValidTabName`).
const BAD_NAME_CHARS: &[char] = &['[', ']', '*', '?', ':', '/', '\\'];

impl SpreadsheetDocument {
    pub fn sheet_index(&self, name: &str) -> Option<usize> {
        self.sheets.iter().position(|s| s.name == name)
    }

    pub fn sheet(&self, name: &str) -> Option<&Sheet> {
        self.sheets.iter().find(|s| s.name == name)
    }

    pub fn sheet_mut(&mut self, name: &str) -> Option<&mut Sheet> {
        self.sheets.iter_mut().find(|s| s.name == name)
    }

    fn check_new_name(&self, name: &str) -> Result<(), SheetError> {
        if name.is_empty() || name.contains(BAD_NAME_CHARS) || name.starts_with('\'') || name.ends_with('\'')
        {
            return Err(SheetError::BadName);
        }
        if self.sheet_index(name).is_some() {
            return Err(SheetError::Duplicate(name.into()));
        }
        Ok(())
    }

    /// Inserts a new, empty sheet at `index` (clamped to the end), as
    /// `XSpreadsheets::insertNewByName` does. It takes the first sheet's table style, so it
    /// shows and prints like the others.
    pub fn insert_sheet(&mut self, name: &str, index: usize) -> Result<(), SheetError> {
        self.check_new_name(name)?;
        let mut s = Sheet::new(name);
        if let Some(style) = self.default_table_style() {
            s.set_attr("table:style-name", Some(&style));
        }
        let at = index.min(self.sheets.len());
        self.sheets.insert(at, s);
        Ok(())
    }

    /// A visible table style to give new sheets: the first visible sheet's.
    fn default_table_style(&self) -> Option<String> {
        self.sheets
            .iter()
            .find(|s| self.sheet_visible_of(s))
            .and_then(|s| s.style().map(str::to_string))
    }

    /// Removes a sheet (`removeByName`). The last sheet can't go.
    pub fn remove_sheet(&mut self, name: &str) -> Result<Sheet, SheetError> {
        let i = self
            .sheet_index(name)
            .ok_or_else(|| SheetError::NoSheet(name.into()))?;
        if self.sheets.len() == 1 {
            return Err(SheetError::LastSheet);
        }
        Ok(self.sheets.remove(i))
    }

    pub fn rename_sheet(&mut self, from: &str, to: &str) -> Result<(), SheetError> {
        if from == to {
            return Ok(());
        }
        self.check_new_name(to)?;
        let s = self
            .sheet_mut(from)
            .ok_or_else(|| SheetError::NoSheet(from.into()))?;
        s.rename(to);
        Ok(())
    }

    /// Moves a sheet so it ends up before the sheet now at `index` (`moveByName`): `index` counts
    /// positions before the move, as AOO's API does.
    pub fn move_sheet(&mut self, name: &str, index: usize) -> Result<(), SheetError> {
        let i = self
            .sheet_index(name)
            .ok_or_else(|| SheetError::NoSheet(name.into()))?;
        let s = self.sheets.remove(i);
        let to = if index > i { index - 1 } else { index };
        self.sheets.insert(to.min(self.sheets.len()), s);
        Ok(())
    }

    /// Copies a sheet under a new name before the sheet now at `index` (`copyByName`).
    pub fn copy_sheet(&mut self, name: &str, copy: &str, index: usize) -> Result<(), SheetError> {
        self.check_new_name(copy)?;
        let mut s = self
            .sheet(name)
            .ok_or_else(|| SheetError::NoSheet(name.into()))?
            .clone();
        s.rename(copy);
        self.sheets.insert(index.min(self.sheets.len()), s);
        Ok(())
    }

    /// `office:automatic-styles` in `content.xml`.
    pub fn automatic_styles(&self) -> Option<&Element> {
        self.content.root.child("office:automatic-styles")
    }

    fn automatic_styles_mut(&mut self) -> &mut Element {
        self.content.root.child_or_insert("office:automatic-styles")
    }

    /// An automatic style in `content.xml`, by name and family.
    pub fn automatic_style(&self, family: &str, name: &str) -> Option<&Element> {
        self.automatic_styles()?.elements().find(|e| {
            e.is("style:style")
                && e.attr("style:name") == Some(name)
                && e.attr("style:family") == Some(family)
        })
    }

    /// A named style in `styles.xml` (`office:styles`), by name and family.
    pub fn named_style(&self, family: &str, name: &str) -> Option<&Element> {
        self.styles.root.child("office:styles")?.elements().find(|e| {
            e.is("style:style")
                && e.attr("style:name") == Some(name)
                && e.attr("style:family") == Some(family)
        })
    }

    /// The `style:default-style` for a family in `styles.xml`.
    pub fn default_style(&self, family: &str) -> Option<&Element> {
        self.styles
            .root
            .child("office:styles")?
            .elements()
            .find(|e| e.is("style:default-style") && e.attr("style:family") == Some(family))
    }

    /// A style and its parents, nearest first: an automatic style, then named styles up the
    /// `style:parent-style-name` chain, then the family's default style.
    pub fn style_chain(&self, family: &str, name: Option<&str>) -> Vec<&Element> {
        let mut out = Vec::new();
        let mut next = name.map(str::to_string);
        let mut first = true;
        while let Some(n) = next.take() {
            let found = if first {
                self.automatic_style(family, &n)
                    .or_else(|| self.named_style(family, &n))
            } else {
                self.named_style(family, &n)
            };
            first = false;
            let Some(e) = found else { break };
            if out.iter().any(|x: &&Element| std::ptr::eq(*x, e)) {
                break;
            }
            next = e.attr("style:parent-style-name").map(str::to_string);
            out.push(e);
        }
        if let Some(d) = self.default_style(family) {
            out.push(d);
        }
        out
    }

    /// Looks up a font declaration's family by its `style:name`, in either part.
    pub fn font_family(&self, decl: &str) -> Option<String> {
        for doc in [&self.content, &self.styles] {
            if let Some(decls) = doc.root.child("office:font-face-decls") {
                for f in decls.elements() {
                    if f.attr("style:name") == Some(decl) {
                        return f
                            .attr("svg:font-family")
                            .map(|s| s.trim_matches(['\'', '"']).to_string());
                    }
                }
            }
        }
        None
    }

    /// Makes an automatic style of `family` from `base` (an automatic style is copied, a named
    /// style becomes the parent), changes it with `edit`, and returns the name of an automatic
    /// style with exactly that content: an existing one if there is one, else a new one.
    pub fn derive_style(
        &mut self,
        family: &str,
        base: Option<&str>,
        edit: impl FnOnce(&mut Element) -> Result<(), SheetError>,
    ) -> Result<String, SheetError> {
        let mut style = match base.and_then(|b| self.automatic_style(family, b)) {
            Some(e) => e.clone(),
            None => {
                let mut e = Element::new("style:style")
                    .with_attr("style:name", "")
                    .with_attr("style:family", family);
                let parent = base
                    .map(str::to_string)
                    .or_else(|| (family == "table-cell").then(|| "Default".into()));
                if let Some(p) = parent {
                    e.set_attr("style:parent-style-name", p);
                }
                e
            }
        };
        edit(&mut style)?;
        style.set_attr("style:name", "");
        let autos = self.automatic_styles_mut();
        for e in autos.elements() {
            if e.is("style:style") && e.attr("style:family") == Some(family) {
                let mut probe = e.clone();
                probe.set_attr("style:name", "");
                if probe == style {
                    return Ok(e.attr("style:name").unwrap_or_default().to_string());
                }
            }
        }
        let prefix = match family {
            "table-cell" => "ce",
            "table-column" => "co",
            "table-row" => "ro",
            "table" => "ta",
            _ => "st",
        };
        let used: Vec<u32> = autos
            .elements()
            .filter_map(|e| e.attr("style:name")?.strip_prefix(prefix)?.parse().ok())
            .collect();
        let name = format!("{prefix}{}", used.iter().max().map_or(1, |m| m + 1));
        style.set_attr("style:name", name.clone());
        // Automatic styles are grouped by family, as AOO writes them: a new one goes after the
        // last of its family.
        let at = autos
            .children
            .iter()
            .rposition(|n| matches!(n, Node::Element(e) if e.attr("style:family") == Some(family)))
            .map_or(autos.children.len(), |i| i + 1);
        autos.children.insert(at, Node::Element(style));
        Ok(name)
    }

    /// A cell property, by its AOO API name (`CellBackColor`, `HoriJustify`, `CharHeight`…),
    /// read through the cell's style and its parents.
    pub fn cell_property(&self, sheet: &str, a: CellAddr, name: &str) -> Result<Value, SheetError> {
        let s = self
            .sheet(sheet)
            .ok_or_else(|| SheetError::NoSheet(sheet.into()))?;
        let style = s.cell(a).and_then(|c| c.style().map(str::to_string)).or_else(|| {
            s.column(a.col)
                .and_then(|c| c.default_cell_style().map(str::to_string))
        });
        let chain = self.style_chain("table-cell", style.as_deref());
        let fonts = |n: &str| self.font_family(n);
        Ok(cellprops::get(&chain, name, &fonts)?)
    }

    /// Sets a cell property on every cell of `r`.
    pub fn set_cell_property(
        &mut self,
        sheet: &str,
        r: Range,
        name: &str,
        value: &Value,
    ) -> Result<(), SheetError> {
        cellprops::check(name, value)?;
        let i = self
            .sheet_index(sheet)
            .ok_or_else(|| SheetError::NoSheet(sheet.into()))?;
        for row in r.start.row..=r.end.row {
            for col in r.start.col..=r.end.col {
                let a = CellAddr::new(col, row);
                let base = self.sheets[i].cell(a).and_then(|c| c.style().map(str::to_string));
                let new = self.derive_style("table-cell", base.as_deref(), |st| {
                    Ok(cellprops::set(st, name, value)?)
                })?;
                self.sheets[i].cell_mut(a).set_style(Some(&new));
            }
        }
        self.sheets[i].tidy();
        Ok(())
    }

    fn row_col_length(&self, family: &str, style: Option<&str>, attr: &str) -> Option<i64> {
        let group = if family == "table-row" {
            "style:table-row-properties"
        } else {
            "style:table-column-properties"
        };
        self.style_chain(family, style)
            .iter()
            .find_map(|e| e.child(group)?.attr(attr))
            .and_then(rso_model_core::units::parse_length)
    }

    /// A column's width in 1/100 mm (`Width` on `XTableColumns`).
    pub fn column_width(&self, sheet: &str, col: u32) -> Option<i64> {
        let s = self.sheet(sheet)?;
        let style = s.column(col).and_then(|c| c.style().map(str::to_string));
        self.row_col_length("table-column", style.as_deref(), "style:column-width")
            .or(Some(DEFAULT_COLUMN_WIDTH))
    }

    /// A row's height in 1/100 mm (`Height` on `XTableRows`).
    pub fn row_height(&self, sheet: &str, row: u32) -> Option<i64> {
        let s = self.sheet(sheet)?;
        let style = s.row(row).and_then(|r| r.style().map(str::to_string));
        self.row_col_length("table-row", style.as_deref(), "style:row-height")
            .or(Some(DEFAULT_ROW_HEIGHT))
    }

    /// Sets the width of columns `from..=to`, in 1/100 mm.
    pub fn set_column_width(
        &mut self,
        sheet: &str,
        from: u32,
        to: u32,
        width: i64,
    ) -> Result<(), SheetError> {
        let i = self
            .sheet_index(sheet)
            .ok_or_else(|| SheetError::NoSheet(sheet.into()))?;
        for col in from..=to {
            let base = self.sheets[i]
                .column(col)
                .and_then(|c| c.style().map(str::to_string));
            let new = self.derive_style("table-column", base.as_deref(), |st| {
                let p = st.child_or_insert("style:table-column-properties");
                p.set_attr("style:column-width", rso_model_core::units::format_length(width));
                if p.attr("fo:break-before").is_none() {
                    p.set_attr("fo:break-before", "auto");
                }
                Ok(())
            })?;
            self.sheets[i].set_column_attr(col, col, "table:style-name", Some(&new));
        }
        Ok(())
    }

    /// Sets the height of rows `from..=to`, in 1/100 mm, turning optimal height off.
    pub fn set_row_height(&mut self, sheet: &str, from: u32, to: u32, height: i64) -> Result<(), SheetError> {
        let i = self
            .sheet_index(sheet)
            .ok_or_else(|| SheetError::NoSheet(sheet.into()))?;
        for row in from..=to {
            let base = self.sheets[i]
                .row(row)
                .and_then(|r| r.style().map(str::to_string));
            let new = self.derive_style("table-row", base.as_deref(), |st| {
                let p = st.child_or_insert("style:table-row-properties");
                p.set_attr("style:row-height", rso_model_core::units::format_length(height));
                p.set_attr("style:use-optimal-row-height", "false");
                if p.attr("fo:break-before").is_none() {
                    p.set_attr("fo:break-before", "auto");
                }
                Ok(())
            })?;
            self.sheets[i].set_row_attr(row, row, "table:style-name", Some(&new));
        }
        Ok(())
    }

    fn sheet_visible_of(&self, s: &Sheet) -> bool {
        self.style_chain("table", s.style())
            .iter()
            .find_map(|e| e.child("style:table-properties")?.attr("table:display"))
            .is_none_or(|v| v.trim() != "false")
    }

    /// Whether a sheet shows (`IsVisible` on the sheet).
    pub fn sheet_visible(&self, name: &str) -> Option<bool> {
        self.sheet(name).map(|s| self.sheet_visible_of(s))
    }

    fn set_table_style_attr(
        &mut self,
        name: &str,
        attr: &str,
        value: Option<&str>,
    ) -> Result<(), SheetError> {
        let i = self
            .sheet_index(name)
            .ok_or_else(|| SheetError::NoSheet(name.into()))?;
        let base = self.sheets[i].style().map(str::to_string);
        let new = self.derive_style("table", base.as_deref(), |st| {
            if st.attr("style:master-page-name").is_none() {
                st.set_attr("style:master-page-name", "Default");
            }
            let p = st.child_or_insert("style:table-properties");
            match value {
                Some(v) => p.set_attr(attr, v),
                None => {
                    p.remove_attr(attr);
                }
            }
            if p.attr("table:display").is_none() {
                p.set_attr("table:display", "true");
            }
            if p.attr("style:writing-mode").is_none() {
                p.set_attr("style:writing-mode", "lr-tb");
            }
            Ok(())
        })?;
        self.sheets[i].set_attr("table:style-name", Some(&new));
        Ok(())
    }

    /// Shows or hides a sheet. The last visible sheet can't be hidden.
    pub fn set_sheet_visible(&mut self, name: &str, visible: bool) -> Result<(), SheetError> {
        if !visible {
            let others = self
                .sheets
                .iter()
                .filter(|s| s.name != name && self.sheet_visible_of(s))
                .count();
            if others == 0 {
                return Err(SheetError::LastSheet);
            }
        }
        self.set_table_style_attr(
            name,
            "table:display",
            Some(if visible { "true" } else { "false" }),
        )
    }

    /// A sheet's tab colour as `0xRRGGBB` (`TabColor`), -1 when it has none.
    pub fn tab_color(&self, name: &str) -> Option<i64> {
        let s = self.sheet(name)?;
        let c = self.style_chain("table", s.style()).iter().find_map(|e| {
            e.child("style:table-properties")?
                .attr("tableooo:tab-color")
                .map(str::to_string)
        });
        Some(
            c.and_then(|c| i64::from_str_radix(c.trim().trim_start_matches('#'), 16).ok())
                .unwrap_or(-1),
        )
    }

    pub fn set_tab_color(&mut self, name: &str, color: i64) -> Result<(), SheetError> {
        let v = (color >= 0).then(|| format!("#{:06x}", color & 0xFF_FFFF));
        self.set_table_style_attr(name, "tableooo:tab-color", v.as_deref())
    }
}

/// AOO's default column width: 2.258 cm.
pub const DEFAULT_COLUMN_WIDTH: i64 = 2258;
/// AOO's default row height: 0.452 cm.
pub const DEFAULT_ROW_HEIGHT: i64 = 452;
