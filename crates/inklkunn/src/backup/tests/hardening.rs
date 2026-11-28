#![allow(clippy::expect_used, clippy::unwrap_used)]
//! What an independent read of `backup` found (O13 follow-up): a backup that could not be restored is never made, standard output that is
//! a file is a destination too, the key directory is kept off what the commands move and wipe, the creations are free once the copies are
//! made, and no command works over a restore that did not finish.

use std::ffi::OsString;
use std::os::unix::fs::{PermissionsExt, symlink};

use super::*;

fn settings_in(root: &Path) -> Settings {
    let data = root.join("data");
    std::fs::create_dir_all(&data).unwrap();
    Settings {
        key_dir: data.join("keys"),
        data_dir: data,
        secret_file: root.join("operator.secret"),
        seed_dir: root.join("seeds"),
        prikk: OsString::from("prikk"),
        dev_unconfined: true,
    }
}

fn scratch(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("inklkunn-hardening-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn the_key_directory_is_kept_off_what_the_commands_move_wipe_or_copy() {
    let root = scratch("keydir");
    let s = settings_in(&root);
    let data = s.data_dir.clone();
    symlink(data.join("wikis"), root.join("link-to-wikis")).unwrap();
    std::fs::create_dir_all(data.join("wikis")).unwrap();
    for (keys, words) in [
        (data.clone(), "is the data directory itself"),
        (root.clone(), "holds the data directory"),
        (data.join(".restoring"), "staging directory of a restore"),
        (
            data.join(".restoring/inner"),
            "staging directory of a restore",
        ),
        (data.join("wikis"), "the wikis' directory"),
        (data.join("wikis/ab"), "the wikis' directory"),
        (root.join("link-to-wikis"), "the wikis' directory"),
        (data.join("../data/wikis"), "the wikis' directory"),
        (data.join("store.sqlite"), "the store"),
        (data.join("store.sqlite-wal"), "the store's journal"),
        (
            data.join(".backup-0123456789abcdef"),
            "staging directory of a backup",
        ),
        (
            data.join(".backup-0123456789abcdef/keys"),
            "staging directory of a backup",
        ),
    ] {
        let mut settings = s.clone();
        settings.key_dir = keys.clone();
        let refused = check_key_dir(&settings).unwrap_err();
        assert!(refused.contains(words), "{}: {refused}", keys.display());
        assert!(refused.contains("INKLKUNN_KEY_DIR"), "{refused}");
    }
    for keys in [
        data.join("keys"),
        data.join("keys/inner"),
        root.join("keys-elsewhere"),
        data.join("wikisx"),
        data.join(".restoringx"),
        data.join("store.sqlitex"),
    ] {
        let mut settings = s.clone();
        settings.key_dir = keys.clone();
        assert_eq!(check_key_dir(&settings), Ok(()), "{}", keys.display());
    }
    let _ = std::fs::remove_dir_all(&root);
}

fn stdout_file(root: &Path, name: &str, mode: u32) -> StdoutFile {
    let path = root.join(name);
    std::fs::write(&path, b"").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    StdoutFile {
        path: Some(path.clone()),
        file: std::fs::OpenOptions::new().write(true).open(&path).unwrap(),
    }
}

fn mode_of(file: &StdoutFile) -> u32 {
    file.file.metadata().unwrap().permissions().mode() & 0o777
}

#[test]
fn standard_output_that_is_a_file_is_a_destination_too_owner_only_and_never_inside_what_it_protects()
 {
    let root = scratch("stdout");
    let s = settings_in(&root);
    let outside = root.join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    let with = |file: StdoutFile| Run::production(false).with_stdout_file(Some(file));
    // A redirect the way a shell makes one (0644): made owner-only before a byte is written, and said.
    let readable = stdout_file(&outside, "backup.tar", 0o644);
    let run = with(readable);
    let mut err = Vec::new();
    secure_stdout_file(&Destination::Stdout, &s, &run, &mut err).unwrap();
    assert_eq!(mode_of(run.stdout_file.as_ref().unwrap()), 0o600);
    let said = String::from_utf8(err).unwrap();
    assert!(
        said.contains("mode 644") && said.contains("owner-only (0600)"),
        "{said}"
    );
    // Already owner-only: nothing is said and nothing changes.
    let private = stdout_file(&outside, "private.tar", 0o600);
    let run = with(private);
    let mut err = Vec::new();
    secure_stdout_file(&Destination::Stdout, &s, &run, &mut err).unwrap();
    assert!(err.is_empty());
    assert_eq!(mode_of(run.stdout_file.as_ref().unwrap()), 0o600);
    // Group-readable counts: any bit for anyone but the owner.
    let group = stdout_file(&outside, "group.tar", 0o640);
    let run = with(group);
    secure_stdout_file(&Destination::Stdout, &s, &run, &mut Vec::new()).unwrap();
    assert_eq!(mode_of(run.stdout_file.as_ref().unwrap()), 0o600);
    // Inside the data directory, or the key directory (here a directory of its own): refused like `--to FILE`, and its mode is not touched.
    let mut apart = s.clone();
    apart.key_dir = root.join("keys-apart");
    for (settings, inside, what) in [
        (&s, s.data_dir.clone(), "the data directory"),
        (&apart, apart.key_dir.clone(), "the key directory"),
    ] {
        std::fs::create_dir_all(&inside).unwrap();
        let file = stdout_file(&inside, "backup.tar", 0o644);
        let run = with(file);
        let refused =
            secure_stdout_file(&Destination::Stdout, settings, &run, &mut Vec::new()).unwrap_err();
        assert!(refused.contains(&format!("inside {what}")), "{refused}");
        assert_eq!(mode_of(run.stdout_file.as_ref().unwrap()), 0o644);
    }
    // A file name is the destination's own business: only standard output is looked at, and only when it is a file.
    let other = stdout_file(&outside, "other.tar", 0o644);
    let run = with(other);
    secure_stdout_file(
        &Destination::File(outside.join("named.tar")),
        &s,
        &run,
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(mode_of(run.stdout_file.as_ref().unwrap()), 0o644);
    secure_stdout_file(
        &Destination::Stdout,
        &s,
        &Run::production(false),
        &mut Vec::new(),
    )
    .unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

/// `restore` of `archive` into fresh directories under the world's secret.
fn restore_into_fresh(world: &World, tag: &str, archive: &Path) -> (i32, String, String) {
    let fresh = world.fresh(tag);
    let args = crate::restore::Args {
        from: crate::restore::Source::File(archive.to_path_buf()),
        config: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = crate::restore::execute(
        &args,
        &fresh,
        now(),
        &crate::restore::Run::production(),
        &mut std::io::empty(),
        &mut out,
        &mut err,
    );
    (
        status,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn env_of(s: &Settings) -> std::collections::HashMap<&'static str, OsString> {
    World::env_of(s)
}

#[test]
fn no_command_works_over_a_restore_that_did_not_finish_and_one_that_did_is_settled_first() {
    let root = scratch("commands");
    let s = settings_in(&root);
    std::fs::write(&s.secret_file, "a-secret-that-is-long-enough-0123").unwrap();
    let staging = s.data_dir.join(".restoring");
    std::fs::create_dir(&staging).unwrap();
    let env = env_of(&s);
    let run = |args: &[&str]| {
        let argv: Vec<String> = std::iter::once("--dev-unconfined")
            .chain(args.iter().copied())
            .map(str::to_owned)
            .collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = cli::run(&argv, &|k| env.get(k).cloned(), now(), &mut out, &mut err);
        (status, String::from_utf8_lossy(&err).into_owned())
    };
    for args in [
        &["wiki", "create", "handbook", "--name", "Handbook"][..],
        &["wiki", "keys", "status", "handbook"],
        &["wiki", "export", "handbook", "--bundle", "/tmp/never"],
        &["account", "disable", "nobody"],
        &["audit", "export"],
        &["backup", "--to", "/tmp/never.tar"],
    ] {
        let (status, err) = run(args);
        assert_eq!(status, 1, "{args:?}: {err}");
        assert!(
            err.contains("a restore did not finish: run `inklkunn restore` again"),
            "{args:?}: {err}"
        );
    }
    assert!(staging.is_dir(), "nothing was touched");
    // A restore that was stopped after its last rename is complete: the commands only finish its cleaning, and go on.
    std::fs::write(
        staging.join("RESTORING"),
        br#"{"version":1,"data":[],"key_dir_whole":false,"key_files":[],"complete":true}"#,
    )
    .unwrap();
    let (status, err) = run(&["audit", "export"]);
    assert_eq!(status, 1);
    assert!(err.contains("there is no store at"), "{err}");
    assert!(
        !staging.exists(),
        "the staging directory of a complete restore was removed"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_backup_never_makes_an_archive_a_restore_would_refuse() {
    let Some(world) = World::new("restorable", &["alpha"]) else {
        return;
    };
    let repo = world.repo(world.wikis.first().unwrap());
    let to = world.tmp.0.join("never.tar");
    // A name that is not UTF-8 (a lossy conversion would rename it), and a directory named with a line break and a control sequence:
    // each refused naming it **safely**, with nothing written, as the restore would refuse the archive.
    for (name, as_directory, words) in [
        (&b"caf\xe9.md"[..], false, "not plain text"),
        (&b"caf\xe9"[..], true, "not plain text"),
        (
            &b"line\nbreak\x1b[31m"[..],
            true,
            "a name a backup cannot keep",
        ),
    ] {
        use std::os::unix::ffi::OsStrExt;
        let odd = repo.join(std::ffi::OsStr::from_bytes(name));
        if as_directory {
            std::fs::create_dir(&odd).unwrap();
            std::fs::write(odd.join("inside.md"), "x").unwrap();
        } else {
            std::fs::write(&odd, "x").unwrap();
        }
        let (status, _, err) =
            run_with(&world, Destination::File(to.clone()), &nothing, LEASE_BOUND);
        assert_eq!(status, 1, "{err}");
        assert!(err.contains(words), "{err}");
        assert!(
            !err.contains('\u{fffd}') && !err.contains('\x1b'),
            "{err:?}"
        );
        assert!(
            !err.contains("line\nbreak"),
            "the name is shown escaped, not as it is: {err:?}"
        );
        assert!(!to.exists(), "no archive");
        assert!(staging_directories(&world).is_empty());
        if as_directory {
            std::fs::remove_dir_all(&odd).unwrap();
        } else {
            std::fs::remove_file(&odd).unwrap();
        }
    }
    // The manifest is judged by the restore's own judge before the archive is made: more entries than may be listed is refused.
    let run = Run {
        max_entries: 5,
        ..Run::production(false)
    };
    let args = Args {
        to: Destination::File(to.clone()),
        config: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = execute(&args, &world.settings, now(), &run, &mut out, &mut err);
    let err = String::from_utf8(err).unwrap();
    assert_eq!(status, 1, "{err}");
    assert!(
        err.contains("would be refused by a restore")
            && err.contains("more entries")
            && err.contains("nothing was backed up"),
        "{err}"
    );
    assert!(!to.exists() && out.is_empty());
    assert!(staging_directories(&world).is_empty());
    // And the same wiki, with nothing odd in it, is backed up and restores.
    let (status, archive, err) = backup_to(&world, "fine.tar");
    assert_eq!(status, 0, "{err}");
    let (status, _, err) = restore_into_fresh(&world, "restorable", &archive);
    assert_eq!(status, 0, "{err}");
}

#[test]
fn the_creations_are_paused_while_the_wikis_are_copied_and_free_as_soon_as_the_copies_are_made() {
    let Some(world) = World::new("pause", &["alpha", "beta"]) else {
        return;
    };
    let layout = world.layout();
    let seen = Mutex::new(Vec::new());
    let observe = |step: Step<'_>| match step {
        Step::LeasesTaken | Step::StoreCopied(_) => {
            let paused = CreationsPaused::begin(&layout, Duration::from_millis(60)).is_err();
            seen.lock().unwrap().push((
                format!("{step:?}").chars().take(6).collect::<String>(),
                paused,
            ));
        }
        Step::Staged(_) | Step::Verified | Step::ArchiveStarted => {
            // Nothing after the copies needs the pause: a creation (the same lock) is free while prikk checks and the archive streams.
            let free = CreationsPaused::begin(&layout, Duration::from_millis(60)).is_ok();
            seen.lock().unwrap().push((
                format!("{step:?}").chars().take(6).collect::<String>(),
                !free,
            ));
        }
        _ => {}
    };
    let (status, _, err) = run_with(
        &world,
        Destination::File(world.tmp.0.join("pause.tar")),
        &observe,
        LEASE_BOUND,
    );
    assert_eq!(status, 0, "{err}");
    assert_eq!(
        seen.into_inner().unwrap(),
        [
            ("Leases".to_owned(), true),
            ("StoreC".to_owned(), true),
            ("Staged".to_owned(), false),
            ("Verifi".to_owned(), false),
            ("Archiv".to_owned(), false),
        ]
    );
}

#[test]
fn key_records_without_the_key_stores_header_are_backed_up_with_a_warning_and_a_restore_refuses_them()
 {
    let Some(world) = World::new("noheader", &["alpha"]) else {
        return;
    };
    std::fs::remove_file(world.settings.key_dir.join("store.json")).unwrap();
    let (status, archive, err) = backup_to(&world, "noheader.tar");
    assert_eq!(status, 0, "{err}");
    assert!(
        err.contains("the key store's header (store.json) is missing")
            && err.contains("will be refused"),
        "{err}"
    );
    let names: Vec<String> = read_tar(&archive).into_iter().map(|e| e.0).collect();
    assert!(
        names.iter().any(|n| n.ends_with(".key.json"))
            && !names.iter().any(|n| n == "keys/store.json")
    );
    let (status, out, err) = restore_into_fresh(&world, "noheader", &archive);
    assert_eq!(status, 1, "{out}{err}");
    assert!(
        err.contains("no key store header") && err.contains("nothing was restored"),
        "{err}"
    );
}

#[test]
fn a_redirect_of_standard_output_to_a_world_readable_file_is_made_owner_only_by_a_real_backup() {
    let Some(world) = World::new("redirect", &["alpha"]) else {
        return;
    };
    let outside = world.tmp.0.join("redirects");
    std::fs::create_dir_all(&outside).unwrap();
    let file = stdout_file(&outside, "backup.tar", 0o644);
    let run = Run::production(false).with_stdout_file(Some(file));
    let args = Args {
        to: Destination::Stdout,
        config: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = execute(&args, &world.settings, now(), &run, &mut out, &mut err);
    let err = String::from_utf8(err).unwrap();
    assert_eq!(status, 0, "{err}");
    assert_eq!(mode_of(run.stdout_file.as_ref().unwrap()), 0o600);
    assert!(err.contains("owner-only (0600)"), "{err}");
    // Into the data directory: refused before the leases are asked for.
    let inside = stdout_file(&world.settings.data_dir, "oops.tar", 0o600);
    let run = Run::production(false).with_stdout_file(Some(inside));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = execute(&args, &world.settings, now(), &run, &mut out, &mut err);
    assert_eq!(status, 1);
    assert!(
        String::from_utf8(err)
            .unwrap()
            .contains("inside the data directory")
    );
    assert!(out.is_empty() && staging_directories(&world).is_empty());
}

#[test]
fn a_backup_refuses_a_key_directory_it_would_copy_into_itself_before_anything_is_done() {
    let root = scratch("keydir-backup");
    let mut s = settings_in(&root);
    std::fs::write(&s.secret_file, "a-secret-that-is-long-enough-0123").unwrap();
    for keys in [
        s.data_dir.join("wikis"),
        s.data_dir.join(".restoring"),
        s.data_dir.clone(),
    ] {
        s.key_dir = keys.clone();
        let args = Args {
            to: Destination::File(root.join("never.tar")),
            config: None,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = execute(
            &args,
            &s,
            now(),
            &Run::production(false),
            &mut out,
            &mut err,
        );
        let err = String::from_utf8(err).unwrap();
        assert_eq!(status, 1, "{}: {err}", keys.display());
        assert!(err.contains("INKLKUNN_KEY_DIR"), "{err}");
        assert!(!root.join("never.tar").exists());
    }
    let _ = std::fs::remove_dir_all(&root);
}
