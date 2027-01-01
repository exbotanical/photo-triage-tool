// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! The external programs photo-triage-tool runs: `ExifTool`, ffmpeg, and rclone.

pub mod exiftool;
pub mod rclone;

use std::path::Path;
use std::process::{Command, Stdio};

use crate::engine::error::{Error, Result};

/// Decodes the first frame of an image or video with ffmpeg into PNG bytes whose long edge is at
/// most `max_edge` pixels. ffmpeg applies a video's rotation.
pub fn ffmpeg_frame(program: &Path, path: &Path, max_edge: u32) -> Result<Vec<u8>> {
    let scale = format!("scale=w={max_edge}:h={max_edge}:force_original_aspect_ratio=decrease");
    let output = Command::new(program)
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &scale,
            "-f",
            "image2pipe",
            "-c:v",
            "png",
            "-",
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|source| tool_error(program, &source.to_string()))?;
    if output.status.success() && !output.stdout.is_empty() {
        Ok(output.stdout)
    } else {
        Err(tool_error(
            program,
            String::from_utf8_lossy(&output.stderr).trim(),
        ))
    }
}

/// The largest preview image `ExifTool` finds embedded in the file, such as a raw file's JPEG.
pub fn embedded_preview(exiftool: &Path, path: &Path) -> Option<Vec<u8>> {
    ["-PreviewImage", "-JpgFromRaw", "-ThumbnailImage"]
        .into_iter()
        .find_map(|tag| {
            let output = Command::new(exiftool)
                .args(["-b", tag])
                .arg(path)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .ok()?;
            (output.status.success() && !output.stdout.is_empty()).then_some(output.stdout)
        })
}

pub fn tool_error(program: &Path, detail: &str) -> Error {
    Error::Tool {
        tool: program.display().to_string(),
        detail: detail.to_owned(),
    }
}
