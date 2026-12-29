use super::*;

const V054: Version = (0, 54, 0);
const V055: Version = (0, 55, 0);
const V056: Version = (0, 56, 5);
const V057: Version = (0, 57, 0);
const V058: Version = (0, 58, 0);
const V060: Version = (0, 60, 0);
const V061: Version = (0, 61, 0);
const V062: Version = (0, 62, 0);
const V063: Version = (0, 63, 0);
const SAYS_8: &str = "error: unsupported format version: 8\n";

#[test]
fn the_one_table_says_format_8_is_read_from_0_57_0_on_9_from_0_61_0_on_10_from_0_63_0_on_11_from_0_69_0_on_12_from_0_72_0_on_and_nothing_else()
 {
    assert_eq!(first_reader(8), Some(V057));
    assert_eq!(first_reader(9), Some(V061));
    assert_eq!(first_reader(10), Some(V063));
    assert_eq!(first_reader(11), Some((0, 69, 0)));
    assert_eq!(first_reader(12), Some((0, 72, 0)));
    // The tests below use 99, a number no prikk has planned, for "a format this build knows nothing about".
    for other in [0, 1, 7, 13, 99, u64::MAX] {
        assert_eq!(first_reader(other), None, "{other}");
    }
}

#[test]
fn a_format_error_is_a_mismatch_only_where_the_running_prikk_is_known_not_to_read_it() {
    for old in [V054, V055, V056] {
        assert_eq!(
            classify_format_error(Some(1), b"", SAYS_8, Some(old)),
            Some(FormatError::Mismatch { format: 8 }),
            "{old:?}"
        );
    }
    // A prikk that reads format 8, a version nobody read, a version the table says nothing of.
    for (what, running) in [
        ("0.57.0", Some(V057)),
        ("0.58.0", Some(V058)),
        ("unknown", None),
    ] {
        assert_eq!(
            classify_format_error(Some(1), b"", SAYS_8, running),
            Some(FormatError::Marker { format: Some(8) }),
            "{what}"
        );
    }
    // A number the table does not know is a marker on every prikk, old or new.
    for running in [None, Some(V054), Some(V057), Some(V058), Some(V061)] {
        assert_eq!(
            classify_format_error(Some(1), b"", "unsupported format version: 99", running),
            Some(FormatError::Marker { format: Some(99) }),
            "{running:?}"
        );
    }
}

#[test]
fn a_format_9_repository_under_prikk_0_54_to_0_60_is_the_operators_mismatch_and_the_sentence_names_0_61_0()
 {
    // W-2. Measured: prikk 0.54.0 to 0.60.0 answer a format-9 repository (made by 0.61.0) with exactly this.
    let says_9 = "error: unsupported format version: 9\n";
    for old in [V054, V055, V056, V057, V058, (0, 59, 0), V060] {
        assert_eq!(
            classify_format_error(Some(1), b"", says_9, Some(old)),
            Some(FormatError::Mismatch { format: 9 }),
            "{old:?}"
        );
        // Beside the `refusal-v1` document 0.60.0 prints for it.
        let document = refusal_document_0_60("refused", message_of(says_9));
        assert_eq!(
            classify_format_error(Some(1), document.as_bytes(), says_9, Some(old)),
            Some(FormatError::Mismatch { format: 9 }),
            "{old:?} with the document"
        );
    }
    // From 0.61.0 on prikk reads format 9: the same sentence there, or from a prikk whose version is not known, is a
    // marker this build cannot judge, never a mismatch.
    for running in [Some(V061), Some(V062), Some((0, 63, 0)), None] {
        assert_eq!(
            classify_format_error(Some(1), b"", says_9, running),
            Some(FormatError::Marker { format: Some(9) }),
            "{running:?}"
        );
    }
    let said = unsupported_format_sentence(9);
    assert!(
        said.contains("format 9") && said.contains("0.61.0") && !said.contains("0.57.0"),
        "{said}"
    );
    assert!(said.contains("does not read"), "{said}");
}

#[test]
fn the_driver_and_the_signer_ask_with_the_same_conditions() {
    let refusal = br#"{"schema_version":"refusal-v1","refusal":"precondition-not-met","reason":null,"message":"x"}"#;
    let not_a_refusal = br#"{"schema_version":"verify-report-v1"}"#;
    // Exit 1, and no `refusal-v1` report.
    assert!(classify_format_error(Some(1), not_a_refusal, SAYS_8, Some(V055)).is_some());
    assert!(classify_format_error(Some(1), b"", SAYS_8, Some(V055)).is_some());
    assert_eq!(
        classify_format_error(Some(1), refusal, SAYS_8, Some(V055)),
        None
    );
    for code in [Some(0), Some(2), Some(101), Some(137), None] {
        assert_eq!(
            classify_format_error(code, b"", SAYS_8, Some(V055)),
            None,
            "{code:?}"
        );
    }
    // The sentence is whole, and the number has no leading zero and at most nine digits.
    for said in [
        "error: unsupported format version: 08",
        "error: unsupported format version: 008",
        "error: unsupported format version: 1234567890",
        "error: unsupported format version: eight",
        "error: unsupported format version: 8 and more",
        "error: page \"unsupported format version: 8\" is not there",
        "",
    ] {
        assert_eq!(
            classify_format_error(Some(1), b"", said, Some(V055)),
            None,
            "{said}"
        );
    }
}

#[test]
fn the_sentences_name_the_number_prikk_gave_and_the_marker_sentence_claims_nothing_is_intact() {
    let mismatch = unsupported_format_sentence(8);
    assert!(
        mismatch.contains("format 8") && mismatch.contains("0.57.0"),
        "{mismatch}"
    );
    let marker = format_marker_sentence(99);
    assert!(marker.contains("format 99"), "{marker}");
    assert!(!marker.contains('8'), "never a fixed 8: {marker}");
    assert!(
        marker.contains(".prikk/FORMAT") && marker.contains("backup"),
        "{marker}"
    );
    for said in [&mismatch, &marker, &format_marker_sentence(8)] {
        assert!(
            !said.contains("nothing in the repository is damaged"),
            "{said}"
        );
    }
}

/// prikk's integrity error as measured on 0.55.0 (`reads` is what it lists) and 0.57.0, for a marker it cannot read as
/// a number (M20). `holds` is the marker's first line in Rust's `Debug` escapes, as prikk prints it.
fn integrity_error(holds: &str, reads: &str) -> String {
    format!(
        "error: integrity error: the repository format marker .prikk/FORMAT holds \"{holds}\", which is not a format number this version reads (it reads formats {reads})\n"
    )
}

#[test]
fn prikks_integrity_error_for_a_marker_that_is_not_a_number_is_a_damaged_marker_on_every_prikk() {
    // The four markers of the review (`8\r\n`, ` 8\n`, `x\n`, an empty file), as 0.55.0 and 0.57.0 printed them, and
    // the escapes `Debug` writes for other bytes.
    for holds in [
        r"8\r",
        " 8",
        "x",
        "",
        r#"a\"b"#,
        r"x\ny",
        r"8\t",
        r"\\",
        r"\u{0}\u{7f}",
        "é",
        "99999999999999999999",
    ] {
        for reads in ["6 and 7", "6, 7 and 8"] {
            for running in [None, Some(V054), Some(V055), Some(V057), Some(V058)] {
                assert_eq!(
                    classify_format_error(Some(1), b"", &integrity_error(holds, reads), running),
                    Some(FormatError::Marker { format: None }),
                    "{holds} / {reads} / {running:?}"
                );
            }
        }
    }
    // With or without the `error:` prefix and padded, as for the other sentence.
    let bare = "integrity error: the repository format marker .prikk/FORMAT holds \"x\", which is not a format number this version reads (it reads formats 6 and 7)";
    assert_eq!(
        classify_format_error(Some(1), b"", &format!("  {bare}\n"), Some(V057)),
        Some(FormatError::Marker { format: None })
    );
}

#[test]
fn the_integrity_error_is_matched_whole_and_under_the_same_conditions_as_the_other_sentence() {
    let sound = integrity_error("x", "6 and 7");
    let refusal = br#"{"schema_version":"refusal-v1","refusal":"precondition-not-met","reason":null,"message":"x"}"#;
    assert!(classify_format_error(Some(1), b"", &sound, Some(V055)).is_some());
    assert_eq!(
        classify_format_error(Some(1), refusal, &sound, Some(V055)),
        None
    );
    for code in [Some(0), Some(2), Some(101), None] {
        assert_eq!(
            classify_format_error(code, b"", &sound, Some(V055)),
            None,
            "{code:?}"
        );
    }
    let head = "error: integrity error: the repository format marker .prikk/FORMAT holds ";
    let tail = ", which is not a format number this version reads (it reads formats 6 and 7)";
    for (what, said) in [
        // A name the repository's contributors chose never makes some other refusal a format error.
        ("a page title", "error: page \"integrity error: the repository format marker .prikk/FORMAT holds \\\"x\\\", which is not a format number this version reads (it reads formats 6 and 7)\" not found".to_owned()),
        ("a longer sentence", format!("{}\n and more", integrity_error("x", "6 and 7"))),
        ("a bare quote inside the text", format!("{head}\"x\"y\"{tail}")),
        ("a text that is not quoted", format!("{head}x{tail}")),
        ("an unclosed text", format!("{head}\"x{tail}")),
        ("an escape Debug does not write", format!("{head}\"\\q\"{tail}")),
        ("a unicode escape without braces", format!("{head}\"\\u0041\"{tail}")),
        ("an empty unicode escape", format!("{head}\"\\u{{}}\"{tail}")),
        ("a unicode escape of seven digits", format!("{head}\"\\u{{1234567}}\"{tail}")),
        ("a text that ends in a backslash", format!("{head}\"x\\\"{tail}")),
        ("another file", integrity_error("x", "6 and 7").replace(".prikk/FORMAT", ".prikk/OTHER")),
        ("another reason", integrity_error("x", "6 and 7").replace("is not a format number", "is a format number")),
        ("no list", integrity_error("x", "")),
        ("a list that is not numbers", integrity_error("x", "six and seven")),
        ("a list with a leading zero", integrity_error("x", "06 and 7")),
        ("a list with a number too long", integrity_error("x", "6 and 1234567890")),
        ("a list with an empty item", integrity_error("x", "6, , 7")),
        ("a list that goes on", integrity_error("x", "6 and 7) and more (")),
        ("nothing after the list", sound.replace(')', "")),
        ("another word for the error", sound.replace("integrity error", "i/o error")),
    ] {
        assert_eq!(
            classify_format_error(Some(1), b"", &said, Some(V057)),
            None,
            "{what}: {said}"
        );
    }
}

#[test]
fn the_sentence_for_a_marker_that_is_not_a_number_names_the_file_and_claims_nothing_is_intact() {
    let said = unreadable_marker_sentence();
    assert_eq!(marker_sentence(None), said);
    assert_eq!(marker_sentence(Some(99)), format_marker_sentence(99));
    assert!(
        said.contains(".prikk/FORMAT")
            && said.contains("backup")
            && said.contains("not a format number"),
        "{said}"
    );
    assert!(
        said.contains("do not take the rest of the repository to be intact"),
        "{said}"
    );
    assert!(!said.chars().any(|c| c.is_ascii_digit()), "{said}");
}

#[test]
fn only_the_leading_lines_of_exactly_the_waiting_shape_are_taken_out_of_stderr() {
    use crate::without_leading_notices as strip;
    let waiting = "waiting for the active lock held by pid 4242 (it appears to be running); giving up after 5 s (PRIKK_LOCK_WAIT_SECONDS sets this)";
    let refusal = "error: precondition not met: x";
    // One, several, the other locks prikk names, a bound of a different size, and a last line with no newline.
    assert_eq!(strip(&format!("{waiting}\n{refusal}")), refusal);
    assert_eq!(strip(&format!("{waiting}\n{waiting}\n{refusal}")), refusal);
    assert_eq!(strip(&format!("{waiting}\r\n{refusal}")), refusal);
    for what in [
        "ref lock",
        "container:ref-log lock",
        "ref publication in flight",
    ] {
        let line = waiting.replace("active lock", what);
        assert_eq!(strip(&format!("{line}\n{refusal}")), refusal, "{what}");
    }
    assert_eq!(
        strip(&format!("{}\n{refusal}", waiting.replace("5 s", "300 s"))),
        refusal
    );
    assert_eq!(strip(waiting), "");
    assert_eq!(strip(refusal), refusal);
    assert_eq!(strip(""), "");
    // Nothing but the leading lines: the same words after the refusal, or inside a longer line, are the refusal's.
    let later = format!("{refusal}\n{waiting}");
    assert_eq!(strip(&later), later);
    for (what, line) in [
        ("a longer line", format!("x {waiting}")),
        ("a trailing word", format!("{waiting} and more")),
        (
            "a pid that is not a number",
            waiting.replace("4242", "42x2"),
        ),
        ("no pid", waiting.replace("4242", "")),
        (
            "a bound that is not a number",
            waiting.replace("5 s", "five s"),
        ),
        ("a bound of four digits", waiting.replace("5 s", "1000 s")),
        (
            "another variable",
            waiting.replace("PRIKK_LOCK_WAIT_SECONDS", "PRIKK_OTHER"),
        ),
        (
            "an upper-case holder",
            waiting.replace("active lock", "Active Lock"),
        ),
        (
            "a path as the holder",
            waiting.replace("active lock", "lock /etc/x"),
        ),
        (
            "no liveness",
            waiting.replace("(it appears to be running)", "(it is dead)"),
        ),
    ] {
        let said = format!("{line}\n{refusal}");
        assert_eq!(strip(&said), said, "{what}");
    }
}

/// prikk 0.59.0's integrity error for a lost marker, as the published binary printed it (maintenance M69; ledger
/// PK-51): `reason` is `absent` or `empty`.
fn lost_marker(reason: &str) -> String {
    format!(
        "error: integrity error: the format marker is lost (.prikk/FORMAT is {reason}): `prikk format upgrade` verifies the repository and writes format 8 (prikk before 0.57.0 does not open format 8); or restore a sound copy of the sealed history: `prikk setup <new-dir>`, then, in <new-dir>, `prikk archive verify <backup>` and `prikk archive import <backup> --adopt` (or `prikk bundle import --input <bundle>` for one branch); the key that sealed the history must be adopted in <new-dir> (`archive verify` reports it). Only sealed history travels in a backup: a commit still waiting for a `prikk seal` is made again there\n"
    )
}

/// What prikk 0.59.0 says over a `.prikk` that holds only what a killed `init` leaves (measured on the published binary
/// with an empty `.prikk`).
const KILLED_INIT: &str = "error: precondition not met: the format marker .prikk/FORMAT is absent: an `init` did not finish here: `prikk init` finishes it\n";

#[test]
fn prikk_0_59_0s_lost_marker_and_killed_init_are_a_damaged_marker_that_names_no_number() {
    for said in [
        lost_marker("absent"),
        lost_marker("empty"),
        KILLED_INIT.to_owned(),
    ] {
        for running in [None, Some(V054), Some(V057), Some(V058), Some((0, 59, 0))] {
            assert_eq!(
                classify_format_error(Some(1), b"", &said, running),
                Some(FormatError::Marker { format: None }),
                "{running:?}: {said}"
            );
        }
        // Without the `error:` prefix and padded, as for the other sentences.
        let bare = said.trim_start_matches("error: ");
        assert_eq!(
            classify_format_error(Some(1), b"", &format!("  {bare}\n"), Some(V057)),
            Some(FormatError::Marker { format: None })
        );
    }
}

#[test]
fn the_lost_marker_sentences_are_matched_whole_and_under_the_same_conditions_as_the_others() {
    let refusal = br#"{"schema_version":"refusal-v1","refusal":"precondition-not-met","reason":null,"message":"x"}"#;
    for said in [lost_marker("absent"), KILLED_INIT.to_owned()] {
        assert!(classify_format_error(Some(1), b"", &said, Some(V057)).is_some());
        assert_eq!(
            classify_format_error(Some(1), refusal, &said, Some(V057)),
            None
        );
        for code in [Some(0), Some(2), Some(101), None] {
            assert_eq!(
                classify_format_error(code, b"", &said, Some(V057)),
                None,
                "{code:?}"
            );
        }
    }
    let lost = lost_marker("absent");
    let init_tail = KILLED_INIT.trim_start_matches("error: precondition not met: ");
    for (what, said) in [
        // A name a contributor chose never makes some other refusal a format error.
        (
            "a page title",
            format!(
                "error: page \"{}\" not found",
                lost.trim_start_matches("error: ").trim()
            ),
        ),
        ("another reason", lost.replace("is absent", "is unreadable")),
        (
            "another file",
            lost.replace(".prikk/FORMAT", ".prikk/OTHER"),
        ),
        (
            "another word for the error",
            lost.replace("integrity error", "i/o error"),
        ),
        (
            "another advice",
            lost.replace("`prikk format upgrade`", "`prikk format downgrade`"),
        ),
        ("a second line", format!("{lost}and more\n")),
        (
            "a carriage return",
            lost.replace("; or restore", "\r or restore"),
        ),
        (
            "no advice",
            "error: integrity error: the format marker is lost (.prikk/FORMAT is absent)\n"
                .to_owned(),
        ),
        (
            "a killed init that says more",
            KILLED_INIT.replace("finishes it", "finishes it, and more"),
        ),
        (
            "a killed init of another file",
            KILLED_INIT.replace(".prikk/FORMAT", ".prikk/OTHER"),
        ),
        (
            "a killed init that is another refusal",
            KILLED_INIT.replace(
                "an `init` did not finish here",
                "a `seal` did not finish here",
            ),
        ),
        (
            "a killed init after other words",
            format!("error: page precondition not met: {init_tail}"),
        ),
    ] {
        assert_eq!(
            classify_format_error(Some(1), b"", &said, Some(V057)),
            None,
            "{what}: {said}"
        );
    }
}

/// What the real prikk 0.54.0 and 0.55.0 printed (stderr, exit 1) for `status`, `log`, `verify` and `doctor` over a
/// repository whose `.prikk/FORMAT` was removed (measured for maintenance N-2).
const LOST_MARKER_0_54_AND_0_55: &str =
    "error: i/o error: required root-relative file is absent: FORMAT\n";

/// The same for the real prikk 0.57.0 and 0.58.0 (measured for N-2); 0.59.0 says [`lost_marker`] instead.
const LOST_MARKER_0_57_AND_0_58: &str =
    "error: i/o error: required root-relative file is absent: FORMAT\n";

#[test]
fn the_lost_marker_of_prikk_0_54_and_0_55_is_a_damaged_marker_that_names_no_number() {
    for running in [Some(V054), Some(V055), None] {
        assert_eq!(
            classify_format_error(Some(1), b"", LOST_MARKER_0_54_AND_0_55, running),
            Some(FormatError::Marker { format: None }),
            "{running:?}"
        );
    }
}

#[test]
fn the_lost_marker_of_prikk_0_57_and_0_58_is_a_damaged_marker_that_names_no_number() {
    for running in [Some(V057), Some(V058), None] {
        assert_eq!(
            classify_format_error(Some(1), b"", LOST_MARKER_0_57_AND_0_58, running),
            Some(FormatError::Marker { format: None }),
            "{running:?}"
        );
    }
    // Without the `error:` prefix and padded, as for the other sentences.
    assert_eq!(
        classify_format_error(
            Some(1),
            b"",
            "  i/o error: required root-relative file is absent: FORMAT\n",
            Some(V058)
        ),
        Some(FormatError::Marker { format: None })
    );
}

#[test]
fn the_lost_marker_of_prikk_before_0_59_is_matched_whole_and_under_the_same_conditions_as_the_others()
 {
    let refusal = br#"{"schema_version":"refusal-v1","refusal":"precondition-not-met","reason":null,"message":"x"}"#;
    let said = LOST_MARKER_0_57_AND_0_58;
    assert_eq!(
        classify_format_error(Some(1), refusal, said, Some(V057)),
        None
    );
    for code in [Some(0), Some(2), Some(101), None] {
        assert_eq!(
            classify_format_error(code, b"", said, Some(V057)),
            None,
            "{code:?}"
        );
    }
    for (what, said) in [
        // A name a contributor chose never makes some other refusal a format error.
        (
            "a page title",
            "error: page \"i/o error: required root-relative file is absent: FORMAT\" not found\n"
                .to_owned(),
        ),
        (
            "another file",
            said.replace("absent: FORMAT", "absent: OTHER"),
        ),
        (
            "a path under the marker's name",
            said.replace("absent: FORMAT", "absent: .prikk/FORMAT"),
        ),
        ("another reason", said.replace("is absent", "is unreadable")),
        (
            "another kind of file",
            said.replace("required root-relative file", "required file"),
        ),
        (
            "another word for the error",
            said.replace("i/o error", "integrity error"),
        ),
        (
            "more words after",
            said.replace("FORMAT", "FORMAT, and more"),
        ),
        ("a second line", format!("{said}and more\n")),
        ("a prefix line", format!("note\n{said}")),
        ("lower case", said.to_lowercase()),
    ] {
        assert_eq!(
            classify_format_error(Some(1), b"", &said, Some(V057)),
            None,
            "{what}: {said}"
        );
    }
}

/// What prikk 0.60.0 prints on **stdout** for a refusing command with a JSON form (`status`, `log`, `verify`, ...):
/// the `refusal-v1` document, with `message` the prose of stderr without its `error: ` prefix. Built the way prikk
/// writes it (one line, the keys in this order), the message escaped by JSON as prikk escapes it.
fn refusal_document_0_60(id: &str, message: &str) -> String {
    let message = serde_json::Value::String(message.to_owned()).to_string();
    format!(
        r#"{{"schema_version": "refusal-v1", "command": "status", "refusal": "{id}", "reason": null, "message": {message}, "details": null}}"#
    )
}

/// One refusal of a damaged or unknown format marker: what it is called, the stderr sentence, the id of the document
/// beside it on 0.60.0, and what the sentence is.
type MarkerCase = (&'static str, String, &'static str, Option<FormatError>);

/// The refusals of a damaged or unknown format marker as the published prikk 0.60.0 gave them over `status --format
/// json`, `log` and `verify` alike (measured 2026-12-01 on the release binary `632adade…`): the stderr sentence, the
/// id of the document beside it, and what the sentence is. `8` without its newline says `unsupported format version: 8`
/// on 0.59.0 and 0.60.0 alike, and both read format 8.
fn markers_0_60() -> Vec<MarkerCase> {
    let integrity = |holds: &str| {
        format!(
            "error: integrity error: the repository format marker .prikk/FORMAT holds \"{holds}\", which is not a format number this version reads (it reads formats 6, 7 and 8)\n"
        )
    };
    let no_number = Some(FormatError::Marker { format: None });
    vec![
        (
            "8 without its newline",
            "error: unsupported format version: 8\n".to_owned(),
            "refused",
            Some(FormatError::Marker { format: Some(8) }),
        ),
        (
            "99",
            "error: unsupported format version: 99\n".to_owned(),
            "refused",
            Some(FormatError::Marker { format: Some(99) }),
        ),
        (
            "8 with a carriage return",
            integrity(r"8\r"),
            "damaged-repository",
            no_number,
        ),
        (
            "8 with a leading space",
            integrity(" 8"),
            "damaged-repository",
            no_number,
        ),
        ("a word", integrity("x"), "damaged-repository", no_number),
        (
            "an empty file",
            lost_marker("empty"),
            "damaged-repository",
            no_number,
        ),
        (
            "an absent file",
            lost_marker("absent"),
            "damaged-repository",
            no_number,
        ),
        (
            "what a killed init leaves",
            KILLED_INIT.to_owned(),
            "refused",
            no_number,
        ),
    ]
}

/// The prose of a stderr, as the document carries it.
fn message_of(stderr: &str) -> &str {
    let stderr = stderr.trim();
    stderr.strip_prefix("error:").map_or(stderr, str::trim)
}

#[test]
fn prikk_0_60_0s_refusal_document_beside_the_sentence_leaves_every_marker_classification_as_it_was()
{
    for (what, stderr, id, expected) in markers_0_60() {
        let document = refusal_document_0_60(id, message_of(&stderr));
        // The same classification with the document (0.60.0) and without it (0.54.0 - 0.59.0), on every prikk.
        for running in [
            None,
            Some(V057),
            Some(V058),
            Some((0, 59, 0)),
            Some((0, 60, 0)),
        ] {
            let with = classify_format_error(Some(1), document.as_bytes(), &stderr, running);
            let without = classify_format_error(Some(1), b"", &stderr, running);
            assert_eq!(with, without, "{what} on {running:?}");
            assert_eq!(with, expected, "{what} on {running:?}");
        }
    }
    // The one number a prikk can be known to refuse is still the mismatch, with the document beside it.
    let document = refusal_document_0_60("refused", "unsupported format version: 8");
    assert_eq!(
        classify_format_error(Some(1), document.as_bytes(), SAYS_8, Some(V055)),
        Some(FormatError::Mismatch { format: 8 })
    );
}

#[test]
fn a_refusal_document_that_says_something_else_decides_nothing_and_one_that_is_not_a_report_changes_nothing()
 {
    let stderr = SAYS_8;
    let ordinary = refusal_document_0_60("point-not-found", "no such point: heads/x");
    let agreeing = refusal_document_0_60("refused", message_of(stderr));
    // A document whose message is another sentence: a refusal about the thing asked, never a format error, whatever
    // stderr holds beside it.
    let upper = refusal_document_0_60("refused", &message_of(stderr).to_uppercase());
    let longer = refusal_document_0_60("refused", &format!("{} and more", message_of(stderr)));
    // Whatever its id: a document whose message is not the sentence is never a marker error.
    let other_id = refusal_document_0_60("a-new-id", "no such point: heads/x");
    for (what, document) in [
        ("another refusal", &ordinary),
        ("another refusal under a new id", &other_id),
        ("another case", &upper),
        ("more words", &longer),
    ] {
        assert_eq!(
            classify_format_error(Some(1), document.as_bytes(), stderr, Some(V057)),
            None,
            "{what}"
        );
    }
    // T-3: the document's id is not looked at. A document whose message is the sentence word for word classifies as
    // the sentence does under an id prikk has not used before (a later prikk renames `refused`), under one another
    // refusal uses, and under none.
    for id in ["a-new-id", "point-not-found", "", "damaged-repository"] {
        let document = refusal_document_0_60(id, message_of(stderr));
        for running in [None, Some(V055), Some(V057)] {
            assert_eq!(
                classify_format_error(Some(1), document.as_bytes(), stderr, running),
                classify_format_error(Some(1), b"", stderr, running),
                "id {id:?} on {running:?}"
            );
        }
        assert_eq!(
            classify_format_error(Some(1), document.as_bytes(), stderr, Some(V057)),
            Some(FormatError::Marker { format: Some(8) }),
            "id {id:?}"
        );
    }
    // A document that agrees is read; one with no message (or an empty one) leaves stderr's sentence as the whole of it;
    // a text that is no JSON, a document of another schema, a message that is no string and an unknown schema
    // version are not refusal reports and decide nothing (the sentence stands, as before 0.60.0).
    let marker = Some(FormatError::Marker { format: Some(8) });
    for (what, stdout) in [
        ("agreeing", agreeing.clone().into_bytes()),
        (
            "no message",
            br#"{"schema_version": "refusal-v1", "refusal": "refused"}"#.to_vec(),
        ),
        (
            "an empty message",
            br#"{"schema_version": "refusal-v1", "refusal": "refused", "message": ""}"#.to_vec(),
        ),
        (
            "truncated",
            b"{\"schema_version\": \"refusal-v1\", \"refusal\": ".to_vec(),
        ),
        ("not json", b"unsupported".to_vec()),
        (
            "another schema",
            br#"{"schema_version": "verify-report-v1", "message": "x"}"#.to_vec(),
        ),
        (
            "an unknown refusal schema",
            br#"{"schema_version": "refusal-v2", "message": "x"}"#.to_vec(),
        ),
        (
            "a message that is no string",
            br#"{"schema_version": "refusal-v1", "message": 7}"#.to_vec(),
        ),
    ] {
        assert_eq!(
            classify_format_error(Some(1), &stdout, stderr, Some(V057)),
            marker,
            "{what}"
        );
    }
    // Nothing about the exit code moves with the document.
    for code in [Some(0), Some(2), None] {
        assert_eq!(
            classify_format_error(code, agreeing.as_bytes(), stderr, Some(V057)),
            None
        );
    }
}

/// What prikk 0.61.0 and 0.62.0 print after the advice's first clause for a marker they cannot use, as the published
/// binaries printed it (W-1; byte for byte the same on both): the restore from a backup, and the newline.
const RESTORE_0_61: &str = "; or restore a sound copy of the sealed history: `prikk setup <new-dir>`, then, in <new-dir>, `prikk archive verify <backup>` and `prikk archive import <backup> --adopt` (or `prikk bundle import --input <bundle>` for one branch); the key that sealed the history must be adopted in <new-dir> (`archive verify` reports it). Only sealed history travels in a backup: a commit still waiting for a `prikk seal` is made again there\n";

/// prikk 0.61.0 and 0.62.0's integrity error for a marker that is not one of 6, 7, 8 or 9 followed by a newline:
/// `holds` is the marker's content (its first 64 bytes, then `...`) in the byte escapes, as prikk prints it.
fn not_well_formed_0_61(holds: &str) -> String {
    format!(
        "error: integrity error: the repository format marker .prikk/FORMAT holds \"{holds}\", which is not a well-formed format marker (one of 6, 7, 8 or 9 followed by a newline): `prikk format upgrade` verifies the repository and writes format 9 (the number it held is not known, and prikk before 0.61.0 does not open format 9){RESTORE_0_61}"
    )
}

/// The same prikks' integrity error for a lost marker (`absent`, or `empty`: a file with nothing in it).
fn lost_marker_0_61(reason: &str) -> String {
    format!(
        "error: integrity error: the format marker is lost (.prikk/FORMAT is {reason}): `prikk format upgrade` verifies the repository and writes format 9 (prikk before 0.61.0 does not open format 9){RESTORE_0_61}"
    )
}

/// The `status --format json` document of 0.61.0 and 0.62.0 for an empty marker, verbatim (stdout, one line).
const EMPTY_MARKER_DOCUMENT_0_61: &str = "{\"schema_version\": \"refusal-v1\", \"command\": \"status\", \"refusal\": \"damaged-repository\", \"reason\": null, \"message\": \"integrity error: the format marker is lost (.prikk/FORMAT is empty): `prikk format upgrade` verifies the repository and writes format 9 (prikk before 0.61.0 does not open format 9); or restore a sound copy of the sealed history: `prikk setup <new-dir>`, then, in <new-dir>, `prikk archive verify <backup>` and `prikk archive import <backup> --adopt` (or `prikk bundle import --input <bundle>` for one branch); the key that sealed the history must be adopted in <new-dir> (`archive verify` reports it). Only sealed history travels in a backup: a commit still waiting for a `prikk seal` is made again there\", \"details\": null}\n";

#[test]
fn the_helpers_write_the_sentences_prikk_0_61_0_and_0_62_0_printed_word_for_word() {
    // Measured 2026-12-03 on the published 0.61.0 and 0.62.0 over a repository whose `.prikk/FORMAT` held `x\n`, and
    // over an empty one (`status`, `log`, `verify` and `doctor` all say it; stderr, exit 1, nothing on stdout).
    assert_eq!(
        not_well_formed_0_61(r"x\n"),
        "error: integrity error: the repository format marker .prikk/FORMAT holds \"x\\n\", which is not a well-formed format marker (one of 6, 7, 8 or 9 followed by a newline): `prikk format upgrade` verifies the repository and writes format 9 (the number it held is not known, and prikk before 0.61.0 does not open format 9); or restore a sound copy of the sealed history: `prikk setup <new-dir>`, then, in <new-dir>, `prikk archive verify <backup>` and `prikk archive import <backup> --adopt` (or `prikk bundle import --input <bundle>` for one branch); the key that sealed the history must be adopted in <new-dir> (`archive verify` reports it). Only sealed history travels in a backup: a commit still waiting for a `prikk seal` is made again there\n"
    );
    assert_eq!(
        lost_marker_0_61("empty"),
        "error: integrity error: the format marker is lost (.prikk/FORMAT is empty): `prikk format upgrade` verifies the repository and writes format 9 (prikk before 0.61.0 does not open format 9); or restore a sound copy of the sealed history: `prikk setup <new-dir>`, then, in <new-dir>, `prikk archive verify <backup>` and `prikk archive import <backup> --adopt` (or `prikk bundle import --input <bundle>` for one branch); the key that sealed the history must be adopted in <new-dir> (`archive verify` reports it). Only sealed history travels in a backup: a commit still waiting for a `prikk seal` is made again there\n"
    );
}

#[test]
fn prikk_0_61_0_and_0_62_0s_marker_sentences_are_a_damaged_marker_that_names_no_number() {
    let long = format!("{}...", "a".repeat(64));
    // Every marker the two binaries were run over (measured): what the file held, as the sentence quotes it.
    let holds = [
        ("a word and a newline", r"x\n".to_owned()),
        ("a word without a newline", "x".to_owned()),
        ("8 without its newline", "8".to_owned()),
        ("9 without its newline", "9".to_owned()),
        ("8 and a carriage return", r"8\r\n".to_owned()),
        ("8 after a space", r" 8\n".to_owned()),
        ("a number of ten digits", r"9999999999\n".to_owned()),
        ("a quote", r#"a\"b\n"#.to_owned()),
        ("an apostrophe", r"it's\n".to_owned()),
        ("bytes that are no text", r"\xff\xfe\n".to_owned()),
        ("a letter with an accent", r"\xc3\xa9\n".to_owned()),
        ("a tab and a NUL", r"a\tb\x00c\n".to_owned()),
        ("two lines", r"x\ny\n".to_owned()),
        ("a backslash", r"\\\n".to_owned()),
        ("more than 64 bytes", long),
    ];
    let mut sentences: Vec<(String, String)> = holds
        .iter()
        .map(|(what, holds)| ((*what).to_owned(), not_well_formed_0_61(holds)))
        .collect();
    for reason in ["absent", "empty"] {
        sentences.push((format!("a lost marker, {reason}"), lost_marker_0_61(reason)));
    }
    // A killed `init` is the sentence 0.59.0 gave, unchanged on 0.61.0 and 0.62.0 (measured over an emptied `.prikk`).
    sentences.push(("a killed init".to_owned(), KILLED_INIT.to_owned()));
    for (what, said) in &sentences {
        for running in [
            None,
            Some(V054),
            Some(V057),
            Some(V060),
            Some(V061),
            Some(V062),
        ] {
            assert_eq!(
                classify_format_error(Some(1), b"", said, running),
                Some(FormatError::Marker { format: None }),
                "{what} on {running:?}: {said}"
            );
            // The `refusal-v1` document beside it (`damaged-repository` for the integrity errors, `refused` for the
            // killed init); its id decides nothing.
            for id in ["damaged-repository", "refused", "a-new-id"] {
                let document = refusal_document_0_60(id, message_of(said));
                assert_eq!(
                    classify_format_error(Some(1), document.as_bytes(), said, running),
                    Some(FormatError::Marker { format: None }),
                    "{what} on {running:?} with {id}"
                );
            }
        }
        // Without the `error:` prefix and padded, as for the other sentences.
        let bare = said.trim_start_matches("error: ");
        assert_eq!(
            classify_format_error(Some(1), b"", &format!("  {bare}\n"), Some(V061)),
            Some(FormatError::Marker { format: None }),
            "{what} bare"
        );
    }
    // The document 0.61.0 and 0.62.0 print, verbatim, beside the lost marker's sentence.
    for running in [Some(V061), Some(V062), None] {
        assert_eq!(
            classify_format_error(
                Some(1),
                EMPTY_MARKER_DOCUMENT_0_61.as_bytes(),
                &lost_marker_0_61("empty"),
                running
            ),
            Some(FormatError::Marker { format: None }),
            "{running:?}"
        );
    }
    // Under the same conditions as every other sentence: exit 1, and a document that agrees.
    let said = not_well_formed_0_61(r"x\n");
    let other = refusal_document_0_60("damaged-repository", "no such point: heads/x");
    assert_eq!(
        classify_format_error(Some(1), other.as_bytes(), &said, Some(V061)),
        None
    );
    for code in [Some(0), Some(2), Some(101), None] {
        assert_eq!(
            classify_format_error(code, b"", &said, Some(V061)),
            None,
            "{code:?}"
        );
        assert_eq!(
            classify_format_error(code, b"", &lost_marker_0_61("absent"), Some(V061)),
            None,
            "{code:?}"
        );
    }
}

#[test]
fn only_the_numbers_of_prikk_0_61_0s_advice_move_with_the_release_not_its_words() {
    // 0.61.0's form is read with whatever numbers stand in it. (prikk 0.63.0, which reads format 10, changed the words
    // too: its form is its own, below.)
    let well_formed = not_well_formed_0_61(r"x\n")
        .replace("6, 7, 8 or 9", "6, 7, 8, 9 or 10")
        .replace("format 9", "format 10")
        .replace("0.61.0", "0.63.0");
    let lost = lost_marker_0_61("absent")
        .replace("format 9", "format 10")
        .replace("0.61.0", "0.63.0");
    for said in [well_formed, lost] {
        assert_eq!(
            classify_format_error(Some(1), b"", &said, Some((0, 63, 0))),
            Some(FormatError::Marker { format: None }),
            "{said}"
        );
    }
}

#[test]
fn a_sentence_that_only_looks_like_one_of_prikk_0_61_0s_is_not_a_marker_error() {
    let well = not_well_formed_0_61(r"x\n");
    let lost = lost_marker_0_61("absent");
    let page = |said: &str| {
        format!(
            "error: page \"{}\" not found\n",
            said.trim().trim_start_matches("error: ")
        )
    };
    let cut = |said: &str, at: &str| said.split(at).next().unwrap_or_default().to_owned();
    let near: Vec<(&str, String)> = vec![
        // A name a contributor chose never makes some other refusal a format error.
        ("a page title (well-formed)", page(&well)),
        ("a page title (lost)", page(&lost)),
        // The words.
        (
            "well-formed without the hyphen",
            well.replace("well-formed", "well formed"),
        ),
        (
            "another file",
            well.replace(".prikk/FORMAT", ".prikk/OTHER"),
        ),
        (
            "another file (lost)",
            lost.replace(".prikk/FORMAT", ".prikk/OTHER"),
        ),
        (
            "another word for the error",
            well.replace("integrity error", "i/o error"),
        ),
        (
            "another word for the error (lost)",
            lost.replace("integrity error", "i/o error"),
        ),
        (
            "another reason (lost)",
            lost.replace("is absent", "is unreadable"),
        ),
        (
            "another command",
            well.replace("`prikk format upgrade`", "`prikk format downgrade`"),
        ),
        (
            "another command (lost)",
            lost.replace("`prikk format upgrade`", "`prikk format downgrade`"),
        ),
        (
            "no newline in the list",
            well.replace(" followed by a newline", ""),
        ),
        (
            "the clause of the held number missing",
            well.replace("the number it held is not known, and ", ""),
        ),
        (
            "the clause of the held number in a lost marker",
            lost.replace(
                "(prikk before",
                "(the number it held is not known, and prikk before",
            ),
        ),
        (
            "another word than before",
            well.replace("prikk before", "prikk after"),
        ),
        // The numbers.
        (
            "a list that is not numbers",
            well.replace("6, 7, 8 or 9", "six, 7, 8 or 9"),
        ),
        (
            "a list with a leading zero",
            well.replace("6, 7, 8 or 9", "06, 7, 8 or 9"),
        ),
        (
            "a list with an empty item",
            well.replace("6, 7, 8 or 9", "6, , 8 or 9"),
        ),
        (
            "an empty list",
            well.replace("(one of 6, 7, 8 or 9 followed", "(one of  followed"),
        ),
        (
            "different formats in the advice",
            well.replace("writes format 9", "writes format 8"),
        ),
        (
            "different formats in the advice (lost)",
            lost.replace("does not open format 9", "does not open format 8"),
        ),
        (
            "a format that is no number",
            lost.replace("writes format 9", "writes format nine")
                .replace("open format 9", "open format nine"),
        ),
        (
            "a version of two parts",
            well.replace("before 0.61.0", "before 0.61"),
        ),
        (
            "a version of four parts",
            well.replace("before 0.61.0", "before 0.61.0.1"),
        ),
        (
            "a version that is no number",
            lost.replace("before 0.61.0", "before 0.x.0"),
        ),
        // The quoted text.
        ("a bare quote in the text", not_well_formed_0_61(r#"x"y"#)),
        ("an unclosed text", well.replacen("\", which", ", which", 1)),
        (
            "an escape prikk does not write",
            not_well_formed_0_61(r"\q"),
        ),
        (
            "an escape of Rust's unicode form",
            not_well_formed_0_61(r"\u{0}"),
        ),
        ("a short hex escape", not_well_formed_0_61(r"\x4")),
        ("an upper-case hex escape", not_well_formed_0_61(r"\xFF")),
        ("a hex escape that is no hex", not_well_formed_0_61(r"\x4g")),
        (
            "a text that ends in a backslash",
            not_well_formed_0_61(r"x\"),
        ),
        (
            "a letter outside ASCII, unescaped",
            not_well_formed_0_61("é"),
        ),
        ("a tab, unescaped", not_well_formed_0_61("a\tb")),
        ("a newline, unescaped", not_well_formed_0_61("a\nb")),
        // What follows, and what comes before.
        ("a second line", format!("{well}and more\n")),
        ("a second line (lost)", format!("{lost}and more\n")),
        ("a line before", format!("note\n{well}")),
        (
            "a carriage return in the advice",
            well.replace("; or restore", "\r; or restore"),
        ),
        ("words before", format!("x {well}")),
        // Cut short.
        ("the list cut short", cut(&well, " followed by a newline")),
        ("the advice cut short", cut(&lost, " (prikk before")),
    ];
    for (what, said) in near {
        for running in [None, Some(V057), Some(V061)] {
            assert_eq!(
                classify_format_error(Some(1), b"", &said, running),
                None,
                "{what} on {running:?}: {said}"
            );
        }
    }
}

#[test]
fn a_format_10_repository_under_a_prikk_before_0_63_0_is_the_operators_mismatch_and_the_sentence_names_0_63_0()
 {
    // M0-7. Measured on 0.62.0 over a repository 0.63.0 made: exactly this.
    let says_10 = "error: unsupported format version: 10\n";
    for old in [V054, V057, V060, V061, V062] {
        assert_eq!(
            classify_format_error(Some(1), b"", says_10, Some(old)),
            Some(FormatError::Mismatch { format: 10 }),
            "{old:?}"
        );
        let document = refusal_document_0_60("refused", message_of(says_10));
        assert_eq!(
            classify_format_error(Some(1), document.as_bytes(), says_10, Some(old)),
            Some(FormatError::Mismatch { format: 10 }),
            "{old:?} with the document"
        );
    }
    // From 0.63.0 on prikk reads format 10: the same sentence is a marker this build cannot judge.
    for running in [Some(V063), Some((0, 64, 0)), None] {
        assert_eq!(
            classify_format_error(Some(1), b"", says_10, running),
            Some(FormatError::Marker { format: Some(10) }),
            "{running:?}"
        );
    }
    let said = unsupported_format_sentence(10);
    assert!(
        said.contains("format 10") && said.contains("0.63.0") && !said.contains("0.61.0"),
        "{said}"
    );
}

/// What prikk 0.63.0 says after `format ` in the advice, as the published binary printed it (M0-7).
const ANCHOR_0_63: &str =
    "9, or 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there";

/// prikk 0.63.0's integrity error for a marker that is not one of the formats it reads.
fn not_well_formed_0_63(holds: &str) -> String {
    format!(
        "error: integrity error: the repository format marker .prikk/FORMAT holds \"{holds}\", which is not a well-formed format marker (one of 6, 7, 8, 9 or 10 followed by a newline): `prikk format upgrade` verifies the repository and writes format {ANCHOR_0_63} (the number it held is not known){RESTORE_0_61}"
    )
}

/// prikk 0.63.0's integrity error for a lost marker (`absent`, or `empty`).
fn lost_marker_0_63(reason: &str) -> String {
    format!(
        "error: integrity error: the format marker is lost (.prikk/FORMAT is {reason}): `prikk format upgrade` verifies the repository and writes format {ANCHOR_0_63}{RESTORE_0_61}"
    )
}

#[test]
fn the_helpers_write_the_sentences_prikk_0_63_0_printed_word_for_word() {
    // Measured 2026-12-04 on the published 0.63.0, over a format 10 and a format 9 repository alike (stderr, exit 1).
    assert_eq!(
        not_well_formed_0_63(r"x\n"),
        "error: integrity error: the repository format marker .prikk/FORMAT holds \"x\\n\", which is not a well-formed format marker (one of 6, 7, 8, 9 or 10 followed by a newline): `prikk format upgrade` verifies the repository and writes format 9, or 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there (the number it held is not known); or restore a sound copy of the sealed history: `prikk setup <new-dir>`, then, in <new-dir>, `prikk archive verify <backup>` and `prikk archive import <backup> --adopt` (or `prikk bundle import --input <bundle>` for one branch); the key that sealed the history must be adopted in <new-dir> (`archive verify` reports it). Only sealed history travels in a backup: a commit still waiting for a `prikk seal` is made again there\n"
    );
    assert_eq!(
        lost_marker_0_63("empty"),
        "error: integrity error: the format marker is lost (.prikk/FORMAT is empty): `prikk format upgrade` verifies the repository and writes format 9, or 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there; or restore a sound copy of the sealed history: `prikk setup <new-dir>`, then, in <new-dir>, `prikk archive verify <backup>` and `prikk archive import <backup> --adopt` (or `prikk bundle import --input <bundle>` for one branch); the key that sealed the history must be adopted in <new-dir> (`archive verify` reports it). Only sealed history travels in a backup: a commit still waiting for a `prikk seal` is made again there\n"
    );
}

#[test]
fn prikk_0_63_0s_marker_sentences_are_a_damaged_marker_that_names_no_number() {
    let mut sentences: Vec<String> = [r"x\n", "x", "10", r"8\r\n"]
        .iter()
        .map(|holds| not_well_formed_0_63(holds))
        .collect();
    sentences.extend(["absent", "empty"].map(lost_marker_0_63));
    for said in &sentences {
        for running in [None, Some(V054), Some(V062), Some(V063)] {
            assert_eq!(
                classify_format_error(Some(1), b"", said, running),
                Some(FormatError::Marker { format: None }),
                "{running:?}: {said}"
            );
            let document = refusal_document_0_60("damaged-repository", message_of(said));
            assert_eq!(
                classify_format_error(Some(1), document.as_bytes(), said, running),
                Some(FormatError::Marker { format: None }),
                "{running:?} with the document: {said}"
            );
        }
    }
}

#[test]
fn a_mix_of_the_two_advices_or_a_changed_one_is_not_a_marker_error() {
    let (well, lost) = (not_well_formed_0_63(r"x\n"), lost_marker_0_63("absent"));
    let (older_well, older_lost) = (not_well_formed_0_61(r"x\n"), lost_marker_0_61("absent"));
    let older_clause = "(prikk before 0.61.0 does not open format 9)";
    let held = " (the number it held is not known)";
    let near: Vec<(&str, String)> = vec![
        // The two forms together.
        (
            "0.63.0's, then 0.61.0's clause",
            lost.replace("is there;", &format!("is there {older_clause};")),
        ),
        (
            "0.61.0's, then 0.63.0's clause",
            older_lost.replace(
                &format!("{older_clause};"),
                &format!("{older_clause}, or 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there;"),
            ),
        ),
        (
            "0.63.0's with 0.61.0's held clause",
            well.replace(
                held,
                " (the number it held is not known, and prikk before 0.61.0 does not open format 9)",
            ),
        ),
        // The held number: said of a marker that is not well formed, and of no other.
        ("a damaged marker without it", well.replace(held, "")),
        (
            "a lost marker with it",
            lost.replace("is there;", &format!("is there{held};")),
        ),
        // The words and the numbers.
        ("another anchor", lost.replace("trust.container", "other.container")),
        ("another word for the anchor", lost.replace("chain's anchor", "chain's root")),
        ("the first number no number", lost.replace("format 9, or 10", "format nine, or 10")),
        ("the second number no number", lost.replace("format 9, or 10", "format 9, or ten")),
        ("no restore", lost.replace("; or restore", "; or rebuild")),
        ("no restore (0.61.0)", older_well.replace("; or restore", "; or rebuild")),
        ("more before the restore", lost.replace("is there;", "is there, they say;")),
        ("the advice cut short", lost.split(" where ").next().unwrap_or_default().to_owned()),
        ("a second line", format!("{well}and more\n")),
    ];
    for (what, said) in near {
        for running in [None, Some(V062), Some(V063)] {
            assert_eq!(
                classify_format_error(Some(1), b"", &said, running),
                None,
                "{what} on {running:?}: {said}"
            );
        }
    }
}

/// prikk 0.66.0's judgement note, as the published binary printed it before a write (maintenance P66-0).
const NOTE: &str = "note: judging the whole history this write builds on (the trusted keys changed since the last judgement); this takes about 2 seconds for each 10,000 blocks";

/// prikk 0.68.0's note (PK-62): the second half reworded, the four reasons the same (maintenance P68-1).
const NOTE_0_68: &str = "note: judging the whole history this write builds on (the trusted keys changed since the last judgement); the time grows with the number of blocks and with the number of key retirements";

#[test]
fn prikk_0_68_0s_judgement_note_is_taken_out_with_each_reason_and_no_other_wording_is() {
    use crate::without_leading_notices as strip;
    let refusal = "error: precondition not met: x";
    for why in crate::storage::JUDGEMENT_REASONS {
        let note = NOTE_0_68.replace("the trusted keys changed since the last judgement", why);
        assert_eq!(strip(&format!("{note}\n{refusal}")), refusal, "{why}");
        assert_eq!(strip(&format!("{note}\r\n{refusal}")), refusal, "{why}");
    }
    // Either wording, in either order, and both halves are listed with their versions.
    assert_eq!(strip(&format!("{NOTE}\n{NOTE_0_68}\n{refusal}")), refusal);
    assert_eq!(strip(&format!("{NOTE_0_68}\n{NOTE}\n{refusal}")), refusal);
    assert_eq!(strip(NOTE_0_68), "");
    assert_eq!(crate::storage::JUDGEMENT_ENDINGS.len(), 2);
    // An unknown reason with the 0.68.0 half, a line with neither half, a half run into the other, a prefix of the half: all stay.
    for (what, line) in [
        (
            "an unknown reason",
            NOTE_0_68.replace(
                "the trusted keys changed since the last judgement",
                "a page said so",
            ),
        ),
        (
            "no reason",
            NOTE_0_68.replace("the trusted keys changed since the last judgement", ""),
        ),
        (
            "neither half",
            NOTE_0_68.replace(
                "the time grows with the number of blocks and with the number of key retirements",
                "this takes a while",
            ),
        ),
        (
            "a prefix of the half",
            NOTE_0_68.replace(" and with the number of key retirements", ""),
        ),
        ("a trailing word", format!("{NOTE_0_68} and more")),
        ("a longer line", format!("x {NOTE_0_68}")),
        (
            "both halves",
            format!("{NOTE_0_68}; this takes about 2 seconds for each 10,000 blocks"),
        ),
    ] {
        let said = format!("{line}\n{refusal}");
        assert_eq!(strip(&said), said, "{what}");
    }
}

#[test]
fn prikk_0_66_0s_judgement_note_is_taken_out_only_where_it_leads_and_only_in_its_measured_shape() {
    use crate::without_leading_notices as strip;
    let refusal = "error: precondition not met: x";
    let waiting = "waiting for the active lock held by pid 4242 (it appears to be running); giving up after 5 s (PRIKK_LOCK_WAIT_SECONDS sets this)";
    // Each of prikk's four reasons; one note, several, and the note beside the waiting line in either order.
    for why in crate::storage::JUDGEMENT_REASONS {
        let note = NOTE.replace("the trusted keys changed since the last judgement", why);
        assert_eq!(strip(&format!("{note}\n{refusal}")), refusal, "{why}");
        assert_eq!(strip(&format!("{note}\r\n{refusal}")), refusal, "{why}");
    }
    assert_eq!(strip(&format!("{NOTE}\n{NOTE}\n{refusal}")), refusal);
    assert_eq!(strip(&format!("{waiting}\n{NOTE}\n{refusal}")), refusal);
    assert_eq!(strip(&format!("{NOTE}\n{waiting}\n{refusal}")), refusal);
    // Before a success there is nothing behind it.
    assert_eq!(strip(NOTE), "");
    // Only where it leads: the same words after the refusal stay.
    let later = format!("{refusal}\n{NOTE}");
    assert_eq!(strip(&later), later);
    // Only the measured shape.
    for (what, line) in [
        ("a longer line", format!("x {NOTE}")),
        ("a trailing word", format!("{NOTE} and more")),
        (
            "a reason prikk does not give",
            NOTE.replace(
                "the trusted keys changed since the last judgement",
                "a page said so",
            ),
        ),
        (
            "no reason",
            NOTE.replace("the trusted keys changed since the last judgement", ""),
        ),
        ("another cost", NOTE.replace("2 seconds", "3 seconds")),
        ("an upper-case word", NOTE.replace("note:", "Note:")),
        ("an error line", NOTE.replace("note:", "error:")),
    ] {
        let said = format!("{line}\n{refusal}");
        assert_eq!(strip(&said), said, "{what}");
    }
}

// ---- prikk 0.69.0 (P69; ledger PK-63): format 11, and the format refusals reworded ----

const V068: Version = (0, 68, 0);
const V069: Version = (0, 69, 0);

/// prikk 0.69.0's `unsupported format version: N`, with its advice naming the number a second time (measured 2026-12-21 on the
/// published binary over a marker of `99`: stderr, and the `message` of the `refused` document on stdout).
fn newer_prikk_0_69(first: &str, second: &str) -> String {
    format!(
        "error: unsupported format version: {first}; this repository may have been written by a newer prikk (format version {second}): upgrade prikk before restoring or changing anything\n"
    )
}

/// What prikk 0.69.0 says after `format ` in the advice (P69-1), word for word.
const ADVICE_0_69: &str = "9, format 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there, or format 11 where the chain holds a record that moves a retired key's point earlier";

/// prikk 0.69.0's integrity error for a marker that is not one of the formats it reads.
fn not_well_formed_0_69(holds: &str) -> String {
    format!(
        "error: integrity error: the repository format marker .prikk/FORMAT holds \"{holds}\", which is not a well-formed format marker (one of 6, 7, 8, 9, 10 or 11 followed by a newline): `prikk format upgrade` verifies the repository and writes format {ADVICE_0_69} (the number it held is not known){RESTORE_0_61}"
    )
}

/// prikk 0.69.0's integrity error for a lost marker (`absent`, or `empty`).
fn lost_marker_0_69(reason: &str) -> String {
    format!(
        "error: integrity error: the format marker is lost (.prikk/FORMAT is {reason}): `prikk format upgrade` verifies the repository and writes format {ADVICE_0_69}{RESTORE_0_61}"
    )
}

#[test]
fn the_helpers_write_the_sentences_prikk_0_69_0_printed_word_for_word() {
    // Measured on the published 0.69.0 (stderr, exit 1); the restore tail is the one 0.61.0 to 0.68.0 print.
    assert_eq!(
        newer_prikk_0_69("99", "99"),
        "error: unsupported format version: 99; this repository may have been written by a newer prikk (format version 99): upgrade prikk before restoring or changing anything\n"
    );
    assert_eq!(
        lost_marker_0_69("empty"),
        "error: integrity error: the format marker is lost (.prikk/FORMAT is empty): `prikk format upgrade` verifies the repository and writes format 9, format 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there, or format 11 where the chain holds a record that moves a retired key's point earlier; or restore a sound copy of the sealed history: `prikk setup <new-dir>`, then, in <new-dir>, `prikk archive verify <backup>` and `prikk archive import <backup> --adopt` (or `prikk bundle import --input <bundle>` for one branch); the key that sealed the history must be adopted in <new-dir> (`archive verify` reports it). Only sealed history travels in a backup: a commit still waiting for a `prikk seal` is made again there\n"
    );
    assert!(
        not_well_formed_0_69(r"x\n").contains("(one of 6, 7, 8, 9, 10 or 11 followed by a newline)")
            && not_well_formed_0_69(r"x\n").contains(", or format 11 where the chain holds a record that moves a retired key's point earlier (the number it held is not known); or restore ")
    );
}

#[test]
fn prikk_0_69_0s_unknown_format_is_a_marker_this_build_cannot_judge_whatever_the_prikk_and_the_document()
 {
    let said = newer_prikk_0_69("99", "99");
    for running in [None, Some(V054), Some(V068), Some(V069)] {
        assert_eq!(
            classify_format_error(Some(1), b"", &said, running),
            Some(FormatError::Marker { format: Some(99) }),
            "{running:?}"
        );
        // The document beside it, as 0.69.0 prints it: `refused`, and its `message` is the sentence.
        let document = refusal_document_0_60("refused", message_of(&said));
        assert_eq!(
            classify_format_error(Some(1), document.as_bytes(), &said, running),
            Some(FormatError::Marker { format: Some(99) }),
            "{running:?} with the document"
        );
    }
    // Where the sentence is a format a prikk is known not to read, it is still the operator's mismatch, in either wording; 0.68.0
    // and earlier print the number alone, and a prikk that reads the format is looking at a marker it cannot judge.
    let says_11 = "error: unsupported format version: 11\n";
    for old in [V054, V063, V068] {
        assert_eq!(
            classify_format_error(Some(1), b"", says_11, Some(old)),
            Some(FormatError::Mismatch { format: 11 }),
            "{old:?}"
        );
    }
    let newer_11 = newer_prikk_0_69("11", "11");
    for old in [V054, V063, V068] {
        assert_eq!(
            classify_format_error(Some(1), b"", &newer_11, Some(old)),
            Some(FormatError::Mismatch { format: 11 }),
            "{old:?}"
        );
    }
    for running in [Some(V069), None] {
        assert_eq!(
            classify_format_error(Some(1), b"", says_11, running),
            Some(FormatError::Marker { format: Some(11) }),
            "{running:?}"
        );
        assert_eq!(
            classify_format_error(Some(1), b"", &newer_11, running),
            Some(FormatError::Marker { format: Some(11) }),
            "{running:?}"
        );
    }
    let said = unsupported_format_sentence(11);
    assert!(
        said.contains("format 11") && said.contains("0.69.0"),
        "{said}"
    );
}

#[test]
fn prikk_0_69_0s_marker_sentences_are_a_damaged_marker_that_names_no_number() {
    let mut sentences: Vec<String> = [r"x\n", "x", "10", "11", r"8\r\n"]
        .iter()
        .map(|holds| not_well_formed_0_69(holds))
        .collect();
    sentences.extend(["absent", "empty"].map(lost_marker_0_69));
    for said in &sentences {
        for running in [
            None,
            Some(V054),
            Some(V062),
            Some(V063),
            Some(V068),
            Some(V069),
        ] {
            assert_eq!(
                classify_format_error(Some(1), b"", said, running),
                Some(FormatError::Marker { format: None }),
                "{running:?}: {said}"
            );
            let document = refusal_document_0_60("damaged-repository", message_of(said));
            assert_eq!(
                classify_format_error(Some(1), document.as_bytes(), said, running),
                Some(FormatError::Marker { format: None }),
                "{running:?} with the document: {said}"
            );
        }
    }
}

#[test]
fn a_sentence_that_only_looks_like_one_of_prikk_0_69_0s_is_not_read() {
    // The unknown format: two different numbers, one cut short, a word added or changed, a second line, a leading zero.
    let ok = newer_prikk_0_69("99", "99");
    let near_unknown: Vec<(&str, String)> = vec![
        ("two numbers", newer_prikk_0_69("99", "98")),
        (
            "the second a prefix of the first",
            newer_prikk_0_69("99", "9"),
        ),
        (
            "cut short",
            ok.replace(": upgrade prikk before restoring or changing anything", ""),
        ),
        (
            "cut short in the middle",
            ok.replace(" before restoring or changing anything", ""),
        ),
        (
            "a word added",
            ok.replace("a newer prikk", "a much newer prikk"),
        ),
        ("a word changed", ok.replace("may have been", "has been")),
        ("more after", ok.replace("anything", "anything at all")),
        ("a second line", format!("{ok}and more\n")),
        ("a leading zero", newer_prikk_0_69("099", "099")),
        ("no number", newer_prikk_0_69("", "")),
        ("a letter", newer_prikk_0_69("9x", "9x")),
        ("ten digits", newer_prikk_0_69("1234567890", "1234567890")),
    ];
    for (what, said) in near_unknown {
        assert_eq!(
            classify_format_error(Some(1), b"", &said, Some(V069)),
            None,
            "{what}: {said}"
        );
    }
    // The marker sentences: the numbers and words of the advice, the list, and what follows.
    let (well, lost) = (not_well_formed_0_69(r"x\n"), lost_marker_0_69("absent"));
    let held = " (the number it held is not known)";
    let (older_well, older_lost) = (not_well_formed_0_63(r"x\n"), lost_marker_0_63("absent"));
    let near_marker: Vec<(&str, String)> = vec![
        ("another number for the third", lost.replace("format 11 where", "format 12 where")),
        ("another number for the second", lost.replace("format 10 where", "format 12 where")),
        ("another number for the first", lost.replace("writes format 9,", "writes format 8,")),
        ("a word changed", lost.replace("moves a retired key's point earlier", "moves a key's point earlier")),
        ("another word for the chain", lost.replace("where the chain holds", "where the history holds")),
        ("the 0.63.0 clause with the new one", lost.replace("is there, or format 11", "is there, or format 10")),
        ("the new clause alone", lost.replace("format 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there, or ", "")),
        ("the held number on a lost marker", lost.replace("; or restore", &format!("{held}; or restore"))),
        ("no held number on a damaged one", well.replace(held, "")),
        ("no restore", lost.replace("; or restore", "; or rebuild")),
        ("more before the restore", lost.replace("earlier;", "earlier, they say;")),
        ("a second line", format!("{well}and more\n")),
        ("0.63.0's clause with the 0.69.0 tail", older_lost.replace("is there;", "is there, or format 11 where the chain holds a record that moves a retired key's point earlier;")),
        ("0.63.0's, held, with the new tail", older_well.replace("is there (", "is there, or format 11 where the chain holds a record that moves a retired key's point earlier (")),
    ];
    for (what, said) in near_marker {
        for running in [None, Some(V068), Some(V069)] {
            assert_eq!(
                classify_format_error(Some(1), b"", &said, running),
                None,
                "{what} on {running:?}: {said}"
            );
        }
    }
}

// ---- prikk 0.72.0 (P72; ledger PK-67): format 12, and the marker advice names it ----

const V071: Version = (0, 71, 0);
const V072: Version = (0, 72, 0);

/// What prikk 0.72.0 says after `format ` in the advice (P72-1), word for word (measured on the published binary, 2026-12-29).
const ADVICE_0_72: &str = "9, format 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there, format 11 where the chain holds a record that moves a retired key's point earlier, or format 12 where it holds a retirement of an AUTHOR key";

/// prikk 0.72.0's integrity error for a marker that is not one of the formats it reads.
fn not_well_formed_0_72(holds: &str) -> String {
    format!(
        "error: integrity error: the repository format marker .prikk/FORMAT holds \"{holds}\", which is not a well-formed format marker (one of 6, 7, 8, 9, 10, 11 or 12 followed by a newline): `prikk format upgrade` verifies the repository and writes format {ADVICE_0_72} (the number it held is not known){RESTORE_0_61}"
    )
}

/// prikk 0.72.0's integrity error for a lost marker (`absent`, or `empty`).
fn lost_marker_0_72(reason: &str) -> String {
    format!(
        "error: integrity error: the format marker is lost (.prikk/FORMAT is {reason}): `prikk format upgrade` verifies the repository and writes format {ADVICE_0_72}{RESTORE_0_61}"
    )
}

#[test]
fn the_helpers_write_the_sentences_prikk_0_72_0_printed_word_for_word() {
    assert_eq!(
        lost_marker_0_72("empty"),
        "error: integrity error: the format marker is lost (.prikk/FORMAT is empty): `prikk format upgrade` verifies the repository and writes format 9, format 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there, format 11 where the chain holds a record that moves a retired key's point earlier, or format 12 where it holds a retirement of an AUTHOR key; or restore a sound copy of the sealed history: `prikk setup <new-dir>`, then, in <new-dir>, `prikk archive verify <backup>` and `prikk archive import <backup> --adopt` (or `prikk bundle import --input <bundle>` for one branch); the key that sealed the history must be adopted in <new-dir> (`archive verify` reports it). Only sealed history travels in a backup: a commit still waiting for a `prikk seal` is made again there\n"
    );
    let well = not_well_formed_0_72(r"8\r\n");
    assert!(
        well.contains("(one of 6, 7, 8, 9, 10, 11 or 12 followed by a newline)")
            && well.contains(" key (the number it held is not known); or restore "),
        "{well}"
    );
}

#[test]
fn prikk_0_72_0s_marker_sentences_are_a_damaged_marker_that_names_no_number() {
    let mut sentences: Vec<String> = [r"x\n", "x", "10", "12", r"8\r\n", ""]
        .iter()
        .map(|holds| not_well_formed_0_72(holds))
        .collect();
    sentences.extend(["absent", "empty"].map(lost_marker_0_72));
    for said in &sentences {
        for running in [
            None,
            Some(V054),
            Some(V063),
            Some(V069),
            Some(V071),
            Some(V072),
        ] {
            assert_eq!(
                classify_format_error(Some(1), b"", said, running),
                Some(FormatError::Marker { format: None }),
                "{running:?}: {said}"
            );
            let document = refusal_document_0_60("damaged-repository", message_of(said));
            assert_eq!(
                classify_format_error(Some(1), document.as_bytes(), said, running),
                Some(FormatError::Marker { format: None }),
                "{running:?} with the document: {said}"
            );
        }
    }
    // 0.69.0's advice is still read, as it was.
    for said in [not_well_formed_0_69(r"x\n"), lost_marker_0_69("absent")] {
        assert_eq!(
            classify_format_error(Some(1), b"", &said, Some(V071)),
            Some(FormatError::Marker { format: None }),
            "{said}"
        );
    }
}

#[test]
fn a_sentence_that_only_looks_like_one_of_prikk_0_72_0s_is_not_read() {
    let (well, lost) = (not_well_formed_0_72(r"x\n"), lost_marker_0_72("absent"));
    let held = " (the number it held is not known)";
    let twelve = ", or format 12 where it holds a retirement of an AUTHOR key";
    let near: Vec<(&str, String)> = vec![
        // A word changed, in each clause.
        ("a word changed in the 12 clause", lost.replace("a retirement of an AUTHOR key", "a retirement of a key")),
        ("the case of AUTHOR", lost.replace("AUTHOR", "author")),
        ("a word changed in the 11 clause", lost.replace("moves a retired key's point earlier", "moves a key's point earlier")),
        ("another word for where", lost.replace("where it holds", "where the chain holds")),
        ("another number for the last", lost.replace("format 12 where", "format 13 where")),
        // Cut after the 11 clause: the 0.72.0 sentence without its last clause (the 0.69.0 sentence, which ends there, has `, or format 11`).
        ("cut after the 11 clause, in the 0.72.0 shape", lost.replace(twelve, "")),
        // The 0.69.0 connective with the 12 clause: the two forms mixed.
        ("`, or format 11` with the 12 clause", lost.replace("there, format 11", "there, or format 11")),
        ("the 12 clause without the 11 one", lost.replace(", format 11 where the chain holds a record that moves a retired key's point earlier", "")),
        ("the clauses the other way round", lost.replace("format 11 where the chain holds a record that moves a retired key's point earlier, or format 12 where it holds a retirement of an AUTHOR key", "format 12 where it holds a retirement of an AUTHOR key, or format 11 where the chain holds a record that moves a retired key's point earlier")),
        // Text after the sentence's advice.
        ("text after the 12 clause", lost.replace("AUTHOR key;", "AUTHOR key, they say;")),
        ("text after, on a damaged marker", well.replace(&format!("key{held}"), &format!("key and more{held}"))),
        ("the held number on a lost marker", lost.replace("; or restore", &format!("{held}; or restore"))),
        ("no held number on a damaged one", well.replace(held, "")),
        ("no restore", lost.replace("; or restore", "; or rebuild")),
        ("a second line", format!("{well}and more\n")),
    ];
    for (what, said) in near {
        for running in [None, Some(V069), Some(V071), Some(V072)] {
            assert_eq!(
                classify_format_error(Some(1), b"", &said, running),
                None,
                "{what} on {running:?}: {said}"
            );
        }
    }
}

#[test]
fn format_12_is_the_operators_mismatch_below_0_72_0_and_a_marker_this_build_cannot_judge_from_it() {
    let said = "error: unsupported format version: 12\n";
    // 0.71.0's refusal of a format 12 repository (measured 2026-12-29): the sentence of 0.69.0 to 0.71.0 with the number twice.
    let newer = newer_prikk_0_69("12", "12");
    for old in [V054, V063, V068, V069, V071] {
        for sentence in [said, newer.as_str()] {
            assert_eq!(
                classify_format_error(Some(1), b"", sentence, Some(old)),
                Some(FormatError::Mismatch { format: 12 }),
                "{old:?}: {sentence}"
            );
            let document =
                refusal_document_0_60("unsupported-repository-format", message_of(sentence));
            assert_eq!(
                classify_format_error(Some(1), document.as_bytes(), sentence, Some(old)),
                Some(FormatError::Mismatch { format: 12 }),
                "{old:?} with the document: {sentence}"
            );
        }
    }
    // A prikk that reads 12 and still says so is looking at a marker it cannot judge; so is one whose version is not known.
    for running in [Some(V072), None] {
        assert_eq!(
            classify_format_error(Some(1), b"", said, running),
            Some(FormatError::Marker { format: Some(12) }),
            "{running:?}"
        );
    }
    let told = unsupported_format_sentence(12);
    assert!(
        told.contains("format 12") && told.contains("0.72.0"),
        "{told}"
    );
}
