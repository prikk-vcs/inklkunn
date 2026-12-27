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
        err.contains("wiki(s) handbook still carries its name"),
        "{err}"
    );
    // The sign-in name is gone: the way forward names the account by its id, and the command it gives.
    assert!(
        err.contains(&format!("inklkunn account delete {noor_id} --plan")),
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
}
