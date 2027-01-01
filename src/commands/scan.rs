// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

use std::io::Write;

use chrono::Local;

use crate::commands::Context;
use crate::engine::catalog::{self, scan::Scan};
use crate::engine::error::{Error, Result};
use crate::engine::intake;
use crate::engine::model::AssetKind;
use crate::engine::organize::associate::associate;
use crate::engine::organize::file::Class;
use crate::engine::scan;

/// Takes in the inbox, organizes it, and records it in the catalog for review.
pub fn run(context: &Context, delete_archives: bool, out: &mut impl Write) -> Result<()> {
    let layout = &context.layout;
    layout.require_initialized()?;
    let mut connection = catalog::open(&layout.catalog())?;
    let run = catalog::scan::new_run(&connection, "scan")?;

    let intake = intake::collect(layout, &run, delete_archives)?;
    let hashed = scan::hash(intake.files)?;
    let (unique, copies) = scan::dedupe(&connection, hashed)?;
    let duplicates = scan::set_aside(layout, &run, copies)?;
    let files = scan::read(&context.config, unique)?;
    let groupings = associate(&files);
    let mut organized = scan::organize(&context.config, layout, &files, &groupings)?;
    let tagging = scan::tag_content(&context.config, layout, &mut organized.assets)?;
    catalog::scan::insert(
        &mut connection,
        &Scan {
            run: &run,
            assets: &organized.assets,
            groups: &organized.groups,
            events: &organized.events,
            duplicates: &duplicates,
        },
    )?;
    catalog::scan::finish_run(&connection, &run, &Local::now().to_rfc3339())?;

    let grouped: usize = groupings.iter().map(|g| g.members.len()).sum();
    let unclaimed = files.len() - grouped;
    let other = files.iter().filter(|f| f.class == Class::Other).count();
    report(
        out,
        &organized,
        duplicates.len(),
        unclaimed,
        other,
        &layout.work(&run),
    )?;
    for (path, reason) in &intake.failed_archives {
        writeln!(
            out,
            "archive left in the inbox: {}: {reason}",
            path.display()
        )
        .map_err(Error::Stdout)?;
    }
    match tagging {
        scan::Tagging::Disabled => {}
        scan::Tagging::NoModel(dir) => writeln!(
            out,
            "content tags skipped: no tagging model in {}; scripts/install.bash downloads it",
            dir.display()
        )
        .map_err(Error::Stdout)?,
        scan::Tagging::Tagged { assets } => {
            writeln!(out, "content tags for {assets} assets").map_err(Error::Stdout)?;
        }
    }
    writeln!(out, "next: photo-triage-tool review").map_err(Error::Stdout)
}

fn report(
    out: &mut impl Write,
    organized: &scan::Organized,
    duplicates: usize,
    unclaimed: usize,
    other: usize,
    work: &std::path::Path,
) -> Result<()> {
    let count = |kind: AssetKind| organized.assets.iter().filter(|a| a.kind == kind).count();
    let flagged = organized
        .assets
        .iter()
        .filter(|a| a.flags.iter().any(|f| f.is_dud()))
        .count();
    writeln!(
        out,
        "{} assets: {} photos, {} videos, {} Live Photos, {} Motion Photos, {} raw pairs\n\
         {duplicates} exact duplicates set aside\n\
         {} duplicate groups, {flagged} flagged assets, {} proposed events\n\
         {unclaimed} files in no asset ({other} of unknown types) stay in {}",
        organized.assets.len(),
        count(AssetKind::Photo),
        count(AssetKind::Video),
        count(AssetKind::Live),
        count(AssetKind::Motion),
        count(AssetKind::RawPair),
        organized.groups.len(),
        organized.events.len(),
        work.display(),
    )
    .map_err(Error::Stdout)
}
