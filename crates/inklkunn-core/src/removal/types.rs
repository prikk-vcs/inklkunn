//! What a plan holds: the refusals, the lists, the counts. **Ids, counts, categories, dates and line numbers only**: no value of
//! this module is a content, a path or a name.

use inklkunn_store::{HiddenItemKind, HiddenParts, ReasonCategory, WikiId};

/// A change as the plan names it: where it is and its number there (kept by the rebuild).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    /// The change's block id now.
    pub block: String,
    /// A view that holds it (the first, by name).
    pub view: String,
    /// Its number in that view.
    pub number: u64,
}

impl Place {
    /// **No change of the history**: a copy of a message the store keeps of an act that did not seal one.
    pub fn copy() -> Self {
        Place {
            block: String::new(),
            view: String::new(),
            number: 0,
        }
    }
}

/// A later (or earlier) revision that holds the removed text: it refuses the run unless hidden by an act the run names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    /// The removed change whose text it holds.
    pub removed: Place,
    /// The revision that holds it.
    pub holder: Place,
    /// The act that hides the holder, when another act than those named does.
    pub hidden_by: Option<String>,
    /// The holder is the tip of a page in an open view: it cannot be hidden until a proposal changes the tip (RFC 006 D-8).
    pub at_open_tip: bool,
    /// The holder **is hidden already**, but not in the way that settles this (a hide of another file of the change, of its summary
    /// or its author only).
    pub hidden_other: bool,
}

/// Why a plan refuses, each with the way forward. **The sentence names an id, a number or a category, never a text.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// An imported author's name that no change of the history carries (nothing removes what was not found).
    NameNotFound,
    /// An act id the wiki's moderation log does not have.
    NoSuchAct(String),
    /// An act that no longer stands.
    NotInForce(String),
    /// An act with an appeal open on one of its hides.
    OpenAppeal(String),
    /// The repository holds history received from another wiki (`remotes/…`).
    Received(String),
    /// A hidden change that is in no view.
    NotInHistory {
        /// The act.
        act: String,
        /// The change.
        block: String,
    },
    /// A block whose message the strict parser refuses.
    UnreadableMessage(String),
    /// A copy of a message the store holds (a failed acceptance's intent, a rebuild's block, a system act) that the strict parser refuses: the
    /// copy keeps the account's id where it names one, and what was not read was not searched (RM-Q1). Named by table and key.
    UnreadableCopy(String),
    /// A block no record of this service explains.
    NotSealedHere(String),
    /// The history cannot be read whole: which way, with ids only.
    HistoryUnreadable(super::history::Unreadable),
    /// A change made an operation inklkunn never writes (a permission, a link): a rebuild would leave it out.
    OpaqueChange(String),
    /// An act hides a file of a change that the change did not write.
    HideNotWritten {
        /// The act.
        act: String,
        /// The change.
        block: String,
    },
    /// A file an act hides, which its change wrote, reads as missing in the repository.
    RevisionMissing {
        /// The act.
        act: String,
        /// The change.
        block: String,
    },
    /// The views' logs cannot be made again entry for entry (the view, or `None` where the views are not a forest the rebuild can
    /// walk): a removal of the wiki is not possible yet.
    ViewLogs(Option<String>),
    /// An item of the store an act hides, of which the store holds no row.
    ItemNotFound {
        /// The act.
        act: String,
        /// What kind of item.
        kind: HiddenItemKind,
        /// Its id.
        item: String,
    },
    /// The wiki is flagged for recovery.
    Flagged,
    /// A key retirement is unfinished.
    UnfinishedRetirement,
    /// A removal of this wiki is unfinished (its act id).
    UnfinishedRemoval(String),
    /// The repository's format marker (`.prikk/FORMAT`) is missing or is not a number: a new repository in a format nobody told is
    /// never made.
    FormatUnknown,
    /// The repository's format is one the running prikk cannot make ([`super::plan::MADE_FORMATS`]): below 8 and the prikk is 0.62.0 or
    /// later, or above 10 (11, which only `format upgrade --to 11` makes) and any prikk. A new repository cannot be built in it.
    FormatNotMade {
        /// The repository's format.
        old: u64,
    },
    /// The repository format this prikk makes is not the repository's.
    Format {
        /// The repository's format.
        old: u64,
        /// The format the running prikk makes.
        made: u64,
    },
    /// A revision holds the removed text.
    Holder(Holder),
    /// A proposal revision an act hides cannot be measured: what it is measured against (the revision before it, or the page at its
    /// base) could not be read (RM-J2).
    RevisionBaseUnreadable {
        /// The act.
        act: String,
        /// The revision, as `<proposal>:<number>`.
        revision: String,
    },
    /// A file an act hides, which its change wrote, could not be read (prikk could not answer, or it is larger than a removal reads).
    RemovedUnreadable {
        /// The act.
        act: String,
        /// The change.
        block: String,
    },
    /// A cell of the store that holds removed text, which the run cannot rewrite: it is not in the shape the service writes it in.
    CellUnreadable {
        /// The table.
        table: &'static str,
        /// The column.
        column: &'static str,
        /// The row's key (ids and numbers).
        key: Vec<String>,
    },
    /// A revision that cannot be traced or checked: the claim cannot rest on an unchecked place.
    Unchecked {
        /// The change.
        place: Place,
        /// In a few fixed words.
        why: &'static str,
    },
    /// An open proposal holds the removed text.
    OpenProposal {
        /// The proposal.
        proposal: String,
        /// The removed change or item whose text it holds.
        removed: String,
    },
}

impl Refusal {
    /// Does this refusal say that the wiki **may hold a name unseen, or may still receive one**? (RM-P1) Written as an exhaustive `match`: a new
    /// refusal is classed when it is added, and each class has its reason.
    pub fn may_hold_or_receive_a_name(&self) -> bool {
        match self {
            // A change may still be sealed, or a rewrite is half done: a name may arrive or be held in what is not finished.
            Refusal::Flagged | Refusal::UnfinishedRetirement | Refusal::UnfinishedRemoval(_) => {
                true
            }
            // What was not read was not searched: a name may be in it.
            Refusal::UnreadableMessage(_)
            | Refusal::UnreadableCopy(_)
            | Refusal::HistoryUnreadable(_) => true,
            // History from another wiki, which this one does not rebuild and may name anyone.
            Refusal::Received(_) => true,
            // The wiki cannot be **rebuilt**: it is no word about a name, and a wiki that names no one is not rebuilt.
            Refusal::OpaqueChange(_)
            | Refusal::ViewLogs(_)
            | Refusal::NotSealedHere(_)
            | Refusal::FormatUnknown
            | Refusal::FormatNotMade { .. }
            | Refusal::Format { .. } => false,
            // About the hides an act asks for (the deletion of an account names none): nothing about a name arriving.
            Refusal::NameNotFound
            | Refusal::NoSuchAct(_)
            | Refusal::NotInForce(_)
            | Refusal::OpenAppeal(_)
            | Refusal::NotInHistory { .. }
            | Refusal::HideNotWritten { .. }
            | Refusal::RevisionMissing { .. }
            | Refusal::ItemNotFound { .. }
            | Refusal::Holder(_)
            | Refusal::RevisionBaseUnreadable { .. }
            | Refusal::RemovedUnreadable { .. }
            | Refusal::CellUnreadable { .. }
            | Refusal::Unchecked { .. }
            | Refusal::OpenProposal { .. } => false,
        }
    }
}

/// Where a string was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StringPlace {
    /// The message of a change.
    Message(Place),
    /// A page at a view's tip.
    Tip(Place),
    /// A cell of the store.
    Cell {
        /// The table.
        table: &'static str,
        /// The column.
        column: &'static str,
        /// The row's key.
        key: Vec<String>,
    },
}

/// A removed summary or name found as a string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringHit {
    /// `summary` or `name`.
    pub what: &'static str,
    /// The removed change it is of.
    pub of: Place,
    /// Where it was found.
    pub at: StringPlace,
}

/// A change that holds part of a removed text, listed for the operator to judge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Partial {
    /// The removed change.
    pub removed: Place,
    /// The change that holds a part of it.
    pub holder: Place,
    /// The numbers of the lines, in the removed revision, that it holds whole (`near` false) or a run of words of (`near`).
    pub lines: Vec<u32>,
    /// A run of words, not the whole line.
    pub near: bool,
}

/// A cell of the store that holds removed text, and what the run does with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellHit {
    /// The table.
    pub table: &'static str,
    /// The column.
    pub column: &'static str,
    /// The row's key.
    pub key: Vec<String>,
    /// The run redacts it (a holder in a closed proposal, a draft or any row that is no proposal's, or a string); otherwise it is
    /// listed only (a part of the removed text, or a string in an open proposal's words).
    pub redacted: bool,
    /// The removed line numbers it holds, when it holds lines.
    pub lines: Vec<u32>,
    /// The cell is one of an item an act hides, redacted whole for the part the act hid (RM-H1), not by line.
    pub whole: bool,
    /// The cell is one of an item an act hides and **holds nothing of it already** (RM-K1): an earlier removal redacted it, or it
    /// never had text (a revision that only deleted pages). It is listed as already removed, never counted as redacted, and the
    /// run writes nothing to it (the store refuses a redaction that changes nothing).
    pub already: bool,
}

/// What the removal does with the link from a hidden store item to its author's account (RFC 013 D-1, D-8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorLink {
    /// The act did not hide the author, or the item is a change of the history (its author is in the history, rebuilt).
    NotInQuestion,
    /// The act hid the author of a store item: the link is cleared, and the item reads as having no author.
    Cleared,
    /// The act hid the author of a proposal that is still open: the link is kept, because it is whose proposal this is. The text goes;
    /// closing the proposal and planning again clears the link.
    KeptOpen,
    /// The act hid the author, and the link is **already clear** (an earlier removal cleared it): there is nothing to clear, and the act is
    /// not listed as one that does (RM-M12; the store refuses to clear a link that is clear).
    AlreadyClear,
}

/// One act of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActPlan {
    /// The act's id.
    pub act: String,
    /// What kind of item.
    pub kind: HiddenItemKind,
    /// The item's id.
    pub item: String,
    /// The parts removed.
    pub parts: HiddenParts,
    /// Why it was hidden.
    pub category: ReasonCategory,
    /// When (Unix seconds).
    pub at: i64,
    /// How many standing hides it has.
    pub hides: usize,
    /// What happens to the author's link.
    pub author_link: AuthorLink,
    /// The proposal whose link is the one cleared **when the item is a change of the history** whose author was hidden: the proposal whose
    /// acceptance made the change (RM-M1: its page names the proposer, as the change did). `None` for any other item.
    pub via_proposal: Option<String>,
    /// **The changes of the history this act reaches through an acceptance** (RM-N1): for a hide of a proposal's revision, the changes the
    /// proposal was accepted as, from which the hidden part is taken out as well as from the store. Empty for any other item and for a
    /// proposal that was never accepted.
    pub accepted_as: Vec<String>,
}

/// A view the rebuild will make again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewPlan {
    /// The view.
    pub name: String,
    /// It is closed and will be closed again, after its own replay and every `branch create` from it.
    pub closed: bool,
    /// It is the repository's current branch.
    pub current: bool,
    /// Its changes.
    pub changes: usize,
}

/// What the rebuild would do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RebuildPlan {
    /// How many changes are rebuilt (every one: each gets a new id).
    pub changes: usize,
    /// The changes the removal leaves with no effect, by place.
    pub no_effect: Vec<Place>,
    /// The views.
    pub views: Vec<ViewPlan>,
    /// Proposals, claims and permalinks whose ids move: the store rows that name a block.
    pub proposals_touched: usize,
    /// About how many seconds the wiki takes no changes.
    pub seconds: u64,
    /// The size of the repository now, in bytes: what the new one needs beside it.
    pub bytes: u64,
}

/// The plan of a removal: what it refuses, what it lists, what it would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The wiki.
    pub wiki: WikiId,
    /// The acts named, in the order named.
    pub acts: Vec<ActPlan>,
    /// Everything that refuses the run, each with its way forward.
    pub refusals: Vec<Refusal>,
    /// Changes (and cells) that hold part of the removed text.
    pub partial: Vec<Partial>,
    /// The removed summaries and names found as strings.
    pub strings: Vec<StringHit>,
    /// The store's cells that hold removed text.
    pub cells: Vec<CellHit>,
    /// The rebuild, when a change is rebuilt at all; a removal of the store's items alone rebuilds nothing and changes no id.
    pub rebuild: Option<RebuildPlan>,
    /// The repository's format and the prikk that builds the new one.
    pub format: Option<u64>,
    /// The prikk's version.
    pub prikk: String,
    /// What a deleted account or an imported author's name selects: counts only.
    pub people: PeoplePlan,
    /// Every fact the digest covers, in a fixed order.
    pub facts: Vec<String>,
    /// What the run builds from, which no report prints: the history as read, what is removed, and the texts the store's cells
    /// are redacted against.
    pub inner: Option<Box<Inner>>,
}

/// What a plan keeps for the run (never printed). **It holds the folded imported name** (`needles`) and the texts of cells, so its `Debug`
/// says what it holds in counts and nothing else (RM-M16): a `{:?}` of a plan, in a log or a panic, prints no name.
#[derive(Clone, PartialEq, Eq)]
pub struct Inner {
    /// The history, read whole.
    pub whole: super::history::Whole,
    /// What is removed of it.
    pub removal: super::rebuilt::Removal,
    /// What each change wrote, by digest.
    pub digests: super::rebuilt::Digests,
    /// The lines each removed text added (a page's, a comment's).
    pub removed: Vec<super::measure::RemovedLines>,
    /// The removed summaries and names, folded.
    pub needles: Vec<String>,
    /// The store's cells, as read.
    pub cells: Vec<inklkunn_store::TextCell>,
}

impl std::fmt::Debug for Inner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inner")
            .field("removed", &self.removed.len())
            .field("needles", &self.needles.len())
            .field("cells", &self.cells.len())
            .finish_non_exhaustive()
    }
}

/// What a deleted account or an imported author's name selects of the history (RFC 013 D-9): **counts, never a name**.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PeoplePlan {
    /// The history was read (a plan that stopped before it, for a refusal, says nothing of who is in it).
    pub read: bool,
    /// How many changes name the deleted account, by id, as proposer or acceptor.
    pub account_changes: usize,
    /// How many changes carry the imported author name that was given.
    pub imported_changes: usize,
    /// How many of the store's copies of a message (a failed or unfinished acceptance's intent) name the deleted account by id: **no
    /// change of the history is made of them**, and the name is taken out of each copy in the store (RM-M5).
    pub copies: usize,
}

impl PeoplePlan {
    /// How many changes the selection of people touches.
    pub fn changes(&self) -> usize {
        self.account_changes + self.imported_changes + self.copies
    }
}

impl Plan {
    /// Does this wiki **hold no name and can none arrive** (RM-O1, RM-P1)? The history was read whole, no change of it names the people the
    /// selection names, and **no refusal says that a name may be held unseen or may still arrive**: a recovery flag or an unfinished
    /// removal or retirement (a change may still be sealed, a rewrite may be half done), a message the plan could not read, a history it
    /// could not read whole, history received from another wiki. Those six block.
    ///
    /// **Every other refusal is let through, because it says that the wiki cannot be rebuilt** (a format no prikk makes, a change made with
    /// prikk directly, views whose logs cannot be made again, a block no record explains), or is about a hide an act asked for, and **a wiki
    /// that names no one is not rebuilt**. What keeps a name from arriving in it afterwards is not a refusal of the plan: it is
    /// `begin_acceptance` refusing a deleted proposer, and `Flagged` for anything in flight. The match has no `_` arm: a refusal added
    /// later must be classed here. The one predicate the deletion uses before step 1 (*not named*) and after it (*recorded done*).
    pub fn holds_no_name(&self) -> bool {
        self.people.read
            && self.people.changes() == 0
            && self
                .refusals
                .iter()
                .all(|r| !r.may_hold_or_receive_a_name())
    }

    /// May the run go ahead on this plan? Nothing refuses it, and it removes something.
    pub fn is_runnable(&self) -> bool {
        self.refusals.is_empty() && (!self.acts.is_empty() || self.people.changes() > 0)
    }
}
