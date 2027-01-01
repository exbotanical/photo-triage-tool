// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

use std::path::PathBuf;

use crate::engine::metadata::capture::Resolved;
use crate::engine::metadata::takeout::Sidecar;
use crate::engine::tools::exiftool::Meta;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Photo,
    Video,
    Sidecar,
    Other,
}

const PHOTO: &[&str] = &[
    "jpg", "jpeg", "jxl", "bmp", "png", "gif", "tif", "tiff", "avif", "heif", "heic", "jp2",
    "webp", "dng", "nef", "cr2", "cr3", "arw", "crw", "orf", "erf", "mrw", "kdc",
];
const VIDEO: &[&str] = &[
    "mp4", "mov", "m4v", "3gp", "3g2", "avi", "mts", "m2ts", "mpg", "mpeg", "asf", "wmv", "flv",
    "ogg", "ogv", "mkv", "webm",
];
const SIDECAR: &[&str] = &["json", "aae"];

impl Class {
    pub fn of(name: &str) -> Self {
        let extension = extension(name);
        if PHOTO.contains(&extension.as_str()) {
            Self::Photo
        } else if VIDEO.contains(&extension.as_str()) {
            Self::Video
        } else if SIDECAR.contains(&extension.as_str()) {
            Self::Sidecar
        } else {
            Self::Other
        }
    }
}

/// The lowercase extension of a file name, without the dot.
pub fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default()
}

/// The lowercase name without its last extension.
pub fn stem(name: &str) -> String {
    name.rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_ascii_lowercase()
}

/// One file of a scan, with what the scan learned about it.
#[derive(Debug, Clone)]
pub struct ScannedFile {
    pub owner: String,
    pub path: PathBuf,
    pub source: String,
    pub name: String,
    /// The folder the file came from, relative to its owner, which groups Takeout's files.
    pub folder: String,
    pub class: Class,
    pub size: u64,
    pub sha256: String,
    pub meta: Meta,
    /// A Takeout sidecar's own fields, for a sidecar file.
    pub sidecar: Option<Sidecar>,
    /// The index of the Takeout sidecar that describes this media file.
    pub described_by: Option<usize>,
    pub resolved: Option<Resolved>,
}

impl ScannedFile {
    pub fn stem(&self) -> String {
        stem(&self.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_classed_by_extension() {
        let cases = [
            ("IMG_1.HEIC", Class::Photo),
            ("a.MP.jpg", Class::Photo),
            ("x.DNG", Class::Photo),
            ("v.MOV", Class::Video),
            ("v.mp4", Class::Video),
            ("IMG_1.AAE", Class::Sidecar),
            ("a.jpg.supplemental-metadata.json", Class::Sidecar),
            ("notes.txt", Class::Other),
            ("noextension", Class::Other),
        ];
        for (name, expected) in cases {
            assert_eq!(Class::of(name), expected, "{name}");
        }
    }
}
