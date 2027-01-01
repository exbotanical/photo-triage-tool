// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! The steps of a scan, each a pure transformation of the previous step's output apart from the
//! files it reads, moves, or writes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::{NaiveDateTime, Utc};
use rusqlite::Connection;

use crate::engine::analysis::duds::{self, Subject};
use crate::engine::analysis::similar::{self, Candidate};
use crate::engine::analysis::{self, Analysis, METRIC_EDGE};
use crate::engine::catalog::scan::{NewAsset, NewDuplicate, NewEvent, NewFile, known_file};
use crate::engine::config::Config;
use crate::engine::error::{Error, Result};
use crate::engine::intake::hash::sha256_file;
use crate::engine::intake::{Incoming, move_file};
use crate::engine::metadata::capture::{self, Anchor, Inputs, Resolved};
use crate::engine::metadata::takeout;
use crate::engine::model::{
    AssetKind, Capture, CaptureSource, Confidence, Decision, GpsSource, GroupKind, Role,
};
use crate::engine::organize::associate::Grouping;
use crate::engine::organize::events;
use crate::engine::organize::file::{Class, ScannedFile};
use crate::engine::organize::place::Places;
use crate::engine::parallel;
use crate::engine::paths::Layout;
use crate::engine::tagging::{self, Rule, Tagger};
use crate::engine::tools::exiftool::{Exiftool, Meta};

const METADATA_CHUNK: usize = 250;

#[derive(Debug, Clone)]
pub struct Hashed {
    pub incoming: Incoming,
    pub size: u64,
    pub sha256: String,
}

pub fn hash(files: Vec<Incoming>) -> Result<Vec<Hashed>> {
    let results = parallel::map(&files, |incoming| {
        let size = std::fs::metadata(&incoming.path)
            .map_err(|source| Error::Read {
                path: incoming.path.clone(),
                source,
            })?
            .len();
        Ok((size, sha256_file(&incoming.path)?))
    });
    files
        .into_iter()
        .zip(results)
        .map(|(incoming, result)| {
            result.map(|(size, sha256)| Hashed {
                incoming,
                size,
                sha256,
            })
        })
        .collect()
}

/// Splits the files into the unique ones and the byte-identical copies. Within the scan the copy
/// kept is the one in a `Takeout` `Photos from YYYY` folder, then the one whose source sorts first,
/// which prefers the first owner; a file already in the catalog is always kept.
pub fn dedupe(connection: &Connection, files: Vec<Hashed>) -> Result<(Vec<Hashed>, Vec<Hashed>)> {
    let mut by_hash: HashMap<String, Vec<Hashed>> = HashMap::new();
    let mut order = Vec::new();
    for file in files {
        if !by_hash.contains_key(&file.sha256) {
            order.push(file.sha256.clone());
        }
        by_hash.entry(file.sha256.clone()).or_default().push(file);
    }
    let (mut unique, mut copies) = (Vec::new(), Vec::new());
    for sha256 in order {
        let mut same = by_hash.remove(&sha256).unwrap_or_default();
        same.sort_by(|a, b| keep_rank(&a.incoming.source).cmp(&keep_rank(&b.incoming.source)));
        if known_file(connection, &sha256)?.is_some() {
            copies.extend(same);
        } else {
            let mut same = same.into_iter();
            unique.extend(same.next());
            copies.extend(same);
        }
    }
    Ok((unique, copies))
}

fn keep_rank(source: &str) -> (bool, &str) {
    (!source.contains("/Photos from "), source)
}

/// Moves each copy to `quarantine/<run>/duplicates/<source>`.
pub fn set_aside(layout: &Layout, run: &str, copies: Vec<Hashed>) -> Result<Vec<NewDuplicate>> {
    copies
        .into_iter()
        .map(|copy| {
            let destination = layout
                .quarantine(run)
                .join("duplicates")
                .join(&copy.incoming.source);
            move_file(&copy.incoming.path, &destination)?;
            Ok(NewDuplicate {
                of_sha256: copy.sha256.clone(),
                file: new_file(layout, &copy, &destination, Role::Primary, None),
            })
        })
        .collect()
}

/// Reads each file's metadata and Takeout sidecar, matches sidecars to media, and resolves each
/// file's capture time.
pub fn read(config: &Config, files: Vec<Hashed>) -> Result<Vec<ScannedFile>> {
    let mut scanned: Vec<ScannedFile> = files.into_iter().map(scanned_file).collect();
    read_metadata(&config.tools.exiftool, &mut scanned)?;
    read_sidecars(&mut scanned);
    match_sidecars(&mut scanned);
    for index in 0..scanned.len() {
        let sidecar = scanned[index]
            .described_by
            .and_then(|s| scanned[s].sidecar.clone());
        let file = &scanned[index];
        let resolved = capture::resolve(&Inputs {
            meta: &file.meta,
            sidecar: sidecar.as_ref(),
            name: &file.name,
            mtime: mtime(&file.path),
        });
        scanned[index].resolved = resolved;
    }
    Ok(scanned)
}

fn scanned_file(hashed: Hashed) -> ScannedFile {
    let name = hashed
        .incoming
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let folder = hashed
        .incoming
        .source
        .rsplit_once('/')
        .map_or("", |(folder, _)| folder)
        .to_owned();
    ScannedFile {
        owner: hashed.incoming.owner,
        class: Class::of(&name),
        path: hashed.incoming.path,
        source: hashed.incoming.source,
        name,
        folder,
        size: hashed.size,
        sha256: hashed.sha256,
        meta: Meta::default(),
        sidecar: None,
        described_by: None,
        resolved: None,
    }
}

fn read_metadata(exiftool: &Path, files: &mut [ScannedFile]) -> Result<()> {
    let media: Vec<usize> = (0..files.len())
        .filter(|&i| matches!(files[i].class, Class::Photo | Class::Video))
        .collect();
    let chunks: Vec<Vec<PathBuf>> = media
        .chunks(METADATA_CHUNK)
        .map(|chunk| chunk.iter().map(|&i| files[i].path.clone()).collect())
        .collect();
    let results = parallel::map(&chunks, |paths| Exiftool::start(exiftool)?.read(paths));
    for (indices, metas) in media.chunks(METADATA_CHUNK).zip(results) {
        for (&index, meta) in indices.iter().zip(metas?) {
            files[index].meta = meta;
        }
    }
    Ok(())
}

fn read_sidecars(files: &mut [ScannedFile]) {
    for file in files
        .iter_mut()
        .filter(|f| f.name.to_ascii_lowercase().ends_with(".json"))
    {
        file.sidecar = std::fs::read_to_string(&file.path)
            .ok()
            .as_deref()
            .and_then(takeout::parse);
    }
}

fn match_sidecars(files: &mut [ScannedFile]) {
    let mut folders: HashMap<(String, String), (Vec<usize>, Vec<usize>)> = HashMap::new();
    for (index, file) in files.iter().enumerate() {
        let entry = folders
            .entry((file.owner.clone(), file.folder.clone()))
            .or_default();
        match file.class {
            Class::Photo | Class::Video => entry.1.push(index),
            Class::Sidecar if file.sidecar.is_some() => entry.0.push(index),
            _ => {}
        }
    }
    for (sidecars, media) in folders.into_values() {
        let named: Vec<(String, Option<String>)> = sidecars
            .iter()
            .map(|&i| {
                (
                    files[i].name.clone(),
                    files[i].sidecar.as_ref().and_then(|s| s.title.clone()),
                )
            })
            .collect();
        let media_names: Vec<String> = media.iter().map(|&i| files[i].name.clone()).collect();
        for (sidecar, found) in sidecars
            .iter()
            .zip(takeout::match_in_folder(&named, &media_names))
        {
            if let Some(found) = found {
                files[media[found]].described_by = Some(*sidecar);
            }
        }
    }
}

fn mtime(path: &Path) -> Option<NaiveDateTime> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(chrono::DateTime::<Utc>::from(modified).naive_utc())
}

/// The scan's assets, groups, and events.
pub struct Organized {
    pub assets: Vec<NewAsset>,
    pub groups: Vec<GroupKind>,
    pub events: Vec<NewEvent>,
}

pub fn organize(
    config: &Config,
    layout: &Layout,
    files: &[ScannedFile],
    groupings: &[Grouping],
) -> Result<Organized> {
    let captures = localize(config, files, groupings);
    let places = Places::new();
    let mut assets: Vec<NewAsset> = groupings
        .iter()
        .zip(&captures)
        .map(|(grouping, capture)| new_asset(layout, files, grouping, *capture, &places))
        .collect();
    let analyses = analyze(config, layout, files, groupings, &assets)?;
    for ((asset, grouping), analysis) in assets.iter_mut().zip(groupings).zip(&analyses) {
        let primary = &files[grouping.members[0].0];
        asset.flags = duds::flags(
            &Subject {
                kind: asset.kind,
                metrics: analysis.as_ref().map(|a| a.metrics),
                duration_s: asset.duration_s,
                name: &primary.name,
                software: primary.meta.software.as_deref(),
            },
            &config.duds,
        );
        if analysis.is_none() {
            asset.thumb = None;
        }
    }
    let groups = group_similar(config, &mut assets, &analyses);
    let events = propose_events(config, &mut assets);
    for asset in &mut assets {
        if asset.flags.iter().any(|flag| flag.is_dud()) {
            asset.proposed = Decision::Quarantine;
        }
    }
    Ok(Organized {
        assets,
        groups,
        events,
    })
}

/// Each asset's capture, with UTC-stored times converted by the owner's anchors.
fn localize(config: &Config, files: &[ScannedFile], groupings: &[Grouping]) -> Vec<Capture> {
    let mut anchors: HashMap<&str, Vec<Anchor>> = HashMap::new();
    for file in files {
        if let Some(anchor) = file.resolved.as_ref().and_then(Resolved::anchor) {
            anchors.entry(file.owner.as_str()).or_default().push(anchor);
        }
    }
    let zone = config.tz();
    groupings
        .iter()
        .map(|grouping| {
            let primary = &files[grouping.members[0].0];
            let resolved = primary.resolved.unwrap_or(Resolved::Utc {
                utc: Utc::now().naive_utc(),
                source: CaptureSource::Mtime,
                confidence: Confidence::Low,
            });
            resolved.localize(
                anchors
                    .get(primary.owner.as_str())
                    .map_or(&[], Vec::as_slice),
                zone,
            )
        })
        .collect()
}

fn new_asset(
    layout: &Layout,
    files: &[ScannedFile],
    grouping: &Grouping,
    capture: Capture,
    places: &Places,
) -> NewAsset {
    let primary = &files[grouping.members[0].0];
    let sidecar = primary.described_by.and_then(|s| files[s].sidecar.as_ref());
    let (gps, gps_source) = match (primary.meta.gps, sidecar.and_then(|s| s.gps)) {
        (Some(gps), _) => (Some(gps), Some(GpsSource::File)),
        (None, Some(gps)) => (Some(gps), Some(GpsSource::Takeout)),
        (None, None) => (None, None),
    };
    NewAsset {
        kind: grouping.kind,
        owner: primary.owner.clone(),
        capture,
        gps,
        gps_source,
        place: gps.map(|(lat, lon)| places.label(lat, lon)),
        width: primary.meta.width,
        height: primary.meta.height,
        duration_s: if grouping.kind == AssetKind::Video {
            primary.meta.duration_s
        } else {
            None
        },
        flags: Vec::new(),
        thumb: Some(format!("thumbs/{}.jpg", primary.sha256)),
        orientation: primary.meta.orientation,
        proposed: Decision::Keep,
        people: sidecar.map(|s| s.people.clone()).unwrap_or_default(),
        content_tags: Vec::new(),
        files: grouping
            .members
            .iter()
            .map(|&(index, role)| {
                let file = &files[index];
                let hashed = Hashed {
                    incoming: Incoming {
                        owner: file.owner.clone(),
                        path: file.path.clone(),
                        source: file.source.clone(),
                    },
                    size: file.size,
                    sha256: file.sha256.clone(),
                };
                new_file(layout, &hashed, &file.path, role, file.meta.mime.clone())
            })
            .collect(),
        group: None,
        event: None,
    }
}

fn new_file(
    layout: &Layout,
    hashed: &Hashed,
    path: &Path,
    role: Role,
    mime: Option<String>,
) -> NewFile {
    NewFile {
        role,
        original_name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        source: hashed.incoming.source.clone(),
        path: layout.relative(path),
        size: hashed.size,
        sha256: hashed.sha256.clone(),
        mime,
    }
}

/// Decodes each asset's primary file, or a raw pair's cover, writes its thumbnail, and measures it.
fn analyze(
    config: &Config,
    layout: &Layout,
    files: &[ScannedFile],
    groupings: &[Grouping],
    assets: &[NewAsset],
) -> Result<Vec<Option<Analysis>>> {
    let jobs: Vec<(PathBuf, Option<u8>, PathBuf)> = groupings
        .iter()
        .zip(assets)
        .map(|(grouping, asset)| {
            let primary = &files[grouping.members[0].0];
            let thumb = layout.absolute(asset.thumb.as_deref().unwrap_or_default());
            (primary.path.clone(), primary.meta.orientation, thumb)
        })
        .collect();
    parallel::map(&jobs, |(path, orientation, thumb)| {
        match analysis::decode(&config.tools, path, *orientation, METRIC_EDGE) {
            Some(image) => analysis::analyze(&image, thumb).map(Some),
            None => Ok(None),
        }
    })
    .into_iter()
    .collect()
}

fn group_similar(
    config: &Config,
    assets: &mut [NewAsset],
    analyses: &[Option<Analysis>],
) -> Vec<GroupKind> {
    let indices: Vec<usize> = (0..assets.len())
        .filter(|&i| {
            assets[i].kind != AssetKind::Video
                && assets[i].capture.is_dated()
                && analyses[i].is_some()
        })
        .collect();
    let candidates: Vec<Candidate> = indices
        .iter()
        .filter_map(|&i| {
            let measured = analyses[i].as_ref()?;
            let asset = &assets[i];
            Some(Candidate {
                owner: asset.owner.clone(),
                capture: asset.capture.local,
                phash: measured.phash.clone(),
                pixels: u64::from(asset.width.unwrap_or(0)) * u64::from(asset.height.unwrap_or(0)),
                laplacian: measured.metrics.laplacian,
                size: asset.files.first().map_or(0, |file| file.size),
                dud: asset.flags.iter().any(|flag| flag.is_dud()),
            })
        })
        .collect();
    let groups = similar::groups(&candidates, &config.similar);
    for (group_index, group) in groups.iter().enumerate() {
        for (rank, &candidate) in group.ranked.iter().enumerate() {
            let asset = &mut assets[indices[candidate]];
            asset.group = Some((group_index, rank));
            if rank > 0 {
                asset.proposed = Decision::Quarantine;
            }
        }
    }
    groups.iter().map(|group| group.kind).collect()
}

fn propose_events(config: &Config, assets: &mut [NewAsset]) -> Vec<NewEvent> {
    let dated: Vec<usize> = (0..assets.len())
        .filter(|&i| assets[i].capture.is_dated())
        .collect();
    let captures: Vec<(NaiveDateTime, Option<String>)> = dated
        .iter()
        .map(|&i| (assets[i].capture.local, assets[i].place.clone()))
        .collect();
    let proposals = events::propose(&captures, &config.events);
    for (event_index, proposal) in proposals.iter().enumerate() {
        for &member in &proposal.members {
            assets[dated[member]].event = Some(event_index);
        }
    }
    proposals
        .into_iter()
        .map(|proposal| NewEvent {
            name: proposal.label,
            start: proposal.start,
            end: proposal.end,
        })
        .collect()
}

const TAG_BATCH: usize = 16;

/// What the tagging step did.
#[derive(Debug, PartialEq, Eq)]
pub enum Tagging {
    Disabled,
    /// The model's files are not in this directory.
    NoModel(PathBuf),
    Tagged {
        assets: usize,
    },
}

/// Gives each asset with a thumbnail the labels the local tagging model assigns it.
pub fn tag_content(config: &Config, layout: &Layout, assets: &mut [NewAsset]) -> Result<Tagging> {
    if !config.tags.enabled {
        return Ok(Tagging::Disabled);
    }
    let dir = match &config.tags.model_dir {
        Some(dir) => dir.clone(),
        None => crate::engine::paths::default_model_dir()?,
    };
    let labels: Vec<String> = config.tags.labels.clone().unwrap_or_else(|| {
        tagging::DEFAULT_LABELS
            .iter()
            .map(|label| (*label).to_owned())
            .collect()
    });
    let thumbed: Vec<usize> = (0..assets.len())
        .filter(|&i| assets[i].thumb.is_some())
        .collect();
    if thumbed.is_empty() {
        return Ok(Tagging::Tagged { assets: 0 });
    }
    let Some(tagger) = Tagger::load(&dir, &labels)? else {
        return Ok(Tagging::NoModel(dir));
    };
    let rule = Rule {
        min_probability: config.tags.min_probability,
        relative: config.tags.relative,
        max: config.tags.per_asset,
    };
    for batch in thumbed.chunks(TAG_BATCH) {
        let images: Vec<(usize, image::DynamicImage)> = batch
            .iter()
            .filter_map(|&i| {
                let thumb = layout.absolute(assets[i].thumb.as_deref()?);
                image::open(thumb).ok().map(|image| (i, image))
            })
            .collect();
        let decoded: Vec<image::DynamicImage> =
            images.iter().map(|(_, image)| image.clone()).collect();
        for ((index, _), tags) in images.iter().zip(tagger.tag(&decoded, &rule)?) {
            assets[*index].content_tags = tags;
        }
    }
    Ok(Tagging::Tagged {
        assets: thumbed.len(),
    })
}
