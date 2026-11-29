#![allow(clippy::expect_used, clippy::unwrap_used)]
//! The archive's format: the names of its entries, the layout, and the manifest's authentication.

use super::*;

struct Dir(std::path::PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn authenticator(tag: &str, secret: &str) -> (Dir, BackupAuthenticator) {
    let dir = std::env::temp_dir().join(format!("inklkunn-archive-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("secret");
    std::fs::write(&file, secret).unwrap();
    let auth = BackupAuthenticator::open(&file).unwrap();
    (Dir(dir), auth)
}

fn manifest() -> Manifest {
    Manifest {
        format: FORMAT.to_owned(),
        created_at: 1_800_000_000,
        backup_id: "0123456789abcdef0123456789abcdef".to_owned(),
        inklkunn: "0.5.0".to_owned(),
        prikk: "0.55.0".to_owned(),
        schema_version: 19,
        entries: vec![
            Entry {
                path: "store.sqlite".to_owned(),
                kind: Kind::File,
                mode: 0o600,
                size: 4096,
                sha256: Some("ab".repeat(32)),
            },
            Entry {
                path: "wikis".to_owned(),
                kind: Kind::Dir,
                mode: 0o755,
                size: 0,
                sha256: None,
            },
        ],
        wikis: vec![WikiEntry {
            id: "01939d33-1111-7222-8333-444444444444".to_owned(),
            slug: "handbook".to_owned(),
            format: Some("8".to_owned()),
            tip: Some("cd".repeat(32)),
            state: State::Flagged,
            findings: vec!["recorded: verification failed".to_owned()],
        }],
    }
}

#[test]
fn a_name_is_relative_plain_and_bounded() {
    for good in [
        "store.sqlite",
        "keys/store.json",
        "wikis/01/0123/a b/c.txt",
        "wikis/",
    ] {
        assert!(entry_path(good.as_bytes()).is_ok(), "{good}");
    }
    // A directory's trailing slash (a tar writes one) is dropped.
    assert_eq!(entry_path(b"keys/").unwrap(), "keys");
    for (bad, why) in [
        ("/etc/passwd", NameFault::Escapes),
        ("../outside", NameFault::Escapes),
        ("a/../b", NameFault::Escapes),
        ("a/..", NameFault::Escapes),
        ("a//b", NameFault::Malformed),
        ("a/./b", NameFault::Malformed),
        (".", NameFault::Malformed),
        ("", NameFault::Malformed),
        ("a\nb", NameFault::Unreadable),
        ("a\0b", NameFault::Unreadable),
    ] {
        assert_eq!(entry_path(bad.as_bytes()), Err(why), "{bad:?}");
    }
    assert_eq!(entry_path(&[0xff, 0xfe]), Err(NameFault::Unreadable));
    assert_eq!(
        entry_path("x".repeat(MAX_PATH_BYTES + 1).as_bytes()),
        Err(NameFault::TooLong)
    );
    assert_eq!(
        entry_path(format!("a/{}", "y".repeat(MAX_COMPONENT_BYTES + 1)).as_bytes()),
        Err(NameFault::TooLong)
    );
    let deep = vec!["d"; MAX_DEPTH + 1].join("/");
    assert_eq!(entry_path(deep.as_bytes()), Err(NameFault::TooLong));
    let deepest = vec!["d"; MAX_DEPTH].join("/");
    assert!(entry_path(deepest.as_bytes()).is_ok());
}

#[test]
fn a_hostile_name_cannot_shape_the_line_it_is_shown_in() {
    let shown = shown(b"a\n\x1b[31mred\"\x00");
    assert!(
        !shown.contains('\n') && !shown.contains('\x1b') && !shown.contains('\0'),
        "{shown}"
    );
    assert!(shown.starts_with('`') && shown.ends_with('`'));
    let long = super::shown("z".repeat(500).as_bytes());
    assert!(long.len() < 140, "{long}");
}

#[test]
fn only_what_a_backup_writes_has_a_place_in_the_layout() {
    let id = "01939d33-1111-7222-8333-444444444444";
    let shard = &id[..2];
    for (path, kind) in [
        ("store.sqlite", Kind::File),
        ("manifest.json", Kind::File),
        ("keys", Kind::Dir),
        ("keys/store.json", Kind::File),
        (&format!("keys/{id}.key.json"), Kind::File),
        ("wikis", Kind::Dir),
        (&format!("wikis/{shard}"), Kind::Dir),
        (&format!("wikis/{shard}/{id}"), Kind::Dir),
        (&format!("wikis/{shard}/{id}/.prikk"), Kind::Dir),
        (&format!("wikis/{shard}/{id}/.prikk/FORMAT"), Kind::File),
        (&format!("wikis/{shard}/{id}/pages/Help.md"), Kind::File),
    ] {
        assert!(in_layout(path, kind), "{path}");
    }
    for (path, kind) in [
        // Another name at the top, a file where a directory goes and the other way round.
        ("status.json", Kind::File),
        ("operator.secret", Kind::File),
        ("store.sqlite", Kind::Dir),
        ("keys", Kind::File),
        ("manifest.json", Kind::Dir),
        (".restoring", Kind::Dir),
        (".backup-0123456789abcdef", Kind::Dir),
        // The key directory holds the header and wiki records, nothing else (not the lock the key store makes).
        ("keys/.create.lock", Kind::File),
        ("keys/other.json", Kind::File),
        ("keys/deeper/store.json", Kind::File),
        // A shard of two hex digits, a wiki id of its own shard.
        ("wikis/zz", Kind::Dir),
        ("wikis/0", Kind::Dir),
        (&format!("wikis/{shard}/not-an-id"), Kind::Dir),
        (&format!("wikis/ff/{id}"), Kind::Dir),
        // A file among the shards.
        (&format!("wikis/{shard}/{id}"), Kind::File),
        (&format!("wikis/ff/{id}/x"), Kind::File),
        // A lock file, a creation mark or a scratch directory beside the repository is not the repository.
        (&format!("wikis/{shard}/{id}.lock"), Kind::File),
        (&format!("wikis/{shard}/{id}.scratch"), Kind::Dir),
    ] {
        assert!(!in_layout(path, kind), "{path} {kind:?}");
    }
}

#[test]
fn a_manifest_is_sealed_and_opened_by_its_tag_and_nothing_else_passes() {
    let (_dir, auth) = authenticator("seal", "backup-test-secret-0123456789");
    let sealed = seal(manifest(), &auth).unwrap();
    assert_eq!(open_signed(&sealed, &auth).unwrap(), manifest());
    // Another secret: refused, and nothing of the manifest is read.
    let (_other, other) = authenticator("other", "a-different-secret-0123456789");
    assert_eq!(
        open_signed(&sealed, &other),
        Err(ManifestFault::NotAuthentic)
    );
    // A changed byte anywhere a value is: the size of a file, a checksum, a flag, the time.
    let text = String::from_utf8(sealed.clone()).unwrap();
    for (from, to) in [
        ("\"size\":4096", "\"size\":4097"),
        ("\"flagged\"", "\"verified\""),
        ("\"created_at\":1800000000", "\"created_at\":1800000001"),
        // N-9: the id is covered by the tag like every other field.
        (
            "\"backup_id\":\"0123456789abcdef0123456789abcdef\"",
            "\"backup_id\":\"0123456789abcdef0123456789abcdee\"",
        ),
        ("\"slug\":\"handbook\"", "\"slug\":\"handbook2\""),
        (&"ab".repeat(32), &"ac".repeat(32)),
    ] {
        assert!(text.contains(from), "{from}");
        let changed = text.replacen(from, to, 1);
        assert_eq!(
            open_signed(changed.as_bytes(), &auth),
            Err(ManifestFault::NotAuthentic),
            "{from}"
        );
    }
    // A manifest rewritten to match its changed files, with the tag it had: refused. (The tag is over the manifest, not the files.)
    let mut rewritten = manifest();
    rewritten.entries.first_mut().unwrap().sha256 = Some("00".repeat(32));
    let signed = Signed {
        manifest: rewritten,
        hmac: serde_json::from_slice::<Signed>(&sealed).unwrap().hmac,
    };
    assert_eq!(
        open_signed(&serde_json::to_vec(&signed).unwrap(), &auth),
        Err(ManifestFault::NotAuthentic)
    );
    // Not a tag, not hex, an empty tag, not JSON, an unknown member: all the same refusal.
    let tag = serde_json::from_slice::<Signed>(&sealed).unwrap().hmac;
    for bad in [
        text.replacen(&tag, "", 1),
        r#"{"manifest":{},"hmac":"zz"}"#.to_owned(),
        "not json".to_owned(),
        String::new(),
        text.replacen("{\"manifest\"", "{\"extra\":1,\"manifest\"", 1),
    ] {
        assert_eq!(
            open_signed(bad.as_bytes(), &auth),
            Err(ManifestFault::NotAuthentic),
            "{bad}"
        );
    }
}

#[test]
fn the_tag_covers_what_the_manifest_means_and_not_how_it_is_spaced() {
    // Both sides tag the canonical bytes of the typed value, so a manifest read from a pretty-printed file verifies and a backup
    // whose tag was made over another encoding does not (the encoding the restore reads is the encoding the backup tagged).
    let (_dir, auth) = authenticator("spacing", "backup-test-secret-0123456789");
    let sealed = seal(manifest(), &auth).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&sealed).unwrap();
    let pretty = serde_json::to_vec_pretty(&value).unwrap();
    assert_ne!(pretty, sealed);
    assert_eq!(open_signed(&pretty, &auth).unwrap(), manifest());
    // A tag over the pretty bytes (a writer that tagged another encoding than the reader checks) is not accepted.
    let other_encoding = serde_json::to_vec_pretty(&manifest()).unwrap();
    let wrong = Signed {
        manifest: manifest(),
        hmac: hex(&auth.tag(&other_encoding)),
    };
    assert_eq!(
        open_signed(&serde_json::to_vec(&wrong).unwrap(), &auth),
        Err(ManifestFault::NotAuthentic)
    );
}

#[test]
fn an_authentic_manifest_of_another_format_is_refused_by_name() {
    let (_dir, auth) = authenticator("format", "backup-test-secret-0123456789");
    let mut newer = manifest();
    newer.format = "inklkunn-backup/2".to_owned();
    let sealed = seal(newer, &auth).unwrap();
    assert_eq!(
        open_signed(&sealed, &auth),
        Err(ManifestFault::Format("inklkunn-backup/2".to_owned()))
    );
}

#[test]
fn a_moment_is_said_in_utc_to_the_second() {
    assert_eq!(utc(0), "1970-01-01 00:00:00 UTC");
    assert_eq!(utc(1_800_000_000), "2027-01-15 08:00:00 UTC");
    assert_eq!(utc(951_782_400), "2000-02-29 00:00:00 UTC");
    assert_eq!(utc(-1), "1969-12-31 23:59:59 UTC");
}

#[test]
fn hex_is_read_back_and_nothing_else_is() {
    assert_eq!(hex(&[0, 1, 0xab, 0xff]), "0001abff");
    assert_eq!(unhex("0001ABff").unwrap(), vec![0, 1, 0xab, 0xff]);
    assert_eq!(unhex("abc"), None);
    assert_eq!(unhex("zz"), None);
    assert_eq!(unhex("é"), None);
}

const WIKI: &str = "01939d33-1111-7222-8333-444444444444";

fn file_entry(path: &str) -> Entry {
    Entry {
        path: path.to_owned(),
        kind: Kind::File,
        mode: 0o600,
        size: 1,
        sha256: Some("ab".repeat(32)),
    }
}

fn dir_entry(path: &str) -> Entry {
    Entry {
        path: path.to_owned(),
        kind: Kind::Dir,
        mode: 0o700,
        size: 0,
        sha256: None,
    }
}

/// A manifest a backup of one wiki makes: the store, the keys with their header, the repository.
fn sound() -> Manifest {
    let shard = WIKI.get(..2).unwrap();
    let mut m = manifest();
    m.entries = vec![
        file_entry("store.sqlite"),
        dir_entry("keys"),
        file_entry("keys/store.json"),
        file_entry(&format!("keys/{WIKI}.key.json")),
        dir_entry("wikis"),
        dir_entry(&format!("wikis/{shard}")),
        dir_entry(&format!("wikis/{shard}/{WIKI}")),
        file_entry(&format!("wikis/{shard}/{WIKI}/page.md")),
    ];
    m.wikis.first_mut().unwrap().id = WIKI.to_owned();
    m
}

#[test]
fn the_one_judge_of_a_manifest_passes_what_a_backup_makes_and_refuses_what_a_restore_would() {
    assert_eq!(validate_manifest(&sound()), Ok(()));
    let shard = WIKI.get(..2).unwrap();
    let refused = |change: &dyn Fn(&mut Manifest), words: &str| {
        let mut m = sound();
        change(&mut m);
        let u = validate_manifest(&m).unwrap_err();
        assert!(u.why.contains(words), "{u:?} for {words}");
        assert!(!u.of.contains('\n') && u.of.starts_with('`'), "{u:?}");
    };
    // N-9: an id is 32 lower-case hex digits and nothing else.
    for bad in [
        "",
        "0123456789abcdef0123456789abcde",
        "0123456789abcdef0123456789abcdef0",
        "0123456789ABCDEF0123456789ABCDEF",
        "0123456789abcdef0123456789abcdeg",
    ] {
        refused(&|m| m.backup_id = bad.to_owned(), "no backup id");
    }
    // Names: the restore's own judge, for files and for directories.
    refused(
        &|m| m.entries.push(file_entry("../escape")),
        "not a name a backup keeps",
    );
    refused(
        &|m| m.entries.push(file_entry("/etc/passwd")),
        "not a name a backup keeps",
    );
    refused(
        &|m| m.entries.push(dir_entry("keys/with\nnewline")),
        "not a name a backup keeps",
    );
    refused(
        &|m| m.entries.push(file_entry("keys/")),
        "not a name a backup keeps",
    );
    refused(
        &|m| m.entries.push(file_entry("status.json")),
        "not part of what a backup holds",
    );
    refused(
        &|m| m.entries.push(file_entry("manifest.json")),
        "does not list itself",
    );
    refused(
        &|m| m.entries.push(file_entry("store.sqlite")),
        "named twice",
    );
    let deep = format!("wikis/{shard}/{WIKI}/{}", vec!["d"; MAX_DEPTH].join("/"));
    refused(
        &|m| m.entries.push(file_entry(&deep)),
        "not a name a backup keeps",
    );
    let long = format!(
        "wikis/{shard}/{WIKI}/{}",
        "n".repeat(MAX_COMPONENT_BYTES + 1)
    );
    refused(
        &|m| m.entries.push(file_entry(&long)),
        "not a name a backup keeps",
    );
    // Shapes.
    refused(
        &|m| m.entries.first_mut().unwrap().sha256 = None,
        "an entry of its kind",
    );
    refused(
        &|m| m.entries.first_mut().unwrap().sha256 = Some("AB".repeat(32)),
        "an entry of its kind",
    );
    refused(
        &|m| m.entries.get_mut(1).unwrap().size = 5,
        "an entry of its kind",
    );
    refused(
        &|m| m.entries.first_mut().unwrap().mode = 0o4755,
        "permission bits",
    );
    // Directories: every entry has its own in the manifest.
    refused(
        &|m| m.entries.retain(|e| e.path != "keys"),
        "no directory in the manifest",
    );
    refused(
        &|m| m.entries.push(file_entry("keys/deep/er.json")),
        "not part of what a backup holds",
    );
    // Wikis and repositories.
    refused(
        &|m| m.wikis.first_mut().unwrap().id = "not-an-id".to_owned(),
        "not a wiki id",
    );
    refused(
        &|m| {
            let twin = m.wikis.first().cloned().unwrap();
            m.wikis.push(twin)
        },
        "twice among the wikis",
    );
    refused(
        &|m| m.wikis.first_mut().unwrap().id = inklkunn_store::WikiId::new().to_string(),
        "has no repository for",
    );
    refused(&|m| m.wikis.clear(), "names no wiki for");
    // No store. (Key records without their header are the restore's refusal, not the manifest's: see `keys_without_header`.)
    refused(
        &|m| m.entries.retain(|e| e.path != "store.sqlite"),
        "holds no store",
    );
    // The bounds: the number of entries, and the manifest's own size.
    refused(
        &|m| {
            m.entries = (0..=MAX_ENTRIES)
                .map(|_| file_entry("store.sqlite"))
                .collect();
        },
        "more entries",
    );
    refused(
        &|m| m.wikis.first_mut().unwrap().findings = vec!["x".repeat(MAX_MANIFEST_BYTES as usize)],
        "larger than a manifest",
    );
}
