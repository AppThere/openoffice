//! Character and paragraph formatting, styles and lists (`sw/source/ui/shells/txtattr.cxx`,
//! `textsh1.cxx`, `basesh.cxx`).
//!
//! Formatting with nothing selected applies to the word the cursor is in, as Writer does; with
//! the cursor between words it changes nothing here, since there is no pending format for the
//! next characters typed.

use rso_model_core::Value as MV;
use rso_model_text::edit::{Cursor, Pos, TextId, cell_name};
use serde_json::{Map, Value, json};

use super::{def, failed, invalid, ok, to_json, to_model};
use crate::session::{Session, is_word_char};
use crate::{CommandError, CommandSpec};

/// AOO's font size list (`FontList::GetStdSizeAry`), which Grow and Shrink step through.
const SIZES: &[f64] = &[
    6.0, 7.0, 8.0, 9.0, 10.0, 10.5, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0,
    32.0, 36.0, 40.0, 44.0, 48.0, 54.0, 60.0, 66.0, 72.0, 80.0, 88.0, 96.0,
];

/// The default tab stop distance, which Increase Indent adds (1.25 cm).
const INDENT_STEP: i64 = 1250;
/// The step of Increase Paragraph Spacing (about 1 mm, 57 twips).
const SPACE_STEP: i64 = 100;

/// Properties the character and paragraph dialogs show.
const CHAR_PROPS: &[&str] = &[
    "CharFontName",
    "CharHeight",
    "CharWeight",
    "CharPosture",
    "CharUnderline",
    "CharStrikeout",
    "CharColor",
    "CharBackColor",
    "CharShadowed",
    "CharContoured",
    "CharCaseMap",
    "CharEscapement",
    "CharEscapementHeight",
];
const PARA_PROPS: &[&str] = &[
    "ParaAdjust",
    "ParaLeftMargin",
    "ParaRightMargin",
    "ParaFirstLineIndent",
    "ParaTopMargin",
    "ParaBottomMargin",
    "ParaLineSpacing",
    "ParaBackColor",
    "ParaStyleName",
];

macro_rules! toggle {
    ($id:literal, $label:literal, $uno:literal, $key:expr, $arg:literal, $prop:literal, $on:expr, $off:expr) => {{
        let d = def($id, $label, $uno, "Format/Character", |s, p| {
            s.toggle($id, p, $arg, $prop, $on, $off)
        })
        .param($arg, "boolean", "On or off; leave out to switch.");
        let k: Option<&'static str> = $key;
        match k {
            Some(k) => d.key(k).done(),
            None => d.done(),
        }
    }};
}

pub(crate) fn commands() -> Vec<CommandSpec<Session>> {
    const C: &str = "Format/Character";
    const P: &str = "Format/Paragraph";
    vec![
        toggle!(
            "writer.format.bold",
            "Bold",
            ".uno:Bold",
            Some("Ctrl+B"),
            "Bold",
            "CharWeight",
            MV::Float(150.0),
            MV::Float(100.0)
        ),
        toggle!(
            "writer.format.italic",
            "Italic",
            ".uno:Italic",
            Some("Ctrl+I"),
            "Italic",
            "CharPosture",
            MV::Int(2),
            MV::Int(0)
        ),
        toggle!(
            "writer.format.underline",
            "Underline",
            ".uno:Underline",
            Some("Ctrl+U"),
            "Underline",
            "CharUnderline",
            MV::Int(1),
            MV::Int(0)
        ),
        toggle!(
            "writer.format.underline_double",
            "Underline: Double",
            ".uno:UnderlineDouble",
            Some("Ctrl+D"),
            "UnderlineDouble",
            "CharUnderline",
            MV::Int(2),
            MV::Int(0)
        ),
        toggle!(
            "writer.format.strikeout",
            "Strikethrough",
            ".uno:Strikeout",
            None,
            "Strikeout",
            "CharStrikeout",
            MV::Int(1),
            MV::Int(0)
        ),
        toggle!(
            "writer.format.shadowed",
            "Shadow",
            ".uno:Shadowed",
            None,
            "Shadowed",
            "CharShadowed",
            MV::Bool(true),
            MV::Bool(false)
        ),
        toggle!(
            "writer.format.outline",
            "Outline",
            ".uno:OutlineFont",
            None,
            "OutlineFont",
            "CharContoured",
            MV::Bool(true),
            MV::Bool(false)
        ),
        toggle!(
            "writer.format.overline",
            "Overline",
            ".uno:Overline",
            None,
            "Overline",
            "CharOverline",
            MV::Int(1),
            MV::Int(0)
        ),
        def(
            "writer.format.superscript",
            "Superscript",
            ".uno:SuperScript",
            C,
            |s, _| s.escapement(33),
        )
        .key("Ctrl+Shift+P")
        .done(),
        def(
            "writer.format.subscript",
            "Subscript",
            ".uno:SubScript",
            C,
            |s, _| s.escapement(-33),
        )
        .key("Ctrl+Shift+B")
        .done(),
        def("writer.format.grow", "Increase Font", ".uno:Grow", C, |s, _| {
            s.step_size(true)
        })
        .key("Ctrl+]")
        .done(),
        def("writer.format.shrink", "Reduce Font", ".uno:Shrink", C, |s, _| {
            s.step_size(false)
        })
        .key("Ctrl+[")
        .done(),
        def(
            "writer.format.font_name",
            "Font Name",
            ".uno:CharFontName",
            C,
            |s, p| {
                let name = p["CharFontName.FamilyName"].as_str().unwrap_or_default();
                s.set_char(
                    "writer.format.font_name",
                    &[("CharFontName", MV::Str(name.into()))],
                )
            },
        )
        .required("CharFontName.FamilyName", "string", "The font family.")
        .done(),
        def(
            "writer.format.font_size",
            "Font Size",
            ".uno:FontHeight",
            C,
            |s, p| {
                let h = p["FontHeight.Height"].as_f64().unwrap_or(12.0);
                s.set_char("writer.format.font_size", &[("CharHeight", MV::Float(h))])
            },
        )
        .required("FontHeight.Height", "number", "The size in points.")
        .done(),
        def(
            "writer.format.font_color",
            "Font Color",
            ".uno:Color",
            C,
            |s, p| {
                let c = p["Color"].as_i64().unwrap_or(-1);
                s.set_char("writer.format.font_color", &[("CharColor", MV::Int(c))])
            },
        )
        .required("Color", "number", "The colour as 0xRRGGBB, or -1 for automatic.")
        .done(),
        def(
            "writer.format.highlight",
            "Highlighting",
            ".uno:BackColor",
            C,
            |s, p| {
                let c = p["BackColor"].as_i64().unwrap_or(-1);
                s.set_char("writer.format.highlight", &[("CharBackColor", MV::Int(c))])
            },
        )
        .required("BackColor", "number", "The colour as 0xRRGGBB, or -1 for none.")
        .done(),
        def(
            "writer.format.clear",
            "Clear Direct Formatting",
            ".uno:ResetAttributes",
            C,
            |s, _| {
                for c in s.targets() {
                    s.doc
                        .text
                        .clear_direct_formatting(&c)
                        .map_err(|e| failed("writer.format.clear", e))?;
                }
                ok()
            },
        )
        .key("Ctrl+M")
        .done(),
        def(
            "writer.format.upper",
            "UPPERCASE",
            ".uno:ChangeCaseToUpper",
            C,
            |s, _| s.change_case(Case::Upper),
        )
        .done(),
        def(
            "writer.format.lower",
            "lowercase",
            ".uno:ChangeCaseToLower",
            C,
            |s, _| s.change_case(Case::Lower),
        )
        .done(),
        def(
            "writer.format.title_case",
            "Capitalize Every Word",
            ".uno:ChangeCaseToTitleCase",
            C,
            |s, _| s.change_case(Case::Title),
        )
        .done(),
        def(
            "writer.format.sentence_case",
            "Sentence case",
            ".uno:ChangeCaseToSentenceCase",
            C,
            |s, _| s.change_case(Case::Sentence),
        )
        .done(),
        def(
            "writer.format.toggle_case",
            "tOGGLE cASE",
            ".uno:ChangeCaseToToggleCase",
            C,
            |s, _| s.change_case(Case::Toggle),
        )
        .done(),
        def(
            "writer.format.character",
            "Character",
            ".uno:FontDialog",
            C,
            |s, p| s.dialog("writer.format.character", p, CHAR_PROPS),
        )
        .param(
            "Properties",
            "object",
            "Character properties to set by their API names; leave out to read them.",
        )
        .done(),
        def(
            "writer.format.align_left",
            "Align Left",
            ".uno:LeftPara",
            P,
            |s, _| s.set_para("writer.format.align_left", "ParaAdjust", MV::Int(0)),
        )
        .key("Ctrl+L")
        .done(),
        def(
            "writer.format.align_right",
            "Align Right",
            ".uno:RightPara",
            P,
            |s, _| s.set_para("writer.format.align_right", "ParaAdjust", MV::Int(1)),
        )
        .key("Ctrl+R")
        .done(),
        def(
            "writer.format.center",
            "Centered",
            ".uno:CenterPara",
            P,
            |s, _| s.set_para("writer.format.center", "ParaAdjust", MV::Int(3)),
        )
        .key("Ctrl+E")
        .done(),
        def(
            "writer.format.justify",
            "Justified",
            ".uno:JustifyPara",
            P,
            |s, _| s.set_para("writer.format.justify", "ParaAdjust", MV::Int(2)),
        )
        .key("Ctrl+J")
        .done(),
        def(
            "writer.format.spacing_1",
            "Line Spacing: 1",
            ".uno:SpacePara1",
            P,
            |s, _| s.line_spacing(100),
        )
        .key("Ctrl+1")
        .done(),
        def(
            "writer.format.spacing_15",
            "Line Spacing: 1.5",
            ".uno:SpacePara15",
            P,
            |s, _| s.line_spacing(150),
        )
        .key("Ctrl+5")
        .done(),
        def(
            "writer.format.spacing_2",
            "Line Spacing: 2",
            ".uno:SpacePara2",
            P,
            |s, _| s.line_spacing(200),
        )
        .key("Ctrl+2")
        .done(),
        def(
            "writer.format.indent_more",
            "Increase Indent",
            ".uno:IncrementIndent",
            P,
            |s, _| s.shift_para("writer.format.indent_more", &["ParaLeftMargin"], INDENT_STEP),
        )
        .done(),
        def(
            "writer.format.indent_less",
            "Decrease Indent",
            ".uno:DecrementIndent",
            P,
            |s, _| s.shift_para("writer.format.indent_less", &["ParaLeftMargin"], -INDENT_STEP),
        )
        .done(),
        def(
            "writer.format.spacing_more",
            "Increase Spacing",
            ".uno:ParaspaceIncrease",
            P,
            |s, _| {
                s.shift_para(
                    "writer.format.spacing_more",
                    &["ParaTopMargin", "ParaBottomMargin"],
                    SPACE_STEP,
                )
            },
        )
        .done(),
        def(
            "writer.format.spacing_less",
            "Decrease Spacing",
            ".uno:ParaspaceDecrease",
            P,
            |s, _| {
                s.shift_para(
                    "writer.format.spacing_less",
                    &["ParaTopMargin", "ParaBottomMargin"],
                    -SPACE_STEP,
                )
            },
        )
        .done(),
        def(
            "writer.format.paragraph",
            "Paragraph",
            ".uno:ParagraphDialog",
            P,
            |s, p| s.dialog("writer.format.paragraph", p, PARA_PROPS),
        )
        .param(
            "Properties",
            "object",
            "Paragraph properties to set by their API names; leave out to read them.",
        )
        .done(),
        def(
            "writer.format.style",
            "Apply Style",
            ".uno:StyleApply",
            "Format/Styles",
            style,
        )
        .required("Style", "string", "The style's name, such as Heading 1.")
        .param(
            "FamilyName",
            "string",
            "ParagraphStyles (the default) or CharacterStyles.",
        )
        .done(),
        def("writer.format.get", "Properties", "", "Format", |s, p| {
            let names: Vec<String> = match &p["Names"] {
                Value::Array(a) => a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
                _ => {
                    return Err(invalid(
                        "writer.format.get",
                        "Names must be a list of property names",
                    ));
                }
            };
            let mut out = Map::new();
            for n in names {
                let v = s
                    .cursor_property(&n)
                    .map_err(|e| invalid("writer.format.get", e))?;
                out.insert(n, to_json(&v));
            }
            Ok(Value::Object(out))
        })
        .reads()
        .required("Names", "array", "Property names, as the text API names them.")
        .done(),
        def("writer.format.set", "Set Properties", "", "Format", |s, p| {
            let Some(props) = p["Properties"].as_object() else {
                return Err(invalid("writer.format.set", "Properties must be an object"));
            };
            let props: Vec<(String, MV)> = props.iter().map(|(k, v)| (k.clone(), to_model(v))).collect();
            s.apply(&props, false)
                .map_err(|e| failed("writer.format.set", e))?;
            ok()
        })
        .required(
            "Properties",
            "object",
            "Properties to set on the selection, by their API names.",
        )
        .done(),
        def(
            "writer.list.bullets",
            "Bullets On/Off",
            ".uno:DefaultBullet",
            "Format/Bullets and Numbering",
            |s, _| s.list(false),
        )
        .done(),
        def(
            "writer.list.numbering",
            "Numbering On/Off",
            ".uno:DefaultNumbering",
            "Format/Bullets and Numbering",
            |s, _| s.list(true),
        )
        .key("F12")
        .done(),
        def(
            "writer.list.off",
            "No List",
            ".uno:RemoveBullets",
            "Format/Bullets and Numbering",
            |s, _| {
                for (text, a, b) in s.para_ranges() {
                    s.doc
                        .text
                        .set_list(&text, a, b, None)
                        .map_err(|e| failed("writer.list.off", e))?;
                }
                ok()
            },
        )
        .done(),
    ]
}

#[derive(Clone, Copy)]
pub(crate) enum Case {
    Upper,
    Lower,
    Title,
    Sentence,
    Toggle,
}

fn style(s: &mut Session, p: &Value) -> Result<Value, CommandError> {
    const ID: &str = "writer.format.style";
    let name = p["Style"].as_str().unwrap_or_default();
    let family = p["FamilyName"].as_str().unwrap_or("ParagraphStyles");
    let prop = match family {
        "ParagraphStyles" => "ParaStyleName",
        "CharacterStyles" => "CharStyleName",
        other => return Err(invalid(ID, format!("can't apply a style from {other}"))),
    };
    let props = [(prop.to_string(), MV::Str(name.into()))];
    s.apply(&props, prop == "ParaStyleName")
        .map_err(|e| failed(ID, e))?;
    ok()
}

impl Session {
    /// The text ranges formatting applies to: each selected cell's text, each selected range,
    /// or the word the cursor is in.
    pub(crate) fn targets(&self) -> Vec<Cursor> {
        if let Some(r) = &self.sel.cells {
            let ((c0, r0), (c1, r1)) = r.bounds();
            let mut out = Vec::new();
            for row in r0..=r1 {
                for col in c0..=c1 {
                    let text = TextId::Cell {
                        table: r.table,
                        cell: cell_name(col, row),
                    };
                    if !self.doc.text.cell_names(r.table).contains(&cell_name(col, row)) {
                        continue;
                    }
                    let last = self.para_count(&text).saturating_sub(1);
                    out.push(Cursor {
                        anchor: Pos::default(),
                        point: Pos {
                            para: last,
                            offset: self.para_len(&text, last),
                        },
                        text,
                    });
                }
            }
            return out;
        }
        let mut out: Vec<Cursor> = self.sel.more.clone();
        if self.sel.cursor.is_collapsed() {
            // Only a cursor inside a word formats the word; at either end of it the formatting
            // waits for what is typed (`SwCursor::IsInWordWT`).
            let at = self.sel.cursor.point.offset;
            out.extend(self.word_at().filter(|w| {
                let (a, b) = (
                    w.anchor.offset.min(w.point.offset),
                    w.anchor.offset.max(w.point.offset),
                );
                a < at && at < b
            }));
        } else {
            out.push(self.sel.cursor.clone());
        }
        out
    }

    /// The paragraphs the selection touches, as `(text, first, last)`.
    pub(crate) fn para_ranges(&self) -> Vec<(TextId, usize, usize)> {
        if self.sel.cells.is_some() {
            return self
                .targets()
                .into_iter()
                .map(|c| {
                    let (a, b) = c.range();
                    (c.text, a.para, b.para)
                })
                .collect();
        }
        let mut out = Vec::new();
        for c in self.sel.more.iter().chain(std::iter::once(&self.sel.cursor)) {
            let (a, b) = c.range();
            out.push((c.text.clone(), a.para, b.para));
        }
        out
    }

    /// Sets properties on the selection: character properties on the selected text (the word
    /// the cursor is in when nothing is selected), paragraph properties on each paragraph.
    pub(crate) fn apply(&mut self, props: &[(String, MV)], para: bool) -> Result<(), String> {
        let targets: Vec<Cursor> = if para || props.iter().all(|(k, _)| is_para_prop(k)) {
            self.para_ranges()
                .into_iter()
                .map(|(text, a, b)| Cursor {
                    text,
                    anchor: Pos { para: a, offset: 0 },
                    point: Pos { para: b, offset: 0 },
                })
                .collect()
        } else {
            self.targets()
        };
        if targets.is_empty() && !para && self.sel.cursor.is_collapsed() {
            // Nothing to format: the formatting waits for what is typed here next.
            let cursor = self.sel.cursor.clone();
            let mut pending = match self.pending.take() {
                Some((c, p)) if c == cursor => p,
                _ => vec![],
            };
            for (k, v) in props {
                pending.retain(|(n, _)| n != k);
                pending.push((k.clone(), v.clone()));
            }
            self.pending = Some((cursor, pending));
            return Ok(());
        }
        for c in targets {
            for (k, v) in props {
                self.doc.text.set_property(&c, k, v).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    /// A property at the selection, counting formatting waiting to be typed.
    pub(crate) fn cursor_property(&self, name: &str) -> Result<MV, String> {
        if let Some((c, props)) = &self.pending
            && *c == self.sel.cursor
            && let Some((_, v)) = props.iter().find(|(k, _)| k == name)
        {
            return Ok(v.clone());
        }
        self.doc
            .text
            .get_property(&self.sel.cursor, name)
            .map_err(|e| e.to_string())
    }

    fn set_char(&mut self, id: &str, props: &[(&str, MV)]) -> Result<Value, CommandError> {
        let props: Vec<(String, MV)> = props.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
        self.apply(&props, false).map_err(|e| failed(id, e))?;
        ok()
    }

    fn set_para(&mut self, id: &str, name: &str, v: MV) -> Result<Value, CommandError> {
        self.apply(&[(name.to_string(), v)], true)
            .map_err(|e| failed(id, e))?;
        ok()
    }

    /// A character attribute switched on or off. Without the argument, it goes on unless the
    /// start of the selection already has it.
    fn toggle(
        &mut self,
        id: &str,
        p: &Value,
        arg: &str,
        prop: &str,
        on: MV,
        off: MV,
    ) -> Result<Value, CommandError> {
        let Some(first) = self.targets().into_iter().next() else {
            let want = match p[arg].as_bool() {
                Some(b) => b,
                None => self.cursor_property(prop).map_err(|e| failed(id, e))? != on,
            };
            return self.set_char(id, &[(prop, if want { on } else { off })]);
        };
        let want = match p[arg].as_bool() {
            Some(b) => b,
            None => {
                let mut probe = first.clone();
                probe.collapse_to_start();
                probe.go_right(&self.doc.text, 1, true);
                let cur = self
                    .doc
                    .text
                    .get_property(&probe, prop)
                    .map_err(|e| failed(id, e))?;
                cur != on
            }
        };
        self.set_char(id, &[(prop, if want { on } else { off })])
    }

    fn escapement(&mut self, esc: i64) -> Result<Value, CommandError> {
        let id = if esc > 0 {
            "writer.format.superscript"
        } else {
            "writer.format.subscript"
        };
        let Some(first) = self.targets().into_iter().next() else {
            return ok();
        };
        let cur = self
            .doc
            .text
            .get_property(&first, "CharEscapement")
            .map_err(|e| failed(id, e))?
            .as_int()
            .unwrap_or(0);
        let on = cur.signum() != esc.signum();
        let (e, h) = if on { (esc, 58) } else { (0, 100) };
        self.set_char(
            id,
            &[
                ("CharEscapement", MV::Int(e)),
                ("CharEscapementHeight", MV::Int(h)),
            ],
        )
    }

    fn step_size(&mut self, grow: bool) -> Result<Value, CommandError> {
        let id = if grow {
            "writer.format.grow"
        } else {
            "writer.format.shrink"
        };
        for c in self.targets() {
            let cur = self
                .doc
                .text
                .get_property(&c, "CharHeight")
                .ok()
                .and_then(|v| match v {
                    MV::Float(f) => Some(f),
                    MV::Int(i) => Some(i as f64),
                    _ => None,
                })
                .unwrap_or(12.0);
            let next = if grow {
                SIZES.iter().copied().find(|&s| s > cur + 0.01).unwrap_or(cur)
            } else {
                SIZES
                    .iter()
                    .rev()
                    .copied()
                    .find(|&s| s < cur - 0.01)
                    .unwrap_or(cur)
            };
            self.doc
                .text
                .set_property(&c, "CharHeight", &MV::Float(next))
                .map_err(|e| failed(id, e))?;
        }
        ok()
    }

    fn line_spacing(&mut self, pc: i64) -> Result<Value, CommandError> {
        let v = MV::Struct(vec![("Mode".into(), MV::Int(0)), ("Height".into(), MV::Int(pc))]);
        self.set_para("writer.format.spacing", "ParaLineSpacing", v)
    }

    /// Adds `step` to paragraph lengths, not going below 0.
    fn shift_para(&mut self, id: &str, names: &[&str], step: i64) -> Result<Value, CommandError> {
        for (text, a, b) in self.para_ranges() {
            for para in a..=b {
                let c = Cursor {
                    text: text.clone(),
                    anchor: Pos { para, offset: 0 },
                    point: Pos { para, offset: 0 },
                };
                for n in names {
                    let cur = self
                        .doc
                        .text
                        .get_property(&c, n)
                        .ok()
                        .and_then(|v| v.as_int())
                        .unwrap_or(0);
                    self.doc
                        .text
                        .set_property(&c, n, &MV::Int((cur + step).max(0)))
                        .map_err(|e| failed(id, e))?;
                }
            }
        }
        ok()
    }

    fn change_case(&mut self, case: Case) -> Result<Value, CommandError> {
        for c in self.targets() {
            let (a, b) = c.range();
            for para in a.para..=b.para {
                let chars = self.para_chars(&c.text, para);
                let from = if para == a.para { a.offset } else { 0 };
                let to = if para == b.para {
                    b.offset.min(chars.len())
                } else {
                    chars.len()
                };
                if from >= to {
                    continue;
                }
                let new = recase(&chars, from, to, case);
                self.doc
                    .text
                    .overwrite_chars(&c.text, para, from, &new)
                    .map_err(|e| failed("writer.format.case", e))?;
            }
        }
        ok()
    }

    /// A dialog of properties: with `Properties`, sets them (as OK does); always returns the
    /// values the dialog shows.
    fn dialog(&mut self, id: &str, p: &Value, shown: &[&str]) -> Result<Value, CommandError> {
        if let Some(props) = p["Properties"].as_object() {
            let props: Vec<(String, MV)> = props.iter().map(|(k, v)| (k.clone(), to_model(v))).collect();
            let para = props.iter().all(|(k, _)| is_para_prop(k));
            self.apply(&props, para).map_err(|e| failed(id, e))?;
        }
        let c = self
            .targets()
            .into_iter()
            .next()
            .unwrap_or_else(|| self.sel.cursor.clone());
        let mut out = Map::new();
        for n in shown {
            if let Ok(v) = self.doc.text.get_property(&c, n) {
                out.insert((*n).to_string(), to_json(&v));
            }
        }
        Ok(Value::Object(out))
    }

    /// Bullets or numbering on for the selected paragraphs, or off if the first is already in
    /// a list of that kind.
    fn list(&mut self, numbered: bool) -> Result<Value, CommandError> {
        let id = if numbered {
            "writer.list.numbering"
        } else {
            "writer.list.bullets"
        };
        let ranges = self.para_ranges();
        let Some((text, first, _)) = ranges.first().cloned() else {
            return ok();
        };
        let is_on = self.doc.text.list_context(&text, first).is_some_and(|ctx| {
            let rules = self.doc.text.numbering_rules(ctx.style.as_deref());
            level_type(&rules) == Some(if numbered { 4 } else { 6 })
        });
        let rules = if is_on {
            None
        } else {
            Some(default_rules(&self.doc.text, numbered))
        };
        for (text, a, b) in ranges {
            self.doc
                .text
                .set_list(&text, a, b, rules.as_ref())
                .map_err(|e| failed(id, e))?;
        }
        Ok(json!({ "on": !is_on }))
    }
}

fn level_type(rules: &MV) -> Option<i64> {
    let MV::Seq(levels) = rules else { return None };
    let MV::Struct(first) = levels.first()? else {
        return None;
    };
    first
        .iter()
        .find(|(k, _)| k == "NumberingType")
        .and_then(|(_, v)| v.as_int())
}

/// The rules Bullets On and Numbering On use: a bullet, or Arabic numbers with a full stop.
fn default_rules(doc: &rso_model_text::model::TextDocument, numbered: bool) -> MV {
    let mut rules = doc.new_numbering_rules();
    for level in 0..10 {
        let props: Vec<(&str, MV)> = if numbered {
            vec![("NumberingType", MV::Int(4)), ("Suffix", MV::Str(".".into()))]
        } else {
            vec![
                ("NumberingType", MV::Int(6)),
                ("BulletChar", MV::Str("\u{2022}".into())),
            ]
        };
        let _ = rso_model_text::model::TextDocument::replace_level(&mut rules, level, &props);
    }
    rules
}

fn is_para_prop(name: &str) -> bool {
    name.starts_with("Para")
        || matches!(
            name,
            "BreakType" | "NumberingStyleName" | "PageDescName" | "OutlineLevel"
        )
}

/// Characters `from..to` of a paragraph, recased.
fn recase(chars: &[char], from: usize, to: usize, case: Case) -> Vec<char> {
    let mut out = Vec::with_capacity(to - from);
    for i in from..to {
        let c = chars[i];
        let word_start = i == 0 || !is_word_char(chars[i - 1]);
        let sentence_start = {
            let mut j = i;
            loop {
                if j == 0 {
                    break true;
                }
                let p = chars[j - 1];
                if matches!(p, '.' | '!' | '?') {
                    break true;
                }
                if !p.is_whitespace() {
                    break false;
                }
                j -= 1;
            }
        };
        let one = |s: String| s.chars().next().unwrap_or(c);
        out.push(match case {
            Case::Upper => one(c.to_uppercase().collect()),
            Case::Lower => one(c.to_lowercase().collect()),
            Case::Title if word_start => one(c.to_uppercase().collect()),
            Case::Title => one(c.to_lowercase().collect()),
            Case::Sentence if sentence_start => one(c.to_uppercase().collect()),
            Case::Sentence => one(c.to_lowercase().collect()),
            Case::Toggle if c.is_uppercase() => one(c.to_lowercase().collect()),
            Case::Toggle => one(c.to_uppercase().collect()),
        });
    }
    out
}
