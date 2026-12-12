//! What a permanent removal and an account deletion keep in the store, and what the run rewrites there (RFC 013 D-6,
//! D-9; handoff 013 RM-T1; **store version 20, added on demand**: [`crate::sqlite::REMOVAL_VERSION`]).
//!
//! **A store that has no version 20 has nothing of this**: every read answers as for an empty table.
//!
//! **The lists below are the whole of what the rewrite touches and the plan searches.** A column is in one of them, is in
//! a derived table ([`DERIVED_TABLES`], dropped whole and built again) or is named by the schema test as holding
//! neither a block id nor free text; a column added without joining one fails that test.

use crate::{AccountId, Result, RevisionContent, WikiId};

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

/// What a reader of a wiki asks of its removals.
pub trait RemovalStore: Send + Sync {
    /// When the history was last rebuilt, for a block of `wiki` by its id now; `None` for a block no removal rebuilt.
    fn rebuilt_at(&self, wiki: &WikiId, block: &str) -> Result<Option<i64>>;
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

/// One block a rebuild will seal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebuildBlock {
    /// The block it is rebuilt from.
    pub old_block: String,
    /// The message it must carry.
    pub message: String,
    /// The digest of the change it must make.
    pub change_digest: String,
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

/// Everything the one rewrite of a removal does, computed by the run before the transaction begins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rewrite {
    /// The wiki.
    pub wiki: WikiId,
    /// The rebuild act this rewrite belongs to.
    pub act: String,
    /// The digest of the plan, which must be the act's.
    pub plan_digest: String,
    /// Every old block id with its new one.
    pub blocks: Vec<(String, String)>,
    /// The cells to redact.
    pub redactions: Vec<Redaction>,
    /// The drafts and revisions to redact.
    pub contents: Vec<ContentRedaction>,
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
