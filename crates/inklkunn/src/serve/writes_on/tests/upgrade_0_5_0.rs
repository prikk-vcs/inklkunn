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
    OldServer, bare_world, binary_0_5_0, old_cli, old_invite, redeem, schema_of, settled,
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

    let started = now();
    let server = OldServer::start(&old, &world);
    let mut maya = redeem(&server, &maintainer_link, "maya", "Maya Maintainer");
    let mut noor = redeem(&server, &contributor_link, "noor", "Noor Contributor");
    let decided = propose_edit(&mut noor, "Help", "Say which brackets", clarify_reading);
    signed_into_history(&approve_and_accept(&mut maya, &decided));
    let open = propose_edit(&mut noor, "Help", "Say that it says so", say_so);
    let mut reader = server.browser();
    settled(&mut reader, started);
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
