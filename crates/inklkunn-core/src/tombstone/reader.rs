//! Reading what is hidden (RFC 006 D-8; INV-13): **the one place a surface asks**. A read service, the proposal service and
//! the claim threads each hold a [`Tombstones`] and ask it about the items they are about to show; none of them keeps an
//! opinion of its own about what is hidden.
//!
//! **An accepted proposal's revision and the page's revision are one content.** The record of a hide lives on the page
//! revision (the block) once the proposal is sealed ([`Tombstones::item_of_revision`] says where), and a question about the
//! proposal's revision is answered with the block's marks too, so one act covers every place the content is shown. A hide
//! made before the acceptance, on a revision that was never the one accepted, stays with the proposal.
//!
//! **A store that cannot be read is an error, never "nothing hidden".** A surface that cannot tell what is hidden shows
//! nothing of the item.

use std::collections::BTreeMap;
use std::sync::Arc;

use inklkunn_store::{
    AcceptanceOutcome, AcceptanceStore, CommentId, GovernanceStore, HiddenItem, HiddenItemKind,
    HiddenPart, HiddenParts, ProposalId, RemovalStore, StoreError, TombstoneEvent, WikiId,
};

use super::model::{Hidden, Mark, ProposalHidden};

/// Why what is hidden could not be read now. The text is for the operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreadable(pub String);

impl std::fmt::Display for Unreadable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "what is hidden could not be read: {}", self.0)
    }
}

impl std::error::Error for Unreadable {}

impl From<StoreError> for Unreadable {
    fn from(e: StoreError) -> Self {
        Unreadable(e.to_string())
    }
}

/// Is `path` a file of the wiki's attachments (`attachments/…`, a file or a sidecar)? What a hide of **one file** is about (RFC 011 D-6): a
/// record of a page revision whose reference is such a path hides that path and nothing else the change wrote.
pub fn is_file_path(path: &str) -> bool {
    path.strip_prefix(crate::read::ATTACHMENTS_DIR)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// The records of one change's hides and unhide, and what they say of the change as a whole ([`Tombstones::change_records`]).
#[derive(Debug, Clone)]
pub struct ChangeRecords {
    events: Vec<TombstoneEvent>,
    whole: Hidden,
    /// The hides a permanent removal removed, with when (RFC 013 D-8): the marks of a file's own hide are stamped with it.
    removed: BTreeMap<String, i64>,
}

impl ChangeRecords {
    /// Is the content of the file or page at `path` hidden, and by which hiding? For a path that is not under `attachments/` it is the
    /// change's; for one under it, that **and** the hides whose reference is this very path ([`Tombstones::content_hidden_at`]).
    pub fn content_hidden(&self, path: &str) -> Option<Mark> {
        if !is_file_path(path) {
            return self.whole.content().cloned();
        }
        self.whole
            .clone()
            .with(
                Hidden::of_events_where(&self.events, |hide| {
                    hide.item.reference.as_deref() == Some(path)
                })
                .stamped(&self.removed),
            )
            .content()
            .cloned()
    }
}

/// What a change's records hide of the change as a whole: every hide in force but the hides of single files ([`Tombstones::of_change`]).
fn change_hidden(events: &[TombstoneEvent]) -> Hidden {
    Hidden::of_events_where(events, |hide| {
        !hide.item.reference.as_deref().is_some_and(is_file_path)
    })
}

/// The item a page revision is: the change, by its block id.
pub fn page_item(block: &str) -> HiddenItem {
    HiddenItem {
        kind: HiddenItemKind::PageRevision,
        id: block.to_owned(),
        reference: None,
    }
}

/// The item a proposal's revision is: the proposal and the revision's number.
pub fn revision_item(proposal: &ProposalId, seq: u32) -> HiddenItem {
    HiddenItem {
        kind: HiddenItemKind::ProposalRevision,
        id: proposal.to_string(),
        reference: Some(seq.to_string()),
    }
}

/// **The items a hide of revision `seq` of `proposal` is recorded on** (RM-R1): the revision's own, and the page revision it was
/// accepted as (`accepted`, the block). What the reader masks the revision through ([`Tombstones::proposal_revision`]), and what a
/// removal reaches a hide through ([`is_item_of_revision`]): the two ask this one function, so the removal reaches exactly what the
/// hide masks, and they cannot drift apart.
pub fn items_of_revision(
    proposal: &ProposalId,
    seq: u32,
    accepted: Option<&str>,
) -> (HiddenItem, Option<HiddenItem>) {
    (revision_item(proposal, seq), accepted.map(page_item))
}

/// Is a hide recorded on `hide` a hide of revision `seq` of `proposal`, as the reader reads it ([`items_of_revision`])? A hide of
/// the page revision counts whatever its reference (the reader reads every record of the change, of every reference).
pub fn is_item_of_revision(
    hide: &HiddenItem,
    proposal: &ProposalId,
    seq: u32,
    accepted: Option<&str>,
) -> bool {
    let (own, page) = items_of_revision(proposal, seq, accepted);
    *hide == own
        || page
            .as_ref()
            .is_some_and(|p| p.kind == hide.kind && p.id == hide.id)
}

/// **Which change each revision of a proposal is read as** (RM-U2): of the changes a revision was sealed as, **the earliest acceptance's**.
/// `sealed` is every sealed acceptance of the proposal as `(revision, block)`, oldest acceptance first (what the store keeps: no flow
/// seals a revision twice, and the records still name the case). What the reader asks the acceptance records ([`Tombstones::accepted_block`])
/// and what a removal asks the removal store both go through this one function, so a change that is
/// not the earliest seal of its revision is not the proposal's: a hide of its author is its own, and a hide of the proposal's author does
/// not read it as the revision.
pub fn earliest_seals(sealed: &[(u32, String)]) -> BTreeMap<u32, &str> {
    let mut out = BTreeMap::new();
    for (revision, block) in sealed {
        out.entry(*revision).or_insert(block.as_str());
    }
    out
}

/// The item a comment on a proposal is.
pub fn comment_item(comment: &CommentId) -> HiddenItem {
    HiddenItem {
        kind: HiddenItemKind::ProposalComment,
        id: comment.to_string(),
        reference: None,
    }
}

/// The item a comment in a claim's thread is.
pub fn claim_comment_item(comment: &CommentId) -> HiddenItem {
    HiddenItem {
        kind: HiddenItemKind::ClaimComment,
        id: comment.to_string(),
        reference: None,
    }
}

/// What is hidden, read from the moderation records.
#[derive(Clone)]
pub struct Tombstones {
    governance: Arc<dyn GovernanceStore>,
    acceptances: Arc<dyn AcceptanceStore>,
    /// What permanent removals removed (RFC 013 D-8). **Always given** (RM-M14): a reader that is not told cannot say *removed*, and
    /// a tombstone that does not would let a hide a removal removed be taken back.
    removals: Arc<dyn RemovalStore>,
}

impl std::fmt::Debug for Tombstones {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Tombstones")
    }
}

impl Tombstones {
    /// Over the moderation records, the acceptance records that say which block a proposal's revision became, and what permanent
    /// removals removed (RFC 013 D-8): a mark of a hide that a removal removed says so, with the date.
    pub fn new(
        governance: Arc<dyn GovernanceStore>,
        acceptances: Arc<dyn AcceptanceStore>,
        removals: Arc<dyn RemovalStore>,
    ) -> Self {
        Tombstones {
            governance,
            acceptances,
            removals,
        }
    }

    /// The hides a removal removed from `wiki`, each with when. **A store that cannot answer is an error**, as for every other record here.
    fn removed_hides(&self, wiki: &WikiId) -> Result<BTreeMap<String, i64>, Unreadable> {
        Ok(self.removals.removed_hides(wiki)?)
    }

    /// `hidden` with the time of the removal on each mark a removal removed. Asked only when something is hidden: an item with no hide
    /// costs no query.
    fn stamp(&self, wiki: &WikiId, hidden: Hidden) -> Result<Hidden, Unreadable> {
        if !hidden.is_hidden() {
            return Ok(hidden);
        }
        Ok(hidden.stamped(&self.removed_hides(wiki)?))
    }

    /// **When a permanent removal removed what the hiding act `act` hid**, if one did (RFC 013 D-8): such a hiding is not restored, and an
    /// appeal against it is closed.
    pub fn removed_at(
        &self,
        wiki: &WikiId,
        act: &inklkunn_store::TombstoneActId,
    ) -> Result<Option<i64>, Unreadable> {
        Ok(self.removed_hides(wiki)?.get(act.as_str()).copied())
    }

    fn of_item(&self, wiki: &WikiId, item: &HiddenItem) -> Result<Hidden, Unreadable> {
        let events = self.governance.tombstone_events_of(wiki, item)?;
        self.stamp(wiki, Hidden::of_events(&events))
    }

    /// The block the proposal's revision `seq` was sealed as, when it was accepted.
    pub fn accepted_block(
        &self,
        proposal: &ProposalId,
        seq: u32,
    ) -> Result<Option<String>, Unreadable> {
        let sealed: Vec<(u32, String)> = self
            .acceptances
            .acceptances_of(proposal, seq)?
            .into_iter()
            .filter_map(|entry| match entry.result?.outcome {
                AcceptanceOutcome::Sealed { block_id, .. } => Some((seq, block_id)),
                AcceptanceOutcome::Failed { .. } => None,
            })
            .collect();
        Ok(earliest_seals(&sealed).get(&seq).map(|b| (*b).to_owned()))
    }

    /// **Where a hide of this proposal revision is recorded**: on the page revision when the revision was accepted (one
    /// content, one record), else on the proposal's revision.
    pub fn item_of_revision(
        &self,
        proposal: &ProposalId,
        seq: u32,
    ) -> Result<HiddenItem, Unreadable> {
        Ok(match self.accepted_block(proposal, seq)? {
            Some(block) => page_item(&block),
            None => revision_item(proposal, seq),
        })
    }

    /// What is hidden of the change `block` (a page revision): its content, its summary, its author.
    pub fn page_revision(&self, wiki: &WikiId, block: &str) -> Result<Hidden, Unreadable> {
        self.of_change(wiki, block)
    }

    /// Every hiding of the change **but the hides of single files**, whatever its reference: the content is hidden per page (the
    /// reference is the page's repository path, which the export reads), the summary and the author for the change as a whole. A hiding
    /// of any page's content hides the change's content from every surface (a surface cannot tell the pages apart without reading them).
    ///
    /// **A hide of one file** (a record whose reference is under `attachments/`, RFC 011 D-6) **is not the change's content**: an import
    /// is one change holding every page and every file, and one image's takedown must not blank the pages and the diffs of the rest. It is
    /// asked of its own path ([`Tombstones::content_hidden_at`]).
    pub fn of_change(&self, wiki: &WikiId, block: &str) -> Result<Hidden, Unreadable> {
        let events = self.change_events(wiki, block)?;
        // An unhide follows its hide in the same item (same reference); the chains are read together.
        self.stamp(wiki, change_hidden(&events))
    }

    /// Every record of the change's hides and unhides, of every reference, oldest first.
    fn change_events(&self, wiki: &WikiId, block: &str) -> Result<Vec<TombstoneEvent>, Unreadable> {
        Ok(self
            .governance
            .tombstone_events_of_id(wiki, HiddenItemKind::PageRevision, block)?)
    }

    /// **Is the content of the file at `path` of the change `block` hidden now, and by which hiding?** What the one reader of a file asks
    /// (`ReadService::file_at_checked`'s authorship): [`Tombstones::content_hidden`] for a path that is not under
    /// `attachments/` (for which the hides of single files are no hide); for a path under it, that **and** the hides whose reference is
    /// this very path. So a hide of one file hides that file and nothing else the change wrote, and a hide of the change, or of a page of
    /// it, hides every file it wrote, as it always did.
    pub fn content_hidden_at(
        &self,
        wiki: &WikiId,
        block: &str,
        proposal: Option<&str>,
        path: &str,
    ) -> Result<Option<Mark>, Unreadable> {
        Ok(self
            .change_records(wiki, block, proposal)?
            .content_hidden(path))
    }

    /// **The files (and sidecars) under `attachments/` that have a hide of one file in force now**, by repository path: what an import asks
    /// before it writes into a wiki (RFC 011 D-6), because the hide is bound to the change that last wrote a path and a rewrite would undo
    /// it. Asked of the records alone, whether the file is still there or not. A wiki with more changes hidden than
    /// [`inklkunn_store::MAX_HIDDEN_IDS`] is an error, never a partial list.
    pub fn hidden_file_paths(&self, wiki: &WikiId) -> Result<Vec<String>, Unreadable> {
        let limit = inklkunn_store::MAX_HIDDEN_IDS;
        let ids = self.governance.hidden_ids(
            wiki,
            HiddenItemKind::PageRevision,
            HiddenPart::Content,
            limit.saturating_add(1),
        )?;
        if ids.len() > limit {
            return Err(Unreadable(format!(
                "more than {limit} changes have had their content hidden"
            )));
        }
        let mut paths: Vec<String> = Vec::new();
        for id in ids {
            let events = self.change_events(wiki, &id)?;
            for reference in events
                .iter()
                .filter_map(|e| e.item.reference.as_deref())
                .filter(|r| is_file_path(r))
            {
                if !paths.iter().any(|p| p == reference)
                    && Hidden::of_events_where(&events, |hide| {
                        hide.item.reference.as_deref() == Some(reference)
                    })
                    .content()
                    .is_some()
                {
                    paths.push(reference.to_owned());
                }
            }
        }
        paths.sort();
        Ok(paths)
    }

    /// **Everything moderation records of one change, read once**: the records of its hides and unhides, and what they say of the change
    /// as a whole ([`Tombstones::of_change_from`]). A reader of many paths of the change asks it once and then each path in memory
    /// ([`ChangeRecords::content_hidden`]), instead of one query for each path.
    pub fn change_records(
        &self,
        wiki: &WikiId,
        block: &str,
        proposal: Option<&str>,
    ) -> Result<ChangeRecords, Unreadable> {
        let events = self.change_events(wiki, block)?;
        let whole = self.of_change_from_events(wiki, block, proposal, &events)?;
        // Read once for the change: the marks of a file's own hide are stamped from it, in memory, whatever number of paths are asked.
        let removed = if events.is_empty() {
            BTreeMap::new()
        } else {
            self.removed_hides(wiki)?
        };
        Ok(ChangeRecords {
            events,
            whole,
            removed,
        })
    }

    /// **Is the content of the change `block` hidden now, and by which hiding?** The one place that says it (handoff G-T4,
    /// correction J-5): [`Tombstones::of_change_from`], which counts the hides of the page revision **and** a hide of the content
    /// of the proposal revision that was sealed as it, so that every surface and the one reader of a page's text at a block
    /// ([`crate::read::ReadService::text_at`]) agree. `proposal` is the one the change's message names. A lookup of one change:
    /// its cost is the change's own records, whatever number of changes are hidden.
    pub fn content_hidden(
        &self,
        wiki: &WikiId,
        block: &str,
        proposal: Option<&str>,
    ) -> Result<Option<Mark>, Unreadable> {
        Ok(self
            .of_change_from(wiki, block, proposal)?
            .content()
            .cloned())
    }

    /// **The newest hiding of a content in force in the wiki**, if there is one: `None` means nothing is hidden and no reader needs
    /// to ask more (one query, whatever the history). Not the answer for any one change ([`Tombstones::content_hidden`] is). **A hide
    /// that records no category is a hide** (correction L-8): its mark is the generic one ([`Mark::of`]), never *nothing hidden*.
    pub fn content_hide_in_force(&self, wiki: &WikiId) -> Result<Option<Mark>, Unreadable> {
        let Some(mark) = self
            .governance
            .content_hide_in_force(wiki)?
            .as_ref()
            .and_then(Mark::of)
        else {
            return Ok(None);
        };
        Ok(self
            .stamp(wiki, Hidden::from_marks([mark]))?
            .marks()
            .first()
            .cloned())
    }

    /// **The newest event of the wiki's moderation log**, of any kind (a hide, an unhide, a decision of an appeal): a token that
    /// changes whenever what is hidden can, and only then, because the log is append-only and what is hidden is a function of it.
    /// What a reader that holds an answer about what is hidden keys it by, so that it is never served after a hide or an unhide
    /// (correction L-10). One indexed query.
    pub fn newest_event(&self, wiki: &WikiId) -> Result<Option<String>, Unreadable> {
        Ok(self
            .governance
            .tombstone_log(wiki, None, 1)?
            .into_iter()
            .next()
            .map(|event| event.id.to_string()))
    }

    /// **What is hidden of the change `block`, as the surfaces of a page change read it**: [`Tombstones::of_change`], and the hides of
    /// every revision of the proposal the change came from, which the message names (`proposal`, a text as the message gives it, and
    /// a name the wiki has no proposal by adds nothing). A proposal's revisions are one proposal and one person's:
    ///
    /// - **the author** hidden on *any* revision hides the name on the change (the proposer's name is the one name of the
    ///   proposal, however many revisions it had before the one that was sealed);
    /// - **the content and the summary** are those of the revision that was *sealed*, and it is read as the page revision it
    ///   became ([`Tombstones::item_of_revision`]): the content of an earlier revision, which was not what the change wrote, hides
    ///   nothing of the change, and neither does its summary.
    pub fn of_change_from(
        &self,
        wiki: &WikiId,
        block: &str,
        proposal: Option<&str>,
    ) -> Result<Hidden, Unreadable> {
        let events = self.change_events(wiki, block)?;
        self.of_change_from_events(wiki, block, proposal, &events)
    }

    /// [`Tombstones::of_change_from`] over the change's own records, already read.
    fn of_change_from_events(
        &self,
        wiki: &WikiId,
        block: &str,
        proposal: Option<&str>,
        change: &[TombstoneEvent],
    ) -> Result<Hidden, Unreadable> {
        let mut hidden = change_hidden(change);
        let Some(proposal) = proposal.and_then(ProposalId::parse) else {
            return self.stamp(wiki, hidden);
        };
        let events = self.governance.tombstone_events_of_id(
            wiki,
            HiddenItemKind::ProposalRevision,
            proposal.as_str(),
        )?;
        let mut seqs: Vec<&str> = Vec::new();
        for event in &events {
            if let Some(seq) = event.item.reference.as_deref()
                && !seqs.contains(&seq)
            {
                seqs.push(seq);
            }
        }
        for seq in seqs {
            let of_seq: Vec<_> = events
                .iter()
                .filter(|e| e.item.reference.as_deref() == Some(seq))
                .cloned()
                .collect();
            let revision = Hidden::of_events(&of_seq);
            let sealed = match seq.parse::<u32>() {
                Ok(n) => self.accepted_block(&proposal, n)?.as_deref() == Some(block),
                Err(_) => false,
            };
            if sealed {
                // A hide made before the acceptance, on the revision that was sealed, is the content that was written.
                hidden = hidden.with(revision);
            } else if let Some(mark) = revision.author() {
                hidden = hidden.with(Hidden::from_marks([Mark {
                    parts: HiddenParts {
                        content: false,
                        summary: false,
                        author: true,
                    },
                    ..mark.clone()
                }]));
            }
        }
        // **The proposer is the proposal's, whichever change of it is read** (RM-U2): the author hidden on the change a revision was
        // sealed as (read as that revision: the earliest seal, [`earliest_seals`]) is the proposal's, so it hides the name on every other
        // change the proposal was sealed as too, as it hides it on the proposal's page ([`Tombstones::proposal`]). The hide of a change
        // that is not the earliest seal of its revision is that change's own, and is not read here.
        let sealed = self.removals.blocks_of_proposal(wiki, &proposal)?;
        for other in earliest_seals(&sealed).into_values() {
            if other != block
                && let Some(mark) = self.of_change(wiki, other)?.author()
            {
                hidden = hidden.with(Hidden::from_marks([Mark {
                    parts: HiddenParts {
                        content: false,
                        summary: false,
                        author: true,
                    },
                    ..mark.clone()
                }]));
            }
        }
        self.stamp(wiki, hidden)
    }

    /// **The changes of the wiki whose summary is hidden now**, each with the mark of the hiding that covers it. What a rollback that
    /// quoted a summary is read against (H-7): a surface that prints a summary asks whether it is one of these.
    pub fn summary_hidden_revisions(
        &self,
        wiki: &WikiId,
    ) -> Result<Vec<(String, Mark)>, Unreadable> {
        let limit = inklkunn_store::MAX_HIDDEN_IDS;
        let ids = self.governance.hidden_ids(
            wiki,
            HiddenItemKind::PageRevision,
            HiddenPart::Summary,
            limit.saturating_add(1),
        )?;
        if ids.len() > limit {
            return Err(Unreadable(format!(
                "more than {limit} changes have had their summary hidden"
            )));
        }
        let mut out = Vec::new();
        for id in ids {
            if let Some(mark) = self.of_change(wiki, &id)?.summary().cloned() {
                out.push((id, mark));
            }
        }
        Ok(out)
    }

    /// What is hidden of revision `seq` of the proposal: what is recorded on it, and, when it was accepted, what is recorded
    /// on the page revision it became.
    pub fn proposal_revision(
        &self,
        wiki: &WikiId,
        proposal: &ProposalId,
        seq: u32,
    ) -> Result<Hidden, Unreadable> {
        let accepted = self.accepted_block(proposal, seq)?;
        let (own, page) = items_of_revision(proposal, seq, accepted.as_deref());
        let own = self.of_item(wiki, &own)?;
        match page {
            Some(page) => Ok(own.with(self.page_revision(wiki, &page.id)?)),
            None => Ok(own),
        }
    }

    /// What is hidden of a comment on a proposal.
    pub fn proposal_comment(&self, wiki: &WikiId, id: &CommentId) -> Result<Hidden, Unreadable> {
        self.of_item(wiki, &comment_item(id))
    }

    /// What is hidden of a comment in a claim's thread.
    pub fn claim_comment(&self, wiki: &WikiId, id: &CommentId) -> Result<Hidden, Unreadable> {
        self.of_item(wiki, &claim_comment_item(id))
    }

    /// What is hidden of the proposal **wherever it is named**: its author when the author of any of its `latest` revisions is
    /// hidden (a proposal has one author, so one hidden author hides the name everywhere), and its summary when the latest
    /// revision's summary is hidden (the store keeps the summary of the latest revision only).
    pub fn proposal(
        &self,
        wiki: &WikiId,
        proposal: &ProposalId,
        latest: u32,
    ) -> Result<ProposalHidden, Unreadable> {
        let mut out = ProposalHidden::default();
        for seq in 1..=latest {
            let hidden = self.proposal_revision(wiki, proposal, seq)?;
            if let Some(mark) = hidden.author() {
                out.author = Some(mark.clone());
            }
            if seq == latest
                && let Some(mark) = hidden.summary()
            {
                out.summary = Some(mark.clone());
            }
        }
        Ok(out)
    }
}
