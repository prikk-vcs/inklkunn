//! The driver against a real repository at the floor (handoff 001 T3). Every test self-skips with a
//! visible line when prikk is not on `PATH`; the confined tests also skip when bubblewrap cannot run here.
//! The fixture is `tests/fixtures/wiki-repo` (see its README), copied to a fresh temporary directory per
//! test so nothing in the crate is ever written.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use inklkunn_prikk::sandbox::{BwrapConfig, probe_bwrap};
use inklkunn_prikk::{
    Admission, ExtractBounds, MIN_PRIKK_VERSION, Point, PrikkCli, Sandbox, Storage, StorageError,
    Unavailable,
};

const SKIP_PRIKK: &str = "skipping: prikk not on PATH";

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn prikk_on_path() -> bool {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join("prikk").is_file()))
        .unwrap_or(false)
}

/// Can bubblewrap confine a process here? When it cannot, prints the skip line with bubblewrap's own reason.
fn bwrap_ok() -> bool {
    match probe_bwrap(std::ffi::OsStr::new("bwrap")) {
        Ok(()) => true,
        Err(why) => {
            println!("skipping: {why}");
            false
        }
    }
}

/// A fresh directory under the system temp dir; removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let p =
            std::env::temp_dir().join(format!("inklkunn-prikk-{}-{tag}-{n}", std::process::id()));
        fs::create_dir_all(&p).expect("temp dir");
        TempDir(p)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("mkdir");
    for entry in fs::read_dir(from).expect("read_dir") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("copy");
        }
    }
}

/// The fixture copied into `tmp/repo`, plus an empty `tmp/scratch`.
fn fixture(tmp: &TempDir) -> (PathBuf, PathBuf) {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wiki-repo");
    let repo = tmp.0.join("repo");
    copy_dir(&src, &repo);
    let scratch = tmp.0.join("scratch");
    fs::create_dir_all(&scratch).expect("scratch");
    (repo, scratch)
}

fn gate() -> Admission {
    Admission::new(1 << 30, 64 << 20, Duration::from_millis(200))
}

fn driver(sandbox: Sandbox) -> PrikkCli {
    PrikkCli::open("prikk", sandbox, gate()).expect("a prikk at the floor")
}

fn main_view() -> Point {
    Point::View("heads/main".into())
}

fn no_bounds() -> ExtractBounds {
    ExtractBounds {
        max_bytes: None,
        max_files: None,
    }
}

/// Both policies when bubblewrap works, else the unconfined one with a visible note.
fn policies() -> Vec<Sandbox> {
    if bwrap_ok() {
        println!("policies: confined (bubblewrap) and unconfined");
        vec![Sandbox::default(), Sandbox::Unconfined]
    } else {
        vec![Sandbox::Unconfined]
    }
}

#[test]
fn open_checks_the_floor() {
    if !prikk_on_path() {
        println!("{SKIP_PRIKK}");
        return;
    }
    let d = driver(Sandbox::Unconfined);
    assert!(d.version().starts_with("prikk 0."), "{}", d.version());
    assert!(MIN_PRIKK_VERSION.starts_with("0.54"));
}

#[test]
fn views_tree_stat_and_read_return_typed_values() {
    if !prikk_on_path() {
        println!("{SKIP_PRIKK}");
        return;
    }
    for sandbox in policies() {
        let tmp = TempDir::new("read");
        let (repo, _) = fixture(&tmp);
        let d = driver(sandbox);
        let views = d.views(&repo).expect("views");
        assert_eq!(views.schema_version, "branch-list-v1");
        assert!(
            views
                .views
                .iter()
                .any(|v| v.name == "heads/main" && !v.closed),
            "{views:?}"
        );

        let main = main_view();
        let tree = d.tree(&repo, &main, None).expect("tree");
        let paths: Vec<&str> = tree.entries.iter().map(|e| e.path.as_str()).collect();
        for expected in [
            "pages/Home.md",
            "pages/Glossary.md",
            "pages/Guides/Getting Started.md",
            "wiki-bundle.yaml",
        ] {
            assert!(paths.contains(&expected), "{paths:?}");
        }
        let pages = d.tree(&repo, &main, Some("pages")).expect("tree pages");
        assert!(
            pages.entries.iter().all(|e| e.path.starts_with("pages/")),
            "{pages:?}"
        );

        let meta = d.stat(&repo, &main, "pages/Home.md").expect("stat");
        assert_eq!(meta.path, "pages/Home.md");
        assert!(meta.size > 0);
        let bytes = d
            .read(&repo, &main, "pages/Home.md", 1 << 20)
            .expect("read");
        assert_eq!(bytes.len() as u64, meta.size);
        assert!(bytes.starts_with(b"---\ntitle: Home\n"));
        assert!(
            String::from_utf8_lossy(&bytes).contains("whole wiki"),
            "the tip has block 2's edit"
        );
    }
}

#[test]
fn history_change_and_diff() {
    if !prikk_on_path() {
        println!("{SKIP_PRIKK}");
        return;
    }
    for sandbox in policies() {
        let tmp = TempDir::new("history");
        let (repo, _) = fixture(&tmp);
        let d = driver(sandbox);
        let main = main_view();
        let history = d.history(&repo, &main, None).expect("history");
        assert_eq!(history.blocks.len(), 2, "{history:?}");
        let newest = history.blocks.first().expect("tip");
        let root = history.blocks.get(1).expect("root");
        assert!(newest.update_seq > root.update_seq, "newest first");
        assert_eq!(root.kind, "Root");
        let message = &newest.patch_messages.first().expect("message").message;
        assert!(message.starts_with("Proposal: 019a0000"), "{message}");

        let one = d.history(&repo, &main, Some(1)).expect("limited");
        assert_eq!(one.blocks.len(), 1);

        let change = d.change(&repo, &newest.block_id).expect("change");
        let ops: Vec<&str> = change
            .patches
            .iter()
            .flat_map(|p| p.operations.iter())
            .map(|o| o.kind.as_str())
            .collect();
        assert!(!ops.is_empty(), "{change:?}");

        let diff = d
            .diff(
                &repo,
                &Point::Block(root.block_id.clone()),
                &Point::Block(newest.block_id.clone()),
                &[],
            )
            .expect("diff");
        let home = diff
            .entries
            .iter()
            .find(|e| e.path == "pages/Home.md")
            .expect("Home changed");
        assert_eq!(home.status, "modified");
        assert!(
            home.hunks.iter().any(|h| h.contains("whole wiki")),
            "{home:?}"
        );
        assert!(
            diff.entries
                .iter()
                .any(|e| e.path == "pages/Glossary.md" && e.status == "added"),
            "{diff:?}"
        );

        let only = d
            .diff(
                &repo,
                &Point::Block(root.block_id.clone()),
                &Point::Block(newest.block_id.clone()),
                &["pages/Glossary.md"],
            )
            .expect("filtered diff");
        assert!(
            only.entries.iter().all(|e| e.path == "pages/Glossary.md"),
            "{only:?}"
        );
    }
}

#[test]
fn plan_and_materialize_write_only_into_the_scratch_mount() {
    if !prikk_on_path() {
        println!("{SKIP_PRIKK}");
        return;
    }
    for sandbox in policies() {
        let confined = sandbox.is_confined();
        let tmp = TempDir::new("extract");
        let (repo, scratch) = fixture(&tmp);
        let d = driver(sandbox);
        let main = main_view();
        let plan = d.plan(&repo, &main).expect("plan");
        assert!(!plan.written);
        assert_eq!(plan.file_count, 6, "{plan:?}");

        let done = d
            .materialize(&repo, &main, &scratch, "out", no_bounds())
            .expect("materialize");
        assert!(done.written);
        let into = scratch.join("out");
        assert!(into.join("pages/Home.md").is_file());
        assert!(into.join("attachments/diagram.svg").is_file());

        // The bound refuses before the first byte, with prikk's words and code.
        let bounded = d.materialize(
            &repo,
            &main,
            &scratch,
            "bounded",
            ExtractBounds {
                max_bytes: Some(10),
                max_files: None,
            },
        );
        assert!(
            matches!(
                bounded,
                Err(StorageError::Refused {
                    verb: "extract",
                    ..
                })
            ),
            "{bounded:?}"
        );
        assert!(!scratch.join("bounded").exists());

        // An existing target, a bad name, a missing scratch: refused by the driver before anything runs.
        let exists = d.materialize(&repo, &main, &scratch, "out", no_bounds());
        assert!(
            matches!(
                exists,
                Err(StorageError::InvalidArgument {
                    verb: "extract",
                    ..
                })
            ),
            "{exists:?}"
        );
        for bad in ["", "../x", "a/b", ".hidden", "-x"] {
            let r = d.materialize(&repo, &main, &scratch, bad, no_bounds());
            assert!(
                matches!(r, Err(StorageError::InvalidArgument { .. })),
                "{bad}: {r:?}"
            );
        }
        let r = d.materialize(&repo, &main, &tmp.0.join("nope"), "x", no_bounds());
        assert!(
            matches!(r, Err(StorageError::InvalidArgument { .. })),
            "{r:?}"
        );

        // The scratch may not be the repository or anything inside it, nor a symlink into it.
        let inside = d.materialize(&repo, &main, &repo, "inside", no_bounds());
        assert!(
            matches!(
                inside,
                Err(StorageError::Unavailable {
                    reason: Unavailable::Spawn(_),
                    ..
                })
            ),
            "{inside:?}"
        );
        assert!(!repo.join("inside").exists());
        let link = tmp.0.join("link-into-repo");
        std::os::unix::fs::symlink(repo.join("pages"), &link).unwrap();
        let through = d.materialize(&repo, &main, &link, "x", no_bounds());
        assert!(
            matches!(
                through,
                Err(StorageError::Unavailable {
                    reason: Unavailable::Spawn(_),
                    ..
                })
            ),
            "{through:?}"
        );
        assert!(!repo.join("pages/x").exists());

        if confined {
            // The repository is read-only inside the sandbox: a second scratch beside it is the only place
            // bytes can land, and they do.
            let other = tmp.0.join("other");
            fs::create_dir_all(&other).unwrap();
            let r = d.materialize(&repo, &main, &other, "x", no_bounds());
            assert!(r.is_ok(), "{r:?}");
            assert!(other.join("x/pages/Home.md").is_file());
        }
    }
}

#[test]
fn verify_reports_a_verdict() {
    if !prikk_on_path() {
        println!("{SKIP_PRIKK}");
        return;
    }
    for sandbox in policies() {
        let tmp = TempDir::new("verify");
        let (repo, _) = fixture(&tmp);
        let d = driver(sandbox);
        let v = d.verify(&repo).expect("verify runs");
        assert!(v.verdict.ok, "{v:?}");
        assert!(v.stages.iter().any(|s| s.stage == "objects"));
    }
}

#[test]
fn status_reports_an_empty_queue_and_no_torn_bytes_on_a_sealed_repository() {
    if !prikk_on_path() {
        println!("{SKIP_PRIKK}");
        return;
    }
    for sandbox in policies() {
        let tmp = TempDir::new("status");
        let (repo, _) = fixture(&tmp);
        let d = driver(sandbox);
        let s = d.status(&repo).expect("status runs");
        assert_eq!(s.schema_version, inklkunn_prikk::schema::STATUS_REPORT);
        assert_eq!(s.queue.count, 0, "{s:?}");
        assert!(s.queue.patches.is_empty());
        assert_eq!(s.trailing_partial_wal_bytes, 0);
        assert_eq!(s.current_branch.as_deref(), Some("heads/main"));
        assert!(s.provisional_worktree.is_none() && s.interrupted_materialization.is_none());
    }
}

#[test]
fn a_status_report_of_another_schema_or_shape_is_refused_through_the_driver() {
    let tmp = TempDir::new("status-shapes");
    let repo = tmp.0.join("repo");
    fs::create_dir_all(repo.join(".prikk")).unwrap();
    for (n, (body, schema_refused)) in [
        (r#"{"schema_version": "status-report-v9", "queue": {}}"#, true),
        (r#"{"schema_version": "status-report-v1", "queue": {}}"#, false),
        (
            r#"{"schema_version": "status-report-v1", "current_branch": null, "active_wal_records": 0, "trailing_partial_wal_bytes": 0, "provisional_worktree": null, "interrupted_materialization": null, "queue": {"count": 3, "target_ref": null, "patches": []}}"#,
            false,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let fake = shim_named(
            &tmp.0,
            &format!("prikk-{n}"),
            &format!("case \"$1\" in\n  --version) echo 'prikk 0.54.0' ;;\n  status) echo '{body}' ;;\nesac"),
        );
        let d = open_shim(&fake).expect("open");
        let r = retry(|| d.status(&repo));
        if schema_refused {
            assert!(
                matches!(&r, Err(StorageError::UnsupportedSchema { found, .. }) if found == "status-report-v9"),
                "{r:?}"
            );
        } else {
            assert!(matches!(&r, Err(StorageError::Damaged { .. })), "{body}: {r:?}");
        }
    }
}

#[test]
fn refusals_carry_prikks_text_and_a_missing_repository_is_refused() {
    if !prikk_on_path() {
        println!("{SKIP_PRIKK}");
        return;
    }
    let tmp = TempDir::new("refuse");
    let (repo, _) = fixture(&tmp);
    let d = driver(Sandbox::Unconfined);
    let main = main_view();
    let missing = d.stat(&repo, &main, "pages/Nope.md");
    assert!(
        matches!(&missing, Err(StorageError::Refused { verb: "cat", message, .. }) if message.contains("pages/Nope.md")),
        "{missing:?}"
    );
    let no_view = d.tree(&repo, &Point::View("heads/nope".into()), None);
    assert!(
        matches!(no_view, Err(StorageError::Refused { verb: "tree", .. })),
        "{no_view:?}"
    );
    let not_a_repo = d.views(&tmp.0);
    assert!(
        matches!(&not_a_repo, Err(StorageError::Refused { verb: "branch", kind: Some(k), message, .. }) if k == "driver:no-repository" && !message.contains(&*tmp.0.to_string_lossy())),
        "{not_a_repo:?}"
    );
    let too_big = d.read(&repo, &main, "pages/Home.md", 4);
    assert!(
        matches!(too_big, Err(StorageError::Refused { verb: "cat", .. })),
        "{too_big:?}"
    );
}

#[test]
fn malformed_arguments_are_refused_before_prikk_runs() {
    // No prikk is needed: the shim counts its invocations, and must see none.
    let tmp = TempDir::new("args");
    let marker = tmp.0.join("called");
    let fake = shim(
        &tmp.0,
        &format!(
            "case \"$1\" in --version) echo 'prikk 0.54.0' ;; *) touch '{}'; exit 2 ;; esac",
            marker.display()
        ),
    );
    let d = open_shim(&fake).expect("open");
    let repo = tmp.0.join("repo");
    fs::create_dir_all(repo.join(".prikk")).unwrap();
    let cases: Vec<Result<(), StorageError>> = vec![
        d.tree(&repo, &Point::View("main".into()), None).map(|_| ()),
        d.tree(&repo, &main_view(), Some("../x")).map(|_| ()),
        d.stat(&repo, &main_view(), "/etc/passwd").map(|_| ()),
        d.read(&repo, &Point::Block("deadbeef".into()), "pages/x", 10)
            .map(|_| ()),
        d.history(&repo, &Point::View("heads/".into()), None)
            .map(|_| ()),
        // prikk's `log --ref` takes a view; a block id there is an empty list with exit 0 (ledger PK-36), so
        // the driver refuses it before prikk can give an answer that looks like "no history".
        d.history(&repo, &Point::Block("a".repeat(64)), None)
            .map(|_| ()),
        d.change(&repo, "--help").map(|_| ()),
        d.diff(&repo, &main_view(), &Point::View("-x".into()), &[])
            .map(|_| ()),
        d.diff(&repo, &main_view(), &main_view(), &["a/./b"])
            .map(|_| ()),
        d.plan(&repo, &Point::Block("X".repeat(64))).map(|_| ()),
    ];
    for c in &cases {
        assert!(
            matches!(c, Err(StorageError::InvalidArgument { .. })),
            "{c:?}"
        );
    }
    assert!(!marker.exists(), "prikk must not have been called");
}

/// Open a driver on a freshly written shim, retrying the one failure a parallel test binary can cause: a
/// sibling test forks while this file is still open for writing, so its child briefly holds the descriptor
/// and the kernel answers `ETXTBSY` to our exec (the child never execs this file; the race is in the window
/// between its fork and its own exec).
fn open_shim(binary: &Path) -> Result<PrikkCli, StorageError> {
    let mut last = Err(StorageError::Unavailable {
        verb: "--version",
        reason: Unavailable::Busy,
    });
    for _ in 0..50 {
        last = PrikkCli::open(binary.as_os_str().to_owned(), Sandbox::Unconfined, gate());
        match &last {
            Err(StorageError::Unavailable {
                reason: Unavailable::Spawn(m),
                ..
            }) if m.contains("Text file busy") => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => return last,
        }
    }
    last
}

/// A shell script standing in for prikk.
fn shim(dir: &Path, body: &str) -> PathBuf {
    shim_named(dir, "prikk", body)
}

fn shim_named(dir: &Path, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    inklkunn_prikk::test_support::write_stand_in(&p, &format!("#!/bin/sh\n{body}\n"));
    p
}

/// Retry a read against a fresh shim across the fork–exec race (see `open_shim`).
fn retry<T: std::fmt::Debug>(
    mut f: impl FnMut() -> Result<T, StorageError>,
) -> Result<T, StorageError> {
    let mut r = f();
    for _ in 0..50 {
        match &r {
            Err(StorageError::Unavailable {
                reason: Unavailable::Spawn(m),
                ..
            }) if m.contains("Text file busy") => {
                std::thread::sleep(Duration::from_millis(10));
                r = f();
            }
            _ => break,
        }
    }
    r
}

#[test]
fn a_size_hint_stands_in_for_the_walk_and_never_vouches_for_a_repository() {
    let tmp = TempDir::new("hints");
    let repo = tmp.0.join("repo");
    fs::create_dir_all(repo.join(".prikk")).unwrap();
    fs::write(repo.join(".prikk/blob"), vec![0u8; 1024]).unwrap();
    let fake = shim(
        &tmp.0,
        r#"case "$1" in
  --version) echo 'prikk 0.54.0' ;;
  branch) echo '{"schema_version": "branch-list-v1", "branches": []}' ;;
  *) echo '{}' ;;
esac"#,
    );
    let hints = inklkunn_prikk::SizeHints::new();
    let d = open_shim(&fake)
        .expect("open")
        .with_size_hints(hints.clone());

    // No hint: the walk finds 1 KiB, a `tree` costs the floor and is admitted (the shim then answers
    // something that is not a tree, which is damaged output and not a refusal to admit).
    let walked = retry(|| d.tree(&repo, &main_view(), None));
    assert!(
        matches!(walked, Err(StorageError::Damaged { .. })),
        "{walked:?}"
    );
    // A hint of 10 GiB is believed instead of the walk: the same read would cost 21 GiB, which no pool of
    // this gate can hold, and it is answered before anything runs.
    hints.set(&repo, 10 << 30);
    let hinted = d.tree(&repo, &main_view(), None);
    assert!(
        matches!(hinted, Err(StorageError::TooLarge { verb: "tree", .. })),
        "{hinted:?}"
    );
    // A verb whose cost does not follow the store needs no figure, so the hint does not touch it.
    let flat = retry(|| d.views(&repo));
    assert!(flat.is_ok(), "{flat:?}");
    // Forgotten: the walk is the truth again.
    hints.forget(&repo);
    let again = retry(|| d.tree(&repo, &main_view(), None));
    assert!(
        matches!(again, Err(StorageError::Damaged { .. })),
        "{again:?}"
    );
    // A hint is a figure and not a proof: a directory that is not a repository is still refused as such.
    let elsewhere = tmp.0.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    hints.set(&elsewhere, 1);
    for r in [
        d.tree(&elsewhere, &main_view(), None).map(|_| ()),
        d.views(&elsewhere).map(|_| ()),
    ] {
        assert!(
            matches!(&r, Err(StorageError::Refused { kind: Some(k), .. }) if k == "driver:no-repository"),
            "{r:?}"
        );
    }
}

#[test]
fn a_verb_whose_cost_is_flat_does_not_walk_the_store() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = TempDir::new("flat");
    let repo = tmp.0.join("repo");
    let locked = repo.join(".prikk/locked");
    fs::create_dir_all(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    // A directory the walk cannot enter: running as a user for whom the mode does not bind (root) shows nothing.
    let binds = fs::read_dir(&locked).is_err();
    let restore = || fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    if !binds {
        restore();
        println!("skipping: running as a user for whom the mode does not bind");
        return;
    }
    let fake = shim(
        &tmp.0,
        r#"case "$1" in
  --version) echo 'prikk 0.54.0' ;;
  branch) echo '{"schema_version": "branch-list-v1", "branches": []}' ;;
  *) echo '{}' ;;
esac"#,
    );
    let d = open_shim(&fake).expect("open");
    // `branch` (like `log`) costs the floor whatever the store holds, so it does not measure it.
    let views = retry(|| d.views(&repo));
    // A verb that follows the store measures it, and meets the directory.
    let tree = d.tree(&repo, &main_view(), None);
    restore();
    assert!(views.is_ok(), "{views:?}");
    assert!(
        matches!(tree, Err(StorageError::Damaged { verb: "tree", .. })),
        "{tree:?}"
    );
}

#[test]
fn an_older_prikk_is_refused_at_open() {
    let tmp = TempDir::new("old");
    let old = shim(&tmp.0, "echo 'prikk 0.53.9'");
    let r = open_shim(&old);
    assert!(
        matches!(r, Err(StorageError::UnsupportedVersion { ref found, required }) if found == "prikk 0.53.9" && required == MIN_PRIKK_VERSION),
        "{r:?}"
    );
    let garbage = shim(&tmp.0, "echo 'not prikk'");
    assert!(matches!(
        open_shim(&garbage),
        Err(StorageError::UnsupportedVersion { .. })
    ));
    // A probe that fails or hangs is unavailable, never "older than the floor".
    let failing = shim(&tmp.0, "exit 1");
    assert!(
        matches!(
            open_shim(&failing),
            Err(StorageError::Unavailable {
                verb: "--version",
                ..
            })
        ),
        "a failing probe"
    );
}

#[test]
fn a_doctored_schema_version_is_refused() {
    let tmp = TempDir::new("schema");
    let repo = tmp.0.join("repo");
    fs::create_dir_all(repo.join(".prikk")).unwrap();
    let fake = shim(
        &tmp.0,
        r#"case "$1" in
  --version) echo 'prikk 0.54.0' ;;
  branch) echo '{"schema_version": "branch-list-v9", "branches": []}' ;;
  tree) echo '{"schema_version": "tree-listing-v1"}' ;;
esac"#,
    );
    let d = open_shim(&fake).expect("open");
    let r = retry(|| d.views(&repo));
    assert!(
        matches!(&r, Err(StorageError::UnsupportedSchema { found, .. }) if found == "branch-list-v9"),
        "{r:?}"
    );
    // The right schema name with the wrong shape is damaged output, not a schema refusal.
    let t = retry(|| d.tree(&repo, &main_view(), None));
    assert!(matches!(t, Err(StorageError::Damaged { .. })), "{t:?}");
}

#[test]
fn sandbox_tool_failures_and_deadlines_and_output_bounds_are_typed() {
    let tmp = TempDir::new("tools");
    let repo = tmp.0.join("repo");
    fs::create_dir_all(repo.join(".prikk")).unwrap();
    // A prikk that answers the probe and otherwise sleeps or floods.
    let fake = shim(
        &tmp.0,
        r#"case "$1" in
  --version) echo 'prikk 0.54.0' ;;
  branch) sleep 5 ;;
  tree) yes '{"schema_version": "tree-listing-v1"}' | head -c 300000 ;;
  log) echo "error: something prikk said" >&2; exit 1 ;;
  show) exit 139 ;;
esac"#,
    );
    let d = open_shim(&fake).expect("open");
    let slow = retry(|| {
        d.clone()
            .with_fixed_deadline(Duration::from_millis(300))
            .views(&repo)
    });
    assert!(
        matches!(
            slow,
            Err(StorageError::Unavailable {
                verb: "branch",
                reason: Unavailable::TimedOut { .. }
            })
        ),
        "{slow:?}"
    );
    let flood = retry(|| {
        d.clone()
            .with_output_cap(10_000)
            .tree(&repo, &main_view(), None)
    });
    assert!(
        matches!(
            flood,
            Err(StorageError::Unavailable {
                verb: "tree",
                reason: Unavailable::OutputExceeded
            })
        ),
        "{flood:?}"
    );
    let refused = retry(|| d.history(&repo, &main_view(), None));
    assert!(
        matches!(&refused, Err(StorageError::Refused { verb: "log", message, kind: None, reason: None }) if message == "something prikk said"),
        "{refused:?}"
    );
    // Without a ceiling in play (the knob is off, so a costed one applies; the shim ignores it), a 139 is
    // read as the ceiling, because the ceiling is always set in production. Say so in the detail otherwise.
    let seg = retry(|| d.change(&repo, &"a".repeat(64)));
    assert!(
        matches!(
            seg,
            Err(StorageError::Unavailable {
                reason: Unavailable::CeilingExceeded { .. },
                ..
            })
        ),
        "{seg:?}"
    );

    // bwrap's own failure (the binary gone, a path missing) is a prerequisite problem, not prikk's refusal.
    let failing_bwrap = shim_named(
        &tmp.0,
        "bwrap",
        "case \"$*\" in *true*) exit 0 ;; *) echo \"bwrap: Can't find source path /nope: No such file or directory\" >&2; exit 1 ;; esac",
    );
    let prlimit = shim_named(
        &tmp.0,
        "prlimit",
        "case \"$1\" in --version) exit 0 ;; *) shift; shift; exec \"$@\" ;; esac",
    );
    let sandbox = Sandbox::Bwrap(BwrapConfig {
        bwrap: failing_bwrap.into_os_string(),
        prlimit: prlimit.into_os_string(),
    });
    let d = (0..50)
        .find_map(
            |_| match PrikkCli::open(fake.as_os_str().to_owned(), sandbox.clone(), gate()) {
                Err(StorageError::Unavailable {
                    reason: Unavailable::Spawn(m),
                    ..
                }) if m.contains("Text file busy") => {
                    std::thread::sleep(Duration::from_millis(10));
                    None
                }
                other => Some(other),
            },
        )
        .expect("opened")
        .expect("a confined driver over the shims");
    let r = retry(|| d.views(&repo));
    assert!(
        matches!(&r, Err(StorageError::Unavailable { verb: "branch", reason: Unavailable::Prerequisite(m) }) if m.starts_with("bwrap:")),
        "{r:?}"
    );
}

#[test]
fn bubblewraps_own_loader_hitting_the_ceiling_is_the_ceiling_and_a_missing_library_is_not() {
    // M48 (CI run 44077152844): on Debian and Ubuntu bwrap links `libpcre2-8`, and under a small ceiling its
    // own loader dies with this line and exit 127. It is the ceiling, not a broken bubblewrap. The same exit
    // with a loader that cannot *find* the library (the IS-19 shape) is a missing prerequisite.
    let tmp = TempDir::new("loader-ceiling");
    let repo = tmp.0.join("repo");
    fs::create_dir_all(repo.join(".prikk")).unwrap();
    let fake = shim(
        &tmp.0,
        "case \"$1\" in --version) echo 'prikk 0.54.0' ;; esac",
    );
    let prlimit = shim_named(
        &tmp.0,
        "prlimit",
        "case \"$1\" in --version) exit 0 ;; *) shift; shift; exec \"$@\" ;; esac",
    );
    let open = |line: &str| {
        let bwrap = shim_named(
            &tmp.0,
            "bwrap",
            &format!("case \"$*\" in *true*) exit 0 ;; *) echo '{line}' >&2; exit 127 ;; esac"),
        );
        let sandbox = Sandbox::Bwrap(BwrapConfig {
            bwrap: bwrap.into_os_string(),
            prlimit: prlimit.clone().into_os_string(),
        });
        (0..50)
            .find_map(|_| {
                match PrikkCli::open(fake.as_os_str().to_owned(), sandbox.clone(), gate()) {
                    Err(StorageError::Unavailable {
                        reason: Unavailable::Spawn(m),
                        ..
                    }) if m.contains("Text file busy") => {
                        std::thread::sleep(Duration::from_millis(10));
                        None
                    }
                    other => Some(other),
                }
            })
            .expect("opened")
            .expect("a confined driver over the shims")
    };
    let hit = open(
        "bwrap: error while loading shared libraries: libpcre2-8.so.0: failed to map segment from shared object",
    );
    let r = retry(|| hit.clone().with_fixed_ceiling(96 << 10).views(&repo));
    assert!(
        matches!(
            r,
            Err(StorageError::Unavailable {
                verb: "branch",
                reason: Unavailable::CeilingExceeded { bytes }
            }) if bytes == 96 << 10
        ),
        "{r:?}"
    );
    let missing = open(
        "bwrap: error while loading shared libraries: libpcre2-8.so.0: cannot open shared object file: No such file or directory",
    );
    let r = retry(|| missing.clone().with_fixed_ceiling(96 << 10).views(&repo));
    assert!(
        matches!(&r, Err(StorageError::Unavailable { verb: "branch", reason: Unavailable::Prerequisite(m) }) if m.starts_with("bwrap:")),
        "{r:?}"
    );
}

#[test]
fn a_too_small_ceiling_is_unavailable_never_a_verdict() {
    if !prikk_on_path() {
        println!("{SKIP_PRIKK}");
        return;
    }
    let tmp = TempDir::new("ceiling");
    let (repo, _) = fixture(&tmp);
    // Unconfined, 64 KiB of data: not even the dynamic loader gets through; the ceiling hits prikk itself.
    let d = driver(Sandbox::Unconfined).with_fixed_ceiling(64 * 1024);
    let r = d.verify(&repo);
    assert!(
        matches!(r, Err(StorageError::Unavailable { verb: "verify", reason: Unavailable::CeilingExceeded { bytes } }) if bytes == 64 * 1024),
        "{r:?}"
    );
    // Confined: the death shapes change with the ceiling (measured on bubblewrap 0.13.1: bwrap's own loader
    // fails at 64 KiB with exit 127; prikk faults inside the namespace at 80–96 KiB, which bwrap reports as
    // exit 139; bwrap runs short while setting up at 112–192 KiB and says "Out of memory" with exit 1; the
    // tiny fixture verifies from about 224 KiB). Whatever the shape, a ceiling hit is `CeilingExceeded`
    // and never a refusal, a damaged repository or a verdict.
    if bwrap_ok() {
        let mut hits = 0;
        for kib in [64u64, 96, 128, 192, 4096] {
            let d = driver(Sandbox::default()).with_fixed_ceiling(kib << 10);
            match d.verify(&repo) {
                Err(StorageError::Unavailable {
                    verb: "verify",
                    reason: Unavailable::CeilingExceeded { bytes },
                }) => {
                    assert_eq!(bytes, kib << 10);
                    hits += 1;
                }
                Ok(v) => assert!(v.verdict.ok, "{kib} KiB: {v:?}"),
                other => panic!("{kib} KiB: a ceiling hit must be typed as one, got {other:?}"),
            }
        }
        assert!(hits >= 1, "no ceiling fired in the confined policy");
    }
}

#[test]
fn admission_refusals_are_typed() {
    if !prikk_on_path() {
        println!("{SKIP_PRIKK}");
        return;
    }
    let tmp = TempDir::new("admission");
    let (repo, _) = fixture(&tmp);
    // A budget below any ceiling: every read is too large, and the answer names the pool.
    let tiny = PrikkCli::open(
        "prikk",
        Sandbox::Unconfined,
        Admission::new(1 << 20, 1 << 20, Duration::from_millis(10)),
    )
    .expect("open");
    let r = tiny.views(&repo);
    assert!(
        matches!(r, Err(StorageError::TooLarge { verb: "branch", needed, pool }) if needed > pool),
        "{r:?}"
    );
}

#[test]
fn a_failing_report_through_a_stand_in_is_a_verdict_only_when_it_is_complete() {
    let tmp = TempDir::new("verdicts");
    let repo = tmp.0.join("repo");
    fs::create_dir_all(repo.join(".prikk")).unwrap();
    let report = |stages: &str| {
        format!(
            r#"{{"schema_version":"verify-report-v1","verdict":{{"ok":false,"failed_conditions":[{{"id":"stage-failure","message":"repository verification did not complete every stage; see stage outcomes above"}}]}},"stages":[{stages}]}}"#
        )
    };
    let oom = r#"{"stage":"objects","status":"failed","message":"i/o error: out of memory"}"#;
    let done = r#"{"stage":"refs","status":"evaluated"}"#;
    let damaged = r#"{"stage":"refs","status":"failed","message":"integrity error: ref pointer index has a damaged entry"}"#;
    let blocked = |by: &str| {
        format!(r#"{damaged},{{"stage":"x","status":"not_evaluated","blocked_by":"{by}"}}"#)
    };
    let cases: Vec<(&str, String, bool)> = vec![
        ("the measured out-of-memory shape", format!("{oom},{done}"), false),
        ("genuine damage", blocked("refs"), true),
        (
            "a planted name",
            r#"{"stage":"objects","status":"failed","message":"integrity error: page \"out of memory\" is damaged"}"#.to_owned(),
            true,
        ),
        ("blocked by a stage missing from the report", blocked("nowhere"), false),
        ("blocked by an unknown id", blocked("????"), false),
        (
            "blocked by a stage that is not_evaluated",
            format!(
                r#"{damaged},{{"stage":"a","status":"not_evaluated","blocked_by":"refs"}},{{"stage":"b","status":"not_evaluated","blocked_by":"a"}}"#
            ),
            false,
        ),
        (
            "blocked by the out-of-memory stage",
            format!(r#"{oom},{{"stage":"x","status":"not_evaluated","blocked_by":"objects"}}"#),
            false,
        ),
        ("a halted stage", format!(r#"{done},{{"stage":"x","status":"halted"}}"#), false),
        ("a status nobody knows", format!(r#"{damaged},{{"stage":"x","status":"skipped"}}"#), false),
    ];
    for (n, (what, stages, is_verdict)) in cases.iter().enumerate() {
        let file = tmp.0.join(format!("report-{n}.json"));
        fs::write(&file, report(stages)).unwrap();
        let fake = shim_named(
            &tmp.0,
            &format!("prikk-{n}"),
            &format!(
                r#"case "$1" in
  --version) echo 'prikk 0.54.0' ;;
  verify) cat '{}'; echo "error: repository verification did not complete every stage" >&2; exit 1 ;;
esac"#,
                file.display()
            ),
        );
        let d = open_shim(&fake).expect("open");
        let r = retry(|| d.verify(&repo));
        if *is_verdict {
            assert!(matches!(&r, Ok(v) if !v.verdict.ok), "{what}: {r:?}");
        } else {
            assert!(
                matches!(
                    &r,
                    Err(StorageError::Unavailable {
                        verb: "verify",
                        reason: Unavailable::CeilingExceeded { .. }
                    })
                ),
                "{what}: {r:?}"
            );
        }
    }
}

// ---- prikk 0.73.0's `log` (P73; ledger PK-68): the positions are asked for by name ----

/// A document prikk sent from its trial 0.73.0 (see `tests/fixtures/README.md`).
fn log_document(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/log-documents")
        .join(name)
}

/// **The arguments of `log` follow the running prikk's version, from one function** (the driver's `history` and the signer's two reads
/// call it). 0.54.0 (the floor) and 0.72.0 (the last release before the change) give today's; 0.73.0 and later give `--positions`
/// right after `log`; a version that could not be read gets today's, and nothing is retried with the other form.
#[test]
fn the_arguments_of_log_carry_positions_from_0_73_0_on_and_not_before_and_not_when_the_version_is_unknown()
 {
    use inklkunn_prikk::{FIRST_POSITIONS, log_arguments};
    let today = [
        "log",
        "--ref",
        "heads/main",
        "--limit",
        "7",
        "--format",
        "json",
    ];
    let with = [
        "log",
        "--positions",
        "--ref",
        "heads/main",
        "--limit",
        "7",
        "--format",
        "json",
    ];
    assert_eq!(FIRST_POSITIONS, (0, 73, 0));
    for (version, expected) in [
        (Some((0, 54, 0)), &today[..]),
        (Some((0, 72, 0)), &today[..]),
        (Some((0, 72, 9)), &today[..]),
        (Some((0, 73, 0)), &with[..]),
        (Some((0, 80, 1)), &with[..]),
        (Some((1, 0, 0)), &with[..]),
        (None, &today[..]),
    ] {
        assert_eq!(
            log_arguments("heads/main", "7", version),
            expected,
            "{version:?}"
        );
    }
}

/// **Prikk's own documents read as they should:** the two `log-report-v1` documents (`--positions`) are read into `History` with every
/// block (three entries at one block for the reopened one: made, closed, reopened), and the `log-report-v2` document of plain `log` is
/// refused as an unsupported schema, by name.
#[test]
fn prikks_positions_documents_are_read_and_its_plain_log_document_is_refused_by_schema() {
    use inklkunn_prikk::{History, parse_report, schema};
    for (name, blocks) in [("bob-positions.json", 5), ("reopened-positions.json", 3)] {
        let bytes = fs::read(log_document(name)).unwrap();
        let history: History = parse_report("log", &bytes, schema::LOG_REPORT).unwrap();
        assert_eq!(history.blocks.len(), blocks, "{name}");
    }
    let bytes = fs::read(log_document("bob-history.json")).unwrap();
    let refused = parse_report::<History>("log", &bytes, schema::LOG_REPORT);
    assert!(
        matches!(&refused, Err(StorageError::UnsupportedSchema { found, .. }) if found == "log-report-v2"),
        "{refused:?}"
    );
}

/// A stand-in prikk of `version` whose `log` answers as prikk 0.73.0 will: without `--positions` the v2 document, with it the v1
/// one; on an older `version` the flag is unknown (exit 2) and plain `log` is the v1 document.
fn log_shim(dir: &Path, name: &str, version: &str, positions_known: bool) -> PathBuf {
    let v1 = log_document("bob-positions.json");
    let v2 = log_document("bob-history.json");
    let positions = if positions_known {
        format!("cat '{}'", v1.display())
    } else {
        "echo 'error: unknown argument --positions' >&2; exit 2".to_owned()
    };
    let plain = if positions_known {
        format!("cat '{}'", v2.display())
    } else {
        format!("cat '{}'", v1.display())
    };
    shim_named(
        dir,
        name,
        &format!(
            "case \"$1\" in\n  --version) echo 'prikk {version}' ;;\n  log) case \"$2\" in --positions) {positions} ;; *) {plain} ;; esac ;;\nesac"
        ),
    )
}

/// **A prikk that says it is 0.73.0 is asked for the positions and its `log-report-v1` answer is read** (`history`); a prikk of 0.72.0
/// is asked as before and plain `log` is read. **Mutation:** the flag never added: on the 0.73.0 stand-in the read gets the v2
/// document and is refused as an unsupported schema, and this test fails.
#[test]
fn the_driver_asks_a_0_73_0_prikk_for_the_positions_and_a_0_72_0_one_as_before() {
    let tmp = TempDir::new("log-positions");
    let repo = tmp.0.join("repo");
    fs::create_dir_all(repo.join(".prikk")).unwrap();
    for (name, version, positions_known) in [
        ("prikk-new", "0.73.0", true),
        ("prikk-old", "0.72.0", false),
    ] {
        let fake = log_shim(&tmp.0, name, version, positions_known);
        let d = open_shim(&fake).expect("open");
        let history = retry(|| d.history(&repo, &Point::View("heads/main".into()), Some(5)))
            .unwrap_or_else(|e| panic!("{version}: {e:?}"));
        assert_eq!(history.schema_version, "log-report-v1", "{version}");
        assert_eq!(history.blocks.len(), 5, "{version}");
    }
}
