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
    AccountId, Base, ContentRedaction, FileChange, GovernanceStore, HiddenItemKind, REMOVED_TEXT,
    RebuildAct, RebuildBlock, RebuildEnd, Redaction, RemovalStore, RevisionContent, Rewrite,
    SqliteStore, StoreError, WikiId, hidden_parts,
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
            state_id: old(900),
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
                ("digest", text(DIGEST)),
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
                ("digest", text(DIGEST)),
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

    fn record_of(&self, id: &str, blocks: Vec<String>) -> RebuildAct {
        let act = RebuildAct {
            id: id.to_owned(),
            wiki: self.wiki.clone(),
            plan_digest: DIGEST.to_owned(),
            repo_name: "wiki.rebuild".to_owned(),
            keys_name: "wiki.key.rebuild".to_owned(),
            created_at: 5,
            blocks: blocks
                .into_iter()
                .map(|old_block| RebuildBlock {
                    old_block,
                    message: "a message".to_owned(),
                    change_digest: DIGEST.to_owned(),
                })
                .collect(),
        };
        self.store.record_rebuild(&act).unwrap();
        act
    }

    fn rewrite_of(&self, act: &str) -> Rewrite {
        Rewrite {
            wiki: self.wiki.clone(),
            act: act.to_owned(),
            plan_digest: DIGEST.to_owned(),
            blocks: (1..=18).map(|n| (old(n), new(n))).collect(),
            redactions: Vec::new(),
            contents: Vec::new(),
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
        s.rewrite_for_removal(&world.rewrite_of("none"), &|| true),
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
        acceptance_results: acceptance_id outcome patch_id word at
        acceptances: id seq proposal_id revision wiki_id view acceptor acceptor_role policy_version proposer bytes created_at hatch
        account_deletion_wikis: account_id wiki_id at
        account_deletions: account_id at
        account_identities: issuer subject account_id linked_at
        accounts: id display_name login password_hash created_at disabled
        api_tokens: id hash account_id scope label created_at expires_at revoked_at
        appeals: id seq wiki_id at action_kind action_id action_actor appellant status decided_at decided_by overturn_id decided_rung
        audit_log: seq at principal action resource outcome detail
        block_moves: wiki_id old_block new_block act_id
        block_seen: wiki_id seen_at
        change_claims: acceptance_id claim how
        claim_comments: id wiki_id claim_id seq author parent created_at
        claim_reconfirmations: change_id claim by_id
        decision_claims: decision_id claim
        grant_decisions: id seq wiki_id at actor actor_rung target rung_before rung_after appeal_id
        inbox_events: id seq account_id wiki_id proposal_id kind actor created_at read_at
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
        proposal_transitions: seq proposal_id op from_state to_state actor at
        proposals: id seq wiki_id view state author superseded_by created_at updated_at submitted_at closed_at
        protections: id seq wiki_id at event kind target requirement rung actor actor_rung expires_at of_event appeal_id
        rebuild_acts: id seq wiki_id plan_digest repo_name keys_name created_at
        rebuild_blocks: act_id number old_block
        rebuild_ends: act_id outcome at
        rebuild_phases: act_id phase at
        recovery_act_ends: act_id ending at
        recovery_acts: id seq wiki_id plan created_at
        redactions: seq act_id table_name row_key
        restrictions: id seq wiki_id at event account actor actor_rung expires_at of_event appeal_id
        role_grants: wiki_id account_id role granted_by granted_at seq
        schema_meta: key value
        sessions: id_hash account_id csrf created_at expires_at
        system_act_ends: act_id outcome patch_id word at
        system_acts: id seq wiki_id view kind bytes created_at
        tombstones: id seq wiki_id at act_id event item_kind item_ref hides_content hides_summary hides_author reason_category affected actor actor_rung of_event appeal_id declined_transition
        view_act_ends: act_id outcome word at
        view_acts: id seq wiki_id name forked_from kind created_by created_at
        watches: account_id wiki_id kind target created_at seq
        wiki_flags: wiki_id reason act since
        wikis: id slug display_name default_view default_license languages visibility policy_bootstrap prikk_format_version verification_state verification_at author_key_id maintainer_key_id created_at seq checkpoint_prikk_version checkpoint_refresh_requested_at attempt_at attempt_why verification_explained_by
        write_generation: wiki_id view generation
    ";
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
        assert!(
            in_lists + in_neither >= 1,
            "{column:?} is in no list: does it hold a block id or text?"
        );
        assert!(
            in_lists == 0 || in_neither == 0,
            "{column:?} is in a list and in NEITHER"
        );
    }
    for column in listed.iter().chain(&neither) {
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
        .rewrite_for_removal(&world.rewrite_of("act-1"), &|| true)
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
            old(900),
            "a state id is not a block's"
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
    // The store is append-only again.
    for sql in [
        "UPDATE tombstones SET note = 'x'",
        "DELETE FROM proposal_revisions",
        "UPDATE block_moves SET new_block = old_block",
        "UPDATE redactions SET row_key = 'x'",
    ] {
        let e = conn.execute(sql, []).unwrap_err();
        assert!(e.to_string().contains("append-only"), "{sql}: {e}");
    }
    // A rewrite happens once.
    assert_eq!(
        world
            .store
            .rewrite_for_removal(&world.rewrite_of("act-1"), &|| true),
        Err(StoreError::AlreadyRecorded)
    );
}

#[test]
fn a_second_removal_moves_the_map_so_a_lookup_is_one_step() {
    let world = World::new("rm-twice");
    world.record("act-1");
    world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"), &|| true)
        .unwrap();
    // After the rewrite there is no going back.
    assert_eq!(
        world.store.end_rebuild("act-1", RebuildEnd::Abandoned, 7),
        Err(StoreError::StateChanged)
    );
    world
        .store
        .end_rebuild("act-1", RebuildEnd::Finished, 7)
        .unwrap();
    world.record_of("act-2", (1..=18).map(new).collect());
    let mut second = world.rewrite_of("act-2");
    let newer = |n: u64| format!("{:064x}", 0x2000 + n);
    second.blocks = (1..=18).map(|n| (new(n), newer(n))).collect();
    world.store.rewrite_for_removal(&second, &|| true).unwrap();
    assert_eq!(
        world.store.moved_block(&world.wiki, &old(4)).unwrap(),
        Some(newer(4))
    );
    assert_eq!(
        world.store.moved_block(&world.wiki, &new(4)).unwrap(),
        Some(newer(4))
    );
    assert_eq!(world.store.removal_generation(&world.wiki).unwrap(), 2);
    // A block is dated by the latest rebuild that gave it its id; one that no removal rebuilt, not at all.
    assert_eq!(world.store.rebuilt_at(&world.wiki, &newer(4)), Ok(Some(6)));
    assert_eq!(world.store.rebuilt_at(&world.wiki, &old(4)), Ok(None));
    assert_eq!(world.store.rebuilt_at(&world.other, &newer(4)), Ok(None));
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
    // The plan no longer holds: asked inside the transaction, with the write lock held.
    let asked = std::cell::Cell::new(false);
    let r = world
        .store
        .rewrite_for_removal(&world.rewrite_of("act-1"), &|| {
            asked.set(true);
            // Nothing can be written meanwhile.
            let other = Connection::open(world.db()).unwrap();
            assert!(other.execute("DELETE FROM sessions", []).is_err());
            false
        });
    assert_eq!(r, Err(StoreError::PlanChanged));
    assert!(asked.get());
    same("the plan changed");
    // The digest is not the act's.
    let mut wrong = world.rewrite_of("act-1");
    wrong.plan_digest = old(3);
    assert_eq!(
        world.store.rewrite_for_removal(&wrong, &|| true),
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
        assert!(world.store.rewrite_for_removal(&rewrite, &|| true).is_err());
        same("a redaction that names nothing");
    }
    // Another wiki's draft.
    let mut rewrite = world.rewrite_of("act-1");
    rewrite.contents = vec![ContentRedaction {
        proposal: "proposal-b".to_owned(),
        revision: None,
        content: revision(&old(17), REMOVED_TEXT),
    }];
    assert!(world.store.rewrite_for_removal(&rewrite, &|| true).is_err());
    same("another wiki's draft");
    // A map that leaves out a block the act records, or names one it does not.
    for blocks in [
        (1..=17).map(|n| (old(n), new(n))).collect(),
        (1..=19).map(|n| (old(n), new(n))).collect(),
        Vec::new(),
    ] {
        let mut rewrite = world.rewrite_of("act-1");
        rewrite.blocks = blocks;
        assert!(world.store.rewrite_for_removal(&rewrite, &|| true).is_err());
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
        assert!(world.store.rewrite_for_removal(&rewrite, &|| true).is_err());
        same("bad block ids");
    }
    // A store whose triggers are not the migrations' is not rewritten.
    conn.execute_batch("DROP TRIGGER tombstones_no_update")
        .unwrap();
    let objects_now = schema(&conn);
    assert!(
        world
            .store
            .rewrite_for_removal(&world.rewrite_of("act-1"), &|| true)
            .is_err()
    );
    assert_eq!(schema(&conn), objects_now);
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
        cell("intents", "message", &["intent-a"], "a new message"),
        cell("intents", "message_digest", &["intent-a"], &old(77)),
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
    world.store.rewrite_for_removal(&rewrite, &|| true).unwrap();
    let conn = world.raw();
    let one = |sql: &str| -> String { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
    assert_eq!(one("SELECT summary FROM proposals"), REMOVED_TEXT);
    assert_eq!(one("SELECT body FROM proposal_comments"), REMOVED_TEXT);
    assert_eq!(one("SELECT message FROM intents"), "a new message");
    assert_eq!(one("SELECT message_digest FROM intents"), old(77));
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
    world.store.rewrite_for_removal(&rewrite, &|| true).unwrap();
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
        .rewrite_for_removal(&world.rewrite_of("act-1"), &|| true)
        .unwrap();
    // While the checkpoint keeps trying, another writer (another wiki's request) is not held up for long.
    let writer = world.raw();
    let slowest = std::thread::scope(|scope| {
        let writing = scope.spawn(move || {
            let mut slowest = Duration::ZERO;
            for n in 0..8 {
                let start = std::time::Instant::now();
                writer
                    .execute("UPDATE proposals SET updated_at = ?1", [n])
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
        .rewrite_for_removal(&world.rewrite_of("act-1"), &|| true)
        .unwrap();
    let after: Vec<i64> = times.iter().map(|(n, sql)| time_of(sql, new(*n))).collect();
    assert_eq!(after, before);
}
