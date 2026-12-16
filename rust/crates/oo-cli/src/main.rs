//! `oo`: the headless command line. `oo` is a placeholder product name.

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use oo_engine::builtin::{AppContext, app_registry};

#[derive(Parser)]
#[command(name = "oo", version, about = "Headless office suite (placeholder name)")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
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
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(output) => {
            println!("{output}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("oo: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<String, String> {
    let registry = app_registry();
    let pretty = |v: &serde_json::Value| serde_json::to_string_pretty(v).expect("JSON values serialize");
    match cli.command {
        Command::Commands => Ok(pretty(&registry.describe())),
        Command::Run { cmd, params } => {
            let params: serde_json::Value =
                serde_json::from_str(&params).map_err(|e| format!("--params is not valid JSON: {e}"))?;
            let result = registry
                .execute(&cmd, &mut AppContext, &params)
                .map_err(|e| e.to_string())?;
            Ok(pretty(&result))
        }
    }
}
