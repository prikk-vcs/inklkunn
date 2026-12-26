//! *Why is this here?* (RFC 005 part 2 D-8; handoff K-T7): one page per wiki page, listing its paragraphs, each
//! with an anchor so that a single paragraph can be linked to, and for each the change that last changed it and
//! the change that first wrote it, as far as the page's history says.
//!
//! **Derived from prikk's history and the service's records, and nothing else.** The chain of a paragraph is the
//! read service's ([`inklkunn_core::read::ReadService::page_why`]: the history page's own bounds, the merge's own
//! matching), the people of a change are what its message records and no more than the history page says, and the
//! rest of a change (the proposal, its review, its acceptor's record, the sources the proposer gave) is read from
//! the proposal records **as the visitor may read them**. A proposal the message names and the visitor may not read
//! is one plain sentence; a proposal that the acceptance records do not tie to the change has no review shown.
//!
//! **The sources a change attached are read from the change itself** (maintenance M56): the source files it created
//! under `knowledge/sources/`, read at that change ([`inklkunn_core::read::ReadService::attached_sources`]), whether
//! or not a proposal is named, each as its reference **in text** (never a link to the outside) with the way to the
//! line of a claim's page that cites it (a source has no page of its own). A change that attached none says
//! nothing. The reads are bounded: [`MAX_ATTACHED_PER_CHANGE`] files for a change and [`MAX_ATTACHED_PER_REQUEST`]
//! for the request, the rest counted.
//!
//! **It never claims more than the method has.** A paragraph with an `^id` is said to be followed through its
//! anchor; any other is said to be *traced by matching the text*, in those words, with what that means, and the
//! sentences about when it was written are worded as what was found (*earliest wording found*), not as what
//! happened. A page whose history was read only as far as the history page reads says so, in words, with the
//! number of changes it read; so does a history that could not be followed.
//!
//! **Authorized as pages are, and existence-neutral for the wiki**: the handler begins as every handler of a wiki
//! does ([`open`]), so a wiki that is absent and one the visitor may not read are one page; a title no page has is
//! the page every missing title gets. No JavaScript, and no colour, icon or number that ranks: the page is a list
//! of sentences.

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use askama::Template;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use inklkunn_core::Principal;
use inklkunn_core::knowledge::index::KnowledgeIndex;
use inklkunn_core::read::{
    Attached, Basis, Chain, MAX_WHY_PARAGRAPHS, Presentation, Reach, ReadError, WhyOutcome, WhyPage,
};
use inklkunn_store::{AcceptanceOutcome, DecisionKind, ProposalId, ProposalRecord, WikiRecord};

use super::marks::{ParagraphClaim, distinct, offered};
use super::paths;
use crate::catalog::{Key, Rich, T};
use crate::discover::Subject;
use crate::history::{flags, people};
use crate::logline::Line;
use crate::logline::vocabulary::event;
use crate::pages::{Page, PageState, answer};
use crate::present::WikiLinks;
use crate::services::Services;
use crate::url::{change_path, history_path, view_ref};
use crate::wiki::{
    Shell, Shown, blocking, generic_not_found, open, present, render_failed, services_of,
};

type Params = Result<Query<HashMap<String, String>>, QueryRejection>;

/// The most items of a proposal's review (decisions, then comments) one change shows; the rest are counted and
/// left to the proposal's own page.
const MAX_REVIEW_ITEMS: usize = 20;
/// The most characters of a comment, a decision's words or a source that are shown; the proposal's page has all.
const MAX_SHOWN_CHARS: usize = 300;
/// The most characters of a paragraph's beginning that name its claim link.
const START_CHARS: usize = 40;
/// The most source files of one change that are read to be listed; the rest are counted.
pub(crate) const MAX_ATTACHED_PER_CHANGE: usize = 10;
/// The most source files one request reads in all (each is one read of the repository), whatever the number of
/// changes the page lists; a change that finds none left counts its sources instead.
pub(crate) const MAX_ATTACHED_PER_REQUEST: usize = 40;

// ------------------------------------------------------------------------------------ the view

struct Link {
    href: String,
    label: String,
}

struct ClaimLinkView {
    href: String,
    text: String,
    name: String,
}

struct ParagraphView {
    id: String,
    label: String,
    href: String,
    excerpt: String,
    claims: Vec<ClaimLinkView>,
    facts: Vec<Rich>,
    basis: Option<String>,
}

struct ReviewView {
    heading: String,
    none: Option<String>,
    items: Vec<String>,
    more: Option<String>,
}

struct SourcesView {
    heading: String,
    items: Vec<String>,
}

/// One source a change attached: its reference as text, and the way to the line that cites it.
struct AttachedItem {
    text: String,
    href: Option<(String, String)>,
}

struct AttachedView {
    heading: String,
    items: Vec<AttachedItem>,
    notes: Vec<String>,
}

struct ChangeView {
    id: String,
    heading: String,
    summary: Option<String>,
    people: Vec<String>,
    open: Link,
    proposal: Option<Rich>,
    note: Option<String>,
    review: Option<ReviewView>,
    sources: Option<SourcesView>,
    attached: Option<AttachedView>,
}

#[derive(Template)]
#[template(path = "why.html")]
struct WhyTpl<'a> {
    page: &'a Page,
    shell: &'a Shell,
    title: String,
    heading: String,
    view_note: Option<String>,
    intro: String,
    links: Vec<Link>,
    notes: Vec<String>,
    paragraphs_heading: String,
    none: Option<String>,
    paragraphs: Vec<ParagraphView>,
    changes_heading: String,
    changes_none: Option<String>,
    changes: Vec<ChangeView>,
}

/// What a request came to, before any template: the page asked about, with everything its sentences need already
/// read (the store and prikk are asked on the blocking thread, the template only prints).
enum Loaded {
    /// A page the wiki already has a word for (no such wiki, no such view, no such page, could not be read now).
    Shown(Shown),
    /// The paragraphs of the page.
    Page(Box<Prepared>),
}

struct Prepared {
    wiki: WikiRecord,
    view: Option<String>,
    title: String,
    notes: Vec<String>,
    paragraphs: Vec<ParagraphView>,
    changes: Vec<ChangeView>,
}

// ------------------------------------------------------------------------------------ small words

/// `text` on one line and at most [`MAX_SHOWN_CHARS`] characters, with an ellipsis where it was cut.
fn shortened(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= MAX_SHOWN_CHARS {
        return line;
    }
    let mut cut: String = line.chars().take(MAX_SHOWN_CHARS - 1).collect();
    cut.push('…');
    cut
}

/// The first [`START_CHARS`] characters of an excerpt, with an ellipsis where it was cut.
fn beginning(excerpt: &str) -> String {
    let mut chars = excerpt.chars();
    let start: String = chars.by_ref().take(START_CHARS).collect();
    if chars.next().is_some() {
        format!("{start}…")
    } else {
        start
    }
}

/// The name a person is shown by: the account's display name, else a word for someone who is not known.
fn person(services: &Services, t: T, id: &inklkunn_store::AccountId) -> String {
    match services.accounts.account(id) {
        Ok(Some(account)) => crate::history::account_name(t, &account.display_name),
        _ => t.get(Key::PersonUnknown),
    }
}

// ------------------------------------------------------------------------------------ one change

/// What the visitor may read of the proposal a change's message names, and what this wiki's records tie to it.
struct Reading<'a> {
    services: &'a Services,
    principal: &'a Principal,
    wiki: &'a WikiRecord,
    /// The view's knowledge index, for the way from a source to a claim that cites it; `None` when it cannot be read
    /// now (the sources are then listed without that way).
    index: Option<Arc<KnowledgeIndex>>,
    /// How many source files this request may still read ([`MAX_ATTACHED_PER_REQUEST`] at the start).
    left: Cell<usize>,
    t: T,
}

/// What a change attached, reading at most what is left of the request's share (`left`, which this lowers by what
/// was read) and [`MAX_ATTACHED_PER_CHANGE`]. The page and the API read the same way.
pub(crate) fn attached_of(
    services: &Services,
    wiki: &WikiRecord,
    block: &str,
    left: &mut usize,
) -> Result<Attached, ReadError> {
    let limit = (*left).min(MAX_ATTACHED_PER_CHANGE);
    let found = services.read.attached_sources(wiki, block, limit)?;
    *left = left.saturating_sub(found.sources.len() + found.unreadable);
    Ok(found)
}

/// Do the acceptance records say that this proposal was sealed as this block? A revision of it, whichever. (The API's
/// provenance asks the same, so that a message that names a proposal is never taken for the proof that it was one.)
pub(crate) fn sealed_as(
    services: &Services,
    principal: &Principal,
    wiki: &WikiRecord,
    id: &ProposalId,
    block: &str,
) -> bool {
    let Ok(revisions) = services.proposals.revisions(principal, wiki, id) else {
        return false;
    };
    revisions.iter().any(|revision| {
        services
            .acceptances
            .acceptances_of(id, revision.seq)
            .is_ok_and(|entries| {
                entries.iter().any(|entry| {
                    matches!(
                        entry.result.as_ref().map(|r| &r.outcome),
                        Some(AcceptanceOutcome::Sealed { block_id, .. }) if block_id == block
                    )
                })
            })
    })
}

impl Reading<'_> {
    /// Do the acceptance records say that this proposal was sealed as this block?
    fn sealed_as(&self, id: &ProposalId, block: &str) -> bool {
        sealed_as(self.services, self.principal, self.wiki, id, block)
    }

    /// The review of a proposal: its decisions, then its comments, oldest first, at most [`MAX_REVIEW_ITEMS`] of
    /// them. `None` when the records cannot be read.
    fn review(&self, id: &ProposalId) -> Option<ReviewView> {
        let t = self.t;
        let service = &self.services.proposals;
        let decisions = service.decisions(self.principal, self.wiki, id).ok()?;
        let comments = service.comments(self.principal, self.wiki, id).ok()?;
        // What moderation hides of a comment is asked now; a review whose hidden comments cannot be read is not shown.
        let marks = service.comment_marks(self.principal, self.wiki, id).ok()?;
        // A hidden author of the proposal is named nowhere: not as the one who decided or commented either (RFC 006 D-8).
        let hidden_proposer = match service.hidden_of(self.principal, self.wiki, id).ok()? {
            hidden if hidden.author.is_some() => service
                .get(self.principal, self.wiki, id)
                .ok()?
                .author
                .account()
                .cloned(),
            _ => None,
        };
        let who = |account: &inklkunn_store::AccountId| {
            if hidden_proposer.as_ref() == Some(account) {
                crate::tombstone::author_word(t)
            } else {
                person(self.services, t, account)
            }
        };
        let total = decisions.len() + comments.len();
        let decided = decisions.iter().map(|d| {
            let sentence = t
                .msg(match d.kind {
                    DecisionKind::Approve => Key::DecisionApproved,
                    DecisionKind::RequestChanges => Key::DecisionRequested,
                })
                .with("reviewer", who(&d.reviewer))
                .with("number", d.revision)
                .text();
            let words = shortened(&d.body);
            if words.is_empty() {
                sentence
            } else {
                format!(
                    "{sentence} {}",
                    t.msg(Key::WhyDecisionWords).with("text", words).text()
                )
            }
        });
        let commented = comments.iter().map(|c| {
            let hidden = marks.get(&c.id);
            // A hidden comment's body and a hidden author are not quoted: the tombstone's own word stands in place of each.
            let text = if hidden.is_some_and(|h| h.content().is_some()) {
                t.get(Key::TombstoneCommentHidden)
            } else {
                shortened(&c.body)
            };
            t.msg(Key::WhyComment)
                .with(
                    "author",
                    crate::tombstone::author_of(
                        t,
                        || crate::tombstone::name_of_author(t, &c.author, who),
                        hidden,
                    ),
                )
                .with("number", c.revision)
                .with("text", text)
                .text()
        });
        let items: Vec<String> = decided.chain(commented).take(MAX_REVIEW_ITEMS).collect();
        let more = total.saturating_sub(items.len());
        Some(ReviewView {
            heading: t.get(Key::WhyReviewHeading),
            none: items.is_empty().then(|| t.get(Key::WhyReviewNone)),
            items,
            more: (more > 0).then(|| t.msg(Key::WhyReviewMore).n(more as u64).text()),
        })
    }

    /// The source files the change created, each as its reference **in text** (never a link to the outside: what the
    /// reference says is the author's, and it is escaped, cut and printed as it is), with the way to the line of a
    /// claim's page that cites it. A change that attached none says nothing; one whose files could not all be listed
    /// says how many were not, and one too large to list says that.
    fn attached(&self, view: Option<&str>, block: &str) -> Result<Option<AttachedView>, ReadError> {
        let t = self.t;
        let mut left = self.left.get();
        let found = attached_of(self.services, self.wiki, block, &mut left)?;
        self.left.set(left);
        let slug = self.wiki.slug.as_str();
        let items: Vec<AttachedItem> = found
            .sources
            .iter()
            .map(|source| AttachedItem {
                text: source
                    .reference
                    .as_deref()
                    .map(shortened)
                    .filter(|text| !text.is_empty())
                    .unwrap_or_else(|| t.get(Key::WhyAttachedNoReference)),
                href: self
                    .index
                    .as_deref()
                    .and_then(|index| index.claims_citing(&source.id).next())
                    .map(|cited| {
                        (
                            paths::claim_source(slug, &cited.claim, &source.id, view),
                            t.get(Key::WhyAttachedCited),
                        )
                    }),
            })
            .collect();
        let mut notes = Vec::new();
        // The change that wrote them has its text hidden (RFC 006 D-8; H-4): what they said is not read, and the tombstone says why.
        if let Some(mark) = &found.hidden {
            notes.push(t.get(Key::WhyAttachedHidden));
            notes.extend(crate::tombstone::mark_facts(t, mark));
        }
        if found.too_large {
            notes.push(t.get(Key::WhyAttachedTooLarge));
        }
        if found.unreadable > 0 {
            notes.push(
                t.msg(Key::WhyAttachedUnreadable)
                    .n(found.unreadable as u64)
                    .text(),
            );
        }
        if found.omitted > 0 {
            notes.push(t.msg(Key::WhyAttachedMore).n(found.omitted as u64).text());
        }
        Ok(
            (!items.is_empty() || !notes.is_empty()).then(|| AttachedView {
                heading: t.get(Key::WhyAttachedHeading),
                items,
                notes,
            }),
        )
    }
}

/// A change, once: its people as its message records them (what the history page says, and no more), the proposal
/// it names with the review and the sources given with it where the visitor may read them.
fn change_view(
    reading: &Reading<'_>,
    view: Option<&str>,
    info: &inklkunn_core::read::ChangeInfo,
) -> Result<ChangeView, ReadError> {
    let t = reading.t;
    let slug = reading.wiki.slug.as_str();
    let number = info.number;
    let mut people_lines = people(t, &info.provenance);
    people_lines.extend(flags(t, info));
    // What moderation hides of the change is told in place of it (RFC 006 D-8): *Why is this here?* does not quote it.
    people_lines.extend(crate::tombstone::facts(t, &info.hidden));
    let mut out = ChangeView {
        id: paths::why_change_id(number),
        heading: t.msg(Key::HistoryChangeLabel).with("number", number).text(),
        summary: (!info.summary.is_empty()).then(|| info.summary.clone()),
        people: people_lines,
        open: Link {
            href: change_path(slug, view, &info.block_id),
            label: t.msg(Key::WhyChangeOpen).with("number", number).text(),
        },
        proposal: None,
        note: None,
        review: None,
        sources: None,
        // What the change itself wrote, whether or not a proposal is named: read from the change, not from a record.
        attached: reading.attached(view, &info.block_id)?,
    };
    let Some(raw) = info.proposal.as_deref() else {
        return Ok(out);
    };
    let record: Option<(ProposalId, ProposalRecord)> =
        crate::proposals::parse_id(raw).and_then(|id| {
            let record = reading
                .services
                .proposals
                .get(reading.principal, reading.wiki, &id)
                .ok()?;
            Some((id, record))
        });
    let Some((id, record)) = record else {
        out.note = Some(t.get(Key::WhyProposalUnlisted));
        return Ok(out);
    };
    let summary_hidden = reading
        .services
        .proposals
        .hidden_of(reading.principal, reading.wiki, &id)
        .map_or(true, |hidden| hidden.summary.is_some());
    let label = if summary_hidden {
        t.get(Key::TombstoneSummaryHidden)
    } else if record.summary.is_empty() {
        t.get(Key::ProposalNoSummary)
    } else {
        record.summary.clone()
    };
    // *Made from* is said only of a proposal the acceptance records seal as this change; the message of a change
    // can name any proposal, and then it is the message that is quoted.
    let sealed = reading.sealed_as(&id, &info.block_id);
    out.proposal = Some(
        t.msg(if sealed {
            Key::WhyProposal
        } else {
            Key::WhyProposalNamed
        })
        .link(
            "proposal",
            label,
            crate::proposals::paths::proposal(slug, id.as_str()),
        )
        .html(),
    );
    if !sealed {
        out.note = Some(t.get(Key::WhyProposalUnconfirmed));
        return Ok(out);
    }
    out.review = reading.review(&id);
    // The proposal's own *Sources* field, as the proposer wrote it. A source attached to the claim is not in it (the
    // attach form fills the claim's file instead), so an empty field says nothing here: the change's own list of
    // the source files it created (above) is where those are.
    if !record.sources.is_empty() {
        out.sources = Some(SourcesView {
            heading: t.get(Key::WhySourcesHeading),
            items: record.sources.iter().map(|s| shortened(s)).collect(),
        });
    }
    Ok(out)
}

// ------------------------------------------------------------------------------------ one paragraph

/// The sentences about a paragraph's chain: the changes as links to their place further down (the page's own
/// address `own`, and the fragment: a message's link is a path, never a bare fragment), and how it was followed. What was found is said as found, never as what happened, where only the text carried the chain.
fn facts(t: T, own: &str, page: &WhyPage, chain: &Chain) -> (Vec<Rich>, Option<String>) {
    let changes = &page.changes;
    let by_anchor = chain.basis == Basis::Anchor;
    let reference = |key: Key, step: usize| -> Option<Rich> {
        let info = changes.get(step)?;
        let label = t
            .msg(Key::HistoryChangeLabel)
            .with("number", info.number)
            .text();
        Some(
            t.msg(key)
                .link(
                    "change",
                    label,
                    format!("{own}#{}", paths::why_change_id(info.number)),
                )
                .html(),
        )
    };
    let plain = |key: Key| t.msg(key).html();
    let mut lines = Vec::new();
    match (chain.first_written, chain.last_changed) {
        (Some(first), Some(last)) if first == last => {
            let key = if by_anchor {
                Key::WhyWrittenUnchanged
            } else {
                Key::WhyFoundWrittenUnchanged
            };
            lines.extend(reference(key, first));
        }
        (Some(first), last) => {
            lines.extend(last.and_then(|step| {
                reference(
                    if by_anchor {
                        Key::WhyLastChanged
                    } else {
                        Key::WhyFoundLast
                    },
                    step,
                )
            }));
            lines.extend(reference(
                if by_anchor {
                    Key::WhyFirstWritten
                } else {
                    Key::WhyFoundFirst
                },
                first,
            ));
        }
        (None, Some(last)) => {
            lines.extend(reference(
                if by_anchor {
                    Key::WhyLastChanged
                } else {
                    Key::WhyFoundLast
                },
                last,
            ));
            lines.push(plain(Key::WhyFirstBefore));
        }
        (None, None) => lines.push(plain(Key::WhyUnchangedRead)),
    }
    // How it was followed is said only where something was: with no change read there was nothing to follow.
    let basis = (!changes.is_empty()).then(|| {
        t.get(if by_anchor {
            Key::WhyBasisAnchor
        } else {
            Key::WhyBasisText
        })
    });
    (lines, basis)
}

fn paragraph_views(
    t: T,
    wiki: &WikiRecord,
    view: Option<&str>,
    page: &WhyPage,
    claims: &[ParagraphClaim],
) -> Vec<ParagraphView> {
    let mut used = HashMap::new();
    let own = paths::why(wiki.slug.as_str(), view, &page.title);
    // An `^id` that two paragraphs of the page carry names neither: each is named by its number, so that no two
    // elements of the page have the same id.
    let mut carried: HashMap<&str, usize> = HashMap::new();
    for id in page
        .paragraphs
        .iter()
        .filter_map(|p| p.paragraph.id.as_deref())
    {
        *carried.entry(id).or_default() += 1;
    }
    page.paragraphs
        .iter()
        .map(|p| {
            let paragraph = &p.paragraph;
            let anchor = paragraph
                .id
                .as_deref()
                .filter(|b| carried.get(b).copied() == Some(1));
            let id = paths::why_paragraph_id(paragraph.ordinal, anchor);
            let here: Vec<&ParagraphClaim> = paragraph.id.as_deref().map_or_else(Vec::new, |b| {
                claims.iter().filter(|c| c.block == b).collect()
            });
            let named = beginning(&paragraph.excerpt);
            let phrase = if named.is_empty() {
                t.get(Key::ClaimParagraphEmpty)
            } else {
                t.msg(Key::ClaimParagraphStart).with("text", named).text()
            };
            let claim_links = here
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let name = if here.len() == 1 {
                        t.msg(Key::ClaimLinkName).with("paragraph", &phrase).text()
                    } else {
                        t.msg(Key::ClaimLinkNameNth)
                            .with("n", i + 1)
                            .with("total", here.len())
                            .with("paragraph", &phrase)
                            .text()
                    };
                    ClaimLinkView {
                        href: paths::claim(wiki.slug.as_str(), &c.claim, view),
                        text: t.get(Key::ClaimLink),
                        name: distinct(&mut used, name),
                    }
                })
                .collect();
            let (facts, basis) = facts(t, &own, page, &p.chain);
            ParagraphView {
                href: format!("#{id}"),
                id,
                label: t
                    .msg(Key::WhyParagraphLabel)
                    .with("n", paragraph.ordinal)
                    .text(),
                excerpt: paragraph.excerpt.clone(),
                claims: claim_links,
                facts,
                basis,
            }
        })
        .collect()
}

/// The steps of the changes the paragraphs' chains name, newest first.
fn named_steps(page: &WhyPage) -> BTreeSet<usize> {
    page.paragraphs
        .iter()
        .flat_map(|p| [p.chain.first_written, p.chain.last_changed])
        .flatten()
        .collect()
}

// ------------------------------------------------------------------------------------ the request

fn prepare(
    services: &Services,
    headers: &HeaderMap,
    t: T,
    slug: &str,
    title: &str,
    params: &HashMap<String, String>,
) -> Loaded {
    let Some(wiki) = open(services, headers, slug) else {
        return Loaded::Shown(Shown::NotFound);
    };
    let (view, full) = match params.get("view") {
        None => (None, None),
        Some(name) => match view_ref(name) {
            Some(full) => (Some(name.clone()), Some(full)),
            None => {
                return Loaded::Shown(Shown::NoSuchView {
                    wiki: Box::new(wiki),
                    view: name.clone(),
                });
            }
        },
    };
    let found = match services.read.page_why(&wiki, full.as_deref(), title) {
        Ok(WhyOutcome::Page(page)) => *page,
        Ok(WhyOutcome::Missing { title }) => {
            return Loaded::Shown(Shown::Missing {
                wiki: Box::new(wiki),
                title,
            });
        }
        Ok(WhyOutcome::Ambiguous { candidates }) => {
            let links = WikiLinks::new(t, wiki.slug.as_str(), view.as_deref());
            return Loaded::Shown(Shown::Ambiguous {
                candidates: candidates
                    .iter()
                    .map(|c| (c.title.clone(), links.page_href(&c.title)))
                    .collect(),
                wiki: Box::new(wiki),
                title: title.to_owned(),
            });
        }
        Err(e) => {
            return Loaded::Shown(crate::history::shown_for(
                services,
                Box::new(wiki),
                "the paragraphs of a page",
                e,
            ));
        }
    };

    // The claims said in the page's paragraphs, and the claims that cite a source a change attached, from the
    // knowledge index of the same view; the page is served without the links when it cannot be read.
    let index = match services.read.knowledge_index(&wiki, full.as_deref()) {
        Ok(index) => Some(index),
        Err(e) => {
            Line::warn(event::KNOWLEDGE_CLAIMS_UNREADABLE)
                .wiki(&wiki.id)
                .kind(e.log_kind())
                .emit(&*services.log);
            None
        }
    };
    let claims = match (&index, found.page_id.as_deref()) {
        (Some(index), Some(id)) => offered(index, id),
        _ => Vec::new(),
    };

    let principal = services.identity.principal(headers);
    let reading = Reading {
        services,
        principal: &principal,
        wiki: &wiki,
        index,
        left: Cell::new(MAX_ATTACHED_PER_REQUEST),
        t,
    };
    let changes: Result<Vec<ChangeView>, ReadError> = named_steps(&found)
        .into_iter()
        .filter_map(|step| found.changes.get(step))
        .map(|info| change_view(&reading, view.as_deref(), info))
        .collect();
    let changes = match changes {
        Ok(changes) => changes,
        Err(e) => {
            return Loaded::Shown(crate::history::shown_for(
                services,
                Box::new(wiki),
                "the sources a change attached",
                e,
            ));
        }
    };
    let mut notes = Vec::new();
    match found.reach {
        Reach::Whole => {}
        Reach::Bounded if found.changes.is_empty() => notes.push(t.get(Key::WhyBoundedNone)),
        Reach::Spent if found.changes.is_empty() => notes.push(t.get(Key::WhySpentNone)),
        // The changes listed are the ones that were read: the count is the same one the bounds' note gives.
        Reach::Bounded | Reach::Spent => {
            notes.push(t.msg(Key::WhyBounded).n(found.changes.len() as u64).text());
        }
        Reach::Unfollowed => notes.push(t.get(Key::WhyUnfollowed)),
    }
    if found.left_out > 0 {
        notes.push(
            t.msg(Key::WhyLeftOut)
                .n(found.left_out as u64)
                .with("limit", MAX_WHY_PARAGRAPHS)
                .text(),
        );
    }
    let paragraphs = paragraph_views(t, &wiki, view.as_deref(), &found, &claims);
    Loaded::Page(Box::new(Prepared {
        view,
        title: found.title,
        notes,
        paragraphs,
        changes,
        wiki,
    }))
}

/// `GET /{slug}/-/why/{*title}`.
pub(crate) async fn why_page(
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
    let loaded = blocking(move || prepare(&services, &headers, t, &slug, &title, &params)).await;
    match loaded {
        None => render_failed(&page),
        Some(Loaded::Shown(shown)) => present(&page, shown),
        Some(Loaded::Page(prepared)) => render(&page, *prepared),
    }
}

fn render(page: &Page, prepared: Prepared) -> Response {
    let t = page.t();
    let wiki = &prepared.wiki;
    let view = prepared.view.as_deref();
    let slug = wiki.slug.as_str();
    let shell = Shell::of(wiki);
    let at = paths::why_tail(&prepared.title, view);
    let page = page.wiki_head(wiki, Subject::Surface(&at));
    let no_changes = prepared.changes.is_empty();
    let rendered = WhyTpl {
        page: &page,
        shell: &shell,
        title: t
            .msg(Key::TitleWhy)
            .with("page", &prepared.title)
            .with("wiki", wiki.display_name.as_str())
            .product()
            .text(),
        heading: page.get(Key::WhyHeading),
        view_note: view.map(|v| t.msg(Key::WikiViewInUse).with("view", v).text()),
        intro: t.msg(Key::WhyIntro).with("page", &prepared.title).text(),
        links: vec![
            Link {
                href: WikiLinks::new(t, slug, view).page_href(&prepared.title),
                label: t.msg(Key::WhyBack).with("page", &prepared.title).text(),
            },
            Link {
                href: history_path(slug, view, &prepared.title, None),
                label: t
                    .msg(Key::WhyHistoryLink)
                    .with("page", &prepared.title)
                    .text(),
            },
        ],
        notes: prepared.notes,
        paragraphs_heading: page.get(Key::WhyParagraphsHeading),
        none: prepared
            .paragraphs
            .is_empty()
            .then(|| page.get(Key::WhyNoParagraphs)),
        paragraphs: prepared.paragraphs,
        changes_heading: page.get(Key::WhyChangesHeading),
        changes_none: no_changes.then(|| page.get(Key::WhyChangesNone)),
        changes: prepared.changes,
    }
    .render();
    answer(StatusCode::OK, &page, rendered)
}
