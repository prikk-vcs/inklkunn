#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use super::*;

#[test]
fn a_path_into_a_seed_directory_never_reaches_an_error() {
    let said = "error: author signing is required: no seed at /dev/shm/inklkunn/inklkunn-seeds-0123456789abcdef0123456789abcdef/author.seed. Create one with `prikk key generate --out /dev/shm/inklkunn/inklkunn-seeds-ffffffffffffffffffffffffffffffff/x.seed` first";
    let clean = scrub(said);
    assert!(
        !clean.contains("inklkunn-seeds-") && !clean.contains("/dev/shm"),
        "{clean}"
    );
    assert!(clean.contains("no seed at <seed directory>."), "{clean}");
    assert!(
        clean.contains("--out <seed directory>` first"),
        "the rest of the sentence stays: {clean}"
    );
    // Nothing to scrub, nothing changes; and a quoted path ends at the quote.
    assert_eq!(
        scrub("error: precondition not met"),
        "error: precondition not met"
    );
    assert_eq!(
        scrub("cannot read '/a/inklkunn-seeds-ab/x' now"),
        "cannot read '<seed directory>' now"
    );
    assert_eq!(scrub("inklkunn-seeds-ab"), "<seed directory>");
    assert_eq!(scrub(""), "");
}

#[test]
fn a_refused_write_carries_prikks_words_without_the_seed_path() {
    // Exercise `outcome` itself with a failed run whose stderr names a seed file.
    let run = Run {
        status: std::process::Command::new("false")
            .status()
            .expect("false runs"),
        stdout: Vec::new(),
        stderr: b"error: no seed at /run/inklkunn-seeds-00ff/author.seed\n".to_vec(),
        timed_out: false,
        output_exceeded: false,
    };
    let e = outcome(no_binary(), "commit", run, 1 << 30).unwrap_err();
    let shown = e.to_string();
    assert!(
        !shown.contains("inklkunn-seeds-") && !shown.contains("/run/"),
        "{shown}"
    );
    assert!(shown.contains("<seed directory>"), "{shown}");
}

/// A binary that is not there: a call that is not a format error never asks for the version.
fn no_binary() -> &'static std::ffi::OsStr {
    std::ffi::OsStr::new("/nonexistent/prikk")
}

fn run_of(wait_status: i32, stderr: &str) -> Run {
    use std::os::unix::process::ExitStatusExt;
    Run {
        status: std::process::ExitStatus::from_raw(wait_status),
        stdout: Vec::new(),
        stderr: stderr.as_bytes().to_vec(),
        timed_out: false,
        output_exceeded: false,
    }
}

#[test]
fn a_call_that_died_of_its_memory_ceiling_is_the_ceiling_and_never_a_refusal() {
    // The shapes the driver already knows (PK-9), through the one classifier: an allocator abort, a segfault,
    // a loader failure, bubblewrap running out of memory, a signal reported as 128 + n.
    for (what, run) in [
        (
            "an allocator abort",
            run_of(6, "memory allocation of 629145648 bytes failed"),
        ),
        ("a segfault", run_of(11, "")),
        ("a signal under bwrap", run_of(139 << 8, "")),
        (
            "a loader failure",
            run_of(
                127 << 8,
                "error while loading shared libraries: cannot allocate TLS",
            ),
        ),
        ("bwrap out of memory", run_of(1 << 8, "Out of memory")),
    ] {
        match outcome(no_binary(), "verify", run, 1 << 30) {
            Err(SignerError::CeilingExceeded { verb, bytes }) => {
                assert_eq!((verb.as_str(), bytes), ("verify", 1 << 30), "{what}");
            }
            other => panic!("{what}: {other:?}"),
        }
    }
    // A refusal is still a refusal, and the same text is not mistaken for a ceiling when the run succeeded.
    assert!(matches!(
        outcome(
            no_binary(),
            "commit",
            run_of(1 << 8, "error: precondition not met: x"),
            1 << 30
        ),
        Err(SignerError::Refused(_))
    ));
    assert!(
        outcome(
            no_binary(),
            "commit",
            run_of(0, "memory allocation of 8 bytes failed"),
            1 << 30
        )
        .is_ok()
    );
    // Its words tell an operator it is neither refused nor failed.
    let shown = SignerError::CeilingExceeded {
        verb: "seal".into(),
        bytes: 1,
    }
    .to_string();
    assert!(
        shown.contains("memory ceiling") && shown.contains("not refused"),
        "{shown}"
    );
}

#[test]
fn only_the_whole_resource_message_of_a_failed_stage_is_a_ceiling_hit() {
    let report = |status: &str, message: &str| {
        serde_json::json!({
            "schema_version": "verify-report-v1",
            "verdict": {"ok": false, "failed_conditions": []},
            "stages": [
                {"stage": "objects", "status": status, "message": message},
                {"stage": "refs", "status": "evaluated"}
            ]
        })
        .to_string()
        .into_bytes()
    };
    // The measured shape, and Rust's text for a raw ENOMEM.
    assert!(resource_failure_in(&report(
        "failed",
        "i/o error: out of memory"
    )));
    assert!(resource_failure_in(&report(
        "failed",
        " i/o error: Cannot allocate memory (os error 12) "
    )));
    // Damage that merely mentions the words, a different status, no message, a different prefix, no report.
    for (what, bytes) in [
        (
            "a page named like the failure",
            report(
                "failed",
                "integrity error: pages/out of memory.md is damaged",
            ),
        ),
        (
            "the words inside another i/o error",
            report("failed", "i/o error: out of memory for pages/x.md"),
        ),
        (
            "a stage that was not run",
            report("not_evaluated", "i/o error: out of memory"),
        ),
        (
            "a different prefix",
            report("failed", "integrity error: out of memory"),
        ),
        ("not json", b"error: out of memory".to_vec()),
        ("an empty report", b"{}".to_vec()),
    ] {
        assert!(!resource_failure_in(&bytes), "{what}");
    }
}

#[test]
fn the_queue_is_read_from_the_plain_text_of_status_strictly() {
    let text = |records: &str, torn: &str, queue: &str| {
        format!(
            "prikk repository: /x/.prikk\nactive WAL records: {records}\ntrailing partial WAL bytes: {torn}\nheads/main RefState: abc\ncurrent branch: heads/main\nqueued patches: {queue}\nstatus: multi-operation text diff minimization and plugins not yet implemented\n"
        )
    };
    assert_eq!(
        parse_status_text(&text("1", "0", "1 targeting heads/main")),
        Ok(StatusText {
            wal_records: 1,
            torn_bytes: 0,
            queued: 1,
            target: Some("heads/main".to_owned())
        })
    );
    assert_eq!(
        parse_status_text(&text("0", "0", "0")),
        Ok(StatusText {
            wal_records: 0,
            torn_bytes: 0,
            queued: 0,
            target: None
        })
    );
    for (what, bad) in [
        (
            "a count that is not a number",
            text("one", "0", "1 targeting heads/main"),
        ),
        (
            "a queue of words",
            text("1", "0", "some targeting heads/main"),
        ),
        ("a torn count that is not a number", text("1", "-1", "0")),
        (
            "no queue line",
            "active WAL records: 1\ntrailing partial WAL bytes: 0\n".to_owned(),
        ),
        (
            "no log line",
            "trailing partial WAL bytes: 0\nqueued patches: 0\n".to_owned(),
        ),
        (
            "the queue twice",
            format!(
                "{}queued patches: 0\n",
                text("1", "0", "1 targeting heads/main")
            ),
        ),
        ("nothing", String::new()),
    ] {
        assert!(parse_status_text(&bad).is_err(), "{what}");
    }
}

#[test]
fn the_trust_list_is_read_strictly() {
    // W3, W5: `prikk trust maintainer list --format json` (measured on prikk 0.55.0). The ids and the public keys come
    // from it; a list that is not exactly that shape is refused and nothing is concluded from it.
    let key = |id: &str, c: char| {
        format!(
            r#"{{"key_id": "{id}", "public_key": "{}"}}"#,
            c.to_string().repeat(64)
        )
    };
    let list = |schema: &str, keys: &[String]| {
        format!(
            r#"{{"schema_version": "{schema}", "keys": [{}]}}"#,
            keys.join(", ")
        )
    };
    let good = parse_trust_list(list("trust-list-v1", &[key("a", '1'), key("b", '2')]).as_bytes())
        .unwrap();
    assert_eq!(
        good,
        [
            TrustedKey {
                key_id: "a".to_owned(),
                public_key: "1".repeat(64)
            },
            TrustedKey {
                key_id: "b".to_owned(),
                public_key: "2".repeat(64)
            }
        ]
    );
    assert!(
        parse_trust_list(list("trust-list-v1", &[]).as_bytes())
            .unwrap()
            .is_empty()
    );
    for (what, bad) in [
        ("another schema", list("trust-list-v2", &[key("a", '1')])),
        (
            "a duplicated id",
            list("trust-list-v1", &[key("a", '1'), key("a", '2')]),
        ),
        ("an empty id", list("trust-list-v1", &[key("", '1')])),
        (
            "a public key in capitals",
            list("trust-list-v1", &[key("a", 'A')]),
        ),
        (
            "a short public key",
            r#"{"schema_version": "trust-list-v1", "keys": [{"key_id": "a", "public_key": "abc"}]}"#
                .to_owned(),
        ),
        (
            "no public key",
            r#"{"schema_version": "trust-list-v1", "keys": [{"key_id": "a"}]}"#.to_owned(),
        ),
        (
            "no keys",
            r#"{"schema_version": "trust-list-v1"}"#.to_owned(),
        ),
        (
            "not a report",
            "adopted maintainer keys, in adoption order:".to_owned(),
        ),
    ] {
        assert!(
            matches!(
                parse_trust_list(bad.as_bytes()),
                Err(SignerError::Damaged(_))
            ),
            "{what}"
        );
    }
}

#[test]
fn the_trust_check_is_read_strictly() {
    // W-3: `prikk trust maintainer check --key-id <id> --format json` (`trust-check-v1`, measured on prikk 0.54.0 to
    // 0.62.0): exit 0 and the public key for an adopted key, exit 1 and `null` for one that is not; the report and the
    // exit code must agree, and the answer must be for the id asked.
    let adopted = |id: &str, key: &str| {
        format!(
            r#"{{"schema_version": "trust-check-v1", "key_id": "{id}", "trusted": true, "public_key": "{key}"}}"#
        )
    };
    let not_adopted = |id: &str| {
        format!(
            r#"{{"schema_version": "trust-check-v1", "key_id": "{id}", "trusted": false, "public_key": null}}"#
        )
    };
    let key = "7".repeat(64);
    assert_eq!(
        parse_trust_check("k", true, adopted("k", &key).as_bytes()),
        Ok(Some(TrustedKey {
            key_id: "k".to_owned(),
            public_key: key.clone()
        }))
    );
    assert_eq!(
        parse_trust_check("k", false, not_adopted("k").as_bytes()),
        Ok(None)
    );
    for (what, exit_ok, bad) in [
        ("another id", true, adopted("other", &key)),
        ("adopted, but exit 1", false, adopted("k", &key)),
        ("not adopted, but exit 0", true, not_adopted("k")),
        (
            "a public key in capitals",
            true,
            adopted("k", &"A".repeat(64)),
        ),
        ("a short public key", true, adopted("k", "abc")),
        (
            "another schema",
            true,
            adopted("k", &key).replace("trust-check-v1", "trust-check-v2"),
        ),
        (
            "no verdict",
            true,
            r#"{"schema_version": "trust-check-v1", "key_id": "k"}"#.to_owned(),
        ),
        ("not a report", true, "trusted: k".to_owned()),
    ] {
        assert!(
            matches!(
                parse_trust_check("k", exit_ok, bad.as_bytes()),
                Err(SignerError::Damaged(_))
            ),
            "{what}"
        );
    }
}

#[test]
fn only_prikks_refusal_for_a_closed_current_branch_sends_the_list_to_the_check() {
    // W-3: both halves of the sentence prikk has used since 0.42.0 (measured through 0.62.0); anything else that
    // refuses a list is its own failure and is not read in another way.
    // The advice after it is 0.54.0's to 0.62.0's, and 0.63.0's.
    for said in [
        "precondition not met: .prikk/current-branch names heads/side, which is closed; run `prikk branch switch heads/<name>` to a branch that exists and is open, or `prikk branch create` it",
        "precondition not met: .prikk/current-branch names heads/side, which is closed; run `prikk branch switch heads/<name>` to a branch that exists and is open; where none is, `prikk branch create heads/<new> --from heads/<name>` makes one to switch to; `--ref` given explicitly still works meanwhile",
    ] {
        assert_eq!(closed_current_branch(said), Some("heads/side"), "{said}");
        assert_eq!(
            refused(said.to_owned()),
            SignerError::CurrentBranchClosed {
                branch: "heads/side".to_owned()
            }
        );
    }
    for other in [
        "",
        "precondition not met: ref heads/main does not exist in this repository",
        "unsupported format version: 9",
        "precondition not met: .prikk/current-branch names heads/gone, which does not exist",
        "the branch heads/main, which is closed, was named",
        // X-4: the sentence from the start of the first line, with the ref as one word, and nothing else.
        "note: precondition not met: .prikk/current-branch names heads/main, which is closed; x",
        "damaged-repository: x\nprecondition not met: .prikk/current-branch names heads/main, which is closed; x",
        "precondition not met: .prikk/current-branch names heads/main, which is closed",
        "precondition not met: .prikk/current-branch names x\ny, which is closed; x",
        "precondition not met: .prikk/current-branch names a branch that, which is closed; x",
        "precondition not met: .prikk/current-branch names , which is closed; x",
    ] {
        assert_eq!(closed_current_branch(other), None, "{other}");
    }
}

#[test]
fn a_closed_current_branch_is_said_in_inklkunns_words_with_the_way_out_and_never_prikks_advice() {
    // M0-5. The way out was measured on prikk 0.54.0, 0.62.0 and 0.63.0; none exists for `heads/main`.
    let said = |branch: &str| {
        SignerError::CurrentBranchClosed {
            branch: branch.to_owned(),
        }
        .to_string()
    };
    let (view, first) = (said("heads/side"), said("heads/main"));
    for text in [&view, &first] {
        assert!(
            text.contains("was closed outside inklkunn")
                && text.contains("inklkunn closes no branch"),
            "{text}"
        );
        assert!(
            !text.contains("branch create") && !text.contains("prikk refused"),
            "{text}"
        );
    }
    // M0-29: only the other branch is called *the repository's current branch*; a closed `heads/main` need not be it (0.65.0).
    assert!(
        view.starts_with(
            "the repository's current branch, `heads/side`, was closed outside inklkunn"
        ),
        "{view}"
    );
    assert!(
        first.starts_with(
            "`heads/main` was closed outside inklkunn, and inklkunn closes no branch."
        ) && !first.contains("current branch"),
        "{first}"
    );
    assert!(
        view.contains("`heads/side`")
            && view.contains("stop the server")
            && view.contains("is in the way of its files (prikk before 0.64.0)")
            && view.contains("everything except `.prikk`")
            && view.find("`prikk branch switch heads/main`")
                < view.find("everything except `.prikk`")
            && view.contains("`prikk branch switch heads/main`")
            && view.contains("Keep what you moved until the wiki takes changes again"),
        "{view}"
    );
    // M0-8: who can have closed it, in both.
    for text in [&view, &first] {
        assert_says_who_can_close(text);
    }
    assert!(
        first.contains("inklkunn does not open `heads/main` again")
            && first.contains("backup")
            && !first.contains("branch switch"),
        "{first}"
    );
}

/// The line that says who can close a branch, and what to do where nobody known did (M0-8).
fn assert_says_who_can_close(text: &str) {
    for part in [
        "Closing a branch needs a maintainer key this repository trusts",
        "can add one of their own",
        "treat this wiki's maintainer key as exposed",
        "`docs/KEYS.md`, the compromise runbook",
        "`prikk trust maintainer list`",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
}

#[test]
fn only_prikks_refusal_to_switch_to_a_closed_branch_is_a_closed_view_and_it_is_said_in_inklkunns_words()
 {
    // M0-8. The first is what prikk 0.54.0 and 0.63.0 print, word for word.
    let said = "precondition not met: heads/side is closed; switch to an open branch (`prikk branch list` shows them)";
    assert_eq!(closed_view(said), Some("heads/side"));
    assert_eq!(
        refused(said.to_owned()),
        SignerError::ViewClosed {
            view: "heads/side".to_owned()
        }
    );
    for other in [
        "",
        "heads/side is closed; switch to an open branch",
        "precondition not met: heads/side is closed",
        "precondition not met: heads/side is closed; no more",
        "precondition not met: tags/one is closed; switch to an open branch",
        "precondition not met: the branch heads/side is closed; switch to an open branch",
        "precondition not met: x\nprecondition not met: heads/side is closed; switch to an open branch",
        // The closed current branch's own sentence is not this.
        "precondition not met: .prikk/current-branch names heads/side, which is closed; run x",
    ] {
        assert_eq!(closed_view(other), None, "{other}");
    }
    for view in ["heads/side", "heads/main"] {
        let shown = SignerError::ViewClosed {
            view: view.to_owned(),
        }
        .to_string();
        assert!(
            shown.starts_with(&format!(
                "the view `{view}` was closed outside inklkunn and takes no more changes"
            )) && shown.contains("backup taken before it was closed")
                && !shown.contains("branch list")
                && !shown.contains("branch switch"),
            "{shown}"
        );
        assert_says_who_can_close(&shown);
    }
}

#[test]
fn only_prikks_own_sentence_over_a_damaged_trust_chain_is_damage_and_it_says_the_repository_is() {
    // M0-7. The first two are what the published 0.63.0 printed, cut after the parenthesis opens.
    for said in [
        "integrity error: the trust chain is damaged (the chain holds 0 record(s) and its anchor (outside `.prikk/trust/`) records 1: the chain file was lost or cut); no writer trusts a damaged chain",
        "integrity error: the trust chain is damaged (the chain's witness (`.prikk/trust/witness.container`) is gone)",
    ] {
        assert!(damaged_trust_chain(said), "{said}");
        assert!(matches!(
            refused(said.to_owned()),
            SignerError::TrustChainDamaged(_)
        ));
        let shown = refused(said.to_owned()).to_string();
        assert!(
            shown.starts_with("prikk says the repository is damaged: integrity error"),
            "{shown}"
        );
    }
    for other in [
        "",
        "integrity error: the trust chain is damaged",
        "integrity error: the author key container has an incomplete tail at byte offset 0",
        "page \"integrity error: the trust chain is damaged (\" not found",
        "precondition not met: x\nintegrity error: the trust chain is damaged (y)",
    ] {
        assert!(!damaged_trust_chain(other), "{other}");
        assert!(matches!(refused(other.to_owned()), SignerError::Refused(_)));
    }
    // Damage of the other kind keeps its words.
    assert_eq!(
        SignerError::Damaged("x".to_owned()).to_string(),
        "prikk's output could not be read: x"
    );
}

/// A repository directory and a `prikk` that answers `trust maintainer list` with the refusal for a closed current
/// branch and anything else by printing `report` and then running `ending`.
fn check_that_ends(tag: &str, report: &str, ending: &str) -> SaysFixture {
    let f = SaysFixture::new(tag, report, "", 0);
    let script = format!(
        "#!/bin/sh\nD='{d}'\nif [ \"$1 $2 $3\" = 'trust maintainer list' ]; then echo 'error: precondition not met: .prikk/current-branch names heads/main, which is closed; run it elsewhere' >&2; exit 1; fi\ncat \"$D/out.txt\"\n{ending}\n",
        d = f.dir.display()
    );
    std::fs::write(f.dir.join("prikk"), script).unwrap();
    f
}

/// The ends that are no answer (X-1, Y-2): another exit status, a panic's, and two signals.
const NOT_AN_ANSWER: [(&str, &str); 4] = [
    ("exit 2", "exit 2"),
    ("a panic's exit", "echo 'thread panicked' >&2; exit 101"),
    ("a signal", "kill -TERM $$"),
    ("a kill", "kill -KILL $$"),
];

#[test]
fn a_check_that_did_not_exit_0_or_1_adopted_nothing_whatever_it_printed() {
    // X-1: a whole report followed by a panic, a signal or another exit status is that run's failure.
    let key = "7".repeat(64);
    let adopted = format!(
        r#"{{"schema_version": "trust-check-v1", "key_id": "k", "trusted": true, "public_key": "{key}"}}"#
    );
    let not_adopted = r#"{"schema_version": "trust-check-v1", "key_id": "k", "trusted": false, "public_key": null}"#;
    for (n, report) in [adopted.as_str(), not_adopted].into_iter().enumerate() {
        for (m, (how, ending)) in NOT_AN_ANSWER.into_iter().enumerate() {
            let f = check_that_ends(&format!("x1-{n}-{m}"), report, ending);
            let (writes, repo) = (f.writes(), f.repo());
            let checked = f.retry(|| writes.trusted_maintainer_check(&repo, "k"));
            assert!(checked.is_err(), "{how}: {checked:?}");
            let among = f.retry(|| writes.trusted_maintainers_among(&repo, &["k".to_owned()]));
            assert!(among.is_err(), "{how}: {among:?}");
        }
    }
    // The controls: exit 0 with the one report and exit 1 with the other are answers; each with the other's exit is not.
    for (tag, report, ending, answer) in [
        ("x1-yes", adopted.as_str(), "exit 0", Some(true)),
        ("x1-no", not_adopted, "exit 1", Some(false)),
        ("x1-yes-1", adopted.as_str(), "exit 1", None),
        ("x1-no-0", not_adopted, "exit 0", None),
    ] {
        let f = check_that_ends(tag, report, ending);
        let (writes, repo) = (f.writes(), f.repo());
        let checked = f.retry(|| writes.trusted_maintainer_check(&repo, "k"));
        assert_eq!(checked.ok().map(|k| k.is_some()), answer, "{tag}");
    }
}

#[test]
fn more_ids_than_the_bound_are_refused_without_repeating_prikks_advice() {
    // X-4: the stand-in's refusal of the list ends in words that are not inklkunn's to pass on.
    let f = check_that_ends("x4-bound", "", "exit 2");
    let (writes, repo) = (f.writes(), f.repo());
    let ids: Vec<String> = (0..=MAX_ASKED).map(|n| format!("k{n}")).collect();
    let r = f.retry(|| writes.trusted_maintainers_among(&repo, &ids));
    assert!(
        matches!(&r, Err(SignerError::Refused(why))
            if why.contains("more than the 1024") && !why.contains("run it elsewhere")),
        "{r:?}"
    );
}

#[test]
fn a_key_id_that_could_be_read_as_an_option_is_refused_before_anything_runs() {
    // X-4: the stand-in would answer anything with exit 0.
    let f = SaysFixture::new("x4-ids", "", "", 0);
    let (writes, repo) = (f.writes(), f.repo());
    for id in ["-x", "--help", "", "a b", "a=b", &"a".repeat(129)] {
        for refused in [
            writes.trusted_maintainer_check(&repo, id).map(|_| ()),
            writes.trust_maintainer(&repo, id, &"7".repeat(64)),
            writes.untrust_maintainer(&repo, id),
        ] {
            assert!(
                matches!(&refused, Err(SignerError::Refused(m)) if m.contains("does not begin with `-`")),
                "{id}: {refused:?}"
            );
        }
    }
}

// ---- who sealed which block: `block_seals` where prikk has it (0.57.0, PK-39), the text where it does not

const BLOCK_A: &str = "ab";
const BLOCK_B: &str = "cd";

fn id(half: &str) -> String {
    half.repeat(32)
}

#[test]
fn block_seals_are_read_strictly_and_a_report_without_them_is_an_older_prikk() {
    let report =
        |seals: &str| format!(r#"{{"schema_version":"verify-report-v1","block_seals":{seals}}}"#);
    let one = |block: &str, keys: &str| format!(r#"{{"block_id":"{block}","sealed_by":{keys}}}"#);
    // The field is absent: an older prikk, not an empty list.
    assert_eq!(
        parse_block_seals(br#"{"schema_version":"verify-report-v1"}"#),
        Ok(None)
    );
    // One pair per key a block's seal records; a block with none yields none.
    let good = report(&format!(
        "[{},{},{}]",
        one(&id(BLOCK_A), r#"["m1","m-2_x"]"#),
        one(&id(BLOCK_B), r#"["m1"]"#),
        one(&id("ef"), "[]")
    ));
    assert_eq!(
        parse_block_seals(good.as_bytes()),
        Ok(Some(vec![
            (id(BLOCK_A), "m1".to_owned()),
            (id(BLOCK_A), "m-2_x".to_owned()),
            (id(BLOCK_B), "m1".to_owned()),
        ]))
    );
    assert_eq!(parse_block_seals(report("[]").as_bytes()), Ok(Some(vec![])));
    for (what, bad) in [
        ("not a list", report(r#"{"a":1}"#)),
        ("not JSON", "block_seals".to_owned()),
        ("no block id", report(r#"[{"sealed_by":["m1"]}]"#)),
        (
            "a short block id",
            report(&format!("[{}]", one("abcd", r#"["m1"]"#))),
        ),
        (
            "an upper-case block id",
            report(&format!("[{}]", one(&id("AB"), r#"["m1"]"#))),
        ),
        (
            "no sealed_by",
            report(&format!(r#"[{{"block_id":"{}"}}]"#, id(BLOCK_A))),
        ),
        (
            "a key id with a space",
            report(&format!("[{}]", one(&id(BLOCK_A), r#"["bad key"]"#))),
        ),
        (
            "an empty key id",
            report(&format!("[{}]", one(&id(BLOCK_A), r#"[""]"#))),
        ),
        (
            "a key id that is not text",
            report(&format!("[{}]", one(&id(BLOCK_A), "[1]"))),
        ),
        (
            "a block twice",
            report(&format!(
                "[{},{}]",
                one(&id(BLOCK_A), r#"["m1"]"#),
                one(&id(BLOCK_A), r#"["m2"]"#)
            )),
        ),
    ] {
        assert!(parse_block_seals(bad.as_bytes()).is_err(), "{what}");
    }
}

/// A repository directory and a `prikk` that is a script: `verify --format json` prints `json`, `verify` prints
/// `text`, and every call is counted in `calls`.
struct SealsFixture {
    dir: PathBuf,
}

impl SealsFixture {
    fn new(tag: &str, json: &str, text: &str, json_exit: i32) -> Self {
        let dir = std::env::temp_dir().join(format!("inklkunn-seals-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("repo/.prikk")).unwrap();
        std::fs::write(dir.join("report.json"), json).unwrap();
        std::fs::write(dir.join("report.txt"), text).unwrap();
        let script = format!(
            "#!/bin/sh\nD='{d}'\necho \"$*\" >> \"$D/calls\"\n\
             if [ \"$1 $2 $3\" = 'verify --format json' ]; then cat \"$D/report.json\"; exit {json_exit}; fi\n\
             if [ \"$1\" = verify ]; then cat \"$D/report.txt\"; exit 0; fi\nexit 2\n",
            d = dir.display()
        );
        let path = dir.join("prikk");
        inklkunn_prikk::test_support::write_stand_in(&path, &script);
        SealsFixture { dir }
    }

    fn signers(&self) -> Result<Sealers, SignerError> {
        let writes = Writes::new(self.dir.join("prikk"), Sandbox::Unconfined);
        // A script just written can be refused with `ETXTBSY` while a sibling test forks.
        let mut r = writes.sealed_block_signers(&self.dir.join("repo"));
        for _ in 0..50 {
            if !matches!(&r, Err(SignerError::Unavailable(m)) if m.contains("Text file busy")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            r = writes.sealed_block_signers(&self.dir.join("repo"));
        }
        r
    }

    fn calls(&self) -> String {
        std::fs::read_to_string(self.dir.join("calls")).unwrap_or_default()
    }
}

impl Drop for SealsFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const EVALUATED: &str = r#"[{"stage":"objects","status":"evaluated"}]"#;

fn verify_json(extra: &str, ok: bool, stages: &str) -> String {
    let verdict = if ok {
        r#"{"ok":true,"failed_conditions":[]}"#
    } else {
        r#"{"ok":false,"failed_conditions":[{"id":"publication-trust","message":"x"}]}"#
    };
    format!(
        r#"{{"schema_version":"verify-report-v1","verdict":{verdict},"stages":{stages},"failed_objects":[]{extra}}}"#
    )
}

#[test]
fn a_prikk_that_reports_block_seals_is_read_there_and_its_text_is_never_asked() {
    let seals = format!(
        r#","block_seals":[{{"block_id":"{}","sealed_by":["old-key"],"trusted_by":null}}]"#,
        id(BLOCK_A)
    );
    // The report of a **failing** verification (a retired key): the text lists no sealed block then, the report does.
    let f = SealsFixture::new(
        "report",
        &verify_json(&seals, false, EVALUATED),
        &format!("sealed-block {}: a-different-key\n", id(BLOCK_B)),
        1,
    );
    assert_eq!(
        f.signers(),
        Ok(Sealers {
            pairs: vec![(id(BLOCK_A), "old-key".to_owned())],
            as_recorded: true
        })
    );
    assert_eq!(
        f.calls(),
        "verify --format json\n",
        "the text was not asked"
    );
}

#[test]
fn a_prikk_whose_report_has_no_block_seals_is_read_in_the_text() {
    let f = SealsFixture::new(
        "text",
        &verify_json("", true, EVALUATED),
        &format!(
            "verified repository: /x\nsealed-block {}: m1\n",
            id(BLOCK_B)
        ),
        0,
    );
    assert_eq!(
        f.signers(),
        Ok(Sealers {
            pairs: vec![(id(BLOCK_B), "m1".to_owned())],
            as_recorded: false
        })
    );
    assert_eq!(f.calls(), "verify --format json\nverify\n");
}

#[test]
fn a_report_that_is_not_complete_or_not_well_formed_gives_no_list() {
    let seals = format!(
        r#","block_seals":[{{"block_id":"{}","sealed_by":["old-key"]}}]"#,
        id(BLOCK_A)
    );
    // A stage that halted: the list may be short, and a short list would read as "nothing sealed late".
    let halted = SealsFixture::new(
        "halted",
        &verify_json(&seals, false, r#"[{"stage":"objects","status":"halted"}]"#),
        "",
        1,
    );
    assert!(
        matches!(halted.signers(), Err(SignerError::Unavailable(why)) if why.contains("did not run to the end")),
        "{:?}",
        halted.signers()
    );
    // A list in a shape nobody knows is damage, not "no seals".
    let malformed = SealsFixture::new(
        "malformed",
        &verify_json(r#","block_seals":"none""#, true, EVALUATED),
        &format!("sealed-block {}: m1\n", id(BLOCK_A)),
        0,
    );
    assert!(
        matches!(malformed.signers(), Err(SignerError::Damaged(_))),
        "{:?}",
        malformed.signers()
    );
    // A stage that failed for want of memory is the ceiling, not a list.
    let memory = SealsFixture::new(
        "memory",
        &verify_json(
            &seals,
            false,
            r#"[{"stage":"objects","status":"failed","message":"i/o error: out of memory"}]"#,
        ),
        "",
        1,
    );
    assert!(
        matches!(memory.signers(), Err(SignerError::CeilingExceeded { .. })),
        "{:?}",
        memory.signers()
    );
}

/// A failing report whose verdict names `conditions` (condition ids) over `stages`.
fn verify_json_failing(extra: &str, conditions: &[&str], stages: &str) -> String {
    let conditions: Vec<String> = conditions
        .iter()
        .map(|id| format!(r#"{{"id":"{id}","message":"x"}}"#))
        .collect();
    format!(
        r#"{{"schema_version":"verify-report-v1","verdict":{{"ok":false,"failed_conditions":[{}]}},"stages":{stages},"failed_objects":[]{extra}}}"#,
        conditions.join(",")
    )
}

#[test]
fn a_list_that_prikk_may_have_left_short_is_never_read_as_no_late_seals() {
    // Measured on the published 0.57.0 (m3-measurements, section 8): with a block or a ref container that cannot be read,
    // `block_seals` is short or empty while every stage is `evaluated`; a failed stage leaves it empty. The list is read
    // only where it is whole (a verification that holds, or fails on publication trust alone); anywhere else it is
    // *unavailable*, so that `sees_untrusted_keys` is never true over a list that may leave a block out.
    let seals = format!(
        r#","block_seals":[{{"block_id":"{}","sealed_by":["old-key"],"trusted_by":null}}]"#,
        id(BLOCK_A)
    );
    const BLOCKED: &str = r#"[{"stage":"refs","status":"failed","message":"integrity error: x"},{"stage":"later","status":"not_evaluated","blocked_by":"refs"}]"#;
    // prikk's own rule (reply of 2026-11-14, PK-39): a damaged Block is missing from the list and named in
    // `failed_objects`, whatever the verdict says of it.
    let named = verify_json_failing(&seals, &["publication-trust"], EVALUATED).replace(
        r#""failed_objects":[]"#,
        r#""failed_objects":[{"object_type":"block","class":"corrupt"}]"#,
    );
    let shapes: [(&str, String); 6] = [
        ("damaged-block-named", named),
        (
            "unreadable-container",
            verify_json_failing(&seals, &["item-failure"], EVALUATED),
        ),
        (
            "failed-stage",
            verify_json_failing(&seals, &["stage-failure", "item-failure"], BLOCKED),
        ),
        (
            "trust-and-container",
            verify_json_failing(&seals, &["publication-trust", "item-failure"], EVALUATED),
        ),
        (
            "unknown-condition",
            verify_json_failing(&seals, &["a-newer-condition"], EVALUATED),
        ),
        (
            "empty-list",
            verify_json_failing(r#","block_seals":[]"#, &["item-failure"], EVALUATED),
        ),
    ];
    for (tag, json) in shapes {
        let f = SealsFixture::new(
            tag,
            &json,
            &format!("sealed-block {}: m1\n", id(BLOCK_B)),
            1,
        );
        let r = f.signers();
        assert!(
            matches!(&r, Err(SignerError::Unavailable(why)) if why.contains("may be incomplete")),
            "{tag}: {r:?}"
        );
        assert_eq!(
            f.calls(),
            "verify --format json\n",
            "{tag}: the text, which lists less, is no fallback"
        );
    }
    // A retired key fails the verdict on publication trust alone, and its list is whole: that is the case the list is for.
    let retired = SealsFixture::new(
        "retired",
        &verify_json_failing(&seals, &["publication-trust"], EVALUATED),
        "",
        1,
    );
    assert_eq!(
        retired.signers(),
        Ok(Sealers {
            pairs: vec![(id(BLOCK_A), "old-key".to_owned())],
            as_recorded: true
        })
    );
    // An older prikk's report (no `block_seals`) that fails the same way is read in the text, as before M8: the text
    // claims no more than "the keys prikk still trusts" (`as_recorded: false`).
    let older = SealsFixture::new(
        "older",
        &verify_json_failing("", &["item-failure"], EVALUATED),
        &format!("sealed-block {}: m1\n", id(BLOCK_B)),
        1,
    );
    assert_eq!(
        older.signers(),
        Ok(Sealers {
            pairs: vec![(id(BLOCK_B), "m1".to_owned())],
            as_recorded: false
        })
    );
}

// ---- `prikk uncommit` (0.57.0, PK-43): a stand-in prikk for the three things it can answer

struct UncommitFixture {
    dir: PathBuf,
}

const PATCH: &str = "3aa5ec44bf476bc227a0ea4f8d55a4dc6d507819dd9c23d625cb555b83fe8156";

impl UncommitFixture {
    /// A `prikk` whose `uncommit <patch> --plan-only` prints `plan` to stdout and `plan_err` to stderr and exits with
    /// `plan_exit`, and whose `uncommit <patch>` prints `done`; every call is appended to `calls`.
    fn new(tag: &str, plan: &str, plan_err: &str, plan_exit: i32, done: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("inklkunn-uncommit-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("repo/.prikk")).unwrap();
        std::fs::write(dir.join("plan.txt"), plan).unwrap();
        std::fs::write(dir.join("plan.err"), plan_err).unwrap();
        std::fs::write(dir.join("done.txt"), done).unwrap();
        let script = format!(
            "#!/bin/sh\nD='{d}'\necho \"$*\" >> \"$D/calls\"\n\
             if [ \"$1\" = uncommit ] && [ \"$3\" = --plan-only ]; then cat \"$D/plan.txt\"; cat \"$D/plan.err\" >&2; exit {plan_exit}; fi\n\
             if [ \"$1\" = uncommit ]; then cat \"$D/done.txt\"; exit 0; fi\nexit 2\n",
            d = dir.display()
        );
        let path = dir.join("prikk");
        inklkunn_prikk::test_support::write_stand_in(&path, &script);
        UncommitFixture { dir }
    }

    fn writes(&self) -> Writes {
        Writes::new(self.dir.join("prikk"), Sandbox::Unconfined)
    }

    fn repo(&self) -> PathBuf {
        self.dir.join("repo")
    }

    fn calls(&self) -> String {
        std::fs::read_to_string(self.dir.join("calls")).unwrap_or_default()
    }

    /// Run `f` again while a script just written is refused with `ETXTBSY` (a sibling test forks).
    fn retry<T>(&self, mut f: impl FnMut() -> Result<T, SignerError>) -> Result<T, SignerError> {
        let mut r = f();
        for _ in 0..50 {
            if !matches!(&r, Err(SignerError::Unavailable(m)) if m.contains("Text file busy")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            r = f();
        }
        r
    }
}

impl Drop for UncommitFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const PLAN_TEXT: &str = "commit 3aa5ec44bf476bc227a0ea4f8d55a4dc6d507819dd9c23d625cb555b83fe8156 (sequence 1 on heads/main)\nmessage: m\n  edit-text pages/Home.md\nplan only -- nothing written\n";

#[test]
fn a_prikk_that_has_no_uncommit_is_an_answer_and_one_that_refuses_is_a_refusal() {
    // Before 0.57.0: exit 2, exactly this text. Not an error: the signer asks, and the answer is "no such verb".
    let none = UncommitFixture::new("none", "", "error: unknown command: uncommit\n", 2, "");
    assert_eq!(
        none.retry(|| none.writes().uncommit_plan(&none.repo(), PATCH)),
        Ok(None)
    );
    // 0.57.0 refusing for a reason of its own (the patch is not the newest, say) is a refusal with prikk's words.
    let refused = UncommitFixture::new(
        "refused",
        "",
        "error: precondition not met: patch X has others queued after it\n",
        1,
        "",
    );
    let r = refused.retry(|| refused.writes().uncommit_plan(&refused.repo(), PATCH));
    assert!(
        matches!(&r, Err(SignerError::Refused(why)) if why.contains("others queued after it")),
        "{r:?}"
    );
    // The same exit 2 with other words is not "no such verb": a usage error is not a missing capability.
    let usage = UncommitFixture::new(
        "usage",
        "",
        "error: uncommit: \"x\" is not a patch id\n",
        2,
        "",
    );
    let r = usage.retry(|| usage.writes().uncommit_plan(&usage.repo(), PATCH));
    assert!(!matches!(r, Ok(None)), "{r:?}");
}

#[test]
fn the_plan_of_uncommit_is_for_the_patch_asked_about_and_only_a_patch_id_is_ever_passed() {
    let ok = UncommitFixture::new("plan", PLAN_TEXT, "", 0, "");
    let plan = ok
        .retry(|| ok.writes().uncommit_plan(&ok.repo(), PATCH))
        .unwrap()
        .expect("a plan");
    assert_eq!(
        (plan.patch_id.as_str(), plan.target.as_str()),
        (PATCH, "heads/main")
    );
    assert_eq!(ok.calls(), format!("uncommit {PATCH} --plan-only\n"));
    // A plan for another patch is damage, not an offer.
    let other = "ab".repeat(32);
    let r = ok.writes().uncommit_plan(&ok.repo(), &other);
    assert!(matches!(r, Err(SignerError::Damaged(_))), "{r:?}");
    // Anything that is not a patch id never reaches an argument vector.
    let calls = ok.calls();
    for bad in ["", "abc", "--help", &PATCH.to_uppercase(), "x; rm -rf /"] {
        assert!(
            matches!(
                ok.writes().uncommit_plan(&ok.repo(), bad),
                Err(SignerError::Refused(_))
            ),
            "{bad}"
        );
        assert!(
            matches!(
                ok.writes().uncommit(&ok.repo(), bad),
                Err(SignerError::Refused(_))
            ),
            "{bad}"
        );
    }
    assert!(!ok.calls().contains("rm -rf"), "{}", ok.calls());
    assert_eq!(
        ok.calls().lines().count(),
        calls.lines().count(),
        "none of those ran prikk"
    );
}

#[test]
fn a_take_back_is_done_only_when_prikk_says_where_to_undo_it() {
    let said = "the queue is empty\ncommit taken back; undo with `prikk doctor --recovery-restore 4422e5ef2a44a122` (it refuses once anything has changed since)\n";
    let ok = UncommitFixture::new("done", PLAN_TEXT, "", 0, said);
    let run = ok.retry(|| ok.writes().uncommit(&ok.repo(), PATCH));
    assert_eq!(run, Ok("4422e5ef2a44a122".to_owned()));
    // Exit 0 with anything else is not "taken back".
    let silent = UncommitFixture::new("silent", PLAN_TEXT, "", 0, "all done\n");
    let r = silent.retry(|| silent.writes().uncommit(&silent.repo(), PATCH));
    assert!(matches!(r, Err(SignerError::Damaged(_))), "{r:?}");
}

/// A stand-in `prikk` that answers `--version` with `version` (and nothing else), in its own directory.
struct VersionOnly {
    dir: PathBuf,
}

impl VersionOnly {
    fn new(tag: &str, version: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("inklkunn-version-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("prikk");
        inklkunn_prikk::test_support::write_stand_in(
            &path,
            &format!(
                "#!/bin/sh\nif [ \"$1\" = --version ]; then echo 'prikk {version}'; exit 0; fi\nexit 2\n"
            ),
        );
        // A script just written can be refused with `ETXTBSY` while a sibling test forks.
        for _ in 0..100 {
            if std::process::Command::new(&path)
                .arg("--version")
                .output()
                .is_ok()
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        VersionOnly { dir }
    }

    fn binary(&self) -> std::ffi::OsString {
        self.dir.join("prikk").into_os_string()
    }
}

impl Drop for VersionOnly {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_repository_of_a_format_prikk_does_not_read_is_the_operators_mismatch_and_never_a_refusal_or_a_recovery()
 {
    // Measured: prikk 0.55.0 and 0.56.0 on a repository made by 0.57.0 (format 8), for every command:
    // `error: unsupported format version: 8`, exit 1.
    for version in ["0.55.0", "0.56.0"] {
        let old = VersionOnly::new(&format!("old-{version}"), version);
        let e = outcome(
            &old.binary(),
            "commit",
            run_of(1 << 8, "error: unsupported format version: 8\n"),
            1 << 30,
        )
        .unwrap_err();
        assert!(
            matches!(e, SignerError::UnsupportedFormat { version: 8 }),
            "{version}: {e:?}"
        );
        let shown = e.to_string();
        assert!(
            shown.contains("format 8") && shown.contains("nothing was done"),
            "{shown}"
        );
        assert!(!shown.contains("recover"), "no case for recovery: {shown}");
    }
    // Any other sentence is a refusal as before, whatever it names.
    for other in [
        "error: page \"unsupported format version: 8\" is not there\n",
        "error: unsupported format version: 8 (and more)\n",
        "error: unsupported format version: x\n",
    ] {
        let e = outcome(no_binary(), "commit", run_of(1 << 8, other), 1 << 30).unwrap_err();
        assert!(matches!(e, SignerError::Refused(_)), "{other}: {e:?}");
    }
}

#[test]
fn prikk_0_59_0s_waiting_line_and_lost_marker_are_read_as_they_are_and_its_suffixes_are_kept() {
    // M69 (b), (c): the line prikk prints after a second of waiting for a lock is not part of the refusal behind it; a
    // lost marker, or what a killed `init` leaves, is a damaged marker that names no number, on any version; and the two
    // suffixes of a lock refusal stay in its words.
    let waiting = "waiting for the active lock held by pid 4242 (it appears to be running); giving up after 5 s (PRIKK_LOCK_WAIT_SECONDS sets this)\n";
    let lost = "error: precondition not met: the format marker .prikk/FORMAT is absent: an `init` did not finish here: `prikk init` finishes it\n";
    let new = VersionOnly::new("lost", "0.59.0");
    for said in [lost.to_owned(), format!("{waiting}{lost}")] {
        let e = outcome(&new.binary(), "commit", run_of(1 << 8, &said), 1 << 30).unwrap_err();
        assert!(
            matches!(e, SignerError::FormatMarker { version: None }),
            "{said}: {e:?}"
        );
    }
    let e = outcome(
        no_binary(),
        "seal",
        run_of(
            1 << 8,
            &format!(
                "{waiting}error: precondition not met: the active lock is held by pid 4242 (waited 5 s: pid 4242 still appears to be running)\n"
            ),
        ),
        1 << 30,
    )
    .unwrap_err();
    assert_eq!(
        e,
        SignerError::Refused(
            "precondition not met: the active lock is held by pid 4242 (waited 5 s: pid 4242 still appears to be running)"
                .to_owned()
        )
    );
}

#[test]
fn the_same_sentence_from_a_prikk_that_reads_the_format_is_a_damaged_or_unknown_marker() {
    // M17 (finding R-a): `.prikk/FORMAT` written as `8` without its newline makes prikk 0.57.0 itself say
    // `unsupported format version: 8`; `9` is a number no table knows. Neither is "nothing is damaged".
    let new = VersionOnly::new("new", "0.57.0");
    let old = VersionOnly::new("old", "0.55.0");
    let say = |binary: &std::ffi::OsStr, said: &str| {
        outcome(binary, "commit", run_of(1 << 8, said), 1 << 30).unwrap_err()
    };
    let e = say(&new.binary(), "error: unsupported format version: 8\n");
    assert!(
        matches!(e, SignerError::FormatMarker { version: Some(8) }),
        "{e:?}"
    );
    let e = say(&new.binary(), "error: unsupported format version: 99\n");
    assert!(
        matches!(e, SignerError::FormatMarker { version: Some(99) }),
        "{e:?}"
    );
    let shown = e.to_string();
    assert!(
        shown.contains("format 99") && !shown.contains('8'),
        "{shown}"
    );
    assert!(shown.contains(".prikk/FORMAT"), "{shown}");
    assert!(
        !shown.contains("nothing in the repository is damaged"),
        "{shown}"
    );
    // A number the table does not know is a marker on an old prikk too; a binary that does not say its version
    // is never taken to refuse anything.
    let e = say(&old.binary(), "error: unsupported format version: 99\n");
    assert!(
        matches!(e, SignerError::FormatMarker { version: Some(99) }),
        "{e:?}"
    );
    let e = say(no_binary(), "error: unsupported format version: 8\n");
    assert!(
        matches!(e, SignerError::FormatMarker { version: Some(8) }),
        "{e:?}"
    );
    // The driver's conditions: exit 1 (not 2), no report on stdout, the number without a leading zero.
    for (what, run) in [
        (
            "exit 2",
            run_of(2 << 8, "error: unsupported format version: 8\n"),
        ),
        (
            "a leading zero",
            run_of(1 << 8, "error: unsupported format version: 08\n"),
        ),
        (
            "a signal",
            run_of(9, "error: unsupported format version: 8\n"),
        ),
    ] {
        let e = outcome(&new.binary(), "commit", run, 1 << 30).unwrap_err();
        assert!(
            !matches!(
                e,
                SignerError::FormatMarker { .. } | SignerError::UnsupportedFormat { .. }
            ),
            "{what}: {e:?}"
        );
    }
    // prikk 0.60.0 prints a `refusal-v1` document for this refusal too, with the same prose: it agrees with stderr and
    // the classification stands. A document that says another sentence is a refusal about the thing asked.
    let mut agreeing = run_of(1 << 8, "error: unsupported format version: 8\n");
    agreeing.stdout = br#"{"schema_version": "refusal-v1", "command": "status", "refusal": "refused", "reason": null, "message": "unsupported format version: 8", "details": null}"#.to_vec();
    let e = outcome(&new.binary(), "commit", agreeing, 1 << 30).unwrap_err();
    assert!(
        matches!(e, SignerError::FormatMarker { version: Some(8) }),
        "a refusal-v1 report that says the same: {e:?}"
    );
    let mut other = run_of(1 << 8, "error: unsupported format version: 8\n");
    other.stdout = br#"{"schema_version":"refusal-v1","refusal":"x","reason":null,"message":"something else"}"#.to_vec();
    let e = outcome(&new.binary(), "commit", other, 1 << 30).unwrap_err();
    assert!(
        !matches!(
            e,
            SignerError::FormatMarker { .. } | SignerError::UnsupportedFormat { .. }
        ),
        "a refusal-v1 report that says another sentence: {e:?}"
    );
}

// ---- a `refusal-v1` on a non-zero exit is prikk's refusal, for each verb whose report is the answer (M57)

/// A repository directory and a `prikk` that is a script: every call prints `stdout` and `stderr` and exits with `exit`.
struct SaysFixture {
    dir: PathBuf,
}

impl SaysFixture {
    fn new(tag: &str, stdout: &str, stderr: &str, exit: i32) -> Self {
        let dir = std::env::temp_dir().join(format!("inklkunn-says-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("repo/.prikk")).unwrap();
        std::fs::write(dir.join("out.txt"), stdout).unwrap();
        std::fs::write(dir.join("err.txt"), stderr).unwrap();
        let script = format!(
            "#!/bin/sh\nD='{d}'\ncat \"$D/out.txt\"; cat \"$D/err.txt\" >&2; exit {exit}\n",
            d = dir.display()
        );
        let path = dir.join("prikk");
        inklkunn_prikk::test_support::write_stand_in(&path, &script);
        SaysFixture { dir }
    }

    fn writes(&self) -> Writes {
        Writes::new(self.dir.join("prikk"), Sandbox::Unconfined)
    }

    fn repo(&self) -> PathBuf {
        self.dir.join("repo")
    }

    /// Run `f` again while a script just written is refused with `ETXTBSY` (a sibling test forks).
    fn retry<T>(&self, mut f: impl FnMut() -> Result<T, SignerError>) -> Result<T, SignerError> {
        let mut r = f();
        for _ in 0..50 {
            if !matches!(&r, Err(SignerError::Unavailable(m)) if m.contains("Text file busy")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            r = f();
        }
        r
    }

    /// What each of the three verbs answers (verb, error), when it answers with one.
    fn answers(&self) -> Vec<(&'static str, Option<SignerError>)> {
        let (writes, repo) = (self.writes(), self.repo());
        vec![
            ("verify", self.retry(|| writes.verify(&repo)).err()),
            (
                "worktree-status",
                self.retry(|| writes.worktree_clean(&repo)).err(),
            ),
            ("status", self.retry(|| writes.status(&repo)).err()),
        ]
    }
}

impl Drop for SaysFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const REFUSAL: &str = r#"{"schema_version":"refusal-v1","refusal":"precondition-not-met","reason":null,"message":"the queue is not readable: x"}"#;

#[test]
fn a_refusal_v1_on_exit_1_is_the_refusal_for_verify_worktree_status_and_status_and_never_damaged() {
    // The words come from the report's `message`, not from stderr (which says something else here).
    let f = SaysFixture::new("refusal", REFUSAL, "error: stderr's own words\n", 1);
    for (verb, answer) in f.answers() {
        assert_eq!(
            answer,
            Some(SignerError::Refused(
                "the queue is not readable: x".to_owned()
            )),
            "{verb}"
        );
    }
}

/// What prikk 0.60.0 printed for a damaged or unknown format marker over `verify --format json`, `worktree-status
/// --format json` and `status --format json` (measured on the release binary, 2026-12-01): the document on stdout and
/// the same prose on stderr. The signer reads it as it read the prose alone on 0.54 - 0.59.
#[test]
fn a_refusal_v1_for_a_damaged_marker_is_a_damaged_marker_for_verify_worktree_status_and_status() {
    let integrity = "integrity error: the repository format marker .prikk/FORMAT holds \"8\\r\", which is not a format number this version reads (it reads formats 6, 7 and 8)";
    let document = |id: &str, message: &str| {
        format!(
            r#"{{"schema_version": "refusal-v1", "command": "verify", "refusal": "{id}", "reason": null, "message": {}, "details": null}}"#,
            serde_json::to_string(message).unwrap()
        )
    };
    for (id, message, version) in [
        ("refused", "unsupported format version: 8", Some(8)),
        ("refused", "unsupported format version: 99", Some(99)),
        ("damaged-repository", integrity, None),
        // T-3: the document's id is not checked; an id prikk has not used before changes nothing.
        ("a-new-id", "unsupported format version: 8", Some(8)),
        ("a-new-id", integrity, None),
    ] {
        let f = SaysFixture::new(
            "marker",
            &document(id, message),
            &format!("error: {message}\n"),
            1,
        );
        for (verb, answer) in f.answers() {
            assert_eq!(
                answer,
                Some(SignerError::FormatMarker { version }),
                "{verb}: {message}"
            );
        }
    }
    // A refusal that is about something else keeps its words.
    let f = SaysFixture::new(
        "marker-else",
        &document("point-not-found", "no such point: heads/x"),
        "error: no such point: heads/x\n",
        1,
    );
    for (verb, answer) in f.answers() {
        assert_eq!(
            answer,
            Some(SignerError::Refused("no such point: heads/x".to_owned())),
            "{verb}"
        );
    }
}

#[test]
fn a_refusal_v1_without_a_message_falls_back_to_stderrs_words_and_then_to_a_plain_refusal() {
    let empty = r#"{"schema_version":"refusal-v1","refusal":"x","reason":null,"message":""}"#;
    let f = SaysFixture::new("empty-err", empty, "error: stderr's own words\n", 1);
    for (verb, answer) in f.answers() {
        assert_eq!(
            answer,
            Some(SignerError::Refused("stderr's own words".to_owned())),
            "{verb}"
        );
    }
    // No stderr either: still a refusal, never a damaged report.
    let f = SaysFixture::new("empty-none", empty, "", 1);
    for (verb, answer) in f.answers() {
        assert!(
            matches!(answer, Some(SignerError::Refused(_))),
            "{verb}: {answer:?}"
        );
    }
}

#[test]
fn a_refusal_v1_message_never_carries_a_seed_path() {
    let said = r#"{"schema_version":"refusal-v1","refusal":"x","reason":null,"message":"no seed at /run/inklkunn-seeds-00ff/author.seed."}"#;
    let f = SaysFixture::new("scrub", said, "", 1);
    for (verb, answer) in f.answers() {
        let Some(SignerError::Refused(m)) = answer else {
            panic!("{verb}: {answer:?}");
        };
        assert!(
            !m.contains("inklkunn-seeds-") && m.contains("<seed directory>"),
            "{verb}: {m}"
        );
    }
}

#[test]
fn another_report_on_stdout_is_still_the_report_and_a_document_of_another_schema_is_still_damaged()
{
    // A document of another schema is damaged where it answers the way the report would: with the field, under the
    // exit that goes with it. Without the field it is the run's failure (Z-2), as the next block has it.
    // The answer of `worktree-status` on a dirty tree: exit 1 and its own report. It is read, not refused.
    let dirty = r#"{"schema_version":"worktree-status-report-v1","clean":false}"#;
    let f = SaysFixture::new("dirty", dirty, "", 1);
    assert_eq!(f.retry(|| f.writes().worktree_clean(&f.repo())), Ok(false));
    // A document that is no report of the verb's schema is a damaged report, as before.
    let other = r#"{"schema_version":"something-else-v9","clean":false,"verdict":{"ok":false},"message":"hello"}"#;
    let f = SaysFixture::new("other", other, "", 1);
    for (verb, answer) in f.answers() {
        // `status` prints no report with exit 1 (Y-2), so what it printed there is not read at all.
        let as_expected = match verb {
            "status" => matches!(answer, Some(SignerError::Refused(_))),
            _ => matches!(answer, Some(SignerError::Damaged(_))),
        };
        assert!(as_expected, "{verb}: {answer:?}");
    }
    let without = r#"{"schema_version":"something-else-v9","message":"hello"}"#;
    let f = SaysFixture::new("other-without", without, "", 1);
    for (verb, answer) in f.answers() {
        assert!(
            matches!(&answer, Some(SignerError::Refused(why)) if why.contains("without a reason")),
            "{verb}: {answer:?}"
        );
    }
}

// ---- `trust_maintainer` reads the adoption back (ledger PK-93, N-17): a stand-in prikk that lists what it is told to

struct AdoptionFixture {
    dir: PathBuf,
}

const ADOPTED_ID: &str = "inklkunn-w-maintainer";

impl AdoptionFixture {
    /// A `prikk` whose `trust maintainer add …` exits `add_exit` and whose `trust maintainer list --format json`
    /// prints `list` (exit `list_exit`); every call is appended to `calls`.
    fn new(tag: &str, add_exit: i32, list: &str, list_exit: i32) -> Self {
        let dir = std::env::temp_dir().join(format!("inklkunn-adopt-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("repo/.prikk")).unwrap();
        std::fs::write(dir.join("list.json"), list).unwrap();
        let script = format!(
            "#!/bin/sh\nD='{d}'\necho \"$*\" >> \"$D/calls\"\n\
             if [ \"$1 $2 $3\" = 'trust maintainer add' ]; then exit {add_exit}; fi\n\
             if [ \"$1 $2 $3\" = 'trust maintainer list' ]; then cat \"$D/list.json\"; exit {list_exit}; fi\nexit 2\n",
            d = dir.display()
        );
        let path = dir.join("prikk");
        inklkunn_prikk::test_support::write_stand_in(&path, &script);
        AdoptionFixture { dir }
    }

    /// The adoption of `ADOPTED_ID` with the public key of 64 `c`s.
    fn adopt(&self) -> Result<(), SignerError> {
        let writes = Writes::new(self.dir.join("prikk"), Sandbox::Unconfined);
        let repo = self.dir.join("repo");
        let mut r = writes.trust_maintainer(&repo, ADOPTED_ID, &"c".repeat(64));
        // A script just written can be refused with `ETXTBSY` while a sibling test forks.
        for _ in 0..50 {
            if !matches!(&r, Err(SignerError::Unavailable(m)) if m.contains("Text file busy")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            r = writes.trust_maintainer(&repo, ADOPTED_ID, &"c".repeat(64));
        }
        r
    }

    fn calls(&self) -> String {
        std::fs::read_to_string(self.dir.join("calls")).unwrap_or_default()
    }
}

impl Drop for AdoptionFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn trust_list_of(keys: &[(&str, char)]) -> String {
    let keys: Vec<String> = keys
        .iter()
        .map(|(id, c)| {
            format!(
                r#"{{"key_id": "{id}", "public_key": "{}"}}"#,
                c.to_string().repeat(64)
            )
        })
        .collect();
    format!(
        r#"{{"schema_version": "trust-list-v1", "keys": [{}]}}"#,
        keys.join(", ")
    )
}

#[test]
fn an_adoption_is_read_back_and_taken_when_the_id_is_listed_with_exactly_the_key_given() {
    // The honest path: one add, then one read of the list, in that order; other keys beside it change nothing.
    for (tag, list) in [
        ("alone", trust_list_of(&[(ADOPTED_ID, 'c')])),
        (
            "beside",
            trust_list_of(&[("other", 'a'), (ADOPTED_ID, 'c'), ("another", 'b')]),
        ),
    ] {
        let f = AdoptionFixture::new(tag, 0, &list, 0);
        assert_eq!(f.adopt(), Ok(()), "{tag}");
        let calls = f.calls();
        let lines: Vec<&str> = calls.lines().collect();
        assert_eq!(lines.len(), 2, "{tag}: {calls}");
        assert!(
            lines.first().is_some_and(|l| l.starts_with(
                "trust maintainer add --key-id inklkunn-w-maintainer --public-key cccc"
            )),
            "{tag}: {calls}"
        );
        assert_eq!(
            lines.get(1).copied(),
            Some("trust maintainer list --format json"),
            "{tag}"
        );
    }
}

#[test]
fn an_adoption_that_the_list_does_not_show_exactly_as_given_is_a_damaged_adoption() {
    for (what, list) in [
        (
            "the id is listed with another key",
            trust_list_of(&[(ADOPTED_ID, 'd')]),
        ),
        (
            "the id is listed with another key beside the right key under another id",
            trust_list_of(&[("other", 'c'), (ADOPTED_ID, 'd')]),
        ),
        ("the id is not listed", trust_list_of(&[("other", 'c')])),
        ("the list is empty", trust_list_of(&[])),
    ] {
        let f = AdoptionFixture::new("mismatch", 0, &list, 0);
        let Err(SignerError::Damaged(said)) = f.adopt() else {
            panic!("{what}: a mismatched list is a damaged adoption");
        };
        assert!(
            said.contains(ADOPTED_ID) && said.contains("damaged"),
            "{what}: {said}"
        );
        assert_eq!(
            f.calls().lines().count(),
            2,
            "{what}: added, then read back"
        );
    }
}

#[test]
fn an_adoption_whose_list_cannot_be_read_is_not_taken_as_made() {
    for (what, list, exit) in [
        ("not a report", "adopted maintainer keys:\n", 0),
        (
            "another schema",
            r#"{"schema_version": "trust-list-v2", "keys": []}"#,
            0,
        ),
        ("prikk refuses", "", 1),
    ] {
        let f = AdoptionFixture::new("unreadable", 0, list, exit);
        assert!(f.adopt().is_err(), "{what}");
    }
    // An add that prikk refuses is its own refusal, and no list is read.
    let f = AdoptionFixture::new("refused", 1, &trust_list_of(&[(ADOPTED_ID, 'c')]), 0);
    assert!(f.adopt().is_err());
    assert_eq!(f.calls().lines().count(), 1, "{}", f.calls());
}

// ---- the signer's `verify` reader holds a report to the driver's rule about `received_unadopted` (U-1)

/// What prikk 0.60.0 printed for `verify --format json` over a clean repository and over a damaged one (exit 1, a
/// complete failing report), **measured** on the release binary (T-5): both print `"received_unadopted": []`.
const VERIFY_CLEAN_0_60: &str =
    include_str!("../../../inklkunn-prikk/tests/fixtures/verify-clean-0.60.0.json");
const VERIFY_FAILING_0_60: &str =
    include_str!("../../../inklkunn-prikk/tests/fixtures/verify-failing-0.60.0.json");

/// `report` without its `received_unadopted` field, or with `value` in its place.
fn with_received_unadopted(report: &str, value: Option<serde_json::Value>) -> String {
    let mut doc: serde_json::Value = serde_json::from_str(report).unwrap();
    let object = doc.as_object_mut().unwrap();
    assert!(
        object.remove("received_unadopted").is_some(),
        "the measured report prints the field"
    );
    if let Some(value) = value {
        object.insert("received_unadopted".to_owned(), value);
    }
    doc.to_string()
}

/// A `prikk` script: `verify` prints `report` and exits with `exit`; `--version` appends a line to `asks` and prints
/// `version_said` (exit 0), or exits 1 with nothing when `version_said` is `None`.
struct VerifyAs {
    dir: PathBuf,
}

impl VerifyAs {
    fn new(tag: &str, report: &str, exit: i32, version_said: Option<&str>) -> Self {
        let dir =
            std::env::temp_dir().join(format!("inklkunn-verify-as-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("repo/.prikk")).unwrap();
        std::fs::write(dir.join("report.json"), report).unwrap();
        let version = match version_said {
            Some(said) => format!("echo '{said}'; exit 0"),
            None => "exit 1".to_owned(),
        };
        let script = format!(
            "#!/bin/sh\nD='{d}'\n\
             if [ \"$1\" = --version ]; then echo asked >> \"$D/asks\"; {version}; fi\n\
             cat \"$D/report.json\"; exit {exit}\n",
            d = dir.display()
        );
        let path = dir.join("prikk");
        inklkunn_prikk::test_support::write_stand_in(&path, &script);
        VerifyAs { dir }
    }

    fn writes(&self) -> Writes {
        Writes::new(self.dir.join("prikk"), Sandbox::Unconfined)
    }

    fn repo(&self) -> PathBuf {
        self.dir.join("repo")
    }

    /// How many times the version was asked.
    fn asks(&self) -> usize {
        std::fs::read_to_string(self.dir.join("asks")).map_or(0, |text| text.lines().count())
    }

    /// Run `f` again while a script just written is refused with `ETXTBSY` (a sibling test forks).
    fn retry<T>(&self, mut f: impl FnMut() -> Result<T, SignerError>) -> Result<T, SignerError> {
        let mut r = f();
        for _ in 0..50 {
            if !matches!(&r, Err(SignerError::Unavailable(m)) if m.contains("Text file busy")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            r = f();
        }
        r
    }
}

impl Drop for VerifyAs {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_verify_report_without_received_unadopted_is_damaged_from_prikk_0_60_0_and_none_before_it() {
    let clean = with_received_unadopted(VERIFY_CLEAN_0_60, None);
    let failing = with_received_unadopted(VERIFY_FAILING_0_60, None);
    for (what, report, exit, ok) in [("clean", &clean, 0, true), ("failing", &failing, 1, false)] {
        // A prikk that says 0.60.0 (or later), and one whose version cannot be read: the field is always printed
        // there, so its absence is a report that is not one.
        for (said, tag) in [
            (Some("prikk 0.60.0"), "0.60.0"),
            (Some("prikk 0.60.1"), "0.60.1"),
            (Some("prikk 1.0.0"), "1.0.0"),
            (Some("not a version"), "unreadable"),
            (Some(""), "silent"),
            (None, "fails"),
        ] {
            let f = VerifyAs::new(&format!("damaged-{what}-{tag}"), report, exit, said);
            let (writes, repo) = (f.writes(), f.repo());
            let r = f.retry(|| writes.verify(&repo));
            let Err(SignerError::Damaged(sentence)) = &r else {
                panic!("{what} on {tag}: {r:?}");
            };
            assert_eq!(
                *sentence,
                inklkunn_prikk::received_unadopted_missing_sentence("the signer"),
                "{what} on {tag}"
            );
            assert_eq!(f.asks(), 1, "{what} on {tag}: asked once");
            // Every variant passes through the one function.
            assert!(
                matches!(
                    f.retry(|| writes.verify_writable(&repo)),
                    Err(SignerError::Damaged(_))
                ),
                "{what} on {tag}: verify_writable"
            );
            assert!(
                matches!(
                    f.retry(|| writes.verify_run(&repo)),
                    Err(SignerError::Damaged(_))
                ),
                "{what} on {tag}: verify_run"
            );
            assert!(
                matches!(
                    f.retry(|| writes.verify_run_beside_cleanup(&repo)),
                    Err(SignerError::Damaged(_))
                ),
                "{what} on {tag}: verify_run_beside_cleanup"
            );
        }
        // Before 0.60.0 the field does not exist: an absent one is "none", a verdict as it says.
        for (said, tag) in [
            ("prikk 0.59.0", "0.59.0"),
            ("prikk 0.57.0", "0.57.0"),
            ("prikk 0.55.0", "0.55.0"),
            ("prikk 0.54.0", "0.54.0"),
        ] {
            let f = VerifyAs::new(&format!("none-{what}-{tag}"), report, exit, Some(said));
            let (writes, repo) = (f.writes(), f.repo());
            let r = f.retry(|| writes.verify(&repo));
            let Ok(report) = &r else {
                panic!("{what} on {tag}: {r:?}");
            };
            assert_eq!(report.verdict.ok, ok, "{what} on {tag}");
            assert!(report.received_unadopted.is_none());
            assert!(!report.received_history_is_unverified());
            assert_eq!(f.asks(), 1, "{what} on {tag}: one ask per verify");
        }
    }
}

#[test]
fn a_verify_report_that_prints_received_unadopted_never_asks_the_version() {
    // Printed, whatever its value (a value that is not a list is `received_history_is_unverified`'s business): the
    // binary counts the asks, and one that cannot be asked at all must not matter.
    for (what, value) in [
        ("empty list", serde_json::json!([])),
        ("a finding", serde_json::json!([{"key": "x"}])),
        ("not a list", serde_json::json!("odd")),
    ] {
        for (file, report, exit) in [
            ("clean", VERIFY_CLEAN_0_60, 0),
            ("failing", VERIFY_FAILING_0_60, 1),
        ] {
            let with = with_received_unadopted(report, Some(value.clone()));
            for (n, version_said) in [None, Some("prikk 0.59.0"), Some("prikk 0.60.0")]
                .into_iter()
                .enumerate()
            {
                let tag = format!("asks-{}-{file}-{n}", what.replace(' ', "-"));
                let f = VerifyAs::new(&tag, &with, exit, version_said);
                let (writes, repo) = (f.writes(), f.repo());
                let r = f.retry(|| writes.verify(&repo));
                assert!(r.is_ok(), "{what} {file} {version_said:?}: {r:?}");
                assert_eq!(f.asks(), 0, "{what} {file} {version_said:?}: nothing asked");
            }
        }
    }
}

// ---- Y-2: the other reports are read only with the exit they go with

/// A `prikk` that prints `report` and ends as `ending` says; a plain `verify` and `doctor` print `text` and end as
/// `text_ending` says.
fn ends_with(tag: &str, report: &str, ending: &str, text: &str, text_ending: &str) -> SaysFixture {
    let f = SaysFixture::new(tag, report, "", 0);
    std::fs::write(f.dir.join("text.txt"), text).unwrap();
    let script = format!(
        "#!/bin/sh\nD='{d}'\nif [ \"$*\" = verify ] || [ \"$*\" = doctor ]; then cat \"$D/text.txt\"; {text_ending}; fi\ncat \"$D/out.txt\"\n{ending}\n",
        d = f.dir.display()
    );
    std::fs::write(f.dir.join("prikk"), script).unwrap();
    f
}

const RECEIVED: &str = r#","received_unadopted":[]"#;

fn sealed_by() -> String {
    format!(
        r#"{RECEIVED},"block_seals":[{{"block_id":"{}","sealed_by":["old-key"]}}]"#,
        id(BLOCK_A)
    )
}

/// That `got` is **the failure of the run itself**, in the class a run that ended `ending` gets (Z-3): an exit 0 whose
/// report does not go with it "gave no answer"; a death by signal is the memory ceiling's, as every run's is classified
/// (PK-9); any other end is that run's refusal, in its status or its own words. Not just any error: a `Text file busy`
/// that outlasted the retries must not pass for it.
fn is_the_runs_failure<T: std::fmt::Debug>(got: &Result<T, SignerError>, ending: &str, what: &str) {
    let signalled = ending.starts_with("kill ");
    let expected = match got {
        Err(SignerError::Unavailable(why)) => ending == "exit 0" && why.contains("gave no answer"),
        Err(SignerError::CeilingExceeded { .. }) => signalled,
        Err(SignerError::Refused(why)) => {
            !signalled
                && ending != "exit 0"
                && (why.contains("without a reason") || why.contains("thread panicked"))
        }
        _ => false,
    };
    assert!(expected, "{what}, {ending}: {got:?}");
}

/// The reader named `how` over each of `reports` followed by each end that is no answer: none is read.
fn never_an_answer<T: std::fmt::Debug>(
    tag: &str,
    reports: &[String],
    read: impl Fn(&Writes, &Path) -> Result<T, SignerError>,
) {
    for (n, report) in reports.iter().enumerate() {
        for (m, (how, ending)) in NOT_AN_ANSWER.into_iter().enumerate() {
            let f = ends_with(&format!("{tag}-{n}-{m}"), report, ending, report, ending);
            let (writes, repo) = (f.writes(), f.repo());
            let got = f.retry(|| read(&writes, &repo));
            is_the_runs_failure(&got, ending, &format!("{tag}, report {n}, {how}"));
        }
    }
}

/// What the reader makes of `report` under `exit`.
fn read_under<T>(
    tag: &str,
    report: &str,
    exit: i32,
    read: impl Fn(&Writes, &Path) -> Result<T, SignerError>,
) -> Result<T, SignerError> {
    let end = format!("exit {exit}");
    let f = ends_with(&format!("{tag}-c{exit}"), report, &end, report, &end);
    let (writes, repo) = (f.writes(), f.repo());
    f.retry(|| read(&writes, &repo))
}

#[test]
fn a_verify_report_is_read_only_with_the_exit_it_goes_with() {
    let passes = verify_json(RECEIVED, true, EVALUATED);
    let fails = verify_json(RECEIVED, false, EVALUATED);
    let read = |w: &Writes, r: &Path| w.verify(r).map(|v| v.verdict.ok);
    never_an_answer("y2-verify", &[passes.clone(), fails.clone()], read);
    never_an_answer("y2-writable", &[passes.clone(), fails.clone()], |w, r| {
        w.verify_writable(r).map(|v| v.verdict.ok)
    });
    assert_eq!(read_under("y2-vp", &passes, 0, read), Ok(true));
    assert_eq!(read_under("y2-vf", &fails, 1, read), Ok(false));
    // Each report under the other's exit.
    is_the_runs_failure(&read_under("y2-vp", &passes, 1, read), "exit 1", "passes");
    is_the_runs_failure(&read_under("y2-vf", &fails, 0, read), "exit 0", "fails");
}

#[test]
fn the_list_of_who_sealed_what_is_read_only_from_a_run_that_answered() {
    // From the report (prikk 0.57.0 and later).
    let passes = verify_json(&sealed_by(), true, EVALUATED);
    let fails = verify_json(&sealed_by(), false, EVALUATED);
    let read = |w: &Writes, r: &Path| w.sealed_block_signers(r).map(|s| s.pairs.len());
    never_an_answer("y2-seals", &[passes.clone(), fails.clone()], read);
    assert_eq!(read_under("y2-sp", &passes, 0, read), Ok(1));
    assert_eq!(read_under("y2-sf", &fails, 1, read), Ok(1));
    is_the_runs_failure(&read_under("y2-sp", &passes, 1, read), "exit 1", "passes");
    is_the_runs_failure(&read_under("y2-sf", &fails, 0, read), "exit 0", "fails");
    // From the text (an older prikk: the report has no `block_seals`).
    let older = verify_json(RECEIVED, true, EVALUATED);
    let text = format!("sealed-block {}: m1\n", id(BLOCK_B));
    for (m, (how, ending)) in NOT_AN_ANSWER.into_iter().enumerate() {
        let f = ends_with(
            &format!("y2-seals-text-{m}"),
            &older,
            "exit 0",
            &text,
            ending,
        );
        let (writes, repo) = (f.writes(), f.repo());
        let got = f.retry(|| read(&writes, &repo));
        is_the_runs_failure(&got, ending, how);
    }
    let f = ends_with("y2-seals-text-0", &older, "exit 0", &text, "exit 0");
    let (writes, repo) = (f.writes(), f.repo());
    assert_eq!(f.retry(|| read(&writes, &repo)), Ok(1));
}

#[test]
fn the_text_of_verify_is_read_only_from_a_run_that_answered() {
    for (n, (ok, end)) in [(true, "exit 0"), (false, "exit 1")]
        .into_iter()
        .enumerate()
    {
        let report = verify_json(RECEIVED, ok, EVALUATED);
        for (m, (how, ending)) in NOT_AN_ANSWER.into_iter().enumerate() {
            let tag = format!("y2-text-{n}-{m}");
            let f = ends_with(&tag, &report, end, "verified repository: /x\n", ending);
            let (writes, repo) = (f.writes(), f.repo());
            let got = f.retry(|| writes.verify_run(&repo).map(|v| v.report.verdict.ok));
            is_the_runs_failure(&got, ending, how);
        }
        let tag = format!("y2-text-{n}");
        let f = ends_with(&tag, &report, end, "verified repository: /x\n", end);
        let (writes, repo) = (f.writes(), f.repo());
        let got = f.retry(|| writes.verify_run(&repo).map(|v| v.report.verdict.ok));
        assert_eq!(got, Ok(ok));
    }
}

#[test]
fn a_worktree_status_report_is_read_only_with_the_exit_it_goes_with() {
    let clean = r#"{"schema_version":"worktree-status-report-v1","clean":true}"#.to_owned();
    let dirty = r#"{"schema_version":"worktree-status-report-v1","clean":false}"#.to_owned();
    let read = |w: &Writes, r: &Path| w.worktree_clean(r);
    never_an_answer("y2-worktree", &[clean.clone(), dirty.clone()], read);
    assert_eq!(read_under("y2-wc", &clean, 0, read), Ok(true));
    assert_eq!(read_under("y2-wd", &dirty, 1, read), Ok(false));
    is_the_runs_failure(&read_under("y2-wc", &clean, 1, read), "exit 1", "clean");
    is_the_runs_failure(&read_under("y2-wd", &dirty, 0, read), "exit 0", "dirty");
}

#[test]
fn a_status_report_is_read_only_with_exit_0() {
    let report = r#"{"schema_version":"status-report-v1","current_branch":"heads/main","active_wal_records":0,"trailing_partial_wal_bytes":0,"provisional_worktree":null,"interrupted_materialization":null,"queue":{"count":0,"target_ref":null,"patches":[]}}"#.to_owned();
    let short = |w: &Writes, r: &Path| w.status(r).map(|s| s.queue.count);
    let full = |w: &Writes, r: &Path| w.status_full(r).map(|s| s.queue.count);
    never_an_answer("y2-status", std::slice::from_ref(&report), short);
    never_an_answer("y2-status-full", std::slice::from_ref(&report), full);
    assert_eq!(read_under("y2-st", &report, 0, short), Ok(0));
    assert_eq!(read_under("y2-sf0", &report, 0, full), Ok(0));
    is_the_runs_failure(&read_under("y2-st", &report, 1, short), "exit 1", "short");
    is_the_runs_failure(&read_under("y2-sf0", &report, 1, full), "exit 1", "full");
}

#[test]
fn a_doctor_report_is_read_only_with_exit_0_or_1() {
    let report = "doctor repository: /x\nissue summary: errors=0, warnings=0, info=0\n".to_owned();
    let read = |w: &Writes, r: &Path| w.doctor(r).map(|_| ());
    never_an_answer("y2-doctor", std::slice::from_ref(&report), read);
    assert_eq!(read_under("y2-dr", &report, 0, read), Ok(()));
    assert_eq!(read_under("y2-dr", &report, 1, read), Ok(()));
}

#[test]
fn a_report_without_its_field_or_with_no_boolean_there_goes_with_no_exit() {
    // Z-2: per verb that answers by a boolean, a report without it and one with something else there, on exit 0 and on
    // exit 1, is not an answer: it is the run's failure, whatever the verb's parser would make of the document.
    let verify = |value: Option<serde_json::Value>| {
        let mut report: serde_json::Value =
            serde_json::from_str(&verify_json(RECEIVED, true, EVALUATED)).unwrap();
        let verdict = report
            .pointer_mut("/verdict")
            .and_then(serde_json::Value::as_object_mut)
            .unwrap();
        match value {
            Some(value) => verdict.insert("ok".to_owned(), value),
            None => verdict.remove("ok"),
        };
        report.to_string()
    };
    let others: [(&str, Option<serde_json::Value>); 4] = [
        ("absent", None),
        ("text", Some("true".into())),
        ("number", Some(0.into())),
        ("null", Some(serde_json::Value::Null)),
    ];
    for (what, value) in others {
        let field = |name: &str| {
            value
                .as_ref()
                .map_or_else(String::new, |v| format!(r#","{name}":{v}"#))
        };
        let worktree = format!(
            r#"{{"schema_version":"worktree-status-report-v1"{}}}"#,
            field("clean")
        );
        let check = format!(
            r#"{{"schema_version":"trust-check-v1","key_id":"k","public_key":"{}"{}}}"#,
            "7".repeat(64),
            field("trusted")
        );
        for (exit, ending) in [(0, "exit 0"), (1, "exit 1")] {
            let tag = |verb: &str| format!("z2-{verb}-{what}");
            let got = read_under(&tag("verify"), &verify(value.clone()), exit, |w, r| {
                w.verify(r).map(|v| v.verdict.ok)
            });
            is_the_runs_failure(&got, ending, &format!("verify, {what}"));
            let got = read_under(&tag("worktree"), &worktree, exit, |w, r| {
                w.worktree_clean(r)
            });
            is_the_runs_failure(&got, ending, &format!("worktree-status, {what}"));
            let got = read_under(&tag("check"), &check, exit, |w, r| {
                w.trusted_maintainer_check(r, "k").map(|k| k.is_some())
            });
            is_the_runs_failure(&got, ending, &format!("trust maintainer check, {what}"));
        }
    }
}

#[test]
fn only_prikks_refusal_of_a_write_to_a_closed_ref_is_a_closed_ref_and_it_is_said_without_prikks_advice()
 {
    // M0-28. The first is what prikk 0.65.0 prints for `commit --ref`, `seal --ref`, `merge --into` and `branch create`
    // onto a closed ref, word for word; the second is the same sentence from a call that names no ref.
    let said = "precondition not met: heads/side is closed; `prikk branch reopen heads/side` opens it again";
    let bare = "precondition not met: heads/side is closed; `prikk branch reopen heads/side` opens it again; or, to work on another branch, run `prikk branch switch heads/<name>` to a branch that exists and is open";
    for line in [said, bare] {
        assert_eq!(closed_ref(line), Some("heads/side"), "{line}");
        assert_eq!(
            refused(line.to_owned()),
            SignerError::ViewClosed {
                view: "heads/side".to_owned()
            },
            "{line}"
        );
    }
    // `heads/main` is the closed-`heads/main` error the signer already has.
    let main = "precondition not met: heads/main is closed; `prikk branch reopen heads/main` opens it again";
    assert_eq!(
        refused(main.to_owned()),
        SignerError::CurrentBranchClosed {
            branch: "heads/main".to_owned()
        }
    );
    // And what inklkunn says carries none of prikk's advice to reopen.
    for error in [refused(said.to_owned()), refused(main.to_owned())] {
        let shown = error.to_string();
        assert!(
            !shown.contains("reopen") && !shown.contains("opens it again"),
            "{shown}"
        );
    }
    for other in [
        "",
        "heads/side is closed; `prikk branch reopen heads/side` opens it again",
        "precondition not met: heads/side is closed",
        "precondition not met: heads/side is closed; `prikk branch reopen heads/side`",
        // The ref named twice must be the same ref.
        "precondition not met: heads/side is closed; `prikk branch reopen heads/other` opens it again",
        // Only a `;` may follow the sentence on its line.
        "precondition not met: heads/side is closed; `prikk branch reopen heads/side` opens it again, then more",
        "precondition not met: heads/side is closed; `prikk branch reopen heads/side` opens it againx",
        "precondition not met: tags/one is closed; `prikk branch reopen tags/one` opens it again",
        "precondition not met: the branch heads/side is closed; `prikk branch reopen the branch heads/side` opens it again",
        // A later line that is the sentence is not this one.
        "precondition not met: x\nprecondition not met: heads/side is closed; `prikk branch reopen heads/side` opens it again",
        // A line that only holds the words.
        "error: precondition not met: heads/side is closed; `prikk branch reopen heads/side` opens it again",
        // The two older sentences are not this.
        "precondition not met: heads/side is closed; switch to an open branch (`prikk branch list` shows them)",
        "precondition not met: .prikk/current-branch names heads/side, which is closed; run x",
    ] {
        assert_eq!(closed_ref(other), None, "{other}");
    }
}

/// prikk 0.66.0's judgement note before a write, as the published binary printed it (maintenance P66-0).
const NOTE: &str = "note: judging the whole history this write builds on (the trusted keys changed since the last judgement); this takes about 2 seconds for each 10,000 blocks\n";

/// prikk 0.66.0's refusal of `seal` on history a removed key signed, its first line as measured (P66-0).
const SEAL_REFUSED: &str = "error: precondition not met: cannot seal: the history of heads/main holds records this repository does not trust (9 finding(s); the first, PRIKK-TRUST-PUBLICATION-UNTRUSTED: ref-state 3efeb4459506b75a0da36e480232b07b70099efcccc8917e4a6463ec7807db0e has no trusted MAINTAINER signature). Ways out: if the key was removed by mistake, or its holder simply left, add it back (`prikk trust maintainer add`) and `prikk trust maintainer retire` it, which keeps what it signed and refuses what it signs next, then run the command again; if the key was compromised, leave heads/main as it is: no block of heads/main is free of that work.\n";

#[test]
fn only_prikks_refusal_over_untrusted_history_is_read_as_it_and_from_the_start_of_its_first_line() {
    // P66-2: the sentence, measured on 0.66.0 for `seal` and `branch create --from`; prikk types it but prints no id.
    let refusal = SEAL_REFUSED.trim().trim_start_matches("error: ");
    assert_eq!(history_not_trusted(refusal), Some("heads/main"));
    let create = refusal.replace("cannot seal: ", "cannot create heads/v2: ");
    assert_eq!(history_not_trusted(&create), Some("heads/main"));
    let view = refusal.replace(
        "cannot seal: the history of heads/main",
        "cannot seal: the history of heads/v1",
    );
    assert_eq!(history_not_trusted(&view), Some("heads/v1"));
    for (what, other) in [
        ("a later line", format!("precondition not met: x\n{refusal}")),
        ("inside a line", format!("x {refusal}")),
        ("no `cannot`", refusal.replace("cannot seal: ", "")),
        ("a ref that is not a branch", refusal.replace("history of heads/main", "history of tags/v1")),
        ("a ref of two words", refusal.replace("history of heads/main", "history of heads/a b")),
        ("an upper-case action", refusal.replace("cannot seal: ", "cannot Seal: ")),
        ("an action naming a path", refusal.replace("cannot seal: ", "cannot write /etc/x: ")),
        ("other words after the ref", refusal.replace("holds records this repository does not trust (", "holds records (")),
        ("the closed-ref sentence", "precondition not met: heads/side is closed; `prikk branch reopen heads/side` opens it again".to_owned()),
    ] {
        assert_eq!(history_not_trusted(&other), None, "{what}: {other}");
    }
}

#[test]
fn untrusted_history_is_said_in_inklkunns_words_with_the_prikk_that_still_writes_the_wiki_and_never_prikks_advice()
 {
    // P66-2: what it is, that nothing was lost, and the way out from the wiki's format; never prikk's advice.
    let said = |format: Option<u64>| {
        SignerError::HistoryNotTrusted {
            branch: "heads/main".to_owned(),
            format,
        }
        .to_string()
    };
    for (format, range) in [
        (Some(7), "run prikk 0.54.0 to 0.65.x for this server"),
        (Some(10), "run prikk 0.63.0 to 0.65.x for this server"),
    ] {
        let text = said(format);
        assert!(
            text.starts_with("this wiki retired a maintainer key by taking it out of the repository's trust, the way prikk before 0.61.0 needs, and prikk 0.66.0 and later write nothing on history such a key signed (`heads/main`); nothing was lost."),
            "{text}"
        );
        assert!(text.contains(range), "{text}");
        assert!(
            text.contains("until inklkunn 0.8.0 converts the wiki"),
            "{text}"
        );
        assert!(text.contains("docs/KEYS.md"), "{text}");
    }
    let unknown = said(None);
    assert!(unknown.contains("no range is named"), "{unknown}");
    for text in [said(Some(7)), said(Some(10)), unknown] {
        for never in [
            "trust maintainer add",
            "maintainer retire",
            "`retire`",
            "rotate",
            "format upgrade",
            "add it back",
            "prikk refused",
        ] {
            assert!(!text.contains(never), "{never}: {text}");
        }
    }
}

#[test]
fn every_first_line_classifier_reads_its_sentence_behind_prikk_0_66_0s_leading_note() {
    // P66-1: the note leads a write's refusal on 0.66.0; behind it every sentence the signer reads by its first line is
    // read as if it stood alone (and behind the waiting line too, in either order).
    let waiting = "waiting for the active lock held by pid 4242 (it appears to be running); giving up after 5 s (PRIKK_LOCK_WAIT_SECONDS sets this)\n";
    let read =
        |stderr: &str| outcome(no_binary(), "seal", run_of(1 << 8, stderr), 1 << 30).unwrap_err();
    for lead in [
        NOTE.to_owned(),
        format!("{NOTE}{NOTE}"),
        format!("{waiting}{NOTE}"),
        format!("{NOTE}{waiting}"),
    ] {
        assert_eq!(
            read(&format!("{lead}{SEAL_REFUSED}")),
            SignerError::HistoryNotTrusted {
                branch: "heads/main".to_owned(),
                format: None
            },
            "{lead}"
        );
        assert_eq!(
            read(&format!(
                "{lead}error: precondition not met: .prikk/current-branch names heads/side, which is closed; x\n"
            )),
            SignerError::CurrentBranchClosed {
                branch: "heads/side".to_owned()
            },
            "{lead}"
        );
        assert_eq!(
            read(&format!(
                "{lead}error: precondition not met: heads/side is closed; switch to an open branch\n"
            )),
            SignerError::ViewClosed {
                view: "heads/side".to_owned()
            },
            "{lead}"
        );
        assert_eq!(
            read(&format!(
                "{lead}error: precondition not met: heads/side is closed; `prikk branch reopen heads/side` opens it again\n"
            )),
            SignerError::ViewClosed {
                view: "heads/side".to_owned()
            },
            "{lead}"
        );
        assert!(
            matches!(
                read(&format!("{lead}error: integrity error: the trust chain is damaged (the anchor is lost)\n")),
                SignerError::TrustChainDamaged(m) if m.starts_with("integrity error: the trust chain is damaged (")
            ),
            "{lead}"
        );
        // An ordinary refusal carries its own words and nothing of the lines before it.
        assert_eq!(
            read(&format!(
                "{lead}error: precondition not met: the active lock is held by pid 4242\n"
            )),
            SignerError::Refused(
                "precondition not met: the active lock is held by pid 4242".to_owned()
            ),
            "{lead}"
        );
        // prikk's `unknown command` (the floor's answer to `uncommit`).
        assert!(
            crate::recover::text::uncommit_is_unknown(
                Some(2),
                &format!("{lead}error: unknown command: uncommit\n")
            ),
            "{lead}"
        );
    }
    // The format marker's sentences, which need the running prikk's version: a lost marker names no number on any.
    let new = VersionOnly::new("note", "0.66.0");
    let lost = "error: precondition not met: the format marker .prikk/FORMAT is absent: an `init` did not finish here: `prikk init` finishes it\n";
    let e = outcome(
        &new.binary(),
        "commit",
        run_of(1 << 8, &format!("{NOTE}{lost}")),
        1 << 30,
    )
    .unwrap_err();
    assert!(
        matches!(e, SignerError::FormatMarker { version: None }),
        "{e:?}"
    );
    let old = VersionOnly::new("note-old", "0.55.0");
    let e = outcome(
        &old.binary(),
        "commit",
        run_of(
            1 << 8,
            &format!("{NOTE}error: unsupported format version: 8\n"),
        ),
        1 << 30,
    )
    .unwrap_err();
    assert!(
        matches!(e, SignerError::UnsupportedFormat { version: 8 }),
        "{e:?}"
    );
    // The note's words after the refusal are the refusal's, and a note of another shape is not taken out.
    let e = read(&format!("{SEAL_REFUSED}{NOTE}"));
    assert!(matches!(e, SignerError::HistoryNotTrusted { .. }), "{e:?}");
    let near = NOTE.replace("2 seconds", "3 seconds");
    let e = read(&format!("{near}{SEAL_REFUSED}"));
    assert!(
        matches!(&e, SignerError::Refused(m) if m.starts_with("note: judging")),
        "{e:?}"
    );
}

/// **P69-4:** the way out for a wiki that prikk 0.66.0 and later no longer write names the prikk that does for the formats that have
/// one (10: a range), and for 11 (read only from prikk 0.69.0, which refuses) says that none does, naming both versions; the
/// refusal of a retirement says the same.
#[test]
fn the_way_out_names_a_range_for_format_10_and_no_prikk_for_format_11() {
    let ten = history_way_out(Some(10));
    assert!(
        ten.contains("run prikk 0.63.0 to 0.65.x for this server"),
        "{ten}"
    );
    let eleven = history_way_out(Some(11));
    assert!(
        eleven.contains("there is no prikk to run for it")
            && eleven.contains("no prikk writes this wiki")
            && eleven.contains("0.69.0")
            && eleven.contains("0.66.0")
            && !eleven.contains("run prikk 0."),
        "{eleven}"
    );
    // The retirement's refusal, on a prikk that refuses it.
    let refused_ten = crate::retirement_refusal(Some((0, 66, 0)), Some(10)).unwrap();
    assert!(
        refused_ten.contains("To retire a key, run prikk 0.63.0 to 0.65.x for this server"),
        "{refused_ten}"
    );
    let refused_eleven = crate::retirement_refusal(Some((0, 69, 0)), Some(11)).unwrap();
    assert!(
        refused_eleven.contains("No prikk retires a key for this wiki: no prikk writes this wiki")
            && refused_eleven.contains("0.69.0")
            && !refused_eleven.contains("To retire a key, run"),
        "{refused_eleven}"
    );
}

/// **RM-O12: prikk's refusal to read a worktree whose pointer a switch tore is read word for word**, as the other refusals are (P68 – P70): the
/// first line, from its start to its final stop, the view one word beginning `heads/` and named twice alike. What stands in the parentheses is
/// prikk's. A sentence that is only near this is a refusal like any other.
#[test]
fn only_prikks_refusal_that_names_an_interrupted_switch_is_one() {
    for (line, view) in [
        (
            "precondition not met: .prikk/current-branch is malformed (no trailing newline); a branch switch to heads/side was interrupted; run `prikk branch switch heads/side` to finish it.",
            "heads/side",
        ),
        (
            "precondition not met: .prikk/current-branch is malformed (it is empty); a branch switch to heads/main was interrupted; run `prikk branch switch heads/main` to finish it.\nmore",
            "heads/main",
        ),
    ] {
        assert_eq!(interrupted_switch(line), Some(view), "{line}");
    }
    for other in [
        // Another view the second time, or none.
        "precondition not met: .prikk/current-branch is malformed (no trailing newline); a branch switch to heads/side was interrupted; run `prikk branch switch heads/other` to finish it.",
        "precondition not met: .prikk/current-branch is malformed (no trailing newline); a branch switch to side was interrupted; run `prikk branch switch side` to finish it.",
        // Anything after the stop, a different file, a different tail, no detail.
        "precondition not met: .prikk/current-branch is malformed (no trailing newline); a branch switch to heads/side was interrupted; run `prikk branch switch heads/side` to finish it. Then retry.",
        "precondition not met: .prikk/other is malformed (no trailing newline); a branch switch to heads/side was interrupted; run `prikk branch switch heads/side` to finish it.",
        "precondition not met: .prikk/current-branch is malformed (); a branch switch to heads/side was interrupted; run `prikk branch switch heads/side` to finish it.",
        "precondition not met: .prikk/current-branch is malformed (no trailing newline); it must hold one local branch ref name followed by a newline, such as heads/main",
        // The sentence is not the first line.
        "precondition not met\nprecondition not met: .prikk/current-branch is malformed (no trailing newline); a branch switch to heads/side was interrupted; run `prikk branch switch heads/side` to finish it.",
        // Without the words prikk puts first.
        ".prikk/current-branch is malformed (no trailing newline); a branch switch to heads/side was interrupted; run `prikk branch switch heads/side` to finish it.",
        // The words somewhere in a line.
        "error: precondition not met: .prikk/current-branch is malformed (no trailing newline); a branch switch to heads/side was interrupted; run `prikk branch switch heads/side` to finish it.",
    ] {
        assert_eq!(interrupted_switch(other), None, "{other}");
    }
}

/// **The signer's two `log` reads (`tip` and `view_blocks`) ask a prikk of 0.73.0 and later for the positions, and one of 0.72.0 as
/// before** (P73; ledger PK-68): the stand-in answers `log-report-v2` to a plain `log` on 0.73.0 and `log-report-v1` to
/// `log --positions`, with prikk's own documents. The running version is asked **once** (the second read does not run `--version`).
/// **Mutation:** the flag never added: the 0.73.0 reads are refused as an unsupported schema and this test fails.
#[test]
fn the_signers_log_reads_ask_a_0_73_0_prikk_for_the_positions_and_a_0_72_0_one_as_before() {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../inklkunn-prikk/tests/fixtures/log-documents");
    for (tag, version, positions_known) in [("new", "0.73.0", true), ("old", "0.72.0", false)] {
        let dir =
            std::env::temp_dir().join(format!("inklkunn-logpos-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("repo/.prikk")).unwrap();
        let v1 = docs.join("bob-positions.json");
        let v2 = docs.join("bob-history.json");
        let (positions, plain) = if positions_known {
            (
                format!("cat '{}'", v1.display()),
                format!("cat '{}'", v2.display()),
            )
        } else {
            (
                "echo 'error: unknown argument --positions' >&2; exit 2".to_owned(),
                format!("cat '{}'", v1.display()),
            )
        };
        let script = format!(
            "#!/bin/sh\necho \"$*\" >> '{d}/calls'\ncase \"$1\" in\n  --version) echo 'prikk {version}' ;;\n  log) case \"$2\" in --positions) {positions} ;; *) {plain} ;; esac ;;\nesac\n",
            d = dir.display()
        );
        let path = dir.join("prikk");
        inklkunn_prikk::test_support::write_stand_in(&path, &script);
        let writes = Writes::new(&path, Sandbox::Unconfined);
        let repo = dir.join("repo");
        let retry = |f: &dyn Fn() -> Result<usize, SignerError>| {
            let mut r = f();
            for _ in 0..50 {
                if !matches!(&r, Err(SignerError::Unavailable(m)) if m.contains("Text file busy")) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
                r = f();
            }
            r
        };
        let tip = retry(&|| Ok(usize::from(writes.tip(&repo, "heads/main")?.is_some())))
            .unwrap_or_else(|e| panic!("{version}: tip: {e}"));
        assert_eq!(tip, 1, "{version}: the newest block is read");
        let blocks = retry(&|| Ok(writes.view_blocks(&repo, "heads/main", 5)?.len()))
            .unwrap_or_else(|e| panic!("{version}: view_blocks: {e}"));
        assert_eq!(blocks, 5, "{version}");

        let calls = std::fs::read_to_string(dir.join("calls")).unwrap();
        let logs: Vec<&str> = calls.lines().filter(|l| l.starts_with("log")).collect();
        assert_eq!(logs.len(), 2, "{version}: {calls}");
        for line in &logs {
            assert_eq!(
                line.starts_with("log --positions "),
                positions_known,
                "{version}: {line}"
            );
        }
        assert_eq!(
            calls.lines().filter(|l| *l == "--version").count(),
            1,
            "{version}: the version is asked once: {calls}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
