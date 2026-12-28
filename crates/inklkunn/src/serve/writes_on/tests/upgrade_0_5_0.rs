#![allow(clippy::expect_used, clippy::unwrap_used)]
//! M66 (0.6.0's R-0; W-9): **the store a 0.5.0 binary made is opened by this tree, which makes the two proposal-window indexes
//! at the opening, and is then opened again by the 0.5.0 release binary, which reads it.** The schema version is 19 throughout
//! (no migration): the indexes are made by `CREATE INDEX IF NOT EXISTS` when the store is opened, and the build before this one
//! checks the version and nothing else, so it opens a store that has them.
//!
//! **The data directory is made by the 0.5.0 release binary** (the asset `ci.yml` and `release.yml` are to install and check
//! against a recorded checksum, built from commit `0229025`), run as a process, through `upgrade.rs` (the one file that starts a
//! release binary): it makes a wiki and two accounts by invitation, a change is proposed and accepted, and another proposal is
//! left open, so that the windows have an opening, a decision and an opening that has no decision. 0.5.0's own answers are
//! kept: the proposals `listProposals` lists, and the feed. The store has **neither index** (it is what 0.5.0 left).
//!
//! **Then this tree's server opens the same directory**, as `serve` does: the store's schema is 19 and **both indexes are
//! there**, and its answers are the same proposals. **Then the 0.5.0 binary serves the directory again**: it opens it, reads
//! both windows (the list and the feed) and says the same, and the store's schema is still 19.
//!
//! Needs prikk and the 0.5.0 binary. Without prikk the test prints `skipping: prikk not on PATH` (counted by `EXPECTED_SKIPS`);
//! with prikk and without the binary it prints `skipping: inklkunn 0.5.0 not found`, a line the with-prikk run in CI is to fail
//! on (`WITH_PRIKK_GUARDED`) once CI installs the binary.

use super::api::API;
use super::knowledge::{approve_and_accept, ids_after, signed_into_history};
use super::upgrade::{
    OldServer, age_the_creation_check, bare_world, binary_0_5_0, old_cli, old_invite, redeem,
    schema_of, settled,
};
use super::*;

/// One line of what the run did and saw, printed as it happens.
fn say(what: &str) {
    eprintln!("upgrade 0.5.0 -> this tree -> 0.5.0: {what}");
}

/// The names of the indexes a store file holds on `proposals`.
fn indexes_on_proposals(store: &Path) -> Vec<String> {
    let db =
        rusqlite::Connection::open_with_flags(store, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let mut statement = db
        .prepare("SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 'proposals'")
        .unwrap();
    statement
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// The ids `listProposals` gives, in order, and the feed's body, as read through `reader`.
fn windows(reader: &mut Browser) -> (Vec<String>, String) {
    let listed = reader.get(&format!("{API}/proposals"));
    assert_eq!(listed.status, 200, "{}\n{}", listed.head, listed.body);
    let feed = reader.get("/handbook/-/proposals.atom");
    assert_eq!(feed.status, 200, "{}\n{}", feed.head, feed.body);
    (ids_after(&listed.body, "\"id\":\""), feed.body)
}

#[test]
fn a_store_the_0_5_0_binary_made_gets_the_window_indexes_here_and_is_read_again_by_0_5_0() {
    let Some(prikk) = crate::keys::tests::prikk_probes::prikk_first() else {
        return;
    };
    let Some(old) = binary_0_5_0() else {
        return;
    };
    let world = bare_world(&prikk, "upgrade-0-5-0");
    let store_file = world.settings.store_path();

    // ---- 0.5.0 makes the wiki, two accounts and proposals; its windows are read as it answers them
    say(&format!("the data directory is made by {}", old.display()));
    let (status, created, err) = old_cli(
        &old,
        &world,
        &[
            "wiki",
            "create",
            "handbook",
            "--name",
            "Handbook",
            "--visibility",
            "public",
        ],
    );
    assert_eq!(status, 0, "{err}");
    assert!(created.contains("created wiki handbook"), "{created}");
    let maintainer_link = old_invite(&old, &world, Role::Maintainer);
    let contributor_link = old_invite(&old, &world, Role::Contributor);

    age_the_creation_check(&world);
    let started = now();
    let server = OldServer::start(&old, &world);
    let mut maya = redeem(&server, &maintainer_link, "maya", "Maya Maintainer");
    let mut noor = redeem(&server, &contributor_link, "noor", "Noor Contributor");
    let decided = propose_edit(&mut noor, "Help", "Say which brackets", clarify_reading);
    signed_into_history(&approve_and_accept(&mut maya, &decided));
    let open = propose_edit(&mut noor, "Help", "Say that it says so", say_so);
    let mut reader = server.browser();
    settled(&world, started);
    let (listed_by_0_5_0, feed_by_0_5_0) = windows(&mut reader);
    for id in [&decided, &open] {
        assert!(
            listed_by_0_5_0.contains(id),
            "0.5.0 lists {id}: {listed_by_0_5_0:?}"
        );
        assert!(
            feed_by_0_5_0.contains(&format!("/handbook/-/proposals/{id}")),
            "0.5.0's feed has {id}: {feed_by_0_5_0}"
        );
    }
    let first_log = server.stop();
    assert_eq!(schema_of(&store_file), 19, "0.5.0 writes store schema 19");
    let before = indexes_on_proposals(&store_file);
    for index in ["proposals_sent_at", "proposals_closed_at"] {
        assert!(
            !before.iter().any(|name| name == index),
            "0.5.0's store has {index}: {before:?}"
        );
    }
    say("0.5.0's server is stopped; the store is at schema 19 with neither window index");

    // ---- this tree opens the same directory, as `serve` does
    let running = Running::start(&world);
    assert_eq!(
        schema_of(&store_file),
        19,
        "the indexes are no migration: the version is the one 0.5.0 wrote"
    );
    let after = indexes_on_proposals(&store_file);
    for index in ["proposals_sent_at", "proposals_closed_at"] {
        assert!(
            after.iter().any(|name| name == index),
            "opening the store made no {index}: {after:?}"
        );
    }
    let (listed_here, feed_here) = windows(&mut running.browser());
    assert_eq!(
        listed_here, listed_by_0_5_0,
        "the list is the same, in the same order"
    );
    for id in [&decided, &open] {
        assert!(
            feed_here.contains(&format!("/handbook/-/proposals/{id}")),
            "{feed_here}"
        );
    }
    let here_log = running.stop();
    say(
        "this tree opened the directory: schema 19, both window indexes made, the same list and feed",
    );

    // ---- 0.5.0 opens the directory again and reads it
    let again = OldServer::start(&old, &world);
    let (listed_again, feed_again) = windows(&mut again.browser());
    assert_eq!(
        listed_again, listed_by_0_5_0,
        "0.5.0 reads the store this tree opened, and lists what it listed"
    );
    for id in [&decided, &open] {
        assert!(
            feed_again.contains(&format!("/handbook/-/proposals/{id}")),
            "{feed_again}"
        );
    }
    let second_log = again.stop();
    assert_eq!(
        schema_of(&store_file),
        19,
        "0.5.0 opened the store and left its version alone"
    );
    assert!(
        indexes_on_proposals(&store_file).len() >= after.len(),
        "0.5.0 did not remove an index it does not know"
    );
    say("0.5.0 opened the store this tree had opened, and read both windows");
    let printed = [first_log, here_log, second_log].join("\n");
    assert!(!printed.contains(SECRET), "a secret reached a log");
    let _ = &world.tmp;
}

/// Every file and directory under `root` by its path from `root`: a file's bytes, a directory as `None`. What one run of a command
/// left in a data directory is what differs between two of these.
fn contents_of(root: &Path) -> std::collections::BTreeMap<String, Option<Vec<u8>>> {
    fn walk(
        root: &Path,
        at: &Path,
        into: &mut std::collections::BTreeMap<String, Option<Vec<u8>>>,
    ) {
        for entry in std::fs::read_dir(at).unwrap() {
            let path = entry.unwrap().path();
            let name = path.strip_prefix(root).unwrap().display().to_string();
            if path.is_dir() {
                into.insert(name, None);
                walk(root, &path, into);
            } else {
                into.insert(name, Some(std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut into = std::collections::BTreeMap::new();
    walk(root, root, &mut into);
    into
}

/// What a store file holds, as a reader of it sees it (through its write-ahead log, as a server does): every object of the schema
/// (kind, name, SQL) and every row of every table, as text, sorted. **Two stores with equal contents are the same store**,
/// whether or not the log has been folded into the file.
pub(super) fn logical_content(store: &Path) -> Vec<(String, Vec<String>)> {
    let db =
        rusqlite::Connection::open_with_flags(store, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let mut objects = db
        .prepare("SELECT type, name, sql FROM sqlite_master ORDER BY type, name")
        .unwrap();
    let mut content: Vec<(String, Vec<String>)> = objects
        .query_map([], |row| {
            let (kind, name, sql): (String, String, Option<String>) =
                (row.get(0)?, row.get(1)?, row.get(2)?);
            Ok((format!("{kind} {name}"), vec![sql.unwrap_or_default()]))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let tables: Vec<String> = content
        .iter()
        .filter_map(|(label, _)| label.strip_prefix("table "))
        .filter(|name| !name.starts_with("sqlite_"))
        .map(str::to_owned)
        .collect();
    for table in tables {
        let mut rows = db.prepare(&format!("SELECT * FROM \"{table}\"")).unwrap();
        let width = rows.column_count();
        let mut found: Vec<String> = rows
            .query_map([], |row| {
                let mut line = String::new();
                for column in 0..width {
                    line.push_str(&format!("{:?}|", row.get_ref(column)?));
                }
                Ok(line)
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        found.sort();
        content.push((format!("rows of {table}"), found));
    }
    content
}

/// Is `path` a file the backup is allowed to leave different? **The store's three files**: the backup opens the store read-write (a
/// consistent copy needs it) and a store 0.5.0's server left has its write-ahead log folded into the file by that opening, which changes
/// the file's bytes and not what it holds (`logical_content` is the proof of that); and **a wiki's write-lock file**, whose few bytes
/// name the last holder of the lock the backup took and let go of. Nothing else may differ.
fn may_differ_after_a_backup(path: &str) -> bool {
    matches!(
        path,
        "store.sqlite" | "store.sqlite-wal" | "store.sqlite-shm"
    ) || (path.starts_with("wikis/") && path.ends_with(".lock"))
}

/// The paths at which two `contents_of` differ: one that is in only one of them, or whose bytes differ.
fn differences(
    before: &std::collections::BTreeMap<String, Option<Vec<u8>>>,
    after: &std::collections::BTreeMap<String, Option<Vec<u8>>>,
) -> Vec<String> {
    let mut paths: Vec<&String> = before.keys().chain(after.keys()).collect();
    paths.sort();
    paths.dedup();
    paths
        .into_iter()
        .filter(|path| before.get(*path) != after.get(*path))
        .cloned()
        .collect()
}

/// Empty directories to restore into, under the same secret and prikk as `source`: a world with no wiki yet.
fn restore_target(source: &World, tag: &str) -> World {
    let tmp = dir(&std::env::temp_dir(), tag);
    let shm = dir(Path::new("/dev/shm"), tag);
    let data_dir = tmp.0.join("data");
    let settings = Settings {
        key_dir: data_dir.join("keys"),
        data_dir,
        secret_file: source.settings.secret_file.clone(),
        seed_dir: shm.0.clone(),
        prikk: source.settings.prikk.clone(),
        dev_unconfined: true,
    };
    World {
        tmp,
        _shm: shm,
        settings,
        store: Arc::new(SqliteStore::open_in_memory().unwrap()),
        wiki: source.wiki.clone(),
    }
}

/// Plan criterion 6, its last clause: **a backup taken with this tree's binary before the first start of the new version** of a store
/// the 0.5.0 binary made. `backup` opens the store as it is (it never migrates and never makes the two window indexes, which a store's
/// opening makes), so the live directory is as 0.5.0 left it, the archive says schema 19, a restore gives the directory the same, this
/// tree's server then makes the indexes, and the 0.5.0 binary serves the restored directory and lists what it listed.
#[test]
fn a_backup_taken_by_this_tree_of_the_store_the_0_5_0_binary_made_changes_nothing_and_restores_and_serves()
 {
    let Some(prikk) = crate::keys::tests::prikk_probes::prikk_first() else {
        return;
    };
    let Some(old) = binary_0_5_0() else {
        return;
    };
    let world = bare_world(&prikk, "upgrade-0-5-0-backup");
    let store_file = world.settings.store_path();

    // ---- 0.5.0 makes the wiki, two accounts and proposals, exactly as the first test does
    say(&format!("the data directory is made by {}", old.display()));
    let (status, _, err) = old_cli(
        &old,
        &world,
        &[
            "wiki",
            "create",
            "handbook",
            "--name",
            "Handbook",
            "--visibility",
            "public",
        ],
    );
    assert_eq!(status, 0, "{err}");
    let maintainer_link = old_invite(&old, &world, Role::Maintainer);
    let contributor_link = old_invite(&old, &world, Role::Contributor);
    age_the_creation_check(&world);
    let started = now();
    let server = OldServer::start(&old, &world);
    let mut maya = redeem(&server, &maintainer_link, "maya", "Maya Maintainer");
    let mut noor = redeem(&server, &contributor_link, "noor", "Noor Contributor");
    let decided = propose_edit(&mut noor, "Help", "Say which brackets", clarify_reading);
    signed_into_history(&approve_and_accept(&mut maya, &decided));
    let open = propose_edit(&mut noor, "Help", "Say that it says so", say_so);
    let mut reader = server.browser();
    settled(&world, started);
    let (listed_by_0_5_0, feed_by_0_5_0) = windows(&mut reader);
    for id in [&decided, &open] {
        assert!(listed_by_0_5_0.contains(id), "{listed_by_0_5_0:?}");
        assert!(
            feed_by_0_5_0.contains(&format!("/handbook/-/proposals/{id}")),
            "{feed_by_0_5_0}"
        );
    }
    let first_log = server.stop();
    let window_indexes = ["proposals_sent_at", "proposals_closed_at"];
    assert_eq!(schema_of(&store_file), 19, "0.5.0 writes store schema 19");
    let before = indexes_on_proposals(&store_file);
    assert!(
        window_indexes
            .iter()
            .all(|index| !before.iter().any(|name| name == index)),
        "0.5.0's store has a window index: {before:?}"
    );
    let content_before = logical_content(&store_file);
    let live_before = contents_of(&world.settings.data_dir);
    say(
        "0.5.0's server is stopped: schema 19, neither window index; the directory's contents are kept",
    );

    // ---- this tree's backup, before this tree's server has ever started
    let archive_file = world.tmp.0.join("before-the-first-start.tar");
    let (status, out, err) = world.cli(&["backup", "--to", archive_file.to_str().unwrap()]);
    assert_eq!(status, 0, "{out}\n{err}");
    assert_eq!(err.matches(crate::backup::WARNING).count(), 1, "{err}");
    let backup_id = err
        .lines()
        .last()
        .and_then(|line| line.strip_prefix("backup id: "))
        .unwrap_or_else(|| panic!("no backup id as the last line of {err}"))
        .to_owned();

    // ---- the backup changed nothing in the live directory: no migration, no index, no file added or taken away, and nothing
    //      held differently (the store's log may be folded into its file, and a lock's few bytes name its last holder)
    assert_eq!(schema_of(&store_file), 19, "the backup migrated the store");
    let after_backup = indexes_on_proposals(&store_file);
    assert!(
        window_indexes
            .iter()
            .all(|index| !after_backup.iter().any(|name| name == index)),
        "the backup opened the store as a server does and made a window index: {after_backup:?}"
    );
    let live_after = contents_of(&world.settings.data_dir);
    let changed = differences(&live_before, &live_after);
    let unexplained: Vec<&String> = changed
        .iter()
        .filter(|path| !may_differ_after_a_backup(path))
        .collect();
    assert!(
        unexplained.is_empty(),
        "the backup changed the live directory at: {unexplained:?}"
    );
    for path in &changed {
        assert!(
            live_before.contains_key(path) && live_after.contains_key(path),
            "the backup added or removed {path}"
        );
    }
    assert_eq!(
        logical_content(&store_file),
        content_before,
        "the backup changed what the store holds"
    );
    // the manifest, authentic under the operator's secret, says schema 19 and the one wiki
    let entries = crate::backup::testing::read_tar(&archive_file);
    let manifest = {
        let last = entries.last().expect("an entry");
        assert_eq!(last.0, crate::backup::archive::MANIFEST);
        let auth = inklkunn_core::BackupAuthenticator::open(&world.settings.secret_file).unwrap();
        crate::backup::archive::open_signed(&last.3, &auth).expect("an authentic manifest")
    };
    assert_eq!(manifest.schema_version, 19, "the archive says schema 19");
    assert_eq!(manifest.backup_id, backup_id);
    assert_eq!(manifest.wikis.len(), 1, "{:?}", manifest.wikis);
    say(
        "this tree's backup: the live store holds what it held, no index and no file is added, and the archive says schema 19",
    );

    // ---- restored into empty directories: schema 19, still no window index
    let restored = restore_target(&world, "upgrade-0-5-0-restored");
    let restored_store = restored.settings.store_path();
    let (status, out, err) = restored.cli(&["restore", "--from", archive_file.to_str().unwrap()]);
    assert_eq!(status, 0, "{out}\n{err}");
    assert!(out.contains("1 wiki(s)"), "{out}");
    assert!(out.contains(&format!("backup id: {backup_id}")), "{out}");
    assert_eq!(schema_of(&restored_store), 19, "the restore migrated");
    let restored_indexes = indexes_on_proposals(&restored_store);
    assert!(
        window_indexes
            .iter()
            .all(|index| !restored_indexes.iter().any(|name| name == index)),
        "the restore made a window index: {restored_indexes:?}"
    );
    say("restored: schema 19, neither window index yet");

    // ---- this tree serves the restored directory: both indexes now, the same proposals
    let running = Running::start(&restored);
    assert_eq!(schema_of(&restored_store), 19);
    let made = indexes_on_proposals(&restored_store);
    for index in window_indexes {
        assert!(
            made.iter().any(|name| name == index),
            "serving the restored directory made no {index}: {made:?}"
        );
    }
    let (listed_here, feed_here) = windows(&mut running.browser());
    assert_eq!(
        listed_here, listed_by_0_5_0,
        "the restored directory lists what 0.5.0 listed, in the same order"
    );
    for id in [&decided, &open] {
        assert!(
            feed_here.contains(&format!("/handbook/-/proposals/{id}")),
            "{feed_here}"
        );
    }
    let here_log = running.stop();
    say("this tree served the restored directory: both indexes made, the same list and feed");

    // ---- the 0.5.0 binary serves the restored directory (no sessions: the wiki is public and the list is read anonymously)
    let again = OldServer::start(&old, &restored);
    let (listed_again, feed_again) = windows(&mut again.browser());
    assert_eq!(
        listed_again, listed_by_0_5_0,
        "0.5.0 reads the restored store and lists what it listed"
    );
    for id in [&decided, &open] {
        assert!(
            feed_again.contains(&format!("/handbook/-/proposals/{id}")),
            "{feed_again}"
        );
    }
    let second_log = again.stop();
    assert_eq!(
        schema_of(&restored_store),
        19,
        "0.5.0 left the version alone"
    );
    say("0.5.0 served the restored directory and listed the same proposals");
    let printed = [first_log, here_log, second_log].join("\n");
    assert!(!printed.contains(SECRET), "a secret reached a log");
    let _ = (&world.tmp, &restored.tmp);
}

/// The rows of `tombstones` a store file holds: (kind, reference, hides content), in the order they were made.
fn tombstone_rows(store: &Path) -> Vec<(String, Option<String>, bool)> {
    let db =
        rusqlite::Connection::open_with_flags(store, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let mut statement = db
        .prepare("SELECT item_kind, item_ref, hides_content FROM tombstones ORDER BY seq")
        .unwrap();
    statement
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get::<_, i64>(2)? == 1))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// RFC 011 A-T4 (0.6.0): **a per-file hide is a record the 0.5.0 store already has a place for** (no migration: the schema stays 19, no table,
/// no column, no value of a checked set), so the 0.5.0 release binary still opens, serves and exports the store this tree wrote after one.
/// This tree makes the wiki, brings an image and its sidecar in, and a maintainer hides that one file through its form; then the 0.5.0
/// binary opens the same directory and reads its pages, its moderation log and its changes, and exports it.
#[test]
fn a_store_this_tree_wrote_after_a_per_file_hide_is_opened_served_and_exported_by_the_0_5_0_binary()
{
    let Some(prikk) = crate::keys::tests::prikk_probes::prikk_first() else {
        return;
    };
    let Some(old) = binary_0_5_0() else {
        return;
    };
    let world = bare_world(&prikk, "upgrade-0-5-0-hide");
    let store_file = world.settings.store_path();

    // ---- this tree makes the wiki, brings the image in and hides it
    let (status, _, err) = world.cli(&[
        "wiki",
        "create",
        "handbook",
        "--name",
        "Handbook",
        "--visibility",
        "public",
    ]);
    assert_eq!(status, 0, "{err}");
    let folder = world.tmp.0.join("garden-folder");
    std::fs::create_dir_all(folder.join("attachments")).unwrap();
    std::fs::write(
        folder.join("attachments/garden.png"),
        b"\x89PNG\r\n\x1a\nA GARDEN",
    )
    .unwrap();
    std::fs::write(
        folder.join("attachments/garden.png.meta.yaml"),
        "license: CC0-1.0\nattribution: the gardener\n",
    )
    .unwrap();
    let (status, out, err) = world.cli(&[
        "wiki",
        "import-folder",
        "handbook",
        folder.to_str().unwrap(),
    ]);
    assert_eq!(status, 0, "{out}\n{err}");
    let running = Running::start(&world);
    let mut maya = join(
        &world,
        &running,
        "maya",
        "Maya Maintainer",
        Role::Maintainer,
    );
    let action = "/handbook/-/attachment-hide/garden.png";
    let page = maya.browser.get(action);
    assert_eq!(page.status, 200, "{}", page.body);
    let mut form = form_to(&page, action);
    let category = form
        .choices
        .iter()
        .find(|c| c.0 == "category")
        .map(|c| c.1.clone())
        .expect("a category");
    form.check("category", &category);
    let hid = maya.browser.submit(&form, None);
    assert_eq!(hid.status, 200, "{}\n{}", hid.head, hid.body);
    let on_content = wire(
        running.port,
        "GET",
        "/handbook/-/file/garden.png",
        &[(
            "Host".to_owned(),
            format!("localhost:{}", running.content_port),
        )],
        b"",
    );
    assert_eq!(
        on_content.status, 410,
        "{}\n{}",
        on_content.head, on_content.body
    );
    let here_log = running.stop();
    assert_eq!(
        schema_of(&store_file),
        19,
        "a per-file hide is no migration"
    );
    let rows = tombstone_rows(&store_file);
    assert_eq!(
        rows,
        [
            (
                "page-revision".to_owned(),
                Some("attachments/garden.png".to_owned()),
                true
            ),
            (
                "page-revision".to_owned(),
                Some("attachments/garden.png.meta.yaml".to_owned()),
                true
            ),
        ],
        "the hide of one file is the records of a page revision the store has always kept, one per path"
    );
    say(
        "this tree hid one file: two records of a page revision, each with its path, the schema still 19",
    );

    // ---- the 0.5.0 binary opens the directory and reads it
    let server = OldServer::start(&old, &world);
    let mut reader = server.browser();
    for path in [
        "/handbook/Help",
        "/handbook/-/moderation",
        "/handbook/-/changes",
    ] {
        let got = reader.get(path);
        assert_eq!(
            got.status, 200,
            "0.5.0 reads {path}: {}\n{}",
            got.head, got.body
        );
    }
    let log = reader.get("/handbook/-/moderation");
    assert!(
        log.body.contains("Hidden"),
        "0.5.0's moderation log lists the hide: {}",
        log.body
    );
    let there_log = server.stop();
    let dest = world.tmp.0.join("old-export");
    let (status, out, err) = old_cli(
        &old,
        &world,
        &[
            "wiki",
            "export",
            "handbook",
            "--bundle",
            dest.to_str().unwrap(),
        ],
    );
    assert_eq!(status, 0, "0.5.0 exports the store: {out}\n{err}");
    assert_eq!(schema_of(&store_file), 19, "0.5.0 left the version alone");
    assert_eq!(
        tombstone_rows(&store_file).len(),
        2,
        "0.5.0 added no record and took none away"
    );
    say(
        "0.5.0 opened the directory, read its pages, its moderation log and its changes, and exported it",
    );
    let printed = [here_log, there_log].join("\n");
    assert!(!printed.contains(SECRET), "a secret reached a log");
    let _ = &world.tmp;
}

/// The one key record in `world`'s key directory, as JSON.
fn key_record(world: &World) -> serde_json::Value {
    let file = std::fs::read_dir(&world.settings.key_dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.to_string_lossy().ends_with(".key.json"))
        .expect("a key record");
    serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
}

/// Y-1 (0.6.0): **a retirement begun while prikk would not list its trust store, and unfinished, marks the key record, and
/// the 0.5.0 binary refuses that record** (read as a whole list it would say a key was added outside inklkunn when none
/// was). A record without the mark, unfinished or not, is still read by 0.5.0, which finishes the retirement in it. The
/// closed current branch is a stand-in that refuses `trust maintainer list` in prikk's own words (whatever prikk this is)
/// and fails the removal, so the retirement stays unfinished.
#[test]
fn the_0_5_0_binary_refuses_a_key_record_of_a_narrowed_unfinished_retirement_and_reads_any_other() {
    let Some(prikk) = crate::keys::tests::prikk_probes::prikk_first() else {
        return;
    };
    let Some(old) = binary_0_5_0() else {
        return;
    };
    let mut world = bare_world(&prikk, "upgrade-0-5-0-retiring");
    let stand_in = |world: &World, name: &str, closed: bool| {
        let path = world.tmp.0.join(name);
        let list = if closed {
            "if [ \"$1 $2 $3\" = 'trust maintainer list' ]; then echo 'error: precondition not met: .prikk/current-branch names heads/main, which is closed; run it elsewhere' >&2; exit 1; fi\n"
        } else {
            ""
        };
        let script = format!(
            "#!/bin/sh\n{list}if [ \"$1 $2 $3\" = 'trust maintainer remove' ]; then echo 'error: precondition not met: injected' >&2; exit 1; fi\nexec '{}' \"$@\"\n",
            prikk.display()
        );
        inklkunn_prikk::test_support::write_stand_in(&path, &script);
        path.into_os_string()
    };
    let closed = stand_in(&world, "prikk-closed", true);
    let open = stand_in(&world, "prikk-open", false);
    let real = world.settings.prikk.clone();
    let old_status = |world: &World| old_cli(&old, world, &["wiki", "keys", "status", "handbook"]);

    let (status, _, err) = world.cli(&["wiki", "create", "handbook", "--name", "Handbook"]);
    assert_eq!(status, 0, "{err}");
    let (status, out, err) = world.cli(&[
        "wiki",
        "keys",
        "rotate",
        "handbook",
        "--confirm",
        "handbook",
    ]);
    assert_eq!(status, 0, "{out}{err}");
    let first_key = key_record(&world)
        .pointer("/superseded/0/maintainer_key_id")
        .and_then(serde_json::Value::as_str)
        .unwrap()
        .to_owned();
    let retire = [
        "wiki",
        "keys",
        "retire",
        "handbook",
        "--key",
        &first_key,
        "--confirm",
        "handbook",
        "--accept-unverifiable-history",
    ];

    // ---- begun while the list is refused: the record carries the mark, and 0.5.0 does not read it
    world.settings.prikk = closed;
    let (status, out, err) = world.cli(&retire);
    assert_ne!(status, 0, "the removal failed: {out}{err}");
    world.settings.prikk = real.clone();
    // P66-3: on prikk 0.66.0 and later the retirement is refused before anything is written, so there is no record of one
    // for 0.5.0 to read; the floor run tests the rest. **Transitional, deleted by 0.8.0's floor move (P-3).**
    let refused = err.contains("a key retirement needs a prikk below 0.66.0 until inklkunn 0.8.0");
    crate::keys::tests::prikk_probes::assert_retirement_refusal_matches(&prikk, refused);
    if refused {
        assert!(err.contains("; nothing was changed"), "{err}");
        assert!(
            key_record(&world)
                .pointer("/retiring")
                .is_none_or(serde_json::Value::is_null)
        );
        let (status, out, err) = old_status(&world);
        assert_eq!(status, 0, "0.5.0 reads the record: {out}{err}");
        return;
    }
    assert_eq!(
        key_record(&world).pointer("/retiring/known_keys_only"),
        Some(&serde_json::Value::Bool(true))
    );
    let (status, out, err) = old_status(&world);
    assert_ne!(status, 0, "{out}{err}");
    assert!(
        format!("{out}{err}").contains("the record is not readable"),
        "{out}{err}"
    );
    say("0.5.0 refuses the marked record");

    // ---- given up here: the mark goes with the state, and 0.5.0 reads the record again
    let (status, out, err) = world.cli(&[
        "wiki",
        "keys",
        "abandon-retirement",
        "handbook",
        "--confirm",
        "handbook",
    ]);
    assert_eq!(status, 0, "{out}{err}");
    let (status, out, err) = old_status(&world);
    assert_eq!(status, 0, "{out}{err}");

    // ---- begun while the list reads: no mark, and 0.5.0 reads the record and finishes the retirement in it
    world.settings.prikk = open;
    let (status, out, err) = world.cli(&retire);
    assert_ne!(status, 0, "the removal failed: {out}{err}");
    world.settings.prikk = real;
    let record = key_record(&world);
    assert!(
        record
            .pointer("/retiring")
            .is_some_and(serde_json::Value::is_object),
        "{record}"
    );
    assert!(
        record.pointer("/retiring/known_keys_only").is_none(),
        "{record}"
    );
    let (_, out, err) = old_status(&world);
    assert!(
        !format!("{out}{err}").contains("not readable") && out.contains(&first_key),
        "{out}{err}"
    );
    let (status, out, err) = old_cli(
        &old,
        &world,
        &["wiki", "keys", "finish-retirement", "handbook"],
    );
    assert_eq!(status, 0, "{out}{err}");
    assert!(key_record(&world).get("retiring").is_none());
    say("0.5.0 read the unmarked record and finished the retirement in it");
}
