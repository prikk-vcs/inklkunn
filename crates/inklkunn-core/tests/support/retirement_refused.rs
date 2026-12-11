//! A key retirement on prikk 0.66.0 and later (maintenance P66-3, P66-4): refused before anything is written, because
//! that prikk writes nothing on history a key taken out of the repository's trust signed. **Transitional, deleted by
//! 0.8.0's floor move (P-3).**
//!
//! Every test of a retirement asks [`refused_here`] first. On a prikk that still writes such history it says no, and the
//! test runs the whole retirement (CI's floor run); on 0.66.0 and later it asserts the refusal, whole, and that nothing
//! changed, and the test ends there: what it tests after a retirement cannot happen on that prikk.
// Each test crate uses some of these.
#![allow(dead_code)]

use std::path::Path;

use inklkunn_signer::{KeyAuthority, OldKey, Signer, SignerError};
use inklkunn_store::WikiId;

/// Does `prikk` (the binary the signer runs) refuse a key retirement? Where it does, the refusal is asserted on this
/// wiki: a rotation that is to retire the old key is refused with P66-3's words, and the keys, the superseded keys, the
/// repository's trust and the retirement state are as they were.
pub fn refused_here(signer: &Signer, wiki: &WikiId, repo: &Path, prikk: &Path) -> bool {
    let refused = signer.retirement_refused_here(repo).is_some();
    crate::prikk_probes::assert_retirement_refusal_matches(prikk, refused);
    if !refused {
        return false;
    }
    let keys = signer.key_status(wiki).expect("the key status is read");
    let superseded = signer
        .superseded_keys(wiki)
        .expect("the superseded keys are read");
    let trusted = signer
        .trusted_maintainer_ids(repo)
        .expect("the trust list is read");
    let unfinished = signer
        .unfinished_retirement(wiki)
        .expect("the state is read");
    let r = signer.rotate_keys(&KeyAuthority::for_tests(), repo, OldKey::Retire);
    let Err(SignerError::Refused(why)) = &r else {
        panic!("a retirement on a prikk that refuses it was not refused: {r:?}");
    };
    assert_words(why);
    assert_eq!(signer.key_status(wiki).unwrap(), keys, "no key was made");
    assert_eq!(signer.superseded_keys(wiki).unwrap(), superseded);
    assert_eq!(
        signer.trusted_maintainer_ids(repo).unwrap(),
        trusted,
        "nothing was adopted or removed"
    );
    assert_eq!(signer.unfinished_retirement(wiki).unwrap(), unfinished);
    true
}

/// P66-3's words: what is refused and why, the prikk that retires and still writes this wiki, and that nothing changed;
/// never prikk's own advice.
pub fn assert_words(why: &str) {
    assert!(
        why.starts_with("a key retirement needs a prikk below 0.66.0 until inklkunn 0.8.0: prikk 0.66.0 and later write nothing on history a retired key signed, so retiring one now would stop every change to this wiki, and "),
        "{why}"
    );
    assert!(
        why.contains("To retire a key, run prikk 0.")
            && why.contains(" to 0.65.x for this server (docs/KEYS.md, the retirement section)"),
        "{why}"
    );
    assert!(why.ends_with("; nothing was changed"), "{why}");
    for never in [
        "trust maintainer add",
        "maintainer retire",
        "format upgrade",
        "add it back",
    ] {
        assert!(!why.contains(never), "{never}: {why}");
    }
}
