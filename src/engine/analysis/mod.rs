// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Decodes an asset's image, writes its thumbnail, and measures what dud detection and
//! near-duplicate grouping compare.

pub mod duds;
pub mod similar;

use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, GrayImage, ImageReader};
use image_hasher::{HashAlg, HasherConfig};

use crate::engine::config::Tools;
use crate::engine::error::{Error, Result};
use crate::engine::tools::{embedded_preview, ffmpeg_frame};

pub const THUMB_EDGE: u32 = 400;
pub const PREVIEW_EDGE: u32 = 2048;
pub const METRIC_EDGE: u32 = 1024;

/// Formats the `image` crate decodes; ffmpeg decodes every other format.
const NATIVE: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "tif", "tiff", "bmp"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub mean_luma: f64,
    pub std_luma: f64,
    pub laplacian: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    pub metrics: Metrics,
    pub phash: Vec<u8>,
}

/// Decodes the image at `path`, or a video's first frame, with its long edge at most `edge`,
/// turned upright by its EXIF orientation.
pub fn decode(
    tools: &Tools,
    path: &Path,
    orientation: Option<u8>,
    edge: u32,
) -> Option<DynamicImage> {
    let extension = crate::engine::organize::file::extension(&path.to_string_lossy());
    let upright = |image: DynamicImage| {
        let mut image = image.thumbnail(edge, edge);
        if let Some(orientation) = orientation.and_then(Orientation::from_exif) {
            image.apply_orientation(orientation);
        }
        image
    };
    if NATIVE.contains(&extension.as_str())
        && let Some(image) = decode_native(path)
    {
        return Some(upright(image));
    }
    if let Some(image) = ffmpeg_frame(&tools.ffmpeg, path, edge)
        .ok()
        .and_then(|png| image::load_from_memory(&png).ok())
    {
        return Some(image);
    }
    embedded_preview(&tools.exiftool, path)
        .and_then(|bytes| image::load_from_memory(&bytes).ok())
        .map(upright)
}

fn decode_native(path: &Path) -> Option<DynamicImage> {
    ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()
}

/// Measures `image` and writes its thumbnail to `thumb`.
pub fn analyze(image: &DynamicImage, thumb: &Path) -> Result<Analysis> {
    write_jpeg(&image.thumbnail(THUMB_EDGE, THUMB_EDGE), thumb)?;
    let gray = image.thumbnail(METRIC_EDGE, METRIC_EDGE).to_luma8();
    let hasher = HasherConfig::new()
        .hash_alg(HashAlg::Mean)
        .preproc_dct()
        .hash_size(8, 8)
        .to_hasher();
    Ok(Analysis {
        metrics: measure(&gray),
        phash: hasher.hash_image(image).as_bytes().to_vec(),
    })
}

pub fn write_jpeg(image: &DynamicImage, path: &Path) -> Result<()> {
    let mut bytes = Cursor::new(Vec::new());
    JpegEncoder::new_with_quality(&mut bytes, 82)
        .encode_image(&image.to_rgb8())
        .map_err(|error| Error::Tool {
            tool: "jpeg encoder".into(),
            detail: error.to_string(),
        })?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| Error::Write {
            path: parent.to_owned(),
            source,
        })?;
    }
    std::fs::write(path, bytes.into_inner()).map_err(|source| Error::Write {
        path: path.to_owned(),
        source,
    })
}

/// The mean and standard deviation of luma, and the variance of the 4-neighbour Laplacian.
pub fn measure(gray: &GrayImage) -> Metrics {
    let (width, height) = gray.dimensions();
    let values: Vec<f64> = gray.pixels().map(|pixel| f64::from(pixel.0[0])).collect();
    let (mean, std) = mean_and_std(&values);
    let mut laplacian = Vec::new();
    for y in 1..height.saturating_sub(1) {
        for x in 1..width.saturating_sub(1) {
            let at = |dx: i64, dy: i64| {
                let px = u32::try_from(i64::from(x) + dx).unwrap_or(x);
                let py = u32::try_from(i64::from(y) + dy).unwrap_or(y);
                f64::from(gray.get_pixel(px, py).0[0])
            };
            laplacian.push(at(0, -1) + at(-1, 0) + at(1, 0) + at(0, 1) - 4.0 * at(0, 0));
        }
    }
    let (_, laplacian_std) = mean_and_std(&laplacian);
    Metrics {
        mean_luma: mean,
        std_luma: std,
        laplacian: laplacian_std * laplacian_std,
    }
}

fn mean_and_std(values: &[f64]) -> (f64, f64) {
    if values.is_empty() {
        return (0.0, 0.0);
    }
    let count = f64::from(u32::try_from(values.len()).unwrap_or(u32::MAX));
    let mean = values.iter().sum::<f64>() / count;
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / count;
    (mean, variance.sqrt())
}

#[cfg(test)]
mod tests {
    use image::{Luma, RgbImage};

    use super::*;

    #[test]
    fn a_flat_image_measures_no_spread_and_no_edges() {
        let flat = GrayImage::from_pixel(32, 32, Luma([10]));
        assert_eq!(
            measure(&flat),
            Metrics {
                mean_luma: 10.0,
                std_luma: 0.0,
                laplacian: 0.0
            }
        );
    }

    #[test]
    fn a_checkerboard_has_more_edge_variance_than_a_gradient() {
        let checker = GrayImage::from_fn(32, 32, |x, y| {
            Luma([if (x + y) % 2 == 0 { 0 } else { 255 }])
        });
        let gradient = GrayImage::from_fn(32, 32, |x, _| Luma([u8::try_from(x * 8).unwrap()]));
        assert!(measure(&checker).laplacian > measure(&gradient).laplacian);
    }

    #[test]
    fn analysis_writes_a_thumbnail_and_hashes_resized_copies_alike() {
        let dir = tempfile::tempdir().unwrap();
        let pattern = |scale: u32| {
            DynamicImage::ImageRgb8(RgbImage::from_fn(64 * scale, 48 * scale, |x, y| {
                let value = if (x / (8 * scale) + y / (8 * scale)).is_multiple_of(2) {
                    30
                } else {
                    220
                };
                image::Rgb([value, value, value])
            }))
        };
        let large = analyze(&pattern(4), &dir.path().join("a.jpg")).unwrap();
        let small = analyze(&pattern(1), &dir.path().join("b.jpg")).unwrap();
        assert!(dir.path().join("a.jpg").is_file());
        let distance = image_hasher::ImageHash::<Vec<u8>>::from_bytes(&large.phash)
            .unwrap()
            .dist(&image_hasher::ImageHash::from_bytes(&small.phash).unwrap());
        assert!(distance <= 4, "{distance}");
    }
}
