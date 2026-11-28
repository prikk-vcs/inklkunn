#![allow(clippy::expect_used, clippy::unwrap_used)]
//! What the tests of the backup and the restore stand on: a real deployment (made by the command line, with the real signer, over a
//! real prikk and a real key store), and its secret. Nothing here is product code.

use std::collections::HashMap;
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use inklkunn_store::{RootLayout, SqliteStore, WikiId, WikiRecord, WikiStore};

use crate::cli;
use crate::config::Settings;

/// What the operator's secret file holds in these tests.
pub(crate) const SECRET: &str = "o13-operator-secret-3f9c2a71d84b5e60-do-not-print";

pub(crate) struct Dir(pub(crate) PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn dir(base: &Path, tag: &str) -> Dir {
    let p = base.join(format!("inklkunn-o13-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).unwrap();
    Dir(p)
}

pub(crate) fn now() -> i64 {
    inklkunn_store::record::now_secs()
}

/// A deployment: its directories, its settings and the wikis the command line made in it.
pub(crate) struct World {
    pub(crate) tmp: Dir,
    pub(crate) _shm: Dir,
    pub(crate) settings: Settings,
    pub(crate) wikis: Vec<WikiRecord>,
}

impl World {
    /// A deployment with one wiki per slug, made by `wiki create`. `None` (and the line CI fails on) without prikk.
    pub(crate) fn new(tag: &str, slugs: &[&str]) -> Option<World> {
        let real = crate::keys::tests::prikk_probes::prikk_first()?;
        let tmp = dir(&std::env::temp_dir(), tag);
        let shm = dir(Path::new("/dev/shm"), tag);
        let data_dir = tmp.0.join("data");
        let secret_file = tmp.0.join("operator.secret");
        std::fs::write(&secret_file, SECRET).unwrap();
        std::fs::set_permissions(&secret_file, std::fs::Permissions::from_mode(0o600)).unwrap();
        let settings = Settings {
            key_dir: data_dir.join("keys"),
            data_dir,
            secret_file,
            seed_dir: shm.0.clone(),
            prikk: real.into_os_string(),
            dev_unconfined: true,
        };
        let mut world = World {
            tmp,
            _shm: shm,
            settings,
            wikis: Vec::new(),
        };
        for slug in slugs {
            let (status, _, err) = world.cli(&[
                "wiki",
                "create",
                slug,
                "--name",
                slug,
                "--visibility",
                "public",
            ]);
            assert_eq!(status, 0, "{err}");
        }
        world.wikis = world.store().list().unwrap();
        world.wikis.sort_by(|a, b| a.id.as_str().cmp(b.id.as_str()));
        assert_eq!(world.wikis.len(), slugs.len());
        Some(world)
    }

    pub(crate) fn env_of(settings: &Settings) -> HashMap<&'static str, OsString> {
        HashMap::from([
            (
                "INKLKUNN_DATA_DIR",
                settings.data_dir.clone().into_os_string(),
            ),
            (
                "INKLKUNN_SECRET_FILE",
                settings.secret_file.clone().into_os_string(),
            ),
            (
                "INKLKUNN_KEY_DIR",
                settings.key_dir.clone().into_os_string(),
            ),
            (
                "INKLKUNN_SEED_DIR",
                settings.seed_dir.clone().into_os_string(),
            ),
            ("INKLKUNN_PRIKK", settings.prikk.clone()),
        ])
    }

    /// `inklkunn --dev-unconfined <args>` in this process, over `settings`; (status, stdout, stderr).
    pub(crate) fn cli_over(settings: &Settings, args: &[&str]) -> (i32, String, String) {
        let env = World::env_of(settings);
        let mut argv = vec!["--dev-unconfined".to_owned()];
        argv.extend(args.iter().map(|a| (*a).to_owned()));
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = cli::run(&argv, &|k| env.get(k).cloned(), now(), &mut out, &mut err);
        (
            status,
            String::from_utf8_lossy(&out).into_owned(),
            String::from_utf8_lossy(&err).into_owned(),
        )
    }

    pub(crate) fn cli(&self, args: &[&str]) -> (i32, String, String) {
        World::cli_over(&self.settings, args)
    }

    pub(crate) fn store(&self) -> SqliteStore {
        SqliteStore::open(&self.settings.store_path()).unwrap()
    }

    pub(crate) fn layout(&self) -> RootLayout {
        RootLayout::new(self.settings.wikis_root())
    }

    pub(crate) fn repo(&self, wiki: &WikiRecord) -> PathBuf {
        self.layout().repo_dir(&wiki.id)
    }

    /// Settings for a fresh deployment under this one's scratch directory: empty directories, the same secret file.
    pub(crate) fn fresh(&self, tag: &str) -> Settings {
        let base = self.tmp.0.join(format!("fresh-{tag}"));
        Settings {
            data_dir: base.join("data"),
            key_dir: base.join("data/keys"),
            ..self.settings.clone()
        }
    }

    /// A backup to a file of this deployment, run in this process; the file's path.
    pub(crate) fn backup_file(&self, name: &str) -> PathBuf {
        let to = self.tmp.0.join(name);
        let (status, _, err) = self.cli(&["backup", "--to", to.to_str().unwrap()]);
        assert_eq!(status, 0, "{err}");
        to
    }
}

/// The wikis' ids, in the byte order the backup takes their leases in.
pub(crate) fn ids(world: &World) -> Vec<WikiId> {
    world.wikis.iter().map(|w| w.id.clone()).collect()
}

/// Every file under `root`, by relative path, with its bytes (directories are listed with `None`).
pub(crate) fn tree(root: &Path) -> std::collections::BTreeMap<String, Option<Vec<u8>>> {
    fn walk(
        dir: &Path,
        root: &Path,
        out: &mut std::collections::BTreeMap<String, Option<Vec<u8>>>,
    ) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            let meta = std::fs::symlink_metadata(&path).unwrap();
            if meta.is_dir() {
                out.insert(rel, None);
                walk(&path, root, out);
            } else {
                out.insert(rel, Some(std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    if root.exists() {
        walk(root, root, &mut out);
    }
    out
}

/// The entries of the archive at `path`: name, kind, mode and bytes, in the order the archive has them.
pub(crate) fn read_tar(path: &Path) -> Vec<(String, tar::EntryType, u32, Vec<u8>)> {
    use std::io::Read;
    let file = std::fs::File::open(path).unwrap();
    let mut archive = tar::Archive::new(file);
    let mut out = Vec::new();
    for entry in archive.entries().unwrap() {
        let mut entry = entry.unwrap();
        let name = entry
            .path()
            .unwrap()
            .to_string_lossy()
            .trim_end_matches('/')
            .to_owned();
        let kind = entry.header().entry_type();
        let mode = entry.header().mode().unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        out.push((name, kind, mode, bytes));
    }
    out
}

/// A tar of `entries` (name, type, mode, bytes), for a test that makes an archive of its own. A name of up to a header's hundred bytes is
/// written as it is given (so that a name the safe API refuses, `..` or an absolute path, can be made); a longer one by the crate's own
/// long-name entry.
pub(crate) fn write_tar(path: &Path, entries: &[(String, tar::EntryType, u32, Vec<u8>)]) {
    let mut builder = tar::Builder::new(std::fs::File::create(path).unwrap());
    for (name, kind, mode, bytes) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(*kind);
        header.set_mode(*mode);
        header.set_size(bytes.len() as u64);
        header.set_mtime(1_700_000_000);
        if name.len() <= 100 {
            {
                let old = header.as_old_mut();
                old.name = [0; 100];
                for (slot, byte) in old.name.iter_mut().zip(name.as_bytes()) {
                    *slot = *byte;
                }
            }
            header.set_cksum();
            builder.append(&header, bytes.as_slice()).unwrap();
        } else {
            builder
                .append_data(&mut header, name, bytes.as_slice())
                .unwrap();
        }
    }
    builder.finish().unwrap();
}

/// The repositories under a wikis' root (the shard directories and everything under each wiki's own directory), without the lock files,
/// scratch directories and marks that lie beside them: what a backup holds of it.
pub(crate) fn repositories(root: &Path) -> std::collections::BTreeMap<String, Option<Vec<u8>>> {
    tree(root)
        .into_iter()
        .filter(|(rel, _)| {
            let mut parts = rel.split('/');
            let (Some(first), second) = (parts.next(), parts.next()) else {
                return false;
            };
            match second {
                None => first.len() == 2 && first.bytes().all(|b| b.is_ascii_hexdigit()),
                Some(id) => WikiId::parse(id).is_some(),
            }
        })
        .collect()
}

/// The key directory's header and records, without the lock the key store makes beside them.
pub(crate) fn key_records(root: &Path) -> std::collections::BTreeMap<String, Option<Vec<u8>>> {
    tree(root)
        .into_iter()
        .filter(|(rel, _)| rel != ".create.lock")
        .collect()
}
