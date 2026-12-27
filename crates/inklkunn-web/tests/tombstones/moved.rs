//! An id from before a permanent removal rebuilt the history (RFC 013 D-8; handoff 013 RM-T5): every route that takes a block id
//! answers `308` to the same change's new address, the page reached says once that the address changed and when, the API's answer is a
//! `moved` problem with the new id, and an id no removal moved is still *not found*. The map is the store's; the memory store's double of
//! it is what these read, and the SQLite store's own is `inklkunn-store/tests/removal.rs`.

use axum::http::StatusCode;

use super::{change, env, read};

/// An id from before the history was rebuilt: in the form of a block id, in no history.
fn old(n: u64) -> String {
    format!("{:064x}", 0x01d0_0000 + n)
}

const MOVED: &str = "The address you used has changed";
const AT: i64 = 1_900_000_000;

async fn with_map() -> super::Env {
    let e = env().await;
    // The id of change 2 was `old(1)`; the id change 3 had before two removals was `old(2)`: the map names the new id in one step.
    e.w.store
        .record_moved_block(&e.w.wiki.id, &old(1), &change(2), AT);
    e.w.store
        .record_moved_block(&e.w.wiki.id, &old(2), &change(3), AT + 86_400);
    e
}

fn location(a: &crate::common::Answer) -> String {
    a.header("location").expect("a Location").to_owned()
}

#[tokio::test]
async fn an_old_id_on_each_route_that_takes_a_block_id_answers_308_to_the_new_address_and_the_page_says_so_once()
 {
    let e = with_map().await;
    // The change's page.
    let a = read(&e, &format!("/handbook/-/change/{}", old(1)), None).await;
    assert_eq!(a.status, StatusCode::PERMANENT_REDIRECT, "{}", a.body());
    let to = location(&a);
    assert!(
        to.starts_with(&format!("/handbook/-/change/{}", change(2))),
        "{to}"
    );
    let reached = read(&e, &to, None).await;
    assert_eq!(reached.status, StatusCode::OK, "{}", reached.body());
    assert_eq!(
        reached.body().matches(MOVED).count(),
        1,
        "{}",
        reached.body()
    );
    assert!(reached.body().contains("2030-03-17"), "{}", reached.body());
    // Once: the address without the mark says nothing of it.
    let plain = read(&e, &format!("/handbook/-/change/{}", change(2)), None).await;
    assert!(!plain.body().contains(MOVED));
    // An id from before two removals leads to the change in one step, with the removal's own date.
    let a = read(&e, &format!("/handbook/-/change/{}", old(2)), None).await;
    assert_eq!(a.status, StatusCode::PERMANENT_REDIRECT);
    let to = location(&a);
    assert!(
        to.starts_with(&format!("/handbook/-/change/{}", change(3))),
        "{to}"
    );
    assert_eq!(read(&e, &to, None).await.status, StatusCode::OK);
    // The permalink of a page at a change.
    let a = read(&e, &format!("/handbook/-/at/{}/Home", old(1)), None).await;
    assert_eq!(a.status, StatusCode::PERMANENT_REDIRECT, "{}", a.body());
    let to = location(&a);
    assert!(
        to.starts_with(&format!("/handbook/-/at/{}/Home", change(2))),
        "{to}"
    );
    let reached = read(&e, &to, None).await;
    assert_eq!(reached.status, StatusCode::OK, "{}", reached.body());
    assert_eq!(
        reached.body().matches(MOVED).count(),
        1,
        "{}",
        reached.body()
    );

    // The difference between two changes: either end, and both.
    for (from, to_id, expect_from, expect_to) in [
        (old(1), change(3), change(2), change(3)),
        (change(2), old(2), change(2), change(3)),
        (old(1), old(2), change(2), change(3)),
    ] {
        let a = read(&e, &format!("/handbook/-/diff/{from}/{to_id}/Home"), None).await;
        assert_eq!(a.status, StatusCode::PERMANENT_REDIRECT, "{}", a.body());
        let to = location(&a);
        assert!(
            to.starts_with(&format!("/handbook/-/diff/{expect_from}/{expect_to}/Home")),
            "{to}"
        );
        let reached = read(&e, &to, None).await;
        assert_eq!(reached.status, StatusCode::OK, "{}", reached.body());
        assert_eq!(
            reached.body().matches(MOVED).count(),
            1,
            "{}",
            reached.body()
        );
    }
}

#[tokio::test]
async fn an_id_no_removal_moved_is_still_not_found_and_a_forged_mark_makes_a_page_say_nothing() {
    let e = with_map().await;
    for uri in [
        format!("/handbook/-/change/{}", old(9)),
        format!("/handbook/-/at/{}/Home", old(9)),
        format!("/handbook/-/diff/{}/{}/Home", old(9), change(3)),
        format!("/handbook/-/api/v1/revisions/{}", old(9)),
    ] {
        let a = read(&e, &uri, None).await;
        assert_eq!(a.status, StatusCode::NOT_FOUND, "{uri}: {}", a.body());
        assert!(a.header("location").is_none(), "{uri}");
    }
    // A mark that names an id the store did not move to this change makes the page say nothing; one that names no id at all, nor.
    for uri in [
        format!("/handbook/-/change/{}?moved={}", change(2), old(2)),
        format!("/handbook/-/change/{}?moved={}", change(2), old(9)),
        format!("/handbook/-/change/{}?moved=not-an-id", change(2)),
    ] {
        let a = read(&e, &uri, None).await;
        assert_eq!(a.status, StatusCode::OK, "{uri}");
        assert!(!a.body().contains(MOVED), "{uri}");
    }
}

#[tokio::test]
async fn the_api_answers_an_old_id_with_a_moved_problem_that_names_the_new_id_and_locates_it() {
    let e = with_map().await;
    let a = read(
        &e,
        &format!("/handbook/-/api/v1/revisions/{}", old(1)),
        None,
    )
    .await;
    assert_eq!(a.status, StatusCode::PERMANENT_REDIRECT, "{}", a.body());
    assert!(
        a.header("content-type")
            .is_some_and(|t| t.starts_with("application/problem+json")),
        "{:?}",
        a.headers
    );
    let body: serde_json::Value = serde_json::from_slice(&a.bytes).expect("a problem");
    assert_eq!(
        body.get("type").cloned().unwrap_or_default(),
        "urn:inklkunn:problem:moved"
    );
    assert_eq!(body.get("status").cloned().unwrap_or_default(), 308);
    assert_eq!(body.get("id").cloned().unwrap_or_default(), change(2));
    assert_eq!(body.get("moved_at").cloned().unwrap_or_default(), AT);
    assert_eq!(
        location(&a),
        format!("/handbook/-/api/v1/revisions/{}", change(2))
    );
    // The title asked for stays in the address.
    let a = read(
        &e,
        &format!("/handbook/-/api/v1/revisions/{}?title=Home", old(2)),
        None,
    )
    .await;
    assert_eq!(a.status, StatusCode::PERMANENT_REDIRECT);
    assert_eq!(
        location(&a),
        format!("/handbook/-/api/v1/revisions/{}?title=Home", change(3))
    );
    assert_eq!(read(&e, &location(&a), None).await.status, StatusCode::OK);
    // A diff: either end.
    let a = read(
        &e,
        &format!(
            "/handbook/-/api/v1/diff?path=Home&from={}&to={}",
            old(1),
            change(3)
        ),
        None,
    )
    .await;
    assert_eq!(a.status, StatusCode::PERMANENT_REDIRECT, "{}", a.body());
    let to = location(&a);
    assert!(to.contains(&format!("from={}", change(2))), "{to}");
    assert!(to.contains(&format!("to={}", change(3))), "{to}");
    assert_eq!(read(&e, &to, None).await.status, StatusCode::OK);
}

/// **RM-M13: the end of a diff that did not move goes into `Location` only as an id.** A text that is not an id is answered as a change that
/// is not there, not copied into an address.
#[tokio::test]
async fn the_unmoved_end_of_a_diff_is_an_id_or_the_answer_is_not_found() {
    let e = with_map().await;
    for bad in ["../../x", "not-an-id", "%0d%0aSet-Cookie:x", "abc"] {
        let a = read(&e, &format!("/handbook/-/diff/{}/{bad}/Home", old(1)), None).await;
        assert_eq!(a.status, StatusCode::NOT_FOUND, "{bad}: {}", a.body());
        assert!(a.header("location").is_none(), "{bad}: {:?}", a.headers);
        let a = read(
            &e,
            &format!("/handbook/-/api/v1/diff?path=Home&from={}&to={bad}", old(1)),
            None,
        )
        .await;
        // The API refuses a parameter that is no id before it looks (400), or finds no such change (404): never an address.
        assert!(
            a.status == StatusCode::BAD_REQUEST || a.status == StatusCode::NOT_FOUND,
            "{bad}: {}",
            a.body()
        );
        assert!(a.header("location").is_none(), "{bad}: {:?}", a.headers);
    }
}
