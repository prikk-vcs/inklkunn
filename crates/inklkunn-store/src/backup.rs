//! What a backup and a restore do to the service store (RFC 012 D-1, D-3; threat model C-19b, C-19e), and nothing else: **a consistent
//! copy of the file, the facts a backup lists from it, and the one transaction that takes the access back out of a restored store.**
//!
//! **Nothing here migrates.** The store is opened by path, never by [`crate::SqliteStore::open`] (which brings an older schema
//! forward and sets the journal mode): a store of an older schema is copied as it is, read as it is and restored as it is, and
//! `serve` migrates it as it does after an upgrade. A store of a *newer* schema than this build is refused, by name, before
//! anything is read from it or written to it.
//!
//! **Every connection here has `trusted_schema` off**: a restored file is read as the untrusted input it is until the archive's
//! authentication and checksums have passed, and even afterwards no trigger, view or function in it runs with more rights than a
//! query of this build's own.
//!
//! No text here holds a page, a name, an address or a comment; the errors are SQLite's own messages without content.

use std::path::Path;

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use crate::record::WikiId;
use crate::sqlite::{
    MIGRATIONS, REMOVAL_VERSION, WINDOW_INDEX_SQL, backend, read_version, v20_sql,
};
use crate::{Result, StoreError};

/// One wiki as a store records it, for a backup's manifest and a restore's checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiFact {
    /// The wiki's id (the name of its repository's directory).
    pub id: WikiId,
    /// The wiki's slug: what an operator calls it (a name for a message to the operator, never a path).
    pub slug: String,
    /// The wiki's default view, whose tip a backup records.
    pub default_view: String,
    /// The format of prikk's repository, as inklkunn last recorded it (information, never the source of truth).
    pub format: Option<String>,
    /// The recorded verification verdict: `unknown`, `verified` or `failed`.
    pub verification: String,
    /// Why the wiki is flagged as needing recovery, if it is (`wiki_flags`).
    pub recovery_flag: Option<String>,
}

impl WikiFact {
    /// Is the wiki flagged: its recorded verdict is a failure, or a recovery flag is set? A backup of a flagged wiki is made as it
    /// is, and its restore leaves it flagged.
    pub fn is_flagged(&self) -> bool {
        self.verification == "failed" || self.recovery_flag.is_some()
    }
}

/// What a store file holds that a backup lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// The schema version the file records.
    pub schema_version: i64,
    /// Every wiki, by id.
    pub wikis: Vec<WikiFact>,
}

/// What a restore took the access out of a store with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessCleared {
    /// Sessions removed.
    pub sessions: usize,
    /// API tokens revoked at the restore's time (those that were not revoked already).
    pub tokens: usize,
    /// Write-lease records cleared.
    pub leases: usize,
}

/// Open the store file at `path` without making it, without migrating it and with `trusted_schema` off. Read-write, because the
/// consistent copy and the restore's transaction need it; nothing is changed by opening.
fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(backend)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(backend)?;
    conn.pragma_update(None, "trusted_schema", "OFF")
        .map_err(backend)?;
    Ok(conn)
}

/// [`open`], read-only: the store file is never written. What `inklkunn status` reads a store with, a running server's or a stopped one's.
///
/// **A server that runs has a `-wal` file beside the store**, and a read-only connection reads through it as the server does. **A
/// store at rest has none**, and is opened `immutable`, so that the connection makes no side file at all: the `-wal` and `-shm` files
/// a read-only connection would make there would be owned by whoever ran the command, and a server of another user could not open
/// the store afterwards.
fn open_read_only(path: &Path) -> Result<Connection> {
    let mut wal = path.as_os_str().to_owned();
    wal.push("-wal");
    let at_rest = !Path::new(&wal).exists();
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = if at_rest {
        Connection::open_with_flags(immutable_uri(path)?, flags | OpenFlags::SQLITE_OPEN_URI)
    } else {
        Connection::open_with_flags(path, flags)
    }
    .map_err(backend)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(backend)?;
    conn.pragma_update(None, "trusted_schema", "OFF")
        .map_err(backend)?;
    Ok(conn)
}

/// The URI that opens the file at `path` immutable: `file:` and the path with everything that is not a plain path character
/// percent-encoded, and `immutable=1`. A path that is not UTF-8 is refused (a store's path is the operator's setting, which is).
fn immutable_uri(path: &Path) -> Result<String> {
    let text = path
        .to_str()
        .ok_or_else(|| StoreError::Backend("the store's path is not UTF-8".to_owned()))?;
    let mut uri = String::from("file:");
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~') {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri.push_str("?immutable=1");
    Ok(uri)
}

/// The schema version of `conn`'s database, refused when it is newer than this build knows (naming both) or not a version at all.
fn checked_version(conn: &Connection) -> Result<i64> {
    match read_version(conn)? {
        Some(v) if (1..=REMOVAL_VERSION).contains(&v) => Ok(v),
        Some(v) => Err(StoreError::SchemaVersion {
            found: v.to_string(),
            known: REMOVAL_VERSION,
        }),
        None => Err(StoreError::SchemaVersion {
            found: "(none)".to_owned(),
            known: REMOVAL_VERSION,
        }),
    }
}

fn has_table(conn: &Connection, name: &str) -> Result<bool> {
    conn.query_row(
        "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
        params![name],
        |_| Ok(()),
    )
    .optional()
    .map(|found| found.is_some())
    .map_err(backend)
}

/// The facts of the store file at `path`: its schema version (refused when newer than this build's) and its wikis, ordered by id.
pub fn read_facts(path: &Path) -> Result<Facts> {
    facts_of(&open(path)?)
}

/// **The wikis a removal rewrote and did not finish** (RM-I8): an act whose phase 3 is recorded and that has no end. The store's rows
/// are the new history's and the repository on disk may still be the old one (or the key record not yet reset): a copy of such a
/// wiki would be a half-old, half-new wiki that no restore could make whole. A backup refuses them, and says which.
///
/// # Errors
/// [`StoreError`] when the store cannot be read.
pub fn rewritten_and_open(path: &Path) -> Result<Vec<WikiId>> {
    let conn = open_read_only(path)?;
    if !has_table(&conn, "rebuild_phases")? {
        return Ok(Vec::new());
    }
    let mut statement = conn
        .prepare(
            "SELECT DISTINCT a.wiki_id FROM rebuild_acts a \
             JOIN rebuild_phases p ON p.act_id = a.id AND p.phase = 3 \
             WHERE NOT EXISTS (SELECT 1 FROM rebuild_ends e WHERE e.act_id = a.id) ORDER BY a.wiki_id",
        )
        .map_err(backend)?;
    let rows = statement
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(backend)?;
    let mut out = Vec::new();
    for row in rows {
        let id = row.map_err(backend)?;
        out.push(
            WikiId::parse(&id)
                .ok_or_else(|| StoreError::Backend("a wiki's id is not a wiki id".to_owned()))?,
        );
    }
    Ok(out)
}

/// [`read_facts`] over a connection that cannot write: the facts `inklkunn status` lists, read while a server runs and changed by
/// nothing the reading does.
pub fn read_facts_read_only(path: &Path) -> Result<Facts> {
    facts_of(&open_read_only(path)?)
}

fn facts_of(conn: &Connection) -> Result<Facts> {
    let schema_version = checked_version(conn)?;
    let mut flags = std::collections::HashMap::new();
    if has_table(conn, "wiki_flags")? {
        let mut statement = conn
            .prepare("SELECT wiki_id, reason FROM wiki_flags")
            .map_err(backend)?;
        let rows = statement
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(backend)?;
        for row in rows {
            let (id, reason) = row.map_err(backend)?;
            flags.insert(id, reason);
        }
    }
    let mut statement = conn
        .prepare(
            "SELECT id, slug, default_view, prikk_format_version, verification_state FROM wikis ORDER BY id",
        )
        .map_err(backend)?;
    let rows = statement
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)?,
            ))
        })
        .map_err(backend)?;
    let mut wikis = Vec::new();
    for row in rows {
        let (id, slug, default_view, format, verification) = row.map_err(backend)?;
        let id = WikiId::parse(&id)
            .ok_or_else(|| StoreError::Backend("a wiki's id is not a wiki id".to_owned()))?;
        let recovery_flag = flags.remove(id.as_str());
        wikis.push(WikiFact {
            id,
            slug,
            default_view,
            format,
            verification,
            recovery_flag,
        });
    }
    Ok(Facts {
        schema_version,
        wikis,
    })
}

/// What the write-lease record of `wiki` says in the store at `path`, if there is one: the holder's name, what it holds the wiki for
/// and since when (RFC 004's record: a witness, not the lock). For a refusal that names what holds a wiki; `None` when the store
/// has no such table (an older schema) or no record.
pub fn lease_record(path: &Path, wiki: &WikiId) -> Result<Option<(String, String, i64)>> {
    let conn = open(path)?;
    if !has_table(&conn, "lease_holders")? {
        return Ok(None);
    }
    conn.query_row(
        "SELECT holder, purpose, since FROM lease_holders WHERE wiki_id = ?1",
        params![wiki.as_str()],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()
    .map_err(backend)
}

/// **One consistent snapshot** of the store at `source`, written to `destination` with SQLite's `VACUUM INTO`: no new dependency,
/// no migration, and a store of an older schema is copied as it is. `destination` is an existing **empty** file (the caller made
/// it, owner-only); the snapshot is made while a running server goes on writing (WAL), and is a single file with no side file.
/// Returns the snapshot's schema version.
pub fn snapshot(source: &Path, destination: &Path) -> Result<i64> {
    let conn = open(source)?;
    let schema_version = checked_version(&conn)?;
    let to = destination
        .to_str()
        .ok_or_else(|| StoreError::Backend("the snapshot's path is not UTF-8".to_owned()))?;
    conn.execute("VACUUM INTO ?1", params![to])
        .map_err(backend)?;
    drop(conn);
    // **While a compaction is due, the copy is merged before it is sealed** (RM-H10, the architect's ruling): the store's search index
    // still holds, in its old segments, what a removal deleted from it, and a backup must not carry it. The merge is of the copy, on a
    // connection that zeroes what it frees and then writes every live page again; the store itself is not touched and is not locked.
    let copy = Connection::open(destination).map_err(backend)?;
    if crate::sqlite::compaction_due_in(&copy)?.is_some() {
        copy.execute_batch("PRAGMA journal_mode = MEMORY; PRAGMA secure_delete = ON;")
            .map_err(backend)?;
        crate::sqlite::optimize_search_index(&copy)?;
        copy.execute_batch("VACUUM").map_err(backend)?;
    }
    Ok(schema_version)
}

/// The objects a store of schema `version` has, by kind and name, as the migrations make them in a fresh database (what SQLite makes
/// for itself, `sqlite_*`, is left out). A store's tables, indexes and **triggers** are all in the migrations (the audit trail's
/// append-only triggers among them); a view is in none.
fn fresh_objects(version: i64) -> Result<std::collections::BTreeSet<(String, String)>> {
    let mut conn = Connection::open_in_memory().map_err(backend)?;
    let tx = conn.transaction().map_err(backend)?;
    for (v, sql) in MIGRATIONS {
        if *v <= version {
            tx.execute_batch(sql).map_err(backend)?;
        }
    }
    // Version 20 is no migration: it is added on demand (RFC 013 D-6), and a store that has it is compared with it.
    if version >= REMOVAL_VERSION {
        tx.execute_batch(&v20_sql()).map_err(backend)?;
    }
    // The two indexes the windows read through are made when a store is opened, not by a migration.
    if has_table(&tx, "proposals")? {
        tx.execute_batch(WINDOW_INDEX_SQL).map_err(backend)?;
    }
    objects(&tx)
}

fn objects(conn: &Connection) -> Result<std::collections::BTreeSet<(String, String)>> {
    let mut statement = conn
        .prepare(
            "SELECT type, name FROM sqlite_master WHERE name NOT LIKE 'sqlite\\_%' ESCAPE '\\'",
        )
        .map_err(backend)?;
    let rows = statement
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(backend)?;
    rows.collect::<rusqlite::Result<_>>().map_err(backend)
}

/// **A store that came out of an archive is untrusted until it has been looked at** (RFC 012 D-3): SQLite's own `quick_check` must
/// pass, and it must hold no object (table, index, trigger or view) that a fresh store of its schema version does not, so that nothing
/// in the file runs, or shadows a table, that this build did not write. Refused, naming the object, before anything is changed.
pub fn check_untrusted(path: &Path) -> Result<()> {
    let conn = open(path)?;
    let version = checked_version(&conn)?;
    let verdict: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(backend)?;
    if verdict != "ok" {
        return Err(StoreError::Backend(
            "SQLite's own check of the file found it damaged".to_owned(),
        ));
    }
    let fresh = fresh_objects(version)?;
    if let Some((kind, name)) = objects(&conn)?.into_iter().find(|o| !fresh.contains(o)) {
        let name: String = name
            .chars()
            .filter(|c| c.is_ascii_graphic())
            .take(60)
            .collect();
        return Err(StoreError::Backend(format!(
            "it holds a {kind} (`{name}`) that a store of schema {version} does not have"
        )));
    }
    Ok(())
}

/// **Take the access out of a restored store** (RFC 012 D-3, C-19e), in one transaction: every session is removed, every API token
/// that is not revoked is revoked at `now`, and the write-lease records are cleared (a backup's own leases are in its snapshot, and
/// no wiki may look interrupted). A store of a newer schema than this build is refused, naming both, before anything is changed.
/// The store is left as a single file in the rollback journal mode `serve` takes it from (it sets WAL itself).
pub fn clear_access(path: &Path, now: i64) -> Result<AccessCleared> {
    let mut conn = open(path)?;
    checked_version(&conn)?;
    // The side files of a write-ahead log, if the snapshot had one, are folded in and gone before the store is moved.
    conn.query_row("PRAGMA journal_mode=DELETE", [], |r| r.get::<_, String>(0))
        .map_err(backend)?;
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(backend)?;
    // (A store of a schema before accounts, sessions and tokens existed has none of them to clear.)
    let sessions = if has_table(&tx, "sessions")? {
        tx.execute("DELETE FROM sessions", []).map_err(backend)?
    } else {
        0
    };
    let tokens = if has_table(&tx, "api_tokens")? {
        tx.execute(
            "UPDATE api_tokens SET revoked_at = ?1 WHERE revoked_at IS NULL",
            params![now],
        )
        .map_err(backend)?
    } else {
        0
    };
    let leases = if has_table(&tx, "lease_holders")? {
        tx.execute("DELETE FROM lease_holders", [])
            .map_err(backend)?
    } else {
        0
    };
    tx.commit().map_err(backend)?;
    Ok(AccessCleared {
        sessions,
        tokens,
        leases,
    })
}

#[cfg(test)]
mod tests;
