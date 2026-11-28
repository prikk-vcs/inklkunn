//! An image the caller has decided (RFC 011 D-3, A-T2): shown under a link to its page, or a note in its place,
//! for a wiki embed and for a Markdown image alike. The renderer writes what it is told and decides nothing
//! about the file.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::cell::RefCell;

use inklkunn_markup::scan::Link;
use inklkunn_markup::{Embed, LinkHref, NoteKind, RenderLinks, render_html};

/// Decides by the name: `ok.png` is shown (with a page), `plain.png` is shown with no page, `hidden.png`,
/// `pending.png`, `changed.png` and `removed.png` are the notes, `bad.png` has an address a page may not carry,
/// `evil.png` has a note whose words are markup.
struct Decides {
    asked: RefCell<Vec<String>>,
}

impl Decides {
    fn new() -> Self {
        Decides {
            asked: RefCell::new(Vec::new()),
        }
    }

    fn embed(&self, name: &str) -> Option<Embed> {
        self.asked.borrow_mut().push(name.to_owned());
        let page = Some(format!("/w/-/attachment/{name}"));
        let note = |kind, text: &str, page| Embed::Note {
            kind,
            text: text.to_owned(),
            page,
        };
        Some(match name.rsplit('/').next().unwrap_or(name) {
            "ok.png" => Embed::Image {
                src: format!("https://files.example/w/-/file/{name}"),
                page,
            },
            "plain.png" => Embed::Image {
                src: format!("https://files.example/w/-/file/{name}"),
                page: None,
            },
            "hidden.png" => note(NoteKind::Hidden, "Hidden by moderation", None),
            "pending.png" => note(NoteKind::NotChecked, "Not checked yet", None),
            "changed.png" => note(NoteKind::Changed, "Changed since", page),
            "removed.png" => note(NoteKind::Removed, "Removed since", None),
            "evil.png" => note(NoteKind::Hidden, "<script>alert(1)</script>", None),
            "bad.png" => Embed::Image {
                src: "javascript:alert(1)".to_owned(),
                page: None,
            },
            _ => return None,
        })
    }
}

impl RenderLinks for Decides {
    fn link(&self, link: &Link) -> LinkHref {
        match self.embed(&link.target) {
            Some(embed) => LinkHref::Embed(embed),
            None => LinkHref::Missing { href: None },
        }
    }

    fn image(&self, src: &str) -> Option<Embed> {
        self.embed(src)
    }
}

fn html(body: &str) -> String {
    render_html(body, &Decides::new()).unsanitized_html
}

#[test]
fn a_shown_embed_is_an_image_under_the_link_to_its_page() {
    let h = html("![[ok.png|300]]");
    assert!(
        h.contains(
            r#"<span class="embed"><a class="embed-link" href="/w/-/attachment/ok.png"><img class="wikilink-embed" src="https://files.example/w/-/file/ok.png" alt="ok.png" width="300"></a></span>"#
        ),
        "{h}"
    );
}

#[test]
fn a_shown_embed_with_no_page_is_the_bare_image() {
    let h = html("![[plain.png]]");
    assert!(
        h.contains(
            r#"<span class="embed"><img class="wikilink-embed" src="https://files.example/w/-/file/plain.png" alt="plain.png"></span>"#
        ),
        "{h}"
    );
    assert!(!h.contains("embed-link"), "{h}");
}

#[test]
fn each_note_says_its_words_in_its_class() {
    let h = html("![[hidden.png]] ![[pending.png]] ![[changed.png]] ![[removed.png]]");
    assert!(
        h.contains(r#"<span class="embed embed-note embed-note-hidden" data-wiki-target="hidden.png">Hidden by moderation</span>"#),
        "{h}"
    );
    assert!(h.contains(r#"embed-note embed-note-pending" data-wiki-target="pending.png">Not checked yet</span>"#), "{h}");
    assert!(
        h.contains(r#"<a class="embed embed-note embed-note-changed" href="/w/-/attachment/changed.png" data-wiki-target="changed.png">Changed since</a>"#),
        "{h}"
    );
    assert!(
        h.contains(
            r#"embed-note embed-note-removed" data-wiki-target="removed.png">Removed since</span>"#
        ),
        "{h}"
    );
    assert!(!h.contains("<img"), "a note is never an image: {h}");
}

#[test]
fn the_words_of_a_note_are_text_and_an_address_a_page_may_not_carry_is_blocked() {
    let h = html("![[evil.png]]");
    assert!(!h.contains("<script"), "{h}");
    assert!(h.contains("&lt;script&gt;"), "{h}");
    let h = html("![[bad.png]]");
    assert!(!h.contains("javascript:"), "{h}");
    assert!(h.contains("wikilink-blocked"), "{h}");
}

#[test]
fn a_markdown_image_is_decided_the_same_way_and_keeps_its_alt_text() {
    let links = Decides::new();
    let h = render_html(
        "A ![the *tray* `one`](attachments/ok.png) and ![](attachments/hidden.png) and ![x](elsewhere/other.png).",
        &links,
    )
    .unsanitized_html;
    assert!(
        h.contains(r#"<img class="wikilink-embed" src="https://files.example/w/-/file/attachments/ok.png" alt="the tray one">"#),
        "{h}"
    );
    assert!(h.contains("embed-note-hidden"), "{h}");
    // What the caller declines is the parser's own image.
    assert!(
        h.contains(r#"<img src="elsewhere/other.png" alt="x" />"#),
        "{h}"
    );
    assert_eq!(
        links.asked.borrow().as_slice(),
        [
            "attachments/ok.png",
            "attachments/hidden.png",
            "elsewhere/other.png"
        ]
    );
}

#[test]
fn an_included_pages_markdown_images_are_not_decided_with_the_including_pages_paths() {
    struct Includes(RefCell<Vec<String>>);
    impl RenderLinks for Includes {
        fn link(&self, _: &Link) -> LinkHref {
            LinkHref::Missing { href: None }
        }
        fn transclusion(&self, link: &Link) -> Option<inklkunn_markup::Transclusion> {
            Some(inklkunn_markup::Transclusion {
                href: "/w/Inc".to_owned(),
                label: "From".to_owned(),
                title: link.target.clone(),
                path: "pages/Inc.md".to_owned(),
            })
        }
        fn transclusion_body(&self, _: &inklkunn_markup::Transclusion) -> Option<String> {
            Some("![inner](attachments/ok.png)\n".to_owned())
        }
        fn image(&self, src: &str) -> Option<Embed> {
            self.0.borrow_mut().push(src.to_owned());
            None
        }
    }
    let links = Includes(RefCell::new(Vec::new()));
    let rendered = render_html("![[Inc]]\n\n![outer](attachments/o.png)\n", &links);
    assert!(
        rendered.unsanitized_html.contains("inner"),
        "{}",
        rendered.unsanitized_html
    );
    assert_eq!(links.0.borrow().as_slice(), ["attachments/o.png"]);
}

#[test]
fn a_markdown_link_to_a_file_leads_to_the_page_about_it_and_other_links_are_as_the_parser_wrote_them()
 {
    struct Files(RefCell<Vec<String>>);
    impl RenderLinks for Files {
        fn link(&self, _: &Link) -> LinkHref {
            LinkHref::Missing { href: None }
        }
        fn attachment_link(&self, dest: &str) -> Option<String> {
            self.0.borrow_mut().push(dest.to_owned());
            dest.strip_prefix("attachments/")
                .map(|name| format!("/w/-/attachment/{name}"))
        }
        fn transclusion(&self, link: &Link) -> Option<inklkunn_markup::Transclusion> {
            Some(inklkunn_markup::Transclusion {
                href: "/w/Inc".to_owned(),
                label: "From".to_owned(),
                title: link.target.clone(),
                path: "pages/Inc.md".to_owned(),
            })
        }
        fn transclusion_body(&self, _: &inklkunn_markup::Transclusion) -> Option<String> {
            Some("[inner](attachments/inner.pdf)\n".to_owned())
        }
    }
    let links = Files(RefCell::new(Vec::new()));
    let rendered = render_html(
        "See [the plan](attachments/plan.pdf) and [a page](Other) and [out](https://example.org/x).\n\n![[Inc]]\n",
        &links,
    );
    let h = &rendered.unsanitized_html;
    assert!(h.contains(r#"href="/w/-/attachment/plan.pdf""#), "{h}");
    assert!(h.contains(r#"href="Other""#), "{h}");
    assert!(h.contains(r#"href="https://example.org/x""#), "{h}");
    // An included page's links are not decided with the including page's paths, and an external one is not asked at all.
    assert!(h.contains(r#"href="attachments/inner.pdf""#), "{h}");
    assert_eq!(
        links.0.borrow().as_slice(),
        ["attachments/plan.pdf", "Other"]
    );
}
