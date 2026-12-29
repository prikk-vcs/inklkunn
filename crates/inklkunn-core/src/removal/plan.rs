//! **The plan** (RFC 013 D-3): everything is read, nothing is written, nothing is applied. What it says is ids, counts, categories,
//! dates and line numbers; what it cannot say, it refuses.
//!
//! The order of the work is the order of the report: the acts named, the wiki's own refusals, the history read whole, the removed
//! text, **every revision of every path in every view** (earlier and later, the tip, moves followed because every write and
//! every rename destination is a revision) measured against it, the store's free-text cells measured the same way, and the
//! rebuild's shape.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use inklkunn_prikk::{Point, Storage};
use inklkunn_store::{
    GovernanceStore, HiddenItemKind, ProposalId, ProposalState, ProposalStore, RemovalStore,
    StoreError, TombstoneEvent, WikiRecord,
};

use super::acts::{AppealStanding, HideAct, appeal_standing, hide_acts};
use super::history::{Unreadable, Whole, read_whole};
use super::measure::{Probe, Removed, RemovedLines, digest_of, fold_name, has_folded};
use super::rebuilt::{Digests, NO_EFFECT_PATH, Removal, order, rebuilt};
use super::selection::{Selection, carries_imported_name, names_account, names_of_account};
use super::types::{
    ActPlan, AuthorLink, CellHit, Holder, Inner, Partial, PeoplePlan, Place, Plan, RebuildPlan,
    Refusal, StringHit, StringPlace, ViewPlan,
};
use crate::message::{Actor, Message};
use crate::reconcile::RecordedActs;

/// The largest file the plan reads. A larger one is a revision that could not be checked, and refuses.
pub const MAX_FILE: u64 = 256 << 20;

/// The repository formats `prikk init --repository-format` takes from 0.62.0 on: **the one place they are named** (P69-3). Measured on
/// 0.62.0 to 0.69.0: 8, 9 and 10; below 8 only a prikk before 0.57.0 makes one, and 11 (prikk 0.69.0's) is refused by `init` and
/// comes only from `format upgrade --to 11`. A removal builds the new repository in the old one's format, so a wiki outside this
/// range cannot be removed from.
pub const MADE_FORMATS: std::ops::RangeInclusive<u64> = 8..=10;

/// What the plan reads from.
pub struct PlanInputs<'a> {
    /// The rebuild act of this very run, when the plan is read again by it (its own unfinished act does not refuse it).
    pub own_act: Option<&'a str>,
    /// The wiki.
    pub wiki: &'a WikiRecord,
    /// Its repository.
    pub repo: &'a Path,
    /// prikk.
    pub storage: &'a dyn Storage,
    /// The moderation records and the appeals.
    pub gov: &'a dyn GovernanceStore,
    /// The proposals.
    pub proposals: &'a dyn ProposalStore,
    /// The removals and the store's free text.
    pub removals: &'a dyn RemovalStore,
    /// The blocks this service's records say it sealed ([`sealed_blocks`]).
    pub sealed: &'a BTreeSet<String>,
    /// The wiki is flagged for recovery.
    pub flagged: bool,
    /// A key retirement of the wiki is unfinished.
    pub unfinished_retirement: bool,
    /// The running prikk's version, as text.
    pub prikk: String,
    /// The repository's format, as its marker says.
    pub repository_format: Option<u64>,
    /// The format the running prikk would make a new repository in, when it makes one only (before 0.62.0); `None` where it makes
    /// the one it is asked for.
    pub made_format: Option<u64>,
}

/// Why a plan could not be made at all (as against refusing).
#[derive(Debug)]
pub enum PlanError {
    /// The store.
    Store(StoreError),
    /// The records of what was sealed.
    Records(String),
}

impl std::fmt::Display for PlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlanError::Store(e) => write!(f, "the store could not be read ({e})"),
            PlanError::Records(e) => {
                write!(f, "the records of what was sealed could not be read ({e})")
            }
        }
    }
}

impl std::error::Error for PlanError {}

impl From<StoreError> for PlanError {
    fn from(e: StoreError) -> Self {
        PlanError::Store(e)
    }
}

/// The blocks the records of the service say it sealed: every accepted change and every system act's.
pub fn sealed_blocks(
    records: &dyn RecordedActs,
    wiki: &inklkunn_store::WikiId,
) -> Result<BTreeSet<String>, PlanError> {
    let mut out: BTreeSet<String> = records
        .accepted(wiki)
        .map_err(|e| PlanError::Records(e.0))?
        .into_iter()
        .map(|r| r.block_id)
        .collect();
    out.extend(
        records
            .system_acts(wiki)
            .map_err(|e| PlanError::Records(e.0))?
            .into_iter()
            .filter_map(|r| r.block_id),
    );
    Ok(out)
}

/// What reading a file gave.
enum File {
    Bytes(Vec<u8>),
    Missing,
    Unchecked,
}

/// A removed text, with where it is of.
struct RemovedText {
    of: Place,
    what: Removed,
}

/// The plan's working state.
struct Planner<'a> {
    inputs: &'a PlanInputs<'a>,
    refusals: Vec<Refusal>,
    partial: Vec<Partial>,
    strings: Vec<StringHit>,
    cells: BTreeMap<(&'static str, &'static str, Vec<String>), CellHit>,
    people: PeoplePlan,
}

impl Planner<'_> {
    fn file(&self, block: &str, path: &str) -> File {
        match self.inputs.storage.read(
            self.inputs.repo,
            &Point::Block(block.to_owned()),
            path,
            MAX_FILE,
        ) {
            Ok(bytes) => File::Bytes(bytes),
            Err(e) if crate::read::is_no_such_path(&e, path) => File::Missing,
            Err(_) => File::Unchecked,
        }
    }
}

/// A change as the plan names it.
/// What a removal does with the author link of a proposal (RFC 13 D-1; RM-M12): kept while it is open, cleared once it is closed, and
/// nothing where it is clear already. A proposal the store does not have is `missing` (a refusal) when the act named it, and no
/// question when it was found through a change.
fn link_of_proposal(
    inputs: &PlanInputs<'_>,
    id: &ProposalId,
    missing: Option<Refusal>,
    refusals: &mut Vec<Refusal>,
) -> Result<AuthorLink, PlanError> {
    Ok(match inputs.proposals.proposal(id, None)? {
        Some(record) if record.author.account().is_none() => AuthorLink::AlreadyClear,
        Some(record) if record.state.is_open() => AuthorLink::KeptOpen,
        Some(_) => AuthorLink::Cleared,
        None => {
            refusals.extend(missing);
            AuthorLink::NotInQuestion
        }
    })
}

fn place_of(whole: &Whole, block: &str) -> Place {
    let (view, number) = whole
        .blocks
        .get(block)
        .and_then(|b| b.numbers.iter().next())
        .map_or((String::new(), 0), |(v, n)| (v.clone(), *n));
    Place {
        block: block.to_owned(),
        view,
        number,
    }
}

/// The text of bytes, when they are text.
fn text_of(bytes: &[u8]) -> Option<&str> {
    std::str::from_utf8(bytes)
        .ok()
        .filter(|t| !t.contains('\0'))
}

/// What each page is at each view's tip: `(block, path)` → the views, from the operations alone, over the history the tip stands
/// on (a view's own log starts at the block it was made at, so the blocks it inherited are read through their parents).
fn tips(whole: &Whole) -> HashMap<(String, String), Vec<String>> {
    let mut out: HashMap<(String, String), Vec<String>> = HashMap::new();
    for view in &whole.views {
        let Some(tip) = view.blocks.last() else {
            continue;
        };
        let mut last: HashMap<&str, &str> = HashMap::new();
        for id in whole.ancestry(tip) {
            let Some(block) = whole.blocks.get(id) else {
                continue;
            };
            for op in &block.ops {
                match op {
                    super::history::Op::Write(p) => {
                        last.insert(p, id);
                    }
                    super::history::Op::Delete(p) => {
                        last.remove(p.as_str());
                    }
                    super::history::Op::Rename { from, to } => {
                        last.remove(from.as_str());
                        last.insert(to, id);
                    }
                    super::history::Op::Other(_) => {}
                }
            }
        }
        for (path, id) in last {
            out.entry(((*id).to_owned(), path.to_owned()))
                .or_default()
                .push(view.name.clone());
        }
    }
    out
}

/// The names a removed author takes out of a change, folded: who proposed it, **the acceptor only where it is the same account**
/// (another account's acceptance stays in the message, and its name is not what is removed: RM-H2), and for an import, the
/// source's author.
fn names_of(message: &crate::message::Message) -> Vec<String> {
    let mut out = Vec::new();
    if let Actor::Account { id, name } = message.proposed_by() {
        out.push(fold_name(name.as_str()));
        if let Actor::Account { id: other, name } = message.accepted_by()
            && other == id
        {
            out.push(fold_name(name.as_str()));
        }
    }
    if let Some(name) = message
        .source()
        .and_then(|s| s.author())
        .and_then(|a| a.name())
    {
        out.push(fold_name(name));
    }
    out.retain(|n| !n.is_empty());
    out.sort();
    out.dedup();
    out
}

/// Make the plan of removing the acts `named`.
pub fn plan(inputs: &PlanInputs<'_>, named: &[String]) -> Result<Plan, PlanError> {
    plan_selection(inputs, &Selection::acts(named))
}

/// Make the plan of removing what `selection` names: hide acts, a deleted account's name, an imported author's name.
#[allow(clippy::too_many_lines)]
pub fn plan_selection(inputs: &PlanInputs<'_>, selection: &Selection) -> Result<Plan, PlanError> {
    let named = &selection.acts;
    let wiki = &inputs.wiki.id;
    let mut p = Planner {
        inputs,
        refusals: Vec::new(),
        partial: Vec::new(),
        strings: Vec::new(),
        cells: BTreeMap::new(),
        people: PeoplePlan::default(),
    };
    let mut facts: Vec<String> = vec![
        format!("wiki {wiki}"),
        format!(
            "prikk {} format {:?}",
            inputs.prikk, inputs.repository_format
        ),
    ];

    // 1. The acts.
    let all = hide_acts(inputs.gov, wiki)?;
    let mut acts: Vec<&HideAct> = Vec::new();
    for id in named {
        match all.iter().find(|a| a.id.as_str() == id) {
            None => p.refusals.push(Refusal::NoSuchAct(id.clone())),
            Some(a) if !a.is_in_force() => p.refusals.push(Refusal::NotInForce(id.clone())),
            Some(a) => {
                if acts.iter().any(|x| x.id == a.id) {
                    continue;
                }
                match appeal_standing(inputs.gov, wiki, a)? {
                    AppealStanding::Open => p.refusals.push(Refusal::OpenAppeal(id.clone())),
                    standing => {
                        facts.push(format!(
                            "act {} events {} appeal {}",
                            a.id,
                            a.in_force()
                                .map(|e| e.id.as_str())
                                .collect::<Vec<_>>()
                                .join(","),
                            standing.word()
                        ));
                        acts.push(a);
                    }
                }
            }
        }
    }
    let mut act_plans = Vec::new();
    for a in &acts {
        if let Some(first) = a.in_force().next() {
            // The link from a store item to its author's account goes where the act hid the author; a proposal still open keeps it, and a
            // link an earlier removal cleared is not cleared again (RM-M12). **A change of the history** whose author was hidden is a
            // proposal's change when the store's records say one proposal's acceptance made it: that proposal's page names the proposer
            // as the change did, so its link goes with the change's (RM-M1).
            let mut via_proposal = None;
            let author_link = if !a.parts().author {
                AuthorLink::NotInQuestion
            } else if first.item.kind == HiddenItemKind::PageRevision {
                match proposal_of_change(inputs, wiki, &first.item.id)? {
                    None => AuthorLink::NotInQuestion,
                    Some(id) => {
                        let link = link_of_proposal(inputs, &id, None, &mut p.refusals)?;
                        if link == AuthorLink::Cleared {
                            via_proposal = Some(id.as_str().to_owned());
                        }
                        link
                    }
                }
            } else if first.item.kind == HiddenItemKind::ProposalRevision {
                match ProposalId::parse(&first.item.id) {
                    Some(id) => {
                        let missing = Refusal::ItemNotFound {
                            act: a.id.as_str().to_owned(),
                            kind: first.item.kind,
                            item: first.item.id.clone(),
                        };
                        link_of_proposal(inputs, &id, Some(missing), &mut p.refusals)?
                    }
                    None => AuthorLink::NotInQuestion,
                }
            } else {
                let table = if first.item.kind == HiddenItemKind::ProposalComment {
                    "proposal_comments"
                } else {
                    "claim_comments"
                };
                match inputs
                    .removals
                    .author_cleared(wiki, table, &first.item.id)?
                {
                    Some(true) => AuthorLink::AlreadyClear,
                    Some(false) => AuthorLink::Cleared,
                    // **A comment the wiki does not have is refused at the plan** (RM-N14), as a proposal is: the run would reach phase 3 and
                    // be refused there, after the rebuild.
                    None => {
                        p.refusals.push(Refusal::ItemNotFound {
                            act: a.id.as_str().to_owned(),
                            kind: first.item.kind,
                            item: first.item.id.clone(),
                        });
                        AuthorLink::NotInQuestion
                    }
                }
            };
            facts.push(format!("author link {} {author_link:?}", a.id));
            act_plans.push(ActPlan {
                act: a.id.as_str().to_owned(),
                kind: first.item.kind,
                item: first.item.id.clone(),
                parts: a.parts(),
                author_link,
                via_proposal,
                accepted_as: Vec::new(),
                category: first
                    .category
                    .unwrap_or(inklkunn_store::ReasonCategory::Other),
                at: a.at(),
                hides: a.in_force().count(),
            });
        }
    }

    // 2. The wiki's own refusals.
    if inputs.flagged {
        p.refusals.push(Refusal::Flagged);
    }
    if inputs.unfinished_retirement {
        p.refusals.push(Refusal::UnfinishedRetirement);
    }
    for entry in inputs.removals.rebuild_acts_of(wiki)? {
        if entry.end.is_none() && inputs.own_act != Some(entry.act.id.as_str()) {
            p.refusals.push(Refusal::UnfinishedRemoval(entry.act.id));
        }
    }
    // **A repository whose format is not known is not rebuilt**: a plain `init` would make one in the format the running prikk likes.
    if inputs.repository_format.is_none() {
        p.refusals.push(Refusal::FormatUnknown);
    }
    // A prikk from 0.62.0 is asked for the format (`init --repository-format`) and makes 8, 9 or 10 only ([`MADE_FORMATS`]): an older
    // repository cannot be made again by it, and a newer one (11, which only `format upgrade --to 11` makes, P69-3) cannot be made by
    // any prikk; the plan says so now and not in phase 1.
    let not_made = inputs
        .repository_format
        .filter(|old| !MADE_FORMATS.contains(old));
    if let Some(old) = not_made
        && (old > *MADE_FORMATS.end()
            || (inputs.made_format.is_none()
                && inklkunn_prikk::parse_version(&inputs.prikk)
                    .is_some_and(|version| version >= (0, 62, 0))))
    {
        p.refusals.push(Refusal::FormatNotMade { old });
    }
    if let (Some(old), Some(made)) = (inputs.repository_format, inputs.made_format)
        && old != made
        && !not_made.is_some_and(|old| old > *MADE_FORMATS.end())
    {
        p.refusals.push(Refusal::Format { old, made });
    }
    if acts.is_empty() && !selection.names_people() {
        return Ok(finish(inputs, act_plans, p, None, facts, None));
    }

    // 3. The history, whole.
    let whole = match read_whole(inputs.storage, inputs.repo) {
        Ok(w) => w,
        Err(Unreadable::Received(view)) => {
            p.refusals.push(Refusal::Received(view));
            return Ok(finish(inputs, act_plans, p, None, facts, None));
        }
        Err(e) => {
            p.refusals.push(Refusal::HistoryUnreadable(e));
            return Ok(finish(inputs, act_plans, p, None, facts, None));
        }
    };
    for view in &whole.views {
        facts.push(format!(
            "view {} {} closed {} current {}",
            view.name, view.state, view.closed, view.current
        ));
    }
    let accepted = inputs.sealed;
    let mut messages = BTreeMap::new();
    for (id, block) in &whole.blocks {
        match block.message() {
            None => p.refusals.push(Refusal::UnreadableMessage(id.clone())),
            Some(m) => {
                if !accepted.contains(id) && block.parent.is_some() {
                    p.refusals.push(Refusal::NotSealedHere(id.clone()));
                }
                messages.insert(id.clone(), m);
            }
        }
    }

    // The store's own free text and copies of messages, read once.
    let mut cells = inputs.removals.text_cells(wiki)?;
    // **The run's own act is not measured** (found by the rehearsal): its copies of the new messages are made after the first plan was,
    // and they hold what the new repository's messages hold. A person's name that the plan lists in the messages of their other
    // changes stands in these copies too; counted, they made the plan read again differ from the plan that was read, and every run that
    // hid an author with a second change abandoned itself. The copies of an earlier act are measured as any other cell.
    if let Some(own) = inputs.own_act {
        cells.retain(|c| {
            !(c.table == "rebuild_blocks" && c.key.first().map(String::as_str) == Some(own))
        });
    }
    p.people.read = true;
    // **People** (RFC 013 D-9): the changes that name the deleted account **by id** (whatever name it carried then) and those whose
    // imported author carries the given name, as a message says it. Only ids and counts are a fact the digest covers.
    let mut people_needles: Vec<(Place, String)> = Vec::new();
    if let Some(account) = &selection.deleted {
        facts.push(format!("deleted account {account}"));
        for (id, m) in &messages {
            if names_account(m, account) {
                p.people.account_changes += 1;
                facts.push(format!("account named in {id}"));
                for name in names_of_account(m, account) {
                    let name = fold_name(&name);
                    if !name.is_empty() {
                        people_needles.push((place_of(&whole, id), name));
                    }
                }
            }
        }
        // **The store's own copies of a message find the account too, by id** (RM-M5): a failed acceptance's intent holds the message it
        // meant to seal (`Proposed-By: <id> (<name>)`), and no sealed change says so. A copy the rewrite replaces with the rebuilt
        // message (an act that sealed a block of the wiki) is that block's, counted there.
        for cell in &cells {
            if cell.replaced || !super::redact::MESSAGE_COPIES.contains(&(cell.table, cell.column))
            {
                continue;
            }
            // A copy the strict parser refuses was not searched, and it may name the account by id: it is refused, never skipped (RM-Q1).
            let Ok(m) = Message::parse(&cell.raw) else {
                p.refusals.push(Refusal::UnreadableCopy(format!(
                    "{} {} {}",
                    cell.table,
                    cell.column,
                    cell.key.join("/")
                )));
                continue;
            };
            if names_account(&m, account) {
                p.people.copies += 1;
                facts.push(format!(
                    "account named in a copy {} {}",
                    cell.table,
                    cell.key.join("/")
                ));
                for name in names_of_account(&m, account) {
                    let name = fold_name(&name);
                    if !name.is_empty() {
                        people_needles.push((Place::copy(), name));
                    }
                }
            }
        }
    }
    if let Some(name) = &selection.imported_name {
        for (id, m) in &messages {
            if carries_imported_name(m, name) {
                p.people.imported_changes += 1;
                facts.push(format!("imported name carried in {id}"));
                let folded = fold_name(name.as_str());
                if !folded.is_empty() {
                    people_needles.push((place_of(&whole, id), folded));
                }
            }
        }
        if p.people.imported_changes == 0 {
            p.refusals.push(Refusal::NameNotFound);
        }
    }

    // **A change that made an operation inklkunn never writes** is not read past: a rebuild would leave it out (RM-H3).
    for (id, block) in &whole.blocks {
        if block
            .ops
            .iter()
            .any(|op| matches!(op, super::history::Op::Other(_)))
        {
            p.refusals.push(Refusal::OpaqueChange(id.clone()));
        }
    }
    // **Whether the views' logs can be made again, entry for entry, is asked here**, not after a build (ruling 5).
    match super::build::schedule(&whole) {
        Err(_) => p.refusals.push(Refusal::ViewLogs(None)),
        Ok(steps) => {
            let predicted = super::build::predicted_logs(&whole, &steps);
            for view in &whole.views {
                let old: Vec<&str> = view.entries.iter().map(|(b, _)| b.as_str()).collect();
                let new: Vec<&str> = predicted
                    .get(&view.name)
                    .map(|l| l.iter().map(String::as_str).collect())
                    .unwrap_or_default();
                if old != new {
                    p.refusals.push(Refusal::ViewLogs(Some(view.name.clone())));
                }
            }
        }
    }

    // 4. What is removed.
    let mut removal = Removal {
        deleted: selection.deleted.clone(),
        imported_name: selection.imported_name.clone(),
        ..Removal::default()
    };
    let mut whole_changes: BTreeSet<String> = BTreeSet::new();
    let mut store_items: Vec<&TombstoneEvent> = Vec::new();
    // The changes of the history each act reaches **through the acceptance** of a proposal whose revision it hid (RM-N1).
    let mut accepted_as: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // The first act that names each change, for the sentences that name an act.
    let mut acted_on: BTreeMap<String, String> = BTreeMap::new();
    for act in &acts {
        for e in act.in_force() {
            match e.item.kind {
                HiddenItemKind::PageRevision => {
                    let block = e.item.id.as_str();
                    if !whole.blocks.contains_key(block) {
                        p.refusals.push(Refusal::NotInHistory {
                            act: act.id.as_str().to_owned(),
                            block: block.to_owned(),
                        });
                        continue;
                    }
                    acted_on
                        .entry(block.to_owned())
                        .or_insert_with(|| act.id.as_str().to_owned());
                    if e.parts.content {
                        match &e.item.reference {
                            Some(path) => {
                                // **A hide of a file the change did not write** removes nothing and is refused, never dropped.
                                if whole
                                    .blocks
                                    .get(block)
                                    .is_some_and(|b| b.written().contains(&path.as_str()))
                                {
                                    removal.add_content(block, path);
                                } else {
                                    p.refusals.push(Refusal::HideNotWritten {
                                        act: act.id.as_str().to_owned(),
                                        block: block.to_owned(),
                                    });
                                }
                            }
                            None => {
                                whole_changes.insert(block.to_owned());
                            }
                        }
                    }
                    if e.parts.summary {
                        removal.summary.insert(block.to_owned());
                        // The summary of a change that a proposal was accepted as is the proposal's own, in the store (RM-R1).
                        store_items.push(e);
                    }
                    if e.parts.author {
                        removal.author.insert(block.to_owned());
                    }
                }
                kind => {
                    // **A hide of a revision of a proposal that was accepted reaches the change it was accepted as** (RM-N1): the reader
                    // masks that change through the hide (the author when any revision's is hidden; the content and the summary when it is
                    // the revision that was sealed), so a removal that took the part out of the store only would leave it in the signed
                    // history while the tombstone said *removed*. The history is rebuilt for it, as for a hide of the change itself.
                    if kind == HiddenItemKind::ProposalRevision && e.parts.author {
                        // The mask is proposal-wide: one hidden author of any revision hides the proposer wherever the proposal is named
                        // (RM-S3), so a copy of the proposal's failed attempt loses the name too.
                        removal.author_proposals.insert(e.item.id.clone());
                    }
                    if kind == HiddenItemKind::ProposalRevision
                        && let Some(proposal) = ProposalId::parse(&e.item.id)
                    {
                        let seq = e
                            .item
                            .reference
                            .as_deref()
                            .and_then(|s| s.parse::<u32>().ok());
                        let sealed = inputs.removals.blocks_of_proposal(wiki, &proposal)?;
                        let earliest: BTreeMap<u32, String> =
                            crate::tombstone::earliest_seals(&sealed)
                                .into_iter()
                                .map(|(n, b)| (n, b.to_owned()))
                                .collect();
                        for (n, block) in sealed {
                            // A change the proposal was sealed as that the history does not have is refused as the change of a hide is (RM-O9),
                            // never skipped: the part would stay in a history the plan did not know.
                            if !whole.blocks.contains_key(&block) {
                                p.refusals.push(Refusal::NotInHistory {
                                    act: act.id.as_str().to_owned(),
                                    block,
                                });
                                continue;
                            }
                            // The revision's content and summary are those of the change it is read as: the earliest seal (RM-U2).
                            let own = seq == Some(n) && earliest.get(&n) == Some(&block);
                            let mut reached = false;
                            if e.parts.author {
                                removal.author.insert(block.clone());
                                reached = true;
                            }
                            if own && e.parts.summary {
                                removal.summary.insert(block.clone());
                                reached = true;
                            }
                            if own && e.parts.content {
                                whole_changes.insert(block.clone());
                                reached = true;
                            }
                            if reached {
                                acted_on
                                    .entry(block.clone())
                                    .or_insert_with(|| act.id.as_str().to_owned());
                                let of = accepted_as.entry(act.id.as_str().to_owned()).or_default();
                                if !of.contains(&block) {
                                    of.push(block);
                                }
                            }
                        }
                    }
                    store_items.push(e);
                }
            }
        }
    }
    for (act, blocks) in &accepted_as {
        for block in blocks {
            facts.push(format!("act {act} reaches change {block}"));
        }
        if let Some(a) = act_plans.iter_mut().find(|a| &a.act == act) {
            a.accepted_as = blocks.clone();
        }
    }
    // **The author part follows the mask, proposal-wide** (RM-S3): a change whose author goes makes its proposal one whose proposer is hidden
    // (the reader hides the name when any revision's author is), and every change the proposal was accepted as, and every copy of it, is
    // of that proposal.
    for block in removal.author.clone() {
        if let Some(proposal) = proposal_of_change(inputs, wiki, &block)? {
            removal
                .author_proposals
                .insert(proposal.as_str().to_owned());
        }
    }
    removal.author_changes = removal.author.clone();
    for proposal in removal.author_proposals.clone() {
        if let Some(id) = ProposalId::parse(&proposal) {
            for (_, block) in inputs.removals.blocks_of_proposal(wiki, &id)? {
                removal.author_changes.insert(block);
            }
        }
    }
    for block in &whole_changes {
        if let Some(b) = whole.blocks.get(block) {
            for path in b.written() {
                removal.add_content(block, path);
            }
        }
    }
    // What is left that the change did not write is an attachment's sidecar it had no use for.
    removal.content.retain(|(b, p)| {
        whole
            .blocks
            .get(b)
            .is_some_and(|block| block.written().contains(&p.as_str()))
    });

    // 5. The removed text: what each removed revision added, by line number.
    let mut texts: Vec<RemovedText> = Vec::new();
    for (block, path) in &removal.content {
        let Some(b) = whole.blocks.get(block) else {
            continue;
        };
        let of = place_of(&whole, block);
        let bytes = match p.file(block, path) {
            File::Bytes(b) => b,
            // **A removed file that reads as missing** is not shown to be gone: refused, not skipped (RM-H3). An attachment's
            // sidecar a change did not write was dropped above.
            File::Missing => {
                p.refusals.push(Refusal::RevisionMissing {
                    act: acted_on.get(block).cloned().unwrap_or_default(),
                    block: block.clone(),
                });
                continue;
            }
            File::Unchecked => {
                p.refusals.push(Refusal::RemovedUnreadable {
                    act: acted_on.get(block).cloned().unwrap_or_default(),
                    block: block.clone(),
                });
                continue;
            }
        };
        let what = match text_of(&bytes) {
            Some(text) => {
                let from = b
                    .ops
                    .iter()
                    .find_map(|op| match op {
                        super::history::Op::Rename { from, to } if to == path => {
                            Some(from.as_str())
                        }
                        _ => None,
                    })
                    .unwrap_or(path);
                let parent = b
                    .parent
                    .as_deref()
                    .and_then(|parent| match p.file(parent, from) {
                        File::Bytes(old) => String::from_utf8(old).ok(),
                        _ => None,
                    });
                Removed::Text(RemovedLines::added(text, parent.as_deref()))
            }
            None => Removed::File(digest_of(&bytes)),
        };
        facts.push(format!(
            "removed {block} {} {}",
            digest_of(path.as_bytes()),
            match &what {
                Removed::Text(t) => format!("lines {}", t.count()),
                Removed::File(d) => format!("file {d}"),
            }
        ));
        texts.push(RemovedText { of, what });
    }

    // What the store's items said: a comment's body, a revision's pages. They are removed text like a page's, and a page that holds
    // it holds it. **Only the column the hide covers** (never an anchor's path or block id), and **a revision's pages against its
    // base**, as a page revision's are: a revision that edits one line of a page removes that line (RM-I3, RM-I5).
    for e in &store_items {
        if !e.parts.content {
            continue;
        }
        let (table, column, key): (&str, &str, Vec<String>) = match e.item.kind {
            HiddenItemKind::ProposalComment => {
                ("proposal_comments", "body", vec![e.item.id.clone()])
            }
            HiddenItemKind::ClaimComment => ("claim_comments", "body", vec![e.item.id.clone()]),
            HiddenItemKind::ProposalRevision => (
                "proposal_revisions",
                "content",
                vec![
                    e.item.id.clone(),
                    e.item.reference.clone().unwrap_or_default(),
                ],
            ),
            HiddenItemKind::PageRevision => continue,
        };
        for cell in cells
            .iter()
            .filter(|c| c.table == table && c.column == column && c.key == key)
        {
            let Ok(of_cell) = revision_lines(&p, &cells, cell) else {
                p.refusals.push(Refusal::RevisionBaseUnreadable {
                    act: e.act_id.as_str().to_owned(),
                    revision: key.join(":"),
                });
                continue;
            };
            for (t, lines) in of_cell {
                facts.push(format!(
                    "removed {table} {} {}",
                    key.join("/"),
                    digest_of(t.as_bytes())
                ));
                texts.push(RemovedText {
                    of: Place {
                        block: format!("{}:{}", e.item.kind.as_str(), e.item.id),
                        view: String::new(),
                        number: 0,
                    },
                    what: Removed::Text(lines),
                });
            }
        }
    }

    // The strings: a removed summary and the names a change with a removed author carries, folded.
    let mut needles: Vec<(&'static str, Place, String)> = Vec::new();
    for block in &removal.summary {
        if let Some(m) = messages.get(block) {
            let s = fold_name(m.summary().as_str());
            if !s.is_empty() {
                needles.push(("summary", place_of(&whole, block), s));
            }
        }
    }
    for block in &removal.author_changes {
        if let Some(m) = messages.get(block) {
            for name in names_of(m) {
                needles.push(("name", place_of(&whole, block), name));
            }
        }
    }

    for (place, name) in people_needles {
        needles.push(("name", place, name));
    }

    // 6. Every revision of every path in every view, measured; and every message.
    let removed_summaries = super::build::removed_summaries(&whole, &removal);
    let tip_of = tips(&whole);
    let open_views: BTreeSet<&str> = whole
        .views
        .iter()
        .filter(|v| !v.closed)
        .map(|v| v.name.as_str())
        .collect();
    let mut digests = Digests::new();
    let mut checked_bad: BTreeSet<String> = BTreeSet::new();
    let mut holders: Vec<(Holder, String)> = Vec::new();
    let mut partial: BTreeMap<(String, String, bool), BTreeSet<u32>> = BTreeMap::new();
    for id in order(&whole) {
        let Some(block) = whole.blocks.get(&id) else {
            continue;
        };
        let here = place_of(&whole, &id);
        // **The message as the rebuild seals it again** is searched, the change's own included (RM-H14): what the rebuild takes out
        // (a removed summary, the author and the acceptance of the same account, a rollback's quote of the summary) is not there to
        // be found, and what it leaves is.
        let has_lines = texts.iter().any(|t| matches!(t.what, Removed::Text(_)));
        if (!needles.is_empty() || has_lines) && messages.contains_key(&id) {
            match super::build::rebuilt_message(&whole, &removal, &id, &removed_summaries) {
                Ok(sealed) => {
                    let text = sealed.to_text();
                    for (what, of, needle) in &needles {
                        if has_folded(&text, needle) {
                            p.strings.push(StringHit {
                                what,
                                of: of.clone(),
                                at: StringPlace::Message(here.clone()),
                            });
                        }
                    }
                    // **A removed line that stands in the message the rebuild seals** (RM-K4) is listed, never redacted: the summary
                    // is the author's, and the rebuild keeps it unless it is removed too. The stored copies of the message are the
                    // sealed message after the rewrite, so they are not counted redacted either.
                    let probe = Probe::new(&text);
                    for removed in &texts {
                        if let Removed::Text(lines) = &removed.what
                            && probe.compare(lines).is_any()
                        {
                            p.strings.push(StringHit {
                                what: "line",
                                of: removed.of.clone(),
                                at: StringPlace::Message(here.clone()),
                            });
                        }
                    }
                }
                // A message that cannot be made again stops the run later; the plan says so now.
                Err(_) => p.refusals.push(Refusal::UnreadableMessage(id.clone())),
            }
        }
        for path in block.written() {
            if path == NO_EFFECT_PATH || removal.removes(&id, path) {
                continue;
            }
            let bytes = match p.file(&id, path) {
                File::Bytes(b) => b,
                File::Missing => {
                    digests.insert((id.clone(), path.to_owned()), None);
                    // A file the change wrote and then deleted itself is not there; any other that reads as missing is not shown to
                    // be what the history says, and the claim cannot rest on it (RM-I11).
                    let deleted_here = block
                        .ops
                        .iter()
                        .any(|op| matches!(op, super::history::Op::Delete(d) if d == path));
                    if !deleted_here && checked_bad.insert(id.clone()) {
                        p.refusals.push(Refusal::Unchecked {
                            place: here.clone(),
                            why: "a file the change wrote reads as missing",
                        });
                    }
                    continue;
                }
                File::Unchecked => {
                    if checked_bad.insert(id.clone()) {
                        p.refusals.push(Refusal::Unchecked {
                            place: here.clone(),
                            why: "a revision that cannot be read or is too large",
                        });
                    }
                    continue;
                }
            };
            let digest = digest_of(&bytes);
            digests.insert((id.clone(), path.to_owned()), Some(digest.clone()));
            let text = text_of(&bytes);
            // **A file that is not text is compared as bytes** (RM-I11): read as far as it is text (what is not UTF-8 is lost, a NUL is a
            // line end), so a removed line that stands in an archive or a page with a stray byte is still found.
            let lossy;
            let probe = match text {
                Some(t) => Some(Probe::new(t)),
                None if texts.iter().any(|t| matches!(t.what, Removed::Text(_))) => {
                    lossy = String::from_utf8_lossy(&bytes).replace('\0', "\n");
                    Some(Probe::new(&lossy))
                }
                None => None,
            };
            for removed in &texts {
                let found = match (&removed.what, &probe) {
                    (Removed::Text(lines), Some(probe)) => probe.compare(lines),
                    (Removed::File(d), _) if *d == digest => super::measure::Found {
                        holds: true,
                        present: 1,
                        shared: Vec::new(),
                        near: Vec::new(),
                    },
                    _ => continue,
                };
                if found.holds {
                    holders.push((
                        Holder {
                            removed: removed.of.clone(),
                            holder: here.clone(),
                            hidden_by: None,
                            at_open_tip: tip_of
                                .get(&(id.clone(), path.to_owned()))
                                .is_some_and(|v| v.iter().any(|v| open_views.contains(v.as_str()))),
                            hidden_other: false,
                        },
                        path.to_owned(),
                    ));
                } else if found.is_any() {
                    if !found.shared.is_empty() {
                        partial
                            .entry((removed.of.block.clone(), id.clone(), false))
                            .or_default()
                            .extend(found.shared.iter().copied());
                    }
                    if !found.near.is_empty() {
                        partial
                            .entry((removed.of.block.clone(), id.clone(), true))
                            .or_default()
                            .extend(found.near.iter().copied());
                    }
                }
            }
            // The strings, in a page at a view's tip.
            if let (Some(text), true) = (text, tip_of.contains_key(&(id.clone(), path.to_owned())))
            {
                for (what, of, needle) in &needles {
                    if has_folded(text, needle) {
                        p.strings.push(StringHit {
                            what,
                            of: of.clone(),
                            at: StringPlace::Tip(here.clone()),
                        });
                    }
                }
            }
        }
    }
    // A holder hidden by an act this run does not name says so.
    for (mut h, path) in holders {
        let events = inputs.gov.tombstone_events_of_id(
            wiki,
            HiddenItemKind::PageRevision,
            &h.holder.block,
        )?;
        let ended: BTreeSet<&str> = events
            .iter()
            .filter_map(|e| e.of_event.as_ref().map(|i| i.as_str()))
            .collect();
        let in_force: Vec<&TombstoneEvent> = events
            .iter()
            .filter(|e| {
                e.act == inklkunn_store::TombstoneAct::Hide && !ended.contains(e.id.as_str())
            })
            .collect();
        // **An act whose hide covers this file** (the change as a whole, or this path) and that this run does not name: naming it
        // settles it. Any other hide leaves the holder as it is, and the sentence says so.
        h.hidden_by = in_force
            .iter()
            .find(|e| {
                e.parts.content
                    && e.item.reference.as_deref().is_none_or(|r| r == path)
                    && !acts.iter().any(|a| a.id == e.act_id)
            })
            .map(|e| e.act_id.as_str().to_owned());
        h.hidden_other = h.hidden_by.is_none() && !in_force.is_empty();
        p.refusals.push(Refusal::Holder(h));
    }
    for ((removed, holder, near), lines) in partial {
        p.partial.push(Partial {
            removed: place_of(&whole, &removed),
            holder: place_of(&whole, &holder),
            lines: lines.into_iter().collect(),
            near,
        });
    }

    // 7. The store's free text, measured the same way.
    store_measure(
        &mut p,
        &cells,
        &store_items,
        &texts,
        &needles,
        &removal,
        &removed_summaries,
        &mut facts,
    )?;

    // 8. The rebuild's shape.
    let touches_history = !removal.content.is_empty()
        || !removal.summary.is_empty()
        || !removal.author.is_empty()
        || p.people.account_changes + p.people.imported_changes > 0;
    let rebuild = touches_history.then(|| {
        let changes = rebuilt(&whole, &removal, &digests);
        let no_effect: Vec<Place> = changes
            .iter()
            .filter(|c| c.no_effect)
            .map(|c| place_of(&whole, &c.old))
            .collect();
        let n = u64::try_from(changes.len()).unwrap_or(u64::MAX);
        // About 0.3 s a change, 0.04 s a change per 1,000 blocks, and one `verify` (about 2 s for 10,000 blocks), with a second's
        // work besides (RFC 013 D-3; handoff M0-6).
        let seconds = n.saturating_mul(3) / 10 + n.saturating_mul(n) * 4 / 100_000 + n / 5_000 + 1;
        RebuildPlan {
            changes: changes.len(),
            no_effect,
            views: whole
                .views
                .iter()
                .map(|v| ViewPlan {
                    name: v.name.clone(),
                    closed: v.closed,
                    current: v.current,
                    changes: v.blocks.len(),
                })
                .collect(),
            proposals_touched: accepted.len(),
            seconds,
            bytes: dir_bytes(inputs.repo),
        }
    });
    if let Some(r) = &rebuild {
        facts.push(format!(
            "rebuild changes {} no-effect {}",
            r.changes,
            r.no_effect
                .iter()
                .map(|p| p.block.as_str())
                .collect::<Vec<_>>()
                .join(",")
        ));
    }
    let inner = Some(Box::new(Inner {
        whole,
        removal,
        digests,
        removed: texts
            .iter()
            .filter_map(|t| match &t.what {
                Removed::Text(l) => Some(l.clone()),
                Removed::File(_) => None,
            })
            .collect(),
        cells,
    }));
    Ok(finish(inputs, act_plans, p, rebuild, facts, inner))
}

/// The texts of a cell an act hides, each with the lines it added. **A proposal revision's pages are read against what came before
/// them** (RM-J2): revision N against revision N−1 of the same proposal where that has the page, and otherwise (and for the first
/// revision) against the page at the base block it was written on (at the path it was renamed from, where it was). The lines a
/// hidden revision added are the removed text; what an earlier revision said is not. A file the base does not have adds all of it. A
/// comment's body adds all of it. `Err` when what it is measured against **cannot be read**: the plan refuses, naming the revision,
/// and never counts the whole page as added.
fn revision_lines(
    p: &Planner<'_>,
    cells: &[inklkunn_store::TextCell],
    cell: &inklkunn_store::TextCell,
) -> Result<Vec<(String, RemovedLines)>, ()> {
    if cell.table == "proposal_revisions"
        && let Ok(content) = serde_json::from_str::<inklkunn_store::RevisionContent>(&cell.raw)
    {
        // The revision before this one, of the same proposal.
        let previous = match cell.key.as_slice() {
            [proposal, seq] => match seq.parse::<u32>() {
                Ok(n) if n > 1 => {
                    let before = vec![proposal.clone(), (n - 1).to_string()];
                    let found = cells.iter().find(|c| {
                        c.table == "proposal_revisions" && c.column == "content" && c.key == before
                    });
                    match found {
                        Some(c) => Some(
                            serde_json::from_str::<inklkunn_store::RevisionContent>(&c.raw)
                                .map_err(|_| ())?,
                        ),
                        None => return Err(()),
                    }
                }
                _ => None,
            },
            _ => None,
        };
        let mut out = Vec::new();
        for file in &content.files {
            let Some(text) = &file.text else { continue };
            // The page this one was before the revision: under the name the revision renames it from (RM-K3), else under its own.
            let from = content
                .renames
                .iter()
                .find(|r| r.to == file.path)
                .map_or(file.path.as_str(), |r| r.from.as_str());
            let earlier = previous
                .as_ref()
                .and_then(|r| r.files.iter().find(|f| f.path == from))
                .and_then(|f| f.text.clone());
            let parent = match earlier {
                Some(t) => Some(t),
                None => match p.file(&content.base.block_id, from) {
                    File::Bytes(old) => Some(String::from_utf8(old).map_err(|_| ())?),
                    File::Missing => None,
                    File::Unchecked => return Err(()),
                },
            };
            out.push((text.clone(), RemovedLines::added(text, parent.as_deref())));
        }
        return Ok(out);
    }
    Ok(cell
        .texts
        .iter()
        .map(|t| (t.clone(), RemovedLines::added(t, None)))
        .collect())
}

/// **The proposal a change is read as the sealed revision of** (RM-U2), when the store's records say one is: the proposal whose acceptance
/// sealed it **and** for which it is the earliest seal of its revision ([`crate::tombstone::earliest_seals`], the reader's own rule). A
/// change that is a later seal of a revision is read as no proposal's, so a hide of its author is its own and does not become the
/// proposal's.
fn proposal_of_change(
    inputs: &PlanInputs<'_>,
    wiki: &inklkunn_store::WikiId,
    block: &str,
) -> Result<Option<ProposalId>, PlanError> {
    let Some(proposal) = inputs.removals.proposal_of_block(wiki, block)? else {
        return Ok(None);
    };
    let sealed = inputs.removals.blocks_of_proposal(wiki, &proposal)?;
    let earliest = crate::tombstone::earliest_seals(&sealed);
    Ok(earliest.values().any(|b| *b == block).then_some(proposal))
}

/// The proposal a hide of a revision or of a change is about, when one is: the proposal of a revision's own hide, and the proposal whose
/// acceptance sealed the change (RM-R1).
fn proposal_of_hide(
    p: &Planner<'_>,
    item: &inklkunn_store::HiddenItem,
) -> Result<Option<ProposalId>, PlanError> {
    Ok(match item.kind {
        HiddenItemKind::ProposalRevision => ProposalId::parse(&item.id),
        HiddenItemKind::PageRevision => proposal_of_change(p.inputs, &p.inputs.wiki.id, &item.id)?,
        _ => None,
    })
}

/// The store's cells, measured against the removed texts and the strings.
#[allow(clippy::too_many_arguments)] // one measure of one plan: its parts are the plan's own, and a struct for them would only rename them
fn store_measure(
    p: &mut Planner<'_>,
    cells: &[inklkunn_store::TextCell],
    items: &[&TombstoneEvent],
    texts: &[RemovedText],
    needles: &[(&'static str, Place, String)],
    removal: &Removal,
    quoted: &[String],
    facts: &mut Vec<String>,
) -> Result<(), PlanError> {
    // **The items' own cells are the removal, not what it measures** (RM-I2, RM-I3): exactly the cells a hide's parts cover, no
    // more: a comment hidden for its author only has its body measured like any other.
    let mut own_cells: BTreeSet<(&'static str, &'static str, Vec<String>)> = BTreeSet::new();
    let removed: Vec<(&Place, &RemovedLines)> = texts
        .iter()
        .filter_map(|t| match &t.what {
            Removed::Text(l) => Some((&t.of, l)),
            Removed::File(_) => None,
        })
        .collect();
    let open = |proposal: &Option<String>| -> Result<bool, PlanError> {
        let Some(id) = proposal.as_deref().and_then(ProposalId::parse) else {
            return Ok(false);
        };
        Ok(matches!(
            p.inputs.proposals.proposal(&id, None)?.map(|r| r.state),
            Some(ProposalState::HeldForReview | ProposalState::NeedsRevision)
        ))
    };
    // **The items' own cells are the removal** (RM-H1): each is redacted whole for each part the act hid, and a hidden item whose
    // row the store does not hold is refused, never skipped.
    for e in items {
        let act = e.act_id.as_str().to_owned();
        let id = e.item.id.clone();
        // Each cell the hide covers, and whether the store must hold it (an item whose row is not there is refused).
        let mut wanted: Vec<(&'static str, &'static str, Vec<String>, bool)> = Vec::new();
        let seq = e.item.reference.clone().unwrap_or_default();
        if e.parts.content {
            match e.item.kind {
                HiddenItemKind::ProposalComment => {
                    wanted.push(("proposal_comments", "body", vec![id.clone()], true));
                    // The quote of the anchor is a piece of the page the comment was on: it goes with the body.
                    wanted.push(("proposal_comments", "anchor", vec![id.clone()], false));
                }
                HiddenItemKind::ClaimComment => {
                    wanted.push(("claim_comments", "body", vec![id.clone()], true));
                }
                HiddenItemKind::ProposalRevision => {
                    wanted.push((
                        "proposal_revisions",
                        "content",
                        vec![id.clone(), seq.clone()],
                        true,
                    ));
                }
                HiddenItemKind::PageRevision => {}
            }
        }
        // **The summary of a proposal's latest revision, and its sources, go when a hide masks them** (RM-R1): the store keeps the summary
        // of the latest revision only, and the reader masks it (and the sources with it) through the hide of the revision or of the change it
        // was accepted as. Which hides those are is [`crate::tombstone::is_item_of_revision`]'s to say, the reader's own question.
        if e.parts.summary
            && matches!(
                e.item.kind,
                HiddenItemKind::ProposalRevision | HiddenItemKind::PageRevision
            )
            && let Some(proposal) = proposal_of_hide(p, &e.item)?
        {
            let latest = cells
                .iter()
                .filter(|c| {
                    c.table == "proposal_revisions"
                        && c.proposal.as_deref() == Some(proposal.as_str())
                })
                .filter_map(|c| c.key.get(1).and_then(|n| n.parse::<u32>().ok()))
                .max();
            if let Some(latest) = latest {
                let sealed = p
                    .inputs
                    .removals
                    .blocks_of_proposal(&p.inputs.wiki.id, &proposal)?;
                let accepted = crate::tombstone::earliest_seals(&sealed)
                    .get(&latest)
                    .map(|b| (*b).to_owned());
                if crate::tombstone::is_item_of_revision(
                    &e.item,
                    &proposal,
                    latest,
                    accepted.as_deref(),
                ) {
                    wanted.push(("proposals", "summary", vec![proposal.to_string()], true));
                    wanted.push(("proposals", "sources", vec![proposal.to_string()], true));
                }
            }
        }
        for (table, column, key, required) in wanted {
            let Some(cell) = cells
                .iter()
                .find(|c| c.table == table && c.column == column && c.key == key)
            else {
                if required {
                    p.refusals.push(Refusal::ItemNotFound {
                        act: act.clone(),
                        kind: e.item.kind,
                        item: id.clone(),
                    });
                }
                continue;
            };
            // Two hides that reach one cell (the revision's and the change's) make one cell of the item.
            if !own_cells.insert((cell.table, cell.column, cell.key.clone())) {
                continue;
            }
            // A revision an open proposal could still be accepted on cannot be taken out from under it.
            if e.item.kind == HiddenItemKind::ProposalRevision
                && table == "proposal_revisions"
                && open(&cell.proposal)?
            {
                let latest = cells
                    .iter()
                    .filter(|c| c.table == "proposal_revisions" && c.proposal == cell.proposal)
                    .filter_map(|c| c.key.get(1).and_then(|n| n.parse::<u32>().ok()))
                    .max();
                if latest == seq.parse::<u32>().ok() {
                    p.refusals.push(Refusal::OpenProposal {
                        proposal: id.clone(),
                        removed: format!("{}:{id}", e.item.kind.as_str()),
                    });
                    continue;
                }
            }
            // **A cell the run cannot rewrite is refused, never counted** (RM-I1).
            if !super::redact::can_rewrite(cell) {
                p.refusals.push(Refusal::CellUnreadable {
                    table: cell.table,
                    column: cell.column,
                    key: cell.key.clone(),
                });
                continue;
            }
            // **A cell that holds nothing of the item already is not redacted again** (RM-K1): an earlier removal took it out, or it
            // never had a text. The plan says so, and the run asks the store for nothing it would refuse.
            let already = super::redact::already_whole(cell);
            facts.push(format!(
                "own cell {table} {column} {} {} {already}",
                key.join("/"),
                digest_of(cell.texts.join("\u{1f}").as_bytes())
            ));
            p.cells.insert(
                (cell.table, cell.column, cell.key.clone()),
                CellHit {
                    table: cell.table,
                    column: cell.column,
                    key: cell.key.clone(),
                    redacted: !already,
                    lines: Vec::new(),
                    whole: true,
                    already,
                },
            );
        }
    }
    for cell in cells {
        if own_cells.contains(&(cell.table, cell.column, cell.key.clone())) {
            continue;
        }
        let is_draft = cell.table == "proposal_drafts";
        let open_proposal = !is_draft && open(&cell.proposal)?;
        let mut lines: BTreeSet<u32> = BTreeSet::new();
        let mut holds = false;
        let mut any = false;
        let mut refused: BTreeSet<String> = BTreeSet::new();
        for text in &cell.texts {
            let probe = Probe::new(text);
            for (of, r) in &removed {
                let found = probe.compare(r);
                // A copy the rewrite replaces with the rebuilt message is not redacted for a line it holds (RM-K4): the message the
                // rebuild seals is measured on its own, and listed there.
                if found.holds && !cell.replaced {
                    holds = true;
                    if open_proposal {
                        refused.insert(of.block.clone());
                    }
                }
                if found.is_any() {
                    any = true;
                    lines.extend(found.shared.iter().chain(&found.near).copied());
                }
            }
            for (what, of, needle) in needles {
                if has_folded(text, needle) {
                    // A copy the rewrite replaces is the rebuilt message, and is measured there (RM-R2): what it holds after the rewrite is
                    // what the rebuilt message holds, counted once, in the message.
                    if cell.replaced {
                        continue;
                    }
                    p.strings.push(StringHit {
                        what,
                        of: of.clone(),
                        at: StringPlace::Cell {
                            table: cell.table,
                            column: cell.column,
                            key: cell.key.clone(),
                        },
                    });
                    any = true;
                }
            }
        }
        // **A removed summary or name is changed only where it stands by structure, and only for the change it is of** (RM-R2): a stored
        // copy of a message is made again as the rebuild makes the message, for the change whose summary or author is removed, and for a
        // deleted account or an imported name wherever the copy names it. In free text, and in another change's copy, it is listed and
        // nothing is changed (RM-H2). A copy the rewrite replaces is the rebuilt message and is never counted here.
        if !cell.replaced
            && super::redact::MESSAGE_COPIES.contains(&(cell.table, cell.column))
            && !open_proposal
        {
            let own =
                cell.of_change.as_deref().is_some_and(|b| {
                    removal.summary.contains(b) || removal.author_changes.contains(b)
                }) || cell
                    .of_proposal
                    .as_deref()
                    .is_some_and(|q| removal.author_proposals.contains(q));
            match super::redact::copy_after(cell, removal, quoted) {
                super::redact::CopyAfter::Taken(_) => {
                    holds = true;
                    any = true;
                }
                super::redact::CopyAfter::Same => {}
                // A copy that cannot be made again, of a change whose part is removed, or in a wiki a person is removed from, may hold what is
                // removed: it is refused, never skipped (RM-Q1).
                super::redact::CopyAfter::Unreadable
                    if own || removal.deleted.is_some() || removal.imported_name.is_some() =>
                {
                    p.refusals.push(Refusal::UnreadableCopy(format!(
                        "{} {} {}",
                        cell.table,
                        cell.column,
                        cell.key.join("/")
                    )));
                }
                super::redact::CopyAfter::Unreadable => {}
            }
        }
        for removed in refused {
            p.refusals.push(Refusal::OpenProposal {
                proposal: cell.proposal.clone().unwrap_or_default(),
                removed,
            });
        }
        if any {
            let mut redacted = holds && !open_proposal;
            // **A cell the run cannot rewrite is refused, never counted** (RM-I1, RM-I11).
            if redacted && !super::redact::can_rewrite(cell) {
                p.refusals.push(Refusal::CellUnreadable {
                    table: cell.table,
                    column: cell.column,
                    key: cell.key.clone(),
                });
                redacted = false;
            }
            facts.push(format!(
                "cell {} {} {} {} {redacted}",
                cell.table,
                cell.column,
                cell.key.join("/"),
                digest_of(cell.texts.join("\u{1f}").as_bytes())
            ));
            // A finding never weakens a cell that is already redacted whole.
            if p.cells
                .get(&(cell.table, cell.column, cell.key.clone()))
                .is_some_and(|c| c.whole && c.redacted)
            {
                continue;
            }
            p.cells.insert(
                (cell.table, cell.column, cell.key.clone()),
                CellHit {
                    table: cell.table,
                    column: cell.column,
                    key: cell.key.clone(),
                    redacted,
                    lines: lines.into_iter().collect(),
                    whole: false,
                    already: false,
                },
            );
        }
    }
    Ok(())
}

/// The bytes of the files under a directory.
fn dir_bytes(dir: &Path) -> u64 {
    let mut total = 0_u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() {
                stack.push(e.path());
            } else if let Ok(m) = e.metadata() {
                total = total.saturating_add(m.len());
            }
        }
    }
    total
}

/// Put the plan together: the order of every list is fixed, so the digest is a function of the facts.
fn finish(
    inputs: &PlanInputs<'_>,
    acts: Vec<ActPlan>,
    mut p: Planner<'_>,
    rebuild: Option<RebuildPlan>,
    mut facts: Vec<String>,
    inner: Option<Box<Inner>>,
) -> Plan {
    p.refusals.sort_by_key(|r| format!("{r:?}"));
    p.refusals.dedup();
    p.strings.sort_by_key(|s| format!("{s:?}"));
    p.strings.dedup();
    p.partial.sort_by_key(|s| format!("{s:?}"));
    for r in &p.refusals {
        facts.push(format!("refusal {r:?}"));
    }
    for s in &p.partial {
        facts.push(format!("partial {s:?}"));
    }
    for s in &p.strings {
        facts.push(format!("string {s:?}"));
    }
    Plan {
        people: p.people,
        wiki: inputs.wiki.id.clone(),
        acts,
        refusals: p.refusals,
        partial: p.partial,
        strings: p.strings,
        cells: p.cells.into_values().collect(),
        rebuild,
        format: inputs.repository_format,
        prikk: inputs.prikk.clone(),
        facts,
        inner,
    }
}
