//! Accept (RFC 004 D-4, D-12; handoff 004 T4b): the form posts the revision it shows, the acceptor is asked
//! only after the checks that precede it, every answer of the acceptance is a page in the words of D-12 (in
//! both languages), what is for the operator goes to the log and not to the page, and the overlaps an
//! acceptance recorded are shown side by side where the proposal needs a revision. The acceptor is a double
//! that answers what it is told; the real one is tested against the repository in `inklkunn-core`.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::http::StatusCode;
use inklkunn_core::acceptance::{Reconciled, words};
use inklkunn_core::governance::{
    Fault, GovernanceFile, ReadFault, Refusal as GovernanceRefusal, Require, Target,
};
use inklkunn_core::lease::{Busy, BusyWhy};
use inklkunn_core::proposal::{
    Invalid, ProposalEdit, ProposalError, QuotaLimit, QuotaRefusal, Reset,
};
use inklkunn_core::protection::{Lack, Notice};
use inklkunn_core::{AcceptFailure, Accepted, IdentityAuthority, Principal, Signed};
use inklkunn_store::{
    AcceptanceId, AccountId, ActStore, FileChange, OverlapRecord, OverlapText, ProposalId,
    ProposalState, RecoveryFlag, RecoveryReason, Role, StoreError, WikiRecord,
};
use inklkunn_web::{Acceptor, Services};

use super::{Cast, HOME, cast, propose, read};
use crate::common::{Answer, NOW, block_id, post_form, send_body};

type Answered = Result<Accepted, AcceptFailure>;

/// An acceptor that answers what it was told and keeps every call.
struct Scripted {
    answer: Mutex<Option<Answered>>,
    calls: Mutex<Vec<(Option<AccountId>, ProposalId, u32)>>,
}

impl Acceptor for Scripted {
    fn accept(
        &self,
        principal: &Principal,
        _: &WikiRecord,
        id: &ProposalId,
        revision: u32,
    ) -> Answered {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((principal.account_id().cloned(), id.clone(), revision));
        self.answer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .unwrap_or(Err(AcceptFailure::NotAllowed))
    }
}

impl Scripted {
    fn calls(&self) -> usize {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}

/// The wiki served by an acceptor that will answer `answer`.
fn serving(c: &mut Cast, answer: Answered) -> Arc<Scripted> {
    let double = Arc::new(Scripted {
        answer: Mutex::new(Some(answer)),
        calls: Mutex::new(Vec::new()),
    });
    c.w.services = Arc::new(Services {
        acceptor: Some(double.clone()),
        ..(*c.w.services).clone()
    });
    double
}

fn signed() -> Signed {
    Signed {
        acceptance: AcceptanceId::new(),
        block_id: block_id(2),
        patch_id: "a".repeat(64),
        reauthored: false,
        unconfirmed: None,
        seeds_left: false,
        ids_attached: 0,
        reconciliation: Reconciled::Clean,
        paths: vec!["pages/Home.md".to_owned()],
        notified: 0,
    }
}

fn failed(word: &'static str, detail: &str) -> AcceptFailure {
    AcceptFailure::Failed {
        acceptance: AcceptanceId::new(),
        word,
        detail: detail.to_owned(),
    }
}

/// Post an accept as `account` with this body and these headers.
async fn accept(
    c: &Cast,
    uri: &str,
    account: Option<&AccountId>,
    extra: &[(&str, &str)],
    body: &str,
) -> Answer {
    send_body(
        &c.w,
        "POST",
        &format!("{uri}/accept"),
        account,
        extra,
        body.to_owned(),
    )
    .await
}

/// The hidden field of the accept form (not of the decision form, which carries one too).
/// It carries the session's token first, as every form of a signed-in person does (P6).
const ACCEPT_FORM_REVISION: &str = "/accept\"><input type=\"hidden\" name=\"csrf\" value=\"test-session-token\"><input type=\"hidden\" name=\"revision\" value=\"1\">";

const SAME_SITE: &[(&str, &str)] = &[("sec-fetch-site", "same-origin")];
const JAPANESE: &[(&str, &str)] = &[
    ("sec-fetch-site", "same-origin"),
    ("cookie", "inklkunn_lang=ja"),
];

fn id_of(uri: &str) -> ProposalId {
    ProposalId::parse(uri.rsplit('/').next().unwrap()).unwrap()
}

fn queue_refusal() -> QuotaRefusal {
    QuotaRefusal {
        limit: QuotaLimit::AcceptanceQueue,
        allowed: 64,
        current: 64,
        asked: 1,
        reset: Reset::WhenTheQueueMoves,
    }
}

fn flag() -> RecoveryFlag {
    RecoveryFlag {
        wiki: inklkunn_store::WikiId::new(),
        reason: RecoveryReason::Queued,
        act: None,
        since: NOW,
    }
}

#[tokio::test]
async fn the_accept_form_posts_the_revision_it_shows_and_says_nothing_of_unavailability_when_accepting_is_served()
 {
    let mut c = cast();
    let p = propose(&c, &c.contributor, "Improve").await;
    // Without an acceptor the button is there and says so.
    let page = read(&c, &p, Some(&c.maintainer)).await.body();
    assert!(page.contains("Accepting is not available on this server."));
    assert!(
        page.contains(ACCEPT_FORM_REVISION),
        "the form carries the revision it shows: {page}"
    );
    let double = serving(&mut c, Err(AcceptFailure::NotAllowed));
    let page = read(&c, &p, Some(&c.maintainer)).await.body();
    assert!(page.contains(">Accept</button>"), "{page}");
    assert!(!page.contains("Accepting is not available"), "{page}");
    assert!(page.contains(ACCEPT_FORM_REVISION), "{page}");
    assert_eq!(double.calls(), 0, "reading a page accepts nothing");
}

#[tokio::test]
async fn the_acceptor_is_asked_as_the_visitor_for_the_proposal_and_the_revision_the_form_names() {
    let mut c = cast();
    let p = propose(&c, &c.contributor, "Improve").await;
    let double = serving(&mut c, Ok(Accepted::Signed(signed())));
    let a = accept(&c, &p, Some(&c.maintainer), SAME_SITE, "revision=1").await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    let calls = double.calls.lock().unwrap().clone();
    assert_eq!(calls, vec![(Some(c.maintainer.clone()), id_of(&p), 1)]);
    // A revision the form names is asked for as it is: the acceptance, not the page, decides it is stale.
    let double = serving(
        &mut c,
        Err(AcceptFailure::Proposal(ProposalError::StaleRevision {
            latest: 3,
        })),
    );
    let a = accept(&c, &p, Some(&c.maintainer), SAME_SITE, "revision=2").await;
    assert_eq!(a.status, StatusCode::CONFLICT);
    let body = a.body();
    assert!(
        body.contains("This proposal has a newer revision, number 3."),
        "{body}"
    );
    assert_eq!(double.calls.lock().unwrap().first().unwrap().2, 2);
}

#[tokio::test]
async fn a_missing_or_unreadable_revision_is_a_refusal_in_words_and_asks_nobody() {
    let mut c = cast();
    let p = propose(&c, &c.contributor, "Improve").await;
    let double = serving(&mut c, Ok(Accepted::Signed(signed())));
    for body in [
        "",
        "revision=",
        "revision=abc",
        "revision=-1",
        "revision=99999999999",
        "other=1",
    ] {
        let a = accept(&c, &p, Some(&c.maintainer), SAME_SITE, body).await;
        assert_eq!(a.status, StatusCode::UNPROCESSABLE_ENTITY, "{body:?}");
        let page = a.body();
        assert!(
            page.contains("The form was not complete. Open it again from the page and try again."),
            "{body:?}: {page}"
        );
        assert!(page.contains("Back to the proposal"), "{page}");
    }
    assert_eq!(double.calls(), 0);
    // And the same in Japanese.
    let a = accept(&c, &p, Some(&c.maintainer), JAPANESE, "").await;
    assert_eq!(a.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(a.body().contains("フォームの内容が不完全でした"));
}

#[tokio::test]
async fn nothing_runs_for_a_visitor_who_may_not_accept_a_form_from_elsewhere_or_a_proposal_that_is_not_there()
 {
    let mut c = cast();
    let p = propose(&c, &c.contributor, "Improve").await;
    let double = serving(&mut c, Ok(Accepted::Signed(signed())));
    // A contributor and an observer may read it and may not accept it.
    for who in [&c.contributor, &c.other, &c.observer, &c.reviewer] {
        let a = accept(&c, &p, Some(who), SAME_SITE, "revision=1").await;
        assert_eq!(a.status, StatusCode::FORBIDDEN, "{who}");
        assert!(a.body().contains("<h1>Not allowed</h1>"));
    }
    // Not signed in: told that an account is needed.
    let a = accept(&c, &p, None, SAME_SITE, "revision=1").await;
    assert!(a.body().contains("Proposing needs an account"));
    // A form from another site is refused before the wiki is looked up.
    for headers in [
        &[("sec-fetch-site", "cross-site")][..],
        &[("sec-fetch-site", "same-site")][..],
        &[("origin", "http://evil.example")][..],
    ] {
        let a = accept(&c, &p, Some(&c.maintainer), headers, "revision=1").await;
        assert_eq!(a.status, StatusCode::FORBIDDEN, "{headers:?}");
        assert!(
            a.body().contains("The form was not accepted"),
            "{}",
            a.body()
        );
    }
    // No such proposal: the generic page.
    let nowhere = "/handbook/-/proposals/019a0000-0000-7000-8000-00000000dddd";
    let a = accept(&c, nowhere, Some(&c.maintainer), SAME_SITE, "revision=1").await;
    assert_eq!(a.status, StatusCode::NOT_FOUND);
    let a = accept(
        &c,
        "/nowhere/-/proposals/x",
        Some(&c.maintainer),
        SAME_SITE,
        "revision=1",
    )
    .await;
    assert_eq!(a.status, StatusCode::NOT_FOUND);
    assert_eq!(double.calls(), 0, "none of them reached the acceptor");
    assert_eq!(
        c.w.services
            .proposals
            .get(
                &Principal::session(&IdentityAuthority::for_tests(), c.maintainer.clone()),
                &c.w.wiki,
                &id_of(&p)
            )
            .unwrap()
            .state,
        ProposalState::HeldForReview
    );
}

#[tokio::test]
async fn a_proposal_the_acceptance_cannot_find_looks_exactly_like_one_the_visitor_may_not_accept() {
    let mut c = cast();
    let p = propose(&c, &c.contributor, "Improve").await;
    serving(&mut c, Err(AcceptFailure::NotFound));
    let missing = accept(&c, &p, Some(&c.maintainer), SAME_SITE, "revision=1").await;
    serving(&mut c, Err(AcceptFailure::NotAllowed));
    let refused = accept(&c, &p, Some(&c.maintainer), SAME_SITE, "revision=1").await;
    assert_eq!(missing.status, StatusCode::FORBIDDEN);
    assert_eq!(missing.status, refused.status);
    assert_eq!(missing.body(), refused.body());
}

/// One answer of the acceptance, the status it comes to, and the words of its page in each language.
struct Case {
    name: &'static str,
    answer: fn() -> Answered,
    status: StatusCode,
    english: &'static [&'static str],
    japanese: &'static [&'static str],
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "signed",
            answer: || Ok(Accepted::Signed(signed())),
            status: StatusCode::OK,
            english: &[
                "<h1>Signed into the history</h1>",
                "The proposal is part of the history now.",
            ],
            japanese: &[
                "<h1>署名して履歴に記録済み</h1>",
                "提案は履歴に取り込まれました。",
            ],
        },
        Case {
            name: "already signed (a retry finds the record)",
            answer: || {
                Ok(Accepted::AlreadySigned {
                    acceptance: AcceptanceId::new(),
                    block_id: block_id(2),
                    patch_id: "a".repeat(64),
                })
            },
            status: StatusCode::OK,
            english: &["<h1>Signed into the history</h1>"],
            japanese: &["<h1>署名して履歴に記録済み</h1>"],
        },
        Case {
            name: "overlap",
            answer: || Err(AcceptFailure::Overlap { overlaps: 2 }),
            status: StatusCode::CONFLICT,
            english: &[
                "<h1>Stopped: changes overlap</h1>",
                "both texts are shown on the proposal",
            ],
            japanese: &["<h1>停止: 変更が重なっています</h1>"],
        },
        Case {
            name: "not allowed",
            answer: || Err(AcceptFailure::NotAllowed),
            status: StatusCode::FORBIDDEN,
            english: &["<h1>Not allowed</h1>"],
            japanese: &["<h1>許可されていません</h1>"],
        },
        Case {
            name: "no such proposal (the page is the one of a visitor who may not accept)",
            answer: || Err(AcceptFailure::NotFound),
            status: StatusCode::FORBIDDEN,
            english: &["<h1>Not allowed</h1>"],
            japanese: &["<h1>許可されていません</h1>"],
        },
        Case {
            name: "the wiki's key records are missing (RFC 012 D-6)",
            answer: || Err(AcceptFailure::KeysMissing),
            status: StatusCode::SERVICE_UNAVAILABLE,
            english: &[
                "<h1>This wiki cannot take changes until the person who runs it restores its keys</h1>",
                "Nothing was changed. Tell the person who runs this wiki.",
            ],
            japanese: &[
                "<h1>この Wiki は、運営している人が鍵を復元するまで、変更を受け付けられません</h1>",
                "何も変更していません。この Wiki を運営している人にお知らせください。",
            ],
        },
        Case {
            name: "the proposal's view was closed outside the wiki (M0-8)",
            answer: || {
                Err(AcceptFailure::ViewClosed {
                    view: "heads/side".to_owned(),
                    whole_wiki: false,
                })
            },
            status: StatusCode::CONFLICT,
            english: &[
                "<h1>Not signed: this view was closed outside the wiki</h1>",
                "This view was closed outside the wiki, so no more changes can be signed into it.",
            ],
            japanese: &[
                "<h1>署名されませんでした: このビューは Wiki を通さずに閉じられています</h1>",
                "このビューは Wiki を通さずに閉じられたため、これ以上の変更に署名することはできません。",
            ],
        },
        Case {
            name: "the wiki's default view was closed outside the wiki (M0-8)",
            answer: || {
                Err(AcceptFailure::ViewClosed {
                    view: "heads/main".to_owned(),
                    whole_wiki: true,
                })
            },
            status: StatusCode::SERVICE_UNAVAILABLE,
            english: &[
                "<h1>Not signed: this wiki&#39;s history cannot take changes now</h1>",
                "The history was changed outside the wiki, so nothing new can be signed into it until the person who runs this wiki repairs it.",
                "Tell that person; once it is repaired, accept the proposal again.",
            ],
            japanese: &[
                "<h1>署名されませんでした: この Wiki の履歴は現在、変更を受け付けられません</h1>",
                "この Wiki の履歴が Wiki を通さずに変更されたため、運営している人が修復するまで、",
                "修復されたら、もう一度この提案を受け入れてください。",
            ],
        },
        Case {
            name: "busy with a depth",
            answer: || {
                Err(AcceptFailure::Busy(Busy {
                    depth: 2,
                    estimate: Duration::from_secs(45),
                    why: BusyWhy::Waited,
                }))
            },
            status: StatusCode::SERVICE_UNAVAILABLE,
            english: &[
                "<h1>The wiki is busy</h1>",
                "2 acceptances are waiting ahead of yours.",
            ],
            japanese: &[
                "<h1>Wiki は混み合っています</h1>",
                "あなたの前に 2 件の受け入れが待っています。",
            ],
        },
        Case {
            name: "refused by a named limit",
            answer: || Err(AcceptFailure::Refused(queue_refusal())),
            status: StatusCode::TOO_MANY_REQUESTS,
            english: &["<h1>Refused</h1>", "too many acceptances waiting"],
            japanese: &["<h1>拒否されました</h1>", "待機中の受け入れが多すぎます"],
        },
        Case {
            name: "needs recovery",
            answer: || Err(AcceptFailure::NeedsRecovery(flag())),
            status: StatusCode::SERVICE_UNAVAILABLE,
            english: &["<h1>The wiki needs recovery</h1>"],
            japanese: &["<h1>Wiki の復旧が必要です</h1>"],
        },
        Case {
            name: "incomplete",
            answer: || {
                Err(AcceptFailure::Incomplete {
                    acceptance: AcceptanceId::new(),
                    reason: RecoveryReason::WorktreeDirty,
                    flagged: true,
                    detail: "prikk said /srv/wikis/x/worktree is dirty".to_owned(),
                })
            },
            status: StatusCode::SERVICE_UNAVAILABLE,
            english: &["<h1>The wiki needs recovery</h1>"],
            japanese: &["<h1>Wiki の復旧が必要です</h1>"],
        },
        Case {
            name: "in progress",
            answer: || {
                Err(AcceptFailure::InProgress {
                    acceptance: AcceptanceId::new(),
                })
            },
            status: StatusCode::SERVICE_UNAVAILABLE,
            english: &["<h1>This revision is being signed</h1>"],
            japanese: &["<h1>この修正版は署名の最中です</h1>"],
        },
        Case {
            name: "the rules of the wiki: a governance file is not acceptable",
            answer: || {
                Err(AcceptFailure::GovernanceInvalid(vec![Fault {
                    line: Some(4),
                    ..Fault::at(
                        GovernanceFile::Policy,
                        GovernanceRefusal::UnknownKey,
                        "rungs",
                    )
                }]))
            },
            status: StatusCode::UNPROCESSABLE_ENTITY,
            english: &[
                "<h1>Not signed: a change to the rules of this wiki is not acceptable</h1>",
                "governance/policy.yaml, line 4: The file has a key that the rules of a wiki do not have.",
                "Nothing was changed, and the proposal is still held for review.",
            ],
            japanese: &[
                "<h1>署名されませんでした: この Wiki のルールの変更を受け付けられません</h1>",
                "governance/policy.yaml の 4 行目: Wiki のルールにはない項目が書かれています。",
                "何も変更しておらず、提案はレビュー待ちで保持されたままです。",
            ],
        },
        Case {
            name: "the rules of the wiki: the interwiki map is not acceptable",
            answer: || {
                Err(AcceptFailure::GovernanceInvalid(vec![
                    Fault {
                        line: Some(2),
                        ..Fault::at(
                            GovernanceFile::Interwiki,
                            GovernanceRefusal::TemplateUserInfo,
                            "template",
                        )
                    },
                    Fault {
                        line: Some(3),
                        ..Fault::at(
                            GovernanceFile::Interwiki,
                            GovernanceRefusal::PrefixIsNamespace,
                            "prefix",
                        )
                    },
                ]))
            },
            status: StatusCode::UNPROCESSABLE_ENTITY,
            english: &[
                "governance/interwiki.yaml, line 2: An address template of the interwiki map names a user (user@host), which a link may not carry.",
                "governance/interwiki.yaml, line 3: A prefix of the interwiki map is how the titles of some pages of this wiki begin (such as Help/ or Help:), so a link with it could mean two things.",
                "Nothing was changed, and the proposal is still held for review.",
            ],
            japanese: &[
                "governance/interwiki.yaml の 2 行目: Wiki 間リンクの対応表のアドレスのテンプレートに、ユーザー名（user@host）があります。リンクには含められません。",
                "governance/interwiki.yaml の 3 行目: Wiki 間リンクの対応表の接頭辞が、この Wiki の一部のページのタイトルの先頭（Help/ や Help: など）と同じです。",
                "何も変更しておらず、提案はレビュー待ちで保持されたままです。",
            ],
        },
        Case {
            name: "the rules of the wiki: the constitution asks a higher role",
            answer: || Err(AcceptFailure::GovernanceRung(Role::Admin)),
            status: StatusCode::FORBIDDEN,
            english: &[
                "<h1>Not signed: this change to the rules of this wiki needs a higher role</h1>",
                "a change to them is accepted by an admin of the wiki",
            ],
            japanese: &[
                "<h1>署名されませんでした: この Wiki のルールの変更には、より上の役割が必要です</h1>",
                "ルールの変更を受け入れられるのは、この Wiki の管理者です",
            ],
        },
        Case {
            name: "the rules of the wiki: more approvals are asked for",
            answer: || Err(AcceptFailure::ApprovalsMissing { needed: 2, have: 1 }),
            status: StatusCode::CONFLICT,
            english: &[
                "<h1>Not signed: it needs more approvals</h1>",
                "ask for 2 approvals of the latest revision from people other than the proposer who can review, and it has 1.",
            ],
            japanese: &[
                "<h1>署名されませんでした: 承認がまだ足りません</h1>",
                "最新の修正版への承認が 2 件必要です。現在は 1 件です。",
            ],
        },
        Case {
            name: "the summary of the latest revision is hidden by moderation",
            answer: || Err(AcceptFailure::SummaryHidden),
            status: StatusCode::CONFLICT,
            english: &[
                "<h1>Not signed: its summary is hidden</h1>",
                "The summary of this proposal is hidden; the proposer revises it first. Nothing was changed, and the proposal is still held for review.",
            ],
            japanese: &[
                "<h1>署名されませんでした: 概要が非表示です</h1>",
                "この提案の概要は非表示になっています。まず提案者が修正版を出してください。",
            ],
        },
        Case {
            name: "a protection of a page the change touches asks a higher role",
            answer: || {
                Err(AcceptFailure::Protected {
                    notices: vec![
                        Notice::temporary(
                            Target::Path("Home".to_owned()),
                            Require::Rung(Role::Admin),
                            "Only the admin, this week.",
                            1_700_086_400,
                        ),
                        Notice::standing(
                            Target::Namespace("Policies".to_owned()),
                            Require::Review,
                            "Rules are read first.",
                        ),
                    ],
                    lack: Lack::Rung(Role::Admin),
                })
            },
            status: StatusCode::FORBIDDEN,
            english: &[
                "<h1>Not signed: a protection holds it</h1>",
                "is accepted only by admin or a higher role. Nothing was changed, and the proposal is still held for review.",
                "Temporarily, until 2023-11-15 22:13 UTC",
                "On the page Home.",
                "Reason: Only the admin, this week.",
                "By this wiki&#39;s rules",
                "On the pages under Policies/ (not the page Policies).",
                "A change here is accepted only after someone other than the proposer has approved it.",
                "Reason: Rules are read first.",
            ],
            japanese: &[
                "<h1>署名されませんでした: 保護により保留されています</h1>",
                "受け入れられるのは 管理者 の役割か、それより上の役割の人だけです。何も変更しておらず、提案はレビュー待ちで保持されたままです。",
                "2023-11-15 22:13 UTC までの一時的な保護",
                "ページ Home が対象です。",
                "理由: Only the admin, this week.",
                "この Wiki のルールによる保護",
                "Policies/ の下にあるページが対象です（ページ Policies 自体は含みません）。",
                "理由: Rules are read first.",
            ],
        },
        Case {
            name: "a protection of a page the change touches asks an approval first",
            answer: || {
                Err(AcceptFailure::Protected {
                    notices: vec![Notice::standing(
                        Target::Path("Home".to_owned()),
                        Require::Review,
                        "The front page is looked at twice.",
                    )],
                    lack: Lack::Review,
                })
            },
            status: StatusCode::FORBIDDEN,
            english: &[
                "<h1>Not signed: a protection holds it</h1>",
                "asks first for an approval from someone other than the proposer. Nothing was changed",
                "Reason: The front page is looked at twice.",
            ],
            japanese: &[
                "先に提案者以外の人の承認が必要です。何も変更しておらず",
                "理由: The front page is looked at twice.",
            ],
        },
        Case {
            name: "the rules of the wiki: a change to them is proposed on its own",
            answer: || {
                Err(AcceptFailure::Proposal(ProposalError::Invalid(
                    Invalid::GovernanceMixed,
                )))
            },
            status: StatusCode::UNPROCESSABLE_ENTITY,
            english: &[
                "A change to the rules of this wiki is proposed on its own: a proposal that changes constitution.yaml, policy.yaml or interwiki.yaml cannot change a page or anything else.",
            ],
            japanese: &[
                "この Wiki のルールの変更は、それだけで提案します。constitution.yaml、policy.yaml、interwiki.yaml を変更する提案では、ページなどほかのものを変更できません。",
            ],
        },
        Case {
            name: "a file shown or linked by too many pages to check their protections (S-2)",
            answer: || {
                Err(AcceptFailure::Proposal(ProposalError::Invalid(
                    Invalid::AttachmentOnTooManyPages,
                )))
            },
            status: StatusCode::UNPROCESSABLE_ENTITY,
            english: &[
                "This file is shown or linked on 500 or more pages. That is too many to check their protections, so its removal cannot be accepted.",
            ],
            japanese: &[
                "このファイルは 500 件以上のページで表示またはリンクされています。それらのページの保護を確認しきれないため、このファイルの削除は受け入れられません。",
            ],
        },
        Case {
            name: "the rules of the wiki cannot be read",
            answer: || {
                Err(AcceptFailure::RulesUnreadable(ReadFault::from_stored(
                    GovernanceFile::Constitution,
                    Some(2),
                    GovernanceRefusal::WrongShape,
                )))
            },
            status: StatusCode::SERVICE_UNAVAILABLE,
            english: &[
                "<h1>Not changed: the rules of this wiki cannot be read</h1>",
                "governance/constitution.yaml, line 2: The file is not in the form the rules of a wiki are written in",
                "Nothing in this wiki can be changed until the rules are repaired. It can still be read.",
            ],
            japanese: &[
                "<h1>変更できませんでした: この Wiki のルールを読めません</h1>",
                "governance/constitution.yaml の 2 行目: ファイルが、Wiki のルールの書き方になっていない",
                "ルールが直るまで、この Wiki では何も変更できません。読むことはできます。",
            ],
        },
        Case {
            name: "the rules of the wiki cannot be read: something stands where the file belongs, and the page names it and the repair",
            answer: || {
                Err(AcceptFailure::RulesUnreadable(
                    ReadFault::from_stored(
                        GovernanceFile::Policy,
                        None,
                        GovernanceRefusal::NotAFile,
                    )
                    .with_found(
                        vec![
                            "governance/policy.yaml/inner.txt".to_owned(),
                            "governance/policy.yaml/sub/deeper.txt".to_owned(),
                            "governance/policy.yaml/evil\u{202e}name.txt".to_owned(),
                        ],
                        0,
                    ),
                ))
            },
            status: StatusCode::SERVICE_UNAVAILABLE,
            english: &[
                "governance/policy.yaml: Where this file belongs there is something that is not an ordinary file.",
                "These stand where the file belongs: governance/policy.yaml/inner.txt, governance/policy.yaml/sub/deeper.txt, governance/policy.yaml/evil?name.txt. An admin of the wiki repairs the rules by proposing a change that removes these and writes the file.",
                "Nothing in this wiki can be changed until the rules are repaired.",
            ],
            japanese: &[
                "このファイルがあるべき場所に、次のものがあります: governance/policy.yaml/inner.txt, governance/policy.yaml/sub/deeper.txt, governance/policy.yaml/evil?name.txt。この Wiki の管理者が、これらを削除してファイルを書く変更を提案すると、ルールを直せます。",
            ],
        },
        Case {
            name: "the rules of the wiki cannot be read: more than the page lists stands there, and it says how many more",
            answer: || {
                let found: Vec<String> = (0..50)
                    .map(|n| format!("governance/policy.yaml/f{n:02}"))
                    .collect();
                // 57 were found: the loader keeps the first 50 and counts the rest.
                Err(AcceptFailure::RulesUnreadable(
                    ReadFault::from_stored(
                        GovernanceFile::Policy,
                        None,
                        GovernanceRefusal::NotAFile,
                    )
                    .with_found(found, 7),
                ))
            },
            status: StatusCode::SERVICE_UNAVAILABLE,
            english: &[
                "governance/policy.yaml/f48, governance/policy.yaml/f49, and 7 more. An admin of the wiki repairs the rules",
            ],
            japanese: &["governance/policy.yaml/f49, ほか 7 件。この Wiki の管理者が"],
        },
        Case {
            name: "nothing to change",
            answer: || Err(AcceptFailure::NothingToChange),
            status: StatusCode::CONFLICT,
            english: &["<h1>Nothing to change</h1>"],
            japanese: &["<h1>変更するものがありません</h1>"],
        },
        Case {
            name: "failed before the change: refused",
            answer: || {
                Err(failed(
                    words::REFUSED,
                    "prikk said: the patch does not apply",
                ))
            },
            status: StatusCode::UNPROCESSABLE_ENTITY,
            english: &[
                "<h1>Not signed: the history refused it</h1>",
                "Nothing was changed",
            ],
            japanese: &["<h1>署名されませんでした: 履歴が受け付けませんでした</h1>"],
        },
        Case {
            name: "failed before the change: too large",
            answer: || Err(failed(words::MEMORY_LIMIT, "ceiling 64 MiB exceeded")),
            status: StatusCode::PAYLOAD_TOO_LARGE,
            english: &["<h1>Too large to sign now</h1>"],
            japanese: &["<h1>大きすぎて今は署名できません</h1>"],
        },
        Case {
            name: "failed before the change: the signer was busy",
            answer: || Err(failed(words::BUSY, "the signer holds the lock")),
            status: StatusCode::SERVICE_UNAVAILABLE,
            english: &["<h1>The wiki is busy</h1>"],
            japanese: &["<h1>Wiki は混み合っています</h1>"],
        },
        Case {
            name: "failed before the change: a key retirement is not finished",
            answer: || {
                Err(failed(
                    words::RETIREMENT_UNFINISHED,
                    "a change to this wiki's keys is not finished; run `inklkunn wiki keys finish-retirement x`",
                ))
            },
            status: StatusCode::SERVICE_UNAVAILABLE,
            english: &[
                "<h1>Not signed: a change to this wiki&#39;s keys is not finished</h1>",
                "the person who runs this wiki",
                "the proposal is kept",
            ],
            japanese: &[
                "<h1>署名されませんでした: この Wiki の鍵の更新作業が完了していません</h1>",
                "提案はそのまま保たれています",
            ],
        },
        Case {
            name: "failed before the change: unavailable",
            answer: || Err(failed(words::UNAVAILABLE, "no route to the repository")),
            status: StatusCode::SERVICE_UNAVAILABLE,
            english: &["<h1>Could not be done now</h1>", "Nothing was changed."],
            japanese: &["<h1>今は実行できません</h1>"],
        },
        Case {
            name: "unavailable before anything was written",
            answer: || {
                Err(AcceptFailure::Unavailable(
                    "the lock file /srv/x/lock".to_owned(),
                ))
            },
            status: StatusCode::SERVICE_UNAVAILABLE,
            english: &["<h1>Could not be done now</h1>"],
            japanese: &["<h1>今は実行できません</h1>"],
        },
        Case {
            name: "the records failed",
            answer: || Err(AcceptFailure::Store(StoreError::NotFound)),
            status: StatusCode::INTERNAL_SERVER_ERROR,
            english: &[
                "<h1>The result is not certain</h1>",
                "read the history before you try again",
            ],
            japanese: &["<h1>結果は不明です</h1>"],
        },
        Case {
            name: "the person is restricted",
            answer: || Err(AcceptFailure::Restricted(crate::causes::restriction())),
            status: StatusCode::FORBIDDEN,
            english: &[
                "<h1>Not allowed</h1>",
                "You are restricted in this wiki: you can read it, and you cannot comment, propose or review until the restriction ends.",
                "The reason given: Too many edits in a day.",
                "The restriction ends on 2023-11-15 22:13 UTC.",
                "Set by a person holding maintainer, under the default rules.",
            ],
            japanese: &[
                "<h1>許可されていません</h1>",
                "この Wiki では制限を受けています。",
                "示された理由: Too many edits in a day.",
                "制限は 2023-11-15 22:13 UTC に終わります。",
                "メンテナー の人が設定しました。適用されたルール: 既定のルール。",
            ],
        },
        Case {
            name: "the author of a proposal that replaces a file nobody can read is restricted",
            answer: || Err(AcceptFailure::AuthorNotAllowed { restricted: true }),
            status: StatusCode::FORBIDDEN,
            english: &[
                "<h1>Not allowed</h1>",
                "which only someone who may moderate this wiki can propose, and its author is restricted for now. Nothing was changed, and the proposal is still held for review.",
            ],
            japanese: &[
                "<h1>許可されていません</h1>",
                "提案者はいま制限を受けています。何も変更しておらず、提案はレビュー待ちで保持されたままです。",
            ],
        },
        Case {
            name: "the author of a proposal that replaces a file nobody can read may not",
            answer: || Err(AcceptFailure::AuthorNotAllowed { restricted: false }),
            status: StatusCode::FORBIDDEN,
            english: &[
                "<h1>Not allowed</h1>",
                "which only someone who may moderate this wiki can propose, and its author no longer may. Nothing was changed, and the proposal is still held for review.",
            ],
            japanese: &[
                "<h1>許可されていません</h1>",
                "提案者はもうその役割を持っていません。何も変更しておらず、提案はレビュー待ちで保持されたままです。",
            ],
        },
        Case {
            name: "a knowledge file the change writes is not sound",
            answer: || {
                Err(AcceptFailure::KnowledgeInvalid(vec![
                    inklkunn_core::knowledge::check::Refusal::of(
                        "knowledge/stray.txt",
                        inklkunn_core::knowledge::Fault::whole(
                            inklkunn_core::knowledge::Rule::Path,
                        ),
                    ),
                ]))
            },
            status: StatusCode::UNPROCESSABLE_ENTITY,
            english: &[
                "<h1>Not signed: a claim or source file is not acceptable</h1>",
                "The file is not in knowledge/claims or knowledge/sources, or its name is not a well formed id followed by .yaml.",
                "Nothing was changed, and the proposal is still held for review. Correct the file and accept again.",
            ],
            japanese: &[
                "<h1>署名されませんでした: 主張または出典のファイルを受け付けられません</h1>",
                "ファイルが knowledge/claims にも knowledge/sources にもないか、ファイル名が「正しい形式の id + .yaml」になっていません。",
                "もう一度受け入れてください。",
            ],
        },
        Case {
            name: "the proposal's state does not allow it",
            answer: || {
                Err(AcceptFailure::Proposal(ProposalError::NotInThisState {
                    op: inklkunn_store::ProposalOp::Accept,
                    state: ProposalState::Declined,
                }))
            },
            status: StatusCode::CONFLICT,
            english: &["This proposal is Declined, so this cannot be done now."],
            japanese: &["この提案は「見送り済み」の状態なので、今はこの操作はできません。"],
        },
    ]
}

#[tokio::test]
async fn every_answer_of_the_acceptance_is_a_page_in_the_words_of_the_glossary_in_both_languages() {
    for case in cases() {
        for (lang, headers, words) in [
            ("English", SAME_SITE, case.english),
            ("Japanese", JAPANESE, case.japanese),
        ] {
            let mut c = cast();
            let p = propose(&c, &c.contributor, "Improve").await;
            serving(&mut c, (case.answer)());
            let a = accept(&c, &p, Some(&c.maintainer), headers, "revision=1").await;
            let body = a.body();
            assert_eq!(a.status, case.status, "{} ({lang}): {body}", case.name);
            for word in words {
                assert!(
                    body.contains(word),
                    "{} ({lang}) lacks {word}: {body}",
                    case.name
                );
            }
            // The way back is there, and nothing that is for the operator.
            assert!(
                body.contains(&format!("href=\"{p}\"")),
                "{}: {body}",
                case.name
            );
            for secret in [
                "prikk said",
                "/srv/",
                "ceiling",
                "no route",
                "the signer holds",
            ] {
                assert!(
                    !body.contains(secret),
                    "{} ({lang}) leaks {secret}",
                    case.name
                );
            }
        }
    }
}

#[test]
fn every_cause_of_a_refusal_has_a_case_that_names_it_on_the_page_in_both_languages() {
    // C-3g: each refusal names its cause. The causes are the closed list of `causes.rs` (it does not compile when a variant is
    // added to `AcceptFailure` and is not placed there), and each is held here by a case of `cases()` that says it in words, in
    // each language, as many times as the cause says more than one thing.
    use crate::causes::{ALL, Cause, cause_of, samples};
    let mut have: std::collections::BTreeMap<Cause, usize> = std::collections::BTreeMap::new();
    for case in cases() {
        assert!(
            !case.english.is_empty() && !case.japanese.is_empty(),
            "{}: a case with no words in a language holds nothing",
            case.name
        );
        // The Japanese is Japanese: some word of the case is written in it, and none is the English heading again.
        assert!(
            case.japanese.iter().any(|w| !w.is_ascii()),
            "{}: no Japanese word is asked of the page",
            case.name
        );
        if let Err(failure) = (case.answer)() {
            *have.entry(cause_of(&failure)).or_default() += 1;
        }
    }
    let mut wanted: std::collections::BTreeMap<Cause, usize> = std::collections::BTreeMap::new();
    for failure in samples() {
        *wanted.entry(cause_of(&failure)).or_default() += 1;
    }
    for cause in ALL {
        let (cases, samples) = (
            have.get(&cause).copied().unwrap_or(0),
            wanted.get(&cause).copied().unwrap_or(0),
        );
        assert!(
            cases >= samples && cases > 0,
            "{cause:?}: {cases} case(s) of the page for {samples} way(s) of ending in it"
        );
    }
}

#[tokio::test]
async fn busy_says_when_to_ask_again_and_never_a_depth_of_zero() {
    let mut c = cast();
    let p = propose(&c, &c.contributor, "Improve").await;
    let busy = |depth, secs| {
        Err(AcceptFailure::Busy(Busy {
            depth,
            estimate: Duration::from_secs(secs),
            why: BusyWhy::OtherProcess { holder: None },
        }))
    };
    serving(&mut c, busy(2, 45));
    let a = accept(&c, &p, Some(&c.maintainer), SAME_SITE, "revision=1").await;
    assert_eq!(a.header("retry-after"), Some("45"));
    serving(&mut c, busy(0, 0));
    let a = accept(&c, &p, Some(&c.maintainer), SAME_SITE, "revision=1").await;
    assert_eq!(a.header("retry-after"), Some("1"));
    assert!(!a.body().contains("waiting ahead"), "{}", a.body());
    serving(&mut c, busy(1, 90_000));
    let a = accept(&c, &p, Some(&c.maintainer), SAME_SITE, "revision=1").await;
    assert_eq!(a.header("retry-after"), Some("3600"));
    assert!(
        a.body()
            .contains("One acceptance is waiting ahead of yours.")
    );
}

#[tokio::test]
async fn what_is_for_the_operator_goes_to_the_log_and_nowhere_else() {
    let mut c = cast();
    let p = propose(&c, &c.contributor, "Improve").await;
    serving(
        &mut c,
        Err(failed(
            words::REFUSED,
            "prikk said: the patch does not apply",
        )),
    );
    let a = accept(&c, &p, Some(&c.maintainer), SAME_SITE, "revision=1").await;
    assert!(!a.body().contains("prikk said"));
    serving(
        &mut c,
        Err(AcceptFailure::Unavailable("lock /srv/x/lock".to_owned())),
    );
    accept(&c, &p, Some(&c.maintainer), SAME_SITE, "revision=1").await;
    let mut done = signed();
    done.reconciliation = Reconciled::NotRun("the history could not be read".to_owned());
    serving(&mut c, Ok(Accepted::Signed(done)));
    accept(&c, &p, Some(&c.maintainer), SAME_SITE, "revision=1").await;
    let log = c.w.logged().join("\n");
    // What the operator is told is the kind of each: never prikk's words, a lock's path or the history's message.
    for line in [
        "event=acceptance.failed",
        "event=acceptance.unavailable",
        "event=acceptance.reconciliation_not_run",
    ] {
        assert!(log.contains(line), "{line} is not in the log: {log}");
    }
    for never in [
        "the patch does not apply",
        "lock /srv/x/lock",
        "the history could not be read",
        "prikk said",
    ] {
        assert!(!log.contains(never), "{never} is in the log: {log}");
    }
}

// ------------------------------------------------------------------------------------ the overlaps

fn overlaps_of(c: &Cast, p: &str, revision: u32) -> OverlapRecord {
    let text = |place: &str, theirs: Option<&str>, ours: Option<&str>| OverlapText {
        page: "pages/Home.md".to_owned(),
        place: place.to_owned(),
        base: Some("Second paragraph.".to_owned()),
        theirs: theirs.map(str::to_owned),
        ours: ours.map(str::to_owned),
    };
    let _ = c;
    OverlapRecord {
        proposal: id_of(p),
        revision,
        tip_block: block_id(1),
        texts: vec![
            text("block 2", Some("Second, by them."), Some("Second, by us.")),
            text("frontmatter title", Some("Start"), Some("Home page")),
            text("page", None, Some("<script>alert(1)</script>")),
        ],
        created_at: NOW,
    }
}

fn principal(id: &AccountId) -> Principal {
    Principal::session(&IdentityAuthority::for_tests(), id.clone())
}

async fn sent_back(c: &Cast, p: &str) {
    c.w.services
        .proposals
        .ask_for_revision(&principal(&c.maintainer), &c.w.wiki, &id_of(p), "Overlaps.")
        .unwrap();
}

#[tokio::test]
async fn a_proposal_sent_back_for_an_overlap_shows_both_texts_side_by_side_in_both_languages() {
    let c = cast();
    let p = propose(&c, &c.contributor, "Improve").await;
    c.w.store.record_overlap(&overlaps_of(&c, &p, 1)).unwrap();
    // While it is held for review, the record is not shown: it is not what the proposal is waiting for.
    let held = read(&c, &p, Some(&c.contributor)).await.body();
    assert!(!held.contains("Second, by them."), "{held}");
    sent_back(&c, &p).await;
    let page = read(&c, &p, Some(&c.contributor)).await.body();
    assert!(
        page.contains("<h2 id=\"overlaps\">Where the changes overlap</h2>"),
        "{page}"
    );
    assert!(
        page.contains("<caption>Places changed both in the wiki and in this proposal</caption>"),
        "{page}"
    );
    // Each row: where, the wiki's text, the proposal's text, in that order.
    for row in [
        "<th scope=\"row\">Home: Part 2</th><td>Second, by them.</td><td>Second, by us.</td>",
        "<th scope=\"row\">Home: Information at the top of the page: title</th><td>Start</td><td>Home page</td>",
        "<th scope=\"row\">Home: The whole page</th><td>(removed: nothing is there)</td><td>&#60;script&#62;alert(1)&#60;/script&#62;</td>",
    ] {
        assert!(page.contains(row), "{row}\n{page}");
    }
    assert!(!page.contains("<script>alert"), "{page}");
    // Anyone who may read the proposal sees them.
    assert!(read(&c, &p, None).await.body().contains("Second, by them."));
    // The same, in Japanese.
    let a = crate::common::request(
        &c.w,
        crate::common::APP,
        "GET",
        &p,
        &[
            ("x-test-account", c.contributor.as_str()),
            ("cookie", "inklkunn_lang=ja"),
        ],
    )
    .await;
    let page = a.body();
    assert!(page.contains("変更が重なっている箇所"), "{page}");
    assert!(
        page.contains(
            "<th scope=\"row\">Home: 部分 2</th><td>Second, by them.</td><td>Second, by us.</td>"
        ),
        "{page}"
    );
    assert!(
        page.contains("（削除されています: 何もありません）"),
        "{page}"
    );
}

#[tokio::test]
async fn the_overlaps_of_an_older_revision_are_not_shown_on_a_newer_one() {
    let c = cast();
    let p = propose(&c, &c.contributor, "Improve").await;
    c.w.store.record_overlap(&overlaps_of(&c, &p, 1)).unwrap();
    sent_back(&c, &p).await;
    // The proposer revises (revision 2); it is sent back again, for a reason of the reviewer's own.
    c.w.services
        .proposals
        .revise(
            &principal(&c.contributor),
            &c.w.wiki,
            &id_of(&p),
            ProposalEdit {
                summary: "Improve".to_owned(),
                files: vec![FileChange {
                    path: "pages/Home.md".to_owned(),
                    text: Some(HOME.replace("Second paragraph.", "Second, again.")),
                }],
                ..ProposalEdit::default()
            },
        )
        .unwrap();
    sent_back(&c, &p).await;
    let page = read(&c, &p, Some(&c.contributor)).await.body();
    assert!(page.contains("<strong>Needs a revision</strong>"), "{page}");
    assert!(!page.contains("Where the changes overlap"), "{page}");
    assert!(!page.contains("Second, by them."), "{page}");
}

#[tokio::test]
async fn a_proposal_sent_back_for_another_reason_has_no_overlaps_section() {
    let c = cast();
    let p = propose(&c, &c.contributor, "Improve").await;
    sent_back(&c, &p).await;
    let page = read(&c, &p, Some(&c.contributor)).await.body();
    assert!(page.contains("<strong>Needs a revision</strong>"), "{page}");
    assert!(!page.contains("Where the changes overlap"), "{page}");
}

#[tokio::test]
async fn a_post_without_an_acceptor_still_checks_first_and_says_it_is_not_available() {
    let c = cast();
    let p = propose(&c, &c.contributor, "Improve").await;
    let a = post_form(&c.w, &format!("{p}/accept"), Some(&c.maintainer), &[]).await;
    assert_eq!(a.status, StatusCode::NOT_IMPLEMENTED);
    let a = post_form(&c.w, &format!("{p}/accept"), Some(&c.contributor), &[]).await;
    assert_eq!(a.status, StatusCode::FORBIDDEN);
}

/// The wiki served by a server that was started without the means to sign.
fn without_a_signer(c: &mut Cast) {
    c.w.services = Arc::new(Services {
        acceptor: Some(Arc::new(inklkunn_web::NoSigner)),
        ..(*c.w.services).clone()
    });
}

#[tokio::test]
async fn a_server_started_without_the_means_to_sign_reads_and_refuses_an_accept_with_one_sentence()
{
    let mut c = cast();
    let p = propose(&c, &c.contributor, "Improve").await;
    without_a_signer(&mut c);
    // The page is served, and the button says what is the matter beside it (not that it is unavailable).
    let page = read(&c, &p, Some(&c.maintainer)).await.body();
    assert!(
        page.contains("Accepting is not set up on this server."),
        "{page}"
    );
    assert!(!page.contains("Accepting is not available"), "{page}");
    assert!(page.contains(ACCEPT_FORM_REVISION), "{page}");
    // The accept is refused after the checks, in one sentence, in each language.
    let a = accept(&c, &p, Some(&c.maintainer), SAME_SITE, "revision=1").await;
    assert_eq!(a.status, StatusCode::SERVICE_UNAVAILABLE, "{}", a.body());
    let body = a.body();
    assert!(
        body.contains("<h1>Accepting is not set up on this server</h1>"),
        "{body}"
    );
    assert!(
        body.contains("This server is not set up to sign changes into the history, so nothing was changed and the proposal stays held for review; tell the person who runs this server."),
        "{body}"
    );
    assert!(!body.contains("Accepting is not available"), "{body}");
    // A retry does not help, so no `Retry-After` pretends it might.
    assert_eq!(a.header("retry-after"), None);
    // The form does not even have to be complete: the same answer, nothing is read from it.
    let empty = accept(&c, &p, Some(&c.maintainer), SAME_SITE, "").await;
    assert_eq!(empty.status, StatusCode::SERVICE_UNAVAILABLE);
    let ja = accept(&c, &p, Some(&c.maintainer), JAPANESE, "revision=1").await;
    assert_eq!(ja.status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(
        ja.body()
            .contains("このサーバーでは受け入れが設定されていません"),
        "{}",
        ja.body()
    );
    assert!(
        ja.body()
            .contains("変更に署名して履歴に記録する設定になっていないため")
    );
    // The checks that come first still come first: a visitor who may not accept is told *not allowed*.
    for who in [&c.contributor, &c.observer] {
        let a = accept(&c, &p, Some(who), SAME_SITE, "revision=1").await;
        assert_eq!(a.status, StatusCode::FORBIDDEN);
    }
    // And the proposal is where it was.
    let page = read(&c, &p, Some(&c.maintainer)).await.body();
    assert!(page.contains("<strong>Held for review</strong>"), "{page}");
}

/// S-3: **a visitor who may not accept is told the same on a server with no signer as on one with a signer**, and one who may is
/// told what is missing. The API's handler is held to the same by `tests/api/write.rs`, so the form and the API cannot drift.
#[tokio::test]
async fn a_visitor_who_may_not_accept_is_told_the_same_with_no_signer_as_with_one() {
    let mut with = cast();
    let p = propose(&with, &with.contributor, "Improve").await;
    let double = serving(&mut with, Err(AcceptFailure::NotAllowed));
    let mut without = cast();
    let q = propose(&without, &without.contributor, "Improve").await;
    without_a_signer(&mut without);
    for (a, b) in [
        (&with.contributor, &without.contributor),
        (&with.observer, &without.observer),
    ] {
        let on_one_with = accept(&with, &p, Some(a), SAME_SITE, "revision=1").await;
        let on_one_without = accept(&without, &q, Some(b), SAME_SITE, "revision=1").await;
        assert_eq!(on_one_with.status, StatusCode::FORBIDDEN);
        assert_eq!(on_one_without.status, StatusCode::FORBIDDEN);
        for body in [on_one_with.body(), on_one_without.body()] {
            assert!(body.contains("<h1>Not allowed</h1>"), "{body}");
            assert!(!body.contains("not set up"), "{body}");
        }
    }
    assert_eq!(double.calls(), 0, "the acceptor was not asked");
    // An account that may accept is told what is missing.
    let a = accept(
        &without,
        &q,
        Some(&without.maintainer),
        SAME_SITE,
        "revision=1",
    )
    .await;
    assert_eq!(a.status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(
        a.body()
            .contains("<h1>Accepting is not set up on this server</h1>"),
        "{}",
        a.body()
    );
}
