//! The destinations of a body's **Markdown** links and images (`[text](dest)`, `![alt](dest)`), as the renderer's own parser finds them
//! (so code, and what is not a link, never count): what a reader of the files a page names (RFC 011 D-6; the link graph's backlinks to an
//! attachment) asks. The wiki's own links (`[[Page]]`, `![[file.png]]`) are [`mod@crate::scan`]'s.

use pulldown_cmark::{Event, Parser, Tag};

use crate::structure::options;

/// One Markdown link or image of a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    /// The destination as the parser reads it (escapes of the Markdown syntax resolved, percent-escapes of an address not).
    pub dest: String,
    /// It is an image (`![alt](dest)`), not a link.
    pub image: bool,
    /// 1-based line of the **body** the construct starts on.
    pub line: usize,
}

/// The Markdown links and images of `body`, in order, at most `limit`. An autolink (`<https://…>`) is a link like another.
#[must_use]
pub fn destinations(body: &str, limit: usize) -> Vec<Destination> {
    let mut found = Vec::new();
    for (event, range) in Parser::new_ext(body, options()).into_offset_iter() {
        let (dest, image) = match event {
            Event::Start(Tag::Link { dest_url, .. }) => (dest_url, false),
            Event::Start(Tag::Image { dest_url, .. }) => (dest_url, true),
            _ => continue,
        };
        if found.len() >= limit {
            break;
        }
        let line = 1 + body
            .get(..range.start)
            .map_or(0, |before| before.bytes().filter(|b| *b == b'\n').count());
        found.push(Destination {
            dest: dest.into_string(),
            image,
            line,
        });
    }
    found
}

#[cfg(test)]
mod tests;
