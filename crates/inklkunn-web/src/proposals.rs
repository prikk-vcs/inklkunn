//! Proposals on the web (RFC 004 D-2, D-3, D-12; handoff 004 T3; external design WEB-03, WEB-04, WEB-05): the
//! list, the form that proposes a change to a page, a section, a part or a new page, the proposal's page with
//! its review, the thin forms that decline, withdraw or ask for a revision, and a page's discussion.
//!
//! **Every handler begins as every handler of a wiki does** (`Ctx::open`): who is asking, which wiki the slug
//! names, whether that principal may read it. A wiki that is absent and a wiki that may not be read are one
//! page; so are a proposal that is absent, one of another wiki, and a draft that is not the visitor's own (the
//! service answers all of them `NotFound`, and `words::refusal` gives that no page of its own). An anonymous
//! visitor who reaches a form is told, in words, that proposing needs an account (RFC 002 D-10: anonymous
//! proposing is off); a signed-in visitor whose role does not allow the act is told *not allowed*.
//!
//! **Every write is a form post from this site** (`crate::lang::from_this_site`) and ends with a redirect
//! (303) to the page that shows the result, so a reload never repeats it. Nothing here needs a script.
//!
//! **Accepting** (`accept`) asks `Services::acceptor` on a blocking thread and says every answer of the
//! acceptance in the words of RFC 004 D-12 (`AcceptOutcome`, `render_accept_outcome`); a server with no acceptor
//! says that accepting is not served. A proposal that needs a revision because it overlaps the wiki shows both
//! texts side by side (`overlaps`).
//!
//! The pieces: `words` (what each state, outcome and refusal says), `form` (a form read and its bounds
//! checked before anything is parsed), `parts` (the section or part a form edits), `changes` (what a
//! proposal changes, part by part), `anchor` (a comment's anchor and where it lands on a later revision),
//! `render` (the view of those changes), and the handlers in `list`, `new`, `show`, `review` and `accept`.

use std::collections::HashMap;
use std::sync::Arc;

use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use inklkunn_core::proposal::ProposalError;
use inklkunn_core::{Action, Principal, Resource, WriteRefusal};
use inklkunn_store::{AccountId, ProposalId, WikiRecord};

use crate::catalog::{Key, T};
use crate::logline::Line;
use crate::logline::vocabulary::event;
use crate::pages::Page;
use crate::services::Services;
use crate::wiki::{Choice, notice};

pub(crate) mod accept;
pub(crate) mod anchor;
pub(crate) mod changes;
pub(crate) mod claims;
pub(crate) mod curate;
pub(crate) mod feed;
pub(crate) mod fields;
pub(crate) mod form;
pub(crate) mod governance;
pub(crate) mod governance_view;
pub(crate) mod knowledge;
pub(crate) mod labels;
pub(crate) mod lints;
pub(crate) mod list;
pub(crate) mod new;
pub(crate) mod overlaps;
pub(crate) mod parts;
pub(crate) mod paths;
pub(crate) mod render;
pub(crate) mod review;
pub(crate) mod show;
pub(crate) mod submit;
pub(crate) mod touched;
pub(crate) mod urlencoded;
pub(crate) mod words;

pub use accept::{AcceptOutcome, Unchanged, render_accept_outcome};

/// The most bytes a form of a proposal may carry: the bound on its texts, three times over (a text of
/// multi-byte characters is written three times as long in a form), and a little for the other fields.
pub(crate) const PROPOSAL_FORM_LIMIT: usize = 3 * 2 * 1024 * 1024 + 256 * 1024;

/// The most bytes a comment, a decision or a reason may carry.
pub(crate) const SMALL_FORM_LIMIT: usize = 96 * 1024;

/// What a request needs to act on a wiki's proposals.
pub(crate) struct Ctx {
    pub(crate) services: Arc<Services>,
    pub(crate) wiki: WikiRecord,
    pub(crate) principal: Principal,
}

impl Ctx {
    /// The wiki a request is about, if the principal may read it. `None` is the one answer for "no such wiki"
    /// and "not yours to read".
    pub(crate) fn open(services: &Arc<Services>, headers: &HeaderMap, slug: &str) -> Option<Ctx> {
        Self::open_as(services, services.identity.principal(headers), slug)
    }

    /// [`Ctx::open`] for a request that changes something: the principal is the one the CSRF layer decided on
    /// (corrections G4), not asked for again.
    pub(crate) fn open_deciding(
        services: &Arc<Services>,
        decided: &crate::csrf::Decided,
        slug: &str,
    ) -> Option<Ctx> {
        Self::open_as(services, decided.principal(), slug)
    }

    fn open_as(services: &Arc<Services>, principal: Principal, slug: &str) -> Option<Ctx> {
        let wiki = crate::wiki::open_as(services, &principal, slug)?;
        Some(Ctx {
            services: services.clone(),
            wiki,
            principal,
        })
    }

    /// The account behind the request, if there is one.
    pub(crate) fn account(&self) -> Option<&AccountId> {
        self.principal.account_id()
    }

    /// May the principal do `action` to `resource`?
    pub(crate) fn may(&self, action: Action, resource: &Resource) -> bool {
        self.services
            .authorizer
            .authorize(&self.principal, action, resource)
            .is_allowed()
    }

    /// **Why the principal may not** do `action` to `resource`, as the refusal a page says, in the order the service itself
    /// judges a write (`ProposalService`): *the rules cannot be read* (the governance file, and what is wrong with it) for a write
    /// of a wiki whose rules cannot be read, to whoever may read the wiki (Y-1: a maintainer who presses *Accept* there was told
    /// that their role does not include accepting, which is not what refuses them); *restricted*, with the reason and the end, when
    /// a restriction is the reason (RFC 006 D-7; told to the restricted person alone); else *not allowed*.
    pub(crate) fn refusal(&self, action: Action, resource: &Resource) -> ProposalError {
        if action != Action::Read
            && let Some(refusal) = self
                .services
                .authorizer
                .write_refusal(&self.principal, &self.wiki.id)
        {
            return match refusal {
                WriteRefusal::Rules(fault) => ProposalError::RulesUnreadable(fault),
                WriteRefusal::Unreadable { damaged } => ProposalError::FactsUnreadable { damaged },
            };
        }
        self.services
            .authorizer
            .restriction_refusal(&self.principal, action, resource)
            .map_or(ProposalError::NotAllowed, ProposalError::Restricted)
    }

    /// [`Ctx::refusal`] for the wiki as a whole.
    pub(crate) fn refusal_wiki(&self, action: Action) -> ProposalError {
        self.refusal(
            action,
            &Resource::Wiki {
                wiki: self.wiki.id.clone(),
            },
        )
    }

    /// May the principal do `action` to the proposal?
    pub(crate) fn may_on(&self, action: Action, id: &ProposalId) -> bool {
        self.may(
            action,
            &Resource::Proposal {
                wiki: self.wiki.id.clone(),
                id: id.to_string(),
            },
        )
    }

    /// May the principal do `action` to the wiki as a whole?
    pub(crate) fn may_wiki(&self, action: Action) -> bool {
        self.may(
            action,
            &Resource::Wiki {
                wiki: self.wiki.id.clone(),
            },
        )
    }

    /// The slug, for addresses.
    pub(crate) fn slug(&self) -> &str {
        self.wiki.slug.as_str()
    }

    /// The name a person is shown by: the account's display name, else a word for someone who is not known.
    pub(crate) fn person(&self, t: T, id: &AccountId) -> String {
        match self.services.accounts.account(id) {
            Ok(Some(account)) => crate::history::account_name(t, &account.display_name),
            _ => t.get(Key::PersonUnknown),
        }
    }

    /// The operator's log: the line, with this wiki's id.
    pub(crate) fn log(&self, line: Line) {
        line.wiki(&self.wiki.id).emit(&*self.services.log);
    }
}

/// Run `work` on a blocking thread and answer what it returns; a task that could not run is the page that
/// says the page could not be drawn.
pub(crate) async fn serve(
    page: Page,
    work: impl FnOnce(&Page) -> Response + Send + 'static,
) -> Response {
    let for_work = page.clone();
    match crate::wiki::blocking(move || work(&for_work)).await {
        Some(response) => response,
        None => crate::wiki::render_failed(&page),
    }
}

/// A notice inside the wiki's frame: a heading and paragraphs, perhaps with a way on.
pub(crate) fn notice_page(
    page: &Page,
    ctx: &Ctx,
    status: StatusCode,
    heading: Key,
    paragraphs: Vec<String>,
    choices: Vec<Choice>,
) -> Response {
    notice(page, &ctx.wiki, status, heading, paragraphs, choices, None)
}

/// The page that says a service refusal in words (never the cause), or the generic not-found page for the
/// refusals that are one. A refusal that is the store's or the repository's own failure goes to the log.
pub(crate) fn refused(
    page: &Page,
    ctx: &Ctx,
    error: &inklkunn_core::proposal::ProposalError,
    choices: Vec<Choice>,
) -> Response {
    refused_offering(page, ctx, error, choices, Default::default(), None)
}

/// [`refused`] with the ways to a curation form the refusal offers (K39), under its words, and with the sentences that
/// say it instead of its own when the caller knows more of the change than the error does (`said`; K67: which of what
/// only a curation proposal may do, and what is not offered in this version, the change is).
pub(crate) fn refused_offering(
    page: &Page,
    ctx: &Ctx,
    error: &inklkunn_core::proposal::ProposalError,
    choices: Vec<Choice>,
    offers: crate::knowledge::curate::Offers,
    said: Option<Vec<String>>,
) -> Response {
    use inklkunn_core::proposal::ProposalError;
    if let ProposalError::BaseUnavailable(cause) = error {
        let _ = cause;
        ctx.log(Line::warn(event::PROPOSAL_BASE_UNREADABLE));
    }
    if let ProposalError::Store(cause) = error {
        ctx.log(Line::warn(event::PROPOSAL_RECORDS_UNUSABLE).kind(cause.log_kind()));
    }
    if matches!(error, ProposalError::FactsUnreadable { .. }) {
        ctx.log(Line::warn(event::PROPOSAL_FACTS_UNREADABLE).kind(error.log_kind()));
    }
    // A view that is not open is either closed or not there, and the page says which (maintenance M0-16).
    if let ProposalError::NoSuchView(view) = error {
        let wiki = Box::new(ctx.wiki.clone());
        return crate::wiki::present(page, crate::wiki::no_open_view(&ctx.services, wiki, view));
    }
    match words::refusal(page.t(), error) {
        None => crate::wiki::generic_not_found(page),
        Some(r) => {
            let mut paragraphs = r.paragraphs;
            if let Some(said) = said {
                paragraphs = said;
            }
            // A person a restriction holds down may contest it from the page that says so.
            let mut choices = choices;
            if let ProposalError::Restricted(notice) = error {
                choices.push(crate::appeals::words::restriction_choice(
                    page.t(),
                    ctx.slug(),
                    notice,
                ));
            }
            let response = crate::wiki::notice_offering(
                page, &ctx.wiki, r.status, r.heading, paragraphs, choices, offers, None,
            );
            if r.retry {
                crate::wiki::with_retry_after(response)
            } else {
                response
            }
        }
    }
}

/// The visitor is not signed in and the act needs an account (RFC 002 D-10): said in words, with no form.
pub(crate) fn needs_account(page: &Page, ctx: &Ctx) -> Option<Response> {
    if ctx.account().is_some() {
        return None;
    }
    let t = page.t();
    Some(notice_page(
        page,
        ctx,
        StatusCode::FORBIDDEN,
        Key::NeedsAccountHeading,
        vec![t.get(Key::NeedsAccountBody), t.get(Key::NeedsAccountAdvice)],
        vec![Choice {
            label: t.get(Key::ProposalsBackToList),
            href: paths::list(ctx.slug()),
        }],
    ))
}

/// A write is a form post from this site, or it is refused (403) before the wiki is even looked up; the same
/// page for a wiki that is there and one that is not.
pub(crate) fn from_this_site(page: &Page, headers: &HeaderMap) -> Option<Response> {
    if crate::lang::from_this_site(headers) {
        return None;
    }
    let page = page.clone().without_switcher();
    Some(crate::pages::answer(
        StatusCode::FORBIDDEN,
        &page,
        crate::pages::render_form_refused(&page),
    ))
}

/// A redirect (303) to the page that shows the result of a write.
pub(crate) fn see(location: &str) -> Response {
    crate::wiki::redirect(location)
}

/// The proposal an address names, if it is an id.
pub(crate) fn parse_id(raw: &str) -> Option<ProposalId> {
    ProposalId::parse(raw)
}

/// A response that ends a request early (boxed: a response is large).
pub(crate) type Stop = Box<Response>;

/// The fields of a form, parsed now (after the checks the handler made first: corrections P11), or the page that
/// says the form was not one (wrong type, not text) or too large.
pub(crate) fn fields_of(
    page: &Page,
    ctx: &Ctx,
    headers: &HeaderMap,
    form: urlencoded::Raw,
) -> Result<HashMap<String, String>, Stop> {
    match urlencoded::fields(headers, form) {
        Ok(fields) => Ok(fields),
        Err(status) => {
            let key = if status == StatusCode::PAYLOAD_TOO_LARGE {
                Key::InvalidFormTooLarge
            } else {
                Key::InvalidIncomplete
            };
            Err(Box::new(notice_page(
                page,
                ctx,
                status,
                Key::RefusedInvalidHeading,
                vec![page.get(key)],
                vec![Choice {
                    label: page.get(Key::ProposalsBackToList),
                    href: paths::list(ctx.slug()),
                }],
            )))
        }
    }
}
