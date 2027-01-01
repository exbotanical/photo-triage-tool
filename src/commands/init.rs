// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

use std::io::Write;
use std::path::Path;

use crate::engine::catalog;
use crate::engine::config::{Config, TEMPLATE};
use crate::engine::error::{Error, Result};
use crate::engine::paths::{self, Layout};

/// Writes the configuration template unless a configuration exists, then creates the archive's
/// directories and catalog.
pub fn run(config: Option<&Path>, out: &mut impl Write) -> Result<()> {
    let config_path = match config {
        Some(path) => path.to_owned(),
        None => paths::default_config()?,
    };
    if !config_path.exists() {
        write_template(&config_path)?;
        writeln!(out, "wrote {}", config_path.display()).map_err(Error::Stdout)?;
    }
    let config = Config::load(&config_path)?;
    let layout = Layout::new(match config.root {
        Some(root) => root,
        None => paths::default_root()?,
    });
    layout.create()?;
    catalog::open(&layout.catalog())?;
    writeln!(
        out,
        "archive {}\nput files in {}/<owner>/, such as {}/A/, then run `photo-triage-tool scan`",
        layout.root.display(),
        layout.inbox().display(),
        layout.inbox().display()
    )
    .map_err(Error::Stdout)
}

fn write_template(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| Error::Write {
            path: parent.to_owned(),
            source,
        })?;
    }
    std::fs::write(path, TEMPLATE).map_err(|source| Error::Write {
        path: path.to_owned(),
        source,
    })
}
