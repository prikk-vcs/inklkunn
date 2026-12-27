//! The in-memory proposal records: the reference the SQLite store must agree with.

use std::collections::HashMap;
use std::sync::{MutexGuard, PoisonError};

use crate::proposal::{
    CommentRecord, DecisionKind, DecisionRecord, ProposalChange, ProposalEvent, ProposalEventKind,
    ProposalFilter, ProposalOp, ProposalRecord, ProposalState, ProposalStore, ProposalTransition,
    RevisionContent, RevisionFlags, RevisionRecord, held_shape,
};
use crate::record::{AcceptanceId, AccountId, Author, CommentId, DecisionId, ProposalId, WikiId};
use crate::review::{ClaimOutcome, ClaimReview};
use crate::{Result, StoreError};

use super::MemoryStore;

/// Everything proposal-shaped, behind one lock so that a check and the change that follows it are one step.
#[derive(Debug, Default)]
pub(super) struct Proposals {
    proposals: Vec<ProposalRecord>,
    drafts: HashMap<ProposalId, RevisionContent>,
    revisions: Vec<RevisionRecord>,
    transitions: Vec<ProposalTransition>,
    comments: Vec<CommentRecord>,
    decisions: Vec<DecisionRecord>,
    /// The block each rollback proposal undoes.
    rollbacks: HashMap<ProposalId, String>,
    /// The change each reconfirm proposal re-confirms.
    pub(super) reconfirms: HashMap<ProposalId, AcceptanceId>,
    /// The claims each request-changes decision's revision touched.
    pub(super) decision_claims: HashMap<DecisionId, Vec<String>>,
}

impl Proposals {
    /// **One step of a proposal, with its log entry**: [`ProposalStore::change_proposal`] under the proposals' lock, and what an
    /// overturned appeal writes in the one step of its decision (A-1). Every check comes before the first write, so a refused
    /// step changes nothing. `actor_known` is whether the actor is an account.
    pub(super) fn apply(
        &mut self,
        change: &ProposalChange,
        actor_known: bool,
    ) -> Result<ProposalRecord> {
        let t = &change.transition;
        if self.find(&t.proposal).is_none() {
            return Err(StoreError::NotFound);
        }
        if !actor_known {
            return Err(StoreError::AccountNotFound);
        }
        let Some(current) = self.find(&t.proposal) else {
            return Err(StoreError::NotFound);
        };
        if Some(current.state) != t.from {
            return Err(StoreError::StateChanged);
        }
        if let Some(r) = &change.revision
            && (r.proposal != t.proposal || r.seq != self.latest_revision(&t.proposal) + 1)
        {
            return Err(StoreError::StateChanged);
        }
        if let Some(by) = &change.superseded_by
            && self.find(by).is_none()
        {
            return Err(StoreError::NotFound);
        }
        if let Some(r) = &change.revision {
            self.revisions.push(r.clone());
        }
        if t.op == ProposalOp::Submit {
            self.drafts.remove(&t.proposal);
        }
        self.transitions.push(t.clone());
        let Some(p) = self.proposals.iter_mut().find(|p| p.id == t.proposal) else {
            return Err(StoreError::NotFound);
        };
        if let Some((summary, sources)) = &change.text {
            p.summary.clone_from(summary);
            p.sources.clone_from(sources);
        }
        p.state = t.to;
        p.updated_at = t.at;
        if t.op == ProposalOp::Submit {
            p.submitted_at.get_or_insert(t.at);
        }
        if !t.to.is_open() {
            p.closed_at = Some(t.at);
        } else if t.op == ProposalOp::Reopen {
            // A proposal brought back is not closed any more.
            p.closed_at = None;
        }
        if change.superseded_by.is_some() {
            p.superseded_by.clone_from(&change.superseded_by);
        }
        Ok(p.clone())
    }

    /// The wiki of the proposal.
    pub(super) fn wiki_of(&self, id: &ProposalId) -> Option<WikiId> {
        self.find(id).map(|p| p.wiki.clone())
    }

    /// Is the proposal-log position `seq` (in decimal) a step of this proposal?
    pub(super) fn is_step_of(&self, seq: &str, proposal: &ProposalId) -> bool {
        seq.parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|index| self.transitions.get(index))
            .is_some_and(|t| t.proposal == *proposal)
    }

    /// The position in the proposal log (from 1) of the last step written.
    pub(super) fn last_position(&self) -> usize {
        self.transitions.len()
    }

    fn find(&self, id: &ProposalId) -> Option<&ProposalRecord> {
        self.proposals.iter().find(|p| p.id == *id)
    }

    fn latest_revision(&self, id: &ProposalId) -> u32 {
        self.revisions
            .iter()
            .filter(|r| r.proposal == *id)
            .map(|r| r.seq)
            .max()
            .unwrap_or(0)
    }

    /// The proposal, if `viewer` may see it.
    fn visible(&self, id: &ProposalId, viewer: Option<&AccountId>) -> Option<&ProposalRecord> {
        self.find(id).filter(|p| can_see(p, viewer))
    }
}

/// A never-submitted proposal is its author's alone.
fn can_see(p: &ProposalRecord, viewer: Option<&AccountId>) -> bool {
    p.submitted_at.is_some() || p.author.is_viewer(viewer)
}

impl MemoryStore {
    pub(super) fn proposals_lock(&self) -> MutexGuard<'_, Proposals> {
        self.proposals
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The wiki of the proposal whose transition is at position `seq` in the proposal log (from 1, in the order written, as
    /// `proposal_transitions.seq` counts them), if there is one.
    pub(super) fn transition_wiki(&self, seq: i64) -> Option<WikiId> {
        let p = self.proposals_lock();
        let index = usize::try_from(seq).ok()?.checked_sub(1)?;
        let proposal = &p.transitions.get(index)?.proposal;
        p.find(proposal).map(|p| p.wiki.clone())
    }

    pub(super) fn wiki_exists(&self, wiki: &WikiId) -> bool {
        self.records
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|r| r.id == *wiki)
    }
}

impl MemoryStore {
    fn create_with(
        &self,
        proposal: &ProposalRecord,
        draft: &RevisionContent,
        created: &ProposalTransition,
        undoes: Option<&str>,
        reconfirms: Option<&AcceptanceId>,
        sent: Option<(&RevisionRecord, &ProposalTransition)>,
    ) -> Result<()> {
        // The SQLite store's foreign keys, checked in the same order: the wiki, then the accounts.
        if !self.wiki_exists(&proposal.wiki) {
            return Err(StoreError::NotFound);
        }
        if !proposal
            .author
            .account()
            .is_some_and(|a| self.has_account(a))
            || !created.actor.account().is_some_and(|a| self.has_account(a))
        {
            return Err(StoreError::AccountNotFound);
        }
        // A sealed change of this proposal's wiki, or nothing (the SQLite store's check, made before the lock).
        if let Some(change) = reconfirms
            && self.sealed_change_wiki(change).as_ref() != Some(&proposal.wiki)
        {
            return Err(StoreError::NotFound);
        }
        let mut d = self.proposals_lock();
        if d.find(&proposal.id).is_some() {
            return Err(StoreError::IdTaken(proposal.id.to_string()));
        }
        if let Some(change) = reconfirms {
            // At most one proposal that re-confirms a change is open (the SQLite store's trigger).
            let open = d
                .reconfirms
                .iter()
                .filter(|(_, c)| *c == change)
                .any(|(id, _)| d.find(id).is_some_and(|p| p.state.is_open()));
            if open {
                return Err(StoreError::AlreadyRecorded);
            }
            d.reconfirms.insert(proposal.id.clone(), change.clone());
        }
        d.proposals.push(proposal.clone());
        d.transitions.push(created.clone());
        match sent {
            // Made held for review: the working copy is revision 1 and there is no draft (the SQLite store's one
            // transaction), the submission its second step.
            Some((revision, step)) => {
                d.revisions.push(revision.clone());
                d.transitions.push(step.clone());
            }
            None => {
                d.drafts.insert(proposal.id.clone(), draft.clone());
            }
        }
        if let Some(undoes) = undoes {
            d.rollbacks.insert(proposal.id.clone(), undoes.to_owned());
        }
        Ok(())
    }
}

impl MemoryStore {
    /// Add a decision and the claims it touches, together (the SQLite store's one transaction).
    fn add_decision_with(&self, decision: &DecisionRecord, claims: &[String]) -> Result<()> {
        crate::governance::check_block(decision.policy_block.as_deref())?;
        crate::review::check_claims(claims.iter().map(String::as_str))?;
        if !claims.is_empty() && decision.kind != DecisionKind::RequestChanges {
            return Err(StoreError::Backend(
                "only a request for changes records the claims it touches".to_owned(),
            ));
        }
        if !self.has_account(&decision.reviewer) {
            if self.proposals_lock().find(&decision.proposal).is_none() {
                return Err(StoreError::NotFound);
            }
            return Err(StoreError::AccountNotFound);
        }
        let mut d = self.proposals_lock();
        let Some(p) = d.find(&decision.proposal) else {
            return Err(StoreError::NotFound);
        };
        if p.state != ProposalState::HeldForReview
            || decision.revision != d.latest_revision(&decision.proposal)
        {
            return Err(StoreError::StateChanged);
        }
        if d.decisions.iter().any(|x| {
            x.id == decision.id
                || (x.proposal == decision.proposal
                    && x.revision == decision.revision
                    && x.reviewer == decision.reviewer)
        }) {
            return Err(StoreError::AlreadyRecorded);
        }
        d.decisions.push(decision.clone());
        if !claims.is_empty() {
            d.decision_claims
                .insert(decision.id.clone(), claims.to_vec());
        }
        Ok(())
    }
}

impl ProposalStore for MemoryStore {
    fn create_proposal(
        &self,
        proposal: &ProposalRecord,
        draft: &RevisionContent,
        created: &ProposalTransition,
    ) -> Result<()> {
        self.create_with(proposal, draft, created, None, None, None)
    }

    fn create_rollback_proposal(
        &self,
        proposal: &ProposalRecord,
        draft: &RevisionContent,
        created: &ProposalTransition,
        undoes: &str,
    ) -> Result<()> {
        // The SQLite store's check, so that both refuse the same thing.
        if undoes.len() != 64
            || !undoes
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            return Err(StoreError::Backend(
                "a rollback names the block it undoes by its 64-digit id".to_owned(),
            ));
        }
        self.create_with(proposal, draft, created, Some(undoes), None, None)
    }

    fn create_held_reconfirm_proposal(
        &self,
        proposal: &ProposalRecord,
        created: &ProposalTransition,
        sent: &ProposalChange,
        change: &AcceptanceId,
    ) -> Result<()> {
        let revision = held_shape(proposal, created, sent)?;
        self.create_with(
            proposal,
            &revision.content,
            created,
            None,
            Some(change),
            Some((revision, &sent.transition)),
        )
    }

    fn create_held_proposal(
        &self,
        proposal: &ProposalRecord,
        created: &ProposalTransition,
        sent: &ProposalChange,
    ) -> Result<()> {
        let revision = held_shape(proposal, created, sent)?;
        self.create_with(
            proposal,
            &revision.content,
            created,
            None,
            None,
            Some((revision, &sent.transition)),
        )
    }

    fn reconfirm_of(
        &self,
        id: &ProposalId,
        viewer: Option<&AccountId>,
    ) -> Result<Option<AcceptanceId>> {
        let d = self.proposals_lock();
        Ok(d.visible(id, viewer)
            .and_then(|p| d.reconfirms.get(&p.id).cloned()))
    }

    fn reconfirmations_of(
        &self,
        change: &AcceptanceId,
        viewer: Option<&AccountId>,
    ) -> Result<Vec<ProposalId>> {
        let d = self.proposals_lock();
        Ok(d.proposals
            .iter()
            .filter(|p| can_see(p, viewer) && d.reconfirms.get(&p.id) == Some(change))
            .map(|p| p.id.clone())
            .collect())
    }

    fn record_claim_reviews(
        &self,
        acceptance: &AcceptanceId,
        outcomes: &[ClaimOutcome],
    ) -> Result<()> {
        self.claim_reviews_write(acceptance, outcomes)
    }

    fn record_reconfirmations(
        &self,
        by: &AcceptanceId,
        change: &AcceptanceId,
        claims: &[String],
    ) -> Result<()> {
        self.reconfirmations_write(by, change, claims)
    }

    fn claim_reviews_of(&self, change: &AcceptanceId) -> Result<Vec<ClaimReview>> {
        Ok(self.claim_reviews_read(|a| a.id == *change))
    }

    fn claim_reviews(&self, wiki: &WikiId) -> Result<Vec<ClaimReview>> {
        Ok(self.claim_reviews_read(|a| a.wiki == *wiki))
    }

    fn touching_decisions(&self, wiki: &WikiId) -> Result<Vec<DecisionId>> {
        let d = self.proposals_lock();
        Ok(d.decisions
            .iter()
            .filter(|x| {
                d.decision_claims.get(&x.id).is_some_and(|c| !c.is_empty())
                    && d.find(&x.proposal)
                        .is_some_and(|p| p.wiki == *wiki && p.submitted_at.is_some())
            })
            .map(|x| x.id.clone())
            .collect())
    }

    fn add_decision_touching(&self, decision: &DecisionRecord, claims: &[String]) -> Result<()> {
        self.add_decision_with(decision, claims)
    }

    fn rollback_of(&self, id: &ProposalId, viewer: Option<&AccountId>) -> Result<Option<String>> {
        let d = self.proposals_lock();
        Ok(d.visible(id, viewer)
            .and_then(|p| d.rollbacks.get(&p.id).cloned()))
    }

    fn revision_flags(&self, ids: &[ProposalId]) -> Result<Vec<(ProposalId, RevisionFlags)>> {
        let d = self.proposals_lock();
        Ok(ids
            .iter()
            .filter_map(|id| {
                d.revisions
                    .iter()
                    .filter(|r| r.proposal == *id)
                    .max_by_key(|r| r.seq)
                    .map(|r| {
                        (
                            id.clone(),
                            RevisionFlags {
                                minor: r.content.minor,
                                automated: r.content.automated,
                            },
                        )
                    })
            })
            .collect())
    }

    fn proposal(
        &self,
        id: &ProposalId,
        viewer: Option<&AccountId>,
    ) -> Result<Option<ProposalRecord>> {
        Ok(self.proposals_lock().visible(id, viewer).cloned())
    }

    fn proposals(
        &self,
        wiki: &WikiId,
        filter: &ProposalFilter,
        viewer: Option<&AccountId>,
    ) -> Result<Vec<ProposalRecord>> {
        let d = self.proposals_lock();
        Ok(d.proposals
            .iter()
            .filter(|p| p.wiki == *wiki && can_see(p, viewer))
            .filter(|p| filter.states.as_ref().is_none_or(|s| s.contains(&p.state)))
            .filter(|p| filter.author.as_ref().is_none_or(|a| p.author.is(a)))
            .cloned()
            .collect())
    }

    fn proposals_sent(
        &self,
        wiki: &WikiId,
        state: Option<ProposalState>,
        after: Option<(i64, &ProposalId)>,
        limit: usize,
    ) -> Result<Vec<ProposalRecord>> {
        let d = self.proposals_lock();
        let mut sent: Vec<(i64, &ProposalRecord)> = d
            .proposals
            .iter()
            .filter(|p| p.wiki == *wiki && p.state != ProposalState::Draft)
            .filter(|p| state.is_none_or(|only| only == p.state))
            .filter_map(|p| p.submitted_at.map(|at| (at, p)))
            .filter(|(at, p)| {
                after.is_none_or(|(after_at, after_id)| {
                    (*at, p.id.as_str()) < (after_at, after_id.as_str())
                })
            })
            .collect();
        sent.sort_by_key(|(at, p)| std::cmp::Reverse((*at, p.id.as_str())));
        Ok(sent
            .into_iter()
            .take(limit)
            .map(|(_, p)| p.clone())
            .collect())
    }

    fn proposal_events(&self, wiki: &WikiId, limit: usize) -> Result<Vec<ProposalEvent>> {
        let d = self.proposals_lock();
        let mut events: Vec<(i64, &ProposalRecord, ProposalEventKind)> = Vec::new();
        for p in d
            .proposals
            .iter()
            .filter(|p| p.wiki == *wiki && p.state != ProposalState::Draft)
        {
            let Some(sent) = p.submitted_at else {
                continue;
            };
            events.push((sent, p, ProposalEventKind::Opened));
            if let (Some(closed), false) = (p.closed_at, p.state.is_open()) {
                events.push((closed, p, ProposalEventKind::Decided));
            }
        }
        // Newest first; the id breaks a tie, and of one proposal's two events at one moment the opening comes first.
        events.sort_by_key(|(at, p, kind)| {
            std::cmp::Reverse((*at, p.id.as_str(), *kind == ProposalEventKind::Opened))
        });
        Ok(events
            .into_iter()
            .take(limit)
            .map(|(at, p, kind)| ProposalEvent {
                kind,
                at,
                proposal: p.clone(),
            })
            .collect())
    }

    fn comments_after(
        &self,
        id: &ProposalId,
        viewer: Option<&AccountId>,
        after: Option<&CommentId>,
        limit: usize,
    ) -> Result<Option<Vec<CommentRecord>>> {
        let d = self.proposals_lock();
        let visible = d.visible(id, viewer).is_some();
        let mut own = d.comments.iter().filter(|c| c.proposal == *id);
        if let Some(last) = after {
            // The cursor is a comment of this proposal, or it is nothing.
            if !own.by_ref().any(|c| c.id == *last) {
                return Ok(None);
            }
        }
        if !visible {
            return Ok(Some(Vec::new()));
        }
        Ok(Some(own.take(limit).cloned().collect()))
    }

    fn draft(
        &self,
        id: &ProposalId,
        viewer: Option<&AccountId>,
    ) -> Result<Option<RevisionContent>> {
        let d = self.proposals_lock();
        // The working copy is the author's alone, whatever became of the proposal.
        let Some(p) = d.find(id).filter(|p| p.author.is_viewer(viewer)) else {
            return Ok(None);
        };
        Ok(d.drafts.get(&p.id).cloned())
    }

    fn save_draft(
        &self,
        id: &ProposalId,
        summary: &str,
        sources: &[String],
        draft: &RevisionContent,
        at: i64,
    ) -> Result<()> {
        let mut d = self.proposals_lock();
        let Some(p) = d.proposals.iter_mut().find(|p| p.id == *id) else {
            return Err(StoreError::NotFound);
        };
        if p.state != ProposalState::Draft {
            return Err(StoreError::StateChanged);
        }
        p.summary = summary.to_owned();
        p.sources = sources.to_vec();
        p.updated_at = at;
        d.drafts.insert(id.clone(), draft.clone());
        Ok(())
    }

    fn change_proposal(&self, change: &ProposalChange) -> Result<ProposalRecord> {
        // The proposal is looked for first, then the actor, as the SQLite store answers.
        if !self.proposal_exists(&change.transition.proposal) {
            return Err(StoreError::NotFound);
        }
        let known = match &change.transition.actor {
            crate::Doer::Account(id) => self.has_account(id),
            crate::Doer::Operator => true,
            crate::Doer::Removed => false,
        };
        self.proposals_lock().apply(change, known)
    }

    fn revisions(
        &self,
        id: &ProposalId,
        viewer: Option<&AccountId>,
    ) -> Result<Vec<RevisionRecord>> {
        let d = self.proposals_lock();
        if d.visible(id, viewer).is_none() {
            return Ok(Vec::new());
        }
        let mut out: Vec<RevisionRecord> = d
            .revisions
            .iter()
            .filter(|r| r.proposal == *id)
            .cloned()
            .collect();
        out.sort_by_key(|r| r.seq);
        Ok(out)
    }

    fn transitions(
        &self,
        id: &ProposalId,
        viewer: Option<&AccountId>,
    ) -> Result<Vec<ProposalTransition>> {
        let d = self.proposals_lock();
        if d.visible(id, viewer).is_none() {
            return Ok(Vec::new());
        }
        Ok(d.transitions
            .iter()
            .filter(|t| t.proposal == *id)
            .cloned()
            .collect())
    }

    fn last_transition_position(&self, id: &ProposalId) -> Result<Option<i64>> {
        let d = self.proposals_lock();
        Ok(d.transitions
            .iter()
            .rposition(|t| t.proposal == *id)
            .and_then(|at| i64::try_from(at + 1).ok()))
    }

    fn transition_at(
        &self,
        wiki: &WikiId,
        position: i64,
    ) -> Result<Option<(ProposalId, ProposalTransition)>> {
        let d = self.proposals_lock();
        let Some(index) = usize::try_from(position)
            .ok()
            .and_then(|n| n.checked_sub(1))
        else {
            return Ok(None);
        };
        Ok(d.transitions.get(index).and_then(|t| {
            d.find(&t.proposal)
                .filter(|p| p.wiki == *wiki)
                .map(|_| (t.proposal.clone(), t.clone()))
        }))
    }

    fn add_comment(&self, comment: &CommentRecord, states: &[ProposalState]) -> Result<()> {
        if !comment
            .author
            .account()
            .is_some_and(|a| self.has_account(a))
        {
            // The proposal is checked first, as the SQLite store does.
            if self.proposals_lock().find(&comment.proposal).is_none() {
                return Err(StoreError::NotFound);
            }
            return Err(StoreError::AccountNotFound);
        }
        let mut d = self.proposals_lock();
        let Some(p) = d.find(&comment.proposal) else {
            return Err(StoreError::NotFound);
        };
        if !states.contains(&p.state) || comment.revision != d.latest_revision(&comment.proposal) {
            return Err(StoreError::StateChanged);
        }
        if let Some(parent) = &comment.parent
            && !d
                .comments
                .iter()
                .any(|c| c.id == *parent && c.proposal == comment.proposal)
        {
            return Err(StoreError::NotFound);
        }
        if d.comments.iter().any(|c| c.id == comment.id) {
            return Err(StoreError::AlreadyRecorded);
        }
        d.comments.push(comment.clone());
        Ok(())
    }

    fn comments(&self, id: &ProposalId, viewer: Option<&AccountId>) -> Result<Vec<CommentRecord>> {
        let d = self.proposals_lock();
        if d.visible(id, viewer).is_none() {
            return Ok(Vec::new());
        }
        Ok(d.comments
            .iter()
            .filter(|c| c.proposal == *id)
            .cloned()
            .collect())
    }

    fn add_decision(&self, decision: &DecisionRecord) -> Result<()> {
        self.add_decision_with(decision, &[])
    }

    fn decisions(
        &self,
        id: &ProposalId,
        viewer: Option<&AccountId>,
    ) -> Result<Vec<DecisionRecord>> {
        let d = self.proposals_lock();
        if d.visible(id, viewer).is_none() {
            return Ok(Vec::new());
        }
        Ok(d.decisions
            .iter()
            .filter(|x| x.proposal == *id)
            .cloned()
            .collect())
    }

    fn wiki_decisions(&self, wiki: &WikiId) -> Result<Vec<DecisionRecord>> {
        let d = self.proposals_lock();
        Ok(d.decisions
            .iter()
            .filter(|x| {
                d.find(&x.proposal)
                    .is_some_and(|p| p.wiki == *wiki && p.submitted_at.is_some())
            })
            .cloned()
            .collect())
    }

    fn open_count(&self, wiki: &WikiId, author: &AccountId) -> Result<u64> {
        let d = self.proposals_lock();
        let n = d
            .proposals
            .iter()
            .filter(|p| p.wiki == *wiki && p.author.is(author) && p.state.is_open())
            .count();
        Ok(u64::try_from(n).unwrap_or(u64::MAX))
    }

    fn opened_since(
        &self,
        wiki: &WikiId,
        author: Option<&AccountId>,
        since: i64,
    ) -> Result<Vec<i64>> {
        let d = self.proposals_lock();
        let mut times: Vec<i64> = d
            .proposals
            .iter()
            .filter(|p| p.wiki == *wiki && p.created_at >= since)
            .filter(|p| author.is_none_or(|a| p.author.is(a)))
            .map(|p| p.created_at)
            .collect();
        times.sort_unstable();
        Ok(times)
    }

    fn submitted_since(&self, wiki: &WikiId, since: i64) -> Result<Vec<(AccountId, i64)>> {
        let d = self.proposals_lock();
        let mut sent: Vec<(AccountId, i64)> = d
            .proposals
            .iter()
            .filter(|p| p.wiki == *wiki)
            .filter_map(|p| {
                // A cleared link is nobody's: it counts for no account.
                let author = p.author.account()?.clone();
                p.submitted_at.map(|at| (author, at))
            })
            .filter(|(_, at)| *at >= since)
            .collect();
        sent.sort_by_key(|(_, at)| *at);
        Ok(sent)
    }

    fn comments_since(&self, wiki: &WikiId, author: &AccountId, since: i64) -> Result<Vec<i64>> {
        let d = self.proposals_lock();
        let mut times: Vec<i64> = d
            .comments
            .iter()
            .filter(|c| c.author.is(author) && c.created_at >= since)
            .filter(|c| d.find(&c.proposal).is_some_and(|p| p.wiki == *wiki))
            .map(|c| c.created_at)
            .collect();
        times.sort_unstable();
        Ok(times)
    }
}

impl MemoryStore {
    /// **What a permanent removal does to a comment's author link** (RFC 013 D-1), for the tests of what reads it: the comment keeps its
    /// place and its text, and its author is [`Author::Removed`]. The SQLite store does it in the removal's one transaction.
    pub fn clear_comment_author(&self, comment: &CommentId) {
        let (cleared, replies) = {
            let mut d = self.proposals_lock();
            let mut cleared = None;
            for c in &mut d.comments {
                if c.id == *comment {
                    cleared = c.author.account().cloned().map(|a| (c.proposal.clone(), a));
                    c.author = Author::Removed;
                }
            }
            let replies: Vec<CommentId> = d
                .comments
                .iter()
                .filter(|c| c.parent.as_ref() == Some(comment))
                .map(|c| c.id.clone())
                .collect();
            (cleared, replies)
        };
        // A page masks the actor of an inbox event of the proposal by the comment's mark; the event goes with it.
        if let Some((proposal, person)) = cleared {
            self.clear_event_actors(Some(&proposal), &person);
            self.drop_events_to(
                &proposal,
                &person,
                Some(&[
                    crate::InboxEventKind::Replied,
                    crate::InboxEventKind::Mentioned,
                ]),
                Some(&replies),
            );
        }
    }

    /// The same for a proposal's author, **and for every row of the item that names the person** (RM-M1): the steps of its log they made,
    /// the comments they wrote on it, and the inbox events about it with them as the actor, as the SQLite store's one transaction does.
    pub fn clear_proposal_author(&self, proposal: &ProposalId) {
        let person = {
            let mut d = self.proposals_lock();
            let person = d
                .proposals
                .iter()
                .find(|p| p.id == *proposal)
                .and_then(|p| p.author.account().cloned());
            for p in &mut d.proposals {
                if p.id == *proposal {
                    p.author = Author::Removed;
                }
            }
            if let Some(person) = &person {
                for c in &mut d.comments {
                    if c.proposal == *proposal && c.author.is(person) {
                        c.author = Author::Removed;
                    }
                }
                for t in &mut d.transitions {
                    if t.proposal == *proposal && t.actor.is(person) {
                        t.actor = crate::Doer::Removed;
                    }
                }
            }
            person
        };
        if let Some(person) = person {
            self.clear_event_actors(Some(proposal), &person);
            self.drop_events_to(proposal, &person, None, None);
            // The record of each acceptance of the proposal names the proposer (RM-O4).
            for a in &mut self.acceptances_lock().acceptances {
                if a.proposal == *proposal && a.proposer.is(&person) {
                    a.proposer = Author::Removed;
                }
            }
        }
    }
}

impl MemoryStore {
    /// Is there a proposal with this id (whoever may see it)?
    pub(super) fn proposal_exists(&self, id: &ProposalId) -> bool {
        self.proposals_lock().find(id).is_some()
    }
}

impl MemoryStore {
    /// The state of a proposal (whoever may see it).
    pub(super) fn proposal_state(&self, id: &ProposalId) -> Option<ProposalState> {
        self.proposals_lock().find(id).map(|p| p.state)
    }
}

impl MemoryStore {
    /// Is there a revision with this number in this proposal?
    pub(super) fn revision_exists(&self, id: &ProposalId, seq: u32) -> bool {
        self.proposals_lock()
            .revisions
            .iter()
            .any(|r| r.proposal == *id && r.seq == seq)
    }
}
