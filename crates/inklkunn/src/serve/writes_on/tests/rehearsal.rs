#![allow(clippy::expect_used, clippy::unwrap_used)]
//! **The rehearsal** (RFC 012 D-4; acceptance criterion 1; handoff 012 O-T3): a deployment is backed up **while its server runs and a
//! write waits**, restored into fresh directories under the same secret, served, and shown to be the same wiki, with no access that
//! was taken away and every access that must be made again.
//!
//! The deployment is the real one of the end-to-end tests: a real prikk, a real key store, a real SQLite store, the server behind a
//! real socket, people who joined by invitation and sign in through the pages. It holds:
//!
//! - pages with a history (a proposal accepted, one left open), **a view** (a reviewer made one) and **a hide** (a maintainer hid the
//!   text of a revision);
//! - **an import's history**: the wiki exported as a bundle and imported as another wiki, the way an operator moves one;
//! - accounts, who are signed in, and an **API token**;
//! - and the keys of both wikis.
//!
//! A backup of it is taken (`inklkunn backup`, in this process, as the command line does) **while the server is serving and a
//! maintainer's acceptance is waiting for the wiki's lease**: the acceptance waits for the backup's lease (a few seconds), is
//! signed when it ends, and is not in the backup (it came after the snapshot). The archive is restored by `inklkunn restore` into
//! fresh directories under the same secret file, a second server serves them, and each of D-4's claims is shown.
//!
//! **Which of D-4's refusals are shown where:** a byte changed, a file removed, a file added, a path that escapes, a manifest
//! rewritten to match, an archive cut short and another secret are each a case of `restore/tests/tampering.rs`; a stalled consumer of
//! `--to -` is `backup/tests/stalled.rs`; a killed restore is `restore/tests/kill.rs`. This file is the whole path, end to end.
//!
//! Needs prikk and prints `skipping: prikk not on PATH` without it.

use std::sync::Mutex;

use super::api::{API, api};
use super::knowledge::{approve_and_accept, signed_into_history};
use super::*;
use crate::backup::{self, Destination};

const MODERATE: &str = "/handbook/-/moderate";

/// What the open proposal adds, and what the proposal made on the restored server adds.
const OPEN_IDEA: &str = "An open idea, not yet accepted.";
const SAID_AFTER: &str = "Said after the restore.";

fn adding(sentence: &'static str) -> impl Fn(&str) -> String {
    move |text| format!("{}\n\n{sentence}\n", text.trim_end())
}

/// Hide `parts` of the item whose moderation form is at `query`, as `moderator`, through the form.
fn hide(moderator: &mut Person, query: &str, parts: &[&str]) {
    let page = moderator.browser.get(&format!("{MODERATE}?{query}"));
    assert_eq!(page.status, 200, "{query}: {}", page.body);
    let mut form = form_to(&page, MODERATE);
    for part in parts {
        form.check(part, "1");
    }
    let category = form
        .choices
        .iter()
        .find(|c| c.0 == "category")
        .map(|c| c.1.clone())
        .expect("a category");
    form.check("category", &category);
    let hid = moderator.browser.submit(&form, None);
    assert_eq!(hid.status, 200, "{query}: {}\n{}", hid.head, hid.body);
}

/// A reviewer's approval, as the decide form sends it.
fn approve(reviewer: &mut Person, id: &str) {
    let page = reviewer.browser.get(&proposal_page(id));
    let mut form = form_to(&page, &format!("{}/decide", proposal_page(id)));
    form.set("body", "Read, and it says what it says.");
    let decided = reviewer.browser.submit(&form, Some(("op", "approve")));
    assert_eq!(decided.status, 303, "{}\n{}", decided.head, decided.body);
}

fn accept(person: &mut Person, id: &str) -> Reply {
    let page = person.browser.get(&proposal_page(id));
    let form = form_to(&page, &format!("{}/accept", proposal_page(id)));
    person.browser.submit(&form, None)
}

/// A deployment of fresh directories under the same secret, to restore into: a world with the source's secret file and prikk, and
/// no wiki yet.
fn fresh_world(source: &World, tag: &str) -> World {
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

/// What a page says to a reader with no account, with what changes from one visit to the next taken out (nothing here does).
fn as_anonymous(running: &Running, path: &str) -> String {
    let page = running.browser().get(path);
    assert_eq!(page.status, 200, "{path}: {}", page.body);
    // The two ports are what differs between two servers: said by their names.
    page.body
        .replace(&format!(":{}", running.port), ":APP")
        .replace(&format!(":{}", running.content_port), ":CONTENT")
}

#[test]
fn a_backup_taken_while_the_server_runs_and_a_write_waits_is_restored_into_a_server_that_is_the_same_wiki_and_no_access_comes_back()
 {
    let Some(world) = World::new("rehearsal") else {
        return;
    };
    let started = now();
    let running = Running::start(&world);
    let mut maya = join(
        &world,
        &running,
        "maya",
        "Maya Maintainer",
        Role::Maintainer,
    );
    let mut noor = join(
        &world,
        &running,
        "noor",
        "Noor Contributor",
        Role::Contributor,
    );
    let mut quinn = join(&world, &running, "quinn", "Quinn Reviewer", Role::Reviewer);

    // ---- pages with a history: a proposal of Noor's, accepted; one of Quinn's, approved and left for later
    let p1 = propose_edit(&mut noor, "Help", "Say which brackets", clarify_reading);
    signed_into_history(&approve_and_accept(&mut maya, &p1));
    let p2 = propose_edit(&mut quinn, "Help", "Say that it says so", say_so);
    approve(&mut maya, &p2);
    // ---- a view, made by a reviewer
    let page = quinn.browser.get("/handbook/-/views/new");
    let mut form = form_to(&page, "/handbook/-/views/new");
    form.set("name", "reading")
        .check("kind", "interpretation")
        .set("from", "main");
    assert_eq!(quinn.browser.submit(&form, None).status, 303);
    // ---- a hide: the summary and the author of the accepted revision, and the text of an open one, hidden by the maintainer
    let p4 = propose_edit(&mut noor, "Help", "Add an idea", adding(OPEN_IDEA));
    let before_hide = (
        as_anonymous(&running, &proposal_page(&p1)),
        as_anonymous(&running, &proposal_page(&p4)),
    );
    hide(
        &mut maya,
        &format!("kind=proposal-revision&proposal={p1}&seq=1"),
        &["part_summary", "part_author"],
    );
    hide(
        &mut maya,
        &format!("kind=proposal-revision&proposal={p4}&seq=1"),
        &["part_content"],
    );
    let hidden_pages = (
        as_anonymous(&running, &proposal_page(&p1)),
        as_anonymous(&running, &proposal_page(&p4)),
    );
    assert_ne!(
        before_hide.0, hidden_pages.0,
        "the hide changed what a reader sees"
    );
    assert_ne!(
        before_hide.1, hidden_pages.1,
        "the hide changed what a reader sees"
    );
    assert!(
        !hidden_pages.0.contains("Say which brackets"),
        "the hidden summary shows"
    );
    assert!(!hidden_pages.1.contains(OPEN_IDEA), "the hidden text shows");
    assert!(
        before_hide.1.contains(OPEN_IDEA),
        "before the hide, the text shows"
    );
    // ---- an import's history: the wiki exported as a bundle and imported as another wiki, with the server running
    let bundle = world.tmp.0.join("bundle");
    let (status, out, err) = world.cli(&[
        "wiki",
        "export",
        "handbook",
        "--bundle",
        bundle.to_str().unwrap(),
    ]);
    assert_eq!(status, 0, "{out}{err}");
    let (status, out, err) = world.cli(&[
        "wiki",
        "import-bundle",
        "copy",
        bundle.to_str().unwrap(),
        "--name",
        "Copy",
    ]);
    assert_eq!(status, 0, "{out}{err}");
    // ---- an API token, which works
    let auth = running.services.auth.clone().expect("sign-in is served");
    let token = auth
        .issue_token(
            &world.account_of("maya"),
            Scope::Propose,
            "script",
            3600,
            now(),
        )
        .unwrap()
        .secret
        .as_str()
        .to_owned();
    let proposal_url = format!("{API}/proposals/{p2}");
    let comments = format!("{API}/proposals/{p2}/comments");
    let tag_of = |running: &Running, token: &str| -> String {
        let got = api(running, "GET", &proposal_url, Some(token), None, None);
        assert_eq!(got.status, 200, "{}\n{}", got.head, got.body);
        got.header("etag").expect("an ETag")
    };
    let said = api(
        &running,
        "POST",
        &comments,
        Some(&token),
        Some(&tag_of(&running, &token)),
        Some("{\"body\":\"Read it twice; it is right.\"}"),
    );
    assert_eq!(said.status, 201, "{}\n{}", said.head, said.body);

    // ---- what the wiki is, before the backup
    let before = Snapshot::of(&world, &running);
    let blocks_before = world.blocks();
    let copy_before = world.store.by_slug(&Slug::new("copy").unwrap()).unwrap();
    assert!(!before.history.is_empty());

    // ---- the backup, while the server runs, with a write waiting: Maya's acceptance of Quinn's proposal is begun once the backup holds
    //      the wiki, waits for its lease, and is signed when the backup lets go of it
    let archive = world.tmp.0.join("rehearsal.tar");
    let waited_for_the_lease = Mutex::new(false);
    let reply = std::thread::scope(|scope| {
        let maya_cell = Mutex::new(Some(&mut maya));
        let handle: Mutex<Option<std::thread::ScopedJoinHandle<'_, Reply>>> = Mutex::new(None);
        let observe = |step: backup::Step<'_>| match step {
            backup::Step::LeasesTaken => {
                let person = maya_cell.lock().unwrap().take().unwrap();
                let id = p2.clone();
                *handle.lock().unwrap() = Some(scope.spawn(move || accept(person, &id)));
            }
            backup::Step::StoreCopied(_) => {
                // The acceptance has had a moment to ask for the lease, and has not been given it: it is waiting for the backup.
                std::thread::sleep(Duration::from_millis(400));
                let handle = handle.lock().unwrap();
                *waited_for_the_lease.lock().unwrap() = !handle.as_ref().unwrap().is_finished();
            }
            _ => {}
        };
        let run = backup::Run {
            out_is_terminal: false,
            observe: &observe,
            lease_bound: backup::LEASE_BOUND,
            free_space: None,
            max_entries: backup::archive::MAX_ENTRIES,
            stdout_file: None,
        };
        let args = backup::Args {
            to: Destination::File(archive.clone()),
            config: None,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = backup::execute(&args, &world.settings, now(), &run, &mut out, &mut err);
        let err = String::from_utf8(err).unwrap();
        assert_eq!(status, 0, "{err}");
        assert_eq!(err.matches(backup::WARNING).count(), 1, "{err}");
        handle.lock().unwrap().take().unwrap().join().unwrap()
    });
    assert!(
        *waited_for_the_lease.lock().unwrap(),
        "the write did not wait for the backup's lease"
    );
    // The write that waited was done, after the backup: signed into the history, and so not in the archive.
    signed_into_history(&reply);
    let blocks_after_backup = world.blocks();
    assert_eq!(blocks_after_backup.len(), blocks_before.len() + 1);

    // ---- restored into fresh directories under the same secret, and served
    let restored = fresh_world(&world, "rehearsal-restored");
    let (status, out, err) = restored.cli(&["restore", "--from", archive.to_str().unwrap()]);
    assert_eq!(status, 0, "{err}");
    assert!(out.contains("2 wiki(s)"), "{out}");
    assert!(
        out.trim_end().ends_with(crate::restore::ROLLBACK_SENTENCE),
        "{out}"
    );
    let restored = World {
        store: Arc::new(SqliteStore::open(&restored.settings.store_path()).unwrap()),
        wiki: {
            let store = SqliteStore::open(&restored.settings.store_path()).unwrap();
            store.by_slug(&Slug::new("handbook").unwrap()).unwrap()
        },
        ..restored
    };
    let served = Running::start(&restored);

    // the same pages and history: what the backup's moment was, not the write that came after it
    let after = Snapshot::of(&restored, &served);
    assert_eq!(after.help, before.help, "the Help page");
    assert_eq!(after.history, before.history, "the history page");
    assert_eq!(
        restored.blocks(),
        blocks_before,
        "prikk's log: the blocks of the backup's moment"
    );
    assert_eq!(
        after.verification_page_says_verified,
        before.verification_page_says_verified
    );
    assert!(
        after.help.contains(READING_AFTER) && !after.help.contains(TRUST_AFTER),
        "the later write is not in it"
    );
    // the views as views (prikk's own branches), and listed as before
    let storage = restored.storage();
    let layout = RootLayout::new(restored.settings.wikis_root());
    let views =
        inklkunn_prikk::Storage::views(&storage, &layout.repo_dir(&restored.wiki.id)).unwrap();
    let names: Vec<&str> = views.views.iter().map(|v| v.name.as_str()).collect();
    assert!(
        names.contains(&"heads/reading") && names.contains(&"heads/main"),
        "{names:?}"
    );
    assert!(
        !names.iter().any(|n| n.starts_with("remotes/")),
        "a view came back as a remote: {names:?}"
    );
    assert_eq!(after.views, before.views, "the views page");
    // the hide still hiding
    assert_eq!(
        as_anonymous(&served, &proposal_page(&p1)),
        hidden_pages.0,
        "what a reader sees of the hidden summary and author"
    );
    assert_eq!(
        as_anonymous(&served, &proposal_page(&p4)),
        hidden_pages.1,
        "what a reader sees of the hidden text"
    );
    // an import's history: the other wiki is whole, and verifies
    let copy = restored.store.by_slug(&Slug::new("copy").unwrap()).unwrap();
    assert_eq!(copy.id, copy_before.id);
    for wiki in [&restored.wiki, &copy] {
        let verdict =
            inklkunn_prikk::Storage::verify(&storage, &layout.repo_dir(&wiki.id)).unwrap();
        assert!(verdict.verdict.ok, "{}: {:?}", wiki.slug, verdict.verdict);
    }
    let copy_page = as_anonymous(&served, "/copy/Help");
    assert!(
        copy_page.contains(READING_AFTER),
        "the imported wiki has the history it was imported with"
    );

    // the accounts sign in again; no session came back; the old token is refused
    let mut ghost = Browser::new(served.port);
    ghost.jar = maya.browser.jar.clone();
    let not_signed_in = ghost.get("/-/account");
    assert_ne!(
        not_signed_in.status, 200,
        "an old session was honoured: {}",
        not_signed_in.body
    );
    assert!(
        !not_signed_in.body.contains("Maya Maintainer"),
        "{}",
        not_signed_in.body
    );
    let refused = api(
        &served,
        "POST",
        &comments,
        Some(&token),
        Some(&tag_of(&served, "none")),
        Some("{\"body\":\"Let me in.\"}"),
    );
    assert_eq!(refused.status, 401, "{}\n{}", refused.head, refused.body);
    assert!(refused.body.contains("invalid-token"), "{}", refused.body);
    let mut maya = {
        let mut browser = served.browser();
        sign_in(&mut browser, "maya", &password_for("maya"), "/");
        Person {
            login: "maya",
            name: "Maya Maintainer",
            password: password_for("maya"),
            browser,
        }
    };
    let mut noor = {
        let mut browser = served.browser();
        sign_in(&mut browser, "noor", &password_for("noor"), "/");
        Person {
            login: "noor",
            name: "Noor Contributor",
            password: password_for("noor"),
            browser,
        }
    };
    let header = noor.browser.get("/handbook/Help");
    assert!(header.body.contains("Noor Contributor"), "{}", header.body);
    // a token made now works: the store takes writes
    let auth = served.services.auth.clone().expect("sign-in is served");
    let fresh_token = auth
        .issue_token(
            &restored.account_of("maya"),
            Scope::Propose,
            "script",
            3600,
            now(),
        )
        .unwrap()
        .secret
        .as_str()
        .to_owned();
    let again = api(
        &served,
        "POST",
        &comments,
        Some(&fresh_token),
        Some(&tag_of(&served, &fresh_token)),
        Some("{\"body\":\"Read it again; still right.\"}"),
    );
    assert_eq!(again.status, 201, "{}\n{}", again.head, again.body);
    // the proposal that was waiting is as it was at the backup's moment: approved, not accepted
    assert!(
        as_anonymous(&served, &proposal_page(&p2)).contains("Held for review")
            || as_anonymous(&served, &proposal_page(&p2)).contains("held for review")
    );

    // a proposal accepted and sealed under the restored keys: the history grows by one signed block, and prikk is satisfied
    let p3 = propose_edit(
        &mut noor,
        "Help",
        "Say it after the restore",
        adding(SAID_AFTER),
    );
    signed_into_history(&approve_and_accept(&mut maya, &p3));
    assert_eq!(restored.blocks().len(), blocks_before.len() + 1);
    assert_eq!(restored.blocks().get(1), blocks_before.first());
    until("the verification after the seal", || {
        restored
            .store
            .get(&restored.wiki.id)
            .unwrap()
            .verification
            .at
            .is_some_and(|at| at >= started)
    });
    assert_eq!(
        restored
            .store
            .get(&restored.wiki.id)
            .unwrap()
            .verification
            .state,
        inklkunn_store::VerificationState::Verified
    );
    let verdict =
        inklkunn_prikk::Storage::verify(&storage, &layout.repo_dir(&restored.wiki.id)).unwrap();
    assert!(verdict.verdict.ok, "{:?}", verdict.verdict);
    assert!(as_anonymous(&served, "/handbook/Help").contains(SAID_AFTER));

    // the live server was never stopped, and is as it was (the write that waited is in it)
    assert_eq!(world.blocks(), blocks_after_backup);
    served.stop();
    running.stop();
}

/// What a reader sees of a wiki, for a comparison between two servers.
struct Snapshot {
    help: String,
    history: String,
    views: String,
    verification_page_says_verified: bool,
}

impl Snapshot {
    fn of(world: &World, running: &Running) -> Snapshot {
        let _ = world;
        let verification = as_anonymous(running, "/handbook/-/verification");
        Snapshot {
            help: as_anonymous(running, "/handbook/Help"),
            history: as_anonymous(running, "/handbook/-/history/Help"),
            views: as_anonymous(running, "/handbook/-/views"),
            verification_page_says_verified: verification.contains("Verified"),
        }
    }
}
