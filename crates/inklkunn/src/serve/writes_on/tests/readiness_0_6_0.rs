#![allow(clippy::expect_used, clippy::unwrap_used)]
//! R-5 (0.6.0 readiness; the plan's exit criterion 4, bullets 2, 3, 4 and 5 for attachments): **a restricted BookStack wiki on a real prikk,
//! its images through signed addresses, a takedown, a backup through an encryptor and a restore that is served**, in the shape of
//! `readiness_0_5_0.rs` (the same transcript, printed as it goes: `cargo test -p inklkunn --bins readiness_0_6_0 -- --nocapture`).
//!
//! The real server (the binary's `prepare`) over a real prikk, a real key store and a real SQLite store, behind a real socket, with the
//! content origin on its own port. The story, in order:
//!
//! 1. **the deployment**: the operator imports the BookStack fixture as `vault`, a RESTRICTED wiki, while the server runs; an observer and a
//!    maintainer come by invitation and sign in;
//! 2. **signed addresses** (bullet 2): the observer's page of a restricted wiki writes a signed address for its image and for its source;
//!    the image opens through it (`200`, its bytes' length, `private, no-cache`, `304` for a request that has it); the same path with no
//!    signature, with another path's, with another route's, and with an expiry changed is **byte for byte the answer of a wiki that is not
//!    there**; an address that verifies and is over says so (`403`) and one that lies too far ahead is the not-found (both made with the
//!    server's own key, since a real clock cannot be waited on); an address is no credential for anything else (the application origin, the
//!    source route, a session cookie sent to the content origin);
//! 3. **takedown on the restricted wiki** (bullets 3 and 4): the maintainer hides the one file, and the *still valid* signed address is `410`
//!    with none of its bytes, the page and the page about the file show the tombstone, the other file is served; an unhide brings it back; a
//!    proposal that removes the other file is accepted, and its signed address is then the plain not-found;
//! 4. **backup, pipe, restore, served** (bullet 5): with the image hidden again, the backup goes through a stand-in encryptor and a stand-in
//!    decryptor over real pipes (the shape of `restore/tests/pipe.rs`: the spawn gate lets a test of this crate run no `age`) into
//!    `restore` in a fresh directory under the same secret; a second server serves it: the image is still `410` through the address given
//!    before the backup, the removed file is not there, the page shows the tombstone, `prikk verify` is ok on both wikis, and an unhide
//!    by a maintainer who signs in again brings the image back with a signed address that serves its bytes;
//! 5. **a flipped byte** (bullet 6, cheap here): one byte of a repository file of the decrypted archive is flipped; a restore into another
//!    fresh directory is refused naming the file, and the directories are as they were found.
//!
//! **What stands in for nothing:** the accounts are made by the invitation machinery, the hide and the unhide by the moderation forms, the
//! removal by a proposal under the policy's rules, the import, the backup and the restore by the operator's own commands (in this process,
//! as `readiness_0_5_0.rs` runs them). **What stands in for something:** the encryptor and the decryptor are two threads that change
//! every byte (not `age`: the spawn gate, as in `restore/tests/pipe.rs`), and the clock of the expired addresses is the server's own key
//! asked for an address over or too far ahead.
//!
//! Needs prikk and prints `skipping: prikk not on PATH` without it (counted by `EXPECTED_SKIPS`).

use std::io::{Read, Write};

use inklkunn_core::{ContentAddressKey, ContentRoute, content_address_expiry};

use super::readiness_0_5_0::{
    Transcript, accept_in, fixture, join_in, main_of, plain, proposal_path,
};
use super::*;
use crate::{backup, restore};

/// The BookStack bundle's page that shows the image, as a reader asks for it.
const SEED_TRAYS: &str = "/vault/Allotment%20Handbook/Sowing/Seed%20trays";

/// What the stand-in encryptor does to byte number `i` of the stream, and what the decryptor undoes (`restore/tests/pipe.rs` has the same
/// two functions; this crate's tests do not share them).
fn mask(i: u64) -> u8 {
    (i.wrapping_mul(131).wrapping_add(17) % 251) as u8 | 1
}

/// Copy `from` to `to`, byte number `i` as `apply(i, byte)` makes it; what was written is returned.
fn pass(mut from: impl Read, mut to: impl Write, mut apply: impl FnMut(u64, u8) -> u8) -> Vec<u8> {
    let (mut seen, mut buf, mut at) = (Vec::new(), vec![0_u8; 8192], 0_u64);
    loop {
        let n = from.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        let chunk: Vec<u8> = buf
            .iter()
            .take(n)
            .enumerate()
            .map(|(k, b)| apply(at + k as u64, *b))
            .collect();
        to.write_all(&chunk).unwrap();
        seen.extend_from_slice(&chunk);
        at += n as u64;
    }
    seen
}

/// One request to the content origin of `running`, with `extra` headers.
fn on_content_with(running: &Running, path: &str, extra: &[(String, String)]) -> Reply {
    let mut headers = vec![(
        "Host".to_owned(),
        format!("localhost:{}", running.content_port),
    )];
    headers.extend_from_slice(extra);
    wire(running.port, "GET", path, &headers, b"")
}

/// One request to the content origin of `running`, the way a browser makes it for an image: nothing but the address.
fn on_content(running: &Running, path: &str) -> Reply {
    on_content_with(running, path, &[])
}

/// A head without its `Date` line: the one line two answers a second apart may differ in.
fn head_without_date(head: &str) -> String {
    head.lines()
        .filter(|l| !l.to_ascii_lowercase().starts_with("date:"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Is `got` the answer of a wiki that is not there, byte for byte (the same status, the same head but for the date, the same body)?
fn is_the_absent_answer(got: &Reply, absent: &Reply) -> bool {
    got.status == 404
        && got.status == absent.status
        && got.body == absent.body
        && head_without_date(&got.head) == head_without_date(&absent.head)
}

/// The `src` of each `<img>` of a page, as a browser reads the attribute.
fn img_srcs(html: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find("<img ") {
        let tail = rest.get(at..).unwrap_or_default();
        let end = tail.find('>').unwrap_or(tail.len());
        if let Some(src) = attr(tail.get(..end).unwrap_or_default(), "src") {
            found.push(src);
        }
        rest = tail.get(end..).unwrap_or_default();
    }
    found
}

/// The first address on the content origin in a page's text (`prefix` is what it starts with, up to the path's start), unescaped.
fn address_in(html: &str, prefix: &str) -> Option<String> {
    let text = unescape(html);
    let at = text.find(prefix)?;
    let tail = text.get(at..)?;
    Some(tail.get(..tail.find('"').unwrap_or(tail.len()))?.to_owned())
}

/// `(path, sig, exp)` of an address `http://host/path?sig=<sig>&exp=<exp>`.
fn parts_of(address: &str) -> (String, String, u64) {
    let after_host = address
        .strip_prefix("http://")
        .and_then(|rest| rest.find('/').and_then(|at| rest.get(at..)))
        .unwrap_or_else(|| panic!("not an address: {address}"));
    let (path, query) = after_host
        .split_once("?sig=")
        .unwrap_or_else(|| panic!("no signature in {address}"));
    let (sig, exp) = query
        .split_once("&exp=")
        .unwrap_or_else(|| panic!("no expiry in {address}"));
    (
        path.to_owned(),
        sig.to_owned(),
        exp.parse()
            .unwrap_or_else(|_| panic!("expiry in {address}")),
    )
}

/// The query a signed address carries, as it is written after a path.
fn query(sig: &str, exp: u64) -> String {
    format!("?sig={sig}&exp={exp}")
}

/// The directories of a destination as they were found: absent, or empty.
fn as_found(settings: &Settings) {
    for dir in [&settings.data_dir, &settings.key_dir] {
        assert!(
            !dir.exists() || backup::testing::tree(dir).is_empty(),
            "{} is not as it was found: {:?}",
            dir.display(),
            backup::testing::tree(dir).keys().collect::<Vec<_>>()
        );
    }
}

/// The category a moderation form offers first, chosen.
fn choose_category(form: &mut Form) {
    let category = form
        .choices
        .iter()
        .find(|c| c.0 == "category")
        .map(|c| c.1.clone())
        .expect("a category");
    form.check("category", &category);
}

/// What the story keeps: the deployment and the server, the people, the transcript, and the facts the parts hand on.
struct Story {
    world: World,
    running: Running,
    t: Transcript,
    anonymous: Browser,
    /// The converter's PNG and its text file.
    tray: Vec<u8>,
    /// The wiki's id.
    vault: inklkunn_store::WikiId,
}

impl Story {
    fn on_content(&self, path: &str) -> Reply {
        on_content(&self.running, path)
    }

    fn key(&self) -> Arc<ContentAddressKey> {
        self.running
            .services
            .content_addresses
            .clone()
            .expect("the server has the key of the content addresses")
    }

    /// The absent wiki's answer to the same request on the content origin, with `path` of `/vault/-/...` written for `/nowhere/-/...`.
    fn absent_on_content(&self, path: &str) -> Reply {
        self.on_content(&path.replacen("/vault/", "/nowhere/", 1))
    }

    /// Part 1: the deployment.
    fn the_deployment(&mut self) -> (Person, Person) {
        self.t.part("(1) the deployment: a restricted BookStack wiki `vault`, imported while the server runs; an observer and a maintainer by invitation");
        let bundle = fixture("bookstack/bundle");
        let (status, out, err) = self.world.cli(&[
            "wiki",
            "import-bundle",
            "vault",
            bundle.to_str().unwrap(),
            "--name",
            "Vault",
            "--bundle-license",
            "CC-BY-SA-4.0",
            "--visibility",
            "restricted",
        ]);
        self.t.did("the operator imports the BookStack bundle as `vault`, a restricted wiki, with the server running");
        self.t.saw(
            status == 0 && out.contains("to come in: 5 page(s), 2 attachment(s) with 2 sidecar(s)"),
            "the plan says: five pages and two attachments with their sidecars; the run did it",
            &format!("{out}{err}"),
        );
        let record = self
            .world
            .store
            .by_slug(&Slug::new("vault").unwrap())
            .unwrap();
        self.vault = record.id.clone();
        self.t.saw(
            record.visibility == inklkunn_store::Visibility::Restricted,
            "the wiki is restricted",
            &format!("{:?}", record.visibility),
        );
        let page = self.anonymous.get(SEED_TRAYS);
        let absent = self
            .anonymous
            .get("/nowhere/Allotment%20Handbook/Sowing/Seed%20trays");
        self.t.saw(
            page.status == 404 && page.status == absent.status,
            "an anonymous reader is told the wiki is not there",
            &page.body,
        );
        let olive = join_in(
            &self.world,
            &self.running,
            "vault",
            "olive",
            "Olive Observer",
            Role::Observer,
        );
        let maxine = join_in(
            &self.world,
            &self.running,
            "vault",
            "maxine",
            "Maxine Maintainer",
            Role::Maintainer,
        );
        self.t.did("Olive (an observer) and Maxine (a maintainer) come by invitation to `vault` and sign in");
        (olive, maxine)
    }

    /// Part 2: the signed addresses. Returns the addresses a later part uses: the image's and the text file's.
    fn signed_addresses(&mut self, olive: &mut Person) -> (String, String) {
        self.t.part("(2) signed addresses (bullet 2): an image of a restricted wiki opens through its address, and through nothing else");
        let content = format!("localhost:{}", self.running.content_port);
        let page = olive.browser.get(SEED_TRAYS);
        self.t.did("Olive reads the page that shows the image");
        let srcs = img_srcs(&page.body);
        self.t.saw(
            page.status == 200
                && page.header("cache-control").as_deref() == Some("no-store")
                && !page.body.contains("loading=")
                && srcs.len() == 1,
            "the page is `200`, never stored (`no-store`), has no lazy-loaded image, and has one image",
            &format!("{}\n{srcs:?}", page.head),
        );
        let image = srcs.first().unwrap().clone();
        let (path, sig, exp) = parts_of(&image);
        let now_secs = now();
        self.t.saw(
            image.starts_with(&format!("http://{content}/vault/-/file/tray.png?sig="))
                && path == "/vault/-/file/tray.png"
                && sig.len() == 43
                && exp % 300 == 0
                && i64::try_from(exp).unwrap() > now_secs
                && i64::try_from(exp).unwrap() <= now_secs + 900,
            "the image's address is the file on the content origin with a 43-character signature and an expiry on a five-minute boundary, ten to fifteen minutes ahead",
            &image,
        );
        let raw = address_in(
            &page.body,
            &format!("http://{content}/vault/-/raw/Seed%20trays?sig="),
        );
        self.t.saw(
            raw.is_some(),
            "the page's head links its own source, signed too",
            &page.body,
        );
        let (_, raw_sig, raw_exp) = parts_of(&raw.unwrap());
        self.t.note(&format!(
            "the image's address expires at {exp}; the source's at {raw_exp}"
        ));

        // The address opens.
        let tray_path = format!("{path}{}", query(&sig, exp));
        let served = self.on_content(&tray_path);
        let head = served.head.to_ascii_lowercase();
        self.t
            .did("the browser asks the content origin for the image at that address");
        self.t.saw(
            served.status == 200
                && head.contains("content-type: image/png")
                && head.contains(&format!("content-length: {}", self.tray.len()))
                && head.contains("cache-control: private, no-cache")
                && head.contains("nosniff")
                && head.contains("sandbox")
                && !head.contains("content-disposition"),
            "the image is served: `200`, `image/png`, the converter's length, inline, sandboxed, `private, no-cache`",
            &served.head,
        );
        let etag = served.header("etag").expect("an ETag");
        let again = on_content_with(
            &self.running,
            &tray_path,
            &[("If-None-Match".to_owned(), etag)],
        );
        self.t.saw(
            again.status == 304 && again.body.is_empty(),
            "a browser that has it is answered `304` with no bytes",
            &again.head,
        );

        // The text file's address, from the page about the file.
        let notes_page = olive.browser.get("/vault/-/attachment/notes.txt");
        let notes_address = address_in(
            &notes_page.body,
            &format!("http://{content}/vault/-/file/notes.txt?sig="),
        )
        .unwrap_or_else(|| panic!("the page about notes.txt links it: {}", notes_page.body));
        let (notes_path, notes_sig, notes_exp) = parts_of(&notes_address);
        let notes_query = query(&notes_sig, notes_exp);
        let notes = self.on_content(&format!("{notes_path}{notes_query}"));
        self.t.saw(
            notes_page.status == 200
                && notes.status == 200
                && notes
                    .head
                    .to_ascii_lowercase()
                    .contains("content-disposition: attachment"),
            "the page about the text file signs its download, which is served as a download",
            &notes.head,
        );

        // Refused: each is the answer of a wiki that is not there, byte for byte.
        let absent = self.absent_on_content("/nowhere/-/file/tray.png");
        self.t.did("the browser asks for the image with no signature, with the text file's, with the source's, and with a changed expiry");
        for (what, address) in [
            (
                "with no signature at all",
                "/vault/-/file/tray.png".to_owned(),
            ),
            (
                "with the signature of another path (the text file's)",
                format!("/vault/-/file/tray.png{notes_query}"),
            ),
            (
                "with the signature of another route (the page source's)",
                format!("/vault/-/file/tray.png{}", query(&raw_sig, raw_exp)),
            ),
            (
                "with its own signature and an expiry 300 s later",
                format!("/vault/-/file/tray.png{}", query(&sig, exp + 300)),
            ),
            (
                "with a signature that is not one",
                "/vault/-/file/tray.png?sig=nonsense&exp=nonsense".to_owned(),
            ),
        ] {
            let refused = self.on_content(&address);
            self.t.saw(
                is_the_absent_answer(&refused, &absent),
                &format!("{what}: `404`, byte for byte the answer of a wiki that is not there"),
                &format!(
                    "{}\n{}\n---\n{}\n{}",
                    refused.head, refused.body, absent.head, absent.body
                ),
            );
            self.t.saw(
                !refused.head.to_ascii_lowercase().contains("image/png"),
                "and none of the image's bytes",
                &refused.head,
            );
        }

        // Expired and too far ahead, with the server's own key.
        let key = self.key();
        let over = u64::try_from((now() - 1).div_euclid(300) * 300).unwrap();
        let over_sig = key
            .sign(ContentRoute::File, &self.vault, "tray.png", over)
            .unwrap();
        let expired = self.on_content(&format!("/vault/-/file/tray.png{}", query(&over_sig, over)));
        self.t
            .did("an address the server's own key signed for a moment already past is asked for");
        self.t.saw(
            expired.status == 403
                && expired.body == "This link has expired; reload the page."
                && !expired.head.to_ascii_lowercase().contains("image/png"),
            "a signature that verifies and is over answers `403`, *This link has expired; reload the page.*, and none of the bytes",
            &format!("{}\n{}", expired.head, expired.body),
        );
        let far = content_address_expiry(now()) + 3600;
        let far_sig = key
            .sign(ContentRoute::File, &self.vault, "tray.png", far)
            .unwrap();
        let too_far = self.on_content(&format!("/vault/-/file/tray.png{}", query(&far_sig, far)));
        self.t.saw(
            is_the_absent_answer(&too_far, &absent),
            "an address signed for an hour beyond the furthest the server makes is the not-found, byte for byte the absent wiki's",
            &format!("{}\n{}", too_far.head, too_far.body),
        );

        // An address is no credential for anything else.
        let on_app = self.anonymous.get("/vault/-/attachment/tray.png");
        let on_app_absent = self.anonymous.get("/nowhere/-/attachment/tray.png");
        self.t.did("the signed address is used elsewhere: the application origin, the source route, and a session cookie sent to the content origin");
        self.t.saw(
            on_app.status == 404
                && on_app.status == on_app_absent.status
                && on_app.body.replace("/vault/", "/nowhere/") == on_app_absent.body,
            "the page about the file, asked on the application origin with no session, is the absent wiki's not-found (but for the address the sign-in link repeats)",
            &on_app.body,
        );
        let as_raw = self.on_content(&format!("/vault/-/raw/Index{}", query(&sig, exp)));
        let raw_absent = self.absent_on_content("/nowhere/-/raw/Index");
        self.t.saw(
            is_the_absent_answer(&as_raw, &raw_absent),
            "the file's signature on the source route of another page is the not-found, byte for byte",
            &as_raw.head,
        );
        let cookies: Vec<String> = olive
            .browser
            .jar
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        self.t.saw(
            !cookies.is_empty(),
            "Olive's browser holds a session",
            &format!("{cookies:?}"),
        );
        let with_cookie = on_content_with(
            &self.running,
            "/vault/-/file/tray.png",
            &[("Cookie".to_owned(), cookies.join("; "))],
        );
        self.t.saw(
            is_the_absent_answer(&with_cookie, &absent),
            "the session of a person who may read the wiki opens nothing on the content origin: the same not-found",
            &with_cookie.head,
        );
        (tray_path, format!("{notes_path}{notes_query}"))
    }

    /// Part 3: the takedown. Returns the signed address of the image again, still valid.
    fn takedown(&mut self, olive: &mut Person, maxine: &mut Person, tray: &str, notes: &str) {
        self.t.part("(3) takedown on the restricted wiki (bullets 3 and 4): one file hidden through its form; one removed by a proposal");
        let hide_page = maxine.browser.get("/vault/-/attachment-hide/tray.png");
        self.t.saw(
            hide_page.status == 200,
            "the maintainer is offered the form that hides the image",
            &hide_page.body,
        );
        let mut form = form_to(&hide_page, "/vault/-/attachment-hide/tray.png");
        choose_category(&mut form);
        let hid = maxine.browser.submit(&form, None);
        self.t.did(
            "Maxine hides the image through the form, while its signed address is still valid",
        );
        self.t.saw(
            hid.status == 200,
            "the act is recorded",
            &format!("{}\n{}", hid.head, hid.body),
        );
        let gone = self.on_content(tray);
        self.t.saw(
            gone.status == 410
                && gone.body == "This file is hidden by moderation."
                && !gone.head.to_ascii_lowercase().contains("image/png"),
            "the address that was good a moment ago is `410 Gone`, *This file is hidden by moderation.*, with none of the bytes",
            &format!("{}\n{}", gone.head, gone.body),
        );
        let page = olive.browser.get(SEED_TRAYS);
        let said = plain(main_of(&page));
        self.t.saw(
            page.status == 200
                && img_srcs(&page.body)
                    .iter()
                    .all(|src| !src.contains("tray.png"))
                && said.contains("A file is hidden by moderation.")
                && said.contains("Fill the tray, press the seed in"),
            "the page that showed the image says in its place that the file is hidden, and reads as before otherwise",
            &said,
        );
        let tomb = olive.browser.get("/vault/-/attachment/tray.png");
        let said = plain(main_of(&tomb));
        self.t.saw(
            tomb.status == 200
                && said.contains("This file is hidden by moderation.")
                && !said.contains("Size:")
                && !tomb.body.contains("attachment-preview"),
            "the page about the file is its tombstone, with no size and no preview",
            &said,
        );
        let other = self.on_content(notes);
        self.t.saw(
            other.status == 200,
            "the text file, through its own address, is still served",
            &other.head,
        );

        // The unhide.
        let log = maxine.browser.get("/vault/-/moderation");
        let restore_form = forms_of(&log.body)
            .into_iter()
            .find(|f| f.action == "/vault/-/moderate/unhide")
            .expect("a restore form");
        let restored = maxine.browser.submit(&restore_form, None);
        self.t
            .did("Maxine restores the image from the moderation log");
        let back = self.on_content(tray);
        self.t.saw(
            restored.status == 303
                && back.status == 200
                && back
                    .head
                    .to_ascii_lowercase()
                    .contains(&format!("content-length: {}", self.tray.len())),
            "the same address serves the image again",
            &back.head,
        );

        // The removal by a proposal.
        let form_page = maxine.browser.get("/vault/-/attachment-remove/notes.txt");
        self.t.saw(
            form_page.status == 200,
            "the maintainer is offered the form that proposes removing the text file",
            &form_page.body,
        );
        let form = form_to(&form_page, "/vault/-/attachment-remove/notes.txt");
        let sent = maxine.browser.submit(&form, None);
        let id = proposal_id(&sent.location());
        self.t
            .did("Maxine proposes removing the text file and its licence note");
        let proposal = maxine.browser.get(&proposal_path("vault", &id));
        self.t.saw(
            sent.status == 303
                && plain(main_of(&proposal))
                    .contains("Removes the file notes.txt and its license information."),
            "the proposal's page says what it removes",
            &plain(main_of(&proposal)),
        );
        let accepted = accept_in("vault", maxine, &id);
        self.t.saw(
            accepted.status == 200 && accepted.body.contains("Signed into the history"),
            "accepted at the rung the policy names, it is signed into the history",
            &accepted.body,
        );
        let removed = self.on_content(notes);
        let absent = self.absent_on_content("/nowhere/-/file/notes.txt");
        self.t.saw(
            removed.status == 404 && removed.body == absent.body,
            "the text file's address, still valid, is the plain not-found: the file is not there",
            &format!("{}\n{}", removed.head, removed.body),
        );
        let still = self.on_content(tray);
        self.t.saw(
            still.status == 200,
            "the image is untouched by it",
            &still.head,
        );
    }

    /// Part 4: backup through a stand-in encryptor, restore into a fresh directory, served. Returns the decrypted archive.
    fn backup_and_restore(&mut self, tray: &str, maxine: &mut Person) -> Vec<u8> {
        self.t.part("(4) backup through an encryptor and back, restore into a fresh directory, served (bullet 5)");
        let hide_page = maxine.browser.get("/vault/-/attachment-hide/tray.png");
        let mut form = form_to(&hide_page, "/vault/-/attachment-hide/tray.png");
        choose_category(&mut form);
        let hid = maxine.browser.submit(&form, None);
        self.t
            .did("Maxine hides the image again, so that the backup holds a per-file hide");
        self.t.saw(
            hid.status == 200 && self.on_content(tray).status == 410,
            "the image is `410` on the live server",
            &hid.body,
        );

        let fresh = fresh_world(&self.world, "readiness-0-6-0-restored");
        let (from_backup, to_encryptor) = std::io::pipe().unwrap();
        let (from_encryptor, to_decryptor) = std::io::pipe().unwrap();
        let (from_decryptor, to_restore) = std::io::pipe().unwrap();
        let world = &self.world;
        let (
            backup_status,
            backup_err,
            plain_in,
            cipher,
            plain_out,
            restore_status,
            restore_out,
            restore_err,
        ) = std::thread::scope(|scope| {
            let backup = scope.spawn(|| {
                let mut out = to_encryptor;
                let args = backup::Args {
                    to: backup::Destination::Stdout,
                    config: None,
                };
                let mut err = Vec::new();
                let run = backup::Run::production(false);
                let status =
                    backup::execute(&args, &world.settings, now(), &run, &mut out, &mut err);
                (status, String::from_utf8(err).unwrap())
            });
            let encryptor = scope.spawn(|| {
                let mut plain = Vec::new();
                let cipher = pass(from_backup, to_decryptor, |i, b| {
                    plain.push(b);
                    b ^ mask(i)
                });
                (plain, cipher)
            });
            let decryptor = scope.spawn(|| pass(from_encryptor, to_restore, |i, b| b ^ mask(i)));
            let restore = scope.spawn(|| {
                let args = restore::Args {
                    from: restore::Source::Stdin,
                    config: None,
                };
                let (mut out, mut err) = (Vec::new(), Vec::new());
                let mut input = from_decryptor;
                let status = restore::execute(
                    &args,
                    &fresh.settings,
                    now(),
                    &restore::Run::production(),
                    &mut input,
                    &mut out,
                    &mut err,
                );
                (
                    status,
                    String::from_utf8(out).unwrap(),
                    String::from_utf8(err).unwrap(),
                )
            });
            let (backup_status, backup_err) = backup.join().unwrap();
            let (plain_in, cipher) = encryptor.join().unwrap();
            let plain_out = decryptor.join().unwrap();
            let (restore_status, restore_out, restore_err) = restore.join().unwrap();
            (
                backup_status,
                backup_err,
                plain_in,
                cipher,
                plain_out,
                restore_status,
                restore_out,
                restore_err,
            )
        });
        self.t.did("the operator backs up to standard output, through an encryptor and a decryptor over real pipes, into `restore --from -` in a fresh directory under the same secret");
        self.t.saw(
            backup_status == 0 && backup_err.matches(backup::WARNING).count() == 1,
            "the backup is done, and says once that it is not encrypted",
            &backup_err,
        );
        let marker = b"store.sqlite";
        self.t.saw(
            plain_in.windows(marker.len()).any(|w| w == marker)
                && !cipher.windows(marker.len()).any(|w| w == marker)
                && plain_out == plain_in
                && plain_in.len() == cipher.len(),
            "the encryptor saw an archive, what left it was none, and what the restore was given is what the encryptor saw, to the byte",
            "",
        );
        self.t.saw(
            restore_status == 0,
            "the restore is done",
            &format!("{restore_out}{restore_err}"),
        );
        let backup_id = backup_err
            .lines()
            .rev()
            .find_map(|l| l.strip_prefix("backup id: "))
            .unwrap_or_else(|| panic!("a backup id in {backup_err}"))
            .to_owned();
        self.t.saw(
            restore_out.contains(&format!("(backup id: {backup_id})"))
                && restore_out.contains("2 wiki(s)")
                && restore_out.contains(restore::SUMMARY_SENTENCE)
                && restore_out.trim_end().ends_with(restore::ROLLBACK_SENTENCE),
            "the summary names the backup's id and two wikis and ends with the two sentences",
            &restore_out,
        );

        // Served.
        let store = Arc::new(SqliteStore::open(&fresh.settings.store_path()).unwrap());
        let wiki = store.by_slug(&Slug::new("handbook").unwrap()).unwrap();
        let restored = World {
            store,
            wiki,
            ..fresh
        };
        let served = Running::start(&restored);
        self.t
            .did("a second server serves the restored directories");
        let restored_vault = restored
            .store
            .by_slug(&Slug::new("vault").unwrap())
            .unwrap();
        self.t.saw(
            restored_vault.id == self.vault,
            "the restored wiki is the same wiki (its id)",
            &format!("{:?}", restored_vault.id),
        );
        // The address given before the backup, on the other server's content origin: the same path and query.
        let gone = on_content(&served, tray);
        self.t.saw(
            gone.status == 410
                && gone.body == "This file is hidden by moderation."
                && !gone.head.to_ascii_lowercase().contains("image/png"),
            "the address given before the backup still verifies under the same secret, and the image is still `410`: the per-file hide came back",
            &format!("{}\n{}", gone.head, gone.body),
        );
        let notes_path = {
            let (path, _, _) = parts_of(&format!("http://x{tray}"));
            path.replace("tray.png", "notes.txt")
        };
        let key = self.key();
        let notes_exp = content_address_expiry(now());
        let notes_sig = key
            .sign(ContentRoute::File, &self.vault, "notes.txt", notes_exp)
            .unwrap();
        let removed = on_content(
            &served,
            &format!("{notes_path}{}", query(&notes_sig, notes_exp)),
        );
        let absent = on_content(&served, "/nowhere/-/file/notes.txt");
        self.t.saw(
            removed.status == 404 && removed.body == absent.body,
            "the text file the removal took out is not there, with an address that would open it",
            &format!("{}\n{}", removed.head, removed.body),
        );
        let unsigned = on_content(&served, "/vault/-/file/tray.png");
        let nowhere = on_content(&served, "/nowhere/-/file/tray.png");
        self.t.saw(
            is_the_absent_answer(&unsigned, &nowhere),
            "with no signature the restored wiki is as absent as it was",
            &unsigned.head,
        );

        // The accounts sign in again.
        let mut olive = Person {
            login: "olive",
            name: "Olive Observer",
            password: password_for("olive"),
            browser: served.browser(),
        };
        let mut ghost = served.browser();
        ghost.jar = maxine.browser.jar.clone();
        let not_signed_in = ghost.get("/-/account");
        self.t.saw(
            not_signed_in.status != 200,
            "no session came back with the restore",
            &not_signed_in.head,
        );
        sign_in(&mut olive.browser, "olive", &password_for("olive"), "/");
        let page = olive.browser.get(SEED_TRAYS);
        let said = plain(main_of(&page));
        self.t
            .did("Olive signs in again on the restored server and reads the page");
        self.t.saw(
            page.status == 200
                && page.header("cache-control").as_deref() == Some("no-store")
                && img_srcs(&page.body)
                    .iter()
                    .all(|src| !src.contains("tray.png"))
                && said.contains("A file is hidden by moderation."),
            "the page shows the tombstone where the image was, and is never stored",
            &said,
        );

        // `prikk verify` on both wikis.
        let storage = restored.storage();
        let layout = RootLayout::new(restored.settings.wikis_root());
        for slug in ["handbook", "vault"] {
            let record = restored.store.by_slug(&Slug::new(slug).unwrap()).unwrap();
            let verdict =
                inklkunn_prikk::Storage::verify(&storage, &layout.repo_dir(&record.id)).unwrap();
            self.t.saw(
                verdict.verdict.ok,
                &format!("`prikk verify` is ok on `{slug}`"),
                &format!("{:?}", verdict.verdict),
            );
        }

        // The unhide on the restored server, by a maintainer who signs in again.
        let mut maxine = Person {
            login: "maxine",
            name: "Maxine Maintainer",
            password: password_for("maxine"),
            browser: served.browser(),
        };
        sign_in(&mut maxine.browser, "maxine", &password_for("maxine"), "/");
        let log = maxine.browser.get("/vault/-/moderation");
        let restore_form = forms_of(&log.body)
            .into_iter()
            .find(|f| f.action == "/vault/-/moderate/unhide")
            .unwrap_or_else(|| panic!("the restored log offers the restore: {}", log.body));
        let unhid = maxine.browser.submit(&restore_form, None);
        self.t.did(
            "Maxine signs in on the restored server and restores the image from the moderation log",
        );
        self.t.saw(
            unhid.status == 303,
            "the restore is taken",
            &format!("{}\n{}", unhid.head, unhid.body),
        );
        let page = olive.browser.get(SEED_TRAYS);
        let srcs = img_srcs(&page.body);
        let content = format!("localhost:{}", served.content_port);
        self.t.saw(
            srcs.len() == 1
                && srcs.first().is_some_and(|src| {
                    src.starts_with(&format!("http://{content}/vault/-/file/tray.png?sig="))
                }),
            "the page writes a signed address for the image again, on the restored server's content origin",
            &format!("{srcs:?}"),
        );
        let (path, sig, exp) = parts_of(srcs.first().unwrap());
        let image = on_content(&served, &format!("{path}{}", query(&sig, exp)));
        self.t.saw(
            image.status == 200
                && image
                    .head
                    .to_ascii_lowercase()
                    .contains(&format!("content-length: {}", self.tray.len()))
                && image
                    .head
                    .to_ascii_lowercase()
                    .contains("content-type: image/png"),
            "the address serves the converter's bytes (its length and its type)",
            &image.head,
        );
        served.stop();
        plain_out
    }

    /// Part 5: one byte of a repository file flipped in the decrypted archive.
    fn a_flipped_byte(&mut self, archive: &[u8]) {
        self.t.part("(5) a flipped byte after the encryptor is refused, and the directories are as they were found (bullet 6)");
        let (name, at) = {
            let mut found = None;
            let mut tar = tar::Archive::new(std::io::Cursor::new(archive));
            for entry in tar.entries().unwrap() {
                let entry = entry.unwrap();
                let name = entry.path().unwrap().to_string_lossy().into_owned();
                if name.starts_with("wikis/")
                    && name.contains("/.prikk/")
                    && entry.header().entry_type() == tar::EntryType::Regular
                    && entry.size() > 0
                {
                    found = Some((name, entry.raw_file_position()));
                    break;
                }
            }
            found.expect("a repository file in the archive")
        };
        let mut flipped = archive.to_vec();
        *flipped.get_mut(usize::try_from(at).unwrap()).unwrap() ^= 0x01;
        let fresh = fresh_world(&self.world, "readiness-0-6-0-tampered");
        let args = restore::Args {
            from: restore::Source::Stdin,
            config: None,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut input = std::io::Cursor::new(flipped);
        let status = restore::execute(
            &args,
            &fresh.settings,
            now(),
            &restore::Run::production(),
            &mut input,
            &mut out,
            &mut err,
        );
        let (out, err) = (
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        );
        self.t.did(&format!("one byte of `{name}` in the decrypted archive is flipped, and the archive is restored into another fresh directory"));
        self.t.saw(
            status == 1
                && out.is_empty()
                && err.contains(&name)
                && err.contains("is not what the manifest says"),
            "the restore is refused, naming the file and saying it is not what the manifest says",
            &err,
        );
        as_found(&fresh.settings);
        self.t.saw(
            !fresh.settings.data_dir.join(restore::DIR).exists(),
            "the destination is as it was found: nothing written, no staging directory left",
            &err,
        );
    }
}

#[test]
fn a_restricted_wikis_images_are_signed_taken_down_backed_up_and_restored_on_a_real_prikk() {
    let Some(world) = World::new("readiness-0-6-0") else {
        return;
    };
    let running = Running::start(&world);
    let anonymous = running.browser();
    let tray = std::fs::read(fixture("bookstack/bundle").join("attachments/tray.png")).unwrap();
    let mut story = Story {
        world,
        running,
        t: Transcript::new(),
        anonymous,
        tray,
        vault: inklkunn_store::WikiId::new(),
    };
    let (mut olive, mut maxine) = story.the_deployment();
    let (tray, notes) = story.signed_addresses(&mut olive);
    story.takedown(&mut olive, &mut maxine, &tray, &notes);
    let archive = story.backup_and_restore(&tray, &mut maxine);
    story.a_flipped_byte(&archive);
    let steps = story.t.steps;
    story
        .t
        .say(format!("\n== end of the transcript: {steps} steps"));
    story.running.stop();
}
