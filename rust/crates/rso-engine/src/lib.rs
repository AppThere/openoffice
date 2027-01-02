//! The command registry.
//!
//! Every action the suite can take is a [`CommandSpec`] registered once. Menus, toolbars and
//! shortcuts in each native UI, the `rso` command line, the JSON control channel and the MCP server
//! all look commands up here, so they cannot drift apart. This is the pattern the ArtCraft apps use;
//! commands also keep the `.uno:` name AOO used, so macros and recorded dispatches still resolve.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Value, json};

pub mod builtin;
pub mod document;
pub mod recorder;
pub mod session;
pub mod sheet;
pub mod writer;

/// One parameter a command accepts.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ParamSpec {
    pub name: &'static str,
    /// A JSON type name: `string`, `number`, `boolean`, `object` or `array`.
    pub kind: &'static str,
    pub required: bool,
    pub help: &'static str,
}

/// What a command's `run` and `enabled` functions receive.
pub type RunFn<C> = fn(&mut C, &Value) -> Result<Value, CommandError>;
pub type EnabledFn<C> = fn(&C) -> bool;

/// One command. `C` is the state commands act on: a document session in the app, a test double
/// in tests.
pub struct CommandSpec<C> {
    /// Stable dotted id, such as `format.bold`.
    pub id: &'static str,
    pub label: &'static str,
    /// The AOO dispatch name, such as `.uno:Bold`, if the command has one.
    pub uno: Option<&'static str>,
    /// Where the command lives in menus, such as `Format/Character`.
    pub location: &'static str,
    pub shortcut: Option<&'static str>,
    pub params: Vec<ParamSpec>,
    /// Whether running it can change the document. Read-only automation refuses these.
    pub mutates: bool,
    pub enabled: Option<EnabledFn<C>>,
    pub run: RunFn<C>,
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum CommandError {
    #[error("unknown command `{0}`")]
    Unknown(String),
    #[error("command `{0}` is already registered")]
    Duplicate(String),
    #[error("command `{0}` is not available right now")]
    Disabled(String),
    #[error("command `{id}`: {message}")]
    InvalidParams { id: String, message: String },
    #[error("command `{id}` changes the document, and this session is read-only")]
    ReadOnly { id: String },
    #[error("command `{id}` failed: {message}")]
    Failed { id: String, message: String },
}

/// All registered commands, looked up by id or by `.uno:` name.
pub struct Registry<C> {
    commands: BTreeMap<&'static str, CommandSpec<C>>,
    uno: BTreeMap<&'static str, &'static str>,
    read_only: bool,
}

impl<C> Default for Registry<C> {
    fn default() -> Self {
        Self {
            commands: BTreeMap::new(),
            uno: BTreeMap::new(),
            read_only: false,
        }
    }
}

impl<C> Registry<C> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, spec: CommandSpec<C>) -> Result<(), CommandError> {
        if self.commands.contains_key(spec.id) || self.uno.contains_key(spec.id) {
            return Err(CommandError::Duplicate(spec.id.to_string()));
        }
        if let Some(uno) = spec.uno {
            if self.uno.contains_key(uno) || self.commands.contains_key(uno) {
                return Err(CommandError::Duplicate(uno.to_string()));
            }
            self.uno.insert(uno, spec.id);
        }
        self.commands.insert(spec.id, spec);
        Ok(())
    }

    /// Finds a command by id or by `.uno:` name.
    pub fn get(&self, name: &str) -> Option<&CommandSpec<C>> {
        let id = self.uno.get(name).copied().unwrap_or(name);
        self.commands.get(id)
    }

    fn require(&self, name: &str) -> Result<&CommandSpec<C>, CommandError> {
        self.get(name)
            .ok_or_else(|| CommandError::Unknown(name.to_string()))
    }

    /// Ids in sorted order.
    pub fn ids(&self) -> Vec<&'static str> {
        self.commands.keys().copied().collect()
    }

    /// Refuse commands that mutate the document.
    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    pub fn is_enabled(&self, name: &str, ctx: &C) -> Result<bool, CommandError> {
        let spec = self.require(name)?;
        Ok(spec.enabled.is_none_or(|enabled| enabled(ctx)))
    }

    /// Checks required parameters and their JSON types, then runs the command.
    pub fn execute(&self, name: &str, ctx: &mut C, params: &Value) -> Result<Value, CommandError> {
        let spec = self.require(name)?;
        if self.read_only && spec.mutates {
            return Err(CommandError::ReadOnly {
                id: spec.id.to_string(),
            });
        }
        if !spec.enabled.is_none_or(|enabled| enabled(ctx)) {
            return Err(CommandError::Disabled(spec.id.to_string()));
        }
        check_params(spec, params)?;
        (spec.run)(ctx, params)
    }

    /// Every command as JSON, for `rso commands`, `list_commands` over MCP and UI generators.
    pub fn describe(&self) -> Value {
        Value::Array(
            self.commands
                .values()
                .map(|c| {
                    json!({
                        "id": c.id,
                        "label": c.label,
                        "uno": c.uno,
                        "location": c.location,
                        "shortcut": c.shortcut,
                        "params": c.params,
                        "mutates": c.mutates,
                    })
                })
                .collect(),
        )
    }
}

fn check_params<C>(spec: &CommandSpec<C>, params: &Value) -> Result<(), CommandError> {
    let invalid = |message: String| CommandError::InvalidParams {
        id: spec.id.to_string(),
        message,
    };
    let Some(object) = params.as_object() else {
        return Err(invalid("parameters must be a JSON object".into()));
    };
    for p in &spec.params {
        match object.get(p.name) {
            None | Some(Value::Null) if p.required => {
                return Err(invalid(format!("missing required parameter `{}`", p.name)));
            }
            None | Some(Value::Null) => {}
            Some(value) if json_kind(value) != p.kind => {
                return Err(invalid(format!(
                    "`{}` must be a {}, not a {}",
                    p.name,
                    p.kind,
                    json_kind(value)
                )));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

fn json_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}
