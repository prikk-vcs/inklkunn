//! The write lease's lock (RFC 004 D-4 step 1; internal design CON-1; handoff 004 T4): the per-wiki write lock of
//! the 002 corrections ([`crate::locks`]) taken **for longer than one act**, so that an acceptance holds the wiki
//! from the re-read of the tip to the sealed ids and the command line beside a running server is excluded for
//! all of it. This module is only the lock: the queue, the bounded wait, the durable holder record and the
//! words are `inklkunn-core`'s (`inklkunn_core::lease`).
//!
//! **How the acts inside a lease do not meet their own lock.** [`Signer::accept`](crate::Signer) and the keyless
//! [`Maintenance`](crate::Maintenance) operations take the wiki's write lock themselves, so that the command line
//! alone is as safe as the server. Inside a lease that would find the process busy. A lease therefore *lends*
//! itself to the calling thread for the length of a [`LeaseScope`]: an act on that thread, for that wiki, through
//! a signer or a maintenance handle opened over the same [`WriteLeases`], borrows the lease and releases
//! nothing. Nothing else borrows: another thread, another wiki, a signer opened over other leases and a thread
//! outside the scope take the lock as before and are told the wiki is busy. A scope is made only from a live
//! lease (it borrows it) and cannot leave its thread.
//!
//! No interface changes: [`Accept`](crate::Accept) is unchanged, and so is every signature the product calls.

use std::marker::PhantomData;
use std::sync::Arc;

use inklkunn_store::{RootLayout, WikiId};

use crate::flock::{self, Acquired, FileLock};
use crate::locks::{self, LOCK_GRACE, WikiLocks};

/// The in-process turns and the lock files of a root's wikis, shared by a signer, a maintenance handle and
/// the lease that wraps them. Open them all over the same `WriteLeases` (`Signer::with_leases`,
/// `Maintenance::with_leases`) and over the same root.
pub struct WriteLeases {
    root: RootLayout,
    locks: Arc<WikiLocks>,
}

impl std::fmt::Debug for WriteLeases {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WriteLeases(..)")
    }
}

/// Why a lease was not given. Nothing was done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeaseRefusal {
    /// Another act of this process has the wiki (a lease, or an act that took the lock itself).
    ThisProcess,
    /// Another process has it (the command line, or a second server); `holder` is the process id it recorded,
    /// when it could be read.
    OtherProcess {
        /// The recorded holder.
        holder: Option<u32>,
    },
    /// Another process has it, **and that process is a backup** (its lock file's record says so, RFC 012 D-1): the refusal
    /// says *this wiki is being backed up*, never a general busy. `holder` is the process id it recorded.
    BackedUp {
        /// The recorded holder.
        holder: Option<u32>,
    },
    /// **A permanent removal has the wiki** (RFC 013 D-11): either its marker stands, or the lock's record says its holder is the
    /// removal. The refusal says *this wiki is under maintenance*, never a general busy. `holder` is the process id it recorded.
    Removing {
        /// The recorded holder, when it could be read.
        holder: Option<u32>,
    },
    /// The lock could not be taken at all (the lock file's directory is missing or unwritable). The text is
    /// for operators.
    Unavailable(String),
}

impl WriteLeases {
    /// The leases of the wikis under `root`.
    pub fn new(root: RootLayout) -> Arc<Self> {
        Arc::new(WriteLeases {
            root,
            locks: Arc::new(WikiLocks::default()),
        })
    }

    pub(crate) fn locks(&self) -> &Arc<WikiLocks> {
        &self.locks
    }

    /// Take the wiki's write lock for as long as the returned lease lives, **without waiting** for the one who
    /// has it (a short grace rides out a sibling thread's `fork`; a quarter of a second at most).
    pub fn try_acquire(self: &Arc<Self>, wiki: &WikiId) -> Result<WriteLease, LeaseRefusal> {
        self.acquire_labelled(wiki, None)
    }

    /// [`WriteLeases::try_acquire`] for **a backup** (RFC 012 D-1): the same lock, and its record says that its holder is a backup
    /// ([`flock::BACKUP_LABEL`]), so that a write that meets it, in this process or another, is refused with *this wiki is being
    /// backed up* and not a general busy. Without waiting, as every lease here: the backup's own bounded retry is the caller's.
    pub fn try_acquire_for_backup(
        self: &Arc<Self>,
        wiki: &WikiId,
    ) -> Result<WriteLease, LeaseRefusal> {
        self.acquire_labelled(wiki, Some(flock::BACKUP_LABEL))
    }

    /// [`WriteLeases::try_acquire`] for **a permanent removal** (RFC 013 D-11): the same lock, held for the whole run, its record
    /// saying so ([`flock::REMOVAL_LABEL`]).
    pub fn try_acquire_for_removal(
        self: &Arc<Self>,
        wiki: &WikiId,
    ) -> Result<WriteLease, LeaseRefusal> {
        self.acquire_labelled(wiki, Some(flock::REMOVAL_LABEL))
    }

    fn acquire_labelled(
        self: &Arc<Self>,
        wiki: &WikiId,
        label: Option<&str>,
    ) -> Result<WriteLease, LeaseRefusal> {
        // The marker is the removal's, and stands from before the store's rewrite to after its checkpoint: while it does, no write
        // to the wiki is taken, whoever holds the lock (a run that was killed holds none).
        if label != Some(flock::REMOVAL_LABEL)
            && std::fs::symlink_metadata(self.root.removal_marker(wiki)).is_ok()
        {
            return Err(LeaseRefusal::Removing { holder: None });
        }
        let Some(generation) = self.locks.try_enter(wiki) else {
            return Err(LeaseRefusal::ThisProcess);
        };
        let path = self.root.lock_file(wiki);
        match flock::exclusive_within_labelled(&path, LOCK_GRACE, label) {
            Ok(Acquired::Held(file)) => Ok(WriteLease {
                leases: Arc::clone(self),
                wiki: wiki.clone(),
                generation,
                file: Some(file),
            }),
            Ok(Acquired::Busy { holder }) => {
                self.locks.leave(wiki);
                let recorded = flock::recorded_label(&path);
                if recorded.as_deref() == Some(flock::BACKUP_LABEL) {
                    Err(LeaseRefusal::BackedUp { holder })
                } else if recorded.as_deref() == Some(flock::REMOVAL_LABEL) {
                    Err(LeaseRefusal::Removing { holder })
                } else {
                    Err(LeaseRefusal::OtherProcess { holder })
                }
            }
            Err(e) => {
                self.locks.leave(wiki);
                Err(LeaseRefusal::Unavailable(format!(
                    "the wiki's write lock could not be taken ({})",
                    e.kind()
                )))
            }
        }
    }
}

/// A wiki's write lock, held until it is dropped (or the process dies: the kernel drops the file lock with its
/// holder). The file lock is released before the in-process turn is given up.
pub struct WriteLease {
    leases: Arc<WriteLeases>,
    wiki: WikiId,
    /// The generation of the in-process turn this lease holds ([`crate::locks::WikiLocks`]): a loan is good only
    /// while this is the turn held.
    generation: u64,
    file: Option<FileLock>,
}

impl std::fmt::Debug for WriteLease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WriteLease({})", self.wiki)
    }
}

impl WriteLease {
    /// The wiki.
    pub fn wiki(&self) -> &WikiId {
        &self.wiki
    }

    /// Lend the lease to this thread: until the scope drops, an act on this thread for this wiki through a
    /// signer or a maintenance handle opened over the same [`WriteLeases`] borrows it.
    pub fn scope(&self) -> LeaseScope<'_> {
        locks::lend(&self.leases.locks, &self.wiki, self.generation);
        LeaseScope {
            lease: self,
            _this_thread: PhantomData,
        }
    }
}

impl Drop for WriteLease {
    fn drop(&mut self) {
        // The file first: the turn must not be given up while the file lock is still held, or the next
        // taker would find its own process busy.
        drop(self.file.take());
        self.leases.locks.leave(&self.wiki);
    }
}

/// A lease lent to the current thread. Not `Send`: the loan is the thread's.
pub struct LeaseScope<'a> {
    lease: &'a WriteLease,
    _this_thread: PhantomData<*const ()>,
}

impl Drop for LeaseScope<'_> {
    fn drop(&mut self) {
        locks::unlend(
            &self.lease.leases.locks,
            &self.lease.wiki,
            self.lease.generation,
        );
    }
}

#[cfg(test)]
mod backup_tests;
#[cfg(test)]
mod removal_tests;
#[cfg(test)]
mod tests;
