#![allow(clippy::expect_used, clippy::unwrap_used)]
//! An archive as untrusted input (RFC 012 D-3, D-4's refusals; acceptance criterion 3): each tampering is refused, naming what it is,
//! and the directories are as they were found. Another secret is refused the same way, and a restore under the right one of an
//! archive that is authentic but not sound (a newer store, a repository that does not verify) is refused too; an older store is not.

use super::*;

/// One good archive of a deployment with two wikis, and what a test needs of the world it was made in.
struct Good {
    world: World,
    archive: PathBuf,
}

fn good(tag: &str) -> Option<Good> {
    let world = World::new(tag, &["alpha", "beta"])?;
    live_state(&world);
    let archive = world.backup_file("good.tar");
    Some(Good { world, archive })
}

impl Good {
    /// Restore `archive` into a fresh deployment and check that it was refused with `words`, with the directories as found.
    fn refused(&self, archive: &Path, words: &str) -> String {
        let fresh = self.world.fresh("refused");
        let _ = std::fs::remove_dir_all(fresh.data_dir.parent().unwrap());
        let (status, out, err) = restore_file(&fresh, archive);
        assert_eq!(status, 1, "{err}");
        assert!(out.is_empty(), "{out}");
        assert!(err.contains(words), "wanted `{words}`: {err}");
        as_found(&fresh);
        assert!(
            !fresh.data_dir.join(DIR).exists(),
            "the staging directory was left"
        );
        err
    }

    fn mutated(&self, name: &str, change: impl FnOnce(&mut Parts)) -> PathBuf {
        let mut parts = parts(&self.world, &self.archive);
        change(&mut parts);
        let to = self.world.tmp.0.join(name);
        // Written as it stands: the manifest is the one the archive had, with the tag it had.
        let original = read_tar(&self.archive).pop().unwrap().3;
        parts.write_with_manifest_bytes(&to, original);
        to
    }

    fn a_repository_file(&self) -> String {
        parts(&self.world, &self.archive)
            .entries
            .into_iter()
            .find(|e| {
                e.0.starts_with("wikis/")
                    && e.0.contains("/.prikk/")
                    && e.1 == tar::EntryType::Regular
                    && !e.3.is_empty()
            })
            .unwrap()
            .0
    }
}

#[test]
fn a_byte_changed_a_file_removed_and_a_file_added_are_each_refused_naming_the_entry() {
    let Some(good) = good("tamper-files") else {
        return;
    };
    let file = good.a_repository_file();
    // A byte of a repository's file changed (the same length): its checksum is not the manifest's.
    let changed = good.mutated("changed.tar", |p| {
        *p.entry_mut(&file).3.first_mut().unwrap() ^= 0x01;
    });
    let err = good.refused(&changed, "is not what the manifest says");
    assert!(err.contains(&file), "it names the entry: {err}");
    // The same, a byte of the store and of a key record.
    let store = good.mutated("store.tar", |p| {
        *p.entry_mut("store.sqlite").3.last_mut().unwrap() ^= 0x01;
    });
    good.refused(&store, "`store.sqlite`");
    let key = parts(&good.world, &good.archive)
        .entries
        .into_iter()
        .find(|e| e.0.starts_with("keys/") && e.0.ends_with(".key.json"))
        .unwrap()
        .0;
    let keyed = good.mutated("key.tar", |p| {
        *p.entry_mut(&key).3.first_mut().unwrap() ^= 0x01;
    });
    good.refused(&keyed, &key);
    // A file removed: the manifest names it and the archive does not have it.
    let removed = good.mutated("removed.tar", |p| p.entries.retain(|e| e.0 != file));
    let err = good.refused(
        &removed,
        "is named by the manifest and is not in the archive",
    );
    assert!(err.contains(&file), "{err}");
    // A file added: in the layout, so that it is not refused for where it is, and not named by the manifest.
    let shard_dir = Path::new(&file)
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let extra = format!("{shard_dir}/extra.md");
    let added = good.mutated("added.tar", |p| {
        let at = p.entries.iter().position(|e| e.0 == file).unwrap();
        p.entries.insert(
            at,
            (
                extra.clone(),
                tar::EntryType::Regular,
                0o644,
                b"smuggled".to_vec(),
            ),
        );
    });
    let err = good.refused(
        &added,
        "is in the archive and the manifest does not name it",
    );
    assert!(err.contains("extra.md"), "{err}");
    // A key record of a wiki that is not in the manifest, in the same way.
    let alien = format!("keys/{}.key.json", inklkunn_store::WikiId::new());
    let record = good.mutated("alien.tar", |p| {
        let at = p
            .entries
            .iter()
            .position(|e| e.0.starts_with("keys/"))
            .unwrap()
            + 1;
        p.entries.insert(
            at,
            (
                alien.clone(),
                tar::EntryType::Regular,
                0o600,
                b"{}".to_vec(),
            ),
        );
    });
    good.refused(&record, "does not name it");
    // An entry beyond what a backup holds at all, and the secret's own place.
    let stray = good.mutated("stray.tar", |p| {
        p.entries.insert(
            0,
            (
                "operator.secret".to_owned(),
                tar::EntryType::Regular,
                0o600,
                b"x".to_vec(),
            ),
        );
    });
    good.refused(&stray, "part of what a backup holds");
}

#[test]
fn a_path_that_escapes_a_link_a_device_a_fifo_and_a_duplicate_are_refused_before_a_byte_of_them_is_trusted()
 {
    let Some(good) = good("tamper-entries") else {
        return;
    };
    let file = good.a_repository_file();
    for (name, entry, words) in [
        (
            "dotdot",
            (
                "wikis/../../escape".to_owned(),
                tar::EntryType::Regular,
                0o644,
                b"x".to_vec(),
            ),
            "..",
        ),
        (
            "absolute",
            (
                "/tmp/inklkunn-o13-escape".to_owned(),
                tar::EntryType::Regular,
                0o644,
                b"x".to_vec(),
            ),
            "absolute",
        ),
        (
            "symlink",
            (file.clone(), tar::EntryType::Symlink, 0o777, Vec::new()),
            "symbolic link",
        ),
        (
            "hardlink",
            (file.clone(), tar::EntryType::Link, 0o777, Vec::new()),
            "hard link",
        ),
        (
            "device",
            (file.clone(), tar::EntryType::Char, 0o600, Vec::new()),
            "device",
        ),
        (
            "fifo",
            (file.clone(), tar::EntryType::Fifo, 0o600, Vec::new()),
            "fifo",
        ),
    ] {
        let archive = good.mutated(&format!("{name}.tar"), |p| {
            // In place of the file the manifest names (so that the tampering is the only difference), or ahead of everything.
            match p.entries.iter_mut().find(|e| e.0 == entry.0) {
                Some(slot) => *slot = entry.clone(),
                None => p.entries.insert(0, entry.clone()),
            }
        });
        let err = good.refused(&archive, words);
        assert!(err.contains("is refused"), "{name}: {err}");
    }
    let duplicate = good.mutated("duplicate.tar", |p| {
        let at = p.entries.iter().position(|e| e.0 == file).unwrap();
        let twin = p.entries.get(at).cloned().unwrap();
        p.entries.insert(at, twin);
    });
    let err = good.refused(&duplicate, "appears twice");
    assert!(err.contains(&file), "{err}");
    // Nothing was written outside the destination by any of them.
    assert!(!Path::new("/tmp/inklkunn-o13-escape").exists());
    assert!(!good.world.tmp.0.join("escape").exists());
}

#[test]
fn a_manifest_rewritten_to_match_changed_files_is_refused_for_its_tag_and_so_is_another_secret() {
    let Some(good) = good("tamper-manifest") else {
        return;
    };
    let file = good.a_repository_file();
    // A file changed, **and the manifest rewritten so that every size and checksum matches**: someone who can write the archive
    // and does not hold the secret can make that much. The tag is over the manifest, so it is refused before any of it is believed.
    let mut rewritten = parts(&good.world, &good.archive);
    *rewritten.entry_mut(&file).3.first_mut().unwrap() ^= 0x01;
    rewritten.refresh();
    let original_tag = {
        let bytes = read_tar(&good.archive).pop().unwrap().3;
        serde_json::from_slice::<serde_json::Value>(&bytes)
            .unwrap()
            .get("hmac")
            .and_then(serde_json::Value::as_str)
            .unwrap()
            .to_owned()
    };
    let forged = good.world.tmp.0.join("forged.tar");
    let manifest_json =
        serde_json::json!({ "manifest": &rewritten.manifest, "hmac": original_tag });
    rewritten.write_with_manifest_bytes(&forged, serde_json::to_vec(&manifest_json).unwrap());
    good.refused(&forged, NOT_AUTHENTIC);
    // With a tag of its own making (another secret, or none): the same words.
    let other_secret = good.world.tmp.0.join("other.secret");
    std::fs::write(&other_secret, "an-attackers-secret-0123456789-abcdef").unwrap();
    let theirs = BackupAuthenticator::open(&other_secret).unwrap();
    let signed_by_them = good.world.tmp.0.join("theirs.tar");
    rewritten.write_sealed(&signed_by_them, &theirs);
    good.refused(&signed_by_them, NOT_AUTHENTIC);
    let untagged = good.world.tmp.0.join("untagged.tar");
    rewritten.write_with_manifest_bytes(
        &untagged,
        serde_json::to_vec(&serde_json::json!({ "manifest": &rewritten.manifest, "hmac": "" }))
            .unwrap(),
    );
    good.refused(&untagged, NOT_AUTHENTIC);
    let not_json = good.world.tmp.0.join("not-json.tar");
    rewritten.write_with_manifest_bytes(&not_json, b"{ not a manifest".to_vec());
    good.refused(&not_json, NOT_AUTHENTIC);
    // The same archive, restored by a server whose secret file holds another secret: refused for its tag, before anything is
    // written; the right secret restores it.
    let mut elsewhere = good.world.fresh("other-secret");
    elsewhere.secret_file = other_secret;
    let (status, out, err) = restore_file(&elsewhere, &good.archive);
    assert_eq!(status, 1);
    assert!(out.is_empty());
    assert!(err.contains(NOT_AUTHENTIC), "{err}");
    as_found(&elsewhere);
    assert!(!elsewhere.data_dir.join(DIR).exists());
    let (status, _, err) = restore_file(&good.world.fresh("right-secret"), &good.archive);
    assert_eq!(status, 0, "{err}");
}

#[test]
fn a_changed_backup_id_is_refused_for_the_tag_that_covers_it_and_the_restore_says_the_id() {
    let Some(good) = good("tamper-backup-id") else {
        return;
    };
    // N-9: the id is a field of the manifest, so the tag is over it. The archive's own manifest, with the id changed and the tag it
    // had, is not authentic; and an authentic one with an id that is not 32 hex digits is not a manifest this program made.
    let original = read_tar(&good.archive).pop().unwrap().3;
    let mut json: serde_json::Value = serde_json::from_slice(&original).unwrap();
    let id = json
        .pointer("/manifest/backup_id")
        .and_then(serde_json::Value::as_str)
        .unwrap()
        .to_owned();
    assert!(archive::is_backup_id(&id), "{id}");
    let other = if id.starts_with('0') {
        format!("1{}", id.get(1..).unwrap())
    } else {
        format!("0{}", id.get(1..).unwrap())
    };
    *json.pointer_mut("/manifest/backup_id").unwrap() = serde_json::Value::String(other);
    let changed = good.world.tmp.0.join("changed-id.tar");
    parts(&good.world, &good.archive)
        .write_with_manifest_bytes(&changed, serde_json::to_vec(&json).unwrap());
    good.refused(&changed, NOT_AUTHENTIC);
    let mut bad = parts(&good.world, &good.archive);
    bad.manifest.backup_id = "not-an-id".to_owned();
    let signed = good.world.tmp.0.join("bad-id.tar");
    bad.write_sealed(&signed, &authenticator(&good.world));
    good.refused(&signed, "no backup id");
    // The restore says the id the archive has, beside the backup's time.
    let (status, out, err) = restore_file(&good.world.fresh("id-said"), &good.archive);
    assert_eq!(status, 0, "{err}");
    assert!(
        out.contains(&format!("(backup id: {id})")),
        "the summary names the backup id: {out}"
    );
}

#[test]
fn an_archive_cut_short_is_refused_wherever_it_is_cut_and_nothing_is_left() {
    let Some(good) = good("tamper-cut") else {
        return;
    };
    let whole = std::fs::read(&good.archive).unwrap();
    // The manifest is the last entry: cut it off, cut inside it, cut inside a file, cut between entries.
    let manifest_at = {
        let entries = read_tar(&good.archive);
        let manifest_len = entries.last().unwrap().3.len();
        whole.len() - 1024 - manifest_len.div_ceil(512) * 512 - 512
    };
    for (what, at) in [
        ("before the manifest's header", manifest_at),
        ("inside the manifest", manifest_at + 512 + 10),
        ("in the middle", whole.len() / 2),
        ("a block in", 512),
        ("empty", 0),
        ("a byte short of the manifest's padding", whole.len() - 1025),
    ] {
        let cut = good.world.tmp.0.join("cut.tar");
        std::fs::write(&cut, whole.get(..at).unwrap()).unwrap();
        let fresh = good.world.fresh("cut");
        let _ = std::fs::remove_dir_all(fresh.data_dir.parent().unwrap());
        let (status, out, err) = restore_file(&fresh, &cut);
        assert_eq!(status, 1, "{what}: {err}");
        assert!(out.is_empty());
        assert!(
            err.contains("no manifest") || err.contains("cut short") || err.contains(NOT_AUTHENTIC),
            "{what}: {err}"
        );
        as_found(&fresh);
        assert!(!fresh.data_dir.join(DIR).exists(), "{what}");
    }
    // The two end blocks are padding after the manifest: an archive that has all of its entries and lacks them is whole enough.
    let unpadded = good.world.tmp.0.join("unpadded.tar");
    std::fs::write(&unpadded, whole.get(..whole.len() - 1024).unwrap()).unwrap();
    let (status, _, err) = restore_file(&good.world.fresh("unpadded"), &unpadded);
    assert_eq!(status, 0, "{err}");
    // Not an archive at all, and a file that is not there.
    let nonsense = good.world.tmp.0.join("nonsense.tar");
    std::fs::write(&nonsense, vec![0x61_u8; 5000]).unwrap();
    good.refused(&nonsense, "cut short or cannot be read");
    let fresh = good.world.fresh("missing");
    let (status, _, err) = restore_file(&fresh, &good.world.tmp.0.join("not-there.tar"));
    assert_eq!(status, 1);
    assert!(err.contains("could not be opened"), "{err}");
    as_found(&fresh);
}

#[test]
fn a_newer_store_is_refused_naming_both_and_an_older_one_is_restored_as_it_is_and_migrated_by_serve()
 {
    let Some(good) = good("tamper-schema") else {
        return;
    };
    let auth = authenticator(&good.world);
    // The store of a newer build, in an archive that is authentic (the maker holds the secret): refused for what it is.
    let mut newer = parts(&good.world, &good.archive);
    {
        let store = &mut newer.entry_mut("store.sqlite").3;
        let path = good.world.tmp.0.join("newer.sqlite");
        std::fs::write(&path, &*store).unwrap();
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute(
                "UPDATE schema_meta SET value = '99' WHERE key = 'schema_version'",
                [],
            )
            .unwrap();
        *store = std::fs::read(&path).unwrap();
    }
    newer.manifest.schema_version = 99;
    newer.refresh();
    let to = good.world.tmp.0.join("newer.tar");
    newer.write_sealed(&to, &auth);
    let err = good.refused(&to, "schema 99");
    assert!(
        err.contains(&format!(
            "schema {}",
            inklkunn_store::sqlite::REMOVAL_VERSION
        )),
        "both versions: {err}"
    );
    assert!(err.contains("newer inklkunn"), "{err}");
    // The store of the release before: a real schema 18 (every migration but the last), with the wikis it had.
    let mut older = parts(&good.world, &good.archive);
    {
        let live = older.entry_mut("store.sqlite").3.clone();
        let from = good.world.tmp.0.join("from19.sqlite");
        let to18 = good.world.tmp.0.join("schema18.sqlite");
        std::fs::write(&from, &live).unwrap();
        let conn = rusqlite::Connection::open(&to18).unwrap();
        for (version, sql) in inklkunn_store::sqlite::MIGRATIONS {
            if *version <= 18 {
                conn.execute_batch(sql).unwrap();
            }
        }
        conn.execute(
            "INSERT OR IGNORE INTO schema_meta (key, value) VALUES ('schema_version', '18')",
            [],
        )
        .unwrap();
        let columns: Vec<String> = {
            let mut s = conn
                .prepare("SELECT name FROM pragma_table_info('wikis')")
                .unwrap();
            s.query_map([], |r| r.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        };
        conn.execute("ATTACH DATABASE ?1 AS newer", [from.to_str().unwrap()])
            .unwrap();
        let list = columns.join(",");
        conn.execute_batch(&format!(
            "INSERT INTO wikis ({list}) SELECT {list} FROM newer.wikis;"
        ))
        .unwrap();
        conn.execute_batch("DETACH DATABASE newer; PRAGMA journal_mode=DELETE;")
            .unwrap();
        drop(conn);
        older.entry_mut("store.sqlite").3 = std::fs::read(&to18).unwrap();
    }
    older.manifest.schema_version = 18;
    older.refresh();
    let to = good.world.tmp.0.join("older.tar");
    older.write_sealed(&to, &auth);
    let fresh = good.world.fresh("older");
    let (status, out, err) = restore_file(&fresh, &to);
    assert_eq!(status, 0, "{err}");
    assert!(
        out.contains("store schema 18")
            && out.contains("an older schema")
            && out.contains("`inklkunn serve` migrates it"),
        "{out}"
    );
    // As it is: still schema 18 on disk, with its wikis; `serve` (the store's own opening) brings it forward.
    let on_disk: String = rusqlite::Connection::open(fresh.store_path())
        .unwrap()
        .query_row(
            "SELECT value FROM schema_meta WHERE key = 'schema_version'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(on_disk, "18");
    let migrated = SqliteStore::open(&fresh.store_path()).unwrap();
    let wikis = <dyn inklkunn_store::WikiStore>::list(&migrated).unwrap();
    assert_eq!(wikis.len(), 2);
    let after: String = rusqlite::Connection::open(fresh.store_path())
        .unwrap()
        .query_row(
            "SELECT value FROM schema_meta WHERE key = 'schema_version'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(after, inklkunn_store::sqlite::SCHEMA_VERSION.to_string());
}

#[test]
fn an_authentic_archive_whose_repository_does_not_verify_is_refused_and_a_sound_one_is_not() {
    let Some(good) = good("tamper-verify") else {
        return;
    };
    let auth = authenticator(&good.world);
    // The maker holds the secret, so the manifest is right about every byte, and a repository that is damaged says "sound": prikk
    // is what catches it, on the restore, after the tag and the checksums have passed.
    let victim = good.a_repository_file();
    let mut parts = parts(&good.world, &good.archive);
    for b in parts.entry_mut(&victim).3.iter_mut().take(64) {
        *b ^= 0xff;
    }
    parts.refresh();
    let to = good.world.tmp.0.join("damaged.tar");
    parts.write_sealed(&to, &auth);
    // Nothing is moved into place before prikk has had its say: no step of the move is reached, and the destination is as found.
    let seen = std::sync::Mutex::new(Vec::new());
    let observe = |step: Step<'_>| {
        seen.lock().unwrap().push(format!("{step:?}"));
        ControlFlow::Continue(())
    };
    let fresh = good.world.fresh("verify-steps");
    let (status, _, said) = restore_observed(&fresh, &to, &observe);
    assert_eq!(status, 1, "{said}");
    let seen = seen.into_inner().unwrap();
    assert!(seen.iter().any(|s| s == "AccessCleared"), "{seen:?}");
    assert!(
        !seen
            .iter()
            .any(|s| s.starts_with("Move") || s.starts_with("AllMoved")),
        "a move began before the repositories were checked: {seen:?}"
    );
    as_found(&fresh);
    let err = good.refused(&to, "after the restore");
    assert!(err.contains("nothing was restored"), "{err}");
    // And a manifest that says a wiki is flagged that the store does not: not what the backup made.
    let mut lying = self::parts(&good.world, &good.archive);
    lying.manifest.wikis.first_mut().unwrap().state = State::Flagged;
    let to = good.world.tmp.0.join("lying.tar");
    lying.write_sealed(&to, &auth);
    good.refused(
        &to,
        "flagged in one of the store and the manifest and not in the other",
    );
    // A wiki the manifest names and the archive has no repository for; a repository no wiki is named for.
    let mut missing = self::parts(&good.world, &good.archive);
    missing.manifest.wikis.first_mut().unwrap().id = inklkunn_store::WikiId::new().to_string();
    let to = good.world.tmp.0.join("missing.tar");
    missing.write_sealed(&to, &auth);
    good.refused(&to, "the archive has no repository for");
    let mut unnamed = self::parts(&good.world, &good.archive);
    unnamed.manifest.wikis.pop();
    let to = good.world.tmp.0.join("unnamed.tar");
    unnamed.write_sealed(&to, &auth);
    good.refused(&to, "the manifest names no wiki for");
    // The untouched archive restores.
    let (status, _, err) = restore_file(&good.world.fresh("ok"), &good.archive);
    assert_eq!(status, 0, "{err}");
}
