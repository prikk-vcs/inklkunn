//! **Whether a page has an imported change, for the page's own view** (maintenance N-1; M67; RFC 007 D-3): the notice the history
//! page says (*Imported from {origin} on {date}*, the state of the checksums, the licence when it is the admin's word) is said where the
//! page is read, for a page that has an imported change and for no other.
//!
//! # The rule
//!
//! **A page has an imported change when one of the changes that wrote its path is a change whose message records an import** (the
//! provenance the history page reads, [`Provenance::Recorded`] with an [`Imported`](super::Imported)). The writers are the writes
//! index's ([`super::writes`]), followed back from the view's tip as the index's own reader follows them:
//!
//! - the newest change that wrote the path, then the one before it, and so on to the path's first writer, **every one of them and not
//!   only the one that wrote the text now**: a page that was imported and edited since still has an imported change, as the history
//!   page's own rows say;
//! - a change that **moved** the path here without touching its bytes (a pure rename) is one of the writers, and the walk goes on
//!   under the path the file came from, as [`ReadService::text_at`] follows a renamed page back; and a removal of the path is one of its
//!   changes too, so that a page removed and made again has the changes of its history, as the history page lists them.
//!
//! The newest imported writer's notice is the one given (the history page gives the newest imported row's).
//!
//! # What is looked at, and never what is not
//!
//! **Only the writes index and the view's log window, held per tip.** No `show` and no [`ReadService::touches_of`] is made for
//! this: the index (one row per path per block) says who wrote the path, and the window (every block of the view's log, as far as it is
//! read, with its message already read once and kept per tip, the history page's own) says whether a block's message records an
//! import. A change's number is the key of both.
//!
//! # When the index cannot decide, the notice is omitted
//!
//! [`PageImport::Unsettled`] is **never a wrong notice and never a wrong absence**: the page is shown without the notice, as
//! it was before M67, and the next view tries again. It is the answer while the index is **being built** (it does not reach the view's
//! tip yet: the view builds on within the request's budget and the requests after it go on, so it lasts a few views, not for ever), and
//! for a path that **more changes than the index lists may have written** (`more`) or that an **import block may or may not have
//! written** (an unreadable operation, a change too large to list), which are answered only when an imported writer is found anyway.
//! The bounds below make it the answer too, and say so in their words; **none of them is reached by a page that is not
//! written more than [`MAX_IMPORT_LINEAGE`] times, in a log not longer than [`MAX_WINDOW`] blocks**.
//!
//! # The cost of one view, stated
//!
//! (Every read of a view begins with its tip, which is held for [`ReadConfig::tip_ttl`](super::ReadConfig::tip_ttl) and costs one
//! `branch list` and one one-block `log` when it is not; that is the page's own read's, and is not counted below.)
//!
//! - **A wiki whose log holds no import** (nearly every wiki): the window of the tip, which the history page, the change feed and
//!   the index's own build hold as well and which is read **once per tip** (one `log`, 200 blocks, shared); a wiki of more than 200
//!   blocks reads the log once more, to its [`MAX_WINDOW`] blocks, **once per tip**, because an import may be older than the first
//!   200. Nothing of the index is asked: the answer is *no*, and **no further prikk call is made for the view**.
//! - **A wiki whose log holds an import**: the same window, and the writes index **brought to the view's tip** within a request's budget
//!   ([`super::DEFAULT_REQUEST_BUDGET`] and [`super::MAX_INDEXED_SHOWS`]: about a second at the most, and the blocks it builds are
//!   kept for ever, one `show` for each block that the index did not hold), then at most [`MAX_IMPORT_LINEAGE`] indexed lookups
//!   of the store (no process) and as many reads of the held window. Once the index reaches the tip, a view costs those lookups and
//!   **no prikk call**, and a new block costs the index one `show` and the window one `log` per tip.
//! - **A page view therefore costs at most: one `log` per tip (two for a log of over 200 blocks), a request's one-second budget of the
//!   index's own build until it reaches the tip, and [`MAX_IMPORT_LINEAGE`] store lookups.** The window is held per tip, the index per
//!   block, and a view that finds both held makes no call of prikk's. **Nothing is cached per view**: the answer is recomputed from the
//!   held window and the stored index each time (a few lookups), so a hide, a restore or a rebuilt index is never answered from a stale
//!   result.
//!
//! The index is built here **whether or not anything is hidden**, as for the form of a hide (it is derived and kept). Only a wiki
//! whose log holds an import ever asks for it, and the notice of a page of such a wiki is omitted until the index reaches the tip.

use inklkunn_signer::message::ImportNotice;
use inklkunn_store::{LastWrite, MaybeWriter, WikiRecord, WriteKind};

use super::history::{ChangeInfo, DEFAULT_WINDOW, Hold, MAX_WINDOW, Provenance, Window};
use super::{ReadError, ReadService};

/// The most writers of one path (and the most may-have-written changes that are looked at) one view follows back. A page written more
/// often is [`PageImport::Unsettled`], unless an imported change is found before the bound.
pub const MAX_IMPORT_LINEAGE: usize = 512;

/// What the writes index and the held log say of a page's imported changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageImport {
    /// One of the page's changes records an import: the newest such change's notice.
    Imported(Box<ImportNotice>),
    /// **None of them does**: the log holds no import, or none of the page's writers is one. The page shows nothing.
    NotImported,
    /// The index (or the log, or the store) cannot say now: the notice is **omitted** and nothing is claimed. See the module's account.
    Unsettled,
}

/// The notice a change's message records, when it records an import.
fn notice_of(change: &ChangeInfo) -> Option<&ImportNotice> {
    match &change.provenance {
        Provenance::Recorded {
            imported: Some(imported),
            ..
        } => Some(&imported.notice),
        _ => None,
    }
}

/// The number of the oldest change of the window that records an import.
fn oldest_import(window: &Window) -> Option<u64> {
    window
        .infos()
        .iter()
        .filter(|change| notice_of(change).is_some())
        .map(|change| change.number)
        .min()
}

/// The change of the window with this number (the log is a line, so the place is a subtraction; a log whose numbers do not run on is
/// searched).
fn change_numbered(window: &Window, number: u64) -> Option<&ChangeInfo> {
    let infos = window.infos();
    let place = infos
        .first()
        .and_then(|top| top.number.checked_sub(number))
        .and_then(|from_top| usize::try_from(from_top).ok());
    place
        .and_then(|at| infos.get(at))
        .filter(|change| change.number == number)
        .or_else(|| infos.iter().find(|change| change.number == number))
}

/// What a change of the page's lineage is.
enum Looked {
    /// It records an import.
    Imported(ImportNotice),
    /// It does not.
    Plain,
    /// The log, as far as it is read, does not hold it: nothing can be said.
    Unknown,
}

/// The log window of one page view, and the oldest import it holds: read once (the held window of the tip), widened **once** when the
/// walk goes back past it.
struct Log<'a> {
    service: &'a ReadService,
    wiki: &'a WikiRecord,
    tip: &'a super::Tip,
    window: std::sync::Arc<Window>,
    /// The number of the oldest change that records an import in `window`.
    oldest: Option<u64>,
}

impl Log<'_> {
    /// The change numbered `number`, widening the window once to [`MAX_WINDOW`] blocks when it is older than the window.
    fn look(&mut self, number: u64) -> Result<Looked, ReadError> {
        if change_numbered(&self.window, number).is_none()
            && !self.window.is_complete()
            && self.window.infos().len() < MAX_WINDOW
        {
            self.window = self
                .service
                .window_held(self.wiki, self.tip, MAX_WINDOW, Hold::Keep)?;
            self.oldest = oldest_import(&self.window);
        }
        Ok(match change_numbered(&self.window, number) {
            Some(change) => match notice_of(change) {
                Some(notice) => Looked::Imported(notice.clone()),
                None => Looked::Plain,
            },
            None => Looked::Unknown,
        })
    }

    /// Whether every change older than the one numbered `before` is known not to record an import: the whole log is read, and its
    /// oldest import is not older than that.
    fn none_older_than(&self, before: u64) -> bool {
        self.window.is_complete() && self.oldest.is_none_or(|oldest| before <= oldest)
    }
}

impl ReadService {
    /// **Whether the page at `path` of `view` (the default view for `None`) has an imported change, and the notice of the newest one**
    /// (see the module's account for the rule, what is read and the cost of one view). **Never fails and never claims what is not
    /// known**: whatever cannot be read now is [`PageImport::Unsettled`], and the page is shown without the notice.
    pub fn page_import(&self, wiki: &WikiRecord, view: Option<&str>, path: &str) -> PageImport {
        self.page_import_of(wiki, view, path)
            .unwrap_or(PageImport::Unsettled)
    }

    fn page_import_of(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        path: &str,
    ) -> Result<PageImport, ReadError> {
        let tip = self.tip(wiki, view)?;
        let view = tip.view().to_owned();
        let mut window = self.window_held(wiki, &tip, DEFAULT_WINDOW, Hold::Keep)?;
        let mut oldest = oldest_import(&window);
        if oldest.is_none() && !window.is_complete() {
            // An import may be older than the newest blocks the window holds: the log is read to its bound, once for the tip.
            window = self.window_held(wiki, &tip, MAX_WINDOW, Hold::Keep)?;
            oldest = oldest_import(&window);
        }
        if oldest.is_none() {
            // No import in the log: nothing of the index is asked. A log longer than the bound may hold one beyond it.
            return Ok(if window.is_complete() {
                PageImport::NotImported
            } else {
                PageImport::Unsettled
            });
        }
        let budget = self.request_budget();
        if !self.warm_writes_of(wiki, &view, &budget)? {
            return Ok(PageImport::Unsettled);
        }
        let failed = |e| self.writes_failed(e);
        // The generation is read before anything of the index, and again after its rows (see the writes module's account).
        let generation = self
            .derived
            .writes_generation(&wiki.id, &view)
            .map_err(failed)?;
        let Some(state) = self.derived.writes_state(&wiki.id, &view).map_err(failed)? else {
            return Ok(PageImport::Unsettled);
        };
        let Some(at) = self
            .derived
            .indexed_block(&wiki.id, &view, tip.block_id())
            .map_err(failed)?
        else {
            return Ok(PageImport::Unsettled);
        };
        let mut log = Log {
            service: self,
            wiki,
            tip: &tip,
            window,
            oldest,
        };
        // `Some(true)` when something that may have written the path records an import and the index cannot say it did not.
        let mut uncertain = false;
        let (mut path, mut number) = (path.to_owned(), at.number);
        let mut found = None;
        let mut settled = false;
        for _ in 0..MAX_IMPORT_LINEAGE {
            if log.none_older_than(number.saturating_add(1)) {
                settled = true;
                break;
            }
            let writers = self
                .derived
                .last_writes(&wiki.id, &view, &path, number)
                .map_err(failed)?;
            // More may-have-written changes than are listed: any of the unlisted may record an import.
            uncertain |= writers.more;
            for MaybeWriter { number: maybe, .. } in &writers.maybes {
                match log.look(*maybe)? {
                    Looked::Imported(_) | Looked::Unknown => uncertain = true,
                    Looked::Plain => {}
                }
            }
            let Some(LastWrite {
                number: wrote,
                kind,
            }) = writers.last
            else {
                // No row of the path at or before here: if the index begins at the view's first block, nothing wrote it before.
                settled = state.genesis;
                break;
            };
            match log.look(wrote)? {
                Looked::Imported(notice) => {
                    found = Some(notice);
                    break;
                }
                Looked::Plain => {}
                Looked::Unknown => break,
            }
            match kind {
                WriteKind::Wrote | WriteKind::Deleted => {}
                WriteKind::Carried { from } => path = from,
                // A row that is no certain one is never the last (see the writes module).
                WriteKind::Maybe | WriteKind::Opaque => break,
            }
            match wrote.checked_sub(1).filter(|before| *before > 0) {
                Some(before) => number = before,
                // The first block of the view.
                None => {
                    settled = true;
                    break;
                }
            }
        }
        let now = self
            .derived
            .writes_generation(&wiki.id, &view)
            .map_err(failed)?;
        if now != generation {
            return Ok(PageImport::Unsettled);
        }
        Ok(match found {
            Some(notice) => PageImport::Imported(Box::new(notice)),
            None if settled && !uncertain => PageImport::NotImported,
            None => PageImport::Unsettled,
        })
    }
}

#[cfg(test)]
mod tests;
