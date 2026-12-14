//! The memory a signer call is allowed (threat model C-9a; corrections handoff C1). Every prikk call the signer
//! makes runs under `RLIMIT_DATA`, and the limit is **derived from the repository's size and the verb**, the
//! way the read driver's cost table does it: `ceiling = 1.5 × max(floor, S × multiple)`, where *S* is the
//! store size (a fresh walk of `.prikk`, the truth at the moment of the call). A fixed 1 GiB, which the first
//! version of this crate used, is both too much for a flat verb and too little for `verify` of a store holding
//! one 300 MiB attachment.
//!
//! **Provenance of the multiples** (2026-10-29, prikk 0.55.0 installed, the floor 0.54.0 re-baselined to it:
//! the read multiples did not move; the smallest working `RLIMIT_DATA` by bisection to 256 KiB over a fresh copy
//! of the repository per probe, the method of spike A, on wiki-shaped stores of 3.6, 18.6, 76 and 212 MiB (1,000
//! and 10,000 pages) and single-attachment stores of 64 and 200 MiB, plus a change that *adds* a 64 or 200 MiB
//! file to a small wiki): `init`, `key`, `trust`, `status`, `log`, `mv` and `branch create` need 4 MiB or less at
//! every size; `worktree-status` 28 MiB on 10,000 pages and 5.0 × S for one attachment; `verify` 2.0 × S, 5.0 ×
//! S for one attachment; `branch switch` 2.0 × S, 6.0 × S for one attachment; `commit` 23 MiB on 10,000 pages and
//! **7.0 × the bytes of a file it adds** (452 MiB for 64, 1,404 MiB for 200); `seal` 13 MiB on 10,000 pages, 2.0 × S
//! when a large file sits in an earlier block, and 2.0 × the bytes it seals; and a `commit` right after a large file was written reads it again (prikk cannot
//! trust a timestamp from the same second): 5.0 × S for one attachment (found by the 300 MiB acceptance test, not
//! by the first measurement). The rules round up (the commit's multiple is 8) and the ceiling is 1.5 × the cost.
//! Every rule carries the prikk version it is bound to ([`BOUND_TO`]); a test fails when
//! that is not the floor, so the table is revisited at every re-baseline (RFC 010).
//!
//! **The keyless writable mode's two verbs** (handoff 003 T7; measured 2026-10-29 on prikk 0.55.0 by the same
//! method, on a copy per probe: wiki stores of 3.0, 29.4 and 86.6 MiB (1,000 and 10,000 pages) and single-attachment
//! stores of 64 and 200 MiB): `archive export` needs 0.7, 3.5, 3.5, 0.4 and 0.4 MiB, so it is a flat 16 MiB cost
//! (ceiling 24 MiB); a `verify` with the repository writable (the checkpoint refresh) needs 2.09, 2.02 and 2.01 × S on
//! the wiki stores and 5.01 and 5.00 × S for one attachment, the same as the read-only `verify`, so it runs under the
//! existing `verify` rule.
//!
//! **`ref complete`** (handoff 005 K4; prikk 0.55.0, by the same method on a copy per probe, of a small wiki store
//! only): it appends one signed record to the ref log, the primitive `branch create` ends in, and ran under
//! `RLIMIT_DATA` of 256 KiB, the smallest probe. It takes `branch create`'s flat rule and is not measured on the
//! larger stores.
//!
//! **`branch close`** (RFC 013 D-4, the rebuild's closes; measured 2026-12-14 on the floor, prikk 0.54.0, by the same method,
//! a fresh copy per probe): 256 KiB or less (the smallest probe) on a small store, **4.4 MiB on 10,000 pages** (a 7 MiB store
//! of one change). It takes `branch create`'s flat rule, 16 MiB (a ceiling of 24 MiB), which is more than three times the largest
//! need measured.

use std::path::Path;

use inklkunn_prikk::cost::{MIB, ceiling_for, store_size};

use crate::writes::SignerError;

/// The prikk version this table is bound to: the floor.
#[cfg(test)]
pub(crate) const BOUND_TO: (u64, u64, u64) = (0, 54, 0);

/// How a verb's cost is derived: `max(floor, S × store_tenths / 10 + change × change_tenths / 10)`, where *S* is
/// the store size and *change* the bytes of the files an acceptance writes (`commit` and `seal` read them whole).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WriteRule {
    /// The multiple of the store size, in tenths.
    pub(crate) store_tenths: u64,
    /// The multiple of the change's bytes, in tenths.
    pub(crate) change_tenths: u64,
    /// The smallest cost.
    pub(crate) floor: u64,
}

/// A prikk verb the signer runs. Matched exhaustively: a new verb must be given a cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum WriteVerb {
    /// `init`.
    Init,
    /// `trust maintainer add` / `remove`.
    Trust,
    /// `key generate`.
    KeyGenerate,
    /// `key public`.
    KeyPublic,
    /// `status`.
    Status,
    /// `worktree-status`.
    WorktreeStatus,
    /// `log`.
    Log,
    /// `verify`.
    Verify,
    /// `branch switch`.
    Switch,
    /// `mv`.
    Mv,
    /// `commit`.
    Commit,
    /// `seal`.
    Seal,
    /// `branch create`.
    BranchCreate,
    /// `branch close` (a removal's rebuild only, RFC 013 D-4). **Not measured on its own**: a close moves one ref, as `branch
    /// create` publishes one, so it takes that verb's rule (flat, at the floor).
    BranchClose,
    /// `branch list`.
    BranchList,
    /// `archive export` (keyless writable mode; handoff 003 T7, IS-8).
    ArchiveExport,
    /// `doctor`: the read-only diagnostics, and `--discard-damaged-commits` (recovery; handoff 004 T5).
    Doctor,
    /// `unlock`: the listing, and `--lock <path> --force` (recovery; handoff 004 T5, maintenance M50).
    Unlock,
    /// `cat`: one file's bytes at a ref (recovery restores a worktree from the tip).
    Cat,
    /// `ref complete`: finish an interrupted ref publication, and its `--plan-only` (recovery of a killed `branch
    /// create`; handoff 005 K4).
    RefComplete,
    /// `show`: what one block or patch changed (recovery reads the operations of the block a killed `seal` published;
    /// handoff 004, P15).
    Show,
    /// `uncommit`: take back the newest queued commit, and its `--plan-only` (recovery; maintenance M3, prikk 0.57.0).
    Uncommit,
}

impl WriteVerb {
    /// Every verb.
    #[cfg(test)]
    pub(crate) const ALL: [WriteVerb; 22] = [
        WriteVerb::Init,
        WriteVerb::Trust,
        WriteVerb::KeyGenerate,
        WriteVerb::KeyPublic,
        WriteVerb::Status,
        WriteVerb::WorktreeStatus,
        WriteVerb::Log,
        WriteVerb::Verify,
        WriteVerb::Switch,
        WriteVerb::Mv,
        WriteVerb::Commit,
        WriteVerb::Seal,
        WriteVerb::BranchCreate,
        WriteVerb::BranchClose,
        WriteVerb::BranchList,
        WriteVerb::ArchiveExport,
        WriteVerb::Doctor,
        WriteVerb::Unlock,
        WriteVerb::Cat,
        WriteVerb::Show,
        WriteVerb::RefComplete,
        WriteVerb::Uncommit,
    ];

    /// The verb a prikk argument vector runs, or `None` for one the signer has no cost for (and so never runs).
    pub(crate) fn of(args: &[&str]) -> Option<WriteVerb> {
        Some(match args {
            ["init", ..] => WriteVerb::Init,
            ["trust", ..] => WriteVerb::Trust,
            ["key", "generate", ..] => WriteVerb::KeyGenerate,
            ["key", "public", ..] => WriteVerb::KeyPublic,
            ["status", ..] => WriteVerb::Status,
            ["worktree-status", ..] => WriteVerb::WorktreeStatus,
            ["log", ..] => WriteVerb::Log,
            ["verify", ..] => WriteVerb::Verify,
            ["branch", "switch", ..] => WriteVerb::Switch,
            ["branch", "create", ..] => WriteVerb::BranchCreate,
            ["branch", "close", ..] => WriteVerb::BranchClose,
            ["branch", "list", ..] => WriteVerb::BranchList,
            ["archive", "export", ..] => WriteVerb::ArchiveExport,
            ["doctor", ..] => WriteVerb::Doctor,
            ["unlock", ..] => WriteVerb::Unlock,
            ["cat", ..] => WriteVerb::Cat,
            ["show", ..] => WriteVerb::Show,
            ["ref", "complete", ..] => WriteVerb::RefComplete,
            ["uncommit", ..] => WriteVerb::Uncommit,
            ["mv", ..] => WriteVerb::Mv,
            ["commit", ..] => WriteVerb::Commit,
            ["seal", ..] => WriteVerb::Seal,
            _ => return None,
        })
    }

    /// The one table (see the module documentation for the provenance of every number).
    pub(crate) const fn rule(self) -> WriteRule {
        let (store_tenths, change_tenths, floor) = match self {
            // Measured flat, 4 MiB or less, at every size and shape.
            WriteVerb::Init
            | WriteVerb::KeyGenerate
            | WriteVerb::KeyPublic
            | WriteVerb::Trust
            | WriteVerb::Status
            | WriteVerb::Log
            | WriteVerb::Mv
            | WriteVerb::BranchCreate
            | WriteVerb::BranchClose
            | WriteVerb::RefComplete
            | WriteVerb::BranchList => (0, 0, 16 * MIB),
            // 28 MiB for 10,000 pages; 5.0 × S where one attachment is most of the store.
            WriteVerb::WorktreeStatus => (50, 0, 48 * MIB),
            // 2.0 × S on many pages; 5.0 × S for one attachment (IS-12's 4.99).
            WriteVerb::Verify => (50, 0, 32 * MIB),
            // 2.0 × S on many pages; 6.0 × S for one attachment; 22 MiB flat on a small store.
            WriteVerb::Switch => (60, 0, 48 * MIB),
            // 23 MiB for 10,000 pages whatever S is; 5.0 × S when a large file was written just before (prikk
            // reads a file modified in the same second again); 7.1 × the bytes of a file it adds.
            WriteVerb::Commit => (50, 80, 48 * MIB),
            // 13 MiB for 10,000 pages; 2.0 × S once a large file is in an earlier block; 2.1 × the bytes of a
            // file it seals.
            WriteVerb::Seal => (30, 30, 32 * MIB),
            // 0.4 MiB for one 64 or 200 MiB attachment, 0.7 MiB at 3 MiB, 3.5 MiB at 29 and 87 MiB (10,000
            // pages): it streams, and its need does not follow S. Flat, at four times the largest need.
            WriteVerb::ArchiveExport => (0, 0, 16 * MIB),
            // `doctor` runs the 17 stages of `verify` and prints their counts: 8 MiB where `verify` needed 8 MiB (3,000
            // pages, a 2 MiB store, prikk 0.55.0), so it takes `verify`'s rule. `--discard-damaged-commits` reads the
            // WAL and rewrites it, which the store does not size.
            WriteVerb::Doctor => (50, 0, 32 * MIB),
            // Lists the lock files and reads their bodies; clears one by path. 2 MiB at 3,000 pages; flat.
            WriteVerb::Unlock => (0, 0, 16 * MIB),
            // Reads one file out of the replay: `tree`'s and `cat`'s rule in the read driver (2.1 × S).
            WriteVerb::Cat => (21, 0, 16 * MIB),
            // The read driver's measured rule for `show` (flat for a small patch; up to 3.6 × S for large text), at
            // its floor.
            WriteVerb::Show => (36, 0, 32 * MIB),
            // Measured on the published 0.57.0 (maintenance M9, tag 149a9e3d), the smallest `RLIMIT_DATA` that still works,
            // bisected to 256 KiB over a fresh copy per probe (new mtimes), `--plan-only` and the real take-back alike
            // (they need the same): 5.5 MiB on 3,000 pages (a 3.2 MiB store), 35 MiB on 20,000 pages (a 51 MiB store),
            // under 256 KiB where a sealed 64 MiB attachment sits in the store and a few unrelated bytes are queued,
            // 128 MiB (2.0 × S) where the queued patch adds the 64 MiB file, and **577 MiB (9.0 × S) where the queued
            // patch is an edit of a sealed 64 MiB text file** (any line structure; an edit of a page needs no more than
            // a new file does). The build of prikk's checkout measured before the release was taken to need 5.0 × S
            // for the last shape; the published one needs 9.0 × S, so the rule is 9.0 × S, at the floor.
            WriteVerb::Uncommit => (90, 0, 16 * MIB),
        };
        WriteRule {
            store_tenths,
            change_tenths,
            floor,
        }
    }

    /// The estimated peak memory of this verb against a store of `store_bytes` and a change of `change_bytes`.
    pub(crate) fn cost(self, store_bytes: u64, change_bytes: u64) -> u64 {
        let r = self.rule();
        let tenths = u128::from(store_bytes) * u128::from(r.store_tenths)
            + u128::from(change_bytes) * u128::from(r.change_tenths);
        u64::try_from(tenths / 10).unwrap_or(u64::MAX).max(r.floor)
    }

    /// The memory ceiling for this verb.
    pub(crate) fn ceiling(self, store_bytes: u64, change_bytes: u64) -> u64 {
        ceiling_for(self.cost(store_bytes, change_bytes))
    }
}

/// The ceiling for `verb` run in `repo` (a fresh walk of the store; `None` for a verb that has no repository),
/// for a change of `change_bytes` (0 for a verb that does not read the change).
pub(crate) fn ceiling_in(
    verb: WriteVerb,
    repo: Option<&Path>,
    change_bytes: u64,
) -> Result<u64, SignerError> {
    let size = match repo {
        // `init` makes the store: there is nothing to walk yet, and the rule is flat.
        Some(repo) if verb != WriteVerb::Init => {
            store_size(repo).map_err(|e| SignerError::Unavailable(e.to_string()))?
        }
        _ => 0,
    };
    Ok(verb.ceiling(size, change_bytes))
}

#[cfg(test)]
mod tests;
