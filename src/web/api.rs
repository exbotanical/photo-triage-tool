// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! The JSON endpoints of the review page.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use chrono::{Local, NaiveDate};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::engine::apply::{self, GoState, GoStatus};
use crate::engine::catalog::{self, review::Review};
use crate::engine::error::Error;
use crate::engine::model::Decision;
use crate::web::App;

#[derive(Serialize)]
pub struct ReviewBody {
    #[serde(flatten)]
    review: Review,
    go: GoStatus,
}

#[derive(Deserialize)]
pub struct DecisionBody {
    decision: Decision,
}

#[derive(Deserialize)]
pub struct TagsBody {
    tags: Vec<String>,
}

#[derive(Deserialize)]
pub struct EventBody {
    name: String,
    tags: Vec<String>,
}

#[derive(Deserialize)]
pub struct NewEventBody {
    name: String,
    start: NaiveDate,
    end: NaiveDate,
}

#[derive(Deserialize)]
pub struct MergeBody {
    into: i64,
}

/// A failure the API reports as a status and a JSON `{"error": ...}` body.
pub struct Failure(StatusCode, String);

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self(StatusCode::INTERNAL_SERVER_ERROR, error.report())
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "error": self.1 }))).into_response()
    }
}

fn not_found() -> Failure {
    Failure(StatusCode::NOT_FOUND, "no such pending item".into())
}

fn with_connection<T>(
    app: &App,
    f: impl FnOnce(&mut Connection) -> Result<T, Error>,
) -> Result<T, Failure> {
    let mut connection = app.connection.lock().map_err(|_| {
        Failure(
            StatusCode::INTERNAL_SERVER_ERROR,
            "the catalog lock is poisoned".into(),
        )
    })?;
    f(&mut connection).map_err(Failure::from)
}

fn review_body(app: &App) -> Result<Json<ReviewBody>, Failure> {
    let review = with_connection(app, |connection| catalog::review::review(connection))?;
    Ok(Json(ReviewBody {
        review,
        go: app.progress.get(),
    }))
}

pub async fn review(State(app): State<App>) -> Result<Json<ReviewBody>, Failure> {
    review_body(&app)
}

pub async fn set_decision(
    State(app): State<App>,
    Path(id): Path<i64>,
    Json(body): Json<DecisionBody>,
) -> Result<Response, Failure> {
    let asset = with_connection(&app, |connection| {
        if catalog::review::set_decision(connection, id, body.decision)? {
            catalog::review::asset(connection, id)
        } else {
            Ok(None)
        }
    })?;
    asset
        .map(|asset| Json(asset).into_response())
        .ok_or_else(not_found)
}

pub async fn set_tags(
    State(app): State<App>,
    Path(id): Path<i64>,
    Json(body): Json<TagsBody>,
) -> Result<Response, Failure> {
    let asset = with_connection(&app, |connection| {
        if catalog::review::set_tags(connection, id, &body.tags)? {
            catalog::review::asset(connection, id)
        } else {
            Ok(None)
        }
    })?;
    asset
        .map(|asset| Json(asset).into_response())
        .ok_or_else(not_found)
}

pub async fn update_event(
    State(app): State<App>,
    Path(id): Path<i64>,
    Json(body): Json<EventBody>,
) -> Result<Json<ReviewBody>, Failure> {
    let found = with_connection(&app, |connection| {
        catalog::review::update_event(connection, id, &body.name, &body.tags)
    })?;
    if !found {
        return Err(not_found());
    }
    review_body(&app)
}

pub async fn create_event(
    State(app): State<App>,
    Json(body): Json<NewEventBody>,
) -> Result<Json<ReviewBody>, Failure> {
    if body.end < body.start {
        return Err(Failure(
            StatusCode::UNPROCESSABLE_ENTITY,
            "the end is before the start".into(),
        ));
    }
    with_connection(&app, |connection| {
        catalog::review::create_event(connection, &body.name, body.start, body.end)
    })?;
    review_body(&app)
}

pub async fn merge_event(
    State(app): State<App>,
    Path(id): Path<i64>,
    Json(body): Json<MergeBody>,
) -> Result<Json<ReviewBody>, Failure> {
    let merged = with_connection(&app, |connection| {
        catalog::review::merge_event(connection, id, body.into)
    })?;
    if !merged {
        return Err(not_found());
    }
    review_body(&app)
}

pub async fn delete_event(
    State(app): State<App>,
    Path(id): Path<i64>,
) -> Result<Json<ReviewBody>, Failure> {
    let deleted = with_connection(&app, |connection| {
        catalog::review::delete_event(connection, id)
    })?;
    if !deleted {
        return Err(not_found());
    }
    review_body(&app)
}

pub async fn accept_group(
    State(app): State<App>,
    Path(id): Path<i64>,
) -> Result<Json<ReviewBody>, Failure> {
    let accepted = with_connection(&app, |connection| {
        catalog::review::accept_group(connection, id)
    })?;
    if !accepted {
        return Err(not_found());
    }
    review_body(&app)
}

pub async fn go_status(State(app): State<App>) -> Json<GoStatus> {
    Json(app.progress.get())
}

/// Starts Go on its own thread and catalog connection, so the page stays responsive.
pub async fn go(State(app): State<App>) -> Result<(StatusCode, Json<GoStatus>), Failure> {
    let pending = with_connection(&app, |connection| {
        Ok(catalog::review::review(connection)?.summary.assets)
    })?;
    let mut started = false;
    app.progress.update(|status| {
        if status.state != GoState::Running && pending > 0 {
            *status = GoStatus {
                state: GoState::Running,
                ..GoStatus::default()
            };
            started = true;
        }
    });
    if !started {
        return Err(Failure(
            StatusCode::CONFLICT,
            "Go is running or nothing is pending".into(),
        ));
    }
    let worker = app.clone();
    std::thread::spawn(move || {
        let result = catalog::open(&worker.layout.catalog()).and_then(|connection| {
            apply::go(
                &worker.config,
                &worker.layout,
                &connection,
                &worker.progress,
            )
        });
        worker.progress.update(|status| match result {
            Ok(result) => {
                status.state = GoState::Done;
                status.result = Some(result);
            }
            Err(error) => {
                status.state = GoState::Failed;
                status.error = Some(error.report());
            }
        });
    });
    Ok((StatusCode::ACCEPTED, Json(app.progress.get())))
}

pub async fn uploaded(State(app): State<App>) -> Result<Json<GoStatus>, Failure> {
    let Some(run) = app.progress.get().result.map(|result| result.run) else {
        return Err(Failure(StatusCode::CONFLICT, "no Go result to mark".into()));
    };
    let marked = with_connection(&app, |connection| {
        catalog::apply::mark_uploaded(connection, &run, &Local::now().to_rfc3339())
    })?;
    if marked {
        app.progress.update(|status| {
            if let Some(result) = status.result.as_mut() {
                result.uploaded = true;
            }
        });
    }
    Ok(Json(app.progress.get()))
}
