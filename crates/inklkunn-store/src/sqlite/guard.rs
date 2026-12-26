//! **The guard of a wiki under a permanent removal** (RFC 013 D-11; handoff 013 RM-H12).
//!
//! From the first write of a removal ([`SqliteStore::record_rebuild`](super::SqliteStore::record_rebuild)) until its act ends, **no
//! write to a row of that wiki is accepted, except the removal's own**: not a draft, a revision, a comment, a hide, an appeal, a
//! decision, a grant, a derived row, an index. A user's comment must never be able to abandon an operator's long run, and a row
//! written after the plan was made is a row the plan did not measure.
//!
//! **The guard is in the database**, as triggers, so that no writer can forget it and no write is checked and then made after the
//! act began: each trigger is part of the statement it guards, inside the writer's own transaction. It refuses with
//! [`MESSAGE`], which [`super::backend`] turns into [`StoreError::UnderRemoval`](crate::StoreError::UnderRemoval).
//!
//! **The removal's own writes pass** through [`BYPASS_TABLE`]: its one rewrite inserts the wiki's row into it and deletes the row
//! again inside the same transaction, so no other connection ever sees it.
//!
//! **Every table is classified** ([`GUARDED`], [`EXEMPT`]); a test fails for a table that is in neither, so a table added later
//! cannot be left unguarded without someone saying why.

use std::fmt::Write as _;

/// What a guarded write is refused with: the one string [`super::backend`] looks for.
pub(crate) const MESSAGE: &str = "inklkunn: the wiki is under a permanent removal";

/// The table the removal's own rewrite lists its wiki in, inside its one transaction.
pub(crate) const BYPASS_TABLE: &str = "removal_bypass";

/// The guard's version, recorded in the store's own metadata (`schema_meta`, [`VERSION_KEY`]). **A store whose guard is not this
/// version gets the guard made again** (RM-I14): the triggers are dropped and written as this build writes them, so a change to
/// them reaches a store that was made before it, which one sentinel trigger could not say.
pub(crate) const GUARD_VERSION: i64 = 2;

/// The key of the guard's version in `schema_meta`.
pub(crate) const VERSION_KEY: &str = "removal_guard_version";

/// The prefix of every guard trigger's name.
pub(crate) const TRIGGER_PREFIX: &str = "removal_guard_";

/// What a guarded table holds, and so from when it is guarded.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Class {
    /// **What people wrote** (drafts, revisions, comments, hides, appeals, decisions, grants, flags): refused **from the removal's
    /// first write**, whatever the phase, until its act ends.
    Content,
    /// **What reads and indexers write about the repository** (the pages, the indexes, the writes index): the build runs while the
    /// wiki is still read, and a row written then is dropped by the rewrite, so it is refused **from phase 2** (the marker), when
    /// reads pause, until the act ends.
    Derived,
}

/// Every guarded table, with how the wiki of one of its rows is found. `{r}` stands for `NEW` or `OLD`.
pub(crate) const GUARDED: &[(&str, &str, Class)] = &[
    // Tables that name their wiki.
    ("acceptances", "{r}.wiki_id", Class::Content),
    ("appeals", "{r}.wiki_id", Class::Content),
    ("block_seen", "{r}.wiki_id", Class::Derived),
    ("claim_comments", "{r}.wiki_id", Class::Content),
    ("derived_pages", "{r}.wiki_id", Class::Derived),
    ("governance_derived", "{r}.wiki_id", Class::Derived),
    ("grant_decisions", "{r}.wiki_id", Class::Content),
    ("inbox_events", "{r}.wiki_id", Class::Content),
    ("intents", "{r}.wiki_id", Class::Content),
    ("invitations", "{r}.wiki_id", Class::Content),
    ("knowledge_anchors", "{r}.wiki_id", Class::Derived),
    ("knowledge_claims", "{r}.wiki_id", Class::Derived),
    ("knowledge_invalid", "{r}.wiki_id", Class::Derived),
    ("knowledge_links", "{r}.wiki_id", Class::Derived),
    ("knowledge_relations", "{r}.wiki_id", Class::Derived),
    ("knowledge_sources", "{r}.wiki_id", Class::Derived),
    ("knowledge_tips", "{r}.wiki_id", Class::Derived),
    ("path_writes", "{r}.wiki_id", Class::Derived),
    ("proposals", "{r}.wiki_id", Class::Content),
    ("protections", "{r}.wiki_id", Class::Content),
    ("recovery_acts", "{r}.wiki_id", Class::Content),
    ("restrictions", "{r}.wiki_id", Class::Content),
    ("role_grants", "{r}.wiki_id", Class::Content),
    ("search_docs", "{r}.wiki_id", Class::Derived),
    ("search_tips", "{r}.wiki_id", Class::Derived),
    ("system_acts", "{r}.wiki_id", Class::Content),
    ("title_index_entries", "{r}.wiki_id", Class::Derived),
    ("title_index_tips", "{r}.wiki_id", Class::Derived),
    ("tombstones", "{r}.wiki_id", Class::Content),
    ("view_acts", "{r}.wiki_id", Class::Content),
    ("watches", "{r}.wiki_id", Class::Content),
    ("wiki_flags", "{r}.wiki_id", Class::Content),
    ("write_absent", "{r}.wiki_id", Class::Derived),
    ("write_blocks", "{r}.wiki_id", Class::Derived),
    ("write_generation", "{r}.wiki_id", Class::Derived),
    ("write_state", "{r}.wiki_id", Class::Derived),
    // Tables that name only the row they belong to.
    (
        "acceptance_results",
        "(SELECT wiki_id FROM acceptances WHERE id = {r}.acceptance_id)",
        Class::Content,
    ),
    (
        "change_claims",
        "(SELECT wiki_id FROM acceptances WHERE id = {r}.acceptance_id)",
        Class::Content,
    ),
    (
        "claim_reconfirmations",
        "(SELECT wiki_id FROM acceptances WHERE id = {r}.by_id)",
        Class::Content,
    ),
    (
        "decision_claims",
        "(SELECT p.wiki_id FROM proposal_decisions d JOIN proposals p ON p.id = d.proposal_id WHERE d.id = {r}.decision_id)",
        Class::Content,
    ),
    (
        "intent_completions",
        "(SELECT wiki_id FROM intents WHERE id = {r}.intent_id)",
        Class::Content,
    ),
    (
        "invitation_uses",
        "(SELECT wiki_id FROM invitations WHERE id = {r}.invitation_id)",
        Class::Content,
    ),
    (
        "proposal_comments",
        "(SELECT wiki_id FROM proposals WHERE id = {r}.proposal_id)",
        Class::Content,
    ),
    (
        "proposal_decisions",
        "(SELECT wiki_id FROM proposals WHERE id = {r}.proposal_id)",
        Class::Content,
    ),
    (
        "proposal_drafts",
        "(SELECT wiki_id FROM proposals WHERE id = {r}.proposal_id)",
        Class::Content,
    ),
    (
        "proposal_overlaps",
        "(SELECT wiki_id FROM proposals WHERE id = {r}.proposal_id)",
        Class::Content,
    ),
    (
        "proposal_reconfirms",
        "(SELECT wiki_id FROM proposals WHERE id = {r}.proposal_id)",
        Class::Content,
    ),
    (
        "proposal_revisions",
        "(SELECT wiki_id FROM proposals WHERE id = {r}.proposal_id)",
        Class::Content,
    ),
    (
        "proposal_rollbacks",
        "(SELECT wiki_id FROM proposals WHERE id = {r}.proposal_id)",
        Class::Content,
    ),
    (
        "proposal_transitions",
        "(SELECT wiki_id FROM proposals WHERE id = {r}.proposal_id)",
        Class::Content,
    ),
    (
        "recovery_act_ends",
        "(SELECT wiki_id FROM recovery_acts WHERE id = {r}.act_id)",
        Class::Content,
    ),
    (
        "system_act_ends",
        "(SELECT wiki_id FROM system_acts WHERE id = {r}.act_id)",
        Class::Content,
    ),
    (
        "view_act_ends",
        "(SELECT wiki_id FROM view_acts WHERE id = {r}.act_id)",
        Class::Content,
    ),
];

/// The tables that are not guarded, each with why. The removal's own tables, what is not of one wiki, and the wiki's own record.
#[cfg(test)]
pub(crate) const EXEMPT: &[(&str, &str)] = &[
    ("account_deletion_wikis", "an account deletion's own record"),
    (
        "lease_holders",
        "the write lease's bookkeeping, which names no content; a lease is refused while a removal holds it",
    ),
    ("account_deletions", "an account deletion's own record"),
    ("account_identities", "an account's, not a wiki's"),
    ("accounts", "an account's, not a wiki's"),
    ("api_tokens", "an account's, not a wiki's"),
    (
        "audit_log",
        "the operator's trail, which must keep writing during a removal; ids and fixed words only",
    ),
    ("block_moves", "the removal's own map"),
    (
        "removed_hides",
        "the removal's own record of the hides it removed",
    ),
    ("compactions", "the removal's own record"),
    ("state_moves", "the removal's own map"),
    ("rebuild_acts", "the removal's own record"),
    ("rebuild_blocks", "the removal's own record"),
    ("rebuild_cleanup", "the removal's own record"),
    ("rebuild_ends", "the removal's own record"),
    ("rebuild_phases", "the removal's own record"),
    ("rebuild_states", "the removal's own record"),
    ("redactions", "the removal's own record"),
    ("removal_bypass", "the removal's own list, never committed"),
    ("schema_meta", "the store's own"),
    ("sessions", "an account's, not a wiki's"),
    (
        "wikis",
        "the wiki's own record, which carries no user content; the removal's key step and the verification touch it",
    ),
    // The full-text index's own tables: written only with `search_docs`, which is guarded.
    (
        "search_fts",
        "written only with search_docs rows, which are guarded",
    ),
    ("search_fts_config", "the full-text index's own"),
    ("search_fts_content", "the full-text index's own"),
    ("search_fts_data", "the full-text index's own"),
    ("search_fts_docsize", "the full-text index's own"),
    ("search_fts_idx", "the full-text index's own"),
];

/// The SQL of the table the removal's own writes list themselves in, and of the guard's version. Made with version 20.
pub(crate) fn sql() -> String {
    format!(
        "CREATE TABLE {BYPASS_TABLE} (wiki_id TEXT PRIMARY KEY);\n\
         INSERT INTO schema_meta (key, value) VALUES ('{VERSION_KEY}', '{GUARD_VERSION}');\n{}",
        triggers_sql()
    )
}

/// The SQL of every guard trigger (three for each table: insert, update, delete). **The removal's own bypass names its wiki**
/// (RM-I14): a row of [`BYPASS_TABLE`] lets the writes of that wiki's rows pass and no other's.
pub(crate) fn triggers_sql() -> String {
    let mut out = String::new();
    for (table, expr, class) in GUARDED {
        let phase = match class {
            Class::Content => "",
            Class::Derived => {
                " AND EXISTS (SELECT 1 FROM rebuild_phases p WHERE p.act_id = a.id AND p.phase = 2)"
            }
        };
        for (event, row) in [("INSERT", "NEW"), ("UPDATE", "NEW"), ("DELETE", "OLD")] {
            let wiki = expr.replace("{r}", row);
            let _ = write!(
                out,
                "CREATE TRIGGER {TRIGGER_PREFIX}{event_lower}_{table} BEFORE {event} ON {table}\n\
                 WHEN EXISTS (SELECT 1 FROM rebuild_acts a WHERE a.wiki_id = {wiki} \
                 AND NOT EXISTS (SELECT 1 FROM rebuild_ends e WHERE e.act_id = a.id){phase} \
                 AND NOT EXISTS (SELECT 1 FROM {BYPASS_TABLE} b WHERE b.wiki_id = a.wiki_id))\n\
                 BEGIN SELECT RAISE(ABORT, '{MESSAGE}'); END;\n",
                event_lower = event.to_ascii_lowercase(),
            );
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use std::collections::BTreeSet;

    use rusqlite::Connection;

    use super::{BYPASS_TABLE, Class, EXEMPT, GUARD_VERSION, GUARDED, VERSION_KEY};
    use crate::sqlite::{MIGRATIONS, v20_sql};

    fn fresh() -> Connection {
        let conn = Connection::open_in_memory().expect("a database");
        for (_, sql) in MIGRATIONS {
            conn.execute_batch(sql).expect("a migration");
        }
        conn.execute_batch(&v20_sql()).expect("version 20");
        conn
    }

    /// **A table added later cannot be left unguarded without someone saying why** (RM-H12): every table of the store is guarded or
    /// exempt, none is both, and nothing here names a table that is not there.
    #[test]
    fn every_table_of_the_store_is_guarded_or_exempt_with_a_reason() {
        let conn = fresh();
        let mut statement = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\'")
            .expect("a statement");
        let tables: BTreeSet<String> = statement
            .query_map([], |r| r.get(0))
            .expect("rows")
            .collect::<rusqlite::Result<_>>()
            .expect("names");
        let guarded: BTreeSet<&str> = GUARDED.iter().map(|(t, _, _)| *t).collect();
        let exempt: BTreeSet<&str> = EXEMPT.iter().map(|(t, _)| *t).collect();
        assert_eq!(guarded.len(), GUARDED.len(), "a table is guarded twice");
        assert!(
            guarded.is_disjoint(&exempt),
            "{:?}",
            guarded.intersection(&exempt)
        );
        let unclassified: Vec<&String> = tables
            .iter()
            .filter(|t| !guarded.contains(t.as_str()) && !exempt.contains(t.as_str()))
            .collect();
        assert!(
            unclassified.is_empty(),
            "tables that are neither guarded nor exempt (say which, in sqlite/guard.rs): {unclassified:?}"
        );
        let missing: Vec<&&str> = guarded
            .iter()
            .chain(exempt.iter())
            .filter(|t| !tables.contains(**t))
            .collect();
        assert!(
            missing.is_empty(),
            "named here, not in the store: {missing:?}"
        );
        assert!(EXEMPT.iter().all(|(_, why)| !why.is_empty()));
        assert!(tables.contains(BYPASS_TABLE));
    }

    /// Each guarded table has the three triggers, under the names the code expects, and the sentinel is one of them.
    #[test]
    fn each_guarded_table_has_an_insert_an_update_and_a_delete_trigger() {
        let conn = fresh();
        let mut statement = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'trigger' AND name LIKE 'removal\\_guard\\_%' ESCAPE '\\'")
            .expect("a statement");
        let names: BTreeSet<String> = statement
            .query_map([], |r| r.get(0))
            .expect("rows")
            .collect::<rusqlite::Result<_>>()
            .expect("names");
        assert_eq!(names.len(), GUARDED.len() * 3);
        for (table, _, _) in GUARDED {
            for event in ["insert", "update", "delete"] {
                assert!(
                    names.contains(&format!("removal_guard_{event}_{table}")),
                    "{event} {table}"
                );
            }
        }
        let version: String = conn
            .query_row(
                "SELECT value FROM schema_meta WHERE key = ?1",
                [VERSION_KEY],
                |r| r.get(0),
            )
            .expect("the guard's version");
        assert_eq!(version, GUARD_VERSION.to_string());
    }

    /// A table is guarded **from the first write** when people write it, from the pause of reads when only reads and indexers do.
    #[test]
    fn what_people_write_is_guarded_from_the_first_write_and_what_reads_cache_from_the_pause() {
        for (table, _, class) in GUARDED {
            let derived = matches!(
                *table,
                "block_seen"
                    | "derived_pages"
                    | "governance_derived"
                    | "path_writes"
                    | "search_docs"
                    | "search_tips"
                    | "title_index_entries"
                    | "title_index_tips"
                    | "write_absent"
                    | "write_blocks"
                    | "write_generation"
                    | "write_state"
            ) || table.starts_with("knowledge_");
            assert_eq!(*class == Class::Derived, derived, "{table}");
        }
    }
}
