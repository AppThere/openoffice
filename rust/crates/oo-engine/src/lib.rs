//! The command registry.
//!
//! Every action the suite can take is a [`CommandSpec`] registered once. Menus, toolbars and
//! shortcuts in each native UI, the `oo` command line, the JSON control channel and the MCP server
//! all look commands up here, so they cannot drift apart. This is the pattern the ArtCraft apps use;
//! commands also keep the `.uno:` name AOO used, so macros and recorded dispatches still resolve.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

pub mod builtin;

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
        Self { commands: BTreeMap::new(), uno: BTreeMap::new(), read_only: false }
    }
}

impl<C> Registry<C> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, spec: CommandSpec<C>) -> Result<(), CommandError> {
        todo!("register a command")
    }

    /// Finds a command by id or by `.uno:` name.
    pub fn get(&self, name: &str) -> Option<&CommandSpec<C>> {
        todo!("look up a command")
    }

    /// Ids in sorted order.
    pub fn ids(&self) -> Vec<&'static str> {
        todo!("list command ids")
    }

    /// Refuse commands that mutate the document.
    pub fn set_read_only(&mut self, read_only: bool) {
        todo!("set read-only")
    }

    pub fn is_enabled(&self, name: &str, ctx: &C) -> Result<bool, CommandError> {
        todo!("check enabled")
    }

    /// Checks required parameters and their JSON types, then runs the command.
    pub fn execute(&self, name: &str, ctx: &mut C, params: &Value) -> Result<Value, CommandError> {
        todo!("execute a command")
    }

    /// Every command as JSON, for `oo commands`, `list_commands` over MCP and UI generators.
    pub fn describe(&self) -> Value {
        todo!("describe commands")
    }
}
