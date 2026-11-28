#![allow(clippy::expect_used, clippy::unwrap_used)]
//! The signature of a content-origin address: the derivation and the message are the ones RFC 011 D-4 says (checked against an
//! independent computation, so a change of label, order, width or text form is a failure and not a quiet incompatibility); each field is
//! bound; a signature is checked before it is told to be expired; an expiry further away than this server makes is wrong; and the text
//! form has exactly one spelling.

use super::*;

const SECRET: &[u8] = b"content-test-secret-0123456789";
const WIKI: &str = "019a0000-0000-7000-8000-000000000001";

fn key(secret: &[u8]) -> ContentAddressKey {
    let secret = Secret::from_bytes(secret).expect("a usable secret");
    ContentAddressKey::derive(secret.as_bytes()).expect("derived")
}

fn wiki(id: &str) -> WikiId {
    WikiId::parse(id).expect("an id")
}

#[test]
fn the_signature_is_the_hmac_under_the_derived_key_over_the_length_prefixed_fields() {
    // Computed outside this crate (Python's hmac and base64): K = HMAC-SHA256(secret, "inklkunn content address v1"), and the message is
    // each of route, wiki id, decoded path and the expiry's decimal digits, written as a big-endian u32 length and then its bytes.
    let k = key(SECRET);
    let w = wiki(WIKI);
    assert_eq!(
        k.sign(ContentRoute::File, &w, "tray.png", 1_700_000_100)
            .unwrap(),
        "T-uKxNNmObxgzXFCjzCrvi9_rJXwviqnfok1mzngt30"
    );
    assert_eq!(
        k.sign(ContentRoute::Raw, &w, "tray.png", 1_700_000_100)
            .unwrap(),
        "poDxNVGR4Nq4duTTsQP6zckA2BM1HGjhNbekzWcsJEw"
    );
    assert_eq!(
        k.sign(ContentRoute::File, &w, "sub/ünï.png", 1_700_000_100)
            .unwrap(),
        "3_5OhOAaNB_EWEBp7F4YZE0kvZwGgTjI3Ik3h8jm90g"
    );
}

#[test]
fn a_signature_opens_only_the_route_wiki_path_and_expiry_it_was_made_for() {
    let k = key(SECRET);
    let w = wiki(WIKI);
    let now = 1_700_000_000;
    let exp = expiry_at(now);
    let sig = k.sign(ContentRoute::File, &w, "tray.png", exp).unwrap();
    let check =
        |route, w: &WikiId, path: &str, exp: u64, sig: &str| k.check(now, route, w, path, exp, sig);
    assert_eq!(
        check(ContentRoute::File, &w, "tray.png", exp, &sig),
        ContentStanding::Valid
    );
    // The same signature for the page's source of the same name.
    assert_eq!(
        check(ContentRoute::Raw, &w, "tray.png", exp, &sig),
        ContentStanding::Wrong,
        "the route is signed"
    );
    assert_eq!(
        check(
            ContentRoute::File,
            &wiki("019a0000-0000-7000-8000-000000000002"),
            "tray.png",
            exp,
            &sig
        ),
        ContentStanding::Wrong,
        "the wiki is signed"
    );
    assert_eq!(
        check(ContentRoute::File, &w, "tray.PNG", exp, &sig),
        ContentStanding::Wrong,
        "the path is signed"
    );
    assert_eq!(
        check(ContentRoute::File, &w, "tray.png", exp + 300, &sig),
        ContentStanding::Wrong,
        "the expiry is signed: a later one cannot be asked for with the same signature"
    );
    assert_eq!(
        key(b"another-secret-0123456789").check(now, ContentRoute::File, &w, "tray.png", exp, &sig),
        ContentStanding::Wrong,
        "another secret"
    );
}

#[test]
fn the_lengths_make_the_fields_unambiguous() {
    // Without lengths, ("ab", "c") and ("a", "bc") would be the same bytes. Here the path and the expiry digits cannot trade a character.
    let k = key(SECRET);
    let w = wiki(WIKI);
    let a = k.sign(ContentRoute::File, &w, "x1", 700).unwrap();
    let b = k.sign(ContentRoute::File, &w, "x", 1700).unwrap();
    assert_ne!(a, b);
}

#[test]
fn a_verified_signature_is_expired_at_its_expiry_and_a_wrong_one_is_never_told_so() {
    let k = key(SECRET);
    let w = wiki(WIKI);
    let exp = 1_700_000_100_u64;
    let sig = k.sign(ContentRoute::File, &w, "a.png", exp).unwrap();
    let at = |now: i64, sig: &str| k.check(now, ContentRoute::File, &w, "a.png", exp, sig);
    assert_eq!(at(1_700_000_099, &sig), ContentStanding::Valid);
    assert_eq!(
        at(1_700_000_100, &sig),
        ContentStanding::Expired,
        "at the expiry"
    );
    assert_eq!(at(1_700_009_999, &sig), ContentStanding::Expired);
    // An expired and wrong signature says nothing of being expired.
    let forged = k.sign(ContentRoute::File, &w, "b.png", exp).unwrap();
    assert_eq!(at(1_700_009_999, &forged), ContentStanding::Wrong);
    assert_eq!(at(1_700_009_999, ""), ContentStanding::Wrong);
}

#[test]
fn an_expiry_further_away_than_this_server_makes_is_wrong_though_it_verifies() {
    let k = key(SECRET);
    let w = wiki(WIKI);
    let now = 1_700_000_000_i64;
    let ahead = |secs: i64| u64::try_from(now + secs).unwrap();
    for (secs, standing) in [
        (MOST_AHEAD, ContentStanding::Valid),
        (MOST_AHEAD + 1, ContentStanding::Wrong),
        (86_400, ContentStanding::Wrong),
    ] {
        let exp = ahead(secs);
        let sig = k.sign(ContentRoute::File, &w, "a.png", exp).unwrap();
        assert_eq!(
            k.check(now, ContentRoute::File, &w, "a.png", exp, &sig),
            standing,
            "{secs} s ahead"
        );
    }
    // What this server writes is always inside the bound.
    for offset in 0..ROUND_SECS * 3 {
        let at = now + offset;
        let exp = i64::try_from(expiry_at(at)).unwrap();
        assert!(
            exp - at >= LIFETIME_SECS && exp - at < MOST_AHEAD,
            "{offset}"
        );
        assert_eq!(exp % ROUND_SECS, 0);
    }
}

#[test]
fn the_expiry_is_ten_minutes_ahead_rounded_up_to_five_minutes() {
    assert_eq!(
        expiry_at(1_700_000_100),
        1_700_000_700,
        "ahead 600 is 1700000700, a multiple of 300"
    );
    assert_eq!(expiry_at(1_700_000_101), 1_700_001_000);
    assert_eq!(expiry_at(1_700_000_399), 1_700_001_000);
    assert_eq!(expiry_at(1_700_000_400), 1_700_001_000);
    // One window, one address: every moment in it writes the same expiry.
    assert_eq!(expiry_at(1_700_000_101), expiry_at(1_700_000_400));
    assert_eq!(
        expiry_at(-5_000),
        0,
        "a clock before the epoch writes an expiry that is over"
    );
}

#[test]
fn a_signature_has_one_text_and_nothing_else_is_read() {
    let k = key(SECRET);
    let w = wiki(WIKI);
    let exp = 1_700_000_100_u64;
    let sig = k.sign(ContentRoute::File, &w, "tray.png", exp).unwrap();
    assert_eq!(sig.len(), 43);
    let at = |text: &str| k.check(1_700_000_000, ContentRoute::File, &w, "tray.png", exp, text);
    assert_eq!(at(&sig), ContentStanding::Valid);
    // Padding, a standard-alphabet spelling, a short or a long text, whitespace.
    assert_eq!(at(&format!("{sig}=")), ContentStanding::Wrong);
    assert_eq!(at(sig.get(..42).unwrap()), ContentStanding::Wrong);
    assert_eq!(at(&format!("{sig}A")), ContentStanding::Wrong);
    assert_eq!(
        at(&format!(" {}", sig.get(..42).unwrap())),
        ContentStanding::Wrong
    );
    assert_eq!(
        at(&sig.replace('-', "+").replace('_', "/")),
        ContentStanding::Wrong
    );
    // The last character carries two spare bits: a text that sets one decodes to the same bytes and is still not this signature's text.
    let last = sig.chars().last().unwrap();
    let index = ALPHABET
        .iter()
        .position(|a| char::from(*a) == last)
        .unwrap();
    let spare_set = char::from(*ALPHABET.get(index | 1).unwrap());
    let altered = format!("{}{spare_set}", sig.get(..42).unwrap());
    assert_ne!(altered, sig);
    assert_eq!(at(&altered), ContentStanding::Wrong);
}

#[test]
fn the_text_form_is_rfc_4648_base64url_without_padding() {
    // RFC 4648 §10's vectors, in the URL-safe alphabet and unpadded.
    for (bytes, text) in [
        (&b""[..], ""),
        (b"f", "Zg"),
        (b"fo", "Zm8"),
        (b"foo", "Zm9v"),
        (b"foob", "Zm9vYg"),
        (b"fooba", "Zm9vYmE"),
        (b"foobar", "Zm9vYmFy"),
        (&[0xfb, 0xff, 0xbf][..], "-_-_"),
    ] {
        assert_eq!(base64url(bytes), text);
    }
    let bytes: [u8; 32] = std::array::from_fn(|i| u8::try_from(i * 8 + 3).unwrap());
    assert_eq!(from_base64url(&base64url(&bytes)), Some(bytes));
}

#[test]
fn the_secret_is_read_by_the_key_stores_rules_and_nothing_prints_the_key() {
    let dir = std::env::temp_dir().join(format!("inklkunn-content-address-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("secret");
    // A line break is not part of the secret (an editor adds one).
    std::fs::write(&file, "content-test-secret-0123456789\n").unwrap();
    let opened = ContentAddressKey::open(&file).expect("the file opens");
    let w = wiki(WIKI);
    assert_eq!(
        opened.sign(ContentRoute::File, &w, "tray.png", 1_700_000_100),
        key(SECRET).sign(ContentRoute::File, &w, "tray.png", 1_700_000_100)
    );
    assert_eq!(format!("{opened:?}"), "ContentAddressKey(..)");
    // Too short, not a file, not absolute: refused, and the text never holds the content.
    std::fs::write(&file, "short").unwrap();
    let refused = ContentAddressKey::open(&file).unwrap_err().to_string();
    assert!(refused.contains("shorter than 16"), "{refused}");
    assert!(ContentAddressKey::open(&dir).is_err());
    assert!(ContentAddressKey::open(Path::new("relative")).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_key_is_not_the_backups_nor_the_secret() {
    // The same secret under another label is another key: a backup's tag is no address signature, and the secret itself is not the key.
    let secret = Secret::from_bytes(SECRET).unwrap();
    let ours = ContentAddressKey::derive(secret.as_bytes()).unwrap();
    assert_ne!(ours.key.as_slice(), SECRET);
    let mut other = keyed(secret.as_bytes()).unwrap();
    other.update(b"inklkunn backup v1");
    assert_ne!(
        other.finalize().into_bytes().as_slice(),
        ours.key.as_slice()
    );
}

#[test]
fn a_signature_is_compared_by_the_macs_own_constant_time_check_and_never_by_hand() {
    // A comparison by hand (`==` on the bytes of a tag) answers the same and is not constant time, so no test of behaviour can tell it from
    // the real check: the source is read instead. `check` holds `verify_slice` and neither a second finalize nor an equality.
    let source = include_str!("../content_address.rs");
    let start = source.find("pub fn check(").expect("the check");
    let end = source.get(start..).unwrap().find("\n}\n").expect("its end") + start;
    let body = source.get(start..end).unwrap();
    assert!(body.contains(".verify_slice("), "{body}");
    assert!(!body.contains("finalize"), "{body}");
    assert!(!body.contains("=="), "{body}");
    assert!(!body.contains("!="), "{body}");
    assert_eq!(source.matches(".verify_slice(").count(), 1);
}
