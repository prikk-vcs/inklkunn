//! What this process has asked of prikk, counted (RFC 012 D-8): the reads the admission gate let in and the ones it refused (by why),
//! and the prikk processes started. **Counts only**: nothing here knows a wiki, a verb, a path or a person.
//!
//! The counts are the process's own and only grow; the server writes them to its status file every ten seconds
//! (`<data>/status.json`) and `inklkunn status` reads them there. A test that looks at them takes the difference of two readings,
//! since every test of a process shares them.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::admission::Refusal;

static ADMITTED: AtomicU64 = AtomicU64::new(0);
static REFUSED_BUSY: AtomicU64 = AtomicU64::new(0);
static REFUSED_TOO_LARGE: AtomicU64 = AtomicU64::new(0);
static CALLS: AtomicU64 = AtomicU64::new(0);

/// A reading of the counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    /// Reads the admission gate let in.
    pub admitted: u64,
    /// Reads refused because the pool stayed full for the gate's whole wait.
    pub refused_busy: u64,
    /// Reads refused because they cost more than their pool holds.
    pub refused_too_large: u64,
    /// prikk processes started (every read and every write verb; not the version probes).
    pub calls: u64,
}

/// The counts now.
pub fn counts() -> Counts {
    Counts {
        admitted: ADMITTED.load(Ordering::Relaxed),
        refused_busy: REFUSED_BUSY.load(Ordering::Relaxed),
        refused_too_large: REFUSED_TOO_LARGE.load(Ordering::Relaxed),
        calls: CALLS.load(Ordering::Relaxed),
    }
}

/// The gate let a read in.
pub(crate) fn admitted() {
    ADMITTED.fetch_add(1, Ordering::Relaxed);
}

/// The gate refused a read, for this reason.
pub(crate) fn refused(why: &Refusal) {
    match why {
        Refusal::Busy => REFUSED_BUSY.fetch_add(1, Ordering::Relaxed),
        Refusal::TooLarge { .. } => REFUSED_TOO_LARGE.fetch_add(1, Ordering::Relaxed),
    };
}

/// A prikk process is about to be started.
pub(crate) fn called() {
    CALLS.fetch_add(1, Ordering::Relaxed);
}

#[cfg(test)]
mod tests;
