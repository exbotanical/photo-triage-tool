// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Library folder and file names. Names follow the union of exFAT's and Amazon Photos' rules:
//! no `\ / : * ? " < > |` or control characters, no `$$`, no trailing space or period, and at
//! most 254 characters.

use chrono::{NaiveDate, NaiveDateTime};

const MAX_NAME: usize = 254;

/// `YYYYMMDD-HHMMSS_<owner>_<original name>`, truncating the original name's stem to fit.
pub fn file_name(capture: NaiveDateTime, owner: &str, original: &str) -> String {
    let prefix = format!("{}_{owner}_", capture.format("%Y%m%d-%H%M%S"));
    let original = sanitize(original);
    let room = MAX_NAME.saturating_sub(prefix.chars().count());
    format!("{prefix}{}", truncate_keeping_extension(&original, room))
}

/// `YYYY/YYYY-MM-DD_<Name>` for an event, `YYYY/YYYY-MM-DD` for a day, `undated` otherwise.
pub fn folder(day: Option<NaiveDate>, event_name: &str) -> String {
    let Some(day) = day else {
        return "undated".into();
    };
    let name = sanitize(&event_name.split_whitespace().collect::<Vec<_>>().join("-"));
    let year = day.format("%Y");
    let date = day.format("%Y-%m-%d").to_string();
    if name.is_empty() {
        format!("{year}/{date}")
    } else {
        let component: String = format!("{date}_{name}").chars().take(MAX_NAME).collect();
        format!("{year}/{component}")
    }
}

/// Replaces each forbidden character with `_`, `$$` with `__`, and a trailing space or period
/// with `_`.
pub fn sanitize(name: &str) -> String {
    let mut clean: String = name
        .chars()
        .map(|c| {
            if c.is_control() || r#"\/:*?"<>|"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect::<String>()
        .replace("$$", "__");
    if clean.ends_with([' ', '.']) {
        clean.pop();
        clean.push('_');
    }
    clean
}

/// Appends `-2`, `-3`, ... to the stem until `taken` rejects the name no longer.
pub fn unique(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_owned();
    }
    let (stem, extension) = split_extension(name);
    (2..=u32::MAX)
        .map(|n| format!("{stem}-{n}{extension}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| name.to_owned())
}

fn truncate_keeping_extension(name: &str, limit: usize) -> String {
    if name.chars().count() <= limit {
        return name.to_owned();
    }
    let (stem, extension) = split_extension(name);
    let keep = limit.saturating_sub(extension.chars().count());
    format!("{}{extension}", stem.chars().take(keep).collect::<String>())
}

/// The name before the first extension and the extensions with their dot, so that
/// `a.MP.jpg` keeps `.MP.jpg`.
fn split_extension(name: &str) -> (&str, &str) {
    match name.find('.') {
        Some(0) | None => (name, ""),
        Some(dot) => name.split_at(dot),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    #[test]
    fn names_carry_the_capture_time_and_owner_and_obey_the_character_rules() {
        let cases = [
            ("IMG_4410.HEIC", "20240720-091003_B_IMG_4410.HEIC"),
            ("PXL_1.MP.jpg", "20240720-091003_B_PXL_1.MP.jpg"),
            ("a:b?c$$d.jpg", "20240720-091003_B_a_b_c__d.jpg"),
            ("ends with dot.", "20240720-091003_B_ends with dot_"),
        ];
        for (original, expected) in cases {
            assert_eq!(
                file_name(at("2024-07-20 09:10:03"), "B", original),
                expected
            );
        }
        let long = format!("{}.jpg", "x".repeat(400));
        let name = file_name(at("2024-07-20 09:10:03"), "B", &long);
        assert_eq!(name.chars().count(), 254);
        assert!(name.ends_with("x.jpg"));
    }

    #[test]
    fn folders_are_by_event_by_day_or_undated() {
        let day = NaiveDate::from_ymd_opt(2024, 7, 12);
        let cases = [
            (day, "Lisbon trip", "2024/2024-07-12_Lisbon-trip"),
            (day, "  ", "2024/2024-07-12"),
            (day, "a/b", "2024/2024-07-12_a_b"),
            (None, "Lisbon", "undated"),
        ];
        for (day, name, expected) in cases {
            assert_eq!(folder(day, name), expected, "{name}");
        }
    }

    #[test]
    fn a_taken_name_gets_a_counter_before_its_extensions() {
        let taken = ["a.MP.jpg", "a-2.MP.jpg"];
        assert_eq!(unique("a.MP.jpg", |n| taken.contains(&n)), "a-3.MP.jpg");
        assert_eq!(unique("b.jpg", |n| taken.contains(&n)), "b.jpg");
    }
}
