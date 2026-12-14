//! The wiki's whole history, read as a removal needs it (RFC 013 D-3, D-4): **every view, closed ones included, every block
//! once**, with the operations each block made and the message it carries. Nothing is guessed: a history that cannot be read
//! whole (a block whose message the parser refuses, a path no operation resolves, a fork that is not a fork) is an error that
//! names the change, and the plan refuses.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use inklkunn_prikk::storage::{HistoryBlock, Operation};
use inklkunn_prikk::{Point, Storage, StorageError};

use crate::message::Message;

/// The most blocks one view's log is read for: the reconciliation's bound (a longer one is refused, never cut).
const MOST_BLOCKS: u64 = 1_048_576;

/// What one operation of a block did, by path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// A file was made or written (`create-file`, `edit-text`, `replace-binary`).
    Write(String),
    /// A file was removed (`delete-node`).
    Delete(String),
    /// A file was renamed.
    Rename {
        /// Where it was.
        from: String,
        /// Where it is.
        to: String,
    },
    /// Something inklkunn never writes: a permission change, a symlink. The block is not one of inklkunn's.
    Other(String),
}

/// One block of the history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// The block's id.
    pub id: String,
    /// The block before it (every view that holds it agrees), `None` for the root.
    pub parent: Option<String>,
    /// prikk's own kind of block (`Root`, `Normal`).
    pub kind: String,
    /// Its update number in each view that holds it: the number of the change, kept by a rebuild.
    pub numbers: BTreeMap<String, u64>,
    /// The view's `RefState` id after it, in each view that holds it (they differ: RM-G3).
    pub states: BTreeMap<String, Vec<String>>,
    /// The messages of its patches (one for a change, two for a change a removal left with no effect).
    pub messages: Vec<String>,
    /// What its patches did, in order.
    pub ops: Vec<Op>,
}

impl Block {
    /// The message the block carries, read by the strict parser; `None` where it does not parse (or the block has none).
    pub fn message(&self) -> Option<Message> {
        let first = self.messages.first()?;
        // A block of two patches is one change: its two messages are one (RFC 013 D-4).
        if self.messages.iter().any(|m| m != first) {
            return None;
        }
        Message::parse(first).ok()
    }

    /// The paths a block wrote text or bytes at (a write, or the destination of a rename).
    pub fn written(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for op in &self.ops {
            let path = match op {
                Op::Write(p) => p.as_str(),
                Op::Rename { to, .. } => to.as_str(),
                Op::Delete(_) | Op::Other(_) => continue,
            };
            if !out.contains(&path) {
                out.push(path);
            }
        }
        out
    }
}

/// One view's log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewLog {
    /// The view (`heads/main`).
    pub name: String,
    /// Closed to writes.
    pub closed: bool,
    /// The repository's current branch.
    pub current: bool,
    /// The view's `RefState` id now.
    pub state: String,
    /// Its blocks, oldest first, each once.
    pub blocks: Vec<String>,
    /// Its log entries, oldest first: the block and the view's state after it. **More than one entry may stand at a block** (a
    /// `branch create` and a `branch close` each add one), and the new repository's log, made the same way, lines up with it entry by
    /// entry.
    pub entries: Vec<(String, String)>,
}

/// Every view and every block.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Whole {
    /// The views, in the order prikk lists them.
    pub views: Vec<ViewLog>,
    /// Every distinct block.
    pub blocks: BTreeMap<String, Block>,
}

/// Why the history could not be read whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unreadable {
    /// prikk could not answer. **Where it could not** (`views`, a view, a block's id), and never what it said: that is prikk's
    /// own text, and a removal prints ids only (RM-H6).
    Storage(String),
    /// The repository holds history received from another wiki (`remotes/…`): it is not this wiki's to rebuild.
    Received(String),
    /// A view is longer than the bound.
    TooLong(String),
    /// A block's operation names no path (a node id only): what it wrote cannot be told.
    Untraced(String),
    /// A block has two parents in two views: the views are not one tree.
    NotATree(String),
    /// A block that no view lists after another and that is not the wiki's first: the history before it is in no view, and a
    /// rebuild would never read it.
    Unrooted(String),
}

/// prikk could not answer at `at` (an id or a view's name). What it said is not kept.
fn storage_failed(_e: &StorageError, at: &str) -> Unreadable {
    Unreadable::Storage(at.to_owned())
}

/// What a block's operations were, or the block whose operation names no path.
fn ops_of(block: &str, operations: &[Operation]) -> Result<Vec<Op>, Unreadable> {
    let mut out = Vec::new();
    for op in operations {
        let paths: Vec<Option<&str>> = op.paths.iter().map(|p| p.path.as_deref()).collect();
        let one = |paths: &[Option<&str>]| match paths {
            [Some(p)] => Ok((*p).to_owned()),
            _ => Err(Unreadable::Untraced(block.to_owned())),
        };
        out.push(match op.kind.as_str() {
            "create-file" | "edit-text" | "replace-binary" => Op::Write(one(&paths)?),
            "delete-node" => Op::Delete(one(&paths)?),
            "rename-path" => match paths.as_slice() {
                [Some(from), Some(to)] => Op::Rename {
                    from: (*from).to_owned(),
                    to: (*to).to_owned(),
                },
                _ => return Err(Unreadable::Untraced(block.to_owned())),
            },
            _ => Op::Other(op.kind.clone()),
        });
    }
    Ok(out)
}

/// One view's whole log, oldest first: the read is asked larger while it comes back full, and a log past the bound is an
/// error and never a cut one.
fn view_blocks(
    storage: &dyn Storage,
    repo: &Path,
    view: &str,
) -> Result<Vec<HistoryBlock>, Unreadable> {
    let mut limit = 4_096_u64;
    loop {
        let history = storage
            .history(repo, &Point::View(view.to_owned()), Some(limit))
            .map_err(|e| storage_failed(&e, view))?;
        if (history.blocks.len() as u64) < limit {
            let mut blocks = history.blocks;
            blocks.reverse();
            return Ok(blocks);
        }
        if limit >= MOST_BLOCKS {
            return Err(Unreadable::TooLong(view.to_owned()));
        }
        limit = limit.saturating_mul(4).min(MOST_BLOCKS);
    }
}

/// Read every view and every block (one `log` a view, one `show` a block).
///
/// **A view's log is its own ref updates, not the history it inherited** (measured on prikk 0.54.0, 0.55.0 and 0.67.0): a view made
/// by `branch create` lists its first entry at the block it was made at, and nothing before it; a `branch create` and a `branch close`
/// each add an entry at the block the view stands on. So **a block's parent is read from the views that list it after another block**
/// (every view that does must agree), and a block that no view lists after another is the first block of the wiki, or is refused.
pub fn read_whole(storage: &dyn Storage, repo: &Path) -> Result<Whole, Unreadable> {
    let listed = storage
        .all_views(repo)
        .map_err(|e| storage_failed(&e, "the views"))?;
    let mut whole = Whole::default();
    let mut shown: BTreeSet<String> = BTreeSet::new();
    let mut parents: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for view in listed.views {
        if view.name.starts_with("remotes/") {
            return Err(Unreadable::Received(view.name));
        }
        let log = view_blocks(storage, repo, &view.name)?;
        let mut order = Vec::with_capacity(log.len());
        let mut entries: Vec<(String, String)> = Vec::with_capacity(log.len());
        let mut before: Option<String> = None;
        for entry in log {
            let id = entry.block_id.clone();
            if shown.insert(id.clone()) {
                let change = storage
                    .change(repo, &id)
                    .map_err(|e| storage_failed(&e, &id))?;
                let operations: Vec<Operation> = change
                    .patches
                    .iter()
                    .flat_map(|p| p.operations.iter().cloned())
                    .collect();
                whole.blocks.insert(
                    id.clone(),
                    Block {
                        id: id.clone(),
                        parent: None,
                        kind: entry.kind.clone(),
                        numbers: BTreeMap::new(),
                        states: BTreeMap::new(),
                        messages: entry
                            .patch_messages
                            .iter()
                            .map(|m| m.message.clone())
                            .collect(),
                        ops: ops_of(&id, &operations)?,
                    },
                );
            }
            // **An entry is a ref state, not always a block**: its state is kept beside the block's others, in the view's own
            // order, and the block keeps its first entry's number in the view.
            let again = before.as_deref() == Some(id.as_str());
            if let Some(block) = whole.blocks.get_mut(&id) {
                if !again {
                    block.numbers.insert(view.name.clone(), entry.update_seq);
                }
                block
                    .states
                    .entry(view.name.clone())
                    .or_default()
                    .push(entry.ref_state_id.clone());
            }
            entries.push((id.clone(), entry.ref_state_id.clone()));
            if !again {
                if let Some(parent) = &before {
                    parents
                        .entry(id.clone())
                        .or_default()
                        .insert(parent.clone());
                }
                before = Some(id.clone());
                order.push(id);
            }
        }
        whole.views.push(ViewLog {
            name: view.name,
            closed: view.closed,
            current: view.current,
            state: view.state_id,
            blocks: order,
            entries,
        });
    }
    for (id, found) in parents {
        let mut found = found.into_iter();
        let (Some(parent), None) = (found.next(), found.next()) else {
            return Err(Unreadable::NotATree(id));
        };
        if let Some(block) = whole.blocks.get_mut(&id) {
            block.parent = Some(parent);
        }
    }
    // **Every block but the first of the wiki has a parent**, and the first is prikk's `Root`: a block with none that is not a root
    // is the start of a view whose earlier history no view lists, which a rebuild would never read (RM-H14).
    if let Some(b) = whole
        .blocks
        .values()
        .find(|b| b.parent.is_none() && b.kind != "Root")
    {
        return Err(Unreadable::Unrooted(b.id.clone()));
    }
    // More than one root: the views are not one tree.
    if let Some(b) = whole.blocks.values().filter(|b| b.parent.is_none()).nth(1) {
        return Err(Unreadable::NotATree(b.id.clone()));
    }
    Ok(whole)
}

impl Whole {
    /// The blocks from the first of the wiki to `tip`, oldest first: the history a view's tip stands on, inherited blocks included.
    pub fn ancestry(&self, tip: &str) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        let mut at = self.blocks.get(tip);
        while let Some(block) = at {
            out.push(block.id.as_str());
            at = block.parent.as_deref().and_then(|p| self.blocks.get(p));
        }
        out.reverse();
        out
    }
}
