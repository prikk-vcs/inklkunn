//! A wiki whose reads are paused (a permanent removal's marker stands) serves **nothing held in memory** (RFC 013 D-11; RM-H11): the
//! gate in front of prikk stops a read that asks prikk, and a held tip or index asks nothing. With the pause on, a tip that was
//! held a moment ago is not given, a page is not served, and what was held is dropped; with it off, the wiki is read again.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::super::testing::World;
use super::*;

#[test]
fn a_paused_wiki_serves_no_held_tip_page_or_index_and_a_resumed_one_is_read_again() {
    let mut w = World::pages(&[("Home", &[], "Welcome.\n")]);
    let paused = Arc::new(AtomicBool::new(false));
    let flag = paused.clone();
    w.service = w
        .service
        .with_pause(Arc::new(move |_| flag.load(Ordering::SeqCst)));
    // The tip is held for an hour: a second ask makes no call.
    let held = w.service.tip(&w.wiki, None).unwrap();
    let (_, calls) = w.counted(|| w.service.tip(&w.wiki, None).unwrap());
    assert_eq!(calls.total(), 0, "held: no call");
    assert!(w.service.title_index(&w.wiki, None).is_ok());
    // The marker is written.
    paused.store(true, Ordering::SeqCst);
    let (tip, calls) = w.counted(|| w.service.tip(&w.wiki, None));
    assert!(
        tip.is_err(),
        "a held tip is not given while the wiki is paused"
    );
    assert_eq!(calls.total(), 0, "and nothing was asked of prikk");
    assert!(w.service.page(&w.wiki, None, "Home", &Env::EN).is_err());
    assert!(w.service.title_index(&w.wiki, None).is_err());
    // What was held was dropped when it was seen paused.
    paused.store(false, Ordering::SeqCst);
    let (again, calls) = w.counted(|| w.service.tip(&w.wiki, None).unwrap());
    assert!(calls.total() > 0, "read again from prikk, not from memory");
    assert_eq!(again.state_id(), held.state_id());
    assert!(w.service.title_index(&w.wiki, None).is_ok());
}
