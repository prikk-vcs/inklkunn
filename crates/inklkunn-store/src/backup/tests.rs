#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;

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
