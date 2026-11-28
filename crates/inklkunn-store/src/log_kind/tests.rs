use crate::StoreError;

/// The variants that carry a person's words (a sign-in name, a slug) or a backend's message give a kind that holds none of them.
#[test]
fn a_kind_never_holds_what_the_variant_carries() {
    let planted = "PLANTED-NAME";
    for (error, kind) in [
        (
            StoreError::LoginTaken(planted.to_owned()),
            "store.login-taken",
        ),
        (
            StoreError::SlugTaken(planted.to_owned()),
            "store.slug-taken",
        ),
        (StoreError::IdTaken(planted.to_owned()), "store.id-taken"),
        (
            StoreError::Backend(format!("/srv/{planted}/store.sqlite is locked")),
            "store.backend",
        ),
        (
            StoreError::MigrationRefused {
                version: 3,
                why: planted.to_owned(),
            },
            "store.migration-refused",
        ),
    ] {
        assert_eq!(error.log_kind(), kind);
        assert!(!error.log_kind().contains("PLANTED"));
    }
}
