//! An attachment at the tip and what an embed of one is decided to be (RFC 011 D-1 – D-3; handoff A-T1, A-T2). The repository is the read
//! tests' double; the moderation records are the memory store's, written directly (the acts that write them are the moderation
//! service's own tests, and the per-file hide is A-T4's).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use inklkunn_markup::TransclusionRefusal;

use super::super::testing::block_id;
use super::super::writes::tests::{Rig, op, rig_fresh, shows};
use super::super::{Presentation, ReadError};
use super::*;
use crate::read::{EmbedNote, PageOutcome, Sanitizer};

/// The content origin's address of a file, and the page about it: what a surface that serves attachments writes.
struct Att;

impl Presentation for Att {
    fn lang(&self) -> &str {
        "en"
    }
    fn key(&self) -> String {
        "/w|files".to_owned()
    }
    fn page_href(&self, title: &str) -> String {
        format!("/w/{title}")
    }
    fn create_href(&self, title: &str) -> Option<String> {
        Some(format!("/w/-/create?title={title}"))
    }
    fn transclusion_label(&self, title: &str) -> String {
        format!("From {title}")
    }
    fn transclusion_notice(&self, _: &TransclusionRefusal) -> String {
        String::new()
    }
    fn shows_attachments(&self) -> bool {
        true
    }
    fn attachment_src(&self, rel: &str) -> Option<String> {
        Some(format!("https://files.example/w/-/file/{rel}"))
    }
    fn attachment_page(&self, rel: &str) -> Option<String> {
        Some(format!("/w/-/attachment/{rel}"))
    }
    fn embed_note(&self, note: EmbedNote) -> String {
        match note {
            EmbedNote::NotChecked => "NOTE not checked yet",
            EmbedNote::Changed => "NOTE changed since",
            EmbedNote::Removed => "NOTE removed since",
            EmbedNote::Unavailable => "NOTE cannot be shown here",
        }
        .to_owned()
    }
    fn hidden_embed(&self, mark: &crate::tombstone::Mark) -> String {
        format!("TOMBSTONE {:?}", mark.category)
    }
}

/// [`Att`] with addresses that are good only for a while (a signed address): the key says so, and a page that carries one is not kept.
#[derive(Default)]
struct Short(std::sync::atomic::AtomicBool);

impl Presentation for Short {
    fn lang(&self) -> &str {
        Att.lang()
    }
    fn key(&self) -> String {
        "/w|files|short".to_owned()
    }
    fn page_href(&self, title: &str) -> String {
        Att.page_href(title)
    }
    fn create_href(&self, title: &str) -> Option<String> {
        Att.create_href(title)
    }
    fn transclusion_label(&self, title: &str) -> String {
        Att.transclusion_label(title)
    }
    fn transclusion_notice(&self, refusal: &TransclusionRefusal) -> String {
        Att.transclusion_notice(refusal)
    }
    fn shows_attachments(&self) -> bool {
        true
    }
    fn keeps_pages(&self) -> bool {
        !self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
    fn attachment_src(&self, rel: &str) -> Option<String> {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
        Some(format!(
            "https://files.example/w/-/file/{rel}?sig=S&exp=900"
        ))
    }
}

/// The same presentation with no address for a file: an image embed stays the span it was.
struct Plain;

impl Presentation for Plain {
    fn lang(&self) -> &str {
        "en"
    }
    fn key(&self) -> String {
        "/w".to_owned()
    }
    fn page_href(&self, title: &str) -> String {
        format!("/w/{title}")
    }
    fn create_href(&self, _: &str) -> Option<String> {
        None
    }
    fn transclusion_label(&self, title: &str) -> String {
        title.to_owned()
    }
    fn transclusion_notice(&self, _: &TransclusionRefusal) -> String {
        String::new()
    }
}

fn home(body: &str) -> String {
    format!("---\ntitle: Home\n---\n\n{body}\n")
}

const PNG: &str = "\u{89}PNG-not-really";

/// A service that serves images from the content origin, over a repository whose tip is asked for at every request.
fn rig(files: &[(&str, &str)]) -> Rig {
    rig_fresh(files, |service| {
        service.with_content_origin("https://files.example")
    })
}

/// Block 1 holds the page `Home` and the file `attachments/tray.png`, which block 1's change created.
fn rig_with_image() -> Rig {
    let r = rig(&[
        ("pages/Home.md", &home("See ![[tray.png]] here.")),
        ("attachments/tray.png", PNG),
    ]);
    r.w.fake().show(
        1,
        shows(vec![
            op("create-file", &["pages/Home.md"]),
            op("create-file", &["attachments/tray.png"]),
        ]),
    );
    r
}

fn served(r: &Rig, rel: &str) -> Result<AttachmentOutcome, ReadError> {
    r.service.attachment(&r.w.wiki, None, rel, &|_| false)
}

fn html_of(r: &Rig) -> String {
    match r.service.page(&r.w.wiki, None, "Home", &Att).unwrap() {
        PageOutcome::Found(view) => view.html.to_string(),
        other => panic!("{other:?}"),
    }
}

// ------------------------------------------------------------------------------------ the names

#[test]
fn only_a_name_a_file_may_have_is_an_attachment_path() {
    assert_eq!(
        attachment_path("tray.png").as_deref(),
        Some("attachments/tray.png")
    );
    assert_eq!(
        attachment_path("a b/c-d.png").as_deref(),
        Some("attachments/a b/c-d.png")
    );
    for refused in [
        "",
        "/",
        "../pages/Home.md",
        "a/../b.png",
        "a//b.png",
        "./a.png",
        "a/.",
        "tray.png.meta.yaml",
        "caf\u{e9}.png",
        "a\\b.png",
        "a\u{0}b.png",
        "a\nb.png",
    ] {
        assert_eq!(attachment_path(refused), None, "{refused:?}");
    }
    assert_eq!(attachment_path(&"a".repeat(256)), None);
    assert_eq!(attachment_rel("attachments/a/b.png"), Some("a/b.png"));
    assert_eq!(attachment_rel("pages/a.md"), None);
}

// ------------------------------------------------------------------------------------ the bytes

#[test]
fn a_file_is_given_through_the_one_reader_with_validators_that_name_the_tip_and_the_path() {
    let r = rig_with_image();
    let AttachmentOutcome::Found(file) = served(&r, "tray.png").unwrap() else {
        panic!("the file");
    };
    assert_eq!(file.bytes, PNG.as_bytes());
    assert_eq!(file.path, "attachments/tray.png");
    assert!(
        file.validators.etag.starts_with('"')
            && file.validators.etag.contains(file.tip.block_id())
            && file.validators.etag.ends_with('"'),
        "{}",
        file.validators.etag
    );
    // The tag is of the file's path as well: another file at the same tip is another tag.
    r.w.fake().set("attachments/other.png", "x");
    let AttachmentOutcome::Found(other) = served(&r, "other.png").unwrap() else {
        panic!("the other file");
    };
    let AttachmentOutcome::Found(again) = served(&r, "tray.png").unwrap() else {
        panic!("the file again");
    };
    assert_ne!(other.validators.etag, again.validators.etag);
    assert_ne!(again.validators.etag, file.validators.etag, "a new tip");
}

#[test]
fn what_is_not_there_and_what_cannot_be_a_file_are_one_answer() {
    let r = rig_with_image();
    r.w.fake()
        .set("attachments/tray.png.meta.yaml", "license: CC0\n");
    for rel in [
        "nothing.png",
        "tray.png.meta.yaml",
        "../pages/Home.md",
        "",
        "tray.png/",
    ] {
        assert_eq!(
            served(&r, rel).unwrap(),
            AttachmentOutcome::NotThere,
            "{rel:?}"
        );
    }
}

#[test]
fn a_hidden_file_is_never_read_and_an_unhide_serves_it_again() {
    let r = rig_with_image();
    r.w.fake().set("pages/Home.md", &home("Edited."));
    let hide = r.hide(1);
    let before = r.w.counting.calls();
    let AttachmentOutcome::Hidden(mark) = served(&r, "tray.png").unwrap() else {
        panic!("hidden");
    };
    assert_eq!(mark.event, hide);
    assert_eq!(
        r.w.counting.calls().read,
        before.read,
        "no byte of a hidden file is read"
    );
    r.unhide(&hide, 1);
    assert!(matches!(
        served(&r, "tray.png").unwrap(),
        AttachmentOutcome::Found(_)
    ));
}

#[test]
fn a_file_nobody_is_recorded_as_having_written_is_not_checked_yet_while_anything_is_hidden() {
    let r = rig(&[
        ("pages/Home.md", &home("Hi.")),
        ("attachments/tray.png", PNG),
    ]);
    // The first block's operations name only the page: nobody wrote the file as far as the record goes.
    r.w.fake()
        .show(1, shows(vec![op("create-file", &["pages/Home.md"])]));
    r.w.fake().set("pages/Home.md", &home("Edited.")); // 2
    assert!(
        matches!(served(&r, "tray.png").unwrap(), AttachmentOutcome::Found(_)),
        "nothing is hidden: nothing is asked"
    );
    r.hide(2);
    assert!(matches!(
        served(&r, "tray.png"),
        Err(ReadError::NotCheckedYet)
    ));
}

#[test]
fn a_file_over_the_limit_or_already_held_by_the_caller_is_not_read() {
    let small = rig_fresh(
        &[
            ("pages/Home.md", &home("Hi.")),
            ("attachments/tray.png", PNG),
        ],
        |mut service| {
            service.config.file_max_bytes = 4;
            service
        },
    );
    let out = small
        .service
        .attachment(&small.w.wiki, None, "tray.png", &|_| false)
        .unwrap();
    assert_eq!(
        out,
        AttachmentOutcome::TooLarge {
            size: PNG.len() as u64
        }
    );
    assert_eq!(
        small.w.counting.calls().read,
        0,
        "the size was asked, no byte"
    );
    let r = rig_with_image();
    let reads = r.w.counting.calls().read;
    let out = r
        .service
        .attachment(&r.w.wiki, None, "tray.png", &|_| true)
        .unwrap();
    assert!(matches!(out, AttachmentOutcome::NotModified(_)), "{out:?}");
    assert_eq!(
        r.w.counting.calls().read,
        reads,
        "neither answer reads a byte"
    );
    // The validators the caller is asked about are the file's.
    let asked = std::cell::RefCell::new(None);
    r.service
        .attachment(&r.w.wiki, None, "tray.png", &|v| {
            *asked.borrow_mut() = Some(v.clone());
            false
        })
        .unwrap();
    let AttachmentOutcome::Found(file) = served(&r, "tray.png").unwrap() else {
        panic!("the file");
    };
    assert_eq!(asked.into_inner(), Some(file.validators));
}

#[test]
fn a_hidden_file_is_never_answered_not_modified() {
    let r = rig_with_image();
    r.w.fake().set("pages/Home.md", &home("Edited."));
    r.hide(1);
    let out = r
        .service
        .attachment(&r.w.wiki, None, "tray.png", &|_| true)
        .unwrap();
    assert!(matches!(out, AttachmentOutcome::Hidden(_)), "{out:?}");
}

#[test]
fn the_share_of_the_budget_is_held_while_a_read_runs_and_given_back_after() {
    let r = rig_with_image();
    let share = FileShare::new(100);
    let first = share.take(60).expect("room");
    assert!(
        share.take(60).is_none(),
        "the others hold too much of the share"
    );
    let second = share.take(40).expect("the rest");
    assert!(share.take(1).is_none());
    drop(first);
    assert!(share.take(60).is_some(), "given back on drop");
    drop(second);
    // A read larger than the whole share is alone in it, and never more than it.
    let alone = share.take(1_000).expect("alone");
    assert!(share.take(1).is_none());
    drop(alone);
    assert!(share.take(100).is_some());
    drop(r);
}

#[test]
fn a_read_that_finds_the_share_held_is_busy_and_reads_no_byte() {
    // The share is one byte: a read's own ceiling (a floor of 16 MiB in the cost table) is more, so it takes the whole share, and a
    // second read at the same time finds it held.
    let r = rig_fresh(
        &[
            ("pages/Home.md", &home("Hi.")),
            ("attachments/tray.png", PNG),
        ],
        |service| service.with_file_share(1),
    );
    r.w.fake().show(
        1,
        shows(vec![
            op("create-file", &["pages/Home.md"]),
            op("create-file", &["attachments/tray.png"]),
        ]),
    );
    let reads = r.w.counting.calls().read;
    // Another read holds the share.
    let held = r.service.file_share.take(1).expect("the share");
    let busy = served(&r, "tray.png").unwrap();
    assert_eq!(busy, AttachmentOutcome::Busy);
    assert_eq!(r.w.counting.calls().read, reads, "busy reads no byte");
    drop(held);
    assert!(matches!(
        served(&r, "tray.png").unwrap(),
        AttachmentOutcome::Found(_)
    ));
    // And the share is given back when the answer is made: a page of images is a run of reads, not a pile of them.
    for _ in 0..3 {
        assert!(matches!(
            served(&r, "tray.png").unwrap(),
            AttachmentOutcome::Found(_)
        ));
    }
}

// ------------------------------------------------------------------------------------ the embeds, at the tip

#[test]
fn an_image_embed_is_the_image_under_the_link_to_its_page_and_decided_without_a_byte() {
    let r = rig_with_image();
    let reads = r.w.counting.calls().read;
    let html = html_of(&r);
    assert!(
        html.contains(
            r#"<a class="embed-link" href="/w/-/attachment/tray.png"><img class="wikilink-embed" src="https://files.example/w/-/file/tray.png" alt="tray.png"></a>"#
        ),
        "{html}"
    );
    // Only the page's own source was read: the file's bytes never were.
    assert_eq!(
        r.w.counting.calls().read - reads,
        1,
        "the page's own source, and no file"
    );
}

#[test]
fn a_surface_with_no_address_for_a_file_leaves_the_embed_as_it_was() {
    let r = rig_with_image();
    let html = match r.service.page(&r.w.wiki, None, "Home", &Plain).unwrap() {
        PageOutcome::Found(view) => view.html.to_string(),
        other => panic!("{other:?}"),
    };
    assert!(html.contains("wikilink-missing"), "{html}");
    assert!(!html.contains("<img"), "{html}");
}

#[test]
fn a_file_that_is_not_there_stays_the_span_it_is_with_no_invitation_to_create_it() {
    let r = rig(&[("pages/Home.md", &home("See ![[nothing.png]] here."))]);
    let html = html_of(&r);
    assert!(
        html.contains(r#"<span class="wikilink wikilink-missing" data-wiki-target="nothing.png">nothing.png</span>"#),
        "{html}"
    );
    assert!(!html.contains("create"), "{html}");
}

#[test]
fn a_markdown_image_under_attachments_is_decided_like_an_embed() {
    let r = rig(&[
        (
            "pages/Docs/Home.md",
            "---\ntitle: Docs/Home\n---\n\nA ![the tray](../../attachments/tray.png) and ![x](../../attachments/none.png) and ![y](pics/y.png).\n",
        ),
        ("attachments/tray.png", PNG),
    ]);
    let html = match r.service.page(&r.w.wiki, None, "Docs/Home", &Att).unwrap() {
        PageOutcome::Found(view) => view.html.to_string(),
        other => panic!("{other:?}"),
    };
    assert!(
        html.contains(r#"src="https://files.example/w/-/file/tray.png" alt="the tray""#),
        "{html}"
    );
    // A file that is not there is the parser's own image, as an image elsewhere is.
    assert!(
        html.contains(r#"src="../../attachments/none.png""#),
        "{html}"
    );
    assert!(html.contains(r#"src="pics/y.png""#), "{html}");
}

#[test]
fn a_hide_is_a_tombstone_at_the_next_view_and_an_unhide_the_image_again_with_no_stale_page() {
    let r = rig_with_image();
    r.w.fake()
        .set("pages/Other.md", "---\ntitle: Other\n---\n\nx\n");
    assert!(
        html_of(&r).contains("<img"),
        "the image, and the page is kept"
    );
    // A change of nothing but what moderation hides moves no tip.
    let tip = r.service.tip(&r.w.wiki, None).unwrap();
    let hide = r.hide(1);
    assert_eq!(r.service.tip(&r.w.wiki, None).unwrap(), tip);
    let hidden = html_of(&r);
    assert!(!hidden.contains("<img"), "{hidden}");
    assert!(
        hidden.contains(r#"class="embed embed-note embed-note-hidden""#)
            || hidden.contains("embed-note-hidden"),
        "{hidden}"
    );
    assert!(hidden.contains("TOMBSTONE PersonalData"), "{hidden}");
    r.unhide(&hide, 1);
    assert!(html_of(&r).contains("<img"));
    r.hide(1);
    assert!(html_of(&r).contains("embed-note-hidden"));
}

#[test]
fn a_page_that_says_not_checked_yet_is_shown_and_not_kept() {
    let r = rig(&[
        ("pages/Home.md", &home("See ![[tray.png]] here.")),
        ("attachments/tray.png", PNG),
    ]);
    r.w.fake()
        .show(1, shows(vec![op("create-file", &["pages/Home.md"])]));
    r.w.fake()
        .set("pages/Home.md", &home("See ![[tray.png]] here.\n")); // 2
    r.hide(2);
    let html = html_of(&r);
    assert!(html.contains("NOTE not checked yet"), "{html}");
    assert!(!html.contains("<img"), "{html}");
    // Nothing of the note was kept: the same view is rendered again (a page that was kept costs no read), so that once the index knows
    // who wrote the file the next view shows it.
    let reads = r.w.counting.calls().read;
    let _ = html_of(&r);
    assert_eq!(r.w.counting.calls().read - reads, 1, "rendered again");
    // Where the file is known, the page is kept as ever.
    let kept = rig_with_image();
    let _ = html_of(&kept);
    let reads = kept.w.counting.calls().read;
    let _ = html_of(&kept);
    assert_eq!(kept.w.counting.calls().read, reads, "kept");
}

#[test]
fn a_file_removed_at_the_tip_is_an_ordinary_span() {
    let r = rig_with_image();
    assert!(html_of(&r).contains("<img"));
    r.w.fake().change_files(&[], &["attachments/tray.png"]);
    let html = html_of(&r);
    assert!(!html.contains("<img"), "{html}");
    assert!(html.contains("wikilink-missing"), "{html}");
}

// ------------------------------------------------------------------------------------ the embeds, in an older version

fn page_at(r: &Rig, n: u64) -> String {
    match r
        .service
        .page_at(&r.w.wiki, None, &block_id(n), "Home", &Att)
        .unwrap()
    {
        crate::read::AtOutcome::Found { view, .. } => view.html.to_string(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_older_version_shows_a_file_only_when_it_is_the_file_the_version_had() {
    let r = rig_with_image(); // 1: the page and the file
    r.w.fake()
        .set("pages/Home.md", &home("See ![[tray.png]] here, again.")); // 2
    r.w.fake().set("attachments/tray.png", "a new picture"); // 3 rewrites the file
    r.w.fake().set(
        "pages/Home.md",
        &home("See ![[tray.png]] here, a third time."),
    ); // 4
    r.w.fake().change_files(&[], &["attachments/tray.png"]); // 5 removes it
    r.w.fake().set("attachments/tray.png", PNG); // 6 puts it back, as a new file
    let one = page_at(&r, 1);
    assert!(
        one.contains("NOTE changed since") && !one.contains("<img"),
        "the file was written again since: {one}"
    );
    assert!(
        one.contains(r#"href="/w/-/attachment/tray.png""#),
        "and the note leads to the attachment page: {one}"
    );
    let four = page_at(&r, 4);
    assert!(four.contains("NOTE changed since"), "{four}");
    // At the tip, and at the block the file was last written at, the file is shown.
    let six = page_at(&r, 6);
    assert!(six.contains("<img"), "{six}");
}

#[test]
fn an_older_version_whose_file_is_unchanged_since_shows_it_and_the_tip_decides_whether_it_is_hidden()
 {
    let r = rig_with_image();
    r.w.fake()
        .set("pages/Home.md", &home("See ![[tray.png]] here, again.")); // 2 only the page
    r.w.fake().set(
        "pages/Home.md",
        &home("See ![[tray.png]] here, a third time."),
    ); // 3
    let two = page_at(&r, 2);
    assert!(two.contains("<img"), "{two}");
    // The change that wrote the file is hidden, and the version of the page that is another change's still says so of the image.
    let hide = r.hide(1);
    let hidden = page_at(&r, 2);
    assert!(hidden.contains("embed-note-hidden"), "{hidden}");
    r.unhide(&hide, 1);
    assert!(page_at(&r, 2).contains("<img"));
}

#[test]
fn an_older_version_says_a_file_was_removed_since_with_no_link_and_says_nothing_of_one_it_never_had()
 {
    let r = rig_with_image();
    r.w.fake().set(
        "pages/Home.md",
        &home("See ![[tray.png]] and ![[never.png]]."),
    );
    r.w.fake().change_files(&[], &["attachments/tray.png"]); // 3
    let two = page_at(&r, 2);
    assert!(two.contains("NOTE removed since"), "{two}");
    assert!(
        !two.contains("/w/-/attachment/tray.png"),
        "a file that is gone has no page to lead to: {two}"
    );
    assert!(
        two.contains(r#"data-wiki-target="never.png">never.png</span>"#)
            && two.contains("wikilink-missing"),
        "a file the version never had is the ordinary span: {two}"
    );
}

#[test]
fn an_older_version_that_the_index_cannot_decide_for_says_changed_since_and_is_not_held() {
    let r = rig_with_image();
    r.w.fake()
        .set("pages/Home.md", &home("See ![[tray.png]] here, again.")); // 2
    // A block whose effect is not listed may have written anything: the index cannot say the file is the same.
    r.w.fake().show(
        3,
        shows(vec![op("some-new-kind-of-operation", &["somewhere"])]),
    );
    r.w.fake()
        .set("pages/Third.md", "---\ntitle: Third\n---\n\nx\n"); // 3
    let one = page_at(&r, 1);
    assert!(one.contains("NOTE changed since"), "{one}");
    // The same view asked again is rendered again: nothing of the undecided note was kept.
    let calls = r.w.counting.calls();
    let _ = page_at(&r, 1);
    assert_eq!(
        r.w.counting.calls().read - calls.read,
        1,
        "the page is read again"
    );
    // Where the index decides, the version is held and read no more (the second view costs no read of the page).
    let decided = rig_with_image();
    decided
        .w
        .fake()
        .set("pages/Home.md", &home("See ![[tray.png]] here, again."));
    let _ = page_at(&decided, 2);
    let reads = decided.w.counting.calls().read;
    let _ = page_at(&decided, 2);
    assert_eq!(decided.w.counting.calls().read, reads, "held");
}

// ------------------------------------------------------------------------------------ the per-file hide (A-T4)

/// Block 1 wrote the page, two files and a sidecar: what an import's single change is.
fn rig_with_import() -> Rig {
    let r = rig(&[
        (
            "pages/Home.md",
            &home("See ![[tray.png]] and ![[seed.png]] here."),
        ),
        ("attachments/tray.png", PNG),
        ("attachments/tray.png.meta.yaml", "license: CC0\n"),
        ("attachments/seed.png", PNG),
    ]);
    r.w.fake().show(
        1,
        shows(vec![
            op("create-file", &["pages/Home.md"]),
            op("create-file", &["attachments/tray.png"]),
            op("create-file", &["attachments/tray.png.meta.yaml"]),
            op("create-file", &["attachments/seed.png"]),
        ]),
    );
    r
}

#[test]
fn a_per_file_hide_hides_that_file_through_the_one_reader_and_not_the_pages_its_change_wrote() {
    let r = rig_with_import();
    let before = r.w.counting.calls();
    r.hide_path(1, "attachments/tray.png");
    let AttachmentOutcome::Hidden(mark) = served(&r, "tray.png").unwrap() else {
        panic!("the file is hidden");
    };
    assert!(mark.parts.content);
    assert_eq!(
        r.w.counting.calls().read,
        before.read,
        "no byte of a hidden file is read"
    );
    // The change that wrote it wrote a page and another file too: they are still shown.
    assert!(
        matches!(served(&r, "seed.png").unwrap(), AttachmentOutcome::Found(_)),
        "another file of the same change"
    );
    assert!(
        r.shows_text(1, "pages/Home.md"),
        "the page of the same change"
    );
    // And the page says what its image is.
    let html = html_of(&r);
    assert!(html.contains("TOMBSTONE Copyright"), "{html}");
    assert!(html.contains("<img"), "the other image is shown: {html}");
}

#[test]
fn a_per_file_hide_ends_with_its_unhide_and_a_change_wide_hide_still_hides_every_file_of_it() {
    let r = rig_with_import();
    let hide = r.hide_path(1, "attachments/tray.png");
    assert!(matches!(
        served(&r, "tray.png").unwrap(),
        AttachmentOutcome::Hidden(_)
    ));
    r.unhide_path(&hide, 1, "attachments/tray.png");
    assert!(matches!(
        served(&r, "tray.png").unwrap(),
        AttachmentOutcome::Found(_)
    ));
    // A hide of the change as a whole (no reference) covers every path it wrote, files included, as it always did.
    r.hide(1);
    assert!(matches!(
        served(&r, "tray.png").unwrap(),
        AttachmentOutcome::Hidden(_)
    ));
    assert!(matches!(
        served(&r, "seed.png").unwrap(),
        AttachmentOutcome::Hidden(_)
    ));
    assert!(!r.shows_text(1, "pages/Home.md"));
}

#[test]
fn a_page_hide_still_hides_what_its_change_wrote_and_a_file_hide_names_only_its_path() {
    let r = rig_with_import();
    // The page's own hide (a page path as the reference) is the old rule: any page's hide hides the change's content.
    r.hide_path(1, "pages/Home.md");
    assert!(!r.shows_text(1, "pages/Home.md"));
    assert!(matches!(
        served(&r, "seed.png").unwrap(),
        AttachmentOutcome::Hidden(_)
    ));
    // A hide of the sidecar names the sidecar and no file.
    let r = rig_with_import();
    r.hide_path(1, "attachments/tray.png.meta.yaml");
    assert!(matches!(
        served(&r, "tray.png").unwrap(),
        AttachmentOutcome::Found(_)
    ));
    assert!(!r.shows_text(1, "attachments/tray.png.meta.yaml"));
    assert!(r.shows_text(1, "pages/Home.md"));
}

#[test]
fn a_file_hide_does_not_hide_the_content_of_the_change_in_what_a_surface_says_of_the_change() {
    let r = rig_with_import();
    r.hide_path(1, "attachments/tray.png");
    let hidden = r
        .service
        .hidden_block(&r.w.wiki.id, &block_id(1), None)
        .unwrap();
    assert!(
        hidden.content().is_none(),
        "the import's diff and its pages are not blanked by one image's hide: {hidden:?}"
    );
}

fn page_of(r: &Rig, rel: &str) -> Result<AttachmentPage, ReadError> {
    r.service.attachment_page(&r.w.wiki, rel)
}

#[test]
fn the_page_about_a_file_is_decided_by_the_one_reader_and_reads_no_byte_of_the_file() {
    let r = rig_with_import();
    let before = r.w.counting.calls();
    let AttachmentPage::Held(held) = page_of(&r, "tray.png").unwrap() else {
        panic!("held");
    };
    assert_eq!(held.path, "attachments/tray.png");
    assert_eq!(held.size, PNG.len() as u64);
    assert_eq!(held.sidecar, Sidecar::Text("license: CC0\n".to_owned()));
    assert_eq!(held.written_by.as_deref(), Some(block_id(1).as_str()));
    let after = r.w.counting.calls();
    assert_eq!(
        after.read - before.read,
        1,
        "the sidecar's text, and none of the file's bytes"
    );
    // A file with no sidecar, one that is not there, and names no file has.
    let AttachmentPage::Held(plain) = page_of(&r, "seed.png").unwrap() else {
        panic!("held");
    };
    assert_eq!(plain.sidecar, Sidecar::Absent);
    for rel in ["nothing.png", "tray.png.meta.yaml", "../pages/Home.md", ""] {
        assert_eq!(page_of(&r, rel).unwrap(), AttachmentPage::NotThere, "{rel}");
    }
}

#[test]
fn the_page_about_a_hidden_file_is_its_tombstone_and_a_hidden_sidecar_is_not_given() {
    let r = rig_with_import();
    let hide = r.hide_path(1, "attachments/tray.png");
    let before = r.w.counting.calls();
    let AttachmentPage::Hidden(mark) = page_of(&r, "tray.png").unwrap() else {
        panic!("hidden");
    };
    assert_eq!(mark.event, hide);
    assert_eq!(
        r.w.counting.calls().read,
        before.read,
        "nothing of a hidden file, and nothing of its sidecar, is read"
    );
    r.unhide_path(&hide, 1, "attachments/tray.png");
    // The sidecar hidden alone: the file is shown, the sidecar is said to be hidden and none of it is given.
    r.hide_path(1, "attachments/tray.png.meta.yaml");
    let AttachmentPage::Held(held) = page_of(&r, "tray.png").unwrap() else {
        panic!("held");
    };
    assert!(matches!(held.sidecar, Sidecar::Hidden(_)), "{held:?}");
}

#[test]
fn a_file_nobody_is_recorded_as_having_written_has_no_page_yet_and_a_page_without_a_writer_has_no_link()
 {
    let r = rig(&[
        ("pages/Home.md", &home("Hi.")),
        ("attachments/tray.png", PNG),
    ]);
    r.w.fake()
        .show(1, shows(vec![op("create-file", &["pages/Home.md"])]));
    r.w.fake().set("pages/Home.md", &home("Edited.")); // 2
    r.hide(2);
    assert!(matches!(
        page_of(&r, "tray.png"),
        Err(ReadError::NotCheckedYet)
    ));
    // Where nothing is hidden the file is shown and the page has no change to name.
    let plain = rig(&[
        ("pages/Home.md", &home("Hi.")),
        ("attachments/tray.png", PNG),
    ]);
    plain
        .w
        .fake()
        .show(1, shows(vec![op("create-file", &["pages/Home.md"])]));
    let AttachmentPage::Held(held) = page_of(&plain, "tray.png").unwrap() else {
        panic!("held");
    };
    assert_eq!(held.written_by, None);
}

#[test]
fn a_sidecar_written_after_its_files_hide_is_hidden_with_the_file_wherever_it_is_read() {
    let r = rig_with_import();
    r.hide_path(1, "attachments/tray.png");
    // A later change rewrites the sidecar (a licence note with a name in it): its writer is not the hidden change.
    r.w.fake().set(
        "attachments/tray.png.meta.yaml",
        "license: CC0\nattribution: Jo Passport\n",
    );
    r.w.fake().show(
        2,
        shows(vec![op("edit-text", &["attachments/tray.png.meta.yaml"])]),
    );
    let side = "attachments/tray.png.meta.yaml";
    assert!(
        matches!(
            r.service.hidden_text(&r.w.wiki, None, &block_id(2), side),
            Ok(Some(_))
        ),
        "the one reader says the sidecar is hidden while its file is"
    );
    assert!(matches!(
        r.service.text_at(&r.w.wiki, None, &block_id(2), side),
        Ok(crate::read::BlockText::Hidden(_))
    ));
    // The file's own page is its tombstone, so nothing of the sidecar is given there either.
    assert!(matches!(
        page_of(&r, "tray.png").unwrap(),
        AttachmentPage::Hidden(_)
    ));
    // Restored with the file: the sidecar is shown again.
    let hide = r.hide_path(1, "attachments/seed.png");
    r.unhide_path(&hide, 1, "attachments/seed.png");
    assert!(
        r.service
            .hidden_text(
                &r.w.wiki,
                None,
                &block_id(2),
                "attachments/seed.png.meta.yaml"
            )
            .unwrap()
            .is_none(),
        "a file's sidecar that is not there is no hidden thing"
    );
}

/// L-5: the records of one change are read once and each path is judged in memory, with the same answer as the one-path question.
#[test]
fn the_records_of_a_change_read_once_answer_for_every_path_as_the_one_path_question_does() {
    let r = rig_with_import();
    r.hide_path(1, "attachments/tray.png");
    let tombstones =
        crate::tombstone::Tombstones::new(r.w.store.clone(), r.w.store.clone(), r.w.store.clone());
    let wiki = &r.w.wiki.id;
    let records = tombstones.change_records(wiki, &block_id(1), None).unwrap();
    for (path, hidden) in [
        ("attachments/tray.png", true),
        ("attachments/seed.png", false),
        ("pages/Home.md", false),
        ("attachments/tray.png.meta.yaml", false),
    ] {
        assert_eq!(records.content_hidden(path).is_some(), hidden, "{path}");
        assert_eq!(
            tombstones
                .content_hidden_at(wiki, &block_id(1), None, path)
                .unwrap()
                .is_some(),
            hidden,
            "{path}"
        );
    }
}

/// L-6: the listings of tips held are kept **per wiki** (the newest of each, and the one before), so that one busy wiki does not push the
/// others' out and make each of their reads ask the repository again.
#[test]
fn the_listings_held_are_kept_for_each_wiki_and_not_for_the_server_as_a_whole() {
    let listings = Listings::default();
    let wikis: Vec<WikiId> = (0..10).map(|_| WikiId::new()).collect();
    let listing = || Arc::new(Listing::new());
    for wiki in &wikis {
        listings.keep((wiki.clone(), "tip-1".to_owned()), listing());
    }
    for wiki in &wikis {
        assert!(
            listings.get(&(wiki.clone(), "tip-1".to_owned())).is_some(),
            "every wiki's listing is still held after the others' were made"
        );
    }
    // One wiki's tips move on: it keeps its newest two, and the others are not touched.
    let busy = wikis.first().unwrap();
    for n in 2..=5 {
        listings.keep((busy.clone(), format!("tip-{n}")), listing());
    }
    assert!(listings.get(&(busy.clone(), "tip-1".to_owned())).is_none());
    assert!(listings.get(&(busy.clone(), "tip-3".to_owned())).is_none());
    assert!(listings.get(&(busy.clone(), "tip-4".to_owned())).is_some());
    assert!(listings.get(&(busy.clone(), "tip-5".to_owned())).is_some());
    for other in wikis.iter().skip(1) {
        assert!(listings.get(&(other.clone(), "tip-1".to_owned())).is_some());
    }
}

#[test]
fn the_files_a_removal_takes_are_the_file_and_its_sidecar_against_the_tip() {
    let r = rig_with_import();
    let files = r
        .service
        .attachment_files(&r.w.wiki, "tray.png")
        .unwrap()
        .expect("held");
    assert_eq!(
        files.paths,
        ["attachments/tray.png", "attachments/tray.png.meta.yaml"]
    );
    let tip = r.service.tip(&r.w.wiki, None).unwrap();
    assert_eq!(files.block_id, tip.block_id());
    assert_eq!(files.state_id, tip.state_id());
    let seed = r
        .service
        .attachment_files(&r.w.wiki, "seed.png")
        .unwrap()
        .expect("held");
    assert_eq!(seed.paths, ["attachments/seed.png"]);
    // A hidden file can be proposed for removal too.
    r.hide_path(1, "attachments/seed.png");
    assert!(
        r.service
            .attachment_files(&r.w.wiki, "seed.png")
            .unwrap()
            .is_some()
    );
    for rel in ["nothing.png", "tray.png.meta.yaml", ""] {
        assert!(
            r.service
                .attachment_files(&r.w.wiki, rel)
                .unwrap()
                .is_none(),
            "{rel}"
        );
    }
}

#[test]
fn a_link_to_a_file_that_is_no_image_leads_to_its_page_and_never_to_its_bytes() {
    let r = rig(&[
        (
            "pages/Home.md",
            &home(
                "A [[plan.pdf]], [the notes](../attachments/sub/notes.txt), [[gone.pdf]] and [a page](Other).",
            ),
        ),
        ("pages/Other.md", "---\ntitle: Other\n---\n\nx\n"),
        ("attachments/plan.pdf", "%PDF"),
        ("attachments/sub/notes.txt", "notes"),
    ]);
    r.w.fake().show(
        1,
        shows(vec![
            op("create-file", &["pages/Home.md"]),
            op("create-file", &["pages/Other.md"]),
            op("create-file", &["attachments/plan.pdf"]),
            op("create-file", &["attachments/sub/notes.txt"]),
        ]),
    );
    let html = html_of(&r);
    assert!(
        html.contains(r#"href="/w/-/attachment/plan.pdf""#),
        "{html}"
    );
    assert!(
        html.contains(r#"href="/w/-/attachment/sub/notes.txt""#),
        "{html}"
    );
    assert!(!html.contains("/-/file/"), "never the bytes: {html}");
    // A name no file has is the missing page it was, and a page is a page.
    assert!(html.contains("/w/-/create?title=gone.pdf"), "{html}");
    assert!(html.contains(r#"href="Other""#), "{html}");
    // A hidden file is still a page to lead to: it says what it is.
    r.hide_path(1, "attachments/plan.pdf");
    let hidden = html_of(&r);
    assert!(
        hidden.contains(r#"href="/w/-/attachment/plan.pdf""#),
        "{hidden}"
    );
    // A surface that gives no address for a file leaves the link as it was.
    let plain = rig(&[
        ("pages/Home.md", &home("A [[plan.pdf]].")),
        ("attachments/plan.pdf", "%PDF"),
    ]);
    match plain
        .service
        .page(&plain.w.wiki, None, "Home", &Plain)
        .unwrap()
    {
        PageOutcome::Found(view) => {
            assert!(!view.html.as_str().contains("attachment"), "{}", view.html)
        }
        other => panic!("{other:?}"),
    }
}

// ------------------------------------------------------------------------------------ the sanitizer

#[test]
fn an_image_keeps_an_address_on_the_content_origin_and_no_other_absolute_one() {
    let sanitizer = Sanitizer::profile_with_images_from("https://files.example");
    let kept = |src: &str| {
        sanitizer
            .clean(&format!(r#"<img src="{src}" alt="a">"#))
            .as_str()
            .contains("src=")
    };
    assert!(kept("https://files.example/w/-/file/a.png"));
    assert!(kept("https://files.example/w/-/file/a.png?sig=x&exp=1"));
    assert!(kept("pics/a.png"), "a relative one, as ever");
    for refused in [
        "https://files.example.evil/a.png",
        "https://files.example@evil.example/a.png",
        "https://files.example:8443/a.png",
        "http://files.example/a.png",
        "https://other.example/a.png",
        "https://files.example",
        "//files.example/a.png",
        "javascript:alert(1)",
        "data:image/png;base64,AAAA",
        "https://files.example/a b.png",
    ] {
        assert!(!kept(refused), "{refused}");
    }
    // Without the origin nothing absolute is kept, as before attachments were served.
    let plain = Sanitizer::profile();
    assert!(
        !plain
            .clean(r#"<img src="https://files.example/a.png" alt="a">"#)
            .as_str()
            .contains("src=")
    );
}

// ------------------------------------------------------------------------------------ a presentation whose addresses are good for a while (RFC 011 D-4)

#[test]
fn a_page_written_with_addresses_that_expire_is_shown_and_never_kept_beside_one_that_is() {
    let r = rig_with_image();
    let short = |r: &Rig| match r
        .service
        .page(&r.w.wiki, None, "Home", &Short::default())
        .unwrap()
    {
        PageOutcome::Found(view) => view,
        other => panic!("{other:?}"),
    };
    let first = short(&r);
    assert!(
        first.html.as_str().contains("?sig=S&amp;exp=900"),
        "{}",
        first.html
    );
    assert!(!first.cached);
    // Rendered again by the next view: the read of the page is made again, and nothing is served from a row.
    let reads = r.w.counting.calls().read;
    let second = short(&r);
    assert!(!second.cached);
    assert_eq!(r.w.counting.calls().read - reads, 1, "rendered again");
    // Another presentation of the same page reads no row of it: its page has no signature, and is kept as ever.
    let plain = html_of(&r);
    assert!(!plain.contains("sig="), "{plain}");
    let reads = r.w.counting.calls().read;
    let _ = html_of(&r);
    assert_eq!(r.w.counting.calls().read, reads, "the other kind is kept");
    // The same holds for a version of the page.
    let at = |r: &Rig| match r
        .service
        .page_at(&r.w.wiki, None, &block_id(1), "Home", &Short::default())
        .unwrap()
    {
        crate::read::AtOutcome::Found { view, .. } => view,
        other => panic!("{other:?}"),
    };
    let _ = at(&r);
    let reads = r.w.counting.calls().read;
    let again = at(&r);
    assert!(!again.cached);
    assert_eq!(
        r.w.counting.calls().read - reads,
        1,
        "the version is rendered again"
    );
}

#[test]
fn a_page_with_no_signed_address_is_kept_though_it_is_written_for_a_presentation_that_signs() {
    let r = rig(&[
        ("pages/Home.md", &home("See ![[tray.png]] here.")),
        (
            "pages/Plain.md",
            "---\ntitle: Plain\n---\n\nNo image here.\n",
        ),
        ("attachments/tray.png", PNG),
    ]);
    r.w.fake().show(
        1,
        shows(vec![
            op("create-file", &["pages/Home.md"]),
            op("create-file", &["pages/Plain.md"]),
            op("create-file", &["attachments/tray.png"]),
        ]),
    );
    let plain = |r: &Rig| match r
        .service
        .page(&r.w.wiki, None, "Plain", &Short::default())
        .unwrap()
    {
        PageOutcome::Found(view) => view,
        other => panic!("{other:?}"),
    };
    let first = plain(&r);
    assert!(!first.cached);
    let reads = r.w.counting.calls().read;
    let second = plain(&r);
    assert!(second.cached, "kept: it carries no address");
    assert_eq!(r.w.counting.calls().read, reads);
}
