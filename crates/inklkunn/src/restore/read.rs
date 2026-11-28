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

use std::cell::Cell;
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
    /// More entries than a backup may hold ([`archive::MAX_ENTRIES`]).
    TooMany,
    /// An entry's own header, with what extends it (a long name, extended attributes), is longer than a header may be ([`HEADER_BUDGET`]).
    HeaderTooLong,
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
            Fault::TooMany => write!(f, "the archive holds more entries than a backup may"),
            Fault::HeaderTooLong => write!(
                f,
                "an entry of the archive has a header longer than a header may be (a name or an extension of many kilobytes)"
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

/// The most that may be read between one entry's end and the next entry's header being whole: the padding, the header, and what extends it
/// (a GNU long name, a PAX record, each with a header of its own). A real name is at most [`archive::MAX_PATH_BYTES`] long, so a kilobyte
/// or ten is all an honest entry needs; the tar crate reads an extension **into memory before it hands the entry over**, so this is
/// what a hostile archive can make it hold: the budget is enforced on the bytes read, not asked of the header.
pub(crate) const HEADER_BUDGET: u64 = 32 * 1024;

/// What has been read of the archive, and how much more may be before the next entry is handed over.
struct Meter {
    consumed: Cell<u64>,
    limit: Cell<u64>,
    tripped: Cell<bool>,
}

/// The archive's reader, counted and limited by its [`Meter`].
struct Metered<'a> {
    inner: &'a mut dyn Read,
    meter: &'a Meter,
}

impl Read for Metered<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self
            .meter
            .limit
            .get()
            .saturating_sub(self.meter.consumed.get());
        if left == 0 {
            self.meter.tripped.set(true);
            return Err(std::io::Error::other(
                "an entry's header is longer than a header may be",
            ));
        }
        let cap = usize::try_from(left).unwrap_or(usize::MAX).min(buf.len());
        let n = match buf.get_mut(..cap) {
            Some(window) => self.inner.read(window)?,
            None => 0,
        };
        self.meter
            .consumed
            .set(self.meter.consumed.get() + n as u64);
        Ok(n)
    }
}

/// Read the archive `from` to its end into `staging` (an empty directory this call may write), keeping the total of what is
/// written within `allowance` bytes. `after_entry` is told each entry once it is on disk, and may stop the read.
pub(crate) fn read_archive(
    from: &mut dyn Read,
    staging: &Path,
    allowance: u64,
    max_entries: usize,
    after_entry: &mut dyn FnMut(&str) -> bool,
) -> Result<Contents, Fault> {
    let meter = Meter {
        consumed: Cell::new(0),
        limit: Cell::new(HEADER_BUDGET),
        tripped: Cell::new(false),
    };
    let mut archive = tar::Archive::new(Metered {
        inner: from,
        meter: &meter,
    });
    let mut entries = archive.entries().map_err(|_| Fault::CutShort)?;
    let mut seen: BTreeMap<String, Observed> = BTreeMap::new();
    let mut manifest: Option<Vec<u8>> = None;
    let mut remaining = allowance;
    let mut count = 0_usize;
    loop {
        // Between entries only a header's worth may be read; while an entry's own bytes are read the allowance bounds them.
        meter
            .limit
            .set(meter.consumed.get().saturating_add(HEADER_BUDGET));
        let Some(entry) = entries.next() else {
            break;
        };
        meter.limit.set(u64::MAX);
        let mut entry = entry.map_err(|_| {
            if meter.tripped.get() {
                Fault::HeaderTooLong
            } else {
                Fault::CutShort
            }
        })?;
        count += 1;
        if count > max_entries {
            return Err(Fault::TooMany);
        }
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
                // The time is the header's word and nothing depends on it: a time that cannot be added to the epoch is left alone (an
                // addition that overflows panics, and the header is the archive's, which is not yet believed).
                if let Some(when) = entry.header().mtime().ok().and_then(|mtime| {
                    std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(mtime))
                }) {
                    let _ = file.set_modified(when);
                }
                file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(mode))
                    .map_err(|e| Fault::Io("a file's mode could not be set", e.kind()))?;
                // Durable before anything is moved into place: a restore that is complete on disk is complete after a crash.
                file.sync_all()
                    .map_err(|e| Fault::Io("a staged file could not be made durable", e.kind()))?;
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
    // The directories too: a file's name is in its directory.
    let mut dirs: Vec<&String> = seen
        .iter()
        .filter(|(_, o)| o.kind == Kind::Dir)
        .map(|(n, _)| n)
        .collect();
    let root = String::new();
    dirs.push(&root);
    for name in dirs {
        let synced = fs::File::open(staging.join(name)).and_then(|d| d.sync_all());
        synced.map_err(|e| Fault::Io("a staged directory could not be made durable", e.kind()))?;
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
