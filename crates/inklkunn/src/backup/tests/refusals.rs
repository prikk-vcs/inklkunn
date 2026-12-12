#![allow(clippy::expect_used, clippy::unwrap_used)]
//! What a backup refuses before it holds anything: a destination it must not use, a terminal, too little room, a store it cannot
//! read as it is, a restore that did not finish, a secret it cannot use. Each leaves nothing behind.

use std::os::unix::fs::symlink;

use super::*;

/// A refusal: status 1, the words in `err`, nothing written to standard output, no staging directory, no lease held.
fn refused(world: &World, status: i32, out: &[u8], err: &str, words: &str) {
    assert_eq!(status, 1, "{err}");
    assert!(err.contains(words), "{err}");
    assert!(out.is_empty(), "something was written to standard output");
    assert!(staging_directories(world).is_empty());
    for id in ids(world) {
        assert_eq!(server_write(world, &id), Ok(()), "a lease is held");
    }
}

#[test]
fn an_existing_file_is_never_replaced_and_the_exclusive_open_is_what_decides() {
    let Some(world) = World::new("exists", &["alpha"]) else {
        return;
    };
    let to = world.tmp.0.join("taken.tar");
    std::fs::write(&to, "somebody's file").unwrap();
    let (status, out, err) = run_with(&world, Destination::File(to.clone()), &nothing, LEASE_BOUND);
    refused(&world, status, &out, &err, "exists already");
    assert_eq!(std::fs::read_to_string(&to).unwrap(), "somebody's file");
    // A link in its place, dangling or not, is a file that exists: nothing is written through it.
    let target = world.tmp.0.join("elsewhere");
    let link = world.tmp.0.join("link.tar");
    symlink(&target, &link).unwrap();
    let (status, out, err) = run_with(
        &world,
        Destination::File(link.clone()),
        &nothing,
        LEASE_BOUND,
    );
    refused(&world, status, &out, &err, "exists already");
    assert!(!target.exists(), "the backup wrote through a link");
    // A file made between the check and the opening (the late race) is not replaced either, and is not removed by the backup that
    // lost it: the exclusive open is the guard, the early check only a courtesy.
    let late = world.tmp.0.join("late.tar");
    let observe = |step: Step<'_>| {
        if let Step::Verified = step {
            std::fs::write(&late, "made in the meantime").unwrap();
        }
    };
    let (status, out, err) = run_with(
        &world,
        Destination::File(late.clone()),
        &observe,
        LEASE_BOUND,
    );
    refused(&world, status, &out, &err, "exists already");
    assert_eq!(
        std::fs::read_to_string(&late).unwrap(),
        "made in the meantime"
    );
}

#[test]
fn a_file_is_made_with_the_exclusive_open_and_owner_only_and_removed_when_the_backup_fails() {
    let Some(world) = World::new("made", &["alpha"]) else {
        return;
    };
    let to = world.tmp.0.join("made.tar");
    // The file exists, and is owner-only, while the archive is being written; a failure removes it.
    let seen = Mutex::new(None);
    let observe = |step: Step<'_>| {
        if let Step::ArchiveStarted = step {
            let meta = std::fs::metadata(&to).unwrap();
            *seen.lock().unwrap() = Some((meta.permissions().mode() & 0o777, meta.len()));
            // Break the backup now: the staged store goes missing, as a full disk or a failing one would.
            let stage = std::fs::read_dir(&world.settings.data_dir)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .find(|p| {
                    p.file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with(".backup-"))
                })
                .unwrap();
            std::fs::remove_file(stage.join("store.sqlite")).unwrap();
        }
    };
    let (status, _, err) = run_with(&world, Destination::File(to.clone()), &observe, LEASE_BOUND);
    assert_eq!(status, 1, "{err}");
    assert_eq!(*seen.lock().unwrap(), Some((0o600, 0)));
    assert!(!to.exists(), "a failed backup leaves no file");
    assert!(staging_directories(&world).is_empty());
}

#[test]
fn standard_output_that_is_a_terminal_is_refused_before_anything_is_done() {
    let Some(world) = World::new("terminal", &["alpha"]) else {
        return;
    };
    let run = Run {
        out_is_terminal: true,
        observe: &|step| panic!("something was done: {step:?}"),
        lease_bound: LEASE_BOUND,
        free_space: None,
        max_entries: archive::MAX_ENTRIES,
        stdout_file: None,
    };
    let args = Args {
        to: Destination::Stdout,
        config: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = execute(&args, &world.settings, now(), &run, &mut out, &mut err);
    let err = String::from_utf8(err).unwrap();
    refused(&world, status, &out, &err, "standard output is a terminal");
    // The line about encryption is said even so, and the same line says the same whether a file or a pipe is meant.
    assert_eq!(err.matches(WARNING).count(), 1);
    // Through the command line as the binary attaches it: the same.
    let env = World::env_of(&world.settings);
    let argv: Vec<String> = ["--dev-unconfined", "backup", "--to", "-"]
        .map(str::to_owned)
        .to_vec();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = cli::run_attached(
        &argv,
        &|k| env.get(k).cloned(),
        now(),
        &mut out,
        &mut err,
        &mut cli::Attached {
            out_is_terminal: true,
            input: &mut std::io::empty(),
            stdout_file: None,
        },
    );
    assert_eq!(status, 1);
    assert!(out.is_empty());
    assert!(
        String::from_utf8(err)
            .unwrap()
            .contains("standard output is a terminal")
    );
    // Not a terminal (a pipe): the archive goes to standard output, and only the archive.
    let (status, out, err) = run_with(&world, Destination::Stdout, &nothing, LEASE_BOUND);
    assert_eq!(status, 0, "{err}");
    let entries = {
        let path = world.tmp.0.join("piped.tar");
        std::fs::write(&path, &out).unwrap();
        read_tar(&path)
    };
    assert_eq!(entries.first().map(|e| e.0.as_str()), Some("store.sqlite"));
    assert_eq!(entries.last().map(|e| e.0.as_str()), Some("manifest.json"));
    assert!(err.contains("standard output"), "{err}");
}

#[test]
fn a_path_inside_the_data_directory_or_the_key_directory_is_refused() {
    let Some(world) = World::new("inside", &["alpha"]) else {
        return;
    };
    let data = world.settings.data_dir.clone();
    let keys = world.settings.key_dir.clone();
    let elsewhere_keys = world.tmp.0.join("elsewhere-keys");
    // A symbolic link to the data directory, and a path that goes up and down again, are inside too.
    let linked = world.tmp.0.join("linked");
    symlink(&data, &linked).unwrap();
    let wikis_dir = world.settings.wikis_root();
    for (to, words) in [
        (data.join("backup.tar"), "inside the data directory"),
        (
            data.join("wikis").join("x.tar"),
            "inside the data directory",
        ),
        (keys.join("backup.tar"), "inside the data directory"),
        (
            linked.join("through-a-link.tar"),
            "inside the data directory",
        ),
        (wikis_dir.join("../backup.tar"), "inside the data directory"),
    ] {
        let (status, out, err) =
            run_with(&world, Destination::File(to.clone()), &nothing, LEASE_BOUND);
        refused(&world, status, &out, &err, words);
        assert!(!to.exists() || to.is_dir(), "{}", to.display());
    }
    // A key directory of its own, outside the data directory: a path in it is refused for what it is.
    std::fs::create_dir(&elsewhere_keys).unwrap();
    let mut settings = world.settings.clone();
    settings.key_dir = elsewhere_keys.clone();
    let run = Run::production(false);
    let args = Args {
        to: Destination::File(elsewhere_keys.join("backup.tar")),
        config: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = execute(&args, &settings, now(), &run, &mut out, &mut err);
    let err = String::from_utf8(err).unwrap();
    assert_eq!(status, 1);
    assert!(err.contains("inside the key directory"), "{err}");
    // The directory the file is to be in must exist: a mistyped one is said, not made.
    let (status, out, err) = run_with(
        &world,
        Destination::File(world.tmp.0.join("no-such-directory/backup.tar")),
        &nothing,
        LEASE_BOUND,
    );
    refused(&world, status, &out, &err, "make it first");
    assert!(!world.tmp.0.join("no-such-directory").exists());
    // And a path beside the data directory is not inside it (a name that only begins like it).
    let near = world.tmp.0.join("data-near.tar");
    let (status, _, err) = run_with(
        &world,
        Destination::File(near.clone()),
        &nothing,
        LEASE_BOUND,
    );
    assert_eq!(status, 0, "{err}");
    assert!(near.is_file());
}

#[test]
fn too_little_room_refuses_naming_what_is_needed_and_what_is_free_before_anything_is_held() {
    let Some(world) = World::new("space", &["alpha", "beta"]) else {
        return;
    };
    let touched = Mutex::new(Vec::new());
    let observe = |step: Step<'_>| touched.lock().unwrap().push(format!("{step:?}"));
    let run = Run {
        out_is_terminal: false,
        observe: &observe,
        lease_bound: LEASE_BOUND,
        free_space: Some(1000),
        max_entries: archive::MAX_ENTRIES,
        stdout_file: None,
    };
    let args = Args {
        to: Destination::File(world.tmp.0.join("space.tar")),
        config: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = execute(&args, &world.settings, now(), &run, &mut out, &mut err);
    let err = String::from_utf8(err).unwrap();
    refused(&world, status, &out, &err, "1000 bytes are free");
    // Both numbers, and that nothing was held; the creations were never paused.
    assert!(err.contains("needs about"), "{err}");
    assert!(err.contains("nothing was held"), "{err}");
    assert_eq!(*touched.lock().unwrap(), vec!["Begun".to_owned()]);
    CreationsPaused::begin(&world.layout(), Duration::from_millis(100)).expect("not paused");
    assert!(!world.tmp.0.join("space.tar").exists());
    // The number it needs is the store and the repositories and the keys: it grows with the wiki, and the same room, said exactly
    // enough, is enough.
    let needed: u64 = {
        let text = err.split("needs about ").nth(1).unwrap();
        let number: String = text.chars().take_while(char::is_ascii_digit).collect();
        number.parse().unwrap()
    };
    assert!(needed > 0);
    let ok = Run {
        free_space: Some(u64::MAX / 2),
        ..Run::production(false)
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(
        execute(&args, &world.settings, now(), &ok, &mut out, &mut err),
        0
    );
}

#[test]
fn the_archive_is_counted_in_the_free_space_when_it_is_written_to_the_data_directorys_file_system()
{
    use std::os::unix::fs::MetadataExt;
    let Some(world) = World::new("space-archive", &["alpha", "beta"]) else {
        return;
    };
    // The figure the check measures, exactly: the staged copy.
    let facts = inklkunn_store::backup::read_facts(&world.settings.store_path()).unwrap();
    let needed = needed_bytes(&world.settings, &world.layout(), &facts).unwrap();
    assert!(needed > 0);
    let attempt = |to: Destination, free: u64| {
        let run = Run {
            free_space: Some(free),
            ..Run::production(false)
        };
        let args = Args { to, config: None };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = execute(&args, &world.settings, now(), &run, &mut out, &mut err);
        (status, out, String::from_utf8(err).unwrap())
    };
    // N-11: a file next to the data directory's file system (the test's own directory is on it) needs room for the copy **and** the
    // archive: room for the copy alone is refused, and the words say why; room for both is enough.
    let same = world.tmp.0.join("same-device.tar");
    let (status, out, err) = attempt(Destination::File(same.clone()), needed + 1);
    refused(&world, status, &out, &err, "on the same file system");
    assert!(err.contains("nothing was held"), "{err}");
    assert!(!same.exists());
    let (status, _, err) = attempt(Destination::File(same.clone()), needed * 2 - 1);
    assert_eq!(status, 1, "{err}");
    let (status, _, err) = attempt(Destination::File(same.clone()), needed * 2);
    assert_eq!(status, 0, "{err}");
    assert!(same.is_file());
    // Standard output is on no file system of the data directory's: room for the copy is enough, as before.
    let (status, out, err) = attempt(Destination::Stdout, needed + 1);
    assert_eq!(status, 0, "{err}");
    assert!(!out.is_empty());
    // A file on another file system is not counted twice (where the machine has one to offer: a tmpfs of its own).
    let data_device = std::fs::metadata(&world.settings.data_dir).unwrap().dev();
    let elsewhere = Path::new("/dev/shm");
    match std::fs::metadata(elsewhere) {
        Ok(meta) if meta.dev() != data_device && meta.is_dir() => {
            let to = elsewhere.join(format!("inklkunn-n11-{}.tar", std::process::id()));
            let (status, _, err) = attempt(Destination::File(to.clone()), needed + 1);
            let _ = std::fs::remove_file(&to);
            assert_eq!(status, 0, "{err}");
        }
        _ => eprintln!("note: no second file system at /dev/shm; the other-device case is not run"),
    }
}

#[test]
fn a_store_that_is_not_there_a_newer_store_an_unfinished_restore_and_an_unusable_secret_each_refuse()
 {
    let Some(world) = World::new("preconditions", &["alpha"]) else {
        return;
    };
    // A secret the key store would not read: refused before the store is looked at.
    let good_secret = std::fs::read(&world.settings.secret_file).unwrap();
    std::fs::write(&world.settings.secret_file, "short").unwrap();
    let (status, out, err) = run_with(&world, Destination::Stdout, &nothing, LEASE_BOUND);
    refused(&world, status, &out, &err, "shorter than 16 bytes");
    assert!(!err.contains("short\n"), "{err}");
    std::fs::write(&world.settings.secret_file, &good_secret).unwrap();
    // A restore that did not finish: a backup of a half-restored directory is not a backup.
    std::fs::create_dir(world.settings.data_dir.join(".restoring")).unwrap();
    let (status, out, err) = run_with(&world, Destination::Stdout, &nothing, LEASE_BOUND);
    assert_eq!(status, 1);
    assert!(out.is_empty());
    assert!(
        err.contains("a restore did not finish: run `inklkunn restore` again"),
        "{err}"
    );
    std::fs::remove_dir(world.settings.data_dir.join(".restoring")).unwrap();
    // A store of a newer schema than this build knows: refused, naming both, and it is not changed.
    let store = world.settings.store_path();
    let conn = rusqlite::Connection::open(&store).unwrap();
    conn.execute(
        "UPDATE schema_meta SET value = '99' WHERE key = 'schema_version'",
        [],
    )
    .unwrap();
    drop(conn);
    let (status, out, err) = run_with(&world, Destination::Stdout, &nothing, LEASE_BOUND);
    assert_eq!(status, 1, "{err}");
    assert!(out.is_empty());
    assert!(err.contains("99"), "{err}");
    assert!(
        err.contains(&inklkunn_store::sqlite::REMOVAL_VERSION.to_string()),
        "{err}"
    );
    assert!(staging_directories(&world).is_empty());
    let version: String = rusqlite::Connection::open(&store)
        .unwrap()
        .query_row(
            "SELECT value FROM schema_meta WHERE key = 'schema_version'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(version, "99", "the store was not touched");
    // No store at all: not a server's data directory.
    let bare = Settings {
        data_dir: world.tmp.0.join("bare"),
        key_dir: world.tmp.0.join("bare/keys"),
        ..world.settings.clone()
    };
    std::fs::create_dir(&bare.data_dir).unwrap();
    let run = Run::production(false);
    let args = Args {
        to: Destination::Stdout,
        config: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = execute(&args, &bare, now(), &run, &mut out, &mut err);
    assert_eq!(status, 1);
    assert!(out.is_empty());
    assert!(
        String::from_utf8(err)
            .unwrap()
            .contains("there is no store at"),
        "nothing to back up"
    );
}
