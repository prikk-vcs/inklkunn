//! The acceptor of a server, with the acceptances it signs counted (RFC 012 D-8).
//!
//! **The acceptances this server signs are counted here** (`status.json`), once each, whether they were new or a retry's.
//!
//! **The question of the wiki's keys is not asked here.** A wiki whose key records are missing cannot take a change into its history
//! (RFC 012 D-6), and the refusal is the one sentence a contributor reads (*this wiki cannot take changes until the person who runs it
//! restores its keys*); but it is the acceptor's to give, **after the act's authorization**
//! ([`inklkunn_core::ProposalAcceptor::with_keys_check`], built in `acceptor.rs` over `health::key_record_present`). Asked before the
//! authorization, as it was, it told an account that may not accept something a sound wiki would not tell it (N-14). The operator's own
//! sentence, with the way back, is in `inklkunn status` and the log. Proposals and comments are not changes to the history, and are
//! served as before.

use std::sync::Arc;

use inklkunn_core::acceptance::{ViewCreated, ViewFailure};
use inklkunn_core::views::ViewKind;
use inklkunn_core::{AcceptFailure, Accepted, Principal};
use inklkunn_store::{ProposalId, WikiRecord};
use inklkunn_web::Acceptor;

use crate::status::file::count_acceptance;

/// An acceptor that counts what it signs.
pub(crate) struct Counted {
    inner: Arc<dyn Acceptor>,
}

impl Counted {
    /// `inner`, counted.
    pub(crate) fn new(inner: Arc<dyn Acceptor>) -> Self {
        Counted { inner }
    }
}

impl std::fmt::Debug for Counted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Counted")
    }
}

impl Acceptor for Counted {
    fn accept(
        &self,
        principal: &Principal,
        wiki: &WikiRecord,
        id: &ProposalId,
        revision: u32,
    ) -> Result<Accepted, AcceptFailure> {
        let answer = self.inner.accept(principal, wiki, id, revision);
        if matches!(answer, Ok(Accepted::Signed(_))) {
            count_acceptance();
        }
        answer
    }

    fn is_configured(&self) -> bool {
        self.inner.is_configured()
    }

    fn create_view(
        &self,
        principal: &Principal,
        wiki: &WikiRecord,
        name: &str,
        from: Option<&str>,
        kind: ViewKind,
    ) -> Result<ViewCreated, ViewFailure> {
        self.inner.create_view(principal, wiki, name, from, kind)
    }
}

#[cfg(test)]
mod tests;
