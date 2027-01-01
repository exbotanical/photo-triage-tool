// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! One long-running `ExifTool` process (`-stay_open`), which reads and writes metadata for every
//! file of a run without starting Perl once per file.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::Value;

use crate::engine::error::Result;
use crate::engine::tools::tool_error;

const READY: &str = "{ready}";

/// The tags a scan reads. `-G` names each with its family-0 group, and `-n` prints numbers.
const READ_TAGS: &[&str] = &[
    "-EXIF:DateTimeOriginal",
    "-EXIF:OffsetTimeOriginal",
    "-QuickTime:CreationDate",
    "-QuickTime:CreateDate",
    "-Composite:GPSLatitude",
    "-Composite:GPSLongitude",
    "-Composite:ImageSize",
    "-QuickTime:Duration",
    "-File:MIMEType",
    "-MakerNotes:ContentIdentifier",
    "-QuickTime:ContentIdentifier",
    "-XMP:MotionPhoto",
    "-XMP:MicroVideo",
    "-EXIF:Software",
    "-EXIF:Orientation",
];

pub struct Exiftool {
    program: PathBuf,
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

/// The metadata of one file that the scan uses.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Meta {
    pub date_time_original: Option<String>,
    pub offset_time_original: Option<String>,
    pub quicktime_creation_date: Option<String>,
    pub quicktime_create_date: Option<String>,
    pub gps: Option<(f64, f64)>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_s: Option<f64>,
    pub mime: Option<String>,
    pub content_identifier: Option<String>,
    pub motion_photo: bool,
    pub software: Option<String>,
    pub orientation: Option<u8>,
}

impl Exiftool {
    pub fn start(program: &Path) -> Result<Self> {
        let mut child = Command::new(program)
            .args(["-stay_open", "True", "-@", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|source| tool_error(program, &source.to_string()))?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(tool_error(program, "no pipes to the process"));
        };
        Ok(Self {
            program: program.to_owned(),
            child,
            stdin,
            stdout: BufReader::new(stdout),
        })
    }

    /// Reads the scan's tags of every file in `paths`, in order; a file `ExifTool` cannot read
    /// yields the default `Meta`.
    pub fn read(&mut self, paths: &[PathBuf]) -> Result<Vec<Meta>> {
        let mut args: Vec<OsString> = ["-json", "-n", "-G", "-charset", "filename=utf8"]
            .iter()
            .chain(READ_TAGS)
            .map(OsString::from)
            .collect();
        args.extend(paths.iter().map(|path| path.clone().into_os_string()));
        let output = self.execute(&args)?;
        let rows: Vec<Value> = if output.trim().is_empty() {
            Vec::new()
        } else {
            serde_json::from_str(&output).map_err(|error| self.error(&error.to_string()))?
        };
        Ok(match_rows(paths, &rows))
    }

    /// The SHA-256 of the file's image or video data only, without its metadata; `None` when
    /// `ExifTool` does not support the hash for the file's format.
    pub fn image_data_hash(&mut self, path: &Path) -> Result<Option<String>> {
        let args = [
            OsString::from("-s3"),
            "-api".into(),
            "imagehashtype=SHA256".into(),
            "-ImageDataHash".into(),
            path.as_os_str().to_owned(),
        ];
        let hash = self.execute(&args)?.trim().to_owned();
        Ok((hash.len() == 64).then_some(hash))
    }

    /// Writes `assignments` (such as `-XMP-dc:Subject+=Lisbon`) from `source` into a new file at
    /// `destination`, keeping the modification time.
    pub fn write_copy(
        &mut self,
        source: &Path,
        destination: &Path,
        assignments: &[String],
    ) -> Result<()> {
        let mut args: Vec<OsString> = vec!["-P".into(), "-charset".into(), "filename=utf8".into()];
        args.extend(assignments.iter().map(OsString::from));
        args.extend([
            "-o".into(),
            destination.as_os_str().to_owned(),
            source.as_os_str().to_owned(),
        ]);
        let output = self.execute(&args)?;
        if destination.is_file() {
            Ok(())
        } else {
            Err(self.error(output.trim()))
        }
    }

    fn execute(&mut self, args: &[OsString]) -> Result<String> {
        let mut request = String::new();
        for arg in args {
            let arg = arg.to_string_lossy();
            if arg.contains('\n') {
                return Err(self.error("an argument contains a newline"));
            }
            request.push_str(&arg);
            request.push('\n');
        }
        request.push_str("-execute\n");
        self.stdin
            .write_all(request.as_bytes())
            .and_then(|()| self.stdin.flush())
            .map_err(|error| self.error(&error.to_string()))?;
        self.read_until_ready()
    }

    fn read_until_ready(&mut self) -> Result<String> {
        let mut output = String::new();
        loop {
            let mut line = String::new();
            let read = self
                .stdout
                .read_line(&mut line)
                .map_err(|error| self.error(&error.to_string()))?;
            if read == 0 {
                return Err(self.error("the process exited"));
            }
            if line.trim_end() == READY {
                return Ok(output);
            }
            output.push_str(&line);
        }
    }

    fn error(&self, detail: &str) -> crate::engine::error::Error {
        tool_error(&self.program, detail)
    }
}

impl Drop for Exiftool {
    fn drop(&mut self) {
        let _ = self.stdin.write_all(b"-stay_open\nFalse\n");
        let _ = self.stdin.flush();
        let _ = self.child.wait();
    }
}

/// Pairs each path with its row by `SourceFile`, since `ExifTool` omits files it cannot read.
fn match_rows(paths: &[PathBuf], rows: &[Value]) -> Vec<Meta> {
    paths
        .iter()
        .map(|path| {
            let name = path.to_string_lossy();
            rows.iter()
                .find(|row| row.get("SourceFile").and_then(Value::as_str) == Some(name.as_ref()))
                .map(parse_row)
                .unwrap_or_default()
        })
        .collect()
}

fn parse_row(row: &Value) -> Meta {
    let (width, height) = text(row, "Composite:ImageSize")
        .as_deref()
        .and_then(parse_image_size)
        .unzip();
    Meta {
        date_time_original: text(row, "EXIF:DateTimeOriginal"),
        offset_time_original: text(row, "EXIF:OffsetTimeOriginal"),
        quicktime_creation_date: text(row, "QuickTime:CreationDate"),
        quicktime_create_date: text(row, "QuickTime:CreateDate"),
        gps: number(row, "Composite:GPSLatitude")
            .zip(number(row, "Composite:GPSLongitude"))
            .filter(|&(lat, lon)| lat != 0.0 || lon != 0.0),
        width,
        height,
        duration_s: number(row, "QuickTime:Duration"),
        mime: text(row, "File:MIMEType"),
        content_identifier: text(row, "MakerNotes:ContentIdentifier")
            .or_else(|| text(row, "QuickTime:ContentIdentifier")),
        motion_photo: number(row, "XMP:MotionPhoto") == Some(1.0)
            || number(row, "XMP:MicroVideo") == Some(1.0),
        software: text(row, "EXIF:Software"),
        orientation: number(row, "EXIF:Orientation")
            .and_then(|value| format!("{value}").parse().ok()),
    }
}

fn text(row: &Value, key: &str) -> Option<String> {
    match row.get(key)? {
        Value::String(text) if !text.trim().is_empty() => Some(text.trim().to_owned()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn number(row: &Value, key: &str) -> Option<f64> {
    match row.get(key)? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

/// `4032 3024` or `4032x3024`.
fn parse_image_size(text: &str) -> Option<(u32, u32)> {
    let (width, height) = text.split_once([' ', 'x'])?;
    Some((width.trim().parse().ok()?, height.trim().parse().ok()?))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn rows_parse_into_meta_and_unreadable_files_get_the_default() {
        let rows = [json!({
            "SourceFile": "/a/IMG_1.HEIC",
            "EXIF:DateTimeOriginal": "2024:07:12 14:15:22",
            "EXIF:OffsetTimeOriginal": "+01:00",
            "Composite:GPSLatitude": 38.7,
            "Composite:GPSLongitude": "-9.1",
            "Composite:ImageSize": "4032 3024",
            "MakerNotes:ContentIdentifier": "ABC",
            "XMP:MotionPhoto": 1,
            "EXIF:Orientation": 6,
        })];
        let paths = [
            PathBuf::from("/a/IMG_1.HEIC"),
            PathBuf::from("/a/broken.jpg"),
        ];
        let metas = match_rows(&paths, &rows);
        assert_eq!(
            metas[0],
            Meta {
                date_time_original: Some("2024:07:12 14:15:22".into()),
                offset_time_original: Some("+01:00".into()),
                gps: Some((38.7, -9.1)),
                width: Some(4032),
                height: Some(3024),
                content_identifier: Some("ABC".into()),
                motion_photo: true,
                orientation: Some(6),
                ..Meta::default()
            }
        );
        assert_eq!(metas[1], Meta::default());
    }

    #[test]
    fn a_zero_gps_position_is_no_position() {
        let row =
            json!({"SourceFile": "x", "Composite:GPSLatitude": 0, "Composite:GPSLongitude": 0});
        assert_eq!(parse_row(&row).gps, None);
    }

    #[test]
    fn image_sizes_parse_in_both_forms() {
        let cases = [
            ("4032 3024", Some((4032, 3024))),
            ("640x480", Some((640, 480))),
            ("640", None),
            ("ax480", None),
        ];
        for (text, expected) in cases {
            assert_eq!(parse_image_size(text), expected, "{text}");
        }
    }
}
