// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Google Takeout's JSON sidecars: their fields, and which media file in the same folder each
//! describes.
//!
//! Takeout names a sidecar `<media name>.supplemental-metadata.json`, or `<media name>.json` in
//! older exports, and truncates the whole name to 51 characters, which can cut the suffix to
//! `.suppl.json` or cut into the media name. A numbered duplicate `IMG_1(1).jpg` gets the counter
//! before `.json`: `IMG_1.jpg.supplemental-metadata(1).json`.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;

const SUFFIX: &str = "supplemental-metadata";

static COUNTER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.*)\((\d+)\)$").expect("the pattern is valid"));

/// The fields of a sidecar that the scan uses.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sidecar {
    pub title: Option<String>,
    /// Seconds since the UTC epoch.
    pub taken: Option<i64>,
    pub gps: Option<(f64, f64)>,
    pub people: Vec<String>,
}

#[derive(Deserialize)]
struct Raw {
    title: Option<String>,
    #[serde(rename = "photoTakenTime")]
    photo_taken_time: Option<Time>,
    #[serde(rename = "geoDataExif")]
    geo_data_exif: Option<Geo>,
    #[serde(rename = "geoData")]
    geo_data: Option<Geo>,
    #[serde(default)]
    people: Vec<Person>,
}

#[derive(Deserialize)]
struct Time {
    timestamp: Option<String>,
}

#[derive(Deserialize)]
struct Geo {
    latitude: Option<f64>,
    longitude: Option<f64>,
}

#[derive(Deserialize)]
struct Person {
    name: Option<String>,
}

/// Parses a sidecar; `None` when the JSON is not a media sidecar, such as an album's
/// `metadata.json`, which has no capture time.
pub fn parse(text: &str) -> Option<Sidecar> {
    let raw: Raw = serde_json::from_str(text).ok()?;
    let taken = raw
        .photo_taken_time
        .and_then(|time| time.timestamp)
        .and_then(|stamp| stamp.parse().ok());
    taken?;
    Some(Sidecar {
        title: raw.title,
        taken,
        gps: position(raw.geo_data_exif.as_ref()).or_else(|| position(raw.geo_data.as_ref())),
        people: raw
            .people
            .into_iter()
            .filter_map(|person| person.name)
            .filter(|name| !name.trim().is_empty())
            .collect(),
    })
}

/// Google writes 0,0 for an unknown position.
fn position(geo: Option<&Geo>) -> Option<(f64, f64)> {
    let geo = geo?;
    let (lat, lon) = (geo.latitude?, geo.longitude?);
    (lat != 0.0 || lon != 0.0).then_some((lat, lon))
}

/// For each sidecar in one folder, the index into `media` of the file it describes, matching by
/// the sidecar's `title` first and then by Takeout's naming rules. Each media file matches at
/// most one sidecar.
pub fn match_in_folder(
    sidecars: &[(String, Option<String>)],
    media: &[String],
) -> Vec<Option<usize>> {
    let mut taken = HashSet::new();
    let by_title: Vec<Option<usize>> = sidecars
        .iter()
        .map(|(name, title)| {
            let key = Key::of_sidecar(name)?;
            let title = title.as_deref()?;
            media.iter().position(|candidate| {
                let candidate = Key::of_media(candidate);
                candidate.counter == key.counter && candidate.name == title
            })
        })
        .collect();
    taken.extend(by_title.iter().flatten().copied());
    sidecars
        .iter()
        .zip(by_title)
        .map(|((name, _), by_title)| {
            by_title.or_else(|| {
                let found = by_name(&Key::of_sidecar(name)?, media, &taken);
                taken.extend(found);
                found
            })
        })
        .collect()
}

/// The unique unmatched media file whose name equals the sidecar's base or, failing that, starts
/// with it.
fn by_name(key: &Key, media: &[String], taken: &HashSet<usize>) -> Option<usize> {
    let candidates: Vec<(usize, Key)> = media
        .iter()
        .enumerate()
        .filter(|(index, _)| !taken.contains(index))
        .map(|(index, name)| (index, Key::of_media(name)))
        .filter(|(_, candidate)| candidate.counter == key.counter)
        .collect();
    if let Some((index, _)) = candidates.iter().find(|(_, c)| c.name == key.name) {
        return Some(*index);
    }
    let with_extension = format!("{}.", key.name);
    unique(&candidates, |name| name.starts_with(&with_extension))
        .or_else(|| unique(&candidates, |name| name.starts_with(&key.name)))
}

fn unique(candidates: &[(usize, Key)], matches: impl Fn(&str) -> bool) -> Option<usize> {
    let mut found = candidates.iter().filter(|(_, c)| matches(&c.name));
    match (found.next(), found.next()) {
        (Some((index, _)), None) => Some(*index),
        _ => None,
    }
}

/// A file name with its duplicate counter removed.
#[derive(Debug, PartialEq)]
struct Key {
    name: String,
    counter: Option<u32>,
}

impl Key {
    /// `IMG_1(2).jpg` is `IMG_1.jpg` with counter 2.
    fn of_media(name: &str) -> Self {
        let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
        match split_counter(stem) {
            Some((stem, counter)) => Self {
                name: join(stem, extension),
                counter: Some(counter),
            },
            None => Self {
                name: name.to_owned(),
                counter: None,
            },
        }
    }

    /// `IMG_1.jpg.supplemental-metadata(2).json` is `IMG_1.jpg` with counter 2, and
    /// `IMG_1.jpg.suppl.json` is `IMG_1.jpg`.
    fn of_sidecar(name: &str) -> Option<Self> {
        let stem = name.strip_suffix(".json")?;
        let (stem, counter) = split_counter(stem).map_or((stem, None), |(s, c)| (s, Some(c)));
        let stem = match stem.rsplit_once('.') {
            Some((base, last)) if !last.is_empty() && SUFFIX.starts_with(last) => base,
            _ => stem,
        };
        (!stem.is_empty()).then(|| Self {
            name: stem.to_owned(),
            counter,
        })
    }
}

fn split_counter(stem: &str) -> Option<(&str, u32)> {
    let captures = COUNTER.captures(stem)?;
    let base = captures.get(1)?.as_str();
    Some((base, captures[2].parse().ok()?))
}

fn join(stem: &str, extension: &str) -> String {
    if extension.is_empty() {
        stem.to_owned()
    } else {
        format!("{stem}.{extension}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sidecar_parses_its_time_position_and_people() {
        let text = r#"{"title":"IMG_1.jpg","photoTakenTime":{"timestamp":"1720793722"},
            "geoData":{"latitude":1.5,"longitude":2.5},
            "geoDataExif":{"latitude":0.0,"longitude":0.0},
            "people":[{"name":"Ana"},{"name":" "}]}"#;
        assert_eq!(
            parse(text),
            Some(Sidecar {
                title: Some("IMG_1.jpg".into()),
                taken: Some(1_720_793_722),
                gps: Some((1.5, 2.5)),
                people: vec!["Ana".into()],
            })
        );
    }

    #[test]
    fn json_without_a_capture_time_is_not_a_sidecar() {
        assert_eq!(parse(r#"{"title":"Trip","description":""}"#), None);
        assert_eq!(parse("not json"), None);
    }

    #[test]
    fn sidecars_match_their_media_by_takeout_naming() {
        let media: Vec<String> = [
            "IMG_1.jpg",
            "IMG_1(1).jpg",
            "IMG_2.HEIC",
            "IMG_2.MP4",
            "PXL_20240712_141522123.MP.jpg",
            "a_very_long_name_that_google_truncated_here.jpg",
        ]
        .map(String::from)
        .to_vec();
        let sidecars: Vec<(String, Option<String>)> = [
            ("IMG_1.jpg.supplemental-metadata.json", None),
            ("IMG_1.jpg.supplemental-metadata(1).json", None),
            ("IMG_2.HEIC.supplemental-metadata.json", None),
            ("PXL_20240712_141522123.MP.jpg.suppl.json", None),
            ("a_very_long_name_that_google_trunc.json", None),
            ("print-subscriptions.json", None),
        ]
        .map(|(name, title): (&str, Option<String>)| (name.to_owned(), title))
        .to_vec();
        assert_eq!(
            match_in_folder(&sidecars, &media),
            [Some(0), Some(1), Some(2), Some(4), Some(5), None]
        );
    }

    #[test]
    fn a_title_wins_over_the_name_and_an_ambiguous_prefix_matches_nothing() {
        let media: Vec<String> = [
            "IMG_10.jpg",
            "IMG_11.jpg",
            "renamed.jpg",
            "IMG_3.jpg",
            "IMG_30.jpg",
        ]
        .map(String::from)
        .to_vec();
        let sidecars = vec![
            ("x.json".to_owned(), Some("renamed.jpg".to_owned())),
            ("IMG_1.json".to_owned(), None),
            ("IMG_3.json".to_owned(), None),
        ];
        assert_eq!(match_in_folder(&sidecars, &media), [Some(2), None, Some(3)]);
    }
}
