//! **The rebuild** (RFC 013 D-4; handoff 013 RM-T4): the one signer entry that makes a wiki's repository again, change by change,
//! beside the live one, for a permanent removal.
//!
//! **What it is bound to.** It is given the rebuild act's list ([`BoundBlock`]: for each block, in the order the run seals them, the
//! message and the digest of the change) and seals **exactly that list, in that order**, as [`ExpectedMessage`](crate::accept::ExpectedMessage)
//! binds an acceptance: a step whose old block is not the next of the list, whose change does not digest to the list's, or whose
//! message the list does not give, is refused before a byte is written. The message the list gives names `Base:` by the **old**
//! block (the act is recorded before any new id exists); the signer writes the new one, from the blocks it has sealed itself.
//!
//! **Where it writes.** Only into `<wiki id>.rebuild` (a sibling of the live repository, [`RootLayout::rebuild_dir`]), under the wiki's
//! own keys, adopted as at creation (no key is made). The live repository is never written.
//!
//! **What it skips and what it adds.** No per-seal `verify` (a rebuild of ten thousand changes would otherwise verify ten thousand
//! times); **one `verify` at the end**, which must pass. **It is the only code that closes a branch**, and only here, in the sibling.
//! At the end it reads `branch list --all` of the new repository and refuses unless every view is open or closed as the old one was
//! and the current branch is the old one's: read from the list, never from a command's refusal (RM-T0 (d)).

use std::path::PathBuf;

use inklkunn_store::{WikiId, with_new_bases};

use super::Signer;
use crate::accept::{ChangeDigest, PreparedChange, PreparedFile};
use crate::keys::Role;
use crate::message::Message;
use crate::worktree::{Applied, Plan};
use crate::writes::{SeedAccess, SignerError};

use crate::NO_EFFECT_PATH;

/// What one block of the act's list says (the store's `rebuild_blocks`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundBlock {
    /// The block it is rebuilt from.
    pub old: String,
    /// The message to seal, with `Base:` naming the **old** block.
    pub message: String,
    /// The digest of the change ([`PreparedChange::digest`]; [`no_effect_digest`] for a change with no effect).
    pub change_digest: ChangeDigest,
}

/// The digest a change with no effect is bound to: the one file it writes, whose removal the same block makes.
pub fn no_effect_digest() -> ChangeDigest {
    PreparedChange {
        files: vec![PreparedFile {
            path: PathBuf::from(NO_EFFECT_PATH),
            content: Some(b"\n".to_vec()),
        }],
        renames: Vec::new(),
        message: String::new(),
    }
    .digest()
}

/// One change to seal, as the old history made it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebuildChange {
    /// The files written or removed.
    pub files: Vec<PreparedFile>,
    /// The renames, in order.
    pub renames: Vec<(PathBuf, PathBuf)>,
    /// Nothing is left to write: the block is two patches on [`NO_EFFECT_PATH`] (`files` and `renames` are then empty).
    pub no_effect: bool,
}

/// One step of the schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RebuildOp {
    /// Seal the next block of the list, on `view`.
    Seal {
        /// The block it is rebuilt from: it must be the next of the list.
        old: String,
        /// The view it is sealed on.
        view: String,
        /// What it writes.
        change: RebuildChange,
    },
    /// `branch create <name> --from <from>`.
    CreateView {
        /// The new view (`heads/<name>`).
        name: String,
        /// The view it starts from.
        from: String,
    },
    /// Make `view` the current branch.
    Switch {
        /// The view.
        view: String,
    },
    /// Close `view`.
    Close {
        /// The view.
        view: String,
    },
}

/// What a rebuild is asked to make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebuildSpec {
    /// The repository format of the live repository (`init --repository-format`); `None` where the running prikk cannot be asked
    /// for one (before 0.62.0: the caller has already refused a format that differs).
    pub format: Option<u64>,
    /// The act's list.
    pub bound: Vec<BoundBlock>,
    /// Every view of the old repository with whether it was closed, **sorted by name**.
    pub views: Vec<(String, bool)>,
    /// The old repository's current branch.
    pub current: String,
}

/// A view of the new repository, newest block first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltView {
    /// The view.
    pub name: String,
    /// Its blocks, newest first: the block and the state the view was left in at it.
    pub blocks: Vec<(String, String)>,
}

/// What a rebuild made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Built {
    /// Every old block with the new one, in the order sealed.
    pub blocks: Vec<(String, String)>,
    /// Every view of the new repository.
    pub views: Vec<BuiltView>,
}

/// Why a rebuild did not finish. The live repository is untouched in every case; the sibling is the caller's to discard.
#[derive(Debug, PartialEq, Eq)]
pub enum RebuildError {
    /// The rebuild was refused before it wrote a byte, or a step did not match the act's list.
    Refused(String),
    /// A step failed in prikk or on disk.
    Failed(String),
    /// The one `verify` at the end failed.
    VerifyFailed,
    /// The new repository's views are not the old one's.
    ViewsDiffer(String),
}

impl std::fmt::Display for RebuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RebuildError::Refused(m) | RebuildError::Failed(m) | RebuildError::ViewsDiffer(m) => f.write_str(m),
            RebuildError::VerifyFailed => f.write_str(
                "prikk's verify of the new repository reported failed conditions; the wiki is untouched",
            ),
        }
    }
}

impl std::error::Error for RebuildError {}

impl From<SignerError> for RebuildError {
    fn from(e: SignerError) -> Self {
        RebuildError::Failed(e.to_string())
    }
}

/// The digest of a change as the store keeps it (64 lower-case hex).
fn change_digest_of(hex: &str) -> Option<ChangeDigest> {
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0_u8; 32];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(ChangeDigest::from_bytes(bytes))
}

impl Signer {
    /// [`Signer::rebuild`] **for a removal's act, read from the store here** (RM-H13): the act must be open (recorded, not ended, its
    /// store rewrite not begun), and **its list is the one the store holds**: whatever list `spec` carries is replaced. A caller that
    /// holds a list the store does not (an act that was never recorded, one already ended or abandoned) cannot make the signer seal
    /// anything.
    ///
    /// # Errors
    /// [`RebuildError::Refused`] when the store has no such open act, or its list is not one the signer can be bound to; otherwise as
    /// [`Signer::rebuild`].
    pub fn rebuild_act(
        &self,
        wiki: &WikiId,
        act_id: &str,
        removals: &dyn inklkunn_store::RemovalStore,
        spec: &RebuildSpec,
        ops: &mut dyn Iterator<Item = Result<RebuildOp, String>>,
    ) -> Result<Built, RebuildError> {
        let entries = removals.rebuild_acts_of(wiki).map_err(|e| {
            RebuildError::Failed(format!("the store's removal acts could not be read ({e})"))
        })?;
        let Some(entry) = entries
            .iter()
            .find(|e| e.act.id == act_id && e.act.wiki == *wiki)
            .filter(|e| e.end.is_none() && e.phase.is_none_or(|p| p <= 1))
        else {
            return Err(RebuildError::Refused(
                "the store holds no open removal act of this wiki with that id: nothing is sealed"
                    .to_owned(),
            ));
        };
        let mut bound = Vec::with_capacity(entry.act.blocks.len());
        for b in &entry.act.blocks {
            let change_digest = change_digest_of(&b.change_digest).ok_or_else(|| {
                RebuildError::Refused(
                    "a change digest of the act is not 64 hex characters".to_owned(),
                )
            })?;
            bound.push(BoundBlock {
                old: b.old_block.clone(),
                message: b.message.clone(),
                change_digest,
            });
        }
        let mut spec = spec.clone();
        spec.bound = bound;
        self.rebuild(wiki, &spec, ops)
    }

    /// Make the wiki's repository again in `<wiki id>.rebuild`, as `ops` say, bound to `spec.bound`. See the module documentation.
    ///
    /// # Errors
    /// [`RebuildError`]; the live repository is untouched, and the sibling is left for the caller to discard.
    pub fn rebuild(
        &self,
        wiki: &WikiId,
        spec: &RebuildSpec,
        ops: &mut dyn Iterator<Item = Result<RebuildOp, String>>,
    ) -> Result<Built, RebuildError> {
        let repo = self.root.rebuild_dir(wiki);
        let _held = self.write_lock(wiki)?;
        if repo.join(".prikk").exists() {
            return Err(RebuildError::Refused(
                "the sibling repository already holds a repository; it is discarded before a rebuild begins".to_owned(),
            ));
        }
        // Owner-only, a sibling of the live repository and never inside it.
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::create_dir_all(&repo)
                .and_then(|()| {
                    std::fs::set_permissions(&repo, std::fs::Permissions::from_mode(0o700))
                })
                .map_err(|e| {
                    RebuildError::Failed(format!(
                        "the sibling repository could not be made ({})",
                        e.kind()
                    ))
                })?;
        }
        let status = self
            .store
            .status(wiki)
            .map_err(super::ks)
            .map_err(RebuildError::from)?;
        let seeds = self.seeds(wiki);
        let w = &self.writes;
        // The repository, in the live one's format, and the wiki's own maintainer key adopted as at creation.
        match spec.format {
            Some(format) => w.init_format(&repo, format)?,
            None => w.init(&repo)?,
        }
        let public = seeds.with_role(Role::Maintainer, |keys| w.public_key(keys, "maintainer"))?;
        w.trust_maintainer(&repo, &status.maintainer_key_id, &public)?;

        let mut next = 0_usize;
        let mut made: Vec<(String, String)> = Vec::with_capacity(spec.bound.len());
        let mut current: Option<String> = None;
        let mut applied = Applied::default();
        for op in ops {
            let op = op.map_err(RebuildError::Failed)?;
            match op {
                RebuildOp::CreateView { name, from } => {
                    w.branch_create(&repo, &seeds, &name, &from)?;
                }
                RebuildOp::Switch { view } => {
                    w.switch(&repo, &view)?;
                    current = Some(view);
                }
                RebuildOp::Close { view } => {
                    w.branch_close(&repo, &seeds, &view)?;
                }
                RebuildOp::Seal { old, view, change } => {
                    let bound = spec.bound.get(next).ok_or_else(|| {
                        RebuildError::Refused(
                            "the schedule seals more blocks than the act's list holds".to_owned(),
                        )
                    })?;
                    if bound.old != old {
                        return Err(RebuildError::Refused(format!(
                            "the schedule seals block {old}, and the act's list has {} next",
                            bound.old
                        )));
                    }
                    let new_of = |id: &str| {
                        made.iter()
                            .rev()
                            .find(|(o, _)| o == id)
                            .map(|(_, n)| n.clone())
                    };
                    let message = with_new_bases(&bound.message, &new_of).map_err(|base| {
                        RebuildError::Refused(format!(
                            "the message of block {old} names base {base}, which is not sealed yet"
                        ))
                    })?;
                    let parsed = Message::parse(&message).map_err(|_| {
                        RebuildError::Refused(format!(
                            "the message of block {old} is not a patch message"
                        ))
                    })?;
                    if parsed.rebuilt_from().map(|b| b.as_str()) != Some(old.as_str()) {
                        return Err(RebuildError::Refused(format!(
                            "the message of block {old} does not say it is rebuilt from it"
                        )));
                    }
                    let prepared = PreparedChange {
                        files: change.files.clone(),
                        renames: change.renames.clone(),
                        message: message.clone(),
                    };
                    let digest = if change.no_effect {
                        if !change.files.is_empty() || !change.renames.is_empty() {
                            return Err(RebuildError::Refused(format!(
                                "block {old} is bound as having no effect and still writes"
                            )));
                        }
                        no_effect_digest()
                    } else {
                        prepared.digest()
                    };
                    if digest != bound.change_digest {
                        return Err(RebuildError::Refused(format!(
                            "the change of block {old} is not the one the act recorded"
                        )));
                    }
                    if current.as_deref() != Some(view.as_str())
                        && status_view(w, &repo)?.as_deref() != Some(view.as_str())
                    {
                        w.switch(&repo, &view)?;
                    }
                    current = Some(view.clone());
                    self.seal_rebuilt(
                        &repo,
                        &seeds,
                        &view,
                        &prepared,
                        change.no_effect,
                        &mut applied,
                    )?;
                    let tip = w.tip(&repo, &view)?.ok_or_else(|| {
                        RebuildError::Failed("the view has no block after the seal".to_owned())
                    })?;
                    if tip.patch_messages.first().map(|m| m.message.as_str())
                        != Some(message.as_str())
                    {
                        return Err(RebuildError::Failed(
                            "the newest block carries another message than the one sealed"
                                .to_owned(),
                        ));
                    }
                    made.push((old, tip.block_id));
                    next += 1;
                }
            }
        }
        if next != spec.bound.len() {
            return Err(RebuildError::Refused(format!(
                "the schedule sealed {next} of the act's {} blocks",
                spec.bound.len()
            )));
        }
        // The one verify.
        let verdict = w.verify(&repo)?;
        if !verdict.verdict.ok {
            return Err(RebuildError::VerifyFailed);
        }
        if seeds_left(&seeds) {
            return Err(RebuildError::Failed(
                "a seed directory was not removed".to_owned(),
            ));
        }
        // The views, read from `branch list --all`, against the old repository's.
        let found = w.view_flags(&repo)?;
        let mut names: Vec<(String, bool)> =
            found.iter().map(|v| (v.name.clone(), v.closed)).collect();
        names.sort();
        if names != spec.views {
            return Err(RebuildError::ViewsDiffer(format!(
                "the new repository has {} view(s) and the old one {}, or one is open where the other is closed",
                names.len(),
                spec.views.len()
            )));
        }
        let now = found.iter().find(|v| v.current).map(|v| v.name.as_str());
        if now != Some(spec.current.as_str()) {
            return Err(RebuildError::ViewsDiffer(
                "the new repository's current branch is not the old one's".to_owned(),
            ));
        }
        // **The new repository is on disk before anything says it is ready** (RM-H8): every file and directory of it, and the
        // directory it stands in, are synced before phase 2 records that the swap may begin. A power loss after the swap would
        // otherwise leave a wiki whose live path holds a repository that was never written out.
        sync_tree(&repo).map_err(|e| {
            RebuildError::Failed(format!(
                "the new repository could not be made durable ({})",
                e.kind()
            ))
        })?;
        let limit = u64::try_from(spec.bound.len()).unwrap_or(u64::MAX).max(1);
        let mut views = Vec::with_capacity(found.len());
        for v in &found {
            views.push(BuiltView {
                name: v.name.clone(),
                blocks: w.view_blocks(&repo, &v.name, limit)?,
            });
        }
        Ok(Built {
            blocks: made,
            views,
        })
    }

    /// Write, commit and seal one rebuilt change on `view`. **No `verify`.**
    fn seal_rebuilt(
        &self,
        repo: &std::path::Path,
        seeds: &impl SeedAccess,
        view: &str,
        change: &PreparedChange,
        no_effect: bool,
        applied: &mut Applied,
    ) -> Result<(), RebuildError> {
        let w = &self.writes;
        if no_effect {
            // Two patches, one reserved path: write it, commit; remove it, commit; one seal for both (RM-T0 (b)).
            applied
                .write(repo, NO_EFFECT_PATH, b"\n")
                .map_err(RebuildError::Failed)?;
            w.commit(repo, seeds, view, &change.message, 1)?;
            applied
                .delete(repo, NO_EFFECT_PATH)
                .map_err(RebuildError::Failed)?;
            w.commit(repo, seeds, view, &change.message, 0)?;
            w.seal(repo, seeds, view, 1)?;
            return Ok(());
        }
        let plan =
            Plan::for_rebuild(change).map_err(|why| RebuildError::Refused(why.to_owned()))?;
        self.apply(repo, &plan, applied, &mut Vec::new())?;
        w.commit(repo, seeds, view, &change.message, plan.change_bytes())?;
        w.seal(repo, seeds, view, plan.change_bytes())?;
        Ok(())
    }
}

/// The current branch of the repository, read from `status`.
fn status_view(
    w: &crate::writes::Writes,
    repo: &std::path::Path,
) -> Result<Option<String>, RebuildError> {
    Ok(w.status(repo)?.current_branch)
}

/// Sync every file and directory under `root`, then `root` itself and the directory it stands in. Symlinks are not followed.
pub(crate) fn sync_tree(root: &std::path::Path) -> std::io::Result<()> {
    fn walk(dir: &std::path::Path) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                walk(&entry.path())?;
            } else if kind.is_file() {
                std::fs::File::open(entry.path())?.sync_all()?;
            }
        }
        std::fs::File::open(dir)?.sync_all()
    }
    walk(root)?;
    match root.parent() {
        Some(parent) => std::fs::File::open(parent)?.sync_all(),
        None => Ok(()),
    }
}

fn seeds_left(seeds: &super::StoreSeeds<'_>) -> bool {
    seeds.left_over()
}

impl Signer {
    /// **Stage the key record's reset** (RFC 013 D-7) beside the live record, at the end of a removal's phase 1. Refused during an
    /// unfinished key retirement. Returns how many superseded keys are marked retired by it.
    ///
    /// # Errors
    /// [`SignerError`]; the live record is untouched.
    pub fn stage_key_reset(&self, wiki: &WikiId, at: i64, act: &str) -> Result<usize, SignerError> {
        let _held = self.write_lock(wiki)?;
        let meta = self.store.stage_reset(wiki, at, act).map_err(super::ks)?;
        Ok(meta.superseded.len())
    }

    /// Is a reset record staged beside the wiki's key record?
    pub fn key_reset_staged(&self, wiki: &WikiId) -> bool {
        self.store.reset_staged(wiki)
    }

    /// Is the staged reset record there, readable, and **this act's** (RM-J3)?
    pub fn key_reset_staged_for(&self, wiki: &WikiId, act: &str) -> bool {
        self.store.reset_staged_for(wiki, act)
    }

    /// Put the staged reset record in place (phase 4 of a removal). Idempotent for **this** removal: `act` is the id of its rebuild
    /// act, which the reset's entry carries; `true` when it moved the record now.
    ///
    /// # Errors
    /// [`SignerError`] when the staged record is another removal's, or nothing is staged and the live record's last reset is not
    /// this act's (none, or another removal's).
    pub fn commit_key_reset(&self, wiki: &WikiId, act: &str) -> Result<bool, SignerError> {
        let _held = self.write_lock(wiki)?;
        self.store.commit_reset(wiki, act).map_err(super::ks)
    }

    /// Remove the staged reset record (an abandoned or restarted removal).
    ///
    /// # Errors
    /// [`SignerError`] when it could not be removed.
    pub fn discard_key_reset(&self, wiki: &WikiId) -> Result<bool, SignerError> {
        let _held = self.write_lock(wiki)?;
        self.store.discard_reset(wiki).map_err(super::ks)
    }

    /// Is the wiki's key record one a removal has reset (D-7)?
    ///
    /// # Errors
    /// [`SignerError`] when the record cannot be read.
    pub fn key_record_rebuilt(&self, wiki: &WikiId) -> Result<bool, SignerError> {
        Ok(!self
            .store
            .status(wiki)
            .map_err(super::ks)?
            .rebuilt
            .is_empty())
    }
}

/// What a test does to a wiki that the product never does: close a view the way an operator would, with `prikk branch close` under the
/// wiki's maintainer key (RFC 013's rehearsal needs a wiki with a view closed outside the rebuild; the product itself closes a branch only
/// in a removal's sibling repository). Behind `test-knobs`, which no product crate enables and a gate checks.
#[cfg(feature = "test-knobs")]
impl Signer {
    /// Close `heads/<view>` in `repo`.
    ///
    /// # Errors
    /// [`SignerError`] when prikk refuses.
    pub fn close_view_for_a_test(
        &self,
        wiki: &WikiId,
        repo: &std::path::Path,
        view: &str,
    ) -> Result<(), SignerError> {
        let seeds = self.seeds(wiki);
        self.writes
            .branch_close(repo, &seeds, &format!("heads/{view}"))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod sync_tests {
    use super::sync_tree;

    /// A tree is synced file by file and directory by directory, and a path that is not there is an error and not a success.
    #[test]
    fn a_tree_is_synced_and_a_missing_one_is_an_error() {
        let dir = std::env::temp_dir().join(format!("inkl-sync-{}", std::process::id()));
        let inner = dir.join("a").join("b");
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::write(inner.join("f"), b"x").unwrap();
        std::fs::write(dir.join("g"), b"y").unwrap();
        sync_tree(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(sync_tree(&dir).is_err());
    }
}
