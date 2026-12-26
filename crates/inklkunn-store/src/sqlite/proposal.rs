//! The SQLite proposal records (schema versions 9 and 10). Every write is one immediate transaction, so a check and
//! the change that follows it cannot be separated by another connection; the tables whose rows are written
//! once carry the triggers of [`V9`](super::V9) as a second wall.

use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{SqliteStore, backend};
use crate::access::Role;
use crate::proposal::{
    Anchor, Base, BaseMove, CommentRecord, DecisionKind, DecisionRecord, Doer, ProposalChange,
    ProposalEvent, ProposalEventKind, ProposalFilter, ProposalOp, ProposalRecord, ProposalState,
    ProposalStore, ProposalTransition, RevisionContent, RevisionFlags, RevisionRecord, held_shape,
};
use crate::record::{AcceptanceId, AccountId, Author, CommentId, DecisionId, ProposalId, WikiId};
use crate::review::{ClaimOutcome, ClaimReview};
use crate::{Result, StoreError};

pub(super) fn invalid(what: &str) -> rusqlite::Error {
    rusqlite::Error::InvalidColumnType(0, what.to_owned(), rusqlite::types::Type::Text)
}

/// Does a row exist? One probe with up to two text arguments, inside the caller's transaction.
pub(super) fn probe(conn: &Connection, sql: &str, args: &[&str]) -> Result<bool> {
    conn.query_row(sql, rusqlite::params_from_iter(args), |_| Ok(()))
        .optional()
        .map(|found| found.is_some())
        .map_err(backend)
}

pub(super) fn to_json<T: Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(|e| StoreError::Backend(e.to_string()))
}

pub(super) fn from_json<T: DeserializeOwned>(text: &str, what: &str) -> rusqlite::Result<T> {
    serde_json::from_str(text).map_err(|_| invalid(what))
}

/// A write that a write-once rule or a unique key refused: the record is already there. The triggers say
/// `append-only`; a unique key says `UNIQUE constraint failed`. Anything else is the backend's.
pub(super) fn write_refusal(e: rusqlite::Error) -> StoreError {
    if let rusqlite::Error::SqliteFailure(code, msg) = &e
        && code.code == rusqlite::ErrorCode::ConstraintViolation
        && msg
            .as_deref()
            .is_some_and(|m| m.contains("append-only") || m.contains("UNIQUE constraint failed"))
    {
        return StoreError::AlreadyRecorded;
    }
    backend(e)
}

/// A window's size as SQLite's `LIMIT` takes it.
fn limit_of(limit: usize) -> i64 {
    i64::try_from(limit).unwrap_or(i64::MAX)
}

pub(super) fn count(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

/// The statement of `proposals_sent`: every condition, the order and the limit are the statement's, so that only the window's
/// rows are read. The wiki's rows are found through `proposals_sent_at`, whose order is the statement's
/// (`wiki_id`, `submitted_at`, `id`), so that no sort is needed and the limit stops the read at the page's end.
fn sent_statement() -> String {
    format!(
        "SELECT {PROPOSAL_COLUMNS} FROM proposals \
         WHERE wiki_id = ?1 AND submitted_at IS NOT NULL AND state <> 'draft' \
           AND (?2 IS NULL OR state = ?2) \
           AND (?3 IS NULL OR (submitted_at, id) < (?3, ?4)) \
         ORDER BY submitted_at DESC, id DESC LIMIT ?5"
    )
}

/// The statement of `proposal_events`. The two kinds of event are one statement, ordered and cut together: `kind` is 1 for an
/// opening and 0 for a decision, so that of one proposal's two events at one moment the opening comes first. Each of the two
/// selects is read in its index's order (`proposals_sent_at` for the openings, `proposals_closed_at` for the decisions).
fn events_statement() -> String {
    // The states in which a sent proposal has ended, by their stored names (constants, not input).
    let ended = ProposalState::ALL
        .into_iter()
        .filter(|s| !s.is_open())
        .map(|s| format!("'{}'", s.as_str()))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "SELECT {PROPOSAL_COLUMNS}, kind, at FROM ( \
           SELECT {PROPOSAL_COLUMNS}, 1 AS kind, submitted_at AS at FROM proposals \
             WHERE wiki_id = ?1 AND submitted_at IS NOT NULL AND state <> 'draft' \
           UNION ALL \
           SELECT {PROPOSAL_COLUMNS}, 0 AS kind, closed_at AS at FROM proposals \
             WHERE wiki_id = ?1 AND submitted_at IS NOT NULL AND closed_at IS NOT NULL \
               AND state IN ({ended}) \
         ) ORDER BY at DESC, id DESC, kind DESC LIMIT ?2"
    )
}

const PROPOSAL_COLUMNS: &str = "id, wiki_id, view, state, author, summary, sources, superseded_by, \
                                created_at, updated_at, submitted_at, closed_at";

fn row_to_proposal(row: &Row<'_>) -> rusqlite::Result<ProposalRecord> {
    let id: String = row.get(0)?;
    let wiki: String = row.get(1)?;
    let state: String = row.get(3)?;
    let author: Option<String> = row.get(4)?;
    let sources: String = row.get(6)?;
    let superseded_by: Option<String> = row.get(7)?;
    Ok(ProposalRecord {
        id: ProposalId::parse(&id).ok_or_else(|| invalid("id"))?,
        wiki: WikiId::parse(&wiki).ok_or_else(|| invalid("wiki_id"))?,
        view: row.get(2)?,
        state: ProposalState::parse(&state).ok_or_else(|| invalid("state"))?,
        author: Author::from_stored(author.as_deref()).ok_or_else(|| invalid("author"))?,
        summary: row.get(5)?,
        sources: from_json(&sources, "sources")?,
        superseded_by: superseded_by
            .map(|s| ProposalId::parse(&s).ok_or_else(|| invalid("superseded_by")))
            .transpose()?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
        submitted_at: row.get(10)?,
        closed_at: row.get(11)?,
    })
}

fn row_to_revision(row: &Row<'_>) -> rusqlite::Result<RevisionRecord> {
    let id: String = row.get(0)?;
    let content: String = row.get(2)?;
    Ok(RevisionRecord {
        proposal: ProposalId::parse(&id).ok_or_else(|| invalid("proposal_id"))?,
        seq: row.get(1)?,
        content: from_json(&content, "revision content")?,
        created_at: row.get(3)?,
    })
}

fn row_to_transition(row: &Row<'_>) -> rusqlite::Result<ProposalTransition> {
    let id: String = row.get(0)?;
    let op: String = row.get(1)?;
    let from: Option<String> = row.get(2)?;
    let to: String = row.get(3)?;
    let actor: Option<String> = row.get(4)?;
    let operator: bool = row.get(7)?;
    Ok(ProposalTransition {
        proposal: ProposalId::parse(&id).ok_or_else(|| invalid("proposal_id"))?,
        op: ProposalOp::parse(&op).ok_or_else(|| invalid("op"))?,
        from: from
            .map(|s| ProposalState::parse(&s).ok_or_else(|| invalid("from_state")))
            .transpose()?,
        to: ProposalState::parse(&to).ok_or_else(|| invalid("to_state"))?,
        actor: match (actor, operator) {
            (Some(actor), false) => {
                Doer::Account(AccountId::parse(&actor).ok_or_else(|| invalid("actor"))?)
            }
            (None, true) => Doer::Operator,
            (None, false) => Doer::Removed,
            (Some(_), true) => return Err(invalid("actor")),
        },
        reason: row.get(5)?,
        at: row.get(6)?,
    })
}

fn row_to_comment(row: &Row<'_>) -> rusqlite::Result<CommentRecord> {
    let id: String = row.get(0)?;
    let proposal: String = row.get(1)?;
    let author: Option<String> = row.get(3)?;
    let parent: Option<String> = row.get(4)?;
    let anchor: Option<String> = row.get(6)?;
    Ok(CommentRecord {
        id: CommentId::parse(&id).ok_or_else(|| invalid("id"))?,
        proposal: ProposalId::parse(&proposal).ok_or_else(|| invalid("proposal_id"))?,
        revision: row.get(2)?,
        author: Author::from_stored(author.as_deref()).ok_or_else(|| invalid("author"))?,
        parent: parent
            .map(|s| CommentId::parse(&s).ok_or_else(|| invalid("parent")))
            .transpose()?,
        body: row.get(5)?,
        anchor: anchor
            .map(|s| from_json::<Anchor>(&s, "anchor"))
            .transpose()?,
        created_at: row.get(7)?,
    })
}

fn row_to_decision(row: &Row<'_>) -> rusqlite::Result<DecisionRecord> {
    let id: String = row.get(0)?;
    let proposal: String = row.get(1)?;
    let reviewer: String = row.get(3)?;
    let kind: String = row.get(4)?;
    let rung: Option<String> = row.get(7)?;
    Ok(DecisionRecord {
        reviewer_rung: rung
            .map(|r| Role::parse(&r).ok_or_else(|| invalid("reviewer_rung")))
            .transpose()?,
        policy_block: row.get(8)?,
        id: DecisionId::parse(&id).ok_or_else(|| invalid("id"))?,
        proposal: ProposalId::parse(&proposal).ok_or_else(|| invalid("proposal_id"))?,
        revision: row.get(2)?,
        reviewer: AccountId::parse(&reviewer).ok_or_else(|| invalid("reviewer"))?,
        kind: DecisionKind::parse(&kind).ok_or_else(|| invalid("kind"))?,
        body: row.get(5)?,
        created_at: row.get(6)?,
    })
}

fn unreadable(what: &str) -> StoreError {
    StoreError::Backend(format!("a stored {what} could not be read"))
}

/// The state of a proposal, or `NotFound`.
fn state_of(conn: &Connection, id: &ProposalId) -> Result<ProposalState> {
    let stored: Option<String> = conn
        .query_row(
            "SELECT state FROM proposals WHERE id = ?1",
            params![id.as_str()],
            |r| r.get(0),
        )
        .optional()
        .map_err(backend)?;
    let stored = stored.ok_or(StoreError::NotFound)?;
    ProposalState::parse(&stored).ok_or_else(|| unreadable("proposal state"))
}

fn latest_revision(conn: &Connection, id: &ProposalId) -> Result<u32> {
    let n: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(seq), 0) FROM proposal_revisions WHERE proposal_id = ?1",
            params![id.as_str()],
            |r| r.get(0),
        )
        .map_err(backend)?;
    u32::try_from(n).map_err(|_| unreadable("revision number"))
}

fn account_known(conn: &Connection, id: &AccountId) -> Result<bool> {
    probe(conn, "SELECT 1 FROM accounts WHERE id = ?1", &[id.as_str()])
}

fn insert_revision(conn: &Connection, r: &RevisionRecord) -> Result<()> {
    conn.execute(
        "INSERT INTO proposal_revisions (proposal_id, seq, content, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![
            r.proposal.as_str(),
            r.seq,
            to_json(&r.content)?,
            r.created_at
        ],
    )
    .map(|_| ())
    .map_err(write_refusal)
}

/// What the log's read selects for *the operator's own step*: the column of version 20, or a constant where the store is older (no
/// step of the operator's is written before the store has the column).
fn operator_column(conn: &Connection) -> Result<&'static str> {
    let has: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM pragma_table_info('proposal_transitions') WHERE name = 'operator')",
            [],
            |r| r.get(0),
        )
        .map_err(backend)?;
    Ok(if has { "t.operator" } else { "0" })
}

fn insert_transition(conn: &Connection, t: &ProposalTransition) -> Result<()> {
    let operator = t.actor == Doer::Operator;
    // The column is the store's of version 20, made when the first removal or account deletion ran: an ordinary step names its
    // account and leaves it out, so a store that has not been made so is written as it always was.
    if operator && operator_column(conn)? != "t.operator" {
        return Err(StoreError::StateChanged);
    }
    if operator {
        return conn
            .execute(
                "INSERT INTO proposal_transitions (proposal_id, op, from_state, to_state, actor, operator, reason, at) \
                 VALUES (?1, ?2, ?3, ?4, NULL, 1, ?5, ?6)",
                params![
                    t.proposal.as_str(),
                    t.op.as_str(),
                    t.from.map(ProposalState::as_str),
                    t.to.as_str(),
                    t.reason,
                    t.at
                ],
            )
            .map(|_| ())
            .map_err(write_refusal);
    }
    conn.execute(
        "INSERT INTO proposal_transitions (proposal_id, op, from_state, to_state, actor, reason, at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            t.proposal.as_str(),
            t.op.as_str(),
            t.from.map(ProposalState::as_str),
            t.to.as_str(),
            t.actor.account().map(AccountId::as_str),
            t.reason,
            t.at
        ],
    )
    .map(|_| ())
    .map_err(write_refusal)
}

/// **One step of a proposal, with its log entry** (and what the act carries: its text, its revision, its superseder), inside
/// the caller's transaction: [`ProposalStore::change_proposal`] is this in a transaction of its own, and an overturned appeal
/// writes it in the transaction of its decision (A-1).
pub(super) fn apply_change(tx: &Connection, change: &ProposalChange) -> Result<ProposalRecord> {
    let t = &change.transition;
    // A step is made by an account or by the operator; the removed is what a removal leaves, never what is written.
    let known = match &t.actor {
        Doer::Account(id) => account_known(tx, id)?,
        Doer::Operator => true,
        Doer::Removed => false,
    };
    if !known {
        // The proposal is looked for first, as every store answers.
        state_of(tx, &t.proposal)?;
        return Err(StoreError::AccountNotFound);
    }
    let state = state_of(tx, &t.proposal)?;
    if Some(state) != t.from {
        return Err(StoreError::StateChanged);
    }
    if let Some(r) = &change.revision
        && (r.proposal != t.proposal || r.seq != latest_revision(tx, &t.proposal)? + 1)
    {
        return Err(StoreError::StateChanged);
    }
    if let Some(by) = &change.superseded_by
        && !SqliteStore::proposal_known(tx, by)?
    {
        return Err(StoreError::NotFound);
    }
    if let Some(r) = &change.revision {
        insert_revision(tx, r)?;
    }
    if t.op == ProposalOp::Submit {
        tx.execute(
            "DELETE FROM proposal_drafts WHERE proposal_id = ?1",
            params![t.proposal.as_str()],
        )
        .map_err(backend)?;
    }
    insert_transition(tx, t)?;
    if let Some((summary, sources)) = &change.text {
        tx.execute(
            "UPDATE proposals SET summary = ?1, sources = ?2 WHERE id = ?3",
            params![summary, to_json(sources)?, t.proposal.as_str()],
        )
        .map_err(backend)?;
    }
    tx.execute(
        "UPDATE proposals SET state = ?1, updated_at = ?2, \
         submitted_at = CASE WHEN ?3 THEN COALESCE(submitted_at, ?2) ELSE submitted_at END, \
         closed_at = CASE WHEN ?4 THEN ?2 WHEN ?7 THEN NULL ELSE closed_at END, \
         superseded_by = COALESCE(?5, superseded_by) WHERE id = ?6",
        params![
            t.to.as_str(),
            t.at,
            t.op == ProposalOp::Submit,
            !t.to.is_open(),
            change.superseded_by.as_ref().map(ProposalId::as_str),
            t.proposal.as_str(),
            t.op == ProposalOp::Reopen,
        ],
    )
    .map_err(backend)?;
    let record = tx
        .query_row(
            &format!("SELECT {PROPOSAL_COLUMNS} FROM proposals WHERE id = ?1"),
            params![t.proposal.as_str()],
            row_to_proposal,
        )
        .map_err(backend)?;
    Ok(record)
}

/// Is `id` a block id as prikk prints it: 64 lower-case hex characters?
fn is_block_id(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

impl SqliteStore {
    /// Create a proposal as a draft, and, for a rollback, the note of the block it undoes, in one transaction.
    fn create_with(
        &self,
        proposal: &ProposalRecord,
        draft: &RevisionContent,
        created: &ProposalTransition,
        undoes: Option<&str>,
        reconfirms: Option<&AcceptanceId>,
        sent: Option<(&RevisionRecord, &ProposalTransition)>,
    ) -> Result<()> {
        if undoes.is_some_and(|u| !is_block_id(u)) {
            return Err(StoreError::Backend(
                "a rollback names the block it undoes by its 64-digit id".to_owned(),
            ));
        }
        self.with(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            if !probe(
                &tx,
                "SELECT 1 FROM wikis WHERE id = ?1",
                &[proposal.wiki.as_str()],
            )? {
                return Err(StoreError::NotFound);
            }
            if Self::proposal_known(&tx, &proposal.id)? {
                return Err(StoreError::IdTaken(proposal.id.to_string()));
            }
            // A new proposal has an account for its author: a cleared link is what a removal leaves, never what is written.
            let Some(author) = proposal.author.account() else {
                return Err(StoreError::AccountNotFound);
            };
            if !account_known(&tx, author)?
                || !created
                    .actor
                    .account()
                    .map(|a| account_known(&tx, a))
                    .transpose()?
                    .unwrap_or(false)
            {
                return Err(StoreError::AccountNotFound);
            }
            tx.execute(
                "INSERT INTO proposals (id, seq, wiki_id, view, state, author, summary, sources, \
                 superseded_by, created_at, updated_at, submitted_at, closed_at) \
                 VALUES (?1, (SELECT COALESCE(MAX(seq), 0) + 1 FROM proposals), ?2, ?3, ?4, ?5, ?6, ?7, \
                 NULL, ?8, ?9, ?10, ?11)",
                params![
                    proposal.id.as_str(),
                    proposal.wiki.as_str(),
                    proposal.view,
                    proposal.state.as_str(),
                    author.as_str(),
                    proposal.summary,
                    to_json(&proposal.sources)?,
                    proposal.created_at,
                    proposal.updated_at,
                    proposal.submitted_at,
                    proposal.closed_at,
                ],
            )
            .map_err(backend)?;
            // Made held for review, the working copy is revision 1 and there is no draft row.
            if sent.is_none() {
                tx.execute(
                    "INSERT INTO proposal_drafts (proposal_id, content) VALUES (?1, ?2)",
                    params![proposal.id.as_str(), to_json(draft)?],
                )
                .map_err(backend)?;
            }
            if let Some(undoes) = undoes {
                tx.execute(
                    "INSERT INTO proposal_rollbacks (proposal_id, undoes) VALUES (?1, ?2)",
                    params![proposal.id.as_str(), undoes],
                )
                .map_err(write_refusal)?;
            }
            if let Some(change) = reconfirms {
                // A sealed change of this proposal's wiki, or nothing.
                if !probe(
                    &tx,
                    "SELECT 1 FROM acceptances a JOIN acceptance_results r \
                     ON r.acceptance_id = a.id AND r.outcome = 'sealed' \
                     WHERE a.id = ?1 AND a.wiki_id = ?2",
                    &[change.as_str(), proposal.wiki.as_str()],
                )? {
                    return Err(StoreError::NotFound);
                }
                tx.execute(
                    "INSERT INTO proposal_reconfirms (proposal_id, change_id) VALUES (?1, ?2)",
                    params![proposal.id.as_str(), change.as_str()],
                )
                .map_err(write_refusal)?;
            }
            insert_transition(&tx, created)?;
            if let Some((revision, step)) = sent {
                insert_revision(&tx, revision)?;
                insert_transition(&tx, step)?;
            }
            tx.commit().map_err(backend)
        })
    }

    /// Add a decision, and the claims it touches, in one transaction.
    fn add_decision_with(&self, decision: &DecisionRecord, claims: &[String]) -> Result<()> {
        crate::review::check_claims(claims.iter().map(String::as_str))?;
        if !claims.is_empty() && decision.kind != DecisionKind::RequestChanges {
            return Err(StoreError::Backend(
                "only a request for changes records the claims it touches".to_owned(),
            ));
        }
        self.with(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            let state = state_of(&tx, &decision.proposal)?;
            if !account_known(&tx, &decision.reviewer)? {
                return Err(StoreError::AccountNotFound);
            }
            if state != ProposalState::HeldForReview
                || decision.revision != latest_revision(&tx, &decision.proposal)?
            {
                return Err(StoreError::StateChanged);
            }
            tx.execute(
                "INSERT INTO proposal_decisions (id, seq, proposal_id, revision, reviewer, kind, body, \
                 created_at, reviewer_rung, policy_block) \
                 VALUES (?1, (SELECT COALESCE(MAX(seq), 0) + 1 FROM proposal_decisions), \
                 ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    decision.id.as_str(),
                    decision.proposal.as_str(),
                    decision.revision,
                    decision.reviewer.as_str(),
                    decision.kind.as_str(),
                    decision.body,
                    decision.created_at,
                    decision.reviewer_rung.map(Role::as_str),
                    decision.policy_block
                ],
            )
            .map_err(write_refusal)?;
            for claim in claims {
                tx.execute(
                    "INSERT INTO decision_claims (decision_id, claim) VALUES (?1, ?2)",
                    params![decision.id.as_str(), claim],
                )
                .map_err(write_refusal)?;
            }
            tx.commit().map_err(backend)
        })
    }

    /// Is there a proposal with this id (whoever may see it)?
    pub(super) fn proposal_known(conn: &Connection, id: &ProposalId) -> Result<bool> {
        probe(
            conn,
            "SELECT 1 FROM proposals WHERE id = ?1",
            &[id.as_str()],
        )
    }
}

impl ProposalStore for SqliteStore {
    fn moved_base(&self, wiki: &WikiId, base: &Base) -> Result<BaseMove> {
        SqliteStore::moved_base(self, wiki, base)
    }

    fn create_proposal(
        &self,
        proposal: &ProposalRecord,
        draft: &RevisionContent,
        created: &ProposalTransition,
    ) -> Result<()> {
        self.create_with(proposal, draft, created, None, None, None)
    }

    fn create_rollback_proposal(
        &self,
        proposal: &ProposalRecord,
        draft: &RevisionContent,
        created: &ProposalTransition,
        undoes: &str,
    ) -> Result<()> {
        self.create_with(proposal, draft, created, Some(undoes), None, None)
    }

    fn create_held_reconfirm_proposal(
        &self,
        proposal: &ProposalRecord,
        created: &ProposalTransition,
        sent: &ProposalChange,
        change: &AcceptanceId,
    ) -> Result<()> {
        let revision = held_shape(proposal, created, sent)?;
        self.create_with(
            proposal,
            &revision.content,
            created,
            None,
            Some(change),
            Some((revision, &sent.transition)),
        )
    }

    fn create_held_proposal(
        &self,
        proposal: &ProposalRecord,
        created: &ProposalTransition,
        sent: &ProposalChange,
    ) -> Result<()> {
        let revision = held_shape(proposal, created, sent)?;
        self.create_with(
            proposal,
            &revision.content,
            created,
            None,
            None,
            Some((revision, &sent.transition)),
        )
    }

    fn reconfirm_of(
        &self,
        id: &ProposalId,
        viewer: Option<&AccountId>,
    ) -> Result<Option<AcceptanceId>> {
        self.reconfirm_of_row(id, viewer)
    }

    fn reconfirmations_of(
        &self,
        change: &AcceptanceId,
        viewer: Option<&AccountId>,
    ) -> Result<Vec<ProposalId>> {
        self.reconfirmations_of_row(change, viewer)
    }

    fn record_claim_reviews(
        &self,
        acceptance: &AcceptanceId,
        outcomes: &[ClaimOutcome],
    ) -> Result<()> {
        self.claim_reviews_write(acceptance, outcomes)
    }

    fn record_reconfirmations(
        &self,
        by: &AcceptanceId,
        change: &AcceptanceId,
        claims: &[String],
    ) -> Result<()> {
        self.reconfirmations_write(by, change, claims)
    }

    fn claim_reviews_of(&self, change: &AcceptanceId) -> Result<Vec<ClaimReview>> {
        self.claim_reviews_of_change(change)
    }

    fn claim_reviews(&self, wiki: &WikiId) -> Result<Vec<ClaimReview>> {
        self.claim_reviews_in_wiki(wiki)
    }

    fn touching_decisions(&self, wiki: &WikiId) -> Result<Vec<DecisionId>> {
        self.touching_decisions_in_wiki(wiki)
    }

    fn add_decision_touching(&self, decision: &DecisionRecord, claims: &[String]) -> Result<()> {
        self.add_decision_with(decision, claims)
    }

    fn rollback_of(&self, id: &ProposalId, viewer: Option<&AccountId>) -> Result<Option<String>> {
        self.with(|conn| {
            conn.query_row(
                "SELECT r.undoes FROM proposal_rollbacks r JOIN proposals p ON p.id = r.proposal_id \
                 WHERE r.proposal_id = ?1 AND (p.submitted_at IS NOT NULL OR p.author = ?2)",
                params![id.as_str(), viewer.map(AccountId::as_str)],
                |r| r.get(0),
            )
            .optional()
            .map_err(backend)
        })
    }

    fn revision_flags(&self, ids: &[ProposalId]) -> Result<Vec<(ProposalId, RevisionFlags)>> {
        self.with(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT COALESCE(json_extract(content, '$.minor'), 0), \
                            COALESCE(json_extract(content, '$.automated'), 0) \
                     FROM proposal_revisions WHERE proposal_id = ?1 \
                     ORDER BY seq DESC LIMIT 1",
                )
                .map_err(backend)?;
            let mut out = Vec::new();
            for id in ids {
                let flags = stmt
                    .query_row(params![id.as_str()], |r| {
                        Ok(RevisionFlags {
                            minor: r.get::<_, i64>(0)? != 0,
                            automated: r.get::<_, i64>(1)? != 0,
                        })
                    })
                    .optional()
                    .map_err(backend)?;
                if let Some(flags) = flags {
                    out.push((id.clone(), flags));
                }
            }
            Ok(out)
        })
    }

    fn proposal(
        &self,
        id: &ProposalId,
        viewer: Option<&AccountId>,
    ) -> Result<Option<ProposalRecord>> {
        self.with(|conn| {
            conn.query_row(
                &format!(
                    "SELECT {PROPOSAL_COLUMNS} FROM proposals \
                     WHERE id = ?1 AND (submitted_at IS NOT NULL OR author = ?2)"
                ),
                params![id.as_str(), viewer.map(AccountId::as_str)],
                row_to_proposal,
            )
            .optional()
            .map_err(backend)
        })
    }

    fn proposals(
        &self,
        wiki: &WikiId,
        filter: &ProposalFilter,
        viewer: Option<&AccountId>,
    ) -> Result<Vec<ProposalRecord>> {
        self.with(|conn| {
            let mut stmt = conn
                .prepare(&format!(
                    "SELECT {PROPOSAL_COLUMNS} FROM proposals \
                     WHERE wiki_id = ?1 AND (submitted_at IS NOT NULL OR author = ?2) ORDER BY seq"
                ))
                .map_err(backend)?;
            let rows = stmt
                .query_map(
                    params![wiki.as_str(), viewer.map(AccountId::as_str)],
                    row_to_proposal,
                )
                .map_err(backend)?;
            let all = rows
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|_| unreadable("proposal"))?;
            Ok(all
                .into_iter()
                .filter(|p| filter.states.as_ref().is_none_or(|s| s.contains(&p.state)))
                .filter(|p| filter.author.as_ref().is_none_or(|a| p.author.is(a)))
                .collect())
        })
    }

    fn proposals_sent(
        &self,
        wiki: &WikiId,
        state: Option<ProposalState>,
        after: Option<(i64, &ProposalId)>,
        limit: usize,
    ) -> Result<Vec<ProposalRecord>> {
        self.with(|conn| {
            // Every condition, the order and the limit are the statement's: only the window's rows are read, through the
            // index `proposals_sent_at` that the store makes when it is opened.
            let mut stmt = conn.prepare(&sent_statement()).map_err(backend)?;
            let rows = stmt
                .query_map(
                    params![
                        wiki.as_str(),
                        state.map(ProposalState::as_str),
                        after.map(|(at, _)| at),
                        after.map(|(_, id)| id.as_str()),
                        limit_of(limit),
                    ],
                    row_to_proposal,
                )
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|_| unreadable("proposal"))
        })
    }

    fn proposal_events(&self, wiki: &WikiId, limit: usize) -> Result<Vec<ProposalEvent>> {
        self.with(|conn| {
            let mut stmt = conn.prepare(&events_statement()).map_err(backend)?;
            let rows = stmt
                .query_map(params![wiki.as_str(), limit_of(limit)], |row| {
                    let proposal = row_to_proposal(row)?;
                    let kind: i64 = row.get(12)?;
                    Ok(ProposalEvent {
                        kind: if kind == 1 {
                            ProposalEventKind::Opened
                        } else {
                            ProposalEventKind::Decided
                        },
                        at: row.get(13)?,
                        proposal,
                    })
                })
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|_| unreadable("proposal"))
        })
    }

    fn comments_after(
        &self,
        id: &ProposalId,
        viewer: Option<&AccountId>,
        after: Option<&CommentId>,
        limit: usize,
    ) -> Result<Option<Vec<CommentRecord>>> {
        self.with(|conn| {
            // The place the window starts after: the cursor's own `seq`, which is only ever one of this proposal's comments.
            let place: Option<i64> = match after {
                None => Some(0),
                Some(last) => conn
                    .query_row(
                        "SELECT seq FROM proposal_comments WHERE id = ?1 AND proposal_id = ?2",
                        params![last.as_str(), id.as_str()],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(backend)?,
            };
            let Some(place) = place else {
                return Ok(None);
            };
            let mut stmt = conn
                .prepare(
                    "SELECT c.id, c.proposal_id, c.revision, c.author, c.parent, c.body, c.anchor, \
                     c.created_at FROM proposal_comments c JOIN proposals p ON p.id = c.proposal_id \
                     WHERE c.proposal_id = ?1 AND (p.submitted_at IS NOT NULL OR p.author = ?2) \
                       AND c.seq > ?3 ORDER BY c.seq LIMIT ?4",
                )
                .map_err(backend)?;
            let rows = stmt
                .query_map(
                    params![
                        id.as_str(),
                        viewer.map(AccountId::as_str),
                        place,
                        limit_of(limit)
                    ],
                    row_to_comment,
                )
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map(Some)
                .map_err(|_| unreadable("comment"))
        })
    }

    fn draft(
        &self,
        id: &ProposalId,
        viewer: Option<&AccountId>,
    ) -> Result<Option<RevisionContent>> {
        self.with(|conn| {
            let stored: Option<String> = conn
                .query_row(
                    "SELECT d.content FROM proposal_drafts d JOIN proposals p ON p.id = d.proposal_id \
                     WHERE d.proposal_id = ?1 AND p.author = ?2",
                    params![id.as_str(), viewer.map(AccountId::as_str)],
                    |r| r.get(0),
                )
                .optional()
                .map_err(backend)?;
            stored
                .map(|s| from_json(&s, "draft").map_err(|_| unreadable("draft")))
                .transpose()
        })
    }

    fn save_draft(
        &self,
        id: &ProposalId,
        summary: &str,
        sources: &[String],
        draft: &RevisionContent,
        at: i64,
    ) -> Result<()> {
        self.with(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            if state_of(&tx, id)? != ProposalState::Draft {
                return Err(StoreError::StateChanged);
            }
            tx.execute(
                "UPDATE proposals SET summary = ?1, sources = ?2, updated_at = ?3 WHERE id = ?4",
                params![summary, to_json(&sources)?, at, id.as_str()],
            )
            .map_err(backend)?;
            tx.execute(
                "INSERT INTO proposal_drafts (proposal_id, content) VALUES (?1, ?2) \
                 ON CONFLICT (proposal_id) DO UPDATE SET content = excluded.content",
                params![id.as_str(), to_json(draft)?],
            )
            .map_err(backend)?;
            tx.commit().map_err(backend)
        })
    }

    fn change_proposal(&self, change: &ProposalChange) -> Result<ProposalRecord> {
        self.with(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            let record = apply_change(&tx, change)?;
            tx.commit().map_err(backend)?;
            Ok(record)
        })
    }

    fn revisions(
        &self,
        id: &ProposalId,
        viewer: Option<&AccountId>,
    ) -> Result<Vec<RevisionRecord>> {
        self.with(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT r.proposal_id, r.seq, r.content, r.created_at FROM proposal_revisions r \
                     JOIN proposals p ON p.id = r.proposal_id \
                     WHERE r.proposal_id = ?1 AND (p.submitted_at IS NOT NULL OR p.author = ?2) \
                     ORDER BY r.seq",
                )
                .map_err(backend)?;
            let rows = stmt
                .query_map(
                    params![id.as_str(), viewer.map(AccountId::as_str)],
                    row_to_revision,
                )
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|_| unreadable("revision"))
        })
    }

    fn transitions(
        &self,
        id: &ProposalId,
        viewer: Option<&AccountId>,
    ) -> Result<Vec<ProposalTransition>> {
        self.with(|conn| {
            let mut stmt = conn
                .prepare(
                    &format!("SELECT t.proposal_id, t.op, t.from_state, t.to_state, t.actor, t.reason, t.at, {} \
                     FROM proposal_transitions t JOIN proposals p ON p.id = t.proposal_id \
                     WHERE t.proposal_id = ?1 AND (p.submitted_at IS NOT NULL OR p.author = ?2) \
                     ORDER BY t.seq", operator_column(conn)?),
                )
                .map_err(backend)?;
            let rows = stmt
                .query_map(
                    params![id.as_str(), viewer.map(AccountId::as_str)],
                    row_to_transition,
                )
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|_| unreadable("transition"))
        })
    }

    fn last_transition_position(&self, id: &ProposalId) -> Result<Option<i64>> {
        self.with(|conn| {
            conn.query_row(
                "SELECT MAX(seq) FROM proposal_transitions WHERE proposal_id = ?1",
                params![id.as_str()],
                |row| row.get::<_, Option<i64>>(0),
            )
            .map_err(backend)
        })
    }

    fn transition_at(
        &self,
        wiki: &WikiId,
        position: i64,
    ) -> Result<Option<(ProposalId, ProposalTransition)>> {
        self.with(|conn| {
            conn.query_row(
                &format!("SELECT t.proposal_id, t.op, t.from_state, t.to_state, t.actor, t.reason, t.at, {} \
                 FROM proposal_transitions t JOIN proposals p ON p.id = t.proposal_id \
                 WHERE t.seq = ?1 AND p.wiki_id = ?2", operator_column(conn)?),
                params![position, wiki.as_str()],
                row_to_transition,
            )
            .optional()
            .map_err(backend)
            .map(|found| found.map(|t| (t.proposal.clone(), t)))
        })
    }

    fn add_comment(&self, comment: &CommentRecord, states: &[ProposalState]) -> Result<()> {
        self.with(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            let state = state_of(&tx, &comment.proposal)?;
            let Some(author) = comment.author.account() else {
                return Err(StoreError::AccountNotFound);
            };
            if !account_known(&tx, author)? {
                return Err(StoreError::AccountNotFound);
            }
            if !states.contains(&state)
                || comment.revision != latest_revision(&tx, &comment.proposal)?
            {
                return Err(StoreError::StateChanged);
            }
            if let Some(parent) = &comment.parent
                && !probe(
                    &tx,
                    "SELECT 1 FROM proposal_comments WHERE id = ?1 AND proposal_id = ?2",
                    &[parent.as_str(), comment.proposal.as_str()],
                )?
            {
                return Err(StoreError::NotFound);
            }
            let anchor = comment.anchor.as_ref().map(to_json).transpose()?;
            tx.execute(
                "INSERT INTO proposal_comments (id, seq, proposal_id, revision, author, parent, body, \
                 anchor, created_at) VALUES (?1, (SELECT COALESCE(MAX(seq), 0) + 1 FROM proposal_comments), \
                 ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    comment.id.as_str(),
                    comment.proposal.as_str(),
                    comment.revision,
                    author.as_str(),
                    comment.parent.as_ref().map(CommentId::as_str),
                    comment.body,
                    anchor,
                    comment.created_at
                ],
            )
            .map_err(write_refusal)?;
            tx.commit().map_err(backend)
        })
    }

    fn comments(&self, id: &ProposalId, viewer: Option<&AccountId>) -> Result<Vec<CommentRecord>> {
        self.with(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT c.id, c.proposal_id, c.revision, c.author, c.parent, c.body, c.anchor, \
                     c.created_at FROM proposal_comments c JOIN proposals p ON p.id = c.proposal_id \
                     WHERE c.proposal_id = ?1 AND (p.submitted_at IS NOT NULL OR p.author = ?2) \
                     ORDER BY c.seq",
                )
                .map_err(backend)?;
            let rows = stmt
                .query_map(
                    params![id.as_str(), viewer.map(AccountId::as_str)],
                    row_to_comment,
                )
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|_| unreadable("comment"))
        })
    }

    fn add_decision(&self, decision: &DecisionRecord) -> Result<()> {
        self.add_decision_with(decision, &[])
    }

    fn decisions(
        &self,
        id: &ProposalId,
        viewer: Option<&AccountId>,
    ) -> Result<Vec<DecisionRecord>> {
        self.with(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT d.id, d.proposal_id, d.revision, d.reviewer, d.kind, d.body, d.created_at, d.reviewer_rung, d.policy_block \
                     FROM proposal_decisions d JOIN proposals p ON p.id = d.proposal_id \
                     WHERE d.proposal_id = ?1 AND (p.submitted_at IS NOT NULL OR p.author = ?2) \
                     ORDER BY d.seq",
                )
                .map_err(backend)?;
            let rows = stmt
                .query_map(
                    params![id.as_str(), viewer.map(AccountId::as_str)],
                    row_to_decision,
                )
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|_| unreadable("decision"))
        })
    }

    fn wiki_decisions(&self, wiki: &WikiId) -> Result<Vec<DecisionRecord>> {
        self.with(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT d.id, d.proposal_id, d.revision, d.reviewer, d.kind, d.body, d.created_at, d.reviewer_rung, d.policy_block \
                     FROM proposal_decisions d JOIN proposals p ON p.id = d.proposal_id \
                     WHERE p.wiki_id = ?1 AND p.submitted_at IS NOT NULL ORDER BY d.seq",
                )
                .map_err(backend)?;
            let rows = stmt
                .query_map(params![wiki.as_str()], row_to_decision)
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|_| unreadable("decision"))
        })
    }

    fn open_count(&self, wiki: &WikiId, author: &AccountId) -> Result<u64> {
        self.with(|conn| {
            let n: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM proposals WHERE wiki_id = ?1 AND author = ?2 \
                     AND state IN ('draft', 'held-for-review', 'needs-revision')",
                    params![wiki.as_str(), author.as_str()],
                    |r| r.get(0),
                )
                .map_err(backend)?;
            Ok(count(n))
        })
    }

    fn opened_since(
        &self,
        wiki: &WikiId,
        author: Option<&AccountId>,
        since: i64,
    ) -> Result<Vec<i64>> {
        self.with(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT created_at FROM proposals WHERE wiki_id = ?1 AND created_at >= ?2 \
                     AND (?3 IS NULL OR author = ?3) ORDER BY created_at",
                )
                .map_err(backend)?;
            let rows = stmt
                .query_map(
                    params![wiki.as_str(), since, author.map(AccountId::as_str)],
                    |r| r.get::<_, i64>(0),
                )
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(backend)
        })
    }

    fn submitted_since(&self, wiki: &WikiId, since: i64) -> Result<Vec<(AccountId, i64)>> {
        self.with(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT author, submitted_at FROM proposals WHERE wiki_id = ?1 \
                     AND author IS NOT NULL AND submitted_at IS NOT NULL AND submitted_at >= ?2 ORDER BY submitted_at",
                )
                .map_err(backend)?;
            let rows = stmt
                .query_map(params![wiki.as_str(), since], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                })
                .map_err(backend)?;
            rows.map(|row| {
                let (author, at) = row.map_err(backend)?;
                let author = AccountId::parse(&author).ok_or_else(|| backend(invalid("author")))?;
                Ok((author, at))
            })
            .collect()
        })
    }

    fn comments_since(&self, wiki: &WikiId, author: &AccountId, since: i64) -> Result<Vec<i64>> {
        self.with(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT c.created_at FROM proposal_comments c JOIN proposals p ON p.id = c.proposal_id \
                     WHERE p.wiki_id = ?1 AND c.author = ?2 AND c.created_at >= ?3 ORDER BY c.created_at",
                )
                .map_err(backend)?;
            let rows = stmt
                .query_map(params![wiki.as_str(), author.as_str(), since], |r| {
                    r.get::<_, i64>(0)
                })
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(backend)
        })
    }
}

#[cfg(test)]
mod tests;
