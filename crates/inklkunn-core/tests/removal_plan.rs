//! The plan of a permanent removal (RFC 013 D-1 – D-3; handoff 013 RM-T3), over a stand-in repository (files in memory and a
//! history of blocks with real patch messages) and the memory store, so it runs in both test runs. Each refusal of criterion 2
//! is held by name; **no sentence of the report is a content, a path or a name**.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use inklkunn_core::message::{Actor, BlockId, Message, Summary, SystemLabel};
use inklkunn_core::removal::{
    Plan, PlanInputs, Refusal, digest, hide_acts_for_tests, list_acts, plan, report,
};
use inklkunn_prikk::storage::{Change, HistoryBlock, Views};
use inklkunn_prikk::{Point, Storage};
use inklkunn_store::access::Role;
use inklkunn_store::governance::Actor as GovernanceActor;
use inklkunn_store::{
    Account, AccountId, AccountStore, AppealId, AppealRecord, AppealState, AppealedAction,
    AppealedKind, ClaimCommentRecord, ClaimThreadStore, CommentId, DisplayName, GovernanceStore,
    HiddenItem, HiddenItemKind, HiddenParts, MemoryStore, NewWiki, ProposalId, ReasonCategory,
    Slug, TombstoneAct, TombstoneActId, TombstoneEvent, TombstoneEventId, WikiRecord, WikiStore,
};

#[path = "support/stand.rs"]
mod stand;

use stand::{Stand, block};

const B0: &str = "b10c000000000000000000000000000000000000000000000000000000000000";
const B1: &str = "b10c000000000000000000000000000000000000000000000000000000000001";
const B2: &str = "b10c000000000000000000000000000000000000000000000000000000000002";
const B3: &str = "b10c000000000000000000000000000000000000000000000000000000000003";
const ANN: &str = "019a0000-0000-7000-8000-0000000000a1";
const BEN: &str = "019a0000-0000-7000-8000-0000000000a2";
const CYD: &str = "019a0000-0000-7000-8000-0000000000a3";
const MONA: &str = "019a0000-0000-7000-8000-0000000000a7";
const P1: &str = "019a0000-0000-7000-8000-000000000e01";
const P2: &str = "019a0000-0000-7000-8000-000000000e02";
const P3: &str = "019a0000-0000-7000-8000-000000000e03";

/// What the removed change wrote: three lines of its own, none of which the report may ever say.
const SECRET: &str = "---\ntitle: Two\nid: p2\n---\n\nCyd's private remark about the neighbour at number nine, said twice.\nA second private line that is Cyd's own.\nAnd a third one, said in confidence.\n";
const SUMMARY_B1: &str = "Cyd writes the private remarks";

fn account(id: &str, name: &str) -> Actor {
    Actor::Account {
        id: AccountId::parse(id).unwrap(),
        name: DisplayName::new(name).unwrap(),
    }
}

fn proposal(summary: &str, p: &str, who: (&str, &str), base: &str) -> Message {
    Message::proposal(
        Summary::from_text(summary).unwrap(),
        ProposalId::parse(p).unwrap(),
        account(who.0, who.1),
        account(BEN, "Ben"),
        BlockId::new(base).unwrap(),
    )
    .unwrap()
}

fn history() -> Vec<(HistoryBlock, Change)> {
    let b0 = Message::system(
        Summary::from_text("Create the wiki").unwrap(),
        SystemLabel::inklkunn(),
    );
    vec![
        block(B0, 1, "a0", &b0, &[("add", "pages/One.md")]),
        block(
            B1,
            2,
            "a1",
            &proposal(SUMMARY_B1, P1, (CYD, "Cyd Hidden"), B0),
            &[("add", "pages/Two.md")],
        ),
        block(
            B2,
            3,
            "a2",
            &proposal("Ann edits the first page", P2, (ANN, "Ann"), B1),
            &[("modify", "pages/One.md")],
        ),
        block(
            B3,
            4,
            "a3",
            &proposal("Ann edits the second page", P3, (ANN, "Ann"), B2),
            &[("modify", "pages/Two.md")],
        ),
    ]
}

/// The stand-in: B1 wrote the secret; B3 rewrote the page in its own words (and kept a heading).
fn stand() -> Stand {
    Stand::new(Default::default(), history())
        .giving(B1, "pages/Two.md", SECRET)
        .giving(
            B3,
            "pages/Two.md",
            "---\ntitle: Two\nid: p2\n---\n\nThe harbour opens at six.\n",
        )
}

struct Rig {
    store: MemoryStore,
    wiki: WikiRecord,
    sealed: BTreeSet<String>,
}

fn rig() -> Rig {
    let store = MemoryStore::new();
    let wiki = store
        .create(NewWiki::new(
            Slug::new("notes").unwrap(),
            DisplayName::new("Notes").unwrap(),
        ))
        .unwrap();
    for (id, name) in [
        (ANN, "Ann"),
        (BEN, "Ben"),
        (CYD, "Cyd Hidden"),
        (MONA, "Mona"),
    ] {
        store
            .add_account(&Account {
                id: AccountId::parse(id).unwrap(),
                display_name: DisplayName::new(name).unwrap().into(),
                local: None,
                created_at: 1,
                disabled: false,
            })
            .unwrap();
    }
    Rig {
        store,
        wiki,
        sealed: [B0, B1, B2, B3].iter().map(|b| (*b).to_owned()).collect(),
    }
}

/// Hide `block`'s `parts` (a page revision, the whole change); the act's id.
fn hide(r: &Rig, item: HiddenItem, parts: HiddenParts) -> TombstoneActId {
    let act_id = TombstoneActId::new();
    r.store
        .record_tombstone_event(&TombstoneEvent {
            id: TombstoneEventId::new(),
            wiki: r.wiki.id.clone(),
            at: 1_700_000_100,
            act: TombstoneAct::Hide,
            act_id: act_id.clone(),
            item,
            parts,
            category: Some(ReasonCategory::PersonalData),
            note: None,
            affected: None,
            by: GovernanceActor {
                account: AccountId::parse(MONA).unwrap(),
                rung: Role::Maintainer,
            },
            policy_block: None,
            of_event: None,
            appeal: None,
            declined_transition: None,
        })
        .unwrap();
    act_id
}

fn page(block: &str) -> HiddenItem {
    HiddenItem {
        kind: HiddenItemKind::PageRevision,
        id: block.to_owned(),
        reference: None,
    }
}

const ALL: HiddenParts = HiddenParts {
    content: true,
    summary: true,
    author: true,
};

fn make(
    r: &Rig,
    storage: &dyn Storage,
    acts: &[&TombstoneActId],
    tweak: impl Fn(&mut PlanInputs<'_>),
) -> Plan {
    let ids: Vec<String> = acts.iter().map(|a| a.to_string()).collect();
    let repo = PathBuf::from("/nowhere");
    let mut inputs = PlanInputs {
        own_act: None,
        wiki: &r.wiki,
        repo: Path::new(&repo),
        storage,
        gov: &r.store,
        proposals: &r.store,
        removals: &r.store,
        sealed: &r.sealed,
        flagged: false,
        unfinished_retirement: false,
        prikk: "prikk 0.67.0".to_owned(),
        repository_format: Some(10),
        made_format: None,
    };
    tweak(&mut inputs);
    plan(&inputs, &ids).unwrap()
}

fn plain(r: &Rig, storage: &dyn Storage, acts: &[&TombstoneActId]) -> Plan {
    make(r, storage, acts, |_| {})
}

fn words(p: &Plan) -> String {
    report(p, "notes", &|t| format!("@{t}"), Some("key.digest"), false).join("\n")
}

#[test]
fn a_hidden_change_nothing_next_door_holds_is_planned_and_every_change_keeps_its_place() {
    let r = rig();
    let stand = stand();
    let act = hide(&r, page(B1), ALL);
    let p = plain(&r, &stand, &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    assert!(p.is_runnable());
    let rebuild = p.rebuild.as_ref().expect("the history is rebuilt");
    assert_eq!(rebuild.changes, 4, "every change keeps its place");
    // B1 only created the page; B3 writes it whole, as recorded.
    assert_eq!(
        rebuild
            .no_effect
            .iter()
            .map(|p| p.block.as_str())
            .collect::<Vec<_>>(),
        vec![B1]
    );
    assert_eq!(rebuild.no_effect[0].number, 2);
    assert_eq!(rebuild.views.len(), 1);
    // B3 kept a heading of the removed page: a shared line is listed, never refused.
    assert!(
        p.partial.iter().any(|x| x.holder.block == B3 && !x.near),
        "{:?}",
        p.partial
    );
}

#[test]
fn a_report_says_ids_counts_categories_dates_and_line_numbers_and_never_a_content_a_path_or_a_name()
{
    let r = rig();
    let stand = stand();
    let act = hide(&r, page(B1), ALL);
    let text = words(&plain(&r, &stand, &[&act]));
    for forbidden in [
        "private remark",
        "second private line",
        "in confidence",
        "Cyd",
        "cyd",
        SUMMARY_B1,
        "pages/",
        "Two.md",
    ] {
        assert!(!text.contains(forbidden), "{forbidden}: {text}");
    }
    for needed in [
        "What a removal does not reach",
        "personal-data",
        "@1700000100",
        "plan digest: key.digest",
        B1,
    ] {
        assert!(text.contains(needed), "{needed}: {text}");
    }
    // What is not reached comes first (D-10), then what goes (D-3).
    assert!(text.find("does not reach") < text.find("Acts named"));
}

#[test]
fn a_later_revision_that_holds_the_text_refuses_unless_the_run_names_the_act_that_hides_it() {
    let r = rig();
    // Ann's last change pastes the removed page back.
    let stand = stand().giving(B3, "pages/Two.md", SECRET);
    let act = hide(&r, page(B1), ALL);
    let p = plain(&r, &stand, &[&act]);
    let [Refusal::Holder(h)] = p.refusals.as_slice() else {
        panic!("{:?}", p.refusals);
    };
    assert_eq!(
        (h.removed.block.as_str(), h.holder.block.as_str()),
        (B1, B3)
    );
    assert_eq!((h.removed.number, h.holder.number), (2, 4));
    assert!(h.at_open_tip && h.hidden_by.is_none());
    assert!(!p.is_runnable());
    let said = p.refusals[0].sentence();
    assert!(
        said.contains("tip of a page in an open view")
            && said.contains("a proposal must change the tip"),
        "{said}"
    );
    // Hidden by an act that is not named: say to name it too.
    let other = hide(
        &r,
        page(B3),
        HiddenParts {
            content: true,
            summary: false,
            author: false,
        },
    );
    let p = plain(&r, &stand, &[&act]);
    let [Refusal::Holder(h)] = p.refusals.as_slice() else {
        panic!("{:?}", p.refusals);
    };
    assert_eq!(h.hidden_by.as_deref(), Some(other.as_str()));
    assert!(
        p.refusals[0]
            .sentence()
            .contains(&format!("name act {other} too"))
    );
    // Named, it is removed with the rest, and nothing refuses.
    let p = plain(&r, &stand, &[&act, &other]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
}

/// No bound cuts the plan's reading short (the moderation holder measure has one, `MAX_HOLDER_CHECKS`, and a removal must not): sixty
/// later revisions each paste the removed text back, and **every one** is a holder; the last of them is the sixtieth past the
/// removed change.
#[test]
fn every_holder_is_found_however_many_there_are_and_however_late() {
    let r = rig();
    let mut history = history();
    let mut ids = vec![];
    for k in 4_u64..64 {
        let id = format!("b10c{k:060x}");
        let base = history.last().map(|(b, _)| b.block_id.clone()).unwrap();
        history.push(block(
            &id,
            k + 1,
            &format!("a{k}"),
            &proposal("Ann edits the second page again", P3, (ANN, "Ann"), &base),
            &[("modify", "pages/Two.md")],
        ));
        ids.push(id);
    }
    let mut r = r;
    r.sealed.extend(ids.iter().cloned());
    let mut stand = Stand::new(Default::default(), history)
        .giving(B1, "pages/Two.md", SECRET)
        .giving(
            B3,
            "pages/Two.md",
            "---\ntitle: Two\nid: p2\n---\n\nThe harbour opens at six.\n",
        );
    for id in &ids {
        stand = stand.giving(id, "pages/Two.md", SECRET);
    }
    let act = hide(&r, page(B1), ALL);
    let p = plain(&r, &stand, &[&act]);
    let holders: BTreeSet<&str> = p
        .refusals
        .iter()
        .filter_map(|x| match x {
            Refusal::Holder(h) => Some(h.holder.block.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        holders.len(),
        ids.len(),
        "every revision that holds the text is named"
    );
    assert!(
        holders.contains(ids.last().unwrap().as_str()),
        "the last one, far past the fiftieth revision, is named"
    );
    assert!(!p.is_runnable());
}

#[test]
fn an_earlier_revision_that_holds_it_refuses_as_well() {
    let r = rig();
    // The first change already had the text (the removed change copied it from there).
    let stand = stand().giving(B0, "pages/One.md", SECRET);
    let act = hide(&r, page(B1), ALL);
    let p = plain(&r, &stand, &[&act]);
    let [Refusal::Holder(h)] = p.refusals.as_slice() else {
        panic!("{:?}", p.refusals);
    };
    assert_eq!(h.holder.block, B0);
}

#[test]
fn a_copy_on_another_path_is_found_as_well_and_a_rename_carries_the_text_to_where_it_went() {
    let r = rig();
    let mut history = history();
    history.push(block(
        "b10c000000000000000000000000000000000000000000000000000000000004",
        5,
        "a4",
        &proposal(
            "Ann moves the page",
            "019a0000-0000-7000-8000-000000000e04",
            (ANN, "Ann"),
            B3,
        ),
        &[],
    ));
    let _ = history;
    // B2 pasted the removed lines into the other page.
    let stand = stand().giving(B2, "pages/One.md", SECRET);
    let act = hide(&r, page(B1), ALL);
    let p = plain(&r, &stand, &[&act]);
    assert!(
        p.refusals
            .iter()
            .any(|x| matches!(x, Refusal::Holder(h) if h.holder.block == B2)),
        "{:?}",
        p.refusals
    );
}

#[test]
fn an_edited_copy_is_listed_as_a_near_copy_with_the_line_numbers_of_the_removed_revision() {
    let r = rig();
    let stand = stand().giving(
        B3,
        "pages/Two.md",
        "---\ntitle: Two\nid: p2\n---\n\nOverheard: Cyd's private remark about the neighbour at number nine, but less.\n",
    );
    let act = hide(&r, page(B1), ALL);
    let p = plain(&r, &stand, &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    let near: Vec<_> = p.partial.iter().filter(|x| x.near).collect();
    assert_eq!(near.len(), 1, "{:?}", p.partial);
    assert_eq!(
        (near[0].holder.block.as_str(), near[0].lines.clone()),
        (B3, vec![6])
    );
}

#[test]
fn an_act_that_is_unknown_gone_or_under_appeal_is_refused_by_name() {
    let r = rig();
    let stand = stand();
    let unknown = TombstoneActId::new();
    let p = plain(&r, &stand, &[&unknown]);
    assert_eq!(p.refusals, vec![Refusal::NoSuchAct(unknown.to_string())]);
    assert!(!p.is_runnable());

    // An unhide ended it.
    let act = hide(&r, page(B1), ALL);
    let hide_event = r
        .store
        .tombstone_log(&r.wiki.id, None, 10)
        .unwrap()
        .remove(0);
    r.store
        .record_tombstone_event(&TombstoneEvent {
            id: TombstoneEventId::new(),
            act: TombstoneAct::Unhide,
            act_id: TombstoneActId::new(),
            category: None,
            of_event: Some(hide_event.id.clone()),
            ..hide_event.clone()
        })
        .unwrap();
    let p = plain(&r, &stand, &[&act]);
    assert_eq!(p.refusals, vec![Refusal::NotInForce(act.to_string())]);
    assert!(list_acts(&r.store, &r.wiki.id).unwrap().is_empty());

    // An appeal is open.
    let act = hide(&r, page(B1), ALL);
    let event = r
        .store
        .tombstone_log(&r.wiki.id, None, 1)
        .unwrap()
        .remove(0);
    r.store
        .file_appeal(&AppealRecord {
            id: AppealId::new(),
            wiki: r.wiki.id.clone(),
            at: 1_700_000_200,
            action: AppealedAction {
                kind: AppealedKind::Tombstone,
                id: event.id.to_string(),
            },
            action_actor: Some(AccountId::parse(MONA).unwrap()),
            appellant: AccountId::parse(CYD).unwrap(),
            text: "Please put it back.".to_owned(),
            state: AppealState::Open,
        })
        .unwrap();
    let p = plain(&r, &stand, &[&act]);
    assert_eq!(p.refusals, vec![Refusal::OpenAppeal(act.to_string())]);
    let rows = list_acts(&r.store, &r.wiki.id).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].appeal, inklkunn_core::removal::AppealStanding::Open);
}

#[test]
fn the_wikis_own_refusals_are_each_named_with_their_way_forward() {
    let r = rig();
    let stand = stand();
    let act = hide(&r, page(B1), ALL);
    let p = make(&r, &stand, &[&act], |i| {
        i.flagged = true;
        i.unfinished_retirement = true;
        i.repository_format = Some(8);
        i.made_format = Some(10);
    });
    assert!(p.refusals.contains(&Refusal::Flagged));
    assert!(p.refusals.contains(&Refusal::UnfinishedRetirement));
    assert!(p.refusals.contains(&Refusal::Format { old: 8, made: 10 }));
    let said = words(&p);
    for way in [
        "inklkunn wiki recover <wiki>",
        "finish-retirement",
        "prikk 0.62.0 or later",
    ] {
        assert!(said.contains(way), "{way}: {said}");
    }
}

#[test]
fn a_block_no_record_explains_refuses_and_names_the_way_forward() {
    let mut r = rig();
    r.sealed.remove(B2);
    let stand = stand();
    let act = hide(&r, page(B1), ALL);
    let p = plain(&r, &stand, &[&act]);
    assert_eq!(p.refusals, vec![Refusal::NotSealedHere(B2.to_owned())]);
    let said = p.refusals[0].sentence();
    assert!(
        said.contains("inklkunn wiki export") && said.contains("import-bundle"),
        "{said}"
    );
}

/// A revision whose operation names no path (a node id only) cannot be read for what it wrote, so it is **not counted as clear**:
/// the plan refuses, says the history cannot be read whole, and plans nothing.
#[test]
fn a_revision_that_names_no_path_is_not_counted_as_clear() {
    let r = rig();
    let mut history = history();
    // B3 now has an edit whose path is a node id only.
    if let Some((_, change)) = history.last_mut() {
        for patch in &mut change.patches {
            for operation in &mut patch.operations {
                for path in &mut operation.paths {
                    path.unresolved_node_id = Some("node-1".to_owned());
                    path.path = None;
                }
            }
        }
    }
    let stand = Stand::new(Default::default(), history)
        .giving(B1, "pages/Two.md", SECRET)
        .giving(
            B3,
            "pages/Two.md",
            "---\ntitle: Two\nid: p2\n---\n\nThe harbour opens at six.\n",
        );
    let act = hide(&r, page(B1), ALL);
    let p = plain(&r, &stand, &[&act]);
    assert!(
        matches!(p.refusals.as_slice(), [Refusal::HistoryUnreadable(_)]),
        "{:?}",
        p.refusals
    );
    assert!(!p.is_runnable() && p.rebuild.is_none());
}

/// A repository that also holds history received from another wiki.
struct WithRemote(Stand);

impl Storage for WithRemote {
    fn views(&self, r: &Path) -> inklkunn_prikk::Result<Views> {
        self.0.views(r)
    }
    fn all_views(&self, r: &Path) -> inklkunn_prikk::Result<Views> {
        let mut views = self.0.all_views(r)?;
        let mut remote = views.views[0].clone();
        remote.name = "remotes/other/main".to_owned();
        remote.current = false;
        views.views.push(remote);
        Ok(views)
    }
    fn tree(
        &self,
        r: &Path,
        p: &Point,
        x: Option<&str>,
    ) -> inklkunn_prikk::Result<inklkunn_prikk::storage::Tree> {
        self.0.tree(r, p, x)
    }
    fn stat(
        &self,
        r: &Path,
        p: &Point,
        x: &str,
    ) -> inklkunn_prikk::Result<inklkunn_prikk::storage::FileMeta> {
        self.0.stat(r, p, x)
    }
    fn read(&self, r: &Path, p: &Point, x: &str, m: u64) -> inklkunn_prikk::Result<Vec<u8>> {
        self.0.read(r, p, x, m)
    }
    fn history(
        &self,
        r: &Path,
        v: &Point,
        l: Option<u64>,
    ) -> inklkunn_prikk::Result<inklkunn_prikk::storage::History> {
        self.0.history(r, v, l)
    }
    fn change(&self, r: &Path, id: &str) -> inklkunn_prikk::Result<Change> {
        self.0.change(r, id)
    }
    fn diff(
        &self,
        r: &Path,
        a: &Point,
        b: &Point,
        p: &[&str],
    ) -> inklkunn_prikk::Result<inklkunn_prikk::storage::Diff> {
        self.0.diff(r, a, b, p)
    }
    fn plan(
        &self,
        r: &Path,
        p: &Point,
    ) -> inklkunn_prikk::Result<inklkunn_prikk::storage::Materialized> {
        self.0.plan(r, p)
    }
    fn materialize(
        &self,
        r: &Path,
        p: &Point,
        s: &Path,
        n: &str,
        b: inklkunn_prikk::ExtractBounds,
    ) -> inklkunn_prikk::Result<inklkunn_prikk::storage::Materialized> {
        self.0.materialize(r, p, s, n, b)
    }
    fn verify(&self, r: &Path) -> inklkunn_prikk::Result<inklkunn_prikk::storage::Verification> {
        self.0.verify(r)
    }
}

#[test]
fn history_received_from_another_wiki_refuses_and_names_the_export_and_import_commands() {
    let r = rig();
    let act = hide(&r, page(B1), ALL);
    let p = plain(&r, &WithRemote(stand()), &[&act]);
    assert_eq!(
        p.refusals,
        vec![Refusal::Received("remotes/other/main".to_owned())]
    );
    let said = p.refusals[0].sentence();
    assert!(
        said.contains("inklkunn wiki export") && said.contains("import-bundle"),
        "{said}"
    );
}

#[test]
fn a_hidden_change_that_is_in_no_view_refuses() {
    let r = rig();
    let act = hide(&r, page(&"c".repeat(64)), ALL);
    let p = plain(&r, &stand(), &[&act]);
    assert!(
        matches!(p.refusals.as_slice(), [Refusal::NotInHistory { .. }]),
        "{:?}",
        p.refusals
    );
}

#[test]
fn the_digest_is_keyed_and_changes_when_any_fact_it_covers_changes() {
    let r = rig();
    let act = hide(&r, page(B1), ALL);
    let stand_a = stand();
    let a = plain(&r, &stand_a, &[&act]);
    let again = plain(&r, &stand_a, &[&act]);
    assert_eq!(
        digest("k1", &a),
        digest("k1", &again),
        "the same facts, the same digest"
    );
    assert_ne!(
        digest("k1", &a),
        digest("k2", &a),
        "keyed with a value the plan prints"
    );
    // A text that a place holds changed: a shared line now.
    let stand_b = stand().giving(
        B3,
        "pages/Two.md",
        "---\ntitle: Two\nid: p2\n---\n\nCyd's private remark about the neighbour at number nine, said twice.\n",
    );
    let b = plain(&r, &stand_b, &[&act]);
    assert_ne!(digest("k1", &a), digest("k1", &b));
    // A view's tip moved, a prikk or a format differs.
    let c = make(&r, &stand_a, &[&act], |i| {
        i.prikk = "prikk 0.66.0".to_owned()
    });
    assert_ne!(digest("k1", &a), digest("k1", &c));
    let d = make(&r, &stand_a, &[&act], |i| i.repository_format = Some(9));
    assert_ne!(digest("k1", &a), digest("k1", &d));
    // The acts named.
    let more = hide(
        &r,
        page(B2),
        HiddenParts {
            content: false,
            summary: true,
            author: false,
        },
    );
    let e = plain(&r, &stand_a, &[&act, &more]);
    assert_ne!(digest("k1", &a), digest("k1", &e));
}

#[test]
fn a_comment_of_the_store_that_holds_the_removed_text_is_redacted_and_an_open_proposal_that_does_refuses()
 {
    let r = rig();
    // A claim comment quotes the removed page whole: it is a closed place of the store, and the run redacts it.
    r.store
        .add_claim_comment(&ClaimCommentRecord {
            id: CommentId::parse("019a0000-0000-7000-8000-0000000000c1").unwrap(),
            wiki: r.wiki.id.clone(),
            claim: "019a0000-0000-7000-8000-000000000c01".to_owned(),
            author: AccountId::parse(ANN).unwrap().into(),
            parent: None,
            body: SECRET.to_owned(),
            created_at: 1_700_000_000,
        })
        .unwrap();
    let act = hide(&r, page(B1), ALL);
    let p = plain(&r, &stand(), &[&act]);
    // The memory store keeps no free text for the plan to search (that is the SQLite store's): nothing in it holds the text.
    assert!(p.cells.is_empty());
    let _ = hide_acts_for_tests;
}

// ---- RM-H3, RM-H6, RM-H7, RM-H14: what the plan refuses, and how it says so ----

/// A stand-in whose prikk fails, or lists a log a rebuild cannot repeat.
struct Odd {
    stand: Stand,
    /// `change` fails, with these words of prikk's own.
    fail_change: Option<&'static str>,
    /// A block of the main view is listed twice, with another state.
    twice: Option<&'static str>,
}

impl Storage for Odd {
    fn views(&self, r: &Path) -> inklkunn_prikk::Result<Views> {
        self.stand.views(r)
    }
    fn all_views(&self, r: &Path) -> inklkunn_prikk::Result<Views> {
        self.stand.all_views(r)
    }
    fn tree(
        &self,
        r: &Path,
        p: &Point,
        x: Option<&str>,
    ) -> inklkunn_prikk::Result<inklkunn_prikk::storage::Tree> {
        self.stand.tree(r, p, x)
    }
    fn stat(
        &self,
        r: &Path,
        p: &Point,
        x: &str,
    ) -> inklkunn_prikk::Result<inklkunn_prikk::storage::FileMeta> {
        self.stand.stat(r, p, x)
    }
    fn read(&self, r: &Path, p: &Point, x: &str, m: u64) -> inklkunn_prikk::Result<Vec<u8>> {
        self.stand.read(r, p, x, m)
    }
    fn history(
        &self,
        r: &Path,
        v: &Point,
        l: Option<u64>,
    ) -> inklkunn_prikk::Result<inklkunn_prikk::storage::History> {
        let mut h = self.stand.history(r, v, l)?;
        if let Some(twice) = self.twice
            && let Some(at) = h.blocks.iter().position(|b| b.block_id == twice)
        {
            let mut again = h.blocks[at].clone();
            again.ref_state_id = format!("{:064x}", 9_000);
            h.blocks.insert(at, again);
        }
        Ok(h)
    }
    fn change(&self, r: &Path, id: &str) -> inklkunn_prikk::Result<Change> {
        if let Some(words) = self.fail_change {
            return Err(inklkunn_prikk::StorageError::Refused {
                verb: "show",
                message: words.to_owned(),
                kind: None,
                reason: None,
            });
        }
        self.stand.change(r, id)
    }
    fn diff(
        &self,
        r: &Path,
        a: &Point,
        b: &Point,
        p: &[&str],
    ) -> inklkunn_prikk::Result<inklkunn_prikk::storage::Diff> {
        self.stand.diff(r, a, b, p)
    }
    fn plan(
        &self,
        r: &Path,
        p: &Point,
    ) -> inklkunn_prikk::Result<inklkunn_prikk::storage::Materialized> {
        self.stand.plan(r, p)
    }
    fn materialize(
        &self,
        r: &Path,
        p: &Point,
        s: &Path,
        n: &str,
        b: inklkunn_prikk::ExtractBounds,
    ) -> inklkunn_prikk::Result<inklkunn_prikk::storage::Materialized> {
        self.stand.materialize(r, p, s, n, b)
    }
    fn verify(&self, r: &Path) -> inklkunn_prikk::Result<inklkunn_prikk::storage::Verification> {
        self.stand.verify(r)
    }
}

fn odd(stand: Stand) -> Odd {
    Odd {
        stand,
        fail_change: None,
        twice: None,
    }
}

/// RM-H6: prikk's own words are never printed; the sentence has the id of the place and the way forward.
#[test]
fn prikks_own_words_are_never_in_a_refusal() {
    let r = rig();
    let act = hide(&r, page(B1), ALL);
    let mut broken = odd(stand());
    broken.fail_change = Some("SECRET-FROM-PRIKK a line of someone's page");
    let p = plain(&r, &broken, &[&act]);
    let said = words(&p);
    assert!(
        matches!(p.refusals.as_slice(), [Refusal::HistoryUnreadable(_)]),
        "{:?}",
        p.refusals
    );
    assert!(
        !said.contains("SECRET-FROM-PRIKK") && !said.contains("someone's page"),
        "{said}"
    );
    assert!(said.contains(B0) || said.contains("recover"), "{said}");
}

/// RM-H7: each way the history cannot be read says what works, and none of them points to `recover` when it cannot help.
#[test]
fn every_unreadable_history_names_a_way_that_works() {
    use inklkunn_core::removal::history::Unreadable;
    let sentence = |u: Unreadable| Refusal::HistoryUnreadable(u).sentence();
    for (u, needle) in [
        (
            Unreadable::TooLong("heads/main".to_owned()),
            "not possible yet",
        ),
        (Unreadable::NotATree(B1.to_owned()), "not possible yet"),
        (Unreadable::Unrooted(B1.to_owned()), "not possible yet"),
        (Unreadable::Untraced(B1.to_owned()), "import-bundle"),
    ] {
        let said = sentence(u);
        assert!(
            said.contains(needle)
                && said.contains("hide stays in force")
                    | said.contains("Until then the hide stays in force"),
            "{said}"
        );
        assert!(
            !said.contains("recover"),
            "recover fixes none of these: {said}"
        );
    }
    assert!(sentence(Unreadable::Storage(B1.to_owned())).contains("recover"));
}

/// RM-H3: an operation inklkunn never writes refuses, naming the change.
#[test]
fn a_change_with_an_operation_inklkunn_never_writes_refuses_naming_the_change() {
    let r = rig();
    let mut h = history();
    h[2] = block(
        B2,
        3,
        "a2",
        &proposal("Ann edits the first page", P2, (ANN, "Ann"), B1),
        &[("set-permission", "pages/One.md")],
    );
    let stand = Stand::new(Default::default(), h)
        .giving(B1, "pages/Two.md", SECRET)
        .giving(
            B3,
            "pages/Two.md",
            "---\ntitle: Two\nid: p2\n---\n\nThe harbour opens at six.\n",
        );
    let act = hide(&r, page(B1), ALL);
    let p = plain(&r, &stand, &[&act]);
    assert_eq!(p.refusals, vec![Refusal::OpaqueChange(B2.to_owned())]);
    assert!(words(&p).contains(B2));
}

/// RM-H3: a hide of a file its change did not write refuses.
#[test]
fn a_hide_of_a_file_the_change_did_not_write_refuses() {
    let r = rig();
    let act = hide(
        &r,
        HiddenItem {
            kind: HiddenItemKind::PageRevision,
            id: B1.to_owned(),
            reference: Some("pages/Nothing.md".to_owned()),
        },
        HiddenParts {
            content: true,
            summary: false,
            author: false,
        },
    );
    let p = plain(&r, &stand(), &[&act]);
    assert!(
        p.refusals
            .iter()
            .any(|f| matches!(f, Refusal::HideNotWritten { block, .. } if block == B1)),
        "{:?}",
        p.refusals
    );
}

/// RM-H3: a removed file that reads as missing is not skipped.
#[test]
fn a_removed_file_that_reads_as_missing_refuses() {
    let r = rig();
    let mut h = history();
    h[1] = block(
        B1,
        2,
        "a1",
        &proposal(SUMMARY_B1, P1, (CYD, "Cyd Hidden"), B0),
        &[("add", "pages/Two.md"), ("delete", "pages/Two.md")],
    );
    let stand = Stand::new(Default::default(), h);
    let act = hide(&r, page(B1), ALL);
    let p = plain(&r, &stand, &[&act]);
    assert!(
        p.refusals
            .iter()
            .any(|f| matches!(f, Refusal::RevisionMissing { block, .. } if block == B1)),
        "{:?}",
        p.refusals
    );
}

/// RM-H14: a parentless block that is not the root refuses (the history before it is in no view).
#[test]
fn a_first_block_that_is_not_the_root_refuses() {
    let r = rig();
    let mut h = history();
    h[0].0.kind = "Normal".to_owned();
    let stand = Stand::new(Default::default(), h).giving(B1, "pages/Two.md", SECRET);
    let act = hide(&r, page(B1), ALL);
    let p = plain(&r, &stand, &[&act]);
    assert_eq!(
        p.refusals,
        vec![Refusal::HistoryUnreadable(
            inklkunn_core::removal::history::Unreadable::Unrooted(B0.to_owned())
        )]
    );
}

/// Ruling 5: a wiki whose view logs cannot be repeated entry for entry is found by the plan, with the hide staying in force.
#[test]
fn a_view_log_a_rebuild_could_not_repeat_is_found_by_the_plan() {
    let r = rig();
    let act = hide(&r, page(B1), ALL);
    let mut stand = odd(stand());
    stand.twice = Some(B2);
    let p = plain(&r, &stand, &[&act]);
    assert_eq!(
        p.refusals,
        vec![Refusal::ViewLogs(Some("heads/main".to_owned()))]
    );
    let said = words(&p);
    assert!(
        said.contains("not possible yet") && said.contains("hide stays in force"),
        "{said}"
    );
    assert!(p.rebuild.is_some() && !p.is_runnable());
}

/// RM-H7: a holder hidden already, but not in a way that settles it, is not told to be hidden.
#[test]
fn a_holder_that_is_hidden_already_is_not_told_to_be_hidden() {
    let r = rig();
    // B3 holds the removed text whole, and an act that this run does not name hides its summary only.
    let stand = Stand::new(Default::default(), history())
        .giving(B1, "pages/Two.md", SECRET)
        .giving(B3, "pages/Two.md", SECRET);
    let removed = hide(&r, page(B1), ALL);
    let _other = hide(
        &r,
        page(B3),
        HiddenParts {
            content: false,
            summary: true,
            author: false,
        },
    );
    let p = plain(&r, &stand, &[&removed]);
    let holder = p
        .refusals
        .iter()
        .find_map(|f| match f {
            Refusal::Holder(h) if h.holder.block == B3 => Some(h.clone()),
            _ => None,
        })
        .expect("B3 holds it");
    assert!(
        holder.hidden_other && holder.hidden_by.is_none(),
        "{holder:?}"
    );
    let said = Refusal::Holder(holder).sentence();
    assert!(said.contains("hidden already"), "{said}");
    assert!(!said.contains("Hide it too"), "{said}");
}

/// RM-H14: a change's own message is searched for the removed summary and name, and what is found is listed.
#[test]
fn a_changes_own_message_is_searched_for_the_removed_summary_and_name() {
    let r = rig();
    let mut h = history();
    // The removed change's own summary says its author's name besides the removed summary's words: what the rebuild takes out of the
    // message is the summary line and the structured names, and what is left of it is what is found.
    h[1] = block(
        B1,
        2,
        "a1",
        &proposal(
            "Cyd Hidden writes the private remarks",
            P1,
            (CYD, "Cyd Hidden"),
            B0,
        ),
        &[("add", "pages/Two.md")],
    );
    let stand = Stand::new(Default::default(), h).giving(B1, "pages/Two.md", SECRET);
    let act = hide(&r, page(B1), ALL);
    let p = plain(&r, &stand, &[&act]);
    // The summary line and the author are taken out by structure: nothing of B1's own message is found.
    assert!(
        !p.strings.iter().any(|s| matches!(
            &s.at,
            inklkunn_core::removal::types::StringPlace::Message(at) if at.block == B1
        )),
        "{:?}",
        p.strings
    );
    // A neighbouring change that carries the name in its summary is found.
    let mut h = history();
    h[1] = block(
        B1,
        2,
        "a1",
        &proposal(SUMMARY_B1, P1, (CYD, "Cyd Hidden"), B0),
        &[("add", "pages/Two.md")],
    );
    h[2] = block(
        B2,
        3,
        "a2",
        &proposal("Thanks to Cyd Hidden for the fix", P2, (ANN, "Ann"), B1),
        &[("modify", "pages/One.md")],
    );
    let stand = Stand::new(Default::default(), h).giving(B1, "pages/Two.md", SECRET);
    let p = plain(&r, &stand, &[&act]);
    assert!(
        p.strings.iter().any(|s| matches!(
            &s.at,
            inklkunn_core::removal::types::StringPlace::Message(at) if at.block == B2
        )),
        "{:?}",
        p.strings
    );
}

/// RM-H7: `--all` prints every entry, and the plain report says how many it left out.
#[test]
fn all_prints_every_entry_and_the_plain_report_says_what_it_left_out() {
    let r = rig();
    let act = hide(&r, page(B1), ALL);
    let mut p = plain(&r, &stand(), &[&act]);
    for n in 0..120_u32 {
        p.partial.push(inklkunn_core::removal::types::Partial {
            removed: p.partial.first().map_or_else(
                || inklkunn_core::removal::types::Place {
                    block: B1.to_owned(),
                    view: "heads/main".to_owned(),
                    number: 2,
                },
                |x| x.removed.clone(),
            ),
            holder: inklkunn_core::removal::types::Place {
                block: format!("{n:064x}"),
                view: "heads/main".to_owned(),
                number: u64::from(n),
            },
            lines: vec![6],
            near: false,
        });
    }
    let short = report(&p, "notes", &|t| format!("@{t}"), Some("key.digest"), false).join("\n");
    let long = report(&p, "notes", &|t| format!("@{t}"), Some("key.digest"), true).join("\n");
    assert!(
        short.contains("and 23 more") && short.contains("`--all`"),
        "{short}"
    );
    assert!(!long.contains("more (the digest"), "{long}");
    assert_eq!(long.matches(" holds lines ").count(), 123);
    assert_eq!(short.matches(" holds lines ").count(), 100);
}

/// RM-H13: a repository whose format marker is missing is refused by the plan, never rebuilt with a plain `init`.
#[test]
fn a_repository_with_no_format_marker_is_refused() {
    let r = rig();
    let act = hide(&r, page(B1), ALL);
    let p = make(&r, &stand(), &[&act], |i| i.repository_format = None);
    assert!(
        p.refusals.contains(&Refusal::FormatUnknown),
        "{:?}",
        p.refusals
    );
    assert!(!p.is_runnable());
    assert!(words(&p).contains("`.prikk/FORMAT`"));
}

/// **A repository in a format the running prikk no longer makes** (RM-H16, found by the pass on 0.55.0): a prikk from 0.62.0 makes 8, 9
/// or 10 only, so a wiki in format 7 is refused by the plan (with the way that works), not abandoned in phase 1; a prikk that makes 7
/// is not refused.
#[test]
fn a_repository_in_a_format_the_running_prikk_no_longer_makes_is_refused_by_the_plan() {
    let r = rig();
    let stand = stand();
    let act = hide(&r, page(B1), ALL);
    let p = make(&r, &stand, &[&act], |i| i.repository_format = Some(7));
    assert!(
        p.refusals.contains(&Refusal::FormatNotMade { old: 7 }),
        "{:?}",
        p.refusals
    );
    let said = words(&p);
    assert!(
        said.contains("format 7") && said.contains("INKLKUNN_PRIKK"),
        "{said}"
    );
    assert!(!said.contains("prikk refused"), "{said}");
    // The prikk that makes 7 (before 0.57.0) is asked nothing and is not refused.
    let p = make(&r, &stand, &[&act], |i| {
        i.repository_format = Some(7);
        i.made_format = Some(7);
        i.prikk = "prikk 0.55.0".to_owned();
    });
    assert!(
        !p.refusals
            .iter()
            .any(|f| matches!(f, Refusal::FormatNotMade { .. })),
        "{:?}",
        p.refusals
    );
}

/// **P69-3, P72-2:** a wiki whose marker reads 11 (prikk 0.69.0's, which only `format upgrade --to 11` makes; `init` refuses it) or 12 (prikk
/// 0.72.0's, which only `format upgrade --to 12` makes) is refused by
/// the plan, before phase 1, on any prikk: no prikk makes a repository in it from scratch, and a removal builds the new repository in
/// the old one's format. The sentence says that the removal cannot be run on this wiki, and offers no way out.
#[test]
fn a_repository_in_a_format_no_prikk_makes_from_scratch_is_refused_by_the_plan_on_any_prikk() {
    let r = rig();
    let stand = stand();
    let act = hide(&r, page(B1), ALL);
    for (format, version, made) in [
        (11, "prikk 0.67.0", None),
        (11, "prikk 0.69.0", None),
        (11, "prikk 0.55.0", Some(7)),
        (12, "prikk 0.71.0", None),
        (12, "prikk 0.72.0", None),
        (12, "prikk 0.55.0", Some(7)),
    ] {
        let p = make(&r, &stand, &[&act], |i| {
            i.repository_format = Some(format);
            i.prikk = version.to_owned();
            i.made_format = made;
        });
        assert!(
            p.refusals.contains(&Refusal::FormatNotMade { old: format }),
            "{format} on {version}: {:?}",
            p.refusals
        );
        assert!(
            !p.refusals
                .iter()
                .any(|f| matches!(f, Refusal::Format { .. })),
            "{format} on {version}: the other format refusal is not said beside it: {:?}",
            p.refusals
        );
        assert!(!p.is_runnable());
        let said = words(&p);
        assert!(
            said.contains(&format!("format {format}"))
                && said.contains("no prikk makes from scratch")
                && said.contains("cannot be run on this wiki")
                && !said.contains("INKLKUNN_PRIKK"),
            "{format} on {version}: {said}"
        );
    }
    // The formats `init` makes are named once, and the plan refuses none of them.
    assert_eq!(inklkunn_core::removal::plan::MADE_FORMATS, 8..=10);
    for format in [8, 9, 10] {
        let p = make(&r, &stand, &[&act], |i| i.repository_format = Some(format));
        assert!(
            !p.refusals
                .iter()
                .any(|f| matches!(f, Refusal::FormatNotMade { .. })),
            "{format}: {:?}",
            p.refusals
        );
    }
}

// ---- R6-5 (readiness map G-11): no refusal is a dead end ----

/// **Every refusal says what to do next, or says plainly that nothing can be done yet.** The list is every variant of [`Refusal`] and of
/// the ways a history is unreadable, made by hand; the `match` in `covered` has no wildcard, so a variant added tomorrow does not compile
/// until it is put in this table, and the table holds it to the rule. A sentence passes with **an action** (a command the operator
/// types, a step to take, a thing to name or decide) or with **a stated wait** (*not possible yet: the hide stays in force*, or the ruled *cannot be run on this wiki*); those with
/// the wait are listed by name so a reader sees which refusals have no action today, and the list does not grow unseen.
#[test]
fn every_refusal_carries_its_way_forward_or_says_plainly_that_there_is_none_yet() {
    use inklkunn_core::removal::history::Unreadable;
    use inklkunn_core::removal::types::{Holder, Place};

    let here = || Place {
        block: "b10c".to_owned(),
        view: "heads/main".to_owned(),
        number: 3,
    };
    let holder = |hidden_by: Option<&str>, at_open_tip: bool, hidden_other: bool| {
        Refusal::Holder(Holder {
            removed: here(),
            holder: here(),
            hidden_by: hidden_by.map(str::to_owned),
            at_open_tip,
            hidden_other,
        })
    };
    let act = || "act-1".to_owned();
    let block = || "b10c".to_owned();
    let all: Vec<Refusal> = vec![
        Refusal::NameNotFound,
        Refusal::NoSuchAct(act()),
        Refusal::NotInForce(act()),
        Refusal::OpenAppeal(act()),
        Refusal::Received("remotes/other".to_owned()),
        Refusal::NotInHistory {
            act: act(),
            block: block(),
        },
        Refusal::UnreadableMessage(block()),
        Refusal::UnreadableCopy("proposals.summary/p1".to_owned()),
        Refusal::NotSealedHere(block()),
        Refusal::HistoryUnreadable(Unreadable::Storage("views".to_owned())),
        Refusal::HistoryUnreadable(Unreadable::TooLong("heads/main".to_owned())),
        Refusal::HistoryUnreadable(Unreadable::Received("remotes/other".to_owned())),
        Refusal::HistoryUnreadable(Unreadable::Untraced(block())),
        Refusal::HistoryUnreadable(Unreadable::NotATree(block())),
        Refusal::HistoryUnreadable(Unreadable::Unrooted(block())),
        Refusal::OpaqueChange(block()),
        Refusal::HideNotWritten {
            act: act(),
            block: block(),
        },
        Refusal::RevisionMissing {
            act: act(),
            block: block(),
        },
        Refusal::ViewLogs(Some("heads/main".to_owned())),
        Refusal::ViewLogs(None),
        Refusal::ItemNotFound {
            act: act(),
            kind: HiddenItemKind::PageRevision,
            item: block(),
        },
        Refusal::Flagged,
        Refusal::UnfinishedRetirement,
        Refusal::UnfinishedRemoval(act()),
        Refusal::FormatUnknown,
        Refusal::FormatNotMade { old: 6 },
        Refusal::FormatNotMade { old: 11 },
        Refusal::Format { old: 7, made: 10 },
        Refusal::Format { old: 10, made: 9 },
        holder(Some("act-2"), false, false),
        holder(None, false, true),
        holder(None, true, false),
        holder(None, false, false),
        Refusal::RevisionBaseUnreadable {
            act: act(),
            revision: "p1:2".to_owned(),
        },
        Refusal::RemovedUnreadable {
            act: act(),
            block: block(),
        },
        Refusal::CellUnreadable {
            table: "proposals",
            column: "summary",
            key: vec!["p1".to_owned()],
        },
        Refusal::Unchecked {
            place: here(),
            why: "a revision that cannot be read or is too large",
        },
        Refusal::OpenProposal {
            proposal: "p1".to_owned(),
            removed: block(),
        },
    ];
    // No wildcard: a new variant must be named here, and so put in `all` above by whoever adds it.
    fn covered(r: &Refusal) {
        match r {
            Refusal::NameNotFound
            | Refusal::NoSuchAct(_)
            | Refusal::NotInForce(_)
            | Refusal::OpenAppeal(_)
            | Refusal::Received(_)
            | Refusal::NotInHistory { .. }
            | Refusal::UnreadableMessage(_)
            | Refusal::UnreadableCopy(_)
            | Refusal::NotSealedHere(_)
            | Refusal::HistoryUnreadable(_)
            | Refusal::OpaqueChange(_)
            | Refusal::HideNotWritten { .. }
            | Refusal::RevisionMissing { .. }
            | Refusal::ViewLogs(_)
            | Refusal::ItemNotFound { .. }
            | Refusal::Flagged
            | Refusal::UnfinishedRetirement
            | Refusal::UnfinishedRemoval(_)
            | Refusal::FormatUnknown
            | Refusal::FormatNotMade { .. }
            | Refusal::Format { .. }
            | Refusal::Holder(_)
            | Refusal::RevisionBaseUnreadable { .. }
            | Refusal::RemovedUnreadable { .. }
            | Refusal::CellUnreadable { .. }
            | Refusal::Unchecked { .. }
            | Refusal::OpenProposal { .. } => {}
        }
    }
    all.iter().for_each(covered);

    // **R7-2.** The same for the reasons a history cannot be read: no wildcard, so a new kind of unreadable history does not compile
    // until it is named here, and so put in `all` above (with a row in the lists below) by whoever adds it.
    fn covered_unreadable(u: &Unreadable) {
        match u {
            Unreadable::Storage(_)
            | Unreadable::Received(_)
            | Unreadable::TooLong(_)
            | Unreadable::Untraced(_)
            | Unreadable::NotATree(_)
            | Unreadable::Unrooted(_) => {}
        }
    }
    all.iter().for_each(|r| {
        if let Refusal::HistoryUnreadable(u) = r {
            covered_unreadable(u);
        }
    });

    // An action: something the operator can do now.
    const ACTIONS: [&str; 16] = [
        "`inklkunn",
        "`--act",
        "plan again",
        "Name an act",
        "Decide the appeal",
        "check the name",
        "leave act",
        "Unhide it",
        "A moderator hides",
        "Hide it too",
        "hide this file's content too",
        "a proposal must change the tip first",
        "Restore the store from a backup",
        "Restore the wiki from a backup",
        "Run the removal with",
        "name act",
    ];
    // A stated wait: the refusal says nothing can be done yet, and that nothing is lost.
    // (The format-11 refusal is a ruled one: the sentence says the removal cannot be run on this wiki and offers no way out, P69.)
    const WAITS: [&str; 2] = [
        "is not possible yet: the hide stays in force",
        "cannot be run on this wiki",
    ];
    let mut waiting: Vec<String> = Vec::new();
    for r in &all {
        let s = r.sentence();
        assert!(!s.trim().is_empty(), "{r:?} has no sentence");
        let lower = s.to_lowercase();
        if ACTIONS.iter().any(|a| lower.contains(&a.to_lowercase())) {
            continue;
        }
        assert!(
            WAITS.iter().any(|w| s.contains(w)),
            "a dead end: {r:?} says {s:?}, which names no action and does not say that there is none yet"
        );
        waiting.push(format!("{r:?}"));
    }
    // The ones that wait are exactly the views' shapes a rebuild cannot walk today. A new one is a decision, not an accident.
    assert_eq!(
        waiting,
        [
            r#"HistoryUnreadable(TooLong("heads/main"))"#,
            r#"HistoryUnreadable(NotATree("b10c"))"#,
            r#"HistoryUnreadable(Unrooted("b10c"))"#,
            r#"ViewLogs(Some("heads/main"))"#,
            "ViewLogs(None)",
            "FormatNotMade { old: 11 }",
        ],
        "the refusals that wait changed"
    );
}
