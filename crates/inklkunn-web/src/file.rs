//! An attachment's bytes, **on the content origin only** (RFC 011 D-1, D-2; threat model C-4c, C-6d, INV-13):
//! `/{slug}/-/file/{path}` serves `attachments/{path}` as the default view's tip holds it, and the application origin refuses the route
//! as it refuses a page's raw source ([`crate::raw`]).
//!
//! **Every byte comes through the one reader** ([`inklkunn_core::read::ReadService::attachment`], which reads through `file_at`): a hidden
//! file is `410` and never read, a file nobody is recorded as having written is `503` with `Retry-After` (*not checked yet*), and the
//! decision of which of them it is is the reader's, not this module's.
//!
//! **Access** is the content origin's ([`crate::signed`]): a wiki anyone may read is served as it is (any `sig` and `exp` are ignored); a
//! wiki that anonymous may not read is served only for an address signed for the route `file`, this wiki and this decoded path, and not
//! expired (RFC 011 D-4; the sign-in cookie never decides anything here). Existence-neutral: a wiki that is not there, one with no good
//! signature, a path no file has, a path no file can have, and a sidecar all answer the same plain not-found, byte for byte. A signature
//! that verifies and is over says so (`403`).
//!
//! **What a file is served as** (D-2), decided by [`classify`] from the name and the leading bytes and nothing else:
//!
//! - a **raster image** (PNG, JPEG, GIF, WebP, AVIF) is served inline **only when its bytes and its name agree**: the signature of the
//!   bytes is the type the extension says;
//! - an **SVG** (a name ending `.svg`) is served inline as `image/svg+xml`: inert, because every answer of the content origin carries
//!   `sandbox` and `nosniff`, and an `<img>` runs no script;
//! - **anything else**, including a `.png` whose bytes are HTML, is `application/octet-stream` with `Content-Disposition: attachment`,
//!   the name sent as RFC 6266's `filename*=UTF-8''…` beside an ASCII `filename` fallback, **never written raw**.
//!
//! **Every answer** says `private, no-cache` (a browser keeps the file and asks again, so a takedown is the next view's; no shared cache
//! keeps a copy), carries the validators of [`inklkunn_core::read::AttachmentFile`] and answers `304` to a request that matches them
//! without a byte read; `nosniff`, the content policy and `Referrer-Policy: no-referrer` are the headers layer's.

use std::collections::HashMap;

use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use inklkunn_core::ContentRoute;
use inklkunn_core::read::{AttachmentOutcome, ReadError, Validators};

use crate::catalog::{Key, T};
use crate::headers::SharedImage;
use crate::lang::negotiate_from_headers;
use crate::pages::{self, Page, PageState};
use crate::raw::{expired, none_match, nothing};
use crate::signed::{Opened, open_on_content_origin};
use crate::time::http_date;
use crate::wiki::{blocking, generic_not_found, with_retry_after};

/// A raster image type this route believes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Raster {
    Png,
    Jpeg,
    Gif,
    Webp,
    Avif,
}

impl Raster {
    fn media_type(self) -> &'static str {
        match self {
            Raster::Png => "image/png",
            Raster::Jpeg => "image/jpeg",
            Raster::Gif => "image/gif",
            Raster::Webp => "image/webp",
            Raster::Avif => "image/avif",
        }
    }

    /// The type a file's extension says it is.
    fn of_extension(extension: &str) -> Option<Raster> {
        match extension {
            "png" => Some(Raster::Png),
            "jpg" | "jpeg" => Some(Raster::Jpeg),
            "gif" => Some(Raster::Gif),
            "webp" => Some(Raster::Webp),
            "avif" => Some(Raster::Avif),
            _ => None,
        }
    }

    /// The type the leading bytes' signature says it is.
    fn of_signature(bytes: &[u8]) -> Option<Raster> {
        let starts = |prefix: &[u8]| bytes.starts_with(prefix);
        if starts(b"\x89PNG\r\n\x1a\n") {
            Some(Raster::Png)
        } else if starts(b"\xff\xd8\xff") {
            Some(Raster::Jpeg)
        } else if starts(b"GIF87a") || starts(b"GIF89a") {
            Some(Raster::Gif)
        } else if starts(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            Some(Raster::Webp)
        } else if is_avif(bytes) {
            Some(Raster::Avif)
        } else {
            None
        }
    }
}

/// An ISO base media file whose `ftyp` box names `avif` or `avis` as its major brand or among its compatible brands.
fn is_avif(bytes: &[u8]) -> bool {
    if bytes.get(4..8) != Some(b"ftyp") {
        return false;
    }
    let size = bytes
        .get(0..4)
        .and_then(|s| <[u8; 4]>::try_from(s).ok())
        .map_or(0, u32::from_be_bytes);
    // The box is at least its header, the major brand and the minor version, and its brands are read from the bytes that are there (the
    // first 64 at most): a box that says it is larger than what was read is read as far as it goes.
    let end = usize::try_from(size).unwrap_or(0).clamp(16, 64);
    let brands = bytes.get(8..end.min(bytes.len())).unwrap_or(&[]);
    // Bytes 8..12 are the major brand and 12..16 the minor version, which is a number and not a brand.
    let major = brands.get(0..4);
    let compatible = brands.get(8..).unwrap_or(&[]);
    let is_brand = |b: &[u8]| b == b"avif" || b == b"avis";
    major.is_some_and(is_brand) || compatible.as_chunks::<4>().0.iter().any(|b| is_brand(b))
}

/// How a file is served.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Served {
    /// Inline, as an image of this media type.
    Image(&'static str),
    /// A download.
    Download,
}

/// The last component of a path, which is the file's name.
fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// What a file named `name` whose leading bytes are `bytes` is served as (see the module's account).
pub(crate) fn classify(name: &str, bytes: &[u8]) -> Served {
    let Some((_, extension)) = name.rsplit_once('.') else {
        return Served::Download;
    };
    let extension = extension.to_ascii_lowercase();
    if extension == "svg" {
        return Served::Image("image/svg+xml");
    }
    match (
        Raster::of_extension(&extension),
        Raster::of_signature(bytes),
    ) {
        (Some(by_name), Some(by_bytes)) if by_name == by_bytes => {
            Served::Image(by_name.media_type())
        }
        _ => Served::Download,
    }
}

/// The media type a file's **name** says it has, and whether an `<img>` shows a file of that name: what the page about a file says of it
/// (RFC 011 D-5). No byte is read for it, so it is the name's word and not the bytes' ([`classify`] is the content origin's, which reads
/// them): a `.png` whose bytes are not a PNG is served as the download it then is.
pub(crate) fn media_type_of_name(name: &str) -> (&'static str, bool) {
    let Some((_, extension)) = name.rsplit_once('.') else {
        return ("application/octet-stream", false);
    };
    let extension = extension.to_ascii_lowercase();
    if extension == "svg" {
        return ("image/svg+xml", true);
    }
    if let Some(raster) = Raster::of_extension(&extension) {
        return (raster.media_type(), true);
    }
    let known = match extension.as_str() {
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "json" => "application/json",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    };
    (known, false)
}

/// Is a file of this name one an `<img>` shows (so an answer for it, a `304` too, may be shared with the application's pages)?
fn is_image_name(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, extension)| {
        let extension = extension.to_ascii_lowercase();
        extension == "svg" || Raster::of_extension(&extension).is_some()
    })
}

/// A character that changes how the text around it is drawn or that is not drawn: a control, a bidirectional control or isolate, a line
/// or paragraph separator.
fn is_unsafe_in_a_name(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        )
}

/// `Content-Disposition` for a download: `attachment`, the name as RFC 6266's `filename*=UTF-8''…` (every byte but an attribute
/// character percent-encoded) and an ASCII `filename` fallback in which a quote, a backslash, a percent sign and anything but printable
/// ASCII is `_`. **A control or bidirectional character of the name is `_` in both**, so no header the name can make is a different one.
pub(crate) fn content_disposition(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| if is_unsafe_in_a_name(c) { '_' } else { c })
        .collect();
    let fallback: String = clean
        .chars()
        .map(|c| {
            if c.is_ascii() && !c.is_ascii_control() && !matches!(c, '"' | '\\' | '%') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut encoded = String::new();
    for b in clean.bytes() {
        if b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'!' | b'#' | b'$' | b'&' | b'+' | b'-' | b'.' | b'^' | b'_' | b'`' | b'|' | b'~'
            )
        {
            encoded.push(char::from(b));
        } else {
            encoded.push_str(&format!("%{b:02X}"));
        }
    }
    format!("attachment; filename=\"{fallback}\"; filename*=UTF-8''{encoded}")
}

/// `GET /{slug}/-/file/{*path}` on the content origin.
pub(crate) async fn file_content(
    State(state): State<PageState>,
    headers: HeaderMap,
    path: Result<Path<(String, String)>, PathRejection>,
    query: Result<Query<HashMap<String, String>>, QueryRejection>,
) -> Response {
    let Ok(Path((slug, rel))) = path else {
        return nothing(&headers);
    };
    let Some(services) = state.services.clone() else {
        return nothing(&headers);
    };
    // A query that cannot be read is a request with no signature (a public wiki ignores it, a restricted one's is then refused).
    let query = query.map(|Query(q)| q).unwrap_or_default();
    let language = negotiate_from_headers(&headers);
    let request_headers = headers.clone();
    let name = name_of(&rel).to_owned();
    let read = blocking(move || {
        let wiki = match open_on_content_origin(&services, &slug, ContentRoute::File, &rel, &query)
        {
            Opened::Wiki(wiki) => *wiki,
            Opened::Expired => return Some(Err(())),
            Opened::Nothing => return None,
        };
        // Whether the caller already has this file (RFC 9110: `If-None-Match` is the stronger and decides alone when it is there).
        let unchanged = |v: &Validators| match request_headers
            .get(header::IF_NONE_MATCH)
            .and_then(|h| h.to_str().ok())
        {
            Some(candidates) => none_match(candidates, &v.etag),
            None => request_headers
                .get(header::IF_MODIFIED_SINCE)
                .and_then(|h| h.to_str().ok())
                .is_some_and(|since| since.trim() == http_date(v.last_modified)),
        };
        Some(Ok(services.read.attachment(&wiki, None, &rel, &unchanged)))
    })
    .await
    .flatten();
    let read = match read {
        Some(Err(())) => return expired(&headers),
        Some(Ok(read)) => Some(read),
        None => None,
    };
    let t = T::new(language);
    let plain = |status: StatusCode, key: Key| pages::plain(status, language, t.get(key));
    match read {
        None
        | Some(
            Ok(AttachmentOutcome::NotThere)
            | Err(
                ReadError::InvalidTitle(_)
                | ReadError::NoSuchView(_)
                | ReadError::PageUnreadable(_),
            ),
        ) => nothing(&headers),
        Some(Err(ReadError::CouldNotBeReadNow(_) | ReadError::NotCheckedYet)) => {
            with_retry_after(plain(StatusCode::SERVICE_UNAVAILABLE, Key::UnavailableBody))
        }
        Some(Ok(AttachmentOutcome::Busy)) => {
            with_retry_after(plain(StatusCode::SERVICE_UNAVAILABLE, Key::FileBusy))
        }
        Some(Ok(AttachmentOutcome::Hidden(_))) => plain(StatusCode::GONE, Key::FileHidden),
        Some(Ok(AttachmentOutcome::TooLarge { .. })) => {
            plain(StatusCode::PAYLOAD_TOO_LARGE, Key::FileTooLarge)
        }
        Some(Ok(AttachmentOutcome::NotModified(validators))) => {
            let mut res = StatusCode::NOT_MODIFIED.into_response();
            validate(&mut res, &validators);
            if is_image_name(&name) {
                res.extensions_mut().insert(SharedImage);
            }
            res
        }
        Some(Ok(AttachmentOutcome::Found(file))) => {
            let served = classify(&name, &file.bytes);
            let mut res = (StatusCode::OK, file.bytes).into_response();
            validate(&mut res, &file.validators);
            let h = res.headers_mut();
            match served {
                Served::Image(media_type) => {
                    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(media_type));
                    res.extensions_mut().insert(SharedImage);
                }
                Served::Download => {
                    h.insert(
                        header::CONTENT_TYPE,
                        HeaderValue::from_static("application/octet-stream"),
                    );
                    if let Ok(value) = HeaderValue::from_str(&content_disposition(&name)) {
                        h.insert(header::CONTENT_DISPOSITION, value);
                    }
                }
            }
            res
        }
    }
}

/// The headers of every answer that is of the file (and not of a refusal): its validators, and that a browser asks each time.
fn validate(res: &mut Response, validators: &Validators) {
    let h = res.headers_mut();
    if let Ok(etag) = HeaderValue::from_str(&validators.etag) {
        h.insert(header::ETAG, etag);
    }
    if let Ok(modified) = HeaderValue::from_str(&http_date(validators.last_modified)) {
        h.insert(header::LAST_MODIFIED, modified);
    }
    // A browser keeps the file and asks again, so a takedown is the next view's; no shared cache keeps a copy.
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-cache"),
    );
}

/// `GET /{slug}/-/file/{*path}` on the application origin: refused, with the page every missing address gets. The bytes are on the
/// content origin; this origin serves none.
pub(crate) async fn file_refused(page: Page) -> Response {
    generic_not_found(&page)
}

#[cfg(test)]
mod tests;
