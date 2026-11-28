//! What `/-/health` asks of the server (RFC 012 D-5), and the one question about key records that `inklkunn status`, the health
//! check and the acceptor all ask: **does this wiki's key record exist?** (`<key dir>/<wiki id>.key.json`; looking at a file reads
//! nothing of it, so no secret is needed.)
//!
//! The checks are the web layer's [`Checks`]: the store answers (the wikis can be listed), prikk runs at the floor or above (one
//! `--version`), and the key store holds the records of every wiki **when this server can sign** (a server started without the
//! means to sign has no key store to ask, and says why at its start). They are made on a blocking thread by the web layer's gate,
//! at most once every ten seconds; this module never decides how often.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use inklkunn_store::{WikiId, WikiRecord};
use inklkunn_web::logline::Line;
use inklkunn_web::logline::vocabulary::{event, sentence};
use inklkunn_web::probe::{Checks, Report};

use crate::backup::archive::KEY_SUFFIX;

/// Does the key store hold `wiki`'s record? A directory that is not there holds none.
pub(crate) fn key_record_present(key_dir: &Path, wiki: &WikiId) -> bool {
    key_dir
        .join(format!("{}{KEY_SUFFIX}", wiki.as_str()))
        .is_file()
}

/// How the checks list the wikis: `None` when the store does not answer.
pub(crate) type Wikis = Arc<dyn Fn() -> Option<Vec<WikiRecord>> + Send + Sync>;

/// The checks of a running server.
pub(crate) struct ServerChecks {
    wikis: Wikis,
    prikk: OsString,
    /// The key directory, when this server can sign: the key records are asked of it. `None` asks nothing about keys.
    key_dir: Option<PathBuf>,
    log: Arc<dyn Fn(&str) + Send + Sync>,
    /// The wikis whose missing key records the log has said, so that it says each once until they are back.
    said: Mutex<HashSet<WikiId>>,
}

impl ServerChecks {
    /// The checks over the store (as `wikis` lists it) and the `prikk` binary, asking the key records of `key_dir` when there is one.
    pub(crate) fn new(
        wikis: Wikis,
        prikk: OsString,
        key_dir: Option<PathBuf>,
        log: Arc<dyn Fn(&str) + Send + Sync>,
    ) -> Self {
        ServerChecks {
            wikis,
            prikk,
            key_dir,
            log,
            said: Mutex::new(HashSet::new()),
        }
    }

    /// The wikis whose key records are missing, and a line to the operator's log the first time each is (and again when it was
    /// back and is gone again). The sentence is the operator's (RFC 012 D-6): where to restore them from, and that there is no
    /// other way yet.
    fn missing_keys(&self, key_dir: &Path, wikis: &[WikiRecord]) -> bool {
        let missing: HashSet<WikiId> = wikis
            .iter()
            .filter(|w| !key_record_present(key_dir, &w.id))
            .map(|w| w.id.clone())
            .collect();
        let mut said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        for id in missing.difference(&said) {
            Line::warn(event::KEYS_MISSING)
                .wiki(id)
                .says(sentence::KEYS_MISSING)
                .emit(&*self.log);
        }
        *said = missing;
        said.is_empty()
    }
}

impl Checks for ServerChecks {
    fn run(&self) -> Report {
        let wikis = (self.wikis)();
        let prikk = inklkunn_prikk::probe_version(&self.prikk)
            .is_some_and(|found| found >= inklkunn_prikk::driver::FLOOR);
        let keys = match (&self.key_dir, &wikis) {
            (Some(dir), Some(wikis)) => self.missing_keys(dir, wikis),
            _ => true,
        };
        Report {
            store: wikis.is_some(),
            prikk,
            keys,
        }
    }
}

#[cfg(test)]
mod tests;
