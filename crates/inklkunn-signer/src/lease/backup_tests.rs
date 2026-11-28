#![allow(clippy::expect_used, clippy::unwrap_used)]
//! A backup's lease (RFC 012 D-1): its record says what holds the wiki, so that a write that meets it says so.

use super::*;

fn leases(tag: &str) -> (std::path::PathBuf, RootLayout, Arc<WriteLeases>) {
    let dir = std::env::temp_dir().join(format!(
        "inklkunn-lease-backup-{}-{tag}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let root = RootLayout::new(dir.join("wikis"));
    (dir, root.clone(), WriteLeases::new(root))
}

#[test]
fn a_backups_lease_is_refused_to_another_taker_as_a_backup_and_an_ordinary_one_is_not() {
    let (dir, root, leases) = leases("one");
    let wiki = WikiId::new();
    root.prepare(&wiki).unwrap();
    // The backup (this process, as the command line is) holds the wiki; a second `WriteLeases` over the same root stands for the
    // server, another process with a lock of its own to ask.
    let backup = leases
        .try_acquire_for_backup(&wiki)
        .expect("the backup's lease");
    let server = WriteLeases::new(root.clone());
    match server.try_acquire(&wiki) {
        Err(LeaseRefusal::BackedUp { holder }) => {
            assert_eq!(holder, Some(std::process::id()), "the holder it recorded");
        }
        other => panic!("{other:?}"),
    }
    // The server's turn was given back: once the backup lets go, a write is free to take the wiki.
    drop(backup);
    let ordinary = server.try_acquire(&wiki).expect("free again");
    // An ordinary holder is not a backup, whatever the file held before.
    match leases.try_acquire(&wiki) {
        Err(LeaseRefusal::OtherProcess { holder }) => {
            assert_eq!(holder, Some(std::process::id()));
        }
        other => panic!("{other:?}"),
    }
    drop(ordinary);
    let _ = std::fs::remove_dir_all(&dir);
}
