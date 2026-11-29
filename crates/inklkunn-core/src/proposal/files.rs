//! What the files of a proposal may be and do (corrections P4 and P5): **the service's own rules**, applied to
//! every edit that reaches it, whatever surface sent it and including a rollback plan. A surface keeps its
//! checks as the first line (they say the same thing in its own words, earlier); these are the ones that hold.
//!
//! **Paths (P4).** Every file path and both ends of every rename are `pages/<path>.md`, ASCII, with no empty,
//! `.` or `..` part ([`inklkunn_markup::path::is_inside_pages`]). A path that is not in the repository at the
//! proposal's base is a *new* page, and a new page's path is exactly what its title gives
//! (`title_to_path(path_to_title(path))`), so that no two titles share a path and no path is a spelling the
//! wiki never writes. A new path may not collide on a case-insensitive file system (`collision_key`) with a
//! page that stays at the base, or with another new path of the same proposal.
//!
//! **Owned keys (P5).** The information at the top of a page has keys only the wiki's administrators may set
//! ([`OWNED_KEYS`]: `kind`, `visibility`, `system`). Any change to one counts: a new value, a removed key, a page
//! that carries one removed, a page that carries one renamed. The exception is the ruling D8: `kind: redirect` is
//! ordinary wiki work, so a page may become a redirect, or stop being one, for anyone who may propose.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use inklkunn_markup::frontmatter;
use inklkunn_markup::path::{collision_key, is_inside_pages, path_to_title, title_to_path};
use inklkunn_store::{ProposalId, RevisionContent, WikiRecord};

use super::{
    Action, BaseError, BaseSource, Invalid, Principal, ProposalError, ProposalService, Resource,
    Result,
};
use crate::governance::{ViewPlace, refuse_outside_default_view};
use crate::knowledge::check::{PageLookup, Pages};

/// The top-level keys of a page's information block that only an administrator may change.
pub const OWNED_KEYS: [&str; 3] = ["kind", "visibility", "system"];

/// The one `kind` anyone who may propose can set or clear (ruling D8), as the JSON text [`front_keys`] gives.
const FREE_KIND: &str = "\"redirect\"";

/// The top-level keys of the information at the top of `text` and what each is set to (as JSON text); empty
/// when the page has none, `None` when the information is not in the subset the wiki reads.
pub fn front_keys(text: &str) -> Option<BTreeMap<String, String>> {
    let (yaml, _, _) = frontmatter::split(text);
    let Some(yaml) = yaml else {
        return Some(BTreeMap::new());
    };
    match frontmatter::parse_yaml(yaml).ok()? {
        frontmatter::Value::Map(pairs) => Some(
            pairs
                .into_iter()
                .map(|(k, v)| (k, v.to_json().to_string()))
                .collect(),
        ),
        _ => Some(BTreeMap::new()),
    }
}

/// The owned keys that differ between `before` and `after` (keys as [`front_keys`] gives them), except a `kind`
/// that was and is either absent or `redirect` (ruling D8). A key left as it was is not a change.
pub fn changed_owned_keys(
    before: &BTreeMap<String, String>,
    after: &BTreeMap<String, String>,
) -> Vec<&'static str> {
    let free = |v: Option<&String>| v.is_none_or(|v| v == FREE_KIND);
    OWNED_KEYS
        .into_iter()
        .filter(|k| before.get(*k) != after.get(*k))
        .filter(|k| !(*k == "kind" && free(before.get(*k)) && free(after.get(*k))))
        .collect()
}

/// Is `path` a page path at all: inside `pages/` and a `.md` file?
pub fn is_page_path(path: &str) -> bool {
    is_inside_pages(path) && path.ends_with(inklkunn_markup::path::EXTENSION)
}

/// Is `path` under `attachments/` (a file or a sidecar)? What a proposal may only **remove** (RFC 011 D-6).
pub fn is_attachment_path(path: &str) -> bool {
    crate::read::attachment_rel(path).is_some()
}

/// The attachment a sidecar belongs to, as a repository path: `attachments/a.png` for `attachments/a.png.meta.yaml`. `None` for any
/// other path.
fn file_of_sidecar(path: &str) -> Option<&str> {
    path.strip_suffix(crate::read::SIDECAR_SUFFIX)
        .filter(|file| is_attachment_path(file))
}

/// **What a proposal may do to the attachments** (RFC 011 D-6, the syntactic part, which needs no repository): remove the file at
/// `attachments/{path}` together with its sidecar `{path}.meta.yaml`, and nothing else under `attachments/`. Every path is a name a
/// file may have ([`crate::read::attachment_path`]: the one rule of the file route and of a link), a write is refused (by the caller),
/// and **a sidecar is never removed alone**, so a file that is still served never loses its attribution (LIC-4). That a file's
/// sidecar, **when the base has one**, goes with it is [`ProposalService::judge_attachments`]'s, which asks the base.
pub(super) fn judge_attachment_removals(
    files: &[inklkunn_store::FileChange],
) -> std::result::Result<(), Invalid> {
    let removed: BTreeSet<&str> = files
        .iter()
        .map(|f| f.path.as_str())
        .filter(|p| is_attachment_path(p))
        .collect();
    for path in &removed {
        let (file, sidecar) = match file_of_sidecar(path) {
            Some(file) => (file, true),
            None => (*path, false),
        };
        let named = crate::read::attachment_rel(file)
            .and_then(crate::read::attachment_path)
            .is_some_and(|checked| checked == file);
        if !named {
            return Err(Invalid::AttachmentName);
        }
        if sidecar && !removed.contains(file) {
            return Err(Invalid::AttachmentSidecarAlone);
        }
    }
    Ok(())
}

/// Is `path` exactly what the title it spells gives?
fn is_canonical(path: &str) -> bool {
    path_to_title(path)
        .and_then(|title| title_to_path(&title).ok())
        .is_some_and(|canonical| canonical == path)
}

/// What a proposal's knowledge files (`given`: path and new text, `None` for a removal) come to against the base
/// (`was`: the text a path had there): refused when they set what only a curation proposal sets and the proposal is
/// not one ([`Invalid::KnowledgeCurated`]), refused when a change would have no line on the proposal's page
/// (`describe` is the page's own, [`crate::knowledge::summary::summarize`]; [`Invalid::KnowledgeNotShown`]): trust
/// never moves unseen, in a curation proposal least of all; and refused when a source link it adds is judged on a
/// wording no paragraph of its claim has in the proposal's result (`pages`, [`Invalid::KnowledgeUnjudged`]), or a
/// claim's status is (K33, [`Invalid::KnowledgeStatusUnjudged`]): a link first. A source file that moves a source to
/// another reference and leaves the check of the old one on it is refused too (K71,
/// [`Invalid::KnowledgeCheckUnstated`]): a check is the proposal's only when the day names the proposal itself
/// (`proposal`, K77).
pub(crate) fn knowledge_verdict(
    given: &[(String, Option<String>)],
    was: &dyn Fn(&str) -> Option<String>,
    proposal: &str,
    curation: bool,
    describe: crate::knowledge::summary::Describer<'_>,
    pages: &dyn Pages,
) -> std::result::Result<(), Invalid> {
    if !curation && !crate::knowledge::check::curated_by(given, was).is_empty() {
        return Err(Invalid::KnowledgeCurated);
    }
    // A retirement says why, in any proposal (RFC 006 D-10).
    if !crate::knowledge::check::retired_unexplained(given, was).is_empty() {
        return Err(Invalid::KnowledgeRetiredUnexplained);
    }
    // A source found elsewhere carries no check of its old reference, in any proposal (K71).
    if !crate::knowledge::check::carried_by(given, was, proposal).is_empty() {
        return Err(Invalid::KnowledgeCheckUnstated);
    }
    if !crate::knowledge::summary::undescribed_by(given, was, describe).is_empty() {
        return Err(Invalid::KnowledgeNotShown);
    }
    let unjudged = crate::knowledge::check::unjudged_by(given, was, pages);
    if unjudged.iter().any(|u| u.source.is_some()) {
        return Err(Invalid::KnowledgeUnjudged);
    }
    if !unjudged.is_empty() {
        return Err(Invalid::KnowledgeStatusUnjudged);
    }
    Ok(())
}

/// The pages of a proposal's result, as the service can know them without a tree: the pages it writes, a rename moving
/// a page, a removal taking one out, and every other page as the base had it (read lazily, once). A read the base could
/// not answer is kept in `failure`, never taken for a missing page. **The one reading of a proposal's pages** (handoff
/// 005 corrections, fourth round, K34): the service's checks at submit, at every revision and at acceptance, and the
/// proposal page's lines, all ask these, so the page cannot say what the submission refuses.
pub struct ProposedPages<'a> {
    bases: &'a dyn BaseSource,
    wiki: &'a WikiRecord,
    content: &'a RevisionContent,
    memo: RefCell<BTreeMap<String, Option<String>>>,
    /// The first read the base could not answer.
    pub failure: RefCell<Option<BaseError>>,
}

impl<'a> ProposedPages<'a> {
    /// The pages of `content`'s result on `wiki`, the base read through `bases`.
    pub fn new(
        bases: &'a dyn BaseSource,
        wiki: &'a WikiRecord,
        content: &'a RevisionContent,
    ) -> ProposedPages<'a> {
        ProposedPages {
            bases,
            wiki,
            content,
            memo: RefCell::new(BTreeMap::new()),
            failure: RefCell::new(None),
        }
    }

    fn failed(&self, e: BaseError) {
        self.failure.borrow_mut().get_or_insert(e);
    }

    /// The file the proposal writes at `path`: `Some(None)` for a removal, `None` when it does not write it.
    fn written(&self, path: &str) -> Option<Option<&str>> {
        self.content
            .files
            .iter()
            .find(|f| f.path == path)
            .map(|f| f.text.as_deref())
    }

    fn base_text(&self, path: &str) -> Option<String> {
        if let Some(found) = self.memo.borrow().get(path) {
            return found.clone();
        }
        let found = match self.bases.page_text(self.wiki, &self.content.base, path) {
            Ok(text) => text,
            Err(e) => {
                self.failed(e);
                None
            }
        };
        self.memo
            .borrow_mut()
            .insert(path.to_owned(), found.clone());
        found
    }
}

impl Pages for ProposedPages<'_> {
    fn with_id(&self, id: &str) -> PageLookup {
        let mut at: BTreeSet<String> = BTreeSet::new();
        // The pages the proposal writes.
        for file in self.content.files.iter().filter(|f| is_page_path(&f.path)) {
            if file
                .text
                .as_deref()
                .and_then(crate::knowledge::compose::page_id_of)
                .as_deref()
                == Some(id)
            {
                at.insert(file.path.clone());
            }
        }
        // The pages the base has with the id, where the proposal leaves them: moved, written over or removed.
        match self.bases.pages_with_id(self.wiki, &self.content.base, id) {
            Ok(paths) => {
                for path in paths {
                    let to = self
                        .content
                        .renames
                        .iter()
                        .find(|r| r.from == path)
                        .map_or(path.as_str(), |r| r.to.as_str());
                    if self.written(to).is_none() {
                        at.insert(to.to_owned());
                    }
                }
            }
            Err(e) => self.failed(e),
        }
        let mut found = at.into_iter();
        match (found.next(), found.next()) {
            (None, _) => PageLookup::None,
            (Some(one), None) => PageLookup::One(one),
            (Some(_), Some(_)) => PageLookup::Several,
        }
    }

    fn text(&self, path: &str) -> Option<String> {
        if let Some(written) = self.written(path) {
            return written.map(str::to_owned);
        }
        match self.content.renames.iter().find(|r| r.to == path) {
            Some(rename) => self.base_text(&rename.from),
            None => self.base_text(path),
        }
    }
}

/// The paths that are new at the base: a page written where there was none, and where a page is moved to.
fn new_page_paths<'a>(
    content: &'a RevisionContent,
    present: &BTreeSet<String>,
) -> BTreeSet<&'a str> {
    content
        .files
        .iter()
        .filter(|f| is_page_path(&f.path))
        .filter(|f| f.text.is_some())
        .map(|f| f.path.as_str())
        .chain(content.renames.iter().map(|r| r.to.as_str()))
        .filter(|p| !present.contains(*p))
        .collect()
}

impl ProposalService {
    /// Judge the files of `content`, a proposal in `view`, against the repository at its base: a governance file in a view
    /// that is not the default one (C-3e), new paths (P4) and owned keys (P5). The syntactic rule (every path is a page path)
    /// is [`super::validate`]'s, which needs no repository.
    ///
    /// **The place of `governance/` is judged by the rule the acceptance uses** ([`refuse_outside_default_view`]), not by a
    /// copy of it, and as the acceptance tells it (`governance-invalid`).
    pub(super) fn judge_files(
        &self,
        principal: &Principal,
        wiki: &WikiRecord,
        view: &str,
        content: &RevisionContent,
    ) -> Result<()> {
        let place = if view == wiki.default_view {
            ViewPlace::Default
        } else {
            ViewPlace::Alternative
        };
        refuse_outside_default_view(super::touched_by(content), place)
            .map_err(|fault| ProposalError::GovernanceInvalid(vec![fault]))?;
        if content.files.is_empty() && content.renames.is_empty() {
            return Ok(());
        }
        self.judge_attachments(wiki, content)?;
        let present = self.bases.page_paths(wiki, &content.base)?;
        self.judge_paths(content, &present)?;
        self.judge_namespaces(wiki, content, &present)?;
        self.judge_owned_keys(principal, wiki, content, &present)
    }

    /// Judge the knowledge files of `content` against the base, at **submit and at every revision** (handoff 005
    /// corrections K7): a proposal the acceptance would always refuse is not one that can be sent. The rules are
    /// the acceptance's own ([`crate::knowledge::check::curated_by`]: what only a curation proposal sets), run on
    /// the files as the base had them; the acceptance still judges them again on the tip, where it is final.
    pub(super) fn judge_knowledge(
        &self,
        principal: &Principal,
        wiki: &WikiRecord,
        id: &ProposalId,
        content: &RevisionContent,
    ) -> Result<()> {
        let given: Vec<(String, Option<String>)> = content
            .files
            .iter()
            .filter(|f| crate::knowledge::family_of(&f.path).is_some())
            .map(|f| (f.path.clone(), f.text.clone()))
            .collect();
        if given.is_empty() {
            return Ok(());
        }
        // **What the base holds of each file is asked of its size and its bytes, never of text that has to decode first** (G-T6
        // correction S-2): a file that is not UTF-8, or is over what a knowledge file may be (and over what a page read allows), is
        // *unreadable* all the same, and is no error. Its text is not read at all: it is not known.
        let mut before: BTreeMap<&str, Option<String>> = BTreeMap::new();
        let mut unreadable = false;
        for (path, _) in &given {
            let readable = match self
                .bases
                .knowledge_readability(wiki, &content.base, path)?
            {
                None => {
                    before.insert(path, None);
                    continue;
                }
                Some(readability) => !readability.is_unreadable(),
            };
            unreadable |= !readable;
            before.insert(
                path,
                if readable {
                    self.bases.page_text(wiki, &content.base, path)?
                } else {
                    None
                },
            );
        }
        let was = |path: &str| before.get(path).cloned().flatten();
        // **A file the base has and the layer cannot read is replaced, or taken away, by the `moderate` rung** (RFC 006 D-10;
        // handoff G-T6): what it held is not known, so a person who only proposes may not say it again for the wiki. A restricted
        // account is capped below it, and a wiki whose rules ask more of that rung asks it here. Refused as any proposal is refused
        // that a person may not make, before anything is judged of its files. The acceptance asks it again, of the proposal's
        // author, under the lease.
        if unreadable {
            self.allow(
                principal,
                crate::authorize::Action::Moderate,
                &crate::authorize::Resource::Wiki {
                    wiki: wiki.id.clone(),
                },
            )?;
            // And only a curation proposal makes it: a page proposal that writes over such a file says what it cannot know.
            if !crate::knowledge::curation::is_curation(content) {
                return Err(Invalid::KnowledgeCurated.into());
            }
        }
        let pages = ProposedPages::new(self.bases.as_ref(), wiki, content);
        let verdict = knowledge_verdict(
            &given,
            &was,
            id.as_str(),
            crate::knowledge::curation::is_curation(content),
            &crate::knowledge::summary::summarize,
            &pages,
        );
        // A base that could not answer is not a proposal that is unsound.
        if let Some(e) = pages.failure.take() {
            return Err(e.into());
        }
        Ok(verdict?)
    }

    /// **A new page is not titled in a namespace the interwiki map has taken** (correction W-5): the other direction of the rule that
    /// a map's prefix is none of the wiki's namespaces, by the same definition of a namespace
    /// ([`crate::governance::Interwiki::takes_namespace_of`]). Judged for the paths that are new at the base, a page written where
    /// there was none and the place a page is moved to; a page that is there is not touched, whatever its title. The map is the wiki's
    /// (the default view's tip), whichever view the proposal is in.
    fn judge_namespaces(
        &self,
        wiki: &WikiRecord,
        content: &RevisionContent,
        present: &BTreeSet<String>,
    ) -> Result<()> {
        let new = new_page_paths(content, present);
        if new.is_empty() {
            return Ok(());
        }
        let map = self.bases.interwiki(wiki)?;
        for path in new {
            if let Some(taken) =
                path_to_title(path).and_then(|title| map.takes_namespace_of(&title))
            {
                return Err(ProposalError::NamespaceMapped(taken));
            }
        }
        Ok(())
    }

    /// **A file is removed with its sidecar when the base has one** (RFC 011 D-6): the removal of `attachments/{path}` without its
    /// existing `{path}.meta.yaml` is refused, as a sidecar alone is ([`judge_attachment_removals`]), so a file never outlives its
    /// licence and attribution, and a sidecar never outlives its file. The base is asked of the sidecar only for a file the proposal
    /// removes without it.
    fn judge_attachments(&self, wiki: &WikiRecord, content: &RevisionContent) -> Result<()> {
        let removed: BTreeSet<&str> = content
            .files
            .iter()
            .map(|f| f.path.as_str())
            .filter(|p| is_attachment_path(p))
            .collect();
        // **The base has what is removed** (L-8): a removal of a path it does not have changes nothing, and a proposal that says so is
        // refused when it is made, not left for the acceptance to find nothing to do (or, on a moved tip, the wrong thing).
        for path in &removed {
            if !self.bases.file_exists(wiki, &content.base, path)? {
                return Err(Invalid::AttachmentNotThere.into());
            }
        }
        for file in removed.iter().filter(|p| file_of_sidecar(p).is_none()) {
            let sidecar = format!("{file}{}", crate::read::SIDECAR_SUFFIX);
            if !removed.contains(sidecar.as_str())
                && self.bases.file_exists(wiki, &content.base, &sidecar)?
            {
                return Err(Invalid::AttachmentSidecarLeft.into());
            }
        }
        Ok(())
    }

    fn judge_paths(&self, content: &RevisionContent, present: &BTreeSet<String>) -> Result<()> {
        // Only pages are judged here; a knowledge file's place and name are the knowledge layer's (K-T2).
        let pages = || content.files.iter().filter(|f| is_page_path(&f.path));
        let removed: BTreeSet<&str> = pages()
            .filter(|f| f.text.is_none())
            .map(|f| f.path.as_str())
            .chain(content.renames.iter().map(|r| r.from.as_str()))
            .collect();
        // The paths that are new at the base: a page written where there was none, and where a page is moved to.
        let new = new_page_paths(content, present);
        // A move onto a page that stays is no new page; it is a collision too (the page would be replaced).
        let landing: BTreeSet<&str> = content.renames.iter().map(|r| r.to.as_str()).collect();
        let unchanged: BTreeSet<&str> = present
            .iter()
            .map(String::as_str)
            .filter(|p| !removed.contains(p))
            .collect();
        if landing.iter().any(|to| unchanged.contains(to)) {
            return Err(Invalid::PathCollides.into());
        }
        // The names a rename starts from must be pages the rule reads (a path outside `pages/` was refused
        // already); a start that is not at the base is judged like a new path.
        let starts_absent = content
            .renames
            .iter()
            .map(|r| r.from.as_str())
            .filter(|p| !present.contains(*p));
        if new
            .iter()
            .copied()
            .chain(starts_absent)
            .any(|p| !is_canonical(p))
        {
            return Err(Invalid::PathNotCanonical.into());
        }
        let stays: BTreeSet<String> = unchanged.iter().map(|p| collision_key(p)).collect();
        let mut keys = BTreeSet::new();
        for path in &new {
            let key = collision_key(path);
            if stays.contains(&key) || !keys.insert(key) {
                return Err(Invalid::PathCollides.into());
            }
        }
        Ok(())
    }

    fn judge_owned_keys(
        &self,
        principal: &Principal,
        wiki: &WikiRecord,
        content: &RevisionContent,
        present: &BTreeSet<String>,
    ) -> Result<()> {
        let at_base = |path: &str| -> Result<Option<String>> {
            if present.contains(path) {
                Ok(self.bases.page_text(wiki, &content.base, path)?)
            } else {
                Ok(None)
            }
        };
        // What a page at the base had, read as keys. A page that is unreadable already has none to protect.
        let keys_before =
            |old: &Option<String>| old.as_deref().and_then(front_keys).unwrap_or_default();
        let mut changed: BTreeSet<&'static str> = BTreeSet::new();
        for file in content.files.iter().filter(|f| is_page_path(&f.path)) {
            let old = at_base(&file.path)?;
            let after = match &file.text {
                // Unchanged text changes nothing, whatever it holds.
                Some(new) if old.as_deref() == Some(new.as_str()) => continue,
                Some(new) => front_keys(new).ok_or(Invalid::FrontUnreadable)?,
                None => BTreeMap::new(),
            };
            changed.extend(changed_owned_keys(&keys_before(&old), &after));
        }
        for rename in &content.renames {
            let old = at_base(&rename.from)?;
            changed.extend(changed_owned_keys(&keys_before(&old), &BTreeMap::new()));
        }
        if changed.is_empty() {
            return Ok(());
        }
        let admin = self
            .authorizer
            .authorize(
                principal,
                Action::Admin,
                &Resource::Wiki {
                    wiki: wiki.id.clone(),
                },
            )
            .is_allowed();
        if admin {
            Ok(())
        } else {
            Err(ProposalError::OwnedKeys(changed.into_iter().collect()))
        }
    }
}
