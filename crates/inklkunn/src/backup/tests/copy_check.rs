#![allow(clippy::expect_used, clippy::unwrap_used)]
//! What the backup's copy check ([`check_copy`]) makes of what prikk's `verify` says about a staged repository, against a
//! storage that is a double (no prikk is needed, so these run in both test runs). The check is also the restore's.

use inklkunn_prikk::storage::{
    Change, Diff, FileMeta, History, Materialized, Stage, Tree, Verdict, Verification, Views,
};
use inklkunn_prikk::{ExtractBounds, Result as StorageResult};

use super::*;

/// A storage that answers `verify` with the report it was given, and `history` with an empty one.
struct Says(Verification);

fn nope<T>(verb: &'static str) -> StorageResult<T> {
    Err(StorageError::Driver {
        verb,
        detail: "not in this double".to_owned(),
    })
}

impl Storage for Says {
    fn views(&self, _: &Path) -> StorageResult<Views> {
        nope("branch")
    }
    fn all_views(&self, _: &Path) -> StorageResult<Views> {
        nope("branch")
    }
    fn tree(&self, _: &Path, _: &Point, _: Option<&str>) -> StorageResult<Tree> {
        nope("tree")
    }
    fn stat(&self, _: &Path, _: &Point, _: &str) -> StorageResult<FileMeta> {
        nope("cat")
    }
    fn read(&self, _: &Path, _: &Point, _: &str, _: u64) -> StorageResult<Vec<u8>> {
        nope("cat")
    }
    fn history(&self, _: &Path, _: &Point, _: Option<u64>) -> StorageResult<History> {
        Ok(History {
            schema_version: "log-report-v1".to_owned(),
            view: "heads/main".to_owned(),
            blocks: Vec::new(),
        })
    }
    fn change(&self, _: &Path, _: &str) -> StorageResult<Change> {
        nope("show")
    }
    fn diff(&self, _: &Path, _: &Point, _: &Point, _: &[&str]) -> StorageResult<Diff> {
        nope("diff")
    }
    fn plan(&self, _: &Path, _: &Point) -> StorageResult<Materialized> {
        nope("extract")
    }
    fn materialize(
        &self,
        _: &Path,
        _: &Point,
        _: &Path,
        _: &str,
        _: ExtractBounds,
    ) -> StorageResult<Materialized> {
        nope("extract")
    }
    fn verify(&self, _: &Path) -> StorageResult<Verification> {
        Ok(self.0.clone())
    }
}

/// A report whose verdict is `ok` with the failed conditions named by `failed` (ids), and `received_unadopted` as given.
fn report(
    ok: bool,
    failed: &[&str],
    received_unadopted: Option<serde_json::Value>,
) -> Verification {
    Verification {
        schema_version: "verify-report-v1".to_owned(),
        failed_objects: None,
        received_unadopted,
        publication_trust_issues: None,
        verdict: Verdict {
            ok,
            failed_conditions: failed
                .iter()
                .map(|id| serde_json::json!({ "id": id }))
                .collect(),
        },
        stages: vec![Stage {
            stage: "objects".to_owned(),
            status: "evaluated".to_owned(),
            message: None,
            blocked_by: None,
        }],
    }
}

fn check(report: Verification) -> CopyCheck {
    check_copy(&Says(report), Path::new("/nowhere"), "heads/main")
}

/// The conditions a failed check names; any other result is a failure of the test.
fn failed(result: CopyCheck) -> Vec<String> {
    match result {
        CopyCheck::Failed { conditions, .. } => conditions,
        CopyCheck::Passed { .. } => panic!("the copy passed"),
        CopyCheck::Unrun(why) => panic!("the check did not run: {why}"),
    }
}

#[test]
fn a_copy_that_verifies_but_holds_received_history_that_is_not_verified_fails_and_says_so() {
    // T-6 (2). prikk 0.60.0 passes the verdict for received history signed by a key the repository has not adopted and
    // lists it in `received_unadopted[]`: the copy is not verified, and the condition is named.
    let listed = serde_json::json!([{ "code": "PRIKK-TRUST-RECEIVED-UNADOPTED" }]);
    assert_eq!(
        failed(check(report(true, &[], Some(listed)))),
        ["received-history-not-verified"]
    );
    // A value that is not a list fails closed the same way: nothing unreadable is taken for "none".
    for odd in [
        serde_json::json!("none"),
        serde_json::json!(null),
        serde_json::json!({}),
        serde_json::json!(0),
    ] {
        assert_eq!(
            failed(check(report(true, &[], Some(odd.clone())))),
            ["received-history-not-verified"],
            "{odd}"
        );
    }
}

#[test]
fn a_copy_that_fails_for_another_reason_too_names_the_received_history_as_well_once() {
    // T-7 (a). The word is there whenever the report lists received history that is not verified, not only when the verdict
    // passes: a copy whose verdict also fails lists both, and the word is said once.
    let listed = serde_json::json!([{ "code": "PRIKK-TRUST-RECEIVED-UNADOPTED" }]);
    assert_eq!(
        failed(check(report(
            false,
            &["publication-trust"],
            Some(listed.clone())
        ))),
        ["publication-trust", "received-history-not-verified"]
    );
    // A failing verdict that names nothing, with received history: the history is the word, not "verdict-failed".
    assert_eq!(
        failed(check(report(false, &[], Some(listed.clone())))),
        ["received-history-not-verified"]
    );
    // A condition prikk itself names with the same word does not make it twice.
    assert_eq!(
        failed(check(report(
            false,
            &["received-history-not-verified"],
            Some(listed)
        ))),
        ["received-history-not-verified"]
    );
}

#[test]
fn a_copy_with_an_empty_list_or_none_at_all_passes() {
    for listed in [None, Some(serde_json::json!([]))] {
        assert!(
            matches!(
                check(report(true, &[], listed.clone())),
                CopyCheck::Passed { .. }
            ),
            "{listed:?}"
        );
    }
}

#[test]
fn a_copy_whose_verdict_fails_names_its_own_conditions() {
    assert_eq!(
        failed(check(report(false, &["publication-trust"], None))),
        ["publication-trust"]
    );
    // A failing verdict that names nothing is still a failure with a word.
    assert_eq!(failed(check(report(false, &[], None))), ["verdict-failed"]);
}
