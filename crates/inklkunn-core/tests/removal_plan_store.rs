//! The plan of a permanent removal over **the SQLite store** (handoff 013 RM-H1, RM-H2, RM-H3, RM-H4): the store's free text is
//! what the memory store does not keep, so what the plan says of it is shown here and not on the memory store. The history is the
//! stand-in repository of `removal_plan.rs`.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use inklkunn_core::message::{Actor, BlockId, Message, Summary, SystemLabel};
use inklkunn_core::removal::redact::redact;
use inklkunn_core::removal::{AuthorLink, Plan, PlanInputs, Refusal, plan, report};
use inklkunn_prikk::Storage;
use inklkunn_prikk::storage::{Change, HistoryBlock};
use inklkunn_store::access::Role;
use inklkunn_store::governance::Actor as GovernanceActor;
use inklkunn_store::{
    Account, AccountId, AccountStore, Base, ClaimCommentRecord, ClaimThreadStore, CommentId,
    CommentRecord, DisplayName, FileChange, GovernanceStore, HiddenItem, HiddenItemKind,
    HiddenParts, NewWiki, ProposalChange, ProposalId, ProposalOp, ProposalRecord, ProposalState,
    ProposalStore, ProposalTransition, REMOVED_TEXT, ReasonCategory, Rename, RevisionContent,
    RevisionRecord, Slug, SqliteStore, TombstoneAct, TombstoneActId, TombstoneEvent,
    TombstoneEventId, WikiRecord, WikiStore,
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
const KIM: &str = "019a0000-0000-7000-8000-0000000000a3";
const MONA: &str = "019a0000-0000-7000-8000-0000000000a7";
const P1: &str = "019a0000-0000-7000-8000-000000000e01";
const P2: &str = "019a0000-0000-7000-8000-000000000e02";
const P3: &str = "019a0000-0000-7000-8000-000000000e03";
const OPEN: &str = "019a0000-0000-7000-8000-000000000e11";
const CLOSED: &str = "019a0000-0000-7000-8000-000000000e12";
const DRAFT: &str = "019a0000-0000-7000-8000-000000000e13";
const HIDDEN: &str = "019a0000-0000-7000-8000-000000000e14";

/// What the removed change wrote: three lines of its own.
const SECRET: &str = "---\ntitle: Two\nid: p2\n---\n\nKim's private remark about the neighbour at number nine, said twice.\nA second private line that is Kim's own.\nAnd a third one, said in confidence.\n";
const SUMMARY_B1: &str = "Kim writes the private remarks";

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
            &proposal(SUMMARY_B1, P1, (KIM, "Kim"), B0),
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
    store: std::sync::Arc<SqliteStore>,
    wiki: WikiRecord,
    sealed: BTreeSet<String>,
}

fn rig() -> Rig {
    let store = std::sync::Arc::new(SqliteStore::open_in_memory().unwrap());
    let wiki = store
        .create(NewWiki::new(
            Slug::new("notes").unwrap(),
            DisplayName::new("Notes").unwrap(),
        ))
        .unwrap();
    for (id, name) in [(ANN, "Ann"), (BEN, "Ben"), (KIM, "Kim"), (MONA, "Mona")] {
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

fn item(kind: HiddenItemKind, id: &str, reference: Option<&str>) -> HiddenItem {
    HiddenItem {
        kind,
        id: id.to_owned(),
        reference: reference.map(str::to_owned),
    }
}

const CONTENT: HiddenParts = HiddenParts {
    content: true,
    summary: false,
    author: false,
};
const ALL: HiddenParts = HiddenParts {
    content: true,
    summary: true,
    author: true,
};

fn make(r: &Rig, storage: &dyn Storage, acts: &[&TombstoneActId]) -> Plan {
    let ids: Vec<String> = acts.iter().map(|a| a.to_string()).collect();
    let repo = PathBuf::from("/nowhere");
    let inputs = PlanInputs {
        own_act: None,
        wiki: &r.wiki,
        repo: Path::new(&repo),
        storage,
        gov: &*r.store,
        proposals: &*r.store,
        removals: &*r.store,
        sealed: &r.sealed,
        flagged: false,
        unfinished_retirement: false,
        prikk: "prikk 0.67.0".to_owned(),
        repository_format: Some(10),
        made_format: None,
    };
    plan(&inputs, &ids).unwrap()
}

fn words(p: &Plan) -> String {
    report(p, "notes", &|t| format!("@{t}"), Some("key.digest"), false).join("\n")
}

fn content_of(text: &str) -> RevisionContent {
    RevisionContent {
        base: Base {
            state_id: "s".repeat(8),
            block_id: B3.to_owned(),
        },
        files: vec![FileChange {
            path: "pages/Two.md".to_owned(),
            text: Some(text.to_owned()),
        }],
        renames: Vec::new(),
        minor: false,
        automated: false,
    }
}

fn record(id: &str, author: &str, summary: &str, state: ProposalState) -> ProposalRecord {
    ProposalRecord {
        id: ProposalId::parse(id).unwrap(),
        wiki: inklkunn_store::WikiId::new(),
        view: "heads/main".to_owned(),
        state,
        author: AccountId::parse(author).unwrap().into(),
        summary: summary.to_owned(),
        sources: Vec::new(),
        superseded_by: None,
        created_at: 10,
        updated_at: 10,
        submitted_at: None,
        closed_at: None,
    }
}

fn step(
    id: &str,
    op: ProposalOp,
    from: Option<ProposalState>,
    to: ProposalState,
) -> ProposalTransition {
    ProposalTransition {
        proposal: ProposalId::parse(id).unwrap(),
        op,
        from,
        to,
        actor: AccountId::parse(ANN).unwrap().into(),
        reason: matches!(to, ProposalState::Declined).then(|| "no".to_owned()),
        at: 11,
    }
}

/// A proposal in `state` whose revision 1 says `text`; a draft stays one.
fn propose(r: &Rig, id: &str, summary: &str, text: &str, state: ProposalState) {
    propose_sourced(r, id, summary, &[], text, state);
}

/// The same, with the sources the proposal named.
fn propose_sourced(
    r: &Rig,
    id: &str,
    summary: &str,
    sources: &[&str],
    text: &str,
    state: ProposalState,
) {
    let mut rec = record(id, ANN, summary, ProposalState::Draft);
    rec.wiki = r.wiki.id.clone();
    rec.sources = sources.iter().map(|s| (*s).to_owned()).collect();
    r.store
        .create_proposal(
            &rec,
            &content_of(text),
            &step(id, ProposalOp::Create, None, ProposalState::Draft),
        )
        .unwrap();
    if state == ProposalState::Draft {
        return;
    }
    let held = ProposalState::HeldForReview;
    r.store
        .change_proposal(&ProposalChange {
            transition: step(id, ProposalOp::Submit, Some(ProposalState::Draft), held),
            text: None,
            revision: Some(RevisionRecord {
                proposal: ProposalId::parse(id).unwrap(),
                seq: 1,
                content: content_of(text),
                created_at: 11,
            }),
            superseded_by: None,
        })
        .unwrap();
    if state != held {
        r.store
            .change_proposal(&ProposalChange {
                transition: step(id, ProposalOp::Decline, Some(held), state),
                text: None,
                revision: None,
                superseded_by: None,
            })
            .unwrap();
    }
}

fn comment(r: &Rig, id: &str, proposal: &str, body: &str) -> CommentId {
    comment_on(r, id, proposal, 1, body)
}

/// A comment on revision `revision` (the latest when it is made).
fn comment_on(r: &Rig, id: &str, proposal: &str, revision: u32, body: &str) -> CommentId {
    let cid = CommentId::parse(id).unwrap();
    r.store
        .add_comment(
            &CommentRecord {
                id: cid.clone(),
                proposal: ProposalId::parse(proposal).unwrap(),
                revision,
                author: AccountId::parse(ANN).unwrap().into(),
                parent: None,
                body: body.to_owned(),
                anchor: None,
                created_at: 12,
            },
            &[
                ProposalState::HeldForReview,
                ProposalState::Declined,
                ProposalState::NeedsRevision,
            ],
        )
        .unwrap();
    cid
}

fn cell<'a>(
    p: &'a Plan,
    table: &str,
    column: &str,
) -> Option<&'a inklkunn_core::removal::types::CellHit> {
    p.cells
        .iter()
        .find(|c| c.table == table && c.column == column)
}

/// **RM-H4: the store measure, on the real store.** An open proposal that holds the removed text refuses and is named; a draft and a
/// closed proposal that hold it are redacted; a near copy is listed with the removed revision's line numbers and redacted by nothing.
#[test]
fn an_open_proposal_holding_the_text_refuses_a_draft_and_a_closed_one_are_redacted_and_a_near_copy_is_listed()
 {
    let r = rig();
    propose(
        &r,
        OPEN,
        "an open one",
        SECRET,
        ProposalState::HeldForReview,
    );
    propose(&r, CLOSED, "a closed one", SECRET, ProposalState::Declined);
    propose(&r, DRAFT, "a draft", SECRET, ProposalState::Draft);
    // A near copy: a run of eight words of one removed line, in a closed proposal's comment.
    comment(
        &r,
        "019a0000-0000-7000-8000-0000000000c2",
        CLOSED,
        "Someone said: private remark about the neighbour at number nine, said twice - overheard.",
    );
    let act = hide(&r, item(HiddenItemKind::PageRevision, B1, None), CONTENT);
    let p = make(&r, &stand(), &[&act]);
    assert!(
        p.refusals
            .iter()
            .any(|f| matches!(f, Refusal::OpenProposal { proposal, .. } if proposal == OPEN)),
        "{:?}",
        p.refusals
    );
    assert!(
        !p.refusals
            .iter()
            .any(|f| matches!(f, Refusal::OpenProposal { proposal, .. } if proposal != OPEN)),
        "only the open proposal refuses: {:?}",
        p.refusals
    );
    let revision = |id: &str| {
        p.cells.iter().find(|c| {
            c.table == "proposal_revisions" && c.key.first().map(String::as_str) == Some(id)
        })
    };
    assert!(revision(CLOSED).is_some_and(|c| c.redacted));
    assert!(
        revision(OPEN).is_some_and(|c| !c.redacted),
        "listed, not redacted"
    );
    let draft = p
        .cells
        .iter()
        .find(|c| c.table == "proposal_drafts" && c.key.first().map(String::as_str) == Some(DRAFT));
    assert!(draft.is_some_and(|c| c.redacted));
    // The near copy is listed with line numbers of the removed revision (the first removed line is line 6) and not redacted.
    let near = cell(&p, "proposal_comments", "body").expect("the comment is listed");
    assert!(!near.redacted && near.lines.contains(&6), "{near:?}");
    // Nothing of any of it is in the report.
    let said = words(&p);
    for never in ["private remark", "overheard", "second private line"] {
        assert!(!said.contains(never), "{never}");
    }
}

/// **RM-H1: the act's own items are redacted cells**, by the part the act hid, one for each kind of item.
#[test]
fn the_cells_of_the_items_an_act_hides_are_redacted_whole_for_each_part_it_hid() {
    let r = rig();
    propose(
        &r,
        HIDDEN,
        "the summary that goes",
        "A revision that says what no page does.\n",
        ProposalState::Declined,
    );
    let said = comment(
        &r,
        "019a0000-0000-7000-8000-0000000000c3",
        HIDDEN,
        "Kim's own words, hidden by an act.",
    );
    r.store
        .add_claim_comment(&ClaimCommentRecord {
            id: CommentId::parse("019a0000-0000-7000-8000-0000000000c4").unwrap(),
            wiki: r.wiki.id.clone(),
            claim: "019a0000-0000-7000-8000-000000000c01".to_owned(),
            author: AccountId::parse(ANN).unwrap().into(),
            parent: None,
            body: "A claim comment that is hidden.".to_owned(),
            created_at: 1_700_000_000,
        })
        .unwrap();
    let a_comment = hide(
        &r,
        item(HiddenItemKind::ProposalComment, &said.to_string(), None),
        CONTENT,
    );
    let a_claim = hide(
        &r,
        item(
            HiddenItemKind::ClaimComment,
            "019a0000-0000-7000-8000-0000000000c4",
            None,
        ),
        CONTENT,
    );
    let a_revision = hide(
        &r,
        item(HiddenItemKind::ProposalRevision, HIDDEN, Some("1")),
        ALL,
    );
    let p = make(&r, &stand(), &[&a_comment, &a_claim, &a_revision]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    for (table, column) in [
        ("proposal_comments", "body"),
        ("claim_comments", "body"),
        ("proposal_revisions", "content"),
        ("proposals", "summary"),
    ] {
        let hit = cell(&p, table, column).unwrap_or_else(|| panic!("{table}.{column}"));
        assert!(hit.redacted && hit.whole, "{table}.{column}: {hit:?}");
    }
    let inner = p
        .inner
        .as_deref()
        .expect("the plan keeps what the run builds from");
    let done = redact(inner, &p.cells, &[]);
    let value = |table: &str, column: &str| {
        done.redactions
            .iter()
            .find(|c| c.table == table && c.column == column)
            .map(|c| c.value.clone())
    };
    assert_eq!(
        value("proposal_comments", "body").as_deref(),
        Some(REMOVED_TEXT)
    );
    assert_eq!(
        value("claim_comments", "body").as_deref(),
        Some(REMOVED_TEXT)
    );
    assert_eq!(value("proposals", "summary").as_deref(), Some(REMOVED_TEXT));
    let content = done
        .contents
        .iter()
        .find(|c| c.proposal == HIDDEN && c.revision == Some(1))
        .expect("the revision's content");
    assert!(
        content
            .content
            .files
            .iter()
            .all(|f| f.text.as_deref() == Some(REMOVED_TEXT)),
        "every page of the revision is taken out and the paths stay: {:?}",
        content.content.files
    );
    assert_eq!(content.content.files.len(), 1);
    assert_eq!(content.content.files[0].path, "pages/Two.md");
}

/// **RM-H1: the content part alone** leaves the summary alone, and a hidden item the store has no row of is refused.
#[test]
fn only_the_parts_an_act_hid_are_redacted_and_an_item_with_no_row_is_refused() {
    let r = rig();
    propose(
        &r,
        HIDDEN,
        "a summary that stays",
        SECRET,
        ProposalState::Declined,
    );
    let a = hide(
        &r,
        item(HiddenItemKind::ProposalRevision, HIDDEN, Some("1")),
        CONTENT,
    );
    let p = make(&r, &stand(), &[&a]);
    assert!(cell(&p, "proposal_revisions", "content").is_some_and(|c| c.redacted));
    assert!(cell(&p, "proposals", "summary").is_none_or(|c| !c.whole));
    // An item of which the store holds nothing.
    let missing = hide(
        &r,
        item(
            HiddenItemKind::ProposalComment,
            "019a0000-0000-7000-8000-0000000000cf",
            None,
        ),
        CONTENT,
    );
    let p = make(&r, &stand(), &[&missing]);
    assert!(
        p.refusals
            .iter()
            .any(|f| matches!(f, Refusal::ItemNotFound { .. })),
        "{:?}",
        p.refusals
    );
    assert!(words(&p).contains("holds no row"), "{}", words(&p));
}

/// **RM-H1: the latest revision of an open proposal cannot be taken out from under it.**
#[test]
fn the_latest_revision_of_an_open_proposal_refuses_to_be_redacted() {
    let r = rig();
    propose(
        &r,
        OPEN,
        "an open one",
        SECRET,
        ProposalState::HeldForReview,
    );
    let a = hide(
        &r,
        item(HiddenItemKind::ProposalRevision, OPEN, Some("1")),
        CONTENT,
    );
    let p = make(&r, &stand(), &[&a]);
    assert!(
        p.refusals
            .iter()
            .any(|f| matches!(f, Refusal::OpenProposal { proposal, .. } if proposal == OPEN)),
        "{:?}",
        p.refusals
    );
}

/// **RM-H2: a name is a word, and a free text that has it is listed and never changed.**
#[test]
fn a_removed_name_is_listed_where_it_is_a_word_and_never_where_it_is_part_of_one_and_no_free_text_is_changed()
 {
    let r = rig();
    propose(
        &r,
        CLOSED,
        "a closed one",
        "Ann: no change to the page's own words at all.\n",
        ProposalState::Declined,
    );
    comment(
        &r,
        "019a0000-0000-7000-8000-0000000000c5",
        CLOSED,
        "Thanks, Kim, for the skim of the Kimono page.",
    );
    comment(
        &r,
        "019a0000-0000-7000-8000-0000000000c6",
        CLOSED,
        "A skim of the Kimono page, no name at all.",
    );
    let act = hide(&r, item(HiddenItemKind::PageRevision, B1, None), ALL);
    let p = make(&r, &stand(), &[&act]);
    let named: Vec<_> = p
        .strings
        .iter()
        .filter_map(|s| match &s.at {
            inklkunn_core::removal::types::StringPlace::Cell { table, key, .. }
                if *table == "proposal_comments" =>
            {
                Some(key.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        named.len(),
        1,
        "only the comment that has Kim as a word: {named:?}"
    );
    // Listed, not redacted: no cell is changed because of a name or a summary.
    assert!(
        p.cells.iter().all(|c| !c.redacted),
        "free text is never changed by a name: {:?}",
        p.cells
    );
    let inner = p.inner.as_deref().unwrap();
    let done = redact(inner, &p.cells, &[]);
    assert!(done.redactions.is_empty() && done.contents.is_empty());
}

/// **RM-H2: the acceptor is a needle only where it is the same account.** B1's acceptor is Ben, its author is Kim.
#[test]
fn another_accounts_acceptance_is_not_a_name_the_removal_looks_for() {
    let r = rig();
    propose(
        &r,
        CLOSED,
        "a closed one",
        "Nothing.\n",
        ProposalState::Declined,
    );
    comment(
        &r,
        "019a0000-0000-7000-8000-0000000000c7",
        CLOSED,
        "Ben accepted it, as the message says.",
    );
    let act = hide(&r, item(HiddenItemKind::PageRevision, B1, None), ALL);
    let p = make(&r, &stand(), &[&act]);
    assert!(
        !p.strings.iter().any(|s| matches!(
            &s.at,
            inklkunn_core::removal::types::StringPlace::Cell { table, .. } if *table == "proposal_comments"
        )),
        "Ben is not what is removed: {:?}",
        p.strings
    );
}

/// A closed proposal whose `sources` hold `sources`.
fn propose_with_sources(r: &Rig, id: &str, sources: &[&str]) {
    let mut rec = record(id, ANN, "a closed one", ProposalState::Draft);
    rec.wiki = r.wiki.id.clone();
    rec.sources = sources.iter().map(|s| (*s).to_owned()).collect();
    r.store
        .create_proposal(
            &rec,
            &content_of("Nothing of the removed text.\n"),
            &step(id, ProposalOp::Create, None, ProposalState::Draft),
        )
        .unwrap();
    let held = ProposalState::HeldForReview;
    r.store
        .change_proposal(&ProposalChange {
            transition: step(id, ProposalOp::Submit, Some(ProposalState::Draft), held),
            text: None,
            revision: Some(RevisionRecord {
                proposal: ProposalId::parse(id).unwrap(),
                seq: 1,
                content: content_of("Nothing of the removed text.\n"),
                created_at: 11,
            }),
            superseded_by: None,
        })
        .unwrap();
    r.store
        .change_proposal(&ProposalChange {
            transition: step(id, ProposalOp::Decline, Some(held), ProposalState::Declined),
            text: None,
            revision: None,
            superseded_by: None,
        })
        .unwrap();
}

/// A comment of a closed proposal with an anchor.
fn anchored(r: &Rig, id: &str, proposal: &str, body: &str, quote: (&str, &str, &str)) -> CommentId {
    let cid = CommentId::parse(id).unwrap();
    r.store
        .add_comment(
            &CommentRecord {
                id: cid.clone(),
                proposal: ProposalId::parse(proposal).unwrap(),
                revision: 1,
                author: AccountId::parse(ANN).unwrap().into(),
                parent: None,
                body: body.to_owned(),
                anchor: Some(inklkunn_store::Anchor {
                    page: "pages/Two.md".to_owned(),
                    block_id: Some("blk-1".to_owned()),
                    quote: Some(inklkunn_store::Quote {
                        exact: quote.0.to_owned(),
                        prefix: quote.1.to_owned(),
                        suffix: quote.2.to_owned(),
                    }),
                    ordinal: 3,
                }),
                created_at: 12,
            },
            &[
                ProposalState::HeldForReview,
                ProposalState::Declined,
                ProposalState::NeedsRevision,
            ],
        )
        .unwrap();
    cid
}

/// **RM-I1: a cell of JSON is redacted as what it holds, over the real store**: a closed proposal's sources that hold the removed
/// text come out with the lines replaced, and the JSON is still the array it was.
#[test]
fn the_sources_of_a_closed_proposal_that_hold_the_removed_text_are_redacted_inside_the_json() {
    let r = rig();
    propose_with_sources(&r, CLOSED, &[SECRET, "https://example.org/kept"]);
    let act = hide(&r, item(HiddenItemKind::PageRevision, B1, None), CONTENT);
    let p = make(&r, &stand(), &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    let hit = cell(&p, "proposals", "sources").expect("the sources are measured");
    assert!(hit.redacted, "{hit:?}");
    let inner = p.inner.as_deref().unwrap();
    let done = redact(inner, &p.cells, &[]);
    let value = done
        .redactions
        .iter()
        .find(|c| c.table == "proposals" && c.column == "sources")
        .map(|c| c.value.clone())
        .expect("a redaction of the sources");
    let list: Vec<String> = serde_json::from_str(&value).expect("still an array of strings");
    assert_eq!(list.len(), 2, "{list:?}");
    assert!(
        list[0]
            .lines()
            .filter(|l| !l.is_empty())
            .all(|l| l == REMOVED_TEXT),
        "each removed line is replaced, inside the string: {:?}",
        list[0]
    );
    assert_eq!(list[1], "https://example.org/kept");
    assert!(!value.contains("private"), "{value}");
}

/// **RM-I3: the anchor of a comment a hide covers by content goes with its quote, and its page and block are no one's words.**
#[test]
fn a_hidden_comments_anchor_quote_is_redacted_and_its_page_and_block_are_not() {
    let r = rig();
    propose(
        &r,
        CLOSED,
        "a closed one",
        "Nothing of the removed text.\n",
        ProposalState::Declined,
    );
    let said = anchored(
        &r,
        "019a0000-0000-7000-8000-0000000000c8",
        CLOSED,
        "Words that a moderator hid.",
        ("Kim's own words, quoted", "before it", "after it"),
    );
    let act = hide(
        &r,
        item(HiddenItemKind::ProposalComment, &said.to_string(), None),
        CONTENT,
    );
    let p = make(&r, &stand(), &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    let anchor = cell(&p, "proposal_comments", "anchor").expect("the anchor is a cell of the hide");
    assert!(anchor.redacted && anchor.whole, "{anchor:?}");
    let inner = p.inner.as_deref().unwrap();
    let done = redact(inner, &p.cells, &[]);
    let value = done
        .redactions
        .iter()
        .find(|c| c.table == "proposal_comments" && c.column == "anchor")
        .map(|c| c.value.clone())
        .expect("a redaction of the anchor");
    assert!(!value.contains("Kim's own words"), "{value}");
    assert!(
        !value.contains("before it") && !value.contains("after it"),
        "{value}"
    );
    assert!(
        value.contains("pages/Two.md")
            && value.contains("blk-1")
            && value.contains("\"ordinal\":3"),
        "the page, the block and the ordinal are kept: {value}"
    );
}

/// **RM-I3: an anchor is not measured as removed text by its page or its block id**, only its quote is a text of a person's.
#[test]
fn an_anchors_page_path_is_never_taken_for_removed_text() {
    let r = rig();
    propose(
        &r,
        CLOSED,
        "a closed one",
        "Nothing of the removed text.\n",
        ProposalState::Declined,
    );
    // The page path of the anchor is the removed revision's own path; nothing in the quote is.
    anchored(
        &r,
        "019a0000-0000-7000-8000-0000000000c9",
        CLOSED,
        "An ordinary remark.",
        ("an ordinary quote", "a", "b"),
    );
    let act = hide(&r, item(HiddenItemKind::PageRevision, B1, None), CONTENT);
    let p = make(&r, &stand(), &[&act]);
    assert!(
        cell(&p, "proposal_comments", "anchor").is_none(),
        "{:?}",
        p.cells
    );
}

/// **RM-I2: a summary one act hides, found in another act's hidden summary, is no reason for a part replacement**: the cell the first
/// act hides stays replaced whole.
#[test]
fn a_cell_an_act_hides_whole_stays_whole_when_another_acts_text_is_found_in_it() {
    let r = rig();
    propose(
        &r,
        HIDDEN,
        "Ann edits the second page, and says Kim writes the private remarks too",
        "A revision that says what no page does.\n",
        ProposalState::Declined,
    );
    let first = hide(
        &r,
        item(HiddenItemKind::ProposalRevision, HIDDEN, Some("1")),
        ALL,
    );
    let second = hide(&r, item(HiddenItemKind::PageRevision, B1, None), ALL);
    let p = make(&r, &stand(), &[&first, &second]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    let summary = cell(&p, "proposals", "summary").expect("the summary");
    assert!(summary.redacted && summary.whole, "{summary:?}");
    let inner = p.inner.as_deref().unwrap();
    let done = redact(inner, &p.cells, &[]);
    let value = done
        .redactions
        .iter()
        .find(|c| c.table == "proposals" && c.column == "summary")
        .map(|c| c.value.clone())
        .unwrap();
    assert_eq!(value, REMOVED_TEXT);
    // And it is not also *found* as a place the second act's summary stands: a cell that is removed whole is not measured.
    assert!(
        !p.strings.iter().any(|s| matches!(
            &s.at,
            inklkunn_core::removal::types::StringPlace::Cell { table, .. } if *table == "proposals"
        )),
        "a cell an act hides is not listed as a place a string was found: {:?}",
        p.strings
    );
}

/// **RM-I5: a proposal's revision is measured by what it edits**, not by the whole page it carries: a hidden revision that is the page
/// as it stands with one line added has that one line as removed text, so another revision that carries the page as it stands (the
/// lines the two share) is not a holder of it and is not even listed.
#[test]
fn a_hidden_revision_that_edits_one_line_of_a_page_has_that_one_line_as_removed_text() {
    let r = rig();
    propose(
        &r,
        HIDDEN,
        "the one that edits",
        "---\ntitle: Two\nid: p2\n---\n\nThe harbour opens at six.\nA fresh private line written by Ann alone.\n",
        ProposalState::Declined,
    );
    propose(
        &r,
        CLOSED,
        "the one that carries the page as it stands",
        "---\ntitle: Two\nid: p2\n---\n\nThe harbour opens at six.\n",
        ProposalState::Declined,
    );
    comment(
        &r,
        "019a0000-0000-7000-8000-0000000000ca",
        CLOSED,
        "A fresh private line written by Ann alone.",
    );
    let act = hide(
        &r,
        item(HiddenItemKind::ProposalRevision, HIDDEN, Some("1")),
        CONTENT,
    );
    let p = make(&r, &stand(), &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    let of_closed = |table: &str| {
        p.cells
            .iter()
            .find(|c| c.table == table && c.key.first().map(String::as_str) == Some(CLOSED))
    };
    assert!(
        of_closed("proposal_revisions").is_none(),
        "the page as it stands shares only what the edit did not add: {:?}",
        p.cells
    );
    let said = cell(&p, "proposal_comments", "body").expect("the comment that has the edited line");
    assert!(
        said.redacted && said.lines == vec![7],
        "the edited line alone is the removed text, and the comment that is that line holds it: {said:?}"
    );
}

/// **RM-I11, RM-I12: the new refusals say what to do, and name no text.**
#[test]
fn the_new_refusals_have_sentences_that_name_no_text() {
    let one = Refusal::RemovedUnreadable {
        act: "act-1".to_owned(),
        block: B1.to_owned(),
    }
    .sentence();
    assert!(one.contains("act-1") && !one.contains("Kim"), "{one}");
    let two = Refusal::CellUnreadable {
        table: "proposals",
        column: "sources",
        key: vec![CLOSED.to_owned()],
    }
    .sentence();
    assert!(
        two.contains("proposals") && two.contains("sources"),
        "{two}"
    );
}

// ---- RM-J1: the redacted value is measured again; RM-J2: what a revision removes; RM-J6 ----

/// The removed paragraph of `SECRET` on one line, with the front matter lines whole beside it.
const QUOTED: &str = "---\ntitle: Two\nid: p2\n---\n\nKim's private remark about the neighbour at number nine, said twice. A second private line that is Kim's own. And a third one, said in confidence.\n";
/// The same paragraph set at another width.
const WRAPPED: &str = "---\ntitle: Two\nid: p2\n---\n\nKim's private remark about the neighbour at number\nnine, said twice. A second private line that is\nKim's own. And a third one, said in confidence.\n";

fn value_of(p: &Plan, table: &str, column: &str) -> Option<String> {
    let inner = p.inner.as_deref()?;
    redact(inner, &p.cells, &[])
        .redactions
        .iter()
        .find(|c| c.table == table && c.column == column)
        .map(|c| c.value.clone())
}

#[test]
fn a_comment_that_quotes_the_removed_paragraph_on_one_line_or_set_again_is_replaced_whole() {
    for (n, body) in [QUOTED, WRAPPED].into_iter().enumerate() {
        let r = rig();
        propose(
            &r,
            CLOSED,
            "a closed one",
            "Nothing.\n",
            ProposalState::Declined,
        );
        comment(
            &r,
            &format!("019a0000-0000-7000-8000-0000000000d{n}"),
            CLOSED,
            body,
        );
        let act = hide(&r, item(HiddenItemKind::PageRevision, B1, None), CONTENT);
        let p = make(&r, &stand(), &[&act]);
        assert!(p.refusals.is_empty(), "{:?}", p.refusals);
        let hit = cell(&p, "proposal_comments", "body").expect("the comment is measured");
        assert!(hit.redacted, "{n}: it holds the removed text: {hit:?}");
        let value = value_of(&p, "proposal_comments", "body").expect("a redaction of the body");
        assert!(
            !value.contains("private remark") && !value.contains("private line"),
            "{n}: counted as redacted and not written back as it was: {value:?}"
        );
        assert_ne!(value, body, "{n}");
        assert_eq!(
            value, REMOVED_TEXT,
            "{n}: what the measure still found goes whole"
        );
    }
}

#[test]
fn an_overlaps_theirs_and_an_anchors_exact_that_hold_the_removed_paragraph_come_out_whole() {
    use inklkunn_store::{ActStore, OverlapRecord, OverlapText};
    let r = rig();
    propose(
        &r,
        CLOSED,
        "a closed one",
        "Nothing.\n",
        ProposalState::Declined,
    );
    r.store
        .record_overlap(&OverlapRecord {
            proposal: ProposalId::parse(CLOSED).unwrap(),
            revision: 1,
            tip_block: B3.to_owned(),
            texts: vec![OverlapText {
                page: "pages/Two.md".to_owned(),
                place: "page".to_owned(),
                base: None,
                theirs: Some(QUOTED.to_owned()),
                ours: Some("an ordinary text".to_owned()),
            }],
            created_at: 13,
        })
        .unwrap();
    anchored(
        &r,
        "019a0000-0000-7000-8000-0000000000e0",
        CLOSED,
        "An ordinary remark.",
        (QUOTED, "before", "after"),
    );
    let act = hide(&r, item(HiddenItemKind::PageRevision, B1, None), CONTENT);
    let p = make(&r, &stand(), &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    let overlaps = value_of(&p, "proposal_overlaps", "texts").expect("the overlap is redacted");
    assert!(!overlaps.contains("private remark"), "{overlaps}");
    assert!(
        overlaps.contains("pages/Two.md") && overlaps.contains("an ordinary text"),
        "the page and the other texts are kept: {overlaps}"
    );
    let anchor = value_of(&p, "proposal_comments", "anchor").expect("the anchor is redacted");
    assert!(!anchor.contains("private remark"), "{anchor}");
    assert!(
        anchor.contains("pages/Two.md")
            && anchor.contains("blk-1")
            && anchor.contains("\"ordinal\":3"),
        "{anchor}"
    );
}

/// **RM-J2: revision N is measured against revision N−1** of its proposal: revision 2 is revision 1 and one line, and hiding revision 2
/// removes that line; revision 1's lines are not removed text.
#[test]
fn a_hidden_second_revision_removes_the_line_it_added_to_the_first_and_not_the_first() {
    let r = rig();
    let first = "---\ntitle: Two\nid: p2\n---\n\nThe harbour opens at six.\nAnn's ordinary line.\n";
    let second = format!("{first}A line only the second revision wrote, in confidence.\n");
    propose(
        &r,
        HIDDEN,
        "two revisions",
        first,
        ProposalState::HeldForReview,
    );
    // The comment that is revision 2's added line holds it; the comment that is revision 1's own line holds nothing of it.
    comment(
        &r,
        "019a0000-0000-7000-8000-0000000000f0",
        HIDDEN,
        "A line only the second revision wrote, in confidence.",
    );
    comment(
        &r,
        "019a0000-0000-7000-8000-0000000000f1",
        HIDDEN,
        "Ann's ordinary line.",
    );
    // A second revision (the proposal goes back and forward).
    r.store
        .change_proposal(&ProposalChange {
            transition: step(
                HIDDEN,
                ProposalOp::Decline,
                Some(ProposalState::HeldForReview),
                ProposalState::Declined,
            ),
            text: None,
            revision: None,
            superseded_by: None,
        })
        .unwrap();
    r.store
        .change_proposal(&ProposalChange {
            transition: step(
                HIDDEN,
                ProposalOp::Submit,
                Some(ProposalState::Declined),
                ProposalState::HeldForReview,
            ),
            text: None,
            revision: Some(RevisionRecord {
                proposal: ProposalId::parse(HIDDEN).unwrap(),
                seq: 2,
                content: content_of(&second),
                created_at: 14,
            }),
            superseded_by: None,
        })
        .unwrap();
    r.store
        .change_proposal(&ProposalChange {
            transition: step(
                HIDDEN,
                ProposalOp::Decline,
                Some(ProposalState::HeldForReview),
                ProposalState::Declined,
            ),
            text: None,
            revision: None,
            superseded_by: None,
        })
        .unwrap();
    let act = hide(
        &r,
        item(HiddenItemKind::ProposalRevision, HIDDEN, Some("2")),
        CONTENT,
    );
    let p = make(&r, &stand(), &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    let listed: Vec<_> = p
        .cells
        .iter()
        .filter(|c| c.table == "proposal_comments" && c.column == "body")
        .collect();
    assert_eq!(
        listed.len(),
        1,
        "only the comment that is the line revision 2 added: {listed:?}"
    );
    assert!(listed[0].redacted, "{listed:?}");
    // Revision 1 is not removed text and is not touched.
    assert!(
        !p.cells
            .iter()
            .any(|c| c.table == "proposal_revisions"
                && c.key.get(1).map(String::as_str) == Some("1")),
        "{:?}",
        p.cells
    );
}

/// **RM-J2: what a revision is measured against that cannot be read refuses, naming the revision.** A revision whose base page prikk
/// cannot answer for (here: a base block the stand does not hold) is no longer counted as all added.
#[test]
fn a_hidden_revision_whose_base_cannot_be_read_refuses_and_names_the_revision() {
    let r = rig();
    let mut content = content_of("---\ntitle: Two\nid: p2\n---\n\nA line in confidence.\n");
    content.base.block_id =
        "b10c00000000000000000000000000000000000000000000000000000000dead".to_owned();
    let mut rec = record(HIDDEN, ANN, "a closed one", ProposalState::Draft);
    rec.wiki = r.wiki.id.clone();
    r.store
        .create_proposal(
            &rec,
            &content,
            &step(HIDDEN, ProposalOp::Create, None, ProposalState::Draft),
        )
        .unwrap();
    let held = ProposalState::HeldForReview;
    r.store
        .change_proposal(&ProposalChange {
            transition: step(HIDDEN, ProposalOp::Submit, Some(ProposalState::Draft), held),
            text: None,
            revision: Some(RevisionRecord {
                proposal: ProposalId::parse(HIDDEN).unwrap(),
                seq: 1,
                content,
                created_at: 11,
            }),
            superseded_by: None,
        })
        .unwrap();
    r.store
        .change_proposal(&ProposalChange {
            transition: step(
                HIDDEN,
                ProposalOp::Decline,
                Some(held),
                ProposalState::Declined,
            ),
            text: None,
            revision: None,
            superseded_by: None,
        })
        .unwrap();
    let act = hide(
        &r,
        item(HiddenItemKind::ProposalRevision, HIDDEN, Some("1")),
        CONTENT,
    );
    let p = make(
        &r,
        &stand().unreadable_at("b10c00000000000000000000000000000000000000000000000000000000dead"),
        &[&act],
    );
    assert!(
        p.refusals.iter().any(|f| matches!(
            f,
            Refusal::RevisionBaseUnreadable { revision, .. } if revision == &format!("{HIDDEN}:1")
        )),
        "{:?}",
        p.refusals
    );
    assert!(
        words(&p).contains("could not be read"),
        "the refusal has its sentence"
    );
}

/// **RM-J6: a comment hidden for its author only is measured like any other cell**, and its body is not the removal.
#[test]
fn a_comment_hidden_for_its_author_only_has_its_body_measured_like_any_other() {
    let r = rig();
    propose(
        &r,
        CLOSED,
        "a closed one",
        "Nothing.\n",
        ProposalState::Declined,
    );
    let said = comment(&r, "019a0000-0000-7000-8000-0000000000f2", CLOSED, QUOTED);
    let by_author = hide(
        &r,
        item(HiddenItemKind::ProposalComment, &said.to_string(), None),
        HiddenParts {
            content: false,
            summary: false,
            author: true,
        },
    );
    let page = hide(&r, item(HiddenItemKind::PageRevision, B1, None), CONTENT);
    let p = make(&r, &stand(), &[&by_author, &page]);
    let body = cell(&p, "proposal_comments", "body").expect("the body is measured");
    assert!(
        body.redacted && !body.whole,
        "measured against the removed page, not removed whole for the author's hide: {body:?}"
    );
}

// ---- RM-K1: an own cell that holds nothing of the item is already removed; RM-K3: a rename; RM-K4: a removed line in a message ----

/// A closed proposal whose revisions are these (revision 1 first), each with a content of its own.
fn revisions(r: &Rig, id: &str, contents: &[RevisionContent]) {
    let mut rec = record(id, ANN, "revisions", ProposalState::Draft);
    rec.wiki = r.wiki.id.clone();
    r.store
        .create_proposal(
            &rec,
            &contents[0],
            &step(id, ProposalOp::Create, None, ProposalState::Draft),
        )
        .unwrap();
    let held = ProposalState::HeldForReview;
    let declined = ProposalState::Declined;
    for (n, content) in contents.iter().enumerate() {
        let from = if n == 0 {
            ProposalState::Draft
        } else {
            declined
        };
        r.store
            .change_proposal(&ProposalChange {
                transition: step(id, ProposalOp::Submit, Some(from), held),
                text: None,
                revision: Some(RevisionRecord {
                    proposal: ProposalId::parse(id).unwrap(),
                    seq: u32::try_from(n + 1).unwrap(),
                    content: content.clone(),
                    created_at: 11,
                }),
                superseded_by: None,
            })
            .unwrap();
        r.store
            .change_proposal(&ProposalChange {
                transition: step(id, ProposalOp::Decline, Some(held), declined),
                text: None,
                revision: None,
                superseded_by: None,
            })
            .unwrap();
    }
}

fn redactions_of(p: &Plan) -> usize {
    p.inner.as_deref().map_or(0, |inner| {
        let out = redact(inner, &p.cells, &[]);
        out.redactions.len() + out.contents.len()
    })
}

#[test]
fn a_comment_an_earlier_removal_already_redacted_is_listed_as_already_removed_and_nothing_is_written_to_it()
 {
    let r = rig();
    propose(
        &r,
        CLOSED,
        "a closed one",
        "Nothing.\n",
        ProposalState::Declined,
    );
    let said = comment(
        &r,
        "019a0000-0000-7000-8000-0000000000c0",
        CLOSED,
        REMOVED_TEXT,
    );
    let act = hide(
        &r,
        item(HiddenItemKind::ProposalComment, &said.to_string(), None),
        CONTENT,
    );
    let p = make(&r, &stand(), &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    assert!(p.is_runnable());
    let hit = cell(&p, "proposal_comments", "body").expect("the body is listed");
    assert!(hit.already && !hit.redacted, "{hit:?}");
    assert_eq!(redactions_of(&p), 0, "the run writes nothing to it");
    assert!(
        words(&p).contains("Already removed: 1 cell(s)"),
        "{}",
        words(&p)
    );
}

#[test]
fn a_hidden_revision_that_only_deleted_pages_is_already_removed_and_nothing_is_written_to_it() {
    let r = rig();
    let mut deleted = content_of("unused");
    deleted.files = vec![FileChange {
        path: "pages/Two.md".to_owned(),
        text: None,
    }];
    revisions(&r, HIDDEN, &[deleted]);
    let act = hide(
        &r,
        item(HiddenItemKind::ProposalRevision, HIDDEN, Some("1")),
        CONTENT,
    );
    let p = make(&r, &stand(), &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    let hit = cell(&p, "proposal_revisions", "content").expect("the revision is listed");
    assert!(hit.already && !hit.redacted, "{hit:?}");
    assert_eq!(redactions_of(&p), 0);
    // A revision with a text is redacted, not already removed: the same act over a revision that wrote.
    let r = rig();
    revisions(&r, HIDDEN, &[content_of("A line in confidence.\n")]);
    let act = hide(
        &r,
        item(HiddenItemKind::ProposalRevision, HIDDEN, Some("1")),
        CONTENT,
    );
    let p = make(&r, &stand(), &[&act]);
    let hit = cell(&p, "proposal_revisions", "content").expect("the revision is listed");
    assert!(hit.redacted && !hit.already, "{hit:?}");
    assert_eq!(redactions_of(&p), 1);
}

/// **RM-K3:** revision 2 renames the page revision 1 edited, and adds one line: only that line is removed, not what revision 1 added.
#[test]
fn a_hidden_revision_that_renames_a_page_the_one_before_edited_removes_only_its_own_line() {
    let r = rig();
    let base = "---\ntitle: Two\nid: p2\n---\n\nThe harbour opens at six.\n";
    let first = format!("{base}A line the first revision added to Two.\n");
    let second = format!("{first}A line only the renaming revision wrote, in confidence.\n");
    let mut one = content_of(&first);
    one.files[0].path = "pages/Two.md".to_owned();
    let mut two = content_of(&second);
    two.files[0].path = "pages/Three.md".to_owned();
    two.renames = vec![Rename {
        from: "pages/Two.md".to_owned(),
        to: "pages/Three.md".to_owned(),
    }];
    revisions(&r, HIDDEN, &[one, two]);
    comment_on(
        &r,
        "019a0000-0000-7000-8000-0000000000c1",
        HIDDEN,
        2,
        "A line the first revision added to Two.",
    );
    comment_on(
        &r,
        "019a0000-0000-7000-8000-0000000000c2",
        HIDDEN,
        2,
        "A line only the renaming revision wrote, in confidence.",
    );
    let act = hide(
        &r,
        item(HiddenItemKind::ProposalRevision, HIDDEN, Some("2")),
        CONTENT,
    );
    let p = make(&r, &stand(), &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    let listed: Vec<_> = p
        .cells
        .iter()
        .filter(|c| c.table == "proposal_comments" && c.column == "body")
        .collect();
    assert_eq!(
        listed.len(),
        1,
        "only the comment that quotes the line revision 2 wrote: {listed:?}"
    );
    assert!(
        !p.cells
            .iter()
            .any(|c| c.table == "proposal_revisions"
                && c.key.get(1).map(String::as_str) == Some("1")),
        "revision 1 is not removed text: {:?}",
        p.cells
    );
}

/// The removed paragraph's second line, as a change's own summary.
const LINE_AS_SUMMARY: &str = "A second private line that is Kim's own.";

/// **RM-K4:** a removed line that the change's own summary repeats stands in the message the rebuild seals, and is listed, never
/// counted as redacted; the content is the only part hidden, so the summary is kept.
#[test]
fn a_removed_line_the_changes_own_summary_repeats_is_listed_in_the_message_and_not_redacted() {
    let r = rig();
    let stand = stand_with_summary();
    let act = hide(&r, item(HiddenItemKind::PageRevision, B1, None), CONTENT);
    let p = make(&r, &stand, &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    assert!(
        p.strings.iter().any(|s| s.what == "line"
            && matches!(&s.at, inklkunn_core::removal::types::StringPlace::Message(m) if m.block == B1)),
        "{:?}",
        p.strings
    );
    let said = words(&p);
    assert!(
        said.contains("a removed line of")
            && said.contains("remove the summary too to take it out"),
        "{said}"
    );
    // Hiding the summary too takes it out: the message no longer holds the line.
    let r = rig();
    let act = hide(&r, item(HiddenItemKind::PageRevision, B1, None), ALL);
    let p = make(&r, &stand_with_summary(), &[&act]);
    assert!(
        !p.strings.iter().any(|s| s.what == "line"),
        "the summary is removed with the content: {:?}",
        p.strings
    );
}

fn stand_with_summary() -> Stand {
    let mut blocks = history();
    blocks[1] = block(
        B1,
        2,
        "a1",
        &proposal(LINE_AS_SUMMARY, P1, (KIM, "Kim"), B0),
        &[("add", "pages/Two.md")],
    );
    Stand::new(Default::default(), blocks)
        .giving(B1, "pages/Two.md", SECRET)
        .giving(
            B3,
            "pages/Two.md",
            "---\ntitle: Two\nid: p2\n---\n\nThe harbour opens at six.\n",
        )
}

/// A system act that sealed the block `block` (or failed), with `message` as the one it kept; its id.
fn system_act(r: &Rig, message: &str, outcome: inklkunn_store::AcceptanceOutcome) -> String {
    use inklkunn_store::{ActStore, SystemActEnd, SystemActId, SystemActKind, SystemActRecord};
    let act = SystemActRecord {
        id: SystemActId::new(),
        wiki: r.wiki.id.clone(),
        view: "heads/main".to_owned(),
        kind: SystemActKind::System,
        base_block: B0.to_owned(),
        message: message.to_owned(),
        message_digest: "b".repeat(64),
        digest: "c".repeat(64),
        bytes: 1,
        created_at: 1_700_000_050,
    };
    r.store.begin_system_act(&act).unwrap();
    r.store
        .finish_system_act(&SystemActEnd {
            act: act.id.clone(),
            outcome,
            at: 1_700_000_051,
        })
        .unwrap();
    act.id.to_string()
}

/// **RM-L1:** the stored copy of a message whose act sealed a block is replaced with the rebuilt message, and the plan does not
/// count it redacted for a removed line it holds (the rebuilt message is measured on its own and listed). The same words in a copy
/// the rewrite does not replace (an act that failed, so sealed nothing) are an ordinary cell and are redacted.
#[test]
fn a_copy_of_a_sealed_acts_message_is_not_counted_redacted_for_a_removed_line_and_one_that_sealed_nothing_is()
 {
    use inklkunn_store::AcceptanceOutcome;
    let r = rig();
    // The removed text whole (more than half of its lines make a cell hold it), then the act's trailer.
    let message = format!("{SECRET}\nKind: system\n");
    let sealed = system_act(
        &r,
        &message,
        AcceptanceOutcome::Sealed {
            block_id: B1.to_owned(),
            patch_id: "a1".to_owned(),
        },
    );
    let failed = system_act(
        &r,
        &message,
        AcceptanceOutcome::Failed {
            word: "not-sealed".to_owned(),
        },
    );
    let act = hide(&r, item(HiddenItemKind::PageRevision, B1, None), CONTENT);
    let p = make(&r, &stand_with_summary(), &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    let cell = |id: &str| {
        p.cells
            .iter()
            .find(|c| {
                c.table == "system_acts"
                    && c.column == "message"
                    && c.key.first().map(String::as_str) == Some(id)
            })
            .unwrap_or_else(|| panic!("no cell for {id}: {:?}", p.cells))
    };
    assert!(
        !cell(&sealed).redacted,
        "a copy the rewrite replaces is not counted redacted: {:?}",
        cell(&sealed)
    );
    assert!(
        cell(&failed).redacted,
        "a copy of an act that sealed nothing stays an ordinary cell: {:?}",
        cell(&failed)
    );
    // The line stands in the message the rebuild seals, and that is listed.
    assert!(
        p.strings.iter().any(|s| s.what == "line"
            && matches!(&s.at, inklkunn_core::removal::types::StringPlace::Message(m) if m.block == B1)),
        "{:?}",
        p.strings
    );
}

/// RFC 013 D-1: a proposal still open keeps its author link, and the plan says so. Once it has closed, a second plan of **the same act**
/// is accepted (it is not refused as already removed) and clears the link; the report of the first says what to do.
#[test]
fn an_act_that_hid_the_author_of_an_open_proposal_is_planned_again_once_it_has_closed_and_then_clears_the_link()
 {
    let r = rig();
    propose(
        &r,
        HIDDEN,
        "a proposal still open",
        "A revision that says what no page does.\n",
        ProposalState::HeldForReview,
    );
    const AUTHOR: HiddenParts = HiddenParts {
        content: false,
        summary: false,
        author: true,
    };
    let act = hide(
        &r,
        item(HiddenItemKind::ProposalRevision, HIDDEN, Some("1")),
        AUTHOR,
    );
    let open = make(&r, &stand(), &[&act]);
    assert!(open.refusals.is_empty(), "{:?}", open.refusals);
    assert_eq!(
        open.acts.iter().map(|a| a.author_link).collect::<Vec<_>>(),
        [AuthorLink::KeptOpen]
    );
    let said = words(&open);
    assert!(
        said.contains("kept, because the proposal is open")
            && said.contains("close it and plan again"),
        "{said}"
    );
    // The proposal closes (declined). The same act, planned again: accepted, and the link is the thing it clears.
    r.store
        .change_proposal(&ProposalChange {
            transition: step(
                HIDDEN,
                ProposalOp::Decline,
                Some(ProposalState::HeldForReview),
                ProposalState::Declined,
            ),
            text: None,
            revision: None,
            superseded_by: None,
        })
        .unwrap();
    let closed = make(&r, &stand(), &[&act]);
    assert!(closed.refusals.is_empty(), "{:?}", closed.refusals);
    assert_eq!(
        closed
            .acts
            .iter()
            .map(|a| a.author_link)
            .collect::<Vec<_>>(),
        [AuthorLink::Cleared]
    );
    assert_ne!(open.facts, closed.facts, "a different plan");
}

/// The proposal `HIDDEN`, held and then accepted as `B1` (its revision 1), by the store's own records.
fn accepted_as_b1(r: &Rig) {
    accepted_as(r, B1);
}

/// The same, accepted as `block` (a change the store's records say the proposal was sealed as).
fn accepted_as(r: &Rig, block: &str) {
    accepted_as_sourced(r, block, &[]);
}

/// The same, the proposal naming `sources`.
fn accepted_as_sourced(r: &Rig, block: &str, sources: &[&str]) {
    use inklkunn_store::{
        AcceptanceId, AcceptanceOutcome, AcceptanceRecord, AcceptanceResult, AcceptanceStore,
        IntentId, IntentRecord,
    };
    propose_sourced(
        r,
        HIDDEN,
        "made the change",
        sources,
        "A revision.\n",
        ProposalState::HeldForReview,
    );
    let acceptance = AcceptanceRecord {
        id: AcceptanceId::new(),
        proposal: ProposalId::parse(HIDDEN).unwrap(),
        revision: 1,
        wiki: r.wiki.id.clone(),
        view: "heads/main".to_owned(),
        acceptor: AccountId::parse(BEN).unwrap(),
        acceptor_role: Role::Maintainer,
        policy_version: "bootstrap-1".to_owned(),
        policy_block: None,
        hatch: false,
        proposer: AccountId::parse(ANN).unwrap().into(),
        digest: "0".repeat(64),
        bytes: 1,
        created_at: 10,
    };
    r.store.begin_acceptance(&acceptance).unwrap();
    r.store
        .record_intent(&IntentRecord {
            id: IntentId::new(),
            acceptance: acceptance.id.clone(),
            wiki: r.wiki.id.clone(),
            view: "heads/main".to_owned(),
            base_block: B0.to_owned(),
            message_digest: "b".repeat(64),
            message: "A summary\n\nKind: system\n".to_owned(),
            created_at: 1,
        })
        .unwrap();
    r.store
        .finish_acceptance(&AcceptanceResult {
            acceptance: acceptance.id,
            outcome: AcceptanceOutcome::Sealed {
                block_id: block.to_owned(),
                patch_id: "a1".to_owned(),
            },
            at: 12,
        })
        .unwrap();
    // Accepted: only a proposal held for review begins an acceptance (RM-N7), and the proposal is taken in after the change is sealed.
    r.store
        .change_proposal(&ProposalChange {
            transition: step(
                HIDDEN,
                ProposalOp::Accept,
                Some(ProposalState::HeldForReview),
                ProposalState::Accepted,
            ),
            text: None,
            revision: None,
            superseded_by: None,
        })
        .unwrap();
}

/// **A hide of a revision of a proposal that was accepted reaches the change it was accepted as** (RM-N1), as the reader masks it: the
/// author hidden on **any** revision; the content and the summary only on the revision that was sealed. The history is rebuilt for it.
#[test]
fn a_hide_of_a_revision_of_an_accepted_proposal_reaches_the_change_it_became_as_the_reader_masks_it()
 {
    let r = rig();
    accepted_as_b1(&r);
    let item = |seq: &str| item(HiddenItemKind::ProposalRevision, HIDDEN, Some(seq));
    let only = |p: &Plan| {
        let [a] = p.acts.as_slice() else {
            panic!("{:?}", p.acts)
        };
        a.accepted_as.clone()
    };
    for (what, seq, parts, reaches) in [
        ("the author of the sealed revision", "1", "author", true),
        ("the author of an earlier revision", "2", "author", true),
        ("the summary of the sealed revision", "1", "summary", true),
        ("the content of the sealed revision", "1", "content", true),
        ("the summary of another revision", "2", "summary", false),
        ("the content of another revision", "2", "content", false),
    ] {
        let hidden = HiddenParts {
            content: parts == "content",
            summary: parts == "summary",
            author: parts == "author",
        };
        let act = hide(&r, item(seq), hidden);
        let made = make(&r, &stand(), &[&act]);
        let want = if reaches { vec![B1.to_owned()] } else { vec![] };
        assert_eq!(only(&made), want, "{what}: {:?}", made.refusals);
        assert_eq!(
            made.rebuild.is_some(),
            reaches,
            "{what}: the history is rebuilt for a part that reaches the change, and for nothing else"
        );
        assert!(
            words(&made).contains("accepted as 1 change(s)") == reaches,
            "{what}: {}",
            words(&made)
        );
        // Another plan of the same act is the same plan.
        assert_eq!(make(&r, &stand(), &[&act]).facts, made.facts, "{what}");
    }
}

/// **RM-R1: a hide of the summary of an accepted proposal's latest revision reaches the summary and the sources in the store**, whether
/// it is recorded on the revision or on the change it was accepted as: the reader masks both through either, so the removal takes both
/// out, as the items' own cells. And the two ask one function: the plan's reach is the reader's mask, for every hide here.
#[test]
fn a_hide_of_the_summary_of_an_accepted_revision_reaches_the_summary_and_the_sources_as_the_reader_masks_them()
 {
    use inklkunn_core::tombstone::{Tombstones, is_item_of_revision};
    const SOURCE: &str = "https://example.org/the-private-source";
    for (what, hidden_item, reaches) in [
        (
            "the summary hid on the revision",
            item(HiddenItemKind::ProposalRevision, HIDDEN, Some("1")),
            true,
        ),
        (
            "the summary hid on the change it was accepted as",
            item(HiddenItemKind::PageRevision, B1, None),
            true,
        ),
        (
            "the summary hid on another change",
            item(HiddenItemKind::PageRevision, B2, None),
            false,
        ),
        (
            "the summary hid on a revision the proposal does not have",
            item(HiddenItemKind::ProposalRevision, HIDDEN, Some("2")),
            false,
        ),
    ] {
        let r = rig();
        accepted_as_sourced(&r, B1, &[SOURCE]);
        let act = hide(
            &r,
            hidden_item.clone(),
            HiddenParts {
                content: false,
                summary: true,
                author: false,
            },
        );
        let made = make(&r, &stand(), &[&act]);
        for column in ["summary", "sources"] {
            let own = cell(&made, "proposals", column);
            assert_eq!(
                own.is_some_and(|c| c.whole && c.redacted),
                reaches,
                "{what}: the proposal's {column}: {own:?} ({:?})",
                made.refusals
            );
        }
        // The reader's mask, over the same records: one answer.
        let tombstones = Tombstones::new(r.store.clone(), r.store.clone(), r.store.clone());
        let masked = tombstones
            .proposal(&r.wiki.id, &ProposalId::parse(HIDDEN).unwrap(), 1)
            .unwrap()
            .summary
            .is_some();
        assert_eq!(masked, reaches, "{what}: what the reader masks");
        let accepted = Some(B1);
        assert_eq!(
            is_item_of_revision(
                &hidden_item,
                &ProposalId::parse(HIDDEN).unwrap(),
                1,
                accepted
            ),
            reaches,
            "{what}: the one function"
        );
    }
}

/// An acceptance of revision 1 of `proposal` that ended as `outcome`, with `message` as the intent it kept; the intent's id.
fn attempt(
    r: &Rig,
    proposal: &str,
    message: &str,
    outcome: inklkunn_store::AcceptanceOutcome,
) -> String {
    attempt_of_revision(r, proposal, 1, message, outcome)
}

/// [`attempt`] of revision `revision`.
fn attempt_of_revision(
    r: &Rig,
    proposal: &str,
    revision: u32,
    message: &str,
    outcome: inklkunn_store::AcceptanceOutcome,
) -> String {
    use inklkunn_store::{
        AcceptanceId, AcceptanceRecord, AcceptanceResult, AcceptanceStore, IntentId, IntentRecord,
    };
    let acceptance = AcceptanceRecord {
        id: AcceptanceId::new(),
        proposal: ProposalId::parse(proposal).unwrap(),
        revision,
        wiki: r.wiki.id.clone(),
        view: "heads/main".to_owned(),
        acceptor: AccountId::parse(BEN).unwrap(),
        acceptor_role: Role::Maintainer,
        policy_version: "bootstrap-1".to_owned(),
        policy_block: None,
        hatch: false,
        proposer: AccountId::parse(KIM).unwrap().into(),
        digest: "d".repeat(64),
        bytes: 10,
        created_at: 20,
    };
    r.store.begin_acceptance(&acceptance).unwrap();
    let intent = IntentId::new();
    r.store
        .record_intent(&IntentRecord {
            id: intent.clone(),
            acceptance: acceptance.id.clone(),
            wiki: r.wiki.id.clone(),
            view: "heads/main".to_owned(),
            base_block: B0.to_owned(),
            message_digest: inklkunn_store::message_digest(message),
            message: message.to_owned(),
            created_at: 21,
        })
        .unwrap();
    r.store
        .finish_acceptance(&AcceptanceResult {
            acceptance: acceptance.id,
            outcome,
            at: 22,
        })
        .unwrap();
    intent.to_string()
}

/// The message of a proposal by Kim, as an intent keeps it.
fn kims(summary: &str, proposal: &str) -> String {
    Message::proposal(
        Summary::from_text(summary).unwrap(),
        ProposalId::parse(proposal).unwrap(),
        account(KIM, "Kim"),
        account(BEN, "Ben"),
        BlockId::new(B0).unwrap(),
    )
    .unwrap()
    .to_text()
}

const AUTHOR_ONLY: HiddenParts = HiddenParts {
    content: false,
    summary: false,
    author: true,
};

/// **RM-R2: a stored copy of a message is changed by structure, and only for the change it is of.** A hidden author's name stands in the
/// failed attempt of the person's *other* proposal, in its summary and in its trailers: it is listed, and nothing of it is changed (the
/// repository's messages of the person's other changes keep it too). A name that is a word of a summary is never spliced out of it.
#[test]
fn a_failed_attempt_of_the_hidden_authors_other_proposal_keeps_its_text_and_is_listed() {
    use inklkunn_store::AcceptanceOutcome;
    let r = rig();
    propose(
        &r,
        OPEN,
        "an open one",
        "Nothing.\n",
        ProposalState::HeldForReview,
    );
    let other = attempt(
        &r,
        OPEN,
        &kims("Fix the Kim garden", OPEN),
        AcceptanceOutcome::Failed {
            word: "wiki-busy".to_owned(),
        },
    );
    let act = hide(
        &r,
        item(HiddenItemKind::PageRevision, B1, None),
        AUTHOR_ONLY,
    );
    let p = make(&r, &stand(), &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    assert!(
        p.strings.iter().any(|s| matches!(&s.at,
            inklkunn_core::removal::types::StringPlace::Cell { table: "intents", key, .. } if key == std::slice::from_ref(&other))),
        "the name in the other proposal's copy is listed: {:?}",
        p.strings
    );
    assert!(
        value_of(&p, "intents", "message").is_none(),
        "nothing of that copy is changed"
    );
    assert!(
        p.cells
            .iter()
            .filter(|c| c.table == "intents")
            .all(|c| !c.redacted),
        "{:?}",
        p.cells
    );
}

/// **RM-R2:** the failed attempt of the hidden change's **own** proposal (an acceptance of the same revision that sealed it) has the
/// author taken out by structure, as the rebuild takes it out; the summary, which is the author's free text, stays; and the digest of the copy
/// follows its text.
#[test]
fn a_failed_attempt_of_the_hidden_changes_own_proposal_has_the_author_taken_out_by_structure() {
    use inklkunn_store::AcceptanceOutcome;
    let r = rig();
    propose(
        &r,
        HIDDEN,
        "made the change",
        "A revision.\n",
        ProposalState::HeldForReview,
    );
    let own = attempt(
        &r,
        HIDDEN,
        &kims("Fix the Kim garden", HIDDEN),
        AcceptanceOutcome::Failed {
            word: "wiki-busy".to_owned(),
        },
    );
    let sealed = attempt(
        &r,
        HIDDEN,
        &kims("Fix the Kim garden", HIDDEN),
        AcceptanceOutcome::Sealed {
            block_id: B1.to_owned(),
            patch_id: "a1".to_owned(),
        },
    );
    r.store
        .change_proposal(&ProposalChange {
            transition: step(
                HIDDEN,
                ProposalOp::Accept,
                Some(ProposalState::HeldForReview),
                ProposalState::Accepted,
            ),
            text: None,
            revision: None,
            superseded_by: None,
        })
        .unwrap();
    let act = hide(
        &r,
        item(HiddenItemKind::PageRevision, B1, None),
        AUTHOR_ONLY,
    );
    let p = make(&r, &stand(), &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    let cell_of = |id: &str| {
        p.cells
            .iter()
            .find(|c| c.table == "intents" && c.column == "message" && c.key == [id.to_owned()])
    };
    assert!(
        cell_of(&sealed).is_none_or(|c| !c.redacted),
        "the sealed attempt's copy is the rebuilt message, never counted redacted: {:?}",
        cell_of(&sealed)
    );
    assert!(
        cell_of(&own).is_some_and(|c| c.redacted),
        "the failed attempt of the same change: {:?}",
        p.cells
    );
    let inner = p.inner.as_deref().unwrap();
    let done = redact(inner, &p.cells, &[]);
    let value = done
        .redactions
        .iter()
        .find(|x| x.table == "intents" && x.column == "message" && x.key == [own.clone()])
        .map(|x| x.value.clone())
        .expect("the copy is redacted");
    assert!(
        value.contains("Fix the Kim garden"),
        "the summary stays: {value}"
    );
    assert!(
        !value.contains("Proposed-By: ")
            || !value
                .lines()
                .any(|l| l.starts_with("Proposed-By:") && l.contains("Kim")),
        "the author is taken out of the trailer: {value}"
    );
    assert!(
        value.contains("Removed:"),
        "the message says what was taken out: {value}"
    );
    let digest = done
        .redactions
        .iter()
        .find(|x| x.table == "intents" && x.column == "message_digest" && x.key == [own.clone()])
        .expect("the digest follows the message");
    assert_eq!(digest.value, inklkunn_store::message_digest(&value));
}

/// A message as an earlier removal of the account `gone` left it: the name taken out, the id kept (`Removed: name`).
fn after_deleting(text: &str, gone: &str) -> String {
    let message = Message::parse(text).unwrap();
    let gone = AccountId::parse(gone).unwrap();
    message
        .rebuilt(
            &inklkunn_signer::message::Removal {
                deleted: Some(&gone),
                ..Default::default()
            },
            BlockId::new(B0).unwrap(),
            message.base().cloned(),
        )
        .unwrap()
        .to_text()
}

/// **RM-S1: a second name removal takes the second name out of a copy that already says `Removed: name`.** The proposer is deleted, and
/// the copy of a failed attempt now says so; then the acceptor is: the set of what was taken out (`name`) does not grow, and the copy
/// still names the second person. It is changed when its rebuilt content differs, not when that set does.
#[test]
fn two_deletions_in_a_row_leave_a_copy_that_names_neither() {
    use inklkunn_store::AcceptanceOutcome;
    let r = rig();
    propose(
        &r,
        OPEN,
        "an open one",
        "Nothing.\n",
        ProposalState::HeldForReview,
    );
    let once = after_deleting(&kims("Fix the garden", OPEN), KIM);
    assert!(once.contains("Removed: name"), "{once}");
    assert!(
        once.contains("Accepted-By:") && once.contains("Ben"),
        "{once}"
    );
    let copy = attempt(
        &r,
        OPEN,
        &once,
        AcceptanceOutcome::Failed {
            word: "wiki-busy".to_owned(),
        },
    );
    // Ben is the acceptor of every change of the history: he is the account deleted second.
    let p = make_selection(&r, &stand(), &deleted(BEN));
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    let cell = p
        .cells
        .iter()
        .find(|c| c.table == "intents" && c.column == "message" && c.key == [copy.clone()])
        .expect("the copy is measured");
    assert!(cell.redacted, "the copy still names the second person");
    let inner = p.inner.as_deref().unwrap();
    let done = redact(inner, &p.cells, &[]);
    let value = done
        .redactions
        .iter()
        .find(|x| x.table == "intents" && x.column == "message" && x.key == [copy.clone()])
        .map(|x| x.value.clone())
        .expect("the copy is redacted");
    assert!(
        !value.contains("Ben"),
        "the acceptor's name is out: {value}"
    );
    assert!(
        !value.contains("Kim"),
        "the proposer's name is still out: {value}"
    );
    assert!(value.contains(BEN), "the id stays: {value}");
}

/// **RM-S2: a copy of a rollback made before H-7 loses the summary it quotes, as the message of the change does** (one builder for both).
#[test]
fn a_failed_attempt_of_a_rollback_that_quotes_a_removed_summary_loses_it() {
    use inklkunn_store::AcceptanceOutcome;
    let r = rig();
    propose(
        &r,
        OPEN,
        "undo a change",
        "Nothing.\n",
        ProposalState::HeldForReview,
    );
    let undo = Message::rollback(
        Summary::from_text(&format!("Undo: {SUMMARY_B1}")).unwrap(),
        ProposalId::parse(OPEN).unwrap(),
        account(ANN, "Ann"),
        account(BEN, "Ben"),
        BlockId::new(B0).unwrap(),
    )
    .unwrap()
    .to_text();
    let copy = attempt(
        &r,
        OPEN,
        &undo,
        AcceptanceOutcome::Failed {
            word: "wiki-busy".to_owned(),
        },
    );
    let act = hide(
        &r,
        item(HiddenItemKind::PageRevision, B1, None),
        HiddenParts {
            content: false,
            summary: true,
            author: false,
        },
    );
    let p = make(&r, &stand(), &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    let inner = p.inner.as_deref().unwrap();
    let value = redact(inner, &p.cells, &[])
        .redactions
        .iter()
        .find(|x| x.table == "intents" && x.column == "message" && x.key == [copy.clone()])
        .map(|x| x.value.clone())
        .expect("the copy of the rollback is redacted");
    assert!(
        !value.contains("private remarks"),
        "the quoted summary is out: {value}"
    );
    assert!(value.contains("Removed:"), "{value}");
}

/// A second revision of `HIDDEN` (the proposal goes back and forward): declined, then submitted again.
fn second_revision(r: &Rig) {
    for (op, from, to, revision) in [
        (
            ProposalOp::Decline,
            ProposalState::HeldForReview,
            ProposalState::Declined,
            None,
        ),
        (
            ProposalOp::Submit,
            ProposalState::Declined,
            ProposalState::HeldForReview,
            Some(RevisionRecord {
                proposal: ProposalId::parse(HIDDEN).unwrap(),
                seq: 2,
                content: content_of("A second revision.\n"),
                created_at: 14,
            }),
        ),
    ] {
        r.store
            .change_proposal(&ProposalChange {
                transition: step(HIDDEN, op, Some(from), to),
                text: None,
                revision,
                superseded_by: None,
            })
            .unwrap();
    }
}

/// **RM-S3: the author part follows the mask, proposal-wide.** The reader hides the proposer when the author of *any* revision is hidden; a
/// failed attempt of an earlier revision of the proposal is a copy of no sealed change, and loses the name all the same.
#[test]
fn a_failed_attempt_of_an_earlier_revision_loses_the_name_the_accepted_revision_does() {
    use inklkunn_store::AcceptanceOutcome;
    let r = rig();
    propose(
        &r,
        HIDDEN,
        "made the change",
        "A revision.\n",
        ProposalState::HeldForReview,
    );
    let earlier = attempt_of_revision(
        &r,
        HIDDEN,
        1,
        &kims("Fix the garden", HIDDEN),
        AcceptanceOutcome::Failed {
            word: "wiki-busy".to_owned(),
        },
    );
    // A second revision (the proposal goes back and forward), which is the one that is accepted.
    second_revision(&r);
    attempt_of_revision(
        &r,
        HIDDEN,
        2,
        &kims("Fix the garden", HIDDEN),
        AcceptanceOutcome::Sealed {
            block_id: B1.to_owned(),
            patch_id: "a1".to_owned(),
        },
    );
    let act = hide(
        &r,
        item(HiddenItemKind::PageRevision, B1, None),
        AUTHOR_ONLY,
    );
    let p = make(&r, &stand(), &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    let inner = p.inner.as_deref().unwrap();
    let value = redact(inner, &p.cells, &[])
        .redactions
        .iter()
        .find(|x| x.table == "intents" && x.column == "message" && x.key == [earlier.clone()])
        .map(|x| x.value.clone())
        .expect("the earlier revision's failed attempt is redacted");
    assert!(
        !value
            .lines()
            .any(|l| l.starts_with("Proposed-By:") && l.contains("Kim")),
        "the proposer is taken out: {value}"
    );
}

/// **RM-U2: the author part of a hide is the proposer's, proposal-wide, everywhere.** `HIDDEN` was sealed as two changes (revision 1 as `B1`,
/// revision 2 as `B3`), and the author of `B1` is hidden. What the reader masks (the proposal's page, both changes' pages, and no other
/// change's) is what the plan reaches (both changes, the proposal), and what the rebuild takes out of the two messages.
#[test]
fn a_proposal_sealed_as_two_changes_has_its_proposer_masked_and_removed_on_both() {
    use inklkunn_core::tombstone::Tombstones;
    use inklkunn_store::AcceptanceOutcome;
    let r = rig();
    propose(
        &r,
        HIDDEN,
        "made the change",
        "A revision.\n",
        ProposalState::HeldForReview,
    );
    let sealed = |block: &str| AcceptanceOutcome::Sealed {
        block_id: block.to_owned(),
        patch_id: "a1".to_owned(),
    };
    attempt_of_revision(&r, HIDDEN, 1, &kims("Fix", HIDDEN), sealed(B1));
    second_revision(&r);
    attempt_of_revision(&r, HIDDEN, 2, &kims("Fix again", HIDDEN), sealed(B3));
    let act = hide(
        &r,
        item(HiddenItemKind::PageRevision, B1, None),
        AUTHOR_ONLY,
    );
    let p = make(&r, &stand(), &[&act]);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    let inner = p.inner.as_deref().unwrap();
    // What the plan reaches.
    let reached: BTreeSet<&str> = inner
        .removal
        .author_changes
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(reached, BTreeSet::from([B1, B3]));
    assert_eq!(
        inner.removal.author_proposals,
        BTreeSet::from([HIDDEN.to_owned()])
    );
    // What the reader masks, over the same records: the same changes, by the one rule.
    let tombstones = Tombstones::new(r.store.clone(), r.store.clone(), r.store.clone());
    let masked: BTreeSet<&str> = [(B1, HIDDEN), (B2, P2), (B3, HIDDEN)]
        .into_iter()
        .filter(|(block, proposal)| {
            tombstones
                .of_change_from(&r.wiki.id, block, Some(proposal))
                .unwrap()
                .author()
                .is_some()
        })
        .map(|(block, _)| block)
        .collect();
    assert_eq!(masked, reached, "the reader's mask is the plan's reach");
    assert!(
        tombstones
            .proposal(&r.wiki.id, &ProposalId::parse(HIDDEN).unwrap(), 2)
            .unwrap()
            .author
            .is_some(),
        "the proposal's page"
    );
    // What the rebuild takes out: the proposer's name from both changes' messages, and from no other.
    for (block, name, gone) in [(B1, "Kim", true), (B3, "Ann", true), (B2, "Ann", false)] {
        let text = rebuilt_message(&inner.whole, &inner.removal, block, &[])
            .unwrap()
            .to_text();
        assert_eq!(
            !text.contains(&format!("({name})")),
            gone,
            "{block}: {text}"
        );
    }
}

/// **RM-U2: a revision's change is the earliest acceptance's.** The one rule the reader and the plan share: the first sealed change of a
/// revision, in the order the store keeps its acceptances; a later seal of the same revision is no revision's change.
#[test]
fn the_change_a_revision_is_read_as_is_its_earliest_seal() {
    let rows = |v: &[(u32, &str)]| -> Vec<(u32, String)> {
        v.iter().map(|(n, b)| (*n, (*b).to_owned())).collect()
    };
    let sealed = rows(&[(1, "x1"), (2, "y"), (1, "x2"), (2, "y2")]);
    let earliest = inklkunn_core::tombstone::earliest_seals(&sealed);
    assert_eq!(earliest.get(&1), Some(&"x1"));
    assert_eq!(earliest.get(&2), Some(&"y"));
    assert!(!earliest.values().any(|b| *b == "x2" || *b == "y2"));
    assert!(inklkunn_core::tombstone::earliest_seals(&[]).is_empty());
}

/// **RM-R6 (F1): the plan a run makes again does not measure the run's own act.** The act's `rebuild_blocks` rows hold the messages the rebuild
/// seals, which keep the person's other changes' names, and which the rewrite replaces; an earlier act's rows are copies like any other.
#[test]
fn a_plan_made_again_by_the_run_leaves_out_the_runs_own_acts_copies_and_measures_an_earlier_ones() {
    use inklkunn_store::{RebuildAct, RebuildBlock, RebuildEnd, RebuildState};
    let r = rig();
    let act_of = |id: &str| RebuildAct {
        id: id.to_owned(),
        wiki: r.wiki.id.clone(),
        plan_digest: "0".repeat(63) + "f",
        repo_name: format!("{id}.rebuild"),
        keys_name: format!("{id}.key"),
        created_at: 5,
        blocks: vec![RebuildBlock {
            old_block: B1.to_owned(),
            states: vec![RebuildState {
                view: "heads/main".to_owned(),
                old_state: format!("5{}", &B1[1..]),
            }],
            message: kims("Fix the Kim garden", P1),
            change_digest: "7".repeat(64),
            no_effect: false,
        }],
    };
    // The hide first: the store takes none while a removal is open.
    let hid = hide(
        &r,
        item(HiddenItemKind::PageRevision, B1, None),
        AUTHOR_ONLY,
    );
    let ids = [hid.to_string()];
    r.store.record_rebuild(&act_of("act-1")).unwrap();
    r.store
        .end_rebuild("act-1", RebuildEnd::Abandoned, 6)
        .unwrap();
    r.store.record_rebuild(&act_of("act-2")).unwrap();
    let repo = PathBuf::from("/nowhere");
    let storage = stand();
    let with = |own: Option<&str>| {
        let inputs = PlanInputs {
            own_act: own,
            wiki: &r.wiki,
            repo: Path::new(&repo),
            storage: &storage,
            gov: &*r.store,
            proposals: &*r.store,
            removals: &*r.store,
            sealed: &r.sealed,
            flagged: false,
            unfinished_retirement: false,
            prikk: "prikk 0.67.0".to_owned(),
            repository_format: Some(10),
            made_format: None,
        };
        plan(&inputs, &ids).unwrap()
    };
    let acts_of = |p: &Plan| -> Vec<String> {
        p.cells
            .iter()
            .filter(|c| c.table == "rebuild_blocks")
            .map(|c| c.key.first().cloned().unwrap_or_default())
            .collect()
    };
    // The run's own act is left out, and the earlier act's is measured.
    let again = with(Some("act-2"));
    assert!(again.refusals.is_empty(), "{:?}", again.refusals);
    assert_eq!(
        acts_of(&again),
        vec!["act-1".to_owned()],
        "{:?}",
        again.cells
    );
    assert!(
        again
            .cells
            .iter()
            .any(|c| c.table == "rebuild_blocks" && c.redacted)
    );
    // Not asked to leave it out, the plan measures it too (and refuses, an act being unfinished).
    let both = with(None);
    assert_eq!(acts_of(&both), vec!["act-1".to_owned(), "act-2".to_owned()]);
}

/// **RM-Q1: a store copy of a message that cannot be parsed is refused, never skipped.** The copy keeps the account's id where it names one, so a
/// wiki whose only trace of the person is such a copy must not hold *no name* and be recorded done: the plan says which cell it could not read.
#[test]
fn a_store_copy_of_a_message_that_cannot_be_parsed_is_refused_and_the_wiki_holds_a_name() {
    use inklkunn_store::{
        AcceptanceBegin, AcceptanceId, AcceptanceOutcome, AcceptanceRecord, AcceptanceResult,
        AcceptanceStore, IntentId, IntentRecord,
    };
    let r = rig();
    propose(
        &r,
        OPEN,
        "an open one",
        "Nothing.\n",
        ProposalState::HeldForReview,
    );
    let acceptance = AcceptanceRecord {
        id: AcceptanceId::new(),
        proposal: ProposalId::parse(OPEN).unwrap(),
        revision: 1,
        wiki: r.wiki.id.clone(),
        view: "heads/main".to_owned(),
        acceptor: AccountId::parse(BEN).unwrap(),
        acceptor_role: Role::Maintainer,
        policy_version: "bootstrap-1".to_owned(),
        policy_block: None,
        hatch: false,
        proposer: AccountId::parse(MONA).unwrap().into(),
        digest: "d".repeat(64),
        bytes: 10,
        created_at: 20,
    };
    assert_eq!(
        r.store.begin_acceptance(&acceptance).unwrap(),
        AcceptanceBegin::Started
    );
    let garbled = "not a message inklkunn wrote\n";
    let nobody = deleted(&AccountId::new().to_string());
    let before = make_selection(&r, &stand(), &nobody);
    assert!(before.holds_no_name(), "{:?}", before.refusals);
    r.store
        .record_intent(&IntentRecord {
            id: IntentId::new(),
            acceptance: acceptance.id.clone(),
            wiki: r.wiki.id.clone(),
            view: "heads/main".to_owned(),
            base_block: B3.to_owned(),
            message_digest: inklkunn_store::message_digest(garbled),
            message: garbled.to_owned(),
            created_at: 21,
        })
        .unwrap();
    r.store
        .finish_acceptance(&AcceptanceResult {
            acceptance: acceptance.id.clone(),
            outcome: AcceptanceOutcome::Failed {
                word: "wiki-busy".to_owned(),
            },
            at: 22,
        })
        .unwrap();
    let p = make_selection(&r, &stand(), &nobody);
    assert!(
        p.refusals.iter().any(
            |f| matches!(f, Refusal::UnreadableCopy(cell) if cell.starts_with("intents message "))
        ),
        "{:?}",
        p.refusals
    );
    assert!(!p.holds_no_name(), "a copy that was not read");
    assert!(
        words(&p).contains("the store's copy of a message (intents message "),
        "{}",
        words(&p)
    );
}

/// **RM-P1: a wiki that cannot be rebuilt but names no one holds no name.** A change made with prikk directly, a view whose log cannot be
/// made again, a block no record explains: each says that the wiki cannot be **rebuilt**, and a wiki that names no one is not rebuilt, so the
/// deletion of any account must not stop on it. A message the plan cannot read is another thing: what was not read was not searched.
#[test]
fn a_wiki_that_cannot_be_rebuilt_but_names_no_one_holds_no_name_and_one_that_cannot_be_read_does_not()
 {
    let r = rig();
    let nobody = deleted(&AccountId::new().to_string());
    // An operation inklkunn never writes, in a change that names someone else.
    let mut opaque = history();
    opaque[2] = block(
        B2,
        3,
        "a2",
        &proposal("Ann edits the first page", P2, (ANN, "Ann"), B1),
        &[("set-permission", "pages/One.md")],
    );
    let stand = Stand::new(Default::default(), opaque);
    let p = make_selection(&r, &stand, &nobody);
    assert!(
        p.refusals.contains(&Refusal::OpaqueChange(B2.to_owned())),
        "{:?}",
        p.refusals
    );
    assert!(p.holds_no_name(), "an opaque change: {:?}", p.refusals);
    // The same wiki, where the account is the one the change names: it names the account, whatever it refuses.
    let named = make_selection(&r, &stand, &deleted(ANN));
    assert!(!named.holds_no_name());
    // A block that no record of this service explains.
    let unsealed = make_selection_with(&r, &people_stand(), &nobody, |i| {
        let mut sealed = i.sealed.clone();
        sealed.remove(B2);
        // The reference must outlive the inputs: leak a small set for the test's sake.
        i.sealed = Box::leak(Box::new(sealed));
    });
    assert!(
        unsealed
            .refusals
            .contains(&Refusal::NotSealedHere(B2.to_owned())),
        "{:?}",
        unsealed.refusals
    );
    assert!(unsealed.holds_no_name(), "{:?}", unsealed.refusals);
    // A message the strict parser refuses: not searched, so a name may be in it.
    let mut garbled = history();
    garbled[2].0.patch_messages[0].message = "not a message inklkunn wrote".to_owned();
    let unread = make_selection(&r, &Stand::new(Default::default(), garbled), &nobody);
    assert!(
        unread
            .refusals
            .contains(&Refusal::UnreadableMessage(B2.to_owned())),
        "{:?}",
        unread.refusals
    );
    assert!(!unread.holds_no_name(), "a message that was not read");
    // The classes, one by one (the match has no `_` arm: a new refusal must be classed where it is added).
    for (refusal, blocks) in [
        (
            Refusal::UnreadableCopy("intents message k".to_owned()),
            true,
        ),
        (Refusal::ViewLogs(None), false),
        (Refusal::ViewLogs(Some("heads/main".to_owned())), false),
        (Refusal::OpaqueChange(B2.to_owned()), false),
        (Refusal::FormatUnknown, false),
        (Refusal::Flagged, true),
        (Refusal::UnfinishedRetirement, true),
        (Refusal::UnfinishedRemoval("act".to_owned()), true),
        (Refusal::UnreadableMessage(B2.to_owned()), true),
        (Refusal::Received("remotes/x".to_owned()), true),
    ] {
        assert_eq!(refusal.may_hold_or_receive_a_name(), blocks, "{refusal:?}");
    }
}

/// **A hide of a revision of a proposal whose sealed change the history does not have is refused, never skipped** (RM-O9), as the hide of a change
/// the history lacks is: a part the plan did not follow would stay in a history it did not know.
#[test]
fn a_proposal_sealed_as_a_change_the_history_lacks_is_refused_as_not_in_the_history() {
    let r = rig();
    const GONE: &str = "b10c0000000000000000000000000000000000000000000000000000000000ff";
    accepted_as(&r, GONE);
    let act = hide(
        &r,
        item(HiddenItemKind::ProposalRevision, HIDDEN, Some("1")),
        HiddenParts {
            content: false,
            summary: false,
            author: true,
        },
    );
    let made = make(&r, &stand(), &[&act]);
    assert!(
        made.refusals
            .iter()
            .any(|f| matches!(f, Refusal::NotInHistory { block, .. } if block == GONE)),
        "{:?}",
        made.refusals
    );
    // (Not asserted of `holds_no_name()`: that asks what the **account's name** may be held in or arrive by, and an act's refusal says only
    // that a hide cannot be followed. A deletion plans no act (RM-P1).)
}

/// **A change of the history whose author was hidden takes the proposal's link with it** (RM-M1): the proposal whose acceptance made the
/// change names the proposer as the change did, so the plan clears its link (the same table row the hide of the proposal itself
/// would), once; a change no proposal of the store made has no link to clear; and an act that hid no author touches none.
#[test]
fn the_hidden_author_of_a_change_clears_the_link_of_the_proposal_that_made_it() {
    let r = rig();
    accepted_as_b1(&r);
    const AUTHOR: HiddenParts = HiddenParts {
        content: false,
        summary: false,
        author: true,
    };
    let act = hide(&r, item(HiddenItemKind::PageRevision, B1, None), AUTHOR);
    let made = make(&r, &stand(), &[&act]);
    assert!(made.refusals.is_empty(), "{:?}", made.refusals);
    let [only] = made.acts.as_slice() else {
        panic!("{:?}", made.acts)
    };
    assert_eq!(only.author_link, AuthorLink::Cleared);
    assert_eq!(only.via_proposal.as_deref(), Some(HIDDEN));
    // A change that no proposal of the store made: nothing to clear.
    let other = hide(&r, item(HiddenItemKind::PageRevision, B2, None), AUTHOR);
    let made = make(&r, &stand(), &[&other]);
    let [only] = made.acts.as_slice() else {
        panic!("{:?}", made.acts)
    };
    assert_eq!(
        (only.author_link, only.via_proposal.clone()),
        (AuthorLink::NotInQuestion, None)
    );
    // The content of the same change, hidden alone, names no author and clears nothing.
    let content = hide(&r, item(HiddenItemKind::PageRevision, B1, None), CONTENT);
    let made = make(&r, &stand(), &[&content]);
    assert!(made.acts.iter().all(|a| a.via_proposal.is_none()));
}

// ---------------------------------------------------------------------------------------------------------------------------------
// RM-T6: a deleted account's name, an imported author's name (RFC 013 D-9)

use inklkunn_core::message::{
    ChecksState, ImportNotice, ImportSource, LicenseWord, SourceAuthorKind, SourceRevision,
};
use inklkunn_core::removal::build::rebuilt_message;
use inklkunn_core::removal::{SecretName, Selection, plan_selection};

const B4: &str = "b10c000000000000000000000000000000000000000000000000000000000004";
const ADA: &str = "Ada Lovelace";

fn imported_by(name: &str) -> Message {
    Message::import_of_bundle(
        Summary::new("Import a revision of Two").unwrap(),
        SystemLabel::inklkunn(),
        ImportSource::new("bundle sha256:00").unwrap(),
        ImportNotice::new(
            1_764_000_000,
            ChecksState::Verified,
            LicenseWord::DeclaredByAdmin,
        )
        .unwrap(),
        Some(
            SourceRevision::new("r-1", 1_234_567_890)
                .unwrap()
                .with_author(SourceAuthorKind::Person, name),
        ),
    )
}

/// The history of [`history`], with Kim under another name in the last change, and an imported change by Ada.
fn people_stand() -> Stand {
    let mut blocks = history();
    blocks.pop();
    blocks.push(block(
        B3,
        4,
        "a3",
        &proposal("Kim edits the second page", P3, (KIM, "Kimberly"), B2),
        &[("modify", "pages/Two.md")],
    ));
    blocks.push(block(
        B4,
        5,
        "a4",
        &imported_by(ADA),
        &[("modify", "pages/One.md")],
    ));
    Stand::new(Default::default(), blocks)
}

fn make_selection(r: &Rig, storage: &dyn Storage, selection: &Selection) -> Plan {
    make_selection_with(r, storage, selection, |_| {})
}

fn make_selection_with(
    r: &Rig,
    storage: &dyn Storage,
    selection: &Selection,
    tweak: impl FnOnce(&mut PlanInputs<'_>),
) -> Plan {
    let repo = PathBuf::from("/nowhere");
    let sealed: BTreeSet<String> = [B0, B1, B2, B3, B4]
        .iter()
        .map(|b| (*b).to_owned())
        .collect();
    let inputs = PlanInputs {
        own_act: None,
        wiki: &r.wiki,
        repo: Path::new(&repo),
        storage,
        gov: &*r.store,
        proposals: &*r.store,
        removals: &*r.store,
        sealed: &sealed,
        flagged: false,
        unfinished_retirement: false,
        prikk: "prikk 0.67.0".to_owned(),
        repository_format: Some(10),
        made_format: None,
    };
    let mut inputs = inputs;
    tweak(&mut inputs);
    plan_selection(&inputs, selection).unwrap()
}

fn deleted(id: &str) -> Selection {
    Selection {
        deleted: Some(AccountId::parse(id).unwrap()),
        ..Selection::default()
    }
}

/// **A person who changed their display name is found by id**, under every name they had; the plan says counts, the digest covers
/// ids, and neither says a name (RFC 013 D-9).
#[test]
fn a_deleted_accounts_changes_are_found_by_id_under_each_name_it_had_and_the_plan_says_no_name() {
    let r = rig();
    let stand = people_stand();
    let p = make_selection(&r, &stand, &deleted(KIM));
    assert!(p.people.read);
    assert_eq!(p.people.account_changes, 2, "B1 as Kim, B3 as Kimberly");
    assert_eq!(p.people.imported_changes, 0);
    assert!(p.refusals.is_empty(), "{:?}", p.refusals);
    assert!(p.is_runnable());
    assert!(p.rebuild.is_some(), "the history is rebuilt");
    let said = format!("{}\n{}", words(&p), p.facts.join("\n")).to_lowercase();
    for never in ["kim", "kimberly"] {
        assert!(!said.contains(never), "{never}: {said}");
    }
    assert!(said.contains("2 change(s) name it by id"), "{said}");
    // The digest names the account's id and the changes, and changes with them.
    assert!(p.facts.iter().any(|f| f.contains(KIM)));
    let other = make_selection(&r, &stand, &deleted(ANN));
    assert_eq!(other.people.account_changes, 1);
    assert_ne!(
        inklkunn_core::removal::digest("k", &p),
        inklkunn_core::removal::digest("k", &other)
    );
    // An account no change names has nothing to rebuild: the plan reads the history and finds no one.
    let nobody = make_selection(&r, &stand, &deleted(MONA));
    assert!(nobody.people.read);
    assert_eq!(nobody.people.account_changes, 0);
    assert!(!nobody.is_runnable());
    assert!(nobody.rebuild.is_none());
}

/// What the rebuild seals of a change: the account's name is out of it and its id stays; another account's message is as it was.
#[test]
fn the_rebuilt_message_of_a_deleted_accounts_change_has_no_name_and_keeps_the_id() {
    let r = rig();
    let stand = people_stand();
    let p = make_selection(&r, &stand, &deleted(KIM));
    let inner = p.inner.as_deref().unwrap();
    for (block, name) in [(B1, "Kim"), (B3, "Kimberly")] {
        let text = rebuilt_message(&inner.whole, &inner.removal, block, &[])
            .unwrap()
            .to_text();
        // The summary is the author's free text: it is listed by the plan, never changed. The actor's line is what goes.
        assert!(!text.contains(&format!("({name})")), "{block}: {text}");
        assert!(
            text.contains(&format!("Proposed-By: {KIM} deleted")),
            "the id stays: {text}"
        );
        assert!(text.contains("Removed:"), "{text}");
    }
    let text = rebuilt_message(&inner.whole, &inner.removal, B2, &[])
        .unwrap()
        .to_text();
    assert!(text.contains("Ann") && !text.contains("Removed:"), "{text}");
}

/// **An imported author's name** is taken out of the changes that carry it exactly, the kind staying; it is read, compared and
/// shown nowhere (not in the plan, the facts or the debug text of what holds it).
#[test]
fn an_imported_authors_name_is_found_as_the_message_holds_it_and_is_said_nowhere() {
    let r = rig();
    let stand = people_stand();
    let selection = Selection {
        imported_name: SecretName::parse(ADA),
        ..Selection::default()
    };
    let p = make_selection(&r, &stand, &selection);
    assert_eq!(p.people.imported_changes, 1);
    assert!(p.is_runnable(), "{:?}", p.refusals);
    let said = format!("{}\n{}\n{selection:?}", words(&p), p.facts.join("\n")).to_lowercase();
    for never in ["ada", "lovelace"] {
        assert!(!said.contains(never), "{never}: {said}");
    }
    assert!(said.contains("1 change(s) carry it"), "{said}");
    let inner = p.inner.as_deref().unwrap();
    let text = rebuilt_message(&inner.whole, &inner.removal, B4, &[])
        .unwrap()
        .to_text();
    assert!(
        !text.contains("Ada") && !text.contains("Lovelace"),
        "{text}"
    );
    assert!(
        text.to_lowercase().contains("person"),
        "the kind stays: {text}"
    );
    assert!(text.contains("Removed:"), "{text}");
    // A name no change carries, or only a part of one, is refused and removes nothing.
    for wrong in ["Ada", "ada lovelace", "Ada Lovelace "] {
        let Some(name) = SecretName::parse(wrong) else {
            continue;
        };
        let p = make_selection(
            &r,
            &stand,
            &Selection {
                imported_name: Some(name),
                ..Selection::default()
            },
        );
        assert_eq!(p.people.imported_changes, 0, "{wrong}");
        assert!(p.refusals.contains(&Refusal::NameNotFound), "{wrong}");
        assert!(!p.is_runnable(), "{wrong}");
    }
}

/// **RM-M5: the plan finds a deleted account by id in the store's own copies of a message**, not only in the sealed history: a failed
/// acceptance's intent holds the message it meant to seal (`Proposed-By: <id> (<name>)`), and no sealed change says so. The copy is
/// counted, it is redacted by structure (the name goes, the id stays), and the plan can run on it.
#[test]
fn a_failed_acceptances_copy_of_the_message_names_the_account_and_is_found_and_redacted() {
    use inklkunn_store::{
        AcceptanceBegin, AcceptanceId, AcceptanceOutcome, AcceptanceRecord, AcceptanceResult,
        AcceptanceStore, IntentId, IntentRecord,
    };
    let r = rig();
    propose(
        &r,
        OPEN,
        "an open one",
        "Nothing.\n",
        ProposalState::HeldForReview,
    );
    let message = Message::proposal(
        Summary::from_text("Mona edits the page").unwrap(),
        ProposalId::parse(OPEN).unwrap(),
        account(MONA, "Mona Secretname"),
        account(BEN, "Ben"),
        BlockId::new(B3).unwrap(),
    )
    .unwrap()
    .to_text();
    let acceptance = AcceptanceRecord {
        id: AcceptanceId::new(),
        proposal: ProposalId::parse(OPEN).unwrap(),
        revision: 1,
        wiki: r.wiki.id.clone(),
        view: "heads/main".to_owned(),
        acceptor: AccountId::parse(BEN).unwrap(),
        acceptor_role: Role::Maintainer,
        policy_version: "bootstrap-1".to_owned(),
        policy_block: None,
        hatch: false,
        proposer: AccountId::parse(MONA).unwrap().into(),
        digest: "d".repeat(64),
        bytes: 10,
        created_at: 20,
    };
    assert_eq!(
        r.store.begin_acceptance(&acceptance).unwrap(),
        AcceptanceBegin::Started
    );
    r.store
        .record_intent(&IntentRecord {
            id: IntentId::new(),
            acceptance: acceptance.id.clone(),
            wiki: r.wiki.id.clone(),
            view: "heads/main".to_owned(),
            base_block: B3.to_owned(),
            message_digest: inklkunn_store::message_digest(&message),
            message: message.clone(),
            created_at: 21,
        })
        .unwrap();
    r.store
        .finish_acceptance(&AcceptanceResult {
            acceptance: acceptance.id.clone(),
            outcome: AcceptanceOutcome::Failed {
                word: "wiki-busy".to_owned(),
            },
            at: 22,
        })
        .unwrap();

    let repo = PathBuf::from("/nowhere");
    let storage = stand();
    let inputs = PlanInputs {
        own_act: None,
        wiki: &r.wiki,
        repo: Path::new(&repo),
        storage: &storage,
        gov: &*r.store,
        proposals: &*r.store,
        removals: &*r.store,
        sealed: &r.sealed,
        flagged: false,
        unfinished_retirement: false,
        prikk: "prikk 0.67.0".to_owned(),
        repository_format: Some(10),
        made_format: None,
    };
    let selection = Selection {
        deleted: Some(AccountId::parse(MONA).unwrap()),
        ..Selection::default()
    };
    let p = plan_selection(&inputs, &selection).unwrap();
    assert_eq!(p.people.account_changes, 0, "no sealed change names Mona");
    assert_eq!(p.people.copies, 1, "{}", words(&p));
    assert!(p.is_runnable(), "{}", words(&p));
    let hit = p
        .cells
        .iter()
        .find(|c| c.table == "intents" && c.column == "message")
        .expect("the copy is a cell of the plan");
    assert!(hit.redacted, "{hit:?}");
    let value = value_of(&p, "intents", "message").expect("redacted");
    assert!(!value.contains("Secretname"), "{value}");
    assert!(value.contains(MONA), "the id stays: {value}");
    // And a person who is named nowhere finds nothing of the sort.
    let nobody = Selection {
        deleted: Some(AccountId::new()),
        ..Selection::default()
    };
    let none = plan_selection(&inputs, &nobody).unwrap();
    assert_eq!(none.people.copies, 0);
    assert!(!none.is_runnable());
}

/// **RM-N14: a comment the wiki does not have is refused at the plan**, as a proposal it does not have is: not planned as a link to clear that the
/// run would be refused at after the rebuild.
#[test]
fn a_hidden_comment_the_wiki_does_not_have_is_refused_at_the_plan() {
    const AUTHOR_ONLY: HiddenParts = HiddenParts {
        content: false,
        summary: false,
        author: true,
    };
    let r = rig();
    let missing = "019a0000-0000-7000-8000-0000000000e9";
    for kind in [
        HiddenItemKind::ProposalComment,
        HiddenItemKind::ClaimComment,
    ] {
        let act = hide(&r, item(kind, missing, None), AUTHOR_ONLY);
        let made = make(&r, &stand(), &[&act]);
        assert!(
            made.refusals
                .iter()
                .any(|f| matches!(f, Refusal::ItemNotFound { item, .. } if item == missing)),
            "{kind:?}: {:?}",
            made.refusals
        );
    }
}

/// **RM-O1: one predicate says *this wiki holds no name and none can arrive*.** A wiki that never named the account and is in format 11
/// (no prikk makes it from scratch: its plan has the format refusal and never clears) holds no name, so the deletion records it done; a wiki
/// that needs recovery, with an unfinished removal or retirement, or with a message the plan cannot read, may still receive a change that
/// names the account, and does not. A wiki that names the account is never without a name.
#[test]
fn a_wiki_that_names_no_one_holds_no_name_whatever_its_format_and_not_while_it_may_still_receive_one()
 {
    let r = rig();
    let stand = people_stand();
    let nobody = deleted(&AccountId::new().to_string());
    let plain = make_selection(&r, &stand, &nobody);
    assert!(
        plain.refusals.is_empty() && plain.holds_no_name(),
        "{:?}",
        plain.refusals
    );
    // Format 11, and 7 on a prikk that no longer makes it: the plan refuses the rebuild and the wiki holds no name all the same.
    for format in [11, 7] {
        let p = make_selection_with(&r, &stand, &nobody, |i| i.repository_format = Some(format));
        assert!(
            p.refusals
                .iter()
                .any(|f| matches!(f, Refusal::FormatNotMade { .. })),
            "{format}: {:?}",
            p.refusals
        );
        assert!(p.holds_no_name(), "{format}: {:?}", p.refusals);
    }
    // A wiki that may still receive a change.
    let flagged = make_selection_with(&r, &stand, &nobody, |i| i.flagged = true);
    assert!(flagged.refusals.contains(&Refusal::Flagged));
    assert!(
        !flagged.holds_no_name(),
        "a recovery flag: a change may still be sealed"
    );
    let retiring = make_selection_with(&r, &stand, &nobody, |i| i.unfinished_retirement = true);
    assert!(!retiring.holds_no_name(), "an unfinished retirement");
    // The same wiki once it is cleared holds no name again.
    let cleared = make_selection_with(&r, &stand, &nobody, |i| i.flagged = false);
    assert!(cleared.holds_no_name());
    // A wiki whose history names the account does not, whatever else it is.
    let named = make_selection_with(&r, &stand, &deleted(KIM), |i| {
        i.repository_format = Some(11)
    });
    assert!(!named.holds_no_name());
}
