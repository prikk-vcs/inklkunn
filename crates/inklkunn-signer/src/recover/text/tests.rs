//! The readers of `prikk doctor` and `prikk unlock`: output captured from prikk 0.55.0, and every way the shape can be
//! wrong. Recovery clears locks and discards a commit on what these say, so they refuse what they do not know.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;

/// The `i`-th of a list that must have it (tests may not index).
fn nth<T>(items: &[T], i: usize) -> &T {
    items.get(i).expect("an element")
}

const DOCTOR_OK: &str = "\
doctor repository: /srv/r/.prikk
verified repository: /srv/r/.prikk
active sessions: 1 total, 1 covered by sealed-history verification (default only, by construction -- see `prikk doctor` for the rest)
verification stages: 17
stage objects: evaluated
object items: 352 scanned, 0 failed
interrupted appends: 0
trailing partial WAL bytes: 0
info [PRIKK-DOCTOR-VERIFY-OK]: repository structural verification scan completed
  recommendation: review the remaining diagnostics before deciding whether action is required
issue summary: errors=0, warnings=0, info=1
";

/// The report of a queued commit whose WAL was cut short (measured on prikk 0.55.0): an error, and beside it a
/// warning that asks for nothing, and two lines of the form `error: …` that are not diagnostics.
const DOCTOR_DAMAGED: &str = "\
doctor repository: /srv/r/.prikk
verified repository: /srv/r/.prikk
active WAL metadata: stale local metadata for empty WAL (heads/main)
warning: active WAL ref metadata exists but the active WAL is empty
acknowledged commits: sequence 1 is damaged
error: a queued commit you were told had succeeded (sequence 1) is damaged; it was already acknowledged, so it cannot be removed as a crash leftover -- run `prikk doctor --discard-damaged-commits` to remove it instead
warning [PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS]: active WAL is empty but stale ref metadata remains for heads/main
  recommendation: no repair is required; the next guarded active-WAL append will replace stale metadata
error [PRIKK-DOCTOR-COMMIT-WITNESS-ACKNOWLEDGED-DAMAGE]: a queued commit you were told had succeeded (sequence 1) is damaged
  recommendation: run `prikk doctor --discard-damaged-commits` to remove it; it was already acknowledged, so it cannot be removed as a crash leftover
error: doctor found repository health errors
issue summary: errors=1, warnings=1, info=0
";

const UNLOCK_TWO: &str = "\
/srv/r/.prikk/active/default/active.lock
  kind: active
  recorded pid: 408657
  liveness: does not appear to be running (not proof it is safe to clear)
/srv/r/.prikk/containers/objects.lock
  kind: container:object-store
  recorded pid: 2
  liveness: appears running -- do not clear

liveness is advisory only: a positive result is reliable evidence the process is still running, but a negative or unknown result is NOT proof it is safe to clear -- PID reuse and container namespace isolation can both make a genuinely running process appear absent. Clear a lock only if you have independently confirmed the process that created it is gone.
";

#[test]
fn a_clean_doctor_report_is_read() {
    let r = parse_doctor_output(DOCTOR_OK).unwrap();
    assert_eq!((r.errors, r.warnings, r.info), (0, 0, 1));
    assert!(r.is_clean_for_recovery());
    assert!(!r.has_acknowledged_damage());
    assert!(r.others().is_empty());
    assert_eq!(r.diagnostics.len(), 1);
    assert_eq!(nth(&r.diagnostics, 0).code, "PRIKK-DOCTOR-VERIFY-OK");
    assert_eq!(nth(&r.diagnostics, 0).severity, Severity::Info);
}

#[test]
fn an_acknowledged_damage_is_read_and_its_companion_warning_does_not_hide_other_trouble() {
    let r = parse_doctor_output(DOCTOR_DAMAGED).unwrap();
    assert_eq!((r.errors, r.warnings, r.info), (1, 1, 0));
    assert!(!r.is_clean_for_recovery());
    assert!(r.has_acknowledged_damage());
    assert!(
        r.others().is_empty(),
        "the damage and the debris beside it are the discard's: {:?}",
        r.others()
    );
    let damage = r.diagnostics.iter().find(|d| d.is_acknowledged_damage());
    assert_eq!(
        damage.map(|d| d.named_flags()),
        Some(vec!["--discard-damaged-commits".to_owned()])
    );
    // The same debris warning with no damage beside it is no longer in the way either (M16, PK-46: harmless, and the
    // next commit replaces the stale metadata) ...
    let alone = "doctor repository: /x\nwarning [PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS]: x\nissue summary: errors=0, warnings=1, info=0\n";
    let alone = parse_doctor_output(alone).unwrap();
    assert!(alone.others().is_empty(), "{:?}", alone.others());
    assert!(!alone.is_clean_for_recovery(), "it is still a warning");
    // ... but it hides nothing beside it: another warning of its own severity is still counted, and so is a debris
    // warning of another code.
    let beside = "doctor repository: /x\nwarning [PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS]: x\nwarning [PRIKK-DOCTOR-SOMETHING]: y\nissue summary: errors=0, warnings=2, info=0\n";
    let beside = parse_doctor_output(beside).unwrap();
    assert_eq!(beside.others().len(), 1);
    assert_eq!(nth(&beside.others(), 0).code, "PRIKK-DOCTOR-SOMETHING");
    let error = "doctor repository: /x\nerror [PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS]: x\nissue summary: errors=1, warnings=0, info=0\n";
    let error = parse_doctor_output(error).unwrap();
    assert_eq!(
        error.others().len(),
        1,
        "an error of that code is not the warning prikk calls harmless"
    );
    // Another error beside the damage is still in the way.
    let more = DOCTOR_DAMAGED.replace(
        "issue summary: errors=1, warnings=1, info=0",
        "error [PRIKK-DOCTOR-OBJECT-MISSING]: an object is missing\nissue summary: errors=2, warnings=1, info=0",
    );
    let more = parse_doctor_output(&more).unwrap();
    assert!(more.has_acknowledged_damage());
    assert_eq!(more.others().len(), 1);
    assert_eq!(nth(&more.others(), 0).code, "PRIKK-DOCTOR-OBJECT-MISSING");
    // A lost acknowledged commit is the other thing the discard answers; a warning of the damage's code is not.
    let lost = "doctor repository: /x\nerror [PRIKK-DOCTOR-COMMIT-WITNESS-ACKNOWLEDGED-LOSS]: gone\nissue summary: errors=1, warnings=0, info=0\n";
    assert!(parse_doctor_output(lost).unwrap().has_acknowledged_damage());
    let weak = "doctor repository: /x\nwarning [PRIKK-DOCTOR-COMMIT-WITNESS-ACKNOWLEDGED-DAMAGE]: x\nissue summary: errors=0, warnings=1, info=0\n";
    assert!(!parse_doctor_output(weak).unwrap().has_acknowledged_damage());
}

#[test]
fn an_unreached_object_warning_is_a_note_that_does_not_block_and_nothing_else_is() {
    let with = |code: &str, severity: &str, rec: &str| {
        let counts = match severity {
            "warning" => "errors=0, warnings=1, info=0",
            _ => "errors=1, warnings=0, info=0",
        };
        parse_doctor_output(&format!(
            "doctor repository: /x\n{severity} [{code}]: 3 objects nothing refers to\n{rec}issue summary: {counts}\n"
        ))
        .unwrap()
    };
    let note = with(
        UNREACHED_OBJECT_CODE,
        "warning",
        "  recommendation: the bytes stay; no command removes them yet\n",
    );
    assert!(nth(&note.diagnostics, 0).is_unreached_note());
    assert_eq!(note.unreached_notes(), 1);
    assert!(note.is_clean_for_recovery());
    assert!(note.others().is_empty());
    // An error of that code is damage; a warning that names a repair is not a note; another code is not.
    assert!(!with(UNREACHED_OBJECT_CODE, "error", "").is_clean_for_recovery());
    assert!(
        !with(
            UNREACHED_OBJECT_CODE,
            "warning",
            "  recommendation: run `prikk doctor --repair-index`\n"
        )
        .is_clean_for_recovery()
    );
    assert!(!with("PRIKK-DOCTOR-SOMETHING-NEW", "warning", "").is_clean_for_recovery());
}

#[test]
fn a_doctor_report_of_an_unknown_shape_is_refused() {
    for bad in [
        "",
        "something else entirely\n",
        // the diagnostics do not add up to the summary
        "doctor repository: /x\ninfo [A]: a\nissue summary: errors=0, warnings=0, info=2\n",
        "doctor repository: /x\nissue summary: errors=0, warnings=0, info=1\n",
        // no summary
        "doctor repository: /x\ninfo [A]: a\n",
        // a summary that names something else, or a count that is not a number
        "doctor repository: /x\nissue summary: errors=0, warnings=0, notes=1\n",
        "doctor repository: /x\nissue summary: errors=x, warnings=0, info=0\n",
        // a recommendation with nothing before it
        "doctor repository: /x\n  recommendation: orphan\nissue summary: errors=0, warnings=0, info=0\n",
        // a diagnostic without its code's closing bracket
        "doctor repository: /x\nerror [A: broken\nissue summary: errors=1, warnings=0, info=0\n",
    ] {
        assert!(parse_doctor_output(bad).is_err(), "{bad:?}");
    }
}

/// A report with `line` where a finding goes, and a summary that counts the three known severities only.
fn with_line(line: &str, counts: &str) -> String {
    format!("doctor repository: /x\n{line}\nissue summary: {counts}\n")
}

#[test]
fn a_finding_of_a_severity_this_reader_does_not_know_is_refused_naming_the_word() {
    // M58: it used to be skipped, so a `critical` finding left the counts short and the report looked clean.
    for word in [
        "critical",
        "fatal",
        "notice",
        "Error",
        "WARNING",
        "informational",
    ] {
        let text = with_line(
            &format!("{word} [PRIKK-X]: something is wrong"),
            "errors=0, warnings=0, info=0",
        );
        let said = parse_doctor_output(&text).unwrap_err();
        assert!(
            said.contains(&format!("`{word}`")) && said.contains("unreadable"),
            "{word}: {said}"
        );
    }
    // Beside findings it reads, and after them: the report is refused as a whole, never part-read.
    let mixed = "doctor repository: /x\ninfo [PRIKK-A]: a\ncritical [PRIKK-DOCTOR-B2]: b\nissue summary: errors=0, warnings=0, info=1\n";
    let said = parse_doctor_output(mixed).unwrap_err();
    assert!(said.contains("`critical`"), "{said}");
    // The word is shown short, whatever prikk printed.
    let long = with_line(
        &format!("{} [PRIKK-X]: y", "q".repeat(500)),
        "errors=0, warnings=0, info=0",
    );
    let said = parse_doctor_output(&long).unwrap_err();
    assert!(said.len() < 200, "{said}");
}

#[test]
fn the_three_known_severities_still_parse_with_a_prikk_code() {
    for (word, counts, expect) in [
        ("error", "errors=1, warnings=0, info=0", Severity::Error),
        ("warning", "errors=0, warnings=1, info=0", Severity::Warning),
        ("info", "errors=0, warnings=0, info=1", Severity::Info),
    ] {
        let r = parse_doctor_output(&with_line(&format!("{word} [PRIKK-X]: m"), counts)).unwrap();
        let d = nth(&r.diagnostics, 0);
        assert_eq!((d.severity, d.code.as_str()), (expect, "PRIKK-X"), "{word}");
    }
}

#[test]
fn a_line_that_is_not_of_the_shape_of_a_finding_is_still_not_a_finding() {
    let none = "errors=0, warnings=0, info=0";
    for line in [
        // no brackets, a code that is not prikk's, no `]: `, or more than one word before the bracket
        "critical: something",
        "critical [X]: something",
        "critical [PRIKK-x]: lower-case code",
        "critical [PRIKK-X] no colon",
        "very critical [PRIKK-X]: two words",
        // the verification part's lines, under the name of what it checked (hyphenated), as every prikk prints them
        "ref-publication [PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING]: pointer and log agree",
        "publication-trust [PRIKK-TRUST-PUBLICATION-UNTRUSTED]: block x has no trusted MAINTAINER signature",
        "signature-envelope [PRIKK-X]: y",
        // an explanation, and a recommendation-shaped line that is not indented
        "way out [a seal stopped after it published]: run `prikk seal`",
        "recommendation: critical [PRIKK-X]: y",
        "  critical [PRIKK-X]: indented, so a continuation and not a finding",
    ] {
        let r = parse_doctor_output(&with_line(line, none))
            .unwrap_or_else(|e| panic!("{line:?} must not be a finding: {e}"));
        assert!(r.diagnostics.is_empty(), "{line:?}");
    }
}

/// What `prikk doctor` printed, as captured: a repository with one sealed block and an empty queue (`clean`), and one
/// whose seal was stopped after it published and before it emptied the queue (`cleanup`).
const DOCTOR_0_55_0_CLEAN: &str = include_str!("fixtures/doctor-0.55.0-clean.txt");
const DOCTOR_0_55_0_CLEANUP: &str = include_str!("fixtures/doctor-0.55.0-cleanup.txt");
const DOCTOR_0_57_0_CLEAN: &str = include_str!("fixtures/doctor-0.57.0-clean.txt");
const DOCTOR_0_57_0_CLEANUP: &str = include_str!("fixtures/doctor-0.57.0-cleanup.txt");
const DOCTOR_0_58_0_CLEAN: &str = include_str!("fixtures/doctor-0.58.0-clean.txt");
const DOCTOR_0_58_0_CLEANUP: &str = include_str!("fixtures/doctor-0.58.0-cleanup.txt");

#[test]
fn the_real_doctor_text_of_0_55_0_0_57_0_and_0_58_0_still_parses() {
    for (version, clean, cleanup) in [
        ("0.55.0", DOCTOR_0_55_0_CLEAN, DOCTOR_0_55_0_CLEANUP),
        ("0.57.0", DOCTOR_0_57_0_CLEAN, DOCTOR_0_57_0_CLEANUP),
        ("0.58.0", DOCTOR_0_58_0_CLEAN, DOCTOR_0_58_0_CLEANUP),
    ] {
        let r = parse_doctor_output(clean).unwrap_or_else(|e| panic!("{version} clean: {e}"));
        assert_eq!((r.errors, r.warnings, r.info), (0, 0, 1), "{version}");
        assert!(r.is_clean_for_recovery(), "{version}");
        // The state a killed seal leaves: the verification part prints the same code as a `ref-publication` line (not a
        // finding) and `doctor` prints it as the one error; 0.57.0 and 0.58.0 add a `way out [...]` line (not a finding).
        let r = parse_doctor_output(cleanup).unwrap_or_else(|e| panic!("{version} cleanup: {e}"));
        assert_eq!((r.errors, r.warnings, r.info), (1, 0, 0), "{version}");
        assert!(r.is_only_cleanup_pending(), "{version}");
        assert!(
            cleanup.contains("\nref-publication [PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING]: "),
            "{version}: the fixture holds the verification part's line"
        );
        assert_eq!(
            cleanup.contains("\nway out ["),
            version != "0.55.0",
            "{version}"
        );
    }
}

/// `doctor` on prikk 0.59.0 after a maintainer key was removed (measured on the published binary, the verification part
/// shortened): three errors by finding id, and the verification part's `way out [...]` line, headed in 0.59.0's words
/// (*a publication's signing key is not adopted*; ledger PK-51).
const DOCTOR_0_59_0_KEY_REMOVED: &str = "\
doctor repository: /srv/r/.prikk
verified repository: /srv/r/.prikk
checked publication trust records: 3
publication trust issues: 3
publication-trust [PRIKK-TRUST-PUBLICATION-UNTRUSTED]: block 19fdae5b6a4be99aa884def085d61cc88cbbe203f150f7c7b2dc00389cb40dbc has no trusted MAINTAINER signature
publication-trust [PRIKK-TRUST-PUBLICATION-UNTRUSTED]: ref-state bfd0031fb1205199fbc4170878d6b9343ccd7046ca7fc74593aa8951b0eb7773 has no trusted MAINTAINER signature
publication-trust [PRIKK-TRUST-PUBLICATION-UNTRUSTED]: ref-update 0ac1a4b76cd2fe47202b8dd74a67ce0c63a4b73e54da238f7993a7d9c50f21fd has no trusted MAINTAINER signature
way out [a publication's signing key is not adopted]: adopt the key that signed it with `prikk trust maintainer add --key-id <id> --public-key <hex>` and run `prikk verify` again: a key that was removed stops counting for everything it signed, and adding it back with its original public key restores it; doctor will not auto-trust keys or repair signatures
error [PRIKK-TRUST-PUBLICATION-UNTRUSTED]: block 19fdae5b6a4be99aa884def085d61cc88cbbe203f150f7c7b2dc00389cb40dbc has no trusted MAINTAINER signature
  recommendation: adopt the key that signed it with `prikk trust maintainer add --key-id <id> --public-key <hex>` and run `prikk verify` again: a key that was removed stops counting for everything it signed, and adding it back with its original public key restores it; doctor will not auto-trust keys or repair signatures
error [PRIKK-TRUST-PUBLICATION-UNTRUSTED]: ref-state bfd0031fb1205199fbc4170878d6b9343ccd7046ca7fc74593aa8951b0eb7773 has no trusted MAINTAINER signature
  recommendation: adopt the key that signed it with `prikk trust maintainer add --key-id <id> --public-key <hex>` and run `prikk verify` again: a key that was removed stops counting for everything it signed, and adding it back with its original public key restores it; doctor will not auto-trust keys or repair signatures
error [PRIKK-TRUST-PUBLICATION-UNTRUSTED]: ref-update 0ac1a4b76cd2fe47202b8dd74a67ce0c63a4b73e54da238f7993a7d9c50f21fd has no trusted MAINTAINER signature
  recommendation: adopt the key that signed it with `prikk trust maintainer add --key-id <id> --public-key <hex>` and run `prikk verify` again: a key that was removed stops counting for everything it signed, and adding it back with its original public key restores it; doctor will not auto-trust keys or repair signatures
issue summary: errors=3, warnings=0, info=0
error: doctor found repository health errors
";

#[test]
fn a_removed_keys_findings_are_read_by_their_id_whatever_the_way_out_heading_says() {
    // M69 (d): `doctor`'s findings are read by code and subject, never by the heading of the way out beside them.
    for text in [
        DOCTOR_0_59_0_KEY_REMOVED.to_owned(),
        DOCTOR_0_59_0_KEY_REMOVED.replace(
            "way out [a publication's signing key is not adopted]",
            "way out [a signature's key is not trusted]",
        ),
        DOCTOR_0_59_0_KEY_REMOVED
            .replace("way out [a publication's signing key is not adopted]: ", ""),
    ] {
        let r = parse_doctor_output(&text).unwrap();
        assert_eq!((r.errors, r.warnings, r.info), (3, 0, 0));
        let subjects: Vec<_> = r
            .diagnostics
            .iter()
            .filter_map(Diagnostic::publication_subject)
            .map(|(kind, _)| kind)
            .collect();
        assert_eq!(subjects, ["block", "ref-state", "ref-update"]);
        // A retirement that recorded exactly those three accounts for all of them; one that recorded none, for none.
        let (rest, taken) = r.without_excused_publication_findings(|_, _| true);
        assert_eq!(taken, 3);
        assert!(rest.diagnostics.is_empty() && rest.is_clean_for_recovery());
        let (rest, taken) = r.without_excused_publication_findings(|_, _| false);
        assert_eq!((taken, rest.errors), (0, 3));
    }
}

#[test]
fn whatever_prikk_says_of_a_holder_that_exited_at_the_look_is_read_and_kept_and_decides_nothing() {
    // M69 (d): from 0.59.0 a holder that exited at the moment of the look reads as gone, where it read as "a field of
    // the holder record is missing or could not be read". The wording of the new reading could not be measured on a
    // release binary (prikk holds it with a kernel-level test), so no sentence is asserted for it: whatever the line
    // says is kept as prikk's own words, and the decision is never made from it (ledger PL-8).
    for liveness in [
        "a field of the holder record is missing or could not be read",
        "gone: the holder exited before it could be read",
        "gone",
        "appears running (pid 4242)",
    ] {
        let text = format!(
            "/srv/r/.prikk/active/default/active.lock\n  kind: active\n  recorded pid: 4242\n  liveness: {liveness}\n\nliveness is advisory only: a pid may be reused\n"
        );
        let locks = parse_unlock_output(&text).unwrap();
        assert_eq!(locks.len(), 1, "{liveness}");
        assert_eq!(nth(&locks, 0).liveness, liveness);
        assert_eq!(nth(&locks, 0).recorded_pid, 4242);
        assert_eq!(nth(&locks, 0).kind, "active");
    }
}

#[test]
fn the_unlock_listing_is_read_with_its_locks_and_its_advisory_kept_but_not_used() {
    let locks = parse_unlock_output(UNLOCK_TWO).unwrap();
    assert_eq!(locks.len(), 2);
    assert_eq!(
        nth(&locks, 0).path,
        "/srv/r/.prikk/active/default/active.lock"
    );
    assert_eq!(nth(&locks, 0).kind, "active");
    assert_eq!(nth(&locks, 0).recorded_pid, 408_657);
    assert!(
        nth(&locks, 0)
            .liveness
            .starts_with("does not appear to be running")
    );
    // The second says a process "appears running": read, kept, and nothing here changes with it (ledger PL-8).
    assert_eq!(nth(&locks, 1).kind, "container:object-store");
    assert_eq!(nth(&locks, 1).recorded_pid, 2);
    assert!(nth(&locks, 1).liveness.starts_with("appears running"));
    assert!(
        parse_unlock_output("no locks currently held\n")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn an_unlock_listing_of_an_unknown_shape_is_refused() {
    for bad in [
        "",
        "   \n",
        "garbage\n",
        "/a/b.lock\n",
        "/a/b.lock\n  kind: active\n",
        "/a/b.lock\n  kind: active\n  recorded pid: nope\n  liveness: x\n",
        "/a/b.lock\n  pid: 1\n  kind: active\n  liveness: x\n",
        "/a/b.lock\n  kind: active\n  recorded pid: 1\n  liveness: x\nno locks currently held\n",
        "/path with space.lock\n  kind: active\n  recorded pid: 1\n  liveness: x\n",
        "no locks currently held\nsomething new a later prikk prints\n",
        "/a/b.lock\n  kind: active\n  recorded pid: 1\n  liveness: x\n\nliveness is advisory only: x\nand then more\n",
    ] {
        assert!(parse_unlock_output(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn the_acceptance_lock_kinds_are_what_commit_and_seal_take() {
    for kind in [
        "active",
        "ref",
        "container:object-store",
        "container:ref-pointer-index",
        "container:ref-log",
    ] {
        assert!(ACCEPTANCE_LOCK_KINDS.contains(&kind), "{kind}");
    }
    // The trust policy's lock, the received index's, and one nobody has seen are not an acceptance's.
    for kind in [
        "container:trust-policy",
        "container:received-index",
        "container:something-new",
        "",
    ] {
        assert!(!ACCEPTANCE_LOCK_KINDS.contains(&kind), "{kind}");
    }
}

#[test]
fn what_a_discard_said_is_read_only_when_it_said_it_was_done() {
    let said = "\
doctor repository: /srv/r/.prikk
acknowledged commit at sequence 1 (patch dec019ac91d020eec40818a47871714dc9c6de4130ba18a55d8cb02c170152c7)
900 bytes saved to recovery/log, run 806a9dc5a7eb3cf3 before truncation
this content may still be in your working tree
damaged commit discarded
";
    let d = parse_discard_output(said).unwrap();
    assert_eq!(
        d.patch_id.as_deref(),
        Some("dec019ac91d020eec40818a47871714dc9c6de4130ba18a55d8cb02c170152c7")
    );
    assert_eq!(d.recovery_run.as_deref(), Some("806a9dc5a7eb3cf3"));
    assert!(d.worktree_may_hold_content);
    // A plan, or anything else, is not a discard.
    let plan = "\
doctor repository: /srv/r/.prikk
acknowledged commit at sequence 1 (patch dec0)
900 bytes saved to recovery/log (planned, nothing written) before truncation
plan only -- nothing written
";
    assert_eq!(parse_discard_output(plan), None);
    assert_eq!(parse_discard_output(""), None);
    // The details are a courtesy: a line in another shape loses the detail and not the fact.
    let bare = parse_discard_output("damaged commit discarded\n").unwrap();
    assert_eq!(bare, Discarded::default());
}

/// The report of a repository after a key retirement (shape measured on prikk 0.55.0): one error for each block, ref
/// state and ref update that lost its trusted signature, then the summary.
fn untrusted_report(findings: &[(&str, char)]) -> String {
    let mut out =
        String::from("doctor repository: /srv/r/.prikk\nverified repository: /srv/r/.prikk\n");
    for (kind, c) in findings {
        out.push_str(&format!(
            "error [PRIKK-TRUST-PUBLICATION-UNTRUSTED]: {kind} {} has no trusted MAINTAINER signature\n  recommendation: configure trusted MAINTAINER keys and re-run verification; doctor will not auto-trust keys or repair signatures\n",
            c.to_string().repeat(64)
        ));
    }
    out.push_str(&format!(
        "issue summary: errors={}, warnings=0, info=0\n",
        findings.len()
    ));
    out
}

#[test]
fn only_the_publication_findings_an_excuse_names_are_taken_out_of_the_report() {
    // P13. The subject of a finding is its kind and id; the report loses those the excuse accepts, and no other.
    let report = parse_doctor_output(&untrusted_report(&[
        ("block", 'a'),
        ("ref-state", '1'),
        ("ref-update", '8'),
        ("block", 'b'),
    ]))
    .unwrap();
    assert_eq!(
        nth(&report.diagnostics, 0).publication_subject(),
        Some(("block", "a".repeat(64).as_str()))
    );
    let (rest, removed) = report.without_excused_publication_findings(|kind, id| {
        (kind == "block" && id == "a".repeat(64)) || (kind == "ref-state" && id == "1".repeat(64))
    });
    assert_eq!(removed, 2);
    assert_eq!((rest.errors, rest.diagnostics.len()), (2, 2));
    assert_eq!(
        nth(&rest.diagnostics, 0).publication_subject(),
        Some(("ref-update", "8".repeat(64).as_str()))
    );
    // Nothing accepted, nothing taken out; the same id under another kind is another finding.
    assert_eq!(
        report.without_excused_publication_findings(|_, _| false).1,
        0
    );
    let (_, removed) = report.without_excused_publication_findings(|kind, id| {
        kind == "ref-state" && id == "a".repeat(64)
    });
    assert_eq!(removed, 0);
    // A finding of another code, or of a shape this build does not know, is never taken out, whatever is accepted.
    let odd = parse_doctor_output(
        "doctor repository: /x\nerror [PRIKK-TRUST-PUBLICATION-UNTRUSTED]: tag aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa has no trusted MAINTAINER signature\nerror [PRIKK-DOCTOR-COMMIT-WITNESS-ACKNOWLEDGED-DAMAGE]: block aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa has no trusted MAINTAINER signature\nissue summary: errors=2, warnings=0, info=0\n",
    )
    .unwrap();
    assert!(
        odd.diagnostics
            .iter()
            .all(|d| d.publication_subject().is_none())
    );
    assert_eq!(odd.without_excused_publication_findings(|_, _| true).1, 0);
}

/// The report of a `seal` killed after it published its block and before it drained the queue (measured on prikk
/// 0.55.0, handoff 004 P15): one error, with prikk's own recommendation.
const DOCTOR_CLEANUP_PENDING: &str = "\
doctor repository: /srv/r/.prikk
verified repository: /srv/r/.prikk
ref publication issues: 1
ref-publication [PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING]: pointer and log agree but matching active publication state remains
trailing partial WAL bytes: 0
error [PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING]: pointer and log agree but matching active publication state remains
  recommendation: run signer-backed `prikk seal --allow-no-audit` for the affected ref; doctor does not sign or append
issue summary: errors=1, warnings=0, info=0
";

#[test]
fn a_pending_cleanup_is_read_and_only_exactly_that_one_error_is_it() {
    let r = parse_doctor_output(DOCTOR_CLEANUP_PENDING).unwrap();
    assert_eq!((r.errors, r.warnings, r.info), (1, 0, 0));
    assert!(nth(&r.diagnostics, 0).is_cleanup_pending());
    assert!(r.is_only_cleanup_pending());
    // Not clean for recovery, and not the discard's: the plan decides what to make of it.
    assert!(!r.is_clean_for_recovery());
    assert!(!r.has_acknowledged_damage());
    // Information and unreached-object notes beside it do not change what it is.
    let notes = DOCTOR_CLEANUP_PENDING.replace(
        "issue summary: errors=1, warnings=0, info=0",
        "info [PRIKK-DOCTOR-VERIFY-OK]: done\nwarning [PRIKK-DOCTOR-UNREACHED-OBJECT]: 3 objects nothing refers to\n  recommendation: the bytes stay; no command removes them yet\nissue summary: errors=1, warnings=1, info=1",
    );
    assert!(
        parse_doctor_output(&notes)
            .unwrap()
            .is_only_cleanup_pending()
    );
    // Another error or warning beside it, a second one of its code, or the same code as a warning: not this.
    let beside = |extra: &str, counts: &str| {
        parse_doctor_output(&DOCTOR_CLEANUP_PENDING.replace(
            "issue summary: errors=1, warnings=0, info=0",
            &format!("{extra}\nissue summary: {counts}"),
        ))
        .unwrap()
    };
    assert!(
        !beside(
            "error [PRIKK-DOCTOR-OBJECT-MISSING]: an object is missing",
            "errors=2, warnings=0, info=0"
        )
        .is_only_cleanup_pending()
    );
    // The metadata debris warning is never in the way (M23, decision 1): the pending cleanup is still exactly one thing.
    assert!(
        beside(
            "warning [PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS]: stale",
            "errors=1, warnings=1, info=0"
        )
        .is_only_cleanup_pending()
    );
    assert!(
        !beside(
            "error [PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING]: again",
            "errors=2, warnings=0, info=0"
        )
        .is_only_cleanup_pending()
    );
    let weak = "doctor repository: /x\nwarning [PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING]: x\nissue summary: errors=0, warnings=1, info=0\n";
    assert!(!parse_doctor_output(weak).unwrap().is_only_cleanup_pending());
    // And a clean report, or one for another error, is not it.
    assert!(
        !parse_doctor_output(DOCTOR_OK)
            .unwrap()
            .is_only_cleanup_pending()
    );
    assert!(
        !parse_doctor_output(DOCTOR_DAMAGED)
            .unwrap()
            .is_only_cleanup_pending()
    );
}

/// The report of a `branch create` killed after it published the ref's pointer and before it appended the ref log
/// (measured on prikk 0.55.0): one error, whose recommendation is `ref complete`, not `seal` (handoff 005 K4).
const DOCTOR_LEAD: &str = "\
doctor repository: /srv/r/.prikk
verified repository: /srv/r/.prikk
ref publication issues: 1
trailing partial ref log bytes: 0
error [PRIKK-VERIFY-REF-POINTER-LEADS-LOG]: authoritative pointer leads committed ref log by one transition; run `prikk ref complete heads/draft`
  recommendation: run `prikk ref complete heads/draft`; doctor does not sign or append
error: doctor found repository health errors
issue summary: errors=1, warnings=0, info=0
";

#[test]
fn an_interrupted_publication_is_read_and_only_exactly_that_one_error_of_one_ref_is_it() {
    let r = parse_doctor_output(DOCTOR_LEAD).unwrap();
    assert_eq!((r.errors, r.warnings, r.info), (1, 0, 0));
    assert_eq!(nth(&r.diagnostics, 0).lead_ref(), Some("heads/draft"));
    assert_eq!(r.only_ref_lead(), Some("heads/draft"));
    // It is not a pending cleanup (the `seal` row), and not the discard's.
    assert!(!r.is_only_cleanup_pending());
    assert!(!nth(&r.diagnostics, 0).is_cleanup_pending());
    assert!(!r.has_acknowledged_damage());
    // Information and unreached-object notes beside it do not change what it is.
    let notes = DOCTOR_LEAD.replace(
        "issue summary: errors=1, warnings=0, info=0",
        "info [PRIKK-DOCTOR-VERIFY-OK]: done\nwarning [PRIKK-DOCTOR-UNREACHED-OBJECT]: 3 objects nothing refers to\n  recommendation: the bytes stay; no command removes them yet\nissue summary: errors=1, warnings=1, info=1",
    );
    assert_eq!(
        parse_doctor_output(&notes).unwrap().only_ref_lead(),
        Some("heads/draft")
    );
    // Another error or warning beside it, or a second lead, is not exactly it.
    let beside = |extra: &str, counts: &str| {
        parse_doctor_output(&DOCTOR_LEAD.replace(
            "issue summary: errors=1, warnings=0, info=0",
            &format!("{extra}\nissue summary: {counts}"),
        ))
        .unwrap()
    };
    assert_eq!(
        beside(
            "error [PRIKK-DOCTOR-OBJECT-MISSING]: an object is missing",
            "errors=2, warnings=0, info=0"
        )
        .only_ref_lead(),
        None
    );
    // The metadata debris warning is never in the way (M23, decision 1).
    assert_eq!(
        beside(
            "warning [PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS]: stale",
            "errors=1, warnings=1, info=0"
        )
        .only_ref_lead(),
        Some("heads/draft")
    );
    // An error of that code is not the debris, and still counts.
    assert_eq!(
        beside(
            "error [PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS]: stale",
            "errors=2, warnings=0, info=0"
        )
        .only_ref_lead(),
        None
    );
    let second = "error [PRIKK-VERIFY-REF-POINTER-LEADS-LOG]: authoritative pointer leads committed ref log by one transition; run `prikk ref complete heads/other`\n  recommendation: run `prikk ref complete heads/other`; doctor does not sign or append";
    assert_eq!(
        beside(second, "errors=2, warnings=0, info=0").only_ref_lead(),
        None
    );
    // The same code as a warning, with another recommendation, or with a message that names another ref: not it.
    let weak = DOCTOR_LEAD
        .replace(
            "error [PRIKK-VERIFY-REF-POINTER",
            "warning [PRIKK-VERIFY-REF-POINTER",
        )
        .replace("errors=1, warnings=0", "errors=0, warnings=1");
    let weak = parse_doctor_output(&weak).unwrap();
    assert_eq!(nth(&weak.diagnostics, 0).lead_ref(), None);
    assert_eq!(weak.only_ref_lead(), None);
    let reworded = DOCTOR_LEAD.replace(
        "run `prikk ref complete heads/draft`; doctor does not sign or append",
        "run signer-backed `prikk seal --allow-no-audit` for the affected ref",
    );
    assert_eq!(
        parse_doctor_output(&reworded).unwrap().only_ref_lead(),
        None
    );
    let elsewhere = DOCTOR_LEAD.replace(
        "one transition; run `prikk ref complete heads/draft`",
        "one transition; run `prikk ref complete heads/other`",
    );
    assert_eq!(
        parse_doctor_output(&elsewhere).unwrap().only_ref_lead(),
        None
    );
    let odd = DOCTOR_LEAD.replace("heads/draft", "heads/x y");
    assert_eq!(parse_doctor_output(&odd).unwrap().only_ref_lead(), None);
    let none = DOCTOR_LEAD.replace("complete heads/draft`", "complete `");
    assert_eq!(parse_doctor_output(&none).unwrap().only_ref_lead(), None);
    let other_code = DOCTOR_LEAD.replace(
        "PRIKK-VERIFY-REF-POINTER-LEADS-LOG",
        "PRIKK-VERIFY-REF-DIVERGENCE",
    );
    let other_code = parse_doctor_output(&other_code).unwrap();
    assert_eq!(nth(&other_code.diagnostics, 0).lead_ref(), None);
    assert_eq!(other_code.only_ref_lead(), None);
    // And a clean report, or one for a pending cleanup, has none.
    assert_eq!(
        parse_doctor_output(DOCTOR_OK).unwrap().only_ref_lead(),
        None
    );
    assert_eq!(
        parse_doctor_output(DOCTOR_CLEANUP_PENDING)
            .unwrap()
            .only_ref_lead(),
        None
    );
}

/// The same state as [`DOCTOR_LEAD`] on prikk 0.59.0 (measured; ledger PK-49): `seal` is named first, and `ref complete`
/// beside it as the way that finishes the publication alone.
const DOCTOR_LEAD_059: &str = "\
doctor repository: /srv/r/.prikk
verified repository: /srv/r/.prikk
ref publication issues: 1
trailing partial ref log bytes: 0
error [PRIKK-VERIFY-REF-POINTER-LEADS-LOG]: authoritative pointer leads committed ref log by one transition; run `prikk seal --allow-no-audit`: it finishes the publication and the queue, and needs a maintainer key adopted here; `prikk ref complete heads/draft` would finish the publication alone, needs the same key, and leaves the `seal` still due
  recommendation: run `prikk seal --allow-no-audit`: it finishes the publication and the queue, and needs a maintainer key adopted here; `prikk ref complete heads/draft` would finish the publication alone, needs the same key, and leaves the `seal` still due; doctor does not sign or append
error: doctor found repository health errors
issue summary: errors=1, warnings=0, info=0
";

#[test]
fn prikk_0_59_0s_words_for_an_interrupted_publication_name_the_same_ref_and_only_when_exact() {
    let r = parse_doctor_output(DOCTOR_LEAD_059).unwrap();
    assert_eq!(nth(&r.diagnostics, 0).lead_ref(), Some("heads/draft"));
    assert_eq!(r.only_ref_lead(), Some("heads/draft"));
    assert!(r.diagnostics.iter().all(|d| d.is_publication_lead()));
    assert!(!r.is_only_cleanup_pending());
    // The message and the recommendation must name the same ref.
    let elsewhere = DOCTOR_LEAD_059.replacen("heads/draft", "heads/other", 1);
    assert_eq!(
        parse_doctor_output(&elsewhere).unwrap().only_ref_lead(),
        None
    );
    // The recommendation alone, or the message alone, is not enough.
    let message_only = DOCTOR_LEAD_059.replace(
        "still due; doctor does not sign or append",
        "still due; something else",
    );
    assert_eq!(
        parse_doctor_output(&message_only).unwrap().only_ref_lead(),
        None
    );
    // Any word of the sentence changed, and it is not the one prikk said.
    for (from, to) in [
        ("needs the same key", "needs no key"),
        ("leaves the `seal` still due", "leaves nothing due"),
        (
            "finishes the publication and the queue",
            "finishes the queue",
        ),
        ("prikk seal --allow-no-audit", "prikk seal"),
        (
            "`prikk ref complete heads/draft` would",
            "`prikk ref complete heads/draft --force` would",
        ),
        (
            "`prikk ref complete heads/draft` would",
            "`prikk ref complete heads/x y` would",
        ),
        (
            "`prikk ref complete heads/draft` would",
            "`prikk ref complete ` would",
        ),
    ] {
        let changed = DOCTOR_LEAD_059.replace(from, to);
        assert_eq!(
            parse_doctor_output(&changed).unwrap().only_ref_lead(),
            None,
            "{from} -> {to}"
        );
    }
    // A warning of that code is not the error.
    let weak = DOCTOR_LEAD_059
        .replace("error [PRIKK-VERIFY", "warning [PRIKK-VERIFY")
        .replace("errors=1, warnings=0", "errors=0, warnings=1");
    assert_eq!(parse_doctor_output(&weak).unwrap().only_ref_lead(), None);
}

/// The sentence of prikk 0.70.0 (measured; ledger PK-64): `ref complete` first, with the way for a repository that has
/// no maintainer key, and the ref named twice.
const SENTENCE_070: &str = "run `prikk ref complete heads/draft` (it signs: it needs a maintainer key adopted here); a repository without one runs the cut `prikk bundle import --adopt` (or `prikk archive import --adopt`) again, with that bundle or archive or any `--with-ref-log` bundle that carries the record of the state heads/draft's pointer leads the log by";

/// The report of the same state as [`DOCTOR_LEAD`] on prikk 0.70.0, with the sentence the message ends with and the one
/// the recommendation says (prikk prints one sentence twice; a test may tell them apart).
fn doctor_070(message: &str, recommendation: &str) -> String {
    format!(
        "\
doctor repository: /srv/r/.prikk
verified repository: /srv/r/.prikk
ref publication issues: 1
trailing partial ref log bytes: 0
error [PRIKK-VERIFY-REF-POINTER-LEADS-LOG]: authoritative pointer leads committed ref log by one transition; {message}
  recommendation: {recommendation}; doctor does not sign or append
error: doctor found repository health errors
issue summary: errors=1, warnings=0, info=0
"
    )
}

/// What the `only_ref_lead` of a report of [`doctor_070`] is.
fn lead_070(message: &str, recommendation: &str) -> Option<String> {
    parse_doctor_output(&doctor_070(message, recommendation))
        .unwrap()
        .only_ref_lead()
        .map(str::to_owned)
}

#[test]
fn prikk_0_70_0s_words_for_an_interrupted_publication_name_the_same_ref_twice_and_only_when_exact()
{
    let text = doctor_070(SENTENCE_070, SENTENCE_070);
    let r = parse_doctor_output(&text).unwrap();
    assert_eq!(nth(&r.diagnostics, 0).lead_ref(), Some("heads/draft"));
    assert_eq!(r.only_ref_lead(), Some("heads/draft"));
    assert!(r.diagnostics.iter().all(|d| d.is_publication_lead()));
    assert!(!r.is_only_cleanup_pending());
    // The two names of the ref in the recommendation must be one, and the message must say the same sentence.
    for (from, to) in [
        ("complete heads/draft` (it", "complete heads/other` (it"),
        ("state heads/draft's pointer", "state heads/other's pointer"),
    ] {
        let elsewhere = SENTENCE_070.replace(from, to);
        assert_ne!(elsewhere, SENTENCE_070, "{from} is not in the sentence");
        assert_eq!(lead_070(&elsewhere, &elsewhere), None, "{from} -> {to}");
        assert_eq!(lead_070(SENTENCE_070, &elsewhere), None, "{from} -> {to}");
        assert_eq!(lead_070(&elsewhere, SENTENCE_070), None, "{from} -> {to}");
    }
    let other = SENTENCE_070.replace("heads/draft", "heads/other");
    assert_eq!(lead_070(&other, &other).as_deref(), Some("heads/other"));
    assert_eq!(lead_070(&other, SENTENCE_070), None);
    assert_eq!(lead_070(SENTENCE_070, &other), None);
    // The recommendation alone is not enough: a message cut short, or of the other prikks' words, is not it.
    for short in [
        "run `prikk ref complete heads/draft`",
        "run `prikk ref complete heads/draft` (it signs: it needs a maintainer key adopted here)",
        "",
    ] {
        assert_eq!(lead_070(short, SENTENCE_070), None, "{short}");
    }
    // Any word changed, taken out or put in, in the recommendation, in the message, or in both: not the sentence prikk
    // said.
    for (from, to) in [
        ("(it signs:", "(it does not sign:"),
        ("it needs a maintainer key adopted here", "it needs a key"),
        (
            "a repository without one runs",
            "a repository with one runs",
        ),
        (
            "the cut `prikk bundle import --adopt`",
            "the cut `prikk bundle import`",
        ),
        (
            "(or `prikk archive import --adopt`)",
            "(or `prikk archive import`)",
        ),
        ("again, with that bundle", "again, with this bundle"),
        ("or any `--with-ref-log` bundle", "or any bundle"),
        (
            "that carries the record of the state",
            "that carries the state",
        ),
        ("'s pointer leads the log by", "'s pointer leads the log"),
        (
            "'s pointer leads the log by",
            "'s pointer trails the log by",
        ),
        (
            "`prikk ref complete heads/draft` (it",
            "`prikk ref complete heads/draft --force` (it",
        ),
        (
            "`prikk ref complete heads/draft` (it",
            "`prikk ref complete heads/x y` (it",
        ),
        ("log by", "log by one"),
    ] {
        let changed = SENTENCE_070.replace(from, to);
        assert_ne!(changed, SENTENCE_070, "{from} is not in the sentence");
        assert_eq!(lead_070(&changed, &changed), None, "{from} -> {to}");
        assert_eq!(lead_070(SENTENCE_070, &changed), None, "{from} -> {to}");
        assert_eq!(lead_070(&changed, SENTENCE_070), None, "{from} -> {to}");
    }
    // Cut short after the first clause, or before the second name; or with no ref at all; or followed by more.
    for cut in [
        "run `prikk ref complete heads/draft` (it signs: it needs a maintainer key adopted here)",
        "run `prikk ref complete heads/draft` (it signs: it needs a maintainer key adopted here); a repository without one runs the cut `prikk bundle import --adopt` (or `prikk archive import --adopt`) again, with that bundle or archive or any `--with-ref-log` bundle that carries the record of the state heads/draft",
    ] {
        assert_eq!(lead_070(cut, cut), None, "{cut}");
    }
    let blank = SENTENCE_070.replace("heads/draft", "");
    assert_eq!(lead_070(&blank, &blank), None);
    let more = format!("{SENTENCE_070} and more");
    assert_eq!(lead_070(&more, &more), None);
    let after = text.replace(
        "doctor does not sign or append\n",
        "doctor does not sign or append; and more\n",
    );
    assert_eq!(parse_doctor_output(&after).unwrap().only_ref_lead(), None);
    // A warning of that code is not the error.
    let weak = text
        .replace("error [PRIKK-VERIFY", "warning [PRIKK-VERIFY")
        .replace("errors=1, warnings=0", "errors=0, warnings=1");
    assert_eq!(parse_doctor_output(&weak).unwrap().only_ref_lead(), None);
    // The words of one prikk are not mixed with another's: 0.55.0's recommendation under 0.70.0's message, and the
    // other way about.
    let short = "run `prikk ref complete heads/draft`";
    assert_eq!(lead_070(SENTENCE_070, short), None);
    assert_eq!(lead_070(short, SENTENCE_070), None);
    assert_eq!(lead_070(short, short).as_deref(), Some("heads/draft"));
}

/// What `prikk ref complete heads/draft --plan-only` printed on prikk 0.55.0 for the state above.
const COMPLETION_PLAN: &str = "\
ref: heads/draft
leading RefState: a64ea6edd4260601ff2f85055bc97b9c2c02a02d7e9bf4c746ed199888428d25
original signer: ed25519-d03c81318ad222b9
target: 69ed41554bd1003a73f321d29df1e2c2b1ea0746c60b758cb51f590ecf337f82 (Branch)
log tip: (none -- first publication for this ref)
sequence: 1
completing key: ed25519-d03c81318ad222b9
partial tail to remove: 0 byte(s)
";

#[test]
fn what_ref_complete_would_write_is_read_strictly() {
    let p = parse_completion_plan(COMPLETION_PLAN, None).unwrap();
    assert_eq!(p.ref_name, "heads/draft");
    assert_eq!(
        p.target,
        "69ed41554bd1003a73f321d29df1e2c2b1ea0746c60b758cb51f590ecf337f82"
    );
    assert_eq!(p.kind, "Branch");
    assert_eq!(p.log_tip, None);
    assert_eq!(p.sequence, 1);
    assert_eq!(p.partial_tail_bytes, 0);
    // A log tip that is an id is an id; a partial tail is a number.
    let later = COMPLETION_PLAN
        .replace("(none -- first publication for this ref)", &"c".repeat(64))
        .replace("sequence: 1", "sequence: 4")
        .replace("0 byte(s)", "17 byte(s)");
    let later = parse_completion_plan(&later, None).unwrap();
    assert_eq!(later.log_tip, Some("c".repeat(64)));
    assert_eq!((later.sequence, later.partial_tail_bytes), (4, 17));
    // Every shape that is not exactly this is refused, and nothing is concluded from it.
    let target_line =
        "target: 69ed41554bd1003a73f321d29df1e2c2b1ea0746c60b758cb51f590ecf337f82 (Branch)";
    for (what, text) in [
        ("empty", String::new()),
        (
            "a line missing",
            COMPLETION_PLAN.replace("sequence: 1\n", ""),
        ),
        (
            "lines in another order",
            COMPLETION_PLAN.replace(
                "sequence: 1\ncompleting key: ed25519-d03c81318ad222b9\n",
                "completing key: ed25519-d03c81318ad222b9\nsequence: 1\n",
            ),
        ),
        (
            "a line added",
            format!("{COMPLETION_PLAN}note: something\n"),
        ),
        (
            "a leading id that is short",
            COMPLETION_PLAN.replace("a64ea6edd4260601", "a64ea6ed"),
        ),
        (
            "a target in capitals",
            COMPLETION_PLAN.replace(target_line, &target_line.to_uppercase()),
        ),
        (
            "a target with no kind",
            COMPLETION_PLAN.replace(" (Branch)", ""),
        ),
        (
            "a log tip that is neither",
            COMPLETION_PLAN.replace("(none -- first publication for this ref)", "unknown"),
        ),
        (
            "a sequence that is not a number",
            COMPLETION_PLAN.replace("sequence: 1", "sequence: first"),
        ),
        (
            "a partial tail that is not a count",
            COMPLETION_PLAN.replace("0 byte(s)", "none"),
        ),
        (
            "an error",
            "error: heads/draft has no pointer; nothing to complete\n".to_owned(),
        ),
    ] {
        assert!(parse_completion_plan(&text, None).is_err(), "{what}");
    }
}

/// The ninth line prikk 0.60.0 prints after those eight (RFC 172 §2; ledger PK-54 (a)), **as measured** on the released
/// binary by the signer's own call (the seed in the signer's directory, the key id inklkunn's label for the wiki's
/// maintainer key).
const SEED_LINE_0_60: &str = "the real run needs: the maintainer seed at /dev/shm/inklkunn-rc-1176327-view-lead/inklkunn-seeds-599963f0a468ac1395fcbf229a36b39e/maintainer.seed (found; a plan does not read it, and the real run refuses if it cannot), which signs as inklkunn-01a22ea9-5ef7-76d7-96e3-2579fcb0b6dc-maintainer";
/// The label that line names.
const LABEL_0_60: &str = "inklkunn-01a22ea9-5ef7-76d7-96e3-2579fcb0b6dc-maintainer";

/// The plan of prikk 0.60.0: [`COMPLETION_PLAN`] for the label key, then the measured ninth line.
fn plan_0_60() -> String {
    format!(
        "{}{SEED_LINE_0_60}\n",
        COMPLETION_PLAN.replace(
            "completing key: ed25519-d03c81318ad222b9",
            &format!("completing key: {LABEL_0_60}"),
        )
    )
}

#[test]
fn the_ninth_line_of_prikk_0_60_0_is_read_from_0_60_0_and_nowhere_else() {
    let v = |minor| Some((0, minor, 0));
    let text = plan_0_60();
    // From 0.60.0 on, the one line is read and dropped: the plan is the one the eight lines say. The path in it is
    // not read.
    for running in [v(60), Some((0, 60, 3)), Some((0, 61, 0)), Some((1, 0, 0))] {
        let p = parse_completion_plan(&text, running).unwrap();
        assert_eq!(p, parse_completion_plan(COMPLETION_PLAN, None).unwrap());
    }
    let elsewhere = text.replace("/dev/shm/", "/srv/keys with spaces/");
    assert!(parse_completion_plan(&elsewhere, v(60)).is_ok());
    // Before 0.60.0 no prikk prints it, so a text with it is not prikk's: refused, on every older prikk, and where the
    // version is not known (an unknown prikk is never read as a new one).
    for older in [v(54), v(55), v(57), v(58), v(59), Some((0, 59, 9))] {
        assert!(parse_completion_plan(&text, older).is_err(), "{older:?}");
    }
    assert!(parse_completion_plan(&text, None).is_err());
    // The eight lines alone stay readable on every prikk, 0.60.0 included (a stand-in's text, or a later prikk that
    // drops the line).
    assert!(parse_completion_plan(COMPLETION_PLAN, v(60)).is_ok());
}

#[test]
fn nothing_but_that_one_line_is_read_after_the_eighth() {
    let v = Some((0, 60, 0));
    let text = plan_0_60();
    let other_key = text.replace(
        &format!("signs as {LABEL_0_60}"),
        "signs as ed25519-0000000000000000",
    );
    let not_found = text.replace(
        "(found; a plan does not read it, and the real run refuses if it cannot)",
        "(not found)",
    );
    for (what, bad) in [
        ("the line twice", format!("{text}{SEED_LINE_0_60}\n")),
        ("another line after it", format!("{text}note: something\n")),
        ("another line instead of it", format!("{}note: something\n", text.replace(SEED_LINE_0_60, ""))),
        ("a key the plan does not name", other_key),
        ("a seed prikk did not find", not_found),
        (
            "no path",
            text.replace("seed at /dev/shm/inklkunn-rc-1176327-view-lead/inklkunn-seeds-599963f0a468ac1395fcbf229a36b39e/maintainer.seed (", "seed at ("),
        ),
        ("a path with a control character", text.replace("maintainer.seed", "maintainer\u{7}.seed")),
        ("a line that only starts as it does", text.replace(", which signs as", ", which also signs as")),
        ("the words changed", text.replace("the real run needs:", "the real run requires:")),
        ("the line before the eighth", {
            let mut lines: Vec<&str> = text.lines().collect();
            let ninth = lines.pop().unwrap();
            lines.insert(7, ninth);
            format!("{}\n", lines.join("\n"))
        }),
    ] {
        assert!(parse_completion_plan(&bad, v).is_err(), "{what}");
    }
}

/// The `doctor` of prikk 0.56.0, measured (maintenance handoff M3): the unreached-object warning now also names a
/// blob or a patch, with the same code and the same recommendation. Recovery reads it as the note it has always been.
const DOCTOR_UNREACHED_BLOB_0_56: &str = "\
doctor repository: /srv/r/.prikk
verified repository: /srv/r/.prikk
unreached objects: 1
warning: blob 26b3c6e55b9ee20f35bb60eb9503c2c04f3113af9b9efe5a94c1ef00f1e62375 is reached by nothing in this repository -- its publication trust was not checked; the bytes stay, and no command removes them yet
warning [PRIKK-DOCTOR-UNREACHED-OBJECT]: blob 26b3c6e55b9ee20f35bb60eb9503c2c04f3113af9b9efe5a94c1ef00f1e62375 is reached by nothing in this repository; its publication trust was not checked
  recommendation: the bytes stay; no command removes them yet
info [PRIKK-DOCTOR-VERIFY-OK]: repository structural verification scan completed
  recommendation: review the remaining diagnostics before deciding whether action is required
issue summary: errors=0, warnings=1, info=1
";

/// The `doctor` of prikk 0.57.0, measured: a blob or a patch that nothing reaches is one **information** line with a
/// new code, and the per-object warning stays for a block or a ref state only.
const DOCTOR_UNREACHED_CONTENT_0_57: &str = "\
doctor repository: /srv/r/.prikk
verified repository: /srv/r/.prikk
unreached objects: 1
unreached content: 1 object(s) (0 patch(es), 1 blob(s)) that nothing reaches -- content left behind by a commit taken back (`prikk uncommit`), a received ref removed, a rolled-back block, discarded commits, or an import that was refused or interrupted; they are harmless, and no command removes them yet
info [PRIKK-DOCTOR-UNREACHED-CONTENT]: unreached content: 1 object(s) (0 patch(es), 1 blob(s)) that nothing reaches -- content left behind by a commit taken back (`prikk uncommit`), a received ref removed, a rolled-back block, discarded commits, or an import that was refused or interrupted; they are harmless, and no command removes them yet
  recommendation: nothing to do; the bytes stay until a command that reclaims them exists
info [PRIKK-DOCTOR-VERIFY-OK]: repository structural verification scan completed
  recommendation: review the remaining diagnostics before deciding whether action is required
issue summary: errors=0, warnings=0, info=2
";

#[test]
fn prikk_0_56_and_0_57_report_unreached_content_in_shapes_recovery_does_not_stop_at() {
    // 0.56.0: the warning of a blob (or a patch) is the unreached-object note, counted and not blocking.
    let r = parse_doctor_output(DOCTOR_UNREACHED_BLOB_0_56).unwrap();
    assert_eq!((r.errors, r.warnings, r.info), (0, 1, 1));
    assert_eq!(r.unreached_notes(), 1);
    assert!(r.is_clean_for_recovery());
    assert!(r.others().is_empty());
    // 0.57.0: information only, so nothing in the way and nothing to count as a warning.
    let r = parse_doctor_output(DOCTOR_UNREACHED_CONTENT_0_57).unwrap();
    assert_eq!((r.errors, r.warnings, r.info), (0, 0, 2));
    assert_eq!(r.unreached_notes(), 0);
    assert!(r.is_clean_for_recovery());
    assert!(r.others().is_empty());
}

/// The `doctor` of prikk 0.60.0 over a repository that holds received history signed by a key it has not adopted
/// (measured: a bundle of another repository imported without `--adopt`; ledger PK-54 (c)): two **information** lines of one
/// new code, where 0.59.0 said errors of `PRIKK-TRUST-PUBLICATION-UNTRUSTED`.
const DOCTOR_RECEIVED_UNADOPTED_0_60: &str = "\
doctor repository: /srv/r/.prikk
verified repository: /srv/r/.prikk
checked publication trust records: 2
publication trust issues: 0
received history signed by unadopted keys: 2
received-unadopted [PRIKK-TRUST-RECEIVED-UNADOPTED]: received history signed by ed25519-3ab1cd61bbd85e10, which this repository has not adopted, is not verified
received-unadopted [PRIKK-TRUST-RECEIVED-UNADOPTED]: received history signed by ed25519-3ab1cd61bbd85e10, which this repository has not adopted, is not verified
info [PRIKK-TRUST-RECEIVED-UNADOPTED]: received history signed by ed25519-3ab1cd61bbd85e10, which this repository has not adopted, is not verified (block 094153d69039ac52a5521ef165819fd10c029be7cd12865c59229d0e2f3d28be); to trust it, adopt the key with `prikk trust maintainer add --key-id ed25519-3ab1cd61bbd85e10 --public-key <hex>` and run `prikk verify` again, or forget it with `prikk received remove`
  recommendation: nothing to repair: adopting the key (the owner's act) is the only change, and doctor will not auto-trust keys
info [PRIKK-TRUST-RECEIVED-UNADOPTED]: received history signed by ed25519-3ab1cd61bbd85e10, which this repository has not adopted, is not verified (ref-state a8f2f8ef44abaaba7653c11f728be1ed95cb4779092b4c27cb05fd01fdc61382); to trust it, adopt the key with `prikk trust maintainer add --key-id ed25519-3ab1cd61bbd85e10 --public-key <hex>` and run `prikk verify` again, or forget it with `prikk received remove`
  recommendation: nothing to repair: adopting the key (the owner's act) is the only change, and doctor will not auto-trust keys
info [PRIKK-DOCTOR-VERIFY-OK]: repository structural verification scan completed
  recommendation: review the remaining diagnostics before deciding whether action is required
issue summary: errors=0, warnings=0, info=3
";

#[test]
fn received_history_from_an_unadopted_key_is_information_for_doctor_and_never_a_finding_that_recovery_acts_on()
 {
    let r = parse_doctor_output(DOCTOR_RECEIVED_UNADOPTED_0_60).unwrap();
    assert_eq!((r.errors, r.warnings, r.info), (0, 0, 3));
    assert_eq!(r.diagnostics.len(), 3);
    assert_eq!(
        r.diagnostics.first().map(|d| d.severity),
        Some(Severity::Info)
    );
    // Nothing in it is an interrupted publication, an excused publication finding or an error: recovery has nothing to
    // do about it (the repository is not called verified for it all the same: that is `verify`'s reading, in the driver).
    assert_eq!(r.only_ref_lead(), None);
    assert!(r.is_clean_for_recovery());
    assert!(r.others().is_empty());
    let (without, taken) = r.without_excused_publication_findings(|_, _| true);
    assert_eq!(taken, 0);
    assert_eq!(without, r);
}

/// The listing of prikk 0.57.0 for a lock it wrote itself: one more detail line, the holder's start time, between the
/// pid and the liveness (0.55.0 and 0.56.0 print none).
const UNLOCK_0_57: &str = "\
/srv/r/.prikk/active/default/active.lock
  kind: active
  recorded pid: 408657
  recorded start: 98765
  liveness: does not appear to be running: no process has the recorded pid; not proof it is safe to clear

liveness is advisory only: \"does not appear to be running\" and \"unknown\" are NOT proof it is safe to clear. Clear a lock only if you have independently confirmed the process that created it is gone.
";

#[test]
fn the_unlock_listing_of_prikk_0_57_with_the_holders_start_time_is_read_and_the_start_is_not_used()
{
    let locks = parse_unlock_output(UNLOCK_0_57).unwrap();
    assert_eq!(locks.len(), 1);
    assert_eq!(nth(&locks, 0).kind, "active");
    assert_eq!(nth(&locks, 0).recorded_pid, 408_657);
    assert!(
        nth(&locks, 0)
            .liveness
            .starts_with("does not appear to be running")
    );
    // The same listing without the line (0.55.0, 0.56.0, and 0.57.0 for a lock an older prikk wrote) reads the same.
    let without = UNLOCK_0_57.replace("  recorded start: 98765\n", "");
    assert_eq!(parse_unlock_output(&without).unwrap(), locks);
    // The line is accepted in one place only, and only with a value: anything else is a shape this does not know.
    for bad in [
        UNLOCK_0_57.replace("  recorded start: 98765\n", "  recorded start: \n"),
        UNLOCK_0_57.replace(
            "  recorded start: 98765\n",
            "  recorded start: 1\n  recorded start: 2\n",
        ),
        UNLOCK_0_57
            .replace("  recorded start: 98765\n", "")
            .replace(
                "  kind: active\n",
                "  recorded start: 98765\n  kind: active\n",
            ),
    ] {
        assert!(parse_unlock_output(&bad).is_err(), "{bad:?}");
    }
}

#[test]
fn a_lock_body_prikk_0_57_calls_incomplete_is_not_read_as_a_lock_with_a_pid() {
    // An empty lock file, measured on 0.57.0 (0.55.0 and 0.56.0 print `(unparseable)`): no pid, and so no lock recovery
    // reads. The listing is refused whole and nothing is concluded from it; the runbook's step is the person's.
    let empty = "\
/srv/r/.prikk/active/default/active.lock
  kind: unknown
  recorded pid: (not read: the lock body is incomplete)
  liveness: unknown: the lock body is incomplete: still being written, or damaged; not proof it is safe to clear

liveness is advisory only: x
";
    let err = parse_unlock_output(empty).unwrap_err();
    assert!(err.contains("a recorded pid is not a number"), "{err}");
}

/// ``prikk uncommit <patch> --plan-only`` of a 0.57.0 build, measured (the message and the paths are invented).
const UNCOMMIT_PLAN: &str = "\
commit 3aa5ec44bf476bc227a0ea4f8d55a4dc6d507819dd9c23d625cb555b83fe8156 (sequence 1 on heads/main)
message: A change
  edit-text pages/Home.md -- the worktree still has it; the next `prikk commit` authors it again
it leaves the queue and is kept in the recovery log (491 bytes); 0 queued commits remain
your files in the worktree are not changed
the worktree's record is brought up to date with the queue
the queue is empty: its owner is cleared, as `seal` clears it
plan only -- nothing written
";

const UNCOMMIT_ID: &str = "3aa5ec44bf476bc227a0ea4f8d55a4dc6d507819dd9c23d625cb555b83fe8156";

#[test]
fn the_plan_of_uncommit_is_read_strictly_and_kept_for_the_person_who_decides() {
    let plan = parse_uncommit_plan(UNCOMMIT_PLAN, UNCOMMIT_ID).unwrap();
    assert_eq!(plan.patch_id, UNCOMMIT_ID);
    assert_eq!(plan.target, "heads/main");
    // Everything between the first line and the last, as prikk printed it.
    assert_eq!(plan.lines.len(), 6);
    assert_eq!(nth(&plan.lines, 0), "message: A change");
    assert!(nth(&plan.lines, 5).starts_with("the queue is empty"));
    // For a patch other than the one asked about, a plan that does not end as a plan, and every shape it is not.
    let other = "ab".repeat(32);
    for (what, text, id) in [
        ("another patch", UNCOMMIT_PLAN.to_owned(), other.as_str()),
        ("empty", String::new(), UNCOMMIT_ID),
        (
            "not a plan: it did it",
            UNCOMMIT_PLAN.replace("plan only -- nothing written", "commit taken back"),
            UNCOMMIT_ID,
        ),
        (
            "no first line",
            UNCOMMIT_PLAN.replacen("commit 3aa5", "patch 3aa5", 1),
            UNCOMMIT_ID,
        ),
        (
            "no sequence",
            UNCOMMIT_PLAN.replace("(sequence 1 on heads/main)", "(on heads/main)"),
            UNCOMMIT_ID,
        ),
        (
            "a sequence that is not a number",
            UNCOMMIT_PLAN.replace("sequence 1 on", "sequence x on"),
            UNCOMMIT_ID,
        ),
        (
            "an empty ref",
            UNCOMMIT_PLAN.replace("on heads/main)", "on )"),
            UNCOMMIT_ID,
        ),
        (
            "text after the last line",
            format!("{UNCOMMIT_PLAN}and then more\n"),
            UNCOMMIT_ID,
        ),
        (
            "an id that is not hex",
            UNCOMMIT_PLAN.replacen("3aa5", "zzzz", 1),
            "zzzz".repeat(16).as_str(),
        ),
    ] {
        assert!(parse_uncommit_plan(&text, id).is_err(), "{what}");
    }
}

#[test]
fn what_prikk_prints_of_a_commit_is_kept_short_and_without_control_characters() {
    // The commit's message is anybody's text: it is shown to a person in a terminal, so control characters (an escape
    // sequence, say) are replaced, a long line is cut, and a long plan is cut, whatever the message holds.
    let long = "x".repeat(PLAN_LINE_CHARS + 50);
    let many: String = (0..PLAN_LINES + 10)
        .map(|n| format!("  edit-text pages/P{n}.md\n"))
        .collect();
    let text = format!(
        "commit {UNCOMMIT_ID} (sequence 1 on heads/main)\nmessage: \u{1b}[31mred\u{7}\n{long}\n{many}plan only -- nothing written\n"
    );
    let plan = parse_uncommit_plan(&text, UNCOMMIT_ID).unwrap();
    assert!(plan.lines.len() <= PLAN_LINES);
    assert_eq!(nth(&plan.lines, 0), "message: ?[31mred?");
    assert!(plan.lines.iter().all(|l| !l.chars().any(char::is_control)));
    assert!(
        plan.lines
            .iter()
            .all(|l| l.chars().count() <= PLAN_LINE_CHARS + 1)
    );
    assert!(
        nth(&plan.lines, 1).ends_with('…'),
        "{}",
        nth(&plan.lines, 1)
    );
}

#[test]
fn what_prikk_prints_of_a_commit_has_its_direction_characters_replaced_too() {
    // Maintenance M7 (the characters of handoff 005's K14 and K23): a message that holds a right-to-left override or
    // the Arabic letter mark could make a line of the preview read as another, so each is replaced, and only those.
    let direction = [
        '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}',
        '\u{2068}', '\u{2069}', '\u{200e}', '\u{200f}', '\u{061c}',
    ];
    let text_neighbours = [
        '\u{200b}', '\u{200c}', '\u{200d}', '\u{2065}', '\u{206a}', '\u{061b}', '\u{061d}',
    ];
    for c in direction {
        assert!(is_direction_or_format(c), "{c:?}");
        let text = format!(
            "commit {UNCOMMIT_ID} (sequence 1 on heads/main)\nmessage: a{c}b\nplan only -- nothing written\n"
        );
        let plan = parse_uncommit_plan(&text, UNCOMMIT_ID).unwrap();
        assert_eq!(nth(&plan.lines, 0), "message: a?b", "{c:?}");
    }
    for c in text_neighbours {
        assert!(!is_direction_or_format(c), "{c:?}");
        let text = format!(
            "commit {UNCOMMIT_ID} (sequence 1 on heads/main)\nmessage: a{c}b\nplan only -- nothing written\n"
        );
        let plan = parse_uncommit_plan(&text, UNCOMMIT_ID).unwrap();
        assert_eq!(nth(&plan.lines, 0), &format!("message: a{c}b"), "{c:?}");
    }
}

#[test]
fn the_line_separators_are_replaced_as_everywhere_else_text_is_shown_as_one_line() {
    // Maintenance M19 (finding R-g): U+2028 and U+2029 end a line for readers that split on them, so one line of prikk's
    // output could show as two. They are replaced like the control characters, by the one definition the message, the
    // trail, the labels and the display names share.
    for c in ['\u{2028}', '\u{2029}'] {
        assert!(inklkunn_store::record::is_line_or_control(c), "{c:?}");
        let text = format!(
            "commit {UNCOMMIT_ID} (sequence 1 on heads/main)\nmessage: a{c}b\nplan only -- nothing written\n"
        );
        let plan = parse_uncommit_plan(&text, UNCOMMIT_ID).unwrap();
        assert_eq!(nth(&plan.lines, 0), "message: a?b", "{c:?}");
    }
}

#[test]
fn a_prikk_without_uncommit_is_told_by_its_exact_refusal_and_by_nothing_else() {
    let said = "error: unknown command: uncommit\n";
    assert!(uncommit_is_unknown(Some(2), said));
    // Not by the exit code alone, not by the text alone, not by another command's words.
    assert!(!uncommit_is_unknown(Some(1), said));
    assert!(!uncommit_is_unknown(
        Some(2),
        "error: unknown command: uncommitx\n"
    ));
    assert!(!uncommit_is_unknown(
        Some(2),
        "error: usage: prikk uncommit <patch-id>\n"
    ));
    assert!(!uncommit_is_unknown(None, said));
    assert!(!uncommit_is_unknown(Some(0), ""));
}

/// What prikk 0.58.0 prints for a lone metadata debris (measured on the released binary after a `seal` killed just
/// after it published): the same id as up to 0.57.0, `info` where it was `warning`, and a new recommendation.
const DOCTOR_DEBRIS_0_58: &str = "\
doctor repository: /srv/r/.prikk
info [PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS]: active WAL is empty but stale ref metadata remains for heads/main
  recommendation: nothing to do: the next `prikk commit` replaces it
info [PRIKK-DOCTOR-VERIFY-OK]: repository structural verification scan completed
  recommendation: review the remaining diagnostics before deciding whether action is required
issue summary: errors=0, warnings=0, info=2
";

#[test]
fn the_metadata_debris_is_the_same_finding_as_a_warning_and_as_information() {
    // Maintenance M52 (ledger PK-46): the id is the same on every prikk; only its severity moved, so the plan's note
    // and every decision read it alike.
    let info = parse_doctor_output(DOCTOR_DEBRIS_0_58).unwrap();
    assert_eq!((info.errors, info.warnings, info.info), (0, 0, 2));
    assert!(nth(&info.diagnostics, 0).is_metadata_debris());
    assert_eq!(nth(&info.diagnostics, 0).severity, Severity::Info);
    assert!(!nth(&info.diagnostics, 1).is_metadata_debris());
    assert!(info.others().is_empty());
    let warning = parse_doctor_output(
        &DOCTOR_DEBRIS_0_58
            .replace(
                "info [PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS]",
                "warning [PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS]",
            )
            .replace(
                "errors=0, warnings=0, info=2",
                "errors=0, warnings=1, info=1",
            ),
    )
    .unwrap();
    assert!(nth(&warning.diagnostics, 0).is_metadata_debris());
    assert_eq!(
        info.diagnostics
            .iter()
            .filter(|d| d.is_metadata_debris())
            .count(),
        warning
            .diagnostics
            .iter()
            .filter(|d| d.is_metadata_debris())
            .count()
    );
    // An error of that code is not harmless on either, and the code alone is what makes it debris.
    let error = "doctor repository: /x\nerror [PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS]: x\nissue summary: errors=1, warnings=0, info=0\n";
    assert!(!nth(&parse_doctor_output(error).unwrap().diagnostics, 0).is_metadata_debris());
    let other = "doctor repository: /x\ninfo [PRIKK-DOCTOR-SOMETHING-ELSE]: x\nissue summary: errors=0, warnings=0, info=1\n";
    assert!(!nth(&parse_doctor_output(other).unwrap().diagnostics, 0).is_metadata_debris());
    // It is in nobody's way beside a pending cleanup or an interrupted publication, at either severity: the signer's
    // two steps that ask for exactly one finding read it through the same rule as the plan (M16, M23).
    for severity in ["warning", "info"] {
        let counts = if severity == "warning" {
            "errors=1, warnings=1, info=0"
        } else {
            "errors=1, warnings=0, info=1"
        };
        let cleanup = format!(
            "doctor repository: /x\nerror [PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING]: pointer and log agree but matching active publication state remains\n  recommendation: run signer-backed `prikk seal --allow-no-audit` for the affected ref\n{severity} [PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS]: x\nissue summary: {counts}\n"
        );
        assert!(
            parse_doctor_output(&cleanup)
                .unwrap()
                .is_only_cleanup_pending(),
            "{severity}"
        );
        let lead = format!(
            "doctor repository: /x\nerror [PRIKK-VERIFY-REF-POINTER-LEADS-LOG]: authoritative pointer leads committed ref log by one transition; run `prikk ref complete heads/draft`\n  recommendation: run `prikk ref complete heads/draft`; doctor does not sign or append\n{severity} [PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS]: x\nissue summary: {counts}\n"
        );
        assert_eq!(
            parse_doctor_output(&lead).unwrap().only_ref_lead(),
            Some("heads/draft"),
            "{severity}"
        );
    }
}

#[test]
fn the_end_of_a_take_back_names_the_run_it_can_be_undone_from_exactly_once() {
    let done = "\
the queue is empty: its owner is cleared, as `seal` clears it
commit taken back; undo with `prikk doctor --recovery-restore 4422e5ef2a44a122` (it refuses once anything has changed since)
";
    assert_eq!(
        parse_uncommit_done(done).as_deref(),
        Some("4422e5ef2a44a122")
    );
    for bad in [
        "".to_owned(),
        "commit taken back\n".to_owned(),
        done.replace("4422e5ef2a44a122", "not hex!").to_string(),
        done.replace("4422e5ef2a44a122", "").to_string(),
        format!("{done}{done}"),
        done.replace("commit taken back", "plan only").to_string(),
    ] {
        assert_eq!(parse_uncommit_done(&bad), None, "{bad:?}");
    }
}
