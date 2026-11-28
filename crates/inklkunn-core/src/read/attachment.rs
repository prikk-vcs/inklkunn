//! **An attachment at a view's tip** (RFC 011 D-1 – D-3; handoff A-T1, A-T2): the bytes the content origin's file route serves, and
//! what an image embed of a page is decided to be. Nothing here reads a byte past the one reader ([`ReadService::file_at_checked`]):
//! a file is given only after the check of what moderation hides, and a decision about an embed reads **no bytes at all** (the
//! file's presence at the tip, whose it is, and its name).
//!
//! # What is served
//!
//! The file `attachments/{path}` as the **default view's tip** holds it (any view's, when one is named). A hidden file is
//! [`AttachmentOutcome::Hidden`], a file nobody is recorded as having written is [`ReadError::NotCheckedYet`] (not hidden, not
//! served, no tombstone), and a file that is not there, or whose name is not one a file may have, is
//! [`AttachmentOutcome::NotThere`]: **one answer** whichever it is, so that the route cannot be asked which files exist beyond
//! what a reader of the wiki may see. A sidecar (`{path}.meta.yaml`) is a file's metadata and is not served as a file.
//!
//! **The validators** are the tip's block and the path (as a page's raw source has): the writes index, which would name the
//! file's last writer, is built only while a change of the wiki is hidden, so a validator from it would be two shapes for one
//! file. The tag changes whenever the tip does and never serves less than the truth; `no-cache` (the route's) makes a browser ask
//! each time, and a `304` costs no bytes.
//!
//! **The bounds.** A file over [`ReadConfig::file_max_bytes`](super::ReadConfig::file_max_bytes) is [`AttachmentOutcome::TooLarge`], and nothing of it is read. **The
//! read holds a share of what prikk may be asked for at once** ([`ReadService::with_file_share`], a quarter of the admission
//! budget): the call's own ceiling (a `cat` of this wiki's store, which is what the admission gate is charged) or the file's size,
//! whichever is more, and no more than the share. Beyond the share the answer is [`AttachmentOutcome::Busy`] at once, and a read of a
//! page has the rest of the budget.
//!
//! # What a hide of one file is bound to
//!
//! A hide of one file is the record of a page revision whose reference is the file's path (RFC 011 D-6): it is **bound to the change that
//! last wrote the file when it was made**, and a later change that writes the path again is another change that no hide names. So the
//! takedown is undone, silently, by a rewrite. The only way into an existing wiki that writes an attachment is the operator's
//! `wiki import-folder` (a proposal writes none, P-4, and `import-bundle` makes a new wiki), and it **refuses, by name, a path that carries
//! a hide in force** (the file's, or its sidecar's) until it is unhidden, whether the file is there or not
//! ([`crate::import::Existing::with_hidden_files`]). **That is the limit**: a write that does not go through the service's own paths (a
//! change signed into the repository by other means) is not seen by the hide. A sidecar is hidden whenever its file is, whoever wrote it.
//!
//! # What an embed is decided to be
//!
//! At the tip: the file is **not there** (an ordinary span, no invitation), **hidden** (its tombstone), **not checked yet**
//! (whose it is has not been settled), or **shown**. In an **older version** of a page the file is shown only when it is the one
//! the page had: its last writer at that block is its last writer at the tip, by the writes index
//! ([`ReadService::later_writers`]). Otherwise it is **changed since**, or **removed since**; and where the index cannot decide, it
//! is *changed since* too, and the render is not kept (a later one will know).

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use inklkunn_prikk::cost::{ReadVerb, ceiling_for};
use inklkunn_prikk::{Point, StorageError};
use inklkunn_store::{WikiId, WikiRecord};

use super::raw::path_tag;
use super::text::{BlockText, FileAt};
use super::writes::RequestBudget;
use super::{Cause, ReadError, ReadService, Tip};
use crate::tombstone::Mark;

/// The directory attachments live under.
pub const ATTACHMENTS_DIR: &str = "attachments";

/// The suffix of a file's sidecar (its licence and attribution).
pub const SIDECAR_SUFFIX: &str = ".meta.yaml";

/// The share of the admission budget the file route may hold when none is given: a quarter of the default budget.
pub const DEFAULT_FILE_SHARE_BYTES: u64 = 256 << 20;

/// The most listings of a wiki's tips held at once: its newest tip's and the one before (a read that began at the old tip finishes at it).
const MAX_HELD_LISTINGS_PER_WIKI: usize = 2;

/// The most listings held for all wikis at once: a bound on what a server that serves very many wikis keeps, and far above what a busy
/// server serves in the seconds a tip is held. **Per wiki first**: a bound for the whole server would let one wiki whose tip moves push the
/// others' out, and each of their next reads would ask the repository for its listing again.
const MAX_HELD_LISTINGS: usize = 256;

/// The repository path of the attachment `rel` names (`attachments/{rel}`), **when `rel` can be the name of a file there**: every
/// component is non-empty, is not `.` or `..`, and is plain ASCII with no control character, no backslash and no more than 255
/// bytes, the whole path no more than 1024 (prikk's caps), and it is **not a sidecar**. One name, one address: the same check for a
/// route's path and for a link's target.
#[must_use]
pub fn attachment_path(rel: &str) -> Option<String> {
    let path = format!("{ATTACHMENTS_DIR}/{rel}");
    let sound = !rel.is_empty()
        && path.len() <= inklkunn_markup::path::MAX_PATH_BYTES
        && !rel.ends_with(SIDECAR_SUFFIX)
        && rel.split('/').all(|component| {
            !component.is_empty()
                && component != "."
                && component != ".."
                && component.len() <= inklkunn_markup::path::MAX_COMPONENT_BYTES
                && component
                    .bytes()
                    .all(|b| b.is_ascii() && b >= 0x20 && b != 0x7f && b != b'\\')
        });
    sound.then_some(path)
}

/// The part of an attachment's repository path below `attachments/`.
#[must_use]
pub fn attachment_rel(path: &str) -> Option<&str> {
    path.strip_prefix(ATTACHMENTS_DIR)?.strip_prefix('/')
}

/// What decides whether a request for a file may be answered without its bytes, and the file's headers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Validators {
    /// The entity tag, quoted.
    pub etag: String,
    /// When this service first saw the tip's block, in Unix seconds.
    pub last_modified: i64,
}

/// What the page about an attachment is made of (RFC 011 D-5; handoff A-T4): decided by the one reader, **and no byte of the file read**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttachmentPage {
    /// There is no such file at the tip, or no file can have that name: one answer for both.
    NotThere,
    /// Moderation hid the file: its tombstone is the page. **Nothing of the file, and nothing of its sidecar, is given.**
    Hidden(Box<Mark>),
    /// The file, shown.
    Held(Box<HeldAttachment>),
}

/// An attachment the tip holds and moderation does not hide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldAttachment {
    /// The file's repository path (`attachments/…`).
    pub path: String,
    /// Its size in bytes, as the tip's listing has it.
    pub size: u64,
    /// What its sidecar says.
    pub sidecar: Sidecar,
    /// The block of the change that last wrote the file, when the writes index names it now. **Never guessed**: `None` says only that
    /// the index does not name it yet, and the page then has no link to a change.
    pub written_by: Option<String>,
}

/// What a file's sidecar (`{path}.meta.yaml`) comes to at the tip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sidecar {
    /// The tip has none.
    Absent,
    /// Its text, read through the one reader as the text of a file at the tip (**as written; a surface escapes it**).
    Text(String),
    /// Moderation hid the sidecar (without the file): the page says so and gives none of it.
    Hidden(Box<Mark>),
    /// There is one, and it cannot be read as text within a page's bound.
    Unreadable,
}

/// The files a removal of an attachment takes (RFC 011 D-6): the file and its sidecar, when the tip has one, against the tip they are
/// removed from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentFiles {
    /// The file's repository path, then its sidecar's when there is one.
    pub paths: Vec<String>,
    /// The tip's state id: the base a proposal that removes them is written against.
    pub state_id: String,
    /// The tip's block id.
    pub block_id: String,
}

/// An attachment as the tip holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentFile {
    /// The tip it was read at.
    pub tip: Tip,
    /// The file's repository path (`attachments/…`).
    pub path: String,
    /// The file's bytes, exactly as stored.
    pub bytes: Vec<u8>,
    /// What the validators are.
    pub validators: Validators,
}

/// What a request for an attachment came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttachmentOutcome {
    /// The file.
    Found(Box<AttachmentFile>),
    /// The caller's validators match: the file is the one it has. **No byte was read.** The answer is made only after the check of
    /// what moderation hides.
    NotModified(Validators),
    /// There is no such file at the tip (or no file has such a name): one answer for both.
    NotThere,
    /// The file is hidden by moderation: the mark of its hiding. **Nothing of the file is given.**
    Hidden(Box<Mark>),
    /// The file is over the limit the caller serves by, and nothing of it was read.
    TooLarge {
        /// The file's size in bytes.
        size: u64,
    },
    /// The file route holds its whole share of the admission budget: ask again in a little while.
    Busy,
}

/// What an embed of an attachment is decided to be, **from what is known of the file and never from its bytes**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum EmbedState {
    /// The file is served: an image.
    Shown,
    /// The file is hidden by moderation.
    Hidden(Box<Mark>),
    /// Whose file it is has not been settled yet: a note, and the render is not kept.
    NotChecked,
    /// There is no such file (at the tip, or at that version): the ordinary span.
    Absent,
    /// An older version: the file at the tip is not the one the version had. `settled` is `false` when the index could not decide, and
    /// the render is then not kept.
    Changed { settled: bool },
    /// An older version: the file has been removed since.
    Removed,
}

/// The attachments a tip holds, by repository path, with each one's size.
type Listing = BTreeMap<String, u64>;

/// `(wiki, the tip's block)`: what a listing is of.
type ListingKey = (WikiId, String);

/// The listings of tips' attachments that were asked for, newest last.
#[derive(Debug, Default)]
pub(super) struct Listings(Mutex<VecDeque<(ListingKey, Arc<Listing>)>>);

impl Listings {
    fn get(&self, key: &ListingKey) -> Option<Arc<Listing>> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|(held, _)| held == key)
            .map(|(_, listing)| Arc::clone(listing))
    }

    fn keep(&self, key: ListingKey, listing: Arc<Listing>) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.retain(|(k, _)| *k != key);
        let wiki = key.0.clone();
        held.push_back((key, listing));
        // The wiki's own, oldest first, beyond its share; then, only if the server as a whole holds too many, the oldest of all.
        while held.iter().filter(|((w, _), _)| *w == wiki).count() > MAX_HELD_LISTINGS_PER_WIKI {
            if let Some(at) = held.iter().position(|((w, _), _)| *w == wiki) {
                held.remove(at);
            }
        }
        while held.len() > MAX_HELD_LISTINGS {
            held.pop_front();
        }
    }
}

/// What the file route may hold of the admission budget at once (RFC 011 D-2): a count of bytes with a ceiling, taken whole or not at all.
#[derive(Debug)]
pub(super) struct FileShare {
    capacity: u64,
    held: Mutex<u64>,
}

impl FileShare {
    pub(super) fn new(capacity: u64) -> Arc<Self> {
        Arc::new(FileShare {
            capacity,
            held: Mutex::new(0),
        })
    }

    /// Take `wanted` bytes (and never more than the whole share, so that a read larger than it can be alone in it), or `None` when
    /// the others hold too much of it.
    fn take(self: &Arc<Self>, wanted: u64) -> Option<Held> {
        let bytes = wanted.min(self.capacity);
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if held
            .checked_add(bytes)
            .is_none_or(|sum| sum > self.capacity)
        {
            return None;
        }
        *held += bytes;
        Some(Held {
            share: Arc::clone(self),
            bytes,
        })
    }
}

/// A part of the file route's share, given back when it is dropped.
#[derive(Debug)]
struct Held {
    share: Arc<FileShare>,
    bytes: u64,
}

impl Drop for Held {
    fn drop(&mut self) {
        let mut held = self
            .share
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *held = held.saturating_sub(self.bytes);
    }
}

/// Why a file is not given, inside the reader's question between the decision and the read.
enum Stop {
    TooLarge(u64),
    Unchanged,
    Busy,
}

impl ReadService {
    /// The share of the admission budget the file route may hold at once, in bytes (a quarter of
    /// `INKLKUNN_ADMISSION_BUDGET_MIB`, set by the server). Without it the share is [`DEFAULT_FILE_SHARE_BYTES`].
    #[must_use]
    pub fn with_file_share(mut self, bytes: u64) -> Self {
        self.file_share = FileShare::new(bytes);
        self
    }

    /// The attachment `rel` names at the view's tip (the default view for `None`), **through the one reader**: see the module's account.
    /// `unchanged` is asked of the validators once the file is known to be there and not hidden, and answers whether the caller already
    /// has this file (a conditional request), in which case no byte is read.
    pub fn attachment(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        rel: &str,
        unchanged: &dyn Fn(&Validators) -> bool,
    ) -> Result<AttachmentOutcome, ReadError> {
        let limit = self.config.file_max_bytes;
        let Some(path) = attachment_path(rel) else {
            return Ok(AttachmentOutcome::NotThere);
        };
        let tip = self.tip(wiki, view)?;
        let validators = Validators {
            etag: format!("\"{}-{:08x}\"", tip.block_id(), path_tag(&path)),
            last_modified: self.first_seen(wiki, &tip),
        };
        let held: Mutex<Option<Held>> = Mutex::new(None);
        let ceiling = ceiling_for(ReadVerb::Cat.cost(self.tips.store_bytes(&wiki.id).unwrap_or(0)));
        let before = |size: u64| -> Option<Stop> {
            if size > limit {
                return Some(Stop::TooLarge(size));
            }
            if unchanged(&validators) {
                return Some(Stop::Unchanged);
            }
            match self.file_share.take(ceiling.max(size)) {
                Some(part) => {
                    *held.lock().unwrap_or_else(PoisonError::into_inner) = Some(part);
                    None
                }
                None => Some(Stop::Busy),
            }
        };
        let read = self.file_at_checked(
            wiki,
            Some(tip.view()),
            tip.block_id(),
            &path,
            limit,
            &self.request_budget(),
            Some(&before),
        )?;
        Ok(match read {
            Err(Stop::TooLarge(size)) => AttachmentOutcome::TooLarge { size },
            Err(Stop::Unchanged) => AttachmentOutcome::NotModified(validators),
            Err(Stop::Busy) => AttachmentOutcome::Busy,
            Ok(FileAt::Held(bytes)) => AttachmentOutcome::Found(Box::new(AttachmentFile {
                tip,
                path,
                bytes,
                validators,
            })),
            Ok(FileAt::Missing) => AttachmentOutcome::NotThere,
            Ok(FileAt::Hidden(mark)) => AttachmentOutcome::Hidden(mark),
            // The size was asked and passed a moment ago: the file changed under the read, or the storage cannot say. Not served.
            Ok(FileAt::TooLarge(refused)) => return Err(self.storage_error(wiki, refused)),
        })
    }

    /// **The page about the attachment `rel` at the default view's tip** (RFC 011 D-5): hidden (its tombstone), or what it is made of. A
    /// hidden file is asked of the one reader and nothing else of it is read; a file nobody is recorded as having written is
    /// [`ReadError::NotCheckedYet`], as the file route says it. The sidecar is read as the text of a file at the tip, through the same
    /// reader, so what is hidden of it stays hidden. **No byte of the file is read.**
    pub fn attachment_page(
        &self,
        wiki: &WikiRecord,
        rel: &str,
    ) -> Result<AttachmentPage, ReadError> {
        let Some(path) = attachment_path(rel) else {
            return Ok(AttachmentPage::NotThere);
        };
        let tip = self.tip(wiki, None)?;
        let listing = self.attachments_at(wiki, &tip)?;
        let Some(size) = listing.get(&path).copied() else {
            return Ok(AttachmentPage::NotThere);
        };
        if let Some(mark) = self.hidden_text(wiki, Some(tip.view()), tip.block_id(), &path)? {
            return Ok(AttachmentPage::Hidden(Box::new(mark)));
        }
        let sidecar_path = format!("{path}{SIDECAR_SUFFIX}");
        let sidecar = if listing.contains_key(&sidecar_path) {
            match self.text_at(wiki, Some(tip.view()), tip.block_id(), &sidecar_path)? {
                BlockText::Text(text) => Sidecar::Text(text),
                BlockText::Hidden(mark) => Sidecar::Hidden(mark),
                BlockText::Missing => Sidecar::Absent,
                BlockText::NotText | BlockText::TooLarge => Sidecar::Unreadable,
            }
        } else {
            Sidecar::Absent
        };
        // Who wrote it: the index's word when it has one, and no link when it has not (the page does not wait for it).
        let written_by = match self.file_writer(wiki, &path) {
            Ok(super::writes::FileWriter::Change { block, .. }) => Some(block),
            _ => None,
        };
        Ok(AttachmentPage::Held(Box::new(HeldAttachment {
            path,
            size,
            sidecar,
            written_by,
        })))
    }

    /// **The files a removal of the attachment `rel` takes**, and the tip they are removed from (RFC 011 D-6): the file and its sidecar when
    /// the tip has one. `None` when the tip has no such file. Hidden or not, a file the tip holds can be proposed for removal.
    pub fn attachment_files(
        &self,
        wiki: &WikiRecord,
        rel: &str,
    ) -> Result<Option<AttachmentFiles>, ReadError> {
        let Some(path) = attachment_path(rel) else {
            return Ok(None);
        };
        let tip = self.tip(wiki, None)?;
        let listing = self.attachments_at(wiki, &tip)?;
        if !listing.contains_key(&path) {
            return Ok(None);
        }
        let sidecar = format!("{path}{SIDECAR_SUFFIX}");
        let mut paths = vec![path];
        if listing.contains_key(&sidecar) {
            paths.push(sidecar);
        }
        Ok(Some(AttachmentFiles {
            paths,
            state_id: tip.state_id().to_owned(),
            block_id: tip.block_id().to_owned(),
        }))
    }

    /// When this service first saw the tip's block, in Unix seconds (now, when the store cannot say).
    pub(super) fn first_seen(&self, wiki: &WikiRecord, tip: &Tip) -> i64 {
        self.derived
            .first_seen(
                &wiki.id,
                std::slice::from_ref(&tip.block_id().to_owned()),
                inklkunn_store::record::now_secs(),
            )
            .ok()
            .and_then(|seen| seen.first().copied())
            .unwrap_or_else(inklkunn_store::record::now_secs)
    }

    /// The attachments the tip holds and their sizes: one listing, held for the tip. **No file is read.**
    pub(super) fn attachments_at(
        &self,
        wiki: &WikiRecord,
        tip: &Tip,
    ) -> Result<Arc<Listing>, ReadError> {
        let key = (wiki.id.clone(), tip.block_id().to_owned());
        if let Some(held) = self.listings.get(&key) {
            return Ok(held);
        }
        let tree = self
            .storage
            .tree(
                &self.layout.repo_dir(&wiki.id),
                &Point::Block(tip.block_id().to_owned()),
                Some(ATTACHMENTS_DIR),
            )
            .map_err(|e| self.storage_error(wiki, e))?;
        let limit = usize::try_from(self.config.index_max_files).unwrap_or(usize::MAX);
        if tree.entries.len() > limit {
            return Err(ReadError::CouldNotBeReadNow(Cause::IndexBounds(format!(
                "the tip holds more than {limit} files under {ATTACHMENTS_DIR}/"
            ))));
        }
        let listing: Listing = tree
            .entries
            .into_iter()
            .filter(|e| e.kind == "file")
            .map(|e| (e.path, e.size.unwrap_or(0)))
            .collect();
        let listing = Arc::new(listing);
        self.listings.keep(key, Arc::clone(&listing));
        Ok(listing)
    }

    /// What an embed of the attachment `path` is at the view's tip (see the module's account). **No byte is read.**
    pub(super) fn embed_at_tip(
        &self,
        wiki: &WikiRecord,
        tip: &Tip,
        path: &str,
        budget: &RequestBudget,
    ) -> Result<EmbedState, ReadError> {
        if !self.attachments_at(wiki, tip)?.contains_key(path) {
            return Ok(EmbedState::Absent);
        }
        match self.hidden_text_within(wiki, Some(tip.view()), tip.block_id(), path, budget) {
            Ok(Some(mark)) => Ok(EmbedState::Hidden(Box::new(mark))),
            Ok(None) => Ok(EmbedState::Shown),
            Err(ReadError::NotCheckedYet) => Ok(EmbedState::NotChecked),
            Err(e) => Err(e),
        }
    }

    /// What an embed of the attachment `path` is in the version of a page at the block `block_id`: the file only when it is **the one
    /// the version had**, else a note (see the module's account). `tip` is the view's tip, which the file is compared with.
    pub(super) fn embed_at_block(
        &self,
        wiki: &WikiRecord,
        tip: &Tip,
        block_id: &str,
        path: &str,
        budget: &RequestBudget,
    ) -> Result<EmbedState, ReadError> {
        // Was there such a file then? One `stat`, no bytes: only the refusal that says *not found* says there was not.
        let then = Point::Block(block_id.to_owned());
        match self
            .storage
            .stat(&self.layout.repo_dir(&wiki.id), &then, path)
        {
            Ok(_) => {}
            Err(e) if is_not_found(&e, path) => return Ok(EmbedState::Absent),
            Err(StorageError::Refused { .. }) => {
                return Ok(EmbedState::Changed { settled: false });
            }
            Err(e) => return Err(self.storage_error(wiki, e)),
        }
        if !self.attachments_at(wiki, tip)?.contains_key(path) {
            return Ok(EmbedState::Removed);
        }
        let later = self.later_writers_within(wiki, Some(tip.view()), block_id, path, 1, budget)?;
        if !later.settled {
            return Ok(EmbedState::Changed { settled: false });
        }
        if !later.writers.is_empty()
            || later.more
            || !later.untraced.is_empty()
            || later.untraced_at_least
            || later.moves_unfollowed
        {
            // A writer after the block, or one that may have been: not the file the version had. When the index named none and
            // could only not rule one out, it did not decide.
            return Ok(EmbedState::Changed {
                settled: !later.writers.is_empty(),
            });
        }
        // The same file as at the tip: it is shown or hidden as the tip's is.
        self.embed_at_tip(wiki, tip, path, budget)
    }
}

/// Is this the refusal that says the file is not there (any prikk version it admits)? See `text.rs`.
fn is_not_found(e: &StorageError, path: &str) -> bool {
    super::text::is_no_such_path(e, path)
}

#[cfg(test)]
mod tests;
