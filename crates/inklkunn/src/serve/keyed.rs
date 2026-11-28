//! The acceptor of a server, asked first whether the wiki has its keys (RFC 012 D-6), and counted (RFC 012 D-8).
//!
//! **A wiki whose key records are missing cannot take a change into its history**: there is nothing to sign it with. Without this
//! the refusal would be the signer's, in an operator's words, as a general *could not be done now*. Here it is the one sentence a
//! contributor reads (*this wiki cannot take changes until the operator restores its keys*), and the operator's own sentence, with the
//! way back, is in `inklkunn status` and the log. Proposals and comments are not changes to the history, and are served as before.
//!
//! The question is whether the record's file is there, asked of the key directory each time (a record restored while the server runs
//! is seen at the next request). It is asked of a person who holds an account, and of no one else: an anonymous request reaches the
//! acceptor only by a path the handlers have refused already, and learns nothing from it.
//!
//! **The acceptances this server signs are counted here** (`status.json`), once each, whether they were new or a retry's.

use std::path::PathBuf;
use std::sync::Arc;

use inklkunn_core::acceptance::{ViewCreated, ViewFailure};
use inklkunn_core::views::ViewKind;
use inklkunn_core::{AcceptFailure, Accepted, Principal};
use inklkunn_store::{ProposalId, WikiRecord};
use inklkunn_web::Acceptor;

use crate::health::key_record_present;
use crate::status::file::count_acceptance;

/// An acceptor that checks the wiki's key record first and counts what it signs.
pub(crate) struct Keyed {
    inner: Arc<dyn Acceptor>,
    key_dir: PathBuf,
}

impl Keyed {
    /// `inner`, over the key records of `key_dir`.
    pub(crate) fn new(inner: Arc<dyn Acceptor>, key_dir: PathBuf) -> Self {
        Keyed { inner, key_dir }
    }

    /// Is this a refusal for want of keys: an account asking, and no record for the wiki?
    fn keys_missing(&self, principal: &Principal, wiki: &WikiRecord) -> bool {
        principal.account_id().is_some() && !key_record_present(&self.key_dir, &wiki.id)
    }
}

impl std::fmt::Debug for Keyed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Keyed")
    }
}

impl Acceptor for Keyed {
    fn accept(
        &self,
        principal: &Principal,
        wiki: &WikiRecord,
        id: &ProposalId,
        revision: u32,
    ) -> Result<Accepted, AcceptFailure> {
        if self.keys_missing(principal, wiki) {
            return Err(AcceptFailure::KeysMissing);
        }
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
        if self.keys_missing(principal, wiki) {
            return Err(ViewFailure::KeysMissing);
        }
        self.inner.create_view(principal, wiki, name, from, kind)
    }
}

#[cfg(test)]
mod tests;
