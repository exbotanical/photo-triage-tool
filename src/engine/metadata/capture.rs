// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Which source dates a file, in this order: EXIF `DateTimeOriginal` with and without its offset,
//! `QuickTime` `CreationDate`, `QuickTime` `CreateDate` (UTC), the Takeout sidecar's
//! `photoTakenTime` (UTC), a capture time in the filename, and the modification time.

use chrono::{DateTime, NaiveDateTime, TimeDelta};
use chrono_tz::Tz;

use crate::engine::metadata::datetime::{from_filename, parse_offset, parse_stamp};
use crate::engine::metadata::takeout::Sidecar;
use crate::engine::model::{Capture, CaptureSource, Confidence};
use crate::engine::tools::exiftool::Meta;

/// How far in time a photo with a known offset may be from a UTC-stored capture whose offset it
/// supplies.
const NEIGHBOR_WINDOW: TimeDelta = TimeDelta::days(3);

/// A capture time before its UTC-stored sources are converted to local time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Resolved {
    Local(Capture),
    Utc {
        utc: NaiveDateTime,
        source: CaptureSource,
        confidence: Confidence,
    },
}

pub struct Inputs<'a> {
    pub meta: &'a Meta,
    pub sidecar: Option<&'a Sidecar>,
    pub name: &'a str,
    /// The file's modification time as a UTC instant.
    pub mtime: Option<NaiveDateTime>,
}

pub fn resolve(inputs: &Inputs) -> Option<Resolved> {
    let meta = inputs.meta;
    if let Some((local, offset)) = meta.date_time_original.as_deref().and_then(parse_stamp) {
        let offset = offset.or_else(|| meta.offset_time_original.as_deref().and_then(parse_offset));
        let (source, confidence) = match (offset, meta.gps) {
            (Some(_), _) => (CaptureSource::ExifOffset, Confidence::High),
            (None, Some(_)) => (CaptureSource::Exif, Confidence::High),
            (None, None) => (CaptureSource::Exif, Confidence::Medium),
        };
        return Some(local_capture(local, offset, source, confidence));
    }
    if let Some((local, offset)) = meta
        .quicktime_creation_date
        .as_deref()
        .and_then(parse_stamp)
    {
        let confidence = if offset.is_some() {
            Confidence::High
        } else {
            Confidence::Medium
        };
        return Some(local_capture(
            local,
            offset,
            CaptureSource::QuickTimeCreation,
            confidence,
        ));
    }
    if let Some((utc, _)) = meta.quicktime_create_date.as_deref().and_then(parse_stamp) {
        return Some(utc_capture(
            utc,
            CaptureSource::QuickTimeUtc,
            Confidence::Medium,
        ));
    }
    if let Some(utc) = inputs
        .sidecar
        .and_then(|sidecar| sidecar.taken)
        .and_then(|seconds| DateTime::from_timestamp(seconds, 0))
    {
        return Some(utc_capture(
            utc.naive_utc(),
            CaptureSource::Takeout,
            Confidence::Medium,
        ));
    }
    if let Some(local) = from_filename(inputs.name) {
        return Some(local_capture(
            local,
            None,
            CaptureSource::Filename,
            Confidence::Low,
        ));
    }
    inputs
        .mtime
        .map(|utc| utc_capture(utc, CaptureSource::Mtime, Confidence::Low))
}

/// A known UTC instant and offset of one owner's capture, which dates that owner's UTC-stored
/// captures near it in time.
#[derive(Debug, Clone, Copy)]
pub struct Anchor {
    pub utc: NaiveDateTime,
    pub offset_minutes: i32,
}

impl Resolved {
    pub fn anchor(&self) -> Option<Anchor> {
        match self {
            Self::Local(capture) => capture.offset_minutes.map(|offset| Anchor {
                utc: capture.local - TimeDelta::minutes(i64::from(offset)),
                offset_minutes: offset,
            }),
            Self::Utc { .. } => None,
        }
    }

    /// The local capture, taking a UTC-stored time's offset from the nearest anchor within three
    /// days, or else from `zone`.
    pub fn localize(self, anchors: &[Anchor], zone: Tz) -> Capture {
        match self {
            Self::Local(capture) => capture,
            Self::Utc {
                utc,
                source,
                confidence,
            } => {
                let offset = nearest(anchors, utc).unwrap_or_else(|| zone_offset(zone, utc));
                Capture {
                    local: utc + TimeDelta::minutes(i64::from(offset)),
                    offset_minutes: Some(offset),
                    source,
                    confidence,
                }
            }
        }
    }
}

fn nearest(anchors: &[Anchor], utc: NaiveDateTime) -> Option<i32> {
    anchors
        .iter()
        .map(|anchor| ((anchor.utc - utc).abs(), anchor.offset_minutes))
        .filter(|(gap, _)| *gap <= NEIGHBOR_WINDOW)
        .min_by_key(|(gap, _)| *gap)
        .map(|(_, offset)| offset)
}

fn zone_offset(zone: Tz, utc: NaiveDateTime) -> i32 {
    use chrono::Offset;
    use chrono::TimeZone;
    zone.offset_from_utc_datetime(&utc).fix().local_minus_utc() / 60
}

fn local_capture(
    local: NaiveDateTime,
    offset_minutes: Option<i32>,
    source: CaptureSource,
    confidence: Confidence,
) -> Resolved {
    Resolved::Local(Capture {
        local,
        offset_minutes,
        source,
        confidence,
    })
}

fn utc_capture(utc: NaiveDateTime, source: CaptureSource, confidence: Confidence) -> Resolved {
    Resolved::Utc {
        utc,
        source,
        confidence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    fn resolve_with(meta: &Meta, sidecar: Option<&Sidecar>, name: &str) -> Option<Resolved> {
        resolve(&Inputs {
            meta,
            sidecar,
            name,
            mtime: Some(at("2030-01-01 00:00:00")),
        })
    }

    fn meta(
        dto: Option<&str>,
        offset: Option<&str>,
        creation: Option<&str>,
        create: Option<&str>,
    ) -> Meta {
        Meta {
            date_time_original: dto.map(Into::into),
            offset_time_original: offset.map(Into::into),
            quicktime_creation_date: creation.map(Into::into),
            quicktime_create_date: create.map(Into::into),
            ..Meta::default()
        }
    }

    #[test]
    fn embedded_times_win_in_their_order() {
        let stamp = Some("2024:07:12 14:15:22");
        let exif = meta(stamp, Some("+01:00"), None, Some("2020:01:01 00:00:00"));
        let gps_only = Meta {
            gps: Some((1.0, 2.0)),
            ..meta(stamp, None, None, None)
        };
        let quicktime = meta(
            None,
            None,
            Some("2024:07:12 14:15:22-07:00"),
            Some("2024:07:12 21:15:22"),
        );
        let utc_video = meta(None, None, None, Some("2024:07:12 21:15:22"));
        let wall = at("2024-07-12 14:15:22");
        let cases = [
            (
                exif,
                local(wall, Some(60), CaptureSource::ExifOffset, Confidence::High),
            ),
            (
                gps_only,
                local(wall, None, CaptureSource::Exif, Confidence::High),
            ),
            (
                quicktime,
                local(
                    wall,
                    Some(-420),
                    CaptureSource::QuickTimeCreation,
                    Confidence::High,
                ),
            ),
            (
                utc_video,
                utc_capture(
                    at("2024-07-12 21:15:22"),
                    CaptureSource::QuickTimeUtc,
                    Confidence::Medium,
                ),
            ),
        ];
        for (meta, expected) in cases {
            assert_eq!(resolve_with(&meta, None, "x.jpg"), Some(expected));
        }
    }

    #[test]
    fn a_sidecar_then_the_filename_then_the_modification_time_date_the_rest() {
        let sidecar = Sidecar {
            taken: Some(1_720_793_722),
            ..Sidecar::default()
        };
        let none = Meta::default();
        assert_eq!(
            resolve_with(&none, Some(&sidecar), "IMG_1.jpg"),
            Some(utc_capture(
                at("2024-07-12 14:15:22"),
                CaptureSource::Takeout,
                Confidence::Medium
            ))
        );
        assert_eq!(
            resolve_with(&none, None, "IMG_20240712_141522.jpg"),
            Some(local(
                at("2024-07-12 14:15:22"),
                None,
                CaptureSource::Filename,
                Confidence::Low
            ))
        );
        assert_eq!(
            resolve_with(&none, None, "IMG_1.jpg"),
            Some(utc_capture(
                at("2030-01-01 00:00:00"),
                CaptureSource::Mtime,
                Confidence::Low
            ))
        );
    }

    fn local(
        at: NaiveDateTime,
        offset: Option<i32>,
        source: CaptureSource,
        confidence: Confidence,
    ) -> Resolved {
        local_capture(at, offset, source, confidence)
    }

    #[test]
    fn a_utc_time_takes_the_nearest_anchor_offset_within_three_days_or_the_zone() {
        let anchors = [
            Anchor {
                utc: at("2024-07-10 12:00:00"),
                offset_minutes: 60,
            },
            Anchor {
                utc: at("2024-07-12 20:00:00"),
                offset_minutes: -420,
            },
        ];
        let utc = utc_capture(
            at("2024-07-12 21:00:00"),
            CaptureSource::QuickTimeUtc,
            Confidence::Medium,
        );
        assert_eq!(
            utc.localize(&anchors, chrono_tz::UTC).local,
            at("2024-07-12 14:00:00")
        );

        let far = utc_capture(
            at("2024-08-01 21:00:00"),
            CaptureSource::Takeout,
            Confidence::Medium,
        );
        let capture = far.localize(&anchors, chrono_tz::America::Los_Angeles);
        assert_eq!(
            (capture.local, capture.offset_minutes),
            (at("2024-08-01 14:00:00"), Some(-420))
        );
    }

    #[test]
    fn only_a_capture_with_an_offset_anchors_others() {
        let with = local(
            at("2024-07-12 14:00:00"),
            Some(60),
            CaptureSource::ExifOffset,
            Confidence::High,
        );
        let without = local(
            at("2024-07-12 14:00:00"),
            None,
            CaptureSource::Exif,
            Confidence::Medium,
        );
        assert_eq!(
            with.anchor().map(|a| a.utc),
            Some(at("2024-07-12 13:00:00"))
        );
        assert!(without.anchor().is_none());
    }
}
