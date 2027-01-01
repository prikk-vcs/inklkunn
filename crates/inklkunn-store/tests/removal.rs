//! Store version 20 and the one rewrite of a permanent removal (RFC 013 D-6; handoff 013 RM-T1): applied on demand,
//! every block id moved, redaction, the triggers back as the migrations wrote them, a kill before the commit leaving
//! nothing changed, and a clean file.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use inklkunn_store::removal::{
    BLOCK_COLUMNS, CONTENT_COLUMNS, DERIVED_TABLES, DIGEST_COLUMNS, TEXT_COLUMNS,
};
use inklkunn_store::sqlite::{MIGRATIONS, REMOVAL_VERSION, SCHEMA_VERSION};
use inklkunn_store::{
    Account, AccountId, AccountStore, AuthorUnlink, Base, BaseMove, CellWas, ContentRedaction,
    DisplayName, DueBy, FileChange, GovernanceStore, HiddenItemKind, MovedBlock, REMOVED_TEXT,
    RebuildAct, RebuildBlock, RebuildEnd, RebuildState, Redaction, RemovalStore, RevisionContent,
    Rewrite, SqliteStore, StoreError, WikiId, hidden_parts, message_digest,
};
use rusqlite::Connection;
use rusqlite::types::Value;
use support::{TempDir, account, temp, wiki};

const DIGEST: &str = "00000000000000000000000000000000000000000000000000000000000000ff";

/// The old id of block `n`, and the new one.
fn old(n: u64) -> String {
    format!("{n:064x}")
}
fn new(n: u64) -> String {
    format!("{:064x}", 0x1000 + n)
}

/// The id of the seeded hide of a claim comment (the first world's: its ids are suffixed with the first letter of `a`).
const CLAIM_COMMENT_HIDE: &str = "00000000-0000-0000-0000-0000000025fa";

/// The digest of the **old** change of an acceptance (0) and of a system act (1): the digest of removed content, which would
/// confirm a guess of it (RM-G4).
fn old_change_digest(which: u64) -> String {
    format!("{:064x}", 0x9000 + which)
}

/// The digest of the change the rebuild seals as the block of number `number`.
fn rebuilt_change_digest(number: usize) -> String {
    format!("{:064x}", 0x7000 + number)
}

/// The state a block left its view in (prikk's `RefState` id): one for each block, and none of them a block's id.
fn state_of(block: &str) -> String {
    format!("5{}", &block[1..])
}

/// The state a second view (`heads/side`, made from `heads/main`) has at the same block: **its own**, measured on prikk 0.67.0
/// (`branch create` gives the new view a `RefState` of its own at the block it shares) (RM-G3).
fn side_state_of(block: &str) -> String {
    format!("6{}", &block[1..])
}

/// Both views' states at `block`.
fn states_at(block: &str) -> Vec<RebuildState> {
    vec![
        RebuildState {
            view: "heads/main".to_owned(),
            old_state: state_of(block),
        },
        RebuildState {
            view: "heads/side".to_owned(),
            old_state: side_state_of(block),
        },
    ]
}

/// The map of both views' states, block by block, from one history's ids to another's.
fn state_map(from: &dyn Fn(u64) -> String, to: &dyn Fn(u64) -> String) -> Vec<(String, String)> {
    (1..=18)
        .flat_map(|n| {
            [
                (state_of(&from(n)), state_of(&to(n))),
                (side_state_of(&from(n)), side_state_of(&to(n))),
            ]
        })
        .collect()
}

fn text(s: &str) -> Value {
    Value::Text(s.to_owned())
}
fn num(n: i64) -> Value {
    Value::Integer(n)
}

fn insert(conn: &Connection, table: &str, row: &[(&str, Value)]) {
    let columns: Vec<&str> = row.iter().map(|(k, _)| *k).collect();
    let marks: Vec<String> = (1..=row.len()).map(|i| format!("?{i}")).collect();
    conn.execute(
        &format!(
            "INSERT INTO {table} ({}) VALUES ({})",
            columns.join(", "),
            marks.join(", ")
        ),
        rusqlite::params_from_iter(row.iter().map(|(_, v)| v)),
    )
    .unwrap_or_else(|e| panic!("{table}: {e}"));
}

fn content(base: &str, body: &str) -> String {
    serde_json::to_string(&revision(base, body)).unwrap()
}

fn revision(base: &str, body: &str) -> RevisionContent {
    RevisionContent {
        base: Base {
            state_id: state_of(base),
            block_id: base.to_owned(),
        },
        files: vec![FileChange {
            path: "pages/Home.md".to_owned(),
            text: Some(body.to_owned()),
        }],
        renames: Vec::new(),
        minor: false,
        automated: false,
    }
}

/// A store file with one wiki whose every block-id column holds an old id of its own (1 - 16, the content bases 17 and
/// 18), and every free-text column a `secret` where the schema has one.
struct World {
    dir: TempDir,
    store: SqliteStore,
    wiki: WikiId,
    other: WikiId,
    author: AccountId,
    reviewer: AccountId,
}

impl World {
    fn db(&self) -> std::path::PathBuf {
        self.dir.0.join("store.sqlite")
    }

    /// A connection for **planting** rows after the act is recorded: the store's guard (RM-H12) refuses a write to a wiki under a
    /// removal, and the test's own row in the bypass table lets this connection's writes through (the removal's own rewrite lists
    /// the wiki, and deletes only its own row).
    fn raw_planting(&self) -> Connection {
        let conn = self.raw();
        // The bypass names its wiki (RM-I14): the row lets this wiki's writes through and no other's.
        conn.execute(
            "INSERT INTO removal_bypass (wiki_id) VALUES (?1)",
            [self.wiki.as_str()],
        )
        .unwrap();
        conn
    }

    fn raw(&self) -> Connection {
        let conn = Connection::open(self.db()).unwrap();
        // `secure_delete`, so that what the clean-file test finds afterwards is what the run itself freed.
        conn.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000; PRAGMA secure_delete=ON;",
        )
        .unwrap();
        conn
    }

    fn new(tag: &str) -> World {
        Self::with_secret(tag, "secret words here")
    }

    fn with_secret(tag: &str, secret: &str) -> World {
        let dir = temp(tag);
        let store = SqliteStore::open(&dir.0.join("store.sqlite")).unwrap();
        let w = wiki(&store, "removal").id;
        let other = wiki(&store, "other").id;
        let author = account(&store);
        let reviewer = account(&store);
        let world = World {
            dir,
            store,
            wiki: w,
            other,
            author,
            reviewer,
        };
        world.seed(&world.wiki, "a", secret);
        world
    }

    /// Every row a removal touches, for `wiki`, its ids suffixed with `k` so that two wikis can be seeded.
    fn seed(&self, wiki: &WikiId, k: &str, secret: &str) {
        let conn = self.raw();
        let (w, a, r) = (
            text(wiki.as_str()),
            text(self.author.as_str()),
            text(self.reviewer.as_str()),
        );
        let id = |name: &str| text(&format!("{name}-{k}"));
        let uuid = |n: u64| {
            let n = n + u64::from(k.bytes().next().unwrap_or(0)) * 100;
            text(&format!("00000000-0000-0000-0000-{n:012x}"))
        };
        let proposal = id("proposal");
        insert(
            &conn,
            "proposals",
            &[
                ("id", proposal.clone()),
                ("seq", num(1)),
                ("wiki_id", w.clone()),
                ("view", text("heads/main")),
                ("state", text("held-for-review")),
                ("author", a.clone()),
                ("summary", text(secret)),
                ("sources", text(&serde_json::to_string(&[secret]).unwrap())),
                ("created_at", num(1)),
                ("updated_at", num(1)),
            ],
        );
        insert(
            &conn,
            "proposal_drafts",
            &[
                ("proposal_id", proposal.clone()),
                ("content", text(&content(&old(17), secret))),
            ],
        );
        insert(
            &conn,
            "proposal_revisions",
            &[
                ("proposal_id", proposal.clone()),
                ("seq", num(1)),
                ("content", text(&content(&old(18), secret))),
                ("created_at", num(1)),
            ],
        );
        insert(
            &conn,
            "proposal_transitions",
            &[
                ("proposal_id", proposal.clone()),
                ("op", text("submit")),
                ("to_state", text("held-for-review")),
                ("actor", a.clone()),
                ("reason", text(secret)),
                ("at", num(1)),
            ],
        );
        insert(
            &conn,
            "proposal_comments",
            &[
                ("id", id("comment")),
                ("seq", num(1)),
                ("proposal_id", proposal.clone()),
                ("revision", num(1)),
                ("author", a.clone()),
                ("body", text(secret)),
                ("created_at", num(1)),
            ],
        );
        insert(
            &conn,
            "proposal_decisions",
            &[
                ("id", id("decision")),
                ("seq", num(1)),
                ("proposal_id", proposal.clone()),
                ("revision", num(1)),
                ("reviewer", r.clone()),
                ("kind", text("approve")),
                ("body", text(secret)),
                ("created_at", num(1)),
                ("reviewer_rung", text("reviewer")),
                ("policy_block", text(&old(1))),
            ],
        );
        insert(
            &conn,
            "acceptances",
            &[
                ("id", id("acceptance")),
                ("seq", num(1)),
                ("proposal_id", proposal.clone()),
                ("revision", num(1)),
                ("wiki_id", w.clone()),
                ("view", text("heads/main")),
                ("acceptor", r.clone()),
                ("acceptor_role", text("maintainer")),
                ("policy_version", text("1")),
                ("proposer", a.clone()),
                ("digest", text(&old_change_digest(0))),
                ("bytes", num(1)),
                ("created_at", num(1)),
                ("policy_block", text(&old(2))),
            ],
        );
        insert(
            &conn,
            "intents",
            &[
                ("id", id("intent")),
                ("seq", num(1)),
                ("acceptance_id", id("acceptance")),
                ("wiki_id", w.clone()),
                ("view", text("heads/main")),
                ("base_block", text(&old(3))),
                ("message_digest", text(DIGEST)),
                ("created_at", num(1)),
                ("message", text(secret)),
            ],
        );
        insert(
            &conn,
            "acceptance_results",
            &[
                ("acceptance_id", id("acceptance")),
                ("outcome", text("sealed")),
                ("block_id", text(&old(4))),
                ("patch_id", text(&old(901))),
                ("at", num(1)),
            ],
        );
        insert(
            &conn,
            "proposal_rollbacks",
            &[("proposal_id", proposal.clone()), ("undoes", text(&old(5)))],
        );
        insert(
            &conn,
            "proposal_overlaps",
            &[
                ("proposal_id", proposal.clone()),
                ("revision", num(1)),
                ("tip_block", text(&old(6))),
                ("texts", text("[]")),
                ("created_at", num(1)),
            ],
        );
        insert(
            &conn,
            "system_acts",
            &[
                ("id", id("system")),
                ("seq", num(1)),
                ("wiki_id", w.clone()),
                ("view", text("heads/main")),
                ("kind", text("import")),
                ("base_block", text(&old(7))),
                ("message", text(secret)),
                ("message_digest", text(DIGEST)),
                ("digest", text(&old_change_digest(1))),
                ("bytes", num(1)),
                ("created_at", num(1)),
            ],
        );
        insert(
            &conn,
            "system_act_ends",
            &[
                ("act_id", id("system")),
                ("outcome", text("sealed")),
                ("block_id", text(&old(8))),
                ("patch_id", text(&old(902))),
                ("at", num(1)),
            ],
        );
        insert(
            &conn,
            "view_acts",
            &[
                ("id", id("viewact")),
                ("seq", num(1)),
                ("wiki_id", w.clone()),
                ("name", text("draft")),
                ("forked_from", text("heads/main")),
                ("from_block", text(&old(9))),
                ("kind", text("experimental")),
                ("created_by", a.clone()),
                ("created_at", num(1)),
            ],
        );
        insert(
            &conn,
            "claim_comments",
            &[
                ("id", id("claimcomment")),
                ("wiki_id", w.clone()),
                ("claim_id", uuid(1)),
                ("seq", num(1)),
                ("author", a.clone()),
                ("body", text(secret)),
                ("created_at", num(1)),
            ],
        );
        insert(
            &conn,
            "block_seen",
            &[
                ("wiki_id", w.clone()),
                ("block_id", text(&old(10))),
                ("seen_at", num(77)),
            ],
        );
        insert(
            &conn,
            "grant_decisions",
            &[
                ("id", id("grant")),
                ("seq", num(1)),
                ("wiki_id", w.clone()),
                ("at", num(1)),
                ("target", a.clone()),
                ("rung_after", text("contributor")),
                ("policy_block", text(&old(11))),
                ("reason", text(secret)),
            ],
        );
        insert(
            &conn,
            "restrictions",
            &[
                ("id", id("restriction")),
                ("seq", num(1)),
                ("wiki_id", w.clone()),
                ("at", num(1)),
                ("event", text("set")),
                ("account", a.clone()),
                ("actor", r.clone()),
                ("actor_rung", text("maintainer")),
                ("policy_block", text(&old(12))),
                ("reason", text(secret)),
                ("expires_at", num(9)),
            ],
        );
        insert(
            &conn,
            "protections",
            &[
                ("id", id("protection")),
                ("seq", num(1)),
                ("wiki_id", w.clone()),
                ("at", num(1)),
                ("event", text("set")),
                ("kind", text("page")),
                ("target", text("pages/Home.md")),
                ("requirement", text("review")),
                ("actor", r.clone()),
                ("actor_rung", text("maintainer")),
                ("policy_block", text(&old(13))),
                ("reason", text(secret)),
                ("expires_at", num(9)),
            ],
        );
        // A hide of a change's text (a page revision, named by its block) and one of a comment (named by its own id).
        for (n, kind, item, block) in [
            (21, "page-revision", old(14), Some(old(15))),
            (
                22,
                "claim-comment",
                "00000000-0000-0000-0000-0000000000aa".to_owned(),
                None,
            ),
        ] {
            let mut row = vec![
                ("id", uuid(n)),
                ("seq", num(i64::try_from(n).unwrap())),
                ("wiki_id", w.clone()),
                ("at", num(1)),
                ("act_id", uuid(n + 10)),
                ("event", text("hide")),
                ("item_kind", text(kind)),
                ("item_id", text(&item)),
                ("hides_content", num(1)),
                ("hides_summary", num(0)),
                ("hides_author", num(0)),
                ("reason_category", text("personal-data")),
                ("note", text(secret)),
                ("actor", r.clone()),
                ("actor_rung", text("maintainer")),
            ];
            if let Some(block) = block {
                row.push(("policy_block", text(&block)));
            }
            insert(&conn, "tombstones", &row);
        }
        insert(
            &conn,
            "appeals",
            &[
                ("id", uuid(40)),
                ("seq", num(1)),
                ("wiki_id", w.clone()),
                ("at", num(1)),
                ("action_kind", text("grant")),
                ("action_id", uuid(41)),
                ("appellant", a),
                ("text", text(secret)),
                ("status", text("open")),
            ],
        );
        conn.execute(
            "UPDATE appeals SET status = 'upheld', decided_at = 2, decided_by = ?1, decision_reason = ?2, \
             decided_rung = 'admin', decided_block = ?3 WHERE wiki_id = ?4",
            rusqlite::params![self.reviewer.as_str(), secret, old(16), wiki.as_str()],
        )
        .unwrap();
    }

    /// A rebuild act of the seeded wiki, recorded: it will seal the 18 blocks the seed names.
    fn record(&self, id: &str) -> RebuildAct {
        self.record_of(id, (1..=18).map(old).collect())
    }

    /// The act, and the first two of its phases: the rebuild is built and reads are paused, which is what the rewrite needs.
    fn record_of(&self, id: &str, blocks: Vec<String>) -> RebuildAct {
        let act = self.record_unpaused(id, blocks);
        self.store.record_rebuild_phase(id, 1, 5).unwrap();
        self.store.record_rebuild_phase(id, 2, 5).unwrap();
        act
    }

    /// Phase 5 of the act (it needs phase 4): the merge and the checkpoint are done and recorded.
    fn clean_up(&self, act: &str, at: i64) {
        let done = self
            .store
            .clean_up_after_removal(act, Duration::from_secs(10), at)
            .unwrap();
        assert!(done.done, "{done:?}");
    }

    /// The act alone: no phase recorded.
    fn record_unpaused(&self, id: &str, blocks: Vec<String>) -> RebuildAct {
        self.record_flagged(id, blocks, &[])
    }

    /// The act alone, the blocks in `no_effect` flagged as having nothing left to do.
    fn record_flagged(&self, id: &str, blocks: Vec<String>, no_effect: &[String]) -> RebuildAct {
        let act = self.act_of(id, blocks, no_effect);
        self.store.record_rebuild(&act).unwrap();
        act
    }

    /// The act, not recorded.
    fn act_of(&self, id: &str, blocks: Vec<String>, no_effect: &[String]) -> RebuildAct {
        RebuildAct {
            id: id.to_owned(),
            wiki: self.wiki.clone(),
            plan_digest: DIGEST.to_owned(),
            repo_name: "wiki.rebuild".to_owned(),
            keys_name: "wiki.key.rebuild".to_owned(),
            created_at: 5,
            blocks: blocks
                .into_iter()
                .enumerate()
                .map(|(number, old_block)| RebuildBlock {
                    states: states_at(&old_block),
                    message: format!("the rebuilt message of block {number}"),
                    change_digest: rebuilt_change_digest(number),
                    no_effect: no_effect.contains(&old_block),
                    old_block,
                })
                .collect(),
        }
    }

    fn rewrite_of(&self, act: &str) -> Rewrite {
        Rewrite {
            wiki: self.wiki.clone(),
            act: act.to_owned(),
            plan_digest: DIGEST.to_owned(),
            blocks: (1..=18).map(|n| (old(n), new(n))).collect(),
            states: state_map(&old, &new),
            redactions: Vec::new(),
            contents: Vec::new(),
            was: Vec::new(),
            hides: Vec::new(),
            unlinks: Vec::new(),
            at: 6,
        }
    }

    fn version(&self) -> String {
        self.raw()
            .query_row(
                "SELECT value FROM schema_meta WHERE key = 'schema_version'",
                [],
                |r| r.get(0),
            )
            .unwrap()
    }
}

/// The tables of the database, the FTS5 shadow tables and SQLite's own left out.
fn tables(conn: &Connection) -> Vec<String> {
    conn.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite%' \
         AND name NOT LIKE 'search\\_fts\\_%' ESCAPE '\\' ORDER BY name",
    )
    .unwrap()
    .query_map([], |r| r.get(0))
    .unwrap()
    .collect::<rusqlite::Result<_>>()
    .unwrap()
}

fn columns(conn: &Connection, table: &str) -> Vec<String> {
    conn.prepare(&format!("SELECT name FROM pragma_table_info('{table}')"))
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

/// Every row of every table, as `table|column=value|…`.
fn rows(conn: &Connection) -> Vec<String> {
    let mut out = Vec::new();
    for table in tables(conn) {
        if table == "search_fts" {
            continue;
        }
        let names = columns(conn, &table);
        let select: Vec<String> = names
            .iter()
            .map(|c| format!("'|{c}=' || COALESCE(CAST({c} AS TEXT), '')"))
            .collect();
        let mut statement = conn
            .prepare(&format!("SELECT {} FROM {table}", select.join(" || ")))
            .unwrap();
        let found = statement
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        out.extend(found.into_iter().map(|r| format!("{table}{r}")));
    }
    out.sort();
    out
}

/// The rows of a seeded wiki: those that name it, or an id the seed suffixed for it.
fn rows_of(conn: &Connection, wiki: &WikiId, k: &str) -> Vec<String> {
    let (id, suffix) = (wiki.to_string(), format!("-{k}|"));
    rows(conn)
        .into_iter()
        .filter(|r| r.contains(&id) || format!("{r}|").contains(&suffix))
        .collect()
}

fn schema(conn: &Connection) -> Vec<(String, String, String)> {
    conn.prepare("SELECT type, name, COALESCE(sql, '') FROM sqlite_master ORDER BY type, name")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn the_on_demand_version_goes_when_the_schema_next_changes() {
    // RFC 013 D-6: the next release that changes the schema applies 20 on open and deletes the on-demand path.
    // If the schema reached this number: append version 20 to MIGRATIONS and delete the on-demand path.
    const {
        assert!(SCHEMA_VERSION < REMOVAL_VERSION);
    }
    assert_eq!(REMOVAL_VERSION, 20);
    assert!(MIGRATIONS.iter().all(|(v, _)| *v <= SCHEMA_VERSION));
}

#[test]
fn a_store_stays_at_19_until_a_run_writes_and_reads_of_version_20_answer_as_for_empty_tables() {
    let world = World::new("rm-versions");
    assert_eq!(world.version(), "19");
    let conn = world.raw();
    assert!(!tables(&conn).iter().any(|t| t.starts_with("rebuild_")));
    let s = &world.store;
    assert_eq!(s.rebuild_acts(&world.wiki).unwrap(), Vec::new());
    assert_eq!(s.moved_block(&world.wiki, &old(1)).unwrap(), None);
    assert_eq!(s.removal_generation(&world.wiki).unwrap(), 0);
    assert_eq!(s.redacted_rows("x").unwrap(), Vec::new());
    assert_eq!(s.account_deletion(&world.author).unwrap(), None);
    // A rewrite with no act records nothing and leaves the version.
    assert_eq!(
        s.rewrite_for_removal(&world.rewrite_of("none")),
        Err(StoreError::NotFound)
    );
    assert_eq!(world.version(), "19");
    // Opening again, as every path but a run does, leaves it at 19.
    drop(SqliteStore::open(&world.db()).unwrap());
    assert_eq!(world.version(), "19");
    world.record("act-1");
    assert_eq!(world.version(), "20");
    // A store at 20 opens, and an older build would refuse it by its number.
    let again = SqliteStore::open(&world.db()).unwrap();
    assert_eq!(world.version(), "20");
    assert_eq!(again.rebuild_acts(&world.wiki).unwrap().len(), 1);
    conn.execute(
        "UPDATE schema_meta SET value = '21' WHERE key = 'schema_version'",
        [],
    )
    .unwrap();
    assert!(matches!(
        SqliteStore::open(&world.db()),
        Err(StoreError::SchemaVersion { ref found, known: REMOVAL_VERSION }) if found == "21"
    ));
}

#[test]
fn a_backup_of_a_version_20_store_is_checked_against_a_fresh_version_20_store() {
    let world = World::new("rm-backup");
    let copy = |name: &str| {
        let to = world.dir.0.join(name);
        std::fs::File::create(&to).unwrap();
        let version = inklkunn_store::backup::snapshot(&world.db(), &to).unwrap();
        (to, version)
    };
    let (nineteen, version) = copy("19.sqlite");
    assert_eq!(version, 19);
    inklkunn_store::backup::check_untrusted(&nineteen).unwrap();
    world.record("act-1");
    let (twenty, version) = copy("20.sqlite");
    assert_eq!(version, 20);
    inklkunn_store::backup::check_untrusted(&twenty).unwrap();
    // A version-20 object in a store that says 19 is still refused.
    let conn = Connection::open(&nineteen).unwrap();
    conn.execute_batch("CREATE TABLE block_moves (x)").unwrap();
    drop(conn);
    let e = inklkunn_store::backup::check_untrusted(&nineteen).unwrap_err();
    assert!(e.to_string().contains("block_moves"), "{e}");
}

#[test]
fn every_column_is_rewritten_redacted_derived_or_holds_neither_a_block_id_nor_text() {
    // A column added later fails here until it joins one of the lists (RFC 013 criterion 5).
    let world = World::new("rm-columns");
    world.record("act-1");
    let conn = world.raw();
    // Columns that hold neither a block id nor text a person wrote: ids, numbers, times, fixed words, names of views,
    // paths and accounts' own data (which an account deletion clears, RFC 013 D-9).
    const NEITHER: &str = "
        acceptance_results: acceptance_id outcome word at
        acceptances: id seq proposal_id revision wiki_id view acceptor acceptor_role policy_version proposer bytes created_at hatch
        account_deletion_wikis: account_id wiki_id at
        account_deletions: seq account_id at tag
        account_identities: issuer subject account_id linked_at
        accounts: id display_name login password_hash created_at disabled
        api_tokens: id hash account_id scope label created_at expires_at revoked_at
        appeals: id seq wiki_id at action_kind action_id action_actor appellant status decided_at decided_by overturn_id decided_rung
        audit_log: seq at principal action resource outcome
        block_moves: wiki_id act_id
        compactions: seq at covers covers_deletions optimize_millis vacuum_millis bytes_before bytes_after
        removal_bypass: wiki_id
        state_moves: wiki_id act_id
        block_seen: wiki_id seen_at
        change_claims: acceptance_id claim how
        claim_comments: id wiki_id claim_id seq author parent created_at
        claim_reconfirmations: change_id claim by_id
        decision_claims: decision_id claim
        grant_decisions: id seq wiki_id at actor actor_rung target rung_before rung_after appeal_id
        inbox_events: id seq account_id wiki_id proposal_id kind actor actor_removed comment_id created_at read_at
        intent_completions: intent_id how at
        intents: id seq acceptance_id wiki_id view created_at
        invitation_uses: invitation_id account_id at
        invitations: id hash created_at expires_at wiki_id role
        lease_holders: wiki_id holder purpose acceptance_id since
        proposal_comments: id seq proposal_id revision author parent created_at
        proposal_decisions: id seq proposal_id revision reviewer kind created_at reviewer_rung
        proposal_drafts: proposal_id
        proposal_overlaps: seq proposal_id revision created_at
        proposal_reconfirms: proposal_id change_id
        proposal_revisions: proposal_id seq created_at
        proposal_rollbacks: proposal_id
        proposal_transitions: seq proposal_id op from_state to_state actor at operator
        proposals: id seq wiki_id view state author superseded_by created_at updated_at submitted_at closed_at
        protections: id seq wiki_id at event kind target requirement rung actor actor_rung expires_at of_event appeal_id
        rebuild_acts: id seq wiki_id plan_digest repo_name keys_name created_at
        rebuild_blocks: act_id number no_effect
        rebuild_states: act_id number view
        removed_hides: wiki_id hide_act act_id
        rebuild_cleanup: act_id step millis at
        rebuild_ends: act_id outcome at
        rebuild_phases: seq act_id phase at
        recovery_act_ends: act_id ending at
        recovery_acts: id seq wiki_id created_at
        redactions: seq act_id table_name row_key
        restrictions: id seq wiki_id at event account actor actor_rung expires_at of_event appeal_id
        role_grants: wiki_id account_id role granted_by granted_at seq
        schema_meta: key value
        sessions: id_hash account_id csrf created_at expires_at
        system_act_ends: act_id outcome word at
        system_acts: id seq wiki_id view kind bytes created_at
        tombstones: id seq wiki_id at act_id event item_kind item_ref hides_content hides_summary hides_author reason_category affected actor actor_rung of_event appeal_id declined_transition
        view_act_ends: act_id outcome word at
        view_acts: id seq wiki_id name forked_from kind created_by created_at
        watches: account_id wiki_id kind target created_at seq
        wiki_flags: wiki_id reason act since
        wikis: id slug display_name default_view default_license languages visibility policy_bootstrap prikk_format_version verification_state verification_at author_key_id maintainer_key_id created_at seq checkpoint_prikk_version checkpoint_refresh_requested_at attempt_at attempt_why verification_explained_by
        write_generation: wiki_id view generation
    ";
    // The ids of the **old history**, kept as they were: what a removal gives a new id to is the one it moves, and these are
    // the names of what it replaced. A patch id changes in a rebuild (the rebuild makes new patches) and is not moved by the
    // rewrite; it is still returned as the patch of an act that was already signed (RM-T4 decides what it should say).
    const HISTORICAL: &str = "
        acceptance_results: patch_id
        audit_log: detail
        block_moves: old_block new_block
        state_moves: old_state new_state
        recovery_acts: plan
        rebuild_blocks: old_block
        rebuild_states: old_state
        system_act_ends: patch_id
    ";
    let mut historical = BTreeSet::new();
    for line in HISTORICAL.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (table, names) = line.split_once(':').unwrap();
        for name in names.split_whitespace() {
            historical.insert((table.to_owned(), name.to_owned()));
        }
    }
    let mut neither = BTreeSet::new();
    for line in NEITHER.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (table, names) = line.split_once(':').unwrap();
        for name in names.split_whitespace() {
            neither.insert((table.to_owned(), name.to_owned()));
        }
    }
    let listed: Vec<(String, String)> =
        [BLOCK_COLUMNS, CONTENT_COLUMNS, TEXT_COLUMNS, DIGEST_COLUMNS]
            .concat()
            .iter()
            .map(|(t, c)| ((*t).to_owned(), (*c).to_owned()))
            .collect();
    let mut all = BTreeSet::new();
    for table in tables(&conn) {
        if DERIVED_TABLES.contains(&table.as_str()) {
            continue;
        }
        for column in columns(&conn, &table) {
            all.insert((table.clone(), column));
        }
    }
    for column in &all {
        let in_lists = listed.iter().filter(|l| *l == column).count();
        let in_neither = usize::from(neither.contains(column));
        let in_history = usize::from(historical.contains(column));
        assert!(
            in_lists + in_neither + in_history >= 1,
            "{column:?} is in no list: does it hold a block id or text?"
        );
        assert!(
            in_lists + in_neither + in_history == 1,
            "{column:?} is in more than one list"
        );
    }
    for column in listed.iter().chain(&neither).chain(&historical) {
        assert!(all.contains(column), "{column:?} is listed and not there");
    }
    // Every derived table is there.
    let there = tables(&conn);
    for table in DERIVED_TABLES {
        assert!(there.iter().any(|t| t == table), "{table}");
    }
}

#[test]
fn a_rewrite_moves_every_block_id_keeps_the_triggers_and_leaves_an_unnamed_hide_hiding() {
    let world = World::new("rm-rewrite");
    world.seed(&world.other, "b", "another wiki's words");
    world.record("act-1");
    let conn = world.raw();
    let other_before = rows_of(&conn, &world.other, "b");
    assert!(other_before.len() >= 17, "{other_before:?}");
    let schema_before = schema(&conn);
    let changed = world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"))
        .unwrap();
    assert!(changed >= 17, "{changed}");
    assert_eq!(
        schema(&conn),
        schema_before,
        "tables and triggers as they were"
    );
    // The other wiki's rows, which held the very same ids, are untouched in every column.
    assert_eq!(rows_of(&conn, &world.other, "b"), other_before);
    // No old id stays for this wiki, but where the map keeps it.
    for row in rows_of(&conn, &world.wiki, "a") {
        for n in 1..=18 {
            assert!(
                !row.contains(&old(n)) || row.starts_with("block_moves|"),
                "{n}: {row}"
            );
        }
    }
    let mine = |sql: &str| -> String {
        conn.query_row(sql, rusqlite::params![world.wiki.as_str()], |r| r.get(0))
            .unwrap()
    };
    for (n, sql) in [
        (
            1,
            "SELECT policy_block FROM proposal_decisions d JOIN proposals p ON p.id = d.proposal_id WHERE p.wiki_id = ?1",
        ),
        (2, "SELECT policy_block FROM acceptances WHERE wiki_id = ?1"),
        (3, "SELECT base_block FROM intents WHERE wiki_id = ?1"),
        (
            4,
            "SELECT block_id FROM acceptance_results r JOIN acceptances a ON a.id = r.acceptance_id WHERE a.wiki_id = ?1",
        ),
        (
            5,
            "SELECT undoes FROM proposal_rollbacks r JOIN proposals p ON p.id = r.proposal_id WHERE p.wiki_id = ?1",
        ),
        (
            6,
            "SELECT tip_block FROM proposal_overlaps o JOIN proposals p ON p.id = o.proposal_id WHERE p.wiki_id = ?1",
        ),
        (7, "SELECT base_block FROM system_acts WHERE wiki_id = ?1"),
        (
            8,
            "SELECT block_id FROM system_act_ends e JOIN system_acts s ON s.id = e.act_id WHERE s.wiki_id = ?1",
        ),
        (9, "SELECT from_block FROM view_acts WHERE wiki_id = ?1"),
        (10, "SELECT block_id FROM block_seen WHERE wiki_id = ?1"),
        (
            11,
            "SELECT policy_block FROM grant_decisions WHERE wiki_id = ?1",
        ),
        (
            12,
            "SELECT policy_block FROM restrictions WHERE wiki_id = ?1",
        ),
        (
            13,
            "SELECT policy_block FROM protections WHERE wiki_id = ?1",
        ),
        (
            14,
            "SELECT item_id FROM tombstones WHERE wiki_id = ?1 AND item_kind = 'page-revision'",
        ),
        (
            15,
            "SELECT policy_block FROM tombstones WHERE wiki_id = ?1 AND item_kind = 'page-revision'",
        ),
        (16, "SELECT decided_block FROM appeals WHERE wiki_id = ?1"),
    ] {
        assert_eq!(mine(sql), new(n), "{sql}");
    }
    for (n, table) in [(17, "proposal_drafts"), (18, "proposal_revisions")] {
        let stored: String = mine(&format!(
            "SELECT content FROM {table} WHERE proposal_id IN (SELECT id FROM proposals WHERE wiki_id = ?1)"
        ));
        let content: RevisionContent = serde_json::from_str(&stored).unwrap();
        assert_eq!(content.base.block_id, new(n), "{table}");
        assert_eq!(
            content.base.state_id,
            state_of(&new(n)),
            "the state moves with its block, to the state the act's rebuild gave it"
        );
    }
    // `block_seen` keeps when the block was first seen.
    let seen: i64 = conn
        .query_row(
            "SELECT seen_at FROM block_seen WHERE wiki_id = ?1",
            rusqlite::params![world.wiki.as_str()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(seen, 77);
    // An unnamed hide still hides, on the block's new id.
    let now = world
        .store
        .tombstone_events_of_id(&world.wiki, HiddenItemKind::PageRevision, &new(14))
        .unwrap();
    assert!(hidden_parts(&now).content, "{now:?}");
    assert!(
        world
            .store
            .tombstone_events_of_id(&world.wiki, HiddenItemKind::PageRevision, &old(14))
            .unwrap()
            .is_empty()
    );
    // The map, the generation, the phase and the record of rows.
    assert_eq!(
        world.store.moved_block(&world.wiki, &old(1)).unwrap(),
        Some(new(1))
    );
    assert_eq!(
        world.store.moved_block(&world.other, &old(1)).unwrap(),
        None
    );
    assert_eq!(world.store.removal_generation(&world.wiki).unwrap(), 1);
    assert_eq!(world.store.removal_generation(&world.other).unwrap(), 0);
    let acts = world.store.rebuild_acts(&world.wiki).unwrap();
    assert_eq!(
        acts.iter().map(|a| a.phase).collect::<Vec<_>>(),
        vec![Some(3)]
    );
    let listed = world.store.redacted_rows("act-1").unwrap();
    assert!(
        listed.contains(&(
            "block_seen".to_owned(),
            format!("{}/{}", world.wiki, new(10))
        )) && listed.contains(&("proposal_revisions".to_owned(), "proposal-a/1".to_owned())),
        "{listed:?}"
    );
    // The store is append-only again; and while the act is open the guard of the wiki answers first for the wiki's own tables (RM-H12).
    for (sql, says) in [
        // (Which of the two triggers SQLite runs first is not defined; either one refuses.)
        (
            "UPDATE tombstones SET note = 'x'",
            "append-only|permanent removal",
        ),
        (
            "DELETE FROM proposal_revisions",
            "append-only|permanent removal",
        ),
        (
            "UPDATE block_moves SET new_block = old_block",
            "append-only",
        ),
        ("UPDATE redactions SET row_key = 'x'", "append-only"),
    ] {
        let e = conn.execute(sql, []).unwrap_err();
        assert!(
            says.split('|').any(|w| e.to_string().contains(w)),
            "{sql}: {e}"
        );
    }
    // A rewrite happens once.
    assert_eq!(
        world.store.rewrite_for_removal(&world.rewrite_of("act-1")),
        Err(StoreError::AlreadyRecorded)
    );
}

#[test]
fn a_second_removal_moves_the_map_so_a_lookup_is_one_step() {
    let world = World::new("rm-twice");
    world.record("act-1");
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"))
        .unwrap();
    // After the rewrite there is no going back.
    assert_eq!(
        world.store.end_rebuild("act-1", RebuildEnd::Abandoned, 7),
        Err(StoreError::StateChanged)
    );
    world.store.record_rebuild_phase("act-1", 4, 7).unwrap();
    world.clean_up("act-1", 7);
    world
        .store
        .end_rebuild("act-1", RebuildEnd::Finished, 7)
        .unwrap();
    world.record_of("act-2", (1..=18).map(new).collect());
    let mut second = world.rewrite_of("act-2");
    let newer = |n: u64| format!("{:064x}", 0x2000 + n);
    second.blocks = (1..=18).map(|n| (new(n), newer(n))).collect();
    second.states = state_map(&new, &newer);
    second.at = 9;
    world.store.rewrite_for_removal(&second).unwrap();
    assert_eq!(
        world.store.moved_block(&world.wiki, &old(4)).unwrap(),
        Some(newer(4))
    );
    assert_eq!(
        world.store.moved_block(&world.wiki, &new(4)).unwrap(),
        Some(newer(4))
    );
    assert_eq!(world.store.removal_generation(&world.wiki).unwrap(), 2);
    // What a reader of an old address asks (RFC 013 D-8): the new id in one step and when the removal that first moved it ran; an id of
    // the second removal's own, and an id no removal moved.
    assert_eq!(
        world.store.moved_to(&world.wiki, &old(4)).unwrap(),
        Some(MovedBlock {
            new_block: newer(4),
            at: 6
        })
    );
    assert_eq!(
        world.store.moved_to(&world.wiki, &new(4)).unwrap(),
        Some(MovedBlock {
            new_block: newer(4),
            at: second.at
        })
    );
    assert_eq!(world.store.moved_to(&world.wiki, &newer(4)).unwrap(), None);
    assert_eq!(world.store.moved_to(&world.other, &old(4)).unwrap(), None);
    // The change a copy of a message is of is read by its id now, through every move (RM-R2): the first act's row for the fourth block
    // and the second act's both say the block the second removal gave it.
    let cells = world.store.text_cells(&world.wiki).unwrap();
    let of = |act: &str, number: usize| {
        cells
            .iter()
            .find(|c| c.table == "rebuild_blocks" && c.key == [act.to_owned(), number.to_string()])
            .and_then(|c| c.of_change.clone())
    };
    assert_eq!(of("act-1", 3), Some(newer(4)));
    assert_eq!(of("act-2", 3), Some(newer(4)));
    // A base a client sent before either removal: moved to the newest ids in one step, whichever removal it predates; a pair that
    // names one of the two and not the other is refused; one of no replaced history is kept (RM-H12).
    let base_of = |state: String, block: String| Base {
        state_id: state,
        block_id: block,
    };
    for (state, block) in [
        (state_of(&old(4)), old(4)),
        (state_of(&new(4)), new(4)),
        (side_state_of(&old(4)), old(4)),
    ] {
        let moved = world
            .store
            .moved_base(&world.wiki, &base_of(state.clone(), block))
            .unwrap();
        let expected = if state == side_state_of(&old(4)) {
            side_state_of(&newer(4))
        } else {
            state_of(&newer(4))
        };
        assert_eq!(moved, BaseMove::Moved(base_of(expected, newer(4))));
    }
    assert_eq!(
        world
            .store
            .moved_base(&world.wiki, &base_of(state_of(&old(4)), new(5)))
            .unwrap(),
        BaseMove::Moved(base_of(state_of(&newer(4)), newer(5))),
        "a pair that is not one block's is moved id by id, as the stored drafts' are checked by the rewrite"
    );
    assert_eq!(
        world
            .store
            .moved_base(&world.wiki, &base_of(state_of(&newer(4)), old(4)))
            .unwrap(),
        BaseMove::Refused,
        "the present state beside a replaced block is a pair no view had"
    );
    assert_eq!(
        world
            .store
            .moved_base(&world.wiki, &base_of(state_of(&newer(4)), newer(4)))
            .unwrap(),
        BaseMove::Kept
    );
    // Another wiki is not touched by this wiki's maps.
    assert_eq!(
        world
            .store
            .moved_base(&world.other, &base_of(state_of(&old(4)), old(4)))
            .unwrap(),
        BaseMove::Kept
    );
}

#[test]
fn a_rewrite_that_does_not_commit_leaves_the_store_as_it_was_and_its_triggers_standing() {
    let world = World::new("rm-kill");
    world.seed(&world.other, "b", "another wiki's words");
    world.record("act-1");
    let conn = world.raw();
    let (cells, objects) = (rows(&conn), schema(&conn));
    let same = |why: &str| {
        assert_eq!(rows(&conn), cells, "{why}");
        assert_eq!(schema(&conn), objects, "{why}");
    };
    // **The plan no longer holds** (RM-H9): checked in the transaction with SQL alone. A cell that is not as the plan read it, and an
    // act that has no hide in force any more, each refuse the rewrite and change nothing.
    let mut stale = world.rewrite_of("act-1");
    stale.was = vec![CellWas {
        table: "tombstones",
        column: "note",
        key: vec![CLAIM_COMMENT_HIDE.to_owned()],
        digest: message_digest("not what the cell holds"),
    }];
    assert_eq!(
        world.store.rewrite_for_removal(&stale),
        Err(StoreError::PlanChanged)
    );
    same("a cell the plan read has changed");
    let mut gone = world.rewrite_of("act-1");
    gone.hides = vec!["00000000-0000-0000-0000-00000000dead".to_owned()];
    assert_eq!(
        world.store.rewrite_for_removal(&gone),
        Err(StoreError::PlanChanged)
    );
    same("an act that has no hide in force");
    // The digest is not the act's.
    let mut wrong = world.rewrite_of("act-1");
    wrong.plan_digest = old(3);
    assert_eq!(
        world.store.rewrite_for_removal(&wrong),
        Err(StoreError::PlanChanged)
    );
    same("another digest");
    // The last redaction fails, after the triggers were dropped: all of it is rolled back.
    for bad in [
        Redaction {
            table: "proposal_comments",
            column: "body",
            key: vec!["no-such-comment".to_owned()],
            value: REMOVED_TEXT.to_owned(),
        },
        Redaction {
            table: "wikis",
            column: "display_name",
            key: vec![world.wiki.to_string()],
            value: REMOVED_TEXT.to_owned(),
        },
        // Another wiki's rows, by their real keys.
        Redaction {
            table: "proposals",
            column: "summary",
            key: vec!["proposal-b".to_owned()],
            value: REMOVED_TEXT.to_owned(),
        },
        Redaction {
            table: "proposal_comments",
            column: "body",
            key: vec!["comment-b".to_owned()],
            value: REMOVED_TEXT.to_owned(),
        },
    ] {
        let mut rewrite = world.rewrite_of("act-1");
        rewrite.redactions = vec![
            Redaction {
                table: "proposals",
                column: "summary",
                key: vec!["proposal-a".to_owned()],
                value: REMOVED_TEXT.to_owned(),
            },
            bad,
        ];
        assert!(world.store.rewrite_for_removal(&rewrite).is_err());
        same("a redaction that names nothing");
    }
    // Another wiki's draft.
    let mut rewrite = world.rewrite_of("act-1");
    rewrite.contents = vec![ContentRedaction {
        proposal: "proposal-b".to_owned(),
        revision: None,
        content: revision(&old(17), REMOVED_TEXT),
    }];
    assert!(world.store.rewrite_for_removal(&rewrite).is_err());
    same("another wiki's draft");
    // A map that leaves out a block the act records, or names one it does not.
    for blocks in [
        (1..=17).map(|n| (old(n), new(n))).collect(),
        (1..=19).map(|n| (old(n), new(n))).collect(),
        Vec::new(),
    ] {
        let mut rewrite = world.rewrite_of("act-1");
        rewrite.blocks = blocks;
        assert!(world.store.rewrite_for_removal(&rewrite).is_err());
        same("not the act's blocks");
    }
    // The rewrite's phase is its own, and a run is not finished before it.
    assert_eq!(
        world.store.record_rebuild_phase("act-1", 3, 7),
        Err(StoreError::StateChanged)
    );
    assert_eq!(
        world.store.end_rebuild("act-1", RebuildEnd::Finished, 7),
        Err(StoreError::StateChanged)
    );
    same("phase 3 and an end by hand");
    // Block ids that are not one new id for each old one.
    for blocks in [
        vec![(old(1), new(1)), (old(2), new(1))],
        vec![(old(1), old(2)), (old(2), new(2))],
        vec![(old(1), "x".to_owned())],
    ] {
        let mut rewrite = world.rewrite_of("act-1");
        rewrite.blocks = blocks;
        assert!(world.store.rewrite_for_removal(&rewrite).is_err());
        same("bad block ids");
    }
    // A store whose triggers are not the migrations' is not rewritten.
    conn.execute_batch("DROP TRIGGER tombstones_no_update")
        .unwrap();
    let objects_now = schema(&conn);
    assert!(
        world
            .store
            .rewrite_for_removal(&world.rewrite_of("act-1"))
            .is_err()
    );
    assert_eq!(schema(&conn), objects_now);
}

#[test]
fn an_author_link_is_cleared_for_a_comment_and_a_closed_proposal_and_never_for_an_open_one_or_twice()
 {
    let world = World::new("rm-unlink");
    world.record("act-1");
    let unlink = |table, id: &str| AuthorUnlink {
        table,
        id: id.to_owned(),
    };
    let author_of =
        |sql: &str| -> Option<String> { world.raw().query_row(sql, [], |r| r.get(0)).unwrap() };
    // The proposal of the seed is held for review: its author is whose proposal it is.
    let mut rewrite = world.rewrite_of("act-1");
    rewrite.unlinks = vec![unlink("proposals", "proposal-a")];
    let refused = world.store.rewrite_for_removal(&rewrite);
    assert!(
        matches!(&refused, Err(StoreError::Backend(why)) if why.contains("an open proposal keeps its author")),
        "{refused:?}"
    );
    // A table with no author column, and a row the wiki does not have, are refused.
    for (table, id) in [
        ("tombstones", "x"),
        ("proposal_comments", "no-such-comment"),
    ] {
        rewrite.unlinks = vec![unlink(table, id)];
        assert!(
            world.store.rewrite_for_removal(&rewrite).is_err(),
            "{table}"
        );
    }
    assert!(author_of("SELECT author FROM proposal_comments").is_some());
    // The version-20 tables were made again with the rows as they were.
    assert_eq!(
        world
            .raw()
            .query_row("SELECT COUNT(*) FROM proposal_comments", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        1
    );
    // The acceptances too (RM-O4): the table was made again with its rows, the proposer nullable, and the write-once triggers back.
    assert_eq!(
        world
            .raw()
            .query_row(
                "SELECT COUNT(*) FROM acceptances WHERE proposer = ?1",
                [world.author.as_str()],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        1
    );
    assert!(
        world
            .raw()
            .execute("UPDATE acceptances SET bytes = 2", [])
            .is_err(),
        "the acceptances are still written once"
    );
    // Closed, the proposal's link goes, and so does the comment's; the same rewrite twice is refused for a link already clear.
    world
        .raw_planting()
        .execute("UPDATE proposals SET state = 'declined'", [])
        .unwrap();
    rewrite.unlinks = vec![
        unlink("proposals", "proposal-a"),
        unlink("proposal_comments", "comment-a"),
    ];
    world.store.rewrite_for_removal(&rewrite).unwrap();
    assert_eq!(author_of("SELECT author FROM proposals"), None);
    assert_eq!(author_of("SELECT author FROM proposal_comments"), None);
    // A link cleared is a row that is listed as rewritten, without a name.
    let listed = world.store.redacted_rows("act-1").unwrap();
    assert!(
        listed.contains(&("proposals".to_owned(), "proposal-a".to_owned())),
        "{listed:?}"
    );
    // Read back, a cleared link is nobody's: it is no account's, whoever asks.
    let none = inklkunn_store::Author::from_stored(None).unwrap();
    assert_eq!(none, inklkunn_store::Author::Removed);
    assert!(none.account().is_none());
    assert!(!none.is(&AccountId::new()));
    assert!(!none.is_viewer(None));
    // The tables still refuse an update, a delete and a replacing insert, as they did.
    for sql in [
        "UPDATE proposal_comments SET body = 'x'",
        "DELETE FROM proposal_comments",
    ] {
        assert!(world.raw().execute(sql, []).is_err(), "{sql}");
    }
    // And a second removal clears nothing that is clear.
    let mut again = world.rewrite_of("act-1");
    again.unlinks = vec![unlink("proposal_comments", "comment-a")];
    assert!(world.store.rewrite_for_removal(&again).is_err());
}

/// **A removal of a comment's author deletes only the events that are about that comment** (RM-O3): the replies to it. A reply to the person's
/// other comment and a mention of them elsewhere on the proposal stay; an event written before the column existed does not say what it was
/// about and goes, as it did.
#[test]
fn hiding_one_comment_deletes_only_the_events_about_replies_to_it() {
    let world = World::new("rm-comment-events");
    world.record("act-1");
    let (author, reviewer) = (world.author.as_str(), world.reviewer.as_str());
    let conn = world.raw_planting();
    let comment = |id: &str, by: &str, parent: Option<&str>, seq: i64| {
        let mut columns = vec![
            ("id", text(id)),
            ("seq", num(seq)),
            ("proposal_id", text("proposal-a")),
            ("revision", num(1)),
            ("author", text(by)),
            ("body", text("a reply")),
            ("created_at", num(seq)),
        ];
        if let Some(parent) = parent {
            columns.push(("parent", text(parent)));
        }
        insert(&conn, "proposal_comments", &columns);
    };
    comment("comment-b", author, None, 5);
    comment("reply-to-a", reviewer, Some("comment-a"), 6);
    comment("reply-to-b", reviewer, Some("comment-b"), 7);
    comment("mentions", reviewer, None, 8);
    let event = |id: &str, kind: &str, caused_by: Option<&str>, seq: i64| {
        let mut columns = vec![
            ("id", text(id)),
            ("seq", num(seq)),
            ("account_id", text(author)),
            ("wiki_id", text(world.wiki.as_str())),
            ("proposal_id", text("proposal-a")),
            ("kind", text(kind)),
            ("actor", text(reviewer)),
            ("created_at", num(seq)),
        ];
        if let Some(c) = caused_by {
            columns.push(("comment_id", text(c)));
        }
        insert(&conn, "inbox_events", &columns);
    };
    event("e-reply-to-a", "replied", Some("reply-to-a"), 1);
    event("e-reply-to-b", "replied", Some("reply-to-b"), 2);
    event("e-mention", "mentioned", Some("mentions"), 3);
    event("e-before-the-column", "replied", None, 4);
    let mut rewrite = world.rewrite_of("act-1");
    rewrite.unlinks = vec![AuthorUnlink {
        table: "proposal_comments",
        id: "comment-a".to_owned(),
    }];
    world.store.rewrite_for_removal(&rewrite).unwrap();
    let left: Vec<String> = {
        let conn = world.raw();
        let mut statement = conn
            .prepare("SELECT id FROM inbox_events WHERE account_id = ?1 ORDER BY seq")
            .unwrap();
        statement
            .query_map([author], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    assert_eq!(
        left,
        vec!["e-reply-to-b".to_owned(), "e-mention".to_owned()],
        "the reply to the hidden comment and the event that does not say went; the others about the person stay"
    );
}

/// **A removal that hides an author takes the person's id from every row of the item that the hide masked** (RM-M1), not only from
/// the proposal's own column: the log's steps the person made, the comments the person wrote on it, and the inbox events about it with the
/// person as the actor. Another person's rows, and another wiki's, stay.
#[test]
fn clearing_the_link_of_a_closed_proposal_leaves_no_row_of_the_item_that_holds_the_authors_id() {
    let world = World::new("rm-companions");
    world.seed(&world.other, "b", "other secret");
    world.record("act-1");
    let (author, reviewer) = (world.author.as_str(), world.reviewer.as_str());
    let conn = world.raw_planting();
    let event = |id: &str, to: &str, actor: &str, wiki: &WikiId, proposal: &str| {
        insert(
            &conn,
            "inbox_events",
            &[
                ("id", text(id)),
                ("seq", num(1)),
                ("account_id", text(to)),
                ("wiki_id", text(wiki.as_str())),
                ("proposal_id", text(proposal)),
                ("kind", text("withdrawn")),
                ("actor", text(actor)),
                ("created_at", num(1)),
            ],
        );
    };
    event("e-by-author", reviewer, author, &world.wiki, "proposal-a");
    event("e-by-reviewer", author, reviewer, &world.wiki, "proposal-a");
    event("e-other-wiki", reviewer, author, &world.other, "proposal-b");
    insert(
        &conn,
        "proposal_transitions",
        &[
            ("proposal_id", text("proposal-a")),
            ("op", text("withdraw")),
            ("from_state", text("held-for-review")),
            ("to_state", text("withdrawn")),
            ("actor", text(reviewer)),
            ("reason", text("by the reviewer")),
            ("at", num(2)),
        ],
    );
    conn.execute(
        "UPDATE proposals SET state = 'declined' WHERE id = 'proposal-a'",
        [],
    )
    .unwrap();
    let held =
        |sql: &str, who: &str| -> i64 { world.raw().query_row(sql, [who], |r| r.get(0)).unwrap() };
    // The same account's rows of the other wiki's proposal: kept.
    let in_item = |who: &str| -> i64 {
        held(
            "SELECT (SELECT COUNT(*) FROM proposal_transitions WHERE proposal_id = 'proposal-a' AND actor = ?1) \
              + (SELECT COUNT(*) FROM proposal_comments WHERE proposal_id = 'proposal-a' AND author = ?1) \
              + (SELECT COUNT(*) FROM inbox_events WHERE proposal_id = 'proposal-a' AND actor = ?1) \
              + (SELECT COUNT(*) FROM acceptances WHERE proposal_id = 'proposal-a' AND proposer = ?1) \
              + (SELECT COUNT(*) FROM proposals WHERE id = 'proposal-a' AND author = ?1)",
            who,
        )
    };
    assert_eq!(
        in_item(author),
        5,
        "the seed: the step, the comment, the event, the acceptance's proposer and the proposal"
    );
    // The acceptance of it counts in the author's window of accepted bytes while the link stands, and not after (RM-O4).
    use inklkunn_store::AcceptanceStore as _;
    assert_eq!(
        world
            .store
            .accepted_bytes_since(&world.wiki, &world.author, 0)
            .unwrap()
            .len(),
        1
    );
    let mut rewrite = world.rewrite_of("act-1");
    rewrite.unlinks = vec![AuthorUnlink {
        table: "proposals",
        id: "proposal-a".to_owned(),
    }];
    world.store.rewrite_for_removal(&rewrite).unwrap();
    assert!(
        world
            .store
            .accepted_bytes_since(&world.wiki, &world.author, 0)
            .unwrap()
            .is_empty(),
        "a cleared proposer no longer counts in that person's window"
    );
    assert_eq!(
        in_item(author),
        0,
        "no row of the item holds the hidden author's id"
    );
    assert_eq!(
        in_item(reviewer),
        1,
        "the reviewer's own step stays; the event told to the author went with the link (RM-N12)"
    );
    assert_eq!(
        held(
            "SELECT COUNT(*) FROM inbox_events WHERE wiki_id = ?1 AND actor IS NOT NULL",
            world.other.as_str()
        ),
        1,
        "the other wiki's rows (and the same account's id in them) are not touched"
    );
    assert_eq!(
        held(
            "SELECT COUNT(*) FROM proposal_transitions WHERE actor = ?1",
            author
        ),
        1,
        "the other wiki's proposal keeps its steps"
    );
    // The step the person made has no one in it, and is not the operator's; the reviewer's names the reviewer.
    let steps: Vec<(Option<String>, bool)> = {
        let conn = world.raw();
        let mut statement = conn
            .prepare("SELECT actor, operator FROM proposal_transitions WHERE proposal_id = 'proposal-a' ORDER BY seq")
            .unwrap();
        statement
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    assert_eq!(
        steps,
        vec![(None, false), (Some(reviewer.to_owned()), false)]
    );
    // Each row is listed as rewritten, without the id.
    let listed = world.store.redacted_rows("act-1").unwrap();
    for table in [
        "proposal_transitions",
        "proposal_comments",
        "inbox_events",
        "proposals",
    ] {
        assert!(
            listed.iter().any(|(t, _)| t == table),
            "{table}: {listed:?}"
        );
    }
    assert!(listed.iter().all(|(_, key)| !key.contains(author)));
}

#[test]
fn redactions_change_the_named_cells_and_are_listed_without_the_old_text() {
    let world = World::new("rm-redact");
    world.record("act-1");
    let mut rewrite = world.rewrite_of("act-1");
    let cell = |table, column, key: &[&str], value: &str| Redaction {
        table,
        column,
        key: key.iter().map(|k| (*k).to_owned()).collect(),
        value: value.to_owned(),
    };
    rewrite.redactions = vec![
        cell("proposals", "summary", &["proposal-a"], REMOVED_TEXT),
        cell("proposal_comments", "body", &["comment-a"], REMOVED_TEXT),
        cell("tombstones", "note", &[CLAIM_COMMENT_HIDE], REMOVED_TEXT),
        cell("rebuild_blocks", "message", &["act-1", "0"], "another"),
        cell("proposal_transitions", "reason", &["1"], REMOVED_TEXT),
    ];
    rewrite.contents = vec![
        ContentRedaction {
            proposal: "proposal-a".to_owned(),
            revision: Some(1),
            content: revision(&old(18), REMOVED_TEXT),
        },
        ContentRedaction {
            proposal: "proposal-a".to_owned(),
            revision: None,
            content: revision(&old(17), REMOVED_TEXT),
        },
    ];
    world.store.rewrite_for_removal(&rewrite).unwrap();
    let conn = world.raw();
    let one = |sql: &str| -> String { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
    assert_eq!(one("SELECT summary FROM proposals"), REMOVED_TEXT);
    assert_eq!(one("SELECT body FROM proposal_comments"), REMOVED_TEXT);
    assert_eq!(
        one("SELECT note FROM tombstones WHERE item_kind = 'claim-comment'"),
        REMOVED_TEXT
    );
    assert_eq!(one("SELECT message FROM rebuild_blocks"), "another");
    assert_eq!(one("SELECT reason FROM proposal_transitions"), REMOVED_TEXT);
    for table in ["proposal_drafts", "proposal_revisions"] {
        let stored = one(&format!("SELECT content FROM {table}"));
        let read: RevisionContent = serde_json::from_str(&stored).unwrap();
        assert_eq!(
            read.files.first().and_then(|f| f.text.as_deref()),
            Some(REMOVED_TEXT),
            "{table}"
        );
    }
    assert_eq!(read_base(&conn, "proposal_drafts"), new(17));
    let listed = world.store.redacted_rows("act-1").unwrap();
    for row in [
        ("proposals", "proposal-a"),
        ("intents", "intent-a"),
        ("proposal_transitions", "1"),
    ] {
        assert!(
            listed.contains(&(row.0.to_owned(), row.1.to_owned())),
            "{row:?} {listed:?}"
        );
    }
    assert!(!listed.iter().any(|(_, k)| k.contains("secret")));
}

/// **RM-R2: the digest of a message copy follows the copy** when a redaction changes it: a failed attempt's `intents.message_digest` commits
/// to the text it holds, so a redacted message with the old digest would say a text was kept that no longer is. Both are written in the one
/// transaction; a copy no sealed change was made of is read as of no change.
#[test]
fn a_failed_attempts_message_and_its_digest_are_redacted_together() {
    const FAILED: &str = "a failed attempt that names Kim\n\nKind: system\n";
    let world = World::new("rm-copy-digest");
    let conn = world.raw();
    let id = |name: &str| text(&format!("{name}-a"));
    insert(
        &conn,
        "acceptances",
        &[
            ("id", text("acceptance-failed")),
            ("seq", num(2)),
            ("proposal_id", id("proposal")),
            ("revision", num(1)),
            ("wiki_id", text(world.wiki.as_str())),
            ("view", text("heads/main")),
            ("acceptor", text(world.reviewer.as_str())),
            ("acceptor_role", text("maintainer")),
            ("policy_version", text("1")),
            ("proposer", text(world.author.as_str())),
            ("digest", text(&old_change_digest(2))),
            ("bytes", num(1)),
            ("created_at", num(2)),
            ("policy_block", text(&old(2))),
        ],
    );
    insert(
        &conn,
        "intents",
        &[
            ("id", text("intent-failed")),
            ("seq", num(2)),
            ("acceptance_id", text("acceptance-failed")),
            ("wiki_id", text(world.wiki.as_str())),
            ("view", text("heads/main")),
            ("base_block", text(&old(3))),
            ("message_digest", text(&message_digest(FAILED))),
            ("created_at", num(2)),
            ("message", text(FAILED)),
        ],
    );
    insert(
        &conn,
        "acceptance_results",
        &[
            ("acceptance_id", text("acceptance-failed")),
            ("outcome", text("failed")),
            ("word", text("wiki-busy")),
            ("at", num(2)),
        ],
    );
    drop(conn);
    // Read as the plan reads it: the copy is of the change the same revision sealed (a failed attempt before it), and is not replaced.
    let cells = world.store.text_cells(&world.wiki).unwrap();
    let copy = cells
        .iter()
        .find(|c| c.table == "intents" && c.key == ["intent-failed".to_owned()])
        .expect("the failed attempt's copy is a cell");
    assert!(!copy.replaced);
    assert_eq!(
        copy.of_change,
        Some(old(4)),
        "of the change its revision sealed"
    );
    assert_eq!(
        copy.of_proposal.as_deref(),
        Some("proposal-a"),
        "of the proposal its acceptance was of, sealed or not (RM-S3)"
    );
    world.record("act-1");
    let mut rewrite = world.rewrite_of("act-1");
    let after = "a failed attempt that names Kim\n\nKind: system\nRemoved: name\n";
    rewrite.redactions = vec![
        Redaction {
            table: "intents",
            column: "message",
            key: vec!["intent-failed".to_owned()],
            value: after.to_owned(),
        },
        Redaction {
            table: "intents",
            column: "message_digest",
            key: vec!["intent-failed".to_owned()],
            value: message_digest(after),
        },
    ];
    world.store.rewrite_for_removal(&rewrite).unwrap();
    let conn = world.raw();
    let (message, digest): (String, String) = conn
        .query_row(
            "SELECT message, message_digest FROM intents WHERE id = 'intent-failed'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(message, after);
    assert_eq!(digest, message_digest(after));
}

fn read_base(conn: &Connection, table: &str) -> String {
    let stored: String = conn
        .query_row(&format!("SELECT content FROM {table}"), [], |r| r.get(0))
        .unwrap();
    serde_json::from_str::<RevisionContent>(&stored)
        .unwrap()
        .base
        .block_id
}

/// Is `needle` anywhere in the file at `path`?
fn holds(path: &Path, needle: &str) -> bool {
    std::fs::read(path)
        .is_ok_and(|bytes| bytes.windows(needle.len()).any(|w| w == needle.as_bytes()))
}

/// **What the run itself frees, and no more.** SQLite keeps what was freed earlier, by connections without
/// `secure_delete`, and copies it leaves when it balances its pages: only `VACUUM` clears those, and D-6 rules it out. The
/// seeding connection here sets `secure_delete`, so this test says nothing of such residue (raised for a ruling).
#[test]
fn what_the_run_frees_is_gone_from_the_file_and_the_write_ahead_log_after_the_checkpoint() {
    const PLANTED: &str = "PLANTEDMARKERZQX";
    // As long as a reason may be; and a draft and a derived page long enough to spill into pages of their own, which the
    // rewrite frees.
    let world = World::with_secret("rm-clean", &PLANTED.repeat(200));
    let long = PLANTED.repeat(2000);
    let conn = world.raw();
    conn.execute(
        "UPDATE proposal_drafts SET content = ?1",
        [content(&old(17), &long)],
    )
    .unwrap();
    // A derived row and the search index hold it too.
    conn.execute(
        "INSERT INTO derived_pages (wiki_id, tip, path, lang, presentation, html, meta, links, toc, computed_at) \
         VALUES (?1, ?2, 'pages/Home.md', 'en', 'p', ?3, '{}', '{}', '[]', 1)",
        rusqlite::params![world.wiki.as_str(), old(900), format!("<p>{long}</p>")],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO search_docs (id, wiki_id, tip, path, kind, text) VALUES (1, ?1, ?2, 'pages/Home.md', 'title', ?3)",
        rusqlite::params![world.wiki.as_str(), old(900), long],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO search_fts (rowid, folded) VALUES (1, ?1)",
        rusqlite::params![long.to_lowercase()],
    )
    .unwrap();
    drop(conn);
    assert!(
        holds(&world.db(), PLANTED) || holds(&world.db().with_extension("sqlite-wal"), PLANTED),
        "the text is there to begin with"
    );
    world.record("act-1");
    // The index's format is the one it was made in: the run sets no FTS5 option that is kept in the file for good (RM-F9), so
    // a binary of an older build reads a backup of this store as it reads any other.
    let fts_config = || -> Vec<(String, i64)> {
        let conn = world.raw();
        conn.prepare("SELECT k, v FROM search_fts_config ORDER BY k")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    let config_before = fts_config();
    let mut rewrite = world.rewrite_of("act-1");
    let cells = |table: &'static str, column: &'static str, key: &str| Redaction {
        table,
        column,
        key: vec![key.to_owned()],
        value: REMOVED_TEXT.to_owned(),
    };
    let listed = |table: &str| -> Vec<String> {
        let conn = world.raw();
        let key = match table {
            "proposal_transitions" | "proposal_overlaps" => "seq",
            _ => "id",
        };
        conn.prepare(&format!("SELECT CAST({key} AS TEXT) FROM {table}"))
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    for (table, column) in TEXT_COLUMNS {
        // The JSON columns take a value of their own shape.
        let value = match (*table, *column) {
            ("proposals", "sources") => "[]".to_owned(),
            ("proposal_overlaps", "texts") => "[]".to_owned(),
            ("proposal_comments", "anchor") | ("rebuild_blocks", _) => continue,
            _ => REMOVED_TEXT.to_owned(),
        };
        for key in listed(table) {
            // A cell that already holds the value is not redacted by it: the store refuses a redaction that changes nothing (RM-J1).
            let id = match *table {
                "proposal_transitions" | "proposal_overlaps" => "seq",
                _ => "id",
            };
            let current: Option<String> = world
                .raw()
                .query_row(
                    &format!(
                        "SELECT CAST({column} AS TEXT) FROM {table} WHERE CAST({id} AS TEXT) = ?1"
                    ),
                    [&key],
                    |r| r.get(0),
                )
                .unwrap();
            if current.as_deref() == Some(value.as_str()) {
                continue;
            }
            let mut r = cells(table, column, &key);
            r.value = value.clone();
            rewrite.redactions.push(r);
        }
    }
    rewrite.contents = [(Some(1), old(18)), (None, old(17))]
        .into_iter()
        .map(|(revision_number, base)| ContentRedaction {
            proposal: "proposal-a".to_owned(),
            revision: revision_number,
            content: revision(&base, REMOVED_TEXT),
        })
        .collect();
    world.store.rewrite_for_removal(&rewrite).unwrap();
    // The index's old segments still hold what the delete left until the merge, which is the store's phase 5 (RM-G2).
    world.store.record_rebuild_phase("act-1", 4, 7).unwrap();
    world
        .store
        .clean_up_after_removal("act-1", Duration::from_secs(10), 7)
        .unwrap();
    assert_eq!(
        fts_config(),
        config_before,
        "the index's format is as it was"
    );
    assert!(
        world
            .store
            .checkpoint_truncate(Duration::from_secs(10))
            .unwrap()
    );
    let db = world.db();
    let wal = db.with_extension("sqlite-wal");
    for needle in [PLANTED.to_owned(), PLANTED.to_lowercase()] {
        assert!(!holds(&db, &needle), "{needle} in the file");
        assert!(!holds(&wal, &needle), "{needle} in the log");
    }
}

#[test]
fn the_checkpoint_says_it_did_not_finish_while_a_reader_holds_the_log() {
    let world = World::new("rm-busy");
    world.record("act-1");
    let reader = world.raw();
    reader.execute_batch("BEGIN").unwrap();
    let _: i64 = reader
        .query_row("SELECT COUNT(*) FROM proposals", [], |r| r.get(0))
        .unwrap();
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"))
        .unwrap();
    // While the checkpoint keeps trying, another writer (another wiki's request) is not held up for long.
    let writer = world.raw();
    let slowest = std::thread::scope(|scope| {
        let writing = scope.spawn(move || {
            let mut slowest = Duration::ZERO;
            for n in 0..8 {
                let start = std::time::Instant::now();
                writer
                    .execute("UPDATE accounts SET created_at = ?1", [n])
                    .unwrap();
                slowest = slowest.max(start.elapsed());
                std::thread::sleep(Duration::from_millis(200));
            }
            slowest
        });
        assert!(
            !world
                .store
                .checkpoint_truncate(Duration::from_millis(2500))
                .unwrap()
        );
        writing.join().unwrap()
    });
    assert!(slowest < Duration::from_secs(2), "{slowest:?}");
    reader.execute_batch("COMMIT").unwrap();
    assert!(
        world
            .store
            .checkpoint_truncate(Duration::from_secs(10))
            .unwrap()
    );
}

#[test]
fn an_account_deletion_is_marked_once_with_the_wikis_done() {
    let world = World::new("rm-account");
    world.store.mark_account_deleted(&world.author, 11).unwrap();
    assert_eq!(world.version(), "20");
    world
        .store
        .record_deletion_wiki(&world.author, &world.wiki, 12)
        .unwrap();
    let mark = world
        .store
        .account_deletion(&world.author)
        .unwrap()
        .unwrap();
    assert_eq!((mark.at, mark.wikis), (11, vec![world.wiki.clone()]));
    assert_eq!(
        world.store.mark_account_deleted(&world.author, 13),
        Err(StoreError::AlreadyRecorded)
    );
    assert_eq!(world.store.account_deletion(&world.reviewer).unwrap(), None);
}

/// **Step 1 of an account deletion is one transaction** (RFC 013 D-9): the account is disabled, with no sign-in name, password or
/// identity, its sessions ended, its tokens revoked with their labels cleared, its watches and inbox cleared, and its display name
/// replaced by the former member's label; the row, the id and the time it was made stay.
#[test]
fn deleting_an_account_clears_what_is_private_in_one_step_and_the_row_and_the_id_stay() {
    let world = World::new("rm-account-delete");
    let conn = world.raw();
    let id = world.author.as_str();
    conn.execute(
        "UPDATE accounts SET login = 'ann', password_hash = 'hash', display_name = 'Ann Example' WHERE id = ?1",
        [id],
    )
    .unwrap();
    insert(
        &conn,
        "account_identities",
        &[
            ("issuer", text("https://idp.example")),
            ("subject", text("sub-ann")),
            ("account_id", text(id)),
            ("linked_at", num(2)),
        ],
    );
    insert(
        &conn,
        "sessions",
        &[
            ("id_hash", text("s1")),
            ("account_id", text(id)),
            ("csrf", text("c")),
            ("created_at", num(3)),
            ("expires_at", num(4_000_000_000)),
        ],
    );
    insert(
        &conn,
        "api_tokens",
        &[
            ("id", text("t1")),
            ("hash", text("h1")),
            ("account_id", text(id)),
            ("scope", text("read")),
            ("label", text("Ann's laptop")),
            ("created_at", num(3)),
        ],
    );
    insert(
        &conn,
        "watches",
        &[
            ("account_id", text(id)),
            ("wiki_id", text(world.wiki.as_str())),
            ("kind", text("page")),
            ("target", text("Home")),
            ("created_at", num(3)),
            ("seq", num(1)),
        ],
    );
    insert(
        &conn,
        "inbox_events",
        &[
            ("id", text("e1")),
            ("seq", num(1)),
            ("account_id", text(id)),
            ("wiki_id", text(world.wiki.as_str())),
            ("kind", text("submitted")),
            ("created_at", num(3)),
        ],
    );
    // Another account's rows are not touched.
    insert(
        &conn,
        "sessions",
        &[
            ("id_hash", text("s2")),
            ("account_id", text(world.reviewer.as_str())),
            ("csrf", text("c")),
            ("created_at", num(3)),
            ("expires_at", num(4_000_000_000)),
        ],
    );
    let drafts = |conn: &Connection| -> i64 {
        conn.query_row(
            "SELECT COUNT(*) FROM proposal_drafts WHERE proposal_id IN (SELECT id FROM proposals WHERE author = ?1)",
            [id],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert!(
        drafts(&conn) > 0,
        "the seed has a working copy of a draft of the account's"
    );
    // The seed's proposals have ids no proposal has (the withdrawal of a real one is tested end to end): they are closed here.
    conn.execute("UPDATE proposals SET state = 'declined'", [])
        .unwrap();
    // The account is an administrator of the wiki, and so is another that cannot sign in (no sign-in name, no identity): **the last
    // administrator who can** is refused with the write lock held, and nothing is changed.
    for who in [id, world.reviewer.as_str()] {
        insert(
            &conn,
            "role_grants",
            &[
                ("wiki_id", text(world.wiki.as_str())),
                ("account_id", text(who)),
                ("role", text("admin")),
                ("granted_at", num(1)),
                ("seq", num(if who == id { 1 } else { 2 })),
            ],
        );
    }
    drop(conn);
    let accept = inklkunn_store::access::Role::Maintainer;
    assert_eq!(
        world
            .store
            .delete_account(&world.author, 21, accept, &inklkunn_store::Readers::new()),
        Ok(inklkunn_store::AccountDeleteStep::LastAdministrator(
            world.wiki.clone()
        ))
    );
    assert!(
        world
            .store
            .account(&world.author)
            .unwrap()
            .unwrap()
            .display_name
            .named()
            .is_some(),
        "nothing was changed"
    );
    assert_eq!(world.store.account_deletion(&world.author).unwrap(), None);
    // The other can sign in once it has a sign-in name: the deletion runs.
    world
        .raw()
        .execute(
            "UPDATE accounts SET login = 'rev', password_hash = ?2 WHERE id = ?1",
            rusqlite::params![
                world.reviewer.as_str(),
                "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHQ$aGFzaGhhc2hoYXNoaGFzaGhhc2hoYXNoaGFzaGhhc2g"
            ],
        )
        .unwrap();
    let done = world
        .store
        .delete_account(&world.author, 21, accept, &inklkunn_store::Readers::new())
        .unwrap();
    let inklkunn_store::AccountDeleteStep::Done(step) = done else {
        panic!("{done:?}")
    };
    assert_eq!(
        step.roles,
        vec![(world.wiki.clone(), inklkunn_store::access::Role::Admin)]
    );

    let conn = world.raw();
    let (name, login, hash, disabled, made): (Option<String>, Option<String>, Option<String>, i64, i64) = conn
        .query_row(
            "SELECT display_name, login, password_hash, disabled, created_at FROM accounts WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .unwrap();
    let tag = &id[id.len() - 8..];
    assert_eq!(name, None, "no name, no words, in the row");
    assert_eq!((login, hash, disabled, made), (None, None, 1, 1));
    // The role is gone, as a decision of the operator's (no one acting).
    assert_eq!(
        conn.query_row(
            "SELECT COUNT(*) FROM role_grants WHERE account_id = ?1",
            [id],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    let decision: (Option<String>, String, Option<String>, Option<String>) = conn
        .query_row(
            "SELECT actor, rung_before, rung_after, reason FROM grant_decisions WHERE target = ?1 AND at = 21",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(decision, (None, "admin".to_owned(), None, None));
    let count = |sql: &str, who: &str| -> i64 { conn.query_row(sql, [who], |r| r.get(0)).unwrap() };
    for table in ["sessions", "account_identities", "watches", "inbox_events"] {
        assert_eq!(
            count(
                &format!("SELECT COUNT(*) FROM {table} WHERE account_id = ?1"),
                id
            ),
            0,
            "{table}"
        );
    }
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM sessions WHERE account_id = ?1",
            world.reviewer.as_str()
        ),
        1
    );
    let (label, revoked): (String, Option<i64>) = conn
        .query_row(
            "SELECT label, revoked_at FROM api_tokens WHERE id = 't1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((label.as_str(), revoked), ("", Some(21)));
    assert_eq!(
        drafts(&conn),
        0,
        "the working copies of its drafts are gone"
    );
    // Nothing the person typed is in the file any more.
    for needle in ["Ann Example", "sub-ann", "laptop"] {
        let hits: i64 = conn
            .query_row(&format!("SELECT (SELECT COUNT(*) FROM accounts WHERE display_name LIKE '%{needle}%') + (SELECT COUNT(*) FROM account_identities WHERE subject LIKE '%{needle}%') + (SELECT COUNT(*) FROM api_tokens WHERE label LIKE '%{needle}%')"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(hits, 0, "{needle}");
    }
    // The reader says it is a former member by the tag of the mark (the id's last eight characters), and a second deletion is refused.
    let read = world.store.account(&world.author).unwrap().unwrap();
    assert_eq!(read.display_name.former_member_tag(), Some(tag));
    assert_eq!(read.display_name.named(), None);
    assert!(read.disabled && read.local.is_none());
    assert!(!world.store.can_sign_in(&world.author).unwrap());
    assert_eq!(
        world
            .store
            .delete_account(&world.author, 22, accept, &inklkunn_store::Readers::new()),
        Err(StoreError::AlreadyRecorded)
    );
    assert_eq!(
        world.store.delete_account(
            &AccountId::new(),
            22,
            accept,
            &inklkunn_store::Readers::new()
        ),
        Err(StoreError::AccountNotFound)
    );
    // The account is still the author of what it did: the row is there for the id to point at.
    assert_eq!(
        world
            .store
            .account_deletion(&world.author)
            .unwrap()
            .map(|d| d.at),
        Some(21)
    );
}

/// **Two former members are never one label** (RFC 013 D-9): the second to be deleted whose id ends in the same eight characters has a
/// longer tag, the first keeps its own.
#[test]
fn two_former_members_whose_ids_end_alike_get_labels_that_differ() {
    let world = World::new("rm-account-clash");
    let make = |id: &str| {
        let account = Account {
            id: AccountId::parse(id).unwrap(),
            display_name: DisplayName::new("Somebody").unwrap().into(),
            local: None,
            created_at: 1,
            disabled: false,
        };
        world.store.add_account(&account).unwrap();
        account.id
    };
    let first = make("019a0000-0000-7000-8000-0001deadbeef");
    let second = make("019a0000-0000-7000-8000-0002deadbeef");
    let accept = inklkunn_store::access::Role::Maintainer;
    world
        .store
        .delete_account(&first, 5, accept, &inklkunn_store::Readers::new())
        .unwrap();
    world
        .store
        .delete_account(&second, 6, accept, &inklkunn_store::Readers::new())
        .unwrap();
    let label = |id: &AccountId| {
        world
            .store
            .account(id)
            .unwrap()
            .unwrap()
            .display_name
            .former_member_tag()
            .unwrap()
            .to_owned()
    };
    assert_eq!(label(&first), "deadbeef");
    assert_eq!(label(&second), "2deadbeef");
    assert_ne!(label(&first), label(&second));
}

/// A rebuilt change's time is its original's, never the run's (RFC 013; RM-T2): a time is read from the end of the
/// acceptance or of the system act that sealed the block, and from when the block was first seen. Each moves to the new id
/// with the time it had.
#[test]
fn a_rebuilt_block_keeps_the_time_it_had() {
    let world = World::new("rm-times");
    world.record("act-1");
    let conn = world.raw();
    let time_of = |sql: &str, block: String| -> i64 {
        conn.query_row(sql, rusqlite::params![block], |r| r.get(0))
            .unwrap_or_else(|e| panic!("{sql}: {e}"))
    };
    let times = [
        (4, "SELECT at FROM acceptance_results WHERE block_id = ?1"),
        (8, "SELECT at FROM system_act_ends WHERE block_id = ?1"),
        (10, "SELECT seen_at FROM block_seen WHERE block_id = ?1"),
    ];
    let before: Vec<i64> = times.iter().map(|(n, sql)| time_of(sql, old(*n))).collect();
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"))
        .unwrap();
    let after: Vec<i64> = times.iter().map(|(n, sql)| time_of(sql, new(*n))).collect();
    assert_eq!(after, before);
}

/// A second removal does not move the date of a change that already had no effect (RM-F3): each block is dated by the
/// earliest removal that left it nothing to do, however many have composed the map since.
#[test]
fn a_change_with_no_effect_is_dated_by_the_first_removal_that_left_it_so() {
    let world = World::new("rm-no-effect");
    let newer = |n: u64| format!("{:064x}", 0x2000 + n);
    let blocks = |f: &dyn Fn(u64) -> String| (1..=18).map(f).collect::<Vec<_>>();
    // The first removal (at 6) leaves block 3 with nothing to do.
    world.record_flagged("act-1", blocks(&old), &[old(3)]);
    world.store.record_rebuild_phase("act-1", 1, 5).unwrap();
    world.store.record_rebuild_phase("act-1", 2, 5).unwrap();
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"))
        .unwrap();
    world.store.record_rebuild_phase("act-1", 4, 7).unwrap();
    world.clean_up("act-1", 7);
    world
        .store
        .end_rebuild("act-1", RebuildEnd::Finished, 7)
        .unwrap();
    let ask = |wiki: &WikiId, ids: &[String]| world.store.no_effect_since(wiki, ids).unwrap();
    let now = |f: &dyn Fn(u64) -> String| blocks(f);
    let found = ask(&world.wiki, &now(&new));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found.get(&new(3)), Some(&6));
    // The second (at 9) flags block 3 again and leaves block 5 with nothing to do.
    world.record_flagged("act-2", blocks(&new), &[new(3), new(5)]);
    world.store.record_rebuild_phase("act-2", 1, 8).unwrap();
    world.store.record_rebuild_phase("act-2", 2, 8).unwrap();
    let mut second = world.rewrite_of("act-2");
    second.blocks = (1..=18).map(|n| (new(n), newer(n))).collect();
    second.states = state_map(&new, &newer);
    second.at = 9;
    world.store.rewrite_for_removal(&second).unwrap();
    let found = ask(&world.wiki, &now(&newer));
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found.get(&newer(3)), Some(&6), "the first removal's date");
    assert_eq!(found.get(&newer(5)), Some(&9));
    // Ids that are not the block's id now say nothing, and another wiki has none of them.
    assert!(ask(&world.wiki, &now(&old)).is_empty());
    assert!(ask(&world.wiki, &now(&new)).is_empty());
    assert!(ask(&world.other, &now(&newer)).is_empty());
}

/// **The hides a removal removed are recorded with it** (RFC 013 D-8): a tombstone says *removed* and when, from this record, and only
/// for the wiki and the acts the removal named.
#[test]
fn the_hides_a_removal_removed_are_read_back_with_the_removals_time_and_only_those() {
    let world = World::new("rm-removed-hides");
    // A store that never had a removal answers as for none.
    assert!(world.store.removed_hides(&world.wiki).unwrap().is_empty());
    world.record("act-1");
    assert!(
        world.store.removed_hides(&world.wiki).unwrap().is_empty(),
        "an act that has not rewritten removed nothing"
    );
    // The act of the page revision's hide (seeded as `uuid(21 + 10)` of the wiki `a`) and that of the comment's.
    let uuid = |n: u64| format!("00000000-0000-0000-0000-{:012x}", n + u64::from(b'a') * 100);
    let mut rewrite = world.rewrite_of("act-1");
    rewrite.hides = vec![uuid(31)];
    rewrite.at = 8;
    world.store.rewrite_for_removal(&rewrite).unwrap();
    let removed = world.store.removed_hides(&world.wiki).unwrap();
    assert_eq!(removed.len(), 1, "{removed:?}");
    assert_eq!(removed.get(&uuid(31)), Some(&8));
    // The hide of the comment, which the removal did not name, is not removed; nor is anything of another wiki.
    assert_eq!(removed.get(&uuid(32)), None);
    assert!(world.store.removed_hides(&world.other).unwrap().is_empty());
    // The record is append-only, like the map beside it.
    let conn = world.raw();
    for sql in [
        "UPDATE removed_hides SET hide_act = 'x'",
        "DELETE FROM removed_hides",
    ] {
        let e = conn.execute(sql, []).unwrap_err();
        assert!(e.to_string().contains("append-only"), "{sql}: {e}");
    }
}

/// A message the rebuild sealed takes the place of the stored copy of the one the old block was sealed with, with its
/// digest, in an intent and in a system act (RM-F5); an act that sealed nothing keeps its text.
#[test]
fn the_message_a_block_is_rebuilt_with_replaces_the_stored_copy_and_its_digest() {
    let world = World::new("rm-messages");
    world.record("act-1");
    let conn = world.raw();
    let stored = |sql: &str| -> (String, String) {
        conn.query_row(sql, [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
    };
    let (before, _) = stored("SELECT message, message_digest FROM intents");
    assert!(before.contains("secret"), "{before}");
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"))
        .unwrap();
    // Block 4 is the acceptance's, block 8 the system act's; the messages are those of the act's blocks 3 and 7 (by number).
    for (sql, block) in [
        ("SELECT message, message_digest FROM intents", 4),
        ("SELECT message, message_digest FROM system_acts", 8),
    ] {
        let (message, digest) = stored(sql);
        assert_eq!(
            message,
            format!("the rebuilt message of block {}", block - 1)
        );
        assert_eq!(digest, inklkunn_store::message_digest(&message), "{sql}");
    }
    let listed = world.store.redacted_rows("act-1").unwrap();
    for table in ["intents", "system_acts"] {
        assert!(
            listed.iter().any(|(t, _)| t == table),
            "{table}: {listed:?}"
        );
    }
    // A rebuild that carries no message for a block is not recorded.
    let act = RebuildAct {
        id: "act-empty".to_owned(),
        wiki: world.wiki.clone(),
        plan_digest: DIGEST.to_owned(),
        repo_name: "r".to_owned(),
        keys_name: "k".to_owned(),
        created_at: 1,
        blocks: vec![RebuildBlock {
            old_block: old(1),
            states: states_at(&old(1)),
            message: String::new(),
            change_digest: DIGEST.to_owned(),
            no_effect: false,
        }],
    };
    // (In a world of its own: an open removal beside it would refuse it for another reason.)
    let fresh = World::new("rm-empty-message");
    let refused = fresh.store.record_rebuild(&RebuildAct {
        wiki: fresh.wiki.clone(),
        ..act
    });
    assert!(
        matches!(&refused, Err(StoreError::Backend(why)) if why.contains("no message to seal it with")),
        "{refused:?}"
    );
}

/// The store holds the whole order of the phases (RM-F6), and the rewrite is refused where reads were not paused.
#[test]
fn the_phases_are_recorded_in_order_and_the_rewrite_needs_the_pause_of_reads() {
    let world = World::new("rm-order");
    world.record_unpaused("act-1", (1..=18).map(old).collect());
    let conn = world.raw();
    let (cells, objects) = (rows(&conn), schema(&conn));
    let phase = |n: u8| world.store.record_rebuild_phase("act-1", n, 7);
    // Nothing before phase 1, and nothing out of order.
    for n in [2, 4, 5, 6, 0] {
        assert_eq!(phase(n), Err(StoreError::StateChanged), "phase {n}");
    }
    // The rewrite without the pause: nothing is changed, and it says why.
    assert_eq!(
        world.store.rewrite_for_removal(&world.rewrite_of("act-1")),
        Err(StoreError::StateChanged)
    );
    assert_eq!(rows(&conn), cells);
    assert_eq!(schema(&conn), objects);
    phase(1).unwrap();
    assert_eq!(
        world.store.rewrite_for_removal(&world.rewrite_of("act-1")),
        Err(StoreError::StateChanged),
        "reads are paused in phase 2, not before"
    );
    assert_eq!(phase(4), Err(StoreError::StateChanged));
    phase(2).unwrap();
    assert_eq!(phase(2), Err(StoreError::AlreadyRecorded));
    assert_eq!(phase(4), Err(StoreError::StateChanged), "4 follows 3");
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"))
        .unwrap();
    assert_eq!(phase(5), Err(StoreError::StateChanged), "5 follows 4");
    // It is finished after its last phase, and not before.
    assert_eq!(
        world.store.end_rebuild("act-1", RebuildEnd::Finished, 8),
        Err(StoreError::StateChanged)
    );
    phase(4).unwrap();
    assert_eq!(
        world.store.end_rebuild("act-1", RebuildEnd::Finished, 8),
        Err(StoreError::StateChanged)
    );
    assert_eq!(
        phase(5),
        Err(StoreError::StateChanged),
        "5 is the clean-up's own"
    );
    world.clean_up("act-1", 8);
    world
        .store
        .end_rebuild("act-1", RebuildEnd::Finished, 8)
        .unwrap();
    // An ended act takes no more.
    world.record_unpaused("act-2", (1..=2).map(old).collect());
    world.store.record_rebuild_phase("act-2", 1, 9).unwrap();
    world
        .store
        .end_rebuild("act-2", RebuildEnd::Abandoned, 9)
        .unwrap();
    assert_eq!(
        world.store.record_rebuild_phase("act-2", 2, 9),
        Err(StoreError::StateChanged)
    );
}

/// What the act did not give a new id is refused, in a column of each kind, and the state ids the act does not record too
/// (RM-F4, RM-F8): nothing is left behind, and a refusal changes nothing.
#[test]
fn an_id_the_act_does_not_move_is_refused_and_the_states_are_the_acts_own() {
    let refused_with = |tag: &str, plant: &dyn Fn(&World, &Connection), why: &str| {
        let world = World::new(tag);
        world.record("act-1");
        let conn = world.raw_planting();
        plant(&world, &conn);
        let (cells, objects) = (rows(&conn), schema(&conn));
        let e = world.store.rewrite_for_removal(&world.rewrite_of("act-1"));
        assert!(matches!(e, Err(StoreError::Backend(_))), "{why}: {e:?}");
        assert_eq!(rows(&conn), cells, "{why}: the store changed");
        assert_eq!(schema(&conn), objects, "{why}: the triggers changed");
    };
    // A block of this wiki the act does not have: seen, and hidden as a page revision.
    refused_with(
        "rm-left-seen",
        &|world, conn| {
            insert(
                conn,
                "block_seen",
                &[
                    ("wiki_id", text(world.wiki.as_str())),
                    ("block_id", text(&old(60))),
                    ("seen_at", num(1)),
                ],
            );
        },
        "a block seen that is not the act's",
    );
    refused_with(
        "rm-left-hide",
        &|world, conn| {
            insert(
                conn,
                "tombstones",
                &[
                    ("id", text("00000000-0000-0000-0000-00000000ff01")),
                    ("seq", num(900)),
                    ("wiki_id", text(world.wiki.as_str())),
                    ("at", num(1)),
                    ("act_id", text("00000000-0000-0000-0000-00000000ff02")),
                    ("event", text("hide")),
                    ("item_kind", text("page-revision")),
                    ("item_id", text(&old(60))),
                    ("hides_content", num(1)),
                    ("hides_summary", num(0)),
                    ("hides_author", num(0)),
                    ("reason_category", text("personal-data")),
                    ("actor", text(world.reviewer.as_str())),
                    ("actor_rung", text("maintainer")),
                ],
            );
        },
        "a hide on a page revision whose block the act does not have",
    );
    // A draft whose base is of no block the act has, and one whose state it does not have.
    for (tag, base, state) in [
        ("rm-left-base", old(60), state_of(&old(1))),
        ("rm-left-state", old(1), state_of(&old(60))),
    ] {
        refused_with(
            tag,
            &|world, conn| {
                let mut stray = revision(&base, "text");
                stray.base.state_id = state.clone();
                insert(
                    conn,
                    "proposals",
                    &[
                        ("id", text("proposal-stray")),
                        ("seq", num(99)),
                        ("wiki_id", text(world.wiki.as_str())),
                        ("view", text("heads/main")),
                        ("state", text("draft")),
                        ("author", text(world.author.as_str())),
                        ("summary", text("s")),
                        ("sources", text("[]")),
                        ("created_at", num(1)),
                        ("updated_at", num(1)),
                    ],
                );
                insert(
                    conn,
                    "proposal_drafts",
                    &[
                        ("proposal_id", text("proposal-stray")),
                        ("content", text(&serde_json::to_string(&stray).unwrap())),
                    ],
                );
            },
            "a draft's base that is not of the act's history",
        );
    }
    // The states are exactly the act's.
    let world = World::new("rm-states");
    world.record("act-1");
    let conn = world.raw();
    let (cells, objects) = (rows(&conn), schema(&conn));
    let mut short = world.rewrite_of("act-1");
    short.states.pop();
    let mut extra = world.rewrite_of("act-1");
    extra.states.push((state_of(&old(40)), state_of(&new(40))));
    let mut wrong = world.rewrite_of("act-1");
    wrong.states = wrong
        .states
        .into_iter()
        .map(|(old, new)| (old, new.replace('5', "6")))
        .collect();
    wrong.states.push((state_of(&old(41)), state_of(&old(1))));
    for (rewrite, why) in [
        (short, "a state the act records is left out"),
        (extra, "a state the act does not record"),
        (wrong, "a new state that is an old one"),
    ] {
        let e = world.store.rewrite_for_removal(&rewrite);
        assert!(matches!(e, Err(StoreError::Backend(_))), "{why}: {e:?}");
        assert_eq!(rows(&conn), cells, "{why}");
        assert_eq!(schema(&conn), objects, "{why}");
    }
}

/// **A measurement, not a test** (RM-F9; run with `--ignored --nocapture`): how long the removal's transaction holds the store's
/// write lock on a store with several wikis and a realistic search index, and what each step of the clean-up costs of it.
/// Every other wiki's write waits for that time, and fails after five seconds.
#[test]
#[ignore = "a measurement: cargo test -p inklkunn-store --test removal measure_the_write_lock -- --ignored --nocapture"]
fn measure_the_write_lock_a_removal_holds() {
    use std::time::Instant;
    let (wikis, docs, words) = (5_usize, 2_000_usize, 300_usize);
    let dir = temp("rm-measure");
    let db = dir.0.join("store.sqlite");
    let store = SqliteStore::open(&db).unwrap();
    let ids: Vec<WikiId> = (0..wikis)
        .map(|n| wiki(&store, &format!("measured-{n}")).id)
        .collect();
    let target = ids.first().unwrap().clone();
    let author = account(&store);
    let conn = Connection::open(&db).unwrap();
    conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")
        .unwrap();
    // A vocabulary of 5,000 words, and documents of 300 of them (about 2 KB), the same for every wiki: what the trigram index
    // makes of it is the cost.
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let vocabulary: Vec<String> = (0..5_000)
        .map(|_| {
            (0..4 + next() % 7)
                .map(|_| char::from(b'a' + u8::try_from(next() % 26).unwrap()))
                .collect()
        })
        .collect();
    let start = Instant::now();
    conn.execute_batch("BEGIN").unwrap();
    for wiki in &ids {
        for d in 0..docs {
            let body: String = (0..words)
                .map(|_| {
                    vocabulary
                        .get(usize::try_from(next() % 5_000).unwrap())
                        .unwrap()
                        .as_str()
                })
                .collect::<Vec<_>>()
                .join(" ");
            conn.execute(
                "INSERT INTO search_docs (wiki_id, tip, path, kind, text) VALUES (?1, ?2, ?3, 'body', ?4)",
                rusqlite::params![wiki.as_str(), old(1), format!("pages/P{d}.md"), body],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO search_fts (rowid, folded) VALUES (?1, ?2)",
                rusqlite::params![conn.last_insert_rowid(), body],
            )
            .unwrap();
        }
    }
    // One document of the target wiki carries a marker no other has.
    let marker = "zqxplantedmarkerwords";
    conn.execute(
        "INSERT INTO search_docs (wiki_id, tip, path, kind, text) VALUES (?1, ?2, 'pages/Marked.md', 'body', ?3)",
        rusqlite::params![target.as_str(), old(1), marker],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO search_fts (rowid, folded) VALUES (?1, ?2)",
        rusqlite::params![conn.last_insert_rowid(), marker],
    )
    .unwrap();
    conn.execute_batch("COMMIT").unwrap();
    let size = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
        .unwrap();
    println!(
        "built {wikis} wikis x {docs} documents x {words} words in {:?}; the file is {} MB",
        start.elapsed(),
        size(&db) / 1_000_000
    );
    // The steps on a copy, one at a time.
    let copy = dir.0.join("copy.sqlite");
    std::fs::copy(&db, &copy).unwrap();
    // FTS5's own `secure-delete` setting, as RM-T1 first made the run: it removes each token from its segment as the row goes.
    let with_setting = dir.0.join("with-setting.sqlite");
    std::fs::copy(&db, &with_setting).unwrap();
    let w = Connection::open(&with_setting).unwrap();
    w.execute_batch("PRAGMA secure_delete = ON;").unwrap();
    let t = Instant::now();
    w.execute(
        "INSERT INTO search_fts (search_fts, rank) VALUES ('secure-delete', 1)",
        [],
    )
    .unwrap();
    println!("FTS5 secure-delete setting: {:?}", t.elapsed());
    let one_wiki =
        "DELETE FROM search_fts WHERE rowid IN (SELECT id FROM search_docs WHERE wiki_id = ?1)";
    let t = Instant::now();
    w.execute(one_wiki, rusqlite::params![target.as_str()])
        .unwrap();
    println!(
        "  with that setting, deleting the wiki's index rows: {:?}",
        t.elapsed()
    );
    // Without it: SQLite's `secure_delete` zeroes what is freed, and one `optimize` merges the segments into one, which
    // drops what was deleted. (This marker check is of the documents' own rows; the index's segments are checked with
    // their trigrams in `the_merge_takes_the_removed_titles_out_of_the_indexs_segments`, RM-G2.)
    let c = Connection::open(&copy).unwrap();
    c.execute_batch("PRAGMA secure_delete = ON;").unwrap();
    let t = Instant::now();
    c.execute(one_wiki, rusqlite::params![target.as_str()])
        .unwrap();
    println!(
        "without it, deleting the wiki's index rows: {:?}",
        t.elapsed()
    );
    // The documents' own rows go too, as `drop_wiki` does: the text is in them as well.
    c.execute(
        "DELETE FROM search_docs WHERE wiki_id = ?1",
        rusqlite::params![target.as_str()],
    )
    .unwrap();
    c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
    println!(
        "  the marker is in the file after the delete and a checkpoint: {}",
        holds(&copy, marker)
    );
    let t = Instant::now();
    c.execute(
        "INSERT INTO search_fts (search_fts) VALUES ('optimize')",
        [],
    )
    .unwrap();
    println!("  FTS5 optimize: {:?}", t.elapsed());
    let t = Instant::now();
    c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
    println!("  checkpoint: {:?}", t.elapsed());
    println!(
        "  the marker is in the file after the merge and a checkpoint: {}",
        holds(&copy, marker)
    );
    let version: String = c
        .query_row(
            "SELECT v FROM search_fts_config WHERE k = 'version'",
            [],
            |r| r.get(0),
        )
        .unwrap_or_else(|e| format!("({e})"));
    println!("search_fts_config version without the setting: {version}");
    let version: String = w
        .query_row(
            "SELECT v FROM search_fts_config WHERE k = 'version'",
            [],
            |r| r.get(0),
        )
        .unwrap_or_else(|e| format!("({e})"));
    println!("search_fts_config version with the setting: {version}");
    // The whole transaction, on the store itself.
    let act = RebuildAct {
        id: "act-measure".to_owned(),
        wiki: target.clone(),
        plan_digest: DIGEST.to_owned(),
        repo_name: "r".to_owned(),
        keys_name: "k".to_owned(),
        created_at: 1,
        blocks: vec![RebuildBlock {
            old_block: old(1),
            states: states_at(&old(1)),
            message: "m".to_owned(),
            change_digest: DIGEST.to_owned(),
            no_effect: false,
        }],
    };
    store.record_rebuild(&act).unwrap();
    store.record_rebuild_phase("act-measure", 1, 1).unwrap();
    store.record_rebuild_phase("act-measure", 2, 1).unwrap();
    let rewrite = Rewrite {
        wiki: target,
        act: "act-measure".to_owned(),
        plan_digest: DIGEST.to_owned(),
        blocks: vec![(old(1), new(1))],
        states: vec![
            (state_of(&old(1)), state_of(&new(1))),
            (side_state_of(&old(1)), side_state_of(&new(1))),
        ],
        redactions: Vec::new(),
        contents: Vec::new(),
        was: Vec::new(),
        hides: Vec::new(),
        unlinks: Vec::new(),
        at: 2,
    };
    let _ = author;
    let t = Instant::now();
    store.rewrite_for_removal(&rewrite).unwrap();
    println!("the whole rewrite, write lock held: {:?}", t.elapsed());
}

/// **A measurement, not a test** (RM-H9; run with `--ignored --nocapture`): how long phase 3's transaction holds the store's write lock
/// for a wiki of `INKLKUNN_MEASURE_CHANGES` changes (default 3,000, the wiki RM-T0 measured a rebuild of) in two views, beside four other
/// wikis of the same size. The store holds, for each change of the removed wiki: its act's record (a message of 300 bytes, two states),
/// a row in `block_seen`, two in `write_blocks`, one in `path_writes`, a derived page (3 KB) and a search document of 2 KB with its
/// index entry. The rows other tables hold for a change (acceptances, intents and the rest) are counted in the plan's digest and are a
/// small share of these. No prikk is called in the transaction (RM-H9): this is all there is of the time.
#[test]
#[ignore = "a measurement: cargo test -p inklkunn-store --test removal measure_phase_three -- --ignored --nocapture"]
fn measure_phase_three_the_write_lock_on_a_wiki_of_three_thousand_changes() {
    use std::time::Instant;
    let changes: u64 = std::env::var("INKLKUNN_MEASURE_CHANGES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3_000);
    let dir = temp("rm-measure-3");
    let db = dir.0.join("store.sqlite");
    let store = SqliteStore::open(&db).unwrap();
    let ids: Vec<WikiId> = (0..5)
        .map(|n| wiki(&store, &format!("measured-{n}")).id)
        .collect();
    let target = ids.first().unwrap().clone();
    let conn = Connection::open(&db).unwrap();
    conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")
        .unwrap();
    let body = "word ".repeat(400);
    let html = "<p>x</p>".repeat(400);
    let start = Instant::now();
    conn.execute_batch("BEGIN").unwrap();
    for wiki in &ids {
        for n in 1..=changes {
            let block = old(n);
            let tip = old(changes);
            conn.execute(
                "INSERT INTO block_seen (wiki_id, block_id, seen_at) VALUES (?1, ?2, 1)",
                rusqlite::params![wiki.as_str(), block],
            )
            .unwrap();
            for view in ["heads/main", "heads/side"] {
                conn.execute(
                    "INSERT INTO write_blocks (wiki_id, view, number, block_id) VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![wiki.as_str(), view, i64::try_from(n).unwrap(), block],
                )
                .unwrap();
            }
            conn.execute(
                "INSERT INTO path_writes (wiki_id, view, path, number, kind) VALUES (?1, 'heads/main', ?2, ?3, 'wrote')",
                rusqlite::params![wiki.as_str(), format!("pages/P{n}.md"), i64::try_from(n).unwrap()],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO derived_pages (wiki_id, tip, path, lang, presentation, html, meta, links, toc, computed_at) VALUES (?1, ?2, ?3, 'en', 'p', ?4, '{}', '[]', '[]', 1)",
                rusqlite::params![wiki.as_str(), tip, format!("pages/P{n}.md"), html],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO search_docs (wiki_id, tip, path, kind, text) VALUES (?1, ?2, ?3, 'body', ?4)",
                rusqlite::params![wiki.as_str(), tip, format!("pages/P{n}.md"), body],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO search_fts (rowid, folded) VALUES (?1, ?2)",
                rusqlite::params![conn.last_insert_rowid(), body],
            )
            .unwrap();
        }
    }
    conn.execute_batch("COMMIT").unwrap();
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
        .unwrap();
    println!(
        "built 5 wikis x {changes} changes in {:?}; the file is {} MB",
        start.elapsed(),
        std::fs::metadata(&db).map_or(0, |m| m.len()) / 1_000_000
    );
    let act = RebuildAct {
        id: "act-measure-3".to_owned(),
        wiki: target.clone(),
        plan_digest: DIGEST.to_owned(),
        repo_name: "r".to_owned(),
        keys_name: "k".to_owned(),
        created_at: 1,
        blocks: (1..=changes)
            .map(|n| RebuildBlock {
                old_block: old(n),
                states: states_at(&old(n)),
                message: "m".repeat(300),
                change_digest: DIGEST.to_owned(),
                no_effect: false,
            })
            .collect(),
    };
    store.record_rebuild(&act).unwrap();
    store.record_rebuild_phase("act-measure-3", 1, 1).unwrap();
    store.record_rebuild_phase("act-measure-3", 2, 1).unwrap();
    let rewrite = Rewrite {
        wiki: target,
        act: "act-measure-3".to_owned(),
        plan_digest: DIGEST.to_owned(),
        blocks: (1..=changes).map(|n| (old(n), new(n))).collect(),
        states: (1..=changes)
            .flat_map(|n| {
                [
                    (state_of(&old(n)), state_of(&new(n))),
                    (side_state_of(&old(n)), side_state_of(&new(n))),
                ]
            })
            .collect(),
        redactions: Vec::new(),
        contents: Vec::new(),
        was: Vec::new(),
        hides: Vec::new(),
        unlinks: Vec::new(),
        at: 2,
    };
    let t = Instant::now();
    let changed = store.rewrite_for_removal(&rewrite).unwrap();
    println!(
        "phase 3, the whole rewrite of {changes} changes ({changed} rows changed), write lock held: {:?}",
        t.elapsed()
    );
}

/// **A measurement, not a test** (RM-T4 phase 5, handoff RM-G2: "on a store ten times RM-F9's"): the clean-up after a removal on a
/// store of `INKLKUNN_MEASURE_WIKIS` wikis (default 50, ten times RM-F9's five) of 2,000 pages of 300 words, with the real
/// `clean_up_after_removal`: how long the merge and the checkpoint take, and what the merge costs **in short steps** on a copy
/// (FTS5's `merge` command, `usermerge` 2): the longest step (the longest the write lock is held at once), the steps, the
/// segments left. Run with `TMPDIR` on a disk, not a RAM-backed directory: the store is over a gigabyte.
#[test]
#[ignore = "a measurement: TMPDIR=<disk dir> cargo test -p inklkunn-store --test removal measure_phase_five -- --ignored --nocapture"]
fn measure_phase_five_on_a_larger_store() {
    use std::time::Instant;
    let wikis: usize = std::env::var("INKLKUNN_MEASURE_WIKIS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(50);
    let (docs, words) = (2_000_usize, 300_usize);
    let dir = temp("rm-measure-five");
    let db = dir.0.join("store.sqlite");
    let store = SqliteStore::open(&db).unwrap();
    let ids: Vec<WikiId> = (0..wikis)
        .map(|n| wiki(&store, &format!("measured-{n}")).id)
        .collect();
    let target = ids.first().unwrap().clone();
    let conn = Connection::open(&db).unwrap();
    conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")
        .unwrap();
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let vocabulary: Vec<String> = (0..5_000)
        .map(|_| {
            (0..4 + next() % 7)
                .map(|_| char::from(b'a' + u8::try_from(next() % 26).unwrap()))
                .collect()
        })
        .collect();
    let start = Instant::now();
    conn.execute_batch("BEGIN").unwrap();
    for wiki in &ids {
        for d in 0..docs {
            let body: String = (0..words)
                .map(|_| {
                    vocabulary
                        .get(usize::try_from(next() % 5_000).unwrap())
                        .unwrap()
                        .as_str()
                })
                .collect::<Vec<_>>()
                .join(" ");
            conn.execute(
                "INSERT INTO search_docs (wiki_id, tip, path, kind, text) VALUES (?1, ?2, ?3, 'body', ?4)",
                rusqlite::params![wiki.as_str(), old(1), format!("pages/P{d}.md"), body],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO search_fts (rowid, folded) VALUES (?1, ?2)",
                rusqlite::params![conn.last_insert_rowid(), body],
            )
            .unwrap();
        }
    }
    conn.execute_batch("COMMIT").unwrap();
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
        .unwrap();
    let size = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
    println!(
        "built {wikis} wikis x {docs} documents x {words} words in {:?}; the file is {} MB",
        start.elapsed(),
        size(&db) / 1_000_000
    );
    let segments = |c: &Connection| -> i64 {
        c.query_row(
            "SELECT COUNT(DISTINCT segid) FROM search_fts_idx",
            [],
            |r| r.get(0),
        )
        .unwrap()
    };
    println!("segments before: {}", segments(&conn));
    // The same store, merged in short steps, on a copy (before the removal's own rows go: the merge's cost is of the index).
    let copy = dir.0.join("copy.sqlite");
    std::fs::copy(&db, &copy).unwrap();
    // The removal itself, then the real phase 5.
    let act = RebuildAct {
        id: "act-measure".to_owned(),
        wiki: target.clone(),
        plan_digest: DIGEST.to_owned(),
        repo_name: "r".to_owned(),
        keys_name: "k".to_owned(),
        created_at: 1,
        blocks: vec![RebuildBlock {
            old_block: old(1),
            states: states_at(&old(1)),
            message: "m".to_owned(),
            change_digest: DIGEST.to_owned(),
            no_effect: false,
        }],
    };
    store.record_rebuild(&act).unwrap();
    store.record_rebuild_phase("act-measure", 1, 1).unwrap();
    store.record_rebuild_phase("act-measure", 2, 1).unwrap();
    let rewrite = Rewrite {
        wiki: target.clone(),
        act: "act-measure".to_owned(),
        plan_digest: DIGEST.to_owned(),
        blocks: vec![(old(1), new(1))],
        states: vec![
            (state_of(&old(1)), state_of(&new(1))),
            (side_state_of(&old(1)), side_state_of(&new(1))),
        ],
        redactions: Vec::new(),
        contents: Vec::new(),
        was: Vec::new(),
        hides: Vec::new(),
        unlinks: Vec::new(),
        at: 2,
    };
    let t = Instant::now();
    store.rewrite_for_removal(&rewrite).unwrap();
    println!("the rewrite, write lock held: {:?}", t.elapsed());
    store.record_rebuild_phase("act-measure", 4, 3).unwrap();
    let t = Instant::now();
    let clean = store
        .clean_up_after_removal("act-measure", Duration::from_secs(5), 4)
        .unwrap();
    println!(
        "phase 5 as built (the checkpoint only; the merge is `compact`'s): the checkpoint {:?} ms (done {}), {:?} in all",
        clean.checkpoint_millis,
        clean.done,
        t.elapsed()
    );
    println!("segments after: {}", segments(&conn));
    // The merge in short steps, on the copy: the longest the write lock is held at once.
    let c = Connection::open(&copy).unwrap();
    c.execute_batch("PRAGMA secure_delete = ON; PRAGMA journal_mode=WAL;")
        .unwrap();
    c.execute(
        "DELETE FROM search_fts WHERE rowid IN (SELECT id FROM search_docs WHERE wiki_id = ?1)",
        rusqlite::params![target.as_str()],
    )
    .unwrap();
    c.execute(
        "DELETE FROM search_docs WHERE wiki_id = ?1",
        rusqlite::params![target.as_str()],
    )
    .unwrap();
    c.execute(
        "INSERT INTO search_fts (search_fts, rank) VALUES ('usermerge', 2)",
        [],
    )
    .unwrap();
    for pages in [16_i64, 64, 256] {
        let steps_db = dir.0.join(format!("steps-{pages}.sqlite"));
        c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
        std::fs::copy(&copy, &steps_db).unwrap();
        let s = Connection::open(&steps_db).unwrap();
        s.execute_batch("PRAGMA journal_mode=WAL;").unwrap();
        let (mut steps, mut longest, mut total) = (0_u32, Duration::ZERO, Duration::ZERO);
        loop {
            let before = s.total_changes();
            let t = Instant::now();
            s.execute(
                "INSERT INTO search_fts (search_fts, rank) VALUES ('merge', ?1)",
                rusqlite::params![pages],
            )
            .unwrap();
            let took = t.elapsed();
            steps += 1;
            total += took;
            longest = longest.max(took);
            if s.total_changes() - before < 2 || steps > 200_000 {
                break;
            }
        }
        println!(
            "merge in steps of {pages} pages: {steps} steps, the longest {longest:?}, {total:?} in all, {} segment(s) left",
            segments(&s)
        );
    }
}

/// The digest the store recomputes for a replaced message is the one the acceptance ledger checks (RM-F5): SHA-256 of the
/// bytes, in lower-case hex, with one definition in the store.
#[test]
fn the_message_digest_is_sha256_in_lower_hex() {
    assert_eq!(
        inklkunn_store::message_digest("abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        inklkunn_store::message_digest(""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

/// **Phase 5 is the checkpoint, and the store's** (RM-H10): it is run and recorded with its time, and an act is finished only after
/// it; a checkpoint that readers hold back leaves the act unfinished and is tried again. **The merge of the search index is not
/// part of it** (it holds the write lock for as long as the whole store's index is long): it is `compact`'s.
#[test]
fn phase_five_is_the_checkpoint_and_finished_needs_it_and_makes_the_store_due_for_compaction() {
    let world = World::new("rm-cleanup");
    world.record("act-1");
    let wait = Duration::ZERO;
    // Not before the rewrite's phase 4.
    assert_eq!(
        world.store.clean_up_after_removal("act-1", wait, 6),
        Err(StoreError::StateChanged)
    );
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"))
        .unwrap();
    assert_eq!(
        world.store.clean_up_after_removal("act-1", wait, 6),
        Err(StoreError::StateChanged),
        "phase 4 first"
    );
    world.store.record_rebuild_phase("act-1", 4, 6).unwrap();
    // A reader that began before the checkpoint holds the log: the checkpoint cannot finish, and the act cannot end.
    let reader = world.raw();
    reader
        .execute_batch("BEGIN; SELECT COUNT(*) FROM wikis;")
        .unwrap();
    let held = world
        .store
        .clean_up_after_removal("act-1", wait, 7)
        .unwrap();
    assert_eq!(held.checkpoint_millis, None);
    assert!(!held.done);
    assert_eq!(
        world.store.end_rebuild("act-1", RebuildEnd::Finished, 8),
        Err(StoreError::StateChanged),
        "finished needs the clean-up"
    );
    // **Due is the rewrite's** (RM-I8): the store was rewritten at phase 3, the act is not finished, and a compaction is due all the
    // same (an act that is stuck after its rewrite is not silent), by the phase row's own sequence.
    assert_eq!(
        world.store.compaction_due().unwrap(),
        Some((6, DueBy::Removal("act-1".to_owned()))),
        "due from the rewrite, finished or not"
    );
    // The reader lets go: the checkpoint is run and phase 5 is recorded.
    reader.execute_batch("COMMIT").unwrap();
    let done = world
        .store
        .clean_up_after_removal("act-1", Duration::from_secs(10), 9)
        .unwrap();
    assert!(done.done, "{done:?}");
    let conn = world.raw();
    let steps: Vec<(String, i64)> = conn
        .prepare("SELECT step, at FROM rebuild_cleanup ORDER BY step")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(steps, vec![("checkpoint".to_owned(), 9)], "no merge here");
    let again = world
        .store
        .clean_up_after_removal("act-1", Duration::from_secs(10), 10)
        .unwrap();
    assert_eq!(again, done, "asked again, nothing runs and nothing changes");
    world
        .store
        .end_rebuild("act-1", RebuildEnd::Finished, 10)
        .unwrap();
    // **The rewrite is the due record** (RM-H10, RM-I8): one row, written by the rewrite's own transaction, so a notice cannot be lost
    // with a file; the end changes nothing of it.
    assert_eq!(
        world.store.compaction_due().unwrap(),
        Some((6, DueBy::Removal("act-1".to_owned())))
    );
    // An ended act takes no clean-up.
    assert_eq!(
        world.store.clean_up_after_removal("act-1", wait, 11),
        Err(StoreError::StateChanged)
    );
}

/// **The merge is shown** (RM-G2; RM-H10): the index is a trigram index that keeps every trigram with its position, so a removed
/// title is in the index's old segments after the rewrite deleted its rows, **still after the online run's phase 5**, and not after
/// `compact` (which merges, then compacts the file, and records both).
#[test]
fn the_merge_takes_the_removed_titles_out_of_the_indexs_segments() {
    const TITLE: &str = "qzjxvwkpt";
    let world = World::new("rm-merge");
    let conn = world.raw();
    for (id, wiki, text) in [
        (1, &world.wiki, TITLE),
        (2, &world.other, "an ordinary title"),
    ] {
        conn.execute(
            "INSERT INTO search_docs (id, wiki_id, tip, path, kind, text) VALUES (?1, ?2, ?3, 'pages/T.md', 'title', ?4)",
            rusqlite::params![id, wiki.as_str(), old(900), text],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO search_fts (rowid, folded) VALUES (?1, ?2)",
            rusqlite::params![id, text],
        )
        .unwrap();
    }
    let segments_hold = |term: &str| -> bool {
        let mut statement = conn.prepare("SELECT block FROM search_fts_data").unwrap();
        let blocks: Vec<Vec<u8>> = statement
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        blocks
            .iter()
            .any(|b| b.windows(term.len()).any(|w| w == term.as_bytes()))
    };
    assert!(
        segments_hold("qzj"),
        "the title is in the index to begin with"
    );
    world.record("act-1");
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"))
        .unwrap();
    let left = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
    assert_eq!(left("SELECT COUNT(*) FROM search_docs WHERE id = 1"), 0);
    assert_eq!(
        left("SELECT COUNT(*) FROM search_docs WHERE id = 2"),
        1,
        "another wiki's document stays"
    );
    assert!(
        segments_hold("qzj"),
        "the old segments still hold the removed title's trigrams after the rewrite"
    );
    world.store.record_rebuild_phase("act-1", 4, 7).unwrap();
    world.clean_up("act-1", 8);
    assert!(
        segments_hold("qzj"),
        "**phase 5 does not merge** (RM-H10): the removed title's trigrams are still in the old segments until `compact`"
    );
    world
        .store
        .end_rebuild("act-1", RebuildEnd::Finished, 9)
        .unwrap();
    assert!(world.store.compaction_due().unwrap().is_some());
    // **A backup taken while a compaction is due carries a merged index** (RM-H10): its private copy is merged before it is sealed,
    // and the store itself is not touched.
    {
        let copy = world.db().with_extension("copy");
        std::fs::write(&copy, b"").unwrap();
        inklkunn_store::backup::snapshot(&world.db(), &copy).unwrap();
        let held_by = |path: &Path| -> bool {
            let c = Connection::open(path).unwrap();
            let blocks: Vec<Vec<u8>> = c
                .prepare("SELECT block FROM search_fts_data")
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            blocks.iter().any(|b| b.windows(3).any(|w| w == b"qzj"))
        };
        assert!(
            !held_by(&copy),
            "the copy holds no trigram of the removed title"
        );
        assert!(!holds(&copy, TITLE), "nor the title, anywhere in the file");
        assert!(
            segments_hold("qzj"),
            "the store itself was not merged by the backup"
        );
        assert!(
            !copy.with_extension("copy-wal").exists()
                && !copy.with_extension("copy-journal").exists(),
            "the copy is one file"
        );
    }
    drop(conn);
    let (db, store) = (world.db(), world);
    let path = db.clone();
    let world = store;
    drop(world.store);
    let done = inklkunn_store::compact_offline(&path, 12).unwrap();
    assert!(
        done.optimize_millis.is_some(),
        "the index was merged: {done:?}"
    );
    let conn = Connection::open(&path).unwrap();
    let segments_hold = |term: &str| -> bool {
        let mut statement = conn.prepare("SELECT block FROM search_fts_data").unwrap();
        let blocks: Vec<Vec<u8>> = statement
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        blocks
            .iter()
            .any(|b| b.windows(term.len()).any(|w| w == term.as_bytes()))
    };
    assert!(
        !segments_hold("qzj") && !segments_hold("zjx") && !segments_hold("jxv"),
        "the merge leaves none of the removed title's trigrams"
    );
    // The compaction is recorded, and ends *due*.
    let recorded: (i64, i64) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(MAX(optimize_millis), -1) FROM compactions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(recorded.0, 1);
    assert!(recorded.1 >= 0);
    assert_eq!(
        SqliteStore::open(&path).unwrap().compaction_due().unwrap(),
        None
    );
    for needle in [TITLE, "qzj"] {
        assert!(!holds(&db, needle), "{needle} in the file");
        assert!(
            !holds(&db.with_extension("sqlite-wal"), needle),
            "{needle} in the log"
        );
    }
}

/// **A draft on a child view, based on a block the views share** (RM-G3). Measured on prikk 0.67.0: `branch create` gives the
/// new view a `RefState` of its own at the block it shares with its parent (the same block's `ref_state_id` in the two logs
/// differs), so the draft's base is the pair (the child view's state, the shared block). With one state recorded for each block
/// that draft was refused and removal could never run on a wiki with a forked view. The act records the state of **each view**
/// at each block, the rewrite moves each to the state the new history gives that view at the new block, and a state
/// beside a block that is not its own is refused.
#[test]
fn a_draft_on_a_child_view_based_on_a_shared_block_moves_with_the_state_of_its_own_view() {
    let based_on = |state: String, block: &str| {
        let mut content = revision(block, "text");
        content.base.state_id = state;
        serde_json::to_string(&content).unwrap()
    };
    // The child view's state beside the shared block.
    let world = World::new("rm-child-view");
    world.record("act-1");
    let conn = world.raw_planting();
    conn.execute(
        "UPDATE proposal_drafts SET content = ?1",
        [based_on(side_state_of(&old(17)), &old(17))],
    )
    .unwrap();
    drop(conn);
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"))
        .unwrap();
    let stored: String = world
        .raw()
        .query_row("SELECT content FROM proposal_drafts", [], |r| r.get(0))
        .unwrap();
    let moved: RevisionContent = serde_json::from_str(&stored).unwrap();
    assert_eq!(moved.base.block_id, new(17));
    assert_eq!(
        moved.base.state_id,
        side_state_of(&new(17)),
        "the child view's own state, at the new block"
    );
    // A state beside a block that is not its own: refused, and nothing changes.
    let world = World::new("rm-child-mismatch");
    world.record("act-1");
    let conn = world.raw_planting();
    conn.execute(
        "UPDATE proposal_drafts SET content = ?1",
        [based_on(side_state_of(&old(2)), &old(17))],
    )
    .unwrap();
    let (cells, objects) = (rows(&conn), schema(&conn));
    let refused = world.store.rewrite_for_removal(&world.rewrite_of("act-1"));
    assert!(
        matches!(refused, Err(StoreError::Backend(_))),
        "{refused:?}"
    );
    assert_eq!(rows(&conn), cells);
    assert_eq!(schema(&conn), objects);
    // A block recorded with no state of any view is refused when it is recorded.
    let world = World::new("rm-no-state");
    let mut act = world.record_unpaused("act-0", vec![old(1)]);
    assert!(act.blocks.pop().is_some());
    act.id = "act-x".to_owned();
    act.blocks.push(RebuildBlock {
        old_block: old(1),
        states: Vec::new(),
        message: "m".to_owned(),
        change_digest: DIGEST.to_owned(),
        no_effect: false,
    });
    assert!(world.store.record_rebuild(&act).is_err());
}

/// **A digest of the removed change is no longer anywhere** (RM-G4): the acceptance's and the system act's digest of the change
/// they sealed commits to text a removal took out, so someone who suspects the text could check the guess against it. Each is
/// replaced with the digest of the change the rebuild sealed in its place, in the same transaction, and listed.
#[test]
fn the_digest_of_a_removed_change_is_replaced_with_the_rebuilt_ones_and_is_nowhere() {
    let world = World::new("rm-digests");
    world.record("act-1");
    let conn = world.raw();
    let digest = |sql: &str| -> String { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
    assert_eq!(
        digest("SELECT digest FROM acceptances"),
        old_change_digest(0)
    );
    assert_eq!(
        digest("SELECT digest FROM system_acts"),
        old_change_digest(1)
    );
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"))
        .unwrap();
    // The acceptance sealed block 4 (number 3), the system act block 8 (number 7).
    assert_eq!(
        digest("SELECT digest FROM acceptances"),
        rebuilt_change_digest(3)
    );
    assert_eq!(
        digest("SELECT digest FROM system_acts"),
        rebuilt_change_digest(7)
    );
    let listed = world.store.redacted_rows("act-1").unwrap();
    for table in ["acceptances", "system_acts"] {
        assert!(
            listed.iter().any(|(t, _)| t == table),
            "{table}: {listed:?}"
        );
    }
    // Nowhere in the store, in any cell of any table, is the old change's digest.
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    for table in tables {
        let columns: Vec<String> = conn
            .prepare(&format!("SELECT name FROM pragma_table_info('{table}')"))
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        for column in columns {
            for old in [old_change_digest(0), old_change_digest(1)] {
                let held: i64 = conn
                    .query_row(
                        &format!("SELECT COUNT(*) FROM {table} WHERE CAST({column} AS TEXT) LIKE '%' || ?1 || '%'"),
                        [&old],
                        |r| r.get(0),
                    )
                    .unwrap();
                assert_eq!(
                    held, 0,
                    "{table}.{column} holds the digest of a removed change"
                );
            }
        }
    }
}

/// What the store still let through (RM-G5): a second open removal of a wiki, and an open recovery beside one.
#[test]
fn the_store_refuses_a_removal_beside_an_open_removal_or_an_open_recovery() {
    let world = World::new("rm-open");
    let conn = world.raw();
    let all = || (1..=18).map(old).collect::<Vec<_>>();
    // An open recovery of the wiki: no removal is recorded beside it, and nothing is written.
    insert(
        &conn,
        "recovery_acts",
        &[
            ("id", text("recovery-open")),
            ("seq", num(1)),
            ("wiki_id", text(world.wiki.as_str())),
            ("plan", text("a plan naming old blocks")),
            ("created_at", num(1)),
        ],
    );
    let cells = rows(&conn);
    let refused = world
        .store
        .record_rebuild(&world.act_of("act-1", all(), &[]));
    assert!(
        matches!(&refused, Err(StoreError::Backend(why)) if why.contains("recovery that has not ended")),
        "{refused:?}"
    );
    assert_eq!(rows(&conn), cells);
    // The recovery ended: the removal is recorded. A second one beside it, while it is open, is refused.
    insert(
        &conn,
        "recovery_act_ends",
        &[
            ("act_id", text("recovery-open")),
            ("ending", text("recovered")),
            ("at", num(2)),
        ],
    );
    world.record("act-1");
    let cells = rows(&conn);
    let second = world
        .store
        .record_rebuild(&world.act_of("act-2", all(), &[]));
    assert!(
        matches!(&second, Err(StoreError::Backend(why)) if why.contains("removal that has not ended")),
        "{second:?}"
    );
    assert_eq!(rows(&conn), cells);
    // Once the first has ended, the second is recorded.
    world
        .store
        .end_rebuild("act-1", RebuildEnd::Abandoned, 4)
        .unwrap();
    world
        .store
        .record_rebuild(&world.act_of("act-2", all(), &[]))
        .unwrap();
}

/// A replacement content carries the base the stored content has (RM-G5): the base moves with the act's maps, never with
/// whatever a caller wrote, so a replacement whose base is another is refused and nothing is changed.
#[test]
fn a_replacement_content_with_another_base_is_refused() {
    let world = World::new("rm-replacement");
    world.record("act-1");
    let conn = world.raw();
    let (cells, objects) = (rows(&conn), schema(&conn));
    let mut rewrite = world.rewrite_of("act-1");
    rewrite.contents = vec![ContentRedaction {
        proposal: "proposal-a".to_owned(),
        revision: None,
        content: revision(&old(3), REMOVED_TEXT),
    }];
    let refused = world.store.rewrite_for_removal(&rewrite);
    assert!(
        matches!(&refused, Err(StoreError::Backend(why)) if why.contains("base")),
        "{refused:?}"
    );
    assert_eq!(rows(&conn), cells);
    assert_eq!(schema(&conn), objects);
    // With the stored base, it goes through.
    rewrite.contents = vec![ContentRedaction {
        proposal: "proposal-a".to_owned(),
        revision: None,
        content: revision(&old(17), REMOVED_TEXT),
    }];
    world.store.rewrite_for_removal(&rewrite).unwrap();
}

/// The composed map names only the blocks the act gave (RM-G5): a step of the wiki's map that points at a block that is neither
/// moved nor the act's own would send a lookup to a block the repository no longer has, and refuses the rewrite.
#[test]
fn a_composed_map_that_names_a_block_the_act_did_not_give_is_refused() {
    let world = World::new("rm-stale-map");
    world.record("act-1");
    let conn = world.raw();
    insert(
        &conn,
        "block_moves",
        &[
            ("wiki_id", text(world.wiki.as_str())),
            ("old_block", text(&old(70))),
            ("new_block", text(&old(71))),
            ("act_id", text("act-1")),
        ],
    );
    let (cells, objects) = (rows(&conn), schema(&conn));
    let refused = world.store.rewrite_for_removal(&world.rewrite_of("act-1"));
    assert!(
        matches!(&refused, Err(StoreError::Backend(why)) if why.contains("block_moves.new_block")),
        "{refused:?}"
    );
    assert_eq!(rows(&conn), cells);
    assert_eq!(schema(&conn), objects);
}

/// *Finished* needs phase 5 **and** both clean-up steps, each by itself (RM-F6, RM-G2): rows written by hand, which the store's own
/// path never writes, show that neither condition stands in for the other.
#[test]
fn finished_needs_phase_five_and_both_cleanup_steps_each_by_itself() {
    let step = |conn: &Connection, step: &str| {
        insert(
            conn,
            "rebuild_cleanup",
            &[
                ("act_id", text("act-1")),
                ("step", text(step)),
                ("millis", num(1)),
                ("at", num(7)),
            ],
        );
    };
    // Both steps recorded, no phase 5.
    let world = World::new("rm-finish-a");
    world.record("act-1");
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"))
        .unwrap();
    world.store.record_rebuild_phase("act-1", 4, 6).unwrap();
    let conn = world.raw();
    step(&conn, "merge");
    step(&conn, "checkpoint");
    assert_eq!(
        world.store.end_rebuild("act-1", RebuildEnd::Finished, 8),
        Err(StoreError::StateChanged),
        "both steps are no phase 5"
    );
    // Phase 5, and only one step.
    let world = World::new("rm-finish-b");
    world.record("act-1");
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"))
        .unwrap();
    world.store.record_rebuild_phase("act-1", 4, 6).unwrap();
    let conn = world.raw();
    step(&conn, "merge");
    insert(
        &conn,
        "rebuild_phases",
        &[("act_id", text("act-1")), ("phase", num(5)), ("at", num(7))],
    );
    assert_eq!(
        world.store.end_rebuild("act-1", RebuildEnd::Finished, 8),
        Err(StoreError::StateChanged),
        "a phase 5 without both steps"
    );
    step(&conn, "checkpoint");
    world
        .store
        .end_rebuild("act-1", RebuildEnd::Finished, 8)
        .unwrap();
}

/// The act records each message with the **old** id on its `Base:` line (the new ids are not known when it is recorded), and the
/// copy the store keeps, and its digest, is the message the rebuild sealed: the same with the new id.
#[test]
fn a_base_line_of_a_rebuilt_message_names_the_new_block_and_one_the_removal_does_not_move_is_refused()
 {
    let seal = |base: &str| format!("Summary\n\nProposal: p\nBase: {base}\nKind: proposal\n");
    let world = World::new("rm-base");
    let mut act = world.act_of("act-base", (1..=18).map(old).collect(), &[]);
    for block in &mut act.blocks {
        block.message = seal(&old(2));
    }
    world.store.record_rebuild(&act).unwrap();
    world.store.record_rebuild_phase("act-base", 1, 5).unwrap();
    world.store.record_rebuild_phase("act-base", 2, 5).unwrap();
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-base"))
        .unwrap();
    let conn = world.raw();
    let (message, digest): (String, String) = conn
        .query_row("SELECT message, message_digest FROM intents", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(message, seal(&new(2)));
    assert_eq!(digest, inklkunn_store::message_digest(&message));

    // A base the removal does not move: refused, and the store is as it was.
    let world = World::new("rm-base-unmoved");
    let mut act = world.act_of("act-base", (1..=18).map(old).collect(), &[]);
    for block in &mut act.blocks {
        block.message = seal(&old(99));
    }
    world.store.record_rebuild(&act).unwrap();
    world.store.record_rebuild_phase("act-base", 1, 5).unwrap();
    world.store.record_rebuild_phase("act-base", 2, 5).unwrap();
    let refused = world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-base"));
    assert!(
        matches!(&refused, Err(StoreError::Backend(why)) if why.contains("does not move")),
        "{refused:?}"
    );
}

#[test]
fn compaction_writes_the_store_again_without_its_free_pages_and_is_refused_while_another_connection_has_it()
 {
    let dir = temp("compact");
    let path = dir.0.join("store.sqlite");
    let store = SqliteStore::open(&path).unwrap();
    // Fill pages with a text, then delete it: the file keeps the free pages (and the text in them).
    {
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch("CREATE TABLE junk (id INTEGER PRIMARY KEY, t TEXT)")
            .unwrap();
        for i in 0..400 {
            conn.execute(
                "INSERT INTO junk (t) VALUES (?1)",
                [format!("REMOVED-SECRET-{i} {}", "x".repeat(900))],
            )
            .unwrap();
        }
        conn.execute_batch("DELETE FROM junk").unwrap();
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
            .unwrap();
    }
    let holds = |p: &Path| {
        let bytes = std::fs::read(p).unwrap();
        bytes.windows(14).any(|w| w == b"REMOVED-SECRET")
    };
    assert!(holds(&path), "the free pages hold the deleted text");
    // The store's own connection is open: refused, nothing done.
    assert_eq!(
        inklkunn_store::compact_offline(&path, 1),
        Err(inklkunn_store::CompactError::Held)
    );
    assert!(holds(&path));
    drop(store);
    let done = inklkunn_store::compact_offline(&path, 2).unwrap();
    assert!(done.after < done.before, "{done:?}");
    assert!(!holds(&path), "no free page holds the text any more");
    // Compaction never changes what the store says.
    let again = SqliteStore::open(&path).unwrap();
    drop(again);
}

/// **A wiki whose store was rewritten and whose act is open is listed for a backup to refuse** (RM-I8), and due is counted from the
/// rewrite by the phase row's own sequence: a compaction covers the rewrites that came before it and not one after.
#[test]
fn an_open_act_after_its_rewrite_is_listed_and_a_compaction_covers_only_the_rewrites_before_it() {
    let world = World::new("rm-open-rewritten");
    world.record("act-1");
    assert_eq!(
        inklkunn_store::backup::rewritten_and_open(&world.db()).unwrap(),
        Vec::<WikiId>::new(),
        "recorded, not rewritten"
    );
    assert_eq!(world.store.compaction_due().unwrap(), None);
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"))
        .unwrap();
    assert_eq!(
        inklkunn_store::backup::rewritten_and_open(&world.db()).unwrap(),
        vec![world.wiki.clone()],
        "rewritten and open"
    );
    assert_eq!(
        world.store.compaction_due().unwrap(),
        Some((6, DueBy::Removal("act-1".to_owned())))
    );
    // The phase rows carry their own sequence.
    let conn = world.raw();
    let seqs: Vec<(i64, i64)> = conn
        .prepare("SELECT seq, phase FROM rebuild_phases ORDER BY seq")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert!(seqs.is_sorted_by(|a, b| a.0 < b.0), "{seqs:?}");
    // A compaction (offline, over the store file) covers it; the act is still open and a backup still refuses.
    drop(conn);
    let path = world.db();
    drop(world.store);
    inklkunn_store::compact_offline(&path, 12).unwrap();
    let after = SqliteStore::open(&path).unwrap();
    assert_eq!(after.compaction_due().unwrap(), None, "covered");
    assert_eq!(
        inklkunn_store::backup::rewritten_and_open(&path).unwrap(),
        vec![world.wiki.clone()],
        "a compaction does not finish the act"
    );
}

/// **An account deletion makes the store due for compaction, whether or not any wiki was rebuilt** (R7-10): the first step clears the names
/// and frees the pages that held them, and `status`, `backup` and the outcome read one fact. The sentence names the deletion, not a
/// removal; a compaction covers it and not a deletion after it; a backup taken while it is due still holds the fact.
#[test]
fn an_account_deletion_with_no_wiki_rebuilt_makes_the_store_due_until_a_compaction_covers_it() {
    let world = World::new("rm-deletion-due");
    assert_eq!(world.store.compaction_due().unwrap(), None);
    let gone = account(&world.store);
    let step = world
        .store
        .delete_account(
            &gone,
            10,
            inklkunn_store::access::Role::Maintainer,
            &inklkunn_store::Readers::new(),
        )
        .unwrap();
    assert!(matches!(step, inklkunn_store::AccountDeleteStep::Done(_)));
    let due_by = DueBy::AccountDeletion(gone.as_str().to_owned());
    assert_eq!(
        world.store.compaction_due().unwrap(),
        Some((10, due_by.clone())),
        "due from the deletion's own row; no phase was recorded"
    );
    let phases: i64 = world
        .raw()
        .query_row("SELECT COUNT(*) FROM rebuild_phases", [], |r| r.get(0))
        .unwrap();
    assert_eq!(phases, 0, "no wiki was rebuilt");
    // A backup taken while it is due is made, and carries the fact (the copy is merged before it is sealed).
    let copy = world.dir.0.join("copy.sqlite");
    inklkunn_store::backup::snapshot(&world.db(), &copy).unwrap();
    assert_eq!(
        SqliteStore::open(&copy).unwrap().compaction_due().unwrap(),
        Some((10, due_by))
    );
    // A compaction covers it; a deletion after it is due again, by itself.
    let path = world.db();
    let wiki = world.wiki.clone();
    let dir = world.dir;
    drop(world.store);
    inklkunn_store::compact_offline(&path, 12).unwrap();
    let store = SqliteStore::open(&path).unwrap();
    assert_eq!(store.compaction_due().unwrap(), None, "covered");
    let later = account(&store);
    store
        .delete_account(
            &later,
            20,
            inklkunn_store::access::Role::Maintainer,
            &inklkunn_store::Readers::new(),
        )
        .unwrap();
    assert_eq!(
        store.compaction_due().unwrap(),
        Some((20, DueBy::AccountDeletion(later.as_str().to_owned()))),
        "the first deletion stays covered"
    );
    drop((store, dir, wiki));
}

/// **A deletion that also rebuilt a wiki is one due fact, not two** (R7-10): the earlier of the deletion and the rewrite is named, and the
/// one compaction that covers both clears both.
#[test]
fn a_deletion_and_a_rewrite_are_one_due_fact_and_one_compaction_covers_both() {
    let world = World::new("rm-deletion-and-rewrite");
    world.record("act-1");
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"))
        .unwrap();
    let (at, by) = world.store.compaction_due().unwrap().unwrap();
    assert_eq!(by, DueBy::Removal("act-1".to_owned()));
    // A deletion made before the rewrite's time is the earlier fact, and the one named.
    let gone = account(&world.store);
    world
        .store
        .delete_account(
            &gone,
            at - 1,
            inklkunn_store::access::Role::Maintainer,
            &inklkunn_store::Readers::new(),
        )
        .unwrap();
    assert_eq!(
        world.store.compaction_due().unwrap(),
        Some((at - 1, DueBy::AccountDeletion(gone.as_str().to_owned())))
    );
    let path = world.db();
    drop(world.store);
    inklkunn_store::compact_offline(&path, at + 5).unwrap();
    assert_eq!(
        SqliteStore::open(&path).unwrap().compaction_due().unwrap(),
        None,
        "one compaction covers the rewrite and the deletion"
    );
}

/// **A redaction that changes nothing is refused** (RM-J1): a cell counted as redacted and written back as it was still holds what was
/// to come out of it. Asked of the stored value, so no plan can get round it; nothing of the rewrite is kept.
#[test]
fn a_redaction_that_leaves_the_cell_as_it_was_is_refused_and_nothing_is_kept() {
    let world = World::new("rm-unchanged");
    world.record("act-1");
    let conn = world.raw();
    let summary: String = conn
        .query_row(
            "SELECT summary FROM proposals WHERE id = 'proposal-a'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let before = rows(&conn);
    // The summary, written back as it is.
    let mut rewrite = world.rewrite_of("act-1");
    rewrite.redactions = vec![Redaction {
        table: "proposals",
        column: "summary",
        key: vec!["proposal-a".to_owned()],
        value: summary,
    }];
    let refused = world.store.rewrite_for_removal(&rewrite).unwrap_err();
    assert!(
        refused.to_string().contains("already has"),
        "the refusal says why: {refused}"
    );
    // A draft's content, written back as it is.
    let (proposal, stored): (String, String) = conn
        .query_row(
            "SELECT proposal_id, content FROM proposal_drafts WHERE proposal_id IN (SELECT id FROM proposals WHERE wiki_id = ?1) LIMIT 1",
            [world.wiki.as_str()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    let mut rewrite = world.rewrite_of("act-1");
    rewrite.contents = vec![ContentRedaction {
        proposal,
        revision: None,
        content: serde_json::from_str(&stored).unwrap(),
    }];
    let refused = world.store.rewrite_for_removal(&rewrite).unwrap_err();
    assert!(
        refused.to_string().contains("already has"),
        "the refusal says why: {refused}"
    );
    assert_eq!(rows(&conn), before, "nothing of either was kept");
    // The same cell, really redacted, goes through.
    let mut rewrite = world.rewrite_of("act-1");
    rewrite.redactions = vec![Redaction {
        table: "proposals",
        column: "summary",
        key: vec!["proposal-a".to_owned()],
        value: REMOVED_TEXT.to_owned(),
    }];
    world.store.rewrite_for_removal(&rewrite).unwrap();
}

/// **A message copy redacted whole still ends as the rebuilt message** (RM-J1, the architect's point): a copy whose removed text the
/// plan's re-measure replaced whole is written before the store puts in the message its block was rebuilt with, so the stored copy
/// and its digest are the sealed message's, the one reconciliation and recovery look for.
#[test]
fn a_message_copy_redacted_whole_still_ends_as_the_rebuilt_message_with_its_digest() {
    let world = World::new("rm-message-whole");
    world.record("act-1");
    let mut rewrite = world.rewrite_of("act-1");
    let conn = world.raw();
    // The id of the wiki's one intent and one system act, as stored.
    rewrite.redactions = ["intents", "system_acts"]
        .into_iter()
        .map(|table| {
            let id: String = conn
                .query_row(
                    &format!("SELECT id FROM {table} WHERE wiki_id = ?1"),
                    [world.wiki.as_str()],
                    |r| r.get(0),
                )
                .unwrap();
            Redaction {
                table,
                column: "message",
                key: vec![id],
                value: REMOVED_TEXT.to_owned(),
            }
        })
        .collect();
    world.store.rewrite_for_removal(&rewrite).unwrap();
    for (sql, block) in [
        ("SELECT message, message_digest FROM intents", 4),
        ("SELECT message, message_digest FROM system_acts", 8),
    ] {
        let (message, digest): (String, String) = conn
            .query_row(sql, [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(
            message,
            format!("the rebuilt message of block {}", block - 1),
            "{sql}"
        );
        assert_eq!(digest, inklkunn_store::message_digest(&message), "{sql}");
    }
}

/// **A JSON redaction that says what the cell says is refused** (RM-K2): the guard compares what the column holds, not its text, so a
/// value written with its keys in another order (or other spaces) and the same strings changes nothing and is refused; a change of one
/// string goes through.
#[test]
fn a_json_redaction_that_changes_no_string_is_refused_whatever_the_order_of_its_keys() {
    let world = World::new("rm-json-same");
    world.record("act-1");
    let conn = world.raw_planting();
    // Overlaps are append-only: a row of its own, with the texts as an object-shaped JSON.
    conn.execute(
        "INSERT INTO proposal_overlaps (proposal_id, revision, tip_block, texts, created_at) \
         SELECT proposal_id, revision, tip_block, ?2, 1 FROM proposal_overlaps \
         WHERE proposal_id IN (SELECT id FROM proposals WHERE wiki_id = ?1) LIMIT 1",
        [
            world.wiki.as_str(),
            r#"[{"page":"pages/Two.md","place":"page","base":null,"theirs":"their words","ours":"our words"}]"#,
        ],
    )
    .unwrap();
    let seq: String = conn
        .query_row(
            "SELECT CAST(MAX(seq) AS TEXT) FROM proposal_overlaps",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let before = rows(&conn);
    for same in [
        r#"[{"ours":"our words","theirs":"their words","base":null,"place":"page","page":"pages/Two.md"}]"#,
        r#"[ { "page" : "pages/Two.md", "place" : "page", "base" : null, "theirs" : "their words", "ours" : "our words" } ]"#,
    ] {
        let mut rewrite = world.rewrite_of("act-1");
        rewrite.redactions = vec![Redaction {
            table: "proposal_overlaps",
            column: "texts",
            key: vec![seq.clone()],
            value: same.to_owned(),
        }];
        let refused = world.store.rewrite_for_removal(&rewrite).unwrap_err();
        assert!(refused.to_string().contains("already has"), "{refused}");
        assert_eq!(rows(&conn), before, "nothing was kept: {same}");
    }
    // One string changed: it goes through.
    let mut rewrite = world.rewrite_of("act-1");
    rewrite.redactions = vec![Redaction {
        table: "proposal_overlaps",
        column: "texts",
        key: vec![seq],
        value: r#"[{"ours":"our words","theirs":"\u2063removed\u2063","base":null,"place":"page","page":"pages/Two.md"}]"#.to_owned(),
    }];
    world.store.rewrite_for_removal(&rewrite).unwrap();
}

/// **The copies of a message the rewrite replaces are marked** (RM-K4): an intent's and a system act's message whose act sealed a block,
/// and no other cell.
#[test]
fn the_cells_the_rewrite_replaces_with_the_rebuilt_message_are_the_copies_of_sealed_acts() {
    use inklkunn_store::RemovalStore;
    let world = World::new("rm-replaced");
    let cells = world.store.text_cells(&world.wiki).unwrap();
    for table in ["intents", "system_acts"] {
        let copy = cells
            .iter()
            .find(|c| c.table == table && c.column == "message")
            .unwrap_or_else(|| panic!("{table}: no message cell"));
        assert!(copy.replaced, "{table}: {copy:?}");
    }
    assert!(
        cells
            .iter()
            .filter(|c| !matches!(c.table, "intents" | "system_acts"))
            .all(|c| !c.replaced),
        "no other cell is replaced"
    );
}

#[test]
fn a_proposal_whose_link_is_cleared_in_the_sqlite_store_reads_back_as_nobodys_and_its_text_stays() {
    use inklkunn_store::ProposalStore as _;
    let world = World::new("rm-unlink-read");
    // The store is at version 20 once a removal has begun; the proposal is in the other wiki, which is not under it.
    world.record("act-1");
    let p = support::open_draft(&world.store, &world.other, &world.author, 100);
    support::submit(&world.store, &p, 101);
    // What the removal's rewrite leaves of a closed proposal's author: a NULL in the column.
    world
        .raw_planting()
        .execute(
            "UPDATE proposals SET author = NULL WHERE id = ?1",
            [p.id.as_str()],
        )
        .unwrap();
    let read = world.store.proposal(&p.id, None).unwrap().unwrap();
    assert_eq!(read.author, inklkunn_store::Author::Removed);
    assert_eq!(read.summary, p.summary);
    // Nobody's: not the old author's, and not counted for them.
    assert!(!read.author.is(&world.author));
    assert!(
        world
            .store
            .proposals(&world.other, &Default::default(), Some(&world.author))
            .unwrap()
            .iter()
            .all(|q| q.id != p.id || q.author == inklkunn_store::Author::Removed)
    );
}

/// RFC 013 D-8 and the plan's `KeptOpen`: a removal that kept the author link of a proposal still open is followed, once the proposal
/// is closed, by a second removal of the same hide that clears the link. The hide is recorded as removed once, by the first removal;
/// the second is not refused for it, and the first one's time stays the time the tombstone says.
#[test]
fn a_second_removal_of_the_same_hide_after_the_proposal_closed_clears_the_link_the_first_kept() {
    let world = World::new("rm-kept-open");
    // The act of the page revision's hide, as the seed has it.
    let hide = format!(
        "00000000-0000-0000-0000-{:012x}",
        31 + u64::from(b'a') * 100
    );
    world.record("act-1");
    let mut first = world.rewrite_of("act-1");
    first.hides = vec![hide.clone()];
    world.store.rewrite_for_removal(&first).unwrap();
    world.store.record_rebuild_phase("act-1", 4, 7).unwrap();
    world.clean_up("act-1", 7);
    world
        .store
        .end_rebuild("act-1", RebuildEnd::Finished, 7)
        .unwrap();
    let author_of = || -> Option<String> {
        world
            .raw()
            .query_row("SELECT author FROM proposals", [], |r| r.get(0))
            .unwrap()
    };
    assert!(
        author_of().is_some(),
        "the proposal is open: the link stays"
    );
    assert_eq!(
        world.store.removed_hides(&world.wiki).unwrap().get(&hide),
        Some(&6)
    );
    // The proposal closes. The same hide is planned again, and this time its link is cleared.
    world
        .raw_planting()
        .execute("UPDATE proposals SET state = 'declined'", [])
        .unwrap();
    world.record_of("act-2", (1..=18).map(new).collect());
    let mut second = world.rewrite_of("act-2");
    let newer = |n: u64| format!("{:064x}", 0x2000 + n);
    second.blocks = (1..=18).map(|n| (new(n), newer(n))).collect();
    second.states = state_map(&new, &newer);
    second.at = 9;
    second.hides = vec![hide.clone()];
    second.unlinks = vec![AuthorUnlink {
        table: "proposals",
        id: "proposal-a".to_owned(),
    }];
    world.store.rewrite_for_removal(&second).unwrap();
    assert_eq!(author_of(), None);
    assert_eq!(
        world.store.removed_hides(&world.wiki).unwrap().get(&hide),
        Some(&6),
        "the first removal's time"
    );
}

/// **A view's log can stand at one block in two states** (a branch made at a block and closed there: found by the rehearsal of a removal,
/// RM-T8): the act records both and reads both back; a state is still recorded once, and a record is never written over. No reader depends on
/// the order of a block's states, so none is claimed.
#[test]
fn a_view_whose_log_stands_at_one_block_in_two_states_is_recorded_and_both_are_read_back() {
    let world = World::new("rm-two-states");
    let mut act = world.act_of("act-1", (1..=3).map(old).collect(), &[]);
    let closed = format!("7{}", &old(2)[1..]);
    // The block of number 1 holds the view's creation (`state_of`) and its closing (`closed`), both of `heads/side`.
    let block = act.blocks.get_mut(1).unwrap();
    block.states.push(RebuildState {
        view: "heads/side".to_owned(),
        old_state: closed.clone(),
    });
    world.store.record_rebuild(&act).unwrap();
    let read = world.store.rebuild_acts(&world.wiki).unwrap();
    let states: std::collections::BTreeSet<(String, String)> = read
        .first()
        .and_then(|e| e.act.blocks.get(1))
        .map(|b| {
            b.states
                .iter()
                .map(|s| (s.view.clone(), s.old_state.clone()))
                .collect()
        })
        .unwrap();
    assert_eq!(
        states,
        [
            ("heads/main".to_owned(), state_of(&old(2))),
            ("heads/side".to_owned(), side_state_of(&old(2))),
            ("heads/side".to_owned(), closed),
        ]
        .into_iter()
        .collect()
    );
    // Written once: the same act again is refused, and nothing is written over.
    assert!(world.store.record_rebuild(&act).is_err());
    assert_eq!(world.store.rebuild_acts(&world.wiki).unwrap(), read);
}
