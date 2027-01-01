// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

use std::io::Write;
use std::sync::{Arc, Mutex};

use crate::commands::Context;
use crate::engine::apply::Progress;
use crate::engine::catalog;
use crate::engine::error::{Error, Result};
use crate::web::{self, App};

/// Serves the review page and opens it in the default browser.
pub fn run(context: &Context, open_browser: bool, out: &mut impl Write) -> Result<()> {
    context.layout.require_initialized()?;
    let connection = catalog::open(&context.layout.catalog())?;
    let listen = context.config.listen;
    let app = App {
        config: Arc::new(context.config.clone()),
        layout: Arc::new(context.layout.clone()),
        connection: Arc::new(Mutex::new(connection)),
        progress: Progress::default(),
        listen,
    };
    let url = format!("http://127.0.0.1:{}/", listen.port());
    writeln!(out, "review at {url} (Ctrl+C stops it)").map_err(Error::Stdout)?;
    let runtime = tokio::runtime::Runtime::new().map_err(|error| Error::Task(error.to_string()))?;
    runtime.block_on(async {
        let server = tokio::spawn(web::serve(app));
        if open_browser {
            let _ = open::that_detached(&url);
        }
        server
            .await
            .map_err(|error| Error::Task(error.to_string()))?
    })
}
