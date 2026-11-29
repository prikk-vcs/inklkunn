//! What the read service needs of a surface to write a page's HTML: the URL scheme and the catalog's words
//! (RFC 003 D-1, D-6). One value per request; its [`Presentation::key`] is part of the cache key, so two
//! requests that would write different links never share a cached page.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use inklkunn_core::ContentRoute;
use inklkunn_core::read::TransclusionRefusal;
use inklkunn_core::read::{EmbedNote, Presentation};
use inklkunn_core::tombstone::Mark;

use crate::catalog::{Key, T};
use crate::discover::Origins;
use crate::protections::rung_word;
use crate::signed::Signing;
use crate::time::utc_minutes;
use crate::tombstone::category_word;
use crate::url::encode_title;

/// The links and the words of one wiki's pages in one view and one language.
#[derive(Debug, Clone)]
pub(crate) struct WikiLinks {
    t: T,
    slug: String,
    /// The view the address names (`draft` for `heads/draft`), or `None` for the default view.
    view: Option<String>,
    /// The content origin (`https://files.example`), when the pages this writes show the wiki's images from it (RFC 011 D-3): the
    /// page of a surface that has no such origin to name keeps an image embed as the span it was.
    files: Option<String>,
    /// What signs those addresses, for a wiki that anonymous may not read (RFC 011 D-4): each address of a file then carries `?sig` and
    /// `?exp`, and the page it is written into is **never kept** (an address is good only for ten to fifteen minutes).
    signing: Option<Signing>,
    /// Has this value written a signed address into a page? Then that page is not kept ([`Presentation::keeps_pages`]); a page with no
    /// image carries none and is kept as ever. One flag for the value, which one request writes one page with.
    wrote_signed: Arc<AtomicBool>,
}

impl WikiLinks {
    pub(crate) fn new(t: T, slug: &str, view: Option<&str>) -> Self {
        WikiLinks {
            t,
            slug: slug.to_owned(),
            view: view.map(str::to_owned),
            files: None,
            signing: None,
            wrote_signed: Arc::default(),
        }
    }

    /// These links write the images of the wiki's pages as addresses on the content origin, and say what stands in their place when one
    /// is not shown (RFC 011 D-3). `signing` is the wiki's, when anonymous may not read it: its addresses are then signed (D-4).
    #[must_use]
    pub(crate) fn with_files(mut self, origins: &Origins, signing: Option<Signing>) -> Self {
        self.files = Some(origins.content_origin().to_string());
        self.signing = signing;
        self
    }

    /// `/<slug>` or `/<slug>/~<view>`: where this wiki's pages are, in this view.
    pub(crate) fn base(&self) -> String {
        match &self.view {
            Some(view) => format!("/{}/~{view}", self.slug),
            None => format!("/{}", self.slug),
        }
    }
}

impl Presentation for WikiLinks {
    fn lang(&self) -> &str {
        self.t.lang().tag()
    }

    fn key(&self) -> String {
        match &self.files {
            // The address is written into the page, so another origin is another page, and a signed one (never kept) is another again.
            Some(origin) => match &self.signing {
                Some(signing) if signing.can_sign() => {
                    format!("{}|files:{origin}|signed", self.base())
                }
                // No key: the page says *cannot be shown here* where an image is, so it is another page than a signed one.
                Some(_) => format!("{}|files:{origin}|unsigned", self.base()),
                None => format!("{}|files:{origin}", self.base()),
            },
            None => self.base(),
        }
    }

    fn shows_attachments(&self) -> bool {
        self.files.is_some()
    }

    fn keeps_pages(&self) -> bool {
        !self.wrote_signed.load(Ordering::SeqCst)
    }

    fn attachments_withheld(&self) -> bool {
        self.files.is_some() && self.signing.as_ref().is_some_and(|s| !s.can_sign())
    }

    fn attachment_src(&self, rel: &str) -> Option<String> {
        let origin = self.files.as_deref()?;
        if self.attachments_withheld() {
            // A restricted wiki on a server with no key: an unsigned address would be refused, so none is written (RFC 011 D-4, D-7).
            return None;
        }
        // The signature is of the decoded path, which is what the file route decodes the address to.
        let query = self
            .signing
            .as_ref()
            .and_then(|signing| signing.query(ContentRoute::File, rel))
            .inspect(|_| self.wrote_signed.store(true, Ordering::SeqCst))
            .unwrap_or_default();
        Some(format!(
            "{origin}/{}/-/file/{}{query}",
            self.slug,
            inklkunn_markup::percent_encode(rel)
        ))
    }

    /// The page about a file (RFC 011 D-5): on the application origin, under the page's own read check. **The page about a file that is not
    /// there is the not-found it is**, so an address is only written for a file the render has decided is there.
    fn attachment_page(&self, rel: &str) -> Option<String> {
        self.files.as_ref()?;
        Some(crate::attachment::page_path(&self.slug, rel))
    }

    fn embed_note(&self, note: EmbedNote) -> String {
        self.t.get(match note {
            EmbedNote::NotChecked => Key::FileEmbedPending,
            EmbedNote::Changed => Key::FileEmbedChanged,
            EmbedNote::Removed => Key::FileEmbedRemoved,
            EmbedNote::Unavailable => Key::FileEmbedUnavailable,
        })
    }

    fn hidden_embed(&self, mark: &Mark) -> String {
        self.t
            .msg(Key::FileEmbedHidden)
            .with("category", category_word(self.t, mark.category))
            .with("role", rung_word(self.t, mark.rung))
            .with("date", utc_minutes(mark.at))
            .text()
    }

    fn page_href(&self, title: &str) -> String {
        format!("{}/{}", self.base(), encode_title(title))
    }

    /// A link to a page that does not exist leads to the form that proposes it (RFC 004; NAV-3): in the default
    /// view only, since the form proposes against that view. A link in another view is marked and goes nowhere
    /// rather than to a form for a different history than the reader is looking at.
    fn create_href(&self, title: &str) -> Option<String> {
        self.view
            .is_none()
            .then(|| crate::proposals::paths::new_page(&self.slug, Some(title)))
    }

    fn transclusion_label(&self, title: &str) -> String {
        self.t
            .msg(Key::TransclusionFrom)
            .with("title", title)
            .text()
    }

    fn transclusion_notice(&self, refusal: &TransclusionRefusal) -> String {
        match refusal {
            TransclusionRefusal::Cycle { chain } => self
                .t
                .msg(Key::TransclusionCycle)
                .with("chain", chain.join(" → "))
                .text(),
            TransclusionRefusal::TooDeep { title, limit } => self
                .t
                .msg(Key::TransclusionTooDeep)
                .with("title", title)
                .with("limit", limit)
                .text(),
            TransclusionRefusal::OverBudget { title } => self
                .t
                .msg(Key::TransclusionOverBudget)
                .with("title", title)
                .text(),
        }
    }
}

#[cfg(test)]
mod tests;
