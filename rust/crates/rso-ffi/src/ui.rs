//! The menus, toolbars and dialogs as data, converted for the bindings.

use rso_ui_model::forms::{self, Kind};
use rso_ui_model::menus::{self, Entry, Invoke, Item, is_ui_command};
use serde_json::Value;

use crate::types::*;

/// The mnemonic letter AOO marks with `~`.
pub(crate) fn access_key(label: &str) -> Option<String> {
    let i = label.find('~')?;
    label[i + 1..]
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
}

pub(crate) fn invoke_kind(command: &str, invoke: &Invoke) -> InvokeKind {
    if is_ui_command(command) && !command.starts_with("view.zoom") {
        return InvokeKind::Window;
    }
    match invoke {
        Invoke::Run => InvokeKind::Run,
        Invoke::Form(f) => InvokeKind::Form { form: f.to_string() },
        Invoke::SaveFile { param, pdf } => InvokeKind::SaveFile {
            param: param.to_string(),
            pdf: *pdf,
        },
        Invoke::Save => InvokeKind::Save,
        Invoke::Report => InvokeKind::Report,
    }
}

fn ui_item(i: &Item) -> UiItem {
    UiItem {
        command: i.command.to_string(),
        uno: i.uno.clone(),
        label: i.label.clone(),
        plain_label: i.plain_label(),
        underscore_label: i.underscore_label(),
        access_key: access_key(&i.label),
        shortcut: i.shortcut.map(str::to_string),
        invoke: invoke_kind(i.command, &i.invoke),
        toggle: i.toggle,
        icon: menus::icon(i.command).map(str::to_string),
    }
}

fn flatten(entries: &[Entry], depth: u32, out: &mut Vec<UiMenuEntry>) {
    for e in entries {
        match e {
            Entry::Item(i) => out.push(UiMenuEntry {
                depth,
                kind: UiMenuEntryKind::Item,
                plain_label: i.plain_label(),
                access_key: access_key(&i.label),
                item: Some(ui_item(i)),
            }),
            Entry::Separator => out.push(UiMenuEntry {
                depth,
                kind: UiMenuEntryKind::Separator,
                plain_label: String::new(),
                access_key: None,
                item: None,
            }),
            Entry::Submenu(m) => {
                out.push(UiMenuEntry {
                    depth,
                    kind: UiMenuEntryKind::Submenu,
                    plain_label: m.label.replace('~', ""),
                    access_key: access_key(&m.label),
                    item: None,
                });
                flatten(&m.entries, depth + 1, out);
            }
        }
    }
}

/// Writer's menu bar, from AOO's `menubar.xml`, with the entries that have a command here.
#[uniffi::export]
pub fn menubar() -> Vec<UiMenu> {
    menus::writer_menubar()
        .iter()
        .map(|m| {
            let mut entries = Vec::new();
            flatten(&m.entries, 0, &mut entries);
            UiMenu {
                uno: m.uno.clone(),
                label: m.label.clone(),
                plain_label: m.label.replace('~', ""),
                underscore_label: m.underscore_label(),
                access_key: access_key(&m.label),
                entries,
            }
        })
        .collect()
}

fn ui_toolbar(b: &menus::Toolbar) -> UiToolbar {
    UiToolbar {
        name: b.name.to_string(),
        tools: b
            .tools
            .iter()
            .map(|t| match t {
                menus::Tool::Button(i) => UiTool::Button { item: ui_item(i) },
                menus::Tool::StyleBox => UiTool::StyleBox,
                menus::Tool::FontName => UiTool::FontName,
                menus::Tool::FontSize => UiTool::FontSize,
                menus::Tool::Separator => UiTool::Separator,
            })
            .collect(),
    }
}

/// Writer's standard and formatting toolbars.
#[uniffi::export]
pub fn toolbars() -> Vec<UiToolbar> {
    menus::writer_toolbars().iter().map(ui_toolbar).collect()
}

/// The compact formatting bar a phone or tablet shows above its keyboard.
#[uniffi::export]
pub fn mobile_toolbar() -> UiToolbar {
    ui_toolbar(&menus::writer_mobile_toolbar())
}

/// The engine's version, for an About box.
#[uniffi::export]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

fn field_kind(k: Kind) -> FieldKind {
    match k {
        Kind::Text => FieldKind::Text,
        Kind::Integer { min, max } => FieldKind::Integer { min, max },
        Kind::Length { min_cm, max_cm } => FieldKind::Length { min_cm, max_cm },
        Kind::Points { min, max } => FieldKind::Points { min, max },
        Kind::Bool => FieldKind::Bool,
        Kind::Choice(opts) => FieldKind::Choice {
            options: opts
                .iter()
                .map(|(value, label)| ChoiceOption {
                    value: *value,
                    label: label.to_string(),
                })
                .collect(),
        },
        Kind::Color => FieldKind::Color,
    }
}

pub(crate) fn form_spec(f: &forms::Form) -> FormSpec {
    FormSpec {
        id: f.id.to_string(),
        title: f.title.to_string(),
        plain_title: f.title.replace('~', ""),
        command: f.command.to_string(),
        fields: f
            .fields
            .iter()
            .map(|x| FormField {
                name: x.name.to_string(),
                label: x.label.replace('~', ""),
                kind: field_kind(x.kind),
                required: x.required,
            })
            .collect(),
    }
}

/// A stored value as the field shows it.
pub(crate) fn to_field_value(kind: Kind, v: &Value) -> FieldValue {
    match (kind, v) {
        (_, Value::Null) => FieldValue::Empty,
        (Kind::Text, v) => FieldValue::Text {
            value: v.as_str().map_or_else(|| v.to_string(), str::to_string),
        },
        (Kind::Bool, v) => FieldValue::Bool {
            value: v.as_bool().unwrap_or(false),
        },
        (k, v) if v.is_number() => FieldValue::Number {
            value: k.to_display(v),
        },
        (_, Value::String(s)) => FieldValue::Text { value: s.clone() },
        (_, v) => FieldValue::Text { value: v.to_string() },
    }
}

/// A shown value as the command takes it.
pub(crate) fn from_field_value(kind: Kind, v: &FieldValue) -> Value {
    match v {
        FieldValue::Empty => Value::Null,
        FieldValue::Text { value } => Value::String(value.clone()),
        FieldValue::Bool { value } => Value::Bool(*value),
        FieldValue::Number { value } => kind.from_display(*value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_keys_are_the_letter_after_the_tilde() {
        assert_eq!(access_key("~File").as_deref(), Some("F"));
        assert_eq!(access_key("Save ~as...").as_deref(), Some("A"));
        assert_eq!(access_key("Plain"), None);
    }

    #[test]
    fn lengths_show_in_centimetres_and_go_back_in_hundredths_of_a_millimetre() {
        let k = Kind::Length {
            min_cm: 0.0,
            max_cm: 10.0,
        };
        let shown = to_field_value(k, &serde_json::json!(2500));
        assert_eq!(shown, FieldValue::Number { value: 2.5 });
        assert_eq!(from_field_value(k, &shown), serde_json::json!(2500));
    }
}
