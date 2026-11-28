use inklkunn_prikk::StorageError;
use inklkunn_store::StoreError;

use crate::proposal::ProposalError;
use crate::read::{Cause, ReadError};

/// A cause that carries prikk's words, a path or a title gives a kind that holds none of them, and a read that could not be made
/// now is its cause's kind.
#[test]
fn a_read_is_its_causes_kind_and_never_its_text() {
    let planted = "/srv/PLANTED/page title";
    let refused = StorageError::Refused {
        verb: "show",
        message: planted.to_owned(),
        kind: None,
        reason: None,
    };
    for (error, kind) in [
        (
            ReadError::CouldNotBeReadNow(Cause::Storage(refused)),
            "prikk.refused",
        ),
        (
            ReadError::CouldNotBeReadNow(Cause::Scratch(planted.to_owned())),
            "read.scratch",
        ),
        (
            ReadError::CouldNotBeReadNow(Cause::IndexBounds(planted.to_owned())),
            "read.index-bounds",
        ),
        (
            ReadError::CouldNotBeReadNow(Cause::Store(StoreError::Backend(planted.to_owned()))),
            "store.backend",
        ),
        (
            ReadError::NoSuchView(planted.to_owned()),
            "read.no-such-view",
        ),
        (ReadError::NotCheckedYet, "read.not-checked-yet"),
    ] {
        assert_eq!(error.log_kind(), kind);
        assert!(!kind.contains("PLANTED"));
    }
}

#[test]
fn a_proposal_error_is_its_variant_and_a_stores_failure_is_the_stores() {
    assert_eq!(
        ProposalError::BaseUnavailable("/srv/PLANTED".to_owned()).log_kind(),
        "proposal.base-unavailable"
    );
    assert_eq!(
        ProposalError::Store(StoreError::LoginTaken("PLANTED".to_owned())).log_kind(),
        "store.login-taken"
    );
    assert_eq!(ProposalError::NotFound.log_kind(), "proposal.not-found");
}
