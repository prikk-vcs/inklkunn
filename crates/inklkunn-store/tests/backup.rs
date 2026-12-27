//! The store's part of a backup and a restore (RFC 012 D-1, D-3; threat model C-19b, C-19e): a consistent copy that migrates nothing,
//! the facts listed from it, and the one transaction that takes the access out of a restored store.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use inklkunn_store::backup::{AccessCleared, clear_access, lease_record, read_facts, snapshot};
use inklkunn_store::{
    Account, AccountId, AccountStore, DisplayName, NewWiki, Scope, SessionRecord, SessionStore,
    Slug, SqliteStore, StoreError, TokenId, TokenRecord, TokenStore, WikiStore,
};
use rusqlite::Connection;

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir(tag: &str) -> Dir {
    let p = std::env::temp_dir().join(format!(
        "inklkunn-store-backup-{}-{tag}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    Dir(p)
}

fn wiki(store: &SqliteStore, slug: &str) -> inklkunn_store::WikiRecord {
    store
        .create(NewWiki::new(
            Slug::new(slug).unwrap(),
            DisplayName::new(slug).unwrap(),
        ))
        .unwrap()
}

fn account(store: &SqliteStore) -> AccountId {
    let account = Account {
        id: AccountId::new(),
        display_name: DisplayName::new("Alice").unwrap().into(),
        local: None,
        created_at: 100,
        disabled: false,
    };
    store.add_account(&account).unwrap();
    account.id
}

fn token(hash: &str, account: &AccountId, revoked_at: Option<i64>) -> TokenRecord {
    TokenRecord {
        id: TokenId::new(),
        hash: hash.into(),
        account: account.clone(),
        scope: Scope::Read,
        label: "bot".into(),
        created_at: 100,
        expires_at: None,
        revoked_at,
    }
}

/// An empty file the snapshot is written into, as the backup makes it.
fn empty_file(path: &Path) {
    std::fs::write(path, b"").unwrap();
}

fn count(db: &Path, sql: &str) -> i64 {
    Connection::open(db)
        .unwrap()
        .query_row(sql, [], |r| r.get(0))
        .unwrap()
}

fn set_version(db: &Path, version: i64) {
    Connection::open(db)
        .unwrap()
        .execute(
            "UPDATE schema_meta SET value = ?1 WHERE key = 'schema_version'",
            [version.to_string()],
        )
        .unwrap();
}

struct Wikis {
    sound: inklkunn_store::WikiRecord,
    broken: inklkunn_store::WikiRecord,
}

/// A store with a wiki flagged and a wiki sound, one account with two sessions and two tokens (one revoked already), and a lease
/// record: the state a running server's store is in.
fn live_store(d: &Dir) -> (PathBuf, SqliteStore, Wikis, AccountId) {
    let path = d.0.join("store.sqlite");
    let store = SqliteStore::open(&path).unwrap();
    let sound = wiki(&store, "sound");
    let broken = wiki(&store, "broken");
    let alice = account(&store);
    for h in ["s1", "s2"] {
        store
            .add_session(&SessionRecord {
                id_hash: h.into(),
                account: alice.clone(),
                csrf: "c".into(),
                created_at: 100,
                expires_at: i64::MAX / 2,
            })
            .unwrap();
    }
    store.add_token(&token("t-live", &alice, None)).unwrap();
    store.add_token(&token("t-old", &alice, Some(555))).unwrap();
    {
        let conn = Connection::open(&path).unwrap();
        conn.execute(
            "UPDATE wikis SET verification_state = 'failed' WHERE id = ?1",
            [broken.id.as_str()],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO lease_holders (wiki_id, holder, purpose, acceptance_id, since) VALUES (?1, 'inklkunn-serve-1@2-3', 'acceptance', NULL, 77)",
            [sound.id.as_str()],
        )
        .unwrap();
    }
    (path, store, Wikis { sound, broken }, alice)
}

#[test]
fn the_snapshot_is_one_consistent_file_and_the_facts_are_listed_from_it() {
    let d = dir("snapshot");
    let (live, store, wikis, _) = live_store(&d);
    let copy = d.0.join("copy.sqlite");
    empty_file(&copy);
    // The server goes on: a write after the snapshot is not in it, and one before it is.
    let version = snapshot(&live, &copy).unwrap();
    wiki(&store, "later");
    assert_eq!(version, inklkunn_store::sqlite::SCHEMA_VERSION);
    // One file, no side file, and it opens on its own.
    let mut names: Vec<String> = std::fs::read_dir(&d.0)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert!(
        !names.iter().any(|n| n.starts_with("copy.sqlite-")),
        "{names:?}"
    );
    let facts = read_facts(&copy).unwrap();
    assert_eq!(facts.schema_version, version);
    let ids: Vec<&str> = facts.wikis.iter().map(|w| w.id.as_str()).collect();
    let mut want: Vec<&str> = vec![wikis.sound.id.as_str(), wikis.broken.id.as_str()];
    want.sort_unstable();
    assert_eq!(
        ids, want,
        "the wikis of the snapshot, by id, and not the one made after"
    );
    // A failed verdict is flagged; the other wiki is sound.
    let broken = facts
        .wikis
        .iter()
        .find(|w| w.id == wikis.broken.id)
        .unwrap();
    assert!(broken.is_flagged());
    assert_eq!(broken.verification, "failed");
    let sound = facts.wikis.iter().find(|w| w.id == wikis.sound.id).unwrap();
    assert!(!sound.is_flagged());
    // A recovery flag is a flag too.
    Connection::open(&copy)
        .unwrap()
        .execute(
            "INSERT INTO wiki_flags (wiki_id, reason, act, since) VALUES (?1, 'interrupted', NULL, 9)",
            [wikis.sound.id.as_str()],
        )
        .unwrap();
    let again = read_facts(&copy).unwrap();
    let flagged = again.wikis.iter().find(|w| w.id == wikis.sound.id).unwrap();
    assert!(flagged.is_flagged());
    assert_eq!(flagged.recovery_flag.as_deref(), Some("interrupted"));
}

#[test]
fn nothing_migrates_a_store_of_an_older_schema_is_copied_and_read_as_it_is() {
    let d = dir("older");
    let (live, _store, _, _) = live_store(&d);
    // The store of the release before: the version row says 18 (the shape the tables have is of no consequence to the copy).
    set_version(&live, 18);
    let copy = d.0.join("copy.sqlite");
    empty_file(&copy);
    assert_eq!(snapshot(&live, &copy).unwrap(), 18);
    assert_eq!(read_facts(&copy).unwrap().schema_version, 18);
    // Neither the live store nor the copy was brought forward by being read or copied.
    for db in [&live, &copy] {
        let v: String = Connection::open(db)
            .unwrap()
            .query_row(
                "SELECT value FROM schema_meta WHERE key = 'schema_version'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(v, "18", "{}", db.display());
    }
}

#[test]
fn a_newer_store_is_refused_by_every_door_naming_both_versions_and_nothing_is_changed() {
    let d = dir("newer");
    let (live, _store, _, _) = live_store(&d);
    set_version(&live, 99);
    let copy = d.0.join("copy.sqlite");
    empty_file(&copy);
    for refused in [
        snapshot(&live, &copy).unwrap_err(),
        read_facts(&live).unwrap_err(),
        clear_access(&live, 1).unwrap_err(),
    ] {
        match refused {
            StoreError::SchemaVersion { found, known } => {
                assert_eq!(found, "99");
                assert_eq!(known, inklkunn_store::sqlite::REMOVAL_VERSION);
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(
        std::fs::metadata(&copy).unwrap().len(),
        0,
        "nothing was written"
    );
    assert_eq!(
        count(&live, "SELECT count(*) FROM sessions"),
        2,
        "and nothing was removed"
    );
    // A file that is not a store at all (no schema) is refused the same way.
    let nothing = d.0.join("nothing.sqlite");
    Connection::open(&nothing)
        .unwrap()
        .execute_batch("CREATE TABLE t (x)")
        .unwrap();
    assert!(matches!(
        read_facts(&nothing),
        Err(StoreError::SchemaVersion { .. })
    ));
}

#[test]
fn the_access_is_taken_out_in_one_transaction_and_nothing_else_is_touched() {
    let d = dir("access");
    let (live, _store, wikis, alice) = live_store(&d);
    let copy = d.0.join("copy.sqlite");
    empty_file(&copy);
    snapshot(&live, &copy).unwrap();
    let cleared = clear_access(&copy, 4_000).unwrap();
    assert_eq!(
        cleared,
        AccessCleared {
            sessions: 2,
            tokens: 1,
            leases: 1
        }
    );
    assert_eq!(count(&copy, "SELECT count(*) FROM sessions"), 0);
    assert_eq!(count(&copy, "SELECT count(*) FROM lease_holders"), 0);
    // The live token is revoked at the restore's time; the one that was revoked keeps the time it was revoked at.
    let revoked: Vec<(String, i64)> = {
        let conn = Connection::open(&copy).unwrap();
        let mut s = conn
            .prepare("SELECT hash, revoked_at FROM api_tokens ORDER BY hash")
            .unwrap();
        s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    assert_eq!(
        revoked,
        vec![("t-live".to_owned(), 4_000), ("t-old".to_owned(), 555)]
    );
    // The accounts and the wikis, and a wiki's flag, are as they were; the live store is not touched.
    assert_eq!(count(&copy, "SELECT count(*) FROM accounts"), 1);
    assert_eq!(count(&copy, "SELECT count(*) FROM wikis"), 2);
    assert!(
        read_facts(&copy)
            .unwrap()
            .wikis
            .iter()
            .any(|w| w.id == wikis.broken.id && w.is_flagged())
    );
    assert_eq!(count(&live, "SELECT count(*) FROM sessions"), 2);
    assert_eq!(
        count(
            &live,
            "SELECT count(*) FROM api_tokens WHERE revoked_at IS NULL"
        ),
        1
    );
    assert_eq!(
        count(
            &copy,
            &format!("SELECT count(*) FROM accounts WHERE id = '{alice}'")
        ),
        1
    );
    // The copy is a single file, as `serve` finds a store it did not make.
    assert!(!d.0.join("copy.sqlite-wal").exists());
    assert!(!d.0.join("copy.sqlite-shm").exists());
    // A second restore of the same thing changes nothing more.
    assert_eq!(
        clear_access(&copy, 9_000).unwrap(),
        AccessCleared {
            sessions: 0,
            tokens: 0,
            leases: 0
        }
    );
}

#[test]
fn the_lease_record_names_what_holds_a_wiki() {
    let d = dir("lease");
    let (live, _store, wikis, _) = live_store(&d);
    assert_eq!(
        lease_record(&live, &wikis.sound.id).unwrap(),
        Some((
            "inklkunn-serve-1@2-3".to_owned(),
            "acceptance".to_owned(),
            77
        ))
    );
    assert_eq!(lease_record(&live, &wikis.broken.id).unwrap(), None);
}

#[test]
fn a_store_that_came_out_of_an_archive_is_checked_before_it_is_cleaned_and_refused_for_what_it_holds_that_it_should_not()
 {
    use inklkunn_store::backup::check_untrusted;
    let d = dir("untrusted");
    let (live, _store, _wikis, _) = live_store(&d);
    // The store a server makes, at its own version: passes (the indexes made at opening are among what it may hold).
    let copy = d.0.join("copy.sqlite");
    empty_file(&copy);
    snapshot(&live, &copy).unwrap();
    check_untrusted(&copy).unwrap();
    // A store of an older schema, with the objects of its version: passes.
    let old = d.0.join("old.sqlite");
    {
        let conn = Connection::open(&old).unwrap();
        for (version, sql) in inklkunn_store::sqlite::MIGRATIONS {
            if *version <= 12 {
                conn.execute_batch(sql).unwrap();
            }
        }
        conn.execute(
            "INSERT INTO schema_meta (key, value) VALUES ('schema_version', '12')",
            [],
        )
        .unwrap();
    }
    check_untrusted(&old).unwrap();
    // What the migrations do not make, refused naming the kind: a trigger, a view, a table, an index.
    for (what, sql) in [
        (
            "trigger",
            "CREATE TRIGGER evil AFTER INSERT ON accounts BEGIN SELECT 1; END",
        ),
        (
            "view",
            "CREATE VIEW sessions_seen AS SELECT id_hash FROM sessions",
        ),
        ("table", "CREATE TABLE smuggled (x TEXT)"),
        ("index", "CREATE INDEX extra_idx ON accounts(display_name)"),
    ] {
        let bad = d.0.join(format!("bad-{what}.sqlite"));
        std::fs::copy(&copy, &bad).unwrap();
        Connection::open(&bad).unwrap().execute_batch(sql).unwrap();
        let refused = check_untrusted(&bad).unwrap_err().to_string();
        assert!(
            refused.contains(&format!("holds a {what}")),
            "{what}: {refused}"
        );
        assert!(refused.contains("schema 19"), "{refused}");
    }
    // The same objects in a store of an older version are not what that version has either.
    Connection::open(&old)
        .unwrap()
        .execute_batch("CREATE TRIGGER evil AFTER INSERT ON accounts BEGIN SELECT 1; END")
        .unwrap();
    assert!(check_untrusted(&old).is_err());
    // A file SQLite finds damaged (pages overwritten in the middle), and one that is not a store, and a newer one.
    let torn = d.0.join("torn.sqlite");
    let mut bytes = std::fs::read(&copy).unwrap();
    let from = bytes.len() / 2;
    for b in bytes.iter_mut().skip(from).take(4096) {
        *b = 0xA5;
    }
    std::fs::write(&torn, bytes).unwrap();
    assert!(check_untrusted(&torn).is_err());
    set_version(&copy, 99);
    assert!(matches!(
        check_untrusted(&copy),
        Err(StoreError::SchemaVersion { .. })
    ));
}

#[test]
fn a_store_from_before_sessions_and_tokens_existed_has_none_to_clear() {
    let d = dir("ancient");
    let path = d.0.join("ancient.sqlite");
    {
        let conn = Connection::open(&path).unwrap();
        for (version, sql) in inklkunn_store::sqlite::MIGRATIONS {
            if *version <= 3 {
                conn.execute_batch(sql).unwrap();
            }
        }
        conn.execute(
            "INSERT INTO schema_meta (key, value) VALUES ('schema_version', '3')",
            [],
        )
        .unwrap();
    }
    assert_eq!(
        clear_access(&path, 7).unwrap(),
        AccessCleared {
            sessions: 0,
            tokens: 0,
            leases: 0
        }
    );
}
