//! Whether a page has an imported change (maintenance N-1; M67): from the writes index and the held log window, never a `show` of
//! the view's own. An imported page, a page made after the import, an imported page edited later and one renamed, the index not
//! built yet, and the cost of a view in calls of prikk. The repository is the read tests' double with its changes derived; the
//! imports are messages as the import writes them.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::Duration;

use inklkunn_prikk::Operation;
use inklkunn_prikk::storage::PathRef;

use super::super::writes::tests::{Rig, op, rig, rig_with, shows, ticking};
use super::*;
use crate::message::{
    ChecksState, ImportNotice, ImportSource, LicenseWord, Message, SourceAuthorKind,
    SourceRevision, Summary, SystemLabel,
};

const HOME: &str = "pages/Home.md";
const OTHER: &str = "pages/Other.md";
const MOVED: &str = "pages/Moved.md";

fn text(title: &str, body: &str) -> String {
    format!("---\ntitle: {title}\n---\n\n{body}\n")
}

fn notice() -> ImportNotice {
    ImportNotice::new(
        1_764_000_000,
        ChecksState::Verified,
        LicenseWord::DeclaredByAdmin,
    )
    .unwrap()
    .with_source_name("Garden Notes")
    .with_source_address("https://garden.example.org/wiki")
}

/// The message of one replayed revision, as the import writes it.
fn imported() -> String {
    Message::import_of_bundle(
        Summary::new("Import a revision of Home").unwrap(),
        SystemLabel::inklkunn(),
        ImportSource::new("bundle sha256:00").unwrap(),
        notice(),
        Some(
            SourceRevision::new("r-1", 1_234_567_890)
                .unwrap()
                .with_author(SourceAuthorKind::Person, "Ada Lovelace"),
        ),
    )
    .to_text()
}

fn files() -> Vec<(&'static str, String)> {
    vec![
        (HOME, text("Home", "Home.")),
        (OTHER, text("Other", "Other.")),
    ]
}

fn rig_of(adjust: impl FnOnce(ReadService) -> ReadService) -> Rig {
    let files = files();
    let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (*p, t.as_str())).collect();
    rig_with(&files, adjust)
}

fn imports() -> PageImport {
    PageImport::Imported(Box::new(notice()))
}

impl Rig {
    /// The page's answer at the default view's tip.
    fn import_of(&self, path: &str) -> PageImport {
        self.service.page_import(&self.w.wiki, None, path)
    }

    /// A block that writes `path`, with this message (the tip moves, and the block's operations are derived).
    fn write(&self, path: &str, body: &str, message: &str) -> u64 {
        let title = path.trim_start_matches("pages/").trim_end_matches(".md");
        self.w.fake().set(path, &text(title, body));
        let version = self.w.fake().version();
        self.w.fake().say(version, message);
        // What a write path does after it seals: the next read asks prikk for the tip and for the log.
        self.service.forget_wiki(&self.w.wiki);
        version
    }
}

#[test]
fn an_imported_page_has_the_notice_of_its_import() {
    let r = rig_of(|s| s);
    r.write(HOME, "imported", &imported());
    assert_eq!(r.import_of(HOME), imports());
    // The page the import did not write has none.
    assert_eq!(r.import_of(OTHER), PageImport::NotImported);
}

#[test]
fn a_page_made_after_the_import_has_none() {
    let r = rig_of(|s| s);
    r.write(OTHER, "imported", &imported());
    r.write("pages/Later.md", "made after", "A page");
    assert_eq!(r.import_of("pages/Later.md"), PageImport::NotImported);
    assert_eq!(
        r.import_of(HOME),
        PageImport::NotImported,
        "a page the import did not write, written before it"
    );
    assert_eq!(r.import_of(OTHER), imports());
}

#[test]
fn an_imported_page_edited_later_still_has_the_notice() {
    let r = rig_of(|s| s);
    r.write(HOME, "imported", &imported());
    r.write(HOME, "edited", "An edit");
    r.write(HOME, "edited again", "Another edit");
    assert_eq!(r.import_of(HOME), imports());
    // The newest imported writer's notice is the one given.
    let other = ImportNotice::new(
        1_764_100_000,
        ChecksState::None,
        LicenseWord::DeclaredByAdmin,
    )
    .unwrap();
    let again = Message::import_of_bundle(
        Summary::new("Import a revision of Home").unwrap(),
        SystemLabel::inklkunn(),
        ImportSource::new("bundle sha256:01").unwrap(),
        other.clone(),
        None,
    )
    .to_text();
    r.write(HOME, "imported again", &again);
    r.write(HOME, "and edited", "An edit");
    assert_eq!(r.import_of(HOME), PageImport::Imported(Box::new(other)));
}

#[test]
fn an_imported_page_that_was_renamed_has_the_notice_under_its_new_title() {
    let r = rig_of(|s| s);
    r.write(HOME, "imported", &imported());
    // A pure rename: the file moves, none of its bytes is touched.
    r.w.fake()
        .change_files(&[(MOVED.to_owned(), text("Home", "imported"))], &[HOME]);
    let version = r.w.fake().version();
    r.w.fake().say(version, "Move Home");
    r.w.fake()
        .show(version, shows(vec![op("rename-path", &[HOME, MOVED])]));
    assert_eq!(r.import_of(MOVED), imports());
    // A page that was moved onto a title the import never touched has none.
    r.service.forget_wiki(&r.w.wiki);
    r.w.fake().change_files(
        &[("pages/Elsewhere.md".to_owned(), text("Other", "Other."))],
        &[OTHER],
    );
    let version = r.w.fake().version();
    r.w.fake().say(version, "Move Other");
    r.w.fake().show(
        version,
        shows(vec![op("rename-path", &[OTHER, "pages/Elsewhere.md"])]),
    );
    assert_eq!(r.import_of("pages/Elsewhere.md"), PageImport::NotImported);
}

#[test]
fn a_log_without_an_import_says_none_and_makes_no_call_of_prikk_for_the_page() {
    let r = rig_of(|s| s);
    r.write(HOME, "edit", "An edit");
    let (first, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(first, PageImport::NotImported);
    assert_eq!(calls.change, 0, "no `show`: {calls:?}");
    // The tip's own one-block read of the log, and the window of the tip: once each.
    assert_eq!(calls.history, 2, "{calls:?}");
    let (second, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(second, PageImport::NotImported);
    assert_eq!(calls.total(), 0, "the window is held per tip: {calls:?}");
}

#[test]
fn a_view_of_an_imported_page_asks_prikk_for_nothing_once_the_index_and_the_window_are_held() {
    let r = rig_of(|s| s);
    r.write(HOME, "imported", &imported());
    r.write(HOME, "edit", "An edit");
    // The first view builds the index to the tip: one `show` for each block that the index did not hold (the block of the creation
    // too), and reads the log once.
    let (first, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(first, imports());
    assert_eq!(calls.change, 3, "the three blocks of the log: {calls:?}");
    assert_eq!(calls.history, 2, "the tip, and the window: {calls:?}");
    // The second finds both held.
    let (second, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(second, imports());
    assert_eq!(calls.total(), 0, "no call of prikk's: {calls:?}");
    // A new block costs the index one `show` and the window one `log`, once.
    r.write(OTHER, "edit", "An edit");
    let (third, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(third, imports());
    assert_eq!(calls.change, 1, "{calls:?}");
    assert_eq!(calls.history, 2, "the tip, and the window: {calls:?}");
    let (_, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(calls.total(), 0, "{calls:?}");
}

#[test]
fn an_index_that_does_not_reach_the_tip_omits_the_notice_while_it_settles_and_never_for_good() {
    // Each look at the clock is 100 ms and a request has 1 ms: it builds one block that costs a `show`, and then stops.
    let r = rig_of(|s| {
        s.with_writes_budget(
            Duration::from_millis(1),
            ticking(Duration::from_millis(100)),
        )
    });
    r.write(HOME, "imported", &imported());
    for i in 0..5 {
        r.write(OTHER, &format!("edit {i}"), "An edit");
    }
    let mut answers = Vec::new();
    for _ in 0..12 {
        let answer = r.import_of(HOME);
        answers.push(answer.clone());
        if answer == imports() {
            break;
        }
    }
    assert_eq!(
        answers.first(),
        Some(&PageImport::Unsettled),
        "the index is not built to the tip yet: nothing is claimed: {answers:?}"
    );
    assert!(
        answers
            .iter()
            .all(|a| matches!(a, PageImport::Unsettled | PageImport::Imported(_))),
        "never a wrong absence while it settles: {answers:?}"
    );
    assert_eq!(
        answers.last(),
        Some(&imports()),
        "the index settles, and the notice is there: {answers:?}"
    );
}

#[test]
fn an_import_that_may_have_written_the_page_and_cannot_be_told_to_has_not_is_not_called_absent() {
    let r = rig_of(|s| s);
    // The import's block has an operation whose path prikk could not resolve: it may have written any path.
    let version = r.write(OTHER, "imported", &imported());
    r.w.fake().show(
        version,
        shows(vec![Operation {
            kind: "edit-text".to_owned(),
            paths: vec![PathRef {
                path: None,
                unresolved_node_id: Some("n-1".to_owned()),
            }],
        }]),
    );
    assert_eq!(
        r.import_of(HOME),
        PageImport::Unsettled,
        "neither an import nor none is claimed"
    );
}

#[test]
fn an_import_older_than_the_first_window_is_found_by_widening_the_log_once() {
    let r = rig_of(|s| s);
    r.write(HOME, "imported", &imported());
    for i in 0..230 {
        r.write(OTHER, &format!("edit {i}"), "An edit");
    }
    let (answer, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(answer, imports());
    assert_eq!(
        calls.history, 3,
        "the tip's own read, the 200 newest blocks, then the log once more: {calls:?}"
    );
    assert_eq!(calls.change, 232, "the index built to the tip: {calls:?}");
    let (answer, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(answer, imports());
    assert_eq!(calls.history, 0, "held: {calls:?}");
}

#[test]
fn a_long_log_without_an_import_is_read_to_its_bound_once_for_a_tip_and_then_not_at_all() {
    let r = rig_of(|s| s);
    for i in 0..230 {
        r.write(OTHER, &format!("edit {i}"), "An edit");
    }
    let (answer, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(answer, PageImport::NotImported);
    assert_eq!(
        calls.history, 3,
        "the tip's own read, the 200 newest blocks, then the log once more: {calls:?}"
    );
    assert_eq!(calls.change, 0, "no `show`: {calls:?}");
    let (_, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(calls.total(), 0, "{calls:?}");
}

#[test]
fn the_default_service_has_the_same_answers_for_a_view_it_is_not_asked_about_by_name() {
    // A view named in full is the same view as the default one asked for with `None`.
    let r = rig(&[(HOME, &text("Home", "Home."))]);
    r.write(HOME, "imported", &imported());
    let named = r
        .service
        .page_import(&r.w.wiki, Some(r.w.wiki.default_view.as_str()), HOME);
    assert_eq!(named, imports());
    assert_eq!(r.import_of(HOME), imports());
}
