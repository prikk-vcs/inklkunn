//! The verification check (RFC 003 D-5; RFC 002 D-6; threat model INV-6): ask prikk to verify a wiki's
//! repository, say what came of it in the terms a page chooses its words by, and record it as the wiki's last
//! verification (the badge reads the record, never the page cache).
//!
//! **A check ends in one of three ways, and only the first two are about the repository.** *Verified*: prikk
//! ran every stage and found nothing. *Failed*: prikk ran and found a problem; the stages that did not come out
//! well are named, as data, because a stage name is prikk's and the same everywhere. *Could not be checked
//! now*: prikk did not run to completion (busy, over its memory ceiling, out of time, not installed): this is
//! **not a verdict** and says nothing about the repository, and the driver never turns a memory limit into a
//! failed verification (handoff follow-on IS-7).
//!
//! **A check that could not run never replaces a verdict** (handoff 003, review R1; INT-6). The wiki's record
//! keeps the last verdict (*Verified* or *Failed*, with its time) and, apart from it, the last attempt that
//! could not run; a later verdict clears the attempt, an attempt never touches the verdict. Otherwise a visitor
//! who keeps the heavy pool busy could turn *Verification failed* into *Could not be checked now*, and an
//! acceptance (INT-6) would read the weaker state.
//!
//! **One check per wiki at a time, and a few at a time overall.** A check is claimed before it runs: a second
//! request for a wiki whose check is running is told so ([`Declined::Running`]), more checks than the cap are
//! told the server is busy ([`Declined::Crowded`]), and a check is refused if the last one that ran is under
//! [`MIN_RECHECK_SECS`] old ([`Declined::Recent`]; a recorded time in the future counts as recent). The
//! recency is read **inside** the claim, from the record as it stands, so two requests cannot both pass it.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use inklkunn_prikk::{Storage, StorageError, Unavailable};
use inklkunn_signer::Recover;
use inklkunn_store::{
    ActStore, Attempt, NotRun, RecoveryFlag, RecoveryReason, RootLayout, Verification,
    VerificationState, WikiRecord, WikiStore, record::now_secs,
};

/// A check that ran (or could not run) less than this long ago is not repeated.
pub const MIN_RECHECK_SECS: i64 = 60;

/// How many checks may run at once, over all wikis. `verify` is the longest read there is and its cost grows
/// with the repository, which is known only when it asks the gate for its permit; a count below what the heavy
/// pool can hold keeps a visitor who asks every wiki at once from filling the pool.
pub const CONCURRENT_CHECKS: usize = 2;

/// A stage that did not come out well, as prikk names it. Data, not words: a page shows the name as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageFinding {
    /// prikk's name for the stage (`objects`, `refs`, …).
    pub stage: String,
    /// `failed` or `not_evaluated` (never `evaluated`).
    pub status: String,
}

/// Why a check could not run to completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotChecked {
    /// The server was busy with other work; try again soon.
    Busy,
    /// The check was stopped for want of memory or time; the repository may be larger than the server is set
    /// up to check.
    Limit,
    /// The check could not be started or its answer could not be read: the operator's to look at.
    Unavailable,
}

/// Why a request for a check was turned away **before anything ran**. Nothing is recorded for these: no attempt
/// was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Declined {
    /// A check of this wiki is running now.
    Running,
    /// The last check that ran is under [`MIN_RECHECK_SECS`] old.
    Recent,
    /// The server is already running as many checks as it allows.
    Crowded,
}

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckOutcome {
    /// Every stage ran and found nothing wrong.
    Verified,
    /// A stage found a problem.
    Failed {
        /// The stages that did not come out well, in prikk's order.
        stages: Vec<StageFinding>,
        /// The ids of the retired maintainer keys whose retirement recorded every failure, when that is so (handoff
        /// 004, P2′: the failure is publication trust and nothing else, and every block, ref state and ref update it
        /// names is in what a retirement recorded). Empty otherwise. **It changes no label**: the badge says
        /// *Verification failed* as before (DR-10); the verification page only adds the sentence. It is **stored with
        /// the verdict** (store schema 15, Q5), so the page says it on every load.
        explained_by_retirement: Vec<String>,
        /// Prikk's own verdict passes and **the only thing** that keeps the repository from being verified is received
        /// history that is not verified (prikk 0.60.0's `received_unadopted[]`: history from another wiki, signed by a key
        /// this wiki has not adopted). `false` when any condition of the verdict fails (the stages say which), and for a
        /// check that could not read the repository at all. It changes no label (the badge says *Verification failed*); it is
        /// what lets the page and the operator say why. **Not stored** (the store's schema holds no such reason): it is
        /// said with the result of the check that found it.
        only_received_history_unverified: bool,
    },
    /// The check did not run to completion. Not a verdict, and the last verdict stands.
    CouldNotBeChecked(NotChecked),
    /// The request was turned away before a check began.
    Declined(Declined),
}

/// A finished check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    /// What it found.
    pub outcome: CheckOutcome,
    /// When (Unix seconds).
    pub at: i64,
    /// Whether the wiki's record now says so. `false` when the store failed; the page then says what was
    /// found now and the badge keeps the record it had. Meaningful only when [`Checked::ran`].
    pub recorded: bool,
    /// What went wrong, for the operator's log only; never shown to a reader.
    pub operator: Option<String>,
}

impl Checked {
    /// Did a check start? `false` for a request that was [`Declined`]: nothing ran and nothing was recorded.
    pub fn ran(&self) -> bool {
        !matches!(self.outcome, CheckOutcome::Declined(_))
    }
}

/// Who can say that a failed check is made of what a key retirement recorded (handoff 004, P2′): the signer, read-only
/// and with no keys, through [`Recover::verify_after_retirement`].
pub trait RetirementReader: Send + Sync {
    /// The ids of the retired maintainer keys whose recorded findings the wiki's failure is made of, or nothing: when
    /// it is not a retirement's failure, when there is none, and when it cannot be told.
    fn explained_by(&self, wiki: &inklkunn_store::WikiId) -> Vec<String>;
}

impl<T: Recover + ?Sized> RetirementReader for T {
    fn explained_by(&self, wiki: &inklkunn_store::WikiId) -> Vec<String> {
        match self.verify_after_retirement(wiki) {
            Ok(Some(excuse)) => excuse.keys,
            Ok(None) | Err(_) => Vec::new(),
        }
    }
}

/// Runs the check.
pub struct Verifier {
    storage: Arc<dyn Storage>,
    wikis: Arc<dyn WikiStore>,
    layout: RootLayout,
    clock: fn() -> i64,
    cap: usize,
    running: Mutex<BTreeSet<String>>,
    /// The signer, asked (read-only, no keys) whether a failure is a retirement's; set once, when there is a signer.
    retirements: OnceLock<Arc<dyn RetirementReader>>,
    /// Where a wiki whose format marker is damaged or unknown is flagged *needs recovery* (maintenance M17); set once.
    flags: OnceLock<Arc<dyn ActStore>>,
}

/// A claim on one wiki's check, given back when it is dropped (also when the check panics).
struct Claim<'a> {
    running: &'a Mutex<BTreeSet<String>>,
    id: String,
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.id);
    }
}

impl std::fmt::Debug for Verifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Verifier")
    }
}

impl Verifier {
    /// A verifier over `storage` for the wikis under `layout`, recording into `wikis`.
    pub fn new(storage: Arc<dyn Storage>, wikis: Arc<dyn WikiStore>, layout: RootLayout) -> Self {
        Verifier {
            storage,
            wikis,
            layout,
            clock: now_secs,
            cap: CONCURRENT_CHECKS,
            running: Mutex::new(BTreeSet::new()),
            retirements: OnceLock::new(),
            flags: OnceLock::new(),
        }
    }

    /// Flag a wiki *needs recovery* in `acts` when a check meets a format marker that is damaged or unknown (M17), or a
    /// report that says the trust chain is damaged (M0-7): nothing is written to such a repository, and recovery is the
    /// operator's way to what to do. Set once; a later call changes nothing. Without it the check still records the
    /// failed verdict.
    pub fn flag_format_markers_in(&self, acts: Arc<dyn ActStore>) {
        let _ = self.flags.set(acts);
    }

    /// Ask `signer` whether a failed check is made of what a key retirement recorded, to say so beside the result
    /// (handoff 004, P2′). Set once, after the signer is open; a later call changes nothing. Without it a failed check
    /// is reported as it always was.
    pub fn explain_retirements_with(&self, reader: Arc<dyn RetirementReader>) {
        let _ = self.retirements.set(reader);
    }

    /// The same, allowing `cap` checks at once (at least one).
    #[must_use]
    pub fn with_concurrency(mut self, cap: usize) -> Self {
        self.cap = cap.max(1);
        self
    }

    /// The same, reading the time from `clock` (tests pin it).
    #[must_use]
    pub fn with_clock(mut self, clock: fn() -> i64) -> Self {
        self.clock = clock;
        self
    }

    fn claim(&self, wiki: &WikiRecord) -> Result<Claim<'_>, Declined> {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        let id = wiki.id.as_str().to_owned();
        if running.contains(&id) {
            return Err(Declined::Running);
        }
        if running.len() >= self.cap {
            return Err(Declined::Crowded);
        }
        running.insert(id.clone());
        Ok(Claim {
            running: &self.running,
            id,
        })
    }

    /// Verify the wiki's repository now and record the outcome. **Blocks** the calling thread (prikk's
    /// `verify` is the longest read there is); an async caller runs it on a blocking thread. A request that
    /// cannot be served now comes back [`CheckOutcome::Declined`] with nothing recorded.
    pub fn check(&self, wiki: &WikiRecord) -> Checked {
        self.run_check(wiki, true)
    }

    /// [`Verifier::check`] without the recency rule: a check is taken even if the last one ran a moment ago. For the
    /// operator at the host, after a change that makes the last verdict untrue (a key retirement ended or given up,
    /// handoff 004, W6); a visitor's request never takes this way. One check per wiki at a time and the cap on checks
    /// still hold.
    pub fn check_unthrottled(&self, wiki: &WikiRecord) -> Checked {
        self.run_check(wiki, false)
    }

    fn run_check(&self, wiki: &WikiRecord, throttled: bool) -> Checked {
        let declined = |why| Checked {
            outcome: CheckOutcome::Declined(why),
            at: (self.clock)(),
            recorded: false,
            operator: None,
        };
        let claim = match self.claim(wiki) {
            Ok(claim) => claim,
            Err(why) => return declined(why),
        };
        // The record as it stands now, read inside the claim: a check that finished a moment ago is in it.
        let current = self.wikis.get(&wiki.id).unwrap_or_else(|_| wiki.clone());
        if throttled && is_recent(&current, (self.clock)()) {
            return declined(Declined::Recent);
        }
        let result = self.storage.verify(&self.layout.repo_dir(&wiki.id));
        let at = (self.clock)();
        // A trust chain prikk says is damaged (M0-7): no writer trusts it and nothing repairs it by itself. Recovery
        // stops at `doctor-trouble`.
        let damaged_chain = matches!(&result, Ok(report) if report.trust_chain_is_damaged());
        // A format marker that is damaged or unknown (M17): no prikk opens the repository, so the last verdict cannot
        // stand and the wiki is flagged for recovery, which stops at `format-marker` and names the runbook. A flag that
        // is already there stays as it is (the first reason stays). The reason is `Interrupted`, the store's one reason for
        // a flag whose act is not known (a reason of its own would be a schema change); the plan says so (M20).
        if (damaged_chain || matches!(result, Err(StorageError::FormatMarker { .. })))
            && let Some(acts) = self.flags.get()
            && !matches!(acts.recovery_flag(&wiki.id), Ok(Some(_)))
        {
            let _ = acts.set_recovery_flag(&RecoveryFlag {
                wiki: wiki.id.clone(),
                reason: RecoveryReason::Interrupted,
                act: None,
                since: at,
            });
        }
        // A report that names received history that is not verified (T-4) is not a retirement's failure, whatever the
        // signer says of the publication-trust findings: no retirement records that history, so the badge must not
        // blame the retired key for it.
        let names_received_history =
            matches!(&result, Ok(report) if report.received_history_is_unverified());
        let (mut outcome, operator) = classify(result);
        if let CheckOutcome::Failed {
            explained_by_retirement,
            ..
        } = &mut outcome
            && !names_received_history
            && !damaged_chain
            && let Some(reader) = self.retirements.get()
        {
            *explained_by_retirement = reader.explained_by(&wiki.id);
        }
        let recorded = match &outcome {
            CheckOutcome::Verified => self.verdict(wiki, VerificationState::Verified, at, &[]),
            CheckOutcome::Failed {
                explained_by_retirement,
                ..
            } => self.verdict(wiki, VerificationState::Failed, at, explained_by_retirement),
            CheckOutcome::CouldNotBeChecked(why) => self
                .wikis
                .record_attempt(
                    &wiki.id,
                    Attempt {
                        at,
                        why: match why {
                            NotChecked::Busy => NotRun::Busy,
                            NotChecked::Limit => NotRun::Limit,
                            NotChecked::Unavailable => NotRun::Unavailable,
                        },
                    },
                )
                .is_ok(),
            CheckOutcome::Declined(_) => false,
        };
        drop(claim);
        Checked {
            outcome,
            at,
            recorded,
            operator,
        }
    }

    /// Store the verdict **with** the retired keys that explain it (Q5), in one write: the explanation is the verdict's
    /// own, a passing verdict has none, and a later verdict replaces it.
    fn verdict(
        &self,
        wiki: &WikiRecord,
        state: VerificationState,
        at: i64,
        explained_by: &[String],
    ) -> bool {
        let verdict = Verification {
            state,
            at: Some(at),
        };
        // An explanation the store will not keep (not key ids) never costs the verdict itself.
        self.wikis
            .set_verification_explained(&wiki.id, verdict, explained_by)
            .or_else(|_| self.wikis.set_verification(&wiki.id, verdict))
            .is_ok()
    }
}

/// Did a check run, or fail to, less than [`MIN_RECHECK_SECS`] ago? An attempt that was only turned away by
/// the gate (*busy*) cost nothing and does not count; a time in the future (a clock set back) counts as recent.
fn is_recent(wiki: &WikiRecord, now: i64) -> bool {
    let attempt = wiki
        .last_attempt
        .filter(|a| a.why != NotRun::Busy)
        .map(|a| a.at);
    wiki.verification
        .at
        .into_iter()
        .chain(attempt)
        .any(|at| now - at < MIN_RECHECK_SECS)
}

fn classify(
    result: Result<inklkunn_prikk::Verification, StorageError>,
) -> (CheckOutcome, Option<String>) {
    match result {
        Ok(report) if report.all_verified() => (CheckOutcome::Verified, None),
        Ok(report) => (
            CheckOutcome::Failed {
                stages: report
                    .stages
                    .iter()
                    .filter(|s| s.status != "evaluated")
                    .map(|s| StageFinding {
                        stage: s.stage.clone(),
                        status: s.status.clone(),
                    })
                    .collect(),
                explained_by_retirement: Vec::new(),
                only_received_history_unverified: report.verdict.ok
                    && report.received_history_is_unverified(),
            },
            report.trust_chain_is_damaged().then(|| {
                "prikk says this repository's trust chain is damaged (PRIKK-TRUST-CHAIN-BROKEN): no writer trusts it and nothing repairs it by itself; `prikk doctor` in the repository says what was found and the way out".to_owned()
            }),
        ),
        // The marker is damaged or unknown: the repository does not verify, whatever the last verdict said. The failure
        // names no stage (none ran); the operator's text says what it is and what to compare.
        Err(e @ StorageError::FormatMarker { .. }) => (
            CheckOutcome::Failed {
                stages: Vec::new(),
                explained_by_retirement: Vec::new(),
                only_received_history_unverified: false,
            },
            Some(e.to_string()),
        ),
        Err(e) => {
            let why = match &e {
                StorageError::Unavailable {
                    reason: Unavailable::Busy,
                    ..
                } => NotChecked::Busy,
                StorageError::Unavailable {
                    reason:
                        Unavailable::CeilingExceeded { .. }
                        | Unavailable::TimedOut { .. }
                        | Unavailable::OutputExceeded,
                    ..
                }
                | StorageError::TooLarge { .. } => NotChecked::Limit,
                _ => NotChecked::Unavailable,
            };
            (CheckOutcome::CouldNotBeChecked(why), Some(e.to_string()))
        }
    }
}

#[cfg(test)]
mod tests;
