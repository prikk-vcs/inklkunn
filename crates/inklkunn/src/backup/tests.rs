#![allow(clippy::expect_used, clippy::unwrap_used)]
//! `inklkunn backup` (RFC 012 D-1, D-2; acceptance criterion 2), on a real prikk, a real key store and a real store. Every test that
//! needs prikk prints `skipping: prikk not on PATH` and returns without it.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use inklkunn_core::{
    BackupAuthenticator, BusyWhy, CreationsPaused, LeaseConfig, LeaseError, Purpose, WikiLeases,
    WriteLeases,
};
use inklkunn_store::{AcceptanceStore, Verification, VerificationState, WikiId, WikiStore};

use super::testing::{SECRET, World, ids, now, read_tar, tree};
use super::*;
use crate::cli;

mod copy_check;
mod hardening;
mod refusals;
mod stalled;

fn run_with(
    world: &World,
    to: Destination,
    observe: &dyn Fn(Step<'_>),
    bound: Duration,
) -> (i32, Vec<u8>, String) {
    let run = Run {
        out_is_terminal: false,
        observe,
        lease_bound: bound,
        free_space: None,
        max_entries: archive::MAX_ENTRIES,
        stdout_file: None,
    };
    let args = Args { to, config: None };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = execute(&args, &world.settings, now(), &run, &mut out, &mut err);
    (status, out, String::from_utf8_lossy(&err).into_owned())
}

fn nothing(_: Step<'_>) {}

fn backup_to(world: &World, name: &str) -> (i32, PathBuf, String) {
    let to = world.tmp.0.join(name);
    let (status, _, err) = run_with(world, Destination::File(to.clone()), &nothing, LEASE_BOUND);
    (status, to, err)
}

/// What a write of the server's, which meets the wiki's lease, is told: nothing (it took the lease) or why the wiki was not free.
fn server_write(world: &World, wiki: &WikiId) -> Result<(), BusyWhy> {
    let store: Arc<dyn AcceptanceStore> = Arc::new(world.store());
    let leases = WikiLeases::new(
        WriteLeases::new(world.layout()),
        store,
        "test-server",
        LeaseConfig {
            max_wait: Duration::from_millis(150),
            ..LeaseConfig::default()
        },
    );
    match leases.acquire(wiki, Purpose::System, None) {
        Ok(_) => Ok(()),
        Err(LeaseError::Busy(busy)) => Err(busy.why),
        Err(other) => panic!("{other}"),
    }
}

fn staging_directories(world: &World) -> Vec<String> {
    std::fs::read_dir(&world.settings.data_dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(stage::PREFIX))
        .collect()
}

/// The largest file under `dir`: what a test damages to make a repository that does not verify.
fn largest_file(dir: &Path) -> PathBuf {
    let mut best: Option<(u64, PathBuf)> = None;
    let mut pending = vec![dir.to_path_buf()];
    while let Some(d) = pending.pop() {
        for entry in std::fs::read_dir(&d).unwrap().flatten() {
            let meta = std::fs::symlink_metadata(entry.path()).unwrap();
            if meta.is_dir() {
                pending.push(entry.path());
            } else if meta.is_file() && best.as_ref().is_none_or(|(size, _)| meta.len() > *size) {
                best = Some((meta.len(), entry.path()));
            }
        }
    }
    best.expect("a file").1
}

/// Damage a file so that no honest copy of it is what it was: its first bytes are overwritten.
fn damage(path: &Path) {
    let mut bytes = std::fs::read(path).unwrap();
    for b in bytes.iter_mut().take(64) {
        *b ^= 0xff;
    }
    std::fs::write(path, bytes).unwrap();
}

fn manifest_of(to: &Path) -> Manifest {
    let entries = read_tar(to);
    let last = entries.last().expect("an entry");
    assert_eq!(last.0, archive::MANIFEST, "the manifest is the last entry");
    let auth = BackupAuthenticator::open(
        &std::path::PathBuf::from(to)
            .parent()
            .unwrap()
            .join("operator.secret"),
    )
    .unwrap();
    archive::open_signed(&last.3, &auth).expect("an authentic manifest")
}

#[test]
fn a_backup_to_a_file_is_one_owner_only_archive_of_the_whole_state_that_holds_no_secret() {
    let Some(world) = World::new("full", &["alpha", "beta"]) else {
        return;
    };
    // What a data directory also holds, and a backup must not: the server's own status, a staging directory of nobody's, the lock
    // files and marks beside the repositories (they are not a repository), and the secret's own bytes (it is outside, by design).
    std::fs::write(
        world.settings.data_dir.join("status.json"),
        "{\"counters\":1}",
    )
    .unwrap();
    let (status, to, err) = backup_to(&world, "backup.tar");
    assert_eq!(status, 0, "{err}");
    assert_eq!(
        std::fs::metadata(&to).unwrap().permissions().mode() & 0o777,
        0o600,
        "owner-readable only"
    );
    // The one line, word for word, once.
    assert_eq!(err.matches(WARNING).count(), 1, "{err}");
    assert!(err.contains("backed up 2 wiki(s)"), "{err}");
    // The entries: the store, the keys, the repositories by path; the manifest last; regular files and directories only.
    let entries = read_tar(&to);
    let names: Vec<&str> = entries.iter().map(|e| e.0.as_str()).collect();
    assert_eq!(names.first(), Some(&"store.sqlite"));
    assert_eq!(names.last(), Some(&"manifest.json"));
    let group = |name: &str| name.split('/').next().unwrap_or("").to_owned();
    let order: Vec<String> = names.iter().map(|n| group(n)).collect();
    let mut deduped = order.clone();
    deduped.dedup();
    assert_eq!(deduped, ["store.sqlite", "keys", "wikis", "manifest.json"]);
    let mut sorted_wikis: Vec<&str> = names
        .iter()
        .copied()
        .filter(|n| n.starts_with("wikis"))
        .collect();
    let in_order = sorted_wikis.clone();
    sorted_wikis.sort_unstable();
    assert_eq!(in_order, sorted_wikis, "each by path");
    for (name, kind, _, bytes) in &entries {
        assert!(
            matches!(kind, tar::EntryType::Regular | tar::EntryType::Directory),
            "{name}: {kind:?}"
        );
        for banned in [
            "status.json",
            "operator.secret",
            ".backup-",
            ".lock",
            ".creating",
            ".scratch",
        ] {
            assert!(!name.contains(banned), "{name} is in the backup");
        }
        assert!(
            !bytes.windows(SECRET.len()).any(|w| w == SECRET.as_bytes()),
            "the secret's bytes are in {name}"
        );
    }
    assert!(!names.iter().any(|n| n.contains("status")));
    // The keys: the header and a record per wiki, as sealed records.
    let key_names: Vec<&&str> = names.iter().filter(|n| n.starts_with("keys/")).collect();
    assert_eq!(key_names.len(), 3, "{key_names:?}");
    // The manifest is authentic, names every entry with the bytes' SHA-256, and says each wiki.
    let manifest = manifest_of(&to);
    assert_eq!(manifest.format, archive::FORMAT);
    assert_eq!(
        manifest.schema_version,
        inklkunn_store::sqlite::SCHEMA_VERSION
    );
    assert_eq!(manifest.inklkunn, env!("CARGO_PKG_VERSION"));
    assert!(
        manifest.prikk.chars().any(|c| c.is_ascii_digit()),
        "{}",
        manifest.prikk
    );
    assert!(manifest.created_at > 1_700_000_000);
    let listed: Vec<&str> = manifest.entries.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(
        listed,
        names.split_last().unwrap().1,
        "the manifest names what the archive holds, in its order"
    );
    for (entry, (_, _, mode, bytes)) in manifest.entries.iter().zip(&entries) {
        assert_eq!(entry.mode, *mode & 0o777);
        if entry.kind == Kind::File {
            assert_eq!(entry.size, bytes.len() as u64);
            assert_eq!(
                entry.sha256.as_deref(),
                Some(
                    stage::hash_reader(&mut bytes.as_slice())
                        .unwrap()
                        .1
                        .as_str()
                )
            );
        }
    }
    let wanted: Vec<String> = ids(&world).iter().map(ToString::to_string).collect();
    let said: Vec<String> = manifest.wikis.iter().map(|w| w.id.clone()).collect();
    assert_eq!(said, wanted);
    for wiki in &manifest.wikis {
        assert_eq!(wiki.state, State::Verified);
        assert!(wiki.findings.is_empty());
        assert!(
            wiki.tip.as_deref().is_some_and(|t| t.len() == 64),
            "{:?}",
            wiki.tip
        );
        assert!(wiki.format.is_some());
    }
    // An exact copy: every file of a repository is in the archive with the bytes it has now.
    let archived: std::collections::BTreeMap<&str, &Vec<u8>> = entries
        .iter()
        .filter(|e| e.1 == tar::EntryType::Regular)
        .map(|e| (e.0.as_str(), &e.3))
        .collect();
    let wikis_dir = world.settings.wikis_root();
    let live = tree(&wikis_dir);
    for (rel, bytes) in &live {
        let Some(bytes) = bytes else { continue };
        let Some(name) = rel
            .split_once('/')
            .filter(|(_, rest)| WikiId::parse(rest.split('/').next().unwrap_or("")).is_some())
            .map(|_| format!("wikis/{rel}"))
        else {
            continue;
        };
        assert_eq!(archived.get(name.as_str()), Some(&bytes), "{name}");
    }
    // Nothing is left behind.
    assert!(staging_directories(&world).is_empty());
}

#[test]
fn each_backup_has_an_id_of_its_own_that_the_manifest_holds_and_the_last_line_says() {
    let Some(world) = World::new("backup-id", &["alpha"]) else {
        return;
    };
    let (status, first, err_first) = backup_to(&world, "first.tar");
    assert_eq!(status, 0, "{err_first}");
    let (status, second, err_second) = backup_to(&world, "second.tar");
    assert_eq!(status, 0, "{err_second}");
    let (one, two) = (
        manifest_of(&first).backup_id,
        manifest_of(&second).backup_id,
    );
    // N-9: 128 random bits as 32 hex digits; two backups of one state still differ; the last line of what the backup says is its id.
    assert!(archive::is_backup_id(&one) && archive::is_backup_id(&two));
    assert_ne!(one, two, "two backups share an id");
    for (err, id) in [(&err_first, &one), (&err_second, &two)] {
        assert_eq!(
            err.lines().last(),
            Some(format!("backup id: {id}").as_str()),
            "{err}"
        );
    }
}

#[test]
fn a_write_that_meets_a_backups_lease_is_told_it_is_a_backup_and_each_lease_ends_when_its_wiki_is_copied()
 {
    let Some(world) = World::new("order", &["alpha", "beta"]) else {
        return;
    };
    let [a, b] = ids(&world).try_into().unwrap();
    let pid = std::process::id();
    let seen: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let backed_up = BusyWhy::BackedUp { holder: Some(pid) };
    let observe = |step: Step<'_>| match step {
        Step::LeasesTaken | Step::StoreCopied(_) => {
            // Every wiki's lease is held, in this process's own way: a write meeting it says it is a backup.
            for id in [&a, &b] {
                assert_eq!(server_write(&world, id), Err(backed_up.clone()), "{step:?}");
            }
            // The record: the process id, and the word that says its holder is a backup. No column is added by it.
            assert_eq!(
                std::fs::read_to_string(world.layout().lock_file(&a)).unwrap(),
                format!("{pid} backup")
            );
            seen.lock()
                .unwrap()
                .push(format!("{step:?}").split('(').next().unwrap().to_owned());
        }
        Step::WikiCopied(id) => {
            // Released at once, wiki by wiki: this one is free, and the next is not.
            assert_eq!(server_write(&world, id), Ok(()), "{id} was copied");
            if *id == a {
                assert_eq!(server_write(&world, &b), Err(backed_up.clone()));
            }
            seen.lock().unwrap().push(format!("copied {id}"));
        }
        Step::Staged(_) | Step::Verified | Step::ArchiveStarted => {
            // With no lease held, writes are free again while prikk checks the copies and the archive is written.
            for id in [&a, &b] {
                assert_eq!(server_write(&world, id), Ok(()), "{step:?}");
            }
            seen.lock()
                .unwrap()
                .push(format!("{step:?}").split('(').next().unwrap().to_owned());
        }
        _ => {}
    };
    let (status, _, err) = run_with(
        &world,
        Destination::File(world.tmp.0.join("order.tar")),
        &observe,
        LEASE_BOUND,
    );
    assert_eq!(status, 0, "{err}");
    let seen = seen.into_inner().unwrap();
    assert_eq!(
        seen,
        [
            "LeasesTaken".to_owned(),
            "StoreCopied".to_owned(),
            format!("copied {a}"),
            format!("copied {b}"),
            "Staged".to_owned(),
            "Verified".to_owned(),
            "ArchiveStarted".to_owned(),
        ]
    );
}

#[test]
fn the_wikis_are_listed_from_the_snapshot_and_not_from_an_earlier_read() {
    let Some(world) = World::new("snapshot-list", &["alpha"]) else {
        return;
    };
    // What the creations' pause prevents, done by hand at the moment it would matter: a wiki's record appears (with its repository,
    // as a finished creation leaves it) after the leases were taken and before the store was copied.
    let extra = world.cli(&["wiki", "create", "gamma", "--name", "gamma"]);
    assert_eq!(extra.0, 0, "{}", extra.2);
    let store_path = world.settings.store_path();
    let gamma = world
        .store()
        .list()
        .unwrap()
        .into_iter()
        .find(|w| w.slug.as_str() == "gamma")
        .unwrap();
    // Take `gamma`'s record out for now, so that the backup's first reads do not see it, and put it back during the copy.
    let rows = {
        let conn = rusqlite::Connection::open(&store_path).unwrap();
        conn.execute_batch("PRAGMA foreign_keys=OFF").unwrap();
        let sql = "SELECT * FROM wikis WHERE id = ?1";
        let columns: Vec<String> = {
            let statement = conn.prepare(sql).unwrap();
            statement.column_names().map(str::to_owned).collect()
        };
        let values: Vec<rusqlite::types::Value> = conn
            .query_row(sql, [gamma.id.as_str()], |r| {
                (0..columns.len())
                    .map(|i| r.get(i))
                    .collect::<Result<Vec<_>, _>>()
            })
            .unwrap();
        conn.execute("DELETE FROM wikis WHERE id = ?1", [gamma.id.as_str()])
            .unwrap();
        (columns, values)
    };
    let restore_record = || {
        let conn = rusqlite::Connection::open(&store_path).unwrap();
        let marks = vec!["?"; rows.0.len()].join(",");
        conn.execute(
            &format!("INSERT INTO wikis ({}) VALUES ({marks})", rows.0.join(",")),
            rusqlite::params_from_iter(rows.1.iter()),
        )
        .unwrap();
    };
    let done = Mutex::new(false);
    let observe = |step: Step<'_>| {
        if let Step::LeasesTaken = step {
            restore_record();
            *done.lock().unwrap() = true;
        }
    };
    let (status, out, err) = run_with(
        &world,
        Destination::File(world.tmp.0.join("late.tar")),
        &observe,
        LEASE_BOUND,
    );
    assert!(*done.lock().unwrap());
    assert_eq!(status, 0, "{err}{}", out.len());
    // The snapshot has the wiki, so the backup has it: its repository is in the archive, named by the manifest.
    let manifest = manifest_of(&world.tmp.0.join("late.tar"));
    let mut said: Vec<&str> = manifest.wikis.iter().map(|w| w.slug.as_str()).collect();
    said.sort_unstable();
    assert_eq!(said, ["alpha", "gamma"]);
}

#[test]
fn a_lease_that_is_not_free_within_the_bound_refuses_naming_the_wiki_and_what_holds_it() {
    let Some(world) = World::new("bound", &["alpha", "beta"]) else {
        return;
    };
    let [a, b] = ids(&world).try_into().unwrap();
    // The server holds `beta` (an acceptance, say): the lock and its record, as the service takes them.
    let store: Arc<dyn AcceptanceStore> = Arc::new(world.store());
    let server = WikiLeases::new(
        WriteLeases::new(world.layout()),
        store,
        "inklkunn-serve-4242",
        LeaseConfig::default(),
    );
    let held = server.acquire(&b, Purpose::Acceptance, None).unwrap();
    let paused = Mutex::new(false);
    let observe = |step: Step<'_>| {
        if let Step::CreationsPaused = step {
            *paused.lock().unwrap() = true;
        }
        assert!(
            !matches!(step, Step::LeasesTaken | Step::StoreCopied(_)),
            "{step:?}"
        );
    };
    let started = Instant::now();
    let (status, out, err) = run_with(
        &world,
        Destination::File(world.tmp.0.join("never.tar")),
        &observe,
        Duration::from_secs(1),
    );
    let waited = started.elapsed();
    assert_eq!(status, 1, "{err}");
    assert!(out.is_empty());
    assert!(*paused.lock().unwrap());
    assert!(
        waited >= Duration::from_secs(1) && waited < Duration::from_secs(20),
        "{waited:?}"
    );
    let sentence = err
        .lines()
        .find(|l| l.starts_with("inklkunn: wiki"))
        .unwrap_or_else(|| panic!("{err}"));
    // The wiki, by name and id; the bound; what holds it, by the lock's holder and by the lease record's.
    assert!(
        sentence.contains("`beta`") && sentence.contains(b.as_str()),
        "{sentence}"
    );
    assert!(sentence.contains("not free within 1 seconds"), "{sentence}");
    assert!(
        sentence.contains(&format!("process {}", std::process::id())),
        "{sentence}"
    );
    assert!(
        sentence.contains("inklkunn-serve-4242@") && sentence.contains("`acceptance`"),
        "{sentence}"
    );
    assert!(
        sentence.contains("every lease taken was released"),
        "{sentence}"
    );
    // Every other wiki is writable again, the creations are not paused, nothing was made.
    assert_eq!(server_write(&world, &a), Ok(()));
    CreationsPaused::begin(&world.layout(), Duration::from_millis(100)).expect("the pause is free");
    assert!(!world.tmp.0.join("never.tar").exists());
    assert!(staging_directories(&world).is_empty());
    // The holder lets go: the same backup is made.
    drop(held);
    let (status, _, err) = backup_to(&world, "now.tar");
    assert_eq!(status, 0, "{err}");
}

#[test]
fn the_bound_is_thirty_seconds_and_a_whole_one() {
    assert_eq!(LEASE_BOUND, Duration::from_secs(30));
    assert_eq!(Run::production(false).lease_bound, Duration::from_secs(30));
}

#[test]
fn a_wiki_flagged_before_the_backup_is_backed_up_as_it_is_and_a_sound_wiki_that_fails_refuses_the_backup()
 {
    let Some(world) = World::new("flagged", &["alpha", "beta"]) else {
        return;
    };
    let [a, b] = ids(&world).try_into().unwrap();
    let victim = largest_file(&world.repo(world.wikis.first().unwrap()).join(".prikk"));
    damage(&victim);
    // The wiki is sound as far as the store knows: the copy fails where the wiki was sound, and the backup is refused as a whole.
    let (status, to, err) = backup_to(&world, "sound.tar");
    assert_eq!(status, 1, "{err}");
    assert!(
        err.contains("`alpha`")
            && (err.contains("does not verify") || err.contains("could not be checked")),
        "{err}"
    );
    assert!(err.contains("nothing was backed up"), "{err}");
    assert!(!to.exists(), "no archive is left");
    assert!(staging_directories(&world).is_empty());
    // Flagged (as the verification page does when the check fails): the backup is made, as it is, with its findings.
    world
        .store()
        .set_verification(
            &a,
            Verification {
                state: VerificationState::Failed,
                at: Some(now()),
            },
        )
        .unwrap();
    let (status, to, err) = backup_to(&world, "flagged.tar");
    assert_eq!(status, 0, "{err}");
    assert!(
        err.contains("wiki `alpha`") && err.contains("is flagged and was backed up as it is"),
        "{err}"
    );
    let manifest = manifest_of(&to);
    let alpha = manifest.wikis.iter().find(|w| w.id == a.as_str()).unwrap();
    let beta = manifest.wikis.iter().find(|w| w.id == b.as_str()).unwrap();
    assert_eq!(alpha.state, State::Flagged);
    assert!(
        alpha
            .findings
            .iter()
            .any(|f| f == "recorded: verification failed"),
        "{:?}",
        alpha.findings
    );
    assert!(alpha.findings.len() >= 2, "{:?}", alpha.findings);
    assert_eq!((beta.state, beta.findings.len()), (State::Verified, 0));
    // The damaged file is in the archive as it was, damage and all: a backup of a flagged wiki is the wiki.
    let rel = victim.strip_prefix(world.settings.wikis_root()).unwrap();
    let archived = read_tar(&to)
        .into_iter()
        .find(|e| e.0 == format!("wikis/{}", rel.display()))
        .expect("the damaged file");
    assert_eq!(archived.3, std::fs::read(&victim).unwrap());
}

#[test]
fn a_staged_copy_corrupted_between_the_copy_and_the_check_refuses_the_backup() {
    let Some(world) = World::new("corrupt", &["alpha"]) else {
        return;
    };
    let id = ids(&world).remove(0);
    // A repository's file damaged after it was copied: prikk, asked about the copy, says it is not the wiki.
    let observe = |step: Step<'_>| {
        if let Step::Staged(stage) = step {
            let shard = id.shard();
            damage(&largest_file(
                &stage.join(format!("wikis/{shard}/{id}/.prikk")),
            ));
        }
    };
    let (status, out, err) = run_with(
        &world,
        Destination::File(world.tmp.0.join("corrupt.tar")),
        &observe,
        LEASE_BOUND,
    );
    assert_eq!(status, 1, "{err}");
    assert!(out.is_empty());
    assert!(
        err.contains("`alpha`") && err.contains("nothing was backed up"),
        "{err}"
    );
    assert!(!world.tmp.0.join("corrupt.tar").exists());
    assert!(staging_directories(&world).is_empty());
}

#[test]
fn a_staged_file_changed_after_it_was_hashed_is_caught_as_the_archive_is_written() {
    let Some(world) = World::new("changed", &["alpha"]) else {
        return;
    };
    // The store's snapshot is not a repository, so prikk does not look at it: the archive's own check does. The file is changed after
    // the copy hashed it and before it is written.
    let observe = |step: Step<'_>| {
        if let Step::ArchiveStarted = step {
            // (No stage path is given here: the staging directory is the one `.backup-*` in the data directory.)
            let stage = std::fs::read_dir(&world.settings.data_dir)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .find(|p| {
                    p.file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with(".backup-"))
                })
                .unwrap();
            let store = stage.join("store.sqlite");
            let mut bytes = std::fs::read(&store).unwrap();
            *bytes.last_mut().unwrap() ^= 0xff;
            std::fs::write(&store, bytes).unwrap();
        }
    };
    let to = world.tmp.0.join("changed.tar");
    let (status, _, err) = run_with(&world, Destination::File(to.clone()), &observe, LEASE_BOUND);
    assert_eq!(status, 1, "{err}");
    assert!(
        err.contains("a staged copy changed after it was copied (store.sqlite)"),
        "{err}"
    );
    assert!(!to.exists(), "the archive made so far is removed");
    assert!(staging_directories(&world).is_empty());
}

#[test]
fn a_start_removes_the_staging_directory_a_killed_backup_left_and_leaves_a_running_ones() {
    let Some(world) = World::new("sweep", &["alpha"]) else {
        return;
    };
    let dead = world.settings.data_dir.join(".backup-deadbeefdeadbeef");
    std::fs::create_dir(&dead).unwrap();
    std::fs::write(dead.join(".lock"), "").unwrap();
    std::fs::write(dead.join("store.sqlite"), "a copy of the store").unwrap();
    let (status, _, err) = backup_to(&world, "swept.tar");
    assert_eq!(status, 0, "{err}");
    assert!(!dead.exists());
    assert!(err.contains("removed a staging directory a backup that was killed left behind (.backup-deadbeefdeadbeef)"), "{err}");
}

#[test]
fn the_key_records_are_copied_as_sealed_and_a_missing_one_is_said_and_does_not_stop_the_backup() {
    let Some(world) = World::new("keys", &["alpha", "beta"]) else {
        return;
    };
    let [a, _] = ids(&world).try_into().unwrap();
    let record = world.settings.key_dir.join(format!("{a}.key.json"));
    let sealed = std::fs::read(&record).unwrap();
    // As sealed: the archive's bytes are the record's, byte for byte.
    let (status, to, err) = backup_to(&world, "keys.tar");
    assert_eq!(status, 0, "{err}");
    let archived = read_tar(&to)
        .into_iter()
        .find(|e| e.0 == format!("keys/{a}.key.json"))
        .unwrap();
    assert_eq!(archived.3, sealed);
    assert_eq!(archived.2 & 0o777, 0o600);
    // A record gone: said, with the way back (KEYS.md); the repository is still the thing to keep.
    std::fs::remove_file(&record).unwrap();
    let (status, to, err) = backup_to(&world, "no-record.tar");
    assert_eq!(status, 0, "{err}");
    assert!(
        err.contains("the key records of wiki `alpha`") && err.contains("KEYS.md"),
        "{err}"
    );
    assert!(
        !read_tar(&to)
            .iter()
            .any(|e| e.0 == format!("keys/{a}.key.json"))
    );
}

#[test]
fn the_command_line_is_parsed_as_it_says() {
    assert_eq!(
        parse(&["--to", "x.tar"]),
        Ok(Args {
            to: Destination::File("x.tar".into()),
            config: None
        })
    );
    assert_eq!(
        parse(&["--to", "-", "--config", "c"]),
        Ok(Args {
            to: Destination::Stdout,
            config: Some("c".to_owned())
        })
    );
    for bad in [
        vec![],
        vec!["--to"],
        vec!["--to", ""],
        vec!["--to", "a", "--to", "b"],
        vec!["--from", "x"],
        vec!["--to", "a", "extra"],
        vec!["--config", "c"],
    ] {
        assert!(parse(&bad).is_err(), "{bad:?}");
    }
}
