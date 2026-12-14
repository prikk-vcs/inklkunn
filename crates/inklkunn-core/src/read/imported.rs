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
//! # When the index cannot answer, the notice is omitted
//!
//! [`PageImport::Unsettled`] is **never a wrong notice and never a wrong absence**: the page is shown without the notice, as it
//! was before M67, and the next view tries again. It is the answer while the index is **not built to the view's tip** (a view of the
//! page **asks** the background build, once, and never builds: S-1; the notice appears on the first view after the background has
//! built, a few views, not for ever), and for a path that **more changes than the index lists may have written** (`more`) or that an
//! **import block may or may not have written** (an unreadable operation, a change too large to list), which are answered only when an
//! imported writer is found anyway. The bounds below make it the answer too, and say so in their words; **none of them is reached by a
//! page that is not written more than [`MAX_IMPORT_LINEAGE`] times, in a log not longer than [`MAX_WINDOW`] blocks**.
//!
//! # A reader never waits for an index build (S-1)
//!
//! **A page view does not build the writes index, not a block of it, not within a budget.** It asks, and it does not wait:
//!
//! - **The reader's ask.** When the log holds an import and the index does not reach the view's tip, the view calls
//!   [`WritesBackground::ask`](super::WritesBackground::ask) once with [`AskedFor::Reader`] (the same ask a reader who met *not
//!   checked yet* makes) and answers [`PageImport::Unsettled`]. The binary's worker builds the index in short bounded steps, niced,
//!   one prikk process at a time, and hears a reader's ask once a pause. A service **with no background build** (a service no server
//!   runs) asks nothing and builds nothing: the page is shown without the notice.
//! - **Before any view.** The background build is also asked **after a seal** ([`ReadService::ask_writes_after_seal`]: off the
//!   request path, by the follow-up worker) for a wiki whose index is its work, a hide in force or a log that records an import, by
//!   the one rule the background step decides by (`ReadService::index_is_background_work`); a seal drops the wiki's held windows, so
//!   the seal's ask reads the log once for the new tip (one `log`; held, so the next view finds it). And **at start-up**
//!   ([`ReadService::resume_writes_for_imports`]) it is asked for **every wiki** ([`AskedFor::Import`]), and **nothing is read before
//!   the server listens**: the background step decides, one wiki at a time after the server listens, niced and one prikk process at
//!   a time. It reads the default view's window (one `log`) and is idle for a wiki whose log records no import and in which nothing
//!   is hidden: no index built, no row written, nothing left asked.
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
//! - **A wiki whose log holds an import, the index not at the tip yet:** the same window, one indexed read of the store (the index's
//!   head, no process), and **one ask of the background build** (a call that never blocks). **No `show`, no `log` beyond the window,
//!   no index block is built, and the view does not wait**: the notice is omitted. The index is built **by the background**, in steps of
//!   [`BACKGROUND_STEP_SHOWS`](super::BACKGROUND_STEP_SHOWS) blocks that cost a process (one `show` each), kept for ever.
//! - **A wiki whose log holds an import, the index at the tip:** the same window, then at most [`MAX_IMPORT_LINEAGE`] indexed lookups
//!   of the store (no process) and as many reads of the held window. **No prikk call.** A new block costs the window one `log` per tip
//!   and the background one `show` (it is asked after the seal).
//! - **A page view therefore costs at most: one `log` per tip (two for a log of over 200 blocks), one ask of the background and
//!   [`MAX_IMPORT_LINEAGE`] store lookups: never an index build, never a `show`.** The window is held per tip, the index per block, and
//!   a view that finds both held makes no call of prikk's. **Nothing is cached per view**: the answer is recomputed from the held
//!   window and the stored index each time (a few lookups), so a hide, a restore or a rebuilt index is never answered from a stale
//!   result.
//!
//! The index is built here **whether or not anything is hidden**, as for the form of a hide (it is derived and kept), and only for a
//! wiki whose log holds an import: the notice of a page of such a wiki is omitted until the background has brought the index to the
//! tip.

use inklkunn_signer::message::ImportNotice;
use inklkunn_store::{LastWrite, MaybeWriter, WikiRecord, WriteKind};

use super::history::{ChangeInfo, DEFAULT_WINDOW, Hold, MAX_WINDOW, Provenance, Window};
use super::{AskedFor, ReadError, ReadService};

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

    /// The log window of `tip` (read once per tip, held as `hold` says) and the number of the oldest change in it that records an
    /// import: the window of the default size, then, when it holds none and does not reach the log's first block, the log to its
    /// bound, once for the tip.
    pub(super) fn import_window(
        &self,
        wiki: &WikiRecord,
        tip: &super::Tip,
        hold: Hold,
    ) -> Result<(std::sync::Arc<Window>, Option<u64>), ReadError> {
        let mut window = self.window_held(wiki, tip, DEFAULT_WINDOW, hold)?;
        let mut oldest = oldest_import(&window);
        if oldest.is_none() && !window.is_complete() {
            // An import may be older than the newest blocks the window holds: the log is read to its bound, once for the tip.
            window = self.window_held(wiki, tip, MAX_WINDOW, hold)?;
            oldest = oldest_import(&window);
        }
        Ok((window, oldest))
    }

    /// Whether the log of `tip` records an import, **as the background build decides whether a wiki with no hide in force is its
    /// work** (S-1): the held window of the tip, read once for the tip when it is not held (the window a page view wants too). A log
    /// longer than the bound whose first blocks hold none is *no*.
    pub(super) fn log_records_import(
        &self,
        wiki: &WikiRecord,
        tip: &super::Tip,
    ) -> Result<bool, ReadError> {
        Ok(self.import_window(wiki, tip, Hold::Keep)?.1.is_some())
    }

    /// Whether a window **held now** for the view records an import (memory only: no call of prikk's, no tip). What the background
    /// step looks at for a view other than the default one (`ReadService::index_is_background_work`).
    pub(super) fn held_import_in(&self, wiki: &WikiRecord, view: &str) -> bool {
        !self.is_paused(&wiki.id) && self.history.held_window_records_import(&wiki.id, view)
    }

    /// **A seal moved the wiki's tip: ask the background build for the wiki's writes index if the index is its work** (S-1, T-2):
    /// **a hide in force or a log that records an import**, by the one rule the background step decides by
    /// (`ReadService::index_is_background_work`), so that the notice of an imported page (and the old versions of a hidden
    /// wiki's pages) are there when the next reader comes and no reader waits for them. Meant for the worker that runs after a seal,
    /// **off the request path**: the seal dropped the wiki's held windows, so a wiki with no hide in force has its log read once for
    /// the new tip (one `log` of the default view's window, widened once for a log longer than that; held, and the next page view
    /// finds it); a wiki with a hide in force reads nothing more than the tip. Nothing is asked of a wiki that has neither, and
    /// nothing when this service has no background build. Best effort: a read that fails asks nothing, and the first page view of the
    /// wiki asks.
    pub fn ask_writes_after_seal(&self, wiki: &WikiRecord) {
        if self.writes_background.is_none() {
            return;
        }
        let asked_for = (|| {
            let hidden = self.content_hidden(wiki)?;
            let tip = self.tip(wiki, None)?;
            let work = self.index_is_background_work(wiki, &wiki.default_view, &tip, hidden)?;
            Ok::<_, ReadError>(work.then_some(if hidden {
                AskedFor::Hide
            } else {
                AskedFor::Import
            }))
        })();
        if let Ok(Some(why)) = asked_for {
            self.ask_writes_background(wiki, why);
        }
    }

    /// **The server is starting: ask the background build for the wiki, whatever it holds** (T-1). `true` when it was asked for,
    /// `false` for a service with no background build. **Nothing is read here** (no `branch list`, no `log`: a read of one log per
    /// wiki before the server listens would cost a process each): the question *is the index this wiki's work?* is the background
    /// step's, taken after the server listens, one wiki at a time, niced and one prikk process at a time. The step reads the default
    /// view's window once (`ReadService::index_is_background_work`) and is [`BackgroundStep::Idle`](super::BackgroundStep::Idle)
    /// for a wiki whose log records no import and in which nothing is hidden: no index is built and no row written. A wiki in which a
    /// hide is in force is asked for here as well as by [`ReadService::resume_writes_background`]: the same task, asked for twice.
    pub fn resume_writes_for_imports(&self, wiki: &WikiRecord) -> bool {
        if self.writes_background.is_none() {
            return false;
        }
        self.ask_writes_background(wiki, AskedFor::Import);
        true
    }

    fn page_import_of(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        path: &str,
    ) -> Result<PageImport, ReadError> {
        let tip = self.tip(wiki, view)?;
        let view = tip.view().to_owned();
        let (window, oldest) = self.import_window(wiki, &tip, Hold::Keep)?;
        if oldest.is_none() {
            // No import in the log: nothing of the index is asked. A log longer than the bound may hold one beyond it.
            return Ok(if window.is_complete() {
                PageImport::NotImported
            } else {
                PageImport::Unsettled
            });
        }
        let failed = |e| self.writes_failed(e);
        // The generation is read before anything of the index, and again after its rows (see the writes module's account).
        let generation = self
            .derived
            .writes_generation(&wiki.id, &view)
            .map_err(failed)?;
        // The index is asked, never built: a view that finds it short asks the background build and leaves the notice out (S-1).
        let Some(state) = self.derived.writes_state(&wiki.id, &view).map_err(failed)? else {
            self.ask_writes_background(wiki, AskedFor::Reader);
            return Ok(PageImport::Unsettled);
        };
        let Some(at) = self
            .derived
            .indexed_block(&wiki.id, &view, tip.block_id())
            .map_err(failed)?
        else {
            self.ask_writes_background(wiki, AskedFor::Reader);
            return Ok(PageImport::Unsettled);
        };
        if state.head_block != tip.block_id() {
            self.ask_writes_background(wiki, AskedFor::Reader);
            return Ok(PageImport::Unsettled);
        }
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
