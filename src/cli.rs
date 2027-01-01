// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::commands::{self, Context};
use crate::engine::error::Error;

#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// The configuration file, in place of photo-triage-tool/config.toml in the configuration directory
    #[arg(long, global = true, value_name = "PATH")]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Writes the configuration template if none exists, and creates the archive
    Init,
    /// Takes in every file under inbox/<owner>/, extracts ZIP archives, and organizes the files
    /// for review
    Scan {
        /// Deletes each ZIP archive once all its members extracted and passed their CRC check
        #[arg(long)]
        delete_archives: bool,
    },
    /// Serves the review page, where Go files the reviewed assets and stages the upload
    Review {
        /// Prints the address without opening a browser
        #[arg(long)]
        no_open: bool,
    },
    /// Pushes and stages the filed files that no target had room for, with the targets as
    /// configured now
    Push,
    /// Prints the pending and filed assets with a tag, from any source; exits 2 if none has it
    Find {
        #[arg(value_name = "TAG")]
        tag: String,
    },
    /// Checks downloaded files or ZIP archives against the library; exits 2 if any file matches none
    Verify {
        #[arg(required = true, value_name = "PATH")]
        paths: Vec<PathBuf>,
    },
}

/// Parses the arguments and runs the command. Errors print to standard error with their causes
/// and exit with status 1; usage errors exit with status 2.
pub fn run() -> ExitCode {
    let cli = Cli::parse();
    match execute(cli) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(2),
        Err(error) => {
            eprintln!("photo-triage-tool: {}", error.report());
            ExitCode::FAILURE
        }
    }
}

fn execute(cli: Cli) -> Result<bool, Error> {
    let mut out = io::stdout();
    if let Command::Init = cli.command {
        return commands::init::run(cli.config.as_deref(), &mut out).map(|()| true);
    }
    let context = Context::load(cli.config.as_deref())?;
    match cli.command {
        Command::Init => Ok(true),
        Command::Scan { delete_archives } => {
            commands::scan::run(&context, delete_archives, &mut out).map(|()| true)
        }
        Command::Review { no_open } => {
            commands::review::run(&context, !no_open, &mut out).map(|()| true)
        }
        Command::Push => commands::push::run(&context, &mut out).map(|()| true),
        Command::Find { tag } => commands::find::run(&context, &tag, &mut out),
        Command::Verify { paths } => commands::verify::run(&context, &paths, &mut out),
    }
}
