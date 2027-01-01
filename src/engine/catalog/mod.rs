// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! The SQLite catalog of every file, asset, event, group, and tag in the archive.

pub mod apply;
pub mod review;
pub mod scan;

use std::path::Path;

use rusqlite::Connection;

use crate::engine::error::Result;

const SCHEMA: &str = r"
CREATE TABLE IF NOT EXISTS runs (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    started_at TEXT NOT NULL,
    finished_at TEXT
);
CREATE TABLE IF NOT EXISTS events (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL DEFAULT '',
    proposed_name TEXT NOT NULL DEFAULT '',
    start_day TEXT NOT NULL,
    end_day TEXT NOT NULL,
    tags TEXT NOT NULL DEFAULT '[]'
);
CREATE TABLE IF NOT EXISTS groups (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL,
    reviewed INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS assets (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL,
    owner TEXT NOT NULL,
    capture_local TEXT NOT NULL,
    capture_offset INTEGER,
    capture_source TEXT NOT NULL,
    confidence TEXT NOT NULL,
    lat REAL,
    lon REAL,
    gps_source TEXT,
    place TEXT,
    event_id INTEGER REFERENCES events(id) ON DELETE SET NULL,
    group_id INTEGER REFERENCES groups(id) ON DELETE SET NULL,
    group_rank INTEGER,
    proposed TEXT NOT NULL,
    decision TEXT NOT NULL,
    reviewed INTEGER NOT NULL DEFAULT 0,
    flags TEXT NOT NULL DEFAULT '',
    width INTEGER,
    height INTEGER,
    duration_s REAL,
    thumb TEXT,
    orientation INTEGER,
    status TEXT NOT NULL DEFAULT 'pending',
    scan_run TEXT NOT NULL,
    apply_run TEXT
);
CREATE TABLE IF NOT EXISTS files (
    id INTEGER PRIMARY KEY,
    asset_id INTEGER REFERENCES assets(id),
    role TEXT NOT NULL,
    original_name TEXT NOT NULL,
    source TEXT NOT NULL,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    sha256_original TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    mime TEXT,
    status TEXT NOT NULL,
    duplicate_of INTEGER REFERENCES files(id),
    target TEXT,
    pushed INTEGER NOT NULL DEFAULT 0,
    tags_written INTEGER NOT NULL DEFAULT 0,
    scan_run TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS files_sha256_original ON files(sha256_original);
CREATE INDEX IF NOT EXISTS files_sha256 ON files(sha256);
CREATE INDEX IF NOT EXISTS files_asset ON files(asset_id);
CREATE TABLE IF NOT EXISTS tags (
    asset_id INTEGER NOT NULL REFERENCES assets(id) ON DELETE CASCADE,
    tag TEXT NOT NULL,
    source TEXT NOT NULL,
    PRIMARY KEY (asset_id, tag, source)
);
CREATE TABLE IF NOT EXISTS uploads (
    run TEXT PRIMARY KEY,
    dir TEXT NOT NULL,
    files INTEGER NOT NULL,
    bytes INTEGER NOT NULL,
    uploaded_at TEXT
);
";

/// Opens the catalog at `path`, creating its tables when they do not exist.
pub fn open(path: &Path) -> Result<Connection> {
    let connection = Connection::open(path)?;
    connection.pragma_update(None, "foreign_keys", true)?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.execute_batch(SCHEMA)?;
    Ok(connection)
}

#[cfg(test)]
pub fn open_in_memory() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
        .pragma_update(None, "foreign_keys", true)
        .unwrap();
    connection.execute_batch(SCHEMA).unwrap();
    connection
}
