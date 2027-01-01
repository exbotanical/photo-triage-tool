// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! The configuration file's default location and the directory layout of an archive.

use std::env;
use std::path::{Path, PathBuf};

use crate::engine::error::{Error, Result};

/// `$XDG_CONFIG_HOME/photo-triage-tool/config.toml`, or `~/.config/photo-triage-tool/config.toml`.
pub fn default_config() -> Result<PathBuf> {
    base_dir("XDG_CONFIG_HOME", ".config")
        .map(|dir| dir.join("photo-triage-tool").join("config.toml"))
}

/// `$XDG_CACHE_HOME/photo-triage-tool/models/siglip-base-patch16-224`, or the same under `~/.cache`, where
/// the install script puts the tagging model.
pub fn default_model_dir() -> Result<PathBuf> {
    base_dir("XDG_CACHE_HOME", ".cache").map(|dir| {
        dir.join("photo-triage-tool")
            .join("models")
            .join("siglip-base-patch16-224")
    })
}

/// `$XDG_DATA_HOME/photo-triage-tool`, or `~/.local/share/photo-triage-tool`.
pub fn default_root() -> Result<PathBuf> {
    base_dir("XDG_DATA_HOME", ".local/share").map(|dir| dir.join("photo-triage-tool"))
}

fn base_dir(variable: &str, fallback: &str) -> Result<PathBuf> {
    match env::var_os(variable) {
        Some(dir) if Path::new(&dir).is_absolute() => Ok(PathBuf::from(dir)),
        _ => match env::var_os("HOME") {
            Some(home) if !home.is_empty() => Ok(PathBuf::from(home).join(fallback)),
            _ => Err(Error::NoHome),
        },
    }
}

/// The directories and files of one archive.
#[derive(Debug, Clone)]
pub struct Layout {
    pub root: PathBuf,
}

impl Layout {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Where files are dropped, one subdirectory per owner.
    pub fn inbox(&self) -> PathBuf {
        self.root.join("inbox")
    }

    /// Where a scan moves the inbox's files and extracts its archives.
    pub fn work(&self, run: &str) -> PathBuf {
        self.root.join("work").join(run)
    }

    pub fn library(&self) -> PathBuf {
        self.root.join("library")
    }

    pub fn quarantine(&self, run: &str) -> PathBuf {
        self.root.join("quarantine").join(run)
    }

    pub fn upload(&self, run: &str) -> PathBuf {
        self.root.join("upload").join(run)
    }

    pub fn thumbs(&self) -> PathBuf {
        self.root.join("thumbs")
    }

    pub fn catalog(&self) -> PathBuf {
        self.root.join("catalog.sqlite")
    }

    /// The absolute path of a path the catalog stores relative to the root.
    pub fn absolute(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    /// The path relative to the root, as the catalog stores it.
    pub fn relative(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned()
    }

    pub fn create(&self) -> Result<()> {
        for dir in [self.inbox(), self.library(), self.thumbs()] {
            std::fs::create_dir_all(&dir).map_err(|source| Error::Write { path: dir, source })?;
        }
        Ok(())
    }

    pub fn require_initialized(&self) -> Result<()> {
        if self.catalog().is_file() {
            Ok(())
        } else {
            Err(Error::NotInitialized {
                root: self.root.clone(),
            })
        }
    }
}
