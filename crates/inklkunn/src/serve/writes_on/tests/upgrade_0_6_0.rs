#![allow(clippy::expect_used, clippy::unwrap_used)]
//! RM-T8 (0.7.0; RFC 013 acceptance criterion 3): **the store a 0.6.0 binary made is opened by this tree and stays at schema 19; a store
//! after a removal is at schema 20, and the released 0.6.0 binary refuses it, naming the version.**
//!
//! **The data directory is made by the 0.6.0 release binary** (the asset `ci.yml` and `release.yml` install and check against a recorded
//! checksum, built from commit `c8f995e`), run as a process, through `upgrade.rs` (the one file that starts a release binary): it makes a
//! wiki and two accounts by invitation; a change that adds a line is proposed and accepted, a change that takes it out is proposed and
//! accepted, and a proposal is left open. 0.6.0's answers are kept: the proposals `listProposals` lists.
//!
//! **Then this tree's server opens the same directory**, as `serve` does: the schema is **still 19** (the removal's tables are made by the
//! first removal, never by an opening) and its answers are the same proposals. **Then a removal** of the first change's text is run here
//! (the moderator's hide, the plan, the run): the store is at schema **20**. **Then the 0.6.0 binary opens the directory again**: it
//! **refuses**, and what it says names version 20; the refusal leaves the store as it found it, and the version.
//!
//! Needs prikk and the 0.6.0 binary. Without prikk the test prints `skipping: prikk not on PATH` (counted by `EXPECTED_SKIPS`); with prikk
//! and without the binary it prints `skipping: inklkunn 0.6.0 not found`, a line the with-prikk run in CI fails on (`WITH_PRIKK_GUARDED`),
//! because CI installs the binary.

use super::api::API;
use super::knowledge::{approve_and_accept, ids_after, signed_into_history};
use super::removal_rehearsal::{LINE, hide, revision, token_of};
use super::upgrade::{
    OldServer, age_the_creation_check, bare_world, binary_0_6_0, old_cli, old_invite, redeem,
    schema_of, settled,
};
use super::*;
use inklkunn_store::HiddenParts;

/// One line of what the run did and saw, printed as it happens.
fn say(what: &str) {
    eprintln!("upgrade 0.6.0 -> this tree (removal) -> 0.6.0: {what}");
}

/// The ids `listProposals` gives, in order, as read through `reader`.
fn listed(reader: &mut Browser) -> Vec<String> {
    let listed = reader.get(&format!("{API}/proposals"));
    assert_eq!(listed.status, 200, "{}\n{}", listed.head, listed.body);
    ids_after(&listed.body, "\"id\":\"")
}

#[test]
fn a_store_the_0_6_0_binary_made_opens_here_at_schema_19_and_after_a_removal_it_is_at_20_and_0_6_0_refuses_it()
 {
    let Some(prikk) = crate::keys::tests::prikk_probes::prikk_first() else {
        return;
    };
    let Some(old) = binary_0_6_0() else {
        return;
    };
    let mut world = bare_world(&prikk, "upgrade-0-6-0");
    let store_file = world.settings.store_path();

    // ---- 0.6.0 makes the wiki, two accounts, two accepted changes and an open proposal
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
    let added = propose_edit(&mut noor, "Help", "Add a line", |t| {
        format!("{t}\n{LINE}\n")
    });
    signed_into_history(&approve_and_accept(&mut maya, &added));
    let taken = propose_edit(&mut noor, "Help", "Take the line out", |t| {
        t.replace(LINE, "")
    });
    signed_into_history(&approve_and_accept(&mut maya, &taken));
    let open = propose_edit(&mut noor, "Help", "Say that it says so", say_so);
    settled(&world, started);
    let listed_by_0_6_0 = listed(&mut server.browser());
    for id in [&added, &taken, &open] {
        assert!(
            listed_by_0_6_0.contains(id),
            "0.6.0 lists {id}: {listed_by_0_6_0:?}"
        );
    }
    let first_log = server.stop();
    assert_eq!(schema_of(&store_file), 19, "0.6.0 writes store schema 19");
    say("0.6.0's server is stopped; the store is at schema 19");

    // ---- this tree opens the same directory, as `serve` does: the version stays 19
    let running = Running::start(&world);
    assert_eq!(
        schema_of(&store_file),
        19,
        "an opening makes no removal table: the version is the one 0.6.0 wrote"
    );
    let listed_here = listed(&mut running.browser());
    assert_eq!(
        listed_here, listed_by_0_6_0,
        "the list is the same, in the same order"
    );
    let here_log = running.stop();
    say("this tree opened the directory: schema 19, the same list");

    // ---- **a store with no removal opens in 0.6.0 still** (criterion 3; RM-R5): after this tree has opened it, and before any removal, the
    // released binary reads it
    let (status, out, err) = old_cli(&old, &world, &["status"]);
    assert_eq!(
        status, 0,
        "0.6.0 refused a store with no removal: {out}{err}"
    );
    // 0.6.0 has no `wiki list` (it is this tree's): the command that finds a wiki in the store is `wiki keys status`.
    let (status, out, err) = old_cli(&old, &world, &["wiki", "keys", "status", "handbook"]);
    assert_eq!(status, 0, "0.6.0 could not read the wiki: {out}{err}");
    assert_eq!(
        schema_of(&store_file),
        19,
        "0.6.0's reading left the version"
    );
    say("0.6.0 reads the store this tree opened, before any removal");

    // ---- a removal here: the moderator's hide, the plan, the run
    world.store = Arc::new(SqliteStore::open(&store_file).unwrap());
    world.wiki = world
        .store
        .by_slug(&Slug::new("handbook").unwrap())
        .unwrap();
    let blocks = world.blocks();
    let first_change = blocks.get(1).expect("two changes of Help").clone();
    let act = hide(
        &world,
        &world.account_of("maya"),
        revision(&first_change),
        HiddenParts {
            content: true,
            summary: false,
            author: false,
        },
    );
    let (code, plan, err) = world.cli(&["wiki", "remove", "handbook", "--plan", "--act", &act]);
    assert_eq!(code, 0, "{plan}\n{err}");
    let (code, out, err) = world.cli(&[
        "wiki",
        "remove",
        "handbook",
        "--act",
        &act,
        "--plan-digest",
        &token_of(&plan),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert_eq!(
        schema_of(&store_file),
        20,
        "a store after a removal is at schema 20"
    );
    say("a removal ran here: the store is at schema 20");

    // ---- the released 0.6.0 binary refuses it, names the version, and leaves the store as it found it
    world.store = Arc::new(SqliteStore::open_in_memory().unwrap());
    let before = logical(&store_file);
    // **The sentence, exactly** (RM-R5): the version and what this build knows, for each command that opens the store.
    const REFUSAL: &str = "schema version `20`; this build knows 19";
    let (status, out, err) = old_cli(&old, &world, &["status"]);
    assert_ne!(status, 0, "0.6.0 opened a store at schema 20: {out}{err}");
    let said = format!("{out}{err}");
    assert!(said.contains(REFUSAL), "the refusal's sentence: {said}");
    say(&format!("0.6.0 refused it: {}", said.trim()));
    let (status, out, err) = old_cli(&old, &world, &["wiki", "keys", "status", "handbook"]);
    assert_ne!(
        status, 0,
        "0.6.0 read a wiki from a store at schema 20: {out}{err}"
    );
    let said = format!("{out}{err}");
    assert!(said.contains(REFUSAL), "the refusal's sentence: {said}");
    assert_eq!(schema_of(&store_file), 20, "the refusal left the version");
    assert_eq!(
        logical(&store_file),
        before,
        "the refusal left the store's content"
    );
    let printed = [first_log, here_log].join("\n");
    assert!(!printed.contains(SECRET), "a secret reached a log");
    let _ = &world.tmp;
}

/// Everything a store holds, as a reader of it sees it: every row of every table, as text, sorted.
fn logical(store: &Path) -> Vec<(String, Vec<String>)> {
    super::upgrade_0_5_0::logical_content(store)
}
