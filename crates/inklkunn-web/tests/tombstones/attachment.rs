//! **One file, taken down** (RFC 011 D-5, D-6; handoff A-T4; acceptance criteria 5, 6 for the surfaces; threat model C-15i, C-17d): the
//! page about a file (its name, size and type, the licence and the attribution its sidecar states **as escaped text**, an image's preview
//! from the content origin, the two actions for the people who moderate); the form that hides one file and its sidecar in one act,
//! **allowed at the tip** for a file and still refused for a page; the unhide that takes both back; the form that sends a proposal
//! removing the file, naming the pages that show it; and that the screens say *the file*, never the record's kind. The records are the
//! in-memory store's and the repository is a double.

use axum::http::StatusCode;
use inklkunn_store::{GovernanceStore, TombstoneAct, TombstoneEventId};

use super::surfaces::{file_as, hide_file, with_attachment};
use super::{Env, change, page_item, read};
use crate::common::{self, get_as, post_form};

/// The moderation log's events of the wiki, newest first.
fn log_of(e: &Env) -> Vec<inklkunn_store::TombstoneEvent> {
    e.w.store
        .tombstone_log(&e.w.wiki.id, None, 50)
        .expect("the log")
}

const PAGE: &str = "/handbook/-/attachment/tray.png";

/// The tip the removal form says it was shown at (its hidden field).
fn tip_of(body: &str) -> String {
    let at = body.find("name=\"tip\" value=\"").expect("the tip field");
    body.get(at + "name=\"tip\" value=\"".len()..)
        .and_then(|rest| rest.split('"').next())
        .expect("a value")
        .to_owned()
}

#[tokio::test]
async fn the_page_about_a_file_says_what_the_sidecar_says_as_text_and_nothing_else() {
    let e = with_attachment().await;
    // A hostile sidecar: markup, an address, quotes and an ampersand in each value.
    e.w.fake.set_bytes(
        "attachments/tray.png.meta.yaml",
        b"license: \"CC0 <script>alert(1)</script>\"\nattribution: \"Ann <https://evil.example/x?a=1&b=2> end\"\nsource: https://evil.example/source\n",
    );
    for who in [None, Some(e.reader.clone())] {
        let a = get_as(&e.w, PAGE, who.as_ref()).await;
        assert_eq!(a.status, StatusCode::OK, "{who:?}: {}", a.body());
        let body = a.body();
        assert!(
            body.contains("File tray.png")
                && body.contains("Name: tray.png")
                && body.contains("Size: ")
                && body.contains("Type: image/png"),
            "{body}"
        );
        // The licence and the attribution are text, escaped, and an address in them is no link (C-17d).
        assert!(
            body.contains("License: CC0 ") && body.contains("alert(1)"),
            "{body}"
        );
        assert!(!body.contains("<script>alert(1)"), "{body}");
        assert!(
            body.contains("Attribution: Ann ") && body.contains("https://evil.example/x?a=1"),
            "{body}"
        );
        assert!(
            body.contains("Source: https://evil.example/source"),
            "{body}"
        );
        assert!(
            !body.contains("href=\"https://evil.example"),
            "an address a sidecar states is never a link: {body}"
        );
        // An image shows from the content origin, and is no download.
        assert!(
            body.contains("<img src=\"http://localhost:8081/handbook/-/file/tray.png\" alt=\"Preview of tray.png\">"),
            "{body}"
        );
        assert!(!body.contains("Download tray.png"), "{body}");
        // The actions are for the people who moderate.
        assert!(
            !body.contains("Hide this file") && !body.contains("Propose removing this file"),
            "{who:?}: {body}"
        );
    }
    let a = get_as(&e.w, PAGE, Some(&e.maintainer)).await;
    let body = a.body();
    assert!(
        body.contains("href=\"/handbook/-/attachment-hide/tray.png\">Hide this file</a>")
            && body.contains(
                "href=\"/handbook/-/attachment-remove/tray.png\">Propose removing this file</a>"
            ),
        "{body}"
    );
}

/// L-2: the wiki's licence is said for a file whose note says none, never for a note that is hidden or cannot be read (it may state one).
#[tokio::test]
async fn the_wikis_licence_is_not_said_for_a_note_that_is_hidden() {
    use inklkunn_store::{
        Actor, GovernanceStore, HiddenItem, HiddenItemKind, HiddenParts, ReasonCategory, Role,
        TombstoneAct, TombstoneActId, TombstoneEvent, TombstoneEventId,
    };
    let e = with_attachment().await;
    let plain = get_as(&e.w, PAGE, None).await;
    assert!(plain.body().contains("License: ZEBRA-licence"));
    // The sidecar alone is hidden (the file is not): its page says the note is hidden and does not say the wiki's licence in its place.
    e.w.store
        .record_tombstone_event(&TombstoneEvent {
            id: TombstoneEventId::new(),
            act_id: TombstoneActId::new(),
            wiki: e.w.wiki.id.clone(),
            at: common::NOW,
            act: TombstoneAct::Hide,
            item: HiddenItem {
                kind: HiddenItemKind::PageRevision,
                id: change(4),
                reference: Some("attachments/tray.png.meta.yaml".to_owned()),
            },
            parts: HiddenParts {
                content: true,
                summary: false,
                author: false,
            },
            category: Some(ReasonCategory::PersonalData),
            note: None,
            affected: None,
            by: Actor {
                account: e.maintainer.clone(),
                rung: Role::Maintainer,
            },
            policy_block: None,
            of_event: None,
            appeal: None,
            declined_transition: None,
        })
        .expect("a hide");
    let a = get_as(&e.w, PAGE, None).await;
    let body = a.body();
    assert_eq!(a.status, StatusCode::OK, "{body}");
    assert!(
        body.contains("is hidden by moderation") && !body.contains("ZEBRA"),
        "{body}"
    );
    assert!(
        !body.contains("The wiki&#39;s license applies")
            && !body.contains("The wiki's license applies"),
        "no licence is said where the note that may state one is hidden: {body}"
    );
}

#[tokio::test]
async fn a_file_that_is_no_image_says_it_is_a_download_and_offers_it_as_one_step() {
    let e = with_attachment().await;
    e.w.fake
        .set_bytes("attachments/plan.pdf", b"%PDF-1.4 ZEBRA");
    let a = get_as(&e.w, "/handbook/-/attachment/plan.pdf", None).await;
    let body = a.body();
    assert_eq!(a.status, StatusCode::OK, "{body}");
    assert!(
        body.contains("Type: application/pdf")
            && body.contains("This file is not shown in the wiki. Download it to open it.")
            && body.contains(
                "<a href=\"http://localhost:8081/handbook/-/file/plan.pdf\">Download plan.pdf</a>"
            ),
        "{body}"
    );
    assert!(!body.contains("<img"), "{body}");
    // No sidecar: the wiki's own licence is said, so a file always leads to one.
    assert!(
        body.contains("No license is recorded for this file. The wiki&#39;s license applies: ")
            || body.contains("No license is recorded for this file. The wiki's license applies: "),
        "{body}"
    );
}

#[tokio::test]
async fn what_is_not_there_and_what_cannot_be_a_file_are_one_not_found() {
    let e = with_attachment().await;
    let missing = get_as(&e.w, "/handbook/-/attachment/nothing.png", None).await;
    let sidecar = get_as(&e.w, "/handbook/-/attachment/tray.png.meta.yaml", None).await;
    let unknown = get_as(&e.w, "/nowhere/-/attachment/tray.png", None).await;
    for a in [&missing, &sidecar] {
        assert_eq!(a.status, StatusCode::NOT_FOUND, "{}", a.body());
    }
    // The page is the same for all three, save the address it says it was asked at (the language switch returns to it).
    let said = |a: &common::Answer, address: &str| a.body().replace(address, "ADDRESS");
    assert_eq!(
        said(&missing, "/handbook/-/attachment/nothing.png"),
        said(&sidecar, "/handbook/-/attachment/tray.png.meta.yaml")
    );
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_eq!(
        said(&missing, "/handbook/-/attachment/nothing.png"),
        said(&unknown, "/nowhere/-/attachment/tray.png"),
        "byte for byte"
    );
}

#[tokio::test]
async fn one_file_is_hidden_with_its_sidecar_while_the_page_its_change_wrote_stays_whole_and_an_unhide_brings_both_back()
 {
    let e = with_attachment().await;
    e.w.fake
        .set_bytes("attachments/seed.png", b"\x89PNG\r\n\x1a\nSEED");
    // Change 4 wrote the home page as well as the files: the case an import is.
    e.w.fake.show(
        4,
        common::shown(vec![
            common::op("edit-text", &["pages/Home.md"]),
            common::op("create-file", &["attachments/tray.png"]),
            common::op("create-file", &["attachments/tray.png.meta.yaml"]),
            common::op("create-file", &["attachments/seed.png"]),
        ]),
    );
    let before = read(&e, "/handbook/Home", None).await;
    assert_eq!(before.status, StatusCode::OK, "{}", before.body());
    let made = hide_file(&e).await;
    assert_eq!(made.status, StatusCode::OK, "{}", made.body());
    let events = log_of(&e);
    assert_eq!(events.len(), 2, "the file and its sidecar: {events:?}");
    assert_eq!(
        events.first().map(|ev| ev.act_id.clone()),
        events.get(1).map(|ev| ev.act_id.clone()),
        "one act, so one appeal and one unhide can take both"
    );
    let mut references: Vec<String> = events
        .iter()
        .map(|ev| ev.item.reference.clone().unwrap_or_default())
        .collect();
    references.sort();
    assert_eq!(
        references,
        ["attachments/tray.png", "attachments/tray.png.meta.yaml"]
    );
    assert!(events.iter().all(|ev| ev.act == TombstoneAct::Hide
        && ev.item.id == change(4)
        && ev.parts.content
        && !ev.parts.summary
        && !ev.parts.author));
    // The other file of that very change, and the page the change wrote, are as they were.
    let other = common::request(
        &e.w,
        common::CONTENT,
        "GET",
        "/handbook/-/file/seed.png",
        &[],
    )
    .await;
    assert_eq!(other.status, StatusCode::OK, "{}", other.body());
    assert!(other.bytes.ends_with(b"SEED"));
    let after = read(&e, "/handbook/Home", None).await;
    assert_eq!(after.status, StatusCode::OK, "{}", after.body());
    assert!(
        after.body().contains("Plain tip paragraph."),
        "the page the same change wrote is not hidden by a file's hide: {}",
        after.body()
    );
    for uri in [
        format!("/handbook/-/change/{}", change(4)),
        "/handbook/-/history/Home".to_owned(),
    ] {
        let a = read(&e, &uri, None).await;
        assert_eq!(a.status, StatusCode::OK, "{uri}: {}", a.body());
        assert!(
            !a.body().contains("Hidden by moderation"),
            "{uri}: a file's hide is not the change's content hidden: {}",
            a.body()
        );
    }
    // The file is gone from its address, its page is its tombstone, and the log says the file.
    let gone = file_as(&e, None).await;
    assert_eq!(gone.status, StatusCode::GONE);
    let page = read(&e, PAGE, None).await;
    assert!(page.body().contains("This file is hidden by moderation."));
    // M-3: the log is public, and a file's name may be what is to be hidden (a name that is a person's): only the people who moderate read it.
    for who in [None, Some(e.reader.clone()), Some(e.author.clone())] {
        let log = read(&e, "/handbook/-/moderation", who.as_ref()).await;
        assert!(
            log.body().contains("A file") && !log.body().contains("tray.png"),
            "{who:?}: {}",
            log.body()
        );
        assert!(
            !log.body().contains("/-/attachment/"),
            "no address that names the file: {}",
            log.body()
        );
    }
    let log = read(&e, "/handbook/-/moderation", Some(&e.maintainer)).await;
    assert!(log.body().contains("The file tray.png"), "{}", log.body());
    assert!(
        !log.body().contains("page-revision") && !log.body().contains("A change in the history"),
        "never the record's kind: {}",
        log.body()
    );
    // Hidden again: refused with the sentence of a hide that is already there.
    let again = hide_file(&e).await;
    assert_eq!(again.status, StatusCode::CONFLICT, "{}", again.body());
    // An unhide of the file's record takes the sidecar's back in the same act.
    let file_record: TombstoneEventId = events
        .iter()
        .find(|ev| ev.item.reference.as_deref() == Some("attachments/tray.png"))
        .map(|ev| ev.id.clone())
        .expect("the file's record");
    let restored = post_form(
        &e.w,
        "/handbook/-/moderate/unhide",
        Some(&e.maintainer),
        &[("hide", file_record.as_str())],
    )
    .await;
    assert_eq!(
        restored.status,
        StatusCode::SEE_OTHER,
        "{}",
        restored.body()
    );
    let back = file_as(&e, None).await;
    assert_eq!(back.status, StatusCode::OK);
    let page = read(&e, PAGE, None).await;
    assert!(
        page.body().contains("License: ZEBRA-licence"),
        "the sidecar is back with its file: {}",
        page.body()
    );
    let unhides = log_of(&e)
        .into_iter()
        .filter(|ev| ev.act == TombstoneAct::Unhide)
        .count();
    assert_eq!(unhides, 2, "both records are taken back");
}

#[tokio::test]
async fn an_unhide_from_either_row_of_the_act_takes_the_whole_act_back() {
    let e = with_attachment().await;
    let made = hide_file(&e).await;
    assert_eq!(made.status, StatusCode::OK, "{}", made.body());
    // The sidecar's row, the one the log lists first: restoring it restores the file too.
    let side = log_of(&e)
        .into_iter()
        .find(|ev| ev.item.reference.as_deref() == Some("attachments/tray.png.meta.yaml"))
        .expect("the sidecar's record");
    let restored = post_form(
        &e.w,
        "/handbook/-/moderate/unhide",
        Some(&e.maintainer),
        &[("hide", side.id.as_str())],
    )
    .await;
    assert_eq!(
        restored.status,
        StatusCode::SEE_OTHER,
        "{}",
        restored.body()
    );
    assert_eq!(file_as(&e, None).await.status, StatusCode::OK);
    let page = read(&e, PAGE, None).await;
    assert!(
        page.body().contains("License: ZEBRA-licence"),
        "{}",
        page.body()
    );
    // And once taken back it can be hidden again, the same act again.
    let again = hide_file(&e).await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.body());
    assert_eq!(file_as(&e, None).await.status, StatusCode::GONE);
}

/// L-3: a hide of the content of a change that wrote only files, made by the form for a change (the files are no longer at the tip, so the
/// tip rule lets it), counts as the change's: it cannot be made again and again, and it hides the files the change wrote.
/// L-4: a hide is bound to the change that wrote the file as it was read; when the file is written again before the act is done, the hide
/// names a change that is no longer the file's writer, and the moderator is told so (and looks again) instead of being told it is hidden.
#[tokio::test]
async fn a_file_written_again_while_it_is_hidden_says_the_records_changed() {
    use inklkunn_core::tombstone::ModerationError;
    use inklkunn_store::ReasonCategory;
    let e = with_attachment().await;
    let wiki = e.w.wiki.clone();
    let principal = inklkunn_core::Principal::session(
        &inklkunn_core::IdentityAuthority::for_tests(),
        e.maintainer.clone(),
    );
    let done = e.w.services.moderation.hide_file_between(
        &principal,
        &wiki,
        "tray.png",
        ReasonCategory::Copyright,
        "",
        &|| {
            e.w.fake
                .set_bytes("attachments/tray.png", b"\x89PNG\r\n\x1a\nREWRITTEN");
            e.w.fake.show(
                6,
                common::shown(vec![common::op("edit-text", &["attachments/tray.png"])]),
            );
        },
    );
    assert!(matches!(done, Err(ModerationError::Changed)), "{done:?}");
    // And with nothing moving the act is what it was.
    let calm = e.w.services.moderation.hide_file_between(
        &principal,
        &wiki,
        "tray.png",
        ReasonCategory::Copyright,
        "",
        &|| {},
    );
    assert!(
        calm.is_ok() || matches!(calm, Err(ModerationError::AlreadyHidden)),
        "{calm:?}"
    );
}

#[tokio::test]
async fn a_change_of_files_alone_is_hidden_once_by_the_form_for_a_change() {
    let e = with_attachment().await;
    e.w.fake.remove("attachments/tray.png");
    e.w.fake.remove("attachments/tray.png.meta.yaml");
    e.w.fake.show(
        5,
        common::shown(vec![
            common::op("delete-node", &["attachments/tray.png"]),
            common::op("delete-node", &["attachments/tray.png.meta.yaml"]),
        ]),
    );
    let item = page_item(4);
    let borrowed: Vec<(&str, &str)> = item.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let first = super::hide(&e, &borrowed, &["part_content"], "").await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body());
    let records = log_of(&e).len();
    let again = super::hide(&e, &borrowed, &["part_content"], "").await;
    assert_eq!(
        again.status,
        StatusCode::CONFLICT,
        "the content of the change is hidden already: {}",
        again.body()
    );
    assert_eq!(log_of(&e).len(), records, "and nothing more is recorded");
}

#[tokio::test]
async fn a_hide_of_a_page_at_the_tip_is_still_refused_with_the_sentence_and_a_file_is_not_a_page() {
    let e = with_attachment().await;
    // The text at the tip is change 3's: its change cannot be hidden (RFC 006 D-8, which is for pages).
    let item = page_item(3);
    let borrowed: Vec<(&str, &str)> = item.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let refused = super::hide(&e, &borrowed, &["part_content"], "").await;
    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body());
    assert!(
        refused.body().contains("current text is never hidden"),
        "{}",
        refused.body()
    );
    assert!(log_of(&e).is_empty());
    // The file the tip holds, in the same wiki, can be.
    let made = hide_file(&e).await;
    assert_eq!(made.status, StatusCode::OK, "{}", made.body());
}

#[tokio::test]
async fn the_hide_form_is_for_the_people_who_may_and_a_missing_file_is_not_found() {
    let e = with_attachment().await;
    // A reader who may not moderate: the form says so, and nothing is hidden.
    let form = get_as(
        &e.w,
        "/handbook/-/attachment-hide/tray.png",
        Some(&e.reader),
    )
    .await;
    assert_eq!(form.status, StatusCode::FORBIDDEN, "{}", form.body());
    let done = post_form(
        &e.w,
        "/handbook/-/attachment-hide/tray.png",
        Some(&e.reader),
        &[("category", "spam"), ("note", "")],
    )
    .await;
    assert_eq!(done.status, StatusCode::FORBIDDEN, "{}", done.body());
    assert!(log_of(&e).is_empty());
    // Signed out: an account is needed.
    let anonymous = get_as(&e.w, "/handbook/-/attachment-hide/tray.png", None).await;
    assert_eq!(anonymous.status, StatusCode::FORBIDDEN);
    // The form of the moderator names the file and says what hiding does; no category shows the form again.
    let form = get_as(
        &e.w,
        "/handbook/-/attachment-hide/tray.png",
        Some(&e.maintainer),
    )
    .await;
    assert_eq!(form.status, StatusCode::OK, "{}", form.body());
    assert!(
        form.body()
            .contains("Hiding tray.png takes the file and its license information out"),
        "{}",
        form.body()
    );
    assert!(!form.body().contains("page-revision"), "{}", form.body());
    let none = post_form(
        &e.w,
        "/handbook/-/attachment-hide/tray.png",
        Some(&e.maintainer),
        &[("note", "")],
    )
    .await;
    assert_eq!(
        none.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        none.body()
    );
    assert!(log_of(&e).is_empty());
    // A file that is not there, a sidecar and a name no file has are one not-found.
    for rel in ["nothing.png", "tray.png.meta.yaml", "a%5Cb.png"] {
        let a = get_as(
            &e.w,
            &format!("/handbook/-/attachment-hide/{rel}"),
            Some(&e.maintainer),
        )
        .await;
        assert_eq!(a.status, StatusCode::NOT_FOUND, "{rel}: {}", a.body());
    }
}

#[tokio::test]
async fn the_removal_form_names_the_pages_that_show_the_file_and_sends_a_proposal_that_removes_it_with_its_sidecar()
 {
    let e = with_attachment().await;
    // A page that embeds the file and a page that links to it as the BookStack converter writes a link.
    e.w.fake.set_files(&[
        (
            "pages/Tray.md",
            "---\ntitle: Tray\n---\n\nSee ![[tray.png]] and ![the tray](../attachments/tray.png).\n",
        ),
        (
            "pages/Notes.md",
            "---\ntitle: Notes\n---\n\nThe [picture](../attachments/tray.png).\n",
        ),
    ]);
    let form = get_as(
        &e.w,
        "/handbook/-/attachment-remove/tray.png",
        Some(&e.author),
    )
    .await;
    assert_eq!(form.status, StatusCode::OK, "{}", form.body());
    let body = form.body();
    assert!(
        body.contains("This sends a proposal to remove tray.png and its license information.")
            && body.contains("Pages that currently show or link to this file:")
            && body.contains("<a href=\"/handbook/Notes\">Notes</a>")
            && body.contains("<a href=\"/handbook/Tray\">Tray</a>")
            && body.contains("value=\"Remove the file tray.png\""),
        "{body}"
    );
    // L-9: the form carries the tip it was shown at. A request that carries another (the tip moved since) is told so and proposes nothing.
    let tip = tip_of(&body);
    let stale = post_form(
        &e.w,
        "/handbook/-/attachment-remove/tray.png",
        Some(&e.author),
        &[("summary", ""), ("tip", &common::block_id(1))],
    )
    .await;
    assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.body());
    assert!(
        stale
            .body()
            .contains("This file is no longer there. No proposal was sent."),
        "{}",
        stale.body()
    );
    let none = post_form(
        &e.w,
        "/handbook/-/attachment-remove/tray.png",
        Some(&e.author),
        &[("summary", "")],
    )
    .await;
    assert_eq!(none.status, StatusCode::CONFLICT, "no tip, no proposal");
    // Sent: a proposal is held for review, which removes the file and its sidecar against the tip.
    let made = post_form(
        &e.w,
        "/handbook/-/attachment-remove/tray.png",
        Some(&e.author),
        &[("summary", ""), ("tip", &tip)],
    )
    .await;
    assert_eq!(made.status, StatusCode::SEE_OTHER, "{}", made.body());
    let at = made.header("location").unwrap().to_owned();
    let id = at.split("/proposals/").nth(1).expect("an address");
    use inklkunn_store::ProposalStore;
    let proposal = inklkunn_store::ProposalId::parse(id.split(['/', '?']).next().unwrap())
        .expect("a proposal id");
    let revision =
        e.w.store
            .revisions(&proposal, Some(&e.author))
            .unwrap()
            .into_iter()
            .next()
            .expect("a revision");
    let files: Vec<(String, bool)> = revision
        .content
        .files
        .iter()
        .map(|f| (f.path.clone(), f.text.is_none()))
        .collect();
    assert_eq!(
        files,
        [
            ("attachments/tray.png".to_owned(), true),
            ("attachments/tray.png.meta.yaml".to_owned(), true)
        ],
        "both removed, nothing written"
    );
    let record =
        e.w.store
            .proposal(&proposal, Some(&e.author))
            .unwrap()
            .expect("record");
    assert_eq!(record.summary, "Remove the file tray.png");
    // The proposal's page says what it removes and names the pages that show it, as links.
    let page = get_as(&e.w, &at, Some(&e.author)).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body());
    let body = page.body();
    assert!(
        body.contains("Removes the file tray.png and its license information.")
            && body.contains("<a href=\"/handbook/Notes\">Notes</a>")
            && body.contains("<a href=\"/handbook/Tray\">Tray</a>")
            && body.contains("href=\"/handbook/-/attachment/tray.png\""),
        "{body}"
    );
    // A file that is not there is not found.
    let nothing = get_as(
        &e.w,
        "/handbook/-/attachment-remove/nothing.png",
        Some(&e.author),
    )
    .await;
    assert_eq!(nothing.status, StatusCode::NOT_FOUND);
}

/// N-5: a file's removal meets the protections of the pages that show it, **said before the person writes** (the removal's form) and on
/// the proposal's page; what the acceptance does with them is `inklkunn-core`'s `acceptance::tests::protections`.
#[tokio::test]
async fn the_removal_form_and_the_proposal_say_what_the_protection_of_a_page_that_shows_the_file_asks()
 {
    let e = with_attachment().await;
    e.w.fake.set_files(&[
        (
            "pages/Tray.md",
            "---\ntitle: Tray\n---\n\nSee ![[tray.png]].\n",
        ),
        (
            "pages/Notes.md",
            "---\ntitle: Notes\n---\n\nNothing shown here.\n",
        ),
    ]);
    let before = get_as(
        &e.w,
        "/handbook/-/attachment-remove/tray.png",
        Some(&e.author),
    )
    .await;
    assert!(
        !before.body().contains("Protections"),
        "no protection, none said: {}",
        before.body()
    );
    // A page that shows nothing is protected: nothing is said of it. The page that shows the file is protected: it is said, by name.
    for (title, reason) in [
        ("Notes", "Not this one."),
        ("Tray", "The tray is disputed."),
    ] {
        let set = post_form(
            &e.w,
            "/handbook/-/protect",
            Some(&e.maintainer),
            &[
                ("target", "page"),
                ("title", title),
                ("require", "review"),
                ("role", ""),
                ("reason", reason),
                ("days", "7"),
                ("act", "set"),
            ],
        )
        .await;
        assert_eq!(set.status, StatusCode::SEE_OTHER, "{}", set.body());
    }
    let form = get_as(
        &e.w,
        "/handbook/-/attachment-remove/tray.png",
        Some(&e.author),
    )
    .await;
    let body = form.body();
    assert!(
        body.contains("On the page Tray.") && body.contains("Reason: The tray is disputed."),
        "{body}"
    );
    assert!(
        !body.contains("Not this one.") && !body.contains("On the page Notes."),
        "{body}"
    );
    let tip = tip_of(&body);
    let made = post_form(
        &e.w,
        "/handbook/-/attachment-remove/tray.png",
        Some(&e.author),
        &[("summary", ""), ("tip", &tip)],
    )
    .await;
    assert_eq!(made.status, StatusCode::SEE_OTHER, "{}", made.body());
    let page = get_as(&e.w, made.header("location").unwrap(), Some(&e.author)).await;
    let body = page.body();
    assert!(
        body.contains("On the page Tray.")
            && body.contains("Reason: The tray is disputed.")
            && !body.contains("On the page Notes."),
        "{body}"
    );
}

/// S-2: **a file that the link graph cannot list all the pages of** (`MAX_BACKLINKS` or more) says so on the removal's form and on the
/// proposal's page, in each language, before anyone tries to accept it: *its removal cannot be accepted*. A file on fewer pages says
/// nothing of the kind. (What the acceptance does is `inklkunn-core`'s `acceptance::tests::protections`, and the API's own test.)
#[tokio::test]
async fn the_removal_form_and_the_proposal_say_that_a_file_on_too_many_pages_cannot_be_removed() {
    use inklkunn_core::read::MAX_BACKLINKS;
    let sentence = format!(
        "This file is shown or linked on {MAX_BACKLINKS} or more pages. That is too many to check their protections, so its removal cannot be accepted."
    );
    let japanese = format!(
        "このファイルは {MAX_BACKLINKS} 件以上のページで表示またはリンクされています。それらのページの保護を確認しきれないため、このファイルの削除は受け入れられません。"
    );
    let pages_of = |count: usize| -> Vec<(String, String)> {
        (0..count)
            .map(|n| {
                (
                    format!("pages/Tray {n:04}.md"),
                    format!("---\ntitle: Tray {n:04}\n---\n\nSee ![[tray.png]].\n"),
                )
            })
            .collect()
    };
    for (count, said) in [(MAX_BACKLINKS - 1, false), (MAX_BACKLINKS, true)] {
        let e = with_attachment().await;
        let pages = pages_of(count);
        let files: Vec<(&str, &str)> = pages
            .iter()
            .map(|(p, t)| (p.as_str(), t.as_str()))
            .collect();
        e.w.fake.set_files(&files);
        let form = get_as(
            &e.w,
            "/handbook/-/attachment-remove/tray.png",
            Some(&e.author),
        )
        .await;
        assert_eq!(form.status, StatusCode::OK, "{}", form.body());
        let body = form.body();
        assert_eq!(body.contains(&sentence), said, "{count}: {body}");
        assert!(
            body.contains("Pages that currently show or link to this file:"),
            "{body}"
        );
        // The proposal is made all the same (a page may stop showing the file before it is accepted); its page says it.
        let made = post_form(
            &e.w,
            "/handbook/-/attachment-remove/tray.png",
            Some(&e.author),
            &[("summary", ""), ("tip", &tip_of(&body))],
        )
        .await;
        assert_eq!(made.status, StatusCode::SEE_OTHER, "{}", made.body());
        let at = made.header("location").unwrap().to_owned();
        let page = get_as(&e.w, &at, Some(&e.author)).await;
        assert_eq!(page.status, StatusCode::OK, "{}", page.body());
        assert_eq!(page.body().contains(&sentence), said, "{count}");
        let ja = crate::common::request(
            &e.w,
            crate::common::APP,
            "GET",
            &at,
            &[
                ("x-test-account", e.author.as_str()),
                ("cookie", "inklkunn_lang=ja"),
            ],
        )
        .await;
        assert_eq!(ja.body().contains(&japanese), said, "{count}");
    }
}

/// N-6: each of the two actions on the page about a file is offered to whoever the route behind it serves, and to no one else: *propose
/// removal* to whoever may propose, *hide this file* to the `moderate` rung. Asked of nobody signed in, an observer, a contributor and the
/// moderator, on the page of a file and of a file that is hidden; and each offer is checked against the route it leads to.
#[tokio::test]
async fn each_action_on_the_page_about_a_file_is_offered_to_whoever_the_route_behind_it_serves_and_no_one_else()
 {
    const REMOVE: &str = "/handbook/-/attachment-remove/tray.png";
    const HIDE: &str = "/handbook/-/attachment-hide/tray.png";
    let e = with_attachment().await;
    // Who is offered what, and what the route behind it then does.
    let cast: [(Option<&inklkunn_store::AccountId>, &str, bool, bool); 4] = [
        (None, "nobody signed in", false, false),
        (Some(&e.reader), "an observer", false, false),
        (Some(&e.author), "a contributor", true, false),
        (Some(&e.maintainer), "the moderator", true, true),
    ];
    for hidden in [false, true] {
        if hidden {
            let done = hide_file(&e).await;
            assert_eq!(done.status, StatusCode::OK, "{}", done.body());
        }
        for (who, name, propose, moderate) in cast {
            let page = get_as(&e.w, PAGE, who).await;
            assert_eq!(page.status, StatusCode::OK, "{name}: {}", page.body());
            let body = page.body();
            let offers_remove = body.contains(&format!("href=\"{REMOVE}\""));
            let offers_hide = body.contains(&format!("href=\"{HIDE}\""));
            assert_eq!(
                offers_remove, propose,
                "{name}, hidden {hidden}: propose removal is offered to whoever may propose: {body}"
            );
            // A hidden file is not hidden again: its way back is the log, for the rung that restores.
            assert_eq!(
                offers_hide,
                moderate && !hidden,
                "{name}, hidden {hidden}: hide this file is offered to the moderate rung: {body}"
            );
            assert_eq!(
                body.contains("href=\"/handbook/-/moderation\""),
                moderate && hidden,
                "{name}, hidden {hidden}: the way back from a hide: {body}"
            );
            // Never offered what the route would refuse, never withheld what it would serve.
            let removal = get_as(&e.w, REMOVE, who).await;
            assert_eq!(
                removal.status == StatusCode::OK,
                propose,
                "{name}: the removal form agrees with the offer: {} {}",
                removal.status,
                removal.body()
            );
            if !hidden {
                let form = get_as(&e.w, HIDE, who).await;
                assert_eq!(
                    form.status == StatusCode::OK,
                    moderate,
                    "{name}: the hide form agrees with the offer: {} {}",
                    form.status,
                    form.body()
                );
            }
        }
    }
}
