//! **The one reader of a file's text at a block** (RFC 006 D-8; INV-13; handoff G-T4, corrections H-1 and J-1 – J-3). Every read of a
//! page's or a knowledge file's text at a block passes here, so that hidden text is hidden wherever it is read: the permalink, the
//! pages it includes, both sides of a diff, a proposal's base, a revise, a rollback, *Why is this here?* and the sources a change
//! attached.
//!
//! ```text
//! (view, block, path) ─▶ any change of the wiki with its content hidden? ─▶ none: read the file at the block
//!                                                                          ─▶ some: who last wrote the path at or before the block?
//!                        that change has its content hidden: hidden (its tombstone)      not: read the file
//! ```
//!
//! **What is hidden is decided by who wrote the text, never by what it says** (J-1; the rule, what *wrote* means for a path in
//! prikk's block model, and what is done with every case that cannot be settled, are the account of [`super::writes`]): the text of
//! a path at a block is hidden exactly when the change that last wrote the path at or before the block has its content hidden,
//! following a pure rename back to the change that wrote the text it moved. B writes personal data to a page, C edits another page,
//! D removes the data: at C the page still reads as B wrote it, and hiding B hides it there. Bytes another change wrote
//! independently are not hidden, and **no bound answers *not hidden***. The decision is a lookup in the index of who wrote each
//! path (J-2), the same for every number of changes and of hidden changes.
//!
//! **Private on purpose.** This module is the only one that asks the storage for the bytes of a file at a block (the write
//! path's own reads in `acceptance` and `knowledge::curation` are the two other places, listed in the gate below). The gate is a
//! test over the crate's sources ([`tests`]): a call to the storage's `read` anywhere else fails it, and so does a call of
//! `materialize`, `with_tree`, `with_block_tree`, `diff` or a `Tip {` literal outside the places that may make it, each with its
//! reason (J-3). **The places are call sites, not files** (L-4): one function of one file and the number of its calls, so that a
//! second call in an allowed function, or a call in another function of an allowed file, fails the gate. The entry points that do
//! not check say in their names what they read and why it may be unchecked, and **each of their callers is listed one by one**, with
//! its reason, in the same gate:
//!
//! - [`ReadService::bytes_at_tip`]: **a view's tip**, which only [`ReadService::tip`] makes. The content of a view's tip cannot be
//!   hidden (D-8), and the tip check (RFC 006 D-8; `tipcheck`) is what keeps it so;
//! - [`ReadService::rules_bytes_at`]: **a governance file**, which is the rules and not a revision's text;
//! - [`ReadService::bytes_unchecked_at`]: the tip check's comparison and the one audited act that shows hidden content;
//! - [`ReadService::file_for_trace`]: *Why is this here?* aligns one version of a page with the next and says which change wrote a
//!   paragraph, never what it said (a hidden change is still a change of the page's history, with its tombstone);
//! - the verdict of whether a rollback would merge, which is a boolean.
//!
//! **Cost.** A wiki in which nothing has had its content hidden pays one store query for a read, nothing else. A wiki in which
//! something has pays a few indexed queries and no call to prikk, **whatever the history and the number of changes hidden**.

use inklkunn_prikk::{Point, StorageError};
use inklkunn_store::WikiRecord;

use super::writes::{Authorship, RequestBudget};
use super::{ReadError, ReadService, Tip};
use crate::merge::{PageText, merge};
use crate::tombstone::Mark;

/// What the text of a file at a block is, as a reader may be given it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockText {
    /// The file's text.
    Text(String),
    /// There was no such file at the block.
    Missing,
    /// The file is not text (not UTF-8).
    NotText,
    /// The file is larger than a page may be.
    TooLarge,
    /// The text is hidden by moderation (RFC 006 D-8): the mark of the hiding of the change that wrote it. **Nothing of the
    /// text is given.**
    Hidden(Box<Mark>),
}

/// What reading the bytes of a file at a block gave.
pub(super) enum FileAt {
    /// The bytes.
    Held(Vec<u8>),
    /// There was no such file at the block.
    Missing,
    /// The file is larger than the bound asked for (the refusal the storage gave).
    TooLarge(StorageError),
    /// The text is hidden by moderation.
    Hidden(Box<Mark>),
}

/// **Is this the refusal that says the file is not there?** (correction L-3) prikk says so in its own words, which are not the same in
/// every version it admits: `path P does not exist at REF` (0.54.0 – 0.58.0), the refusal `path-not-found` where it reports one (0.57.0
/// and later, under `--format json`), and the test double's `path P not found`. A refusal that is none of them (an unknown block, a
/// bound, a damaged store) says nothing of the file.
pub(super) fn is_no_such_path(e: &StorageError, path: &str) -> bool {
    let StorageError::Refused {
        kind,
        reason: None,
        message,
        ..
    } = e
    else {
        return false;
    };
    match kind.as_deref() {
        Some(kind) => kind == "path-not-found",
        None => {
            message.contains(&format!("path {path} does not exist"))
                || *message == format!("path {path} not found")
        }
    }
}

/// What the tip check and the audited reveal read: the bytes, unchecked.
pub(super) enum Unchecked {
    /// The bytes.
    Held(Vec<u8>),
    /// There was no such file at the point.
    Missing,
    /// The file is larger than a page may be.
    Large,
    /// The storage refused, and not with *the file is not there*: whether the file is there, and what it holds, is not known (a
    /// damaged store, a bound, a refusal this reader does not know). **Not a file's absence**: whatever asks must treat it as a file
    /// that cannot be compared, never as no file (P-1).
    CannotTell,
}

impl ReadService {
    /// The text of the file at `path` at the block `block_id`, **unless it is hidden**: the one function the text of a page
    /// at a block is read through (see the module's account). `view` is the view whose log orders the blocks (the default
    /// view for `None`). **One lookup, with the budget of one request for itself** (*per call*, correction Q-3): a request that reads
    /// several texts hands them one budget (`text_at_within`).
    pub fn text_at(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        block_id: &str,
        path: &str,
    ) -> Result<BlockText, ReadError> {
        self.text_at_within(wiki, view, block_id, path, &self.request_budget())
    }

    /// [`ReadService::text_at`] drawing from the budget of the request that asks.
    pub(super) fn text_at_within(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        block_id: &str,
        path: &str,
        budget: &RequestBudget,
    ) -> Result<BlockText, ReadError> {
        Ok(
            match self.file_at(
                wiki,
                view,
                block_id,
                path,
                self.config.page_max_bytes,
                budget,
            )? {
                FileAt::Held(bytes) => match String::from_utf8(bytes) {
                    Ok(text) => BlockText::Text(text),
                    Err(_) => BlockText::NotText,
                },
                FileAt::Missing => BlockText::Missing,
                FileAt::TooLarge(_) => BlockText::TooLarge,
                FileAt::Hidden(mark) => BlockText::Hidden(mark),
            },
        )
    }

    /// The file at `path` at the block, as bytes of at most `max` (the bound the caller reads a file by), **unless its text is
    /// hidden**.
    pub(super) fn file_at(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        block_id: &str,
        path: &str,
        max: u64,
        budget: &RequestBudget,
    ) -> Result<FileAt, ReadError> {
        match self.file_at_checked::<std::convert::Infallible>(
            wiki, view, block_id, path, max, budget, None,
        )? {
            Ok(file) => Ok(file),
            Err(never) => match never {},
        }
    }

    /// [`ReadService::file_at`] with a question asked **between the decision and the read**: when `before` is given, the file's size
    /// is asked of the storage (`stat`, no bytes) once the file is known to be there and not hidden, and `before` is told it. A
    /// `before` that answers `Some(stop)` ends the read there, and the caller gets `Err(stop)` with no byte read: a file too large for
    /// what is served, an answer that needs no bytes (`304`), the share of the budget the read would take (RFC 011 D-2). The decision
    /// of what is hidden is first and unchanged: **a hidden file is never asked about, and never read.**
    #[allow(clippy::too_many_arguments)]
    pub(super) fn file_at_checked<S>(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        block_id: &str,
        path: &str,
        max: u64,
        budget: &RequestBudget,
        before: Option<&dyn Fn(u64) -> Option<S>>,
    ) -> Result<Result<FileAt, S>, ReadError> {
        // What is there and whose it is are two questions; the second is asked first, so that a hidden text is never read.
        let unattributed = match self.authorship(wiki, view, block_id, path, budget)? {
            Authorship::Hidden(mark) => return Ok(Ok(FileAt::Hidden(mark))),
            Authorship::NothingHidden | Authorship::Shown { written: true } => false,
            // Nobody is recorded as having written the path: a text there cannot be attributed (and is not given).
            Authorship::Shown { written: false } => true,
        };
        let point = Point::Block(block_id.to_owned());
        let repo = self.layout.repo_dir(&wiki.id);
        if let Some(before) = before {
            match self.storage.stat(&repo, &point, path) {
                Ok(_) if unattributed => return Err(ReadError::NotCheckedYet),
                Ok(meta) => {
                    if let Some(stop) = before(meta.size) {
                        return Ok(Err(stop));
                    }
                }
                // Where nobody is recorded as having written the path, only *not found* says there is no file.
                Err(e) if is_no_such_path(&e, path) => return Ok(Ok(FileAt::Missing)),
                Err(StorageError::Refused { .. }) if unattributed => {
                    return Err(ReadError::NotCheckedYet);
                }
                Err(StorageError::Refused { .. }) => return Ok(Ok(FileAt::Missing)),
                Err(e) => return Err(self.storage_error(wiki, e)),
            }
        }
        match self.storage.read(&repo, &point, path, max) {
            Ok(_) if unattributed => Err(ReadError::NotCheckedYet),
            Ok(bytes) => Ok(Ok(FileAt::Held(bytes))),
            Err(refused @ StorageError::Refused { .. }) => {
                // Either there was no such file then, or it is over the size read: `stat` tells.
                match self.storage.stat(&repo, &point, path) {
                    Ok(_) if unattributed => Err(ReadError::NotCheckedYet),
                    Ok(_) => Ok(Ok(FileAt::TooLarge(refused))),
                    // Where nobody is recorded as having written the path, only *not found* says there is no text: any other
                    // refusal says nothing, and a text that may be there is unattributed (correction L-3).
                    Err(e) if unattributed && !is_no_such_path(&e, path) => {
                        Err(ReadError::NotCheckedYet)
                    }
                    Err(StorageError::Refused { .. }) => Ok(Ok(FileAt::Missing)),
                    Err(e) => Err(self.storage_error(wiki, e)),
                }
            }
            Err(e) => Err(self.storage_error(wiki, e)),
        }
    }

    /// The text of `path` as a view's tip holds it, as the storage gave it. **Unchecked**: the content of a view's tip cannot
    /// be hidden (RFC 006 D-8), and the check that keeps it so is [`ReadService::tip_check`]. Only a [`Tip`] can be asked, and only
    /// [`ReadService::tip`] makes one.
    pub(super) fn bytes_at_tip(
        &self,
        wiki: &WikiRecord,
        tip: &Tip,
        path: &str,
    ) -> Result<Vec<u8>, ReadError> {
        self.storage
            .read(
                &self.layout.repo_dir(&wiki.id),
                &Point::Block(tip.block_id().to_owned()),
                path,
                self.config.page_max_bytes,
            )
            .map_err(|e| self.storage_error(wiki, e))
    }

    /// A governance file at a point, as bytes of at most `max`. **Unchecked**: the rules are not a revision's text, and what a
    /// wiki's rules are does not depend on what moderation hides.
    pub(super) fn rules_bytes_at(
        &self,
        wiki: &WikiRecord,
        point: &Point,
        path: &str,
        max: u64,
    ) -> Result<Vec<u8>, ReadError> {
        self.storage
            .read(&self.layout.repo_dir(&wiki.id), point, path, max)
            .map_err(|e| self.storage_error(wiki, e))
    }

    /// A page's text at a block **for *Why is this here?* to align**, whatever moderation hides of it: the reading compares one
    /// version of the page with the next to say which change wrote each paragraph, and says only *which change* (a number). What
    /// it prints of a paragraph is the paragraph of the tip, which cannot be hidden, and what it prints of a change is the change as
    /// every surface gives it (masked). **No text read here leaves the comparison.**
    pub(super) fn file_for_trace(
        &self,
        wiki: &WikiRecord,
        block_id: &str,
        path: &str,
    ) -> Result<FileAt, ReadError> {
        let point = Point::Block(block_id.to_owned());
        match self.bytes_unchecked_at(wiki, &point, path)? {
            Unchecked::Held(bytes) => Ok(FileAt::Held(bytes)),
            Unchecked::Missing => Ok(FileAt::Missing),
            Unchecked::Large | Unchecked::CannotTell => match self.storage.read(
                &self.layout.repo_dir(&wiki.id),
                &point,
                path,
                self.config.page_max_bytes,
            ) {
                Err(refused) => Ok(FileAt::TooLarge(refused)),
                Ok(bytes) => Ok(FileAt::Held(bytes)),
            },
        }
    }

    /// The raw bytes of a knowledge file at a block, **unchecked**, to decide only whether the wiki can read it
    /// ([`super::preview`]'s `knowledge_readability_at`, G-T6 correction S-2): at most `bound` bytes, and the verdict is all
    /// that leaves the caller, never the bytes. A knowledge file is judged where it stands at a view's tip (the content of a
    /// tip cannot be hidden), and a file the service cannot read at all is the very case this is asked about.
    pub(super) fn bytes_for_readability(
        &self,
        repo: &std::path::Path,
        point: &Point,
        path: &str,
        bound: u64,
    ) -> Result<Vec<u8>, StorageError> {
        self.storage.read(repo, point, path, bound)
    }

    /// The file at a point, **unchecked**, for the two things that must see what is hidden: the comparison of a change's files
    /// with the views' tips (what the content of a tip is) and the one audited act that shows hidden content. Nothing else
    /// may read through it.
    pub(super) fn bytes_unchecked_at(
        &self,
        wiki: &WikiRecord,
        point: &Point,
        path: &str,
    ) -> Result<Unchecked, ReadError> {
        let repo = self.layout.repo_dir(&wiki.id);
        match self
            .storage
            .read(&repo, point, path, self.config.page_max_bytes)
        {
            Ok(bytes) => Ok(Unchecked::Held(bytes)),
            Err(refused @ StorageError::Refused { .. }) => {
                // Either the file is not there at that point, or it is over the size read: `stat` tells.
                match self.storage.stat(&repo, point, path) {
                    // Only the refusal that says *not found* says the file is not there; any other says nothing of it (P-1).
                    Err(e) if is_no_such_path(&e, path) => Ok(Unchecked::Missing),
                    Err(StorageError::Refused { .. }) => Ok(Unchecked::CannotTell),
                    Ok(_) => Ok(Unchecked::Large),
                    Err(_) => Err(self.storage_error(wiki, refused)),
                }
            }
            Err(e) => Err(self.storage_error(wiki, e)),
        }
    }

    // ------------------------------------------------------------------------------------ what is hidden

    /// Is the text of the file at `path` at the block hidden, and by which hiding? `Ok(None)` when it is not. **A store that cannot
    /// be read is an error**, never *nothing hidden*, and so is a service that has no record of what moderation hides (correction
    /// L-8); a text that cannot be attributed is [`ReadError::NotCheckedYet`], never *not hidden* (see the account in
    /// `read/writes.rs`). **One lookup, with the budget of one request for itself** (*per call*, correction Q-3): a request that asks
    /// for several hands them one budget (`hidden_text_within`).
    pub fn hidden_text(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        block_id: &str,
        path: &str,
    ) -> Result<Option<Mark>, ReadError> {
        self.hidden_text_within(wiki, view, block_id, path, &self.request_budget())
    }

    /// [`ReadService::hidden_text`] drawing from the budget of the request that asks.
    pub(super) fn hidden_text_within(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        block_id: &str,
        path: &str,
        budget: &RequestBudget,
    ) -> Result<Option<Mark>, ReadError> {
        Ok(match self.authorship(wiki, view, block_id, path, budget)? {
            Authorship::NothingHidden | Authorship::Shown { written: true } => None,
            Authorship::Hidden(mark) => Some(*mark),
            // Nobody is recorded as having written the path: nothing is hidden if nothing is there, and a text that is there
            // cannot be attributed. One `stat` tells which, and only the refusal that says *not found* says there is no file
            // (correction L-3): any other refusal says nothing, and is no more a file's absence than the file is.
            Authorship::Shown { written: false } => match self.storage.stat(
                &self.layout.repo_dir(&wiki.id),
                &Point::Block(block_id.to_owned()),
                path,
            ) {
                Ok(_) => return Err(ReadError::NotCheckedYet),
                Err(e) if is_no_such_path(&e, path) => None,
                Err(StorageError::Refused { .. }) => return Err(ReadError::NotCheckedYet),
                Err(e) => return Err(self.storage_error(wiki, e)),
            },
        })
    }

    /// **Would undoing a change merge cleanly over the tip?** The pages `paths` as they were at `parent` (the change's parent), written
    /// against `undoes` (the change), over the tip's: the three-way merge the acceptance runs (RFC 004 D-5). Only the pages the
    /// rollback writes are asked, so a change anywhere else is no obstacle. **The answer is a verdict and nothing else**: the
    /// texts are read here, whatever moderation hides of them, because a way back that is refused (its text is hidden) is
    /// refused for the reason it would have been offered, and that is asked of the files; no text leaves this function. A page
    /// that cannot be read as text at any of the three is not one that can be merged.
    pub(super) fn rollback_merges(
        &self,
        wiki: &WikiRecord,
        undoes: &str,
        parent: &str,
        tip_block: &str,
        paths: &[String],
    ) -> Result<bool, ReadError> {
        let (mut base, mut theirs, mut ours) = (Vec::new(), Vec::new(), Vec::new());
        for path in paths {
            let (Some(was), Some(now), Some(before)) = (
                self.merge_text(wiki, undoes, path)?,
                self.merge_text(wiki, tip_block, path)?,
                self.merge_text(wiki, parent, path)?,
            ) else {
                return Ok(false);
            };
            if let Some(text) = was {
                base.push(PageText::new(path.clone(), text));
            }
            if let Some(text) = now {
                theirs.push(PageText::new(path.clone(), text));
            }
            if let Some(text) = before {
                ours.push(PageText::new(path.clone(), text));
            }
        }
        Ok(merge(&base, &theirs, &ours).is_clean())
    }

    /// The text of a file at a block for the merge's verdict: `Some(None)` when there was no such file, `None` when it is not
    /// text or too large.
    fn merge_text(
        &self,
        wiki: &WikiRecord,
        block: &str,
        path: &str,
    ) -> Result<Option<Option<String>>, ReadError> {
        Ok(
            match self.bytes_unchecked_at(wiki, &Point::Block(block.to_owned()), path)? {
                Unchecked::Held(bytes) => String::from_utf8(bytes).ok().map(Some),
                Unchecked::Missing => Some(None),
                Unchecked::Large | Unchecked::CannotTell => None,
            },
        )
    }
}

#[cfg(test)]
mod tests;
