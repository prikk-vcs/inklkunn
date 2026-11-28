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
