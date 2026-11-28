//! The tag that makes a backup this server's (RFC 012 D-2, D-3; threat model C-19b): **an HMAC-SHA256 over the backup's manifest, under a
//! key derived from the operator's secret with a label of its own.**
//!
//! `K = HMAC-SHA256(key = the secret, message = "inklkunn backup v1")`, and the tag is `HMAC-SHA256(key = K, message = the manifest's
//! canonical bytes)`. So nobody who can write the archive and does not hold the secret can change a byte of it and have it restored,
//! and a backup made under another secret is refused before a byte of it is trusted. The label is the domain separation: the same
//! secret opens the key store through a derivation of another kind (Argon2id, `key_store`), and no value made here is one that
//! derivation could take.
//!
//! The secret is read here, through the one reader that reads it for the key store (`key_store::Secret::from_file`, with its rules
//! for the file and its length), and only for the length of one derivation: the secret's buffer is zeroed when it is dropped, and
//! nothing here prints or gives out the secret or the derived key. The crate's public surface is the tag and its check. Nothing is
//! hand-written: the HMAC is RustCrypto's `hmac` over `sha2`, and a tag is compared by `Mac::verify_slice`, in constant time.

use std::path::Path;

use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::key_store::Secret;
use crate::writes::SignerError;

type HmacSha256 = Hmac<Sha256>;

/// What the key is derived under, besides the secret: this backup format's own label.
const LABEL: &[u8] = b"inklkunn backup v1";

/// The length of a tag, in bytes.
pub const TAG_LEN: usize = 32;

/// The backup's authenticator: tags a manifest's bytes and checks a tag, under this server's secret.
pub struct BackupAuthenticator {
    /// An HMAC already keyed with the derived key; every tag starts from a copy of it.
    keyed: HmacSha256,
}

impl std::fmt::Debug for BackupAuthenticator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BackupAuthenticator(..)")
    }
}

fn keyed(key: &[u8]) -> Result<HmacSha256, SignerError> {
    // An HMAC takes a key of any length; the error is `InvalidLength` for none that a key can have, and is still refused, not
    // swallowed.
    HmacSha256::new_from_slice(key)
        .map_err(|_| SignerError::Unavailable("the backup's key could not be made".to_owned()))
}

impl BackupAuthenticator {
    /// The authenticator of the server whose operator's secret is in `file` (an absolute path, a regular file of 16 to 1,024 bytes,
    /// trailing line breaks dropped: the rules the key store reads it by). Refused, naming what is wrong with the file and never
    /// its content.
    pub fn open(file: &Path) -> Result<Self, SignerError> {
        let secret =
            Secret::from_file(file).map_err(|e| SignerError::Unavailable(e.to_string()))?;
        Self::derive(secret.as_bytes())
    }

    /// `K = HMAC-SHA256(key = secret, message = LABEL)`, and the authenticator keyed with `K`.
    fn derive(secret: &[u8]) -> Result<Self, SignerError> {
        let mut first = keyed(secret)?;
        first.update(LABEL);
        let derived = first.finalize().into_bytes();
        Ok(BackupAuthenticator {
            keyed: keyed(&derived)?,
        })
    }

    /// The tag of `message`.
    pub fn tag(&self, message: &[u8]) -> [u8; TAG_LEN] {
        let mut mac = self.keyed.clone();
        mac.update(message);
        let mut out = [0_u8; TAG_LEN];
        out.copy_from_slice(&mac.finalize().into_bytes());
        out
    }

    /// Is `tag` the tag of `message`? Compared in constant time; a tag of another length is not.
    pub fn verify(&self, message: &[u8], tag: &[u8]) -> bool {
        let mut mac = self.keyed.clone();
        mac.update(message);
        mac.verify_slice(tag).is_ok()
    }
}

#[cfg(test)]
mod tests;
