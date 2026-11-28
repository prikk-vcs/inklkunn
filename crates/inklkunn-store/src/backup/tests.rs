#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;

/// What `inklkunn status` reads a running server's store with cannot write: not a table, not a row, and the facts are the same.
#[test]
fn the_facts_can_be_read_by_a_connection_that_cannot_write() {
    let dir = std::env::temp_dir().join(format!("inklkunn-backup-readonly-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("store.sqlite");
    drop(crate::SqliteStore::open(&path).unwrap());
    let conn = open_read_only(&path).unwrap();
    assert!(
        conn.execute("CREATE TABLE planted (x INTEGER)", [])
            .is_err(),
        "a read-only connection writes nothing"
    );
    let read_only = read_facts_read_only(&path).unwrap();
    assert_eq!(read_only, read_facts(&path).unwrap());
    // A file that is not there is not made.
    assert!(read_facts_read_only(&dir.join("absent.sqlite")).is_err());
    assert!(!dir.join("absent.sqlite").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A store at rest is opened without making a side file, wherever it is: a path with a space, a percent sign, a question mark or a
/// hash in it is the path, and not a URI's own punctuation.
#[test]
fn a_store_at_rest_is_read_without_a_side_file_whatever_its_path_holds() {
    let dir = std::env::temp_dir().join(format!("inklkunn-readonly-uri-{}", std::process::id()));
    let odd = dir.join("a b%20c?d#e");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&odd).unwrap();
    let path = odd.join("store.sqlite");
    drop(crate::SqliteStore::open(&path).unwrap());
    let before: Vec<_> = std::fs::read_dir(&odd)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(read_facts_read_only(&path).unwrap().wikis.len(), 0);
    let after: Vec<_> = std::fs::read_dir(&odd)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(before, after, "no -wal, no -shm");
    assert_eq!(
        immutable_uri(Path::new("/d/a b%?#.sqlite")).unwrap(),
        "file:/d/a%20b%25%3F%23.sqlite?immutable=1"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_connection_here_is_opened_with_trusted_schema_off_and_makes_nothing() {
    let dir = std::env::temp_dir().join(format!("inklkunn-backup-open-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // A file that is not there is not made.
    assert!(open(&dir.join("absent.sqlite")).is_err());
    assert!(!dir.join("absent.sqlite").exists());
    // A store, opened as a restore opens it: with the setting that keeps a file's own triggers and views from running with more
    // rights than a query's.
    let path = dir.join("store.sqlite");
    drop(crate::SqliteStore::open(&path).unwrap());
    let conn = open(&path).unwrap();
    let trusted: i64 = conn
        .query_row("PRAGMA trusted_schema", [], |r| r.get(0))
        .unwrap();
    assert_eq!(trusted, 0, "trusted_schema is off");
    let _ = std::fs::remove_dir_all(&dir);
}
