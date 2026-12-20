//! **The gate in front of prikk for a wiki under a permanent removal** (RFC 013 D-11).
//!
//! Every read the server makes goes through [`Storage`]. This wraps it: a call about a repository whose wiki has a removal's marker
//! beside it **does not reach prikk** (the reads of the wiki pause from the store's rewrite until the removal is finished), and a call
//! about a wiki whose store generation has been raised since the server last looked **first drops what the server holds of it in
//! memory** (every block id it knew is gone), then goes on.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use inklkunn_prikk::{
    Change, Diff, ExtractBounds, FileMeta, History, Materialized, Point, RepoStatus, Result,
    Storage, StorageError, Tree, Verification, Views,
};
use inklkunn_store::{SqliteStore, WikiId};

type Forget = Box<dyn Fn(&WikiId) + Send + Sync>;

/// The wrapper.
pub(crate) struct RemovalGate {
    inner: Arc<dyn Storage>,
    store: Arc<SqliteStore>,
    seen: Mutex<HashMap<WikiId, u64>>,
    forget: OnceLock<Forget>,
    /// Wikis the start could not read the removals of (RM-K5): held like a wiki whose marker stands, for as long as the server runs.
    held: BTreeSet<WikiId>,
}

impl RemovalGate {
    /// Wrap `inner`.
    pub(crate) fn new(
        inner: Arc<dyn Storage>,
        store: Arc<SqliteStore>,
        held: BTreeSet<WikiId>,
    ) -> Arc<Self> {
        Arc::new(RemovalGate {
            inner,
            store,
            seen: Mutex::new(HashMap::new()),
            forget: OnceLock::new(),
            held,
        })
    }

    /// What drops the server's memory of a wiki (given once, after the read service exists).
    pub(crate) fn on_raised(&self, forget: Forget) {
        let _ = self.forget.set(forget);
    }

    fn check(&self, repo: &Path, verb: &'static str) -> Result<()> {
        let Some(wiki) = repo
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(WikiId::parse)
        else {
            return Ok(());
        };
        let marker = repo.with_file_name(format!("{}.removing", wiki.as_str()));
        if self.held.contains(&wiki) || std::fs::symlink_metadata(&marker).is_ok() {
            return Err(StorageError::Driver {
                verb,
                detail: "the wiki is under maintenance (a permanent removal)".to_owned(),
            });
        }
        let Ok(now) = self.store.removal_generation(&wiki) else {
            return Ok(());
        };
        let raised = {
            let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
            match seen.insert(wiki.clone(), now) {
                Some(before) => before < now,
                None => false,
            }
        };
        if raised && let Some(forget) = self.forget.get() {
            forget(&wiki);
        }
        Ok(())
    }
}

impl Storage for RemovalGate {
    fn views(&self, repo: &Path) -> Result<Views> {
        self.check(repo, "branch list")?;
        self.inner.views(repo)
    }
    fn all_views(&self, repo: &Path) -> Result<Views> {
        self.check(repo, "branch list")?;
        self.inner.all_views(repo)
    }
    fn tree(&self, repo: &Path, point: &Point, prefix: Option<&str>) -> Result<Tree> {
        self.check(repo, "tree")?;
        self.inner.tree(repo, point, prefix)
    }
    fn stat(&self, repo: &Path, point: &Point, path: &str) -> Result<FileMeta> {
        self.check(repo, "stat")?;
        self.inner.stat(repo, point, path)
    }
    fn read(&self, repo: &Path, point: &Point, path: &str, max_bytes: u64) -> Result<Vec<u8>> {
        self.check(repo, "read")?;
        self.inner.read(repo, point, path, max_bytes)
    }
    fn history(&self, repo: &Path, view: &Point, limit: Option<u64>) -> Result<History> {
        self.check(repo, "log")?;
        self.inner.history(repo, view, limit)
    }
    fn change(&self, repo: &Path, id: &str) -> Result<Change> {
        self.check(repo, "show")?;
        self.inner.change(repo, id)
    }
    fn diff(&self, repo: &Path, from: &Point, to: &Point, paths: &[&str]) -> Result<Diff> {
        self.check(repo, "diff")?;
        self.inner.diff(repo, from, to, paths)
    }
    fn plan(&self, repo: &Path, point: &Point) -> Result<Materialized> {
        self.check(repo, "extract")?;
        self.inner.plan(repo, point)
    }
    fn materialize(
        &self,
        repo: &Path,
        point: &Point,
        scratch: &Path,
        name: &str,
        bounds: ExtractBounds,
    ) -> Result<Materialized> {
        self.check(repo, "extract")?;
        self.inner.materialize(repo, point, scratch, name, bounds)
    }
    fn verify(&self, repo: &Path) -> Result<Verification> {
        self.check(repo, "verify")?;
        self.inner.verify(repo)
    }
    fn status(&self, repo: &Path) -> Result<RepoStatus> {
        self.check(repo, "status")?;
        self.inner.status(repo)
    }
}
