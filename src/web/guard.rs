// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! The checks that keep other sites from driving the review page through a browser: a Host check
//! against DNS rebinding, and an Origin check against cross-site writes.

use std::net::SocketAddr;

use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::web::App;

/// Answers 421 Misdirected Request unless the Host header is `localhost` or `127.0.0.1` with the
/// listen port; answers 403 Forbidden to a write without the page's own Origin.
pub async fn check(State(app): State<App>, request: Request, next: Next) -> Response {
    let listen = app.listen;
    if !header_in(request.headers(), &header::HOST, &allowed_hosts(listen)) {
        return StatusCode::MISDIRECTED_REQUEST.into_response();
    }
    let writes = !matches!(*request.method(), Method::GET | Method::HEAD);
    if writes && !header_in(request.headers(), &header::ORIGIN, &allowed_origins(listen)) {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(request).await
}

fn allowed_hosts(listen: SocketAddr) -> [String; 2] {
    let port = listen.port();
    [format!("localhost:{port}"), format!("127.0.0.1:{port}")]
}

fn allowed_origins(listen: SocketAddr) -> [String; 2] {
    allowed_hosts(listen).map(|host| format!("http://{host}"))
}

/// Whether `headers` has exactly one `name` header, equal to one of `allowed` ignoring ASCII case.
fn header_in(headers: &HeaderMap, name: &HeaderName, allowed: &[String]) -> bool {
    let mut values = headers.get_all(name).iter();
    match (values.next(), values.next()) {
        (Some(value), None) => value.to_str().is_ok_and(|value| {
            allowed
                .iter()
                .any(|allowed| allowed.eq_ignore_ascii_case(value))
        }),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn headers(name: &HeaderName, values: &[&str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append(name, HeaderValue::from_str(value).unwrap());
        }
        headers
    }

    #[test]
    fn only_the_loopback_names_with_the_port_are_allowed() {
        let listen = SocketAddr::from(([127, 0, 0, 1], 8341));
        let cases = [
            (&["127.0.0.1:8341"][..], true),
            (&["LOCALHOST:8341"], true),
            (&["127.0.0.1"], false),
            (&["127.0.0.1:8342"], false),
            (&["evil.example:8341"], false),
            (&[], false),
            (&["localhost:8341", "localhost:8341"], false),
        ];
        for (values, expected) in cases {
            assert_eq!(
                header_in(
                    &headers(&header::HOST, values),
                    &header::HOST,
                    &allowed_hosts(listen)
                ),
                expected,
                "{values:?}"
            );
        }
        assert!(header_in(
            &headers(&header::ORIGIN, &["http://localhost:8341"]),
            &header::ORIGIN,
            &allowed_origins(listen)
        ));
        assert!(!header_in(
            &headers(&header::ORIGIN, &["http://evil.example"]),
            &header::ORIGIN,
            &allowed_origins(listen)
        ));
    }
}
