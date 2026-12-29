//! What a permanent removal and an account deletion keep in the store, and what the run rewrites there (RFC 013 D-6,
//! D-9; handoff 013 RM-T1; **store version 20, added on demand**: [`crate::sqlite::REMOVAL_VERSION`]).
//!
//! **A store that has no version 20 has nothing of this**: every read answers as for an empty table.
//!
//! **The lists below are the whole of what the rewrite touches and the plan searches.** A column is in one of them, is in
//! a derived table ([`DERIVED_TABLES`], dropped whole and built again) or is named by the schema test as holding
//! neither a block id nor free text; a column added without joining one fails that test.

use std::collections::BTreeMap;

use crate::{AccountId, ProposalId, Result, RevisionContent, WikiId};

/// What a redacted text is replaced by. The invisible separators keep a person's own `removed` apart from it, and a
/// surface that shows it as it is still reads *removed*.
pub const REMOVED_TEXT: &str = "\u{2063}removed\u{2063}";

/// Every column that holds a prikk block id and is **rewritten** to the new id. `tombstones.item_id` holds one only for
/// a page revision. The bases inside [`CONTENT_COLUMNS`] are rewritten as well.
pub const BLOCK_COLUMNS: &[(&str, &str)] = &[
    ("acceptance_results", "block_id"),
    ("acceptances", "policy_block"),
    ("appeals", "decided_block"),
    ("block_seen", "block_id"),
    ("grant_decisions", "policy_block"),
    ("intents", "base_block"),
    ("proposal_decisions", "policy_block"),
    ("proposal_overlaps", "tip_block"),
    ("proposal_rollbacks", "undoes"),
    ("protections", "policy_block"),
    ("restrictions", "policy_block"),
    ("system_act_ends", "block_id"),
    ("system_acts", "base_block"),
    ("tombstones", "item_id"),
    ("tombstones", "policy_block"),
    ("view_acts", "from_block"),
];

/// The columns that hold a proposal's content, a [`RevisionContent`]: free text, and the block of its base.
pub const CONTENT_COLUMNS: &[(&str, &str)] = &[
    ("proposal_drafts", "content"),
    ("proposal_revisions", "content"),
];

/// Every column that holds text a person wrote, or a copy of one (RFC 013 D-2): what the plan searches and the run may
/// redact. [`CONTENT_COLUMNS`] are searched with them.
pub const TEXT_COLUMNS: &[(&str, &str)] = &[
    ("appeals", "decision_reason"),
    ("appeals", "text"),
    ("claim_comments", "body"),
    ("grant_decisions", "reason"),
    ("intents", "message"),
    ("proposal_comments", "anchor"),
    ("proposal_comments", "body"),
    ("proposal_decisions", "body"),
    ("proposal_overlaps", "texts"),
    ("proposal_transitions", "reason"),
    ("proposals", "sources"),
    ("proposals", "summary"),
    ("protections", "reason"),
    ("rebuild_blocks", "message"),
    ("restrictions", "reason"),
    ("system_acts", "message"),
    ("tombstones", "note"),
];

/// The digests that commit to text a removal may take out; rewritten with it, never searched.
pub const DIGEST_COLUMNS: &[(&str, &str)] = &[
    ("acceptances", "digest"),
    ("intents", "message_digest"),
    ("rebuild_blocks", "change_digest"),
    ("system_acts", "digest"),
    ("system_acts", "message_digest"),
];

/// The derived tables of a wiki: dropped whole by the rewrite (with their tips and block ids) and built again from the
/// repository when next asked for (INV-5).
pub const DERIVED_TABLES: &[&str] = &[
    "derived_pages",
    "governance_derived",
    "knowledge_anchors",
    "knowledge_claims",
    "knowledge_invalid",
    "knowledge_links",
    "knowledge_relations",
    "knowledge_sources",
    "knowledge_tips",
    "path_writes",
    "search_docs",
    "search_fts",
    "search_tips",
    "title_index_entries",
    "title_index_tips",
    "write_absent",
    "write_blocks",
    "write_state",
];

/// A message with each `Base:` line naming what `new` says of the block it named. **One definition**: the rebuild seals the message
/// this makes (the act could not know the new ids when it was recorded) and the rewrite keeps a copy of exactly it. A base that
/// `new` does not know is `Err` with that base.
///
/// # Errors
/// The base of a `Base:` line that `new` has no answer for.
pub fn with_new_bases(
    message: &str,
    new: &dyn Fn(&str) -> Option<String>,
) -> std::result::Result<String, String> {
    let mut out = String::with_capacity(message.len());
    for line in message.split_inclusive('\n') {
        let body = line.strip_suffix('\n').unwrap_or(line);
        match body.strip_prefix("Base: ") {
            Some(id) => match new(id.trim()) {
                Some(new) => {
                    out.push_str("Base: ");
                    out.push_str(&new);
                    if line.ends_with('\n') {
                        out.push('\n');
                    }
                }
                None => return Err(id.trim().to_owned()),
            },
            None => out.push_str(line),
        }
    }
    Ok(out)
}

/// The SHA-256 of a message in lower-case hex: the digest an intent and a system act keep of the message they sealed. The one
/// definition: the acceptance's own digest is this, and the rewrite computes it again for the message a rebuild put in its place.
pub fn message_digest(message: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(message.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// One cell of the store that holds text a person wrote, or a copy of one (RFC 013 D-2): what the plan searches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextCell {
    /// The table, one of [`TEXT_COLUMNS`] or [`CONTENT_COLUMNS`].
    pub table: &'static str,
    /// The column.
    pub column: &'static str,
    /// The row's primary key, in the key's column order (as a [`Redaction`] names it).
    pub key: Vec<String>,
    /// The proposal the row belongs to (its own id for a row of `proposals`); `None` for a row of no proposal.
    pub proposal: Option<String>,
    /// The column's own text, as stored: what a redaction of it starts from.
    pub raw: String,
    /// The strings in the cell: the text itself, or for a column that holds JSON every string the JSON holds (a content's
    /// files' texts, a summary, an anchor's quote), so that a quotation mark or a line feed in a text is read as what the
    /// person wrote.
    pub texts: Vec<String>,
    /// A copy of a message that the rewrite replaces with the message its block is rebuilt with, whatever the plan counts (RM-K4):
    /// an intent's or a system act's `message` whose act sealed a block of the wiki. The store writes the rebuilt message over it, so
    /// a removed line that this copy holds is the rebuilt message's to hold or not, and the plan lists it and does not count it as
    /// redacted. `false` for every other cell.
    pub replaced: bool,
    /// **The change a copy of a message is of**, by its id now (RM-R2): the block an earlier removal's `rebuild_blocks` row copies (through
    /// the moves that followed), and the block that an acceptance of the same proposal's revision sealed, for an intent. `None` for every other
    /// cell, and for a copy of a message that no sealed change has (a failed attempt of another proposal): the copy of no change.
    /// **A revision that was sealed twice** is of the earliest seal, as the reader's `accepted_block` takes it, so that what the reader masks
    /// of a change and what the removal reaches of its copies are one change (RM-S5).
    pub of_change: Option<String>,
    /// **The proposal a copy of a message is of** (RM-S3): an intent's, through its acceptance, whether or not that acceptance sealed. The
    /// author a hide takes out of a proposal goes from every copy of it, as the reader masks the name proposal-wide. `None` for every other
    /// cell (a copy in `rebuild_blocks` or `system_acts` is found through [`TextCell::of_change`]).
    pub of_proposal: Option<String>,
}

/// A rebuild act as the store has it: the record, the furthest phase it reached and how it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebuildEntry {
    /// The record.
    pub act: RebuildAct,
    /// The last phase recorded, if any (RFC 013 D-11).
    pub phase: Option<u8>,
    /// How it ended, and when.
    pub end: Option<(RebuildEnd, i64)>,
}

/// Where a block of a wiki went when a removal rebuilt its history (RFC 013 D-8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovedBlock {
    /// The block's id now: always one step, whatever the number of removals since.
    pub new_block: String,
    /// When the removal that first moved the old id did it (that removal's phase 3, Unix seconds).
    pub at: i64,
}

/// What a reader of a wiki asks of its removals.
pub trait RemovalStore: Send + Sync {
    /// Every cell of the wiki that holds free text ([`TEXT_COLUMNS`] and [`CONTENT_COLUMNS`]), with the strings in it. A store
    /// that has none of version 20's tables answers for the tables it has.
    fn text_cells(&self, wiki: &WikiId) -> Result<Vec<TextCell>> {
        let _ = wiki;
        Ok(Vec::new())
    }

    /// The wiki's rebuild acts, oldest first, each with its phase and end; none for a store that never had a removal.
    fn rebuild_acts_of(&self, wiki: &WikiId) -> Result<Vec<RebuildEntry>> {
        let _ = wiki;
        Ok(Vec::new())
    }

    /// The acceptances of the wiki that sealed nothing (they failed, or were never finished): each one's id, its proposal and its
    /// revision. A removal that redacts the revision gives each its digest again, since the digest commits to the text.
    fn unsealed_acceptances(&self, wiki: &WikiId) -> Result<Vec<(String, String, u32)>> {
        let _ = wiki;
        Ok(Vec::new())
    }

    /// Where the block that had the id `old` in `wiki` is now, when a removal gave it a new one (RFC 013 D-8): the one step the map keeps,
    /// whatever the number of removals since, with the time of the removal that first moved it. `None` for an id no removal moved, and for
    /// a store that never had a removal.
    fn moved_to(&self, wiki: &WikiId, old: &str) -> Result<Option<MovedBlock>> {
        let _ = (wiki, old);
        Ok(None)
    }

    /// The hiding acts a removal removed from `wiki`, each with the time of that removal's rewrite (its phase 3) (RFC 013 D-8): what a
    /// tombstone says *removed* by. None for a store that never had a removal.
    fn removed_hides(&self, wiki: &WikiId) -> Result<BTreeMap<String, i64>> {
        let _ = wiki;
        Ok(BTreeMap::new())
    }

    /// For each of `blocks` (their ids now) of `wiki` that **lost every effect** in a removal, **the earliest** removal's
    /// time (its phase 3): a change that had nothing left to write when the history was rebuilt (RFC 013 D-4). A block that
    /// did something, or that no removal rebuilt, is not in the answer.
    fn no_effect_since(&self, wiki: &WikiId, blocks: &[String]) -> Result<BTreeMap<String, i64>>;

    /// The proposal whose acceptance sealed `block` (its id now) in `wiki`, when the store's records say one did (RM-M1: the author
    /// of a change that was accepted is the proposal's, and hiding it hides the proposal's). **Any** sealed acceptance of it: whether the change is the proposal's
    /// revision is the caller's to say, by the earliest seal of each revision (`blocks_of_proposal`, `tombstone::earliest_seals`, RM-U2). The in-memory store keeps no such record.
    fn proposal_of_block(&self, wiki: &WikiId, block: &str) -> Result<Option<ProposalId>> {
        let _ = (wiki, block);
        Ok(None)
    }

    /// **Every change the proposal was accepted as** in `wiki`, with the revision's number (RM-N1): the changes whose message names the
    /// proposal, found through its acceptances that sealed. A hide of a revision of the proposal reaches these (the reader masks the
    /// change through it). Empty for a store that keeps no such record.
    fn blocks_of_proposal(
        &self,
        wiki: &WikiId,
        proposal: &ProposalId,
    ) -> Result<Vec<(u32, String)>> {
        let _ = (wiki, proposal);
        Ok(Vec::new())
    }

    /// Is the author link of this row **already clear** (`NULL`; RM-M12)? `table` is one of [`AUTHOR_TABLES`]. `None` when the wiki has no such
    /// row, and for a store that keeps no such link.
    fn author_cleared(&self, wiki: &WikiId, table: &'static str, id: &str) -> Result<Option<bool>> {
        let _ = (wiki, table, id);
        Ok(None)
    }
}

/// **What step 1 of an account deletion did** (RFC 013 D-9), or why it did nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountDeleteStep {
    /// The one transaction committed.
    Done(StepOne),
    /// **The account is the last administrator who can sign in of this wiki, as the transaction read it**: nothing was changed. (The plan
    /// refuses it too; this is the same rule asked again with the write lock held, where a demotion or another deletion cannot slip
    /// between the plan and the write.)
    LastAdministrator(crate::WikiId),
}

/// **Who may read which proposal**, as core's authorizer says (RM-O8): `(proposal, person)` for each person who may. Step 1 of an account's
/// deletion tells only those of its holders who are in it; the rule that decides is core's, not a copy of its rung.
pub type Readers = std::collections::BTreeSet<(ProposalId, crate::AccountId)>;

/// What step 1 changed, by counts and ids only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepOne {
    /// The tag the account is a former member by.
    pub tag: String,
    /// The roles taken away, each recorded as the operator's decision.
    pub roles: Vec<(crate::WikiId, crate::access::Role)>,
    /// The open proposals withdrawn.
    pub withdrawn: Vec<(crate::WikiId, ProposalId)>,
    /// The open proposals **left as they are** because an acceptance of each is under way or sealed (RM-O2): withdrawing one would leave
    /// a change in the history whose proposal reads *withdrawn*. [`crate::SqliteStore::withdraw_open_after_deletion`] withdraws them once the
    /// acceptance has ended without a seal.
    pub kept: Vec<(crate::WikiId, ProposalId)>,
    /// The inbox events written to the people who held them.
    pub told: usize,
}

/// The rebuild act of one removal of one wiki (RFC 013 D-4): written once, before anything else of the run, and what the
/// signer's rebuild is bound to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebuildAct {
    /// The act's id (a fresh uuid).
    pub id: String,
    /// The wiki.
    pub wiki: WikiId,
    /// The digest of the plan the run was started with (64 lower-case hex).
    pub plan_digest: String,
    /// The name of the new repository's directory, a sibling of the wiki's.
    pub repo_name: String,
    /// The name of the new key record.
    pub keys_name: String,
    /// When it was recorded.
    pub created_at: i64,
    /// The blocks the rebuild will seal, in the order it seals them.
    pub blocks: Vec<RebuildBlock>,
}

/// What the store's clean-up of a removal (phase 5) did, and how long each step took: the run's report says them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CleanUp {
    /// The checkpoint, in milliseconds; `None` where readers held the log for the whole wait and it is to be tried again.
    pub checkpoint_millis: Option<i64>,
    /// Both are recorded and so is phase 5: the act may be finished.
    pub done: bool,
}

/// A state a view had at a block (RM-G3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebuildState {
    /// The view (`heads/main`).
    pub view: String,
    /// The view's `RefState` id at the block (64 lower-case hex).
    pub old_state: String,
}

/// One block a rebuild will seal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebuildBlock {
    /// The block it is rebuilt from.
    pub old_block: String,
    /// **Every** state (prikk's `RefState` id, 64 hex) the old block left a view in, with the view: what a draft's or a
    /// revision's base names beside the block ([`crate::Base::state_id`]). A block that two views share has a state in each
    /// (measured on prikk 0.67.0: `branch create` gives the new view a state of its own at the same block), and a draft on
    /// the forked view is based on that one (RM-G3). At least one.
    pub states: Vec<RebuildState>,
    /// The message it must carry. **It replaces the stored copy of the message the old block was sealed with**, in the
    /// act's record (an intent's or a system act's), with the digest of that copy.
    pub message: String,
    /// The digest of the change it must make.
    pub change_digest: String,
    /// The change has nothing left to write (RFC 013 D-4): the rebuild seals it as two patches on the reserved path. Read
    /// back, with the removal's time, by [`RemovalStore::no_effect_since`].
    pub no_effect: bool,
}

/// How a rebuild act ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebuildEnd {
    /// The new repository is the wiki's, and the run finished.
    Finished,
    /// Abandoned before the store's rewrite: the wiki's content and history are as they were.
    Abandoned,
}

impl RebuildEnd {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            RebuildEnd::Finished => "finished",
            RebuildEnd::Abandoned => "abandoned",
        }
    }
}

/// One cell the rewrite redacts: a column of [`TEXT_COLUMNS`] or [`DIGEST_COLUMNS`], the row's primary key, and the new
/// value (the text with [`REMOVED_TEXT`] where the removed part was, or the digest of what it now commits to).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redaction {
    /// The table.
    pub table: &'static str,
    /// The column.
    pub column: &'static str,
    /// The primary key, in the key's column order.
    pub key: Vec<String>,
    /// The new value.
    pub value: String,
}

/// A proposal's content with the removed text taken out of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentRedaction {
    /// The proposal.
    pub proposal: String,
    /// The revision, or `None` for the draft's working copy.
    pub revision: Option<u32>,
    /// The new content, its base as the store has it (the rewrite moves it).
    pub content: RevisionContent,
}

/// The digest of one cell as the plan read it (RM-H9): the rewrite is made **only if the cell is still so**, which the store checks
/// with SQL alone, inside its transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellWas {
    /// The table.
    pub table: &'static str,
    /// The column.
    pub column: &'static str,
    /// The primary key, in the key's column order.
    pub key: Vec<String>,
    /// [`message_digest`] of the cell's value as the plan read it.
    pub digest: String,
}

/// The tables whose `author` column is the link to an account that a removal can clear (RFC 013 D-1, D-8): the column is nullable in version 20,
/// and `NULL` reads as [`Author::Removed`](crate::Author::Removed).
pub const AUTHOR_TABLES: &[&str] = &["claim_comments", "proposal_comments", "proposals"];

/// One author link a removal clears: the row of a store item whose author the act hid (a comment's id, a claim comment's id, a proposal's id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorUnlink {
    /// The table, one of [`AUTHOR_TABLES`].
    pub table: &'static str,
    /// The row's id.
    pub id: String,
}

/// Everything the one rewrite of a removal does, computed by the run before the transaction begins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rewrite {
    /// The wiki.
    pub wiki: WikiId,
    /// The rebuild act this rewrite belongs to.
    pub act: String,
    /// The digest of the plan, which must be the act's.
    pub plan_digest: String,
    /// Every old block id with its new one: **exactly the blocks the act records**.
    pub blocks: Vec<(String, String)>,
    /// Every old state id with its new one: exactly the states the act records, all of them, each view's at each block. A draft's or a
    /// revision's base is moved in both its parts.
    pub states: Vec<(String, String)>,
    /// The cells to redact.
    pub redactions: Vec<Redaction>,
    /// The drafts and revisions to redact.
    pub contents: Vec<ContentRedaction>,
    /// **The author links to clear**: the rows of the store items whose acts hid the author (RFC 013 D-1). Each must have a link, and a
    /// proposal must be closed: an open proposal's author is whose proposal it is.
    pub unlinks: Vec<AuthorUnlink>,
    /// **What the plan read, checked in the transaction** (RM-H9): every cell the rewrite redacts, with its digest as the plan read it,
    /// and the acts the removal removes, each of which must still have a hide in force. Checked with SQL alone: the transaction holds
    /// the store's write lock, and **no call to prikk is made while it does**. The plan is made again, with prikk, before the
    /// transaction begins.
    pub was: Vec<CellWas>,
    /// The hiding acts the removal removes: each must still be in force in the wiki when the transaction runs.
    pub hides: Vec<String>,
    /// When.
    pub at: i64,
}

/// The mark of a deleted account (RFC 013 D-9) and the wikis whose history has been rebuilt without it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountDeletion {
    /// The account.
    pub account: AccountId,
    /// When it was marked.
    pub at: i64,
    /// The wikis done.
    pub wikis: Vec<WikiId>,
}
