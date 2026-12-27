//! What the page tests stand on: a repository in memory behind prikk's `Storage`, a wiki store, the read
//! service, the verifier and an authorizer, assembled into the `Services` the pages ask. No prikk is needed,
//! so these run in both test runs. Included by each test crate with `#[path]`.
#![allow(dead_code, clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use inklkunn_core::proposal::{ProposalService, QuotaConfig};
use inklkunn_core::read::ReadConfig;
use inklkunn_core::{
    Authorizer, Inbox, Notifier, PeopleService, ReadService, StoreAuthz, Verifier,
};
use inklkunn_prikk::storage::PathRef;
use inklkunn_prikk::{
    Change, Diff, ExtractBounds, FileMeta, History, HistoryBlock, Materialized, Operation, Patch,
    PatchMessage, Point, Result, Stage, Storage, StorageError, Tree, Unavailable, Verdict,
    Verification, View, Views,
};
use inklkunn_store::{
    DisplayName, MemoryAudit, MemoryStore, NewWiki, RootLayout, Slug, Visibility, WikiRecord,
    WikiStore,
};
use inklkunn_web::{AnonymousOnly, Services};

mod inbox;
mod knowledge;
mod past;
#[allow(unused_imports)]
pub use inbox::*;
#[allow(unused_imports)]
pub use knowledge::*;
#[allow(unused_imports)]
pub use past::*;

#[derive(Default)]
struct State {
    files: BTreeMap<String, Vec<u8>>,
    version: u64,
    snapshots: BTreeMap<u64, BTreeMap<String, Vec<u8>>>,
    fail_views: Option<StorageError>,
    verify: Option<Result<Verification>>,
    verifies: usize,
    /// The message sealed with each version's block: `history` lists one block per version (T5).
    messages: BTreeMap<u64, String>,
    /// What `show` answers for a block id.
    shows: BTreeMap<String, Result<Change>>,
    /// What `diff` answers, and every `diff` asked.
    diff: Option<Result<Diff>>,
    diffs: Vec<(Point, Point, Vec<String>)>,
    /// How many `show`s were asked.
    show_calls: usize,
    /// How many `cat`s (`stat` and `read`) and `log`s (`history`) were asked.
    file_calls: usize,
    history_calls: usize,
    /// The message of the newest change (the tip's block).
    tip_message: String,
    /// Older changes of each view, newest first: `(block id, message)`.
    older: BTreeMap<String, Vec<(String, String)>>,
    /// Views besides `heads/main`; all sit at the same state unless `view_versions` puts one elsewhere.
    extra_views: Vec<String>,
    /// The version (the block and the files) an extra view sits at, when it is not the newest.
    view_versions: BTreeMap<String, u64>,
    /// Views closed outside the wiki, by full ref name: out of the open list, marked in the list of all.
    closed_views: Vec<String>,
    /// The pages (paths) each change touched, by block id.
    touched: BTreeMap<String, Vec<String>>,
    /// How many times `show` was asked.
    touch_shows: usize,
    /// Make `show` fail.
    fail_show: bool,
    /// What `stat` answers instead of a file's size or its absence, when set.
    fail_stat: Option<StorageError>,
    /// How long a `read` takes (a file that is being read while another request comes).
    read_delay: std::time::Duration,
}

/// How many of the calls that cost a process for each page were asked ([`Fake::asked`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asked {
    pub shows: usize,
    pub cats: usize,
    pub logs: usize,
}

impl Asked {
    /// The calls made since `earlier`.
    pub fn since(self, earlier: Asked) -> Asked {
        Asked {
            shows: self.shows - earlier.shows,
            cats: self.cats - earlier.cats,
            logs: self.logs - earlier.logs,
        }
    }
}

/// A one-view repository whose files can be changed, whose `branch list` can fail, and whose `verify` says
/// what it was told to.
pub struct Fake {
    state: Mutex<State>,
}

pub fn block_id(n: u64) -> String {
    format!("{:064x}", 0xb10c_0000 + n)
}

pub fn state_id(n: u64) -> String {
    format!("{n:064x}")
}

impl Fake {
    pub fn new(files: &[(&str, &str)]) -> Arc<Self> {
        let fake = Fake {
            state: Mutex::new(State::default()),
        };
        {
            let mut s = fake.state();
            for (p, t) in files {
                s.files.insert((*p).to_owned(), t.as_bytes().to_vec());
            }
            s.version = 1;
            let f = s.files.clone();
            s.snapshots.insert(1, f);
            s.verify = Some(Ok(clean()));
        }
        Arc::new(fake)
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set(&self, path: &str, text: &str) {
        let mut s = self.state();
        s.files.insert(path.to_owned(), text.as_bytes().to_vec());
        s.version += 1;
        let (v, f) = (s.version, s.files.clone());
        s.snapshots.insert(v, f);
    }

    /// Write a file that need not be text (its bytes as they are): the tip moves once.
    pub fn set_bytes(&self, path: &str, bytes: &[u8]) {
        let mut s = self.state();
        s.files.insert(path.to_owned(), bytes.to_vec());
        s.version += 1;
        let (v, f) = (s.version, s.files.clone());
        s.snapshots.insert(v, f);
    }

    /// Move a file to another path in one block: the tip moves once, and the text is the same.
    pub fn rename(&self, from: &str, to: &str) {
        let mut s = self.state();
        let bytes = s.files.remove(from).expect("a file to rename");
        s.files.insert(to.to_owned(), bytes);
        s.version += 1;
        let (v, f) = (s.version, s.files.clone());
        s.snapshots.insert(v, f);
    }

    /// Write several files in one block: the tip moves once.
    pub fn set_files(&self, files: &[(&str, &str)]) {
        let mut s = self.state();
        for (path, text) in files {
            s.files.insert((*path).to_owned(), text.as_bytes().to_vec());
        }
        s.version += 1;
        let (v, f) = (s.version, s.files.clone());
        s.snapshots.insert(v, f);
    }

    /// Remove a file in one block: the tip moves once.
    pub fn remove(&self, path: &str) {
        let mut s = self.state();
        s.files.remove(path).expect("a file to remove");
        s.version += 1;
        let (v, f) = (s.version, s.files.clone());
        s.snapshots.insert(v, f);
    }

    /// Write some files and remove others in one block: the tip moves once.
    pub fn apply(&self, write: &[(&str, &str)], remove: &[&str]) {
        let mut s = self.state();
        for (path, text) in write {
            s.files.insert((*path).to_owned(), text.as_bytes().to_vec());
        }
        for path in remove {
            s.files.remove(*path).expect("a file to remove");
        }
        s.version += 1;
        let (v, f) = (s.version, s.files.clone());
        s.snapshots.insert(v, f);
    }

    /// The message the block of `version` was sealed with.
    pub fn say(&self, version: u64, message: &str) {
        self.state().messages.insert(version, message.to_owned());
    }

    /// What `show` answers for the block of `version`.
    pub fn show(&self, version: u64, answer: Result<Change>) {
        self.state().shows.insert(block_id(version), answer);
    }

    /// What `diff` answers.
    pub fn diff_says(&self, answer: Result<Diff>) {
        self.state().diff = Some(answer);
    }

    /// Every `diff` asked: from, to and the paths.
    pub fn diffs_asked(&self) -> Vec<(Point, Point, Vec<String>)> {
        self.state().diffs.clone()
    }

    /// How many `show`s were asked.
    pub fn shows_asked(&self) -> usize {
        self.state().show_calls
    }

    /// The calls asked so far that a visit to a removed page could multiply: `show`s, `cat`s and `log`s.
    pub fn asked(&self) -> Asked {
        let s = self.state();
        Asked {
            shows: s.show_calls,
            cats: s.file_calls,
            logs: s.history_calls,
        }
    }

    pub fn fail_views(&self, e: Option<StorageError>) {
        self.state().fail_views = e;
    }

    /// How many times `verify` was asked.
    pub fn verifies(&self) -> usize {
        self.state().verifies
    }

    /// What the next `verify` answers.
    pub fn verify_says(&self, answer: Result<Verification>) {
        self.state().verify = Some(answer);
    }

    /// The message of the newest change.
    pub fn tip_message(&self, message: &str) {
        self.state().tip_message = message.to_owned();
    }

    /// An open view besides `heads/main`, at the same state.
    pub fn add_view(&self, name: &str) {
        self.state().extra_views.push(name.to_owned());
    }

    /// An open view besides `heads/main`, **at an older version**: its tip is the block of `version` and its
    /// files are that version's, so that two views differ once `heads/main` has moved on.
    pub fn add_view_at(&self, name: &str, version: u64) {
        let mut s = self.state();
        s.extra_views.push(name.to_owned());
        s.view_versions.insert(name.to_owned(), version);
    }

    /// Close a view outside the wiki (`prikk branch close`), by its full ref name.
    pub fn close_view(&self, full: &str) {
        self.state().closed_views.push(full.to_owned());
    }

    /// An older change of `view`, after the ones already added (so add the newest first).
    pub fn push_change(&self, view: &str, block: &str, message: &str) {
        self.state()
            .older
            .entry(view.to_owned())
            .or_default()
            .push((block.to_owned(), message.to_owned()));
    }

    /// The pages a change touched.
    pub fn touches(&self, block: &str, paths: &[&str]) {
        self.state().touched.insert(
            block.to_owned(),
            paths.iter().map(|p| (*p).to_owned()).collect(),
        );
    }

    /// How many times `show` was asked.
    pub fn shows(&self) -> usize {
        self.state().touch_shows
    }

    /// Make every `show` fail.
    pub fn fail_show(&self, fail: bool) {
        self.state().fail_show = fail;
    }

    /// Make every `stat` refuse with this (`None` ends it).
    pub fn fail_stat(&self, refusal: Option<StorageError>) {
        self.state().fail_stat = refusal;
    }

    /// Make every `read` take this long, **without holding the double** (other calls go on meanwhile).
    pub fn slow_reads(&self, delay: std::time::Duration) {
        self.state().read_delay = delay;
    }
}

pub fn clean() -> Verification {
    Verification {
        schema_version: "verify-report-v1".to_owned(),
        failed_objects: None,
        received_unadopted: None,
        publication_trust_issues: None,
        verdict: Verdict {
            ok: true,
            failed_conditions: Vec::new(),
        },
        stages: vec![Stage {
            stage: "objects".to_owned(),
            status: "evaluated".to_owned(),
            message: None,
            blocked_by: None,
        }],
    }
}

pub fn damaged() -> Verification {
    Verification {
        schema_version: "verify-report-v1".to_owned(),
        failed_objects: None,
        received_unadopted: None,
        publication_trust_issues: None,
        verdict: Verdict {
            ok: false,
            failed_conditions: Vec::new(),
        },
        stages: vec![
            Stage {
                stage: "refs".to_owned(),
                status: "failed".to_owned(),
                message: Some("integrity error: damaged".to_owned()),
                blocked_by: None,
            },
            Stage {
                stage: "ref-update-schema-trust".to_owned(),
                status: "not_evaluated".to_owned(),
                message: None,
                blocked_by: Some("refs".to_owned()),
            },
        ],
    }
}

pub fn busy() -> StorageError {
    StorageError::Unavailable {
        verb: "branch",
        reason: Unavailable::Busy,
    }
}

fn unsupported<T>(verb: &'static str) -> Result<T> {
    Err(StorageError::Driver {
        verb,
        detail: "not in this double".to_owned(),
    })
}

impl Storage for Fake {
    fn views(&self, repo: &Path) -> Result<Views> {
        let mut all = self.all_views(repo)?;
        all.views.retain(|v| !v.closed);
        Ok(all)
    }
    fn all_views(&self, _: &Path) -> Result<Views> {
        let s = self.state();
        if let Some(e) = &s.fail_views {
            return Err(e.clone());
        }
        let mut views = vec![View {
            name: "heads/main".to_owned(),
            state_id: state_id(s.version),
            closed: false,
            current: true,
        }];
        views.extend(s.extra_views.iter().map(|name| View {
            name: format!("heads/{name}"),
            state_id: state_id(s.view_versions.get(name).copied().unwrap_or(s.version)),
            closed: false,
            current: false,
        }));
        for view in &mut views {
            view.closed = s.closed_views.contains(&view.name);
        }
        Ok(Views {
            schema_version: "branch-list-v1".to_owned(),
            views,
        })
    }

    fn tree(&self, _: &Path, point: &Point, prefix: Option<&str>) -> Result<Tree> {
        let s = self.state();
        let files = match point {
            Point::Block(id) => s
                .snapshots
                .iter()
                .find(|(v, _)| block_id(**v) == *id)
                .map(|(_, f)| f),
            Point::View(_) => Some(&s.files),
        };
        let Some(files) = files else {
            return Err(StorageError::Refused {
                verb: "tree",
                message: format!("no such block: {point}"),
                kind: None,
                reason: None,
            });
        };
        let target = match point {
            Point::Block(id) => id.clone(),
            Point::View(_) => point.to_string(),
        };
        Ok(Tree {
            schema_version: "tree-listing-v1".to_owned(),
            point: point.to_string(),
            target_block_id: target,
            prefix: prefix.map(str::to_owned),
            entries: files
                .iter()
                .filter(|(path, _)| prefix.is_none_or(|p| path.starts_with(p)))
                .map(|(path, bytes)| inklkunn_prikk::Entry {
                    path: path.clone(),
                    kind: "file".to_owned(),
                    encoding: Some("text".to_owned()),
                    mode: None,
                    size: Some(bytes.len() as u64),
                })
                .collect(),
        })
    }

    fn stat(&self, _: &Path, point: &Point, path: &str) -> Result<FileMeta> {
        let mut s = self.state();
        s.file_calls += 1;
        if let Some(refusal) = &s.fail_stat {
            return Err(refusal.clone());
        }
        let Point::Block(id) = point else {
            return unsupported("cat");
        };
        s.snapshots
            .iter()
            .find(|(v, _)| block_id(**v) == *id)
            .and_then(|(_, f)| f.get(path))
            .map(|bytes| FileMeta {
                schema_version: "path-content-v1".to_owned(),
                point: point.to_string(),
                target_block_id: id.clone(),
                path: path.to_owned(),
                kind: "file".to_owned(),
                encoding: Some("text".to_owned()),
                mode: None,
                size: bytes.len() as u64,
            })
            .ok_or_else(|| StorageError::Refused {
                verb: "cat",
                // The words of prikk's own refusal for a path that is not there (the reader tells it from any other refusal).
                message: format!("precondition not met: path {path} does not exist at {id}"),
                kind: None,
                reason: None,
            })
    }

    fn read(&self, _: &Path, point: &Point, path: &str, max_bytes: u64) -> Result<Vec<u8>> {
        let mut s = self.state();
        s.file_calls += 1;
        let files = match point {
            Point::Block(id) => s
                .snapshots
                .iter()
                .find(|(v, _)| block_id(**v) == *id)
                .map(|(_, f)| f),
            Point::View(_) => Some(&s.files),
        };
        // As the real read is bounded: a file over the bound is refused, not cut.
        let answer = files
            .and_then(|f| f.get(path))
            .filter(|bytes| bytes.len() as u64 <= max_bytes)
            .cloned()
            .ok_or_else(|| StorageError::Refused {
                verb: "cat",
                message: format!("no {path}, or it is over {max_bytes} bytes"),
                kind: None,
                reason: None,
            });
        let delay = s.read_delay;
        drop(s);
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        answer
    }

    fn history(&self, _: &Path, view: &Point, limit: Option<u64>) -> Result<History> {
        let mut s = self.state();
        s.history_calls += 1;
        let scripted = !s.tip_message.is_empty() || s.older.contains_key(view.as_arg());
        let blocks: Vec<HistoryBlock> = if scripted {
            let block = |id: String, state: String, seq: u64, message: &str| HistoryBlock {
                block_id: id,
                ref_state_id: state,
                update_seq: seq,
                kind: "Normal".to_owned(),
                rollback_block: false,
                patch_count: 1,
                patch_messages: if message.is_empty() {
                    Vec::new()
                } else {
                    vec![PatchMessage {
                        patch_id: format!("{seq:064x}"),
                        message: message.to_owned(),
                    }]
                },
                previous_ref_state_id: None,
            };
            let mut blocks = vec![block(
                block_id(s.version),
                state_id(s.version),
                s.version,
                &s.tip_message,
            )];
            let mut seq = s.version;
            for (id, message) in s.older.get(view.as_arg()).into_iter().flatten() {
                seq = seq.saturating_sub(1);
                blocks.push(block(id.clone(), state_id(seq), seq, message));
            }
            if let Some(limit) = limit {
                blocks.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
            }
            blocks
        } else {
            let limit = limit.map_or(1_000, |l| usize::try_from(l).unwrap_or(usize::MAX));
            let top = view
                .as_arg()
                .strip_prefix("heads/")
                .and_then(|name| s.view_versions.get(name).copied())
                .unwrap_or(s.version);
            (1..=top)
                .rev()
                .take(limit)
                .map(|v| HistoryBlock {
                    block_id: block_id(v),
                    ref_state_id: state_id(v),
                    update_seq: v,
                    kind: if v == 1 { "Root" } else { "Normal" }.to_owned(),
                    rollback_block: false,
                    patch_count: 1,
                    patch_messages: s
                        .messages
                        .get(&v)
                        .map(|m| {
                            vec![PatchMessage {
                                patch_id: format!("{v:064x}"),
                                message: m.clone(),
                            }]
                        })
                        .unwrap_or_default(),
                    previous_ref_state_id: (v > 1).then(|| state_id(v - 1)),
                })
                .collect::<Vec<_>>()
        };
        Ok(History {
            schema_version: "log-report-v1".to_owned(),
            view: view.to_string(),
            blocks,
        })
    }

    fn change(&self, _: &Path, id: &str) -> Result<Change> {
        let mut s = self.state();
        s.show_calls += 1;
        if let Some(known) = s.shows.get(id).cloned() {
            return known;
        }
        s.touch_shows += 1;
        if s.fail_show {
            return Err(busy());
        }
        let paths = s.touched.get(id).cloned().unwrap_or_default();
        Ok(Change {
            schema_version: "show-report-v1".to_owned(),
            patches: vec![Patch {
                patch_id: "p".repeat(64),
                queued: false,
                operations: paths
                    .into_iter()
                    .map(|p| Operation {
                        kind: "edit-text".to_owned(),
                        paths: vec![PathRef {
                            path: Some(p),
                            unresolved_node_id: None,
                        }],
                    })
                    .collect(),
            }],
        })
    }

    fn diff(&self, _: &Path, from: &Point, to: &Point, paths: &[&str]) -> Result<Diff> {
        let mut s = self.state();
        s.diffs.push((
            from.clone(),
            to.clone(),
            paths.iter().map(|p| (*p).to_owned()).collect(),
        ));
        s.diff.clone().unwrap_or_else(|| unsupported("diff"))
    }

    fn plan(&self, _: &Path, _: &Point) -> Result<Materialized> {
        unsupported("extract")
    }

    fn materialize(
        &self,
        _: &Path,
        point: &Point,
        scratch: &Path,
        name: &str,
        _: ExtractBounds,
    ) -> Result<Materialized> {
        let files = {
            let s = self.state();
            match point {
                Point::Block(id) => s
                    .snapshots
                    .iter()
                    .find(|(v, _)| block_id(**v) == *id)
                    .map(|(_, f)| f.clone()),
                Point::View(_) => Some(s.files.clone()),
            }
        }
        .ok_or_else(|| StorageError::Refused {
            verb: "extract",
            message: "no such block".to_owned(),
            kind: None,
            reason: None,
        })?;
        let target = scratch.join(name);
        std::fs::create_dir_all(&target).expect("target");
        for (path, bytes) in &files {
            let at = target.join(path);
            std::fs::create_dir_all(at.parent().expect("parent")).expect("dirs");
            std::fs::write(&at, bytes).expect("file");
        }
        Ok(Materialized {
            schema_version: "extract-report-v1".to_owned(),
            point: point.to_string(),
            point_kind: "ref".to_owned(),
            target_block_id: "b".repeat(64),
            claim_parent_block_id: None,
            provisional: false,
            written: true,
            file_count: files.len() as u64,
            total_bytes: 0,
            largest_file_bytes: 0,
        })
    }

    fn verify(&self, _: &Path) -> Result<Verification> {
        let mut s = self.state();
        s.verifies += 1;
        s.verify.clone().unwrap_or_else(|| unsupported("verify"))
    }
}

pub struct TempDir(pub PathBuf);

static NEXT: AtomicUsize = AtomicUsize::new(0);

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!("inklkunn-web-{}-{tag}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("temp");
        TempDir(p)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A wiki with its repository, and the services over them.
pub struct World {
    pub fake: Arc<Fake>,
    pub store: Arc<MemoryStore>,
    pub wiki: WikiRecord,
    pub services: Arc<Services>,
    pub audit: Arc<MemoryAudit>,
    pub log: Arc<Mutex<Vec<String>>>,
    _dir: TempDir,
}

pub const NOW: i64 = 1_700_000_000;

impl World {
    /// A proposal of `author` held for review, its records written **without the proposal service's judgement of
    /// its knowledge files** (the service refuses at submit what the acceptance would always refuse, K7): what
    /// an older record can still hold, and what the proposal page then has to say.
    pub fn hold_unjudged(
        &self,
        author: &inklkunn_store::AccountId,
        summary: &str,
        files: Vec<inklkunn_store::FileChange>,
    ) -> inklkunn_store::ProposalRecord {
        use inklkunn_store::{
            ProposalChange, ProposalOp, ProposalRecord, ProposalState, ProposalStore,
            ProposalTransition, RevisionContent, RevisionRecord,
        };
        let content = RevisionContent {
            base: self
                .services
                .proposals
                .capture_base(&self.wiki, None)
                .expect("a base"),
            files,
            renames: Vec::new(),
            minor: false,
            automated: false,
        };
        let record = ProposalRecord {
            id: inklkunn_store::ProposalId::new(),
            wiki: self.wiki.id.clone(),
            view: self.wiki.default_view.clone(),
            state: ProposalState::Draft,
            author: author.clone().into(),
            summary: summary.to_owned(),
            sources: Vec::new(),
            superseded_by: None,
            created_at: 1_000,
            updated_at: 1_000,
            submitted_at: None,
            closed_at: None,
        };
        let step = |op, from, to| ProposalTransition {
            proposal: record.id.clone(),
            op,
            from,
            to,
            actor: author.clone().into(),
            reason: None,
            at: 1_000,
        };
        self.store
            .create_proposal(
                &record,
                &content,
                &step(ProposalOp::Create, None, ProposalState::Draft),
            )
            .expect("created");
        self.store
            .change_proposal(&ProposalChange {
                transition: step(
                    ProposalOp::Submit,
                    Some(ProposalState::Draft),
                    ProposalState::HeldForReview,
                ),
                text: None,
                revision: Some(RevisionRecord {
                    proposal: record.id.clone(),
                    seq: 1,
                    content,
                    created_at: 1_000,
                }),
                superseded_by: None,
            })
            .expect("held")
    }

    pub fn new(slug: &str, name: &str, files: &[(&str, &str)]) -> World {
        Self::with_visibility(slug, name, Visibility::Public, files)
    }

    pub fn with_visibility(
        slug: &str,
        name: &str,
        visibility: Visibility,
        files: &[(&str, &str)],
    ) -> World {
        let dir = TempDir::new("world");
        let fake = Fake::new(files);
        let store = Arc::new(MemoryStore::new());
        let wiki = store
            .create(NewWiki {
                visibility,
                ..NewWiki::new(
                    Slug::new(slug).expect("slug"),
                    DisplayName::new(name).expect("name"),
                )
            })
            .expect("wiki");
        let layout = RootLayout::new(dir.0.join("root"));
        let storage: Arc<dyn Storage> = fake.clone();
        let (services, audit, log) = assemble(storage, &store, layout);
        World {
            fake,
            store,
            wiki,
            services,
            audit,
            log,
            _dir: dir,
        }
    }

    /// The same world served by `services` instead (a test replaces one service, over the same records).
    pub fn with_services(self, services: Arc<Services>) -> World {
        World { services, ..self }
    }

    /// What the operator is told so far: the log without the line each request leaves (`logged_all` has those too).
    pub fn logged(&self) -> Vec<String> {
        self.logged_all()
            .into_iter()
            .filter(|line| !inklkunn_web::logline::is_request_line(line))
            .collect()
    }

    /// The operator's log so far, every line.
    pub fn logged_all(&self) -> Vec<String> {
        self.log
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The line of the log that names this wiki (by its id): a read of it that could not be made, say.
    pub fn names_the_wiki(&self, line: &str) -> bool {
        line.contains(&format!("wiki={}", self.wiki.id))
    }
}

/// A page file with a title and a body.
pub fn page(front: &[&str], body: &str) -> String {
    let mut s = String::from("---\n");
    for l in front {
        s.push_str(l);
        s.push('\n');
    }
    s.push_str("---\n\n");
    s.push_str(body);
    s
}

/// The services over any storage: the read service (no hold on the tip), the verifier, an authorizer over the
/// store and an anonymous identity.
pub fn assemble(
    storage: Arc<dyn Storage>,
    store: &Arc<MemoryStore>,
    layout: RootLayout,
) -> (Arc<Services>, Arc<MemoryAudit>, Arc<Mutex<Vec<String>>>) {
    assemble_under(storage, store, layout, None)
}

/// The same world, served by a read service whose file route may hold at most `bytes` of the admission budget at once.
pub fn with_file_share(w: &World, bytes: u64) -> World {
    with_file_limits(w, Some(bytes), None)
}

/// The same world, served by a read service whose file route holds at most `share` of the admission budget at once and serves files of
/// at most `max` bytes (`None`: as the server defaults).
pub fn with_file_limits(w: &World, share: Option<u64>, max: Option<u64>) -> World {
    let dir = TempDir::new("share");
    let layout = RootLayout::new(dir.0.join("root"));
    let storage: Arc<dyn Storage> = w.fake.clone();
    let (services, audit, log) = assemble_shared(storage, &w.store, layout, None, share, max);
    World {
        fake: w.fake.clone(),
        store: w.store.clone(),
        wiki: w.wiki.clone(),
        services,
        audit,
        log,
        _dir: dir,
    }
}

/// The rules a test fixes for every wiki of the world: what the read service would have read from the default view's tip.
struct FixedRules(Arc<inklkunn_core::governance::Rules>);

impl inklkunn_core::RulesSource for FixedRules {
    fn rules(
        &self,
        _: &inklkunn_store::WikiId,
    ) -> std::result::Result<Arc<inklkunn_core::governance::Rules>, inklkunn_core::SourceError>
    {
        Ok(self.0.clone())
    }
}

/// The block of the rules `under` fixes.
pub const POLICY_BLOCK: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// The same wiki, repository and records served under the rules of `policy` (the text of a policy file), as if they had been
/// accepted at [`POLICY_BLOCK`]: the authorizer, the people service and the proposal service all read them.
pub fn under(w: &World, policy: &str) -> World {
    let rules = inklkunn_core::governance::Rules::read(
        Some(POLICY_BLOCK.to_owned()),
        inklkunn_core::governance::read_policy(policy.as_bytes()).expect("a policy"),
        inklkunn_core::governance::Constitution::default(),
        &inklkunn_core::governance::PlatformLimits::default(),
    );
    under_rules(w, rules)
}

/// The same wiki served under any [`Rules`](inklkunn_core::governance::Rules): a constitution of its own, a fault, a block.
pub fn under_rules(w: &World, rules: inklkunn_core::governance::Rules) -> World {
    let dir = TempDir::new("under");
    let layout = RootLayout::new(dir.0.join("root"));
    let storage: Arc<dyn Storage> = w.fake.clone();
    let rules = Arc::new(rules);
    let (services, audit, log) =
        assemble_under(storage, &w.store, layout, Some(Arc::new(FixedRules(rules))));
    with_accounts(World {
        fake: w.fake.clone(),
        store: w.store.clone(),
        wiki: w.wiki.clone(),
        services,
        audit,
        log,
        _dir: dir,
    })
}

/// [`assemble`] with the rules of every wiki fixed, when `rules` is given.
pub fn assemble_under(
    storage: Arc<dyn Storage>,
    store: &Arc<MemoryStore>,
    layout: RootLayout,
    rules: Option<Arc<dyn inklkunn_core::RulesSource>>,
) -> (Arc<Services>, Arc<MemoryAudit>, Arc<Mutex<Vec<String>>>) {
    assemble_shared(storage, store, layout, rules, None, None)
}

/// [`assemble_under`], with the file route's share of the admission budget set when `file_share` is given.
fn assemble_shared(
    storage: Arc<dyn Storage>,
    store: &Arc<MemoryStore>,
    layout: RootLayout,
    rules: Option<Arc<dyn inklkunn_core::RulesSource>>,
    file_share: Option<u64>,
    file_max: Option<u64>,
) -> (Arc<Services>, Arc<MemoryAudit>, Arc<Mutex<Vec<String>>>) {
    let tombstones = Arc::new(inklkunn_core::tombstone::Tombstones::new(
        store.clone(),
        store.clone(),
        store.clone(),
    ));
    let mut read = ReadService::new(
        storage.clone(),
        store.clone(),
        store.clone(),
        layout.clone(),
        ReadConfig {
            tip_ttl: std::time::Duration::ZERO,
            file_max_bytes: file_max.unwrap_or(ReadConfig::default().file_max_bytes),
            ..ReadConfig::default()
        },
        None,
    )
    .with_revision_flags(store.clone())
    .with_removals(store.clone())
    .with_accounts(store.clone())
    .with_tombstones(tombstones.clone())
    .with_content_origin("http://localhost:8081")
    .with_clock(|| NOW);
    if let Some(bytes) = file_share {
        read = read.with_file_share(bytes);
    }
    let read = Arc::new(read);
    let verifier = Arc::new(Verifier::new(storage, store.clone(), layout).with_clock(|| NOW));
    let audit = Arc::new(MemoryAudit::new());
    let mut authz = StoreAuthz::new(store.clone(), store.clone()).with_restrictions(store.clone());
    if let Some(rules) = rules {
        authz = authz.with_rules(rules);
    }
    // A restriction is read by this clock: a test sets one for a number of days from `NOW`.
    let authorizer = Arc::new(
        Authorizer::new(Arc::new(authz), audit.clone())
            .with_clock(|| NOW)
            // Temporary protections (RFC 006 D-7) are kept in the same store, under the operator's default limit.
            .with_protections(
                store.clone(),
                inklkunn_core::governance::PlatformLimits::default(),
            ),
    );
    let people = Arc::new(PeopleService::new(
        (*authorizer).clone(),
        store.clone(),
        store.clone(),
        store.clone(),
        audit.clone(),
        inklkunn_core::governance::PlatformLimits::default(),
    ));
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = log.clone();
    let inbox = Arc::new(
        Inbox::new(
            store.clone(),
            store.clone(),
            store.clone(),
            store.clone(),
            (*authorizer).clone(),
        )
        .with_tombstones(tombstones.clone())
        .with_clock(|| NOW),
    );
    let notifier = Arc::new(
        Notifier::new(
            store.clone(),
            store.clone(),
            store.clone(),
            store.clone(),
            (*authorizer).clone(),
        )
        .with_clock(|| NOW),
    );
    let proposals = Arc::new(
        ProposalService::new(
            store.clone(),
            store.clone(),
            store.clone(),
            (*authorizer).clone(),
            read.clone(),
            QuotaConfig::default(),
        )
        .with_notifier(notifier.clone())
        .with_roles(store.clone())
        .with_tombstones(tombstones.clone())
        .with_claim_threads(store.clone(), read.clone())
        .with_clock(|| NOW),
    );
    let moderation = Arc::new(
        inklkunn_core::tombstone::ModerationService::new(
            (*authorizer).clone(),
            store.clone(),
            store.clone(),
            store.clone(),
            store.clone(),
            read.clone(),
            tombstones.clone(),
            audit.clone(),
        )
        .with_notifier(notifier),
    );
    let appeals = Arc::new(inklkunn_core::appeal::AppealService::new(
        (*authorizer).clone(),
        store.clone(),
        store.clone(),
        store.clone(),
        store.clone(),
        tombstones,
        audit.clone(),
        inklkunn_core::appeal::AppealLimits::default(),
    ));
    let services = Arc::new(Services {
        wikis: store.clone(),
        read,
        verifier,
        authorizer,
        inbox,
        identity: Arc::new(AnonymousOnly),
        proposals,
        acceptor: None,
        accounts: store.clone(),
        people,
        moderation,
        appeals,
        acceptances: store.clone(),
        acts: store.clone(),
        auth: None,
        content_addresses: None,
        log: Arc::new(move |line| {
            sink.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(line.to_owned());
        }),
        clock: || NOW,
    });
    (services, audit, log)
}

// ------------------------------------------------------------------------------------ over HTTP

/// What a request came to.
pub struct Answer {
    pub status: axum::http::StatusCode,
    pub headers: axum::http::HeaderMap,
    pub bytes: Vec<u8>,
}

impl Answer {
    pub fn body(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }
}

pub const APP: &str = "localhost:8080";
pub const CONTENT: &str = "localhost:8081";

/// The site over the world's services: both origins, as the binary builds it.
pub fn site(w: &World) -> axum::Router {
    inklkunn_web::routes::site_with(
        &inklkunn_web::WebConfig::new(
            "127.0.0.1:8080",
            "http://localhost:8080",
            "http://localhost:8081",
        )
        .unwrap(),
        Some(w.services.clone()),
    )
    .unwrap()
}

/// One request to `host` (`APP` or `CONTENT`).
pub async fn request(
    w: &World,
    host: &str,
    method: &str,
    uri: &str,
    extra: &[(&str, &str)],
) -> Answer {
    use tower::ServiceExt as _;
    let mut req = axum::http::Request::builder()
        .method(method)
        .uri(uri)
        .header(axum::http::header::HOST, host);
    for (k, v) in extra {
        req = req.header(*k, *v);
    }
    let res = site(w)
        .oneshot(req.body(axum::body::Body::empty()).unwrap())
        .await
        .unwrap();
    let (parts, body) = res.into_parts();
    Answer {
        status: parts.status,
        headers: parts.headers,
        bytes: axum::body::to_bytes(body, 1 << 24).await.unwrap().to_vec(),
    }
}

/// `GET` on the application origin.
pub async fn get(w: &World, uri: &str) -> Answer {
    request(w, APP, "GET", uri, &[]).await
}

/// Who a request is, for the tests of readers who are not anonymous: the account named by the header
/// `x-test-account` (a session, which carries every scope), else anonymous. A request that presents
/// `Authorization: Bearer <scope>.<account id>` is that account with a token of that scope, whatever else it
/// carries; a token in any other form does not authenticate, so the request is anonymous (as the real
/// implementation answers for a token that is unknown, expired or revoked).
pub struct HeaderAccount(inklkunn_core::IdentityAuthority);

/// The CSRF synchronizer token of every test session. A write made as a test account must present it (the
/// real implementation checks the token of the session the cookie names); `post_form` adds it.
pub const TEST_CSRF: &str = "test-session-token";

/// An extra header name `send_body` takes to mean "present no session token with this write", and does not send.
pub const NO_TOKEN: &str = "x-test-no-token";

impl inklkunn_web::Identify for HeaderAccount {
    fn session(&self, headers: &axum::http::HeaderMap) -> Option<inklkunn_web::SessionView> {
        if headers.contains_key("authorization") {
            return None;
        }
        let account = headers
            .get("x-test-account")
            .and_then(|v| v.to_str().ok())
            .and_then(inklkunn_store::AccountId::parse)?;
        Some(inklkunn_web::SessionView {
            account,
            display_name: "A test person".to_owned(),
            csrf: TEST_CSRF.to_owned(),
        })
    }

    fn for_write(
        &self,
        headers: &axum::http::HeaderMap,
        csrf: Option<&str>,
    ) -> inklkunn_web::WriteIdentity {
        // A token judges a request alone; a session needs its token.
        if headers.contains_key("authorization") {
            return match self.principal(headers) {
                inklkunn_core::Principal::Anonymous => inklkunn_web::WriteIdentity::InvalidToken,
                p => inklkunn_web::WriteIdentity::Principal(p),
            };
        }
        match self.session(headers) {
            Some(_) if csrf != Some(TEST_CSRF) => inklkunn_web::WriteIdentity::CsrfMismatch,
            _ => inklkunn_web::WriteIdentity::Principal(self.principal(headers)),
        }
    }

    fn principal(&self, headers: &axum::http::HeaderMap) -> inklkunn_core::Principal {
        if let Some(auth) = headers.get("authorization") {
            return auth
                .to_str()
                .ok()
                .and_then(|v| v.split_once(' '))
                .and_then(|(_, token)| token.split_once('.'))
                .and_then(|(scope, account)| {
                    Some((
                        inklkunn_store::Scope::parse(scope)?,
                        inklkunn_store::AccountId::parse(account)?,
                    ))
                })
                .map_or(inklkunn_core::Principal::Anonymous, |(scope, id)| {
                    inklkunn_core::Principal::token(&self.0, id, scope)
                });
        }
        headers
            .get("x-test-account")
            .and_then(|v| v.to_str().ok())
            .and_then(inklkunn_store::AccountId::parse)
            .map_or(inklkunn_core::Principal::Anonymous, |id| {
                inklkunn_core::Principal::session(&self.0, id)
            })
    }
}

/// The world with requests that carry `x-test-account` taken as that account.
pub fn with_accounts(mut w: World) -> World {
    w.services = Arc::new(Services {
        identity: Arc::new(HeaderAccount(inklkunn_core::IdentityAuthority::for_tests())),
        ..(*w.services).clone()
    });
    w
}

/// The operator's secret the tests' content-origin key is derived from.
pub const CONTENT_SECRET: &[u8] = b"content-test-secret-0123456789\n";

/// The world with a key for the content origin's signed addresses (RFC 011 D-4), derived from [`CONTENT_SECRET`] as the binary derives it
/// from the operator's secret file; the same key is returned so that a test can write an address as a page would.
pub fn with_content_addresses(mut w: World) -> (World, Arc<inklkunn_core::ContentAddressKey>) {
    let file = w._dir.0.join("content-secret");
    std::fs::write(&file, CONTENT_SECRET).expect("secret");
    let key = Arc::new(inklkunn_core::ContentAddressKey::open(&file).expect("a key"));
    w.services = Arc::new(Services {
        content_addresses: Some(key.clone()),
        ..(*w.services).clone()
    });
    (w, key)
}

/// Let `account` read the wiki (an observer).
pub fn let_read(w: &World, account: &inklkunn_store::AccountId) {
    use inklkunn_store::{Account, AccountStore, Role, RoleGrant, RoleStore};
    w.store
        .add_account(&Account {
            id: account.clone(),
            display_name: DisplayName::new("A reader").unwrap().into(),
            local: None,
            created_at: NOW,
            disabled: false,
        })
        .unwrap();
    w.store
        .grant(RoleGrant {
            account: account.clone(),
            wiki: w.wiki.id.clone(),
            role: Role::Observer,
            granted_by: None,
            granted_at: NOW,
        })
        .unwrap();
}

/// A fixed account id for the tests of proposals: the `n`-th person.
pub fn person(n: u8) -> inklkunn_store::AccountId {
    inklkunn_store::AccountId::parse(&format!("019a0000-0000-7000-8000-0000000001{n:02x}")).unwrap()
}

/// Add the account `id`, named `name`, with `role` in the wiki (none: no role at all).
pub fn add_person(
    w: &World,
    id: &inklkunn_store::AccountId,
    name: &str,
    role: Option<inklkunn_store::Role>,
) {
    use inklkunn_store::{Account, AccountStore, RoleGrant, RoleStore};
    w.store
        .add_account(&Account {
            id: id.clone(),
            display_name: DisplayName::new(name).unwrap().into(),
            local: None,
            created_at: NOW - 30 * 24 * 3600,
            disabled: false,
        })
        .unwrap();
    if let Some(role) = role {
        w.store
            .grant(RoleGrant {
                account: id.clone(),
                wiki: w.wiki.id.clone(),
                role,
                granted_by: None,
                granted_at: NOW,
            })
            .unwrap();
    }
}

/// One request to the application origin from `account` (the header the test identity reads), with a form
/// body and the headers a form post from the site carries.
pub async fn post_form(
    w: &World,
    uri: &str,
    account: Option<&inklkunn_store::AccountId>,
    fields: &[(&str, &str)],
) -> Answer {
    // A signed-in person's form carries the session's token, as every form the pages draw does.
    let token = account.map(|_| ("csrf", TEST_CSRF));
    let body: String = fields
        .iter()
        .copied()
        .chain(token)
        .map(|(k, v)| {
            format!(
                "{}={}",
                inklkunn_markup::percent_encode(k),
                inklkunn_markup::percent_encode(v)
            )
        })
        .collect::<Vec<_>>()
        .join("&");
    send_body(
        w,
        "POST",
        uri,
        account,
        &[("sec-fetch-site", "same-origin"), (NO_TOKEN, "")],
        body,
    )
    .await
}

/// The same with the body as it is, and any extra headers.
pub async fn send_body(
    w: &World,
    method: &str,
    uri: &str,
    account: Option<&inklkunn_store::AccountId>,
    extra: &[(&str, &str)],
    body: String,
) -> Answer {
    use tower::ServiceExt as _;
    let mut req = axum::http::Request::builder()
        .method(method)
        .uri(uri)
        .header(axum::http::header::HOST, APP)
        .header("content-type", "application/x-www-form-urlencoded");
    // A signed-in person's write presents the session's token (here in the header a client that is not a
    // form uses), unless the test is about a write that does not.
    let without_token = extra.iter().any(|(k, _)| *k == NO_TOKEN);
    if let Some(account) = account {
        req = req.header("x-test-account", account.as_str());
        if !without_token {
            req = req.header(inklkunn_web::CSRF_HEADER, TEST_CSRF);
        }
    }
    for (k, v) in extra.iter().filter(|(k, _)| *k != NO_TOKEN) {
        req = req.header(*k, *v);
    }
    let res = site(w)
        .oneshot(req.body(axum::body::Body::from(body)).unwrap())
        .await
        .unwrap();
    let (parts, body) = res.into_parts();
    Answer {
        status: parts.status,
        headers: parts.headers,
        bytes: axum::body::to_bytes(body, 1 << 26).await.unwrap().to_vec(),
    }
}

/// The same wiki, repository and records served by services built again: a new session of the same server.
pub fn fresh(w: &World) -> World {
    let dir = TempDir::new("fresh");
    let layout = RootLayout::new(dir.0.join("root"));
    let storage: Arc<dyn Storage> = w.fake.clone();
    let (services, audit, log) = assemble(storage, &w.store, layout);
    with_accounts(World {
        fake: w.fake.clone(),
        store: w.store.clone(),
        wiki: w.wiki.clone(),
        services,
        audit,
        log,
        _dir: dir,
    })
}

/// `GET` from `account`.
pub async fn get_as(w: &World, uri: &str, account: Option<&inklkunn_store::AccountId>) -> Answer {
    match account {
        Some(a) => request(w, APP, "GET", uri, &[("x-test-account", a.as_str())]).await,
        None => get(w, uri).await,
    }
}

/// A held proposal as the acceptance will leave it: the transition to accepted by `acceptor`, and a sealed
/// acceptance record naming the change at version 2.
pub fn accept_by_hand(
    w: &World,
    proposal: &inklkunn_store::ProposalId,
    acceptor: &inklkunn_store::AccountId,
    proposer: &inklkunn_store::AccountId,
) {
    accept_by_hand_under(w, proposal, acceptor, proposer, None, false);
}

/// [`accept_by_hand`] under the rules set by `block` (none: the defaults), as the hatch when `hatch`.
pub fn accept_by_hand_under(
    w: &World,
    proposal: &inklkunn_store::ProposalId,
    acceptor: &inklkunn_store::AccountId,
    proposer: &inklkunn_store::AccountId,
    block: Option<&str>,
    hatch: bool,
) {
    use inklkunn_store::{
        AcceptanceId, AcceptanceOutcome, AcceptanceRecord, AcceptanceResult, AcceptanceStore,
        ProposalChange, ProposalOp, ProposalState, ProposalStore, ProposalTransition, Role,
    };
    let id = AcceptanceId::new();
    w.store
        .begin_acceptance(&AcceptanceRecord {
            policy_block: block.map(str::to_owned),
            hatch,
            id: id.clone(),
            proposal: proposal.clone(),
            revision: 1,
            wiki: w.wiki.id.clone(),
            view: "heads/main".to_owned(),
            acceptor: acceptor.clone(),
            acceptor_role: if hatch { Role::Admin } else { Role::Maintainer },
            policy_version: "bootstrap".to_owned(),
            proposer: proposer.clone().into(),
            digest: "d".repeat(64),
            bytes: 10,
            created_at: NOW,
        })
        .unwrap();
    w.store
        .finish_acceptance(&AcceptanceResult {
            acceptance: id,
            outcome: AcceptanceOutcome::Sealed {
                block_id: block_id(2),
                patch_id: "a".repeat(64),
            },
            at: NOW,
        })
        .unwrap();
    // The proposal is taken in after the change is sealed: only a proposal held for review begins an acceptance (RM-N7).
    w.store
        .change_proposal(&ProposalChange {
            transition: ProposalTransition {
                proposal: proposal.clone(),
                op: ProposalOp::Accept,
                from: Some(ProposalState::HeldForReview),
                to: ProposalState::Accepted,
                actor: acceptor.clone().into(),
                reason: None,
                at: NOW,
            },
            text: None,
            revision: None,
            superseded_by: None,
        })
        .unwrap();
}

/// A canonical patch message for an accepted proposal.
pub fn proposal_message(summary: &str, proposer: &str, acceptor: &str) -> String {
    format!(
        "{summary}\n\nProposal: 019a0000-0000-7000-8000-00000000aaaa\n\
         Proposed-By: 019a0000-0000-7000-8000-0000000000a1 ({proposer})\n\
         Accepted-By: 019a0000-0000-7000-8000-0000000000a2 ({acceptor})\n\
         Base: {}\nKind: proposal\n",
        "b".repeat(64)
    )
}

/// A canonical patch message for an import the service made itself.
pub fn import_message(summary: &str) -> String {
    format!(
        "{summary}\n\nProposed-By: system (inklkunn)\nAccepted-By: system (inklkunn)\n\
         Kind: import\nImported-From: bundle:sha256:abcd\n"
    )
}
