//! The `Storage` trait: what inklkunn needs of a repository, in inklkunn's words (internal design STO-1), and
//! the typed values and outcomes every implementation speaks. The first implementation is
//! [`crate::PrikkCli`]; the trait is the seam for another backend or a future library (UD-2).
//!
//! Vocabulary: a **view** is what prikk calls a branch (`heads/<name>`); a **point** is a view name or a
//! block id; a **change** is a sealed block (planeter's word, kept); a **history** is the sealed blocks of a
//! view, newest first.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::format::{marker_sentence, unsupported_format_sentence};

/// A place in a repository's history: a view (branch) or a block id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Point {
    /// A view by its full ref name, e.g. `heads/main`.
    View(String),
    /// A sealed block by its 64-hex id.
    Block(String),
}

impl Point {
    /// The text prikk's `--ref` takes.
    pub fn as_arg(&self) -> &str {
        match self {
            Point::View(v) | Point::Block(v) => v,
        }
    }
}

impl std::fmt::Display for Point {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_arg())
    }
}

/// One view (branch) and the id of its current state. `branch-list-v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    /// Full ref name, e.g. `heads/main`.
    #[serde(rename = "ref_name")]
    pub name: String,
    /// The RefState id: changes whenever the view moves, so it keys caches.
    #[serde(rename = "ref_state_id")]
    pub state_id: String,
    /// Closed views keep their history and accept nothing.
    pub closed: bool,
    /// The repository's current branch (worktree), of no interest to a reader.
    pub current: bool,
}

/// The views of a repository. `branch-list-v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Views {
    /// Pinned schema name.
    pub schema_version: String,
    /// Open views (prikk lists closed ones only with `--all`, which the driver never passes).
    #[serde(rename = "branches")]
    pub views: Vec<View>,
}

/// A file or directory in a tree. `tree-listing-v1` / `path-content-v1` metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Repository-relative path, `/`-separated.
    pub path: String,
    /// `file` or `dir`.
    pub kind: String,
    /// `text` or `binary` (prikk's classification).
    #[serde(default)]
    pub encoding: Option<String>,
    /// POSIX mode bits.
    #[serde(default)]
    pub mode: Option<u32>,
    /// Size in bytes.
    #[serde(default)]
    pub size: Option<u64>,
}

/// The files at a point. `tree-listing-v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tree {
    /// Pinned schema name.
    pub schema_version: String,
    /// The point as asked.
    pub point: String,
    /// The block the point resolved to.
    pub target_block_id: String,
    /// The prefix filter, when one was given.
    #[serde(default)]
    pub prefix: Option<String>,
    /// Entries in prikk's deterministic order.
    pub entries: Vec<Entry>,
}

/// One file's metadata at a point. `path-content-v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileMeta {
    /// Pinned schema name.
    pub schema_version: String,
    /// The point as asked.
    pub point: String,
    /// The block the point resolved to.
    pub target_block_id: String,
    /// The file's path.
    pub path: String,
    /// `file`.
    pub kind: String,
    /// `text` or `binary`.
    #[serde(default)]
    pub encoding: Option<String>,
    /// POSIX mode bits.
    #[serde(default)]
    pub mode: Option<u32>,
    /// Size in bytes.
    pub size: u64,
}

/// One signed patch message in a block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchMessage {
    /// The patch id.
    pub patch_id: String,
    /// The message stored with the patch (signed since prikk 0.32.0); inklkunn's CT-03 trailers live here.
    pub message: String,
}

/// One sealed block in a view's history. `log-report-v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryBlock {
    /// The block id.
    pub block_id: String,
    /// The RefState id after this block.
    pub ref_state_id: String,
    /// Monotonic update sequence within the view.
    pub update_seq: u64,
    /// `Root`, `Normal`, …
    pub kind: String,
    /// A rollback block undoes earlier ones.
    #[serde(default)]
    pub rollback_block: bool,
    /// How many patches the block seals.
    #[serde(default)]
    pub patch_count: u64,
    /// The patches' messages.
    #[serde(default)]
    pub patch_messages: Vec<PatchMessage>,
    /// The RefState id before this block, `None` for the root.
    #[serde(default)]
    pub previous_ref_state_id: Option<String>,
}

/// The sealed history of a view, newest first. `log-report-v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    /// Pinned schema name.
    pub schema_version: String,
    /// The view the history is of.
    #[serde(rename = "ref")]
    pub view: String,
    /// Blocks, newest first.
    pub blocks: Vec<HistoryBlock>,
}

/// A path reference in a patch operation: by path, or by node id when the path is not resolvable at show
/// time (a patch shown on its own).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathRef {
    /// The path, when resolved.
    #[serde(default)]
    pub path: Option<String>,
    /// The node id, when not.
    #[serde(default)]
    pub unresolved_node_id: Option<String>,
}

/// One operation of a patch. `show-report-v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operation {
    /// What prikk's `show` names it: `create-file`, `create-symlink`, `edit-text`, `replace-binary`, `delete-node`,
    /// `rename-path` (two paths: the old and the new) or `change-perm`.
    pub kind: String,
    /// The paths the operation touches.
    #[serde(default)]
    pub paths: Vec<PathRef>,
    // The operation's own content (the text an edit wrote) is **not kept**: prikk's report carries it, nothing here reads it, and
    // a type that held it would put a page's text past the one reader of a page's text at a block (RFC 006 D-8; correction L-4).
}

/// One patch of a change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patch {
    /// The patch id.
    pub patch_id: String,
    /// Still queued (unsealed)? Never for a block's patches.
    #[serde(default)]
    pub queued: bool,
    /// Operations in order.
    #[serde(default)]
    pub operations: Vec<Operation>,
}

/// What one change (block) or one patch did. `show-report-v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    /// Pinned schema name.
    pub schema_version: String,
    /// The patches.
    pub patches: Vec<Patch>,
}

/// One side of a diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffSide {
    /// The point as asked.
    pub point: String,
    /// The block it resolved to.
    pub target_block_id: String,
}

/// One changed path. `diff-report-v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffEntry {
    /// The path.
    pub path: String,
    /// `added`, `removed`, `modified`, …
    pub status: String,
    /// Metadata on the from side.
    #[serde(default)]
    pub from: Option<serde_json::Value>,
    /// Metadata on the to side.
    #[serde(default)]
    pub to: Option<serde_json::Value>,
    /// Unified hunks for text; empty for binary.
    #[serde(default)]
    pub hunks: Vec<String>,
}

/// What changed between two points. `diff-report-v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diff {
    /// Pinned schema name.
    pub schema_version: String,
    /// The from side.
    pub from: DiffSide,
    /// The to side.
    pub to: DiffSide,
    /// Changed paths.
    pub entries: Vec<DiffEntry>,
    /// Paths prikk could not diff.
    #[serde(default)]
    pub unsupported_paths: Vec<String>,
}

/// The outcome of materializing a point. `extract-report-v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Materialized {
    /// Pinned schema name.
    pub schema_version: String,
    /// The point as asked.
    pub point: String,
    /// `ref`, `block`, `claim`.
    pub point_kind: String,
    /// The block the point resolved to.
    pub target_block_id: String,
    /// For a claim preview, its parent block.
    #[serde(default)]
    pub claim_parent_block_id: Option<String>,
    /// A provisional (claim) materialization.
    #[serde(default)]
    pub provisional: bool,
    /// `false` for a plan.
    pub written: bool,
    /// Files at the point.
    pub file_count: u64,
    /// Bytes at the point.
    pub total_bytes: u64,
    /// The largest single file.
    pub largest_file_bytes: u64,
}

/// One verification stage, as prikk reports it (`verify-report-v1`). The fields are prikk's: read the
/// outcome through [`Stage::outcome`], which never maps a status it does not know to a good one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stage {
    /// Stage name.
    pub stage: String,
    /// `evaluated`, `failed`, `not_evaluated`, `halted`, or a status a newer prikk invented (kept as sent).
    pub status: String,
    /// Why a `failed` stage failed, in prikk's words. **Operator text**: it may embed a name the repository's
    /// contributors chose (a page path, a ref), so it is never matched as a substring and never shown.
    #[serde(default)]
    pub message: Option<String>,
    /// The stage a `not_evaluated` stage was blocked behind (a machine-readable id, not text to parse).
    #[serde(default)]
    pub blocked_by: Option<String>,
}

/// What a [`Stage`] came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageOutcome<'a> {
    /// The stage ran and found nothing wrong.
    Evaluated,
    /// The stage ran and failed, with prikk's message when it gave one.
    Failed {
        /// prikk's message, operator text.
        message: Option<&'a str>,
    },
    /// The stage did not run, behind the stage named.
    NotEvaluated {
        /// The blocking stage's id, when prikk named one.
        blocked_by: Option<&'a str>,
    },
    /// The run stopped at this stage.
    Halted,
    /// A status this driver does not know; never read as success.
    Unknown(&'a str),
}

impl Stage {
    /// The outcome of this stage; a status the driver does not know is [`StageOutcome::Unknown`].
    pub fn outcome(&self) -> StageOutcome<'_> {
        match self.status.as_str() {
            "evaluated" => StageOutcome::Evaluated,
            "failed" => StageOutcome::Failed {
                message: self.message.as_deref(),
            },
            "not_evaluated" => StageOutcome::NotEvaluated {
                blocked_by: self.blocked_by.as_deref(),
            },
            "halted" => StageOutcome::Halted,
            other => StageOutcome::Unknown(other),
        }
    }
}

/// Whether a failed stage's message is a *resource* failure — prikk ran out of memory — and so says nothing
/// about the repository (ledger PK-22). Only the measured texts, only whole, and only after the exact prefix
/// `i/o error:`: **never a substring match**, because a message can carry a name the repository's
/// contributors chose, and a page titled "out of memory" must not turn damage into a ceiling hit.
fn is_resource_failure(message: &str) -> bool {
    message
        .strip_prefix("i/o error:")
        .map(str::trim)
        .is_some_and(|rest| {
            rest == "out of memory" || rest == "Cannot allocate memory (os error 12)"
        })
}

/// A verification verdict.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verdict {
    /// Everything prikk checks holds.
    pub ok: bool,
    /// What failed, in prikk's terms.
    #[serde(default)]
    pub failed_conditions: Vec<serde_json::Value>,
}

/// The result of `verify`. `verify-report-v1`. A verdict is a fact about the repository; a call that could
/// not run to completion is a [`StorageError`], never a verdict. The driver returns a *failing* report only
/// when it is complete ([`Verification::is_partial`] is `false`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verification {
    /// Pinned schema name.
    pub schema_version: String,
    /// The verdict.
    pub verdict: Verdict,
    /// The stages run.
    #[serde(default)]
    pub stages: Vec<Stage>,
    /// The objects `verify` could not read (`verify-report-v1`, prikk 0.57.0), kept as sent. `None` when the report
    /// has no such field **or the field is not a list** (read leniently, M24: a value of another type makes the list
    /// not whole and never fails the rest of the report): nothing then shows the list is empty (see
    /// [`Verification::block_seals_are_whole`]).
    #[serde(default, deserialize_with = "list_or_none")]
    pub failed_objects: Option<Vec<serde_json::Value>>,
    /// Received history signed by a key this repository has not adopted (`verify-report-v1`, prikk 0.60.0): a list that is
    /// **information to prikk, and exit 0 with `verdict.ok` true when it is the only finding**; before 0.60.0 the same state
    /// was a `publication-trust` failure. Kept as sent: `None` where the report has no such field (prikk before 0.60.0),
    /// and anything that is not a list is kept too, so that nothing unreadable is taken for "none"
    /// ([`Verification::received_history_is_unverified`]).
    #[serde(
        default,
        deserialize_with = "value_when_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub received_unadopted: Option<serde_json::Value>,
    /// prikk's `publication_trust_issues[]`, kept as prikk sent it, absent where prikk sent none. Read only for the one
    /// code that says the trust chain itself is damaged ([`Verification::trust_chain_is_damaged`]).
    #[serde(
        default,
        deserialize_with = "value_when_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub publication_trust_issues: Option<serde_json::Value>,
}

/// A field's value as `Some` whenever the field is there, `null` included (`None` is only for a field that is absent, by
/// `#[serde(default)]`): a field that says `null` is not a field that is not there.
fn value_when_present<'de, D>(d: D) -> std::result::Result<Option<serde_json::Value>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    serde_json::Value::deserialize(d).map(Some)
}

/// A JSON list as `Some`, anything else (`null`, a string, a number, an object) as `None`.
fn list_or_none<'de, D>(d: D) -> std::result::Result<Option<Vec<serde_json::Value>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::Array(items) => Some(items),
        _ => None,
    })
}

impl Verification {
    /// Does the report name received history that is **not verified** (prikk 0.60.0's `received_unadopted[]`: history only
    /// `remotes/` refs reach, signed by a key this repository has not adopted)? A report with no such field is a prikk
    /// that has none (before 0.60.0 the state fails the verdict itself); an empty list is none; a list with an item, or a
    /// value that is not a list, is **yes** (fail closed: nothing unreadable is taken for "none").
    pub fn received_history_is_unverified(&self) -> bool {
        match &self.received_unadopted {
            None => false,
            Some(serde_json::Value::Array(items)) => !items.is_empty(),
            Some(_) => true,
        }
    }

    /// Does the report say the **trust chain is damaged** (an item of `publication_trust_issues[]` whose `code` is
    /// `PRIKK-TRUST-CHAIN-BROKEN`: prikk 0.63.0 on a format 10 chain that was lost or cut; M0-7, ledger PK-55)? Nothing
    /// repairs that by itself, and no key retirement explains it.
    pub fn trust_chain_is_damaged(&self) -> bool {
        self.publication_trust_issues
            .as_ref()
            .and_then(serde_json::Value::as_array)
            .is_some_and(|issues| {
                issues.iter().any(|i| {
                    i.get("code").and_then(serde_json::Value::as_str)
                        == Some("PRIKK-TRUST-CHAIN-BROKEN")
                })
            })
    }

    /// Does the repository verify **and** hold no received history that is not verified? This, and never `verdict.ok` alone
    /// (prikk 0.60.0 exits 0 with `verdict.ok` true for received history signed by an unadopted key, which it reports as
    /// information), is what a caller means by "the repository is verified": a received history that is not verified is
    /// never shown as verified. `verdict.ok` stays prikk's own verdict, kept as it sent it.
    pub fn all_verified(&self) -> bool {
        self.verdict.ok && !self.received_history_is_unverified()
    }

    /// Whether some stage did not run to an outcome about the repository, so that a failing verdict from
    /// this report would blame the repository for something it did not do (ledger PK-22, PL-7).
    ///
    /// Every stage must be `evaluated`; `failed` with a message that is not a resource failure (a finding);
    /// or `not_evaluated` behind a stage **of this report** that is `failed` with a finding. Partial are:
    /// a `halted` stage, a status this driver does not know, a `not_evaluated` stage whose blocker is
    /// missing, unnamed, unknown, itself `not_evaluated`, or failed for lack of memory, and a stage that
    /// failed for lack of memory. So is a report with **no stages**: prikk walks every stage, so an empty list is
    /// not a report it prints, and nothing in it shows the run finished.
    pub fn is_partial(&self) -> bool {
        // A blocker that failed for lack of memory is no finding either, but it needs no check of its own:
        // that stage is itself a stage of this report and makes the whole report partial below.
        let failed = |id: &str| {
            self.stages
                .iter()
                .any(|s| s.stage == id && matches!(s.outcome(), StageOutcome::Failed { .. }))
        };
        self.stages.is_empty()
            || self.stages.iter().any(|s| match s.outcome() {
                StageOutcome::Evaluated => false,
                StageOutcome::Failed { message } => message.is_some_and(is_resource_failure),
                StageOutcome::NotEvaluated { blocked_by } => !blocked_by.is_some_and(failed),
                StageOutcome::Halted | StageOutcome::Unknown(_) => true,
            })
    }

    /// Whether `verify --format json`'s `block_seals` (prikk 0.57.0, ledger PK-39: every block the run reached, with the
    /// keys its seal records) can be taken for **the whole list**. A short list read as "nobody sealed anything late"
    /// would be a false claim about the repository, so this is stricter than [`Verification::is_partial`] and is asked
    /// only of the list.
    ///
    /// It is whole when every stage is `evaluated` (a stage that failed, or was not evaluated behind one that failed,
    /// is not: the verdict may be right about it and the list still short), **prikk's own rule holds** (the `objects`
    /// stage is `evaluated` and `failed_objects` is present and empty: a damaged Block is missing from the list and
    /// named there, prikk's reply of 2026-11-14, ledger PK-39) **and** the verdict either holds or fails on
    /// publication trust alone, which is the retired-key case the list exists for. Prikk's reference does not state
    /// its rule yet; ours stays stricter until it does. Any other condition
    /// (`item-failure`, `stage-failure`, `blocking-ref-publication`, an unknown id, a failing verdict that names none)
    /// is not whole. Measured on the published 0.57.0 (`m3-measurements-2026-11.md`, section 8): the list is **not**
    /// filled independently of the other stages, it was empty or short for a block or ref container that could not be
    /// read while every stage was `evaluated`, and complete for every publication-trust failure.
    pub fn block_seals_are_whole(&self) -> bool {
        const PUBLICATION_TRUST: &str = "publication-trust";
        let conditions = &self.verdict.failed_conditions;
        let verdict_allows = self.verdict.ok
            || (!conditions.is_empty()
                && conditions.iter().all(|c| {
                    c.get("id").and_then(serde_json::Value::as_str) == Some(PUBLICATION_TRUST)
                }));
        let objects_evaluated = self
            .stages
            .iter()
            .any(|s| s.stage == "objects" && matches!(s.outcome(), StageOutcome::Evaluated));
        let none_failed = self.failed_objects.as_ref().is_some_and(Vec::is_empty);
        !self.stages.is_empty()
            && self
                .stages
                .iter()
                .all(|s| matches!(s.outcome(), StageOutcome::Evaluated))
            && objects_evaluated
            && none_failed
            && verdict_allows
    }

    /// The stages' names and statuses on one line, for an operator's log. No message is included.
    pub fn stage_summary(&self) -> String {
        let parts: Vec<String> = self
            .stages
            .iter()
            .filter(|s| s.status != "evaluated")
            .map(|s| match &s.blocked_by {
                Some(b) => format!("{} {} (behind {b})", s.stage, s.status),
                None => format!("{} {}", s.stage, s.status),
            })
            .collect();
        if parts.is_empty() {
            "every stage evaluated".to_owned()
        } else {
            parts.join(", ")
        }
    }
}

/// One patch waiting in the repository's queue: committed, **not sealed**. `status-report-v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedPatch {
    /// The patch id.
    pub patch_id: String,
    /// The message the patch was committed with (the CT-03 text inklkunn composed, when the patch is ours).
    pub message: String,
    /// What the patch does, in order: `create-file`, `edit-text`, `delete-node`, `rename-path`, …
    pub operations: Vec<Operation>,
}

/// The queue of committed, unsealed patches. `status-report-v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queue {
    /// How many patches wait for a seal. Must equal the length of `patches`.
    pub count: u64,
    /// The view the queue will be sealed into, when there is a queue.
    pub target_ref: Option<String>,
    /// prikk's word on the target (`null` when it is as it should be); kept as sent.
    #[serde(default)]
    pub target_ref_status: Option<String>,
    /// The patches, oldest first.
    pub patches: Vec<QueuedPatch>,
    /// Where prikk 0.58.0 and later says the queue is **already sealed**: a `seal` published its block and stopped
    /// before it drained the queue (ledger PK-44; `doctor` names the error `PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING`
    /// then). `null`, and so `None`, for an ordinary queue and on every older prikk, which refuse `status --format
    /// json` in that state instead. Only the block's id is read; the `route` prikk prints beside it is its own advice
    /// and decides nothing here (maintenance M51).
    #[serde(default)]
    pub already_sealed: Option<AlreadySealed>,
}

/// What `queue.already_sealed` says (prikk 0.58.0, `status-report-v1`): the block the queued patches are already in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlreadySealed {
    /// The block the ref points at, which holds the queued patches (the tip `prikk log` prints).
    pub block_id: String,
}

/// What `status` says about the repository and its active write-ahead log: the witness recovery reads to tell a
/// queued patch from a damaged one (handoff 004 T5). `status-report-v1`, pinned; a report of any other shape is
/// [`StorageError::Damaged`], never a guess.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoStatus {
    /// Pinned schema name.
    pub schema_version: String,
    /// The repository's current branch (`heads/<name>`), `None` in a repository with none.
    pub current_branch: Option<String>,
    /// Records in the active WAL.
    pub active_wal_records: u64,
    /// Bytes at the end of the active WAL that are not a whole record: a torn write. Nonzero beside an empty
    /// queue is what a damaged acknowledged commit looks like (prikk's `doctor` names it).
    pub trailing_partial_wal_bytes: u64,
    /// A provisional worktree (an interrupted checkout), `null` normally; kept as sent, and any value is a
    /// state only a person decides about.
    pub provisional_worktree: Option<serde_json::Value>,
    /// An interrupted materialization, `null` normally; kept as sent.
    pub interrupted_materialization: Option<serde_json::Value>,
    /// The unsealed queue.
    pub queue: Queue,
}

impl RepoStatus {
    /// Check what the shape cannot: the queue's count is its patches. A report that disagrees with itself is not
    /// read.
    pub(crate) fn checked(self) -> Result<Self> {
        let patches = u64::try_from(self.queue.patches.len()).unwrap_or(u64::MAX);
        if self.queue.count != patches {
            return Err(StorageError::Damaged {
                verb: "status",
                detail: "the queue's count is not the number of patches it lists".to_owned(),
            });
        }
        Ok(self)
    }
}

/// Bounds for materializing a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtractBounds {
    /// Refuse the whole point before the first byte when it exceeds this many bytes.
    pub max_bytes: Option<u64>,
    /// Refuse when it has more files than this.
    pub max_files: Option<u64>,
}

/// Why a call did not run to completion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unavailable {
    /// The process could not be started (binary or sandbox tool missing, permission).
    Spawn(String),
    /// The server's wall-time bound fired and the call was killed.
    TimedOut {
        /// The bound, in seconds.
        seconds: u64,
    },
    /// The memory ceiling stopped the call. This says nothing about the repository.
    CeilingExceeded {
        /// The ceiling, in bytes.
        bytes: u64,
    },
    /// The admission gate's pool was full for longer than the bounded wait.
    Busy,
    /// A runtime prerequisite is missing or failed (`bwrap`, `prlimit`): the tool's own first line.
    Prerequisite(String),
    /// The call wrote more than the server's output bound and was stopped; nothing of it is kept.
    OutputExceeded,
}

impl StorageError {
    /// Is this prikk's refusal over a **damaged trust chain** (0.63.0, format 10: a chain that was lost or cut; M0-7, ledger
    /// PK-55)? The **first line** of its message must begin with that sentence, `integrity error: the trust chain is damaged
    /// (`; what stands in the parentheses and after is prikk's. A message that only holds the words somewhere is not this,
    /// and the refusal's code is not looked at (the set of codes is prikk's and open).
    #[must_use]
    pub fn is_damaged_trust_chain(&self) -> bool {
        matches!(self, StorageError::Refused { message, .. } if message
            .lines()
            .next()
            .is_some_and(|line| line.starts_with("integrity error: the trust chain is damaged (")))
    }
}

/// Every way a storage call ends other than with its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageError {
    /// prikk refused, and said why (its exit 1, "precondition not met"): a missing path or view, a bound
    /// exceeded. **`message` is operator text** (prikk's own words, which may name paths); a surface shows
    /// the user its own words chosen by `kind`, never `message`.
    Refused {
        /// The prikk verb.
        verb: &'static str,
        /// prikk's message, `error: ` prefix removed; for operators and logs.
        message: String,
        /// prikk's refusal code when it reported one on stdout (`refusal-v1`: `destination-exists`,
        /// `precondition-not-met`, …), or one of the driver's own, prefixed `driver:` (`driver:no-repository`),
        /// for callers that branch on it.
        kind: Option<String>,
        /// The `reason` of a `refusal-v1` report, which prikk sets only for `no-checkpoint-in-reach`
        /// (`not-recorded`, `signer-not-adopted`, `no-checkpoint`; ledger PK-24): the remedy differs by
        /// reason, so callers branch on it as they do on `kind`.
        reason: Option<String>,
    },
    /// An argument did not have the shape the trait requires (a view name, a block id, a repository path,
    /// a target name); refused before anything ran. `what` states the rule in one sentence and never
    /// echoes the value.
    InvalidArgument {
        /// The prikk verb.
        verb: &'static str,
        /// The rule the argument broke.
        what: &'static str,
    },
    /// The call could not run to completion; try again later or fix the deployment. Never a verdict.
    Unavailable {
        /// The prikk verb.
        verb: &'static str,
        /// Why.
        reason: Unavailable,
    },
    /// The read's ceiling is larger than the pool it would have to fit in; it can never be admitted here.
    TooLarge {
        /// The prikk verb.
        verb: &'static str,
        /// The ceiling the read would need, in bytes.
        needed: u64,
        /// The pool it would have to fit in, in bytes.
        pool: u64,
    },
    /// prikk's output could not be read: not UTF-8, not JSON, not the pinned shape, or an unexpected exit.
    Damaged {
        /// The prikk verb.
        verb: &'static str,
        /// What was wrong.
        detail: String,
    },
    /// The report's `schema_version` is not the pinned one (RFC 001 D-3): a newer prikk than the driver knows.
    UnsupportedSchema {
        /// The prikk verb.
        verb: &'static str,
        /// What prikk sent.
        found: String,
        /// What the driver pins.
        pinned: &'static str,
    },
    /// The prikk binary is older than the floor.
    UnsupportedVersion {
        /// `prikk --version`'s text.
        found: String,
        /// The floor.
        required: &'static str,
    },
    /// The repository's format is one **this prikk is known not to read**: `error: unsupported format version: N` (exit 1,
    /// no report) from a prikk older than the first that reads N (prikk 0.55.0 and 0.56.0 on a repository made by 0.57.0,
    /// format 8; the table is [`crate::format::first_reader`]). **An operator's mismatch, not a verdict**: the repository
    /// was made by a newer prikk, and nothing is for recovery to cure (the wiki is not flagged); the answer is the prikk
    /// that made it, or a restore. The version is prikk's own number (see [`unsupported_format_version`]); a surface
    /// shows a reader *could not be read now* and names the version to the operator only.
    UnsupportedFormat {
        /// The prikk verb.
        verb: &'static str,
        /// The format version prikk named.
        version: u64,
    },
    /// The same sentence from a prikk that is **not known to refuse that format** (maintenance M17), or prikk's own
    /// integrity error for a marker it cannot read as a number at all (`8\r\n`, ` 8\n`, `x\n`, an empty file; M20):
    /// the format marker (`.prikk/FORMAT`) is damaged, or names a format this build does not know. Not an operator's
    /// mismatch and never "nothing is damaged": the wiki is flagged and recovery stops at `format-marker`.
    FormatMarker {
        /// The prikk verb.
        verb: &'static str,
        /// The format version prikk named; `None` when the marker holds no number prikk could read (its text is never
        /// kept: it is the repository's file).
        version: Option<u64>,
    },
    /// The driver itself misused prikk (its exit 2, usage): a bug here, not the repository's fault.
    Driver {
        /// The prikk verb.
        verb: &'static str,
        /// prikk's usage text.
        detail: String,
    },
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StorageError::Refused { verb, message, .. } => {
                write!(f, "prikk {verb} refused: {message}")
            }
            StorageError::InvalidArgument { verb, what } => {
                write!(f, "prikk {verb} was not called: {what}")
            }
            StorageError::Unavailable { verb, reason } => match reason {
                Unavailable::Spawn(e) => write!(f, "prikk {verb} could not start: {e}"),
                Unavailable::TimedOut { seconds } => {
                    write!(
                        f,
                        "prikk {verb} exceeded its {seconds} s wall-time bound and was stopped"
                    )
                }
                Unavailable::CeilingExceeded { bytes } => {
                    write!(
                        f,
                        "prikk {verb} exceeded its {bytes}-byte memory ceiling and was stopped"
                    )
                }
                Unavailable::Busy => write!(f, "prikk {verb} was not admitted: the server is busy"),
                Unavailable::Prerequisite(p) => write!(f, "prikk {verb} cannot run: {p}"),
                Unavailable::OutputExceeded => {
                    write!(
                        f,
                        "prikk {verb} produced more output than the server keeps and was stopped"
                    )
                }
            },
            StorageError::TooLarge { verb, needed, pool } => {
                write!(
                    f,
                    "prikk {verb} would need a {needed}-byte ceiling, more than the {pool}-byte pool"
                )
            }
            StorageError::Damaged { verb, detail } => {
                write!(f, "prikk {verb} output could not be read: {detail}")
            }
            StorageError::UnsupportedSchema {
                verb,
                found,
                pinned,
            } => {
                write!(
                    f,
                    "prikk {verb} reported schema `{found}`; this driver pins `{pinned}`"
                )
            }
            StorageError::UnsupportedVersion { found, required } => {
                write!(f, "prikk `{found}` is older than the floor {required}")
            }
            StorageError::UnsupportedFormat { verb, version } => {
                write!(
                    f,
                    "prikk {verb} cannot open this repository: {}",
                    unsupported_format_sentence(*version)
                )
            }
            StorageError::FormatMarker { verb, version } => {
                write!(
                    f,
                    "prikk {verb} cannot open this repository: {}",
                    marker_sentence(*version)
                )
            }
            StorageError::Driver { verb, detail } => {
                write!(f, "the driver misused prikk {verb}: {detail}")
            }
        }
    }
}

impl std::error::Error for StorageError {}

/// The crate's result type.
pub type Result<T> = std::result::Result<T, StorageError>;

/// What prikk 0.69.0 adds after the number in `unsupported format version: N` (PK-63; P69-1), word for word, in two pieces around the
/// second `N`: `; this repository may have been written by a newer prikk (format version N): upgrade prikk before restoring or
/// changing anything`. The sentence of 0.54.0 to 0.68.0 is the number alone. **Each piece is matched whole**: a future rewording
/// is a sentence that is not read, and a plain refusal, never a wrong reading.
pub const NEWER_PRIKK_MIDDLE: &str =
    "; this repository may have been written by a newer prikk (format version ";
/// The rest of prikk 0.69.0's sentence, after the second number (see [`NEWER_PRIKK_MIDDLE`]).
pub const NEWER_PRIKK_END: &str = "): upgrade prikk before restoring or changing anything";

/// The words 0.69.0's advice adds for a marker it cannot read, with the prikk versions that print them (P69-1): after the anchor
/// clause, `, or format <N> where the chain holds a record that moves a retired key's point earlier`. The advice of 0.59.0 to
/// 0.68.0 is read by `advice_naming_the_older_prikk` and `advice_naming_the_anchor`. **Each wording is matched whole.**
pub const FORMAT_11_ADVICE: [(&str, &str); 1] = [(
    " where the chain holds a record that moves a retired key's point earlier",
    "0.69.0",
)];

/// The words 0.72.0's advice adds after the format 11 clause (P72-1; PK-67), with the prikk versions that print them: `, or format 12
/// where it holds a retirement of an AUTHOR key`, where 0.69.0 to 0.71.0 end the clause list at format 11 (`, or format 11 …`). Read by
/// `advice_naming_format_12`, **whole**: the advice of 0.72.0 is one sentence, each form matched as prikk printed it, never built from
/// the format numbers.
pub const FORMAT_12_ADVICE: [(&str, &str); 1] =
    [(" where it holds a retirement of an AUTHOR key", "0.72.0")];

/// The format version in prikk's `unsupported format version: N`, when `message` (prikk's stderr, with or without
/// the `error:` prefix) is **exactly** that sentence with a decimal number of at most 9 digits and **no leading zero**
/// (`08` is not a number prikk writes). Never a substring match: a message can carry a name the repository's
/// contributors chose, and a page titled like this one must not turn some other refusal into a format error. Measured
/// on prikk 0.55.0, 0.56.0 and 0.57.0 (`m3-measurements-2026-11.md`, section 8). What the number means is
/// [`crate::format::classify_format_error`]'s to say.
pub fn unsupported_format_version(message: &str) -> Option<u64> {
    let message = message.trim();
    let message = message.strip_prefix("error:").map_or(message, str::trim);
    let digits = message.strip_prefix("unsupported format version: ")?;
    // prikk 0.69.0 (PK-63; P69-1) adds the newer-prikk advice to the same sentence, naming the number a second time: both
    // are read, whole, and the two numbers must be the same. The sentence of every earlier prikk is the number alone.
    let digits = match digits.split_once(NEWER_PRIKK_MIDDLE) {
        None => digits,
        Some((first, rest)) => {
            let (second, after) = rest.split_once(NEWER_PRIKK_END)?;
            if !after.is_empty() || first != second {
                return None;
            }
            first
        }
    };
    if digits.is_empty()
        || digits.len() > 9
        || !digits.bytes().all(|b| b.is_ascii_digit())
        || (digits.len() > 1 && digits.starts_with('0'))
    {
        return None;
    }
    digits.parse().ok()
}

/// `stderr` without the **leading notices** prikk prints before what a call has to say, which are never part of a
/// refusal: the sentences read from stderr (the format marker's, `unknown command`, `integrity error`, the closed branch's,
/// the closed ref's, the untrusted history's) are matched whole or at the start of the first line, so a line in front
/// would hide them. **Only leading lines of exactly a measured shape go**; the same words later, or inside a longer line,
/// are the refusal's own and stay. Two shapes, in any order and any number:
///
/// * the **waiting line** prikk 0.59.0 prints when a writer waits for a lock, or a ref publication in flight, whose
///   holder appears to be running (after one second, one line for each it waits for; maintenance M69 (c)): `waiting for
///   the <what> held by pid <N> (it appears to be running); giving up after <B> s (PRIKK_LOCK_WAIT_SECONDS sets this)`.
///   The signer sets the wait to zero on every call and the read driver's verbs never wait, so this is for the day a line
///   comes all the same;
/// * the **judgement note** prikk 0.66.0 prints before a write that judges the whole history it builds on (ledger PK-59
///   (b); maintenance P66-0): `note: judging the whole history this write builds on (<why>); <ending>`, `<why>` one of
///   prikk's four reasons ([`JUDGEMENT_REASONS`]), `<ending>` one of the two measured wordings ([`JUDGEMENT_ENDINGS`]: 0.66.0
///   – 0.67.0 say `this takes about 2 seconds for each 10,000 blocks`; 0.68.0 (PK-62; P68-1) says `the time grows with the
///   number of blocks and with the number of key retirements`). Measured on the published 0.66.0: one line, before the
///   write's refusal **or its success**, the first time after a change of the trusted keys or an upgrade, and again before
///   every write that was refused (a refused write keeps no judgement).
///
/// The two suffixes a lock refusal may carry after the wait, `(waited 5 s: pid <N> still appears to be running)` and `(not
/// waited: PRIKK_LOCK_WAIT_SECONDS must be a whole number of seconds from 0 to 300, got "<value>")`, are part of the
/// refusal's own sentence: nothing here parses that sentence, and none of the sentences that are parsed ends with
/// either, so they are kept for the operator as they are.
pub fn without_leading_notices(stderr: &str) -> &str {
    let mut rest = stderr;
    loop {
        let (line, tail) = match rest.split_once('\n') {
            Some((line, tail)) => (line, tail),
            None => (rest, ""),
        };
        if !is_lock_wait_line(line) && !is_judgement_note(line) {
            return rest;
        }
        rest = tail;
    }
}

/// The reasons prikk 0.66.0 gives in its judgement note, word for word (see [`without_leading_notices`]). Two were
/// printed in the measurements (`no earlier judgement is kept here`, on the first write by 0.66.0 in a repository an
/// older prikk wrote; `the trusted keys changed since the last judgement`, after `trust maintainer add` or `remove`);
/// the other two are the rest of the set the published binary holds, beside them, in the same sentence.
pub const JUDGEMENT_REASONS: [&str; 4] = [
    "no earlier judgement is kept here",
    "the kept judgement is damaged: a miss, rebuilt on the next write",
    "the trusted keys changed since the last judgement",
    "prikk was upgraded since the last judgement",
];

/// The second half of the judgement note, word for word, with the prikk versions that print it (P68-1): the part after the reason's
/// closing parenthesis. **Each half is matched whole**: a future rewording is a test failure, never a wrong reading.
pub const JUDGEMENT_ENDINGS: [(&str, &str); 2] = [
    (
        "this takes about 2 seconds for each 10,000 blocks",
        "0.66.0 – 0.67.0",
    ),
    (
        "the time grows with the number of blocks and with the number of key retirements",
        "0.68.0",
    ),
];

/// One judgement note, whole (see [`without_leading_notices`]).
fn is_judgement_note(line: &str) -> bool {
    let Some(rest) = line
        .trim_end()
        .strip_prefix("note: judging the whole history this write builds on (")
    else {
        return false;
    };
    JUDGEMENT_ENDINGS.iter().any(|(ending, _)| {
        rest.strip_suffix(&format!("); {ending}"))
            .is_some_and(|why| JUDGEMENT_REASONS.contains(&why))
    })
}

/// One waiting line, whole (see [`without_leading_notices`]).
fn is_lock_wait_line(line: &str) -> bool {
    let Some(rest) = line.trim_end().strip_prefix("waiting for the ") else {
        return false;
    };
    let Some((what, rest)) = rest.split_once(" held by pid ") else {
        return false;
    };
    let what_ok = !what.is_empty()
        && what.len() <= 64
        && what.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b' ' | b'-' | b':')
        });
    let Some((pid, rest)) = rest.split_once(" (it appears to be running); giving up after ") else {
        return false;
    };
    let Some(bound) = rest.strip_suffix(" s (PRIKK_LOCK_WAIT_SECONDS sets this)") else {
        return false;
    };
    let number = |n: &str, most: usize| {
        !n.is_empty() && n.len() <= most && n.bytes().all(|b| b.is_ascii_digit())
    };
    what_ok && number(pid, 10) && number(bound, 3)
}

/// Is `message` (prikk's stderr, with or without the `error:` prefix) **exactly** one of prikk's sentences for a format
/// marker it cannot use, none of which names a format number? Six are known, and each is a damaged marker on every
/// prikk:
///
/// * the integrity error for a marker it cannot read as a number (maintenance M20): `integrity error: the repository
///   format marker .prikk/FORMAT holds "<text>", which is not a format number this version reads (it reads formats 6
///   and 7)`. Measured on prikk 0.55.0 to 0.58.0 with the markers `8\r\n`, ` 8\n`, `x\n`, an empty file and others:
///   `<text>` is the marker's first line in Rust's `Debug` escapes (`\r`, `\"`, `\\`, `\u{…}`), so it holds no bare
///   double quote, and the list is the formats that prikk reads (`6 and 7`, `6, 7 and 8`);
/// * prikk 0.59.0's integrity error for a **lost** marker (maintenance M69; ledger PK-51): `integrity error: the format
///   marker is lost (.prikk/FORMAT is absent): `prikk format upgrade` verifies the repository and writes format 8 …`,
///   with `empty` for `absent` when the file is there and holds nothing (0.59.0 says this where 0.55.0 to 0.58.0 said
///   `holds ""`). The advice after the colon is prikk's own, on one line, and is read only as far as its first clause;
/// * prikk 0.59.0's refusal for a `.prikk` that holds only what a killed `init` leaves: `precondition not met: the
///   format marker .prikk/FORMAT is absent: an `init` did not finish here: `prikk init` finishes it`, whole. **Nothing
///   here runs that `init`**: it is the person's to run; the wiki is flagged and recovery stops at the marker;
/// * prikk 0.54.0 to 0.58.0's sentence for a **lost** marker (maintenance N-2), where 0.59.0 says the second sentence
///   above: `i/o error: required root-relative file is absent: FORMAT`, whole. **Measured** on the real 0.54.0, 0.55.0,
///   0.57.0 and 0.58.0 over a repository whose `.prikk/FORMAT` was removed (`status`, `log`, `verify` and `doctor` all
///   say it, exit 1). It is matched whole and from that sentence only: the file name is the marker's, so a message
///   about another required file, or one that says more, is not a lost marker;
/// * **prikk 0.61.0's two integrity errors** (W-1; measured on the published 0.61.0 and 0.62.0, which say the same),
///   which replace the first and the second above on those versions: `integrity error: the repository format marker
///   .prikk/FORMAT holds "<text>", which is not a well-formed format marker (one of 6, 7, 8 or 9 followed by a
///   newline): `prikk format upgrade` verifies the repository and writes format 9 (the number it held is not known,
///   and prikk before 0.61.0 does not open format 9); or restore …`, where `<text>` is now the marker's **whole
///   content, up to its first 64 bytes** (then `...`), byte by byte in the escapes `\\`, `\"`, `\n`, `\r`, `\t` and
///   `\xNN` (every other byte outside printable ASCII is `\xNN`): a marker of `x\n`, of `8` without its newline (0.61.0
///   says this sentence for it, not `unsupported format version: 8`) and of `8\r\n` are all this sentence; and the
///   lost marker's `integrity error: the format marker is lost (.prikk/FORMAT is absent): `prikk format upgrade`
///   verifies the repository and writes format 9 (prikk before 0.61.0 does not open format 9); …` (or `is empty`). The
///   two numbers of the advice are the same one, and the list and the version are read as numbers;
/// * **prikk 0.63.0's two** (M0-7; ledger PK-55; measured on the release binary, for a format 9 and a format 10
///   repository alike): the same two heads with other advice, `writes format 9, or 10 where the chain's anchor
///   (`.prikk/anchor/trust.container`) is there`, then `(the number it held is not known)` for a marker that is not well
///   formed and nothing for a lost one, with no *prikk before V* clause (`upgrade_advice` reads either advice, whole,
///   and no mix of them).
///
/// * **prikk 0.69.0's two** (P69-1; ledger PK-63; measured on the published binary): the same two heads, the list `6, 7, 8, 9, 10 or
///   11` in the first, and the advice `writes format 9, format 10 where the chain's anchor (`.prikk/anchor/trust.container`) is
///   there, or format 11 where the chain holds a record that moves a retired key's point earlier` (`advice_naming_format_11`),
///   then `(the number it held is not known)` for a marker that is not well formed and nothing for a lost one;
/// * **prikk 0.72.0's two** (P72-1; ledger PK-67; measured on the published binary): the same heads, the list `6, 7, 8, 9, 10, 11 or 12`,
///   and the advice `writes format 9, format 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there, format 11 where the
///   chain holds a record that moves a retired key's point earlier, or format 12 where it holds a retirement of an AUTHOR key`
///   (`advice_naming_format_12`), then `(the number it held is not known)` for a marker that is not well formed and nothing for a lost
///   one. A sentence with any word changed, cut short or followed by more is not read.
///
/// The text itself is never kept or shown: it is somebody's file. **Never a substring match**, as for
/// [`unsupported_format_version`]: only a whole sentence counts, and what follows the closing quote of the first is
/// checked word for word.
pub fn unreadable_format_marker(message: &str) -> bool {
    let message = message.trim();
    let message = message.strip_prefix("error:").map_or(message, str::trim);
    marker_read_as_no_number(message)
        || marker_not_well_formed(message)
        || lost_format_marker(message)
        || killed_init_marker(message)
        || lost_marker_before_0_59(message)
}

/// prikk 0.54.0 to 0.58.0's sentence for a lost marker (see [`unreadable_format_marker`]), whole, as measured.
fn lost_marker_before_0_59(message: &str) -> bool {
    message == "i/o error: required root-relative file is absent: FORMAT"
}

/// prikk's integrity error for a lost marker (see [`unreadable_format_marker`]): 0.59.0's and 0.61.0's, which differ in
/// the numbers only. The reason in the parentheses is one of the two known (`absent`, `empty`), and the advice that
/// follows (`upgrade_advice`) begins with the command that repairs it and stays on one line.
fn lost_format_marker(message: &str) -> bool {
    const HEAD: &str = "integrity error: the format marker is lost (.prikk/FORMAT is ";
    let Some(rest) = message.strip_prefix(HEAD) else {
        return false;
    };
    let Some(after_reason) = rest
        .strip_prefix("absent")
        .or_else(|| rest.strip_prefix("empty"))
    else {
        return false;
    };
    after_reason
        .strip_prefix("): ")
        .and_then(|advice| upgrade_advice(advice, false))
        .is_some_and(|tail| !tail.contains(['\n', '\r']))
}

/// prikk 0.61.0's integrity error for a marker that is not one of the formats it reads, **whole** (see
/// [`unreadable_format_marker`]): the marker's content in the byte escapes ([`after_byte_escaped_text`]), the list of
/// the formats prikk reads (`6, 7, 8 or 9`: numbers only), and the advice (`upgrade_advice`, which here says that the
/// number the marker held is not known).
fn marker_not_well_formed(message: &str) -> bool {
    const HEAD: &str = "integrity error: the repository format marker .prikk/FORMAT holds \"";
    const MIDDLE: &str = ", which is not a well-formed format marker (one of ";
    const AFTER_LIST: &str = " followed by a newline): ";
    let Some(rest) = message.strip_prefix(HEAD) else {
        return false;
    };
    let Some(after_text) = after_byte_escaped_text(rest) else {
        return false;
    };
    let Some((list, advice)) = after_text
        .strip_prefix(MIDDLE)
        .and_then(|l| l.split_once(AFTER_LIST))
    else {
        return false;
    };
    // `6, 7, 8 or 9`; `6 or 7` for two.
    list.replace(" or ", ", ").split(", ").all(is_format_number)
        && upgrade_advice(advice, true).is_some_and(|tail| !tail.contains(['\n', '\r']))
}

/// A format number as prikk writes one: decimal, at most nine digits, no leading zero.
fn is_format_number(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 9
        && n.bytes().all(|b| b.is_ascii_digit())
        && !(n.len() > 1 && n.starts_with('0'))
}

/// A prikk version, `<major>.<minor>.<patch>`, each a number as [`is_format_number`] reads one.
fn is_prikk_version(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| is_format_number(p))
}

/// What follows the part of the advice that names the repair, when `advice` begins with one of prikk's two forms of
/// it, **whole**, and goes on with the restore (`; or restore `). The rest of the advice is prikk's own, and the caller
/// bounds it. Each form is read as measured and a mix of two is neither:
///
/// * 0.59.0 to 0.62.0: [`advice_naming_the_older_prikk`];
/// * 0.63.0 (M0-7; ledger PK-55): [`advice_naming_the_anchor`];
/// * 0.69.0 to 0.71.0 (P69-1; PK-63): [`advice_naming_format_11`];
/// * 0.72.0 (P72-1; PK-67): [`advice_naming_format_12`].
fn upgrade_advice(advice: &str, held_unknown: bool) -> Option<&str> {
    let rest =
        advice.strip_prefix("`prikk format upgrade` verifies the repository and writes format ")?;
    advice_naming_the_older_prikk(rest, held_unknown)
        .or_else(|| advice_naming_the_anchor(rest, held_unknown))
        .or_else(|| advice_naming_format_11(rest, held_unknown))
        .or_else(|| advice_naming_format_12(rest, held_unknown))
        .filter(|tail| tail.starts_with("; or restore "))
}

/// `N (prikk before V does not open format N)`, with `the number it held is not known, and ` before `prikk before` when
/// `held_unknown` (0.61.0's not-well-formed marker). `N` is a format number and the same in both places, `V` a prikk
/// version. What follows the closing parenthesis.
fn advice_naming_the_older_prikk(rest: &str, held_unknown: bool) -> Option<&str> {
    let (writes, rest) = rest.split_once(" (")?;
    let rest = if held_unknown {
        rest.strip_prefix("the number it held is not known, and ")?
    } else {
        rest
    };
    let (version, rest) = rest
        .strip_prefix("prikk before ")?
        .split_once(" does not open format ")?;
    let (opens, tail) = rest.split_once(')')?;
    (is_format_number(writes) && is_prikk_version(version) && opens == writes).then_some(tail)
}

/// prikk 0.63.0's: `N, or M where the chain's anchor (`.prikk/anchor/trust.container`) is there`, followed, when
/// `held_unknown`, by ` (the number it held is not known)` and by nothing for a lost marker. `N` and `M` are format
/// numbers. What follows.
fn advice_naming_the_anchor(rest: &str, held_unknown: bool) -> Option<&str> {
    let (writes, rest) = rest.split_once(", or ")?;
    let (anchored, rest) =
        rest.split_once(" where the chain's anchor (`.prikk/anchor/trust.container`) is there")?;
    let tail = if held_unknown {
        rest.strip_prefix(" (the number it held is not known)")?
    } else {
        rest
    };
    (is_format_number(writes) && is_format_number(anchored)).then_some(tail)
}

/// prikk 0.69.0's (P69-1; PK-63): `9, format 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there, or format 11
/// where the chain holds a record that moves a retired key's point earlier`, followed, when `held_unknown`, by ` (the number it held
/// is not known)` and by nothing for a lost marker. **The three numbers are 9, 10 and 11, as 0.69.0 prints them**: the words are
/// those of [`FORMAT_11_ADVICE`]. What follows.
fn advice_naming_format_11(rest: &str, held_unknown: bool) -> Option<&str> {
    let rest = rest.strip_prefix("9, format 10")?;
    let rest = rest.strip_prefix(
        " where the chain's anchor (`.prikk/anchor/trust.container`) is there, or format 11",
    )?;
    let rest = FORMAT_11_ADVICE
        .iter()
        .find_map(|(words, _)| rest.strip_prefix(words))?;
    if held_unknown {
        rest.strip_prefix(" (the number it held is not known)")
    } else {
        Some(rest)
    }
}

/// prikk 0.72.0's (P72-1; PK-67): `9, format 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there, format 11 where the
/// chain holds a record that moves a retired key's point earlier, or format 12 where it holds a retirement of an AUTHOR key`, followed,
/// when `held_unknown`, by ` (the number it held is not known)` and by nothing for a lost marker. **Word for word**, as 0.72.0 prints it:
/// the clauses are those of [`FORMAT_11_ADVICE`] and [`FORMAT_12_ADVICE`], and 0.69.0's form (`, or format 11 …` last) is
/// [`advice_naming_format_11`]'s. What follows.
fn advice_naming_format_12(rest: &str, held_unknown: bool) -> Option<&str> {
    let rest = rest.strip_prefix("9, format 10")?;
    let rest = rest.strip_prefix(
        " where the chain's anchor (`.prikk/anchor/trust.container`) is there, format 11",
    )?;
    let rest = FORMAT_11_ADVICE
        .iter()
        .find_map(|(words, _)| rest.strip_prefix(words))?;
    let rest = rest.strip_prefix(", or format 12")?;
    let rest = FORMAT_12_ADVICE
        .iter()
        .find_map(|(words, _)| rest.strip_prefix(words))?;
    if held_unknown {
        rest.strip_prefix(" (the number it held is not known)")
    } else {
        Some(rest)
    }
}

/// What follows the closing double quote of a marker's content as prikk 0.61.0 prints it, when `rest` starts inside
/// the quotes: the file's bytes (its first 64, then `...`), each printable ASCII byte as it is, and the others as `\n`,
/// `\r`, `\t`, `\\`, `\"` or `\xNN` (two lower-case hex digits). A bare quote ends it, and nothing outside printable
/// ASCII stands in it as itself.
fn after_byte_escaped_text(rest: &str) -> Option<&str> {
    let mut chars = rest.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return rest.get(at + 1..),
            '\\' => match chars.next()?.1 {
                '\\' | '"' | 'n' | 'r' | 't' => {}
                'x' => {
                    for _ in 0..2 {
                        if !matches!(chars.next()?.1, '0'..='9' | 'a'..='f') {
                            return None;
                        }
                    }
                }
                _ => return None,
            },
            ' '..='~' => {}
            _ => return None,
        }
    }
    None
}

/// prikk 0.59.0's refusal for what a killed `init` leaves (see [`unreadable_format_marker`]), whole.
fn killed_init_marker(message: &str) -> bool {
    message
        == "precondition not met: the format marker .prikk/FORMAT is absent: an `init` did not finish here: `prikk init` finishes it"
}

/// prikk's integrity error for a marker it cannot read as a number (maintenance M20), whole; see
/// [`unreadable_format_marker`].
fn marker_read_as_no_number(message: &str) -> bool {
    const HEAD: &str = "integrity error: the repository format marker .prikk/FORMAT holds \"";
    const MIDDLE: &str = ", which is not a format number this version reads (it reads formats ";
    let Some(rest) = message.strip_prefix(HEAD) else {
        return false;
    };
    let Some(after_text) = after_debug_escaped_text(rest) else {
        return false;
    };
    let Some(list) = after_text
        .strip_prefix(MIDDLE)
        .and_then(|l| l.strip_suffix(')'))
    else {
        return false;
    };
    // `6 and 7`, `6, 7 and 8`: format numbers, as many as prikk reads.
    let numbers = list.replace(" and ", ", ");
    let mut any = false;
    for n in numbers.split(", ") {
        if n.is_empty()
            || n.len() > 9
            || !n.bytes().all(|b| b.is_ascii_digit())
            || (n.len() > 1 && n.starts_with('0'))
        {
            return false;
        }
        any = true;
    }
    any
}

/// What follows the closing double quote of a string written with Rust's `Debug` escapes, when `rest` starts inside
/// one: a bare quote ends it, and a backslash must start one of the escapes `Debug` writes.
fn after_debug_escaped_text(rest: &str) -> Option<&str> {
    let mut chars = rest.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return rest.get(at + 1..),
            '\\' => match chars.next()?.1 {
                '\\' | '"' | 'n' | 'r' | 't' | '0' => {}
                'u' => {
                    if chars.next()?.1 != '{' {
                        return None;
                    }
                    let mut digits = 0;
                    loop {
                        match chars.next()?.1 {
                            '}' => break,
                            h if h.is_ascii_hexdigit() && digits < 6 => digits += 1,
                            _ => return None,
                        }
                    }
                    if digits == 0 {
                        return None;
                    }
                }
                _ => return None,
            },
            _ => {}
        }
    }
    None
}

/// What inklkunn needs of a repository. Every method is a read; nothing here takes a write lock (STO-5).
///
/// **Every method blocks the calling thread** for up to the admission wait plus the verb's deadline (five
/// minutes for `verify`); an async caller runs it on a blocking thread. Arguments are checked for shape
/// before anything runs ([`StorageError::InvalidArgument`]): a view is `heads/<name>` (or `tags/`,
/// `remotes/`), a block id is 64 lower-case hex characters, a path is repository-relative without `.` or
/// `..` components.
pub trait Storage: Send + Sync {
    /// The open views and their state ids.
    fn views(&self, repo: &Path) -> Result<Views>;
    /// Every view, **closed ones included** (`branch list --all`), each with its `closed` flag. A closed view keeps
    /// its name: prikk makes no branch of that name again (handoff 005 K12). **Required, with no default:** an
    /// implementation that answered with the open views would let a closed view's name be taken again unnoticed, so
    /// each says what it has (a double with no closed views answers [`Storage::views`]).
    fn all_views(&self, repo: &Path) -> Result<Views>;
    /// The files at a point, optionally under a path prefix (whole components).
    fn tree(&self, repo: &Path, point: &Point, prefix: Option<&str>) -> Result<Tree>;
    /// One file's metadata at a point.
    fn stat(&self, repo: &Path, point: &Point, path: &str) -> Result<FileMeta>;
    /// One file's bytes at a point, refused when larger than `max_bytes`.
    fn read(&self, repo: &Path, point: &Point, path: &str, max_bytes: u64) -> Result<Vec<u8>>;
    /// The sealed history of a **view**, newest first, at most `limit` blocks (the implementation's default
    /// when `None`). A block id is refused ([`StorageError::InvalidArgument`]): prikk's `log` cannot start from
    /// a block, and answers an empty list with exit 0 if asked to (ledger PK-36). `limit` may be as large as
    /// the history, which is how a whole history is read.
    fn history(&self, repo: &Path, view: &Point, limit: Option<u64>) -> Result<History>;
    /// What one block or patch changed.
    fn change(&self, repo: &Path, id: &str) -> Result<Change>;
    /// What changed between two points, restricted to `paths` when given.
    fn diff(&self, repo: &Path, from: &Point, to: &Point, paths: &[&str]) -> Result<Diff>;
    /// The size of a point without writing it.
    fn plan(&self, repo: &Path, point: &Point) -> Result<Materialized>;
    /// Write the files at a point into `<scratch>/<name>`. **`scratch` is the one directory the call may
    /// write** (it is what the sandbox binds read-write; it must exist and must not overlap the
    /// repository); `name` is one plain path component that does not exist there yet.
    fn materialize(
        &self,
        repo: &Path,
        point: &Point,
        scratch: &Path,
        name: &str,
        bounds: ExtractBounds,
    ) -> Result<Materialized>;
    /// Verify the repository. A failed verdict is `Ok(Verification { verdict.ok: false, .. })`, **and only a
    /// complete report is a verdict**: a failing report in which a stage ran out of memory, halted, or was
    /// left unevaluated for a reason the report does not give as a finding ([`Verification::is_partial`]) is
    /// [`Unavailable::CeilingExceeded`] when a memory ceiling was set (every production call sets one) and
    /// [`StorageError::Damaged`] when none was. A resource limit is never shown as damage to the repository.
    fn verify(&self, repo: &Path) -> Result<Verification>;
    /// The repository's active write-ahead log and its unsealed queue (`prikk status`): what recovery reads to
    /// tell a patch waiting for its seal from a torn one. The default is **unable**, so that a storage that does
    /// not implement it can never be mistaken for one that found nothing.
    fn status(&self, repo: &Path) -> Result<RepoStatus> {
        let _ = repo;
        Err(StorageError::Driver {
            verb: "status",
            detail: "this storage cannot report the repository's status".to_owned(),
        })
    }
}
