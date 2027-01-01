#![allow(clippy::expect_used, clippy::unwrap_used)]
//! RFC 013 D-9, end to end (handoff 013 RM-T6): **an account is deleted by the operator** with the real server, a real accepted change
//! of the account, a real open proposal and real comments. The plan reads every wiki; the run clears the account in the store at
//! once and then rebuilds the history without its name; every surface says *former member* and none says the name.

use inklkunn_store::{AccountStore, LoginName, ProposalState, ProposalStore};

use super::*;

fn token_of(out: &str) -> String {
    out.lines()
        .find_map(|l| l.split("--plan-digest ").nth(1))
        .unwrap_or_else(|| panic!("{out}"))
        .trim()
        .to_owned()
}

#[test]
fn a_deleted_account_is_a_former_member_everywhere_and_its_name_is_nowhere() {
    let Some(world) = World::new("account-delete") else {
        return;
    };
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
    // Noor's change is accepted (the history names her), she comments on it, and a second proposal of hers stays open.
    let p1 = propose_edit(&mut noor, "Help", "Say which brackets", clarify_reading);
    let p2 = propose_edit(&mut noor, "Help", "Reword the brackets", reword_reading);
    let commented = comment(
        &mut noor,
        &p1,
        "Please check the wording of this paragraph.",
    );
    assert_eq!(commented.status, 303, "{}", commented.body);
    let page = maya.browser.get(&proposal_page(&p1));
    let mut form = form_to(&page, &format!("{}/decide", proposal_page(&p1)));
    form.set("body", "Looks right to me.");
    let decided = maya.browser.submit(&form, Some(("op", "approve")));
    assert_eq!(decided.status, 303, "{}", decided.body);
    let page = maya.browser.get(&proposal_page(&p1));
    let form = form_to(&page, &format!("{}/accept", proposal_page(&p1)));
    let accepted = maya.browser.submit(&form, None);
    assert_eq!(accepted.status, 200, "{}", accepted.body);
    let before = page_text(&mut maya.browser, "/handbook/-/history/Help");
    assert!(before.contains("Noor Contributor"), "{before}");
    running.stop();
    // A second wiki, so that the run has a wiki to go on from.
    let (code, _, err) = world.cli(&["wiki", "create", "other", "--name", "Other"]);
    assert_eq!(code, 0, "{err}");
    let blocks_before = world.blocks();

    // ---- the operator reads the plan: the account's roles, its open proposal, what the history says of it; no name
    let noor_id = world
        .store
        .account_by_login(&LoginName::parse("noor").unwrap())
        .unwrap()
        .unwrap()
        .id;
    let (code, plan, err) = world.cli(&["account", "delete", "noor", "--plan"]);
    assert_eq!(code, 0, "{plan}\n{err}");
    assert!(plan.contains(noor_id.as_str()), "{plan}");
    assert!(plan.contains("1 open proposal(s)"), "{plan}");
    assert!(plan.contains("name the account"), "{plan}");
    for never in ["Noor", "noor@"] {
        assert!(!plan.contains(never), "{never}: {plan}");
    }
    // Nothing was written by the plan.
    assert_eq!(world.store.account_deletion(&noor_id).unwrap(), None);
    assert!(!world.store.account(&noor_id).unwrap().unwrap().disabled);

    // ---- the last administrator who can sign in is not deleted: the plan refuses and names the grant command
    let (code, _, err) = world.cli(&["account", "grant", "maya", "admin", "handbook"]);
    assert_eq!(code, 0, "{err}");
    let (code, plan_maya, err) = world.cli(&["account", "delete", "maya", "--plan"]);
    assert_eq!(code, 1, "{plan_maya}");
    assert!(plan_maya.contains("last administrator"), "{plan_maya}");
    assert!(plan_maya.contains("inklkunn account grant"), "{plan_maya}");
    assert!(err.contains("refused"), "{err}");

    // ---- the run, killed between the wikis: step 1 is done for good, the wikis done are recorded, and a plan made again says so
    let token = token_of(&plan);
    crate::remove::run::KILL_AT.with(|k| k.set(Some("between-wikis")));
    let (code, out, err) = world.cli(&["account", "delete", "noor", "--plan-digest", &token]);
    crate::remove::run::KILL_AT.with(|k| k.set(None));
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains("killed at between-wikis"), "{err}");
    // Step 1 was one transaction, and said what it did in counts.
    assert!(
        out.contains("1 role(s) taken away, 1 open proposal(s) withdrawn"),
        "{out}"
    );
    let half = world.store.account_deletion(&noor_id).unwrap().unwrap();
    assert_eq!(half.wikis.len(), 1, "the first wiki is recorded as done");
    assert!(world.store.account(&noor_id).unwrap().unwrap().disabled);
    let (code, again, err) = world.cli(&["account", "delete", noor_id.as_str(), "--plan"]);
    assert_eq!(code, 0, "{again}\n{err}");
    assert!(again.contains("1 of 2 wiki(s)"), "{again}");
    let token = token_of(&again);
    let (code, out, err) = world.cli(&[
        "account",
        "delete",
        noor_id.as_str(),
        "--plan-digest",
        &token,
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("is deleted"), "{out}");
    // A deletion that also rebuilt a wiki is one due fact, and it is the deletion (R7-10): named once, and not as a removal.
    assert_eq!(
        out.matches("compaction due since").count(),
        1,
        "one fact: {out}"
    );
    assert!(
        out.contains(&format!("(account deletion {noor_id})")) && !out.contains("(removal "),
        "{out}"
    );
    let (_, status_out, _) = world.cli(&["status"]);
    assert!(
        status_out.contains(&format!("(account deletion {noor_id})")),
        "status says what the outcome said: {status_out}"
    );
    // The outcome says what it did not reach, once, and the date before which backups are to be destroyed (RM-T7, D-10).
    assert_eq!(
        out.matches("What this removal does not reach:").count(),
        1,
        "{out}"
    );
    assert!(
        out.contains("Destroy every backup, export and archive made before "),
        "{out}"
    );
    assert_ne!(world.blocks(), blocks_before, "the history was rebuilt");
    let account = world.store.account(&noor_id).unwrap().unwrap();
    assert!(account.disabled && account.local.is_none());
    let tag = &noor_id.as_str()[noor_id.as_str().len() - 8..];
    assert_eq!(account.display_name.former_member_tag(), Some(tag));
    assert_eq!(
        world
            .store
            .proposal(&inklkunn_store::ProposalId::parse(&p2).unwrap(), None)
            .unwrap()
            .unwrap()
            .state,
        ProposalState::Withdrawn,
        "an open proposal is withdrawn"
    );
    use inklkunn_store::RoleStore;
    assert_eq!(
        world.store.role(&noor_id, &world.wiki.id).unwrap(),
        None,
        "its role is taken away"
    );
    let deletion = world.store.account_deletion(&noor_id).unwrap().unwrap();
    assert_eq!(deletion.wikis.len(), 2, "both wikis are recorded as done");
    // The trail has the run, with the id and fixed words.
    let (_, trail, _) = world.cli(&["audit", "export"]);
    assert!(trail.contains("account-delete"), "{trail}");
    assert!(!trail.contains("Noor"), "{trail}");

    // ---- the name is nowhere: not in the store (compacted), not in the repository, not in any file of the deployment
    for (path, bytes) in crate::admin::tests::world::all_files(&world.settings.data_dir) {
        for never in ["Noor Contributor", "Noor"] {
            assert!(
                !bytes.windows(never.len()).any(|w| w == never.as_bytes()),
                "{never} in {}",
                path.display()
            );
        }
    }

    // ---- every surface says *former member*; none says the name, and the account row remains for the id to point at
    let running = Running::start(&world);
    let mut maya = {
        let mut browser = running.browser();
        sign_in(&mut browser, "maya", &password_for("maya"), "/");
        browser
    };
    for path in [
        proposal_page(&p1),
        "/handbook/-/history/Help".to_owned(),
        proposal_page(&p2),
    ] {
        let page = page_text(&mut maya, &path);
        assert!(
            page.contains(&format!("former member {tag}")),
            "{path}: {page}"
        );
        assert!(!page.contains("Noor"), "{path}: {page}");
    }
    // **The withdrawn proposal says why, in words that name no one** (RM-M15), and the person who decides is told in the inbox, without
    // the author's name.
    let withdrawn = page_text(&mut maya, &proposal_page(&p2));
    assert!(
        withdrawn.contains("was withdrawn when its author&#39;s account was deleted"),
        "{withdrawn}"
    );
    assert!(
        !withdrawn.contains("Withdrawn by its proposer"),
        "no person withdrew it: {withdrawn}"
    );
    let inbox = page_text(&mut maya, "/-/inbox");
    assert!(
        inbox.contains("was withdrawn when its author&#39;s account was deleted"),
        "{inbox}"
    );
    assert!(!inbox.contains("Noor"), "{inbox}");
    // Her comment is still there, as a former member's.
    let page = page_text(&mut maya, &proposal_page(&p1));
    assert!(
        page.contains("Please check the wording of this paragraph."),
        "{page}"
    );
    // She cannot sign in: the same refusal as any wrong password.
    let mut stranger = running.browser();
    let page = stranger.get("/-/sign-in");
    let mut form = form_to(&page, "/-/sign-in");
    form.set("login", "noor")
        .set("password", &password_for("noor"));
    let refused = stranger.submit(&form, None);
    assert_eq!(refused.status, 401, "{}", refused.body);
    running.stop();
}

/// **RM-M2: a wiki read *not named* is not recorded done without a second read.** A proposal accepted after the run read the wikis and before
/// step 1 names the account in the history; the run plans every wiki again after step 1 and rebuilds from that plan, so no change of the history
/// names the account when it ends. The run says the wiki now differs from what it was made from.
#[test]
fn a_proposal_accepted_after_the_plan_was_read_and_before_step_one_is_rebuilt_out_all_the_same() {
    let Some(world) = World::new("account-delete-race") else {
        return;
    };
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
    let p1 = propose_edit(&mut noor, "Help", "Say which brackets", clarify_reading);
    let page = maya.browser.get(&proposal_page(&p1));
    let mut form = form_to(&page, &format!("{}/decide", proposal_page(&p1)));
    form.set("body", "Looks right to me.");
    let decided = maya.browser.submit(&form, Some(("op", "approve")));
    assert_eq!(decided.status, 303, "{}", decided.body);
    running.stop();
    let (code, _, err) = world.cli(&["account", "grant", "maya", "admin", "handbook"]);
    assert_eq!(code, 0, "{err}");

    // The plan: nothing in the history names her yet; one proposal of hers is open.
    let (code, plan, err) = world.cli(&["account", "delete", "noor", "--plan"]);
    assert_eq!(code, 0, "{plan}\n{err}");
    assert!(
        plan.contains("no change of its history names the account"),
        "{plan}"
    );
    let token = token_of(&plan);

    // The run reads the wikis, finds the plan as it was, and **before step 1** the proposal is accepted.
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<()>();
    let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
    let (code, out, err) = std::thread::scope(|scope| {
        let run = scope.spawn(|| {
            crate::remove::run::HOOK_AT.with(|h| {
                h.borrow_mut().push((
                    "before-step-1",
                    Box::new(move || {
                        ready_tx.send(()).unwrap();
                        go_rx.recv().unwrap();
                    }),
                ));
            });
            let done = world.cli(&["account", "delete", "noor", "--plan-digest", &token]);
            crate::remove::run::HOOK_AT.with(|h| h.borrow_mut().clear());
            done
        });
        ready_rx.recv().unwrap();
        let running = Running::start(&world);
        let mut browser = running.browser();
        sign_in(&mut browser, "maya", &password_for("maya"), "/");
        let page = browser.get(&proposal_page(&p1));
        let form = form_to(&page, &format!("{}/accept", proposal_page(&p1)));
        let accepted = browser.submit(&form, None);
        assert_eq!(accepted.status, 200, "{}", accepted.body);
        running.stop();
        go_tx.send(()).unwrap();
        run.join().unwrap()
    });
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(
        out.contains(
            "1 change(s) of its history name the account now; the plan the run was made from said 0"
        ),
        "{out}"
    );
    assert!(out.contains("is deleted"), "{out}");
    // The name is nowhere: the accepted change was rebuilt without it.
    for (path, bytes) in crate::admin::tests::world::all_files(&world.settings.data_dir) {
        for never in ["Noor Contributor", "Noor"] {
            assert!(
                !bytes.windows(never.len()).any(|w| w == never.as_bytes()),
                "{never} in {}",
                path.display()
            );
        }
    }
}

/// **RM-M10: the first run finishes** when a proposal of the account that step 1 withdraws holds the account's name in its own text: the plan
/// each wiki is rebuilt from is the one made after step 1, so step 1's own changes (the open state of a proposal and its draft) cannot make
/// the run differ from what it was made from.
#[test]
fn the_first_run_finishes_when_an_open_proposal_of_the_account_holds_its_name() {
    let Some(world) = World::new("account-delete-draft") else {
        return;
    };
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
    let p1 = propose_edit(&mut noor, "Help", "Say which brackets", clarify_reading);
    let page = maya.browser.get(&proposal_page(&p1));
    let mut form = form_to(&page, &format!("{}/decide", proposal_page(&p1)));
    form.set("body", "Looks right to me.");
    assert_eq!(
        maya.browser.submit(&form, Some(("op", "approve"))).status,
        303
    );
    let page = maya.browser.get(&proposal_page(&p1));
    let form = form_to(&page, &format!("{}/accept", proposal_page(&p1)));
    assert_eq!(maya.browser.submit(&form, None).status, 200);
    // Another proposal of hers, open, whose text holds her name.
    let p2 = propose_edit(&mut noor, "Help", "Another reading", |text| {
        format!("{}\nWritten by Noor Contributor.\n", reword_reading(text))
    });
    running.stop();
    let (code, _, err) = world.cli(&["account", "grant", "maya", "admin", "handbook"]);
    assert_eq!(code, 0, "{err}");

    let (code, plan, err) = world.cli(&["account", "delete", "noor", "--plan"]);
    assert_eq!(code, 0, "{plan}\n{err}");
    let token = token_of(&plan);
    let (code, out, err) = world.cli(&["account", "delete", "noor", "--plan-digest", &token]);
    assert_eq!(code, 0, "the first run finishes: {out}\n{err}");
    assert!(out.contains("is deleted"), "{out}");
    let noor_id = world
        .store
        .account_by_login(&LoginName::read_back("noor").unwrap())
        .unwrap();
    // The login is cleared by step 1: the account is read by its id.
    assert!(noor_id.is_none());
    let withdrawn = world
        .store
        .proposal(&inklkunn_store::ProposalId::parse(&p2).unwrap(), None)
        .unwrap()
        .unwrap();
    assert_eq!(withdrawn.state, ProposalState::Withdrawn);
}

/// **RM-M8: a run that stops names every wiki whose history still carries the account's name, and names the account by its id** (the sign-in
/// name is gone after step 1), with the way forward.
#[test]
fn a_run_that_stops_names_the_wikis_not_done_and_the_account_by_its_id() {
    let Some(world) = World::new("account-delete-stops") else {
        return;
    };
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
    let p1 = propose_edit(&mut noor, "Help", "Say which brackets", clarify_reading);
    let page = maya.browser.get(&proposal_page(&p1));
    let mut form = form_to(&page, &format!("{}/decide", proposal_page(&p1)));
    form.set("body", "Looks right to me.");
    assert_eq!(
        maya.browser.submit(&form, Some(("op", "approve"))).status,
        303
    );
    let page = maya.browser.get(&proposal_page(&p1));
    let form = form_to(&page, &format!("{}/accept", proposal_page(&p1)));
    assert_eq!(maya.browser.submit(&form, None).status, 200);
    running.stop();
    let (code, _, err) = world.cli(&["account", "grant", "maya", "admin", "handbook"]);
    assert_eq!(code, 0, "{err}");
    let noor_id = world
        .store
        .account_by_login(&LoginName::parse("noor").unwrap())
        .unwrap()
        .unwrap()
        .id;
    let (code, plan, err) = world.cli(&["account", "delete", "noor", "--plan"]);
    assert_eq!(code, 0, "{plan}\n{err}");
    assert!(
        plan.contains(&format!("Deleting account {noor_id} (sign-in name noor)")),
        "the plan says which account the text named, by both its words: {plan}"
    );
    let token = token_of(&plan);
    crate::remove::run::KILL_AT.with(|k| k.set(Some("built")));
    let (code, out, err) = world.cli(&["account", "delete", "noor", "--plan-digest", &token]);
    crate::remove::run::KILL_AT.with(|k| k.set(None));
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(out.contains("wiki handbook: not rebuilt"), "{out}");
    assert!(
        err.contains("wiki(s) handbook may still carry the account's name"),
        "{err}"
    );
    // The sign-in name is gone: the way forward names the account by its id, and the command it gives.
    assert!(
        err.contains(&format!("inklkunn account delete id:{noor_id} --plan")),
        "{err}"
    );
    assert!(
        !err.contains("noor "),
        "no sign-in name in the way forward: {err}"
    );
    // The plan made again by the id goes on from where it stopped.
    let (_, again, _) = world.cli(&["account", "delete", noor_id.as_str(), "--plan"]);
    assert!(
        again.contains(&format!("Deleting account {noor_id}"))
            && again.contains("marked deleted since"),
        "{again}"
    );
    // **RM-O11: every word that stops a run after step 1 names the id**, the digest that no longer fits among them: the plan of before
    // the deletion is not the plan of now.
    let (code, _, err) = world.cli(&[
        "account",
        "delete",
        noor_id.as_str(),
        "--plan-digest",
        &token,
    ]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("what the plan covered has changed")
            && err.contains(&format!("inklkunn account delete id:{noor_id} --plan")),
        "{err}"
    );
}

/// **R6-3 (readiness map G-5): the run is killed at each of the two points the first test did not set, and goes on.** *Before step 1*: nothing
/// was written (no deletion recorded, the account still signs in, the history is as it was) and the same digest still runs. *After step 1, before
/// any wiki*: the account is disabled and marked deleted, no wiki is recorded as done, a plan made again by the id says it goes on from there, and
/// its run finishes the deletion and the history. (`between-wikis` and `built` are set by the tests above.)
fn kill_the_run_at(name: &str, point: &'static str) {
    let Some(world) = World::new(name) else {
        return;
    };
    let running = Running::start(&world);
    let token = accepted_and_planned(&world, running);
    let noor_id = world
        .store
        .account_by_login(&LoginName::parse("noor").unwrap())
        .unwrap()
        .unwrap()
        .id;
    let blocks_before = world.blocks();
    crate::remove::run::KILL_AT.with(|k| k.set(Some(point)));
    let (code, out, err) = world.cli(&["account", "delete", "noor", "--plan-digest", &token]);
    crate::remove::run::KILL_AT.with(|k| k.set(None));
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains(&format!("killed at {point}")), "{err}");
    let deletion = world.store.account_deletion(&noor_id).unwrap();
    let account = world.store.account(&noor_id).unwrap().unwrap();
    if point == "before-step-1" {
        assert_eq!(deletion, None, "nothing was recorded");
        assert!(!account.disabled, "the account still signs in");
        assert_eq!(world.blocks(), blocks_before, "the history is as it was");
        // The plan still holds: the same digest runs the whole deletion.
        let (code, out, err) = world.cli(&["account", "delete", "noor", "--plan-digest", &token]);
        assert_eq!(code, 0, "{out}\n{err}");
        assert!(out.contains("is deleted"), "{out}");
    } else {
        let deletion = deletion.expect("step 1 was recorded");
        assert!(deletion.wikis.is_empty(), "no wiki is recorded as done");
        assert!(account.disabled, "the account is disabled");
        assert_eq!(world.blocks(), blocks_before, "no wiki was rebuilt yet");
        let (code, again, err) = world.cli(&["account", "delete", noor_id.as_str(), "--plan"]);
        assert_eq!(code, 0, "{again}\n{err}");
        assert!(again.contains("marked deleted since"), "{again}");
        let token = token_of(&again);
        let (code, out, err) = world.cli(&[
            "account",
            "delete",
            noor_id.as_str(),
            "--plan-digest",
            &token,
        ]);
        assert_eq!(code, 0, "{out}\n{err}");
        assert!(out.contains("is deleted"), "{out}");
        assert_ne!(world.blocks(), blocks_before, "the history was rebuilt");
        let done = world.store.account_deletion(&noor_id).unwrap().unwrap();
        assert!(!done.wikis.is_empty(), "the wiki is recorded as done");
    }
}

#[test]
fn a_run_killed_before_step_one_changes_nothing_and_the_same_digest_runs() {
    kill_the_run_at("account-delete-kill-before", "before-step-1");
}

#[test]
fn a_run_killed_after_step_one_and_before_any_wiki_goes_on_from_the_plan_by_the_id() {
    kill_the_run_at("account-delete-kill-deleted", "deleted");
}

/// **RM-N1: a hide of the author of a proposal's revision, made before the proposal was accepted, reaches the change it was accepted as.**
/// The reader masks that change's author through the proposal's hide; a removal that took the name from the store only would leave
/// `Proposed-By: <id> (<name>)` in the signed history and in the store's copy of the message while the tombstone said *removed*.
#[test]
fn a_hide_of_the_author_of_an_accepted_proposals_revision_is_taken_out_of_the_change_it_became() {
    use inklkunn_store::{
        GovernanceStore, HiddenItem, HiddenItemKind, HiddenParts, ReasonCategory, RemovalStore,
        TombstoneAct, TombstoneActId, TombstoneEvent, TombstoneEventId,
    };
    let Some(world) = World::new("rm-n1-accepted") else {
        return;
    };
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
    let p1 = propose_edit(&mut noor, "Help", "Say which brackets", clarify_reading);
    let page = maya.browser.get(&proposal_page(&p1));
    let mut form = form_to(&page, &format!("{}/decide", proposal_page(&p1)));
    form.set("body", "Looks right to me.");
    assert_eq!(
        maya.browser.submit(&form, Some(("op", "approve"))).status,
        303
    );
    let page = maya.browser.get(&proposal_page(&p1));
    let form = form_to(&page, &format!("{}/accept", proposal_page(&p1)));
    assert_eq!(maya.browser.submit(&form, None).status, 200);
    running.stop();
    let name = "Noor Contributor";
    let cells = |w: &World| -> Vec<String> {
        w.store
            .text_cells(&w.wiki.id)
            .unwrap()
            .into_iter()
            .filter(|c| c.table == "intents")
            .map(|c| c.raw)
            .collect()
    };
    assert!(
        cells(&world).iter().any(|m| m.contains(name)),
        "the store's copy of the message names her before"
    );
    // The hide is a record of the proposal's revision (made while it was held), by a moderator.
    let moderator = world.account_of("maya");
    let act = TombstoneActId::new();
    world
        .store
        .record_tombstone_event(&TombstoneEvent {
            id: TombstoneEventId::new(),
            wiki: world.wiki.id.clone(),
            at: 1_700_000_100,
            act: TombstoneAct::Hide,
            act_id: act.clone(),
            item: HiddenItem {
                kind: HiddenItemKind::ProposalRevision,
                id: p1.clone(),
                reference: Some("1".to_owned()),
            },
            parts: HiddenParts {
                content: false,
                summary: false,
                author: true,
            },
            category: Some(ReasonCategory::PersonalData),
            note: None,
            affected: None,
            by: inklkunn_store::governance::Actor {
                account: moderator,
                rung: Role::Maintainer,
            },
            policy_block: None,
            of_event: None,
            appeal: None,
            declined_transition: None,
        })
        .unwrap();
    let act = act.to_string();
    let blocks_before = world.blocks();
    let (code, plan, err) = world.cli(&["wiki", "remove", "handbook", "--plan", "--act", &act]);
    assert_eq!(code, 0, "{plan}\n{err}");
    assert!(
        plan.contains("accepted as 1 change(s) of the history"),
        "the plan says the history is rebuilt for it: {plan}"
    );
    let token = plan
        .lines()
        .find_map(|l| l.strip_prefix("plan digest: "))
        .unwrap_or_else(|| panic!("{plan}"))
        .to_owned();
    let (code, out, err) = world.cli(&[
        "wiki",
        "remove",
        "handbook",
        "--act",
        &act,
        "--plan-digest",
        &token,
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert_ne!(world.blocks(), blocks_before, "the history was rebuilt");
    // Neither the signed history nor the store's copy of the message holds the name.
    let bundle = world.tmp.0.join("rm-n1-bundle");
    let (code, out, err) = world.cli(&[
        "wiki",
        "export",
        "handbook",
        "--bundle",
        bundle.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    let mut history = String::new();
    for entry in std::fs::read_dir(bundle.join("history")).unwrap() {
        history.push_str(&std::fs::read_to_string(entry.unwrap().path()).unwrap());
    }
    assert!(!history.contains(name), "the exported history: {history}");
    assert!(
        cells(&world).iter().all(|m| !m.contains(name)),
        "the store's copy of the message: {:?}",
        cells(&world)
    );
    // **RM-O4: the record of the acceptance does not hold her id either**: the proposer is cleared with the proposal's link.
    {
        use inklkunn_store::AcceptanceStore;
        let sealed = world.store.sealed_acceptances(&world.wiki.id).unwrap();
        assert_eq!(sealed.len(), 1);
        assert!(
            sealed
                .iter()
                .all(|s| s.acceptance.proposer == inklkunn_store::Author::Removed),
            "{sealed:?}"
        );
    }
}

/// Two people, her proposal accepted (the history names her), the plan made, the server stopped; the second person is an administrator. What
/// RM-N2's tests start from. Returns the plan's digest.
fn accepted_and_planned(world: &World, running: Running) -> String {
    let mut maya = join(world, &running, "maya", "Maya Maintainer", Role::Maintainer);
    let mut noor = join(
        world,
        &running,
        "noor",
        "Noor Contributor",
        Role::Contributor,
    );
    let p1 = propose_edit(&mut noor, "Help", "Say which brackets", clarify_reading);
    let page = maya.browser.get(&proposal_page(&p1));
    let mut form = form_to(&page, &format!("{}/decide", proposal_page(&p1)));
    form.set("body", "Looks right to me.");
    assert_eq!(
        maya.browser.submit(&form, Some(("op", "approve"))).status,
        303
    );
    let page = maya.browser.get(&proposal_page(&p1));
    let form = form_to(&page, &format!("{}/accept", proposal_page(&p1)));
    assert_eq!(maya.browser.submit(&form, None).status, 200);
    running.stop();
    let (code, _, err) = world.cli(&["account", "grant", "maya", "admin", "handbook"]);
    assert_eq!(code, 0, "{err}");
    let (code, plan, err) = world.cli(&["account", "delete", "noor", "--plan"]);
    assert_eq!(code, 0, "{plan}\n{err}");
    token_of(&plan)
}

/// **RM-N2: the operator's digest covers the account and what it held, not each wiki's blocks.** Someone else's change is accepted after the
/// plan was made, while a server runs; the run plans each wiki under its own lease when its turn comes and is not stopped by it. Before,
/// every change accepted anywhere between the plan and the wiki's turn made the run stop at *what the plan covered has changed*.
#[test]
fn a_change_accepted_after_the_plan_was_made_does_not_stop_the_run() {
    let Some(world) = World::new("account-delete-after-plan") else {
        return;
    };
    let token = accepted_and_planned(&world, Running::start(&world));
    let blocks_planned = world.blocks();
    let running = Running::start(&world);
    let mut maya = running.browser();
    sign_in(&mut maya, "maya", &password_for("maya"), "/");
    let mut ruth = join(&world, &running, "ruth", "Ruth Reviewer", Role::Contributor);
    let p = propose_edit(&mut ruth, "Help", "Say that it says so", say_so);
    let page = maya.get(&proposal_page(&p));
    let mut form = form_to(&page, &format!("{}/decide", proposal_page(&p)));
    form.set("body", "Looks right to me.");
    assert_eq!(maya.submit(&form, Some(("op", "approve"))).status, 303);
    let page = maya.get(&proposal_page(&p));
    let form = form_to(&page, &format!("{}/accept", proposal_page(&p)));
    assert_eq!(maya.submit(&form, None).status, 200);
    running.stop();
    assert_ne!(world.blocks(), blocks_planned, "a change was accepted");
    let (code, out, err) = world.cli(&["account", "delete", "noor", "--plan-digest", &token]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("is deleted"), "{out}");
    for (path, bytes) in crate::admin::tests::world::all_files(&world.settings.data_dir) {
        assert!(
            !bytes
                .windows("Noor Contributor".len())
                .any(|w| w == b"Noor Contributor"),
            "the name is in {}",
            path.display()
        );
    }
}

/// **RM-N2: a wiki that cannot be rebuilt is named after step 1 and the others go on**, and the run is gone on from where it stopped once
/// the wiki can be rebuilt. (The first wiki's repository is out of its place while the run reaches it.)
#[test]
fn a_wiki_that_cannot_be_rebuilt_after_step_one_is_named_and_the_others_go_on() {
    use inklkunn_store::WikiStore;
    let Some(world) = World::new("account-delete-blocked") else {
        return;
    };
    let _ = accepted_and_planned(&world, Running::start(&world));
    let (code, _, err) = world.cli(&["wiki", "create", "other", "--name", "Other"]);
    assert_eq!(code, 0, "{err}");
    let (code, plan, err) = world.cli(&["account", "delete", "noor", "--plan"]);
    assert_eq!(code, 0, "{plan}\n{err}");
    let token = token_of(&plan);
    let noor = world.account_of("noor");
    let other = world
        .store
        .by_slug(&inklkunn_store::Slug::new("other").unwrap())
        .unwrap();
    // The first wiki's repository is moved aside once step 1 is done: its plan fails after the account is deleted.
    let repo =
        inklkunn_store::RootLayout::new(world.settings.wikis_root()).repo_dir(&world.wiki.id);
    let aside = repo.with_extension("aside");
    let (from, to) = (repo.clone(), aside.clone());
    crate::remove::run::HOOK_AT.with(|h| {
        h.borrow_mut().push((
            "deleted",
            Box::new(move || std::fs::rename(&from, &to).unwrap()),
        ));
    });
    let (code, out, err) = world.cli(&["account", "delete", "noor", "--plan-digest", &token]);
    crate::remove::run::HOOK_AT.with(|h| h.borrow_mut().clear());
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(out.contains("wiki handbook: not rebuilt"), "{out}");
    assert!(
        out.contains("wiki other: done"),
        "the other wiki went on: {out}"
    );
    assert!(
        err.contains("wiki(s) handbook may still carry the account's name")
            && err.contains(&format!("inklkunn account delete id:{noor} --plan")),
        "{err}"
    );
    let marked = world.store.account_deletion(&noor).unwrap().unwrap();
    assert_eq!(
        marked.wikis,
        vec![other.id.clone()],
        "only the wiki that was done is recorded"
    );
    // Put back, and gone on from where it stopped: the plan no longer refuses, and the run finishes.
    std::fs::rename(&aside, &repo).unwrap();
    let (code, again, err) = world.cli(&["account", "delete", &format!("id:{noor}"), "--plan"]);
    assert_eq!(code, 0, "{again}\n{err}");
    let (code, out, err) = world.cli(&[
        "account",
        "delete",
        &format!("id:{noor}"),
        "--plan-digest",
        &token_of(&again),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("is deleted"), "{out}");
}

/// **RM-O1, RM-P1: a wiki that never named the account is recorded done** after step 1, by the one predicate that read it *not named* before.
/// (The refusals that say only that a wiki cannot be **rebuilt**: a format no prikk makes, a change made with prikk directly, views whose logs
/// cannot be made again, are the plan's own tests in core: `a_wiki_that_cannot_be_rebuilt_but_names_no_one_holds_no_name…`. Not here: the
/// floor prikk, which CI puts first, reads nothing of a repository whose marker says 11, and a history that was not read is rightly not
/// *not named*.)
#[test]
fn a_wiki_that_never_named_the_account_is_recorded_done_by_the_run() {
    use inklkunn_store::WikiStore;
    let Some(world) = World::new("account-delete-not-named") else {
        return;
    };
    let _ = accepted_and_planned(&world, Running::start(&world));
    let (code, _, err) = world.cli(&["wiki", "create", "other", "--name", "Other"]);
    assert_eq!(code, 0, "{err}");
    let other = world
        .store
        .by_slug(&inklkunn_store::Slug::new("other").unwrap())
        .unwrap();
    let noor = world.account_of("noor");
    let (code, plan, err) = world.cli(&["account", "delete", "noor", "--plan"]);
    assert_eq!(code, 0, "{plan}\n{err}");
    assert!(
        plan.contains("no change of its history names the account"),
        "{plan}"
    );
    let (code, out, err) = world.cli(&[
        "account",
        "delete",
        "noor",
        "--plan-digest",
        &token_of(&plan),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    let marked = world.store.account_deletion(&noor).unwrap().unwrap();
    assert!(
        marked.wikis.contains(&other.id),
        "the wiki that names no one is recorded done: {out}"
    );
}

/// **RM-N2: an acceptance in flight across step 1 is not lost.** An acceptance that begins after the plan and before step 1 (its record is
/// open, its change not sealed) holds the message it means to seal, which names the proposer; it may seal after any read of the wiki. The wiki
/// is planned again after step 1, under its own lease, and the plan refuses it (it needs recovery): the run names it, **does not record it
/// done**, and nothing says the name is gone from a wiki that may still receive a change that names it.
#[test]
fn an_acceptance_in_flight_across_step_one_leaves_the_wiki_named_and_not_done() {
    // Twice: the message the acceptance means to seal names the account, and it names no one at all. **A wiki that needs recovery is not
    // recorded done either way**: a change that names no one now may still be sealed with a name the next moment.
    for named in [true, false] {
        let Some(world) = World::new(&format!("account-delete-in-flight-{named}")) else {
            return;
        };
        in_flight(&world, named);
    }
}

fn in_flight(world: &World, named: bool) {
    use inklkunn_store::{
        AcceptanceId, AcceptanceRecord, AcceptanceStore, IntentId, IntentRecord, ProposalId,
    };
    let running = Running::start(world);
    let mut maya = join(world, &running, "maya", "Maya Maintainer", Role::Maintainer);
    let mut noor = join(
        world,
        &running,
        "noor",
        "Noor Contributor",
        Role::Contributor,
    );
    let p1 = propose_edit(&mut noor, "Help", "Say which brackets", clarify_reading);
    let page = maya.browser.get(&proposal_page(&p1));
    let mut form = form_to(&page, &format!("{}/decide", proposal_page(&p1)));
    form.set("body", "Looks right to me.");
    assert_eq!(
        maya.browser.submit(&form, Some(("op", "approve"))).status,
        303
    );
    running.stop();
    let (code, _, err) = world.cli(&["account", "grant", "maya", "admin", "handbook"]);
    assert_eq!(code, 0, "{err}");
    let (code, plan, err) = world.cli(&["account", "delete", "noor", "--plan"]);
    assert_eq!(code, 0, "{plan}\n{err}");
    let token = token_of(&plan);
    let noor_id = world.account_of("noor");
    let base = world.blocks().first().cloned().unwrap_or_default();
    let message = {
        use inklkunn_core::message::{Actor, BlockId, Message, Summary};
        let actor = |id: &inklkunn_store::AccountId, name: &str| Actor::Account {
            id: id.clone(),
            name: inklkunn_store::DisplayName::new(name).unwrap(),
        };
        Message::proposal(
            Summary::from_text("Say which brackets").unwrap(),
            ProposalId::parse(&p1).unwrap(),
            if named {
                actor(&noor_id, "Noor Contributor")
            } else {
                actor(&world.account_of("maya"), "Maya Maintainer")
            },
            actor(&world.account_of("maya"), "Maya Maintainer"),
            BlockId::new(&base).unwrap(),
        )
        .unwrap()
        .to_text()
    };
    // The acceptance begins (and writes its intent) in the window before step 1: a server that has read the proposal and the actor.
    let store = world.store.clone();
    let (wiki, view) = (world.wiki.id.clone(), world.wiki.default_view.clone());
    let (proposal, maya_id) = (ProposalId::parse(&p1).unwrap(), world.account_of("maya"));
    let (proposer, base_block) = (noor_id.clone(), base.clone());
    crate::remove::run::HOOK_AT.with(|h| {
        h.borrow_mut().push((
            "before-step-1",
            Box::new(move || {
                let acceptance = AcceptanceId::new();
                store
                    .begin_acceptance(&AcceptanceRecord {
                        id: acceptance.clone(),
                        proposal: proposal.clone(),
                        revision: 1,
                        wiki: wiki.clone(),
                        view: view.clone(),
                        acceptor: maya_id.clone(),
                        acceptor_role: Role::Admin,
                        policy_version: "bootstrap-1".to_owned(),
                        policy_block: None,
                        hatch: false,
                        proposer: proposer.clone().into(),
                        digest: "0".repeat(64),
                        bytes: 1,
                        created_at: 100,
                    })
                    .unwrap();
                store
                    .record_intent(&IntentRecord {
                        id: IntentId::new(),
                        acceptance,
                        wiki: wiki.clone(),
                        view: view.clone(),
                        base_block: base_block.clone(),
                        message_digest: inklkunn_store::message_digest(&message),
                        message: message.clone(),
                        created_at: 101,
                    })
                    .unwrap();
            }),
        ));
    });
    let (code, out, err) = world.cli(&["account", "delete", "noor", "--plan-digest", &token]);
    crate::remove::run::HOOK_AT.with(|h| h.borrow_mut().clear());
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(out.contains("wiki handbook: not rebuilt"), "{out}");
    assert!(
        err.contains("wiki(s) handbook may still carry the account's name"),
        "{err}"
    );
    let marked = world.store.account_deletion(&noor_id).unwrap().unwrap();
    assert!(
        marked.wikis.is_empty(),
        "a wiki that may still receive a change that names the account is not recorded done"
    );
    // **RM-O2: step 1 did not withdraw the proposal whose acceptance is under way**: its page does not say *withdrawn* over a change that may
    // be sealed, and the run says it is not finished for it.
    let state = || {
        use inklkunn_store::ProposalStore;
        world
            .store
            .proposal(&ProposalId::parse(&p1).unwrap(), None)
            .unwrap()
            .unwrap()
            .state
    };
    assert_eq!(state(), inklkunn_store::ProposalState::HeldForReview);
    assert!(
        err.contains("have an acceptance under way")
            && out.contains("is not withdrawn: an acceptance of it is under way"),
        "{out}\n{err}"
    );
    // The acceptance ends without a seal (recovery abandons it): the next run withdraws the proposal and the wiki is done.
    {
        use inklkunn_store::{
            AcceptanceOutcome, AcceptanceResult, AcceptanceStore, IntentCompletion, IntentEnd,
        };
        for entry in world.store.open_intents(&world.wiki.id).unwrap() {
            world
                .store
                .finish_acceptance(&AcceptanceResult {
                    acceptance: entry.intent.acceptance.clone(),
                    outcome: AcceptanceOutcome::Failed {
                        word: "acceptance.failed".to_owned(),
                    },
                    at: 200,
                })
                .unwrap();
            world
                .store
                .complete_intent(&IntentCompletion {
                    intent: entry.intent.id.clone(),
                    end: IntentEnd::Abandoned,
                    at: 201,
                })
                .unwrap();
        }
    }
    let (code, again, err) = world.cli(&["account", "delete", &format!("id:{noor_id}"), "--plan"]);
    assert_eq!(code, 0, "{again}\n{err}");
    let (code, out, err) = world.cli(&[
        "account",
        "delete",
        &format!("id:{noor_id}"),
        "--plan-digest",
        &token_of(&again),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert_eq!(state(), inklkunn_store::ProposalState::Withdrawn);
    let marked = world.store.account_deletion(&noor_id).unwrap().unwrap();
    assert_eq!(marked.wikis, vec![world.wiki.id.clone()], "{out}");
}

/// **RM-N13: a hidden author is not told apart by the reason a proposal was withdrawn.** The author's account is deleted while their authorship
/// of the open proposal is hidden: the page and the inbox say only that the operator withdrew it, not that the author's account was deleted
/// (which, with the same moment's role decisions, would say which former member the hidden proposer was).
#[test]
fn the_withdrawal_of_a_proposal_whose_author_is_hidden_says_only_that_the_operator_did_it() {
    use inklkunn_store::governance::Actor as GovernanceActor;
    use inklkunn_store::{
        GovernanceStore, HiddenItem, HiddenItemKind, HiddenParts, ReasonCategory, TombstoneAct,
        TombstoneActId, TombstoneEvent, TombstoneEventId,
    };
    let Some(world) = World::new("account-delete-hidden-author") else {
        return;
    };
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
    let p2 = propose_edit(&mut noor, "Help", "Reword the brackets", reword_reading);
    // Maya has a say in it (a comment), so she is told of its withdrawal.
    assert_eq!(comment(&mut maya, &p2, "Looks fine.").status, 303);
    running.stop();
    let (code, _, err) = world.cli(&["account", "grant", "maya", "admin", "handbook"]);
    assert_eq!(code, 0, "{err}");
    let maya_id = world.account_of("maya");
    world
        .store
        .record_tombstone_event(&TombstoneEvent {
            id: TombstoneEventId::new(),
            wiki: world.wiki.id.clone(),
            at: 1_700_000_100,
            act: TombstoneAct::Hide,
            act_id: TombstoneActId::new(),
            item: HiddenItem {
                kind: HiddenItemKind::ProposalRevision,
                id: p2.clone(),
                reference: Some("1".to_owned()),
            },
            parts: HiddenParts {
                content: false,
                summary: false,
                author: true,
            },
            category: Some(ReasonCategory::PersonalData),
            note: None,
            affected: None,
            by: GovernanceActor {
                account: maya_id,
                rung: Role::Maintainer,
            },
            policy_block: None,
            of_event: None,
            appeal: None,
            declined_transition: None,
        })
        .unwrap();
    let (code, plan, err) = world.cli(&["account", "delete", "noor", "--plan"]);
    assert_eq!(code, 0, "{plan}\n{err}");
    let (code, out, err) = world.cli(&[
        "account",
        "delete",
        "noor",
        "--plan-digest",
        &token_of(&plan),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    let running = Running::start(&world);
    let mut maya = {
        let mut browser = running.browser();
        sign_in(&mut browser, "maya", &password_for("maya"), "/");
        browser
    };
    let page = page_text(&mut maya, &proposal_page(&p2));
    assert!(
        page.contains("was withdrawn by the person who runs this server"),
        "{page}"
    );
    assert!(!page.contains("account was deleted"), "{page}");
    let inbox = page_text(&mut maya, "/-/inbox");
    assert!(
        inbox.contains("was withdrawn by the person who runs this server"),
        "{inbox}"
    );
    assert!(!inbox.contains("account was deleted"), "{inbox}");
    running.stop();
}

/// **R7-10: an account deletion that rebuilds no wiki still makes the store due for compaction**, and the outcome and `inklkunn status`
/// say it as one fact that names the deletion, not a removal. An account that wrote nothing is in no wiki's history, so step 1 is all
/// there is of the run; the store's free pages may still hold the names the account had before step 1 cleared them.
#[test]
fn a_deletion_that_rebuilds_no_wiki_still_makes_the_store_due_and_status_says_so() {
    let Some(world) = World::new("account-delete-quiet") else {
        return;
    };
    let running = Running::start(&world);
    let _ = join(&world, &running, "quiet", "Quiet Person", Role::Contributor);
    running.stop();
    let (_, status_out, _) = world.cli(&["status"]);
    assert!(
        !status_out.contains("compaction due"),
        "nothing yet: {status_out}"
    );
    let quiet = world.account_of("quiet");
    let (code, plan, err) = world.cli(&["account", "delete", "quiet", "--plan"]);
    assert_eq!(code, 0, "{plan}\n{err}");
    assert!(
        plan.contains("no change of its history names the account"),
        "{plan}"
    );
    let (code, out, err) = world.cli(&[
        "account",
        "delete",
        "quiet",
        "--plan-digest",
        &token_of(&plan),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("is deleted"), "{out}");
    let named = format!("(account deletion {quiet})");
    assert!(
        out.contains("compaction due since") && out.contains(&named) && !out.contains("(removal "),
        "the outcome names the deletion: {out}"
    );
    assert!(
        world.store.compaction_due().unwrap().is_some(),
        "a fact of the store's rows, though no wiki was rebuilt"
    );
    let (_, status_out, _) = world.cli(&["status"]);
    assert!(
        status_out.contains("compaction due since") && status_out.contains(&named),
        "status says the same: {status_out}"
    );
}
