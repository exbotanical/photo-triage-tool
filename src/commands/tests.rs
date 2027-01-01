// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! A whole run on generated media: init, scan, review edits, Go, and verify. `ExifTool` and ffmpeg
//! must be installed.

use std::io::Write as _;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use image::{DynamicImage, Rgb, RgbImage};
use tower::ServiceExt;
use zip::write::SimpleFileOptions;

use crate::commands::{self, Context};
use crate::engine::apply::{self, Progress};
use crate::engine::catalog;
use crate::engine::model::Decision;
use crate::web::{App, router};

fn pattern(seed: u32) -> DynamicImage {
    DynamicImage::ImageRgb8(RgbImage::from_fn(800, 600, |x, y| {
        let band = (x / (20 + seed * 7) + y / (30 + seed * 3)) % 3;
        let value = u8::try_from(band * 100).unwrap_or(0);
        Rgb([
            value,
            value.wrapping_add(u8::try_from(seed * 40).unwrap_or(0)),
            255 - value,
        ])
    }))
}

fn jpeg(path: &Path, image: &DynamicImage, exif: &[&str]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image.save(path).unwrap();
    if !exif.is_empty() {
        let status = Command::new("exiftool")
            .args(["-q", "-overwrite_original"])
            .args(exif)
            .arg(path)
            .status()
            .unwrap();
        assert!(status.success());
    }
}

fn takeout_zip(path: &Path, photo: &Path) {
    let mut writer = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let folder = "Takeout/Google Photos/Photos from 2023";
    writer
        .start_file(
            format!("{folder}/IMG_9001.jpg"),
            SimpleFileOptions::default(),
        )
        .unwrap();
    writer.write_all(&std::fs::read(photo).unwrap()).unwrap();
    writer
        .start_file(
            format!("{folder}/IMG_9001.jpg.supplemental-metadata.json"),
            SimpleFileOptions::default(),
        )
        .unwrap();
    writer
        .write_all(br#"{"title":"IMG_9001.jpg","photoTakenTime":{"timestamp":"1690000000"},"geoData":{"latitude":48.8566,"longitude":2.3522},"people":[{"name":"Ana"}]}"#)
        .unwrap();
    writer.finish().unwrap();
}

/// An initialized archive whose inbox holds two dated photos of owner A, a black frame, a copy of
/// the first photo under owner B, and a Takeout archive of owner B.
fn archive() -> (tempfile::TempDir, PathBuf, Context) {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(
        &config,
        format!(
            "root = \"{}\"\ntime_zone = \"Europe/Lisbon\"\n[tags]\nmodel_dir = \"{}\"\n\
             [tools]\nrclone = \"{}\"\n\
             [[target]]\nname = \"drive\"\nkind = \"rclone\"\nremote = \"drive:x\"\nbudget = \"1G\"\n",
            dir.path().join("archive").display(),
            dir.path().join("no-model").display(),
            fake_rclone(dir.path()).display()
        ),
    )
    .unwrap();
    commands::init::run(Some(&config), &mut Vec::new()).unwrap();
    let context = Context::load(Some(&config)).unwrap();
    let inbox = context.layout.inbox();
    let first = inbox.join("A/DCIM/IMG_0001.jpg");
    jpeg(
        &first,
        &pattern(1),
        &[
            "-DateTimeOriginal=2024:07:12 14:15:00",
            "-OffsetTimeOriginal=+01:00",
            "-GPSLatitude=38.7223",
            "-GPSLatitudeRef=N",
            "-GPSLongitude=9.1393",
            "-GPSLongitudeRef=W",
        ],
    );
    jpeg(
        &inbox.join("A/DCIM/IMG_0002.jpg"),
        &pattern(2),
        &[
            "-DateTimeOriginal=2024:07:13 09:00:00",
            "-OffsetTimeOriginal=+01:00",
        ],
    );
    jpeg(
        &inbox.join("A/DCIM/IMG_0003.jpg"),
        &DynamicImage::new_rgb8(800, 600),
        &["-DateTimeOriginal=2024:07:12 20:00:00"],
    );
    std::fs::create_dir_all(inbox.join("B")).unwrap();
    std::fs::copy(&first, inbox.join("B/copy.jpg")).unwrap();
    let takeout_photo = dir.path().join("takeout.jpg");
    jpeg(&takeout_photo, &pattern(3), &[]);
    takeout_zip(&inbox.join("B/takeout-001.zip"), &takeout_photo);
    let status = Command::new("ffmpeg")
        .args([
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x240:rate=10",
            "-t",
            "2",
            "-pix_fmt",
            "yuv420p",
        ])
        .args(["-metadata", "creation_time=2024-07-12T13:20:00Z"])
        .arg(inbox.join("A/DCIM/VID_0004.mp4"))
        .status()
        .unwrap();
    assert!(status.success());
    (dir, config, context)
}

/// An rclone that succeeds at every copy and check, standing in for a cloud remote.
fn fake_rclone(dir: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("rclone");
    std::fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// A ZIP of every file under `folder`, as the Amazon Photos web interface returns a download.
fn zip_folder(folder: &Path, path: &Path) {
    let mut writer = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for entry in walkdir::WalkDir::new(folder)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
    {
        let name = entry
            .path()
            .strip_prefix(folder)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer
            .write_all(&std::fs::read(entry.path()).unwrap())
            .unwrap();
    }
    writer.finish().unwrap();
}

fn exif_subject(path: &Path) -> String {
    let output = Command::new("exiftool")
        .args(["-s3", "-XMP-dc:Subject"])
        .arg(path)
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn a_scanned_inbox_is_filed_tagged_staged_and_verifiable() {
    let (dir, _config, context) = archive();
    let mut out = Vec::new();
    commands::scan::run(&context, true, &mut out).unwrap();
    let report = String::from_utf8(out).unwrap();
    assert!(
        report.starts_with("5 assets: 4 photos, 1 videos"),
        "{report}"
    );
    assert!(!context.layout.inbox().join("B/takeout-001.zip").exists());
    assert!(
        report.contains("content tags skipped: no tagging model in"),
        "{report}"
    );

    let mut connection = catalog::open(&context.layout.catalog()).unwrap();
    let review = catalog::review::review(&connection).unwrap();
    assert_eq!(review.summary.exact_duplicates, 1);
    assert_eq!(review.summary.flagged_unreviewed, 1);
    let first = review
        .assets
        .values()
        .find(|a| a.files[0].name == "IMG_0001.jpg")
        .unwrap();
    assert_eq!(
        (first.place.as_deref(), first.capture.as_deref()),
        (Some("Lisbon, PT"), Some("2024-07-12T14:15:00"))
    );
    let takeout = review
        .assets
        .values()
        .find(|a| a.files[0].name == "IMG_9001.jpg")
        .unwrap();
    assert_eq!(takeout.files.len(), 2);
    assert_eq!(takeout.capture.as_deref(), Some("2023-07-22T05:26:40"));
    let event = catalog::review::create_event(
        &mut connection,
        "Lisbon trip",
        chrono::NaiveDate::from_ymd_opt(2024, 7, 12).unwrap(),
        chrono::NaiveDate::from_ymd_opt(2024, 7, 13).unwrap(),
    )
    .unwrap();
    catalog::review::update_event(&connection, event, "Lisbon trip", &["summer".into()]).unwrap();

    let result = apply::go(
        &context.config,
        &context.layout,
        &connection,
        &Progress::default(),
    )
    .unwrap();
    assert_eq!(
        (result.filed, result.quarantined, result.tags_skipped),
        (4, 1, 0)
    );
    let pushed: Vec<(&str, usize, bool)> = result
        .pushes
        .iter()
        .map(|push| (push.target.as_str(), push.files, push.checked))
        .collect();
    assert_eq!(pushed, [("drive", 2, true)]);
    let library = context.layout.library();
    let tagged = library.join("2024/2024-07-12_Lisbon-trip/20240712-141500_A_IMG_0001.jpg");
    assert_eq!(exif_subject(&tagged), "Lisbon trip, summer, Lisbon");
    assert_eq!(
        exif_subject(&library.join("2023/2023-07-22/20230722-052640_B_IMG_9001.jpg")),
        "Ana, Paris"
    );

    let upload = PathBuf::from(result.upload_dir.unwrap());
    assert!(
        commands::verify::run(&context, std::slice::from_ref(&upload), &mut Vec::new()).unwrap()
    );
    let download = dir.path().join("download.zip");
    zip_folder(&upload, &download);
    assert!(commands::verify::run(&context, &[download], &mut Vec::new()).unwrap());
    let stranger = dir.path().join("stranger.jpg");
    jpeg(&stranger, &pattern(9), &[]);
    assert!(!commands::verify::run(&context, &[stranger], &mut Vec::new()).unwrap());
    let decisions: Vec<Decision> = catalog::review::review(&connection)
        .unwrap()
        .assets
        .values()
        .map(|a| a.decision)
        .collect();
    assert_eq!(decisions, []);
}

#[tokio::test]
async fn the_review_page_serves_thumbnails_previews_originals_and_the_front_end() {
    let (_dir, _config, context) = archive();
    commands::scan::run(&context, false, &mut Vec::new()).unwrap();
    let connection = catalog::open(&context.layout.catalog()).unwrap();
    let app = App {
        config: Arc::new(context.config.clone()),
        layout: Arc::new(context.layout.clone()),
        connection: Arc::new(Mutex::new(connection)),
        progress: Progress::default(),
        listen: SocketAddr::from(([127, 0, 0, 1], 8341)),
    };
    let cases = [
        ("/api/assets/1/thumb", StatusCode::OK, "image/jpeg"),
        ("/api/assets/1/preview", StatusCode::OK, "image/jpeg"),
        ("/api/assets/4/preview", StatusCode::OK, "image/jpeg"),
        ("/api/files/1/content", StatusCode::OK, "image/jpeg"),
        ("/", StatusCode::OK, "text/html"),
        ("/folders/anything", StatusCode::OK, "text/html"),
        ("/api/assets/99/thumb", StatusCode::NOT_FOUND, ""),
        ("/api/files/99/content", StatusCode::NOT_FOUND, ""),
    ];
    for (uri, status, content_type) in cases {
        let request = Request::get(uri)
            .header(header::HOST, "127.0.0.1:8341")
            .body(Body::empty())
            .unwrap();
        let response = router(app.clone()).oneshot(request).await.unwrap();
        assert_eq!(response.status(), status, "{uri}");
        let actual = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        assert!(actual.starts_with(content_type), "{uri}: {actual}");
    }
}

#[test]
fn push_places_what_a_full_target_left_in_the_library() {
    let (_dir, _config, mut context) = archive();
    commands::scan::run(&context, false, &mut Vec::new()).unwrap();
    let connection = catalog::open(&context.layout.catalog()).unwrap();
    "0".clone_into(&mut context.config.targets[0].budget);
    let go = apply::go(
        &context.config,
        &context.layout,
        &connection,
        &Progress::default(),
    )
    .unwrap();
    assert_eq!((go.local_only, go.pushes.len()), (2, 0));

    "1G".clone_into(&mut context.config.targets[0].budget);
    let mut out = Vec::new();
    commands::push::run(&context, &mut out).unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap().lines().last(),
        Some("0 files stay in the library only")
    );
    let again = apply::push_unplaced(
        &context.config,
        &context.layout,
        &connection,
        &Progress::default(),
    )
    .unwrap();
    assert_eq!((again.local_only, again.pushes.len()), (0, 0));
}

#[test]
fn find_lists_the_assets_with_a_tag_in_any_case() {
    let (_dir, _config, context) = archive();
    commands::scan::run(&context, false, &mut Vec::new()).unwrap();
    let connection = catalog::open(&context.layout.catalog()).unwrap();
    connection
        .execute(
            "INSERT INTO tags (asset_id, tag, source) VALUES (1, 'a beach', 'ml')",
            [],
        )
        .unwrap();
    let mut out = Vec::new();
    assert!(commands::find::run(&context, "A Beach", &mut out).unwrap());
    let listed = String::from_utf8(out).unwrap();
    assert!(
        listed.starts_with("pending\t") && listed.trim_end().ends_with("IMG_0001.jpg"),
        "{listed}"
    );
    assert!(!commands::find::run(&context, "a unicorn", &mut Vec::new()).unwrap());
}
