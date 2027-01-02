//! Cell properties by AOO API name, over `table-cell` styles.
//!
//! Most come straight from the shared table in `rso_model_core::props` (character properties,
//! borders). The ones Calc stores its own way are handled here: `CellBackColor`,
//! `HoriJustify`, `VertJustify` and `CellProtection`. The mapping follows
//! `main/sc/source/filter/xml/xmlstyle.cxx` (`aXMLScCellStylesProperties`) and its handlers.

use rso_model_core::props::{self, Conv, FontLookup, Group, PropDef, PropError};
use rso_model_core::{Element, Value};

const CELL: &str = "style:table-cell-properties";
const PARA: &str = "style:paragraph-properties";

/// `com.sun.star.table.CellHoriJustify`.
pub mod hori {
    pub const STANDARD: i64 = 0;
    pub const LEFT: i64 = 1;
    pub const CENTER: i64 = 2;
    pub const RIGHT: i64 = 3;
    pub const BLOCK: i64 = 4;
    pub const REPEAT: i64 = 5;
}

/// `com.sun.star.table.CellVertJustify`.
pub mod vert {
    pub const STANDARD: i64 = 0;
    pub const TOP: i64 = 1;
    pub const CENTER: i64 = 2;
    pub const BOTTOM: i64 = 3;
}

const VERT: &[(&str, i64)] = &[
    ("automatic", vert::STANDARD),
    ("top", vert::TOP),
    ("middle", vert::CENTER),
    ("bottom", vert::BOTTOM),
];

/// Cell properties that the shared table already describes, under Calc's names.
static CELL_DEFS: &[PropDef] = &[
    PropDef {
        name: "TopBorder",
        group: Group::TableCell,
        conv: Conv::Border("fo:border-top", "style:border-line-width-top"),
    },
    PropDef {
        name: "BottomBorder",
        group: Group::TableCell,
        conv: Conv::Border("fo:border-bottom", "style:border-line-width-bottom"),
    },
    PropDef {
        name: "LeftBorder",
        group: Group::TableCell,
        conv: Conv::Border("fo:border-left", "style:border-line-width-left"),
    },
    PropDef {
        name: "RightBorder",
        group: Group::TableCell,
        conv: Conv::Border("fo:border-right", "style:border-line-width-right"),
    },
    PropDef {
        name: "VertJustify",
        group: Group::TableCell,
        conv: Conv::Enum("style:vertical-align", VERT),
    },
    PropDef {
        name: "ParaIndent",
        group: Group::Paragraph,
        conv: Conv::Length("fo:margin-left"),
    },
    PropDef {
        name: "IsTextWrapped",
        group: Group::TableCell,
        conv: Conv::NamedBool("fo:wrap-option", "wrap", "no-wrap"),
    },
    PropDef {
        name: "ShrinkToFit",
        group: Group::TableCell,
        conv: Conv::Bool("style:shrink-to-fit"),
    },
    PropDef {
        name: "RotateAngle",
        group: Group::TableCell,
        conv: Conv::Int("style:rotation-angle"),
    },
];

/// Properties Calc handles itself, with the value a cell has when no style sets them.
const OWN: &[&str] = &[
    "CellBackColor",
    "IsCellBackgroundTransparent",
    "HoriJustify",
    "CellProtection",
];

fn def(name: &str) -> Option<&'static PropDef> {
    CELL_DEFS
        .iter()
        .find(|d| d.name == name)
        .or_else(|| props::def(name).filter(|d| matches!(d.group, Group::Text)))
}

/// Whether `name` is a cell property this module knows and `value` has a type it can hold.
pub fn check(name: &str, value: &Value) -> Result<(), PropError> {
    let ok = match name {
        "CellBackColor" | "HoriJustify" => value.as_int().is_some(),
        "IsCellBackgroundTransparent" => value.as_bool().is_some(),
        "CellProtection" => matches!(value, Value::Struct(_)),
        _ => {
            let d = def(name).ok_or_else(|| PropError::Unknown(name.into()))?;
            let mut probe = Element::new("style:style");
            return props::set_def(&mut probe, d, value);
        }
    };
    if ok {
        Ok(())
    } else {
        Err(PropError::BadValue {
            name: name.into(),
            value: format!("{value:?}"),
        })
    }
}

/// Sets a cell property on one style element.
pub fn set(style: &mut Element, name: &str, value: &Value) -> Result<(), PropError> {
    match name {
        "CellBackColor" => {
            let c = value.as_int().unwrap_or(-1);
            let v = if c < 0 {
                "transparent".to_string()
            } else {
                rso_model_core::units::format_color(c)
            };
            style.child_or_insert(CELL).set_attr("fo:background-color", v);
        }
        "IsCellBackgroundTransparent" => {
            if value.as_bool() == Some(true) {
                style
                    .child_or_insert(CELL)
                    .set_attr("fo:background-color", "transparent");
            }
        }
        "HoriJustify" => {
            let j = value.as_int().unwrap_or(0);
            let (align, source, repeat) = match j {
                hori::LEFT => (Some("start"), "fix", false),
                hori::CENTER => (Some("center"), "fix", false),
                hori::RIGHT => (Some("end"), "fix", false),
                hori::BLOCK => (Some("justify"), "fix", false),
                hori::REPEAT => (None, "fix", true),
                _ => (None, "value-type", false),
            };
            let cell = style.child_or_insert(CELL);
            cell.set_attr("style:text-align-source", source);
            if repeat {
                cell.set_attr("style:repeat-content", "true");
            } else {
                cell.remove_attr("style:repeat-content");
            }
            match align {
                Some(a) => style.child_or_insert(PARA).set_attr("fo:text-align", a),
                None => {
                    if let Some(p) = style.child_mut(PARA) {
                        p.remove_attr("fo:text-align");
                    }
                }
            }
        }
        "CellProtection" => {
            let f = |k: &str| value.field(k).and_then(Value::as_bool).unwrap_or(false);
            let (locked, formula_hidden, hidden, print_hidden) = (
                f("IsLocked"),
                f("IsFormulaHidden"),
                f("IsHidden"),
                f("IsPrintHidden"),
            );
            let protect = if hidden {
                "hidden-and-protected".to_string()
            } else {
                let mut parts = Vec::new();
                if locked {
                    parts.push("protected");
                }
                if formula_hidden {
                    parts.push("formula-hidden");
                }
                if parts.is_empty() {
                    "none".into()
                } else {
                    parts.join(" ")
                }
            };
            let cell = style.child_or_insert(CELL);
            cell.set_attr("style:cell-protect", protect);
            cell.set_attr("style:print-content", if print_hidden { "false" } else { "true" });
        }
        _ => {
            let d = def(name).ok_or_else(|| PropError::Unknown(name.into()))?;
            props::set_def(style, d, value)?;
        }
    }
    Ok(())
}

/// Reads a cell property through a style chain (nearest first); a property no style sets has
/// AOO's default.
pub fn get(chain: &[&Element], name: &str, fonts: FontLookup) -> Result<Value, PropError> {
    let first = |f: &dyn Fn(&Element) -> Option<Value>| chain.iter().find_map(|e| f(e));
    let v = match name {
        "CellBackColor" => first(&|e| {
            let c = e.child(CELL)?.attr("fo:background-color")?;
            Some(Value::Int(rso_model_core::units::parse_color(c).unwrap_or(-1)))
        })
        .unwrap_or(Value::Int(-1)),
        "IsCellBackgroundTransparent" => first(&|e| {
            let c = e.child(CELL)?.attr("fo:background-color")?;
            Some(Value::Bool(rso_model_core::units::parse_color(c).is_none()))
        })
        .unwrap_or(Value::Bool(true)),
        "HoriJustify" => first(&|e| {
            let cell = e.child(CELL);
            if cell
                .and_then(|c| c.attr("style:repeat-content"))
                .is_some_and(|v| v.trim() == "true")
            {
                return Some(Value::Int(hori::REPEAT));
            }
            let source = cell.and_then(|c| c.attr("style:text-align-source"));
            let align = e.child(PARA).and_then(|p| p.attr("fo:text-align"));
            match (source.map(str::trim), align.map(str::trim)) {
                (Some("value-type"), _) => Some(Value::Int(hori::STANDARD)),
                (_, Some("start" | "left")) => Some(Value::Int(hori::LEFT)),
                (_, Some("center")) => Some(Value::Int(hori::CENTER)),
                (_, Some("end" | "right")) => Some(Value::Int(hori::RIGHT)),
                (_, Some("justify")) => Some(Value::Int(hori::BLOCK)),
                _ => None,
            }
        })
        .unwrap_or(Value::Int(hori::STANDARD)),
        "CellProtection" => {
            let protect = first(&|e| {
                e.child(CELL)?
                    .attr("style:cell-protect")
                    .map(|s| Value::Str(s.to_string()))
            });
            let print = first(&|e| {
                e.child(CELL)?
                    .attr("style:print-content")
                    .map(|s| Value::Str(s.to_string()))
            });
            let p = protect.as_ref().and_then(Value::as_str).unwrap_or("protected");
            let words: Vec<&str> = p.split_whitespace().collect();
            let hidden = words.contains(&"hidden-and-protected");
            Value::record([
                ("IsLocked", Value::Bool(hidden || words.contains(&"protected"))),
                (
                    "IsFormulaHidden",
                    Value::Bool(hidden || words.contains(&"formula-hidden")),
                ),
                ("IsHidden", Value::Bool(hidden)),
                (
                    "IsPrintHidden",
                    Value::Bool(
                        print
                            .as_ref()
                            .and_then(Value::as_str)
                            .is_some_and(|v| v.trim() == "false"),
                    ),
                ),
            ])
        }
        _ => {
            let d = def(name).ok_or_else(|| PropError::Unknown(name.into()))?;
            chain
                .iter()
                .find_map(|e| props::get_def(e, d, fonts))
                .unwrap_or_else(|| default_of(name))
        }
    };
    Ok(v)
}

/// What a property reads as when no style sets it, as a new AOO spreadsheet has it.
fn default_of(name: &str) -> Value {
    match name {
        "VertJustify" => Value::Int(vert::STANDARD),
        "CharHeight" | "CharHeightAsian" | "CharHeightComplex" => Value::Float(10.0),
        "CharColor" => Value::Int(-1),
        "CharUnderline" | "CharOverline" | "CharStrikeout" => Value::Int(0),
        "CharUnderlineColor" | "CharOverlineColor" => Value::Int(-1),
        "CharUnderlineHasColor" | "CharOverlineHasColor" => Value::Bool(false),
        "CharWeight" => Value::Float(100.0),
        "CharPosture" => Value::Int(0),
        "ParaIndent" | "RotateAngle" => Value::Int(0),
        "IsTextWrapped" | "ShrinkToFit" => Value::Bool(false),
        n if n.ends_with("Border") => Value::record([
            ("Color", Value::Int(0)),
            ("InnerLineWidth", Value::Int(0)),
            ("OuterLineWidth", Value::Int(0)),
            ("LineDistance", Value::Int(0)),
        ]),
        _ => Value::Int(0),
    }
}

/// The names [`get`] and [`set`] take.
pub fn names() -> Vec<&'static str> {
    let mut v: Vec<&str> = OWN.to_vec();
    v.extend(CELL_DEFS.iter().map(|d| d.name));
    v.extend(
        props::PROPERTIES
            .iter()
            .filter(|d| matches!(d.group, Group::Text))
            .map(|d| d.name),
    );
    v
}
