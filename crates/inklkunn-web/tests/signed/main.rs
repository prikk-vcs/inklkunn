//! Signed addresses for a restricted wiki on the content origin (RFC 011 D-4; acceptance criterion 3; threat model C-6e, RR-14 closed,
//! IS-18): a public wiki's file reads with no signature and ignores one; a restricted wiki's file and page source read only for an address
//! signed for that route, wiki and decoded path and not expired; every other request answers the one not-found of a wiki that is not there,
//! byte for byte, and only a signature that verifies is told it is expired; the sign-in cookie opens nothing there; and a page of a restricted
//! wiki writes such addresses on every content-origin address it carries (images, its own source), is never stored, and never lazy-loads.
//! The repository is an in-memory double, so these run in both test runs.
#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "../common/mod.rs"]
mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use axum::http::StatusCode;
use common::{
    APP, Answer, CONTENT, NOW, World, block_id, get_as, let_read, op, page, person, request, shown,
    with_accounts, with_content_addresses,
};
use inklkunn_core::{
    CONTENT_ADDRESS_MOST_AHEAD, ContentAddressKey, ContentRoute, content_address_expiry,
};
use inklkunn_store::{Visibility, WikiId};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01";

fn home() -> String {
    page(
        &["title: Home"],
        "A ![[tray.png]] and a ![the tray](../attachments/tray.png).\n",
    )
}

fn files() -> Vec<(String, String)> {
    vec![
        ("pages/Home.md".to_owned(), home()),
        // A file with the name of a page: a signature for the one must open nothing of the other.
        ("attachments/Home".to_owned(), "the file Home".to_owned()),
        (
            "attachments/my notes.txt".to_owned(),
            "spaced notes".to_owned(),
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
    let w = World::with_visibility(slug, "The Vault", visibility, &borrowed);
    w.fake.set_bytes("attachments/tray.png", PNG);
    let first: Vec<&str> = owned.iter().map(|(p, _)| p.as_str()).collect();
    w.fake.show(
        1,
        shown(first.iter().map(|p| op("create-file", &[p])).collect()),
    );
    w.fake
        .show(2, shown(vec![op("create-file", &["attachments/tray.png"])]));
    w
}

/// A restricted wiki `vault` whose server has the key of the content origin's signed addresses.
fn vault() -> (World, Arc<ContentAddressKey>) {
    with_content_addresses(world(Visibility::Restricted, "vault"))
}

/// The address `?sig=…&exp=…` a page of the vault would write for `path` on `route`, valid at `NOW`.
fn query(key: &ContentAddressKey, w: &World, route: ContentRoute, path: &str) -> String {
    query_for(key, &w.wiki.id, route, path, content_address_expiry(NOW))
}

fn query_for(
    key: &ContentAddressKey,
    wiki: &WikiId,
    route: ContentRoute,
    path: &str,
    exp: u64,
) -> String {
    let sig = key.sign(route, wiki, path, exp).expect("a signature");
    format!("?sig={sig}&exp={exp}")
}

async fn on_content(w: &World, uri: &str) -> Answer {
    request(w, CONTENT, "GET", uri, &[]).await
}

/// The answer for a wiki that is not there: what every refusal must equal, byte for byte.
async fn not_there(w: &World) -> Answer {
    let a = on_content(w, "/nowhere/-/file/tray.png").await;
    assert_eq!(a.status, StatusCode::NOT_FOUND);
    a
}

fn same_as(refused: &Answer, absent: &Answer, what: &str) {
    assert_eq!(refused.status, absent.status, "{what}");
    assert_eq!(refused.bytes, absent.bytes, "{what}: byte for byte");
    for name in [
        "content-type",
        "content-security-policy",
        "cache-control",
        "referrer-policy",
        "vary",
        "x-robots-tag",
        "etag",
        "last-modified",
    ] {
        assert_eq!(refused.header(name), absent.header(name), "{what} {name}");
    }
}

// ------------------------------------------------------------------------------------ a public wiki ignores both parameters

#[tokio::test]
async fn a_public_wikis_file_and_source_need_no_signature_and_ignore_one() {
    let w = world(Visibility::Public, "open");
    let (w, key) = with_content_addresses(w);
    for (route, uri) in [
        (ContentRoute::File, "/open/-/file/tray.png"),
        (ContentRoute::Raw, "/open/-/raw/Home"),
    ] {
        let plain = on_content(&w, uri).await;
        assert_eq!(plain.status, StatusCode::OK, "{uri}");
        // A good signature, a wrong one, an expired one, an expiry too far away, and a query that cannot be read: all ignored.
        let path = if route == ContentRoute::File {
            "tray.png"
        } else {
            "Home"
        };
        let good = query(&key, &w, route, path);
        let expired = query_for(
            &key,
            &w.wiki.id,
            route,
            path,
            u64::try_from(NOW - 10).unwrap(),
        );
        let far = query_for(
            &key,
            &w.wiki.id,
            route,
            path,
            u64::try_from(NOW + 90_000).unwrap(),
        );
        for extra in [
            good,
            expired,
            far,
            "?sig=nonsense&exp=nonsense".to_owned(),
            "?sig=a&sig=b&exp=1&exp=2".to_owned(),
            "?%ZZ".to_owned(),
        ] {
            let a = on_content(&w, &format!("{uri}{extra}")).await;
            assert_eq!(a.status, StatusCode::OK, "{uri}{extra}");
            assert_eq!(a.bytes, plain.bytes, "{uri}{extra}");
        }
    }
}

// ------------------------------------------------------------------------------------ a restricted wiki's file and source (criterion 3)

#[tokio::test]
async fn a_restricted_wikis_file_and_source_read_for_a_good_signature_and_not_without_one() {
    let (w, key) = vault();
    let file = on_content(
        &w,
        &format!(
            "/vault/-/file/tray.png{}",
            query(&key, &w, ContentRoute::File, "tray.png")
        ),
    )
    .await;
    assert_eq!(file.status, StatusCode::OK, "{}", file.body());
    assert_eq!(file.bytes, PNG);
    assert_eq!(file.header("content-type"), Some("image/png"));
    assert_eq!(file.header("cache-control"), Some("private, no-cache"));
    assert_eq!(file.header("referrer-policy"), Some("no-referrer"));
    // The source of a page: IS-18 closed, on a content origin with its own host.
    let raw = on_content(
        &w,
        &format!(
            "/vault/-/raw/Home{}",
            query(&key, &w, ContentRoute::Raw, "Home")
        ),
    )
    .await;
    assert_eq!(raw.status, StatusCode::OK, "{}", raw.body());
    assert!(raw.body().contains("title: Home"), "{}", raw.body());
    assert_eq!(
        raw.header("content-type"),
        Some("text/markdown; charset=UTF-8")
    );
    // The validators work for a signed address: the same window writes the same address, so a browser's `304` holds.
    let etag = file.header("etag").expect("an etag").to_owned();
    let again = request(
        &w,
        CONTENT,
        "GET",
        &format!(
            "/vault/-/file/tray.png{}",
            query(&key, &w, ContentRoute::File, "tray.png")
        ),
        &[("if-none-match", &etag)],
    )
    .await;
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
}

#[tokio::test]
async fn no_signature_a_wrong_one_one_for_another_path_wiki_or_route_and_one_too_far_away_are_the_absent_wikis_not_found()
 {
    let (w, key) = vault();
    let absent = not_there(&w).await;
    let exp = content_address_expiry(NOW);
    let other_wiki = WikiId::new();
    let good_file = query(&key, &w, ContentRoute::File, "tray.png");
    let sig_of = |route, id: &WikiId, path: &str, exp: u64| {
        key.sign(route, id, path, exp).expect("a signature")
    };
    // (what, uri)
    let mut cases: Vec<(&str, String)> = vec![
        ("no signature", "/vault/-/file/tray.png".to_owned()),
        (
            "no expiry",
            format!(
                "/vault/-/file/tray.png?sig={}",
                sig_of(ContentRoute::File, &w.wiki.id, "tray.png", exp)
            ),
        ),
        (
            "no signature but an expiry",
            format!("/vault/-/file/tray.png?exp={exp}"),
        ),
        (
            "a wrong signature",
            format!("/vault/-/file/tray.png?sig={}&exp={exp}", "A".repeat(43)),
        ),
        (
            "a signature that is not text of one",
            format!("/vault/-/file/tray.png?sig=short&exp={exp}"),
        ),
        (
            "a signature for another path",
            format!("/vault/-/file/sub/deep.txt{}", good_file),
        ),
        (
            "a signature for another wiki",
            format!(
                "/vault/-/file/tray.png?sig={}&exp={exp}",
                sig_of(ContentRoute::File, &other_wiki, "tray.png", exp)
            ),
        ),
        (
            "a signature for a file used on the source of a page of the same name",
            format!(
                "/vault/-/raw/Home?sig={}&exp={exp}",
                sig_of(ContentRoute::File, &w.wiki.id, "Home", exp)
            ),
        ),
        (
            "a signature for the source of a page used on the file of the same name",
            format!(
                "/vault/-/file/Home?sig={}&exp={exp}",
                sig_of(ContentRoute::Raw, &w.wiki.id, "Home", exp)
            ),
        ),
        (
            "an expiry later than the signature's",
            format!(
                "/vault/-/file/tray.png?sig={}&exp={}",
                sig_of(ContentRoute::File, &w.wiki.id, "tray.png", exp),
                exp + 300
            ),
        ),
        (
            "an expiry spelled another way",
            format!(
                "/vault/-/file/tray.png?sig={}&exp=0{exp}",
                sig_of(ContentRoute::File, &w.wiki.id, "tray.png", exp)
            ),
        ),
        (
            "an expiry with a sign",
            format!(
                "/vault/-/file/tray.png?sig={}&exp=%2B{exp}",
                sig_of(ContentRoute::File, &w.wiki.id, "tray.png", exp)
            ),
        ),
    ];
    // An expiry further than this server makes, with a signature that verifies for it.
    let far = u64::try_from(NOW + CONTENT_ADDRESS_MOST_AHEAD + 1).unwrap();
    cases.push((
        "an expiry too far away that verifies",
        format!(
            "/vault/-/file/tray.png?sig={}&exp={far}",
            sig_of(ContentRoute::File, &w.wiki.id, "tray.png", far)
        ),
    ));
    cases.push((
        "an expiry a day away that verifies, on the source",
        format!(
            "/vault/-/raw/Home?sig={}&exp={}",
            sig_of(
                ContentRoute::Raw,
                &w.wiki.id,
                "Home",
                u64::try_from(NOW + 86_400).unwrap()
            ),
            NOW + 86_400
        ),
    ));
    // A good signature for a wiki that is not there is as good as none.
    cases.push((
        "a wiki that is not there",
        format!(
            "/nowhere/-/file/tray.png?sig={}&exp={exp}",
            sig_of(ContentRoute::File, &w.wiki.id, "tray.png", exp)
        ),
    ));
    for (what, uri) in &cases {
        let a = on_content(&w, uri).await;
        same_as(&a, &absent, what);
    }
    // The signature of a file for a path that has no file is as good as a file's, and still no file: the one not-found.
    let missing = on_content(
        &w,
        &format!(
            "/vault/-/file/missing.png{}",
            query(&key, &w, ContentRoute::File, "missing.png")
        ),
    )
    .await;
    same_as(
        &missing,
        &absent,
        "a signed address of a file that is not there",
    );
}

#[tokio::test]
async fn a_signature_that_verifies_and_is_over_says_so_and_a_wrong_one_never_does() {
    let (w, key) = vault();
    let exp = u64::try_from(NOW - 1).unwrap();
    let over = on_content(
        &w,
        &format!(
            "/vault/-/file/tray.png{}",
            query_for(&key, &w.wiki.id, ContentRoute::File, "tray.png", exp)
        ),
    )
    .await;
    assert_eq!(over.status, StatusCode::FORBIDDEN);
    assert_eq!(over.body(), "This link has expired; reload the page.");
    assert_ne!(over.bytes, PNG);
    assert_ne!(over.bytes, not_there(&w).await.bytes);
    // It is over at the very second of its expiry, and the same for the source of a page.
    let at = u64::try_from(NOW).unwrap();
    for uri in [
        format!(
            "/vault/-/file/tray.png{}",
            query_for(&key, &w.wiki.id, ContentRoute::File, "tray.png", at)
        ),
        format!(
            "/vault/-/raw/Home{}",
            query_for(&key, &w.wiki.id, ContentRoute::Raw, "Home", at)
        ),
    ] {
        let a = on_content(&w, &uri).await;
        assert_eq!(a.status, StatusCode::FORBIDDEN, "{uri}");
    }
    // An expired address of another file, wiki or route is not told it has expired: it is not an address of this server's for this.
    let absent = not_there(&w).await;
    for uri in [
        format!(
            "/vault/-/file/sub/deep.txt{}",
            query_for(&key, &w.wiki.id, ContentRoute::File, "tray.png", exp)
        ),
        format!(
            "/vault/-/raw/tray.png{}",
            query_for(&key, &w.wiki.id, ContentRoute::File, "tray.png", exp)
        ),
        format!(
            "/vault/-/file/tray.png{}",
            query_for(&key, &WikiId::new(), ContentRoute::File, "tray.png", exp)
        ),
    ] {
        same_as(&on_content(&w, &uri).await, &absent, &uri);
    }
}

#[tokio::test]
async fn a_percent_encoded_spelling_of_a_path_is_the_decoded_paths_one_address() {
    let (w, key) = vault();
    let spaced = query(&key, &w, ContentRoute::File, "my notes.txt");
    let deep = query(&key, &w, ContentRoute::File, "sub/deep.txt");
    let tray = query(&key, &w, ContentRoute::File, "tray.png");
    for (uri, body) in [
        (
            format!("/vault/-/file/my%20notes.txt{spaced}"),
            "spaced notes",
        ),
        (
            format!("/vault/-/file/my%20notes%2Etxt{spaced}"),
            "spaced notes",
        ),
        (format!("/vault/-/file/sub/deep.txt{deep}"), "deep"),
        (format!("/vault/-/file/sub%2Fdeep.txt{deep}"), "deep"),
        (format!("/vault/-/file/%73ub/%64eep.txt{deep}"), "deep"),
        (format!("/vault/-/file/%74ray.png{tray}"), ""),
    ] {
        let a = on_content(&w, &uri).await;
        assert_eq!(a.status, StatusCode::OK, "{uri}");
        if !body.is_empty() {
            assert_eq!(a.body(), body, "{uri}");
        } else {
            assert_eq!(a.bytes, PNG, "{uri}");
        }
    }
    // The spelling decides nothing: the same wrong signature is as wrong in each.
    let absent = not_there(&w).await;
    let wrong = format!(
        "?sig={}&exp={}",
        "B".repeat(43),
        content_address_expiry(NOW)
    );
    for uri in [
        format!("/vault/-/file/my%20notes.txt{wrong}"),
        format!("/vault/-/file/sub%2Fdeep.txt{wrong}"),
    ] {
        same_as(&on_content(&w, &uri).await, &absent, &uri);
    }
}

#[tokio::test]
async fn the_sign_in_cookie_opens_nothing_on_the_content_origin_where_it_reaches_it() {
    let (w, key) = vault();
    let w = with_accounts(w);
    let reader = person(7);
    let_read(&w, &reader);
    // The reader reads the wiki's pages, on the application origin.
    let page = get_as(&w, "/vault/Home", Some(&reader)).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body());
    // The content origin takes no credential: a reader whose session reaches it is nobody there, and a restricted wiki needs the address.
    let absent = not_there(&w).await;
    for uri in ["/vault/-/file/tray.png", "/vault/-/raw/Home"] {
        let a = request(
            &w,
            CONTENT,
            "GET",
            uri,
            &[("x-test-account", reader.as_str())],
        )
        .await;
        same_as(&a, &absent, uri);
        let token = request(
            &w,
            CONTENT,
            "GET",
            uri,
            &[("authorization", &format!("Bearer read.{}", reader.as_str()))],
        )
        .await;
        same_as(&token, &absent, uri);
    }
    // And the address opens for anyone who holds it, whoever they are (the address is a capability, not a person's).
    let signed = request(
        &w,
        CONTENT,
        "GET",
        &format!(
            "/vault/-/file/tray.png{}",
            query(&key, &w, ContentRoute::File, "tray.png")
        ),
        &[],
    )
    .await;
    assert_eq!(signed.status, StatusCode::OK);
}

#[tokio::test]
async fn a_server_with_no_key_serves_no_restricted_wiki_on_the_content_origin() {
    // The same wiki with the key, to hold the address another server made: it opens nothing here.
    let (with_key, key) = vault();
    let uri = format!(
        "/vault/-/file/tray.png{}",
        query(&key, &with_key, ContentRoute::File, "tray.png")
    );
    assert_eq!(on_content(&with_key, &uri).await.status, StatusCode::OK);
    let keyless = world(Visibility::Restricted, "vault");
    let uri = format!(
        "/vault/-/file/tray.png{}",
        query_for(
            &key,
            &keyless.wiki.id,
            ContentRoute::File,
            "tray.png",
            content_address_expiry(NOW)
        )
    );
    let a = on_content(&keyless, &uri).await;
    same_as(&a, &not_there(&keyless).await, "a server with no key");
    // Its pages write no signature, since there is nothing to sign with.
    let reader = person(8);
    let keyless = with_accounts(keyless);
    let_read(&keyless, &reader);
    let page = get_as(&keyless, "/vault/Home", Some(&reader)).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(!page.body().contains("sig="), "{}", page.body());
}

/// N-3 (the 0.6.0 build's review, A-T3 L-1): a restricted wiki on a server with no content-address key writes **no address at all** for
/// a file, and an embed is the note *this file cannot be shown here*, where it used to be an unsigned address the content origin refuses.
#[tokio::test]
async fn a_restricted_wikis_embed_on_a_server_with_no_key_is_the_note_and_never_an_unsigned_address()
 {
    let keyless = with_accounts(world(Visibility::Restricted, "vault"));
    let reader = person(8);
    let_read(&keyless, &reader);
    let a = get_as(&keyless, "/vault/Home", Some(&reader)).await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    let body = a.body();
    assert!(srcs(&body).is_empty(), "no image: {body}");
    assert!(
        !body.contains("/vault/-/file/") && !body.contains("/vault/-/raw/"),
        "no address of the content origin, signed or not: {body}"
    );
    // Both embeds of the page (the wiki-link form and the markdown form) are the note, with the link to the page about the file.
    assert_eq!(
        body.matches("This file cannot be shown here.").count(),
        2,
        "{body}"
    );
    assert!(body.contains("embed-note-unavailable"), "{body}");
    // The note is for the file that is there: the page about it is on the application origin and shows no preview either.
    let about = get_as(&keyless, "/vault/-/attachment/tray.png", Some(&reader)).await;
    assert_eq!(about.status, StatusCode::OK, "{}", about.body());
    assert!(!about.body().contains("/vault/-/file/"), "{}", about.body());
    assert!(
        about.body().contains("This file cannot be shown here."),
        "{}",
        about.body()
    );
    // An older version of the page says the same.
    let at = get_as(
        &keyless,
        &format!("/vault/-/at/{}/Home", block_id(2)),
        Some(&reader),
    )
    .await;
    assert_eq!(at.status, StatusCode::OK, "{}", at.body());
    assert!(!at.body().contains("/vault/-/file/"), "{}", at.body());
    assert!(at.body().contains("This file cannot be shown here."));
    // A public wiki on a server with no key is not affected: its addresses are plain.
    let open = with_accounts(world(Visibility::Public, "open"));
    let a = request(&open, APP, "GET", "/open/Home", &[]).await;
    assert_eq!(srcs(&a.body()).len(), 2, "{}", a.body());
    assert!(!a.body().contains("cannot be shown here"), "{}", a.body());
    // And with the key, the very same page is signed (the cache key differs: one is never the other's row).
    let (with_key, _key) = vault();
    let with_key = with_accounts(with_key);
    let_read(&with_key, &reader);
    let a = get_as(&with_key, "/vault/Home", Some(&reader)).await;
    assert_eq!(srcs(&a.body()).len(), 2, "{}", a.body());
    assert!(!a.body().contains("cannot be shown here"));
}

// ------------------------------------------------------------------------------------ the page that writes them

/// The `src` of each image of a page's HTML, unescaped as a browser reads an attribute.
fn srcs(html: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find("<img ") {
        let tail = rest.get(at..).unwrap_or("");
        let end = tail.find('>').unwrap_or(tail.len());
        let tag = tail.get(..end).unwrap_or(tail);
        if let Some(start) = tag.find("src=\"") {
            let value = tag.get(start + 5..).unwrap_or("");
            let close = value.find('"').unwrap_or(value.len());
            found.push(value.get(..close).unwrap_or("").replace("&amp;", "&"));
        }
        rest = tail.get(end..).unwrap_or("");
    }
    found
}

/// The path and query of an absolute address on the content origin.
fn on_content_origin(address: &str) -> String {
    address
        .strip_prefix("http://localhost:8081")
        .unwrap_or_else(|| panic!("not on the content origin: {address}"))
        .to_owned()
}

#[tokio::test]
async fn a_page_of_a_restricted_wiki_writes_a_signed_address_for_every_image_and_for_its_source_and_each_one_opens()
 {
    let (w, _key) = vault();
    let w = with_accounts(w);
    let reader = person(9);
    let_read(&w, &reader);
    let a = get_as(&w, "/vault/Home", Some(&reader)).await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    let images = srcs(&a.body());
    assert_eq!(images.len(), 2, "{images:?}\n{}", a.body());
    let exp = content_address_expiry(NOW);
    for src in &images {
        assert!(
            src.starts_with("http://localhost:8081/vault/-/file/tray.png?sig="),
            "{src}"
        );
        assert!(
            src.ends_with(&format!("&exp={exp}")),
            "{src}: rounded up to 300 s"
        );
        let served = on_content(&w, &on_content_origin(src)).await;
        assert_eq!(served.status, StatusCode::OK, "{src}");
        assert_eq!(served.bytes, PNG);
    }
    // The page's own link to its source, in the head, is signed for the page's title and opens.
    let body = a.body().replace("&amp;", "&").replace("&#38;", "&");
    let at = body
        .find("http://localhost:8081/vault/-/raw/Home?sig=")
        .unwrap_or_else(|| panic!("a signed link to the source: {body}"));
    let link = body.get(at..).unwrap();
    let link = link.get(..link.find('"').unwrap()).unwrap();
    let raw = on_content(&w, &on_content_origin(link)).await;
    assert_eq!(raw.status, StatusCode::OK, "{link}");
    assert!(raw.body().contains("title: Home"));
    // Such a page is never stored, and its images are never lazy-loaded (a page scrolled down after the addresses are over meets none).
    assert_eq!(a.header("cache-control"), Some("no-store"));
    assert!(!body.contains("loading="), "{body}");
}

#[tokio::test]
async fn the_permalink_of_a_page_of_a_restricted_wiki_is_signed_and_never_stored_too() {
    let (w, _key) = vault();
    let w = with_accounts(w);
    let reader = person(10);
    let_read(&w, &reader);
    // Block 2 wrote the image; the page at block 1 has the file unchanged since? It was written at block 2, so the page at block 2 is
    // the one that shows it. Block 1 holds the page text, which names `tray.png`: asked at the block that wrote the file.
    let a = get_as(
        &w,
        &format!("/vault/-/at/{}/Home", block_id(2)),
        Some(&reader),
    )
    .await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    assert_eq!(a.header("cache-control"), Some("no-store"));
    let body = a.body().replace("&amp;", "&").replace("&#38;", "&");
    assert!(
        body.contains("http://localhost:8081/vault/-/raw/Home?sig="),
        "{body}"
    );
    for src in srcs(&a.body()) {
        assert!(src.contains("?sig="), "{src}");
        let served = on_content(&w, &on_content_origin(&src)).await;
        assert_eq!(served.status, StatusCode::OK, "{src}");
    }
    assert!(!body.contains("loading="), "{body}");
}

static CLOCK: AtomicI64 = AtomicI64::new(NOW);

fn clock() -> i64 {
    CLOCK.load(Ordering::SeqCst)
}

#[tokio::test]
async fn a_page_of_a_restricted_wiki_is_written_for_each_view_so_its_addresses_are_the_windows_and_none_is_served_from_a_row()
 {
    let (w, key) = vault();
    let w = with_accounts(w);
    let services = Arc::new(inklkunn_web::Services {
        clock,
        ..(*w.services).clone()
    });
    let w = w.with_services(services);
    let reader = person(11);
    let_read(&w, &reader);
    CLOCK.store(NOW, Ordering::SeqCst);
    let first = get_as(&w, "/vault/Home", Some(&reader)).await;
    let first_src = srcs(&first.body()).first().cloned().expect("an image");
    // The same window writes the same address (so a browser's `304` works), and a later window another: the page was written again.
    CLOCK.store(NOW + 1, Ordering::SeqCst);
    let same = get_as(&w, "/vault/Home", Some(&reader)).await;
    assert_eq!(srcs(&same.body()).first(), Some(&first_src));
    CLOCK.store(NOW + 700, Ordering::SeqCst);
    let later = get_as(&w, "/vault/Home", Some(&reader)).await;
    let later_src = srcs(&later.body()).first().cloned().expect("an image");
    assert_ne!(
        later_src, first_src,
        "a page kept would have shown the first window's address"
    );
    let later_exp = content_address_expiry(NOW + 700);
    assert!(
        later_src.ends_with(&format!("&exp={later_exp}")),
        "{later_src}"
    );
    // The first window's address is over by then, and says so; the later one opens.
    let over = on_content(&w, &on_content_origin(&first_src)).await;
    assert_eq!(
        over.status,
        StatusCode::FORBIDDEN,
        "the clock is {}",
        clock()
    );
    let open = on_content(&w, &on_content_origin(&later_src)).await;
    assert_eq!(open.status, StatusCode::OK);
    // The address is not the one an older view's key would give: it verifies for its own wiki only.
    assert_eq!(
        later_src
            .split("sig=")
            .nth(1)
            .and_then(|s| s.split('&').next()),
        key.sign(ContentRoute::File, &w.wiki.id, "tray.png", later_exp)
            .as_deref()
    );
    CLOCK.store(NOW, Ordering::SeqCst);
}

#[tokio::test]
async fn a_public_wikis_pages_are_written_with_no_signature_and_kept_as_ever() {
    let (w, _key) = with_content_addresses(world(Visibility::Public, "open"));
    let a = request(&w, APP, "GET", "/open/Home", &[]).await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    for src in srcs(&a.body()) {
        assert_eq!(src, "http://localhost:8081/open/-/file/tray.png", "{src}");
    }
    assert!(!a.body().contains("sig="), "{}", a.body());
    assert_eq!(a.header("cache-control"), Some("private, no-cache"));
    // The source's link is the plain one too.
    assert!(
        a.body().contains("http://localhost:8081/open/-/raw/Home\""),
        "{}",
        a.body()
    );
}

#[tokio::test]
async fn a_wiki_that_only_some_may_read_has_no_signed_address_written_for_a_reader_who_would_not_need_it()
 {
    // Signatures follow the wiki's, not the reader's: a signed-in member of a public wiki, and an anonymous visitor of it, read the same page.
    let (w, _key) = with_content_addresses(world(Visibility::Public, "open"));
    let w = with_accounts(w);
    let member = person(12);
    let_read(&w, &member);
    let a = get_as(&w, "/open/Home", Some(&member)).await;
    assert!(!a.body().contains("sig="), "{}", a.body());
}

// ------------------------------------------------------------------------------------ nothing writes the address down

#[tokio::test]
async fn the_content_origin_writes_no_query_string_in_any_line_the_operator_reads() {
    let (w, key) = vault();
    let signature = key
        .sign(
            ContentRoute::File,
            &w.wiki.id,
            "tray.png",
            content_address_expiry(NOW),
        )
        .expect("a signature");
    let query = query(&key, &w, ContentRoute::File, "tray.png");
    // A request that is served, one that is refused, one that is over, and one that fails to read: none writes a line with the address.
    w.fake.fail_views(Some(common::busy()));
    for uri in [
        format!("/vault/-/file/tray.png{query}"),
        format!("/vault/-/raw/Home{query}"),
        "/vault/-/file/tray.png?sig=guess&exp=1".to_owned(),
        format!(
            "/vault/-/file/tray.png{}",
            query_for(&key, &w.wiki.id, ContentRoute::File, "tray.png", 5)
        ),
    ] {
        let _ = on_content(&w, &uri).await;
    }
    w.fake.fail_views(None);
    let _ = on_content(&w, &format!("/vault/-/file/tray.png{query}")).await;
    for line in w.logged() {
        assert!(!line.contains(&signature), "{line}");
        assert!(!line.contains("sig="), "{line}");
        assert!(!line.contains("exp="), "{line}");
    }
}

#[tokio::test]
async fn a_page_of_a_restricted_wiki_with_no_image_carries_no_address_and_is_kept_as_ever() {
    let owned = [
        ("pages/Home.md".to_owned(), home()),
        (
            "pages/Plain.md".to_owned(),
            page(&["title: Plain"], "No image here.\n"),
        ),
    ];
    let borrowed: Vec<(&str, &str)> = owned
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let w = World::with_visibility("vault", "The Vault", Visibility::Restricted, &borrowed);
    let (w, _key) = with_content_addresses(w);
    let w = with_accounts(w);
    let reader = person(13);
    let_read(&w, &reader);
    let first = get_as(&w, "/vault/Plain", Some(&reader)).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body());
    let before = w.fake.asked();
    let second = get_as(&w, "/vault/Plain", Some(&reader)).await;
    assert_eq!(second.status, StatusCode::OK);
    let after = w.fake.asked();
    assert_eq!(
        after.since(before).cats,
        0,
        "a page with no address is served from what was kept"
    );
}

#[tokio::test]
async fn the_attachment_page_of_a_restricted_wiki_signs_its_preview_and_is_never_stored() {
    // The join of A-T3 and A-T4: the page of a file writes a content-origin address (the preview of an image, the link of a download),
    // so it is signed like a page's images, opens, and is written for this view and never kept.
    let (w, _key) = vault();
    let w = with_accounts(w);
    let reader = person(9);
    let_read(&w, &reader);
    let a = get_as(&w, "/vault/-/attachment/tray.png", Some(&reader)).await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    let images = srcs(&a.body());
    assert_eq!(images.len(), 1, "{images:?}\n{}", a.body());
    // The template writes the ampersand as the character reference a browser reads back (`&#38;`).
    let src = images.first().unwrap().replace("&#38;", "&");
    assert!(
        src.starts_with("http://localhost:8081/vault/-/file/tray.png?sig="),
        "{src}"
    );
    let served = on_content(&w, &on_content_origin(&src)).await;
    assert_eq!(served.status, StatusCode::OK, "{src}");
    assert_eq!(served.bytes, PNG);
    assert_eq!(a.header("cache-control"), Some("no-store"));
    // A download's link is signed the same way.
    let d = get_as(&w, "/vault/-/attachment/my%20notes.txt", Some(&reader)).await;
    assert_eq!(d.status, StatusCode::OK, "{}", d.body());
    let body = d.body().replace("&amp;", "&").replace("&#38;", "&");
    assert!(
        body.contains("http://localhost:8081/vault/-/file/my%20notes.txt?sig="),
        "{body}"
    );
    assert_eq!(d.header("cache-control"), Some("no-store"));
}
