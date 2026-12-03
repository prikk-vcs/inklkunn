#![allow(clippy::expect_used, clippy::unwrap_used)]
//! Part (B): a BookStack export, converted by wiki-commons (level 2, no history), comes in as a second new wiki: pages and attachments in
//! **one change**, each attachment's sidecar kept as it is (RFC 007 D-1, D-2, D-4; acceptance criterion 2).
//!
//! **Neither converter writes a licence in an attachment's sidecar** (the fixtures' README), so the sidecars' licences are shown by the
//! hand-written bundle of per-file licences, imported as a third wiki. That is said in the transcript.

use super::*;

impl Proof {
    pub(super) fn a_bookstack_export_comes_in(&mut self) {
        self.t.part("(B) a BookStack export, converted by wiki-commons (level 2, no history), comes in as a second NEW wiki: pages and attachments in one change (RFC 007 D-2, D-4; criterion 2)");
        let bundle = fixture("bookstack/bundle");
        let (status, out, err) = self.import(
            "allotment",
            "Allotment Handbook",
            &bundle,
            &["--bundle-license", "CC-BY-SA-4.0"],
        );
        self.t.did("the operator imports the BookStack bundle as `allotment`, declaring the licence (the converter wrote none), with the server running");
        self.t.saw(
            status == 0
                && out.contains("fidelity found:    pages and attachments (no revision that can be replayed)")
                && out.contains("to come in: 5 page(s), 2 attachment(s) with 2 sidecar(s)")
                && out.contains("history:         0 revision(s), one block each, after a first change of the files that have none"),
            "the plan says: level 2, five pages and two attachments with their sidecars, no revision to replay; the run did it in a first change",
            &format!("{out}{err}"),
        );
        let blocks = self.blocks_of("allotment");
        self.t.saw(
            blocks.len() == 2,
            "the wiki has two blocks: its creation and the one change that holds everything the bundle had",
            &format!("{blocks:?}"),
        );
        let changes = self.anonymous.get("/allotment/-/changes");
        let said = plain(main_of(&changes));
        self.t.saw(
            said.contains("Import 5 page(s) and 4 other file(s) with no history")
                && said.contains("Imported from Allotment Handbook on ")
                && said.contains("The license was declared by the importing admin; the bundle declared none."),
            "recent changes names that change (5 pages and 4 other files: the two attachments and their two sidecars) and carries the notice",
            &said,
        );
        for (path, what) in [
            (
                "/allotment/Allotment%20Handbook/Sowing/Seed%20trays",
                "a Markdown page in a chapter of a book",
            ),
            ("/allotment/Calendar", "the HTML page, kept as HTML"),
            ("/allotment/Index", "the first page of the book"),
        ] {
            let page = self.anonymous.get(path);
            self.t.saw(
                page.status == 200 && page.body.contains("License: CC-BY-SA-4.0"),
                &format!("{what} is served under the wiki's licence"),
                &page.body,
            );
        }
        let seed = self.anonymous.get("/allotment/Seed%20trays");
        let calendar = self.anonymous.get("/allotment/Calendar");
        self.t.saw(
            plain(main_of(&seed)).contains("Fill the tray, press the seed in")
                && plain(main_of(&calendar)).contains("Sow peas first.")
                && seed.body.contains("href=\"/allotment/Calendar\""),
            "the pages read as the book wrote them, and a link inside the book resolves",
            &plain(main_of(&seed)),
        );

        // RFC 011 (0.6.0), acceptance criterion 1: the page shows its image, served from the content origin, inline, as the PNG it is,
        // and the application's policy allows exactly that. The image is the converter's `![tray](../../../attachments/tray.png)`.
        let content = format!("localhost:{}", self.running.content_port);
        let src = format!("http://{content}/allotment/-/file/tray.png");
        self.t.saw(
            seed.body.contains(&format!("<img class=\"wikilink-embed\" src=\"{src}\" alt=\"tray\">")),
            "the page's image is an <img> whose address is the file on the content origin (a Markdown image whose path climbs out of the book's folders to `attachments/`)",
            &plain(main_of(&seed)),
        );
        self.t.saw(
            seed.head.to_ascii_lowercase().contains(&format!(
                "img-src 'self' http://{content}; form-action 'self'"
            )),
            "the page's policy is the old one with the content origin added to `img-src`",
            &seed.head,
        );
        let tray = std::fs::read(bundle.join("attachments/tray.png")).unwrap();
        let on_content = |path: &str| {
            wire(
                self.running.port,
                "GET",
                path,
                &[("Host".to_owned(), content.clone())],
                b"",
            )
        };
        let image = on_content("/allotment/-/file/tray.png");
        let head = image.head.to_ascii_lowercase();
        self.t.saw(
            image.status == 200
                && head.contains("content-type: image/png")
                && head.contains(&format!("content-length: {}", tray.len()))
                && head.contains("x-content-type-options: nosniff")
                && head.contains("cache-control: private, no-cache")
                && head.contains("sandbox")
                && !head.contains("content-disposition"),
            "the image is served from the content origin, inline, as the converter's PNG (its length), sandboxed and not to be sniffed, and a browser asks again each time",
            &image.head,
        );
        let notes = on_content("/allotment/-/file/notes.txt");
        self.t.saw(
            notes.status == 200
                && notes
                    .head
                    .to_ascii_lowercase()
                    .contains("content-type: application/octet-stream")
                && notes
                    .head
                    .to_ascii_lowercase()
                    .contains("content-disposition: attachment"),
            "the text attachment is a download, never shown",
            &notes.head,
        );
        let on_app = self.anonymous.get("/allotment/-/file/tray.png");
        self.t.saw(
            on_app.status == 404 && !on_app.head.to_ascii_lowercase().contains("image/png"),
            "the application origin serves none of the wiki's file bytes",
            &on_app.head,
        );
        let missing = on_content("/allotment/-/file/nothing.png");
        self.t.saw(
            missing.status == 404,
            "a file that is not there is the plain not-found",
            &missing.head,
        );

        // The attachments and their sidecars, kept as they are.
        let export = self.export("allotment", "export-allotment");
        self.t
            .did("the operator exports it: the attachments and their sidecars are in the bundle");
        for rel in [
            "attachments/tray.png",
            "attachments/tray.png.meta.yaml",
            "attachments/notes.txt",
            "attachments/notes.txt.meta.yaml",
            "pages/Allotment Handbook/Sowing/Seed trays.md",
            "pages/Allotment Handbook/Sowing/Calendar.md",
        ] {
            let given = std::fs::read(bundle.join(rel)).unwrap();
            let kept = std::fs::read(export.join(rel)).unwrap();
            self.t.saw(
                given == kept,
                &format!("{rel}: the exported file is the converter's file, byte for byte"),
                &String::from_utf8_lossy(&kept),
            );
        }
        let sidecar =
            std::fs::read_to_string(export.join("attachments/tray.png.meta.yaml")).unwrap();
        self.t.saw(
            !sidecar.contains("license"),
            "the BookStack converter wrote no licence in the sidecar, and the import did not write one: a licence is never invented, the attachment is the wiki's",
            &sidecar,
        );
        let manifest = std::fs::read_to_string(export.join("wiki-bundle.yaml")).unwrap();
        self.t.saw(
            manifest.contains("license: CC-BY-SA-4.0") && manifest.contains("history: true"),
            "the export of the new wiki declares the licence the admin gave it",
            &manifest,
        );

        // Per-file licences: the hand-written bundle, because no converter writes one.
        let orchard = fixture("sidecars/bundle");
        let (status, out, err) = self.import("orchard", "Orchard Plans", &orchard, &[]);
        self.t.did("the operator imports the hand-written bundle of per-file licences as `orchard`: the converters write none, the README says so");
        self.t.saw(
            status == 0
                && out.contains("attachment licences (each in its sidecar, kept as it is): CC-BY-4.0 (1), CC0-1.0 (1)")
                && out.contains("licence of the wiki: CC-BY-SA-4.0 (the bundle's own"),
            "the plan lists the licence of each attachment as its sidecar says it, and the wiki takes the bundle's own licence (no declaration needed)",
            &format!("{out}{err}"),
        );
        let orchard_export = self.export("orchard", "export-orchard");
        for (rel, licence) in [
            ("attachments/plan.svg.meta.yaml", "license: CC0-1.0"),
            ("attachments/notes.txt.meta.yaml", "license: CC-BY-4.0"),
        ] {
            let kept = std::fs::read_to_string(orchard_export.join(rel)).unwrap();
            self.t.saw(
                kept.contains(licence)
                    && kept.as_bytes() == std::fs::read(orchard.join(rel)).unwrap().as_slice(),
                &format!("{rel} still says `{licence}`: the licence is neither rewritten nor dropped, in a wiki of CC-BY-SA-4.0"),
                &kept,
            );
        }
        let changes = self.anonymous.get("/orchard/-/changes");
        let said = plain(main_of(&changes));
        self.t.saw(
            said.contains("Import 1 page(s) and 4 other file(s) with no history")
                && !said.contains("The license was declared by the importing admin"),
            "one change, and the notice does not say the licence was the admin's word: the bundle declared it",
            &said,
        );

        // What a reader can do with an attachment in this build (0.6.0, RFC 011 A-T1, A-T2): fetch it from the content origin (above); the
        // page about it and its licence come with A-T4, and the application origin's own paths still serve none of its bytes.
        let tray = self.anonymous.get("/allotment/attachments/tray.png");
        let raw = self.anonymous.get("/allotment/-/raw/attachments/tray.png");
        self.t.saw(
            tray.status == 404 && raw.status == 404,
            "the application origin's own paths for an attachment (`/allotment/attachments/tray.png`, `/allotment/-/raw/attachments/tray.png`) are not found: the bytes are on the content origin only",
            &format!("{} {}", tray.status, raw.status),
        );
        self.an_image_is_taken_down_one_file_at_a_time();
    }

    /// RFC 011 (0.6.0), D-5 and D-6; acceptance criteria 5, 6 and 8, **on the import's single change** (one change holds every page and
    /// both files, so a hide of the change could never reach the image while a page is current): the page about the image and the licence it
    /// leads to, one image hidden through its form while every imported page is current, the `410`, the tombstone in the page and on the
    /// page about the image, the export that leaves it and its sidecar out and says so, the unhide, and a proposal that removes the image
    /// and its sidecar (naming the page that shows it), accepted, after which the file is simply not there.
    fn an_image_is_taken_down_one_file_at_a_time(&mut self) {
        let content = format!("localhost:{}", self.running.content_port);
        let on_content = |path: &str| {
            wire(
                self.running.port,
                "GET",
                path,
                &[("Host".to_owned(), content.clone())],
                b"",
            )
        };
        let mut allie = self.join_in("allotment", "allie", "Allie Maintainer", Role::Maintainer);
        self.t
            .did("Allie, a maintainer of `allotment`, comes by invitation and signs in");

        // Criterion 6: the page about the image, and what an image leads to.
        let page = self.anonymous.get("/allotment/-/attachment/tray.png");
        let said = plain(main_of(&page));
        self.t.saw(
            page.status == 200
                && said.contains("File tray.png")
                && said.contains("Name: tray.png")
                && said.contains("Size: 69 bytes")
                && said.contains("Type: image/png")
                && said.contains("No license is recorded for this file. The wiki's license applies: CC-BY-SA-4.0")
                && said.contains("Latest change to this file")
                && page.body.contains(&format!(
                    "<img src=\"http://{content}/allotment/-/file/tray.png\" alt=\"Preview of tray.png\">"
                )),
            "the page about the image says its name, size and type, shows it from the content origin, says the licence it is under (the converter wrote none in the sidecar, so the wiki's), and links the change that last wrote it",
            &said,
        );
        self.t.saw(
            !said.contains("Hide this file") && !said.contains("Propose removing this file"),
            "a reader is offered no way to take it down",
            &said,
        );
        let seed = self.anonymous.get("/allotment/Seed%20trays");
        self.t.saw(
            seed.body.contains("href=\"/allotment/-/attachment/tray.png\"")
                && seed.body.contains("href=\"/allotment/-/attachment/notes.txt\""),
            "in the page, the image leads to the page about it, and so does the link to the notes file, which no longer leads to the bytes",
            &seed.body,
        );
        let notes = self.anonymous.get("/allotment/-/attachment/notes.txt");
        let said = plain(main_of(&notes));
        self.t.saw(
            notes.status == 200
                && said.contains("Type: text/plain")
                && said.contains("This file is not shown in the wiki. Download it to open it.")
                && notes.body.contains(&format!(
                    "<a href=\"http://{content}/allotment/-/file/notes.txt\">Download notes.txt</a>"
                )),
            "a text file is a download, one deliberate step from its page",
            &said,
        );
        let moderator = allie.browser.get("/allotment/-/attachment/tray.png");
        self.t.saw(
            moderator.body.contains("href=\"/allotment/-/attachment-hide/tray.png\">Hide this file</a>")
                && moderator.body.contains(
                    "href=\"/allotment/-/attachment-remove/tray.png\">Propose removing this file</a>",
                ),
            "the maintainer is offered the two ways down",
            &plain(main_of(&moderator)),
        );

        // Criterion 5: one image hidden while every page is current.
        let before = self.blocks_of("allotment");
        let pages = [
            "/allotment/Allotment%20Handbook/Sowing/Seed%20trays",
            "/allotment/Calendar",
            "/allotment/Index",
        ];
        let texts_before: [String; 3] = pages.map(|path| plain(main_of(&self.anonymous.get(path))));
        let form_page = allie.browser.get("/allotment/-/attachment-hide/tray.png");
        let mut form = form_to(&form_page, "/allotment/-/attachment-hide/tray.png");
        let category = form
            .choices
            .iter()
            .find(|c| c.0 == "category")
            .map(|c| c.1.clone())
            .expect("a category");
        form.check("category", &category);
        let hid = allie.browser.submit(&form, None);
        self.t.did("Allie hides the image through the form that says to hide this file, while every page of the import is current");
        self.t.saw(
            hid.status == 200 && self.blocks_of("allotment") == before,
            "the act is recorded and no change is made to the history: a hide moves no tip",
            &hid.body,
        );
        let gone = on_content("/allotment/-/file/tray.png");
        self.t.saw(
            gone.status == 410
                && gone.body == "This file is hidden by moderation."
                && !gone.head.to_ascii_lowercase().contains("image/png"),
            "the file is `410 Gone` on the content origin with its sentence, and none of its bytes",
            &format!("{}\n{}", gone.head, gone.body),
        );
        let still: [String; 3] = pages.map(|path| plain(main_of(&self.anonymous.get(path))));
        self.t.saw(
            still[0].contains("Fill the tray, press the seed in")
                && still[0].contains("A file is hidden by moderation.")
                && !seed_has_image(&self.anonymous.get(pages[0]).body)
                && still[1] == texts_before[1]
                && still[2] == texts_before[2],
            "every page of the import is still served as it was, and the page that showed the image says in its place that the file is hidden",
            &still[0],
        );
        let notes = on_content("/allotment/-/file/notes.txt");
        self.t.saw(
            notes.status == 200,
            "the other file of the same change is served",
            &notes.head,
        );
        let tomb = self.anonymous.get("/allotment/-/attachment/tray.png");
        let said = plain(main_of(&tomb));
        self.t.saw(
            tomb.status == 200
                && said.contains("This file is hidden by moderation.")
                && !said.contains("Size:")
                && !tomb.body.contains("attachment-preview"),
            "the page about the image is its tombstone, with no size and no preview",
            &said,
        );
        let log = allie.browser.get("/allotment/-/moderation");
        self.t.saw(
            plain(main_of(&log)).contains("The file tray.png")
                && !log.body.contains("page-revision"),
            "the moderation log says the file, never the record's kind",
            &plain(main_of(&log)),
        );

        // Criterion 8: the export leaves the hidden file and its sidecar out, and says so.
        let hidden_export = self.export("allotment", "export-allotment-hidden");
        let manifest = std::fs::read_to_string(hidden_export.join("wiki-bundle.yaml")).unwrap();
        self.t
            .did("the operator exports the wiki while the image is hidden");
        self.t.saw(
            !hidden_export.join("attachments/tray.png").exists()
                && !hidden_export.join("attachments/tray.png.meta.yaml").exists()
                && hidden_export.join("attachments/notes.txt").exists()
                && manifest.contains("    files:\n      - reason: ")
                && manifest.contains("        count: 2\n")
                && !manifest.contains("tray.png"),
            "the bundle holds neither the image nor its sidecar, holds the other file, and the manifest counts the two it left out and names neither",
            &manifest,
        );

        // The unhide brings it back.
        let log = allie.browser.get("/allotment/-/moderation");
        let restore = forms_of(&log.body)
            .into_iter()
            .find(|f| f.action == "/allotment/-/moderate/unhide")
            .expect("a restore form");
        let restored = allie.browser.submit(&restore, None);
        self.t.did("Allie restores it from the log");
        let back = on_content("/allotment/-/file/tray.png");
        let seed = self.anonymous.get(pages[0]);
        self.t.saw(
            restored.status == 303
                && back.status == 200
                && seed_has_image(&seed.body)
                && forms_of(&allie.browser.get("/allotment/-/moderation").body)
                    .iter()
                    .all(|f| f.action != "/allotment/-/moderate/unhide"),
            "one restore takes back the image and its sidecar: the file is served, the page shows it again, and nothing is left to restore",
            &seed.body,
        );

        // The way down that is a proposal: reviewed and accepted under the rules in force, the file is not at the tip.
        let form_page = allie.browser.get("/allotment/-/attachment-remove/tray.png");
        let said = plain(main_of(&form_page));
        self.t.saw(
            form_page.status == 200
                && said.contains("Pages that currently show or link to this file:")
                && form_page
                    .body
                    .contains("<a href=\"/allotment/Seed%20trays\">Seed trays</a>"),
            "the form that proposes removing the image names the page that shows it",
            &said,
        );
        let form = form_to(&form_page, "/allotment/-/attachment-remove/tray.png");
        let sent = allie.browser.submit(&form, None);
        let id = proposal_id(&sent.location());
        self.t
            .did("Allie sends the proposal that removes the image and its sidecar");
        let proposal = allie.browser.get(&proposal_path("allotment", &id));
        let said = plain(main_of(&proposal));
        self.t.saw(
            sent.status == 303
                && said.contains("Removes the file tray.png and its license information.")
                && said.contains("Pages that currently show or link to this file:")
                && proposal.body.contains("<a href=\"/allotment/Seed%20trays\">Seed trays</a>"),
            "the proposal's page says what it removes and names the page that would be left without its image",
            &said,
        );
        let blocks = self.blocks_of("allotment").len();
        let accepted = accept_in("allotment", &mut allie, &id);
        self.t.saw(
            accepted.status == 200
                && accepted.body.contains("Signed into the history")
                && self.blocks_of("allotment").len() == blocks + 1,
            "accepted at the rung the policy names, it is one block more",
            &accepted.body,
        );
        let gone = on_content("/allotment/-/file/tray.png");
        let page = self.anonymous.get("/allotment/-/attachment/tray.png");
        let side = on_content("/allotment/-/file/tray.png.meta.yaml");
        self.t.saw(
            gone.status == 404 && page.status == 404 && side.status == 404,
            "the file is simply not there: no bytes, no page about it, and no sidecar",
            &format!("{} {} {}", gone.status, page.status, side.status),
        );
        let removed_export = self.export("allotment", "export-allotment-removed");
        let manifest = std::fs::read_to_string(removed_export.join("wiki-bundle.yaml")).unwrap();
        self.t.saw(
            !removed_export.join("attachments/tray.png").exists()
                && !removed_export.join("attachments/tray.png.meta.yaml").exists()
                && removed_export.join("attachments/notes.txt").exists()
                && !manifest.contains("tray.png"),
            "the export of the wiki without it holds neither file and says nothing of them: a removal is not a hide",
            &manifest,
        );

        // Refused: a sidecar alone, and a write under `attachments/` (the API's proposals are the same rules).
        let token = self.token("allie", Scope::Propose);
        let info = api(
            &self.running,
            "GET",
            "/allotment/-/api/v1/raw/Index",
            None,
            None,
            None,
        );
        let tip = format!("\"{}\"", json_field(&info.body, "state_id").expect("a tip"));
        for (what, files) in [
            (
                "a sidecar alone",
                "{\"path\":\"attachments/notes.txt.meta.yaml\",\"text\":null}",
            ),
            (
                "a write under attachments/",
                "{\"path\":\"attachments/new.png\",\"text\":\"x\"}",
            ),
        ] {
            let body = format!(
                "{{\"summary\":{},\"submit\":true,\"files\":[{files}]}}",
                json_quote("Not a thing a proposal may do")
            );
            // N-7: a write under `attachments/` has its own word; the other cases have no API word of their own yet.
            let reason = if what == "a write under attachments/" {
                "attachment-write"
            } else {
                "path-outside-pages"
            };
            let refused = api(
                &self.running,
                "POST",
                "/allotment/-/api/v1/proposals",
                Some(&token),
                Some(&tip),
                Some(&body),
            );
            self.t.saw(
                refused.status == 422 && refused.body.contains(reason),
                &format!("a proposal that is {what} is refused by name, and nothing is written"),
                &format!("{}\n{}", refused.head, refused.body),
            );
        }
        self.t.saw(
            self.blocks_of("allotment").len() == blocks + 1,
            "nothing was written by the refusals",
            &format!("{:?}", self.blocks_of("allotment")),
        );
    }
}

/// Does the page draw the image of `tray.png` as an `<img>`?
fn seed_has_image(body: &str) -> bool {
    body.contains("/allotment/-/file/tray.png\"")
}
