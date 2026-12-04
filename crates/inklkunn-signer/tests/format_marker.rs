//! A format marker prikk will not read, against real prikk binaries (maintenance M17, findings R-a and R-h).
//!
//! prikk 0.57.0 makes repositories in format 8 (`.prikk/FORMAT` holds `8` and a newline) and reads them; prikk 0.55.0
//! and 0.56.0 refuse them with `error: unsupported format version: 8`. The same words come from prikk 0.57.0 itself when
//! the marker is damaged (`8` without its newline, measured; from 0.61.0 prikk says the marker is not well formed
//! instead) or names a number nobody knows (`99`; format 9 is prikk 0.61.0's and format 10 is prikk 0.63.0's, which
//! older prikks are known not to read). The driver and the signer classify them with one classifier: a mismatch only where the running prikk is known not to read the format, a damaged
//! or unknown marker anywhere else. Each test finds its prikk binaries on `PATH` itself (any directory, not only the
//! first) and says so when the one it needs is not there.
#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "support/prikk_probes.rs"]
mod prikk_probes;

use std::path::{Path, PathBuf};
use std::time::Duration;

use inklkunn_prikk::{Admission, PrikkCli, Sandbox, Storage, StorageError};
use inklkunn_signer::{SignerError, Witnesses};
use inklkunn_store::{RootLayout, WikiId};

struct Tmp(PathBuf);

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A repository made by `maker` (`prikk setup`, with its own home so no key of the machine is touched).
struct Repo {
    _tmp: Tmp,
    root: RootLayout,
    wiki: WikiId,
    repo: PathBuf,
}

fn made_by(maker: &Path, tag: &str) -> Repo {
    let tmp =
        Tmp(std::env::temp_dir().join(format!("inklkunn-marker-{}-{tag}", std::process::id())));
    let _ = std::fs::remove_dir_all(&tmp.0);
    std::fs::create_dir_all(tmp.0.join("home")).unwrap();
    let root = RootLayout::new(tmp.0.join("root"));
    let wiki = WikiId::new();
    let repo = root.prepare(&wiki).expect("directories");
    let out = std::process::Command::new(maker)
        .arg("setup")
        .arg(&repo)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", tmp.0.join("home"))
        .env("XDG_CONFIG_HOME", tmp.0.join("home/cfg"))
        .output()
        .expect("prikk setup runs");
    assert!(out.status.success(), "{out:?}");
    Repo {
        _tmp: tmp,
        root,
        wiki,
        repo,
    }
}

impl Repo {
    fn marker(&self, bytes: &[u8]) {
        std::fs::write(self.repo.join(".prikk/FORMAT"), bytes).unwrap();
    }

    /// The marker file is removed (a lost marker).
    fn lose_marker(&self) {
        std::fs::remove_file(self.repo.join(".prikk/FORMAT")).unwrap();
    }

    /// What the signer makes of `prikk worktree-status --format json` by `reader`: a verb whose report is the answer even
    /// on exit 1, so its refusals are read from the document prikk 0.60.0 prints on stdout (and from stderr before).
    fn worktree_by(&self, reader: &Path) -> Result<(), SignerError> {
        Witnesses::new(reader, Sandbox::Unconfined, self.root.clone())
            .worktree(&self.wiki)
            .map(|_| ())
    }

    /// What the driver and the signer each make of one read by `reader`.
    fn read_by(&self, reader: &Path) -> (Result<(), StorageError>, Result<(), SignerError>) {
        let driver = PrikkCli::open(
            reader,
            Sandbox::Unconfined,
            Admission::new(1 << 30, 64 << 20, Duration::from_millis(200)),
        )
        .expect("a prikk at the floor");
        let signer = Witnesses::new(reader, Sandbox::Unconfined, self.root.clone());
        (
            driver.status(&self.repo).map(|_| ()),
            signer.doctor(&self.wiki).map(|_| ()),
        )
    }
}

#[test]
fn a_marker_prikk_0_57_0_will_not_read_is_a_damaged_or_unknown_marker_for_the_driver_and_the_signer()
 {
    let Some(new) = prikk_probes::prikk_057() else {
        return;
    };
    let repo = made_by(&new, "new");
    // Sound: prikk reads what it made.
    let (driver, signer) = repo.read_by(&new);
    assert!(driver.is_ok(), "{driver:?}");
    assert!(signer.is_ok(), "{signer:?}");
    // `99`: a number no table knows; every prikk says `unsupported format version: 99`, and the answer names it.
    repo.marker(b"99\n");
    let (driver, signer) = repo.read_by(&new);
    let from_driver = match driver {
        Err(StorageError::FormatMarker { version, .. }) => version,
        other => panic!("99: the driver said {other:?}"),
    };
    let from_signer = match signer {
        Err(SignerError::FormatMarker { version }) => version,
        other => panic!("99: the signer said {other:?}"),
    };
    let from_worktree = match repo.worktree_by(&new) {
        Err(SignerError::FormatMarker { version }) => version,
        other => panic!("99: the signer's worktree-status said {other:?}"),
    };
    for named in [from_driver, from_signer, from_worktree] {
        assert_eq!(named, Some(99));
    }
    let said = StorageError::FormatMarker {
        verb: "status",
        version: Some(99),
    }
    .to_string();
    assert!(said.contains("format 99"), "{said}");
    assert!(said.contains(".prikk/FORMAT"), "{said}");
    assert!(
        !said.contains("nothing in the repository is damaged"),
        "{said}"
    );
    // `8` without its newline: prikk 0.57.0 to 0.60.0 themselves say `unsupported format version: 8` (measured), and the
    // version in the answer is the one prikk gave; from 0.61.0 on prikk says the marker is not a well-formed one and
    // names no number (W-1). Either way it is a damaged marker, and nothing says the repository is intact.
    repo.marker(b"8");
    let (driver, signer) = repo.read_by(&new);
    let from_driver = match driver {
        Err(StorageError::FormatMarker { version, .. }) => version,
        other => panic!("8 without its newline: the driver said {other:?}"),
    };
    let from_signer = match signer {
        Err(SignerError::FormatMarker { version }) => version,
        other => panic!("8 without its newline: the signer said {other:?}"),
    };
    let from_worktree = match repo.worktree_by(&new) {
        Err(SignerError::FormatMarker { version }) => version,
        other => panic!("8 without its newline: the signer's worktree-status said {other:?}"),
    };
    for named in [from_driver, from_signer, from_worktree] {
        prikk_probes::assert_8_without_its_newline_is_named_as(&new, named);
        let said = StorageError::FormatMarker {
            verb: "status",
            version: named,
        }
        .to_string();
        assert!(said.contains(".prikk/FORMAT"), "{said}");
        assert!(
            !said.contains("nothing in the repository is damaged"),
            "{said}"
        );
    }
}

#[test]
fn a_repository_a_newer_prikk_made_read_by_a_prikk_older_than_0_57_0_is_the_operators_mismatch_for_the_driver_and_the_signer()
 {
    let Some(new) = prikk_probes::prikk_057() else {
        return;
    };
    let Some(old) = prikk_probes::prikk_older_than_057() else {
        return;
    };
    let repo = made_by(&new, "old");
    let (driver, signer) = repo.read_by(&old);
    match driver {
        Err(StorageError::UnsupportedFormat { version, .. }) => {
            prikk_probes::assert_format_made_by(&new, version)
        }
        other => panic!("the driver said {other:?}"),
    }
    match signer {
        Err(SignerError::UnsupportedFormat { version }) => {
            prikk_probes::assert_format_made_by(&new, version)
        }
        other => panic!("the signer said {other:?}"),
    }
    // The same words about the same repository from the prikk that made it are not a mismatch once the marker is hurt,
    // and an older prikk that is told `99` does not know it either.
    repo.marker(b"99\n");
    let (driver, signer) = repo.read_by(&old);
    assert!(
        matches!(
            driver,
            Err(StorageError::FormatMarker {
                version: Some(99),
                ..
            })
        ),
        "{driver:?}"
    );
    assert!(
        matches!(signer, Err(SignerError::FormatMarker { version: Some(99) })),
        "{signer:?}"
    );
    // W-2: format 9 is what prikk 0.61.0 makes (measured: a repository it made, `.prikk/FORMAT` holding `9` and a
    // newline, is refused by prikk 0.54.0 to 0.60.0 with exactly `unsupported format version: 9`). A prikk older than
    // 0.61.0 is known not to read it: the operator's mismatch, naming the first prikk that does, never a damaged marker.
    repo.marker(b"9\n");
    let (driver, signer) = repo.read_by(&old);
    match driver {
        Err(StorageError::UnsupportedFormat { version, .. }) => assert_eq!(version, 9),
        other => panic!("9: the driver said {other:?}"),
    }
    match signer {
        Err(SignerError::UnsupportedFormat { version }) => assert_eq!(version, 9),
        other => panic!("9: the signer said {other:?}"),
    }
    match repo.worktree_by(&old) {
        Err(SignerError::UnsupportedFormat { version }) => assert_eq!(version, 9),
        other => panic!("9: the signer's worktree-status said {other:?}"),
    }
    let said = StorageError::UnsupportedFormat {
        verb: "status",
        version: 9,
    }
    .to_string();
    assert!(
        said.contains("format 9") && said.contains("0.61.0") && !said.contains("damaged"),
        "{said}"
    );
    // M0-7: format 10 is what prikk 0.63.0 makes; 0.62.0 and earlier refuse it with exactly
    // `unsupported format version: 10` (measured on 0.62.0). The same mismatch, naming 0.63.0.
    repo.marker(b"10\n");
    let (driver, signer) = repo.read_by(&old);
    match driver {
        Err(StorageError::UnsupportedFormat { version, .. }) => assert_eq!(version, 10),
        other => panic!("10: the driver said {other:?}"),
    }
    match signer {
        Err(SignerError::UnsupportedFormat { version }) => assert_eq!(version, 10),
        other => panic!("10: the signer said {other:?}"),
    }
    match repo.worktree_by(&old) {
        Err(SignerError::UnsupportedFormat { version }) => assert_eq!(version, 10),
        other => panic!("10: the signer's worktree-status said {other:?}"),
    }
    let said = StorageError::UnsupportedFormat {
        verb: "status",
        version: 10,
    }
    .to_string();
    assert!(
        said.contains("format 10") && said.contains("0.63.0") && !said.contains("damaged"),
        "{said}"
    );
}

/// The markers prikk answers with its integrity error instead of `unsupported format version` (maintenance M20, finding
/// T-a): a stray carriage return, a leading space, a word, an empty file. Measured on 0.55.0 and 0.57.0.
const UNREADABLE_MARKERS: [(&str, Option<&[u8]>); 3] = [
    ("8 with a carriage return", Some(b"8\r\n")),
    ("8 with a leading space", Some(b" 8\n")),
    ("a word", Some(b"x\n")),
];

/// A **lost** marker: a file with nothing in it, and no file (`None`). Tested apart from the damaged ones (M0-7): a
/// prikk that words both anew would otherwise fail at the first damaged one and never be asked about the lost ones.
const LOST_MARKERS: [(&str, Option<&[u8]>); 2] = [("an empty file", Some(b"")), ("no file", None)];

/// Every one of `markers` ends as a damaged marker for the driver and the signer, with no number, read by `reader`
/// of a repository made by `maker`; and the sound marker is put back and read again.
fn unreadable_markers_are_damaged_markers(
    maker: &Path,
    reader: &Path,
    tag: &str,
    markers: &[(&str, Option<&[u8]>)],
) {
    let repo = made_by(maker, tag);
    let sound = std::fs::read(repo.repo.join(".prikk/FORMAT")).unwrap();
    let (driver, signer) = repo.read_by(reader);
    assert!(driver.is_ok(), "{driver:?}");
    assert!(signer.is_ok(), "{signer:?}");
    for &(what, bytes) in markers {
        match bytes {
            Some(bytes) => repo.marker(bytes),
            None => repo.lose_marker(),
        }
        let (driver, signer) = repo.read_by(reader);
        assert!(
            matches!(
                driver,
                Err(StorageError::FormatMarker { version: None, .. })
            ),
            "{what}: the driver said {driver:?}"
        );
        assert!(
            matches!(signer, Err(SignerError::FormatMarker { version: None })),
            "{what}: the signer said {signer:?}"
        );
        let worktree = repo.worktree_by(reader);
        assert!(
            matches!(worktree, Err(SignerError::FormatMarker { version: None })),
            "{what}: the signer's worktree-status said {worktree:?}"
        );
        for said in [
            driver.unwrap_err().to_string(),
            signer.unwrap_err().to_string(),
        ] {
            assert!(said.contains(".prikk/FORMAT"), "{what}: {said}");
            assert!(
                said.contains("not a format number") && !said.contains("format 8"),
                "{what}: {said}"
            );
            assert!(
                !said.contains("nothing in the repository is damaged"),
                "{said}"
            );
        }
    }
    repo.marker(&sound);
    let (driver, signer) = repo.read_by(reader);
    assert!(driver.is_ok(), "{driver:?}");
    assert!(signer.is_ok(), "{signer:?}");
    assert!(repo.worktree_by(reader).is_ok());
}

#[test]
fn a_marker_prikk_0_57_0_cannot_read_as_a_number_is_a_damaged_marker_for_the_driver_and_the_signer()
{
    let Some(new) = prikk_probes::prikk_057() else {
        return;
    };
    unreadable_markers_are_damaged_markers(&new, &new, "unreadable-new", &UNREADABLE_MARKERS);
}

#[test]
fn a_lost_marker_is_a_damaged_marker_for_the_driver_and_the_signer_on_prikk_0_57_0_and_newer() {
    let Some(new) = prikk_probes::prikk_057() else {
        return;
    };
    unreadable_markers_are_damaged_markers(&new, &new, "lost-new", &LOST_MARKERS);
}

#[test]
fn a_marker_an_older_prikk_cannot_read_as_a_number_is_a_damaged_marker_for_the_driver_and_the_signer()
 {
    let Some(old) = prikk_probes::prikk_older_than_057() else {
        return;
    };
    unreadable_markers_are_damaged_markers(&old, &old, "unreadable-old", &UNREADABLE_MARKERS);
}

#[test]
fn a_lost_marker_is_a_damaged_marker_for_the_driver_and_the_signer_on_a_prikk_before_0_57_0() {
    let Some(old) = prikk_probes::prikk_older_than_057() else {
        return;
    };
    unreadable_markers_are_damaged_markers(&old, &old, "lost-old", &LOST_MARKERS);
}
