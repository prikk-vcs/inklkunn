#![allow(clippy::expect_used, clippy::unwrap_used)]
//! A write that meets a backup's lease and waits its usual bound (ten seconds) is refused with *this wiki is being backed up* (the API's
//! detail adds *try again in a moment*) (RFC 012 D-1, D-7), **never a general busy**: on the acceptance page, on the page that makes a view, and through the
//! write API. Each is asked at once, in a thread of its own, so that the three wait out the one bound together. When the backup lets go
//! the same acceptance is signed. Needs prikk and prints `skipping: prikk not on PATH` without it.

use inklkunn_core::WriteLeases;

use super::api::{API, api, json_field};
use super::knowledge::signed_into_history;
use super::*;

/// The page's heading, whole (`outcome.backup`): when to send again is the note under it.
const HEADING: &str = "<h1>This wiki is being backed up</h1>";
/// How the API's detail begins (`problem.backup.detail`): it has no note, and says when itself.
const DETAIL: &str = "This wiki is being backed up; try again in a moment";

#[test]
fn a_write_that_waits_out_its_bound_for_a_backup_is_told_the_wiki_is_being_backed_up_and_is_never_told_busy()
 {
    let Some(world) = World::new("backed-up") else {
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
    let mut quinn = join(&world, &running, "quinn", "Quinn Reviewer", Role::Reviewer);
    let auth = running.services.auth.clone().expect("sign-in is served");
    let accept_token = auth
        .issue_token(
            &world.account_of("maya"),
            Scope::Accept,
            "script",
            3600,
            now(),
        )
        .unwrap()
        .secret
        .as_str()
        .to_owned();
    // Two proposals, each approved: one is accepted through the page, one through the API.
    let by_page = propose_edit(&mut noor, "Help", "Say which brackets", clarify_reading);
    let by_api = propose_edit(&mut noor, "Help", "Say that it says so", say_so);
    for id in [&by_page, &by_api] {
        let page = maya.browser.get(&proposal_page(id));
        let mut form = form_to(&page, &format!("{}/decide", proposal_page(id)));
        form.set("body", "Read, and it says what it says.");
        assert_eq!(
            maya.browser.submit(&form, Some(("op", "approve"))).status,
            303
        );
    }
    let tag = {
        let got = api(
            &running,
            "GET",
            &format!("{API}/proposals/{by_api}"),
            Some(&accept_token),
            None,
            None,
        );
        assert_eq!(got.status, 200, "{}\n{}", got.head, got.body);
        got.header("etag").expect("an ETag")
    };
    let before = world.blocks();

    // A backup holds the wiki (the command line's lease, as `inklkunn backup` takes it): the lock, and the word in its record.
    let backup = WriteLeases::new(RootLayout::new(world.settings.wikis_root()));
    let held = backup
        .try_acquire_for_backup(&world.wiki.id)
        .expect("the backup's lease");

    let started = Instant::now();
    let (page, view, scripted) = std::thread::scope(|scope| {
        let page = scope.spawn(|| {
            let shown = maya.browser.get(&proposal_page(&by_page));
            let form = form_to(&shown, &format!("{}/accept", proposal_page(&by_page)));
            maya.browser.submit(&form, None)
        });
        let view = scope.spawn(|| {
            let shown = quinn.browser.get("/handbook/-/views/new");
            let mut form = form_to(&shown, "/handbook/-/views/new");
            form.set("name", "reading")
                .check("kind", "interpretation")
                .set("from", "main");
            quinn.browser.submit(&form, None)
        });
        let scripted = scope.spawn(|| {
            api(
                &running,
                "POST",
                &format!("{API}/proposals/{by_api}/acceptances"),
                Some(&accept_token),
                Some(&tag),
                Some("{}"),
            )
        });
        (
            page.join().unwrap(),
            view.join().unwrap(),
            scripted.join().unwrap(),
        )
    });
    // They waited the bound (ten seconds) and no more than a little over.
    let waited = started.elapsed();
    assert!(
        waited >= Duration::from_secs(9) && waited < Duration::from_secs(60),
        "{waited:?}"
    );
    // The page: the sentence, as the heading; and not the general busy.
    assert_eq!(page.status, 503, "{}\n{}", page.head, page.body);
    assert!(page.body.contains(HEADING), "{}", page.body);
    assert!(!page.body.contains("The wiki is busy"), "{}", page.body);
    assert!(page.header("retry-after").is_some(), "{}", page.head);
    // The view: the same.
    assert_eq!(view.status, 503, "{}\n{}", view.head, view.body);
    assert!(view.body.contains(HEADING), "{}", view.body);
    assert!(!view.body.contains("The wiki is busy"), "{}", view.body);
    // The API: `busy` for a client that waits and asks again, with the reason and the sentence.
    assert_eq!(scripted.status, 503, "{}\n{}", scripted.head, scripted.body);
    assert_eq!(
        json_field(&scripted.body, "reason").as_deref(),
        Some("backed-up"),
        "{}",
        scripted.body
    );
    assert!(
        json_field(&scripted.body, "detail").is_some_and(|d| d.starts_with(DETAIL)),
        "{}",
        scripted.body
    );
    assert!(
        scripted.header("retry-after").is_some(),
        "{}",
        scripted.head
    );
    assert_eq!(world.blocks(), before, "nothing was written");

    // The backup lets go: the same acceptance is signed.
    drop(held);
    let shown = maya.browser.get(&proposal_page(&by_page));
    let form = form_to(&shown, &format!("{}/accept", proposal_page(&by_page)));
    signed_into_history(&maya.browser.submit(&form, None));
    assert_eq!(world.blocks().len(), before.len() + 1);
    let _ = running.stop();
}
