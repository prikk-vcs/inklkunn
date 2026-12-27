//! The read service (RFC 003 D-2; internal design RD-1, DM-6, DM-7, CON-5; handoff 003 T3): a page is
//! **re-derived from prikk and cached by prikk's ids**; nothing in the service store is authoritative for
//! content (INV-5), and the cache can be cleared and rebuilt to the same pages (ENF-5).
//!
//! ```text
//! wiki record ─▶ the view's tip (branch list, held a few seconds)
//!             ─▶ the title index at that tip (memory ▶ derived store ▶ one extract of the tip, once)
//!             ─▶ the page the title leads to (alias, redirect, the MKUP-5 rules)
//!             ─▶ the cache by (tip, path, language, presentation) ▶ HIT: sanitized again, returned
//!             ─▶ MISS: cat the page at the tip ▶ parse ▶ resolve ▶ render ▶ sanitize ▶ store
//! ```
//!
//! **Calls to prikk** (the counting harness, [`CountingStorage`], holds these to numbers): a hit makes
//! **none** while the tip is held. A miss makes **one** (`cat`), plus one `branch list` when the tip is not
//! held, so at most two; an included page (transclusion) costs one more `cat` each. The index is built from
//! **one `extract` of the tip per tip** and shared by every page and reader at it (single flight), because
//! each `cat` replays the whole tree and an index built page by page would cost one replay per page (hold
//! note IS-10). The first view at a new tip therefore also pays that one `extract`, and the one `log` that
//! names the tip's block: **four on the first miss at a new tip**, one on a later miss.
//!
//! **A page's past** (handoff 003 T5; the `history` module): the history of a page, one change, a page's diff and
//! a permalink are read through the same service, with their own bounds (a window of the view's log held per
//! tip, a block's operations kept by id, at most [`MAX_SHOWS_PER_REQUEST`] `show`s per request, exactly one `diff`
//! and always with the page's path), and the word-level refinement of a diff in `linediff` is inklkunn's own.
//!
//! **What this module never does**: it never passes `--allow-full-replay` (the driver has no way to), it
//! never reads a verification result from the cache (there is none in it: [`inklkunn_store::DerivedPage`]
//! has no field for one; the badge is read from the wiki record, RD-3), and it never hands a template HTML
//! that did not pass the sanitizer ([`SafeHtml`] cannot be made any other way).
//!
//! **A refusal for want of prikk's checkpoint record** (`extract` after a prikk upgrade, a restore or a
//! cleared cache; ledger PK-24) is the ordinary *could not be read now*, with the reason kept for the
//! operator ([`Cause::CheckpointNotRecorded`]), and the wiki is flagged for the checkpoint refresh
//! ([`inklkunn_store::Checkpoint`]) that the binary runs (handoff 003 T7).
//!
//! **Limits worth knowing.**
//!
//! - *The tip is pinned.* `branch list` gives a view's RefState id and not the block it points at, so the
//!   first time a state id is met one `log --limit 1` asks for the pair, and every read of that tip (`cat`,
//!   `extract`) is made *at the block*: a write between two calls of a request cannot cache newer content
//!   under an older key. The price is one more call on the first miss at a new tip (four: the list, the
//!   log, the extract, the `cat`), none on a hit; a tip block id in `branch-list-v1` would remove it (a
//!   candidate ask for prikk).
//! - *The index costs the whole tip.* `extract` writes every file the tip has, attachments included, so the
//!   bounds ([`ReadConfig::index_max_bytes`], [`ReadConfig::index_max_files`]) count them too, and a wiki
//!   with a great many attachments needs them raised. `extract` has no path filter (ledger PK-25).
//! - *Reads are not served stale.* When prikk cannot be asked for the tip, the read fails as *could not be
//!   read now*; serving the cache labelled stale (external design OP-03, internal design CON-5) is not part
//!   of this service yet.
//! - *Included pages cost a `cat` each* on a miss (each a replay of the whole tree), so a page may include at
//!   most [`inklkunn_markup::MAX_TRANSCLUSIONS`] pages and
//!   [`inklkunn_markup::MAX_TRANSCLUDED_BYTES`] of their source, however it nests them, and an included page's
//!   footnotes keep the ids the Markdown writer gives them.

mod attachment;
mod changes;
mod compare;
mod counting;
mod graph;
mod history;
mod holders;
mod imported;
mod index;
mod interwiki;
mod linediff;
mod links;
mod past;
mod preview;
mod raw;
mod removed;
mod rollback;
mod rule_history;
mod rules;
mod sanitize;
pub mod scratch;
mod search;
mod text;
pub(crate) use text::is_no_such_path;
mod tip;
mod tipcheck;
mod why;
mod writes;

// The read API's reads (handoff 003 T8).
mod api;

#[cfg(test)]
pub(crate) mod testing;

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use inklkunn_markup::path::{PathError, title_to_path};
use inklkunn_markup::scan::ScanOptions;
use inklkunn_markup::{AuthorHtml, Page, ParseError, RenderOptions, render_page_with};
use inklkunn_prikk::{ExtractBounds, Point, SizeHints, Storage, StorageError};
use inklkunn_store::{
    DerivedHeading, DerivedMeta, DerivedPage, DerivedStore, IndexEntry, KnowledgeRows, PageKey,
    ProposalStore, RemovalStore, RootLayout, StoreError, WikiId, WikiRecord, WikiStore,
};

pub(crate) use history::same_person;
use links::PageLinks;
pub(crate) use rollback::quoted_summary;
use scratch::Extract;
use tip::Place;

use crate::governance::Interwiki;
use crate::knowledge::index::{self as knowledge_index, KnowledgeIndex};

pub use attachment::{
    ATTACHMENTS_DIR, AttachmentFile, AttachmentFiles, AttachmentOutcome, AttachmentPage,
    DEFAULT_FILE_SHARE_BYTES, HeldAttachment, SIDECAR_SUFFIX, Sidecar, Validators, attachment_path,
    attachment_rel,
};
pub use changes::{
    ChangeFilter, ChangeKind, ChangeList, ChangeRow, ChangedPage, Person, SCAN_WINDOW, StaleList,
    StalePage, Tri,
};
pub use compare::{
    CACHED_COMPARISONS, ComparedClaim, MAX_COMPARED_CLAIMS, MAX_COMPARED_PAGES, PageDifference,
    ViewComparison, ViewPageDiff, ViewPageOutcome, ViewPageShape,
};
pub use counting::{Calls, CountingStorage};
pub use graph::{
    Backlink, BacklinkKind, GraphPage, LinkGraph, MAX_BACKLINKS, RedirectIssue, RedirectIssueKind,
    Wanted,
};
pub use history::{
    AtOutcome, ChangeDetail, ChangeInfo, ChangeKind as HistoryChangeKind, ChangeOutcome, Did,
    DiffOutcome, DiffStatus, HISTORY_PAGE_ROWS, HiddenDiff, HistoryOutcome, HistoryRow, MAX_DID,
    MAX_DIFF_LINES, MAX_INSPECTED_PER_REQUEST, MAX_SHOWS_PER_REQUEST, MAX_WINDOW, PageDiff,
    PageEvent, PageHistory, Provenance, Subject, Who,
};
pub use history::{Imported, ImportedRevision, Said, SourceName};
pub use holders::{
    LaterHolder, LaterHolders, MAX_HOLDER_CHECKS, MAX_HOLDER_PATHS, MAX_HOLDERS_LISTED,
};
pub use imported::{MAX_IMPORT_LINEAGE, PageImport};
pub use index::{
    FRONTMATTER_READ_BYTES, Found, Lookup, MAX_REDIRECT_HOPS, Problem, RedirectProblem,
    RedirectedBy, RedirectedFrom, TitleIndex, TreeError, entries_from_tree, interwiki_in_tree,
};
pub use inklkunn_markup::{TransclusionRefusal, Via};
pub use inklkunn_store::SearchKind;
pub use linediff::{DiffLine, Hunk, HunkView, LineKind, MAX_WORDS, Segment};
pub use links::{EmbedNote, Presentation};
pub use preview::Preview;
pub use raw::RawPage;
pub use removed::{MAX_REMOVAL_STEPS, Reason, RemovedPage, Restore};
pub use rollback::{MAX_ROLLBACK_PAGES, NoRollback, RollbackOutcome, RollbackPlan};
pub use rule_history::{MAX_RULE_CHANGES, RuleChange, RuleFileChange, RuleHidden, RuleHistory};
pub(crate) use rules::GovernancePoint;
pub use rules::WALK_BLOCKS;
pub use sanitize::{HTML_SUBSET, SafeHtml, Sanitizer};
pub use search::{SearchHit, SearchOutcome, Segment as SnippetSegment, fold, highlight};
pub use text::BlockText;
pub use tip::{BlockPoint, ReadAt, Tip};
pub use tipcheck::{
    MAX_MOVE_CANDIDATES, MAX_REVEALED_FILES, MAX_SURVIVING_LINES, Revealed, TipCheck,
};
pub use why::{
    Attached, AttachedSource, Basis, Chain, EXCERPT_CHARS, MAX_WHY_PARAGRAPHS, MAX_WHY_WORK,
    Paragraph, Reach, WhyOutcome, WhyPage, WhyParagraph,
};
pub use writes::{
    AskedFor, BACKGROUND_STEP_SHOWS, BACKGROUND_STEP_TIME, BackgroundStep, DEFAULT_REQUEST_BUDGET,
    FileWriter, LaterWriter, LaterWriters, MAX_BACKGROUND_VIEWS, MAX_FOLLOWED_MOVES,
    MAX_INDEXED_SHOWS, MAX_RENAME_HOPS, Monotonic, Unattributable, Warmed, WritesBackground,
};

// The read API's reads (handoff 003 T8).
pub use api::{
    ApiError, BacklinkAnswer, BacklinkPage, ChangePage, Cursor, DEFAULT_PAGE_SIZE, Feature,
    HealthList, HealthPage, HealthRows, HistoryAnswer, ListedPage, MAX_PAGE_SIZE, PageFilter,
    PageList, RawInfo, SourcesToReviewPage, StaleScan, UnreadableKnowledgeFile,
};

/// Plain-data views of what a page carries, as the derived cache keeps them.
pub use inklkunn_store::{
    DerivedHeading as Heading, DerivedLinks as LinkSets, DerivedMeta as PageMeta,
};

/// What the read service is allowed and how long it holds things.
#[derive(Debug, Clone)]
pub struct ReadConfig {
    /// How long a view's tip is held before prikk is asked again (D-2: "a few seconds").
    pub tip_ttl: Duration,
    /// The largest page source read, in bytes (PERF-4: 1 MiB).
    pub page_max_bytes: u64,
    /// The largest tip the index is built from, in bytes: `extract` refuses the whole point before it writes
    /// a byte when the tip is larger. It counts **everything** the tip holds, attachments included.
    pub index_max_bytes: u64,
    /// The most files the index is built from (and the most the tree walk visits).
    pub index_max_files: u64,
    /// The largest attachment the file route serves, in bytes (RFC 011 D-2): a larger file is said to be too large and none of it is
    /// read. The default is the most one change can carry, which is the most an attachment can be.
    pub file_max_bytes: u64,
}

impl Default for ReadConfig {
    fn default() -> Self {
        ReadConfig {
            tip_ttl: Duration::from_secs(5),
            page_max_bytes: 1 << 20,
            index_max_bytes: 4 << 30,
            index_max_files: 200_000,
            file_max_bytes: inklkunn_signer::MAX_CHANGE_BYTES,
        }
    }
}

/// Why a page was not read, in the terms a surface chooses its words by.
#[derive(Debug, Clone)]
pub enum ReadError {
    /// The title cannot name a page: it is empty, has an empty or reserved component, or its path would
    /// exceed one of prikk's caps (255 bytes a component, 1024 the path). Refused before anything else saw
    /// it, so no prikk call was made.
    InvalidTitle(PathError),
    /// The wiki has no such open view.
    NoSuchView(String),
    /// The page is there and cannot be shown: its source is not what a page is.
    PageUnreadable(PageProblem),
    /// It could not be read now: show *could not be read now* and nothing of the cause; the operator gets
    /// the cause.
    CouldNotBeReadNow(Cause),
    /// **The text cannot be checked yet** (RFC 006 D-8; handoff G-T4, correction L-11): the text of a block is not served, because
    /// whose it is has not been settled (the index of who wrote each path has not reached the block, no one is recorded as having
    /// written the text, the block is newer than the tip this service holds, or the views that may hold it were too many to ask
    /// in one request). **Nothing is hidden by it and no tombstone is shown**: a hide is the reason for a tombstone and this is not
    /// one. Waiting helps, so a surface answers *try again in a little while* (`503` and `Retry-After`).
    NotCheckedYet,
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::InvalidTitle(e) => write!(f, "the title cannot name a page: {e}"),
            ReadError::NoSuchView(v) => write!(f, "the wiki has no open view `{v}`"),
            ReadError::PageUnreadable(p) => write!(f, "the page cannot be shown: {p}"),
            ReadError::CouldNotBeReadNow(c) => write!(f, "could not be read now: {c}"),
            ReadError::NotCheckedYet => f.write_str(
                "the text cannot be checked yet: whose it is has not been settled, so none of it is given",
            ),
        }
    }
}

impl std::error::Error for ReadError {}

/// Why a page that exists cannot be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageProblem {
    /// The file is not UTF-8.
    NotUtf8,
    /// The frontmatter is outside the plain YAML subset or malformed (the reason is prikk-independent text
    /// of the parser's, for the page's authors).
    Frontmatter(String),
    /// The frontmatter is longer than [`FRONTMATTER_READ_BYTES`].
    FrontmatterTooLong,
    /// The text is hidden by moderation (RFC 006 D-8): whichever change wrote it, it is not read, and nothing of it is given.
    /// What a surface that says so asks [`ReadService::text_at`] for.
    Hidden,
}

impl std::fmt::Display for PageProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PageProblem::NotUtf8 => f.write_str("the file is not UTF-8"),
            PageProblem::Frontmatter(e) => write!(f, "the frontmatter is not readable: {e}"),
            PageProblem::FrontmatterTooLong => write!(
                f,
                "the frontmatter is longer than {FRONTMATTER_READ_BYTES} bytes"
            ),
            PageProblem::Hidden => f.write_str("the text is hidden by moderation"),
        }
    }
}

/// What stood in the way of a read, for the operator. Never shown to a reader.
#[derive(Debug, Clone)]
pub enum Cause {
    /// A prikk call did not complete or was refused; the typed outcome.
    Storage(StorageError),
    /// `extract` refused for want of prikk's checkpoint record (`no-checkpoint-in-reach`, reason
    /// `not-recorded`): after a prikk upgrade, a restore or a cleared cache. The wiki is flagged for the
    /// checkpoint refresh unless the flag could not be stored (`refresh_requested: false`).
    CheckpointNotRecorded {
        /// The wiki's record now asks for a refresh.
        refresh_requested: bool,
    },
    /// `extract` refused for want of a checkpoint for another reason (`signer-not-adopted`: adopt the
    /// signing key; `no-checkpoint`: only a seal or a full replay helps, which a request never starts).
    CheckpointUnavailable {
        /// prikk's `reason`.
        reason: String,
    },
    /// The tip is larger than the bounds the index is built under ([`ReadConfig::index_max_bytes`],
    /// [`ReadConfig::index_max_files`]).
    IndexBounds(String),
    /// The scratch directory or the extracted tree could not be used.
    Scratch(String),
    /// The service store failed where the read could not go on without it.
    Store(StoreError),
    /// The read service was built without the record of what moderation hides ([`ReadService::with_tombstones`]), so that it
    /// cannot tell what it may serve of the text of a block (correction L-8): an error and never *nothing is hidden*.
    ModerationNotConfigured,
}

impl std::fmt::Display for Cause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Cause::Storage(e) => write!(f, "{e}"),
            Cause::CheckpointNotRecorded { refresh_requested } => write!(
                f,
                "prikk's checkpoint record is not recorded for this repository (an upgrade, a restore or a \
                 cleared cache); the title index cannot be built until a checkpoint refresh runs, and one \
                 {}",
                if *refresh_requested {
                    "has been requested"
                } else {
                    "could NOT be requested (the store failed)"
                }
            ),
            Cause::CheckpointUnavailable { reason } => write!(
                f,
                "prikk has no usable checkpoint for this repository (`{reason}`); a refresh will not help"
            ),
            Cause::IndexBounds(what) => {
                write!(f, "the tip is larger than the index is built from: {what}")
            }
            Cause::Scratch(e) => write!(f, "the scratch directory could not be used: {e}"),
            Cause::Store(e) => write!(f, "{e}"),
            Cause::ModerationNotConfigured => f.write_str(
                "the read service has no record of what moderation hides, so it cannot serve the text of a block",
            ),
        }
    }
}

/// A page, ready to be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageView {
    /// Where the page was read: the view's tip, or the block of a permalink.
    pub at: ReadAt,
    /// The page's path in the repository. A storage path: shown nowhere but labelled as one.
    pub path: String,
    /// The page's metadata. Its text fields are plain text: a surface escapes them.
    pub meta: PageMeta,
    /// The page's body, sanitized.
    pub html: SafeHtml,
    /// The page's headings.
    pub toc: Vec<Heading>,
    /// The links the page makes.
    pub links: LinkSets,
    /// Set when the reader did not ask for this page by its own title (D-1: *redirected from*).
    pub redirected_from: Option<RedirectedFrom>,
    /// The rule of MKUP-5 that matched the title asked for; anything but `Exact` is a tolerant match.
    pub via: Via,
    /// The page came from the derived cache and was not rendered for this request.
    pub cached: bool,
    /// The page is the last one this server has, served because prikk could not be asked for the newest
    /// ([`ReadService::stale_page`]): the surface says so, and the verification badge reads *Could not be
    /// checked now* (INV-5), whatever the record says.
    pub stale: bool,
}

/// What a title leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageOutcome {
    /// A page.
    Found(Box<PageView>),
    /// No page: the 404 that invites it (NAV-3).
    Missing {
        /// The title asked for.
        title: String,
    },
    /// Several pages match and none is nearer (NAV-15).
    Ambiguous {
        /// Every candidate, in index order.
        candidates: Vec<IndexEntry>,
    },
    /// A redirect page whose chain cannot be followed to a page.
    BrokenRedirect {
        /// The redirect page the chain began at.
        from: IndexEntry,
        /// Why it ends.
        problem: RedirectProblem,
    },
}

/// The tag of a deleted account: the mark's (RM-N5), or, where the account is not there or is not deleted, the tag an id has by default: a
/// status that names no one, never an id shown as a name. **An account that cannot be read is an error** (RM-O6), not a tag.
pub(crate) fn tag_from(
    accounts: &dyn inklkunn_store::AccountStore,
    id: &inklkunn_store::AccountId,
) -> Result<String, inklkunn_store::StoreError> {
    Ok(match accounts.account(id)? {
        Some(account) => match account.display_name {
            inklkunn_store::AccountName::FormerMember { tag } => tag,
            inklkunn_store::AccountName::Named(_) => {
                inklkunn_store::former_member_tag(id).to_owned()
            }
        },
        None => inklkunn_store::former_member_tag(id).to_owned(),
    })
}

/// What becomes of an author's raw HTML under a profile whose raw-HTML subset is `subset`: escaped to text while
/// it is empty, handed to the sanitizer (whose allowlist is then that subset) when it is not.
fn author_html_for(subset: &[&str]) -> AuthorHtml {
    if subset.is_empty() {
        AuthorHtml::Escape
    } else {
        AuthorHtml::PassToSanitizer
    }
}

/// How far every heading of a page body is moved down: the page's title is the page's one `h1`, so a body's
/// `#` is an `h2` (accessibility: one `h1`, headings in order).
pub const HEADING_DEMOTION: u8 = 1;

/// Written before every heading `id` (and block `id`) of a page body, and before the fragment of every link to
/// one: the surface's template has ids of its own (`main`, the skip-link's target), and a heading called
/// "Main" must not take it over. The table of contents and the API's `toc` carry the ids as written.
pub const HEADING_ID_PREFIX: &str = "h-";

/// What the derived cache keys a page by besides its tip, path and language: the surface's own presentation
/// key and the render options this service draws with, so a row drawn another way is never read back.
///
/// **And the interwiki map the links were resolved with** (correction W-4): the map is the wiki's, not the state's, so a row of a
/// state that did not move is another row when the map did. A wiki with no map adds nothing, so its rows are the ones it had.
fn cache_presentation(presentation: &dyn Presentation, interwiki: &Interwiki) -> String {
    let mut key = format!(
        "{}|d{HEADING_DEMOTION}|i{HEADING_ID_PREFIX}",
        presentation.key()
    );
    if !interwiki.is_empty() {
        key.push_str("|m");
        key.push_str(&interwiki.fingerprint());
    }
    key
}

/// The most title indexes kept in memory at once, over all wikis: a bound, since a title index is a few
/// megabytes for a large wiki. The derived store holds the rest.
const MAX_MEMORY_INDEXES: usize = 64;

/// Does a wiki's removal stand (its marker is there)? Asked of the host by the read service.
pub type Paused = Arc<dyn Fn(&WikiId) -> bool + Send + Sync>;

/// The read service. Cheap to share: every method takes `&self`.
///
/// **Every method blocks the calling thread** (the storage does; see [`Storage`]); an async caller runs it
/// on a blocking thread.
pub struct ReadService {
    storage: Arc<dyn Storage>,
    derived: Arc<dyn DerivedStore>,
    wikis: Arc<dyn WikiStore>,
    layout: RootLayout,
    config: ReadConfig,
    sanitizer: Sanitizer,
    tips: tip::Tips,
    /// `(wiki, tip)` → the index, newest last.
    indexes: Mutex<Vec<(WikiId, Arc<TitleIndex>)>>,
    /// One lock per wiki, so that an index is built once however many readers meet the new tip together.
    builds: Mutex<HashMap<WikiId, Arc<Mutex<()>>>>,
    /// An index build that was refused for a reason that will not change by asking again, with the tip it
    /// was refused at and when: asked again within the hold of a tip, the answer is the same one, and prikk
    /// is not spawned for every page request while the operator fixes it.
    refused_builds: Mutex<HashMap<WikiId, (Instant, String, ReadError)>>,
    /// The wiki's interwiki map and the default view's state it was read at (correction W-4): **one map per wiki**, the one of the
    /// default view's tip, applied to every index whatever view or state it is of.
    interwiki_maps: Mutex<HashMap<WikiId, (String, Arc<Interwiki>)>>,
    /// The link graph of a tip, built on demand from one extract (backlinks and the health views), newest last.
    graphs: Mutex<Vec<(WikiId, Arc<LinkGraph>)>>,
    /// The knowledge index of a tip (RFC 005 part 2 D-6), newest last: built in the same pass over the same extract
    /// as the title index, or on demand from one when the derived store has the title index and not this.
    knowledge: Mutex<Vec<(WikiId, Arc<KnowledgeIndex>)>>,
    /// The pages each block touched (`show` is immutable: a block's change never changes), by wiki and block.
    block_pages: Mutex<HashMap<(WikiId, String), Vec<String>>>,
    /// What two views' tips differ in, held by the two blocks (handoff 005 K12).
    comparisons: compare::Comparisons,
    store_failures: AtomicU64,
    /// What a permanent removal recorded, asked for when the history was rebuilt (RFC 013); `None` until
    /// [`ReadService::with_removals`] gives it.
    removals: Option<Arc<dyn RemovalStore>>,
    /// The accounts, read for the tag of a deleted one (RM-N5): the tag is the mark's, never made again from an id.
    accounts: Arc<dyn inklkunn_store::AccountStore>,
    /// Whether a wiki's reads are paused (a permanent removal's marker stands): **nothing held in memory for a paused wiki is served**
    /// (RFC 013 D-11; RM-H11). `None` until [`ReadService::with_pause`] gives it.
    paused: Option<Paused>,
    /// The proposal records, asked for the flags of the accepted revisions that recent changes filter on
    /// (RFC 004 D-10); `None` until [`ReadService::with_revision_flags`] gives them.
    flags: Option<Arc<dyn ProposalStore>>,
    /// What history, change, diff and permalink pages hold (handoff 003 T5): log windows, the operations of
    /// blocks, a few permalink renders.
    history: history::State,
    /// One lock per `(wiki, view)` for the writes index, which the one reader of a page's text at a block builds, one reader at a time.
    writes_locks: writes::Locks,
    /// The clock a request's time budget for building that index is read from (a test gives one that ticks by itself).
    monotonic: writes::Monotonic,
    /// How long a request may spend building the index (correction P-5).
    writes_budget: Duration,
    /// What builds the index in the background when a content hide is recorded; `None`: nothing does, and the hide builds it itself.
    writes_background: Option<Arc<dyn writes::WritesBackground>>,
    /// How many times a request built something of an index: what the background build yields to.
    request_advances: AtomicU64,
    /// The title indexes at a base with what a hidden change wrote taken out, each held with the moderation log's newest event it was
    /// made under (correction L-10).
    titles_filtered: past::FilteredTitles,
    /// The attachments a tip holds, listed once per tip (no file is read to know them).
    listings: attachment::Listings,
    /// What the file route may hold of the admission budget at once (RFC 011 D-2).
    file_share: Arc<attachment::FileShare>,
    /// How many times a title index at a base was filtered, not served from [`ReadService::titles_filtered`] (test builds only).
    #[cfg(test)]
    titles_filter_runs: AtomicU64,
    /// The derived governance snapshot (RFC 006 D-5), when the store keeps one.
    governance: Option<Arc<dyn inklkunn_store::GovernanceSnapshotStore>>,
    /// What moderation hides (RFC 006 D-8), asked of every change a surface is given; `None` until
    /// [`ReadService::with_tombstones`] gives it. **Without it the text of a block is not served** ([`Cause::ModerationNotConfigured`]).
    tombstones: Option<Arc<crate::tombstone::Tombstones>>,
    /// What the operator allows any wiki (RFC 006 D-3): a policy above a limit is read as if it were at it.
    limits: crate::governance::PlatformLimits,
    /// The rules of each wiki at its last-seen tip, and the walk's memory.
    rules: rules::RulesState,
    /// The clock the freshness list reads the day from, in Unix seconds (RFC 005 part 2 D-10); a test fixes it.
    clock: fn() -> i64,
    /// `knowledge.review_after`, in days: a source reviewed longer ago than this is listed for review.
    review_after_days: u32,
}

impl ReadService {
    /// A read service over `storage` for the wikis under `layout`. `hints` is the handle the driver was
    /// given (`PrikkCli::with_size_hints`): the service keeps it true, walking the store once per change of
    /// a wiki's views; `None` leaves the driver to walk on every call that follows the store's size.
    pub fn new(
        storage: Arc<dyn Storage>,
        derived: Arc<dyn DerivedStore>,
        wikis: Arc<dyn WikiStore>,
        accounts: Arc<dyn inklkunn_store::AccountStore>,
        layout: RootLayout,
        config: ReadConfig,
        hints: Option<SizeHints>,
    ) -> Self {
        ReadService {
            storage,
            derived,
            wikis,
            layout,
            tips: tip::Tips::new(config.tip_ttl, hints),
            config,
            sanitizer: Sanitizer::profile(),
            indexes: Mutex::new(Vec::new()),
            builds: Mutex::new(HashMap::new()),
            refused_builds: Mutex::new(HashMap::new()),
            interwiki_maps: Mutex::new(HashMap::new()),
            graphs: Mutex::new(Vec::new()),
            knowledge: Mutex::new(Vec::new()),
            block_pages: Mutex::new(HashMap::new()),
            comparisons: compare::Comparisons::default(),
            store_failures: AtomicU64::new(0),
            flags: None,
            history: history::State::default(),
            writes_locks: Mutex::new(HashMap::new()),
            monotonic: writes::real_clock(),
            writes_budget: writes::DEFAULT_REQUEST_BUDGET,
            writes_background: None,
            request_advances: AtomicU64::new(0),
            titles_filtered: past::FilteredTitles::default(),
            listings: attachment::Listings::default(),
            file_share: attachment::FileShare::new(attachment::DEFAULT_FILE_SHARE_BYTES),
            #[cfg(test)]
            titles_filter_runs: AtomicU64::new(0),
            governance: None,
            removals: None,
            accounts,
            paused: None,
            tombstones: None,
            limits: crate::governance::PlatformLimits::default(),
            rules: rules::RulesState::default(),
            clock: inklkunn_store::record::now_secs,
            review_after_days: crate::knowledge::freshness::DEFAULT_REVIEW_AFTER_DAYS,
        }
    }

    /// The same, with a request's part in building the index of who wrote each path bounded by `per_request` of time read from
    /// `clock` (correction P-5: the default is [`DEFAULT_REQUEST_BUDGET`] of the real clock; a test gives a clock that ticks by
    /// itself, so that where a request stops is the same every run).
    #[must_use]
    pub fn with_writes_budget(mut self, per_request: Duration, clock: Monotonic) -> Self {
        self.writes_budget = per_request;
        self.monotonic = clock;
        self
    }

    /// The same, with `background` building the index of who wrote each path while a content hide is in force (correction P-5): a
    /// hide asks it instead of building the index itself, a server's start asks it, and a reader that finds the index short asks it
    /// again. The server runs the how ([`WritesBackground`]); this crate starts no thread.
    #[must_use]
    pub fn with_writes_background(mut self, background: Arc<dyn WritesBackground>) -> Self {
        self.writes_background = Some(background);
        self
    }

    /// The same, reading the day for the freshness list (*Sources to review*) from this clock, in Unix seconds. The
    /// list reads no other time.
    #[must_use]
    pub fn with_clock(mut self, clock: fn() -> i64) -> Self {
        self.clock = clock;
        self
    }

    /// The same, with the operator's `knowledge.review_after` (RFC 005 part 2 D-10) as this many days: a source whose
    /// review is older is listed. Between 1 and [`MAX_REVIEW_AFTER_DAYS`](crate::knowledge::freshness::MAX_REVIEW_AFTER_DAYS);
    /// a value outside it is kept at the nearest bound.
    #[must_use]
    pub fn with_review_after_days(mut self, days: u32) -> Self {
        self.review_after_days = days.clamp(1, crate::knowledge::freshness::MAX_REVIEW_AFTER_DAYS);
        self
    }

    /// The operator's `knowledge.review_after`, in days: what a wiki whose policy does not say has. The wiki's own is
    /// [`ReadService::review_after_days_of`].
    pub fn review_after_days(&self) -> u32 {
        self.review_after_days
    }

    /// `knowledge.review_after` for this wiki, in days: **its policy's when it sets one, else the operator's** (RFC 006 D-2,
    /// D-14). The rules are those of the default view's tip; **when they cannot be read now the operator's value is used**
    /// (a list of sources to look at again is not a decision, and a day count that failed is not a reason to show none).
    pub fn review_after_days_of(&self, wiki: &WikiRecord) -> u32 {
        self.rules_of(wiki).map_or(self.review_after_days, |rules| {
            rules
                .policy()
                .review_after_days(self.review_after_days)
                .clamp(1, crate::knowledge::freshness::MAX_REVIEW_AFTER_DAYS)
        })
    }

    /// Is `day` (`YYYY-MM-DD`) a day that has not come: after the current date in the earliest timezone (UTC+14), by
    /// this service's clock? A surface refuses to record such a day as the day someone looked (K49).
    pub fn day_has_not_come(&self, day: &str) -> bool {
        crate::knowledge::freshness::day_has_not_come(day, (self.clock)())
    }

    /// The sources of the view's tip that want a person's look (RFC 005 part 2 D-10): marked unavailable, never
    /// reviewed, reviewed longer ago than `knowledge.review_after`, or reviewed on a day that has not come, each with
    /// the claims that cite it. **The whole list**; a surface that shows it asks for a page
    /// ([`ReadService::sources_to_review_page`]). Read from the knowledge index of the tip and the injected clock;
    /// **nothing is fetched**.
    pub fn sources_to_review(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
    ) -> Result<crate::knowledge::freshness::SourcesToReview, ReadError> {
        let index = self.knowledge_index(wiki, view)?;
        let review_after_days = self.review_after_days_of(wiki);
        Ok(crate::knowledge::freshness::SourcesToReview {
            rows: crate::knowledge::freshness::sources_to_review_kept(
                &index,
                (self.clock)(),
                review_after_days,
            )
            .to_vec(),
            index,
            review_after_days,
        })
    }

    /// The same, asking these proposal records for the flags (*minor*, *automated*) of the accepted revisions
    /// that recent changes and feeds filter on and label (RFC 004 D-10). Without them every change is listed
    /// as not flagged.
    #[must_use]
    pub fn with_revision_flags(mut self, records: Arc<dyn ProposalStore>) -> Self {
        self.flags = Some(records);
        self
    }

    /// The same, hiding what moderation hides (RFC 006 D-8; INV-13): the summary and the author of a change, the page's text
    /// at it, and the difference to or from it. **A server that serves wikis gives this**; without it the text of a block is not served
    /// at all ([`Cause::ModerationNotConfigured`]).
    #[must_use]
    pub fn with_tombstones(mut self, tombstones: Arc<crate::tombstone::Tombstones>) -> Self {
        self.tombstones = Some(tombstones);
        self
    }

    /// Read what permanent removals recorded (RFC 013): without it a change that does nothing since a rebuild is not dated.
    #[must_use]
    pub fn with_removals(mut self, removals: Arc<dyn RemovalStore>) -> Self {
        self.removals = Some(removals);
        self
    }

    /// The tag of a deleted account, from its mark (RM-N5, RFC 013 D-9): **the tag a surface shows is the one the account's deletion
    /// recorded**, lengthened where another deleted account's id ends as this one's does. **An account that cannot be read is no tag**
    /// (RM-O6): the read fails and says so, and nothing is held with a tag made from the id, which on a clash would show one person under
    /// another's tag.
    pub(crate) fn former_tag(&self, id: &inklkunn_store::AccountId) -> Result<String, ReadError> {
        tag_from(&*self.accounts, id).map_err(|e| {
            self.store_failures.fetch_add(1, Ordering::Relaxed);
            ReadError::CouldNotBeReadNow(Cause::Store(e))
        })
    }

    /// The tag for a closure that cannot fail: where the account cannot be read, the first error is kept in `failure` (and the id's default
    /// tag is given in its place, never shown, because the caller returns the error instead).
    pub(crate) fn former_tag_noting(
        &self,
        id: &inklkunn_store::AccountId,
        failure: &std::cell::RefCell<Option<ReadError>>,
    ) -> String {
        match self.former_tag(id) {
            Ok(tag) => tag,
            Err(e) => {
                failure.borrow_mut().get_or_insert(e);
                inklkunn_store::former_member_tag(id).to_owned()
            }
        }
    }

    /// Ask `paused` whether a wiki's reads are paused (a permanent removal's marker stands). **While it says so, nothing this service
    /// holds in memory for the wiki is served** (its tips, its indexes, the pages of its blocks): the gate in front of prikk stops a
    /// read that asks prikk, and this stops one that would not (RM-H11). What was held is dropped the first time it is seen paused.
    #[must_use]
    pub fn with_pause(mut self, paused: Paused) -> Self {
        self.paused = Some(paused);
        self
    }

    /// Are the wiki's reads paused? Every place that serves what is held in memory asks first.
    pub(crate) fn is_paused(&self, wiki: &WikiId) -> bool {
        self.paused.as_ref().is_some_and(|paused| paused(wiki))
    }

    /// The content origin's address (`https://files.example`, no path), **the one origin a page's image may be loaded from** besides the
    /// wiki's own relative files (RFC 011 D-3): the sanitizer keeps an image's `src` only when it is relative or begins with this
    /// origin and a `/`. Without it no absolute image address survives, as before attachments were served.
    #[must_use]
    pub fn with_content_origin(mut self, origin: &str) -> Self {
        self.sanitizer = Sanitizer::profile_with_images_from(origin);
        self
    }

    /// What moderation hides of the change `block` now: nothing when the service has no tombstones. A store that cannot be
    /// read is *could not be read now*, never *nothing hidden*.
    pub fn hidden_block(
        &self,
        wiki: &WikiId,
        block: &str,
        proposal: Option<&str>,
    ) -> Result<crate::tombstone::Hidden, ReadError> {
        let Some(tombstones) = &self.tombstones else {
            return Ok(crate::tombstone::Hidden::none());
        };
        tombstones
            .of_change_from(wiki, block, proposal)
            .map_err(|e| {
                self.store_failures
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                ReadError::CouldNotBeReadNow(Cause::Store(StoreError::Backend(e.0)))
            })
    }

    /// **A rollback made before H-7 quotes the summary of the change it undid** (*Undo: {summary}*), and its own message holds the
    /// words for good. When the summary it quotes is hidden now, it is hidden here too: `hidden` is given the mark of that hiding
    /// for the summary, so every surface masks the line as it masks any hidden summary. Matched exactly, on the first line, against
    /// the summary of each change of the wiki whose summary is hidden (a rollback made now quotes nothing).
    pub fn with_quoted_summary(
        &self,
        wiki: &WikiRecord,
        summary: &str,
        hidden: crate::tombstone::Hidden,
    ) -> Result<crate::tombstone::Hidden, ReadError> {
        let (Some(tombstones), true) = (&self.tombstones, summary.starts_with("Undo: ")) else {
            return Ok(hidden);
        };
        if hidden.summary().is_some() {
            return Ok(hidden);
        }
        let marks = tombstones.summary_hidden_revisions(&wiki.id).map_err(|e| {
            self.store_failures
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            ReadError::CouldNotBeReadNow(Cause::Store(StoreError::Backend(e.0)))
        })?;
        for (block, mark) in marks {
            let Some(raw) = self.change_info_raw(wiki, None, &block)? else {
                continue;
            };
            if rollback::quoted_summary(summary, &raw.summary) {
                return Ok(hidden.with(crate::tombstone::Hidden::from_marks([
                    crate::tombstone::Mark {
                        parts: inklkunn_store::HiddenParts {
                            content: false,
                            summary: true,
                            author: false,
                        },
                        ..mark
                    },
                ])));
            }
        }
        Ok(hidden)
    }

    /// The sanitizer every page passes through, for a surface that has other HTML of its own to clean (a diff,
    /// a search snippet) under the same policy.
    pub fn sanitizer(&self) -> &Sanitizer {
        &self.sanitizer
    }

    /// How many times the derived store failed in a place where the read went on without it (a cache that
    /// could not be read or written is a miss, never a failed page). For metrics.
    pub fn store_failures(&self) -> u64 {
        self.store_failures.load(Ordering::Relaxed)
    }

    /// The store size last measured for the wiki (the figure the driver was hinted).
    pub fn measured_store_bytes(&self, wiki: &WikiRecord) -> Option<u64> {
        self.tips.store_bytes(&wiki.id)
    }

    /// Forget what is held about a wiki: its tips, its store figure and the indexes in memory. A write path
    /// calls it after it seals, so that the next read asks prikk and walks (the truth after a write); the
    /// derived store needs nothing, its rows are keyed by tips the wiki has left.
    pub fn forget_wiki(&self, wiki: &WikiRecord) {
        self.tips.forget(&wiki.id, &self.layout.repo_dir(&wiki.id));
        self.history.forget(&wiki.id);
        self.rules.forget(&wiki.id);
        self.refused_builds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&wiki.id);
        self.indexes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(w, _)| *w != wiki.id);
        self.graphs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(w, _)| *w != wiki.id);
        self.knowledge
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(w, _)| *w != wiki.id);
    }

    /// A permanent removal moved every block id of the wiki (RFC 013 D-11, phase 5): drop **everything** held of it in memory, the
    /// pages of old blocks included. The rows in the store are the rewrite's.
    pub fn forget_after_removal(&self, wiki: &WikiRecord) {
        let _ = self.clear_derived(wiki);
        self.block_pages
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(w, _), _| *w != wiki.id);
    }

    /// Drop **everything held in memory** for a wiki and touch no row of the store (a paused wiki's rows are the removal's: RM-H11).
    pub(crate) fn forget_in_memory(&self, wiki: &WikiRecord) {
        self.forget_wiki(wiki);
        self.rules.clear(&wiki.id);
        self.interwiki_maps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&wiki.id);
        self.block_pages
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(w, _), _| *w != wiki.id);
    }

    /// Clear everything derived for a wiki, in the store and in memory (ENF-5: the next reads rebuild it).
    pub fn clear_derived(&self, wiki: &WikiRecord) -> Result<u64, ReadError> {
        self.forget_wiki(wiki);
        self.rules.clear(&wiki.id);
        self.interwiki_maps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&wiki.id);
        self.derived
            .clear(&wiki.id)
            .map_err(|e| ReadError::CouldNotBeReadNow(Cause::Store(e)))
    }

    /// The title index of the view's tip: from memory, else from the derived store, else built from **one
    /// extract of the tip**, once, however many callers ask at the same time.
    pub fn title_index(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
    ) -> Result<Arc<TitleIndex>, ReadError> {
        let tip = self.tip(wiki, view)?;
        self.index_at(wiki, &tip)
    }

    /// The knowledge index of the view's tip (RFC 005 part 2 D-6): from memory, else from the derived store, else
    /// built from **one extract of the tip** (when the tip's title index was built, the same pass built this too).
    pub fn knowledge_index(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
    ) -> Result<Arc<KnowledgeIndex>, ReadError> {
        let tip = self.tip(wiki, view)?;
        self.knowledge_at(wiki, &tip)
    }

    /// The knowledge index of exactly the state a proposal's base names (`state_id`, with the `block_id` it belongs to),
    /// whatever the view has moved to since: where a page was, and what it said, when the proposal was written (handoff
    /// 005 K22). The same hold as the tip's: memory, then the derived store, else built from one extract of that block.
    ///
    /// **A base is not a tip, so the index passes the one reader** (RFC 006 D-8; handoff G-T4, correction J-3): a claim or a
    /// source whose file was last written by a change that has its content hidden is not in the index, and
    /// [`KnowledgeIndex::hidden_files`] names it with the mark of the hiding, so that a surface says *hidden* in its place.
    pub fn knowledge_index_at_base(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        state_id: &str,
        block_id: &str,
    ) -> Result<Arc<KnowledgeIndex>, ReadError> {
        let at = BlockPoint::new(view.unwrap_or(&wiki.default_view), state_id, block_id);
        let whole = self.knowledge_of(wiki, &at)?;
        let titles = self.index_at(wiki, &at)?;
        // One request: the one budget serves the knowledge index and the title index it is read with.
        self.knowledge_without_hidden(wiki, &at, whole, titles, &self.request_budget())
    }

    /// The title index of exactly the state a proposal's base names, whatever the view has moved to since: where every
    /// page was (by its `id`) when the proposal was written, so a page renamed since is found at its base path (handoff
    /// 005 K22). The same hold as the tip's.
    ///
    /// **A base is not a tip, so the index passes the one reader** (handoff G-T4, correction J-3): the entry of a page whose text a
    /// change with its content hidden last wrote keeps its path and has nothing read from the text (no aliases, no redirect, no
    /// id, no title but the path's, and the problem `hidden`).
    pub fn title_index_at_base(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        state_id: &str,
        block_id: &str,
    ) -> Result<Arc<TitleIndex>, ReadError> {
        let at = BlockPoint::new(view.unwrap_or(&wiki.default_view), state_id, block_id);
        let whole = self.index_at(wiki, &at)?;
        self.titles_without_hidden(wiki, &at, whole, &self.request_budget())
    }

    /// [`ReadService::knowledge_index`] of a tip that was already read: the index of exactly that state, whatever the
    /// view has moved to since (a comparison keys what it derives by the tips it read, and so reads their indexes; a
    /// claim page reads its view's tip once and everything it shows is of that tip, handoff 005 K23). **Only a tip**: the
    /// content of a view's tip cannot be hidden. The index of any other block is [`ReadService::knowledge_index_at_base`].
    pub fn knowledge_at(
        &self,
        wiki: &WikiRecord,
        tip: &Tip,
    ) -> Result<Arc<KnowledgeIndex>, ReadError> {
        self.knowledge_of(wiki, tip)
    }

    /// The knowledge index of the state `tip` names, **unchecked**: for a tip, or for a block the caller then passes the one reader.
    fn knowledge_of(
        &self,
        wiki: &WikiRecord,
        tip: &impl Place,
    ) -> Result<Arc<KnowledgeIndex>, ReadError> {
        let titles = self.index_at(wiki, tip)?;
        if let Some(k) = self.remembered_knowledge(&wiki.id, tip.state_id()) {
            return Ok(k);
        }
        if let Some(k) = self.stored_knowledge(wiki, tip) {
            return Ok(k);
        }
        let lock = self.build_lock(&wiki.id);
        let _building = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(k) = self.remembered_knowledge(&wiki.id, tip.state_id()) {
            return Ok(k);
        }
        if let Some(k) = self.stored_knowledge(wiki, tip) {
            return Ok(k);
        }
        let rows = self.with_tree(wiki, tip, |root| {
            knowledge_index::build(
                root,
                titles.entries(),
                self.config.index_max_files,
                self.config.page_max_bytes,
            )
            .map_err(|e| match e {
                crate::knowledge::TreeError::Io(e) => ReadError::CouldNotBeReadNow(Cause::Scratch(
                    format!("reading the extracted knowledge files: {e}"),
                )),
                bound => ReadError::CouldNotBeReadNow(Cause::IndexBounds(bound.to_string())),
            })
        })?;
        Ok(self.keep_knowledge(wiki, tip, rows))
    }

    /// Store a built knowledge index and hold it in memory.
    fn keep_knowledge(
        &self,
        wiki: &WikiRecord,
        tip: &impl Place,
        rows: KnowledgeRows,
    ) -> Arc<KnowledgeIndex> {
        if self
            .derived
            .put_knowledge_index(
                &wiki.id,
                tip.state_id(),
                &rows,
                inklkunn_store::record::now_secs(),
            )
            .is_err()
        {
            self.store_failures.fetch_add(1, Ordering::Relaxed);
        }
        self.hold_knowledge(
            &wiki.id,
            KnowledgeIndex::new(tip.state_id().to_owned(), rows),
        )
    }

    /// Hold a knowledge index in memory (the newest [`MAX_MEMORY_INDEXES`] over all wikis).
    fn hold_knowledge(&self, wiki: &WikiId, index: KnowledgeIndex) -> Arc<KnowledgeIndex> {
        let index = Arc::new(index);
        let mut held = self
            .knowledge
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        held.retain(|(w, k)| !(w == wiki && k.tip() == index.tip()));
        held.push((wiki.clone(), Arc::clone(&index)));
        let excess = held.len().saturating_sub(MAX_MEMORY_INDEXES);
        held.drain(..excess);
        index
    }

    fn remembered_knowledge(&self, wiki: &WikiId, tip: &str) -> Option<Arc<KnowledgeIndex>> {
        if self.is_paused(wiki) {
            return None;
        }
        self.knowledge
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|(w, k)| w == wiki && k.tip() == tip)
            .map(|(_, k)| Arc::clone(k))
    }

    /// The knowledge index the derived store has for the tip, put in memory. A store that cannot answer is a miss.
    fn stored_knowledge(&self, wiki: &WikiRecord, tip: &impl Place) -> Option<Arc<KnowledgeIndex>> {
        match self.derived.knowledge_index(&wiki.id, tip.state_id()) {
            Ok(Some(rows)) => Some(self.hold_knowledge(
                &wiki.id,
                KnowledgeIndex::new(tip.state_id().to_owned(), rows),
            )),
            Ok(None) => None,
            Err(_) => {
                self.store_failures.fetch_add(1, Ordering::Relaxed);
                None
            }
        }
    }

    /// Where `title` leads at the view's tip, without reading the page.
    pub fn lookup(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        title: &str,
    ) -> Result<Lookup, ReadError> {
        title_to_path(title).map_err(ReadError::InvalidTitle)?;
        Ok(self.title_index(wiki, view)?.lookup(title))
    }

    /// The page titled `title` at the view's tip, rendered for `presentation`: from the cache when it is
    /// there (no prikk call while the tip is held), else read, parsed, resolved, rendered and sanitized.
    pub fn page(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        title: &str,
        presentation: &dyn Presentation,
    ) -> Result<PageOutcome, ReadError> {
        // A title that cannot name a page is refused here, before anything else sees it.
        title_to_path(title).map_err(ReadError::InvalidTitle)?;
        let tip = self.tip(wiki, view)?;
        let index = self.index_at(wiki, &tip)?;
        let found = match index.lookup(title) {
            Lookup::Found(found) => found,
            Lookup::Missing => {
                return Ok(PageOutcome::Missing {
                    title: title.trim().to_owned(),
                });
            }
            Lookup::Ambiguous { candidates } => return Ok(PageOutcome::Ambiguous { candidates }),
            Lookup::BrokenRedirect { from, problem } => {
                return Ok(PageOutcome::BrokenRedirect { from, problem });
            }
        };
        if let Some(problem) = found.entry.problem.as_deref() {
            return Err(ReadError::PageUnreadable(match problem {
                "not-utf8" => PageProblem::NotUtf8,
                "frontmatter-too-long" => PageProblem::FrontmatterTooLong,
                _ => PageProblem::Frontmatter("the frontmatter is not readable".to_owned()),
            }));
        }
        let presentation_key = self.page_cache_key(wiki, presentation, index.interwiki())?;
        let key = PageKey {
            wiki: &wiki.id,
            tip: tip.state_id(),
            path: &found.entry.path,
            lang: presentation.lang(),
            presentation: &presentation_key,
        };
        // A cache that cannot be read is a miss.
        let cached = self.derived.page(&key).unwrap_or_else(|_| {
            self.store_failures.fetch_add(1, Ordering::Relaxed);
            None
        });
        let (row, from_cache) = match cached {
            Some(row) => (row, true),
            None => {
                let (row, provisional) =
                    self.render(wiki, &tip, &index, &found.entry, presentation)?;
                // A page that says of an image what the next view will not say is shown and not kept, and neither is one whose
                // addresses are good only for a while (a signed address, RFC 011 D-4).
                if !provisional
                    && presentation.keeps_pages()
                    && self.derived.put_page(&key, &row).is_err()
                {
                    self.store_failures.fetch_add(1, Ordering::Relaxed);
                }
                (row, false)
            }
        };
        Ok(PageOutcome::Found(Box::new(PageView {
            at: ReadAt::Tip(tip),
            path: found.entry.path,
            // The text came out of a database or a renderer; it goes out through the sanitizer either way.
            html: self.sanitizer.clean(&row.html),
            meta: row.meta,
            toc: row.toc,
            links: row.links,
            redirected_from: found.redirected_from,
            via: found.via,
            cached: from_cache,
            stale: false,
        })))
    }

    /// The page titled `title` as this server last had it, **without asking prikk anything**, for a surface that
    /// has just been told prikk is busy or unavailable (external design OP-03, internal design CON-5). It is the
    /// page of the last tip this process saw, from the title index and the page cache, and only if both are
    /// there: a miss is never rendered from nothing. The view carries [`PageView::stale`].
    pub fn stale_page(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        title: &str,
        presentation: &dyn Presentation,
    ) -> Option<PageView> {
        title_to_path(title).ok()?;
        let view = view.unwrap_or(&wiki.default_view);
        let state_id = self.tips.last_known(&wiki.id, view)?;
        // The stored row's pages, with **the map this process last had for the wiki** (it asks prikk nothing, so it cannot ask for the
        // default tip's: a page cached under another map is not found, and there is no stale page for it).
        let index = self
            .remembered(&wiki.id, &state_id)
            .or_else(|| self.stored_pages(wiki, &state_id).map(Arc::new))?;
        let index = index
            .as_ref()
            .clone()
            .with_shared_interwiki(self.last_known_interwiki(&wiki.id));
        let Lookup::Found(found) = index.lookup(title) else {
            return None;
        };
        if found.entry.problem.is_some() {
            return None;
        }
        let presentation_key = self
            .page_cache_key(wiki, presentation, index.interwiki())
            .ok()?;
        let key = PageKey {
            wiki: &wiki.id,
            tip: &state_id,
            path: &found.entry.path,
            lang: presentation.lang(),
            presentation: &presentation_key,
        };
        let row = self.derived.page(&key).ok().flatten()?;
        Some(PageView {
            at: ReadAt::Tip(Tip::unpinned(view, &state_id)),
            path: found.entry.path,
            html: self.sanitizer.clean(&row.html),
            meta: row.meta,
            toc: row.toc,
            links: row.links,
            redirected_from: found.redirected_from,
            via: found.via,
            cached: true,
            stale: true,
        })
    }

    // ------------------------------------------------------------------------------------ rendering

    /// The presentation part of a page's cache key: [`cache_presentation`], and, for a presentation that writes attachments' addresses,
    /// **what moderation had hidden when the page was written** (the newest event of the moderation log). A hide or an unhide of a file
    /// moves no tip, and the next view must show the tombstone or the image (INV-5): a page written before it is another key.
    fn page_cache_key(
        &self,
        wiki: &WikiRecord,
        presentation: &dyn Presentation,
        interwiki: &Interwiki,
    ) -> Result<String, ReadError> {
        let mut key = cache_presentation(presentation, interwiki);
        if presentation.shows_attachments() {
            key.push_str("|h");
            key.push_str(&self.moderation_head(wiki)?.unwrap_or_default());
        }
        Ok(key)
    }

    /// Read, parse, resolve, render and sanitize one page. The second value is whether the page is **provisional**: it says of an image
    /// what the next view will not say (see [`ReadService::render_text`]), so it is not kept.
    fn render(
        &self,
        wiki: &WikiRecord,
        tip: &Tip,
        index: &TitleIndex,
        entry: &IndexEntry,
        presentation: &dyn Presentation,
    ) -> Result<(DerivedPage, bool), ReadError> {
        let text = self
            .read_text(wiki, tip, &entry.path)?
            .ok_or(ReadError::PageUnreadable(PageProblem::NotUtf8))?;
        // An included page of a tip is read at the tip: its content cannot be hidden.
        let included = |e: &IndexEntry| self.read_text(wiki, tip, &e.path);
        // An image of the page is what the tip holds of its file, decided without reading it (RFC 011 D-3).
        let budget = self.request_budget();
        let embeds = |path: &str| self.embed_at_tip(wiki, tip, path, &budget);
        self.render_text(index, entry, presentation, &text, &included, Some(&embeds))
    }

    /// Parse, resolve, render and sanitize the source `text` of the page `entry`; `included` reads the page an embed names, **at
    /// the place the page is read at** (a tip: unchecked; any other block: through the one reader, handoff G-T4, correction J-3);
    /// `embeds` decides what an image of the page is **at the place the page is read at** (RFC 011 D-3), from what is known of the
    /// file and never from its bytes. The second value is whether a note was written that the next view will not write (a file not
    /// checked yet; an older version whose index could not decide): **such a page is not kept**.
    fn render_text(
        &self,
        index: &TitleIndex,
        entry: &IndexEntry,
        presentation: &dyn Presentation,
        text: &str,
        included: links::BodyReader<'_>,
        embeds: Option<links::EmbedDecider<'_>>,
    ) -> Result<(DerivedPage, bool), ReadError> {
        let page = Page::parse(text).map_err(|ParseError::Frontmatter(e)| {
            ReadError::PageUnreadable(PageProblem::Frontmatter(e.to_string()))
        })?;
        let links = PageLinks::new(index, presentation, &entry.path, included).with_embeds(embeds);
        // The author's raw HTML is escaped to text while the profile declares no subset; with one, it goes on
        // to the sanitizer, whose allowlist is exactly that subset (RFC 003 D-3).
        let author_html = author_html_for(HTML_SUBSET);
        let rendered = render_page_with(
            Some((&entry.path, &entry.title)),
            &page.body,
            &links,
            ScanOptions::default(),
            RenderOptions {
                author_html,
                demote_headings: HEADING_DEMOTION,
                id_prefix: HEADING_ID_PREFIX,
            },
        );
        // A page rendered around an included page that could not be read is not a page to keep.
        if let Some(failure) = links.take_failure() {
            return Err(failure);
        }
        let html = self.sanitizer.clean(&rendered.unsanitized_html);
        let md = &page.metadata;
        let provisional = links.is_provisional();
        Ok((
            DerivedPage {
                html: html.as_str().to_owned(),
                meta: DerivedMeta {
                    title: entry.title.clone(),
                    id: md.id.clone(),
                    kind: md.kind.clone(),
                    status: md.status.clone(),
                    lang: md.lang.clone(),
                    license: md.license.clone(),
                    description: md.description.clone(),
                    tags: md.tags.clone(),
                    aliases: md.aliases.clone(),
                },
                links: links.into_links(rendered.transcluded),
                toc: rendered
                    .toc
                    .into_iter()
                    .map(|t| DerivedHeading {
                        level: t.level,
                        id: t.id,
                        text: t.text,
                    })
                    .collect(),
                computed_at: inklkunn_store::record::now_secs(),
            },
            provisional,
        ))
    }

    /// A page's source at the tip as text: `Ok(None)` when it is not UTF-8 (a content problem), an error when
    /// prikk could not be asked.
    fn read_text(
        &self,
        wiki: &WikiRecord,
        tip: &Tip,
        path: &str,
    ) -> Result<Option<String>, ReadError> {
        let bytes = self.bytes_at_tip(wiki, tip, path)?;
        Ok(String::from_utf8(bytes).ok())
    }

    // ------------------------------------------------------------------------------------ the index

    /// The title index of the state `tip` names, **with the wiki's interwiki map** (correction W-4): the pages are those of the
    /// state (from memory, else the derived store, else built from one extract) and the map is the one of the default view's tip,
    /// read once per default tip ([`ReadService::interwiki`]) and put on a copy of the index that shares its pages. So an
    /// alternative view, a permalink and a page resolve `[[gh:…]]` the same way, and an index held in memory never holds a map that
    /// the default tip has since replaced.
    fn index_at(&self, wiki: &WikiRecord, tip: &impl Place) -> Result<Arc<TitleIndex>, ReadError> {
        let pages = self.pages_index_at(wiki, tip)?;
        // The default view's own tip is the tip the map is read at: no second ask for it. Any other place asks for the default tip.
        let map = match tip.as_tip().filter(|t| t.view() == wiki.default_view) {
            Some(default_tip) => self.interwiki_at(wiki, default_tip)?,
            None => self.interwiki(wiki)?,
        };
        Ok(Arc::new(pages.as_ref().clone().with_shared_interwiki(map)))
    }

    /// The pages of the state `tip` names, with no map: what is held and stored. **Never handed out as an index**: it resolves
    /// no interwiki link.
    fn pages_index_at(
        &self,
        wiki: &WikiRecord,
        tip: &impl Place,
    ) -> Result<Arc<TitleIndex>, ReadError> {
        if let Some(index) = self.remembered(&wiki.id, tip.state_id()) {
            return Ok(index);
        }
        if let Some(index) = self.stored_index(wiki, tip) {
            return Ok(index);
        }
        // One build per wiki at a time. Whoever waited for the lock finds the index already there.
        let lock = self.build_lock(&wiki.id);
        let _building = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(index) = self.remembered(&wiki.id, tip.state_id()) {
            return Ok(index);
        }
        if let Some(index) = self.stored_index(wiki, tip) {
            return Ok(index);
        }
        if let Some(refusal) = self.recently_refused(&wiki.id, tip.state_id()) {
            return Err(refusal);
        }
        let (entries, knowledge, in_tree) = match self.build_entries(wiki, tip) {
            Ok(built) => built,
            Err(e) => {
                self.note_refusal(&wiki.id, tip.state_id(), &e);
                return Err(e);
            }
        };
        // The knowledge index came out of the same extract. One that could not be built (the bounds) costs the
        // knowledge views and never a page: it is asked for again, and refused again, by `knowledge_index`.
        if let Some(rows) = knowledge {
            self.keep_knowledge(wiki, tip, rows);
        }
        // The extract of the default view's tip holds the wiki's map: kept, so that the one extract answers it too and no listing of
        // `governance/` is asked for (the map of any other place is the default tip's, never the extract's).
        if let Some(default_tip) = tip.as_tip().filter(|t| t.view() == wiki.default_view) {
            self.hold_interwiki(&wiki.id, default_tip.state_id(), in_tree);
        }
        if self
            .derived
            .put_title_index(
                &wiki.id,
                tip.state_id(),
                &entries,
                inklkunn_store::record::now_secs(),
            )
            .is_err()
        {
            self.store_failures.fetch_add(1, Ordering::Relaxed);
        }
        let index = Arc::new(TitleIndex::new(tip.state_id().to_owned(), entries));
        self.remember(&wiki.id, &index);
        self.forget_the_past(wiki);
        Ok(index)
    }

    /// The refusal an index build met at this tip within the hold of a tip, if it did.
    fn recently_refused(&self, wiki: &WikiId, tip: &str) -> Option<ReadError> {
        let refused = self
            .refused_builds
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        refused
            .get(wiki)
            .filter(|(at, seen_tip, _)| seen_tip == tip && at.elapsed() < self.config.tip_ttl)
            .map(|(_, _, e)| e.clone())
    }

    /// Remember a refusal that asking again will not change: the checkpoint record's, and the bounds'. A
    /// timeout, a busy server or a failed spawn is tried again by the next request.
    fn note_refusal(&self, wiki: &WikiId, tip: &str, e: &ReadError) {
        let lasting = matches!(
            e,
            ReadError::CouldNotBeReadNow(
                Cause::CheckpointNotRecorded { .. }
                    | Cause::CheckpointUnavailable { .. }
                    | Cause::IndexBounds(_)
            )
        );
        if lasting {
            self.refused_builds
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(wiki.clone(), (Instant::now(), tip.to_owned(), e.clone()));
        }
    }

    fn remembered(&self, wiki: &WikiId, tip: &str) -> Option<Arc<TitleIndex>> {
        if self.is_paused(wiki) {
            return None;
        }
        let held = self.indexes.lock().unwrap_or_else(PoisonError::into_inner);
        held.iter()
            .find(|(w, ix)| w == wiki && ix.tip() == tip)
            .map(|(_, ix)| Arc::clone(ix))
    }

    fn remember(&self, wiki: &WikiId, index: &Arc<TitleIndex>) {
        let mut held = self.indexes.lock().unwrap_or_else(PoisonError::into_inner);
        held.retain(|(w, ix)| !(w == wiki && ix.tip() == index.tip()));
        held.push((wiki.clone(), Arc::clone(index)));
        let excess = held.len().saturating_sub(MAX_MEMORY_INDEXES);
        held.drain(..excess);
    }

    /// The index the derived store has for the tip, put in memory. A store that cannot answer is a miss. **The row serves every
    /// state**: it holds the pages, and the interwiki map is the wiki's and is applied beside it ([`ReadService::index_at`]).
    fn stored_index(&self, wiki: &WikiRecord, tip: &impl Place) -> Option<Arc<TitleIndex>> {
        let pages = self.stored_pages(wiki, tip.state_id())?;
        let index = Arc::new(pages);
        self.remember(&wiki.id, &index);
        Some(index)
    }

    /// The pages of the tip's stored index, **with no map and not put in memory**: what a lookup of a title needs, and all that
    /// [`ReadService::stale_page`] may use, which asks prikk nothing.
    fn stored_pages(&self, wiki: &WikiRecord, state_id: &str) -> Option<TitleIndex> {
        match self.derived.title_index(&wiki.id, state_id) {
            Ok(Some(entries)) => Some(TitleIndex::new(state_id.to_owned(), entries)),
            Ok(None) => None,
            Err(_) => {
                self.store_failures.fetch_add(1, Ordering::Relaxed);
                None
            }
        }
    }

    fn build_lock(&self, wiki: &WikiId) -> Arc<Mutex<()>> {
        let mut builds = self.builds.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(builds.entry(wiki.clone()).or_default())
    }

    /// After a tip moved: keep the cache of the tips the wiki has now and drop the rest.
    fn forget_the_past(&self, wiki: &WikiRecord) {
        let keep = self.tips.current_tips(&wiki.id);
        if keep.is_empty() {
            return;
        }
        if self.derived.retain_tips(&wiki.id, &keep).is_err() {
            self.store_failures.fetch_add(1, Ordering::Relaxed);
        }
        self.indexes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(w, ix)| *w != wiki.id || keep.iter().any(|t| t == ix.tip()));
        self.knowledge
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(w, k)| *w != wiki.id || keep.iter().any(|t| t == k.tip()));
    }

    /// One `extract` of the tip into the wiki's scratch directory, read, and the directory removed: the title
    /// index's entries and, from the same tree, the knowledge index's rows (`None` when they could not be read) and the interwiki map
    /// the tree has (**the map of this tree, which is the wiki's only when the tree is the default view's tip**).
    fn build_entries(
        &self,
        wiki: &WikiRecord,
        tip: &impl Place,
    ) -> Result<(Vec<IndexEntry>, Option<KnowledgeRows>, Interwiki), ReadError> {
        self.with_tree(wiki, tip, |root| {
            let entries =
                entries_from_tree(root, self.config.index_max_files).map_err(|e| match e {
                    TreeError::TooManyEntries(n) => ReadError::CouldNotBeReadNow(
                        Cause::IndexBounds(format!("more than {n} entries under `pages/`")),
                    ),
                    TreeError::Io(e) => ReadError::CouldNotBeReadNow(Cause::Scratch(format!(
                        "reading the extracted tree: {e}"
                    ))),
                })?;
            let knowledge = knowledge_index::build(
                root,
                &entries,
                self.config.index_max_files,
                self.config.page_max_bytes,
            )
            .ok();
            Ok((entries, knowledge, interwiki_in_tree(root)))
        })
    }

    /// Run `work` over **one extract of the tip** in the wiki's scratch directory, and remove the directory
    /// whatever came of it (the caller holds the wiki's build lock, which orders the extracts of this service; other
    /// services, in this process or in others, extract into the same directory under names of their own, and the
    /// sweep removes only an extract whose lock no one holds: see `scratch`).
    ///
    /// The extract must still be there when `work` is done: a root that has vanished means `work` read a tree that
    /// something removed, and what it found (a `pages/` that is not there reads as no pages) is no answer. It is
    /// **could not be read now**, never an empty tree (K51).
    fn with_tree<R>(
        &self,
        wiki: &WikiRecord,
        tip: &impl Place,
        work: impl FnOnce(&Path) -> Result<R, ReadError>,
    ) -> Result<R, ReadError> {
        let scratch_error = |what: &str, e: std::io::Error| {
            ReadError::CouldNotBeReadNow(Cause::Scratch(format!("{what}: {e}")))
        };
        let repo = self.layout.repo_dir(&wiki.id);
        let scratch = self.layout.scratch_dir(&wiki.id);
        std::fs::create_dir_all(&scratch)
            .map_err(|e| scratch_error("creating the scratch directory", e))?;
        // What no process holds goes (a live extract's lock is held, in this process or another); this extract's name
        // is claimed with its lock before anything is made.
        let extract = Extract::begin(&scratch)
            .map_err(|e| scratch_error("claiming an extract in the scratch directory", e))?;
        let bounds = ExtractBounds {
            max_bytes: Some(self.config.index_max_bytes),
            max_files: Some(self.config.index_max_files),
        };
        let extracted = self
            .storage
            .materialize(
                &repo,
                &Point::Block(tip.block_id().to_owned()),
                &scratch,
                extract.name(),
                bounds,
            )
            .map_err(|e| self.storage_error(wiki, e));
        let root = extract.root();
        match extracted {
            Ok(_) => work(&root).and_then(|done| {
                // A held lock keeps every sweep off the extract; if the root is gone anyway, `work` read what was left.
                if std::fs::symlink_metadata(&root).is_ok_and(|m| m.is_dir()) {
                    Ok(done)
                } else {
                    Err(scratch_error(
                        "the extracted tree was removed while it was read",
                        std::io::Error::from(std::io::ErrorKind::NotFound),
                    ))
                }
            }),
            Err(e) => Err(e),
        }
        // `extract` goes here: the directory, then the lock file, then the lock. A directory that will not go stays,
        // its lock free, until another build sweeps it; what was read is good.
    }

    /// Run `work` over one extract of the block `at` of the wiki (not necessarily the tip this service holds:
    /// the acceptance judges the tip it has just read), under the wiki's build lock so that it never meets another
    /// extract of the wiki in the scratch directory. **Unchecked: the whole tree of the block is `work`'s**, so only the write path
    /// asks it (the judgement of what an acceptance would write, which reports rules and paths and serves no text); the scan
    /// of the sources lists each caller with its reason (handoff G-T4, correction J-3).
    pub(crate) fn with_block_tree<R>(
        &self,
        wiki: &WikiRecord,
        at: &BlockPoint,
        work: impl FnOnce(&Path, &ReadConfig) -> R,
    ) -> Result<R, ReadError> {
        let lock = self.build_lock(&wiki.id);
        let _building = lock.lock().unwrap_or_else(PoisonError::into_inner);
        self.with_tree(wiki, at, |root| Ok(work(root, &self.config)))
    }

    // ------------------------------------------------------------------------------------ errors

    /// A prikk outcome as the read path's: a refusal for want of the checkpoint record is named and flags
    /// the wiki for the refresh; everything else is *could not be read now* with the outcome kept.
    fn storage_error(&self, wiki: &WikiRecord, e: StorageError) -> ReadError {
        if let StorageError::Refused {
            kind: Some(kind),
            reason,
            ..
        } = &e
            && kind.as_str() == "no-checkpoint-in-reach"
        {
            return ReadError::CouldNotBeReadNow(match reason.as_deref() {
                Some("not-recorded") => {
                    let asked = self
                        .wikis
                        .request_checkpoint_refresh(&wiki.id, inklkunn_store::record::now_secs())
                        .is_ok();
                    if !asked {
                        self.store_failures.fetch_add(1, Ordering::Relaxed);
                    }
                    Cause::CheckpointNotRecorded {
                        refresh_requested: asked,
                    }
                }
                other => Cause::CheckpointUnavailable {
                    reason: other.unwrap_or("none given").to_owned(),
                },
            });
        }
        if let StorageError::Refused {
            kind: Some(kind), ..
        } = &e
            && matches!(kind.as_str(), "over-max-bytes" | "over-max-files")
        {
            return ReadError::CouldNotBeReadNow(Cause::IndexBounds(format!(
                "prikk refused the whole tip (`{kind}`)"
            )));
        }
        ReadError::CouldNotBeReadNow(Cause::Storage(e))
    }
}

#[cfg(test)]
mod tests;
