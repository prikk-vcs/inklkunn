//! Permanent removal in the SQLite store (RFC 013 D-6, D-9; handoff 013 RM-T1): version 20 on demand, the rebuild act,
//! the **one rewrite**, and the clean file.
//!
//! **The store stays append-only to every path but [`SqliteStore::rewrite_for_removal`].** That path drops the triggers
//! of the tables it rewrites, inside its one immediate transaction, and remakes them from the migrations' own text before
//! it commits; a kill anywhere before the commit leaves the store as it was, triggers and all.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use super::{
    MIGRATIONS, REMOVAL_VERSION, SCHEMA_VERSION, SqliteStore, backend, derived, guard,
    read_version, v20_sql,
};
use crate::removal::{
    AUTHOR_TABLES, AccountDeletion, BLOCK_COLUMNS, CONTENT_COLUMNS, CleanUp, DIGEST_COLUMNS,
    MovedBlock, RebuildAct, RebuildBlock, RebuildEnd, RebuildEntry, RebuildState, Rewrite,
    TEXT_COLUMNS, TextCell, message_digest,
};
use crate::{
    AccountId, Anchor, OverlapText, ProposalId, RemovalStore, Result, RevisionContent, StoreError,
    WikiId,
};

/// How long one try of the closing checkpoint may hold the write lock while it waits for readers.
const CHECKPOINT_TRY: Duration = Duration::from_millis(100);

/// The table's primary key, in order: how a rewritten row is named in the record, and how a redaction names it.
fn key_columns(table: &str) -> &'static [&'static str] {
    match table {
        "acceptance_results" => &["acceptance_id"],
        "block_seen" => &["wiki_id", "block_id"],
        "proposal_drafts" | "proposal_rollbacks" => &["proposal_id"],
        "proposal_revisions" => &["proposal_id", "seq"],
        "proposal_transitions" | "proposal_overlaps" => &["seq"],
        "rebuild_blocks" => &["act_id", "number"],
        "system_act_ends" => &["act_id"],
        _ => &["id"],
    }
}

/// The condition that keeps a statement on the rows of the wiki `?1`.
fn scope(table: &str) -> &'static str {
    match table {
        "acceptance_results" => "acceptance_id IN (SELECT id FROM acceptances WHERE wiki_id = ?1)",
        "system_act_ends" => "act_id IN (SELECT id FROM system_acts WHERE wiki_id = ?1)",
        "rebuild_blocks" => "act_id IN (SELECT id FROM rebuild_acts WHERE wiki_id = ?1)",
        "proposal_comments"
        | "proposal_decisions"
        | "proposal_drafts"
        | "proposal_overlaps"
        | "proposal_revisions"
        | "proposal_rollbacks"
        | "proposal_transitions" => "proposal_id IN (SELECT id FROM proposals WHERE wiki_id = ?1)",
        _ => "wiki_id = ?1",
    }
}

fn is_block_id(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// What a creation's record keeps where an act of another kind keeps a block (all zeros): no block, never moved.
const NO_BLOCK: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn refused(what: &str) -> StoreError {
    StoreError::Backend(format!("the removal's rewrite was refused: {what}"))
}

/// **The people who held a proposal** (as the notifier counts them): who reviewed it, who commented on it, and whose role may accept in its wiki, not
/// the account itself, never one that is disabled or deleted, **and only those who may read it** (RM-N8). Each once.
fn holders_of(
    tx: &Transaction<'_>,
    proposal: &ProposalId,
    wiki: &WikiId,
    not: &AccountId,
    accept_from: crate::access::Role,
) -> Result<Vec<String>> {
    let mut who: BTreeSet<String> = BTreeSet::new();
    for sql in [
        "SELECT reviewer FROM proposal_decisions WHERE proposal_id = ?1",
        "SELECT author FROM proposal_comments WHERE proposal_id = ?1 AND author IS NOT NULL",
    ] {
        let mut statement = tx.prepare(sql).map_err(backend)?;
        let rows = statement
            .query_map(params![proposal.as_str()], |r| r.get::<_, String>(0))
            .map_err(backend)?;
        for row in rows {
            who.insert(row.map_err(backend)?);
        }
    }
    {
        let mut statement = tx
            .prepare("SELECT account_id, role FROM role_grants WHERE wiki_id = ?1")
            .map_err(backend)?;
        let rows = statement
            .query_map(params![wiki.as_str()], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(backend)?;
        for row in rows {
            let (account, role) = row.map_err(backend)?;
            if crate::access::Role::parse(&role).is_some_and(|r| r >= accept_from) {
                who.insert(account);
            }
        }
    }
    who.remove(not.as_str());
    // **Who may read it is core's rule, not this store's** (RM-O8): the caller asks the authorizer, before the transaction, of each person
    // here (`holders_of_open_proposals`) and passes the ones who may; this tells only those, and only those who are enabled still.
    let mut told = Vec::new();
    for account in who {
        let enabled: bool = tx
            .query_row(
                "SELECT disabled = 0 FROM accounts WHERE id = ?1",
                params![account],
                |r| r.get(0),
            )
            .optional()
            .map_err(backend)?
            .unwrap_or(false);
        if enabled {
            told.push(account);
        }
    }
    Ok(told)
}

/// Write the mark of a deleted account, with the tag its label has; the tag.
fn mark_in(tx: &Transaction<'_>, account: &AccountId, at: i64) -> Result<String> {
    let others: Vec<AccountId> = {
        let mut statement = tx
            .prepare("SELECT account_id FROM account_deletions")
            .map_err(backend)?;
        let rows = statement
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(backend)?;
        let ids: Vec<String> = rows.collect::<rusqlite::Result<_>>().map_err(backend)?;
        ids.iter().filter_map(|s| AccountId::parse(s)).collect()
    };
    let tag = crate::former_member_tag_among(account, &others).to_owned();
    tx.execute(
        "INSERT INTO account_deletions (account_id, at, tag) VALUES (?1, ?2, ?3)",
        params![account.as_str(), at, tag],
    )
    .map_err(super::proposal::write_refusal)?;
    Ok(tag)
}

/// Add version 20 inside the caller's transaction, if the store does not have it. Never by `open`, and never by a plan.
fn ensure_version(tx: &Transaction<'_>) -> Result<()> {
    match read_version(tx)? {
        Some(v) if v == REMOVAL_VERSION => {
            // **The guard has a version of its own** (RM-I14): a store whose guard is not this build's gets the triggers made again
            // (dropped, and written as this build writes them), and its version recorded. Nothing has released a store at 20.
            let recorded: Option<String> = tx
                .query_row(
                    "SELECT value FROM schema_meta WHERE key = ?1",
                    params![guard::VERSION_KEY],
                    |r| r.get(0),
                )
                .optional()
                .map_err(backend)?;
            if recorded.as_deref() != Some(guard::GUARD_VERSION.to_string().as_str()) {
                let names: Vec<String> = {
                    let mut statement = tx
                        .prepare("SELECT name FROM sqlite_master WHERE type = 'trigger' AND name LIKE ?1 ESCAPE '\\'")
                        .map_err(backend)?;
                    let like = format!("{}%", guard::TRIGGER_PREFIX.replace('_', "\\_"));
                    let rows = statement
                        .query_map(params![like], |r| r.get(0))
                        .map_err(backend)?;
                    rows.collect::<rusqlite::Result<_>>().map_err(backend)?
                };
                for name in names {
                    tx.execute_batch(&format!("DROP TRIGGER \"{name}\""))
                        .map_err(backend)?;
                }
                tx.execute_batch(&guard::triggers_sql()).map_err(backend)?;
                tx.execute(
                    "INSERT OR REPLACE INTO schema_meta (key, value) VALUES (?1, ?2)",
                    params![guard::VERSION_KEY, guard::GUARD_VERSION.to_string()],
                )
                .map_err(backend)?;
            }
            Ok(())
        }
        Some(v) if v == SCHEMA_VERSION => {
            tx.execute_batch(&v20_sql()).map_err(backend)?;
            tx.execute(
                "UPDATE schema_meta SET value = ?1 WHERE key = 'schema_version'",
                params![REMOVAL_VERSION.to_string()],
            )
            .map_err(backend)?;
            Ok(())
        }
        other => Err(StoreError::SchemaVersion {
            found: other.map_or_else(|| "(none)".to_owned(), |v| v.to_string()),
            known: REMOVAL_VERSION,
        }),
    }
}

/// Is there a table of version 20 by this name? A store that has none answers every read as for an empty one.
fn has(conn: &Connection, table: &str) -> Result<bool> {
    conn.query_row(
        "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
        params![table],
        |_| Ok(()),
    )
    .optional()
    .map(|found| found.is_some())
    .map_err(backend)
}

/// What a write of the run is made with: deleted and rewritten content is overwritten with zeros, and nothing the
/// statements sort or journal goes to a temporary file.
fn run_pragmas(conn: &Connection) -> Result<()> {
    conn.execute_batch("PRAGMA secure_delete = ON; PRAGMA temp_store = MEMORY;")
        .map_err(backend)
}

/// The triggers of a connection's database, by name: the table and the statement.
fn triggers(conn: &Connection) -> Result<BTreeMap<String, (String, String)>> {
    let mut statement = conn
        .prepare("SELECT name, tbl_name, sql FROM sqlite_master WHERE type = 'trigger'")
        .map_err(backend)?;
    let rows = statement
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                (r.get::<_, String>(1)?, r.get::<_, String>(2)?),
            ))
        })
        .map_err(backend)?;
    rows.collect::<rusqlite::Result<_>>().map_err(backend)
}

/// The triggers **as the migrations write them**: a fresh database made from their text, read back.
fn migration_triggers() -> Result<BTreeMap<String, (String, String)>> {
    let mut conn = Connection::open_in_memory().map_err(backend)?;
    let tx = conn.transaction().map_err(backend)?;
    for (_, sql) in MIGRATIONS {
        tx.execute_batch(sql).map_err(backend)?;
    }
    tx.execute_batch(&v20_sql()).map_err(backend)?;
    tx.commit().map_err(backend)?;
    triggers(&conn)
}

/// The new value of a column that holds JSON must still be what its reader reads.
fn check_value(table: &str, column: &str, value: &str) -> Result<()> {
    let readable = match (table, column) {
        ("proposals", "sources") => serde_json::from_str::<Vec<String>>(value).is_ok(),
        ("proposal_comments", "anchor") => serde_json::from_str::<Anchor>(value).is_ok(),
        ("proposal_overlaps", "texts") => serde_json::from_str::<Vec<OverlapText>>(value).is_ok(),
        _ => true,
    };
    if readable {
        Ok(())
    } else {
        Err(refused("a redacted value is not what its column holds"))
    }
}

/// Do two values say the same thing in their column (RM-K2)? Text, as it is; a column that holds JSON, as what it holds: the order of
/// an object's keys and the spaces between them say nothing, and a redaction written with another order of keys changes nothing.
fn same_value(table: &str, column: &str, old: &str, new: &str) -> bool {
    if old == new {
        return true;
    }
    match (table, column) {
        ("proposals", "sources") => same_parsed::<Vec<String>>(old, new),
        ("proposal_comments", "anchor") => same_parsed::<Anchor>(old, new),
        ("proposal_overlaps", "texts") => same_parsed::<Vec<OverlapText>>(old, new),
        _ => false,
    }
}

fn same_parsed<T: serde::de::DeserializeOwned + PartialEq>(old: &str, new: &str) -> bool {
    match (
        serde_json::from_str::<T>(old),
        serde_json::from_str::<T>(new),
    ) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// The key of a row as the record keeps it.
fn row_key(parts: &[String]) -> String {
    parts.join("/")
}

/// **What the plan read is still so** (RM-H9), by SQL alone: each cell the rewrite redacts is as the plan read it, and each act the
/// removal removes still has a hide in force. A cell the plan did not read is not redacted either (the redactions are checked
/// against the digests listed).
fn check_plan_still_holds(tx: &Transaction<'_>, rewrite: &Rewrite) -> Result<()> {
    for c in &rewrite.was {
        let keys = key_columns(c.table);
        if c.key.len() != keys.len() {
            return Err(refused("a cell's key is not the table's"));
        }
        let condition: Vec<String> = keys
            .iter()
            .enumerate()
            .map(|(i, k)| format!("{k} = ?{}", i + 2))
            .collect();
        let sql = format!(
            "SELECT CAST({} AS TEXT) FROM {} WHERE {} AND {}",
            c.column,
            c.table,
            scope(c.table),
            condition.join(" AND ")
        );
        let mut args: Vec<&str> = vec![rewrite.wiki.as_str()];
        args.extend(c.key.iter().map(String::as_str));
        let now: Option<String> = tx
            .query_row(&sql, rusqlite::params_from_iter(args), |r| r.get(0))
            .optional()
            .map_err(backend)?;
        if now.map(|v| message_digest(&v)).as_deref() != Some(c.digest.as_str()) {
            return Err(StoreError::PlanChanged);
        }
    }
    for act in &rewrite.hides {
        let held: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM tombstones h WHERE h.wiki_id = ?1 AND h.act_id = ?2 AND h.event = 'hide' \
                 AND NOT EXISTS (SELECT 1 FROM tombstones u WHERE u.of_event = h.id)",
                params![rewrite.wiki.as_str(), act],
                |r| r.get(0),
            )
            .map_err(backend)?;
        if held == 0 {
            return Err(StoreError::PlanChanged);
        }
    }
    Ok(())
}

/// Redact the named cells, each in exactly one row of the wiki.
fn redact(
    tx: &Transaction<'_>,
    rewrite: &Rewrite,
    touched: &mut BTreeSet<(String, String)>,
) -> Result<()> {
    for r in &rewrite.redactions {
        let listed = TEXT_COLUMNS
            .iter()
            .chain(DIGEST_COLUMNS)
            .any(|(t, c)| *t == r.table && *c == r.column);
        let keys = key_columns(r.table);
        if !listed || r.key.len() != keys.len() {
            return Err(refused("a redaction names no cell that may be redacted"));
        }
        check_value(r.table, r.column, &r.value)?;
        let condition: Vec<String> = keys
            .iter()
            .enumerate()
            .map(|(i, k)| format!("{k} = ?{}", i + 3))
            .collect();
        // **A redaction that changes nothing is refused** (RM-J1): a cell counted as redacted and written back as it was is a cell
        // that still holds the removed text, whatever the plan counted. Asked of the stored value itself, so no plan can get round it.
        let mut read_args: Vec<&str> = vec![rewrite.wiki.as_str()];
        read_args.extend(r.key.iter().map(String::as_str));
        let old: Option<String> = tx
            .query_row(
                &format!(
                    "SELECT CAST({} AS TEXT) FROM {} WHERE {} AND {}",
                    r.column,
                    r.table,
                    scope(r.table),
                    keys.iter()
                        .enumerate()
                        .map(|(i, k)| format!("{k} = ?{}", i + 2))
                        .collect::<Vec<_>>()
                        .join(" AND ")
                ),
                rusqlite::params_from_iter(read_args),
                |row| row.get(0),
            )
            .optional()
            .map_err(backend)?;
        if old
            .as_deref()
            .is_some_and(|old| same_value(r.table, r.column, old, &r.value))
        {
            return Err(refused(
                "a redaction holds the value the cell already has: nothing of it was taken out",
            ));
        }
        let sql = format!(
            "UPDATE {} SET {} = ?2 WHERE {} AND {}",
            r.table,
            r.column,
            scope(r.table),
            condition.join(" AND ")
        );
        let mut args: Vec<&str> = vec![rewrite.wiki.as_str(), &r.value];
        args.extend(r.key.iter().map(String::as_str));
        let changed = tx
            .execute(&sql, rusqlite::params_from_iter(args))
            .map_err(backend)?;
        if changed != 1 {
            return Err(refused("a redaction names a row the wiki does not have"));
        }
        touched.insert((r.table.to_owned(), row_key(&r.key)));
    }
    Ok(())
}

/// The tables whose rows a clearing of this table's author link also clears (the triggers of each are dropped for the rewrite).
pub(super) fn companion_tables(table: &str) -> &'static [&'static str] {
    match table {
        "proposals" => &[
            "acceptances",
            "proposal_comments",
            "proposal_transitions",
            "inbox_events",
        ],
        "proposal_comments" => &["inbox_events"],
        _ => &[],
    }
}

/// **D-9's one rule**, written once (RM-N6): is `account` **the last administrator who can sign in** of `wiki`? It is when it holds the
/// admin role there, **can itself sign in** (not disabled, and a sign-in name or a linked identity), and no *other* administrator can. A
/// disabled administrator is not one, and the operator can still grant another. The plan asks it through
/// [`SqliteStore::is_last_administrator`] and step 1 asks it again inside its transaction: the same question, the same SQL.
fn last_administrator_in(conn: &Connection, account: &str, wiki: &str) -> Result<bool> {
    const CAN_SIGN_IN: &str = "a.disabled = 0 AND (a.login IS NOT NULL OR EXISTS (SELECT 1 FROM account_identities i WHERE i.account_id = a.id))";
    let count = |same: bool| -> Result<i64> {
        conn.query_row(
            &format!(
                "SELECT COUNT(*) FROM role_grants g JOIN accounts a ON a.id = g.account_id \
                 WHERE g.wiki_id = ?1 AND g.role = 'admin' AND g.account_id {} ?2 AND {CAN_SIGN_IN}",
                if same { "=" } else { "<>" }
            ),
            params![wiki, account],
            |r| r.get(0),
        )
        .map_err(backend)
    };
    Ok(count(true)? > 0 && count(false)? == 0)
}

impl SqliteStore {
    /// Is `account` the last administrator who can sign in of `wiki` (RFC 013 D-9; RM-N6)? The one rule the deletion's plan and step 1 share.
    pub fn is_last_administrator(&self, account: &AccountId, wiki: &WikiId) -> Result<bool> {
        self.with(|conn| last_administrator_in(conn, account.as_str(), wiki.as_str()))
    }
}

/// Is `account` marked deleted? A store that has no deletion table has none deleted.
pub(super) fn is_deleted_account(conn: &Connection, account: &str) -> Result<bool> {
    if !has(conn, "account_deletions")? {
        return Ok(false);
    }
    conn.query_row(
        "SELECT 1 FROM account_deletions WHERE account_id = ?1",
        params![account],
        |_| Ok(true),
    )
    .optional()
    .map_err(backend)
    .map(|found| found.unwrap_or(false))
}

/// An open proposal of an account: its id, wiki and state, whether it was ever sent for review, and whether an acceptance of it is **under
/// way or sealed** (no acceptance of it ended *failed*): a proposal the operator's withdrawal must not touch (RM-O2).
type OpenProposal = (ProposalId, WikiId, crate::ProposalState, bool, bool);

/// The proposals of `account` that are open (a draft, held for review, needing revision), oldest first.
fn open_proposals_of(tx: &Transaction<'_>, account: &str) -> Result<Vec<OpenProposal>> {
    let mut statement = tx
        .prepare(
            "SELECT id, wiki_id, state, submitted_at IS NOT NULL, \
                    EXISTS (SELECT 1 FROM acceptances a WHERE a.proposal_id = proposals.id AND NOT EXISTS \
                            (SELECT 1 FROM acceptance_results r WHERE r.acceptance_id = a.id AND r.outcome = 'failed')) \
             FROM proposals WHERE author = ?1 AND state IN ('draft', 'held-for-review', 'needs-revision') ORDER BY wiki_id, seq",
        )
        .map_err(backend)?;
    statement
        .query_map(params![account], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, bool>(3)?,
                r.get::<_, bool>(4)?,
            ))
        })
        .map_err(backend)?
        .map(|row| {
            let (proposal, wiki, state, sent, under_way) = row.map_err(backend)?;
            Ok((
                ProposalId::parse(&proposal)
                    .ok_or_else(|| refused("a proposal's id is not one"))?,
                WikiId::parse(&wiki).ok_or_else(|| refused("a wiki's id is not a wiki id"))?,
                crate::ProposalState::parse(&state).ok_or_else(|| refused("a state is not one"))?,
                sent,
                under_way,
            ))
        })
        .collect()
}

/// What a withdrawal of open proposals did: those withdrawn, those kept (an acceptance under way or sealed), and how many people were told.
type Withdrawal = (Vec<(WikiId, ProposalId)>, Vec<(WikiId, ProposalId)>, usize);

/// Withdraw the open proposals of `account` as the operator's step and tell the people who held each, **except those with an acceptance under
/// way or sealed** (RM-O2). Returns what was withdrawn, what was kept, and the events written.
fn withdraw_open(
    tx: &Transaction<'_>,
    account: &AccountId,
    at: i64,
    accept_from: crate::access::Role,
    open: &[OpenProposal],
    readers: &crate::Readers,
) -> Result<Withdrawal> {
    let mut told = 0usize;
    let mut withdrawn = Vec::new();
    let mut kept = Vec::new();
    for (proposal, wiki, state, sent, under_way) in open {
        if *under_way {
            kept.push((wiki.clone(), proposal.clone()));
            continue;
        }
        // The people who held it **and may read it** (RM-O8): the readers are core's answer, asked before the transaction.
        let holders: Vec<String> = if *sent {
            holders_of(tx, proposal, wiki, account, accept_from)?
                .into_iter()
                .filter(|who| {
                    AccountId::parse(who)
                        .is_some_and(|who| readers.contains(&(proposal.clone(), who)))
                })
                .collect()
        } else {
            Vec::new()
        };
        super::proposal::apply_change(
            tx,
            &crate::ProposalChange {
                transition: crate::ProposalTransition {
                    proposal: proposal.clone(),
                    op: crate::ProposalOp::Withdraw,
                    from: Some(*state),
                    to: crate::ProposalState::Withdrawn,
                    actor: crate::Doer::Operator,
                    reason: None,
                    at,
                },
                text: None,
                revision: None,
                superseded_by: None,
            },
        )?;
        for to in holders {
            tx.execute(
                "INSERT INTO inbox_events (id, seq, account_id, wiki_id, proposal_id, kind, actor, created_at, read_at) \
                 VALUES (?1, (SELECT COALESCE(MAX(seq), 0) + 1 FROM inbox_events), ?2, ?3, ?4, ?5, NULL, ?6, NULL)",
                params![
                    crate::InboxEventId::new().as_str(),
                    to,
                    wiki.as_str(),
                    proposal.as_str(),
                    crate::inbox::InboxEventKind::WithdrawnAccountDeleted.as_str(),
                    at
                ],
            )
            .map_err(backend)?;
            told += 1;
        }
        withdrawn.push((wiki.clone(), proposal.clone()));
    }
    Ok((withdrawn, kept, told))
}

/// Clear the hidden person's id from the other rows of the item (RM-M1): for a proposal, from the steps in its log that the person made, the
/// comments the person wrote on it and the inbox events about it with the person as the actor; for a comment, from the inbox events
/// about its proposal with the person as the actor (a page masks the actor of an event by the comment's mark). Each row is recorded.
fn clear_companions(
    tx: &Transaction<'_>,
    rewrite: &Rewrite,
    unlink: &crate::removal::AuthorUnlink,
    person: &str,
    touched: &mut BTreeSet<(String, String)>,
) -> Result<()> {
    let proposal: Option<String> = match unlink.table {
        "proposals" => Some(unlink.id.clone()),
        "proposal_comments" => tx
            .query_row(
                "SELECT proposal_id FROM proposal_comments WHERE id = ?1",
                params![unlink.id],
                |r| r.get(0),
            )
            .optional()
            .map_err(backend)?,
        _ => None,
    };
    let Some(proposal) = proposal else {
        return Ok(());
    };
    let targets: &[(&str, &str, &str)] = if unlink.table == "proposals" {
        &[
            ("proposal_comments", "author", "proposal_id"),
            ("proposal_transitions", "actor", "proposal_id"),
            ("inbox_events", "actor", "proposal_id"),
            ("acceptances", "proposer", "proposal_id"),
        ]
    } else {
        &[("inbox_events", "actor", "proposal_id")]
    };
    for (table, column, of) in targets {
        let keys: Vec<String> = {
            let key = key_columns(table)
                .first()
                .ok_or_else(|| refused("a table has no key"))?;
            let mut statement = tx
                .prepare(&format!(
                    "SELECT CAST({key} AS TEXT) FROM {table} WHERE {of} = ?1 AND {column} = ?2 AND {}",
                    scope(table).replace("?1", "?3")
                ))
                .map_err(backend)?;
            statement
                .query_map(params![proposal, person, rewrite.wiki.as_str()], |r| {
                    r.get(0)
                })
                .map_err(backend)?
                .collect::<rusqlite::Result<_>>()
                .map_err(backend)?
        };
        if keys.is_empty() {
            continue;
        }
        // An inbox event's cleared actor is its own state (RM-N4), so that it is never read as an event that names nobody.
        let also = if *table == "inbox_events" {
            ", actor_removed = 1"
        } else {
            ""
        };
        tx.execute(
            &format!(
                "UPDATE {table} SET {column} = NULL{also} WHERE {of} = ?1 AND {column} = ?2 AND {}",
                scope(table).replace("?1", "?3")
            ),
            params![proposal, person, rewrite.wiki.as_str()],
        )
        .map_err(backend)?;
        for key in keys {
            touched.insert(((*table).to_owned(), row_key(std::slice::from_ref(&key))));
        }
    }
    // **The events addressed to the hidden person about the item go** (RM-N12): an event in their own inbox links them to the proposal as
    // surely as the author column does. For a proposal, every event they were told about it; for a comment, **those that are about a reply
    // to that comment** (RM-O3: an event is written with the comment that caused it; a reply to their other comment and a mention of them
    // elsewhere on the proposal stay), and the events of before the column, which do not say. Each is recorded.
    // For a proposal `?4` is empty and nothing narrows the events; for a comment it is the comment.
    let comment = if unlink.table == "proposals" {
        String::new()
    } else {
        unlink.id.clone()
    };
    let doomed: Vec<String> = {
        let mut statement = tx
            .prepare(
                "SELECT id FROM inbox_events WHERE account_id = ?1 AND proposal_id = ?2 AND wiki_id = ?3 AND (?4 = '' OR \
                 (kind IN ('replied', 'mentioned') AND (comment_id IS NULL OR comment_id IN \
                  (SELECT id FROM proposal_comments WHERE parent = ?4))))",
            )
            .map_err(backend)?;
        statement
            .query_map(
                params![person, proposal, rewrite.wiki.as_str(), comment],
                |r| r.get(0),
            )
            .map_err(backend)?
            .collect::<rusqlite::Result<_>>()
            .map_err(backend)?
    };
    for id in doomed {
        tx.execute("DELETE FROM inbox_events WHERE id = ?1", params![id])
            .map_err(backend)?;
        touched.insert((
            "inbox_events".to_owned(),
            row_key(std::slice::from_ref(&id)),
        ));
    }
    Ok(())
}

/// **Clear the author link** of each row the removal names (RFC 13 D-1, D-8): the column is `NULL` after, and the row reads as having
/// no author account. Refused: a table that has no such column, a row the wiki does not have, a link that is already clear (a removal
/// that changes nothing is not counted as one), and a proposal that is still open (its author is whose proposal it is).
fn unlink_authors(
    tx: &Transaction<'_>,
    rewrite: &Rewrite,
    touched: &mut BTreeSet<(String, String)>,
) -> Result<()> {
    for unlink in &rewrite.unlinks {
        if !AUTHOR_TABLES.contains(&unlink.table) {
            return Err(refused(
                "an author link is cleared in a table that has none",
            ));
        }
        let open = if unlink.table == "proposals" {
            "state IN ('draft', 'held-for-review', 'needs-revision')"
        } else {
            "0"
        };
        let held: Option<(Option<String>, bool)> = tx
            .query_row(
                &format!(
                    "SELECT author, {open} FROM {} WHERE {} AND id = ?2",
                    unlink.table,
                    scope(unlink.table)
                ),
                params![rewrite.wiki.as_str(), unlink.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(backend)?;
        match held {
            None => {
                return Err(refused(
                    "an author link is cleared on a row the wiki does not have",
                ));
            }
            // Cleared a moment ago by another item's clearing in this very rewrite (a proposal's own comments go with it): done.
            Some((None, _))
                if touched.contains(&(
                    unlink.table.to_owned(),
                    row_key(std::slice::from_ref(&unlink.id)),
                )) =>
            {
                continue;
            }
            Some((None, _)) => {
                return Err(refused(
                    "an author link is cleared that is already clear: nothing of it was taken out",
                ));
            }
            Some((Some(_), true)) => return Err(refused("an open proposal keeps its author")),
            Some(_) => {}
        }
        // **What the hide masked goes with the link** (RM-M1): the same account's id in the rows of the item that a page names it
        // from. Cleared only, never taken from another item, and each row is recorded.
        let person: Option<String> = held.and_then(|(author, _)| author);
        if let Some(person) = person.as_deref() {
            clear_companions(tx, rewrite, unlink, person, touched)?;
        }
        let changed = tx
            .execute(
                &format!(
                    "UPDATE {} SET author = NULL WHERE {} AND id = ?2",
                    unlink.table,
                    scope(unlink.table)
                ),
                params![rewrite.wiki.as_str(), unlink.id],
            )
            .map_err(backend)?;
        if changed != 1 {
            return Err(refused(
                "an author link is cleared on a row the wiki does not have",
            ));
        }
        touched.insert((
            unlink.table.to_owned(),
            row_key(std::slice::from_ref(&unlink.id)),
        ));
    }
    Ok(())
}

/// Redact the drafts and revisions that hold removed text, and move every base to its block's new id.
fn contents(
    tx: &Transaction<'_>,
    rewrite: &Rewrite,
    moves: &BTreeMap<&str, &str>,
    states: &BTreeMap<&str, &str>,
    state_blocks: &BTreeMap<String, String>,
    touched: &mut BTreeSet<(String, String)>,
) -> Result<()> {
    let mut redacted: BTreeMap<(String, Option<u32>), &RevisionContent> = BTreeMap::new();
    for c in &rewrite.contents {
        redacted.insert((c.proposal.clone(), c.revision), &c.content);
    }
    for (table, column) in CONTENT_COLUMNS {
        let numbered = *table == "proposal_revisions";
        let seq = if numbered { "seq" } else { "NULL" };
        let rows: Vec<(String, Option<u32>, String)> = {
            let mut statement = tx
                .prepare(&format!(
                    "SELECT proposal_id, {seq}, {column} FROM {table} WHERE {}",
                    scope(table)
                ))
                .map_err(backend)?;
            let found = statement
                .query_map(params![rewrite.wiki.as_str()], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .map_err(backend)?;
            found.collect::<rusqlite::Result<_>>().map_err(backend)?
        };
        for (proposal, number, stored) in rows {
            let was: RevisionContent = serde_json::from_str(&stored)
                .map_err(|_| refused("a proposal's content cannot be read"))?;
            let mut content: RevisionContent = match redacted.remove(&(proposal.clone(), number)) {
                // A replacement carries the base the stored content has, or it is the rewrite's wrong guess (RM-G5): the base
                // moves with the act's maps, not with whatever a caller wrote.
                Some(replacement)
                    if replacement.files == was.files && replacement.renames == was.renames =>
                {
                    // **A redaction that changes nothing is refused** (RM-J1).
                    return Err(refused(
                        "a replacement content holds the files the content already has: nothing of it was taken out",
                    ));
                }
                Some(replacement) if replacement.base == was.base => replacement.clone(),
                Some(_) => {
                    return Err(refused(
                        "a replacement content's base is not the base of the content it replaces",
                    ));
                }
                None => was,
            };
            // A base is one block and the state it left the view in, and both are of the history being replaced: one that is
            // not is a cell the rewrite would leave behind (RM-F8).
            let (Some(block), Some(state)) = (
                moves.get(content.base.block_id.as_str()),
                states.get(content.base.state_id.as_str()),
            ) else {
                return Err(refused(
                    "a draft's or a revision's base is not of the history the act rebuilds",
                ));
            };
            // And the state is of **that block**: a pair that names one block's state beside another block's id would move
            // to a pair no view ever had.
            if state_blocks
                .get(content.base.state_id.as_str())
                .map(String::as_str)
                != Some(content.base.block_id.as_str())
            {
                return Err(refused(
                    "a draft's or a revision's base names a state that is not of its block",
                ));
            }
            content.base.block_id = (*block).to_owned();
            content.base.state_id = (*state).to_owned();
            let text = serde_json::to_string(&content).map_err(|e| refused(&e.to_string()))?;
            if text == stored {
                continue;
            }
            let which = if numbered { " AND seq = ?3" } else { "" };
            let sql = format!("UPDATE {table} SET {column} = ?1 WHERE proposal_id = ?2{which}");
            match number {
                Some(n) => tx.execute(&sql, params![text, proposal, n]),
                None => tx.execute(&sql, params![text, proposal]),
            }
            .map_err(backend)?;
            let mut key = vec![proposal];
            key.extend(number.map(|n| n.to_string()));
            touched.insert(((*table).to_owned(), row_key(&key)));
        }
    }
    if redacted.is_empty() {
        Ok(())
    } else {
        Err(refused(
            "a redaction names a draft or revision the wiki does not have",
        ))
    }
}

/// **Replace the copy of each moved act's message** with the message its block is rebuilt with, and the digest of it
/// (RM-F5): an intent's or a system act's `message` says `Base: <old block>`, and reconciliation and recovery find an act
/// by the digest of what it sealed. A copy redacted in place would never match a block the repository holds. An act that
/// sealed no block of the wiki keeps what it has: a message that was never sealed is not in the repository. The rows are
/// those whose sealed block the act moves, so the replacement is the act's own message for exactly that block.
fn replace_messages(
    tx: &Transaction<'_>,
    rewrite: &Rewrite,
    touched: &mut BTreeSet<(String, String)>,
) -> Result<()> {
    let moved: std::collections::HashMap<&str, &str> = rewrite
        .blocks
        .iter()
        .map(|(old, new)| (old.as_str(), new.as_str()))
        .collect();
    for (table, result, key) in [
        (
            "intents",
            "acceptance_results r JOIN intents i ON i.acceptance_id = r.acceptance_id",
            "i.id",
        ),
        (
            "system_acts",
            "system_act_ends r JOIN system_acts i ON i.id = r.act_id",
            "i.id",
        ),
    ] {
        let rows: Vec<(String, String)> = {
            let mut statement = tx
                .prepare(&format!(
                    "SELECT {key}, b.message FROM {result} \
                     JOIN rebuild_blocks b ON b.act_id = ?2 AND b.old_block = r.block_id \
                     WHERE i.wiki_id = ?1 AND r.outcome = 'sealed'"
                ))
                .map_err(backend)?;
            let found = statement
                .query_map(params![rewrite.wiki.as_str(), rewrite.act], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .map_err(backend)?;
            found.collect::<rusqlite::Result<_>>().map_err(backend)?
        };
        for (id, message) in rows {
            // The act could not know the new ids when it was recorded, so it records `Base:` as the old block's id and the
            // rebuild sealed the new one's: the copy the store keeps is the sealed message, whose digest reconciliation and
            // recovery look for.
            let message = crate::removal::with_new_bases(&message, &|old| {
                moved.get(old).map(|new| (*new).to_owned())
            })
            .map_err(|_| {
                refused("a moved act's message names a base block the removal does not move")
            })?;
            let changed = tx
                .execute(
                    &format!("UPDATE {table} SET message = ?2, message_digest = ?3 WHERE id = ?1"),
                    params![id, message, message_digest(&message)],
                )
                .map_err(backend)?;
            if changed != 1 {
                return Err(refused("a moved act's message could not be replaced"));
            }
            touched.insert((table.to_owned(), id));
        }
    }
    Ok(())
}

/// **Replace the digest of each moved act's change** with the digest of the change the rebuild sealed in its place (RM-G4): an
/// acceptance's and a system act's `digest` commit to the text of the change they sealed, and a digest of removed content
/// confirms a guess of it. An acceptance that sealed nothing (it failed) never made history and keeps its own.
fn replace_digests(
    tx: &Transaction<'_>,
    rewrite: &Rewrite,
    touched: &mut BTreeSet<(String, String)>,
) -> Result<()> {
    for (table, from) in [
        (
            "acceptances",
            "acceptance_results r JOIN acceptances i ON i.id = r.acceptance_id",
        ),
        (
            "system_acts",
            "system_act_ends r JOIN system_acts i ON i.id = r.act_id",
        ),
    ] {
        let rows: Vec<(String, String)> = {
            let mut statement = tx
                .prepare(&format!(
                    "SELECT i.id, b.change_digest FROM {from} \
                     JOIN rebuild_blocks b ON b.act_id = ?2 AND b.old_block = r.block_id \
                     WHERE i.wiki_id = ?1 AND r.outcome = 'sealed'"
                ))
                .map_err(backend)?;
            let found = statement
                .query_map(params![rewrite.wiki.as_str(), rewrite.act], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .map_err(backend)?;
            found.collect::<rusqlite::Result<_>>().map_err(backend)?
        };
        for (id, digest) in rows {
            let changed = tx
                .execute(
                    &format!("UPDATE {table} SET digest = ?2 WHERE id = ?1"),
                    params![id, digest],
                )
                .map_err(backend)?;
            if changed != 1 {
                return Err(refused("a moved act's digest could not be replaced"));
            }
            touched.insert((table.to_owned(), id));
        }
    }
    Ok(())
}

/// Move every column that holds a block id from the old id to the new one, the old ids held in the temporary table.
fn block_columns(
    tx: &Transaction<'_>,
    wiki: &WikiId,
    moves: &BTreeMap<&str, &str>,
    touched: &mut BTreeSet<(String, String)>,
) -> Result<()> {
    for (table, column) in BLOCK_COLUMNS {
        let mut condition = format!("{} AND {column} IN (SELECT old FROM moving)", scope(table));
        // Of the items a tombstone names, only a page's revision is a block.
        if (*table, *column) == ("tombstones", "item_id") {
            condition.push_str(" AND item_kind = 'page-revision'");
        }
        // **Nothing is left behind** (RM-F8): after the move, no block id of this wiki is one the act did not give a new id
        // (a hide on a block that is gone would hide nothing). Checked in each column, and in the same transaction.
        let keys = key_columns(table);
        let select: Vec<String> = keys.iter().map(|k| format!("CAST({k} AS TEXT)")).collect();
        let found: Vec<Vec<String>> = {
            let mut statement = tx
                .prepare(&format!(
                    "SELECT {} FROM {table} WHERE {condition}",
                    select.join(", ")
                ))
                .map_err(backend)?;
            let rows = statement
                .query_map(params![wiki.as_str()], |r| {
                    (0..keys.len()).map(|i| r.get(i)).collect()
                })
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<_>>().map_err(backend)?
        };
        if !found.is_empty() {
            tx.execute(
                &format!(
                    "UPDATE {table} SET {column} = (SELECT new FROM moving WHERE old = {table}.{column}) \
                     WHERE {condition}"
                ),
                params![wiki.as_str()],
            )
            .map_err(backend)?;
        }
        let mut left = format!(
            "SELECT COUNT(*) FROM {table} WHERE {} AND {column} IS NOT NULL AND length({column}) = 64 \
             AND {column} NOT GLOB '*[^0-9a-f]*' AND {column} NOT IN (SELECT new FROM moving) \
             AND {column} <> '{NO_BLOCK}'",
            scope(table)
        );
        if (*table, *column) == ("tombstones", "item_id") {
            left.push_str(" AND item_kind = 'page-revision'");
        }
        let behind: i64 = tx
            .query_row(&left, params![wiki.as_str()], |r| r.get(0))
            .map_err(backend)?;
        if behind != 0 {
            return Err(refused(&format!(
                "{table}.{column} holds {behind} block id(s) of this wiki that the act does not move"
            )));
        }
        for mut key in found {
            // A key that holds the column moved is named as it is now.
            for (part, name) in key.iter_mut().zip(keys) {
                if name == column
                    && let Some(new) = moves.get(part.as_str())
                {
                    *part = (*new).to_owned();
                }
            }
            touched.insert(((*table).to_owned(), row_key(&key)));
        }
    }
    Ok(())
}

impl SqliteStore {
    /// Record the rebuild act of a removal, **the run's first write**: version 20 is added with it, in one transaction.
    pub fn record_rebuild(&self, act: &RebuildAct) -> Result<()> {
        self.with(|conn| {
            run_pragmas(conn)?;
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            ensure_version(&tx)?;
            // **One open act of a wiki at a time, and none beside an open recovery** (RM-G5): a second one would plan over
            // blocks the first is about to move, and a recovery plan kept across a removal would point at dead ids.
            let open_removal: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM rebuild_acts a WHERE a.wiki_id = ?1 \
                     AND NOT EXISTS (SELECT 1 FROM rebuild_ends e WHERE e.act_id = a.id)",
                    params![act.wiki.as_str()],
                    |r| r.get(0),
                )
                .map_err(backend)?;
            if open_removal != 0 {
                return Err(StoreError::Backend(
                    "a removal cannot be recorded: this wiki has a removal that has not ended".to_owned(),
                ));
            }
            let open_recovery: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM recovery_acts a WHERE a.wiki_id = ?1 \
                     AND NOT EXISTS (SELECT 1 FROM recovery_act_ends e WHERE e.act_id = a.id)",
                    params![act.wiki.as_str()],
                    |r| r.get(0),
                )
                .map_err(backend)?;
            if open_recovery != 0 {
                return Err(StoreError::Backend(
                    "a removal cannot be recorded: this wiki has a recovery that has not ended".to_owned(),
                ));
            }
            tx.execute(
                "INSERT INTO rebuild_acts (id, seq, wiki_id, plan_digest, repo_name, keys_name, created_at) \
                 VALUES (?1, (SELECT COALESCE(MAX(seq), 0) + 1 FROM rebuild_acts), ?2, ?3, ?4, ?5, ?6)",
                params![
                    act.id,
                    act.wiki.as_str(),
                    act.plan_digest,
                    act.repo_name,
                    act.keys_name,
                    act.created_at
                ],
            )
            .map_err(super::proposal::write_refusal)?;
            for (number, block) in act.blocks.iter().enumerate() {
                // The one refusal of a block with no message, in the store's own sentence: the table's `CHECK` would also
                // refuse it, but with a constraint's name (RM-G7).
                if block.message.is_empty() {
                    return Err(StoreError::Backend(
                        "a removal cannot be recorded: a block is recorded with no message to seal it with"
                            .to_owned(),
                    ));
                }
                tx.execute(
                    "INSERT INTO rebuild_blocks \
                     (act_id, number, old_block, message, change_digest, no_effect) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        act.id,
                        i64::try_from(number).map_err(|_| refused("too many blocks"))?,
                        block.old_block,
                        block.message,
                        block.change_digest,
                        block.no_effect
                    ],
                )
                .map_err(super::proposal::write_refusal)?;
                if block.states.is_empty() {
                    return Err(refused("a block is recorded with no state of any view"));
                }
                for state in &block.states {
                    tx.execute(
                        "INSERT INTO rebuild_states (act_id, number, view, old_state) VALUES (?1, ?2, ?3, ?4)",
                        params![
                            act.id,
                            i64::try_from(number).map_err(|_| refused("too many blocks"))?,
                            state.view,
                            state.old_state
                        ],
                    )
                    .map_err(super::proposal::write_refusal)?;
                }
            }
            tx.commit().map_err(backend)
        })
    }

    /// The rebuild acts of a wiki, oldest first.
    pub fn rebuild_acts(&self, wiki: &WikiId) -> Result<Vec<RebuildEntry>> {
        self.with(|conn| {
            if !has(conn, "rebuild_acts")? {
                return Ok(Vec::new());
            }
            let mut statement = conn
                .prepare(
                    "SELECT a.id, a.plan_digest, a.repo_name, a.keys_name, a.created_at, \
                     (SELECT MAX(phase) FROM rebuild_phases p WHERE p.act_id = a.id), e.outcome, e.at \
                     FROM rebuild_acts a LEFT JOIN rebuild_ends e ON e.act_id = a.id \
                     WHERE a.wiki_id = ?1 ORDER BY a.seq",
                )
                .map_err(backend)?;
            let mut entries = statement
                .query_map(params![wiki.as_str()], |r| {
                    let outcome: Option<String> = r.get(6)?;
                    let at: Option<i64> = r.get(7)?;
                    let end = outcome.zip(at).map(|(o, at)| {
                        let how = if o == "finished" {
                            RebuildEnd::Finished
                        } else {
                            RebuildEnd::Abandoned
                        };
                        (how, at)
                    });
                    Ok(RebuildEntry {
                        act: RebuildAct {
                            id: r.get(0)?,
                            wiki: wiki.clone(),
                            plan_digest: r.get(1)?,
                            repo_name: r.get(2)?,
                            keys_name: r.get(3)?,
                            created_at: r.get(4)?,
                            blocks: Vec::new(),
                        },
                        phase: r.get(5)?,
                        end,
                    })
                })
                .map_err(backend)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(backend)?;
            let mut blocks = conn
                .prepare(
                    "SELECT number, old_block, message, change_digest, no_effect FROM rebuild_blocks \
                     WHERE act_id = ?1 ORDER BY number",
                )
                .map_err(backend)?;
            let mut states = conn
                .prepare(
                    "SELECT view, old_state FROM rebuild_states WHERE act_id = ?1 AND number = ?2 ORDER BY view, old_state",
                )
                .map_err(backend)?;
            for entry in &mut entries {
                let numbered = blocks
                    .query_map(params![entry.act.id], |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            RebuildBlock {
                                old_block: r.get(1)?,
                                states: Vec::new(),
                                message: r.get(2)?,
                                change_digest: r.get(3)?,
                                no_effect: r.get(4)?,
                            },
                        ))
                    })
                    .map_err(backend)?
                    .collect::<rusqlite::Result<Vec<_>>>()
                    .map_err(backend)?;
                for (number, mut block) in numbered {
                    block.states = states
                        .query_map(params![entry.act.id, number], |r| {
                            Ok(RebuildState {
                                view: r.get(0)?,
                                old_state: r.get(1)?,
                            })
                        })
                        .map_err(backend)?
                        .collect::<rusqlite::Result<Vec<_>>>()
                        .map_err(backend)?;
                    entry.act.blocks.push(block);
                }
            }
            Ok(entries)
        })
    }

    /// Record that the run of `act` reached `phase` (1, 2 or 4; 3 is the rewrite's own, and 5 is the clean-up's own: each is
    /// written by that alone).
    ///
    /// **The store holds the whole order** (RFC 013 D-11): each phase is recorded only after the one before it, and only
    /// while the act has not ended; [`StoreError::StateChanged`] otherwise. The rewrite is phase 3 and needs phase 2: it
    /// is the one that changes what the store says of the wiki's blocks, and from the moment reads are not paused a
    /// running server would still read the repository the old ids belong to.
    pub fn record_rebuild_phase(&self, act: &str, phase: u8, at: i64) -> Result<()> {
        if phase == 3 || phase == 5 || !(1..=5).contains(&phase) {
            return Err(StoreError::StateChanged);
        }
        self.with(|conn| {
            let written = conn
                .execute(
                    "INSERT INTO rebuild_phases (act_id, phase, at) SELECT ?1, ?2, ?3 \
                     WHERE NOT EXISTS (SELECT 1 FROM rebuild_ends WHERE act_id = ?1) \
                       AND (?2 = 1 OR EXISTS \
                            (SELECT 1 FROM rebuild_phases WHERE act_id = ?1 AND phase = ?2 - 1))",
                    params![act, phase, at],
                )
                .map_err(super::proposal::write_refusal)?;
            if written == 1 {
                Ok(())
            } else {
                Err(StoreError::StateChanged)
            }
        })
    }

    /// End a rebuild act, once. [`StoreError::StateChanged`] for an end its phases do not allow: a run is finished only
    /// after its last phase (5, the clean-up), and abandoned only before the store's rewrite (RFC 013 D-11).
    pub fn end_rebuild(&self, act: &str, how: RebuildEnd, at: i64) -> Result<()> {
        self.with(|conn| {
            let written = conn
                .execute(
                    "INSERT INTO rebuild_ends (act_id, outcome, at) SELECT ?1, ?2, ?3 \
                     WHERE CASE WHEN ?2 = 'finished' \
                       THEN EXISTS (SELECT 1 FROM rebuild_phases WHERE act_id = ?1 AND phase = 5) \
                        AND EXISTS (SELECT 1 FROM rebuild_cleanup WHERE act_id = ?1 AND step = 'checkpoint') \
                       ELSE NOT EXISTS (SELECT 1 FROM rebuild_phases WHERE act_id = ?1 AND phase = 3) END",
                    params![act, how.as_str(), at],
                )
                .map_err(super::proposal::write_refusal)?;
            if written == 1 {
                Ok(())
            } else {
                Err(StoreError::StateChanged)
            }
        })
    }

    /// The id a block of this wiki has now, if a removal gave it a new one: always one step, whatever the number of
    /// removals since.
    pub fn moved_block(&self, wiki: &WikiId, old: &str) -> Result<Option<String>> {
        self.with(|conn| {
            if !has(conn, "block_moves")? {
                return Ok(None);
            }
            conn.query_row(
                "SELECT new_block FROM block_moves WHERE wiki_id = ?1 AND old_block = ?2",
                params![wiki.as_str(), old],
                |r| r.get(0),
            )
            .optional()
            .map_err(backend)
        })
    }

    /// **The states the act's new history has** (the new ids of the states its rewrite moved): the evidence that a repository at the
    /// wiki's path is the one this act built and not the one it replaced (RM-H8). Empty where the act's rewrite has not committed.
    pub fn new_states_of(&self, act: &str) -> Result<BTreeSet<String>> {
        self.with(|conn| {
            if !has(conn, "state_moves")? {
                return Ok(BTreeSet::new());
            }
            let mut statement = conn
                .prepare("SELECT new_state FROM state_moves WHERE act_id = ?1")
                .map_err(backend)?;
            let rows = statement
                .query_map(params![act], |r| r.get(0))
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<_>>().map_err(backend)
        })
    }

    /// **A base a client sent, as the wiki has it now** (RM-H12): a base made before a removal names a block and a state of the
    /// history that is gone. Both are moved to their new ids, in one step whatever the number of removals since; a base that names
    /// neither is the repository's now and is kept; **a base that names one and not the other is refused**, since it is a pair no
    /// view ever had.
    pub fn moved_base(&self, wiki: &WikiId, base: &crate::Base) -> Result<crate::BaseMove> {
        self.with(|conn| {
            if !has(conn, "block_moves")? || !has(conn, "state_moves")? {
                return Ok(crate::BaseMove::Kept);
            }
            let look = |table: &str,
                        old_column: &str,
                        new_column: &str,
                        old: &str|
             -> Result<Option<String>> {
                conn.query_row(
                    &format!(
                        "SELECT {new_column} FROM {table} WHERE wiki_id = ?1 AND {old_column} = ?2"
                    ),
                    params![wiki.as_str(), old],
                    |r| r.get(0),
                )
                .optional()
                .map_err(backend)
            };
            let block = look("block_moves", "old_block", "new_block", &base.block_id)?;
            let state = look("state_moves", "old_state", "new_state", &base.state_id)?;
            Ok(match (block, state) {
                (None, None) => crate::BaseMove::Kept,
                (Some(block_id), Some(state_id)) => {
                    crate::BaseMove::Moved(crate::Base { state_id, block_id })
                }
                _ => crate::BaseMove::Refused,
            })
        })
    }

    /// How many times the wiki's store rows were rewritten: what a running server compares to know that what it holds of
    /// the wiki in memory is of a repository that is gone (RFC 013 D-11, phase 5).
    pub fn removal_generation(&self, wiki: &WikiId) -> Result<u64> {
        self.with(|conn| {
            if !has(conn, "rebuild_phases")? {
                return Ok(0);
            }
            let n: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM rebuild_phases p JOIN rebuild_acts a ON a.id = p.act_id \
                     WHERE a.wiki_id = ?1 AND p.phase = 3",
                    params![wiki.as_str()],
                    |r| r.get(0),
                )
                .map_err(backend)?;
            u64::try_from(n).map_err(|_| refused("a negative count"))
        })
    }

    /// The rows the rewrite of `act` changed, as `(table, key)`.
    pub fn redacted_rows(&self, act: &str) -> Result<Vec<(String, String)>> {
        self.with(|conn| {
            if !has(conn, "redactions")? {
                return Ok(Vec::new());
            }
            let mut statement = conn
                .prepare(
                    "SELECT table_name, row_key FROM redactions WHERE act_id = ?1 ORDER BY seq",
                )
                .map_err(backend)?;
            let rows = statement
                .query_map(params![act], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<_>>().map_err(backend)
        })
    }

    /// Mark `account` deleted, **the first write of an account deletion**: version 20 is added with it. Nothing else changes (see
    /// [`SqliteStore::delete_account`] for the whole of step 1); the mark keeps the label's tag, as long as it takes to be no other
    /// deleted account's.
    pub fn mark_account_deleted(&self, account: &AccountId, at: i64) -> Result<()> {
        self.with(|conn| {
            run_pragmas(conn)?;
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            ensure_version(&tx)?;
            mark_in(&tx, account, at)?;
            tx.commit().map_err(backend)
        })
    }

    /// **Step 1 of an account deletion** (RFC 013 D-9), **in one immediate transaction**, so that a kill leaves the account as it was or as
    /// deleted, never between, and no other write comes between its parts:
    ///
    /// - **the last administrator is asked again**, with the write lock held: for each wiki where the account is an administrator, another
    ///   must be one who can sign in (enabled, with a sign-in name or a linked identity); if one is not, nothing is changed
    ///   ([`AccountDeleteStep::LastAdministrator`](crate::AccountDeleteStep::LastAdministrator));
    /// - the mark (with the tag the account is a former member by), and the account made disabled, with **no name** (`NULL`: the mark says what it
    ///   is), sign-in name, password, linked identity, session, watch, inbox or working copy of a draft, and its API tokens revoked with
    ///   their labels cleared;
    /// - **every role it holds at this moment** taken away, each as a decision of the operator's (no one acting);
    /// - **every open proposal of its own withdrawn** as the operator's own step (no account did it, and no reason text is stored), and the
    ///   people who held each told: those who reviewed or commented on it and those whose role may accept (`accept_from`), but not the account.
    ///
    /// The row, the id and the time the account was made stay. [`StoreError`] when the account is not there or is already deleted (nothing
    /// changes).
    pub fn delete_account(
        &self,
        account: &AccountId,
        at: i64,
        accept_from: crate::access::Role,
        readers: &crate::Readers,
    ) -> Result<crate::AccountDeleteStep> {
        use crate::access::Role;
        self.with(|conn| {
            run_pragmas(conn)?;
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            ensure_version(&tx)?;
            let id = account.as_str();
            let known: bool = tx
                .query_row("SELECT 1 FROM accounts WHERE id = ?1", params![id], |_| Ok(true))
                .optional()
                .map_err(backend)?
                .unwrap_or(false);
            if !known {
                return Err(StoreError::AccountNotFound);
            }
            // The roles it holds now (not the plan's snapshot), and whether each wiki keeps an administrator who can sign in.
            let held: Vec<(WikiId, Role)> = {
                let mut statement = tx
                    .prepare("SELECT wiki_id, role FROM role_grants WHERE account_id = ?1 ORDER BY wiki_id")
                    .map_err(backend)?;
                statement
                    .query_map(params![id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                    .map_err(backend)?
                    .map(|row| {
                        let (wiki, role) = row.map_err(backend)?;
                        Ok((
                            WikiId::parse(&wiki).ok_or_else(|| refused("a wiki's id is not a wiki id"))?,
                            Role::parse(&role).ok_or_else(|| refused("a role is not one"))?,
                        ))
                    })
                    .collect::<Result<_>>()?
            };
            for (wiki, role) in &held {
                if *role != Role::Admin {
                    continue;
                }
                if last_administrator_in(&tx, id, wiki.as_str())? {
                    return Ok(crate::AccountDeleteStep::LastAdministrator(wiki.clone()));
                }
            }
            let tag = mark_in(&tx, account, at)?;
            // **No name, words or otherwise**: the mark has the tag, and every surface says it in its reader's language.
            tx.execute(
                "UPDATE accounts SET display_name = NULL, login = NULL, password_hash = NULL, disabled = 1 WHERE id = ?1",
                params![id],
            )
            .map_err(backend)?;
            // The proposals it holds open, and who held each, are read before anything is changed.
            let open = open_proposals_of(&tx, id)?;
            for sql in [
                "DELETE FROM sessions WHERE account_id = ?1",
                "DELETE FROM account_identities WHERE account_id = ?1",
                "DELETE FROM watches WHERE account_id = ?1",
                "DELETE FROM inbox_events WHERE account_id = ?1",
                // The working copy of a draft is what the person typed and has not sent.
                "DELETE FROM proposal_drafts WHERE proposal_id IN (SELECT id FROM proposals WHERE author = ?1)",
            ] {
                tx.execute(sql, params![id]).map_err(backend)?;
            }
            tx.execute(
                "UPDATE api_tokens SET label = '', revoked_at = COALESCE(revoked_at, ?2) WHERE account_id = ?1",
                params![id, at],
            )
            .map_err(backend)?;
            // The roles, each a recorded decision of the operator's.
            for (wiki, role) in &held {
                super::governance::insert_grant_decision(
                    &tx,
                    &crate::governance::GrantDecisionRecord {
                        id: crate::GrantDecisionId::new(),
                        wiki: wiki.clone(),
                        at,
                        by: None,
                        policy_block: None,
                        target: account.clone(),
                        before: Some(*role),
                        after: None,
                        reason: None,
                        appeal: None,
                    },
                )?;
            }
            // The open proposals, withdrawn by the operator, and the people who held them told.
            let (withdrawn, kept, told) =
                withdraw_open(&tx, account, at, accept_from, &open, readers)?;
            tx.commit().map_err(backend)?;
            Ok(crate::AccountDeleteStep::Done(crate::StepOne {
                tag,
                roles: held,
                withdrawn,
                kept,
                told,
            }))
        })
    }

    /// **The people who held each open proposal of `account`** that was sent for review (those who reviewed or commented on it and those whose
    /// role may accept in its wiki; not the account itself, nor anyone disabled): the candidates the operator's withdrawal may tell
    /// (RM-O8). Whether each may read the proposal is core's rule, asked of the caller's authorizer, and given back to
    /// [`SqliteStore::delete_account`] as its `readers`.
    pub fn holders_of_open_proposals(
        &self,
        account: &AccountId,
        accept_from: crate::access::Role,
    ) -> Result<Vec<(WikiId, ProposalId, Vec<AccountId>)>> {
        self.with(|conn| {
            run_pragmas(conn)?;
            let tx = conn.transaction().map_err(backend)?;
            let mut out = Vec::new();
            for (proposal, wiki, _, sent, _) in open_proposals_of(&tx, account.as_str())? {
                if !sent {
                    continue;
                }
                let who = holders_of(&tx, &proposal, &wiki, account, accept_from)?
                    .iter()
                    .filter_map(|id| AccountId::parse(id))
                    .collect();
                out.push((wiki, proposal, who));
            }
            Ok(out)
        })
    }

    /// **The open proposals of a deleted account that step 1 left because an acceptance of each was under way** (RM-O2), withdrawn as step 1
    /// withdraws them (the operator's step, the holders told) **now that the acceptance of each has ended without a seal**. A proposal whose
    /// acceptance is still under way, or sealed, is left and named in `kept`. One transaction; the account must be deleted.
    pub fn withdraw_open_after_deletion(
        &self,
        account: &AccountId,
        at: i64,
        accept_from: crate::access::Role,
        readers: &crate::Readers,
    ) -> Result<Withdrawal> {
        self.with(|conn| {
            run_pragmas(conn)?;
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            ensure_version(&tx)?;
            let deleted: bool = tx
                .query_row(
                    "SELECT 1 FROM account_deletions WHERE account_id = ?1",
                    params![account.as_str()],
                    |_| Ok(true),
                )
                .optional()
                .map_err(backend)?
                .unwrap_or(false);
            if !deleted {
                return Err(refused("the account is not deleted"));
            }
            let open = open_proposals_of(&tx, account.as_str())?;
            let done = withdraw_open(&tx, account, at, accept_from, &open, readers)?;
            tx.commit().map_err(backend)?;
            Ok(done)
        })
    }

    /// Record that `wiki`'s history was rebuilt without the deleted `account`.
    pub fn record_deletion_wiki(&self, account: &AccountId, wiki: &WikiId, at: i64) -> Result<()> {
        self.with(|conn| {
            conn.execute(
                "INSERT INTO account_deletion_wikis (account_id, wiki_id, at) VALUES (?1, ?2, ?3)",
                params![account.as_str(), wiki.as_str(), at],
            )
            .map_err(super::proposal::write_refusal)?;
            Ok(())
        })
    }

    /// The deletion mark of `account`, with the wikis done.
    pub fn account_deletion(&self, account: &AccountId) -> Result<Option<AccountDeletion>> {
        self.with(|conn| {
            if !has(conn, "account_deletions")? {
                return Ok(None);
            }
            let at: Option<i64> = conn
                .query_row(
                    "SELECT at FROM account_deletions WHERE account_id = ?1",
                    params![account.as_str()],
                    |r| r.get(0),
                )
                .optional()
                .map_err(backend)?;
            let Some(at) = at else {
                return Ok(None);
            };
            let mut statement = conn
                .prepare(
                    "SELECT wiki_id FROM account_deletion_wikis WHERE account_id = ?1 ORDER BY wiki_id",
                )
                .map_err(backend)?;
            let wikis = statement
                .query_map(params![account.as_str()], |r| r.get::<_, String>(0))
                .map_err(backend)?
                .map(|id| {
                    let id = id.map_err(backend)?;
                    WikiId::parse(&id).ok_or_else(|| refused("a wiki's id is not a wiki id"))
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(Some(AccountDeletion {
                account: account.clone(),
                at,
                wikis,
            }))
        })
    }

    /// **The one rewrite of a removal** (RFC 013 D-6, D-11 phase 3), in one immediate transaction: every block id the
    /// store holds for the wiki moved to the new one, the named cells redacted, the id map composed, the wiki's derived
    /// rows dropped, and each rewritten row listed. Nothing else in the service can change an append-only row.
    ///
    /// `unchanged` answers whether what the plan covered is still so. It is asked **with the store's write lock held**,
    /// so what it reads cannot change before the commit; it must read through another connection than this store's.
    /// [`StoreError::PlanChanged`] when it says no, or when the digest is not the act's. Returns how many rows changed.
    pub fn rewrite_for_removal(&self, rewrite: &Rewrite) -> Result<u64> {
        let mut moves: BTreeMap<&str, &str> = BTreeMap::new();
        let mut news: BTreeSet<&str> = BTreeSet::new();
        for (old, new) in &rewrite.blocks {
            if !is_block_id(old)
                || !is_block_id(new)
                || moves.insert(old, new).is_some()
                || !news.insert(new)
            {
                return Err(refused("the block ids are not one new id for each old one"));
            }
        }
        if news.iter().any(|new| moves.contains_key(new)) {
            return Err(refused("a new block id is also an old one"));
        }
        let mut states: BTreeMap<&str, &str> = BTreeMap::new();
        let mut new_states: BTreeSet<&str> = BTreeSet::new();
        for (old, new) in &rewrite.states {
            if !is_block_id(old)
                || !is_block_id(new)
                || states.insert(old, new).is_some()
                || !new_states.insert(new)
            {
                return Err(refused("the state ids are not one new id for each old one"));
            }
        }
        if new_states.iter().any(|new| states.contains_key(new)) {
            return Err(refused("a new state id is also an old one"));
        }
        self.with(|conn| {
            run_pragmas(conn)?;
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(backend)?;
            let act: Option<(String, String)> = if has(&tx, "rebuild_acts")? {
                tx.query_row(
                    "SELECT wiki_id, plan_digest FROM rebuild_acts WHERE id = ?1",
                    params![rewrite.act],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(backend)?
            } else {
                None
            };
            let Some((wiki, digest)) = act else {
                return Err(StoreError::NotFound);
            };
            if wiki != rewrite.wiki.as_str() {
                return Err(StoreError::NotFound);
            }
            let ended: i64 = tx
                .query_row(
                    "SELECT (SELECT COUNT(*) FROM rebuild_ends WHERE act_id = ?1) \
                          + (SELECT COUNT(*) FROM rebuild_phases WHERE act_id = ?1 AND phase = 3)",
                    params![rewrite.act],
                    |r| r.get(0),
                )
                .map_err(backend)?;
            if ended != 0 {
                return Err(StoreError::AlreadyRecorded);
            }
            // The store holds the order of the phases (RM-F6): the rewrite follows the pause of reads. Without it a running
            // server would still read the old repository by ids this transaction is about to take from the store.
            let paused: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM rebuild_phases WHERE act_id = ?1 AND phase = 2",
                    params![rewrite.act],
                    |r| r.get(0),
                )
                .map_err(backend)?;
            if paused != 1 {
                return Err(StoreError::StateChanged);
            }
            if digest != rewrite.plan_digest {
                return Err(StoreError::PlanChanged);
            }
            check_plan_still_holds(&tx, rewrite)?;
            // Every block the rebuild sealed gets its new id, and no other: a map that leaves one out would leave a hide
            // on an id that is gone.
            let sealed: BTreeSet<String> = {
                let mut statement = tx
                    .prepare("SELECT old_block FROM rebuild_blocks WHERE act_id = ?1")
                    .map_err(backend)?;
                let rows = statement
                    .query_map(params![rewrite.act], |r| r.get(0))
                    .map_err(backend)?;
                rows.collect::<rusqlite::Result<_>>().map_err(backend)?
            };
            if !sealed.iter().map(String::as_str).eq(moves.keys().copied()) {
                return Err(refused("the block ids are not those the act records"));
            }
            let recorded: BTreeSet<String> = {
                let mut statement = tx
                    .prepare("SELECT old_state FROM rebuild_states WHERE act_id = ?1 ORDER BY old_state")
                    .map_err(backend)?;
                let rows = statement
                    .query_map(params![rewrite.act], |r| r.get(0))
                    .map_err(backend)?;
                rows.collect::<rusqlite::Result<_>>().map_err(backend)?
            };
            if !recorded.iter().map(String::as_str).eq(states.keys().copied()) {
                return Err(refused("the state ids are not those the act records"));
            }

            // **No digest of removed text is left** (RM-G4): every acceptance that sealed nothing, of a revision this rewrite
            // redacts, is given a digest again; a missing one refuses the rewrite.
            {
                let mut statement = tx
                    .prepare(
                        "SELECT a.id FROM acceptances a \
                         LEFT JOIN acceptance_results r ON r.acceptance_id = a.id \
                         WHERE a.proposal_id = ?1 AND a.revision = ?2 AND (r.outcome IS NULL OR r.outcome <> 'sealed')",
                    )
                    .map_err(backend)?;
                for content in &rewrite.contents {
                    let Some(revision) = content.revision else {
                        continue;
                    };
                    let ids: Vec<String> = statement
                        .query_map(params![content.proposal, revision], |r| r.get(0))
                        .map_err(backend)?
                        .collect::<rusqlite::Result<_>>()
                        .map_err(backend)?;
                    for id in ids {
                        let given = rewrite.redactions.iter().any(|r| {
                            r.table == "acceptances" && r.column == "digest" && r.key == [id.clone()]
                        });
                        if !given {
                            return Err(refused(
                                "an acceptance of a redacted revision that sealed nothing keeps its digest",
                            ));
                        }
                    }
                }
            }

            // The triggers of the tables about to be rewritten go, and come back as the migrations write them.
            let tables: BTreeSet<&str> = BLOCK_COLUMNS
                .iter()
                .chain(CONTENT_COLUMNS)
                .map(|(t, _)| *t)
                .chain(rewrite.redactions.iter().map(|r| r.table))
                .chain(rewrite.unlinks.iter().map(|u| u.table))
                .chain(
                    rewrite
                        .unlinks
                        .iter()
                        .flat_map(|u| companion_tables(u.table).iter().copied()),
                )
                .chain(["block_moves", "state_moves"])
                .collect();
            let written = migration_triggers()?;
            let live = triggers(&tx)?;
            let of_tables = |all: &BTreeMap<String, (String, String)>| {
                all.iter()
                    .filter(|(_, (table, _))| tables.contains(table.as_str()))
                    .map(|(name, _)| name.clone())
                    .collect::<BTreeSet<_>>()
            };
            let names = of_tables(&written);
            if of_tables(&live) != names {
                return Err(refused(
                    "the store's triggers are not the ones this build's migrations make",
                ));
            }
            for name in &names {
                tx.execute_batch(&format!("DROP TRIGGER {name}"))
                    .map_err(backend)?;
            }

            // **The removal's own writes pass the guard** (RM-H12): this transaction lists the wiki, and no other connection sees
            // the row, which is deleted again before the commit.
            tx.execute(
                &format!("INSERT OR IGNORE INTO {} (wiki_id) VALUES (?1)", guard::BYPASS_TABLE),
                params![rewrite.wiki.as_str()],
            )
            .map_err(backend)?;
            tx.execute_batch(
                "CREATE TEMP TABLE moving (old TEXT PRIMARY KEY, new TEXT NOT NULL); \
                 CREATE TEMP TABLE moving_states (old TEXT PRIMARY KEY, new TEXT NOT NULL)",
            )
            .map_err(backend)?;
            for (old, new) in &states {
                tx.execute(
                    "INSERT INTO moving_states (old, new) VALUES (?1, ?2)",
                    params![old, new],
                )
                .map_err(backend)?;
            }
            for (old, new) in &moves {
                tx.execute(
                    "INSERT INTO moving (old, new) VALUES (?1, ?2)",
                    params![old, new],
                )
                .map_err(backend)?;
            }
            let mut touched = BTreeSet::new();
            redact(&tx, rewrite, &mut touched)?;
            unlink_authors(&tx, rewrite, &mut touched)?;
            replace_messages(&tx, rewrite, &mut touched)?;
            replace_digests(&tx, rewrite, &mut touched)?;
            let state_blocks: BTreeMap<String, String> = {
                let mut statement = tx
                    .prepare(
                        "SELECT s.old_state, b.old_block FROM rebuild_states s \
                         JOIN rebuild_blocks b ON b.act_id = s.act_id AND b.number = s.number \
                         WHERE s.act_id = ?1",
                    )
                    .map_err(backend)?;
                let rows = statement
                    .query_map(params![rewrite.act], |r| Ok((r.get(0)?, r.get(1)?)))
                    .map_err(backend)?;
                rows.collect::<rusqlite::Result<_>>().map_err(backend)?
            };
            contents(&tx, rewrite, &moves, &states, &state_blocks, &mut touched)?;
            block_columns(&tx, &rewrite.wiki, &moves, &mut touched)?;
            // The map stays one step: what pointed at a block that moves now points at its newest id.
            tx.execute(
                "UPDATE block_moves SET new_block = (SELECT new FROM moving WHERE old = block_moves.new_block) \
                 WHERE wiki_id = ?1 AND new_block IN (SELECT old FROM moving)",
                params![rewrite.wiki.as_str()],
            )
            .map_err(backend)?;
            tx.execute(
                "INSERT INTO block_moves (wiki_id, old_block, new_block, act_id) \
                 SELECT ?1, old, new, ?2 FROM moving",
                params![rewrite.wiki.as_str(), rewrite.act],
            )
            .map_err(backend)?;
            // **The hides this removal removed** (RFC 013 D-8): a tombstone on the new id says *removed* and when, from this record.
            // A hide an earlier removal recorded is not recorded again, and keeps that removal's time: a proposal still open kept its
            // author link then, and a second removal of the same hide, once the proposal has closed, clears it.
            for hide in &rewrite.hides {
                tx.execute(
                    "INSERT INTO removed_hides (wiki_id, hide_act, act_id) SELECT ?1, ?2, ?3 \
                     WHERE NOT EXISTS (SELECT 1 FROM removed_hides WHERE wiki_id = ?1 AND hide_act = ?2)",
                    params![rewrite.wiki.as_str(), hide, rewrite.act],
                )
                .map_err(backend)?;
            }
            // The same for the states a view left at a block: a base is a state and its block (RM-H12).
            tx.execute(
                "UPDATE state_moves SET new_state = (SELECT new FROM moving_states WHERE old = state_moves.new_state) \
                 WHERE wiki_id = ?1 AND new_state IN (SELECT old FROM moving_states)",
                params![rewrite.wiki.as_str()],
            )
            .map_err(backend)?;
            tx.execute(
                "INSERT INTO state_moves (wiki_id, old_state, new_state, act_id) \
                 SELECT ?1, old, new, ?2 FROM moving_states",
                params![rewrite.wiki.as_str(), rewrite.act],
            )
            .map_err(backend)?;
            // **The composed map names only the act's new blocks** (RM-G5), as every other column does: an older step that was not
            // carried to the newest id would send a lookup to a block the repository no longer has.
            let stale: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM block_moves WHERE wiki_id = ?1 AND new_block NOT IN (SELECT new FROM moving)",
                    params![rewrite.wiki.as_str()],
                    |r| r.get(0),
                )
                .map_err(backend)?;
            if stale != 0 {
                return Err(refused(&format!(
                    "block_moves.new_block holds {stale} block id(s) of this wiki that the act did not give"
                )));
            }
            tx.execute_batch("DROP TABLE moving; DROP TABLE moving_states")
                .map_err(backend)?;
            for (table, key) in &touched {
                tx.execute(
                    "INSERT INTO redactions (act_id, table_name, row_key) VALUES (?1, ?2, ?3)",
                    params![rewrite.act, table, key],
                )
                .map_err(backend)?;
            }

            // The derived rows go, the wiki's rows of the search index with them. **FTS5's own `secure-delete` is not used**
            // (RM-F9): measured on a store of five wikis and a 177 MB index it made this one statement hold the write lock for
            // 106 seconds, where every other wiki's write fails after five, and it would have changed the index's format
            // for good. **The old segments of the index still hold the removed titles after this delete** (a trigram index keeps
            // every trigram with its position, so the text can be read back from them): they go with the merge that
            // `inklkunn compact` runs offline (RM-H10: the store is **due** from this commit, and a backup merges its own copy), and the
            // file's freed pages are zeroed by SQLite's own `secure_delete` (set at the top). Phase 5 is the checkpoint only.
            derived::drop_wiki(&tx, &rewrite.wiki)?;

            tx.execute(
                "INSERT INTO rebuild_phases (act_id, phase, at) VALUES (?1, 3, ?2)",
                params![rewrite.act, rewrite.at],
            )
            .map_err(backend)?;
            for name in &names {
                let (_, sql) = written
                    .get(name)
                    .ok_or_else(|| refused("a trigger has no written form"))?;
                tx.execute_batch(sql).map_err(backend)?;
            }
            tx.execute(
                &format!("DELETE FROM {} WHERE wiki_id = ?1", guard::BYPASS_TABLE),
                params![rewrite.wiki.as_str()],
            )
            .map_err(backend)?;
            let rows = u64::try_from(touched.len()).map_err(|_| refused("too many rows"))?;
            tx.commit().map_err(backend)?;
            Ok(rows)
        })
    }

    /// **Phase 5, the store's part: the checkpoint, and the record of it with its time** (RFC 013 D-6, D-11; RM-H10). Needs phase 4
    /// and no end ([`StoreError::StateChanged`] otherwise). A checkpoint already recorded is not run again, so a run whose
    /// checkpoint could not finish (a reader held the log for the whole `wait`) is asked again later. **Phase 5 is recorded when
    /// the checkpoint is**, and [`SqliteStore::end_rebuild`] finishes the act only then.
    ///
    /// **The merge of the search index is not here**: it holds the store's write lock for as long as it takes (12.3 s on a
    /// 1.75 GB store), which no online run may do. It is `inklkunn compact`'s (offline), and a backup taken while a compaction is due
    /// runs it on its private copy ([`crate::backup::snapshot`]).
    pub fn clean_up_after_removal(&self, act: &str, wait: Duration, at: i64) -> Result<CleanUp> {
        let has_phase = |n: i64| -> Result<bool> {
            self.with(|conn| {
                conn.query_row(
                    "SELECT EXISTS (SELECT 1 FROM rebuild_phases WHERE act_id = ?1 AND phase = ?2) \
                     AND NOT EXISTS (SELECT 1 FROM rebuild_ends WHERE act_id = ?1)",
                    params![act, n],
                    |r| r.get(0),
                )
                .map_err(backend)
            })
        };
        if !has_phase(4)? {
            return Err(StoreError::StateChanged);
        }
        let step = |name: &str| -> Result<Option<i64>> {
            self.with(|conn| {
                conn.query_row(
                    "SELECT millis FROM rebuild_cleanup WHERE act_id = ?1 AND step = ?2",
                    params![act, name],
                    |r| r.get(0),
                )
                .optional()
                .map_err(backend)
            })
        };
        let record = |name: &str, took: Duration| -> Result<()> {
            let millis = i64::try_from(took.as_millis()).unwrap_or(i64::MAX);
            self.with(|conn| {
                conn.execute(
                    "INSERT INTO rebuild_cleanup (act_id, step, millis, at) VALUES (?1, ?2, ?3, ?4)",
                    params![act, name, millis, at],
                )
                .map(|_| ())
                .map_err(super::proposal::write_refusal)
            })
        };
        let mut checkpoint = step("checkpoint")?;
        if checkpoint.is_none() {
            let start = Instant::now();
            if self.checkpoint_truncate(wait)? {
                record("checkpoint", start.elapsed())?;
                checkpoint = step("checkpoint")?;
            }
        }
        let done = checkpoint.is_some();
        if done && !has_phase(5)? {
            self.with(|conn| {
                conn.execute(
                    "INSERT INTO rebuild_phases (act_id, phase, at) VALUES (?1, 5, ?2)",
                    params![act, at],
                )
                .map(|_| ())
                .map_err(super::proposal::write_refusal)
            })?;
        }
        Ok(CleanUp {
            checkpoint_millis: checkpoint,
            done,
        })
    }

    /// Fold the write-ahead log into the file and empty it, waiting up to `wait` for readers to let go: `false` when they
    /// did not, and the run says so and is finished later (RFC 013 D-6). No `VACUUM`: it would lock every wiki's writes.
    pub fn checkpoint_truncate(&self, wait: Duration) -> Result<bool> {
        let start = Instant::now();
        loop {
            let busy: i64 = self.with(|conn| {
                // The checkpoint holds the write lock while it waits for readers, and every other wiki's writes wait on
                // that: so each try waits only briefly, and lets them through before the next.
                conn.busy_timeout(CHECKPOINT_TRY).map_err(backend)?;
                let busy = conn
                    .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))
                    .map_err(backend);
                conn.busy_timeout(super::BUSY_TIMEOUT).map_err(backend)?;
                busy
            })?;
            if busy == 0 {
                return Ok(true);
            }
            if start.elapsed() >= wait {
                return Ok(false);
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

/// The expression that names the proposal a row of `table` belongs to, when it belongs to one.
fn proposal_of(table: &str) -> Option<&'static str> {
    match table {
        "proposals" => Some("id"),
        "proposal_comments"
        | "proposal_decisions"
        | "proposal_drafts"
        | "proposal_overlaps"
        | "proposal_revisions"
        | "proposal_rollbacks"
        | "proposal_transitions" => Some("proposal_id"),
        _ => None,
    }
}

/// Every string a JSON value holds (its keys are the schema's, never a person's).
fn strings_of(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::String(s) => out.push(s.clone()),
        serde_json::Value::Array(items) => items.iter().for_each(|v| strings_of(v, out)),
        serde_json::Value::Object(map) => map.values().for_each(|v| strings_of(v, out)),
        _ => {}
    }
}

/// The strings a cell holds: for a JSON column, the texts people wrote that the JSON holds (**not** a page's path, a block's id or a
/// place: no one's words); for any other, the text.
fn cell_texts(table: &str, column: &str, text: String) -> Vec<String> {
    use serde_json::Value;
    // A content holds its pages' texts, and a base, paths and flags that are no one's words.
    if CONTENT_COLUMNS.contains(&(table, column))
        && let Ok(content) = serde_json::from_str::<RevisionContent>(&text)
    {
        return content.files.into_iter().filter_map(|f| f.text).collect();
    }
    let json = CONTENT_COLUMNS.contains(&(table, column))
        || matches!(
            (table, column),
            ("proposals", "sources")
                | ("proposal_comments", "anchor")
                | ("proposal_overlaps", "texts")
        );
    if json && let Ok(value) = serde_json::from_str::<Value>(&text) {
        let mut out = Vec::new();
        let pick = |v: Option<&Value>, out: &mut Vec<String>| {
            if let Some(Value::String(t)) = v {
                out.push(t.clone());
            }
        };
        match (table, column, &value) {
            ("proposal_comments", "anchor", Value::Object(anchor)) => {
                if let Some(Value::Object(quote)) = anchor.get("quote") {
                    for key in ["exact", "prefix", "suffix"] {
                        pick(quote.get(key), &mut out);
                    }
                }
                return out;
            }
            ("proposal_overlaps", "texts", Value::Array(items)) => {
                for item in items {
                    for key in ["base", "theirs", "ours"] {
                        pick(item.get(key), &mut out);
                    }
                }
                return out;
            }
            _ => {}
        }
        strings_of(&value, &mut out);
        return out;
    }
    vec![text]
}

impl RemovalStore for SqliteStore {
    fn unsealed_acceptances(&self, wiki: &WikiId) -> Result<Vec<(String, String, u32)>> {
        self.with(|conn| {
            let mut statement = conn
                .prepare(
                    "SELECT a.id, a.proposal_id, a.revision FROM acceptances a \
                     LEFT JOIN acceptance_results r ON r.acceptance_id = a.id \
                     WHERE a.wiki_id = ?1 AND (r.outcome IS NULL OR r.outcome <> 'sealed') ORDER BY a.seq",
                )
                .map_err(backend)?;
            let rows = statement
                .query_map(params![wiki.as_str()], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<_>>().map_err(backend)
        })
    }

    fn rebuild_acts_of(&self, wiki: &WikiId) -> Result<Vec<RebuildEntry>> {
        self.rebuild_acts(wiki)
    }

    fn text_cells(&self, wiki: &WikiId) -> Result<Vec<TextCell>> {
        self.with(|conn| {
            let mut cells = Vec::new();
            // The copies of a message the rewrite replaces (RM-K4): those of an act that sealed a block of the wiki.
            let mut sealed: BTreeSet<(&str, String)> = BTreeSet::new();
            for (table, from) in [
                (
                    "intents",
                    "SELECT i.id FROM acceptance_results r JOIN intents i ON i.acceptance_id = r.acceptance_id \
                     WHERE i.wiki_id = ?1 AND r.outcome = 'sealed'",
                ),
                (
                    "system_acts",
                    "SELECT i.id FROM system_act_ends r JOIN system_acts i ON i.id = r.act_id \
                     WHERE i.wiki_id = ?1 AND r.outcome = 'sealed'",
                ),
            ] {
                if !has(conn, table)? {
                    continue;
                }
                let mut statement = conn.prepare(from).map_err(backend)?;
                let ids = statement
                    .query_map(params![wiki.as_str()], |r| r.get::<_, String>(0))
                    .map_err(backend)?;
                for id in ids {
                    sealed.insert((table, id.map_err(backend)?));
                }
            }
            // **The change a copy of a message is of** (RM-R2), by its id now: an earlier removal's rows through the moves that followed, and an
            // intent through the acceptance of the same revision of the same proposal that sealed a block (a failed attempt is a copy of that
            // change's message too; one of a proposal that sealed nothing is of no change).
            let mut of_change: BTreeMap<(&str, String), String> = BTreeMap::new();
            for (table, from) in [
                (
                    "rebuild_blocks",
                    "SELECT b.act_id || '/' || b.number, COALESCE(m.new_block, b.old_block) \
                     FROM rebuild_blocks b JOIN rebuild_acts a ON a.id = b.act_id \
                     LEFT JOIN block_moves m ON m.wiki_id = a.wiki_id AND m.old_block = b.old_block \
                     WHERE a.wiki_id = ?1",
                ),
                (
                    "intents",
                    "SELECT i.id, r2.block_id FROM intents i \
                     JOIN acceptances a ON a.id = i.acceptance_id \
                     JOIN acceptances a2 ON a2.wiki_id = a.wiki_id AND a2.proposal_id = a.proposal_id AND a2.revision = a.revision \
                     JOIN acceptance_results r2 ON r2.acceptance_id = a2.id AND r2.outcome = 'sealed' \
                     WHERE i.wiki_id = ?1 ORDER BY a2.seq DESC",
                ),
            ] {
                if !has(conn, table)? || (table == "rebuild_blocks" && !has(conn, "block_moves")?) {
                    continue;
                }
                let mut statement = conn.prepare(from).map_err(backend)?;
                let rows = statement
                    .query_map(params![wiki.as_str()], |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                    })
                    .map_err(backend)?;
                for row in rows {
                    let (key, block) = row.map_err(backend)?;
                    // The earliest acceptance that sealed (RM-S5): the rows come newest first, so the earliest overwrites the later ones, as the
                    // reader's `accepted_block` takes the earliest seal.
                    of_change.insert((table, key), block);
                }
            }
            // **The proposal an intent is of** (RM-S3), sealed or not.
            let mut of_proposal: BTreeMap<String, String> = BTreeMap::new();
            if has(conn, "intents")? {
                let mut statement = conn
                    .prepare(
                        "SELECT i.id, a.proposal_id FROM intents i JOIN acceptances a ON a.id = i.acceptance_id WHERE i.wiki_id = ?1",
                    )
                    .map_err(backend)?;
                let rows = statement
                    .query_map(params![wiki.as_str()], |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                    })
                    .map_err(backend)?;
                for row in rows {
                    let (id, proposal) = row.map_err(backend)?;
                    of_proposal.insert(id, proposal);
                }
            }
            for (table, column) in TEXT_COLUMNS.iter().chain(CONTENT_COLUMNS) {
                if !has(conn, table)? {
                    continue;
                }
                let keys = key_columns(table);
                let proposal = proposal_of(table).unwrap_or("NULL");
                let sql = format!(
                    "SELECT {}, {column}, {proposal} FROM {table} WHERE {} ORDER BY {}",
                    keys.join(", "),
                    scope(table),
                    keys.join(", ")
                );
                let mut statement = conn.prepare(&sql).map_err(backend)?;
                let rows = statement
                    .query_map(params![wiki.as_str()], |r| {
                        let mut key = Vec::with_capacity(keys.len());
                        for at in 0..keys.len() {
                            key.push(r.get::<_, rusqlite::types::Value>(at).map(|v| match v {
                                rusqlite::types::Value::Integer(n) => n.to_string(),
                                rusqlite::types::Value::Text(t) => t,
                                _ => String::new(),
                            })?);
                        }
                        let text: Option<String> = r.get(keys.len())?;
                        let proposal: Option<String> = r.get(keys.len() + 1)?;
                        Ok((key, text, proposal))
                    })
                    .map_err(backend)?;
                for row in rows {
                    let (key, text, proposal) = row.map_err(backend)?;
                    let Some(text) = text else { continue };
                    let replaced = *column == "message"
                        && key
                            .first()
                            .is_some_and(|id| sealed.contains(&(*table, id.clone())));
                    let of = (*column == "message")
                        .then(|| of_change.get(&(*table, key.join("/"))).cloned())
                        .flatten();
                    let of_proposal = (*column == "message" && *table == "intents")
                        .then(|| key.first().and_then(|id| of_proposal.get(id)).cloned())
                        .flatten();
                    cells.push(TextCell {
                        table,
                        column,
                        key,
                        replaced,
                        of_change: of,
                        of_proposal,
                        proposal,
                        texts: cell_texts(table, column, text.clone()),
                        raw: text,
                    });
                }
            }
            Ok(cells)
        })
    }

    fn moved_to(&self, wiki: &WikiId, old: &str) -> Result<Option<MovedBlock>> {
        self.with(|conn| {
            if !has(conn, "block_moves")? {
                return Ok(None);
            }
            conn.query_row(
                "SELECT m.new_block, p.at FROM block_moves m \
                 JOIN rebuild_phases p ON p.act_id = m.act_id AND p.phase = 3 \
                 WHERE m.wiki_id = ?1 AND m.old_block = ?2",
                params![wiki.as_str(), old],
                |r| {
                    Ok(MovedBlock {
                        new_block: r.get(0)?,
                        at: r.get(1)?,
                    })
                },
            )
            .optional()
            .map_err(backend)
        })
    }

    fn removed_hides(&self, wiki: &WikiId) -> Result<BTreeMap<String, i64>> {
        self.with(|conn| {
            if !has(conn, "removed_hides")? {
                return Ok(BTreeMap::new());
            }
            let mut statement = conn
                .prepare(
                    "SELECT h.hide_act, p.at FROM removed_hides h \
                     JOIN rebuild_phases p ON p.act_id = h.act_id AND p.phase = 3 \
                     WHERE h.wiki_id = ?1",
                )
                .map_err(backend)?;
            let rows = statement
                .query_map(params![wiki.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<_>>().map_err(backend)
        })
    }

    fn author_cleared(&self, wiki: &WikiId, table: &'static str, id: &str) -> Result<Option<bool>> {
        if !AUTHOR_TABLES.contains(&table) {
            return Err(refused("an author link is read in a table that has none"));
        }
        self.with(|conn| {
            conn.query_row(
                &format!(
                    "SELECT author IS NULL FROM {table} WHERE {} AND id = ?2",
                    scope(table)
                ),
                params![wiki.as_str(), id],
                |r| r.get(0),
            )
            .optional()
            .map_err(backend)
        })
    }

    fn proposal_of_block(&self, wiki: &WikiId, block: &str) -> Result<Option<ProposalId>> {
        self.with(|conn| {
            let found: Option<String> = conn
                .query_row(
                    "SELECT a.proposal_id FROM acceptance_results r JOIN acceptances a ON a.id = r.acceptance_id \
                     WHERE a.wiki_id = ?1 AND r.outcome = 'sealed' AND r.block_id = ?2 ORDER BY a.seq LIMIT 1",
                    params![wiki.as_str(), block],
                    |r| r.get(0),
                )
                .optional()
                .map_err(backend)?;
            Ok(found.and_then(|id| ProposalId::parse(&id)))
        })
    }

    fn blocks_of_proposal(
        &self,
        wiki: &WikiId,
        proposal: &ProposalId,
    ) -> Result<Vec<(u32, String)>> {
        self.with(|conn| {
            let mut statement = conn
                .prepare(
                    "SELECT a.revision, r.block_id FROM acceptance_results r JOIN acceptances a ON a.id = r.acceptance_id \
                     WHERE a.wiki_id = ?1 AND a.proposal_id = ?2 AND r.outcome = 'sealed' ORDER BY a.seq",
                )
                .map_err(backend)?;
            let rows = statement
                .query_map(params![wiki.as_str(), proposal.as_str()], |r| {
                    Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(backend)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(backend)?;
            Ok(rows)
        })
    }

    fn no_effect_since(&self, wiki: &WikiId, blocks: &[String]) -> Result<BTreeMap<String, i64>> {
        self.with(|conn| {
            if !has(conn, "block_moves")? {
                return Ok(BTreeMap::new());
            }
            // A block's id now has one row for each id it had (the map is composed, and each row keeps the removal that moved
            // it from there): the earliest removal after which the block had nothing left to do is the first of those whose
            // rebuild of it was flagged.
            let mut statement = conn
                .prepare(
                    "SELECT MIN(p.at) FROM block_moves m \
                     JOIN rebuild_blocks b ON b.act_id = m.act_id AND b.old_block = m.old_block AND b.no_effect = 1 \
                     JOIN rebuild_phases p ON p.act_id = m.act_id AND p.phase = 3 \
                     WHERE m.wiki_id = ?1 AND m.new_block = ?2",
                )
                .map_err(backend)?;
            let mut out = BTreeMap::new();
            for block in blocks {
                let at: Option<i64> = statement
                    .query_row(params![wiki.as_str(), block], |r| r.get(0))
                    .map_err(backend)?;
                if let Some(at) = at {
                    out.insert(block.clone(), at);
                }
            }
            Ok(out)
        })
    }
}

/// Why an offline compaction did not run, or did not finish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompactError {
    /// Another connection (a running `serve`, a backup, a second command) has the store open: nothing was done.
    Held,
    /// The store could not be compacted; the text is the backend's.
    Failed(String),
}

impl std::fmt::Display for CompactError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompactError::Held => f.write_str(
                "the store is open in another process (a running `serve`, a backup or another command): stop it and run `inklkunn compact` again; nothing was done",
            ),
            CompactError::Failed(m) => write!(f, "the store could not be compacted: {m}"),
        }
    }
}

impl std::error::Error for CompactError {}

/// **Merge the search index into one segment**, which drops what a removal's rewrite deleted from it. Until it has run, the old
/// segments of the index still hold the removed titles and aliases: `search_fts` is a trigram index with every trigram kept with its
/// position, so its overlapping trigrams give the folded text back exactly (RM-G2). The segment rows the merge frees are zeroed
/// where the connection has `secure_delete` set.
///
/// **It is not part of the online run** (RM-H10, the architect's ruling): it holds the store's write lock for as long as it takes,
/// which grows with **the whole shared index**, not with the wiki: **measured (RM-T4, ignored test
/// `measure_phase_five_on_a_larger_store`): 1.4 s for a 177 MB store of 5 wikis, 12.3 s for 1.75 GB of 50 wikis** (other wikis' writes
/// wait five seconds for the lock). It is the cost of `inklkunn compact` (offline, nothing else writes), and of a backup's private copy.
/// *Merging in steps was measured and is not used:* FTS5's `merge` command in steps of 16 to 256 pages, with `usermerge` 2, held the
/// lock for at most 1.2 – 1.6 s at once on the larger store, took 63 – 103 s in all, and **left three segments**, which may still hold
/// what the rewrite deleted; one segment needs `optimize`. `None` where the store has no search index.
pub(crate) fn optimize_search_index(conn: &Connection) -> Result<Option<Duration>> {
    if !has(conn, "search_fts")? {
        return Ok(None);
    }
    let start = Instant::now();
    conn.execute(
        "INSERT INTO search_fts (search_fts) VALUES ('optimize')",
        [],
    )
    .map_err(backend)?;
    Ok(Some(start.elapsed()))
}

/// **What made the store due for compaction** (R7-10): a removal's rewrite of the store (its act), or an account deletion (the account's
/// id). The two are named apart, and a deletion is never called a removal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DueBy {
    /// A removal's rewrite of the store (phase 3); the act's id.
    Removal(String),
    /// An account deletion's first step, which cleared the person's names and freed the pages that held them; the account's id.
    AccountDeletion(String),
}

/// **Is a compaction due?** (RM-H10, RM-I8, R7-10) One fact, read from the store's own rows, which the transaction that made it wrote:
/// nothing here can be lost with a file. The store is due from the first of these that no compaction has covered since:
/// - **a removal's rewrite of the store** (**phase 3 was recorded**, whether or not the act ever finished), by the phase row's own
///   sequence (`rebuild_phases.seq`); or
/// - **an account deletion** (its mark, written in the same transaction as the clearing of the person's names), by its own sequence
///   (`account_deletions.seq`), **whether or not any wiki's history was rebuilt**: the pages the store freed, and the log, may still hold
///   the names the person had before.
///
/// A compaction records the largest of each it covered (RM-I14). Where both are due, the earlier is named, and a deletion that also rebuilt
/// a wiki reads as the one fact: the deletion, which came first. The time is the fact's own.
pub(crate) fn compaction_due_in(conn: &Connection) -> Result<Option<(i64, DueBy)>> {
    if !has(conn, "compactions")? {
        return Ok(None);
    }
    let removal: Option<(i64, String)> = if has(conn, "rebuild_phases")? {
        conn.query_row(
            "SELECT at, act_id FROM rebuild_phases WHERE phase = 3 \
             AND seq > COALESCE((SELECT MAX(covers) FROM compactions), 0) ORDER BY seq LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(backend)?
    } else {
        None
    };
    let deletion: Option<(i64, String)> = if has(conn, "account_deletions")? {
        conn.query_row(
            "SELECT at, account_id FROM account_deletions \
             WHERE seq > COALESCE((SELECT MAX(covers_deletions) FROM compactions), 0) ORDER BY seq LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(backend)?
    } else {
        None
    };
    Ok(match (removal, deletion) {
        (Some((at, act)), Some((since, _))) if at < since => Some((at, DueBy::Removal(act))),
        (_, Some((since, account))) => Some((since, DueBy::AccountDeletion(account))),
        (Some((at, act)), None) => Some((at, DueBy::Removal(act))),
        (None, None) => None,
    })
}

impl SqliteStore {
    /// When the store became due for compaction, and by what (a removal, or an account deletion), if it is (RM-H10, R7-10).
    pub fn compaction_due(&self) -> Result<Option<(i64, DueBy)>> {
        self.with(|conn| compaction_due_in(conn))
    }
}

/// What an offline compaction did, and what it cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Compacted {
    /// The size in bytes before (the database and its log).
    pub before: u64,
    /// The size in bytes after.
    pub after: u64,
    /// The merge of the search index, in milliseconds; `None` where the store has no index.
    pub optimize_millis: Option<u64>,
    /// `VACUUM`, in milliseconds.
    pub vacuum_millis: u64,
}

/// **Compact the store offline** (RFC 013 D-6, D-10; RM-H10): **the search index is merged first** (`optimize`, which drops what a
/// removal deleted from the index's old segments), **then `VACUUM`**, which writes every live page into a new file and so leaves no free
/// page that held removed text, and a truncating checkpoint. Both are timed and recorded in the store (`compactions`), which is also
/// what ends *compaction due* (it records the largest rewrite and the largest account deletion it covered); the record is written in a
/// transaction of its own after the work succeeded. The store is taken **exclusively** (no other connection may have it
/// open, and a refusal to take it is [`CompactError::Held`]); it is never compacted under a running server. `at` is the time recorded.
///
/// # Errors
/// [`CompactError`].
pub fn compact_offline(
    path: &std::path::Path,
    at: i64,
) -> std::result::Result<Compacted, CompactError> {
    let failed = |e: rusqlite::Error| CompactError::Failed(e.to_string());
    let size = || -> u64 {
        let of = |suffix: &str| {
            let mut name = path.as_os_str().to_owned();
            name.push(suffix);
            std::fs::metadata(std::path::PathBuf::from(name)).map_or(0, |m| m.len())
        };
        std::fs::metadata(path).map_or(0, |m| m.len()) + of("-wal")
    };
    let before = size();
    let conn = rusqlite::Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(failed)?;
    conn.busy_timeout(Duration::from_millis(0))
        .map_err(failed)?;
    // Exclusive locking before the first read of the file: a database another connection has open in WAL mode cannot be had.
    let held = |e: &rusqlite::Error| {
        matches!(
            e.sqlite_error_code(),
            Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked)
        )
    };
    conn.pragma_update(None, "locking_mode", "EXCLUSIVE")
        .map_err(|e| {
            if held(&e) {
                CompactError::Held
            } else {
                failed(e)
            }
        })?;
    conn.execute_batch("BEGIN EXCLUSIVE; COMMIT;")
        .map_err(|e| {
            if held(&e) {
                CompactError::Held
            } else {
                failed(e)
            }
        })?;
    // Zero what the merge frees, and what nothing else would.
    conn.execute_batch("PRAGMA secure_delete = ON;")
        .map_err(failed)?;
    let optimize_millis = optimize_search_index(&conn)
        .map_err(|e| CompactError::Failed(e.to_string()))
        .map(|took| took.map(|t| u64::try_from(t.as_millis()).unwrap_or(u64::MAX)))?;
    let started = Instant::now();
    conn.execute_batch("VACUUM").map_err(|e| {
        if held(&e) {
            CompactError::Held
        } else {
            failed(e)
        }
    })?;
    let vacuum_millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
        .map_err(|e| {
            if held(&e) {
                CompactError::Held
            } else {
                failed(e)
            }
        })?;
    // **The record that ends *compaction due*, in a transaction of its own, after the work succeeded** (RM-H10).
    if has(&conn, "compactions").map_err(|e| CompactError::Failed(e.to_string()))? {
        let after = size();
        conn.execute(
            "INSERT INTO compactions (at, covers, covers_deletions, optimize_millis, vacuum_millis, bytes_before, bytes_after) \
             SELECT ?1, COALESCE(MAX(seq), 0), COALESCE((SELECT MAX(seq) FROM account_deletions), 0), ?2, ?3, ?4, ?5 \
             FROM rebuild_phases WHERE phase = 3",
            params![
                at,
                optimize_millis.map(|m| i64::try_from(m).unwrap_or(i64::MAX)),
                i64::try_from(vacuum_millis).unwrap_or(i64::MAX),
                i64::try_from(before).unwrap_or(i64::MAX),
                i64::try_from(after).unwrap_or(i64::MAX),
            ],
        )
        .map_err(failed)?;
        conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
            .map_err(failed)?;
    }
    drop(conn);
    Ok(Compacted {
        before,
        after: size(),
        optimize_millis,
        vacuum_millis,
    })
}
