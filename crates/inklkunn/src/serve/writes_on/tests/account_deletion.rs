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
    assert!(out.contains("roles are taken away"), "{out}");
    assert!(out.contains("is deleted"), "{out}");
    assert_ne!(world.blocks(), blocks_before, "the history was rebuilt");
    let account = world.store.account(&noor_id).unwrap().unwrap();
    assert!(account.disabled && account.local.is_none());
    let tag = &noor_id.as_str()[noor_id.as_str().len() - 8..];
    assert_eq!(
        account.display_name.as_str(),
        format!("former member {tag}")
    );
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
