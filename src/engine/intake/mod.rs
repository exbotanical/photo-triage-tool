// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Moves the inbox's files into a run's work directory and extracts its ZIP archives there.

pub mod hash;

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::NaiveDate;
use walkdir::WalkDir;

use crate::engine::error::{Error, Result};
use crate::engine::paths::Layout;

/// A file the scan takes in, now under the run's work directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incoming {
    pub owner: String,
    pub path: PathBuf,
    /// Where the file came from: `<owner>/<path in the inbox>`, with an archive's member path
    /// after the archive's name.
    pub source: String,
}

#[derive(Debug, Default)]
pub struct Intake {
    pub files: Vec<Incoming>,
    /// Archives that failed to extract, with the reason; they stay in the inbox.
    pub failed_archives: Vec<(PathBuf, String)>,
}

/// Takes in every file under `inbox/<owner>/`. Hidden files stay in the inbox. Each ZIP archive is
/// extracted, its members' CRC-32 checked, and the archive then moved to `work/<run>/zips/`, or
/// deleted when `delete_archives` is set.
pub fn collect(layout: &Layout, run: &str, delete_archives: bool) -> Result<Intake> {
    let mut intake = Intake::default();
    for (owner, owner_dir) in owners(&layout.inbox())? {
        for path in visible_files(&owner_dir) {
            let relative = path.strip_prefix(&owner_dir).unwrap_or(&path).to_owned();
            if is_zip(&path) {
                take_archive(
                    layout,
                    run,
                    &owner,
                    &path,
                    &relative,
                    delete_archives,
                    &mut intake,
                )?;
            } else {
                let destination = layout.work(run).join(&owner).join(&relative);
                move_file(&path, &destination)?;
                intake.files.push(Incoming {
                    owner: owner.clone(),
                    path: destination,
                    source: format!("{owner}/{}", relative.display()),
                });
            }
        }
        remove_empty_dirs(&owner_dir);
    }
    Ok(intake)
}

/// Each subdirectory of the inbox whose name is letters and digits is an owner.
fn owners(inbox: &Path) -> Result<Vec<(String, PathBuf)>> {
    let entries = fs::read_dir(inbox).map_err(|source| Error::Read {
        path: inbox.to_owned(),
        source,
    })?;
    let mut owners: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_owned();
            is_owner_name(&name).then(|| (name, entry.path()))
        })
        .collect();
    owners.sort();
    Ok(owners)
}

pub fn is_owner_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric())
}

fn visible_files(dir: &Path) -> Vec<PathBuf> {
    WalkDir::new(dir)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| entry.depth() == 0 || !is_hidden(entry.file_name()))
        .flatten()
        .filter(|entry| entry.file_type().is_file())
        .map(walkdir::DirEntry::into_path)
        .collect()
}

fn is_hidden(name: &std::ffi::OsStr) -> bool {
    name.to_string_lossy().starts_with('.')
}

fn is_zip(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
}

fn take_archive(
    layout: &Layout,
    run: &str,
    owner: &str,
    path: &Path,
    relative: &Path,
    delete_archive: bool,
    intake: &mut Intake,
) -> Result<()> {
    let stem = relative.with_extension("");
    let destination = layout.work(run).join(owner).join(&stem);
    match extract(path, &destination) {
        Ok(members) => {
            for (member, extracted) in members {
                intake.files.push(Incoming {
                    owner: owner.to_owned(),
                    path: extracted,
                    source: format!("{owner}/{}/{}", relative.display(), member.display()),
                });
            }
            if delete_archive {
                fs::remove_file(path).map_err(|source| Error::Write {
                    path: path.to_owned(),
                    source,
                })?;
            } else {
                move_file(
                    path,
                    &layout.work(run).join("zips").join(owner).join(relative),
                )?;
            }
        }
        Err(error) => intake
            .failed_archives
            .push((path.to_owned(), error.report())),
    }
    Ok(())
}

/// Extracts every member into `destination` through a `.partial` directory that is renamed only
/// after every member's CRC-32 matched, so a failed archive leaves no files behind.
fn extract(archive: &Path, destination: &Path) -> Result<Vec<(PathBuf, PathBuf)>> {
    let partial = destination.with_extension("partial");
    let result = extract_members(archive, &partial);
    match result {
        Ok(members) => {
            move_file(&partial, destination)?;
            Ok(members
                .into_iter()
                .map(|member| {
                    let extracted = destination.join(&member);
                    (member, extracted)
                })
                .collect())
        }
        Err(error) => {
            let _ = fs::remove_dir_all(&partial);
            Err(error)
        }
    }
}

fn extract_members(archive: &Path, into: &Path) -> Result<Vec<PathBuf>> {
    let zip_error = |source| Error::Zip {
        path: archive.to_owned(),
        source,
    };
    let file = File::open(archive).map_err(|source| Error::Read {
        path: archive.to_owned(),
        source,
    })?;
    let mut zip = zip::ZipArchive::new(file).map_err(zip_error)?;
    let mut members = Vec::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(zip_error)?;
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        if entry.is_dir() || name.components().any(|part| is_hidden(part.as_os_str())) {
            continue;
        }
        let path = into.join(&name);
        let write_error = |source| Error::Write {
            path: path.clone(),
            source,
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(write_error)?;
        }
        let mut output = File::create_new(&path).map_err(write_error)?;
        io::copy(&mut entry, &mut output).map_err(|source| Error::Zip {
            path: archive.to_owned(),
            source: zip::result::ZipError::Io(source),
        })?;
        if let Some(modified) = entry.last_modified().and_then(zip_time) {
            let _ = output.set_modified(modified);
        }
        members.push(name);
    }
    Ok(members)
}

/// A ZIP timestamp, which carries no time zone, read as UTC.
fn zip_time(time: zip::DateTime) -> Option<SystemTime> {
    let date = NaiveDate::from_ymd_opt(
        i32::from(time.year()),
        u32::from(time.month()),
        u32::from(time.day()),
    )?;
    let moment = date.and_hms_opt(
        u32::from(time.hour()),
        u32::from(time.minute()),
        u32::from(time.second()),
    )?;
    Some(moment.and_utc().into())
}

/// Renames `from` to `to`, creating `to`'s parent, and refuses to replace an existing file.
pub fn move_file(from: &Path, to: &Path) -> Result<()> {
    let move_error = |source| Error::Move {
        from: from.to_owned(),
        to: to.to_owned(),
        source,
    };
    if to.exists() {
        return Err(move_error(io::Error::from(io::ErrorKind::AlreadyExists)));
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(move_error)?;
    }
    fs::rename(from, to).map_err(move_error)
}

fn remove_empty_dirs(root: &Path) {
    let dirs: Vec<PathBuf> = WalkDir::new(root)
        .min_depth(1)
        .contents_first(true)
        .into_iter()
        .flatten()
        .filter(|entry| entry.file_type().is_dir())
        .map(walkdir::DirEntry::into_path)
        .collect();
    for dir in dirs {
        let _ = fs::remove_dir(dir);
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zip::write::SimpleFileOptions;

    use super::*;

    fn layout() -> (tempfile::TempDir, Layout) {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path().to_owned());
        layout.create().unwrap();
        (dir, layout)
    }

    fn put(layout: &Layout, relative: &str, bytes: &[u8]) {
        let path = layout.inbox().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn zip_bytes(members: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        for (name, bytes) in members {
            writer
                .start_file(
                    *name,
                    SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
                )
                .unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn files_and_archive_members_move_into_the_run_and_the_inbox_empties() {
        let (_dir, layout) = layout();
        put(&layout, "A/DCIM/IMG_1.jpg", b"one");
        put(&layout, "A/.DS_Store", b"x");
        put(
            &layout,
            "B/takeout-001.zip",
            &zip_bytes(&[("Takeout/Google Photos/a.jpg", b"two")]),
        );
        put(&layout, "not an owner/c.jpg", b"three");

        let intake = collect(&layout, "r1", false).unwrap();

        let sources: Vec<&str> = intake.files.iter().map(|f| f.source.as_str()).collect();
        assert_eq!(
            sources,
            [
                "A/DCIM/IMG_1.jpg",
                "B/takeout-001.zip/Takeout/Google Photos/a.jpg"
            ]
        );
        assert_eq!(fs::read(&intake.files[1].path).unwrap(), b"two");
        assert!(layout.work("r1").join("zips/B/takeout-001.zip").is_file());
        assert!(layout.inbox().join("A/.DS_Store").is_file());
        assert!(!layout.inbox().join("A/DCIM").exists());
        assert!(layout.inbox().join("not an owner/c.jpg").is_file());
    }

    #[test]
    fn a_corrupt_archive_stays_in_the_inbox_and_leaves_no_files() {
        let (_dir, layout) = layout();
        let mut bytes = zip_bytes(&[("a.jpg", b"abcdefghij")]);
        let position = bytes.windows(10).position(|w| w == b"abcdefghij").unwrap();
        bytes[position] = b'X';
        put(&layout, "A/broken.zip", &bytes);

        let intake = collect(&layout, "r1", true).unwrap();

        assert_eq!(intake.files, []);
        assert_eq!(intake.failed_archives.len(), 1);
        assert!(layout.inbox().join("A/broken.zip").is_file());
        assert!(!layout.work("r1").join("A/broken").exists());
        assert!(!layout.work("r1").join("A/broken.partial").exists());
    }

    #[test]
    fn a_deleted_archive_is_gone_after_its_members_extract() {
        let (_dir, layout) = layout();
        put(&layout, "A/t.zip", &zip_bytes(&[("x/b.jpg", b"b")]));
        let intake = collect(&layout, "r1", true).unwrap();
        assert_eq!(intake.files.len(), 1);
        assert!(!layout.inbox().join("A/t.zip").exists());
        assert!(!layout.work("r1").join("zips").exists());
    }

    #[test]
    fn moving_onto_an_existing_file_fails() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        fs::write(&a, b"a").unwrap();
        fs::write(&b, b"b").unwrap();
        assert!(matches!(move_file(&a, &b), Err(Error::Move { .. })));
        assert_eq!(fs::read(&b).unwrap(), b"b");
    }
}
