//! The liveness probe (`/-/health`): one word for the operator's proxy. It serves no wiki data and no page, so it has no language and
//! no layout; the word is machine-facing text, not a sentence a person reads. **It says `ok` or `degraded` to anyone, and nothing
//! more** (RFC 012 D-5; threat model C-19c): no wiki, no path, no count; the detail is the operator's, in `inklkunn status` and the log.
//!
//! **What it checks**, through [`Checks`] (the binary says how): the store answers, prikk runs at the floor or above, and the key store
//! holds the records of every wiki.
//!
//! **What the answers are.** `ok` is `200`. `degraded` is `503` **only when the server cannot serve at all**: the store does not
//! answer, or prikk cannot run. A wiki that is missing its key records is `degraded` with `200`, because this is the proxy's liveness
//! probe: one wiki must never make an orchestrator restart, or a proxy drop, a server whose other wikis are fine.
//!
//! **Anyone polling it can never make the server start a process**: the checks are made by one task at most once every ten seconds
//! ([`INTERVAL`]), the answer is kept between them, and a request that arrives while a check runs waits for that check and takes its
//! answer. A check that does not end in [`BOUND`] is an answer too: the store, or prikk, is not answering.

use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::logline::Line;
use crate::logline::vocabulary::{event, field};
use crate::pages::PageState;

/// How often at most the checks are made.
pub const INTERVAL: Duration = Duration::from_secs(10);

/// How long one check may take before the answer is that what it asked is not answering.
pub const BOUND: Duration = Duration::from_secs(5);

/// What the checks found: each part is `true` when it is as it should be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    /// The store answered.
    pub store: bool,
    /// prikk runs, at the floor or above.
    pub prikk: bool,
    /// The key store holds the records of every wiki.
    pub keys: bool,
}

impl Report {
    /// Nothing is wrong.
    pub const HEALTHY: Report = Report {
        store: true,
        prikk: true,
        keys: true,
    };

    /// What a check that did not end in time found: the store and prikk are not answering.
    const UNANSWERED: Report = Report {
        store: false,
        prikk: false,
        keys: true,
    };

    /// The status and the one word.
    pub const fn answer(self) -> (StatusCode, &'static str) {
        if !self.store || !self.prikk {
            (StatusCode::SERVICE_UNAVAILABLE, "degraded\n")
        } else if !self.keys {
            (StatusCode::OK, "degraded\n")
        } else {
            (StatusCode::OK, "ok\n")
        }
    }
}

/// How the binary looks at the store, prikk and the keys. Blocking: it is run on a blocking thread.
pub trait Checks: Send + Sync + 'static {
    /// Look now.
    fn run(&self) -> Report;
}

/// The operator's log, as the gate says what changed to it.
pub type Log = Arc<dyn Fn(&str) + Send + Sync>;

/// A reading of the monotonic clock: how long since some fixed moment of the process. What the gate spaces its checks by (a test
/// gives it its own).
pub type Clock = Arc<dyn Fn() -> Duration + Send + Sync>;

/// The clock of the process: time since this call.
pub fn process_clock() -> Clock {
    let origin = std::time::Instant::now();
    Arc::new(move || origin.elapsed())
}

/// The kept answer of the checks, and the one task that makes them.
pub struct Gate {
    checks: Arc<dyn Checks>,
    clock: Clock,
    bound: Duration,
    log: Option<Log>,
    /// When the kept answer was made and what it is. Held across a check, so that requests that arrive during one wait for it.
    kept: tokio::sync::Mutex<Option<(Duration, Report)>>,
}

impl std::fmt::Debug for Gate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Gate")
    }
}

impl Gate {
    /// A gate over `checks`, spaced by `clock`. `log` hears when the answer changes.
    pub fn new(checks: Arc<dyn Checks>, clock: Clock, log: Option<Log>) -> Self {
        Gate {
            checks,
            clock,
            bound: BOUND,
            log,
            kept: tokio::sync::Mutex::new(None),
        }
    }

    /// The same, with a check that does not end in `bound` taken for an answer that nothing is answering (a test's short one).
    #[must_use]
    pub fn with_bound(mut self, bound: Duration) -> Self {
        self.bound = bound;
        self
    }

    /// The answer: the kept one when it is younger than [`INTERVAL`], else the result of a check made now.
    pub async fn report(&self) -> Report {
        let mut kept = self.kept.lock().await;
        let now = (self.clock)();
        if let Some((at, report)) = *kept
            && now.saturating_sub(at) < INTERVAL
        {
            return report;
        }
        let checks = self.checks.clone();
        let made =
            tokio::time::timeout(self.bound, crate::logline::blocking(move || checks.run())).await;
        let report = match made {
            Ok(Some(report)) => report,
            Ok(None) | Err(_) => Report::UNANSWERED,
        };
        let before = kept.map(|(_, report)| report);
        // Stamped when the check ended: a slow one does not shorten the quiet after it.
        *kept = Some(((self.clock)(), report));
        if before != Some(report) {
            self.said(report);
        }
        report
    }

    /// Say what changed, to the operator's log.
    fn said(&self, report: Report) {
        let Some(log) = &self.log else {
            return;
        };
        let word = |ok: bool| if ok { field::OK } else { field::DOWN };
        let line = if report == Report::HEALTHY {
            Line::info(event::HEALTH_OK)
        } else {
            Line::warn(event::HEALTH_DEGRADED)
        };
        line.word(field::STORE, word(report.store))
            .word(field::PRIKK, word(report.prikk))
            .word(
                field::KEYS,
                if report.keys {
                    field::OK
                } else {
                    field::MISSING
                },
            )
            .emit(&**log);
    }
}

/// `GET /-/health`: `ok`, or `degraded` (see the module). With no gate (a build that serves no wiki) it is the fixed `ok`.
pub(crate) async fn health(State(state): State<PageState>) -> Response {
    let report = match &state.health {
        Some(gate) => gate.report().await,
        None => Report::HEALTHY,
    };
    report.answer().into_response()
}

#[cfg(test)]
mod tests;
