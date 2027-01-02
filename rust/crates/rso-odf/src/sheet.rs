//! Calc documents: `content.xml` and `styles.xml` to and from the sheet model.
//!
//! Ported in spirit from `main/sc/source/filter/xml` (xmlimprt, xmltabi, xmlrowi, xmlcelli,
//! xmlexprt) over the run-length model in `rso_model_sheet`. Everything the model doesn't
//! interpret, such as validations, named ranges, database ranges and shapes, stays in the
//! document's `content` tree or in the sheet's `lead` and `tail` as it was read.

use rso_model_core::{Element, Node, XmlDocument};
use rso_model_sheet::cell::Cell;
use rso_model_sheet::runs::{Group, Item};
use rso_model_sheet::sheet::{CellRun, ColRun, RowRun};
use rso_model_sheet::{Sheet, SpreadsheetDocument};
use rso_odf_package::{Package, PackageError, media};

use crate::ooo1;
use crate::xml::{self, XmlError};

/// Why a Calc document couldn't be read.
#[derive(Debug, thiserror::Error)]
pub enum OdsError {
    #[error(transparent)]
    Package(#[from] PackageError),
    #[error("{part}: {source}")]
    Xml { part: String, source: XmlError },
    #[error("the document has no {0}")]
    Missing(&'static str),
    #[error("this is not a spreadsheet (it is {0})")]
    NotSpreadsheet(String),
}

/// A Calc document and the package it came in. Parts the model doesn't read (pictures,
/// settings, macros, embedded charts) stay in the package as they were.
#[derive(Clone, Debug)]
pub struct OdsDocument {
    pub package: Package,
    pub sheet: SpreadsheetDocument,
}

const CONTENT: &str = "content.xml";
const STYLES: &str = "styles.xml";
const META: &str = "meta.xml";
const SETTINGS: &str = "settings.xml";

fn parse_part(pkg: &Package, part: &str) -> Result<Option<XmlDocument>, OdsError> {
    match pkg.read(part)? {
        Some(bytes) => xml::parse(bytes).map(Some).map_err(|source| OdsError::Xml {
            part: part.to_string(),
            source,
        }),
        None => Ok(None),
    }
}

/// Whether a media type is one this module reads.
pub fn is_spreadsheet(media_type: &str) -> bool {
    [
        media::SPREADSHEET,
        media::SPREADSHEET_TEMPLATE,
        media::SXC,
        media::SXC_TEMPLATE,
    ]
    .contains(&media_type)
}

impl OdsDocument {
    /// Reads an `.ods` or `.ots` file, or an OpenOffice.org 1.x `.sxc` or `.stc` one. An SXC
    /// file is brought up to ODF as it is read (see [`ooo1`]), and saves as ODS.
    pub fn open(bytes: &[u8]) -> Result<Self, OdsError> {
        let mut package = Package::open(bytes)?;
        let mt = package.media_type().unwrap_or_default();
        if !mt.is_empty() && !is_spreadsheet(&mt) {
            return Err(OdsError::NotSpreadsheet(mt));
        }
        let old = mt == media::SXC || mt == media::SXC_TEMPLATE;
        let mut content = parse_part(&package, CONTENT)?.ok_or(OdsError::Missing("content.xml"))?;
        let mut styles = parse_part(&package, STYLES)?.unwrap_or_else(blank_styles);
        let mut meta = parse_part(&package, META).ok().flatten();
        if old {
            ooo1::upgrade(&mut content, true);
            ooo1::upgrade(&mut styles, true);
            if let Some(m) = &mut meta {
                ooo1::upgrade(m, false);
                package.set(META, xml::write(m), media::XML);
            }
            // OOo 1.x view settings name things ODF doesn't; AOO rebuilds them.
            package.remove(SETTINGS);
            package.set_media_type(if mt == media::SXC {
                media::SPREADSHEET
            } else {
                media::SPREADSHEET_TEMPLATE
            });
        }
        let mut sheet = from_xml(content, styles)?;
        sheet.meta = meta;
        Ok(Self { package, sheet })
    }

    /// A new spreadsheet as AOO makes one: three empty sheets, `Sheet1` to `Sheet3`, with
    /// AOO's default styles.
    pub fn new() -> Self {
        Self::new_as(media::SPREADSHEET)
    }

    /// A new, empty spreadsheet template (`.ots`).
    pub fn new_template() -> Self {
        Self::new_as(media::SPREADSHEET_TEMPLATE)
    }

    fn new_as(media_type: &str) -> Self {
        let mut package = Package::new(media_type);
        package.set(META, blank_meta(), media::XML);
        let content = xml::parse(BLANK_CONTENT.as_bytes()).expect("built-in content.xml");
        let mut sheet = from_xml(content, blank_styles()).expect("built-in document");
        sheet.meta = xml::parse(&blank_meta()).ok();
        Self { package, sheet }
    }

    /// The sheet a view shows when the file opens: `ActiveTable` in `settings.xml`, else the
    /// first. It's the one AOO's CSV filter saves (`ScDocShell::GetSaveTab`).
    pub fn active_sheet(&self) -> usize {
        let Ok(Some(settings)) = parse_part(&self.package, SETTINGS) else {
            return 0;
        };
        fn find(e: &rso_model_core::Element) -> Option<&str> {
            if e.is("config:config-item") && e.attr("config:name") == Some("ActiveTable") {
                return e.children.iter().find_map(|n| match n {
                    rso_model_core::Node::Text(t) => Some(t.as_str()),
                    _ => None,
                });
            }
            e.elements().find_map(find)
        }
        find(&settings.root)
            .and_then(|name| self.sheet.sheet_index(name.trim()))
            .unwrap_or(0)
    }

    /// The bytes of the saved file.
    pub fn save(&self) -> Result<Vec<u8>, PackageError> {
        let mut pkg = self.package.clone();
        let (content, styles) = to_xml(&self.sheet);
        pkg.set(CONTENT, xml::write(&content), media::XML);
        pkg.set(STYLES, xml::write(&styles), media::XML);
        if let Some(meta) = &self.sheet.meta
            && parse_part(&self.package, META).ok().flatten().as_ref() != Some(meta)
        {
            pkg.set(META, xml::write(meta), media::XML);
        }
        pkg.save()
    }
}

impl Default for OdsDocument {
    fn default() -> Self {
        Self::new()
    }
}

fn spreadsheet_mut(content: &mut XmlDocument) -> Option<&mut Element> {
    content
        .root
        .child_mut("office:body")?
        .child_mut("office:spreadsheet")
}

/// Builds the model from `content.xml` and `styles.xml`.
pub fn from_xml(mut content: XmlDocument, styles: XmlDocument) -> Result<SpreadsheetDocument, OdsError> {
    let body = spreadsheet_mut(&mut content).ok_or(OdsError::Missing("office:spreadsheet body"))?;
    let children = std::mem::take(&mut body.children);
    let mut sheets = Vec::new();
    let mut sheet_pos = None;
    let mut kept = Vec::new();
    for n in children {
        match n {
            Node::Element(e) if e.is("table:table") => {
                sheet_pos.get_or_insert(kept.len());
                sheets.push(read_table(e));
            }
            // The body holds no text; spaces between elements would merge when the sheets
            // between them are taken out, and read back differently.
            n if is_space(&n) => {}
            other => kept.push(other),
        }
    }
    let sheet_pos = sheet_pos.unwrap_or_else(|| {
        // No sheets: they go before what ODF lists after them.
        kept.iter()
            .position(|n| {
                n.as_element().is_some_and(|e| {
                    matches!(
                        e.name.as_str(),
                        "table:named-expressions"
                            | "table:database-ranges"
                            | "table:data-pilot-tables"
                            | "table:consolidation"
                            | "table:dde-links"
                    )
                })
            })
            .unwrap_or(kept.len())
    });
    body.children = kept;
    Ok(SpreadsheetDocument {
        sheets,
        content,
        sheet_pos,
        styles,
        meta: None,
    })
}

/// Puts the sheets back into `content.xml`.
pub fn to_xml(doc: &SpreadsheetDocument) -> (XmlDocument, XmlDocument) {
    let mut content = doc.content.clone();
    if let Some(body) = spreadsheet_mut(&mut content) {
        let at = doc.sheet_pos.min(body.children.len());
        let tables: Vec<Node> = doc.sheets.iter().map(|s| Node::Element(write_table(s))).collect();
        body.children.splice(at..at, tables);
    }
    (content, doc.styles.clone())
}

// ---- reading ----

fn is_space(n: &Node) -> bool {
    matches!(n, Node::Text(t) if t.trim().is_empty())
}

const COLUMN_GROUPS: &[&str] = &[
    "table:table-column-group",
    "table:table-header-columns",
    "table:table-columns",
];
const ROW_GROUPS: &[&str] = &[
    "table:table-row-group",
    "table:table-header-rows",
    "table:table-rows",
];

fn repeat_of(attrs: &mut Vec<(String, String)>, name: &str) -> u32 {
    match attrs.iter().position(|(k, _)| k == name) {
        Some(i) => attrs.remove(i).1.trim().parse::<u32>().unwrap_or(1).max(1),
        None => 1,
    }
}

/// Reads one `table:table`.
pub fn read_table(e: Element) -> Sheet {
    let name = e.attr("table:name").unwrap_or_default().to_string();
    let mut sheet = Sheet {
        name,
        attrs: e.attrs,
        ..Sheet::default()
    };
    // 0: before columns, 1: among columns and rows, 2: after the rows
    let mut phase = 0;
    for n in e.children {
        let Node::Element(c) = n else {
            if !is_space(&n) {
                if phase == 0 {
                    sheet.lead.push(n)
                } else {
                    sheet.tail.push(n)
                }
            }
            continue;
        };
        let col = c.is("table:table-column") || COLUMN_GROUPS.contains(&c.name.as_str());
        let row = c.is("table:table-row") || ROW_GROUPS.contains(&c.name.as_str());
        if col && phase < 2 {
            phase = 1;
            sheet.columns.push(read_column_item(c));
        } else if row && phase < 2 {
            phase = 1;
            sheet.rows.push(read_row_item(c));
        } else if phase == 0 {
            sheet.lead.push(Node::Element(c));
        } else {
            phase = 2;
            sheet.tail.push(Node::Element(c));
        }
    }
    sheet
}

fn read_column_item(mut c: Element) -> Item<ColRun> {
    if c.is("table:table-column") {
        let repeat = repeat_of(&mut c.attrs, "table:number-columns-repeated");
        return Item::Run(ColRun {
            attrs: c.attrs,
            repeat,
        });
    }
    let items = c
        .children
        .into_iter()
        .filter_map(|n| match n {
            Node::Element(e) if e.is("table:table-column") || COLUMN_GROUPS.contains(&e.name.as_str()) => {
                Some(read_column_item(e))
            }
            _ => None,
        })
        .collect();
    Item::Group(Group {
        name: c.name,
        attrs: c.attrs,
        items,
    })
}

fn read_row_item(mut r: Element) -> Item<RowRun> {
    if r.is("table:table-row") {
        let repeat = repeat_of(&mut r.attrs, "table:number-rows-repeated");
        let cells = r
            .children
            .into_iter()
            .filter_map(|n| match n {
                Node::Element(e) if e.is("table:table-cell") || e.is("table:covered-table-cell") => {
                    Some(Item::Run(read_cell(e)))
                }
                _ => None,
            })
            .collect();
        return Item::Run(RowRun {
            attrs: r.attrs,
            repeat,
            cells,
        });
    }
    let items = r
        .children
        .into_iter()
        .filter_map(|n| match n {
            Node::Element(e) if e.is("table:table-row") || ROW_GROUPS.contains(&e.name.as_str()) => {
                Some(read_row_item(e))
            }
            _ => None,
        })
        .collect();
    Item::Group(Group {
        name: r.name,
        attrs: r.attrs,
        items,
    })
}

fn read_cell(mut e: Element) -> CellRun {
    let repeat = repeat_of(&mut e.attrs, "table:number-columns-repeated");
    let covered = e.is("table:covered-table-cell");
    let mut annotation = None;
    let mut content = Vec::new();
    for n in e.children {
        match n {
            Node::Element(a) if a.is("office:annotation") && annotation.is_none() => annotation = Some(a),
            n if is_space(&n) => {}
            n => content.push(n),
        }
    }
    CellRun {
        cell: Cell {
            covered,
            attrs: e.attrs,
            content,
            annotation,
        },
        repeat,
    }
}

// ---- writing ----

/// Writes one sheet as `table:table`.
pub fn write_table(s: &Sheet) -> Element {
    let mut e = Element::new("table:table");
    e.attrs = s.attrs.clone();
    e.children.extend(s.lead.iter().cloned());
    e.children.extend(s.columns.iter().map(write_column_item));
    e.children.extend(s.rows.iter().map(write_row_item));
    e.children.extend(s.tail.iter().cloned());
    e
}

fn with_repeat(attrs: &[(String, String)], name: &str, repeat: u32) -> Vec<(String, String)> {
    let mut a = attrs.to_vec();
    if repeat > 1 {
        a.push((name.to_string(), repeat.to_string()));
    }
    a
}

fn write_column_item(i: &Item<ColRun>) -> Node {
    match i {
        Item::Run(c) => {
            let mut e = Element::new("table:table-column");
            e.attrs = with_repeat(&c.attrs, "table:number-columns-repeated", c.repeat);
            Node::Element(e)
        }
        Item::Group(g) => {
            let mut e = Element::new(g.name.clone());
            e.attrs = g.attrs.clone();
            e.children = g.items.iter().map(write_column_item).collect();
            Node::Element(e)
        }
    }
}

fn write_row_item(i: &Item<RowRun>) -> Node {
    match i {
        Item::Run(r) => {
            let mut e = Element::new("table:table-row");
            e.attrs = with_repeat(&r.attrs, "table:number-rows-repeated", r.repeat);
            e.children = r
                .cells
                .iter()
                .filter_map(|c| match c {
                    Item::Run(c) => Some(Node::Element(write_cell(c))),
                    Item::Group(_) => None,
                })
                .collect();
            Node::Element(e)
        }
        Item::Group(g) => {
            let mut e = Element::new(g.name.clone());
            e.attrs = g.attrs.clone();
            e.children = g.items.iter().map(write_row_item).collect();
            Node::Element(e)
        }
    }
}

fn write_cell(c: &CellRun) -> Element {
    let name = if c.cell.covered {
        "table:covered-table-cell"
    } else {
        "table:table-cell"
    };
    let mut e = Element::new(name);
    e.attrs = with_repeat(&c.cell.attrs, "table:number-columns-repeated", c.repeat);
    if let Some(a) = &c.cell.annotation {
        e.children.push(Node::Element(a.clone()));
    }
    e.children.extend(c.cell.content.iter().cloned());
    e
}

// ---- a blank document ----

const BLANK_CONTENT: &str = include_str!("blank/sheet-content.xml");

const BLANK_STYLES: &str = include_str!("blank/sheet-styles.xml");

fn blank_styles() -> XmlDocument {
    xml::parse(BLANK_STYLES.as_bytes()).expect("built-in styles.xml")
}

fn blank_meta() -> Vec<u8> {
    br#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-meta xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:meta="urn:oasis:names:tc:opendocument:xmlns:meta:1.0" xmlns:dc="http://purl.org/dc/elements/1.1/" office:version="1.2"><office:meta><meta:generator>rso</meta:generator></office:meta></office:document-meta>"#
        .to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rso_model_sheet::CellAddr;

    #[test]
    fn a_new_spreadsheet_has_three_sheets() {
        let doc = OdsDocument::new();
        let names: Vec<_> = doc.sheet.sheets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Sheet1", "Sheet2", "Sheet3"]);
        let again = OdsDocument::open(&doc.save().unwrap()).unwrap();
        assert_eq!(again.sheet.sheets, doc.sheet.sheets);
        assert_eq!(again.package.media_type().as_deref(), Some(media::SPREADSHEET));
    }

    #[test]
    fn runs_and_groups_survive_a_round_trip() {
        let body = r#"<table:table table:name="S"><table:table-column table:number-columns-repeated="3"/><table:table-header-rows><table:table-row><table:table-cell office:value-type="float" office:value="1"><text:p>1</text:p></table:table-cell><table:covered-table-cell table:number-columns-repeated="2"/></table:table-row></table:table-header-rows><table:table-row table:number-rows-repeated="5"><table:table-cell table:number-columns-repeated="3"/></table:table-row></table:table>"#;
        let xml_text = format!(
            r#"<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"><office:body><office:spreadsheet>{body}</office:spreadsheet></office:body></office:document-content>"#
        );
        let content = xml::parse(xml_text.as_bytes()).unwrap();
        let doc = from_xml(content.clone(), blank_styles()).unwrap();
        let s = &doc.sheets[0];
        assert_eq!(s.row_count(), 6);
        assert_eq!(s.column_count(), 3);
        assert_eq!(s.cell(CellAddr::new(0, 0)).unwrap().text(), "1");
        assert!(s.cell(CellAddr::new(2, 0)).unwrap().covered);
        let (back, _) = to_xml(&doc);
        assert_eq!(back, content);
    }
}
