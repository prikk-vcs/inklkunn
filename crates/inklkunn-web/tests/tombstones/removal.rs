//! What a permanent removal leaves of a tombstone (RFC 013 D-8; handoff 013 RM-T5): it reads *Removed for good by the person who runs this server*, with the part, the
//! category and both dates, **never just *removed* and never a name**; it stands wherever the hidden part was shown; it offers no
//! unhide and no *show hidden content*, an unhide posted by hand is answered as for a hide that is not there, and a hide beside it
//! that the removal did not name is untouched. The record a removal writes is the store's; the memory store's double of it is what
//! these read, and the SQLite store's own is `inklkunn-store/tests/removal.rs`.

use axum::http::StatusCode;
use inklkunn_store::{GovernanceStore, TombstoneAct, TombstoneEvent};

use super::acts::pages_of_change_two;
use super::{Env, HIDING, borrowed, change, env, hide, nothing_hidden_in, page_item, read};
use crate::common::{get_as, post_form};

const ALL: &[&str] = &["part_content", "part_summary", "part_author"];
const REMOVED: &str = "Removed for good by the person who runs this server";

fn hides(e: &Env) -> Vec<TombstoneEvent> {
    e.w.store
        .tombstone_log(&e.w.wiki.id, None, 50)
        .expect("the log")
        .into_iter()
        .filter(|ev| ev.act == TombstoneAct::Hide)
        .collect()
}

fn removed_at(e: &Env, hide: &TombstoneEvent, at: i64) {
    e.w.store
        .record_removed_hide(&e.w.wiki.id, &hide.act_id, at);
}

#[tokio::test]
async fn a_removed_hide_reads_removed_by_the_operator_on_every_surface_and_a_hide_beside_it_does_not()
 {
    let e = env().await;
    let a = hide(&e, &borrowed(&page_item(2)), ALL, "").await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    // Before: the words of a hide.
    let before = pages_of_change_two(&e, None).await;
    assert!(
        before
            .iter()
            .any(|(_, b)| String::from_utf8_lossy(b).contains(HIDING))
    );
    assert!(
        before
            .iter()
            .all(|(_, b)| !String::from_utf8_lossy(b).contains(REMOVED))
    );
    let marks = hides(&e);
    assert!(!marks.is_empty());
    for hide in &marks {
        removed_at(&e, hide, 1_900_000_000);
    }
    let after = pages_of_change_two(&e, None).await;
    for (uri, bytes) in &after {
        let body = String::from_utf8_lossy(bytes);
        assert!(
            !body.contains(HIDING),
            "{uri}: still says it is only hidden"
        );
        for word in ["ZEBRA", "Zebra", "zebra"] {
            assert!(!body.contains(word), "{uri}: `{word}`");
        }
    }
    // The change's page, the history's row and the diff say it, with the category and both dates, and no role and no name.
    let page = read(&e, &format!("/handbook/-/change/{}", change(2)), None).await;
    let body = page.body();
    assert!(body.contains(REMOVED), "{body}");
    assert!(body.contains("Reason: personal data"), "{body}");
    assert!(
        body.contains("Date hidden: 20") && body.contains("Date removed: 2030-03-17 17:46 UTC."),
        "{body}"
    );
    // The sentence itself names no role and no person.
    let sentence = body
        .lines()
        .find(|l| l.contains(REMOVED))
        .expect("the sentence");
    assert!(
        !sentence.contains("Role:") && !sentence.contains("Mika Ito"),
        "{sentence}"
    );
    nothing_hidden_in(&page, "the change's page");
    // The reader the pages ask says it of the change, in one place.
    let history = read(&e, "/handbook/-/history/Home", None).await;
    assert!(history.body().contains(REMOVED), "{}", history.body());
}

#[tokio::test]
async fn a_removed_hide_has_no_unhide_and_no_show_and_an_unhide_posted_anyway_is_refused_and_a_hide_beside_it_still_restores()
 {
    let e = env().await;
    // Change 3 is the tip: only its summary and author can be hidden.
    for (item, parts) in [
        (page_item(2), ALL),
        (page_item(3), &["part_summary", "part_author"][..]),
    ] {
        let a = hide(&e, &borrowed(&item), parts, "").await;
        assert_eq!(a.status, StatusCode::OK, "{}", a.body());
    }
    let all = hides(&e);
    let (of_two, of_three): (Vec<_>, Vec<_>) =
        all.iter().cloned().partition(|h| h.item.id == change(2));
    assert!(!of_two.is_empty() && !of_three.is_empty());
    for h in &of_two {
        removed_at(&e, h, 1_900_000_000);
    }
    // The form of change 2: the tombstone, and neither button.
    let form = get_as(
        &e.w,
        &format!(
            "/handbook/-/moderate?kind=page-revision&block={}",
            change(2)
        ),
        Some(&e.maintainer),
    )
    .await;
    assert_eq!(form.status, StatusCode::OK, "{}", form.body());
    assert!(form.body().contains(REMOVED), "{}", form.body());
    assert!(
        !form.body().contains("/handbook/-/moderate/unhide"),
        "no unhide: {}",
        form.body()
    );
    assert!(
        !form.body().contains("/handbook/-/moderate/show"),
        "no show: {}",
        form.body()
    );
    // The form of change 3, whose hide was not removed, has both.
    let other = get_as(
        &e.w,
        &format!(
            "/handbook/-/moderate?kind=page-revision&block={}",
            change(3)
        ),
        Some(&e.maintainer),
    )
    .await;
    assert!(other.body().contains("/handbook/-/moderate/unhide"));
    assert!(!other.body().contains(REMOVED));
    // An unhide posted by hand is answered as for a hide that is not there; nothing was written.
    let log_before = hides(&e).len();
    let events_before =
        e.w.store
            .tombstone_log(&e.w.wiki.id, None, 100)
            .unwrap()
            .len();
    for h in &of_two {
        let a = post_form(
            &e.w,
            "/handbook/-/moderate/unhide",
            Some(&e.maintainer),
            &[("hide", h.id.as_str())],
        )
        .await;
        assert_eq!(a.status, StatusCode::NOT_FOUND, "{}", a.body());
    }
    assert_eq!(hides(&e).len(), log_before);
    assert_eq!(
        e.w.store
            .tombstone_log(&e.w.wiki.id, None, 100)
            .unwrap()
            .len(),
        events_before,
        "no unhide was recorded"
    );
    // **A show posted by hand is refused the same way** (RM-M11) and writes nothing: what a removal took out is not in the history or the
    // store, and the act that shows it would be an act on what is not there.
    let audit_before = e.w.audit.events().len();
    for h in &of_two {
        let a = post_form(
            &e.w,
            "/handbook/-/moderate/show",
            Some(&e.maintainer),
            &[
                ("kind", "page-revision"),
                ("block", &change(2)),
                ("hide", h.id.as_str()),
            ],
        )
        .await;
        assert_eq!(a.status, StatusCode::NOT_FOUND, "{}", a.body());
    }
    // The refusal is in the trail as the refusal it is (as an unhide's is), and nothing was recorded as an act that was done.
    for ev in e.w.audit.events().into_iter().skip(audit_before) {
        assert!(
            ev.outcome != inklkunn_store::AuditOutcome::Allowed || !ev.detail.starts_with("show"),
            "a refused show leaves no line of one that was allowed: {ev:?}"
        );
    }
    assert_eq!(
        e.w.store
            .tombstone_log(&e.w.wiki.id, None, 100)
            .unwrap()
            .len(),
        events_before,
        "no show was recorded"
    );
    // The hide beside it restores, as any hide does.
    for h in &of_three {
        let a = post_form(
            &e.w,
            "/handbook/-/moderate/unhide",
            Some(&e.maintainer),
            &[("hide", h.id.as_str())],
        )
        .await;
        assert_eq!(a.status, StatusCode::SEE_OTHER, "{}", a.body());
    }
}
