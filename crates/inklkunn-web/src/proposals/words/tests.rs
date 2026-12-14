#![allow(clippy::expect_used, clippy::unwrap_used)]

use axum::http::StatusCode;
use inklkunn_core::governance::{Fault, GovernanceFile};
use inklkunn_core::proposal::ProposalError;

use super::refusal;
use crate::catalog::{EN, JA_DEF, Key, Lang, T};

#[test]
fn a_governance_file_in_another_view_is_refused_as_a_page_in_both_languages_without_the_acceptances_note()
 {
    // C-3e at proposing: the sentence is the rule's, the one the acceptance says, and the acceptance's note (the proposal is
    // held for review, accept it again) is not said to someone whose proposal was never made.
    let error = ProposalError::GovernanceInvalid(vec![
        Fault::outside_default_view(Some(GovernanceFile::Policy)),
        Fault::outside_default_view(Some(GovernanceFile::Policy)),
        Fault::outside_default_view(None),
    ]);
    for t in [T::new(EN), T::new(Lang::from_def(&JA_DEF))] {
        let page = refusal(t, &error).expect("a page of its own");
        assert_eq!(page.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(page.heading, Key::RefusedInvalidHeading);
        assert!(!page.retry);
        let rule = t.get(Key::GovernanceRuleOutsideDefaultView);
        // The same file and rule said twice is said once; a path that is neither file is told by the rule alone.
        assert_eq!(page.paragraphs.len(), 2, "{:?}", page.paragraphs);
        assert!(
            page.paragraphs
                .iter()
                .all(|p| p.contains(&rule) && *p != t.get(Key::OutcomeNoteGovernanceInvalid)),
            "{:?}",
            page.paragraphs
        );
        assert!(
            page.paragraphs
                .first()
                .unwrap()
                .contains("governance/policy.yaml")
        );
    }
}

/// N-7: each refusal of the admission of a file's removal says what is wrong in its own sentence, in both languages, and none is the
/// generic *the form was not complete*.
#[test]
fn each_refusal_of_a_files_removal_says_what_is_wrong_in_its_own_sentence_and_never_the_generic_one()
 {
    use inklkunn_core::proposal::Invalid;
    let cases = [
        (
            Invalid::AttachmentSidecarAlone,
            "A file's license information can only be removed together with the file.",
        ),
        (
            Invalid::AttachmentSidecarLeft,
            "This file has license information that the proposal does not remove. A file is removed together with its license information.",
        ),
        (
            Invalid::AttachmentWrite,
            "Files cannot be added or changed by a proposal yet. A proposal can only remove a file.",
        ),
        (
            Invalid::AttachmentNotThere,
            "This file was not in the wiki when the proposal was written, so there is nothing to remove.",
        ),
        (
            Invalid::AttachmentName,
            "This is not the name of a file in this wiki, so it cannot be removed.",
        ),
    ];
    let mut japanese = Vec::new();
    for (why, english) in cases {
        let en = T::new(EN);
        let page = refusal(en, &ProposalError::Invalid(why)).expect("a page of its own");
        assert_eq!(page.status, StatusCode::UNPROCESSABLE_ENTITY, "{why:?}");
        assert!(
            page.paragraphs.iter().any(|p| p == english),
            "{why:?}: {:?}",
            page.paragraphs
        );
        let ja = T::new(Lang::from_def(&JA_DEF));
        let page = refusal(ja, &ProposalError::Invalid(why)).expect("a page of its own");
        assert!(
            page.paragraphs
                .iter()
                .all(|p| *p != ja.get(Key::InvalidIncomplete)),
            "{why:?}: {:?}",
            page.paragraphs
        );
        japanese.push(page.paragraphs);
    }
    // Five refusals, five sentences.
    japanese.sort();
    japanese.dedup();
    assert_eq!(japanese.len(), 5);
}

/// S-2: the refusal of a removal of a file that too many pages show says so in its own sentence in both languages, **with the link graph's
/// own bound** (the constant, never a copy of it), and is none of the generic refusals (*could not be read now*, *the form was not
/// complete*).
#[test]
fn the_refusal_for_a_file_on_too_many_pages_names_the_graphs_own_bound_in_both_languages_and_is_no_generic_one()
 {
    use inklkunn_core::proposal::Invalid;
    let bound = inklkunn_core::read::MAX_BACKLINKS.to_string();
    let refused = ProposalError::Invalid(Invalid::AttachmentOnTooManyPages);
    let en = T::new(EN);
    let page = refusal(en, &refused).expect("a page of its own");
    assert_eq!(page.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        page.paragraphs,
        [format!(
            "This file is shown or linked on {bound} or more pages. That is too many to check their protections, so its removal cannot be accepted."
        )]
    );
    let ja = T::new(Lang::from_def(&JA_DEF));
    let page = refusal(ja, &refused).expect("a page of its own");
    assert_eq!(
        page.paragraphs,
        [format!(
            "このファイルは {bound} 件以上のページで表示またはリンクされています。それらのページの保護を確認しきれないため、このファイルの削除は受け入れられません。"
        )]
    );
    // Not the words of a tip that could not be read, and not the form's.
    for lang in [en, ja] {
        let said = refusal(lang, &refused).expect("a page").paragraphs;
        assert!(!said.contains(&lang.get(Key::UnavailableBody)), "{said:?}");
        assert!(
            !said.contains(&lang.get(Key::InvalidIncomplete)),
            "{said:?}"
        );
    }
}

/// A write the store refused because a permanent removal of the wiki is under way is the maintenance sentence, not *unavailable*
/// (RFC 013 D-11; RM-H12), in both languages, and it says that waiting helps.
#[test]
fn a_write_the_store_refused_for_a_removal_is_the_maintenance_sentence_in_both_languages() {
    let error = ProposalError::Store(inklkunn_store::StoreError::UnderRemoval);
    assert!(error.is_maintenance());
    for t in [T::new(EN), T::new(Lang::from_def(&JA_DEF))] {
        let page = refusal(t, &error).expect("a page of its own");
        assert_eq!(page.status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(page.heading, Key::OutcomeMaintenance);
        assert_eq!(page.paragraphs, vec![t.get(Key::OutcomeNoteMaintenance)]);
        assert!(page.retry);
    }
    let other = ProposalError::Store(inklkunn_store::StoreError::Backend("x".to_owned()));
    assert!(!other.is_maintenance());
    assert_eq!(
        refusal(T::new(EN), &other).expect("a page").heading,
        Key::UnavailableHeading
    );
}
