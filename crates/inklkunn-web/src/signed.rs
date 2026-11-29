//! Signed addresses for a restricted wiki's content-origin files (RFC 011 D-4; threat model C-6e, RR-14 closed, IS-18).
//!
//! The content origin has no session: its cookie is another host's. **A wiki anyone may read** is served there as it is, and any
//! `sig` and `exp` of the request are ignored. **A wiki that anonymous may not read** is served there only for an address that carries
//! `?sig=<base64url>&exp=<seconds>` where the signature verifies for this route, this wiki and this decoded path, and has not expired
//! ([`inklkunn_core::ContentAddressKey`], which holds the key and the rules of the signature). The application writes such an address
//! into every page of such a wiki, for each content-origin address on it (an image, the page's source), by [`Signing`].
//!
//! **The content origin never uses a credential.** It asks the authorizer about *nobody* ([`Principal::Anonymous`]) and never about the
//! session or token a request carries, so a cookie that does reach it (a deployment that puts both origins on one host) opens nothing, and
//! a restricted wiki has the one way across. A request that is not allowed answers as a wiki that is not there: **the same not-found,
//! byte for byte**, for an absent wiki, a missing, a wrong or another's signature, and an expiry further away than this server makes. **An
//! expired signature that verifies** is the one other answer (`403`, *this link has expired; reload the page*): it reveals nothing, since
//! only someone once given the address holds it.

use std::collections::HashMap;
use std::sync::Arc;

use inklkunn_core::{
    Action, ContentAddressKey, ContentRoute, ContentStanding, Principal, Resource,
    content_address_expiry,
};
use inklkunn_store::{Slug, WikiId, WikiRecord};

use crate::services::Services;

/// What signs the addresses of one page of a restricted wiki: the key, the wiki and the one expiry every address of the page carries
/// (so a view writes one window's addresses, and a browser's `304` works for the images across views within it), **or that there is no
/// key** (a server started without the operator's secret): such a page writes **no address at all** for the wiki's files, since an
/// unsigned address of a restricted wiki is one the content origin refuses (RFC 011 D-4, D-7: the embed is the note *this file cannot be
/// shown here*).
#[derive(Clone, Debug)]
pub(crate) struct Signing(Arc<Parts>);

/// Behind one pointer, so that a value that carries a `Signing` stays small.
#[derive(Debug)]
struct Parts {
    /// `None` on a server with no key.
    key: Option<Arc<ContentAddressKey>>,
    wiki: WikiId,
    exp: u64,
}

impl Signing {
    /// The query of the address of `path` (decoded) on `route`: `?sig=<signature>&exp=<seconds>`. `None` for a path no address has
    /// (4 GiB), and for a server with no key: **the caller then writes no address** ([`Signing::can_sign`] says which case a page is in).
    pub(crate) fn query(&self, route: ContentRoute, path: &str) -> Option<String> {
        let parts = &self.0;
        let sig = parts
            .key
            .as_ref()?
            .sign(route, &parts.wiki, path, parts.exp)?;
        Some(format!("?sig={sig}&exp={}", parts.exp))
    }

    /// Is there a key to sign with? `false` for a restricted wiki on a server with none: its pages write no address of a file or a source.
    pub(crate) fn can_sign(&self) -> bool {
        self.0.key.is_some()
    }
}

impl Services {
    /// May nobody read this wiki? Asked of the authorizer about [`Principal::Anonymous`], the one principal the content origin has.
    pub(crate) fn readable_by_anyone(&self, wiki: &WikiId) -> bool {
        self.authorizer
            .authorize(
                &Principal::Anonymous,
                Action::Read,
                &Resource::Wiki { wiki: wiki.clone() },
            )
            .is_allowed()
    }

    /// What signs the content-origin addresses of a page of `wiki`: `None` for a wiki anyone may read (its addresses are plain), and
    /// `Some` for one anonymous may not read, with the key when this server has it, **and without it when it has none** (a server
    /// started without the operator's secret; [`Signing::can_sign`] is then `false`): such a wiki's page writes no address, never an
    /// unsigned one.
    pub(crate) fn signing_for(&self, wiki: &WikiRecord) -> Option<Signing> {
        if self.readable_by_anyone(&wiki.id) {
            return None;
        }
        Some(Signing(Arc::new(Parts {
            key: self.content_addresses.clone(),
            wiki: wiki.id.clone(),
            exp: content_address_expiry((self.clock)()),
        })))
    }
}

/// What the content origin decided of a request for the file or the source `path` of the wiki `slug`.
pub(crate) enum Opened {
    /// The wiki may be read here: it is public, or the address is signed and good.
    Wiki(Box<WikiRecord>),
    /// The one not-found.
    Nothing,
    /// A signature that verifies, and is over.
    Expired,
}

/// `exp` as the one decimal spelling the address writes; any other spelling (a sign, a leading zero, a space) is not an expiry.
fn expiry_of(text: &str) -> Option<u64> {
    let parsed = text.parse::<u64>().ok()?;
    (parsed.to_string() == text).then_some(parsed)
}

/// Who may read `slug`'s `path` on `route`, on the content origin (see the module's account). The same lookups and the same checks
/// whether the wiki is there or not, so what it costs says nothing of which wikis exist.
pub(crate) fn open_on_content_origin(
    services: &Services,
    slug: &str,
    route: ContentRoute,
    path: &str,
    query: &HashMap<String, String>,
) -> Opened {
    let record = Slug::new(slug)
        .ok()
        .and_then(|slug| services.wikis.by_slug(&slug).ok());
    let id = record
        .as_ref()
        .map_or_else(WikiId::new, |record| record.id.clone());
    if services.readable_by_anyone(&id) {
        // A public wiki ignores both parameters.
        return record.map_or(Opened::Nothing, |record| Opened::Wiki(Box::new(record)));
    }
    let standing = match (
        services.content_addresses.as_deref(),
        query.get("sig"),
        query.get("exp").and_then(|exp| expiry_of(exp)),
    ) {
        (Some(key), Some(sig), Some(exp)) => {
            key.check((services.clock)(), route, &id, path, exp, sig)
        }
        _ => ContentStanding::Wrong,
    };
    match (record, standing) {
        (Some(record), ContentStanding::Valid) => Opened::Wiki(Box::new(record)),
        (Some(_), ContentStanding::Expired) => Opened::Expired,
        _ => Opened::Nothing,
    }
}
