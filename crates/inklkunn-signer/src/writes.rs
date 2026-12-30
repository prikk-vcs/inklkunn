//! The write sequence (internal design SGN-3): the only code in inklkunn that runs a prikk write verb.
//! Every write runs confined with the repository writable and the key directory read-only, under the
//! server-kept deadline and a memory ceiling; the environment carries seed-file *paths* and key ids, never
//! a seed. Reads the sequence needs (`log` after a seal) run with the repository read-only and no keys.
//! The runner is private: only the named operations exist, no "run any verb".

use std::path::Path;
use std::time::Duration;

use inklkunn_prikk::sandbox::{CallLimits, Mounts, Run, Sandbox};
use inklkunn_prikk::storage::{Change, History, HistoryBlock, RepoStatus, Verification};
use inklkunn_prikk::{
    FormatError, classify_format_error, parse_report, parse_status, schema, without_leading_notices,
};
use serde::Deserialize;

use crate::cost::{self, WriteVerb};
use crate::keys::{KeyDir, Role};
use crate::recover::text::{
    CompletionPlan, Discarded, DoctorReport, HeldLock, UncommitPlan, parse_completion_plan,
    parse_discard_output, parse_doctor_output, parse_uncommit_done, parse_uncommit_plan,
    parse_unlock_output, uncommit_is_unknown,
};

/// Why a write did not happen (or did not complete).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignerError {
    /// prikk refused and said why; nothing changed. The text is prikk's (operator text).
    Refused(String),
    /// The repository's format is one this prikk is **known not to read** (`error: unsupported format version: N`, whole,
    /// exit 1, from a prikk older than the first that reads N: prikk 0.55.0 and 0.56.0 on a wiki made under 0.57.0,
    /// format 8). **An operator's mismatch**: nothing was done, and it is no case for recovery (it is never a refusal
    /// about what was asked, and never `Incomplete` or `NeedsRecovery`); the answer is the prikk that made the wiki, or a
    /// restore.
    UnsupportedFormat {
        /// The format version prikk named.
        version: u64,
    },
    /// The same sentence from a prikk that is **not known to refuse that format** (maintenance M17), or prikk's integrity
    /// error for a marker that is not a format number at all (M20): the format marker is damaged or unknown. Nothing was
    /// done, and nothing is said to be intact; the wiki is for recovery, which stops at `format-marker` and points at
    /// the runbook.
    FormatMarker {
        /// The format version prikk named; `None` when the marker holds no number prikk could read.
        version: Option<u64>,
    },
    /// The repository's **current branch was closed outside inklkunn** (maintenance M0-5): prikk refuses what names no
    /// ref, `worktree-status` among it, so every change to the wiki stops until the operator acts. inklkunn closes no
    /// branch. **The text is inklkunn's and says the way out; prikk's advice is never repeated.** Nothing was done by the
    /// call that met it. Also the answer for a closed **`heads/main` that is not the current branch** (prikk 0.65.0 refuses a
    /// write that names it, M0-28), where the text does not call it current (M0-29).
    CurrentBranchClosed {
        /// The branch, as prikk named it.
        branch: String,
    },
    /// A view that is **not** the current branch was closed outside inklkunn (maintenance M0-8): prikk refuses to switch
    /// to it, so nothing more is signed into it. inklkunn opens no closed branch again (what prikk's own `seal --ref` did to one through 0.64.0 is measured in the operator's guide),
    /// and its name stays taken. Also the answer where prikk 0.65.0 refuses a write that names the closed ref (M0-28; `heads/main` is
    /// [`SignerError::CurrentBranchClosed`]'s). The text is inklkunn's and never carries prikk's advice to reopen; nothing was done by
    /// the call that met it.
    ViewClosed {
        /// The view, as prikk named it.
        view: String,
    },
    /// prikk refused to write on a view whose **history holds records signed by a maintainer key the repository no
    /// longer trusts** (prikk 0.66.0 and later, ledger PK-59; maintenance P66-2): every write to a wiki that retired a key
    /// the way inklkunn 0.7.0 retires one. Nothing was written by the call that met it. **The text is inklkunn's and names
    /// the prikk that still writes such a wiki; prikk's advice (to trust the removed key again) is never repeated**: on a
    /// wiki retired so, it would let the retired key sign again. **Transitional, deleted by 0.8.0's floor move (P-3).**
    HistoryNotTrusted {
        /// The view whose history prikk judged, as prikk named it.
        branch: String,
        /// The repository's format, as its marker says ([`inklkunn_prikk::history_trust::format_of`]); `None` when it
        /// could not be read, and then no range is named.
        format: Option<u64>,
    },
    /// As [`SignerError::HistoryNotTrusted`] in what prikk said, where **no retirement of this wiki explains** the records
    /// (P66-5): prikk's sentence covers every untrusted record, not only a retired key's. It is taken for a possible
    /// compromise, and no prikk is named as a way out. **Transitional, deleted by 0.8.0's floor move (P-3).**
    HistoryUnexplained {
        /// The view whose history prikk judged, as prikk named it.
        branch: String,
    },
    /// As [`SignerError::HistoryNotTrusted`] in what prikk said, where whether a retirement explains the records **could
    /// not be checked** (P66-5). Never read as a retirement. **Transitional, deleted by 0.8.0's floor move (P-3).**
    HistoryUnchecked {
        /// The view whose history prikk judged, as prikk named it.
        branch: String,
        /// Why the check could not answer, for operators.
        why: String,
    },
    /// The call could not run (spawn, a missing tool), or was stopped at its bound. **After a stopped
    /// `commit` the repository's state is not known**: read `log` and `status` before retrying.
    Unavailable(String),
    /// What prikk printed of the repository could not be read.
    Damaged(String),
    /// prikk says the repository's **trust chain is damaged** (format 10; M0-7, M0-10): damage, never a
    /// [`SignerError::Refused`]. The text is prikk's.
    TrustChainDamaged(String),
    /// Another act is writing this wiki (another thread, or another process such as the command line beside a
    /// running server), and holds its write lock. **Nothing was done.** Try again when it is over.
    Busy {
        /// The wiki.
        wiki: String,
        /// The process that holds the lock, when it could be read (a courtesy for the operator).
        holder: Option<u32>,
    },
    /// **A permanent removal has this wiki** (RFC 013 D-11): its marker stands. Nothing was done; the wiki takes no change until the
    /// removal is finished.
    Removing {
        /// The wiki.
        wiki: String,
    },
    /// The call was stopped by its memory ceiling (`RLIMIT_DATA`; threat model C-9a). **Not a refusal and not a
    /// failed check**: nothing is wrong with what was asked, the call needed more memory than its ceiling
    /// allowed. Where the repository is depends on the step the caller was at.
    CeilingExceeded {
        /// The prikk verb that was stopped.
        verb: String,
        /// The ceiling it ran under, in bytes.
        bytes: u64,
    },
    /// `commit` succeeded and `seal` did not: a queued patch awaits recovery (RFC 004).
    Incomplete {
        /// Which step failed.
        step: &'static str,
        /// What prikk said.
        detail: String,
    },
    /// The wiki's repository does not verify (or `verify` could not be asked), and a step that must start from a
    /// verified repository was therefore **not taken; nothing was changed**. The wiki needs recovery first
    /// (handoff 004, P2′). The text is for operators.
    NeedsRecovery(String),
    /// The change is committed **and sealed**; only reading its ids back failed. Nothing needs recovery;
    /// the ids are in `log`.
    SealedButUnread(String),
    /// The call completed, but the temporary directory of decrypted seeds could not be removed. The operator
    /// removes the directories named `inklkunn-seeds-*` under the seed directory.
    SeedsNotRemoved,
}

impl std::fmt::Display for SignerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SignerError::Refused(m) => write!(f, "prikk refused the write: {m}"),
            SignerError::UnsupportedFormat { version } => write!(
                f,
                "prikk cannot open this wiki's repository, and nothing was done: {}",
                inklkunn_prikk::unsupported_format_sentence(*version)
            ),
            SignerError::FormatMarker { version } => write!(
                f,
                "prikk cannot open this wiki's repository, and nothing was done: {}",
                inklkunn_prikk::marker_sentence(*version)
            ),
            SignerError::CurrentBranchClosed { branch } => {
                if branch == FIRST_VIEW {
                    // Said without "current": a closed `heads/main` is not always the current branch (0.65.0; M0-29).
                    write!(
                        f,
                        "`{branch}` was closed outside inklkunn, and inklkunn closes no branch. {WHO_CAN_CLOSE}. "
                    )?;
                    // Nothing to switch to: inklkunn opens no closed branch again, and making another needs a key no
                    // operator holds.
                    write!(
                        f,
                        "inklkunn does not open `{FIRST_VIEW}` again: restore the server from a backup taken before it was closed"
                    )
                } else {
                    write!(
                        f,
                        "the repository's current branch, `{branch}`, was closed outside inklkunn, and inklkunn closes no branch. {WHO_CAN_CLOSE}. "
                    )?;
                    write!(
                        f,
                        "To go on: stop the server; in the wiki's repository directory run `prikk branch switch {FIRST_VIEW}` there as the service's user. If prikk answers that the switch is in the way of its files (prikk before 0.64.0), move everything except `.prikk` to a place outside the data directory first, then run it again. Keep what you moved until the wiki takes changes again. `{branch}` stays closed"
                    )
                }
            }
            SignerError::ViewClosed { view } => write!(
                f,
                "the view `{view}` was closed outside inklkunn and takes no more changes; inklkunn closes no branch and opens none again. {WHO_CAN_CLOSE}. Only a server restored from a backup taken before it was closed has the view open"
            ),
            SignerError::HistoryNotTrusted { branch, format } => {
                write!(f, "{}", history_not_trusted_sentence(branch, *format))
            }
            SignerError::HistoryUnexplained { branch } => {
                write!(f, "{}", history_unexplained_sentence(branch))
            }
            SignerError::HistoryUnchecked { branch, why } => {
                write!(f, "{}", history_unchecked_sentence(branch, why))
            }
            SignerError::Unavailable(m) => write!(f, "the write could not run to completion: {m}"),
            SignerError::Damaged(m) => write!(f, "prikk's output could not be read: {m}"),
            SignerError::TrustChainDamaged(m) => {
                write!(f, "prikk says the repository is damaged: {m}")
            }
            SignerError::Removing { wiki } => write!(
                f,
                "wiki {wiki} is under maintenance (a permanent removal); nothing was done, try again when it is finished"
            ),
            SignerError::Busy { wiki, holder } => match holder {
                Some(pid) => write!(
                    f,
                    "wiki {wiki} is being written by process {pid}; nothing was done, try again when it is finished"
                ),
                None => write!(
                    f,
                    "wiki {wiki} is being written by another process; nothing was done, try again when it is finished"
                ),
            },
            SignerError::CeilingExceeded { verb, bytes } => write!(
                f,
                "`{verb}` was stopped by its memory ceiling ({bytes} bytes); it is not refused and not failed, it needs more memory"
            ),
            SignerError::Incomplete { step, detail } => {
                write!(
                    f,
                    "the change is committed but `{step}` failed; recovery must complete it: {detail}"
                )
            }
            SignerError::NeedsRecovery(m) => {
                write!(f, "the wiki needs recovery first; nothing was changed: {m}")
            }
            SignerError::SealedButUnread(m) => {
                write!(
                    f,
                    "the change is sealed but its ids could not be read back: {m}"
                )
            }
            SignerError::SeedsNotRemoved => write!(
                f,
                "the call completed but a temporary directory of decrypted seeds could not be removed; \
                 remove the directories named `inklkunn-seeds-*` under the seed directory"
            ),
        }
    }
}

impl std::error::Error for SignerError {}

/// What an operator is told with a branch closed outside inklkunn (M0-8): who could have done it. **A close needs a
/// maintainer key the repository trusts, not the wiki's own**: `prikk trust maintainer add` asks for no existing key
/// (measured on 0.63.0), so whoever can write the repository's files can adopt theirs.
const WHO_CAN_CLOSE: &str = "Closing a branch needs a maintainer key this repository trusts, and whoever can write the repository's files can add one of their own: if no one you know closed it, treat this wiki's maintainer key as exposed and the data directory as written by someone else (`docs/KEYS.md`, the compromise runbook; `prikk trust maintainer list` in the repository shows every key it trusts)";

/// What an operator is told when prikk 0.66.0 or later refuses to write on `branch` over untrusted records that **no
/// retirement of this wiki explains** (P66-5). No prikk is named: an older one would write on, over history that may be
/// someone else's. **Transitional, deleted by 0.8.0's floor move (P-3).**
pub fn history_unexplained_sentence(branch: &str) -> String {
    format!(
        "this wiki's history holds records signed by a maintainer key this repository does not trust, and no retirement of this wiki explains them (`{branch}`); nothing was written. Treat it as a possible compromise: {UNEXPLAINED_RUNBOOK}"
    )
}

/// What an operator is told of the same refusal where the retirement check could not answer (P66-5). **Transitional,
/// deleted by 0.8.0's floor move (P-3).**
pub fn history_unchecked_sentence(branch: &str, why: &str) -> String {
    format!(
        "this wiki's history holds records signed by a maintainer key this repository does not trust (`{branch}`), and inklkunn could not check whether a retirement of this wiki explains them ({why}); nothing was written. Until that is known, do not take them for a retirement's: {UNEXPLAINED_RUNBOOK}"
    )
}

/// Who could have left records that nothing explains, and where the operator goes (as [`WHO_CAN_CLOSE`] says for a
/// closed branch).
const UNEXPLAINED_RUNBOOK: &str = "whoever can write the repository's files can add a maintainer key of their own, sign with it and remove it, so if no one you know did this, treat this wiki's maintainer key as exposed and the data directory as written by someone else (`docs/KEYS.md`, the compromise runbook; `prikk trust maintainer list` in the repository shows every key it trusts)";

/// What an operator is told when prikk 0.66.0 or later refuses to write on `branch` because a removed key signed its
/// history (P66-2) and this wiki's retirements explain every such record (P66-5), with the prikk that still writes this
/// wiki read from its `format`. **Never prikk's advice**: no text
/// here names `trust maintainer add`, `retire`, `rotate` or `format upgrade` as a way out. **Transitional, deleted by
/// 0.8.0's floor move (P-3).**
pub fn history_not_trusted_sentence(branch: &str, format: Option<u64>) -> String {
    let (major, minor, patch) = inklkunn_prikk::history_trust::REFUSES_REMOVED_KEY_HISTORY;
    format!(
        "this wiki retired a maintainer key by taking it out of the repository's trust, the way prikk before 0.61.0 needs, and prikk {major}.{minor}.{patch} and later write nothing on history such a key signed (`{branch}`); nothing was lost. {}",
        history_way_out(format)
    )
}

/// The way out for a wiki that prikk 0.66.0 and later no longer write (P66-2), said the same wherever it is said: the
/// prikk to run, until inklkunn 0.8.0 converts the wiki. **Transitional, deleted by 0.8.0's floor move (P-3).**
pub fn history_way_out(format: Option<u64>) -> String {
    // A format only a prikk that refuses reads (11): there is no prikk to run (P69-4).
    if let Some(none) = inklkunn_prikk::history_trust::no_prikk_writes(format) {
        return format!(
            "Until inklkunn 0.8.0 converts the wiki it takes no change, and there is no prikk to run for it: {none} (docs/KEYS.md, the retirement section)"
        );
    }
    format!(
        "To go on, run {} for this server until inklkunn 0.8.0 converts the wiki (docs/KEYS.md, the retirement section)",
        inklkunn_prikk::history_trust::writing_prikk(format)
    )
}

/// The view, where `why` is prikk's refusal of a write because the history it builds on holds records the repository
/// does not trust (prikk 0.66.0, ledger PK-59: `seal`, `branch create --from` and its other writers that build on history;
/// measured on the published binary, P66-0). prikk types the refusal (`history-not-trusted`) but prints the id nowhere, so
/// the sentence is read. The refusal's **first line** must be that sentence from its start: `precondition not met: cannot
/// <what>: the history of <ref> holds records this repository does not trust (`, `<what>` a few lower-case words and a
/// ref (`seal`, `create heads/<name>`), the ref one word beginning `heads/`. A line that only holds the words somewhere,
/// or a later line that is the sentence, is not this.
pub(crate) fn history_not_trusted(why: &str) -> Option<&str> {
    let rest = why
        .lines()
        .next()?
        .strip_prefix("precondition not met: cannot ")?;
    let (what, rest) = rest.split_once(": the history of ")?;
    let (view, _) = rest.split_once(" holds records this repository does not trust (")?;
    let what_ok = !what.is_empty()
        && what.len() <= 128
        && what.split(' ').all(|w| {
            !w.is_empty() && (w.bytes().all(|b| b.is_ascii_lowercase()) || w.starts_with("heads/"))
        });
    (what_ok && view.starts_with("heads/") && !view.contains(char::is_whitespace)).then_some(view)
}

/// The ids a sealed change leaves behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedIds {
    /// The sealed block.
    pub block_id: String,
    /// The patches it seals.
    pub patch_ids: Vec<String>,
    /// The view's state id after the seal.
    pub ref_state_id: String,
}

/// The view a wiki's first change is made on. Every other view is forked from it, or from a view that was, so it has a
/// block exactly when the wiki has history.
pub(crate) const FIRST_VIEW: &str = "heads/main";

/// The wall-time bound for one write call.
pub const WRITE_DEADLINE: Duration = Duration::from_secs(120);
/// `status --format json`: the pinned schema name (ledger PK-27).
pub(crate) const STATUS_REPORT: &str = "status-report-v1";
/// `worktree-status --format json`.
pub(crate) const WORKTREE_REPORT: &str = "worktree-status-report-v1";

/// `archive export --format json`: the pinned schema name (ledger PK-23; measured on prikk 0.55.0).
pub(crate) const ARCHIVE_REPORT: &str = "prepo-export-report-v1";

/// What the signer reads from `archive export`'s report.
#[derive(Debug, Deserialize)]
pub(crate) struct ArchiveReport {
    /// The export completed.
    pub(crate) ok: bool,
    /// The archive's size in bytes, which the signer checks against the file it finds.
    pub(crate) total_bytes: u64,
    /// The repository format the archive carries.
    pub(crate) repository_format: u64,
    /// The prikk that wrote it.
    pub(crate) tool_version: String,
}

/// What the write sequence reads from `status`: the current branch and the queue.
#[derive(Debug, Deserialize)]
pub(crate) struct StatusReport {
    /// The repository's current branch (`heads/<name>`), absent in a repository with none.
    pub(crate) current_branch: Option<String>,
    /// Patches committed and not yet sealed.
    pub(crate) queue: QueueReport,
}

/// The unsealed queue.
#[derive(Debug, Deserialize)]
pub(crate) struct QueueReport {
    /// How many patches wait for a seal.
    pub(crate) count: u64,
}

/// What the write sequence reads from `worktree-status`: whether the worktree matches the baseline.
#[derive(Debug, Deserialize)]
pub(crate) struct WorktreeReport {
    /// No change and no declaration against the baseline.
    pub(crate) clean: bool,
}

/// What recovery reads from `worktree-status`: where the worktree is, and how it differs from its baseline. The
/// fields beyond `clean` are the report's own (`worktree-status-report-v1`, measured on prikk 0.55.0); a report that
/// lacks one is damaged and nothing is restored from it.
#[derive(Debug, Deserialize)]
pub(crate) struct WorktreeFull {
    /// The ref the worktree is a copy of.
    #[serde(rename = "ref")]
    pub(crate) reference: Option<String>,
    /// No change and no declaration against the baseline.
    pub(crate) clean: bool,
    /// Every path that differs.
    pub(crate) changes: Vec<WorktreeChange>,
    /// Every rename declared with `mv` and not yet committed.
    pub(crate) declarations: Vec<WorktreeDeclaration>,
}

/// One path that differs from the baseline.
#[derive(Debug, Deserialize)]
pub(crate) struct WorktreeChange {
    pub(crate) path: String,
    /// `modified`, `missing`, `untracked`, or a kind this build does not know (and so does not restore).
    pub(crate) kind: String,
}

/// One declared rename.
#[derive(Debug, Deserialize)]
pub(crate) struct WorktreeDeclaration {
    pub(crate) old_path: String,
    pub(crate) new_path: String,
}

/// Where a signing call gets its seed from. A call asks for **one role** and is handed a key directory that
/// holds that role's seed only (RFC 002 C-1a, C-1c: `commit` parses attacker-influenced paths and content with
/// the repository writable, and must not be able to read the maintainer seed). The key store's implementation
/// decrypts the seed for exactly the call and removes it afterwards; the bootstrap signer's hands out its plain
/// directory restricted to the role.
pub(crate) trait SeedAccess {
    /// Run `f` with the key directory of `role`.
    fn with_role<T>(
        &self,
        role: Role,
        f: impl FnOnce(&KeyDir) -> Result<T, SignerError>,
    ) -> Result<T, SignerError>;
}

/// What a call's memory ceiling is sized by: the repository whose store a fresh walk measures, and the bytes of
/// the change the verb reads whole (`commit`, `seal`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sizing<'a> {
    pub(crate) repo: Option<&'a Path>,
    pub(crate) change_bytes: u64,
}

impl<'a> Sizing<'a> {
    /// Sized by the repository's store alone.
    pub(crate) fn repo(repo: &'a Path) -> Self {
        Sizing {
            repo: Some(repo),
            change_bytes: 0,
        }
    }

    /// Sized by the repository's store and a change of `change_bytes`.
    pub(crate) fn change(repo: &'a Path, change_bytes: u64) -> Self {
        Sizing {
            repo: Some(repo),
            change_bytes,
        }
    }

    /// No repository: a flat verb.
    pub(crate) fn none() -> Self {
        Sizing {
            repo: None,
            change_bytes: 0,
        }
    }
}

/// A maintainer key adopted in a repository's trust store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TrustedKey {
    /// The id it is adopted under.
    pub(crate) key_id: String,
    /// Its public key, 64 lower-case hex characters.
    pub(crate) public_key: String,
}

/// Read `prikk trust maintainer list --format json` strictly.
pub(crate) fn parse_trust_list(bytes: &[u8]) -> Result<Vec<TrustedKey>, SignerError> {
    let damaged = |what: &str| SignerError::Damaged(format!("`trust maintainer list` {what}"));
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| damaged("printed no report"))?;
    if value
        .get("schema_version")
        .and_then(serde_json::Value::as_str)
        != Some("trust-list-v1")
    {
        return Err(damaged(
            "printed a report of a schema this build does not read",
        ));
    }
    let keys = value
        .get("keys")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| damaged("named no list of keys"))?;
    let mut out: Vec<TrustedKey> = Vec::with_capacity(keys.len());
    for key in keys {
        let text = |field: &str| key.get(field).and_then(serde_json::Value::as_str);
        let (Some(key_id), Some(public_key)) = (text("key_id"), text("public_key")) else {
            return Err(damaged("listed a key without an id and a public key"));
        };
        let hex = public_key.len() == 64
            && public_key
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if key_id.is_empty() || !hex || out.iter().any(|k| k.key_id == key_id) {
            return Err(damaged(
                "listed a key of a shape prikk does not issue, or an id twice",
            ));
        }
        out.push(TrustedKey {
            key_id: key_id.to_owned(),
            public_key: public_key.to_owned(),
        });
    }
    Ok(out)
}

/// What the repository trusts, as far as it could be read (W-3).
///
/// Normally the whole list (`trust maintainer list`). In a **format-9 repository whose current branch is closed**, prikk
/// 0.61.0 and later refuse the list altogether (`precondition not met: .prikk/current-branch names <branch>, which is
/// closed`), and whoever closed the branch may be a key being retired: an act of the key must not stop its
/// retirement. The listing is then made from `trust maintainer check` (which does not read the pointer) for the ids the
/// caller knows, and says so in [`TrustListing::among`]: it is exact for those ids and blind to any other adopted key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TrustListing {
    /// The adopted keys found: all of them, or those among [`TrustListing::among`].
    pub(crate) keys: Vec<TrustedKey>,
    /// `None` when prikk listed every adopted key; the ids that were asked about when it refused to list them.
    pub(crate) among: Option<Vec<String>>,
}

/// The most key ids asked about one by one when prikk refuses the list. It is a bound on the loop and is not met: a key
/// record names at most 258 ids (the current key, 256 superseded ones and the one being retired).
const MAX_ASKED: usize = 1024;

/// The branch, where `why` is prikk's refusal of a call because the repository's current branch is closed (the rule is
/// old, prikk 0.42.0; this beginning has not changed through 0.63.0, whose advice after it is new). The refusal's
/// **first line** must be that sentence from its start:
/// `precondition not met: .prikk/current-branch names <ref>, which is closed;`, the ref one word. A line that only holds
/// the words somewhere, or a later line that is the sentence, is not this.
pub(crate) fn closed_current_branch(why: &str) -> Option<&str> {
    why.lines()
        .next()
        .and_then(|line| line.strip_prefix("precondition not met: .prikk/current-branch names "))
        .and_then(|rest| rest.split_once(", which is closed;"))
        .map(|(view, _)| view)
        .filter(|view| !view.is_empty() && !view.contains(char::is_whitespace))
}

/// The view, where `why` is prikk's refusal to switch to a closed branch (M0-8; the same on 0.54.0 and 0.63.0). The
/// refusal's **first line** must be that sentence from its start:
/// `precondition not met: <ref> is closed; switch to an open branch`, the ref one word. A line that only holds the
/// words somewhere, or a later line that is the sentence, is not this.
pub(crate) fn closed_view(why: &str) -> Option<&str> {
    why.lines()
        .next()
        .and_then(|line| line.strip_prefix("precondition not met: "))
        .and_then(|rest| rest.split_once(" is closed; switch to an open branch"))
        .map(|(view, _)| view)
        .filter(|view| view.starts_with("heads/") && !view.contains(char::is_whitespace))
}

/// The view, where `why` is prikk's refusal to read a worktree whose **branch pointer was torn by an interrupted switch** (prikk 0.64.0 and
/// later, measured on 0.70.0; RM-O12): `precondition not met: .prikk/current-branch is malformed (<what>); a branch switch to <view> was interrupted; run
/// `prikk branch switch <view>` to finish it.` The refusal's **first line** must be that sentence from its start to its end, the view one
/// word beginning `heads/` and named twice alike; what stands in the parentheses is prikk's and differs by what it found. A line that only
/// holds the words somewhere, one with anything after the final stop, or a later line that is the sentence, is not this. **prikk's
/// advice is not repeated by inklkunn**: it is the designed stop where recovery names a person to look.
pub(crate) fn interrupted_switch(why: &str) -> Option<&str> {
    let rest = why
        .lines()
        .next()?
        .strip_prefix("precondition not met: .prikk/current-branch is malformed (")?;
    let (detail, rest) = rest.split_once("); a branch switch to ")?;
    let (view, rest) = rest.split_once(" was interrupted; run `prikk branch switch ")?;
    let tail = rest.strip_prefix(view)?;
    (!detail.is_empty()
        && !detail.contains(['(', ')', '\n'])
        && view.starts_with("heads/")
        && !view.contains(char::is_whitespace)
        && tail == "` to finish it.")
        .then_some(view)
}

/// The ref, where `why` is prikk's refusal of a write that names a ref **that is closed** (prikk 0.65.0, maintenance M0-28:
/// `commit --ref`, `seal --ref`, `merge --into` and `branch create` refuse before their first write; before 0.65.0 these
/// wrote, or refused for another reason). The refusal's **first line** must be that sentence from its start:
/// `precondition not met: <ref> is closed; `prikk branch reopen <ref>` opens it again`, the ref one word beginning `heads/`
/// and named twice alike, and nothing after the sentence on that line but a `;` and prikk's further advice (the form the same
/// sentence has when the call names no ref, which the signer never makes). A line that only holds the words somewhere, or a
/// later line that is the sentence, is not this. **prikk's advice to reopen is never repeated by inklkunn**: the signer
/// answers with its own sentence (`inklkunn opens no closed branch again`).
pub(crate) fn closed_ref(why: &str) -> Option<&str> {
    let rest = why.lines().next()?.strip_prefix("precondition not met: ")?;
    let (view, rest) = rest.split_once(" is closed; `prikk branch reopen ")?;
    let tail = rest.strip_prefix(view)?.strip_prefix("` opens it again")?;
    (view.starts_with("heads/")
        && !view.contains(char::is_whitespace)
        && (tail.is_empty() || tail.starts_with(';')))
    .then_some(view)
}

/// A maintainer key id as it may be put in a `trust maintainer` argument vector: ASCII letters, digits, `-` and `_`, at
/// most 128 characters, **not beginning with `-`** (it would read as an option). inklkunn makes its own ids, which
/// are of this shape.
fn check_key_id(key_id: &str) -> Result<(), SignerError> {
    let shaped = !key_id.is_empty()
        && key_id.len() <= 128
        && !key_id.starts_with('-')
        && key_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if shaped {
        Ok(())
    } else {
        Err(SignerError::Refused(
            "a maintainer key id is ASCII letters, digits, `-` and `_`, and does not begin with `-`"
                .to_owned(),
        ))
    }
}

/// Read `prikk trust maintainer check --key-id <id> --format json` (`trust-check-v1`, the same on prikk 0.54.0 to
/// 0.62.0) strictly: `Some` with the public key when the key is adopted, `None` when it is not. The exit code (0
/// adopted, 1 not) must agree with the report.
fn parse_trust_check(
    key_id: &str,
    exit_ok: bool,
    bytes: &[u8],
) -> Result<Option<TrustedKey>, SignerError> {
    let damaged = |what: &str| SignerError::Damaged(format!("`trust maintainer check` {what}"));
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| damaged("printed no report"))?;
    if value
        .get("schema_version")
        .and_then(serde_json::Value::as_str)
        != Some("trust-check-v1")
    {
        return Err(damaged(
            "printed a report of a schema this build does not read",
        ));
    }
    if value.get("key_id").and_then(serde_json::Value::as_str) != Some(key_id) {
        return Err(damaged("answered for another key id than the one asked"));
    }
    let trusted = value
        .get("trusted")
        .and_then(serde_json::Value::as_bool)
        .ok_or_else(|| damaged("did not say whether the key is adopted"))?;
    if trusted != exit_ok {
        return Err(damaged("exited otherwise than its report says"));
    }
    if !trusted {
        return Ok(None);
    }
    let public_key = value
        .get("public_key")
        .and_then(serde_json::Value::as_str)
        .filter(|k| k.len() == 64 && k.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        .ok_or_else(|| {
            damaged("named an adopted key without a public key of a shape prikk issues")
        })?;
    Ok(Some(TrustedKey {
        key_id: key_id.to_owned(),
        public_key: public_key.to_owned(),
    }))
}

/// The write-verb runner over a sandbox and a key directory.
#[derive(Debug, Clone)]
pub(crate) struct Writes {
    binary: std::ffi::OsString,
    sandbox: Sandbox,
    /// The running prikk's version, asked once and **kept only when it was read** (an unreadable answer is asked again, so one
    /// failed probe does not fix the arguments of `log` for the life of the process): what `log`'s arguments depend on.
    version: std::sync::OnceLock<inklkunn_prikk::format::Version>,
}

/// prikk's words with every path into a call's seed directory replaced: `error: no seed at
/// /dev/shm/…/inklkunn-seeds-<bits>/author.seed` names where keys are, and an error must never (RFC 002 D-3).
fn scrub(text: &str) -> String {
    use crate::key_store::DIR_PREFIX;
    let path_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/');
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(DIR_PREFIX) {
        let (before, after) = rest.split_at(at);
        // Back to where the path starts, forward to where it ends.
        let start = before
            .char_indices()
            .rev()
            .take_while(|(_, c)| path_char(*c))
            .last()
            .map_or(before.len(), |(i, _)| i);
        out.push_str(before.get(..start).unwrap_or_default());
        out.push_str("<seed directory>");
        let mut end = after
            .char_indices()
            .find(|(_, c)| !path_char(*c))
            .map_or(after.len(), |(i, _)| i);
        // A full stop that ends a sentence is not part of the path.
        while end > 0 && after.get(..end).is_some_and(|p| p.ends_with('.')) {
            end -= 1;
        }
        rest = after.get(end..).unwrap_or_default();
    }
    out.push_str(rest);
    out
}

/// prikk's `unsupported format version: N` or its integrity error for a marker that is not a format number: the driver's
/// classifier, with the same conditions (exit 1, the sentence whole on `stderr`, and a `refusal-v1` report on stdout
/// agreeing with it, as prikk 0.60.0 prints one). Whether it is a mismatch or a damaged marker depends on the running
/// prikk's version, which is asked only now (M17).
fn format_error(binary: &std::ffi::OsStr, run: &Run, stderr: &str) -> Option<SignerError> {
    let code = run.status.code();
    classify_format_error(code, &run.stdout, stderr, None)?;
    let running = inklkunn_prikk::probe_version(binary);
    match classify_format_error(code, &run.stdout, stderr, running)? {
        FormatError::Mismatch { format } => {
            Some(SignerError::UnsupportedFormat { version: format })
        }
        FormatError::Marker { format } => Some(SignerError::FormatMarker { version: format }),
    }
}

/// An untrusted history's refusal with the repository's format read from its marker (P66-2), so the way out names the
/// prikk that reads it; every other error as it is.
fn with_format(e: SignerError, repo: Option<&Path>) -> SignerError {
    match e {
        SignerError::HistoryNotTrusted { branch, .. } => SignerError::HistoryNotTrusted {
            branch,
            format: repo.and_then(inklkunn_prikk::history_trust::format_of),
        },
        other => other,
    }
}

/// The outcome of a confined call, read in the signer's terms.
fn outcome(
    binary: &std::ffi::OsStr,
    verb: &str,
    run: Run,
    ceiling: u64,
) -> Result<Vec<u8>, SignerError> {
    if run.timed_out {
        return Err(SignerError::Unavailable(format!(
            "`{verb}` was stopped at its {} s bound; the repository's state must be read before a retry",
            WRITE_DEADLINE.as_secs()
        )));
    }
    if run.output_exceeded {
        return Err(SignerError::Unavailable(format!(
            "`{verb}` produced more output than the server keeps"
        )));
    }
    if !run.status.success() && run.died_of_ceiling() {
        // The driver's classifier (PK-9): a death of the memory ceiling is not a refusal.
        return Err(SignerError::CeilingExceeded {
            verb: verb.to_owned(),
            bytes: ceiling,
        });
    }
    if !run.status.success() {
        // Without the lines prikk prints before what it has to say (0.59.0 while it waits for a lock, 0.66.0 before it
        // judges the history a write builds on): they come first and are not the refusal.
        let stderr =
            scrub(without_leading_notices(String::from_utf8_lossy(&run.stderr).trim()).trim());
        if let Some(first) = stderr.lines().next()
            && (first.starts_with("bwrap:") || first.starts_with("prlimit:"))
        {
            return Err(SignerError::Unavailable(first.to_owned()));
        }
        let text = stderr
            .strip_prefix("error:")
            .map_or(stderr.as_str(), str::trim)
            .to_owned();
        if let Some(e) = format_error(binary, &run, &stderr) {
            return Err(e);
        }
        return Err(if text.is_empty() {
            SignerError::Refused(format!("`{verb}` exited {} without a reason", run.status))
        } else {
            refused(text)
        });
    }
    Ok(run.stdout)
}

/// prikk's refusal, in the signer's terms: damage where prikk says the trust chain is damaged, the closed current
/// branch (M0-5) or closed view (M0-8, M0-28) where it says that, the untrusted history (P66-2) where it says that, and a
/// refusal otherwise.
fn refused(why: String) -> SignerError {
    if damaged_trust_chain(&why) {
        SignerError::TrustChainDamaged(why)
    } else if let Some(branch) = closed_current_branch(&why) {
        SignerError::CurrentBranchClosed {
            branch: branch.to_owned(),
        }
    } else if let Some(view) = history_not_trusted(&why) {
        // The format is the runner's to read: it knows the repository (see `Writes::run`).
        SignerError::HistoryNotTrusted {
            branch: view.to_owned(),
            format: None,
        }
    } else if let Some(view) = closed_view(&why) {
        SignerError::ViewClosed {
            view: view.to_owned(),
        }
    } else if let Some(view) = closed_ref(&why) {
        // A write that named a closed ref (0.65.0; M0-28). `heads/main` is the error the signer already has for it; any
        // other view is a closed view. Neither carries prikk's advice to reopen.
        if view == FIRST_VIEW {
            SignerError::CurrentBranchClosed {
                branch: view.to_owned(),
            }
        } else {
            SignerError::ViewClosed {
                view: view.to_owned(),
            }
        }
    } else {
        SignerError::Refused(why)
    }
}

/// Is `why` prikk's refusal over a damaged trust chain (0.63.0, format 10: a chain that was lost or cut; M0-7, ledger
/// PK-55)? The **first line** must begin with that sentence: `integrity error: the trust chain is damaged (`. What
/// stands in the parentheses and after is prikk's and differs by what it found. A line that only holds the words
/// somewhere is not this.
pub(crate) fn damaged_trust_chain(why: &str) -> bool {
    why.lines()
        .next()
        .is_some_and(|line| line.starts_with("integrity error: the trust chain is damaged ("))
}

/// A patch id is 64 lower-case hex characters: nothing else is put in an argument vector.
fn check_patch_id(id: &str) -> Result<(), SignerError> {
    if id.len() == 64 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        Ok(())
    } else {
        Err(SignerError::Refused(
            "a patch id is 64 lower-case hex characters".to_owned(),
        ))
    }
}

/// Does a `verify` report say a stage failed for want of memory? The message after the exact prefix `i/o error:`
/// must be, whole, `out of memory` (the measured shape) or `Cannot allocate memory (os error 12)`. **Never a
/// substring match**: a message can embed a name the repository's contributors chose (a page titled "out of
/// memory"), and that must not turn damage into a ceiling hit.
pub(crate) fn resource_failure_in(report: &[u8]) -> bool {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(report) else {
        return false;
    };
    value
        .get("stages")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|stages| {
            stages.iter().any(|stage| {
                stage.get("status").and_then(serde_json::Value::as_str) == Some("failed")
                    && stage
                        .get("message")
                        .and_then(serde_json::Value::as_str)
                        .and_then(|m| m.trim().strip_prefix("i/o error:"))
                        .is_some_and(|rest| {
                            matches!(
                                rest.trim(),
                                "out of memory" | "Cannot allocate memory (os error 12)"
                            )
                        })
            })
        })
}

/// `checked publication trust records: N` of `prikk verify`'s text: how many blocks, ref states and ref updates
/// were checked for a trusted signature, and so the most a retirement can name. `None` when the line is not there
/// exactly once.
pub(crate) fn checked_publication_trust_records(text: &str) -> Option<u64> {
    let mut found = text
        .lines()
        .filter_map(|l| l.strip_prefix("checked publication trust records: "));
    let n = found.next()?.trim().parse().ok()?;
    found.next().is_none().then_some(n)
}

/// The `(block id, maintainer key id)` pairs of the `sealed-block <id>: <key id>` lines of `prikk verify`'s text.
/// A line that is not exactly that shape (a 64-character lower-case hex block id, a colon, a space, a key id
/// prikk accepts) is not one; a block with no key id listed has an empty one.
pub(crate) fn parse_sealed_blocks(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("sealed-block ")?;
            let (block, key) = rest.split_once(':')?;
            let key = key.trim();
            let block_ok = block.len() == 64
                && block
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
            let key_ok = key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
            (block_ok && key_ok && key.len() <= 128).then(|| (block.to_owned(), key.to_owned()))
        })
        .collect()
}

/// Who sealed which block, and what the list covers (see [`Writes::sealed_block_signers`]).
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Sealers {
    /// `(block id, maintainer key id)`, one pair per key a block's seal records.
    pub(crate) pairs: Vec<(String, String)>,
    /// The keys are those the seals **record**, trusted or not (prikk 0.57.0's `block_seals`). `false`: the text of
    /// `verify`, which lists the signer of a block only while prikk still trusts that signer, so a key that was
    /// removed from trust is not seen in it.
    pub(crate) as_recorded: bool,
}

/// The `(block id, maintainer key id)` pairs of `verify --format json`'s `block_seals` (prikk 0.57.0, ledger PK-39):
/// one pair per key a block's seal records (`sealed_by`, **as recorded, not as trusted**). `Ok(None)` when the report
/// has no such field (an older prikk). The field is read strictly: a list of objects, each with a 64-character
/// lower-case hex `block_id` and a `sealed_by` list of key ids prikk accepts, no block twice (a block listed twice
/// is not a report to pick a winner from, as with the text); anything else is an error and nothing is concluded.
pub(crate) fn parse_block_seals(report: &[u8]) -> Result<Option<Vec<(String, String)>>, String> {
    let value: serde_json::Value = serde_json::from_slice(report)
        .map_err(|e| format!("the report of `verify` is not JSON: {e}"))?;
    let Some(seals) = value.get("block_seals") else {
        return Ok(None);
    };
    let bad = |what: &str| format!("`block_seals` in the report of `verify`: {what}");
    let list = seals.as_array().ok_or_else(|| bad("not a list"))?;
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for entry in list {
        let block = entry
            .get("block_id")
            .and_then(serde_json::Value::as_str)
            .filter(|b| b.len() == 64 && b.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')))
            .ok_or_else(|| bad("an entry has no 64-character lower-case hex `block_id`"))?;
        if !seen.insert(block) {
            return Err(bad(&format!("lists the block {block} more than once")));
        }
        let keys = entry
            .get("sealed_by")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| bad("an entry has no `sealed_by` list"))?;
        for key in keys {
            let key = key
                .as_str()
                .filter(|k| {
                    !k.is_empty()
                        && k.len() <= 128
                        && k.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                })
                .ok_or_else(|| bad("a `sealed_by` entry is not a key id prikk accepts"))?;
            out.push((block.to_owned(), key.to_owned()));
        }
    }
    Ok(Some(out))
}

/// What `prikk status` (the plain text, not `--format json`) says about the active log and the queue (handoff 004, Q2):
/// the three lines `active WAL records: N`, `trailing partial WAL bytes: N` and `queued patches: N [targeting REF]`.
/// The text **reads** where the JSON refuses (the state a `seal` killed after publishing leaves: the JSON replays the
/// queued patch on a tip that already holds it), but states how many patches are queued and not which.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct StatusText {
    /// Records in the active log.
    pub(crate) wal_records: u64,
    /// Torn bytes at the end of the log.
    pub(crate) torn_bytes: u64,
    /// Patches queued.
    pub(crate) queued: u64,
    /// The ref they target, when any are queued.
    pub(crate) target: Option<String>,
}

/// Read the queue out of `prikk status`'s text, strictly: each of the three lines exactly once, in the known shape.
pub(crate) fn parse_status_text(text: &str) -> Result<StatusText, String> {
    let once = |prefix: &str| -> Result<&str, String> {
        let mut found = text.lines().filter_map(|l| l.strip_prefix(prefix));
        let first = found.next().ok_or_else(|| {
            format!(
                "`prikk status` has no `{}` line",
                prefix.trim_end_matches(": ")
            )
        })?;
        match found.next() {
            None => Ok(first.trim()),
            Some(_) => Err(format!(
                "`prikk status` has more than one `{}` line",
                prefix.trim_end_matches(": ")
            )),
        }
    };
    let number = |what: &str, v: &str| {
        v.parse::<u64>()
            .map_err(|_| format!("`prikk status` says `{what}: {v}`, which is not a number"))
    };
    let wal_records = number("active WAL records", once("active WAL records: ")?)?;
    let torn_bytes = number(
        "trailing partial WAL bytes",
        once("trailing partial WAL bytes: ")?,
    )?;
    let queue = once("queued patches: ")?;
    let (queued, target) = match queue.split_once(" targeting ") {
        Some((n, target)) if !target.trim().is_empty() => {
            (number("queued patches", n)?, Some(target.trim().to_owned()))
        }
        _ => (number("queued patches", queue)?, None),
    };
    Ok(StatusText {
        wal_records,
        torn_bytes,
        queued,
        target,
    })
}

/// The blocks of the `sealed-block <id>: <key id>` lines, **once each**: `Err` names a block listed twice (handoff 004,
/// Q7: prikk prints one line per sealed block, and a second line for a block, with another signer, is not a report to
/// pick a winner from).
pub(crate) fn parse_sealed_blocks_once(text: &str) -> Result<Vec<(String, String)>, String> {
    let all = parse_sealed_blocks(text);
    let mut seen = std::collections::HashSet::new();
    for (block, _) in &all {
        if !seen.insert(block.as_str()) {
            return Err(format!(
                "the text of `verify` lists the block {block} more than once"
            ));
        }
    }
    Ok(all)
}

/// The finding lines of `prikk verify`'s text that are **not publication trust**: `<condition> [PRIKK-…]: <message>`
/// where the condition is not `publication-trust` (handoff 004, Q3). Their words, in order.
#[cfg(test)]
pub(crate) fn findings_of_other_conditions(text: &str) -> Vec<&str> {
    other_condition_lines(text)
        .into_iter()
        .map(|(word, _)| word)
        .collect()
}

/// The finding lines of `prikk verify`'s text that are not publication trust, each with its condition word.
fn other_condition_lines(text: &str) -> Vec<(&str, &str)> {
    text.lines()
        .filter_map(|line| {
            let (word, rest) = line.split_once(" [PRIKK-")?;
            let word_ok = !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            (word_ok && word != "publication-trust" && rest.contains("]: ")).then_some((word, line))
        })
        .collect()
}

/// The one finding line of a publication whose cleanup a killed `seal` did not finish (measured on prikk 0.55.0:
/// `verify` fails by `blocking-ref-publication` as well as by whatever else fails).
const CLEANUP_PENDING_LINE: &str = "ref-publication [PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING]: ";

/// How many lines of `prikk verify`'s text are the pending-cleanup finding, and whether `ref publication issues:` is
/// there exactly once, saying one (handoff 004, W7).
pub(crate) fn pending_cleanup_findings(text: &str) -> (usize, bool) {
    let lines = text
        .lines()
        .filter(|l| l.starts_with(CLEANUP_PENDING_LINE))
        .count();
    let mut counts = text
        .lines()
        .filter_map(|l| l.strip_prefix("ref publication issues: "));
    let one = counts.next().map(str::trim) == Some("1") && counts.next().is_none();
    (lines, one)
}

/// What `prikk verify`'s text says about **publication trust** (ledger PK-34): the blocks, ref states and ref
/// updates that "have no trusted MAINTAINER signature", the count prikk prints, and how many `publication-trust`
/// lines were not of the one exact shape.
///
/// The exact shape of a line (measured on prikk 0.55.0, `verify` exit 1, after `trust maintainer remove`):
/// `publication-trust [PRIKK-TRUST-PUBLICATION-UNTRUSTED]: <block|ref-state|ref-update> <64 lower-case hex> has no
/// trusted MAINTAINER signature`, and, before the lines, `publication trust issues: <N>`. In the JSON report the
/// same state is `verdict.ok == false` with the one failed condition `publication-trust`. **"Only by publication
/// trust" means exactly this**: the failed conditions are that one; every `publication-trust` line has that
/// shape; and their number is the `publication trust issues` count.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct PublicationTrust {
    /// Blocks with no trusted signature.
    pub(crate) blocks: Vec<String>,
    /// Ref states with none.
    pub(crate) ref_states: Vec<String>,
    /// Ref updates with none.
    pub(crate) ref_updates: Vec<String>,
    /// Tags with none. No retirement records a tag (Z1): a tag made with a superseded key is a finding that nothing
    /// traces to what the service sealed.
    pub(crate) tags: Vec<String>,
    /// `publication trust issues: N`, when the line is there **exactly once** (two such lines are refused, and
    /// counted in `unrecognised`).
    pub(crate) issues: Option<u64>,
    /// How many `publication trust issues:` lines there were.
    pub(crate) issues_lines: usize,
    /// `publication-trust` lines of any other shape.
    pub(crate) unrecognised: usize,
}

/// One entry of a view's log: the block and the id of the ref state after it.
pub(crate) type Logged = (String, String);

/// One look at `prikk verify`: its JSON verdict and its text (see [`Writes::verify_run`]).
#[derive(Debug)]
pub(crate) struct VerifyRun {
    /// The verdict and the stages.
    pub(crate) report: Verification,
    /// The text: the publication-trust findings, the `sealed-block` lines and the counts.
    pub(crate) text: String,
}

/// Read the publication-trust part of `prikk verify`'s text, strictly: a line that is not exactly the known shape
/// is counted in `unrecognised` and never guessed at.
pub(crate) fn parse_publication_trust(text: &str) -> PublicationTrust {
    const HEAD: &str = "publication-trust [PRIKK-TRUST-PUBLICATION-UNTRUSTED]: ";
    const TAIL: &str = " has no trusted MAINTAINER signature";
    let mut out = PublicationTrust::default();
    for line in text.lines() {
        if let Some(n) = line.strip_prefix("publication trust issues: ") {
            // Exactly one such line (handoff 004, P14): a second one is not the report prikk prints, and which of
            // the two counts is no question to settle by taking the last.
            if out.issues_lines == 0 {
                out.issues = n.trim().parse().ok();
            } else {
                out.issues = None;
                out.unrecognised += 1;
            }
            out.issues_lines += 1;
            continue;
        }
        if !line.starts_with("publication-trust") {
            continue;
        }
        let parsed = line
            .strip_prefix(HEAD)
            .and_then(|rest| rest.strip_suffix(TAIL))
            .and_then(|rest| rest.split_once(' '))
            .filter(|(_, id)| {
                id.len() == 64 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            });
        match parsed {
            Some(("block", id)) => out.blocks.push(id.to_owned()),
            Some(("ref-state", id)) => out.ref_states.push(id.to_owned()),
            Some(("ref-update", id)) => out.ref_updates.push(id.to_owned()),
            Some(("tag", id)) => out.tags.push(id.to_owned()),
            _ => out.unrecognised += 1,
        }
    }
    out
}

/// prikk's `refusal-v1` report: what it says on stdout, under `--format json`, when it refuses (the read driver
/// parses the same document; the signer needs only the schema and the words).
#[derive(Deserialize)]
struct RefusalOnStdout {
    schema_version: String,
    #[serde(default)]
    message: String,
}

/// Did the run end in a way that can be an answer (X-1, Y-2)? It was not stopped, and it exited 0 or 1: never another
/// status, never a signal.
fn answered(run: &Run) -> bool {
    !run.timed_out && !run.output_exceeded && matches!(run.status.code(), Some(0 | 1))
}

/// The failure of a run whose output is not taken for its answer, classified as every other failed run is. Nothing it
/// printed on stdout is read as a report.
fn no_answer(binary: &std::ffi::OsStr, verb: &str, run: Run, ceiling: u64) -> SignerError {
    let status = run.status;
    match outcome(binary, verb, run, ceiling) {
        Err(e) => e,
        Ok(_) => SignerError::Unavailable(format!(
            "`{verb}` gave no answer: what it printed does not go with how it ended ({status}), so nothing is concluded from it"
        )),
    }
}

/// Does a report of `verb` go with this exit (0 for `success`, otherwise 1)? Measured on prikk 0.54.0 and 0.62.0 over
/// healthy and damaged repositories (Y-2): `verify` reports `verdict.ok` true with exit 0 and false with exit 1,
/// `worktree-status` `clean` true with 0 and false with 1, `trust maintainer check` `trusted` the same way, and
/// `status` (and any other verb) prints a report with exit 0 only. **A report without its field, or with anything but a
/// boolean there, goes with no exit** (Z-2): it says neither yes nor no, whatever a parser would make of it.
fn report_goes_with(verb: &str, success: bool, report: &[u8]) -> bool {
    let field = match verb {
        "verify" => "/verdict/ok",
        "worktree-status" => "/clean",
        "trust" => "/trusted",
        _ => return success,
    };
    serde_json::from_slice::<serde_json::Value>(report)
        .ok()
        .and_then(|v| v.pointer(field).and_then(serde_json::Value::as_bool))
        .is_some_and(|yes| yes == success)
}

/// Like [`outcome`], for a verb whose **report can be the answer when it exits 1**: `worktree-status` exits 1 on a
/// dirty tree and `verify` on a failing verdict, each still printing its JSON report on stdout. **A report is read
/// only with the exit it goes with** ([`report_goes_with`]); any other end is the run's failure, and nothing it printed
/// is parsed (Y-2). A run without a report is the refusal it says.
///
/// **What stdout says is read before it is taken for the report** (M57): a document whose `schema_version` is
/// `refusal-v1` is prikk's refusal, as the read driver reads it, and its `message` is preferred to stderr's words
/// (an empty one falls back to them). It is never handed on as the report, where it would read as a damaged one.
fn report_outcome(
    binary: &std::ffi::OsStr,
    verb: &str,
    run: Run,
    ceiling: u64,
) -> Result<Vec<u8>, SignerError> {
    let has_report = run.stdout.first() == Some(&b'{');
    if has_report && answered(&run) {
        let refusal = serde_json::from_slice::<RefusalOnStdout>(&run.stdout)
            .ok()
            .filter(|r| r.schema_version == "refusal-v1");
        // A death of the memory ceiling is `outcome`'s to classify first, as for every other verb.
        if let Some(r) = refusal
            && !run.died_of_ceiling()
        {
            // prikk 0.60.0 prints this document for a refusal of the format marker too, with the same prose on stderr:
            // what the sentences say is classified before the document's words are taken for the whole of it.
            let stderr =
                scrub(without_leading_notices(String::from_utf8_lossy(&run.stderr).trim()).trim());
            if let Some(e) = format_error(binary, &run, &stderr) {
                return Err(e);
            }
            let message = scrub(r.message.trim());
            if !message.is_empty() {
                // The document's message is prikk's sentence without `error: `, as stderr's is once it is stripped.
                return Err(refused(message));
            }
            return match outcome(binary, verb, run, ceiling) {
                Err(e) => Err(e),
                Ok(_) => Err(SignerError::Refused(format!(
                    "`{verb}` refused without a reason"
                ))),
            };
        }
        if !report_goes_with(verb, run.status.success(), &run.stdout) {
            return Err(no_answer(binary, verb, run, ceiling));
        }
        return Ok(run.stdout);
    }
    outcome(binary, verb, run, ceiling)
}

impl Writes {
    /// A runner for `binary` under `sandbox`.
    pub(crate) fn new(binary: impl Into<std::ffi::OsString>, sandbox: Sandbox) -> Self {
        Writes {
            // Resolved once, like the driver does at `open`: the sandbox clears the environment.
            binary: inklkunn_prikk::sandbox::resolve_binary(&binary.into()).into_os_string(),
            sandbox,
            version: std::sync::OnceLock::new(),
        }
    }

    /// Run `args` over `mounts` under the ceiling the verb's cost rule gives for `sized_by` (the repository
    /// whose store size the rule needs; `None` for a verb that has none).
    fn run(
        &self,
        mounts: &Mounts,
        size: Sizing<'_>,
        args: &[&str],
    ) -> Result<Vec<u8>, SignerError> {
        let name = args.first().copied().unwrap_or("");
        let repo = size.repo;
        let run = self.run_raw(mounts, size, args)?;
        outcome(&self.binary, name, run.0, run.1).map_err(|e| with_format(e, repo))
    }

    /// The run itself, and the ceiling it had.
    fn run_raw(
        &self,
        mounts: &Mounts,
        size: Sizing<'_>,
        args: &[&str],
    ) -> Result<(Run, u64), SignerError> {
        // A verb with no cost rule is never run (fail closed): the table is the list of what the signer runs.
        let verb = WriteVerb::of(args).ok_or_else(|| {
            SignerError::Refused(format!(
                "`{}` has no memory rule in the signer's cost table",
                args.first().copied().unwrap_or("")
            ))
        })?;
        let ceiling = cost::ceiling_in(verb, size.repo, size.change_bytes)?;
        // Every call the signer makes runs under the write lease: a lock that is held is a dead or foreign holder's, and
        // recovery decides that, so prikk 0.59.0 is told not to wait for it (maintenance M69 (c)).
        let mounts = mounts.clone().without_lock_wait();
        let run = self
            .sandbox
            .run_mounts(
                self.binary.as_os_str(),
                &mounts,
                args,
                CallLimits {
                    data_ceiling: Some(ceiling),
                    ..CallLimits::default()
                },
                Some(WRITE_DEADLINE),
            )
            .map_err(|e| SignerError::Unavailable(e.to_string()))?;
        Ok((run, ceiling))
    }

    /// A write verb that signs: the repository writable and **the one seed it signs with** (`role`) in a key
    /// directory mounted read-only, with that role's variables set and the other's absent.
    fn write_signed(
        &self,
        repo: &Path,
        seeds: &impl SeedAccess,
        role: Role,
        change_bytes: u64,
        args: &[&str],
    ) -> Result<Vec<u8>, SignerError> {
        seeds.with_role(role, |keys| {
            self.run(
                &Mounts::write(repo, Some(keys.path()), keys.env()),
                Sizing::change(repo, change_bytes),
                args,
            )
        })
    }

    /// A write verb that signs nothing (`init`, `trust`, `mv`, `branch switch`): the repository writable and no
    /// seed anywhere in sight, no key variable, no key directory.
    fn write_keyless(&self, repo: &Path, args: &[&str]) -> Result<Vec<u8>, SignerError> {
        self.run(
            &Mounts::write(repo, None, Vec::new()),
            Sizing::repo(repo),
            args,
        )
    }

    /// The running prikk's version (`prikk --version`, bounded and unconfined, as the driver asks it); `None` when it
    /// could not be read.
    pub(crate) fn prikk_version(&self) -> Option<inklkunn_prikk::format::Version> {
        inklkunn_prikk::probe_version(&self.binary)
    }

    /// `log` for `view`, at most `limit` entries, **read as the positions** (PK-68: the arguments are
    /// [`inklkunn_prikk::log_arguments`]'s, the running prikk's version decides). The one way the signer runs `log`.
    fn log(&self, repo: &Path, view: &str, limit: &str) -> Result<Vec<u8>, SignerError> {
        let running = match self.version.get() {
            Some(v) => Some(*v),
            None => {
                let probed = self.prikk_version();
                if let Some(v) = probed {
                    let _ = self.version.set(v);
                }
                probed
            }
        };
        let args = inklkunn_prikk::log_arguments(view, limit, running);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        self.read(repo, &args)
    }

    /// A read the sequence needs: the repository read-only, no keys in sight.
    fn read(&self, repo: &Path, args: &[&str]) -> Result<Vec<u8>, SignerError> {
        self.run(&Mounts::read(repo, None), Sizing::repo(repo), args)
    }

    /// `prikk init` in `repo` (which must exist and be empty of a repository). Signs nothing.
    pub(crate) fn init(&self, repo: &Path) -> Result<(), SignerError> {
        self.write_keyless(repo, &["init"]).map(|_| ())
    }

    /// `prikk init --repository-format <format>` (prikk 0.62.0 and later): the repository in the format the wiki had, so a removal's
    /// rebuild is of the format of what it replaces (RFC 013 D-4). Signs nothing.
    pub(crate) fn init_format(&self, repo: &Path, format: u64) -> Result<(), SignerError> {
        let format = format.to_string();
        self.write_keyless(repo, &["init", "--repository-format", &format])
            .map(|_| ())
    }

    /// `prikk trust maintainer add` for the wiki's maintainer key, **read back** (ledger PK-93, maintenance N-17): prikk
    /// does not check that an id belongs to its public key, and inklkunn chooses the ids, so this is the one place the
    /// pairing is made. After the add it reads `trust maintainer list` and refuses, as a **damaged adoption**
    /// ([`SignerError::Damaged`]; the key may have been adopted, and as something other than was asked), unless the list
    /// holds the id with **exactly the public key given**.
    ///
    /// A read-back that cannot be made (the list is not of the known shape, prikk could not be run) is that read's own
    /// error, whatever it is: an adoption that was not read back is not taken as made. Cost: one `prikk` read beside the
    /// add, on the creation of a wiki and on a key's rotation or restoration only.
    pub(crate) fn trust_maintainer(
        &self,
        repo: &Path,
        key_id: &str,
        public_key_hex: &str,
    ) -> Result<(), SignerError> {
        check_key_id(key_id)?;
        self.write_keyless(
            repo,
            &[
                "trust",
                "maintainer",
                "add",
                "--key-id",
                key_id,
                "--public-key",
                public_key_hex,
            ],
        )?;
        let TrustListing {
            keys: listed,
            among,
        } = self.trusted_maintainers_among(repo, &[key_id.to_owned()])?;
        if listed
            .iter()
            .any(|k| k.key_id == key_id && k.public_key == public_key_hex)
        {
            return Ok(());
        }
        let other_key = listed.iter().any(|k| k.key_id == key_id);
        // The command the pairing was read with, in its own words: the list, or `check` where prikk would not list
        // (W-3).
        let how = match (among.is_some(), other_key) {
            (false, false) => "list` does not list it",
            (false, true) => "list` lists it with another public key than the one given",
            (true, false) => "check` does not report it adopted",
            (true, true) => "check` reports it with another public key than the one given",
        };
        Err(SignerError::Damaged(format!(
            "the adoption of the maintainer key `{key_id}` is damaged: after `trust maintainer add`, `trust maintainer {how}; nothing relies on it"
        )))
    }

    /// `prikk trust maintainer remove --key-id <id>`: the key can seal nothing more, **and** (prikk 0.54.1,
    /// ledger PK-34) everything it sealed stops verifying. A retired key is the answer to a compromise, not
    /// to a routine rotation.
    pub(crate) fn untrust_maintainer(&self, repo: &Path, key_id: &str) -> Result<(), SignerError> {
        check_key_id(key_id)?;
        self.write_keyless(repo, &["trust", "maintainer", "remove", "--key-id", key_id])
            .map(|_| ())
    }

    /// A wiki's first change: `commit` under the author seed and `seal` under the maintainer seed, both on
    /// [`FIRST_VIEW`], then that view's tip from `log` (read-only, no keys), whose ids are returned. **All three name
    /// the view** (M0-1): none depends on the repository's current branch, and what is read is what was sealed. A
    /// failure after `commit` is [`SignerError::Incomplete`]; a failure after `seal` is
    /// [`SignerError::SealedButUnread`].
    pub(crate) fn commit_and_seal(
        &self,
        repo: &Path,
        seeds: &impl SeedAccess,
        message: &str,
    ) -> Result<SealedIds, SignerError> {
        self.commit(repo, seeds, FIRST_VIEW, message, 0)?;
        self.seal(repo, seeds, FIRST_VIEW, 0)
            .map_err(|e| SignerError::Incomplete {
                step: "seal",
                detail: e.to_string(),
            })?;
        let tip = self
            .tip(repo, FIRST_VIEW)
            .map_err(|e| SignerError::SealedButUnread(e.to_string()))?;
        let Some(tip) = tip else {
            return Err(SignerError::SealedButUnread(
                "log listed no block after the seal".to_owned(),
            ));
        };
        Ok(SealedIds {
            block_id: tip.block_id.clone(),
            patch_ids: tip
                .patch_messages
                .iter()
                .map(|m| m.patch_id.clone())
                .collect(),
            ref_state_id: tip.ref_state_id.clone(),
        })
    }

    /// `prikk key generate --out <path>` (writes the seed, mode 0600, and its `.key-id` file). The key
    /// directory is the only mount, writable; no repository is involved.
    pub(crate) fn generate_key(&self, keys: &KeyDir, role: &str) -> Result<(), SignerError> {
        let out = keys.seed_file_text(role);
        self.run(
            &Mounts::dir_writable(keys.path()),
            Sizing::none(),
            &["key", "generate", "--out", &out],
        )
        .map(|_| ())
    }

    /// `prikk key public --seed-file <path>` → the public key hex (a public value). prikk prints
    /// `public key: <64 hex>`; anything else is refused rather than guessed at, since a seed is also 64 hex.
    pub(crate) fn public_key(&self, keys: &KeyDir, role: &str) -> Result<String, SignerError> {
        let seed = keys.seed_file_text(role);
        let stdout = self.run(
            &Mounts::read(keys.path(), None),
            Sizing::none(),
            &["key", "public", "--seed-file", &seed],
        )?;
        let text = String::from_utf8_lossy(&stdout);
        let mut found: Option<String> = None;
        for line in text.lines() {
            let Some(rest) = line.trim().strip_prefix("public key:") else {
                continue;
            };
            let hex = rest.trim();
            if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                if found.is_some() {
                    return Err(SignerError::Damaged(
                        "`key public` printed more than one public key".to_owned(),
                    ));
                }
                found = Some(hex.to_owned());
            }
        }
        found.ok_or_else(|| {
            SignerError::Damaged("`key public` printed no `public key: <hex>` line".to_owned())
        })
    }

    /// A read of a report, under the exit that report goes with (see [`report_outcome`]); no keys in sight.
    fn read_report(&self, repo: &Path, args: &[&str]) -> Result<Vec<u8>, SignerError> {
        let verb = args.first().copied().unwrap_or("");
        let (run, ceiling) = self.run_raw(&Mounts::read(repo, None), Sizing::repo(repo), args)?;
        report_outcome(&self.binary, verb, run, ceiling).map_err(|e| with_format(e, Some(repo)))
    }

    /// `prikk status`: the current branch and the unsealed queue.
    pub(crate) fn status(&self, repo: &Path) -> Result<StatusReport, SignerError> {
        let out = self.read_report(repo, &["status", "--format", "json"])?;
        parse_report("status", &out, STATUS_REPORT).map_err(|e| SignerError::Damaged(e.to_string()))
    }

    /// `prikk status` in full: the queue with its patches, the torn bytes, the interrupted states (read-only, no
    /// keys). Its report goes with exit 0 only (Y-2).
    pub(crate) fn status_full(&self, repo: &Path) -> Result<RepoStatus, SignerError> {
        let out = self.read_report(repo, &["status", "--format", "json"])?;
        parse_status(&out).map_err(|e| SignerError::Damaged(e.to_string()))
    }

    /// `prikk worktree-status` in full (read-only, no keys).
    pub(crate) fn worktree_full(&self, repo: &Path) -> Result<WorktreeFull, SignerError> {
        let out = self.read_report(repo, &["worktree-status", "--format", "json"])?;
        parse_report("worktree-status", &out, WORKTREE_REPORT)
            .map_err(|e| SignerError::Damaged(e.to_string()))
    }

    /// `prikk status` as text (no `--format json`), read-only and keyless. Unlike the JSON form it **reads** in the state
    /// a `seal` killed between publishing its block and draining the queue leaves (measured on prikk 0.55.0), and it
    /// states how many patches are queued, though not which (handoff 004, Q2).
    pub(crate) fn status_text(&self, repo: &Path) -> Result<String, SignerError> {
        let out = self.read(repo, &["status"])?;
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    /// Every maintainer key adopted in the repository's trust store, with its public key (`trust maintainer list
    /// --format json`; prikk 0.55.0 prints `trust-list-v1`). Read-only, no keys. A list that is not of the known
    /// shape, or that names an id twice, is refused and nothing is concluded from it.
    pub(crate) fn trusted_maintainers(&self, repo: &Path) -> Result<Vec<TrustedKey>, SignerError> {
        let out = self.read(repo, &["trust", "maintainer", "list", "--format", "json"])?;
        parse_trust_list(&out)
    }

    /// `prikk trust maintainer check --key-id <id> --format json` (read-only, no keys): the key as adopted, or `None`.
    /// It reads no current-branch pointer (measured on prikk 0.54.0 to 0.62.0, W-3), so a closed branch does not stop
    /// it. An id that is not of the shape of [`check_key_id`] is refused before anything runs.
    ///
    /// **Only a run that exited 0 or 1 has answered** (X-1): 0 is *adopted* and 1 is *not adopted*, and the report must
    /// say the same. Any other end (another status, a signal, the deadline, too much output) is that run's failure,
    /// whatever it printed before it: a whole `trusted: true` report followed by a panic adopts nothing.
    pub(crate) fn trusted_maintainer_check(
        &self,
        repo: &Path,
        key_id: &str,
    ) -> Result<Option<TrustedKey>, SignerError> {
        check_key_id(key_id)?;
        let (run, ceiling) = self.run_raw(
            &Mounts::read(repo, None),
            Sizing::repo(repo),
            &[
                "trust",
                "maintainer",
                "check",
                "--key-id",
                key_id,
                "--format",
                "json",
            ],
        )?;
        if !answered(&run) {
            return Err(no_answer(&self.binary, "trust", run, ceiling));
        }
        let adopted = run.status.success();
        // Exit 1 with prikk's refusal (a damaged trust chain, a file it cannot read), no report at all, or a report
        // that does not go with the exit (Y-2, Z-2).
        let out = report_outcome(&self.binary, "trust", run, ceiling)?;
        parse_trust_check(key_id, adopted, &out)
    }

    /// What the repository trusts (W-3): `trust maintainer list` in full; where prikk refuses it because the current
    /// branch is closed (a format-9 repository, prikk 0.61.0 and later), the keys among `ids` that
    /// `trust maintainer check` finds adopted, with [`TrustListing::among`] saying so. Any other failure of the list is
    /// its own, and nothing is read in its place.
    pub(crate) fn trusted_maintainers_among(
        &self,
        repo: &Path,
        ids: &[String],
    ) -> Result<TrustListing, SignerError> {
        match self.trusted_maintainers(repo) {
            Ok(keys) => return Ok(TrustListing { keys, among: None }),
            Err(SignerError::CurrentBranchClosed { .. }) => {}
            Err(other) => return Err(other),
        }
        let mut asked: Vec<String> = ids.to_vec();
        asked.sort();
        asked.dedup();
        if asked.len() > MAX_ASKED {
            return Err(SignerError::Refused(format!(
                "prikk would not list the trust store (the current branch is closed), and {} keys are known, more than the {MAX_ASKED} the signer asks about one by one",
                asked.len()
            )));
        }
        let mut keys = Vec::with_capacity(asked.len());
        for id in &asked {
            if let Some(key) = self.trusted_maintainer_check(repo, id)? {
                keys.push(key);
            }
        }
        Ok(TrustListing {
            keys,
            among: Some(asked),
        })
    }

    /// `prikk doctor` with no repair flag, read-only and keyless. **The report is the answer on exit 1** (prikk
    /// exits 1 when it found errors, and prints the report all the same); a text that is not a report is an
    /// error, and nothing is concluded from it.
    pub(crate) fn doctor(&self, repo: &Path) -> Result<DoctorReport, SignerError> {
        let (run, ceiling) =
            self.run_raw(&Mounts::read(repo, None), Sizing::repo(repo), &["doctor"])?;
        if answered(&run)
            && let Ok(report) = parse_doctor_output(&String::from_utf8_lossy(&run.stdout))
        {
            return Ok(report);
        }
        let stdout = String::from_utf8_lossy(&run.stdout).into_owned();
        outcome(&self.binary, "doctor", run, ceiling)?;
        // It ran and succeeded, and what it printed is not a report: say so.
        parse_doctor_output(&stdout).map_err(SignerError::Damaged)
    }

    /// `prikk unlock` with no argument: the locks that are held, read-only and keyless.
    pub(crate) fn locks(&self, repo: &Path) -> Result<Vec<HeldLock>, SignerError> {
        let out = self.read(repo, &["unlock"])?;
        parse_unlock_output(&String::from_utf8_lossy(&out)).map_err(SignerError::Damaged)
    }

    /// `prikk doctor --discard-damaged-commits`: remove an acknowledged commit that the active WAL no longer holds
    /// soundly (prikk saves the removed bytes first; it refuses over anything else). Signs nothing.
    pub(crate) fn discard_damaged(&self, repo: &Path) -> Result<Discarded, SignerError> {
        let out = self.write_keyless(repo, &["doctor", "--discard-damaged-commits"])?;
        parse_discard_output(&String::from_utf8_lossy(&out)).ok_or_else(|| {
            SignerError::Damaged(
                "`doctor` did not say that the damaged commit was discarded".to_owned(),
            )
        })
    }

    /// ``prikk uncommit <patch> --plan-only`` (prikk 0.57.0, ledger PK-43): what taking back the newest queued commit
    /// would do. **`Ok(None)` is a prikk that has no such verb** (before 0.57.0: `unknown command`, exit 2), which is
    /// an answer and not a failure. Signs nothing; the repository is writable all the same, because prikk takes the
    /// active lock even for a plan (measured on 0.57.0: a read-only repository refuses it), and it writes nothing.
    pub(crate) fn uncommit_plan(
        &self,
        repo: &Path,
        patch_id: &str,
    ) -> Result<Option<UncommitPlan>, SignerError> {
        check_patch_id(patch_id)?;
        let (run, ceiling) = self.run_raw(
            &Mounts::write(repo, None, Vec::new()),
            Sizing::repo(repo),
            &["uncommit", patch_id, "--plan-only"],
        )?;
        if uncommit_is_unknown(run.status.code(), &String::from_utf8_lossy(&run.stderr)) {
            return Ok(None);
        }
        let out = outcome(&self.binary, "uncommit", run, ceiling)?;
        parse_uncommit_plan(&String::from_utf8_lossy(&out), patch_id)
            .map(Some)
            .map_err(SignerError::Damaged)
    }

    /// Does this prikk have the verb `uncommit` (0.57.0 and later)? Asked as ``prikk uncommit`` with no patch id, which
    /// prikk refuses while it reads its arguments (exit 2, a usage error), before it takes any lock: so the question
    /// can be asked while a stale lock is held and on a repository mounted read-only (maintenance M12). A prikk without
    /// the verb says `unknown command` (exit 2). Any other answer is not an answer, and is an error.
    pub(crate) fn has_uncommit(&self, repo: &Path) -> Result<bool, SignerError> {
        let (run, _) =
            self.run_raw(&Mounts::read(repo, None), Sizing::repo(repo), &["uncommit"])?;
        let stderr = String::from_utf8_lossy(&run.stderr);
        if uncommit_is_unknown(run.status.code(), &stderr) {
            return Ok(false);
        }
        if run.status.code() == Some(2) {
            return Ok(true);
        }
        Err(SignerError::Damaged(
            "prikk did not say whether it has `uncommit`".to_owned(),
        ))
    }

    /// ``prikk uncommit <patch>``: the newest queued commit leaves the queue and is kept in prikk's recovery log; the
    /// files in the worktree are **not** changed. Returns the recovery run it was saved under (``prikk doctor
    /// --recovery-restore <run>`` undoes it). Signs nothing. **The caller has decided** (recovery, from a plan the
    /// operator confirmed).
    pub(crate) fn uncommit(&self, repo: &Path, patch_id: &str) -> Result<String, SignerError> {
        check_patch_id(patch_id)?;
        let out = self.write_keyless(repo, &["uncommit", patch_id])?;
        parse_uncommit_done(&String::from_utf8_lossy(&out)).ok_or_else(|| {
            SignerError::Damaged(
                "`uncommit` did not say that the commit was taken back, or not where to find it"
                    .to_owned(),
            )
        })
    }

    /// `prikk unlock --lock <path> --force`: clear one lock file. **The caller has decided** (recovery, from the
    /// lease record; never from the liveness line). Signs nothing.
    ///
    /// `--force` is the one form that clears on every prikk from 0.54.0 on, whatever the lock says of its holder
    /// (maintenance M50, measured): `--yes` is refused from 0.57.0 for a holder that appears running and from 0.58.0
    /// also for one whose liveness is unknown (an empty lock, a lock an older prikk wrote), and `--yes` together
    /// with `--force` is refused as a duplicate by 0.54.0 and 0.55.0. prikk's own check is no evidence inside a PID
    /// namespace (PL-8) and the lease record has already decided; prikk's letter of 2026-11-18 agrees that `--force`
    /// on the lease's word is the right use.
    pub(crate) fn unlock(&self, repo: &Path, path: &str) -> Result<(), SignerError> {
        self.write_keyless(repo, &["unlock", "--lock", path, "--force"])
            .map(|_| ())
    }

    /// `prikk cat --path <path> --ref <view>`: the bytes of one file at a view's tip (read-only, no keys),
    /// refused beyond `max_bytes`.
    pub(crate) fn cat(
        &self,
        repo: &Path,
        view: &str,
        path: &str,
        max_bytes: u64,
    ) -> Result<Vec<u8>, SignerError> {
        let max = max_bytes.to_string();
        self.read(
            repo,
            &["cat", "--path", path, "--ref", view, "--max-bytes", &max],
        )
    }

    /// Is the worktree exactly the baseline (no change, no declared rename)?
    pub(crate) fn worktree_clean(&self, repo: &Path) -> Result<bool, SignerError> {
        let out = self.read_report(repo, &["worktree-status", "--format", "json"])?;
        let report: WorktreeReport = parse_report("worktree-status", &out, WORKTREE_REPORT)
            .map_err(|e| SignerError::Damaged(e.to_string()))?;
        Ok(report.clean)
    }

    /// `prikk branch switch heads/<view>`: the worktree becomes the view's tip. prikk refuses a worktree that
    /// is not clean, before changing anything.
    pub(crate) fn switch(&self, repo: &Path, view: &str) -> Result<(), SignerError> {
        self.write_keyless(repo, &["branch", "switch", view])
            .map(|_| ())
    }

    /// `prikk mv <from> <to>`: moves the file and declares the rename for the next commit. A move back
    /// cancels the declaration (ledger PK-29).
    pub(crate) fn mv(&self, repo: &Path, from: &str, to: &str) -> Result<(), SignerError> {
        self.write_keyless(repo, &["mv", from, to]).map(|_| ())
    }

    /// `prikk commit --ref <view> -m <message>` under the author seed.
    pub(crate) fn commit(
        &self,
        repo: &Path,
        seeds: &impl SeedAccess,
        view: &str,
        message: &str,
        change_bytes: u64,
    ) -> Result<(), SignerError> {
        self.write_signed(
            repo,
            seeds,
            Role::Author,
            change_bytes,
            &["commit", "--ref", view, "-m", message],
        )
        .map(|_| ())
    }

    /// `prikk ref complete <name> --plan-only` under the maintainer seed (prikk names the completing key even for the
    /// plan, so the seed is needed; the plan writes nothing): what the completion of an interrupted publication would
    /// append, read strictly.
    pub(crate) fn ref_complete_plan(
        &self,
        repo: &Path,
        seeds: &impl SeedAccess,
        name: &str,
    ) -> Result<CompletionPlan, SignerError> {
        let out = self.write_signed(
            repo,
            seeds,
            Role::Maintainer,
            0,
            &["ref", "complete", name, "--plan-only"],
        )?;
        // The running prikk's version decides whether its ninth line (0.60.0) is part of its plan; an unknown one never
        // is (the line is then text after the last line). Asked after the plan, only when the plan has a ninth line.
        let text = String::from_utf8_lossy(&out);
        let version = if text
            .lines()
            .filter(|l| !l.trim().is_empty())
            .nth(8)
            .is_some()
        {
            inklkunn_prikk::probe_version(&self.binary)
        } else {
            None
        };
        parse_completion_plan(&text, version).map_err(SignerError::Damaged)
    }

    /// `prikk ref complete <name>` under the maintainer seed: finish another publication's interrupted tail (the one
    /// signed ref-log record it lacked). **The caller has decided** (recovery, bound to a recorded act).
    pub(crate) fn ref_complete(
        &self,
        repo: &Path,
        seeds: &impl SeedAccess,
        name: &str,
    ) -> Result<(), SignerError> {
        self.write_signed(repo, seeds, Role::Maintainer, 0, &["ref", "complete", name])
            .map(|_| ())
    }

    /// `prikk seal --allow-no-audit --ref <view>` under the maintainer seed.
    pub(crate) fn seal(
        &self,
        repo: &Path,
        seeds: &impl SeedAccess,
        view: &str,
        change_bytes: u64,
    ) -> Result<(), SignerError> {
        self.write_signed(
            repo,
            seeds,
            Role::Maintainer,
            change_bytes,
            &["seal", "--allow-no-audit", "--ref", view],
        )
        .map(|_| ())
    }

    /// The newest block of a view, read back (read-only, no keys).
    pub(crate) fn tip(&self, repo: &Path, view: &str) -> Result<Option<HistoryBlock>, SignerError> {
        let stdout = self.log(repo, view, "1")?;
        let history: History = parse_report("log", &stdout, schema::LOG_REPORT)
            .map_err(|e| SignerError::Damaged(e.to_string()))?;
        Ok(history.blocks.into_iter().next())
    }

    /// `prikk show <block id or patch id> --format json`: what a block or patch changed, patch by patch (read-only, no
    /// keys). The id is checked for shape before anything runs.
    pub(crate) fn change(&self, repo: &Path, id: &str) -> Result<Change, SignerError> {
        if id.len() != 64 || !id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(SignerError::Refused(
                "a block or patch id is 64 lower-case hex characters".to_owned(),
            ));
        }
        let stdout = self.read(repo, &["show", id, "--format", "json"])?;
        parse_report("show", &stdout, schema::SHOW_REPORT)
            .map_err(|e| SignerError::Damaged(e.to_string()))
    }

    /// `prikk verify`: the verdict of the repository's own checks (read-only, no keys). A failing verdict
    /// is a report, not an error, **unless the failure is a stage that ran out of memory**: under a memory
    /// ceiling `verify` can print a complete failing report whose `objects` stage failed with `i/o error: out of
    /// memory` (ledger PK-22), which is the ceiling and says nothing about the repository, so it is
    /// [`SignerError::CeilingExceeded`] and never a verdict. (The read driver's full rule, which also refuses
    /// every other partial report, is the verify-verdict follow-on's; the signer needs this part now, because
    /// a seal followed by a ceiling-failed `verify` must not read as a failed verification.)
    pub(crate) fn verify(&self, repo: &Path) -> Result<Verification, SignerError> {
        self.verify_under(&Mounts::read(repo, None), repo)
    }

    /// `prikk verify` with the repository **writable and no key in sight** (the keyless mode): the one thing
    /// that makes prikk record its checkpoint (`.prikk/cache/replay-verified-blocks.v1`) besides `seal`, which a
    /// read-only `verify` does not (ledger PK-24). The same verdict rules as [`Writes::verify`].
    pub(crate) fn verify_writable(&self, repo: &Path) -> Result<Verification, SignerError> {
        self.verify_under(&Mounts::write(repo, None, Vec::new()), repo)
    }

    fn verify_under(&self, mounts: &Mounts, repo: &Path) -> Result<Verification, SignerError> {
        let args = ["verify", "--format", "json"];
        let (run, ceiling) = self.run_raw(mounts, Sizing::repo(repo), &args)?;
        if !run.timed_out && !run.output_exceeded && resource_failure_in(&run.stdout) {
            return Err(SignerError::CeilingExceeded {
                verb: "verify".to_owned(),
                bytes: ceiling,
            });
        }
        let out = report_outcome(&self.binary, "verify", run, ceiling)?;
        let report: Verification = parse_report("verify", &out, schema::VERIFY_REPORT)
            .map_err(|e| SignerError::Damaged(e.to_string()))?;
        // The driver's rule (T-5), by the driver's own function (U-1): from prikk 0.60.0 on a report without
        // `received_unadopted` is not a report, so the two readers never disagree about one. The version is asked only
        // when the field is absent: nothing on 0.60.0, one `prikk --version` before it, and a version that cannot be
        // read is held to the rule. A field that is present is not asked about (a value that is not a list is
        // `Verification::received_history_is_unverified`'s business).
        if report.received_unadopted.is_none()
            && inklkunn_prikk::always_prints_received_unadopted(inklkunn_prikk::probe_version(
                &self.binary,
            ))
        {
            return Err(SignerError::Damaged(
                inklkunn_prikk::received_unadopted_missing_sentence("the signer"),
            ));
        }
        Ok(report)
    }

    /// `prikk archive export <file>` with the repository writable (prikk writes lock files and caches inside
    /// `.prikk/`, ledger PK-23), no key in sight, and `output_dir` the one other directory writable: the archive
    /// is written to `file`, which must lie directly in `output_dir`. The report is read under its pinned schema
    /// and must say `ok`.
    pub(crate) fn archive_export(
        &self,
        repo: &Path,
        output_dir: &Path,
        file: &Path,
    ) -> Result<ArchiveReport, SignerError> {
        let file_text = file
            .to_str()
            .ok_or_else(|| SignerError::Refused("the archive's path is not UTF-8".to_owned()))?;
        let out = self.run(
            &Mounts::write_keyless_with_output(repo, output_dir),
            Sizing::repo(repo),
            &["archive", "export", file_text, "--format", "json"],
        )?;
        let report: ArchiveReport = parse_report("archive export", &out, ARCHIVE_REPORT)
            .map_err(|e| SignerError::Damaged(e.to_string()))?;
        if !report.ok {
            return Err(SignerError::Damaged(
                "`archive export` did not report success".to_owned(),
            ));
        }
        Ok(report)
    }

    /// Every view of the repository, closed ones included (`branch list --all`): what a rotation records the
    /// tips of, and what the check of seals by superseded keys walks. Read-only, no keys.
    pub(crate) fn all_views(&self, repo: &Path) -> Result<Vec<String>, SignerError> {
        let stdout = self.read(repo, &["branch", "list", "--all", "--format", "json"])?;
        let views: inklkunn_prikk::storage::Views =
            parse_report("branch list", &stdout, schema::BRANCH_LIST)
                .map_err(|e| SignerError::Damaged(e.to_string()))?;
        Ok(views.views.into_iter().map(|v| v.name).collect())
    }

    /// Every view of the repository, closed ones included, with whether it is closed and whether it is the current branch
    /// (`branch list --all`). Read-only, no keys.
    pub(crate) fn view_flags(
        &self,
        repo: &Path,
    ) -> Result<Vec<inklkunn_prikk::storage::View>, SignerError> {
        let stdout = self.read(repo, &["branch", "list", "--all", "--format", "json"])?;
        let views: inklkunn_prikk::storage::Views =
            parse_report("branch list", &stdout, schema::BRANCH_LIST)
                .map_err(|e| SignerError::Damaged(e.to_string()))?;
        Ok(views.views)
    }

    /// A view's history, newest first, at most `limit` entries (`log --ref <view> --limit`): each entry's block id and
    /// the id of the ref state after it, which a retirement needs to tell the ref states the service made from the
    /// others (Z1).
    pub(crate) fn view_blocks(
        &self,
        repo: &Path,
        view: &str,
        limit: u64,
    ) -> Result<Vec<Logged>, SignerError> {
        let limit = limit.to_string();
        let stdout = self.log(repo, view, &limit)?;
        let history: History = parse_report("log", &stdout, schema::LOG_REPORT)
            .map_err(|e| SignerError::Damaged(e.to_string()))?;
        Ok(history
            .blocks
            .into_iter()
            .map(|b| (b.block_id, b.ref_state_id))
            .collect())
    }

    /// `prikk verify`'s text and whether it exited 0, whatever its exit (a failing verification still prints its
    /// findings): the words [`parse_publication_trust`] and [`parse_sealed_blocks`] read. A call stopped at its
    /// bound is an error.
    fn verify_text_status(&self, repo: &Path) -> Result<(String, bool), SignerError> {
        let (run, ceiling) =
            self.run_raw(&Mounts::read(repo, None), Sizing::repo(repo), &["verify"])?;
        if run.timed_out || run.output_exceeded {
            return Err(SignerError::Unavailable(
                "`verify` was stopped before it printed its findings".to_owned(),
            ));
        }
        if !answered(&run) {
            return Err(no_answer(&self.binary, "verify", run, ceiling));
        }
        let text = String::from_utf8_lossy(&run.stdout).into_owned();
        let success = run.status.success();
        if text.trim().is_empty() && !success {
            outcome(&self.binary, "verify", run, ceiling)?;
        }
        Ok((text, success))
    }

    /// One look at `prikk verify`: the verdict (`--format json`) and the findings (the text), asked for one right
    /// after the other by a caller that holds the wiki's write lock or the recovery lease, and refused when the two
    /// disagree on whether the repository verifies (handoff 004, P14). prikk 0.55.0 prints the verdict as JSON or
    /// the findings as text, never both in one run; this is as close to one run as it can be made.
    pub(crate) fn verify_run(&self, repo: &Path) -> Result<VerifyRun, SignerError> {
        self.verify_run_inner(repo, false)
    }

    /// [`Writes::verify_run`] for a repository a killed `seal` left with a publication to finish (handoff 004, W7):
    /// the one pending-cleanup finding of the text is not refused as a finding of another condition. Every other
    /// finding of another condition still is.
    pub(crate) fn verify_run_beside_cleanup(&self, repo: &Path) -> Result<VerifyRun, SignerError> {
        self.verify_run_inner(repo, true)
    }

    fn verify_run_inner(
        &self,
        repo: &Path,
        beside_cleanup: bool,
    ) -> Result<VerifyRun, SignerError> {
        let report = self.verify(repo)?;
        let (text, success) = self.verify_text_status(repo)?;
        if success != report.verdict.ok {
            return Err(SignerError::Unavailable(
                "`verify` did not give the same answer twice in a row; nothing was concluded from it"
                    .to_owned(),
            ));
        }
        // The verdict (the first run) names which conditions failed, the text (the second) names the findings. A
        // failing repository whose text holds a finding of any condition but publication trust is damage that
        // appeared between the two, or a report that is not one: the text is refused (Q3).
        if !report.verdict.ok
            && let Some((word, _)) = other_condition_lines(&text)
                .into_iter()
                .find(|(_, line)| !(beside_cleanup && line.starts_with(CLEANUP_PENDING_LINE)))
        {
            return Err(SignerError::Unavailable(format!(
                "the text of `verify` names a finding of the condition `{word}`, which is not publication trust; nothing was concluded from it"
            )));
        }
        Ok(VerifyRun { report, text })
    }

    /// Who sealed which block, as `(block id, maintainer key id)` pairs: **where prikk reports it**, in `verify
    /// --format json`'s `block_seals` (prikk 0.57.0, ledger PK-39; the key ids as recorded, not as trusted); and
    /// otherwise, on an older prikk, in `prikk verify`'s text, one `sealed-block <block id>: <maintainer key id>`
    /// line per sealed block (0.55.0 and 0.56.0). **The two differ where it matters**: the text prints no such line
    /// for a repository whose verification fails (a retired key's history, ledger PK-34), and the report lists
    /// every block all the same, so only the report lets the check run after a retirement. The choice is the
    /// report's: a report with `block_seals` is read (and refused when it is not whole, or malformed), a report
    /// without the field is an older prikk and the text is read as before.
    pub(crate) fn sealed_block_signers(&self, repo: &Path) -> Result<Sealers, SignerError> {
        let (run, ceiling) = self.run_raw(
            &Mounts::read(repo, None),
            Sizing::repo(repo),
            &["verify", "--format", "json"],
        )?;
        if run.timed_out || run.output_exceeded {
            return Err(SignerError::Unavailable(
                "`verify` was stopped before it listed the sealed blocks".to_owned(),
            ));
        }
        if resource_failure_in(&run.stdout) {
            return Err(SignerError::CeilingExceeded {
                verb: "verify".to_owned(),
                bytes: ceiling,
            });
        }
        let out = report_outcome(&self.binary, "verify", run, ceiling)?;
        if out.first() == Some(&b'{') {
            let report: Verification = parse_report("verify", &out, schema::VERIFY_REPORT)
                .map_err(|e| SignerError::Damaged(e.to_string()))?;
            if let Some(listed) = parse_block_seals(&out).map_err(SignerError::Damaged)? {
                // A report that did not run to the end may list fewer blocks than there are.
                if report.is_partial() {
                    return Err(SignerError::Unavailable(
                        "`verify` did not run to the end, so the list of who sealed what may be incomplete"
                            .to_owned(),
                    ));
                }
                // And a report that ran to the end can still list fewer: prikk 0.57.0 leaves a block out of
                // `block_seals` when the block (or the ref that reaches it) cannot be read, with every stage
                // `evaluated`. A short list read as "no late seals" would be a false claim, so the list is used
                // only where it is whole (`Verification::block_seals_are_whole`); the text is no fallback, it
                // lists less.
                if !report.block_seals_are_whole() {
                    return Err(SignerError::Unavailable(
                        "`verify` reports a failure other than publication trust, so its list of who sealed what may be incomplete; no conclusion is drawn from it"
                            .to_owned(),
                    ));
                }
                return Ok(Sealers {
                    pairs: listed,
                    as_recorded: true,
                });
            }
        }
        self.sealed_block_signers_from_text(repo)
            .map(|pairs| Sealers {
                pairs,
                as_recorded: false,
            })
    }

    /// [`Writes::sealed_block_signers`] on a prikk whose report does not carry `block_seals` (0.55.0, 0.56.0): the
    /// `sealed-block` lines of `prikk verify`'s text.
    fn sealed_block_signers_from_text(
        &self,
        repo: &Path,
    ) -> Result<Vec<(String, String)>, SignerError> {
        let (run, ceiling) =
            self.run_raw(&Mounts::read(repo, None), Sizing::repo(repo), &["verify"])?;
        if run.timed_out || run.output_exceeded {
            return Err(SignerError::Unavailable(
                "`verify` was stopped before it listed the sealed blocks".to_owned(),
            ));
        }
        if !answered(&run) {
            return Err(no_answer(&self.binary, "verify", run, ceiling));
        }
        let text = String::from_utf8_lossy(&run.stdout).into_owned();
        let signers = parse_sealed_blocks(&text);
        if signers.is_empty() && !run.status.success() {
            // Nothing listed and a failure: the ceiling, or a refusal, with the usual words.
            return outcome(&self.binary, "verify", run, ceiling).map(|_| Vec::new());
        }
        Ok(signers)
    }

    /// `prikk branch close heads/<name>`, published under the maintainer seed. **Only a removal's rebuild closes a branch**
    /// (RFC 013 D-4), in its own sibling repository; inklkunn closes none otherwise.
    pub(crate) fn branch_close(
        &self,
        repo: &Path,
        seeds: &impl SeedAccess,
        name: &str,
    ) -> Result<(), SignerError> {
        self.write_signed(repo, seeds, Role::Maintainer, 0, &["branch", "close", name])
            .map(|_| ())
    }

    /// `prikk branch create heads/<name> --from <ref>`, published under the maintainer seed.
    pub(crate) fn branch_create(
        &self,
        repo: &Path,
        seeds: &impl SeedAccess,
        name: &str,
        from: &str,
    ) -> Result<(), SignerError> {
        self.write_signed(
            repo,
            seeds,
            Role::Maintainer,
            0,
            &["branch", "create", name, "--from", from],
        )
        .map(|_| ())
    }
}

#[cfg(test)]
mod tests;
