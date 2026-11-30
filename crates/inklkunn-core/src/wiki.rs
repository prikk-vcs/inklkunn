//! *Create wiki* (RFC 001 D-5, D-8, D-9): the record, the root layout, the repository, the bundle files,
//! the first page sealed as a system change, and the first verification. **All or nothing**: the record is
//! built first but stored last, after the repository exists, is sealed and verifies; a failure anywhere
//! before that removes the directories the attempt made (the id was fresh and nothing referenced them) and
//! says so. The write steps go through [`RepositoryBootstrap`], the signer's seam.
//!
//! **Kill-safe (handoff 003 T7; hold note IS-13).** A failure that the process survives is cleaned up by the
//! code below; a `SIGKILL` runs no code at all. So the creation is bracketed by a **creation mark**
//! ([`CreationMark`]: made durable before the first directory, locked while the creation runs, removed after the
//! record is stored), and [`sweep_unfinished_creations`], run at every start, removes whole whatever a creation
//! whose process is gone left: the repository directory, the scratch directory, the lock file and the sealed
//! key record. A kill at any step therefore leaves either a complete wiki (the record is stored) or nothing
//! that survives the next start, **except** that the sweep removes nothing from a repository that already
//! holds a sealed block, nor when the store is one this start made (R9): those wait for the operator.
//! [`create_wiki_observed`] names the steps so that a test can stop the process
//! (or panic, which runs no cleanup either) after each one.
//!
//! **The first change is a recorded act** (handoff 004 T4b): the creation is kept as a sealed system act (`act`),
//! so the reconciliation finds a record behind the first block, and the act is stored **in the same transaction**
//! as the wiki's record (corrections P8, D6), so a kill cannot leave one without the other. The sweep still
//! writes a missing act from the history before it removes the mark: the second line, for a wiki that an
//! earlier build stored in two steps.

use std::path::{Path, PathBuf};

use inklkunn_prikk::{Point, Storage, StorageError};
pub use inklkunn_signer::RepositoryBootstrap;
use inklkunn_signer::message::{Message, Summary, SystemLabel};
use inklkunn_signer::{CreationMark, KeyAuthority, find_unfinished};
use inklkunn_store::{
    ActStore, NewWiki, RootLayout, StoreError, Verification, VerificationState, WikiId, WikiRecord,
    WikiStore,
};

use crate::bundle;

mod act;
#[cfg(test)]
mod tests;

/// What happened to the directories of a failed creation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cleanup {
    /// The repository and scratch directories were removed; nothing is left of the attempt.
    Removed,
    /// Removal failed; the directory (the id's, never the name's) and the error, for the operator.
    LeftBehind {
        /// The repository directory.
        repo: PathBuf,
        /// Why it could not be removed.
        error: String,
    },
    /// The directories are gone but the wiki's sealed key record could not be removed from the key store;
    /// the id (never the name) and the error, for the operator.
    KeysLeftBehind {
        /// The unfinished wiki's id: its record is `<id>.key.json` in the key directory.
        wiki: WikiId,
        /// Why it could not be removed.
        error: String,
    },
}

impl std::fmt::Display for Cleanup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Cleanup::Removed => write!(f, "nothing was left on disk"),
            Cleanup::LeftBehind { repo, error } => write!(
                f,
                "the unfinished repository at {} could not be removed ({error}); remove it by hand",
                repo.display()
            ),
            Cleanup::KeysLeftBehind { wiki, error } => write!(
                f,
                "the key record {wiki}.key.json of the unfinished wiki could not be removed ({error}); remove it from the key directory by hand"
            ),
        }
    }
}

/// Why a wiki was not created. No variant leaves a record behind; the ones that touched the disk say what
/// became of it.
#[derive(Debug)]
pub enum CreateWikiError {
    /// The creation could not be marked (see the module documentation): **nothing was made.** Another act holds
    /// this wiki's mark, or the root could not be written.
    Marked(inklkunn_signer::SignerError),
    /// The request was refused before anything was made: the slug is taken or invalid, a field is
    /// invalid, or the store failed.
    Store(StoreError),
    /// The root directories could not be made.
    Layout(std::io::Error),
    /// The signer could not create the repository or seal the first change.
    Signer {
        /// `create` (init and trust) or `seal` (commit and seal).
        step: &'static str,
        /// What the signer said.
        error: inklkunn_signer::SignerError,
        /// What became of the directories.
        cleanup: Cleanup,
    },
    /// The bundle files could not be written.
    Files {
        /// The I/O error.
        error: std::io::Error,
        /// What became of the directories.
        cleanup: Cleanup,
    },
    /// The new repository did not verify (`None`), or verification could not run (`Some`).
    Verification {
        /// The storage error, when the call did not complete (boxed: a storage error carries prikk's text,
        /// and the result of *create wiki* is returned by value).
        error: Option<Box<StorageError>>,
        /// What became of the directories.
        cleanup: Cleanup,
    },
}

impl std::fmt::Display for CreateWikiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CreateWikiError::Marked(e) => {
                write!(f, "the wiki was not created, and nothing was made: {e}")
            }
            CreateWikiError::Store(e) => write!(f, "the wiki was not created: {e}"),
            CreateWikiError::Layout(e) => {
                write!(f, "the wiki's directories could not be created: {e}")
            }
            CreateWikiError::Signer {
                step,
                error,
                cleanup,
            } => write!(
                f,
                "the repository's `{step}` step failed: {error}; {cleanup}"
            ),
            CreateWikiError::Files { error, cleanup } => {
                write!(
                    f,
                    "the bundle files could not be written: {error}; {cleanup}"
                )
            }
            CreateWikiError::Verification {
                error: Some(e),
                cleanup,
            } => write!(
                f,
                "the new repository could not be verified: {e}; {cleanup}"
            ),
            CreateWikiError::Verification {
                error: None,
                cleanup,
            } => write!(f, "the new repository failed verification; {cleanup}"),
        }
    }
}

impl std::error::Error for CreateWikiError {}

/// A created wiki.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedWiki {
    /// The record, with key ids and the first verification recorded.
    pub record: WikiRecord,
    /// The repository directory.
    pub repo: PathBuf,
    /// The first sealed block.
    pub first_block_id: String,
}

pub use inklkunn_signer::message::SUMMARY_MAX_CHARS;

/// A CT-03 message for a change the service itself makes (`Kind: system`): the summary line (made one line
/// and cut to [`SUMMARY_MAX_CHARS`] characters by [`Summary::from_text`]), an empty line, then the trailers
/// in RFC 002 D-5's order. A system change has no proposal and no base, so those trailers are absent. The
/// text is [`Message::to_text`] of a system message: one grammar writes it and reads it back.
pub fn system_message(summary: &str) -> String {
    let summary = Summary::from_text(summary).unwrap_or_else(|_| Summary::system_change());
    Message::system(summary, SystemLabel::inklkunn()).to_text()
}

/// The message of the change that creates a wiki.
pub fn creation_message(record: &WikiRecord) -> String {
    system_message(&format!("Create the wiki {}", record.display_name))
}

/// The creation of `record` as the sealed system act that records it (start and end): `sealed` is its first block. What a
/// creation stores with the record, and what an import of a bundle holds back with the rest of its history until the end.
pub(crate) fn creation_act(
    record: &WikiRecord,
    sealed: &inklkunn_signer::SealedIds,
    at: i64,
) -> (
    inklkunn_store::SystemActRecord,
    inklkunn_store::SystemActEnd,
) {
    act::entries(
        record,
        &creation_message(record),
        &sealed.block_id,
        sealed.patch_ids.first().map_or("", String::as_str),
        at,
    )
}

/// Remove everything a creation that did not finish made: whatever the signer kept elsewhere (the sealed key
/// record), then the directories (the repository, the scratch directory, the lock file; the lock file last,
/// because the signer's removal of the key record takes it). Both are tried; the first thing left behind is
/// what is reported.
pub(crate) fn discard(
    layout: &RootLayout,
    signer: &dyn RepositoryBootstrap,
    id: &WikiId,
) -> Cleanup {
    let keys = signer.discard_unfinished(&layout.repo_dir(id));
    let directories = layout.discard_unfinished(id);
    match (directories, keys) {
        (Err(e), _) => Cleanup::LeftBehind {
            repo: layout.repo_dir(id),
            error: e.to_string(),
        },
        (Ok(()), Err(e)) => Cleanup::KeysLeftBehind {
            wiki: id.clone(),
            error: e.to_string(),
        },
        (Ok(()), Ok(())) => Cleanup::Removed,
    }
}

/// A creation that ends here is over: when everything it made is gone its mark is removed, and when something
/// was left the mark stays, so that the next start's sweep finishes the removal. Returns `cleanup` unchanged.
pub(crate) fn settle(mark: CreationMark, cleanup: Cleanup) -> Cleanup {
    if cleanup == Cleanup::Removed {
        // A mark that cannot be removed is harmless: the sweep finds no record and no directories and clears it.
        let _ = mark.finish();
    }
    cleanup
}

/// The steps of a creation, each named **after it completed**, for [`create_wiki_observed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreationStep {
    /// The creation mark is durable; nothing else exists.
    Marked,
    /// The repository and scratch directories exist.
    Prepared,
    /// `prikk init` ran, the keys exist and their sealed record is in the key store.
    RepositoryCreated,
    /// The bundle files are in the worktree.
    FilesWritten,
    /// The first change is committed and sealed.
    Sealed,
    /// The new repository verified.
    Verified,
    /// The wiki's record and the record of its first change (a sealed system act) are stored, in one transaction.
    /// The wiki is complete from here and only the mark remains.
    Stored,
}

impl CreationStep {
    /// Every step, in order.
    pub const ALL: [CreationStep; 7] = [
        CreationStep::Marked,
        CreationStep::Prepared,
        CreationStep::RepositoryCreated,
        CreationStep::FilesWritten,
        CreationStep::Sealed,
        CreationStep::Verified,
        CreationStep::Stored,
    ];
}

/// Create a wiki (an act that brings keys into being, so it takes the process's [`KeyAuthority`]): check the
/// slug, build the record, **mark the creation**, make the directories, create the repository, write the
/// bundle files, seal the first change, verify, and only then store the record together with the first change as
/// a system act (one transaction in `acts`, which must be the store `store` reads) and remove the mark.
#[allow(clippy::too_many_arguments)]
pub fn create_wiki(
    store: &dyn WikiStore,
    acts: &dyn ActStore,
    layout: &RootLayout,
    signer: &dyn RepositoryBootstrap,
    storage: &dyn Storage,
    new: NewWiki,
    inklkunn_version: &str,
    authority: &KeyAuthority,
) -> Result<CreatedWiki, CreateWikiError> {
    create_wiki_observed(
        store,
        acts,
        layout,
        signer,
        storage,
        new,
        inklkunn_version,
        authority,
        &|_| {},
    )
}

/// As [`create_wiki`], calling `observe` after each completed step. A test makes `observe` panic at the step it
/// wants to stop after: a panic runs none of the cleanup above (it is explicit code on the error paths, not a
/// destructor), exactly as `SIGKILL` runs none, and what is left on disk is what the next start's sweep must
/// find. Production code passes a function that does nothing.
#[allow(clippy::too_many_arguments)]
pub fn create_wiki_observed(
    store: &dyn WikiStore,
    acts: &dyn ActStore,
    layout: &RootLayout,
    signer: &dyn RepositoryBootstrap,
    storage: &dyn Storage,
    new: NewWiki,
    inklkunn_version: &str,
    authority: &KeyAuthority,
    observe: &dyn Fn(CreationStep),
) -> Result<CreatedWiki, CreateWikiError> {
    let started = begin_creation(
        store,
        layout,
        signer,
        new,
        inklkunn_version,
        authority,
        observe,
    )?;
    let Started {
        mut record,
        id,
        mark,
        repo,
        sealed,
    } = started;
    // 8. Verification: a fresh repository that does not verify is not a wiki.
    if let Err(error) = verify_repository(storage, &repo) {
        return Err(error.with_cleanup(settle(mark, discard(layout, signer, &id))));
    }
    observe(CreationStep::Verified);
    record.verification = Verification {
        state: VerificationState::Verified,
        at: Some(inklkunn_store::record::now_secs()),
    };
    // 9. The record and the first change's act, last and together: one transaction, so a kill leaves both or
    //    neither. A lost slug race is reported as the slug being taken, and the attempt removed.
    let message = creation_message(&record);
    let (begin, end) = act::entries(
        &record,
        &message,
        &sealed.block_id,
        sealed.patch_ids.first().map_or("", String::as_str),
        inklkunn_store::record::now_secs(),
    );
    let record = match acts.insert_wiki_with_creation_act(record, &begin, &end) {
        Ok(r) => r,
        Err(e) => {
            settle(mark, discard(layout, signer, &id));
            return Err(CreateWikiError::Store(e));
        }
    };
    observe(CreationStep::Stored);
    // 10. The mark goes last. One that cannot be removed is harmless: the record and the act exist, so the sweep
    //     removes the mark and nothing else.
    let _ = mark.finish();
    Ok(CreatedWiki {
        record,
        repo,
        first_block_id: sealed.block_id,
    })
}

/// A creation that has sealed its first block and holds its mark: what [`begin_creation`] hands on, to be verified and stored
/// ([`create_wiki_observed`]) or to be extended with a history first (`import-bundle`, RFC 007 D-1). **The record is not stored.**
pub(crate) struct Started {
    /// The record, with its key ids; not stored, and not yet verified.
    pub(crate) record: WikiRecord,
    /// Its id.
    pub(crate) id: WikiId,
    /// The creation's mark, held.
    pub(crate) mark: CreationMark,
    /// The repository directory.
    pub(crate) repo: PathBuf,
    /// The first block.
    pub(crate) sealed: inklkunn_signer::SealedIds,
}

/// Steps 1 – 7 of a creation: the slug is checked, the record built, **the mark held**, the directories made, the repository and
/// its keys created, the bundle files written and the first change sealed. Each step is observed after it completes. A failure
/// removes what the attempt made, as it always did.
pub(crate) fn begin_creation(
    store: &dyn WikiStore,
    layout: &RootLayout,
    signer: &dyn RepositoryBootstrap,
    new: NewWiki,
    inklkunn_version: &str,
    authority: &KeyAuthority,
    observe: &dyn Fn(CreationStep),
) -> Result<Started, CreateWikiError> {
    // 1. A taken slug is refused before anything touches the disk (the insert at the end is the guarantee
    //    against a race; this is the early, cheap answer).
    match store.by_slug(&new.slug) {
        Ok(_) => {
            return Err(CreateWikiError::Store(StoreError::SlugTaken(
                new.slug.to_string(),
            )));
        }
        Err(StoreError::NotFound) => {}
        Err(e) => return Err(CreateWikiError::Store(e)),
    }
    // 2. The record, validated, with a fresh id; not stored yet.
    let mut record = WikiRecord::from_new(WikiId::new(), new, inklkunn_store::record::now_secs())
        .map_err(|e| CreateWikiError::Store(StoreError::InvalidRequest(e)))?;
    let id = record.id.clone();
    // 3. The mark: durable before the first directory, held until the end.
    let mark = CreationMark::begin(layout, &id).map_err(CreateWikiError::Marked)?;
    observe(CreationStep::Marked);
    // 4. The directories.
    let repo = match layout.prepare(&id) {
        Ok(r) => r,
        Err(e) => {
            settle(mark, discard(layout, signer, &id));
            return Err(CreateWikiError::Layout(e));
        }
    };
    observe(CreationStep::Prepared);
    // 5. The repository and the keys.
    let keys = match signer.create_repository(&repo, authority) {
        Ok(k) => k,
        Err(error) => {
            return Err(CreateWikiError::Signer {
                step: "create",
                error,
                cleanup: settle(mark, discard(layout, signer, &id)),
            });
        }
    };
    observe(CreationStep::RepositoryCreated);
    record.author_key_id = Some(keys.author);
    record.maintainer_key_id = Some(keys.maintainer);
    // The format prikk made the repository in, for information (`wiki show`, the operator's notes): a wiki made under
    // prikk 0.57.0 is format 8 and an older prikk refuses it. **Never the source of truth and never read to decide
    // anything**: prikk is asked, and answers with its own words when it cannot open the repository
    // ([`inklkunn_prikk::StorageError::UnsupportedFormat`]). Not knowing it is not an error.
    record.prikk_format_version = created_format(&repo);
    // 6. The bundle files.
    if let Err(error) = bundle::write_layout(&repo, &record, inklkunn_version) {
        return Err(CreateWikiError::Files {
            error,
            cleanup: settle(mark, discard(layout, signer, &id)),
        });
    }
    observe(CreationStep::FilesWritten);
    // 7. The first change, sealed.
    let sealed = match signer.commit_and_seal(&repo, &creation_message(&record)) {
        Ok(s) => s,
        Err(error) => {
            return Err(CreateWikiError::Signer {
                step: "seal",
                error,
                cleanup: settle(mark, discard(layout, signer, &id)),
            });
        }
    };
    observe(CreationStep::Sealed);
    Ok(Started {
        record,
        id,
        mark,
        repo,
        sealed,
    })
}

/// Why a repository did not verify, before the cleanup is known ([`VerifyFault::with_cleanup`] completes it).
pub(crate) enum VerifyFault {
    /// Verification could not run.
    Could(Box<StorageError>),
    /// It ran and the repository does not verify.
    Failed,
}

impl VerifyFault {
    /// The creation's error, with what became of the directories.
    pub(crate) fn with_cleanup(self, cleanup: Cleanup) -> CreateWikiError {
        match self {
            VerifyFault::Could(e) => CreateWikiError::Verification {
                error: Some(e),
                cleanup,
            },
            VerifyFault::Failed => CreateWikiError::Verification {
                error: None,
                cleanup,
            },
        }
    }
}

/// Step 8: a repository that does not verify is not a wiki.
pub(crate) fn verify_repository(storage: &dyn Storage, repo: &Path) -> Result<(), VerifyFault> {
    match storage.verify(repo) {
        Ok(v) if v.all_verified() => Ok(()),
        Ok(_) => Err(VerifyFault::Failed),
        Err(e) => Err(VerifyFault::Could(Box::new(e))),
    }
}

/// What a start-up sweep did (see [`sweep_unfinished_creations`]).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SweepReport {
    /// Unfinished creations removed whole (the repository, the scratch directory, the lock file, the key record
    /// and the mark): there was no record, so there was no wiki.
    pub removed: Vec<WikiId>,
    /// Creations that had finished storing their record and only lacked their mark's removal: the wiki is
    /// complete and the mark is gone.
    pub completed: Vec<WikiId>,
    /// Creations running right now in another process, left alone.
    pub live: Vec<WikiId>,
    /// Unfinished creations that could not be removed whole, and why. Their marks stay, so the next start tries
    /// again; the text is for the operator.
    pub left_behind: Vec<(WikiId, String)>,
}

/// The audit trail of a sweep, kept by the caller (it knows the principal and the sink). **The act is audited
/// before it is done** (S4), as every administrative act is: [`SweepAudit::before`] is asked ahead of each removal and a
/// refusal means nothing is removed; [`SweepAudit::after`] says what became of it, and may fail without
/// undoing anything (the caller reports it).
pub trait SweepAudit {
    /// Record that the unfinished creation `id` is about to be removed. `Err` (the trail cannot take it) stops
    /// the removal: the creation is left behind, its mark kept, the reason is the error text.
    fn before(&self, id: &WikiId) -> Result<(), String>;
    /// Record the outcome for `id`: `removed`, or left behind (including a creation the sweep would not touch,
    /// for which `before` was never asked).
    fn after(&self, id: &WikiId, removed: bool);
}

/// A sweep that audits nowhere (tests of the sweep itself).
#[derive(Debug, Clone, Copy, Default)]
pub struct NoSweepAudit;

impl SweepAudit for NoSweepAudit {
    fn before(&self, _: &WikiId) -> Result<(), String> {
        Ok(())
    }
    fn after(&self, _: &WikiId, _: bool) {}
}

impl SweepReport {
    /// Did the sweep find anything at all?
    pub fn is_empty(&self) -> bool {
        self.removed.is_empty()
            && self.completed.is_empty()
            && self.live.is_empty()
            && self.left_behind.is_empty()
    }
}

/// The start-up sweep (handoff 003 T7; IS-13): find every creation mark under `layout` whose creating process
/// is gone and settle it. **No record in `store`**: the creation never finished, and everything it made is
/// removed whole (the sealed key record, the repository, the scratch directory, the lock
/// file) and then the mark. **A record**: the wiki is complete (the process died between storing the record and
/// removing the mark) and only the mark is removed; if the record of its first change was not yet kept, that is
/// written first, from the history, and the mark stays when it cannot be. A mark whose creation is still running
/// is left alone.
///
/// **An empty store proves nothing, and a sealed block is not an attempt (R9).** Nothing is removed when
/// `store_is_new` (this start made the store, so a wiki whose record was in a lost one would look unfinished),
/// and nothing is removed from a repository that already holds a sealed block (`storage` is asked: a creation
/// that got that far has made a history, and only a person may decide whether to discard it). Both are
/// reported as left behind, with the mark kept and the reason in words for the operator.
///
/// Run it before anything serves or creates, with the signer that holds the key store, so the key records can be
/// removed. It never removes anything it cannot tie to an unfinished creation: it acts on ids that have a mark.
pub fn sweep_unfinished_creations(
    store: &dyn WikiStore,
    acts: &dyn ActStore,
    layout: &RootLayout,
    signer: &dyn RepositoryBootstrap,
    storage: &dyn Storage,
    store_is_new: bool,
    audit: &dyn SweepAudit,
) -> Result<SweepReport, String> {
    let found = find_unfinished(layout).map_err(|e| e.to_string())?;
    let mut report = SweepReport {
        live: found.live,
        ..SweepReport::default()
    };
    for mark in found.dead {
        let id = mark.id().clone();
        match store.get(&id) {
            Ok(record) => {
                // The wiki is whole once its first change is kept as an act; a creation killed between the
                // record and the act has it written now, from the history, and its mark stays if that fails.
                let now = inklkunn_store::record::now_secs();
                match act::repair(acts, storage, layout, &record, now) {
                    Ok(_) => {
                        let _ = mark.finish();
                        report.completed.push(id);
                    }
                    Err(why) => {
                        audit.after(&id, false);
                        report.left_behind.push((id, why));
                    }
                }
            }
            Err(StoreError::NotFound) => {
                if let Some(why) = refuse_removal(storage, layout, &id, store_is_new) {
                    audit.after(&id, false);
                    report.left_behind.push((id, why));
                    continue;
                }
                // The trail first: an act it cannot take is not done.
                if let Err(why) = audit.before(&id) {
                    audit.after(&id, false);
                    report.left_behind.push((id, why));
                    continue;
                }
                match settle(mark, discard(layout, signer, &id)) {
                    Cleanup::Removed => {
                        audit.after(&id, true);
                        report.removed.push(id);
                    }
                    other => {
                        audit.after(&id, false);
                        report.left_behind.push((id, other.to_string()));
                    }
                }
            }
            Err(e) => {
                // The record store cannot say: removing a wiki that might exist would be worse than waiting.
                audit.after(&id, false);
                report
                    .left_behind
                    .push((id, format!("the record store could not be read ({e})")));
            }
        }
    }
    Ok(report)
}

/// Why `wiki discard-unfinished` did nothing (RFC 007 D-1). Each says what state things are in: **none of them removed anything.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscardRefusal {
    /// No creation mark of this id exists: there is no unfinished creation to discard, and nothing is removed without one (a wiki's
    /// directories are never removed by their id alone).
    NoUnfinishedCreation,
    /// The creation is running right now, in another process or thread: it is left alone.
    Alive,
    /// **The record of this wiki is stored** (it was complete, and only its mark was left): it is a wiki, and no command removes a
    /// wiki. The next start's sweep removes the mark.
    Stored,
    /// The record store could not say whether the wiki is stored, and removing a wiki that might exist is worse than waiting.
    StoreCannotSay(String),
    /// The creation marks could not be listed.
    Marks(String),
}

impl std::fmt::Display for DiscardRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DiscardRefusal::NoUnfinishedCreation => write!(
                f,
                "no unfinished creation of that id exists (no creation mark): nothing was removed"
            ),
            DiscardRefusal::Alive => write!(
                f,
                "that creation is running right now in another process; it is left alone, and nothing was removed"
            ),
            DiscardRefusal::Stored => write!(
                f,
                "the record of that wiki is stored, so it is a wiki and not an unfinished creation; no command removes a wiki, and nothing was removed"
            ),
            DiscardRefusal::StoreCannotSay(e) => write!(
                f,
                "the record store could not say whether that wiki is stored ({e}); nothing was removed"
            ),
            DiscardRefusal::Marks(e) => {
                write!(
                    f,
                    "the creation marks could not be listed ({e}); nothing was removed"
                )
            }
        }
    }
}

impl std::error::Error for DiscardRefusal {}

/// **`wiki discard-unfinished`'s act** (RFC 007 D-1): remove, for a person who asked for it, what `sweep_unfinished_creations` would
/// remove for a creation that never finished, **and nothing else**: the sealed key record, the repository, the scratch directory,
/// what an import kept beside it, the lock file and the mark (`discard`). It is the same removal, reached by the one thing the sweep
/// will not do: remove a repository that holds a sealed block (R9: only a person discards a history).
///
/// Refused, with nothing removed: when no mark of this id exists, when the creation is alive, and when the record of the wiki is in
/// `store` (a wiki whose record was stored is never discarded, whatever its directories hold). `audit` is asked before the removal,
/// as the sweep's is, and a refusal of the trail stops it.
pub fn discard_unfinished_creation(
    store: &dyn WikiStore,
    layout: &RootLayout,
    signer: &dyn RepositoryBootstrap,
    id: &WikiId,
    audit: &dyn SweepAudit,
) -> Result<Cleanup, DiscardRefusal> {
    let mark = discardable(store, layout, id)?;
    if let Err(why) = audit.before(id) {
        audit.after(id, false);
        return Ok(Cleanup::LeftBehind {
            repo: layout.repo_dir(id),
            error: format!("the audit trail did not take the act ({why}); nothing was removed"),
        });
    }
    let cleanup = settle(mark, discard(layout, signer, id));
    audit.after(id, cleanup == Cleanup::Removed);
    Ok(cleanup)
}

/// The creation mark of `id` when `id` is an unfinished creation that a person may discard: its mark is there and dead, and the
/// store has no record of it. **Every refusal of [`discard_unfinished_creation`] is decided here**, so that the question can be asked
/// first ([`check_unfinished_creation`]) and nothing is described as an unfinished creation that is a wiki.
fn discardable(
    store: &dyn WikiStore,
    layout: &RootLayout,
    id: &WikiId,
) -> Result<CreationMark, DiscardRefusal> {
    let found = find_unfinished(layout).map_err(|e| DiscardRefusal::Marks(e.to_string()))?;
    if found.live.contains(id) {
        return Err(DiscardRefusal::Alive);
    }
    let Some(mark) = found.dead.into_iter().find(|m| m.id() == id) else {
        return Err(DiscardRefusal::NoUnfinishedCreation);
    };
    match store.get(id) {
        Ok(_) => return Err(DiscardRefusal::Stored),
        Err(StoreError::NotFound) => {}
        Err(e) => return Err(DiscardRefusal::StoreCannotSay(e.to_string())),
    }
    Ok(mark)
}

/// Would [`discard_unfinished_creation`] go ahead for `id`? It asks what that function asks (the mark, whether the creation is
/// alive, whether the record is stored) and **removes nothing and writes nothing**: what `wiki discard-unfinished` says it found is
/// said only after this answers.
pub fn check_unfinished_creation(
    store: &dyn WikiStore,
    layout: &RootLayout,
    id: &WikiId,
) -> Result<(), DiscardRefusal> {
    discardable(store, layout, id).map(drop)
}

/// Why the sweep must not remove the unfinished creation `id` (no record in the store), or `None` when it may.
fn refuse_removal(
    storage: &dyn Storage,
    layout: &RootLayout,
    id: &WikiId,
    store_is_new: bool,
) -> Option<String> {
    if store_is_new {
        return Some(
            "this start made the store, so the lack of a record proves nothing; nothing was removed"
                .to_owned(),
        );
    }
    match holds_sealed_block(storage, &layout.repo_dir(id)) {
        Ok(false) => None,
        Ok(true) => Some(
            "its repository holds a sealed block, so it may be a wiki whose record was lost; nothing was removed"
                .to_owned(),
        ),
        Err(e) => Some(format!(
            "its repository could not be examined for a sealed block ({e}); nothing was removed"
        )),
    }
}

/// The format prikk wrote in a repository it just created: the decimal number in `.prikk/FORMAT` (prikk's own marker),
/// read whole and bounded, or nothing when it is not a short run of digits. Information only; see where it is used.
fn created_format(repo: &Path) -> Option<String> {
    use std::io::Read;
    let mut text = String::new();
    std::fs::File::open(repo.join(".prikk").join("FORMAT"))
        .ok()?
        .take(16)
        .read_to_string(&mut text)
        .ok()?;
    let digits = text.trim();
    (!digits.is_empty() && digits.len() <= 9 && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.to_owned())
}

/// Does the repository at `repo` hold a sealed block in any view? A directory that is not (yet) a prikk
/// repository holds none. `branch list` naming a view, or the default view's `log` listing a block, says yes.
fn holds_sealed_block(storage: &dyn Storage, repo: &Path) -> Result<bool, StorageError> {
    // A creation killed before `prikk init` left a directory prikk would refuse; that is not a failure to read.
    if !repo.join(".prikk").exists() {
        return Ok(false);
    }
    if !storage.views(repo)?.views.is_empty() {
        return Ok(true);
    }
    let main = Point::View("heads/main".to_owned());
    Ok(!storage.history(repo, &main, Some(1))?.blocks.is_empty())
}

/// The repository directory of a wiki, for callers that hold a record.
pub fn repo_of(layout: &RootLayout, record: &WikiRecord) -> PathBuf {
    layout.repo_dir(&record.id)
}

/// Is `p` the repository directory of `record` under `layout`?
pub fn is_repo_of(layout: &RootLayout, record: &WikiRecord, p: &Path) -> bool {
    layout.repo_dir(&record.id) == p
}
