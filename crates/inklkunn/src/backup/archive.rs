//! The backup's archive: what its manifest says, how an entry's name is judged, and how the manifest is authenticated (RFC 012 D-2,
//! D-3; threat model C-19a, C-19b).
//!
//! **The archive is a tar** whose entries come in a fixed order: the store (`store.sqlite`), the key records (`keys/`), the
//! repositories (`wikis/<shard>/<id>/…`), each by path, directories before what they hold, and **the manifest last**
//! (`manifest.json`). Regular files and directories only, with their modes. An archive with no manifest is a backup that was cut
//! short, and is not an archive.
//!
//! **The manifest** lists every entry (a file with its size and SHA-256; a directory with its mode), the store's schema version,
//! each wiki's prikk format, tip and verification state (a flagged wiki with its findings), inklkunn's and prikk's versions and
//! the backup's time and **its id** (128 random bits, in the tag's reach). It is stored as `{"manifest": {…}, "hmac": "<hex>"}`: **the tag is HMAC-SHA256 over the manifest's canonical
//! bytes** (`serde_json::to_vec` of the typed value, which has one encoding), under the key `inklkunn_core::BackupAuthenticator`
//! derives from the operator's secret. Both sides compute the canonical bytes from the *typed* value, so the tag covers what the
//! manifest means and not how a file happened to be spaced. A manifest whose tag does not verify is refused before anything in it
//! is believed.
//!
//! **An entry's name is judged by one function** ([`entry_path`]) for the writer and for the restore: relative, UTF-8, no `..`, no
//! empty or `.` component, no control character, bounded in length and depth; and then by the layout ([`in_layout`]): only what
//! this program writes has a place in an archive.

use std::fmt::Write as _;

use inklkunn_core::BackupAuthenticator;
use inklkunn_store::WikiId;
use serde::{Deserialize, Serialize};

/// The archive's format name, in the manifest.
pub(crate) const FORMAT: &str = "inklkunn-backup/1";
/// The manifest's name in the archive: the last entry.
pub(crate) const MANIFEST: &str = "manifest.json";
/// The store's name in the archive.
pub(crate) const STORE: &str = "store.sqlite";
/// The key records' directory in the archive.
pub(crate) const KEYS: &str = "keys";
/// The repositories' directory in the archive.
pub(crate) const WIKIS: &str = "wikis";
/// The key store's header, the one file of the key directory that is not a wiki's record.
pub(crate) const KEY_HEADER: &str = "store.json";
/// The suffix of a wiki's key record.
pub(crate) const KEY_SUFFIX: &str = ".key.json";

/// The longest entry name, in bytes (a path of a repository, under `wikis/<shard>/<id>/`).
pub(crate) const MAX_PATH_BYTES: usize = 4096;
/// The longest component of an entry name, in bytes (a file system's own limit).
pub(crate) const MAX_COMPONENT_BYTES: usize = 255;
/// The deepest an entry may lie.
pub(crate) const MAX_DEPTH: usize = 128;
/// The largest manifest read, in bytes: it lists every file, so a wiki of many files has a long one.
pub(crate) const MAX_MANIFEST_BYTES: u64 = 256 << 20;

/// What a manifest entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    /// A regular file.
    File,
    /// A directory.
    Dir,
}

/// One entry the manifest lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Entry {
    /// The entry's name, as the archive has it (no trailing slash).
    pub(crate) path: String,
    /// File or directory.
    pub(crate) kind: Kind,
    /// The permission bits (`0o777` at most), kept.
    pub(crate) mode: u32,
    /// A file's size; `0` for a directory.
    pub(crate) size: u64,
    /// A file's SHA-256, in hex; `None` for a directory.
    pub(crate) sha256: Option<String>,
}

/// Whether a wiki was backed up sound or flagged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum State {
    /// The copy verified, and the wiki's recorded state was sound.
    Verified,
    /// The wiki was already flagged when it was backed up: its copy is the wiki as it was, and a restore leaves it flagged.
    Flagged,
}

/// One wiki the backup holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WikiEntry {
    /// The wiki's id: the name of its repository's directory.
    pub(crate) id: String,
    /// The slug, for the operator's messages.
    pub(crate) slug: String,
    /// The repository's prikk format, as inklkunn last recorded it.
    pub(crate) format: Option<String>,
    /// The default view's newest block, as prikk read it from the copy; `None` when it could not be read (a flagged wiki's may not).
    pub(crate) tip: Option<String>,
    /// Sound or flagged.
    pub(crate) state: State,
    /// Why a flagged wiki is flagged, in fixed words (conditions and stages by name, never prikk's text).
    pub(crate) findings: Vec<String>,
}

/// The manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Manifest {
    /// [`FORMAT`].
    pub(crate) format: String,
    /// When the backup was made (Unix seconds).
    pub(crate) created_at: i64,
    /// This backup's own name: 128 random bits as 32 lower-case hex digits (see [`new_backup_id`]). The tag covers it, so it cannot
    /// be changed on an archive any more than a file can. It says which backup an archive is, and nothing of the server it came from.
    pub(crate) backup_id: String,
    /// The inklkunn that made it.
    pub(crate) inklkunn: String,
    /// The prikk that verified it.
    pub(crate) prikk: String,
    /// The store's schema version, as copied.
    pub(crate) schema_version: i64,
    /// Every entry but the manifest itself, by path.
    pub(crate) entries: Vec<Entry>,
    /// Every wiki, by id.
    pub(crate) wikis: Vec<WikiEntry>,
}

/// The manifest as stored: the manifest and its tag.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Signed {
    manifest: Manifest,
    hmac: String,
}

/// Why a manifest was not accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ManifestFault {
    /// Not a manifest this server's secret authenticates: another secret, a changed byte, or no manifest at all in the file.
    NotAuthentic,
    /// Authentic, and of a format this build does not read.
    Format(String),
}

/// The manifest's canonical bytes: what the tag is over, on both sides.
pub(crate) fn canonical(manifest: &Manifest) -> Result<Vec<u8>, String> {
    serde_json::to_vec(manifest).map_err(|_| "the manifest could not be written".to_owned())
}

/// The bytes of `manifest.json`: the manifest and its tag under `auth`.
pub(crate) fn seal(manifest: Manifest, auth: &BackupAuthenticator) -> Result<Vec<u8>, String> {
    let tag = auth.tag(&canonical(&manifest)?);
    let signed = Signed {
        manifest,
        hmac: hex(&tag),
    };
    serde_json::to_vec(&signed).map_err(|_| "the manifest could not be written".to_owned())
}

/// The manifest in `bytes`, **if its tag verifies under `auth`** and its format is one this build reads. Nothing in an unverified
/// manifest is returned.
pub(crate) fn open_signed(
    bytes: &[u8],
    auth: &BackupAuthenticator,
) -> Result<Manifest, ManifestFault> {
    let signed: Signed = serde_json::from_slice(bytes).map_err(|_| ManifestFault::NotAuthentic)?;
    let tag = unhex(&signed.hmac).ok_or(ManifestFault::NotAuthentic)?;
    let canonical = canonical(&signed.manifest).map_err(|_| ManifestFault::NotAuthentic)?;
    if !auth.verify(&canonical, &tag) {
        return Err(ManifestFault::NotAuthentic);
    }
    if signed.manifest.format != FORMAT {
        return Err(ManifestFault::Format(signed.manifest.format));
    }
    Ok(signed.manifest)
}

/// How many random bytes a backup id has: 128 bits.
const BACKUP_ID_BYTES: usize = 16;

/// A new backup id: 128 random bits from the operating system's source (`/dev/urandom`), as 32 lower-case hex digits. **No fallback:**
/// a source that cannot be read is a backup that is not made, not an id that may repeat. The id is a name for one backup (so that an
/// operator can say which one a restore brought back); it is not secret, and it names no server.
pub(crate) fn new_backup_id() -> Result<String, String> {
    use std::io::Read as _;
    let mut bytes = [0_u8; BACKUP_ID_BYTES];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(|_| "the system's random source could not be read".to_owned())?;
    Ok(hex(&bytes))
}

/// Is `text` a backup id: exactly 32 lower-case hex digits.
pub(crate) fn is_backup_id(text: &str) -> bool {
    text.len() == BACKUP_ID_BYTES * 2
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A moment as `YYYY-MM-DD HH:MM:SS UTC`.
pub(crate) fn utc(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Civil from days (proleptic Gregorian), as in the standard algorithm of days since 1970-01-01.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Lower-case hex.
pub(crate) fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// The bytes of a lower- or upper-case hex string of even length, or `None`.
fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| {
            text.get(i..i + 2)
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
        })
        .collect()
}

/// Why an entry's name was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NameFault {
    /// Not UTF-8, or holds a control character.
    Unreadable,
    /// Absolute, or holds `..`.
    Escapes,
    /// An empty or `.` component, or nothing at all.
    Malformed,
    /// Beyond the bounds.
    TooLong,
}

impl NameFault {
    /// What is wrong, in a few words.
    pub(crate) fn describe(self) -> &'static str {
        match self {
            NameFault::Unreadable => "its name is not plain text",
            NameFault::Escapes => "its path is absolute or goes up with `..`",
            NameFault::Malformed => "its path has an empty or `.` part",
            NameFault::TooLong => "its path is longer than a path may be",
        }
    }
}

/// The name of an archive entry, judged: relative, UTF-8, every component a plain name, bounded. A directory's trailing slash is
/// dropped (a tar writes one). `bytes` is what the archive held, never trusted.
pub(crate) fn entry_path(bytes: &[u8]) -> Result<String, NameFault> {
    let text = std::str::from_utf8(bytes).map_err(|_| NameFault::Unreadable)?;
    if text.chars().any(|c| c.is_control()) {
        return Err(NameFault::Unreadable);
    }
    if text.starts_with('/') {
        return Err(NameFault::Escapes);
    }
    let text = text.strip_suffix('/').unwrap_or(text);
    if text.is_empty() {
        return Err(NameFault::Malformed);
    }
    if text.len() > MAX_PATH_BYTES {
        return Err(NameFault::TooLong);
    }
    let mut depth = 0_usize;
    for component in text.split('/') {
        depth += 1;
        match component {
            ".." => return Err(NameFault::Escapes),
            "" | "." => return Err(NameFault::Malformed),
            c if c.len() > MAX_COMPONENT_BYTES => return Err(NameFault::TooLong),
            _ => {}
        }
    }
    if depth > MAX_DEPTH {
        return Err(NameFault::TooLong);
    }
    Ok(text.to_owned())
}

/// How a name is shown in a message: bounded and escaped, so that a hostile name cannot shape the line it is in.
pub(crate) fn shown(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut out: String = text
        .chars()
        .take(120)
        .flat_map(char::escape_default)
        .collect();
    if text.chars().count() > 120 {
        out.push_str("...");
    }
    format!("`{out}`")
}

/// Does an entry of this name and kind have a place in an archive? The store, the key header, a wiki's key record, the
/// directories `keys`, `wikis`, a shard (two hex digits) and a wiki's directory under its own shard, and anything below a wiki's
/// directory; the manifest. Nothing else is part of what a backup holds.
pub(crate) fn in_layout(path: &str, kind: Kind) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    match (parts.as_slice(), kind) {
        ([name], Kind::File) => *name == STORE || *name == MANIFEST,
        ([name], Kind::Dir) => *name == KEYS || *name == WIKIS,
        ([dir, name], Kind::File) if *dir == KEYS => key_file_name_ok(name),
        ([dir, shard], Kind::Dir) if *dir == WIKIS => {
            shard.len() == 2 && shard.bytes().all(|b| b.is_ascii_hexdigit())
        }
        ([dir, shard, id], Kind::Dir) if *dir == WIKIS => {
            WikiId::parse(id).is_some_and(|id| id.shard() == *shard)
        }
        ([dir, shard, id, _, ..], _) if *dir == WIKIS => {
            WikiId::parse(id).is_some_and(|id| id.shard() == *shard)
        }
        _ => false,
    }
}

/// A file of the key directory: the header, or a wiki's record.
fn key_file_name_ok(name: &str) -> bool {
    name == KEY_HEADER
        || name
            .strip_suffix(KEY_SUFFIX)
            .is_some_and(|id| WikiId::parse(id).is_some())
}

/// The most entries a backup holds (directories and empty files count): a manifest that lists more is refused by the writer and by the
/// restore alike. With the manifest's own bound ([`MAX_MANIFEST_BYTES`], which an entry takes a hundred bytes or more of) this is the
/// number of inodes a restore may be made to create.
pub(crate) const MAX_ENTRIES: usize = 1_000_000;

/// What is wrong with a manifest, said of the entry or wiki it is about (already shown safely) and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unsound {
    /// What it is about: a name, shown with [`shown`].
    pub(crate) of: String,
    /// What is wrong.
    pub(crate) why: &'static str,
}

fn unsound(of: &str, why: &'static str) -> Unsound {
    Unsound {
        of: shown(of.as_bytes()),
        why,
    }
}

/// **Is this manifest one the restore will accept, as far as the manifest alone says?** One function, used by the writer before
/// it writes a byte (a backup that could not be restored is never made) and by the restore after the tag has verified: the names
/// ([`entry_path`], [`in_layout`], the depth and length bounds), each entry's shape, no duplicate, every entry's directory in the
/// manifest, every wiki a directory of its own and every repository a wiki, the key records with the key store's header, the
/// count ([`MAX_ENTRIES`]) and the size of the manifest as written ([`MAX_MANIFEST_BYTES`]). (Key records without the key store's header are
/// not judged here: a backup of that state is made, and warned of, since the repositories are what it keeps; the restore refuses it.)
pub(crate) fn validate_manifest(manifest: &Manifest) -> Result<(), Unsound> {
    validate_manifest_within(manifest, MAX_ENTRIES)
}

/// [`validate_manifest`] with a lower count than [`MAX_ENTRIES`] (a test's).
pub(crate) fn validate_manifest_within(
    manifest: &Manifest,
    max_entries: usize,
) -> Result<(), Unsound> {
    if manifest.entries.len() > max_entries {
        return Err(unsound(
            "the manifest",
            "lists more entries than a backup may hold",
        ));
    }
    match canonical(manifest) {
        Ok(bytes) if (bytes.len() as u64) < MAX_MANIFEST_BYTES => {}
        _ => return Err(unsound("the manifest", "is larger than a manifest may be")),
    }
    if !is_backup_id(&manifest.backup_id) {
        return Err(unsound(
            "the manifest",
            "has no backup id of 32 hexadecimal digits",
        ));
    }
    let mut listed: std::collections::BTreeMap<&str, Kind> = std::collections::BTreeMap::new();
    for entry in &manifest.entries {
        match entry_path(entry.path.as_bytes()) {
            Ok(clean) if clean == entry.path => {}
            _ => {
                return Err(unsound(
                    &entry.path,
                    "is named by the manifest but is not a name a backup keeps",
                ));
            }
        }
        if !in_layout(&entry.path, entry.kind) {
            return Err(unsound(
                &entry.path,
                "is named by the manifest but is not part of what a backup holds",
            ));
        }
        if entry.path == MANIFEST {
            return Err(unsound(
                &entry.path,
                "is the manifest, which does not list itself",
            ));
        }
        if listed.insert(entry.path.as_str(), entry.kind).is_some() {
            return Err(unsound(&entry.path, "is named twice by the manifest"));
        }
        if entry.mode > 0o777 {
            return Err(unsound(
                &entry.path,
                "has more than permission bits for a mode",
            ));
        }
        let shape_ok = match entry.kind {
            Kind::Dir => entry.size == 0 && entry.sha256.is_none(),
            Kind::File => entry.sha256.as_deref().is_some_and(|h| {
                h.len() == 64
                    && h.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            }),
        };
        if !shape_ok {
            return Err(unsound(
                &entry.path,
                "is not described as an entry of its kind is",
            ));
        }
    }
    for entry in &manifest.entries {
        if let Some((parent, _)) = entry.path.rsplit_once('/')
            && listed.get(parent) != Some(&Kind::Dir)
        {
            return Err(unsound(&entry.path, "has no directory in the manifest"));
        }
    }
    let mut ids = std::collections::BTreeSet::new();
    for wiki in &manifest.wikis {
        let Some(id) = WikiId::parse(&wiki.id) else {
            return Err(unsound(&wiki.id, "is not a wiki id"));
        };
        if !ids.insert(id.clone()) {
            return Err(unsound(&wiki.id, "is named twice among the wikis"));
        }
        let dir = format!("{WIKIS}/{}/{id}", id.shard());
        if listed.get(dir.as_str()) != Some(&Kind::Dir) {
            return Err(unsound(
                &wiki.id,
                "is a wiki the manifest names and the archive has no repository for",
            ));
        }
    }
    for (path, kind) in &listed {
        let parts: Vec<&str> = path.split('/').collect();
        if let [dir, _shard, id] = parts.as_slice()
            && *dir == WIKIS
            && *kind == Kind::Dir
            && WikiId::parse(id).is_some_and(|id| !ids.contains(&id))
        {
            return Err(unsound(
                path,
                "is a repository the manifest names no wiki for",
            ));
        }
    }
    if !listed.contains_key(STORE) {
        return Err(unsound(STORE, "is missing: the backup holds no store"));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
