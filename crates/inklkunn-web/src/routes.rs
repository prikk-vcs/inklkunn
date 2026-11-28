//! **The one place routes are registered** (RFC 002 D-2; internal design ENF-3; a workspace gate fails if
//! `.route(`, `.nest(`, `.merge(`, `.fallback(` or `Router::new` appears in any other web source). Every
//! entry has the check that guards it: an `Action` the handler consults before it touches wiki data, or a
//! stated reason it serves none. The routers are built **from** the table, so what is served is what is
//! declared, and a test holds the table to the URL scheme's one rule: nothing but a wiki's slug, then the
//! reserved prefix `-/`, may precede a page title, so no title can ever be shadowed by a route.

use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::middleware::{from_fn, from_fn_with_state};
use axum::routing::{MethodRouter, get, post};
use inklkunn_core::{Action, Guard, RouteError, RouteTable};

use crate::config::{Scheme, WebConfig};
use crate::discover::Origins;
use crate::headers::{self, Surface};
use crate::origin::Dispatch;
use crate::pages::{self, LANGUAGE_PATH, PageState};
use crate::services::Services;
use crate::{
    account, api, appeals, attachment, changes, csrf, discover, file, health, history, inbox,
    knowledge, people, policy, probe, proposals, protections, raw, request_log, restore, search,
    signin, style, tombstone, views, watch, web_only, wiki,
};

/// One declared entry point and the handler that serves it.
struct Spec {
    path: &'static str,
    methods: &'static [&'static str],
    guard: Guard,
    /// Served to a signed-in session and never to a bearer token (see [`inklkunn_core::RouteEntry::web_only`]).
    web_only: bool,
    handler: fn() -> MethodRouter<PageState>,
}

/// The application origin's entry points, in declaration order: the pages', then the read API's (which declare
/// themselves, with their descriptions, in `api::endpoints`).
fn application_specs() -> Vec<Spec> {
    let mut specs = page_specs();
    specs.extend(api::endpoints().into_iter().map(|endpoint| Spec {
        path: endpoint.path,
        methods: endpoint.methods,
        guard: endpoint.guard,
        // The API is for tokens: nothing of it is web-only.
        web_only: false,
        handler: endpoint.handler,
    }));
    specs
}

/// The web pages' entry points.
fn page_specs() -> Vec<Spec> {
    let mut specs = proposal_specs();
    specs.extend(account_specs());
    specs.extend(wiki_specs());
    specs.extend(view_specs());
    specs.extend(moderation_specs());
    specs.extend(attachment_specs());
    specs.extend(people_specs());
    specs.extend(appeal_specs());
    specs.extend(policy_specs());
    specs
}

/// A write form's entry point: the reading handler, the writing one and the bound on the body.
macro_rules! form_route {
    ($get:expr, $post:expr, $limit:expr) => {
        || get($get).post($post).layer(DefaultBodyLimit::max($limit))
    };
}

/// A write that is only a post, with the bound on its body.
macro_rules! post_route {
    ($post:expr, $limit:expr) => {
        || post($post).layer(DefaultBodyLimit::max($limit))
    };
}

/// The proposals' entry points (RFC 004 D-2, D-3; handoff 004 T3). Each carries the action the proposal
/// service authorizes it with; every handler begins with the wiki's read check, so a wiki the visitor may not
/// read answers as one that is not there.
fn proposal_specs() -> Vec<Spec> {
    vec![
        Spec {
            path: "/{slug}/-/proposals",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(proposals::list::list),
        },
        // --- handoff 007 I-T5 (RFC 007 D-9): the feed of what the list shows, opened and decided; never a draft.
        Spec {
            path: "/{slug}/-/proposals.atom",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(proposals::feed::atom),
        },
        Spec {
            path: "/{slug}/-/proposals/new",
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Action(Action::Propose),
            handler: form_route!(
                proposals::new::new_form,
                proposals::submit::new_post,
                proposals::PROPOSAL_FORM_LIMIT
            ),
        },
        Spec {
            path: "/{slug}/-/proposals/curate",
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Action(Action::Propose),
            handler: form_route!(
                proposals::curate::curate_form,
                proposals::curate::curate_post,
                proposals::PROPOSAL_FORM_LIMIT
            ),
        },
        Spec {
            path: "/{slug}/-/proposals/{id}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(proposals::show::proposal),
        },
        Spec {
            path: "/{slug}/-/proposals/{id}/edit",
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Action(Action::Propose),
            handler: form_route!(
                proposals::submit::edit_form,
                proposals::submit::edit_post,
                proposals::PROPOSAL_FORM_LIMIT
            ),
        },
        Spec {
            path: "/{slug}/-/proposals/{id}/comment",
            methods: &["POST"],
            web_only: false,
            guard: Guard::Action(Action::Comment),
            handler: post_route!(proposals::review::comment, proposals::SMALL_FORM_LIMIT),
        },
        Spec {
            path: "/{slug}/-/proposals/{id}/decide",
            methods: &["POST"],
            web_only: false,
            guard: Guard::Action(Action::Review),
            handler: post_route!(proposals::review::decide, proposals::SMALL_FORM_LIMIT),
        },
        Spec {
            path: "/{slug}/-/proposals/{id}/accept",
            methods: &["POST"],
            web_only: false,
            guard: Guard::Action(Action::Accept),
            handler: post_route!(proposals::accept::accept, pages::FORM_LIMIT),
        },
        Spec {
            path: "/{slug}/-/proposals/{id}/reconfirm",
            methods: &["POST"],
            web_only: false,
            guard: Guard::Action(Action::Propose),
            handler: post_route!(proposals::touched::reconfirm, proposals::SMALL_FORM_LIMIT),
        },
        Spec {
            path: "/{slug}/-/proposals/{id}/decline",
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Action(Action::Accept),
            handler: form_route!(
                proposals::review::decline_form,
                proposals::review::decline_post,
                proposals::SMALL_FORM_LIMIT
            ),
        },
        Spec {
            path: "/{slug}/-/proposals/{id}/ask",
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Action(Action::Accept),
            handler: form_route!(
                proposals::review::ask_form,
                proposals::review::ask_post,
                proposals::SMALL_FORM_LIMIT
            ),
        },
        Spec {
            path: "/{slug}/-/proposals/{id}/withdraw",
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Action(Action::Propose),
            handler: form_route!(
                proposals::review::withdraw_form,
                proposals::review::withdraw_post,
                proposals::SMALL_FORM_LIMIT
            ),
        },
        Spec {
            path: "/{slug}/-/discussion/{*title}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(proposals::list::discussion),
        },
        // --- handoff G-T6 (RFC 006 D-10): the proposal that restores a removed page.
        Spec {
            path: "/{slug}/-/restore/{*title}",
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Action(Action::Propose),
            handler: form_route!(
                restore::restore_form,
                restore::restore_post,
                restore::FORM_LIMIT
            ),
        },
    ]
}

/// The views' entry points (RFC 005 part 2 D-9; handoff 005 K-T8): the list, the form that creates one, the
/// comparison of two. Each begins with the wiki's read check, so a wiki the visitor may not read answers as one that
/// is not there; the form's handlers then ask `create-view` of the authorizer before they show a form or act.
fn view_specs() -> Vec<Spec> {
    vec![
        Spec {
            path: "/{slug}/-/views",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(views::list::list),
        },
        Spec {
            path: "/{slug}/-/views/new",
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Action(Action::CreateView),
            handler: form_route!(
                views::new::new_form,
                views::new::new_post,
                views::new::FORM_LIMIT
            ),
        },
        Spec {
            path: "/{slug}/-/views/compare",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(views::compare::compare),
        },
        Spec {
            path: "/{slug}/-/views/compare/{*title}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(views::compare::compare_page),
        },
    ]
}

/// The moderation forms (RFC 006 D-7; handoff G-T3): put a temporary protection in place, renew it, lift it. **Web only**: there
/// is no write API for moderation (RFC 006 D-12). Each carries the action the authorizer decides it with.
fn moderation_specs() -> Vec<Spec> {
    vec![
        Spec {
            path: "/{slug}/-/protect",
            methods: &["GET", "HEAD", "POST"],
            web_only: true,
            guard: Guard::Action(Action::Moderate),
            handler: form_route!(
                protections::form::protect_form,
                protections::form::protect_post,
                protections::form::FORM_LIMIT
            ),
        },
        // --- handoff G-T4 (RFC 006 D-8, D-12): tombstones. The log is read by whoever may read the wiki; the form and the
        // acts are the `moderate` rung's, web only.
        Spec {
            path: "/{slug}/-/moderation",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(tombstone::log::moderation_log),
        },
        Spec {
            path: "/{slug}/-/moderate",
            methods: &["GET", "HEAD", "POST"],
            web_only: true,
            guard: Guard::Action(Action::Moderate),
            handler: form_route!(
                tombstone::form::moderate_form,
                tombstone::form::moderate_post,
                tombstone::form::FORM_LIMIT
            ),
        },
        Spec {
            path: "/{slug}/-/moderate/unhide",
            methods: &["POST"],
            web_only: true,
            guard: Guard::Action(Action::Moderate),
            handler: post_route!(tombstone::form::unhide_post, tombstone::form::FORM_LIMIT),
        },
        Spec {
            path: "/{slug}/-/moderate/show",
            methods: &["POST"],
            web_only: true,
            guard: Guard::Action(Action::Moderate),
            handler: post_route!(tombstone::form::show_post, tombstone::form::FORM_LIMIT),
        },
    ]
}

/// The page about a file and the two ways down (RFC 011 D-5, D-6; handoff A-T4). The page is the page's own read check; the form that hides
/// one file is the `moderate` rung's and the one that proposes removing it is `propose`'s, each **web only** (the API has no member for
/// either), and each begins with the wiki's read check, so a wiki the visitor may not read, and a file that is not there, answer alike.
fn attachment_specs() -> Vec<Spec> {
    vec![
        Spec {
            path: "/{slug}/-/attachment/{*path}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(attachment::attachment_page),
        },
        Spec {
            path: "/{slug}/-/attachment-hide/{*path}",
            methods: &["GET", "HEAD", "POST"],
            web_only: true,
            guard: Guard::Action(Action::Moderate),
            handler: form_route!(
                attachment::hide_get,
                attachment::hide_post,
                attachment::FORM_LIMIT
            ),
        },
        Spec {
            path: "/{slug}/-/attachment-remove/{*path}",
            methods: &["GET", "HEAD", "POST"],
            web_only: true,
            guard: Guard::Action(Action::Propose),
            handler: form_route!(
                attachment::remove_get,
                attachment::remove_post,
                attachment::FORM_LIMIT
            ),
        },
    ]
}

/// The people of a wiki (RFC 006 D-6, D-7; handoff G-T2): the page, and the four forms that change a role, restrict a
/// person, renew and lift a restriction. **Web only**: nothing here is in the API. Each begins with the wiki's read check, so
/// a wiki the visitor may not read answers as one that is not there; the forms then ask the core, which authorizes the act:
/// `moderate` for a restriction, `admin` for an admin's change of a role and `grant` (the rung `maintainer` and `grant_up_to`)
/// for a maintainer's.
///
/// **The grant form is guarded by `read`, not by `moderate`** (handoff G-T1 correction F-7): a maintainer's change of a role
/// depends on the rung `maintainer` and on `rungs.grant_up_to` and on nothing else, so a policy that asks `admin` of whoever
/// moderates must not close the form to a maintainer; and a role is no `Action` of its own. The handler reads the wiki as every
/// page does, then asks the core, which authorizes the act (`admin` for an admin; `grant` for a maintainer).
fn people_specs() -> Vec<Spec> {
    vec![
        Spec {
            path: "/{slug}/-/people",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(people::roster::people),
        },
        Spec {
            path: "/{slug}/-/people/grant",
            methods: &["GET", "HEAD", "POST"],
            web_only: true,
            guard: Guard::Action(Action::Read),
            handler: form_route!(
                people::acts::grant_form,
                people::acts::grant_post,
                people::FORM_LIMIT
            ),
        },
        Spec {
            path: "/{slug}/-/people/restrict",
            methods: &["GET", "HEAD", "POST"],
            web_only: true,
            guard: Guard::Action(Action::Moderate),
            handler: form_route!(
                people::acts::restrict_form,
                people::acts::restrict_post,
                people::FORM_LIMIT
            ),
        },
        Spec {
            path: "/{slug}/-/people/renew",
            methods: &["GET", "HEAD", "POST"],
            web_only: true,
            guard: Guard::Action(Action::Moderate),
            handler: form_route!(
                people::acts::renew_form,
                people::acts::renew_post,
                people::FORM_LIMIT
            ),
        },
        Spec {
            path: "/{slug}/-/people/lift",
            methods: &["GET", "HEAD", "POST"],
            web_only: true,
            guard: Guard::Action(Action::Moderate),
            handler: form_route!(
                people::acts::lift_form,
                people::acts::lift_post,
                people::FORM_LIMIT
            ),
        },
    ]
}

/// The rules of a wiki (RFC 006 D-4, D-11; handoff G-T7): the page that says them in sentences, and the form that proposes a change to
/// them. **Every handler begins as every handler of a wiki does** (`Ctx::open`), so a wiki the visitor may not read answers as one that
/// is not there. The form is guarded by `propose`: the handler asks it of the visitor (an admin, while the rules cannot be read, the
/// repair), and what it sends is a proposal that the proposal service judges and the acceptance validates again.
fn policy_specs() -> Vec<Spec> {
    vec![
        Spec {
            path: "/{slug}/-/policy",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(policy::rules_page::policy_page),
        },
        Spec {
            path: "/{slug}/-/policy/edit",
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Action(Action::Propose),
            handler: form_route!(
                policy::rules_form::edit_form,
                policy::rules_form::edit_post,
                policy::FORM_LIMIT
            ),
        },
    ]
}

/// Appeals (RFC 006 D-9; handoff G-T5): the page of the people who decide them, a person's own, the form that files one and the
/// decision. **Web only**: there is no write API for appeals (D-12). **Every one is guarded by `read`, and the guard says only what
/// is true of it:** the handler reads the wiki as every page does (a wiki the visitor may not read answers as one that is not
/// there), then asks the core, which authorizes the act itself. Filing is authorized by reading and by being the person the action
/// affects, **never** by `propose` or `comment` (a restricted account appeals its own restriction), and a decision is the rung
/// `rungs.decide_appeal` names (which is no `Action` of the fixed set). A guard of `moderate` or `comment` here would say a
/// dependency the acts do not have.
fn appeal_specs() -> Vec<Spec> {
    vec![
        Spec {
            path: "/{slug}/-/appeals",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(appeals::page::appeals_page),
        },
        Spec {
            path: "/{slug}/-/appeals/mine",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(appeals::mine::mine_page),
        },
        Spec {
            path: "/{slug}/-/appeals/new",
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: form_route!(
                appeals::contest::contest_form,
                appeals::contest::contest_post,
                appeals::FORM_LIMIT
            ),
        },
        Spec {
            path: "/{slug}/-/appeals/decide",
            methods: &["POST"],
            web_only: true,
            guard: Guard::Action(Action::Read),
            handler: post_route!(appeals::page::decide_post, appeals::FORM_LIMIT),
        },
    ]
}

/// Signing in and out, joining, an invitation and the account page (the sign-in handoff's U1 and U2). None
/// serves wiki data: they are the visitor's own sign-in, and the signed-in person's own account. Where sign-in
/// is not served by this build every one of them is the generic not-found page.
fn account_specs() -> Vec<Spec> {
    vec![
        Spec {
            path: signin::SIGN_IN_PATH,
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Public {
                reason: "sign-in: it asks for a name and a password and serves no wiki data; what it answers never says whether an account exists",
            },
            handler: || {
                get(signin::sign_in_page)
                    .post(signin::sign_in_post)
                    .layer(DefaultBodyLimit::max(signin::FORM_LIMIT))
            },
        },
        Spec {
            path: signin::SIGN_OUT_PATH,
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Public {
                reason: "sign-out: it ends this browser's own session and serves no wiki data; its form carries the session's token like every write",
            },
            handler: || {
                get(signin::sign_out_page)
                    .post(signin::sign_out_post)
                    .layer(DefaultBodyLimit::max(pages::FORM_LIMIT))
            },
        },
        Spec {
            path: signin::JOIN_PATH,
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Public {
                reason: "joining: where the operator opened it to anyone a person makes an account; it serves no wiki data, and says joining is not open otherwise",
            },
            handler: || {
                get(signin::join_page)
                    .post(signin::join_post)
                    .layer(DefaultBodyLimit::max(signin::FORM_LIMIT))
            },
        },
        Spec {
            path: signin::INVITE_ROUTE,
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Public {
                reason: "an invitation: the one-time link an operator made, opened to make an account; it serves no wiki data and answers the same for a link that was used, one that ended and one that never was",
            },
            handler: || {
                get(signin::invite_page)
                    .post(signin::invite_post)
                    .layer(DefaultBodyLimit::max(signin::FORM_LIMIT))
            },
        },
        Spec {
            path: signin::OIDC_PATH,
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Public {
                reason: "starts a sign-in with the configured provider: it sends the browser to the provider and serves no wiki data; where no provider is configured it is the generic not-found page",
            },
            handler: || get(signin::oidc::start),
        },
        Spec {
            path: signin::OIDC_CALLBACK_PATH,
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Public {
                reason: "where the provider sends the browser back: it finishes the sign-in only for the browser that started it (the login-state cookie and the state must agree, once) and serves no wiki data",
            },
            handler: || get(signin::oidc::callback),
        },
        Spec {
            path: signin::INVITE_OIDC_ROUTE,
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Public {
                reason: "starts an invitation with the configured provider instead of a password: it sends the browser to the provider and serves no wiki data, and answers the same for a link that was used, one that ended and one that never was",
            },
            handler: || get(signin::oidc::start_invitation),
        },
        Spec {
            path: account::PATH,
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Public {
                reason: "the signed-in person's own account (name, sessions, tokens); it serves no wiki data, and a visitor with no session is sent to sign in",
            },
            handler: || get(account::account_page),
        },
        Spec {
            path: account::NAME_PATH,
            methods: &["POST"],
            web_only: false,
            guard: Guard::Public {
                reason: "saves the signed-in person's own display name; it serves no wiki data and needs a session and its token",
            },
            handler: || post_route_for_account(account::save_name),
        },
        Spec {
            path: account::SESSIONS_END_PATH,
            methods: &["POST"],
            web_only: false,
            guard: Guard::Public {
                reason: "ends one of the signed-in person's own sessions; it serves no wiki data and needs a session and its token",
            },
            handler: || post_route_for_account(account::end_session),
        },
        Spec {
            path: account::TOKENS_PATH,
            methods: &["POST"],
            web_only: false,
            guard: Guard::Public {
                reason: "makes an API token for the signed-in person's own account and shows it once; it serves no wiki data and needs a session and its token",
            },
            handler: || post_route_for_account(account::make_token),
        },
        Spec {
            path: account::TOKENS_REVOKE_PATH,
            methods: &["POST"],
            web_only: false,
            guard: Guard::Public {
                reason: "revokes one of the signed-in person's own API tokens; it serves no wiki data and needs a session and its token",
            },
            handler: || post_route_for_account(account::revoke_token),
        },
        Spec {
            path: account::PASSWORD_PATH,
            methods: &["POST"],
            web_only: false,
            guard: Guard::Public {
                reason: "changes the signed-in person's own password after the current one is checked (throttled and constant-work like sign-in) and ends their other sessions and tokens; it serves no wiki data and needs a session and its token",
            },
            handler: || post_route_for_account(account::change_password),
        },
    ]
}

/// A write of the account page, with the bound on its body.
fn post_route_for_account<H, T>(handler: H) -> MethodRouter<PageState>
where
    H: axum::handler::Handler<T, PageState>,
    T: 'static,
{
    post(handler).layer(DefaultBodyLimit::max(account::FORM_LIMIT))
}

/// The other web pages' entry points.
fn wiki_specs() -> Vec<Spec> {
    vec![
        Spec {
            path: "/-/health",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Public {
                reason: "liveness for the proxy: one word, ok or degraded, no wiki data, the same for everyone",
            },
            handler: || get(probe::health),
        },
        Spec {
            path: LANGUAGE_PATH,
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Public {
                reason: "the language switcher: it lists the languages and sets the visitor's own language cookie; it names no wiki and serves no wiki data",
            },
            handler: || {
                get(pages::language_page)
                    .post(pages::choose_language)
                    .layer(DefaultBodyLimit::max(pages::FORM_LIMIT))
            },
        },
        Spec {
            path: style::ROUTE,
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Public {
                reason: "the one stylesheet: static, the same for everyone, embedded in the binary; it serves no wiki data",
            },
            handler: || get(style::serve),
        },
        Spec {
            path: "/-/wikis",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(wiki::wikis),
        },
        // --- handoff 004 T6: the inbox (account-wide, so outside any wiki's address) and following a page.
        Spec {
            path: "/-/inbox",
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || {
                get(inbox::inbox_page)
                    .post(inbox::mark_read)
                    .layer(DefaultBodyLimit::max(pages::FORM_LIMIT))
            },
        },
        Spec {
            path: "/{slug}/-/watch/{*title}",
            methods: &["POST"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || post(watch::watch).layer(DefaultBodyLimit::max(pages::FORM_LIMIT)),
        },
        Spec {
            path: "/{slug}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(wiki::front),
        },
        Spec {
            path: "/{slug}/-/about",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(wiki::about),
        },
        Spec {
            path: "/{slug}/-/verification",
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || {
                get(wiki::verification)
                    .post(wiki::check_now)
                    .layer(DefaultBodyLimit::max(pages::FORM_LIMIT))
            },
        },
        // --- handoff 003 T5: a page's past. Each opens with the wiki's read check, as every handler does.
        Spec {
            path: "/{slug}/-/history/{*title}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(history::history),
        },
        Spec {
            path: "/{slug}/-/change/{block}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(history::change),
        },
        Spec {
            path: "/{slug}/-/diff/{from}/{to}/{*title}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(history::diff),
        },
        Spec {
            path: "/{slug}/-/at/{block}/{*title}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(history::at),
        },
        Spec {
            path: "/robots.txt",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Public {
                reason: "robots.txt for crawlers: fixed rules and the sitemap addresses of the wikis anyone may read; it names no wiki that is not public",
            },
            handler: || get(discover::robots),
        },
        Spec {
            path: "/{slug}/-/changes",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(changes::changes_page),
        },
        Spec {
            path: "/{slug}/-/changes.atom",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(changes::changes_atom),
        },
        Spec {
            path: "/{slug}/-/search",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(search::search_page),
        },
        Spec {
            path: "/{slug}/-/opensearch.xml",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(discover::opensearch),
        },
        Spec {
            path: "/{slug}/-/health",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(health::health_index),
        },
        Spec {
            path: "/{slug}/-/health/{list}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(health::health_list),
        },
        // --- handoff 005 K-T6: what a reader sees of the knowledge layer (RFC 005 part 2 D-7).
        // --- handoff G-T6 (RFC 006 D-10): a knowledge file that cannot be read is replaced, or retired, by the `moderate` rung.
        Spec {
            path: "/{slug}/-/knowledge/replace",
            methods: &["GET", "HEAD", "POST"],
            web_only: false,
            guard: Guard::Action(Action::Moderate),
            handler: form_route!(
                knowledge::replace::replace_form,
                knowledge::replace::replace_post,
                knowledge::replace::FORM_LIMIT
            ),
        },
        Spec {
            path: "/{slug}/-/claim/{id}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(knowledge::show::claim_page),
        },
        // --- handoff 005 K-T10: a claim's own discussion (RFC 005 part 2 D-11): a comment, by the action a comment on
        // a proposal is made with.
        Spec {
            path: "/{slug}/-/claim/{id}/discuss",
            methods: &["POST"],
            web_only: false,
            guard: Guard::Action(Action::Comment),
            handler: post_route!(knowledge::thread::comment_post, proposals::SMALL_FORM_LIMIT),
        },
        Spec {
            path: "/{slug}/-/why/{*title}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(knowledge::why::why_page),
        },
        Spec {
            path: "/{slug}/-/links/{*title}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(health::links_page),
        },
        Spec {
            path: "/{slug}/-/site.json",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(discover::site_description),
        },
        Spec {
            path: "/{slug}/-/describe/{*title}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(discover::describe_page),
        },
        Spec {
            path: "/{slug}/-/sitemap.xml",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(discover::sitemap),
        },
        Spec {
            path: "/{slug}/-/raw/{*title}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Public {
                reason: "refuses: a page's source is served only on the content origin, so this origin answers every request for it with the generic not-found page and reads nothing",
            },
            handler: || get(raw::raw_refused),
        },
        Spec {
            path: "/{slug}/-/file/{*path}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Public {
                reason: "refuses: an attachment's bytes are served only on the content origin, so this origin answers every request for them with the generic not-found page and reads nothing",
            },
            handler: || get(file::file_refused),
        },
        Spec {
            path: "/{slug}/{*title}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(wiki::view_page),
        },
    ]
}

/// The content origin's entry points: a page's source, byte for byte, and an attachment's bytes (RFC 011 D-1), and nothing else.
fn content_specs() -> Vec<Spec> {
    vec![
        Spec {
            path: "/{slug}/-/raw/{*title}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(raw::raw_content),
        },
        Spec {
            path: "/{slug}/-/file/{*path}",
            methods: &["GET", "HEAD"],
            web_only: false,
            guard: Guard::Action(Action::Read),
            handler: || get(file::file_content),
        },
    ]
}

/// The content origin's declared entry points.
pub fn content_table() -> Result<RouteTable, RouteError> {
    let mut table = RouteTable::new();
    for spec in content_specs() {
        table.register(spec.path, spec.methods, spec.guard)?;
    }
    Ok(table)
}

/// The application origin's declared entry points.
pub fn application_table() -> Result<RouteTable, RouteError> {
    let mut table = RouteTable::new();
    for spec in application_specs() {
        if spec.web_only {
            table.register_web_only(spec.path, spec.methods, spec.guard)?;
        } else {
            table.register(spec.path, spec.methods, spec.guard)?;
        }
    }
    Ok(table)
}

/// The application origin's router, built from its table, serving the wikis `services` reaches (none: every
/// wiki address is then the generic not-found page). Anything not declared is a 404 page in the visitor's
/// language that carries the same headers as every other response.
pub(crate) fn application_with(
    origins: Origins,
    services: Option<Arc<Services>>,
    health: Option<Arc<probe::Gate>>,
) -> Result<Router, RouteError> {
    application_table()?;
    let https = origins.app_origin().scheme() == Scheme::Https;
    let surface = Surface::Application {
        https,
        content_origin: origins.content_origin().to_string(),
    };
    let logged = services.as_ref().map(|s| s.log.clone());
    let state = PageState {
        https,
        services,
        origins: Arc::new(origins),
        health,
    };
    let mut router = Router::new();
    for spec in application_specs() {
        let path = spec.path;
        let route = (spec.handler)();
        // A web-only entry is refused to a bearer token before its handler, before the wiki is looked at: one
        // place, declared in the table, and not a check each handler remembers.
        let route = if spec.web_only {
            route.layer(from_fn(web_only::refuse_a_token))
        } else {
            route
        };
        // Which route took the request, for the line it leaves (RFC 012 D-7): outside the refusal above, so that a refused
        // request is the route's too.
        let route = route.layer(from_fn(move |req, next| {
            request_log::named(path, req, next)
        }));
        router = router.route(spec.path, route);
    }
    Ok(router
        .fallback(api::fallback_not_found)
        .method_not_allowed_fallback(api::fallback_method_not_allowed)
        .with_state(state.clone())
        // Inside the headers: a refusal of a write carries them too. Before every handler: the session's CSRF
        // token is checked before any wiki is looked up (handoff 004 P6).
        .layer(from_fn_with_state(state, csrf::layer))
        .layer(from_fn(move |req, next| {
            headers::layer(surface.clone(), req, next)
        }))
        // Outside everything: the request's id, and the line it leaves when it is answered.
        .layer(from_fn(move |req, next| {
            request_log::traced(logged.clone(), req, next)
        })))
}

/// The content origin's router, built from its table. It serves wiki-authored bytes as inert files and nothing
/// else; everything it does not serve is a plain-text 404 with the content origin's headers (its policy allows
/// no stylesheet and no form, so it answers no page).
pub(crate) fn content_with(
    origins: Origins,
    services: Option<Arc<Services>>,
) -> Result<Router, RouteError> {
    content_table()?;
    let https = origins.content_origin().scheme() == Scheme::Https;
    let surface = Surface::Content {
        https,
        image_corp: origins.image_corp(),
    };
    let logged = services.as_ref().map(|s| s.log.clone());
    let mut router = Router::new();
    for spec in content_specs() {
        let path = spec.path;
        router = router.route(
            spec.path,
            (spec.handler)().layer(from_fn(move |req, next| {
                request_log::named(path, req, next)
            })),
        );
    }
    Ok(router
        .fallback(pages::plain_not_found)
        .with_state(PageState {
            https,
            services,
            origins: Arc::new(origins),
            health: None,
        })
        .layer(from_fn(move |req, next| {
            headers::layer(surface.clone(), req, next)
        }))
        .layer(from_fn(move |req, next| {
            request_log::traced(logged.clone(), req, next)
        })))
}

/// Both origins behind one listener, serving no wiki (every wiki address is then the generic not-found page).
pub fn site(config: &WebConfig) -> Result<Router, RouteError> {
    site_with(config, None)
}

/// Both origins behind one listener, serving the wikis `services` reaches.
pub fn site_with(
    config: &WebConfig,
    services: Option<Arc<Services>>,
) -> Result<Router, RouteError> {
    site_with_health(config, services, None)
}

/// [`site_with`], with `/-/health` answering what `health` finds (store, prikk and keys; RFC 012 D-5). Without a gate it is the fixed
/// `ok`.
pub fn site_with_health(
    config: &WebConfig,
    services: Option<Arc<Services>>,
    health: Option<Arc<probe::Gate>>,
) -> Result<Router, RouteError> {
    let origins = Origins::new(
        config.app_origin.clone(),
        config.content_origin.clone(),
        config.image_corp,
    );
    let dispatch = Dispatch::new(
        application_with(origins.clone(), services.clone(), health)?,
        content_with(origins, services)?,
        config.app_origin.clone(),
        config.content_origin.clone(),
    );
    Ok(Router::new().fallback_service(dispatch))
}

#[cfg(test)]
mod tests;

/// The router of `request_log`'s tests: two routes with `named` on each and `traced` outside, as the real table is built. It lives
/// here because only this file registers routes (the boundary gate, ENF-3).
#[cfg(test)]
pub(crate) fn request_log_test_router(sink: crate::request_log::Sink) -> Router {
    use crate::logline::{Line, blocking};
    use crate::request_log::{named, traced};

    let write_a_line = {
        let sink = sink.clone();
        move || {
            let sink = sink.clone();
            async move {
                // On the task, and on a blocking thread: both are the request's.
                Line::warn("test.on_task").emit(&*sink);
                let _ = blocking(move || Line::warn("test.on_thread").emit(&*sink)).await;
                "done"
            }
        }
    };
    Router::new()
        .route(
            "/{slug}/-/thing/{id}",
            get(write_a_line).layer(from_fn(|req, next| {
                named("/{slug}/-/thing/{id}", req, next)
            })),
        )
        .layer(from_fn(move |req, next| {
            let sink = Some(sink.clone());
            traced(sink, req, next)
        }))
}
