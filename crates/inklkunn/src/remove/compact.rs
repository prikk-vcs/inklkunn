//! `inklkunn compact`: the store, written again without the free pages that held removed text (RFC 013 D-6, D-10).
//!
//! **Offline**: refused while anything has the store open (a running `serve`, a backup, another command). **Audited** like every
//! operator act. A removal that finishes leaves *compaction due since &lt;the removal&gt;* in a file beside the store; the outcome of the
//! removal and `inklkunn status` name it until `inklkunn compact` has run.

use std::io::Write;
use std::path::{Path, PathBuf};

use inklkunn_store::{AuditEvent, AuditOutcome, AuditSink, compact_offline};

use crate::admin::existing_store;
use crate::config::Settings;

const PRINCIPAL: &str = "system:operator-cli";
const DUE_FORMAT: &str = "inklkunn-compaction-due/1";

/// The file that says the store is due for compaction.
pub(crate) fn due_path(store: &Path) -> PathBuf {
    let mut name = store.as_os_str().to_owned();
    name.push(".compaction-due");
    PathBuf::from(name)
}

/// Record that a removal (the act) finished at `at` and the store is due. Written once: the first removal since the last compaction
/// is the one named. A failure is not the removal's (the removal is finished): it is said in the log of the run by the caller's next
/// `status`, which reads the store's own tables as well.
pub(crate) fn mark_due(store: &Path, act: &str, at: i64) {
    let path = due_path(store);
    if path.exists() {
        return;
    }
    let _ = std::fs::write(&path, format!("{DUE_FORMAT}\nsince {at}\nact {act}\n"));
}

/// When the store became due for compaction, and by which removal.
pub(crate) fn due_since(store: &Path) -> Option<(i64, String)> {
    let text = std::fs::read_to_string(due_path(store)).ok()?;
    let mut lines = text.lines();
    if lines.next()? != DUE_FORMAT {
        return None;
    }
    let since = lines.next()?.strip_prefix("since ")?.parse().ok()?;
    let act = lines.next()?.strip_prefix("act ")?.to_owned();
    Some((since, act))
}

/// The sentence `status` and the outcome of a removal say while compaction is due.
pub(crate) fn due_sentence(since: i64, act: &str) -> String {
    format!(
        "compaction due since {} (removal {act}): the store's free pages may still hold removed text; stop `serve` and run `inklkunn compact`",
        crate::backup::archive::utc(since)
    )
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
    match compact_offline(&path) {
        Ok((before, after)) => {
            if let Ok(store) = existing_store(settings) {
                let _ = store.record(&event(AuditOutcome::Allowed, "done"));
            }
            let _ = std::fs::remove_file(due_path(&path));
            let _ = writeln!(
                out,
                "compacted the store: {before} bytes before, {after} bytes after; no free page of it holds what it held"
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
