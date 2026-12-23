//! The MCP server: tools over engine commands, confined to the folders it was started with.
//!
//! `inspect_document` and `list_commands` read; `new_document`, `open_document`, `execute`,
//! `batch`, `save_document` and `close_document` edit Writer documents held in the server's
//! memory. Documents are read only from the read roots and saved only under the write roots;
//! with no write root, nothing is ever written to disk.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ServerHandler, ServiceExt, schemars, tool, tool_handler, tool_router};
use rso_engine::Registry;
use rso_engine::builtin::{AppContext, app_registry};
use rso_engine::session::Session;
use rso_engine::writer::writer_registry;
use serde::Deserialize;
use serde_json::{Value, json};

/// How many documents one server keeps open at once.
pub const MAX_OPEN: usize = 16;

/// Arguments for `inspect_document`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct InspectArgs {
    /// Path of a document on disk, inside one of the folders the server may read.
    #[serde(default)]
    pub path: Option<String>,
    /// Or the id of a document open in the server, as `open_document` or `new_document` gave it.
    #[serde(default)]
    pub document: Option<String>,
    /// Also return the document's plain text.
    #[serde(default)]
    pub text: bool,
}

/// Arguments for `open_document`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct OpenArgs {
    /// Path of the document, inside one of the folders the server may read.
    pub path: String,
}

/// Arguments for `new_document`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct NewArgs {
    /// A template (.ott) to start from, inside one of the folders the server may read.
    #[serde(default)]
    pub template: Option<String>,
}

/// Arguments for `execute`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ExecuteArgs {
    /// The open document's id.
    pub document: String,
    /// A command id such as `writer.edit.insert_text`, or its `.uno:` name such as `.uno:InsertText`.
    pub command: String,
    /// The command's parameters as an object; see `list_commands`.
    #[serde(default)]
    pub params: Option<Value>,
}

/// One command of a batch.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct BatchItem {
    /// A command id or `.uno:` name.
    pub command: String,
    /// Its parameters as an object.
    #[serde(default)]
    pub params: Option<Value>,
}

/// Arguments for `batch`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct BatchArgs {
    /// The open document's id.
    pub document: String,
    /// Commands to run in order. If one fails, none of them stays done.
    pub commands: Vec<BatchItem>,
}

/// Arguments for `save_document`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SaveArgs {
    /// The open document's id.
    pub document: String,
    /// Where to save, inside a folder the server may write. Leave out to save over the file
    /// the document came from, which must itself be inside a write folder.
    #[serde(default)]
    pub path: Option<String>,
    /// odt, ott, txt, html, md or pdf; leave out to go by the file name.
    #[serde(default)]
    pub format: Option<String>,
}

/// Arguments for `close_document`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CloseArgs {
    /// The open document's id.
    pub document: String,
}

/// Open documents by id.
#[derive(Default)]
struct Documents {
    next: u64,
    open: BTreeMap<String, Session>,
}

/// The server.
#[derive(Clone)]
pub struct Server {
    roots: Arc<Vec<PathBuf>>,
    write_roots: Arc<Vec<PathBuf>>,
    registry: Arc<Mutex<Registry<AppContext>>>,
    documents: Arc<Mutex<Documents>>,
    tool_router: ToolRouter<Self>,
}

#[derive(Debug, PartialEq)]
pub enum PathError {
    Missing(String),
    Outside(String),
    NotWritable(String),
}

impl std::fmt::Display for PathError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PathError::Missing(p) => write!(f, "`{p}` doesn't exist or can't be read"),
            PathError::Outside(p) => write!(f, "`{p}` is outside the folders this server may read"),
            PathError::NotWritable(p) => write!(f, "`{p}` is outside the folders this server may write"),
        }
    }
}

fn canonical_roots(roots: &[PathBuf]) -> std::io::Result<Vec<PathBuf>> {
    roots.iter().map(|r| r.canonicalize()).collect()
}

/// Commands that write files: over MCP, `save_document` does that, under the write roots.
fn writes_files(id: &str) -> bool {
    id.starts_with("writer.file.")
}

fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).expect("JSON values serialize")
}

impl Server {
    /// A read-only server that may read files under `roots` (the current folder if none are
    /// given).
    pub fn new(roots: &[PathBuf]) -> std::io::Result<Self> {
        Self::with_roots(roots, &[])
    }

    /// A server that reads under `read` (the current folder if empty) and saves under
    /// `write` (nowhere if empty).
    pub fn with_roots(read: &[PathBuf], write: &[PathBuf]) -> std::io::Result<Self> {
        let read = if read.is_empty() {
            vec![std::env::current_dir()?]
        } else {
            read.to_vec()
        };
        let mut registry = app_registry();
        registry.set_read_only(true);
        Ok(Self {
            roots: Arc::new(canonical_roots(&read)?),
            write_roots: Arc::new(canonical_roots(write)?),
            registry: Arc::new(Mutex::new(registry)),
            documents: Arc::new(Mutex::new(Documents::default())),
            tool_router: Self::tool_router(),
        })
    }

    /// Resolves a path the client sent: relative paths are taken from the first root, and the
    /// result, with links followed, must lie under a root.
    pub fn resolve(&self, path: &str) -> Result<PathBuf, PathError> {
        let p = Path::new(path);
        let joined = if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.roots[0].join(p)
        };
        let real = joined
            .canonicalize()
            .map_err(|_| PathError::Missing(path.to_string()))?;
        if self.roots.iter().any(|r| real.starts_with(r)) {
            Ok(real)
        } else {
            Err(PathError::Outside(path.to_string()))
        }
    }

    /// Resolves a path to save to: relative paths are taken from the first write root, the
    /// folder must exist, and the file, with links followed, must lie under a write root.
    pub fn resolve_write(&self, path: &str) -> Result<PathBuf, PathError> {
        let not = || PathError::NotWritable(path.to_string());
        let first = self.write_roots.first().ok_or_else(not)?;
        let p = Path::new(path);
        let joined = if p.is_absolute() {
            p.to_path_buf()
        } else {
            first.join(p)
        };
        let name = joined.file_name().ok_or_else(not)?.to_owned();
        let parent = joined
            .parent()
            .ok_or_else(not)?
            .canonicalize()
            .map_err(|_| PathError::Missing(path.to_string()))?;
        let target = parent.join(&name);
        // A link already there is followed, so it can't point the save out of the roots.
        let real = match std::fs::symlink_metadata(&target) {
            Ok(m) if m.file_type().is_symlink() => target.canonicalize().map_err(|_| not())?,
            Ok(m) if m.is_dir() => return Err(not()),
            _ => target,
        };
        if self.write_roots.iter().any(|r| real.starts_with(r)) {
            Ok(real)
        } else {
            Err(not())
        }
    }

    fn run(&self, cmd: &str, params: Value) -> Result<Value, String> {
        let registry = self
            .registry
            .lock()
            .map_err(|_| "the command registry is unavailable".to_string())?;
        registry
            .execute(cmd, &mut AppContext, &params)
            .map_err(|e| e.to_string())
    }

    fn add(&self, s: Session) -> Result<Value, String> {
        let mut docs = self
            .documents
            .lock()
            .map_err(|_| "the documents are unavailable")?;
        if docs.open.len() >= MAX_OPEN {
            return Err(format!("{MAX_OPEN} documents are open; close one first"));
        }
        docs.next += 1;
        let id = format!("doc{}", docs.next);
        let v = json!({ "document": id, "title": s.title() });
        docs.open.insert(id, s);
        Ok(v)
    }

    fn with_doc<T>(&self, id: &str, f: impl FnOnce(&mut Session) -> Result<T, String>) -> Result<T, String> {
        let mut docs = self
            .documents
            .lock()
            .map_err(|_| "the documents are unavailable")?;
        let s = docs
            .open
            .get_mut(id)
            .ok_or_else(|| format!("no open document `{id}`; open_document or new_document gives an id"))?;
        f(s)
    }

    /// Where an edit left the document: the selection, and whether it has unsaved changes.
    fn state(s: &mut Session) -> Value {
        let sel = s.run("writer.nav.selection", &json!({})).unwrap_or(Value::Null);
        json!({ "selection": sel, "modified": s.is_modified(), "undo": s.undo_labels().first() })
    }
}

#[tool_router(router = tool_router)]
impl Server {
    /// Describes a Writer document: metadata, counts of paragraphs, tables and the rest, its
    /// outline, the paragraph styles it uses and, if asked, its plain text.
    #[tool(
        name = "inspect_document",
        description = "Describe a Writer document (.odt, .ott, .txt, .html or .md) on disk by `path`, or one open in the server by `document`: metadata, counts, outline, styles used, and optionally its plain text."
    )]
    pub async fn inspect_document(
        &self,
        Parameters(args): Parameters<InspectArgs>,
    ) -> Result<String, String> {
        if let Some(id) = &args.document {
            let v = self.with_doc(id, |s| Ok(rso_engine::document::inspect(s.document(), args.text)))?;
            return Ok(pretty(&v));
        }
        let path = args.path.ok_or("give a `path` or an open `document`")?;
        let path = self.resolve(&path).map_err(|e| e.to_string())?;
        let v = self.run(
            "document.inspect",
            json!({ "path": path.to_string_lossy(), "text": args.text }),
        )?;
        Ok(pretty(&v))
    }

    /// Lists every command the engine knows, with its parameters and whether it changes a document.
    #[tool(
        name = "list_commands",
        description = "List every command the suite knows, with its .uno: name, menu location, parameters and whether it changes a document. Writer commands (writer.*) run on an open document with execute or batch."
    )]
    pub async fn list_commands(&self) -> Result<String, String> {
        let registry = self
            .registry
            .lock()
            .map_err(|_| "the command registry is unavailable".to_string())?;
        let mut all = registry.describe().as_array().cloned().unwrap_or_default();
        all.extend(
            writer_registry()
                .describe()
                .as_array()
                .cloned()
                .unwrap_or_default(),
        );
        Ok(pretty(&Value::Array(all)))
    }

    /// Opens a Writer document from disk for editing.
    #[tool(
        name = "open_document",
        description = "Open a Writer document (.odt, .ott, .txt, .html or .md) from inside the read folders for editing. Returns its id for execute, batch, save_document and close_document."
    )]
    pub async fn open_document(&self, Parameters(args): Parameters<OpenArgs>) -> Result<String, String> {
        let path = self.resolve(&args.path).map_err(|e| e.to_string())?;
        let s = Session::open(&path, None).map_err(|e| e.to_string())?;
        Ok(pretty(&self.add(s)?))
    }

    /// Starts a new, empty Writer document, or one from a template.
    #[tool(
        name = "new_document",
        description = "Start a new Writer document, empty or from a template (.ott) inside the read folders. Returns its id."
    )]
    pub async fn new_document(&self, Parameters(args): Parameters<NewArgs>) -> Result<String, String> {
        let s = match &args.template {
            Some(t) => {
                let path = self.resolve(t).map_err(|e| e.to_string())?;
                Session::from_template(&path).map_err(|e| e.to_string())?
            }
            None => Session::new_text_document(),
        };
        Ok(pretty(&self.add(s)?))
    }

    /// Runs one Writer command on an open document.
    #[tool(
        name = "execute",
        description = "Run one Writer command on an open document, by id (writer.edit.insert_text) or .uno: name (.uno:InsertText), with its parameters. Returns the command's result, the selection after it and whether the document has unsaved changes. Undo with .uno:Undo."
    )]
    pub async fn execute(&self, Parameters(args): Parameters<ExecuteArgs>) -> Result<String, String> {
        check_command(&args.command)?;
        let params = args.params.unwrap_or_else(|| json!({}));
        self.with_doc(&args.document, |s| {
            let result = s.run(&args.command, &params).map_err(|e| e.to_string())?;
            let mut v = Self::state(s);
            v["result"] = result;
            Ok(pretty(&v))
        })
    }

    /// Runs several Writer commands as one undo step, all or none.
    #[tool(
        name = "batch",
        description = "Run Writer commands in order on an open document as one undo step. If any fails, the document is left as it was and the error says which one. Returns each command's result and the selection after the last."
    )]
    pub async fn batch(&self, Parameters(args): Parameters<BatchArgs>) -> Result<String, String> {
        let mut cmds = Vec::with_capacity(args.commands.len());
        for c in args.commands {
            check_command(&c.command)?;
            cmds.push((c.command, c.params.unwrap_or_else(|| json!({}))));
        }
        self.with_doc(&args.document, |s| {
            let results = s.batch(&cmds).map_err(|(i, e)| {
                format!(
                    "command {} ({}) failed, so nothing was changed: {e}",
                    i + 1,
                    cmds[i].0
                )
            })?;
            let mut v = Self::state(s);
            v["results"] = Value::Array(results);
            Ok(pretty(&v))
        })
    }

    /// Saves an open document under the write folders.
    #[tool(
        name = "save_document",
        description = "Save an open document. With a path, save there (inside the write folders) in the format its name or `format` gives (odt, ott, txt, html, md or pdf); without one, save over the file it was opened from, if that is inside a write folder."
    )]
    pub async fn save_document(&self, Parameters(args): Parameters<SaveArgs>) -> Result<String, String> {
        let target = match &args.path {
            Some(p) => Some(self.resolve_write(p).map_err(|e| e.to_string())?),
            None => None,
        };
        let write_roots = self.write_roots.clone();
        self.with_doc(&args.document, |s| {
            let (path, fmt) = match target {
                Some(path) => {
                    let fmt = s.save_as(&path, args.format.as_deref()).map_err(|e| e.to_string())?;
                    (path, fmt)
                }
                None => {
                    let own = s
                        .path()
                        .map(Path::to_path_buf)
                        .ok_or("the document has no file yet; give a path")?;
                    if !write_roots.iter().any(|r| own.starts_with(r)) {
                        return Err(PathError::NotWritable(own.display().to_string()).to_string());
                    }
                    let fmt = s.format();
                    s.save().map_err(|e| e.to_string())?;
                    (own, fmt)
                }
            };
            Ok(pretty(&json!({ "path": path.display().to_string(), "format": fmt.name(), "modified": s.is_modified() })))
        })
    }

    /// Closes an open document, dropping unsaved changes.
    #[tool(
        name = "close_document",
        description = "Close an open document. Unsaved changes are dropped; the result says whether there were any."
    )]
    pub async fn close_document(&self, Parameters(args): Parameters<CloseArgs>) -> Result<String, String> {
        let mut docs = self
            .documents
            .lock()
            .map_err(|_| "the documents are unavailable")?;
        let s = docs
            .open
            .remove(&args.document)
            .ok_or_else(|| format!("no open document `{}`", args.document))?;
        Ok(pretty(
            &json!({ "closed": args.document, "unsaved_changes_dropped": s.is_modified() }),
        ))
    }
}

/// Over MCP, files are written only by `save_document`, which keeps to the write roots.
fn check_command(name: &str) -> Result<(), String> {
    let spec = writer_registry()
        .get(name)
        .ok_or_else(|| format!("unknown Writer command `{name}`; list_commands lists them"))?;
    if writes_files(spec.id) {
        return Err(format!(
            "`{name}` writes a file; use save_document, which saves inside the write folders"
        ));
    }
    Ok(())
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("rso", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Office documents for agents. inspect_document describes a Writer document; list_commands lists the suite's commands. \
                 To edit, open_document or new_document gives an id; execute runs one command and batch several as one undo step; \
                 inspect_document with the id shows the result; save_document writes it inside the write folders. \
                 Paths must lie inside the folders the server was started with.",
            )
    }
}

/// Serves MCP over standard input and output until the client disconnects.
pub async fn serve_stdio(server: Server) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let service = server.serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    Ok(())
}

/// Serves MCP over any byte stream, for tests and embedding.
pub async fn serve<T>(server: Server, io: T) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin + 'static,
{
    let service = server.serve(io).await?;
    service.waiting().await?;
    Ok(())
}
