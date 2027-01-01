// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

use std::error::Error as _;
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;

/// Every failure a command reports.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HOME is unset or empty")]
    NoHome,

    #[error("reading {path}")]
    Read { path: PathBuf, source: io::Error },

    #[error("writing {path}")]
    Write { path: PathBuf, source: io::Error },

    #[error("moving {from} to {to}")]
    Move {
        from: PathBuf,
        to: PathBuf,
        source: io::Error,
    },

    #[error("parsing the configuration {path}")]
    ConfigParse {
        path: PathBuf,
        source: toml::de::Error,
    },

    #[error("the configuration is invalid: {0}")]
    Config(String),

    #[error("the archive at {root} is not initialized; run `photo-triage-tool init`")]
    NotInitialized { root: PathBuf },

    #[error("reading the archive {path}")]
    Zip {
        path: PathBuf,
        source: zip::result::ZipError,
    },

    #[error("the catalog")]
    Catalog(#[from] rusqlite::Error),

    #[error("running {tool}: {detail}")]
    Tool { tool: String, detail: String },

    #[error(
        "refusing to listen on {addr}, which is not a loopback address: the review page has no authentication"
    )]
    NonLoopbackListen { addr: SocketAddr },

    #[error("listening on {addr}")]
    Bind { addr: SocketAddr, source: io::Error },

    #[error("serving HTTP")]
    Serve(#[source] io::Error),

    #[error("a background task failed: {0}")]
    Task(String),

    #[error("serializing JSON")]
    Json(#[from] serde_json::Error),

    #[error("writing to standard output")]
    Stdout(#[source] io::Error),
}

impl Error {
    /// Joins the error and each of its sources with `: `.
    pub fn report(&self) -> String {
        let mut message = self.to_string();
        let mut source = self.source();
        while let Some(cause) = source {
            message.push_str(": ");
            message.push_str(&cause.to_string());
            source = cause.source();
        }
        message
    }
}

pub type Result<T> = std::result::Result<T, Error>;
