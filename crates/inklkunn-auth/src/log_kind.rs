//! What kind of failure an authentication error is, as one of the program's own words for a log line (RFC 012 D-7).
//!
//! **Chosen by the variant, never from the error's text**: a backend's message can carry a store's path or a sign-in name.

use crate::authenticator::ConfirmError;
use crate::error::AuthError;

impl AuthError {
    /// The failure as a log word (`auth.busy`, `auth.backend`, ...).
    pub const fn log_kind(&self) -> &'static str {
        match self {
            AuthError::BadCredentials => "auth.bad-credentials",
            AuthError::Locked { .. } => "auth.locked",
            AuthError::Busy => "auth.busy",
            AuthError::Misconfigured(_) => "auth.misconfigured",
            AuthError::Backend(_) => "auth.backend",
        }
    }
}

impl ConfirmError {
    /// The failure as a log word: the authentication's, or `auth.sign-in-again`.
    pub const fn log_kind(&self) -> &'static str {
        match self {
            ConfirmError::Auth(e) => e.log_kind(),
            ConfirmError::SignInAgain => "auth.sign-in-again",
        }
    }
}

#[cfg(test)]
mod tests;
