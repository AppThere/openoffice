//! Dialogs as forms: each field bound to a parameter of the command the dialog runs.
//!
//! A dialog is described once here, and each front end draws it with its own controls. Run with
//! the values the person gave, a form's command does what the dialog's OK button does in AOO
//! (`sw/source/ui/chrdlg`, `sw/source/ui/table/instable.cxx`, `cui/source/dialogs/hltpbase.cxx`).

use rso_engine::session::Session;
use serde_json::{Map, Value, json};

/// What a field holds and how it is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Text,
    /// A whole number.
    Integer {
        min: i64,
        max: i64,
    },
    /// A length kept in 1/100 mm and shown in centimetres.
    Length {
        min_cm: f64,
        max_cm: f64,
    },
    /// A size in points.
    Points {
        min: f64,
        max: f64,
    },
    Bool,
    /// One of a few values, each with its label.
    Choice(&'static [(i64, &'static str)]),
    /// A colour as `0xRRGGBB`.
    Color,
}

impl Kind {
    /// The value shown for a stored value: centimetres for lengths, the number itself otherwise.
    pub fn to_display(self, v: &Value) -> f64 {
        let n = v.as_f64().unwrap_or(0.0);
        match self {
            Kind::Length { .. } => n / 1000.0,
            _ => n,
        }
    }

    /// The stored value for a shown number.
    pub fn from_display(self, shown: f64) -> Value {
        match self {
            Kind::Length { .. } => json!((shown * 1000.0).round() as i64),
            Kind::Points { .. } => json!(shown),
            _ => json!(shown.round() as i64),
        }
    }
}

/// A field's value before the person changes it, when the form does not read one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Initial {
    None,
    Int(i64),
    Bool(bool),
    Str(&'static str),
}

/// One field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    /// The command parameter it fills, or the property inside `Properties` when `prop` is set.
    pub name: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub prop: bool,
    pub initial: Initial,
    /// The command fails without it.
    pub required: bool,
}

const fn field(name: &'static str, label: &'static str, kind: Kind, initial: Initial) -> Field {
    Field {
        name,
        label,
        kind,
        prop: false,
        initial,
        required: false,
    }
}

const fn prop(name: &'static str, label: &'static str, kind: Kind) -> Field {
    Field {
        name,
        label,
        kind,
        prop: true,
        initial: Initial::None,
        required: false,
    }
}

const fn required(f: Field) -> Field {
    Field { required: true, ..f }
}

/// Where a form's starting values come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Read {
    /// The fields' own initial values.
    Defaults,
    /// The selection's current properties (`writer.format.get`).
    Properties,
    /// The command itself, run without parameters, returns them.
    Command,
}

/// A dialog.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Form {
    pub id: &'static str,
    /// The title, with its mnemonic marked by `~` as AOO writes labels.
    pub title: &'static str,
    pub command: &'static str,
    pub fields: &'static [Field],
    pub read: Read,
}

const WEIGHTS: &[(i64, &str)] = &[(100, "Regular"), (150, "Bold")];
const POSTURES: &[(i64, &str)] = &[(0, "Regular"), (2, "Italic")];
const UNDERLINES: &[(i64, &str)] = &[(0, "(Without)"), (1, "Single"), (2, "Double"), (3, "Dotted")];
const STRIKEOUTS: &[(i64, &str)] = &[(0, "(Without)"), (1, "Single"), (2, "Double")];
const ADJUSTS: &[(i64, &str)] = &[(0, "Left"), (1, "Right"), (3, "Center"), (2, "Justified")];
const SEARCH_COMMANDS: &[(i64, &str)] = &[(0, "Find"), (1, "Find All"), (2, "Replace"), (3, "Replace All")];

/// Every form.
pub const FORMS: &[Form] = &[
    Form {
        id: "zoom",
        title: "Zoom & View Layout",
        command: "view.zoom",
        read: Read::Defaults,
        fields: &[required(field(
            "Zoom",
            "Variable (%)",
            Kind::Integer { min: 20, max: 600 },
            Initial::Int(100),
        ))],
    },
    Form {
        id: "insert_table",
        title: "Insert Table",
        command: "writer.insert.table",
        read: Read::Defaults,
        fields: &[
            field("TableName", "Name", Kind::Text, Initial::Str("")),
            field(
                "Columns",
                "Columns",
                Kind::Integer { min: 1, max: 63 },
                Initial::Int(2),
            ),
            field(
                "Rows",
                "Rows",
                Kind::Integer { min: 1, max: 4096 },
                Initial::Int(2),
            ),
        ],
    },
    Form {
        id: "character",
        title: "Character",
        command: "writer.format.character",
        read: Read::Properties,
        fields: &[
            prop("CharFontName", "Font", Kind::Text),
            prop("CharHeight", "Size", Kind::Points { min: 2.0, max: 999.9 }),
            prop("CharWeight", "Weight", Kind::Choice(WEIGHTS)),
            prop("CharPosture", "Posture", Kind::Choice(POSTURES)),
            prop("CharUnderline", "Underlining", Kind::Choice(UNDERLINES)),
            prop("CharStrikeout", "Strikethrough", Kind::Choice(STRIKEOUTS)),
            prop("CharColor", "Font color", Kind::Color),
            prop("CharShadowed", "Shadow", Kind::Bool),
            prop("CharContoured", "Outline", Kind::Bool),
        ],
    },
    Form {
        id: "paragraph",
        title: "Paragraph",
        command: "writer.format.paragraph",
        read: Read::Properties,
        fields: &[
            prop("ParaAdjust", "Alignment", Kind::Choice(ADJUSTS)),
            prop(
                "ParaLeftMargin",
                "Before text",
                Kind::Length {
                    min_cm: -50.0,
                    max_cm: 50.0,
                },
            ),
            prop(
                "ParaRightMargin",
                "After text",
                Kind::Length {
                    min_cm: -50.0,
                    max_cm: 50.0,
                },
            ),
            prop(
                "ParaFirstLineIndent",
                "First line",
                Kind::Length {
                    min_cm: -50.0,
                    max_cm: 50.0,
                },
            ),
            prop(
                "ParaTopMargin",
                "Above paragraph",
                Kind::Length {
                    min_cm: 0.0,
                    max_cm: 50.0,
                },
            ),
            prop(
                "ParaBottomMargin",
                "Below paragraph",
                Kind::Length {
                    min_cm: 0.0,
                    max_cm: 50.0,
                },
            ),
        ],
    },
    Form {
        id: "hyperlink",
        title: "Hyperlink",
        command: "writer.insert.hyperlink",
        read: Read::Defaults,
        fields: &[
            required(field("Hyperlink.URL", "URL", Kind::Text, Initial::Str(""))),
            field("Hyperlink.Text", "Text", Kind::Text, Initial::Str("")),
            field("Hyperlink.Name", "Name", Kind::Text, Initial::Str("")),
            field("Hyperlink.Target", "Frame", Kind::Text, Initial::Str("")),
        ],
    },
    Form {
        id: "bookmark",
        title: "Insert Bookmark",
        command: "writer.insert.bookmark",
        read: Read::Defaults,
        fields: &[field("Bookmark", "Bookmark", Kind::Text, Initial::Str(""))],
    },
    Form {
        id: "comment",
        title: "Comment",
        command: "writer.insert.comment",
        read: Read::Defaults,
        fields: &[field("Text", "Text", Kind::Text, Initial::Str(""))],
    },
    Form {
        id: "insert_rows",
        title: "Insert Rows",
        command: "writer.table.insert_rows_dialog",
        read: Read::Defaults,
        fields: &[
            field(
                "Count",
                "Number",
                Kind::Integer { min: 1, max: 99 },
                Initial::Int(1),
            ),
            field("After", "After", Kind::Bool, Initial::Bool(true)),
        ],
    },
    Form {
        id: "insert_columns",
        title: "Insert Columns",
        command: "writer.table.insert_columns_dialog",
        read: Read::Defaults,
        fields: &[
            field(
                "Count",
                "Number",
                Kind::Integer { min: 1, max: 99 },
                Initial::Int(1),
            ),
            field("After", "After", Kind::Bool, Initial::Bool(true)),
        ],
    },
    Form {
        id: "split_cells",
        title: "Split Cells",
        command: "writer.table.split",
        read: Read::Defaults,
        fields: &[
            field(
                "Amount",
                "Split cell into",
                Kind::Integer { min: 2, max: 20 },
                Initial::Int(2),
            ),
            field("Horizontal", "Horizontally", Kind::Bool, Initial::Bool(true)),
        ],
    },
    Form {
        id: "find_replace",
        title: "Find & Replace",
        command: "writer.edit.find_replace",
        read: Read::Defaults,
        fields: &[
            required(field(
                "SearchItem.SearchString",
                "Search for",
                Kind::Text,
                Initial::Str(""),
            )),
            field(
                "SearchItem.ReplaceString",
                "Replace with",
                Kind::Text,
                Initial::Str(""),
            ),
            field(
                "SearchItem.Command",
                "Action",
                Kind::Choice(SEARCH_COMMANDS),
                Initial::Int(0),
            ),
        ],
    },
    Form {
        id: "document_properties",
        title: "Properties",
        command: "writer.file.properties",
        read: Read::Command,
        fields: &[
            field("Title", "Title", Kind::Text, Initial::Str("")),
            field("Subject", "Subject", Kind::Text, Initial::Str("")),
            field("Keywords", "Keywords", Kind::Text, Initial::Str("")),
            field("Description", "Comments", Kind::Text, Initial::Str("")),
        ],
    },
    Form {
        id: "font_color",
        title: "Font Color",
        command: "writer.format.font_color",
        read: Read::Defaults,
        fields: &[required(field("Color", "Color", Kind::Color, Initial::Int(0)))],
    },
    Form {
        id: "highlight",
        title: "Highlighting",
        command: "writer.format.highlight",
        read: Read::Defaults,
        fields: &[required(field(
            "BackColor",
            "Color",
            Kind::Color,
            Initial::Int(0xFFFF00),
        ))],
    },
];

/// The form a command asks for its parameters with, if it has one.
pub fn form_for(command: &str) -> Option<&'static Form> {
    FORMS.iter().find(|f| f.command == command)
}

/// A form by id.
pub fn form(id: &str) -> Option<&'static Form> {
    FORMS.iter().find(|f| f.id == id)
}

impl Form {
    /// The values the form opens with, one per field.
    pub fn initial(&self, session: &mut Session) -> Vec<Value> {
        let read: Value = match self.read {
            Read::Defaults => Value::Null,
            Read::Properties => {
                let names: Vec<&str> = self.fields.iter().filter(|f| f.prop).map(|f| f.name).collect();
                session
                    .run("writer.format.get", &json!({ "Names": names }))
                    .unwrap_or(Value::Null)
            }
            Read::Command => session.run(self.command, &json!({})).unwrap_or(Value::Null),
        };
        self.fields
            .iter()
            .map(|f| match read.get(f.name) {
                Some(v) if !v.is_null() => v.clone(),
                _ => match f.initial {
                    Initial::None => Value::Null,
                    Initial::Int(i) => json!(i),
                    Initial::Bool(b) => json!(b),
                    Initial::Str(s) => json!(s),
                },
            })
            .collect()
    }

    /// The command's parameters for the given values, one per field. Empty text and unset
    /// values are left out, so the command keeps what it had.
    pub fn params(&self, values: &[Value]) -> Value {
        let mut top = Map::new();
        let mut props = Map::new();
        for (f, v) in self.fields.iter().zip(values) {
            if v.is_null() || (v.as_str() == Some("") && !f.required) {
                continue;
            }
            if f.prop {
                props.insert(f.name.to_string(), v.clone());
            } else {
                top.insert(f.name.to_string(), v.clone());
            }
        }
        if !props.is_empty() {
            top.insert("Properties".to_string(), Value::Object(props));
        }
        Value::Object(top)
    }

    /// Fields the person left empty that the command needs.
    pub fn missing(&self, values: &[Value]) -> Vec<&'static str> {
        self.fields
            .iter()
            .zip(values)
            .filter(|(f, v)| f.required && (v.is_null() || v.as_str() == Some("")))
            .map(|(f, _)| f.label)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rso_engine::writer::writer_registry;

    #[test]
    fn forms_fill_parameters_their_commands_take() {
        let reg = writer_registry();
        for f in FORMS.iter().filter(|f| !crate::menus::is_ui_command(f.command)) {
            let spec = reg.get(f.command).unwrap_or_else(|| panic!("{}", f.command));
            for field in f.fields {
                let name = if field.prop { "Properties" } else { field.name };
                assert!(
                    spec.params.iter().any(|p| p.name == name),
                    "{} has no parameter {name} (form {})",
                    f.command,
                    f.id
                );
            }
            for p in spec.params.iter().filter(|p| p.required) {
                assert!(
                    f.fields.iter().any(|x| x.name == p.name && x.required),
                    "{} needs {} and form {} doesn't ask for it",
                    f.command,
                    p.name,
                    f.id
                );
            }
        }
    }

    #[test]
    fn insert_table_form_inserts_a_table() {
        let mut s = Session::new_text_document();
        let f = form("insert_table").unwrap();
        let mut v = f.initial(&mut s);
        assert_eq!(v, vec![json!(""), json!(2), json!(2)]);
        v[1] = json!(3);
        let p = f.params(&v);
        assert_eq!(p, json!({ "Columns": 3, "Rows": 2 }));
        s.run(f.command, &p).unwrap();
        assert_eq!(s.document().text.cell_names(0).len(), 6);
    }

    #[test]
    fn character_form_reads_and_sets_the_selection() {
        let mut s = Session::new_text_document();
        s.run("writer.edit.insert_text", &json!({ "Text": "Hello" }))
            .unwrap();
        s.run("writer.nav.select_all", &json!({})).unwrap();
        s.run("writer.format.bold", &json!({})).unwrap();
        let f = form("character").unwrap();
        let v = f.initial(&mut s);
        let weight = f.fields.iter().position(|x| x.name == "CharWeight").unwrap();
        assert_eq!(v[weight].as_f64(), Some(150.0));
        let size = f.fields.iter().position(|x| x.name == "CharHeight").unwrap();
        let mut v2 = vec![Value::Null; f.fields.len()];
        v2[size] = Kind::Points { min: 2.0, max: 999.9 }.from_display(18.0);
        s.run(f.command, &f.params(&v2)).unwrap();
        let got = s
            .run("writer.format.get", &json!({ "Names": ["CharHeight"] }))
            .unwrap();
        assert_eq!(got["CharHeight"].as_f64(), Some(18.0));
    }

    #[test]
    fn lengths_show_in_centimetres() {
        let k = Kind::Length {
            min_cm: 0.0,
            max_cm: 10.0,
        };
        assert_eq!(k.to_display(&json!(1500)), 1.5);
        assert_eq!(k.from_display(2.25), json!(2250));
    }

    #[test]
    fn required_fields_are_reported() {
        let f = form("hyperlink").unwrap();
        let v = vec![json!(""), json!("x"), Value::Null, Value::Null];
        assert_eq!(f.missing(&v), vec!["URL"]);
    }
}
