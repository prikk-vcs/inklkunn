#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::HashMap;
use std::path::PathBuf;

use inklkunn_store::record::{Verification, VerificationState};
use inklkunn_store::{
    ActStore, DisplayName, NewWiki, RecoveryFlag, RecoveryReason, Slug, SqliteStore, WikiRecord,
    WikiStore,
};

use super::*;
use crate::backup::archive::KEY_SUFFIX;

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A deployment of a store and nothing else: its directories, its settings and the wikis made in it. No prikk is run.
struct Deployment {
    tmp: Dir,
    settings: Settings,
    wikis: Vec<WikiRecord>,
}

impl Deployment {
    fn new(tag: &str, slugs: &[&str]) -> Deployment {
        let tmp =
            Dir(std::env::temp_dir().join(format!("inklkunn-status-{}-{tag}", std::process::id())));
        let _ = std::fs::remove_dir_all(&tmp.0);
        let data_dir = tmp.0.join("data");
        std::fs::create_dir_all(&data_dir).unwrap();
        let settings = Settings {
            key_dir: data_dir.join("keys"),
            data_dir,
            secret_file: tmp.0.join("secret"),
            seed_dir: tmp.0.join("seeds"),
            prikk: OsString::from("prikk"),
            dev_unconfined: true,
        };
        let store = SqliteStore::open(&settings.store_path()).unwrap();
        let wikis: Vec<WikiRecord> = slugs
            .iter()
            .map(|slug| {
                store
                    .create(NewWiki::new(
                        Slug::new(slug).unwrap(),
                        DisplayName::new(slug).unwrap(),
                    ))
                    .unwrap()
            })
            .collect();
        drop(store);
        Deployment {
            tmp,
            settings,
            wikis,
        }
    }

    /// The `n`th wiki made.
    fn wiki(&self, n: usize) -> &WikiRecord {
        self.wikis.get(n).unwrap()
    }

    fn store(&self) -> SqliteStore {
        SqliteStore::open(&self.settings.store_path()).unwrap()
    }

    fn give_keys(&self, wiki: &WikiRecord) {
        std::fs::create_dir_all(&self.settings.key_dir).unwrap();
        std::fs::write(
            self.settings
                .key_dir
                .join(format!("{}{KEY_SUFFIX}", wiki.id)),
            b"{}",
        )
        .unwrap();
    }

    fn give_marker(&self, wiki: &WikiRecord, text: &str) {
        let repo = RootLayout::new(self.settings.wikis_root()).repo_dir(&wiki.id);
        std::fs::create_dir_all(repo.join(".prikk")).unwrap();
        std::fs::write(repo.join(".prikk").join("FORMAT"), text).unwrap();
    }

    fn status_file(&self, written_at: i64) {
        let snapshot = file::Snapshot {
            format: file::FORMAT.to_owned(),
            written_at,
            pid: 77,
            counters: file::Counters {
                admissions: 11,
                refusals: file::Refusals {
                    busy: 2,
                    too_large: 1,
                },
                acceptances: 5,
                builder_queue: 1,
                prikk_calls: 99,
            },
            building: vec![self.wikis.first().unwrap().id.as_str().to_owned()],
        };
        file::write(&self.settings.data_dir, &snapshot).unwrap();
    }

    fn report(&self, now: i64) -> String {
        let mut out = Vec::new();
        report(&self.settings, now, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }
}

/// The lines of one wiki's section.
fn section<'a>(report: &'a str, slug: &str) -> Vec<&'a str> {
    let mut lines = report
        .lines()
        .skip_while(|l| !l.starts_with(&format!("wiki {slug} (")));
    let mut out = vec![lines.next().unwrap()];
    out.extend(lines.take_while(|l| l.starts_with("  ")));
    out
}

/// Criterion 6: a flagged wiki is named with why, a missing key store with its sentence, and a wiki as it should be says so.
#[test]
fn each_wiki_is_listed_with_its_format_state_flag_index_and_keys() {
    let d = Deployment::new("wikis", &["handbook", "notes", "lost"]);
    let [handbook, notes, lost] = [d.wiki(0), d.wiki(1), d.wiki(2)];
    for w in [handbook, notes] {
        d.give_keys(w);
        d.give_marker(w, "8\n");
    }
    d.give_marker(lost, "garbage");
    let store = d.store();
    store
        .set_verification(
            &handbook.id,
            Verification {
                state: VerificationState::Verified,
                at: Some(1),
            },
        )
        .unwrap();
    store
        .set_verification(
            &notes.id,
            Verification {
                state: VerificationState::Failed,
                at: Some(1),
            },
        )
        .unwrap();
    assert!(
        store
            .set_recovery_flag(&RecoveryFlag {
                wiki: lost.id.clone(),
                reason: RecoveryReason::Queued,
                act: None,
                since: 5,
            })
            .unwrap()
    );
    drop(store);
    let text = d.report(1_000);
    let ok = section(&text, "handbook");
    assert!(
        ok.iter()
            .any(|l| l.contains("prikk format: 8 (the repository's marker)")),
        "{ok:?}"
    );
    assert!(ok.contains(&"  verification: verified"), "{ok:?}");
    assert!(ok.contains(&"  flagged: no"), "{ok:?}");
    assert!(ok.contains(&"  key records: present"), "{ok:?}");
    // A wiki whose last check failed is flagged, and says what to read.
    let failed = section(&text, "notes");
    assert!(failed.contains(&"  verification: failed"), "{failed:?}");
    assert!(
        failed
            .iter()
            .any(|l| l.starts_with("  flagged: yes: the last check failed")
                && l.contains("RECOVERY.md")),
        "{failed:?}"
    );
    // A wiki flagged for recovery says why, in RECOVERY.md's words, and what to run.
    let flagged = section(&text, "lost");
    assert!(
        flagged.iter().any(|l| l
            .starts_with("  flagged: yes: needs recovery: a change was committed and not sealed")
            && l.contains("`inklkunn wiki recover lost --plan`")),
        "{flagged:?}"
    );
    // A marker that is not a number is said, and not read as one.
    assert!(
        flagged
            .iter()
            .any(|l| l.contains("the repository's marker is not a format number")),
        "{flagged:?}"
    );
}

/// The missing key store's sentence, word for word, in `status`.
#[test]
fn a_wiki_whose_key_records_are_missing_says_exactly_that() {
    let d = Deployment::new("keys", &["handbook"]);
    let text = d.report(1_000);
    assert!(
        section(&text, "handbook").contains(
            &"  key records: MISSING. the key records of wiki handbook are missing: restore the key directory from a backup (KEYS.md); re-keying is not available yet"
        ),
        "{text}"
    );
    assert_eq!(
        keys_missing_sentence("x"),
        "the key records of wiki x are missing: restore the key directory from a backup (KEYS.md); re-keying is not available yet"
    );
}

/// The counters, from the status file, with their age; and the queue per wiki.
#[test]
fn the_counters_come_from_the_status_file_with_their_age_and_name_the_wikis_queued() {
    let d = Deployment::new("counters", &["handbook", "notes"]);
    d.status_file(990);
    let text = d.report(1_000);
    assert!(
        text.contains("server: counters written 10 s ago by process 77"),
        "{text}"
    );
    assert!(
        text.contains(
            "admissions 11; refusals: busy 2, too large 1; acceptances 5; builder queue 1; prikk calls 99"
        ),
        "{text}"
    );
    assert!(
        section(&text, "handbook")
            .contains(&"  writes index: queued or being built in the background"),
        "{text}"
    );
    assert!(
        section(&text, "notes").contains(&"  writes index: nothing queued"),
        "{text}"
    );
}

/// A status file older than a minute says that the server may not be running, and no count is shown as current.
#[test]
fn a_stale_status_file_says_the_server_may_not_be_running_and_shows_no_count_as_current() {
    let d = Deployment::new("stale", &["handbook"]);
    d.status_file(100);
    for now in [161, 1_000, 100_000] {
        let text = d.report(now);
        assert!(text.contains("the server may not be running"), "{text}");
        assert!(text.contains("no counters shown as current"), "{text}");
        for count in [
            "admissions 11",
            "prikk calls 99",
            "acceptances 5",
            "process 77",
        ] {
            assert!(!text.contains(count), "{count} shown as current: {text}");
        }
        // Nothing is known of the queue, and it is said so, not that there is none.
        assert!(
            section(&text, "handbook").contains(&"  writes index: not known (no current counters)"),
            "{text}"
        );
    }
    // The minute itself is still current.
    assert!(d.report(160).contains("counters written 60 s ago"));
}

#[test]
fn no_status_file_and_a_file_that_is_not_one_are_each_said() {
    let d = Deployment::new("nofile", &["handbook"]);
    let text = d.report(1_000);
    assert!(
        text.contains("server: no counters. The server is not running"),
        "{text}"
    );
    std::fs::write(d.settings.data_dir.join(file::FILE), b"{\"x\":1}").unwrap();
    let text = d.report(1_000);
    assert!(
        text.contains("is not a status file of this version; no count is shown as current"),
        "{text}"
    );
}

/// `status` reads while a server runs and changes nothing: the store file is the same bytes, no lock file or lease is made, and no
/// repository is touched.
#[test]
fn the_report_changes_nothing_and_takes_no_lease() {
    let d = Deployment::new("readonly", &["handbook"]);
    d.give_keys(d.wiki(0));
    d.give_marker(d.wiki(0), "8\n");
    let before: Vec<(PathBuf, Vec<u8>)> = walk(&d.tmp.0);
    let layout = RootLayout::new(d.settings.wikis_root());
    assert!(!layout.lock_file(&d.wiki(0).id).exists());
    let _ = d.report(1_000);
    let _ = d.report(2_000);
    // Not a file made, not a byte changed: not even the `-wal` and `-shm` side files a read-only connection to a store in WAL mode
    // would make (owned by whoever ran the command, and so not the server's to open afterwards).
    assert_eq!(walk(&d.tmp.0), before, "no file made, none changed");
    assert!(
        !layout.lock_file(&d.wiki(0).id).exists(),
        "no lease is taken: not even the lock file is opened"
    );
}

/// A store a server has open (it has its `-wal` beside it) is read through that file, as the server reads it: what the server wrote
/// and has not yet moved into the store file is in the report, and the report writes nothing.
#[test]
fn a_store_a_server_has_open_is_read_through_its_wal() {
    let d = Deployment::new("running", &["handbook"]);
    let server = d.store();
    let made = server
        .create(NewWiki::new(
            Slug::new("written-while-running").unwrap(),
            DisplayName::new("Written while running").unwrap(),
        ))
        .unwrap();
    let wal = d.settings.data_dir.join("store.sqlite-wal");
    assert!(wal.exists(), "the open store has its wal");
    let before = std::fs::read(d.settings.store_path()).unwrap();
    let text = d.report(1_000);
    assert!(
        text.contains(&format!("wiki written-while-running ({})", made.id)),
        "{text}"
    );
    assert_eq!(std::fs::read(d.settings.store_path()).unwrap(), before);
    drop(server);
}

fn walk(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                out.push((path.clone(), std::fs::read(&path).unwrap()));
            }
        }
    }
    out.sort();
    out
}

/// The command: its words, its refusals and its exit codes.
#[test]
fn the_command_reports_and_refuses_what_it_cannot_read() {
    let d = Deployment::new("command", &["handbook"]);
    let env: HashMap<&str, OsString> = HashMap::from([
        (
            "INKLKUNN_DATA_DIR",
            d.settings.data_dir.clone().into_os_string(),
        ),
        (
            "INKLKUNN_SECRET_FILE",
            d.settings.secret_file.clone().into_os_string(),
        ),
    ]);
    let get = |k: &str| env.get(k).cloned();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = crate::cli::run(&["status".to_owned()], &get, 1_000, &mut out, &mut err);
    assert_eq!(status, 0, "{}", String::from_utf8_lossy(&err));
    assert!(String::from_utf8(out).unwrap().contains("wiki handbook ("));
    // A word it does not take.
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = crate::cli::run(
        &["status".to_owned(), "--all".to_owned()],
        &get,
        1_000,
        &mut out,
        &mut err,
    );
    assert_eq!(status, 2);
    assert!(String::from_utf8(err).unwrap().contains(USAGE));
    // No store: refused, and nothing is made.
    let empty = Deployment::new("nostore", &[]);
    std::fs::remove_file(empty.settings.store_path()).unwrap();
    let mut out = Vec::new();
    assert!(report(&empty.settings, 1, &mut out).is_err());
    assert!(!empty.settings.store_path().exists());
}

#[test]
fn the_marker_is_a_short_number_and_nothing_else_is_read_of_a_repository() {
    let dir = std::env::temp_dir().join(format!("inklkunn-status-marker-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(marker_of(&dir), Marker::Absent);
    std::fs::create_dir_all(dir.join(".prikk")).unwrap();
    for (text, expected) in [
        ("8\n", Marker::Number("8".to_owned())),
        ("12", Marker::Number("12".to_owned())),
        ("", Marker::Unreadable),
        ("8\r\n9", Marker::Unreadable),
        ("x", Marker::Unreadable),
        ("1234567890", Marker::Unreadable),
    ] {
        std::fs::write(dir.join(".prikk").join("FORMAT"), text).unwrap();
        assert_eq!(marker_of(&dir), expected, "{text:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_data_directory_a_restore_did_not_finish_is_refused_with_the_sentence_every_other_command_uses_and_nothing_else_is_read()
 {
    // The store is not where `status` looks: a restore killed while moving left `.restoring/` and (here) no store at all, which
    // `status` used to call *the store could not be read* (unable to open database file).
    let d = Deployment::new("unfinished", &["handbook"]);
    let staging = d.settings.data_dir.join(".restoring");
    std::fs::create_dir(&staging).unwrap();
    std::fs::write(
        staging.join("RESTORING"),
        br#"{"version":1,"data":[],"key_dir_whole":false,"key_files":[]}"#,
    )
    .unwrap();
    std::fs::remove_file(d.settings.store_path()).unwrap();
    let before = walk(&d.settings.data_dir);
    let env: HashMap<&str, OsString> = HashMap::from([
        (
            "INKLKUNN_DATA_DIR",
            d.settings.data_dir.clone().into_os_string(),
        ),
        (
            "INKLKUNN_SECRET_FILE",
            d.settings.secret_file.clone().into_os_string(),
        ),
    ]);
    let get = |k: &str| env.get(k).cloned();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = crate::cli::run(&["status".to_owned()], &get, 1_000, &mut out, &mut err);
    let err = String::from_utf8(err).unwrap();
    assert_eq!(status, 1, "{err}");
    assert!(
        err.contains("a restore did not finish: run `inklkunn restore` again"),
        "{err}"
    );
    assert!(!err.contains("could not be read"), "{err}");
    assert!(out.is_empty(), "nothing is reported");
    // The same sentence `backup` and `serve` use.
    assert_eq!(
        crate::restore::refuse_unfinished(&d.settings.data_dir).unwrap_err(),
        err.trim_end().strip_prefix("inklkunn: ").unwrap()
    );
    // And it changed nothing, the staging included.
    assert_eq!(walk(&d.settings.data_dir), before);

    // A restore whose marker says everything was moved is a finished one: `status` reads the store and leaves the staging be.
    let finished = Deployment::new("finished", &["handbook"]);
    let staging = finished.settings.data_dir.join(".restoring");
    std::fs::create_dir(&staging).unwrap();
    std::fs::write(
        staging.join("RESTORING"),
        br#"{"version":1,"data":[],"key_dir_whole":false,"key_files":[],"complete":true}"#,
    )
    .unwrap();
    let mut out = Vec::new();
    report(&finished.settings, 1, &mut out).unwrap();
    assert!(String::from_utf8(out).unwrap().contains("wiki handbook ("));
    assert!(staging.exists(), "`status` removes nothing");
}
