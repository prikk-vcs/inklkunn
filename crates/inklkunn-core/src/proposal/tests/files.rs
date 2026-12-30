//! What the files of a proposal may be and do, judged by the service itself whatever surface sent them (the
//! corrections P4 and P5): every path is a page path, a new path is exactly what its title gives and collides with
//! nothing, and the keys only an administrator may change cannot be changed by an edit, a removal, a rename or a
//! rollback plan.

use inklkunn_store::{FileChange, ProposalState, Rename, RevisionContent};

use super::support::{Actor, Env, Kind, base, on_both};
use crate::governance::{Fault, GovernanceFile};
use crate::proposal::{Invalid, ProposalEdit, ProposalError};
use crate::read::RollbackPlan;

fn page(front: &str, body: &str) -> String {
    format!("---\ntitle: T\n{front}---\n\n{body}\n")
}

fn change(path: &str, text: Option<&str>) -> FileChange {
    FileChange {
        path: path.to_owned(),
        text: text.map(str::to_owned),
    }
}

fn rename(from: &str, to: &str) -> Rename {
    Rename {
        from: from.to_owned(),
        to: to.to_owned(),
    }
}

fn proposal(files: Vec<FileChange>, renames: Vec<Rename>) -> ProposalEdit {
    ProposalEdit {
        summary: "A change".to_owned(),
        files,
        renames,
        ..ProposalEdit::default()
    }
}

fn create(e: &Env, who: &Actor, edit: ProposalEdit) -> Result<(), ProposalError> {
    e.service
        .create(&who.principal, &e.wiki, None, edit)
        .map(|_| ())
}

fn invalid(why: Invalid) -> Result<(), ProposalError> {
    Err(ProposalError::Invalid(why))
}

// ---------------------------------------------------------------------------------------------------- P4

#[test]
fn every_file_and_both_ends_of_a_rename_must_be_a_page_inside_pages() {
    on_both(|e| {
        e.bases.put_page("pages/A.md", "x\n");
        for path in [
            "attachments/rules.md",
            "pages.md",
            "pagesx/A.md",
            "pages/A.txt",
            "pages/A",
            "pages/",
            "pages/é.md",
        ] {
            assert_eq!(
                create(
                    e,
                    &e.author,
                    proposal(vec![change(path, Some("x\n"))], vec![])
                ),
                invalid(if path == "pages/" {
                    Invalid::BadPath
                } else if path.starts_with("attachments/") {
                    // A write under `attachments/` says so, in its own refusal (N-7).
                    Invalid::AttachmentWrite
                } else {
                    Invalid::PathOutsidePages
                }),
                "a file at {path}"
            );
        }
        // Both ends of a rename: the target outside pages/, and a file from outside pages/ moved into it.
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![], vec![rename("pages/A.md", "attachments/A.md")])
            ),
            invalid(Invalid::PathOutsidePages),
            "a page moved out"
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![],
                    vec![rename("attachments/rules.md", "pages/Rules.md")]
                )
            ),
            invalid(Invalid::PathOutsidePages),
            "a file from outside pages/ moved in"
        );
        // A good one passes.
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![], vec![rename("pages/A.md", "pages/B.md")])
            ),
            Ok(())
        );
    });
}

/// **The reserved path is no path of a proposal** (RFC 013 D-4; criterion 5; readiness map G-6): `.no-effect`, at the root or under `pages/`, as a
/// file or as either end of a rename, is refused by the service whatever the surface (the form, the API and a rollback all come here). The API's
/// own test (`a_proposal_that_names_the_reserved_no_effect_path_is_refused_and_nothing_is_made`) shows the same through the real route.
#[test]
fn the_reserved_no_effect_path_is_refused_as_a_file_and_as_either_end_of_a_rename() {
    on_both(|e| {
        e.bases.put_page("pages/A.md", "x\n");
        for (path, why) in [
            (".no-effect", Invalid::PathOutsidePages),
            ("pages/.no-effect", Invalid::PathOutsidePages),
        ] {
            assert_eq!(
                create(
                    e,
                    &e.author,
                    proposal(vec![change(path, Some("x\n"))], vec![])
                ),
                invalid(why),
                "a file at {path}"
            );
        }
        for (from, to) in [
            ("pages/A.md", ".no-effect"),
            (".no-effect", "pages/B.md"),
            ("pages/A.md", "pages/.no-effect"),
        ] {
            assert_eq!(
                create(e, &e.author, proposal(vec![], vec![rename(from, to)])),
                invalid(Invalid::PathOutsidePages),
                "a rename {from} -> {to}"
            );
        }
    });
}

#[test]
fn a_path_that_is_not_at_the_base_must_be_what_its_title_gives() {
    on_both(|e| {
        // `%61` is `a`: the title `a` has the path `pages/a.md`, not this spelling.
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![change("pages/%61.md", Some("x\n"))], vec![])
            ),
            invalid(Invalid::PathNotCanonical)
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![], vec![rename("pages/a.md", "pages/%61%62.md")])
            ),
            invalid(Invalid::PathNotCanonical),
            "the target of a rename is a new path"
        );
        // A character the encoding never leaves bare, spelled bare.
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![change("pages/a:b.md", Some("x\n"))], vec![])
            ),
            invalid(Invalid::PathNotCanonical)
        );
        // What the title gives is fine, and so is a path that exists at the base even if its spelling is not
        // the one the wiki would write today (it is not new).
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![change("pages/Guides/Set up (2).md", Some("x\n"))],
                    vec![]
                )
            ),
            Ok(())
        );
        e.bases.put_page("pages/%61.md", "old\n");
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![change("pages/%61.md", Some("new\n"))], vec![])
            ),
            Ok(())
        );
    });
}

#[test]
fn a_new_path_may_not_collide_by_case_with_a_page_that_stays_or_with_another_new_path() {
    on_both(|e| {
        e.bases.put_page("pages/Home.md", "home\n");
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![change("pages/home.md", Some("x\n"))], vec![])
            ),
            invalid(Invalid::PathCollides),
            "pages/home.md beside pages/Home.md"
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![
                        change("pages/Fresh.md", Some("x\n")),
                        change("pages/fresh.md", Some("x\n"))
                    ],
                    vec![]
                )
            ),
            invalid(Invalid::PathCollides),
            "two new paths that differ only by case"
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![], vec![rename("pages/Home.md", "pages/Other.md")])
            ),
            Ok(()),
            "a plain rename"
        );
        e.bases.put_page("pages/Other.md", "other\n");
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![], vec![rename("pages/Home.md", "pages/other.md")])
            ),
            invalid(Invalid::PathCollides),
            "a move onto the case variant of a page that stays"
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![], vec![rename("pages/Home.md", "pages/Other.md")])
            ),
            invalid(Invalid::PathCollides),
            "a move onto a page that stays replaces it"
        );
        // A page that goes in the same proposal frees its name; a case-only rename moves from itself.
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![], vec![rename("pages/Home.md", "pages/home.md")])
            ),
            Ok(())
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![
                        change("pages/Home.md", None),
                        change("pages/home.md", Some("x\n"))
                    ],
                    vec![]
                )
            ),
            Ok(())
        );
        // A rename and the edit of the page it lands on name one path and are one new page.
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![change("pages/Moved.md", Some("x\n"))],
                    vec![rename("pages/Home.md", "pages/Moved.md")]
                )
            ),
            Ok(())
        );
    });
}

#[test]
fn the_path_rules_hold_on_every_way_a_proposal_is_written_and_sent() {
    on_both(|e| {
        e.bases.put_page("pages/Home.md", "home\n");
        let me = &e.author;
        let draft = e
            .service
            .create(
                &me.principal,
                &e.wiki,
                None,
                proposal(vec![change("pages/Fresh.md", Some("x\n"))], vec![]),
            )
            .unwrap();
        // Saving a draft.
        assert_eq!(
            e.service
                .save_draft(
                    &me.principal,
                    &e.wiki,
                    &draft.id,
                    proposal(vec![change("attachments/x.md", Some("x\n"))], vec![]),
                )
                .map(|_| ()),
            invalid(Invalid::AttachmentWrite)
        );
        assert_eq!(
            e.service
                .save_draft(
                    &me.principal,
                    &e.wiki,
                    &draft.id,
                    proposal(vec![change("pages/home.md", Some("x\n"))], vec![]),
                )
                .map(|_| ()),
            invalid(Invalid::PathCollides)
        );
        // Submitting: the repository moved on since the draft was saved, and the name is taken now (by case).
        e.bases.put_page("pages/fresh.md", "someone else\n");
        assert_eq!(
            e.service
                .submit(&me.principal, &e.wiki, &draft.id)
                .map(|_| ()),
            invalid(Invalid::PathCollides)
        );
        // Revising a held proposal.
        e.bases.put_page("pages/fresh.md", "someone else\n");
        let ok = e
            .service
            .create(
                &me.principal,
                &e.wiki,
                None,
                proposal(vec![change("pages/Home.md", Some("edited\n"))], vec![]),
            )
            .unwrap();
        let held = e.service.submit(&me.principal, &e.wiki, &ok.id).unwrap();
        assert_eq!(held.state, ProposalState::HeldForReview);
        assert_eq!(
            e.service
                .revise(
                    &me.principal,
                    &e.wiki,
                    &ok.id,
                    proposal(vec![], vec![rename("pages/Home.md", "elsewhere/Home.md")]),
                )
                .map(|_| ()),
            invalid(Invalid::PathOutsidePages)
        );
    });
}

#[test]
fn a_rollback_plan_is_judged_like_any_other_edit() {
    on_both(|e| {
        e.bases.put_page("pages/Home.md", "home\n");
        let plan = |files: Vec<FileChange>| RollbackPlan {
            undoes: "b".repeat(64),
            number: 2,
            undone_summary: "A change".to_owned(),
            base: base(1),
            files,
            summary: "Undo: a change".to_owned(),
        };
        let refused = |files| match e.service.create_rollback(
            &e.author.principal,
            &e.wiki,
            None,
            &plan(files),
        ) {
            Err(error) => error,
            Ok(_) => panic!("a rollback plan that breaks the path rules was taken"),
        };
        assert_eq!(
            refused(vec![change("attachments/rules.md", Some("x\n"))]),
            ProposalError::Invalid(Invalid::AttachmentWrite)
        );
        assert_eq!(
            refused(vec![change("pages/home.md", Some("x\n"))]),
            ProposalError::Invalid(Invalid::PathCollides)
        );
    });
}

#[test]
fn a_repository_that_cannot_be_asked_is_not_a_pass() {
    on_both(|e| {
        e.bases
            .fail_with(Some(crate::proposal::BaseError::Unavailable(
                "down".to_owned(),
            )));
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![change("pages/A.md", Some("x\n"))], vec![])
            ),
            Err(ProposalError::BaseUnavailable("down".to_owned()))
        );
    });
}

// ---------------------------------------------------------------------------------------------------- P5

fn owned(keys: &[&'static str]) -> Result<(), ProposalError> {
    Err(ProposalError::OwnedKeys(keys.to_vec()))
}

#[test]
fn a_contributor_cannot_change_an_owned_key_by_an_edit_and_an_administrator_can() {
    on_both(|e| {
        e.bases.put_page("pages/Plain.md", &page("", "body"));
        e.bases
            .put_page("pages/Secret.md", &page("visibility: private\n", "body"));
        for (front, keys) in [
            ("visibility: private\n", &["visibility"][..]),
            ("system: true\n", &["system"][..]),
            ("kind: category\n", &["kind"][..]),
            (
                "kind: system\nvisibility: members\n",
                &["kind", "visibility"][..],
            ),
        ] {
            let edit = || {
                proposal(
                    vec![change("pages/Plain.md", Some(&page(front, "body")))],
                    vec![],
                )
            };
            assert_eq!(create(e, &e.author, edit()), owned(keys), "{front}");
            assert_eq!(create(e, &e.reviewer, edit()), owned(keys), "{front}");
            assert_eq!(create(e, &e.maintainer, edit()), owned(keys), "{front}");
            assert_eq!(create(e, &e.admin, edit()), Ok(()), "{front}");
        }
        // A key removed is a key changed; a key left as it was is not.
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![change("pages/Secret.md", Some(&page("", "body")))],
                    vec![]
                )
            ),
            owned(&["visibility"])
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![change(
                        "pages/Secret.md",
                        Some(&page("visibility: private\n", "an edit"))
                    )],
                    vec![]
                )
            ),
            Ok(()),
            "the key is as it was"
        );
        // The same value spelled another way is the same value.
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![change(
                        "pages/Secret.md",
                        Some(&page("visibility: \"private\"\n", "body"))
                    )],
                    vec![]
                )
            ),
            Ok(())
        );
    });
}

#[test]
fn a_redirect_is_ordinary_wiki_work_and_any_other_kind_is_not() {
    on_both(|e| {
        e.bases.put_page("pages/Plain.md", &page("", "body"));
        e.bases.put_page(
            "pages/Moved.md",
            &page("kind: redirect\nredirect: Plain\n", ""),
        );
        e.bases
            .put_page("pages/Category.md", &page("kind: category\n", "body"));
        let redirect = page("kind: redirect\nredirect: Elsewhere\n", "");
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![change("pages/Plain.md", Some(&redirect))], vec![])
            ),
            Ok(()),
            "a page becomes a redirect"
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![change("pages/Moved.md", Some(&page("", "back")))],
                    vec![]
                )
            ),
            Ok(()),
            "and stops being one"
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![change("pages/New.md", Some(&redirect))], vec![])
            ),
            Ok(()),
            "a new redirect"
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![change("pages/Moved.md", None)], vec![])
            ),
            Ok(()),
            "a redirect removed"
        );
        // A redirect is not a way to carry another owned key, nor to leave a kind that is owned.
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![change(
                        "pages/Plain.md",
                        Some(&page("kind: redirect\nvisibility: private\n", ""))
                    )],
                    vec![]
                )
            ),
            owned(&["visibility"])
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![change("pages/Category.md", Some(&redirect))], vec![])
            ),
            owned(&["kind"]),
            "an owned kind turned into a redirect"
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![change("pages/Category.md", Some(&page("", "x")))],
                    vec![]
                )
            ),
            owned(&["kind"]),
            "an owned kind removed"
        );
    });
}

#[test]
fn removing_or_renaming_a_page_that_carries_an_owned_key_counts_as_changing_it() {
    on_both(|e| {
        e.bases
            .put_page("pages/Secret.md", &page("visibility: private\n", "body"));
        e.bases.put_page(
            "pages/System.md",
            &page("system: true\nkind: system\n", "body"),
        );
        e.bases.put_page("pages/Plain.md", &page("", "body"));
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![change("pages/Secret.md", None)], vec![])
            ),
            owned(&["visibility"]),
            "removing"
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![], vec![rename("pages/System.md", "pages/Sys.md")])
            ),
            owned(&["kind", "system"]),
            "renaming"
        );
        assert_eq!(
            create(
                e,
                &e.admin,
                proposal(vec![change("pages/Secret.md", None)], vec![])
            ),
            Ok(()),
            "an administrator may"
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![change("pages/Plain.md", None)],
                    vec![rename("pages/Plain.md", "pages/Other.md")]
                )
            ),
            Ok(()),
            "an ordinary page may go"
        );
    });
}

#[test]
fn a_new_page_cannot_arrive_with_an_owned_key_and_unreadable_information_is_refused() {
    on_both(|e| {
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![change(
                        "pages/Fresh.md",
                        Some(&page("visibility: private\n", "x"))
                    )],
                    vec![]
                )
            ),
            owned(&["visibility"])
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![change(
                        "pages/Fresh.md",
                        Some("---\ntitle: &anchor Home\n---\n\nx\n")
                    )],
                    vec![]
                )
            ),
            invalid(Invalid::FrontUnreadable)
        );
        // A text that is the page as it is changes nothing, readable or not.
        e.bases
            .put_page("pages/Broken.md", "---\ntitle: &anchor Home\n---\n\nx\n");
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![change(
                        "pages/Broken.md",
                        Some("---\ntitle: &anchor Home\n---\n\nx\n")
                    )],
                    vec![]
                )
            ),
            Ok(())
        );
    });
}

#[test]
fn the_owned_keys_rule_holds_on_every_way_a_proposal_is_written_and_sent() {
    on_both(|e| {
        e.bases.put_page("pages/Plain.md", &page("", "body"));
        let me = &e.author;
        let draft = e
            .service
            .create(
                &me.principal,
                &e.wiki,
                None,
                proposal(
                    vec![change("pages/Plain.md", Some(&page("", "edited")))],
                    vec![],
                ),
            )
            .unwrap();
        assert_eq!(
            e.service
                .save_draft(
                    &me.principal,
                    &e.wiki,
                    &draft.id,
                    proposal(
                        vec![change("pages/Plain.md", Some(&page("system: true\n", "x")))],
                        vec![]
                    ),
                )
                .map(|_| ()),
            owned(&["system"])
        );
        // The repository changes under the draft: the page now carries a key, and the draft's text removes it.
        e.bases
            .put_page("pages/Plain.md", &page("visibility: private\n", "body"));
        assert_eq!(
            e.service
                .submit(&me.principal, &e.wiki, &draft.id)
                .map(|_| ()),
            owned(&["visibility"])
        );
        e.bases.put_page("pages/Plain.md", &page("", "body"));
        let held = e.service.submit(&me.principal, &e.wiki, &draft.id).unwrap();
        assert_eq!(held.state, ProposalState::HeldForReview);
        assert_eq!(
            e.service
                .revise(
                    &me.principal,
                    &e.wiki,
                    &draft.id,
                    proposal(
                        vec![change(
                            "pages/Plain.md",
                            Some(&page("kind: category\n", "x"))
                        )],
                        vec![]
                    ),
                )
                .map(|_| ()),
            owned(&["kind"])
        );
    });
}

#[test]
fn a_rollback_plan_cannot_change_an_owned_key_for_someone_who_may_not() {
    for kind in [Kind::Memory, Kind::Sqlite] {
        let e = Env::new(kind);
        // The page now carries a key the plan would take away (the rollback restores the earlier text).
        e.bases
            .put_page("pages/Secret.md", &page("visibility: private\n", "body"));
        let plan = |files: Vec<FileChange>| RollbackPlan {
            undoes: "c".repeat(64),
            number: 3,
            undone_summary: "A change".to_owned(),
            base: base(1),
            files,
            summary: "Undo: a change".to_owned(),
        };
        let files = || vec![change("pages/Secret.md", Some(&page("", "body")))];
        assert_eq!(
            e.service
                .create_rollback(&e.author.principal, &e.wiki, None, &plan(files()))
                .map(|_| ())
                .unwrap_err(),
            ProposalError::OwnedKeys(vec!["visibility"])
        );
        assert!(
            e.service
                .create_rollback(&e.admin.principal, &e.wiki, None, &plan(files()))
                .is_ok(),
            "an administrator may undo it"
        );
        // And a plan that undoes the creation of a page that carries one is a removal.
        assert_eq!(
            e.service
                .create_rollback(
                    &e.author.principal,
                    &e.wiki,
                    None,
                    &plan(vec![change("pages/Secret.md", None)])
                )
                .map(|_| ())
                .unwrap_err(),
            ProposalError::OwnedKeys(vec!["visibility"])
        );
    }
}

// ---------------------------------------------------------------------------------------------------- K25

mod wording {
    use super::*;
    use crate::knowledge::{
        AnchorState, Bearing, Claim, ClaimId, Digest, Expression, Link, Source, SourceId,
        SourceLink, anchor_state, claim_path, source_path,
    };

    fn page_saying(words: &str) -> String {
        format!("---\ntitle: T\nid: p1\n---\n\n{words} ^b1\n")
    }

    /// The wording a page has at `b1`.
    fn wording_of(page: &str) -> Digest {
        match anchor_state(page, "b1") {
            AnchorState::Present(d) => d,
            other => panic!("{other:?}"),
        }
    }

    /// The claim and source files of a new claim said at `p1#b1`, its one link judged on `on`.
    fn files_judged_on(on: &Digest) -> Vec<FileChange> {
        let mut claim = Claim::new(ClaimId::new());
        claim.expressions = vec![Expression::new("p1", "b1").expect("an expression")];
        let source = Source::new(SourceId::new());
        claim.sources = vec![SourceLink {
            source: source.id.clone(),
            relation: Link::Supports,
            bearing: Bearing::Direct,
            note: None,
            judged_on: on.clone(),
        }];
        vec![
            change(&claim_path(&claim.id), Some(&claim.to_yaml())),
            change(&source_path(&source.id), Some(&source.to_yaml())),
        ]
    }

    fn submit(e: &Env, edit: ProposalEdit) -> Result<(), ProposalError> {
        let draft = e
            .service
            .create(&e.author.principal, &e.wiki, None, edit)
            .expect("a draft is kept whatever it holds");
        e.service
            .submit(&e.author.principal, &e.wiki, &draft.id)
            .map(|_| ())
    }

    #[test]
    fn a_link_judged_on_a_wording_the_result_has_not_is_not_sent_nor_revised_in() {
        on_both(|e| {
            let now = page_saying("It opened in 1950.");
            let later = page_saying("It opened in 1951.");
            e.bases.put_page("pages/One.md", &now);
            // P-b: judged on the wording nobody has written yet.
            let stale = files_judged_on(&wording_of(&later));
            assert_eq!(
                submit(e, proposal(stale.clone(), vec![])),
                invalid(Invalid::KnowledgeUnjudged)
            );
            // On the wording the page has: sent.
            let sound = files_judged_on(&wording_of(&now));
            assert_eq!(submit(e, proposal(sound.clone(), vec![])), Ok(()));
            // At every revision: the same refusal, and the held proposal stays as it was.
            let held = e
                .service
                .create(&e.author.principal, &e.wiki, None, proposal(sound, vec![]))
                .expect("a draft");
            let held = e
                .service
                .submit(&e.author.principal, &e.wiki, &held.id)
                .expect("sent");
            assert_eq!(
                e.service
                    .revise(
                        &e.author.principal,
                        &e.wiki,
                        &held.id,
                        proposal(stale, vec![])
                    )
                    .map(|_| ()),
                invalid(Invalid::KnowledgeUnjudged)
            );
            assert_eq!(
                e.service
                    .get(&e.author.principal, &e.wiki, &held.id)
                    .expect("kept")
                    .state,
                ProposalState::HeldForReview
            );
        });
    }

    #[test]
    fn the_wording_may_be_the_one_the_same_proposal_writes_moves_or_takes_away() {
        on_both(|e| {
            let now = page_saying("It opened in 1950.");
            let later = page_saying("It opened in 1951.");
            e.bases.put_page("pages/One.md", &now);
            let on_later = files_judged_on(&wording_of(&later));
            // The proposal writes the words the link was judged on: sound.
            let mut writes = on_later.clone();
            writes.push(change("pages/One.md", Some(&later)));
            assert_eq!(submit(e, proposal(writes, vec![])), Ok(()));
            // A page the proposal moves keeps its id: a link judged on the wording it has is sound ...
            let on_now = files_judged_on(&wording_of(&now));
            assert_eq!(
                submit(
                    e,
                    proposal(on_now.clone(), vec![rename("pages/One.md", "pages/Two.md")])
                ),
                Ok(())
            );
            // ... and the moved page, reworded where it lands, is the wording of the result.
            let mut moved = on_later.clone();
            moved.push(change("pages/Two.md", Some(&later)));
            assert_eq!(
                submit(
                    e,
                    proposal(moved, vec![rename("pages/One.md", "pages/Two.md")])
                ),
                Ok(())
            );
            // A page the proposal removes has no wording: nothing is judged on it.
            let mut removed = on_now.clone();
            removed.push(change("pages/One.md", None));
            assert_eq!(
                submit(e, proposal(removed, vec![])),
                invalid(Invalid::KnowledgeUnjudged)
            );
            // A claim on a page that is new in the same proposal (the paragraph is written with it).
            let fresh = "---\ntitle: New\nid: p9\n---\n\nBrand new. ^b1\n".to_owned();
            let mut claim = Claim::new(ClaimId::new());
            claim.expressions = vec![Expression::new("p9", "b1").expect("an expression")];
            let source = Source::new(SourceId::new());
            claim.sources = vec![SourceLink {
                source: source.id.clone(),
                relation: Link::Challenges,
                bearing: Bearing::Partial,
                note: None,
                judged_on: wording_of(&fresh),
            }];
            let new_page = vec![
                change("pages/New.md", Some(&fresh)),
                change(&claim_path(&claim.id), Some(&claim.to_yaml())),
                change(&source_path(&source.id), Some(&source.to_yaml())),
            ];
            assert_eq!(submit(e, proposal(new_page, vec![])), Ok(()));
        });
    }

    #[test]
    fn a_base_that_cannot_be_read_is_not_an_unsound_proposal() {
        on_both(|e| {
            let now = page_saying("It opened in 1950.");
            e.bases.put_page("pages/One.md", &now);
            let sound = files_judged_on(&wording_of(&now));
            let draft = e
                .service
                .create(&e.author.principal, &e.wiki, None, proposal(sound, vec![]))
                .expect("a draft");
            e.bases
                .fail_ids_with(Some(crate::proposal::BaseError::Unavailable("busy".into())));
            let refused = e
                .service
                .submit(&e.author.principal, &e.wiki, &draft.id)
                .map(|_| ());
            e.bases.fail_ids_with(None);
            assert!(
                matches!(refused, Err(ProposalError::BaseUnavailable(_))),
                "{refused:?}"
            );
            // ... and once it can, the same draft is sent.
            assert!(
                e.service
                    .submit(&e.author.principal, &e.wiki, &draft.id)
                    .is_ok()
            );
        });
    }
}

// ------------------------------------------------------------------------------------------- RFC 006: governance/

#[test]
fn governance_is_a_closed_set_of_two_files_and_anything_else_under_it_is_refused_by_name() {
    on_both(|e| {
        e.bases.put_page("pages/A.md", "x\n");
        // The two files are ordinary proposals (their text is judged when the proposal is accepted).
        for path in ["governance/policy.yaml", "governance/constitution.yaml"] {
            assert_eq!(
                create(
                    e,
                    &e.author,
                    proposal(vec![change(path, Some("entry: none\n"))], vec![])
                ),
                Ok(()),
                "a proposal that writes {path}"
            );
        }
        // Nothing else under `governance/` is: not a third file, not a page, not another case, not a deeper path.
        for path in [
            "governance/rules.md",
            "governance/other.yaml",
            "governance/policy.yml",
            "governance/Policy.yaml",
            "governance/sub/policy.yaml",
            "Governance/policy.yaml",
            "./governance/policy.yaml",
        ] {
            assert_eq!(
                create(
                    e,
                    &e.author,
                    proposal(vec![change(path, Some("x\n"))], vec![])
                ),
                invalid(Invalid::GovernancePath),
                "a file at {path}"
            );
        }
        // A governance file is not renamed, and nothing is renamed into `governance/`.
        for (from, to) in [
            ("pages/A.md", "governance/A.md"),
            ("governance/policy.yaml", "pages/Policy.md"),
            ("governance/policy.yaml", "governance/constitution.yaml"),
        ] {
            assert_eq!(
                create(e, &e.author, proposal(vec![], vec![rename(from, to)])),
                invalid(Invalid::GovernancePath),
                "{from} to {to}"
            );
        }
    });
}

#[test]
fn a_path_below_governance_may_be_removed_and_never_written_and_a_removal_never_travels_with_a_page()
 {
    // Handoff G-T1 correction D-1: a change writes only the two files and may remove any path below `governance/`.
    on_both(|e| {
        e.bases.put_page("pages/A.md", "x\n");
        for path in [
            "governance/x/y.yaml",
            "governance/policy.yaml/inner.txt",
            "governance/policy.yaml",
            "governance/other.yaml",
        ] {
            // Removed: a proposal like any other, alone and with the other files of the rules.
            assert_eq!(
                create(e, &e.author, proposal(vec![change(path, None)], vec![])),
                Ok(()),
                "a removal of {path}"
            );
            // Written (any but the two files): refused by name, whatever else is removed beside it.
            if !path.ends_with("/policy.yaml") {
                assert_eq!(
                    create(
                        e,
                        &e.author,
                        proposal(vec![change(path, Some("x\n"))], vec![])
                    ),
                    invalid(Invalid::GovernancePath),
                    "a write of {path}"
                );
                assert_eq!(
                    create(
                        e,
                        &e.author,
                        proposal(
                            vec![
                                change("governance/policy.yaml/inner.txt", None),
                                change(path, Some("x\n"))
                            ],
                            vec![]
                        )
                    ),
                    invalid(Invalid::GovernancePath),
                    "a write of {path} beside a removal"
                );
            }
            // Beside a page: mixing, as for any governance path.
            assert_eq!(
                create(
                    e,
                    &e.author,
                    proposal(
                        vec![change("pages/A.md", Some("y\n")), change(path, None)],
                        vec![]
                    )
                ),
                invalid(Invalid::GovernanceMixed),
                "a removal of {path} beside a page"
            );
            // A removal of a page beside it is a page touched too.
            assert_eq!(
                create(
                    e,
                    &e.author,
                    proposal(vec![change("pages/A.md", None), change(path, None)], vec![])
                ),
                invalid(Invalid::GovernanceMixed),
                "a removal of {path} beside the removal of a page"
            );
        }
        // Not under `governance/` in the repository's own spelling: not a removal that is allowed.
        for path in ["Governance/policy.yaml", "./governance/x.md", "governance"] {
            assert!(
                create(e, &e.author, proposal(vec![change(path, None)], vec![])).is_err(),
                "a removal of {path}"
            );
        }
        // A rename is of pages, and never into or out of `governance/`, a removal beside it or not.
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![change("governance/x/y.yaml", None)],
                    vec![rename("governance/x/y.yaml", "governance/x/z.yaml")]
                )
            ),
            invalid(Invalid::GovernancePath)
        );
    });
}

#[test]
fn a_change_to_the_rules_is_proposed_on_its_own_and_mixing_is_refused_by_name_at_every_step() {
    on_both(|e| {
        e.bases.put_page("pages/A.md", "x\n");
        let page = || change("pages/A.md", Some("y\n"));
        let rules = || change("governance/policy.yaml", Some("entry: none\n"));
        let constitution = || change("governance/constitution.yaml", Some("entry: none\n"));
        // Drafted: a page and a governance file together are refused, whichever order and whatever the page is.
        for files in [
            vec![page(), rules()],
            vec![rules(), page()],
            vec![constitution(), page()],
        ] {
            assert_eq!(
                create(e, &e.author, proposal(files, vec![])),
                invalid(Invalid::GovernanceMixed)
            );
        }
        // A page renamed beside a rules change is something else touched too.
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![rules()], vec![rename("pages/A.md", "pages/B.md")])
            ),
            invalid(Invalid::GovernanceMixed)
        );
        // A file under `governance/` that is neither of the two is `GovernancePath`, not mixing.
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![page(), change("governance/x.md", Some("x\n"))], vec![])
            ),
            invalid(Invalid::GovernancePath)
        );
        // Both governance files together are one change to the rules, and a page alone is as it was.
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![rules(), constitution()], vec![])
            ),
            Ok(())
        );
        assert_eq!(create(e, &e.author, proposal(vec![page()], vec![])), Ok(()));

        // Saving a draft is refused too.
        let draft = e
            .service
            .create(
                &e.author.principal,
                &e.wiki,
                None,
                proposal(vec![page()], vec![]),
            )
            .expect("a draft");
        assert_eq!(
            e.service
                .save_draft(
                    &e.author.principal,
                    &e.wiki,
                    &draft.id,
                    proposal(vec![page(), rules()], vec![])
                )
                .map(|_| ()),
            invalid(Invalid::GovernanceMixed),
            "a draft saved"
        );
        // A sent proposal is revised to mix: refused, and the revision is not made.
        let held = e
            .service
            .submit(&e.author.principal, &e.wiki, &draft.id)
            .expect("sent");
        assert_eq!(held.state, ProposalState::HeldForReview);
        assert_eq!(
            e.service
                .revise(
                    &e.author.principal,
                    &e.wiki,
                    &held.id,
                    proposal(vec![page(), rules()], vec![])
                )
                .map(|_| ()),
            invalid(Invalid::GovernanceMixed),
            "a revision"
        );
        assert_eq!(
            e.service
                .revisions(&e.author.principal, &e.wiki, &held.id)
                .expect("revisions")
                .len(),
            1
        );
    });
}

/// The refusal of a governance file in a view that is not the default one (C-3e), as the acceptance's own rule makes it.
fn outside(file: Option<GovernanceFile>) -> Result<(), ProposalError> {
    Err(ProposalError::GovernanceInvalid(vec![
        Fault::outside_default_view(file),
    ]))
}

#[test]
fn a_governance_file_in_another_view_is_refused_when_a_proposal_is_saved_sent_and_revised() {
    on_both(|e| {
        e.bases.put_page("pages/A.md", "x\n");
        let alt = Some("alternative");
        let default = Some(e.wiki.default_view.as_str());
        let page = || change("pages/A.md", Some("y\n"));
        let policy = || change("governance/policy.yaml", Some("entry: none\n"));
        let constitution = || change("governance/constitution.yaml", Some("entry: none\n"));
        let removal = || change("governance/stale/x.txt", None);
        let make = |view, files, sent| {
            let who = &e.author.principal;
            if sent {
                e.service
                    .create_and_submit(who, &e.wiki, view, proposal(files, vec![]))
            } else {
                e.service
                    .create(who, &e.wiki, view, proposal(files, vec![]))
            }
            .map(|_| ())
        };
        let named = [
            (policy as fn() -> FileChange, Some(GovernanceFile::Policy)),
            (constitution, Some(GovernanceFile::Constitution)),
            // A removal below `governance/` is the rules' place too, and is not one of the two files.
            (removal, None),
        ];
        for (file, which) in named {
            for sent in [false, true] {
                // Drafted, and made already sent: refused in another view...
                assert_eq!(
                    make(alt, vec![file()], sent),
                    outside(which),
                    "created in another view (sent: {sent})"
                );
                // ...and accepted in the default view, spelt or left out (the control).
                assert_eq!(
                    make(default, vec![file()], sent),
                    Ok(()),
                    "default (sent: {sent})"
                );
                assert_eq!(
                    make(None, vec![file()], sent),
                    Ok(()),
                    "unspelt (sent: {sent})"
                );
            }
        }
        // A page in another view is as it was, drafted and sent.
        assert_eq!(make(alt, vec![page()], false), Ok(()));
        assert_eq!(make(alt, vec![page()], true), Ok(()));
        // The syntactic refusals still come first, by their own words.
        assert_eq!(
            make(alt, vec![page(), policy()], false),
            invalid(Invalid::GovernanceMixed)
        );
        assert_eq!(
            make(alt, vec![change("governance/x.md", Some("x\n"))], false),
            invalid(Invalid::GovernancePath)
        );

        // A draft in another view is saved with a governance file: refused.
        let who = &e.author.principal;
        let draft = e
            .service
            .create(who, &e.wiki, alt, proposal(vec![page()], vec![]))
            .expect("a draft in another view");
        assert_eq!(
            e.service
                .save_draft(who, &e.wiki, &draft.id, proposal(vec![policy()], vec![]))
                .map(|_| ()),
            outside(Some(GovernanceFile::Policy)),
            "a draft saved"
        );
        // Sent: a draft that holds a governance file all the same (written before the rule, or by another way) is refused when
        // it is sent.
        e.store
            .save_draft(
                &draft.id,
                "A change",
                &[],
                &RevisionContent {
                    base: e.bases.current(),
                    files: vec![policy()],
                    renames: vec![],
                    minor: false,
                    automated: false,
                },
                0,
            )
            .expect("the working copy is written");
        assert_eq!(
            e.service.submit(who, &e.wiki, &draft.id).map(|_| ()),
            outside(Some(GovernanceFile::Policy)),
            "a draft sent"
        );
        // Revised: a proposal held for review in another view is revised to name a governance file: refused, no revision made.
        let held = e
            .service
            .create_and_submit(who, &e.wiki, alt, proposal(vec![page()], vec![]))
            .expect("held in another view");
        assert_eq!(
            e.service
                .revise(
                    who,
                    &e.wiki,
                    &held.id,
                    proposal(vec![constitution()], vec![])
                )
                .map(|_| ()),
            outside(Some(GovernanceFile::Constitution)),
            "a revision"
        );
        assert_eq!(
            e.service
                .revisions(who, &e.wiki, &held.id)
                .expect("revisions")
                .len(),
            1
        );
        // In the default view the same revision is as it was.
        let own = e
            .service
            .create_and_submit(who, &e.wiki, None, proposal(vec![page()], vec![]))
            .expect("held");
        assert!(
            e.service
                .revise(
                    who,
                    &e.wiki,
                    &own.id,
                    proposal(vec![constitution()], vec![])
                )
                .is_ok()
        );
    });
}

// ---------------------------------------------------------------------------------------------------- RFC 006 D-10

mod unreadable {
    use super::*;
    use crate::knowledge::{Claim, ClaimId, Lifecycle, claim_path};

    fn broken() -> String {
        claim_path(&ClaimId::parse("01930000-0000-7000-8000-0000000000aa").expect("an id"))
    }

    /// A claim file that says it is retired, and why, in the place of the unreadable one.
    fn retired() -> String {
        let mut claim =
            Claim::new(ClaimId::parse("01930000-0000-7000-8000-0000000000aa").expect("an id"));
        claim.lifecycle = Lifecycle::Retired;
        claim.retired_reason = Some("Nothing readable was left.".to_owned());
        claim.to_yaml()
    }

    fn send(e: &Env, who: &Actor, files: Vec<FileChange>) -> Result<(), ProposalError> {
        e.service
            .create_and_submit(&who.principal, &e.wiki, None, proposal(files, vec![]))
            .map(|_| ())
    }

    #[test]
    fn a_file_the_base_cannot_read_is_replaced_or_taken_away_by_the_moderate_rung_alone() {
        on_both(|e| {
            e.bases
                .put_page(&broken(), "kind: observation\nsecret: words\n");
            let replace = || vec![change(&broken(), Some(&retired()))];
            let take_away = || vec![change(&broken(), None)];
            // Someone who only proposes, and someone who only reads, are refused as they are for any act they may not do.
            for who in [&e.author, &e.observer] {
                assert_eq!(send(e, who, replace()), Err(ProposalError::NotAllowed));
                assert_eq!(send(e, who, take_away()), Err(ProposalError::NotAllowed));
            }
            // The rung that moderates may, and its proposal is an ordinary one, judged by the acceptance as any is.
            assert_eq!(send(e, &e.maintainer, replace()), Ok(()));
            assert_eq!(send(e, &e.admin, take_away()), Ok(()));
        });
    }

    #[test]
    fn a_file_the_base_can_read_is_no_business_of_that_rung() {
        on_both(|e| {
            // The base has the file and the layer reads it: a retirement by curation is anyone's who may propose.
            let mut claim =
                Claim::new(ClaimId::parse("01930000-0000-7000-8000-0000000000aa").expect("an id"));
            claim.lifecycle = Lifecycle::Proposed;
            e.bases.put_page(&broken(), &claim.to_yaml());
            assert_eq!(
                send(e, &e.author, vec![change(&broken(), Some(&retired()))]),
                Ok(())
            );
        });
    }
}

// ---------------------------------------------------------------------------------------------------- W-5

const GH: &str = "gh: https://github.com/org/repo/wiki/{title}\n";

fn path_of(title: &str) -> String {
    inklkunn_markup::path::title_to_path(title).expect("a path")
}

fn namespace_taken(result: Result<(), ProposalError>) -> (String, String) {
    match result {
        Err(ProposalError::NamespaceMapped(taken)) => {
            (taken.prefix().to_owned(), taken.host().to_owned())
        }
        other => panic!("not refused as a mapped namespace: {other:?}"),
    }
}

#[test]
fn a_new_page_whose_namespace_is_a_mapped_prefix_is_refused_naming_the_prefix_and_where_it_leads() {
    on_both(|e| {
        e.bases.put_interwiki(GH);
        // The directory and the colon, in any case: both ways a title has a namespace.
        for title in [
            "GH:Notes",
            "gh:Notes",
            "Gh/Notes",
            "gh/Deep/Notes",
            "GH:Notes/Sub",
        ] {
            let path = path_of(title);
            assert_eq!(
                namespace_taken(create(
                    e,
                    &e.author,
                    proposal(vec![change(&path, Some("x\n"))], vec![])
                )),
                ("gh".to_owned(), "github.com".to_owned()),
                "{title}"
            );
        }
        // Titles that only look like it: another prefix, a longer word, no namespace at all.
        for title in [
            "Notes",
            "GHost:Notes",
            "github/Notes",
            "Gh Notes",
            "Help:gh",
        ] {
            let path = path_of(title);
            assert_eq!(
                create(
                    e,
                    &e.author,
                    proposal(vec![change(&path, Some("x\n"))], vec![])
                ),
                Ok(()),
                "{title}"
            );
        }
    });
}

#[test]
fn a_page_moved_into_a_mapped_namespace_is_refused_and_a_page_that_is_already_there_is_not_touched()
{
    on_both(|e| {
        e.bases.put_page("pages/Old.md", "old\n");
        // A page made before the map, in the namespace the map now takes.
        let legacy = path_of("GH:Legacy");
        e.bases.put_page(&legacy, "legacy\n");
        e.bases.put_interwiki(GH);
        let into = path_of("gh:Moved");
        assert_eq!(
            namespace_taken(create(
                e,
                &e.author,
                proposal(vec![], vec![rename("pages/Old.md", &into)])
            )),
            ("gh".to_owned(), "github.com".to_owned())
        );
        // The page that is there is edited, removed and moved away as before: reads are as they were, the map wins in the resolver.
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![change(&legacy, Some("edited\n"))], vec![])
            ),
            Ok(())
        );
        assert_eq!(
            create(e, &e.author, proposal(vec![change(&legacy, None)], vec![])),
            Ok(())
        );
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(vec![], vec![rename(&legacy, "pages/Elsewhere.md")])
            ),
            Ok(())
        );
    });
}

#[test]
fn the_rule_is_made_again_at_each_revision_and_when_the_draft_is_sent() {
    on_both(|e| {
        // A draft written while the wiki had no map, and a map that comes after it.
        let path = path_of("gh:Notes");
        let draft = e
            .service
            .create(
                &e.author.principal,
                &e.wiki,
                None,
                proposal(vec![change(&path, Some("x\n"))], vec![]),
            )
            .expect("a draft before the map");
        e.bases.put_interwiki(GH);
        let sent = e.service.submit(&e.author.principal, &e.wiki, &draft.id);
        assert!(
            matches!(sent, Err(ProposalError::NamespaceMapped(_))),
            "{sent:?}"
        );
        // A proposal that was sound is revised into the namespace.
        let fine = e
            .service
            .create_and_submit(
                &e.author.principal,
                &e.wiki,
                None,
                proposal(vec![change(&path_of("Fine"), Some("x\n"))], vec![]),
            )
            .expect("a sound proposal");
        let revised = e.service.revise(
            &e.author.principal,
            &e.wiki,
            &fine.id,
            proposal(vec![change(&path, Some("x\n"))], vec![]),
        );
        assert!(
            matches!(revised, Err(ProposalError::NamespaceMapped(_))),
            "{revised:?}"
        );
    });
}

// ------------------------------------------------------------------------------------ attachments (RFC 011 D-6; handoff A-T4)

#[test]
fn a_file_is_removed_with_its_sidecar_and_nothing_else_under_attachments_is_proposed() {
    on_both(|e| {
        e.bases.put_page("pages/Home.md", "home\n");
        e.bases.put_page("attachments/tray.png", "png");
        e.bases
            .put_page("attachments/tray.png.meta.yaml", "license: CC0\n");
        e.bases.put_page("attachments/seed.png", "png");
        let removal = |files: Vec<FileChange>| create(e, &e.author, proposal(files, vec![]));
        // The file and its sidecar: accepted (a file with no sidecar at the base goes alone).
        assert_eq!(
            removal(vec![
                change("attachments/tray.png", None),
                change("attachments/tray.png.meta.yaml", None)
            ]),
            Ok(())
        );
        assert_eq!(
            removal(vec![change("attachments/seed.png", None)]),
            Ok(()),
            "a file with no sidecar"
        );
        // A sidecar alone, a file without the sidecar it has, a write, a rename, a name no file has: **each says what is wrong in its own
        // refusal** (N-7), never the generic one.
        for (files, refusal, why) in [
            (
                vec![change("attachments/tray.png.meta.yaml", None)],
                Invalid::AttachmentSidecarAlone,
                "a sidecar alone",
            ),
            (
                vec![change("attachments/tray.png", None)],
                Invalid::AttachmentSidecarLeft,
                "a file without the sidecar the base has",
            ),
            (
                vec![
                    change("attachments/tray.png", Some("new")),
                    change("attachments/tray.png.meta.yaml", None),
                ],
                Invalid::AttachmentWrite,
                "a write",
            ),
            (
                vec![change("attachments/new.png", Some("x"))],
                Invalid::AttachmentWrite,
                "a write of a new file",
            ),
            (
                vec![change(
                    "attachments/new.png.meta.yaml",
                    Some("license: CC0\n"),
                )],
                Invalid::AttachmentWrite,
                "a write of a sidecar",
            ),
            (
                vec![change("attachments/caf\u{e9}.png", None)],
                Invalid::AttachmentName,
                "a name no file has",
            ),
            (
                vec![change("attachments/.meta.yaml", None)],
                Invalid::AttachmentName,
                "a sidecar of nothing",
            ),
        ] {
            assert_eq!(removal(files), invalid(refusal), "{why}");
        }
        // L-8: the removal of a file the base does not have (or whose sidecar it does not have) is refused when it is made, not left to the
        // acceptance to find nothing to do.
        assert_eq!(
            removal(vec![change("attachments/gone.png", None)]),
            invalid(Invalid::AttachmentNotThere),
            "a file the base does not have"
        );
        assert_eq!(
            removal(vec![
                change("attachments/seed.png", None),
                change("attachments/seed.png.meta.yaml", None)
            ]),
            invalid(Invalid::AttachmentNotThere),
            "a sidecar the base does not have"
        );
        // A rename of a file, either end.
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![],
                    vec![rename("attachments/tray.png", "pages/Tray.md")]
                )
            ),
            invalid(Invalid::PathOutsidePages)
        );
        // The same judgement when a draft is sent: a sidecar appeared since the draft was saved.
        e.bases.put_page("attachments/new.png", "png");
        let draft = e
            .service
            .create(
                &e.author.principal,
                &e.wiki,
                None,
                proposal(vec![change("attachments/new.png", None)], vec![]),
            )
            .unwrap();
        e.bases
            .put_page("attachments/new.png.meta.yaml", "license: CC0\n");
        assert_eq!(
            e.service
                .submit(&e.author.principal, &e.wiki, &draft.id)
                .map(|_| ()),
            invalid(Invalid::AttachmentSidecarLeft),
            "the sidecar appeared since the draft was saved"
        );
    });
}

#[test]
fn a_removal_beside_pages_is_one_ordinary_proposal() {
    on_both(|e| {
        e.bases.put_page("pages/Home.md", "home\n");
        e.bases.put_page("attachments/tray.png", "png");
        assert_eq!(
            create(
                e,
                &e.author,
                proposal(
                    vec![
                        change("pages/Home.md", Some("home, without the tray\n")),
                        change("attachments/tray.png", None)
                    ],
                    vec![]
                )
            ),
            Ok(())
        );
    });
}
