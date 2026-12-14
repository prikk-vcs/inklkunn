//! Following a page, or the pages under a title (`POST /<slug>/-/watch/<Title>`; RFC 004 D-9, RD-8; handoff 004
//! T6): the handler a "follow this page" button on a page posts to. The button itself is the page view's, and
//! arrives with the proposal page's wiring; this is the other half.
//!
//! The form has two fields: `scope` (`page`, the default, or `namespace`: the pages under the title) and `do`
//! (`watch`, the default, or `unwatch`). The answer is a page that says what is now true, with a way back and a
//! way to the inbox. Nothing is changed by a `GET`.
//!
//! **The order of the checks is the order of what may be told.** The form must come from this site. A wiki the
//! visitor may not read, or that is not there, is the generic not-found page, identically. Only then is an
//! account asked for: a visitor with none, in a wiki they may read, is told in words that an account is needed.
//! A title that cannot name a page is the same not-found page, and so is a page the account may not read (the
//! rule that decides is the one every read goes through), so following is no way to find out what exists.

use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use inklkunn_core::inbox::{InboxError, namespace_target, page_target};
use inklkunn_store::WatchTarget;

use crate::catalog::Key;
use crate::csrf::Decided;
use crate::logline::Line;
use crate::logline::vocabulary::event;
use crate::pages::{Page, PageState, answer, render_form_refused};
use crate::url::encode_title;
use crate::wiki::{Choice, blocking, generic_not_found, notice, open_as, render_failed};

/// The wiki a request is about, if the principal the CSRF layer decided on may read it; and the services.
async fn resolve_deciding(
    state: &PageState,
    decided: Decided,
    slug: String,
) -> Option<(
    std::sync::Arc<crate::services::Services>,
    inklkunn_store::WikiRecord,
)> {
    let services = state.services.clone()?;
    let for_work = services.clone();
    let wiki = blocking(move || open_as(&for_work, &decided.principal(), &slug))
        .await
        .flatten()?;
    Some((services, wiki))
}

/// What was done.
enum Done {
    Followed(WatchTarget),
    Stopped(WatchTarget),
    NeedsAccount,
    Full,
    NotFound,
    Maintenance,
}

/// `POST /{slug}/-/watch/{*title}`.
pub(crate) async fn watch(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    decided: Decided,
    path: Result<Path<(String, String)>, PathRejection>,
    form: crate::proposals::urlencoded::Raw,
) -> Response {
    let page = page.without_switcher();
    let Ok(Path((slug, title))) = path else {
        return generic_not_found(&page);
    };
    if !crate::lang::from_this_site(&headers) {
        return answer(StatusCode::FORBIDDEN, &page, render_form_refused(&page));
    }
    let Some((services, wiki)) = resolve_deciding(&state, decided.clone(), slug).await else {
        return generic_not_found(&page);
    };
    // The body is read as fields only now, after the checks above (corrections P11).
    let Ok(form) = crate::proposals::urlencoded::fields(&headers, form) else {
        return generic_not_found(&page);
    };
    let namespace = form.get("scope").is_some_and(|v| v == "namespace");
    let stop = form.get("do").is_some_and(|v| v == "unwatch");
    let (for_work, record, wanted) = (services.clone(), wiki.clone(), title.clone());
    let done = blocking(move || {
        let principal = decided.principal();
        let target = if namespace {
            namespace_target(&wanted)
        } else {
            page_target(&wanted)
        };
        let Ok(target) = target else {
            return Done::NotFound;
        };
        let result = if stop {
            for_work
                .inbox
                .unwatch(&principal, &record, &target)
                .map(|_| Done::Stopped(target.clone()))
        } else {
            for_work
                .inbox
                .watch(&principal, &record, target.clone())
                .map(|_| Done::Followed(target.clone()))
        };
        match result {
            Ok(done) => done,
            Err(InboxError::NeedsAccount) => Done::NeedsAccount,
            Err(InboxError::TooManyWatches) => Done::Full,
            Err(InboxError::NotAllowed | InboxError::BadTitle(_)) => Done::NotFound,
            Err(InboxError::Store(inklkunn_store::StoreError::UnderRemoval)) => Done::Maintenance,
            Err(InboxError::Store(e)) => {
                Line::warn(event::WATCH_NOT_RECORDED)
                    .kind(e.log_kind())
                    .emit(&*for_work.log);
                Done::NotFound
            }
        }
    })
    .await;
    let t = page.t();
    let back = Choice {
        label: t.msg(Key::WatchBack).with("title", &title).text(),
        href: format!("/{}/{}", wiki.slug, encode_title(&title)),
    };
    let inbox = Choice {
        label: page.get(Key::WatchToInbox),
        href: crate::inbox::PATH.to_owned(),
    };
    let (status, heading, text) = match done {
        None => return render_failed(&page),
        Some(Done::NotFound) => return generic_not_found(&page),
        Some(Done::Maintenance) => {
            return crate::wiki::maintenance_notice(&page, &wiki, vec![back, inbox]);
        }
        Some(Done::NeedsAccount) => (
            StatusCode::FORBIDDEN,
            Key::InboxAccountHeading,
            page.get(Key::WatchAccountBody),
        ),
        Some(Done::Full) => (
            StatusCode::CONFLICT,
            Key::WatchHeadingFull,
            page.get(Key::WatchFullBody),
        ),
        Some(Done::Followed(target)) => (
            StatusCode::OK,
            Key::WatchHeadingFollowed,
            t.msg(match target {
                WatchTarget::Page(_) => Key::WatchPageFollowed,
                WatchTarget::Namespace(_) => Key::WatchNamespaceFollowed,
            })
            .with("title", &title)
            .text(),
        ),
        Some(Done::Stopped(target)) => (
            StatusCode::OK,
            Key::WatchHeadingStopped,
            t.msg(match target {
                WatchTarget::Page(_) => Key::WatchPageStopped,
                WatchTarget::Namespace(_) => Key::WatchNamespaceStopped,
            })
            .with("title", &title)
            .text(),
        ),
    };
    notice(
        &page,
        &wiki,
        status,
        heading,
        vec![text],
        vec![back, inbox],
        None,
    )
}
