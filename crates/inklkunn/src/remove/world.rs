//! What a `wiki remove` command opens: the store, prikk, the signer, the wiki's record and the write leases.

use std::io::Write;
use std::sync::Arc;

use inklkunn_core::WriteLeases;
use inklkunn_core::recovery::needs_recovery;
use inklkunn_core::removal::{Plan, PlanInputs, Selection, plan_selection, sealed_blocks};
use inklkunn_core::{Signer, SignerConfig, StoreActs, StoreLedger};
use inklkunn_store::{SqliteStore, WikiRecord};

use crate::admin::{Env, environment, existing_store};
use crate::config::Settings;
use crate::keys::find_wiki;

/// The format a prikk makes a new repository in when it makes one only (before 0.62.0, which can be asked for another).
pub(super) fn made_format(version: (u64, u64, u64)) -> Option<u64> {
    match version {
        v if v < (0, 57, 0) => Some(7),
        v if v < (0, 61, 0) => Some(8),
        v if v < (0, 62, 0) => Some(9),
        _ => None,
    }
}

/// The format a new repository is asked for: the live one's, unless the running prikk makes one format only (before 0.62.0), whose
/// `init` takes no such argument.
pub(super) fn format_to_ask(version: Option<(u64, u64, u64)>, live: Option<u64>) -> Option<u64> {
    if version.and_then(made_format).is_some() {
        return None;
    }
    live
}

/// The repository's format as its marker says.
pub(super) fn format_of(repo: &std::path::Path) -> Option<u64> {
    std::fs::read_to_string(repo.join(".prikk/FORMAT"))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Everything a removal reads and writes.
pub(super) struct World {
    pub store: Arc<SqliteStore>,
    pub record: WikiRecord,
    pub env: Env,
    pub signer: Signer,
    pub leases: Arc<WriteLeases>,
}

impl World {
    /// Open the store, prikk and the signer for the wiki `wiki` (a slug or an id).
    pub(super) fn open(
        settings: &Settings,
        wiki: &str,
        err: &mut dyn Write,
    ) -> Result<World, String> {
        let store = Arc::new(existing_store(settings)?);
        let record = find_wiki(&store, wiki)?;
        let env = environment(settings, err)?;
        // **The seed directory is made here** (R-5: a container run of `wiki remove` found it missing): it is a tmpfs, gone with a reboot or
        // a new container, and the other commands that sign make it; a removal is run by the operator, often before `serve` has started.
        crate::keys::make_private_directory(&settings.seed_dir).map_err(|e| {
            format!(
                "the seed directory could not be made private ({})",
                e.kind()
            )
        })?;
        let ledger = Arc::new(StoreLedger::new(store.clone(), store.clone()));
        let leases = WriteLeases::new(env.layout.clone());
        let signer = Signer::open(
            SignerConfig::new(
                settings.prikk.clone(),
                env.sandbox.clone(),
                env.layout.clone(),
                &settings.key_dir,
                &settings.secret_file,
                &settings.seed_dir,
            ),
            ledger,
        )
        .map_err(|e| format!("the signer could not be opened: {e}"))?
        .with_leases(&leases);
        Ok(World {
            store,
            record,
            env,
            signer,
            leases,
        })
    }

    /// The format the new repository is asked for (`init --repository-format`): the live one's, where the running prikk can be asked
    /// for a format (0.62.0 on). Before that `init` takes no such argument, makes the one format it makes, and the plan has already
    /// refused a wiki whose format is another.
    pub(super) fn format_to_ask(&self) -> Option<u64> {
        let version = inklkunn_prikk::parse_version(self.env.storage.version());
        format_to_ask(
            version,
            format_of(&self.env.layout.repo_dir(&self.record.id)),
        )
    }

    /// The plan of removing `selection`; `own` is the rebuild act of the run that reads it again (its own unfinished act does not refuse it).
    pub(super) fn plan(&self, selection: &Selection, own: Option<&str>) -> Result<Plan, String> {
        let repo = self.env.layout.repo_dir(&self.record.id);
        let unfinished_retirement = self
            .signer
            .unfinished_retirement(&self.record.id)
            .map_err(|e| format!("the key record could not be read: {e}"))?
            .is_some();
        let flagged = !needs_recovery(&*self.store, &*self.store, &self.record.id, None)
            .map_err(|e| format!("whether the wiki needs recovery could not be read ({e})"))?
            .is_empty();
        let version = inklkunn_prikk::parse_version(self.env.storage.version());
        let records = StoreActs::new(self.store.clone(), self.store.clone());
        let sealed = sealed_blocks(&records, &self.record.id).map_err(|e| e.to_string())?;
        let inputs = PlanInputs {
            own_act: own,
            wiki: &self.record,
            repo: &repo,
            storage: &self.env.storage,
            gov: &*self.store,
            proposals: &*self.store,
            removals: &*self.store,
            sealed: &sealed,
            flagged,
            unfinished_retirement,
            prikk: self.env.storage.version().to_owned(),
            repository_format: format_of(&repo),
            made_format: version.and_then(made_format),
        };
        plan_selection(&inputs, selection).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Found by the runs on older prikk versions: before 0.62.0 `init` knows no `--repository-format`, so a rebuild there asks for
    /// none (and the plan has refused a wiki whose format is not the one that prikk makes).
    #[test]
    fn a_format_is_asked_for_only_where_prikk_can_be_asked() {
        for (version, live, asked) in [
            ((0, 54, 0), Some(7), None),
            ((0, 55, 0), Some(7), None),
            ((0, 57, 0), Some(8), None),
            ((0, 61, 0), Some(9), None),
            ((0, 62, 0), Some(10), Some(10)),
            ((0, 67, 0), Some(10), Some(10)),
            ((0, 67, 0), None, None),
        ] {
            assert_eq!(format_to_ask(Some(version), live), asked, "{version:?}");
        }
        // A version that cannot be read is asked as the newest are.
        assert_eq!(format_to_ask(None, Some(10)), Some(10));
    }
}
