use crate::authenticator::ConfirmError;
use crate::error::AuthError;

#[test]
fn a_kind_never_holds_a_backends_text() {
    let planted = AuthError::Backend("store backend: /srv/PLANTED/store.sqlite".to_owned());
    assert_eq!(planted.log_kind(), "auth.backend");
    assert_eq!(
        ConfirmError::Auth(planted).log_kind(),
        "auth.backend",
        "a confirmation is its cause's kind"
    );
    assert_eq!(ConfirmError::SignInAgain.log_kind(), "auth.sign-in-again");
    assert_eq!(AuthError::Locked { until: 5 }.log_kind(), "auth.locked");
    assert_eq!(AuthError::Busy.log_kind(), "auth.busy");
}
