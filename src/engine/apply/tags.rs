// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Writes tags, and a capture time or position known only from a Takeout sidecar, into each
//! filed media file, and keeps a write only when the image or video data is unchanged.

use std::path::{Path, PathBuf};

use chrono::{NaiveDateTime, TimeDelta};

use crate::engine::apply::jpeg;
use crate::engine::error::{Error, Result};
use crate::engine::intake::hash::{sha256_bytes, sha256_file};
use crate::engine::metadata::datetime::format_offset;
use crate::engine::organize::file::{Class, extension};
use crate::engine::tools::exiftool::Exiftool;

/// What to write into one file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub tags: Vec<String>,
    /// The local capture time and its offset, for a file whose time came from a sidecar.
    pub capture: Option<(NaiveDateTime, i32)>,
    /// A position that came from a sidecar.
    pub gps: Option<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The file was rewritten; its new SHA-256.
    Written(String),
    /// The plan has nothing to write.
    Unchanged,
    /// `ExifTool` cannot verify this format, or the write would have changed image data; the file
    /// is unchanged and its tags stay in the catalog only.
    Skipped,
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.tags.is_empty() && self.capture.is_none() && self.gps.is_none()
    }

    /// `ExifTool` assignments; removing each tag before adding it keeps a tag from repeating.
    pub fn assignments(&self, class: Class) -> Vec<String> {
        let mut assignments = Vec::new();
        for tag in &self.tags {
            assignments.push(format!("-XMP-dc:Subject-={tag}"));
            assignments.push(format!("-XMP-dc:Subject+={tag}"));
        }
        if let Some((local, offset)) = self.capture {
            if class == Class::Video {
                let utc = local - TimeDelta::minutes(i64::from(offset));
                assignments.push(format!(
                    "-QuickTime:CreateDate={}",
                    utc.format("%Y:%m:%d %H:%M:%S")
                ));
            } else {
                assignments.push(format!(
                    "-EXIF:DateTimeOriginal={}",
                    local.format("%Y:%m:%d %H:%M:%S")
                ));
                assignments.push(format!(
                    "-EXIF:OffsetTimeOriginal={}",
                    format_offset(offset)
                ));
            }
        }
        if let (Some((lat, lon)), Class::Photo) = (self.gps, class) {
            assignments.push(format!("-EXIF:GPSLatitude={}", lat.abs()));
            assignments.push(format!(
                "-EXIF:GPSLatitudeRef={}",
                if lat < 0.0 { 'S' } else { 'N' }
            ));
            assignments.push(format!("-EXIF:GPSLongitude={}", lon.abs()));
            assignments.push(format!(
                "-EXIF:GPSLongitudeRef={}",
                if lon < 0.0 { 'W' } else { 'E' }
            ));
        }
        assignments
    }
}

/// Writes `plan` into `path` through a temporary copy that replaces the file only when `ExifTool`'s
/// hash of the image data, and for a JPEG the bytes after the image, match before and after.
pub fn write(exiftool: &mut Exiftool, path: &Path, plan: &Plan) -> Result<Outcome> {
    let class = Class::of(&path.to_string_lossy());
    if plan.is_empty() {
        return Ok(Outcome::Unchanged);
    }
    let Some(before) = exiftool.image_data_hash(path)? else {
        return Ok(Outcome::Skipped);
    };
    let temporary = temporary_path(path);
    let _ = std::fs::remove_file(&temporary);
    if exiftool
        .write_copy(path, &temporary, &plan.assignments(class))
        .is_err()
    {
        let _ = std::fs::remove_file(&temporary);
        return Ok(Outcome::Skipped);
    }
    let after = exiftool.image_data_hash(&temporary)?;
    if after.as_deref() != Some(before.as_str()) || trailer_hash(path)? != trailer_hash(&temporary)?
    {
        let _ = std::fs::remove_file(&temporary);
        return Ok(Outcome::Skipped);
    }
    std::fs::rename(&temporary, path).map_err(|source| Error::Move {
        from: temporary.clone(),
        to: path.to_owned(),
        source,
    })?;
    Ok(Outcome::Written(sha256_file(path)?))
}

/// `.<name>.photo-triage-tool.<extension>` beside the file, keeping the extension that `ExifTool` reads the
/// format from.
fn temporary_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!(".{name}.photo-triage-tool.{}", extension(&name)))
}

fn trailer_hash(path: &Path) -> Result<Option<String>> {
    let extension = extension(&path.to_string_lossy());
    if !matches!(extension.as_str(), "jpg" | "jpeg") {
        return Ok(None);
    }
    let bytes = std::fs::read(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })?;
    Ok(jpeg::trailer(&bytes).map(sha256_bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assignments_add_each_tag_once_and_fill_sidecar_facts_by_format() {
        let at = NaiveDateTime::parse_from_str("2024-07-12 14:15:22", "%Y-%m-%d %H:%M:%S").unwrap();
        let plan = Plan {
            tags: vec!["Lisbon".into()],
            capture: Some((at, 60)),
            gps: Some((-1.5, -2.5)),
        };
        assert_eq!(
            plan.assignments(Class::Photo),
            [
                "-XMP-dc:Subject-=Lisbon",
                "-XMP-dc:Subject+=Lisbon",
                "-EXIF:DateTimeOriginal=2024:07:12 14:15:22",
                "-EXIF:OffsetTimeOriginal=+01:00",
                "-EXIF:GPSLatitude=1.5",
                "-EXIF:GPSLatitudeRef=S",
                "-EXIF:GPSLongitude=2.5",
                "-EXIF:GPSLongitudeRef=W",
            ]
        );
        assert_eq!(
            plan.assignments(Class::Video),
            [
                "-XMP-dc:Subject-=Lisbon",
                "-XMP-dc:Subject+=Lisbon",
                "-QuickTime:CreateDate=2024:07:12 13:15:22"
            ]
        );
    }

    #[test]
    fn the_temporary_copy_keeps_the_extension() {
        assert_eq!(
            temporary_path(Path::new("/a/x.MP.jpg")),
            PathBuf::from("/a/.x.MP.jpg.photo-triage-tool.jpg")
        );
    }
}
