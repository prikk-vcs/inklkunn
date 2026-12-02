use crate::storage::{StorageError, Unavailable};

/// A planted message in every variant that carries text: the kind is the same word without it, and never holds it.
#[test]
fn a_kind_is_chosen_by_the_variant_and_never_holds_the_text() {
    let planted = "/srv/secret-path/PLANTED-MARKER";
    let all = [
        StorageError::Refused {
            verb: "show",
            message: planted.to_owned(),
            kind: Some(planted.to_owned()),
            reason: Some(planted.to_owned()),
        },
        StorageError::InvalidArgument {
            verb: "show",
            what: "a view name",
        },
        StorageError::Unavailable {
            verb: "show",
            reason: Unavailable::Spawn(planted.to_owned()),
        },
        StorageError::Unavailable {
            verb: "show",
            reason: Unavailable::Prerequisite(planted.to_owned()),
        },
        StorageError::Damaged {
            verb: "show",
            detail: planted.to_owned(),
        },
        StorageError::Driver {
            verb: "show",
            detail: planted.to_owned(),
        },
        StorageError::UnsupportedFormat {
            verb: "show",
            version: 8,
        },
        StorageError::FormatMarker {
            verb: "show",
            version: Some(99),
        },
    ];
    let kinds: Vec<&str> = all.iter().map(StorageError::log_kind).collect();
    assert_eq!(
        kinds,
        [
            "prikk.refused",
            "prikk.not-called",
            "prikk.spawn-failed",
            "prikk.prerequisite-missing",
            "prikk.output-damaged",
            "prikk.driver-misuse",
            "prikk.unsupported-format",
            "prikk.format-marker",
        ]
    );
    for kind in kinds {
        assert!(!kind.contains("PLANTED") && !kind.contains('/'), "{kind}");
    }
}

#[test]
fn every_way_a_call_does_not_run_has_its_own_word() {
    let reasons = [
        Unavailable::Spawn(String::new()),
        Unavailable::TimedOut { seconds: 1 },
        Unavailable::CeilingExceeded { bytes: 1 },
        Unavailable::Busy,
        Unavailable::Prerequisite(String::new()),
        Unavailable::OutputExceeded,
    ];
    let words: std::collections::BTreeSet<&str> =
        reasons.iter().map(Unavailable::log_kind).collect();
    assert_eq!(words.len(), reasons.len());
}
