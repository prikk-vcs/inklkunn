use std::time::Duration;

use super::*;
use crate::admission::Admission;
use crate::cost::{COST_FLOOR, MIB, ceiling_for};

/// Every test of the process shares the counts, so each looks at what its own acts added at least (other tests of the process may
/// add too, and a total would be theirs as well).
fn since(before: Counts) -> Counts {
    let now = counts();
    Counts {
        admitted: now.admitted - before.admitted,
        refused_busy: now.refused_busy - before.refused_busy,
        refused_too_large: now.refused_too_large - before.refused_too_large,
        calls: now.calls - before.calls,
    }
}

#[test]
fn the_gate_counts_what_it_lets_in_and_what_it_refuses_by_why() {
    let gate = Admission::new(400 * MIB, 64 * MIB, Duration::from_millis(5));
    let light = ceiling_for(COST_FLOOR);
    let before = counts();
    // Four light reads fit the light pool of 100 MiB; the fifth waits its bound and is refused as busy; one that costs more than
    // the heavy pool holds is refused for good.
    let held: Vec<_> = (0..4).map(|_| gate.admit(light)).collect();
    assert!(held.iter().all(Result::is_ok));
    assert_eq!(gate.admit(light).err(), Some(Refusal::Busy));
    assert!(matches!(
        gate.admit(301 * MIB),
        Err(Refusal::TooLarge { .. })
    ));
    let made = since(before);
    assert!(made.admitted >= 4, "{made:?}");
    assert!(made.refused_busy >= 1, "{made:?}");
    assert!(made.refused_too_large >= 1, "{made:?}");
}

#[test]
fn a_call_is_counted() {
    let before = counts();
    called();
    called();
    assert!(since(before).calls >= 2);
}
