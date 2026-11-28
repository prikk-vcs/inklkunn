#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::atomic::{AtomicUsize, Ordering};

use inklkunn_core::{IdentityAuthority, Principal};
use inklkunn_store::{AccountId, DisplayName, NewWiki, Slug};

use super::*;
use crate::backup::archive::KEY_SUFFIX;

/// An acceptor that counts how often it was asked and answers `NotAllowed` (it needs no history to show what the wrapper does).
struct Inner {
    asked: AtomicUsize,
}

impl Acceptor for Inner {
    fn accept(
        &self,
        _: &Principal,
        _: &WikiRecord,
        _: &ProposalId,
        _: u32,
    ) -> Result<Accepted, AcceptFailure> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Err(AcceptFailure::NotAllowed)
    }

    fn create_view(
        &self,
        _: &Principal,
        _: &WikiRecord,
        _: &str,
        _: Option<&str>,
        _: ViewKind,
    ) -> Result<ViewCreated, ViewFailure> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Err(ViewFailure::NotAllowed)
    }
}

fn world(tag: &str) -> (PathBuf, WikiRecord, Arc<Inner>, Keyed) {
    let keys = std::env::temp_dir().join(format!("inklkunn-keyed-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&keys);
    let wiki = WikiRecord::from_new(
        inklkunn_store::WikiId::new(),
        NewWiki::new(
            Slug::new("handbook").unwrap(),
            DisplayName::new("Handbook").unwrap(),
        ),
        0,
    )
    .unwrap();
    let inner = Arc::new(Inner {
        asked: AtomicUsize::new(0),
    });
    let keyed = Keyed::new(inner.clone(), keys.clone());
    (keys, wiki, inner, keyed)
}

fn person() -> Principal {
    Principal::session(&IdentityAuthority::for_tests(), AccountId::new())
}

fn accept(keyed: &Keyed, who: &Principal, wiki: &WikiRecord) -> Result<Accepted, AcceptFailure> {
    keyed.accept(who, wiki, &ProposalId::new(), 1)
}

fn view(keyed: &Keyed, who: &Principal, wiki: &WikiRecord) -> Result<ViewCreated, ViewFailure> {
    keyed.create_view(who, wiki, "draft", None, ViewKind::Experimental)
}

/// A wiki without its key records cannot take an acceptance or a view: the contributor's refusal, and the signer is never asked.
#[test]
fn a_wiki_without_its_key_records_refuses_a_change_before_the_signer_is_asked() {
    let (keys, wiki, inner, keyed) = world("refuses");
    assert!(matches!(
        accept(&keyed, &person(), &wiki),
        Err(AcceptFailure::KeysMissing)
    ));
    assert!(matches!(
        view(&keyed, &person(), &wiki),
        Err(ViewFailure::KeysMissing)
    ));
    assert_eq!(inner.asked.load(Ordering::SeqCst), 0);
    // The records back (restored while the server runs): the next request is the signer's again.
    std::fs::create_dir_all(&keys).unwrap();
    std::fs::write(keys.join(format!("{}{KEY_SUFFIX}", wiki.id)), b"{}").unwrap();
    assert!(matches!(
        accept(&keyed, &person(), &wiki),
        Err(AcceptFailure::NotAllowed)
    ));
    assert!(matches!(
        view(&keyed, &person(), &wiki),
        Err(ViewFailure::NotAllowed)
    ));
    assert_eq!(inner.asked.load(Ordering::SeqCst), 2);
    let _ = std::fs::remove_dir_all(&keys);
}

/// The other wikis of the server are not held back by one that lost its keys: a record per wiki.
#[test]
fn only_the_wiki_that_lost_its_keys_is_refused() {
    let (keys, lost, inner, keyed) = world("only");
    let kept = WikiRecord::from_new(
        inklkunn_store::WikiId::new(),
        NewWiki::new(
            Slug::new("notes").unwrap(),
            DisplayName::new("Notes").unwrap(),
        ),
        0,
    )
    .unwrap();
    std::fs::create_dir_all(&keys).unwrap();
    std::fs::write(keys.join(format!("{}{KEY_SUFFIX}", kept.id)), b"{}").unwrap();
    assert!(matches!(
        accept(&keyed, &person(), &lost),
        Err(AcceptFailure::KeysMissing)
    ));
    assert!(matches!(
        accept(&keyed, &person(), &kept),
        Err(AcceptFailure::NotAllowed)
    ));
    assert_eq!(inner.asked.load(Ordering::SeqCst), 1);
    let _ = std::fs::remove_dir_all(&keys);
}

/// Who holds no account learns nothing of the keys: the request goes on to the acceptor, which refuses it as it always did.
#[test]
fn a_request_with_no_account_is_not_told_about_keys() {
    let (keys, wiki, inner, keyed) = world("anonymous");
    assert!(matches!(
        accept(&keyed, &Principal::Anonymous, &wiki),
        Err(AcceptFailure::NotAllowed)
    ));
    assert_eq!(inner.asked.load(Ordering::SeqCst), 1);
    let _ = std::fs::remove_dir_all(&keys);
}

/// What the wrapper does not own is the inner acceptor's: whether it signs at all.
#[test]
fn whether_it_can_sign_is_the_inner_acceptors_word() {
    let (_, _, _, keyed) = world("configured");
    assert!(keyed.is_configured());
}
