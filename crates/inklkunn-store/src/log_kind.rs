//! What kind of failure a store error is, as one of the program's own words for a log line (RFC 012 D-7).
//!
//! **Chosen by the variant, never from the error's text**: `SlugTaken(slug)` and `LoginTaken(name)` carry a person's words, and a
//! backend's message can carry a path.

use crate::StoreError;

impl StoreError {
    /// The failure as a log word (`store.not-found`, `store.backend`, ...).
    pub const fn log_kind(&self) -> &'static str {
        match self {
            StoreError::NotFound => "store.not-found",
            StoreError::SlugTaken(_) => "store.slug-taken",
            StoreError::IdTaken(_) => "store.id-taken",
            StoreError::InvalidSlug(_) => "store.invalid-slug",
            StoreError::InvalidRequest(_) => "store.invalid-request",
            StoreError::AccountNotFound => "store.account-not-found",
            StoreError::AccountDeleted => "store.account-deleted",
            StoreError::LoginTaken(_) => "store.login-taken",
            StoreError::IdentityTaken => "store.identity-taken",
            StoreError::InvalidCredential => "store.invalid-credential",
            StoreError::SchemaVersion { .. } => "store.schema-version",
            StoreError::MigrationRefused { .. } => "store.migration-refused",
            StoreError::StateChanged => "store.state-changed",
            StoreError::AlreadyRecorded => "store.already-recorded",
            StoreError::InvitationUnusable => "store.invitation-unusable",
            StoreError::PlanChanged => "store.plan-changed",
            StoreError::UnderRemoval => "store.under-removal",
            StoreError::Backend(_) => "store.backend",
        }
    }
}

#[cfg(test)]
mod tests;
