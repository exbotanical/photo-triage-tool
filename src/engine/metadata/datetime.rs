// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Date and time text as cameras, `ExifTool`, and filenames write it.

use std::sync::LazyLock;

use chrono::{NaiveDate, NaiveDateTime};
use regex::Regex;

static STAMP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(\d{4})[:\-](\d{2})[:\-](\d{2})[ T](\d{2}):(\d{2}):(\d{2})(?:\.\d+)?\s*(Z|[+\-]\d{2}:?\d{2})?$",
    )
    .expect("the pattern is valid")
});

static OFFSET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(Z|([+\-])(\d{2}):?(\d{2}))$").expect("the pattern is valid"));

static NAME_COMPACT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[^0-9])(\d{4})(\d{2})(\d{2})[_\-](\d{2})(\d{2})(\d{2})")
        .expect("the pattern is valid")
});

static NAME_SPACED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\d{4})-(\d{2})-(\d{2})[ _]at[ _](\d{2})\.(\d{2})\.(\d{2})")
        .expect("the pattern is valid")
});

/// Parses `YYYY:MM:DD HH:MM:SS` or `YYYY-MM-DDTHH:MM:SS`, with optional fractional seconds and an
/// optional offset, into the wall-clock time and the offset in minutes east of UTC.
pub fn parse_stamp(text: &str) -> Option<(NaiveDateTime, Option<i32>)> {
    let captures = STAMP.captures(text.trim())?;
    let numbers: Vec<u32> = (1..=6)
        .map(|index| captures[index].parse().ok())
        .collect::<Option<_>>()?;
    let local = datetime(&numbers)?;
    let offset = match captures.get(7) {
        Some(offset) => Some(parse_offset(offset.as_str())?),
        None => None,
    };
    Some((local, offset))
}

/// Parses `+01:00`, `-0700`, or `Z` into minutes east of UTC.
pub fn parse_offset(text: &str) -> Option<i32> {
    let captures = OFFSET.captures(text.trim())?;
    if &captures[1] == "Z" {
        return Some(0);
    }
    let hours: i32 = captures[3].parse().ok()?;
    let minutes: i32 = captures[4].parse().ok()?;
    if hours > 14 || minutes > 59 {
        return None;
    }
    let sign = if &captures[2] == "-" { -1 } else { 1 };
    Some(sign * (hours * 60 + minutes))
}

/// A capture time in a filename such as `PXL_20240712_141522123.jpg`, `IMG_20240712_141522.jpg`,
/// `Screenshot_20240712-141522.png`, or `Screenshot 2024-07-12 at 14.15.22.png`.
pub fn from_filename(name: &str) -> Option<NaiveDateTime> {
    [&*NAME_COMPACT, &*NAME_SPACED].iter().find_map(|pattern| {
        let captures = pattern.captures(name)?;
        let numbers: Vec<u32> = (1..=6)
            .map(|index| captures[index].parse().ok())
            .collect::<Option<_>>()?;
        datetime(&numbers)
    })
}

/// Formats an offset in minutes as `+HH:MM`.
pub fn format_offset(minutes: i32) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let minutes = minutes.unsigned_abs();
    format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60)
}

fn datetime(numbers: &[u32]) -> Option<NaiveDateTime> {
    let &[year, month, day, hour, minute, second] = numbers else {
        return None;
    };
    if !(1900..=2200).contains(&year) {
        return None;
    }
    NaiveDate::from_ymd_opt(i32::try_from(year).ok()?, month, day)?
        .and_hms_opt(hour, minute, second)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    #[test]
    fn stamps_parse_with_and_without_offsets() {
        let cases = [
            (
                "2024:07:12 14:15:22",
                Some((at("2024-07-12 14:15:22"), None)),
            ),
            (
                "2024:07:12 14:15:22.123",
                Some((at("2024-07-12 14:15:22"), None)),
            ),
            (
                "2024:07:12 14:15:22+01:00",
                Some((at("2024-07-12 14:15:22"), Some(60))),
            ),
            (
                "2024-07-12T14:15:22-0700",
                Some((at("2024-07-12 14:15:22"), Some(-420))),
            ),
            (
                "2024:07:12 14:15:22Z",
                Some((at("2024-07-12 14:15:22"), Some(0))),
            ),
            ("0000:00:00 00:00:00", None),
            ("2024:13:12 14:15:22", None),
            ("2024:07:12", None),
            ("", None),
        ];
        for (text, expected) in cases {
            assert_eq!(parse_stamp(text), expected, "{text}");
        }
    }

    #[test]
    fn offsets_parse_and_format() {
        let cases = [
            ("+01:00", Some(60)),
            ("-0530", Some(-330)),
            ("Z", Some(0)),
            ("+15:00", None),
            ("1", None),
        ];
        for (text, expected) in cases {
            assert_eq!(parse_offset(text), expected, "{text}");
        }
        assert_eq!(format_offset(-330), "-05:30");
        assert_eq!(format_offset(60), "+01:00");
    }

    #[test]
    fn filenames_yield_their_capture_time() {
        let cases = [
            (
                "PXL_20240712_141522123.jpg",
                Some(at("2024-07-12 14:15:22")),
            ),
            ("IMG_20240712_141522.jpg", Some(at("2024-07-12 14:15:22"))),
            (
                "Screenshot_20240712-141522.png",
                Some(at("2024-07-12 14:15:22")),
            ),
            ("20240712_141522.mp4", Some(at("2024-07-12 14:15:22"))),
            (
                "Screenshot 2024-07-12 at 14.15.22.png",
                Some(at("2024-07-12 14:15:22")),
            ),
            ("IMG_1234.HEIC", None),
            ("IMG_20241312_141522.jpg", None),
        ];
        for (name, expected) in cases {
            assert_eq!(from_filename(name), expected, "{name}");
        }
    }
}
