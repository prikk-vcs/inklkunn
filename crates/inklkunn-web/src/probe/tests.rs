#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use axum::body::Body;
use axum::http::Request;
use tower::ServiceExt as _;

use super::*;
use crate::config::WebConfig;
use crate::routes::site_with_health;

/// Checks that count how often they are run and answer what the test says.
struct Counting {
    runs: AtomicUsize,
    report: Mutex<Report>,
    /// How long a check takes, in milliseconds.
    takes_ms: u64,
}

impl Counting {
    fn new(report: Report) -> Arc<Self> {
        Arc::new(Counting {
            runs: AtomicUsize::new(0),
            report: Mutex::new(report),
            takes_ms: 0,
        })
    }

    fn says(&self, report: Report) {
        *self.report.lock().unwrap() = report;
    }

    fn runs(&self) -> usize {
        self.runs.load(Ordering::SeqCst)
    }
}

impl Checks for Counting {
    fn run(&self) -> Report {
        self.runs.fetch_add(1, Ordering::SeqCst);
        if self.takes_ms > 0 {
            std::thread::sleep(Duration::from_millis(self.takes_ms));
        }
        *self.report.lock().unwrap()
    }
}

/// A clock the test moves.
fn moved() -> (Arc<AtomicU64>, Clock) {
    let millis = Arc::new(AtomicU64::new(1_000));
    let read = millis.clone();
    (
        millis,
        Arc::new(move || Duration::from_millis(read.load(Ordering::SeqCst))),
    )
}

fn config() -> WebConfig {
    WebConfig::new(
        "127.0.0.1:8080",
        "http://localhost:8080",
        "http://localhost:8081",
    )
    .unwrap()
}

async fn ask(site: &axum::Router) -> (StatusCode, String) {
    let res = site
        .clone()
        .oneshot(
            Request::get("/-/health")
                .header("host", "localhost:8080")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let body = axum::body::to_bytes(res.into_body(), 4096).await.unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

fn site_over(gate: Gate) -> axum::Router {
    site_with_health(&config(), None, Some(Arc::new(gate))).unwrap()
}

const fn report(store: bool, prikk: bool, keys: bool) -> Report {
    Report { store, prikk, keys }
}

/// Criterion 5, each check and each answer: `ok` with `200`; `degraded` with `503` for the store or for prikk; `degraded` with
/// `200` for a wiki's missing key records; and the body is the one word and nothing else, whatever is wrong.
#[tokio::test]
async fn each_check_has_its_answer_and_the_body_is_the_one_word() {
    for (found, status, word) in [
        (report(true, true, true), StatusCode::OK, "ok\n"),
        (
            report(false, true, true),
            StatusCode::SERVICE_UNAVAILABLE,
            "degraded\n",
        ),
        (
            report(true, false, true),
            StatusCode::SERVICE_UNAVAILABLE,
            "degraded\n",
        ),
        (report(true, true, false), StatusCode::OK, "degraded\n"),
        // The store gone and a key missing: the server cannot serve at all, which is the louder answer.
        (
            report(false, true, false),
            StatusCode::SERVICE_UNAVAILABLE,
            "degraded\n",
        ),
    ] {
        let (_, clock) = moved();
        let site = site_over(Gate::new(Counting::new(found), clock, None));
        assert_eq!(ask(&site).await, (status, word.to_owned()), "{found:?}");
    }
}

/// Without a gate (a build that serves no wiki) the answer is the fixed `ok` it always was.
#[tokio::test]
async fn without_a_gate_it_is_the_fixed_ok() {
    let site = site_with_health(&config(), None, None).unwrap();
    assert_eq!(ask(&site).await, (StatusCode::OK, "ok\n".to_owned()));
}

/// The rate, under a flood: a thousand probes at once make one check, and no probe makes another until the answer is ten seconds old.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_flood_of_probes_makes_one_check_and_the_next_waits_for_ten_seconds() {
    let checks = Counting::new(Report::HEALTHY);
    let (millis, clock) = moved();
    let site = site_over(Gate::new(checks.clone(), clock, None));
    let mut all = Vec::new();
    for _ in 0..1_000 {
        let site = site.clone();
        all.push(tokio::spawn(async move { ask(&site).await }));
    }
    for one in all {
        assert_eq!(one.await.unwrap(), (StatusCode::OK, "ok\n".to_owned()));
    }
    assert_eq!(checks.runs(), 1, "a thousand probes, one check");
    // Nine and a half seconds later: still the kept answer.
    millis.fetch_add(9_500, Ordering::SeqCst);
    for _ in 0..50 {
        ask(&site).await;
    }
    assert_eq!(checks.runs(), 1);
    // Ten seconds after the check: the next probe makes the next check, and only one.
    millis.fetch_add(500, Ordering::SeqCst);
    for _ in 0..50 {
        ask(&site).await;
    }
    assert_eq!(checks.runs(), 2);
}

/// The answer kept between checks is the answer of the check: what changed in the meantime is not seen until the next one.
#[tokio::test]
async fn the_answer_is_kept_between_the_checks_and_follows_the_next_one() {
    let checks = Counting::new(Report::HEALTHY);
    let (millis, clock) = moved();
    let site = site_over(Gate::new(checks.clone(), clock, None));
    assert_eq!(ask(&site).await.0, StatusCode::OK);
    checks.says(report(false, true, true));
    millis.fetch_add(3_000, Ordering::SeqCst);
    assert_eq!(ask(&site).await.0, StatusCode::OK, "kept");
    millis.fetch_add(7_000, Ordering::SeqCst);
    assert_eq!(ask(&site).await.0, StatusCode::SERVICE_UNAVAILABLE);
    checks.says(Report::HEALTHY);
    millis.fetch_add(10_000, Ordering::SeqCst);
    assert_eq!(ask(&site).await.0, StatusCode::OK);
    assert_eq!(checks.runs(), 3);
}

/// A check that does not end in its bound is an answer: the store, or prikk, is not answering.
#[tokio::test]
async fn a_check_that_does_not_end_is_the_server_not_answering() {
    let slow = Arc::new(Counting {
        runs: AtomicUsize::new(0),
        report: Mutex::new(Report::HEALTHY),
        takes_ms: 600,
    });
    let (_, clock) = moved();
    let site = site_over(Gate::new(slow, clock, None).with_bound(Duration::from_millis(50)));
    assert_eq!(
        ask(&site).await,
        (StatusCode::SERVICE_UNAVAILABLE, "degraded\n".to_owned())
    );
}

/// The operator is told when the answer changes, once, in a line that names nothing but the three parts.
#[tokio::test]
async fn a_change_of_the_answer_is_one_line_of_the_log_and_the_same_answer_is_none() {
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let into = lines.clone();
    let log: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(move |line: &str| {
        into.lock().unwrap().push(line.to_owned());
    });
    let checks = Counting::new(Report::HEALTHY);
    let (millis, clock) = moved();
    let gate = Arc::new(Gate::new(checks.clone(), clock, Some(log)));
    for _ in 0..3 {
        gate.report().await;
        millis.fetch_add(11_000, Ordering::SeqCst);
    }
    checks.says(report(true, true, false));
    for _ in 0..3 {
        gate.report().await;
        millis.fetch_add(11_000, Ordering::SeqCst);
    }
    let lines = lines.lock().unwrap().clone();
    assert_eq!(
        lines,
        [
            "level=info event=health.ok store=ok prikk=ok keys=ok",
            "level=warn event=health.degraded store=ok prikk=ok keys=missing",
        ]
    );
}
