//! Writer's commands: each with the `.uno:` name AOO dispatches it by and the arguments AOO's
//! dispatch takes (`sw/sdi/*.sdi`), so recorded AOO macros map across.
//!
//! Dialogs become commands whose parameters are the dialog's fields: run with no parameters,
//! a dialog command returns its current values; run with some, it sets them, as OK does.

use std::sync::OnceLock;

use rso_model_core::Value as ModelValue;
use serde_json::{Map, Number, Value};

use crate::session::Session;
use crate::{CommandError, CommandSpec, ParamSpec, Registry};

mod edit;
mod format;
mod insert;
mod nav;
mod table;
mod tools;

/// The registry of Writer commands, built once.
pub fn writer_registry() -> &'static Registry<Session> {
    static REG: OnceLock<Registry<Session>> = OnceLock::new();
    REG.get_or_init(|| {
        let mut r = Registry::new();
        for spec in nav::commands()
            .into_iter()
            .chain(edit::commands())
            .chain(format::commands())
            .chain(insert::commands())
            .chain(table::commands())
            .chain(tools::commands())
        {
            r.register(spec)
                .expect("Writer command ids and .uno: names are unique");
        }
        r
    })
}

pub(crate) type Run = fn(&mut Session, &Value) -> Result<Value, CommandError>;

/// A command description, filled in with the builder methods below.
pub(crate) struct Def {
    spec: CommandSpec<Session>,
}

pub(crate) fn def(
    id: &'static str,
    label: &'static str,
    uno: &'static str,
    location: &'static str,
    run: Run,
) -> Def {
    Def {
        spec: CommandSpec {
            id,
            label,
            uno: (!uno.is_empty()).then_some(uno),
            location,
            shortcut: None,
            params: vec![],
            mutates: true,
            enabled: None,
            run,
        },
    }
}

impl Def {
    pub(crate) fn key(mut self, shortcut: &'static str) -> Self {
        self.spec.shortcut = Some(shortcut);
        self
    }

    /// The command only moves the cursor or reads; read-only sessions run it.
    pub(crate) fn reads(mut self) -> Self {
        self.spec.mutates = false;
        self
    }

    pub(crate) fn param(mut self, name: &'static str, kind: &'static str, help: &'static str) -> Self {
        self.spec.params.push(ParamSpec {
            name,
            kind,
            required: false,
            help,
        });
        self
    }

    pub(crate) fn required(mut self, name: &'static str, kind: &'static str, help: &'static str) -> Self {
        self.spec.params.push(ParamSpec {
            name,
            kind,
            required: true,
            help,
        });
        self
    }

    pub(crate) fn when(mut self, enabled: fn(&Session) -> bool) -> Self {
        self.spec.enabled = Some(enabled);
        self
    }

    pub(crate) fn done(self) -> CommandSpec<Session> {
        self.spec
    }
}

// --- parameter helpers ---

pub(crate) fn count(p: &Value) -> usize {
    p["Count"].as_u64().map_or(1, |n| n as usize)
}

pub(crate) fn flag(p: &Value, name: &str) -> bool {
    p[name].as_bool().unwrap_or(false)
}

pub(crate) fn failed(id: &str, message: impl ToString) -> CommandError {
    CommandError::Failed {
        id: id.to_string(),
        message: message.to_string(),
    }
}

pub(crate) fn invalid(id: &str, message: impl ToString) -> CommandError {
    CommandError::InvalidParams {
        id: id.to_string(),
        message: message.to_string(),
    }
}

pub(crate) fn ok() -> Result<Value, CommandError> {
    Ok(Value::Object(Map::new()))
}

/// A JSON value as a model property value: whole numbers as integers, objects as structs.
pub(crate) fn to_model(v: &Value) -> ModelValue {
    match v {
        Value::Bool(b) => ModelValue::Bool(*b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => ModelValue::Int(i),
            None => ModelValue::Float(n.as_f64().unwrap_or(0.0)),
        },
        Value::String(s) => ModelValue::Str(s.clone()),
        Value::Array(a) => ModelValue::Seq(a.iter().map(to_model).collect()),
        Value::Object(m) => ModelValue::Struct(m.iter().map(|(k, v)| (k.clone(), to_model(v))).collect()),
        Value::Null => ModelValue::Str(String::new()),
    }
}

/// A model property value as JSON.
pub(crate) fn to_json(v: &ModelValue) -> Value {
    match v {
        ModelValue::Bool(b) => Value::Bool(*b),
        ModelValue::Int(i) => Value::Number((*i).into()),
        ModelValue::Float(f) => Number::from_f64(*f).map_or(Value::Null, Value::Number),
        ModelValue::Str(s) => Value::String(s.clone()),
        ModelValue::Seq(s) => Value::Array(s.iter().map(to_json).collect()),
        ModelValue::Struct(f) => Value::Object(f.iter().map(|(k, v)| (k.clone(), to_json(v))).collect()),
    }
}

/// The current date and time, as tracked changes and comments carry it.
pub(crate) fn now() -> String {
    rso_model_text::field_edit::DateTime::now().to_iso()
}
