#![allow(clippy::expect_used, clippy::unwrap_used)]
//! The destination rules and the pure parts of an export. The export of a real wiki, its history and its round
//! trip are `tests/export_roundtrip.rs`, against a real prikk.

use inklkunn_prikk::storage::{
    Change, Diff, Entry, FileMeta, History, Materialized, Tree, Verification, Views,
};

use std::os::unix::fs::PermissionsExt as _;

use super::*;

/// What the history needs, over a storage that must not be reached: the one reader of a page's text and a store.
fn reads_over_nothing() -> (
    crate::read::ReadService,
    std::sync::Arc<inklkunn_store::MemoryStore>,
) {
    let store = std::sync::Arc::new(inklkunn_store::MemoryStore::new());
    let reads = crate::read::ReadService::new(
        std::sync::Arc::new(Unreachable),
        store.clone(),
        store.clone(),
        store.clone(),
        RootLayout::new(std::env::temp_dir().join("inklkunn-export-unreachable")),
        crate::read::ReadConfig::default(),
        None,
    );
    (reads, store)
}

/// A storage that must not be called: the rules under test refuse before any read.
struct Unreachable;

fn nope<T>() -> inklkunn_prikk::Result<T> {
    Err(StorageError::Driver {
        verb: "test",
        detail: "storage must not be reached".to_owned(),
    })
}

impl Storage for Unreachable {
    fn views(&self, _: &Path) -> inklkunn_prikk::Result<Views> {
        nope()
    }
    fn all_views(&self, _: &Path) -> inklkunn_prikk::Result<Views> {
        nope()
    }
    fn tree(&self, _: &Path, _: &Point, _: Option<&str>) -> inklkunn_prikk::Result<Tree> {
        nope()
    }
    fn stat(&self, _: &Path, _: &Point, _: &str) -> inklkunn_prikk::Result<FileMeta> {
        nope()
    }
    fn read(&self, _: &Path, _: &Point, _: &str, _: u64) -> inklkunn_prikk::Result<Vec<u8>> {
        nope()
    }
    fn history(&self, _: &Path, _: &Point, _: Option<u64>) -> inklkunn_prikk::Result<History> {
        nope()
    }
    fn change(&self, _: &Path, _: &str) -> inklkunn_prikk::Result<Change> {
        nope()
    }
    fn diff(&self, _: &Path, _: &Point, _: &Point, _: &[&str]) -> inklkunn_prikk::Result<Diff> {
        nope()
    }
    fn plan(&self, _: &Path, _: &Point) -> inklkunn_prikk::Result<Materialized> {
        nope()
    }
    fn materialize(
        &self,
        _: &Path,
        _: &Point,
        _: &Path,
        _: &str,
        _: ExtractBounds,
    ) -> inklkunn_prikk::Result<Materialized> {
        nope()
    }
    fn verify(&self, _: &Path) -> inklkunn_prikk::Result<Verification> {
        nope()
    }
}

fn record() -> WikiRecord {
    use inklkunn_store::{DisplayName, NewWiki, Slug, WikiId};
    WikiRecord::from_new(
        WikiId::new(),
        NewWiki::new(Slug::new("exp").unwrap(), DisplayName::new("Exp").unwrap()),
        1,
    )
    .unwrap()
}

#[test]
fn a_destination_that_is_relative_exists_or_has_no_directory_is_refused_before_anything_is_read() {
    let tmp = std::env::temp_dir().join(format!("inklkunn-export-dest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::create_dir(tmp.join("taken")).unwrap();
    let layout = RootLayout::new(tmp.join("root"));
    let (reads, derived) = reads_over_nothing();
    for (dest, needle) in [
        (PathBuf::from("rel/dir"), "absolute"),
        (tmp.join("taken"), "already exists"),
        (tmp.join("nowhere/out"), "directory does not exist"),
    ] {
        let err = export_bundle(
            &Unreachable,
            &layout,
            &record(),
            &dest,
            "0.0.0",
            1,
            &mut HistoryInputs::new(&reads, &*derived),
        )
        .unwrap_err();
        assert!(
            matches!(&err, ExportError::Destination(why) if why.contains(needle)),
            "{dest:?}: {err}"
        );
    }
    // Nothing was made beside the destination either.
    let names: Vec<String> = std::fs::read_dir(&tmp)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["taken".to_owned()]);
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn only_the_not_recorded_refusal_is_the_checkpoint_one() {
    let refusal = |kind: &str, reason: Option<&str>| StorageError::Refused {
        verb: "extract",
        message: "x".to_owned(),
        kind: Some(kind.to_owned()),
        reason: reason.map(str::to_owned),
    };
    assert!(is_checkpoint_not_recorded(&refusal(
        "no-checkpoint-in-reach",
        Some("not-recorded")
    )));
    assert!(!is_checkpoint_not_recorded(&refusal(
        "no-checkpoint-in-reach",
        Some("signer-not-adopted")
    )));
    assert!(!is_checkpoint_not_recorded(&refusal(
        "precondition-not-met",
        None
    )));
}

#[test]
fn a_manifest_carries_the_fidelity_the_counts_the_block_the_interwiki_map_and_the_checksums_file() {
    let rec = record();
    let text = bundle::manifest_with(
        &rec,
        "0.0.0",
        &ManifestFacts {
            exported: Some(ExportFacts {
                pages: 3,
                attachments: 2,
                exported_at: 1_700_000_000,
                tip: "ab".repeat(32),
                interwiki: vec![("wp".to_owned(), "https://en.wikipedia.org/wiki/".to_owned())],
                unattributed_changes: 4,
                histories_not_written: 2,
                knowledge_extension: false,
                records_read: true,
                suppressed_entries: 0,
                suppressed_files_by_reason: Vec::new(),
                withheld_files: 0,
                revisions_withheld: 0,
                histories_after_untraced: Vec::new(),
            }),
        },
    );
    for needle in [
        "  level: 3",
        "  degraded: []",
        "  pages: 3",
        "  attachments: 2",
        "  users: true",
        "exported_at: \"2023-11-14T22:13:20Z\"",
        "  history_changes_without_a_page: 4",
        "interwiki:\n  \"wp\": \"https://en.wikipedia.org/wiki/\"",
        "  histories_not_written: 2",
        "checksums: sha256sums.txt\n",
    ] {
        assert!(text.contains(needle), "{needle}\n{text}");
    }
    // The creation manifest is what it was: counts at creation, no export section.
    let created = bundle::manifest(&rec, "0.0.0");
    assert!(created.contains("# Counts at creation; the export rewrites them."));
    assert!(!created.contains("checksums:") && !created.contains("exported_at"));
}

/// An export that was not given the service's records says so in its manifest, in `fidelity.dropped`: the manifest does not look
/// complete when it is not (it was a test of the integration tests, which no longer export without records).
#[test]
fn an_export_that_was_not_given_the_services_records_says_so_in_the_manifest() {
    let facts = |records_read| ManifestFacts {
        exported: Some(ExportFacts {
            pages: 1,
            attachments: 0,
            exported_at: 1_700_000_000,
            tip: "ab".repeat(32),
            interwiki: Vec::new(),
            unattributed_changes: 0,
            histories_not_written: 0,
            knowledge_extension: false,
            records_read,
            suppressed_entries: 0,
            suppressed_files_by_reason: Vec::new(),
            withheld_files: 0,
            revisions_withheld: 0,
            histories_after_untraced: Vec::new(),
        }),
    };
    let unread = bundle::manifest_with(&record(), "0.0.0", &facts(false));
    assert!(
        unread.contains("claim threads and view-creation records"),
        "{unread}"
    );
    let read = bundle::manifest_with(&record(), "0.0.0", &facts(true));
    assert!(
        !read.contains("claim threads and view-creation records"),
        "{read}"
    );
}

/// The report prikk gave of an extraction of these files.
fn reported(files: u64, bytes: u64) -> Materialized {
    Materialized {
        schema_version: "extract-report-v1".to_owned(),
        point: "block".to_owned(),
        point_kind: "block".to_owned(),
        target_block_id: "b".repeat(64),
        claim_parent_block_id: None,
        provisional: false,
        written: true,
        file_count: files,
        total_bytes: bytes,
        largest_file_bytes: 0,
    }
}

/// The tip's listing of these files: `(path, size)`.
fn listing(files: &[(&str, u64)]) -> Vec<Entry> {
    files
        .iter()
        .map(|(path, size)| Entry {
            path: (*path).to_owned(),
            kind: "file".to_owned(),
            encoding: None,
            mode: None,
            size: Some(*size),
        })
        .collect()
}

/// K65, K74: the bundle is of the files the tip lists, path by path with their sizes, and of the number and bytes prikk
/// reported extracting. A tree with a file gone (a sweep, a crash, a full disk) would give a bundle with checksums that match
/// what it holds and a success, and so a false statement about the wiki; and totals alone pass a missing file together with
/// an extra one of the same size.
#[test]
fn a_tree_that_is_not_the_one_the_tip_lists_is_refused_and_nothing_is_written() {
    let tmp = std::env::temp_dir().join(format!("inklkunn-export-report-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let extracted = tmp.join("extracted");
    std::fs::create_dir_all(extracted.join("pages")).unwrap();
    std::fs::write(extracted.join("pages/A.md"), "aaa").unwrap();
    std::fs::write(extracted.join("pages/B.md"), "bb").unwrap();
    let partial = tmp.join("partial");
    let (reads, derived) = reads_over_nothing();
    let build_with = |report: &Materialized, listed: &[Entry]| {
        build(
            &Unreachable,
            Path::new("/repo"),
            &record(),
            "main",
            "tip",
            &extracted,
            report,
            listed,
            &partial,
            "0.0.0",
            1,
            None,
            &mut HistoryInputs::new(&reads, &*derived),
        )
    };
    let whole = listing(&[("pages/A.md", 3), ("pages/B.md", 2)]);
    for (what, report) in [
        ("a file missing", reported(3, 5)),
        ("a file more", reported(1, 5)),
        ("the bytes of one short", reported(2, 7)),
        ("the bytes of one over", reported(2, 4)),
    ] {
        let err = build_with(&report, &whole).unwrap_err();
        assert!(
            matches!(&err, ExportError::Io(why) if why.contains("nothing was written")),
            "{what}: {err}"
        );
        assert!(!partial.exists(), "{what}: the bundle's directory was made");
    }
    // The totals agree with the report in every one of these; the paths and the sizes do not agree with the tip's.
    let mut with_one_more = whole.clone();
    with_one_more.extend(listing(&[("pages/Z.md", 0)]));
    let mut without_sizes = whole.clone();
    without_sizes.iter_mut().for_each(|e| e.size = None);
    for (what, listed) in [
        (
            "a swap of two files of equal size (one missing, one extra)",
            listing(&[("pages/A.md", 3), ("pages/C.md", 2)]),
        ),
        (
            "two files of other sizes with the same total",
            listing(&[("pages/A.md", 2), ("pages/B.md", 3)]),
        ),
        ("a listed file the extraction lacks", with_one_more),
        (
            "an extracted file the tip does not list",
            listing(&[("pages/A.md", 3)]),
        ),
        ("files listed without a size", without_sizes),
    ] {
        let err = build_with(&reported(2, 5), &listed).unwrap_err();
        assert!(
            matches!(&err, ExportError::Io(why) if why.contains("nothing was written") && why.contains("the tip lists")),
            "{what}: {err}"
        );
        // What is compared is the path and the size (K78), and the message says so, not that other bytes were found.
        assert!(
            err.to_string()
                .contains("missing, extra or of another size"),
            "{what}: {err}"
        );
        assert!(!partial.exists(), "{what}: the bundle's directory was made");
    }
    // The tree the tip lists goes through the check (and on to the history, which this storage refuses). A directory in the
    // listing is not a file.
    let mut with_dir = whole.clone();
    with_dir.push(Entry {
        path: "pages".to_owned(),
        kind: "dir".to_owned(),
        encoding: None,
        mode: None,
        size: None,
    });
    let err = build_with(&reported(2, 5), &with_dir).unwrap_err();
    assert!(matches!(err, ExportError::Storage(_)), "{err}");
    let _ = std::fs::remove_dir_all(&tmp);
}

/// K74 (the review's C-c): a destination whose partial bundle's name (and lock file's) the file system could not hold is
/// refused before anything is read, with the bytes to cut, and not as an opaque failure of the destination's directory.
#[test]
fn a_destination_name_too_long_for_its_partial_bundle_is_refused_with_the_bytes_to_cut() {
    let tmp = std::env::temp_dir().join(format!("inklkunn-export-long-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let layout = RootLayout::new(tmp.join("root"));
    let name = "n".repeat(230);
    let over = crate::read::scratch::partial_name_too_long_by(&name).expect("too long");
    let (reads, derived) = reads_over_nothing();
    let err = export_bundle(
        &Unreachable,
        &layout,
        &record(),
        &tmp.join(&name),
        "0.0.0",
        1,
        &mut HistoryInputs::new(&reads, &*derived),
    )
    .unwrap_err();
    assert!(
        matches!(&err, ExportError::Destination(why) if *why == format!("the name is too long by {over} bytes")),
        "{err}"
    );
    assert!(std::fs::read_dir(&tmp).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn a_taken_name_even_an_empty_directory_is_refused_and_a_free_one_gets_the_bundle() {
    let tmp = std::env::temp_dir().join(format!("inklkunn-export-place-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let partial = tmp.join("partial");
    std::fs::create_dir_all(partial.join("pages")).unwrap();
    std::fs::write(partial.join("pages/A.md"), "a").unwrap();
    // The export makes its partial bundle private; the rename carries that mode to the destination.
    std::fs::set_permissions(&partial, std::fs::Permissions::from_mode(0o700)).unwrap();
    // A name that is taken (by an empty directory, which a plain rename would replace) is refused untouched:
    // `RENAME_NOREPLACE`.
    let taken = tmp.join("taken");
    std::fs::create_dir(&taken).unwrap();
    let err = put_in_place(&partial, &taken).unwrap_err();
    assert!(matches!(err, ExportError::Destination(_)), "{err}");
    assert_eq!(std::fs::read_dir(&taken).unwrap().count(), 0);
    assert!(partial.join("pages/A.md").is_file(), "the bundle was moved");
    // A file or a link at the name is refused too.
    std::fs::write(tmp.join("file"), "x").unwrap();
    std::os::unix::fs::symlink(&taken, tmp.join("link")).unwrap();
    for name in ["file", "link"] {
        let err = put_in_place(&partial, &tmp.join(name)).unwrap_err();
        assert!(matches!(err, ExportError::Destination(_)), "{name}: {err}");
    }
    // A free name gets the bundle, private.
    let dest = tmp.join("dest");
    put_in_place(&partial, &dest).unwrap();
    assert_eq!(std::fs::read(dest.join("pages/A.md")).unwrap(), b"a");
    assert!(!partial.exists());
    assert_eq!(
        std::fs::metadata(&dest).unwrap().permissions().mode() & 0o077,
        0
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn a_history_file_is_written_only_for_a_safe_id_that_no_more_than_one_page_of_the_tip_carries() {
    // The shared-id branch (S2): two pages with one id cannot say whose history a file holds. The import no longer
    // brings such a pair in, but a repository written by prikk directly, or before the import's check, can hold one.
    assert!(history_file_allowed("good-1", 1));
    assert!(!history_file_allowed("twin-1", 2), "a shared id");
    assert!(!history_file_allowed("twin-1", 3), "an id shared by three");
    // I-T1 (changed from 0.4.0, where `("gone-1", 0)` was refused): a page since removed or renamed has its history as a page of
    // the tip has, by its last id, so an id no page of the tip carries names a file.
    assert!(
        history_file_allowed("gone-1", 0),
        "an id no page of the tip carries belongs to a page since removed"
    );
    for unsafe_id in [
        "",
        ".hidden",
        "../escape",
        "a/b",
        "a b",
        "tab\t",
        "nul\0",
        "ünï",
        &"x".repeat(129),
    ] {
        assert!(!history_file_allowed(unsafe_id, 1), "{unsafe_id:?}");
    }
    assert!(history_file_allowed(&"x".repeat(128), 1), "the longest id");
    assert!(history_file_allowed("A_b-c.d", 1));
}

/// 003 T2: a file system that cannot move without replacing (`renameat2` answers `EINVAL` or `ENOTSUP`) is
/// said in words; a taken name is still the destination's refusal; any other failure keeps its own message.
#[test]
fn a_file_system_that_cannot_move_without_replacing_says_so_in_words() {
    for errno in [rustix::io::Errno::INVAL, rustix::io::Errno::NOTSUP] {
        let ExportError::Io(what) = placement_error(errno) else {
            panic!("{errno:?}: not an I/O refusal");
        };
        assert!(
            what.contains(
                "this file system cannot place the bundle without the risk of replacing an existing one"
            ),
            "{errno:?}: {what}"
        );
        assert!(!what.contains("could not be put in place"), "{what}");
    }
    assert!(matches!(
        placement_error(rustix::io::Errno::EXIST),
        ExportError::Destination(_)
    ));
    let ExportError::Io(other) = placement_error(rustix::io::Errno::NOSPC) else {
        panic!("not an I/O refusal");
    };
    assert!(other.contains("could not be put in place"), "{other}");
    assert!(
        !other.contains("cannot place the bundle"),
        "an unrelated failure is not blamed on the file system: {other}"
    );
}

#[test]
fn a_blocks_time_is_an_imported_changes_own_then_its_seal_then_when_it_was_first_seen() {
    use super::history::{AtFrom, best_time};
    // The order of X-2 as the review ruled it: the source's own time of an imported revision, then what the service kept of the
    // act, then the first sight.
    assert_eq!(
        best_time(Some(1), Some(2), Some(3)),
        Some((2, AtFrom::Source))
    );
    assert_eq!(best_time(Some(1), None, Some(3)), Some((1, AtFrom::Sealed)));
    assert_eq!(best_time(None, Some(2), Some(3)), Some((2, AtFrom::Source)));
    assert_eq!(best_time(None, None, Some(3)), Some((3, AtFrom::FirstSeen)));
    assert_eq!(best_time(None, None, None), None);
    // The words a record says them with.
    assert_eq!(
        [
            AtFrom::Sealed,
            AtFrom::Source,
            AtFrom::FirstSeen,
            AtFrom::Ordered
        ]
        .map(AtFrom::as_str),
        ["sealed", "source", "first-seen", "ordered"]
    );
}
