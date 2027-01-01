// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

pub mod find;
pub mod init;
pub mod push;
pub mod review;
pub mod scan;
pub mod verify;

use std::path::Path;

use crate::engine::config::Config;
use crate::engine::error::Result;
use crate::engine::paths::{self, Layout};

/// The loaded configuration and the archive it names.
#[derive(Debug, Clone)]
pub struct Context {
    pub config: Config,
    pub layout: Layout,
}

impl Context {
    /// Loads the configuration from `config`, or from the default path.
    pub fn load(config: Option<&Path>) -> Result<Self> {
        let config_path = match config {
            Some(path) => path.to_owned(),
            None => paths::default_config()?,
        };
        let config = Config::load(&config_path)?;
        let root = match &config.root {
            Some(root) => root.clone(),
            None => paths::default_root()?,
        };
        Ok(Self {
            config,
            layout: Layout::new(root),
        })
    }
}

#[cfg(test)]
mod tests;
