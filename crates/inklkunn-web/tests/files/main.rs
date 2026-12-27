//! Attachments on the content origin and the images of a page (RFC 011 D-1 – D-3, handoff A-T1, A-T2; acceptance criteria 1, 2, 4, 9,
//! 10 and, for the page, 7): the file route through the real router on both origins, what a file is served as, the one not-found, the
//! `410`, `503`, `304` and `413`, a hostile name, the policy and the resource policy both ways, the file route's share of the admission
//! budget, and a page's image as the tip holds it (shown, hidden, not checked yet, absent) and as an older version had it. The
//! repository is an in-memory double, so these run in both test runs.
#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "../common/mod.rs"]
mod common;

use std::time::Duration;

use axum::http::StatusCode;
use common::{
    APP, Answer, CONTENT, World, block_id, op, page, request, shown, with_file_limits,
    with_file_share,
};
use inklkunn_store::{
    Actor, DisplayName, HiddenItem, HiddenItemKind, HiddenParts, ReasonCategory, Role,
    TombstoneAct, TombstoneActId, TombstoneEvent, TombstoneEventId, Visibility,
};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01";
const HTML: &str = "<!doctype html><script>alert(document.cookie)</script>";
const SVG: &str =
    "<svg xmlns=\"http://www.w3.org/2000/svg\" onload=\"alert(1)\"><script>alert(2)</script></svg>";

fn home() -> String {
    page(
        &["title: Home"],
        "A ![[tray.png]] and a ![the tray](../attachments/tray.png) and ![[nothing.png]].\n",
    )
}

/// Block 1 is the files below (text ones; `tray.png` is block 2).
fn files() -> Vec<(String, String)> {
    vec![
        ("pages/Home.md".to_owned(), home()),
        ("attachments/fake.png".to_owned(), HTML.to_owned()),
        ("attachments/diagram.svg".to_owned(), SVG.to_owned()),
        (
            "attachments/notes.txt".to_owned(),
            "Sow peas first.\n".to_owned(),
        ),
        ("attachments/plan.pdf".to_owned(), "%PDF-1.4".to_owned()),
        ("attachments/we\"ird; name.zip".to_owned(), "PK".to_owned()),
        (
            "attachments/tray.png.meta.yaml".to_owned(),
            "license: CC0-1.0\n".to_owned(),
        ),
        ("attachments/sub/deep.txt".to_owned(), "deep".to_owned()),
    ]
}

fn world(visibility: Visibility, slug: &str) -> World {
    let owned = files();
    let borrowed: Vec<(&str, &str)> = owned
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let w = World::with_visibility(slug, "The Handbook", visibility, &borrowed);
    w.fake.set_bytes("attachments/tray.png", PNG);
    // Who wrote what, for the index the reader keeps while anything is hidden.
    let first: Vec<&str> = owned.iter().map(|(p, _)| p.as_str()).collect();
    w.fake.show(
        1,
        shown(first.iter().map(|p| op("create-file", &[p])).collect()),
    );
    w.fake
        .show(2, shown(vec![op("create-file", &["attachments/tray.png"])]));
    w
}

fn handbook() -> World {
    world(Visibility::Public, "handbook")
}

async fn file(w: &World, rel: &str) -> Answer {
    request(w, CONTENT, "GET", &format!("/handbook/-/file/{rel}"), &[]).await
}

fn content_moderator() -> Actor {
    Actor {
        account: inklkunn_store::AccountId::parse("019a0000-0000-7000-8000-000000000001").unwrap(),
        rung: Role::Admin,
    }
}

/// The moderator hid the content of the change numbered `n` (its files, wherever the tip has them).
fn hide(w: &World, n: u64) -> TombstoneEventId {
    use inklkunn_store::{Account, AccountStore, GovernanceStore};
    let by = content_moderator();
    let _ = w.store.add_account(&Account {
        id: by.account.clone(),
        display_name: DisplayName::new("A moderator").unwrap().into(),
        local: None,
        created_at: 0,
        disabled: false,
    });
    let id = TombstoneEventId::new();
    w.store
        .record_tombstone_event(&TombstoneEvent {
            id: id.clone(),
            act_id: TombstoneActId::new(),
            wiki: w.wiki.id.clone(),
            at: common::NOW,
            act: TombstoneAct::Hide,
            item: HiddenItem {
                kind: HiddenItemKind::PageRevision,
                id: block_id(n),
                reference: None,
            },
            parts: HiddenParts {
                content: true,
                summary: false,
                author: false,
            },
            category: Some(ReasonCategory::Copyright),
            note: None,
            affected: None,
            by,
            policy_block: None,
            of_event: None,
            appeal: None,
            declined_transition: None,
        })
        .unwrap();
    id
}

/// The moderator restored what the hide `hidden` hid of the change numbered `n`.
fn unhide(w: &World, hidden: TombstoneEventId, n: u64) {
    use inklkunn_store::GovernanceStore as _;
    w.store
        .record_tombstone_event(&TombstoneEvent {
            id: TombstoneEventId::new(),
            act_id: TombstoneActId::new(),
            wiki: w.wiki.id.clone(),
            at: common::NOW + 1,
            act: TombstoneAct::Unhide,
            item: HiddenItem {
                kind: HiddenItemKind::PageRevision,
                id: block_id(n),
                reference: None,
            },
            parts: HiddenParts {
                content: true,
                summary: false,
                author: false,
            },
            category: None,
            note: None,
            affected: None,
            by: content_moderator(),
            policy_block: None,
            of_event: Some(hidden),
            appeal: None,
            declined_transition: None,
        })
        .unwrap();
}

// ------------------------------------------------------------------------------------ the route, on both origins

#[tokio::test]
async fn a_file_is_served_on_the_content_origin_and_the_application_origin_serves_no_file_bytes() {
    let w = handbook();
    let a = file(&w, "tray.png").await;
    assert_eq!(a.status, StatusCode::OK);
    assert_eq!(a.bytes, PNG);
    assert_eq!(a.header("content-type"), Some("image/png"));
    // The application origin refuses it, as it refuses raw source: the generic not-found page, and none of the bytes.
    for uri in [
        "/handbook/-/file/tray.png",
        "/handbook/-/file/notes.txt",
        "/handbook/-/file/sub/deep.txt",
        "/nothing/-/file/tray.png",
    ] {
        let a = request(&w, APP, "GET", uri, &[]).await;
        assert_eq!(a.status, StatusCode::NOT_FOUND, "{uri}");
        assert!(
            a.body().contains("<h1>Not found</h1>"),
            "{uri}: {}",
            a.body()
        );
        assert!(!a.body().contains("Sow peas") && a.bytes != PNG, "{uri}");
    }
    // And the content origin answers nothing of the application's, as before.
    let a = request(&w, CONTENT, "GET", "/handbook/Home", &[]).await;
    assert_eq!(a.status, StatusCode::NOT_FOUND);
    // A path with a directory.
    let a = file(&w, "sub/deep.txt").await;
    assert_eq!((a.status, a.body().as_str()), (StatusCode::OK, "deep"));
    // HEAD answers the headers and no body.
    let head = request(&w, CONTENT, "HEAD", "/handbook/-/file/tray.png", &[]).await;
    assert_eq!(head.status, StatusCode::OK);
    assert!(head.bytes.is_empty());
    assert_eq!(head.header("content-type"), Some("image/png"));
}

// ------------------------------------------------------------------------------------ what a file is served as (criterion 2)

#[tokio::test]
async fn each_type_is_served_as_it_is_and_every_answer_is_inert() {
    let w = handbook();
    // A real PNG whose name says so: inline.
    let png = file(&w, "tray.png").await;
    assert_eq!(png.header("content-type"), Some("image/png"));
    assert!(png.header("content-disposition").is_none());
    // A `.png` whose bytes are HTML: a download, never HTML.
    let fake = file(&w, "fake.png").await;
    assert_eq!(fake.status, StatusCode::OK);
    assert_eq!(
        fake.header("content-type"),
        Some("application/octet-stream")
    );
    assert!(
        fake.header("content-disposition")
            .is_some_and(|d| d.starts_with("attachment; filename=\"fake.png\"")),
        "{:?}",
        fake.header("content-disposition")
    );
    // An SVG with a script: inline as an image, inert: the content policy sandboxes it and nothing sniffs it.
    let svg = file(&w, "diagram.svg").await;
    assert_eq!(svg.header("content-type"), Some("image/svg+xml"));
    let csp = svg.header("content-security-policy").unwrap();
    assert!(
        csp.contains("sandbox") && csp.contains("default-src 'none'"),
        "{csp}"
    );
    assert_eq!(svg.header("x-content-type-options"), Some("nosniff"));
    // A PDF and a text file are downloads.
    for name in ["plan.pdf", "notes.txt"] {
        let a = file(&w, name).await;
        assert_eq!(
            a.header("content-type"),
            Some("application/octet-stream"),
            "{name}"
        );
        assert!(
            a.header("content-disposition")
                .is_some_and(|d| d.starts_with("attachment;")),
            "{name}"
        );
    }
    // Every answer: the same inert headers, no referrer, validators, and that a browser asks again.
    for a in [&png, &fake, &svg, &file(&w, "notes.txt").await] {
        assert_eq!(a.header("x-content-type-options"), Some("nosniff"));
        assert_eq!(a.header("referrer-policy"), Some("no-referrer"));
        assert_eq!(a.header("cache-control"), Some("private, no-cache"));
        assert!(
            a.header("etag")
                .is_some_and(|e| e.starts_with('"') && e.ends_with('"'))
        );
        assert!(
            a.header("last-modified")
                .is_some_and(|d| d.ends_with(" GMT"))
        );
        assert!(
            a.header("content-security-policy")
                .is_some_and(|c| c.contains("sandbox") && c.contains("default-src 'none'")),
        );
    }
}

#[tokio::test]
async fn a_downloads_name_reaches_the_header_encoded_never_raw() {
    let w = handbook();
    let a = file(&w, "we%22ird%3B%20name.zip").await;
    assert_eq!(a.status, StatusCode::OK);
    assert_eq!(
        a.header("content-disposition"),
        Some("attachment; filename=\"we_ird; name.zip\"; filename*=UTF-8''we%22ird%3B%20name.zip")
    );
}

// ------------------------------------------------------------------------------------ access: one not-found (criterion 3's neutral part)

#[tokio::test]
async fn an_absent_wiki_an_unreadable_one_a_missing_path_and_a_sidecar_answer_alike() {
    let public = handbook();
    let vault = world(Visibility::Restricted, "vault");
    // The same site serves both wikis: the vault is another record in the same store as `handbook` would be, so build one world and
    // ask it for names it has and names it has not.
    let cases: Vec<(&World, &str)> = vec![
        (&vault, "/vault/-/file/tray.png"), // a wiki the reader may not read
        (&public, "/nowhere/-/file/tray.png"), // a wiki that is not there
        (&public, "/handbook/-/file/missing.png"), // a path with no file
        (&public, "/handbook/-/file/tray.png.meta.yaml"), // a sidecar
        (&public, "/handbook/-/file/%2E%2E/pages/Home.md"), // a path that leaves the folder
        (&public, "/handbook/-/file/sub/"), // a folder
        (&public, "/handbook/-/file/a//b.png"), // an empty component
        (&public, "/handbook/-/file/%FF.png"), // not text
    ];
    let mut answers = Vec::new();
    for (w, uri) in &cases {
        let a = request(w, CONTENT, "GET", uri, &[]).await;
        answers.push((uri, a));
    }
    let (first_uri, first) = answers.first().unwrap();
    assert_eq!(first.status, StatusCode::NOT_FOUND, "{first_uri}");
    for (uri, a) in &answers {
        assert_eq!(a.status, first.status, "{uri}");
        assert_eq!(a.bytes, first.bytes, "{uri}: byte for byte");
        for name in [
            "content-type",
            "content-security-policy",
            "cache-control",
            "referrer-policy",
        ] {
            assert_eq!(a.header(name), first.header(name), "{uri} {name}");
        }
    }
    // And it is the answer for raw source, so the route says nothing the other did not.
    let raw = request(&public, CONTENT, "GET", "/nowhere/-/raw/Home", &[]).await;
    assert_eq!(raw.bytes, first.bytes);
}

// ------------------------------------------------------------------------------------ the one reader (criterion 4)

#[tokio::test]
async fn a_hidden_file_is_gone_and_only_that_file_and_an_unhide_serves_it_again() {
    let w = handbook();
    let before = file(&w, "tray.png").await;
    assert_eq!(before.status, StatusCode::OK);
    let hidden = hide(&w, 2);
    let a = file(&w, "tray.png").await;
    assert_eq!(a.status, StatusCode::GONE);
    assert_eq!(a.body(), "This file is hidden by moderation.");
    assert!(a.bytes != PNG);
    assert_eq!(a.header("content-type"), Some("text/plain; charset=utf-8"));
    // A file another change wrote is not hidden, and a hidden file's validators never answer `304`.
    assert_eq!(file(&w, "notes.txt").await.status, StatusCode::OK);
    let etag = before.header("etag").unwrap();
    let again = request(
        &w,
        CONTENT,
        "GET",
        "/handbook/-/file/tray.png",
        &[("if-none-match", etag)],
    )
    .await;
    assert_eq!(again.status, StatusCode::GONE);
    // An unhide restores it at the next request.
    unhide(&w, hidden, 2);
    assert_eq!(file(&w, "tray.png").await.bytes, PNG);
}

#[tokio::test]
async fn a_file_nobody_is_recorded_as_having_written_is_not_checked_yet_with_a_wait_while_anything_is_hidden()
 {
    let w = handbook();
    // Block 1's record leaves `notes.txt` out: nobody wrote it as far as the index goes.
    let owned = files();
    let listed: Vec<&str> = owned
        .iter()
        .map(|(p, _)| p.as_str())
        .filter(|p| *p != "attachments/notes.txt")
        .collect();
    w.fake.show(
        1,
        shown(listed.iter().map(|p| op("create-file", &[p])).collect()),
    );
    assert_eq!(
        file(&w, "notes.txt").await.status,
        StatusCode::OK,
        "nothing is hidden: nothing is asked"
    );
    hide(&w, 2);
    let a = file(&w, "notes.txt").await;
    assert_eq!(a.status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(a.header("retry-after").is_some());
    assert!(
        !a.body().contains("hidden by moderation"),
        "no tombstone is said for it"
    );
    assert!(!a.body().contains("deep") && a.bytes != b"Sow peas first.\n");
}

#[tokio::test]
async fn a_request_the_caller_already_has_the_answer_to_is_not_modified_and_costs_no_read() {
    let w = handbook();
    let first = file(&w, "tray.png").await;
    let (etag, modified) = (
        first.header("etag").unwrap(),
        first.header("last-modified").unwrap(),
    );
    let reads = w.fake.asked().cats;
    let by_tag = request(
        &w,
        CONTENT,
        "GET",
        "/handbook/-/file/tray.png",
        &[("if-none-match", etag)],
    )
    .await;
    assert_eq!(by_tag.status, StatusCode::NOT_MODIFIED);
    assert!(by_tag.bytes.is_empty());
    assert_eq!(by_tag.header("etag"), Some(etag));
    assert_eq!(by_tag.header("cache-control"), Some("private, no-cache"));
    let by_date = request(
        &w,
        CONTENT,
        "GET",
        "/handbook/-/file/tray.png",
        &[("if-modified-since", modified)],
    )
    .await;
    assert_eq!(by_date.status, StatusCode::NOT_MODIFIED);
    let weak = format!("W/{etag}");
    let by_weak = request(
        &w,
        CONTENT,
        "GET",
        "/handbook/-/file/tray.png",
        &[("if-none-match", weak.as_str())],
    )
    .await;
    assert_eq!(by_weak.status, StatusCode::NOT_MODIFIED);
    // Not the same file: the whole answer.
    let other = request(
        &w,
        CONTENT,
        "GET",
        "/handbook/-/file/tray.png",
        &[("if-none-match", "\"another\"")],
    )
    .await;
    assert_eq!(other.status, StatusCode::OK);
    // The three `304`s read no byte: the `stat` that told the size is all (one each), and the full answer read it.
    let asked = w.fake.asked().cats - reads;
    assert_eq!(
        asked,
        3 + 2,
        "one `stat` for each of three not-modified answers, and a `stat` and a `read` for the whole"
    );
    // The file at the next tip is another tag.
    w.fake
        .set("pages/Other.md", &page(&["title: Other"], "x\n"));
    let after = file(&w, "tray.png").await;
    assert_ne!(after.header("etag"), Some(etag));
}

#[tokio::test]
async fn a_file_over_the_operators_limit_says_so_and_none_of_it_is_read() {
    // Five bytes: `deep` (4) is served, `notes.txt` (16) is not.
    let w = with_file_limits(&handbook(), None, Some(5));
    let reads_before = w.fake.asked().cats;
    let a = file(&w, "notes.txt").await;
    assert_eq!(a.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(a.body(), "This file is too large to be served.");
    assert!(!a.body().contains("Sow peas"));
    // Only the size was asked: a `stat` and not a `read` (one call of the double, where a read is another).
    assert_eq!(w.fake.asked().cats - reads_before, 1);
    let ok = file(&w, "sub/deep.txt").await;
    assert_eq!((ok.status, ok.body().as_str()), (StatusCode::OK, "deep"));
}

// ------------------------------------------------------------------------------------ the resource policy, both ways

#[tokio::test]
async fn an_image_is_same_site_where_the_origins_are_one_site_and_cross_origin_only_for_an_image_where_they_are_not()
 {
    use tower::ServiceExt as _;
    let w = handbook();
    let ask =
        |app: &'static str, content_origin: &'static str, host: &'static str, uri: &'static str| {
            let w = &w;
            async move {
                let config =
                    inklkunn_web::WebConfig::new("127.0.0.1:8080", app, content_origin).unwrap();
                let site =
                    inklkunn_web::routes::site_with(&config, Some(w.services.clone())).unwrap();
                let res = site
                    .oneshot(
                        axum::http::Request::builder()
                            .uri(uri)
                            .header(axum::http::header::HOST, host)
                            .body(axum::body::Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                res.headers()
                    .get("cross-origin-resource-policy")
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_owned)
            }
        };
    // One site (the same host, another port): same-site on an image, a download and a refusal alike.
    for uri in [
        "/handbook/-/file/tray.png",
        "/handbook/-/file/notes.txt",
        "/handbook/-/file/none.png",
        "/handbook/-/file/diagram.svg",
    ] {
        assert_eq!(
            ask(
                "http://localhost:8080",
                "http://localhost:8081",
                "localhost:8081",
                uri
            )
            .await
            .as_deref(),
            Some("same-site"),
            "{uri}"
        );
    }
    // Not one site (a name and an address): an image, raster or SVG, is cross-origin and nothing else is.
    for (uri, expected) in [
        ("/handbook/-/file/tray.png", "cross-origin"),
        ("/handbook/-/file/diagram.svg", "cross-origin"),
        ("/handbook/-/file/notes.txt", "same-site"),
        ("/handbook/-/file/fake.png", "same-site"),
        ("/handbook/-/file/none.png", "same-site"),
        ("/handbook/-/raw/Home", "same-site"),
    ] {
        assert_eq!(
            ask(
                "http://localhost:8080",
                "http://127.0.0.1:8081",
                "127.0.0.1:8081",
                uri
            )
            .await
            .as_deref(),
            Some(expected),
            "{uri}"
        );
    }
    // The application's own answers are same-origin whatever the content origin is.
    assert_eq!(
        ask(
            "http://localhost:8080",
            "http://127.0.0.1:8081",
            "localhost:8080",
            "/handbook/Home"
        )
        .await
        .as_deref(),
        Some("same-origin")
    );
}

// ------------------------------------------------------------------------------------ load (criterion 10)

#[tokio::test]
async fn images_that_saturate_the_files_share_are_told_busy_and_a_page_read_still_answers() {
    // The share is one byte: a read takes the whole of it (its own ceiling is more), and one at a time is all the route serves.
    let w = with_file_share(&handbook(), 1);
    w.fake.slow_reads(Duration::from_millis(400));
    let ask = |uri: &'static str| {
        let w = &w;
        async move { request(w, CONTENT, "GET", uri, &[]).await }
    };
    let (a, b, c, page_read) = tokio::join!(
        ask("/handbook/-/file/tray.png"),
        ask("/handbook/-/file/notes.txt"),
        ask("/handbook/-/file/plan.pdf"),
        async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            request(&w, APP, "GET", "/handbook/Home", &[]).await
        },
    );
    let statuses: Vec<StatusCode> = vec![a.status, b.status, c.status];
    assert_eq!(
        statuses.iter().filter(|s| **s == StatusCode::OK).count(),
        1,
        "{statuses:?}: one at a time"
    );
    let busy: Vec<&Answer> = [&a, &b, &c]
        .into_iter()
        .filter(|a| a.status == StatusCode::SERVICE_UNAVAILABLE)
        .collect();
    assert_eq!(busy.len(), 2, "{statuses:?}");
    for answer in busy {
        assert!(answer.header("retry-after").is_some());
        assert!(
            answer.body().contains("Try again in a little while"),
            "{}",
            answer.body()
        );
    }
    assert_eq!(
        page_read.status,
        StatusCode::OK,
        "a page read never answers busy because of files: {}",
        page_read.body()
    );
    // And the share is given back: the next file is served.
    w.fake.slow_reads(Duration::ZERO);
    assert_eq!(file(&w, "tray.png").await.status, StatusCode::OK);
}

// ------------------------------------------------------------------------------------ the page (criterion 1, 7)

fn image_of(body: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = body;
    while let Some(at) = rest.find("<img ") {
        let tail = rest.get(at..).unwrap_or("");
        let end = tail.find('>').unwrap_or(tail.len());
        found.push(tail.get(..=end).unwrap_or(tail).to_owned());
        rest = tail.get(end..).unwrap_or("");
    }
    found
}

#[tokio::test]
async fn a_page_shows_its_images_from_the_content_origin_and_the_policy_allows_exactly_that() {
    let w = handbook();
    let a = request(&w, APP, "GET", "/handbook/Home", &[]).await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    let images = image_of(&a.body());
    assert_eq!(images.len(), 2, "the two images that are files: {images:?}");
    for image in &images {
        assert!(
            image.contains("src=\"http://localhost:8081/handbook/-/file/tray.png\""),
            "{image}"
        );
    }
    // A file that is not there is the ordinary span, with no invitation to create it.
    assert!(
        a.body().contains("wikilink-missing") && a.body().contains("nothing.png"),
        "{}",
        a.body()
    );
    assert!(!a.body().contains("-/create") || !a.body().contains("create?title=nothing.png"));
    // The policy is the old string with the content origin added to `img-src`, and the image is what the content origin serves.
    assert_eq!(
        a.header("content-security-policy"),
        Some(
            "default-src 'none'; style-src 'self'; img-src 'self' http://localhost:8081; form-action 'self'; base-uri 'none'; frame-ancestors 'none'"
        )
    );
    assert_eq!(
        a.header("cross-origin-resource-policy"),
        Some("same-origin")
    );
    let served = request(&w, CONTENT, "GET", "/handbook/-/file/tray.png", &[]).await;
    assert_eq!(served.bytes, PNG);
}

#[tokio::test]
async fn a_hide_is_a_tombstone_in_the_page_at_the_next_view_and_an_unhide_brings_the_image_back() {
    let w = handbook();
    let shown_page = request(&w, APP, "GET", "/handbook/Home", &[]).await;
    assert_eq!(image_of(&shown_page.body()).len(), 2);
    let event = hide(&w, 2);
    let after = request(&w, APP, "GET", "/handbook/Home", &[]).await;
    assert_eq!(after.status, StatusCode::OK);
    assert!(image_of(&after.body()).is_empty(), "{}", after.body());
    assert!(
        after
            .body()
            .contains("A file is hidden by moderation. Reason: copyright. Role: admin."),
        "{}",
        after.body()
    );
    assert!(
        !after.body().contains("-/file/tray.png"),
        "no address of the file is left in the page"
    );
    // An unhide is the next view's image again, and a hide again its tombstone: no page was kept across either.
    unhide(&w, event, 2);
    let restored = request(&w, APP, "GET", "/handbook/Home", &[]).await;
    assert_eq!(image_of(&restored.body()).len(), 2, "{}", restored.body());
    let event = hide(&w, 2);
    assert!(image_of(&request(&w, APP, "GET", "/handbook/Home", &[]).await.body()).is_empty());
    unhide(&w, event, 2);
}

#[tokio::test]
async fn an_older_version_shows_a_file_only_when_it_is_unchanged_since() {
    let w = handbook();
    // 3: the page again; 4: the picture rewritten; 5: the page again.
    w.fake.set(
        "pages/Home.md",
        &page(&["title: Home"], "Version three ![[tray.png]]\n"),
    );
    w.fake
        .show(3, shown(vec![op("edit-text", &["pages/Home.md"])]));
    w.fake
        .set_bytes("attachments/tray.png", b"\x89PNG\r\n\x1a\nnew");
    w.fake
        .show(4, shown(vec![op("edit-text", &["attachments/tray.png"])]));
    w.fake.set(
        "pages/Home.md",
        &page(&["title: Home"], "Version five ![[tray.png]]\n"),
    );
    w.fake
        .show(5, shown(vec![op("edit-text", &["pages/Home.md"])]));
    let three = request(
        &w,
        APP,
        "GET",
        &format!("/handbook/-/at/{}/Home", block_id(3)),
        &[],
    )
    .await;
    assert_eq!(three.status, StatusCode::OK, "{}", three.body());
    assert!(image_of(&three.body()).is_empty(), "{}", three.body());
    assert!(
        three
            .body()
            .contains("This file has changed since this version; see the current one."),
        "{}",
        three.body()
    );
    let five = request(
        &w,
        APP,
        "GET",
        &format!("/handbook/-/at/{}/Home", block_id(5)),
        &[],
    )
    .await;
    assert_eq!(image_of(&five.body()).len(), 1, "{}", five.body());
}

#[tokio::test]
async fn a_restricted_wikis_images_are_not_served_to_a_reader_the_content_origin_cannot_tell_from_nobody()
 {
    // The content origin takes no credential (A-T3 closed IS-18): not the reader's cookie, not a token, even where it shares the host.
    // It asks the authorizer about nobody, and a wiki nobody may read is not there. A restricted wiki's file is reached only through a
    // signed address (the signed tests), and this request carries none, so the answer is the absent wiki's.
    let vault = world(Visibility::Restricted, "vault");
    let a = request(&vault, CONTENT, "GET", "/vault/-/file/tray.png", &[]).await;
    assert_eq!(a.status, StatusCode::NOT_FOUND);
    assert_ne!(a.bytes, PNG);
}
