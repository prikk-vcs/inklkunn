#![allow(clippy::expect_used, clippy::unwrap_used)]
//! W-9 (the proposal windows' indexes): each window's statement is read through its index, and the indexes are the ones the
//! store makes when it is opened, with the schema version unchanged.

use super::*;
use crate::sqlite::{SCHEMA_VERSION, WINDOW_INDEXES};

/// The lines of `EXPLAIN QUERY PLAN` for `sql`, its parameters unbound (which is what the planner sees of a first page).
fn plan(store: &SqliteStore, sql: &str) -> Vec<String> {
    store
        .with(|conn| {
            let mut stmt = conn
                .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
                .map_err(backend)?;
            let nulls = vec![rusqlite::types::Value::Null; stmt.parameter_count()];
            let rows = stmt
                .query_map(rusqlite::params_from_iter(nulls), |r| r.get::<_, String>(3))
                .map_err(backend)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(backend)
        })
        .unwrap()
}

/// The names of the indexes a database holds on `proposals`.
fn indexes_of(conn: &Connection) -> Vec<String> {
    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 'proposals'")
        .unwrap();
    stmt.query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<Vec<String>>>()
        .unwrap()
}

/// The version a database records.
fn recorded_version(conn: &Connection) -> String {
    conn.query_row(
        "SELECT value FROM schema_meta WHERE key = 'schema_version'",
        [],
        |r| r.get(0),
    )
    .unwrap()
}

fn uses(plan: &[String], index: &str) -> bool {
    let (plain, covering) = (
        format!("USING INDEX {index} "),
        format!("USING COVERING INDEX {index} "),
    );
    plan.iter()
        .any(|line| line.contains(&plain) || line.contains(&covering))
}

/// A path for a database file that nothing else uses, removed when it is dropped.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new() -> Scratch {
        let dir = std::env::temp_dir().join(format!(
            "inklkunn-window-indexes-{}-{}",
            std::process::id(),
            AccountId::new()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn db(&self) -> std::path::PathBuf {
        self.0.join("inklkunn.db")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_sent_window_is_read_in_the_order_of_its_index_with_no_sort() {
    let store = SqliteStore::open_in_memory().unwrap();
    let plan = plan(&store, &sent_statement());
    assert!(uses(&plan, "proposals_sent_at"), "{plan:#?}");
    assert!(
        !plan.iter().any(|line| line.contains("TEMP B-TREE")),
        "the window is sorted again after it is read: {plan:#?}"
    );
}

#[test]
fn the_events_window_reads_each_of_its_two_kinds_through_its_index_and_merges_them() {
    let store = SqliteStore::open_in_memory().unwrap();
    let plan = plan(&store, &events_statement());
    assert!(uses(&plan, "proposals_sent_at"), "the openings: {plan:#?}");
    assert!(
        uses(&plan, "proposals_closed_at"),
        "the decisions: {plan:#?}"
    );
    assert!(
        plan.iter().any(|line| line.contains("MERGE (UNION ALL)")),
        "the two kinds are merged in order, not collected and sorted: {plan:#?}"
    );
    // Only the last term of the order (`kind`, which breaks a tie between one proposal's two events) is sorted, never the
    // whole of either kind.
    assert!(
        !plan
            .iter()
            .any(|line| line.ends_with("USE TEMP B-TREE FOR ORDER BY")),
        "a whole kind is sorted: {plan:#?}"
    );
}

#[test]
fn a_store_has_the_window_indexes_and_the_schema_version_it_had() {
    let store = SqliteStore::open_in_memory().unwrap();
    let (found, version) = store
        .with(|conn| Ok((indexes_of(conn), recorded_version(conn))))
        .unwrap();
    for name in WINDOW_INDEXES {
        assert!(found.iter().any(|f| f == name), "{name} in {found:?}");
    }
    assert_eq!(version, SCHEMA_VERSION.to_string());
    assert_eq!(SCHEMA_VERSION, 19, "the windows' indexes are no migration");
}

#[test]
fn opening_a_store_made_without_the_indexes_makes_them_and_leaves_the_version_alone() {
    let scratch = Scratch::new();
    // A store as the build before this one left it: the schema at its version, the two indexes not there.
    drop(SqliteStore::open(&scratch.db()).unwrap());
    {
        let conn = Connection::open(scratch.db()).unwrap();
        for name in WINDOW_INDEXES {
            conn.execute_batch(&format!("DROP INDEX {name};")).unwrap();
        }
        let found = indexes_of(&conn);
        assert!(
            WINDOW_INDEXES
                .iter()
                .all(|n| !found.contains(&(*n).to_owned())),
            "the starting point: {found:?}"
        );
        assert_eq!(recorded_version(&conn), "19");
    }
    // Opened by this build, once, and again: the indexes are made once and the second opening is the same statement.
    for _ in 0..2 {
        drop(SqliteStore::open(&scratch.db()).unwrap());
        let conn = Connection::open(scratch.db()).unwrap();
        let found = indexes_of(&conn);
        for name in WINDOW_INDEXES {
            assert!(found.iter().any(|f| f == name), "{name} in {found:?}");
        }
        assert_eq!(recorded_version(&conn), "19");
    }
}
