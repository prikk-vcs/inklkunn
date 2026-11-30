//! Received history signed by a key the repository has not adopted, against the real prikk on `PATH` (maintenance M70,
//! ledger PK-54 (c)).
//!
//! Up to prikk 0.59.0, `prikk verify` fails such a repository (exit 1, the verdict fails by `publication-trust`). From
//! 0.60.0 it exits 0 with a passing verdict and lists the finding in `received_unadopted[]`. **The same repository is not a
//! verified one on either**: the driver's report says so through [`Verification::all_verified`], and a repository with no
//! received history is verified on both. The test runs on whichever prikk is first on `PATH` and asserts what holds on every
//! one; the measured reports of the two families are in the driver's unit tests.
#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "support/prikk_probes.rs"]
mod prikk_probes;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use inklkunn_prikk::{Admission, PrikkCli, Sandbox, Storage};

struct Tmp(PathBuf);

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `prikk <args>` in `dir`, with its own home so no key of the machine is touched.
fn prikk(prikk: &Path, home: &Path, dir: &Path, args: &[&str]) {
    let out = Command::new(prikk)
        .args(args)
        .current_dir(dir)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("cfg"))
        .output()
        .expect("prikk runs");
    assert!(out.status.success(), "{args:?}: {out:?}");
}

#[test]
fn history_received_from_an_unadopted_key_is_never_a_verified_repository_on_any_prikk() {
    let Some(binary) = prikk_probes::prikk_first() else {
        return;
    };
    let tmp = Tmp(std::env::temp_dir().join(format!(
        "inklkunn-received-unadopted-{}",
        std::process::id()
    )));
    let _ = std::fs::remove_dir_all(&tmp.0);
    let (home_a, home_b, a, b) = (
        tmp.0.join("home-a"),
        tmp.0.join("home-b"),
        tmp.0.join("a"),
        tmp.0.join("b"),
    );
    for dir in [&home_a, &home_b, &a, &b] {
        std::fs::create_dir_all(dir).unwrap();
    }
    // Two repositories with their own keys; A seals one block and B receives it as an untrusted `remotes/` ref.
    prikk(&binary, &home_a, &a, &["setup", a.to_str().unwrap()]);
    prikk(&binary, &home_b, &b, &["setup", b.to_str().unwrap()]);
    std::fs::write(a.join("f.txt"), "hello\n").unwrap();
    prikk(&binary, &home_a, &a, &["commit", "-m", "first"]);
    prikk(&binary, &home_a, &a, &["seal", "--allow-no-audit"]);
    let bundle = tmp.0.join("bundle.pb");
    prikk(
        &binary,
        &home_a,
        &a,
        &[
            "bundle",
            "export",
            "--ref",
            "heads/main",
            "--output",
            bundle.to_str().unwrap(),
        ],
    );
    let driver = PrikkCli::open(
        binary.as_os_str().to_owned(),
        Sandbox::Unconfined,
        Admission::new(1 << 30, 64 << 20, Duration::from_millis(200)),
    )
    .expect("a prikk at the floor");
    // Control: B before it receives anything verifies, whole.
    let before = driver.verify(&b).expect("a verdict");
    assert!(before.verdict.ok && before.all_verified(), "{before:?}");
    assert!(!before.received_history_is_unverified());
    prikk(
        &binary,
        &home_b,
        &b,
        &["bundle", "import", "--input", bundle.to_str().unwrap()],
    );
    // After: whatever the prikk says of its verdict (a failing one up to 0.59.0, a passing one from 0.60.0), the
    // repository is not verified, and from 0.60.0 the reason is the finding it lists.
    let after = driver.verify(&b).expect("a verdict");
    assert!(!after.all_verified(), "{after:?}");
    if after.verdict.ok {
        assert!(after.received_history_is_unverified(), "{after:?}");
    }
}
