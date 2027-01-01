// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use walkdir::WalkDir;

use crate::commands::Context;
use crate::engine::catalog;
use crate::engine::error::{Error, Result};
use crate::engine::intake::hash::{hex, sha256_file};

/// Checks files, in folders or ZIP archives, against the archive: a download from a cloud copy
/// matches a file's current hash, and a file copied off a phone matches the hash the scan
/// recorded before Go wrote tags. Exits with status 2 when a file matches neither.
pub fn run(context: &Context, paths: &[PathBuf], out: &mut impl Write) -> Result<bool> {
    context.layout.require_initialized()?;
    let connection = catalog::open(&context.layout.catalog())?;
    let (current, original) = catalog::apply::known_hashes(&connection)?;
    let (mut matched_current, mut matched_original, mut unmatched) = (0, 0, Vec::new());
    for (name, sha256) in hashes(paths)? {
        if current.contains(&sha256) {
            matched_current += 1;
        } else if original.contains(&sha256) {
            matched_original += 1;
        } else {
            unmatched.push(name);
        }
    }
    for name in &unmatched {
        writeln!(out, "NO MATCH  {name}").map_err(Error::Stdout)?;
    }
    writeln!(
        out,
        "{matched_current} matched as filed, {matched_original} matched as taken in, {} without a match",
        unmatched.len()
    )
    .map_err(Error::Stdout)?;
    Ok(unmatched.is_empty())
}

/// The name and SHA-256 of every file under each path, reading ZIP archives' members in place.
fn hashes(paths: &[PathBuf]) -> Result<Vec<(String, String)>> {
    let mut hashes = Vec::new();
    for root in paths {
        for entry in WalkDir::new(root).sort_by_file_name().into_iter().flatten() {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
            {
                hashes.extend(zip_hashes(path)?);
            } else {
                hashes.push((path.display().to_string(), sha256_file(path)?));
            }
        }
    }
    Ok(hashes)
}

fn zip_hashes(path: &Path) -> Result<Vec<(String, String)>> {
    let zip_error = |source| Error::Zip {
        path: path.to_owned(),
        source,
    };
    let file = File::open(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })?;
    let mut zip = zip::ZipArchive::new(file).map_err(zip_error)?;
    let mut hashes = Vec::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(zip_error)?;
        if entry.is_dir() {
            continue;
        }
        let member = entry
            .enclosed_name()
            .map(|name| name.display().to_string())
            .unwrap_or_default();
        let name = format!("{}/{member}", path.display());
        let mut digest = Sha256::new();
        let mut buffer = vec![0; 1 << 20];
        loop {
            let read = entry.read(&mut buffer).map_err(|source| Error::Zip {
                path: path.to_owned(),
                source: zip::result::ZipError::Io(source),
            })?;
            if read == 0 {
                break;
            }
            digest.update(&buffer[..read]);
        }
        hashes.push((name, hex(&digest.finalize())));
    }
    Ok(hashes)
}
