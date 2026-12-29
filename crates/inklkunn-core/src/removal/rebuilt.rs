//! **What the rebuilt history writes, change by change** (RFC 013 D-4): each change as it was, minus the removed parts, in its
//! place. A pure function of the history's operations and the digests of what each change wrote.
//!
//! - **A removed content path writes the parent's text:** the operation on it is left out, and the file stays as the rebuilt
//!   parent has it; where the change created it, nothing is written (a removed *file* writes neither path).
//! - **An operation on a path the rebuilt tree does not have** (a later rename of a page whose creation was removed, a delete)
//!   is dropped, and **the tree is written as recorded**: what the change wrote at a path it did not remove is written whole,
//!   whether or not the tree had the path before.
//! - **A change left with nothing to write keeps its place** (RFC 013 Q-2): the rebuild seals it as two patches on the reserved
//!   path. That includes an innocent change that only restored what the removed one changed. Its place and number are kept.
//!
//! The state each change begins from is the rebuilt tree of its parent, by digest, per view: a view's state at a fork is the
//! tree of the block it was made from.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::history::{Block, Op, Whole};

/// The reserved path of a change with no effect (RFC 013 D-4; handoff RM-T0 (b)): **at the repository's root**, refused to every
/// writer by the signer's path check, and left out by the read side's `classify`.
pub const NO_EFFECT_PATH: &str = ".no-effect";

/// The suffix of an attachment's sidecar.
const SIDECAR: &str = ".meta.yaml";

/// What is removed of a history: the content paths (a block, a path), and the blocks whose summary or author goes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Removal {
    /// `(block, path)` whose content is removed. An attachment's sidecar goes with its file.
    pub content: BTreeSet<(String, String)>,
    /// Blocks whose summary is taken out.
    pub summary: BTreeSet<String>,
    /// Blocks whose author is taken out.
    pub author: BTreeSet<String>,
    /// A deleted account: wherever a message names it, its name goes and its id stays (RFC 013 D-9).
    pub deleted: Option<inklkunn_store::AccountId>,
    /// An imported author's name that goes out of every message that carries it, the kind staying (RFC 013 D-9). Printed nowhere.
    pub imported_name: Option<super::selection::SecretName>,
    /// The proposals whose proposer a hide takes out, by the mask's own rule (RM-S3): a proposal has one proposer, so one hidden author of
    /// any of its revisions hides the name wherever the proposal is named. Set by the plan, from the hides.
    pub author_proposals: BTreeSet<String>,
    /// The changes those proposals were accepted as, and the changes whose author goes (a superset of [`Removal::author`]): the changes a
    /// stored copy is **of** when its author part goes with the proposal's (RM-S3). Set by the plan.
    pub author_changes: BTreeSet<String>,
}

impl Removal {
    /// **What the removal takes out of one message, the one definition** (RM-S2): the message of a change made again by the rebuild and a
    /// stored copy of a message both ask it, so that the two cannot differ in what they take out.
    ///
    /// `quoted` is [`super::build::removed_summaries`]: a rollback made before H-7 quotes the summary it undid in its own summary line, and
    /// that goes with it. `content`, `summary` and `author` are what the removal takes from the change the message is of; none of them
    /// where the message is of no change. A deleted account's name and an imported author's go wherever the message names them.
    pub fn of_message<'a>(
        &'a self,
        message: &inklkunn_signer::message::Message,
        quoted: &[String],
        content: bool,
        summary: bool,
        author: bool,
    ) -> inklkunn_signer::message::Removal<'a> {
        let quoting = quoted
            .iter()
            .any(|s| crate::read::quoted_summary(message.summary().as_str(), s));
        inklkunn_signer::message::Removal {
            content,
            summary: summary || quoting,
            author,
            deleted: self.deleted.as_ref(),
            imported_name: self.imported_name.as_ref().map(|n| n.as_str()),
        }
    }

    /// Is the content of `(block, path)` removed?
    pub fn removes(&self, block: &str, path: &str) -> bool {
        self.content.contains(&(block.to_owned(), path.to_owned()))
    }

    /// Does the change lose any content?
    pub fn touches(&self, block: &str) -> bool {
        self.content.iter().any(|(b, _)| b == block)
    }

    /// Add a path and the sidecar a file in `attachments/` has beside it.
    pub fn add_content(&mut self, block: &str, path: &str) {
        self.content.insert((block.to_owned(), path.to_owned()));
        if path.starts_with("attachments/") && !path.ends_with(SIDECAR) {
            self.content
                .insert((block.to_owned(), format!("{path}{SIDECAR}")));
        }
    }
}

/// What the rebuild writes for one change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rebuilt {
    /// The change as it was.
    pub old: String,
    /// The renames, in order (`prikk mv`, so a page keeps its identity).
    pub renames: Vec<(String, String)>,
    /// The paths removed.
    pub deletes: Vec<String>,
    /// The paths written whole, **as the old change wrote them**.
    pub writes: Vec<String>,
    /// Nothing is left to write: the change is sealed as two patches on [`NO_EFFECT_PATH`].
    pub no_effect: bool,
}

/// The digest of what a block wrote at each path it wrote, `None` for a path it did not leave a file at.
pub type Digests = HashMap<(String, String), Option<String>>;

/// The blocks in the order a rebuild seals them: parents before children, each view's own blocks after its fork point, the views
/// in the order they are listed (depth first), every block once.
pub fn order(whole: &Whole) -> Vec<String> {
    let mut children: BTreeMap<Option<&str>, Vec<&str>> = BTreeMap::new();
    for (id, block) in &whole.blocks {
        children
            .entry(block.parent.as_deref())
            .or_default()
            .push(id);
    }
    // Siblings in the order the views list them: the first view that holds a block gives its place.
    let mut place: HashMap<&str, usize> = HashMap::new();
    let mut at = 0;
    for view in &whole.views {
        for id in &view.blocks {
            place.entry(id.as_str()).or_insert_with(|| {
                at += 1;
                at
            });
        }
    }
    for list in children.values_mut() {
        list.sort_by_key(|id| place.get(id).copied().unwrap_or(usize::MAX));
    }
    let mut out = Vec::with_capacity(whole.blocks.len());
    let mut stack: Vec<&str> = children
        .get(&None)
        .map(|l| l.iter().rev().copied().collect())
        .unwrap_or_default();
    while let Some(id) = stack.pop() {
        out.push(id.to_owned());
        if let Some(list) = children.get(&Some(id)) {
            stack.extend(list.iter().rev().copied());
        }
    }
    out
}

/// What the rebuilt change writes, for every block, in [`order`].
pub fn rebuilt(whole: &Whole, removal: &Removal, digests: &Digests) -> Vec<Rebuilt> {
    let mut children: HashMap<&str, usize> = HashMap::new();
    for block in whole.blocks.values() {
        if let Some(p) = &block.parent {
            *children.entry(p.as_str()).or_default() += 1;
        }
    }
    // The rebuilt tree after each block still waiting for a child: cloned only where the history forks.
    let mut trees: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut out = Vec::with_capacity(whole.blocks.len());
    for id in order(whole) {
        let Some(block) = whole.blocks.get(&id) else {
            continue;
        };
        let before = match &block.parent {
            None => HashMap::new(),
            Some(p) => {
                let left = children.get_mut(p.as_str()).map(|n| {
                    *n -= 1;
                    *n
                });
                match left {
                    Some(0) => trees.remove(p).unwrap_or_default(),
                    _ => trees.get(p).cloned().unwrap_or_default(),
                }
            }
        };
        let (change, after) = change_of(block, removal, digests, before);
        if children.get(id.as_str()).copied().unwrap_or(0) > 0 {
            trees.insert(id.clone(), after);
        }
        out.push(change);
    }
    out
}

/// One block's rebuilt change and the tree it leaves.
fn change_of(
    block: &Block,
    removal: &Removal,
    digests: &Digests,
    mut tree: HashMap<String, String>,
) -> (Rebuilt, HashMap<String, String>) {
    let id = block.id.as_str();
    let recorded = |path: &str| -> Option<&String> {
        digests
            .get(&(id.to_owned(), path.to_owned()))
            .and_then(Option::as_ref)
    };
    // 1. The renames whose source the rebuilt tree has, in order.
    let mut renames: Vec<(String, String)> = Vec::new();
    for op in &block.ops {
        if let Op::Rename { from, to } = op
            && let Some(content) = tree.remove(from)
        {
            tree.insert(to.clone(), content);
            renames.push((from.clone(), to.clone()));
        }
    }
    let after_renames = tree.clone();
    // 2. Every path the block touched ends as it was recorded, unless its content is removed (then it stays as the rebuilt tree has
    //    it): written whole where it differs, removed where the block left no file.
    let mut touched: BTreeSet<&str> = BTreeSet::new();
    for op in &block.ops {
        match op {
            Op::Write(p) | Op::Delete(p) => {
                touched.insert(p);
            }
            Op::Rename { from, to } => {
                touched.insert(from);
                touched.insert(to);
            }
            Op::Other(_) => {}
        }
    }
    let (mut writes, mut deletes) = (Vec::new(), Vec::new());
    for path in touched {
        if removal.removes(id, path) {
            continue;
        }
        match recorded(path) {
            Some(digest) => {
                if tree.get(path) != Some(digest) {
                    writes.push(path.to_owned());
                    tree.insert(path.to_owned(), digest.clone());
                }
            }
            None => {
                if tree.remove(path).is_some() {
                    deletes.push(path.to_owned());
                }
            }
        }
    }
    let no_effect = renames.is_empty() && writes.is_empty() && deletes.is_empty();
    let _ = after_renames;
    (
        Rebuilt {
            old: block.id.clone(),
            renames,
            deletes,
            writes,
            no_effect,
        },
        tree,
    )
}

#[cfg(test)]
mod tests;
