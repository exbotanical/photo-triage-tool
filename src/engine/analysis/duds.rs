// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Flags for black frames, pocket shots, blurred images, very short videos, and screenshots.

use crate::engine::analysis::Metrics;
use crate::engine::config::Duds;
use crate::engine::model::{AssetKind, Flag};

pub struct Subject<'a> {
    pub kind: AssetKind,
    pub metrics: Option<Metrics>,
    pub duration_s: Option<f64>,
    pub name: &'a str,
    pub software: Option<&'a str>,
}

/// The asset's flags. An image gets at most one of black, pocket, and blurry, the most specific;
/// a video's first frame is not judged, because it is often dark.
pub fn flags(subject: &Subject, thresholds: &Duds) -> Vec<Flag> {
    let mut flags = Vec::new();
    if subject.kind == AssetKind::Video {
        if subject
            .duration_s
            .is_some_and(|seconds| seconds < thresholds.short_video_seconds)
        {
            flags.push(Flag::ShortVideo);
        }
    } else if let Some(metrics) = subject.metrics {
        flags.extend(image_flag(metrics, thresholds));
    }
    if is_screenshot(subject) {
        flags.push(Flag::Screenshot);
    }
    flags
}

fn image_flag(metrics: Metrics, thresholds: &Duds) -> Option<Flag> {
    if metrics.mean_luma < thresholds.black_mean && metrics.std_luma < thresholds.black_std {
        Some(Flag::Black)
    } else if metrics.mean_luma < thresholds.pocket_mean
        && metrics.laplacian < thresholds.pocket_laplacian
    {
        Some(Flag::Pocket)
    } else if metrics.laplacian < thresholds.blurry_laplacian {
        Some(Flag::Blurry)
    } else {
        None
    }
}

fn is_screenshot(subject: &Subject) -> bool {
    let mentions = |text: &str| text.to_ascii_lowercase().contains("screenshot");
    mentions(subject.name) || subject.software.is_some_and(mentions)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo(mean_luma: f64, std_luma: f64, laplacian: f64) -> Subject<'static> {
        Subject {
            kind: AssetKind::Photo,
            metrics: Some(Metrics {
                mean_luma,
                std_luma,
                laplacian,
            }),
            duration_s: None,
            name: "IMG_1.jpg",
            software: None,
        }
    }

    #[test]
    fn images_and_videos_get_the_flags_their_measures_call_for() {
        let video = |seconds: f64| Subject {
            kind: AssetKind::Video,
            metrics: Some(Metrics {
                mean_luma: 0.0,
                std_luma: 0.0,
                laplacian: 0.0,
            }),
            duration_s: Some(seconds),
            name: "v.mp4",
            software: None,
        };
        let screenshot = Subject {
            name: "Screenshot_20240101-101010.png",
            ..photo(120.0, 60.0, 500.0)
        };
        let by_software = Subject {
            software: Some("Android Screenshot"),
            ..photo(120.0, 60.0, 500.0)
        };
        let cases = [
            (photo(5.0, 2.0, 1.0), vec![Flag::Black]),
            (photo(30.0, 20.0, 10.0), vec![Flag::Pocket]),
            (photo(120.0, 50.0, 40.0), vec![Flag::Blurry]),
            (photo(120.0, 50.0, 60.0), vec![]),
            (video(1.0), vec![Flag::ShortVideo]),
            (video(1.5), vec![]),
            (screenshot, vec![Flag::Screenshot]),
            (by_software, vec![Flag::Screenshot]),
        ];
        for (subject, expected) in cases {
            assert_eq!(
                flags(&subject, &Duds::default()),
                expected,
                "{}",
                subject.name
            );
        }
    }

    #[test]
    fn only_a_screenshot_flag_asks_for_no_review() {
        assert!(!Flag::Screenshot.is_dud());
        assert!(Flag::Blurry.is_dud());
    }
}
