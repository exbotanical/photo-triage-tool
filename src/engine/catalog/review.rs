// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! The review page's view of the pending assets, and the edits it makes.

use std::collections::{BTreeMap, HashMap};

use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::engine::error::Result;
use crate::engine::model::{
    AssetKind, CaptureSource, Confidence, Decision, Flag, GroupKind, Role, TagSource,
};
use crate::engine::organize::naming;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Tag {
    pub tag: String,
    pub source: TagSource,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AssetFile {
    pub id: i64,
    pub name: String,
    pub role: Role,
    pub size: i64,
    pub mime: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Asset {
    pub id: i64,
    pub kind: AssetKind,
    pub owner: String,
    pub capture: Option<String>,
    pub confidence: Confidence,
    pub place: Option<String>,
    pub decision: Decision,
    pub proposed: Decision,
    pub reviewed: bool,
    pub flags: Vec<Flag>,
    pub group_id: Option<i64>,
    pub tags: Vec<Tag>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_s: Option<f64>,
    pub files: Vec<AssetFile>,
    pub folder: String,
    #[serde(skip)]
    pub event_id: Option<i64>,
    #[serde(skip)]
    pub group_rank: Option<i64>,
    #[serde(skip)]
    pub local: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Folder {
    pub key: String,
    pub kind: &'static str,
    pub event_id: Option<i64>,
    pub name: String,
    pub proposed_name: String,
    pub start: Option<String>,
    pub end: Option<String>,
    pub place: Option<String>,
    pub tags: Vec<String>,
    pub asset_ids: Vec<i64>,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Group {
    pub id: i64,
    pub kind: GroupKind,
    pub asset_ids: Vec<i64>,
    pub keeper_id: i64,
    pub reviewed: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct Summary {
    pub assets: usize,
    pub keep: usize,
    pub quarantine: usize,
    pub exact_duplicates: usize,
    pub groups_unreviewed: usize,
    pub flagged_unreviewed: usize,
    pub undated: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Review {
    pub summary: Summary,
    pub folders: Vec<Folder>,
    pub assets: BTreeMap<String, Asset>,
    pub groups: Vec<Group>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub id: i64,
    pub name: String,
    pub proposed_name: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub tags: Vec<String>,
}

pub fn review(connection: &Connection) -> Result<Review> {
    let events = pending_events(connection)?;
    let mut assets = pending_assets(connection, &events)?;
    attach_files(connection, &mut assets)?;
    attach_tags(connection, &mut assets)?;
    let groups = groups(connection, &assets)?;
    let summary = summary(connection, &assets, &groups)?;
    let folders = folders(&assets, &events);
    Ok(Review {
        summary,
        folders,
        assets: assets
            .into_iter()
            .map(|asset| (asset.id.to_string(), asset))
            .collect(),
        groups,
    })
}

/// One pending asset as the review page shows it.
pub fn asset(connection: &Connection, id: i64) -> Result<Option<Asset>> {
    Ok(review(connection)?.assets.remove(&id.to_string()))
}

pub fn set_decision(connection: &Connection, id: i64, decision: Decision) -> Result<bool> {
    let changed = connection.execute(
        "UPDATE assets SET decision = ?2, reviewed = 1 WHERE id = ?1 AND status = 'pending'",
        params![id, decision.as_str()],
    )?;
    Ok(changed == 1)
}

pub fn set_tags(connection: &mut Connection, id: i64, tags: &[String]) -> Result<bool> {
    let transaction = connection.transaction()?;
    let pending: Option<i64> = transaction
        .query_row(
            "SELECT id FROM assets WHERE id = ?1 AND status = 'pending'",
            [id],
            |row| row.get(0),
        )
        .optional()?;
    if pending.is_none() {
        return Ok(false);
    }
    transaction.execute(
        "DELETE FROM tags WHERE asset_id = ?1 AND source = ?2",
        params![id, TagSource::Manual.as_str()],
    )?;
    for tag in clean_tags(tags) {
        transaction.execute(
            "INSERT OR IGNORE INTO tags (asset_id, tag, source) VALUES (?1, ?2, ?3)",
            params![id, tag, TagSource::Manual.as_str()],
        )?;
    }
    transaction.commit()?;
    Ok(true)
}

pub fn update_event(connection: &Connection, id: i64, name: &str, tags: &[String]) -> Result<bool> {
    let tags = serde_json::to_string(&clean_tags(tags))?;
    let changed = connection.execute(
        "UPDATE events SET name = ?2, tags = ?3 WHERE id = ?1",
        params![id, name.trim(), tags],
    )?;
    Ok(changed == 1)
}

/// Creates an event over the days `start` to `end` and moves the pending dated assets of those
/// days into it.
pub fn create_event(
    connection: &mut Connection,
    name: &str,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<i64> {
    let transaction = connection.transaction()?;
    transaction.execute(
        "INSERT INTO events (name, start_day, end_day) VALUES (?1, ?2, ?3)",
        params![name.trim(), start.to_string(), end.to_string()],
    )?;
    let id = transaction.last_insert_rowid();
    transaction.execute(
        "UPDATE assets SET event_id = ?1 WHERE status = 'pending' AND capture_source != ?2
         AND substr(capture_local, 1, 10) BETWEEN ?3 AND ?4",
        params![
            id,
            CaptureSource::Mtime.as_str(),
            start.to_string(),
            end.to_string()
        ],
    )?;
    remove_unused_events(&transaction)?;
    transaction.commit()?;
    Ok(id)
}

/// Moves the assets of event `id` into event `into`, widens `into` to cover both, and removes `id`.
pub fn merge_event(connection: &mut Connection, id: i64, into: i64) -> Result<bool> {
    if id == into {
        return Ok(false);
    }
    let transaction = connection.transaction()?;
    let (Some(source), Some(target)) = (event(&transaction, id)?, event(&transaction, into)?)
    else {
        return Ok(false);
    };
    transaction.execute(
        "UPDATE assets SET event_id = ?2 WHERE event_id = ?1",
        params![id, into],
    )?;
    transaction.execute(
        "UPDATE events SET start_day = ?2, end_day = ?3 WHERE id = ?1",
        params![
            into,
            source.start.min(target.start).to_string(),
            source.end.max(target.end).to_string()
        ],
    )?;
    transaction.execute("DELETE FROM events WHERE id = ?1", [id])?;
    transaction.commit()?;
    Ok(true)
}

pub fn delete_event(connection: &Connection, id: i64) -> Result<bool> {
    connection.execute(
        "UPDATE assets SET event_id = NULL WHERE event_id = ?1",
        [id],
    )?;
    Ok(connection.execute("DELETE FROM events WHERE id = ?1", [id])? == 1)
}

/// Sets each member's decision to its proposed one and marks the group reviewed.
pub fn accept_group(connection: &Connection, id: i64) -> Result<bool> {
    connection.execute(
        "UPDATE assets SET decision = proposed, reviewed = 1 WHERE group_id = ?1 AND status = 'pending'",
        [id],
    )?;
    Ok(connection.execute("UPDATE groups SET reviewed = 1 WHERE id = ?1", [id])? == 1)
}

pub fn event(connection: &Connection, id: i64) -> Result<Option<Event>> {
    Ok(connection
        .query_row(
            "SELECT id, name, proposed_name, start_day, end_day, tags FROM events WHERE id = ?1",
            [id],
            event_row,
        )
        .optional()?)
}

fn remove_unused_events(connection: &Connection) -> Result<()> {
    connection.execute(
        "DELETE FROM events WHERE id NOT IN (SELECT event_id FROM assets WHERE event_id IS NOT NULL)",
        [],
    )?;
    Ok(())
}

fn clean_tags(tags: &[String]) -> Vec<String> {
    let mut clean: Vec<String> = tags
        .iter()
        .map(|tag| tag.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|tag| !tag.is_empty())
        .collect();
    clean.dedup();
    clean
}

fn event_row(row: &Row) -> rusqlite::Result<Event> {
    let day = |index: usize| -> rusqlite::Result<NaiveDate> {
        let text: String = row.get(index)?;
        text.parse().map_err(|_| {
            rusqlite::Error::InvalidColumnType(index, text, rusqlite::types::Type::Text)
        })
    };
    let tags: String = row.get(5)?;
    Ok(Event {
        id: row.get(0)?,
        name: row.get(1)?,
        proposed_name: row.get(2)?,
        start: day(3)?,
        end: day(4)?,
        tags: serde_json::from_str(&tags).unwrap_or_default(),
    })
}

fn pending_events(connection: &Connection) -> Result<HashMap<i64, Event>> {
    let mut statement = connection.prepare(
        "SELECT id, name, proposed_name, start_day, end_day, tags FROM events
         WHERE id IN (SELECT event_id FROM assets WHERE status = 'pending')",
    )?;
    let events = statement
        .query_map([], event_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(events.into_iter().map(|event| (event.id, event)).collect())
}

fn pending_assets(connection: &Connection, events: &HashMap<i64, Event>) -> Result<Vec<Asset>> {
    let mut statement = connection.prepare(
        "SELECT id, kind, owner, capture_local, capture_source, confidence, place, decision, proposed,
            reviewed, flags, group_id, group_rank, width, height, duration_s, event_id
         FROM assets WHERE status = 'pending' ORDER BY capture_local, id",
    )?;
    let assets = statement
        .query_map([], |row| asset_row(row, events))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(assets)
}

fn asset_row(row: &Row, events: &HashMap<i64, Event>) -> rusqlite::Result<Asset> {
    let text = |index: usize| -> rusqlite::Result<String> { row.get(index) };
    let local_text = text(3)?;
    let local = NaiveDateTime::parse_from_str(&local_text, "%Y-%m-%dT%H:%M:%S").unwrap_or_default();
    let dated = text(4)? != CaptureSource::Mtime.as_str();
    let event_id: Option<i64> = row.get(16)?;
    let flags = text(10)?;
    Ok(Asset {
        id: row.get(0)?,
        kind: AssetKind::parse(&text(1)?).unwrap_or(AssetKind::Photo),
        owner: text(2)?,
        capture: dated.then_some(local_text),
        confidence: Confidence::parse(&text(5)?).unwrap_or(Confidence::Low),
        place: row.get(6)?,
        decision: Decision::parse(&text(7)?).unwrap_or(Decision::Keep),
        proposed: Decision::parse(&text(8)?).unwrap_or(Decision::Keep),
        reviewed: row.get(9)?,
        flags: flags.split(',').filter_map(Flag::parse).collect(),
        group_id: row.get(11)?,
        group_rank: row.get(12)?,
        tags: Vec::new(),
        width: row.get(13)?,
        height: row.get(14)?,
        duration_s: row.get(15)?,
        files: Vec::new(),
        folder: folder_of(
            dated.then_some(local.date()),
            event_id.and_then(|id| events.get(&id)),
        ),
        event_id,
        local,
    })
}

/// The library folder of an asset: its event's when the event is named, else its day's.
pub fn folder_of(day: Option<NaiveDate>, event: Option<&Event>) -> String {
    match (day, event) {
        (Some(_), Some(event)) if !event.name.is_empty() => {
            naming::folder(Some(event.start), &event.name)
        }
        (day, _) => naming::folder(day, ""),
    }
}

fn attach_files(connection: &Connection, assets: &mut [Asset]) -> Result<()> {
    let index: HashMap<i64, usize> = assets.iter().enumerate().map(|(i, a)| (a.id, i)).collect();
    let mut statement = connection.prepare(
        "SELECT f.asset_id, f.id, f.original_name, f.role, f.size, f.mime FROM files f
         JOIN assets a ON a.id = f.asset_id WHERE a.status = 'pending' ORDER BY f.id",
    )?;
    let rows = statement.query_map([], |row| {
        let role: String = row.get(3)?;
        Ok((
            row.get::<_, i64>(0)?,
            AssetFile {
                id: row.get(1)?,
                name: row.get(2)?,
                role: Role::parse(&role).unwrap_or(Role::Primary),
                size: row.get(4)?,
                mime: row.get(5)?,
            },
        ))
    })?;
    for row in rows {
        let (asset_id, file) = row?;
        if let Some(&i) = index.get(&asset_id) {
            assets[i].files.push(file);
        }
    }
    Ok(())
}

fn attach_tags(connection: &Connection, assets: &mut [Asset]) -> Result<()> {
    let index: HashMap<i64, usize> = assets.iter().enumerate().map(|(i, a)| (a.id, i)).collect();
    let mut statement = connection.prepare(
        "SELECT t.asset_id, t.tag, t.source FROM tags t JOIN assets a ON a.id = t.asset_id
         WHERE a.status = 'pending' ORDER BY t.source, t.tag",
    )?;
    let rows = statement.query_map([], |row| {
        let source: String = row.get(2)?;
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?, source))
    })?;
    for row in rows {
        let (asset_id, tag, source) = row?;
        if let (Some(&i), Some(source)) = (index.get(&asset_id), TagSource::parse(&source)) {
            assets[i].tags.push(Tag { tag, source });
        }
    }
    Ok(())
}

fn groups(connection: &Connection, assets: &[Asset]) -> Result<Vec<Group>> {
    let mut members: BTreeMap<i64, Vec<(i64, i64)>> = BTreeMap::new();
    for asset in assets {
        if let Some(group) = asset.group_id {
            members
                .entry(group)
                .or_default()
                .push((asset.group_rank.unwrap_or(i64::MAX), asset.id));
        }
    }
    let mut groups = Vec::new();
    for (id, mut ranked) in members {
        ranked.sort_unstable();
        let (kind, reviewed): (String, bool) = connection.query_row(
            "SELECT kind, reviewed FROM groups WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let asset_ids: Vec<i64> = ranked.into_iter().map(|(_, asset)| asset).collect();
        groups.push(Group {
            id,
            kind: GroupKind::parse(&kind).unwrap_or(GroupKind::Near),
            keeper_id: asset_ids[0],
            asset_ids,
            reviewed,
        });
    }
    Ok(groups)
}

fn summary(connection: &Connection, assets: &[Asset], groups: &[Group]) -> Result<Summary> {
    let exact_duplicates: i64 = connection.query_row(
        "SELECT count(*) FROM files WHERE status = 'duplicate'
         AND scan_run IN (SELECT scan_run FROM assets WHERE status = 'pending')",
        [],
        |row| row.get(0),
    )?;
    Ok(Summary {
        assets: assets.len(),
        keep: assets
            .iter()
            .filter(|a| a.decision == Decision::Keep)
            .count(),
        quarantine: assets
            .iter()
            .filter(|a| a.decision == Decision::Quarantine)
            .count(),
        exact_duplicates: usize::try_from(exact_duplicates).unwrap_or(0),
        groups_unreviewed: groups.iter().filter(|g| !g.reviewed).count(),
        flagged_unreviewed: assets
            .iter()
            .filter(|a| !a.reviewed && a.flags.iter().any(|f| f.is_dud()))
            .count(),
        undated: assets.iter().filter(|a| a.capture.is_none()).count(),
    })
}

/// Each event's folder, each day's folder of the assets in no named event, and the undated
/// folder, in chronological order with the undated folder last.
fn folders(assets: &[Asset], events: &HashMap<i64, Event>) -> Vec<Folder> {
    let mut by_key: BTreeMap<(String, String), Folder> = BTreeMap::new();
    for asset in assets {
        let event = asset
            .event_id
            .and_then(|id| events.get(&id))
            .filter(|_| asset.capture.is_some());
        let (sort, folder) = match (asset.capture.as_ref(), event) {
            (Some(_), Some(event)) => (event.start.to_string(), event_folder(event)),
            (Some(_), None) => (
                asset.local.date().to_string(),
                day_folder(asset.local.date()),
            ),
            (None, _) => ("~".into(), undated_folder()),
        };
        let entry = by_key.entry((sort, folder.key.clone())).or_insert(folder);
        entry.asset_ids.push(asset.id);
        if entry.place.is_none() {
            entry.place.clone_from(&asset.place);
        }
    }
    by_key.into_values().collect()
}

fn event_folder(event: &Event) -> Folder {
    Folder {
        key: format!("event:{}", event.id),
        kind: "event",
        event_id: Some(event.id),
        name: event.name.clone(),
        proposed_name: event.proposed_name.clone(),
        start: Some(event.start.to_string()),
        end: Some(event.end.to_string()),
        place: None,
        tags: event.tags.clone(),
        asset_ids: Vec::new(),
        path: if event.name.is_empty() {
            String::new()
        } else {
            naming::folder(Some(event.start), &event.name)
        },
    }
}

fn day_folder(day: NaiveDate) -> Folder {
    Folder {
        key: format!("day:{day}"),
        kind: "day",
        event_id: None,
        name: String::new(),
        proposed_name: String::new(),
        start: Some(day.to_string()),
        end: Some(day.to_string()),
        place: None,
        tags: Vec::new(),
        asset_ids: Vec::new(),
        path: naming::folder(Some(day), ""),
    }
}

fn undated_folder() -> Folder {
    Folder {
        key: "undated".into(),
        kind: "undated",
        event_id: None,
        name: String::new(),
        proposed_name: String::new(),
        start: None,
        end: None,
        place: None,
        tags: Vec::new(),
        asset_ids: Vec::new(),
        path: naming::folder(None, ""),
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDateTime;

    use super::*;
    use crate::engine::catalog::open_in_memory;
    use crate::engine::catalog::scan::{NewAsset, NewEvent, NewFile, Scan, insert};
    use crate::engine::model::{Capture, Confidence};

    fn asset(
        local: &str,
        source: CaptureSource,
        group: Option<(usize, usize)>,
        event: Option<usize>,
    ) -> NewAsset {
        NewAsset {
            kind: AssetKind::Photo,
            owner: "A".into(),
            capture: Capture {
                local: NaiveDateTime::parse_from_str(local, "%Y-%m-%d %H:%M:%S").unwrap(),
                offset_minutes: None,
                source,
                confidence: Confidence::High,
            },
            gps: None,
            gps_source: None,
            place: Some("Lisbon, PT".into()),
            width: None,
            height: None,
            duration_s: None,
            flags: Vec::new(),
            thumb: None,
            orientation: None,
            proposed: if group.is_some_and(|(_, rank)| rank > 0) {
                Decision::Quarantine
            } else {
                Decision::Keep
            },
            people: vec!["Ana".into()],
            content_tags: vec!["a beach".into()],
            files: vec![NewFile {
                role: Role::Primary,
                original_name: format!("{local}.jpg"),
                source: format!("A/{local}.jpg"),
                path: format!("work/r/A/{local}.jpg"),
                size: 10,
                sha256: local.into(),
                mime: None,
            }],
            group,
            event,
        }
    }

    fn catalog() -> Connection {
        let mut connection = open_in_memory();
        let day = |text: &str| NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap();
        let assets = [
            asset(
                "2024-07-12 10:00:00",
                CaptureSource::Exif,
                Some((0, 0)),
                Some(0),
            ),
            asset(
                "2024-07-12 10:00:05",
                CaptureSource::Exif,
                Some((0, 1)),
                Some(0),
            ),
            asset("2024-07-13 09:00:00", CaptureSource::Exif, None, Some(0)),
            asset("2024-08-01 09:00:00", CaptureSource::Exif, None, None),
            asset("2024-08-02 09:00:00", CaptureSource::Exif, None, None),
            asset("2030-01-01 00:00:00", CaptureSource::Mtime, None, None),
        ];
        insert(
            &mut connection,
            &Scan {
                run: "r",
                assets: &assets,
                groups: &[GroupKind::Near],
                events: &[NewEvent {
                    name: "Lisbon-PT".into(),
                    start: day("2024-07-12"),
                    end: day("2024-07-13"),
                }],
                duplicates: &[],
            },
        )
        .unwrap();
        connection
    }

    fn keys(review: &Review) -> Vec<(String, Vec<i64>, String)> {
        review
            .folders
            .iter()
            .map(|f| (f.key.clone(), f.asset_ids.clone(), f.path.clone()))
            .collect()
    }

    #[test]
    fn the_review_lists_folders_groups_and_counts() {
        let connection = catalog();
        let review = review(&connection).unwrap();
        assert_eq!(
            keys(&review),
            [
                (
                    "event:1".into(),
                    vec![1, 2, 3],
                    "2024/2024-07-12_Lisbon-PT".into()
                ),
                ("day:2024-08-01".into(), vec![4], "2024/2024-08-01".into()),
                ("day:2024-08-02".into(), vec![5], "2024/2024-08-02".into()),
                ("undated".into(), vec![6], "undated".into()),
            ]
        );
        assert_eq!(
            review.groups,
            [Group {
                id: 1,
                kind: GroupKind::Near,
                asset_ids: vec![1, 2],
                keeper_id: 1,
                reviewed: false
            }]
        );
        assert_eq!(
            review.summary,
            Summary {
                assets: 6,
                keep: 5,
                quarantine: 1,
                exact_duplicates: 0,
                groups_unreviewed: 1,
                flagged_unreviewed: 0,
                undated: 1
            }
        );
        assert_eq!(
            review.assets["1"].tags,
            [
                Tag {
                    tag: "Ana".into(),
                    source: TagSource::GooglePeople
                },
                Tag {
                    tag: "a beach".into(),
                    source: TagSource::Ml
                },
            ]
        );
        assert_eq!(review.assets["6"].capture, None);
    }

    #[test]
    fn edits_change_decisions_tags_events_and_groups() {
        let mut connection = catalog();
        assert!(set_decision(&connection, 2, Decision::Keep).unwrap());
        assert!(!set_decision(&connection, 99, Decision::Keep).unwrap());
        assert!(set_tags(&mut connection, 4, &[" beach  day ".into(), String::new()]).unwrap());
        let new = create_event(
            &mut connection,
            "Summer",
            NaiveDate::from_ymd_opt(2024, 8, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 8, 2).unwrap(),
        )
        .unwrap();
        assert!(merge_event(&mut connection, new, 1).unwrap());
        assert!(accept_group(&connection, 1).unwrap());

        let review = review(&connection).unwrap();
        assert_eq!(
            keys(&review)[0],
            (
                "event:1".into(),
                vec![1, 2, 3, 4, 5],
                "2024/2024-07-12_Lisbon-PT".into()
            )
        );
        assert_eq!(review.assets["2"].decision, Decision::Quarantine);
        assert!(review.assets["2"].reviewed);
        assert!(review.assets["4"].tags.contains(&Tag {
            tag: "beach day".into(),
            source: TagSource::Manual
        }));
        assert_eq!(review.summary.groups_unreviewed, 0);

        assert!(delete_event(&connection, 1).unwrap());
        assert_eq!(review_folders_paths(&connection)[0], "2024/2024-07-12");
    }

    #[test]
    fn content_tags_show_in_review_and_stay_out_of_the_tags_go_writes() {
        let connection = catalog();
        let review = review(&connection).unwrap();
        assert!(review.assets["1"].tags.contains(&Tag {
            tag: "a beach".into(),
            source: TagSource::Ml
        }));
        let pending = crate::engine::catalog::apply::pending(&connection).unwrap();
        assert_eq!(pending[0].tags, ["Ana"]);
    }

    fn review_folders_paths(connection: &Connection) -> Vec<String> {
        review(connection)
            .unwrap()
            .folders
            .into_iter()
            .map(|f| f.path)
            .collect()
    }
}
