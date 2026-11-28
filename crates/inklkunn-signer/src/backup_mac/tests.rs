#![allow(clippy::expect_used, clippy::unwrap_used)]
//! The backup's authenticator: the derivation is the one RFC 012 D-2 says (checked against an independent computation, so a
//! change of encoding or label is a failure and not a quiet incompatibility), a tag is checked and nothing else passes, and the
//! secret is read by the key store's own rules.

use super::*;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn authenticator(secret: &[u8]) -> BackupAuthenticator {
    let secret = Secret::from_bytes(secret).expect("a usable secret");
    BackupAuthenticator::derive(secret.as_bytes()).expect("derived")
}

#[test]
fn the_tag_is_the_hmac_under_the_key_derived_with_the_label() {
    // Computed outside this crate: K = HMAC-SHA256(key = secret, message = "inklkunn backup v1"); tag = HMAC-SHA256(K, message).
    let a = authenticator(b"backup-test-secret-0123456789");
    assert_eq!(
        hex(&a.tag(b"the manifest bytes")),
        "1dbb03a9861d7db114d2ee98e556a88ea224391be158c3f72ff9ffda79133182"
    );
}

#[test]
fn a_tag_is_checked_and_a_changed_message_a_changed_tag_and_another_secret_fail() {
    let a = authenticator(b"backup-test-secret-0123456789");
    let tag = a.tag(b"the manifest bytes");
    assert!(a.verify(b"the manifest bytes", &tag));
    assert!(!a.verify(b"the manifest bytez", &tag), "a changed byte");
    let mut changed = tag;
    *changed.first_mut().unwrap() ^= 1;
    assert!(!a.verify(b"the manifest bytes", &changed), "a changed tag");
    assert!(
        !a.verify(b"the manifest bytes", tag.get(..31).unwrap()),
        "a short tag"
    );
    assert!(!a.verify(b"the manifest bytes", &[]), "no tag");
    let other = authenticator(b"a-different-secret-0123456789");
    assert!(!other.verify(b"the manifest bytes", &tag), "another secret");
}

#[test]
fn the_secret_is_read_by_the_key_stores_rules() {
    let dir = std::env::temp_dir().join(format!("inklkunn-backup-mac-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("secret");
    // A line break is not part of the secret (an editor adds one).
    std::fs::write(&file, "backup-test-secret-0123456789\n").unwrap();
    let a = BackupAuthenticator::open(&file).expect("the file opens");
    assert_eq!(
        a.tag(b"x"),
        authenticator(b"backup-test-secret-0123456789").tag(b"x")
    );
    // Too short, not a file, not absolute: refused, and the text never holds the content.
    std::fs::write(&file, "short").unwrap();
    let refused = BackupAuthenticator::open(&file).unwrap_err().to_string();
    assert!(refused.contains("shorter than 16"), "{refused}");
    assert!(!refused.contains("short\n"), "{refused}");
    assert!(BackupAuthenticator::open(&dir).is_err());
    assert!(BackupAuthenticator::open(Path::new("relative")).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nothing_prints_the_key() {
    let a = authenticator(b"backup-test-secret-0123456789");
    assert_eq!(format!("{a:?}"), "BackupAuthenticator(..)");
}
