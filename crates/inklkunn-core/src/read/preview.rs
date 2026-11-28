//! What a proposal's pages need of the read path (RFC 004 D-2, D-3; handoff 004 T3): a page's source **at a
//! block** (the base a proposal was written against, which is not the tip any more once the view moved) and a
//! page's **preview** (source text that is not in the repository, drawn exactly as the page would be and
//! sanitized by the same pass).
//!
//! Both are reads. Neither writes, neither caches: a preview is the text one person is typing, and the base
//! of a proposal is read once per page view.

use std::collections::BTreeSet;

use inklkunn_markup::path::title_to_path;
use inklkunn_prikk::{Point, StorageError};

use inklkunn_store::{DerivedHeading, IndexEntry, WikiRecord};

use super::text::FileAt;
use super::writes::RequestBudget;
use super::{PageProblem, ReadError, ReadService, SafeHtml, Tip};
use crate::knowledge::{MAX_FILE_BYTES, Readability, Unreadable, readability};
use crate::read::Presentation;
use crate::tombstone::Mark;

/// A page drawn from text that is not in the repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    /// The page's body, sanitized.
    pub html: SafeHtml,
    /// The page's headings.
    pub toc: Vec<DerivedHeading>,
}

impl ReadService {
    /// The file at `path` as it was at the block `block_id`, as text. `Ok(None)` when there was no such file
    /// then, or it is not text. A file larger than a page may be is an error (it could not be read), not a
    /// missing file. **A text that moderation hides is an error too** ([`PageProblem::Hidden`]), whichever block wrote it
    /// (RFC 006 D-8; INV-13): this reads through [`ReadService::text_at`] and gives none of it. A surface that says that the text
    /// is hidden, rather than that it could not be read, asks [`ReadService::text_at`] itself. **One lookup, with the budget of one
    /// request for itself** (*per call*: the callers that read many files at a proposal's base call it for each, correction Q-3).
    pub fn source_at(
        &self,
        wiki: &WikiRecord,
        block_id: &str,
        path: &str,
    ) -> Result<Option<String>, ReadError> {
        match self.file_at(
            wiki,
            None,
            block_id,
            path,
            self.config.page_max_bytes,
            &self.request_budget(),
        )? {
            FileAt::Held(bytes) => Ok(String::from_utf8(bytes).ok()),
            FileAt::Missing => Ok(None),
            FileAt::TooLarge(refused) => Err(self.storage_error(wiki, refused)),
            FileAt::Hidden(_) => Err(ReadError::PageUnreadable(PageProblem::Hidden)),
        }
    }

    /// [`ReadService::source_at`] for a surface that **says that the text is hidden** instead of failing: the text, or the
    /// hiding of the text (`Err`), and never both. What a proposal's page reads the text it was written against by: the text is
    /// then said to be hidden, with its tombstone, and the change is shown without it. **One lookup, with the budget of one request
    /// for itself** (*per call*, correction Q-3).
    pub fn source_or_hidden(
        &self,
        wiki: &WikiRecord,
        block_id: &str,
        path: &str,
    ) -> Result<Result<Option<String>, Box<Mark>>, ReadError> {
        self.source_or_hidden_within(wiki, block_id, path, &self.request_budget())
    }

    /// [`ReadService::source_or_hidden`] drawing from the budget of the request that asks.
    pub(super) fn source_or_hidden_within(
        &self,
        wiki: &WikiRecord,
        block_id: &str,
        path: &str,
        budget: &RequestBudget,
    ) -> Result<Result<Option<String>, Box<Mark>>, ReadError> {
        match self.file_at(
            wiki,
            None,
            block_id,
            path,
            self.config.page_max_bytes,
            budget,
        )? {
            FileAt::Held(bytes) => Ok(Ok(String::from_utf8(bytes).ok())),
            FileAt::Missing => Ok(Ok(None)),
            FileAt::TooLarge(refused) => Err(self.storage_error(wiki, refused)),
            FileAt::Hidden(mark) => Ok(Err(mark)),
        }
    }

    /// **Does the wiki read the knowledge file at `path` at the block `block_id`?** Decided from the file's size (`stat`) and its raw
    /// bytes, never from text that has to decode first ([`readability`]): a file that is not UTF-8, or over what a knowledge file
    /// may be, is [`Readability::Unreadable`] here and not an error (G-T6 correction S-2; [`ReadService::source_at`] answers the
    /// first with nothing and the second with an error, so a caller that asked it could not tell *absent* from *unreadable*). Only
    /// the first [`MAX_FILE_BYTES`] of a file are ever read. `Ok(None)` when there was no such file then.
    pub fn knowledge_readability_at(
        &self,
        wiki: &WikiRecord,
        block_id: &str,
        path: &str,
    ) -> Result<Option<Readability>, ReadError> {
        let repo = self.layout.repo_dir(&wiki.id);
        let point = Point::Block(block_id.to_owned());
        let meta = match self.storage.stat(&repo, &point, path) {
            Ok(meta) => meta,
            Err(StorageError::Refused { .. }) => return Ok(None),
            Err(e) => return Err(self.storage_error(wiki, e)),
        };
        if meta.size > MAX_FILE_BYTES as u64 {
            return Ok(Some(Readability::Unreadable(Unreadable::TooLong)));
        }
        match self.bytes_for_readability(&repo, &point, path, MAX_FILE_BYTES as u64) {
            Ok(bytes) => Ok(Some(readability(path, meta.size, &bytes))),
            // It is there (`stat` found it), is within the bound, and its bytes cannot be had: nothing is known of it, and a
            // file nothing is known of is not one the wiki reads.
            Err(StorageError::Refused { .. }) => {
                Ok(Some(Readability::Unreadable(Unreadable::NotText)))
            }
            Err(e) => Err(self.storage_error(wiki, e)),
        }
    }

    /// Is there a file at `path` at the block `block_id`, **whatever it holds** (text or not, of any size)? What a removal of a
    /// path the read path does not render needs to know (a path below `governance/` that a repair removes, handoff G-T1
    /// correction D-1): that there is something to remove, never its text. A directory is no file: the listing names files,
    /// and a path that is only a directory's name is `false`.
    pub fn file_exists_at(
        &self,
        wiki: &WikiRecord,
        block_id: &str,
        path: &str,
    ) -> Result<bool, ReadError> {
        let repo = self.layout.repo_dir(&wiki.id);
        match self
            .storage
            .stat(&repo, &Point::Block(block_id.to_owned()), path)
        {
            Ok(_) => Ok(true),
            Err(StorageError::Refused { .. }) => Ok(false),
            Err(e) => Err(self.storage_error(wiki, e)),
        }
    }

    /// Every file under `pages/` at the block `block_id`. What a proposal's new paths are judged against.
    pub fn page_paths_at(
        &self,
        wiki: &WikiRecord,
        block_id: &str,
    ) -> Result<BTreeSet<String>, ReadError> {
        let repo = self.layout.repo_dir(&wiki.id);
        let point = Point::Block(block_id.to_owned());
        let tree = self
            .storage
            .tree(&repo, &point, Some("pages"))
            .map_err(|e| self.storage_error(wiki, e))?;
        Ok(tree
            .entries
            .into_iter()
            .filter(|e| e.kind == "file")
            .map(|e| e.path)
            .collect())
    }

    /// Draw `text` as the page titled `title` stored at `path` would be drawn at the tip of the view (the
    /// default view when `None`): its links resolved against the tip's titles, its includes read at the tip,
    /// and the result through the sanitizer. A text whose frontmatter is not readable is
    /// [`ReadError::PageUnreadable`]; nothing is kept.
    pub fn preview(
        &self,
        wiki: &WikiRecord,
        view: Option<&str>,
        path: &str,
        title: &str,
        text: &str,
        presentation: &dyn Presentation,
    ) -> Result<Preview, ReadError> {
        title_to_path(title).map_err(ReadError::InvalidTitle)?;
        let tip: Tip = self.tip(wiki, view)?;
        let index = self.index_at(wiki, &tip)?;
        let entry = IndexEntry {
            path: path.to_owned(),
            title: title.to_owned(),
            aliases: Vec::new(),
            redirect: None,
            page_id: None,
            kind: "page".to_owned(),
            problem: None,
        };
        // The includes of a draft are read at the tip, which cannot be hidden.
        let included = |e: &IndexEntry| self.read_text(wiki, &tip, &e.path);
        // A draft's images are not decided: the preview shows its words, and the page it becomes is decided when it is a page.
        let (row, _) = self.render_text(&index, &entry, presentation, text, &included, None)?;
        Ok(Preview {
            html: self.sanitizer.clean(&row.html),
            toc: row.toc,
        })
    }
}
