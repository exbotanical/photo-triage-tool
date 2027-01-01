// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Go: quarantines rejected assets, files the rest into the library, writes their tags, routes
//! and pushes videos and sidecars, and stages the Amazon upload.

pub mod jpeg;
pub mod route;
pub mod tags;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::Local;
use rusqlite::Connection;
use serde::Serialize;

use crate::engine::apply::route::{Routable, Routes};
use crate::engine::apply::tags::{Outcome, Plan};
use crate::engine::catalog::{self, apply::PendingAsset, review::folder_of};
use crate::engine::config::{Config, TargetKind};
use crate::engine::error::{Error, Result};
use crate::engine::intake::move_file;
use crate::engine::model::{CaptureSource, Decision, GpsSource, Role};
use crate::engine::organize::naming;
use crate::engine::parallel;
use crate::engine::paths::Layout;
use crate::engine::tools::exiftool::Exiftool;
use crate::engine::tools::rclone::Rclone;

const TAG_CHUNK: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GoState {
    Idle,
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Push {
    pub target: String,
    pub files: usize,
    pub bytes: u64,
    pub checked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
pub struct GoResult {
    #[serde(skip)]
    pub run: String,
    pub filed: usize,
    pub quarantined: usize,
    pub tags_written: usize,
    pub tags_skipped: usize,
    pub upload_dir: Option<String>,
    pub upload_files: usize,
    pub upload_bytes: u64,
    pub pushes: Vec<Push>,
    pub local_only: usize,
    pub uploaded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GoStatus {
    pub state: GoState,
    pub step: String,
    pub done: usize,
    pub total: usize,
    pub error: Option<String>,
    pub result: Option<GoResult>,
}

impl Default for GoStatus {
    fn default() -> Self {
        Self {
            state: GoState::Idle,
            step: String::new(),
            done: 0,
            total: 0,
            error: None,
            result: None,
        }
    }
}

/// The shared status of a Go run, which the review page polls.
#[derive(Debug, Clone, Default)]
pub struct Progress(Arc<Mutex<GoStatus>>);

impl Progress {
    pub fn get(&self) -> GoStatus {
        self.0
            .lock()
            .map(|status| status.clone())
            .unwrap_or_default()
    }

    pub fn update(&self, change: impl FnOnce(&mut GoStatus)) {
        if let Ok(mut status) = self.0.lock() {
            change(&mut status);
        }
    }

    fn step(&self, step: &str, total: usize) {
        self.update(|status| {
            step.clone_into(&mut status.step);
            status.done = 0;
            status.total = total;
        });
    }

    fn advance(&self, by: usize) {
        self.update(|status| status.done += by);
    }
}

/// A file Go moved into the library.
#[derive(Debug, Clone)]
struct Filed {
    id: i64,
    path: PathBuf,
    library_path: String,
    routable: Routable,
    plan: Plan,
}

pub fn go(
    config: &Config,
    layout: &Layout,
    connection: &Connection,
    progress: &Progress,
) -> Result<GoResult> {
    let run = catalog::scan::new_run(connection, "apply")?;
    let assets = catalog::apply::pending(connection)?;
    let (keep, reject): (Vec<PendingAsset>, Vec<PendingAsset>) = assets
        .into_iter()
        .partition(|asset| asset.decision == Decision::Keep);

    progress.step("quarantining", reject.len());
    quarantine(layout, connection, &run, &reject, progress)?;
    progress.step("filing", keep.len());
    let filed = file(layout, connection, &run, &keep, progress)?;
    progress.step("writing tags", filed.len());
    let (written, skipped) = write_tags(config, connection, &filed, progress)?;
    let routables: Vec<Routable> = filed.iter().map(|f| f.routable.clone()).collect();
    let used = catalog::apply::target_usage(connection)?;
    let routes = route::route(&routables, &config.targets, &used, &config.routing);
    let placed = place(config, layout, connection, &run, &filed, &routes, progress)?;
    catalog::scan::finish_run(connection, &run, &Local::now().to_rfc3339())?;
    Ok(GoResult {
        run,
        filed: keep.len(),
        quarantined: reject.len(),
        tags_written: written,
        tags_skipped: skipped,
        ..placed
    })
}

/// Assigns the filed files that no destination took yet, such as videos a full target could not
/// hold, to the targets as they are now configured, then pushes and stages them.
pub fn push_unplaced(
    config: &Config,
    layout: &Layout,
    connection: &Connection,
    progress: &Progress,
) -> Result<GoResult> {
    let run = catalog::scan::new_run(connection, "push")?;
    let filed: Vec<Filed> = catalog::apply::unplaced(connection)?
        .into_iter()
        .map(|file| Filed {
            id: file.routable.file_id,
            path: layout.library().join(&file.library_path),
            library_path: file.library_path,
            routable: file.routable,
            plan: Plan::default(),
        })
        .collect();
    let routables: Vec<Routable> = filed.iter().map(|f| f.routable.clone()).collect();
    let used = catalog::apply::target_usage(connection)?;
    let routes = route::assign(&routables, &config.targets, &used, &config.routing);
    let placed = place(config, layout, connection, &run, &filed, &routes, progress)?;
    catalog::scan::finish_run(connection, &run, &Local::now().to_rfc3339())?;
    Ok(GoResult { run, ..placed })
}

/// Records each file's target, stages the Amazon files, pushes the rclone targets, and records
/// the staged upload.
fn place(
    config: &Config,
    layout: &Layout,
    connection: &Connection,
    run: &str,
    filed: &[Filed],
    routes: &Routes,
    progress: &Progress,
) -> Result<GoResult> {
    for (target, ids) in &routes.targets {
        for id in ids {
            catalog::apply::set_target(connection, *id, target)?;
        }
    }
    progress.step("staging the upload", routes.amazon.len());
    let (upload_dir, upload_bytes) = stage(layout, run, filed, routes, progress)?;
    let pushes = push(config, layout, connection, run, filed, routes, progress)?;
    if !routes.amazon.is_empty() {
        catalog::apply::record_upload(
            connection,
            run,
            &upload_dir.to_string_lossy(),
            routes.amazon.len(),
            upload_bytes,
        )?;
    }
    Ok(GoResult {
        run: run.to_owned(),
        upload_dir: (!routes.amazon.is_empty()).then(|| upload_dir.to_string_lossy().into_owned()),
        upload_files: routes.amazon.len(),
        upload_bytes,
        pushes,
        local_only: routes.local_only.len(),
        ..GoResult::default()
    })
}

/// Moves every file of each rejected asset to `quarantine/<run>/rejected/<source>`.
fn quarantine(
    layout: &Layout,
    connection: &Connection,
    run: &str,
    assets: &[PendingAsset],
    progress: &Progress,
) -> Result<()> {
    for asset in assets {
        for file in &asset.files {
            let destination = layout.quarantine(run).join("rejected").join(&file.source);
            move_file(&layout.absolute(&file.path), &destination)?;
            catalog::apply::file_moved(
                connection,
                file.id,
                &layout.relative(&destination),
                "quarantined",
            )?;
        }
        catalog::apply::asset_done(connection, asset.id, "quarantined", run)?;
        progress.advance(1);
    }
    Ok(())
}

/// Moves every file of each kept asset to `library/<folder>/<name>`, every member under the
/// prefix of the asset's capture time and owner.
fn file(
    layout: &Layout,
    connection: &Connection,
    run: &str,
    assets: &[PendingAsset],
    progress: &Progress,
) -> Result<Vec<Filed>> {
    let mut filed = Vec::new();
    for asset in assets {
        let dated = asset.capture_source != CaptureSource::Mtime;
        let folder = folder_of(dated.then_some(asset.local.date()), asset.event.as_ref());
        let directory = layout.library().join(&folder);
        for file in &asset.files {
            let wanted = naming::file_name(asset.local, &asset.owner, &file.original_name);
            let name = naming::unique(&wanted, |candidate| directory.join(candidate).exists());
            let destination = directory.join(&name);
            move_file(&layout.absolute(&file.path), &destination)?;
            catalog::apply::file_moved(
                connection,
                file.id,
                &layout.relative(&destination),
                "filed",
            )?;
            filed.push(Filed {
                id: file.id,
                library_path: format!("{folder}/{name}"),
                path: destination,
                routable: Routable {
                    file_id: file.id,
                    kind: asset.kind,
                    role: file.role,
                    size: file.size,
                    capture: asset.local,
                },
                plan: plan(asset, file.role),
            });
        }
        catalog::apply::asset_done(connection, asset.id, "filed", run)?;
        progress.advance(1);
    }
    Ok(filed)
}

/// The asset's tags, its event's name and tags, and its place's city, plus the capture time and
/// position when only a Takeout sidecar supplied them. Sidecars get no plan.
fn plan(asset: &PendingAsset, role: Role) -> Plan {
    if !role.is_media() {
        return Plan::default();
    }
    let mut tags = asset.tags.clone();
    if let Some(event) = asset.event.as_ref().filter(|event| !event.name.is_empty()) {
        tags.push(event.name.clone());
        tags.extend(event.tags.iter().cloned());
    }
    if let Some(city) = asset
        .place
        .as_deref()
        .and_then(|place| place.split(", ").next())
    {
        tags.push(city.to_owned());
    }
    let mut unique = Vec::new();
    for tag in tags {
        if !unique.contains(&tag) {
            unique.push(tag);
        }
    }
    Plan {
        tags: unique,
        capture: (asset.capture_source == CaptureSource::Takeout)
            .then(|| (asset.local, asset.offset_minutes.unwrap_or(0))),
        gps: asset
            .gps
            .filter(|_| asset.gps_source == Some(GpsSource::Takeout)),
    }
}

fn write_tags(
    config: &Config,
    connection: &Connection,
    filed: &[Filed],
    progress: &Progress,
) -> Result<(usize, usize)> {
    let chunks: Vec<&[Filed]> = filed.chunks(TAG_CHUNK).collect();
    let outcomes = parallel::map(&chunks, |chunk| -> Result<Vec<Outcome>> {
        let mut exiftool = Exiftool::start(&config.tools.exiftool)?;
        let outcomes = chunk
            .iter()
            .map(|file| tags::write(&mut exiftool, &file.path, &file.plan))
            .collect::<Result<Vec<_>>>()?;
        progress.advance(chunk.len());
        Ok(outcomes)
    });
    let (mut written, mut skipped) = (0, 0);
    for (chunk, outcomes) in chunks.iter().zip(outcomes) {
        for (file, outcome) in chunk.iter().zip(outcomes?) {
            match outcome {
                Outcome::Written(sha256) => {
                    catalog::apply::tags_written(connection, file.id, &sha256)?;
                    written += 1;
                }
                Outcome::Skipped => skipped += 1,
                Outcome::Unchanged => {}
            }
        }
    }
    Ok((written, skipped))
}

/// Hard-links each file routed to Amazon into `upload/<run>/<library path>`, copying where the
/// file system has no hard links.
fn stage(
    layout: &Layout,
    run: &str,
    filed: &[Filed],
    routes: &Routes,
    progress: &Progress,
) -> Result<(PathBuf, u64)> {
    let by_id: HashMap<i64, &Filed> = filed.iter().map(|f| (f.id, f)).collect();
    let root = layout.upload(run);
    let mut bytes = 0;
    for id in &routes.amazon {
        let Some(file) = by_id.get(id) else { continue };
        let destination = root.join(&file.library_path);
        link_or_copy(&file.path, &destination)?;
        bytes += file.routable.size;
        progress.advance(1);
    }
    Ok((root, bytes))
}

fn link_or_copy(from: &Path, to: &Path) -> Result<()> {
    let write_error = |source| Error::Write {
        path: to.to_owned(),
        source,
    };
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(write_error)?;
    }
    if std::fs::hard_link(from, to).is_ok() {
        return Ok(());
    }
    std::fs::copy(from, to).map(drop).map_err(write_error)
}

/// Copies each rclone target's files with rclone and checks them there.
fn push(
    config: &Config,
    layout: &Layout,
    connection: &Connection,
    run: &str,
    filed: &[Filed],
    routes: &Routes,
    progress: &Progress,
) -> Result<Vec<Push>> {
    let by_id: HashMap<i64, &Filed> = filed.iter().map(|f| (f.id, f)).collect();
    let rclone = Rclone {
        program: config.tools.rclone.clone(),
        config: config.tools.rclone_config.clone(),
    };
    let mut pushes = Vec::new();
    for target in config
        .targets
        .iter()
        .filter(|t| t.kind == TargetKind::Rclone)
    {
        let Some(ids) = routes.targets.get(&target.name) else {
            continue;
        };
        let Some(remote) = target.remote.as_deref() else {
            continue;
        };
        progress.step(&format!("copying to {}", target.name), ids.len());
        let members: Vec<&Filed> = ids.iter().filter_map(|id| by_id.get(id).copied()).collect();
        let list = layout
            .root
            .join("logs")
            .join(format!("{run}-{}.txt", target.name));
        write_list(&list, &members)?;
        rclone.copy(&layout.library(), remote, &list)?;
        let checked = rclone.check(&layout.library(), remote, &list)?;
        if checked {
            catalog::apply::mark_pushed(connection, ids)?;
        }
        progress.advance(ids.len());
        pushes.push(Push {
            target: target.name.clone(),
            files: members.len(),
            bytes: members.iter().map(|f| f.routable.size).sum(),
            checked,
        });
    }
    Ok(pushes)
}

fn write_list(path: &Path, files: &[&Filed]) -> Result<()> {
    let mut text = String::new();
    for file in files {
        text.push_str(&file.library_path);
        text.push('\n');
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| Error::Write {
            path: parent.to_owned(),
            source,
        })?;
    }
    std::fs::write(path, text).map_err(|source| Error::Write {
        path: path.to_owned(),
        source,
    })
}
