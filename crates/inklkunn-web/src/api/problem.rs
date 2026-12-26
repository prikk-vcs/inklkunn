//! Problem details (RFC 9457) with a registry of stable codes (external design API-04).
//!
//! The **code** is the identity of a problem: its `type` is `urn:inklkunn:problem:<code>` and does not change
//! with the language, the host the server is reached by, or the release (a code is never reused for another
//! meaning; a retired one is kept in the registry as retired). The **words** are the catalog's: `title`,
//! `detail` and `hint` are three messages per code (`problem.<code>.title`, `.detail`, `.hint`), in the
//! caller's language. A value the sentence names (`{parameter}`, `{view}`) is also an extension member of the
//! same name, so a program reads the value and a person reads the sentence.

use axum::http::StatusCode;
use serde_json::{Map, Value, json};

use crate::catalog::{Key, T};

/// A problem the API can answer. The registry: [`Code::ALL`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Code {
    /// No such thing at this address, for a caller who may know nothing of it: a wiki that does not exist, a
    /// wiki the caller may not read, an address the API does not have.
    NotFound,
    /// The wiki has no page with this title.
    PageNotFound,
    /// The page was removed: the title was a page, and the newest change that touched it took it away (RFC 006 D-10).
    PageGone,
    /// Several pages match the title and none is nearer.
    AmbiguousTitle,
    /// The title is a redirect whose chain cannot be followed to a page.
    RedirectBroken,
    /// The page exists and its stored text cannot be read as a page.
    PageUnreadable,
    /// The title cannot name a page.
    InvalidTitle,
    /// The wiki has no open view of that name.
    NoSuchView,
    /// A parameter is unknown, repeated, missing, or has a value outside what it may be.
    InvalidParameter,
    /// A diff was asked for without the page it is for.
    DiffPathRequired,
    /// The cursor is not one this server gave out.
    InvalidCursor,
    /// This build does not offer the read yet.
    NotAvailable,
    /// The server could not read the wiki just now; asking again may work.
    Unavailable,
    /// The server failed and the request was not served.
    Failed,
    /// The address does not take that method.
    MethodNotAllowed,
    /// The view's history has no change with this id (also: a diff asked for the change before the first).
    ChangeNotFound,
    /// The id is from before a permanent removal rebuilt the wiki's history (RFC 013 D-8): the same change has a new one, which the answer
    /// gives (`id`, and `moved_at`) and `Location` addresses. Status `308`, so a client that follows redirects reaches it.
    Moved,
    // --- the write API (RFC 004 D-13; handoff 004 T7)
    /// Authentication required: the request carries no credential, and writing needs an account.
    AuthenticationRequired,
    /// The token in the Authorization header does not authenticate.
    InvalidToken,
    /// The credential may not do this.
    Forbidden,
    /// The write names no base: no If-Match.
    BaseRequired,
    /// The base the write names is not the current state.
    StaleBase,
    /// The body is not a JSON object of the endpoint's shape.
    InvalidBody,
    /// The body is over the endpoint's bound.
    BodyTooLarge,
    /// The body is not sent as application/json.
    UnsupportedMediaType,
    /// What was sent cannot be taken as it is.
    Unacceptable,
    /// The proposal's state does not allow the act.
    NotInThisState,
    /// This reviewer decided on this revision already.
    AlreadyDecided,
    /// The reviewer is the proposer: a proposal's own approval or request for changes is refused (ruling D9).
    OwnProposal,
    /// A limit was reached.
    RefusedLimit,
    /// The wiki is busy.
    Busy,
    /// The wiki needs recovery.
    NeedsRecovery,
    /// The proposal and the wiki changed the same places.
    Overlap,
    /// The wiki already has what the revision asks for.
    NothingToChange,
    /// An earlier acceptance of this revision has not finished.
    AcceptanceInProgress,
    /// The change was not made.
    AcceptanceFailed,
    /// The server was started without the means to sign: it reads, and accepts nothing.
    SigningNotConfigured,
    /// A change to the wiki's keys was begun and is not finished: the signer seals nothing new until the person who
    /// runs the wiki finishes it (handoff 004, W1). The proposal is kept.
    RetirementUnfinished,
}

impl Code {
    /// Every code, in documentation order. A new code is added here, in `catalog.rs`, in both language
    /// tables and in `docs/glossary.md`; the tests fail for each one that is missing.
    pub(crate) const ALL: &'static [Code] = &[
        Code::NotFound,
        Code::PageNotFound,
        Code::PageGone,
        Code::AmbiguousTitle,
        Code::RedirectBroken,
        Code::PageUnreadable,
        Code::InvalidTitle,
        Code::NoSuchView,
        Code::InvalidParameter,
        Code::DiffPathRequired,
        Code::InvalidCursor,
        Code::NotAvailable,
        Code::Unavailable,
        Code::Failed,
        Code::MethodNotAllowed,
        Code::ChangeNotFound,
        Code::Moved,
        Code::AuthenticationRequired,
        Code::InvalidToken,
        Code::Forbidden,
        Code::BaseRequired,
        Code::StaleBase,
        Code::InvalidBody,
        Code::BodyTooLarge,
        Code::UnsupportedMediaType,
        Code::Unacceptable,
        Code::NotInThisState,
        Code::AlreadyDecided,
        Code::OwnProposal,
        Code::RefusedLimit,
        Code::Busy,
        Code::NeedsRecovery,
        Code::Overlap,
        Code::NothingToChange,
        Code::AcceptanceInProgress,
        Code::AcceptanceFailed,
        Code::SigningNotConfigured,
        Code::RetirementUnfinished,
    ];

    /// The stable name: lower case, hyphenated.
    pub(crate) const fn slug(self) -> &'static str {
        match self {
            Code::NotFound => "not-found",
            Code::PageNotFound => "page-not-found",
            Code::PageGone => "page-gone",
            Code::AmbiguousTitle => "ambiguous-title",
            Code::RedirectBroken => "redirect-broken",
            Code::PageUnreadable => "page-unreadable",
            Code::InvalidTitle => "invalid-title",
            Code::NoSuchView => "no-such-view",
            Code::InvalidParameter => "invalid-parameter",
            Code::DiffPathRequired => "diff-path-required",
            Code::InvalidCursor => "invalid-cursor",
            Code::NotAvailable => "not-available",
            Code::Unavailable => "unavailable",
            Code::Failed => "failed",
            Code::MethodNotAllowed => "method-not-allowed",
            Code::ChangeNotFound => "change-not-found",
            Code::Moved => "moved",
            Code::AuthenticationRequired => "authentication-required",
            Code::InvalidToken => "invalid-token",
            Code::Forbidden => "forbidden",
            Code::BaseRequired => "base-required",
            Code::StaleBase => "stale-base",
            Code::InvalidBody => "invalid-body",
            Code::BodyTooLarge => "body-too-large",
            Code::UnsupportedMediaType => "unsupported-media-type",
            Code::Unacceptable => "unacceptable",
            Code::NotInThisState => "not-in-this-state",
            Code::AlreadyDecided => "already-decided",
            Code::OwnProposal => "own-proposal",
            Code::RefusedLimit => "refused-limit",
            Code::Busy => "busy",
            Code::NeedsRecovery => "needs-recovery",
            Code::Overlap => "overlap",
            Code::NothingToChange => "nothing-to-change",
            Code::AcceptanceInProgress => "acceptance-in-progress",
            Code::AcceptanceFailed => "acceptance-failed",
            Code::SigningNotConfigured => "signing-not-configured",
            Code::RetirementUnfinished => "retirement-unfinished",
        }
    }

    /// The `type` member: a URN, so it names the problem without promising a page at that name.
    pub(crate) fn type_uri(self) -> String {
        format!("urn:inklkunn:problem:{}", self.slug())
    }

    /// The HTTP status.
    pub(crate) const fn status(self) -> StatusCode {
        match self {
            Code::NotFound
            | Code::PageNotFound
            | Code::RedirectBroken
            | Code::NoSuchView
            | Code::ChangeNotFound => StatusCode::NOT_FOUND,
            Code::Moved => StatusCode::PERMANENT_REDIRECT,
            Code::PageGone => StatusCode::GONE,
            Code::AmbiguousTitle => StatusCode::MULTIPLE_CHOICES,
            Code::PageUnreadable => StatusCode::UNPROCESSABLE_ENTITY,
            Code::InvalidTitle
            | Code::InvalidParameter
            | Code::DiffPathRequired
            | Code::InvalidCursor => StatusCode::BAD_REQUEST,
            Code::NotAvailable => StatusCode::NOT_IMPLEMENTED,
            Code::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
            Code::Failed => StatusCode::INTERNAL_SERVER_ERROR,
            Code::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            Code::AuthenticationRequired | Code::InvalidToken => StatusCode::UNAUTHORIZED,
            Code::Forbidden | Code::OwnProposal => StatusCode::FORBIDDEN,
            Code::BaseRequired => StatusCode::PRECONDITION_REQUIRED,
            Code::StaleBase
            | Code::NotInThisState
            | Code::AlreadyDecided
            | Code::Overlap
            | Code::NothingToChange
            | Code::AcceptanceInProgress => StatusCode::CONFLICT,
            Code::InvalidBody => StatusCode::BAD_REQUEST,
            Code::BodyTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Code::UnsupportedMediaType => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Code::Unacceptable => StatusCode::UNPROCESSABLE_ENTITY,
            Code::RefusedLimit => StatusCode::TOO_MANY_REQUESTS,
            Code::Busy
            | Code::NeedsRecovery
            | Code::SigningNotConfigured
            | Code::RetirementUnfinished => StatusCode::SERVICE_UNAVAILABLE,
            Code::AcceptanceFailed => StatusCode::BAD_GATEWAY,
        }
    }

    /// The `WWW-Authenticate` challenge of an answer that asks for a credential (RFC 9110, 11.6.1).
    pub(crate) const fn challenge(self) -> Option<&'static str> {
        match self {
            Code::AuthenticationRequired => Some("Bearer"),
            Code::InvalidToken => Some("Bearer error=\"invalid_token\""),
            _ => None,
        }
    }

    /// The catalog messages: title, detail, hint.
    pub(crate) const fn keys(self) -> (Key, Key, Key) {
        match self {
            Code::NotFound => (
                Key::ProblemNotFoundTitle,
                Key::ProblemNotFoundDetail,
                Key::ProblemNotFoundHint,
            ),
            Code::PageNotFound => (
                Key::ProblemPageNotFoundTitle,
                Key::ProblemPageNotFoundDetail,
                Key::ProblemPageNotFoundHint,
            ),
            Code::PageGone => (
                Key::ProblemPageGoneTitle,
                Key::ProblemPageGoneDetail,
                Key::ProblemPageGoneHint,
            ),
            Code::AmbiguousTitle => (
                Key::ProblemAmbiguousTitleTitle,
                Key::ProblemAmbiguousTitleDetail,
                Key::ProblemAmbiguousTitleHint,
            ),
            Code::RedirectBroken => (
                Key::ProblemRedirectBrokenTitle,
                Key::ProblemRedirectBrokenDetail,
                Key::ProblemRedirectBrokenHint,
            ),
            Code::PageUnreadable => (
                Key::ProblemPageUnreadableTitle,
                Key::ProblemPageUnreadableDetail,
                Key::ProblemPageUnreadableHint,
            ),
            Code::InvalidTitle => (
                Key::ProblemInvalidTitleTitle,
                Key::ProblemInvalidTitleDetail,
                Key::ProblemInvalidTitleHint,
            ),
            Code::NoSuchView => (
                Key::ProblemNoSuchViewTitle,
                Key::ProblemNoSuchViewDetail,
                Key::ProblemNoSuchViewHint,
            ),
            Code::InvalidParameter => (
                Key::ProblemInvalidParameterTitle,
                Key::ProblemInvalidParameterDetail,
                Key::ProblemInvalidParameterHint,
            ),
            Code::DiffPathRequired => (
                Key::ProblemDiffPathRequiredTitle,
                Key::ProblemDiffPathRequiredDetail,
                Key::ProblemDiffPathRequiredHint,
            ),
            Code::InvalidCursor => (
                Key::ProblemInvalidCursorTitle,
                Key::ProblemInvalidCursorDetail,
                Key::ProblemInvalidCursorHint,
            ),
            Code::NotAvailable => (
                Key::ProblemNotAvailableTitle,
                Key::ProblemNotAvailableDetail,
                Key::ProblemNotAvailableHint,
            ),
            Code::Unavailable => (
                Key::ProblemUnavailableTitle,
                Key::ProblemUnavailableDetail,
                Key::ProblemUnavailableHint,
            ),
            Code::Failed => (
                Key::ProblemFailedTitle,
                Key::ProblemFailedDetail,
                Key::ProblemFailedHint,
            ),
            Code::MethodNotAllowed => (
                Key::ProblemMethodNotAllowedTitle,
                Key::ProblemMethodNotAllowedDetail,
                Key::ProblemMethodNotAllowedHint,
            ),
            Code::ChangeNotFound => (
                Key::ProblemChangeNotFoundTitle,
                Key::ProblemChangeNotFoundDetail,
                Key::ProblemChangeNotFoundHint,
            ),
            Code::Moved => (
                Key::ProblemMovedTitle,
                Key::ProblemMovedDetail,
                Key::ProblemMovedHint,
            ),
            Code::AuthenticationRequired => (
                Key::ProblemAuthenticationRequiredTitle,
                Key::ProblemAuthenticationRequiredDetail,
                Key::ProblemAuthenticationRequiredHint,
            ),
            Code::InvalidToken => (
                Key::ProblemInvalidTokenTitle,
                Key::ProblemInvalidTokenDetail,
                Key::ProblemInvalidTokenHint,
            ),
            Code::Forbidden => (
                Key::ProblemForbiddenTitle,
                Key::ProblemForbiddenDetail,
                Key::ProblemForbiddenHint,
            ),
            Code::BaseRequired => (
                Key::ProblemBaseRequiredTitle,
                Key::ProblemBaseRequiredDetail,
                Key::ProblemBaseRequiredHint,
            ),
            Code::StaleBase => (
                Key::ProblemStaleBaseTitle,
                Key::ProblemStaleBaseDetail,
                Key::ProblemStaleBaseHint,
            ),
            Code::InvalidBody => (
                Key::ProblemInvalidBodyTitle,
                Key::ProblemInvalidBodyDetail,
                Key::ProblemInvalidBodyHint,
            ),
            Code::BodyTooLarge => (
                Key::ProblemBodyTooLargeTitle,
                Key::ProblemBodyTooLargeDetail,
                Key::ProblemBodyTooLargeHint,
            ),
            Code::UnsupportedMediaType => (
                Key::ProblemUnsupportedMediaTypeTitle,
                Key::ProblemUnsupportedMediaTypeDetail,
                Key::ProblemUnsupportedMediaTypeHint,
            ),
            Code::Unacceptable => (
                Key::ProblemUnacceptableTitle,
                Key::ProblemUnacceptableDetail,
                Key::ProblemUnacceptableHint,
            ),
            Code::NotInThisState => (
                Key::ProblemNotInThisStateTitle,
                Key::ProblemNotInThisStateDetail,
                Key::ProblemNotInThisStateHint,
            ),
            Code::AlreadyDecided => (
                Key::ProblemAlreadyDecidedTitle,
                Key::ProblemAlreadyDecidedDetail,
                Key::ProblemAlreadyDecidedHint,
            ),
            Code::OwnProposal => (
                Key::ProblemOwnProposalTitle,
                Key::ProblemOwnProposalDetail,
                Key::ProblemOwnProposalHint,
            ),
            Code::RefusedLimit => (
                Key::ProblemRefusedLimitTitle,
                Key::ProblemRefusedLimitDetail,
                Key::ProblemRefusedLimitHint,
            ),
            Code::Busy => (
                Key::ProblemBusyTitle,
                Key::ProblemBusyDetail,
                Key::ProblemBusyHint,
            ),
            Code::NeedsRecovery => (
                Key::ProblemNeedsRecoveryTitle,
                Key::ProblemNeedsRecoveryDetail,
                Key::ProblemNeedsRecoveryHint,
            ),
            Code::Overlap => (
                Key::ProblemOverlapTitle,
                Key::ProblemOverlapDetail,
                Key::ProblemOverlapHint,
            ),
            Code::NothingToChange => (
                Key::ProblemNothingToChangeTitle,
                Key::ProblemNothingToChangeDetail,
                Key::ProblemNothingToChangeHint,
            ),
            Code::AcceptanceInProgress => (
                Key::ProblemAcceptanceInProgressTitle,
                Key::ProblemAcceptanceInProgressDetail,
                Key::ProblemAcceptanceInProgressHint,
            ),
            Code::AcceptanceFailed => (
                Key::ProblemAcceptanceFailedTitle,
                Key::ProblemAcceptanceFailedDetail,
                Key::ProblemAcceptanceFailedHint,
            ),
            Code::SigningNotConfigured => (
                Key::ProblemSigningNotConfiguredTitle,
                Key::ProblemSigningNotConfiguredDetail,
                Key::ProblemSigningNotConfiguredHint,
            ),
            Code::RetirementUnfinished => (
                Key::ProblemRetirementUnfinishedTitle,
                Key::ProblemRetirementUnfinishedDetail,
                Key::ProblemRetirementUnfinishedHint,
            ),
        }
    }
}

/// One problem to answer: a code, and the values its sentences name or its members carry.
#[derive(Debug, Clone)]
pub(crate) struct Problem {
    pub(crate) code: Code,
    /// A value a sentence names; also a member of the same name.
    named: Vec<(&'static str, String)>,
    /// A member that no sentence names.
    members: Vec<(&'static str, Value)>,
    /// A value a sentence names that is not a member (a number or a sentence of the pages' own words).
    said: Vec<(&'static str, String)>,
    /// How long waiting is advised, in seconds: the `Retry-After` header.
    retry_after: Option<u64>,
    /// Waiting does not help, so the answer carries no `Retry-After` even where its code usually does (`unavailable`): only what the
    /// operator does mends it.
    no_waiting: bool,
    /// A sentence that stands in for the code's own `detail`.
    detail: Option<Key>,
    /// A sentence that stands in for the code's own `hint`.
    hint: Option<Key>,
    /// Where the answer says to go: the `Location` header (`moved`).
    location: Option<String>,
}

impl Problem {
    pub(crate) fn new(code: Code) -> Problem {
        Problem {
            code,
            named: Vec::new(),
            members: Vec::new(),
            said: Vec::new(),
            retry_after: None,
            no_waiting: false,
            detail: None,
            hint: None,
            location: None,
        }
    }

    /// Waiting does not help: only what the operator does mends it, so the answer carries **no** `Retry-After` (an `unavailable` answer
    /// otherwise carries one). It overrides any advice given before it.
    #[must_use]
    pub(crate) fn without_retry_after(mut self) -> Problem {
        self.no_waiting = true;
        self.retry_after = None;
        self
    }

    /// This sentence for the `detail`, in place of the code's own: a code that says one thing in general and a more exact one for
    /// a case that has its own `reason`.
    #[must_use]
    pub(crate) fn detailed(mut self, detail: Key) -> Problem {
        self.detail = Some(detail);
        self
    }

    /// This sentence for the `hint`, in place of the code's own: for a case whose `reason` the general hint contradicts (the
    /// general `unavailable` hint says to try again, which is no advice where only the operator's act mends it).
    #[must_use]
    pub(crate) fn hinted(mut self, hint: Key) -> Problem {
        self.hint = Some(hint);
        self
    }

    /// Where the answer says to go (`Location`).
    #[must_use]
    pub(crate) fn located(mut self, to: impl Into<String>) -> Problem {
        self.location = Some(to.into());
        self
    }

    /// The address the answer says to go to, if it does.
    pub(crate) fn location(&self) -> Option<&str> {
        self.location.as_deref()
    }

    /// A value the sentences name (`{name}`), also given as the member `name`.
    #[must_use]
    pub(crate) fn named(mut self, name: &'static str, value: impl Into<String>) -> Problem {
        self.named.push((name, value.into()));
        self
    }

    /// A member no sentence names.
    #[must_use]
    pub(crate) fn member(mut self, name: &'static str, value: Value) -> Problem {
        self.members.push((name, value));
        self
    }

    /// A value the sentences name (`{name}`) that is not a member of the problem.
    #[must_use]
    pub(crate) fn said(mut self, name: &'static str, value: impl ToString) -> Problem {
        self.said.push((name, value.to_string()));
        self
    }

    /// Waiting this many seconds is advised: the answer carries `Retry-After`.
    #[must_use]
    pub(crate) fn retry_after(mut self, seconds: u64) -> Problem {
        self.retry_after = Some(seconds.max(1));
        self
    }

    /// The seconds `Retry-After` says, if the problem advises waiting.
    pub(crate) fn retry_after_secs(&self) -> Option<u64> {
        self.retry_after
    }

    /// Does the problem say that waiting does not help ([`Problem::without_retry_after`])?
    pub(crate) fn is_not_mended_by_waiting(&self) -> bool {
        self.no_waiting
    }

    /// The body, in the language of `t`: `type`, `title`, `status`, `detail`, `hint`, then the members.
    pub(crate) fn body(&self, t: T) -> Value {
        let (title, detail, hint) = self.code.keys();
        let detail = self.detail.unwrap_or(detail);
        let hint = self.hint.unwrap_or(hint);
        let say = |key: Key| {
            let mut msg = t.msg(key);
            for (name, value) in self.named.iter().chain(&self.said) {
                msg = msg.with(name, value);
            }
            msg.text()
        };
        let mut body = Map::new();
        // Members first, so that none of them can replace what the standard names.
        for (name, value) in &self.members {
            body.insert((*name).to_owned(), value.clone());
        }
        for (name, value) in &self.named {
            body.insert((*name).to_owned(), json!(value));
        }
        body.insert("type".to_owned(), json!(self.code.type_uri()));
        body.insert("title".to_owned(), json!(say(title)));
        body.insert("status".to_owned(), json!(self.code.status().as_u16()));
        body.insert("detail".to_owned(), json!(say(detail)));
        body.insert("hint".to_owned(), json!(say(hint)));
        Value::Object(body)
    }
}

/// The `reason` of an `unavailable` answer that is **not a failure of the server's**: the text of a block cannot be checked yet.
pub(crate) const NOT_CHECKED_YET: &str = "not-checked-yet";

/// **The text of a block cannot be checked yet** (RFC 006 D-8, correction L-11): `unavailable` (`503`, with `Retry-After`) and the
/// `reason` [`NOT_CHECKED_YET`]. It says no hide: whose the text is has not been settled, so none of it is given, and waiting helps.
pub(crate) fn not_checked_yet() -> Problem {
    Problem::new(Code::Unavailable)
        .named("reason", NOT_CHECKED_YET)
        .detailed(Key::ProblemUnavailableUncheckedDetail)
}

#[cfg(test)]
mod tests;
