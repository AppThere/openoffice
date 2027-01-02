//! `rso`: the headless command line.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use rso_engine::builtin::{AppContext, app_registry};
use rso_engine::session::Session;
use rso_engine::writer::writer_registry;
use serde_json::{Value, json};

#[derive(Parser)]
#[command(name = "rso", version, about = "Headless office suite")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Convert a document to odt, ott, txt, html, md or pdf, or a spreadsheet to ods, ots, csv
    /// (its first sheet) or html, chosen by extension or --to.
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
    /// Describe a document as JSON: metadata, counts, outline and styles, or for a spreadsheet
    /// its sheets with their used areas.
    Info {
        input: PathBuf,
        /// Read it as this format whatever its extension.
        #[arg(long)]
        from: Option<String>,
        /// Also include the plain text (for a spreadsheet, each sheet as CSV).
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
    /// Run one command, or play a recorded macro, and print the result as JSON.
    ///
    /// Writer commands (`writer.*` or their `.uno:` names) run on the document given by
    /// --doc, or on a new one, and --out saves the result.
    Run {
        /// Command id or `.uno:` name.
        #[arg(
            long = "cmd",
            required_unless_present = "macro_file",
            conflicts_with = "macro_file"
        )]
        cmd: Option<String>,
        /// Parameters as a JSON object.
        #[arg(long, default_value = "{}")]
        params: String,
        /// The Writer document to edit; a new one if not given.
        #[arg(long)]
        doc: Option<PathBuf>,
        /// Play a macro recorded with .uno:MacroRecorder: its JSON list of commands, or its Basic.
        #[arg(long = "macro")]
        macro_file: Option<PathBuf>,
        /// Save the edited document here, in the format its extension names.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Serve MCP over standard input and output.
    Mcp {
        /// Run without a window. Phase 1 has no window, so this is required.
        #[arg(long)]
        headless: bool,
        /// A folder the server may read; repeat for more. Defaults to the current folder.
        #[arg(long = "automation-read-root", alias = "root")]
        roots: Vec<PathBuf>,
        /// A folder save_document may write into; repeat for more. Without one, nothing is saved.
        #[arg(long = "automation-write-root")]
        write_roots: Vec<PathBuf>,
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
        Command::Commands => {
            let mut all = registry.describe().as_array().cloned().unwrap_or_default();
            all.extend(
                writer_registry()
                    .describe()
                    .as_array()
                    .cloned()
                    .unwrap_or_default(),
            );
            Ok(Some(pretty(&Value::Array(all))))
        }
        Command::Run {
            cmd,
            params,
            doc,
            macro_file,
            out,
        } => {
            let params: Value =
                serde_json::from_str(&params).map_err(|e| format!("--params is not valid JSON: {e}"))?;
            let writer = cmd.as_deref().is_none_or(|c| writer_registry().get(c).is_some());
            if !writer {
                if doc.is_some() || out.is_some() {
                    return Err("--doc and --out are for Writer commands".into());
                }
                let cmd = cmd.expect("clap requires --cmd without --macro");
                return Ok(Some(pretty(&exec(&cmd, params)?)));
            }
            let mut session = match &doc {
                Some(path) => Session::open(path, None).map_err(|e| format!("{}: {e}", path.display()))?,
                None => Session::new_text_document(),
            };
            let result = match (&cmd, &macro_file) {
                (Some(cmd), _) => session.run(cmd, &params).map_err(|e| e.to_string())?,
                (None, Some(m)) => {
                    let text = std::fs::read_to_string(m).map_err(|e| format!("{}: {e}", m.display()))?;
                    let steps = rso_engine::recorder::play(&mut session, &text)
                        .map_err(|(i, e)| format!("step {} of the macro failed: {e}", i + 1))?;
                    json!({ "steps": steps })
                }
                (None, None) => unreachable!("clap requires --cmd or --macro"),
            };
            if let Some(out) = &out {
                session
                    .save_as(out, None)
                    .map_err(|e| format!("{}: {e}", out.display()))?;
            }
            Ok(Some(pretty(&result)))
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
        Command::Mcp {
            headless,
            roots,
            write_roots,
        } => {
            if !headless {
                return Err("phase 1 has no window yet; run `rso mcp --headless`".into());
            }
            let server = rso_mcp::Server::with_roots(&roots, &write_roots)
                .map_err(|e| format!("can't use those folders: {e}"))?;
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
