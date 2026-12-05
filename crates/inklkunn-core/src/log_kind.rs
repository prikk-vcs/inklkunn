//! What kind of failure a read or a proposal error is, as one of the program's own words for a log line (RFC 012 D-7).
//!
//! **Chosen by the variant, never from the error's text**: a cause can name a path, a title or prikk's own words. The words of a
//! storage or a store failure are theirs (`StorageError::log_kind`, `StoreError::log_kind`); the rest are named here.

use crate::proposal::ProposalError;
use crate::read::{Cause, ReadError};

impl Cause {
    /// The cause as a log word.
    pub const fn log_kind(&self) -> &'static str {
        match self {
            Cause::Storage(e) => e.log_kind(),
            Cause::CheckpointNotRecorded { .. } => "read.checkpoint-not-recorded",
            Cause::CheckpointUnavailable { .. } => "read.checkpoint-unavailable",
            Cause::IndexBounds(_) => "read.index-bounds",
            Cause::Scratch(_) => "read.scratch",
            Cause::Store(e) => e.log_kind(),
            Cause::ModerationNotConfigured => "read.moderation-not-configured",
        }
    }
}

impl ReadError {
    /// The error as a log word: for a read that could not be made now, its cause's.
    pub const fn log_kind(&self) -> &'static str {
        match self {
            ReadError::InvalidTitle(_) => "read.invalid-title",
            ReadError::NoSuchView(_) => "read.no-such-view",
            ReadError::PageUnreadable(_) => "read.page-unreadable",
            ReadError::CouldNotBeReadNow(cause) => cause.log_kind(),
            ReadError::NotCheckedYet => "read.not-checked-yet",
        }
    }
}

impl ProposalError {
    /// The error as a log word: the store's where it is the store's, else the refusal's name.
    pub const fn log_kind(&self) -> &'static str {
        match self {
            ProposalError::Store(e) => e.log_kind(),
            ProposalError::BaseUnavailable(_) => "proposal.base-unavailable",
            ProposalError::NotAllowed => "proposal.not-allowed",
            ProposalError::RulesUnreadable(_) => "proposal.rules-unreadable",
            ProposalError::FactsUnreadable { damaged: true } => "proposal.facts-damaged",
            ProposalError::FactsUnreadable { damaged: false } => "proposal.facts-unreadable",
            ProposalError::Restricted(_) => "proposal.restricted",
            ProposalError::NotFound => "proposal.not-found",
            ProposalError::NotInThisState { .. } => "proposal.not-in-this-state",
            ProposalError::Invalid(_) => "proposal.invalid",
            ProposalError::NamespaceMapped(_) => "proposal.namespace-mapped",
            ProposalError::GovernanceInvalid(_) => "proposal.governance-invalid",
            ProposalError::Quota(_) => "proposal.quota",
            ProposalError::OwnedKeys(_) => "proposal.owned-keys",
            ProposalError::OwnProposal => "proposal.own-proposal",
            ProposalError::AlreadyDecided => "proposal.already-decided",
            ProposalError::StaleRevision { .. } => "proposal.stale-revision",
            ProposalError::SupersederNotEligible { .. } => "proposal.superseder-not-eligible",
            ProposalError::Changed => "proposal.changed",
            ProposalError::NoSuchView(_) => "proposal.no-such-view",
        }
    }
}

#[cfg(test)]
mod tests;
