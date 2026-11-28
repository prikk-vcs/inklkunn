//! Reading a backup into a staging directory, as the untrusted input it is (RFC 012 D-3; threat model C-19b).
//!
//! **Nothing of the tar crate's `unpack` is used.** The crate gives this module each entry's header and bytes, one at a time, and
//! everything else is this module's own code: the name judged ([`archive::entry_path`] and the layout), the kind (a regular file or a
//! directory; anything else is refused naming it), the size (bounded as it is read), the place (a file or directory is made in the
//! staging directory by name, with `O_EXCL`, never through a link, and only below a directory this module made from an earlier
//! entry), and a duplicate (refused). Every file is hashed as it is written, so what is checked against the manifest is what is on
//! disk.
//!
//! The manifest is the archive's last entry, and it is read into memory (bounded) and not written. Nothing in it is believed
//! here: the caller checks its tag first.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Read;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;

use crate::backup::archive::{self, Kind};
use crate::backup::stage;

/// What was read of one entry, as it is on disk now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Observed {
    /// File or directory.
    pub(crate) kind: Kind,
    /// The header's permission bits, kept to `0o777`.
    pub(crate) mode: u32,
    /// A file's size, as written.
    pub(crate) size: u64,
    /// A file's SHA-256, as written.
    pub(crate) sha256: Option<String>,
}

/// What reading an archive came to, when it was read to its end.
#[derive(Debug)]
pub(crate) struct Contents {
    /// Every entry but the manifest, by path.
    pub(crate) entries: BTreeMap<String, Observed>,
    /// The manifest's bytes, if the archive had one.
    pub(crate) manifest: Option<Vec<u8>>,
}

/// Why the archive was refused. Each says what, and names the entry where there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fault {
    /// The archive ended inside an entry, or could not be read.
    CutShort,
    /// An entry was refused, with the reason.
    Entry {
        /// The name, shown safely.
        name: String,
        /// Why.
        why: &'static str,
    },
    /// More than the free space (or the bound) holds.
    TooLarge,
    /// A file operation on the staging directory failed.
    Io(&'static str, std::io::ErrorKind),
    /// The observer stopped the read here (a test's stand-in for a process that is killed).
    Stopped,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::CutShort => write!(
                f,
                "the archive is cut short or cannot be read: a backup that ends before its manifest is not a backup"
            ),
            Fault::Entry { name, why } => write!(f, "the archive's entry {name} is refused: {why}"),
            Fault::TooLarge => write!(
                f,
                "the archive holds more than the data directory has room for"
            ),
            Fault::Io(what, kind) => write!(f, "{what} ({kind})"),
            Fault::Stopped => write!(f, "stopped"),
        }
    }
}

fn entry_fault(raw: &[u8], why: &'static str) -> Fault {
    Fault::Entry {
        name: archive::shown(raw),
        why,
    }
}

/// What a header's type is, for a refusal: the words for a link, a device and the rest.
fn refused_type(kind: tar::EntryType) -> &'static str {
    if kind.is_symlink() {
        "a symbolic link"
    } else if kind.is_hard_link() {
        "a hard link"
    } else if kind.is_character_special() || kind.is_block_special() {
        "a device"
    } else if kind.is_fifo() {
        "a fifo"
    } else {
        "neither a regular file nor a directory"
    }
}

/// Read the archive `from` to its end into `staging` (an empty directory this call may write), keeping the total of what is
/// written within `allowance` bytes. `after_entry` is told each entry once it is on disk, and may stop the read.
pub(crate) fn read_archive(
    from: &mut dyn Read,
    staging: &Path,
    allowance: u64,
    after_entry: &mut dyn FnMut(&str) -> bool,
) -> Result<Contents, Fault> {
    let mut archive = tar::Archive::new(from);
    let entries = archive.entries().map_err(|_| Fault::CutShort)?;
    let mut seen: BTreeMap<String, Observed> = BTreeMap::new();
    let mut manifest: Option<Vec<u8>> = None;
    let mut remaining = allowance;
    for entry in entries {
        let mut entry = entry.map_err(|_| Fault::CutShort)?;
        let raw = entry.path_bytes().into_owned();
        if manifest.is_some() {
            return Err(entry_fault(
                &raw,
                "it comes after the manifest, which ends a backup",
            ));
        }
        let name = archive::entry_path(&raw).map_err(|f| entry_fault(&raw, f.describe()))?;
        let kind = match entry.header().entry_type() {
            tar::EntryType::Regular => Kind::File,
            tar::EntryType::Directory => Kind::Dir,
            other => return Err(entry_fault(&raw, refused_type(other))),
        };
        if !archive::in_layout(&name, kind) {
            return Err(entry_fault(&raw, "it is not part of what a backup holds"));
        }
        let mode = entry.header().mode().map_err(|_| Fault::CutShort)? & 0o777;
        if seen.contains_key(&name) {
            return Err(entry_fault(&raw, "it appears twice"));
        }
        if let Some((parent, _)) = name.rsplit_once('/') {
            // Only below a directory an earlier entry made: an entry with no directory is no part of this layout.
            if seen.get(parent).map(|o| o.kind) != Some(Kind::Dir) {
                return Err(entry_fault(
                    &raw,
                    "its directory is not in the archive before it",
                ));
            }
        }
        let size = entry.size();
        match kind {
            Kind::Dir => {
                if size != 0 {
                    return Err(entry_fault(&raw, "a directory with content"));
                }
                fs::DirBuilder::new()
                    .mode(0o700)
                    .create(staging.join(&name))
                    .map_err(|e| Fault::Io("a directory could not be staged", e.kind()))?;
                seen.insert(
                    name.clone(),
                    Observed {
                        kind,
                        mode,
                        size: 0,
                        sha256: None,
                    },
                );
            }
            Kind::File if name == archive::MANIFEST => {
                if size > archive::MAX_MANIFEST_BYTES {
                    return Err(entry_fault(
                        &raw,
                        "the manifest is larger than a manifest may be",
                    ));
                }
                let mut bytes = Vec::new();
                (&mut entry)
                    .take(size)
                    .read_to_end(&mut bytes)
                    .map_err(|_| Fault::CutShort)?;
                if bytes.len() as u64 != size {
                    return Err(Fault::CutShort);
                }
                manifest = Some(bytes);
                if !after_entry(&name) {
                    return Err(Fault::Stopped);
                }
                continue;
            }
            Kind::File => {
                if size > remaining {
                    return Err(Fault::TooLarge);
                }
                remaining -= size;
                let nofollow = rustix::fs::OFlags::NOFOLLOW.bits();
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .custom_flags(i32::try_from(nofollow).unwrap_or(0))
                    .open(staging.join(&name))
                    .map_err(|e| Fault::Io("a file could not be staged", e.kind()))?;
                // At most `size` bytes: the header's word is the bound, and a short entry is a cut archive.
                let (written, sha256) =
                    stage::copy_hashing(&mut (&mut entry).take(size), &mut file)
                        .map_err(|_| Fault::CutShort)?;
                if written != size {
                    return Err(Fault::CutShort);
                }
                if let Ok(mtime) = entry.header().mtime() {
                    let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(mtime);
                    let _ = file.set_modified(when);
                }
                file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(mode))
                    .map_err(|e| Fault::Io("a file's mode could not be set", e.kind()))?;
                seen.insert(
                    name.clone(),
                    Observed {
                        kind,
                        mode,
                        size,
                        sha256: Some(sha256),
                    },
                );
            }
        }
        if !after_entry(&name) {
            return Err(Fault::Stopped);
        }
    }
    Ok(Contents {
        entries: seen,
        manifest,
    })
}

#[cfg(test)]
mod long_names;
#[cfg(test)]
mod tests;
