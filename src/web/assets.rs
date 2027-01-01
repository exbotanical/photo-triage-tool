// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::Embed;

/// The build of the review page's front end, `web/dist`.
#[derive(Embed)]
#[folder = "web/dist/"]
struct Build;

const INDEX: &str = "index.html";

/// Serves the build's file at the request's path, or `index.html` for any other path.
pub async fn file_at(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    match Build::get(path) {
        Some(_) => file(path),
        None => file(INDEX),
    }
}

fn file(path: &str) -> Response {
    let Some(file) = Build::get(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(content_type) = HeaderValue::from_str(file.metadata.mimetype()) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let cache = if path.starts_with("assets/") {
        HeaderValue::from_static("public, max-age=31536000, immutable")
    } else {
        HeaderValue::from_static("no-cache")
    };
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, cache),
        ],
        file.data,
    )
        .into_response()
}
