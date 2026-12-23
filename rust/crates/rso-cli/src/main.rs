//! `rso`: the headless command line.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use rso_engine::builtin::{AppContext, app_registry};
use serde_json::{Value, json};

#[derive(Parser)]
#[command(name = "rso", version, about = "Headless office suite")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Convert a document to odt, ott, txt, html, md or pdf, chosen by extension or --to.
    Convert {
        /// The document to read.
        input: PathBuf,
        /// Where to write. With several inputs, or with --outdir, give no output.
        output: Option<PathBuf>,
        /// The output format, if the output's extension doesn't say.
        #[arg(long, alias = "convert-to")]
        to: Option<String>,
        /// The input format, if the input's extension doesn't say.
        #[arg(long)]
        from: Option<String>,
        /// Write `<input name>.<format>` into this folder instead of naming the output.
        #[arg(long)]
        outdir: Option<PathBuf>,
    },
    /// Describe a document as JSON: metadata, counts, outline and styles.
    Info {
        input: PathBuf,
        /// Read it as this format whatever its extension.
        #[arg(long)]
        from: Option<String>,
        /// Also include the plain text.
        #[arg(long)]
        text: bool,
    },
    /// Draw a document's pages as PNG files named `<input name>-<page>.png`.
    Render {
        input: PathBuf,
        /// The folder to write into; the current folder by default.
        #[arg(long)]
        outdir: Option<PathBuf>,
        /// Resolution in dots per inch.
        #[arg(long, default_value_t = 96.0)]
        dpi: f64,
        /// Only these pages, from 1; repeat or separate with commas.
        #[arg(long = "page", value_delimiter = ',')]
        pages: Vec<usize>,
        /// Read it as this format whatever its extension.
        #[arg(long)]
        from: Option<String>,
    },
    /// List every command as JSON.
    Commands,
    /// Run one command and print its result as JSON.
    Run {
        /// Command id or `.uno:` name.
        #[arg(long = "cmd")]
        cmd: String,
        /// Parameters as a JSON object.
        #[arg(long, default_value = "{}")]
        params: String,
    },
    /// Serve MCP over standard input and output.
    Mcp {
        /// Run without a window. Phase 1 has no window, so this is required.
        #[arg(long)]
        headless: bool,
        /// A folder the server may read; repeat for more. Defaults to the current folder.
        #[arg(long = "root")]
        roots: Vec<PathBuf>,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(Some(output)) => {
            println!("{output}");
            ExitCode::SUCCESS
        }
        Ok(None) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rso: {message}");
            ExitCode::FAILURE
        }
    }
}

fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).expect("JSON values serialize")
}

fn run(cli: Cli) -> Result<Option<String>, String> {
    let registry = app_registry();
    let exec = |cmd: &str, params: Value| {
        registry
            .execute(cmd, &mut AppContext, &params)
            .map_err(|e| e.to_string())
    };
    match cli.command {
        Command::Commands => Ok(Some(pretty(&registry.describe()))),
        Command::Run { cmd, params } => {
            let params: Value =
                serde_json::from_str(&params).map_err(|e| format!("--params is not valid JSON: {e}"))?;
            Ok(Some(pretty(&exec(&cmd, params)?)))
        }
        Command::Info { input, from, text } => {
            let v = exec(
                "document.inspect",
                json!({ "path": input.to_string_lossy(), "format": from, "text": text }),
            )?;
            Ok(Some(pretty(&v)))
        }
        Command::Convert {
            input,
            output,
            to,
            from,
            outdir,
        } => {
            let output = match (output, outdir) {
                (Some(_), Some(_)) => return Err("give an output file or --outdir, not both".into()),
                (Some(o), None) => o,
                (None, dir) => {
                    let to = to
                        .as_deref()
                        .ok_or("name the output file, or give --to with --outdir")?;
                    let stem = input.file_stem().ok_or("the input has no file name")?;
                    let mut name = stem.to_os_string();
                    name.push(".");
                    name.push(rso_engine::document::Format::from_name(to).map_or(to, |f| f.name()));
                    let dir = dir.unwrap_or_default();
                    if !dir.as_os_str().is_empty() {
                        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                    }
                    dir.join(name)
                }
            };
            exec(
                "document.convert",
                json!({
                    "input": input.to_string_lossy(),
                    "output": output.to_string_lossy(),
                    "from": from,
                    "to": to,
                }),
            )?;
            Ok(None)
        }
        Command::Render {
            input,
            outdir,
            dpi,
            pages,
            from,
        } => {
            let v = exec(
                "document.render",
                json!({
                    "input": input.to_string_lossy(),
                    "outdir": outdir.map(|d| d.to_string_lossy().into_owned()),
                    "dpi": dpi,
                    "pages": pages,
                    "format": from,
                }),
            )?;
            let files: Vec<&str> = v["files"]
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            Ok(Some(files.join("\n")))
        }
        Command::Mcp { headless, roots } => {
            if !headless {
                return Err("phase 1 has no window yet; run `rso mcp --headless`".into());
            }
            let server =
                rso_mcp::Server::new(&roots).map_err(|e| format!("can't use the --root folders: {e}"))?;
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())?;
            rt.block_on(rso_mcp::serve_stdio(server))
                .map_err(|e| e.to_string())?;
            Ok(None)
        }
    }
}
