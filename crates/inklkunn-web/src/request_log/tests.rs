#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::Mutex;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::middleware::from_fn;
use axum::routing::get;
use tower::ServiceExt;

use super::*;
use crate::logline::{Line, blocking, is_request_line};

type Captured = Arc<Mutex<Vec<String>>>;

fn sink() -> (Captured, Sink) {
    let captured: Captured = Arc::new(Mutex::new(Vec::new()));
    let into = captured.clone();
    (
        captured,
        Arc::new(move |line: &str| {
            into.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(line.to_owned());
        }),
    )
}

/// A router of two routes, built the way `routes.rs` builds the real ones: `named` on each route, `traced` outside.
fn router(sink: Sink) -> Router {
    let write_a_line = {
        let sink = sink.clone();
        move || {
            let sink = sink.clone();
            async move {
                // On the task, and on a blocking thread: both are the request's.
                Line::warn("test.on_task").emit(&*sink);
                let _ = blocking(move || Line::warn("test.on_thread").emit(&*sink)).await;
                "done"
            }
        }
    };
    Router::new()
        .route(
            "/{slug}/-/thing/{id}",
            get(write_a_line).layer(from_fn(|req, next| {
                named("/{slug}/-/thing/{id}", req, next)
            })),
        )
        .layer(from_fn(move |req, next| {
            let sink = Some(sink.clone());
            traced(sink, req, next)
        }))
}

async fn get_at(router: Router, uri: &str) -> StatusCode {
    router
        .oneshot(
            Request::builder()
                .uri(uri)
                .body(Body::empty())
                .expect("a request"),
        )
        .await
        .expect("an answer")
        .status()
}

#[tokio::test]
async fn a_request_leaves_one_line_with_its_route_pattern_its_status_and_its_time() {
    let (captured, sink) = sink();
    let status = get_at(
        router(sink),
        "/secret-wiki/-/thing/PLANTED-ID?sig=PLANTED-SIG&exp=1",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let lines = captured.lock().expect("lines").clone();
    let end = lines
        .iter()
        .find(|l| is_request_line(l))
        .unwrap_or_else(|| panic!("no request line in {lines:?}"));
    assert!(
        end.contains("route=/{slug}/-/thing/{id} status=200 ms="),
        "{end}"
    );
    for line in &lines {
        for planted in ["secret-wiki", "PLANTED"] {
            assert!(!line.contains(planted), "{planted} in {line}");
        }
    }
}

#[tokio::test]
async fn a_request_no_route_took_is_unmatched_and_its_address_is_not_logged() {
    let (captured, sink) = sink();
    let status = get_at(router(sink), "/nothing/PLANTED-PATH?q=PLANTED-QUERY").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let lines = captured.lock().expect("lines").clone();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let only = lines.first().expect("a line");
    assert!(only.contains("route=unmatched status=404"), "{only}");
    assert!(!only.contains("PLANTED"), "{only}");
}

#[tokio::test]
async fn every_line_of_one_request_carries_its_id_on_the_task_and_on_a_blocking_thread() {
    let (captured, sink) = sink();
    get_at(router(sink.clone()), "/a/-/thing/1").await;
    get_at(router(sink), "/b/-/thing/2").await;
    let lines = captured.lock().expect("lines").clone();
    let ids = |event: &str| -> Vec<String> {
        lines
            .iter()
            .filter(|l| l.contains(event))
            .filter_map(|l| {
                l.split(' ')
                    .find_map(|part| part.strip_prefix("request=").map(str::to_owned))
            })
            .collect()
    };
    let (task, thread, end) = (
        ids("test.on_task"),
        ids("test.on_thread"),
        ids("event=request "),
    );
    assert_eq!(
        (task.len(), thread.len(), end.len()),
        (2, 2, 2),
        "{lines:?}"
    );
    // Per request, the three ids are one; across the two requests, they differ.
    let mut grouped: Vec<(String, String, String)> = Vec::new();
    for ((a, b), c) in task.into_iter().zip(thread).zip(end) {
        grouped.push((a, b, c));
    }
    for (a, b, c) in &grouped {
        assert!(a == b && b == c, "{grouped:?}");
    }
    assert_ne!(
        grouped.first().map(|g| g.0.clone()),
        grouped.get(1).map(|g| g.0.clone())
    );
}
