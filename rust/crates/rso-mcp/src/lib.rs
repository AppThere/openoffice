//! The MCP server: tools over engine commands, confined to the folders it was started with.
//!
//! Phase 1 serves it read-only (`rso mcp --headless`): `inspect_document` describes a Writer
//! document and `list_commands` lists every command the engine knows. Commands that change a
//! document are refused.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ServerHandler, ServiceExt, schemars, tool, tool_handler, tool_router};
use rso_engine::Registry;
use rso_engine::builtin::{AppContext, app_registry};
use serde::Deserialize;
use serde_json::{Value, json};

/// Arguments for `inspect_document`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct InspectArgs {
    /// Path of the document, inside one of the folders the server may read.
    pub path: String,
    /// Also return the document's plain text.
    #[serde(default)]
    pub text: bool,
}

/// The read-only server.
#[derive(Clone)]
pub struct Server {
    roots: Arc<Vec<PathBuf>>,
    registry: Arc<Mutex<Registry<AppContext>>>,
    tool_router: ToolRouter<Self>,
}

#[derive(Debug, PartialEq)]
pub enum PathError {
    Missing(String),
    Outside(String),
}

impl std::fmt::Display for PathError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PathError::Missing(p) => write!(f, "`{p}` doesn't exist or can't be read"),
            PathError::Outside(p) => write!(f, "`{p}` is outside the folders this server may read"),
        }
    }
}

impl Server {
    /// A server that may read files under `roots` (the current folder if none are given).
    pub fn new(roots: &[PathBuf]) -> std::io::Result<Self> {
        let roots = if roots.is_empty() {
            vec![std::env::current_dir()?]
        } else {
            roots.to_vec()
        };
        let roots = roots
            .iter()
            .map(|r| r.canonicalize())
            .collect::<std::io::Result<Vec<_>>>()?;
        let mut registry = app_registry();
        registry.set_read_only(true);
        Ok(Self {
            roots: Arc::new(roots),
            registry: Arc::new(Mutex::new(registry)),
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

    fn run(&self, cmd: &str, params: Value) -> Result<Value, String> {
        let registry = self
            .registry
            .lock()
            .map_err(|_| "the command registry is unavailable".to_string())?;
        registry
            .execute(cmd, &mut AppContext, &params)
            .map_err(|e| e.to_string())
    }
}

#[tool_router(router = tool_router)]
impl Server {
    /// Describes a Writer document: metadata, counts of paragraphs, tables and the rest, its
    /// outline, the paragraph styles it uses and, if asked, its plain text.
    #[tool(
        name = "inspect_document",
        description = "Describe a Writer document (.odt, .ott, .txt, .html or .md): metadata, counts, outline, styles used, and optionally its plain text."
    )]
    pub async fn inspect_document(
        &self,
        Parameters(args): Parameters<InspectArgs>,
    ) -> Result<String, String> {
        let path = self.resolve(&args.path).map_err(|e| e.to_string())?;
        let v = self.run(
            "document.inspect",
            json!({ "path": path.to_string_lossy(), "text": args.text }),
        )?;
        Ok(serde_json::to_string_pretty(&v).expect("JSON values serialize"))
    }

    /// Lists every command the engine knows, with its parameters and whether it changes a document.
    #[tool(
        name = "list_commands",
        description = "List every command the suite knows, with its .uno: name, menu location, parameters and whether it changes a document."
    )]
    pub async fn list_commands(&self) -> Result<String, String> {
        let registry = self
            .registry
            .lock()
            .map_err(|_| "the command registry is unavailable".to_string())?;
        Ok(serde_json::to_string_pretty(&registry.describe()).expect("JSON values serialize"))
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("rso", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Read-only access to office documents. inspect_document describes a Writer document; \
                 list_commands lists the suite's commands. Paths must lie inside the folders the server was started with.",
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
