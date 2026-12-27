//! A page's history, a change, a diff and a permalink (RFC 003 D-4; internal design RD-2; handoff 003 T5).
//!
//! ```text
//! history  ─▶ the view's tip ─▶ the title index (which path is this title) ─▶ the log window (held per tip)
//!          ─▶ the blocks newest first, each one's touches (one `show`, kept by block id) ─▶ the rows
//! change   ─▶ the block in the log window ─▶ one `show`
//! diff     ─▶ the path of the title ─▶ ONE `diff --path <the page's path>` between two blocks
//! at       ─▶ the block in the log window ─▶ one `cat` at the block, rendered against the current titles
//! ```
//!
//! **What prikk gives and what it does not (ledger PK-36).** `log` lists a view's blocks newest first and
//! cannot start from a block; `--limit` may be as large as the history. There is no per-path log and no time
//! in a block. So a page's history is **the view's log, read once per tip and kept (a window of the newest
//! blocks), and each block's `show` (kept by block id for good: a block never changes) filtered to the page's
//! path**. A request inspects at most [`MAX_INSPECTED_PER_REQUEST`] blocks and asks prikk for at most
//! [`MAX_SHOWS_PER_REQUEST`] `show`s it did not already hold; when it stops before the end it returns where to
//! continue, so a long history is read in steps and never in one unbounded request. A rename is followed: the
//! history of a moved page goes on under its old title.
//!
//! **A diff is always the page's own.** [`ReadService::page_diff`] issues exactly one `diff`, always with
//! `--path <the page's path>`: prikk's `diff --path` filters only the output, so a whole-tree diff costs the
//! same replay and says far more than the page needs; none is ever asked for here.
//! Both points must be changes of the view's own history (found in the held log): a block that is in the
//! repository and not in the view is not a reader's to compare, so no `diff` is asked for it.
//!
//! **A permalink renders the page's text at the block, against today's titles.** Rendering a page "as it was"
//! with the title index of that block would cost one `extract` of every block a reader (or a crawler) names,
//! and the derived cache is kept only for the tips a wiki has now. So the text is read at the block (one
//! `cat`), and which of its links lead to pages is decided by the index of the view's tip. The result is held
//! in a small memory cache, never in the derived store.
//!
//! **What a change says about who made it is what its message says**, read with the CT-03 parser: a message
//! that does not parse is shown as a first line and *not recorded* as to people, never guessed.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use inklkunn_markup::path::{path_to_title, title_to_path};
use inklkunn_prikk::{
    Change as PrikkChange, HistoryBlock, PatchMessage, Point, StorageError, Unavailable,
};
use inklkunn_store::{AccountId, DerivedPage, IndexEntry, MovedBlock, WikiId, WikiRecord};

use super::linediff::HunkView;
use super::text::FileAt;
use super::{
    BlockPoint, Cause, Lookup, PageView, Presentation, ReadAt, ReadError, ReadService, Tip,
    TitleIndex,
};
use crate::message::{Actor, Kind as MessageKind, Message, SUMMARY_MAX_CHARS};
use crate::tombstone::{Hidden, Mark};

/// The rows of one history page.
pub const HISTORY_PAGE_ROWS: usize = 20;
/// The most blocks one request inspects, held or not (a bound on CPU).
pub const MAX_INSPECTED_PER_REQUEST: usize = 400;
/// The most `show`s one request makes that were not already held (a bound on prikk calls).
pub const MAX_SHOWS_PER_REQUEST: usize = 24;
/// How many blocks the log is read for at first.
pub(super) const DEFAULT_WINDOW: usize = 200;
/// The most blocks of a view's log the service holds and reads: older changes are not listed.
pub const MAX_WINDOW: usize = 10_000;
/// The most log windows held, over all wikis and views.
const MAX_WINDOWS: usize = 16;
/// The most operations held for blocks together, and the most one block may hold.
const MAX_TOUCH_WEIGHT: usize = 200_000;
const MAX_TOUCHES_PER_BLOCK: usize = 20_000;
/// The most permalink pages held in memory.
const MAX_AT_PAGES: usize = 32;
/// The most operations a change page lists.
pub const MAX_DID: usize = 200;
/// The most lines of a diff that are returned; the rest is counted and not sent.
pub const MAX_DIFF_LINES: usize = 4_000;

// ------------------------------------------------------------------------------------ who and what

/// Who a change's record names. The words for them are the surface's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    /// A person, by the display name they had at the time. Plain text: a surface escapes it.
    Person {
        /// The account's stable id: **who** the person is. Two accounts may have one name, and no surface shows the id.
        id: AccountId,
        /// The name.
        name: String,
    },
    /// An anonymous contributor, by temporary pseudonym.
    Anonymous {
        /// The pseudonym (`~` and letters or digits).
        token: String,
    },
    /// The wiki service itself.
    Service,
    /// Hidden by moderation (RFC 006 D-8): the person is named nowhere. The change's [`ChangeInfo::hidden`] says by which
    /// category, rung and date.
    Hidden,
    /// **A deleted account** (RFC 013 D-5, D-9): its id stays in the history and its name is nowhere. A surface says *former
    /// member* with the end of the id: a status, never a name, and no link to a profile.
    Former {
        /// The account's stable id.
        id: AccountId,
        /// The tag of its deletion's mark (RM-N5): what a surface says, never made again from the id.
        tag: String,
    },
}

impl Who {
    /// Is `other` the same person? **By account id, never by name** (RFC 013, *Recorded for maintenance*; RM-T0 (f)): two
    /// accounts may share a display name. A pseudonym is its own person, and the service is one.
    #[must_use]
    pub fn is_same_person(&self, other: &Who) -> bool {
        match (self, other) {
            (
                Who::Person { id, .. } | Who::Former { id, .. },
                Who::Person { id: other, .. } | Who::Former { id: other, .. },
            ) => id == other,
            _ => self == other,
        }
    }
}

/// What a message records the change as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    /// An accepted proposal.
    Proposal,
    /// An accepted undo.
    Rollback,
    /// An import.
    Import,
    /// Something the wiki service did itself.
    System,
}

/// One part of what a source said of a revision, as a surface may show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said<T> {
    /// The source said it.
    Given(T),
    /// The source said nothing of it.
    NotGiven,
    /// The source hid it before the bundle was made: **said as the source's**, never as moderation's.
    HiddenAtSource,
    /// Moderation of this wiki hides it now (RFC 006 D-8), or a permanent removal took it out (RFC 013 D-5): nothing of it
    /// is shown.
    HiddenHere,
    /// **The operator of this wiki removed the author's name for good** (RFC 013 D-9): of an imported author only, and no
    /// number or word stands in for the name.
    NameRemoved,
}

/// The author the source names: a name as text, and a kind. **Never an account of this service**: nothing links it to one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceName {
    /// The name, as the source gave it (one line, bounded).
    pub name: String,
    /// The kind the source gave.
    pub kind: inklkunn_signer::message::SourceAuthorKind,
}

/// What the source said of one revision an import replayed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedRevision {
    /// The source's id of the revision.
    pub rev: String,
    /// When the source says it was made, in Unix seconds (UTC): **the source's date**, never the day of the import.
    pub at: i64,
    /// Who wrote it, at the source.
    pub author: Said<SourceName>,
    /// The summary, at the source.
    pub summary: Said<String>,
    /// Flagged minor at the source.
    pub minor: bool,
    /// Flagged automated at the source.
    pub automated: bool,
}

/// What an import of a bundle says of a change it made (RFC 007 D-3): the bundle's notice, and, for a replayed revision, what the
/// source said of that revision. **Data about where the text came from, never who signed**: nothing in it is an account of this service
/// and a surface never links it to one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    /// The notice of the bundle (the source's name and address as text, the day, the checksums, whose word the licence is).
    pub notice: inklkunn_signer::message::ImportNotice,
    /// What the source said of the revision, for a change that replays one (the first change and the change at the end have none).
    pub revision: Option<ImportedRevision>,
}

impl Imported {
    /// This with what moderation hides of the change taken out (RFC 006 D-8): a hidden author or summary is [`Said::HiddenHere`], and
    /// nothing of what it said remains.
    #[must_use]
    pub fn without(mut self, hidden: &Hidden) -> Imported {
        if let Some(r) = &mut self.revision {
            if hidden.author().is_some() {
                r.author = Said::HiddenHere;
            }
            if hidden.summary().is_some() {
                r.summary = Said::HiddenHere;
            }
        }
        self
    }
}

/// What a change's message says about the people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Provenance {
    /// A message in the form the service writes (CT-03).
    Recorded {
        /// What the change is.
        kind: ChangeKind,
        /// Who proposed it.
        proposed_by: Who,
        /// Who accepted it.
        accepted_by: Who,
        /// What the import of a bundle says of it, when it is one.
        imported: Option<Box<Imported>>,
    },
    /// A message that is not in that form: the change was sealed by someone else, or before the contract. It
    /// names nobody, and nobody is assumed.
    NotRecorded,
}

/// One change of a view's history: a block, as the log and its message describe it. There is no time here:
/// prikk's log carries none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeInfo {
    /// The block's id (64 hex). Its address in the change and permalink pages; never shown as text.
    pub block_id: String,
    /// The view's RefState after this block: what a cache is keyed by.
    pub state_id: String,
    /// The block's number in its view's history (1 for the first).
    pub number: u64,
    /// The block before this one, when the log window holds it and this is not the first.
    pub parent: Option<String>,
    /// The first block of the view.
    pub first: bool,
    /// prikk says this block undoes earlier ones.
    pub undoes: bool,
    /// The summary line: the message's first line, one line, at most 120 characters. Untrusted text.
    pub summary: String,
    /// What the message says about the people.
    pub provenance: Provenance,
    /// The proposal the message names (its `Proposal:` trailer), for a proposal or a rollback in the service's
    /// form: the id as a text, never checked against the wiki's records here.
    pub proposal: Option<String>,
    /// What moderation hides of this change **now** (RFC 006 D-8; INV-13): its summary and its author are already replaced in
    /// this record (the summary is empty and the people are [`Who::Hidden`]), and `content` says that the page's text at this
    /// change is not shown by any surface. Never carries a name.
    pub hidden: Hidden,
}

impl ChangeInfo {
    /// This change with what moderation hides of it taken out: the summary, and the people when the author is hidden (the
    /// accepter too when the same person, so that a hidden author is not named by the other half of the message).
    #[must_use]
    pub fn with_hidden(mut self, hidden: Hidden) -> ChangeInfo {
        if hidden.summary().is_some() {
            self.summary.clear();
        }
        if let Provenance::Recorded {
            proposed_by,
            accepted_by,
            imported,
            ..
        } = &mut self.provenance
        {
            if hidden.author().is_some() {
                if accepted_by.is_same_person(proposed_by) {
                    *accepted_by = Who::Hidden;
                }
                *proposed_by = Who::Hidden;
            }
            // What the source said of the revision is hidden as the change's own author and summary are.
            *imported = imported.take().map(|i| Box::new((*i).without(&hidden)));
        }
        self.hidden = hidden;
        self
    }
}

/// What a change did to the page the history is of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageEvent {
    /// The page was created.
    Created,
    /// The page was edited.
    Edited,
    /// The page was removed.
    Deleted,
    /// The page was moved here from another title.
    MovedFrom {
        /// The title it had.
        title: String,
    },
    /// The page was moved to another title.
    MovedTo {
        /// The title it has.
        title: String,
    },
    /// The change is too large to list what it did, so it is not known whether it touched this page.
    NotInspected,
}

/// One row of a page's history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRow {
    /// The change.
    pub change: ChangeInfo,
    /// The page's path after the change: it differs from the history's own for a change before a move.
    pub path: String,
    /// What it did to the page, oldest first.
    pub events: Vec<PageEvent>,
}

/// A page's history, one step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageHistory {
    /// The page's title.
    pub title: String,
    /// The page's path (a storage path).
    pub path: String,
    /// The tip the history was read at.
    pub tip: Tip,
    /// Changes that touched the page, newest first.
    pub rows: Vec<HistoryRow>,
    /// Where to continue: pass as `after`. `None` when the history is read to its end.
    pub older: Option<u64>,
    /// The log is longer than [`MAX_WINDOW`] blocks, so the oldest changes are not listed.
    pub beyond_window: bool,
}

/// What a history request came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryOutcome {
    /// The page's history (empty when no change touched it among the blocks read).
    Page(Box<PageHistory>),
    /// Several pages match the title and none is nearer.
    Ambiguous {
        /// Every candidate.
        candidates: Vec<IndexEntry>,
    },
}

/// What a change did, to what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    /// A page, by title.
    Page {
        /// Its title.
        title: String,
    },
    /// Any other file (an attachment, the manifest): not named.
    File,
    /// **A file (or a sidecar) that moderation hides in this change** (RFC 011 D-6; the 0.6.0 build's N-4): it is *a file (hidden)* to
    /// everyone and **its name is the moderate rung's alone**, as in the moderation log (M-3). `rel` is the file's path below
    /// `attachments/`, its sidecar's suffix removed, so that a file and its note are one entry. **Only the surface that has asked whether
    /// the reader may moderate writes it** (the change view); the API and every other surface say *a file*, never `rel`.
    HiddenFile {
        /// The file's path below `attachments/`.
        rel: String,
    },
}

/// One thing a change did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Did {
    /// Added.
    Added(Subject),
    /// Edited.
    Edited(Subject),
    /// Removed.
    Removed(Subject),
    /// Moved.
    Moved {
        /// From what.
        from: Subject,
        /// To what.
        to: Subject,
    },
}

/// A change page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeDetail {
    /// The change.
    pub info: ChangeInfo,
    /// What it did, at most [`MAX_DID`], without repeats.
    pub did: Vec<Did>,
    /// How many more it did than are listed.
    pub omitted: usize,
    /// The change is too large for prikk to describe within the bound the service keeps.
    pub too_large: bool,
    /// **The change does nothing since a permanent removal rebuilt the history** (RFC 013 D-4), and when that was. `None`
    /// for every other change.
    pub no_effect_since: Option<i64>,
}

/// What a change request came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeOutcome {
    /// The change.
    Found(Box<ChangeDetail>),
    /// The view's history has no such block.
    NoSuchChange,
}

/// How the page differs between two points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffStatus {
    /// The page is the same at both points.
    Unchanged,
    /// The page exists at the second point only.
    Added,
    /// The page exists at the first point only.
    Removed,
    /// The page differs.
    Modified,
    /// A status this service does not describe; the lines, if any, are still shown.
    Other,
}

/// A page's diff between two blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageDiff {
    /// The page's title.
    pub title: String,
    /// The page's path.
    pub path: String,
    /// The first block.
    pub from: String,
    /// The second block.
    pub to: String,
    /// The first block's number in the view's history.
    pub from_number: u64,
    /// The second block's number, likewise.
    pub to_number: u64,
    /// How the page differs.
    pub status: DiffStatus,
    /// The hunks prikk gave, as lines with inklkunn's word marks, at most [`MAX_DIFF_LINES`] lines.
    pub hunks: Vec<HunkView>,
    /// Lines added, over all hunks prikk gave.
    pub added: u64,
    /// Lines removed.
    pub removed: u64,
    /// More lines were given than are returned.
    pub truncated: bool,
    /// prikk gave no lines for a page that differs: it is not text, or prikk could not diff it.
    pub no_lines: bool,
}

/// A diff of which a side is hidden (RFC 006 D-8): the page, the two changes, and which side says *hidden*.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HiddenDiff {
    /// The page's title.
    pub title: String,
    /// The first block.
    pub from: String,
    /// The second block.
    pub to: String,
    /// The first block's number in the view's history.
    pub from_number: u64,
    /// The second block's number.
    pub to_number: u64,
    /// The hiding of the first side's content, when it is hidden.
    pub from_hidden: Option<Mark>,
    /// The hiding of the second side's content, when it is hidden.
    pub to_hidden: Option<Mark>,
}

/// What a diff request came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffOutcome {
    /// The diff.
    Found(Box<PageDiff>),
    /// The text of one side, or both, is hidden by moderation, so the difference is shown by nobody (a difference with a
    /// hidden side would give the hidden text back, line by line).
    Hidden(Box<HiddenDiff>),
    /// One of the blocks is not one of this wiki's.
    NoSuchChange,
    /// Several pages match the title and none is nearer.
    Ambiguous {
        /// Every candidate.
        candidates: Vec<IndexEntry>,
    },
}

/// What a permalink request came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AtOutcome {
    /// The page as the block had it.
    Found {
        /// The page, read at the block.
        view: Box<PageView>,
        /// The change the page is shown after.
        change: Box<ChangeInfo>,
    },
    /// The page did not exist after that change.
    PageMissing {
        /// The title asked for.
        title: String,
        /// The change.
        change: Box<ChangeInfo>,
    },
    /// The page's text at this change is hidden by moderation (the change that wrote it has its content hidden: this one, or an
    /// earlier one that this change left the page as), and no surface shows the text.
    Hidden {
        /// The title asked for.
        title: String,
        /// The change asked for, with its own tombstone (it may have none: the text is a later change's to read).
        change: Box<ChangeInfo>,
        /// The hiding of the text: of the change that last wrote the page at this change, which is the one named when it is not this one.
        text: Box<Mark>,
    },
    /// The view's history has no such block.
    NoSuchChange,
    /// Several pages match the title and none is nearer.
    Ambiguous {
        /// Every candidate.
        candidates: Vec<IndexEntry>,
    },
}

// ------------------------------------------------------------------------------------ what is held

/// A view's log, as far as it was read.
#[derive(Debug)]
pub(super) struct Window {
    wiki: WikiId,
    view: String,
    /// The state id of the newest block read.
    head_state: String,
    blocks: Vec<ChangeInfo>,
    /// For each block of `blocks`: its effect on the files is not what a patch's operations list says (a merge, a repair, an
    /// import or a rollback block of prikk's own), so a text that passes through it cannot be attributed.
    opaque: Vec<bool>,
    /// The whole log is here (the read came back short).
    complete: bool,
}

impl Window {
    /// The blocks of the log, newest first.
    pub(super) fn infos(&self) -> &[ChangeInfo] {
        &self.blocks
    }

    /// Does the block at this place of the log have an effect that its operations do not list?
    pub(super) fn is_opaque(&self, at: usize) -> bool {
        self.opaque.get(at).copied().unwrap_or(true)
    }

    /// The log is read to its first block.
    pub(super) fn is_complete(&self) -> bool {
        self.complete
    }
}

/// What one operation of a block did to one path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TouchKind {
    Create,
    Edit,
    Delete,
    Rename {
        from: String,
    },
    /// An operation that leaves the bytes of the file as they were (a change of mode).
    Other,
    /// An operation whose path prikk could not resolve, or of a kind this reading does not know: it names no path (or names
    /// one that may not be the only one), and it **may have written any**. The writes index counts the block among those that
    /// may have written every path.
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Touch {
    pub(super) kind: TouchKind,
    /// The path touched (the new path of a rename); empty for an operation whose path could not be resolved.
    pub(super) path: String,
    /// Which patch of the block the operation is in, from 0: an operation that is addressed by the node it works on (an edit)
    /// names the path the node has **at the end of its patch**.
    pub(super) patch: usize,
}

/// The paths a block wrote, or that it is too large to say, or that some operation of it names none.
pub(super) enum TouchesOf {
    /// Every path the block created, edited, renamed to or otherwise wrote (not the ones it deleted), once.
    Paths(Vec<String>),
    /// The paths the block wrote **that could be read**, and it has an operation whose path prikk could not resolve (or of a kind
    /// this reading does not know): that operation **may have written any path**, so the list is not the whole of what the block
    /// wrote (correction L-2). What compares a change with a tip's files cannot settle such a block.
    Unresolved(Vec<String>),
    /// Too large to list within the bounds.
    TooLarge,
}

/// What is known of a block's operations.
#[derive(Debug, Clone)]
pub(super) enum Touches {
    Known(Arc<Vec<Touch>>),
    /// Too large to list within the bounds.
    TooLarge,
}

#[derive(Debug, Default)]
struct TouchCache {
    map: HashMap<String, Touches>,
    order: VecDeque<String>,
    weight: usize,
}

impl TouchCache {
    fn get(&self, block: &str) -> Option<Touches> {
        self.map.get(block).cloned()
    }

    fn put(&mut self, block: &str, touches: Touches) {
        if self.map.contains_key(block) {
            return;
        }
        let cost = match &touches {
            Touches::Known(list) => list.len() + 1,
            Touches::TooLarge => 1,
        };
        self.weight += cost;
        self.order.push_back(block.to_owned());
        self.map.insert(block.to_owned(), touches);
        while self.weight > MAX_TOUCH_WEIGHT {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(Touches::Known(list)) = self.map.remove(&oldest) {
                self.weight = self.weight.saturating_sub(list.len() + 1);
            } else {
                self.weight = self.weight.saturating_sub(1);
            }
        }
    }
}

/// What the read service holds for T5, all bounded and none authoritative (ENF-5): rebuilt from prikk.
#[derive(Debug, Default)]
pub(super) struct State {
    windows: Mutex<Vec<Arc<Window>>>,
    touches: Mutex<TouchCache>,
    at_pages: Mutex<VecDeque<(String, DerivedPage)>>,
}

impl State {
    /// Forget the logs of a wiki (a write path calls it after it seals).
    pub(super) fn forget(&self, wiki: &WikiId) {
        self.windows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|w| w.wiki != *wiki);
    }

    /// Whether a log window **held now** for this wiki's view records an import (an answer from memory: nothing is read, no call of
    /// prikk's is made, and a window that is not held says no). What the background step looks at for a view other than the default one.
    pub(super) fn held_window_records_import(&self, wiki: &WikiId, view: &str) -> bool {
        self.windows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|w| w.wiki == *wiki && w.view == view)
            .any(|w| {
                w.blocks.iter().any(|change| {
                    matches!(
                        change.provenance,
                        Provenance::Recorded {
                            imported: Some(_),
                            ..
                        }
                    )
                })
            })
    }
}

// ------------------------------------------------------------------------------------ reading blocks

/// Is `id` a block id as prikk prints it: 64 lower-case hex characters?
fn is_block_id(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// One line of at most [`SUMMARY_MAX_CHARS`] characters from untrusted message text.
fn one_line(text: &str) -> String {
    let first = text.lines().next().unwrap_or("");
    let cleaned: String = first
        .chars()
        .map(|c| {
            if inklkunn_store::record::is_line_or_control(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.chars().count() <= SUMMARY_MAX_CHARS {
        return trimmed.to_owned();
    }
    let mut cut: String = trimmed.chars().take(SUMMARY_MAX_CHARS - 1).collect();
    cut.push('…');
    cut
}

fn who(actor: &Actor, tag: &dyn Fn(&AccountId) -> String) -> Who {
    match actor {
        Actor::Account { id, name } => Who::Person {
            id: id.clone(),
            name: name.as_str().to_owned(),
        },
        Actor::Anonymous(p) => Who::Anonymous {
            token: p.as_str().to_owned(),
        },
        Actor::System(_) => Who::Service,
        Actor::Removed => Who::Hidden,
        Actor::Deleted(id) => Who::Former {
            id: id.clone(),
            tag: tag(id),
        },
    }
}

/// Are the two actors of a message the same person? The one answer for pages, lists and exports of *is the acceptance
/// hidden with the author* (RM-T0 (f)): by account id, never by name.
pub(crate) fn same_person(a: &Actor, b: &Actor) -> bool {
    let none = |_: &AccountId| String::new();
    who(a, &none).is_same_person(&who(b, &none))
}

/// The reserved path of a rebuilt change that has nothing left to write (RFC 013 D-4).
fn is_reserved(path: &str) -> bool {
    path == inklkunn_signer::NO_EFFECT_PATH
}

/// Is every operation of the change on the reserved path? Such a change keeps its place in the history and does nothing.
pub(super) fn only_no_effect(change: &PrikkChange) -> bool {
    let mut operations = change.patches.iter().flat_map(|p| &p.operations).peekable();
    operations.peek().is_some()
        && operations.all(|op| {
            !op.paths.is_empty()
                && op
                    .paths
                    .iter()
                    .all(|p| p.path.as_deref().is_some_and(is_reserved))
        })
}

fn provenance(message: &Message, tag: &dyn Fn(&AccountId) -> String) -> Provenance {
    Provenance::Recorded {
        kind: match message.kind() {
            MessageKind::Proposal => ChangeKind::Proposal,
            MessageKind::Rollback => ChangeKind::Rollback,
            MessageKind::Import => ChangeKind::Import,
            MessageKind::System => ChangeKind::System,
        },
        proposed_by: who(message.proposed_by(), tag),
        accepted_by: who(message.accepted_by(), tag),
        imported: imported_of(message).map(Box::new),
    }
}

/// What the message says of the bundle it was imported from, if it was imported from one.
pub(super) fn imported_of(message: &Message) -> Option<Imported> {
    message.notice().map(|notice| Imported {
        notice: notice.clone(),
        revision: message.source().map(|s| ImportedRevision {
            rev: s.rev().to_owned(),
            at: s.at(),
            author: match s.author() {
                Some(a) => a.name().map_or(Said::NameRemoved, |name| {
                    Said::Given(SourceName {
                        name: name.to_owned(),
                        kind: a.kind(),
                    })
                }),
                None if s.author_hidden() => Said::HiddenAtSource,
                None if message.removed().author => Said::HiddenHere,
                None => Said::NotGiven,
            },
            summary: match s.summary() {
                Some(text) => Said::Given(text.to_owned()),
                None if s.summary_hidden() => Said::HiddenAtSource,
                None if message.removed().summary => Said::HiddenHere,
                None => Said::NotGiven,
            },
            minor: s.is_minor(),
            automated: s.is_automated(),
        }),
    })
}

/// The summary, the people and the proposal of a block: from the first of its patch messages that is in CT-03
/// form, else the first line of the first message with the people *not recorded* and no proposal.
fn read_messages(
    messages: &[PatchMessage],
    tag: &dyn Fn(&AccountId) -> String,
) -> (String, Provenance, Option<String>) {
    for pm in messages {
        if let Ok(message) = Message::parse(&pm.message) {
            return (
                message.summary().as_str().to_owned(),
                provenance(&message, tag),
                message.proposal_id().map(|p| p.as_str().to_owned()),
            );
        }
    }
    let first = messages.first().map(|m| one_line(&m.message));
    (first.unwrap_or_default(), Provenance::NotRecorded, None)
}

/// The changes of a log, newest first, each read once: the raw log (with every message whole) is not kept, only
/// what the pages show, so a held window is small however long the messages are.
fn infos_of(blocks: &[HistoryBlock], tag: &dyn Fn(&AccountId) -> String) -> Vec<ChangeInfo> {
    blocks
        .iter()
        .enumerate()
        .map(|(at, block)| {
            let (summary, provenance, proposal) = read_messages(&block.patch_messages, tag);
            let first = block.kind == "Root" || block.previous_ref_state_id.is_none();
            ChangeInfo {
                block_id: block.block_id.clone(),
                state_id: block.ref_state_id.clone(),
                number: block.update_seq,
                parent: if first {
                    None
                } else {
                    blocks.get(at + 1).map(|b| b.block_id.clone())
                },
                first,
                undoes: block.rollback_block,
                summary,
                provenance,
                proposal,
                hidden: Hidden::none(),
            }
        })
        .collect()
}

/// What a block's operations did, in order, with the paths they name. An operation whose path prikk could not
/// resolve names no path and is left out.
fn classify(change: &PrikkChange) -> Vec<Touch> {
    let mut out = Vec::new();
    for (patch, one) in change.patches.iter().enumerate() {
        for op in &one.operations {
            // The reserved path is no page and no file: no surface lists it (RFC 013 D-4). **Only an operation that names no other
            // path is left out** (RM-F7), as `only_no_effect` reads it: one that moves a page to it, or names an unresolved path
            // beside it, may have written something else and is kept.
            if !op.paths.is_empty()
                && op
                    .paths
                    .iter()
                    .all(|p| p.path.as_deref().is_some_and(is_reserved))
            {
                continue;
            }
            let path = |i: usize| op.paths.get(i).and_then(|p| p.path.clone());
            // An operation whose path (or paths) could not be resolved, or of a kind not known, is **kept** as one that may
            // have written anything, never dropped (handoff G-T4, correction J-1: what cannot be settled is not settled in the
            // text's favour).
            let unreadable = |p: Option<String>| (TouchKind::Unreadable, p.unwrap_or_default());
            let (kind, path) = match op.kind.as_str() {
                "create-file" | "create-symlink" => {
                    path(0).map_or_else(|| unreadable(None), |p| (TouchKind::Create, p))
                }
                "edit-text" | "replace-binary" => {
                    path(0).map_or_else(|| unreadable(None), |p| (TouchKind::Edit, p))
                }
                "delete-node" => {
                    path(0).map_or_else(|| unreadable(None), |p| (TouchKind::Delete, p))
                }
                "rename-path" => match (path(0), path(1)) {
                    (Some(from), Some(to)) => (TouchKind::Rename { from }, to),
                    (a, b) => unreadable(a.or(b)),
                },
                // A change of mode leaves the bytes as they were; an unresolved one has nothing to say of any path.
                "change-perm" => match path(0) {
                    Some(p) => (TouchKind::Other, p),
                    None => continue,
                },
                _ => unreadable(path(0)),
            };
            out.push(Touch { kind, path, patch });
        }
    }
    out
}

/// What the block did to the page now at `tracked`, oldest first, and the path the page had before the block
/// (the same unless the block moved it). Operations are read backwards, so a block that edits and then moves
/// a page is read the way the repository applied it.
fn events_for(touches: &[Touch], tracked: &mut String) -> Vec<PageEvent> {
    let mut events = Vec::new();
    for touch in touches.iter().rev() {
        match &touch.kind {
            TouchKind::Rename { from } if touch.path == *tracked => {
                events.push(match path_to_title(from) {
                    Some(title) => PageEvent::MovedFrom { title },
                    None => PageEvent::Created,
                });
                from.clone_into(tracked);
            }
            TouchKind::Rename { from } if from == tracked => {
                if let Some(title) = path_to_title(&touch.path) {
                    events.push(PageEvent::MovedTo { title });
                }
            }
            TouchKind::Create if touch.path == *tracked => events.push(PageEvent::Created),
            TouchKind::Edit if touch.path == *tracked => events.push(PageEvent::Edited),
            TouchKind::Delete if touch.path == *tracked => events.push(PageEvent::Deleted),
            _ => {}
        }
    }
    events.reverse();
    events.dedup();
    events
}

/// What a path is, as a change lists it: a page by its title; a file **that moderation hides in this change** as
/// [`Subject::HiddenFile`]; any other file as [`Subject::File`], not named. `hidden` answers for a path of the change.
fn subject(path: &str, hidden: &dyn Fn(&str) -> bool) -> Subject {
    if let Some(title) = path_to_title(path) {
        return Subject::Page { title };
    }
    match super::attachment::attachment_rel(path) {
        Some(rel) if hidden(path) => Subject::HiddenFile {
            rel: rel
                .strip_suffix(super::attachment::SIDECAR_SUFFIX)
                .unwrap_or(rel)
                .to_owned(),
        },
        _ => Subject::File,
    }
}

fn did_of(touches: &[Touch], hidden: &dyn Fn(&str) -> bool) -> Vec<Did> {
    let mut out: Vec<Did> = Vec::new();
    for touch in touches {
        let did = match &touch.kind {
            TouchKind::Create => Did::Added(subject(&touch.path, hidden)),
            TouchKind::Edit => Did::Edited(subject(&touch.path, hidden)),
            TouchKind::Delete => Did::Removed(subject(&touch.path, hidden)),
            TouchKind::Rename { from } => Did::Moved {
                from: subject(from, hidden),
                to: subject(&touch.path, hidden),
            },
            TouchKind::Other | TouchKind::Unreadable => continue,
        };
        if !out.contains(&did) {
            out.push(did);
        }
    }
    out
}

/// Where a title leads, for a surface that is about the page itself and does not follow redirects away from it.
enum Target {
    Page { path: String, title: String },
    Ambiguous(Vec<IndexEntry>),
}

fn resolve(index: &TitleIndex, title: &str) -> Result<Target, ReadError> {
    let fallback = || {
        title_to_path(title)
            .map(|path| Target::Page {
                path,
                title: title.trim().to_owned(),
            })
            .map_err(ReadError::InvalidTitle)
    };
    match index.lookup(title) {
        Lookup::Found(found) => Ok(Target::Page {
            path: found.entry.path,
            title: found.entry.title,
        }),
        Lookup::BrokenRedirect { from, .. } => Ok(Target::Page {
            path: from.path,
            title: from.title,
        }),
        Lookup::Ambiguous { candidates } => Ok(Target::Ambiguous(candidates)),
        // A page that was removed, or never made: its history may still exist.
        Lookup::Missing => fallback(),
    }
}

/// What one page's diff came to, from the report prikk gave for it (one definition for a page's diff between two
/// changes and between two views).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DiffShape {
    pub(super) status: DiffStatus,
    pub(super) hunks: Vec<HunkView>,
    pub(super) added: u64,
    pub(super) removed: u64,
    pub(super) truncated: bool,
    pub(super) no_lines: bool,
}

/// The status prikk gave a changed path (`None`: the path is not among the changed ones).
pub(super) fn status_of(word: Option<&str>) -> DiffStatus {
    match word {
        None => DiffStatus::Unchanged,
        Some("added") => DiffStatus::Added,
        Some("removed") => DiffStatus::Removed,
        Some("modified") => DiffStatus::Modified,
        Some(_) => DiffStatus::Other,
    }
}

/// The shape of the diff of the page at `path`: its status, its hunks as lines with word marks (at most
/// [`MAX_DIFF_LINES`] lines; the rest is counted and not kept), and whether prikk gave no lines for a page that
/// differs.
pub(super) fn shape_diff(diff: &inklkunn_prikk::Diff, path: &str) -> DiffShape {
    let entry = diff.entries.iter().find(|e| e.path == path);
    let status = status_of(entry.map(|e| e.status.as_str()));
    let (mut hunks, mut added, mut removed, mut lines) = (Vec::new(), 0_u64, 0_u64, 0_usize);
    let mut truncated = false;
    let given = entry.map_or(&[][..], |e| e.hunks.as_slice());
    for raw in given {
        let view = HunkView::of(raw);
        if let HunkView::Lines(h) = &view {
            added += h.added();
            removed += h.removed();
            lines += h.lines.len();
        }
        if truncated || lines > MAX_DIFF_LINES {
            truncated = true;
        } else {
            hunks.push(view);
        }
    }
    let no_lines = (given.is_empty() && status != DiffStatus::Unchanged)
        || diff.unsupported_paths.iter().any(|p| p == path);
    DiffShape {
        status,
        hunks,
        added,
        removed,
        truncated,
        no_lines,
    }
}

// ------------------------------------------------------------------------------------ the service

/// Whether a window read for a request is kept for the next ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hold {
    /// Kept: the logs a request reads again and again (a view's own).
    Keep,
    /// **Not kept**: the log of a view that was asked only because a block was looked for in it (the fallback of a block that the
    /// default view's log does not hold, P-2). Sixteen such logs would put out the windows the server serves from. A window that is
    /// held already still answers.
    Once,
}

impl ReadService {
    /// The log of `tip`'s view, at least `need` blocks of it when it has them (and no more than
    /// [`MAX_WINDOW`]): the one held for this tip, else one `log` read and held.
    pub(super) fn window_for(
        &self,
        wiki: &WikiRecord,
        tip: &Tip,
        need: usize,
    ) -> Result<Arc<Window>, ReadError> {
        self.window_held(wiki, tip, need, Hold::Keep)
    }

    /// [`ReadService::window_for`], keeping a window it had to read only when `hold` says so.
    pub(super) fn window_held(
        &self,
        wiki: &WikiRecord,
        tip: &Tip,
        need: usize,
        hold: Hold,
    ) -> Result<Arc<Window>, ReadError> {
        let need = need.clamp(1, MAX_WINDOW);
        {
            let held = self
                .history
                .windows
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(w) = held.iter().find(|w| {
                w.wiki == wiki.id
                    && w.view == tip.view()
                    && w.head_state == tip.state_id()
                    && (w.complete || w.blocks.len() >= need)
            }) {
                return Ok(Arc::clone(w));
            }
        }
        let limit = need.clamp(DEFAULT_WINDOW, MAX_WINDOW);
        let log = self
            .storage
            .history(
                &self.layout.repo_dir(&wiki.id),
                &Point::View(tip.view().to_owned()),
                Some(limit as u64),
            )
            .map_err(|e| self.storage_error(wiki, e))?;
        let window = Arc::new(Window {
            wiki: wiki.id.clone(),
            view: tip.view().to_owned(),
            head_state: log
                .blocks
                .first()
                .map(|b| b.ref_state_id.clone())
                .unwrap_or_default(),
            complete: log.blocks.len() < limit,
            opaque: log
                .blocks
                .iter()
                .map(|b| !matches!(b.kind.as_str(), "Root" | "Normal") || b.rollback_block)
                .collect(),
            blocks: {
                // A deleted account's tag that cannot be read fails the read (RM-O6); nothing is held with one made from an id.
                let failure = std::cell::RefCell::new(None);
                let infos = infos_of(&log.blocks, &|id| self.former_tag_noting(id, &failure));
                if let Some(e) = failure.into_inner() {
                    return Err(e);
                }
                infos
            },
        });
        if hold == Hold::Once {
            return Ok(window);
        }
        let mut held = self
            .history
            .windows
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        held.retain(|w| !(w.wiki == wiki.id && w.view == tip.view()));
        held.push(Arc::clone(&window));
        let excess = held.len().saturating_sub(MAX_WINDOWS);
        held.drain(..excess);
        Ok(window)
    }

    /// The window that holds `block_id`, and where, growing the read (at most [`MAX_WINDOW`] blocks) until it
    /// is found or the log ends. `None` when the view's history has no such block.
    pub(super) fn find_block(
        &self,
        wiki: &WikiRecord,
        tip: &Tip,
        block_id: &str,
    ) -> Result<Option<(Arc<Window>, usize)>, ReadError> {
        let mut need = DEFAULT_WINDOW;
        loop {
            let window = self.window_for(wiki, tip, need)?;
            if let Some(at) = window.blocks.iter().position(|b| b.block_id == block_id) {
                return Ok(Some((window, at)));
            }
            if window.complete || window.blocks.len() >= MAX_WINDOW {
                return Ok(None);
            }
            need = window.blocks.len().saturating_mul(4);
        }
    }

    /// What a block did, from the held record or one `show`. The flag says a `show` was made.
    pub(super) fn touches_of(
        &self,
        wiki: &WikiRecord,
        block_id: &str,
    ) -> Result<(Touches, bool), ReadError> {
        if let Some(held) = self
            .history
            .touches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(block_id)
        {
            return Ok((held, false));
        }
        let touches = match self
            .storage
            .change(&self.layout.repo_dir(&wiki.id), block_id)
        {
            Ok(change) => {
                let list = classify(&change);
                if list.len() > MAX_TOUCHES_PER_BLOCK {
                    Touches::TooLarge
                } else {
                    Touches::Known(Arc::new(list))
                }
            }
            // The report would not fit the bound the driver keeps: this block is too large to list, now and
            // always (a block never changes).
            Err(StorageError::Unavailable {
                reason: Unavailable::OutputExceeded,
                ..
            }) => Touches::TooLarge,
            Err(e) => return Err(self.storage_error(wiki, e)),
        };
        self.history
            .touches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .put(block_id, touches.clone());
        Ok((touches, true))
    }

    /// The paths a block created, in the order its operations say them, from the held record or one `show`. `None`
    /// when the block is too large to list what it did. What *Why is this here?* lists the sources a change attached
    /// from (the same record the history page reads, so a block inspected for a page's history costs no second `show`).
    pub(super) fn created_paths(
        &self,
        wiki: &WikiRecord,
        block_id: &str,
    ) -> Result<Option<Vec<String>>, ReadError> {
        if !is_block_id(block_id) {
            return Ok(Some(Vec::new()));
        }
        Ok(match self.touches_of(wiki, block_id)?.0 {
            Touches::Known(list) => Some(
                list.iter()
                    .filter(|t| t.kind == TouchKind::Create)
                    .map(|t| t.path.clone())
                    .collect(),
            ),
            Touches::TooLarge => None,
        })
    }

    /// The change with what moderation hides of it taken out (RFC 006 D-8). **Every change a surface is given passes here**:
    /// the held log keeps the change as the history says it, and what is hidden is asked at each request, so a hide and an
    /// unhide are in force at once.
    pub(super) fn masked(
        &self,
        wiki: &WikiRecord,
        info: ChangeInfo,
    ) -> Result<ChangeInfo, ReadError> {
        let hidden = self.hidden_block(&wiki.id, &info.block_id, info.proposal.as_deref())?;
        let hidden = self.with_quoted_summary(wiki, &info.summary, hidden)?;
        Ok(info.with_hidden(hidden))
    }

    /// What moderation records of `info`'s change, **when the change wrote a file under `attachments/`** (a hide of one file is one of
    /// its records); `None` for a change that wrote none, and for a service with no record of moderation.
    fn file_records_of(
        &self,
        wiki: &WikiRecord,
        info: &ChangeInfo,
        touches: &[Touch],
    ) -> Result<Option<crate::tombstone::ChangeRecords>, ReadError> {
        let in_files = |path: &str| super::attachment::attachment_rel(path).is_some();
        let wrote_file = touches.iter().any(|t| {
            in_files(&t.path) || matches!(&t.kind, TouchKind::Rename { from } if in_files(from))
        });
        let (Some(tombstones), true) = (&self.tombstones, wrote_file) else {
            return Ok(None);
        };
        tombstones
            .change_records(&wiki.id, &info.block_id, info.proposal.as_deref())
            .map(Some)
            .map_err(|e| self.tombstone_failed(e))
    }

    /// The paths the change wrote: what the check of a tip's content compares (RFC 006 D-8).
    pub(super) fn written_paths(
        &self,
        wiki: &WikiRecord,
        block_id: &str,
    ) -> Result<TouchesOf, ReadError> {
        if !is_block_id(block_id) {
            return Ok(TouchesOf::Paths(Vec::new()));
        }
        Ok(match self.touches_of(wiki, block_id)?.0 {
            Touches::Known(list) => {
                let mut paths: Vec<String> = Vec::new();
                for touch in list.iter().filter(|t| t.kind != TouchKind::Delete) {
                    if !touch.path.is_empty() && !paths.contains(&touch.path) {
                        paths.push(touch.path.clone());
                    }
                }
                // An operation that names no path may have written any: the list is short by an unknown number of files.
                if list
                    .iter()
                    .any(|t| t.kind == TouchKind::Unreadable && t.path.is_empty())
                {
                    TouchesOf::Unresolved(paths)
                } else {
                    TouchesOf::Paths(paths)
                }
            }
            Touches::TooLarge => TouchesOf::TooLarge,
        })
    }

    fn target(&self, wiki: &WikiRecord, tip: &Tip, title: &str) -> Result<Target, ReadError> {
        let index = self.index_at(wiki, tip)?;
        resolve(&index, title)
    }

    /// The changes that touched the page titled `title`, newest first, one step of at most
    /// [`HISTORY_PAGE_ROWS`] rows. `after` is the number of the last change inspected by the step before
    /// (a step's [`PageHistory::older`]): the step begins with the change before it.
    pub fn page_history(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        title: &str,
        after: Option<u64>,
    ) -> Result<HistoryOutcome, ReadError> {
        title_to_path(title).map_err(ReadError::InvalidTitle)?;
        let tip = self.tip(wiki, view)?;
        let (path, title) = match self.target(wiki, &tip, title)? {
            Target::Page { path, title } => (path, title),
            Target::Ambiguous(candidates) => return Ok(HistoryOutcome::Ambiguous { candidates }),
        };
        Ok(HistoryOutcome::Page(Box::new(
            self.history_step(wiki, tip, path, title, after)?,
        )))
    }

    /// One step of the history of the page at `path`, read at `tip`: what [`ReadService::page_history`] answers
    /// once the title is resolved. The pages that need the same step of the same tip (*Why is this here?*) call it
    /// with the tip they resolved the title at, so that the title and the history are of one state.
    pub(super) fn history_step(
        &self,
        wiki: &WikiRecord,
        tip: Tip,
        path: String,
        title: String,
        after: Option<u64>,
    ) -> Result<PageHistory, ReadError> {
        // Blocks are numbered 1, 2, 3 … in a view's log, newest last: the window must reach from the newest
        // block past `after` and this step's share.
        let first = self.window_for(wiki, &tip, DEFAULT_WINDOW)?;
        let ahead: usize = match (after, first.blocks.first()) {
            (Some(after), Some(head)) => head
                .number
                .saturating_sub(after.saturating_sub(1))
                .try_into()
                .unwrap_or(MAX_WINDOW),
            _ => 0,
        };
        let window = if first.complete || first.blocks.len() > ahead + MAX_INSPECTED_PER_REQUEST {
            first
        } else {
            self.window_for(wiki, &tip, ahead + MAX_INSPECTED_PER_REQUEST + 1)?
        };
        let start = after.map_or(0, |after| {
            window
                .blocks
                .iter()
                .position(|b| b.number < after)
                .unwrap_or(window.blocks.len())
        });
        let mut tracked = path.clone();
        let mut rows: Vec<HistoryRow> = Vec::new();
        let (mut inspected, mut shown) = (0_usize, 0_usize);
        let mut last = after;
        let mut stopped = false;
        for at in start..window.blocks.len() {
            if rows.len() >= HISTORY_PAGE_ROWS
                || shown >= MAX_SHOWS_PER_REQUEST
                || inspected >= MAX_INSPECTED_PER_REQUEST
            {
                stopped = true;
                break;
            }
            let Some(block) = window.blocks.get(at) else {
                break;
            };
            inspected += 1;
            last = Some(block.number);
            let (touches, fetched) = self.touches_of(wiki, &block.block_id)?;
            shown += usize::from(fetched);
            let path_after = tracked.clone();
            let events = match touches {
                Touches::Known(list) => events_for(&list, &mut tracked),
                Touches::TooLarge => vec![PageEvent::NotInspected],
            };
            if events.is_empty() {
                continue;
            }
            if let Some(change) = window.blocks.get(at).cloned() {
                rows.push(HistoryRow {
                    change: self.masked(wiki, change)?,
                    path: path_after,
                    events,
                });
            }
        }
        Ok(PageHistory {
            title,
            path,
            tip,
            rows,
            older: if stopped { last } else { None },
            beyond_window: !stopped && !window.complete,
        })
    }

    /// The change in the view's history with this block id, as the held log describes it (no `show`): `None`
    /// when the view's history has no such block. What a rollback is planned from.
    pub(super) fn change_info(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        block_id: &str,
    ) -> Result<Option<ChangeInfo>, ReadError> {
        self.change_info_raw(wiki, view, block_id)?
            .map(|info| self.masked(wiki, info))
            .transpose()
    }

    /// The change **as the history says it, with nothing hidden**: for the one act that shows hidden content, and for the
    /// moderation form's check that a change is there. Never given to a surface.
    pub(super) fn change_info_raw(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        block_id: &str,
    ) -> Result<Option<ChangeInfo>, ReadError> {
        if !is_block_id(block_id) {
            return Ok(None);
        }
        let tip = self.tip(wiki, view)?;
        let Some((window, at)) = self.find_block(wiki, &tip, block_id)? else {
            return Ok(None);
        };
        Ok(window.blocks.get(at).cloned())
    }

    /// **Where the change that had the id `old` is now**, when a permanent removal rebuilt the wiki's history and gave it a new one (RFC 013
    /// D-8): the new id and when the removal did it. `None` for an id no removal moved, and where this service was given no record of
    /// removals. A store that cannot answer is an error: an old id is never answered *not found* because the map could not be read.
    ///
    /// # Errors
    /// [`ReadError::CouldNotBeReadNow`] when the store cannot be read.
    pub fn moved_block(
        &self,
        wiki: &WikiRecord,
        old: &str,
    ) -> Result<Option<MovedBlock>, ReadError> {
        let Some(removals) = &self.removals else {
            return Ok(None);
        };
        removals.moved_to(&wiki.id, old).map_err(|e| {
            self.store_failures
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            ReadError::CouldNotBeReadNow(Cause::Store(e))
        })
    }

    /// The change in the view's history with this block id, and what it did: one `show` (the log window it is
    /// found in is held per tip).
    pub fn change(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        block_id: &str,
    ) -> Result<ChangeOutcome, ReadError> {
        if !is_block_id(block_id) {
            return Ok(ChangeOutcome::NoSuchChange);
        }
        let tip = self.tip(wiki, view)?;
        let Some((window, at)) = self.find_block(wiki, &tip, block_id)? else {
            return Ok(ChangeOutcome::NoSuchChange);
        };
        let Some(info) = window.blocks.get(at).cloned() else {
            return Ok(ChangeOutcome::NoSuchChange);
        };
        let info = self.masked(wiki, info)?;
        let shown = self
            .storage
            .change(&self.layout.repo_dir(&wiki.id), block_id);
        let (mut did, too_large) = match shown {
            Ok(change) => {
                let touches = classify(&change);
                // What moderation hides of a file this change wrote is asked once, of this change's records, and only when the change wrote a
                // file under `attachments/` at all.
                let records = self.file_records_of(wiki, &info, &touches)?;
                let hidden = |path: &str| {
                    records
                        .as_ref()
                        .is_some_and(|r| r.content_hidden(path).is_some())
                };
                (did_of(&touches, &hidden), false)
            }
            Err(StorageError::Unavailable {
                reason: Unavailable::OutputExceeded,
                ..
            }) => (Vec::new(), true),
            Err(e) => return Err(self.storage_error(wiki, e)),
        };
        let omitted = did.len().saturating_sub(MAX_DID);
        did.truncate(MAX_DID);
        // Whether a removal left it with nothing to do is the store's record of that removal (RM-F3), the earliest one.
        let no_effect_since = match &self.removals {
            Some(removals) => removals
                .no_effect_since(&wiki.id, &[block_id.to_owned()])
                .map_err(|e| {
                    self.store_failures
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    ReadError::CouldNotBeReadNow(Cause::Store(e))
                })?
                .get(block_id)
                .copied(),
            None => None,
        };
        Ok(ChangeOutcome::Found(Box::new(ChangeDetail {
            info,
            did,
            omitted,
            too_large,
            no_effect_since,
        })))
    }

    /// The page titled `title` between two blocks: **one `diff`, always with the page's path**. The lines are
    /// prikk's; the word marks are inklkunn's. A block that is not in the wiki's repository is
    /// [`DiffOutcome::NoSuchChange`].
    pub fn page_diff(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        from: &str,
        to: &str,
        title: &str,
    ) -> Result<DiffOutcome, ReadError> {
        title_to_path(title).map_err(ReadError::InvalidTitle)?;
        if !is_block_id(from) || !is_block_id(to) {
            return Ok(DiffOutcome::NoSuchChange);
        }
        let tip = self.tip(wiki, view)?;
        let (path, title) = match self.target(wiki, &tip, title)? {
            Target::Page { path, title } => (path, title),
            Target::Ambiguous(candidates) => return Ok(DiffOutcome::Ambiguous { candidates }),
        };
        // Both points must be changes of this view's history: a block that is in the repository and not in the
        // view (work held for review, another view) is not a reader's to compare.
        let (Some((from_window, from_at)), Some((to_window, to_at))) = (
            self.find_block(wiki, &tip, from)?,
            self.find_block(wiki, &tip, to)?,
        ) else {
            return Ok(DiffOutcome::NoSuchChange);
        };
        let (Some(from_block), Some(to_block)) =
            (from_window.blocks.get(from_at), to_window.blocks.get(to_at))
        else {
            return Ok(DiffOutcome::NoSuchChange);
        };
        // A side whose text is hidden gives no difference: the lines of a diff are the hidden text, one side at a time. Whose
        // text a side is, is the one reader's to say (RFC 006 D-8; H-1): the change that last wrote the page there, which may
        // be a change long before the block named.
        // One request: the two sides draw from one budget, so that a diff costs the index one budget and not two (correction Q-3).
        let budget = self.request_budget();
        let (from_hidden, to_hidden) = (
            self.hidden_text_within(wiki, view, from, &path, &budget)?,
            self.hidden_text_within(wiki, view, to, &path, &budget)?,
        );
        if from_hidden.is_some() || to_hidden.is_some() {
            return Ok(DiffOutcome::Hidden(Box::new(HiddenDiff {
                title,
                from: from.to_owned(),
                to: to.to_owned(),
                from_number: from_block.number,
                to_number: to_block.number,
                from_hidden,
                to_hidden,
            })));
        }
        let diff = match self.storage.diff(
            &self.layout.repo_dir(&wiki.id),
            &Point::Block(from.to_owned()),
            &Point::Block(to.to_owned()),
            &[path.as_str()],
        ) {
            Ok(diff) => diff,
            // prikk does not know a block: not one of this wiki's.
            Err(StorageError::Refused { .. }) => return Ok(DiffOutcome::NoSuchChange),
            Err(e) => return Err(self.storage_error(wiki, e)),
        };
        let shape = shape_diff(&diff, &path);
        Ok(DiffOutcome::Found(Box::new(PageDiff {
            title,
            path,
            from: from.to_owned(),
            to: to.to_owned(),
            from_number: from_block.number,
            to_number: to_block.number,
            status: shape.status,
            hunks: shape.hunks,
            added: shape.added,
            removed: shape.removed,
            truncated: shape.truncated,
            no_lines: shape.no_lines,
        })))
    }

    /// The page titled `title` as it stood after the change `block_id` (a permalink): its text read at the
    /// block, rendered for `presentation` against the titles of the view's tip (see the module's account).
    pub fn page_at(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        block_id: &str,
        title: &str,
        presentation: &dyn Presentation,
    ) -> Result<AtOutcome, ReadError> {
        title_to_path(title).map_err(ReadError::InvalidTitle)?;
        if !is_block_id(block_id) {
            return Ok(AtOutcome::NoSuchChange);
        }
        let tip = self.tip(wiki, view)?;
        let Some((window, at)) = self.find_block(wiki, &tip, block_id)? else {
            return Ok(AtOutcome::NoSuchChange);
        };
        let Some(change) = window.blocks.get(at).cloned() else {
            return Ok(AtOutcome::NoSuchChange);
        };
        let change = self.masked(wiki, change)?;
        // One request: the page and every page it includes draw from one budget (correction Q-3).
        let budget = self.request_budget();
        let index = self.index_at(wiki, &tip)?;
        let (path, page_title) = match resolve(&index, title)? {
            Target::Page { path, title } => (path, title),
            Target::Ambiguous(candidates) => return Ok(AtOutcome::Ambiguous { candidates }),
        };
        // Before the text is read, and before the held renders are asked: a hidden text is not held anywhere it is served from.
        // Whose text it is, is the one reader's to say: the change that last wrote the page at this block, not only this one.
        if let Some(text) = self.hidden_text_within(wiki, view, block_id, &path, &budget)? {
            return Ok(AtOutcome::Hidden {
                title: page_title,
                change: Box::new(change),
                text: Box::new(text),
            });
        }
        // Not the tip: a block of the view's history, whose every read (the page, and each page it includes) is the reader's.
        let at_point = BlockPoint::new(tip.view().to_owned(), change.state_id.clone(), block_id);
        let key = format!(
            "{}|{block_id}|{path}|{}|{}|{}",
            wiki.id,
            presentation.lang(),
            self.page_cache_key(wiki, presentation, index.interwiki())?,
            index.tip()
        );
        let held = self
            .history
            .at_pages
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, row)| row.clone());
        let (row, cached) = match held {
            Some(row) => {
                // A held render is of a page and of the pages it included then: what moderation hides is asked again of each of them
                // (a hide, and an unhide, are in force at once), through the same reader.
                for included in &row.links.transcluded {
                    if let Some(text) =
                        self.hidden_text_within(wiki, view, block_id, included, &budget)?
                    {
                        return Ok(AtOutcome::Hidden {
                            title: page_title,
                            change: Box::new(change),
                            text: Box::new(text),
                        });
                    }
                }
                (row, true)
            }
            None => {
                let bytes = match self.file_at(
                    wiki,
                    view,
                    block_id,
                    &path,
                    self.config.page_max_bytes,
                    &budget,
                )? {
                    FileAt::Held(bytes) => bytes,
                    // There was no such page then.
                    FileAt::Missing => {
                        return Ok(AtOutcome::PageMissing {
                            title: page_title,
                            change: Box::new(change),
                        });
                    }
                    // It is over the size read.
                    FileAt::TooLarge(refused) => return Err(self.storage_error(wiki, refused)),
                    FileAt::Hidden(text) => {
                        return Ok(AtOutcome::Hidden {
                            title: page_title,
                            change: Box::new(change),
                            text,
                        });
                    }
                };
                let text = String::from_utf8(bytes)
                    .map_err(|_| ReadError::PageUnreadable(super::PageProblem::NotUtf8))?;
                let entry = IndexEntry {
                    path: path.clone(),
                    title: page_title.clone(),
                    aliases: Vec::new(),
                    redirect: None,
                    page_id: None,
                    kind: "page".to_owned(),
                    problem: None,
                };
                // The pages the page includes are read at the same block, through the reader, each one checked: one whose text is
                // hidden is not included, and the permalink says that it is hidden, with that tombstone.
                let hidden_include: RefCell<Option<Box<Mark>>> = RefCell::new(None);
                let included = |e: &IndexEntry| {
                    self.included_at(wiki, view, block_id, &e.path, &hidden_include, &budget)
                };
                // An image of the version is the file only when it is the one the version had (RFC 011 D-1, D-3).
                let embeds = |file: &str| self.embed_at_block(wiki, &tip, block_id, file, &budget);
                let (row, provisional) = self.render_text(
                    &index,
                    &entry,
                    presentation,
                    &text,
                    &included,
                    Some(&embeds),
                )?;
                if let Some(text) = hidden_include.into_inner() {
                    return Ok(AtOutcome::Hidden {
                        title: page_title,
                        change: Box::new(change),
                        text,
                    });
                }
                // A version that says of an image what a later view will not say is shown and not held, and neither is one whose
                // addresses are good only for a while (a signed address, RFC 011 D-4).
                if !provisional && presentation.keeps_pages() {
                    let mut held = self
                        .history
                        .at_pages
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    held.push_back((key, row.clone()));
                    while held.len() > MAX_AT_PAGES {
                        held.pop_front();
                    }
                }
                (row, false)
            }
        };
        Ok(AtOutcome::Found {
            view: Box::new(PageView {
                at: ReadAt::Block(at_point),
                path,
                html: self.sanitizer.clean(&row.html),
                meta: row.meta,
                toc: row.toc,
                links: row.links,
                redirected_from: None,
                via: super::Via::Exact,
                cached,
                stale: false,
            }),
            change: Box::new(change),
        })
    }
}
