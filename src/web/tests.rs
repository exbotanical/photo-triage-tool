// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use chrono::NaiveDateTime;
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use super::{App, router};
use crate::engine::apply::Progress;
use crate::engine::catalog::{self, scan::NewAsset, scan::NewFile, scan::Scan};
use crate::engine::config::Config;
use crate::engine::model::{AssetKind, Capture, CaptureSource, Confidence, Decision, Flag, Role};
use crate::engine::paths::Layout;

const HOST: &str = "127.0.0.1:8341";
const ORIGIN: &str = "http://127.0.0.1:8341";

struct Fixture {
    _dir: tempfile::TempDir,
    app: App,
}

fn asset(flags: Vec<Flag>) -> NewAsset {
    NewAsset {
        kind: AssetKind::Photo,
        owner: "A".into(),
        capture: Capture {
            local: NaiveDateTime::parse_from_str("2024-07-12 10:00:00", "%Y-%m-%d %H:%M:%S")
                .unwrap(),
            offset_minutes: Some(60),
            source: CaptureSource::ExifOffset,
            confidence: Confidence::High,
        },
        gps: None,
        gps_source: None,
        place: None,
        width: None,
        height: None,
        duration_s: None,
        proposed: if flags.is_empty() {
            Decision::Keep
        } else {
            Decision::Quarantine
        },
        flags,
        thumb: None,
        orientation: None,
        people: Vec::new(),
        content_tags: Vec::new(),
        files: vec![NewFile {
            role: Role::Primary,
            original_name: "a.txt".into(),
            source: "A/a.txt".into(),
            path: "work/r/A/a.txt".into(),
            size: 1,
            sha256: "a".into(),
            mime: None,
        }],
        group: None,
        event: None,
    }
}

fn fixture(assets: &[NewAsset]) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path().to_owned());
    layout.create().unwrap();
    let mut connection = catalog::open(&layout.catalog()).unwrap();
    catalog::scan::insert(
        &mut connection,
        &Scan {
            run: "r",
            assets,
            groups: &[],
            events: &[],
            duplicates: &[],
        },
    )
    .unwrap();
    let config = Config::parse("", std::path::Path::new("c.toml")).unwrap();
    let app = App {
        config: Arc::new(config),
        layout: Arc::new(layout),
        connection: Arc::new(Mutex::new(connection)),
        progress: Progress::default(),
        listen: SocketAddr::from(([127, 0, 0, 1], 8341)),
    };
    Fixture { _dir: dir, app }
}

async fn send(app: &App, request: Request<Body>) -> (StatusCode, Value) {
    let response = router(app.clone()).oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn request(method: &str, uri: &str, origin: Option<&str>, body: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::HOST, HOST);
    if let Some(origin) = origin {
        builder = builder.header(header::ORIGIN, origin);
    }
    match body {
        Some(body) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_owned())),
        None => builder.body(Body::empty()),
    }
    .unwrap()
}

#[tokio::test]
async fn the_guards_reject_other_hosts_and_writes_from_other_origins() {
    let fixture = fixture(&[asset(Vec::new())]);
    let mut misdirected = request("GET", "/api/review", None, None);
    misdirected
        .headers_mut()
        .insert(header::HOST, "evil.example:8341".parse().unwrap());
    assert_eq!(
        send(&fixture.app, misdirected).await.0,
        StatusCode::MISDIRECTED_REQUEST
    );
    let decision = Some(r#"{"decision":"quarantine"}"#);
    for origin in [None, Some("http://evil.example")] {
        let (status, _) = send(
            &fixture.app,
            request("PUT", "/api/assets/1/decision", origin, decision),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{origin:?}");
    }
    let (_, review) = send(&fixture.app, request("GET", "/api/review", None, None)).await;
    assert_eq!(review["assets"]["1"]["decision"], "keep");
}

#[tokio::test]
async fn a_decision_marks_the_asset_reviewed_and_updates_the_summary() {
    let fixture = fixture(&[asset(vec![Flag::Blurry])]);
    let (_, before) = send(&fixture.app, request("GET", "/api/review", None, None)).await;
    assert_eq!(before["summary"]["flagged_unreviewed"], 1);
    assert_eq!(before["go"]["state"], "idle");

    let body = Some(r#"{"decision":"keep"}"#);
    let (status, asset) = send(
        &fixture.app,
        request("PUT", "/api/assets/1/decision", Some(ORIGIN), body),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (&asset["decision"], &asset["reviewed"]),
        (&Value::from("keep"), &Value::from(true))
    );

    let (_, after) = send(&fixture.app, request("GET", "/api/review", None, None)).await;
    assert_eq!(after["summary"]["flagged_unreviewed"], 0);
    let (status, _) = send(
        &fixture.app,
        request("PUT", "/api/assets/9/decision", Some(ORIGIN), body),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn go_refuses_to_start_with_nothing_pending() {
    let fixture = fixture(&[]);
    let (status, _) = send(&fixture.app, request("POST", "/api/go", Some(ORIGIN), None)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = send(
        &fixture.app,
        request("POST", "/api/go/uploaded", Some(ORIGIN), None),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn go_files_the_pending_assets_and_reports_its_result() {
    let fixture = fixture(&[asset(Vec::new())]);
    let file = fixture.app.layout.absolute("work/r/A/a.txt");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"a").unwrap();

    let (status, _) = send(&fixture.app, request("POST", "/api/go", Some(ORIGIN), None)).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let mut go = Value::Null;
    for _ in 0..200 {
        (_, go) = send(&fixture.app, request("GET", "/api/go", None, None)).await;
        if go["state"] != "running" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    assert_eq!(go["state"], "done", "{go}");
    assert_eq!(go["result"]["filed"], 1);
    assert!(
        fixture
            .app
            .layout
            .library()
            .join("2024/2024-07-12/20240712-100000_A_a.txt")
            .is_file()
    );

    let (_, uploaded) = send(
        &fixture.app,
        request("POST", "/api/go/uploaded", Some(ORIGIN), None),
    )
    .await;
    assert_eq!(uploaded["result"]["uploaded"], true);
}

#[tokio::test]
async fn the_server_refuses_a_non_loopback_address() {
    let mut fixture = fixture(&[]);
    fixture.app.listen = SocketAddr::from(([0, 0, 0, 0], 8341));
    let result = super::serve(fixture.app.clone()).await;
    assert!(matches!(
        result,
        Err(crate::engine::error::Error::NonLoopbackListen { .. })
    ));
}

#[tokio::test]
async fn event_and_tag_edits_answer_with_the_new_review() {
    let fixture = fixture(&[asset(Vec::new())]);
    let created = Some(r#"{"name":"Trip","start":"2024-07-12","end":"2024-07-12"}"#);
    let (status, review) = send(
        &fixture.app,
        request("POST", "/api/events", Some(ORIGIN), created),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(review["folders"][0]["path"], "2024/2024-07-12_Trip");
    let id = review["folders"][0]["event_id"].as_i64().unwrap();

    let renamed = Some(r#"{"name":"Lisbon","tags":["summer"]}"#);
    let (_, review) = send(
        &fixture.app,
        request("PUT", &format!("/api/events/{id}"), Some(ORIGIN), renamed),
    )
    .await;
    assert_eq!(
        (
            &review["folders"][0]["name"],
            &review["folders"][0]["tags"][0]
        ),
        (&Value::from("Lisbon"), &Value::from("summer"))
    );

    let tags = Some(r#"{"tags":["beach"]}"#);
    let (_, asset) = send(
        &fixture.app,
        request("PUT", "/api/assets/1/tags", Some(ORIGIN), tags),
    )
    .await;
    assert_eq!(asset["tags"][0]["tag"], "beach");

    let (status, _) = send(
        &fixture.app,
        request(
            "POST",
            &format!("/api/events/{id}/merge"),
            Some(ORIGIN),
            Some(&format!(r#"{{"into":{id}}}"#)),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, review) = send(
        &fixture.app,
        request("DELETE", &format!("/api/events/{id}"), Some(ORIGIN), None),
    )
    .await;
    assert_eq!(review["folders"][0]["key"], "day:2024-07-12");

    let failures = [
        (
            "POST",
            "/api/events".to_owned(),
            Some(r#"{"name":"x","start":"2024-07-13","end":"2024-07-12"}"#),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            "PUT",
            format!("/api/events/{id}"),
            renamed,
            StatusCode::NOT_FOUND,
        ),
        (
            "DELETE",
            format!("/api/events/{id}"),
            None,
            StatusCode::NOT_FOUND,
        ),
        (
            "POST",
            "/api/groups/9/accept".to_owned(),
            None,
            StatusCode::NOT_FOUND,
        ),
        (
            "PUT",
            "/api/assets/9/tags".to_owned(),
            tags,
            StatusCode::NOT_FOUND,
        ),
    ];
    for (method, uri, body, expected) in failures {
        let (status, _) = send(&fixture.app, request(method, &uri, Some(ORIGIN), body)).await;
        assert_eq!(status, expected, "{method} {uri}");
    }
}
