//! Whether a page has an imported change (maintenance N-1; M67; S-1): from the writes index and the held log window, never a `show`
//! of the view's own, and **never an index build in a page view**: a view of a page whose wiki's log holds an import asks the background
//! build, once, and leaves the notice out until the background has built. An imported page, a page made after the import, an imported
//! page edited later and one renamed, the index not built yet (asked, not built), the asks at start-up and after a seal, and the cost
//! of a view in calls of prikk. The repository is the read tests' double with its changes derived; the imports are messages as the
//! import writes them; the background build is a step of the core, taken here by the test.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::{Arc, Mutex, PoisonError};

use inklkunn_prikk::Operation;
use inklkunn_prikk::storage::PathRef;
use inklkunn_store::DerivedStore;

use super::super::writes::tests::{Rig, op, rig, rig_with, service_of, shows};
use super::*;
use crate::message::{
    ChecksState, ImportNotice, ImportSource, LicenseWord, Message, SourceAuthorKind,
    SourceRevision, Summary, SystemLabel,
};
use crate::read::{BackgroundStep, WritesBackground};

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

/// A background build that only remembers what it was asked for (the test takes the steps itself).
#[derive(Default)]
struct Asked(Mutex<Vec<AskedFor>>);

impl WritesBackground for Asked {
    fn ask(&self, _: &WikiRecord, why: AskedFor) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(why);
    }
}

impl Asked {
    /// What was asked for since the last call.
    fn taken(&self) -> Vec<AskedFor> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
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
    /// What the background does: steps until it is idle (the index reaches the tip), and says how many steps it took.
    fn build(&self) -> usize {
        for step in 0..100 {
            match self.service.background_step(&self.w.wiki) {
                BackgroundStep::Idle => return step,
                BackgroundStep::Progress => {}
                BackgroundStep::Failed(e) => panic!("a step failed: {e}"),
            }
        }
        panic!("the background did not end");
    }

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
    r.build();
    assert_eq!(r.import_of(HOME), imports());
    // The page the import did not write has none.
    assert_eq!(r.import_of(OTHER), PageImport::NotImported);
}

#[test]
fn a_page_made_after_the_import_has_none() {
    let r = rig_of(|s| s);
    r.write(OTHER, "imported", &imported());
    r.write("pages/Later.md", "made after", "A page");
    r.build();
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
    r.build();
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
    r.build();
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
    r.build();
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
    r.build();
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
fn a_view_of_an_imported_page_with_no_index_yet_omits_the_notice_asks_the_background_once_and_makes_no_show()
 {
    let asked = Arc::new(Asked::default());
    let r = rig_of(|s| s.with_writes_background(asked.clone()));
    r.write(HOME, "imported", &imported());
    r.write(HOME, "edit", "An edit");
    asked.taken();
    let (first, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(first, PageImport::Unsettled, "no index yet: no notice");
    assert_eq!(
        asked.taken(),
        vec![AskedFor::Reader],
        "one ask of the background build"
    );
    assert_eq!(calls.change, 0, "no `show` in the request: {calls:?}");
    assert_eq!(calls.history, 2, "the tip, and the window: {calls:?}");
    assert_eq!(
        r.w.store
            .writes_state(&r.w.wiki.id, &r.w.wiki.default_view)
            .unwrap(),
        None,
        "the request built no block of the index"
    );
    // The next view asks again (the build is the background's, which hears an ask once a pause) and still builds nothing.
    let (second, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(second, PageImport::Unsettled);
    assert_eq!(asked.taken(), vec![AskedFor::Reader]);
    assert_eq!(calls.total(), 0, "the window is held: {calls:?}");
}

#[test]
fn the_same_page_once_the_background_has_built_has_the_notice_and_a_view_then_asks_prikk_for_nothing()
 {
    let asked = Arc::new(Asked::default());
    let r = rig_of(|s| s.with_writes_background(asked.clone()));
    r.write(HOME, "imported", &imported());
    r.write(HOME, "edit", "An edit");
    assert_eq!(r.import_of(HOME), PageImport::Unsettled);
    asked.taken();
    // The background builds: one `show` for each block that the index did not hold (the block of the creation too).
    let (steps, calls) = r.w.counted(|| r.build());
    assert_eq!(steps, 1, "three blocks are one step");
    assert_eq!(calls.change, 3, "the three blocks of the log: {calls:?}");
    let (answer, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(answer, imports());
    assert_eq!(calls.total(), 0, "no call of prikk's: {calls:?}");
    assert_eq!(asked.taken(), vec![], "nothing is asked once it answers");
    // A new block: the view omits the notice and asks (it never builds the one `show`), and the background builds it.
    r.write(OTHER, "edit", "An edit");
    let (answer, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(answer, PageImport::Unsettled);
    assert_eq!(calls.change, 0, "{calls:?}");
    assert_eq!(calls.history, 2, "the tip, and the window: {calls:?}");
    assert_eq!(asked.taken(), vec![AskedFor::Reader]);
    let (_, calls) = r.w.counted(|| r.build());
    assert_eq!(
        calls.change, 1,
        "the new block costs the background one `show`: {calls:?}"
    );
    let (answer, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(answer, imports());
    assert_eq!(calls.total(), 0, "{calls:?}");
}

#[test]
fn an_index_that_does_not_reach_the_tip_omits_the_notice_while_it_is_asked_for_and_never_for_good()
{
    let asked = Arc::new(Asked::default());
    let r = rig_of(|s| s.with_writes_background(asked.clone()));
    r.write(HOME, "imported", &imported());
    // More blocks than one background step builds (sixteen that cost a `show`).
    for i in 0..40 {
        r.write(OTHER, &format!("edit {i}"), "An edit");
    }
    let mut answers = Vec::new();
    for _ in 0..12 {
        let answer = r.import_of(HOME);
        answers.push(answer.clone());
        if answer == imports() {
            break;
        }
        // The background takes one step between two views.
        assert!(matches!(
            r.service.background_step(&r.w.wiki),
            BackgroundStep::Progress
        ));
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
    assert!(answers.len() > 2, "it took more than one step: {answers:?}");
    assert_eq!(
        answers.last(),
        Some(&imports()),
        "the background settles the index, and the notice is there: {answers:?}"
    );
    assert_eq!(
        asked.taken().len(),
        answers.len() - 1,
        "each view that found the index short asked once, and the one that answered asked nothing"
    );
}

#[test]
fn a_service_with_no_background_build_asks_nothing_builds_nothing_and_omits_the_notice() {
    let r = rig_of(|s| s);
    r.write(HOME, "imported", &imported());
    let (answer, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(answer, PageImport::Unsettled);
    assert_eq!(calls.change, 0, "{calls:?}");
}

#[test]
fn a_start_asks_for_every_wiki_whatever_it_holds_and_reads_nothing() {
    // A wiki that records an import.
    let asked = Arc::new(Asked::default());
    let r = rig_of(|s| s.with_writes_background(asked.clone()));
    r.write(HOME, "imported", &imported());
    let (resumed, calls) =
        r.w.counted(|| r.service.resume_writes_for_imports(&r.w.wiki));
    assert!(resumed);
    assert_eq!(asked.taken(), vec![AskedFor::Import]);
    assert_eq!(calls.total(), 0, "{calls:?}");
    // A wiki that records none, and has no hide in force: asked for all the same (the background step decides), and nothing is read.
    let quiet = Arc::new(Asked::default());
    let none = rig_of(|s| s.with_writes_background(quiet.clone()));
    none.write(HOME, "edit", "An edit");
    let (resumed, calls) = none
        .w
        .counted(|| none.service.resume_writes_for_imports(&none.w.wiki));
    assert!(resumed);
    assert_eq!(quiet.taken(), vec![AskedFor::Import]);
    assert_eq!(calls.total(), 0, "{calls:?}");
    // A wiki in which a hide is in force: asked as an import, and by `resume_writes_background` as a hide (one task for the worker).
    let hidden = Arc::new(Asked::default());
    let hide = rig_of(|s| s.with_writes_background(hidden.clone()));
    hide.hide(1);
    assert!(hide.service.resume_writes_for_imports(&hide.w.wiki));
    assert!(hide.service.resume_writes_background(&hide.w.wiki).unwrap());
    assert_eq!(hidden.taken(), vec![AskedFor::Import, AskedFor::Hide]);
    // A server that has just started holds no window: it is asked for, and the first view of a page asks as well.
    let restarted = Arc::new(Asked::default());
    let again = service_of(&r.w).with_writes_background(restarted.clone());
    assert!(again.resume_writes_for_imports(&r.w.wiki));
    assert_eq!(restarted.taken(), vec![AskedFor::Import]);
    assert_eq!(
        again.page_import(&r.w.wiki, None, HOME),
        PageImport::Unsettled
    );
    assert_eq!(restarted.taken(), vec![AskedFor::Reader]);
    // A service with no background build asks nothing.
    let without = rig_of(|s| s);
    assert!(!without.service.resume_writes_for_imports(&without.w.wiki));
}

#[test]
fn the_background_step_of_a_wiki_with_no_import_and_no_hide_reads_one_log_and_is_idle_and_with_an_import_it_builds()
 {
    // No import, no hide: the start-up asked, and the step is idle after reading the default view's window once.
    let quiet = Arc::new(Asked::default());
    let none = rig_of(|s| s.with_writes_background(quiet.clone()));
    none.write(HOME, "edit", "An edit");
    assert!(none.service.resume_writes_for_imports(&none.w.wiki));
    quiet.taken();
    // The tip is held (a step that reads it costs the same as any read of it): what is left is the window's one `log`.
    none.service.tip(&none.w.wiki, None).unwrap();
    let (step, calls) = none
        .w
        .counted(|| none.service.background_step(&none.w.wiki));
    assert!(matches!(step, BackgroundStep::Idle), "{step:?}");
    assert_eq!(calls.history, 1, "one `log`, the window's: {calls:?}");
    assert_eq!(calls.change, 0, "no `show`: {calls:?}");
    assert_eq!(
        none.w
            .store
            .writes_state(&none.w.wiki.id, &none.w.wiki.default_view)
            .unwrap(),
        None,
        "no index built, no row written"
    );
    assert_eq!(quiet.taken(), vec![], "nothing is left asked");
    // The window is held for the tip: the next step reads nothing, and is idle again.
    let (step, calls) = none
        .w
        .counted(|| none.service.background_step(&none.w.wiki));
    assert!(matches!(step, BackgroundStep::Idle), "{step:?}");
    assert_eq!(calls.history, 0, "{calls:?}");

    // An import: the same one `log`, and the step builds.
    let asked = Arc::new(Asked::default());
    let r = rig_of(|s| s.with_writes_background(asked.clone()));
    r.write(HOME, "imported", &imported());
    assert!(r.service.resume_writes_for_imports(&r.w.wiki));
    r.service.tip(&r.w.wiki, None).unwrap();
    let (step, calls) = r.w.counted(|| r.service.background_step(&r.w.wiki));
    assert!(matches!(step, BackgroundStep::Progress), "{step:?}");
    assert_eq!(calls.history, 1, "one `log`, the window's: {calls:?}");
    assert!(calls.change > 0, "it built: {calls:?}");
    r.build();
    assert_eq!(r.import_of(HOME), imports());
}

#[test]
fn a_seal_asks_for_a_wiki_whose_log_records_an_import_or_in_which_a_hide_is_in_force_and_for_no_other()
 {
    let asked = Arc::new(Asked::default());
    let r = rig_of(|s| s.with_writes_background(asked.clone()));
    r.write(HOME, "imported", &imported());
    // The seal dropped the held windows (`write` forgets the wiki): the ask reads the log once, and builds nothing.
    let (_, calls) = r.w.counted(|| r.service.ask_writes_after_seal(&r.w.wiki));
    assert_eq!(asked.taken(), vec![AskedFor::Import]);
    assert_eq!(calls.change, 0, "no `show`: {calls:?}");
    assert_eq!(calls.history, 2, "the tip, and the window: {calls:?}");
    // The window it read is held: the next page view finds it.
    let (_, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(calls.history, 0, "{calls:?}");
    // The background does what it was asked for, and the first view after it has the notice.
    r.build();
    assert_eq!(r.import_of(HOME), imports());

    // A wiki in which a hide is in force is asked for, whatever its log holds (T-2), and its log is not read for it.
    let hidden = Arc::new(Asked::default());
    let hide = rig_of(|s| s.with_writes_background(hidden.clone()));
    hide.write(HOME, "edit", "An edit");
    hide.hide(1);
    let (_, calls) = hide
        .w
        .counted(|| hide.service.ask_writes_after_seal(&hide.w.wiki));
    assert_eq!(hidden.taken(), vec![AskedFor::Hide]);
    assert_eq!(calls.history, 1, "the tip only, no window: {calls:?}");
    assert_eq!(calls.change, 0, "no `show`: {calls:?}");

    // A wiki that has neither is not asked for.
    let quiet = Arc::new(Asked::default());
    let none = rig_of(|s| s.with_writes_background(quiet.clone()));
    none.write(HOME, "edit", "An edit");
    none.service.ask_writes_after_seal(&none.w.wiki);
    assert_eq!(quiet.taken(), vec![]);
    // And the background, asked or not, builds nothing for it.
    assert!(matches!(
        none.service.background_step(&none.w.wiki),
        BackgroundStep::Idle
    ));
    assert_eq!(
        none.w
            .store
            .writes_state(&none.w.wiki.id, &none.w.wiki.default_view)
            .unwrap(),
        None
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
    r.build();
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
    // The background builds the index to the tip (the view's own read of the log is the only call a view makes).
    let (_, calls) = r.w.counted(|| r.build());
    assert_eq!(calls.change, 232, "the index built to the tip: {calls:?}");
    let (answer, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(answer, imports());
    assert_eq!(calls.change, 0, "{calls:?}");
    let (answer, calls) = r.w.counted(|| r.import_of(HOME));
    assert_eq!(answer, imports());
    assert_eq!(calls.total(), 0, "held: {calls:?}");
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
    assert_eq!(named, PageImport::Unsettled, "asked, not built");
    r.build();
    let named = r
        .service
        .page_import(&r.w.wiki, Some(r.w.wiki.default_view.as_str()), HOME);
    assert_eq!(named, imports());
    assert_eq!(r.import_of(HOME), imports());
}
