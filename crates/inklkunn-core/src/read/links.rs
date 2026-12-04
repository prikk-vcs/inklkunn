//! How the links of a page are written (RFC 003 D-1, D-6): what the renderer asks (`RenderLinks`) answered
//! from the title index, and what the reader's presentation supplies that the renderer cannot know (the URL
//! scheme, the catalog's words).
//!
//! The rendered HTML contains these answers, so the cache key contains them: [`Presentation::lang`] and
//! [`Presentation::key`] are two parts of it, and a wiki renamed or read in another language is another key,
//! never the old page with the old hrefs.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use std::cell::Cell;

use inklkunn_markup::render::IMAGE_EXTENSIONS;
use inklkunn_markup::scan::Link;
use inklkunn_markup::{
    Embed, LinkHref, NoteKind, Page, RenderLinks, Transclusion, TransclusionRefusal, Via, nfc_trim,
};
use inklkunn_store::{DerivedLinks, IndexEntry};

use super::ReadError;
use super::attachment::{ATTACHMENTS_DIR, EmbedState, attachment_path};
use super::index::{Found, Lookup, TitleIndex};
use crate::tombstone::Mark;

/// The notes a page says in place of an image it does not show, other than the tombstone (RFC 011 D-1, D-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbedNote {
    /// Whose file it is has not been settled yet: *this file has not been checked yet*.
    NotChecked,
    /// An older version of a page: *this file has changed since this version; see the current one*.
    Changed,
    /// An older version of a page: *this file has since been removed*.
    Removed,
    /// The server cannot write an address for the file (RFC 011 D-4, D-7): *this file cannot be shown here*.
    Unavailable,
}

/// What the surface supplies for the page it is about to show: the language, and the URL scheme and words
/// that end up written into the page. The web layer implements it for the URL scheme of RFC 003 D-1 and the
/// message catalog; this crate knows neither.
pub trait Presentation: Send + Sync {
    /// The catalog language the words are in (a BCP 47 tag). Part of the cache key.
    fn lang(&self) -> &str;
    /// Everything else the written HTML depends on, as one string: the URL base of the wiki and the view the
    /// page is shown in. Part of the cache key, so it must differ whenever [`Presentation::page_href`]
    /// would.
    fn key(&self) -> String;
    /// The address of the page titled `title`.
    fn page_href(&self, title: &str) -> String;
    /// The address that offers to create the page titled `title` (the dangling link leads there, NAV-3);
    /// `None` for a link that is only marked.
    fn create_href(&self, title: &str) -> Option<String>;
    /// The provenance line of an included page, in the language: "From ‘Glossary’". Plain text.
    fn transclusion_label(&self, title: &str) -> String;
    /// The sentence for an embed that was not included, in the language. Plain text.
    fn transclusion_notice(&self, refusal: &TransclusionRefusal) -> String;

    // ---- attachments (RFC 011 D-3). Every answer below defaults to *none*: a surface that gives no address for a file leaves an image
    // embed as the ordinary span it was before attachments were served.

    /// Does this presentation write the addresses of attachments? A page that does is **cached under what moderation hid when it was
    /// written** (a hide or an unhide is the next view's tombstone or image), and its address is part of [`Presentation::key`].
    fn shows_attachments(&self) -> bool {
        false
    }
    /// The address an image is loaded from: the file `attachments/{rel}` on the content origin. `None` leaves the embed as it was.
    /// A restricted wiki's address carries a signature (RFC 011 D-4: this is where it is put), and such a presentation says so in
    /// [`Presentation::keeps_pages`] and in its [`Presentation::key`].
    fn attachment_src(&self, _rel: &str) -> Option<String> {
        None
    }
    /// Is this presentation one that **cannot write an address** for any file of the wiki (a restricted wiki on a server with no
    /// content-address key, RFC 011 D-4)? An embed of a file that is there is then the note [`EmbedNote::Unavailable`], **never an
    /// unsigned address** that the content origin would refuse. Part of [`Presentation::key`].
    fn attachments_withheld(&self) -> bool {
        false
    }
    /// May the page **just written** with this presentation be kept (in the derived store, or held for a permalink)? Asked after the page
    /// was written. **No** for a page that carries addresses good only for a while (RFC 011 D-4: a signed address): the next view
    /// writes it again, and a row kept would show the next reader an address that is over. A page that carries none (no image) is the same
    /// page either way and is kept. A presentation whose pages are of that kind also differs in its [`Presentation::key`], so it reads no
    /// row that another kind wrote.
    fn keeps_pages(&self) -> bool {
        true
    }
    /// The address of the page about the file `attachments/{rel}` (its licence and attribution), where a reader is led from the image;
    /// `None` when there is no such page to lead to.
    fn attachment_page(&self, _rel: &str) -> Option<String> {
        None
    }
    /// The words in place of an image that is not shown, in the language. Plain text.
    fn embed_note(&self, _note: EmbedNote) -> String {
        String::new()
    }
    /// The tombstone in place of an image that moderation hid: what is hidden, why, by which role and when, **never a name** and never
    /// the note. Plain text.
    fn hidden_embed(&self, _mark: &Mark) -> String {
        String::new()
    }
}

/// Decides what an embed of the attachment at a repository path is (`attachments/…`), from what is known of the file and never from its
/// bytes.
pub(super) type EmbedDecider<'a> = &'a dyn Fn(&str) -> Result<EmbedState, ReadError>;

/// Reads the source of a page for an inclusion: `Ok(None)` when the source is not what a page is (the embed
/// then stays a link), an error when prikk could not be asked (the page being rendered is then not kept).
pub(super) type BodyReader<'a> = &'a dyn Fn(&IndexEntry) -> Result<Option<String>, ReadError>;

/// The links of one page, resolved against one tip's index.
pub(super) struct PageLinks<'a> {
    index: &'a TitleIndex,
    presentation: &'a dyn Presentation,
    from_path: &'a str,
    body_of: BodyReader<'a>,
    /// What an image embed is, when the surface writes attachments' addresses and the caller can decide (RFC 011 D-3).
    embeds: Option<EmbedDecider<'a>>,
    seen: RefCell<Seen>,
    bodies: RefCell<HashMap<String, Option<String>>>,
    failure: RefCell<Option<ReadError>>,
    /// A note was written that a later view will not write: the page is not kept.
    provisional: Cell<bool>,
}

#[derive(Default)]
struct Seen {
    resolved: BTreeSet<(String, String)>,
    dangling: BTreeSet<String>,
    ambiguous: BTreeMap<String, Vec<String>>,
    interwiki: BTreeSet<String>,
}

impl<'a> PageLinks<'a> {
    pub(super) fn new(
        index: &'a TitleIndex,
        presentation: &'a dyn Presentation,
        from_path: &'a str,
        body_of: BodyReader<'a>,
    ) -> Self {
        PageLinks {
            index,
            presentation,
            from_path,
            body_of,
            embeds: None,
            seen: RefCell::new(Seen::default()),
            bodies: RefCell::new(HashMap::new()),
            failure: RefCell::new(None),
            provisional: Cell::new(false),
        }
    }

    /// Decide the page's image embeds with `decider`.
    pub(super) fn with_embeds(mut self, decider: Option<EmbedDecider<'a>>) -> Self {
        self.embeds = decider;
        self
    }

    /// Did the render write a note that the next view of the same page will not (an embed whose file was not checked yet, or an older
    /// version that the index could not decide for)? **Such a page is not kept**: a derived row is of what was known.
    pub(super) fn is_provisional(&self) -> bool {
        self.provisional.get()
    }

    /// What the image embed of the attachment `rel` becomes; `None` leaves the embed to the ordinary resolution.
    fn embed(&self, rel: &str) -> Option<Embed> {
        let decide = self.embeds?;
        // No address is the note's case only for a presentation that says it cannot write one; any other that has none leaves the embed.
        let src = match self.presentation.attachment_src(rel) {
            Some(src) => Some(src),
            None if self.presentation.attachments_withheld() => None,
            None => return None,
        };
        let path = attachment_path(rel)?;
        let page = self.presentation.attachment_page(rel);
        let note = |kind, text, page| Embed::Note { kind, text, page };
        match decide(&path) {
            Ok(EmbedState::Shown) => Some(match src {
                Some(src) => Embed::Image { src, page },
                None => note(
                    NoteKind::Unavailable,
                    self.presentation.embed_note(EmbedNote::Unavailable),
                    page,
                ),
            }),
            Ok(EmbedState::Hidden(mark)) => Some(note(
                NoteKind::Hidden,
                self.presentation.hidden_embed(&mark),
                page,
            )),
            Ok(EmbedState::NotChecked) => {
                self.provisional.set(true);
                Some(note(
                    NoteKind::NotChecked,
                    self.presentation.embed_note(EmbedNote::NotChecked),
                    page,
                ))
            }
            Ok(EmbedState::Changed { settled }) => {
                if !settled {
                    self.provisional.set(true);
                }
                Some(note(
                    NoteKind::Changed,
                    self.presentation.embed_note(EmbedNote::Changed),
                    page,
                ))
            }
            Ok(EmbedState::Removed) => Some(note(
                NoteKind::Removed,
                self.presentation.embed_note(EmbedNote::Removed),
                None,
            )),
            Ok(EmbedState::Absent) => None,
            Err(e) => {
                self.failure.borrow_mut().get_or_insert(e);
                None
            }
        }
    }

    /// The address of the page about the attachment `rel`, **when the file is there to be about** (RFC 011 D-3): the tip holds it (shown,
    /// hidden, not checked yet: the page says which), or, in an older version, the tip still holds a file that has changed. A file that is
    /// not there, or that has been removed since, has no page to lead to: `None`, and the link is as it was. Asked of a link that is no
    /// image (an image is [`PageLinks::embed`]'s), and only when the surface writes attachments' addresses.
    fn attachment_page_of(&self, rel: &str) -> Option<String> {
        let decide = self.embeds?;
        let page = self.presentation.attachment_page(rel)?;
        let path = attachment_path(rel)?;
        match decide(&path) {
            Ok(EmbedState::Absent | EmbedState::Removed) => None,
            Ok(_) => Some(page),
            Err(e) => {
                self.failure.borrow_mut().get_or_insert(e);
                None
            }
        }
    }

    /// The first failure to read an included page, if any: a page that was rendered around it is not a page
    /// to keep.
    pub(super) fn take_failure(&self) -> Option<ReadError> {
        self.failure.borrow_mut().take()
    }

    /// The links seen, sorted, with the paths of the pages included.
    pub(super) fn into_links(self, transcluded: Vec<String>) -> DerivedLinks {
        let seen = self.seen.into_inner();
        let mut transcluded = transcluded;
        transcluded.sort();
        transcluded.dedup();
        DerivedLinks {
            resolved: seen.resolved.into_iter().collect(),
            dangling: seen.dangling.into_iter().collect(),
            ambiguous: seen.ambiguous.into_iter().collect(),
            interwiki: seen.interwiki.into_iter().collect(),
            transcluded,
        }
    }

    fn page_link(&self, entry: &IndexEntry) -> LinkHref {
        LinkHref::Page {
            href: self.presentation.page_href(&entry.title),
            title: Some(entry.title.clone()),
        }
    }

    /// The body of an included page, read once per render.
    fn body(&self, entry: &IndexEntry) -> Option<String> {
        if let Some(known) = self.bodies.borrow().get(&entry.path) {
            return known.clone();
        }
        let body = match (self.body_of)(entry) {
            Ok(text) => text.and_then(|t| Page::parse(&t).ok()).map(|p| p.body),
            Err(e) => {
                self.failure.borrow_mut().get_or_insert(e);
                None
            }
        };
        self.bodies
            .borrow_mut()
            .insert(entry.path.clone(), body.clone());
        body
    }
}

impl RenderLinks for PageLinks<'_> {
    fn link(&self, link: &Link) -> LinkHref {
        let target = nfc_trim(&link.target);
        let resolution = self.index.resolve(&target, Some(self.from_path));
        let mut seen = self.seen.borrow_mut();
        match resolution.via {
            Via::Interwiki => {
                seen.interwiki.insert(target);
                LinkHref::External(resolution.url.unwrap_or_default())
            }
            Via::Dangling | Via::SamePage => {
                // A file named in an embed is not a page that is missing: no invitation to create it.
                let file = link.embed
                    && target.rsplit('.').next().is_some_and(|e| {
                        IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str())
                    });
                if file {
                    return match self.embed(&target) {
                        Some(embed) => LinkHref::Embed(embed),
                        None => LinkHref::Missing { href: None },
                    };
                }
                // A link to a file that is no image leads to the page about it, never to its bytes (RFC 011 D-3): a download is one
                // deliberate step. A name no file has is the missing page it always was.
                if let Some(page) = self.attachment_page_of(&target) {
                    return LinkHref::Page {
                        href: page,
                        title: None,
                    };
                }
                let href = self.presentation.create_href(&target);
                seen.dangling.insert(target);
                LinkHref::Missing { href }
            }
            Via::Ambiguous => {
                // The first candidate, as the profile says, and the ambiguity reported, never hidden.
                seen.ambiguous.insert(target, resolution.candidates.clone());
                match resolution.path.as_deref().and_then(|p| self.index.entry(p)) {
                    Some(entry) => self.page_link(entry),
                    None => LinkHref::Missing { href: None },
                }
            }
            _ => match resolution.path.as_deref().and_then(|p| self.index.entry(p)) {
                Some(entry) => {
                    seen.resolved.insert((target, entry.path.clone()));
                    self.page_link(entry)
                }
                None => LinkHref::Missing { href: None },
            },
        }
    }

    /// A Markdown image whose `src` is a relative path that leads to a file under `attachments/` (from this page's own directory).
    fn image(&self, src: &str) -> Option<Embed> {
        self.embed(&relative_attachment(self.from_path, src)?)
    }

    /// A Markdown link whose destination is a relative path that leads to a file under `attachments/`: the page about it.
    fn attachment_link(&self, dest: &str) -> Option<String> {
        self.attachment_page_of(&relative_attachment(self.from_path, dest)?)
    }

    fn transclusion(&self, link: &Link) -> Option<Transclusion> {
        // Only a title that leads to a page is a transclusion; redirects are followed. A title that does not
        // lead to one stays the link, whose rendering records why.
        let Lookup::Found(Found { entry, .. }) = self.index.lookup(&link.target) else {
            return None;
        };
        if entry.problem.is_some() {
            return None;
        }
        Some(Transclusion {
            href: self.presentation.page_href(&entry.title),
            label: self.presentation.transclusion_label(&entry.title),
            title: entry.title,
            path: entry.path,
        })
    }

    /// Asked for only when the page is going to be included: this is the call to prikk.
    fn transclusion_body(&self, page: &Transclusion) -> Option<String> {
        self.body(self.index.entry(&page.path)?)
    }

    fn transclusion_notice(&self, refusal: &TransclusionRefusal) -> String {
        self.presentation.transclusion_notice(refusal)
    }
}

/// The path below `attachments/` that the relative address `src`, written in the page at `from`, leads to; `None` when it does not lead
/// to a file there (it has a scheme, a query or a fragment, or leaves the repository, or goes elsewhere). Percent-escapes are read as an
/// address reads them.
pub(super) fn relative_attachment(from: &str, src: &str) -> Option<String> {
    if src.is_empty()
        || src.starts_with(['/', '\\'])
        || src.contains(['?', '#', '\\'])
        || src.chars().any(char::is_control)
    {
        return None;
    }
    // A scheme (`https:`, `data:`) is not a relative address.
    if src
        .split('/')
        .next()
        .is_some_and(|first| first.contains(':'))
    {
        return None;
    }
    let src = percent_decoded(src)?;
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for component in src.split('/') {
        match component {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    let mut parts = parts.into_iter();
    (parts.next() == Some(ATTACHMENTS_DIR)).then(|| parts.collect::<Vec<_>>().join("/"))
}

/// `text` with its `%XX` escapes read; `None` when one is not two hex digits or the bytes are not UTF-8.
fn percent_decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        if b == b'%' {
            let hi = bytes.get(i + 1).and_then(|h| (*h as char).to_digit(16))?;
            let lo = bytes.get(i + 2).and_then(|l| (*l as char).to_digit(16))?;
            out.push(u8::try_from(hi * 16 + lo).ok()?);
            i += 3;
        } else {
            out.push(b);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests;
