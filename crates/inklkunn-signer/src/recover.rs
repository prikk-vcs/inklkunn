//! `Recover`: the signer's recovery operations, and the read-only witnesses recovery plans from (RFC 004 D-7; internal
//! design CON-4, WR-8; handoff 004 T5; threat model C-1b, INV-7).
//!
//! **Recovery is bound to a recorded act, as an acceptance is.** [`Recover`] has seven operations: `seal` alone (complete
//! a queued patch), `seal` once more to finish the cleanup of a publication a killed `seal` left (prikk's own
//! recommendation; handoff 004, P15), `ref complete` to finish the publication of a block a `seal` made and was killed
//! before it appended the ref log (prikk's own recommendation; maintenance M61), `ref complete` to finish the publication of a view a killed `branch create` left
//! (prikk's own recommendation for that; handoff 005 K4), `doctor --discard-damaged-commits`, `unlock --lock <path>` for the locks an
//! acceptance leaves, and putting a worktree back to its baseline. None takes a seed, a key directory or a prikk argument. Each is given a
//! [`RecoveryToken`], an id, and nothing else; the signer reads the record the id names itself, through its
//! [`AcceptanceLedger`](crate::AcceptanceLedger), and refuses unless the record is the wiki's, still open, and **names
//! this very operation** ([`RecoveryOp`]). The plan the record holds was written by the service before it asked, so a
//! caller cannot invent what the signer is bound to. Sealing is further bound to the acceptance (or system act) whose
//! change is queued: the queued patch's message, files and base must be the ones that record describes.
//!
//! **Recovery never runs without the wiki's write lease.** Every operation refuses ([`RecoverError::NoLease`]) unless the
//! calling thread has been lent the lease ([`WriteLease::scope`](crate::WriteLease::scope)); none takes the wiki's lock
//! itself. A recovery that could race an acceptance is a second writer.
//!
//! **A lock's liveness is decided by inklkunn's lease record, never by prikk's process check** (ledger PL-8): prikk
//! records only the writer's process id, and inside the sandbox's PID namespace that number means nothing. The
//! lock listing's `liveness` line is read and kept for the record, and nothing here looks at it. What clears a lock is
//! the recorded act, which the service wrote only after it held the lease and found no live holder.
//!
//! [`Witnesses`] is the keyless, read-only side: `doctor` and the lock listing, in prikk's text, read by strict readers
//! ([`text`]) that refuse a shape they do not know.

use std::ffi::OsString;

use inklkunn_prikk::sandbox::Sandbox;
use inklkunn_store::{RootLayout, WikiId};

use crate::accept::{AcceptanceToken, ViewCreationAct};
pub use crate::signer::retirement::RetirementExcuse;
use crate::writes::{SignerError, Writes};

pub mod text;

pub use text::{
    ACCEPTANCE_LOCK_KINDS, CompletionPlan, Diagnostic, Discarded, DoctorReport, HeldLock,
    POINTER_LEADS_LOG_CODE, Severity, parse_completion_plan, parse_doctor_output,
    parse_unlock_output,
};

/// The id of a recorded recovery act. Holding one proves nothing by itself: the signer re-reads the record the id
/// names and refuses unless it is the wiki's, open, and names the operation asked for.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RecoveryToken(String);

impl RecoveryToken {
    /// Name a recovery act.
    pub fn new(record_id: impl Into<String>) -> Self {
        RecoveryToken(record_id.into())
    }

    /// The record id.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One thing a recorded recovery act allows the signer to do. The service writes the list into the act's record
/// (its plan) before it asks; the signer does an operation only if it is in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryOp {
    /// Seal the one queued patch that is the change of the acceptance (or system act) `acceptance` names, on `view`.
    SealQueued {
        /// The acceptance or system act, as the token names it.
        acceptance: String,
        /// The view (`heads/<name>`).
        view: String,
    },
    /// Run `seal` once more for `view`, because a `seal` published the block that is the change of the acceptance (or
    /// system act) `acceptance` and was killed before it drained the queue (`doctor`: exactly
    /// `PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING`, whose recommendation this is). No block is made.
    CompletePublication {
        /// The acceptance or system act, as the token names it.
        acceptance: String,
        /// The view (`heads/<name>`).
        view: String,
    },
    /// Run `prikk ref complete <view>` once, because a `seal` for `view` published the block that is the change of the
    /// acceptance (or system act) `acceptance` — it moved the ref's pointer — and was killed before it appended the ref
    /// log (`doctor`: exactly `PRIKK-VERIFY-REF-POINTER-LEADS-LOG`, whose recommendation this is; maintenance M61). It
    /// appends the one signed record the interrupted publication lacked; no block is made. The cleanup of the queue is
    /// the step [`RecoveryOp::CompletePublication`], which comes after it.
    CompleteRefPublication {
        /// The acceptance or system act, as the token names it.
        acceptance: String,
        /// The view (`heads/<name>`).
        view: String,
    },
    /// Run `prikk ref complete <view>` once, because a `branch create` for `view`, made for the recorded view creation
    /// `creation`, was killed after it published the ref's pointer and before it appended the ref log (`doctor`:
    /// exactly `PRIKK-VERIFY-REF-POINTER-LEADS-LOG`, whose recommendation this is; handoff 005 K4). It appends the
    /// one signed record the interrupted publication lacked; no block is made.
    CompleteViewCreation {
        /// The view-creation act, as the [`ViewCreationAct`] names it.
        creation: String,
        /// The view (`heads/<name>`).
        view: String,
    },
    /// `doctor --discard-damaged-commits`: remove an acknowledged commit the active WAL no longer holds soundly.
    DiscardDamaged,
    /// `prikk uncommit <patch>` (prikk 0.57.0, ledger PK-43): take the one queued patch `patch` back, on purpose. It is
    /// sound and matches no recorded act, and **a person confirmed this patch by its id**; the plan records which.
    DiscardQueued {
        /// The patch, 64 lower-case hex characters.
        patch: String,
    },
    /// Clear these locks (absolute paths as `unlock` lists them), each of a kind an acceptance leaves.
    ClearLocks {
        /// The lock files.
        paths: Vec<String>,
    },
    /// Put the worktree of `view` back to what the tip says.
    RestoreWorktree {
        /// The view (`heads/<name>`).
        view: String,
    },
}

/// What the ledger says a recorded recovery act is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryFacts {
    /// The wiki the act is for.
    pub wiki: WikiId,
    /// What the act allows.
    pub ops: Vec<RecoveryOp>,
}

impl RecoveryFacts {
    /// Does the act allow `op`? A lock-clearing is allowed when every lock it names is one the plan named.
    pub fn allows(&self, op: &RecoveryOp) -> bool {
        match op {
            RecoveryOp::ClearLocks { paths } => paths.iter().all(|p| {
                self.ops.iter().any(|o| {
                    matches!(o, RecoveryOp::ClearLocks { paths: planned } if planned.contains(p))
                })
            }),
            other => self.ops.contains(other),
        }
    }
}

/// Why a recovery operation did not happen (or did not complete). **Each variant says what state the repository is
/// in**; the text is for operators.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoverError {
    /// The act is not recorded, is not open, is another wiki's, or does not allow this operation (or the
    /// acceptance it is bound to is not pending). Nothing was done.
    NotRecorded,
    /// The wiki's write lease is not held by this thread. Nothing was done.
    NoLease,
    /// The repository does not hold what the record says it should (a queued patch that is another change, a tip that
    /// moved, a lock of a kind an acceptance does not leave, a worktree that will not come clean). Nothing was done,
    /// or what was done is said. The text names the rule, never a path.
    DoesNotMatch(String),
    /// prikk refused, and said why (operator text). Nothing is known to have changed.
    Refused(String),
    /// The call could not run to completion, or its output could not be read.
    Unavailable(String),
    /// A call was stopped by its memory ceiling (threat model C-9a): not a refusal.
    CeilingExceeded {
        /// The prikk verb.
        verb: String,
        /// The ceiling it ran under, in bytes.
        bytes: u64,
    },
    /// The call completed, but the temporary directory of decrypted keys could not be removed.
    SeedsNotRemoved,
    /// A change to the wiki's keys was begun and is not finished, so nothing new is sealed (handoff 004, W1): one
    /// sentence naming `inklkunn wiki keys finish-retirement <wiki>`. Nothing was done.
    RetirementUnfinished(String),
}

impl std::fmt::Display for RecoverError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RecoverError::NotRecorded => write!(
                f,
                "the recovery act is not recorded for this operation; nothing was done"
            ),
            RecoverError::NoLease => write!(
                f,
                "recovery runs only under the wiki's write lease, which is not held; nothing was done"
            ),
            RecoverError::DoesNotMatch(why) => {
                write!(f, "the repository is not as the record says: {why}")
            }
            RecoverError::Refused(m) => write!(f, "prikk refused: {m}"),
            RecoverError::Unavailable(m) => {
                write!(f, "the operation could not run to completion: {m}")
            }
            RecoverError::CeilingExceeded { verb, bytes } => write!(
                f,
                "`{verb}` was stopped by its memory ceiling ({bytes} bytes); it is not refused and not failed"
            ),
            RecoverError::SeedsNotRemoved => write!(
                f,
                "the call completed but a temporary directory of decrypted keys could not be removed; \
                 remove the directories named `inklkunn-seeds-*` under the seed directory"
            ),
            RecoverError::RetirementUnfinished(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for RecoverError {}

impl From<SignerError> for RecoverError {
    fn from(e: SignerError) -> Self {
        match e {
            SignerError::Refused(m) => RecoverError::Refused(m),
            // inklkunn's own sentence (M0-5): not said to be prikk's.
            e @ (SignerError::CurrentBranchClosed { .. } | SignerError::ViewClosed { .. }) => {
                RecoverError::Unavailable(e.to_string())
            }
            // inklkunn's own sentence with the way out (P66-2): what recovery was to seal stays queued.
            e @ SignerError::HistoryNotTrusted { .. } => RecoverError::Unavailable(format!(
                "{e}; what was queued stays queued, and recovery seals it once a prikk that writes this wiki runs"
            )),
            // P66-5: no prikk is named as a way out.
            e @ (SignerError::HistoryUnexplained { .. } | SignerError::HistoryUnchecked { .. }) => {
                RecoverError::Unavailable(format!("{e}; what was queued stays queued"))
            }
            SignerError::CeilingExceeded { verb, bytes } => {
                RecoverError::CeilingExceeded { verb, bytes }
            }
            SignerError::SeedsNotRemoved => RecoverError::SeedsNotRemoved,
            other => RecoverError::Unavailable(other.to_string()),
        }
    }
}

/// The signer's recovery operations. Every one needs the wiki's write lease lent to the calling thread and a recorded
/// act that names it (see the module documentation).
pub trait Recover: Send + Sync {
    /// Seal the one queued patch of `wiki`, which must be the change the pending acceptance (or system act)
    /// `acceptance` describes: its message, its base, and its files, to the digest. `commit` is not run again.
    fn seal_queued(
        &self,
        wiki: &WikiId,
        view: &str,
        act: &RecoveryToken,
        acceptance: &AcceptanceToken,
    ) -> Result<(), RecoverError>;

    /// Finish the cleanup of a publication: a `seal` made the block that is the change the pending acceptance (or
    /// system act) `acceptance` describes, and was killed before it drained the queue, so `status` refuses and
    /// `doctor` names exactly `PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING`. Refuses unless `doctor` says exactly that,
    /// the tip of `view` is one block holding one patch whose message, base and files are the record's, and nothing
    /// else is queued; runs `seal` once (it makes no block: prikk sees the ref already published), and refuses to
    /// call it done unless the tip is the same block and `doctor` no longer names the cleanup. **The default is
    /// unable**: a signer that does not implement this can never be mistaken for one that found nothing to do.
    fn complete_publication(
        &self,
        wiki: &WikiId,
        view: &str,
        act: &RecoveryToken,
        acceptance: &AcceptanceToken,
    ) -> Result<(), RecoverError> {
        let _ = (wiki, view, act, acceptance);
        Err(RecoverError::Unavailable(
            "this signer cannot complete a publication".to_owned(),
        ))
    }

    /// Finish the publication of a block a killed `seal` made (maintenance M61): the process died after prikk moved the
    /// ref's pointer to the block that is the change the pending acceptance (or system act) `acceptance` describes and
    /// before it appended the ref log, so `verify` fails and every other publication refuses. prikk's own recommendation
    /// is `prikk ref complete <view>` (RFC 165 R4), which signs with the maintainer key and so is the signer's to run.
    /// Refuses unless, all of it read again here: `doctor` names exactly that one lead for exactly that ref; the record
    /// is the wiki's, pending, on this view, and no key retirement is unfinished; the tip of `view` is one block holding
    /// one patch whose message, base and files are the record's; prikk's own `--plan-only` names that ref, that block as
    /// its target, the leading ref state of that block, the ref log's last record (the state before that block) and the
    /// block's own sequence, and no partial tail; the queue is exactly that one patch (the text of `status`, and where
    /// `status --format json` reads, the patch and the block it says the queue is already sealed in; where it refuses it
    /// must refuse with an integrity error, as up to prikk 0.57.0). Runs `ref complete` once, and refuses to call it
    /// done unless `doctor` no longer names the lead and the tip is the same block. **The default is unable.**
    fn complete_ref_publication(
        &self,
        wiki: &WikiId,
        view: &str,
        act: &RecoveryToken,
        acceptance: &AcceptanceToken,
    ) -> Result<(), RecoverError> {
        let _ = (wiki, view, act, acceptance);
        Err(RecoverError::Unavailable(
            "this signer cannot complete the publication of a block".to_owned(),
        ))
    }

    /// Finish an interrupted `branch create` (handoff 005 K4): the view `view` (`heads/<name>`) was being created for
    /// the recorded view-creation act `creation`, and the process died after prikk published the ref's pointer and
    /// before it appended the ref log, so `verify` fails and every other publication refuses (prikk RFC 165 R3).
    /// prikk's own recommendation is `prikk ref complete <view>` (RFC 165 R4), which is **not** the step of a killed
    /// `seal`. Refuses unless `doctor` names exactly that one lead for exactly that ref, the act is recorded and open
    /// and names this wiki and view, prikk's own `--plan-only` says the first publication of the ref (no log tip,
    /// sequence 1, no partial tail) targets the block the act recorded as the view's start
    /// ([`ViewCreationFacts::from_block`](crate::accept::ViewCreationFacts::from_block): the block the source pointed
    /// at when the act was written, under the lease; the source's current tip is **not** read, handoff 005 K19); runs
    /// `ref complete` once, and refuses to call it done unless `doctor` no longer names the lead (the block was checked
    /// before, and `ref complete` appends the record of the same state).
    /// **The default is unable.**
    fn complete_view_creation(
        &self,
        wiki: &WikiId,
        view: &str,
        act: &RecoveryToken,
        creation: &ViewCreationAct,
    ) -> Result<(), RecoverError> {
        let _ = (wiki, view, act, creation);
        Err(RecoverError::Unavailable(
            "this signer cannot complete a view's creation".to_owned(),
        ))
    }

    /// `doctor --discard-damaged-commits`. prikk removes an acknowledged commit that the WAL no longer holds
    /// soundly (saving the bytes first) and refuses over anything else.
    fn discard_damaged(
        &self,
        wiki: &WikiId,
        act: &RecoveryToken,
    ) -> Result<Discarded, RecoverError>;

    /// ``prikk uncommit <patch>``: take the one queued patch back (prikk 0.57.0, ledger PK-43). **Only for a patch an
    /// operator confirmed by its id**, which the recorded act names; refuses unless the queue holds exactly that
    /// patch and prikk's own plan for it reads. The files in the worktree are not changed: the plan puts them back
    /// with [`Recover::restore_worktree`]. The default is unable.
    fn discard_queued(
        &self,
        wiki: &WikiId,
        act: &RecoveryToken,
        patch_id: &str,
    ) -> Result<Discarded, RecoverError> {
        let _ = (wiki, act, patch_id);
        Err(RecoverError::Unavailable(
            "this signer cannot take a queued patch back".to_owned(),
        ))
    }

    /// Clear the locks `locks` names (as `unlock` lists them). Each must still be held, of a kind an acceptance
    /// leaves ([`ACCEPTANCE_LOCK_KINDS`]), and inside the wiki's own `.prikk`. Returns those it cleared; a lock that
    /// is no longer held is not an error and is not listed.
    fn clear_locks(
        &self,
        wiki: &WikiId,
        act: &RecoveryToken,
        locks: &[String],
    ) -> Result<Vec<String>, RecoverError>;

    /// Remove the temporary files of the signer's own file writes that a killed writer left in the worktree
    /// (`.<name>.inklkunn-tmp-<digits>`, exactly; maintenance M0-26), under the act that names the `restore-worktree` step
    /// for `view`. Nothing else is touched: any other dot path stays. Returns the paths removed, relative to the
    /// repository. The default refuses, as the others do: a signer that cannot sweep must not report a clean sweep.
    fn remove_own_temp_files(
        &self,
        wiki: &WikiId,
        view: &str,
        act: &RecoveryToken,
    ) -> Result<Vec<String>, RecoverError> {
        let _ = (wiki, view, act);
        Err(RecoverError::Unavailable(
            "this signer cannot remove its temporary files".to_owned(),
        ))
    }

    /// Put the worktree back to what the tip of the view it is on says: declared renames moved back, changed and
    /// missing files written from the tip, files the baseline does not have removed. Refuses while a patch is queued.
    /// Returns how many paths it put back. The history is not touched.
    fn restore_worktree(
        &self,
        wiki: &WikiId,
        view: &str,
        act: &RecoveryToken,
    ) -> Result<usize, RecoverError>;

    /// A failed `verify` that a **retirement** accounts for exactly and only (handoff 004, P2′; DR-10): `Some` when
    /// `prikk verify` fails by publication trust alone and **every** block, ref state and ref update it names is in
    /// the set a retirement recorded in the authenticated key record; `None` for anything else, including a verify
    /// that passes and a retirement recorded before the set was kept. The answer names those findings, so that the
    /// caller can take out exactly them and nothing else. Read-only and keyless: it needs no recorded act and no
    /// lease. The default excuses nothing.
    fn verify_after_retirement(
        &self,
        wiki: &WikiId,
    ) -> Result<Option<RetirementExcuse>, RecoverError> {
        let _ = wiki;
        Ok(None)
    }

    /// As [`Recover::verify_after_retirement`], for a repository a killed `seal` left with a publication to finish
    /// (handoff 004, W7): `verify` fails by exactly `blocking-ref-publication` and `publication-trust`, and every
    /// publication-trust finding is in a retirement's recorded set. Only then is `complete-publication` offered beside
    /// a recorded retirement, and the plain question must be answered yes after it. Read-only and keyless. The default
    /// excuses nothing.
    fn verify_beside_cleanup(
        &self,
        wiki: &WikiId,
    ) -> Result<Option<RetirementExcuse>, RecoverError> {
        let _ = wiki;
        Ok(None)
    }

    /// The text of an unfinished key retirement of `wiki` (handoff 004, Q1): the key record holds the state a
    /// retirement began from and never recorded its findings, so nothing is excused and the wiki's `verify` fails for
    /// the retired key's blocks. The text names the key and the command that finishes it
    /// (`inklkunn wiki keys finish-retirement <wiki>`), which needs the operator's key authority and which recovery
    /// never runs. `None` when nothing is unfinished. Read-only. The default has none.
    fn unfinished_retirement(&self, wiki: &WikiId) -> Result<Option<String>, RecoverError> {
        let _ = wiki;
        Ok(None)
    }
}

/// How the worktree differs from its baseline: counts, and nothing that names a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorktreeState {
    /// No change and no declared rename.
    pub clean: bool,
    /// How many paths differ.
    pub changes: usize,
    /// How many renames are declared and not yet committed.
    pub declarations: usize,
}

/// What `prikk worktree-status` said (RM-O12): the worktree, or **that a switch of the branch was interrupted** and prikk will not compare
/// anything before the switch is finished. The second is the designed stop of recovery (`interrupted-state`, maintenance M0-30), a person's
/// to finish, not a witness that could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreeRead {
    /// The worktree, as compared.
    State(WorktreeState),
    /// prikk refused, naming the switch it was in the middle of; the view is the one it was switching to.
    SwitchInterrupted {
        /// The view, as prikk named it.
        view: String,
    },
}

/// One way a worktree differs from its baseline (maintenance M0-15): for the plan an operator reads, never for a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    /// prikk's word (`modified`, `missing`, `untracked`), or `renamed` for a declared rename.
    pub kind: String,
    /// The path in the repository; for a rename, `old -> new`.
    pub path: String,
}

/// The keyless, read-only side of recovery: prikk's `doctor` and its lock listing, which have no JSON form, read by
/// the strict readers of [`text`]. Nothing here writes, signs or takes a lock. Runs confined with the repository
/// read-only.
pub struct Witnesses {
    writes: Writes,
    root: RootLayout,
}

impl std::fmt::Debug for Witnesses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Witnesses(..)")
    }
}

impl Witnesses {
    /// Witnesses over `root`'s wikis, run through `prikk` under `sandbox`.
    pub fn new(prikk: impl Into<OsString>, sandbox: Sandbox, root: RootLayout) -> Self {
        Witnesses {
            writes: Writes::new(prikk, sandbox),
            root,
        }
    }

    /// `prikk doctor`: the diagnostics of the wiki's repository.
    pub fn doctor(&self, wiki: &WikiId) -> Result<DoctorReport, SignerError> {
        self.writes.doctor(&self.root.repo_dir(wiki))
    }

    /// `prikk unlock` with no argument: the locks that are held, with their recorded process ids.
    pub fn locks(&self, wiki: &WikiId) -> Result<Vec<HeldLock>, SignerError> {
        self.writes.locks(&self.root.repo_dir(wiki))
    }

    /// ``prikk uncommit <patch> --plan-only`` (prikk 0.57.0, ledger PK-43): what taking the queued patch back would do,
    /// in prikk's own words. `Ok(None)`: this prikk has no such verb. Nothing is written (prikk takes its active lock
    /// for the length of the call).
    pub fn uncommit_plan(
        &self,
        wiki: &WikiId,
        patch_id: &str,
    ) -> Result<Option<text::UncommitPlan>, SignerError> {
        self.writes
            .uncommit_plan(&self.root.repo_dir(wiki), patch_id)
    }

    /// Does this prikk have `uncommit` (0.57.0 and later)? Asked without a patch id, so prikk answers before it takes any
    /// lock: it is safe while a stale lock is held (maintenance M12).
    pub fn has_uncommit(&self, wiki: &WikiId) -> Result<bool, SignerError> {
        self.writes.has_uncommit(&self.root.repo_dir(wiki))
    }

    /// `prikk worktree-status`: whether the worktree is the baseline, and how far it is from it.
    pub fn worktree(&self, wiki: &WikiId) -> Result<WorktreeState, SignerError> {
        let w = self.writes.worktree_full(&self.root.repo_dir(wiki))?;
        Ok(WorktreeState {
            clean: w.clean,
            changes: w.changes.len(),
            declarations: w.declarations.len(),
        })
    }

    /// [`Witnesses::worktree`], **reading prikk's refusal that names an interrupted switch as that** (RM-O12), word for word; any other
    /// refusal is the error it was.
    pub fn worktree_or_interrupted(&self, wiki: &WikiId) -> Result<WorktreeRead, SignerError> {
        match self.worktree(wiki) {
            Ok(state) => Ok(WorktreeRead::State(state)),
            Err(SignerError::Refused(why)) => match crate::writes::interrupted_switch(&why) {
                Some(view) => Ok(WorktreeRead::SwitchInterrupted {
                    view: view.to_owned(),
                }),
                None => Err(SignerError::Refused(why)),
            },
            Err(e) => Err(e),
        }
    }

    /// Which paths [`Witnesses::worktree`] counts, in prikk's order, the declared renames after them.
    pub fn differences(&self, wiki: &WikiId) -> Result<Vec<Difference>, SignerError> {
        let w = self.writes.worktree_full(&self.root.repo_dir(wiki))?;
        let changes = w.changes.into_iter().map(|c| Difference {
            kind: c.kind,
            path: c.path,
        });
        let renames = w.declarations.into_iter().map(|d| Difference {
            kind: "renamed".to_owned(),
            path: format!("{} -> {}", d.old_path, d.new_path),
        });
        Ok(changes.chain(renames).collect())
    }
}
