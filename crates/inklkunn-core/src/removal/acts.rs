//! The hide acts in force (RFC 013 D-1): the unit of a removal is **the act**, whole, never an event of it and never a part
//! of it. One act writes several events (a content record per path, one for summary and author), and an appeal's overturn
//! reverses the act whole; removing part of an act would leave the rest reversible by an appeal that no longer has its remedy.

use std::collections::BTreeSet;

use inklkunn_store::{
    AppealState, AppealedAction, AppealedKind, GovernanceStore, HiddenItemKind, HiddenParts,
    ReasonCategory, StoreError, TombstoneAct, TombstoneActId, TombstoneEvent, WikiId,
};

/// The most events one page of the moderation log gives ([`inklkunn_store::governance::MAX_PAGE`]).
const PAGE: usize = 200;

/// One act of the moderation log: its hide events, oldest first, and which of them an unhide has ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HideAct {
    /// The act's id.
    pub id: TombstoneActId,
    /// Its hide events, oldest first.
    pub events: Vec<TombstoneEvent>,
    /// The ids of the hide events some unhide ended.
    pub unhidden: BTreeSet<String>,
}

impl HideAct {
    /// The hide events no unhide has ended.
    pub fn in_force(&self) -> impl Iterator<Item = &TombstoneEvent> {
        self.events
            .iter()
            .filter(|e| !self.unhidden.contains(e.id.as_str()))
    }

    /// Does any hide of the act stand?
    pub fn is_in_force(&self) -> bool {
        self.in_force().next().is_some()
    }

    /// The parts the standing hides cover.
    pub fn parts(&self) -> HiddenParts {
        self.in_force()
            .fold(HiddenParts::default(), |all, e| HiddenParts {
                content: all.content || e.parts.content,
                summary: all.summary || e.parts.summary,
                author: all.author || e.parts.author,
            })
    }

    /// When the act was made (the same for every event of it).
    pub fn at(&self) -> i64 {
        self.events.first().map_or(0, |e| e.at)
    }
}

/// Every act of the wiki's moderation log that has a hide, oldest first. An act whose every hide an unhide has ended is
/// listed too, with nothing in force: the plan names it and says there is nothing to remove.
pub fn hide_acts(gov: &dyn GovernanceStore, wiki: &WikiId) -> Result<Vec<HideAct>, StoreError> {
    let mut events: Vec<TombstoneEvent> = Vec::new();
    let mut before = None;
    loop {
        let page = gov.tombstone_log(wiki, before.as_ref(), PAGE)?;
        let more = page.len() >= PAGE;
        before = page.last().map(|e| e.id.clone());
        events.extend(page);
        if !more || before.is_none() {
            break;
        }
    }
    // The log is newest first; an act is read oldest first.
    events.reverse();
    let ended: BTreeSet<String> = events
        .iter()
        .filter(|e| e.act == TombstoneAct::Unhide)
        .filter_map(|e| e.of_event.as_ref().map(|id| id.as_str().to_owned()))
        .collect();
    let mut acts: Vec<HideAct> = Vec::new();
    for event in events {
        if event.act != TombstoneAct::Hide {
            continue;
        }
        match acts.iter_mut().find(|a| a.id == event.act_id) {
            Some(act) => act.events.push(event),
            None => acts.push(HideAct {
                id: event.act_id.clone(),
                events: vec![event],
                unhidden: BTreeSet::new(),
            }),
        }
    }
    for act in &mut acts {
        act.unhidden = act
            .events
            .iter()
            .filter(|e| ended.contains(e.id.as_str()))
            .map(|e| e.id.as_str().to_owned())
            .collect();
    }
    Ok(acts)
}

/// How an act stands with the appeals made against it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppealStanding {
    /// No appeal was made.
    None,
    /// An appeal against one of its hides is open: an overturn would undo the act, so it is not removed (D-1).
    Open,
    /// Every appeal was decided and the act stands.
    Upheld,
}

impl AppealStanding {
    /// The word the list prints.
    pub const fn word(self) -> &'static str {
        match self {
            AppealStanding::None => "none",
            AppealStanding::Open => "open",
            AppealStanding::Upheld => "decided, the act stands",
        }
    }
}

/// The appeals against the act's standing hides.
pub fn appeal_standing(
    gov: &dyn GovernanceStore,
    wiki: &WikiId,
    act: &HideAct,
) -> Result<AppealStanding, StoreError> {
    let mut standing = AppealStanding::None;
    for event in act.in_force() {
        let action = AppealedAction {
            kind: AppealedKind::Tombstone,
            id: event.id.as_str().to_owned(),
        };
        for appeal in gov.appeals_about(wiki, &action)? {
            match appeal.state {
                AppealState::Open => return Ok(AppealStanding::Open),
                AppealState::Upheld(_) | AppealState::Overturned(..) => {
                    standing = AppealStanding::Upheld;
                }
            }
        }
    }
    Ok(standing)
}

/// One line of `inklkunn wiki remove <wiki> --list`: **never a content, a path or a name** (D-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActRow {
    /// The act's id: what `--act` takes.
    pub act: TombstoneActId,
    /// What kind of item the act hid (the first of its hides).
    pub kind: HiddenItemKind,
    /// The item's id: a change's block id, a comment's id or a proposal's id, which the web log links to.
    pub item: String,
    /// How many standing hides the act has.
    pub hides: usize,
    /// The parts the standing hides cover.
    pub parts: HiddenParts,
    /// Why, in the closed set of six.
    pub category: ReasonCategory,
    /// When (Unix seconds).
    pub at: i64,
    /// The appeals.
    pub appeal: AppealStanding,
}

/// The acts in force, as the list prints them, oldest first.
pub fn list_acts(gov: &dyn GovernanceStore, wiki: &WikiId) -> Result<Vec<ActRow>, StoreError> {
    let mut rows = Vec::new();
    for act in hide_acts(gov, wiki)? {
        let Some(first) = act.in_force().next() else {
            continue;
        };
        let (kind, item, category) = (
            first.item.kind,
            first.item.id.clone(),
            first.category.unwrap_or(ReasonCategory::Other),
        );
        rows.push(ActRow {
            act: act.id.clone(),
            kind,
            item,
            hides: act.in_force().count(),
            parts: act.parts(),
            category,
            at: act.at(),
            appeal: appeal_standing(gov, wiki, &act)?,
        });
    }
    Ok(rows)
}
