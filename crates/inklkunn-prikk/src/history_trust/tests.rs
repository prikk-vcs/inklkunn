#![allow(clippy::unwrap_used)]

use super::*;

#[test]
fn the_bound_is_prikk_0_66_0_and_a_version_that_could_not_be_read_is_taken_to_refuse() {
    assert_eq!(REFUSES_REMOVED_KEY_HISTORY, (0, 66, 0));
    for old in [(0, 54, 0), (0, 63, 2), (0, 65, 0), (0, 65, 9)] {
        assert!(!refuses_removed_key_history(Some(old)), "{old:?}");
    }
    for new in [(0, 66, 0), (0, 66, 1), (0, 67, 0), (1, 0, 0)] {
        assert!(refuses_removed_key_history(Some(new)), "{new:?}");
    }
    assert!(refuses_removed_key_history(None));
}

#[test]
fn the_working_range_starts_at_the_first_prikk_that_reads_the_format_and_ends_before_the_bound() {
    assert_eq!(writing_prikk(Some(7)), "prikk 0.54.0 to 0.65.x");
    assert_eq!(writing_prikk(Some(6)), "prikk 0.54.0 to 0.65.x");
    assert_eq!(writing_prikk(Some(8)), "prikk 0.57.0 to 0.65.x");
    assert_eq!(writing_prikk(Some(9)), "prikk 0.61.0 to 0.65.x");
    assert_eq!(writing_prikk(Some(10)), "prikk 0.63.0 to 0.65.x");
    // A format no table here knows, and a marker that could not be read: no range is guessed, and the words say so.
    for unknown in [Some(5), Some(12), Some(99), None] {
        let said = writing_prikk(unknown);
        assert!(writing_range(unknown).is_none(), "{unknown:?}");
        assert!(
            said.starts_with("a prikk below 0.66.0 that opens this wiki's repository"),
            "{said}"
        );
        assert!(said.contains("no range is named"), "{said}");
    }
}

/// P69-4: format 11 is read only by prikk 0.69.0 and later, and every prikk from 0.66.0 refuses a wiki that retired a key, so no
/// prikk writes it; a range names the prikk that does for the formats that have one.
#[test]
fn a_format_only_a_prikk_that_refuses_reads_has_no_prikk_that_writes_it_and_the_sentence_names_both_versions()
 {
    // 10 has a range; 11 has none.
    assert_eq!(writing_prikk(Some(10)), "prikk 0.63.0 to 0.65.x");
    assert_eq!(no_prikk_writes(Some(10)), None);
    assert!(writing_range(Some(11)).is_none());
    let said = no_prikk_writes(Some(11)).unwrap();
    assert!(
        said.starts_with("no prikk writes this wiki")
            && said.contains("format 11")
            && said.contains("0.69.0")
            && said.contains("0.66.0"),
        "{said}"
    );
    // P72-2: 12 is read only from 0.72.0 on, which is above the same bound, so no prikk writes it either.
    assert!(writing_range(Some(12)).is_none());
    let said = no_prikk_writes(Some(12)).unwrap();
    assert!(
        said.starts_with("no prikk writes this wiki")
            && said.contains("format 12")
            && said.contains("0.72.0")
            && said.contains("0.66.0"),
        "{said}"
    );
    // A format this build does not know, or none: no claim.
    for other in [Some(5), Some(13), Some(99), None] {
        assert_eq!(no_prikk_writes(other), None, "{other:?}");
    }
}

#[test]
fn the_format_is_read_from_the_marker_whole_and_bounded() {
    let dir = std::env::temp_dir().join(format!("inkl-history-trust-{}", std::process::id()));
    let prikk = dir.join(".prikk");
    std::fs::create_dir_all(&prikk).unwrap();
    assert_eq!(format_of(&dir), None, "no marker");
    for (text, read) in [
        ("7\n", Some(7)),
        ("10\n", Some(10)),
        ("10", Some(10)),
        ("x\n", None),
        ("", None),
        ("1234567890\n", None),
        ("7 7\n", None),
    ] {
        std::fs::write(prikk.join("FORMAT"), text).unwrap();
        assert_eq!(format_of(&dir), read, "{text:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
