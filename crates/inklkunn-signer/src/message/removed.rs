//! What a permanent removal takes out of a message (RFC 013 D-5; handoff 013 RM-T2): **the parts go by structure and no
//! word takes their place**, so that no rebuilt message says anything the old one did not, except that something was
//! taken out and where it came from.
//!
//! [`Message::rebuilt`] is the only way to make such a message, and the parser holds each form to its entry in `Removed:`.

use std::fmt;

use inklkunn_store::AccountId;

use super::{Actor, BlockId, Message, MessageError, Summary};

/// The `Removed:` trailer: what was taken out of a change, **the union over every removal** that rebuilt it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct RemovedParts {
    /// Text of a page or a file.
    pub content: bool,
    /// The summary.
    pub summary: bool,
    /// The person who made the change.
    pub author: bool,
    /// A name alone: a deleted account's, or an imported author's.
    pub name: bool,
}

/// The words of the trailer, in the order it writes them.
const WORDS: [&str; 4] = ["content", "summary", "author", "name"];

impl RemovedParts {
    fn flags(self) -> [bool; 4] {
        [self.content, self.summary, self.author, self.name]
    }

    /// Was nothing taken out?
    pub fn is_empty(self) -> bool {
        self.flags() == [false; 4]
    }

    /// Read the trailer's value: some of the words, each once, in their order, joined by `, `.
    pub(super) fn parse(value: &str) -> Result<Self, MessageError> {
        let bad = || MessageError::Invalid {
            field: "Removed",
            rule: "content, summary, author and name, each at most once, in this order",
        };
        let mut set = [false; 4];
        let mut next = 0;
        for word in value.split(", ") {
            let at = WORDS.iter().position(|w| *w == word).ok_or_else(bad)?;
            if at < next {
                return Err(bad());
            }
            next = at + 1;
            if let Some(flag) = set.get_mut(at) {
                *flag = true;
            }
        }
        let [content, summary, author, name] = set;
        Ok(RemovedParts {
            content,
            summary,
            author,
            name,
        })
    }
}

impl fmt::Display for RemovedParts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words: Vec<&str> = WORDS
            .iter()
            .zip(self.flags())
            .filter_map(|(w, set)| set.then_some(*w))
            .collect();
        f.write_str(&words.join(", "))
    }
}

/// What one removal takes out of one change.
#[derive(Debug, Clone, Copy, Default)]
pub struct Removal<'a> {
    /// Text of a page or a file is taken out of this change (the files are the rebuild's; the message says so).
    pub content: bool,
    /// The summary is taken out: the first line, a source's summary with it, and a rollback's quote of it.
    pub summary: bool,
    /// The person who made the change is taken out, and the acceptance where it is the same account.
    pub author: bool,
    /// This account is deleted: wherever the message names it, its name goes and its id stays.
    pub deleted: Option<&'a AccountId>,
    /// An imported author carrying exactly this name loses the name and keeps the kind.
    pub imported_name: Option<&'a str>,
}

/// Is `actor` the account `id`?
fn is_account(actor: &Actor, id: &AccountId) -> bool {
    matches!(actor, Actor::Account { id: other, .. } | Actor::Deleted(other) if other == id)
}

impl Message {
    /// This message as a rebuild seals it again: what `removal` takes out is gone, `Removed:` names it with what earlier
    /// removals took, `Rebuilt-From:` names `from`, and `Base:` is `base` (the new id of the block it named; `None` for a
    /// message that has none). A change nothing is taken out of gets the two ids and nothing else.
    pub fn rebuilt(
        &self,
        removal: &Removal<'_>,
        from: BlockId,
        base: Option<BlockId>,
    ) -> Result<Message, MessageError> {
        if self.base.is_some() != base.is_some() {
            return Err(MessageError::Missing("Base"));
        }
        let mut out = self.clone();
        let mut removed = self.removed;
        out.base = base;
        out.rebuilt_from = Some(from);
        removed.content |= removal.content;
        if removal.summary {
            out.summary = Summary::taken_out();
            if let Some(source) = &mut out.source {
                source.take_out_summary();
            }
            removed.summary = true;
        }
        if removal.author {
            if let Some(source) = &mut out.source {
                removed.author |= source.take_out_author();
            }
            if !out.proposed_by.is_service() {
                // Accounts are compared by id, never by name.
                let same = match &self.proposed_by {
                    Actor::Account { id, .. } | Actor::Deleted(id) => {
                        is_account(&self.accepted_by, id)
                    }
                    _ => false,
                };
                if same {
                    out.accepted_by = Actor::Removed;
                }
                out.proposed_by = Actor::Removed;
                removed.author = true;
            }
        }
        if let Some(id) = removal.deleted {
            for actor in [&mut out.proposed_by, &mut out.accepted_by] {
                if matches!(actor, Actor::Account { id: other, .. } if other == id) {
                    *actor = Actor::Deleted(id.clone());
                    removed.name = true;
                }
            }
        }
        if let Some(name) = removal.imported_name
            && let Some(source) = &mut out.source
        {
            removed.name |= source.take_out_name(name);
        }
        out.removed = removed;
        Self::checked(out)
    }
}

/// Each form of a part that was taken out stands only with its entry in `Removed:`, and `Removed:` only in a rebuilt
/// message. An entry may stand without its form: it is the union over every removal.
pub(super) fn check(m: &Message) -> Result<(), MessageError> {
    let lacking = |needed: bool| {
        if needed {
            Err(MessageError::Missing("Removed"))
        } else {
            Ok(())
        }
    };
    if !m.removed.is_empty() && m.rebuilt_from.is_none() {
        return Err(MessageError::Missing("Rebuilt-From"));
    }
    let actors = [&m.proposed_by, &m.accepted_by];
    lacking(m.summary.as_str().is_empty() && !m.removed.summary)?;
    lacking(actors.iter().any(|a| matches!(a, Actor::Removed)) && !m.removed.author)?;
    lacking(actors.iter().any(|a| matches!(a, Actor::Deleted(_))) && !m.removed.name)?;
    lacking(
        m.source
            .as_ref()
            .is_some_and(super::SourceRevision::author_is_nameless)
            && !m.removed.name,
    )?;
    // The acceptance is taken out only with the person it repeats.
    if matches!(m.accepted_by, Actor::Removed) && !matches!(m.proposed_by, Actor::Removed) {
        return Err(MessageError::Invalid {
            field: "Accepted-By",
            rule: "removed only where the proposer is removed too",
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
