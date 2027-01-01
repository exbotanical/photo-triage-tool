// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Reads the pending assets for Go, and records where Go put each file.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDateTime;
use rusqlite::{Connection, params};

use crate::engine::apply::route::Routable;
use crate::engine::catalog::review::{Event, event};
use crate::engine::error::Result;
use crate::engine::model::{AssetKind, CaptureSource, Decision, GpsSource, Role};

#[derive(Debug, Clone)]
pub struct PendingFile {
    pub id: i64,
    pub role: Role,
    pub original_name: String,
    pub source: String,
    pub path: String,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub struct PendingAsset {
    pub id: i64,
    pub kind: AssetKind,
    pub owner: String,
    pub local: NaiveDateTime,
    pub offset_minutes: Option<i32>,
    pub capture_source: CaptureSource,
    pub gps: Option<(f64, f64)>,
    pub gps_source: Option<GpsSource>,
    pub place: Option<String>,
    pub decision: Decision,
    pub event: Option<Event>,
    /// The asset's tags that go into its files: every source but the tagging model, whose labels
    /// stay in the catalog.
    pub tags: Vec<String>,
    pub files: Vec<PendingFile>,
}

pub fn pending(connection: &Connection) -> Result<Vec<PendingAsset>> {
    let mut statement = connection.prepare(
        "SELECT id, kind, owner, capture_local, capture_offset, capture_source, lat, lon, gps_source,
            place, decision, event_id FROM assets WHERE status = 'pending' ORDER BY capture_local, id",
    )?;
    let rows = statement
        .query_map([], |row| {
            let text = |i: usize| -> rusqlite::Result<String> { row.get(i) };
            let lat: Option<f64> = row.get(6)?;
            let lon: Option<f64> = row.get(7)?;
            let gps_source: Option<String> = row.get(8)?;
            Ok((
                PendingAsset {
                    id: row.get(0)?,
                    kind: AssetKind::parse(&text(1)?).unwrap_or(AssetKind::Photo),
                    owner: text(2)?,
                    local: NaiveDateTime::parse_from_str(&text(3)?, "%Y-%m-%dT%H:%M:%S")
                        .unwrap_or_default(),
                    offset_minutes: row.get(4)?,
                    capture_source: CaptureSource::parse(&text(5)?).unwrap_or(CaptureSource::Mtime),
                    gps: lat.zip(lon),
                    gps_source: gps_source.as_deref().and_then(GpsSource::parse),
                    place: row.get(9)?,
                    decision: Decision::parse(&text(10)?).unwrap_or(Decision::Keep),
                    event: None,
                    tags: Vec::new(),
                    files: Vec::new(),
                },
                row.get::<_, Option<i64>>(11)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut assets = Vec::with_capacity(rows.len());
    for (mut asset, event_id) in rows {
        asset.event = match event_id {
            Some(id) => event(connection, id)?,
            None => None,
        };
        assets.push(asset);
    }
    attach(connection, &mut assets)?;
    Ok(assets)
}

fn attach(connection: &Connection, assets: &mut [PendingAsset]) -> Result<()> {
    let index: HashMap<i64, usize> = assets.iter().enumerate().map(|(i, a)| (a.id, i)).collect();
    let mut files = connection.prepare(
        "SELECT asset_id, id, role, original_name, source, path, size FROM files
         WHERE status = 'pending' AND asset_id IS NOT NULL ORDER BY id",
    )?;
    let rows = files.query_map([], |row| {
        let role: String = row.get(2)?;
        let size: i64 = row.get(6)?;
        Ok((
            row.get::<_, i64>(0)?,
            PendingFile {
                id: row.get(1)?,
                role: Role::parse(&role).unwrap_or(Role::Primary),
                original_name: row.get(3)?,
                source: row.get(4)?,
                path: row.get(5)?,
                size: u64::try_from(size).unwrap_or(0),
            },
        ))
    })?;
    for row in rows {
        let (asset_id, file) = row?;
        if let Some(&i) = index.get(&asset_id) {
            assets[i].files.push(file);
        }
    }
    let mut tags = connection.prepare(
        "SELECT t.asset_id, t.tag FROM tags t JOIN assets a ON a.id = t.asset_id
         WHERE a.status = 'pending' AND t.source != 'ml' ORDER BY t.source, t.tag",
    )?;
    let rows = tags.query_map([], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (asset_id, tag) = row?;
        if let Some(&i) = index.get(&asset_id)
            && !assets[i].tags.contains(&tag)
        {
            assets[i].tags.push(tag);
        }
    }
    Ok(())
}

pub fn file_moved(connection: &Connection, id: i64, path: &str, status: &str) -> Result<()> {
    connection.execute(
        "UPDATE files SET path = ?2, status = ?3 WHERE id = ?1",
        params![id, path, status],
    )?;
    Ok(())
}

pub fn asset_done(connection: &Connection, id: i64, status: &str, run: &str) -> Result<()> {
    connection.execute(
        "UPDATE assets SET status = ?2, apply_run = ?3 WHERE id = ?1",
        params![id, status, run],
    )?;
    Ok(())
}

pub fn tags_written(connection: &Connection, id: i64, sha256: &str) -> Result<()> {
    connection.execute(
        "UPDATE files SET sha256 = ?2, tags_written = 1 WHERE id = ?1",
        params![id, sha256],
    )?;
    Ok(())
}

pub fn set_target(connection: &Connection, id: i64, target: &str) -> Result<()> {
    connection.execute(
        "UPDATE files SET target = ?2 WHERE id = ?1",
        params![id, target],
    )?;
    Ok(())
}

/// The bytes each target already stores, from earlier runs.
pub fn target_usage(connection: &Connection) -> Result<HashMap<String, u64>> {
    let mut statement = connection.prepare(
        "SELECT target, sum(size) FROM files WHERE target IS NOT NULL AND status = 'filed' GROUP BY target",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })?;
    let mut usage = HashMap::new();
    for row in rows {
        let (target, bytes) = row?;
        usage.insert(target, u64::try_from(bytes).unwrap_or(0));
    }
    Ok(usage)
}

pub fn mark_pushed(connection: &Connection, ids: &[i64]) -> Result<()> {
    let mut statement = connection.prepare("UPDATE files SET pushed = 1 WHERE id = ?1")?;
    for id in ids {
        statement.execute([id])?;
    }
    Ok(())
}

pub fn record_upload(
    connection: &Connection,
    run: &str,
    dir: &str,
    files: usize,
    bytes: u64,
) -> Result<()> {
    connection.execute(
        "INSERT INTO uploads (run, dir, files, bytes) VALUES (?1, ?2, ?3, ?4)",
        params![
            run,
            dir,
            i64::try_from(files).unwrap_or(i64::MAX),
            i64::try_from(bytes).unwrap_or(i64::MAX)
        ],
    )?;
    Ok(())
}

pub fn mark_uploaded(connection: &Connection, run: &str, at: &str) -> Result<bool> {
    Ok(connection.execute(
        "UPDATE uploads SET uploaded_at = ?2 WHERE run = ?1",
        params![run, at],
    )? == 1)
}

/// Each filed or pending file's current SHA-256 and the SHA-256 it had when the scan took it
/// in, which differ once Go wrote tags into it.
pub fn known_hashes(connection: &Connection) -> Result<(HashSet<String>, HashSet<String>)> {
    let mut statement = connection.prepare(
        "SELECT sha256, sha256_original FROM files WHERE status IN ('pending', 'filed')",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let (mut current, mut original) = (HashSet::new(), HashSet::new());
    for row in rows {
        let (now, before) = row?;
        current.insert(now);
        original.insert(before);
    }
    Ok((current, original))
}

/// A filed file that no target took, with what routing needs.
#[derive(Debug, Clone)]
pub struct Unplaced {
    pub library_path: String,
    pub routable: Routable,
}

/// The filed files without a target, in capture order.
pub fn unplaced(connection: &Connection) -> Result<Vec<Unplaced>> {
    let mut statement = connection.prepare(
        "SELECT f.id, f.path, f.role, f.size, a.kind, a.capture_local FROM files f
         JOIN assets a ON a.id = f.asset_id
         WHERE f.status = 'filed' AND f.target IS NULL ORDER BY a.capture_local, f.id",
    )?;
    let rows = statement.query_map([], |row| {
        let path: String = row.get(1)?;
        let role: String = row.get(2)?;
        let size: i64 = row.get(3)?;
        let kind: String = row.get(4)?;
        let capture: String = row.get(5)?;
        Ok(Unplaced {
            library_path: path.strip_prefix("library/").unwrap_or(&path).to_owned(),
            routable: Routable {
                file_id: row.get(0)?,
                kind: AssetKind::parse(&kind).unwrap_or(AssetKind::Photo),
                role: Role::parse(&role).unwrap_or(Role::Primary),
                size: u64::try_from(size).unwrap_or(0),
                capture: NaiveDateTime::parse_from_str(&capture, "%Y-%m-%dT%H:%M:%S")
                    .unwrap_or_default(),
            },
        })
    })?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(Into::into)
}
