#![allow(clippy::expect_used, clippy::unwrap_used)]
//! A permanent removal's lease (RFC 013 D-11): its record, and its marker, say what holds the wiki, so that a write that meets either
//! says *maintenance*; **no other wiki is touched by it**.

use super::*;

fn leases(tag: &str) -> (std::path::PathBuf, RootLayout, Arc<WriteLeases>) {
    let dir = std::env::temp_dir().join(format!(
        "inklkunn-lease-removal-{}-{tag}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let root = RootLayout::new(dir.join("wikis"));
    (dir, root.clone(), WriteLeases::new(root))
}

#[test]
fn a_removals_lease_is_refused_to_a_write_as_maintenance_and_leaves_every_other_wiki_free() {
    let (dir, root, leases) = leases("one");
    let (wiki, other) = (WikiId::new(), WikiId::new());
    root.prepare(&wiki).unwrap();
    root.prepare(&other).unwrap();
    let removal = leases
        .try_acquire_for_removal(&wiki)
        .expect("the removal's lease");
    // A write of the same wiki, from another process's lock (a second `WriteLeases`): maintenance, not busy.
    let server = WriteLeases::new(root.clone());
    match server.try_acquire(&wiki) {
        Err(LeaseRefusal::Removing { holder }) => assert_eq!(holder, Some(std::process::id())),
        other => panic!("{other:?}"),
    }
    // Another wiki takes a write the whole time.
    let beside = server.try_acquire(&other).expect("another wiki is free");
    drop(beside);
    drop(removal);
    // The lock let go and no marker: free again.
    server.try_acquire(&wiki).expect("free again");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_standing_marker_refuses_every_write_of_its_wiki_with_no_lock_held_and_the_removal_itself_still_takes_the_lease()
 {
    let (dir, root, leases) = leases("marker");
    let (wiki, other) = (WikiId::new(), WikiId::new());
    root.prepare(&wiki).unwrap();
    root.prepare(&other).unwrap();
    std::fs::write(
        root.removal_marker(&wiki),
        "inklkunn-removal/1\nact a\nsince 1\n",
    )
    .unwrap();
    assert!(matches!(
        leases.try_acquire(&wiki),
        Err(LeaseRefusal::Removing { holder: None })
    ));
    // A backup meets it too, and is refused as a backup is not let in.
    assert!(matches!(
        leases.try_acquire_for_backup(&wiki),
        Err(LeaseRefusal::Removing { .. })
    ));
    // The run that wrote it holds the lease to finish.
    let removal = leases
        .try_acquire_for_removal(&wiki)
        .expect("the run's own lease");
    drop(removal);
    leases.try_acquire(&other).expect("another wiki is free");
    std::fs::remove_file(root.removal_marker(&wiki)).unwrap();
    leases
        .try_acquire(&wiki)
        .expect("free once the marker is gone");
    let _ = std::fs::remove_dir_all(&dir);
}
