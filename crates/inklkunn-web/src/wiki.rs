//! A wiki's own pages (RFC 003 D-1, D-5; handoff 003 T4): the front door, a page, the page that is not there,
//! the verification page, the about page and the list of wikis.
//!
//! **Every handler begins the same way** ([`open`]): who is asking, which wiki the slug names, and whether that
//! principal may read it. A wiki that does not exist and a wiki the principal may not read produce **the same
//! answer** (the generic not-found page, byte for byte), and cost the same to ask about, so an address cannot be
//! used to find out which wikis exist (RFC 002 D-2; threat model INV-4). Nothing of a wiki is read before that.
//!
//! **The badge is the record's.** It is read from the wiki record fetched for this request, never from a cache
//! (RFC 003 D-5; INV-5, INV-6); a page served stale says *Could not be checked now* whatever the record says,
//! because the server could not ask just now and must not repeat an old verdict as if it were current.
//!
//! The blocking calls (the stores, prikk) run on a blocking thread; templates render on the async one.

use std::fmt;
use std::sync::Arc;

use askama::Template;
use askama::filters::HtmlSafe;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use inklkunn_core::message::ImportNotice;
use inklkunn_core::protection::{Notice, titles_of};
use inklkunn_core::read::{PageImport, Via};
use inklkunn_core::read::{
    PageOutcome, PageProblem, Presentation, ReadError, RedirectProblem, RedirectedBy,
};
use inklkunn_core::{Action, CheckOutcome, Declined, NotChecked, PageView, Resource, SafeHtml};
use inklkunn_store::{Slug, VerificationState, WikiId, WikiRecord};

use crate::catalog::{Key, Rich, T};
use crate::discover::{Origins, Subject};
use crate::knowledge::marks::{self, BodyPart, ParagraphClaim};
use crate::knowledge::paths as knowledge_paths;
use crate::logline::Line;
use crate::logline::vocabulary::event;
use crate::pages::{self, Page, PageState, answer, render_form_refused};
use crate::present::WikiLinks;
use crate::services::Services;
use crate::signed::Signing;
use crate::time::utc_minutes;
use crate::url::{page_address, view_ref};

// ------------------------------------------------------------------------------------ the shared start

/// The wiki a request is about, if the principal may read it. `None` is the one answer for "no such wiki" and
/// "not yours to read".
pub(crate) fn open(services: &Services, headers: &HeaderMap, slug: &str) -> Option<WikiRecord> {
    open_as(services, &services.identity.principal(headers), slug)
}

/// [`open`] for a principal already known (a write's, decided once by the CSRF layer).
pub(crate) fn open_as(
    services: &Services,
    principal: &inklkunn_core::Principal,
    slug: &str,
) -> Option<WikiRecord> {
    let record = Slug::new(slug)
        .ok()
        .and_then(|slug| services.wikis.by_slug(&slug).ok());
    // The same lookups and the same decision whether the wiki is there or not.
    let id = record
        .as_ref()
        .map_or_else(WikiId::new, |record| record.id.clone());
    let decision =
        services
            .authorizer
            .authorize(principal, Action::Read, &Resource::Wiki { wiki: id });
    record.filter(|_| decision.is_allowed())
}

/// Run `work` on a blocking thread (the stores and prikk block).
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    // With the request the caller is serving, so that what the work logs is that request's.
    crate::logline::blocking(work).await
}

pub(crate) fn render_failed(page: &Page) -> Response {
    pages::plain(
        StatusCode::INTERNAL_SERVER_ERROR,
        page.t().lang(),
        page.get(Key::PageRenderFailed),
    )
}

/// The one answer for a wiki that is not there (or not readable).
pub(crate) fn generic_not_found(page: &Page) -> Response {
    answer(StatusCode::NOT_FOUND, page, pages::render_not_found(page))
}

// ------------------------------------------------------------------------------------ view models

/// HTML that has passed the sanitizer, as a template prints it: unescaped, because it was made safe already.
pub(crate) struct Body(pub(crate) SafeHtml);

impl fmt::Display for Body {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl HtmlSafe for Body {}

/// What every page of a wiki shows above its heading: the wiki's name and the addresses of its own pages.
pub(crate) struct Shell {
    pub(crate) name: String,
    pub(crate) front: String,
    pub(crate) about: String,
    pub(crate) verification: String,
    pub(crate) changes: String,
    pub(crate) proposals: String,
    pub(crate) search: String,
    pub(crate) health: String,
    pub(crate) wikis: &'static str,
}

const WIKIS_PATH: &str = "/-/wikis";

impl Shell {
    pub(crate) fn of(wiki: &WikiRecord) -> Shell {
        let base = format!("/{}", wiki.slug);
        Shell {
            name: wiki.display_name.as_str().to_owned(),
            about: format!("{base}/-/about"),
            verification: format!("{base}/-/verification"),
            changes: format!("{base}/-/changes"),
            proposals: crate::proposals::paths::list(wiki.slug.as_str()),
            search: format!("{base}/-/search"),
            health: format!("{base}/-/health"),
            front: base,
            wikis: WIKIS_PATH,
        }
    }
}

pub(crate) struct TocItem {
    level: u8,
    id: String,
    text: String,
}

pub(crate) struct Choice {
    pub(crate) label: String,
    pub(crate) href: String,
}

/// The badge: the four labels, said in the sentence the catalog gives, linked to the verification page. It
/// reads the **last verdict**; a check that could not run never replaces one (handoff 003, review R1). *Could
/// not be checked now* is what it says when the page itself is served stale, and when there is no verdict yet
/// but an attempt was made.
pub(crate) fn badge(t: T, wiki: &WikiRecord, stale: bool) -> Rich {
    let key = if stale {
        Key::AssuranceCouldNotBeCheckedNow
    } else {
        match (wiki.verification.state, wiki.last_attempt) {
            (VerificationState::Verified, _) => Key::AssuranceVerified,
            (VerificationState::Failed, _) => Key::AssuranceVerificationFailed,
            (VerificationState::Unknown, Some(_)) => Key::AssuranceCouldNotBeCheckedNow,
            (VerificationState::Unknown, None) => Key::AssuranceNotCheckedYet,
        }
    };
    t.msg(Key::BadgeSentence)
        .link(
            "state",
            t.get(key),
            format!("/{}/-/verification", wiki.slug),
        )
        .html()
}

// ------------------------------------------------------------------------------------ the templates

#[derive(Template)]
#[template(path = "wiki_page.html")]
struct PageTpl<'a> {
    page: &'a Page,
    shell: &'a Shell,
    title: String,
    heading: String,
    view_note: Option<String>,
    notes: Vec<String>,
    stale: Option<String>,
    /// The lines of the notice of an import, for a page that has an imported change (the history page's own sentences); empty for any
    /// other.
    imported: Vec<String>,
    /// The protections in force on the page, in the one display.
    protections: Vec<crate::protections::NoticeView>,
    /// The way to the form that puts a temporary protection in place, for whoever may.
    protect: Option<Choice>,
    contents_label: String,
    toc: Vec<TocItem>,
    body_lang: Option<String>,
    /// The body, cut where a paragraph that holds a claim ends and printed in order with its links (one part, the
    /// whole body, for a page with no claims).
    body: Vec<BodyPart>,
    license: String,
    badge: Rich,
    history_href: String,
    /// The link to the page that shows where each paragraph came from (not offered on a permalink).
    why_href: Option<String>,
    banner: Option<Banner>,
    propose: Option<ProposeLinks>,
}

/// The ways to propose a change to a page, and to read what has been said about it.
pub(crate) struct ProposeLinks {
    pub(crate) change: Choice,
    pub(crate) part: Choice,
    pub(crate) talk: Choice,
}

/// What stands above a page that is not the page as it is now (a permalink, handoff 003 T5): sentences with
/// their links, built from catalog messages.
pub(crate) struct Banner {
    pub(crate) lines: Vec<Rich>,
}

/// How a page differs from a plain page view: its own `<title>` and a banner (a permalink).
pub(crate) struct Variant {
    pub(crate) title: Option<String>,
    pub(crate) banner: Option<Banner>,
    /// What signed the addresses the page's body writes on the content origin, when the wiki is one anonymous may not read (RFC 011
    /// D-4): the page's own link to its source is signed with it, and the page is told never to be stored.
    pub(crate) signing: Option<Signing>,
}

#[derive(Template)]
#[template(path = "wiki_notice.html")]
struct NoticeTpl<'a> {
    page: &'a Page,
    shell: &'a Shell,
    title: String,
    heading: String,
    paragraphs: Vec<String>,
    choices: Vec<Choice>,
    /// The ways to a curation form a refusal offers (K39): their words carry markup, which a [`Choice`]'s do not.
    offers: crate::knowledge::curate::Offers,
    propose: Option<Choice>,
}

struct CheckView {
    lines: Vec<String>,
    stages: Vec<String>,
}

#[derive(Template)]
#[template(path = "verification.html")]
struct VerificationTpl<'a> {
    page: &'a Page,
    shell: &'a Shell,
    title: String,
    badge: Rich,
    state_sentence: String,
    /// When the last verdict is a failure that a key retirement recorded (handoff 004, P2′, Q5): the sentence that says
    /// so, from the stored verdict (so on every load); the label above it does not change.
    explained: Option<String>,
    checked_at: Option<String>,
    attempt_at: Option<String>,
    result: Option<CheckView>,
    action: String,
}

#[derive(Template)]
#[template(path = "about.html")]
struct AboutTpl<'a> {
    page: &'a Page,
    shell: &'a Shell,
    title: String,
    heading: String,
    license: String,
    view: String,
    views_href: String,
    views_label: String,
    people_href: String,
    people_label: String,
    policy_href: String,
    policy_label: String,
    badge: Rich,
    preview: bool,
}

struct WikiItem {
    name: String,
    href: String,
}

#[derive(Template)]
#[template(path = "wikis.html")]
struct WikisTpl<'a> {
    page: &'a Page,
    wikis: Vec<WikiItem>,
}

// ------------------------------------------------------------------------------------ small helpers

pub(crate) fn notice(
    page: &Page,
    wiki: &WikiRecord,
    status: StatusCode,
    heading: Key,
    paragraphs: Vec<String>,
    choices: Vec<Choice>,
    propose: Option<Choice>,
) -> Response {
    notice_offering(
        page,
        wiki,
        status,
        heading,
        paragraphs,
        choices,
        Default::default(),
        propose,
    )
}

/// [`notice`] with the ways to a curation form a refusal offers, after the choices.
#[allow(clippy::too_many_arguments)]
pub(crate) fn notice_offering(
    page: &Page,
    wiki: &WikiRecord,
    status: StatusCode,
    heading: Key,
    paragraphs: Vec<String>,
    choices: Vec<Choice>,
    offers: crate::knowledge::curate::Offers,
    propose: Option<Choice>,
) -> Response {
    let shell = Shell::of(wiki);
    let page = &page.wiki_head(wiki, Subject::Wiki);
    let rendered = NoticeTpl {
        page,
        shell: &shell,
        title: page
            .t()
            .msg(Key::TitlePage)
            .with("page", page.get(heading))
            .with("wiki", wiki.display_name.as_str())
            .product()
            .text(),
        heading: page.get(heading),
        paragraphs,
        choices,
        offers,
        propose,
    }
    .render();
    answer(status, page, rendered)
}

/// **The page of a write the store refused because a permanent removal of the wiki is under way** (RFC 013 D-11; RM-H12): the
/// maintenance sentence, `503`, and when to try again. Nothing was changed.
pub(crate) fn maintenance_notice(page: &Page, wiki: &WikiRecord, back: Vec<Choice>) -> Response {
    let t = page.t();
    let mut response = notice(
        page,
        wiki,
        StatusCode::SERVICE_UNAVAILABLE,
        Key::OutcomeMaintenance,
        vec![t.get(Key::OutcomeNoteMaintenance)],
        back,
        None,
    );
    response
        .headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
    response
}

pub(crate) fn with_retry_after(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from_static("30"));
    response
}

pub(crate) fn services_of(state: &PageState) -> Option<Arc<Services>> {
    state.services.clone()
}

// ------------------------------------------------------------------------------------ the page itself

/// `GET /{slug}`: the front door. The wiki's start page is the page titled *Home*, and a wiki with none shows
/// its about page, which always exists.
pub(crate) async fn front(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    slug: Result<Path<String>, PathRejection>,
) -> Response {
    let Ok(Path(slug)) = slug else {
        return generic_not_found(&page);
    };
    let Some(services) = services_of(&state) else {
        return generic_not_found(&page);
    };
    let slug_for_work = slug.clone();
    let target = blocking(move || {
        let wiki = open(&services, &headers, &slug_for_work)?;
        let home = services.read.lookup(&wiki, None, "Home").ok();
        let has_home = matches!(home, Some(inklkunn_core::read::Lookup::Found(_)));
        Some(if has_home {
            format!("/{}/Home", wiki.slug)
        } else {
            format!("/{}/-/about", wiki.slug)
        })
    })
    .await
    .flatten();
    match target {
        Some(location) => redirect(&location),
        None => generic_not_found(&page),
    }
}

pub(crate) fn redirect(location: &str) -> Response {
    match HeaderValue::from_str(location) {
        Ok(value) => (StatusCode::SEE_OTHER, [(header::LOCATION, value)]).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The page shown for a title that leads to no page: the 404 that invites it.
pub(crate) fn missing_page(page: &Page, wiki: &WikiRecord, title: &str) -> Response {
    present(
        page,
        Shown::Missing {
            wiki: Box::new(wiki.clone()),
            title: title.trim().to_owned(),
        },
    )
}

/// What a request for a page came to, before any template.
pub(crate) enum Shown {
    NotFound,
    Found {
        wiki: Box<WikiRecord>,
        view: Box<PageView>,
        asked: String,
        view_name: Option<String>,
        /// The claims said in the page's paragraphs, from the knowledge index of the tip.
        claims: Box<[ParagraphClaim]>,
        /// The protections in force on the page, for whoever may read it (RFC 006 D-7): one display for both kinds.
        protections: Box<[Notice]>,
        /// What signed the page's content-origin addresses, for a wiki that anonymous may not read (RFC 011 D-4).
        signing: Option<Signing>,
        /// May the reader put a temporary protection in place? Only a hint for a link: the form and the act ask again.
        may_protect: bool,
        /// The notice of the import, when the page has an imported change (maintenance N-1; M67): none for any other page, and
        /// while the writes index cannot say. Said in the reader's language where the page is drawn.
        imported: Option<Box<ImportNotice>>,
    },
    Missing {
        wiki: Box<WikiRecord>,
        title: String,
    },
    /// A page that was removed (RFC 006 D-10): the page that says so, `410`.
    Removed(Box<crate::removed::Gone>),
    Ambiguous {
        wiki: Box<WikiRecord>,
        title: String,
        candidates: Vec<(String, String)>,
    },
    BrokenRedirect {
        wiki: Box<WikiRecord>,
        from: String,
        problem: RedirectProblem,
    },
    Unreadable {
        wiki: Box<WikiRecord>,
        problem: PageProblem,
    },
    NoSuchView {
        wiki: Box<WikiRecord>,
        view: String,
    },
    /// A view that was closed outside inklkunn (maintenance M0-16): the page says so, and nothing of the view is read.
    ClosedView {
        wiki: Box<WikiRecord>,
        view: String,
    },
    InvalidTitle {
        wiki: Box<WikiRecord>,
    },
    Unavailable {
        wiki: Box<WikiRecord>,
    },
    /// The text of a block cannot be checked yet (RFC 006 D-8, correction L-11): no text, and **no tombstone**.
    NotChecked {
        wiki: Box<WikiRecord>,
    },
}

/// The page for a view the wiki has no open view of: **closed**, where it was closed outside inklkunn, and *no such view*
/// otherwise. `view` is the full ref name.
pub(crate) fn no_open_view(services: &Services, wiki: Box<WikiRecord>, view: &str) -> Shown {
    let name = view.strip_prefix("heads/").unwrap_or(view).to_owned();
    if services.read.view_is_closed(&wiki, view) {
        Shown::ClosedView { wiki, view: name }
    } else {
        Shown::NoSuchView { wiki, view: name }
    }
}

/// The page of a wiki whose **default view is closed** outside inklkunn, for a surface that reads that view's tip (M0-18), else
/// `None`. It reads the wiki's tip and a list of names, which a request blocks on.
pub(crate) fn closed_default(services: &Services, wiki: &WikiRecord) -> Option<Shown> {
    let view = services.read.closed_default_view(wiki)?;
    let name = view.strip_prefix("heads/").unwrap_or(&view).to_owned();
    Some(Shown::ClosedView {
        wiki: Box::new(wiki.clone()),
        view: name,
    })
}

/// [`closed_default`], on a blocking thread, for a handler that has not got one.
pub(crate) async fn closed_default_async(
    services: &Arc<Services>,
    wiki: &WikiRecord,
) -> Option<Shown> {
    let (services, wiki) = (services.clone(), wiki.clone());
    blocking(move || closed_default(&services, &wiki))
        .await
        .flatten()
}

fn read_page(
    services: &Services,
    origins: &Origins,
    headers: &HeaderMap,
    t: T,
    slug: &str,
    raw_rest: &str,
) -> Shown {
    let Some(wiki) = open(services, headers, slug) else {
        return Shown::NotFound;
    };
    let wiki = Box::new(wiki);
    let Some(address) = page_address(raw_rest) else {
        return Shown::InvalidTitle { wiki };
    };
    let (view_name, view_full) = match &address.view {
        None => (None, None),
        Some(name) => match view_ref(name) {
            Some(full) => (Some(name.clone()), Some(full)),
            None => {
                return Shown::NoSuchView {
                    wiki,
                    view: name.clone(),
                };
            }
        },
    };
    // The page's images are the wiki's files, on the content origin (RFC 011 D-3), and signed where the wiki is one that anonymous may
    // not read (D-4).
    let signing = services.signing_for(&wiki);
    let links = WikiLinks::new(t, wiki.slug.as_str(), view_name.as_deref())
        .with_files(origins, signing.clone());
    match services
        .read
        .page(&wiki, view_full.as_deref(), &address.title, &links)
    {
        Ok(PageOutcome::Found(view)) => {
            // Asked of the authorizer, which answers only a reader of the wiki and decides nothing here (C-3g).
            let principal = services.identity.principal(headers);
            let protections = services.authorizer.protections_on_change(
                &principal,
                &wiki.id,
                std::slice::from_ref(&view.path),
            );
            // The notice of an import, for a page that has an imported change, from the writes index and the held log: omitted,
            // never wrong, while the index cannot say (the cost of a view is `PageImport`'s account).
            let imported = match services
                .read
                .page_import(&wiki, view_full.as_deref(), &view.path)
            {
                PageImport::Imported(notice) => Some(notice),
                PageImport::NotImported | PageImport::Unsettled => None,
            };
            Shown::Found {
                claims: marks::for_page(services, &wiki, view_full.as_deref(), &view)
                    .into_boxed_slice(),
                protections: protections.into_boxed_slice(),
                may_protect: services.authorizer.may_moderate(&principal, &wiki.id),
                imported,
                signing,
                wiki,
                view,
                asked: address.title,
                view_name,
            }
        }
        Ok(PageOutcome::Missing { title }) => {
            // The history says whether the title was a page that was removed (410), or never one (404, as before).
            match crate::removed::look(
                services,
                headers,
                t,
                &wiki,
                view_full.as_deref(),
                view_name.as_deref(),
                &title,
            ) {
                crate::removed::Look::Gone(gone) => Shown::Removed(gone),
                crate::removed::Look::Never => Shown::Missing { wiki, title },
                crate::removed::Look::Unavailable => Shown::Unavailable { wiki },
            }
        }
        Ok(PageOutcome::Ambiguous { candidates }) => Shown::Ambiguous {
            candidates: candidates
                .iter()
                .map(|c| (c.title.clone(), links.page_href(&c.title)))
                .collect(),
            wiki,
            title: address.title,
        },
        Ok(PageOutcome::BrokenRedirect { from, problem }) => Shown::BrokenRedirect {
            wiki,
            from: from.title,
            problem,
        },
        Err(ReadError::InvalidTitle(_)) => Shown::InvalidTitle { wiki },
        Err(ReadError::NoSuchView(view)) => no_open_view(services, wiki, &view),
        Err(ReadError::PageUnreadable(problem)) => Shown::Unreadable { wiki, problem },
        Err(ReadError::NotCheckedYet) => Shown::NotChecked { wiki },
        Err(ReadError::CouldNotBeReadNow(cause)) => {
            Line::warn(event::PAGE_READ_FAILED)
                .wiki(&wiki.id)
                .kind(cause.log_kind())
                .emit(&*services.log);
            // The newest could not be asked for: the last version this server has, if it has one, says so.
            match services
                .read
                .stale_page(&wiki, view_full.as_deref(), &address.title, &links)
            {
                Some(view) => Shown::Found {
                    wiki,
                    view: Box::new(view),
                    asked: address.title,
                    view_name,
                    claims: Box::default(),
                    protections: Box::default(),
                    signing: None,
                    may_protect: false,
                    imported: None,
                },
                None => Shown::Unavailable { wiki },
            }
        }
    }
}

/// `GET /{slug}/{title}` and `GET /{slug}/~{view}/{title}`.
pub(crate) async fn view_page(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    // An address under the API's prefix that no endpoint took is answered in the API's own form, never as a
    // page that does not exist.
    if crate::api::is_api_path(uri.path()) {
        return crate::api::not_found(&headers);
    }
    let Some(services) = services_of(&state) else {
        return generic_not_found(&page);
    };
    // The raw path decides what is a view and what is a title (see `url`), and an address that cannot be
    // decoded is a page like any other refusal, not axum's bare 400.
    let (raw_slug, raw_rest) = uri
        .path()
        .strip_prefix('/')
        .and_then(|p| p.split_once('/'))
        .map(|(slug, rest)| (slug.to_owned(), rest.to_owned()))
        .unwrap_or_default();
    let Some(slug) = crate::url::decode(&raw_slug) else {
        return generic_not_found(&page);
    };
    let t = page.t();
    let slug_for_work = slug.clone();
    let origins = state.origins.clone();
    let shown =
        blocking(move || read_page(&services, &origins, &headers, t, &slug_for_work, &raw_rest))
            .await;
    let Some(shown) = shown else {
        return render_failed(&page);
    };
    present(&page, shown)
}

pub(crate) fn present(page: &Page, shown: Shown) -> Response {
    let t = page.t();
    match shown {
        Shown::NotFound => generic_not_found(page),
        Shown::Found {
            wiki,
            view,
            asked,
            view_name,
            claims,
            protections,
            signing,
            may_protect,
            imported,
        } => {
            let imported = crate::history::notice_lines(t, imported.as_deref());
            found_marked(
                page,
                &wiki,
                &view,
                &asked,
                view_name.as_deref(),
                Variant {
                    title: None,
                    banner: None,
                    signing,
                },
                &claims,
                Beside {
                    notices: &protections,
                    may_protect,
                    imported: &imported,
                },
            )
        }
        Shown::Missing { wiki, title } => notice(
            page,
            &wiki,
            StatusCode::NOT_FOUND,
            Key::MissingHeading,
            vec![
                t.msg(Key::MissingBody)
                    .with("title", &title)
                    .with("wiki", wiki.display_name.as_str())
                    .text(),
                page.get(Key::MissingInvite),
            ],
            Vec::new(),
            Some(Choice {
                label: page.get(Key::ProposeNewPageLink),
                href: crate::proposals::paths::new_page(wiki.slug.as_str(), Some(title.as_str())),
            }),
        ),
        Shown::Removed(gone) => crate::removed::present(page, *gone),
        Shown::Ambiguous {
            wiki,
            title,
            candidates,
        } => notice(
            page,
            &wiki,
            StatusCode::OK,
            Key::AmbiguousHeading,
            vec![t.msg(Key::AmbiguousBody).with("title", &title).text()],
            candidates
                .into_iter()
                .map(|(label, href)| Choice { label, href })
                .collect(),
            None,
        ),
        Shown::BrokenRedirect {
            wiki,
            from,
            problem,
        } => {
            let sentence = match problem {
                RedirectProblem::Dangling { target } => t
                    .msg(Key::RedirectDangling)
                    .with("title", &from)
                    .with("target", &target)
                    .text(),
                RedirectProblem::Loop => t.msg(Key::RedirectLoop).with("title", &from).text(),
                RedirectProblem::TooLong => t.msg(Key::RedirectTooLong).with("title", &from).text(),
            };
            notice(
                page,
                &wiki,
                StatusCode::NOT_FOUND,
                Key::RedirectHeading,
                vec![sentence],
                Vec::new(),
                None,
            )
        }
        Shown::Unreadable { wiki, problem } => {
            let sentence = match problem {
                PageProblem::NotUtf8 => page.get(Key::UnreadableNotText),
                PageProblem::Frontmatter(_) => page.get(Key::UnreadableInfo),
                PageProblem::FrontmatterTooLong => page.get(Key::UnreadableInfoLong),
                PageProblem::Hidden => page.get(Key::TombstoneAtHidden),
            };
            notice(
                page,
                &wiki,
                StatusCode::UNPROCESSABLE_ENTITY,
                Key::UnreadableHeading,
                vec![sentence, page.get(Key::UnreadableAdvice)],
                Vec::new(),
                None,
            )
        }
        Shown::NoSuchView { wiki, view } => notice(
            page,
            &wiki,
            StatusCode::NOT_FOUND,
            Key::NoViewHeading,
            vec![t.msg(Key::NoViewBody).with("view", &view).text()],
            Vec::new(),
            None,
        ),
        Shown::ClosedView { wiki, view } => notice(
            page,
            &wiki,
            StatusCode::NOT_FOUND,
            Key::ClosedViewHeading,
            vec![t.msg(Key::ClosedViewBody).with("view", &view).text()],
            Vec::new(),
            None,
        ),
        Shown::InvalidTitle { wiki } => notice(
            page,
            &wiki,
            StatusCode::NOT_FOUND,
            Key::InvalidTitleHeading,
            vec![page.get(Key::InvalidTitleBody)],
            Vec::new(),
            None,
        ),
        Shown::Unavailable { wiki } => with_retry_after(notice(
            page,
            &wiki,
            StatusCode::SERVICE_UNAVAILABLE,
            Key::UnavailableHeading,
            vec![page.get(Key::UnavailableBody)],
            Vec::new(),
            None,
        )),
        Shown::NotChecked { wiki } => with_retry_after(notice(
            page,
            &wiki,
            StatusCode::SERVICE_UNAVAILABLE,
            Key::UncheckedHeading,
            vec![page.get(Key::UncheckedBody)],
            Vec::new(),
            None,
        )),
    }
}

/// A page, drawn: the page view, and the permalink, which differs in its title and its banner and offers no
/// proposal (a change is proposed against the page as it is).
pub(crate) fn found_with(
    page: &Page,
    wiki: &WikiRecord,
    view: &PageView,
    asked: &str,
    view_name: Option<&str>,
    variant: Variant,
) -> Response {
    found_marked(
        page,
        wiki,
        view,
        asked,
        view_name,
        variant,
        &[],
        Beside {
            notices: &[],
            may_protect: false,
            imported: &[],
        },
    )
}

/// What a page says beside its body: the protections in force and whether to offer the form that sets one, and the lines of the
/// notice of an import when the page has an imported change (empty for any other page).
struct Beside<'a> {
    notices: &'a [Notice],
    may_protect: bool,
    imported: &'a [String],
}

/// [`found_with`], with the claims said in the page's paragraphs (each claimed paragraph carries its one link) and what the page
/// says beside its body ([`Beside`]).
#[allow(clippy::too_many_arguments)]
fn found_marked(
    page: &Page,
    wiki: &WikiRecord,
    view: &PageView,
    asked: &str,
    view_name: Option<&str>,
    variant: Variant,
    claims: &[ParagraphClaim],
    beside: Beside<'_>,
) -> Response {
    let t = page.t();
    let shell = Shell::of(wiki);
    let mut notes = Vec::new();
    match &view.redirected_from {
        Some(from) if from.by == RedirectedBy::Alias => {
            notes.push(t.msg(Key::PageAliasFrom).with("title", &from.title).text())
        }
        Some(from) => notes.push(
            t.msg(Key::PageRedirectedFrom)
                .with("title", &from.title)
                .text(),
        ),
        None if !matches!(view.via, Via::Exact | Via::Alias) => {
            notes.push(t.msg(Key::PageMatchedLoosely).with("title", asked).text())
        }
        None => {}
    }
    let license = view
        .meta
        .license
        .clone()
        .unwrap_or_else(|| wiki.default_license.clone());
    let heading = view.meta.title.clone();
    // The title the repository path spells: what a protection is set on (not the title the page's information block says).
    let page_title = titles_of([view.path.as_str()])
        .into_iter()
        .next()
        .unwrap_or_default();
    let signed = variant.signing.as_ref().is_some_and(Signing::can_sign);
    let page = &page.wiki_head(
        wiki,
        Subject::Page {
            title: &heading,
            view: view_name,
            block: (!view.stale).then_some(view.at.block_id()),
            signing: variant.signing.as_ref(),
        },
    );
    let on_permalink = variant.banner.is_some();
    let rendered = PageTpl {
        page,
        shell: &shell,
        title: variant.title.unwrap_or_else(|| {
            t.msg(Key::TitlePage)
                .with("page", &heading)
                .with("wiki", wiki.display_name.as_str())
                .product()
                .text()
        }),
        history_href: crate::url::history_path(wiki.slug.as_str(), view_name, &heading, None),
        why_href: variant
            .banner
            .is_none()
            .then(|| knowledge_paths::why(wiki.slug.as_str(), view_name, &view.meta.title)),
        propose: variant.banner.is_none().then(|| {
            let slug = wiki.slug.as_str();
            ProposeLinks {
                change: Choice {
                    label: page.get(Key::PageProposeChange),
                    href: crate::proposals::paths::change_page(slug, &view.meta.title, view_name),
                },
                part: Choice {
                    label: page.get(Key::PageProposePart),
                    href: crate::proposals::paths::choose_part(slug, &view.meta.title, view_name),
                },
                talk: Choice {
                    label: page.get(Key::PageDiscussion),
                    href: crate::proposals::paths::discussion(slug, &view.meta.title),
                },
            }
        }),
        banner: variant.banner,
        heading,
        view_note: view_name.map(|v| t.msg(Key::WikiViewInUse).with("view", v).text()),
        notes,
        stale: view.stale.then(|| page.get(Key::PageStale)),
        imported: beside.imported.to_vec(),
        protections: crate::protections::views(t, wiki.slug.as_str(), beside.notices),
        protect: (beside.may_protect && !on_permalink).then(|| Choice {
            label: page.get(Key::ProtectLink),
            href: crate::protections::paths::form_for(wiki.slug.as_str(), false, &page_title),
        }),
        contents_label: page.get(Key::PageContents),
        toc: view
            .toc
            .iter()
            .map(|h| TocItem {
                level: h.level,
                id: h.id.clone(),
                text: h.text.clone(),
            })
            .collect(),
        body_lang: view.meta.lang.clone().filter(|l| l != page.lang_tag()),
        body: marks::parts(&view.html, claims, t, wiki.slug.as_str(), view_name),
        license: t.msg(Key::PageLicense).with("license", license).text(),
        badge: badge(t, wiki, view.stale),
    }
    .render();
    let mut res = answer(StatusCode::OK, page, rendered);
    if signed {
        crate::headers::no_store(&mut res);
    }
    res
}

// ------------------------------------------------------------------------------------ about

/// `GET /{slug}/-/about`: the license, the default view and the accessibility statement.
pub(crate) async fn about(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    slug: Result<Path<String>, PathRejection>,
) -> Response {
    let Ok(Path(slug)) = slug else {
        return generic_not_found(&page);
    };
    let Some(services) = services_of(&state) else {
        return generic_not_found(&page);
    };
    let wiki = blocking(move || open(&services, &headers, &slug))
        .await
        .flatten();
    let Some(wiki) = wiki else {
        return generic_not_found(&page);
    };
    let t = page.t();
    let shell = Shell::of(&wiki);
    let page = page.wiki_head(&wiki, Subject::Surface("-/about"));
    let rendered = AboutTpl {
        page: &page,
        shell: &shell,
        title: t
            .msg(Key::TitleAbout)
            .with("wiki", wiki.display_name.as_str())
            .product()
            .text(),
        heading: t
            .msg(Key::AboutHeading)
            .with("wiki", wiki.display_name.as_str())
            .text(),
        license: t
            .msg(Key::AboutLicense)
            .with("license", &wiki.default_license)
            .text(),
        view: t
            .msg(Key::AboutView)
            .with(
                "view",
                wiki.default_view
                    .strip_prefix("heads/")
                    .unwrap_or(&wiki.default_view),
            )
            .text(),
        views_href: crate::views::paths::list(wiki.slug.as_str()),
        views_label: page.get(Key::ViewsAllLink),
        people_href: crate::people::paths::page(wiki.slug.as_str()),
        people_label: page.get(Key::AboutPeopleLink),
        policy_href: crate::policy::rules_paths::page(wiki.slug.as_str()),
        policy_label: page.get(Key::AboutPolicyLink),
        badge: badge(t, &wiki, false),
        preview: crate::catalog::languages()
            .iter()
            .any(|l| l.review.is_preview()),
    }
    .render();
    answer(StatusCode::OK, &page, rendered)
}

// ------------------------------------------------------------------------------------ verification

/// What the last verdict says; with no verdict yet, that an attempt could not run, or that nothing has.
fn state_sentence(page: &Page, wiki: &WikiRecord) -> String {
    page.get(match (wiki.verification.state, wiki.last_attempt) {
        (VerificationState::Verified, _) => Key::VerificationStateVerified,
        (VerificationState::Failed, _) => Key::VerificationStateFailed,
        (VerificationState::Unknown, Some(_)) => Key::VerificationStateCouldNot,
        (VerificationState::Unknown, None) => Key::VerificationStateUnknown,
    })
}

/// The sentence that says the only failures are those a key retirement recorded: from the stored verdict, and only
/// beside a failed one (an explanation never outlives its verdict).
fn explanation(page: &Page, wiki: &WikiRecord) -> Option<String> {
    (wiki.verification.state == VerificationState::Failed
        && !wiki.verification_explained_by.is_empty())
    .then(|| {
        page.t()
            .msg(Key::VerificationExplainedByRetirement)
            .with("key", wiki.verification_explained_by.join(", "))
            .text()
    })
}

fn verification_page(page: &Page, wiki: &WikiRecord, result: Option<CheckView>) -> Response {
    let t = page.t();
    let shell = Shell::of(wiki);
    let page = &page.wiki_head(wiki, Subject::Surface("-/verification"));
    let rendered = VerificationTpl {
        page,
        shell: &shell,
        title: t
            .msg(Key::TitleVerification)
            .with("wiki", wiki.display_name.as_str())
            .product()
            .text(),
        badge: badge(t, wiki, false),
        state_sentence: state_sentence(page, wiki),
        explained: explanation(page, wiki),
        attempt_at: wiki
            .last_attempt
            // With no verdict yet the sentence above already says so; the attempt's time is all that is added.
            .map(|a| {
                t.msg(Key::VerificationAttemptAt)
                    .with("when", utc_minutes(a.at))
                    .text()
            })
            .filter(|_| wiki.verification.at.is_some()),
        checked_at: wiki.verification.at.map(|at| {
            t.msg(Key::VerificationCheckedAt)
                .with("when", utc_minutes(at))
                .text()
        }),
        result,
        action: shell.verification.clone(),
    }
    .render();
    answer(StatusCode::OK, page, rendered)
}

/// `GET /{slug}/-/verification`: the last recorded state, in words, and a button to check again.
pub(crate) async fn verification(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    slug: Result<Path<String>, PathRejection>,
) -> Response {
    let Ok(Path(slug)) = slug else {
        return generic_not_found(&page);
    };
    let Some(services) = services_of(&state) else {
        return generic_not_found(&page);
    };
    let wiki = blocking(move || open(&services, &headers, &slug))
        .await
        .flatten();
    match wiki {
        Some(wiki) => verification_page(&page, &wiki, None),
        None => generic_not_found(&page),
    }
}

/// `POST /{slug}/-/verification`: run `verify` now, through the admission gate, and say what it found. A form
/// from another site is refused; a check that ran a moment ago is not repeated.
pub(crate) async fn check_now(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    decided: crate::csrf::Decided,
    slug: Result<Path<String>, PathRejection>,
) -> Response {
    let Ok(Path(slug)) = slug else {
        return generic_not_found(&page);
    };
    let page = page.without_switcher();
    let Some(services) = services_of(&state) else {
        return generic_not_found(&page);
    };
    if !crate::lang::from_this_site(&headers) {
        return answer(StatusCode::FORBIDDEN, &page, render_form_refused(&page));
    }
    let t = page.t();
    let done = blocking(move || {
        let wiki = open_as(&services, &decided.principal(), &slug)?;
        let checked = services.verifier.check(&wiki);
        if let Some(why) = &checked.operator {
            let _ = why;
            Line::warn(event::VERIFICATION_NOT_COMPLETED)
                .wiki(&wiki.id)
                .emit(&*services.log);
        }
        let mut lines = Vec::new();
        let mut stages = Vec::new();
        match &checked.outcome {
            CheckOutcome::Verified => lines.push(t.get(Key::VerificationNowVerified)),
            CheckOutcome::Failed {
                stages: found,
                explained_by_retirement,
                only_received_history_unverified,
            } => {
                lines.push(t.get(Key::VerificationStateFailed));
                // The label stays; when received history that is not verified is all that failed, the page says why (T-7).
                // The check's own result carries it: nothing stores it, so a later load of the page says the label alone.
                if *only_received_history_unverified {
                    lines.push(t.get(Key::VerificationReceivedHistoryNotVerified));
                }
                // The label stays; when a retirement recorded every failure, the page says so (P2′, DR-10) from the
                // stored verdict, below the label, on this page and on every later load (Q5). Said here only when the
                // verdict could not be stored, since then the page below has nothing to read it from.
                if !explained_by_retirement.is_empty() && !checked.recorded {
                    lines.push(
                        t.msg(Key::VerificationExplainedByRetirement)
                            .with("key", explained_by_retirement.join(", "))
                            .text(),
                    );
                }
                stages = found.iter().map(|s| s.stage.clone()).collect();
            }
            CheckOutcome::CouldNotBeChecked(why) => lines.push(t.get(match why {
                NotChecked::Busy => Key::VerificationBusy,
                NotChecked::Limit => Key::VerificationLimit,
                NotChecked::Unavailable => Key::VerificationUnavailable,
            })),
            // Nothing ran and nothing was recorded; the page says why.
            CheckOutcome::Declined(why) => lines.push(t.get(match why {
                Declined::Running => Key::VerificationRunning,
                Declined::Recent => Key::VerificationRecent,
                Declined::Crowded => Key::VerificationBusy,
            })),
        }
        if checked.ran() && !checked.recorded {
            lines.push(t.get(Key::VerificationNotSaved));
        }
        // The record as it stands now (what the badge will say), or the one we had if it cannot be read.
        let wiki = services.wikis.get(&wiki.id).unwrap_or(wiki);
        Some((wiki, lines, stages, false))
    })
    .await;
    match done {
        Some(Some((wiki, lines, stages, _))) => {
            verification_page(&page, &wiki, Some(CheckView { lines, stages }))
        }
        Some(None) => generic_not_found(&page),
        None => render_failed(&page),
    }
}

// ------------------------------------------------------------------------------------ the list of wikis

/// `GET /-/wikis`: the wikis the visitor may read, by name.
pub(crate) async fn wikis(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
) -> Response {
    let Some(services) = services_of(&state) else {
        return render_list(&page, Vec::new());
    };
    let items = blocking(move || {
        let principal = services.identity.principal(&headers);
        services
            .wikis
            .list()
            .unwrap_or_default()
            .into_iter()
            .filter(|w| {
                services
                    .authorizer
                    .authorize(
                        &principal,
                        Action::Read,
                        &Resource::Wiki { wiki: w.id.clone() },
                    )
                    .is_allowed()
            })
            .map(|w| WikiItem {
                name: w.display_name.as_str().to_owned(),
                href: format!("/{}", w.slug),
            })
            .collect::<Vec<_>>()
    })
    .await;
    match items {
        Some(items) => render_list(&page, items),
        None => render_failed(&page),
    }
}

fn render_list(page: &Page, wikis: Vec<WikiItem>) -> Response {
    answer(StatusCode::OK, page, WikisTpl { page, wikis }.render())
}
