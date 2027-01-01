// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! The configuration file, `photo-triage-tool/config.toml` in the configuration directory.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::engine::error::{Error, Result};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The archive directory; the data directory's `photo-triage-tool` by default.
    #[serde(default)]
    pub root: Option<PathBuf>,
    #[serde(default = "default_listen")]
    pub listen: SocketAddr,
    /// The IANA time zone that dates a capture time stored in UTC when no photo near it in time
    /// carries an offset.
    #[serde(default = "default_time_zone")]
    pub time_zone: String,
    #[serde(default)]
    pub tools: Tools,
    #[serde(default)]
    pub events: Events,
    #[serde(default)]
    pub duds: Duds,
    #[serde(default)]
    pub similar: Similar,
    #[serde(default)]
    pub routing: Routing,
    #[serde(default)]
    pub tags: Tags,
    #[serde(default, rename = "target")]
    pub targets: Vec<Target>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Tools {
    pub exiftool: PathBuf,
    pub ffmpeg: PathBuf,
    pub rclone: PathBuf,
    /// Passed to rclone as `--config` when set.
    pub rclone_config: Option<PathBuf>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Events {
    /// A gap between two captures longer than this starts a new event.
    pub gap_hours: f64,
    /// A cluster of captures becomes a proposed event when it spans at least this many days...
    pub min_days: u32,
    /// ...or holds at least this many assets.
    pub min_assets: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Duds {
    /// Luma values are on a 0–255 scale, measured on a grayscale decode.
    pub black_mean: f64,
    pub black_std: f64,
    pub pocket_mean: f64,
    pub pocket_laplacian: f64,
    pub blurry_laplacian: f64,
    pub short_video_seconds: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Similar {
    /// A gap between two captures of one owner longer than this starts a new candidate chain.
    pub chain_gap_seconds: i64,
    /// The largest pHash Hamming distance at which two assets of one chain are near-duplicates.
    pub near_distance: u32,
    /// The largest pHash distance and capture-time gap at which two assets of different owners
    /// are copies of one another.
    pub copy_distance: u32,
    pub copy_window_seconds: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Routing {
    /// Where the video of a Live Photo goes: with its photo to Amazon, or to the targets.
    pub live_video: LiveVideo,
    /// Whether a copy of each Motion Photo also goes to the targets.
    pub motion_photo_copy: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveVideo {
    Amazon,
    Targets,
}

/// Content tags from the local `SigLIP` model, which the catalog stores and no file receives.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Tags {
    pub enabled: bool,
    /// The model's directory; `photo-triage-tool/models/siglip-base-patch16-224` in the cache directory by
    /// default.
    pub model_dir: Option<PathBuf>,
    /// A label needs at least this probability...
    pub min_probability: f32,
    /// ...and at least this fraction of the image's best label's probability.
    pub relative: f32,
    /// The most labels one asset receives.
    pub per_asset: usize,
    /// The labels to score, in place of the built-in list.
    pub labels: Option<Vec<String>>,
}

impl Default for Tags {
    fn default() -> Self {
        Self {
            enabled: true,
            model_dir: None,
            min_probability: 0.001,
            relative: 0.2,
            per_asset: 5,
            labels: None,
        }
    }
}

/// A destination for videos and for the files Amazon Photos does not store, filled in order.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub name: String,
    pub kind: TargetKind,
    /// The rclone `remote:path` of an `rclone` target.
    #[serde(default)]
    pub remote: Option<String>,
    /// The total bytes the target may store, with an optional IEC suffix such as `4.5G`.
    pub budget: String,
    /// The largest file the target accepts; no limit when unset.
    #[serde(default)]
    pub max_file: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    /// Staged with the photos for the browser upload to Amazon Photos; accepts videos only.
    Amazon,
    /// Copied with rclone; accepts every file class.
    Rclone,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            exiftool: "exiftool".into(),
            ffmpeg: "ffmpeg".into(),
            rclone: "rclone".into(),
            rclone_config: None,
        }
    }
}

impl Default for Events {
    fn default() -> Self {
        Self {
            gap_hours: 8.0,
            min_days: 2,
            min_assets: 30,
        }
    }
}

impl Default for Duds {
    fn default() -> Self {
        Self {
            black_mean: 16.0,
            black_std: 10.0,
            pocket_mean: 40.0,
            pocket_laplacian: 20.0,
            blurry_laplacian: 60.0,
            short_video_seconds: 1.5,
        }
    }
}

impl Default for Similar {
    fn default() -> Self {
        Self {
            chain_gap_seconds: 30,
            near_distance: 10,
            copy_distance: 4,
            copy_window_seconds: 2,
        }
    }
}

impl Default for Routing {
    fn default() -> Self {
        Self {
            live_video: LiveVideo::Targets,
            motion_photo_copy: true,
        }
    }
}

fn default_listen() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], 8341))
}

fn default_time_zone() -> String {
    "UTC".into()
}

/// The file `photo-triage-tool init` writes, with the Amazon video allowance as the only target.
pub const TEMPLATE: &str = r#"# The IANA time zone that dates a video or a Takeout item stored in UTC when no photo
# taken near it carries an offset.
time_zone = "UTC"

[tools]
exiftool = "exiftool"
ffmpeg = "ffmpeg"
rclone = "rclone"

# Destinations for videos and for files Amazon Photos does not store, filled in order,
# oldest capture first. An `amazon` target is staged with the photos for the browser upload.
# Content tags from the local tagging model, which the install script downloads. They stay in the
# catalog; `photo-triage-tool find <tag>` searches them.
[tags]
enabled = true

[[target]]
name = "amazon"
kind = "amazon"
budget = "4.5G"
max_file = "2G"

# [[target]]
# name = "drive"
# kind = "rclone"
# remote = "drive:media-archive"
# budget = "12G"
"#;

impl Config {
    /// Reads and validates the file at `path`.
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).map_err(|source| Error::Read {
            path: path.to_owned(),
            source,
        })?;
        Self::parse(&text, path)
    }

    pub fn parse(text: &str, path: &Path) -> Result<Self> {
        let config: Self = toml::from_str(text).map_err(|source| Error::ConfigParse {
            path: path.to_owned(),
            source,
        })?;
        config.validate()?;
        Ok(config)
    }

    pub fn tz(&self) -> chrono_tz::Tz {
        self.time_zone.parse().unwrap_or(chrono_tz::UTC)
    }

    fn validate(&self) -> Result<()> {
        if self.time_zone.parse::<chrono_tz::Tz>().is_err() {
            return Err(Error::Config(format!(
                "time_zone {} is not an IANA time zone",
                self.time_zone
            )));
        }
        for target in &self.targets {
            target.validate()?;
        }
        Ok(())
    }
}

impl Target {
    pub fn budget_bytes(&self) -> u64 {
        parse_size(&self.budget).unwrap_or(0)
    }

    pub fn max_file_bytes(&self) -> Option<u64> {
        self.max_file.as_deref().and_then(parse_size)
    }

    fn validate(&self) -> Result<()> {
        let valid_name = !self.name.is_empty()
            && self
                .name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !valid_name {
            return Err(Error::Config(format!(
                "the target name {:?} must be letters, digits, - or _",
                self.name
            )));
        }
        if parse_size(&self.budget).is_none() {
            return Err(Error::Config(format!(
                "the budget {} of {} is not a size",
                self.budget, self.name
            )));
        }
        if self
            .max_file
            .as_deref()
            .is_some_and(|s| parse_size(s).is_none())
        {
            return Err(Error::Config(format!(
                "the max_file of {} is not a size",
                self.name
            )));
        }
        if self.kind == TargetKind::Rclone && self.remote.is_none() {
            return Err(Error::Config(format!(
                "the rclone target {} needs a remote",
                self.name
            )));
        }
        Ok(())
    }
}

/// Parses a byte count with an optional IEC suffix (`K`, `M`, `G`, `T`, powers of 1024).
pub fn parse_size(text: &str) -> Option<u64> {
    let text = text.trim();
    let (number, multiplier) = match text.chars().last()?.to_ascii_uppercase() {
        'K' => (&text[..text.len() - 1], 1u64 << 10),
        'M' => (&text[..text.len() - 1], 1 << 20),
        'G' => (&text[..text.len() - 1], 1 << 30),
        'T' => (&text[..text.len() - 1], 1 << 40),
        _ => (text, 1),
    };
    let (whole, fraction) = number.trim().split_once('.').unwrap_or((number.trim(), ""));
    if whole.is_empty() || !is_digits(whole) || !is_digits(fraction) || fraction.len() > 9 {
        return None;
    }
    let whole: u64 = whole.parse().ok()?;
    let scale = 10u64.pow(u32::try_from(fraction.len()).ok()?);
    let fraction: u64 = if fraction.is_empty() {
        0
    } else {
        fraction.parse().ok()?
    };
    whole
        .checked_mul(multiplier)?
        .checked_add(fraction.checked_mul(multiplier)? / scale)
}

fn is_digits(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_parse_with_iec_suffixes() {
        let cases = [
            ("0", Some(0)),
            ("512", Some(512)),
            ("1K", Some(1024)),
            ("4.5G", Some(4_831_838_208)),
            ("2g", Some(2_147_483_648)),
            ("1T", Some(1_099_511_627_776)),
            ("", None),
            ("G", None),
            ("-1G", None),
            ("1.5X", None),
        ];
        for (text, expected) in cases {
            assert_eq!(parse_size(text), expected, "{text}");
        }
    }

    #[test]
    fn the_template_parses_with_one_amazon_target() {
        let config = Config::parse(TEMPLATE, Path::new("config.toml")).unwrap();
        assert_eq!(config.targets.len(), 1);
        assert_eq!(config.targets[0].kind, TargetKind::Amazon);
        assert_eq!(config.listen, default_listen());
    }

    #[test]
    fn invalid_configurations_are_rejected() {
        let cases = [
            "time_zone = \"Mars/Olympus\"",
            "[[target]]\nname = \"a b\"\nkind = \"amazon\"\nbudget = \"1G\"",
            "[[target]]\nname = \"a\"\nkind = \"amazon\"\nbudget = \"lots\"",
            "[[target]]\nname = \"a\"\nkind = \"rclone\"\nbudget = \"1G\"",
            "[[target]]\nname = \"a\"\nkind = \"amazon\"\nbudget = \"1G\"\nmax_file = \"x\"",
            "unknown = 1",
        ];
        for text in cases {
            assert!(Config::parse(text, Path::new("c.toml")).is_err(), "{text}");
        }
    }
}
