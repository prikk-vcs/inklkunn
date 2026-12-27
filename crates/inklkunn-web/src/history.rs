//! The pages about a page's past (RFC 003 D-4; handoff 003 T5): its history, one change, what changed between
//! two changes, and a page as it was after a change (a permalink).
//!
//! All four are under `/{slug}/-/…`, so no title can be shadowed (RFC 003 D-1), and all four begin as every
//! handler of a wiki does ([`open`]): a wiki that does not exist and a wiki the principal may not read are one
//! generic not-found page. A view other than the default is named by `?view=`.
//!
//! **What these pages say about people is what a change's message says** (RFC 002 D-5), and the words are the
//! glossary's: a change page says *Signed into the history* and, for a change that came from a proposal,
//! *signed by the wiki service on behalf of …, accepted by …*; it never says that a person signed. A change
//! whose message is not in the service's form is said to name nobody. There is no time on any of them: prikk's
//! log carries none.
//!
//! **A diff is the page's own and nothing else** (the read service issues one `diff`, always with the page's
//! path). Its lines are prikk's; the marked words are inklkunn's, and the page says so. Every line of the
//! difference is text from the repository: it is printed by the template, which escapes it, and never
//! assembled into markup here.

use std::collections::HashMap;

use askama::Template;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use inklkunn_core::read::{
    AtOutcome, ChangeDetail, ChangeInfo, ChangeOutcome, Did, DiffOutcome, DiffStatus,
    HistoryChangeKind, HistoryOutcome, HistoryRow, HunkView, ImportedRevision, LineKind,
    MAX_DIFF_LINES, PageDiff, PageEvent, PageHistory, Presentation, Provenance, ReadError, Said,
    Subject, Who,
};
use inklkunn_markup::path::path_to_title;
use inklkunn_store::{AcceptanceOutcome, ProposalId, Role, WikiRecord};

use crate::catalog::{Key, Rich, T};
use crate::logline::Line;
use crate::logline::vocabulary::{event, field};
use crate::pages::{Page, PageState, answer};
use crate::present::WikiLinks;
use crate::services::Services;
use crate::url::{at_path, change_path, diff_path, history_path, view_ref};
use crate::wiki::{
    Banner, Choice, Shell, Shown, Variant, blocking, found_with, generic_not_found, notice, open,
    present, render_failed, services_of,
};

// ------------------------------------------------------------------------------------ the start

type Params = Result<Query<HashMap<String, String>>, QueryRejection>;

/// Why a request ends before its page: a page the wiki already has a word for, or no such change.
enum Early {
    Shown(Shown),
    NoSuchChange(Box<WikiRecord>),
    /// What the person asked for is hidden by moderation (RFC 006 D-8): the page says so, and why, in place of it.
    Hidden(Box<WikiRecord>, Key, Vec<String>, Vec<Choice>),
    /// **An id from before a permanent removal rebuilt the history** (RFC 013 D-8): the address the same change has now, answered with `308`.
    Moved(String),
}

/// The wiki and the view an address names, if the principal may read the wiki.
struct Start {
    wiki: Box<WikiRecord>,
    /// The view as the address spells it (`draft`), `None` for the default view.
    view: Option<String>,
    /// The view as the repository does (`heads/draft`).
    full: Option<String>,
    /// Where in a history the address asks to go on from.
    after: Option<u64>,
    /// When a removal changed the address this one was reached from, if the request came by a `308` (RFC 013 D-8): the page says so, once.
    moved: Option<i64>,
}

fn start(
    services: &Services,
    headers: &HeaderMap,
    slug: &str,
    params: &HashMap<String, String>,
) -> Result<Start, Early> {
    let Some(wiki) = open(services, headers, slug) else {
        return Err(Early::Shown(Shown::NotFound));
    };
    let wiki = Box::new(wiki);
    let (view, full) = match params.get("view") {
        None => (None, None),
        Some(name) => match view_ref(name) {
            Some(full) => (Some(name.clone()), Some(full)),
            None => {
                return Err(Early::Shown(Shown::NoSuchView {
                    wiki,
                    view: name.clone(),
                }));
            }
        },
    };
    let after = params.get("after").and_then(|a| a.parse::<u64>().ok());
    // The address a `308` led from, if it did: the store says when that id moved, and only for an id that went to the change this page is
    // about (`Start::reached_by_a_move`), so a link cannot make the page say what is not so.
    Ok(Start {
        wiki,
        view,
        full,
        after,
        moved: None,
    })
}

impl Start {
    /// Say, on this page, that a removal moved the id the request came from (`moved=<old id>`), **when the store says that id went to one of
    /// `blocks`**: the date it gives is the store's.
    fn reached_by_a_move(
        mut self,
        services: &Services,
        params: &HashMap<String, String>,
        blocks: &[&str],
    ) -> Start {
        self.moved = params
            .get(MOVED)
            .and_then(|old| services.read.moved_block(&self.wiki, old).ok().flatten())
            .filter(|moved| blocks.contains(&moved.new_block.as_str()))
            .map(|moved| moved.at);
        self
    }

    /// The sentence that says it, if the request was led here by a `308`.
    fn moved_note(&self, t: T) -> Option<String> {
        self.moved.map(|at| {
            t.msg(Key::ChangeMoved)
                .with("date", crate::time::utc_minutes(at))
                .text()
        })
    }
}

/// `308` to `to`: what the change's address is now.
fn moved_permanently(to: &str) -> Response {
    let mut response = Response::new(axum::body::Body::empty());
    *response.status_mut() = StatusCode::PERMANENT_REDIRECT;
    if let Ok(value) = axum::http::HeaderValue::from_str(to) {
        response
            .headers_mut()
            .insert(axum::http::header::LOCATION, value);
    }
    response
}

/// The address a request for the old id `old` is led to, if a removal moved it: `to` is told the new id and returns the address with
/// the new one in, and `moved=<old>` is added so that the page can say so (a view stays in the address as `to` puts it).
fn led_from(
    services: &Services,
    wiki: &WikiRecord,
    old: &str,
    to: impl FnOnce(&str) -> String,
) -> Option<String> {
    let moved = services.read.moved_block(wiki, old).ok().flatten()?;
    Some(with_moved(&to(&moved.new_block), old))
}

/// The query parameter that says which old id the request came from.
const MOVED: &str = "moved";

/// `address` with `moved=<old>` added, after the view if it has one (`?view=draft&moved=…`), else as its only query.
pub(crate) fn with_moved(address: &str, old: &str) -> String {
    let joiner = if address.contains('?') { '&' } else { '?' };
    let mut out = address.to_owned();
    out.push(joiner);
    out.push_str(MOVED);
    out.push('=');
    out.push_str(old);
    out
}

/// What went wrong in a read, as the page that says so. The cause goes to the operator's log.
fn failed(services: &Services, wiki: Box<WikiRecord>, what: &'static str, e: ReadError) -> Early {
    Early::Shown(shown_for(services, wiki, what, e))
}

/// The page that says what went wrong in a read of a page's past (shared with *Why is this here?*).
pub(crate) fn shown_for(
    services: &Services,
    wiki: Box<WikiRecord>,
    what: &'static str,
    e: ReadError,
) -> Shown {
    match e {
        ReadError::InvalidTitle(_) => Shown::InvalidTitle { wiki },
        ReadError::NoSuchView(view) => crate::wiki::no_open_view(services, wiki, &view),
        ReadError::PageUnreadable(problem) => Shown::Unreadable { wiki, problem },
        ReadError::NotCheckedYet => Shown::NotChecked { wiki },
        ReadError::CouldNotBeReadNow(cause) => {
            Line::warn(event::HISTORY_READ_FAILED)
                .wiki(&wiki.id)
                .word(field::WHAT, what)
                .kind(cause.log_kind())
                .emit(&*services.log);
            Shown::Unavailable { wiki }
        }
    }
}

/// The pages that match a title and none is nearer, as the choices the page view offers.
fn ambiguous(
    t: T,
    wiki: Box<WikiRecord>,
    view: Option<&str>,
    title: &str,
    candidates: Vec<inklkunn_store::IndexEntry>,
) -> Early {
    let links = WikiLinks::new(t, wiki.slug.as_str(), view);
    Early::Shown(Shown::Ambiguous {
        candidates: candidates
            .iter()
            .map(|c| (c.title.clone(), links.page_href(&c.title)))
            .collect(),
        wiki,
        title: title.to_owned(),
    })
}

fn no_such_change(page: &Page, wiki: &WikiRecord) -> Response {
    notice(
        page,
        wiki,
        StatusCode::NOT_FOUND,
        Key::ChangeNoneHeading,
        vec![page.get(Key::ChangeNoneBody)],
        Vec::<Choice>::new(),
        None,
    )
}

/// What a handler's work came to.
fn settle<V>(
    page: &Page,
    done: Option<Result<V, Early>>,
    show: impl FnOnce(V) -> Response,
) -> Response {
    match done {
        None => render_failed(page),
        Some(Err(Early::Shown(shown))) => present(page, shown),
        Some(Err(Early::NoSuchChange(wiki))) => no_such_change(page, &wiki),
        Some(Err(Early::Moved(to))) => moved_permanently(&to),
        Some(Err(Early::Hidden(wiki, heading, paragraphs, choices))) => notice(
            page,
            &wiki,
            StatusCode::OK,
            heading,
            paragraphs,
            choices,
            None,
        ),
        Some(Ok(value)) => show(value),
    }
}

/// A title in a wiki's own words: `view=` is carried so that every link stays in the view.
fn view_note(t: T, view: Option<&str>) -> Option<String> {
    view.map(|v| t.msg(Key::WikiViewInUse).with("view", v).text())
}

// ------------------------------------------------------------------------------------ small view models

pub(crate) struct LinkView {
    pub(crate) href: String,
    pub(crate) label: String,
}

fn who_text(t: T, who: &Who) -> String {
    match who {
        Who::Person { name, .. } => name.clone(),
        Who::Anonymous { token } => t.msg(Key::PeopleAnonymous).with("token", token).text(),
        Who::Service => t.get(Key::PeopleService),
        Who::Hidden => crate::tombstone::author_word(t),
        Who::Former { id } => former_member(t, id),
    }
}

/// A deleted account, as a status in the reader's language (RFC 013 Q-5): never a name, never a link.
pub(crate) fn former_member(t: T, id: &inklkunn_store::AccountId) -> String {
    former_member_text(t, inklkunn_store::former_member_tag(id))
}

/// [`former_member`], for the tag of a mark already read.
pub(crate) fn former_member_text(t: T, tag: &str) -> String {
    t.msg(Key::PeopleFormerMember).with("id", tag).text()
}

/// The name an account is shown by: its display name, and **for a deleted account the status in the reader's language**, never a
/// name and never a link (RFC 013 D-9): the store holds no words for it, only the tag of its mark, and the words are said here.
pub(crate) fn account_name(t: T, name: &inklkunn_store::AccountName) -> String {
    name.text_or(|tag| former_member_text(t, tag))
}

/// The sentences about the people of a change, from what its message says and no more. (The read API gives
/// these very sentences beside the structured fields.)
pub(crate) fn people(t: T, provenance: &Provenance) -> Vec<String> {
    match provenance {
        Provenance::Recorded {
            imported: Some(imported),
            ..
        } if imported.revision.is_some() => imported
            .revision
            .iter()
            .map(|revision| imported_sentence(t, revision))
            .collect(),
        Provenance::Recorded {
            kind: HistoryChangeKind::Proposal | HistoryChangeKind::Rollback,
            proposed_by,
            accepted_by,
            ..
        } => vec![
            t.msg(Key::PeopleProposedBy)
                .with("name", who_text(t, proposed_by))
                .text(),
            t.msg(Key::PeopleAcceptedBy)
                .with("name", who_text(t, accepted_by))
                .text(),
        ],
        Provenance::Recorded {
            proposed_by: made_by,
            ..
        } => vec![
            t.msg(Key::PeopleMadeBy)
                .with("name", who_text(t, made_by))
                .text(),
        ],
        Provenance::NotRecorded => vec![t.get(Key::PeopleUnrecorded)],
    }
}

/// **The sentence an imported revision says in place of its people** (RFC 007 D-3): *Imported. Originally by {name}, {date}: {summary}*.
/// The name is the one the wiki it was imported from gave, said so and never linked to or matched with an account; the date is that
/// wiki's, labelled *originally*; what that wiki hid is said *hidden at the wiki it was imported from*, and what moderation of this
/// wiki hides is not said at all.
pub(crate) fn imported_sentence(t: T, revision: &ImportedRevision) -> String {
    let name = match &revision.author {
        Said::Given(author) => t
            .msg(Key::PeopleImportedName)
            .with("name", &author.name)
            .text(),
        Said::NotGiven => t.get(Key::PeopleImportedUnnamed),
        Said::HiddenAtSource => t.get(Key::PeopleImportedHidden),
        Said::HiddenHere => crate::tombstone::author_word(t),
        // Said in a sentence of its own, below.
        Said::NameRemoved => String::new(),
    };
    let date = t
        .msg(Key::PeopleImportedDate)
        .with("date", crate::time::utc_minutes(revision.at))
        .text();
    let (key, summary) = match &revision.summary {
        Said::Given(text) => (Key::PeopleImported, text.clone()),
        Said::HiddenAtSource => (Key::PeopleImported, t.get(Key::PeopleImportedHidden)),
        Said::NotGiven | Said::HiddenHere | Said::NameRemoved => {
            (Key::PeopleImportedNoSummary, String::new())
        }
    };
    if revision.author == Said::NameRemoved {
        let key = if key == Key::PeopleImported {
            Key::PeopleImportedNameRemoved
        } else {
            Key::PeopleImportedNameRemovedNoSummary
        };
        return t
            .msg(key)
            .with("date", date)
            .with("summary", summary)
            .text();
    }
    t.msg(key)
        .with("name", name)
        .with("date", date)
        .with("summary", summary)
        .text()
}

/// **The notice of an import** (RFC 007 D-3; LIC-4's *imported from*), from the first imported change among `provenances`: where the
/// bundle came from (the name and address the wiki it was imported from gives, as text), the day, whether its checksums were checked, and whether the license is the
/// importing admin's word. Empty when none of the changes was imported from a bundle.
pub(crate) fn import_notice<'a>(
    t: T,
    provenances: impl IntoIterator<Item = &'a Provenance>,
) -> Vec<String> {
    let notice = provenances.into_iter().find_map(|p| match p {
        Provenance::Recorded {
            imported: Some(imported),
            ..
        } => Some(&imported.notice),
        _ => None,
    });
    notice_lines(t, notice)
}

/// The lines of a notice (see [`import_notice`]).
pub(crate) fn notice_lines(
    t: T,
    notice: Option<&inklkunn_core::message::ImportNotice>,
) -> Vec<String> {
    use inklkunn_core::message::{ChecksState, LicenseWord};
    let Some(notice) = notice else {
        return Vec::new();
    };
    let origin = match (notice.source_name(), notice.source_address()) {
        (Some(name), Some(address)) => t
            .msg(Key::ImportNoticeOrigin)
            .with("name", name)
            .with("address", address)
            .text(),
        (Some(only), None) | (None, Some(only)) => only.to_owned(),
        (None, None) => t.get(Key::ImportNoticeOriginUnnamed),
    };
    let mut lines = vec![
        t.msg(Key::ImportNotice)
            .with("origin", origin)
            .with("date", crate::time::utc_minutes(notice.on()))
            .text(),
        t.get(match notice.checks() {
            ChecksState::Verified => Key::ImportNoticeChecksVerified,
            ChecksState::None => Key::ImportNoticeChecksNone,
        }),
    ];
    if notice.license() == LicenseWord::DeclaredByAdmin {
        lines.push(t.get(Key::ImportNoticeLicenseDeclared));
    }
    lines
}

/// What a change is marked as, beyond what its people say. One list for the pages (which say each in words) and
/// the read API (which gives each as a code).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flag {
    /// It undoes an earlier change.
    Undo,
    /// It is an import.
    Import,
    /// The wiki service made it itself.
    Service,
    /// It is the first change of the view.
    First,
}

impl Flag {
    /// The marks of a change, in the order the pages say them.
    pub(crate) fn of(info: &ChangeInfo) -> Vec<Flag> {
        let mut out = Vec::new();
        let kind = match &info.provenance {
            Provenance::Recorded { kind, .. } => Some(*kind),
            Provenance::NotRecorded => None,
        };
        if info.undoes || kind == Some(HistoryChangeKind::Rollback) {
            out.push(Flag::Undo);
        }
        match kind {
            Some(HistoryChangeKind::Import) => out.push(Flag::Import),
            Some(HistoryChangeKind::System) => out.push(Flag::Service),
            _ => {}
        }
        if info.first {
            out.push(Flag::First);
        }
        out
    }

    /// The stable code the API gives.
    pub(crate) const fn code(self) -> &'static str {
        match self {
            Flag::Undo => "undo",
            Flag::Import => "import",
            Flag::Service => "service",
            Flag::First => "first",
        }
    }

    const fn key(self) -> Key {
        match self {
            Flag::Undo => Key::FlagUndo,
            Flag::Import => Key::FlagImport,
            Flag::Service => Key::FlagService,
            Flag::First => Key::FlagFirst,
        }
    }
}

pub(crate) fn flags(t: T, info: &ChangeInfo) -> Vec<String> {
    Flag::of(info).into_iter().map(|f| t.get(f.key())).collect()
}

fn summary_of(info: &ChangeInfo) -> Option<String> {
    (!info.summary.is_empty()).then(|| info.summary.clone())
}

fn change_label(t: T, number: u64) -> String {
    t.msg(Key::HistoryChangeLabel).with("number", number).text()
}

// ------------------------------------------------------------------------------------ a page's history

struct RowView {
    href: String,
    label: String,
    summary: Option<String>,
    facts: Vec<String>,
    diff: Option<LinkView>,
    version: Option<LinkView>,
}

#[derive(Template)]
#[template(path = "history.html")]
struct HistoryTpl<'a> {
    page: &'a Page,
    shell: &'a Shell,
    title: String,
    heading: String,
    view_note: Option<String>,
    notice: Vec<String>,
    empty: String,
    rows: Vec<RowView>,
    older: Option<LinkView>,
    beyond: Option<String>,
    current: LinkView,
}

fn event_text(t: T, event: &PageEvent) -> String {
    match event {
        PageEvent::Created => t.get(Key::EventCreated),
        PageEvent::Edited => t.get(Key::EventEdited),
        PageEvent::Deleted => t.get(Key::EventDeleted),
        PageEvent::MovedFrom { title } => t.msg(Key::EventMovedFrom).with("title", title).text(),
        PageEvent::MovedTo { title } => t.msg(Key::EventMovedTo).with("title", title).text(),
        PageEvent::NotInspected => t.get(Key::EventNotInspected),
    }
}

fn row_view(
    t: T,
    slug: &str,
    view: Option<&str>,
    fallback_title: &str,
    row: &HistoryRow,
) -> RowView {
    // The title the page had after this change: before a move it is the old title.
    let title = path_to_title(&row.path).unwrap_or_else(|| fallback_title.to_owned());
    let info = &row.change;
    let number = info.number;
    let mut facts: Vec<String> = row.events.iter().map(|e| event_text(t, e)).collect();
    facts.extend(people(t, &info.provenance));
    facts.extend(flags(t, info));
    facts.extend(crate::tombstone::facts(t, &info.hidden));
    let edited = row.events.contains(&PageEvent::Edited);
    let gone = row.events.last() == Some(&PageEvent::Deleted)
        || row.events.last() == Some(&PageEvent::NotInspected);
    RowView {
        href: change_path(slug, view, &info.block_id),
        label: change_label(t, number),
        summary: summary_of(info),
        facts,
        diff: info
            .parent
            .as_deref()
            .filter(|_| edited)
            .map(|parent| LinkView {
                href: diff_path(slug, view, parent, &info.block_id, &title),
                label: t.msg(Key::HistoryLinkDiff).with("number", number).text(),
            }),
        version: (!gone).then(|| LinkView {
            href: at_path(slug, view, &info.block_id, &title),
            label: t.msg(Key::HistoryLinkVersion).with("number", number).text(),
        }),
    }
}

/// `GET /{slug}/-/history/{title}`.
pub(crate) async fn history(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    path: Result<Path<(String, String)>, PathRejection>,
    params: Params,
) -> Response {
    let (Ok(Path((slug, title))), Some(services)) = (path, services_of(&state)) else {
        return generic_not_found(&page);
    };
    let params = params.map(|Query(p)| p).unwrap_or_default();
    let t = page.t();
    let done = blocking(move || {
        let start = start(&services, &headers, &slug, &params)?;
        let outcome =
            services
                .read
                .page_history(&start.wiki, start.full.as_deref(), &title, start.after);
        match outcome {
            Ok(HistoryOutcome::Page(history)) => Ok((start, history)),
            Ok(HistoryOutcome::Ambiguous { candidates }) => Err(ambiguous(
                t,
                start.wiki,
                start.view.as_deref(),
                &title,
                candidates,
            )),
            Err(e) => Err(failed(&services, start.wiki, "a page's history", e)),
        }
    })
    .await;
    settle(&page, done, |(start, history)| {
        render_history(&page, &start, &history)
    })
}

fn render_history(page: &Page, start: &Start, history: &PageHistory) -> Response {
    let t = page.t();
    let wiki = &start.wiki;
    let slug = wiki.slug.as_str();
    let view = start.view.as_deref();
    let shell = Shell::of(wiki);
    let rows: Vec<RowView> = history
        .rows
        .iter()
        .map(|row| row_view(t, slug, view, &history.title, row))
        .collect();
    let empty = page.get(if history.older.is_some() {
        Key::HistoryNoneSoFar
    } else {
        Key::HistoryNone
    });
    let rendered = HistoryTpl {
        page,
        shell: &shell,
        title: t
            .msg(Key::TitleHistory)
            .with("page", &history.title)
            .with("wiki", wiki.display_name.as_str())
            .product()
            .text(),
        heading: t
            .msg(Key::HistoryHeading)
            .with("title", &history.title)
            .text(),
        view_note: view_note(t, view),
        notice: import_notice(t, history.rows.iter().map(|row| &row.change.provenance)),
        empty,
        rows,
        older: history.older.map(|after| LinkView {
            href: history_path(slug, view, &history.title, Some(after)),
            label: page.get(Key::HistoryOlder),
        }),
        beyond: history.beyond_window.then(|| page.get(Key::HistoryBeyond)),
        current: LinkView {
            href: WikiLinks::new(t, slug, view).page_href(&history.title),
            label: t
                .msg(Key::HistoryCurrent)
                .with("title", &history.title)
                .text(),
        },
    }
    .render();
    answer(StatusCode::OK, page, rendered)
}

// ------------------------------------------------------------------------------------ one change

struct DidView {
    text: Rich,
    diff: Option<LinkView>,
}

#[derive(Template)]
#[template(path = "change.html")]
struct ChangeTpl<'a> {
    page: &'a Page,
    shell: &'a Shell,
    title: String,
    heading: String,
    view_note: Option<String>,
    signed: String,
    statement: String,
    summary: Option<String>,
    facts: Vec<Rich>,
    did: Vec<DidView>,
    too_large: Option<String>,
    more: Option<String>,
    moderate: Option<LinkView>,
}

/// What the change page says of who signed, and for whom: the service signs; the people are those the message
/// names. A person is never said to have signed.
fn statement(t: T, provenance: &Provenance) -> String {
    match provenance {
        Provenance::Recorded {
            kind: HistoryChangeKind::Proposal | HistoryChangeKind::Rollback,
            proposed_by,
            accepted_by,
            ..
        } => t
            .msg(Key::ChangeSignedBy)
            .with("proposer", who_text(t, proposed_by))
            .with("acceptor", who_text(t, accepted_by))
            .text(),
        Provenance::Recorded { .. } => t.get(Key::ChangeSignedService),
        Provenance::NotRecorded => t.get(Key::PeopleUnrecorded),
    }
}

/// What the acceptance records say of the rung and the rules a change was accepted under (RFC 006 D-5; criterion 12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Authority {
    /// The record of the acceptance that sealed this change: the rung the acceptor held, the block that set the rules it
    /// was held under (`None`: the default rules), and whether the acceptor used the admin's hatch.
    Recorded {
        /// The acceptor's rung.
        role: Role,
        /// The block of the rules.
        block: Option<String>,
        /// The acceptor used the hatch.
        hatch: bool,
    },
    /// No record of an acceptance that sealed this change: it was made before the records said this, or not by an acceptance
    /// of this server's.
    NotRecorded,
    /// The records could not be read now: nothing is said of what they say.
    Unknown,
}

/// The record of the acceptance that sealed `info`'s change, when the change names a proposal and a record of that proposal
/// says it was sealed as this block (a message that names a proposal is never taken for the proof that it was one).
pub(crate) fn authority_of(
    services: &Services,
    principal: &inklkunn_core::Principal,
    wiki: &WikiRecord,
    info: &ChangeInfo,
) -> Authority {
    let Some(id) = info.proposal.as_deref().and_then(ProposalId::parse) else {
        return Authority::NotRecorded;
    };
    let revisions = match services.proposals.revisions(principal, wiki, &id) {
        Ok(revisions) => revisions,
        // A proposal that is not there, or that the person may not see, has no record to read from here.
        Err(inklkunn_core::ProposalError::NotFound | inklkunn_core::ProposalError::NotAllowed) => {
            return Authority::NotRecorded;
        }
        Err(_) => return Authority::Unknown,
    };
    for revision in revisions {
        let Ok(entries) = services.acceptances.acceptances_of(&id, revision.seq) else {
            return Authority::Unknown;
        };
        for entry in entries {
            if matches!(
                entry.result.as_ref().map(|r| &r.outcome),
                Some(AcceptanceOutcome::Sealed { block_id, .. }) if *block_id == info.block_id
            ) {
                return Authority::Recorded {
                    role: entry.acceptance.acceptor_role,
                    block: entry.acceptance.policy_block,
                    hatch: entry.acceptance.hatch,
                };
            }
        }
    }
    Authority::NotRecorded
}

/// The people of a change as the change page says them: the sentences of [`people`], and **the acceptor's line carries the rung
/// and the rules** the acceptance record says (*Accepted by Name (maintainer), under the rules as of …*), or says that they
/// were *not recorded*.
fn accepted_facts(t: T, slug: &str, provenance: &Provenance, authority: &Authority) -> Vec<Rich> {
    let Provenance::Recorded {
        kind: HistoryChangeKind::Proposal | HistoryChangeKind::Rollback,
        proposed_by,
        accepted_by,
        ..
    } = provenance
    else {
        return people(t, provenance)
            .iter()
            .map(|s| crate::catalog::plain(s))
            .collect();
    };
    let proposed = t
        .msg(Key::PeopleProposedBy)
        .with("name", who_text(t, proposed_by))
        .text();
    let by_name = || {
        t.msg(Key::PeopleAcceptedBy)
            .with("name", who_text(t, accepted_by))
            .text()
    };
    let mut out = vec![crate::catalog::plain(&proposed)];
    match authority {
        Authority::Recorded { role, block, hatch } => out.push(
            t.msg(if *hatch {
                Key::AuthorityAcceptedHatch
            } else {
                Key::AuthorityAccepted
            })
            .with("person", who_text(t, accepted_by))
            .with("role", crate::people::sentences::role_label(t, *role))
            .rich(
                "authority",
                crate::authority::under(t, slug, block.as_deref()),
            )
            .html(),
        ),
        Authority::NotRecorded => {
            out.push(crate::catalog::plain(&by_name()));
            out.push(crate::catalog::plain(&t.get(Key::AuthorityUnrecorded)));
        }
        Authority::Unknown => out.push(crate::catalog::plain(&by_name())),
    }
    out
}

fn did_view(
    t: T,
    links: &WikiLinks,
    slug: &str,
    view: Option<&str>,
    info: &ChangeInfo,
    did: &Did,
    may_name: bool,
) -> DidView {
    let page_link = |title: &str| (title.to_owned(), links.page_href(title));
    let sentence = |key: Key, title: &str, linked: bool| {
        let msg = t.msg(key);
        if linked {
            let (label, href) = page_link(title);
            msg.link("title", label, href).html()
        } else {
            msg.with("title", title).html()
        }
    };
    let diff_for = |title: &str| {
        info.parent.as_deref().map(|parent| LinkView {
            href: diff_path(slug, view, parent, &info.block_id, title),
            label: t.msg(Key::ChangeLinkDiff).with("title", title).text(),
        })
    };
    match did {
        Did::Added(Subject::Page { title }) => DidView {
            text: sentence(Key::ChangeDidAdded, title, true),
            diff: None,
        },
        Did::Edited(Subject::Page { title }) => DidView {
            text: sentence(Key::ChangeDidEdited, title, true),
            diff: diff_for(title),
        },
        // A page that is gone has no address to link to.
        Did::Removed(Subject::Page { title }) => DidView {
            text: sentence(Key::ChangeDidRemoved, title, false),
            diff: None,
        },
        Did::Moved {
            from: Subject::Page { title: from },
            to: Subject::Page { title: to },
        } => {
            let (label, href) = page_link(to);
            DidView {
                text: t
                    .msg(Key::ChangeDidMoved)
                    .with("from", from)
                    .link("to", label, href)
                    .html(),
                diff: None,
            }
        }
        Did::Added(what @ Subject::HiddenFile { .. }) => {
            hidden_file(t, Key::ChangeDidHiddenAdded, what, may_name)
        }
        Did::Edited(what @ Subject::HiddenFile { .. }) => {
            hidden_file(t, Key::ChangeDidHiddenEdited, what, may_name)
        }
        Did::Removed(what @ Subject::HiddenFile { .. }) => {
            hidden_file(t, Key::ChangeDidHiddenRemoved, what, may_name)
        }
        Did::Moved { from, to }
            if matches!(from, Subject::HiddenFile { .. })
                || matches!(to, Subject::HiddenFile { .. }) =>
        {
            DidView {
                text: t
                    .msg(Key::ChangeDidHiddenMoved)
                    .with("from", file_words(t, from, may_name))
                    .with("to", file_words(t, to, may_name))
                    .html(),
                diff: None,
            }
        }
        Did::Added(_) => file(t, Key::ChangeDidFileAdded),
        Did::Edited(_) => file(t, Key::ChangeDidFileEdited),
        Did::Removed(_) => file(t, Key::ChangeDidFileRemoved),
        Did::Moved { .. } => file(t, Key::ChangeDidFileMoved),
    }
}

/// **The one place that says how a file of a change is named to a reader (the 0.6.0 build's N-4).** A file that moderation hides is *a
/// file (hidden)* to everyone, and **the moderate rung alone is told its name** (`may_name`), as in the moderation log (M-3). A file that
/// is not hidden is never named by this list (*a file*): the page about it is where it is read. The surfaces that list what a change did,
/// and what each says of a file:
///
/// | surface | a file |
/// |---|---|
/// | the change view (this list) | this function |
/// | the API's change (`api/shape.rs`) | `{"kind": "file", "title": null}` for every reader: it never names a file |
/// | the history of a page, the recent changes and their feeds, the proposals' lists and feeds, the inbox | pages only (a path that is not a page is not listed) |
/// | the moderation log (`tombstone/log.rs`) | the name to the moderate rung alone (M-3) |
/// | the page of a removal proposal (`proposals/show.rs`, `files_removed_of`) and the default summary of its draft (`attachment.rs`, `default_summary`) | *a file (hidden)* unless the reader may moderate |
/// | the export's manifest (`tombstones.files`, `files_withheld`) | counts by reason, never a path |
fn file_words(t: T, what: &Subject, may_name: bool) -> String {
    match what {
        Subject::HiddenFile { rel } if may_name => t
            .msg(Key::ChangeFileHiddenNamed)
            .with("name", rel.rsplit('/').next().unwrap_or(rel))
            .text(),
        Subject::HiddenFile { .. } => t.get(Key::ChangeFileHidden),
        _ => t.get(Key::ChangeFilePlain),
    }
}

fn hidden_file(t: T, key: Key, what: &Subject, may_name: bool) -> DidView {
    DidView {
        text: t
            .msg(key)
            .with("file", file_words(t, what, may_name))
            .html(),
        diff: None,
    }
}

fn file(t: T, key: Key) -> DidView {
    DidView {
        text: t.msg(key).html(),
        diff: None,
    }
}

/// `GET /{slug}/-/change/{block}`.
pub(crate) async fn change(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    path: Result<Path<(String, String)>, PathRejection>,
    params: Params,
) -> Response {
    let (Ok(Path((slug, block))), Some(services)) = (path, services_of(&state)) else {
        return generic_not_found(&page);
    };
    let params = params.map(|Query(p)| p).unwrap_or_default();
    let done = blocking(move || {
        let start = start(&services, &headers, &slug, &params)?.reached_by_a_move(
            &services,
            &params,
            &[&block],
        );
        match services
            .read
            .change(&start.wiki, start.full.as_deref(), &block)
        {
            Ok(ChangeOutcome::Found(detail)) => {
                // The `moderate` rung is offered the form that hides or restores this change (RFC 006 D-8).
                let principal = services.identity.principal(&headers);
                let may = services.moderation.may_moderate(&principal, &start.wiki);
                // The rung and the rules the acceptance was made under, from its record (criterion 12).
                let authority = authority_of(&services, &principal, &start.wiki, &detail.info);
                Ok((start, detail, may, authority))
            }
            Ok(ChangeOutcome::NoSuchChange) => {
                // An id from before a removal rebuilt the history is never a dead end (RFC 013 D-8).
                match led_from(&services, &start.wiki, &block, |new| {
                    change_path(start.wiki.slug.as_str(), start.view.as_deref(), new)
                }) {
                    Some(to) => Err(Early::Moved(to)),
                    None => Err(Early::NoSuchChange(start.wiki)),
                }
            }
            Err(e) => Err(failed(&services, start.wiki, "a change", e)),
        }
    })
    .await;
    settle(&page, done, |(start, detail, may_moderate, authority)| {
        render_change(&page, &start, &detail, may_moderate, &authority)
    })
}

fn render_change(
    page: &Page,
    start: &Start,
    detail: &ChangeDetail,
    may_moderate: bool,
    authority: &Authority,
) -> Response {
    let t = page.t();
    let wiki = &start.wiki;
    let slug = wiki.slug.as_str();
    let view = start.view.as_deref();
    let info = &detail.info;
    let links = WikiLinks::new(t, slug, view);
    let shell = Shell::of(wiki);
    let mut facts: Vec<Rich> = accepted_facts(t, slug, &info.provenance, authority);
    facts.extend(flags(t, info).iter().map(|f| crate::catalog::plain(f)));
    facts.extend(
        crate::tombstone::facts(t, &info.hidden)
            .iter()
            .map(|f| crate::catalog::plain(f)),
    );
    facts.extend(start.moved_note(t).map(|note| crate::catalog::plain(&note)));
    facts.extend(detail.no_effect_since.map(|at| {
        crate::catalog::plain(
            &t.msg(Key::ChangeNoEffect)
                .with("date", crate::time::utc_minutes(at))
                .text(),
        )
    }));
    let rendered = ChangeTpl {
        page,
        shell: &shell,
        title: t
            .msg(Key::TitleChange)
            .with("number", info.number)
            .with("wiki", wiki.display_name.as_str())
            .product()
            .text(),
        heading: t.msg(Key::ChangeHeading).with("number", info.number).text(),
        view_note: view_note(t, view),
        signed: page.get(Key::ChangeSigned),
        statement: statement(t, &info.provenance),
        summary: summary_of(info),
        facts,
        did: detail
            .did
            .iter()
            .map(|d| did_view(t, &links, slug, view, info, d, may_moderate))
            .collect(),
        too_large: detail.too_large.then(|| page.get(Key::ChangeTooLarge)),
        more: (detail.omitted > 0)
            .then(|| t.msg(Key::ChangeDidMore).n(detail.omitted as u64).text()),
        moderate: may_moderate.then(|| LinkView {
            href: crate::tombstone::paths::form_for(
                slug,
                &inklkunn_core::tombstone::Item::PageRevision {
                    block: info.block_id.clone(),
                    view: view.map(str::to_owned),
                },
            ),
            label: t.get(Key::TombstoneModerateLink),
        }),
    }
    .render();
    answer(StatusCode::OK, page, rendered)
}

// ------------------------------------------------------------------------------------ a page's difference

pub(crate) struct SegmentView {
    pub(crate) text: String,
    pub(crate) marked: bool,
}

pub(crate) struct LineView {
    pub(crate) removed: bool,
    pub(crate) added: bool,
    pub(crate) note: Option<String>,
    pub(crate) segments: Vec<SegmentView>,
}

pub(crate) struct HunkTpl {
    pub(crate) heading: String,
    pub(crate) raw: Option<String>,
    pub(crate) lines: Vec<LineView>,
}

#[derive(Template)]
#[template(path = "diff.html")]
pub(crate) struct DiffTpl<'a> {
    pub(crate) page: &'a Page,
    pub(crate) shell: &'a Shell,
    pub(crate) title: String,
    pub(crate) heading: String,
    pub(crate) view_note: Option<String>,
    pub(crate) range: Rich,
    pub(crate) summary: Vec<String>,
    pub(crate) notes: Vec<String>,
    pub(crate) refinement: Option<String>,
    pub(crate) hunks: Vec<HunkTpl>,
    pub(crate) added_label: String,
    pub(crate) removed_label: String,
    pub(crate) current: LinkView,
    /// Further ways on, after the one to the page as it is now: a diff between views names the page in each.
    pub(crate) more: Vec<LinkView>,
}

pub(crate) fn hunk_view(t: T, hunk: &HunkView) -> HunkTpl {
    match hunk {
        HunkView::Raw(text) => HunkTpl {
            heading: t.get(Key::DiffHunkPlain),
            raw: Some(text.clone()),
            lines: Vec::new(),
        },
        HunkView::Lines(h) => HunkTpl {
            heading: match h.new_start {
                Some(line) => t.msg(Key::DiffHunkNear).with("line", line).text(),
                None => t.get(Key::DiffHunkPlain),
            },
            raw: None,
            lines: h
                .lines
                .iter()
                .map(|line| LineView {
                    removed: line.kind == LineKind::Removed,
                    added: line.kind == LineKind::Added,
                    note: (line.kind == LineKind::Marker).then(|| t.get(Key::DiffNoNewline)),
                    segments: line
                        .segments
                        .iter()
                        .map(|s| SegmentView {
                            text: s.text.clone(),
                            marked: s.marked,
                        })
                        .collect(),
                })
                .collect(),
        },
    }
}

/// `GET /{slug}/-/diff/{from}/{to}/{title}`.
pub(crate) async fn diff(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    path: Result<Path<(String, String, String, String)>, PathRejection>,
    params: Params,
) -> Response {
    let (Ok(Path((slug, from, to, title))), Some(services)) = (path, services_of(&state)) else {
        return generic_not_found(&page);
    };
    let params = params.map(|Query(p)| p).unwrap_or_default();
    let t = page.t();
    let done = blocking(move || {
        let start = start(&services, &headers, &slug, &params)?.reached_by_a_move(
            &services,
            &params,
            &[&from, &to],
        );
        match services
            .read
            .page_diff(&start.wiki, start.full.as_deref(), &from, &to, &title)
        {
            Ok(DiffOutcome::Found(diff)) => Ok((start, diff)),
            Ok(DiffOutcome::NoSuchChange) => {
                // Either end may be an id from before a removal rebuilt the history (RFC 013 D-8): both are led to the new ones.
                let one = |id: &str| services.read.moved_block(&start.wiki, id).ok().flatten();
                let (a, b) = (one(&from), one(&to));
                match (&a, &b) {
                    (None, None) => Err(Early::NoSuchChange(start.wiki)),
                    // **The end that did not move is the request's own text**: it goes into the address only as an id (RM-M13).
                    (Some(_), None) if !crate::url::is_block_id(&to) => {
                        Err(Early::NoSuchChange(start.wiki))
                    }
                    (None, Some(_)) if !crate::url::is_block_id(&from) => {
                        Err(Early::NoSuchChange(start.wiki))
                    }
                    _ => {
                        let first = if a.is_some() { &from } else { &to };
                        let address = crate::url::diff_path(
                            start.wiki.slug.as_str(),
                            start.view.as_deref(),
                            a.as_ref().map_or(from.as_str(), |m| m.new_block.as_str()),
                            b.as_ref().map_or(to.as_str(), |m| m.new_block.as_str()),
                            &title,
                        );
                        Err(Early::Moved(with_moved(&address, first)))
                    }
                }
            }
            Ok(DiffOutcome::Hidden(hidden)) => {
                // A side that is hidden gives no difference: the page says which side, and why.
                let mut paragraphs = Vec::new();
                for (side, mark) in [
                    (Key::TombstoneDiffFrom, &hidden.from_hidden),
                    (Key::TombstoneDiffTo, &hidden.to_hidden),
                ] {
                    if let Some(mark) = mark {
                        paragraphs.push(t.get(side));
                        paragraphs.extend(crate::tombstone::mark_facts(t, mark));
                    }
                }
                let slug = start.wiki.slug.as_str().to_owned();
                let view = start.view.clone();
                let choices = [
                    (hidden.from_number, &hidden.from),
                    (hidden.to_number, &hidden.to),
                ]
                .into_iter()
                .map(|(number, block)| Choice {
                    label: change_label(t, number),
                    href: change_path(&slug, view.as_deref(), block),
                })
                .collect();
                Err(Early::Hidden(
                    start.wiki,
                    Key::TombstoneDiffHeading,
                    paragraphs,
                    choices,
                ))
            }
            Ok(DiffOutcome::Ambiguous { candidates }) => Err(ambiguous(
                t,
                start.wiki,
                start.view.as_deref(),
                &title,
                candidates,
            )),
            Err(e) => Err(failed(&services, start.wiki, "a difference", e)),
        }
    })
    .await;
    settle(&page, done, |(start, diff)| {
        render_diff(&page, &start, &diff)
    })
}

fn render_diff(page: &Page, start: &Start, diff: &PageDiff) -> Response {
    let t = page.t();
    let wiki = &start.wiki;
    let slug = wiki.slug.as_str();
    let view = start.view.as_deref();
    let shell = Shell::of(wiki);
    // The text summary (A11Y-5): what the difference comes to, in words.
    let mut summary = Vec::new();
    if diff.added > 0 {
        summary.push(t.msg(Key::DiffSummaryAdded).n(diff.added).text());
    }
    if diff.removed > 0 {
        summary.push(t.msg(Key::DiffSummaryRemoved).n(diff.removed).text());
    }
    if summary.is_empty() {
        summary.push(page.get(Key::DiffSummaryNone));
    }
    let mut notes = Vec::new();
    notes.extend(start.moved_note(t));
    match diff.status {
        DiffStatus::Added => notes.push(page.get(Key::DiffStatusAdded)),
        DiffStatus::Removed => notes.push(page.get(Key::DiffStatusRemoved)),
        DiffStatus::Unchanged => notes.push(page.get(Key::DiffStatusUnchanged)),
        DiffStatus::Modified | DiffStatus::Other => {}
    }
    if diff.no_lines {
        notes.push(page.get(Key::DiffNoLines));
    }
    if diff.truncated {
        notes.push(
            t.msg(Key::DiffTruncated)
                .with("limit", MAX_DIFF_LINES)
                .text(),
        );
    }
    let marked = diff.hunks.iter().any(|h| match h {
        HunkView::Lines(h) => h.lines.iter().any(|l| l.segments.iter().any(|s| s.marked)),
        HunkView::Raw(_) => false,
    });
    let range = t
        .msg(Key::DiffFromTo)
        .link(
            "from",
            change_label(t, diff.from_number),
            change_path(slug, view, &diff.from),
        )
        .link(
            "to",
            change_label(t, diff.to_number),
            change_path(slug, view, &diff.to),
        )
        .html();
    let rendered = DiffTpl {
        page,
        shell: &shell,
        title: t
            .msg(Key::TitleDiff)
            .with("page", &diff.title)
            .with("wiki", wiki.display_name.as_str())
            .product()
            .text(),
        heading: t.msg(Key::DiffHeading).with("title", &diff.title).text(),
        view_note: view_note(t, view),
        range,
        summary,
        notes,
        refinement: marked.then(|| page.get(Key::DiffRefinement)),
        hunks: diff.hunks.iter().map(|h| hunk_view(t, h)).collect(),
        added_label: page.get(Key::DiffAdded),
        removed_label: page.get(Key::DiffRemoved),
        current: LinkView {
            href: WikiLinks::new(t, slug, view).page_href(&diff.title),
            label: t.msg(Key::HistoryCurrent).with("title", &diff.title).text(),
        },
        more: Vec::new(),
    }
    .render();
    answer(StatusCode::OK, page, rendered)
}

// ------------------------------------------------------------------------------------ a permalink

/// What a permalink request came to, past the early ends.
enum Then {
    Page {
        start: Start,
        view: Box<inklkunn_core::read::PageView>,
        change: Box<ChangeInfo>,
        asked: String,
        /// What signed the page's content-origin addresses (RFC 011 D-4).
        signing: Option<crate::signed::Signing>,
    },
    Missing {
        start: Start,
        title: String,
        change: Box<ChangeInfo>,
    },
}

/// `GET /{slug}/-/at/{block}/{title}`.
pub(crate) async fn at(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    path: Result<Path<(String, String, String)>, PathRejection>,
    params: Params,
) -> Response {
    let (Ok(Path((slug, block, title))), Some(services)) = (path, services_of(&state)) else {
        return generic_not_found(&page);
    };
    let params = params.map(|Query(p)| p).unwrap_or_default();
    let t = page.t();
    let origins = state.origins.clone();
    let done = blocking(move || {
        let start = start(&services, &headers, &slug, &params)?.reached_by_a_move(
            &services,
            &params,
            &[&block],
        );
        // An older version's images are the wiki's files only as that version had them (RFC 011 D-1, D-3).
        // Signed where the wiki is one that anonymous may not read (D-4).
        let signing = services.signing_for(&start.wiki);
        let links = WikiLinks::new(t, start.wiki.slug.as_str(), start.view.as_deref())
            .with_files(&origins, signing.clone());
        match services
            .read
            .page_at(&start.wiki, start.full.as_deref(), &block, &title, &links)
        {
            Ok(AtOutcome::Found { view, change }) => Ok(Then::Page {
                start,
                view,
                change,
                asked: title,
                signing,
            }),
            Ok(AtOutcome::PageMissing { title, change }) => Ok(Then::Missing {
                start,
                title,
                change,
            }),
            Ok(AtOutcome::NoSuchChange) => {
                match led_from(&services, &start.wiki, &block, |new| {
                    crate::url::at_path(
                        start.wiki.slug.as_str(),
                        start.view.as_deref(),
                        new,
                        &title,
                    )
                }) {
                    Some(to) => Err(Early::Moved(to)),
                    None => Err(Early::NoSuchChange(start.wiki)),
                }
            }
            Ok(AtOutcome::Hidden { change, text, .. }) => {
                // The text is hidden: the page says so and why (the hiding of the change that wrote it, which is not always the
                // change it is after), and the change it is after is one link away.
                let mut paragraphs = vec![t.get(Key::TombstoneAtHidden)];
                paragraphs.extend(crate::tombstone::mark_facts(t, &text));
                let link = change_link(t, &start, &change);
                let choices = vec![Choice {
                    label: link.label,
                    href: link.href,
                }];
                Err(Early::Hidden(
                    start.wiki,
                    Key::TombstoneAtHeading,
                    paragraphs,
                    choices,
                ))
            }
            Ok(AtOutcome::Ambiguous { candidates }) => Err(ambiguous(
                t,
                start.wiki,
                start.view.as_deref(),
                &title,
                candidates,
            )),
            Err(e) => Err(failed(&services, start.wiki, "a page at a change", e)),
        }
    })
    .await;
    settle(&page, done, |then| match then {
        Then::Page {
            start,
            view,
            change,
            asked,
            signing,
        } => render_at(&page, &start, &view, &change, &asked, signing),
        Then::Missing {
            start,
            title,
            change,
        } => {
            let t = page.t();
            let link = change_link(t, &start, &change);
            notice(
                &page,
                &start.wiki,
                StatusCode::NOT_FOUND,
                Key::AtMissingHeading,
                vec![
                    t.msg(Key::AtMissingBody)
                        .with("title", &title)
                        .with("change", &link.label)
                        .text(),
                ],
                vec![Choice {
                    label: link.label,
                    href: link.href,
                }],
                None,
            )
        }
    })
}

fn change_link(t: T, start: &Start, change: &ChangeInfo) -> LinkView {
    LinkView {
        href: change_path(
            start.wiki.slug.as_str(),
            start.view.as_deref(),
            &change.block_id,
        ),
        label: change_label(t, change.number),
    }
}

fn render_at(
    page: &Page,
    start: &Start,
    view: &inklkunn_core::read::PageView,
    change: &ChangeInfo,
    asked: &str,
    signing: Option<crate::signed::Signing>,
) -> Response {
    let t = page.t();
    let wiki = &start.wiki;
    let links = WikiLinks::new(t, wiki.slug.as_str(), start.view.as_deref());
    let link = change_link(t, start, change);
    let current = links.page_href(&view.meta.title);
    let banner = Banner {
        lines: vec![
            t.msg(Key::AtBanner)
                .link("change", link.label, link.href)
                .html(),
            t.msg(Key::AtCurrent)
                .link("current", page.get(Key::AtCurrentLabel), current)
                .html(),
            // The page's links are drawn against today's titles, not those of the point it shows.
            t.msg(Key::AtLinks).html(),
        ],
    };
    let mut banner = banner;
    // Reached by a `308` from an id a removal moved (RFC 013 D-8): said once, here.
    banner.lines.extend(start.moved.map(|at| {
        t.msg(Key::ChangeMoved)
            .with("date", crate::time::utc_minutes(at))
            .html()
    }));
    found_with(
        page,
        wiki,
        view,
        asked,
        start.view.as_deref(),
        Variant {
            title: Some(
                t.msg(Key::TitleAt)
                    .with("page", &view.meta.title)
                    .with("number", change.number)
                    .with("wiki", wiki.display_name.as_str())
                    .product()
                    .text(),
            ),
            banner: Some(banner),
            signing,
        },
    )
}

#[cfg(test)]
mod tests;
