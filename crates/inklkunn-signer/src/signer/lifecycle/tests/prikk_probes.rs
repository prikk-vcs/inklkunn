//! Every question this crate's unit tests ask of the prikk on `PATH` (maintenance M39).
//!
//! A test reaches a prikk capability only through this module. What is public here returns a binary and prints the
//! **guarded line** itself when it returns none (the with-prikk run in CI fails on every skip line the guard names,
//! `WITH_PRIKK_GUARDED` in `tools/floor-check`, among them `skipping: prikk 0.57.0 or newer not found`,
//! `skipping: no prikk older than 0.57.0 (and at the floor) found` and `skipping: prikk not on PATH`), or asserts and returns nothing. What decides is private: no test can branch on it. The workspace check
//! `tools/floor-check/tests/guarded_skips.rs` reads this file: a probe is found by its definition here, a call of one
//! outside this module fails it, and a public function that can return none without printing fails it.
use std::path::{Path, PathBuf};
use std::process::Command;

/// The first `prikk` on `PATH` (any directory, not only the first) that reports 0.57.0 or newer.
fn real_prikk_at_least_057() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join("prikk"))
        .filter(|c| c.is_file())
        .find(|c| inklkunn_prikk::probe_version(c.as_os_str()).is_some_and(|v| v >= (0, 57, 0)))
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

/// The first prikk 0.57.0 or newer on `PATH`, wherever it stands (the host's, when the gate runs with the floor
/// first): the tests of what 0.57.0 reports (`verify --format json`'s `block_seals`, ledger PK-39). With none it prints
/// the line CI fails on (maintenance M34).
pub fn prikk_057() -> Option<PathBuf> {
    let Some(found) = real_prikk_at_least_057() else {
        println!("skipping: prikk 0.57.0 or newer not found");
        return None;
    };
    Some(found)
}

/// The first prikk 0.65.0 or newer on `PATH`, wherever it stands: the tests of what 0.65.0 refuses before its first write (a
/// write that names a closed ref; maintenance M0-28). With none it prints the line CI fails on.
pub fn prikk_065() -> Option<PathBuf> {
    let found = std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|d| d.join("prikk"))
            .filter(|c| c.is_file())
            .find(|c| inklkunn_prikk::probe_version(c.as_os_str()).is_some_and(|v| v >= (0, 65, 0)))
    });
    let Some(found) = found else {
        println!("skipping: prikk 0.65.0 or newer not found");
        return None;
    };
    Some(found)
}

/// The **first** `prikk` on `PATH`, when it is older than 0.57.0 (CI's is the floor): the tests of what prikk did
/// before it reported `block_seals`. A first prikk that reports them prints the guarded line (CI fails on it: the
/// floor must be first), and the subject runs on the 0.57.0 side through [`prikk_057`] (maintenance M34).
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

/// Does `prikk` put `block_seals` in `verify --format json` of `repo` (0.57.0 and later, ledger PK-39)?
fn reports_block_seals(prikk: &Path, repo: &Path) -> bool {
    let o = Command::new(prikk)
        .args(["verify", "--format", "json"])
        .current_dir(repo)
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).contains("\"block_seals\"")
}

/// Asserts whether `prikk` reports `block_seals` in `repo`. The worlds assert it as they are made, so a world built over
/// the wrong prikk fails there rather than testing the other side.
pub fn assert_reports_block_seals(prikk: &Path, repo: &Path, expected: bool) {
    assert_eq!(reports_block_seals(prikk, repo), expected);
}

/// Makes an empty format 9 repository in `repo` where `prikk` can be asked for it (0.62.0 and later; 0.63.0 makes
/// format 10 unasked). An older prikk makes none here: its own `init` makes format 9 or an earlier one (M0-7).
pub fn init_as_format_9_where_it_can_be_asked(prikk: &std::path::Path, repo: &std::path::Path) {
    let version =
        inklkunn_prikk::probe_version(prikk.as_os_str()).expect("prikk's version is read");
    if version < (0, 62, 0) {
        return;
    }
    let out = std::process::Command::new(prikk)
        .args(["init", "--repository-format", "9"])
        .current_dir(repo)
        .output()
        .expect("prikk runs");
    assert!(out.status.success(), "{out:?}");
}

/// Asserts that the repository's format marker is a number below 10.
pub fn assert_marker_is_below_10(repo: &std::path::Path) {
    let marker = std::fs::read_to_string(repo.join(".prikk/FORMAT")).expect("a marker");
    let format: u64 = marker.trim().parse().expect("a number");
    assert!(format < 10, "format {format}");
}

/// Asserts what the signer made of `what` over a repository whose trust files were removed, by `prikk`: from 0.63.0
/// (format 10) prikk's sentence about the damaged chain, as damage and never as a plain refusal. An older prikk has no
/// such sentence, so none is asserted of it beyond that the words are not claimed.
pub fn assert_a_damaged_chain_is_said_by_this_prikk(
    prikk: &std::path::Path,
    what: &str,
    said: &Result<(), crate::SignerError>,
) {
    let version =
        inklkunn_prikk::probe_version(prikk.as_os_str()).expect("prikk's version is read");
    let shown = said
        .as_ref()
        .err()
        .map(ToString::to_string)
        .unwrap_or_default();
    if version < (0, 63, 0) {
        assert!(
            !shown.contains("the trust chain is damaged"),
            "{what}: {shown}"
        );
        return;
    }
    assert!(
        matches!(said, Err(crate::SignerError::TrustChainDamaged(why))
            if why.starts_with("integrity error: the trust chain is damaged (")),
        "{what} on {version:?}: {said:?}"
    );
    assert!(
        shown.starts_with("prikk says the repository is damaged: "),
        "{what}: {shown}"
    );
}

/// Does `prikk` refuse a key retirement the way inklkunn 0.7.0 makes one (maintenance P66-3: prikk 0.66.0 and later, or a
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
