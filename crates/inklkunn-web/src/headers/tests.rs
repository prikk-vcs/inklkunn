#![allow(clippy::expect_used, clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{HeaderMap, StatusCode};

use super::*;

fn blank(status: StatusCode) -> Response {
    Response::builder()
        .status(status)
        .body(Body::empty())
        .unwrap()
}

const FILES: &str = "http://localhost:8081";

fn application(https: bool) -> Surface {
    Surface::Application {
        https,
        content_origin: FILES.to_owned(),
    }
}

fn content(https: bool, image_corp: ImageCorp) -> Surface {
    Surface::Content { https, image_corp }
}

fn value(h: &HeaderMap, name: &str) -> String {
    h.get(name)
        .unwrap_or_else(|| panic!("no {name}"))
        .to_str()
        .unwrap()
        .to_owned()
}

#[test]
fn an_application_response_has_every_header() {
    let mut r = blank(StatusCode::OK);
    apply(&mut r, &application(true));
    let h = r.headers();
    // The whole string (RFC 011 acceptance criterion 9): the old policy with the content origin added to `img-src` and nothing else.
    assert_eq!(
        value(h, "content-security-policy"),
        "default-src 'none'; style-src 'self'; img-src 'self' http://localhost:8081; form-action 'self'; \
base-uri 'none'; frame-ancestors 'none'"
    );
    let csp = application_csp(FILES);
    assert!(csp.contains("default-src 'none'"));
    assert!(!csp.contains("script-src"), "no script runs on any page");
    assert!(!csp.contains("unsafe"), "{csp}");
    assert!(csp.contains("frame-ancestors 'none'"));
    assert_eq!(value(h, "x-content-type-options"), "nosniff");
    assert_eq!(value(h, "referrer-policy"), "same-origin");
    assert_eq!(value(h, "x-frame-options"), "DENY");
    assert_eq!(value(h, "cross-origin-opener-policy"), "same-origin");
    assert_eq!(value(h, "cross-origin-resource-policy"), "same-origin");
    assert!(value(h, "permissions-policy").contains("geolocation=()"));
    assert_eq!(value(h, "strict-transport-security"), "max-age=31536000");
    assert_eq!(value(h, "cache-control"), "private, no-cache");
    assert_eq!(value(h, "vary"), "Accept-Language, Cookie");
}

#[test]
fn the_content_origin_is_sandboxed_and_allows_nothing() {
    let mut r = blank(StatusCode::OK);
    apply(&mut r, &content(false, ImageCorp::SameSite));
    let h = r.headers();
    assert_eq!(value(h, "content-security-policy"), CONTENT_CSP);
    assert_eq!(
        CONTENT_CSP,
        "default-src 'none'; sandbox; base-uri 'none'; frame-ancestors 'none'"
    );
    assert_eq!(value(h, "x-content-type-options"), "nosniff");
    assert_eq!(
        value(h, "referrer-policy"),
        "no-referrer",
        "a file of the content origin is never told where it was asked from"
    );
    assert_eq!(
        value(h, "cross-origin-resource-policy"),
        "same-site",
        "a third party's page may not embed a wiki's bytes"
    );
    assert!(
        h.get("strict-transport-security").is_none(),
        "no HSTS over plain http"
    );
}

#[test]
fn a_handler_may_set_the_cache_headers_but_never_the_security_headers() {
    let mut r = blank(StatusCode::OK);
    r.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    r.headers_mut()
        .insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    r.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src *"),
    );
    r.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("sniff"),
    );
    apply(&mut r, &application(false));
    let h = r.headers();
    assert_eq!(
        value(h, "cache-control"),
        "public, max-age=31536000, immutable"
    );
    assert_eq!(value(h, "vary"), "Accept-Encoding");
    assert_eq!(value(h, "content-security-policy"), application_csp(FILES));
    assert_eq!(value(h, "x-content-type-options"), "nosniff");
    assert_eq!(h.get_all("content-security-policy").iter().count(), 1);
}

#[test]
fn a_304_and_a_redirect_and_an_error_carry_them_too() {
    for status in [
        StatusCode::NOT_MODIFIED,
        StatusCode::SEE_OTHER,
        StatusCode::NOT_FOUND,
        StatusCode::TOO_MANY_REQUESTS,
        StatusCode::SERVICE_UNAVAILABLE,
    ] {
        let mut r = blank(status);
        apply(&mut r, &application(false));
        for name in [
            "content-security-policy",
            "x-content-type-options",
            "referrer-policy",
            "cache-control",
        ] {
            assert!(r.headers().contains_key(name), "{status}: no {name}");
        }
    }
}

#[test]
fn an_image_is_cross_origin_only_where_the_two_origins_are_not_one_site_and_nothing_else_ever_is() {
    let image = |surface: &Surface, shared: bool| {
        let mut r = blank(StatusCode::OK);
        if shared {
            r.extensions_mut().insert(SharedImage);
        }
        apply(&mut r, surface);
        value(r.headers(), "cross-origin-resource-policy")
    };
    let same = content(false, ImageCorp::SameSite);
    let apart = content(false, ImageCorp::CrossOrigin);
    // One site: same-site for every answer, an image's too (a third party's page cannot embed a wiki's bytes).
    assert_eq!(image(&same, true), "same-site");
    assert_eq!(image(&same, false), "same-site");
    // Not one site: an image the application embeds is cross-origin, and what is not an image is still same-site.
    assert_eq!(image(&apart, true), "cross-origin");
    assert_eq!(image(&apart, false), "same-site");
    // A handler cannot widen it with the header: the layer writes it.
    let mut r = blank(StatusCode::OK);
    r.headers_mut().insert(
        HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("cross-origin"),
    );
    apply(&mut r, &same);
    assert_eq!(
        value(r.headers(), "cross-origin-resource-policy"),
        "same-site"
    );
    // And the application's own is always same-origin, the marker or not.
    let mut r = blank(StatusCode::OK);
    r.extensions_mut().insert(SharedImage);
    apply(&mut r, &application(false));
    assert_eq!(
        value(r.headers(), "cross-origin-resource-policy"),
        "same-origin"
    );
}

#[test]
fn the_application_policy_names_the_content_origin_it_was_given_and_no_other() {
    let csp = application_csp("https://files.example:8443");
    assert!(
        csp.contains("img-src 'self' https://files.example:8443;"),
        "{csp}"
    );
    assert_eq!(csp.matches("https://").count(), 1, "{csp}");
    let mut r = blank(StatusCode::OK);
    apply(
        &mut r,
        &Surface::Application {
            https: true,
            content_origin: "https://files.example:8443".to_owned(),
        },
    );
    assert_eq!(value(r.headers(), "content-security-policy"), csp);
}
