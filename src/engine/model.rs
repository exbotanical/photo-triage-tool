// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! The kinds and states the catalog stores as text.

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

macro_rules! text_enum {
    ($name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),+ }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }

            pub fn parse(text: &str) -> Option<Self> {
                match text { $($text => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}

text_enum!(AssetKind {
    Photo => "photo",
    Video => "video",
    Live => "live",
    Motion => "motion",
    RawPair => "raw_pair",
});

text_enum!(Role {
    Primary => "primary",
    LiveVideo => "live_video",
    Edit => "edit",
    Sidecar => "sidecar",
    Raw => "raw",
    Cover => "cover",
});

text_enum!(Confidence {
    High => "high",
    Medium => "medium",
    Low => "low",
});

text_enum!(Decision {
    Keep => "keep",
    Quarantine => "quarantine",
});

text_enum!(Flag {
    Black => "black",
    Pocket => "pocket",
    Blurry => "blurry",
    ShortVideo => "short_video",
    Screenshot => "screenshot",
});

text_enum!(TagSource {
    Manual => "manual",
    GooglePeople => "google_people",
    Ml => "ml",
});

text_enum!(GroupKind {
    Near => "near",
    Copy => "copy",
});

text_enum!(CaptureSource {
    ExifOffset => "exif_offset",
    Exif => "exif",
    QuickTimeCreation => "quicktime_creation",
    QuickTimeUtc => "quicktime_utc",
    Takeout => "takeout",
    Filename => "filename",
    Mtime => "mtime",
});

text_enum!(GpsSource {
    File => "file",
    Takeout => "takeout",
});

impl Flag {
    /// Whether the flag proposes quarantine and asks for review; a screenshot is only reported.
    pub fn is_dud(self) -> bool {
        self != Self::Screenshot
    }
}

impl Role {
    /// Whether the file is media the tag writer may write into, as opposed to a sidecar.
    pub fn is_media(self) -> bool {
        self != Self::Sidecar
    }
}

/// When an asset was captured, as local wall-clock time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Capture {
    pub local: NaiveDateTime,
    /// Minutes east of UTC, when a source states it.
    pub offset_minutes: Option<i32>,
    pub source: CaptureSource,
    pub confidence: Confidence,
}

impl Capture {
    /// Whether the asset is filed by date; a modification time files it under `undated/`.
    pub fn is_dated(&self) -> bool {
        self.source != CaptureSource::Mtime
    }
}
