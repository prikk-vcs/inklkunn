//! **A hide on a proposal's revision reaches the page change it became** (RFC 006 D-8; INV-13; handoff G-T4, correction H-2). The
//! proposer of a proposal is one person: when the author of its *first* revision is hidden and the proposal is accepted at its
//! *second*, every surface of the page change that the acceptance sealed says *hidden* in the proposer's place, and no byte of any of
//! them names the person. The content and the summary of a revision that was not the one sealed hide nothing of the change. The
//! records are the in-memory store's and the repository is a double. The person's name carries `ZEBRA`.

use axum::http::StatusCode;
use inklkunn_core::proposal::ProposalEdit;
use inklkunn_core::{IdentityAuthority, Principal};
use inklkunn_store::{
    AcceptanceId, AcceptanceOutcome, AcceptanceRecord, AcceptanceResult, AcceptanceStore,
    AccountId, FileChange, ProposalChange, ProposalId, ProposalOp, ProposalState, ProposalStore,
    ProposalTransition, Role,
};

use super::{AUTHOR, HIDING, HOME, borrowed, nothing_hidden_in, proposal_item, propose};
use crate::common::{
    Answer, NOW, World, add_person, block_id, get_as, op, person, post_form, service_text, shown,
    with_accounts,
};

const TEXT_ONE: &str = "---\ntitle: Home\n---\n\nFirst paragraph.\n\nOne more paragraph.\n";
const TEXT_TWO: &str = "---\ntitle: Home\n---\n\nFirst paragraph.\n\nTwo more paragraphs.\n";
const FIRST: &str = "A first try at the paragraph";
const SECOND: &str = "The paragraph, said better";

struct Seen {
    w: World,
    maintainer: AccountId,
    author: AccountId,
    reader: AccountId,
    proposal: ProposalId,
}

/// The accepted proposal's message, naming the proposer by `AUTHOR`.
fn message(id: &ProposalId, proposer: &AccountId, acceptor: &AccountId) -> String {
    use inklkunn_core::message::{Actor, BlockId, Message, Summary};
    use inklkunn_store::DisplayName;
    let actor = |id: &AccountId, name: &str| Actor::Account {
        id: id.clone(),
        name: DisplayName::new(name).expect("name"),
    };
    Message::proposal(
        Summary::new(SECOND).expect("summary"),
        id.clone(),
        actor(proposer, AUTHOR),
        actor(acceptor, "Mika Ito"),
        BlockId::new(&block_id(1)).expect("block"),
    )
    .expect("a message")
    .to_text()
}

/// The acceptance of revision `revision`, sealed as change 2, by hand (the records of it, as the acceptor writes them).
fn accept_revision(
    w: &World,
    id: &ProposalId,
    by: &AccountId,
    proposer: &AccountId,
    revision: u32,
) {
    let acceptance = AcceptanceId::new();
    w.store
        .begin_acceptance(&AcceptanceRecord {
            policy_block: None,
            hatch: false,
            id: acceptance.clone(),
            proposal: id.clone(),
            revision,
            wiki: w.wiki.id.clone(),
            view: "heads/main".to_owned(),
            acceptor: by.clone(),
            acceptor_role: Role::Maintainer,
            policy_version: "bootstrap".to_owned(),
            proposer: proposer.clone().into(),
            digest: "d".repeat(64),
            bytes: 10,
            created_at: NOW,
        })
        .unwrap();
    w.store
        .finish_acceptance(&AcceptanceResult {
            acceptance,
            outcome: AcceptanceOutcome::Sealed {
                block_id: block_id(2),
                patch_id: "a".repeat(64),
            },
            at: NOW,
        })
        .unwrap();
    // Taken in after the change is sealed: only a proposal held for review begins an acceptance (RM-N7).
    w.store
        .change_proposal(&ProposalChange {
            transition: ProposalTransition {
                proposal: id.clone(),
                op: ProposalOp::Accept,
                from: Some(ProposalState::HeldForReview),
                to: ProposalState::Accepted,
                actor: by.clone().into(),
                reason: None,
                at: NOW,
            },
            text: None,
            revision: None,
            superseded_by: None,
        })
        .unwrap();
}

/// The wiki: the author proposes (revision 1), revises (revision 2), and revision 2 is accepted as change 2, the tip.
async fn seen() -> Seen {
    let w = with_accounts(World::new(
        "handbook",
        "The Handbook",
        &[("pages/Home.md", HOME)],
    ));
    let (maintainer, author, reader) = (person(4), person(1), person(6));
    add_person(&w, &maintainer, "Mika Ito", Some(Role::Maintainer));
    add_person(&w, &author, AUTHOR, Some(Role::Contributor));
    add_person(&w, &reader, "Olu Reader", Some(Role::Observer));
    let proposal = propose(&w, &author, TEXT_ONE, FIRST).await;
    // The proposer comments on their own proposal while it is open: *Why is this here?* reviews it with the change.
    let a = post_form(
        &w,
        &format!("/handbook/-/proposals/{proposal}/comment"),
        Some(&author),
        &[("body", STAND)],
    )
    .await;
    assert_eq!(a.status, StatusCode::SEE_OTHER, "{}", a.body());
    let principal = Principal::session(&IdentityAuthority::for_tests(), author.clone());
    w.services
        .proposals
        .revise(
            &principal,
            &w.wiki,
            &proposal,
            ProposalEdit {
                summary: SECOND.to_owned(),
                files: vec![FileChange {
                    path: "pages/Home.md".to_owned(),
                    text: Some(TEXT_TWO.to_owned()),
                }],
                ..ProposalEdit::default()
            },
        )
        .expect("a second revision");
    accept_revision(&w, &proposal, &maintainer, &author, 2);
    w.fake.say(1, "Create the handbook");
    w.fake
        .show(1, shown(vec![op("create-file", &["pages/Home.md"])]));
    w.fake.set_files(&[("pages/Home.md", TEXT_TWO)]);
    w.fake.say(2, &message(&proposal, &author, &maintainer));
    w.fake
        .show(2, shown(vec![op("edit-text", &["pages/Home.md"])]));
    Seen {
        w,
        maintainer,
        author,
        reader,
        proposal,
    }
}

impl Seen {
    fn viewers(&self) -> Vec<Option<AccountId>> {
        vec![
            None,
            Some(self.reader.clone()),
            Some(self.author.clone()),
            Some(self.maintainer.clone()),
        ]
    }

    async fn hide(&self, seq: u32, parts: &[&str]) -> Answer {
        let item = proposal_item(&self.proposal, seq);
        let mut fields: Vec<(&str, &str)> = borrowed(&item);
        for p in parts {
            fields.push((p, "1"));
        }
        fields.push(("category", "harassment"));
        fields.push(("note", ""));
        post_form(
            &self.w,
            "/handbook/-/moderate",
            Some(&self.maintainer),
            &fields,
        )
        .await
    }

    /// Every surface of the page change, HTML and API.
    fn surfaces(&self) -> Vec<String> {
        let b = block_id(2);
        [
            "/handbook/-/history/Home".to_owned(),
            format!("/handbook/-/change/{b}"),
            "/handbook/-/changes".to_owned(),
            "/handbook/-/changes.atom".to_owned(),
            "/handbook/-/why/Home".to_owned(),
            "/handbook/-/api/v1/history/Home".to_owned(),
            "/handbook/-/api/v1/changes".to_owned(),
            format!("/handbook/-/api/v1/revisions/{b}"),
            "/handbook/-/api/v1/provenance/Home".to_owned(),
        ]
        .into()
    }
}

#[tokio::test]
async fn an_author_hidden_on_the_first_revision_is_hidden_on_the_change_the_second_became_everywhere()
 {
    let s = seen().await;
    // Before: the surfaces name the proposer (the fixture is not vacuous).
    let mut naming = 0;
    for uri in s.surfaces() {
        let a = read_as(&s, &uri, None).await;
        assert_eq!(a.status, StatusCode::OK, "{uri}: {}", a.body());
        if a.body().contains(AUTHOR) {
            naming += 1;
        }
    }
    assert!(naming >= 4, "{naming} surfaces name the proposer");
    let a = s.hide(1, &["part_author"]).await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    for uri in s.surfaces() {
        for who in s.viewers() {
            let a = read_as(&s, &uri, who.as_ref()).await;
            assert_eq!(a.status, StatusCode::OK, "{uri} as {who:?}: {}", a.body());
            assert!(
                !a.body().contains(AUTHOR) && !a.body().contains("Zed"),
                "{uri} as {who:?} names the proposer: {}",
                a.body()
            );
        }
    }
    // Where the person was named there is a tombstone in the person's place.
    let history = read_as(&s, "/handbook/-/history/Home", None).await.body();
    assert!(history.contains(HIDING), "{history}");
    // The summary of the change is the one that was sealed, and is shown: the hide was of the author alone.
    assert!(history.contains(SECOND), "{history}");
}

async fn read_as(s: &Seen, uri: &str, who: Option<&AccountId>) -> Answer {
    let uri = uri.replace("{b}", &block_id(2));
    get_as(&s.w, &uri, who).await
}

#[tokio::test]
async fn an_unhide_gives_the_name_back_on_every_surface_exactly() {
    let s = seen().await;
    let mut before = Vec::new();
    for uri in s.surfaces() {
        before.push(read_as(&s, &uri, None).await.bytes);
    }
    s.hide(1, &["part_author"]).await;
    let log = inklkunn_store::GovernanceStore::tombstone_log(&*s.w.store, &s.w.wiki.id, None, 50)
        .expect("the log");
    for hide in log
        .iter()
        .filter(|e| e.act == inklkunn_store::TombstoneAct::Hide)
    {
        let a = post_form(
            &s.w,
            "/handbook/-/moderate/unhide",
            Some(&s.maintainer),
            &[("hide", hide.id.as_str())],
        )
        .await;
        assert_eq!(a.status, StatusCode::SEE_OTHER, "{}", a.body());
    }
    let mut after = Vec::new();
    for uri in s.surfaces() {
        after.push(read_as(&s, &uri, None).await.bytes);
    }
    assert_eq!(before, after);
}

#[tokio::test]
async fn the_content_and_the_summary_of_a_revision_that_was_not_sealed_hide_nothing_of_the_change()
{
    let s = seen().await;
    // Revision 1's summary cannot be hidden by the form (an earlier revision has none to hide), and its content was not what the
    // change wrote: hiding the content of revision 1 changes no surface of the change.
    let mut before = Vec::new();
    for uri in s.surfaces() {
        before.push(read_as(&s, &uri, None).await.bytes);
    }
    let a = s.hide(1, &["part_content"]).await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    let mut after = Vec::new();
    for uri in s.surfaces() {
        after.push(read_as(&s, &uri, None).await.bytes);
    }
    assert_eq!(before, after);
}

// ------------------------------------------------------------------------------------ H-3: the other sentences

const STAND: &str = "I stand by this paragraph.";
const WITHDRAWN: &str = "No longer needed.";
/// The word that stands for a person that is hidden.
const HIDDEN_PERSON: &str = "(hidden)";

/// An open proposal of the author's (revision 1), a comment of theirs on it, and then withdrawn by them.
async fn withdrawn() -> Seen {
    let w = with_accounts(World::new(
        "handbook",
        "The Handbook",
        &[("pages/Home.md", HOME)],
    ));
    let (maintainer, author, reader) = (person(4), person(1), person(6));
    add_person(&w, &maintainer, "Mika Ito", Some(Role::Maintainer));
    add_person(&w, &author, AUTHOR, Some(Role::Contributor));
    add_person(&w, &reader, "Olu Reader", Some(Role::Observer));
    let proposal = propose(&w, &author, TEXT_ONE, FIRST).await;
    let a = post_form(
        &w,
        &format!("/handbook/-/proposals/{proposal}/comment"),
        Some(&author),
        &[("body", STAND)],
    )
    .await;
    assert_eq!(a.status, StatusCode::SEE_OTHER, "{}", a.body());
    let a = post_form(
        &w,
        &format!("/handbook/-/proposals/{proposal}/withdraw"),
        Some(&author),
        &[("reason", WITHDRAWN)],
    )
    .await;
    assert_eq!(a.status, StatusCode::SEE_OTHER, "{}", a.body());
    Seen {
        w,
        maintainer,
        author,
        reader,
        proposal,
    }
}

#[tokio::test]
async fn a_hidden_proposer_is_not_named_by_the_sentence_that_says_they_withdrew_or_by_their_own_comments()
 {
    let s = withdrawn().await;
    let page = format!("/handbook/-/proposals/{}", s.proposal);
    // Before: the page names the proposer in the withdrawal and on the comment (so the fixture is not vacuous).
    let before = get_as(&s.w, &page, Some(&s.reader)).await.body();
    assert!(
        before.contains(&format!(
            "{AUTHOR} withdrew this proposal. Reason: {WITHDRAWN}"
        )),
        "{before}"
    );
    assert!(before.contains(STAND), "{before}");
    let named = before.matches(AUTHOR).count();
    assert!(named >= 3, "{named} places name the proposer: {before}");
    let a = s.hide(1, &["part_author"]).await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    for who in s.viewers() {
        let a = get_as(&s.w, &page, who.as_ref()).await;
        assert_eq!(a.status, StatusCode::OK, "as {who:?}: {}", a.body());
        let body = a.body();
        assert!(
            !body.contains(AUTHOR) && !body.contains("Zed"),
            "as {who:?}: {body}"
        );
        // What was said is still said: the withdrawal, its reason and the comment, in the tombstone's word for the person.
        assert!(body.contains(WITHDRAWN), "as {who:?}: {body}");
        assert!(body.contains(STAND), "as {who:?}: {body}");
        assert!(
            body.contains(&format!(
                "{HIDDEN_PERSON} withdrew this proposal. Reason: {WITHDRAWN}"
            )),
            "as {who:?}: {body}"
        );
    }
}

/// **A removal that clears the link of a hidden author clears the person from the rows of the item too** (RM-M1): the log's steps, the
/// comments, and the review that *Why is this here?* shows. Without it the masks, which found the person by the proposal's link, would
/// stop matching and the page would name them again where the hide had hidden them.
#[tokio::test]
async fn after_a_removal_cleared_a_hidden_proposers_link_no_page_names_them_in_the_log_the_comments_or_the_review()
 {
    let s = withdrawn().await;
    let page = format!("/handbook/-/proposals/{}", s.proposal);
    // The maintainer holds the proposal, so they were told that the proposer took it back, by name (the fixture is not vacuous).
    let told = get_as(&s.w, "/-/inbox", Some(&s.maintainer)).await.body();
    assert!(told.contains(AUTHOR), "{told}");
    assert!(
        s.hide(1, &["part_author"]).await.status == StatusCode::OK,
        "the hide"
    );
    s.w.store.clear_proposal_author(&s.proposal);
    let told = get_as(&s.w, "/-/inbox", Some(&s.maintainer)).await;
    assert_eq!(told.status, StatusCode::OK);
    assert!(
        !told.body().contains(AUTHOR) && !told.body().contains("Zed"),
        "the inbox names the hidden proposer: {}",
        told.body()
    );
    for who in s.viewers() {
        let a = get_as(&s.w, &page, who.as_ref()).await;
        assert_eq!(a.status, StatusCode::OK, "as {who:?}: {}", a.body());
        let body = a.body();
        assert!(
            !body.contains(AUTHOR) && !body.contains("Zed"),
            "as {who:?}: {body}"
        );
        assert!(
            body.contains(WITHDRAWN) && body.contains(STAND),
            "as {who:?}: {body}"
        );
        assert!(
            body.contains(&format!(
                "{HIDDEN_PERSON} withdrew this proposal. Reason: {WITHDRAWN}"
            )),
            "as {who:?}: {body}"
        );
    }
    // The review that *Why is this here?* gives, of an accepted change: the proposer's own comment on it.
    let r = seen().await;
    r.hide(1, &["part_author"]).await;
    r.w.store.clear_proposal_author(&r.proposal);
    for who in r.viewers() {
        let a = get_as(&r.w, "/handbook/-/why/Home", who.as_ref()).await;
        assert_eq!(a.status, StatusCode::OK);
        let body = a.body();
        assert!(
            !body.contains(AUTHOR) && !body.contains("Zed"),
            "as {who:?}: {body}"
        );
        assert!(body.contains(STAND), "as {who:?}: {body}");
    }
}

#[tokio::test]
async fn why_is_this_here_does_not_name_a_hidden_proposer_in_the_review_of_their_change() {
    let s = seen().await;
    let why = get_as(&s.w, "/handbook/-/why/Home", None).await.body();
    assert!(why.contains(STAND), "{why}");
    assert!(why.contains(AUTHOR), "{why}");
    s.hide(1, &["part_author"]).await;
    for who in s.viewers() {
        let a = get_as(&s.w, "/handbook/-/why/Home", who.as_ref()).await;
        assert_eq!(a.status, StatusCode::OK);
        let body = a.body();
        assert!(!body.contains(AUTHOR) && !body.contains("Zed"), "{body}");
        assert!(body.contains(STAND), "{body}");
    }
}

// ------------------------------------------------------------------------------------ H-4: what a hidden change attached

/// `Home` with these two paragraphs (the first is the block `^b1`).
fn two_paragraphs(first: &str, second: &str) -> String {
    crate::common::page(
        &["title: Home", &format!("id: {}", crate::common::HOME_ID)],
        &format!("{first} ^b1\n\n{second}\n"),
    )
}

/// A wiki whose change 2 reworded `Home` and attached a source whose reference carries `ZEBRA`, and whose change 3 reworded `Home`
/// again and edited that source (so neither file of change 2 is the tip's, and change 2's content may be hidden).
pub(crate) fn attaching() -> (World, AccountId) {
    use inklkunn_core::knowledge::{Reference, ReferenceForm, SourceKind, source_path};
    let w = with_accounts(World::new(
        "handbook",
        "The Handbook",
        &[(
            "pages/Home.md",
            &two_paragraphs("The bridge opened.", "It crosses the river."),
        )],
    ));
    let maintainer = person(4);
    add_person(&w, &maintainer, "Mika Ito", Some(Role::Maintainer));
    w.fake.say(1, "Create the handbook");
    w.fake
        .show(1, shown(vec![op("create-file", &["pages/Home.md"])]));
    let mut s = crate::common::source(1, SourceKind::Primary);
    s.reference = Some(Reference {
        form: ReferenceForm::Citation,
        value: "ZEBRA harbour survey, page 12".to_owned(),
    });
    let path = source_path(&s.id);
    w.fake.set_files(&[
        (
            "pages/Home.md",
            &two_paragraphs("The bridge opened.", "It crosses the wide river."),
        ),
        (path.as_str(), &s.to_yaml()),
    ]);
    w.fake.say(2, &service_text("Reword it and cite a source"));
    w.fake.show(
        2,
        shown(vec![
            op("edit-text", &["pages/Home.md"]),
            op("create-file", &[path.as_str()]),
        ]),
    );
    let mut edited = s.clone();
    edited.availability = inklkunn_core::knowledge::Availability::Available;
    w.fake.set_files(&[
        (
            "pages/Home.md",
            &two_paragraphs(
                "The bridge was opened in 1950.",
                "It crosses the wide river.",
            ),
        ),
        (path.as_str(), &edited.to_yaml()),
    ]);
    w.fake.say(3, &service_text("Reword it again"));
    w.fake.show(
        3,
        shown(vec![
            op("edit-text", &["pages/Home.md"]),
            op("edit-text", &[path.as_str()]),
        ]),
    );
    (w, maintainer)
}

#[tokio::test]
async fn the_sources_a_hidden_change_attached_are_not_read_or_quoted_and_the_line_says_they_are_hidden()
 {
    let (w, maintainer) = attaching();
    let urls = ["/handbook/-/why/Home", "/handbook/-/api/v1/provenance/Home"];
    for uri in urls {
        let a = get_as(&w, uri, None).await;
        assert_eq!(a.status, StatusCode::OK, "{uri}: {}", a.body());
        assert!(
            a.body().contains("ZEBRA harbour survey"),
            "{uri}: {}",
            a.body()
        );
    }
    let a = post_form(
        &w,
        "/handbook/-/moderate",
        Some(&maintainer),
        &[
            ("kind", "page-revision"),
            ("block", block_id(2).as_str()),
            ("part_content", "1"),
            ("category", "personal-data"),
            ("note", ""),
        ],
    )
    .await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    for uri in urls {
        for who in [None, Some(&maintainer)] {
            let a = get_as(&w, uri, who).await;
            assert_eq!(a.status, StatusCode::OK, "{uri}: {}", a.body());
            nothing_hidden_in(&a, uri);
            assert!(!a.body().contains("harbour survey"), "{uri}: {}", a.body());
        }
    }
    let page = get_as(&w, "/handbook/-/why/Home", None).await.body();
    assert!(
        page.contains("The sources this change attached are hidden by moderation."),
        "{page}"
    );
    assert!(page.contains(HIDING_FACT), "{page}");
    let api: serde_json::Value = serde_json::from_slice(
        &get_as(&w, "/handbook/-/api/v1/provenance/Home", None)
            .await
            .bytes,
    )
    .expect("json");
    let hidden = api
        .get("changes")
        .and_then(|c| c.as_array())
        .into_iter()
        .flatten()
        .find_map(|c| {
            let at = c.get("attached_sources")?;
            at.get("hidden").map(|h| (at.clone(), h.clone()))
        })
        .expect("a change whose attached sources are hidden");
    assert_eq!(hidden.1, serde_json::json!(["content"]));
    assert_eq!(hidden.0.get("sources"), Some(&serde_json::json!([])));
}

/// A line of the tombstone the page draws for a hidden text (the part, the reason, the role, the date).
const HIDING_FACT: &str = "personal data";

// ------------------------------------------------------------------------------------ H-7: a rollback quotes no hidden summary

const QUOTED: &str = "ZEBRASUMMARY fix the contact";

/// A wiki whose change 2 has the summary `QUOTED`, whose change 3 is a rollback made before H-7 (*Undo: * and those words), whose
/// change 4 says something else after *Undo: * and whose change 5 is the tip.
fn undone() -> (World, AccountId) {
    let w = with_accounts(World::new(
        "handbook",
        "The Handbook",
        &[("pages/Home.md", HOME)],
    ));
    let maintainer = person(4);
    add_person(&w, &maintainer, "Mika Ito", Some(Role::Maintainer));
    w.fake.say(1, "Create the handbook");
    w.fake
        .show(1, shown(vec![op("create-file", &["pages/Home.md"])]));
    let lines = [
        (2, QUOTED.to_owned()),
        (3, format!("Undo: {QUOTED}")),
        (4, "Undo: a different line".to_owned()),
        (5, "Tidy the home page".to_owned()),
    ];
    for (n, summary) in lines {
        w.fake.set(
            "pages/Home.md",
            &format!("---\ntitle: Home\n---\n\nVersion {n}.\n"),
        );
        w.fake.say(n, &service_text(&summary));
        w.fake
            .show(n, shown(vec![op("edit-text", &["pages/Home.md"])]));
    }
    (w, maintainer)
}

#[tokio::test]
async fn a_rollback_made_before_quotes_a_summary_that_is_hidden_now_and_is_masked_with_it() {
    let (w, maintainer) = undone();
    let surfaces = [
        "/handbook/-/history/Home".to_owned(),
        format!("/handbook/-/change/{}", block_id(3)),
        "/handbook/-/changes".to_owned(),
        "/handbook/-/api/v1/history/Home".to_owned(),
        "/handbook/-/api/v1/changes".to_owned(),
        format!("/handbook/-/api/v1/revisions/{}", block_id(3)),
    ];
    for uri in &surfaces {
        let a = get_as(&w, uri, None).await;
        assert_eq!(a.status, StatusCode::OK, "{uri}: {}", a.body());
        assert!(a.body().contains(QUOTED), "{uri}");
    }
    let a = post_form(
        &w,
        "/handbook/-/moderate",
        Some(&maintainer),
        &[
            ("kind", "page-revision"),
            ("block", block_id(2).as_str()),
            ("part_summary", "1"),
            ("category", "personal-data"),
            ("note", ""),
        ],
    )
    .await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    for uri in &surfaces {
        for who in [None, Some(&maintainer)] {
            let a = get_as(&w, uri, who).await;
            assert_eq!(a.status, StatusCode::OK, "{uri}: {}", a.body());
            nothing_hidden_in(&a, uri);
        }
    }
    // A line that only begins as a rollback's does is untouched, and so is the tip's.
    let history = get_as(&w, "/handbook/-/history/Home", None).await.body();
    assert!(history.contains("Undo: a different line"), "{history}");
    assert!(history.contains("Tidy the home page"), "{history}");
    // The rollback's own line is the tombstone's, as a hidden summary is.
    let change = get_as(&w, &surfaces[1], None).await.body();
    assert!(change.contains(HIDING), "{change}");
    // An unhide gives the line back.
    let log = inklkunn_store::GovernanceStore::tombstone_log(&*w.store, &w.wiki.id, None, 50)
        .expect("the log");
    for hide in log
        .iter()
        .filter(|e| e.act == inklkunn_store::TombstoneAct::Hide)
    {
        let a = post_form(
            &w,
            "/handbook/-/moderate/unhide",
            Some(&maintainer),
            &[("hide", hide.id.as_str())],
        )
        .await;
        assert_eq!(a.status, StatusCode::SEE_OTHER, "{}", a.body());
    }
    for uri in &surfaces {
        let a = get_as(&w, uri, None).await;
        assert!(a.body().contains(QUOTED), "{uri}");
    }
}
