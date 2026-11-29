#![allow(clippy::expect_used, clippy::unwrap_used)]
//! A restore killed at each of its steps (RFC 012 D-3; the handoff's *a kill at each step*): the directories are as they were found,
//! or `.restoring/` is alone (or, once the move has begun, `.restoring/` and what its marker says was moved), `serve` and `backup`
//! refuse to start over it, and the next restore clears it first and does the whole of it.
//!
//! **A kill is stood in for by the observer stopping the restore at the step**: nothing after it runs and nothing is cleaned up,
//! exactly what a `SIGKILL` between two statements leaves. (A test of this crate may not start a process: the spawn gate allows
//! two files, and a real kill of a `restore` is the release rehearsal's.)

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

/// The steps a whole restore tells its observer, in order.
fn the_steps_of_a_restore(world: &World, archive: &Path) -> Vec<String> {
    let seen = std::sync::Mutex::new(Vec::new());
    let observe = |step: Step<'_>| {
        seen.lock().unwrap().push(format!("{step:?}"));
        ControlFlow::Continue(())
    };
    let (status, _, err) = restore_observed(&world.fresh("steps"), archive, &observe);
    assert_eq!(status, 0, "{err}");
    seen.into_inner().unwrap()
}

/// Restore, stopping at the `target`th step told (counting from 0).
fn killed_at(settings: &Settings, archive: &Path, target: usize) -> (i32, String) {
    let count = AtomicUsize::new(0);
    let observe = |_: Step<'_>| {
        if count.fetch_add(1, Ordering::SeqCst) == target {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    let (status, _, err) = restore_observed(settings, archive, &observe);
    (status, err)
}

fn serve_refuses(settings: &Settings, words: &str) {
    let web = crate::config::WebSettings {
        bind: "127.0.0.1:0".to_owned(),
        app_origin: "http://localhost:1".to_owned(),
        content_origin: "http://localhost:2".to_owned(),
        admission_budget_mib: 1024,
        admission_wait_ms: 2000,
        read: crate::config::ReadSettings::default(),
        trusted_proxies: Vec::new(),
        join: inklkunn_auth::JoinPolicy::Off,
        oidc: None,
        governance: inklkunn_core::governance::PlatformLimits::default(),
        appeals: inklkunn_core::appeal::AppealLimits::default(),
    };
    let refused = match crate::serve::prepare(
        settings,
        &web,
        inklkunn_core::IdentityAuthority::for_tests(),
    ) {
        Err(why) => why,
        Ok(_) => panic!("serve started over a restore that did not finish"),
    };
    assert!(refused.contains(words), "{refused}");
}

#[test]
fn a_restore_killed_at_each_step_leaves_the_directories_as_found_or_its_staging_alone_and_the_next_one_finishes()
 {
    let Some(world) = World::new("kill", &["alpha", "beta"]) else {
        return;
    };
    live_state(&world);
    let archive = world.backup_file("kill.tar");
    let steps = the_steps_of_a_restore(&world, &archive);
    // Every named step, and of the entries the first, one from the middle and the last before the manifest.
    let entries: Vec<usize> = steps
        .iter()
        .enumerate()
        .filter(|(_, s)| s.starts_with("EntryStaged"))
        .map(|(i, _)| i)
        .collect();
    assert!(entries.len() > 10, "{}", entries.len());
    let mut points: Vec<usize> = steps
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.starts_with("EntryStaged"))
        .map(|(i, _)| i)
        .collect();
    points.push(*entries.first().unwrap());
    points.push(*entries.get(entries.len() / 2).unwrap());
    points.push(*entries.get(entries.len() - 2).unwrap());
    points.sort_unstable();
    points.dedup();
    assert!(steps.iter().any(|s| s.starts_with("Moved")), "{steps:?}");
    let reference = world.fresh("reference");
    assert_eq!(restore_file(&reference, &archive).0, 0);
    let move_begins = steps.iter().position(|s| s == "MoveBegins").unwrap();
    for target in points {
        let name = steps.get(target).unwrap().clone();
        let fresh = world.fresh(&format!("kill-{target}"));
        let (status, err) = killed_at(&fresh, &archive, target);
        assert_eq!(status, 1, "{name}: {err}");
        assert!(err.contains("the restore was stopped"), "{name}: {err}");
        let top: Vec<String> = {
            let mut n: Vec<String> = std::fs::read_dir(&fresh.data_dir)
                .map(|d| {
                    d.flatten()
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default();
            n.sort();
            n
        };
        if name == "AllMoved" {
            // Stopped after the last rename, before the staging directory was removed: **nothing is lost**. The marker says everything
            // is in place, so `serve` and `backup` only finish the cleaning and go on, and what was moved is what a restore makes.
            let marker: Marker = serde_json::from_slice(
                &std::fs::read(fresh.data_dir.join(DIR).join(MARKER)).unwrap(),
            )
            .unwrap();
            assert!(marker.complete, "{marker:?}");
            assert_eq!(refuse_unfinished(&fresh.data_dir), Ok(()));
            assert!(!fresh.data_dir.join(DIR).exists());
            assert_eq!(
                tree(&fresh.wikis_root()),
                tree(&reference.wikis_root()),
                "{name}"
            );
            assert_eq!(tree(&fresh.key_dir), tree(&reference.key_dir), "{name}");
            serve_ok(&fresh);
            // A second restore into what is there is refused as any is, and takes nothing away.
            let (status, _, err) = restore_file(&fresh, &archive);
            assert_eq!(status, 1, "{err}");
            assert!(err.contains("is not empty"), "{err}");
            assert_eq!(
                tree(&fresh.wikis_root()),
                tree(&reference.wikis_root()),
                "{name}"
            );
            continue;
        }
        if name == "Begun" {
            // Killed before anything is written: the directories are as found, and `serve` has nothing to refuse over.
            assert!(top.is_empty(), "{name}: {top:?}");
            as_found(&fresh);
            assert_eq!(refuse_unfinished(&fresh.data_dir), Ok(()));
        } else if target <= move_begins {
            // Killed while reading or checking: `.restoring/` alone, and nothing outside it.
            assert_eq!(top, [DIR], "{name}: {top:?}");
            assert!(!fresh.key_dir.exists(), "{name}");
            assert!(refuse_unfinished(&fresh.data_dir).is_err(), "{name}");
            serve_refuses(
                &fresh,
                "a restore did not finish: run `inklkunn restore` again",
            );
        } else {
            // Killed while moving, or after: what was moved is named by the marker, and `.restoring/` is there to say so.
            assert!(top.contains(&DIR.to_owned()), "{name}: {top:?}");
            assert!(refuse_unfinished(&fresh.data_dir).is_err(), "{name}");
            serve_refuses(&fresh, ".restoring");
            let marker: Marker = serde_json::from_slice(
                &std::fs::read(fresh.data_dir.join(DIR).join(MARKER)).unwrap(),
            )
            .unwrap();
            assert!(
                !marker.data.is_empty() || marker.key_dir_whole,
                "{name}: {marker:?}"
            );
        }
        // A backup does not start over it either (a half-restored directory is not a backup).
        if name != "Begun" {
            let (status, _, err) = World::cli_over(
                &fresh,
                &[
                    "backup",
                    "--to",
                    world.tmp.0.join("over.tar").to_str().unwrap(),
                ],
            );
            assert_eq!(status, 1, "{name}: {err}");
            assert!(err.contains("a restore did not finish"), "{name}: {err}");
        }
        // The next restore clears it first, and does the whole of it: the same repositories, keys and store as a clean restore's.
        let (status, out, err) = restore_file(&fresh, &archive);
        assert_eq!(status, 0, "{name}: {err}");
        assert!(out.contains(SUMMARY_SENTENCE), "{name}: {out}");
        assert!(out.contains(ROLLBACK_SENTENCE), "{name}: {out}");
        assert_eq!(
            tree(&fresh.wikis_root()),
            tree(&reference.wikis_root()),
            "{name}"
        );
        assert_eq!(tree(&fresh.key_dir), tree(&reference.key_dir), "{name}");
        assert!(!fresh.data_dir.join(DIR).exists(), "{name}");
        let names: Vec<String> = {
            let mut n: Vec<String> = std::fs::read_dir(&fresh.data_dir)
                .unwrap()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            n.sort();
            n
        };
        assert_eq!(names, ["keys", "store.sqlite", "wikis"], "{name}");
        let count: i64 = rusqlite::Connection::open(fresh.store_path())
            .unwrap()
            .query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0, "{name}");
        serve_ok(&fresh);
    }
}

/// `serve` no longer refuses: it gets past the check of the data directory (and opens the store).
fn serve_ok(settings: &Settings) {
    assert_eq!(refuse_unfinished(&settings.data_dir), Ok(()));
    drop(SqliteStore::open(&settings.store_path()).unwrap());
}

#[test]
fn a_restore_that_is_refused_leaves_an_unfinished_one_as_it_was_and_the_next_good_one_replaces_it()
{
    let Some(world) = World::new("kill-moves", &["alpha"]) else {
        return;
    };
    let archive = world.backup_file("moves.tar");
    let reference = world.fresh("reference-moves");
    assert_eq!(restore_file(&reference, &archive).0, 0);
    let garbage = world.tmp.0.join("garbage.tar");
    std::fs::write(&garbage, vec![0x41_u8; 3000]).unwrap();
    let same_as_reference = |settings: &Settings, what: &str| {
        assert_eq!(
            tree(&settings.wikis_root()),
            tree(&reference.wikis_root()),
            "{what}"
        );
        assert_eq!(tree(&settings.key_dir), tree(&reference.key_dir), "{what}");
        assert!(!settings.data_dir.join(DIR).exists(), "{what}");
    };
    // Killed after the keys and the store were moved and before the wikis: the data directory holds them and `.restoring/`.
    let stop_at_store = |step: Step<'_>| match step {
        Step::Moved(name) if name == archive::STORE => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    };
    let fresh = world.fresh("partial");
    assert_eq!(restore_observed(&fresh, &archive, &stop_at_store).0, 1);
    assert!(fresh.store_path().is_file(), "the store was moved");
    assert!(!fresh.wikis_root().exists(), "and the wikis were not");
    // A restore of an archive that is refused: **nothing the unfinished one moved is touched**, and it is still unfinished.
    let before = std::fs::read(fresh.store_path()).unwrap();
    let (status, _, err) = restore_file(&fresh, &garbage);
    assert_eq!(status, 1);
    assert!(err.contains("cut short or cannot be read"), "{err}");
    assert_eq!(
        std::fs::read(fresh.store_path()).unwrap(),
        before,
        "the moved store is as it was"
    );
    assert!(fresh.key_dir.is_dir(), "the moved keys are as they were");
    let marker: Marker =
        serde_json::from_slice(&std::fs::read(fresh.data_dir.join(DIR).join(MARKER)).unwrap())
            .unwrap();
    assert!(
        !marker.complete && marker.key_dir_whole && marker.data == [archive::STORE, archive::WIKIS],
        "{marker:?}"
    );
    assert!(!fresh.data_dir.join(DIR).join(PREVIOUS).exists());
    assert!(refuse_unfinished(&fresh.data_dir).is_err());
    // The next good archive replaces what was moved, and the result is a restore's.
    let (status, _, err) = restore_file(&fresh, &archive);
    assert_eq!(status, 0, "{err}");
    same_as_reference(&fresh, "after a refusal");
    // Killed again, after what the first one moved was removed and before the next move: nothing is left half of either.
    let again = world.fresh("partial-again");
    assert_eq!(restore_observed(&again, &archive, &stop_at_store).0, 1);
    let stop_cleared = |step: Step<'_>| match step {
        Step::LeftoverCleared => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    };
    assert_eq!(restore_observed(&again, &archive, &stop_cleared).0, 1);
    assert!(
        !again.store_path().exists(),
        "what the first one moved is gone"
    );
    assert!(refuse_unfinished(&again.data_dir).is_err());
    assert_eq!(restore_file(&again, &archive).0, 0);
    same_as_reference(&again, "after a second kill");
    // Killed while the keys were being moved into a key directory that was there: its marker names the files, and a refusal leaves them.
    let mut present = world.fresh("partial-keys");
    present.key_dir = world.tmp.0.join("keys-partial");
    std::fs::create_dir_all(&present.key_dir).unwrap();
    let observe = |step: Step<'_>| match step {
        Step::Moved(name) if name.ends_with(".key.json") => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    };
    assert_eq!(restore_observed(&present, &archive, &observe).0, 1);
    assert_eq!(
        std::fs::read_dir(&present.key_dir).unwrap().count(),
        1,
        "one record was moved"
    );
    assert_eq!(restore_file(&present, &garbage).0, 1);
    assert_eq!(
        std::fs::read_dir(&present.key_dir).unwrap().count(),
        1,
        "a refusal leaves it"
    );
    assert_eq!(restore_file(&present, &archive).0, 0);
    assert_eq!(tree(&present.key_dir), tree(&reference.key_dir));
    // A data directory that was not there is not left behind by a refusal.
    let absent = world.fresh("absent");
    assert!(!absent.data_dir.exists());
    let (status, _, _) = restore_file(&absent, &garbage);
    assert_eq!(status, 1);
    assert!(
        !absent.data_dir.exists(),
        "the refusal made a directory it did not clean up"
    );
}
