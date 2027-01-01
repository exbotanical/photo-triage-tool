// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Which files form one asset: a Live Photo's still and video, an edit and its original, a raw
//! file and its cover, and each file's AAE and Takeout sidecars.

use std::collections::HashMap;
use std::sync::LazyLock;

use chrono::{NaiveDateTime, TimeDelta};
use regex::Regex;

use crate::engine::metadata::capture::Resolved;
use crate::engine::model::{AssetKind, Role};
use crate::engine::organize::file::{Class, ScannedFile};

/// The longest gap between a still and a video of one Live Photo matched by name.
const LIVE_WINDOW: TimeDelta = TimeDelta::seconds(3);
/// The longest video matched by name as a Live Photo's when the times cannot be compared.
const LIVE_MAX_SECONDS: f64 = 4.0;

static IPHONE_EDIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^img_[eo](\d+)$").expect("the pattern is valid"));
static RAW_COVER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.+)\.raw-01\.cover$").expect("the pattern is valid"));
static RAW_ORIGINAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.+)\.raw-02\.original$").expect("the pattern is valid"));

/// One asset: its kind, and its files' indices with their roles, the primary first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grouping {
    pub kind: AssetKind,
    pub members: Vec<(usize, Role)>,
}

/// Groups `files` into assets. Files of class `Other`, and sidecars that describe no media
/// file, belong to no asset.
pub fn associate(files: &[ScannedFile]) -> Vec<Grouping> {
    let mut builder = Builder {
        files,
        asset_of: vec![None; files.len()],
        groupings: Vec::new(),
    };
    builder.raw_pairs();
    builder.photos();
    builder.live_by_identifier();
    builder.live_by_name();
    builder.edits();
    builder.videos();
    builder.aae_sidecars();
    builder.takeout_sidecars();
    builder.groupings
}

struct Builder<'a> {
    files: &'a [ScannedFile],
    asset_of: Vec<Option<usize>>,
    groupings: Vec<Grouping>,
}

impl Builder<'_> {
    fn raw_pairs(&mut self) {
        for (cover, file) in self.files.iter().enumerate() {
            let Some(prefix) = RAW_COVER.captures(&file.stem()).map(|c| c[1].to_owned()) else {
                continue;
            };
            let raw = self.find_unassigned(|other| {
                other.owner == file.owner
                    && other.folder == file.folder
                    && RAW_ORIGINAL
                        .captures(&other.stem())
                        .is_some_and(|c| c[1] == prefix)
            });
            if let Some(raw) = raw {
                self.add(
                    AssetKind::RawPair,
                    &[(cover, Role::Cover), (raw, Role::Raw)],
                );
            }
        }
    }

    /// Every photo that is not an edit becomes an asset; a Motion Photo is its own kind.
    fn photos(&mut self) {
        for (index, file) in self.files.iter().enumerate() {
            if file.class == Class::Photo
                && self.asset_of[index].is_none()
                && original_stem(file).is_none()
            {
                let kind = if is_motion(file) {
                    AssetKind::Motion
                } else {
                    AssetKind::Photo
                };
                self.add(kind, &[(index, Role::Primary)]);
            }
        }
    }

    fn live_by_identifier(&mut self) {
        let mut videos: HashMap<(&str, &str), usize> = HashMap::new();
        for (index, file) in self.files.iter().enumerate() {
            if let (Class::Video, Some(id)) = (file.class, file.meta.content_identifier.as_deref())
            {
                videos.entry((file.owner.as_str(), id)).or_insert(index);
            }
        }
        for still in 0..self.files.len() {
            let file = &self.files[still];
            let Some(id) = file.meta.content_identifier.as_deref() else {
                continue;
            };
            if file.class != Class::Photo {
                continue;
            }
            if let Some(&video) = videos.get(&(file.owner.as_str(), id)) {
                self.attach_live(still, video);
            }
        }
    }

    fn live_by_name(&mut self) {
        for video in 0..self.files.len() {
            let file = &self.files[video];
            if file.class != Class::Video || self.asset_of[video].is_some() {
                continue;
            }
            let still = self.find_any(|other| {
                other.class == Class::Photo
                    && other.owner == file.owner
                    && other.folder == file.folder
                    && other.stem() == file.stem()
                    && same_moment(other, file)
            });
            if let Some(still) = still {
                self.attach_live(still, video);
            }
        }
    }

    fn attach_live(&mut self, still: usize, video: usize) {
        let Some(asset) = self.asset_of[still] else {
            return;
        };
        if self.asset_of[video].is_some() || self.groupings[asset].kind != AssetKind::Photo {
            return;
        }
        self.groupings[asset].kind = AssetKind::Live;
        self.join(asset, video, Role::LiveVideo);
    }

    /// `IMG_E1234` and Takeout's `-edited` copies join their original's asset; an edit without
    /// its original becomes an asset of its own.
    fn edits(&mut self) {
        for index in 0..self.files.len() {
            let file = &self.files[index];
            if self.asset_of[index].is_some() || !matches!(file.class, Class::Photo | Class::Video)
            {
                continue;
            }
            let Some(original) = original_stem(file) else {
                continue;
            };
            let found = self.find_any(|other| {
                other.class == file.class
                    && other.owner == file.owner
                    && other.folder == file.folder
                    && other.stem() == original
            });
            match found.and_then(|original| self.asset_of[original]) {
                Some(asset) => {
                    let role = if file.class == Class::Photo {
                        Role::Edit
                    } else {
                        Role::LiveVideo
                    };
                    self.join(asset, index, role);
                }
                None if file.class == Class::Photo => {
                    self.add(AssetKind::Photo, &[(index, Role::Primary)]);
                }
                None => {}
            }
        }
    }

    fn videos(&mut self) {
        for (index, file) in self.files.iter().enumerate() {
            if file.class == Class::Video && self.asset_of[index].is_none() {
                self.add(AssetKind::Video, &[(index, Role::Primary)]);
            }
        }
    }

    /// `IMG_1234.AAE`, `IMG_O1234.AAE`, and `IMG_E1234.AAE` join the asset of `IMG_1234`.
    fn aae_sidecars(&mut self) {
        for index in 0..self.files.len() {
            let file = &self.files[index];
            if file.class != Class::Sidecar || !file.name.to_ascii_lowercase().ends_with(".aae") {
                continue;
            }
            let base = IPHONE_EDIT
                .captures(&file.stem())
                .map_or_else(|| file.stem(), |c| format!("img_{}", &c[1]));
            let found = self.find_any(|other| {
                matches!(other.class, Class::Photo)
                    && other.owner == file.owner
                    && other.folder == file.folder
                    && other.stem() == base
            });
            if let Some(asset) = found.and_then(|found| self.asset_of[found]) {
                self.join(asset, index, Role::Sidecar);
            }
        }
    }

    fn takeout_sidecars(&mut self) {
        for index in 0..self.files.len() {
            if let Some(sidecar) = self.files[index].described_by
                && let Some(asset) = self.asset_of[index]
                && self.asset_of[sidecar].is_none()
            {
                self.join(asset, sidecar, Role::Sidecar);
            }
        }
    }

    fn find_unassigned(&self, predicate: impl Fn(&ScannedFile) -> bool) -> Option<usize> {
        self.files
            .iter()
            .enumerate()
            .find(|(index, file)| self.asset_of[*index].is_none() && predicate(file))
            .map(|(index, _)| index)
    }

    fn find_any(&self, predicate: impl Fn(&ScannedFile) -> bool) -> Option<usize> {
        self.files.iter().position(predicate)
    }

    fn add(&mut self, kind: AssetKind, members: &[(usize, Role)]) {
        let asset = self.groupings.len();
        for &(index, _) in members {
            self.asset_of[index] = Some(asset);
        }
        self.groupings.push(Grouping {
            kind,
            members: members.to_vec(),
        });
    }

    fn join(&mut self, asset: usize, index: usize, role: Role) {
        self.asset_of[index] = Some(asset);
        self.groupings[asset].members.push((index, role));
    }
}

/// The stem of the original that `file` is an edit of: `img_1234` for `IMG_E1234`, and `x` for
/// Takeout's `x-edited`.
fn original_stem(file: &ScannedFile) -> Option<String> {
    let stem = file.stem();
    if let Some(captures) = IPHONE_EDIT.captures(&stem)
        && stem.starts_with("img_e")
    {
        return Some(format!("img_{}", &captures[1]));
    }
    stem.strip_suffix("-edited").map(str::to_owned)
}

fn is_motion(file: &ScannedFile) -> bool {
    let name = file.name.to_ascii_lowercase();
    file.meta.motion_photo || name.contains(".mp.") || name.starts_with("mvimg_")
}

/// Whether a still and a video were captured within three seconds, or, when their times cannot
/// be compared, whether the video is short enough to be a Live Photo's.
fn same_moment(still: &ScannedFile, video: &ScannedFile) -> bool {
    match (utc_of(still.resolved), utc_of(video.resolved)) {
        (Some(a), Some(b)) => (a - b).abs() <= LIVE_WINDOW,
        _ => video
            .meta
            .duration_s
            .is_some_and(|seconds| seconds <= LIVE_MAX_SECONDS),
    }
}

fn utc_of(resolved: Option<Resolved>) -> Option<NaiveDateTime> {
    match resolved? {
        Resolved::Local(capture) => capture
            .offset_minutes
            .map(|offset| capture.local - TimeDelta::minutes(i64::from(offset))),
        Resolved::Utc { utc, .. } => Some(utc),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::engine::model::{Capture, CaptureSource, Confidence};
    use crate::engine::tools::exiftool::Meta;

    fn file(name: &str) -> ScannedFile {
        ScannedFile {
            owner: "A".into(),
            path: PathBuf::from(name),
            source: format!("A/{name}"),
            name: name.into(),
            folder: "f".into(),
            class: Class::of(name),
            size: 1,
            sha256: name.into(),
            meta: Meta::default(),
            sidecar: None,
            described_by: None,
            resolved: None,
        }
    }

    fn with_id(mut file: ScannedFile, id: &str) -> ScannedFile {
        file.meta.content_identifier = Some(id.into());
        file
    }

    fn at_utc(mut file: ScannedFile, text: &str) -> ScannedFile {
        let utc = NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").unwrap();
        file.resolved = Some(Resolved::Utc {
            utc,
            source: CaptureSource::QuickTimeUtc,
            confidence: Confidence::Medium,
        });
        file
    }

    fn at_local(mut file: ScannedFile, text: &str, offset: i32) -> ScannedFile {
        let local = NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").unwrap();
        file.resolved = Some(Resolved::Local(Capture {
            local,
            offset_minutes: Some(offset),
            source: CaptureSource::ExifOffset,
            confidence: Confidence::High,
        }));
        file
    }

    fn grouping(kind: AssetKind, members: &[(usize, Role)]) -> Grouping {
        Grouping {
            kind,
            members: members.to_vec(),
        }
    }

    #[test]
    fn files_group_into_assets_by_the_association_rules() {
        let mut json = file("PXL_1.jpg.supplemental-metadata.json");
        json.sidecar = None;
        let mut described = file("PXL_1.jpg");
        described.described_by = Some(9);
        let files = vec![
            with_id(file("IMG_0001.HEIC"), "X"),                        // 0
            with_id(file("IMG_0001_other_name.MOV"), "X"),              // 1
            at_local(file("IMG_0002.HEIC"), "2024-07-12 14:00:00", 60), // 2
            at_utc(file("IMG_0002.MP4"), "2024-07-12 13:00:02"),        // 3
            file("IMG_E0003.HEIC"),                                     // 4
            file("IMG_0003.HEIC"),                                      // 5
            file("IMG_0003.AAE"),                                       // 6
            file("PXL_9.RAW-01.COVER.jpg"),                             // 7
            file("PXL_9.RAW-02.ORIGINAL.dng"),                          // 8
            json,                                                       // 9
            described,                                                  // 10
            file("PXL_2.MP.jpg"),                                       // 11
            file("clip.mp4"),                                           // 12
            file("notes.txt"),                                          // 13
            file("IMG_0004-edited.jpg"),                                // 14
        ];
        assert_eq!(
            associate(&files),
            [
                grouping(AssetKind::RawPair, &[(7, Role::Cover), (8, Role::Raw)]),
                grouping(AssetKind::Live, &[(0, Role::Primary), (1, Role::LiveVideo)]),
                grouping(AssetKind::Live, &[(2, Role::Primary), (3, Role::LiveVideo)]),
                grouping(
                    AssetKind::Photo,
                    &[(5, Role::Primary), (4, Role::Edit), (6, Role::Sidecar)]
                ),
                grouping(AssetKind::Photo, &[(10, Role::Primary), (9, Role::Sidecar)]),
                grouping(AssetKind::Motion, &[(11, Role::Primary)]),
                grouping(AssetKind::Photo, &[(14, Role::Primary)]),
                grouping(AssetKind::Video, &[(12, Role::Primary)]),
            ]
        );
    }

    #[test]
    fn a_same_named_video_far_in_time_is_a_video_of_its_own() {
        let files = vec![
            at_local(file("IMG_1.HEIC"), "2024-07-12 14:00:00", 0),
            at_utc(file("IMG_1.MOV"), "2024-07-12 15:00:00"),
        ];
        assert_eq!(
            associate(&files),
            [
                grouping(AssetKind::Photo, &[(0, Role::Primary)]),
                grouping(AssetKind::Video, &[(1, Role::Primary)]),
            ]
        );
    }
}
