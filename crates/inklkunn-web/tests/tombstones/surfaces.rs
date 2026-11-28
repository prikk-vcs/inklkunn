//! One test for each surface of the table (`inklkunn_core::tombstone::surfaces::SURFACES`; the gate checks the names): the
//! hidden parts are hidden from the HTML route and the API member, **for every viewer including the `moderate` rung**, in
//! every byte of the answer and its headers, and the tombstone stands in their place.

use axum::http::StatusCode;
use inklkunn_store::AccountId;

use super::{
    Env, HIDING, borrowed, change, comment_item, env, hide, nothing_hidden_in, page_item,
    proposal_item, read,
};
use crate::common::{self, post_form};

const ALL: &[&str] = &["part_content", "part_summary", "part_author"];

/// Every viewer: signed out, an observer, the author, the moderator.
fn viewers(e: &Env) -> Vec<Option<AccountId>> {
    vec![
        None,
        Some(e.reader.clone()),
        Some(e.author.clone()),
        Some(e.maintainer.clone()),
    ]
}

/// Ask `uri` as every viewer: it answers, says nothing hidden, and (`tombstone`) says why in its place.
async fn shows_the_tombstone(e: &Env, uri: &str, tombstone: &str) {
    for who in viewers(e) {
        let a = read(e, uri, who.as_ref()).await;
        assert_eq!(a.status, StatusCode::OK, "{uri} as {who:?}: {}", a.body());
        nothing_hidden_in(&a, uri);
        let body = a.body();
        assert!(
            body.contains(tombstone),
            "{uri} as {who:?} does not say `{tombstone}`: {body}"
        );
    }
}

async fn hide_change_two(e: &Env) {
    let item = page_item(2);
    let a = hide(e, &borrowed(&item), ALL, "").await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
}

#[tokio::test]
async fn surface_history_row() {
    let e = env().await;
    hide_change_two(&e).await;
    shows_the_tombstone(&e, "/handbook/-/history/Home", HIDING).await;
    shows_the_tombstone(&e, "/handbook/-/api/v1/history/Home", "\"tombstones\"").await;
}

#[tokio::test]
async fn surface_change_view() {
    let e = env().await;
    hide_change_two(&e).await;
    let b = change(2);
    shows_the_tombstone(&e, &format!("/handbook/-/change/{b}"), HIDING).await;
    shows_the_tombstone(
        &e,
        &format!("/handbook/-/api/v1/revisions/{b}"),
        "\"tombstones\"",
    )
    .await;
    // The page as of the change, given as a member of the change.
    shows_the_tombstone(
        &e,
        &format!("/handbook/-/api/v1/revisions/{b}?title=Home"),
        "\"hidden\"",
    )
    .await;
}

#[tokio::test]
async fn surface_diff() {
    let e = env().await;
    hide_change_two(&e).await;
    let (a, b) = (change(2), change(3));
    shows_the_tombstone(&e, &format!("/handbook/-/diff/{a}/{b}/Home"), HIDING).await;
    shows_the_tombstone(
        &e,
        &format!("/handbook/-/api/v1/diff?from={a}&to={b}&path=Home"),
        "\"hidden\"",
    )
    .await;
}

#[tokio::test]
async fn surface_page_as_of() {
    let e = env().await;
    // Before: the permalink shows the text it had.
    let before = read(&e, &format!("/handbook/-/at/{}/Home", change(2)), None).await;
    assert!(before.body().contains("ZEBRATEXT"), "{}", before.body());
    hide_change_two(&e).await;
    shows_the_tombstone(&e, &format!("/handbook/-/at/{}/Home", change(2)), HIDING).await;
}

#[tokio::test]
async fn surface_why_is_this_here() {
    let e = env().await;
    hide_change_two(&e).await;
    // *Why is this here?* and the API's provenance never quote what is hidden, whatever they can say of the page.
    for uri in ["/handbook/-/why/Home", "/handbook/-/api/v1/provenance/Home"] {
        for who in viewers(&e) {
            let a = read(&e, uri, who.as_ref()).await;
            nothing_hidden_in(&a, uri);
        }
    }
}

#[tokio::test]
async fn surface_compare_views() {
    let e = env().await;
    // A view whose tip is change 2: the text of change 2 is a tip's, so it cannot be hidden, in any view.
    e.w.fake.add_view_at("alt", 2);
    let item = page_item(2);
    let refused = hide(&e, &borrowed(&item), &["part_content"], "").await;
    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body());
    assert!(
        refused.body().contains("current text"),
        "{}",
        refused.body()
    );
    // Its summary and author can be hidden, and the comparison names neither.
    let a = hide(&e, &borrowed(&item), &["part_summary", "part_author"], "").await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    for uri in [
        "/handbook/-/views/compare?a=main&b=alt",
        "/handbook/-/api/v1/views/compare?b=alt",
    ] {
        for who in viewers(&e) {
            let a = read(&e, uri, who.as_ref()).await;
            let all = format!("{:?}{}", a.headers, a.body());
            for word in ["ZEBRASUMMARY", "ZEBRA\"", "Zed"] {
                assert!(!all.contains(word), "{uri}: `{word}` is in the comparison");
            }
        }
    }
}

#[tokio::test]
async fn surface_recent_changes() {
    let e = env().await;
    hide_change_two(&e).await;
    shows_the_tombstone(&e, "/handbook/-/changes", HIDING).await;
    shows_the_tombstone(&e, "/handbook/-/changes.atom", HIDING).await;
    shows_the_tombstone(&e, "/handbook/-/api/v1/changes", "\"tombstones\"").await;
}

#[tokio::test]
async fn surface_proposal_page() {
    let e = env().await;
    // The accepted proposal's revision and the page's change are one content: one act hides both.
    let item = proposal_item(&e.accepted, 1);
    let a = hide(&e, &borrowed(&item), ALL, "").await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    let id = &e.accepted;
    shows_the_tombstone(&e, &format!("/handbook/-/proposals/{id}"), HIDING).await;
    shows_the_tombstone(
        &e,
        &format!("/handbook/-/api/v1/proposals/{id}"),
        "\"tombstones\"",
    )
    .await;
    // The same act hid the page's own change, in the history.
    shows_the_tombstone(&e, "/handbook/-/history/Home", HIDING).await;
    shows_the_tombstone(&e, &format!("/handbook/-/at/{}/Home", change(2)), HIDING).await;
}

#[tokio::test]
async fn surface_proposal_comments() {
    let e = env().await;
    // The API's list of the proposal's comments gives the comment's body before it is hidden.
    let api = format!("/handbook/-/api/v1/proposals/{}/comments", e.open);
    let before = read(&e, &api, None).await;
    assert_eq!(before.status, StatusCode::OK, "{}", before.body());
    assert!(before.body().contains("ZEBRACOMMENT"), "{}", before.body());
    let item = comment_item(&e.open, &e.comment);
    let a = hide(&e, &borrowed(&item), &["part_content", "part_author"], "").await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    shows_the_tombstone(&e, &format!("/handbook/-/proposals/{}", e.open), HIDING).await;
    // The author's name is not in the thread of the proposal, though the proposal itself still names them.
    let body = read(&e, &format!("/handbook/-/proposals/{}", e.open), None)
        .await
        .body();
    assert!(body.contains("This comment is hidden."), "{body}");
    // The API's list is the same thread: the comment is its tombstone, with no body, for every reader and the moderator too.
    shows_the_tombstone(&e, &api, "\"tombstones\"").await;
    for who in viewers(&e) {
        let a = read(&e, &api, who.as_ref()).await;
        let list = serde_json::from_str::<serde_json::Value>(&a.body()).unwrap();
        let hidden = list
            .pointer("/items")
            .and_then(serde_json::Value::as_array)
            .and_then(|items| {
                items
                    .iter()
                    .find(|i| i.pointer("/id").and_then(|v| v.as_str()) == Some(e.comment.as_str()))
            })
            .unwrap_or_else(|| panic!("{who:?}: the comment is not listed: {}", a.body()));
        assert_eq!(
            hidden.pointer("/body"),
            Some(&serde_json::json!("")),
            "{who:?}"
        );
        assert_eq!(
            hidden.pointer("/hidden"),
            Some(&serde_json::json!(["content", "author"])),
            "{who:?}"
        );
        assert_eq!(
            hidden.pointer("/tombstone/category"),
            Some(&serde_json::json!("personal-data")),
            "{who:?}"
        );
    }
}

#[tokio::test]
async fn surface_proposal_list() {
    let e = env().await;
    // Before the hide, the API's list and the feed carry the summary: what the test then finds gone was there.
    let before = read(&e, "/handbook/-/api/v1/proposals", None).await.body();
    assert!(before.contains("ZEBRASUMMARY"), "{before}");
    let before = read(&e, "/handbook/-/proposals.atom", None).await.body();
    assert!(before.contains("ZEBRASUMMARY"), "{before}");
    let item = proposal_item(&e.accepted, 1);
    let a = hide(&e, &borrowed(&item), &["part_summary", "part_author"], "").await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    // The discussion of the page carries the comments of the proposals that touch it: the hidden one is hidden there too.
    let item = comment_item(&e.open, &e.comment);
    let a = hide(&e, &borrowed(&item), &["part_content", "part_author"], "").await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    for uri in ["/handbook/-/proposals", "/handbook/-/discussion/Home"] {
        for who in viewers(&e) {
            let a = read(&e, uri, who.as_ref()).await;
            assert_eq!(a.status, StatusCode::OK, "{uri}");
            nothing_hidden_in(&a, uri);
        }
    }
    let list = read(&e, "/handbook/-/proposals", None).await.body();
    assert!(list.contains("(summary hidden)"), "{list}");
    assert!(list.contains("(hidden)"), "{list}");
    // The same list asked of the API, and the feed of what was opened and decided (RFC 007 D-9): the summary is an empty one with
    // its tombstone (the feed says the words of the page), and no author is named, for every reader and the moderator too.
    for who in viewers(&e) {
        let a = read(&e, "/handbook/-/api/v1/proposals", who.as_ref()).await;
        assert_eq!(a.status, StatusCode::OK, "{who:?}: {}", a.body());
        nothing_hidden_in(&a, "the API's list");
        let list = serde_json::from_str::<serde_json::Value>(&a.body()).unwrap();
        let hidden = list
            .pointer("/items")
            .and_then(serde_json::Value::as_array)
            .and_then(|items| {
                items.iter().find(|i| {
                    i.pointer("/id").and_then(|v| v.as_str())
                        == Some(e.accepted.to_string().as_str())
                })
            })
            .unwrap_or_else(|| panic!("{who:?}: the proposal is not listed: {}", a.body()));
        assert_eq!(
            hidden.pointer("/summary"),
            Some(&serde_json::json!("")),
            "{who:?}"
        );
        assert_eq!(
            hidden.pointer("/sources"),
            Some(&serde_json::json!([])),
            "{who:?}"
        );
        assert_eq!(
            hidden.pointer("/hidden"),
            Some(&serde_json::json!(["summary", "author"])),
            "{who:?}"
        );
        let feed = read(&e, "/handbook/-/proposals.atom", who.as_ref()).await;
        assert_eq!(feed.status, StatusCode::OK, "{who:?}: {}", feed.body());
        nothing_hidden_in(&feed, "the feed");
        assert!(
            feed.body().contains("(summary hidden)"),
            "{who:?}: {}",
            feed.body()
        );
        assert!(
            feed.body().contains("Proposed by (hidden)"),
            "{who:?}: {}",
            feed.body()
        );
    }
}

#[tokio::test]
async fn surface_inbox() {
    let e = env().await;
    // The maintainer answers the author's open proposal: the author is told, naming the proposal by its summary.
    let said = common_comment(&e).await;
    assert_eq!(said, StatusCode::SEE_OTHER);
    let before = read(&e, "/-/inbox", Some(&e.other)).await.body();
    assert!(before.contains("An open proposal"), "{before}");
    let item = proposal_item(&e.open, 1);
    let a = hide(&e, &borrowed(&item), &["part_summary"], "").await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    let after = read(&e, "/-/inbox", Some(&e.other)).await;
    assert_eq!(after.status, StatusCode::OK);
    assert!(
        !after.body().contains("An open proposal"),
        "{}",
        after.body()
    );
    assert!(
        after.body().contains("(summary hidden)"),
        "{}",
        after.body()
    );
}

async fn common_comment(e: &Env) -> StatusCode {
    crate::common::post_form(
        &e.w,
        &format!("/handbook/-/proposals/{}/comment", e.open),
        Some(&e.maintainer),
        &[("body", "Thanks, looking.")],
    )
    .await
    .status
}

#[tokio::test]
async fn surface_claim_thread() {
    use common_claim::*;
    let c = claim_cast();
    let id = say(&c, "ZEBRACLAIM said in the thread").await;
    let uri = format!("/handbook/-/claim/{}", common::claim_id(1));
    let before = get_as(&c.w, &uri, None).await.body();
    assert!(before.contains("ZEBRACLAIM"), "{before}");
    let a = post_form(
        &c.w,
        "/handbook/-/moderate",
        Some(&c.maintainer),
        &[
            ("kind", "claim-comment"),
            ("claim", &common::claim_id(1).to_string()),
            ("comment", &id),
            ("part_content", "1"),
            ("part_author", "1"),
            ("category", "spam"),
            ("note", ""),
        ],
    )
    .await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    for who in [None, Some(&c.maintainer), Some(&c.questioner)] {
        let a = get_as(&c.w, &uri, who).await;
        assert_eq!(a.status, StatusCode::OK);
        let all = format!("{:?}{}", a.headers, a.body());
        assert!(!all.contains("ZEBRACLAIM"), "{all}");
        assert!(!all.contains("Zed Zebra"), "{all}");
        assert!(a.body().contains("This comment is hidden."), "{}", a.body());
        assert!(a.body().contains(HIDING), "{}", a.body());
    }
}

mod common_claim {
    pub(super) use crate::common::get_as;
    use crate::common::{
        self, Answer, World, add_person, claim, home_with, person, post_form, put, with_accounts,
    };
    use inklkunn_core::knowledge::Standing;
    use inklkunn_store::{AccountId, Role};

    const SAID: &str = "The bridge opened in 1950.";

    pub(super) struct Cast {
        pub(super) w: World,
        pub(super) questioner: AccountId,
        pub(super) maintainer: AccountId,
    }

    pub(super) fn claim_cast() -> Cast {
        let w = World::new(
            "handbook",
            "The Handbook",
            &[("pages/Home.md", &home_with(SAID))],
        );
        put(
            &w,
            &home_with(SAID),
            &[claim(1, Standing::Contested, None, SAID)],
            &[],
        );
        let w = with_accounts(w);
        let c = Cast {
            questioner: person(1),
            maintainer: person(4),
            w,
        };
        add_person(&c.w, &c.questioner, "Zed Zebra", Some(Role::Questioner));
        add_person(&c.w, &c.maintainer, "Mika Ito", Some(Role::Maintainer));
        c
    }

    /// The questioner writes a comment in the thread of claim 1; its id.
    pub(super) async fn say(c: &Cast, text: &str) -> String {
        let a: Answer = post_form(
            &c.w,
            &format!("/handbook/-/claim/{}/discuss", common::claim_id(1)),
            Some(&c.questioner),
            &[("body", text)],
        )
        .await;
        assert_eq!(a.status, axum::http::StatusCode::SEE_OTHER, "{}", a.body());
        use inklkunn_store::ClaimThreadStore;
        c.w.store
            .claim_comments(&c.w.wiki.id, &common::claim_id(1).to_string(), None, 10)
            .unwrap()
            .rows
            .first()
            .expect("a comment")
            .comment
            .id
            .to_string()
    }
}

#[tokio::test]
async fn surface_removed_page() {
    super::removed::surface_removed_page().await;
}

#[tokio::test]
async fn surface_restore_offer() {
    super::removed::surface_restore_offer().await;
}

#[tokio::test]
async fn surface_rules_history() {
    let e = env().await;
    // A change of the rules, made by the accepted proposal: the page of the rules names the proposal by its summary.
    e.w.fake
        .set_files(&[("governance/policy.yaml", "entry: observer\n")]);
    e.w.fake
        .say(4, &super::message(&e.accepted, &e.author, &e.maintainer));
    e.w.fake.touches(&change(4), &["governance/policy.yaml"]);
    let before = read(&e, "/handbook/-/policy", None).await;
    assert_eq!(before.status, StatusCode::OK, "{}", before.body());
    assert!(before.body().contains(super::SUMMARY), "{}", before.body());
    // Hide the proposal's summary and author: the page says the summary is hidden, to every viewer, the moderator included.
    let item = proposal_item(&e.accepted, 1);
    let a = hide(&e, &borrowed(&item), &["part_summary", "part_author"], "").await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    for who in viewers(&e) {
        let a = read(&e, "/handbook/-/policy", who.as_ref()).await;
        assert_eq!(a.status, StatusCode::OK, "{who:?}: {}", a.body());
        nothing_hidden_in(&a, "/handbook/-/policy");
        assert!(
            a.body().contains("(summary hidden)"),
            "{who:?}: {}",
            a.body()
        );
    }
}

// ------------------------------------------------------------------------------------ a file and the page about it (RFC 011)

/// The wiki with an attachment and its sidecar written as change 4, whose bytes and licence say `ZEBRA` so that a leak is found in every
/// byte of an answer.
pub(crate) async fn with_attachment() -> Env {
    let e = env().await;
    e.w.fake
        .set_bytes("attachments/tray.png", b"\x89PNG\r\n\x1a\nZEBRA-picture");
    e.w.fake.set_bytes(
        "attachments/tray.png.meta.yaml",
        b"license: ZEBRA-licence\nattribution: Zed ZEBRA\n",
    );
    e.w.fake.show(
        4,
        common::shown(vec![
            common::op("create-file", &["attachments/tray.png"]),
            common::op("create-file", &["attachments/tray.png.meta.yaml"]),
        ]),
    );
    e
}

/// The moderator hid the content of change `n`, as the store holds it: a hide of the change as a whole (every file it wrote), which the
/// form for a change refuses while a tip holds its text, and so is written as the record.
pub(crate) fn hide_recorded(e: &Env, n: u64) {
    use inklkunn_store::{
        Actor, GovernanceStore, HiddenItem, HiddenItemKind, HiddenParts, ReasonCategory, Role,
        TombstoneAct, TombstoneActId, TombstoneEvent, TombstoneEventId,
    };
    e.w.store
        .record_tombstone_event(&TombstoneEvent {
            id: TombstoneEventId::new(),
            act_id: TombstoneActId::new(),
            wiki: e.w.wiki.id.clone(),
            at: common::NOW,
            act: TombstoneAct::Hide,
            item: HiddenItem {
                kind: HiddenItemKind::PageRevision,
                id: common::block_id(n),
                reference: None,
            },
            parts: HiddenParts {
                content: true,
                summary: false,
                author: false,
            },
            category: Some(ReasonCategory::PersonalData),
            note: None,
            affected: None,
            by: Actor {
                account: e.maintainer.clone(),
                rung: Role::Maintainer,
            },
            policy_block: None,
            of_event: None,
            appeal: None,
            declined_transition: None,
        })
        .expect("a hide");
}

/// Hide the one file `tray.png` as the maintainer, through the form: the act's answer.
pub(crate) async fn hide_file(e: &Env) -> common::Answer {
    post_form(
        &e.w,
        "/handbook/-/attachment-hide/tray.png",
        Some(&e.maintainer),
        &[("category", "personal-data"), ("note", "")],
    )
    .await
}

/// Ask the file on the content origin as `who`.
pub(crate) async fn file_as(e: &Env, who: Option<&AccountId>) -> common::Answer {
    let id = who.map(ToString::to_string);
    let mut extra = Vec::new();
    if let Some(id) = &id {
        extra.push(("x-test-account", id.as_str()));
    }
    common::request(
        &e.w,
        common::CONTENT,
        "GET",
        "/handbook/-/file/tray.png",
        &extra,
    )
    .await
}

/// **The file and the page about it** (RFC 011 D-5, D-6; INV-13): while the file is shown, the file route serves it and the page says its
/// licence as text; hidden **by the form that hides one file**, the file is `410` with its sentence and none of its bytes, and the page about
/// it is its tombstone with no size, no preview and nothing of its sidecar, for every viewer including the `moderate` rung, in every byte of
/// the answers and their headers; and the unhide brings both back.
#[tokio::test]
async fn surface_attachment() {
    let e = with_attachment().await;
    for who in viewers(&e) {
        let a = file_as(&e, who.as_ref()).await;
        assert_eq!(a.status, StatusCode::OK, "{who:?}");
        assert!(
            a.bytes.ends_with(b"ZEBRA-picture"),
            "the file is served before it is hidden"
        );
        let page = read(&e, "/handbook/-/attachment/tray.png", who.as_ref()).await;
        assert_eq!(page.status, StatusCode::OK, "{who:?}: {}", page.body());
        assert!(
            page.body().contains("License: ZEBRA-licence")
                && page.body().contains("Attribution: Zed ZEBRA"),
            "{who:?}: {}",
            page.body()
        );
    }
    let hidden = hide_file(&e).await;
    assert_eq!(hidden.status, StatusCode::OK, "{}", hidden.body());
    for who in viewers(&e) {
        let a = file_as(&e, who.as_ref()).await;
        assert_eq!(a.status, StatusCode::GONE, "{who:?}: {}", a.body());
        nothing_hidden_in(&a, "the file");
        assert_eq!(a.body(), "This file is hidden by moderation.");
        let page = read(&e, "/handbook/-/attachment/tray.png", who.as_ref()).await;
        assert_eq!(page.status, StatusCode::OK, "{who:?}: {}", page.body());
        nothing_hidden_in(&page, "the page about the file");
        let body = page.body();
        assert!(
            body.contains("This file is hidden by moderation.") && body.contains("Reason"),
            "{who:?} does not see why: {body}"
        );
        assert!(
            !body.contains("attachment-preview")
                && !body.contains("Size:")
                && !body.contains("License:"),
            "{who:?}: nothing of the file or its sidecar is on its page: {body}"
        );
    }
    // The sidecar was hidden in the same act: it is no file to ask for, and its text is on no surface.
    let log = read(&e, "/handbook/-/moderation", Some(&e.maintainer)).await;
    assert!(
        log.body().contains("The file tray.png"),
        "the log says the file, never the record's kind: {}",
        log.body()
    );
    assert!(
        !log.body().contains("A change in the history"),
        "{}",
        log.body()
    );
}

/// The file route, **through the one reader and the old change-wide hide of a change that wrote files**: the same `410` and nothing of it
/// (the hide of a change as a whole names each file it wrote).
#[tokio::test]
async fn attachment_file_hidden_with_its_change_is_gone_with_none_of_its_bytes() {
    let e = with_attachment().await;
    hide_recorded(&e, 4);
    for who in viewers(&e) {
        let a = file_as(&e, who.as_ref()).await;
        assert_eq!(a.status, StatusCode::GONE, "{who:?}: {}", a.body());
        nothing_hidden_in(&a, "the file");
        assert_eq!(a.body(), "This file is hidden by moderation.");
    }
}
