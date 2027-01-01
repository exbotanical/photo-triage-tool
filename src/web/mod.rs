// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! The review page's server: the JSON API, the media it shows, and the front end's build.

mod api;
mod assets;
mod guard;
mod media;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::middleware;
use axum::routing::{get, post, put};
use rusqlite::Connection;

use crate::engine::apply::Progress;
use crate::engine::config::Config;
use crate::engine::error::{Error, Result};
use crate::engine::paths::Layout;

#[derive(Clone)]
pub struct App {
    pub config: Arc<Config>,
    pub layout: Arc<Layout>,
    pub connection: Arc<Mutex<Connection>>,
    pub progress: Progress,
    pub listen: SocketAddr,
}

pub fn router(app: App) -> Router {
    Router::new()
        .route("/api/review", get(api::review))
        .route("/api/assets/{id}/decision", put(api::set_decision))
        .route("/api/assets/{id}/tags", put(api::set_tags))
        .route("/api/assets/{id}/thumb", get(media::thumb))
        .route("/api/assets/{id}/preview", get(media::preview))
        .route("/api/files/{id}/content", get(media::content))
        .route("/api/events", post(api::create_event))
        .route(
            "/api/events/{id}",
            put(api::update_event).delete(api::delete_event),
        )
        .route("/api/events/{id}/merge", post(api::merge_event))
        .route("/api/groups/{id}/accept", post(api::accept_group))
        .route("/api/go", get(api::go_status).post(api::go))
        .route("/api/go/uploaded", post(api::uploaded))
        .fallback(assets::file_at)
        .layer(middleware::from_fn_with_state(app.clone(), guard::check))
        .with_state(app)
}

/// Serves the review page on the loopback address `listen` until SIGINT or SIGTERM.
pub async fn serve(app: App) -> Result<()> {
    let listen = app.listen;
    if !listen.ip().is_loopback() {
        return Err(Error::NonLoopbackListen { addr: listen });
    }
    let listener = tokio::net::TcpListener::bind(listen)
        .await
        .map_err(|source| Error::Bind {
            addr: listen,
            source,
        })?;
    axum::serve(listener, router(app))
        .with_graceful_shutdown(shutdown())
        .await
        .map_err(Error::Serve)
}

async fn shutdown() {
    let interrupt = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        let Ok(mut terminate) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        else {
            let _ = interrupt.await;
            return;
        };
        tokio::select! {
            _ = interrupt => {}
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = interrupt.await;
}

#[cfg(test)]
pub mod tests;
