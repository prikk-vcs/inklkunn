#![allow(clippy::expect_used, clippy::unwrap_used)]
//! The staging directory: owner-only, held by its lock, refusing what a repository does not hold, and swept only when nobody holds it.

use std::os::unix::fs::{PermissionsExt, symlink};

use super::*;

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn dir(tag: &str) -> Dir {
    let p = std::env::temp_dir().join(format!("inklkunn-stage-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    Dir(p)
}

fn sha(bytes: &[u8]) -> String {
    archive::hex(&Sha256::digest(bytes))
}

fn mode_of(path: &Path) -> u32 {
    fs::metadata(path).unwrap().mode() & 0o7777
}

#[test]
fn a_staging_directory_is_owner_only_held_by_a_lock_and_gone_when_it_ends() {
    let d = dir("make");
    let stage = Stage::create(&d.0).unwrap();
    let name = stage
        .root()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(name.starts_with(PREFIX), "{name}");
    assert_eq!(
        stage.root().parent(),
        Some(d.0.as_path()),
        "inside the data directory"
    );
    assert_eq!(mode_of(stage.root()), 0o700);
    assert_eq!(mode_of(&stage.root().join(LOCK)), 0o600);
    // Two backups, two directories.
    let other = Stage::create(&d.0).unwrap();
    assert_ne!(stage.root(), other.root());
    let (a, b) = (stage.root().to_path_buf(), other.root().to_path_buf());
    // Dropped (a failure, say), the directory goes; removed, it goes too.
    drop(stage);
    assert!(!a.exists());
    other.remove().unwrap();
    assert!(!b.exists());
}

#[test]
fn a_tree_is_copied_hashed_as_it_is_read_with_its_modes_and_nothing_is_followed() {
    let d = dir("copy");
    let repo = d.0.join("repo");
    fs::create_dir_all(repo.join(".prikk/objects")).unwrap();
    fs::create_dir_all(repo.join("pages/sub")).unwrap();
    fs::write(repo.join(".prikk/FORMAT"), "8\n").unwrap();
    fs::write(repo.join(".prikk/objects/aa"), vec![7_u8; 200_000]).unwrap();
    fs::write(repo.join("pages/Help.md"), "# Help\n").unwrap();
    fs::write(repo.join("pages/sub/run.sh"), "#!/bin/sh\n").unwrap();
    fs::set_permissions(
        repo.join("pages/sub/run.sh"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    fs::set_permissions(
        repo.join("pages/Help.md"),
        fs::Permissions::from_mode(0o640),
    )
    .unwrap();
    fs::set_permissions(repo.join("pages/sub"), fs::Permissions::from_mode(0o750)).unwrap();
    let mut stage = Stage::create(&d.0).unwrap();
    stage.make_dir("wikis", 0o755, 0).unwrap();
    stage.copy_tree(&repo, "wikis/r").unwrap();
    let entries = stage.entries();
    let paths: Vec<&str> = entries.keys().map(String::as_str).collect();
    assert_eq!(
        paths,
        [
            "wikis",
            "wikis/r",
            "wikis/r/.prikk",
            "wikis/r/.prikk/FORMAT",
            "wikis/r/.prikk/objects",
            "wikis/r/.prikk/objects/aa",
            "wikis/r/pages",
            "wikis/r/pages/Help.md",
            "wikis/r/pages/sub",
            "wikis/r/pages/sub/run.sh",
        ]
    );
    let big = entries.get("wikis/r/.prikk/objects/aa").unwrap();
    assert_eq!((big.kind, big.size), (Kind::File, 200_000));
    assert_eq!(
        big.sha256.as_deref(),
        Some(sha(&vec![7_u8; 200_000]).as_str())
    );
    let help = entries.get("wikis/r/pages/Help.md").unwrap();
    assert_eq!(
        (help.mode, help.sha256.as_deref()),
        (0o640, Some(sha(b"# Help\n").as_str()))
    );
    // The modes are the source's, and a directory is recorded as it is while the staged one is private.
    assert_eq!(entries.get("wikis/r/pages/sub/run.sh").unwrap().mode, 0o755);
    assert_eq!(entries.get("wikis/r/pages/sub").unwrap().mode, 0o750);
    assert_eq!(entries.get("wikis/r/pages/sub").unwrap().kind, Kind::Dir);
    assert_eq!(entries.get("wikis/r/pages/sub").unwrap().sha256, None);
    assert_eq!(mode_of(&stage.path_of("wikis/r/pages/sub")), 0o700);
    // Every staged file is owner-only on disk, whatever its source's mode, and the bytes are the source's.
    assert_eq!(mode_of(&stage.path_of("wikis/r/pages/Help.md")), 0o600);
    assert_eq!(
        fs::read(stage.path_of("wikis/r/pages/Help.md")).unwrap(),
        b"# Help\n"
    );
    // The size the free-space check reads is the same sum.
    assert_eq!(tree_size(&repo, "repo").unwrap(), 2 + 200_000 + 7 + 10);
}

#[test]
fn a_link_a_fifo_or_a_socket_is_refused_naming_it_and_a_link_is_never_followed() {
    use std::os::unix::net::UnixListener;
    let d = dir("refuse");
    let outside = d.0.join("outside.txt");
    fs::write(&outside, "not the repository's").unwrap();
    type Make = Box<dyn Fn(&Path)>;
    let cases: Vec<(&str, Make)> = vec![
        (
            "a symbolic link",
            Box::new({
                let outside = outside.clone();
                move |p: &Path| symlink(&outside, p).unwrap()
            }),
        ),
        (
            "a symbolic link",
            Box::new(|p: &Path| symlink(".", p).unwrap()),
        ),
        (
            "a fifo",
            Box::new(|p: &Path| {
                rustix::fs::mknodat(
                    rustix::fs::CWD,
                    p,
                    rustix::fs::FileType::Fifo,
                    rustix::fs::Mode::from_bits_truncate(0o600),
                    0,
                )
                .unwrap();
            }),
        ),
        (
            "a socket",
            Box::new(|p: &Path| {
                let _ = UnixListener::bind(p).unwrap();
            }),
        ),
    ];
    for (n, (what, make)) in cases.iter().enumerate() {
        let repo = d.0.join(format!("repo{n}"));
        fs::create_dir_all(repo.join("pages")).unwrap();
        fs::write(repo.join("pages/ok.md"), "fine").unwrap();
        make(&repo.join("pages/odd"));
        let mut stage = Stage::create(&d.0).unwrap();
        stage.make_dir("wikis", 0o755, 0).unwrap();
        let refused = stage.copy_tree(&repo, "wikis/r").unwrap_err();
        assert_eq!(
            refused,
            CopyFault::NotPlain {
                path: "`wikis/r/pages/odd`".to_owned(),
                what
            },
            "{what}"
        );
        assert!(
            refused.to_string().contains("wikis/r/pages/odd"),
            "{refused}"
        );
        // The size check says the same before anything is held.
        assert_eq!(
            tree_size(&repo, "wikis").unwrap_err(),
            CopyFault::NotPlain {
                path: "`wikis/pages/odd`".to_owned(),
                what
            }
        );
        drop(stage);
    }
    // A source that is itself a link is not a directory to copy.
    let link = d.0.join("link");
    symlink(&d.0, &link).unwrap();
    let mut stage = Stage::create(&d.0).unwrap();
    assert!(matches!(
        stage.make_dir_like("x", &link),
        Err(CopyFault::NotPlain {
            what: "a symbolic link",
            ..
        })
    ));
    assert!(matches!(
        stage.copy_file(&link, "x"),
        Err(CopyFault::NotPlain {
            what: "a symbolic link",
            ..
        })
    ));
}

#[test]
fn a_file_swapped_for_a_link_between_the_check_and_the_open_is_not_followed() {
    // `copy_file` opens without following; a link in the place of the file refuses, whatever it points at.
    let d = dir("nofollow");
    let secret = d.0.join("target");
    fs::write(&secret, "somewhere else").unwrap();
    let link = d.0.join("file");
    symlink(&secret, &link).unwrap();
    assert!(open_nofollow(&link).is_err());
    assert!(open_nofollow(&secret).is_ok());
}

#[test]
fn only_a_staging_directory_nobody_holds_is_swept() {
    let d = dir("sweep");
    // Held by a backup running now: left alone.
    let live = Stage::create(&d.0).unwrap();
    // Killed (its lock is gone with it): a directory with a lock file nobody holds, and a copy of the store in it.
    let dead = d.0.join(format!("{PREFIX}deadbeefdeadbeef"));
    fs::create_dir(&dead).unwrap();
    fs::write(dead.join(LOCK), "").unwrap();
    fs::write(dead.join("store.sqlite"), "people's names").unwrap();
    // Being made, with no lock file yet: left alone while young, swept once old.
    let young = d.0.join(format!("{PREFIX}0000000000000001"));
    fs::create_dir(&young).unwrap();
    let old = d.0.join(format!("{PREFIX}0000000000000002"));
    fs::create_dir(&old).unwrap();
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    fs::File::open(&old)
        .unwrap()
        .set_modified(long_ago)
        .unwrap();
    // What is not a directory of a backup is never touched: a plain file, a link to a directory, other directories.
    fs::write(d.0.join(format!("{PREFIX}file")), "x").unwrap();
    let kept = d.0.join("kept");
    fs::create_dir(&kept).unwrap();
    symlink(&kept, d.0.join(format!("{PREFIX}link"))).unwrap();
    fs::create_dir(d.0.join("wikis")).unwrap();
    let now = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
    .unwrap();
    let removed = sweep_stale(&d.0, now);
    assert_eq!(
        removed,
        vec![
            format!("{PREFIX}0000000000000002"),
            format!("{PREFIX}deadbeefdeadbeef")
        ]
    );
    assert!(live.root().exists(), "a live backup's staging was swept");
    assert!(young.exists());
    assert!(
        kept.exists() && d.0.join("wikis").exists() && d.0.join(format!("{PREFIX}file")).exists()
    );
    assert!(!dead.exists() && !old.exists());
    // The live one, once its backup ends, is swept like any other.
    let name = live
        .root()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    drop(live);
    assert!(!d.0.join(&name).exists(), "the drop removed it");
}

#[test]
fn copying_counts_and_hashes_what_it_reads() {
    let mut out = Vec::new();
    let (n, digest) = copy_hashing(&mut &b"abc"[..], &mut out).unwrap();
    assert_eq!((n, out.as_slice()), (3, &b"abc"[..]));
    assert_eq!(digest, sha(b"abc"));
    assert_eq!(
        digest,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(hash_reader(&mut &b""[..]).unwrap().0, 0);
}

#[test]
fn a_name_that_is_not_plain_text_is_refused_for_a_directory_as_for_a_file_and_is_shown_safely() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let d = dir("hostile");
    // Not UTF-8: a lossy conversion would rename it, and the archive could not name what the repository holds.
    // A newline in a name: a control character, which the restore refuses, so the backup must not make it.
    let cases: [(&[u8], bool); 4] = [
        (b"caf\xe9", true),
        (b"caf\xe9", false),
        (b"line\nbreak\x1b[31m", true),
        (b"line\nbreak\x1b[31m", false),
    ];
    for (n, (name, as_directory)) in cases.into_iter().enumerate() {
        let repo = d.0.join(format!("repo{n}"));
        fs::create_dir_all(repo.join("pages")).unwrap();
        let odd = repo.join("pages").join(OsStr::from_bytes(name));
        if as_directory {
            fs::create_dir(&odd).unwrap();
            fs::write(odd.join("inside.md"), "x").unwrap();
        } else {
            fs::write(&odd, "x").unwrap();
        }
        let mut stage = Stage::create(&d.0).unwrap();
        stage.make_dir("wikis", 0o755, 0).unwrap();
        for refused in [
            stage.copy_tree(&repo, "wikis/r").unwrap_err(),
            tree_size(&repo, "wikis").unwrap_err(),
        ] {
            let said = refused.to_string();
            assert!(
                matches!(
                    refused,
                    CopyFault::NotPlain {
                        what: "a name that is not plain text" | "a name a backup cannot keep",
                        ..
                    }
                ),
                "{said}"
            );
            assert!(
                !said.contains('\n') && !said.contains('\x1b') && !said.contains('\u{fffd}'),
                "{said:?}"
            );
        }
    }
}
