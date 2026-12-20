#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use super::crypto::{CryptoError, KdfParams, MasterKey};
use super::seeds::{DIR_PREFIX, fs_type_of};
use super::*;

const SECRET: &str = "correct horse battery staple, with a long tail 7731";
const AUTHOR_SEED: &str = "1d2dcc973fb1644d6970090b127e314a3935ce3b95b205671111111111111111\n";
const MAINTAINER_SEED: &str = "e998909328e4d1216c0e5ccf4b00141b32c6109498f04ba94a65cc61124ab687\n";

/// Cheap derivation costs: the tests exercise the logic, not the cost.
const CHEAP: KdfParams = KdfParams {
    m_cost_kib: 8,
    t_cost: 1,
    p_cost: 1,
};

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        // A test may leave a directory unwritable on purpose.
        fn open_up(p: &Path) {
            let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o700));
            if let Ok(entries) = std::fs::read_dir(p) {
                for e in entries.flatten() {
                    if e.path().is_dir() {
                        open_up(&e.path());
                    }
                }
            }
        }
        open_up(&self.0);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn temp(tag: &str) -> TempDir {
    let p = std::env::temp_dir().join(format!("inklkunn-keys-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("temp");
    TempDir(p)
}

fn secret() -> Secret {
    Secret::from_bytes(SECRET.as_bytes()).expect("secret")
}

fn store_in(dir: &Path) -> KeyStore {
    KeyStore::open_with(dir, &secret(), CHEAP).expect("key store")
}

fn meta(wiki: &WikiId) -> Meta {
    Meta {
        superseded: Vec::new(),
        retiring: None,
        rebuilt: Vec::new(),
        wiki: wiki.clone(),
        generation: 1,
        author_key_id: format!("inklkunn-{wiki}-author"),
        maintainer_key_id: format!("inklkunn-{wiki}-maintainer"),
        created_at: 1_700_000_000,
        rotated_at: None,
    }
}

fn seeds() -> Seeds {
    Seeds::new(AUTHOR_SEED.as_bytes(), MAINTAINER_SEED.as_bytes()).expect("seeds")
}

/// A directory of its own on the tmpfs, removed afterwards: the tests run in parallel, and a shared base
/// would let one test's seed directories show up in another's before-and-after listing.
struct ShmDir(PathBuf);

impl Drop for ShmDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A seed base on a real tmpfs (its own directory under `/dev/shm`), or `None` with a visible note on a
/// host that has no tmpfs there.
fn base(tag: &str) -> Option<(ShmDir, SeedBase)> {
    let dir = PathBuf::from("/dev/shm").join(format!("inklkunn-test-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    if std::fs::create_dir(&dir).is_err() {
        println!("skipping: no writable tmpfs at /dev/shm here");
        return None;
    }
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    }
    let guard = ShmDir(dir.clone());
    match SeedBase::tmpfs(&dir) {
        Ok(b) => Some((guard, b)),
        Err(e) => {
            println!("skipping: no tmpfs seed base at /dev/shm here ({e})");
            None
        }
    }
}

fn seed_dirs(base: &SeedBase) -> Vec<PathBuf> {
    std::fs::read_dir(base.path())
        .map(|it| {
            it.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with(DIR_PREFIX))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn mode(p: &Path) -> u32 {
    std::fs::metadata(p).expect("metadata").permissions().mode() & 0o777
}

// ---- the operator's secret ----

#[test]
fn a_secret_is_the_file_without_its_trailing_line_break() {
    let plain = Secret::from_bytes(SECRET.as_bytes()).unwrap();
    for ending in ["\n", "\r\n", "\n\n", "\r"] {
        let with = Secret::from_bytes(format!("{SECRET}{ending}").as_bytes()).unwrap();
        assert_eq!(with.0.as_slice(), plain.0.as_slice(), "{ending:?}");
    }
    // Only trailing line breaks go; a space is part of the secret.
    let spaced = Secret::from_bytes(format!("{SECRET} ").as_bytes()).unwrap();
    assert_ne!(spaced.0.as_slice(), plain.0.as_slice());
    // Bounds.
    assert!(matches!(
        Secret::from_bytes(b"short"),
        Err(KeyStoreError::Secret(_))
    ));
    assert!(matches!(
        Secret::from_bytes(&[b'x'; 15]),
        Err(KeyStoreError::Secret(_))
    ));
    assert!(Secret::from_bytes(&[b'x'; 16]).is_ok());
    assert!(Secret::from_bytes(&[b'x'; 1024]).is_ok());
    assert!(matches!(
        Secret::from_bytes(&[b'x'; 1025]),
        Err(KeyStoreError::Secret(_))
    ));
    assert!(matches!(
        Secret::from_bytes(b"\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n"),
        Err(KeyStoreError::Secret(_))
    ));
}

#[test]
fn a_secret_file_must_be_an_absolute_regular_file_and_a_link_is_followed() {
    let tmp = temp("secret-file");
    let file = tmp.0.join("secret");
    std::fs::write(&file, format!("{SECRET}\n")).unwrap();
    assert!(Secret::from_file(&file).is_ok());
    let link = tmp.0.join("link");
    std::os::unix::fs::symlink(&file, &link).unwrap();
    assert!(
        Secret::from_file(&link).is_ok(),
        "secret mounts are often links"
    );
    assert!(matches!(
        Secret::from_file(Path::new("relative/secret")),
        Err(KeyStoreError::Secret(_))
    ));
    assert!(matches!(
        Secret::from_file(&tmp.0.join("missing")),
        Err(KeyStoreError::Secret(_))
    ));
    assert!(matches!(
        Secret::from_file(&tmp.0),
        Err(KeyStoreError::Secret(_))
    ));
    std::fs::write(tmp.0.join("big"), vec![b'x'; 5000]).unwrap();
    assert!(matches!(
        Secret::from_file(&tmp.0.join("big")),
        Err(KeyStoreError::Secret(_))
    ));
}

// ---- the store and its header ----

#[test]
fn a_new_store_is_private_and_reopens_with_the_same_secret() {
    let tmp = temp("open");
    let dir = tmp.0.join("keys");
    let store = store_in(&dir);
    assert_eq!(mode(&dir), 0o700);
    assert_eq!(mode(&dir.join("store.json")), 0o600);
    let wiki = WikiId::new();
    store.create(&meta(&wiki), &seeds()).unwrap();
    drop(store);
    // The costs a new store is made with are recorded; a reopen uses the header's, not the caller's.
    let reopened = KeyStore::open_with(&dir, &secret(), KdfParams::DEFAULT).unwrap();
    assert_eq!(reopened.status(&wiki).unwrap(), meta(&wiki));
}

#[test]
fn a_wrong_secret_does_not_open_the_store_and_changes_nothing() {
    let tmp = temp("wrong");
    let dir = tmp.0.join("keys");
    let wiki = WikiId::new();
    store_in(&dir).create(&meta(&wiki), &seeds()).unwrap();
    let header_before = std::fs::read(dir.join("store.json")).unwrap();
    let record_before = std::fs::read(dir.join(format!("{wiki}.key.json"))).unwrap();
    let other = Secret::from_bytes(b"another secret entirely, also long").unwrap();
    assert_eq!(
        KeyStore::open_with(&dir, &other, CHEAP).err(),
        Some(KeyStoreError::Locked)
    );
    assert_eq!(
        std::fs::read(dir.join("store.json")).unwrap(),
        header_before
    );
    assert_eq!(
        std::fs::read(dir.join(format!("{wiki}.key.json"))).unwrap(),
        record_before
    );
    // The right secret still works afterwards.
    assert!(KeyStore::open_with(&dir, &secret(), CHEAP).is_ok());
}

#[test]
fn an_altered_header_is_refused_and_never_opens_with_the_right_secret() {
    let tmp = temp("header");
    let dir = tmp.0.join("keys");
    drop(store_in(&dir));
    let original = std::fs::read_to_string(dir.join("store.json")).unwrap();
    let edit = |from: &str, to: &str| -> String {
        assert!(original.contains(from), "{from}");
        original.replacen(from, to, 1)
    };
    let cases: Vec<(&str, String, bool)> = vec![
        // (what, header text, expect Locked (true) or a Header refusal (false))
        (
            "a different salt",
            edit("\"salt\": \"", "\"salt\": \"00"),
            false,
        ),
        (
            "a different time cost",
            edit("\"t_cost\": 1", "\"t_cost\": 2"),
            true,
        ),
        (
            "a different memory cost",
            edit("\"m_cost_kib\": 8", "\"m_cost_kib\": 16"),
            true,
        ),
        (
            "another format",
            edit("inklkunn-key-store/1", "inklkunn-key-store/2"),
            false,
        ),
        ("another kdf", edit("argon2id", "argon2i"), false),
        (
            "another version",
            edit("\"version\": 19", "\"version\": 16"),
            false,
        ),
        (
            "a memory cost beyond the bound",
            edit("\"m_cost_kib\": 8", "\"m_cost_kib\": 4194304"),
            false,
        ),
        (
            "a time cost beyond the bound",
            edit("\"t_cost\": 1", "\"t_cost\": 99"),
            false,
        ),
        (
            "an extra field",
            edit("\"format\"", "\"extra\": 1, \"format\""),
            false,
        ),
        ("not JSON", "not json at all".to_owned(), false),
        ("empty", String::new(), false),
    ];
    for (what, text, locked) in cases {
        std::fs::write(dir.join("store.json"), &text).unwrap();
        let r = KeyStore::open_with(&dir, &secret(), CHEAP);
        match (&r, locked) {
            (Err(KeyStoreError::Locked), true) => {}
            (Err(KeyStoreError::Header(_)), false) => {}
            (Err(KeyStoreError::Locked), false) => {} // an altered salt may also derive another key
            _ => panic!("{what}: {r:?}"),
        }
    }
    // Restore it and the store opens again.
    std::fs::write(dir.join("store.json"), &original).unwrap();
    assert!(KeyStore::open_with(&dir, &secret(), CHEAP).is_ok());
}

#[test]
fn a_directory_of_other_files_is_not_made_into_a_key_store() {
    let tmp = temp("foreign");
    let dir = tmp.0.join("keys");
    std::fs::create_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::write(dir.join("notes.txt"), "mine").unwrap();
    assert!(matches!(
        KeyStore::open_with(&dir, &secret(), CHEAP),
        Err(KeyStoreError::Header(_))
    ));
    assert!(
        !dir.join("store.json").exists(),
        "nothing was written into it"
    );
}

#[test]
fn the_key_directory_must_be_private_real_and_absolute() {
    let tmp = temp("dir");
    let open = tmp.0.join("open");
    std::fs::create_dir(&open).unwrap();
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(
        KeyStore::open_with(&open, &secret(), CHEAP),
        Err(KeyStoreError::Io(_, std::io::ErrorKind::PermissionDenied))
    ));
    let real = tmp.0.join("real");
    std::fs::create_dir(&real).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o700)).unwrap();
    let link = tmp.0.join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert!(matches!(
        KeyStore::open_with(&link, &secret(), CHEAP),
        Err(KeyStoreError::Io(_, _))
    ));
    assert!(matches!(
        KeyStore::open_with(Path::new("keys"), &secret(), CHEAP),
        Err(KeyStoreError::Io(_, _))
    ));
}

#[test]
fn two_processes_starting_on_a_new_directory_end_with_one_store() {
    let tmp = temp("race");
    let dir = tmp.0.join("keys");
    std::fs::create_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let dir = dir.clone();
            std::thread::spawn(move || KeyStore::open_with(&dir, &secret(), CHEAP).map(|_| ()))
        })
        .collect();
    for h in handles {
        assert_eq!(h.join().unwrap(), Ok(()));
    }
    // One header, and it opens for everyone.
    let wiki = WikiId::new();
    store_in(&dir).create(&meta(&wiki), &seeds()).unwrap();
    assert_eq!(store_in(&dir).status(&wiki).unwrap().wiki, wiki);
}

#[test]
fn opening_never_makes_a_store_and_names_the_path_it_did_not_find() {
    let tmp = temp("no-store");
    let missing = tmp.0.join("mistyped");
    let err = KeyStore::open(&missing, &secret()).unwrap_err();
    assert_eq!(err, KeyStoreError::NoStore(missing.clone()));
    assert!(
        err.to_string().contains(&*missing.to_string_lossy()),
        "{err}"
    );
    assert!(!missing.exists(), "opening made a directory");
    // An existing, private, empty directory is no store either, and stays empty.
    let empty = tmp.0.join("empty");
    std::fs::create_dir(&empty).unwrap();
    std::fs::set_permissions(&empty, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(
        KeyStore::open(&empty, &secret()).unwrap_err(),
        KeyStoreError::NoStore(empty.clone())
    );
    assert_eq!(std::fs::read_dir(&empty).unwrap().count(), 0);
    // Asked to create, the same call makes it, and then plain open finds it.
    KeyStore::create_or_open(&missing, &secret()).unwrap();
    assert!(KeyStore::open(&missing, &secret()).is_ok());
}

/// Follow-up F5 of handoff 002's corrections: a directory with files and no header is said to be exactly that.
#[test]
fn opening_a_directory_that_holds_files_but_no_header_says_so_and_changes_nothing() {
    let tmp = temp("files-no-header");
    let dir = tmp.0.join("something-else");
    std::fs::create_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::write(dir.join("notes.txt"), "not a key store").unwrap();
    let err = KeyStore::open(&dir, &secret()).unwrap_err();
    assert!(
        matches!(err, KeyStoreError::Header(why) if why.contains("holds files but no header")),
        "{err}"
    );
    let text = err.to_string();
    assert!(
        !text.contains("there is no key store") && !text.contains("check the key directory"),
        "{text}"
    );
    // Nothing was made or removed.
    let names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["notes.txt".to_owned()]);
    // The creation lock and a creator's temporary file are not content: such a directory is still "no store".
    let quiet = tmp.0.join("quiet");
    std::fs::create_dir(&quiet).unwrap();
    std::fs::set_permissions(&quiet, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::write(quiet.join(".create.lock"), "").unwrap();
    std::fs::write(quiet.join(".store.json.tmp-1"), "x").unwrap();
    assert_eq!(
        KeyStore::open(&quiet, &secret()).unwrap_err(),
        KeyStoreError::NoStore(quiet.clone())
    );
}

#[test]
fn a_second_creator_arriving_while_the_first_has_only_a_temporary_file_ends_with_the_one_store() {
    use std::sync::mpsc;
    use std::time::Duration;
    let tmp = temp("race-det");
    let dir = tmp.0.join("keys");
    std::fs::create_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let (go, arrive) = mpsc::channel::<()>();
    let second = {
        let dir = dir.clone();
        std::thread::spawn(move || {
            arrive.recv().unwrap();
            KeyStore::open_with(&dir, &secret(), CHEAP).map(|_| ())
        })
    };
    // The first creator, stopped with its temporary header written and not yet linked, lets the second one
    // start and gives it time to look at the directory.
    let first = KeyStore::open_inner(&dir, &secret(), CHEAP, Access::MayCreate, &|| {
        go.send(()).unwrap();
        std::thread::sleep(Duration::from_millis(300));
    });
    assert!(first.is_ok(), "{first:?}");
    assert_eq!(second.join().unwrap(), Ok(()));
    assert!(KeyStore::open_with(&dir, &secret(), CHEAP).is_ok());
    let headers = std::fs::read_dir(&dir)
        .unwrap()
        .filter(|e| e.as_ref().unwrap().file_name() == "store.json")
        .count();
    assert_eq!(headers, 1);
}

#[test]
fn a_temporary_file_left_by_a_crash_does_not_block_creation_but_foreign_files_still_do() {
    let tmp = temp("leftover");
    let dir = tmp.0.join("keys");
    std::fs::create_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::write(dir.join(".store.json.tmp-0123456789abcdef"), "half").unwrap();
    KeyStore::open_with(&dir, &secret(), CHEAP).expect("a crash's leftover blocked creation");
    assert!(
        !dir.join(".store.json.tmp-0123456789abcdef").exists(),
        "the leftover was kept"
    );
    // Something that is not this store's own is still a refusal, and is left alone.
    let other = tmp.0.join("other");
    std::fs::create_dir(&other).unwrap();
    std::fs::set_permissions(&other, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::write(other.join("notes.txt"), "mine").unwrap();
    assert!(matches!(
        KeyStore::open_with(&other, &secret(), CHEAP),
        Err(KeyStoreError::Header(_))
    ));
    assert_eq!(
        std::fs::read_to_string(other.join("notes.txt")).unwrap(),
        "mine"
    );
}

// ---- records ----

#[test]
fn a_record_holds_the_plain_facts_and_the_seeds_come_back_exactly_in_files() {
    let Some((_shm, base)) = base("a_record_holds_the_plain") else {
        return;
    };
    let tmp = temp("record");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    store.create(&meta(&wiki), &seeds()).unwrap();
    assert_eq!(store.status(&wiki).unwrap(), meta(&wiki));
    assert_eq!(store.wikis().unwrap(), vec![wiki.clone()]);
    // One role at a time: the author's directory holds the author seed and the variables for it, and nothing of
    // the maintainer (RFC 002 C-1a, C-1c).
    let (m, dir) = store.checkout(&wiki, &base, Role::Author).unwrap();
    assert_eq!(m, meta(&wiki));
    let env = dir.key_dir().env();
    let get = |env: &[(String, String)], k: &str| {
        env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
    };
    assert_eq!(
        get(&env, "PRIKK_AUTHOR_KEY_ID"),
        Some(format!("inklkunn-{wiki}-author"))
    );
    assert_eq!(
        env.len(),
        2,
        "prikk is told the id and the path, nothing else: {env:?}"
    );
    assert!(get(&env, "PRIKK_MAINTAINER_SEED_FILE").is_none());
    assert!(get(&env, "PRIKK_MAINTAINER_KEY_ID").is_none());
    let author = PathBuf::from(get(&env, "PRIKK_AUTHOR_SEED_FILE").unwrap());
    assert_eq!(std::fs::read_to_string(&author).unwrap(), AUTHOR_SEED);
    assert_eq!(mode(&author), 0o600);
    assert_eq!(mode(author.parent().unwrap()), 0o700);
    assert!(author.starts_with(base.path()));
    let files: Vec<_> = std::fs::read_dir(author.parent().unwrap())
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(
        files.len(),
        1,
        "the maintainer seed is in the author's directory: {files:?}"
    );
    dir.finish().unwrap();

    let (_, dir) = store.checkout(&wiki, &base, Role::Maintainer).unwrap();
    let env = dir.key_dir().env();
    assert_eq!(
        get(&env, "PRIKK_MAINTAINER_KEY_ID"),
        Some(format!("inklkunn-{wiki}-maintainer"))
    );
    assert_eq!(env.len(), 2, "{env:?}");
    assert!(get(&env, "PRIKK_AUTHOR_SEED_FILE").is_none());
    let maintainer = PathBuf::from(get(&env, "PRIKK_MAINTAINER_SEED_FILE").unwrap());
    assert_eq!(
        std::fs::read_to_string(&maintainer).unwrap(),
        MAINTAINER_SEED
    );
    assert_eq!(mode(&maintainer), 0o600);
    dir.finish().unwrap();
}

#[test]
fn a_seed_file_exists_only_during_the_call() {
    let Some((_shm, base)) = base("a_seed_file_exists_only_") else {
        return;
    };
    let tmp = temp("lifetime");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    store.create(&meta(&wiki), &seeds()).unwrap();
    // Before: no seed directory, and no seed text anywhere under the key store's own directory either.
    let before = seed_dirs(&base);
    let (_, dir) = store.checkout(&wiki, &base, Role::Maintainer).unwrap();
    // During: one more directory, with exactly the one file the call signs with.
    let during = seed_dirs(&base);
    assert_eq!(during.len(), before.len() + 1);
    let mine: Vec<&PathBuf> = during.iter().filter(|p| !before.contains(p)).collect();
    let mine_dir = mine.first().copied().unwrap();
    let files: Vec<String> = std::fs::read_dir(mine_dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(files.len(), 1, "{files:?}");
    let path = mine_dir.clone();
    dir.finish().unwrap();
    // After: gone, with its files.
    assert!(!path.exists());
    assert_eq!(seed_dirs(&base), before);
    // An early return or a panic removes it as well.
    {
        let (_, dropped) = store.checkout(&wiki, &base, Role::Maintainer).unwrap();
        let p = dropped.key_dir().path().to_path_buf();
        assert!(p.exists());
        drop(dropped);
        assert!(!p.exists(), "Drop is the backstop");
    }
    let result = std::panic::catch_unwind(|| {
        let (_, _held) = store.checkout(&wiki, &base, Role::Maintainer).unwrap();
        panic!("a call that dies");
    });
    assert!(result.is_err());
    assert_eq!(seed_dirs(&base), before, "a panic left nothing behind");
}

#[test]
fn the_seed_files_are_overwritten_before_they_are_unlinked() {
    let Some((_shm, base)) = base("the_seed_files_are_overw") else {
        return;
    };
    let tmp = temp("overwrite");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    store.create(&meta(&wiki), &seeds()).unwrap();
    let (_, dir) = store.checkout(&wiki, &base, Role::Author).unwrap();
    let author = dir
        .key_dir()
        .env()
        .into_iter()
        .find(|(k, _)| k == "PRIKK_AUTHOR_SEED_FILE")
        .map(|(_, v)| PathBuf::from(v))
        .unwrap();
    // Keep a second name for the same file: after removal it is the only way to look at what was left.
    let alias = author.parent().unwrap().join("alias");
    std::fs::hard_link(&author, &alias).unwrap();
    // `finish` removes the alias too (it removes every file in the directory); read through an open handle.
    let handle = std::fs::File::open(&author).unwrap();
    dir.finish().unwrap();
    let mut left = String::new();
    std::io::Read::read_to_string(&mut &handle, &mut left).unwrap();
    assert!(
        !left.contains(AUTHOR_SEED.trim()),
        "the bytes were overwritten before the unlink"
    );
    assert!(left.bytes().all(|b| b == 0), "{left:?}");
}

#[test]
fn removal_that_fails_is_reported_and_names_no_path() {
    let Some((_shm, base)) = base("removal_that_fails_is_re") else {
        return;
    };
    let tmp = temp("stuck");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    store.create(&meta(&wiki), &seeds()).unwrap();
    let (_, dir) = store.checkout(&wiki, &base, Role::Maintainer).unwrap();
    let held = dir.key_dir().path().to_path_buf();
    // A directory that cannot be written to cannot have files unlinked: the failure to test (as a user who
    // is not root; root ignores the mode).
    std::fs::set_permissions(&held, std::fs::Permissions::from_mode(0o500)).unwrap();
    let root_probe = held.join("probe");
    if std::fs::write(&root_probe, b"x").is_ok() {
        let _ = std::fs::remove_file(&root_probe);
        std::fs::set_permissions(&held, std::fs::Permissions::from_mode(0o700)).unwrap();
        dir.finish().unwrap();
        println!("skipping: running as a user for whom the mode does not bind");
        return;
    }
    let err = dir.finish().unwrap_err();
    assert_eq!(err, KeyStoreError::SeedsNotRemoved);
    let shown = format!("{err} {err:?}");
    assert!(!shown.contains(held.to_string_lossy().as_ref()), "{shown}");
    assert!(
        !shown.contains(held.file_name().unwrap().to_string_lossy().as_ref()),
        "the random name stays out of the text: {shown}"
    );
    assert!(
        shown.contains(DIR_PREFIX),
        "the operator can find it by its prefix"
    );
    // The operator's cleanup works.
    std::fs::set_permissions(&held, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(std::fs::remove_dir_all(&held).is_ok());
}

#[test]
fn two_checkouts_are_two_directories() {
    let Some((_shm, base)) = base("two_checkouts_are_two_di") else {
        return;
    };
    let tmp = temp("two");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    store.create(&meta(&wiki), &seeds()).unwrap();
    let (_, a) = store.checkout(&wiki, &base, Role::Maintainer).unwrap();
    let (_, b) = store.checkout(&wiki, &base, Role::Maintainer).unwrap();
    assert_ne!(a.key_dir().path(), b.key_dir().path());
    a.finish().unwrap();
    assert!(
        b.key_dir().path().exists(),
        "finishing one leaves the other"
    );
    b.finish().unwrap();
}

#[test]
fn a_record_is_not_readable_without_the_secret_and_holds_no_seed_text() {
    let tmp = temp("sealed");
    let dir = tmp.0.join("keys");
    let store = store_in(&dir);
    let wiki = WikiId::new();
    store.create(&meta(&wiki), &seeds()).unwrap();
    let bytes = std::fs::read(dir.join(format!("{wiki}.key.json"))).unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    for seed in [AUTHOR_SEED, MAINTAINER_SEED] {
        let seed = seed.trim();
        assert!(!text.contains(seed), "the seed is in the record");
        // Nor any 16-character piece of it, nor its bytes raw.
        for i in (0..=seed.len() - 16).step_by(4) {
            assert!(
                !text.contains(&seed[i..i + 16]),
                "a piece of the seed is in the record"
            );
        }
        assert!(
            !bytes
                .windows(32)
                .any(|w| w == seed.as_bytes().get(..32).unwrap())
        );
    }
    assert!(!text.contains(SECRET));
    // The plain fields are readable, which is what `status` shows without any key.
    assert!(text.contains(&format!("inklkunn-{wiki}-author")));
    // And opening needs the secret: the wrong one never gets as far as a record.
    let other = Secret::from_bytes(b"not the secret, but long enough").unwrap();
    assert!(KeyStore::open_with(&dir, &other, CHEAP).is_err());
}

#[test]
fn every_record_has_its_own_nonce_and_ciphertext() {
    let tmp = temp("nonce");
    let dir = tmp.0.join("keys");
    let store = store_in(&dir);
    let (a, b) = (WikiId::new(), WikiId::new());
    // The same seeds under two wikis, and the same wiki replaced twice.
    store.create(&meta(&a), &seeds()).unwrap();
    store.create(&meta(&b), &seeds()).unwrap();
    let field = |wiki: &WikiId, key: &str| -> String {
        let v: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join(format!("{wiki}.key.json"))).unwrap())
                .unwrap();
        v.get(key)
            .and_then(serde_json::Value::as_str)
            .unwrap()
            .to_owned()
    };
    assert_ne!(field(&a, "nonce"), field(&b, "nonce"));
    assert_ne!(field(&a, "sealed"), field(&b, "sealed"));
    let first = (field(&a, "nonce"), field(&a, "sealed"));
    store.replace(&meta(&a), &seeds()).unwrap();
    assert_ne!(first.0, field(&a, "nonce"), "a rewrite draws a fresh nonce");
    assert_ne!(first.1, field(&a, "sealed"));
    assert_eq!(field(&a, "nonce").len(), 48);
}

#[test]
fn a_record_cannot_be_changed_moved_or_corrupted_without_notice() {
    let tmp = temp("tamper");
    let dir = tmp.0.join("keys");
    let store = store_in(&dir);
    let (a, b) = (WikiId::new(), WikiId::new());
    store.create(&meta(&a), &seeds()).unwrap();
    let mut other = Seeds::new("ab".repeat(32).as_bytes(), "cd".repeat(32).as_bytes()).unwrap();
    other.author = Zeroizing::new(format!("{}\n", "ab".repeat(32)).into_bytes());
    store.create(&meta(&b), &other).unwrap();
    let path_a = dir.join(format!("{a}.key.json"));
    let path_b = dir.join(format!("{b}.key.json"));
    let original = std::fs::read_to_string(&path_a).unwrap();
    let json: serde_json::Value = serde_json::from_str(&original).unwrap();
    let mutate = |f: &dyn Fn(&mut serde_json::Value)| -> String {
        let mut v = json.clone();
        f(&mut v);
        serde_json::to_string(&v).unwrap()
    };
    let flip_last = |s: &str| -> String {
        let (head, last) = s.split_at(s.len() - 1);
        format!("{head}{}", if last == "0" { "1" } else { "0" })
    };
    let cases: Vec<(&str, String)> = vec![
        (
            "a flipped ciphertext byte",
            mutate(&|v| {
                let c = flip_last(v["sealed"].as_str().unwrap());
                v["sealed"] = c.into();
            }),
        ),
        (
            "a flipped nonce byte",
            mutate(&|v| {
                let c = flip_last(v["nonce"].as_str().unwrap());
                v["nonce"] = c.into();
            }),
        ),
        (
            "a changed author key id",
            mutate(&|v| v["author_key_id"] = "inklkunn-someone-else".into()),
        ),
        (
            "a changed maintainer key id",
            mutate(&|v| v["maintainer_key_id"] = "inklkunn-x".into()),
        ),
        (
            "a changed generation",
            mutate(&|v| v["generation"] = 2.into()),
        ),
        (
            "a changed creation time",
            mutate(&|v| v["created_at"] = 1.into()),
        ),
        (
            "an invented rotation",
            mutate(&|v| v["rotated_at"] = 1_800_000_000i64.into()),
        ),
        (
            "the wiki field of another wiki",
            mutate(&|v| v["wiki"] = b.to_string().into()),
        ),
        (
            "an unknown format",
            mutate(&|v| v["format"] = "inklkunn-key-record/6".into()),
        ),
        (
            "the older format named on a record sealed in the newer",
            mutate(&|v| v["format"] = "inklkunn-key-record/1".into()),
        ),
        ("an extra field", mutate(&|v| v["note"] = "x".into())),
        ("a short nonce", mutate(&|v| v["nonce"] = "00".into())),
        (
            "an upper-case nonce",
            mutate(&|v| {
                let c = v["nonce"]
                    .as_str()
                    .unwrap()
                    .to_uppercase()
                    .replace("0", "A");
                v["nonce"] = c.into();
            }),
        ),
        (
            "a truncated ciphertext",
            mutate(&|v| {
                let c = v["sealed"].as_str().unwrap();
                v["sealed"] = c[..c.len() - 2].to_owned().into();
            }),
        ),
        ("not JSON", "garbage".to_owned()),
        ("empty", String::new()),
    ];
    let Some((_guard, seed_base)) = base("tamper") else {
        return;
    };
    for (what, text) in cases {
        std::fs::write(&path_a, &text).unwrap();
        let r = store.status(&a);
        assert!(matches!(r, Err(KeyStoreError::Record(_))), "{what}: {r:?}");
        let r = store.checkout(&a, &seed_base, Role::Maintainer);
        assert!(matches!(r, Err(KeyStoreError::Record(_))), "{what}");
    }
    // Wiki B's record under wiki A's name is not A's keys.
    std::fs::copy(&path_b, &path_a).unwrap();
    assert!(matches!(store.status(&a), Err(KeyStoreError::Record(_))));
    // Restore: it reads again.
    std::fs::write(&path_a, &original).unwrap();
    assert_eq!(store.status(&a).unwrap(), meta(&a));
}

#[test]
fn a_record_that_is_a_link_or_too_large_is_refused() {
    let tmp = temp("shape");
    let dir = tmp.0.join("keys");
    let store = store_in(&dir);
    let wiki = WikiId::new();
    store.create(&meta(&wiki), &seeds()).unwrap();
    let path = dir.join(format!("{wiki}.key.json"));
    let real = tmp.0.join("elsewhere");
    std::fs::rename(&path, &real).unwrap();
    std::os::unix::fs::symlink(&real, &path).unwrap();
    assert!(matches!(store.status(&wiki), Err(KeyStoreError::Io(_, _))));
    std::fs::remove_file(&path).unwrap();
    std::fs::write(&path, vec![b'x'; 17 * 1024 * 1024]).unwrap();
    assert!(matches!(store.status(&wiki), Err(KeyStoreError::Io(_, _))));
}

#[test]
fn creating_twice_is_refused_replacing_needs_keys_and_removing_says_what_it_did() {
    let tmp = temp("rules");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    assert_eq!(store.status(&wiki).err(), Some(KeyStoreError::NoKeys));
    assert_eq!(
        store.replace(&meta(&wiki), &seeds()).err(),
        Some(KeyStoreError::NoKeys)
    );
    assert!(!store.remove(&wiki).unwrap());
    store.create(&meta(&wiki), &seeds()).unwrap();
    assert_eq!(
        store.create(&meta(&wiki), &seeds()).err(),
        Some(KeyStoreError::Exists),
        "an existing pair is never overwritten by a create"
    );
    let mut rotated = meta(&wiki);
    rotated.generation = 2;
    rotated.rotated_at = Some(1_700_000_500);
    rotated.maintainer_key_id = format!("inklkunn-{wiki}-maintainer-2");
    store.replace(&rotated, &seeds()).unwrap();
    assert_eq!(store.status(&wiki).unwrap(), rotated);
    assert!(store.remove(&wiki).unwrap());
    assert_eq!(store.status(&wiki).err(), Some(KeyStoreError::NoKeys));
    // No temporary file is left behind by any of it.
    let leftovers: Vec<_> = std::fs::read_dir(tmp.0.join("keys"))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
        .collect();
    assert!(leftovers.is_empty());
}

#[test]
fn a_record_that_would_be_nonsense_is_never_written() {
    let tmp = temp("nonsense");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    let mut bad = meta(&wiki);
    bad.generation = 0;
    assert!(store.create(&bad, &seeds()).is_err());
    let mut bad = meta(&wiki);
    bad.author_key_id = "has a space".into();
    assert!(store.create(&bad, &seeds()).is_err());
    let mut bad = meta(&wiki);
    bad.maintainer_key_id = bad.author_key_id.clone();
    assert!(store.create(&bad, &seeds()).is_err());
    assert!(Seeds::new(b"short", MAINTAINER_SEED.as_bytes()).is_err());
    assert!(Seeds::new(AUTHOR_SEED.as_bytes(), AUTHOR_SEED.as_bytes()).is_err());
    assert!(
        Seeds::new(
            AUTHOR_SEED.to_uppercase().as_bytes(),
            MAINTAINER_SEED.as_bytes()
        )
        .is_err()
    );
    assert!(store.wikis().unwrap().is_empty(), "nothing was written");
}

#[test]
fn nothing_secret_appears_in_any_error_or_debug_output() {
    let tmp = temp("grep");
    let dir = tmp.0.join("keys");
    let store = store_in(&dir);
    let wiki = WikiId::new();
    store.create(&meta(&wiki), &seeds()).unwrap();
    let mut shown: Vec<String> = vec![
        format!("{store:?}"),
        format!("{:?}", secret()),
        format!("{:?}", seeds()),
        format!(
            "{:?}",
            MasterKey::derive(SECRET.as_bytes(), &[7; 16], CHEAP).unwrap()
        ),
    ];
    // Errors from every way in.
    let other = Secret::from_bytes(b"not the secret, but long enough").unwrap();
    shown.push(format!(
        "{:?}",
        KeyStore::open_with(&dir, &other, CHEAP).err()
    ));
    shown.push(format!(
        "{}",
        KeyStore::open_with(&dir, &other, CHEAP).unwrap_err()
    ));
    shown.push(format!(
        "{:?}",
        Secret::from_bytes(SECRET.as_bytes().get(..10).unwrap()).err()
    ));
    shown.push(format!("{:?}", store.status(&WikiId::new()).err()));
    std::fs::write(dir.join(format!("{wiki}.key.json")), "{}").unwrap();
    shown.push(format!("{:?}", store.status(&wiki).err()));
    shown.push(format!("{}", store.status(&wiki).unwrap_err()));
    for e in [
        KeyStoreError::Locked,
        KeyStoreError::NoKeys,
        KeyStoreError::Exists,
        KeyStoreError::SeedsNotRemoved,
        KeyStoreError::Random,
        KeyStoreError::SeedBase("x"),
        KeyStoreError::Header("x"),
        KeyStoreError::Record("x"),
        KeyStoreError::Secret("x"),
    ] {
        shown.push(format!("{e} {e:?}"));
    }
    if let Some((_shm, base)) = base("nothing_secret_appears_i") {
        let w2 = WikiId::new();
        store.create(&meta(&w2), &seeds()).unwrap();
        let (_, d) = store.checkout(&w2, &base, Role::Maintainer).unwrap();
        shown.push(format!("{d:?} {:?} {base:?}", d.key_dir()));
        let path = d.key_dir().path().to_string_lossy().into_owned();
        d.finish().unwrap();
        for text in &shown {
            assert!(
                !text.contains(&path),
                "the seed directory's path is in: {text}"
            );
        }
    }
    let secrets = [
        SECRET,
        AUTHOR_SEED.trim(),
        MAINTAINER_SEED.trim(),
        &AUTHOR_SEED.trim()[..24],
        &MAINTAINER_SEED.trim()[..24],
    ];
    for text in &shown {
        for secret in secrets {
            assert!(!text.contains(secret), "`{secret}` is in: {text}");
        }
    }
}

// ---- the tmpfs check ----

const MOUNTINFO: &str = "\
22 28 0:21 / /sys rw,nosuid,nodev,noexec,relatime shared:7 - sysfs sysfs rw
28 1 259:3 / / rw,relatime shared:1 - btrfs /dev/nvme0n1p3 rw,ssd,subvol=/@
31 28 0:25 / /dev/shm rw,nosuid,nodev shared:4 - tmpfs tmpfs rw
40 28 0:30 / /tmp rw,nosuid,nodev - tmpfs tmpfs rw,size=16384000k
41 28 259:3 /home /home rw,relatime shared:9 - btrfs /dev/nvme0n1p3 rw,subvol=/@home
50 41 0:50 / /home/user/odd\\040name rw - tmpfs tmpfs rw
60 28 0:60 / /srv rw - ext4 /dev/sda1 rw
61 60 0:61 / /srv rw - tmpfs tmpfs rw
";

#[test]
fn the_filesystem_of_a_path_is_read_from_the_mount_table() {
    let ty = |p: &str| fs_type_of(MOUNTINFO, Path::new(p));
    assert_eq!(ty("/dev/shm").as_deref(), Some("tmpfs"));
    assert_eq!(ty("/dev/shm/inklkunn-seeds-x").as_deref(), Some("tmpfs"));
    assert_eq!(ty("/tmp/x").as_deref(), Some("tmpfs"));
    assert_eq!(ty("/home/user").as_deref(), Some("btrfs"));
    assert_eq!(
        ty("/home/user/odd name/x").as_deref(),
        Some("tmpfs"),
        "octal escapes"
    );
    assert_eq!(
        ty("/var/lib").as_deref(),
        Some("btrfs"),
        "the root mount holds the rest"
    );
    assert_eq!(
        ty("/srv/data").as_deref(),
        Some("tmpfs"),
        "a later mount over the same point shadows"
    );
    // A prefix of the text is not a prefix of the path.
    assert_eq!(ty("/dev/shmem").as_deref(), Some("btrfs"));
    assert_eq!(ty("/tmpfoo").as_deref(), Some("btrfs"));
    assert_eq!(fs_type_of("", Path::new("/x")), None);
    assert_eq!(fs_type_of("garbage\nmore garbage\n", Path::new("/x")), None);
}

#[test]
fn a_seed_base_must_be_an_existing_absolute_tmpfs_directory() {
    assert!(matches!(
        SeedBase::tmpfs(Path::new("dev/shm")),
        Err(KeyStoreError::SeedBase(_))
    ));
    assert!(matches!(
        SeedBase::tmpfs(Path::new("/definitely/not/there")),
        Err(KeyStoreError::SeedBase(_))
    ));
    // The crate's own directory is on a disk, unless the checkout itself lives on a tmpfs.
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mountinfo = std::fs::read_to_string("/proc/self/mountinfo").unwrap();
    match fs_type_of(&mountinfo, &here.canonicalize().unwrap()).as_deref() {
        Some("tmpfs" | "ramfs") => println!("skipping: the checkout is on a tmpfs here"),
        _ => {
            let r = SeedBase::tmpfs(here);
            assert!(matches!(r, Err(KeyStoreError::SeedBase(_))), "{r:?}");
            let text = r.unwrap_err().to_string();
            assert!(text.contains("never written to a disk"), "{text}");
        }
    }
}

// ---- the primitives ----

#[test]
fn the_cipher_authenticates_its_key_its_nonce_and_its_associated_data() {
    let key = MasterKey::derive(SECRET.as_bytes(), &[1; 16], CHEAP).unwrap();
    let same = MasterKey::derive(SECRET.as_bytes(), &[1; 16], CHEAP).unwrap();
    let other_salt = MasterKey::derive(SECRET.as_bytes(), &[2; 16], CHEAP).unwrap();
    let other_secret =
        MasterKey::derive(b"some other secret, long enough", &[1; 16], CHEAP).unwrap();
    let (nonce, sealed) = key.seal(b"plaintext", b"context").unwrap();
    assert_ne!(sealed.as_slice(), b"plaintext");
    assert_eq!(
        sealed.len(),
        b"plaintext".len() + 16,
        "the tag is the only growth"
    );
    assert_eq!(
        same.open(&nonce, &sealed, b"context").unwrap().as_slice(),
        b"plaintext"
    );
    for (what, r) in [
        ("another salt", other_salt.open(&nonce, &sealed, b"context")),
        (
            "another secret",
            other_secret.open(&nonce, &sealed, b"context"),
        ),
        ("other context", key.open(&nonce, &sealed, b"Context")),
        ("no context", key.open(&nonce, &sealed, b"")),
        ("another nonce", key.open(&[9; 24], &sealed, b"context")),
        ("a flipped byte", {
            let mut s = sealed.clone();
            if let Some(b) = s.first_mut() {
                *b ^= 1;
            }
            key.open(&nonce, &s, b"context")
        }),
        (
            "a short ciphertext",
            key.open(&nonce, sealed.get(..5).unwrap(), b"context"),
        ),
        ("an empty ciphertext", key.open(&nonce, &[], b"context")),
    ] {
        assert_eq!(r.err(), Some(CryptoError::Authentication), "{what}");
    }
}

#[test]
fn the_derivation_costs_have_bounds() {
    for (m, t, p) in [
        (7, 1, 1),
        (8, 0, 1),
        (8, 1, 0),
        (8, 11, 1),
        (8, 1, 9),
        (1 << 21, 1, 1),
    ] {
        let params = KdfParams {
            m_cost_kib: m,
            t_cost: t,
            p_cost: p,
        };
        assert_eq!(
            params.check().err(),
            Some(CryptoError::Params),
            "{m} {t} {p}"
        );
        assert_eq!(
            MasterKey::derive(SECRET.as_bytes(), &[0; 16], params).err(),
            Some(CryptoError::Params)
        );
    }
    assert!(KdfParams::DEFAULT.check().is_ok());
    assert!(CHEAP.check().is_ok());
}

#[test]
fn randomness_is_real_and_hex_is_strict() {
    use super::random::{bytes, hex, unhex};
    let (a, b) = (bytes::<24>().unwrap(), bytes::<24>().unwrap());
    assert_ne!(a, b);
    assert_ne!(a, [0u8; 24]);
    assert_eq!(unhex(&hex(&a)).unwrap(), a);
    assert_eq!(hex(&[0x00, 0xff, 0x1a]), "00ff1a");
    for bad in ["0", "zz", "AA", "0g", "ff ", " ff", "f"] {
        assert_eq!(unhex(bad), None, "{bad:?}");
    }
    assert_eq!(unhex(""), Some(Vec::new()));
}

#[test]
fn the_production_open_uses_the_default_costs_and_is_neither_free_nor_unbearable() {
    let tmp = temp("default");
    let started = std::time::Instant::now();
    let store = KeyStore::create_or_open(&tmp.0.join("keys"), &secret()).unwrap();
    let took = started.elapsed();
    println!("default Argon2id (64 MiB, 3 passes, 1 lane), store opened: {took:?}");
    // The parameters are asserted, not inferred from a clock (maintenance M26): the costs are the documented ones...
    assert_eq!(
        (
            KdfParams::DEFAULT.m_cost_kib,
            KdfParams::DEFAULT.t_cost,
            KdfParams::DEFAULT.p_cost
        ),
        (64 * 1024, 3, 1)
    );
    // ...and the clock only catches the two mistakes the parameters cannot: a derivation that is not done at all
    // (a lower bound, which no load can break: load only lengthens it) or one nobody could wait for. The upper
    // bound is a generosity, not a measurement: the unoptimized build takes about 1.5 s on the development host
    // (measured 2026-11-14), the slowest supported runner (a two-vCPU hosted one, debug build, other jobs busy) is
    // taken as 10x that, 15 s, and 60 s is four times what that needs.
    assert!(took < std::time::Duration::from_secs(60), "{took:?}");
    assert!(
        took > std::time::Duration::from_millis(5),
        "{took:?}: no longer memory-hard?"
    );
    // The header recorded the costs it was made with.
    let header = std::fs::read_to_string(tmp.0.join("keys/store.json")).unwrap();
    assert!(header.contains("\"m_cost_kib\": 65536") && header.contains("\"t_cost\": 3"));
    let wiki = WikiId::new();
    store.create(&meta(&wiki), &seeds()).unwrap();
    drop(store);
    assert_eq!(
        KeyStore::create_or_open(&tmp.0.join("keys"), &secret())
            .unwrap()
            .status(&wiki)
            .unwrap(),
        meta(&wiki)
    );
}

#[test]
fn a_seed_base_others_can_write_to_or_that_the_user_does_not_own_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let Some((guard, _)) = base("vetting") else {
        return;
    };
    let dir = guard.0.clone();
    // Group- or world-writable: another local user could swap a call's directory.
    for mode in [0o770, 0o707, 0o777, 0o722] {
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
        let r = SeedBase::tmpfs(&dir);
        assert!(
            matches!(&r, Err(KeyStoreError::SeedBase(why)) if why.contains("writable")),
            "{mode:o}: {r:?}"
        );
    }
    // Readable by others is a different matter and not this check's concern; mode 0700 and 0750 pass.
    for mode in [0o700, 0o750] {
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
        assert!(SeedBase::tmpfs(&dir).is_ok(), "{mode:o}");
    }
    // /dev/shm itself is root's and world-writable: never a seed base.
    let r = SeedBase::tmpfs(Path::new("/dev/shm"));
    assert!(matches!(r, Err(KeyStoreError::SeedBase(_))), "{r:?}");
}

#[test]
fn a_directory_a_live_call_holds_is_never_swept_and_one_nobody_holds_always_is() {
    let Some((guard, seed_base)) = base("liveness") else {
        return;
    };
    let (live, held_scratch) = (seed_base.scratch().unwrap(), seed_base.scratch().unwrap());
    // Both look a day old to anyone who goes by age: it must not matter.
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
    for d in [live.path(), held_scratch.path()] {
        std::fs::File::open(d).unwrap().set_modified(old).unwrap();
    }
    // A directory whose holder is gone (made by hand, no lock held): dead, however young.
    let dead = guard
        .0
        .join(format!("{DIR_PREFIX}00000000000000000000000000000001"));
    std::fs::create_dir(&dead).unwrap();
    std::fs::write(dead.join("author.seed"), "not a seed").unwrap();
    let removed = seed_base
        .sweep(std::time::Duration::from_secs(300))
        .unwrap();
    assert_eq!(removed, 1, "only the one nobody holds");
    assert!(live.path().exists() && held_scratch.path().exists() && !dead.exists());
    // Once its call is over, a directory is gone by the call's own hand, and nothing is left to sweep.
    live.finish().unwrap();
    held_scratch.finish().unwrap();
    assert_eq!(
        seed_base
            .sweep(std::time::Duration::from_secs(300))
            .unwrap(),
        0
    );
    drop(guard);
}

#[test]
fn a_directory_is_never_visible_unlocked_and_removal_does_not_follow_a_link() {
    use std::os::unix::fs::symlink;
    let Some((guard, seed_base)) = base("birth") else {
        return;
    };
    // Born locked: the moment a directory exists under its final name, a sweep finds it held.
    let scratch = seed_base.scratch().unwrap();
    let name = scratch.path().file_name().unwrap().to_owned();
    assert!(matches!(
        live::try_take(seed_base_dir(&seed_base), &name),
        live::Liveness::Alive
    ));
    // A link named like a seed directory is not a directory: not followed, not removed through, not counted.
    let victim = guard.0.join("victim");
    std::fs::create_dir(&victim).unwrap();
    std::fs::write(victim.join("precious"), "keep").unwrap();
    let link = guard
        .0
        .join(format!("{DIR_PREFIX}ffffffffffffffffffffffffffffffff"));
    symlink(&victim, &link).unwrap();
    assert_eq!(
        seed_base
            .sweep(std::time::Duration::from_secs(300))
            .unwrap(),
        0
    );
    assert_eq!(
        std::fs::read_to_string(victim.join("precious")).unwrap(),
        "keep"
    );
    assert!(
        !live::remove_dir_at(&link),
        "removal followed or accepted a link"
    );
    assert_eq!(
        std::fs::read_to_string(victim.join("precious")).unwrap(),
        "keep"
    );
    // A directory holding something that is not a plain file is left and reported, not followed.
    let odd = guard
        .0
        .join(format!("{DIR_PREFIX}eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"));
    std::fs::create_dir(&odd).unwrap();
    symlink(&victim, odd.join("inner-link")).unwrap();
    assert!(matches!(
        seed_base.sweep(std::time::Duration::from_secs(300)),
        Ok(1) | Err(_)
    ));
    assert_eq!(
        std::fs::read_to_string(victim.join("precious")).unwrap(),
        "keep"
    );
    scratch.finish().unwrap();
}

fn seed_base_dir(base: &SeedBase) -> &Path {
    base.path()
}

// ---- superseded keys (corrections handoff C11) ----

fn superseded_entry() -> Superseded {
    Superseded {
        generation: 1,
        maintainer_key_id: "inklkunn-old-maintainer".to_owned(),
        superseded_at: 1_700_000_500,
        retired: false,
        views: vec![RecordedTip {
            view: "heads/main".to_owned(),
            block_id: "ab".repeat(32),
        }],
        excused: Excused::default(),
    }
}

fn retired_entry() -> Superseded {
    Superseded {
        retired: true,
        excused: Excused {
            blocks: vec!["a1".repeat(32), "a2".repeat(32)],
            ref_states: vec!["b1".repeat(32)],
            ref_updates: vec!["c1".repeat(32), "c2".repeat(32)],
        },
        ..superseded_entry()
    }
}

#[test]
fn the_superseded_keys_are_kept_in_the_record_and_survive_a_reopen() {
    let tmp = temp("superseded");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    let mut m = meta(&wiki);
    m.generation = 2;
    m.rotated_at = Some(1_700_000_500);
    m.superseded = vec![superseded_entry()];
    store.create(&m, &seeds()).unwrap();
    assert_eq!(store.status(&wiki).unwrap(), m);
    let text = std::fs::read_to_string(tmp.0.join(format!("keys/{wiki}.key.json"))).unwrap();
    assert!(text.contains("inklkunn-key-record/5") && text.contains("superseded"));
    drop(store);
    assert_eq!(
        store_in(&tmp.0.join("keys"))
            .status(&wiki)
            .unwrap()
            .superseded,
        vec![superseded_entry()]
    );
}

#[test]
fn a_record_written_before_superseded_keys_existed_still_opens_as_never_rotated_under_the_rule() {
    let tmp = temp("format-one");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    let old = record::seal_v1(&store.master, &meta(&wiki), &seeds()).unwrap();
    assert!(old.contains("inklkunn-key-record/1") && !old.contains("superseded"));
    std::fs::write(tmp.0.join(format!("keys/{wiki}.key.json")), old).unwrap();
    let opened = store.status(&wiki).unwrap();
    assert_eq!(opened, meta(&wiki));
    assert!(opened.superseded.is_empty());
    // A rotation under the new rule rewrites it as format 4.
    let mut m = meta(&wiki);
    m.generation = 2;
    m.superseded = vec![superseded_entry()];
    store.replace(&m, &seeds()).unwrap();
    assert!(
        std::fs::read_to_string(tmp.0.join(format!("keys/{wiki}.key.json")))
            .unwrap()
            .contains("inklkunn-key-record/5")
    );
    assert_eq!(store.status(&wiki).unwrap().superseded.len(), 1);
}

#[test]
fn a_superseded_entry_cannot_be_edited_added_or_dropped_without_notice() {
    let tmp = temp("tamper-superseded");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    let mut m = meta(&wiki);
    m.generation = 2;
    m.superseded = vec![superseded_entry()];
    store.create(&m, &seeds()).unwrap();
    let path = tmp.0.join(format!("keys/{wiki}.key.json"));
    let good = std::fs::read_to_string(&path).unwrap();
    let block = "ab".repeat(32);
    for (what, bad) in [
        (
            "a recorded tip moved",
            good.replace(&block, &"cd".repeat(32)),
        ),
        (
            "the retired flag flipped",
            good.replace("\"retired\": false", "\"retired\": true"),
        ),
        (
            "the key id changed",
            good.replace("inklkunn-old-maintainer", "inklkunn-new-maintainer"),
        ),
        ("the time changed", good.replace("1700000500", "1700000600")),
        ("the entry dropped", {
            let mut v: serde_json::Value = serde_json::from_str(&good).unwrap();
            v.as_object_mut().unwrap().remove("superseded");
            serde_json::to_string(&v).unwrap()
        }),
    ] {
        std::fs::write(&path, &bad).unwrap();
        let r = store.status(&wiki);
        assert!(matches!(&r, Err(KeyStoreError::Record(_))), "{what}: {r:?}");
    }
    // A format-1 record cannot carry the field at all.
    let v1_with = good.replace("inklkunn-key-record/5", "inklkunn-key-record/1");
    std::fs::write(&path, v1_with).unwrap();
    assert!(matches!(store.status(&wiki), Err(KeyStoreError::Record(_))));
    std::fs::write(&path, &good).unwrap();
    assert!(store.status(&wiki).is_ok());
}

#[test]
fn a_record_with_a_value_prikk_would_not_issue_in_its_superseded_list_is_refused_at_sealing() {
    let tmp = temp("check-superseded");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    for (what, entry) in [
        (
            "a key id with a space",
            Superseded {
                maintainer_key_id: "a b".into(),
                ..superseded_entry()
            },
        ),
        (
            "a block id that is not hex",
            Superseded {
                views: vec![RecordedTip {
                    view: "heads/main".into(),
                    block_id: "zz".into(),
                }],
                ..superseded_entry()
            },
        ),
        (
            "a view with a NUL",
            Superseded {
                views: vec![RecordedTip {
                    view: "heads/\0".into(),
                    block_id: String::new(),
                }],
                ..superseded_entry()
            },
        ),
    ] {
        let mut m = meta(&wiki);
        m.superseded = vec![entry];
        assert!(
            matches!(store.create(&m, &seeds()), Err(KeyStoreError::Record(_))),
            "{what}"
        );
    }
    // A view with no block yet is recorded as an empty block id, which is allowed.
    let mut m = meta(&wiki);
    m.superseded = vec![Superseded {
        views: vec![RecordedTip {
            view: "heads/new".into(),
            block_id: String::new(),
        }],
        ..superseded_entry()
    }];
    store.create(&m, &seeds()).unwrap();
}

// ---- the findings a retirement recorded (handoff 004, P2')

#[test]
fn a_retirements_recorded_findings_survive_a_reopen_and_are_bound_into_the_seal() {
    let tmp = temp("excused");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    let mut m = meta(&wiki);
    m.generation = 2;
    m.superseded = vec![retired_entry()];
    store.create(&m, &seeds()).unwrap();
    assert_eq!(store.status(&wiki).unwrap(), m);
    let path = tmp.0.join(format!("keys/{wiki}.key.json"));
    let good = std::fs::read_to_string(&path).unwrap();
    assert!(good.contains("inklkunn-key-record/5") && good.contains("excused"));
    // Not one of the recorded ids can be changed, added, dropped or moved to another kind without notice.
    let one = "a1".repeat(32);
    let other = "ff".repeat(32);
    let edited = |change: &dyn Fn(&mut serde_json::Value)| {
        let mut v: serde_json::Value = serde_json::from_str(&good).unwrap();
        change(&mut v);
        serde_json::to_string(&v).unwrap()
    };
    for (what, bad) in [
        ("an id changed", good.replace(&one, &other)),
        (
            "a block moved to the ref states",
            edited(&|v| {
                let at = |v: &mut serde_json::Value, list: &str| {
                    v.pointer_mut(&format!("/superseded/0/excused/{list}"))
                        .unwrap()
                        .as_array_mut()
                        .unwrap()
                        .clone()
                };
                let mut blocks = at(v, "blocks");
                let mut states = at(v, "ref_states");
                states.push(blocks.remove(0));
                let excused = v.pointer_mut("/superseded/0/excused").unwrap();
                excused
                    .as_object_mut()
                    .unwrap()
                    .insert("blocks".into(), blocks.into());
                excused
                    .as_object_mut()
                    .unwrap()
                    .insert("ref_states".into(), states.into());
            }),
        ),
        (
            "an id added",
            edited(&|v| {
                v.pointer_mut("/superseded/0/excused/blocks")
                    .unwrap()
                    .as_array_mut()
                    .unwrap()
                    .push(other.clone().into());
            }),
        ),
        (
            "an id dropped",
            edited(&|v| {
                v.pointer_mut("/superseded/0/excused/ref_updates")
                    .unwrap()
                    .as_array_mut()
                    .unwrap()
                    .pop();
            }),
        ),
        (
            "the whole set dropped",
            edited(&|v| {
                v.pointer_mut("/superseded/0")
                    .unwrap()
                    .as_object_mut()
                    .unwrap()
                    .remove("excused");
            }),
        ),
        (
            "named in a record of the format before",
            good.replace("inklkunn-key-record/5", "inklkunn-key-record/2"),
        ),
    ] {
        std::fs::write(&path, &bad).unwrap();
        let r = store.status(&wiki);
        assert!(matches!(&r, Err(KeyStoreError::Record(_))), "{what}: {r:?}");
    }
    std::fs::write(&path, &good).unwrap();
    assert!(store.status(&wiki).is_ok());
}

#[test]
fn a_retirement_in_a_record_of_the_format_before_opens_and_excuses_nothing() {
    let tmp = temp("format-two");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    let mut m = meta(&wiki);
    m.generation = 2;
    // What the previous format held: a retired key with its tips and no findings.
    m.superseded = vec![Superseded {
        retired: true,
        ..superseded_entry()
    }];
    let old = record::seal_v2(&store.master, &m, &seeds()).unwrap();
    assert!(old.contains("inklkunn-key-record/2") && !old.contains("excused"));
    std::fs::write(tmp.0.join(format!("keys/{wiki}.key.json")), old).unwrap();
    let opened = store.status(&wiki).unwrap();
    assert_eq!(opened, m);
    let entry = opened.superseded.first().unwrap();
    assert!(entry.retired && entry.excused.is_empty());
}

#[test]
fn recorded_findings_that_prikk_would_not_issue_are_refused_at_sealing() {
    let tmp = temp("check-excused");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    for (what, entry) in [
        (
            "an id that is not hex",
            Superseded {
                excused: Excused {
                    blocks: vec!["zz".into()],
                    ..Excused::default()
                },
                ..retired_entry()
            },
        ),
        (
            "an upper-case id",
            Superseded {
                excused: Excused {
                    ref_states: vec!["AB".repeat(32)],
                    ..Excused::default()
                },
                ..retired_entry()
            },
        ),
        (
            "findings on a key that was not retired",
            Superseded {
                retired: false,
                ..retired_entry()
            },
        ),
        (
            "more findings than a record keeps",
            Superseded {
                excused: Excused {
                    blocks: vec!["ab".repeat(32); MAX_EXCUSED_SUBJECTS + 1],
                    ..Excused::default()
                },
                ..retired_entry()
            },
        ),
    ] {
        let mut m = meta(&wiki);
        m.superseded = vec![entry];
        assert!(
            matches!(store.create(&m, &seeds()), Err(KeyStoreError::Record(_))),
            "{what}"
        );
    }
}

// ---- an unfinished retirement (handoff 004, Q1)

fn retiring_state() -> Retiring {
    Retiring {
        maintainer_key_id: "inklkunn-old-maintainer".to_owned(),
        signed_by_key: vec!["a1".repeat(32), "a2".repeat(32)],
        checked_records: 7,
        views: vec![RecordedTip {
            view: "heads/main".to_owned(),
            block_id: "ab".repeat(32),
        }],
        maintainer_public_key: "5c".repeat(32),
        trusted_maintainers: vec![
            "inklkunn-new-maintainer".to_owned(),
            "inklkunn-old-maintainer".to_owned(),
        ],
        known_keys_only: false,
    }
}

/// A record in the middle of a retirement: the key is superseded, not marked retired, and `retiring` says what the
/// verify before named.
fn retiring_meta(wiki: &WikiId) -> Meta {
    let mut m = meta(wiki);
    m.generation = 2;
    m.superseded = vec![superseded_entry()];
    m.retiring = Some(retiring_state());
    m
}

#[test]
fn an_unfinished_retirement_survives_a_reopen_and_is_bound_into_the_seal() {
    let tmp = temp("retiring");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    let m = retiring_meta(&wiki);
    store.create(&m, &seeds()).unwrap();
    assert_eq!(store.status(&wiki).unwrap(), m);
    let path = tmp.0.join(format!("keys/{wiki}.key.json"));
    let good = std::fs::read_to_string(&path).unwrap();
    assert!(good.contains("inklkunn-key-record/5") && good.contains("retiring"));
    let edited = |change: &dyn Fn(&mut serde_json::Value)| {
        let mut v: serde_json::Value = serde_json::from_str(&good).unwrap();
        change(&mut v);
        serde_json::to_string(&v).unwrap()
    };
    for (what, bad) in [
        (
            "a block of the key dropped",
            edited(&|v| {
                v.pointer_mut("/retiring/signed_by_key")
                    .unwrap()
                    .as_array_mut()
                    .unwrap()
                    .pop();
            }),
        ),
        (
            "a block of the key added",
            edited(&|v| {
                v.pointer_mut("/retiring/signed_by_key")
                    .unwrap()
                    .as_array_mut()
                    .unwrap()
                    .push("ff".repeat(32).into());
            }),
        ),
        (
            "the count changed",
            edited(&|v| {
                *v.pointer_mut("/retiring/checked_records").unwrap() = 8.into();
            }),
        ),
        (
            "a kept tip moved",
            edited(&|v| {
                *v.pointer_mut("/retiring/views/0/block_id").unwrap() = "cd".repeat(32).into();
            }),
        ),
        (
            "a kept view dropped",
            edited(&|v| {
                *v.pointer_mut("/retiring/views").unwrap() = serde_json::json!([]);
            }),
        ),
        (
            "the state removed (a retirement made to look never begun)",
            edited(&|v| {
                v.as_object_mut().unwrap().remove("retiring");
            }),
        ),
        (
            "the old key's public key changed (W3: it could be made to put back another key)",
            edited(&|v| {
                *v.pointer_mut("/retiring/maintainer_public_key").unwrap() = "6d".repeat(32).into();
            }),
        ),
        (
            "the old key's public key dropped",
            edited(&|v| {
                *v.pointer_mut("/retiring/maintainer_public_key").unwrap() = "".into();
            }),
        ),
        (
            "a trusted key id added (W5)",
            edited(&|v| {
                v.pointer_mut("/retiring/trusted_maintainers")
                    .unwrap()
                    .as_array_mut()
                    .unwrap()
                    .push("inklkunn-zzz".into());
            }),
        ),
        (
            "a trusted key id replaced by another of the same length (W5)",
            edited(&|v| {
                *v.pointer_mut("/retiring/trusted_maintainers/0").unwrap() =
                    "inklkunn-new-maintainex".into();
            }),
        ),
        (
            "a trusted key id dropped (W5)",
            edited(&|v| {
                v.pointer_mut("/retiring/trusted_maintainers")
                    .unwrap()
                    .as_array_mut()
                    .unwrap()
                    .remove(0);
            }),
        ),
        (
            "named in a record of the format before",
            good.replace("inklkunn-key-record/5", "inklkunn-key-record/3"),
        ),
        (
            "named as format 4, which was never released (X5)",
            good.replace("inklkunn-key-record/5", "inklkunn-key-record/4"),
        ),
    ] {
        std::fs::write(&path, &bad).unwrap();
        let r = store.status(&wiki);
        assert!(matches!(&r, Err(KeyStoreError::Record(_))), "{what}: {r:?}");
    }
    std::fs::write(&path, &good).unwrap();
    assert!(store.status(&wiki).is_ok());
}

#[test]
fn an_unfinished_retirement_that_is_not_about_a_superseded_key_still_to_be_retired_or_has_values_prikk_would_not_issue_is_refused()
 {
    let tmp = temp("check-retiring");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    let cases: Vec<(&str, Meta)> = vec![
        ("no superseded key at all", {
            let mut m = retiring_meta(&wiki);
            m.superseded.clear();
            m
        }),
        ("another key's id", {
            let mut m = retiring_meta(&wiki);
            m.retiring.as_mut().unwrap().maintainer_key_id = "inklkunn-other".into();
            m
        }),
        ("a key already marked retired", {
            let mut m = retiring_meta(&wiki);
            m.superseded = vec![retired_entry()];
            m
        }),
        ("a key that holds findings", {
            let mut m = retiring_meta(&wiki);
            m.superseded.last_mut().unwrap().excused = retired_entry().excused;
            m
        }),
        ("a block id that is not hex", {
            let mut m = retiring_meta(&wiki);
            m.retiring.as_mut().unwrap().signed_by_key = vec!["zz".into()];
            m
        }),
        ("more blocks than a record keeps", {
            let mut m = retiring_meta(&wiki);
            m.retiring.as_mut().unwrap().signed_by_key =
                vec!["ab".repeat(32); MAX_EXCUSED_SUBJECTS + 1];
            m
        }),
        ("a tip that is not a block id", {
            let mut m = retiring_meta(&wiki);
            m.retiring
                .as_mut()
                .unwrap()
                .views
                .first_mut()
                .unwrap()
                .block_id = "nope".into();
            m
        }),
        ("a public key that is not 64 hex characters", {
            let mut m = retiring_meta(&wiki);
            m.retiring.as_mut().unwrap().maintainer_public_key = "abc".into();
            m
        }),
        ("no public key in a state written now", {
            let mut m = retiring_meta(&wiki);
            m.retiring.as_mut().unwrap().maintainer_public_key = String::new();
            m
        }),
        ("a trust list without the retired key", {
            let mut m = retiring_meta(&wiki);
            m.retiring.as_mut().unwrap().trusted_maintainers =
                vec!["inklkunn-new-maintainer".into()];
            m
        }),
        ("a trust list that is not sorted", {
            let mut m = retiring_meta(&wiki);
            m.retiring.as_mut().unwrap().trusted_maintainers = vec![
                "inklkunn-old-maintainer".into(),
                "inklkunn-new-maintainer".into(),
            ];
            m
        }),
        ("a trusted key id prikk would refuse", {
            let mut m = retiring_meta(&wiki);
            m.retiring.as_mut().unwrap().trusted_maintainers =
                vec!["inklkunn-old-maintainer".into(), "bad id".into()];
            m
        }),
    ];
    for (what, m) in cases {
        assert!(
            matches!(store.create(&m, &seeds()), Err(KeyStoreError::Record(_))),
            "{what}"
        );
    }
}

#[test]
fn a_record_of_the_format_before_opens_and_nothing_is_retiring_in_it() {
    let tmp = temp("format-three");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    let mut m = meta(&wiki);
    m.generation = 2;
    m.superseded = vec![retired_entry()];
    let old = record::seal_v3(&store.master, &m, &seeds()).unwrap();
    assert!(old.contains("inklkunn-key-record/3") && !old.contains("retiring"));
    std::fs::write(tmp.0.join(format!("keys/{wiki}.key.json")), old).unwrap();
    let opened = store.status(&wiki).unwrap();
    assert_eq!(opened, m);
    assert!(opened.retiring.is_none());
    // The format before cannot carry the state at all: it is refused at sealing.
    assert!(matches!(
        record::seal_v3(&store.master, &retiring_meta(&wiki), &seeds()),
        Err(KeyStoreError::Record(_))
    ));
}

#[test]
fn a_record_of_format_four_is_refused_in_one_sentence_that_says_it_was_never_released() {
    // X5: `/4` existed in the development tree only. Whatever it carries (a state or none), it is not read, and the
    // sentence says why, so that nobody looks for a way to read it.
    let tmp = temp("format-four");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    for (what, m) in [
        ("with a state", retiring_meta(&wiki)),
        ("without one", {
            let mut m = meta(&wiki);
            m.generation = 2;
            m.superseded = vec![superseded_entry()];
            m
        }),
    ] {
        store.create(&m, &seeds()).unwrap();
        let path = tmp.0.join(format!("keys/{wiki}.key.json"));
        let good = std::fs::read_to_string(&path).unwrap();
        std::fs::write(
            &path,
            good.replace("inklkunn-key-record/5", "inklkunn-key-record/4"),
        )
        .unwrap();
        let r = store.status(&wiki);
        assert!(
            matches!(&r, Err(KeyStoreError::Record(why))
                if why.contains("format /4 was never released") && !why.contains('\n')),
            "{what}: {r:?}"
        );
        // The same refusal on every way in.
        assert!(store.update_meta(&wiki, |_| {}).is_err(), "{what}");
        std::fs::remove_file(&path).unwrap();
    }
}

#[test]
fn a_retirement_state_may_be_about_an_older_superseded_key() {
    // X1: `retire` takes any superseded key out of trust, so the state is found by the key's id, not by its place.
    let tmp = temp("retiring-older");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    let mut m = retiring_meta(&wiki);
    m.generation = 3;
    let mut newer = superseded_entry();
    newer.maintainer_key_id = "inklkunn-newer-maintainer".to_owned();
    newer.generation = 2;
    m.superseded.push(newer);
    store.create(&m, &seeds()).unwrap();
    assert_eq!(store.status(&wiki).unwrap(), m);
    // ... and the record is made on that key's own entry.
    let done = store
        .update_meta(&wiki, |m| {
            m.retiring = None;
            if let Some(e) = m
                .superseded
                .iter_mut()
                .find(|s| s.maintainer_key_id == "inklkunn-old-maintainer")
            {
                e.retired = true;
                e.excused = retired_entry().excused;
            }
        })
        .unwrap();
    assert!(done.superseded.first().unwrap().retired);
    assert!(!done.superseded.last().unwrap().retired);
    assert_eq!(store.status(&wiki).unwrap(), done);
}

#[test]
fn updating_the_plain_facts_keeps_the_seeds_and_cannot_change_a_key_id() {
    let tmp = temp("update-meta");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    let m = retiring_meta(&wiki);
    store.create(&m, &seeds()).unwrap();
    // Finish the retirement the way the signer does.
    let updated = store
        .update_meta(&wiki, |m| {
            m.retiring = None;
            if let Some(last) = m.superseded.last_mut() {
                last.retired = true;
                last.excused = retired_entry().excused;
            }
        })
        .unwrap();
    assert!(updated.retiring.is_none());
    assert_eq!(store.status(&wiki).unwrap(), updated);
    assert!(updated.superseded.first().unwrap().retired);
    // A key id or a generation is not for an update to change; nothing is written when it tries.
    let path = tmp.0.join(format!("keys/{wiki}.key.json"));
    let before = std::fs::read_to_string(&path).unwrap();
    for change in [
        (|m: &mut Meta| m.generation += 1) as fn(&mut Meta),
        |m| m.maintainer_key_id = "inklkunn-someone".to_owned(),
        |m| m.author_key_id = "inklkunn-someone".to_owned(),
    ] {
        assert!(matches!(
            store.update_meta(&wiki, change),
            Err(KeyStoreError::Record(_))
        ));
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    // The seeds are still the ones that were sealed.
    let Some((_guard, seed_base)) = base("update-meta") else {
        return;
    };
    let (_, dir) = store.checkout(&wiki, &seed_base, Role::Maintainer).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.key_dir().seed_file("maintainer")).unwrap(),
        MAINTAINER_SEED
    );
    dir.finish().unwrap();
}

// ---- `known_keys_only` (Y-1): written only where it is true, and bound into the seal there

/// [`retiring_meta`] sealed by the tree before the field (809a858a), under the key `derive(SECRET, [7; 16], CHEAP)`.
const BEFORE_THE_FIELD: &str = r#"{
  "format": "inklkunn-key-record/5",
  "wiki": "01a23be3-e836-7317-b7bf-ab52750ee882",
  "generation": 2,
  "author_key_id": "inklkunn-01a23be3-e836-7317-b7bf-ab52750ee882-author",
  "maintainer_key_id": "inklkunn-01a23be3-e836-7317-b7bf-ab52750ee882-maintainer",
  "created_at": 1700000000,
  "rotated_at": null,
  "superseded": [
    {
      "generation": 1,
      "maintainer_key_id": "inklkunn-old-maintainer",
      "superseded_at": 1700000500,
      "retired": false,
      "views": [
        {
          "view": "heads/main",
          "block_id": "abababababababababababababababababababababababababababababababab"
        }
      ]
    }
  ],
  "retiring": {
    "maintainer_key_id": "inklkunn-old-maintainer",
    "signed_by_key": [
      "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1",
      "a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2"
    ],
    "checked_records": 7,
    "views": [
      {
        "view": "heads/main",
        "block_id": "abababababababababababababababababababababababababababababababab"
      }
    ],
    "maintainer_public_key": "5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c",
    "trusted_maintainers": [
      "inklkunn-new-maintainer",
      "inklkunn-old-maintainer"
    ]
  },
  "nonce": "75e02af1196dfa27d92860a4e091320c495530a3ca183ca5",
  "sealed": "6a1de5cb2495875aa664f1d72e0a68dcfa494a942e6b5611f1e9de8b91960f6ceeebd80c5791ad899f8ca19bafa581e8e49a224b145cb4afbb39aef23c654ec1c129446dff5718dbb4a6a29ac0bec9b462014411bed50504f409a4b7c63fd181f64baf6f4dc251bba29e46270c32549a399a2d4018fbf7168114b3beaf066c93ba7694de832a471d406c25ff7fd637bf4d90906b2d49"
}
"#;

fn frozen_key() -> MasterKey {
    MasterKey::derive(SECRET.as_bytes(), &[7; 16], CHEAP).unwrap()
}

#[test]
fn a_record_of_a_whole_list_is_byte_for_byte_what_it_was_before_the_field() {
    let wiki = WikiId::parse("01a23be3-e836-7317-b7bf-ab52750ee882").unwrap();
    // The seal of a record the earlier tree wrote still verifies: what is bound has not changed.
    let (meta, seeds) = super::record::open(&frozen_key(), BEFORE_THE_FIELD, &wiki).unwrap();
    assert_eq!(meta, retiring_meta(&wiki));
    // And written again it is the same text but for the fresh nonce and what is sealed under it.
    let again = super::record::seal(&frozen_key(), &meta, &seeds).unwrap();
    let plain = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|l| !l.contains("\"nonce\"") && !l.contains("\"sealed\""))
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(plain(&again), plain(BEFORE_THE_FIELD));
    assert!(!again.contains("known_keys_only"), "{again}");
}

#[test]
fn the_mark_of_a_narrowed_retirement_is_bound_into_the_seal() {
    let wiki = WikiId::new();
    let mut marked = retiring_meta(&wiki);
    marked.retiring.as_mut().unwrap().known_keys_only = true;
    let unmarked = retiring_meta(&wiki);
    let sealed = |m: &Meta| super::record::seal(&frozen_key(), m, &seeds()).unwrap();
    let opened = |text: &str| super::record::open(&frozen_key(), text, &wiki).map(|(m, _)| m);
    let edited = |text: &str, value: Option<serde_json::Value>| {
        let mut v: serde_json::Value = serde_json::from_str(text).unwrap();
        let state = v.pointer_mut("/retiring").unwrap().as_object_mut().unwrap();
        match value {
            Some(value) => state.insert("known_keys_only".to_owned(), value),
            None => state.remove("known_keys_only"),
        };
        serde_json::to_string(&v).unwrap()
    };
    let with = sealed(&marked);
    assert!(with.contains("\"known_keys_only\": true"), "{with}");
    assert_eq!(opened(&with).unwrap(), marked);
    let without = sealed(&unmarked);
    assert_eq!(opened(&without).unwrap(), unmarked);
    // Z-3: which of the two refuses. A mark removed or added reads and does **not authenticate**; anything but `true`
    // under the name does **not parse**.
    let unauthentic = "the record did not authenticate";
    let unreadable = "the record is not readable";
    for (what, bad, reason) in [
        ("the mark removed", edited(&with, None), unauthentic),
        (
            "the mark added",
            edited(&without, Some(true.into())),
            unauthentic,
        ),
        (
            "the mark made false",
            edited(&with, Some(false.into())),
            unreadable,
        ),
        (
            "a false mark added",
            edited(&without, Some(false.into())),
            unreadable,
        ),
        (
            "an empty mark added",
            edited(&without, Some(serde_json::Value::Null)),
            unreadable,
        ),
    ] {
        assert!(
            matches!(opened(&bad), Err(KeyStoreError::Record(why)) if why == reason),
            "{what}: {:?}",
            opened(&bad)
        );
    }
}

#[test]
fn a_reset_record_is_staged_beside_the_live_one_and_put_in_place_once_and_a_retirement_refuses_it()
{
    let tmp = temp("reset");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    let mut m = meta(&wiki);
    m.generation = 2;
    m.superseded = vec![superseded_entry()];
    store.create(&m, &seeds()).unwrap();
    let live = tmp.0.join(format!("keys/{wiki}.key.json"));
    let before = std::fs::read(&live).unwrap();

    const STAGED_AT: i64 = 1_800_000_000;
    const ACT: &str = "act-of-this-removal";
    let staged = store.stage_reset(&wiki, STAGED_AT, ACT).unwrap();
    // Beside the live record; the live one is not touched; nothing is rebuilt as far as the live one says.
    assert!(store.reset_staged(&wiki));
    assert_eq!(std::fs::read(&live).unwrap(), before);
    assert!(store.status(&wiki).unwrap().rebuilt.is_empty());
    // Every key and its dates kept, every superseded key retired with the block ids cleared, one entry saying when.
    assert_eq!(
        (
            staged.generation,
            staged.created_at,
            &staged.maintainer_key_id
        ),
        (m.generation, m.created_at, &m.maintainer_key_id)
    );
    assert!(
        staged
            .superseded
            .iter()
            .all(|s| s.retired && s.views.is_empty() && s.excused.is_empty())
    );
    assert_eq!(staged.rebuilt.len(), 1);
    assert_eq!(
        staged
            .rebuilt
            .first()
            .map(|s| &s.key_id)
            .cloned()
            .unwrap_or_default(),
        m.maintainer_key_id
    );

    // **Another removal's act is not this one's** (RM-I14), though staged at the same second: nothing is moved.
    assert!(store.commit_reset(&wiki, "another-act").is_err());
    assert!(store.reset_staged(&wiki));
    assert_eq!(std::fs::read(&live).unwrap(), before);
    assert!(store.commit_reset(&wiki, ACT).unwrap(), "moved now");
    assert!(!store.reset_staged(&wiki));
    let now = std::fs::read_to_string(&live).unwrap();
    assert!(
        now.contains("inklkunn-key-record/6") && now.contains("rebuilt"),
        "{now}"
    );
    assert_eq!(store.status(&wiki).unwrap(), staged);
    // Idempotent: the interrupted swap run again finds it done.
    assert!(!store.commit_reset(&wiki, ACT).unwrap());
    // **Only for the removal that staged it** (RM-H8, RM-I14): another act's reset is no done step, whatever the time.
    assert!(store.commit_reset(&wiki, "another-act").is_err());

    // A record that was never reset stays in format 5, and a reset one cannot be staged during a retirement.
    let other = WikiId::new();
    store.create(&meta(&other), &seeds()).unwrap();
    assert!(
        std::fs::read_to_string(tmp.0.join(format!("keys/{other}.key.json")))
            .unwrap()
            .contains("key-record/5")
    );
    assert!(
        store.commit_reset(&other, ACT).is_err(),
        "nothing staged and never rebuilt"
    );
    let retiring = WikiId::new();
    store.create(&retiring_meta(&retiring), &seeds()).unwrap();
    assert!(store.stage_reset(&retiring, 1, ACT).is_err());
    assert!(!store.reset_staged(&retiring));
}

/// **The staged record is this act's, readable, and there** (RM-J3, RM-K6): asked before the store's commit, so each of these is found
/// while the removal can still be abandoned.
#[test]
fn a_staged_reset_is_this_removals_only_when_it_is_there_readable_and_names_its_act() {
    let tmp = temp("staged-for");
    let store = store_in(&tmp.0.join("keys"));
    let wiki = WikiId::new();
    let m = meta(&wiki);
    store.create(&m, &seeds()).unwrap();
    const ACT: &str = "act-of-this-removal";
    // Nothing staged.
    assert!(!store.reset_staged_for(&wiki, ACT));
    store.stage_reset(&wiki, 1_800_000_000, ACT).unwrap();
    let staged = tmp.0.join(format!("keys/{wiki}.key.json.rebuild"));
    assert!(store.reset_staged_for(&wiki, ACT));
    // Another removal's act is not this one's.
    assert!(!store.reset_staged_for(&wiki, "another-act"));
    // A record the store cannot read is not a record staged.
    let good = std::fs::read(&staged).unwrap();
    std::fs::write(&staged, b"not a key record").unwrap();
    assert!(!store.reset_staged_for(&wiki, ACT));
    std::fs::write(&staged, b"").unwrap();
    assert!(!store.reset_staged_for(&wiki, ACT));
    // A record sealed for another wiki, put in this wiki's place, is not read for this one.
    let other = WikiId::new();
    store.create(&meta(&other), &seeds()).unwrap();
    store.stage_reset(&other, 1_800_000_000, ACT).unwrap();
    std::fs::copy(
        tmp.0.join(format!("keys/{other}.key.json.rebuild")),
        &staged,
    )
    .unwrap();
    assert!(!store.reset_staged_for(&wiki, ACT));
    // The record put back is this act's again, and gone is gone.
    std::fs::write(&staged, good).unwrap();
    assert!(store.reset_staged_for(&wiki, ACT));
    std::fs::remove_file(&staged).unwrap();
    assert!(!store.reset_staged_for(&wiki, ACT));
}
