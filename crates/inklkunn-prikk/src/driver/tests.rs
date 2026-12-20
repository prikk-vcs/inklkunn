#![allow(clippy::expect_used, clippy::unwrap_used)]
use super::*;
use crate::storage::{Stage, StageOutcome};

#[test]
fn versions_parse_and_compare_to_the_floor() {
    assert_eq!(parse_version("prikk 0.54.1"), Some((0, 54, 1)));
    assert_eq!(parse_version("prikk 1.2.3-rc1\n"), Some((1, 2, 3)));
    assert_eq!(parse_version("something else"), None);
    assert!(parse_version("prikk 0.53.9").is_some_and(|v| v < FLOOR));
    assert!(parse_version("prikk 0.54.0").is_some_and(|v| v >= FLOOR));
}

#[test]
fn a_report_with_another_schema_is_refused_before_its_shape_is_read() {
    let doctored = br#"{"schema_version": "branch-list-v9", "branches": []}"#;
    let r: Result<Views> = parse_report("branch", doctored, schema::BRANCH_LIST);
    assert!(
        matches!(r, Err(StorageError::UnsupportedSchema { found, pinned, .. }) if found == "branch-list-v9" && pinned == "branch-list-v1")
    );
    let not_json: Result<Views> = parse_report("branch", b"error", schema::BRANCH_LIST);
    assert!(matches!(not_json, Err(StorageError::Damaged { .. })));
}

#[test]
fn argument_shapes_are_checked() {
    assert!(is_ref_name("heads/main"));
    assert!(is_ref_name("tags/v1.0"));
    assert!(!is_ref_name("main"));
    assert!(!is_ref_name("heads/"));
    assert!(!is_ref_name("heads/../x"));
    assert!(!is_ref_name("heads/-x"));
    assert!(is_hex_id(&"a".repeat(64)));
    assert!(!is_hex_id("deadbeef"));
    assert!(!is_hex_id(&"A".repeat(64)));
    assert!(is_repo_path("pages/Home.md"));
    assert!(is_repo_path("pages/Guides/Getting Started.md"));
    for bad in [
        "",
        "/etc/passwd",
        "../x",
        "a/./b",
        "a//b",
        "-x",
        "a\nb",
        &"x".repeat(1025),
    ] {
        assert!(!is_repo_path(bad), "{bad:?}");
    }
}

fn failed_run(code: i32, stdout: &str, stderr: &str) -> Run {
    use std::os::unix::process::ExitStatusExt;
    Run {
        status: std::process::ExitStatus::from_raw(code << 8),
        stdout: stdout.as_bytes().to_vec(),
        stderr: stderr.as_bytes().to_vec(),
        timed_out: false,
        output_exceeded: false,
    }
}

#[test]
fn a_refusal_report_carries_its_id_and_its_reason() {
    // The report prikk 0.54.1 prints when `extract` meets a history beyond 63 blocks whose checkpoint was
    // never recorded (ledger PK-24), copied from a measured run.
    let report = r#"{"schema_version": "refusal-v1", "command": "extract", "refusal": "no-checkpoint-in-reach", "reason": "not-recorded", "message": "precondition not met: no admitted snapshot within 63 blocks of this point"}"#;
    let run = failed_run(
        1,
        report,
        "error: precondition not met: no admitted snapshot within 63 blocks of this point",
    );
    let e = PrikkCli::failure(
        ReadVerb::Extract,
        &run,
        Some(1 << 30),
        Duration::from_secs(120),
        None,
    );
    match e {
        StorageError::Refused {
            verb: "extract",
            kind: Some(kind),
            reason: Some(reason),
            message,
        } => {
            assert_eq!(kind, "no-checkpoint-in-reach");
            assert_eq!(reason, "not-recorded");
            assert!(message.starts_with("precondition not met"), "{message}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_refusal_without_a_report_or_without_a_reason_has_none() {
    // A refusal that prints no `refusal-v1` has stderr only.
    let plain = failed_run(1, "", "error: path pages/Nope.md not found");
    let e = PrikkCli::failure(ReadVerb::Cat, &plain, None, Duration::from_secs(30), None);
    assert!(
        matches!(
            &e,
            StorageError::Refused { kind: None, reason: None, message, .. } if message == "path pages/Nope.md not found"
        ),
        "{e:?}"
    );
    // A refusal id that carries `reason: null` (every id but `no-checkpoint-in-reach`).
    let report = r#"{"schema_version": "refusal-v1", "command": "extract", "refusal": "over-max-bytes", "reason": null, "message": "too big"}"#;
    let run = failed_run(1, report, "error: too big");
    let e = PrikkCli::failure(
        ReadVerb::Extract,
        &run,
        None,
        Duration::from_secs(120),
        None,
    );
    assert!(
        matches!(
            &e,
            StorageError::Refused { kind: Some(k), reason: None, .. } if k == "over-max-bytes"
        ),
        "{e:?}"
    );
}

/// A finished `verify` run with the given exit code and stdout.
fn verify_run(code: i32, stdout: &str) -> Run {
    use std::os::unix::process::ExitStatusExt;
    Run {
        status: std::process::ExitStatus::from_raw(code << 8),
        stdout: stdout.as_bytes().to_vec(),
        stderr: Vec::new(),
        timed_out: false,
        output_exceeded: false,
    }
}

#[test]
fn a_value_that_names_no_point_never_reaches_prikk_so_exit_2_of_prikk_0_60_0_is_not_a_path_of_the_driver()
 {
    // prikk 0.60.0: `log --ref <value>` and `worktree-status --ref <value>` exit **2**, nothing on stdout, for a value that
    // is neither a ref name (`heads/…`, `tags/…`, `remotes/…`) nor a block id of 64 lower-case hex characters. Measured with
    // these values on the published binaries: exit 2 on 0.60.0; exit 1 and `invalid name: <value> is not a point this
    // command reads` on 0.59.0 (the empty value was already exit 2); and exit 0 with an **empty history** on 0.54.0 and
    // 0.55.0 (ledger PK-36), which is why the driver has always checked the shape first. It never sends such a value; a
    // point of the right shape that names nothing is still exit 1, a `refusal-v1` `point-not-found` on 0.60.0 and the same
    // sentence alone on stderr before.
    let block = "2fa0fa4014ae2cda7c048f2c4f8ef7ebd4973d69d4c571d0337f4eda3a692266";
    for value in [
        "x y",
        "main",
        "HEADS/main",
        "",
        "abc",
        "-x",
        &block[..63],
        &block.to_uppercase(),
    ] {
        for point in [
            Point::View(value.to_owned()),
            Point::Block(value.to_owned()),
        ] {
            assert!(
                matches!(
                    check_point("log", &point),
                    Err(StorageError::InvalidArgument { verb: "log", .. })
                ),
                "{value:?}"
            );
        }
    }
    assert!(check_point("log", &Point::View("heads/main".to_owned())).is_ok());
    assert!(check_point("log", &Point::View("heads/nothere".to_owned())).is_ok());
    assert!(check_point("log", &Point::Block(block.to_owned())).is_ok());
    // And if prikk answered exit 2 all the same (a later prikk that reads a value differently), the call is the driver's
    // misuse and says so: never a missing point, and never an empty history.
    let e = PrikkCli::failure(
        ReadVerb::Log,
        &failed_run(
            2,
            "",
            "error: log --ref \"x y\" is neither a ref name (heads/…, tags/… or remotes/…) nor a block id (64 lowercase hex characters)\n",
        ),
        None,
        Duration::from_secs(120),
        Some((0, 60, 0)),
    );
    assert!(
        matches!(e, StorageError::Driver { verb: "log", .. }),
        "{e:?}"
    );
    // A well-formed point that names nothing: exit 1 and the refusal document (0.60.0, measured) or the sentence alone
    // (0.54 - 0.59), the same typed refusal either way.
    let (document, stderr) = (
        r#"{"schema_version": "refusal-v1", "command": "log", "refusal": "point-not-found", "reason": null, "message": "precondition not met: ref heads/nothere does not exist in this repository", "details": null}"#,
        "error: precondition not met: ref heads/nothere does not exist in this repository\n",
    );
    for (what, stdout, running) in [
        ("0.60.0", document, Some((0, 60, 0))),
        ("0.59.0", "", Some((0, 59, 0))),
    ] {
        let e = PrikkCli::failure(
            ReadVerb::Log,
            &failed_run(1, stdout, stderr),
            None,
            Duration::from_secs(120),
            running,
        );
        match e {
            StorageError::Refused { message, kind, .. } => {
                assert_eq!(
                    message,
                    "precondition not met: ref heads/nothere does not exist in this repository",
                    "{what}"
                );
                assert_eq!(
                    kind.as_deref(),
                    (!stdout.is_empty()).then_some("point-not-found")
                );
            }
            other => panic!("{what}: {other:?}"),
        }
    }
}

/// What `prikk verify --format json` printed for a repository that holds received history signed by a key it has not
/// adopted (a bundle imported without `--adopt`), measured on the published 0.59.0 and 0.60.0 with the same two
/// repositories: exit 1 and a failing verdict by `publication-trust` on 0.59.0; **exit 0, a passing verdict and the
/// finding in `received_unadopted[]`** on 0.60.0 (ledger PK-54 (c)).
const RECEIVED_UNADOPTED_0_59: &str =
    include_str!("../../tests/fixtures/verify-received-unadopted-0.59.0.json");
const RECEIVED_UNADOPTED_0_60: &str =
    include_str!("../../tests/fixtures/verify-received-unadopted-0.60.0.json");

#[test]
fn a_received_history_that_is_not_verified_is_never_read_as_a_verified_repository() {
    // 0.59.0: the finding fails the verdict, as it always did before 0.60.0.
    let old = match PrikkCli::verdict_of(&verify_run(1, RECEIVED_UNADOPTED_0_59), Some(1), V059) {
        Some(Ok(report)) => report,
        other => panic!("{other:?}"),
    };
    assert!(!old.verdict.ok);
    assert!(
        !old.received_history_is_unverified(),
        "the field is not there"
    );
    assert!(!old.all_verified());
    // 0.60.0: exit 0 and a passing verdict. The report is the driver's answer, as prikk sent it; what it says is read
    // from `received_unadopted[]`, and the repository is not called verified.
    let new = match PrikkCli::verdict_of(
        &verify_run(0, RECEIVED_UNADOPTED_0_60),
        Some(1),
        Some((0, 60, 0)),
    ) {
        Some(Ok(report)) => report,
        other => panic!("{other:?}"),
    };
    assert!(new.verdict.ok, "prikk's own verdict is kept as it sent it");
    assert!(new.received_history_is_unverified());
    assert!(!new.all_verified());
    // The same report with the list empty (prikk's answer when nothing received is unverified) is verified; so is a
    // report from a prikk that has no such field.
    let mut doc: serde_json::Value = serde_json::from_str(RECEIVED_UNADOPTED_0_60).unwrap();
    doc.as_object_mut()
        .unwrap()
        .insert("received_unadopted".to_owned(), serde_json::json!([]));
    let verified: Verification = serde_json::from_value(doc.clone()).unwrap();
    assert!(verified.all_verified() && !verified.received_history_is_unverified());
    doc.as_object_mut().unwrap().remove("received_unadopted");
    let before_0_60: Verification = serde_json::from_value(doc.clone()).unwrap();
    assert!(before_0_60.all_verified());
    // A field that is there and is not a list is not "none": nothing unreadable is read as verified.
    for odd in [
        serde_json::Value::Null,
        serde_json::json!("none"),
        serde_json::json!({}),
        serde_json::json!(0),
    ] {
        doc.as_object_mut()
            .unwrap()
            .insert("received_unadopted".to_owned(), odd.clone());
        let unreadable: Verification = serde_json::from_value(doc.clone()).unwrap();
        assert!(unreadable.verdict.ok);
        assert!(!unreadable.all_verified(), "{odd}");
    }
    // A failing verdict is not verified whatever the list says.
    let failing = report_with(
        false,
        &["item-failure"],
        r#"{"stage":"objects","status":"evaluated"}"#,
    );
    assert!(!failing.all_verified());
}

/// What prikk 0.60.0 printed for `verify --format json` over the fixture repository as it is (exit 0), and over a copy
/// with eight bytes of one blob container overwritten (exit 1, a complete failing report: every stage evaluated, the
/// verdict by `item-failure`). Measured on the release binary (T-5, 2026-12-01; the incomplete failing report of a
/// damaged `trust/keys.container` printed `"received_unadopted": []` too): **both print the field, empty**.
const CLEAN_0_60: &str = include_str!("../../tests/fixtures/verify-clean-0.60.0.json");
const FAILING_0_60: &str = include_str!("../../tests/fixtures/verify-failing-0.60.0.json");

/// `report` without its `received_unadopted` field.
fn without_received_unadopted(report: &str) -> String {
    let mut doc: serde_json::Value = serde_json::from_str(report).unwrap();
    assert!(
        doc.as_object_mut()
            .unwrap()
            .remove("received_unadopted")
            .is_some(),
        "the measured report prints the field"
    );
    doc.to_string()
}

#[test]
fn from_prikk_0_60_0_on_a_verify_report_without_received_unadopted_is_never_a_verdict() {
    // Measured on 0.60.0: the field is printed, empty, by a passing and by a failing (complete) report.
    let printed = |code: i32, report: &str, prikk: Option<(u64, u64, u64)>| {
        PrikkCli::verdict_of(&verify_run(code, report), Some(1), prikk)
    };
    match printed(0, CLEAN_0_60, Some((0, 60, 0))) {
        Some(Ok(v)) => assert!(v.verdict.ok && v.all_verified()),
        other => panic!("{other:?}"),
    }
    match printed(1, FAILING_0_60, Some((0, 60, 0))) {
        Some(Ok(v)) => assert!(!v.verdict.ok && !v.is_partial()),
        other => panic!("{other:?}"),
    }
    // Without the field, a passing and a failing report from a prikk that always prints it are refused as output that
    // could not be read: never a verdict (so never "verified", never "failed"), whatever the exit code says.
    let no_field_clean = without_received_unadopted(CLEAN_0_60);
    let no_field_failing = without_received_unadopted(FAILING_0_60);
    for running in [
        Some((0, 60, 0)),
        Some((0, 60, 1)),
        Some((0, 61, 0)),
        Some((1, 0, 0)),
        None,
    ] {
        for (code, report) in [(0, &no_field_clean), (1, &no_field_failing)] {
            assert!(
                matches!(
                    printed(code, report, running),
                    Some(Err(StorageError::Damaged { verb: "verify", .. }))
                ),
                "{running:?} exit {code}"
            );
        }
        // A report that prints it, empty, is a verdict.
        assert!(
            matches!(printed(0, CLEAN_0_60, running), Some(Ok(_))),
            "{running:?}"
        );
    }
    // Before 0.60.0 the field does not exist: an absent one stays "none", passing or failing.
    for running in [
        Some((0, 59, 0)),
        Some((0, 58, 0)),
        Some((0, 57, 0)),
        Some((0, 55, 0)),
        Some((0, 54, 0)),
    ] {
        match printed(0, &no_field_clean, running) {
            Some(Ok(v)) => assert!(v.all_verified(), "{running:?}"),
            other => panic!("{running:?}: {other:?}"),
        }
        match printed(1, &no_field_failing, running) {
            Some(Ok(v)) => assert!(
                !v.verdict.ok && !v.received_history_is_unverified(),
                "{running:?}"
            ),
            other => panic!("{running:?}: {other:?}"),
        }
    }
    // The refusal says what is missing, and is no statement about the repository.
    let said = match printed(0, &no_field_clean, Some((0, 60, 0))) {
        Some(Err(e)) => e.to_string(),
        other => panic!("{other:?}"),
    };
    assert!(
        said.contains("received_unadopted") && !said.to_lowercase().contains("repository is"),
        "{said}"
    );
    // A report that is not a verdict stays what it was: exit 2 and the kill are read from the run, whatever the field.
    assert!(printed(2, &no_field_failing, Some((0, 60, 0))).is_none());
}

/// A failing `verify-report-v1` over the given stages (JSON objects, comma-separated).
fn failing(stages: &str) -> String {
    format!(
        r#"{{"schema_version":"verify-report-v1","verdict":{{"ok":false,"failed_conditions":[{{"id":"stage-failure","message":"repository verification did not complete every stage; see stage outcomes above"}}]}},"stages":[{stages}]}}"#
    )
}

const OOM: &str = r#"{"stage":"objects","status":"failed","message":"i/o error: out of memory"}"#;
const DONE: &str = r#"{"stage":"refs","status":"evaluated"}"#;
const DAMAGED: &str = r#"{"stage":"refs","status":"failed","message":"integrity error: ref pointer index has a damaged entry"}"#;

/// What `verdict_of` makes of a failing report with `stages`, with the ceiling of a production call and
/// without one: `Verdict` when it is a verdict about the repository, `Ceiling` when it is the memory limit
/// (the damage reading when no ceiling was set).
#[derive(Debug, PartialEq)]
enum Read {
    Verdict,
    Ceiling,
    Damaged,
    Other,
}

fn read(stages: &str, ceiling: Option<u64>) -> Read {
    match PrikkCli::verdict_of(&verify_run(1, &failing(stages)), ceiling, V059) {
        Some(Ok(v)) if !v.verdict.ok => Read::Verdict,
        Some(Err(StorageError::Unavailable {
            verb: "verify",
            reason: Unavailable::CeilingExceeded { bytes },
        })) if Some(bytes) == ceiling => Read::Ceiling,
        Some(Err(StorageError::Damaged { verb: "verify", .. })) => Read::Damaged,
        _ => Read::Other,
    }
}

#[test]
fn a_failing_report_is_a_verdict_only_when_every_stage_ran_to_an_outcome() {
    let blocked = |by: &str| {
        format!(
            r#"{DAMAGED},{{"stage":"ref-update-schema-trust","status":"not_evaluated","blocked_by":"{by}"}}"#
        )
    };
    let verdicts = [
        // Genuine damage as measured on 0.54.1 / 0.55.0: failed with findings, the rest blocked behind one.
        ("damage with its blocked stages", blocked("refs")),
        ("a finding beside evaluated stages", format!("{DONE},{DAMAGED}")),
        // A message may name a thing the repository's contributors chose: never a substring match.
        (
            "a planted name",
            r#"{"stage":"objects","status":"failed","message":"integrity error: page \"out of memory\" has a damaged entry"}"#.to_owned(),
        ),
        (
            "the words after the prefix, not whole",
            r#"{"stage":"objects","status":"failed","message":"i/o error: out of memory while reading page X"}"#.to_owned(),
        ),
        (
            "the words behind another prefix",
            r#"{"stage":"objects","status":"failed","message":"integrity error: i/o error: out of memory"}"#.to_owned(),
        ),
        (
            "the words without the prefix",
            r#"{"stage":"objects","status":"failed","message":"out of memory"}"#.to_owned(),
        ),
        (
            "a failure that gives no message is not a resource failure",
            r#"{"stage":"objects","status":"failed"}"#.to_owned(),
        ),
    ];
    let partials = [
        // prikk walks every stage, so an empty list is not a report it prints (review V2).
        ("no stages", String::new()),
        ("the measured out-of-memory shape", format!("{OOM},{DONE}")),
        (
            "raw ENOMEM, whole",
            r#"{"stage":"objects","status":"failed","message":"i/o error: Cannot allocate memory (os error 12)"}"#.to_owned(),
        ),
        (
            "out of memory with padding after the prefix",
            r#"{"stage":"objects","status":"failed","message":"i/o error:   out of memory  "}"#.to_owned(),
        ),
        ("blocked by a stage missing from the report", blocked("no-such-stage").replace(DAMAGED, DONE)),
        ("blocked by a stage the report does not list, beside damage", blocked("nowhere")),
        (
            "blocked by a not_evaluated stage",
            format!(
                r#"{DAMAGED},{{"stage":"a","status":"not_evaluated","blocked_by":"refs"}},{{"stage":"b","status":"not_evaluated","blocked_by":"a"}}"#
            ),
        ),
        (
            "blocked by a stage that ran out of memory",
            format!(
                r#"{OOM},{{"stage":"c","status":"not_evaluated","blocked_by":"objects"}}"#
            ),
        ),
        (
            "not_evaluated with no blocker named",
            format!(r#"{DAMAGED},{{"stage":"c","status":"not_evaluated"}}"#),
        ),
        ("a halted stage", format!(r#"{DONE},{{"stage":"c","status":"halted"}}"#)),
        (
            "a status the driver does not know",
            format!(r#"{DAMAGED},{{"stage":"c","status":"skipped"}}"#),
        ),
        (
            "an out-of-memory stage beside a finding",
            format!("{OOM},{DAMAGED}"),
        ),
    ];
    for (what, stages) in &verdicts {
        for ceiling in [Some(4 << 20), None] {
            assert_eq!(
                read(stages, ceiling),
                Read::Verdict,
                "{what} (ceiling {ceiling:?})"
            );
        }
    }
    for (what, stages) in &partials {
        assert_eq!(
            read(stages, Some(4 << 20)),
            Read::Ceiling,
            "{what}, with a ceiling"
        );
        assert_eq!(read(stages, None), Read::Damaged, "{what}, without one");
    }
}

#[test]
fn only_an_exit_one_failing_report_is_considered_and_everything_else_is_read_as_a_failure() {
    let report = failing(DAMAGED);
    let good = r#"{"schema_version":"verify-report-v1","verdict":{"ok":true},"stages":[]}"#;
    // Exit 0: the report, whatever it says.
    assert!(
        matches!(PrikkCli::verdict_of(&verify_run(0, good), Some(1), V059), Some(Ok(v)) if v.verdict.ok)
    );
    // A death by signal (bwrap's 128 + n) or an abort is never a verdict, even with a report on stdout.
    for code in [2, 127, 134, 139] {
        assert!(
            PrikkCli::verdict_of(&verify_run(code, &report), Some(1), V059).is_none(),
            "exit {code}"
        );
    }
    // Exit 1 with a good verdict, with output that is not a report, and with a doctored schema.
    assert!(PrikkCli::verdict_of(&verify_run(1, good), Some(1), V059).is_none());
    assert!(PrikkCli::verdict_of(&verify_run(1, "error: nope"), Some(1), V059).is_none());
    assert!(
        PrikkCli::verdict_of(
            &verify_run(1, &report.replace("verify-report-v1", "verify-report-v9")),
            Some(1),
            V059
        )
        .is_none()
    );
    // A kill or an output bound outranks the report.
    for (timed_out, output_exceeded) in [(true, false), (false, true)] {
        let mut run = verify_run(1, &report);
        run.timed_out = timed_out;
        run.output_exceeded = output_exceeded;
        assert!(PrikkCli::verdict_of(&run, Some(1), V059).is_none());
    }
}

#[test]
fn a_stage_is_modelled_as_prikk_reports_it_and_an_unknown_status_is_never_a_good_one() {
    let stage = |status: &str| Stage {
        stage: "s".to_owned(),
        status: status.to_owned(),
        message: Some("m".to_owned()),
        blocked_by: Some("b".to_owned()),
    };
    assert_eq!(stage("evaluated").outcome(), StageOutcome::Evaluated);
    assert_eq!(
        stage("failed").outcome(),
        StageOutcome::Failed { message: Some("m") }
    );
    assert_eq!(
        stage("not_evaluated").outcome(),
        StageOutcome::NotEvaluated {
            blocked_by: Some("b")
        }
    );
    assert_eq!(stage("halted").outcome(), StageOutcome::Halted);
    for other in ["", "Evaluated", "skipped", "passed", "ok"] {
        assert_eq!(stage(other).outcome(), StageOutcome::Unknown(other));
    }
    let v: Verification = serde_json::from_str(&failing(&format!("{OOM},{DONE}"))).unwrap();
    assert_eq!(v.stage_summary(), "objects failed");
    let v: Verification = serde_json::from_str(&failing(&format!(
        r#"{DAMAGED},{{"stage":"x","status":"not_evaluated","blocked_by":"refs"}}"#
    )))
    .unwrap();
    assert_eq!(
        v.stage_summary(),
        "refs failed, x not_evaluated (behind refs)"
    );
}

/// A `verify-report-v1` with the given verdict (`ok` and the ids of its failed conditions) over the given stages.
fn report_with(ok: bool, conditions: &[&str], stages: &str) -> Verification {
    report_with_failed_objects(ok, conditions, stages, Some("[]"))
}

/// [`report_with`] with the report's `failed_objects` as given (`None`: the field is not in the report).
fn report_with_failed_objects(
    ok: bool,
    conditions: &[&str],
    stages: &str,
    failed_objects: Option<&str>,
) -> Verification {
    let failed_objects =
        failed_objects.map_or(String::new(), |f| format!(r#","failed_objects":{f}"#));
    let conditions: Vec<String> = conditions
        .iter()
        .map(|id| format!(r#"{{"id":"{id}","message":"x"}}"#))
        .collect();
    let text = format!(
        r#"{{"schema_version":"verify-report-v1","verdict":{{"ok":{ok},"failed_conditions":[{}]}},"stages":[{stages}]{failed_objects}}}"#,
        conditions.join(",")
    );
    parse_report("verify", text.as_bytes(), "verify-report-v1").expect("a report")
}

#[test]
fn the_list_of_block_seals_is_whole_only_where_the_report_shows_nothing_left_out() {
    // Measured on the published 0.57.0 (m3-measurements, section 8): a repository whose verification fails on
    // publication trust alone (a retired key) lists every block; one with a block or ref container that cannot be
    // read lists fewer, or none, while every stage is `evaluated`; a failed stage and the stages behind it also
    // leave it short. The stricter reading is asked of the list only: the verdict's `is_partial` is not it.
    // Every stage evaluated, the `objects` stage among them.
    const ALL: &str =
        r#"{"stage":"objects","status":"evaluated"},{"stage":"refs","status":"evaluated"}"#;
    const NOT_RUN: &str = r#"{"stage":"b","status":"not_evaluated","blocked_by":"refs"}"#;
    let whole = [
        ("a repository that verifies", report_with(true, &[], ALL)),
        (
            "a retired key (publication trust alone)",
            report_with(false, &["publication-trust"], ALL),
        ),
    ];
    for (what, report) in &whole {
        assert!(report.block_seals_are_whole(), "{what}");
    }
    let short = [
        (
            "a container that cannot be read, every stage evaluated",
            report_with(false, &["item-failure"], ALL),
        ),
        (
            "publication trust beside an unreadable container",
            report_with(false, &["publication-trust", "item-failure"], ALL),
        ),
        (
            "a blocked ref publication",
            report_with(false, &["blocking-ref-publication"], ALL),
        ),
        (
            "a failed stage",
            report_with(false, &["stage-failure"], DAMAGED),
        ),
        (
            "a stage not evaluated behind a failed one (a finding: not partial for the verdict)",
            report_with(false, &["stage-failure"], &format!("{DAMAGED},{NOT_RUN}")),
        ),
        (
            "a failed stage the verdict does not name (a report that contradicts itself)",
            report_with(false, &["publication-trust"], DAMAGED),
        ),
        (
            "a stage not evaluated beside a retired key",
            report_with(false, &["publication-trust"], &format!("{ALL},{NOT_RUN}")),
        ),
        (
            "a condition nobody knows",
            report_with(false, &["a-newer-condition"], ALL),
        ),
        (
            "a failing verdict that names no condition",
            report_with(false, &[], ALL),
        ),
        ("no stages", report_with(true, &[], "")),
        // PK-39 (prikk's reply of 2026-11-14): a damaged Block is missing from the list and named in `failed_objects`.
        (
            "a damaged Block named in failed_objects, every stage evaluated, the verdict failing on publication trust alone",
            report_with_failed_objects(
                false,
                &["publication-trust"],
                ALL,
                Some(r#"[{"object_type":"block","class":"corrupt"}]"#),
            ),
        ),
        (
            "a damaged Block named in failed_objects beside a verdict that holds (a report that contradicts itself)",
            report_with_failed_objects(
                true,
                &[],
                ALL,
                Some(r#"[{"object_type":"block","class":"corrupt"}]"#),
            ),
        ),
        (
            "a report without failed_objects",
            report_with_failed_objects(true, &[], ALL, None),
        ),
        (
            "failed_objects that is not a list",
            report_with_failed_objects(true, &[], ALL, Some("null")),
        ),
        (
            "every stage evaluated but no objects stage among them",
            report_with(true, &[], r#"{"stage":"refs","status":"evaluated"}"#),
        ),
    ];
    for (what, report) in &short {
        assert!(!report.block_seals_are_whole(), "{what}");
    }
    // The verdict's own reading is not changed: the blocked stage behind a finding is not partial.
    assert!(!report_with(false, &["stage-failure"], &format!("{DAMAGED},{NOT_RUN}")).is_partial());
}

/// `prikk --version` as the driver reads it.
const V055: Option<(u64, u64, u64)> = Some((0, 55, 0));
const V056: Option<(u64, u64, u64)> = Some((0, 56, 0));
const V057: Option<(u64, u64, u64)> = Some((0, 57, 0));
const V059: Option<(u64, u64, u64)> = Some((0, 59, 0));

fn format_failure(stderr: &str, prikk: Option<(u64, u64, u64)>) -> StorageError {
    PrikkCli::failure(
        ReadVerb::Tree,
        &failed_run(1, "", stderr),
        None,
        Duration::from_secs(120),
        prikk,
    )
}

/// What prikk 0.60.0 prints for a refusal under `--format json`: the document on stdout, the prose on stderr beside it
/// (measured on the release binary, 2026-12-01).
fn refusal_0_60(id: &str, message: &str) -> (String, String) {
    (
        format!(
            r#"{{"schema_version": "refusal-v1", "command": "tree", "refusal": "{id}", "reason": null, "message": {}, "details": null}}"#,
            serde_json::to_string(message).unwrap()
        ),
        format!("error: {message}\n"),
    )
}

#[test]
fn prikk_0_60_0s_refusal_document_does_not_turn_a_damaged_marker_into_an_ordinary_refusal() {
    // Every marker case, measured: the document's id is `refused` for prikk's `unsupported format version` and the
    // killed `init`, `damaged-repository` for its integrity errors. The classification is the one the sentences gave on
    // 0.54 - 0.59, with the running prikk's version deciding mismatch against marker.
    let integrity = "integrity error: the repository format marker .prikk/FORMAT holds \"8\\r\", which is not a format number this version reads (it reads formats 6, 7 and 8)";
    for (message, id, running, want) in [
        (
            "unsupported format version: 8",
            "refused",
            Some((0, 60, 0)),
            "marker 8",
        ),
        (
            "unsupported format version: 99",
            "refused",
            Some((0, 60, 0)),
            "marker 99",
        ),
        (
            "unsupported format version: 8",
            "refused",
            V056,
            "mismatch 8",
        ),
        (integrity, "damaged-repository", Some((0, 60, 0)), "marker"),
        // T-3: the document's id is not checked; an id prikk has not used before changes nothing.
        (
            "unsupported format version: 99",
            "a-new-id",
            Some((0, 61, 0)),
            "marker 99",
        ),
        (integrity, "a-new-id", Some((0, 61, 0)), "marker"),
        (
            "precondition not met: the format marker .prikk/FORMAT is absent: an `init` did not finish here: `prikk init` finishes it",
            "refused",
            Some((0, 60, 0)),
            "marker",
        ),
    ] {
        let (stdout, stderr) = refusal_0_60(id, message);
        let e = PrikkCli::failure(
            ReadVerb::Tree,
            &failed_run(1, &stdout, &stderr),
            None,
            Duration::from_secs(120),
            running,
        );
        match (want, &e) {
            (
                "marker 8",
                StorageError::FormatMarker {
                    version: Some(8), ..
                },
            )
            | (
                "marker 99",
                StorageError::FormatMarker {
                    version: Some(99), ..
                },
            )
            | ("mismatch 8", StorageError::UnsupportedFormat { version: 8, .. })
            | ("marker", StorageError::FormatMarker { version: None, .. }) => {}
            _ => panic!("{message}: {e:?}"),
        }
    }
    // A refusal about the thing asked keeps its id, its reason and its words; so does one whose document says another
    // sentence than stderr's.
    for (stdout, stderr) in [
        refusal_0_60("point-not-found", "no such point: heads/x"),
        (
            refusal_0_60("refused", "something else").0,
            "error: unsupported format version: 8\n".to_owned(),
        ),
    ] {
        let e = format_failure_with(&stdout, &stderr, Some((0, 60, 0)));
        assert!(
            matches!(&e, StorageError::Refused { kind: Some(_), .. }),
            "{e:?}"
        );
    }
}

fn format_failure_with(stdout: &str, stderr: &str, prikk: Option<(u64, u64, u64)>) -> StorageError {
    PrikkCli::failure(
        ReadVerb::Tree,
        &failed_run(1, stdout, stderr),
        None,
        Duration::from_secs(120),
        prikk,
    )
}

/// prikk 0.59.0's line while a writer waits for a lock, as the release letter gives it (maintenance M69 (c)).
const WAITING: &str = "waiting for the active lock held by pid 4242 (it appears to be running); giving up after 5 s (PRIKK_LOCK_WAIT_SECONDS sets this)\n";

#[test]
fn prikk_0_59_0s_waiting_line_is_not_part_of_a_refusal_and_its_suffixes_are_the_refusals_own() {
    // The line comes first. Behind it the refusal is read as if it stood alone: a format marker is still a format
    // marker, a mismatch is still a mismatch, and an ordinary refusal carries its own words and nothing of the line.
    let lost = "error: precondition not met: the format marker .prikk/FORMAT is absent: an `init` did not finish here: `prikk init` finishes it\n";
    for stderr in [
        format!("{WAITING}{lost}"),
        format!("{WAITING}{WAITING}{lost}"),
    ] {
        let e = format_failure(&stderr, Some((0, 59, 0)));
        assert!(
            matches!(
                e,
                StorageError::FormatMarker {
                    verb: "tree",
                    version: None
                }
            ),
            "{e:?}"
        );
    }
    let e = format_failure(
        &format!("{WAITING}error: unsupported format version: 8\n"),
        V055,
    );
    assert!(
        matches!(e, StorageError::UnsupportedFormat { version: 8, .. }),
        "{e:?}"
    );
    // The two suffixes, after the sentence a lock refusal already had, are kept as they are, and the refusal is not
    // read as anything it is not.
    for suffix in [
        "(waited 5 s: pid 4242 still appears to be running)",
        "(not waited: PRIKK_LOCK_WAIT_SECONDS must be a whole number of seconds from 0 to 300, got \"x\")",
    ] {
        let refusal =
            format!("error: precondition not met: the active lock is held by pid 4242 {suffix}\n");
        for stderr in [refusal.clone(), format!("{WAITING}{refusal}")] {
            let e = format_failure(&stderr, Some((0, 59, 0)));
            match e {
                StorageError::Refused { message, .. } => assert_eq!(
                    message,
                    format!("precondition not met: the active lock is held by pid 4242 {suffix}")
                ),
                other => panic!("{other:?}"),
            }
        }
    }
    // A line that only looks like the waiting line is not taken out: it is the refusal's, and says so.
    let almost = WAITING.replace("pid 4242", "pid 42x2");
    let e = format_failure(
        &format!("{almost}error: unsupported format version: 8\n"),
        V055,
    );
    assert!(matches!(e, StorageError::Refused { .. }), "{e:?}");
}

/// prikk 0.66.0's judgement note before a write (maintenance P66-0, measured on the published binary).
const NOTE: &str = "note: judging the whole history this write builds on (prikk was upgraded since the last judgement); this takes about 2 seconds for each 10,000 blocks\n";

#[test]
fn prikk_0_66_0s_judgement_note_is_not_part_of_a_refusal_the_driver_reads() {
    // P66-1: behind a leading note a refusal is read as if it stood alone, as behind the waiting line: the format
    // marker, the mismatch, the damaged trust chain, and an ordinary refusal with its own words and nothing of the note.
    let lost = "error: precondition not met: the format marker .prikk/FORMAT is absent: an `init` did not finish here: `prikk init` finishes it\n";
    for stderr in [format!("{NOTE}{lost}"), format!("{NOTE}{WAITING}{lost}")] {
        let e = format_failure(&stderr, Some((0, 66, 0)));
        assert!(
            matches!(
                e,
                StorageError::FormatMarker {
                    verb: "tree",
                    version: None
                }
            ),
            "{e:?}"
        );
    }
    let e = format_failure(
        &format!("{NOTE}error: unsupported format version: 8\n"),
        V055,
    );
    assert!(
        matches!(e, StorageError::UnsupportedFormat { version: 8, .. }),
        "{e:?}"
    );
    let e = format_failure(
        &format!("{NOTE}error: integrity error: the trust chain is damaged (the anchor is lost)\n"),
        Some((0, 66, 0)),
    );
    assert!(e.is_damaged_trust_chain(), "{e:?}");
    match format_failure(
        &format!("{NOTE}error: precondition not met: x\n"),
        Some((0, 66, 0)),
    ) {
        StorageError::Refused { message, .. } => assert_eq!(message, "precondition not met: x"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn prikks_unsupported_format_sentence_is_a_mismatch_only_where_the_running_prikk_is_known_not_to_read_it()
 {
    // Measured: `error: unsupported format version: 8` on stderr, exit 1, no report, from prikk 0.55.0 and 0.56.0 on a
    // repository made by 0.57.0 (format 8), for every command that opens the repository: an operator's mismatch.
    for prikk in [V055, V056] {
        let e = format_failure("error: unsupported format version: 8\n", prikk);
        assert!(
            matches!(
                e,
                StorageError::UnsupportedFormat {
                    verb: "tree",
                    version: 8
                }
            ),
            "{prikk:?}: {e:?}"
        );
        let said = e.to_string();
        assert!(said.contains("format 8"), "{said}");
        assert!(
            said.contains("0.57.0"),
            "the first prikk that reads it: {said}"
        );
        assert!(!said.contains("damaged"), "{said}");
    }
    // The same words from a prikk that reads format 8 (measured on 0.57.0 with `.prikk/FORMAT` holding `8` without its
    // newline), from one whose version is not known, from a newer one: a damaged or unknown marker, never a mismatch.
    for (what, prikk) in [
        ("0.57.0", V057),
        ("0.58.0", Some((0, 58, 0))),
        ("a version nobody read", None),
    ] {
        let e = format_failure("error: unsupported format version: 8\n", prikk);
        assert!(
            matches!(
                e,
                StorageError::FormatMarker {
                    verb: "tree",
                    version: Some(8)
                }
            ),
            "{what}: {e:?}"
        );
        let said = e.to_string();
        assert!(said.contains(".prikk/FORMAT"), "{said}");
        assert!(
            !said.contains("nothing in the repository is damaged"),
            "{said}"
        );
    }
    // W-2: format 9 is read from prikk 0.61.0 on, so prikk 0.54.0 to 0.60.0 refusing it is the operator's mismatch, and
    // the sentence names the first prikk that reads it; from 0.61.0 on, or from a prikk whose version is not known, the
    // same words are a marker this build cannot judge.
    for prikk in [V055, V057, V059, Some((0, 60, 0))] {
        let e = format_failure("error: unsupported format version: 9\n", prikk);
        assert!(
            matches!(
                e,
                StorageError::UnsupportedFormat {
                    verb: "tree",
                    version: 9
                }
            ),
            "{prikk:?}: {e:?}"
        );
        let said = e.to_string();
        assert!(
            said.contains("format 9") && said.contains("0.61.0") && !said.contains("damaged"),
            "{said}"
        );
    }
    for prikk in [Some((0, 61, 0)), Some((0, 62, 0)), None] {
        let e = format_failure("error: unsupported format version: 9\n", prikk);
        assert!(
            matches!(
                e,
                StorageError::FormatMarker {
                    verb: "tree",
                    version: Some(9)
                }
            ),
            "{prikk:?}: {e:?}"
        );
    }
    // A number the table knows nothing about is a marker this build cannot judge, on any prikk, and the sentence names
    // the number prikk gave, never a fixed 8.
    for (what, prikk) in [("0.57.0", V057), ("0.55.0", V055)] {
        let e = format_failure("error: unsupported format version: 99\n", prikk);
        assert!(
            matches!(
                e,
                StorageError::FormatMarker {
                    verb: "tree",
                    version: Some(99)
                }
            ),
            "{what}: {e:?}"
        );
        let said = e.to_string();
        assert!(said.contains("format 99"), "{said}");
        assert!(!said.contains('8'), "{said}");
    }
    // Whatever else it says is a refusal or damage as before: a name the repository's contributors chose, a longer
    // sentence, a number that is not one (or has a leading zero), the usage exit, a report that names a refusal.
    let others = [
        (
            1,
            "",
            "error: page \"unsupported format version: 8\" not found",
        ),
        (1, "", "error: unsupported format version: 8 and more"),
        (1, "", "error: not an unsupported format version: 8"),
        (1, "", "error: unsupported format version: eight"),
        (1, "", "error: unsupported format version: "),
        (1, "", "error: unsupported format version: 08"),
        (1, "", "error: unsupported format version: 00"),
        (
            1,
            "",
            "error: unsupported format version: 99999999999999999999",
        ),
        (1, "", "error: unsupported format version: -1"),
        (2, "", "error: unsupported format version: 8"),
        // A report whose message is something else than the sentence stderr holds, under any id.
        (
            1,
            r#"{"schema_version":"refusal-v1","refusal":"precondition-not-met","reason":null,"message":"something else"}"#,
            "error: unsupported format version: 8",
        ),
        (
            1,
            r#"{"schema_version":"refusal-v1","refusal":"refused","reason":null,"message":"unsupported format version: 9"}"#,
            "error: unsupported format version: 8",
        ),
    ];
    for prikk in [V055, V057] {
        for (code, stdout, stderr) in others {
            let e = PrikkCli::failure(
                ReadVerb::Tree,
                &failed_run(code, stdout, stderr),
                None,
                Duration::from_secs(120),
                prikk,
            );
            assert!(
                !matches!(
                    e,
                    StorageError::UnsupportedFormat { .. } | StorageError::FormatMarker { .. }
                ),
                "{stderr}: {e:?}"
            );
        }
    }
    // T-3, turned around: a report whose message IS the sentence classifies as the sentence does, whatever its id
    // (here one prikk has not used for these sentences); the id is not what tells a marker error from a refusal.
    let same_words = r#"{"schema_version":"refusal-v1","refusal":"precondition-not-met","reason":null,"message":"unsupported format version: 8"}"#;
    for (prikk, expect_mismatch) in [(V055, true), (V057, false)] {
        let e = PrikkCli::failure(
            ReadVerb::Tree,
            &failed_run(1, same_words, "error: unsupported format version: 8"),
            None,
            Duration::from_secs(120),
            prikk,
        );
        let ok = match &e {
            StorageError::UnsupportedFormat { version: 8, .. } => expect_mismatch,
            StorageError::FormatMarker {
                version: Some(8), ..
            } => !expect_mismatch,
            _ => false,
        };
        assert!(ok, "{prikk:?}: {e:?}");
    }
    // And the parser itself: with and without the prefix, padded, 9 digits at most.
    assert_eq!(
        crate::unsupported_format_version("unsupported format version: 9"),
        Some(9)
    );
    assert_eq!(
        crate::unsupported_format_version("  error:   unsupported format version: 123456789\n"),
        Some(123_456_789)
    );
    assert_eq!(
        crate::unsupported_format_version("unsupported format version: 1234567890"),
        None
    );
    // prikk 0.69.0's sentence names the number a second time (P69-1): read, and only when the two are the same.
    let newer = |a: &str, b: &str| {
        format!(
            "unsupported format version: {a}; this repository may have been written by a newer prikk (format version {b}): upgrade prikk before restoring or changing anything"
        )
    };
    assert_eq!(
        crate::unsupported_format_version(&newer("99", "99")),
        Some(99)
    );
    assert_eq!(
        crate::unsupported_format_version(&format!("error: {}\n", newer("11", "11"))),
        Some(11)
    );
    assert_eq!(crate::unsupported_format_version(&newer("99", "98")), None);
    assert_eq!(crate::unsupported_format_version(&newer("99", "9")), None);
    assert_eq!(crate::unsupported_format_version(&newer("08", "08")), None);
    assert_eq!(
        crate::unsupported_format_version(&format!("{} and more", newer("99", "99"))),
        None
    );
    // `0` is a number; `08` and `007` are not what prikk writes.
    assert_eq!(
        crate::unsupported_format_version("unsupported format version: 0"),
        Some(0)
    );
    for padded in ["08", "007", "00"] {
        assert_eq!(
            crate::unsupported_format_version(&format!("unsupported format version: {padded}")),
            None,
            "{padded}"
        );
    }
}

#[test]
fn prikks_integrity_error_for_a_marker_that_is_not_a_number_is_a_format_marker_on_every_prikk() {
    // M20, measured on 0.55.0 and 0.57.0 with `.prikk/FORMAT` holding `8\r\n`: exit 1, no report, this sentence (the
    // list is what that prikk reads). No prikk version makes it a mismatch, and it names no number.
    for (what, said) in [
        (
            "0.55.0",
            "error: integrity error: the repository format marker .prikk/FORMAT holds \"8\\r\", which is not a format number this version reads (it reads formats 6 and 7)\n",
        ),
        (
            "0.57.0",
            "error: integrity error: the repository format marker .prikk/FORMAT holds \"\", which is not a format number this version reads (it reads formats 6, 7 and 8)\n",
        ),
    ] {
        for prikk in [V055, V056, V057, None] {
            let e = format_failure(said, prikk);
            assert!(
                matches!(
                    e,
                    StorageError::FormatMarker {
                        verb: "tree",
                        version: None
                    }
                ),
                "{what} / {prikk:?}: {e:?}"
            );
            let text = e.to_string();
            assert!(
                text.contains(".prikk/FORMAT") && text.contains("not a format number"),
                "{text}"
            );
        }
    }
    // W-1, measured on the published 0.61.0 and 0.62.0 with `.prikk/FORMAT` holding `x\n` and an empty file: the two new
    // sentences, a damaged marker that names no number, on those prikks and on every other.
    for (what, said) in [
        (
            "not well formed",
            "error: integrity error: the repository format marker .prikk/FORMAT holds \"x\\n\", which is not a well-formed format marker (one of 6, 7, 8 or 9 followed by a newline): `prikk format upgrade` verifies the repository and writes format 9 (the number it held is not known, and prikk before 0.61.0 does not open format 9); or restore a sound copy of the sealed history: `prikk setup <new-dir>`, then, in <new-dir>, `prikk archive verify <backup>` and `prikk archive import <backup> --adopt` (or `prikk bundle import --input <bundle>` for one branch); the key that sealed the history must be adopted in <new-dir> (`archive verify` reports it). Only sealed history travels in a backup: a commit still waiting for a `prikk seal` is made again there\n",
        ),
        (
            "lost",
            "error: integrity error: the format marker is lost (.prikk/FORMAT is empty): `prikk format upgrade` verifies the repository and writes format 9 (prikk before 0.61.0 does not open format 9); or restore a sound copy of the sealed history: `prikk setup <new-dir>`, then, in <new-dir>, `prikk archive verify <backup>` and `prikk archive import <backup> --adopt` (or `prikk bundle import --input <bundle>` for one branch); the key that sealed the history must be adopted in <new-dir> (`archive verify` reports it). Only sealed history travels in a backup: a commit still waiting for a `prikk seal` is made again there\n",
        ),
    ] {
        for prikk in [
            V055,
            V057,
            Some((0, 60, 0)),
            Some((0, 61, 0)),
            Some((0, 62, 0)),
            None,
        ] {
            let e = format_failure(said, prikk);
            assert!(
                matches!(
                    e,
                    StorageError::FormatMarker {
                        verb: "tree",
                        version: None
                    }
                ),
                "{what} / {prikk:?}: {e:?}"
            );
        }
    }
    // Another integrity error, or the sentence inside a longer one, stays a refusal.
    for said in [
        "error: integrity error: the block store is damaged\n",
        "error: integrity error: the repository format marker .prikk/FORMAT holds \"x\", which is not a format number this version reads (it reads formats 6 and 7) and more\n",
    ] {
        let e = format_failure(said, V057);
        assert!(matches!(e, StorageError::Refused { .. }), "{said}: {e:?}");
    }
}

#[test]
fn a_failed_objects_that_is_not_a_list_makes_the_list_not_whole_and_the_rest_of_the_report_is_still_read()
 {
    // M24: a value of another type must not fail the whole `verify` report.
    const ALL: &str =
        r#"{"stage":"objects","status":"evaluated"},{"stage":"refs","status":"evaluated"}"#;
    for (what, value) in [
        ("null", "null"),
        ("a string", r#""none""#),
        ("a number", "0"),
        ("a boolean", "true"),
        ("an object", r#"{"count":0}"#),
    ] {
        let report = report_with_failed_objects(true, &[], ALL, Some(value));
        assert_eq!(report.failed_objects, None, "{what}");
        assert!(!report.block_seals_are_whole(), "{what}");
        assert!(report.verdict.ok, "{what}");
        assert_eq!(report.stages.len(), 2, "{what}: the stages are read");
        assert!(!report.is_partial(), "{what}");
    }
    // A list is kept as sent, and an empty one is whole.
    let kept = report_with_failed_objects(true, &[], ALL, Some(r#"[{"object_type":"block"}]"#));
    assert_eq!(kept.failed_objects.as_ref().map(Vec::len), Some(1));
    let whole = report_with_failed_objects(true, &[], ALL, Some("[]"));
    assert_eq!(whole.failed_objects, Some(Vec::new()));
    assert!(whole.block_seals_are_whole());
}
