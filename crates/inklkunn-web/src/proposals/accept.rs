//! Accept (RFC 004 D-4, D-12; WEB-04): the form post that takes a proposal into the history, and the page that
//! says how the acceptance ended.
//!
//! [`accept`] makes the checks an acceptance makes first (a form from this site, an account, a proposal the
//! visitor may read, the `accept` action on it), reads the revision the form says it was drawn from, and asks
//! the [`Acceptor`](crate::services::Acceptor) on a blocking thread. **Every answer of the acceptance is a page
//! of its own** ([`outcome_of`] maps each `Accepted` and `AcceptFailure` to an [`AcceptOutcome`]; the match is
//! exhaustive, so a new variant of the acceptance does not compile until a page says it). A page says what
//! state things are in and never prikk's text, a path or a cause: operators get the detail through
//! `services.log`.
//!
//! A server without an acceptor (`Services::acceptor` is `None`: a build that does not serve accepting) answers
//! [`AcceptOutcome::NotServed`], after the same checks; one started without the means to sign
//! ([`NoSigner`](crate::services::NoSigner)) answers [`AcceptOutcome::SigningNotConfigured`], in one sentence.

use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use inklkunn_core::acceptance::{Reconciled, words as accept_words};
use inklkunn_core::governance::{Fault, ReadFault};
use inklkunn_core::knowledge::check::Refusal;
use inklkunn_core::proposal::{ProposalError, QuotaRefusal};
use inklkunn_core::{AcceptFailure, Accepted, Action, BusyWhy};
use inklkunn_store::{ProposalId, Role, WikiRecord};

use super::{
    Ctx, Stop, fields, fields_of, from_this_site, governance, needs_account, notice_page, parse_id,
    paths, refused, serve, words,
};
use crate::catalog::{Key, T};
use crate::csrf::Decided;
use crate::knowledge::curate::{is_form_refusal, sentence_key};
use crate::logline::Line;
use crate::logline::vocabulary::{event, field, kind, sentence};
use crate::pages::{Page, PageState};
use crate::wiki::{Choice, generic_not_found, notice, services_of, with_retry_after};

type Fields = super::urlencoded::Raw;
type Ids = Result<Path<(String, String)>, PathRejection>;

/// What a refused acceptance of knowledge files says (K78): **each refusal's own sentence** (the rule's, from the catalog,
/// once however many files break it), and then, when a file is not in the form the wiki reads, the note that says so; else
/// that nothing was changed. The file-format note is never said of a refusal that is about a rule.
pub(crate) fn knowledge_paragraphs(t: T, refusals: &[Refusal]) -> Vec<String> {
    let mut keys: Vec<Key> = Vec::new();
    for refusal in refusals {
        let key = sentence_key(refusal);
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    let mut out: Vec<String> = keys.into_iter().map(|key| t.get(key)).collect();
    out.push(t.get(if refusals.iter().any(is_form_refusal) {
        Key::OutcomeNoteKnowledgeInvalid
    } else {
        Key::OutcomeNoteKnowledgeKept
    }));
    out
}

/// The longest a visitor is told to wait before asking again, in seconds.
const LONGEST_WAIT: u64 = 3600;

/// Why an acceptance that did not reach the history left the repository as it was, in the fixed words of the
/// acceptance ([`accept_words`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unchanged {
    /// The history refused the prepared change.
    Refused,
    /// The change needs more memory than one signing may use.
    TooLarge,
    /// A claim or source file in the proposal is not acceptable (RFC 005 part 2 D-5): refused before the signer was asked.
    /// Each file is named with the rule it breaks (and never with what it said): the page says each rule's own sentence
    /// (K78).
    KnowledgeInvalid(Vec<Refusal>),
    /// A governance file the proposal writes is not acceptable, or the proposal touches `governance/` where it may not
    /// (RFC 006 D-4): refused before the signer was asked. Each fault names the file, the rule and where it can be said the
    /// line, and never what the file said; the page says each rule's own sentence.
    GovernanceInvalid(Vec<Fault>),
    /// The signer was busy.
    Busy,
    /// A change to the wiki's keys (a key retirement) was begun and is not finished: the signer seals nothing new until
    /// the person who runs the wiki finishes it (handoff 004, W1). The proposal is kept.
    RetirementUnfinished,
    /// The wiki's history was changed outside the wiki so that nothing new can be signed into it until the person who
    /// runs the wiki repairs it (maintenance M0-8). The proposal is kept.
    HistoryBlocked,
    /// The proposal's view was closed outside the wiki and takes no more changes (maintenance M0-8). The proposal is
    /// kept.
    ViewClosed,
    /// The wiki cannot take changes now (prikk 0.66.0 and later write nothing on its history; maintenance P66-2): the
    /// person is asked to tell the person who runs it. The proposal is kept. **Transitional, deleted by 0.8.0's floor
    /// move (P-3).**
    HistoryFrozen,
}

/// What an acceptance can come to (RFC 004 D-12), in the glossary's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcceptOutcome {
    /// Accepting is not served by this build.
    NotServed,
    /// Accepting is served, but this server was started without the means to sign (no operator secret, or a
    /// key store that could not be opened): reads work, proposals and comments are stored, and every change to the history is refused with one sentence.
    SigningNotConfigured,
    /// *Signed into the history* (by this call, or by an earlier one: a retry finds the record).
    Signed,
    /// *Stopped: changes overlap.*
    Overlap,
    /// *Not allowed.*
    NotAllowed,
    /// *Not allowed*, because the acceptor is restricted in this wiki (RFC 006 D-7): the reason and the end, told to them.
    Restricted(inklkunn_core::RestrictionNotice),
    /// *Not allowed*, because the proposal replaces a file the wiki cannot read and its author no longer holds the rung that may
    /// (G-T6 correction S-2); `restricted` says a restriction is the cause. The restriction's reason is the author's alone.
    AuthorNotAllowed {
        /// A restriction is the cause.
        restricted: bool,
    },
    /// *The wiki is busy*, with how many acts are ahead and how many seconds to wait before asking again.
    Busy {
        /// The queue's depth: the acts ahead of this one.
        waiting: u64,
        /// What `Retry-After` says.
        retry_after: u64,
    },
    /// *This wiki is being backed up* (RFC 012 D-1): a backup holds the wiki's write lease for the time it takes
    /// to copy the wiki locally. Never the general busy.
    BackedUp {
        /// What `Retry-After` says.
        retry_after: u64,
    },
    /// *This wiki is under maintenance* (RFC 013 D-11): a permanent removal has it. Never the general busy.
    Maintenance {
        /// What `Retry-After` says.
        retry_after: u64,
    },
    /// *This wiki cannot take changes until the person who runs it restores its keys* (RFC 012 D-6): the wiki's key records are missing.
    KeysMissing,
    /// *The wiki needs recovery.*
    NeedsRecovery,
    /// *Refused: the named limit.*
    Refused(QuotaRefusal),
    /// The rules of this wiki ask a higher role than the acceptor's to accept a change to them (RFC 006 D-1).
    GovernanceRung(Role),
    /// The rules of this wiki ask for more approvals than the latest revision has (RFC 006 D-2, D-4).
    ApprovalsMissing {
        /// What the rules ask for.
        needed: u8,
        /// What the latest revision has.
        have: usize,
    },
    /// The summary of the proposal's latest revision is hidden by moderation (RFC 006 D-8; H-2): it would be written into the
    /// change, so the proposer revises it first.
    SummaryHidden,
    /// A protection of a page the change touches asks what the acceptance lacked (RFC 006 D-7): every protection that applies, and
    /// what was lacking.
    Protected {
        /// Each protection in force on the pages the change touches.
        notices: Vec<inklkunn_core::protection::Notice>,
        /// What the acceptance lacked of what they ask.
        lack: inklkunn_core::protection::Lack,
    },
    /// A governance file of this wiki cannot be read, so every write is refused until it is repaired (RFC 006 D-1).
    RulesUnreadable(ReadFault),
    /// Nothing was changed, and the fixed word says why.
    Unchanged(Unchanged),
    /// An earlier acceptance of this revision has not finished.
    InProgress,
    /// The history already has everything the revision asks for.
    NothingToChange,
    /// The repository or the records could not be asked before anything was written.
    Unavailable,
    /// The records failed after the change may have been made: the result is not certain.
    Uncertain,
    /// The proposal's own state or revision does not allow it (the state machine's word).
    Proposal(ProposalError),
}

/// What an acceptance's answer comes to as a page. The detail an operator needs goes to `log`; nothing of it
/// reaches the page.
pub(crate) fn outcome_of(
    result: Result<Accepted, AcceptFailure>,
    log: &dyn Fn(Line),
) -> AcceptOutcome {
    match result {
        Ok(Accepted::Signed(signed)) => {
            if signed.unconfirmed.is_some() {
                log(Line::warn(event::ACCEPTANCE_SEAL_UNCONFIRMED));
            }
            if signed.seeds_left {
                log(Line::warn(event::ACCEPTANCE_SEEDS_LEFT).says(sentence::SEEDS_LEFT));
            }
            match &signed.reconciliation {
                Reconciled::Findings(findings) => {
                    log(Line::warn(event::ACCEPTANCE_RECONCILIATION_DISAGREES)
                        .size(field::FINDINGS, findings.len()))
                }
                Reconciled::NotRun(_) => {
                    log(Line::warn(event::ACCEPTANCE_RECONCILIATION_NOT_RUN));
                }
                Reconciled::Clean | Reconciled::Skipped => {}
            }
            AcceptOutcome::Signed
        }
        Ok(Accepted::AlreadySigned { .. }) => AcceptOutcome::Signed,
        // A proposal that is not there is told like one the visitor may not accept: never a difference.
        Err(AcceptFailure::NotAllowed | AcceptFailure::NotFound) => AcceptOutcome::NotAllowed,
        Err(AcceptFailure::Restricted(notice)) => AcceptOutcome::Restricted(notice),
        Err(AcceptFailure::AuthorNotAllowed { restricted }) => {
            AcceptOutcome::AuthorNotAllowed { restricted }
        }
        Err(AcceptFailure::Proposal(error)) => {
            if matches!(error, ProposalError::FactsUnreadable { .. }) {
                log(Line::warn(event::PROPOSAL_FACTS_UNREADABLE).kind(error.log_kind()));
            }
            AcceptOutcome::Proposal(error)
        }
        Err(AcceptFailure::Busy(busy)) if matches!(busy.why, BusyWhy::BackedUp { .. }) => {
            AcceptOutcome::BackedUp {
                retry_after: busy.estimate.as_secs().clamp(1, LONGEST_WAIT),
            }
        }
        Err(AcceptFailure::Busy(busy)) if matches!(busy.why, BusyWhy::Removing { .. }) => {
            AcceptOutcome::Maintenance {
                retry_after: busy.estimate.as_secs().clamp(60, LONGEST_WAIT.max(60)),
            }
        }
        Err(AcceptFailure::Busy(busy)) => AcceptOutcome::Busy {
            waiting: busy.depth,
            retry_after: busy.estimate.as_secs().clamp(1, LONGEST_WAIT),
        },
        Err(AcceptFailure::Refused(refusal)) => AcceptOutcome::Refused(refusal),
        Err(AcceptFailure::KeysMissing) => {
            log(Line::warn(event::ACCEPTANCE_REFUSED).kind(kind::KEYS_MISSING));
            AcceptOutcome::KeysMissing
        }
        Err(AcceptFailure::NeedsRecovery(flag)) => {
            log(Line::warn(event::ACCEPTANCE_REFUSED)
                .kind(kind::NEEDS_RECOVERY)
                .word(field::REASON, flag.reason.as_str()));
            AcceptOutcome::NeedsRecovery
        }
        Err(AcceptFailure::Incomplete {
            reason, flagged, ..
        }) => {
            log(Line::warn(event::ACCEPTANCE_INCOMPLETE)
                .word(field::REASON, reason.as_str())
                .word(field::FLAGGED, if flagged { field::YES } else { field::NO }));
            AcceptOutcome::NeedsRecovery
        }
        Err(AcceptFailure::InProgress { .. }) => {
            log(Line::info(event::ACCEPTANCE_PENDING));
            AcceptOutcome::InProgress
        }
        Err(AcceptFailure::Overlap { .. }) => AcceptOutcome::Overlap,
        Err(AcceptFailure::NothingToChange) => AcceptOutcome::NothingToChange,
        Err(AcceptFailure::KnowledgeInvalid(refusals)) => {
            log(Line::info(event::ACCEPTANCE_REFUSED)
                .kind(kind::KNOWLEDGE_INVALID)
                .size(field::FILES, refusals.len()));
            AcceptOutcome::Unchanged(Unchanged::KnowledgeInvalid(refusals))
        }
        Err(AcceptFailure::GovernanceInvalid(faults)) => {
            log(Line::info(event::ACCEPTANCE_REFUSED)
                .kind(kind::GOVERNANCE_INVALID)
                .size(field::FILES, faults.len()));
            AcceptOutcome::Unchanged(Unchanged::GovernanceInvalid(faults))
        }
        Err(AcceptFailure::GovernanceRung(rung)) => AcceptOutcome::GovernanceRung(rung),
        Err(AcceptFailure::ApprovalsMissing { needed, have }) => {
            AcceptOutcome::ApprovalsMissing { needed, have }
        }
        Err(AcceptFailure::SummaryHidden) => AcceptOutcome::SummaryHidden,
        Err(failure @ AcceptFailure::ViewClosed { .. }) => {
            // Refused before the signer was asked; said and logged as the signer's answer of the same word is (M0-8).
            log(Line::warn(event::ACCEPTANCE_FAILED).word(field::WORD, failure.word()));
            AcceptOutcome::Unchanged(if failure.word() == accept_words::VIEW_CLOSED {
                Unchanged::ViewClosed
            } else {
                Unchanged::HistoryBlocked
            })
        }
        Err(AcceptFailure::Protected { notices, lack }) => {
            AcceptOutcome::Protected { notices, lack }
        }
        Err(AcceptFailure::RulesUnreadable(fault)) => {
            log(Line::warn(event::ACCEPTANCE_REFUSED).kind(kind::RULES_UNREADABLE));
            AcceptOutcome::RulesUnreadable(fault)
        }
        Err(AcceptFailure::Failed { word, .. }) => {
            log(Line::warn(event::ACCEPTANCE_FAILED).word(field::WORD, word));
            match word {
                accept_words::REFUSED => AcceptOutcome::Unchanged(Unchanged::Refused),
                accept_words::MEMORY_LIMIT => AcceptOutcome::Unchanged(Unchanged::TooLarge),
                accept_words::BUSY => AcceptOutcome::Unchanged(Unchanged::Busy),
                accept_words::RETIREMENT_UNFINISHED => {
                    AcceptOutcome::Unchanged(Unchanged::RetirementUnfinished)
                }
                accept_words::HISTORY_BLOCKED => {
                    AcceptOutcome::Unchanged(Unchanged::HistoryBlocked)
                }
                accept_words::VIEW_CLOSED => AcceptOutcome::Unchanged(Unchanged::ViewClosed),
                accept_words::HISTORY_FROZEN => AcceptOutcome::Unchanged(Unchanged::HistoryFrozen),
                _ => AcceptOutcome::Unavailable,
            }
        }
        Err(AcceptFailure::Unavailable(_)) => {
            log(Line::warn(event::ACCEPTANCE_UNAVAILABLE));
            AcceptOutcome::Unavailable
        }
        // A permanent removal of the wiki began between the check and the write (RFC 013 D-11): the store refused it, and nothing
        // was changed, so this is not *uncertain*.
        Err(AcceptFailure::Store(inklkunn_store::StoreError::UnderRemoval)) => {
            AcceptOutcome::Maintenance { retry_after: 60 }
        }
        Err(AcceptFailure::Store(error)) => {
            log(Line::warn(event::ACCEPTANCE_RECORDS_UNUSABLE).kind(error.log_kind()));
            AcceptOutcome::Uncertain
        }
    }
}

/// The page that says how an acceptance of `proposal` of `wiki` ended, in the visitor's language.
pub fn render_accept_outcome(
    page: &Page,
    wiki: &WikiRecord,
    proposal: &ProposalId,
    outcome: &AcceptOutcome,
) -> Response {
    let t = page.t();
    let (status, heading, paragraphs) = match outcome {
        AcceptOutcome::NotServed => (
            StatusCode::NOT_IMPLEMENTED,
            Key::AcceptHeading,
            vec![t.get(Key::AcceptNotServed), t.get(Key::AcceptNotServedKept)],
        ),
        AcceptOutcome::SigningNotConfigured => (
            StatusCode::SERVICE_UNAVAILABLE,
            Key::AcceptUnconfiguredHeading,
            vec![t.get(Key::AcceptUnconfigured)],
        ),
        AcceptOutcome::Signed => (
            StatusCode::OK,
            Key::OutcomeSigned,
            vec![t.get(Key::OutcomeNoteSigned)],
        ),
        AcceptOutcome::Overlap => (
            StatusCode::CONFLICT,
            Key::OutcomeOverlap,
            vec![t.get(Key::OutcomeNoteOverlap)],
        ),
        AcceptOutcome::NotAllowed => (
            StatusCode::FORBIDDEN,
            Key::OutcomeNotAllowed,
            vec![t.get(Key::OutcomeNoteNotAllowed)],
        ),
        AcceptOutcome::Restricted(notice) => (
            StatusCode::FORBIDDEN,
            Key::OutcomeNotAllowed,
            crate::people::sentences::restriction_refusal(t, notice),
        ),
        AcceptOutcome::AuthorNotAllowed { restricted } => (
            StatusCode::FORBIDDEN,
            Key::OutcomeNotAllowed,
            vec![t.get(if *restricted {
                Key::OutcomeNoteAuthorRestricted
            } else {
                Key::OutcomeNoteAuthorNotAllowed
            })],
        ),
        AcceptOutcome::Busy { waiting, .. } => {
            let mut paragraphs = vec![t.get(Key::OutcomeNoteBusy)];
            if *waiting > 0 {
                paragraphs.push(t.msg(Key::OutcomeNoteBusyDepth).n(*waiting).text());
            }
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Key::OutcomeBusy,
                paragraphs,
            )
        }
        AcceptOutcome::BackedUp { .. } => (
            StatusCode::SERVICE_UNAVAILABLE,
            Key::OutcomeBackup,
            vec![t.get(Key::OutcomeNoteBackup)],
        ),
        AcceptOutcome::Maintenance { .. } => (
            StatusCode::SERVICE_UNAVAILABLE,
            Key::OutcomeMaintenance,
            vec![t.get(Key::OutcomeNoteMaintenance)],
        ),
        AcceptOutcome::KeysMissing => (
            StatusCode::SERVICE_UNAVAILABLE,
            Key::OutcomeKeysMissing,
            vec![t.get(Key::OutcomeNoteKeysMissing)],
        ),
        AcceptOutcome::NeedsRecovery => (
            StatusCode::SERVICE_UNAVAILABLE,
            Key::OutcomeRecovery,
            vec![t.get(Key::OutcomeNoteRecovery)],
        ),
        AcceptOutcome::Refused(q) => (
            StatusCode::TOO_MANY_REQUESTS,
            Key::OutcomeRefusedHeading,
            words::quota_paragraphs(t, q),
        ),
        AcceptOutcome::Unchanged(Unchanged::Refused) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Key::OutcomeUnchangedRefused,
            vec![t.get(Key::OutcomeNoteUnchangedRefused)],
        ),
        AcceptOutcome::Unchanged(Unchanged::KnowledgeInvalid(refusals)) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Key::OutcomeKnowledgeInvalid,
            knowledge_paragraphs(t, refusals),
        ),
        AcceptOutcome::Unchanged(Unchanged::GovernanceInvalid(faults)) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Key::OutcomeGovernanceInvalid,
            governance::invalid_paragraphs(t, faults),
        ),
        AcceptOutcome::GovernanceRung(rung) => (
            StatusCode::FORBIDDEN,
            Key::OutcomeGovernanceRung,
            vec![governance::rung_note(t, *rung)],
        ),
        AcceptOutcome::ApprovalsMissing { needed, have } => (
            StatusCode::CONFLICT,
            Key::OutcomeApprovalsMissing,
            vec![governance::approvals_note(t, *needed, *have)],
        ),
        AcceptOutcome::SummaryHidden => (
            StatusCode::CONFLICT,
            Key::OutcomeSummaryHidden,
            vec![t.get(Key::OutcomeNoteSummaryHidden)],
        ),
        AcceptOutcome::Protected { notices, lack } => {
            // The sentence for what was lacking, then every protection that applies, once each, as the pages show them.
            let mut paragraphs = vec![crate::protections::lack_note(t, *lack)];
            paragraphs.extend(crate::protections::paragraphs(t, notices));
            (StatusCode::FORBIDDEN, Key::OutcomeProtected, paragraphs)
        }
        AcceptOutcome::RulesUnreadable(fault) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Key::OutcomeRulesUnreadable,
            governance::unreadable_paragraphs(t, fault),
        ),
        AcceptOutcome::Unchanged(Unchanged::TooLarge) => (
            StatusCode::PAYLOAD_TOO_LARGE,
            Key::OutcomeTooLarge,
            vec![t.get(Key::OutcomeNoteTooLarge)],
        ),
        AcceptOutcome::Unchanged(Unchanged::Busy) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Key::OutcomeBusy,
            vec![t.get(Key::OutcomeNoteBusy)],
        ),
        AcceptOutcome::Unchanged(Unchanged::RetirementUnfinished) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Key::OutcomeRetirementUnfinished,
            vec![t.get(Key::OutcomeNoteRetirementUnfinished)],
        ),
        AcceptOutcome::Unchanged(Unchanged::HistoryBlocked) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Key::OutcomeHistoryBlocked,
            vec![t.get(Key::OutcomeNoteHistoryBlocked)],
        ),
        // Asking again does not help: the view stays closed.
        AcceptOutcome::Unchanged(Unchanged::ViewClosed) => (
            StatusCode::CONFLICT,
            Key::OutcomeViewClosed,
            vec![t.get(Key::OutcomeNoteViewClosed)],
        ),
        // Asking again helps once the person who runs the wiki has put it right, as for a blocked history.
        AcceptOutcome::Unchanged(Unchanged::HistoryFrozen) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Key::OutcomeHistoryFrozen,
            vec![t.get(Key::OutcomeNoteHistoryFrozen)],
        ),
        AcceptOutcome::InProgress => (
            StatusCode::SERVICE_UNAVAILABLE,
            Key::OutcomeInProgress,
            vec![t.get(Key::OutcomeNoteInProgress)],
        ),
        AcceptOutcome::NothingToChange => (
            StatusCode::CONFLICT,
            Key::OutcomeNothingToChange,
            vec![t.get(Key::OutcomeNoteNothingToChange)],
        ),
        AcceptOutcome::Unavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            Key::OutcomeUnavailable,
            vec![t.get(Key::OutcomeNoteUnavailable)],
        ),
        AcceptOutcome::Uncertain => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Key::OutcomeStore,
            vec![t.get(Key::OutcomeNoteStore)],
        ),
        AcceptOutcome::Proposal(error) => match words::refusal(t, error) {
            Some(r) => (r.status, r.heading, r.paragraphs),
            None => (
                StatusCode::FORBIDDEN,
                Key::OutcomeNotAllowed,
                vec![t.get(Key::OutcomeNoteNotAllowed)],
            ),
        },
    };
    let mut choices = vec![Choice {
        label: t.get(Key::ProposalBack),
        href: paths::proposal(wiki.slug.as_str(), proposal.as_str()),
    }];
    // A person a restriction holds down may contest it from the page that says so.
    if let AcceptOutcome::Restricted(restriction) = outcome {
        choices.push(crate::appeals::words::restriction_choice(
            t,
            wiki.slug.as_str(),
            restriction,
        ));
    }
    let response = notice(page, wiki, status, heading, paragraphs, choices, None);
    match outcome {
        AcceptOutcome::Busy { retry_after, .. }
        | AcceptOutcome::BackedUp { retry_after }
        | AcceptOutcome::Maintenance { retry_after } => retry_after_secs(response, *retry_after),
        AcceptOutcome::NeedsRecovery
        | AcceptOutcome::Unchanged(Unchanged::Busy)
        | AcceptOutcome::InProgress
        | AcceptOutcome::Unavailable => with_retry_after(response),
        _ => response,
    }
}

fn retry_after_secs(mut response: Response, secs: u64) -> Response {
    if let Ok(value) = HeaderValue::from_str(&secs.to_string()) {
        response.headers_mut().insert(header::RETRY_AFTER, value);
    }
    response
}

/// The revision the form says it was drawn from, or the page that says the form was not complete.
fn revision_of(
    page: &Page,
    ctx: &Ctx,
    headers: &HeaderMap,
    id: &ProposalId,
    form: Fields,
) -> Result<u32, Stop> {
    let fields = fields_of(page, ctx, headers, form)?;
    fields
        .get(fields::REVISION)
        .and_then(|v| v.trim().parse::<u32>().ok())
        .ok_or_else(|| {
            Box::new(notice_page(
                page,
                ctx,
                StatusCode::UNPROCESSABLE_ENTITY,
                Key::RefusedInvalidHeading,
                vec![page.get(Key::InvalidIncomplete)],
                vec![Choice {
                    label: page.get(Key::ProposalBack),
                    href: paths::proposal(ctx.slug(), id.as_str()),
                }],
            ))
        })
}

/// `POST /{slug}/-/proposals/{id}/accept`.
pub(crate) async fn accept(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    decided: Decided,
    ids: Ids,
    form: Fields,
) -> Response {
    if let Some(response) = from_this_site(&page, &headers) {
        return response;
    }
    let (Ok(Path((slug, id))), Some(services)) = (ids, services_of(&state)) else {
        return generic_not_found(&page);
    };
    serve(page, move |page| {
        let Some(ctx) = Ctx::open_deciding(&services, &decided, &slug) else {
            return generic_not_found(page);
        };
        let Some(id) = parse_id(&id) else {
            return generic_not_found(page);
        };
        if let Some(response) = needs_account(page, &ctx) {
            return response;
        }
        // A proposal the visitor may not read is the generic not-found page; one they may read but not accept
        // is *not allowed*. Neither runs anything.
        if let Err(error) = ctx.services.proposals.get(&ctx.principal, &ctx.wiki, &id) {
            return refused(page, &ctx, &error, Vec::new());
        }
        let outcome = if !ctx.may_on(Action::Accept, &id) {
            match ctx.refusal(
                Action::Accept,
                &inklkunn_core::Resource::Proposal {
                    wiki: ctx.wiki.id.clone(),
                    id: id.to_string(),
                },
            ) {
                ProposalError::Restricted(notice) => AcceptOutcome::Restricted(notice),
                ProposalError::RulesUnreadable(fault) => AcceptOutcome::RulesUnreadable(fault),
                unread @ ProposalError::FactsUnreadable { .. } => {
                    ctx.log(Line::warn(event::PROPOSAL_FACTS_UNREADABLE).kind(unread.log_kind()));
                    AcceptOutcome::Proposal(unread)
                }
                _ => AcceptOutcome::NotAllowed,
            }
        } else if ctx
            .services
            .acceptor
            .as_ref()
            .is_some_and(|acceptor| !acceptor.is_configured())
        {
            // Served, but started without the means to sign: said after the same checks, before anything is read.
            AcceptOutcome::SigningNotConfigured
        } else if let Some(acceptor) = ctx.services.acceptor.clone() {
            let revision = match revision_of(page, &ctx, &headers, &id, form) {
                Ok(revision) => revision,
                Err(response) => return *response,
            };
            outcome_of(
                acceptor.accept(&ctx.principal, &ctx.wiki, &id, revision),
                &|line| ctx.log(line),
            )
        } else {
            AcceptOutcome::NotServed
        };
        render_accept_outcome(page, &ctx.wiki, &id, &outcome)
    })
    .await
}

#[cfg(test)]
mod tests;
