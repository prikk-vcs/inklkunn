//! `inklkunn compact`: the store, written again without the free pages that held removed text (RFC 013 D-6, D-10).
//!
//! **Offline**: refused while anything has the store open (a running `serve`, a backup, another command). **Audited** like every
//! operator act. **It merges the search index, then compacts the file**, and says what each took (RM-H10: the merge of the index holds
//! the write lock for as long as it takes, which grows with the whole store, so it is not part of the online removal). A removal that
//! finishes, and an account deletion (R7-10), makes the store *due for compaction since &lt;the removal or the deletion&gt;*, which is a
//! fact of the store's own rows; the outcome of either and `inklkunn status` name it, as one fact, until `inklkunn compact` has run, and
//! `backup` merges its copy while it is due.

use std::io::Write;

use inklkunn_store::{AuditEvent, AuditOutcome, AuditSink, DueBy, compact_offline};

use crate::admin::existing_store;
use crate::config::Settings;

const PRINCIPAL: &str = "system:operator-cli";

/// When the store became due for compaction, and by what (a removal, or an account deletion): **read from the store's own rows**
/// (RM-H10, R7-10). The fact is written in the transaction of the rewrite or of the deletion's first step, so the notice cannot be lost
/// with a file, and `backup` reads the same fact from its copy. `None` where neither has happened since the last compaction, or the
/// store cannot be read.
pub(crate) fn due(settings: &Settings) -> Option<(i64, DueBy)> {
    existing_store(settings)
        .ok()?
        .compaction_due()
        .ok()
        .flatten()
}

/// The sentence `status` and the outcome of a removal or of an account deletion say while compaction is due: it names what made the
/// store due, and a deletion is not called a removal.
pub(crate) fn due_sentence(since: i64, by: &DueBy) -> String {
    let what = match by {
        DueBy::Removal(act) => format!("removal {act}"),
        DueBy::AccountDeletion(account) => format!("account deletion {account}"),
    };
    format!(
        "compaction due since {} ({what}): the store's free pages and the search index's old segments may still hold removed text; stop `serve` and run `inklkunn compact` (a backup taken before then merges its own copy)",
        crate::backup::archive::utc(since)
    )
}

/// **What an outcome says of what the removal did not reach** (RFC 013 D-10), in the plan's words and in this order: the list, then the
/// date before which every backup, export and archive is to be destroyed (each holds the content, and a restore of one brings it back).
/// Said by `wiki remove` and by `account delete` where they end.
pub(super) fn not_reached(out: &mut dyn std::io::Write, at: i64) {
    let _ = writeln!(out, "What this removal does not reach:");
    for line in inklkunn_core::removal::NOT_REACHED {
        let _ = writeln!(out, "  - {line}");
    }
    let _ = writeln!(
        out,
        "Destroy every backup, export and archive made before {}: each still holds what was removed, and a restore of one brings it back.",
        crate::backup::archive::utc(at)
    );
}

/// `compact`.
pub(crate) fn command(
    settings: &Settings,
    now: i64,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let path = settings.store_path();
    let fail = |err: &mut dyn Write, why: &str| {
        let _ = writeln!(err, "inklkunn: {why}");
        1
    };
    // The trail first: if it cannot take the event, nothing is done.
    let store = match existing_store(settings) {
        Ok(s) => s,
        Err(why) => return fail(err, &why),
    };
    let event = |outcome: AuditOutcome, detail: &str| {
        AuditEvent::new(now, PRINCIPAL, "store-compact", "store", outcome, detail)
    };
    if let Err(e) = store.record(&event(AuditOutcome::Allowed, "begun")) {
        return fail(
            err,
            &format!("the audit trail could not be written ({e}); nothing was done"),
        );
    }
    // The connection above is closed before the store is taken exclusively.
    drop(store);
    match compact_offline(&path, now) {
        Ok(done) => {
            if let Ok(store) = existing_store(settings) {
                let _ = store.record(&event(AuditOutcome::Allowed, "done"));
            }
            let merged = done
                .optimize_millis
                .map_or("no search index".to_owned(), |ms| format!("{ms} ms"));
            let _ = writeln!(
                out,
                "compacted the store: the search index was merged ({merged}), the file was written again ({} ms); {} bytes before, {} bytes after; no free page of it holds what it held",
                done.vacuum_millis, done.before, done.after
            );
            0
        }
        Err(why) => {
            if let Ok(store) = existing_store(settings) {
                let _ = store.record(&event(AuditOutcome::Failed, "not done"));
            }
            fail(err, &why.to_string())
        }
    }
}
