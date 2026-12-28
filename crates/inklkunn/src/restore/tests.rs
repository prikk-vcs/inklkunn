#![allow(clippy::expect_used, clippy::unwrap_used)]
//! `inklkunn restore` (RFC 012 D-3; acceptance criteria 3 and 4), on a real prikk, a real key store and a real store. Every test that
//! needs prikk prints `skipping: prikk not on PATH` and returns without it.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use inklkunn_store::{
    Account, AccountId, AccountStore, DisplayName, Scope, SessionRecord, SessionStore,
};
use inklkunn_store::{SqliteStore, TokenId, TokenRecord, TokenStore};

use super::*;
use crate::backup::archive::open_signed;
use crate::backup::testing::{
    SECRET, World, ids, key_records, now, read_tar, repositories, tree, write_tar,
};

mod hardening;
mod kill;
mod pipe;
mod tampering;

pub(super) type Tar = Vec<(String, tar::EntryType, u32, Vec<u8>)>;

pub(super) fn keep_going(_: Step<'_>) -> ControlFlow<()> {
    ControlFlow::Continue(())
}

/// A restore of the file `from` into `settings`, run in this process; (status, standard output, standard error).
pub(super) fn restore_file(settings: &Settings, from: &Path) -> (i32, String, String) {
    restore_observed(settings, from, &keep_going)
}

pub(super) fn restore_observed(
    settings: &Settings,
    from: &Path,
    observe: &dyn Fn(Step<'_>) -> ControlFlow<()>,
) -> (i32, String, String) {
    let run = Run {
        observe,
        free_space: None,
    };
    let args = Args {
        from: Source::File(from.to_path_buf()),
        config: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = execute(
        &args,
        settings,
        now(),
        &run,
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

pub(super) fn authenticator(world: &World) -> BackupAuthenticator {
    BackupAuthenticator::open(&world.settings.secret_file).unwrap()
}

/// An archive taken apart: every entry but the manifest, and the manifest (authentic, read with the world's secret).
pub(super) struct Parts {
    pub(super) entries: Tar,
    pub(super) manifest: Manifest,
}

pub(super) fn parts(world: &World, archive: &Path) -> Parts {
    let mut entries = read_tar(archive);
    let (_, _, _, bytes) = entries.pop().unwrap();
    Parts {
        entries,
        manifest: open_signed(&bytes, &authenticator(world)).unwrap(),
    }
}

impl Parts {
    /// Say what the manifest must say of the entries as they are now (size and checksum of each file), as a maker of the archive
    /// who holds the secret would.
    pub(super) fn refresh(&mut self) {
        for listed in &mut self.manifest.entries {
            if let Some((_, _, mode, bytes)) = self.entries.iter().find(|e| e.0 == listed.path) {
                listed.mode = *mode & 0o777;
                if listed.kind == Kind::File {
                    listed.size = bytes.len() as u64;
                    listed.sha256 = Some(
                        crate::backup::stage::hash_reader(&mut bytes.as_slice())
                            .unwrap()
                            .1,
                    );
                }
            }
        }
    }

    pub(super) fn entry_mut(&mut self, name: &str) -> &mut (String, tar::EntryType, u32, Vec<u8>) {
        self.entries
            .iter_mut()
            .find(|e| e.0 == name)
            .unwrap_or_else(|| panic!("no entry {name}"))
    }

    /// Write the archive: the entries, then the manifest sealed under `auth`.
    pub(super) fn write_sealed(&self, to: &Path, auth: &BackupAuthenticator) {
        let mut all = self.entries.clone();
        all.push((
            archive::MANIFEST.to_owned(),
            tar::EntryType::Regular,
            0o600,
            archive::seal(self.manifest.clone(), auth).unwrap(),
        ));
        write_tar(to, &all);
    }

    /// Write the archive with `manifest` as its manifest file, whatever it says (a tag it was not made for, say).
    pub(super) fn write_with_manifest_bytes(&self, to: &Path, manifest: Vec<u8>) {
        let mut all = self.entries.clone();
        all.push((
            archive::MANIFEST.to_owned(),
            tar::EntryType::Regular,
            0o600,
            manifest,
        ));
        write_tar(to, &all);
    }
}

/// The destination as it was found: absent, or empty.
pub(super) fn as_found(settings: &Settings) {
    for dir in [&settings.data_dir, &settings.key_dir] {
        assert!(
            !dir.exists() || tree(dir).is_empty(),
            "{} is not as it was found: {:?}",
            dir.display(),
            tree(dir).keys().collect::<Vec<_>>()
        );
    }
}

/// A store of a live deployment with what a server's store holds beside its wikis: an account, two sessions, a live token and a
/// revoked one, and a lease record.
pub(super) fn live_state(world: &World) -> (AccountId, TokenId, TokenId) {
    let store = world.store();
    let account = Account {
        id: AccountId::new(),
        display_name: DisplayName::new("Alice").unwrap().into(),
        local: None,
        created_at: 100,
        disabled: false,
    };
    store.add_account(&account).unwrap();
    for hash in ["session-one", "session-two"] {
        store
            .add_session(&SessionRecord {
                id_hash: hash.into(),
                account: account.id.clone(),
                csrf: "c".into(),
                created_at: 100,
                expires_at: i64::MAX / 2,
            })
            .unwrap();
    }
    let token = |hash: &str, revoked_at: Option<i64>| TokenRecord {
        id: TokenId::new(),
        hash: hash.into(),
        account: account.id.clone(),
        scope: Scope::Read,
        label: "script".into(),
        created_at: 100,
        expires_at: None,
        revoked_at,
    };
    let (live, old) = (token("token-live", None), token("token-old", Some(555)));
    store.add_token(&live).unwrap();
    store.add_token(&old).unwrap();
    rusqlite::Connection::open(world.settings.store_path())
        .unwrap()
        .execute(
            "INSERT INTO lease_holders (wiki_id, holder, purpose, acceptance_id, since) VALUES (?1, 'inklkunn-serve-1@2-3', 'acceptance', NULL, 77)",
            [world.wikis.first().unwrap().id.as_str()],
        )
        .unwrap();
    (account.id, live.id, old.id)
}

fn modes(root: &Path) -> std::collections::BTreeMap<String, u32> {
    tree(root)
        .keys()
        .map(|rel| {
            (
                rel.clone(),
                std::fs::metadata(root.join(rel))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
            )
        })
        .collect()
}

#[test]
fn a_backup_is_restored_exactly_into_empty_directories_and_no_session_or_token_survives() {
    let Some(world) = World::new("restore", &["alpha", "beta"]) else {
        return;
    };
    live_state(&world);
    let archive = world.backup_file("restore.tar");
    let made_at = parts(&world, &archive).manifest.created_at;
    let fresh = world.fresh("exact");
    let restored_at = now();
    let (status, out, err) = restore_file(&fresh, &archive);
    assert_eq!(status, 0, "{err}");
    // D-3's summary: the backup's time, and the sentence about what comes back as it was; no wiki is flagged.
    assert!(
        out.contains(&format!("made at {}", archive::utc(made_at))),
        "{out}"
    );
    assert!(out.contains("2 wiki(s)"), "{out}");
    // D-3's sentence, then the architect's (N-8), which is the last line; the pair is word for word.
    assert!(
        out.trim_end()
            .ends_with(&format!("{SUMMARY_SENTENCE}\n{ROLLBACK_SENTENCE}")),
        "{out}"
    );
    assert_eq!(
        ROLLBACK_SENTENCE,
        "Moderation hides, restrictions, protections, role grants and invitations are as they were at the backup's time: a hide or a restriction made since is gone, a grant taken away since is back, and an invitation used since can be used again until it expires. A removal made since (`wiki remove`, `account delete`) is undone too: what it took out is back, with the old ids, and it must be run again. Check them."
    );
    assert_eq!(
        SUMMARY_SENTENCE,
        "everyone signs in again; API tokens must be issued again; an account disabled or a password changed since the backup's time is as it was then: check them."
    );
    assert!(!out.contains("flagged"), "{out}");
    assert!(err.is_empty() || err.contains("--dev-unconfined"), "{err}");
    // Repositories: byte for byte, with their modes. Keys: where `serve` looks, as sealed, owner-only.
    assert_eq!(
        tree(&fresh.wikis_root()),
        repositories(&world.settings.wikis_root())
    );
    let live_modes = modes(&world.settings.wikis_root());
    for (rel, mode) in modes(&fresh.wikis_root()) {
        assert_eq!(live_modes.get(&rel), Some(&mode), "the mode of {rel}");
    }
    assert_eq!(fresh.key_dir, fresh.data_dir.join("keys"));
    assert_eq!(tree(&fresh.key_dir), key_records(&world.settings.key_dir));
    assert_eq!(
        std::fs::metadata(&fresh.key_dir)
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    // Nothing else is in the data directory: the store, the wikis, the keys, and no staging.
    let names: Vec<String> = {
        let mut n: Vec<String> = std::fs::read_dir(&fresh.data_dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        n.sort();
        n
    };
    assert_eq!(names, ["keys", "store.sqlite", "wikis"]);
    // The store: the accounts and the wikis are the backup's moment, the access is gone.
    let conn = rusqlite::Connection::open(fresh.store_path()).unwrap();
    let count = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
    assert_eq!(count("SELECT count(*) FROM accounts"), 1);
    assert_eq!(count("SELECT count(*) FROM wikis"), 2);
    assert_eq!(
        count("SELECT count(*) FROM sessions"),
        0,
        "everyone signs in again"
    );
    assert_eq!(
        count("SELECT count(*) FROM lease_holders"),
        0,
        "no wiki looks interrupted"
    );
    assert_eq!(
        count("SELECT count(*) FROM api_tokens WHERE revoked_at IS NULL"),
        0,
        "every token is revoked"
    );
    let revoked: Vec<(String, i64)> = {
        let mut s = conn
            .prepare("SELECT hash, revoked_at FROM api_tokens ORDER BY hash")
            .unwrap();
        s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    assert_eq!(revoked.len(), 2);
    assert!(
        revoked.iter().any(|(h, at)| h == "token-old" && *at == 555),
        "{revoked:?}"
    );
    assert!(
        revoked
            .iter()
            .any(|(h, at)| h == "token-live" && *at >= restored_at),
        "{revoked:?}"
    );
    // The live deployment still has its sessions: the restore touched only what it made.
    let live = rusqlite::Connection::open(world.settings.store_path()).unwrap();
    let live_sessions: i64 = live
        .query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(live_sessions, 2);
    // `serve` opens it: the store is a store.
    drop(SqliteStore::open(&fresh.store_path()).unwrap());
}

#[test]
fn a_flagged_wiki_is_restored_flagged_and_the_summary_names_it() {
    let Some(world) = World::new("restore-flagged", &["alpha", "beta"]) else {
        return;
    };
    let [a, b] = ids(&world).try_into().unwrap();
    // The state in which a backup matters most: the wiki is flagged, and its repository no longer verifies.
    let victim = world
        .settings
        .wikis_root()
        .join(a.shard())
        .join(a.as_str())
        .join(".prikk");
    let file = {
        let mut best: Option<(u64, PathBuf)> = None;
        let mut pending = vec![victim];
        while let Some(d) = pending.pop() {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let m = std::fs::symlink_metadata(e.path()).unwrap();
                if m.is_dir() {
                    pending.push(e.path());
                } else if best.as_ref().is_none_or(|(s, _)| m.len() > *s) {
                    best = Some((m.len(), e.path()));
                }
            }
        }
        best.unwrap().1
    };
    let mut bytes = std::fs::read(&file).unwrap();
    for byte in bytes.iter_mut().take(64) {
        *byte ^= 0xff;
    }
    std::fs::write(&file, bytes).unwrap();
    use inklkunn_store::{Verification, VerificationState, WikiStore};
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
    let archive = world.backup_file("flagged.tar");
    let fresh = world.fresh("flagged");
    let (status, out, err) = restore_file(&fresh, &archive);
    assert_eq!(status, 0, "{err}");
    assert!(
        out.contains("wiki `alpha`")
            && out.contains("was flagged when it was backed up, and is flagged still"),
        "{out}"
    );
    assert!(!out.contains("wiki `beta`"), "{out}");
    // Flagged as it was in the store, and the damage is in the copy: restored as it was, not mended and not hidden.
    let restored = SqliteStore::open(&fresh.store_path()).unwrap();
    let record = <dyn WikiStore>::get(&restored, &a).unwrap();
    assert_eq!(record.verification.state, VerificationState::Failed);
    assert_eq!(
        <dyn WikiStore>::get(&restored, &b)
            .unwrap()
            .verification
            .state,
        world.store().get(&b).unwrap().verification.state
    );
    let rel = file.strip_prefix(world.settings.wikis_root()).unwrap();
    assert_eq!(
        std::fs::read(fresh.wikis_root().join(rel)).unwrap(),
        std::fs::read(&file).unwrap()
    );
}

#[test]
fn only_an_empty_or_absent_destination_is_restored_into_and_whatever_is_there_is_untouched() {
    let Some(world) = World::new("restore-nonempty", &["alpha"]) else {
        return;
    };
    let archive = world.backup_file("nonempty.tar");
    // A data directory with anything in it.
    let busy = world.fresh("busy");
    std::fs::create_dir_all(&busy.data_dir).unwrap();
    std::fs::write(busy.data_dir.join("notes.txt"), "mine").unwrap();
    let (status, out, err) = restore_file(&busy, &archive);
    assert_eq!(status, 1);
    assert!(out.is_empty());
    assert!(
        err.contains("the data directory")
            && err.contains("is not empty")
            && err.contains("notes.txt"),
        "{err}"
    );
    assert_eq!(
        std::fs::read_to_string(busy.data_dir.join("notes.txt")).unwrap(),
        "mine"
    );
    assert_eq!(
        tree(&busy.data_dir).len(),
        1,
        "nothing was added, not even a staging directory"
    );
    // A key directory that is outside and not empty.
    let mut outside = world.fresh("outside-keys");
    outside.key_dir = world.tmp.0.join("keys-elsewhere");
    std::fs::create_dir_all(&outside.key_dir).unwrap();
    std::fs::write(outside.key_dir.join("old.key.json"), "old").unwrap();
    let (status, _, err) = restore_file(&outside, &archive);
    assert_eq!(status, 1);
    assert!(
        err.contains("the key directory") && err.contains("is not empty"),
        "{err}"
    );
    assert!(
        !outside.data_dir.exists(),
        "a data directory that was not there is not made for a refusal"
    );
    // Empty is fine: an empty data directory (a mount point, say) with the key directory inside it, empty, is restored into; the
    // data directory itself is kept, and what is moved in is entry by entry.
    let empty = world.fresh("empty");
    std::fs::create_dir_all(empty.data_dir.join("keys")).unwrap();
    std::fs::set_permissions(&empty.data_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let before = std::fs::metadata(&empty.data_dir).unwrap().ino_and_dev();
    let (status, _, err) = restore_file(&empty, &archive);
    assert_eq!(status, 0, "{err}");
    assert_eq!(
        std::fs::metadata(&empty.data_dir).unwrap().ino_and_dev(),
        before,
        "the directory itself was not replaced"
    );
    assert_eq!(
        std::fs::metadata(&empty.data_dir)
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o755
    );
    assert!(empty.store_path().is_file());
    assert_eq!(tree(&empty.key_dir), key_records(&world.settings.key_dir));
    // A key directory of its own, outside the data directory, on the same file system and absent: restored there, by a rename.
    let mut apart = world.fresh("apart");
    apart.key_dir = world.tmp.0.join("keys-apart");
    let (status, _, err) = restore_file(&apart, &archive);
    assert_eq!(status, 0, "{err}");
    assert_eq!(tree(&apart.key_dir), key_records(&world.settings.key_dir));
    assert!(!apart.data_dir.join("keys").exists());
    // And an empty one that is there: the records are moved into it, and it is made `0700` as the key store wants it.
    let mut present = world.fresh("present");
    present.key_dir = world.tmp.0.join("keys-present");
    std::fs::create_dir_all(&present.key_dir).unwrap();
    std::fs::set_permissions(&present.key_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (status, _, err) = restore_file(&present, &archive);
    assert_eq!(status, 0, "{err}");
    assert_eq!(tree(&present.key_dir), key_records(&world.settings.key_dir));
    assert_eq!(
        std::fs::metadata(&present.key_dir)
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    // A restore into where the keys and the data are one directory is not made.
    let mut same = world.fresh("same");
    same.key_dir = same.data_dir.clone();
    let (status, _, err) = restore_file(&same, &archive);
    assert_eq!(status, 1);
    assert!(err.contains("is the data directory itself"), "{err}");
}

#[test]
fn an_empty_lost_and_found_is_the_file_systems_and_a_refusal_names_at_most_five_entries() {
    let Some(world) = World::new("restore-lost-found", &["alpha"]) else {
        return;
    };
    let archive = world.backup_file("lost-found.tar");
    // N-10: an empty `lost+found` at the top of the data directory, or of the key directory (outside or inside the data directory),
    // does not make it not empty; the restore goes in beside it and leaves it where it is.
    let only = world.fresh("only");
    std::fs::create_dir_all(only.data_dir.join("lost+found")).unwrap();
    let (status, _, err) = restore_file(&only, &archive);
    assert_eq!(status, 0, "{err}");
    assert!(only.data_dir.join("lost+found").is_dir());
    assert_eq!(
        std::fs::read_dir(only.data_dir.join("lost+found"))
            .unwrap()
            .count(),
        0
    );
    assert!(only.store_path().is_file());
    let mut apart = world.fresh("apart");
    apart.key_dir = world.tmp.0.join("keys-with-lost-found");
    std::fs::create_dir_all(apart.key_dir.join("lost+found")).unwrap();
    let (status, _, err) = restore_file(&apart, &archive);
    assert_eq!(status, 0, "{err}");
    assert!(apart.key_dir.join("lost+found").is_dir());
    assert_eq!(
        tree(&apart.key_dir).len(),
        key_records(&world.settings.key_dir).len() + 1
    );
    let inside = world.fresh("inside");
    std::fs::create_dir_all(inside.key_dir.join("lost+found")).unwrap();
    let (status, _, err) = restore_file(&inside, &archive);
    assert_eq!(status, 0, "{err}");
    assert!(inside.key_dir.join("lost+found").is_dir());
    // With anything in it, or not a directory, or a link, `lost+found` is the operator's: refused, and it is named.
    for (tag, make) in [("with-content", 0), ("a-file", 1), ("a-link", 2)] {
        let busy = world.fresh(tag);
        let at = busy.data_dir.join("lost+found");
        match make {
            0 => {
                std::fs::create_dir_all(&at).unwrap();
                std::fs::write(at.join("#12345"), "recovered").unwrap();
            }
            1 => {
                std::fs::create_dir_all(&busy.data_dir).unwrap();
                std::fs::write(&at, "not a directory").unwrap();
            }
            _ => {
                std::fs::create_dir_all(&busy.data_dir).unwrap();
                std::os::unix::fs::symlink(&busy.data_dir, &at).unwrap();
            }
        }
        let (status, out, err) = restore_file(&busy, &archive);
        assert_eq!(status, 1, "{tag}: {err}");
        assert!(out.is_empty(), "{tag}: {out}");
        assert!(
            err.contains("is not empty (it holds `lost+found`)"),
            "{tag}: {err}"
        );
        assert!(!busy.data_dir.join(DIR).exists(), "{tag}");
    }
    // A refusal names at most five of the entries, in a stable (byte) order, and says how many more there are; a name is escaped.
    let many = world.fresh("many");
    std::fs::create_dir_all(&many.data_dir).unwrap();
    for name in ["e7", "e3", "e0", "e6", "e1", "e5", "e2", "e4"] {
        std::fs::write(many.data_dir.join(name), "x").unwrap();
    }
    std::fs::create_dir_all(many.data_dir.join("lost+found")).unwrap();
    for _ in 0..2 {
        let (status, _, err) = restore_file(&many, &archive);
        assert_eq!(status, 1, "{err}");
        assert!(
            err.contains("(it holds `e0`, `e1`, `e2`, `e3`, `e4`, and 3 more)"),
            "five of eight, the first five by name, and the empty lost+found is not counted: {err}"
        );
        assert!(
            !err.contains("`e5`") && !err.contains("lost+found"),
            "{err}"
        );
    }
    let hostile = world.fresh("hostile");
    std::fs::create_dir_all(&hostile.data_dir).unwrap();
    std::fs::write(hostile.data_dir.join("a\nb\u{1b}[31mc"), "x").unwrap();
    let (status, _, err) = restore_file(&hostile, &archive);
    assert_eq!(status, 1, "{err}");
    assert!(err.contains("`a\\nb\\u{1b}[31mc`"), "{err}");
    assert!(!err.contains('\u{1b}'), "{err:?}");
    assert!(
        err.lines()
            .any(|l| l.contains("is not empty") && l.contains("so that nothing is mixed")),
        "the name cannot break the line it is in: {err:?}"
    );
    // Five or fewer: no "more".
    let five = world.fresh("five");
    std::fs::create_dir_all(&five.data_dir).unwrap();
    for name in ["b", "a", "c", "e", "d"] {
        std::fs::write(five.data_dir.join(name), "x").unwrap();
    }
    let (_, _, err) = restore_file(&five, &archive);
    assert!(err.contains("(it holds `a`, `b`, `c`, `d`, `e`)"), "{err}");
    // The key directory's refusal names its entries too.
    let mut keys = world.fresh("keys-many");
    keys.key_dir = world.tmp.0.join("keys-many");
    std::fs::create_dir_all(keys.key_dir.join("lost+found")).unwrap();
    std::fs::write(keys.key_dir.join("lost+found").join("x"), "x").unwrap();
    for n in 0..6 {
        std::fs::write(keys.key_dir.join(format!("k{n}")), "x").unwrap();
    }
    let (status, _, err) = restore_file(&keys, &archive);
    assert_eq!(status, 1, "{err}");
    assert!(
        err.contains("the key directory")
            && err.contains("(it holds `k0`, `k1`, `k2`, `k3`, `k4`, and 2 more)"),
        "{err}"
    );
}

trait InoAndDev {
    fn ino_and_dev(&self) -> (u64, u64);
}

impl InoAndDev for std::fs::Metadata {
    fn ino_and_dev(&self) -> (u64, u64) {
        use std::os::unix::fs::MetadataExt;
        (self.ino(), self.dev())
    }
}

#[test]
fn an_archive_is_read_from_standard_input_as_from_a_file() {
    let Some(world) = World::new("restore-stdin", &["alpha"]) else {
        return;
    };
    let archive = world.backup_file("stdin.tar");
    let fresh = world.fresh("stdin");
    let bytes = std::fs::read(&archive).unwrap();
    let run = Run::production();
    let args = Args {
        from: Source::Stdin,
        config: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = execute(
        &args,
        &fresh,
        now(),
        &run,
        &mut bytes.as_slice(),
        &mut out,
        &mut err,
    );
    assert_eq!(status, 0, "{}", String::from_utf8_lossy(&err));
    assert_eq!(
        tree(&fresh.wikis_root()),
        repositories(&world.settings.wikis_root())
    );
    // Nothing on standard input is no archive: refused, and nothing is left.
    let other = world.fresh("stdin-empty");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = execute(
        &args,
        &other,
        now(),
        &run,
        &mut std::io::empty(),
        &mut out,
        &mut err,
    );
    assert_eq!(status, 1);
    assert!(
        String::from_utf8(err).unwrap().contains("no manifest"),
        "an empty input is not a backup"
    );
    as_found(&other);
}

#[test]
fn the_command_line_is_parsed_as_it_says() {
    assert_eq!(
        parse(&["--from", "x.tar"]),
        Ok(Args {
            from: Source::File("x.tar".into()),
            config: None
        })
    );
    assert_eq!(
        parse(&["--from", "-", "--config", "c"]),
        Ok(Args {
            from: Source::Stdin,
            config: Some("c".to_owned())
        })
    );
    for bad in [
        vec![],
        vec!["--from"],
        vec!["--from", ""],
        vec!["--from", "a", "--from", "b"],
        vec!["--to", "x"],
        vec!["--from", "a", "extra"],
    ] {
        assert!(parse(&bad).is_err(), "{bad:?}");
    }
    assert_eq!(
        NOT_AUTHENTIC,
        "this backup was not made with this server's secret file, or it was changed after it was made"
    );
    let _ = SECRET;
}

#[test]
fn serve_and_backup_refuse_over_what_an_unfinished_restore_left() {
    let dir = std::env::temp_dir().join(format!("inklkunn-unfinished-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(refuse_unfinished(&dir), Ok(()));
    std::fs::create_dir(dir.join(DIR)).unwrap();
    let refusal = refuse_unfinished(&dir).unwrap_err();
    assert!(
        refusal.starts_with("a restore did not finish: run `inklkunn restore` again"),
        "{refusal}"
    );
    assert!(
        refusal.contains(".restoring"),
        "it names what it left: {refusal}"
    );
    // A link in its place is as good a leftover.
    std::fs::remove_dir(dir.join(DIR)).unwrap();
    std::os::unix::fs::symlink("/nonexistent", dir.join(DIR)).unwrap();
    assert!(refuse_unfinished(&dir).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
