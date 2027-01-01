// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

use std::io::Write;

use rusqlite::params;

use crate::commands::Context;
use crate::engine::catalog;
use crate::engine::error::{Error, Result};

/// Prints the path of the primary file of every asset with the tag, from any source, ignoring
/// case; returns whether any asset has it.
pub fn run(context: &Context, tag: &str, out: &mut impl Write) -> Result<bool> {
    context.layout.require_initialized()?;
    let connection = catalog::open(&context.layout.catalog())?;
    let mut statement = connection.prepare(
        "SELECT DISTINCT a.status, (SELECT f.path FROM files f WHERE f.asset_id = a.id ORDER BY f.id LIMIT 1)
         FROM assets a JOIN tags t ON t.asset_id = a.id
         WHERE t.tag = ?1 COLLATE NOCASE AND a.status != 'quarantined' ORDER BY a.capture_local",
    )?;
    let rows = statement
        .query_map(params![tag.trim()], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (status, path) in &rows {
        let path = path.as_deref().map(|path| context.layout.absolute(path));
        let shown = path
            .as_ref()
            .map_or_else(String::new, |path| path.display().to_string());
        writeln!(out, "{status}\t{shown}").map_err(Error::Stdout)?;
    }
    Ok(!rows.is_empty())
}
