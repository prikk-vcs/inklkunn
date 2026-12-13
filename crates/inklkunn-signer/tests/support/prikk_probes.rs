//! Every question these test crates ask of the prikk on `PATH` (maintenance M39).
//!
//! `acceptance_kill.rs`, `format_marker.rs` and `recover.rs` mount this file; a test reaches a prikk capability only
//! through it. What is public here returns a binary and prints the **guarded line** itself when it returns none (the
//! with-prikk run in CI fails on every skip line the guard names, `WITH_PRIKK_GUARDED` in `tools/floor-check`, among them
//! `skipping: prikk 0.57.0 or newer not found`, `skipping: prikk 0.66.0 or newer not found`, `skipping: no prikk older
//! than 0.57.0 (and at the floor) found` and `skipping: prikk not on PATH`). What decides is private: no test can branch on it. The workspace check
//! `tools/floor-check/tests/guarded_skips.rs` reads this file: a probe is found by its definition here, a call of one
//! outside this module fails it, and a public function that can return none without printing fails it.
// Each test crate uses some of these.
#![allow(dead_code)]

use std::path::PathBuf;

type Version = (u64, u64, u64);

/// The first `prikk` on `PATH` (in any directory) whose version satisfies `wanted`.
fn prikk_where(wanted: impl Fn(Version) -> bool) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join("prikk"))
        .filter(|c| c.is_file())
        .find(|c| inklkunn_prikk::probe_version(c.as_os_str()).is_some_and(&wanted))
}

/// The first `prikk` on `PATH`, in whatever version.
fn first_prikk_on_path() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join("prikk"))
        .find(|c| c.is_file())
}

/// The first `prikk` on `PATH`, in whatever version: the tests of what holds on any prikk. With none it prints the line
/// the shimmed run counts (`EXPECTED_SKIPS`).
pub fn prikk_first() -> Option<PathBuf> {
    let Some(first) = first_prikk_on_path() else {
        println!("skipping: prikk not on PATH");
        return None;
    };
    Some(first)
}

/// The first prikk 0.57.0 or newer on `PATH`, wherever it stands (maintenance M28). With none it prints the line CI
/// fails on.
pub fn prikk_057() -> Option<PathBuf> {
    let Some(found) = prikk_where(|v| v >= (0, 57, 0)) else {
        println!("skipping: prikk 0.57.0 or newer not found");
        return None;
    };
    Some(found)
}

/// The first prikk 0.66.0 or newer on `PATH`, wherever it stands (maintenance P66-4): the tests of what inklkunn does where
/// prikk writes nothing on history a removed key signed. With none it prints the line CI fails on.
pub fn prikk_066() -> Option<PathBuf> {
    let Some(found) = prikk_where(|v| v >= (0, 66, 0)) else {
        println!("skipping: prikk 0.66.0 or newer not found");
        return None;
    };
    Some(found)
}

/// The first prikk on `PATH`, in any directory, that is older than 0.57.0 and at the floor (0.54.0): for a test that
/// needs both sides on one machine. With none it prints the line CI fails on.
pub fn prikk_older_than_057() -> Option<PathBuf> {
    let Some(found) = prikk_where(|v| ((0, 54, 0)..(0, 57, 0)).contains(&v)) else {
        println!("skipping: no prikk older than 0.57.0 (and at the floor) found");
        return None;
    };
    Some(found)
}

/// Asserts what `prikk status --format json` (the binary `prikk`, run in `repo`) shows in the state a `seal` leaves that
/// published its block `tip` and stopped before it drained the queue (maintenance M51, ledger PK-44): up to 0.57.0 it
/// exits 1 with an integrity error; from 0.58.0 it exits 0, lists the one queued patch and says `queue.already_sealed`:
/// `tip`. Called wherever a test used to say that `status` refuses.
pub fn assert_status_json_shows_a_pending_cleanup(
    prikk: &std::path::Path,
    repo: &std::path::Path,
    tip: &str,
) {
    let version =
        inklkunn_prikk::probe_version(prikk.as_os_str()).expect("prikk's version is read");
    let out = std::process::Command::new(prikk)
        .args(["status", "--format", "json"])
        .current_dir(repo)
        .output()
        .expect("prikk runs");
    if version < (0, 58, 0) {
        assert!(
            !out.status.success(),
            "up to prikk 0.57.0 `status --format json` refuses in this state"
        );
    } else {
        assert!(out.status.success(), "{out:?}");
        let json: serde_json::Value = serde_json::from_slice(&out.stdout).expect("a JSON report");
        assert_eq!(
            json.pointer("/queue/already_sealed/block_id")
                .and_then(serde_json::Value::as_str),
            Some(tip)
        );
        assert_eq!(
            json.pointer("/queue/count")
                .and_then(serde_json::Value::as_u64),
            Some(1)
        );
    }
}

/// Asserts which format number a surface took from `prikk`'s answer to a `.prikk/FORMAT` holding `8` without its
/// newline (`named`; `None` is a marker that names no number): prikk 0.57.0 to 0.60.0 say `unsupported format version:
/// 8` (and read format 8, so it is a damaged marker that names 8), and from 0.61.0 on prikk says the marker is not a
/// well-formed one and names no number (W-1; measured on 0.61.0 and 0.62.0).
pub fn assert_8_without_its_newline_is_named_as(prikk: &std::path::Path, named: Option<u64>) {
    let version =
        inklkunn_prikk::probe_version(prikk.as_os_str()).expect("prikk's version is read");
    let expected = if version < (0, 61, 0) { Some(8) } else { None };
    assert_eq!(named, expected, "prikk {version:?}");
}

/// Asserts which format a repository made by `maker` (`prikk setup`) is, as a surface named it (`named`) when a prikk
/// older than 0.57.0 refused it: prikk 0.57.0 to 0.60.0 make format 8, 0.61.0 and 0.62.0 make format 9 (W-2), and from
/// 0.63.0 on prikk makes format 10 (M0-7).
pub fn assert_format_made_by(maker: &std::path::Path, named: u64) {
    let version =
        inklkunn_prikk::probe_version(maker.as_os_str()).expect("prikk's version is read");
    let expected = match version {
        v if v < (0, 61, 0) => 8,
        v if v < (0, 63, 0) => 9,
        _ => 10,
    };
    assert_eq!(named, expected, "a repository made by prikk {version:?}");
}

/// Asserts what `prikk verify --format json` (`verdict`, the parsed report) shows for a repository whose only finding is
/// received history signed by a key it has not adopted, **beside a retired key's publication-trust findings**: from
/// 0.60.0 on, publication trust fails (for the retired key alone) and the received history is listed apart in
/// `received_unadopted[]`; before 0.60.0 the received history is one more publication-trust finding and the field is
/// absent, so nothing is asserted there (T-4).
pub fn assert_verify_lists_received_history_apart(
    prikk: &std::path::Path,
    verdict: &serde_json::Value,
) {
    let version =
        inklkunn_prikk::probe_version(prikk.as_os_str()).expect("prikk's version is read");
    if version < (0, 60, 0) {
        return;
    }
    assert_eq!(
        verdict.pointer("/verdict/ok"),
        Some(&serde_json::Value::Bool(false)),
        "{verdict}"
    );
    let conditions: Vec<&str> = verdict
        .pointer("/verdict/failed_conditions")
        .and_then(serde_json::Value::as_array)
        .expect("a list of failed conditions")
        .iter()
        .filter_map(|c| c.get("id").and_then(serde_json::Value::as_str))
        .collect();
    assert_eq!(conditions, ["publication-trust"], "{verdict}");
    let listed = verdict
        .get("received_unadopted")
        .and_then(serde_json::Value::as_array)
        .expect("a list of received history");
    assert!(!listed.is_empty(), "{verdict}");
}

/// The **first** prikk on `PATH`, when it is older than 0.57.0 (CI's is the floor): the tests of the answer *no verb*.
/// A first prikk that has the verb prints the line CI fails on (the floor must be first), and the subject runs on the
/// 0.57.0 side through [`prikk_057`] instead.
pub fn prikk_floor() -> Option<PathBuf> {
    let Some(first) = first_prikk_on_path() else {
        println!("skipping: prikk not on PATH");
        return None;
    };
    if inklkunn_prikk::probe_version(first.as_os_str()).is_none_or(|v| v >= (0, 57, 0)) {
        println!("skipping: no prikk older than 0.57.0 (and at the floor) found");
        return None;
    }
    Some(first)
}

/// Asserts what an acceptance through core comes to over a **cut trust chain** in a wiki that the binary `prikk` made
/// (maintenance M0-9). From 0.63.0 (format 10, which anchors the chain) a read refuses before anything is written:
/// the repository is as it was and nothing is queued. Before it, prikk reads such a chain as an empty trust list,
/// `commit` accepts and `seal` refuses: the patch is queued and the wiki is flagged at once.
pub fn assert_an_acceptance_on_a_cut_chain_by_this_prikk(
    prikk: &std::path::Path,
    said: &Result<inklkunn_core::Accepted, inklkunn_core::AcceptFailure>,
    repository_unchanged: bool,
    queued: u64,
) {
    use inklkunn_core::AcceptFailure;
    let version =
        inklkunn_prikk::probe_version(prikk.as_os_str()).expect("prikk's version is read");
    if version < (0, 63, 0) {
        assert!(
            matches!(said, Err(AcceptFailure::Incomplete { flagged: true, .. })),
            "{version:?}: {said:?}"
        );
        assert!(
            !repository_unchanged && queued == 1,
            "{version:?}: {queued}"
        );
        return;
    }
    // The authorizer **reads the wiki's rules**, as the server's does (M0-17): a chain cut before the acceptance begins keeps
    // the rules from being read, and the acceptance is refused on that, as *the facts could not be read* and not as *not
    // allowed*: nothing is written and nothing is queued, and the repository's damage is known.
    if let Err(AcceptFailure::Proposal(inklkunn_core::proposal::ProposalError::FactsUnreadable {
        damaged,
    })) = said
    {
        assert!(*damaged, "{version:?}: not known to be damage");
        assert!(repository_unchanged, "{version:?}: something was written");
        assert_eq!(queued, 0, "{version:?}");
        return;
    }
    let said = match said {
        Err(AcceptFailure::Unavailable(why)) => why.as_str(),
        Err(AcceptFailure::Failed { word, detail, .. }) => {
            assert_eq!(*word, inklkunn_core::acceptance::words::UNAVAILABLE);
            detail.as_str()
        }
        other => panic!("{version:?}: {other:?}"),
    };
    assert!(said.contains("trust chain is damaged"), "{said}");
    assert!(repository_unchanged, "{version:?}: something was written");
    assert_eq!(queued, 0, "{version:?}");
}

/// What a person who proposes a change is told when the wiki's trust chain was lost or cut **and the server has read its
/// rules** (M0-17), by the prikk that made the wiki: from 0.63.0 (format 10) prikk refuses to read a damaged chain, so the
/// rules cannot be read and the answer is *the facts could not be read, and it is known damage*, never *not allowed*;
/// before it, a cut chain does not stop a read, and the proposal is made.
pub fn assert_a_proposal_after_a_cut_chain(
    prikk: &std::path::Path,
    said: &Result<(), inklkunn_core::proposal::ProposalError>,
) {
    use inklkunn_core::proposal::ProposalError;
    let version =
        inklkunn_prikk::probe_version(prikk.as_os_str()).expect("prikk's version is read");
    if version < (0, 63, 0) {
        assert!(said.is_ok(), "{version:?}: {said:?}");
    } else {
        assert!(
            matches!(said, Err(ProposalError::FactsUnreadable { damaged: true })),
            "{version:?}: {said:?}"
        );
    }
}

/// [`prikk_057`], as a prikk whose `init` makes a repository **below format 10** (maintenance M0-13): from 0.62.0 a
/// stand-in written into `dir` asks for format 9 (0.63.0 makes 10 unasked); an older one's own `init` is already below.
pub fn prikk_057_making_a_format_below_10(dir: &std::path::Path) -> Option<PathBuf> {
    let Some(prikk) = prikk_where(|v| v >= (0, 57, 0)) else {
        println!("skipping: prikk 0.57.0 or newer not found");
        return None;
    };
    let version =
        inklkunn_prikk::probe_version(prikk.as_os_str()).expect("prikk's version is read");
    let stand_in = dir.join("prikk");
    let real = prikk.display();
    // Before 0.62.0 there is no flag to ask with: the stand-in is then the same prikk.
    let asked = if version < (0, 62, 0) {
        String::new()
    } else {
        format!(
            "if [ \"$1\" = init ]; then shift; exec '{real}' init --repository-format 9 \"$@\"; fi\n"
        )
    };
    inklkunn_prikk::test_support::write_stand_in(
        &stand_in,
        &format!("#!/bin/sh\n{asked}exec '{real}' \"$@\"\n"),
    );
    Some(stand_in)
}

/// Asserts the word recovery stops with after a `commit` left a file out and the seal could not be confirmed
/// (maintenance M0-15): from 0.57.0 prikk's `doctor` reports the commit-index itself, and recovery stops on that; an
/// older `doctor` reports nothing, and the stop is inklkunn's own.
pub fn assert_the_stop_after_a_left_out_edit(prikk: &std::path::Path, stop: Option<&str>) {
    let version =
        inklkunn_prikk::probe_version(prikk.as_os_str()).expect("prikk's version is read");
    let word = if version < (0, 57, 0) {
        "sealed-worktree-differs"
    } else {
        "doctor-trouble"
    };
    assert_eq!(stop, Some(word), "{version:?}");
}

/// Asserts what became of the change when a `commit` leaves a file out (maintenance M0-24; the change time and the file's identity: prikk
/// 0.64.0's fix of the defect of 0.57.0 – 0.63.0 and before): **before 0.64.0** the edit is left out, the seal's `verify` does not
/// confirm it and the wiki is flagged (`flagged`); **from 0.64.0** the same steps record the whole change, `verify` confirms it and
/// nothing is flagged.
pub fn assert_a_left_out_edit_is_flagged_only_before_0_64_0(
    prikk: &std::path::Path,
    flagged: bool,
) {
    let version =
        inklkunn_prikk::probe_version(prikk.as_os_str()).expect("prikk's version is read");
    assert_eq!(flagged, version < (0, 64, 0), "{version:?}");
}

/// Asserts what prikk answers to a plain `branch switch heads/main` off a closed current branch that is behind it in a file both hold
/// (maintenance M0-8, M0-24): **before 0.64.0** it refuses (*in the way of its files*); **from 0.64.0** it switches and writes
/// `heads/main`'s files. `output` is the answer of the switch the sentence names first (M0-25); on a refusal the test goes on to the move-aside the sentence then names.
pub fn assert_a_plain_switch_off_a_closed_branch(
    prikk: &std::path::Path,
    output: &std::process::Output,
) {
    let version =
        inklkunn_prikk::probe_version(prikk.as_os_str()).expect("prikk's version is read");
    if version < (0, 64, 0) {
        assert!(
            !output.status.success()
                && String::from_utf8_lossy(&output.stderr).contains("in the way of its files"),
            "{version:?}: {output:?}"
        );
    } else {
        assert!(output.status.success(), "{version:?}: {output:?}");
    }
}

/// Asserts what a read that names no ref (`prikk log --limit 1`) answers while the repository's current branch is closed (maintenance
/// P67-1, ledger PK-61): **before 0.67.0** it refuses, saying the branch is closed and giving prikk's own advice (`prikk branch
/// switch`); **from 0.67.0** it reads the closed current branch and answers.
pub fn assert_a_bare_read_off_a_closed_current_branch(
    prikk: &std::path::Path,
    output: &std::process::Output,
) {
    let version =
        inklkunn_prikk::probe_version(prikk.as_os_str()).expect("prikk's version is read");
    let said = String::from_utf8_lossy(&output.stderr);
    if version < (0, 67, 0) {
        assert!(
            !output.status.success()
                && said.contains("which is closed")
                && said.contains("prikk branch switch"),
            "{version:?}: {said}"
        );
    } else {
        assert!(output.status.success(), "{version:?}: {said}");
    }
}

/// Asserts that inklkunn's answer `refused` (is an acceptance on another view, over a current branch closed outside inklkunn, refused
/// with the word of a history that takes no changes?) is the one `prikk`'s version calls for (maintenance P67-1, ledger PK-61):
/// **before 0.67.0** the acceptance is refused; **from 0.67.0** it is sealed, for the closed current branch is read and the view
/// written is another. The tests branch on the product's answer, and this ties that answer to the prikk they run.
pub fn assert_an_acceptance_over_a_closed_current_branch(prikk: &std::path::Path, refused: bool) {
    let version =
        inklkunn_prikk::probe_version(prikk.as_os_str()).expect("prikk's version is read");
    assert_eq!(
        refused,
        version < (0, 67, 0),
        "the answer of an acceptance on another view does not match prikk {version:?}"
    );
}

/// Asserts that the repository's format marker is a number below 10: the older, unanchored trust chain.
pub fn assert_marker_is_below_10(repo: &std::path::Path) {
    let marker = std::fs::read_to_string(repo.join(".prikk/FORMAT")).expect("a marker");
    let format: u64 = marker.trim().parse().expect("a number");
    assert!(format < 10, "format {format}");
}

/// Asserts that inklkunn's answer `refused` (does the signer refuse a key retirement here?) is the one `prikk`'s version
/// calls for (maintenance P66-3: prikk 0.66.0 and later, or a prikk whose version cannot be read). The tests of a
/// retirement branch on the product's answer, and this ties that answer to the prikk they run. **Transitional, deleted by
/// 0.8.0's floor move (P-3).**
pub fn assert_retirement_refusal_matches(prikk: &std::path::Path, refused: bool) {
    let running = inklkunn_prikk::probe_version(prikk.as_os_str());
    assert_eq!(
        refused,
        inklkunn_prikk::history_trust::refuses_removed_key_history(running),
        "the signer's answer on a key retirement does not match prikk {running:?}"
    );
}
