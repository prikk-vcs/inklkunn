//! What a `wiki remove` command opens: the store, prikk, the signer, the wiki's record and the write leases.

use std::io::Write;
use std::sync::Arc;

use inklkunn_core::recovery::needs_recovery;
use inklkunn_core::removal::{Plan, PlanInputs, plan, sealed_blocks};
use inklkunn_core::{Signer, SignerConfig, StoreActs, StoreLedger};
use inklkunn_core::WriteLeases;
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

    /// The plan of removing `acts`; `own` is the rebuild act of the run that reads it again (its own unfinished act does not refuse it).
    pub(super) fn plan(&self, acts: &[String], own: Option<&str>) -> Result<Plan, String> {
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
        plan(&inputs, acts).map_err(|e| e.to_string())
    }
}
