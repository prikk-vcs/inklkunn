//! Creating an alternative view (RFC 005 part 2 D-9; RFC 002 D-4's second signer operation; internal design SGN-4,
//! WR-8; handoff 005 K-T8): **the same path as an acceptance, with its own record.**
//!
//! [`ProposalAcceptor::create_view`] does, in order:
//!
//! 0. `authorize(_, create-view, view)` **first**, before the lease, and the name is checked (a new view's name is
//!    [`views::new_name`], never changed or tidied).
//! 1. The wiki's write lease ([`Purpose::View`]), then the guard against an unfinished earlier act: a wiki that
//!    *needs recovery* refuses it, and so does one with a view creation that never ended (a holder that died in the
//!    middle of one may have left the ref half published: handoff 005 K4).
//! 2. The wiki's views are read **now**, from prikk, never from a held answer. The view to fork from must be open,
//!    the name free (compared without regard to case), and the wiki under [`views::MAX_VIEWS`].
//! 3. **The act is recorded** (name, the view it forks from, that view's tip, the kind, who) before the signer is
//!    asked. The signer reads it back through [`StoreLedger`](super::StoreLedger) and refuses unless it names this
//!    wiki, view and ref: a web handler cannot hand it a fact of its own (INV-4).
//! 4. `Accept::create_view`, inside the lease. An unfinished key retirement pauses it as it pauses a seal (W1: a
//!    new view is a new ref in a history the retirement recorded the views of).
//! 5. The answer is settled from prikk, not guessed: **if the view is listed and prikk said its call finished, the
//!    act created it**; if it is not listed, the act failed with a fixed word; if it is listed and prikk did not say
//!    so, the ref may be half published, and the act stays open and the wiki is flagged. The end is recorded once,
//!    the wiki's caches are forgotten, the lease is released.
//!
//! **A view creation is a recoverable act** (K4). It seals nothing and writes no block, but prikk's `branch create`
//! publishes the ref in two writes, and killed between them it leaves the pointer ahead of the ref log: the view is
//! *listed*, `verify` fails, and every other publication refuses until `prikk ref complete` finishes it. So the act
//! is never settled from the listing alone: [`Recovery`](crate::Recovery) reads the act, the listing and `doctor`,
//! and ends it as created (the view is there and nothing is unfinished), completes the publication prikk itself
//! recommends and then ends it, ends it as failed (nothing is there and nothing is unfinished), or stops.

use inklkunn_signer::accept::{AcceptError, ViewCreationAct};
use inklkunn_store::{
    RecoveryReason, StoreError, ViewActEnd, ViewActId, ViewActOutcome, ViewActRecord, ViewKind,
    WikiRecord,
};

use super::shared::{self, Blocked, TipError};
use super::{ProposalAcceptor, words};
use crate::authorize::{Action, Principal, Resource, RestrictionNotice};
use crate::lease::{Busy, LeaseError, Purpose};
use crate::views::{self, MAX_VIEWS, NameFault};

/// A view that was created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewCreated {
    /// The record of the act.
    pub act: ViewActId,
    /// The new view's short name.
    pub name: String,
    /// The short name of the view it was forked from.
    pub forked_from: String,
    /// A temporary directory of decrypted seeds could not be removed (the view **is** created).
    pub seeds_left: bool,
}

/// Why a view was not created. Each variant says what state things are in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewFailure {
    /// *Not allowed*. Nothing was done.
    NotAllowed,
    /// **The person is restricted** in this wiki, and without the restriction they could have created a view (RFC 006 D-7):
    /// the reason and the end. Nothing was done.
    Restricted(RestrictionNotice),
    /// This server's records do not keep a view's creation (its store cannot hold the act the signer is bound
    /// to), so it does not take the first step. Nothing was done.
    NotKept,
    /// The name is not one a new view may have. Nothing was done.
    InvalidName(NameFault),
    /// The view to fork from is not one of the wiki's open views. Nothing was done.
    NoSuchSource,
    /// A view of that name is there (names are compared without regard to case). Nothing was done.
    NameTaken,
    /// The wiki already has as many open views as it may. Nothing was done.
    TooMany {
        /// The bound.
        bound: usize,
    },
    /// *The wiki is busy*, with how many acts are ahead and about how long. Nothing was done.
    Busy(Busy),
    /// *The wiki needs recovery*: it refuses writes until recovery has looked. Nothing was done by this call.
    NeedsRecovery(inklkunn_store::RecoveryFlag),
    /// The wiki's key records are missing (RFC 012 D-6): there is nothing to sign the view's creation with. Nothing was created.
    KeysMissing,
    /// A change to the wiki's keys was begun and is not finished: the signer makes nothing new until the person who
    /// runs the wiki finishes it. Nothing was created; the act is recorded as failed.
    RetirementUnfinished(String),
    /// Failed: prikk or the signer refused, and the view is not there. The act is recorded as failed with `word`.
    Failed {
        /// The act.
        act: ViewActId,
        /// The fixed word ([`words`]).
        word: &'static str,
        /// What happened, for operators.
        detail: String,
    },
    /// The repository, the lease or the records could not be had before anything was created. Nothing was done.
    Unavailable(String),
    /// The signer was asked and it is not known whether the creation finished: the wiki's views could not be read
    /// afterwards, or the view is listed and prikk did not say its call finished (the ref may be half published).
    /// The act stays open, and the wiki is flagged *needs recovery* at once (the first case: at the next write);
    /// recovery settles it from every witness (handoff 005 K4).
    Uncertain(String),
    /// A store failed (the text is for operators).
    Store(StoreError),
}

impl std::fmt::Display for ViewFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ViewFailure::NotAllowed => write!(f, "not allowed"),
            ViewFailure::Restricted(notice) => {
                write!(f, "restricted until {}: {}", notice.until, notice.reason)
            }
            ViewFailure::NotKept => write!(f, "this server keeps no record of a view's creation"),
            ViewFailure::InvalidName(why) => write!(f, "the name is not a view's: {why:?}"),
            ViewFailure::NoSuchSource => write!(f, "the view to fork from is not an open view"),
            ViewFailure::NameTaken => write!(f, "a view of that name is there"),
            ViewFailure::TooMany { bound } => {
                write!(f, "the wiki already has {bound} open views")
            }
            ViewFailure::Busy(b) => write!(
                f,
                "the wiki is busy ({} ahead, about {} s)",
                b.depth,
                b.estimate.as_secs()
            ),
            ViewFailure::NeedsRecovery(flag) => {
                write!(f, "the wiki needs recovery ({})", flag.reason.as_str())
            }
            ViewFailure::RetirementUnfinished(m) => write!(f, "refused, nothing created: {m}"),
            ViewFailure::Failed { word, detail, .. } => {
                write!(f, "failed ({word}); nothing was created: {detail}")
            }
            ViewFailure::Unavailable(why) => write!(f, "could not be done now: {why}"),
            ViewFailure::KeysMissing => write!(f, "the wiki's key records are missing"),
            ViewFailure::Uncertain(why) => {
                write!(f, "the view may or may not have been created: {why}")
            }
            ViewFailure::Store(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ViewFailure {}

impl ViewFailure {
    /// **A permanent removal of the wiki is under way** (RFC 013 D-11), as the store said it: nothing was changed.
    pub const fn is_maintenance(&self) -> bool {
        matches!(self, ViewFailure::Store(StoreError::UnderRemoval))
    }
}

impl From<StoreError> for ViewFailure {
    fn from(e: StoreError) -> Self {
        ViewFailure::Store(e)
    }
}

impl ProposalAcceptor {
    /// Create the alternative view `name`, forked from the view `from` (the wiki's default view when `None`; short
    /// names, `draft` for `heads/draft`), of this `kind`, as `principal`. Blocks the calling thread (the lease
    /// waits its turn; prikk and the signer are asked); an async caller runs it on a blocking thread.
    pub fn create_view(
        &self,
        principal: &Principal,
        wiki: &WikiRecord,
        name: &str,
        from: Option<&str>,
        kind: ViewKind,
    ) -> Result<ViewCreated, ViewFailure> {
        let p = &self.parts;
        // 0. The name, first of all: a pure check of what was typed (nothing is read, nothing is recorded), so that a name
        //    that is not one never enters a resource or the audit trail (handoff 005 K12). Then authorization: before the
        //    lease, before anything is read.
        let name = views::new_name(name).map_err(ViewFailure::InvalidName)?;
        let resource = Resource::View {
            wiki: wiki.id.clone(),
            name: format!("heads/{name}"),
        };
        let creator = match principal.account_id() {
            Some(account)
                if p.proposals
                    .authorizes(principal, Action::CreateView, &resource) =>
            {
                account.clone()
            }
            _ => {
                return Err(p
                    .proposals
                    .restriction_in(principal, Action::CreateView, &resource)
                    .map_or(ViewFailure::NotAllowed, ViewFailure::Restricted));
            }
        };
        // Only an account that may create a view learns that the wiki has no keys to sign with (RFC 012 D-6).
        if self.lacks_keys(wiki) {
            return Err(ViewFailure::KeysMissing);
        }
        if !p.acts.keeps_view_acts() {
            return Err(ViewFailure::NotKept);
        }
        let from = from.map_or_else(|| views::short_name(&wiki.default_view), |f| f);

        // 1. The lease, and the guard against an unfinished earlier act.
        let lease = p
            .leases
            .acquire(&wiki.id, Purpose::View, None)
            .map_err(|e| match e {
                LeaseError::Busy(busy) => ViewFailure::Busy(busy),
                LeaseError::Unavailable(why) => ViewFailure::Unavailable(why),
            })?;
        shared::recovery_guard(&*p.acts, &*p.acceptances, wiki, &lease, (self.clock)()).map_err(
            |b| match b {
                Blocked::Flagged(flag) => ViewFailure::NeedsRecovery(flag),
                Blocked::Unavailable(why) => ViewFailure::Unavailable(why),
                Blocked::Store(e) => ViewFailure::Store(e),
            },
        )?;

        // 2. The views as prikk says they are now, then the checks. (An earlier creation that never ended is not
        //    settled here from the listing: the guard above flagged the wiki, and recovery settles it from every
        //    witness, a half-published ref included: handoff 005 K4.)
        let repo = p.layout.repo_dir(&wiki.id);
        let listed = listed_views(self, wiki)?;
        let source = format!("heads/{from}");
        let wanted = format!("heads/{name}");
        // A name that any view has is taken, **a closed view's too**: prikk makes no branch of a closed one's name
        // again, and compares names without regard to case (K12).
        if listed.iter().any(|v| v.name.eq_ignore_ascii_case(&wanted)) {
            return Err(ViewFailure::NameTaken);
        }
        if listed.iter().filter(|v| !v.closed).count() >= MAX_VIEWS {
            return Err(ViewFailure::TooMany { bound: MAX_VIEWS });
        }
        let from_block = shared::tip_block(&*p.storage, &repo, &source).map_err(|e| match e {
            TipError::NoSuchView => ViewFailure::NoSuchSource,
            TipError::Unavailable(why) => ViewFailure::Unavailable(why),
        })?;

        // 3. The record of the act, before the signer is asked.
        let act = ViewActRecord {
            id: ViewActId::new(),
            wiki: wiki.id.clone(),
            name: name.to_owned(),
            forked_from: from.to_owned(),
            from_block,
            kind,
            created_by: creator,
            created_at: (self.clock)(),
        };
        // A name held by an act that stands but is not among the open views belongs to a view that was closed: it is
        // taken, and stays so (prikk does not make a closed branch's name again either).
        p.acts.begin_view_act(&act).map_err(|e| match e {
            StoreError::AlreadyRecorded => ViewFailure::NameTaken,
            other => ViewFailure::Store(other),
        })?;

        // 4. The signer, on this thread, inside the lease.
        let answer = {
            let _scope = lease.scope();
            p.signer.create_view(
                &wiki.id,
                &wanted,
                &source,
                &ViewCreationAct::new(act.id.as_str()),
            )
        };

        // 5. Settled from the repository, not from the answer: the view is listed or it is not. But a listed view is
        //    created only when prikk said its call finished: a `branch create` that failed after it published the
        //    ref's pointer lists the view and leaves the ref half published (`verify` fails, every later publication
        //    refuses: prikk RFC 165 R3, handoff 005 K4). Then the act stays open, the wiki is flagged, and recovery
        //    reads every witness and finishes it or stops. If prikk cannot be asked now the act stays open too, and
        //    the caller is told it could not be done now.
        let seeds_left = matches!(answer, Err(AcceptError::SeedsNotRemoved { .. }));
        let completed = answer.is_ok() || seeds_left;
        let word = failed_word(&answer);
        let created = match listed_views(self, wiki) {
            Ok(now) => now.iter().any(|v| v.name == wanted),
            Err(ViewFailure::Unavailable(why)) => return Err(ViewFailure::Uncertain(why)),
            Err(other) => return Err(other),
        };
        if created && !completed {
            let flagged = shared::flag(
                &*p.acts,
                wiki,
                RecoveryReason::Interrupted,
                Some(act.id.to_string()),
                (self.clock)(),
            );
            p.reads.forget_wiki(wiki);
            return Err(ViewFailure::Uncertain(format!(
                "the view is listed and prikk did not say its creation finished ({}); the act stays open and the wiki is {} for recovery",
                answer.err().map_or_else(String::new, |e| e.to_string()),
                if flagged { "flagged" } else { "to be flagged" }
            )));
        }
        // A lost end is not lost: the act is open, the view is there or not, and the guard flags the wiki at the next
        // write, so that recovery settles it.
        let _ = p.acts.finish_view_act(&ViewActEnd {
            act: act.id.clone(),
            outcome: if created {
                ViewActOutcome::Created
            } else {
                ViewActOutcome::Failed {
                    word: word.to_owned(),
                }
            },
            at: (self.clock)(),
        });
        p.reads.forget_wiki(wiki);
        if created {
            return Ok(ViewCreated {
                act: act.id,
                name: name.to_owned(),
                forked_from: from.to_owned(),
                seeds_left,
            });
        }
        Err(match answer {
            Err(AcceptError::RetirementUnfinished(sentence)) => {
                ViewFailure::RetirementUnfinished(sentence)
            }
            Err(AcceptError::Busy { .. }) => {
                ViewFailure::Unavailable("another process holds the wiki".to_owned())
            }
            Err(e) => ViewFailure::Failed {
                act: act.id,
                word,
                detail: e.to_string(),
            },
            // The signer said all was well and the view is not there: said as it is.
            Ok(()) => ViewFailure::Failed {
                act: act.id,
                word,
                detail: "the signer reported the view created and it is not among the views"
                    .to_owned(),
            },
        })
    }
}

/// Every view of the wiki, from prikk, now: **closed ones included**, each with its mark (handoff 005 K12).
fn listed_views(
    acceptor: &ProposalAcceptor,
    wiki: &WikiRecord,
) -> Result<Vec<inklkunn_prikk::View>, ViewFailure> {
    let repo = acceptor.parts.layout.repo_dir(&wiki.id);
    acceptor
        .parts
        .storage
        .all_views(&repo)
        .map(|views| views.views)
        .map_err(|e| ViewFailure::Unavailable(e.to_string()))
}

/// The fixed word of a refusal that created nothing.
fn failed_word(answer: &Result<(), AcceptError>) -> &'static str {
    match answer {
        Err(AcceptError::RetirementUnfinished(_)) => words::RETIREMENT_UNFINISHED,
        Err(AcceptError::CeilingExceeded { .. }) => words::MEMORY_LIMIT,
        Err(AcceptError::CurrentBranchClosed(_) | AcceptError::HistoryUnexplained(_)) => {
            words::HISTORY_BLOCKED
        }
        Err(AcceptError::ViewClosed(_)) => words::VIEW_CLOSED,
        Err(AcceptError::HistoryNotTrusted(_)) => words::HISTORY_FROZEN,
        Err(AcceptError::Refused(_) | AcceptError::NotPending) => words::REFUSED,
        _ => words::UNAVAILABLE,
    }
}

#[cfg(test)]
mod tests;
