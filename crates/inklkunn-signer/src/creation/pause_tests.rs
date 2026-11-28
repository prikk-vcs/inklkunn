#![allow(clippy::expect_used, clippy::unwrap_used)]
//! The pause of the creations (RFC 012 D-1): a backup holds it, and no wiki is made while it does.

use std::time::Instant;

use super::*;

fn layout(tag: &str) -> (RootLayout, PathBuf) {
    let dir = std::env::temp_dir().join(format!("inklkunn-pause-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    (RootLayout::new(&dir), dir)
}

#[test]
fn a_backup_pauses_the_creations_and_a_creation_that_runs_holds_the_backup_off() {
    let (l, dir) = layout("pause");
    let id = WikiId::new();
    // A creation that is running: the backup, asking, waits for it within its bound and is refused, saying why.
    let mark = CreationMark::begin(&l, &id).unwrap();
    let started = Instant::now();
    let err = CreationsPaused::begin(&l, Duration::from_millis(120)).unwrap_err();
    assert!(matches!(err, SignerError::Unavailable(_)), "{err:?}");
    assert!(
        started.elapsed() >= Duration::from_millis(100),
        "it waited its bound"
    );
    assert!(started.elapsed() < Duration::from_secs(5), "and no longer");
    mark.finish().unwrap();
    // With nothing running the backup pauses the creations, and a creation that begins meanwhile is refused and makes nothing.
    let paused = CreationsPaused::begin(&l, Duration::from_millis(120)).unwrap();
    let other = WikiId::new();
    let err = CreationMark::begin(&l, &other).unwrap_err();
    assert!(
        err.to_string().contains("a backup is running"),
        "the refusal says why: {err}"
    );
    assert!(!l.creation_mark(&other).exists(), "nothing was made");
    // A second backup is refused too, and the end of the first ends the pause.
    assert!(CreationsPaused::begin(&l, Duration::from_millis(60)).is_err());
    drop(paused);
    CreationMark::begin(&l, &other).unwrap().finish().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_swept_mark_does_not_hold_the_pause_off() {
    // The start-up sweep creates nothing, so a dead creation's mark held by the sweep never keeps a backup from pausing.
    let (l, dir) = layout("sweep");
    let id = WikiId::new();
    drop(CreationMark::begin(&l, &id).unwrap());
    let found = find_unfinished(&l).unwrap();
    assert_eq!(found.dead.len(), 1);
    let _paused = CreationsPaused::begin(&l, Duration::from_millis(60)).expect("the pause is free");
    drop(found);
    let _ = std::fs::remove_dir_all(&dir);
}
