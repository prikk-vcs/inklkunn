#![allow(clippy::expect_used, clippy::unwrap_used)]
//! RFC 013 acceptance criterion 1 (handoff RM-T8): **the rehearsal of a removal and of an account's deletion on a real prikk**, over the real
//! server's own history: pages changed by proposals that were reviewed and accepted, a comment, views (one forked from another and one
//! closed outside the wiki, as an operator closes one), an account to delete, a wiki imported with an author's name. Names and text are
//! **planted markers** (one word no page, address or word of the program contains), and the rehearsal searches for them where inklkunn
//! reads and writes: the repository's objects, the store file and its write-ahead log, the files beside them, a new export and a new
//! backup, **before** (so that the search is known to find them) and **after**.
//!
//! The run is killed at `in-place` and at `key` and resumed, and the evidence is read after it. What is held afterwards: the markers are
//! found nowhere (except where the plan listed them: the near copy keeps its own word); every other page answers; every change keeps its
//! number and its date; every old id answers `308`; `verify` passes; the hide that was not named still hides; the store file, searched
//! after `inklkunn compact`, holds no marker; the outcome before it said the step was due.
//!
//! **Two passes** (the same rehearsal over two prikk): the floor (CI's first prikk), where a key is retired too, and the first prikk of 0.57.0
//! or later, where inklkunn refuses a retirement (RFC 013 *Corrections*; maintenance P66). Each needs its prikk and prints the guarded line
//! (`WITH_PRIKK_GUARDED`) when it finds none.

use inklkunn_store::governance::Actor as GovernanceActor;
use inklkunn_store::{
    GovernanceStore, HiddenItem, HiddenItemKind, HiddenParts, ProposalStore, ReasonCategory,
    RemovalStore, TombstoneAct, TombstoneActId, TombstoneEvent, TombstoneEventId,
};

use super::knowledge::{approve_and_accept, signed_into_history};
use super::*;

/// The removed line: its first word is the marker, the rest is eleven ordinary words.
pub(super) const LINE: &str =
    "qzmarktextone the quick brown fox jumps over the lazy dog again and again";
/// An edited copy of it: the first word changed, eleven words in a row shared. **Listed by the plan, not removed**: it keeps its own word.
/// A line that the change which holds the removed one adds, and the change that takes the removed one out takes out too (so that no later change
/// holds what the earlier holder wrote).
const NOTE: &str = "a short note that the next change takes out again";
const COPY: &str = "qzmarkcopyone the quick brown fox jumps over the lazy dog again and again";
const M_TEXT: &str = "qzmarktextone";
const M_SUMMARY: &str = "qzmarksummaryone";
const M_COMMENT: &str = "qzmarkcommentone";
const M_KEPT: &str = "qzmarkunnamedone";
const M_NAME: &str = "Qzmarknameone";
const M_IMPORTED: &str = "Qzmarkimportedone";

/// The digest a `wiki remove` plan ends with.
pub(super) fn token_of(out: &str) -> String {
    out.lines()
        .find_map(|l| l.strip_prefix("plan digest: "))
        .unwrap_or_else(|| panic!("{out}"))
        .to_owned()
}

/// The digest an `account delete` plan names in its last instruction.
fn account_token_of(out: &str) -> String {
    out.lines()
        .find_map(|l| l.split("--plan-digest ").nth(1))
        .unwrap_or_else(|| panic!("{out}"))
        .trim()
        .to_owned()
}

/// Every file under `root`, with its bytes.
fn files(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    crate::admin::tests::world::all_files(root)
}

fn holds(bytes: &[u8], needle: &str) -> bool {
    !needle.is_empty() && bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
}

/// The files (by path) of `all` that hold `needle`.
fn found_in(all: &[(PathBuf, Vec<u8>)], needle: &str) -> Vec<PathBuf> {
    all.iter()
        .filter(|(_, bytes)| holds(bytes, needle))
        .map(|(p, _)| p.clone())
        .collect()
}

/// Propose an edit of *Help* as `author`, have `reviewer` approve and accept it, and say which block it became.
fn change(
    world: &World,
    author: &mut Person,
    reviewer: &mut Person,
    summary: &str,
    edit: impl Fn(&str) -> String,
) -> (String, String) {
    let id = propose_edit(author, "Help", summary, edit);
    let accepted = approve_and_accept(reviewer, &id);
    signed_into_history(&accepted);
    let block = world.blocks().first().cloned().unwrap();
    (id, block)
}

/// A hide act of one item by the moderator (the store's record, as the moderation form makes it).
pub(super) fn hide(
    world: &World,
    by: &inklkunn_store::AccountId,
    item: HiddenItem,
    parts: HiddenParts,
) -> String {
    let act = TombstoneActId::new();
    world
        .store
        .record_tombstone_event(&TombstoneEvent {
            id: TombstoneEventId::new(),
            wiki: world.wiki.id.clone(),
            at: 1_700_000_100,
            act: TombstoneAct::Hide,
            act_id: act.clone(),
            item,
            parts,
            category: Some(ReasonCategory::PersonalData),
            note: None,
            affected: None,
            by: GovernanceActor {
                account: by.clone(),
                rung: Role::Maintainer,
            },
            policy_block: None,
            of_event: None,
            appeal: None,
            declined_transition: None,
        })
        .unwrap();
    act.to_string()
}

pub(super) fn revision(block: &str) -> HiddenItem {
    HiddenItem {
        kind: HiddenItemKind::PageRevision,
        id: block.to_owned(),
        reference: None,
    }
}

/// The number (the update sequence) of each change of the default view, oldest first.
fn numbers(world: &World) -> Vec<u64> {
    use inklkunn_prikk::{Point, Storage};
    let layout = RootLayout::new(world.settings.wikis_root());
    let history = world
        .storage()
        .history(
            &layout.repo_dir(&world.wiki.id),
            &Point::View(world.wiki.default_view.clone()),
            None,
        )
        .unwrap();
    history.blocks.iter().rev().map(|b| b.update_seq).collect()
}

/// Every `datetime="…"` a page shows, in order: the date of each change on the recent changes page.
fn dates_of(page: &str) -> Vec<String> {
    page.split("datetime=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_owned)
        .collect()
}

/// The rehearsal. `retire_key`: also rotate the wiki's key and retire the old one before anything else (a prikk that lets inklkunn).
fn rehearse(mut world: World, retire_key: bool) {
    // ---- the people, and the wiki's history through the real server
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
        "Noor Qzmarknameone",
        Role::Contributor,
    );
    let maya_id = world.account_of("maya");
    let noor_id = world.account_of("noor");

    let (_, b0) = change(&world, &mut noor, &mut maya, "Add a line", |t| {
        format!("{t}\n{LINE}\n")
    });
    let (_, _b0d) = change(&world, &mut noor, &mut maya, "Take the line out", |t| {
        t.replace(LINE, "")
    });
    // A view forked from the default one at the change that took the line out (its tip holds none of it, and the change that wrote it first
    // is in its history), and one forked from that view.
    let page = maya.browser.get("/handbook/-/views/new");
    let mut form = form_to(&page, "/handbook/-/views/new");
    form.set("name", "alt")
        .check("kind", "interpretation")
        .set("from", "main");
    assert_eq!(maya.browser.submit(&form, None).status, 303);
    let page = maya.browser.get("/handbook/-/views/new");
    let mut form = form_to(&page, "/handbook/-/views/new");
    form.set("name", "deep")
        .check("kind", "interpretation")
        .set("from", "alt");
    assert_eq!(maya.browser.submit(&form, None).status, 303);
    let (_, b1) = change(
        &world,
        &mut noor,
        &mut maya,
        &format!("Add the line again {M_SUMMARY}"),
        |t| format!("{t}\n{LINE}\n"),
    );
    let (_, b2) = change(&world, &mut noor, &mut maya, "Add a short note", |t| {
        format!("{t}\n{NOTE}\n")
    });
    let (_, _b3) = change(
        &world,
        &mut noor,
        &mut maya,
        "Take the line and the note out",
        |t| t.replace(LINE, "").replace(NOTE, ""),
    );
    let (_, _bc) = change(&world, &mut noor, &mut maya, "Add a near copy", |t| {
        format!("{t}\n{COPY}\n")
    });
    // Two comments on a proposal that stays open (its base holds none of the line): one is removed, one is hidden and stays.
    let p_open = propose_edit(&mut noor, "Help", "Say that it says so", say_so);
    for text in [
        format!("{M_COMMENT} please look at this"),
        format!("{M_KEPT} and this"),
    ] {
        let said = comment(&mut noor, &p_open, &text);
        assert_eq!(said.status, 303, "{}", said.body);
    }
    let comments = world
        .store
        .comments(&inklkunn_store::ProposalId::parse(&p_open).unwrap(), None)
        .unwrap();
    let comment_of = |marker: &str| {
        comments
            .iter()
            .find(|c| c.body.contains(marker))
            .unwrap_or_else(|| panic!("no comment with {marker}"))
            .id
            .to_string()
    };
    let before_numbers = numbers(&world);
    let history_page = "/handbook/-/changes";
    let before_dates = dates_of(&maya.browser.get(history_page).body);
    assert!(before_dates.len() >= 6, "{before_dates:?}");
    let blocks_before = world.blocks();
    running.stop();
    let layout = RootLayout::new(world.settings.wikis_root());
    let repo = layout.repo_dir(&world.wiki.id);

    // ---- a key retired (the old one out of the repository's trust), where a prikk lets inklkunn; before the view is closed, since a branch closed by a
    // superseded key cannot be traced to what it sealed
    if retire_key {
        let (code, out, err) = world.cli(&[
            "wiki",
            "keys",
            "rotate",
            "handbook",
            "--confirm",
            "handbook",
            "--retire-old",
            "--accept-unverifiable-history",
        ]);
        assert_eq!(code, 0, "{out}\n{err}");
    }

    // ---- a view closed outside the wiki, as an operator closes one (the product closes a branch only in a removal's own repository)
    {
        let mut err = Vec::new();
        let environment = crate::admin::environment(&world.settings, &mut err).unwrap();
        let ledger = Arc::new(inklkunn_core::StoreLedger::new(
            world.store.clone(),
            world.store.clone(),
        ));
        let signer = inklkunn_core::Signer::open(
            inklkunn_core::SignerConfig::new(
                world.settings.prikk.clone(),
                environment.sandbox.clone(),
                environment.layout.clone(),
                &world.settings.key_dir,
                &world.settings.secret_file,
                &world.settings.seed_dir,
            ),
            ledger,
        )
        .unwrap();
        signer
            .close_view_for_a_test(&world.wiki.id, &repo, "deep")
            .unwrap();
    }

    // ---- the wiki, before: where the markers are (a search that finds nothing proves nothing)
    let data = world.settings.data_dir.clone();
    let before = files(&data);
    for marker in [M_TEXT, M_SUMMARY, M_COMMENT, M_KEPT, M_NAME] {
        assert!(
            !found_in(&before, marker).is_empty(),
            "the search does not find {marker} before the removal"
        );
    }
    assert!(
        found_in(&before, M_TEXT)
            .iter()
            .any(|p| p.starts_with(&repo) || p.to_string_lossy().contains("/wikis/")),
        "the repository holds the removed line"
    );
    assert!(
        found_in(&before, M_TEXT)
            .iter()
            .any(|p| p.to_string_lossy().contains("store.sqlite")),
        "the store holds the removed line"
    );

    // ---- the hides: the line's changes (the earlier one, the one that wrote it again, the later one that still held it), the summary and
    // the author of the second, a comment, and **a hide that is not named**
    let hide_all = HiddenParts {
        content: true,
        summary: true,
        author: true,
    };
    let content = HiddenParts {
        content: true,
        summary: false,
        author: false,
    };
    let act_b0 = hide(&world, &maya_id, revision(&b0), content);
    let act_b1 = hide(&world, &maya_id, revision(&b1), hide_all);
    let act_b2 = hide(&world, &maya_id, revision(&b2), content);
    let comment_item = |id: String| HiddenItem {
        kind: HiddenItemKind::ProposalComment,
        id,
        reference: None,
    };
    let body_only = HiddenParts {
        content: true,
        summary: false,
        author: false,
    };
    let act_comment = hide(
        &world,
        &maya_id,
        comment_item(comment_of(M_COMMENT)),
        body_only,
    );
    let act_kept = hide(
        &world,
        &maya_id,
        comment_item(comment_of(M_KEPT)),
        body_only,
    );

    // ---- the plan, read; the run, killed after the store was rewritten and again while the key record was swapped, and resumed
    let acts = [&act_b0, &act_b1, &act_b2, &act_comment];
    let mut plan_args = vec!["wiki", "remove", "handbook", "--plan"];
    for a in acts {
        plan_args.extend(["--act", a.as_str()]);
    }
    let (code, plan, err) = world.cli(&plan_args);
    assert_eq!(code, 0, "{plan}\n{err}");
    assert!(
        plan.find("does not reach") < plan.find("Acts named"),
        "{plan}"
    );
    assert!(
        plan.contains("Near copies") && !plan.contains("Near copies (a run of eight words, or of twenty letters in a script without spaces): 0"),
        "the plan lists the near copy: {plan}"
    );
    for never in [M_TEXT, M_SUMMARY, M_COMMENT, M_NAME, "Noor"] {
        assert!(!plan.contains(never), "the plan says {never}: {plan}");
    }
    let handbook_plan = plan.clone();
    let token = token_of(&plan);
    let mut run_args = vec!["wiki", "remove", "handbook"];
    for a in acts {
        run_args.extend(["--act", a.as_str()]);
    }
    run_args.extend(["--plan-digest", token.as_str()]);
    let blocks_planned = world.blocks();
    assert_eq!(blocks_planned, blocks_before);

    crate::remove::run::KILL_AT.with(|k| k.set(Some("in-place")));
    let (code, out, err) = world.cli(&run_args);
    crate::remove::run::KILL_AT.with(|k| k.set(None));
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains("in-place"), "{err}");
    // A wiki whose store was rewritten is finished, not abandoned; the finish is killed once more, at the key record, and then finished.
    let (code, _, err) = world.cli(&["wiki", "remove", "handbook", "--abandon"]);
    assert_ne!(code, 0, "a rewritten store is not abandoned");
    assert!(err.contains("cannot be abandoned"), "{err}");
    crate::remove::run::KILL_AT.with(|k| k.set(Some("key")));
    let (code, out, err) = world.cli(&["wiki", "remove", "handbook", "--finish"]);
    crate::remove::run::KILL_AT.with(|k| k.set(None));
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains("key"), "{err}");
    let (code, out, err) = world.cli(&["wiki", "remove", "handbook", "--finish"]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("finished"), "{out}");
    // The outcome said the compaction was due, and what it did not reach.
    assert!(out.contains("inklkunn compact"), "{out}");
    assert!(out.contains("What this removal does not reach:"), "{out}");

    // ---- the account to delete
    let (code, _, err) = world.cli(&["account", "grant", "maya", "admin", "handbook"]);
    assert_eq!(code, 0, "{err}");
    let (code, plan, err) = world.cli(&["account", "delete", "noor", "--plan"]);
    assert_eq!(code, 0, "{plan}\n{err}");
    for never in [M_NAME, "Noor"] {
        assert!(!plan.contains(never), "the plan says {never}: {plan}");
    }
    let (code, out, err) = world.cli(&[
        "account",
        "delete",
        "noor",
        "--plan-digest",
        &account_token_of(&plan),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("is deleted"), "{out}");

    // ---- a wiki imported with an author's name, and the name removed
    let bundle = world.tmp.0.join("bundle");
    std::fs::create_dir_all(bundle.join("pages")).unwrap();
    std::fs::create_dir_all(bundle.join("history")).unwrap();
    std::fs::write(
        bundle.join("wiki-bundle.yaml"),
        "format: portable-wiki-bundle\nversion: '0.4'\nlicense: CC-BY-SA-4.0\n",
    )
    .unwrap();
    let page = |n: u32| format!("---\ntitle: Home\nid: home\n---\n\nRevision {n} of the page.\n");
    std::fs::write(bundle.join("pages/Home.md"), page(3)).unwrap();
    let lines: Vec<String> = (1..=3)
        .map(|n| {
            serde_json::json!({
                "rev": format!("r{n}"),
                "parent": if n == 1 { serde_json::Value::Null } else { format!("r{}", n - 1).into() },
                "type": "edit", "at": format!("2025-01-0{n}T00:00:00Z"),
                "author": {"id": "ann", "name": M_IMPORTED},
                "content": page(n),
            })
            .to_string()
        })
        .collect();
    std::fs::write(bundle.join("history/home.jsonl"), lines.join("\n") + "\n").unwrap();
    let (code, out, err) = world.cli(&[
        "wiki",
        "import-bundle",
        "orchard",
        bundle.to_str().unwrap(),
        "--name",
        "Orchard",
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(
        !found_in(&files(&data), M_IMPORTED).is_empty(),
        "the imported name is in the repository"
    );
    let imported = ["wiki", "remove", "orchard", "--imported-name", "-"];
    let mut plan_imported = imported.to_vec();
    plan_imported.insert(3, "--plan");
    let (code, plan, err) = world.cli_stdin(&format!("{M_IMPORTED}\n"), &plan_imported);
    assert_eq!(code, 0, "{plan}\n{err}");
    let mut run_imported = imported.to_vec();
    let digest = token_of(&plan);
    run_imported.extend(["--plan-digest", digest.as_str()]);
    let (code, out, err) = world.cli_stdin(&format!("{M_IMPORTED}\n"), &run_imported);
    assert_eq!(code, 0, "{out}\n{err}");

    // ---- afterwards, before the store is compacted: the repository and the store hold nothing that was removed; the compaction is due
    let (code, status, _) = world.cli(&["status"]);
    assert_eq!(code, 0);
    assert!(status.contains("compaction due since"), "{status}");
    // `serve` is stopped, and this test's own handle on the store is closed (a held store refuses the compaction, and says so).
    world.store = Arc::new(inklkunn_store::SqliteStore::open_in_memory().unwrap());
    let (code, out, err) = world.cli(&["compact"]);
    assert_eq!(code, 0, "{out}\n{err}");
    world.store =
        Arc::new(inklkunn_store::SqliteStore::open(&world.settings.store_path()).unwrap());
    let (_, status, _) = world.cli(&["status"]);
    assert!(!status.contains("compaction due since"), "{status}");

    let after = files(&data);
    for marker in [M_TEXT, M_COMMENT, M_NAME, M_IMPORTED] {
        assert_eq!(
            found_in(&after, marker),
            Vec::<PathBuf>::new(),
            "{marker} is still in a file inklkunn writes"
        );
    }
    // **A removed summary stands where the plan listed it and nowhere else**: the proposal's own summary is free text of the store, which
    // the plan lists and a run never splices (RFC 013 D-6). It is in the store file alone, and the plan said where.
    assert!(
        handbook_plan.contains("the removed summary of")
            && handbook_plan.contains("proposals.summary row"),
        "the plan lists the proposal's summary: {handbook_plan}"
    );
    let store_file = data.join("store.sqlite");
    assert_eq!(
        found_in(&after, M_SUMMARY),
        vec![store_file],
        "the removed summary is in the store's listed cell and nowhere else"
    );
    // What the plan listed stays, and so does the hide that was not named: its text is where it was, and a reader does not see it.
    assert!(
        !found_in(&after, "qzmarkcopyone").is_empty(),
        "the listed near copy stays"
    );
    assert!(
        !found_in(&after, M_KEPT).is_empty(),
        "the hide not named is not removed"
    );
    let (code, list, err) = world.cli(&["wiki", "remove", "handbook", "--list"]);
    assert_eq!(code, 0, "{err}");
    assert!(list.contains(&act_kept), "{list}");
    // A removed hide stays an act in force (the tombstone reads *removed*): the list still has it, and a plan naming it says there is nothing left.
    assert!(list.contains(&act_comment), "{list}");

    // ---- a new export and a new backup hold none of it
    let export = world.tmp.0.join("export");
    let (code, out, err) = world.cli(&[
        "wiki",
        "export",
        "handbook",
        "--bundle",
        export.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    let exported = files(&export);
    assert!(!exported.is_empty());
    let archive = world.tmp.0.join("backup.tar");
    let (code, out, err) = world.cli(&["backup", "--to", archive.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}\n{err}");
    let backed_up = vec![(archive.clone(), std::fs::read(&archive).unwrap())];
    for marker in [M_TEXT, M_SUMMARY, M_COMMENT, M_NAME, M_IMPORTED] {
        assert!(
            found_in(&exported, marker).is_empty(),
            "{marker} in the export"
        );
    }
    // The backup holds the store, so it holds what the plan listed there, and nothing else.
    for marker in [M_TEXT, M_COMMENT, M_NAME, M_IMPORTED] {
        assert!(
            found_in(&backed_up, marker).is_empty(),
            "{marker} in the backup"
        );
    }

    // ---- the wiki is whole: the history keeps its numbers and dates, verifies, and every old id answers 308 to the new one
    assert_eq!(
        numbers(&world),
        before_numbers,
        "every change keeps its number"
    );
    assert!(world.storage().verify(&repo).unwrap().verdict.ok);
    let blocks_after = world.blocks();
    assert_eq!(blocks_after.len(), blocks_before.len());
    let running = Running::start(&world);
    let mut reader = running.browser();
    let moved: Vec<(&String, &String)> = blocks_before
        .iter()
        .zip(&blocks_after)
        .filter(|(old, new)| old != new)
        .collect();
    assert!(!moved.is_empty(), "the removal moved ids");
    for (old, new) in moved {
        let reply = reader.get(&format!("/handbook/-/change/{old}"));
        assert_eq!(reply.status, 308, "{old}: {}\n{}", reply.head, reply.body);
        assert!(
            reply.location().contains(new.as_str()),
            "{old}: {}",
            reply.head
        );
    }
    assert_eq!(
        dates_of(&reader.get(history_page).body),
        before_dates,
        "every change keeps its date"
    );
    for path in [
        "/handbook/Help",
        "/handbook/-/history/Help",
        "/handbook/-/changes",
        "/handbook/-/proposals",
        "/handbook/-/views",
        "/orchard/Home",
    ] {
        let page = reader.get(path);
        assert_eq!(page.status, 200, "{path}: {}\n{}", page.head, page.body);
        for marker in [M_TEXT, M_SUMMARY, M_COMMENT, M_NAME, M_KEPT, M_IMPORTED] {
            assert!(!page.body.contains(marker), "{path} shows {marker}");
        }
    }
    // The hide that was not named still hides, on the proposal's page.
    let page = reader.get(&proposal_page(&p_open));
    assert_eq!(page.status, 200, "{}", page.body);
    assert!(!page.body.contains(M_KEPT), "the hidden comment is shown");
    running.stop();
    // Nothing is left beside the wiki.
    let layout = RootLayout::new(world.settings.wikis_root());
    for gone in [
        layout.removal_marker(&world.wiki.id),
        layout.rebuild_dir(&world.wiki.id),
        layout.removed_dir(&world.wiki.id),
    ] {
        assert!(!gone.exists(), "{}", gone.display());
    }
    // The store says the removal is finished, and the account is deleted.
    let acts_done = world.store.rebuild_acts_of(&world.wiki.id).unwrap();
    assert!(!acts_done.is_empty());
    assert!(
        acts_done
            .iter()
            .all(|a| matches!(a.end, Some((inklkunn_store::RebuildEnd::Finished, _)))),
        "{acts_done:?}"
    );
    assert!(world.store.account_deletion(&noor_id).unwrap().is_some());
}

/// The rehearsal over the floor prikk (CI's first), with a key retired first.
#[test]
fn a_wiki_is_rehearsed_through_a_removal_and_an_account_deletion_on_the_floor_prikk() {
    let Some(floor) = crate::keys::tests::prikk_probes::prikk_floor() else {
        return;
    };
    rehearse(World::on("removal-rehearsal-floor", floor), true);
}

/// The same rehearsal over the first prikk of 0.57.0 or later (the test-only one beside the floor in CI), where a retirement is refused.
#[test]
fn a_wiki_is_rehearsed_through_a_removal_and_an_account_deletion_on_a_newer_prikk() {
    let Some(newer) = crate::keys::tests::prikk_probes::prikk_057() else {
        return;
    };
    rehearse(World::on("removal-rehearsal-newer", newer), false);
}
