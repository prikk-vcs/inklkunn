//! **A hidden file's name is the moderate rung's alone, on every surface** (the 0.6.0 build's N-4; M-3's rule made whole; threat model
//! INV-13's attachment row): the change view's list of what a change did, the API's change, the lists of changes and of proposals and their
//! feeds, a removal proposal's page and the summary of its draft. Each is asked as someone who may not moderate (nobody signed in, an
//! observer, a contributor) and as the moderator. The file is `tray.png` and its sidecar, written by change 4.

use axum::http::StatusCode;
use inklkunn_store::AccountId;

use super::surfaces::{hide_file, with_attachment};
use super::{Env, change, read};
use crate::common::{get_as, post_form};

const NAME: &str = "tray";

fn those_who_may_not(e: &Env) -> Vec<Option<AccountId>> {
    vec![None, Some(e.reader.clone()), Some(e.author.clone())]
}

/// The change view of change 4, as `who` reads it, in HTML.
async fn change_view(e: &Env, who: Option<&AccountId>) -> String {
    let a = read(e, &format!("/handbook/-/change/{}", change(4)), who).await;
    assert_eq!(a.status, StatusCode::OK, "{who:?}: {}", a.body());
    a.body()
}

#[tokio::test]
async fn the_change_view_says_a_file_until_it_is_hidden_then_a_file_hidden_and_the_name_to_the_moderate_rung_alone()
 {
    let e = with_attachment().await;
    // Before the hide: a file is never named by this list, whoever reads it, and the file and its sidecar are one entry.
    for who in [None, Some(e.maintainer.clone())] {
        let body = change_view(&e, who.as_ref()).await;
        assert_eq!(
            body.matches("Added an attachment or another file that is not a page")
                .count(),
            1,
            "{who:?}: {body}"
        );
        assert!(!body.contains(NAME), "{who:?}: {body}");
    }
    let hidden = hide_file(&e).await;
    assert_eq!(hidden.status, StatusCode::OK, "{}", hidden.body());
    for who in those_who_may_not(&e) {
        let body = change_view(&e, who.as_ref()).await;
        assert!(
            body.contains("Added a file (hidden)"),
            "{who:?}: the change says a file, hidden: {body}"
        );
        assert_eq!(body.matches("Added a file (hidden)").count(), 1, "{who:?}");
        assert!(
            !body.contains(NAME),
            "{who:?}: a hidden file's name is not in the change view: {body}"
        );
    }
    let body = change_view(&e, Some(&e.maintainer)).await;
    assert!(
        body.contains("Added the file tray.png (hidden)"),
        "the moderate rung is told the name: {body}"
    );
    assert_eq!(
        body.matches("Added the file tray.png (hidden)").count(),
        1,
        "a file and its sidecar are one entry: {body}"
    );
}

#[tokio::test]
async fn the_apis_change_never_names_a_file_to_anyone_hidden_or_not() {
    let e = with_attachment().await;
    let hidden = hide_file(&e).await;
    assert_eq!(hidden.status, StatusCode::OK, "{}", hidden.body());
    let who: Vec<Option<AccountId>> = vec![
        None,
        Some(e.reader.clone()),
        Some(e.author.clone()),
        Some(e.maintainer.clone()),
    ];
    let uri = format!("/handbook/-/api/v1/revisions/{}", change(4));
    let mut answers = Vec::new();
    for who in &who {
        let a = get_as(&e.w, &uri, who.as_ref()).await;
        assert_eq!(a.status, StatusCode::OK, "{who:?}: {}", a.body());
        let body = a.body();
        assert!(!body.contains(NAME), "{who:?}: {body}");
        assert!(body.contains("\"kind\":\"file\""), "{who:?}: {body}");
        answers.push(body);
    }
    // The same answer for every reader: the API has no rung to tell.
    assert!(
        answers.windows(2).all(|pair| pair.first() == pair.get(1)),
        "{answers:?}"
    );
}

#[tokio::test]
async fn the_lists_of_changes_and_their_feeds_name_pages_only() {
    let e = with_attachment().await;
    let hidden = hide_file(&e).await;
    assert_eq!(hidden.status, StatusCode::OK, "{}", hidden.body());
    for who in [None, Some(e.maintainer.clone())] {
        for uri in [
            "/handbook/-/changes",
            "/handbook/-/changes.atom",
            "/handbook/-/api/v1/changes",
            "/handbook/-/history/Home",
        ] {
            let a = read(&e, uri, who.as_ref()).await;
            assert_eq!(a.status, StatusCode::OK, "{who:?} {uri}: {}", a.body());
            assert!(!a.body().contains(NAME), "{who:?} {uri}: {}", a.body());
        }
    }
}

/// The removal form's draft as `who` reads it, and the proposal `who` sends from it: its address.
async fn remove_as(e: &Env, who: &AccountId) -> (String, String) {
    let form = get_as(&e.w, "/handbook/-/attachment-remove/tray.png", Some(who)).await;
    assert_eq!(form.status, StatusCode::OK, "{}", form.body());
    let body = form.body();
    let summary = {
        let at = body.find("name=\"summary\"").expect("the summary field");
        let rest = body.get(at..).expect("rest");
        let value = rest.find("value=\"").expect("a value") + "value=\"".len();
        rest.get(value..)
            .and_then(|r| r.split('"').next())
            .expect("a summary")
            .to_owned()
    };
    let tip = {
        let at = body.find("name=\"tip\" value=\"").expect("the tip field");
        body.get(at + "name=\"tip\" value=\"".len()..)
            .and_then(|rest| rest.split('"').next())
            .expect("a tip")
            .to_owned()
    };
    let made = post_form(
        &e.w,
        "/handbook/-/attachment-remove/tray.png",
        Some(who),
        &[("summary", ""), ("tip", &tip)],
    )
    .await;
    assert_eq!(made.status, StatusCode::SEE_OTHER, "{}", made.body());
    (
        summary,
        made.header("location").expect("an address").to_owned(),
    )
}

#[tokio::test]
async fn a_removal_of_a_hidden_file_is_drafted_and_shown_without_its_name_to_everyone_who_may_not_moderate()
 {
    let e = with_attachment().await;
    // Before the hide, the draft names the file for anyone, as it always did.
    let plain = get_as(
        &e.w,
        "/handbook/-/attachment-remove/tray.png",
        Some(&e.author),
    )
    .await;
    assert!(
        plain.body().contains("value=\"Remove the file tray.png\""),
        "{}",
        plain.body()
    );
    let hidden = hide_file(&e).await;
    assert_eq!(hidden.status, StatusCode::OK, "{}", hidden.body());
    // The contributor's draft says *a file that is hidden*; the moderator's names it.
    let (summary, at) = remove_as(&e, &e.author).await;
    assert_eq!(summary, "Remove a file that is hidden");
    for who in [None, Some(e.reader.clone()), Some(e.other.clone())] {
        // The page of the proposal: a file (hidden), no name, no link to the page about the file.
        let page = get_as(&e.w, &at, who.as_ref()).await;
        assert_eq!(page.status, StatusCode::OK, "{who:?}: {}", page.body());
        let body = page.body();
        assert!(
            body.contains("Removes a file (hidden) and its license information."),
            "{who:?}: {body}"
        );
        assert!(
            !body.contains(NAME),
            "{who:?}: the name is not on the proposal's page: {body}"
        );
        // The lists and the feeds carry the summary, which has no name.
        for uri in [
            "/handbook/-/proposals",
            "/handbook/-/proposals.atom",
            "/handbook/-/api/v1/proposals",
        ] {
            let list = get_as(&e.w, uri, who.as_ref()).await;
            assert_eq!(
                list.status,
                StatusCode::OK,
                "{who:?} {uri}: {}",
                list.body()
            );
            assert!(
                !list.body().contains(NAME),
                "{who:?} {uri}: {}",
                list.body()
            );
        }
    }
    // The moderate rung is told the name, on the page and in its own draft.
    let page = get_as(&e.w, &at, Some(&e.maintainer)).await;
    let body = page.body();
    assert!(
        body.contains("Removes the file tray.png and its license information.")
            && body.contains("href=\"/handbook/-/attachment/tray.png\""),
        "{body}"
    );
    let (summary, _) = remove_as(&e, &e.maintainer).await;
    assert_eq!(summary, "Remove the file tray.png");
}
