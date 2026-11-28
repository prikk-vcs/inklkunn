//! The signature of a content-origin address (RFC 011 D-4; threat model C-6e): **an HMAC-SHA256 over the route, the wiki, the decoded
//! path and the expiry, under a key derived from the operator's secret with a label of its own.**
//!
//! `K = HMAC-SHA256(key = the secret, message = "inklkunn content address v1")`, and an address's signature is `HMAC-SHA256(key = K,
//! message = the four fields)`, each field written as its length (four bytes, big-endian) and then its bytes, in this order:
//!
//! 1. the route (`file` or `raw`), so a signature for a file opens no page's source of the same name;
//! 2. the wiki's id, so one wiki's address opens nothing of another's;
//! 3. the **decoded** path (the file's path under `attachments/`, or the page's title), so one file has one signature whatever the
//!    percent-encoding of the address that names it;
//! 4. the expiry, as decimal seconds since the epoch.
//!
//! The lengths make the message unambiguous: no two different lists of fields are the same bytes. The label is the domain separation:
//! the secret also opens the key store (Argon2id) and tags a backup's manifest (`backup_mac`, another label), and no value made here is
//! one either could take.
//!
//! **The lifetime** is ten minutes and the expiry is rounded **up** to the next five-minute boundary, so an address lives ten to fifteen
//! minutes and every view within one window writes the same address (a browser's `304` works for a restricted wiki too). **An expiry
//! further away than [`MOST_AHEAD`] is not one this server made**: it is a wrong signature, whatever it verifies as, so a signature
//! that was ever made for a far-off expiry cannot be used later by anyone who holds it.
//!
//! The secret is read here through the one reader that reads it for the key store (`key_store::Secret::from_file`), only for the length
//! of one derivation. `K` is held in [`Zeroizing`] and nothing here prints or gives out the secret or `K`; [`ContentAddressKey`]'s
//! `Debug` says nothing of either. Nothing is hand-written but the signature's text form: the HMAC is RustCrypto's `hmac` over `sha2`,
//! and a signature is compared by `Mac::verify_slice`, in constant time.

use std::path::Path;

use hmac::{Hmac, Mac};
use sha2::Sha256;
use zeroize::{Zeroize, Zeroizing};

use crate::key_store::Secret;
use crate::writes::SignerError;
use inklkunn_store::WikiId;

type HmacSha256 = Hmac<Sha256>;

/// What the key is derived under, besides the secret: this address format's own label.
const LABEL: &[u8] = b"inklkunn content address v1";

/// How long an address lives at least, in seconds.
pub const LIFETIME_SECS: i64 = 600;

/// The boundary an expiry is rounded up to, in seconds.
pub const ROUND_SECS: i64 = 300;

/// The furthest an expiry may lie from now, in seconds: the lifetime and a boundary, and a boundary's worth over for the rounding. An
/// expiry beyond it is a wrong signature.
pub const MOST_AHEAD: i64 = 900;

/// The length of a signature's text form: 32 bytes as base64url without padding.
const TEXT_LEN: usize = 43;

/// What an address is for. It is part of what is signed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentRoute {
    /// An attachment's bytes (`/{wiki}/-/file/{path}`).
    File,
    /// A page's source (`/{wiki}/-/raw/{title}`).
    Raw,
}

impl ContentRoute {
    fn as_str(self) -> &'static str {
        match self {
            ContentRoute::File => "file",
            ContentRoute::Raw => "raw",
        }
    }
}

/// What a signature and an expiry that came with a request amount to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentStanding {
    /// Signed by this server for this route, wiki and path, and not expired.
    Valid,
    /// Signed by this server for this route, wiki and path, and over. It reveals nothing new: only someone once given an address
    /// holds one.
    Expired,
    /// Anything else: no signature that verifies, or an expiry further away than this server makes.
    Wrong,
}

/// The expiry of an address written at `now` (Unix seconds): ten minutes ahead, rounded up to a multiple of five minutes (a time that is
/// one already stays). So an address lives at least ten minutes and under fifteen.
pub fn expiry_at(now: i64) -> u64 {
    let ahead = now.saturating_add(LIFETIME_SECS).max(0);
    let rounded = ahead
        .saturating_add(ROUND_SECS - 1)
        .div_euclid(ROUND_SECS)
        .saturating_mul(ROUND_SECS);
    u64::try_from(rounded).unwrap_or(0)
}

/// What signs and checks the addresses of the content origin, under this server's secret.
pub struct ContentAddressKey {
    /// `K`: the derived key, never the secret.
    key: Zeroizing<[u8; 32]>,
}

impl std::fmt::Debug for ContentAddressKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ContentAddressKey(..)")
    }
}

/// An HMAC keyed with `key`. An HMAC takes a key of any length; the error is `InvalidLength` for none that a key can have, and is
/// still refused and not swallowed.
fn keyed(key: &[u8]) -> Result<HmacSha256, SignerError> {
    HmacSha256::new_from_slice(key).map_err(|_| {
        SignerError::Unavailable("the content address key could not be made".to_owned())
    })
}

impl ContentAddressKey {
    /// The key of the server whose operator's secret is in `file` (an absolute path, a regular file of 16 to 1,024 bytes, trailing line
    /// breaks dropped: the rules the key store reads it by). Refused, naming what is wrong with the file and never its content.
    pub fn open(file: &Path) -> Result<Self, SignerError> {
        let secret =
            Secret::from_file(file).map_err(|e| SignerError::Unavailable(e.to_string()))?;
        Self::derive(secret.as_bytes())
    }

    /// `K = HMAC-SHA256(key = secret, message = LABEL)`.
    fn derive(secret: &[u8]) -> Result<Self, SignerError> {
        let mut first = keyed(secret)?;
        first.update(LABEL);
        let mut derived = first.finalize().into_bytes();
        let mut key = Zeroizing::new([0_u8; 32]);
        key.copy_from_slice(&derived);
        derived.as_mut_slice().zeroize();
        Ok(ContentAddressKey { key })
    }

    /// The fields as one message, each length-prefixed. `None` only for a field of 4 GiB or more, which no address has.
    fn message(route: ContentRoute, wiki: &WikiId, path: &str, exp: u64) -> Option<Vec<u8>> {
        let exp = exp.to_string();
        let mut out = Vec::new();
        for field in [
            route.as_str().as_bytes(),
            wiki.as_str().as_bytes(),
            path.as_bytes(),
            exp.as_bytes(),
        ] {
            out.extend_from_slice(&u32::try_from(field.len()).ok()?.to_be_bytes());
            out.extend_from_slice(field);
        }
        Some(out)
    }

    fn mac(&self, message: &[u8]) -> Option<HmacSha256> {
        let mut mac = HmacSha256::new_from_slice(self.key.as_slice()).ok()?;
        mac.update(message);
        Some(mac)
    }

    /// The signature of the address of `path` on `route` of `wiki`, valid until `exp`, as the text the address carries
    /// (`?sig=<this>&exp=<exp>`): base64url, no padding. `path` is the **decoded** one. `None` only for a path of 4 GiB or more.
    pub fn sign(&self, route: ContentRoute, wiki: &WikiId, path: &str, exp: u64) -> Option<String> {
        let message = Self::message(route, wiki, path, exp)?;
        let tag = self.mac(&message)?.finalize().into_bytes();
        Some(base64url(&tag))
    }

    /// What `sig` and `exp`, which came with a request for `path` on `route` of `wiki` at `now` (Unix seconds), amount to. **The
    /// signature is checked first and in constant time** (`Mac::verify_slice`), and only a signature that verifies can be told it is
    /// expired. An expiry further away than [`MOST_AHEAD`] is [`ContentStanding::Wrong`], whatever it verifies as.
    pub fn check(
        &self,
        now: i64,
        route: ContentRoute,
        wiki: &WikiId,
        path: &str,
        exp: u64,
        sig: &str,
    ) -> ContentStanding {
        let Some(tag) = from_base64url(sig) else {
            return ContentStanding::Wrong;
        };
        let Some(message) = Self::message(route, wiki, path, exp) else {
            return ContentStanding::Wrong;
        };
        let verified = self
            .mac(&message)
            .is_some_and(|mac| mac.verify_slice(&tag).is_ok());
        if !verified {
            return ContentStanding::Wrong;
        }
        let exp = i64::try_from(exp).unwrap_or(i64::MAX);
        if exp > now.saturating_add(MOST_AHEAD) {
            ContentStanding::Wrong
        } else if exp <= now {
            ContentStanding::Expired
        } else {
            ContentStanding::Valid
        }
    }
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// RFC 4648 §5, without padding.
fn base64url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk.first().copied().unwrap_or(0);
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        let word = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        let sextets = [
            (word >> 18) & 63,
            (word >> 12) & 63,
            (word >> 6) & 63,
            word & 63,
        ];
        // A chunk of n bytes writes n + 1 characters.
        for sextet in sextets.iter().take(chunk.len() + 1) {
            let index = usize::try_from(*sextet).unwrap_or(0);
            out.push(char::from(ALPHABET.get(index).copied().unwrap_or(b'A')));
        }
    }
    out
}

/// The 32 bytes a signature's text stands for, or `None` for any text that is not exactly the one form [`base64url`] writes: another
/// length, a character outside the alphabet (padding included), or spare bits that are not zero (so one signature has one text).
fn from_base64url(text: &str) -> Option<[u8; 32]> {
    if text.len() != TEXT_LEN {
        return None;
    }
    let mut out = [0_u8; 32];
    let mut accumulator: u32 = 0;
    let mut bits: u32 = 0;
    let mut at = 0_usize;
    for c in text.bytes() {
        let value = u32::try_from(ALPHABET.iter().position(|a| *a == c)?).ok()?;
        accumulator = (accumulator << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            *out.get_mut(at)? = u8::try_from((accumulator >> bits) & 0xff).ok()?;
            at += 1;
            accumulator &= (1 << bits) - 1;
        }
    }
    // 43 characters carry 258 bits: 256 of them are the bytes, and the two that are left must be zero.
    (at == 32 && accumulator == 0).then_some(out)
}

#[cfg(test)]
mod tests;
