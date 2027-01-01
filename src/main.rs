// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Organizes a folder of photos and videos into a deduplicated, dated, tagged library, serves a
//! page to review it, and stages it for upload.

mod cli;
mod commands;
mod engine;
mod web;

use std::process::ExitCode;

fn main() -> ExitCode {
    cli::run()
}
