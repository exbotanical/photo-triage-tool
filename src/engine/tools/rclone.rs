// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Copies files to an rclone remote and checks them there.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use crate::engine::error::{Error, Result};
use crate::engine::tools::tool_error;

pub struct Rclone {
    pub program: PathBuf,
    pub config: Option<PathBuf>,
}

impl Rclone {
    /// Copies the files that `files_from` lists, relative to `source`, to `remote`, never
    /// replacing a file that already exists there with different content.
    pub fn copy(&self, source: &Path, remote: &str, files_from: &Path) -> Result<()> {
        let output = self.run(
            &["copy", "--immutable", "--checksum"],
            source,
            remote,
            files_from,
        )?;
        if output.status.success() {
            Ok(())
        } else {
            Err(Error::Tool {
                tool: self.program.display().to_string(),
                detail: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            })
        }
    }

    /// Whether every listed file exists at `remote` with the same hash. rclone exits with a
    /// non-zero status both for differences and for errors, so either counts as unverified.
    pub fn check(&self, source: &Path, remote: &str, files_from: &Path) -> Result<bool> {
        let output = self.run(&["check", "--one-way"], source, remote, files_from)?;
        Ok(output.status.success())
    }

    fn run(&self, verb: &[&str], source: &Path, remote: &str, files_from: &Path) -> Result<Output> {
        let mut command = Command::new(&self.program);
        command.args(verb);
        if let Some(config) = &self.config {
            command.arg("--config").arg(config);
        }
        command
            .arg("--files-from")
            .arg(files_from)
            .arg(source)
            .arg(remote)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| tool_error(&self.program, &error.to_string()))
    }
}
