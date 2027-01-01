// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

use std::io::Write;

use crate::commands::Context;
use crate::engine::apply::{self, Progress};
use crate::engine::catalog;
use crate::engine::error::{Error, Result};

/// Places the filed files that no destination took, with the targets as configured now.
pub fn run(context: &Context, out: &mut impl Write) -> Result<()> {
    context.layout.require_initialized()?;
    let connection = catalog::open(&context.layout.catalog())?;
    let result = apply::push_unplaced(
        &context.config,
        &context.layout,
        &connection,
        &Progress::default(),
    )?;
    for push in &result.pushes {
        let state = if push.checked {
            "checked"
        } else {
            "NOT CHECKED"
        };
        writeln!(
            out,
            "{}: {} files, {} bytes, {state}",
            push.target, push.files, push.bytes
        )
        .map_err(Error::Stdout)?;
    }
    if let Some(dir) = &result.upload_dir {
        writeln!(
            out,
            "staged {} files for Amazon Photos in {dir}",
            result.upload_files
        )
        .map_err(Error::Stdout)?;
    }
    writeln!(out, "{} files stay in the library only", result.local_only).map_err(Error::Stdout)
}
