#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;

use inklkunn_store::{DisplayName, NewWiki, Slug, WikiRecord};

use super::*;

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir(tag: &str) -> Dir {
    let p = std::env::temp_dir().join(format!("inklkunn-health-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    Dir(p)
}

/// A `prikk` that says `version` and nothing else.
fn prikk_saying(dir: &Path, version: &str) -> OsString {
    let path = dir.join("prikk");
    std::fs::write(&path, format!("#!/bin/sh\necho 'prikk {version}'\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path.into_os_string()
}

fn wiki(slug: &str) -> WikiRecord {
    WikiRecord::from_new(
        WikiId::new(),
        NewWiki::new(Slug::new(slug).unwrap(), DisplayName::new(slug).unwrap()),
        0,
    )
    .unwrap()
}

type Lines = Arc<Mutex<Vec<String>>>;

fn checks(
    wikis: Option<Vec<WikiRecord>>,
    prikk: OsString,
    key_dir: Option<PathBuf>,
) -> (ServerChecks, Lines) {
    let lines: Lines = Arc::new(Mutex::new(Vec::new()));
    let into = lines.clone();
    let log: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(move |line: &str| {
        into.lock().unwrap().push(line.to_owned());
    });
    let listed: Wikis = Arc::new(move || wikis.clone());
    (ServerChecks::new(listed, prikk, key_dir, log), lines)
}

fn record(keys: &Path, wiki: &WikiRecord) {
    std::fs::create_dir_all(keys).unwrap();
    std::fs::write(keys.join(format!("{}{KEY_SUFFIX}", wiki.id)), b"{}").unwrap();
}

/// Each check, one at a time: the store, prikk at the floor, the key records.
#[test]
fn each_check_finds_its_own_failure_and_only_that() {
    let tmp = dir("each");
    let keys = tmp.0.join("keys");
    let w = wiki("handbook");
    record(&keys, &w);
    let prikk = prikk_saying(&tmp.0, "0.59.0");
    let (healthy, _) = checks(Some(vec![w.clone()]), prikk.clone(), Some(keys.clone()));
    assert_eq!(healthy.run(), Report::HEALTHY);
    // The store does not answer.
    let (no_store, _) = checks(None, prikk.clone(), Some(keys.clone()));
    assert_eq!(
        no_store.run(),
        Report {
            store: false,
            prikk: true,
            keys: true
        }
    );
    // prikk is older than the floor, and prikk is not there at all.
    let (old, _) = checks(
        Some(vec![w.clone()]),
        prikk_saying(&tmp.0, "0.53.9"),
        Some(keys.clone()),
    );
    assert!(!old.run().prikk);
    let (absent, _) = checks(
        Some(vec![w.clone()]),
        tmp.0.join("no-prikk").into_os_string(),
        Some(keys.clone()),
    );
    let report = absent.run();
    assert!(!report.prikk && report.store && report.keys, "{report:?}");
    // The floor itself is enough.
    let (floor, _) = checks(
        Some(vec![w.clone()]),
        prikk_saying(&tmp.0, "0.54.0"),
        Some(keys),
    );
    assert!(floor.run().prikk);
    // A key record missing.
    let (missing, _) = checks(Some(vec![w]), prikk, Some(tmp.0.join("empty-keys")));
    assert_eq!(
        missing.run(),
        Report {
            store: true,
            prikk: true,
            keys: false
        }
    );
}

/// A server that cannot sign has no key store to ask: nothing about keys is `degraded`.
#[test]
fn a_server_without_the_means_to_sign_asks_nothing_about_keys() {
    let tmp = dir("nosigner");
    let (no_keys, lines) = checks(
        Some(vec![wiki("handbook")]),
        prikk_saying(&tmp.0, "0.59.0"),
        None,
    );
    assert_eq!(no_keys.run(), Report::HEALTHY);
    assert!(lines.lock().unwrap().is_empty());
}

/// The operator is told which wiki, once, with the operator's sentence; and again when the records were back and are gone again.
#[test]
fn a_missing_key_store_is_said_to_the_operator_once_per_wiki_until_it_is_back() {
    let tmp = dir("said");
    let keys = tmp.0.join("keys");
    let (one, other) = (wiki("handbook"), wiki("notes"));
    record(&keys, &other);
    let (checks, lines) = checks(
        Some(vec![one.clone(), other]),
        prikk_saying(&tmp.0, "0.59.0"),
        Some(keys.clone()),
    );
    for _ in 0..3 {
        assert!(!checks.run().keys);
    }
    let said = lines.lock().unwrap().clone();
    assert_eq!(said.len(), 1, "{said:?}");
    let line = said.first().unwrap();
    assert!(
        line.contains("event=keys.missing")
            && line.contains(&format!("wiki={}", one.id))
            && line.contains("restore the key directory from a backup (KEYS.md)")
            && line.contains("re-keying is not available yet"),
        "{line}"
    );
    // No slug, no path of the key directory.
    assert!(
        !line.contains("handbook") && !line.contains(keys.to_str().unwrap()),
        "{line}"
    );
    // Back, then gone again: said again.
    record(&keys, &one);
    assert!(checks.run().keys);
    std::fs::remove_file(keys.join(format!("{}{KEY_SUFFIX}", one.id))).unwrap();
    assert!(!checks.run().keys);
    assert_eq!(lines.lock().unwrap().len(), 2);
}

#[test]
fn a_key_record_is_a_file_named_for_the_wiki_and_a_directory_of_that_name_is_not_one() {
    let tmp = dir("present");
    let w = wiki("handbook");
    assert!(!key_record_present(&tmp.0.join("not-there"), &w.id));
    std::fs::create_dir_all(tmp.0.join(format!("{}{KEY_SUFFIX}", w.id))).unwrap();
    assert!(!key_record_present(&tmp.0, &w.id));
}
