// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Thumbnails, previews, and original files for the review page.

use std::path::PathBuf;

use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use rusqlite::OptionalExtension;
use tower::ServiceExt;
use tower_http::services::ServeFile;

use crate::engine::analysis::{self, PREVIEW_EDGE};
use crate::web::App;

pub async fn thumb(State(app): State<App>, Path(id): Path<i64>, request: Request) -> Response {
    let Some((thumb, _, _)) = asset_paths(&app, id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    serve(thumb, request).await
}

/// A 2048-pixel JPEG of the asset, decoded on first request and kept beside its thumbnail.
pub async fn preview(State(app): State<App>, Path(id): Path<i64>, request: Request) -> Response {
    let Some((thumb, primary, orientation)) = asset_paths(&app, id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let preview = thumb.with_extension("preview.jpg");
    if !preview.is_file() {
        let tools = app.config.tools.clone();
        let target = preview.clone();
        let made = tokio::task::spawn_blocking(move || {
            analysis::decode(&tools, &primary, orientation, PREVIEW_EDGE)
                .is_some_and(|image| analysis::write_jpeg(&image, &target).is_ok())
        })
        .await
        .unwrap_or(false);
        if !made {
            return StatusCode::NOT_FOUND.into_response();
        }
    }
    serve(preview, request).await
}

pub async fn content(State(app): State<App>, Path(id): Path<i64>, request: Request) -> Response {
    let found: Option<(String, Option<String>)> =
        app.connection.lock().ok().and_then(|connection| {
            connection
                .query_row("SELECT path, mime FROM files WHERE id = ?1", [id], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })
                .optional()
                .ok()
                .flatten()
        });
    let Some((path, mime)) = found else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut response = serve(app.layout.absolute(&path), request).await;
    if let Some(mime) = mime.and_then(|mime| HeaderValue::from_str(&mime).ok()) {
        response.headers_mut().insert(header::CONTENT_TYPE, mime);
    }
    response
}

/// The asset's thumbnail, its primary file, and the primary file's EXIF orientation.
fn asset_paths(app: &App, id: i64) -> Option<(PathBuf, PathBuf, Option<u8>)> {
    let connection = app.connection.lock().ok()?;
    let (thumb, primary, orientation): (Option<String>, String, Option<u8>) = connection
        .query_row(
            "SELECT a.thumb, f.path, a.orientation FROM assets a JOIN files f ON f.asset_id = a.id
             WHERE a.id = ?1 ORDER BY f.id LIMIT 1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .ok()
        .flatten()?;
    Some((
        app.layout.absolute(&thumb?),
        app.layout.absolute(&primary),
        orientation,
    ))
}

async fn serve(path: PathBuf, request: Request) -> Response {
    match ServeFile::new(path).oneshot(request).await {
        Ok(response)
            if response.status() == StatusCode::OK
                || response.status() == StatusCode::PARTIAL_CONTENT =>
        {
            response.map(Body::new)
        }
        Ok(response) => response.status().into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
