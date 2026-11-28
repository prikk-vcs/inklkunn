#![allow(clippy::expect_used, clippy::unwrap_used)]
//! What a lock file's record says (a backup's word after the process id) and the shared lock the creations' pause uses.

use super::*;

fn dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!(
        "inklkunn-flock-label-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn a_backup_says_so_in_the_lock_record_and_an_ordinary_holder_does_not() {
    let d = dir("label");
    let path = d.join("w.lock");
    assert_eq!(
        recorded_label(&path),
        None,
        "no file, no label, and none is made"
    );
    assert!(!path.exists());
    let held = match try_exclusive_labelled(&path, Some(BACKUP_LABEL)).unwrap() {
        Acquired::Held(l) => l,
        Acquired::Busy { .. } => panic!("a free lock was busy"),
    };
    // The record is the id and the word; a reader that knows only the id still reads it.
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        format!("{} backup", std::process::id())
    );
    assert_eq!(recorded_label(&path).as_deref(), Some("backup"));
    match try_exclusive(&path).unwrap() {
        Acquired::Busy { holder } => assert_eq!(holder, Some(std::process::id())),
        Acquired::Held(_) => panic!("two holders at once"),
    }
    drop(held);
    // The next holder that names none writes the id alone. (A test thread that spawns a process at this moment holds a copy of the
    // dropped lock's descriptor until its `exec` closes it, so the lock can stay busy for a few milliseconds: wait for it.)
    let _next = (0..200)
        .find_map(|_| match try_exclusive(&path).unwrap() {
            Acquired::Held(l) => Some(l),
            Acquired::Busy { .. } => {
                std::thread::sleep(std::time::Duration::from_millis(10));
                None
            }
        })
        .expect("the lock is free once the dropped holder's descriptor is closed everywhere");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        std::process::id().to_string()
    );
    assert_eq!(recorded_label(&path), None);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_shared_lock_is_shared_and_keeps_the_exclusive_one_off_and_the_record_alone() {
    let d = dir("shared");
    let path = d.join("w.lock");
    let first = try_shared(&path).unwrap();
    let second = try_shared(&path).unwrap();
    assert!(matches!(first, Acquired::Held(_)) && matches!(second, Acquired::Held(_)));
    assert!(
        matches!(try_exclusive(&path).unwrap(), Acquired::Busy { .. }),
        "an exclusive lock waits for every shared holder"
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "",
        "a shared holder writes no record"
    );
    drop(first);
    drop(second);
    // (A sibling test's `fork` may hold a copy of a released descriptor for a moment: the grace is the module's own.)
    let exclusive = exclusive_within(&path, Duration::from_secs(5)).unwrap();
    assert!(matches!(exclusive, Acquired::Held(_)));
    assert!(
        matches!(try_shared(&path).unwrap(), Acquired::Busy { holder } if holder == Some(std::process::id())),
        "a shared lock is refused while the exclusive one is held, and says who holds it"
    );
    let _ = std::fs::remove_dir_all(&d);
}
