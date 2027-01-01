// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Writes a scan's files, assets, groups, events, and tags.

use std::collections::HashMap;

use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::engine::error::Result;
use crate::engine::model::{
    AssetKind, Capture, Decision, Flag, GpsSource, GroupKind, Role, TagSource,
};

/// A file to record; `path` is relative to the archive root and `source` to the inbox.
#[derive(Debug, Clone)]
pub struct NewFile {
    pub role: Role,
    pub original_name: String,
    pub source: String,
    pub path: String,
    pub size: u64,
    pub sha256: String,
    pub mime: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NewAsset {
    pub kind: AssetKind,
    pub owner: String,
    pub capture: Capture,
    pub gps: Option<(f64, f64)>,
    pub gps_source: Option<GpsSource>,
    pub place: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_s: Option<f64>,
    pub flags: Vec<Flag>,
    pub thumb: Option<String>,
    /// The EXIF orientation of the primary file, which turns its preview upright.
    pub orientation: Option<u8>,
    pub proposed: Decision,
    pub people: Vec<String>,
    /// Labels the tagging model gave the asset.
    pub content_tags: Vec<String>,
    pub files: Vec<NewFile>,
    /// The index into the scan's groups and the asset's rank in it.
    pub group: Option<(usize, usize)>,
    /// The index into the scan's events.
    pub event: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct NewEvent {
    pub name: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
}

/// A byte-identical copy the scan set aside, and the hash of the file it duplicates.
#[derive(Debug, Clone)]
pub struct NewDuplicate {
    pub file: NewFile,
    pub of_sha256: String,
}

pub struct Scan<'a> {
    pub run: &'a str,
    pub assets: &'a [NewAsset],
    pub groups: &'a [GroupKind],
    pub events: &'a [NewEvent],
    pub duplicates: &'a [NewDuplicate],
}

/// Records a run started now and returns its id: the local time to the second, with `-2`, `-3`,
/// and so on appended when an earlier run took that id.
pub fn new_run(connection: &Connection, kind: &str) -> Result<String> {
    let now = chrono::Local::now();
    let stamp = now.format("%Y%m%d-%H%M%S").to_string();
    let mut id = stamp.clone();
    for counter in 2.. {
        let inserted = connection.execute(
            "INSERT OR IGNORE INTO runs (id, kind, started_at) VALUES (?1, ?2, ?3)",
            params![id, kind, now.to_rfc3339()],
        )?;
        if inserted == 1 {
            break;
        }
        id = format!("{stamp}-{counter}");
    }
    Ok(id)
}

pub fn finish_run(connection: &Connection, run: &str, finished_at: &str) -> Result<()> {
    connection.execute(
        "UPDATE runs SET finished_at = ?2 WHERE id = ?1",
        params![run, finished_at],
    )?;
    Ok(())
}

/// The id of a pending or filed file with this content, from an earlier scan.
pub fn known_file(connection: &Connection, sha256: &str) -> Result<Option<i64>> {
    Ok(connection
        .query_row(
            "SELECT id FROM files WHERE (sha256_original = ?1 OR sha256 = ?1)
             AND status IN ('pending', 'filed') ORDER BY id LIMIT 1",
            [sha256],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn insert(connection: &mut Connection, scan: &Scan) -> Result<()> {
    let transaction = connection.transaction()?;
    let group_ids = insert_groups(&transaction, scan.groups)?;
    let event_ids = insert_events(&transaction, scan.events)?;
    let mut file_ids: HashMap<String, i64> = HashMap::new();
    for asset in scan.assets {
        let asset_id = insert_asset(&transaction, scan.run, asset, &group_ids, &event_ids)?;
        for file in &asset.files {
            let id = insert_file(
                &transaction,
                scan.run,
                Some(asset_id),
                file,
                "pending",
                None,
            )?;
            file_ids.insert(file.sha256.clone(), id);
        }
        let sourced = asset
            .people
            .iter()
            .map(|tag| (tag, TagSource::GooglePeople))
            .chain(asset.content_tags.iter().map(|tag| (tag, TagSource::Ml)));
        for (tag, source) in sourced {
            transaction.execute(
                "INSERT OR IGNORE INTO tags (asset_id, tag, source) VALUES (?1, ?2, ?3)",
                params![asset_id, tag, source.as_str()],
            )?;
        }
    }
    for duplicate in scan.duplicates {
        let of = match file_ids.get(&duplicate.of_sha256) {
            Some(id) => Some(*id),
            None => known_file(&transaction, &duplicate.of_sha256)?,
        };
        insert_file(
            &transaction,
            scan.run,
            None,
            &duplicate.file,
            "duplicate",
            of,
        )?;
    }
    transaction.commit()?;
    Ok(())
}

fn insert_groups(transaction: &Transaction, groups: &[GroupKind]) -> Result<Vec<i64>> {
    groups
        .iter()
        .map(|kind| {
            transaction.execute("INSERT INTO groups (kind) VALUES (?1)", [kind.as_str()])?;
            Ok(transaction.last_insert_rowid())
        })
        .collect()
}

fn insert_events(transaction: &Transaction, events: &[NewEvent]) -> Result<Vec<i64>> {
    events
        .iter()
        .map(|event| {
            transaction.execute(
                "INSERT INTO events (name, proposed_name, start_day, end_day) VALUES (?1, ?1, ?2, ?3)",
                params![event.name, event.start.to_string(), event.end.to_string()],
            )?;
            Ok(transaction.last_insert_rowid())
        })
        .collect()
}

fn insert_asset(
    transaction: &Transaction,
    run: &str,
    asset: &NewAsset,
    group_ids: &[i64],
    event_ids: &[i64],
) -> Result<i64> {
    let flags: Vec<&str> = asset.flags.iter().map(|flag| flag.as_str()).collect();
    let (group_id, group_rank) = asset
        .group
        .map(|(group, rank)| (group_ids.get(group).copied(), i64::try_from(rank).ok()))
        .unwrap_or_default();
    transaction.execute(
        "INSERT INTO assets (kind, owner, capture_local, capture_offset, capture_source, confidence,
            lat, lon, gps_source, place, event_id, group_id, group_rank, proposed, decision, flags,
            width, height, duration_s, thumb, orientation, scan_run)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?14, ?15, ?16, ?17,
            ?18, ?19, ?20, ?21)",
        params![
            asset.kind.as_str(),
            asset.owner,
            asset.capture.local.format("%Y-%m-%dT%H:%M:%S").to_string(),
            asset.capture.offset_minutes,
            asset.capture.source.as_str(),
            asset.capture.confidence.as_str(),
            asset.gps.map(|gps| gps.0),
            asset.gps.map(|gps| gps.1),
            asset.gps_source.map(GpsSource::as_str),
            asset.place,
            asset.event.and_then(|event| event_ids.get(event).copied()),
            group_id,
            group_rank,
            asset.proposed.as_str(),
            flags.join(","),
            asset.width,
            asset.height,
            asset.duration_s,
            asset.thumb,
            asset.orientation,
            run,
        ],
    )?;
    Ok(transaction.last_insert_rowid())
}

fn insert_file(
    transaction: &Transaction,
    run: &str,
    asset_id: Option<i64>,
    file: &NewFile,
    status: &str,
    duplicate_of: Option<i64>,
) -> Result<i64> {
    transaction.execute(
        "INSERT INTO files (asset_id, role, original_name, source, path, size, sha256_original,
            sha256, mime, status, duplicate_of, scan_run)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8, ?9, ?10, ?11)",
        params![
            asset_id,
            file.role.as_str(),
            file.original_name,
            file.source,
            file.path,
            i64::try_from(file.size).unwrap_or(i64::MAX),
            file.sha256,
            file.mime,
            status,
            duplicate_of,
            run,
        ],
    )?;
    Ok(transaction.last_insert_rowid())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::catalog::open_in_memory;

    #[test]
    fn runs_in_the_same_second_get_distinct_ids() {
        let connection = open_in_memory();
        let ids: Vec<String> = (0..3)
            .map(|_| new_run(&connection, "scan").unwrap())
            .collect();
        assert_eq!(
            ids.iter().collect::<std::collections::BTreeSet<_>>().len(),
            3
        );
    }
}
