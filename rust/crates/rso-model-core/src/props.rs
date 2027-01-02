//! Named properties over ODF style elements.
//!
//! Styles are kept as the `style:style` elements they were read from, so nothing in them is lost.
//! This module gives those elements AOO's property interface: `CharWeight`, `ParaAdjust` and so
//! on, typed as the API types them, read from and written to the ODF attributes that hold them.
//! The table and the conversions follow `xmloff/source/text/txtprmap.cxx` and the property
//! handlers in `xmloff/source/style` and `xmloff/source/text/txtprhdl.cxx`.

use crate::units::{
    format_color, format_length, format_points, parse_color, parse_length, parse_percent, parse_points,
};
use crate::value::Value;
use crate::xml::Element;

/// Which `style:*-properties` element of a style holds a property.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Text,
    Paragraph,
    Table,
    TableRow,
    TableColumn,
    TableCell,
    Section,
    Graphic,
    /// An attribute of the `style:style` element itself.
    Style,
}

impl Group {
    pub fn element(self) -> &'static str {
        match self {
            Group::Text => "style:text-properties",
            Group::Paragraph => "style:paragraph-properties",
            Group::Table => "style:table-properties",
            Group::TableRow => "style:table-row-properties",
            Group::TableColumn => "style:table-column-properties",
            Group::TableCell => "style:table-cell-properties",
            Group::Section => "style:section-properties",
            Group::Graphic => "style:graphic-properties",
            Group::Style => "",
        }
    }
}

/// How a property's value is stored.
#[derive(Clone, Copy, Debug)]
pub enum Conv {
    /// `true`/`false`.
    Bool(&'static str),
    /// A boolean written as one of two words: `(attr, word for true, word for false)`.
    NamedBool(&'static str, &'static str, &'static str),
    /// `#rrggbb`; `transparent` reads as -1 when the flag is set.
    Color(&'static str, bool),
    /// `fo:color` with `style:use-window-font-color` meaning automatic (-1).
    ColorAuto,
    /// A length, in 1/100 mm.
    Length(&'static str),
    /// A length or `normal` (read as 0).
    LengthOrNormal(&'static str),
    /// A font size in points.
    Points(&'static str),
    Percent(&'static str),
    Int(&'static str),
    Str(&'static str),
    /// One of a list of words, each with its API value.
    Enum(&'static str, &'static [(&'static str, i64)]),
    Weight(&'static str),
    Underline(&'static str),
    UnderlineColor(&'static str),
    UnderlineHasColor(&'static str),
    Strikeout,
    LineMode,
    Emphasis,
    Escapement,
    EscapementHeight,
    CaseMap,
    Locale(&'static str, &'static str),
    RotationAngle,
    Shadowed,
    /// `style:font-name` (a font declaration) or `fo:font-family`, read as the family.
    FontName(&'static str, &'static str),
    ShadowFormat,
    Border(&'static str, &'static str),
    LineSpacing,
    Break,
}

pub struct PropDef {
    pub name: &'static str,
    pub group: Group,
    pub conv: Conv,
}

const fn p(name: &'static str, group: Group, conv: Conv) -> PropDef {
    PropDef { name, group, conv }
}

use Conv::*;
use Group::{Paragraph as Para, Style as StyleAttr, Text};

const POSTURE: &[(&str, i64)] = &[("normal", 0), ("oblique", 1), ("italic", 2)];
const RELIEF: &[(&str, i64)] = &[("none", 0), ("embossed", 1), ("engraved", 2)];
const ADJUST: &[(&str, i64)] = &[
    ("start", 0),
    ("left", 0),
    ("end", 1),
    ("right", 1),
    ("justify", 2),
    ("center", 3),
];
const LAST_ADJUST: &[(&str, i64)] = &[
    ("start", 0),
    ("left", 0),
    ("end", 1),
    ("right", 1),
    ("justify", 2),
    ("center", 3),
];
const VERT_ALIGN: &[(&str, i64)] = &[
    ("auto", 0),
    ("baseline", 1),
    ("top", 2),
    ("middle", 3),
    ("bottom", 4),
];

/// Every property this module knows, by API name.
pub static PROPERTIES: &[PropDef] = &[
    // character
    p("CharCaseMap", Text, CaseMap),
    p("CharColor", Text, ColorAuto),
    p("CharContoured", Text, Bool("style:text-outline")),
    p("CharStrikeout", Text, Strikeout),
    p("CharEscapement", Text, Escapement),
    p("CharEscapementHeight", Text, EscapementHeight),
    p(
        "CharFontName",
        Text,
        FontName("style:font-name", "fo:font-family"),
    ),
    p(
        "CharFontNameAsian",
        Text,
        FontName("style:font-name-asian", "style:font-family-asian"),
    ),
    p(
        "CharFontNameComplex",
        Text,
        FontName("style:font-name-complex", "style:font-family-complex"),
    ),
    p("CharHeight", Text, Points("fo:font-size")),
    p("CharHeightAsian", Text, Points("style:font-size-asian")),
    p("CharHeightComplex", Text, Points("style:font-size-complex")),
    p("CharKerning", Text, LengthOrNormal("fo:letter-spacing")),
    p("CharLocale", Text, Locale("fo:language", "fo:country")),
    p(
        "CharLocaleAsian",
        Text,
        Locale("style:language-asian", "style:country-asian"),
    ),
    p(
        "CharLocaleComplex",
        Text,
        Locale("style:language-complex", "style:country-complex"),
    ),
    p("CharPosture", Text, Enum("fo:font-style", POSTURE)),
    p("CharPostureAsian", Text, Enum("style:font-style-asian", POSTURE)),
    p(
        "CharPostureComplex",
        Text,
        Enum("style:font-style-complex", POSTURE),
    ),
    p("CharShadowed", Text, Shadowed),
    p("CharUnderline", Text, Underline("style:text-underline")),
    p(
        "CharUnderlineColor",
        Text,
        UnderlineColor("style:text-underline-color"),
    ),
    p(
        "CharUnderlineHasColor",
        Text,
        UnderlineHasColor("style:text-underline-color"),
    ),
    p("CharOverline", Text, Underline("style:text-overline")),
    p(
        "CharOverlineColor",
        Text,
        UnderlineColor("style:text-overline-color"),
    ),
    p(
        "CharOverlineHasColor",
        Text,
        UnderlineHasColor("style:text-overline-color"),
    ),
    p("CharWeight", Text, Weight("fo:font-weight")),
    p("CharWeightAsian", Text, Weight("style:font-weight-asian")),
    p("CharWeightComplex", Text, Weight("style:font-weight-complex")),
    p("CharWordMode", Text, LineMode),
    p("CharAutoKerning", Text, Bool("style:letter-kerning")),
    p("CharFlash", Text, Bool("style:text-blinking")),
    p("CharBackColor", Text, Color("fo:background-color", true)),
    p("CharRotation", Text, RotationAngle),
    p(
        "CharRotationIsFitToLine",
        Text,
        NamedBool("style:text-rotation-scale", "fixed", "line-height"),
    ),
    p("CharEmphasis", Text, Emphasis),
    p("CharScaleWidth", Text, Percent("style:text-scale")),
    p("CharRelief", Text, Enum("style:font-relief", RELIEF)),
    p("CharHidden", Text, NamedBool("text:display", "none", "true")),
    // paragraph
    p("ParaAdjust", Para, Enum("fo:text-align", ADJUST)),
    p(
        "ParaLastLineAdjust",
        Para,
        Enum("fo:text-align-last", LAST_ADJUST),
    ),
    p("ParaExpandSingleWord", Para, Bool("style:justify-single-word")),
    p("ParaLeftMargin", Para, Length("fo:margin-left")),
    p("ParaRightMargin", Para, Length("fo:margin-right")),
    p("ParaTopMargin", Para, Length("fo:margin-top")),
    p("ParaBottomMargin", Para, Length("fo:margin-bottom")),
    p("ParaFirstLineIndent", Para, Length("fo:text-indent")),
    p("ParaIsAutoFirstLineIndent", Para, Bool("style:auto-text-indent")),
    p("ParaLineSpacing", Para, LineSpacing),
    p("ParaBackColor", Para, Color("fo:background-color", true)),
    p("ParaWidows", Para, Int("fo:widows")),
    p("ParaOrphans", Para, Int("fo:orphans")),
    p("ParaSplit", Para, NamedBool("fo:keep-together", "auto", "always")),
    p(
        "ParaKeepTogether",
        Para,
        NamedBool("fo:keep-with-next", "always", "auto"),
    ),
    p(
        "ParaVertAlignment",
        Para,
        Enum("style:vertical-align", VERT_ALIGN),
    ),
    p("ParaShadowFormat", Para, ShadowFormat),
    p("ParaRegisterModeActive", Para, Bool("style:register-true")),
    p("ParaLineNumberCount", Para, Bool("text:number-lines")),
    p("ParaLineNumberStartValue", Para, Int("text:line-number")),
    p("PageNumberOffset", Para, Int("style:page-number")),
    p("BreakType", Para, Break),
    p(
        "TopBorder",
        Para,
        Border("fo:border-top", "style:border-line-width-top"),
    ),
    p(
        "BottomBorder",
        Para,
        Border("fo:border-bottom", "style:border-line-width-bottom"),
    ),
    p(
        "LeftBorder",
        Para,
        Border("fo:border-left", "style:border-line-width-left"),
    ),
    p(
        "RightBorder",
        Para,
        Border("fo:border-right", "style:border-line-width-right"),
    ),
    p("TopBorderDistance", Para, Length("fo:padding-top")),
    p("BottomBorderDistance", Para, Length("fo:padding-bottom")),
    p("LeftBorderDistance", Para, Length("fo:padding-left")),
    p("RightBorderDistance", Para, Length("fo:padding-right")),
    // attributes of the style element itself
    p("PageDescName", StyleAttr, Str("style:master-page-name")),
    p("NumberingStyleName", StyleAttr, Str("style:list-style-name")),
];

pub fn def(name: &str) -> Option<&'static PropDef> {
    PROPERTIES.iter().find(|d| d.name == name)
}

/// The objects of a text table that have their own properties.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableObject {
    Table,
    Row,
    Cell,
}

/// `com.sun.star.text.VertOrientation` for a table cell: NONE 0, TOP 1, CENTER 2, BOTTOM 3.
const CELL_VERT_ALIGN: &[(&str, i64)] = &[("automatic", 0), ("top", 1), ("middle", 2), ("bottom", 3)];

const TABLE_PROPERTIES: &[PropDef] = &[
    p("BackColor", Group::Table, Color("fo:background-color", true)),
    p("LeftMargin", Group::Table, Length("fo:margin-left")),
    p("RightMargin", Group::Table, Length("fo:margin-right")),
    p("TopMargin", Group::Table, Length("fo:margin-top")),
    p("BottomMargin", Group::Table, Length("fo:margin-bottom")),
    p(
        "KeepTogether",
        Group::Table,
        NamedBool("fo:keep-with-next", "always", "auto"),
    ),
    p("Split", Group::Table, Bool("style:may-break-between-rows")),
    p("BreakType", Group::Table, Break),
    p("PageNumberOffset", Group::Table, Int("style:page-number")),
    p("ShadowFormat", Group::Table, ShadowFormat),
    p("PageDescName", StyleAttr, Str("style:master-page-name")),
];

const ROW_PROPERTIES: &[PropDef] = &[p(
    "BackColor",
    Group::TableRow,
    Color("fo:background-color", true),
)];

const CELL_PROPERTIES: &[PropDef] = &[
    p("BackColor", Group::TableCell, Color("fo:background-color", true)),
    p("LeftBorderDistance", Group::TableCell, Length("fo:padding-left")),
    p(
        "RightBorderDistance",
        Group::TableCell,
        Length("fo:padding-right"),
    ),
    p("TopBorderDistance", Group::TableCell, Length("fo:padding-top")),
    p(
        "BottomBorderDistance",
        Group::TableCell,
        Length("fo:padding-bottom"),
    ),
    p(
        "TopBorder",
        Group::TableCell,
        Border("fo:border-top", "style:border-line-width-top"),
    ),
    p(
        "BottomBorder",
        Group::TableCell,
        Border("fo:border-bottom", "style:border-line-width-bottom"),
    ),
    p(
        "LeftBorder",
        Group::TableCell,
        Border("fo:border-left", "style:border-line-width-left"),
    ),
    p(
        "RightBorder",
        Group::TableCell,
        Border("fo:border-right", "style:border-line-width-right"),
    ),
    p(
        "VertOrient",
        Group::TableCell,
        Enum("style:vertical-align", CELL_VERT_ALIGN),
    ),
];

/// A table, row or cell property by its API name.
pub fn table_def(object: TableObject, name: &str) -> Option<&'static PropDef> {
    let list = match object {
        TableObject::Table => TABLE_PROPERTIES,
        TableObject::Row => ROW_PROPERTIES,
        TableObject::Cell => CELL_PROPERTIES,
    };
    list.iter().find(|d| d.name == name)
}

/// Reads a property described by `d` directly set on `style`.
pub fn get_def(style: &Element, d: &PropDef, fonts: FontLookup) -> Option<Value> {
    let el = group_el(style, d.group)?;
    read(el, d.conv, fonts)
}

/// Sets a property described by `d` on `style`.
pub fn set_def(style: &mut Element, d: &PropDef, value: &Value) -> Result<(), PropError> {
    let mut attrs: Vec<(String, Option<String>)> = Vec::new();
    write(d, value, &mut attrs, style)?;
    let el = if d.group == Group::Style {
        style
    } else {
        style.child_or_insert(d.group.element())
    };
    for (k, v) in attrs {
        match v {
            Some(v) => el.set_attr(k, v),
            None => {
                el.remove_attr(&k);
            }
        }
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PropError {
    #[error("unknown property `{0}`")]
    Unknown(String),
    #[error("property `{name}` can't take the value {value}")]
    BadValue { name: String, value: String },
}

fn bad(name: &str, v: &Value) -> PropError {
    PropError::BadValue {
        name: name.into(),
        value: format!("{v:?}"),
    }
}

/// Looks up a font declaration's family name by its `style:name`.
pub type FontLookup<'a> = &'a dyn Fn(&str) -> Option<String>;

fn group_el(style: &Element, g: Group) -> Option<&Element> {
    if g == Group::Style {
        Some(style)
    } else {
        style.child(g.element())
    }
}

/// Reads a property directly set on `style` (not inherited). `fonts` resolves font declarations.
pub fn get(style: &Element, name: &str, fonts: FontLookup) -> Option<Value> {
    get_def(style, def(name)?, fonts)
}

/// Sets a property on `style`. A `Value` the property can't hold is an error and changes nothing.
pub fn set(style: &mut Element, name: &str, value: &Value) -> Result<(), PropError> {
    let d = def(name).ok_or_else(|| PropError::Unknown(name.into()))?;
    set_def(style, d, value)
}

/// Whether a property is set directly on `style`.
pub fn is_set(style: &Element, name: &str) -> bool {
    get(style, name, &|_| None).is_some()
}

fn yes(s: &str) -> bool {
    s.trim() == "true"
}

fn tokens(s: &str) -> Vec<&str> {
    s.split_whitespace().collect()
}

const UL_STYLE: &[(&str, i64)] = &[
    ("none", 0),
    ("solid", 1),
    ("dotted", 3),
    ("dash", 5),
    ("long-dash", 6),
    ("dot-dash", 7),
    ("dot-dot-dash", 8),
    ("wave", 10),
    ("small-wave", 9),
];

/// AOO's `FontUnderline` values as ODF style, type and width (`undlihdl.cxx`).
fn underline_parts(v: i64) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match v {
        // DONTKNOW (4) has no ODF value; AOO writes nothing, so it reads back as none.
        0 | 4 => ("none", "", ""),
        1 => ("solid", "single", "auto"),
        2 => ("solid", "double", "auto"),
        3 => ("dotted", "single", "auto"),
        5 => ("dash", "single", "auto"),
        6 => ("long-dash", "single", "auto"),
        7 => ("dot-dash", "single", "auto"),
        8 => ("dot-dot-dash", "single", "auto"),
        9 => ("small-wave", "single", "auto"),
        10 => ("wave", "single", "auto"),
        11 => ("wave", "double", "auto"),
        12 => ("solid", "single", "bold"),
        13 => ("dotted", "single", "bold"),
        14 => ("dash", "single", "bold"),
        15 => ("long-dash", "single", "bold"),
        16 => ("dot-dash", "single", "bold"),
        17 => ("dot-dot-dash", "single", "bold"),
        18 => ("wave", "single", "bold"),
        _ => return None,
    })
}

fn underline_value(el: &Element, base: &str) -> Option<i64> {
    let style = el.attr(&format!("{base}-style"));
    let ty = el.attr(&format!("{base}-type"));
    let width = el.attr(&format!("{base}-width"));
    if style.is_none() && ty.is_none() {
        return None;
    }
    let mut v = match style {
        Some(s) => UL_STYLE
            .iter()
            .find(|(w, _)| *w == s.trim())
            .map(|x| x.1)
            .unwrap_or(1),
        None => 1,
    };
    if ty.map(str::trim) == Some("none") {
        v = 0;
    }
    if v == 0 {
        return Some(0);
    }
    if ty.map(str::trim) == Some("double") {
        v = match v {
            1 => 2,
            10 => 11,
            other => other,
        };
    }
    let bold = matches!(width.map(str::trim), Some("bold") | Some("thick"));
    if bold {
        v = match v {
            1 => 12,
            3 => 13,
            5 => 14,
            6 => 15,
            7 => 16,
            8 => 17,
            10 => 18,
            other => other,
        };
    }
    Some(v)
}

fn read(el: &Element, conv: Conv, fonts: FontLookup) -> Option<Value> {
    Some(match conv {
        Bool(a) => Value::Bool(yes(el.attr(a)?)),
        NamedBool(a, t, _) => Value::Bool(el.attr(a)?.trim() == t),
        Color(a, transparent) => {
            let s = el.attr(a)?;
            if transparent && s.trim() == "transparent" {
                Value::Int(-1)
            } else {
                Value::Int(parse_color(s)?)
            }
        }
        ColorAuto => {
            if el.attr("style:use-window-font-color").map(yes) == Some(true) {
                Value::Int(-1)
            } else {
                Value::Int(parse_color(el.attr("fo:color")?)?)
            }
        }
        Length(a) => Value::Int(parse_length(el.attr(a)?)?),
        LengthOrNormal(a) => {
            let s = el.attr(a)?;
            if s.trim() == "normal" {
                Value::Int(0)
            } else {
                Value::Int(parse_length(s)?)
            }
        }
        Points(a) => Value::Float(parse_points(el.attr(a)?)?),
        Percent(a) => Value::Int(parse_percent(el.attr(a)?)?),
        Int(a) => Value::Int(el.attr(a)?.trim().parse().ok()?),
        Str(a) => Value::Str(el.attr(a)?.to_string()),
        Enum(a, table) => {
            let s = el.attr(a)?.trim();
            Value::Int(table.iter().find(|(w, _)| *w == s)?.1)
        }
        Weight(a) => {
            let s = el.attr(a)?.trim();
            let css = match s {
                "normal" => 400,
                "bold" => 700,
                n => n.parse().ok()?,
            };
            // VCLUnoHelper::ConvertFontWeight, by way of xmloff's weight table.
            Value::Float(match css {
                ..=100 => 50.0,
                101..=200 => 60.0,
                201..=300 => 75.0,
                301..=400 => 100.0,
                401..=500 => 100.0,
                501..=600 => 110.0,
                601..=700 => 150.0,
                701..=800 => 175.0,
                _ => 200.0,
            })
        }
        Underline(base) => Value::Int(underline_value(el, base)?),
        UnderlineColor(a) => {
            let s = el.attr(a)?.trim();
            if s == "font-color" {
                Value::Int(-1)
            } else {
                Value::Int(parse_color(s)?)
            }
        }
        UnderlineHasColor(a) => Value::Bool(el.attr(a)?.trim() != "font-color"),
        Strikeout => {
            let style = el.attr("style:text-line-through-style");
            let ty = el.attr("style:text-line-through-type");
            if style.is_none() && ty.is_none() {
                return None;
            }
            let text = el.attr("style:text-line-through-text").unwrap_or("");
            let none = style.map(str::trim) == Some("none") || ty.map(str::trim) == Some("none");
            Value::Int(if none {
                0
            } else if text == "/" {
                5
            } else if text == "X" {
                6
            } else if ty.map(str::trim) == Some("double") {
                2
            } else if matches!(
                el.attr("style:text-line-through-width").map(str::trim),
                Some("bold") | Some("thick")
            ) {
                4
            } else {
                1
            })
        }
        LineMode => Value::Bool(
            [
                "style:text-underline-mode",
                "style:text-overline-mode",
                "style:text-line-through-mode",
            ]
            .iter()
            .find_map(|a| el.attr(a))?
            .trim()
                == "skip-white-space",
        ),
        Emphasis => {
            let mut v = 0;
            for t in tokens(el.attr("style:text-emphasize")?) {
                v |= match t {
                    "dot" => 1,
                    "circle" => 2,
                    "disc" => 3,
                    "accent" => 4,
                    "above" => 0x1000,
                    "below" => 0x2000,
                    _ => 0,
                };
            }
            if v & 0xFFF == 0 {
                v = 0;
            }
            Value::Int(v)
        }
        Escapement => {
            let t = tokens(el.attr("style:text-position")?);
            Value::Int(match *t.first()? {
                "super" => 101,
                "sub" => -101,
                s => parse_percent(s)?,
            })
        }
        EscapementHeight => {
            let t = tokens(el.attr("style:text-position")?);
            Value::Int(match t.get(1) {
                Some(h) => parse_percent(h)?,
                None if t.first() == Some(&"0%") => 100,
                None => 58,
            })
        }
        CaseMap => {
            if el.attr("fo:font-variant").map(str::trim) == Some("small-caps") {
                Value::Int(4)
            } else {
                Value::Int(match el.attr("fo:text-transform")?.trim() {
                    "uppercase" => 1,
                    "lowercase" => 2,
                    "capitalize" => 3,
                    _ => 0,
                })
            }
        }
        Locale(lang, country) => {
            let l = el.attr(lang)?;
            let c = el.attr(country).unwrap_or("");
            let norm = |s: &str| if s == "none" { String::new() } else { s.to_string() };
            Value::record([
                ("Language", Value::Str(norm(l))),
                ("Country", Value::Str(norm(c))),
                ("Variant", Value::Str(String::new())),
            ])
        }
        RotationAngle => {
            let deg: f64 = el
                .attr("style:text-rotation-angle")?
                .trim()
                .trim_end_matches("deg")
                .parse()
                .ok()?;
            Value::Int((deg * 10.0).round() as i64)
        }
        Shadowed => Value::Bool(el.attr("fo:text-shadow")?.trim() != "none"),
        FontName(name, family) => {
            if let Some(n) = el.attr(name) {
                Value::Str(fonts(n).unwrap_or_else(|| n.to_string()))
            } else {
                Value::Str(unquote(el.attr(family)?))
            }
        }
        ShadowFormat => {
            let s = el.attr("style:shadow")?.trim();
            if s == "none" {
                return Some(Value::record([
                    ("Location", Value::Int(0)),
                    ("ShadowWidth", Value::Int(0)),
                    ("IsTransparent", Value::Bool(false)),
                    ("Color", Value::Int(0x808080)),
                ]));
            }
            let mut color = 0x808080;
            let mut lens = Vec::new();
            for t in tokens(s) {
                if let Some(c) = parse_color(t) {
                    color = c;
                } else if let Some(l) = parse_length(t) {
                    lens.push(l);
                }
            }
            let (x, y) = (*lens.first()?, *lens.get(1)?);
            let loc = match (x >= 0, y >= 0) {
                (false, false) => 1,
                (true, false) => 2,
                (false, true) => 3,
                (true, true) => 4,
            };
            Value::record([
                ("Location", Value::Int(loc)),
                ("ShadowWidth", Value::Int(x.abs().max(y.abs()))),
                ("IsTransparent", Value::Bool(false)),
                ("Color", Value::Int(color)),
            ])
        }
        Border(side, widths) => {
            let s = el.attr(side).or_else(|| el.attr("fo:border"))?;
            let w = el.attr(widths).or_else(|| el.attr("style:border-line-width"));
            border_value(s, w)?
        }
        LineSpacing => {
            if let Some(h) = el.attr("fo:line-height") {
                if let Some(pc) = parse_percent(h) {
                    line_spacing(0, pc)
                } else if h.trim() == "normal" {
                    line_spacing(0, 100)
                } else {
                    line_spacing(3, parse_length(h)?)
                }
            } else if let Some(h) = el.attr("style:line-height-at-least") {
                line_spacing(1, parse_length(h)?)
            } else {
                line_spacing(2, parse_length(el.attr("style:line-spacing")?)?)
            }
        }
        Break => {
            let before = el.attr("fo:break-before").map(str::trim);
            let after = el.attr("fo:break-after").map(str::trim);
            if before.is_none() && after.is_none() {
                return None;
            }
            // com.sun.star.style.BreakType
            Value::Int(match (before, after) {
                (Some("column"), _) => 1,
                (Some("page"), _) => 4,
                (_, Some("column")) => 2,
                (_, Some("page")) => 5,
                _ => 0,
            })
        }
    })
}

fn line_spacing(mode: i64, height: i64) -> Value {
    Value::record([("Mode", Value::Int(mode)), ("Height", Value::Int(height))])
}

fn unquote(s: &str) -> String {
    s.trim().trim_matches(|c| c == '\'' || c == '"').to_string()
}

/// `com.sun.star.table.BorderLine` from `fo:border-*` and `style:border-line-width-*`.
fn border_value(s: &str, widths: Option<&str>) -> Option<Value> {
    let mut color = 0;
    let mut width = 0;
    let mut style = "solid";
    for t in tokens(s) {
        if let Some(c) = parse_color(t) {
            color = c;
        } else if let Some(l) = parse_length(t) {
            width = l;
        } else {
            style = match t {
                "none" | "hidden" => "none",
                "double" => "double",
                _ => style,
            };
        }
    }
    let (mut inner, mut outer, mut dist) = (0, width, 0);
    if style == "none" {
        outer = 0;
    } else if style == "double"
        && let Some(w) = widths
    {
        let l: Vec<i64> = tokens(w).iter().filter_map(|t| parse_length(t)).collect();
        if l.len() == 3 {
            (inner, dist, outer) = (l[0], l[1], l[2]);
        }
    }
    Some(Value::record([
        ("Color", Value::Int(color)),
        ("InnerLineWidth", Value::Int(inner)),
        ("OuterLineWidth", Value::Int(outer)),
        ("LineDistance", Value::Int(dist)),
    ]))
}

type Attrs = Vec<(String, Option<String>)>;

fn put(out: &mut Attrs, k: &str, v: impl Into<String>) {
    out.push((k.to_string(), Some(v.into())));
}

fn drop_attr(out: &mut Attrs, k: &str) {
    out.push((k.to_string(), None));
}

fn int(d: &PropDef, v: &Value) -> Result<i64, PropError> {
    v.as_int().ok_or_else(|| bad(d.name, v))
}

fn write(d: &PropDef, v: &Value, out: &mut Attrs, style: &Element) -> Result<(), PropError> {
    let b = |v: &Value| v.as_bool().ok_or_else(|| bad(d.name, v));
    match d.conv {
        Bool(a) => put(out, a, if b(v)? { "true" } else { "false" }),
        NamedBool(a, t, f) => put(out, a, if b(v)? { t } else { f }),
        Color(a, transparent) => {
            let c = int(d, v)?;
            if c < 0 && transparent {
                put(out, a, "transparent");
            } else {
                put(out, a, format_color(c));
            }
        }
        ColorAuto => {
            let c = int(d, v)?;
            if c < 0 {
                put(out, "style:use-window-font-color", "true");
            } else {
                put(out, "fo:color", format_color(c));
                drop_attr(out, "style:use-window-font-color");
            }
        }
        Length(a) => put(out, a, format_length(int(d, v)?)),
        LengthOrNormal(a) => {
            let l = int(d, v)?;
            put(
                out,
                a,
                if l == 0 {
                    "normal".to_string()
                } else {
                    format_length(l)
                },
            );
        }
        Points(a) => put(out, a, format_points(v.as_float().ok_or_else(|| bad(d.name, v))?)),
        Percent(a) => put(out, a, format!("{}%", int(d, v)?)),
        Int(a) => put(out, a, int(d, v)?.to_string()),
        Str(a) => put(out, a, v.as_str().ok_or_else(|| bad(d.name, v))?),
        Enum(a, table) => {
            let n = int(d, v)?;
            let w = table
                .iter()
                .find(|(_, x)| *x == n)
                .ok_or_else(|| bad(d.name, v))?
                .0;
            put(out, a, w);
        }
        Weight(a) => {
            let f = v.as_float().ok_or_else(|| bad(d.name, v))?;
            let w = match f {
                f if f <= 0.0 => return Err(bad(d.name, v)),
                f if f <= 55.0 => "100",
                f if f <= 67.5 => "200",
                f if f <= 87.5 => "300",
                f if f <= 105.0 => "normal",
                f if f <= 130.0 => "600",
                f if f <= 162.5 => "bold",
                f if f <= 187.5 => "800",
                _ => "900",
            };
            put(out, a, w);
        }
        Underline(base) => {
            let (s, t, w) = underline_parts(int(d, v)?).ok_or_else(|| bad(d.name, v))?;
            put(out, &format!("{base}-style"), s);
            if s == "none" {
                drop_attr(out, &format!("{base}-type"));
                drop_attr(out, &format!("{base}-width"));
            } else {
                put(out, &format!("{base}-type"), t);
                put(out, &format!("{base}-width"), w);
            }
        }
        UnderlineColor(a) => {
            let c = int(d, v)?;
            // The colour only shows when the "has colour" flag is set; keep the flag as it is.
            let has = style
                .elements()
                .find_map(|e| e.attr(a))
                .is_some_and(|s| s.trim() != "font-color");
            if has || c >= 0 {
                put(
                    out,
                    a,
                    if c < 0 {
                        "font-color".into()
                    } else {
                        format_color(c)
                    },
                );
            }
        }
        UnderlineHasColor(a) => {
            if !b(v)? {
                put(out, a, "font-color");
            } else {
                let cur = style.elements().find_map(|e| e.attr(a));
                if cur.is_none_or(|s| s.trim() == "font-color") {
                    put(out, a, "#000000");
                }
            }
        }
        Strikeout => {
            let n = int(d, v)?;
            let (s, t, w, x) = match n {
                // DONTKNOW (3) has no line of its own; Writer writes it as none.
                0 | 3 => ("none", "", "", ""),
                1 => ("solid", "single", "", ""),
                2 => ("solid", "double", "", ""),
                4 => ("solid", "single", "bold", ""),
                5 => ("solid", "single", "", "/"),
                6 => ("solid", "single", "", "X"),
                _ => return Err(bad(d.name, v)),
            };
            put(out, "style:text-line-through-style", s);
            for (k, val) in [
                ("style:text-line-through-type", t),
                ("style:text-line-through-width", w),
                ("style:text-line-through-text", x),
            ] {
                if val.is_empty() {
                    drop_attr(out, k);
                } else {
                    put(out, k, val);
                }
            }
        }
        LineMode => {
            let m = if b(v)? { "skip-white-space" } else { "continuous" };
            put(out, "style:text-underline-mode", m);
            put(out, "style:text-overline-mode", m);
            put(out, "style:text-line-through-mode", m);
        }
        Emphasis => {
            let n = int(d, v)?;
            let mark = match n & 0xFFF {
                0 => None,
                1 => Some("dot"),
                2 => Some("circle"),
                3 => Some("disc"),
                4 => Some("accent"),
                _ => return Err(bad(d.name, v)),
            };
            match mark {
                None => put(out, "style:text-emphasize", "none"),
                Some(m) => {
                    let pos = if n & 0x2000 != 0 { "below" } else { "above" };
                    put(out, "style:text-emphasize", format!("{m} {pos}"));
                }
            }
        }
        Escapement | EscapementHeight => {
            let cur = style
                .child("style:text-properties")
                .and_then(|e| e.attr("style:text-position"))
                .map(|s| s.to_string())
                .unwrap_or_else(|| "0% 100%".into());
            let t = tokens(&cur);
            let mut esc = t.first().copied().unwrap_or("0%").to_string();
            let mut height = t.get(1).copied().unwrap_or("100%").to_string();
            let n = int(d, v)?;
            if matches!(d.conv, Escapement) {
                esc = match n {
                    101 => "super".into(),
                    -101 => "sub".into(),
                    n => format!("{n}%"),
                };
                if n != 0 && t.get(1).is_none() {
                    height = "58%".into();
                }
            } else {
                height = format!("{n}%");
            }
            put(out, "style:text-position", format!("{esc} {height}"));
        }
        CaseMap => {
            let n = int(d, v)?;
            if n == 4 {
                put(out, "fo:font-variant", "small-caps");
                put(out, "fo:text-transform", "none");
            } else {
                let t = match n {
                    0 => "none",
                    1 => "uppercase",
                    2 => "lowercase",
                    3 => "capitalize",
                    _ => return Err(bad(d.name, v)),
                };
                put(out, "fo:text-transform", t);
                put(out, "fo:font-variant", "normal");
            }
        }
        Locale(lang, country) => {
            let l = v
                .field("Language")
                .and_then(Value::as_str)
                .ok_or_else(|| bad(d.name, v))?;
            let c = v.field("Country").and_then(Value::as_str).unwrap_or("");
            put(out, lang, if l.is_empty() { "none" } else { l });
            put(out, country, if c.is_empty() { "none" } else { c });
        }
        RotationAngle => {
            let n = int(d, v)?;
            put(out, "style:text-rotation-angle", (n / 10).to_string());
        }
        Shadowed => put(out, "fo:text-shadow", if b(v)? { "1pt 1pt" } else { "none" }),
        FontName(name, family) => {
            let s = v.as_str().ok_or_else(|| bad(d.name, v))?;
            drop_attr(out, name);
            let quoted = if s.contains(' ') {
                format!("'{s}'")
            } else {
                s.to_string()
            };
            put(out, family, quoted);
        }
        ShadowFormat => {
            let loc = v
                .field("Location")
                .and_then(Value::as_int)
                .ok_or_else(|| bad(d.name, v))?;
            let w = v.field("ShadowWidth").and_then(Value::as_int).unwrap_or(0);
            let c = v.field("Color").and_then(Value::as_int).unwrap_or(0x808080);
            let (x, y) = match loc {
                0 => {
                    put(out, "style:shadow", "none");
                    return Ok(());
                }
                1 => (-w, -w),
                2 => (w, -w),
                3 => (-w, w),
                4 => (w, w),
                _ => return Err(bad(d.name, v)),
            };
            put(
                out,
                "style:shadow",
                format!("{} {} {}", format_color(c), format_length(x), format_length(y)),
            );
        }
        Border(side, widths) => {
            let f = |k| v.field(k).and_then(Value::as_int).unwrap_or(0);
            let (c, inner, outer, dist) = (
                f("Color"),
                f("InnerLineWidth"),
                f("OuterLineWidth"),
                f("LineDistance"),
            );
            if inner == 0 && outer == 0 {
                put(out, side, "none");
                drop_attr(out, widths);
            } else if inner == 0 || outer == 0 {
                put(
                    out,
                    side,
                    format!("{} solid {}", format_length(inner + outer), format_color(c)),
                );
                drop_attr(out, widths);
            } else {
                put(
                    out,
                    side,
                    format!(
                        "{} double {}",
                        format_length(inner + outer + dist),
                        format_color(c)
                    ),
                );
                put(
                    out,
                    widths,
                    format!(
                        "{} {} {}",
                        format_length(inner),
                        format_length(dist),
                        format_length(outer)
                    ),
                );
            }
        }
        LineSpacing => {
            let mode = v
                .field("Mode")
                .and_then(Value::as_int)
                .ok_or_else(|| bad(d.name, v))?;
            let h = v
                .field("Height")
                .and_then(Value::as_int)
                .ok_or_else(|| bad(d.name, v))?;
            for a in [
                "fo:line-height",
                "style:line-height-at-least",
                "style:line-spacing",
            ] {
                drop_attr(out, a);
            }
            match mode {
                0 => put(out, "fo:line-height", format!("{h}%")),
                1 => put(out, "style:line-height-at-least", format_length(h)),
                2 => put(out, "style:line-spacing", format_length(h)),
                3 => put(out, "fo:line-height", format_length(h)),
                _ => return Err(bad(d.name, v)),
            }
        }
        Break => {
            let (before, after) = match int(d, v)? {
                0 => ("auto", "auto"),
                1 | 3 => ("column", "auto"),
                2 => ("auto", "column"),
                4 | 6 => ("page", "auto"),
                5 => ("auto", "page"),
                _ => return Err(bad(d.name, v)),
            };
            put(out, "fo:break-before", before);
            put(out, "fo:break-after", after);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style() -> Element {
        Element::new("style:style")
            .with_attr("style:name", "T1")
            .with_attr("style:family", "text")
    }

    fn round_trip(name: &str, v: Value) {
        let mut s = style();
        set(&mut s, name, &v).unwrap();
        assert_eq!(get(&s, name, &|_| None), Some(v), "{name}: {s:?}");
    }

    #[test]
    fn character_properties_read_back_as_written() {
        round_trip("CharBackColor", Value::Int(0x00FF00));
        round_trip("CharBackColor", Value::Int(-1));
        round_trip("CharColor", Value::Int(0xFF0000));
        round_trip("CharColor", Value::Int(-1));
        round_trip("CharHeight", Value::Float(14.5));
        round_trip("CharWeight", Value::Float(150.0));
        round_trip("CharPosture", Value::Int(2));
        for u in [0, 1, 2, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18] {
            round_trip("CharUnderline", Value::Int(u));
        }
        for s in [0, 1, 2, 4, 5, 6] {
            round_trip("CharStrikeout", Value::Int(s));
        }
        for c in 0..=4 {
            round_trip("CharCaseMap", Value::Int(c));
        }
        for e in [0, 0x1001, 0x1002, 0x2003, 0x2004] {
            round_trip("CharEmphasis", Value::Int(e));
        }
        round_trip("CharEscapement", Value::Int(101));
        round_trip("CharEscapement", Value::Int(-33));
        round_trip("CharKerning", Value::Int(106));
        round_trip("CharRotation", Value::Int(900));
        round_trip("CharScaleWidth", Value::Int(150));
        round_trip("CharWordMode", Value::Bool(true));
        round_trip("CharHidden", Value::Bool(true));
        round_trip("CharHidden", Value::Bool(false));
        round_trip("CharFontName", Value::Str("Times New Roman".into()));
        round_trip(
            "CharLocale",
            Value::record([
                ("Language", "zh".into()),
                ("Country", "CN".into()),
                ("Variant", "".into()),
            ]),
        );
    }

    #[test]
    fn escapement_and_its_height_share_one_attribute() {
        let mut s = style();
        set(&mut s, "CharEscapement", &Value::Int(101)).unwrap();
        set(&mut s, "CharEscapementHeight", &Value::Int(70)).unwrap();
        assert_eq!(
            s.child("style:text-properties")
                .unwrap()
                .attr("style:text-position"),
            Some("super 70%")
        );
        assert_eq!(get(&s, "CharEscapement", &|_| None), Some(Value::Int(101)));
        assert_eq!(get(&s, "CharEscapementHeight", &|_| None), Some(Value::Int(70)));
    }

    #[test]
    fn underline_colour_needs_its_flag() {
        let mut s = style();
        set(&mut s, "CharUnderline", &Value::Int(1)).unwrap();
        set(&mut s, "CharUnderlineHasColor", &Value::Bool(true)).unwrap();
        set(&mut s, "CharUnderlineColor", &Value::Int(0xFF00FF)).unwrap();
        assert_eq!(
            get(&s, "CharUnderlineHasColor", &|_| None),
            Some(Value::Bool(true))
        );
        assert_eq!(
            get(&s, "CharUnderlineColor", &|_| None),
            Some(Value::Int(0xFF00FF))
        );
    }

    #[test]
    fn paragraph_borders_and_shadows() {
        let mut s = style();
        let line = Value::record([
            ("Color", Value::Int(0xFF0000)),
            ("InnerLineWidth", Value::Int(5)),
            ("OuterLineWidth", Value::Int(10)),
            ("LineDistance", Value::Int(20)),
        ]);
        set(&mut s, "TopBorder", &line).unwrap();
        assert_eq!(get(&s, "TopBorder", &|_| None), Some(line));
        let shadow = Value::record([
            ("Location", Value::Int(4)),
            ("ShadowWidth", Value::Int(176)),
            ("IsTransparent", Value::Bool(false)),
            ("Color", Value::Int(0x00FF00)),
        ]);
        set(&mut s, "ParaShadowFormat", &shadow).unwrap();
        assert_eq!(get(&s, "ParaShadowFormat", &|_| None), Some(shadow));
        round_trip(
            "ParaLineSpacing",
            Value::record([("Mode", Value::Int(0)), ("Height", Value::Int(150))]),
        );
        round_trip(
            "ParaLineSpacing",
            Value::record([("Mode", Value::Int(3)), ("Height", Value::Int(500))]),
        );
        round_trip("ParaAdjust", Value::Int(3));
        round_trip("BreakType", Value::Int(4));
    }

    #[test]
    fn unknown_properties_and_bad_values_are_errors() {
        let mut s = style();
        assert!(matches!(
            set(&mut s, "NoSuchThing", &Value::Int(1)),
            Err(PropError::Unknown(_))
        ));
        assert!(matches!(
            set(&mut s, "CharUnderline", &Value::Int(99)),
            Err(PropError::BadValue { .. })
        ));
        assert_eq!(s, style(), "a refused value changes nothing");
    }
}
