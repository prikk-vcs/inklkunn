//! The page about one file of the wiki, and the two ways down (RFC 011 D-5, D-6; handoff A-T4; threat model C-15i, C-17d, INV-13).
//!
//! - **`/{slug}/-/attachment/{path}`**, on the application origin, under the page's read check (existence-neutral: a wiki that is not
//!   there, one the person may not read, and a file that is not there are one answer, byte for byte). It says the file's name, size and
//!   type, shows an image from the content origin, **shows the licence and the attribution its sidecar states as escaped text** (an
//!   address in them is text, never a link: C-17d), links the change that last wrote it, and, to the people who moderate, offers the two
//!   ways down. **A hidden file is its tombstone** and nothing else: no size, no preview, no sidecar. The page reads no byte of the file
//!   ([`inklkunn_core::read::ReadService::attachment_page`]).
//! - **`/{slug}/-/attachment-hide/{path}`**: the form of the `moderate` rung that hides this one file, and the act
//!   ([`inklkunn_core::tombstone::ModerationService::hide_file`]). The screen says *hide this file*, never the kind of the record.
//! - **`/{slug}/-/attachment-remove/{path}`**: the form that sends a proposal removing the file and its sidecar for review, which names
//!   the pages at the tip that embed it or link to it (the link graph's backlinks), so that what the removal leaves without its image is
//!   seen before the proposal is made. It is an ordinary proposal, held for review, reviewed and accepted under the rules in force, with
//!   every check of a proposal (a person's own words are only its summary, so there is no draft to edit).
//!
//! **The type is the name's** (what the extension says, and a few more known ones): no byte is read for it, so a file whose bytes are not
//! what its name says is a preview that does not show, and the content origin serves it as the download it then is.

use std::collections::HashMap;

use askama::Template;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use inklkunn_core::Action;
use inklkunn_core::proposal::rollback::attachment_removal_edit;
use inklkunn_core::read::{
    AttachmentFiles, AttachmentPage, Backlink, HeldAttachment, Presentation, ReadError, Sidecar,
};
use inklkunn_core::tombstone::{MAX_NOTE_CHARS, ModerationError};
use inklkunn_markup::frontmatter::{Value, parse_yaml};
use inklkunn_store::ReasonCategory;

use crate::catalog::{Key, T};
use crate::csrf::Decided;
use crate::discover::Subject;
use crate::file::media_type_of_name;
use crate::history::LinkView;
use crate::logline::Line;
use crate::logline::vocabulary::event;
use crate::pages::{Page, PageState, answer};
use crate::present::WikiLinks;
use crate::proposals::words::size_label;
use crate::proposals::{
    Ctx, SMALL_FORM_LIMIT, fields_of, from_this_site, needs_account, refused as proposal_refused,
    see, serve,
};
use crate::tombstone::form::{Outcome, form_fields, outcome_page, refused as moderation_refused};
use crate::tombstone::paths::{fields as moderation_fields, log as moderation_log};
use crate::tombstone::{category_word, mark_facts};
use crate::url::change_path;
use crate::wiki::{Choice, Shell, generic_not_found, notice, with_retry_after};

type PathRel = Result<Path<(String, String)>, PathRejection>;
type Raw = crate::proposals::urlencoded::Raw;

/// The body bound of the forms: a category, a note, a summary.
pub(crate) const FORM_LIMIT: usize = SMALL_FORM_LIMIT;

/// The name of the summary field of the removal's form.
const SUMMARY: &str = "summary";

/// The name of the removal form's hidden field: the block of the tip the form was shown at (L-9). A request that carries another is not
/// the one the person read, and proposes nothing.
const TIP: &str = "tip";

/// The most characters of a sidecar's value the page says: a line, as a licence and an attribution are.
const MAX_VALUE_CHARS: usize = 300;

// ------------------------------------------------------------------------------------ the addresses

/// `/<slug>/-/attachment/<path>`: the page about the file `attachments/<path>`.
pub(crate) fn page_path(slug: &str, rel: &str) -> String {
    format!(
        "/{slug}/-/attachment/{}",
        inklkunn_markup::percent_encode(rel)
    )
}

/// `/<slug>/-/attachment-hide/<path>`: the form that hides the file.
pub(crate) fn hide_path(slug: &str, rel: &str) -> String {
    format!(
        "/{slug}/-/attachment-hide/{}",
        inklkunn_markup::percent_encode(rel)
    )
}

/// `/<slug>/-/attachment-remove/<path>`: the form that proposes removing the file.
pub(crate) fn remove_path(slug: &str, rel: &str) -> String {
    format!(
        "/{slug}/-/attachment-remove/{}",
        inklkunn_markup::percent_encode(rel)
    )
}

/// The last component of a path, which is the file's name.
fn name_of(rel: &str) -> &str {
    rel.rsplit('/').next().unwrap_or(rel)
}

// ------------------------------------------------------------------------------------ what a sidecar says

/// What a file's sidecar states of its licence, its attribution and its source: **text as written, a line each**, never an address that
/// leads anywhere (C-17d): a template escapes it and writes it in no `href`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SidecarFacts {
    pub(crate) license: Option<String>,
    pub(crate) attribution: Option<String>,
    pub(crate) source: Option<String>,
}

/// A character with no shape of its own that changes how the text around it is drawn or read: the bidirectional controls and isolates, the
/// zero-width and joining marks, the word joiner and the invisible operators, the byte-order mark, the soft hyphen, the Arabic letter mark.
/// (Unicode's *format* characters, the ones a sidecar's licence and attribution have no use for and an attacker has: `<bdi>` would only
/// keep their effect inside the line, so they are **taken out**.)
fn is_invisible_format(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
    )
}

/// A value of a sidecar as one line: control characters made spaces, invisible format characters taken out ([`is_invisible_format`]), cut
/// at [`MAX_VALUE_CHARS`]. `None` for what is not text or is empty.
fn line_of(value: &Value) -> Option<String> {
    let text: String = value
        .as_str()?
        .chars()
        .filter(|c| !is_invisible_format(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return None;
    }
    Some(if text.chars().count() > MAX_VALUE_CHARS {
        let mut cut: String = text.chars().take(MAX_VALUE_CHARS).collect();
        cut.push('…');
        cut
    } else {
        text
    })
}

/// What `text`, a sidecar, states; `None` when it is not in the plain YAML the wiki reads (the page says it cannot be read).
pub(crate) fn sidecar_facts(text: &str) -> Option<SidecarFacts> {
    let Value::Map(pairs) = parse_yaml(text).ok()? else {
        return Some(SidecarFacts::default());
    };
    let find = |key: &str| {
        pairs
            .iter()
            .find(|(k, _)| k == key)
            .and_then(|(_, v)| line_of(v))
    };
    Some(SidecarFacts {
        license: find("license"),
        attribution: find("attribution").or_else(|| find("author")),
        source: find("source"),
    })
}

// ------------------------------------------------------------------------------------ the page

struct Preview {
    src: String,
    alt: String,
}

struct Download {
    note: String,
    href: String,
    label: String,
}

#[derive(Template)]
#[template(path = "attachment.html")]
struct PageTpl<'a> {
    page: &'a Page,
    shell: &'a Shell,
    title: String,
    heading: String,
    /// What a hidden file says in its place: the lines of its tombstone, and nothing else of it.
    tombstone: Option<Vec<String>>,
    name: String,
    size: String,
    media: String,
    preview: Option<Preview>,
    download: Option<Download>,
    notes: Vec<String>,
    sidecar_notes: Vec<String>,
    last_change: Option<LinkView>,
    actions: Vec<Choice>,
}

/// The sentence that says the page cannot be made yet: whose file it is has not been settled.
fn unchecked(page: &Page, ctx: &Ctx) -> Response {
    with_retry_after(notice(
        page,
        &ctx.wiki,
        StatusCode::SERVICE_UNAVAILABLE,
        Key::UncheckedHeading,
        vec![page.get(Key::UncheckedBody)],
        Vec::new(),
        None,
    ))
}

fn unavailable(page: &Page, ctx: &Ctx, kind: &'static str) -> Response {
    ctx.log(Line::warn(event::ATTACHMENT_PAGE_NOT_MADE).kind(kind));
    with_retry_after(notice(
        page,
        &ctx.wiki,
        StatusCode::SERVICE_UNAVAILABLE,
        Key::UnavailableHeading,
        vec![page.get(Key::UnavailableBody)],
        Vec::new(),
        None,
    ))
}

/// The page title and heading: *File {name}*.
fn heading_of(t: T, rel: &str) -> String {
    t.msg(Key::AttachmentHeading)
        .with("name", name_of(rel))
        .text()
}

fn title_of(t: T, ctx: &Ctx, rel: &str) -> String {
    t.msg(Key::TitlePage)
        .with("page", heading_of(t, rel))
        .with("wiki", ctx.wiki.display_name.as_str())
        .product()
        .text()
}

fn draw(
    page: &Page,
    ctx: &Ctx,
    rel: &str,
    origins: &crate::discover::Origins,
    shown: Result<&HeldAttachment, &inklkunn_core::tombstone::Mark>,
) -> Response {
    let t = page.t();
    let head = page.wiki_head(&ctx.wiki, Subject::Wiki);
    let shell = Shell::of(&ctx.wiki);
    let slug = ctx.slug();
    let name = name_of(rel);
    let may_moderate = ctx
        .services
        .moderation
        .may_moderate(&ctx.principal, &ctx.wiki);
    let links =
        WikiLinks::new(t, slug, None).with_files(origins, ctx.services.signing_for(&ctx.wiki));
    let (media, image) = media_type_of_name(name);
    let mut actions: Vec<Choice> = Vec::new();
    let mut tpl = PageTpl {
        page: &head,
        shell: &shell,
        title: title_of(t, ctx, rel),
        heading: heading_of(t, rel),
        tombstone: None,
        name: t.msg(Key::AttachmentName).with("name", name).text(),
        size: String::new(),
        media: t.msg(Key::AttachmentType).with("type", media).text(),
        preview: None,
        download: None,
        notes: Vec::new(),
        sidecar_notes: Vec::new(),
        last_change: None,
        actions: Vec::new(),
    };
    match shown {
        Err(mark) => {
            // The tombstone is the page: what is hidden, why, by which role and when, never a name; and nothing of the file.
            let mut lines = vec![t.get(Key::FileHidden)];
            lines.extend(mark_facts(t, mark));
            tpl.tombstone = Some(lines);
        }
        Ok(held) => {
            tpl.size = t
                .msg(Key::AttachmentSize)
                .with("size", size_label(t, held.size))
                .text();
            if let Some(src) = links.attachment_src(rel) {
                if image {
                    tpl.preview = Some(Preview {
                        src,
                        alt: t.msg(Key::AttachmentPreviewAlt).with("name", name).text(),
                    });
                } else {
                    tpl.download = Some(Download {
                        note: t.get(Key::AttachmentDownload),
                        href: src,
                        label: t.msg(Key::AttachmentDownloadLink).with("name", name).text(),
                    });
                }
            } else if links.attachments_withheld() {
                // A restricted wiki on a server with no key: no address is written, and the page says so (RFC 011 D-4, D-7).
                tpl.notes.push(t.get(Key::FileEmbedUnavailable));
            }
            let (facts, note) = match &held.sidecar {
                Sidecar::Text(text) => match sidecar_facts(text) {
                    Some(facts) => (facts, None),
                    None => (
                        SidecarFacts::default(),
                        Some(t.get(Key::AttachmentSidecarUnreadable)),
                    ),
                },
                Sidecar::Absent => (SidecarFacts::default(), None),
                Sidecar::Unreadable => (
                    SidecarFacts::default(),
                    Some(t.get(Key::AttachmentSidecarUnreadable)),
                ),
                Sidecar::Hidden(_) => (
                    SidecarFacts::default(),
                    Some(t.get(Key::AttachmentSidecarHidden)),
                ),
            };
            // An image always leads to its licence: the file's own, or the wiki's.
            // The wiki's licence is said for a file whose note says none, **never in place of a note that is hidden or cannot be read**: that
            // note may state one, and what is said instead would be a claim about a file whose own words are not given.
            match facts.license {
                Some(license) => tpl.notes.push(
                    t.msg(Key::AttachmentLicense)
                        .with("license", license)
                        .text(),
                ),
                None if note.is_none() => tpl.notes.push(
                    t.msg(Key::AttachmentLicenseWiki)
                        .with("license", ctx.wiki.default_license.as_str())
                        .text(),
                ),
                None => {}
            }
            if let Some(attribution) = facts.attribution {
                tpl.notes.push(
                    t.msg(Key::AttachmentAttribution)
                        .with("attribution", attribution)
                        .text(),
                );
            }
            if let Some(source) = facts.source {
                tpl.notes
                    .push(t.msg(Key::AttachmentSource).with("source", source).text());
            }
            tpl.sidecar_notes.extend(note);
            tpl.last_change = held.written_by.as_deref().map(|block| LinkView {
                href: change_path(slug, None, block),
                label: t.get(Key::AttachmentLastChange),
            });
            if may_moderate {
                actions.push(Choice {
                    label: t.get(Key::AttachmentHideLink),
                    href: hide_path(slug, rel),
                });
            }
        }
    }
    // **Each action is offered to whoever may take it, and to no one else** (the 0.6.0 build's N-6): *propose removal* to whoever the
    // route's own guard serves (`propose`, the very question `may_propose` asks of the form), *hide this file* to the `moderate` rung
    // (above), and the way back from a hide to the rung that restores. A control is never offered to someone it would refuse, and never
    // withheld from someone it would serve.
    if ctx.may_wiki(Action::Propose) {
        actions.push(Choice {
            label: t.get(Key::AttachmentRemoveLink),
            href: remove_path(slug, rel),
        });
    }
    if may_moderate && tpl.tombstone.is_some() {
        // A hidden file is restored from the log, where every hide is.
        actions.push(Choice {
            label: t.get(Key::ModerateBack),
            href: moderation_log(slug),
        });
    }
    tpl.actions = actions;
    let mut res = answer(StatusCode::OK, &head, tpl.render());
    // A page that wrote a signed address (the preview, the download) is written for this view and never stored (RFC 011 D-4).
    if !links.keeps_pages() {
        crate::headers::no_store(&mut res);
    }
    res
}

/// `GET /{slug}/-/attachment/{*path}`.
pub(crate) async fn attachment_page(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    path: PathRel,
) -> Response {
    let (Ok(Path((slug, rel))), Some(services)) = (path, crate::wiki::services_of(&state)) else {
        return generic_not_found(&page);
    };
    let origins = state.origins.clone();
    serve(page, move |page| {
        let Some(ctx) = Ctx::open(&services, &headers, &slug) else {
            return generic_not_found(page);
        };
        match services.read.attachment_page(&ctx.wiki, &rel) {
            Ok(AttachmentPage::NotThere) => generic_not_found(page),
            Ok(AttachmentPage::Hidden(mark)) => draw(page, &ctx, &rel, &origins, Err(&mark)),
            Ok(AttachmentPage::Held(held)) => draw(page, &ctx, &rel, &origins, Ok(&held)),
            Err(ReadError::NotCheckedYet) => unchecked(page, &ctx),
            Err(ReadError::CouldNotBeReadNow(cause)) => unavailable(page, &ctx, cause.log_kind()),
            // A name, a view or a page the read refuses is no file.
            Err(_) => generic_not_found(page),
        }
    })
    .await
}

// ------------------------------------------------------------------------------------ hide this file

struct Cat {
    value: &'static str,
    label: String,
    checked: bool,
}

#[derive(Template)]
#[template(path = "attachment_hide.html")]
struct HideTpl<'a> {
    page: &'a Page,
    shell: &'a Shell,
    title: String,
    heading: String,
    problems: Vec<String>,
    intro: String,
    still_held: String,
    action: String,
    category_legend: String,
    category_field: &'static str,
    categories: Vec<Cat>,
    note_label: String,
    note_field: &'static str,
    typed_note: String,
    note_max: usize,
    button: String,
    back: Choice,
}

fn hide_form(
    page: &Page,
    ctx: &Ctx,
    rel: &str,
    typed: (Option<ReasonCategory>, &str),
    problems: Vec<String>,
    status: StatusCode,
) -> Response {
    let t = page.t();
    let head = page.wiki_head(&ctx.wiki, Subject::Wiki);
    let shell = Shell::of(&ctx.wiki);
    let slug = ctx.slug();
    let rendered = HideTpl {
        page: &head,
        shell: &shell,
        title: title_of(t, ctx, rel),
        heading: t.get(Key::AttachmentHideLink),
        problems,
        intro: t
            .msg(Key::AttachmentHideIntro)
            .with("name", name_of(rel))
            .text(),
        still_held: t.get(Key::ModerateStillHeld),
        action: hide_path(slug, rel),
        category_legend: t.get(Key::ModerateCategoryLegend),
        category_field: moderation_fields::CATEGORY,
        categories: ReasonCategory::ALL
            .into_iter()
            .map(|c| Cat {
                value: c.as_str(),
                label: category_word(t, c),
                checked: typed.0 == Some(c),
            })
            .collect(),
        note_label: t.get(Key::ModerateNoteLabel),
        note_field: moderation_fields::NOTE,
        typed_note: typed.1.to_owned(),
        note_max: MAX_NOTE_CHARS,
        button: t.get(Key::AttachmentHideLink),
        back: Choice {
            label: t.get(Key::ModerateBack),
            href: moderation_log(slug),
        },
    }
    .render();
    answer(status, &head, rendered)
}

/// The checks every request of a moderation form makes: an account that may moderate here.
fn may_moderate_here(page: &Page, ctx: &Ctx) -> Option<Response> {
    if let Some(response) = needs_account(page, ctx) {
        return Some(response);
    }
    (!ctx
        .services
        .moderation
        .may_moderate(&ctx.principal, &ctx.wiki))
    .then(|| outcome_page(page, ctx, &Outcome::NotAllowed))
}

/// `GET /{slug}/-/attachment-hide/{*path}`.
pub(crate) async fn hide_get(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    path: PathRel,
) -> Response {
    let (Ok(Path((slug, rel))), Some(services)) = (path, crate::wiki::services_of(&state)) else {
        return generic_not_found(&page);
    };
    serve(page, move |page| {
        let Some(ctx) = Ctx::open(&services, &headers, &slug) else {
            return generic_not_found(page);
        };
        if let Some(response) = may_moderate_here(page, &ctx) {
            return response;
        }
        match services.read.attachment_files(&ctx.wiki, &rel) {
            Ok(Some(_)) => hide_form(page, &ctx, &rel, (None, ""), Vec::new(), StatusCode::OK),
            Ok(None) => generic_not_found(page),
            Err(ReadError::NotCheckedYet) => unchecked(page, &ctx),
            Err(ReadError::CouldNotBeReadNow(cause)) => unavailable(page, &ctx, cause.log_kind()),
            Err(_) => generic_not_found(page),
        }
    })
    .await
}

/// `POST /{slug}/-/attachment-hide/{*path}`: hide the file and its sidecar, in one act.
pub(crate) async fn hide_post(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    decided: Decided,
    path: PathRel,
    form: Raw,
) -> Response {
    if let Some(response) = from_this_site(&page, &headers) {
        return response;
    }
    let (Ok(Path((slug, rel))), Some(services)) = (path, crate::wiki::services_of(&state)) else {
        return generic_not_found(&page);
    };
    serve(page, move |page| {
        let Some(ctx) = Ctx::open_deciding(&services, &decided, &slug) else {
            return generic_not_found(page);
        };
        if let Some(response) = may_moderate_here(page, &ctx) {
            return response;
        }
        let given = match form_fields(page, &ctx, &headers, form) {
            Ok(f) => f,
            Err(response) => return *response,
        };
        let category = given
            .get(moderation_fields::CATEGORY)
            .and_then(|c| ReasonCategory::parse(c));
        let note = given
            .get(moderation_fields::NOTE)
            .cloned()
            .unwrap_or_default();
        let t = page.t();
        let again = |problem: String, status: StatusCode| {
            hide_form(page, &ctx, &rel, (category, &note), vec![problem], status)
        };
        let Some(category) = category else {
            return again(
                t.get(Key::ModerateProblemNoPart),
                StatusCode::UNPROCESSABLE_ENTITY,
            );
        };
        match services
            .moderation
            .hide_file(&ctx.principal, &ctx.wiki, &rel, category, &note)
        {
            Ok(_) => notice(
                page,
                &ctx.wiki,
                StatusCode::OK,
                Key::ModerateHeading,
                vec![t.get(Key::ModerateDoneHidden)],
                vec![Choice {
                    label: t.get(Key::ModerateBack),
                    href: moderation_log(ctx.slug()),
                }],
                None,
            ),
            Err(ModerationError::AlreadyHidden) => {
                again(t.get(Key::ModerateProblemAlready), StatusCode::CONFLICT)
            }
            Err(ModerationError::Note) => again(
                t.msg(Key::ModerateProblemNote)
                    .with("limit", MAX_NOTE_CHARS)
                    .text(),
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            Err(ModerationError::Changed) => {
                again(t.get(Key::ModerateProblemChanged), StatusCode::CONFLICT)
            }
            Err(other) => moderation_refused(page, &ctx, &other),
        }
    })
    .await
}

// ------------------------------------------------------------------------------------ propose removing it

#[derive(Template)]
#[template(path = "attachment_remove.html")]
struct RemoveTpl<'a> {
    page: &'a Page,
    shell: &'a Shell,
    title: String,
    heading: String,
    problems: Vec<String>,
    intro: String,
    pages_intro: String,
    pages: Vec<LinkView>,
    /// What the protections of those pages ask of whoever accepts the removal (N-5), in the one display.
    protections: Vec<crate::protections::NoticeView>,
    action: String,
    tip_field: &'static str,
    tip: String,
    summary_field: &'static str,
    summary_label: String,
    summary_hint: String,
    summary_max: usize,
    summary: String,
    button: String,
    back: Choice,
}

/// The pages at the tip that embed the file or link to it, as links, and the sentence over them: the list, the sentence for an empty one, or
/// the sentence that it could not be made.
fn embedding_pages(ctx: &Ctx, t: T, path: &str) -> (String, Vec<LinkView>) {
    match ctx
        .services
        .read
        .attachment_backlinks(&ctx.wiki, None, path)
    {
        Ok(backlinks) => {
            let links = pages_of(t, ctx.slug(), &backlinks);
            if links.is_empty() {
                (t.get(Key::AttachmentPagesNone), links)
            } else if embedding_page_paths(ctx, None, &[path]).too_many {
                // The list is full (S-2): the sentence says so before it, and that the removal cannot be accepted.
                let said = crate::proposals::words::invalid_text(
                    t,
                    inklkunn_core::proposal::Invalid::AttachmentOnTooManyPages,
                );
                (
                    format!("{said} {}", t.get(Key::AttachmentPagesIntro)),
                    links,
                )
            } else {
                (t.get(Key::AttachmentPagesIntro), links)
            }
        }
        Err(e) => {
            ctx.log(Line::warn(event::ATTACHMENT_PAGES_NOT_LISTED).kind(e.log_kind()));
            (t.get(Key::AttachmentPagesUnknown), Vec::new())
        }
    }
}

/// What [`embedding_page_paths`] found.
pub(crate) struct EmbeddingPages {
    /// The repository paths of the pages that show or link to the files, each once, in path order.
    pub(crate) paths: Vec<String>,
    /// A file is shown or linked by so many pages that the link graph's list for it is full (S-2): the acceptance refuses the removal
    /// ([`inklkunn_core::proposal::Invalid::AttachmentOnTooManyPages`]), and the page says so. That file's pages are not in `paths`.
    pub(crate) too_many: bool,
}

/// **The repository paths of the pages at the tip of `view` that embed or link to the files (repository paths, no sidecar) a change removes**:
/// the pages whose protections the removal meets (the 0.6.0 build's N-5; the acceptance asks the same of the same graph, by the same
/// question, `ReadService::embedding_pages_of`, whose *full list* is `too_many` here). What cannot be read is left out: this is the
/// display of what is asked, which decides nothing (the acceptance does, and fails closed).
pub(crate) fn embedding_page_paths(
    ctx: &Ctx,
    view: Option<&str>,
    removed: &[&str],
) -> EmbeddingPages {
    let mut paths: Vec<String> = Vec::new();
    let mut too_many = false;
    for file in removed
        .iter()
        .filter(|p| inklkunn_core::proposal::files::is_attachment_path(p))
        .filter(|p| !p.ends_with(inklkunn_core::read::SIDECAR_SUFFIX))
    {
        match ctx
            .services
            .read
            .embedding_pages_of(&ctx.wiki, view, &[(*file).to_owned()])
        {
            Ok(Some(pages)) => paths.extend(pages),
            Ok(None) => too_many = true,
            Err(_) => {}
        }
    }
    paths.sort();
    paths.dedup();
    EmbeddingPages { paths, too_many }
}

/// The pages of `backlinks`, each once, as links to them.
pub(crate) fn pages_of(t: T, slug: &str, backlinks: &[Backlink]) -> Vec<LinkView> {
    let links = WikiLinks::new(t, slug, None);
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for b in backlinks {
        if seen.contains(&b.from_path.as_str()) {
            continue;
        }
        seen.push(&b.from_path);
        out.push(LinkView {
            href: Presentation::page_href(&links, &b.from_title),
            label: b.from_title.clone(),
        });
    }
    out
}

fn remove_form(
    page: &Page,
    ctx: &Ctx,
    rel: &str,
    tip: &str,
    summary: &str,
    problems: Vec<String>,
    status: StatusCode,
) -> Response {
    let t = page.t();
    let head = page.wiki_head(&ctx.wiki, Subject::Wiki);
    let shell = Shell::of(&ctx.wiki);
    let slug = ctx.slug();
    let (pages_intro, pages) = match path_of(rel) {
        Some(path) => embedding_pages(ctx, t, &path),
        None => (t.get(Key::AttachmentPagesNone), Vec::new()),
    };
    let embedding = path_of(rel)
        .map(|path| embedding_page_paths(ctx, None, &[path.as_str()]).paths)
        .unwrap_or_default();
    let protections = crate::protections::views(
        t,
        slug,
        &ctx.services
            .authorizer
            .protections_on_change(&ctx.principal, &ctx.wiki.id, &embedding),
    );
    let rendered = RemoveTpl {
        page: &head,
        shell: &shell,
        title: title_of(t, ctx, rel),
        heading: t.get(Key::AttachmentRemoveLink),
        problems,
        intro: t
            .msg(Key::AttachmentRemoveIntro)
            .with("name", name_of(rel))
            .text(),
        pages_intro,
        pages,
        protections,
        action: remove_path(slug, rel),
        tip_field: TIP,
        tip: tip.to_owned(),
        summary_field: SUMMARY,
        summary_label: t
            .msg(Key::ProposeLabelSummary)
            .with("limit", inklkunn_core::proposal::MAX_SUMMARY_CHARS)
            .text(),
        summary_hint: t.get(Key::ProposeSummaryHint),
        summary_max: inklkunn_core::proposal::MAX_SUMMARY_CHARS,
        summary: summary.to_owned(),
        button: t.get(Key::AttachmentRemoveButton),
        back: Choice {
            label: t.get(Key::AttachmentHeading),
            href: page_path(slug, rel),
        },
    }
    .render();
    answer(status, &head, rendered)
}

/// The repository path of the attachment `rel` names.
pub(crate) fn path_of(rel: &str) -> Option<String> {
    inklkunn_core::read::attachment_path(rel)
}

/// The default summary of the removal's proposal: the catalog's sentence in the person's language. **A summary is listed to everyone
/// (the proposals' lists, feeds and API), and the name of a file that moderation hides is the moderate rung's alone** (the 0.6.0 build's
/// N-4): for such a file the draft says *a file that is hidden*, unless the person may moderate. A file whose hiding cannot be asked is
/// read as hidden.
fn default_summary(t: T, ctx: &Ctx, rel: &str) -> String {
    let hidden = !matches!(
        ctx.services.read.attachment_page(&ctx.wiki, rel),
        Ok(AttachmentPage::Held(_) | AttachmentPage::NotThere)
    );
    let may_name = ctx
        .services
        .moderation
        .may_moderate(&ctx.principal, &ctx.wiki);
    if hidden && !may_name {
        return t.get(Key::AttachmentRemoveSummaryHidden);
    }
    t.msg(Key::AttachmentRemoveSummary)
        .with("name", name_of(rel))
        .text()
}

/// The checks every request of the removal's form makes: an account that may propose here.
fn may_propose(page: &Page, ctx: &Ctx) -> Option<Response> {
    if let Some(response) = needs_account(page, ctx) {
        return Some(response);
    }
    if ctx.may_wiki(Action::Propose) {
        return None;
    }
    Some(proposal_refused(
        page,
        ctx,
        &ctx.refusal_wiki(Action::Propose),
        Vec::new(),
    ))
}

/// `GET /{slug}/-/attachment-remove/{*path}`.
pub(crate) async fn remove_get(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    path: PathRel,
) -> Response {
    let (Ok(Path((slug, rel))), Some(services)) = (path, crate::wiki::services_of(&state)) else {
        return generic_not_found(&page);
    };
    serve(page, move |page| {
        let Some(ctx) = Ctx::open(&services, &headers, &slug) else {
            return generic_not_found(page);
        };
        if let Some(response) = may_propose(page, &ctx) {
            return response;
        }
        match services.read.attachment_files(&ctx.wiki, &rel) {
            Ok(Some(files)) => remove_form(
                page,
                &ctx,
                &rel,
                &files.block_id,
                &default_summary(page.t(), &ctx, &rel),
                Vec::new(),
                StatusCode::OK,
            ),
            Ok(None) => generic_not_found(page),
            Err(ReadError::NotCheckedYet) => unchecked(page, &ctx),
            Err(ReadError::CouldNotBeReadNow(cause)) => unavailable(page, &ctx, cause.log_kind()),
            Err(_) => generic_not_found(page),
        }
    })
    .await
}

/// `POST /{slug}/-/attachment-remove/{*path}`: the proposal, held for review, that removes the file and its sidecar.
pub(crate) async fn remove_post(
    State(state): State<PageState>,
    page: Page,
    headers: HeaderMap,
    decided: Decided,
    path: PathRel,
    form: Raw,
) -> Response {
    if let Some(response) = from_this_site(&page, &headers) {
        return response;
    }
    let (Ok(Path((slug, rel))), Some(services)) = (path, crate::wiki::services_of(&state)) else {
        return generic_not_found(&page);
    };
    serve(page, move |page| {
        let Some(ctx) = Ctx::open_deciding(&services, &decided, &slug) else {
            return generic_not_found(page);
        };
        if let Some(response) = may_propose(page, &ctx) {
            return response;
        }
        let given: HashMap<String, String> = match fields_of(page, &ctx, &headers, form) {
            Ok(given) => given,
            Err(response) => return *response,
        };
        let t = page.t();
        let files: AttachmentFiles = match services.read.attachment_files(&ctx.wiki, &rel) {
            Ok(Some(files)) => files,
            // The file went away between the form and the click: nothing is proposed, and the person is told.
            Ok(None) => {
                return notice(
                    page,
                    &ctx.wiki,
                    StatusCode::CONFLICT,
                    Key::AttachmentRemoveLink,
                    vec![t.get(Key::AttachmentRemoveGone)],
                    Vec::new(),
                    None,
                );
            }
            Err(ReadError::NotCheckedYet) => return unchecked(page, &ctx),
            Err(ReadError::CouldNotBeReadNow(cause)) => {
                return unavailable(page, &ctx, cause.log_kind());
            }
            Err(_) => return generic_not_found(page),
        };
        // The tip the person read the form at (L-9): another is a file that may no longer be the one they saw, and nothing is proposed.
        if given.get(TIP).map(String::as_str) != Some(files.block_id.as_str()) {
            return notice(
                page,
                &ctx.wiki,
                StatusCode::CONFLICT,
                Key::AttachmentRemoveLink,
                vec![t.get(Key::AttachmentRemoveGone)],
                Vec::new(),
                None,
            );
        }
        let summary = given.get(SUMMARY).map_or("", |s| s.trim());
        let summary = if summary.is_empty() {
            default_summary(t, &ctx, &rel)
        } else {
            summary.to_owned()
        };
        let Some(edit) = attachment_removal_edit(&summary, &files) else {
            return remove_form(
                page,
                &ctx,
                &rel,
                &files.block_id,
                &summary,
                vec![t.get(Key::InvalidIncomplete)],
                StatusCode::CONFLICT,
            );
        };
        match services
            .proposals
            .create_and_submit(&ctx.principal, &ctx.wiki, None, edit)
        {
            Ok(record) => see(&crate::proposals::paths::proposal(
                ctx.slug(),
                record.id.as_str(),
            )),
            Err(error) => proposal_refused(page, &ctx, &error, Vec::new()),
        }
    })
    .await
}

#[cfg(test)]
mod tests;
