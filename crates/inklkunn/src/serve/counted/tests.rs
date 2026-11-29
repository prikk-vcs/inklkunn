#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::atomic::{AtomicUsize, Ordering};

use inklkunn_core::{IdentityAuthority, Principal};
use inklkunn_store::{AccountId, DisplayName, NewWiki, Slug};

use super::*;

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

fn world() -> (WikiRecord, Arc<Inner>, Counted) {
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
    let counted = Counted::new(inner.clone());
    (wiki, inner, counted)
}

fn person() -> Principal {
    Principal::session(&IdentityAuthority::for_tests(), AccountId::new())
}

/// The wrapper asks no question of its own: an account's request goes straight to the acceptor, whatever the key directory holds
/// (the keys' question is the acceptor's, after the authorization: N-14), and the acceptor's refusal is the answer, unchanged.
#[test]
fn the_wrapper_asks_nothing_of_its_own_and_gives_the_acceptors_answer_unchanged() {
    let (wiki, inner, counted) = world();
    assert!(matches!(
        counted.accept(&person(), &wiki, &ProposalId::new(), 1),
        Err(AcceptFailure::NotAllowed)
    ));
    assert!(matches!(
        counted.create_view(&person(), &wiki, "draft", None, ViewKind::Experimental),
        Err(ViewFailure::NotAllowed)
    ));
    assert!(matches!(
        counted.accept(&Principal::Anonymous, &wiki, &ProposalId::new(), 1),
        Err(AcceptFailure::NotAllowed)
    ));
    assert_eq!(inner.asked.load(Ordering::SeqCst), 3);
}

/// What the wrapper does not own is the inner acceptor's: whether it signs at all.
#[test]
fn whether_it_can_sign_is_the_inner_acceptors_word() {
    let (_, _, counted) = world();
    assert!(counted.is_configured());
}
