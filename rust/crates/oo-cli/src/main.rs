//! `oo`: the headless command line. `oo` is a placeholder product name.

use std::process::ExitCode;

use clap::{Parser, Subcommand};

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
    let _cli = Cli::parse();
    todo!("dispatch to oo-engine")
}
