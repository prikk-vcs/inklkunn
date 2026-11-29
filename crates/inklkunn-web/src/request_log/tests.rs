#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::Mutex;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

use super::*;
use crate::logline::is_request_line;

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

/// A router of two routes, built the way `routes.rs` builds the real ones (it is built there: a test may not register routes).
fn router(sink: Sink) -> Router {
    crate::routes::request_log_test_router(sink)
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
        end.contains(" method=GET route=/{slug}/-/thing/{id} status=200 ms="),
        "{end}"
    );
    for line in &lines {
        for planted in ["secret-wiki", "PLANTED"] {
            assert!(!line.contains(planted), "{planted} in {line}");
        }
    }
}

/// N-16: the line names the method, as a word of the log's own; **a method the log has no word for is `other`, and the client's token
/// is never written**.
#[tokio::test]
async fn the_line_names_the_method_and_a_method_of_the_clients_own_making_is_other() {
    let (captured, sink) = sink();
    for method in ["POST", "DELETE", "PLANTED-METHOD"] {
        router(sink.clone())
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri("/w/-/thing/1")
                    .body(Body::empty())
                    .expect("a request"),
            )
            .await
            .expect("an answer");
    }
    let lines = captured.lock().expect("lines").clone();
    let ends: Vec<&String> = lines.iter().filter(|l| is_request_line(l)).collect();
    assert_eq!(ends.len(), 3, "{lines:?}");
    for (end, word) in ends.iter().zip(["POST", "DELETE", "other"]) {
        assert!(end.contains(&format!(" method={word} route=")), "{end}");
    }
    for line in &lines {
        assert!(!line.contains("PLANTED"), "{line}");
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
    assert!(
        only.contains("method=GET route=unmatched status=404"),
        "{only}"
    );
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
