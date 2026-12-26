//! **What a rebuild is made of** (RFC 013 D-4): the schedule of views (depth first, with the fork points read from the history, each
//! closed view closed only after everything is written), the act's list (for each block the message and the digest of the change
//! it will seal) and the source that reads each change's bytes from the old repository and checks them against what the plan
//! measured.
//!
//! **The schedule is a pure function of the history** and is tested as such: every close comes after the last write and the last
//! `branch create` of the view it closes, and the current branch of the new repository is the old one's.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use inklkunn_prikk::{Point, Storage};
use inklkunn_signer::message::{BlockId, Removal as MessageRemoval};
use inklkunn_signer::{
    BoundBlock, ChangeDigest, PreparedChange, PreparedFile, RebuildChange, RebuildOp, RebuildSpec,
    no_effect_digest,
};
use inklkunn_store::{RebuildBlock, RebuildState};

use super::history::{ViewLog, Whole};
use super::measure::digest_of;
use super::plan::MAX_FILE;
use super::rebuilt::{Digests, Rebuilt, Removal, rebuilt};

/// The first view of a wiki.
pub const FIRST_VIEW: &str = "heads/main";

/// Why a rebuild could not be set up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildError {
    /// The views do not make one forest the schedule can walk.
    Views(String),
    /// A file the plan measured is not what is there now (the wiki changed, or the reading failed).
    Differs {
        /// The change.
        block: String,
        /// Why.
        why: &'static str,
    },
    /// A message could not be rebuilt.
    Message(String),
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuildError::Views(m) | BuildError::Message(m) => f.write_str(m),
            BuildError::Differs { block, why } => write!(f, "change {block}: {why}"),
        }
    }
}

impl std::error::Error for BuildError {}

/// One step of the schedule, before any new id exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Seal the change rebuilt from `old` on `view`.
    Seal {
        /// The old block.
        old: String,
        /// The view.
        view: String,
    },
    /// `branch create <name> --from <from>`.
    CreateView {
        /// The new view.
        name: String,
        /// The view it is made from, whose tip is the new view's first block.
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

/// The schedule: every view depth first, each child made right after its fork point, and **every close at the end**, children
/// before their parents, the current branch made current first and (if it was closed) closed last.
///
/// # Errors
/// [`BuildError::Views`] when a view's first block is held by no view it could have been made from.
pub fn schedule(whole: &Whole) -> Result<Vec<Step>, BuildError> {
    let views = &whole.views;
    let bad = |m: String| BuildError::Views(m);
    let Some(primary) = views.iter().find(|v| v.name == FIRST_VIEW).or_else(|| {
        views.iter().find(|v| {
            v.blocks
                .first()
                .is_some_and(|b| whole.blocks.get(b).is_some_and(|b| b.parent.is_none()))
        })
    }) else {
        return Err(bad("no view starts at the wiki's first block".to_owned()));
    };
    // Each other view's parent view: one that lists its first block after another block; else (a view made at the first block) the
    // primary.
    let mut children: BTreeMap<&str, Vec<&ViewLog>> = BTreeMap::new();
    for w in views.iter().filter(|w| w.name != primary.name) {
        let Some(first) = w.blocks.first() else {
            return Err(bad(format!("view {} lists no block", w.name)));
        };
        let from = views
            .iter()
            .filter(|v| v.name != w.name)
            .find(|v| v.blocks.iter().skip(1).any(|b| b == first))
            .or_else(|| {
                primary
                    .blocks
                    .first()
                    .filter(|b| *b == first)
                    .map(|_| primary)
            });
        let Some(from) = from else {
            return Err(bad(format!(
                "view {} was made at a block no other view lists",
                w.name
            )));
        };
        children.entry(from.name.as_str()).or_default().push(w);
    }
    let mut out = Vec::new();
    let mut post: Vec<&str> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    emit(primary, 0, &children, &mut out, &mut post, &mut seen);
    if seen.len() != views.len() {
        return Err(bad(
            "a view is made from a view that is made from it".to_owned()
        ));
    }
    let Some(current) = views.iter().find(|v| v.current) else {
        return Err(bad("no view is the current branch".to_owned()));
    };
    out.push(Step::Switch {
        view: current.name.clone(),
    });
    for name in &post {
        let closed = views.iter().any(|v| v.name == *name && v.closed);
        if closed && *name != current.name {
            out.push(Step::Close {
                view: (*name).to_owned(),
            });
        }
    }
    if current.closed {
        out.push(Step::Close {
            view: current.name.clone(),
        });
    }
    Ok(out)
}

fn emit<'a>(
    view: &'a ViewLog,
    from: usize,
    children: &BTreeMap<&str, Vec<&'a ViewLog>>,
    out: &mut Vec<Step>,
    post: &mut Vec<&'a str>,
    seen: &mut Vec<&'a str>,
) {
    seen.push(view.name.as_str());
    for block in view.blocks.iter().skip(from) {
        out.push(Step::Seal {
            old: block.clone(),
            view: view.name.clone(),
        });
        for child in children.get(view.name.as_str()).into_iter().flatten() {
            if child.blocks.first() == Some(block) {
                out.push(Step::CreateView {
                    name: child.name.clone(),
                    from: view.name.clone(),
                });
                emit(child, 1, children, out, post, seen);
            }
        }
    }
    post.push(view.name.as_str());
}

/// The old blocks in the order the schedule seals them: the act's list.
pub fn sealed_order(steps: &[Step]) -> Vec<&str> {
    steps
        .iter()
        .filter_map(|s| match s {
            Step::Seal { old, .. } => Some(old.as_str()),
            _ => None,
        })
        .collect()
}

/// Reads each change's bytes from the old repository, **and checks each against what the plan measured**: the second look at D-2.
pub struct Source<'a> {
    /// prikk.
    pub storage: &'a dyn Storage,
    /// The old repository.
    pub repo: &'a Path,
    /// What the plan measured at each place.
    pub digests: &'a Digests,
}

impl Source<'_> {
    /// The change as the old history made it, minus what is removed.
    ///
    /// # Errors
    /// [`BuildError::Differs`] when a file cannot be read or is not what the plan measured.
    pub fn change(&self, r: &Rebuilt) -> Result<RebuildChange, BuildError> {
        if r.no_effect {
            return Ok(RebuildChange {
                files: Vec::new(),
                renames: Vec::new(),
                no_effect: true,
            });
        }
        let mut files = Vec::with_capacity(r.writes.len() + r.deletes.len());
        for path in &r.writes {
            let bytes = self
                .storage
                .read(self.repo, &Point::Block(r.old.clone()), path, MAX_FILE)
                .map_err(|_| BuildError::Differs {
                    block: r.old.clone(),
                    why: "a file the plan measured can no longer be read",
                })?;
            let measured = self
                .digests
                .get(&(r.old.clone(), path.clone()))
                .and_then(Option::as_ref);
            if measured != Some(&digest_of(&bytes)) {
                return Err(BuildError::Differs {
                    block: r.old.clone(),
                    why: "a file is not what the plan measured",
                });
            }
            files.push(PreparedFile {
                path: PathBuf::from(path),
                content: Some(bytes),
            });
        }
        for path in &r.deletes {
            files.push(PreparedFile {
                path: PathBuf::from(path),
                content: None,
            });
        }
        Ok(RebuildChange {
            files,
            renames: r
                .renames
                .iter()
                .map(|(a, b)| (PathBuf::from(a), PathBuf::from(b)))
                .collect(),
            no_effect: false,
        })
    }
}

/// The digest a change is bound to.
pub fn digest_of_change(change: &RebuildChange) -> ChangeDigest {
    if change.no_effect {
        no_effect_digest()
    } else {
        PreparedChange {
            files: change.files.clone(),
            renames: change.renames.clone(),
            message: String::new(),
        }
        .digest()
    }
}

/// The summaries the removal takes out (a rollback made before H-7 quotes the summary it undid: it goes with it).
pub fn removed_summaries(whole: &Whole, removal: &Removal) -> Vec<String> {
    removal
        .summary
        .iter()
        .filter_map(|b| whole.blocks.get(b).and_then(|b| b.message()))
        .map(|m| m.summary().as_str().to_owned())
        .collect()
}

/// The message of the change `old` as the rebuild seals it again (with the **old** base: the new one is not known yet). The one
/// definition: the act's list is made of it, and the plan searches it for what is removed (RM-H14).
///
/// # Errors
/// [`BuildError::Message`] when the message is not read or cannot be made again.
pub fn rebuilt_message(
    whole: &Whole,
    removal: &Removal,
    old: &str,
    removed_summaries: &[String],
) -> Result<inklkunn_signer::message::Message, BuildError> {
    let block = whole
        .blocks
        .get(old)
        .ok_or_else(|| BuildError::Message(format!("change {old} is not in the history")))?;
    let message = block
        .message()
        .ok_or_else(|| BuildError::Message(format!("the message of change {old} is not read")))?;
    let quoting = removed_summaries
        .iter()
        .any(|s| crate::read::quoted_summary(message.summary().as_str(), s));
    let by = MessageRemoval {
        content: removal.touches(old),
        summary: removal.summary.contains(old) || quoting,
        author: removal.author.contains(old),
        deleted: removal.deleted.as_ref(),
        imported_name: removal.imported_name.as_ref().map(|n| n.as_str()),
    };
    let from = BlockId::new(old).map_err(|e| BuildError::Message(e.to_string()))?;
    message
        .rebuilt(&by, from, message.base().cloned())
        .map_err(|e| BuildError::Message(format!("change {old}: {e}")))
}

/// What each view's log will be, entry by entry, as the old blocks the schedule makes it of: a `branch create` is the new view's
/// first entry, every seal one, a close one at the block the view stands on. **A view whose old log is anything else cannot be made
/// again entry for entry**, and the run's state map would stop it after a build; the plan asks here (RM-H14, ruling 5).
pub fn predicted_logs(whole: &Whole, steps: &[Step]) -> BTreeMap<String, Vec<String>> {
    let mut logs: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for step in steps {
        match step {
            Step::Seal { old, view } => logs.entry(view.clone()).or_default().push(old.clone()),
            Step::CreateView { name, from } => {
                let at = logs.get(from).and_then(|l| l.last()).cloned();
                if let Some(at) = at {
                    logs.entry(name.clone()).or_default().push(at);
                }
            }
            Step::Close { view } => {
                let tip = whole
                    .views
                    .iter()
                    .find(|v| v.name == *view)
                    .and_then(|v| v.blocks.last())
                    .cloned();
                if let Some(tip) = tip {
                    logs.entry(view.clone()).or_default().push(tip);
                }
            }
            Step::Switch { .. } => {}
        }
    }
    logs
}

/// The act's list, in the order the schedule seals: for each block its message (with the **old** base), the digest of its change,
/// every state of every view at it, and whether it has no effect.
///
/// # Errors
/// [`BuildError`] when a message cannot be rebuilt or a file is not what the plan measured.
pub fn act_blocks(
    whole: &Whole,
    removal: &Removal,
    digests: &Digests,
    steps: &[Step],
    source: &Source<'_>,
) -> Result<Vec<RebuildBlock>, BuildError> {
    let changes: BTreeMap<String, Rebuilt> = rebuilt(whole, removal, digests)
        .into_iter()
        .map(|r| (r.old.clone(), r))
        .collect();
    let removed_summaries = removed_summaries(whole, removal);
    let mut out = Vec::new();
    for old in sealed_order(steps) {
        let block = whole
            .blocks
            .get(old)
            .ok_or_else(|| BuildError::Message(format!("change {old} is not in the history")))?;
        let r = changes
            .get(old)
            .ok_or_else(|| BuildError::Message(format!("change {old} has no rebuild")))?;
        let rebuilt_message = rebuilt_message(whole, removal, old, &removed_summaries)?;
        let change = source.change(r)?;
        let states: Vec<RebuildState> = block
            .states
            .iter()
            .flat_map(|(view, list)| {
                list.iter().map(|s| RebuildState {
                    view: view.clone(),
                    old_state: s.clone(),
                })
            })
            .collect();
        out.push(RebuildBlock {
            old_block: old.to_owned(),
            states,
            message: rebuilt_message.to_text(),
            change_digest: digest_of_change(&change).to_hex(),
            no_effect: r.no_effect,
        });
    }
    Ok(out)
}

/// Every old state id with the new one: each view's log, entry by entry, against the new view's. A view whose log the new
/// repository does not repeat entry for entry (or at the block the old one stood at) cannot be mapped, and the run stops before the
/// swap (RFC 013 D-4, RM-G3).
///
/// `blocks` are the old blocks with the new ones; `built` are the new views, each newest first.
///
/// # Errors
/// [`BuildError::Views`] naming the view.
pub fn state_map(
    whole: &Whole,
    blocks: &[(String, String)],
    built: &[(String, Vec<(String, String)>)],
) -> Result<Vec<(String, String)>, BuildError> {
    let moved: BTreeMap<&str, &str> = blocks
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let mut out = Vec::new();
    for view in &whole.views {
        let new = built
            .iter()
            .find(|(name, _)| *name == view.name)
            .map(|(_, list)| list)
            .ok_or_else(|| {
                BuildError::Views(format!("view {} is not in the new repository", view.name))
            })?;
        if new.len() != view.entries.len() {
            return Err(BuildError::Views(format!(
                "view {} has {} log entries and the new one {}",
                view.name,
                view.entries.len(),
                new.len()
            )));
        }
        for ((old_block, old_state), (new_block, new_state)) in
            view.entries.iter().zip(new.iter().rev())
        {
            if moved.get(old_block.as_str()) != Some(&new_block.as_str()) {
                return Err(BuildError::Views(format!(
                    "view {} stands at another block in the new repository",
                    view.name
                )));
            }
            out.push((old_state.clone(), new_state.clone()));
        }
    }
    Ok(out)
}

/// What the signer is asked to make: the act's list, the views as they were, and the format.
pub fn spec(
    whole: &Whole,
    blocks: &[RebuildBlock],
    format: Option<u64>,
) -> Result<RebuildSpec, BuildError> {
    let mut bound = Vec::with_capacity(blocks.len());
    for b in blocks {
        let digest = hex_digest(&b.change_digest).ok_or_else(|| {
            BuildError::Message("a change digest is not 64 hex characters".to_owned())
        })?;
        bound.push(BoundBlock {
            old: b.old_block.clone(),
            message: b.message.clone(),
            change_digest: digest,
        });
    }
    let mut views: Vec<(String, bool)> = whole
        .views
        .iter()
        .map(|v| (v.name.clone(), v.closed))
        .collect();
    views.sort();
    let current = whole
        .views
        .iter()
        .find(|v| v.current)
        .map(|v| v.name.clone())
        .ok_or_else(|| BuildError::Views("no view is the current branch".to_owned()))?;
    Ok(RebuildSpec {
        format,
        bound,
        views,
        current,
    })
}

fn hex_digest(hex: &str) -> Option<ChangeDigest> {
    if hex.len() != 64 {
        return None;
    }
    let mut bytes = [0_u8; 32];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(ChangeDigest::from_bytes(bytes))
}

/// The schedule as the signer's operations, each change read when its turn comes (never all in memory).
pub fn ops<'a>(
    whole: &'a Whole,
    removal: &'a Removal,
    digests: &'a Digests,
    steps: &'a [Step],
    source: &'a Source<'a>,
) -> impl Iterator<Item = Result<RebuildOp, String>> + 'a {
    let changes: BTreeMap<String, Rebuilt> = rebuilt(whole, removal, digests)
        .into_iter()
        .map(|r| (r.old.clone(), r))
        .collect();
    steps.iter().map(move |s| {
        Ok(match s {
            Step::Seal { old, view } => {
                let r = changes
                    .get(old)
                    .ok_or_else(|| format!("change {old} has no rebuild"))?;
                RebuildOp::Seal {
                    old: old.clone(),
                    view: view.clone(),
                    change: source.change(r).map_err(|e| e.to_string())?,
                }
            }
            Step::CreateView { name, from } => RebuildOp::CreateView {
                name: name.clone(),
                from: from.clone(),
            },
            Step::Switch { view } => RebuildOp::Switch { view: view.clone() },
            Step::Close { view } => RebuildOp::Close { view: view.clone() },
        })
    })
}

#[cfg(test)]
mod tests;
