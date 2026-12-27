//! Recent changes across a wiki's views (RFC 003 D-7; requirements RD-7): the sealed history of each open view
//! from `history()`, what each change touched from `change()`, who made it from the CT-03 message, and when
//! this service first saw it.
//!
//! **What prikk does not give, and what is done about it** (said on the pages, not hidden):
//!
//! - *No time.* prikk's log and `show` carry no timestamp. The only time there is, is **when this service first
//!   saw the block** ([`inklkunn_store::DerivedStore::first_seen`]), so that is what a row carries, and the
//!   surfaces call it that. For changes the service makes itself it is the time of the change to within the
//!   read that noticed it; for history that was already there when the service met the wiki it is the time of
//!   that meeting, for every one of them alike.
//! - *No touched pages in the log.* A change's pages come from one `show` per block, which is immutable and so
//!   remembered, and which is asked for only as many blocks as a request needs: the rows to be listed, or, when
//!   the request filters by page or namespace, the blocks of the scan window ([`SCAN_WINDOW`] per view).
//! - *The flags are not in the message.* CT-03 has no trailer for *minor* or *automated* (the message is strict
//!   and says what a person needs to read in the history). The flags are the proposal's: the message names the
//!   proposal (`Proposal:`), and the **accepted revision's** flags are read from the proposal records, in one
//!   step for the whole list ([`ReadService::with_revision_flags`]). A change with no proposal (an import, the
//!   creation of a wiki) has none, and a service with no records to ask lists every change as not flagged. A
//!   filter on a flag that the records cannot answer is refused ([`Cause::Store`]), never answered as if no
//!   change were flagged.
//! - *Machine-assisted content* (RFC 004 D-10, C-13a) is a proposal flagged *automated*: it is labelled in the
//!   list ([`ChangeRow::machine_assisted`]) and the person who accepted it is named as the one who answers for
//!   it; the *automated* filter covers both what the service made itself and what a machine assisted.
//!
//! A change whose message is not the service's canonical text (sealed by someone else, INV-1) is listed, with
//! its first line as the summary and no people: [`ChangeKind::Foreign`].

use std::collections::{HashMap, HashSet};

use inklkunn_markup::path::{PAGES_DIR, path_to_title};
use inklkunn_prikk::{HistoryBlock, Point};
use inklkunn_signer::message::{Actor, Kind, Message};
use inklkunn_store::{AccountId, ProposalId, RevisionFlags, WikiId, WikiRecord};

use super::{Cause, ReadError, ReadService};

/// How many of a view's newest changes a request looks through at most.
pub const SCAN_WINDOW: u64 = 100;

/// The most entries of the remembered per-block page lists before they are dropped and re-asked.
const MAX_REMEMBERED_BLOCKS: usize = 50_000;

/// A three-way filter: everything, only the ones that are, or none of the ones that are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tri {
    /// No filtering.
    #[default]
    Any,
    /// Only the changes that are.
    Only,
    /// Not the changes that are.
    Hide,
}

impl Tri {
    fn admits(self, is: bool) -> bool {
        match self {
            Tri::Any => true,
            Tri::Only => is,
            Tri::Hide => !is,
        }
    }
}

/// What the person who asked wants of the list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangeFilter {
    /// Only this view, by its name (`main` for `heads/main`); every open view when `None`.
    pub view: Option<String>,
    /// Only changes that touched a page whose title is under this hierarchy prefix.
    pub namespace: Option<String>,
    /// Only changes that touched the page this title leads to.
    pub page: Option<String>,
    /// Changes made by the service itself (imports, creating the wiki) or flagged *automated*: machine-assisted.
    pub automated: Tri,
    /// Changes flagged *minor*.
    pub minor: Tri,
}

impl ChangeFilter {
    /// Does the filter narrow the list at all?
    pub fn is_active(&self) -> bool {
        self.view.is_some()
            || self.namespace.is_some()
            || self.page.is_some()
            || self.automated != Tri::Any
            || self.minor != Tri::Any
    }

    fn needs_pages(&self) -> bool {
        self.namespace.is_some() || self.page.is_some()
    }
}

/// Who a message names. Names are the text of a person, kept as written: a surface escapes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Person {
    /// An account, by the display name it had at the time.
    Account {
        /// The account's stable id: who it is. Two accounts may have one name, and no surface shows the id.
        id: AccountId,
        /// The name.
        name: String,
    },
    /// An anonymous proposer, by temporary pseudonym.
    Anonymous(String),
    /// The service itself, by its label.
    Service(String),
    /// Hidden by moderation (RFC 006 D-8), or removed for good (RFC 013): the person is named nowhere.
    Hidden,
    /// A deleted account (RFC 013 D-9), by the id the history keeps.
    Former {
        /// The account's stable id.
        id: AccountId,
        /// The tag of its deletion's mark (RM-N5): what a surface says, never made again from the id.
        tag: String,
    },
}

impl Person {
    /// The person an actor of a message is, a deleted account by the tag `tag` gives for it.
    pub(crate) fn of(actor: &Actor, tag: &dyn Fn(&AccountId) -> String) -> Self {
        match actor {
            Actor::Account { id, name } => Person::Account {
                id: id.clone(),
                name: name.to_string(),
            },
            Actor::Anonymous(p) => Person::Anonymous(p.as_str().to_owned()),
            Actor::System(l) => Person::Service(l.as_str().to_owned()),
            Actor::Removed => Person::Hidden,
            Actor::Deleted(id) => Person::Former {
                id: id.clone(),
                tag: tag(id),
            },
        }
    }

    /// Is `other` the same person? **By account id, never by name** (RM-T0 (f)): two accounts may share a display name.
    #[must_use]
    pub fn is_same_person(&self, other: &Person) -> bool {
        match (self, other) {
            (
                Person::Account { id, .. } | Person::Former { id, .. },
                Person::Account { id: other, .. } | Person::Former { id: other, .. },
            ) => id == other,
            _ => self == other,
        }
    }
}

/// What kind of change the message says it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    /// An accepted proposal.
    Proposal,
    /// An accepted rollback.
    Rollback,
    /// An import made by the service.
    Import,
    /// Another change the service made itself.
    System,
    /// Sealed by someone else: the message is not the service's.
    Foreign,
}

impl ChangeKind {
    /// Did the service make this change itself, with nobody proposing it?
    pub const fn is_automated(self) -> bool {
        matches!(self, ChangeKind::Import | ChangeKind::System)
    }
}

/// A page a change touched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedPage {
    /// Its repository path.
    pub path: String,
    /// Its title: the tip's, if the page is still there, else the one its path spells.
    pub title: String,
    /// Is it still there at the view's tip (a link to it leads somewhere)?
    pub exists: bool,
}

/// One change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeRow {
    /// The block that sealed it.
    pub block_id: String,
    /// The view it was listed from, by full name (`heads/main`).
    pub view: String,
    /// The block before it in that view, if the window shows one (a diff needs both).
    pub parent_block: Option<String>,
    /// The monotonic sequence within the view.
    pub update_seq: u64,
    /// The first line of the message: plain text.
    pub summary: String,
    /// What the message says it is.
    pub kind: ChangeKind,
    /// Who proposed it, if the message says.
    pub proposed_by: Option<Person>,
    /// Who accepted it, if the message says.
    pub accepted_by: Option<Person>,
    /// Is it an undo?
    pub rollback: bool,
    /// The accepted proposal was flagged *minor*.
    pub minor: bool,
    /// The accepted proposal was flagged *automated*: machine-assisted content. The person who accepted it
    /// ([`ChangeRow::accepted_by`]) answers for it.
    pub machine_assisted: bool,
    /// When this service first saw the block, in Unix seconds.
    pub first_seen: i64,
    /// What it touched; `None` when `show` could not be asked just now.
    pub pages: Option<Vec<ChangedPage>>,
    /// A removal left it with nothing to do (RFC 013 D-4; RM-F3): it keeps its place, and no page's history has it. Read from
    /// the store's record of the removal, not from what the change did.
    pub no_effect: bool,
    /// What moderation hides of this change now (RFC 006 D-8): its summary is already empty and its people are
    /// [`Person::Hidden`] where they are hidden.
    pub hidden: crate::tombstone::Hidden,
    /// What the import of a bundle says of it, when it was one (RFC 007 D-3), with what moderation hides taken out.
    pub imported: Option<super::history::Imported>,
}

impl ChangeRow {
    /// Did the service make this change itself?
    pub fn by_service(&self) -> bool {
        self.kind.is_automated()
    }

    /// Is this change automated: made by the service itself, or machine-assisted? What the *automated* filter
    /// asks.
    pub fn automated(&self) -> bool {
        self.by_service() || self.machine_assisted
    }
}

/// The changes a request listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeList {
    /// The rows, newest first (by when they were first seen, then by sequence within a view).
    pub rows: Vec<ChangeRow>,
    /// The wiki's open views by name (`main`), the default first: what the view filter can name.
    pub views: Vec<String>,
    /// More changes lie beyond the [`SCAN_WINDOW`] looked through (or beyond the limit): the list is the
    /// newest part of the history, not all of it.
    pub more: bool,
    /// Some changes are listed without their pages because `show` could not be asked.
    pub pages_missing: bool,
}

/// The message of a block as a row's head: kind, summary and people.
struct Described {
    /// What the message says of the bundle it was imported from, when it was.
    imported: Option<super::history::Imported>,
    /// The proposal the message names (a proposal or a rollback).
    proposal: Option<ProposalId>,
    kind: ChangeKind,
    summary: String,
    proposed_by: Option<Person>,
    accepted_by: Option<Person>,
}

/// The longest summary taken from a message that is not the service's.
const FOREIGN_SUMMARY_CHARS: usize = 120;

fn describe(block: &HistoryBlock, tag: &dyn Fn(&AccountId) -> String) -> Described {
    for patch in &block.patch_messages {
        if let Ok(message) = Message::parse(&patch.message) {
            return Described {
                imported: super::history::imported_of(&message),
                proposal: message.proposal_id().cloned(),
                kind: match message.kind() {
                    Kind::Proposal => ChangeKind::Proposal,
                    Kind::Rollback => ChangeKind::Rollback,
                    Kind::Import => ChangeKind::Import,
                    Kind::System => ChangeKind::System,
                },
                summary: message.summary().as_str().to_owned(),
                proposed_by: Some(Person::of(message.proposed_by(), tag)),
                accepted_by: Some(Person::of(message.accepted_by(), tag)),
            };
        }
    }
    let first_line = block
        .patch_messages
        .iter()
        .flat_map(|p| p.message.lines())
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let mut summary: String = first_line
        .chars()
        .filter(|c| !inklkunn_store::record::is_line_or_control(*c))
        .take(FOREIGN_SUMMARY_CHARS)
        .collect();
    if first_line.chars().count() > FOREIGN_SUMMARY_CHARS {
        summary.push('…');
    }
    Described {
        imported: None,
        proposal: None,
        kind: ChangeKind::Foreign,
        summary,
        proposed_by: None,
        accepted_by: None,
    }
}

/// A repository path that is a page.
fn is_page_path(path: &str) -> bool {
    path.strip_prefix(PAGES_DIR)
        .is_some_and(|rest| rest.starts_with('/'))
        && path.ends_with(inklkunn_markup::path::EXTENSION)
}

/// Is `title` in the hierarchy `namespace` (`Guides` holds `Guides/Setup`)? Compared as the page links are.
fn in_namespace(title: &str, namespace: &str) -> bool {
    let prefix = inklkunn_markup::normalize(namespace);
    let prefix = prefix.trim_end_matches('/');
    if prefix.is_empty() {
        return true;
    }
    let normalized = inklkunn_markup::normalize(title);
    normalized
        .strip_prefix(prefix)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// The views' names sorted, the default view first.
fn default_first(wiki: &WikiRecord, mut names: Vec<String>) -> Vec<String> {
    names.sort();
    if let Some(at) = names.iter().position(|n| *n == wiki.default_view) {
        let default = names.remove(at);
        names.insert(0, default);
    }
    names
}

impl ReadService {
    /// The flags of the accepted revisions of these proposals, in one step. Without records to ask, none.
    /// When the records fail, the answer is none and the failure is counted, unless the caller's filter is
    /// *on* the flags (`needed`): then the list cannot be trusted and is refused.
    fn flags_of(
        &self,
        proposals: impl Iterator<Item = ProposalId>,
        needed: bool,
    ) -> Result<HashMap<ProposalId, RevisionFlags>, ReadError> {
        let Some(records) = &self.flags else {
            return Ok(HashMap::new());
        };
        let mut ids: Vec<ProposalId> = proposals.collect();
        ids.sort();
        ids.dedup();
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        match records.revision_flags(&ids) {
            Ok(found) => Ok(found.into_iter().collect()),
            Err(e) => {
                self.store_failures
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if needed {
                    Err(ReadError::CouldNotBeReadNow(Cause::Store(e)))
                } else {
                    Ok(HashMap::new())
                }
            }
        }
    }

    /// The wiki's open views by full name (`heads/main`), the default view first. **Always asks prikk** (never the held answer) and
    /// then holds what it was told, so that a [`ReadService::tip`] asked right after is of the state just read: the tip check relies
    /// on it (correction L-10), and a test holds it.
    pub fn open_views(&self, wiki: &WikiRecord) -> Result<Vec<String>, ReadError> {
        let repo = self.layout.repo_dir(&wiki.id);
        let views = self
            .storage
            .views(&repo)
            .map_err(|e| self.storage_error(wiki, e))?;
        self.tips.hold(&wiki.id, &repo, &views);
        Ok(default_first(
            wiki,
            views
                .views
                .iter()
                .filter(|v| !v.closed)
                .map(|v| v.name.clone())
                .collect(),
        ))
    }

    /// [`ReadService::open_views`] **from the list the tip holds** ([`ReadConfig::tip_ttl`](super::ReadConfig::tip_ttl)) when there is
    /// a fresh one, and a call to prikk only when there is not (correction L-1): what a request that may look through every view of the
    /// wiki asks, so that it is not a `branch list` of its own.
    pub(super) fn open_views_held(&self, wiki: &WikiRecord) -> Result<Vec<String>, ReadError> {
        match self
            .tips
            .fresh_names(&wiki.id)
            .filter(|_| !self.is_paused(&wiki.id))
        {
            Some(names) => Ok(default_first(wiki, names)),
            None => self.open_views(wiki),
        }
    }

    /// The paths a block touched, from `show`, remembered (a block never changes).
    fn pages_of_block(
        &self,
        wiki: &WikiId,
        repo: &std::path::Path,
        block: &str,
    ) -> Option<Vec<String>> {
        if self.is_paused(wiki) {
            return None;
        }
        let key = (wiki.clone(), block.to_owned());
        if let Some(known) = self
            .block_pages
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&key)
        {
            return Some(known.clone());
        }
        let change = self.storage.change(repo, block).ok()?;
        let mut paths: Vec<String> = Vec::new();
        for patch in &change.patches {
            for op in &patch.operations {
                for p in op.paths.iter().filter_map(|r| r.path.as_deref()) {
                    if is_page_path(p) && !paths.iter().any(|q| q == p) {
                        paths.push(p.to_owned());
                    }
                }
            }
        }
        let mut held = self
            .block_pages
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if held.len() >= MAX_REMEMBERED_BLOCKS {
            held.clear();
        }
        held.insert(key, paths.clone());
        Some(paths)
    }

    /// The changes of the wiki's open views that pass `filter`, newest first, at most `limit` of them.
    ///
    /// Looks through the newest [`SCAN_WINDOW`] changes of each view: `more` says there is history beyond it.
    pub fn changes(
        &self,
        wiki: &WikiRecord,
        filter: &ChangeFilter,
        limit: usize,
    ) -> Result<ChangeList, ReadError> {
        let repo = self.layout.repo_dir(&wiki.id);
        let all_views = self.open_views(wiki)?;
        let views: Vec<&String> = match &filter.view {
            Some(name) => all_views
                .iter()
                .filter(|v| v.strip_prefix("heads/") == Some(name.as_str()) || *v == name)
                .collect(),
            None => all_views.iter().collect(),
        };
        // The newest blocks of each view, a block listed once (a view branched from another shares its past).
        struct Candidate {
            view: String,
            rank: usize,
            block: HistoryBlock,
            parent: Option<String>,
        }
        let mut candidates: Vec<Candidate> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut more = false;
        for (rank, view) in views.iter().enumerate() {
            let history = self
                .storage
                .history(&repo, &Point::View((*view).clone()), Some(SCAN_WINDOW + 1))
                .map_err(|e| self.storage_error(wiki, e))?;
            let mut blocks = history.blocks;
            if u64::try_from(blocks.len()).unwrap_or(u64::MAX) > SCAN_WINDOW {
                more = true;
                blocks.truncate(usize::try_from(SCAN_WINDOW).unwrap_or(usize::MAX));
            }
            let parents: Vec<Option<String>> = blocks
                .iter()
                .skip(1)
                .map(|b| Some(b.block_id.clone()))
                .chain(std::iter::once(None))
                .collect();
            for (block, parent) in blocks.into_iter().zip(parents) {
                if seen.insert(block.block_id.clone()) {
                    candidates.push(Candidate {
                        view: (*view).clone(),
                        rank,
                        block,
                        parent,
                    });
                }
            }
        }
        // When this service first saw each (one transaction); a store that cannot answer leaves them unseen,
        // and the rows say 0 rather than a time that was made up.
        let ids: Vec<String> = candidates
            .iter()
            .map(|c| c.block.block_id.clone())
            .collect();
        let seen_at = self
            .derived
            .first_seen(&wiki.id, &ids, inklkunn_store::record::now_secs())
            .unwrap_or_else(|_| {
                self.store_failures
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                vec![0; ids.len()]
            });
        let mut ordered: Vec<(i64, Candidate)> = seen_at.into_iter().zip(candidates).collect();
        ordered.sort_by(|a, b| {
            (
                std::cmp::Reverse(a.0),
                a.1.rank,
                std::cmp::Reverse(a.1.block.update_seq),
            )
                .cmp(&(
                    std::cmp::Reverse(b.0),
                    b.1.rank,
                    std::cmp::Reverse(b.1.block.update_seq),
                ))
        });

        // The page the `page` filter names, as a path.
        let page_path = match filter.page.as_deref() {
            Some(title) => match self.lookup(wiki, None, title) {
                Ok(super::index::Lookup::Found(f)) => Some(Some(f.entry.path)),
                Ok(_) => Some(None),
                Err(_) => Some(None),
            },
            None => None,
        };
        // Titles of the pages, from the tip's index where it can be read.
        let mut indexes: Vec<(String, Option<std::sync::Arc<super::index::TitleIndex>>)> =
            Vec::new();

        // A deleted account's tag that cannot be read fails the read (RM-O6).
        let failure = std::cell::RefCell::new(None);
        let tag = |id: &AccountId| self.former_tag_noting(id, &failure);
        let flags = self.flags_of(
            ordered
                .iter()
                .filter_map(|(_, c)| describe(&c.block, &tag).proposal),
            filter.automated != Tri::Any || filter.minor != Tri::Any,
        )?;

        let mut rows = Vec::new();
        let mut pages_missing = false;
        let mut cut = false;
        for (first_seen, c) in ordered {
            let head = describe(&c.block, &tag);
            if let Some(e) = failure.take() {
                return Err(e);
            }
            let rollback = c.block.rollback_block || head.kind == ChangeKind::Rollback;
            let flagged = head
                .proposal
                .as_ref()
                .and_then(|p| flags.get(p))
                .copied()
                .unwrap_or_default();
            if !filter
                .automated
                .admits(head.kind.is_automated() || flagged.automated)
                || !filter.minor.admits(flagged.minor)
            {
                continue;
            }
            let wants_pages = filter.needs_pages() || rows.len() < limit;
            let touched = if wants_pages {
                self.pages_of_block(&wiki.id, &repo, &c.block.block_id)
            } else {
                None
            };
            if filter.needs_pages() && touched.is_none() {
                pages_missing = true;
                continue;
            }
            let titled = touched.map(|paths| {
                let index = match indexes.iter().find(|(v, _)| *v == c.view) {
                    Some((_, ix)) => ix.clone(),
                    None => {
                        let ix = self.title_index(wiki, Some(&c.view)).ok();
                        indexes.push((c.view.clone(), ix.clone()));
                        ix
                    }
                };
                paths
                    .into_iter()
                    .map(|path| {
                        let entry = index.as_ref().and_then(|ix| ix.entry(&path));
                        ChangedPage {
                            title: entry
                                .map(|e| e.title.clone())
                                .or_else(|| path_to_title(&path))
                                .unwrap_or_else(|| path.clone()),
                            exists: entry.is_some(),
                            path,
                        }
                    })
                    .collect::<Vec<_>>()
            });
            if let Some(pages) = &titled {
                if let Some(Some(wanted)) = &page_path {
                    if !pages.iter().any(|p| p.path == *wanted) {
                        continue;
                    }
                } else if let Some(None) = &page_path {
                    continue;
                }
                if let Some(ns) = &filter.namespace
                    && !pages.iter().any(|p| in_namespace(&p.title, ns))
                {
                    continue;
                }
            }
            if titled.is_none() && wants_pages {
                pages_missing = true;
            }
            if rows.len() >= limit {
                cut = true;
                break;
            }
            // What moderation hides of the change is asked now, at every request: the list is not held.
            let hidden = self.hidden_block(
                &wiki.id,
                &c.block.block_id,
                head.proposal.as_ref().map(ProposalId::as_str),
            )?;
            let hidden = self.with_quoted_summary(wiki, &head.summary, hidden)?;
            let (mut summary, mut proposed_by, mut accepted_by) =
                (head.summary, head.proposed_by, head.accepted_by);
            if hidden.summary().is_some() {
                summary.clear();
            }
            if hidden.author().is_some() {
                if accepted_by
                    .as_ref()
                    .zip(proposed_by.as_ref())
                    .is_some_and(|(a, p)| a.is_same_person(p))
                {
                    accepted_by = Some(Person::Hidden);
                }
                proposed_by = Some(Person::Hidden);
            }
            let imported = head.imported.map(|i| i.without(&hidden));
            rows.push(ChangeRow {
                block_id: c.block.block_id.clone(),
                view: c.view,
                parent_block: c.parent,
                update_seq: c.block.update_seq,
                summary,
                kind: head.kind,
                proposed_by,
                accepted_by,
                hidden,
                rollback,
                minor: flagged.minor,
                machine_assisted: flagged.automated,
                first_seen,
                pages: titled,
                no_effect: false,
                imported,
            });
        }
        // The rows that a removal left with nothing to do, asked of the store once for all of them.
        if let Some(removals) = &self.removals {
            let ids: Vec<String> = rows.iter().map(|r| r.block_id.clone()).collect();
            let none = removals.no_effect_since(&wiki.id, &ids).map_err(|e| {
                self.store_failures
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                ReadError::CouldNotBeReadNow(Cause::Store(e))
            })?;
            for row in &mut rows {
                row.no_effect = none.contains_key(&row.block_id);
            }
        }
        Ok(ChangeList {
            rows,
            views: all_views
                .iter()
                .map(|v| v.strip_prefix("heads/").unwrap_or(v).to_owned())
                .collect(),
            more: more || cut,
            pages_missing,
        })
    }
}

/// A page, and when it was last touched in the changes looked through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StalePage {
    /// The page.
    pub entry: inklkunn_store::IndexEntry,
    /// When this service first saw the newest change that touched it; `None` when none of the changes looked
    /// through touched it.
    pub last_touched: Option<i64>,
}

/// The pages of the default view ordered by how long ago they were last touched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaleList {
    /// Pages untouched in the changes looked through first (by title), then the oldest touch first.
    pub pages: Vec<StalePage>,
    /// How many changes were looked through.
    pub looked_through: usize,
    /// The whole history was looked through: a page with no touch has none at all, rather than none lately.
    pub complete: bool,
}

impl ReadService {
    /// The pages that have gone longest without a change, from the newest [`SCAN_WINDOW`] changes of the
    /// default view. prikk's log does not say which pages a change touched, so a page's last change is known
    /// only inside the window; the list says how far it looked ([`StaleList::complete`]).
    pub fn stale_pages(&self, wiki: &WikiRecord) -> Result<StaleList, ReadError> {
        self.stale_pages_in(wiki, None)
    }

    /// [`stale_pages`](Self::stale_pages) for another view (`None` is the default view): the changes of that
    /// view, the pages of its tip.
    pub fn stale_pages_in(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
    ) -> Result<StaleList, ReadError> {
        let window = usize::try_from(SCAN_WINDOW).unwrap_or(usize::MAX);
        let filter = ChangeFilter {
            view: Some(view.unwrap_or(&wiki.default_view).to_owned()),
            ..ChangeFilter::default()
        };
        let list = self.changes(wiki, &filter, window)?;
        let mut touched: std::collections::HashMap<&str, i64> = std::collections::HashMap::new();
        for row in &list.rows {
            for page in row.pages.iter().flatten() {
                touched.entry(page.path.as_str()).or_insert(row.first_seen);
            }
        }
        let index = self.title_index(wiki, view)?;
        let mut pages: Vec<StalePage> = index
            .entries()
            .iter()
            .filter(|e| e.kind == "page" && e.problem.is_none())
            .map(|e| StalePage {
                last_touched: touched.get(e.path.as_str()).copied(),
                entry: e.clone(),
            })
            .collect();
        pages.sort_by(|a, b| {
            (a.last_touched, &a.entry.title, &a.entry.path).cmp(&(
                b.last_touched,
                &b.entry.title,
                &b.entry.path,
            ))
        });
        Ok(StaleList {
            pages,
            looked_through: list.rows.len(),
            complete: !list.more,
        })
    }
}

#[cfg(test)]
mod tests;
