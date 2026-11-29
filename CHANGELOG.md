# Changelog

Releases are bare version tags; each section is the release's notes. A section's lead (up to *The entries below…*) is
the GitHub release's text, with a link to the whole section (`release.yml`). Kept by hand, per release.

## [Unreleased]

- **M64 (0.6.0's R-0): planeter 0.9.0 is re-baselined; the dependency ledger is v1.16.** planeter 0.9.0 (released 2026-11-25: the keys a repository trusts made readable, `planeter operator key add`, a bound of 64 keys, and `url` 2.5.9) was read from its CHANGELOG, `docs/keys.md` and RFC 013, and the new row **PL-19** records what bears on inklkunn: prikk's floor is still 0.58.0, there is still no module mechanism (PL-1 and OQ-4 are unchanged), delivery (RFC 008) did not move, and planeter never removes a key, which agrees with PK-34 and PL-16. The notes in PL-10, PL-14, PL-16 and PL-17 about the 0.9.0 candidate are made true as released. One finding is recorded for the architect: prikk does not check that a key id belongs to its key (PK-93), and inklkunn, which chooses its own ids, is one of the callers that reaches it. No code, test or message changed.

- **M65 (0.6.0's R-0): the five 0.5.0 terms are written as ruled.** In `docs/glossary.md` the rows of バンドル, チェックサム and インポート元 move from *Drafted (V-9)* to *Ruled by the owner, 2026-11-27*, and the two terms that had no concept row, Wiki 間リンクの対応表 (the interwiki map) and 接頭辞 (a prefix of it), get one each with the same status. No message changed; the glossary tests still hold.

- **M66 (0.6.0's R-0; W-9): the proposal windows are read through indexes, made when the store is opened.** `listProposals` (`proposals_sent`) and the proposals feed (`proposal_events`) sorted a wiki's proposals every time they were asked. The store now makes two indexes, `proposals_sent_at (wiki_id, submitted_at, id)` and `proposals_closed_at (wiki_id, closed_at, id)`, with `CREATE INDEX IF NOT EXISTS` at every opening, **with no migration: the schema stays at 19**, so the 0.5.0 binary still opens a store that has them (it checks the version and nothing else). The two statements moved into functions of their own so that their query plans are tested: the sent window is read in its index's order with no sort, and the events window merges its two kinds, each read through its own index. A new upgrade test starts from a store the 0.5.0 release binary made (neither index), opens it with this build (both indexes there, the version still 19, the same list and feed) and then serves it again with the 0.5.0 binary, which reads both windows (it needs prikk and the 0.5.0 binary: `skipping: inklkunn 0.5.0 not found` without it).
- **A-T1 (0.6.0; RFC 011 D-1, D-2): the content origin serves an attachment, through the one reader.** *The route* `/{slug}/-/file/{path}` serves `attachments/{path}` as the default view's tip holds it, **on the content origin only** (the application origin answers the generic not-found page and reads nothing, as for raw source). *Access* is the page's read check, existence-neutral: an absent wiki, an unreadable one, a path with no file, a name no file can have (an empty or `..` component, a control character, anything outside ASCII, a backslash) and **a sidecar** (`*.meta.yaml`, which belongs to its file and is shown with it) all answer one plain not-found, byte for byte. *Every byte comes through `file_at`* (`ReadService::attachment`, `read/attachment.rs`): `file_at` now has a sibling, `file_at_checked`, that asks the file's size between the decision of what is hidden and the read, so a **hidden file is `410` (*hidden by moderation*) and never asked about or read**, a file nobody is recorded as having written is `503` with `Retry-After` (*not checked yet*, no tombstone), a file over `INKLKUNN_FILE_MAX_BYTES` is `413` (*too large to be served*) with no byte read, and a request whose validators match is `304` with no byte read (after the check, never for a hidden file). *What a file is served as:* **a raster image (PNG, JPEG, GIF, WebP, AVIF) inline only when the signature of its leading bytes and its extension agree**; an `.svg` inline as `image/svg+xml` (inert: every answer of the content origin carries `sandbox` and `nosniff`, and an `<img>` runs no script); **everything else, a `.png` whose bytes are HTML included, is `application/octet-stream` with `Content-Disposition: attachment`**, the name sent as RFC 6266's `filename*=UTF-8''…` beside an ASCII `filename` fallback in which a quote, a backslash, a percent sign and anything but printable ASCII is `_`, a control or bidirectional character of the name `_` in both. *Every answer* carries `private, no-cache` (a browser keeps the file and asks again: **a takedown is the next view's**; no shared cache keeps a copy), `ETag` (the tip's block and the file's path, as a page's raw source has: the writes index that would name the file's last writer is built only while something is hidden, so a tag from it would be two shapes for one file) and `Last-Modified`, and **`Referrer-Policy: no-referrer`** (the whole content origin's now). *`Cross-Origin-Resource-Policy`* stays `same-site` for everything but an image (raster or SVG) of a content origin that is **not** one site with the application, which is `cross-origin` (or the application's pages could not show it); **the application and the content origin are one site, decided once at configuration (`config::image_corp`) without the public-suffix list, only when it cannot be otherwise**: the same scheme and the same host (any port), or one host a subdomain of the other with the parent having at least two labels (`files.wiki.example` under `wiki.example`; an IP only ever equals itself); **siblings (`wiki.example.org`, `files.example.org`) are one site to a browser and are not found one here** (only the list tells `example.org` from `co.uk`), and get `cross-origin` for images alone. A handler cannot widen the policy: the headers layer writes it, from a marker on the response. *Load:* the file route may hold at most **a quarter of `INKLKUNN_ADMISSION_BUDGET_MIB`** at once, counted in what a `cat` of the wiki's store costs the admission gate (its ceiling, or the file's size if more, and never more than the whole share, so one large read can be alone in it); beyond it the answer is `503` *busy* with `Retry-After` at once, and **a page read has no share to run out of because of files**. *New setting* `INKLKUNN_FILE_MAX_BYTES` (default 536870912, the most one change can carry; 1 up to that). *Tests:* `crates/inklkunn-web/tests/files/main.rs` (the routes on both origins, each type including a `.png` that is HTML and an SVG with a script, the not-found equality across eight cases, `410` with an unhide, `503`, `304` by tag, date and weak tag costing one `stat` each, `413`, a hostile name, the resource policy both ways, a saturated share while a page read answers), `file/tests.rs`, `config/tests.rs`, `headers/tests.rs`, and `read/attachment/tests.rs`.
- **A-T1 (0.6.0; RFC 011 D-1, D-2): the content origin serves an attachment, through the one reader.** *The route* `/{slug}/-/file/{path}` serves `attachments/{path}` as the default view's tip holds it, **on the content origin only** (the application origin answers the generic not-found page and reads nothing, as for raw source). *Access* is the page's read check, existence-neutral: an absent wiki, an unreadable one, a path with no file, a name no file can have (an empty or `..` component, a control character, anything outside ASCII, a backslash) and **a sidecar** (`*.meta.yaml`, which belongs to its file and is shown with it) all answer one plain not-found, byte for byte. *Every byte comes through `file_at`* (`ReadService::attachment`, `read/attachment.rs`): `file_at` now has a sibling, `file_at_checked`, that asks the file's size between the decision of what is hidden and the read, so a **hidden file is `410` (*hidden by moderation*) and never asked about or read**, a file nobody is recorded as having written is `503` with `Retry-After` (*not checked yet*, no tombstone), a file over `INKLKUNN_FILE_MAX_BYTES` is `413` (*too large to be served*) with no byte read, and a request whose validators match is `304` with no byte read (after the check, never for a hidden file). *What a file is served as:* **a raster image (PNG, JPEG, GIF, WebP, AVIF) inline only when the signature of its leading bytes and its extension agree**; an `.svg` inline as `image/svg+xml` (inert: every answer of the content origin carries `sandbox` and `nosniff`, and an `<img>` runs no script); **everything else, a `.png` whose bytes are HTML included, is `application/octet-stream` with `Content-Disposition: attachment`**, the name sent as RFC 6266's `filename*=UTF-8''…` beside an ASCII `filename` fallback in which a quote, a backslash, a percent sign and anything but printable ASCII is `_`, a control or bidirectional character of the name `_` in both. *Every answer* carries `private, no-cache` (a browser keeps the file and asks again: **a takedown is the next view's**; no shared cache keeps a copy), `ETag` (the tip's block and the file's path, as a page's raw source has: the writes index that would name the file's last writer is built only while something is hidden, so a tag from it would be two shapes for one file) and `Last-Modified`, and **`Referrer-Policy: no-referrer`** (the whole content origin's now). *`Cross-Origin-Resource-Policy`* stays `same-site` for everything but an image (raster or SVG) of a content origin that is **not** one site with the application, which is `cross-origin` (or the application's pages could not show it); **the application and the content origin are one site, decided once at configuration (`config::image_corp`) without the public-suffix list, only when it cannot be otherwise**: the same scheme and the same host (any port), or one host a subdomain of the other with the parent having at least two labels (`files.wiki.example` under `wiki.example`; an IP only ever equals itself); **siblings (`wiki.example.org`, `files.example.org`) are one site to a browser and are not found one here** (only the list tells `example.org` from `co.uk`), and get `cross-origin` for images alone. A handler cannot widen the policy: the headers layer writes it, from a marker on the response. *Load:* the file route may hold at most **a quarter of `INKLKUNN_ADMISSION_BUDGET_MIB`** at once, counted in what a `cat` of the wiki's store costs the admission gate (its ceiling, or the file's size if more, and never more than the whole share, so one large read can be alone in it); beyond it the answer is `503` *busy* with `Retry-After` at once, and **a page read has no share to run out of because of files**. *New setting* `INKLKUNN_FILE_MAX_BYTES` (default 536870912, the most one change can carry; 1 up to that). *INV-13:* the route is in the table of surfaces as one that **shows none for now** (until A-T4's per-file hide no act can hide a file the tip holds, D-8), with its reason, and A-T4 makes it a row with its item in the readiness proof. *Tests:* `crates/inklkunn-web/tests/files/main.rs` (the routes on both origins, each type including a `.png` that is HTML and an SVG with a script, the not-found equality across eight cases, `410` with an unhide, `503`, `304` by tag, date and weak tag costing one `stat` each, `413`, a hostile name, the resource policy both ways, a saturated share while a page read answers), `file/tests.rs`, `config/tests.rs`, `headers/tests.rs`, and `read/attachment/tests.rs`.
- **A-T2 (0.6.0; RFC 011 D-3, D-1): an image embed shows, and a page never shows a broken image for a reason inklkunn knows.** `![[name.png]]` and a Markdown image whose path leads to a file under `attachments/` (resolved from the page's own folder: the BookStack converter's `![tray](../../../attachments/tray.png)`) become an `<img>` whose address is the file on the content origin, **decided when the page is rendered from what is known of the file and never from its bytes**: the file's presence at the tip (one listing of `attachments/` per tip, held), whose it is (the one reader's decision of what is hidden), and its name. *Shown*: the image; *hidden by moderation*: a tombstone with its reason and role, as RFC 006's; *not checked yet*: that sentence, and **the page is not kept** (a derived row is of what was known); *absent*: the ordinary span it was, with no invitation to create it. **An older version of a page shows a file only when it is the one that version had** (its last writer at that block is its last writer at the tip, by `later_writers`): otherwise *this file has changed since; see the current one* (also where the index cannot decide, and that version is then not held), or *this file has since been removed* with no link; a file the version never had is the ordinary span. **The page's cache is keyed by what moderation had hidden when it was written** (the newest event of the moderation log, for a page that writes attachments' addresses), so a hide, an unhide or a removal is the next view's tombstone, image or span with no stale page (INV-5): a removal moves the tip, and the others move the log. *The sanitizer* keeps an image's `src` only when it is relative **or begins with the content origin and `/`** (`Sanitizer::profile_with_images_from`; `https://files.example.evil/…`, `https://files.example@evil/…`, another port, another scheme and a space are refused). **The application's policy** is the old string with the content origin added to `img-src` and nothing else (`application_csp`; a test holds the whole string). *The renderer* writes what it is told (`LinkHref::Embed`, `RenderLinks::image`, six classes in the vocabulary); an included page's Markdown images are not decided with the including page's paths. *Words (new, English and Japanese, for the owner's list):* `file.hidden`, `file.embed_hidden`, `file.embed_pending`, `file.embed_changed`, `file.embed_removed`, `file.too_large`, `file.busy`. **Left for A-T3 – A-T5** (and said here so no dead link is made): the attachment page does not exist yet, so an image links nowhere and a non-image link is as it was; the read API's page fragments and a draft's preview keep an image as the span they were; a restricted wiki's page shows its image's note or address but the content origin still answers a restricted wiki's file as not found (IS-18, until signed addresses). *Tests:* `read/attachment/tests.rs` (every outcome at the tip and in an older version, the cache after a hide and an unhide, a page not kept, the sanitizer), `crates/inklkunn-markup/tests/embeds.rs`, `crates/inklkunn-web/tests/files/main.rs`, and the BookStack proof of the 0.5.0 readiness (`readiness_0_5_0/bookstack.rs`): the imported page's image is served from the content origin as the converter's PNG.
- **M69 (0.6.0's R-0; prikk 0.59.0's re-baseline): the whole workspace is green on prikk 0.59.0 and still on 0.54.0 (the floor), 0.55.0, 0.57.0 and 0.58.0.** prikk 0.59.0 (released 2026-11-28; ledger PK-51) changes no JSON document, and three texts that inklkunn reads. Runtime prikk 0.54.0 or later (**0.59.0 tested**); the floor does not move. **Nothing a person sees changes** but one new recovery stop and its section of `docs/RECOVERY.md`; the store's schema stays at 19.
  - **(a) The interrupted seal.** For a `seal` killed after it moved the ref's pointer and before it wrote the ref log, 0.59.0's `doctor` says *run `prikk seal --allow-no-audit`: it finishes the publication and the queue … `prikk ref complete heads/main` would finish the publication alone …* where 0.55.0 – 0.58.0 said *run `prikk ref complete heads/main`*. `Diagnostic::lead_ref` reads both, word for word, with the finding id (`PRIKK-VERIFY-REF-POINTER-LEADS-LOG`) unchanged and the same ref named in the message and the recommendation; any other wording is still no lead. **Recovery's plan stays M61's**: `ref complete`, checked against prikk's own `--plan-only` and the history, then the cleanup; the new words are read as naming the same state and nothing else. `status --format json`'s `already_sealed` reading does not change (the same `route`).
  - **(b) The format marker.** A marker prikk 0.59.0 calls *lost* (`integrity error: the format marker is lost (.prikk/FORMAT is absent|empty): …`, where 0.55.0 – 0.58.0 said *holds "…", which is not a format number* for an empty file) and a `.prikk` that holds only what a killed `init` leaves (``precondition not met: the format marker .prikk/FORMAT is absent: an `init` did not finish here: `prikk init` finishes it``) are a damaged marker that names no number, on every prikk, beside the old integrity error: the wiki is flagged and recovery stops at `format-marker`, as for any marker prikk will not read. Both are matched whole, as before (a longer sentence, another reason, another file, a second line or a report on stdout is no marker error). **Nothing runs `init` or `prikk format upgrade`**; and nothing of inklkunn relied on `init` exiting 0 over a populated repository (it is run only in a directory the service has just made). The operator's sentence now says *or is lost*.
  - **(c) The lock wait.** prikk 0.59.0 waits up to five seconds for a lock whose holder appears to be running. Every prikk call the signer makes now sets **`PRIKK_LOCK_WAIT_SECONDS=0`** (`Mounts::without_lock_wait`, the one variable that can be added to a call's mounts; named once, in the sandbox): inklkunn's write lease already serializes its writers, so a held lock is a dead or foreign holder's, which recovery decides, and waiting would only delay that answer. Older prikk ignore it. The tests that list what each verb sees (`accept.rs`, `maintenance`) name it deliberately and check its value. The waiting line prikk prints after a second (*waiting for the active lock held by pid N …*) is taken off the front of stderr, in the driver and in the signer, before a refusal is read, so it never hides a sentence matched whole; the two suffixes of a lock refusal (*(waited 5 s: pid N still appears to be running)*, *(not waited: PRIKK_LOCK_WAIT_SECONDS must be …)*) stay in its words.
  - **(d) The other texts of the release letter.** The finding of a removed key is read by its id and subject, never by the words of the `way out […]` heading (*a publication's signing key is not adopted* in 0.59.0); `key status`'s new detail line over a torn key file is nothing inklkunn reads (it never runs that verb); `unlock`'s *gone* reading is read and kept as prikk's own words and decides nothing. **A file or a directory in `.prikk/refs/tmp`** is a new recovery stop, **`ref-candidates`**: it names `prikk doctor --remove-ref-candidates --plan-only` and then `prikk doctor --remove-ref-candidates` in its words, makes no step, and **never runs the command** (it removes things from the repository; a person reads its plan first). `docs/RECOVERY.md` has its section.
  - **(e) CI and the gates.** `ci.yml` and `release.yml`'s test-only prikk is **0.59.0** (checksum `a5c8a34a…3be153`, measured against the release asset); the floor stays 0.54.0; `pin-check` and `floor-check` hold both workflows as before. `docs/dependency-policy.md` and `docs/RELEASING.md` say 0.59.0.
  - **(f) The kill matrix on 0.59.0.** A soak of 100 runs of the matrix test (its `inside-` rows kill the real verb at four delays, 0.3 to 2 ms into it): 100 passed, none failed; the logs are kept by the dev team.
- **CI5 (0.6.0): the 0.5.0 release is installed from a recorded checksum, as 0.4.0's is, for the upgrade test M66 wrote.** `ci.yml` and `release.yml` record `UPGRADE_FROM_0_5_0_SHA256_X86_64` (`81f581bc…2e2043f`, the digest GitHub records for the 0.5.0 asset `inklkunn-x86_64-unknown-linux-gnu.tar.gz`, built from commit `0229025`), install that asset in a step of its own (checked against the checksum before it is unpacked, checked to print `inklkunn 0.5.0 (commit `, put on `PATH` in a directory of its own), and the with-prikk run's guard now fails on `skipping: inklkunn 0.5.0 not found` too, so `upgrade_0_5_0.rs` (M66) can no longer skip silently in CI. `floor-check` holds the set `0.2.0, 0.3.0, 0.4.0, 0.5.0` (`WITH_PRIKK_GUARDED` has 11 entries; the planted-failure tests of the upgrade rules run against each of the three later releases, and the test-only prikk's planted skip-line failures against the 0.5.0 line too); `docs/RELEASING.md` names the fourth release. Nothing else in the workflows changed (the test-only prikk stays 0.59.0); no test that needs prikk was added and `EXPECTED_SKIPS` is untouched.
- **O-T1: `inklkunn backup --to <file | ->` (RFC 012 D-1, D-2; 0.6.0).** One archive (a tar) of everything a server's state is: the store (`VACUUM INTO`, one consistent snapshot, **nothing migrates** and a store of an older schema is copied as it is), the key records as sealed, and every wiki's repository copied file by file (no link, device or fifo; modes kept), with a **manifest last**: every entry with its size and SHA-256, the store's schema, each wiki's prikk format, tip and verification state (a wiki already flagged is backed up as it is, with its findings; a copy that fails where the wiki was sound refuses the backup), inklkunn's and prikk's versions, the time, and **an HMAC-SHA256 under a key derived from the operator's secret** (`inklkunn backup v1`; RustCrypto's `hmac`). It runs beside a running server, in D-1's order: free space; the creations of wikis paused; **every wiki's lease within 30 seconds** (a lease not free in time releases the others and refuses, naming the wiki and what holds it); the snapshot, **the wikis listed from it**; each repository copied into a staging directory in the data directory (`.backup-<random>`, `0700`) **and its lease released at once**; `prikk verify` on each copy with no lease held; then the archive, to a file (`O_CREAT|O_EXCL`, `0600`; a path inside the data or key directory refused) or to standard output (refused for a terminal), so a stalled reader holds no lease. It says in one line on standard error that inklkunn does not encrypt backups. The secret file, `status.json` and the staging directory are never in a backup. **A write that meets a backup's lease** (its lock's record says `<pid> backup`; no column) waits its usual ten seconds and is refused with *This wiki is being backed up; try again in a moment*, on the acceptance page, the view page and through the API (`busy` with `reason` `backed-up`), never the general busy, and an act queued behind it is told the same. A start of `serve` or `backup` removes a staging directory a killed backup left. Two new dependencies, measured in the ledger: `hmac` 0.12 and `tar` 0.4 (without default features): 210 → 213 crates. New messages: `outcome.backup`, `outcome_note.backup`, `problem.backup.detail`.
- **O-T2: `inklkunn restore --from <file | ->` (RFC 012 D-3).** Into `INKLKUNN_DATA_DIR` and `INKLKUNN_KEY_DIR`, each empty or absent, so the keys land where `serve` looks. The archive is read to its end into `<data>/.restoring/` (`0700`, a marker first) **as untrusted input, by this program's own code and never the tar crate's `unpack`**: a path that is absolute or holds `..`, a link, a device, a fifo, a duplicate, a name beyond the bound, an entry the layout does not know: refused, naming it; sizes bounded as they are read by the room the data directory has. Then **the manifest's HMAC first** (another secret, a changed byte or a manifest rewritten to match: *this backup was not made with this server's secret file, or it was changed after it was made*), every named file present with its size and SHA-256 and none unnamed, the store opened with `trusted_schema` off (a newer schema refused naming both versions, an older one left as it is for `serve` to migrate), **every session removed, every API token revoked and the write-lease records cleared in one transaction**, `prikk verify` on each repository (a wiki the manifest names as flagged stays flagged), and only then the move into place. A restore that is killed leaves `.restoring/` (and a marker that names what it had moved); **`serve` and `backup` refuse to start over it** (*a restore did not finish: run `inklkunn restore` again*) and the next restore clears it first. It ends with D-3's summary.
- **O-T3: the rehearsal (RFC 012 D-4) is a test.** A deployment with pages, a view, a hide, an import's history, accounts, an API token and keys is backed up while its server runs and **a write waits for the backup's lease**, restored into fresh directories under the same secret, served, and shown the same wiki (pages, history, the views as views, the hide hiding), with no session and no live token, the accounts signing in again, a proposal accepted and sealed under the restored keys and `prikk verify` passing; and the archive goes through an encryptor and back unchanged.
- **A-T4 (0.6.0; RFC 011 D-5, D-6): a file has a page, and one file can be taken down.** *The page* `/{slug}/-/attachment/{path}`, on the application origin and under the page's read check (a wiki that is not there, one the person may not read and a file that is not there are one not-found), says the file's name, size and type, shows an image from the content origin, **states the licence and the attribution its sidecar gives as escaped text** (an address in them is text and never a link; with no licence of its own, the wiki's is said), links the change that last wrote it, and, to the people who moderate, offers *Hide this file* and *Propose removing this file*; **a hidden file's page is its tombstone and nothing else** (no size, no preview, no sidecar). No byte of the file is read for it. Every image in a page now leads to it, and **a link to a file that is no image, a `[[file.pdf]]` or a Markdown link as the BookStack converter writes one, leads to it and never to the bytes** (the renderer has a hook for a link to a file; a name no file has is the missing page it was). *The per-file hide*: `/{slug}/-/attachment-hide/{path}` (web only, the `moderate` rung) records, in **one act**, the hide of the file and of its sidecar, each as the record of a page revision whose reference is its path (the record the store has always kept: no migration, schema 19, and a test shows the 0.5.0 release binary opens, serves and exports a store written after one). **It is allowed at the tip**: an attachment is not a page, RFC 006 D-8's rule is unchanged for pages and a hide of a page's path at the tip is refused as before. **The one reader asks a file's own path:** a hide of one file hides that file and nothing else its change wrote (before, any record of a change hid every page and file the change wrote, so an import's image could never be hidden while a page was current), a hide of the change or of a page of it still hides every file it wrote, and a file's record is not the change's content in the change's own surfaces (an import's diff and pages are not blanked by one image). The file route answers `410`, the embed is a tombstone, the page about the file is its tombstone, and **an unhide from either row of the act takes both records back**; the moderation log says *The file {name}*, never the record's kind. *The removal proposal*: a proposal may now **remove `attachments/{path}` together with its `{path}.meta.yaml`** and nothing else under `attachments/` (refused: a sidecar alone, a file without the sidecar its base has, any write, a name no file has), through `/{slug}/-/attachment-remove/{path}` (which names the pages that show or link to the file and sends the proposal for review) or the API; it is reviewed and accepted under the rules in force, and the acceptance applies it to a moved tip byte for byte (an overlap, never a loss, when the file changed or gained a sidecar since). The link graph's backlinks now name **the pages that embed an attachment or link to it** (wiki embeds, Markdown images and Markdown links; a file the tip holds is no wanted page), and **a proposal's page says which files it removes and names those pages**. *The export* leaves a hidden file and its sidecar out and counts them by reason in the manifest (`inklkunn.tombstones.files`, never a path: N-4); a removed file is simply not at the tip. INV-13: the file route and the page are one row of the table, `attachment`, with its item in the readiness proof's hide steps (an image brought in by `wiki import-folder`, hidden through its form, checked hidden and shown, the tombstone in the page that shows it, the unhide), and the BookStack step of the 0.5.0 proof takes the import's image down on a real prikk: one image hidden while every page of the import is current, the `410`, the tombstone, the export, the unhide, the removal proposal accepted and the refusals.
- **A-T4 (0.6.0; RFC 011 D-5, D-6): a file has a page, and one file can be taken down.** *The page* `/{slug}/-/attachment/{path}`, on the application origin and under the page's read check (a wiki that is not there, one the person may not read and a file that is not there are one not-found), says the file's name, size and type, shows an image from the content origin, **states the licence and the attribution its sidecar gives as escaped text** (an address in them is text and never a link; with no licence of its own, the wiki's is said), links the change that last wrote it, and, to the people who moderate, offers *Hide this file* and *Propose removing this file*; **a hidden file's page is its tombstone and nothing else** (no size, no preview, no sidecar). No byte of the file is read for it. Every image in a page now leads to it, and **a link to a file that is no image, a `[[file.pdf]]` or a Markdown link as the BookStack converter writes one, leads to it and never to the bytes** (the renderer has a hook for a link to a file; a name no file has is the missing page it was). *The per-file hide*: `/{slug}/-/attachment-hide/{path}` (web only, the `moderate` rung) records, in **one act**, the hide of the file and of its sidecar, each as the record of a page revision whose reference is its path (the record the store has always kept: no migration, schema 19, and a test shows the 0.5.0 release binary opens, serves and exports a store written after one). **It is allowed at the tip**: an attachment is not a page, RFC 006 D-8's rule is unchanged for pages and a hide of a page's path at the tip is refused as before. **The one reader asks a file's own path:** a hide of one file hides that file and nothing else its change wrote (before, any record of a change hid every page and file the change wrote, so an import's image could never be hidden while a page was current), a hide of the change or of a page of it still hides every file it wrote, and a file's record is not the change's content in the change's own surfaces (an import's diff and pages are not blanked by one image). The file route answers `410`, the embed is a tombstone, the page about the file is its tombstone, and **an unhide from either row of the act takes both records back**; the moderation log says *The file {name}*, never the record's kind. *The removal proposal*: a proposal may now **remove `attachments/{path}` together with its `{path}.meta.yaml`** and nothing else under `attachments/` (refused: a sidecar alone, a file without the sidecar its base has, any write, a name no file has), through `/{slug}/-/attachment-remove/{path}` (which names the pages that show or link to the file and sends the proposal for review) or the API; it is reviewed and accepted under the rules in force, and the acceptance applies it to a moved tip byte for byte (an overlap, never a loss, when the file changed or gained a sidecar since). The link graph's backlinks now name **the pages that embed an attachment or link to it** (wiki embeds, Markdown images and Markdown links; a file the tip holds is no wanted page), and **a proposal's page says which files it removes and names those pages**. *The export* leaves a hidden file and its sidecar out and counts them by reason in the manifest (`inklkunn.tombstones.files`, never a path: N-4); a file the index cannot say whose it is (so it cannot be told from a hidden one) is left out too and counted as withheld (`inklkunn.files_withheld`, a count); a removed file is simply not at the tip. INV-13: the file route and the page are one row of the table, `attachment`, with its item in the readiness proof's hide steps (an image brought in by `wiki import-folder`, hidden through its form, checked hidden and shown, the tombstone in the page that shows it, the unhide), and the BookStack step of the 0.5.0 proof takes the import's image down on a real prikk: one image hidden while every page of the import is current, the `410`, the tombstone, the export, the unhide, the removal proposal accepted and the refusals.
- **A-T5 (0.6.0; RFC 011 D-7): the words of the page about a file and of the two ways down**, in English and Japanese, with their rows in the glossary: the page's heading, name, size, type, preview text, the download sentence and its link, the licence (the file's or the wiki's), the attribution and the source, the notes for a sidecar that is hidden or cannot be read, the link to the last change, the two actions, the hide form's sentence, the removal form's sentence, button and summary, the list of the pages that show a file (with its two empty cases), the proposal page's two lines for a removed file, and the log's *The file {name}*. The Japanese is new and goes on the owner's list.
- **A-T3 (0.6.0; RFC 011 D-4, threat model C-6e): a restricted wiki's files and page sources are reached by signed addresses, which closes IS-18 (RR-14).** *The content origin takes no credential:* it asks the authorizer about nobody, never about a session or a token, so a cookie that reaches it (both origins on one host) opens nothing. **A wiki anyone may read** is served there as it is and **ignores `sig` and `exp`**; **a wiki that anonymous may not read** is served there (`/{slug}/-/file/{path}` and `/{slug}/-/raw/{title}`) only for `?sig=<base64url, no padding>&exp=<seconds>` where the signature verifies **for this route, this wiki and this decoded path** and has not expired. *The signature* (`inklkunn-signer/src/content_address.rs`, beside the backup's tag, one secret reader): `K = HMAC-SHA256(key = secret, message = "inklkunn content address v1")`, derived once at start, held in `Zeroizing`, never printed (its `Debug` says nothing); the signature is `HMAC-SHA256(K, …)` over four length-prefixed fields (u32 big-endian): the route (`file` or `raw`, so a signature for a file opens no page's source of the same name), the wiki's id, the **decoded** path (so `my%20notes.txt` and `my notes.txt` are one address) and `exp` in decimal; compared by `hmac`'s `verify_slice` (constant time; a test reads the source to hold it); RustCrypto's `hmac`, already in the tree from RFC 012, no new dependency and no hand-written HMAC (the base64url text form is the one hand-written piece, held to RFC 4648's vectors and to one spelling per signature). *The lifetime:* `exp` is now + 600 s rounded up to a multiple of 300 s, so an address lives ten to fifteen minutes and a view anywhere in a window writes the same address (a browser's `304` works for a restricted wiki too); **an `exp` further than 900 s ahead is a wrong signature**, whatever it verifies as. *Answers:* a missing, wrong, another path's, another wiki's, another route's or too-far-off signature, and an `exp` spelled another way (a sign, a leading zero), is **the absent wiki's not-found, byte for byte** (headers too); **a signature that verifies and is over is `403` *this link has expired; reload the page*** (`file.link_expired`, English and Japanese; checked first, so only a genuine signature can be told it has expired); a server started without a usable secret writes none and the content origin serves no such wiki (the start says so). *The page* of such a wiki (view, permalink) **signs every content-origin address it writes** (each image, and its own link to its source) with one `exp` for the view, is **never kept** (`Presentation::keeps_pages`: not in the derived store, not held for a permalink, and its cache key is its own) and **answers `Cache-Control: no-store`**; its images carry no `loading` attribute (the renderer never wrote one; a test holds it). *Logs:* nothing logs a URI today (checked), and a test holds that no line the operator reads carries an address or its parts. *The seam for the attachment page's preview:* `Signing::query(route, path)` in `inklkunn-web/src/signed.rs`, got from `Services::signing_for(&wiki)` (`None` for a public wiki). *Tests:* `crates/inklkunn-web/tests/signed/main.rs` (criterion 3: a public wiki ignores both parameters; each refusal equal to the absent wiki's; expired and verifying; a percent-encoded spelling; the cookie and a token open nothing; the page's addresses open, the head's link to the source opens, the permalink; never stored; a clock that moves a window writes another address; no key, no address; the log), `content_address/tests.rs` (the derivation against an independent computation, each field bound, the bound, one text per signature, the constant-time source guard) and `read/attachment/tests.rs`.
- **A-T3 (0.6.0; RFC 011 D-4, threat model C-6e): a restricted wiki's files and page sources are reached by signed addresses, which closes IS-18 (RR-14).** *The content origin takes no credential:* it asks the authorizer about nobody, never about a session or a token, so a cookie that reaches it (both origins on one host) opens nothing. **A wiki anyone may read** is served there as it is and **ignores `sig` and `exp`**; **a wiki that anonymous may not read** is served there (`/{slug}/-/file/{path}` and `/{slug}/-/raw/{title}`) only for `?sig=<base64url, no padding>&exp=<seconds>` where the signature verifies **for this route, this wiki and this decoded path** and has not expired. *The signature* (`inklkunn-signer/src/content_address.rs`, beside the backup's tag, one secret reader): `K = HMAC-SHA256(key = secret, message = "inklkunn content address v1")`, derived once at start, held in `Zeroizing`, never printed (its `Debug` says nothing); the signature is `HMAC-SHA256(K, …)` over four length-prefixed fields (u32 big-endian): the route (`file` or `raw`, so a signature for a file opens no page's source of the same name), the wiki's id, the **decoded** path (so `my%20notes.txt` and `my notes.txt` are one address) and `exp` in decimal; compared by `hmac`'s `verify_slice` (constant time; a test reads the source to hold it); RustCrypto's `hmac`, already in the tree from RFC 012, no new dependency and no hand-written HMAC (the base64url text form is the one hand-written piece, held to RFC 4648's vectors and to one spelling per signature). *The lifetime:* `exp` is now + 600 s rounded up to a multiple of 300 s, so an address lives ten to fifteen minutes and a view anywhere in a window writes the same address (a browser's `304` works for a restricted wiki too); **an `exp` further than 900 s ahead is a wrong signature**, whatever it verifies as. *Answers:* a missing, wrong, another path's, another wiki's, another route's or too-far-off signature, and an `exp` spelled another way (a sign, a leading zero), is **the absent wiki's not-found, byte for byte** (headers too); **a signature that verifies and is over is `403` *this link has expired; reload the page*** (`file.link_expired`, English and Japanese; checked first, so only a genuine signature can be told it has expired); a server started without a usable secret writes none and the content origin serves no such wiki (the start says so). *The page* of such a wiki (view, permalink) **signs every content-origin address it writes** (each image, and its own link to its source) with one `exp` for the view, is **never kept** when it carries a signed address (`Presentation::keeps_pages`, asked after the page is written: not in the derived store, not held for a permalink; a page with no image carries none and is kept and served stale as ever, under a cache key of its own) and **answers `Cache-Control: no-store`**; its images carry no `loading` attribute (the renderer never wrote one; a test holds it). *Logs:* nothing logs a URI today (checked), and a test holds that no line the operator reads carries an address or its parts. *The seam for the attachment page's preview:* `Signing::query(route, path)` in `inklkunn-web/src/signed.rs`, got from `Services::signing_for(&wiki)` (`None` for a public wiki). *Tests:* `crates/inklkunn-web/tests/signed/main.rs` (criterion 3: a public wiki ignores both parameters; each refusal equal to the absent wiki's; expired and verifying; a percent-encoded spelling; the cookie and a token open nothing; the page's addresses open, the head's link to the source opens, the permalink; never stored; a clock that moves a window writes another address; no key, no address; the log), `content_address/tests.rs` (the derivation against an independent computation, each field bound, the bound, one text per signature, the constant-time source guard) and `read/attachment/tests.rs`.
- **O-T1 – O-T3, after an independent read (RFC 012).** *A backup is never made that a restore would refuse:* one `validate_manifest` judges a manifest for the writer (before a byte is written) and the restore (after the tag), over the names (`entry_path`, the layout, the depth and length bounds, **directories too**), each entry's shape, the number of entries (at most 1,000,000) and the manifest's size (256 MiB); a name that is not UTF-8 is refused, shown escaped, never renamed. *The reader of an archive is bounded before its tag is checked:* a header time that cannot be added to the epoch no longer panics; what is read between two entries is at most 32 KiB (a GNU long name or PAX record of megabytes is refused after a header's worth, not read into memory); at most 1,000,000 entries; and the room is the file system's less a tenth of it or 64 MiB, whichever is more. *A restore that is stopped after its last rename has lost nothing:* the marker says `complete`, and the next start of `serve`, `backup`, `restore` or any command only removes the staging directory; an **unfinished** restore's moved entries are removed only once the next archive has been read, authenticated, checked and verified (a refused one leaves it as it was). Staged files and directories are made durable before the move, and a key directory's parent after it. *Standard output that is a regular file* (`--to - > backup.tar`) is refused inside the data or key directory and made `0600` (and said) when others could read it. *The key directory* may not be, hold or lie in `.restoring`, `wikis`, the store, a staging directory or the data directory; `wiki create`, `account`, `wiki keys`, `audit export` and the other commands refuse over `.restoring` as `serve` and `backup` do. The creations are free again once the copies are made. A restored store is checked (SQLite's `quick_check`, and no table, index, trigger or view that a fresh store of its version does not have) before its sessions are cleared; the clearing skips tables an old schema lacks. Key records without the key store's header are warned of at backup and refused at restore.
- **O-T4: health, `inklkunn status`, the counters (RFC 012 D-5, D-6, D-8; 0.6.0).** *`/-/health`* checks the store (the wikis can be listed), prikk (one `--version`, at the floor or above) and, when the server can sign, **the key records of every wiki**; the checks are made by **one task at most every ten seconds** and the answer is kept (a thousand probes at once make one check; a request that arrives during a check takes its answer; a check that does not end in five seconds is the answer *not answering*). **`ok` is `200`; `degraded` is `503` only when the server cannot serve at all (the store, prikk); a wiki missing its key records is `degraded` with `200`**, so that one wiki never makes an orchestrator restart a server whose others are fine; the body is the one word, no wiki, no path, no count, and it is the liveness probe it was. A change of the answer is one line of the log. *`inklkunn status [--config FILE]`* lists every wiki: prikk's format as the repository's own marker says it and as the store recorded it, the verification state, whether it is flagged and why (RECOVERY.md's words), whether its writes index is queued or being built, and whether its key records are present (**a wiki whose key store is missing says exactly: *the key records of wiki X are missing: restore the key directory from a backup (KEYS.md); re-keying is not available yet***, and the log says it once per wiki, in the same words). It reads the store **with a connection that cannot write** (a store at rest is opened `immutable`, so that the command, run by another user, never makes the `-wal` and `-shm` files that user would own) and each repository **without a lease**: the one file it opens is the format marker, and no prikk process starts. *The counters* (admissions, refusals by kind, acceptances, the builder's queue, prikk calls) are written every ten seconds to `<data>/status.json` (a temporary file in the data directory, `fsync`, rename; `0600`; counts and the ids of the queued wikis, nothing else; not in a backup; removed when the server stops cleanly and a leftover temporary file cleared at the next start); `status` shows them with their age, and **a file older than a minute says the server may not be running and shows no count as current**. *A wiki whose key records are missing refuses a change in the contributor's own words* (new `AcceptFailure::KeysMissing` and `ViewFailure::KeysMissing`, asked of an account by the server's acceptor before the signer): *this wiki cannot take changes until the operator restores its keys*, on the acceptance page, on the page that makes a view, and in the API as `unavailable` with `reason` `keys-missing`; three catalog messages in English and Japanese with their glossary rows (the Japanese is new and awaits review). Proposals, comments and reads are served as before. New in `inklkunn-prikk`: `counters` (process-wide counts of the admission gate and of the prikk processes started); in `inklkunn-store`: `backup::read_facts_read_only`. No schema, no migration, no new dependency.
- **O-T5: the log carries no content (RFC 012 D-7; threat model C-19d).** Every line the server writes at run time is **one logfmt line** (`level`, `event`, the wiki's id, the request's id, a kind), hand-written, with values escaped (a quote, a backslash, a line break, a space, an `=`), no new dependency. **The type is the rule**: the event, the kind and every word of a line are `&'static str` (all in one vocabulary file the literal-text gate passes), so no page text, comment, name, address, path, query, error text or secret can be given to a line; an error is logged by its **kind**, which is chosen from its variant and never from its text (`log_kind()` on `StorageError`, `StoreError`, `AuthError`, `ConfirmError`, `ReadError`, `Cause`, `ProposalError`). **Every log call of the server that interpolated a cause or an error was changed** (about a hundred, in the web crate's pages, API, sign-in, accounts, views, policy, moderation and acceptance, in the follow-up and writes-index workers and at start; prikk's messages, a lock's path, a history's text and the files named by a refusal are gone from the log). **A request leaves one line**: its route's declared pattern (`/{slug}/-/proposals/{id}`, never the address asked for), its status and its time, under an id that every other line of that request carries, on the task and on the blocking threads it runs work on. The capture test runs the end-to-end flow on a real prikk with planted markers (a page, a comment, a name, an email address, a path, a query shaped like a signed address and a prikk refusal naming a planted path) and fails on any of them, on an address, a host or a session, in any line. The start-up banner and the start-up notes (`serve`'s first lines, `backup`'s and `restore`'s own words on the operator's terminal) are the operator's report on their own terminal and are not these lines.
- **O-T6 (0.6.0; RFC 012 D-9): the book has an operator's guide.** Five pages under *The operator's guide* in `docs/src/SUMMARY.md`: `operator-guide.md`, whose first lines say **word for word** that it is for evaluation and private deployments and that a public deployment waits for 0.7.0's removal procedure, the assistive-technology test and an external security review (and that the guide is English only); `operator-hosts-and-proxy.md` (the two hosts and their DNS; **the content origin under the application's registrable name** and how the server decides it, without the public-suffix list: the same scheme and the same host, or one a subdomain of the other with a parent of at least two labels; siblings and unrelated names get `cross-origin` images, and the operator's two choices; the proxy, TLS, `Host`, `X-Forwarded-For` and `INKLKUNN_TRUSTED_PROXIES`; **the proxy's access log holds addresses and paths, and on the content host the `?sig=…&exp=…` query that is a credential for ten to fifteen minutes, so the proxy must not log the query of the content host**, with an nginx sketch and the error log's request line; the liveness probe's `Host`); `operator-running.md` (the settings file, the secret, installing, the first wiki and the first invitation, the data directory's layout, a service unit checked with `systemd-analyze verify`, the container with the three confinement settings and the four additions); `operator-backup-and-restore.md` (what a backup holds and does not, including `<id>.import-report.txt`; the encryption pipe with `age`; a restore step by step and its summary explained, **with the guide's own extra warning that moderation hides, restrictions, protections, role grants and invitations are as at the backup's time**, so that a used invitation can be used again until it expires and a hide made since is gone; the rehearsal into scratch directories; **the secret kept apart from the backups and as carefully**; a per-file hide bound to the change that last wrote the file; upgrading: back up first, with the new binary); and `operator-watching.md` (health, `inklkunn status`, the counters and the log, from RFC 012 D-5 – D-8). `docs/src/index.md` points to it. *Test:* `crates/inklkunn/tests/operator_guide.rs` holds the first lines word for word, that every page is in the summary and every link and anchor leads somewhere, that every `INKLKUNN_*` the guide names is in the settings table and in the configuration file's list, that every command and flag it names is the command line's, that the sentences it quotes of the program are the program's, and that the sentences a deployment must not lose are there. No new message, no new dependency, no code change.
- **A-T4 fixes (0.6.0; the security read of RFC 011 D-6).** *A takedown is not undone by a rewrite*: the operator's `wiki import-folder` **refuses, by name, a path (file or sidecar) that carries a hide of one file in force**, whether the file is there or not, until it is unhidden; this is the limit of the hide, which is bound to the change that last wrote the file (a proposal writes no attachment and `import-bundle` makes a new wiki, so the import is the only write into an existing wiki). *A sidecar is hidden whenever its file is*, whoever wrote it, on the page, in the export and in the one reader. *The moderation log's HTML names a hidden file only to the `moderate` rung* (everyone else reads *A file*, with no address that names it; the API log never carried a path). Sidecar values lose bidirectional controls and other invisible format characters; the wiki's licence is said only where the note says none (never in place of a hidden or unreadable note); a hide of a change that wrote only files, made by the form for a change, counts and cannot be made again; the act reads the file again after its records are written and says the records changed when its writer moved; an acceptance on a moved tip compares the bytes (SHA-256, up to 64 MiB) and not the size; a removal of a path the base does not have is refused when it is made; the removal form carries the tip it was shown at and proposes nothing for another; the records of a change are read once and judged per path in memory; the tip listings held are bounded per wiki.
- **N-8 (the 0.6.0 build's N round; RFC 012 D-3): the restore's summary says what rolls back, in the program.** After D-3's sentence the summary has a second line, a program constant (`restore::ROLLBACK_SENTENCE`) and always its last: *Moderation hides, restrictions, protections, role grants and invitations are as they were at the backup's time: a hide or a restriction made since is gone, a grant taken away since is back, and an invitation used since can be used again until it expires. Check them.* The operator's guide quotes it word for word in the summary's example, and `operator_guide.rs` holds that the guide has it and that the program has it. Invitations are append-only and have no withdrawal in the product, so a restore takes none away; the words are enough.
- **N-9 (RFC 012 D-2, D-3): a backup has an id.** 128 random bits (read from `/dev/urandom`, no fallback) as 32 lower-case hex digits, in the manifest's new `backup_id` field, so **the HMAC covers it**: an archive whose id is changed is refused as not authentic, and a signed manifest whose id is not 32 hex digits is refused by the one judge (`validate_manifest`) for the writer and the restore alike. `backup` prints `backup id: <id>` as the last line it says; `restore` prints `(backup id: <id>)` beside the backup's time in its summary. No instance id: an id names a backup and nothing of the server it came from. *The manifest format gains the field without a version bump:* no release has the format (`inklkunn-backup/1` is in no tag, 0.5.0 included), so there is no archive of the old shape to read; a manifest without the field is an unknown shape and is refused as any manifest of another shape is.
- **N-10 (RFC 012 D-3): an empty `lost+found` does not make a directory not empty.** A file system's own `lost+found`, when it is an empty directory at the top of the data directory or of the key directory (outside the data directory or inside it), is left where it is and does not stop a restore; with anything in it, or as a file or a link, it is the operator's and is refused as any entry is. **A refusal for a directory that is not empty names up to five of the entries that make it so,** in byte order, each escaped as a hostile name is everywhere else in this program (a name is operator-visible only, on a terminal), and says how many more there are (`it holds `a`, `b`, `c`, `d`, `e`, and 3 more`).
- **N-11 (RFC 012 D-1): the free-space check counts the archive too** when `--to` is a file on the data directory's file system (the same `st_dev`): the check asks for the staged copy's size and the archive's, which is as large, and the refusal says so. Standard output, and a file on another device, are asked for the copy alone, as before; a device that cannot be read counts the archive (the safe way to be wrong).
- **N-12 (the 0.6.0 build's N round; RFC 012 D-4): real pipes and a real kill, in the release rehearsal, by a script.** `scripts/rehearse-operations.sh` (bash, `set -euo pipefail`) makes a wiki with a page; starts `serve`; runs `backup --to - | age -r … | age -d -i … | restore --from -` into a fresh volume (the encrypted archive kept, and the backup id the backup says last is the one the restore says back); runs a second `restore` into another fresh volume and **kills it with SIGKILL** while it is reading the archive (the first half of the archive goes in through a pipe that then stalls, so the kill lands mid-way by construction, with the store already staged), checks that `.restoring/` is left and that `serve` refuses over it (*a restore did not finish*), runs the restore again; then starts `serve` on each restored volume, and reads `/-/health` (`ok`) and the page. It runs against **a container image** (`INKLKUNN_IMAGE`, the engine in `CONTAINER_ENGINE`; named volumes, the three `--security-opt` settings of the confinement check, user 10001 and prikk on `PATH` asserted) or **a built binary** (`INKLKUNN_BIN`, with `INKLKUNN_FLAGS` such as `--dev-unconfined`), and prints the logs of the step that failed. `release.yml`'s rehearsal mode runs it in the `image` job (amd64; the job's timeout is 10 minutes now) against the image the job built, after the confinement check and before the push; **`age` is installed there from a pinned release** (`AGE_VERSION: 1.3.2`, `AGE_SHA256_X86_64: cbe24006…ac10`, checked with `sha256sum -c` before it is unpacked; the digest was measured on the downloaded asset and equals the one GitHub records for it). No test exemption of the spawn gate: the script spawns nothing inside the program's tree, and `tools/boundary-check` is untouched. `docs/RELEASING.md`'s dry-run step says so.
- **N-2 (0.6.0's N round; M69): a lost format marker is flagged on every supported prikk.** M69 read prikk 0.59.0's sentences for a lost marker, and 0.54.0 – 0.58.0 say another one that it did not: over a repository whose `.prikk/FORMAT` is removed, `status`, `log`, `verify` and `doctor` all print, on stderr with exit 1, `error: i/o error: required root-relative file is absent: FORMAT`. **Measured** on the real binaries (0.54.0, 0.55.0, 0.57.0 and 0.58.0: the same line on all four), and it classifies as a damaged marker that names no number, like the others, from that sentence **whole and only it**: a different file name, reason or kind of file, more words, a second line or a report on stdout is no marker error (a page titled with the sentence never turns another refusal into one). The wiki is flagged and recovery stops at `format-marker` on every supported prikk, as it already was on 0.59.0. Tests: one per version family (0.54.0 – 0.55.0 and 0.57.0 – 0.58.0) and one for the whole-sentence rule, each killed by a changed match. No message is new and no test needs prikk.
- **N-17 (0.6.0's N round; PK-93): a key's adoption is read back.** prikk's `trust maintainer add` does not check that an id belongs to its public key, and inklkunn chooses the ids, so `Writes::trust_maintainer` (the one place the pairing is made, for a wiki's creation, a key's rotation and a retirement's undoing) now reads `trust maintainer list` after the add and refuses, as a damaged adoption (`SignerError::Damaged`, naming the id and whether it is missing or listed with another key), unless the id is listed with **exactly the public key given**. A list that cannot be read is that read's own error, and the adoption is not taken as made. Cost: one `prikk` read beside the add. Tests (a stand-in prikk, so none needs prikk): the honest path (an add, then the read, in that order, alone and beside other keys), a list with another key under the id, with the right key under another id, without the id and empty, a list that is no report, of another schema or refused, and an add that prikk refuses (no read). Ledger PL-19's ruling says it is done.
- **N-1 (0.6.0's N round; M67): a page that has an imported change says so where it is read, from the writes index and the held log.** The notice of the history page (*Imported from {origin} on {date}.*, the state of the checksums, the licence when it is the admin's word; the same three messages, no new one) now stands above the body of a page's own view (`ReadService::page_import`, `PageImport`). **The rule:** one of the changes that wrote the page's path, followed back from the view's tip through the writes index as the index's own reader follows a path (a pure rename is followed under the path it came from; a removal and the changes before it are the page's too, as the history page lists them), is a change whose message records an import (the provenance the history page reads), looked up in **the log window held per tip**. The newest imported writer's notice is the one said. **Not read:** no `touches_of`, no `show` of the view's own. **When the index cannot decide** (it does not reach the tip yet, more may-have-written changes than it lists, an import that may or may not have written the path, a log longer than the window's bound) the notice is **omitted and nothing is claimed**, and that lasts only while the index is built, a few views, never for good: the request builds the index on within its one-second budget and the next goes on. **Cost per view** (also in the rustdoc of `read/imported.rs`): after the tip's own read, a wiki whose log holds no import costs the log window of the tip (one `log` of 200 blocks per tip, and one more of up to 10,000 for a log longer than 200, because an import may be older than its first 200) and **nothing else**; a wiki whose log holds an import adds the writes index brought to the tip within a request's budget (kept for ever: one `show` per block that the index did not hold), then at most 512 indexed lookups of the store and no prikk call; once the window and the index are held a view makes **no call of prikk's**, and a new block costs one `show` and one `log` per tip. Nothing is cached per view. Tests: an imported page, a page made after the import, an imported page edited later (and the newest of two imports), an imported page renamed, the index not built to the tip (omitted while it settles and then there), an import that may have written the page (not called absent), an import older than the first window, the calls of prikk per view (none once held), and, through the router, the notice in both languages, after later edits, and none for a page made after the import, a wiki never imported or a folder import.
- **N-3 (0.6.0's N round; A-T3 L-1): a restricted wiki's embed on a server with no content-address key is the note *this file cannot be shown here*, never an unsigned address.** `Services::signing_for` now says `Signing::NoKey` for a wiki anonymous may not read when the server has no key (it said nothing, and the page wrote the plain address of the file, which the content origin refuses: a broken image). Such a page writes **no address of the content origin at all**: the image embeds are the note (`file.embed_unavailable`, the class `embed-note-unavailable`, `NoteKind::Unavailable`, `EmbedNote::Unavailable`, `Presentation::attachments_withheld`), the page about a file shows the note in place of its preview or download, and the head's link to the page's source is left out. The page's cache key is `|unsigned`, so it is never the row of a signed page (a server later started with the key), and it is kept as any page with no signed address. A public wiki is unchanged. RFC 011 D-7's list names the fourth note. Test: `tests/signed`, a restricted wiki on a server with no key (the page, its older version, the page about the file). New message: `file.embed_unavailable` ("This file cannot be shown here." / the Japanese in the glossary).
- **N-4 (0.6.0's N round; A-T4 M-3 made whole): a hidden file's name is the moderate rung's alone, on every surface.** *The audit:* the surfaces that could carry a file's name are the moderation log (M-3, as built), **the change view's list of what a change did** (it said *an attachment or another file*, with no name, for a hidden file too: now a file that moderation hides **in that change** is `Subject::HiddenFile` and reads *Added a file (hidden)*, and the moderate rung alone is told *Added the file tray.png (hidden)*; a file and its sidecar are one entry, as before; one function, `file_words`, says it, and its rustdoc is the table of every surface and what it says of a file), **a removal proposal's page** (*Removes the file {name}* and the link to the page about the file: now *Removes a file (hidden)*, with no link, unless the reader may moderate; a hiding that cannot be asked is read as hidden) and **the summary its draft starts with** (listed to everyone by the proposals' lists, feeds and API: for a hidden file the draft is *Remove a file that is hidden*, unless the person may moderate), and **the export's manifest**. The API (`getRevision`) never names a file, hidden or not, for every reader; the history of a page, the recent changes and their feeds, the proposals' lists and feeds and the inbox name pages only (a path that is not a page is not listed); the lists of the pages that embed a file name pages. *The manifest:* `inklkunn.tombstones.files` is now a list of `{reason, count}` (the files left out, counted by the reason they were hidden for) and `inklkunn.files_withheld` a count, **never a path**: an export is made to be carried to another wiki (RFC 007), which has no moderate rung over this one. The manifest's schema is wiki-commons' `0.4` and is unchanged (these are members of inklkunn's own key, new in this release, and the importer reads only that `tombstones` is there). The guide's sentence that a manifest names hidden files and must not be published is gone (`docs/src/operator-backup-and-restore.md` now says it names none), as is the same claim in the A-T4 entry above; INV-13's attachment row (threat model) lists the names. New messages (seven in the change view, three on the removal): `change.file_plain`, `change.file_hidden`, `change.file_hidden_named`, `change.did_hidden_added`, `change.did_hidden_edited`, `change.did_hidden_removed`, `change.did_hidden_moved`, `attachment.remove_summary_hidden`, `proposal.removes_hidden_file`, `proposal.removes_hidden_file_note`. Tests: `tests/tombstones/names.rs` (the change view, the API, the lists and feeds, the removal's draft and page, each as a reader, a contributor and the moderator), and the two export tests that named the files now assert that no name is in the manifest.
- **N-5 (0.6.0's N round; A-T4 decision 2): the removal of a file meets the protections of the pages that show it.** A protection asks a rung of whoever accepts (and a review), and a file has no title, so a page's protection did not reach the file it shows: a maintainer could remove, by proposal, the image of a page only an admin may change. Now the acceptance asks the protections of the pages **at the tip, as it is then**, that embed or link to a file the change removes, with the pages the change touches (`ProposalService::protected_paths`, `BaseSource::embedding_pages`, `ReadService::embedding_pages_of`, from the link graph the removal's review already names), and the strictest decides, as for any change; it is asked early and again under the lease, so **a protection set, or a page that began to show the file, between the proposal and the acceptance holds the removal**, and a page that stopped showing it no longer guards it. The refusal is the protection's own (it names the page, or the namespace that covers it, its reason and what it asks). The removal's form and the proposal's page say what is asked before it is accepted (the one protections display). A file shown by so many pages that the graph's list for it is full (500) is not decided: the acceptance is refused, never passed. Tests: `acceptance::tests::protections` (a protected page, an unprotected one, a protection of another page, a namespace, a protection set between the proposal and the acceptance, a page that stopped showing the file), and `tests/tombstones/attachment.rs` for the two displays.
- **N-6 (0.6.0's N round; A-T4 decision 4): the two actions on the page about a file are offered to whoever may take them.** *Propose removal* was shown to the `moderate` rung while its route's guard is `propose` (a contributor reached the form only by typing its address), and is now offered to whoever may propose, by the very question the form asks (`Ctx::may_wiki(Action::Propose)`); *hide this file* stays the `moderate` rung's, and the way back from a hide (the log) too. A control is never offered to someone its route would refuse, and never withheld from someone it would serve. Test: `tests/tombstones/attachment.rs`, nobody signed in, an observer, a contributor and the moderator, on the page of a file and of a hidden file, each offer checked against the route it leads to. No new message.
- **N-7 (0.6.0's N round; A-T4 decision 7): the refusals of a file's removal say what is wrong, each in its own sentence.** They all came out as `Invalid::PathOutsidePages`, whose words are *the form was not complete*. Five `Invalid` values now say it (each with its stable API word, `attachment-write` being the one the API can answer): **a sidecar alone** (*A file's license note is removed only with its file.*), **a file without the sidecar the base has** (*A file is removed together with its license note, and this file has one that the proposal does not remove.*), **a write under `attachments/`** (*Files cannot be added or changed by a proposal yet. A proposal can only remove a file.*; the API's propose route says it too, for a write), **a path the base lacks** (*This file is not in the wiki as the proposal was written, so there is nothing to remove.*) and **a path that is not the name of a file** (*This is not the name of a file of the wiki, so it cannot be removed.*). A rename of a file is still the page rule's. New messages (English and Japanese, glossary rows in catalog order): `invalid.attachment_write`, `invalid.attachment_sidecar_alone`, `invalid.attachment_sidecar_left`, `invalid.attachment_not_there`, `invalid.attachment_name`. Tests: `proposal::tests::files` (each case returns its own refusal, at the draft, the submit and the revision), `proposals::words` (each sentence, both languages, none the generic one), and the API's reasons-tie.
- **N-14 (0.6.0's N round; RFC 012 D-6): authorization comes before the keys' question.** The server's acceptor answered *this wiki cannot take changes* to **any account** of a wiki whose key records were missing, before the acceptance's own authorization, so a refusal told an account that may not accept something a sound wiki would not tell it (the API's accept endpoint reached the question first; the page already asked the rung before). `ProposalAcceptor::with_keys_check(check)` now holds the question, **asked after the act's authorization and before anything else is read or the lease is taken**, for an acceptance and for a view's creation: an account that may not is told *not allowed* (or its restriction), as on a sound wiki; only one that may learns *keys missing*. The wrapper in `serve/` that asked it first, `Keyed`, is now `Counted` (it only counts the acceptances signed: a name means one thing). *Tests:* the core's two (`a_wiki_without_keys_tells_so_only_to_an_account_that_may_accept` and `…_create_a_view`: the same answer with and without keys for a contributor, a bystander and an anonymous visitor, `keys-missing` for the one who may, nothing recorded, the signer and the lease never touched), and the end-to-end keys-gone test, in which a contributor's API token is told the same `403` without the keys as with them.
- **N-15 (0.6.0's N round): a wiki without its keys answers `unavailable` with no `Retry-After`.** Asking again helps only after the operator has acted. The code stays `unavailable` and the reason `keys-missing`; the answer's header, which every `unavailable` carried, is exempted for this reason (`Problem::without_retry_after`); an `unavailable` that a wait mends (the store or the repository could not be used just now) and a busy wiki still say when to ask again. *Test:* `keys_missing_is_unavailable_and_does_not_say_to_retry_where_the_other_unavailable_answers_do`, and the end-to-end keys-gone test checks the header too.
- **N-16 (0.6.0's N round; RFC 012 D-7): the request line names the method.** `level=info event=request request=<id> method=GET route=/{slug}/{title} status=200 ms=4`. The method is one of **`GET`, `HEAD`, `POST`, `PUT`, `PATCH`, `DELETE`, `OPTIONS`, or `other`** for any other (a client may send any token as its method: the log has one word for all of them, never the client's), from `logline::vocabulary::method`. `docs/src/operator-watching.md` shows the line. *Tests:* `logline/tests.rs`, `request_log/tests.rs` (a method of the client's own making is `other` and never written) and the capture test of the end-to-end flow.

## [0.5.0] — 2026-11-27

**Wikis can now come in with their history, and leave with it.** `inklkunn wiki import-bundle` makes a **new wiki** from a Portable Wiki Bundle (wiki-commons' format; a folder; unpack an archive first): MediaWiki and BookStack exports come in through wiki-commons' own converters, run by the operator, and an inklkunn export comes back in, **claims included**: a wiki's claims and sources arrive after its history, with their anchors and their links, **unsettled** (a community status, a review day and an availability are only a curation proposal's to set, so the import does not set them: the dry run, the report and the new wiki's history say how many were left out, and a curation proposal sets them afterwards like for any claim). The wiki appears **only when the import is complete** (a killed import leaves nothing a reader can see, and `wiki discard-unfinished` removes what it left), and **it is checked before anything is written**: a checksum that lies, a missing or extra file, a link, a path that escapes, a licence the wiki cannot take, an e-mail address among the people, a history that breaks its own order, or a bundle over the revision cap is refused **by name** and writes nothing (`--dry-run` prints the plan, `--leave-out-incompatible` leaves out exactly the files whose licence cannot be taken, `--no-history` imports the pages as one change). **Every revision of the bundle's history becomes a change of its own**, so *Who wrote this?* and the history work as they do for any wiki, and each says **what it is**: *Imported. Originally by {name}, {date}* (the other wiki's name is text, never linked to an account here, and its date is always said to be the *original*), with a notice under the history naming the wiki it was imported from, the day, and whether the checksums were checked. Imported changes do not count as anyone's participation here.

**The export carries the history.** `wiki export` now writes one wiki-commons history file for every page: a record for **every revision with its text** (revision, parent, time, author, summary, type, content, and the digest of the text), renames and removals included, and a `sha256sums.txt` for the bundle. **What moderation hid is never in it** (a hidden text is withheld, and a hidden summary or author is left out). The export of a wiki passes wiki-commons' own `validate_bundle.py` with no errors.

**Links to other wikis.** A wiki can have an **interwiki map**, `governance/interwiki.yaml`, the third file of its rules: a prefix and an `https` address with the page's title put in (`[[wikipedia:Compost]]`). It is changed **like the rest of the rules**: a proposal, written through the policy form in rows (never as a file), accepted at the rung the rules name, and refused by name when a template could lead anywhere unsafe, a prefix is how some pages of the wiki begin, or a new page's title begins with a mapped prefix. One wiki has one map, read from the default version, so the same link leads to the same place on every page and every permalink. The export and the import carry it.

**The API** pages every list with `Link: <…>; rel="next"`, lists a wiki's proposals and a proposal's comments (`listProposals`, `listProposalComments`), has an Atom feed of proposals, and names its description in `site.json` and in every page's head. **Nothing hidden shows in any of them.** The release now publishes the crates to crates.io (its rehearsal proves they can be published), and every release carries `wiki-commons.yaml`, the project's self-assessment against the wiki-commons conformance profiles (a claim is `yes` only where a named test shows it).

**Not in 0.5.0.** A bundle is read **into a new wiki, never into one that exists**; **a claim or a source that is retired is left out of an import, counted and said** (retiring is a curation here: nothing may un-retire what a curation retired and nothing may write it silently; a claim that cites a retired source, or names a retired claim, is refused by name); **attachments are kept, exported and imported but not yet served: no route gives one to a reader, so the images of an imported page do not show** (planned with the content origin, and first in the next plan); **an imported page says it is imported in its history and in recent changes, not on the page itself**; no pseudonymizing of an imported wiki's people; the MediaWiki converter writes no renames and no interwiki map, and BookStack has no history to bring, so those come in as their converters made them; no webhooks or rate-limit headers in the API; no discussions page; no native cross-wiki links beyond the map; no native Unicode page paths yet; **there is still no way to remove content from the history for good** (planned with the operations work). No person who uses assistive technology has tested the site yet (the about page says so).

**Output changes** (for anyone who reads what the server writes): *the export's history files* have a new shape, field by field in the I-T1 entry below (`rev`, `parent`, `at`, `type`, `content`, `sha256` are new; `block`, `seq`, `kind`, `path` are under `inklkunn`; `authors` is `author`; `operation` is `type`), and **the bundle is larger by the text of every revision**; the manifest's and `site.json`'s `interwiki` hold the wiki's map where they held `{}`; `site.json` has `describedby`; every page's head has `<link rel="service-desc">`, so a page differs from 0.4.0's in that one line; a page of a paged list has a second `Link` header; `GET` on `/proposals` and `/proposals/{id}/comments` answers the lists where it answered `405`; the policy form has a map section and one hidden field, `map_rows`; the release has one more asset, `wiki-commons.yaml`; the JSON report of `wiki import-bundle` is new. **A new refusal:** a page proposal or a rename whose title begins with a mapped prefix is refused (`namespace-mapped`).

**Before you upgrade.**
- **Nothing migrates.** The store's schema stays at 19: 0.5.0 opens a data directory 0.4.0 made as it is, and the wikis behave as before (the upgrade is tested against the 0.4.0 release binary). **Back up the data directory first**, as always.
- A wiki gets an interwiki map only when someone proposes one or an import brings one; until then nothing about its links changes.
- New settings, all optional: `INKLKUNN_IMPORT_MAX_REVISIONS` (default 1,000: the revisions of an import; a bundle over it is refused, and `--no-history` brings its pages as one change) and `INKLKUNN_IMPORT_MAX_HISTORY_MIB` (default 256: the size of a bundle's history).
- Everything that held for 0.4.0 holds: behind TLS, `INKLKUNN_TRUSTED_PROXIES` declared, the secret file readable by the service's user only (SECURITY.md); runtime prikk 0.54.0 or later (0.58.0 tested), bubblewrap and prlimit on the host, or the container image.

**Japanese.** The owner of the inklkunn project has reviewed every Japanese message 0.5.0 adds or changes (41 new and 3 changed: the import's words, the interwiki map and its form, the proposals feed) before this release, and ruled its five new terms: バンドル (bundle), チェックサム (checksums), インポート元 (the wiki a page was imported from, never 出典, a claim's source), Wiki 間リンクの対応表 (interwiki map) and 接頭辞 (prefix).

The entries below are in the order the work landed.

- **B-1 (0.5.0; a defect of M63): `release.yml` loads again, and `pin-check` refuses the class.** M63's new step was named `Every crate packages and verifies (a dry run: nothing is uploaded; …)`: an unquoted YAML value that contains `: `, which makes `mapping values are not allowed here` and **GitHub cannot read the workflow**, so no rehearsal or release could have started (a push run named by the workflow's path and with no job is what it looks like). The name is reworded (no colon). **`pin-check` has a rule for the class:** in every workflow file a single-line `key: value` or `- key: value` whose value is not quoted contains no `: `, does not end in `:` and does not begin with `&`, `*`, `!`, `%`, `@` or a backtick; a `${{ … }}` expression and a trailing comment are taken out first; a block scalar (`run: |`, `>`) and a comment line are not judged; flow collections and quoted values are YAML's own. Planted cases: the exact old line is refused (and fails the real-workflow check when it is put back), its quoted and its reworded forms pass, a block scalar is not judged and a plain value after it is. All three workflows load under PyYAML (a throwaway venv, not a dependency).

- **M63 (0.5.0's R-0): the crates can be published, and the rehearsal proves it.** A dry run of `cargo publish --workspace` on the `0.4.0` tag found that `inklkunn-prikk`, `-auth`, `-fetch` and `-signer` list themselves as dev-dependencies with a `version`, and `inklkunn-signer` lists `inklkunn-core` the same way while `inklkunn-core` depends on it: cargo keeps a dev-dependency that has a version in the published manifest, so the first could not be published. **(a)** The five `version` keys are gone (cargo drops the line when it packages); `cargo deny check` stays green with no change to `deny.toml` (`allow-wildcard-paths` already covers a path dependency, and normal dependencies are not loosened); `docs/RELEASING.md` says which dependencies are the exception and why. **(b)** Each of the nine published crates carries the workspace's `LICENSE`, byte for byte (Apache-2.0 §4(a)); `tools/floor-check`'s `crate_licence` test holds each copy equal to the root's and holds that `cargo package --list` lists it, and fails for a new crate without one. **(c)** `release.yml`'s gates job, in the rehearsal and on a tag alike, runs `cargo publish --workspace --dry-run --locked` (package and verify every crate; nothing is uploaded); the tag run publishes with `cargo publish --workspace --locked` instead of the hand-kept list (cargo orders the crates itself), and with no `CARGO_REGISTRY_TOKEN` it still skips with its notice. **`pin-check` reads `cargo publish --dry-run` as no publication** (judged by command: a line is split at `&&`, `||`, `;` and `|`; a real `cargo publish` chained after a dry run, or on the next line, is still one), with planted cases for each. Nothing is published by this entry; 0.5.0's cut publishes, with the owner's token.
- **X-10 (0.5.0; review of I-T1): two tests that failed once under load are looked into, and what they wait for and say is fixed.** *The upgrade tests' server ports:* `two_free_ports()` (`serve/test_ports.rs`) let both ports go before the old release's server bound them, and the system may lend the same port again to the next test's call, whose server then answers the connection the first test is waiting to succeed (the first test read its log before its own server had written a line: *the 0.2.0 server did not open its signer*). A listener put on the port makes exactly that failure; a CPU load of 73 did not (20 of 20 passed, and 3 whole-module runs at load 60), so this is the one cause found, not one seen in a failing run. A port is now never handed out twice by one process. The signer assertions of the 0.2.0 and 0.3.0 upgrade tests print the server's log, and the wait for the check after a change (`settled`) prints the last verification page it saw, so a failure names what it was waiting on. *The recovery test* `a_debris_warning_beside_an_unfinished_view_creation_…` is not a test fault: it fails when a `prikk` of anyone's on the host ends while recovery lists the processes (the witness reads a process's command line and then its working directory, and a process gone in between is counted as one that might be working in the repository). That is reported to the architect as a defect of `ProcFs`, not changed here. Tests only; no behaviour changed. **The first of the two was a real, Low defect of the recovery's process scan, not a test's:** `ProcFs::processes` read a process's command line and then its working directory, and a process of *anyone* on the host that exited between the two reads (a prikk of another session) was counted as a tool whose directory could not be read, so a plan stopped as `ForeignProcess` for a process that no longer existed (found by the T agent: 1 hit in 2,442 scans beside 8 loops of `prikk --version`, and one real failure of a recovery test under that load). A `NotFound` on the directory now means *gone while it was looked at*, as it already did for the command line; a `PermissionDenied` or any other error stays *unreadable, and foreign*, the deliberate fail-closed answer (a pure `cwd_read`, with a unit test of the three cases and a mutation that fails it).
- **I-T6 (0.5.0; RFC 007 D-10): the self-assessment, `wiki-commons.yaml`, claims only what a named test shows, and every release carries it.** The file at the repository root is in the shape of wiki-commons' `schemas/self-assessment.schema.json` (chapter 16): `subject` (inklkunn, its version, `kind: engine`), `assessed_at`, and the seven profiles at `@0.4` (`core-reading`, `portable-content`, `living-history`, `accessible-authoring`, `many-languages`, `bundle-exporter`, `bundle-importer`), each with every item chapter 16 lists for it. **An item is `yes` only where a named test shows it**, and its note names the test as `<path from the repository root>.rs::<test>`; every `partial`, `no` and `n/a` gives its reason. Of 103 item entries, 38 are `yes` (132 distinct tests are named), and no profile claims more than `partial`: for example `A11Y-4` says plainly that a link to a missing page has its class and the stylesheet draws nothing for it yet, `HIST-11` that the page view does not show when it was last changed, `I18N-6` that `translations` is not read, `XFER-6` that the manifest has no namespaces list (the exported interwiki map, and an import writing the bundle's, are tested, and `MKUP-13` is `yes`). The notes of `WEB-1`, `XFER-15`, `HIST-1`, `HIST-12` and `MKUP-17` were re-read and say no more than their named tests assert. **`crates/inklkunn-core/tests/self_assessment.rs` reads it** (with the markup crate's own YAML reader, which turns an unquoted `yes` or `no` into a boolean) and fails on: a shape the schema (a copy under `tests/fixtures/`, `SELF-ASSESSMENT-SOURCE.md`) does not allow; a status or claim that is a YAML boolean; a subject that is not inklkunn at the workspace's version (so the cut must move the file's version); a profile that is missing, unknown, or whose items are not exactly chapter 16's; a `yes` that names no test, or a `partial`/`no`/`n/a` with no reason; a named test whose file or function does not exist, is not a `#[test]`, or is `#[ignore]`d; a profile claim of `yes` over an item that is not `yes` or `n/a`; and an item that has different statuses in two profiles. Each rule has a planted failure. The test's JSON Schema checker (`tests/support/json_schema.rs`) gains `anyOf` and the `date` and `uri` formats, and still fails on any keyword it does not apply. **`release.yml` attaches the file** to the release (the x86_64 `binaries` job copies it into `dist/`, which the release job uploads beside the tarballs; the rehearsal's artifact `dist-x86_64-unknown-linux-gnu` shows it), and `docs/RELEASING.md` says so and puts the version in the release-candidate steps. *Output changes:* the release has one more asset, `wiki-commons.yaml`; nothing else changes. No new dependency and no new message.
- **I-T1 (0.5.0; RFC 007 D-7): the export's history files are wiki-commons history records, with the text of every revision.** 0.4.0 said it carried history (`contents.history: true`) but each line of `history/<page id>.jsonl` named only the change (`authors`, `block`, `imported_from`, `kind`, `message_readable`, `operation`, `path`, `seq`, `summary`): it had no `rev`, no time and **no text**. Each line is now a record of wiki-commons' `history-record` schema (XFER-7): `rev` (the block's id), `parent` (the record before it in the file, `null` for the first), `at`, `type` (`create`, `edit`, `rename` with `from` and `to`, `delete`, or `revert` for an accepted rollback), `author`, `summary`, and **`content`, the page's full text at that revision, with its `sha256`**; inklkunn's own facts are under one `inklkunn` key. **`at` is the best time this service has for the block, and `inklkunn.at_from` says which** (prikk's log has no time): `sealed` (the end of the acceptance, or of the system act, that made the block: the store keeps it for every block inklkunn made, so a wiki nobody has looked at exports the days its changes were made, not the day of the export), `source` (an imported change's own time: the rule is written, I-T3 fills it), `first-seen` (when a surface first asked for the block, an upper bound; only for a block made outside inklkunn) or `ordered` (the time of the record before it, where its own would run backwards: **within a file `at` never decreases**, as RFC 007 D-2 requires of an import). **The text is read through the one reader of a page's text (`text_at`, RFC 006 J-1) and through nothing else:** a revision whose text moderation hides is `suppressed: ["content"]` with its `reasons` and **no `content` and no `sha256`**, and the next revision's text is whole. A text the index of who wrote each page has not reached yet is **waited for** (the command says so, round by round; a round counts only when the index moved, with a short pause between rounds) and then the export **fails with a sentence and writes nothing**: a bundle is never written with a gap. **A text no index can attribute** (it passes through a block whose effect on the files is not listed, has more possible writers than the index lists, or was moved more often than it follows) is not waited for, since waiting does not settle it, and does not stop the export: its revision is **withheld**, with no `content` and no `sha256` and `inklkunn.withheld` saying why (`opaque-block`, `too-many-writers`, `too-many-renames` or `no-writer-known`; this is not moderation's `suppressed`); the command says so for each one, the manifest counts them (`inklkunn.revisions_withheld`), and the revisions after it are whole when they can be attributed. An index that cannot be built (prikk or the store failing) fails the export with a sentence that names what failed. **A block whose effect on the files is not listed** (a prikk rollback, a merge, a repair) is said in the page's file: the first record after it has `inklkunn.after_untraced` (the block's id), the manifest lists the files that pass one (`inklkunn.histories_after_untraced`), and no record is made up for it. **A page removed and made again with the same id by one block is one file with a `rename` record**, and a page moved out of `pages/` and back by one block is the same page. **A moderation act recorded while the export runs fails it** (*a moderation act was recorded during the export; run it again*), with nothing written. A removed or renamed page has its file, by its last id; **a page no text of which names it by an id is named by its path** (`~` and the path, percent-coded, upper-case letters too so that no two names are one on a file system that ignores case, as XFER-7 allows); the manifest's `history_changes_without_a_page` is now 0 for every page inklkunn made, and `histories_not_written` counts a page whose history file's name would be longer than a file system's (a page whose id cannot name a file, or is shared, is named by its path too: the V round; and so are two pages whose ids are one name when case is ignored, `Ab` and `aB`, so that no two files of a bundle are one on a file system that ignores case: W-3). The same tip is the same bytes twice. **Output changes, for anyone who read 0.4.0's lines:** *new:* `rev`, `parent`, `at`, `type`, `content`, `sha256`, `inklkunn.at_from`, `inklkunn.proposed_by`, `inklkunn.accepted_by`; *moved:* `block`, `seq`, `kind`, `path`, `imported_from` and `message_readable` are under `inklkunn`; `authors` (a list of proposer and acceptor) is now `author` (the proposer, by the account's id as `users.yaml` has it) and `inklkunn.proposed_by`/`accepted_by`; `operation` is `type`; *the bundle is larger* by the text of every revision (a history is refused above 1 GiB of lines as they are written, escapes counted, rather than cut; the files are made, written and dropped one at a time); *new, from the review of the first version:* `inklkunn.withheld`, `inklkunn.after_untraced`, the `at_from` values `sealed`, `source` and `ordered` (`first-seen` is now only for a block no act of this service made), and in the manifest `inklkunn.revisions_withheld` (always) and `inklkunn.histories_after_untraced` (always, a list of the history files); *changed:* **an export's checksums file is `sha256sums.txt`** (wiki-commons' conventional name; the manifest's `checksums` names it and a reader reads the name the manifest gives, never a fixed one; 0.3.0 and 0.4.0 wrote `SHA256SUMS`, which `import-folder` still lists as not imported), and the name of a history file of a page with no id writes upper-case letters as `%XX`. Measured on 500 and 2,000 revisions in the request.
- **I-T2 (0.5.0; RFC 007 D-1, D-4 – D-6): `wiki import-bundle`'s plan and report (`--dry-run`; the run is I-T3's, below).** `inklkunn wiki import-bundle <new-wiki> <bundle-dir> --name <name> [--dry-run] [--bundle-license <SPDX>] [--leave-out-incompatible] [--no-history] [--lang <tag>]… [--visibility …] [--config <file>]` reads a Portable Wiki Bundle (a directory) and **judges everything before anything is written, which in this build is nothing at all**: `--dry-run` prints the report and exits 0, or prints it with every refusal and exits 1, and needs no prikk, no signer and no store; a run prints the same first. An existing slug is refused by a sentence that names `wiki import-folder`; there is no `--license` (the wiki's licence is the bundle's) and no way to skip checksums. **What the plan does:** it walks the bundle with `import-folder`'s own walk (handles, `openat`, `O_NOFOLLOW`, identities pinned, the same path, name and size rules; the walk is shared, with a hook for a bundle's own files) and then judges: **(1) the manifest by its known keys only** (an unknown key is counted and named, a known key of the wrong type refuses naming the key; `fidelity` is reported and not trusted; a bundle with no usable manifest is refused with nothing else judged); **(2) the licence the wiki takes**: the manifest's, or `--bundle-license` when it declares none (refused without it), never another (a bundle that declares one and an option that says a different one is refused: *a licence is never changed on the way in*), and a licence no wiki may have as its default (NC, ND, GFDL, an unknown one) refuses, naming it; **(3) checksums, strictly when the manifest names a file of them** (it reads *the file the manifest names*, never a fixed name): every file against its line, and every file of the bundle that the file does not name; a wrong, a missing and an extra file each refuse by name (the manifest and the checksums file themselves excepted, as wiki-commons writes them; **only a file the import reads must be named**: a converter's own `import-report.md`, written after its checksums, is listed as not imported and refuses nothing, see I-T3); a bundle with none says *checksums: none in the bundle*; **(4) `users.yaml`** in wiki-commons' shape or in inklkunn's (`users:`): an e-mail address in any entry, or in a history author, refuses naming the entry, never repeating the address; **(5) every history file**: each record by the schema's types, **the file's own order as the history** (a `parent` that is not the record before it, a `rev` used twice, or an `at` earlier than the one before it refuses, naming the page and the `rev`; times are compared as instants, so `…10:00+09:00` is before `…05:00Z`), `content` or `patch` (a unified diff, applied exactly) with its `sha256` checked, every revision's text judged as the folder import judges a page (frontmatter, the page cap), a record that says its text is hidden or withheld and carries text refused, renames followed through their titles and the paths the export says; **(6) each page's and attachment's own licence** by wiki-commons' matrix (CC0 goes into any of CC0, BY, BY-SA; BY into BY and BY-SA; BY-SA into BY-SA; nothing else goes anywhere), for the page's file, for **every revision's** frontmatter and record, and for an attachment's sidecar: incompatible files refuse the run unless `--leave-out-incompatible`, which leaves exactly those out (a page with all its history, an attachment with its sidecar) and names each; nothing imports them; **(7) the caps**: `INKLKUNN_IMPORT_MAX_REVISIONS` (default **1,000**, decided on the replay's measured cost: see the corrections below) and `INKLKUNN_IMPORT_MAX_HISTORY_MIB` (default 256); a bundle over either is refused with the count, the cap and the way on, `--no-history`, which imports the pages as they are, in one change, still checks every checksum, and says what it leaves out. **The report** (`BundleReport`, a value the replay's act can keep, with `to_json`) lists the fidelity declared and the fidelity found, the pages and attachments with the revisions of each, the people named (as the source's text, never linked to an account), the incompatible licences, the records not replayed by type, the suppressions kept, what the exporting inklkunn withheld (counted apart from what a source hid), the files left out and why, the interwiki map the wiki will have and each prefix of the bundle's map that was left out with the rule it broke, and the link prefixes that map does not have with how many links use each (see I-T4's import wiring), the checksums' state, the licence and where it came from, and the replay's estimated time (a fit to ledger PK-50's two measurements, said as such). **Every name in it is escaped (no control or bidirectional character) and bounded, and no byte of a refused file is repeated** in a refusal or the report. **A bundle that says it is not public** (`visibility_default: internal` or `restricted`) makes a wiki of that visibility unless `--visibility` says otherwise. Fixtures: a MediaWiki dump and a BookStack export written for the purpose (CC0), converted by wiki-commons at `19f021c`, and a tiny export by inklkunn itself, with the commands in `crates/inklkunn-core/tests/fixtures/interchange/README.md`. No catalog message is new: the command's lines are plain English like the other commands'. **Corrected after the review of I-T2 and I-T3 (the V round).** *Licences:* **every history is judged for its own licences, keyed by the history file**: the history of a page the bundle's files no longer have (removed since) is replayed into blocks and served under the wiki's licence like any other, and its revisions' licences were never looked up (they were kept under the file's name and looked up by page paths), so a CC BY-NC revision of a removed page would have come in under CC BY-SA; it now refuses, naming the history file and the revision, or, with `--leave-out-incompatible`, is left out and named in the report (*history of a page not in the bundle*). **A licence name that is not an SPDX identifier but is close to one** (`CC0`, `CC-BY-SA`, `cc by 3.0`) is refused with the id it probably means (*not an SPDX id; did you mean CC0-1.0?*), in the manifest, the option, a page, a sidecar and a revision, and is **never taken for that id**. *The plan's own cost is bounded before it is paid:* **the revisions are counted from what the records say, and a bundle over `INKLKUNN_IMPORT_MAX_REVISIONS` is refused before any patch is applied** (a history of many small patches no longer keeps a dry run busy for hours), and **the bytes the patches of the whole bundle handle are bounded** too (four times the cap on the bytes of `history/`); **the revision cap's default is 1,000** (about nine minutes at the measured pace; the refusal names `--no-history`). *Paths:* **two paths that differ only in case are refused when the pages that hold them are alive at the same moment** (W-1: judged by lifetimes over every revision's path, as the overlap check is, touching times included; a page moved from `Foo bar` to `Foo Bar`, or back, is a rename and imports, and `Foo` and `foo` alive together are refused), in the plan and not partway through the replay; **two histories that hold one path at times that overlap (or touch) are refused, naming both files**; an `at` after the year 9999 is refused in the plan (the replay's message could not write it). **The report says *the wiki it was imported from*, never *source*** (W-2: a claim's source is another thing in this product): the text of `--dry-run` and the kept report, and the report's JSON, whose keys `source_name`, `source_url`, `source_engine`, `degraded_at_source` and `dropped_at_source` are now `imported_from_name`, `imported_from_url`, `imported_from_engine`, `degraded_in_the_export` and `dropped_in_the_export` (the manifest's own `source:` key and the history's `at_from: source` are the bundle format's, and stay). *Histories that begin mid-way:* **a first record whose `parent` names a `rev` that is not in the file is accepted** (a partial MediaWiki dump), the report says *history begins at {rev}*, and every later record still names the one before it. **The bundle's identity** in `Imported-From` is the digest of the checksums file when the bundle was verified against it, and otherwise a digest over the sorted list of every file the import read with its digest (the manifest's alone said the same for two bundles with one manifest). Attachments are now hashed whether or not checksums are verified, so that the replay can check them. `wiki create`'s usage names the visibilities its parser accepts (`public`, `internal`, `restricted`; it said *public|private*).
- **I-T5 (0.5.0; RFC 007 D-9): the API's additions: `Link: …; rel="next"`, two lists of proposals, a feed, and the description named in `site.json` and in every page's head.** **(1) `Link` on every list.** A page of any list that goes on (the pages, a page's history, the backlinks, the health lists, the recent changes, the moderation log, and the two below) has a second `Link` header after the description's, `<address>; rel="next"` (RFC 8288): the request's own address with its `cursor` replaced by the one the body gives, every other parameter as it was sent. The header and the body's `next_cursor` are made from **one value** where the body is made, so no list can say one and not the other; the last page has neither; the description's `Link` stays the first, so a client that read it still does. The document says so on every list. **(2) `listProposals`** (`GET /{wiki}/-/api/v1/proposals`, beside `createProposal` on the same address): the proposals that were **sent for review**, newest sent first, each as `getProposal` tells it, paged by `limit` and `cursor`, narrowed by `state` (`held-for-review`, `needs-revision`, `accepted`, `declined`, `withdrawn`, `superseded`). **It never lists a draft, not even the caller's own**: the list holds the same proposals for everyone who may read the wiki, so it does not change with who asks (the proposals' page shows its reader's own drafts under their own heading, and `getProposal` still gives a draft to its author); `state=draft` is refused by name. A proposal is placed by when it was first sent and its id, so a proposal that is decided meanwhile does not move the place of a walk; the cursor (`p1…`) is this list's own and every other list's is refused here, and this one's elsewhere. What moderation hides is hidden as on the proposal's page: the summary and sources are empty and `hidden`, `tombstone` and `tombstones` say which part, why, by which role and when. **(3) `listProposalComments`** (`GET …/proposals/{id}/comments`, beside `commentOnProposal`): the comments in the order they were made, paged, each as `commentOnProposal` tells it, **a hidden comment as its tombstone** (an empty `body` and the same three members) and **no author named for any comment**; a proposal that does not exist, one in a wiki the caller may not read and **a draft that is not the caller's own are one `not-found`, byte for byte**; its cursor (`m1…`) names the last comment and stays good as comments are added. **(4) `/{wiki}/-/proposals.atom`**: an entry when a proposal was **opened** (sent for review) and one when it was **decided** (accepted, declined, withdrawn or superseded), at the time of the event, newest first, **the same feed for everyone who may read the wiki** and never a draft; the summary and the author are said as the proposals' page says them (a hidden summary is the page's words, a hidden author is not named); it lists the newest 50 events **chosen by the time of the event**, so a decision made now on a proposal sent long ago is there, above the openings that are older than it (it used to look at the newest 100 proposals sent and list the events among them, which left such a decision out); a restricted wiki is the generic not-found for whoever may not read it. **The lists cost what they show:** the page of `listProposals`, the feed's window and a page of `listProposalComments` are read from the store as a window (the conditions, the order `(first sent, id)` newest first, the cursor's place and the limit are in the store's statement), so the cost of a request is the page's and not the wiki's or the thread's (it used to load every proposal of the wiki, or every comment of the proposal, and cut the page afterwards); the order and the cursors are as they were. **(5) The description.** `site.json` has a member `describedby`, the address of the OpenAPI document, and every page of a wiki has `<link rel="service-desc" href="…/-/api/v1/openapi.json" type="application/vnd.oai.openapi+json;version=3.1.0">` (RFC 8631) in its head. **Rate-limit header fields are not added** (RFC 007 Q-4): a refusal still carries `Retry-After`, and a test holds that no answer of the API and no word of its document names one. **The two lists share an address with a write, so the route registry and the document now know an address with two methods**: one registry entry for the address, `GET`, `HEAD` and `POST`, guarded by the write's action, and the document gives each method its own operation (the read's `x-inklkunn-action` is `read`); a read on an address is refused as drift when the entry's guard is not one of its own writes' and a method described twice fails the build of the document. **INV-13:** the surfaces table gains the feed and `listProposals` on the proposals' list row and `listProposalComments` on the comments' row, and each surface's test now hides the summary, the author and the comment and finds the tombstone and none of the text in the API's lists and the feed, for every reader and the moderator. **New messages (both languages, with glossary rows):** `feed.proposals_title`, `feed.proposal_opened`, `feed.proposal_decided`, `feed.proposal_by`. **Output changes:** *new:* the lists, the feed, `describedby` in `site.json`, `service-desc` in the head, a second `Link` header on a page of a list that goes on; *changed:* the `Proposal` and `Comment` schemas of the document declare `hidden`, `tombstone` and `tombstones` (they were always there when something was hidden); `GET` on `/proposals` and `/proposals/{id}/comments` answered `405` with `Allow: POST` and answers the lists.
- **I-T3 (0.5.0; RFC 007 D-1 – D-3, D-6): `wiki import-bundle` makes the wiki, with its history, and `wiki discard-unfinished` removes what a killed one left.** The import is *create wiki* extended to the whole history. **The wiki appears only when it is complete**: the creation mark (IS-13) is held from before the first directory to after the record is stored, and **the record is stored last, in one transaction with the record of every change** (`ActStore::insert_wiki_with_acts`, new, on both stores, tested to take all or none); until then nothing serves, lists or links the wiki, and a request for it answers as for a wiki that does not exist, because for the store it does not. **What needed the record earlier, and the smallest way:** `SystemActs`, the signer's guard and the lease read the wiki's record, the act's record and the lease from the *store*, and each refuses a wiki the store does not have. The replay therefore runs them, **unchanged**, over a *staging store held in this process's memory* (`ImportStaging`, a `MemoryStore` that nothing else reads) which holds the record, the lease and the acts while the history is made; the real store gets nothing until the end. A kill takes the staging store with the process. **No new way into a history exists**: every block is written by `Accept::accept` behind the acceptance guard, bound to an act that was recorded first. **The replay** (`import/bundle/replay.rs`): first, in one change, the files with no history (the pages of a level 2 bundle, the attachments with their sidecars, the knowledge files); then **one change a revision, one block each**, in the plan's order (by the source's instant, a page's own order kept when instants tie: the plan's tie-break is the page, never the path a revision has, so a creation at `Zed` and its move to `Alpha` in one second stay in the file's order); a text writes the page, a rename moves it, a removal removes it; a record whose text the source hid is not replayed, and a rename or a removal of a page the replay does not have moves and removes nothing (counted: *not applied*); last, **if any page's file differs from where the replay left it, one change *the final state of the bundle*** writes those pages and removes a page the replay made that the bundle does not have (several changes when one acceptance's caps need it). The plan keeps no text, so **the bundle is read again and checked again**: a history file is opened through the directories the plan walked and the inode it recorded and must be the same size and digest, a page must be the digest the plan took; a file that changed since the plan fails the import. **A failure the process survives removes everything the attempt made** (the sealed blocks, the keys, the mark) and says so; **a kill** leaves a creation mark with sealed blocks, which the start-up sweep reports and **does not remove** (R9). `pages/Help.md`: `wiki create` writes a help page, and a bundle that has a page at that path (inklkunn's own export always does) replaces it with its own, as any page of the bundle does; a bundle with none keeps the wiki's. **The report is kept with the act**: beside the repository, as `<data dir>/wikis/<shard>/<wiki id>.import-report.txt` (the store's schema is frozen and the audit trail carries no content), written before the record and removed with an unfinished creation. **`wiki discard-unfinished <wiki id> --confirm <wiki id>`** removes exactly what the sweep removes for a creation that never finished (the repository with its blocks, the sealed key record, the scratch directory, the report, the lock file, the mark) and nothing else: **the id is typed again** (without `--confirm` it says what it found and removes nothing), it is refused for a wiki whose record was stored, for a creation that is running and for an id that has no mark, and it is audited as `wiki-discard-unfinished` (an event before and one after, as the sweep's); the sweep's *left behind* line names it, with the id twice. The command runs the same sweep first, as `wiki create` does. **The words** (acceptance criterion 8; both languages, twelve messages): an imported revision's row says *Imported. Originally by {name}, {date}: {summary}* with the source's date labelled *(originally)*, the name marked as the source's (*a name at the source*) and **never linked to or matched with an account, even one of the same name**, what the source hid said *hidden at the source* and what moderation of this wiki hides not shown; *Imported from {source} on {date}.* is on the wiki's changes and on a page's history, with the source's name and address **as text**, *the files of the bundle were checked against its checksums* or *the bundle had no checksums, so its files were not checked*, and *the license was declared by the importing admin; the bundle declared none* when it was. **The message's typed trailers** (`Kind: import`; the signer's grammar, bound by its guard like the rest): on every change an import of a bundle makes, `Imported-On`, `Imported-Source-Name`, `Imported-Source-Address`, `Imported-Checks`, `Imported-License`; and on a replayed revision `Imported-Rev`, `Imported-At` (RFC 3339 in UTC to the second), `Imported-Author` (`person | bot | group | anonymous | unspecified (name)`), `Imported-Summary`, `Imported-Hidden` (`author`, `summary`), `Imported-Minor`, `Imported-Automated`: a name and a summary are made one line and bounded, a `rev` that is not one line refuses the plan, and nothing echoes in an error. **The participation counts leave imports out**: they are computed from proposals and decisions, and an import writes none (a test shows a wiki that is only an import has no figure). **Output changes:** the export's history record of a replayed revision now carries **the source's** `author` (`{name, kind}`, no `id`; `{anonymous, label}` for an anonymous one), `summary`, `minor` and `automated`, `suppressed: [author | summary]` for what the source hid, and `inklkunn.imported_rev` (the source's id of the revision), and its `at` is **the source's time, before the seal** (`inklkunn.at_from: source`; the ruling of the I-T1 review: the seal of a replayed revision is only the day the import ran, which the notice says once); the first change and the change at the end have no source and read as before. **The I-T2 rulings** (review of I-T1's corrections): the *extra file* rule is about what the import **reads**: every page, attachment and sidecar, knowledge file, history file read, `users.yaml` and the file of checksums must be named by the checksums, and a file it does not read, such as a converter's `import-report.md`, is listed as *not imported* and refuses nothing (so wiki-commons' default output imports without `--no-report`); a bundle written by hand (`tests/fixtures/interchange/sidecars/`, neither converter writes a sidecar's licence) shows acceptance criterion 2's *sidecars' licences*, and the report now lists the licences the attachments that come in declare. **The cost, measured** (acceptance criterion 12; prikk 0.58.0, the debug build of the test profile, a loaded machine; `tests/import_measure.rs`, `#[ignore]`, run by name): **500 revisions: 270 s** (0.54 s a block; the first twenty-five 0.43 s, the last twenty-five 0.44 s); **2,000 revisions: 1,664 s** (0.83 s a block; the first twenty-five 0.26 s, the last twenty-five 1.50 s, rising steadily: 0.32 s a block for the first 200, 0.79 s for blocks 801 – 1,000, 1.41 s for the last 200; the end, with the verification of the whole repository and the record and every act stored, took 0.8 s). The cost of a block grows with the log (ledger PK-50), here about 0.6 ms for every block already there; the debug build, on a machine whose load average was 25 to 40 (others' work, and the gates' beside it), so the figures are an upper bound. **The default of `INKLKUNN_IMPORT_MAX_REVISIONS` is 1,000** (about 9 minutes measured; decided at the review); `--no-history` is the way on for a longer history, and a refusal says the count, the cap and that way. No other catalog message is new; the command's lines are plain English like the other commands'. The store has one new method (no schema change), the layout one new file, the signer's message nine trailers. **Corrected after the review of I-T2 and I-T3 (the V round).** **Every file the replay reads is the file the plan read:** the plan keeps the digest of every attachment, sidecar and knowledge file as it keeps a page's (`BundlePlan::file_digests`), and the replay checks each file it reads against it (it checked only pages and histories, so a sidecar rewritten at the same size, a licence changed, went through while the notice said *verified*). **`wiki discard-unfinished` without `--confirm` checks the mark and the store before it describes anything**, so a wiki whose record is stored is never called *an unfinished creation*. **The words say *the wiki it was imported from* (インポート元), not *source* (出典, which the wiki already says of a claim's source):** *{name} (a name in the wiki it was imported from)*, *hidden in the wiki it was imported from*, *an author the imported wiki did not name*, *a bundle that names no origin*, and the notice *Imported from {origin} on {date}.* (the catalog keys `import.notice_origin` and `import.notice_origin_unnamed` and the placeholder `{origin}` follow; the trailer names `Imported-Source-*` are data and stay); the glossary has rows for *bundle* (バンドル), *checksums* (チェックサム) and *the wiki it was imported from* (インポート元), each with what it is not. **The export names the history of a page whose id cannot name a file by its path** (`history/~….jsonl`, as for a page with no id), also for a page whose id is shared: a MediaWiki page's id is `mw:101`, so a converted wiki's history was dropped on its way out (*not written*), and is now kept and read back by the import; `histories_not_written` counts only a name too long for a file system.
- **W-6 (0.5.0; RFC 007 D-8): the policy form edits the interwiki map.** *The form* (`/{slug}/-/policy/edit`, the same route, no script) gains a section **Interwiki map**: a row for each prefix in force, a *prefix* and the *address* it leads to (the page title's place written `{title}`), filled from the map the policy page shows (the default view's tip), with **Add an interwiki prefix** and **Remove this prefix** buttons that work as the protections' do (a plain form post; a blank row is no prefix). It is never raw YAML: what is typed becomes an `InterwikiDraft` (beside `PolicyDraft`; **every prefix and every address is written as a double-quoted scalar**, so nothing a person types is syntax: a prefix that tries to end its key is a prefix with a character no prefix has), which is read by **the very validator acceptance uses**, `validate_interwiki`, row by row (so every row that breaks a rule is said at once) and then as a whole; what it accepts is written as `Interwiki::to_yaml()`. *The rules, each said beside the row it concerns,* one sentence for each refusal the map can give (`map_refusal_text` has an arm for every `Refusal`, none a wildcard): a prefix with a character no prefix has, a prefix over 32 characters, a prefix that is one of **the wiki's namespaces** (the titles of the default view's tip, as acceptance reads them, in any case), a prefix written twice (said beside the second row), an address over 512 characters, with a character it may not have, not https, with no host or a bad one, naming a user, not holding `{title}` exactly once, a row with only one of its two filled in (*This cannot be empty.*), and a map of more than 256 prefixes (said at the top). The prefix and the address are trimmed; the namespaces are asked **only when the map changes** (acceptance judges the file only when a proposal writes it, so a change to the rules alone is not refused for a page made after the map was accepted). *The proposal* is an ordinary one: it carries every governance file the form changed (the policy, the constitution and the map may travel together, and never a page), the map file is written when it differs from the map in force and **removed when no row is left** (an empty map is no file); an unchanged form makes nothing and says so; who may open and send the form is unchanged, and the proposal page says the change as sentences (*Interwiki prefix added / removed / changed*), which was there. **The repair:** while the map is the file that cannot be read, the form starts from no row and names the fault, and sent writes the rows typed or, with none, removes the file (as it did). A map that cannot be read *now* (not broken) is a 503 for the form, never an empty map to be proposed over it. *Back to the default rules* still leaves a sound map. Eleven new messages in both languages with their glossary rows (`policy_edit.interwiki_*`). **Output changes:** the form has the section and one hidden field, `map_rows`; nothing else. Tests: each refusal through the form beside its row (both languages), a prefix equal to a namespace in three cases, an unchanged map not judged against the namespaces while a changed one is, the unchanged form, rows added and removed, the canonical file, the removal, one proposal with the rules, the repair, the sentences and the escaped re-display; and, on a real prikk, a prefix added, changed and removed through the form and accepted, with the policy page, the form and `site.json` following each.
- **I-T4 (0.5.0; RFC 007 D-8): the interwiki map, `governance/interwiki.yaml`, the third file of the rules.** *The file* is a flat map of prefixes to address templates (the shape the bundle manifest's `interwiki` has, and an empty file is an empty map), read with the governance files' YAML subset and judged by the same acceptance. **A prefix** is ASCII letters, digits and `-`, 1 – 32 characters, and none of the wiki's own namespaces (the first segment of a title that has a `/`, and the part before the first `:` of a title, compared without regard to the case of ASCII letters, read from the default view's tip when a change is accepted). **A template** is `https://` with a host name (letters, digits, `-`, dots, an optional port), no user information, **exactly one `{title}`, in the path or the query** (not in the host or the fragment) and no other brace, only ASCII URL characters (no space, none of `"<>\^`|`), at most 512 characters; at most 256 prefixes and 160 KiB. A key that cannot be a prefix is the existing `unknown-key`, a prefix over 32 characters `bounds`; six refusals are new, each with its stable name, its sentence in both languages and its glossary row: `prefix-is-namespace`, `template-not-https`, `template-host`, `template-userinfo`, `template-placeholder`, `template-character`. *Who may change it:* a change to the map is **a governance proposal at the policy-change rung** with the policy change's approvals and the admin's hatch, it is **its own proposal** (`governance-mixed` for a page beside it, as for the other two files), it is made in the default view only, and `GovernanceFile` has a third member, so that the closed set of paths under `governance/` is three, the rule history of the policy page lists a change to it, and the proposal page says it as sentences (*Interwiki prefix added / removed / changed*). **A map that cannot be read** is a fault of the rules like the other files' (`governance/interwiki.yaml, line N: …`): the wiki refuses every write and still reads, and the repair is an admin's change that rewrites or removes the file (the policy form's repair removes it; *back to the default rules* leaves a sound map, which is not a rule of who may do what). No stored row changes: the snapshot keeps the fault and not the map. *What the map changes:* **links resolve through it**: `[[wikipedia:Rust (language)]]` is an external link (`rel="nofollow ugc"`) with `{title}` filled percent-encoded, a prefix the map lacks stays a link to a page that does not exist, and **the map is the wiki's, read from the default view's tip** for every view and every state (corrected by W-4, below: an alternative view and a permalink resolve a link as the page does). The title index carries the map beside its pages (`TitleIndex::with_interwiki`), a stored index serves any state, and `ReadService::stale_page` still asks prikk nothing. **The policy page shows the map** (read-only, prefix and address; a map that cannot be read says so and is not listed as none), **the export's manifest `interwiki` and `site.json`'s `interwiki` publish it** (both were always empty; a `site.json` that cannot read the map answers 503 and never an empty map), and `judge_interwiki(map, namespaces) -> (Interwiki, Vec<LeftOut>)` is what the import calls: it judges each prefix as the file does, takes the first 256 that pass and lists the rest with the rule each broke. Reworded: `governance.rule_unknown_file`, `invalid.governance_path` and `invalid.governance_mixed` say three files, and the OpenAPI text of the proposal, the acceptance and the governance faults names `governance/interwiki.yaml`. **Output changes:** the manifest's and `site.json`'s `interwiki` hold the wiki's map where they held `{}`. Tests: each rule of the file refused by name (core unit tests and the acceptance), the map in the policy page, the proposal page and the policy form (repair, *back to the default rules*), a mapped and an unmapped prefix rendered, the map of a state at a base with a page hidden, the derived-store path and the stale page, `site.json`, and (real prikk) the export's manifest. **Import wiring: `wiki import-bundle` writes the bundle's map.** *The plan* reads the manifest's `interwiki` (that key only; the other keys are as they were) and judges it **prefix by prefix with `judge_interwiki`, the judge acceptance uses**, against the namespaces of every title the replay writes (the bundle's pages, every place a revision puts a page, a rename's `from` too: the safer side). What passes is the map the import writes; each prefix that fails is **left out and named in the report with the rule it broke** (the stable name and its English sentence; the prefix is the bundle's text, so it is escaped and cut, and the list is bounded: the first 25 are printed, the number left out is counted, and the record of the act keeps at most 256), and the import goes on; a bundle with no map, or none of whose prefixes pass, writes no file, and the report says which it was. The report no longer says the map is not read: it lists the map the wiki will have, the prefixes left out, and **the link prefixes the judged map lacks** (a prefix the map covers is no longer missing; one the map left out is). *The replay* writes **`governance/interwiki.yaml` in the first change**, in the canonical text `Interwiki::to_yaml()` (every template quoted, by prefix), counted in the first change's caps; a bundle whose pages all have a history gets a first change of the map alone (*Import the interwiki map*). **What may write below `governance/`:** the service's own path (`SystemActs::run`) now refuses an *import* that writes, removes or renames any path below `governance/` but this one file as a write, and judges the file's bytes on the tip it is written on with `validate_interwiki_bytes` (the namespaces of the tip's titles and of the pages the same change writes), as an acceptance judges them; a service that cannot read the wiki cannot judge, and says *could not be done now*. A bundle's own `policy.yaml`, `constitution.yaml` and `interwiki.yaml` are never read or written (they are listed as not imported: the manifest is the map's only source). A plain `System` change is unchanged. A wiki exported after an import carries the map in its manifest, and importing that export makes the same map. *Output changes:* `wiki import-bundle`'s report (and the report kept beside the repository, and its JSON `links`) has the map and the prefixes left out; the line *this import does not read it yet* is gone; the *left out* line for `governance/` says that none of a bundle's governance files is imported. Tests: the plan with a good map, with each kind of template that fails, with a prefix that is a namespace (in any case) and one that is no prefix, past the bound, with none; the first change's file in its canonical bytes, the render of a mapped and an unmapped prefix in the imported wiki, a bundle's policy and constitution never written, the service's guard (the one file, the bytes judged, the blind service), and the round trip (export, plan, import: the same map); fixture `interwiki/bundle` (hand-written, CC0).
- **W-4 (0.5.0; correction of I-T4): one wiki, one interwiki map.** The map is **the default view's tip's `governance/interwiki.yaml`, for every view and every state**, as the other two governance files are (RFC 006 D-1): an alternative view (which cannot change `governance/`) and a permalink resolved the same link two ways before, by the file of their own tree. `ReadService::interwiki(wiki)` reads it **once per default tip** (one listing of `governance/` and, where the file is there, one read through the governance files' reader; nothing when an index of the default tip was just built, because that extract holds the file) and holds it by the tip's state; a tip that leaves the file alone keeps the same `Arc`. **It is not part of a held index any more:** the title index shares its pages (`Arc`s) and takes the map on a copy each time it is asked for (`TitleIndex::resolve` applies it through the new `Index::resolve_with`; `TitleIndex::resolver()` is gone, so no caller can resolve without the map), so an index held for a view that did not move never holds a map the default tip has replaced. **What was drawn with a map is kept under the map's name** (`Interwiki::fingerprint`, a SHA-256 prefix; a wiki with no map has the keys it always had): the rendered page rows and the held permalink renders, and the link graph is rebuilt for a map that is not the one it was built with (an interwiki link is no edge, a prefix the map lacks is a wanted page); the filtered index at a base is held without the map and given the current one. **The derived store's per-state rebuild is gone:** `has_interwiki_at` and its listing of every state's `governance/` are removed, and a stored index row serves a state whether or not the repository has a map file (a service that starts needs no extract for a state with a map). A wiki with no default view yet (an import has not finished) has no map and no failure; a default tip whose `governance/` or file cannot be asked for is *could not be read now* like every read, never an empty map. `ReadService::interwiki_of(wiki, view)` keeps its signature and **ignores `view`** (the map does not depend on it). The export still reads the map from the extract it makes of the default view's tip. Tests: an alternative view forked before a map change follows the new map (links render with the new template, the row drawn without it is not read back); a permalink of an old state, and the index at a base, follow the current map; a map changed by another process (nothing told the service) reaches every held index and graph; the stored index serves a state with a map with no extract; one read per default tip; a wiki with no default view; the key a drawn page is kept under names its map.
- **W-5 (0.5.0; correction of I-T4): the rule is symmetric.** A new page whose title's namespace (the first `/` segment, or the part before the first `:`; **the one definition `namespaces_of_titles` uses, shared**) is a prefix of the interwiki map, **compared without regard to the case of ASCII letters**, is refused **at proposing** (when a draft is saved, when it is sent, at each revision) **and at acceptance** (before the signer is asked): a link `[[gh:Notes]]` leads to the map's `gh`, so a page `GH:Notes` could never be reached by its own title. The same for the place a page is moved to (a rename's `to`). A page that is already there is not touched, whatever its title (it was made before the map: reads are as they were, the map wins in the resolver); the import's plan already judged the other way (a bundle prefix that is a namespace of a title it writes is left out and named), and a test holds the example (a bundle page `GH:Notes` with `gh` in its map keeps the page and leaves the prefix out). New: `Interwiki::takes_namespace_of(title) -> Option<MappedNamespace>` (the prefix as the map spells it and the host of its template: both the map's, never the title's), `ProposalError::NamespaceMapped(MappedNamespace)`, `BaseSource::interwiki` (default: no map; the read service reads it), the acceptance word `namespace-mapped`, and the API's `unacceptable` `reason` `namespace-mapped`. **New message** `invalid.namespace_mapped` in both languages, with its glossary row. Tests: the definition against `namespaces_of_titles` and the map's own clash rule for a table of titles and prefixes (they never disagree); case; a new page and a rename into, at proposing and at acceptance (the signer is not asked); a draft written before the map and sent after it; a page that was there is edited, removed and moved away as before.
- **W-7 (0.5.0; correction of I-T4): a title cannot climb the template's path.** `percent_encode` left `/` and `.` as they are, so `[[gh:../../../x]]` under `https://github.com/org/repo/wiki/{title}` resolved to `https://github.com/x`. **A title with a segment `.` or `..` is no interwiki link now** (it stays dangling, as a link with an unknown prefix does): encoding the dots as `%2E` would not have kept the link under the path, because a browser reads `%2E%2E` as `..` too (the URL standard's *double-dot path segment*, which includes `%2e` in any case). `/` is kept for subpages, empty segments and names with dots inside (`v1.2`, `...`, `.hidden`) are as they were, and the module doc, which said the title *cannot leave the path or the query it stands in*, says what is true. Test: the review's link and every place a segment can stand, in a path and in a query template.
- **W-8 (0.5.0; correction of I-T4): the import-only guard compares the map's path as the exact string.** `Path` equality folds `//` and `./` away, so `governance//interwiki.yaml` and `governance/./interwiki.yaml` (and `…/interwiki.yaml/`) were taken for the map and written as spelled. The allowed path is compared as `governance/interwiki.yaml`; every other spelling is below `governance/` for the guard's other test and is refused. Tests: five spellings as a write alone, as a rename's `to` and beside the real file.
- **R-5 (0.5.0 readiness): SECURITY.md says what an import keeps and what its checksums do not show.** Three sentences the readiness map found missing (threat model C-5g and C-15g) or wrong: *the checksums show that the files are the ones that were written, never who made them or that what they say is true*; *the names a bundle's history carries become part of the repository's signed history, as text and never as an account, and nothing inklkunn offers removes them*; and the line that said an import of a bundle with tombstones "is refused" is now true of what it is about: `wiki import-folder` refuses such a bundle, while `wiki import-bundle` reads the history as given and says of a part the other wiki hid that it was *hidden in the wiki it was imported from*. A test holds the sentences. No behaviour changes.
- **Y-1 (0.5.0 readiness; INV-14): the broken interwiki map is repaired through the policy form, end to end, and two things stood in the way.** Real-prikk tests (`serve/writes_on/tests/policy/repair.rs`, six) plant a map the wiki cannot read the way an import would (a system act of a second signer: an unsound row, bytes that are not text, a file over the bound, a directory with files in it, one with more than the fifty paths a fault lists), and show in order that the wiki refuses a write naming the map's file and still reads, that the policy page and the form (opened by an admin; a maintainer is told only an admin can send the repair) say what is wrong, that the repair sent as typed rows, as the form with no row, or as *Back to the default rules* is one ordinary proposal an admin accepts by the hatch, and that writes work again with the map there is or none. *Before:* **(1)** a maintainer who pressed *Accept* in a wiki whose rules cannot be read was told that their role does not include accepting proposals, and a contributor's page of a new proposal said *Not allowed*; the web's refusal (`Ctx::refusal`) now asks the rules first, as `ProposalService` does, and says *Not changed: the rules of this wiki cannot be read* with the file; **(2)** the form with no row, sent over a directory standing where the map belongs, proposed to remove the files in it **and the map's own path**, which is no file: the acceptance found nothing to read and answered *could not be done now*, so that repair could not be made. It removes what the fault lists and nothing else. A directory of more than fifty paths is repaired in rounds (each says what is left).
- **Y-1 (0.5.0 readiness; INV-14): the broken interwiki map is repaired through the policy form, end to end, and two things stood in the way.** Real-prikk tests (`serve/writes_on/tests/policy/repair.rs`, six) plant a map the wiki cannot read the way an import would (a system act of a second signer: an unsound row, bytes that are not text, a file over the bound, a directory with files in it, one with more than the fifty paths a fault lists), and show in order that the wiki refuses a write naming the map's file and still reads, that the policy page and the form (opened by an admin; a maintainer is told only an admin can send the repair) say what is wrong, that the repair sent as typed rows, as the form with no row, or as *Back to the default rules* is one ordinary proposal an admin accepts by the hatch, and that writes work again with the map there is or none. *Before:* **(1)** a maintainer who pressed *Accept* in a wiki whose rules cannot be read was told that her role does not include accepting proposals, and a contributor's page of a new proposal said *Not allowed*; the web's refusal (`Ctx::refusal`) now asks the rules first, as `ProposalService` does, and says *Not changed: the rules of this wiki cannot be read* with the file; **(2)** the form with no row, sent over a directory standing where the map belongs, proposed to remove the files in it **and the map's own path**, which is no file: the acceptance found nothing to read and answered *could not be done now*, so that repair could not be made. It removes what the fault lists and nothing else. A directory of more than fifty paths is repaired in rounds (each says what is left).
- **RU (0.5.0 readiness; plan section 4, item 6): the upgrade from 0.4.0 is shown, end to end, on a real prikk, and CI and the release gates install the 0.4.0 release for it.** *The test* `a_directory_made_by_the_0_4_0_binary_is_opened_by_this_tree_and_its_wikis_behave_as_before` (`serve/writes_on/tests/upgrade_0_4_0.rs`, beside `upgrade_0_3_0.rs`, sharing `upgrade.rs`'s harness by addition only; **no migration runs, because the store's schema is the same 19 in both**) has **the 0.4.0 release binary** (built from commit `162f0cc`, the asset's checksum `277e7962612fe07ec380ba414ea3f8521397f6eb54499aaeed38eba3fd5b01f6`) make a data directory with real data of everything 0.4.0 stores: a wiki and six accounts by invitation; an accepted change; a claim with a source, a curation and two comments in its thread; a change of the rules made through the policy form and accepted under the old rules; three revisions of a page, each held for its approval; a page renamed and a page removed through the API; a proposal left open, with a comment; the text of one revision, the summary and author of another and a claim comment's body and author hidden; an appeal left undecided; a grant and a restriction; and a protection, so that the five tables of governance and moderation (`grant_decisions`, `restrictions`, `protections`, `tombstones`, `appeals`) hold rows and the writes index exists. 0.4.0's own output is captured before it stops (95 pages for five readers: anonymous, the maintainer, the author of what was hidden, the admin and the restricted person; the pages, the API's members for them, `site.json`, the feed), and **this tree's server then opens the same directory**: the schema is 19, the repository is byte for byte as it was, the five tables hold exactly the rows 0.4.0 wrote, the accounts sign in with their old passwords, the signer opens over the old key store. Every page is compared with 0.4.0's after the masks the 0.2.0 and 0.3.0 tests share; **three places differ, each declared above, each taken out exactly, once and on that page only**: the policy page's and the policy form's section for the interwiki map (I-T4, W-6) and `describedby` in `site.json` (I-T5); the `service-desc` head line of every page is the one `masked` takes out. Then what 0.4.0 made behaves as before (nothing hidden is served; the restriction restricts, on the page and in the API; the protection holds a maintainer's acceptance and lets an admin's; the open proposal needs the approval the old rules ask and the record names their block; a new proposal is held by the same rule; the appeal 0.4.0 left is decided here and the hiding reversed) and 0.5.0's own things work on the old directory (`listProposals` pages with `Link: rel="next"`, the comments list, the feed; the export of the migrated wiki with its ten history records; the policy form's interwiki map accepted and used by a link; the bundle imported as a second wiki with its history). **A gap this found (RU-1), reported and not hidden, closed by Z-1 below:** the importer refuses an inklkunn wiki's own export when the wiki has a claim on a page with a history (at the first change the page is not there yet, and a claim with a community status is a curation); the test imports the bundle with the claim's files taken out. *The wiring:* `ci.yml` and `release.yml` install the 0.4.0 release (`UPGRADE_FROM_0_4_0_SHA256_X86_64`, the checksum checked before it is unpacked, the `--version` checked, its own directory on `PATH`) and fail the with-prikk run on `skipping: inklkunn 0.4.0 not found`; `floor-check` holds the set `0.2.0`, `0.3.0`, `0.4.0` and the new checksum, its guarded skip lines (`WITH_PRIKK_GUARDED`, now ten) and its planted failures, which now run against both later releases; `docs/RELEASING.md` names the three. **Tests added: one prikk-dependent test** (`skipping: prikk not on PATH` without prikk; `skipping: inklkunn 0.4.0 not found` without the binary). **No Japanese message and no output change.**
- **R-5 RE (0.5.0 readiness; the plan's exit criterion 4): the end-to-end proof of the interchange on a real prikk.** One test, `the_interchange_works_end_to_end_on_a_real_prikk` (`serve/writes_on/tests/readiness_0_5_0.rs` and its directory), in the shape of 0.4.0's: the real server over a real prikk, a real key store and a real SQLite store, behind a real socket, people by invitation, the operator's `wiki import-bundle`, `wiki export --bundle` and `wiki discard-unfinished` run in the same process **against the data directory the server is serving** (the new wiki appears to the running server when its record is stored). It numbers and prints 64 steps (`--nocapture`). **(A)** the converter's MediaWiki bundle becomes a new wiki, nine blocks in the source's order across pages, each row *Imported. Originally by … (a name in the wiki it was imported from), {the source's date} (originally)*, the source's deleted revision counted and not replayed, the notice on the history, a local account of the same name not linked, participation counts at zero, the pages the bundle's files; its `wikipedia:` link dangles until the admin's interwiki map goes through the policy form, is accepted at the rung the policy says, and resolves on the page, on a permalink of an old revision, in `site.json` and in the export; a bundle's own map is written by the import. **(B)** the BookStack bundle and the hand-written bundle of per-file licences come in as one change each, every sidecar kept as it was. **(C)** a wiki with a rename, a removal, a page edited by two accounts and a hidden non-tip revision is exported (records checked field by field, the hidden text, summary, author name and account id in no file, the checksums and each record's `sha256` checked with an independent SHA-256), imported as a new wiki and exported again: the same pages, records, authors and removals. **(D)** fifteen refusals, each by name and rule with exit status 1 and nothing written (the store's wikis, every path under the data directory, the creation marks and the audit trail unchanged), `--leave-out-incompatible` leaving out exactly the incompatible page or attachment, `--no-history` the way past the revision cap. **(E)** `listProposals`, `listProposalComments` and the feed for an anonymous reader, a contributor and a moderator, walked by `Link rel="next"`, hiding what moderation hid and listing no draft, and the generic not-found of a restricted wiki. **(F)** an import killed after its third revision is refused to `wiki discard-unfinished` while alive, reported (not removed) by the next command's sweep, removed by a person who types the id twice, and the slug made again; one killed after its record was stored is a wiki, refused. **Finding:** no route of this build serves an attachment or shows its licence (WEB-10 plans it). No change to the product, to the schema (19) or to the version.
- **Z-1 (0.5.0 readiness; closes RU-1): a wiki with claims round-trips, and the claims come back unsettled.** *The defect:* `wiki import-bundle` of an inklkunn wiki's own export was refused when the wiki had a claim on a page that has a history, for two reasons: the knowledge files were written in the first change, before the history had made the page a claim anchors to, and a claim with a community status (a source with a review day or an availability) is a curation, which an import may not be (INV-11). *The correction:* **the claim and source files are written last**, after the history and the change at the end of the pages (`ImportStep::Knowledge`, new, after `FinalState`), each file **after the files it names** (a claim after its sources and the claims it relates to; a depth-first order in path order, so the same bundle always gives the same order), in **as many changes as the caps of one acceptance need** (10,000 files and 512 MiB, cut by one function the plan and the replay share), **each change of one family** (the sources, then the claims), judged exactly as before (the service's own path, as a change that is not a curation); `BundlePlan::knowledge_changes` is that cut, and a file that names a file the caps would put in a later change (a cycle across a boundary, which no order fixes) is **refused at the plan, by name**, and not by a failed import. The first change no longer carries them (a bundle of knowledge files and an interwiki map alone has a first change of the map). **What only a curation sets is not imported** (`knowledge::unsettle`, one pure step beside `curation.rs`, with its own tests): a claim's community status (the standing, and the proposal and wording it was decided on), a source's last review and its availability. A file that had none of them is written **with the bundle's exact bytes**; a file that had any is written as its canonical text without them, so its bytes differ from the bundle's by exactly those keys; the digest check of every file read (V-2) is on the bundle's bytes, before anything is left out. **A retirement is not taken out** (un-retiring a claim silently would say what the bundle did not say), **and a retired claim or source is left out whole, counted and said** (Z-6, below; the first version of this entry stopped the import for it, which would have left no wiki that ever retired a claim able to round-trip). A claim with sources and relations arrives with them intact (the baseline of a file the wiki does not have holds no link). *The numbers:* the plan counts with the same step the replay writes with (a test asserts the two agree) and says, in the dry run, the run, the kept report and `BundleReport::to_json` (`contents.knowledge_not_imported`: `community_statuses`, `review_days`, `availabilities`, always present): *N community statuses were not imported: a status is set here only by a curation proposal.* (and *N review days …*, *N availabilities …*, singular and plural right, a kind with none left out), then *A claim or source file that had any of them is written without them; its bytes differ from the bundle's by exactly those keys.* **The same words are the summary of the change that wrote them**, so the wiki's history and recent changes say it (a change of sources that left out both says *N review days and M availabilities were not imported: only a curation proposal sets them.*); the command line prints a `knowledge:` line. The `ImportNotice` trailer is unchanged. SECURITY.md says an import never sets what only a curation sets. *Tests:* 11 in `knowledge/tests/unsettled.rs`; 9 in `import/bundle/tests/knowledge.rs` (the counts in the text and the JSON, none when unsettled, the order, the cut by count and by bytes, a chain of 5,000, a cycle, and a bundle of 10,003 files whose cut separates a cycle: refused by name); **8 prikk-dependent tests in `tests/import_replay_knowledge.rs`** (the retired claim's and source's test became Z-6's five) (the round trip with the first change holding no knowledge file and the knowledge last, the summaries, the map-only bundle, a claim naming a page the bundle lacks refused by name, links intact, the replay of several changes, a knowledge file changed in place since the plan, a stop after the knowledge change); and part (G) of the end-to-end proof (`readiness_0_5_0/claims.rs`, same test, no new test: a claim on `Help`, a curated status and a review, export, the dry run, the import, the claim unsettled with its source, the history saying it, and a curation proposal setting the imported claim's status); `upgrade_0_4_0` imports the migrated wiki's export as it is. *Output changes:* `wiki import-bundle`'s plan and run say the lines above; the report's JSON has `contents.knowledge_not_imported`; the knowledge files of an import are the last changes of the wiki's history. **No Japanese message** (the words are the English report's and summaries').
- **Z-2 (0.5.0 readiness; review of R-5): a real `SIGKILL` of a running `wiki import-bundle`.** The kill tests stop an import with a panic, which is the repository's precedent; the property the operator relies on is about a process that dies, so `serve/writes_on/tests/readiness_0_5_0/kill_real.rs` starts the operator's command as a child process of its own (the test executable run again, selecting the one test, which then does what `main` does: `cli::run`), waits until the import has sealed the first change and a revision of a long history (300 revisions, then 600, then 900 if a faster machine finishes first: a child that finished is not a pass, and the test fails saying so when none is caught), asks `wiki discard-unfinished` for it while it is alive (refused, nothing removed) and sends `SIGKILL` to that one process by its handle. It shows, beside a running server and a complete wiki: the wiki is not listed and its page, the API and `site.json` answer as for a wiki that does not exist (the same bytes); the next command's sweep names the creation, says it kept it because a sealed block is in it, and nothing is removed; `wiki discard-unfinished <id> --confirm <id>` leaves the data, key and seed directories as they were before the import (but for what the sweeping command made), the other wikis untouched (a kill that lands in the instant the signer is making a seed directory leaves one empty `.new-` directory in the seed directory, which a later start's sweep removes once it is old, as designed: the test allows that one and nothing else); and the same slug imports again, whole, with its history and a verified repository. One real-prikk test. No product code changed.
- **Z-3, Z-5, and the gate for Z-2 (0.5.0 readiness corrections; threat model C-5a).** `route_enumeration`'s new test `no_web_or_api_route_imports_discards_or_creates_a_wiki` walks the registry (both tables, the API included): no path says import, bundle, discard, unfinished or create; a path ending in `/new` is a proposal's, an appeal's or a view's; a write that names no wiki is one of eleven named routes of the visitor's session or own account, and the list of those must name only routes that exist (a route added tomorrow is judged the day it is registered). **The boundary gate's spawn rule has a second exemption**, as the upgrade test has its own: `kill_real.rs` (path equality) may start the test executable and nothing else (`Command::new(exe)`), because the real-`SIGKILL` test needs a process that dies; a planted test holds both exemptions to their one file and one binding each. A doc comment's pronoun (a maintainer's refusal) says *their*. No behaviour changes.
- **Z-7 (0.5.0 readiness; release workflow): the image push retries what the registry drops.** The arm64 image's push failed with ghcr's `unknown blob` at 0.4.0's release (run 45613533033) and again in the 0.5.0 rehearsal (run 45922584015), both times after the image had been built and had passed its confinement check, and both times while the amd64 job was pushing the same layers; a rerun passed each time. **Both push steps** (the tag's and the rehearsal's throwaway package) now run `docker push` up to three times with a twenty-second pause, **only after a push that failed** (a success is not repeated), and fail the job after the third failure; the digest read after the push is unchanged, and the rehearsal still pushes only the throwaway package. The loop was run against a stub of `docker` that failed none, one, two and three times (success after one, two and three pushes; exit 1 after three failures); `release.yml` loads under PyYAML; `pin-check` holds the shape. **The architect's rehearsal is the proof of the commit.**
- **Z-6 (0.5.0 readiness corrections): a retired claim or source is left out of an import, counted and said; it no longer stops it.** *Why:* retiring is a curation's act (RFC 006 D-10), so an import may neither set it nor pretend it never happened; but refusing the whole import for it (Z-1's first rule) left **no wiki that ever retired a claim able to round-trip**, which Z-1 set out to end. *What holds now:* `knowledge::unsettle` returns `Unsettling { retired: true }` for a claim or a source whose lifecycle is retired (read by the format's own reader: `Retirement::of_claim` and `of_source`), writes nothing of it, and counts it as retired and as nothing else (a retired claim that also had a status is one retired claim: the file is not written, so it has no status to leave out). The plan **leaves such a file out before the knowledge files are ordered and cut** (`BundlePlan::retired_knowledge`, in none of the plan's files and none of `knowledge_changes`), so the order and the cut are over the files that will be written (10,000 active sources and a retired one are one change); it was **read and digest-checked like every file of the bundle** (the checksums must name it, a lie in it refuses by name), and the replay reads it again, checks its digest (V-2), counts it by the same step and **stops if its count is not the plan's**. **A file that names one that was left out is refused at the plan, by name**, so the dry run and the run both refuse with nothing made: *knowledge/claims/<id>.yaml: names `knowledge/sources/<id>.yaml`, which is retired and was not imported (retiring is a curation here)* (a claim's `sources` and `relations`, a source's `superseded_by`; a retired file that names a retired file is not written and not refused). *The words:* **N retired claims and M retired sources were not imported: retiring is a curation here.** (*1 retired claim was …*, *2 retired claims and 1 retired source were …*, a kind with none not named, no line when none) in the dry run, the run, the kept report, the command line and `BundleReport::to_json` (`contents.knowledge_not_imported` gains `retired_claims` and `retired_sources`, always present); the sentence about bytes that differ is said only when a key was left out of a file that was written. **The summary of the change that wrote the files says it too:** the first change of the claims carries the retired claims' count and the first change of the sources the retired sources', beside what that change left out of its files (*1 community status and 1 retired claim were not imported: only a curation proposal sets them.*; if a summary would pass the message's 120 characters the reason goes, never a count); a family with no file left to write has its count said by the other family's change, and **a bundle whose every claim and source is retired makes no knowledge change: the report, the JSON and the command line say it** (`knowledge:       no claim or source file came in`). The lead's *Not in 0.5.0* sentence and SECURITY.md say it. *Tests:* 8 new in `knowledge/tests/unsettled.rs` (the retired two counted as nothing else, a retired file with no reason, a file that is not retired is never left out, an active file keeps the bundle's bytes, the sentence and verb for each count, the difference sentence only for keys, the summary and its bound, the counts add up); 6 in `import/bundle/tests/knowledge.rs` and 1 in `admin/bundle_tests.rs` (the command line's `knowledge:` lines, the all-retired one included) (the text and the JSON, singular and plural, all retired, the cut computed without them, the refusal by name of a file that names one, a retired file read and checked like any); **5 prikk-dependent tests in `tests/import_replay_knowledge.rs`** (a wiki with a retired claim and a retired source round-trips without them and says so, a family with no file left to write, every file retired, a claim citing a retired source refused at the plan with nothing made, a retired file changed since the plan); and part (G) of the end-to-end proof now retires a claim and its source through curation proposals (a second claim on another paragraph of `Help`): the export carries them, the dry run and the import say *1 retired claim and 1 retired source were not imported*, the new wiki has neither file nor claim page, and the first claim, which cites no retired source, comes back as before. *Output changes:* the plan and run lines above; `contents.knowledge_not_imported` has two more keys; the summaries of the knowledge changes may carry the retired counts. **No Japanese message** (English report words, as Z-1).

## [0.4.0] — 2026-11-25

**M4 — a wiki's rules, and moderation that hides without erasing.** Each wiki now has **rules you can read and change**. A *Rules* page (`/{wiki}/-/policy`) says in sentences who may comment, propose, review, accept, moderate and decide appeals, how many approvals an acceptance needs, whether you may accept your own proposal, which pages are protected, and **why the rules are what they are**: each change to them, with the proposal that made it. The rules live in the wiki's own repository (`governance/`), so they are versioned and signed like a page, and **they are changed like a page: by a proposal**, written through a form (never by editing a file), reviewed and accepted under the rules in force. A change that would leave the wiki with no one able to govern it is refused, by name. **A wiki that does nothing behaves exactly as 0.3.0 did**: the default rules are 0.3.0's. Every decision now says which role made it and under which version of the rules. The server's operator sets the limits no wiki can exceed. A *protection* asks more of whoever accepts a change to a page or to the pages under a title (a higher role, or a review), with a reason and, by default, an end date; the page says so.

**Moderators can hide what should not be shown, and never erase it.** A person who may moderate can hide the text, the summary or the author of a change, a proposal's text, summary or author, and a comment (in a proposal or in a claim's thread), each with a reason. In place of it a reader sees a *tombstone*: the item's place, the reason, the role and the date, never a name and never the note. **Pages, history, diffs, the raw source, permalinks, the API, the feeds and the export stop serving what is hidden**; what the history in prikk holds does not change (the moderation form says so, and lists the later changes that still hold the hidden text). Hiding can be undone, and every hide and every undo is in a public *moderation log* that names no one. The person whose work was hidden can **appeal**: another admin reads it and decides, and the decision is recorded and can undo the hide. A restriction on an account, a temporary protection, the decline of a proposal and a change of role can be contested the same way. Moderation, restrictions, protections, grants and appeal decisions are done on the web: **the API reads the rules, the protections, the log and your own appeals, and does not write them**.

**Removing a page no longer leaves a dead end.** A removed page says so: when, by which accepted proposal and why, and offers to propose bringing it back (the restore never copies text that moderation hid). A **claim or a source can be retired**, with a reason, through a curation proposal; its page keeps its sources and its thread and says it is retired. A file of the knowledge layer that the wiki cannot read can be replaced or retired by someone who may moderate. *Why is this here?* lists the sources a change attached. Recovery after a crash now also finishes a publication that was interrupted and works on any view.

**Japanese.** The owner of the inklkunn project has reviewed every Japanese message: those of 0.3.0 on 2026-11-19, and every message 0.4.0 adds or changes before this release. *Wiki* is now written in Latin letters in Japanese.

**Not in 0.4.0.** **There is still no way to remove content from the history for good** (planned with the operations work, before any public deployment: hiding is what moderation has until then); no governance forks and no free-standing page discussion; no spam or inclusiveness views for maintainers beyond today's rate limits; no licence per attachment; you still cannot attach an existing source to another claim; importing a bundle does not read threads and views back; a restricted wiki's raw source is "not found" if the content origin has a host of its own. No person who uses assistive technology has tested the site yet (the about page says so).

**Before you upgrade.**
- **The data migrates itself at the first start, and only forward.** The store's schema goes from 18 to 19 in one transaction (a failure rolls it back); the knowledge index and the index of who wrote what are derived and are built when asked for. There is nothing to run. **Back up the data directory first**: 0.3.0 refuses a store that 0.4.0 has opened.
- **The wikis you have behave as before**: the default rules are 0.3.0's, until someone proposes a change.
- **After the first hide in a large wiki,** a few requests for old versions of a page may answer *This text cannot be checked yet. Try again in a little while.* while the index of who wrote what catches up. The server builds it in the background after a hide and at start, using at most about half of one core: in a wiki of 2,000 changes it was ready in under two minutes. Nothing hidden is ever shown meanwhile.
- Everything that held for 0.3.0 holds: behind TLS, `INKLKUNN_TRUSTED_PROXIES` declared, the secret file readable by the service's user only (SECURITY.md); runtime prikk 0.54.0 or later (0.58.0 tested), bubblewrap and prlimit on the host, or the container image. New settings, all optional: `INKLKUNN_GOVERNANCE_ENTRY_MAX`, `INKLKUNN_GOVERNANCE_LIMIT_DAYS`, `INKLKUNN_APPEAL_PER_PERSON_PER_DAY`, `INKLKUNN_APPEAL_OPEN_PER_WIKI`, `INKLKUNN_APPEAL_OPEN_PER_PERSON`.

The entries below are in the order the work landed.

- **R-0 and M60 (0.4.0's first items; maintenance M56 – M60).**
  - **M56 — *Why is this here?* lists the sources attached in each change** (RFC 005 part 2 D-8 in full; recorded at the 0.3.0 readiness review). For each change the page names, it lists the source files that change created under `knowledge/sources/`: each as its reference **in text, never a link to the outside**, with a separate link to the line of a claim's page that cites it (a source no claim cites shows its reference alone; a source with no reference says so). A change that attached none says nothing. *The proposal's Sources field* stays as it is. At most 10 files per change and 40 per request are read and the rest counted; a file that cannot be read as a source is counted, never shown; a change too large for prikk to list says so, and is never read as having attached none. The API's provenance changes carry `attached_sources` (`sources` with `id` and `reference`, `unreadable`, `omitted`, `too_large`), and OpenAPI says so. A restricted wiki answers as an absent wiki does (RC-5's test is extended with a change that attaches a source). **No source page exists in the product** (the handoff said *a link to its own source page*), so the link goes to the source's line on a claim page that cites it.
  - **M57 — the signer reads a `refusal-v1` on a non-zero exit as prikk's refusal.** `report_outcome` (`verify`, `worktree-status`, `status`) checks `schema_version` first: a `refusal-v1` is `Refused` with its `message` (preferred over stderr, scrubbed of seed paths; an empty message falls back to stderr's words), never `Damaged`; a memory-ceiling death is still the ceiling; any other report is still the report.
  - **M58 — a doctor line of an unknown severity is refused.** `parse_doctor_output` refuses `<word> [PRIKK-…]: …` when the word is not `error`, `warning` or `info`, naming it (capped at 32 characters), instead of dropping the finding. **The handoff's shape rule was too broad as written:** real `prikk doctor` output also prints verification lines in the same shape under hyphenated names (`ref-publication [PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING]: …`, `publication-trust [PRIKK-TRUST-…]`), so a severity word is **one word of letters**; a hyphenated lead word is still skipped. Real doctor output of 0.55.0, 0.57.0 and 0.58.0 (clean, and the state a killed seal leaves) is kept as fixtures and parses.
  - **M59 — the joined image tag is attested.** The release workflow's `manifest` job (now with `id-token: write` and `attestations: write`) attests the manifest list's digest after the join, **and in rehearsal too, against the throwaway package's list only**; `pin-check` holds both and that no rehearsal step names the real image; *Verifying a release* names `gh attestation verify oci://ghcr.io/prikk-vcs/inklkunn:X.Y.Z` beside `-amd64`. The steps could not be run by the dev team: the rehearsal is their first run.
  - **M60 — the Japanese catalog is signed off and corrected.** The owner signed it off on 2026-11-19 (DR-7, all 1,315 messages as of 0.3.0), and the architect's final check corrected it: the meaning errors (§1), **one rendering per meaning** (§2: 修正版, レビュアー, 受け入れられている / 異論がある / 未解決 / 未決定, 裏付ける / 異議を示す, 出典との結びつき, 入手できる, タイトル, and 39 new rows in `docs/glossary.md` §1), the typography rules (§3: no さん after a person placeholder, half-width colons followed by a space, placeholders spaced from Japanese text except inside 「」, counted messages as one form) and the natural-Japanese rewrites (§4). Six tests hold the rules and keep the retired renderings out (`tests/catalog_checks/japanese.rs`; glossary §3.2). **Japanese is no longer a preview:** `JA_DEF.review` is `Reviewed` by the owner on 2026-11-19, `Accept-Language: ja` selects Japanese like any other language, the language switcher and page no longer label it a preview, and the accessibility statement says what was reviewed (*the messages of 0.3.0; later messages are reviewed at each release*). A language that is still a preview is still never selected by `Accept-Language`, only by the reader's own choice, and a test holds that.
  - **One test relaxed:** floor-check's `the_newest_section_has_a_lead_and_its_release_body_fits` no longer fails for an `Unreleased` section that has no lead line yet (it collects entries for a cycle and gets its lead at readiness); a lead, once written, and a release's own section are checked as before.
- **C-3 (0.4.0's R-0, corrections round): the kill matrix tolerates 0.58.0's form of a state 0.57.0 refused.** prikk 0.58.0 made `status` read the state a `seal` killed after it published leaves (our ask 4), so a kill that lands where `status` and `doctor` tell different stories (`status` says the queue is already sealed while `doctor` names no pending cleanup; `status` reads an ordinary queue while `doctor` names one) ends recovery with M51's witness error, which is the designed, fail-closed answer, but `acceptance_kill.rs` had a tolerance only for 0.57.0's form of the state and failed once in a full run on 0.58.0 (CI now runs 0.58.0). The `inside` rows now tolerate it: recovery fails closed in a plan and in a run, nothing is written, the wiki stays flagged, the repository is kept for study (`INKLKUNN_AK_KEEP`), and the table line names the form. `docs/RECOVERY.md` has a section for the state (what the operator sees, what to run first, that recovery does not act on two answers that disagree). The state the soak found (a `seal` killed after it published its block, before the ref log was written: `status` says `already_sealed` while `doctor` names only `PRIKK-VERIFY-REF-POINTER-LEADS-LOG`) is recorded as ledger PK-49, with a question for prikk; up to 0.57.0 it was the plan's `doctor-trouble` stop, so the safety is the same and only the form differs. The product is unchanged.
- **C-1 and C-2 (0.4.0's R-0, corrections round): two Japanese leftovers.** The accessibility statement's sentence about the Japanese review (`about.accessibility_languages`) says whose review it was: *the owner of the inklkunn project* (inklkunn プロジェクトのオーナー), in both languages, with a glossary §1 row saying it is said only of the project's own review, never of a wiki or a server; and `changes.machine_assisted` and `changes.machine_assisted_only` say 自動化ツールの補助 instead of 機械の補助, as `changes.filter_automated` does (one rendering per meaning), with 機械 added to the retired renderings in `tests/catalog_checks/japanese.rs` and glossary §3.2.
- **M61 (0.4.0, beside G-T1): recovery finishes the publication of a `seal` that was stopped before it wrote the ref log.** The soak behind C-3 found a state that recovery could only refuse and that no operator could finish by hand: a `seal` killed after it moved the ref's pointer to its block and before it appended the ref log's record. `prikk doctor` names exactly one error, `PRIKK-VERIFY-REF-POINTER-LEADS-LOG` (way out: `prikk ref complete <view>`), the block is in the history, the patch is still queued, and `status` says `already_sealed` on 0.58.0 and refuses on 0.57.0; `ref complete` signs with the wiki's maintainer key, which only the signer holds, so the wiki stayed flagged until a developer helped (ledger PK-49). Recovery now plans a new step, **`complete-ref-publication`** (`RecoveryOp::CompleteRefPublication`, `Recover::complete_ref_publication`), then P15's `complete-publication`, then the records, **on both versions with the same plan**. It is K19's `ref complete` step, widened from a view's creation to an act's own seal, under K19's witnesses read again at the step: `doctor` names exactly that one error, in prikk's words, for the act's **own view**; one unfinished act, on that view, whose message, base and files (to the digest) are those of the block the pointer leads to; `prikk ref complete <view> --plan-only` names that ref, **that block** as its target and as the leading state, the ref log's last record as the state before it, the block's own sequence next and no partial tail (compared with the history, not trusted); the queue is that one patch (the text of `status`; on 0.58.0 `status --format json` says `already_sealed` for that block and lists that patch only, on 0.57.0 it must refuse with the integrity error and nothing else is read from it); no foreign process, the write lease, no key retirement unfinished (the step signs); afterwards the tip is the same block and `doctor` no longer names the lead. **Everything else stays a stop:** a lead for another ref, a second error or lead, the lead in other words, an ordinary queue beside it (`doctor-trouble`); a view that is not the act's, a block that is not the act's (`published-block-is-not-the-act`); `status` naming another block or a queue that is not the block's patches (a witness that cannot be read). **M51's witness error keeps only the true contradictions** (`already_sealed` beside a `doctor` that names no error at all, an ordinary queue beside a named cleanup, `status` against the history): a lone `POINTER-LEADS-LOG` beside `already_sealed` is not one any more. The kill matrix has a deterministic row for it (*prikk seal published, ref log not written*, for an acceptance and for a system act: the real `seal` runs to completion, then the ref log's containers and the queue's files are put back and the four locks a killed `seal` leaves are written), and the rows that land in the state by chance now end in full recovery; C-3's tolerant branch stays for the true contradictions. `docs/RECOVERY.md`'s section on the disagreement becomes *A `seal` that was stopped after it published, before it wrote the ref log: finished by recovery* (what you see, the step and why, what still stops), and ledger PK-49 (v1.10) says what recovery does. No new crate, no schema change.
- **M61 corrections (0.4.0): the act's own view, and the witness error says what it means.** (C-2) The step that finishes a killed `seal`'s ref log is for **the act's own view**, whichever view that is, not only the wiki's default view: a proposal may be accepted into another view, and a `seal` killed in the same window there leaves the same state with no way out. The lead must still be the act's view (the reader and the signer's record check require it); `Witness.default_view` is gone and the stop `published-block-is-not-the-act` no longer mentions the default view. (C-1) The witness error for *the queue is already sealed while `doctor` names nothing* now says *… while prikk doctor names no error at all*, which is the rule.
- **M62 (0.4.0, beside G-T1): recovery on a view other than the default view, run end to end on a real prikk; one defect found and fixed.** The core integration world can now make the wiki's second view the way a person does (`create_view` through the acceptance service) and accept a proposal into it through the real acceptor (the proposal names the view; the recorded intent carries `heads/other`), so `wiki recover` is run in full, plan shown and then run, for a `seal` killed **before its ref log** on `heads/other` (M61's state) and for **P15's own state** there (published, queue not drained), each with and without the locks the killed process left, on prikk 0.55.0, 0.57.0 and 0.58.0. Both show the lead's steps for that view (`clear-locks`, `complete-ref-publication`, `complete-publication`, `restore-worktree`, `end-sealed`, `verify`, `reconcile`, `clear-flag`), `verify` green, exactly one new block on `heads/other` and `heads/main` unchanged, the act ended, the flag cleared, the worktree exactly what an uninterrupted acceptance into `heads/other` leaves (a clean copy of `heads/other`: the acceptance switched it there), and a write afterwards on both views. **The question the plan's `restore-worktree` raises was answered by runs that fail when the wrong baseline is restored** (the two views differ in the pages the worktree is made dirty on): the signer puts back the baseline of the view the worktree is a copy of, which is the one prikk calls current, whichever view the act is on. **The defect:** the plan named the *act's* view for that step, so an acceptance into `heads/other` that was refused over the unclean worktree of `heads/main` (or the other way round) said *put the worktree of heads/other back* while the worktree of `heads/main` was restored, in the plan, its record and the audit trail. The plan now names the branch prikk says the worktree is on (the act's view where `status` could not be read, as before); a plan unit test and two real-prikk tests (and a third for the same case on the view itself) fail without it. The ledger's v1.11 version line is closed (its parenthesis), and `docs/RECOVERY.md` says which view's worktree is put back. Five prikk-dependent tests are added.
- **G-T1 part A (0.4.0, RFC 006 D-1 – D-4): the rules of a wiki as types, a schema, a reader and a validator; nothing reads them yet.** `inklkunn-core::governance` is pure: it registers no route, reads no request and touches no store, so **no wiki's behaviour changes**. **The rule above every task is a test first** (acceptance criterion 1): 0.3.0's authorization is written out as plain data in the test (for each of the ten actions the lowest role, and the maintainer's self-acceptance below three maintainers, and no approvals), and `Policy::default()` and today's `Action::minimum_role` are both held to it. **The files:** `governance/policy.yaml` (`entry`, `rungs.comment / propose / review / create_view / accept / moderate / decide_appeal / grant_up_to`, `acceptance.approvals / self`, `knowledge.review_after`, `promotion.<rung>`, `protect`) and `governance/constitution.yaml` (`policy_change.rung / approvals`, `constitution_change.approvals`), in the frontmatter's plain YAML subset like `knowledge/` and, like it, with no version key (a key the schema does not have is refused). Enumerations are closed, unknown and repeated keys are refused, and the sizes are bounded (at most 128 KiB for a policy and 16 KiB for a constitution, 32 standing protections, 600 characters of a promotion text, 300 of a reason, 255 of a title; no control, direction or line-separator character or byte-order mark anywhere). **The defaults are constants in one place** (`governance::defaults`), each documented against the 0.3.0 behaviour it reproduces; the admin actions are always `admin` and reading always `observer`, whatever a policy says. **The validator refuses by name** (`Refusal::name()`, stable: `wrong-shape`, `unknown-key`, `repeated-key`, `unknown-value`, `out-of-range`, `bounds`, `forbidden-character`, `missing-key`, `duplicate`, `ordering-propose-above-review`, `ordering-review-above-accept`, `ordering-moderate-below-reviewer`, `platform-limit-entry-max`, `platform-limit-limit-days`, `outside-default-view`), and a refusal names the file, the schema's field and, where it can be said, the line, and **never repeats what the file said**. A governance file in a view that is not the default one is refused with its own function (`refuse_outside_default_view`). A file already in the repository that cannot be read is a `ReadFault` (`governance/policy.yaml, line 4: <rule>`), which is what will make writes refuse while the wiki still reads. **A standing protection is spelled so that it cannot be misread:** exactly one of `path` and `namespace`, a page *title* in one form (`Help/` and ` Help` are refused, not read as `Help`), `require: review` or `require: {rung: maintainer}` (a bare rung's name, `require: reviewer`, is refused, because `review` is not `reviewer`), and a required reason; **a namespace covers whole path segments below it** (`Help` covers `Help/x`, never `Helpful/x` or `Hel/p`, and not the page `Help` itself, as the read API's namespace filter already has it). **The platform constitution (D-3):** `INKLKUNN_GOVERNANCE_ENTRY_MAX` (`none`, `observer`, `questioner` or `contributor`, default `contributor`) and `INKLKUNN_GOVERNANCE_LIMIT_DAYS` (1 to 3650, default 90) are settings of the operator's, in the configuration table and refused at start-up by name; a policy above a limit is refused at acceptance, naming it, and a policy that is above one later (the operator lowered it) is read as if it were at the limit, with the values lowered listed. The approvals warning (`approvals_unreachable`) and what a governance change needs (`GovernanceChange::required`) are pure functions for the acceptance code; **the hatch is not here** (it is acceptance's, part C). The settings are read by `config::platform_limits`, which `serve` does not call yet (part C wires it).
- **G-T1 part B (0.4.0; RFC 006 D-6 – D-10, D-14, acceptance criterion 14): store schema 19 holds every table governance and moderation need, and the upgrade from 0.3.0 is tested end to end.** (**The migration**, `SCHEMA_VERSION` 18 to 19, forward only, in one transaction at the first start, **no repository written**:) six tables, additive, so that G-T2 – G-T5 add none. Five are **authoritative** and written once in the database itself (the audit log's triggers: an `UPDATE`, a `DELETE` and a replacing `INSERT` over any unique key are refused): `grant_decisions` (who acted and at which rung, under which policy block, the person, the rung before and after, a revocation being a decision whose rung after is none, a reason, the appeal whose overturn it is), `restrictions` and `protections` (a **chain of events**: set, renewed, lifted, reversed, each naming the one it follows, followed by at most one, so *active* is the end of a chain that has not run out and a measure **ends by the clock**, never by a row something must write), `tombstones` (hide and unhide of one of four kinds of item and of its parts, content, summary and author; six reason categories as a closed set; a note for the `moderate` rung; the person it is about; the decline's own record for a hide that declined a proposal; an unhide follows a hide of the same item and parts, once; **no hidden text is in the table**) and `appeals` (the action appealed and who took it, the text, open, upheld or overturned; **one open appeal per action per person** by a partial unique index and a trigger; **decided once**, by neither the appellant nor the one who took the action, with the database holding both; an overturn names the record that reversed the action, of its kind). Every free text is bounded in bytes, every account a foreign key, every closed set a `CHECK`, and each lookup a surface needs an index (a person's restrictions, a target's protections, the moderation log, an item's tombstones, the appeals queue, a person's appeals). The sixth, `governance_derived`, is **derived** (one row per wiki and tip: the block that set the rules, the two files as read, the fault with its file, line and rule), dropped and rebuilt with the rest of the derived store. *Show hidden content* has no table: it is an event of the audit trail, which is already append-only and never carries content. (**The store**, `inklkunn_store::governance`:) the row types as plain data, `GovernanceStore` (SQLite and memory, the same rules in the same words: `record_grant_decision` changes `role_grants` **in the same step** and refuses a stale rung before; restriction, protection and tombstone events with their chain rules; `decide_appeal`, which writes **the reversing record in the same transaction** as the decision; the appeals' quota reads, `open_appeal_count` and `appeals_since`, which count as RFC 004 D-11 counts proposals) and `GovernanceSnapshotStore` for the derived row, in a trait of its own beside `DerivedStore` so that nothing that implements that one changes. **Tests** (36 on both stores, 9 on the database's own refusals and the migration; none needs prikk): the chain rules, the clock (a restriction ends at its end, not after), exact matching of a protection's target (`Hel` is not `Help/x`), the closed sets, the bounds in bytes, the appeal rules, the atomicity of an overturn, the snapshot's drop with `clear` and `retain_tips`, an 18-schema database migrated with its rows intact and the new tables empty and working, a migration that fails part way leaving version 18, and the migrated schema equal to a fresh one. Mutated, they failed each time: a `CHECK` removed, the unique index removed, the migration out of its transaction, the version constant not moved, the expiry compared with `>=`, the reversal not written, the role grants not changed, a trigger switched off. (**The upgrade test from 0.3.0**, `serve/writes_on/tests/upgrade_0_3_0.rs`, one more prikk-dependent test:) a data directory made by the **0.3.0 release binary** (pinned by checksum, commit `599d4cd`: a wiki, three accounts, an accepted change, a claim with its source, a curation, a comment in the claim's thread, a view, one proposal left open) is opened by this tree: the store goes from 18 to 19, the repository holds the four blocks 0.3.0 wrote and nothing more, the five authoritative tables are empty, **the pages 0.3.0 served are this tree's byte for byte** after the same masks as the 0.2.0 test (the ports, the stylesheet's name, a form's token, the footer's version, the preview notice 0.3.0 printed) with exactly **one section** taken out by name (the sources a change attached, on *Why is this here?*, 0.4.0's M56) and two stylesheet rules changed to match, the three accounts sign in with their old passwords, the signer opens over the old key store, the open proposal is accepted, and a new one is proposed, reviewed and accepted. The 0.2.0 test is kept, and its expectation is now **15 to 19**; its harness (the one place that starts a release binary) is shared. **CI and the release gates install both releases** (`UPGRADE_FROM_0_2_0_SHA256_X86_64` and `UPGRADE_FROM_0_3_0_SHA256_X86_64`, the version spelled in the name, each in a directory of its own), and the with-prikk run fails on `skipping: inklkunn 0.3.0 not found` as on 0.2.0's; `floor-check` now holds **every recorded release** to its rules (downloaded from this project's release of that version, checked against its checksum before it is unpacked, checked to be that version, on `PATH` in its own directory, its skip line in the guard) and a release added later is held without a rule written for it, each with a planted failure.
- **G-T1 part C (0.4.0; RFC 006 D-1, D-4, D-5, acceptance criteria 1 – 5 and 12's record): the rules of a wiki are read from its repository and decide, and a change to them is judged before the signer is asked.** (**The rule above every task, first:** a test compares the real `Authorizer` with a frozen copy of 0.3.0's rule, for every principal, each of the ten actions, every grant and none, every visibility, every scope, the wiki there or not and every kind of resource, over a store with no `governance/`, with the rules read by the real loader as well; and 0.3.0's rule about accepting one's own proposal is held for one to five maintainers against a frozen copy.) (**The snapshot:**) `authorize()` reads **the policy in force from the default view's tip only**, through the read service, which keeps it as a derived row by `(wiki, tip)` and builds it again from the repository when the row is missing (one `tree` of `governance/`, one `cat` of each file there, and a walk of the view's newest 256 blocks for the block that last changed one, each block asked about once); clearing the derived store gives the same rules back. A handler can never pass one in. **The rung** an account holds is the higher of its grant and `entry`, then capped (the cap is a hook, always none until G-T2); `entry` gives nothing in a `restricted` wiki. A decision the rules cannot change (a read, an anonymous caller, an absent wiki, a stranger to a restricted wiki) does not ask for them, so a read costs no walk and an absent wiki and a hidden one are still asked alike. **Every consequential decision's audit event names the rung and the block**: `rung=maintainer; policy=0123456789ab` (`policy=defaults` for a wiki with none). The operator's two limits are a field of `WebSettings` and read at start (a bad value is a start-up error), and a policy above one is read as if at it, with the list of what was lowered kept for the policy page. `knowledge.review_after` is the wiki's own where its policy sets one. (**A governance file that cannot be read** in the repository, by import or by hand, makes the wiki refuse every write, to everyone who may read it, with a sentence that names the file and the line; to anyone else it is the answer a wiki they may not see gives. **The repair, so that no state leaves a wiki unable to change its rules:** an admin may propose, and accept by the hatch, a change that touches the two governance files and nothing else, and the default policy judges it; a proposal of a page, or of a page and the rules, is refused with the same sentence.) (**Acceptance:**) `acceptance.approvals` N means N distinct accounts other than the proposer approved **the latest revision** and **still hold the review role**, counted before the lease and again under it; `acceptance.self: never` is never, and `small-wiki` is 0.3.0's rule over the one constant (`SELF_ACCEPTANCE_BELOW`, written once in `governance::defaults`). **A change to `governance/`** needs the constitution's rung and approvals (a change to both files, the stricter), except **the hatch**: an admin of the wiki, with a credential that carries the admin scope, needs no approvals and no rung beyond their own, and **the acceptance record names it** (`AcceptanceRecord::hatch`); the hatch lifts `acceptance.self` for a change to the rules, so that the sole admin of a wiki whose policy says *an admin accepts* and *never one's own* can still change them. A governance file is **never merged**: when the tip's text is not the base's, the proposal overlaps and goes back to its proposer with both texts. Before the signer is asked each governance file the change writes is judged by name (the schema, an unknown key, the ordering rule, a platform limit), a path under `governance/` that is neither file is refused, and so is a proposal in a view that is not the default one; nothing is written, the proposal stays held, and its page says the file, the line and the rule in both languages (`outcome.governance_invalid`; the API: `422 unacceptable`, reason `governance-invalid`, with each refusal as file, rule, field and line, never what the file said). A proposal can write exactly `governance/policy.yaml` and `governance/constitution.yaml` (`Invalid::GovernancePath` for anything else under it, or a rename of either), and the propose API accepts those two paths. (**The records:**) a reviewer's decision names **the rung they held and the block of the rules** (`DecisionRecord::reviewer_rung`, `policy_block`) and an acceptance **the block and the hatch** (`AcceptanceRecord::policy_block`, `hatch`; its `policy_version` is `governance-1` for a wiki with rules and `bootstrap-1` for one without). **Store schema 19 is amended in place** (it is not released): four columns, added by `ALTER TABLE` in the same migration, null or 0 for a row 0.3.0 wrote, which is read back as one that recorded none (a test builds a 0.3.0-shaped database and reads it); both stores refuse a block that is not lower-case hexadecimal. (**The approvals warning**, computed on read and kept nowhere: when the rules ask for more approvals than the people who could give them for this proposal, its page says *no proposal can be accepted until more people hold the role that reviews*; not when `entry` gives everyone the review role.) 31 new messages in both catalogs with their glossary rows (and the word *moderate*), none of which says *official*. **Tests:** a real prikk for criteria 2 – 5 (`tests/governance_accept.rs`: a policy change by proposal and the record that names the new block; each refusal by name with the repository, the proposal and the acceptance records unchanged; a platform limit; the warning and the hatch; a wrong-shape file written outside inklkunn by a system act and the repair end to end), the memory world (approvals counted on the latest revision, a lost rung, the proposer's own approval, `self: never`, the constitution's rung, both files, the credential's scope, an overlap), and the product end to end (`serve`'s own wiring: a policy accepted through the write API changes who may accept, the warning on the page in both languages, the admin's token accepts back). Eight prikk-dependent tests are added (seven in `tests/governance_accept.rs`, one for the product).
- **G-T1 corrections C-1 (0.4.0; Medium): a change to the rules is its own proposal, so the hatch can only ever cover the rules.** The review found that the hatch (an admin's acceptance of a change to `governance/`, with no approvals and without `acceptance.self`) covered **the whole change**: under `approvals: 3` and `self: never`, an admin could change a page, add a no-op edit of `policy.yaml`, and accept their own proposal with no approval. A proposal that touches `governance/` now touches nothing else (a page, a rename, a knowledge file): it is refused by name, `Invalid::GovernanceMixed` (the API: `422 unacceptable`, reason `governance-mixed`; the sentence *A change to the rules of this wiki is proposed on its own…* in both languages), when a draft is saved, when it is sent and at each revision, and **again at acceptance**, before the lease and under it, for a proposal made before the rule (a record the service did not judge), by the same word and before the signer is asked. Changing both governance files together is one change to the rules and stays allowed, held to the stricter requirement. **The hatch also checks for itself**: it covers a change only when every path the change touches is under `governance/`, so a change that reaches it mixed is judged by the policy's approvals like a page. Tests: the review's scenario refused at proposing and at acceptance; each of the three guards is tested on its own (the acceptance's check before the lease, `check_governance` over the prepared files under it, and `judge` for the hatch), and each fails when its guard is removed.
- **G-T1 corrections C-2 (0.4.0): under the lease, the rules are the rules of the state the change is signed on.** The acceptance's judgement under the lease read the rules through the tip the service holds for five seconds, while the change is signed on the tip it has just read: a seal by another process (`inklkunn admin` seals from its own), or an older state put back in the cache, could judge a page by a policy that no longer stood (a policy raising `approvals` from 0 to 2 was accepted, and a page proposal was then judged by 0 and signed on the new tip). The read service has `rules_at(wiki, tip)`, which answers for a tip the caller has just read, and `rules_of` is that on the held tip; under the lease the acceptance reads the default view's state (the proposal's own tip when the proposal is in the default view, the default view's tip read for it otherwise) and judges by its rules: the acceptor's rung, the approvals and the rung their givers still hold, `acceptance.self`, and the block the record names. The judgement before the lease keeps the held rules (it is advisory; the one under the lease decides). Tests: the cached tip held while the repository has moved on to a policy that asks for an approval, for a proposal in the default view and for one in another view; each fails when the held rules are read under the lease.
- **G-T1 corrections C-3 (0.4.0): while the rules cannot be read, every write refuses but the repair, the ending of a proposal included.** The repair (an admin accepts a change that touches the two governance files and nothing else) let an admin pass the *accept* check in that state, and declining, sending back for a revision and setting another's proposal aside check *accept*, so an admin could still end any proposal of a page while the wiki said that every write refuses. Each of the three now refuses with the file and the line (`rules-unreadable`) unless the proposal touches only the governance files, by the same definition the acceptance applies to a change (`governance::only_governance_files`: at least one path, each one of the two files). Setting one repair aside for another stays possible for an admin when both proposals are of the rules (the rule that every write refuses had made *supersede* impossible in that state for everyone, since proposing on a proposal is not on a governance file). Tests: each of the three on a page proposal is refused and the proposal is as it was, each on a proposal of the rules is done, and a maintainer is refused; each fails when its check is removed.
- **G-T1 corrections C-4 (0.4.0): a disabled account's approval does not count.** The approvals an acceptance counts were those of people other than the proposer who approved the latest revision and still hold the review rung, but the rung was read from the grant and `entry` and never from the account, so an operator who disabled a reviewer they no longer trusted still had that reviewer's approvals count. An approval now counts only while its account is not disabled (an account the store does not know counts for nothing); the decision stays recorded, and it counts again if the account is enabled again. It is counted at acceptance, before the lease and under it, as the rest of the count is. Test: two approvals, one account disabled, the acceptance refused with `approvals-missing` (1 of 2), the account enabled, accepted; it fails without the check.
- **G-T1 corrections C-5 (0.4.0): the rules fail closed on every shape, and the 0.3.0 comparison pins its own inputs.** A directory, a link or any entry that is not an ordinary file where `governance/constitution.yaml` or `governance/policy.yaml` belongs was skipped by the loader (it looked only for entries of kind `file`) and read as the defaults, so the rules said less than the repository did. It is now a read fault naming the path, as a file that cannot be read is: refusal `not-a-file` (`Refusal::NotAFile`; the catalog sentence *Where this file belongs there is something that is not an ordinary file.* in both languages), kept in the derived row and read back whole, and the block that made the directory is the one the fault names. The loader decides by one function over the listing it already has (`shape_at`, one pass): an entry of the path whose kind is not `file` or whose mode's type bits are not a regular file's, or anything below the path (the listing names files, so a directory is told by what is in it). prikk keeps no links (`commit` refuses one: *worktree symlink authoring is out of scope*), so a directory is the one non-file a real repository holds there; the other kinds are covered by the loader's own unit test. A wiki in this state refuses every write until an admin clears it: the admin's repair is one proposal that removes the files below the path and writes the file there (correction D-1, below). **The frozen comparison with 0.3.0's rule** (acceptance criterion 1) now writes its inputs out: the six roles and the five scopes as literals, the rule's `>=` compared by a rank taken from those lists and not from the product's own order, a governance file as a page among the resources (8 per wiki), and a test that the product's `Role::ALL`, `Scope::ALL` and orders equal the literals, so a drift fails loudly. Tests: the loader over directories at each path and over every kind of entry; a real prikk with a directory at the path (every write refused naming it, the page still read, nothing written); the frozen table; each fails when its guard is removed (the skip restored; the below-the-path check; the kind and mode check; the product's role or scope order swapped; a rule that treats a governance page differently). One more prikk-dependent test.
- **G-T1 corrections C-6 (0.4.0): the block that set the rules does not move while the rules do not.** The block a decision names (*under the rules as of `<block>`*) was found by a walk of the view's newest 256 blocks, and for a policy older than that window it was the oldest block the walk looked at, which **moved forward with every new tip** while the rules stayed the same: two decisions under one policy named two blocks, and a link to *the rules as of that block* led to a block that had nothing to do with them. The rules of a new tip are now built by walking back from the tip **only until a block that changed a governance file or the tip of the wiki's previous snapshot** is met, and when the two read the same (both files and the fault) they name the block the previous one named. The previous snapshot is the one this process built or read last (kept in memory beyond the held tip, which a seal forgets) and, when it has none (a server that started), the newest row of the derived store (`GovernanceSnapshotStore::latest_governance_snapshot`, ordered by when the row was put, the later of one second last; a row that cannot be read is a miss, and an older one never stands in for it). **Only a cold build can name a later block than the one that set the rules**: the derived store cleared (`clear_derived` clears the memory too), a previous tip that is not behind the new one within the window (a view put back, a wiki not looked at for more than 256 blocks), or files that differ though no block of the walk changed one are the walk of the newest 256 blocks, which names the oldest it looked at, and the next tip inherits that name. A block that made a directory where a file belongs is recognized as a change of the file. No schema change (the row already had `built_at`). Tests: a policy older than the window names the same block across ten new tips, each asking the history about one block; a change of the governance files among them names its own block and the next tips keep it; a cold build (derived store cleared) still builds and names the oldest block of the window, and the next tip names it again; a previous tip beyond the window is not walked to and the build is bounded; files that read differently are not inherited; a server that starts inherits from the newest stored row; the store's latest row on both stores. Each fails when its guard is removed (the inheritance, the meeting of the previous tip, the files check, the store's row, the memory, the clearing of the memory).
- **G-T1 corrections C-7 (0.4.0): OpenAPI names the refusals of the rules of a wiki, and a refusal that is not described fails a test.** The document is generated from the server's route table and the endpoints' `Doc`s, and an operation's refusals are told in its description (as `knowledge-check-unstated` and `claim-paragraph-removed` are). On proposing (`createProposal`, `saveDraft`, `submitDraft`, `reviseProposal`) it now says `governance-path` (a file under `governance/` that is neither of the two, and a rename of either) and `governance-mixed` (a proposal that names a governance file and anything else). `acceptProposal` says `governance-mixed`, `governance-invalid` (with `refusals`, a list of `{file, rule, field, line}`, never what a file said), `governance-rung` (`needs`), `approvals-missing` (`needed`, `have`, and who is counted) and `rules-unreadable` (`file`, `rule`, `line`), and lists `422 unacceptable` among its problems; `declineProposal` and the introduction say `rules-unreadable` (every write of a wiki whose rules cannot be read refuses, a read never). The `Problem` schema names the members these carry (`reason`, `refusals` with its entries, `needs`, `needed`, `have`, `file`, `rule`, `line`). **The tie that did not exist:** a test builds the real problems from the real refusals (`acceptance_problem` over each of the refusals of the rules, `invalid_word` for the two proposing refusals) and fails when an operation that can refuse with a reason does not say it, or a member a problem carries is not a member of the `Problem` schema; each fails when a reason's sentence, a member's schema or the introduction's mention is removed.
- **G-T1 correction D-1 (0.4.0): a repair can remove what stands where a governance file belongs.** Under `governance/` a change **writes** only the two files, as before, and **may remove any path below it**. In a sound wiki nothing else is there, so the rule opens nothing; in a wiki where something stands at or below a governance path (C-5's `not-a-file`: a directory where `governance/policy.yaml` belongs, with files in it, made outside inklkunn), an admin's repair is **one proposal** that removes the files below the path and writes the file there (or removes them and leaves the wiki on its defaults). It is judged as every repair is: governance only, the hatch, the default policy, and the acceptance record names the hatch and the block of the broken state; a removal below a file's place is a change to that file (the constitution's rung and approvals for anyone but an admin), a removal of a path that is below neither file changes no rule (the ordinary acceptance, in a wiki whose rules can be read) and is never part of the repair of one that cannot. **Refused still:** a *write* of any other path under `governance/` (`governance-path`, at proposing, at each revision and again before the signer), a rename into or out of it, and a removal beside anything that is not under `governance/` (`governance-mixed`: a removal is a governance path). **How it is done** (one patch, measured on prikk 0.55.0): the signer applies a change's removals before its writes and takes a directory a removal empties (never a directory of the bundle's roots), so the file can be written where the directory stood, and puts all of it back, directories included, when the change fails before `commit`; prikk keeps files and no directories, so the commit is the files' removal and the file's creation in one patch and `verify` is green. The API removes a path below `governance/` as it removes a page (`"text": null`; the proposal page says *removed*, in the same words as any file), asking only that there is a file there to remove, never what it holds (`ReadService::file_exists_at`: the file may not be text); the repair state lets an admin propose a removal of what is at or below either file. A repair made against an older tip is applied when none of the paths it names has changed since (compared byte for byte) and stops with the two texts when one has: a change to `governance/` alone is never merged and no path of it is read as a page. **Deleting a governance file itself** (`governance/policy.yaml`, `governance/constitution.yaml`) is allowed by the same rule: a missing file is its defaults, the change is judged like any change to that file (the rung the constitution asks, the approvals, the hatch for an admin), and a wiki with no governance file left has no block that set its rules (`policy=defaults`). Tests (eight on a real prikk in `tests/governance_accept.rs`: the repair from a directory with files at two depths, accepted by an admin's hatch in one block, `verify` green, the derived row rebuilt without a fault and with the repair's block, the held page proposal and a new one by a contributor accepted afterwards; the removal alone; an unknown file in a sound wiki removed and never written; a stray file waiting for the repair; the defaults after the removal of either file, each judged by its rung; a repair against an older tip applied, one whose file is not text applied, and one stopped by a path that changed; plus the acceptance, proposal, signer, read and API units): each fails when its guard is removed (the removal allowance; a write of an unknown path refused, at proposing and before the signer; a removal beside a page mixed, at proposing and before the signer; the removals before the writes; the directory taken away; what is below a file counting as that file in the authorization, the judgement and the definition of the repair; the change to `governance/` not merged; the existence asked of the listing and not of the text).
- **G-T3 (0.4.0; RFC 006 D-7, acceptance criterion 7; threat model C-3g): protections, standing and temporary, decided by `authorize()` and the acceptance, shown in one display.** A page, or the pages below a title, can ask more of whoever accepts a change to it. **Two kinds, one reading:** a **standing** protection is the policy's `protect` list (G-T1 parsed it; nothing evaluated it until now), changed only by proposal; a **temporary** one is a direct, recorded act of the `moderate` rung, with a reason and an end of at most the platform's limit (`INKLKUNN_GOVERNANCE_LIMIT_DAYS`, named in the refusal of a longer one), **append-only** in the store (`record_protection_event`: set, renewed, lifted, each following the one it follows), and **it ends by itself**: it is in force while the clock is before its end, and nothing is written for it to end. (**What a protection asks**:) `require: {rung: r}` asks that the account that **accepts** a change to the page hold `r` or a higher rung, on top of `rungs.accept`; `require: review` asks that the proposal's latest revision have **at least one approval** from someone other than the proposer who still holds the review rung and whose account is not disabled, counted exactly as `acceptance.approvals` is counted and **whatever it says** (the greater of the two applies). **A protection never restricts who may propose** (an outsider's proposal is what a review is for; `authorize(_, propose, page)` is decided as before and the form says what acceptance will ask). Where several apply (a page and its namespaces, a standing and a temporary one) **the stricter decides** (the highest rung; a review if any asks for one) and **all are listed**. **The admin is not exempt** (the hatch of D-4 covers `governance/` only, and no page); an admin may lift a temporary protection, as the `moderate` rung may. **Which pages**: G-T1's whole-segment rule, unchanged (`Help` covers `Help/x`, never `Helpful/x`, and not the page `Help`; `path: Help` protects that page); a protection is set on a **title** (`Help/Start`), and a repository path is mapped to its title; **a rename counts both its old and its new path**. (**Where it is decided**, C-3g:) `inklkunn-core::protection` is the pure reading (the notices, expiry, the stricter, what is lacking); `Authorizer::authorize(_, accept, page)` denies below the rung, failing closed when a protection cannot be read; the acceptance asks of **every page the change touches**, before the lease (an early refusal) and again **under the lease, with the rules of the tip it signs on and the acceptance's own clock, never cached** (a protection set after the early judgement is seen; one that ended no longer applies), and refuses with `AcceptFailure::Protected` naming every protection and what was lacking, before the signer is asked. **No template and no handler evaluates a protection**; the tests are over `authorize()` and the acceptance. (**The acts**, `Authorizer::{protect, renew_protection, lift_protection}`: they authorize `moderate` on the page or namespace (audited, allowed or denied), then record `protection-set`, `protection-renewed` or `protection-lifted` in the trail with `rung=…; policy=…` **before** the record is written, and refuse a reason that is empty, longer than 300 characters or holds a control or bidirectional character, an end of no days or beyond the limit, a second setting of what is in force and a renewal or a lifting of nothing.) (**One display**, `Authorizer::protections_on` and `protections_on_change`, existence-neutral: only to someone who may read the wiki:) the page, the proposal form, the proposal's page and every refusal show each protection once with its kind (*by this wiki's rules*, or *temporarily, until `<date>`*), what it is on, what it asks, and its reason (printed as text); the refusal page and the API's new `403 forbidden` / `protected` (`lacks`: `role` with `needs`, or `approval`; `protections`: a list of `{kind, on, title, requires, role, reason, until}`) carry the same, and OpenAPI says so (`acceptProposal`'s description, the `Problem` schema, and the test that ties the reasons the server emits to the text). **The form is web only** (`/{slug}/-/protect`, the `moderate` rung's: put in place, renew, lift; no write API, RFC 006 D-12), offered by a link on the page to whoever may. **Tests:** in memory, no template in sight: the act and who may do it (the policy's `moderate` rung), the limit and the bounds of a reason and a title, renew and lift, the audit, a review (not the proposer's own, not a request for changes, not a disabled account's; the greater of the policy's approvals and one), a rung (and `authorize(_, accept, page)` itself), the admin held to it and able to lift it, **the second before the end and the instant of it, with a controlled clock**, set between the early judgement and the lease, the policy's protections, both kinds at once, whole segments and the page of a namespace's own name, a rename's old and new paths, a restricted wiki's stranger told nothing, and 0.3.0's decisions unchanged with protections kept and none set; on a real prikk (4 tests): a standing protection proposed and accepted as a real change to the rules, enforced and lifted by another, a temporary one enforced and ended by the clock, one set under the lease, both at once; on the web: the display in both languages, the form, the limit named, every refusal page and the API problem. **48 new messages, in both languages**, with their glossary rows and six role names (*observer*, *questioner*, *contributor*, *reviewer*, *maintainer*, *admin*: オブザーバー, 質問者, コントリビューター, レビュアー, メンテナー, 管理者); the one test of routes is told of `/{slug}/-/protect`.
- **G-T2 (0.4.0; RFC 006 D-6 and D-7's restriction half, acceptance criterion 6; threat model C-3g, C-14f, C-14h): who holds which role, and a restriction that holds a person down until it ends.** **Web only** (RFC 006 D-12): nothing here is in the API but the refusal a restricted account is told; no route of the API sets, lifts or reads a role or a restriction. (**The people page**, `/<wiki>/-/people`, reachable from the wiki's *About* page:) the six roles lowest first, each with the wiki's promotion text (guidance: *nothing here promotes anyone by itself*), who holds each, what the wiki's `entry` gives everyone in a sentence (and, in a wiki only people who were granted a role can read, that it has no effect there), and **the reader's own role and what gives it to them** (a grant, or `entry`), never raw rules. It is for whoever may read the wiki, and a wiki a person may not read answers as one that is not there, byte for byte (the route-enumeration harness walks the new routes). **Who is named:** an account sees every name; a visitor with no account sees the names of the reviewers, maintainers and admins (reviewing and accepting are public acts that name their doer) and **only how many** hold each lower role. (**Setting a role**, *grant* and *revoke* being one act, a change of the role someone holds through a grant:) an admin gives any role; a maintainer gives or takes away a role **only when both the role the person holds and the role they would hold are at or below `rungs.grant_up_to`** (none: a maintainer changes no one's), so nobody is promoted above a maintainer's reach and nobody who already stands above it is demoted or revoked by them; **nobody changes their own role**; and the rule refuses to leave a wiki without an admin who can sign in. Each is **a recorded decision**: who acted, the role they held, the block of the rules they held it under and an optional one-line reason (500 characters), written with the role in one step (`GovernanceStore::record_grant_decision`); the form shows the wiki's promotion text beside each role, and a person is picked by a link from the page (a name, never the id) or by sign-in name or id. **`inklkunn account grant` and `revoke-grant` are unchanged for the operator and now record the same decision with no one acting** (no account, no role, no block), so the history of a role is complete. Grants stay in the service's store: not in the repository, not in the export. (**A restriction**, set by whoever holds the role the rules ask for moderating, `rungs.moderate`:) it caps one account at observer in one wiki: they read, and cannot comment, propose or review, until its end. It has **a reason the person is told** and **an end within the operator's `INKLKUNN_GOVERNANCE_LIMIT_DAYS`** (one to ninety days by default; a longer one is refused naming the limit). **A person restricts only an account whose role is below their own, and never an admin**: a maintainer cannot restrict a maintainer or an admin, an admin can restrict a maintainer, **nobody restricts an admin** (the operator's authority is the command line's) **and nobody restricts themselves**; an admin is never held down by a restriction an account had before it became one, so the wiki's rules can always be changed (INV-14). Restricting, renewing (a new reason and an end counted from now) and lifting early are each an event that names the one it follows; **a restriction ends by the clock and nothing is written for it to end**. It is read by `authorize()`'s own loader into the snapshot's cap for every write by an account (never for a read, so a restriction never reduces reading and a member of a wiki only members can read stays one), so a handler cannot pass one in, and the lookup costs the same for a wiki that is not there. (**What the restricted person is told:** on every page and every answer of the API that refuses them: *you are restricted in this wiki: you can read it, and you cannot comment, propose or review until the restriction ends*, **the reason, and when it ends**; the same on the people page and on **their own account page**, which now says the role they hold in each wiki they can read and what gives it to them.) A refusal that has another cause (a role too low, a token's scope) is never put down to a restriction, and no one else is ever told a restriction's reason: the list of who is restricted until when and why is the moderating role's, and the person's. The API's refusal is `forbidden` with `reason` `restricted`, `restriction_reason`, `until` (Unix seconds) and `explanation`, described in OpenAPI. Each act is **audited** as a consequential act: the authorizer's decision (`admin` for an admin's change of a role, `moderate` for a maintainer's and for every restriction) with `rung=…; policy=…`, then one event naming the act (`grant`, `revoke`, `restrict`, `renew-restriction`, `lift-restriction`) and whom it is about, written **before** the record. No new `Action` and no new problem code. (**Words:** 90 new messages in both catalogs, with glossary rows; the roles are named in both languages, *observer* 閲覧者, *questioner* 質問者, *contributor* コントリビューター.) Store: one read added, `GovernanceStore::active_restrictions_in` (every restriction in force in a wiki, for the moderators' list), on both stores; no new table.
- **G-T4b (0.4.0; RFC 006 D-13 and D-8's last bullet, acceptance criterion 13; threat model C-14f, RR-15): the export carries tombstones and never what was hidden, and SECURITY.md says what still holds it.** Written against the store's tombstone events alone (the acts and surfaces that write them are G-T4a's). **A history line or a claim-thread comment with a part hidden** is marked in two members, spelled the same in every file of the bundle: `suppressed`, the hidden parts as a list of `content`, `summary` and `author`, and `reasons`, an object from each of them to its reason category in the store's own words (`personal-data`, `harassment`, `unlawful`, `copyright`, `spam`, `other`; an object, not one word, because two hides of one item can have two reasons); and **it omits what is hidden**: a hidden `summary` is the line's `summary`, a hidden `author` is its `authors` (the people of the change, proposer and acceptor), a hidden comment `body` or `author` is the comment's own. A page revision's text is in no history line, so a hidden `content` there is the marker alone; its position, block, sequence number and kind stay. **What a hide covers:** the text of a page revision is the page's (a hide that names one page of a change that touched several marks that page's line only), but a change's summary and people are one message for every page it touched, so a hide of either on any page hides it on every line of that block; the revision of a proposal that was accepted is the block its acceptance sealed; a comment on a proposal and a revision that was never accepted are in no bundle, so a hide of one changes nothing and is not declared. **`users.yaml` lists a person only for what is not hidden:** one whose every appearance is hidden is not listed, and one hidden in one place and shown in another is. **The manifest declares it** only when the bundle holds such an entry: `inklkunn.tombstones` (`entries`, `marked_by: suppressed`, `reasons_in: reasons`, `hidden_content: omitted`) in inklkunn's own key, and a line in wiki-commons' own `fidelity.dropped` (a construct, a count and how), so a reader that knows nothing of inklkunn still finds the loss; the bundle validates against the schema and its checksums stay right. **An unhide ends its hide** (`hidden_parts` reads it): the export after an unhide is the export before the hide, byte for byte (a test). **An export with no tombstone is byte-identical to the bundle the code before this wrote**, against a frozen bundle committed beforehand (`tests/fixtures/export-before-suppression/`). `knowledge_records` now takes the governance and acceptance stores and reads every hide (a read that fails fails the export, so no bundle is made without it), `claim_discussions` takes the suppressions, `DiscussionComment` holds an absent body or author as `None` (what is hidden is never given to the writer), `Exported` has `suppressed`, and `export_bundle` (no records, for tests) is not told what moderation hides and says so. **`inklkunn wiki export` prints the count** of entries it marked. **The import fails closed:** a manifest that declares tombstones refuses the whole folder, naming `wiki-bundle.yaml` (*tombstones are not imported yet*), because the pages of such a bundle are complete and would enter a wiki with no record of what was hidden; tombstones are imported by RFC 007. **SECURITY.md has a section, *What still holds hidden content*** (hiding is not removal: the repository, the operator's backups and `archive export`, any copy made before the hide; removal is the operator's P-1 procedure, not offered yet; a person who must have content removed cannot get that from the moderation form; what the bundle does and does not carry), `docs/KEYS.md` and `docs/RECOVERY.md` say what an export made after a hide and before it hold, and a test ties the documents to the words the export writes. No catalog message is added (the import's refusal is an operator's command-line sentence, like the import's other refusals).
- **F-1 (0.4.0; G-T1's gap, found in G-T2 – G-T3's review, Medium): under the lease the acceptor must still hold the rung that accepts.** `Accept` was authorized before the lease and, under it, `judge` asked only that a rung exists and then compared it with what a governance change or a protection asked: a maintainer restricted, or demoted by a grant, while their acceptance waited for the lease held `observer` or `reviewer` there, and the change was sealed. Now, under the lease and before the protection check, the rung read there (under the rules of the tip the change is signed on, the restriction and the grants read at that moment) must reach `rungs.accept`, the hatch excepted. The refusal names its own cause: **`restricted`**, with the restriction's reason and end, when the person would hold the rung without the restriction, and otherwise **not allowed**; a protection that asks a rung is no longer blamed for it. (`Authorizer::restriction_refusal_under` is `restriction_refusal` under the rules given.) The approvals under the lease were already counted by the rung each reviewer holds then (`holds_review` reads the restriction and the grant afresh), and `acceptance.self` already reads the grants afresh. Four tests, in memory with the lease taken by the test's own observer: restricted between the early judgement and the lease (refused, nothing signed, the proposal unchanged), demoted by a grant, a restriction that is not the cause not named, and the rung judged before the protection.
- **F-2 (0.4.0; G-T2 – G-T3's review, Low): setting a restriction or a protection and the last-admin guard are one step with their record.** The *already in force* checks and the guard read, and then wrote, with nothing between: two moderators at once made two restrictions (and *lift* ended only the first, so a person stayed restricted after the page said *lifted*), and two admins demoting each other left no admin. `GovernanceStore` has three methods, on both stores, that check and record in one step (SQLite: the one `IMMEDIATE` transaction; memory: under the store's lock): `record_restriction_event_if_none_in_force` and `record_protection_event_if_none_in_force` (refuse a `Set` where one is in force at its time) and `record_grant_decision_keeping_an_admin` (refuses to take an admin grant away when no **other** account holds one and can sign in). Each refuses with `StateChanged`, nothing recorded; the services turn it into the plain word, **already restricted** (with its end), **already protected**, or **the last admin**, and the person who was late is told by name. *Lift* now ends **every** restriction and every protection in force on the target, each by a lifting that names it. Tests: three pairs of threads on the SQLite store, 60 rounds each, one barrier, exactly one of the two succeeds (restrict, protect, two admins demoting each other); on both stores, with no thread, the three methods' own refusals (the other person, the other title and kind, a disabled admin not counted), the service's two words, and both lifts. Mutated, they failed: each service call changed back to the plain record, each store check removed, the disabled test removed from the count, and a lift that ends only the first.
- **F-3 (0.4.0; G-T2 – G-T3's review, Low): protections are enforced by the acceptance's `judge` and nowhere else.** `Authorizer::authorize` carried a branch that denied *accept* on a **page** below the rung a protection asks, but the product authorizes *accept* on a **proposal**, never on a page, so the branch was never reached and the mutation that had "killed" it proved nothing. The branch (`protected`) is gone; `judge`'s check (before the lease and under it, with the rules and the clock of its own act) and its tests are the guard, and the module texts say so. **A protection limits acceptance only** (RFC 006 decision 13, intended): declining a proposal on a protected page, asking for a revision and superseding one stay with whoever the policy lets do them, because none of them changes the page. Tests: the three assertions that went through the branch are gone (`authorize(_, accept, page)` now says what the policy says, and a test holds that), and one new test holds that a maintainer who may not accept a change to a page protected for an admin may still decline one, ask for a revision of one and see one superseded.
- **F-4 (0.4.0; G-T2 – G-T3's review, Low): the audit trail never names an act that did not happen.** An act's event is written *allowed* before its record, so that nothing consequential happens unrecorded (RFC 006 decision 17, unchanged). Where the record then fails (someone got there first, the store failed), the act now leaves **a second event of the same act and resource, outcome `failed`, with the reason in one word** (`state-changed`, `already-restricted`, `already-in-force`, `last-admin`, `no-such-account`, `store-error`) after `rung=…; policy=…`; an event that cannot itself be written changes nothing, the act having failed already. It applies to every act that writes its event first: a grant and a revocation, a restriction set, renewed and lifted, a protection set, renewed and lifted. Tests: for each act the record is made to fail by a hook on the trail (the moment the act's event is kept, another act gets in first), on both stores, and the trail holds the two events in order with the same resource and principal and the word. Mutated, they failed: the follow-up event removed from the people service (four tests) and from the protections (two).
- **F-5 (0.4.0; G-T2 – G-T3's review, Nit): one rule for the characters of every reason, and the typed name in the trail.** A restriction's and a grant's reason accepted bidirectional control characters (only control and line characters were refused) while a protection's refused them; each is shown to other people, and a bidirectional character can make a line read as another. `governance::holds_only_allowed_characters` is now the one rule of the characters (`is_valid_reason` has it, and so does `clean_reason`); **the lengths stay as they were** (a protection's reason is at most 300 characters and may not be empty, a restriction's or a grant's is one line of at most 500, a grant's may be empty). *Probing sign-in names* (decision 7): the `moderate` (or, for an admin's grant, `admin`) decision's audit detail now ends `; typed=<what the person typed>` (trimmed, at most 100 characters, a control or bidirectional character shown as `?`), **whether or not the account exists**, so each probe is an audited decision that says what was asked (`Authorizer::authorize_noting`; `authorize` is unchanged). The store's rustdoc says a protection's `target` is a **title** (what a path spells), not a path. Tests: the reasons of all three acts with bidirectional, isolate and byte-order-mark characters refused, and the typed name kept for an account that exists, one that does not, and a long or hostile one. Mutated, they failed: the characters rule removed from `clean_reason` (three), the typed name not passed (five).
- **F-6 (0.4.0; G-T2 – G-T3's review, Nit): a restricted reviewer's approval is tested.** An approval stops counting while its giver is restricted, through the proposal service's own authorizer (a restriction caps the reviewer at observer; `holds_review`), not through the notifier. One new test, in memory, on a controlled clock: a policy of one approval, an approval on record, the reviewer restricted for a day; the acceptance is refused `approvals-missing` (one needed, none counted), nothing is signed and the proposal stays held; the second before the restriction ends it is refused still, at its end the approval counts again and the change is accepted. (The rig gained `Rig::acceptor_at(clock)`, an acceptor whose authorizer reads restrictions by the clock given, and reads restrictions at all, as the product's does.) Mutated, it failed: the loader not reading the restriction for a write by an account.
- **F-7 (0.4.0; G-T2 – G-T3's review, decision request 5): a maintainer's grant depends on the rung `maintainer` and on `rungs.grant_up_to` alone, never on `rungs.moderate`.** A maintainer's change of a role was authorized as `moderate`, so a policy with `rungs.moderate: admin` silently stopped maintainers granting even with `grant_up_to: reviewer`; one key should not quietly undo another. `Authorizer::authorize_grant` decides it from the two facts and no more (an account holding `maintainer` or more after any restriction, in a wiki whose rules can be read and whose `grant_up_to` lets a maintainer grant at least one role; a credential that carries `accept`), **audited as `grant`**, allowed or not, with the rung, the block and what the person typed. An admin's change of a role is still the `admin` action, and a restriction, a renewal and a lifting are still `moderate`. The people page's *may grant* was already computed from the two facts. **The route's guard is `read`, not `moderate`**: the grant form is read like the page and the core authorizes the act, so the route cannot carry the hidden dependency either (a change of a role is no `Action` of its own; the route-enumeration harness and the routes' own test say so, by name). Tests: with `moderate: admin` and `grant_up_to: reviewer` together a maintainer grants `reviewer` and is audited as `grant`, and does not restrict (in memory, on both stores); on the web the maintainer opens the grant form and sets the role, and the restrict form refuses them. Mutated, it failed: the maintainer's grant routed through `moderate` again.
- **E-1 (0.4.0; G-T1's D-1, found in its review): the page and the problem say what stands where a governance file belongs.** When a directory (or anything that is not an ordinary file) stands where `governance/policy.yaml` or `constitution.yaml` belongs, the wiki refuses every write and an admin repairs it with a change that removes what is there and writes the file (D-1), but nothing told the admin what to remove. The loader already read the listing; the `not-a-file` fault now **keeps the paths found at or below the file's place, in order, up to 50, and how many more there were** (`ReadFault::found`, `more`; `GovernanceFault::{found, found_more}` in the derived row, where store schema 19 is amended in place: two columns of the derived table `governance_derived`, `fault_found`, a JSON list, and `fault_more`, rebuilt like the rest of the row, with the table's own checks). **The unreadable-state page** (the refusal of a proposal, an acceptance and the people forms) says, after the fault's line, *These stand where the file belongs: …, and N more. An admin of the wiki repairs the rules by proposing a change that removes these and writes the file* (names shown as text, a control or direction character as `?`, at most 120 characters each); **the API problem** `rules-unreadable` carries `found` (the paths) and `found_more` (the rest) where the rule is `not-a-file`, described in OpenAPI and held by the test that ties each member to the schema. Said only to whoever may read the wiki, as the fault is: a stranger to a restricted wiki, an anonymous visitor and an absent wiki are told nothing. 2 new messages in both catalogs, with their glossary rows. Tests: the loader's listing (57 paths: the first 50 in order and *7 more*, kept in the row and read back by another process; fewer than 50 all of them; any other fault none), the page in both languages (names, a direction character shown as `?`, *and 7 more*), the problem's members, who is told, and the real-prikk repair test of D-1, which now takes the names it removes from the fault the page is built from, not from its fixture. Mutated, they failed: the names dropped when the row is read back, the count of the rest dropped.
- **G-T4a (0.4.0; RFC 006 D-8, acceptance criterion 8; threat model C-14f, C-15d, C-15f, INV-13, RR-15): tombstones: moderation that hides without erasing, over one list of surfaces.** **The list is code and a gate:** `inklkunn_core::tombstone::surfaces` names every surface that shows a revision's text, summary or author or a comment's body or author (the history row, the change view, a diff, the page as of a change, *Why is this here?*, *Compare views*, the recent changes and their feed, the proposal's page, its comments, the proposals' list and a page's discussion, a claim's thread, the inbox), with its routes, its API members and the test that proves it; a test fails for any guarded route that is in neither that table nor the list of routes that show none, so a new surface cannot be added without its row. **What can be hidden:** a comment's or a claim comment's body or author; a proposal's revision, or a page's change, in its text, summary or author. An accepted proposal's revision and the page's change are one content: one act hides both, in every place. **The text of a view's tip cannot be hidden** (in any open view; a later change that wrote the same bytes counts); its summary and author can, and the form says so and links to the change, where it is undone by a proposal. **Hiding the text of an open proposal's latest revision also declines it**, in the same act, with the category as the reason, and the tombstone event names the decline's own record. **The tombstone** says the category, the role and the date, never a name and never the note; the note is the `moderate` rung's, in the moderation log. **The acts are web-only** (a form, an unhide button and *show hidden content*, a POST that is audited before it answers, one line and never content, and is never cached): each authorizes `moderate`, writes the audit event (`rung=…; policy=…`) before the record and a `failed` follow-up if the record fails. **The moderation log** (`/{slug}/-/moderation`) lists item, category, role and date to whoever may read the wiki, and an unhide restores each surface exactly. **The API** gives `hidden`, `tombstone` and `tombstones` where a member can carry something hidden, and never the note. Every surface asks the same reader (`Tombstones`), over the same records; the raw reads of the acceptance are crate-private. 70 new messages in both languages. New store reads: `last_transition_position` and `tombstone_events_of_id`; no schema change.
- **G-T6 part 1 (0.4.0; RFC 006 D-10, acceptance criterion 10): a removed page answers `410 Gone` with its page, and offers the way back.** A title that leads to no page is asked of **the page's own history** (`ReadService::removed_page`: the newest change that touched the path, in at most three steps of the history page's bounds): if that change removed it, the answer is `410`, not the `404` that invites a new page; a title that was never a page, and a page that was moved, stay `404`, so the difference cannot be forged. The page says **when** (the change's number, and the moment its proposal was accepted when this wiki keeps the proposal), **by which proposal** (a link) and **why** (the proposal's summary, read in the one accessor `RemovedPage::reason`, which G-T4a's tombstones wrap). It offers **Propose restoring this page** to whoever may propose, and tells whoever may not why (the refusal's own sentences, a restriction's reason and end included). **The way back is read when the page is asked for, never taken from a form:** a **rollback** of the removing change (RFC 004 D-8) when its pages merge cleanly over the tip (the acceptance's own merge, over the pages the plan writes), else a proposal that writes the page again with **its last text** (`restore_edit`, a new page against the tip), else, when the last text is not text, the new page's form. The form is `/{slug}/-/restore/{title}` (`restore` guard: `propose`, the web's only way; a click on a way that is no longer the one offered is refused, 409, and shown again); it makes a **draft** the person can read, edit and send. The raw source (content origin) of a removed page is `410` with a link to the page, and the API's page, raw and fragment members answer a `page-gone` problem (410) with `change_id`, `proposal`, `reason` and `restore` (`rollback`, `last-text` or `none`); a restricted wiki answers a stranger as an absent wiki does, byte for byte, before any of this runs. 20 new messages and 3 problem messages (23 in all) in both languages. Tests: 10 through the router (`tests/removed_pages`), 3 on a real prikk end to end (`inklkunn-core/tests/soft_deletion.rs`: remove by an accepted proposal, the rollback accepted, the history showing the page made, removed and restored; the rollback blocked by a later change and the page written again with its last text; the newest change decides).
- **G-T6 part 2 (0.4.0; RFC 006 D-10, acceptance criterion 11; threat model C-15's *soft deletion*): a claim is retired by a curation proposal, with a reason.** A claim file gains one **optional** key, `retired_reason` (one line, at most the format's text bound), which is allowed **only where `lifecycle: retired`**: a version 1 file without it reads, and is written, byte for byte as before, and a claim that 0.3.0 said was retired (no reason then) still reads as it did. **Retiring needs a reason where it is newly done**: the acceptance, and the proposal service at submit and at every revision (`Invalid::KnowledgeRetiredUnexplained`, the API's `knowledge-retired-unexplained`), refuse a file that retires a claim, or rewords the retirement, with none; and **retiring is curation's, like a status**: `lifecycle: retired` joins what only a curation proposal sets (the refusal names the field `lifecycle`), so a page edit cannot retire a claim or take its retirement back. (The other three words of a claim's life stay anyone's, as before: only the retired state is curation's.) **The curation form** gains one choice (*Whether the claim is retired*: leave it, retire it, or take the retirement back) and a reason; the curation API one member, `"retired": {"reason": "…"}` to retire and `"retired": false` to take it back (one member, so no body asks both). **Taking a retirement back is allowed, since the machinery makes it free**: the claim comes back as *put forward* (the file does not remember what it was before, and nothing decides that it was taken up again). **What a retired claim is**: it leaves the paragraph's *Sources and views* link (`KnowledgeIndex::claims_on_page`, the one place that says who is offered a claim), keeps its page at its address with *retired* and the reason (or *no reason was recorded*), keeps its anchors, its sources and its history, and **stays in the export** (the export reads every claim file, which a retirement does not remove; G-T4b changes nothing of it). The merge overlaps two sides that retire for different reasons, and a side that takes the retirement back against one that rewords it; the proposal page says each change in a line (`ClaimChange::RetiredReason`, `know.change_retired_reason`). The derived knowledge index holds the retired flag and the reason (**V19 amended in place, no V20**: `knowledge_claims.retired_reason`, and for the sources below `knowledge_sources.lifecycle`, `retired_reason`; the index of every tip is dropped and rebuilt, as version 17 did). 23 new messages in both languages. Tests: format and acceptance (`knowledge/tests/retire.rs`), the form and the API, the claim page, and a real prikk (`tests/soft_deletion.rs`: retired by curation, refused without a reason and beside a page edit, taken back).
- **G-T6 part 3 (0.4.0; RFC 006 D-10, criterion 11): a source is retired the same way, and stays marked on every claim that cites it.** A source file gains one optional key, `lifecycle: active | retired` (`active` when the file does not say, so a version 1 file is valid without it; an active source writes no `lifecycle`), and `retired_reason`, **required where a source is newly retired, for the reason a claim's is** (a retirement says why; a reader of a claim that cites the source reads it). A retired source keeps its page, is **marked on every claim that cites it** (*This source is retired: …*, on the claim's page, beside the source's line), and **leaves *Sources to review*** (`freshness::sources_to_review`: nobody is asked to look again at what is no longer relied on). Retiring a source is curation's, **even for a source nobody checked** (the identity, reference and replacing source of an unchecked source stay a page edit's). The curation form's choice for each source, and the API's `"retired"` member of a source, do it. Tests: `knowledge_pages/retired.rs` (the claim page, the list), `soft_deletion.rs` (real prikk: retired, delisted, back).
- **G-T6 part 4 (0.4.0; RFC 006 D-10, criterion 11): a knowledge file the wiki cannot read is replaced, or retired, by the `moderate` rung.** The `knowledge_invalid` state of 0.3.0 was a dead end: no form could say again what nobody knows. Now **the list *Knowledge files that cannot be read* leads whoever may moderate to a form** (`/{slug}/-/knowledge/replace?file=…`, web only, guard `moderate`) that either **writes the file again** (the text is read by the wiki's own reader first, and what is wrong is said by the rule, never by the file's words) or **retires it**: it writes the smallest file that says so, under the identifier **the file's name gives** (an unreadable file still has its name, which every file that names it keeps naming). The proposal is a curation proposal made and sent in one step, judged by the same checks as any change to the knowledge files. **The rung is asked wherever such a proposal is made**: a proposal that writes over, or takes away, a file the base cannot read is refused at submit and at every revision unless its author holds the `moderate` rung (`authorize(moderate)`: a restricted account, capped below it, is refused and told why, and a wiki whose rules hold that rung at admin asks it of a maintainer too). **A protection of a title is a page's, so it does not apply to a knowledge file**; the rung that accepts is the rung that accepts any proposal of the wiki. 15 new messages and 2 changed ones in both languages (`health.knowledge_action` says who may do it). Tests: `tests/people/replace.rs` (the list's link, the form, retiring with the id its name gives, writing again, the refusals, a stricter policy, a restricted account) and, on a real prikk, `soft_deletion.rs`.
- **G-T6 part 5 (0.4.0; RFC 006 D-10): the sentences of 0.3.0 that said *not offered in this version* are replaced by the offer.** `know.not_by_form` (changed) says that removing a claim or a source file is not offered and that **retiring** is what to do, with a reason; `know.unreadable_by_moderate` (new) says who replaces a file that cannot be read; `health.knowledge_action` (changed) says who may do it, instead of *propose a corrected file, or propose to remove it*; and the core's own refusals (`check::NOT_OFFERED`, `check::UNREADABLE_BY_MODERATE`) say the same for the log. No sentence says *in this version* of these any more (a test holds it, in both languages); the 0.3.0 release notes keep their sentence, as history.
- **G-T4c (0.4.0; RFC 006 D-8 and D-10, INV-13; found by the gate over the routes on the merge of G-T4a and G-T6): the removed page and its restore offer meet the tombstones.** G-T6 added a `410` page for a removed page (the removing change's summary), the restore form and the form for an unreadable knowledge file beside G-T4a's tombstones, and the gate was right that the routes had no row. **The reason is a tombstone when it is hidden:** `RemovedPage::reason()` now answers `Reason::{Given, Hidden(mark), NotGiven}`; the `410` page shows the hiding's lines (what, why, role, date, never a name) in place of *Reason given*, the API's `page-gone` gives `"reason": null` with `hidden`, `tombstone` and `tombstones`, and the raw `410` of the content origin says one fixed sentence and reads nothing of the change. (The removing change is read through the masked history, so the words never reach the page; the page names no author.) **The restore offer never brings hidden text back:** the text a rollback or the last-text draft would write again was written by revisions that the page's own history names (the change before the removal that wrote the page, behind any that only moved it; for a rollback, every page it writes); if the content of any is hidden, `Restore::TextHidden { titles }` is the answer: the form offers neither way, says *The last text of {pages} was hidden by moderation, so this form cannot restore it* (titles only) and offers the empty new page; a POST of either mode, or of a mode never offered, is `409` and makes no draft; the page of the removal says the same and the API says `restore: none`. A hidden summary or author of that revision leaves the text free to come back (the draft's own summary is fixed, or the masked *Undo change N*). Un-hiding gives the offers back exactly. A revision that cannot be found within the history's bounds is not guessed at: no way back is offered (`NotOffered`). **The gate's tables:** the page route, the raw route and the API's page, raw and fragment members are the surface `removed-page` (summary); `/{slug}/-/restore/{*title}` is the surface `restore-offer` (text and summary); `/{slug}/-/knowledge/replace` shows none (the tip's file, the person's own text). 1 new message in both languages. Tests: both surfaces through the router (the three answers of a hidden summary, for every viewer, with the marker in no byte; the hidden author; the offers refused for a rollback, the last text, a page behind a move and a rollback of two pages; the draft's summary), the table's own test, and the real prikk in `soft_deletion.rs`. Mutated, they failed: the reason unwrapped (page and API), the raw answer carrying the words, the refusal removed for the rollback and, separately, for the last text, the walk past a move, the draft's summary unmasked.

- **G-T5 (0.4.0; RFC 006 D-9, acceptance criterion 9; threat model C-14f, C-14g): appeals.** **Who may appeal what.** Five kinds of action, each by the person it *affects* and by no one else, while it is in force: a **decline** (the proposal's author; the action is the decline's place in the proposal log), a **hiding** (the author of what was hidden), a **restriction** (the restricted account), a **temporary protection** (the author of an open proposal that touches a page it covers: a protection is appealed by someone it held back, never by a bystander; an acceptance it refused leaves no record naming who tried, so the rule does not pretend to know them) and a **grant decision that took a role away or lowered it** (the account it was about; a decision that raised a role is no one's grievance). *No such action* and *not about you* are one answer. **Filing** is its own act, authorized by reading the wiki and being the person affected, **never by `propose` or `comment` and never capped by a restriction** (a restricted account appeals its own restriction, and the path cannot comment, propose or review); it is one bounded text (a comment's limit, line breaks allowed, control and direction characters not), and one open appeal per action per person (a second names the first). **Limits** (RFC 004 D-11's quota refusal, by name): `appeals-per-day-per-principal` (`INKLKUNN_APPEAL_PER_PERSON_PER_DAY`, 1 – 100, default 3, with the time the next one fits) and `open-appeals-per-wiki` (`INKLKUNN_APPEAL_OPEN_PER_WIKI`, 1 – 200, default 50, which does not say how many there are). **Deciding** is the rung `rungs.decide_appeal` names (held after any restriction), once, *upheld* or *overturned*, with a required one-line reason, by someone who is neither the appellant nor the one who took the action: each is refused by name, and the database refuses it too. **An overturn is its own record, written with the decision**: a decline is **reopened** (the one new step of the proposal machine, `reopen`, declined to held for review, which only an overturn makes, and the appeal names the log step); a hiding is **unhidden**, with every hide the same act made, and a proposal that act declined is reopened if it is still as the hide left it; a restriction and a protection get a *reversed* event; a grant is **restored** only if the person still holds the role the decision gave them and the decider may grant it (a maintainer's reach is `grant_up_to`). What later changes made moot is refused by name, nothing is written, and the appeal can still be upheld. A decline's and a hiding's reversal are other stores' records, so those deciders go one at a time in the process. **Audit** before the record, with the rung and the policy block and never the words, and the `failed` follow-up (F-4): `file-appeal` and `decide-appeal` decisions, `appeal-filed` and `appeal-decided` acts. **Visibility.** An appeal's words are read by the appellant (*My appeals*) and by the rung that decides (the *Appeals* page) and by no one else; a wiki the person may not read answers as an absent wiki. **The moderation log** shows only that a hiding was appealed and how it ended, and that a restoring was made by a decision on an appeal. **Where *Contest this* is offered**: on a declined proposal's page and beside the tombstone of a comment, to the person it affects; on the refusal a restriction gives; on the people page and the account page; and listed on *My appeals* for all five kinds. Web only (RFC 006 D-12); the read API gets an appellant's own appeals in G-T7. **Store**: `ProposalOp::Reopen`, `ProposalStore::transition_at`, `GovernanceStore::recent_appeals`. 80 messages in both languages (the Japanese word for an appeal is 申し立て).
- **S-1 (0.4.0; G-T4 – G-T6's review, Medium): a visit to a removed page costs what a visit costs.** The page of a removed page, the raw `410` and the API's `page-gone` each ran the way back (`restore_of`: a rollback plan, the merge's reads and the history behind every page it would write): about four `cat`s for each page the removing change removed, for every visitor, uncached, so a change that removed 200 pages cost some 800 processes and repeating the request repeated them. `ReadService::removed_page` now reads **the removal and nothing else** (when, which proposal, the reason; the same bounded steps of the page's history as before), and `RemovedPage` no longer carries a way back. The way back is `ReadService::way_back`, asked by the form that restores (`/-/restore`, behind its `propose` guard) alone. The page of the removal offers *Propose restoring this page* as a link to whoever may propose, and says nothing of which way there is (`removed.restore_rollback` and `removed.restore_last_text` are gone: the form's own introductions say it); the form says why there is none (`removed.restore_not_text` for a last text that is not text, `removed.restore_beyond_history` for a text written beyond the history this wiki reads, `restore.text_hidden` for hidden text) where it used to send the person to the new page without a word. The API's `restore` member is `offered` or `none` **by the rung alone** (the caller may propose in this wiki, or may not), no longer `rollback`, `last-text` or `none`; `problem.page_gone.detail` and `.hint` say it. Unchanged: a stranger of a restricted wiki gets the absent wiki's answer byte for byte; a title that never was a page and a moved page stay `404`; the removal's reason is still the tombstone when it was hidden. **Tests:** the calls of a first visit to the page, the raw `410` and the API, anonymous and as a person who may propose, are the same for a change that removed 200 pages as for one that removed one, and are a constant (`inklkunn-web/tests/removed_pages`: 2 `show`s, 2 `log`s and no `cat`; `inklkunn-core` `read::tests::removed`, counting the storage: the view once, the index's one extract, the history twice, two `show`s, no `cat`); the API's `restore` by the rung (anonymous, a contributor, an observer); the way back's own cost still grows with the change (it is the form's); the tombstone tests' assertions of the 410 page and of the API moved to the form. **Mutation:** the removed page running `way_back` again fails both counting tests (1,400 `cat`s for the 200-page change on the web side) and the API `restore` fixed to `offered` fails the rung test. One catalog change in Japanese: `problem.page_gone.detail` and `problem.page_gone.hint` reworded, `removed.restore_rollback` and `removed.restore_last_text` removed, `removed.restore_not_offered` renamed `removed.restore_not_text` (the text unchanged), `removed.restore_beyond_history` new (S-3).
- **S-2 (0.4.0; G-T4 – G-T6's review, Medium): a knowledge file the wiki cannot read is judged from its bytes, and the `moderate` rung is asked again at acceptance.** `judge_knowledge` asked for `moderate` only when the old text *decoded as UTF-8 and did not parse*: a file that was **not UTF-8**, which the wiki lists as unreadable, could be replaced or removed by anyone who may propose, and a file over what a page read allows made the base's read an **error**, so not even a moderator could replace it. *Unreadable* is now one decision made from the size and the raw bytes, never from text that had to decode first: `knowledge::readability(path, size, head)` answers `Readable` or `Unreadable(NotText | TooLong | NotParsing)`: over `MAX_FILE_BYTES` is unreadable from `stat` alone (a large file is never read past that bound), under it the answer is `read_file`'s verdict on the bytes. `ReadService::knowledge_readability_at` reads the size and the first bytes of a file at a block; `BaseSource::knowledge_readability` carries it to the proposal service (its default derives it from `page_text`, for a double that answers with text); the proposal service asks it of each knowledge file a revision writes or removes and, for any that is unreadable, asks `moderate` (and that the proposal is a curation proposal, as a page proposal that writes over such a file was refused already). The derived index (the health list) and the form that replaces a file decide by the same `read_file` verdict on the same bytes. The form now says **why the wiki cannot read the file**, by the rule it breaks and never by anything it held (`replace.why`; for a file over the bound it says the bound, `replace.why_too_long`). **At acceptance** (decision 17): `check_change_report` says, beside the refusals, that the change replaces a file the tip has and cannot read (`Checked::replaces_unreadable`; `check_change` is as it was), and the acceptance asks `moderate` **of the proposal's author, under the lease**, by the rules of the state the change is signed on (`rules_now`): a restriction that is the cause, or a role taken away or lowered, or a rule that now asks more, refuses it, with nothing signed and the proposal unchanged. The refusal is `AcceptFailure::AuthorNotAllowed { restricted }` (a new variant; the page says *not allowed* with one of two sentences, the API is `403 forbidden` with `reason` `author-not-allowed` and `author_restricted`): **the restriction's reason and end are the restricted person's alone**, so when the acceptor is the author the refusal is their own (`Restricted(notice)`, or `NotAllowed`), and to anyone else it is the fact. **Tests:** each kind (not UTF-8, over the knowledge bound, over the page-read bound, not in the format) at submit (a contributor refused for a replacement and for a removal; a maintainer's replacement and retirement through the form; a page beside the file refused; a maintainer under `moderate: admin` refused and an admin allowed; the form names the file and why and holds none of the bytes), and at acceptance (an author demoted, restricted, restricted and demoted, a self-acceptance, and a rule that moved the rung to `admin` after the sending: each refused, nothing signed, the proposal held); on the real prikk, a file that is not UTF-8 comes back from `cat` whole and one over the bound is judged from `stat`. The in-memory repository now refuses a read over the bound it is given, as the real one does. **Mutation:** the decision reverted to the decoded text (a contributor then proposes over a file that is not UTF-8, and a moderator's replacement of an over-bound file errors), and the acceptance's check removed (every refusal test then signs). New Japanese messages: `replace.why`, `replace.why_too_long`, `outcome_note.author_restricted`, `outcome_note.author_not_allowed`.
- **S-3 (0.4.0; G-T4 – G-T6's review, Low): the restore draft's summary is the person's language and the person's to edit, and the two reasons a page cannot be restored have a sentence each.** The draft that writes a removed page again with its last text no longer carries the fixed English *Restore: {title}*: its default summary is the catalog message `restore.summary` (*Restore: {title}* / *復元: {title}*), shown in a **summary field of the restore form** that the person may change, and an empty field (or an older form that sends none) is the default in their language; `restore_edit` takes the summary it is given (cleaned of line breaks and control characters and cut to the bound, as before). A rollback's summary stays the plan's and its form has no such field. `Restore::NotOffered` is split (decision 19): **`Restore::NotText`** (the last text is not text, or is larger than a page may be: `removed.restore_not_text`, the old sentence) and **`Restore::BeyondHistory`** (the change that wrote the text is further back than the history this wiki reads, which is never guessed at: `removed.restore_beyond_history`), told on the form that restores. **Tests:** the summary in each language, as sent, edited, blank and absent, and none on the rollback's form; both sentences in both languages on the form and on a refused request (each in a world of its own, since a second request of the same wiki reads further back than the first, RFC 003 D-2), and neither on the page of the removal. **Mutation:** the beyond-history sentence replaced by the not-text one, and the summary made the fixed English one, each fail their test. New Japanese message: `restore.summary` (`removed.restore_beyond_history` came with S-1).
- **G-T7 part 1 (0.4.0; RFC 006 D-11, GV-3, WEB-12; acceptance criterion 15): the policy page.** `/{slug}/-/policy` (guard `read`, existence-neutral: a wiki the visitor may not read answers as one that is not there, byte for byte) says **the rules of this wiki** in sentences, never raw YAML and never the word *official*: for each key a label and a value in the glossary's words (*who may accept a proposal: maintainer or above*), in the order *who may do what*, *how a proposal is accepted*, *what this wiki looks for before granting a role* (the promotion texts, with the note that nothing promotes by them), *changing these rules* (who accepts a change, with the approvals the acceptance will ask: the greater of the constitution's and the policy's; the hatch's sentence; the approvals warning, the proposal page's own sentence), *protections in force* (the policy's and the moderators', in the one display, with the sentence *pages under `Help/` (not the page `Help`)* for a namespace, the role and the rules a temporary one was put in place under, and, where a protection asks a review while a maintainer may accept their own proposal, that a lone maintainer cannot both propose and accept a protected page), *limits of this server* with the note when a limit lowers a value the rules say (`Rules::lowered()` has its first consumer), and *why the rules are what they are*. Beside the role everyone holds it says that it has no effect in a wiki only the people granted a role can read. **While a file cannot be read** the page names the file and the line (and, for something that stands where the file belongs, what stands there and what the repair removes) and lists only the default rules. It links the people, the moderation log (which had no link anywhere), the person's own appeals, the appeals of those who decide them, and the form; the wiki's About page gains one line, the way to the page (declared exactly in the upgrade comparisons, as the people link is). `protection.on_namespace` now says *On the pages under {title}/ (not the page {title}).*
- **G-T7 part 2: why the rules are what they are.** `ReadService::rule_history` walks **the loader's own window** (the default view's newest 256 changes, the same question put to each block and remembered), keeps every change that changed a governance file or something at or below its place, newest first (at most 20 listed, the rest counted: *and N more*, and a sentence when the window ended before the history did), reads each file before and after with `ReadService::source_at` (the one reader of a file at a block: no storage read of its own), and takes the proposal from the change's message. The page says each change as the sentences of what it did (*who may accept a proposal: maintainer or above → reviewer or above*, *protection added: …*, *this removes a file of the rules: the default rules apply again*), linking the change and the proposal that made it by its summary (a hidden summary is the tombstone's words: the page is a surface of INV-13's table, `rules-history`, with its test).
- **G-T7 part 3 (0.4.0; RFC 006 D-4, acceptance criterion 2 through the form; INV-14): the policy form.** `/{slug}/-/policy/edit`: each key a sentence and a control (selects for the roles and the enumerations, numbers, a line for each promotion text, a list of protections with *Add a protection* and *Remove this protection*, and the constitution's three settings), filled from the rules in force. **It writes no YAML of its own:** what was typed is a `PolicyDraft` / `ConstitutionDraft` (core, `governance::draft`), written as the text of a file with every word and text double-quoted (so a typed value never becomes syntax), **read by the very validator acceptance uses** (`validate_policy` with the platform's limits), and the canonical text (`Policy::to_yaml()`) of what it accepts is sent as an ordinary proposal that touches the governance files **and nothing else**. Each refusal of the validator is said by its name as a sentence **beside the control it concerns** (`refusal_text` has one arm for each `Refusal`, so a refusal with no sentence does not compile; a test reads all 19 in both languages; a title not written as a page is named gets its own sentence). An unchanged form creates nothing and says so; *Propose going back to the default rules* proposes removing the files that are there. Anyone who may propose may open and send it (who may *accept* is the rules' own and is said on the page); someone who may not is told why as every refusal says it. **While the rules cannot be read** only an admin is offered the form, from the default rules and naming the fault, and what it sends is the repair (a draft and its submission, the way `submit` already allows; the file that cannot be read written in its canonical text and what was found at its place removed). Both languages: 132 new messages and one changed (`protection.on_namespace`), each with its glossary row.
- **G-T7 part 4 (0.4.0; RFC 006 D-4): a change to the rules on a proposal's page is said as before and after sentences, never as the file.** A governance file is no longer drawn as a page's text in *What it changes*: the proposal says *what this proposal changes in the rules* (*approvals needed before a proposal is accepted: none → 1 approval from someone other than the proposer*; *back to the default rules* for a removal), what accepting it takes (the role and the approvals the acceptance will ask), that a file that cannot be read as rules cannot be accepted (by its rule's sentence), and, to an admin, that the hatch is theirs. The approvals warning stays.
- **G-T7 part 5 (0.4.0; RFC 006 D-5, acceptance criterion 12): every decision page shows the rung and the policy block.** *Accepted by Mika Ito (maintainer), under the rules as of `<block>`* (with the change's own link; *under the default rules* for a wiki with none; the hatch says it was used) and, beside each reviewer's decision, *Decided as reviewer, under the rules as of `<block>`* (a decision made before 0.4.0 recorded it says that nothing was recorded: nothing is guessed). The pages that name a decision, and what each now shows: the proposal's page (the acceptance and each review); the moderation log (each row: the role in its facts, and the rules the act was done under: `LogRow::policy_block`); the people page (each restriction a moderator lists: the role of whoever set it and the rules), and the restricted person's own notice (`RestrictionNotice::by_rung`, `policy_block`); the protection display (a temporary protection: the role that put it in place and the rules, `Notice::set_by`). **Not shown, and why:** a page's history and a change's page say *accepted by* from the change's own message (the service's record, which carries no role), and an appeal's decision stores no role or block (a persistent format G-T5 did not give it; a decision request).
- **G-T7 part 6 (0.4.0; RFC 006 D-12): the read API of the rules, web-only for the acts.** `GET /{slug}/-/api/v1/policy` (the rules in force as data with `block`, `defaults`, the `fault`, `lowered`, `platform_limits` and `approvals_warning`; the files' own words), `…/protections` (standing, then temporary with `set_by`: a role and a block, never a name), `…/moderation-log` (a row: the item by kind and identifier, the parts, the category, the role, the block, the date, in force, declined, appealed and how it ended; **never content, a name or a note**; cursor = the id of the last row) and `…/appeals/mine` (the caller's own appeals with their decisions, nobody's else, nobody's decider named; `authentication-required` for no credential). Each guarded by `read`, existence-neutral, with an `ETag` and `304`, and no write route is added. **OpenAPI says plainly, in its introduction and on each new member, that moderation, restrictions, protections, grants and appeal decisions are web-only in 0.4.0.** The reasons-tie test of G-T1 C-7 is widened to every `Invalid` reason (`bad-path` among them): each operation that can answer an `unacceptable` names its reasons, and a new `Invalid` does not compile in the test until it is said where the API answers it. The proof of criterion 2 through the form on a real prikk is `serve::writes_on::tests::policy` (the form, the acceptance, the refusal for want of an approval, a second person's approval, the record naming the new block, the page and its history of two changes).
- **A-1 (0.4.0; G-T5's review, Medium): an overturn and its decision are one transaction.** The unhides of a hide's other pages and the reopening of the proposal it declined were written *before* the decision, and the unhide of the page the appeal names was written inside it: a moderator's unhide of that page (it takes no decider lock) made the decision fail while the other pages stayed unhidden and the proposal stayed reopened, under an appeal that was still open. Now `GovernanceStore::decide_appeal` takes **every record of the reversal** in the one `Reversal` it is given and writes them in the decision's own transaction, in both stores: `Reversal::Tombstone` carries a `TombstoneReversal` (the unhide the appeal names, the unhides of the rest of its act, and the proposal's reopening, when the act declined it), and `Reversal::Decline` carries the reopening itself (`reopen: Box<ProposalChange>`, in place of the position of a step the proposals store had written first), whose position in the proposal log the store learns by writing it and keeps as the appeal's record. The proposals' records are the same SQLite database, so the reopening is one with the rest (`apply_change` is `change_proposal`'s body, run in the caller's transaction; the memory store takes the proposals' lock after its own and writes the reopening last, when nothing else can refuse the decision). All or none: any record refused, and the decision is refused with nothing written (a hide unhid a moment ago is `Changed`, a proposal that moved on is *the proposal moved on*), and the trail's *failed* event says so. The store also refuses, by name, a companion unhide that names another appeal, another wiki or another decider, a reopening that is not the decider's `Reopen` out of *declined*, and a reopening of a proposal that is not the one whose decline is appealed. This closes decision 31's residual. `AppealService::perform` and the `Prepared` enum are gone: `prepare` returns the `Reversal`. **Public API:** `Reversal::Tombstone(TombstoneReversal)`, `Reversal::Decline { reopen }` (both changed), `TombstoneReversal` (new), `Reversal::reopening()` (new). Tests: the store's, on both stores (the whole overturn lands, a unhide beforehand refuses it whole, a reopening that is refused leaves the unhides unwritten, a decision refused after the reopening was applied leaves the proposal declined); the core's, on both stores, with a moderator's unhide landing between the checks and the records, a proposal that moves on, and 40 rounds of the unhide and the decision released by one barrier on SQLite: either the whole act is restored or nothing of the overturn is written.
- **A-2 (0.4.0; G-T5's review, decision request 27): an act id, not a heuristic.** What *the same act* was, for an overturned hiding, was a guess: the other hides in force on the change, by the same moderator, in the same category, within two seconds. Two hides by one moderator in one second were one act, and overturning one restored the other. Now every tombstone event carries the **act id** (`TombstoneActId`, a new id; `TombstoneEvent::act_id`) of the act it belongs to, and **one `at`** for all of them: one hide of a change is a record for each page it wrote and one for its summary and author, all of one act, written at one time; an unhide (a moderator's, or an overturn's) is an act of its own. The overturn reverses **exactly the events of the act** of the hide the appeal names (`SAME_ACT_SECS` is gone). The audit trail names the act: the resource of the hide, the unhide and the *show hidden content* events is `tombstone:<wiki>:<act id>` (it was the first record's id; decision 9). **Schema 19 (unreleased, amended in place; there is no version 20):** `tombstones.act_id` (`NOT NULL`, with a `CHECK` on its shape), an index on it, and a trigger that refuses an event of an act that differs from the act's others in wiki, time, person or kind (hide or unhide); the memory store keeps the same rule in the same words. **Public API:** `TombstoneEvent::act_id` (new field), `TombstoneActId` (new), `HideMade::act` and `UnhideMade::act` (new fields). The export reads the events by item and needs nothing of the act. Tests: on both stores, events of one act that differ in time, person or kind are refused and the act id is read back; in the database itself, the column and the trigger; two hides by one moderator in the same second are two acts and overturning one leaves the other; an act of seven pages is overturned whole, by the appeal of any of its pages, as one act of unhides at one time; the audit trail names the act of a hide, its showing and its unhide.
- **A-3 (0.4.0; G-T5's review): an overturn of a grant reverses only the person's latest decision.** A grant decision was *in force* while the person still held the rung it gave them. After D1 (admin to maintainer), D2 (to observer) and D3 (back to maintainer) the person holds what D1 gave them, so D1 could be appealed, and overturning it would have restored admin and undone D3, which nobody appealed. A decision is now in force, appealable and overturnable **only while it is the person's latest decision in that wiki** (`AppealService::is_latest_grant`, one read of the newest decision about them). The person is not offered *contest this* for an earlier decision and cannot file one; an appeal filed while it was the standing, and decided after a later decision, is refused to the decider by the sentence they already had for a role that has changed since (*restoring the earlier one would undo that*, nothing was decided), and can still be upheld. No store change, no new message. Tests, on both stores: the sequence D1, D2, D3 (offer, filing, the decision by name with the role untouched), D3 a raise and no grievance, and a later lowering D4 contested and overturned as before.
- **A-4 (0.4.0; G-T5's review): whoever decides appeals can do what an overturn does: `decide_appeal` ≥ `moderate` in the policy's ordering rule.** An overturn reverses what a moderator did (a hiding, a restriction, a protection), so a policy with `rungs.decide_appeal: maintainer` beside `rungs.moderate: admin` would have let a maintainer undo an admin's act. The ordering rule (RFC 006 D-2) gains its fourth pair, refused by name at acceptance and when a file is read, like the others: **`ordering-decide-appeal-below-moderate`** (`OrderingPair::DecideAppealBelowModerate`; the field is `rungs.decide_appeal`; it is judged after the three before it, and over the keys a file leaves out). The defaults satisfy it (admin ≥ maintainer), so no wiki without a policy file, and no 0.3.0 wiki, is affected; a hand-written file that breaks it is a read fault, as the others are. One new message in both languages (`governance.rule_ordering_decide_appeal_below_moderate`, with its glossary row), shown wherever the other three are. Tests: each broken pair and each edge (equal rungs, `moderate: admin` alone, a reviewer who moderates beside a maintainer who decides), the names and the list of refusals, the defaults, the refusal at acceptance (core, with a real prikk) and at a read, and the generated-policies test now keeps the pair.
- **A-5 (0.4.0; G-T5's review): every actor of the action is barred from deciding its appeal, not only the first.** An appeal recorded one actor, the person who took the action it was filed against, and the database refuses a decision by them. But a restriction or a temporary protection is a chain (set, then renewed any number of times), and a person who **renewed** it acted on it as much as the person who set it: appealed at its setting, it could be decided by whoever renewed it since; appealed at a renewal, by whoever set it. `AppealService::actors_of` reads the whole chain the appealed event is a link of (back to its first event and forward to its last) and gives everyone who set or renewed it; **the decision refuses any of them by name** (*you took this action*, the same refusal), and the appeals queue marks the appeal as one the person looking may not decide. The database's own rule for the first actor stays; the rest cannot be held by a trigger on one column, so it is the service's check, made at decision time against the records as they stand. Tests, on both stores: a restriction appealed at its renewal (the setter and the renewer refused, in the queue too, a third person decides and the restriction ends), a restriction appealed at its setting and renewed after (the renewer and the setter refused, nothing reversed), and the same for a temporary protection.
- **A-6 (0.4.0; G-T5's review): the queue of the people who decide is read whole, and one person's open appeals are bounded.** The *appeals* page read the newest 200 appeals of **every** state, so enough decided ones pushed an old open appeal off the list, where nobody would see it. The open appeals are now **their own read** (oldest first, `open_appeals`), the first `QUEUE_BOUND` (100) of them are listed, and when there are more the page says so: *and N more open. The ones that have waited longest are listed first; the rest are listed as these are decided.* (a wiki holds at most 200 open, so what is read is all of them; with the default bound of 50 the sentence is never needed). The decided ones are read from the newest, without the open. **A new limit, `INKLKUNN_APPEAL_OPEN_PER_PERSON` (default 5, 1 to 50)**, bounds how many appeals one person holds open in a wiki, so that a few accounts cannot fill the wiki's open appeals and shut the others out; it is set in `config.rs`'s table and `KNOWN`, validated at start-up (a value out of range names the variable), and refused by name in the one quota refusal, with its own limit name, **`open-appeals-per-person`** (`QuotaLimit::OpenAppealsPerPerson`; the API's `limit`), its sentence in both languages, and its own reset, `when-one-of-your-appeals-is-decided` (`Reset::WhenOneOfYoursIsDecided`; it clears when one of **theirs** is decided, not any of the wiki's). It is checked after the person's day and before the wiki's bound, under the same admission lock. **Public API:** `AppealLimits::open_per_person` (new field), `OPEN_PER_PERSON_DEFAULT` and `OPEN_PER_PERSON_MAX`, `AppealsView::more_open` and `QUEUE_BOUND`, `QuotaLimit::OpenAppealsPerPerson`, `Reset::WhenOneOfYoursIsDecided`. Three new messages in both languages (`quota.appeals_open_person`, `quota.reset_appeal_yours_decided`, `appeals.open_more`). Tests, on both stores: an old open appeal is listed behind 205 decided ones; a queue cut at its bound says how many more are open and lists the oldest first; the per-person bound refuses by name, spares another person and gives the room back when one of theirs is decided; the web refusal and the page's sentence, in both languages; the settings and their ranges.
- **H-6 (0.4.0; G-T4's review, Low): a hide that declines names no moderator.** A hide of an open proposal's latest text declines it in the same act, and the decline's actor was the moderator: the proposal page said *{moderator} declined this proposal. Reason: hidden by moderation: spam*, and the proposer's inbox named them, though D-8 says *never a name*. The decline by a hide is now drawn as ***Moderation declined this proposal ({category})*** with no name and none of the words the log holds, on the proposal page, and as ***Moderation declined your proposal {proposal} in {wiki} ({category})*** in the proposer's inbox. **How the decline is marked, and why not by its words:** the proposal log has no field for it, so the mark is the moderation record that names the decline (`declined_transition`, the step's position in the log): `ModerationService::declines_by_moderation` gives the steps (and the hide's category) and the page draws a step it finds there as moderation's, whoever it names, never matching on the reason's text. The inbox's mark is that the event of kind *declined* **names nobody** (`Notifier::declined_by_moderation`; every decline by a person names the person), and it reads the category of the text's hiding while that is in force (else the same sentence without it). The moderator stays in the audit trail and the moderation log's records. The API's proposal never carried who declined; a test now holds that it names neither the moderator nor their account. An appeal's overturn of such a hide reads the same `declined_transition` to reopen the proposal. **Public API:** `ModerationDecline` and `ModerationService::declines_by_moderation` (new), `Notifier::declined_by_moderation` (new), `About::Readable::by_moderation` and `ByModeration` (new). Three new messages in both languages (`proposal.reason_declined_by_moderation`, `inbox.event_declined_by_moderation` and `…_no_category`). Test: the proposal page (the proposer, another contributor, a maintainer and a visitor), the proposer's inbox and the API, in both languages, never name the moderator.
- **Glossary (0.4.0; G-T5's review, decision requests 29 and 33): the concepts *appeal* and *contest this*.** Section 1 of `docs/glossary.md` gains the two words appeals have used since G-T5, in the concept table where the tests tie them to the catalog in both languages: *appeal* (申し立て) and *contest this* (これに申し立てをする). No message changes.
- **G-T4 correction H-1 (0.4.0; RFC 006 D-8, INV-13; found by the review of G-T4): the text of a page at a block is read by one reader, and what a hidden change wrote is hidden wherever it is still the page.** Before, a surface checked the mark of the block it was asked for. B writes personal data to a page, C edits another page, D takes the data out and is the tip; hiding B is allowed, and then the permalink at C, the diff from C or to C, the API's `revisions/{C}?title=` and `diff`, a proposal written on C, the API's revise and a rollback of D still served B's text. **One reader** (`ReadService::text_at`, in `read/text.rs`) now says it: the text of a path at a block is hidden when it is **the bytes a change with its content hidden wrote**, at that path or, so that a page moved with its bytes is still the change's, at any file the change wrote, **unless a change after it and up to the block wrote the path again** (a change that wrote the same bytes again is its own writer, and its text is shown; a hide covers the change it was made on, not text a later change writes again). What cannot be settled within the bounds is hidden, not shown: a change too large to list, a file too large to compare, a block the view's log does not hold, a walk that would pass the per-request bounds. The check asks the store for the changes of the wiki whose content has ever been hidden (one new read of the governance store on both stores, `content_hidden_ids`, bounded; more than 1,000 is an error, never a list cut short) and then each one's hiding as of now, so an unhide is in force at once and a wiki in which nothing was hidden pays one query; the files it compares are held by digest (a block's file never changes) and are never served. **Every read of a page's or a knowledge file's text at a block goes through it:** `page_at` (before the held renders are asked) and both sides of `page_diff` (so the API's `revisions/{id}?title=`, `diff` and the permalink follow), `source_at` (every proposal's base: its page's old side, `touched`, the knowledge lines, the write API's open and revise, the restore draft) and the new `source_or_hidden` (which says that the text is hidden instead of failing: the proposal page shows *no difference is shown* with the tombstone and the change without the old text), `rollback_plan` (decision 21: this replaces the per-page check of G-T4c, with its behaviour: the way back of a removed page is refused whole, naming the pages by title, when the text it would write again is hidden; the text of the change being undone being hidden is no obstacle, since it is taken away and never written), *Why is this here?* (a page is not followed across a text that is hidden: the reading ends as *unfollowed*) and the sources a change attached (`Attached::hidden`; the sentence is H-4's). A page the hidden change did not write is not hidden at its block. **The bypass is closed by a gate:** the storage's `read` is called by no module but the reader (and the counting storage that hands it on, and the two reads that write: the acceptance's pages at the base and the tip, and a curation proposal's standing at the tip), a test over the crate sources of the workspace (comments, strings and character literals left out; a planted call in any other file fails it, tested), and the reads that do not check are named for what they read: `bytes_at_tip` (the content of a view's tip cannot be hidden), `rules_bytes_at` (a governance file is the rules, not a revision's text), `bytes_unchecked_at` (the tip check's comparison and the audited act that shows hidden content) and the verdict of whether a rollback would merge (a boolean, no text leaves it). **Public API:** `ReadService::text_at`, `ReadService::hidden_text`, `ReadService::source_or_hidden`, `BlockText`, `AtOutcome::Hidden::text` (the hiding of the text, which is not always the asked change's own), `NoRollback::TextHidden`, `PageProblem::Hidden` (what `source_at` fails with), `Attached::hidden`, `Tombstones::content_hidden_revisions` and `GovernanceStore::content_hidden_ids`. Tests: the story above on every surface for the signed-out visitor, a member and the moderator (the permalink at C, the diff from C and from B, the API's page and diff, a proposal written on C, the API's revise, a rollback, *Why*), an unhide that gives it all back, the same bytes written again, a page moved with its bytes, a page the hidden change did not write, and the gate with its planted calls.
- **G-T4 correction H-2 (0.4.0; RFC 006 D-8, INV-13; found by the review of G-T4): a hide on a proposal's revision reaches the page change it became, and hidden words are never newly signed.** (a) The tombstone reader read the hides of the page revision (the block) alone, and of the proposal's revision only when it was the one sealed. A hidden **author** on revision 1 of a proposal accepted at revision 2 was masked on the proposal page and shown by the history, `/changes` and the feed, the change page, *Why*, the API's history, changes, revisions and provenance, and the export. **The author of a proposal is one person's**: every surface of a page change now reads the hides of every revision of the proposal the change came from (`Tombstones::of_change_from`, given the proposal the change's message names; `ReadService::hidden_block` takes it), and an author hidden on *any* revision hides the name on the change. The **content and the summary** are those of the revision that was *sealed*: the content of an earlier revision is not what the change wrote, so a content hide there hides nothing of the change (the module text says so). The export reads them the same way: a hide of the author of any other revision of a proposal that was sealed marks the change's lines `author` (and keeps the person out of `users.yaml` for them), and nothing else of the revision reaches the bundle; 0.3.0's bundle with no tombstone is still byte for byte the same. (b) A hidden summary on an open proposal's **latest** revision did not decline it (decision 3), so on acceptance the commit message, built from the raw record, signed the hidden words into the history. **The acceptance now refuses while the latest revision's summary is hidden** (`AcceptFailure::SummaryHidden`, the word `summary-hidden`), before the lease and again under it (a hide made while the lease waited); nothing is signed or changed, and a revision whose summary is not hidden makes acceptance possible again. An author hide does **not** refuse: the message names the proposer for attribution (what prikk holds is RR-15's), and the name is masked wherever the change is shown. The web page says *Not signed: its summary is hidden* with *The summary of this proposal is hidden; the proposer revises it first.* (409, both languages: two messages, `outcome.summary_hidden` and `outcome_note.summary_hidden`, with their glossary rows), and the write API answers `forbidden` with `reason` `summary-hidden` (named in the OpenAPI description and the list of reasons). **Public API:** `AcceptFailure::SummaryHidden`, `acceptance::words::SUMMARY_HIDDEN`, `Tombstones::of_change_from`, and `ReadService::hidden_block`'s third argument. Tests: the acceptance's refusal before the lease (the lease is never taken), under it (the hide recorded by the observer the moment the lease is held), a revise that clears it, and an author hide that does not refuse (core, in memory, with the signer's stand-in); the author hidden on revision 1 of a proposal accepted at revision 2, on every surface of the change in HTML and the API for the signed-out visitor, a member, the proposer and the moderator, with an unhide that gives every surface back byte for byte, and the content hide of an unsealed revision that changes none; the export's lines and its unhide; the outcome page in both languages and the API's problem.
- **G-T4 correction H-3 (0.4.0; RFC 006 D-8, INV-13): a hidden proposer is named by no other sentence of the proposal page, nor by *Why is this here?*.** With the author of a proposal hidden, the proposal page already named nobody as the proposer, but *{person} withdrew this proposal* (only the author withdraws), the proposer's own comments, and a decision or a transition by the same account still printed the name, and so did the review that *Why is this here?* shows under the change. **An actor or a commenter who is the proposal's hidden author is now the tombstone's word, `(hidden)`**, as the inbox already did: the proposal page names every person through one function that knows the hidden proposer (comments, the withdrawal, a decline or a request for a revision, a decision), and *Why*'s review does the same for its decisions and comments. What was said is still said (the reason, the comment, the decision); an unhide gives the name back. Tests: the withdrawal's sentence and the proposer's own comment on the page of an open proposal, and the review in *Why* of an accepted one, for the signed-out visitor, a member, the proposer and the moderator, each with the name present before the hiding.
- **G-T4 correction H-4 (0.4.0; RFC 006 D-8, INV-13; found by the review of G-T4): *Why is this here?* does not quote what a hidden change created.** The sources a change attached (the files it created under `knowledge/sources/`, each as its `reference`) were read at that block and printed. They are now read through the one reader (H-1): **under a change whose text is hidden the line says that the sources it attached are hidden by moderation, with the tombstone, and none is read** (`Attached::hidden`; the page's new sentence *The sources this change attached are hidden by moderation.*, in both languages with its glossary row; the API's `attached_sources` gives an empty `sources` and the members `hidden`, `tombstone` and `tombstones` that every description of a hidden thing has). **A correction to H-1's account of *Why is this here?*:** the reading of a page's past, which compares one version with the next to say which change wrote a paragraph, is not a place the text is quoted (a paragraph is printed as the tip has it, a change as every surface masks it), and stopping it at a hidden text would end the reading of any page with a hidden change in its history. So it reads its versions through `ReadService::file_for_trace`, a named entry of the reader that checks nothing and says which change wrote a paragraph and never what it said, and a hidden change is followed across and shown with its tombstone. Tests: the scenario of the review (a change that wrote a page and a source file `knowledge/sources/…`, the reference carrying a marker word): the reference is on the page and in the API before the hiding, in no byte after it for the signed-out visitor and the moderator, the sentence and the tombstone are on the page, and the API's `attached_sources` of that change is empty and `hidden`; and the reading of a page across a hidden change is the same before and after it.
- **G-T4 correction H-5 (0.4.0; RFC 006 D-8, decision request 1; found by the review of G-T4): the tip rule says what it can promise.** The content of a view's tip cannot be hidden, and the rule is a comparison of bytes. **(i) Moves.** It compared a file the change wrote with the file at the *same path* of each open view's tip, so a page moved with its bytes was not the tip and its text could be hidden while the page still showed it. It now compares each file the change wrote with the file at its own path and then with **every file of the tip of the same size** (up to 8 other candidates per file; more are not compared and the hide is refused as *too large to compare*), in **every open view**. A page moved with its bytes is still the tip's text. **(ii) Lines that survive.** When a later change fixed a typo and nothing else, the tip no longer holds the change's file whole and the hide is allowed, but the form no longer gives a false assurance: `TipCheck::Survives` and the moderation form's sentence *The current page still contains N lines this change added. Hiding the change does not hide them; propose an edit that removes them.* The count is of the lines the change added (a non-empty line its file has and the file its parent had at the same path did not) that a tip's page at that path still has as a line (the view that holds most of each file); it looks at no more than 20,000 lines of a change, and a page long enough to reach that says *at least N* (`moderate.survives_at_least`). **(iii)** The form of a change also says that *a hiding covers this change; it does not cover text that a later change writes again* (`moderate.later_change`). Three messages in both languages with their glossary rows. **Public API:** `TipCheck::Survives`, `Preview::survives` and `tombstone::Survives`, `MAX_MOVE_CANDIDATES`, `MAX_SURVIVING_LINES`. Tests: a page moved with its bytes (in the default view and in another view whose tip is the move) is refused, the sentence and the count (2 of 3 lines; the singular; none says nothing; a page long enough for *at least*), the hide allowed with the sentence on its form, and the sentence on every form of a change.
- **G-T4 correction H-7 (0.4.0; RFC 006 D-8, RR-15; found by the review of G-T4): a rollback's summary does not quote a hidden summary.** A rollback's proposal had the summary *Undo: {the undone change's summary}*, and the summary is written into the rollback's own message, so a summary hidden later was still quoted in a block no moderation can change. **New rollbacks write *Undo: change {number}*** and quote nothing (the one place that built a summary from another's words; the restore draft's *Restore: {title}* quotes the page's title, which is not a summary, and its summary being a catalog message is S-3's). **Rollbacks already made keep their text** (what prikk holds is RR-15's), and **are masked where they quote a summary that is hidden now**: a change whose first line is exactly *Undo: * and the summary of a change of the wiki that is hidden now (cut to the line the message allows, as the rollback cut it) is given that change's hiding for its summary, so every surface (history, changes and the feed, the change page, *Why*, the API) shows the tombstone in its place as for any hidden summary, and an unhide gives the line back. A line that only begins as a rollback's does is untouched. One more read of the store (`GovernanceStore::hidden_ids`, now by part: the content, the summary or the author, which H-1's read of the content became), asked only for a summary that begins *Undo: *. Tests: a rollback made before, through every surface of a change in HTML and the API for the signed-out visitor and the moderator, a line that begins as a rollback's and is not one, an unhide; and the plan's summary for a short, a long and a rolled-back change; the store's list by part on both stores.
- **G-T4 correction N-1 (0.4.0; handoff G-T2, G-T3 corrections round): the renew and lift races say `state-changed` with its sentence.** Two moderators who renew, or who lift, the same restriction or the same temporary protection at once both read the record in force, and the one that records second finds it followed already. In the people service this was `state-changed` already in the trail and in the error (`PeopleError::Changed`), but the page said the sentence of a proposal (*The proposal changed while you were working on it…*); in the protection service it was the store's own refusal, `store-error` in the trail and an *unavailable* page. **A renewal or a lifting of a protection that lost is now `ProtectError::Changed`** (the trail's failed event says `state-changed`, as the people's does), **and both pages say *It changed while you acted. Look again.*** (409, in both languages: `people.changed` and `protect.problem_changed`, with their glossary rows); nothing is recorded by the act that lost. Tests: for each of the four acts (renew and lift, a restriction and a protection) on the SQLite store, two threads held at one barrier between the reading and the record (the trail's event of the act), 60 rounds, exactly one wins and the other is told by name; the earlier test of a protection that lost to another says `Changed` and `state-changed`; and the pages, in both languages, with the other moderator's lifting the only record made.
- **G-T4's small items (0.4.0; decision requests 13 and 33): the export without records is for tests alone, and the glossary names the appeal.** `export::export_bundle`, the export that is told neither the service's records nor what moderation hides, so that its history lines are written whole, was a public function that ignores moderation, which is a trap. It is now `pub(crate)` and exists in the crate's own unit tests alone (`#[cfg(test)]`); the integration tests of `inklkunn-core` and the signer's call `export_bundle_with` with no records, as the command line does with the records it reads. (The one test that held the manifest of an export without records to say so became a test of the manifest.) The concept table of the glossary (section 1) gains the two words of the appeals, *appeal* (申し立て) and *contest this* (これに申し立てをする), which the pages use and the table did not name.
- **G-T1 correction K-1 (0.4.0; RFC 006 D-8, RR-15; the review of H-7): the export masks an old *Undo: {hidden summary}* too.** A rollback made before H-7 quotes the summary of the change it undid in its own message for good, and the web surfaces mask such a line when that summary is hidden. The bundle's history lines did not: the old words were in `history/<page id>.jsonl`. The export now reads the changes oldest first, keeps the summaries of those whose summary is hidden (with the reason of that hide), and a line whose summary is *Undo: * and exactly those words (cut to the line the message allows, as the web's `quoted_summary` matches) loses its `summary` and is marked `suppressed: ["summary"]` with that reason, as any hidden summary is; an unhide gives the words back. A rollback made now quotes nothing and is untouched. **Tests:** a bundle with two old rollbacks, one of a change whose summary is hidden (masked, reason written, the words in no file of the bundle) and one of a change whose summary is not (untouched), before the hide and after an unhide. **Mutation:** the mask switched off fails the test. No catalog change.
- **G-T1 correction K-2 (0.4.0; the review of H-1, decision request 1): `Restore::BeyondHistory` is gone.** Since H-1 the text that comes back is read where the removal's parent holds it, so a page whose last text is far behind the history this wiki reads is restorable like any other, and the variant was reachable only by a removal with no parent block, which no history can show. The variant, its catalog message `removed.restore_beyond_history` (English and Japanese) and its glossary row are removed; a removal with no parent block is **a read that failed** (`ReadError::CouldNotBeReadNow`, the operator's log), never a sentence for a reader. **Tests:** `way_back` of a removal that is the first change of a history is that error (`read::tests::removed`); the web's restore-sentence test asserts the far-back page is offered the form and keeps the not-text sentence in both languages. **Mutation:** the missing parent read as an empty block fails the core test. **Japanese: one message removed** (`removed.restore_beyond_history`; none new).
- **G-T1 correction K-3 (a) (0.4.0; the review of H-1, decision request 4): the API refuses a hidden base as `base-hidden`.** The proposal API's base reads (`createProposal`, `saveDraft`, `submitDraft`, `reviseProposal`) answered a base whose text moderation hides as `unacceptable` with the reason `bad-base`, which means the base is not a base at all. A hidden base is now `unacceptable` with the reason `base-hidden` and its own sentence in the caller's language (*The text this proposal is based on is hidden by moderation, so nothing can be written against it. Base the proposal on the wiki's current version.*), and nothing of the text. The four operations' descriptions name the reason; the reasons-tie test holds `bad-base` and `base-hidden` on each. **Tests:** the API's revise on a hidden base is `422` with reason `base-hidden` and the sentence in English and in Japanese, no revision made, and succeeds once the text is unhidden. **Mutations:** the mapping removed (back to `bad-base`) fails the revise test; the reason dropped from the operations' description fails the reasons-tie test. New Japanese message: `api.base_hidden`.
- **G-T1 correction K-3 (b) (0.4.0; the review of H-1, decision request 8's known limit): the replacement of an unreadable knowledge file is applied when the tip has not changed the file.** A proposal that replaces a knowledge file the wiki cannot read (not text, not parsing, over 64 KiB) was answered `Unavailable` at acceptance whenever the tip had moved since it was sent (`prepare()` re-authors against the tip and could not read the file), so the replacement had to be re-sent. `prepare()` now compares the file's raw bytes at the base and at the tip when the revision writes a knowledge file whole that the wiki cannot read at the base: when they are the same, nobody has changed it, and the replacement is written as it is, beside whatever the merge makes of the revision's other files (a replacement that says what the tip already has is no change). When they differ, the answer is the one it was. A file over the merge's 1 MiB read bound cannot be compared here and is answered as before. A revision of pages, and of knowledge files the wiki reads, reads nothing more. **Tests:** bytes equal at base and tip (not text) is applied, alone and beside a merged page; bytes different at the tip is `Unreadable`; a text file that does not parse and is replaced by itself is nothing to change; a readable knowledge file still goes through the merge. **Mutations:** the byte comparison weakened to *the tip has the file*, the whole path switched off, and the *no change* filter removed each fail a test. No catalog change.
- **G-1 (0.4.0; G-T7's review; RFC 006 D-5, acceptance criterion 12, *every decision page*): an appeal's decision and the change page say the rung and the rules.** (a) **An appeal's decision** records **the rung the decider held and the block of the rules in force** with the decision itself: two columns of the `appeals` table in the unreleased version 19 (`decided_rung`, `decided_block`; the schema stays 19), written in the one transaction that decides (A-1) from the same two values the reversal records of its own (`Decided::rung`, `Decided::policy_block`; `AppealDecision` carries them). A `NULL` rung is *not recorded* and nothing is guessed; a `NULL` block beside a rung is the default rules; a block with no rung and a block that is not one are refused by both stores. The appeals page of the people who decide and *My appeals* say *Decided as admin, under the rules as of `<change>`* (or *under the default rules*, or *The role and the rules this was decided under were not recorded.*) beside the decision; the read API's `appeals/mine` decision, which already was a member, gains `rung` and `policy_block` (a role and a block, never a name; `null` `rung` is not recorded), and the OpenAPI text and the description say so. (b) **The change page's *accepted by* line** now reads the acceptance record that sealed the change (found through the proposal the message names and the record that says it was sealed as this block, never from the message alone): *Accepted by Mika Ito (maintainer), under the rules as of `<change>`* with the change's own link, *under the default rules*, *as an admin of the wiki, with no approvals asked* for the hatch; and *The role and the rules this was decided under were not recorded.* beside *Accepted by …* for a change that no record says was sealed so (made before 0.4.0, or its message names a proposal that was not sealed as it). When the records cannot be read now, the line says only *Accepted by …*. History rows stay as they are: a list, not a decision page. No new message: the sentences are those of the proposal page's decisions. Tests: the decision's rung and block stored by both stores and refused when malformed; the service records them upheld and overturned, under a block and under the default rules; both pages and the API show them in both languages; a decision written without them says it was not recorded; the change page with a record (a block, the defaults, the hatch) and without one.
- **G-2 (0.4.0; G-T7's review): the policy page fails closed.** (a) The history of the rules names each change by its proposal's summary, and printed that summary when the store that says what moderation hides **failed**: `hidden_of(…).is_ok_and(…)` took an error for *not hidden*. What is hidden is now asked first and on its own, and **an error shows the tombstone's place** (*(summary hidden)*), never the words; a proposal that is not there is still *another proposal*. (b) `ReadService::rule_history` read each file at a block with `source_at`, so **one** hidden governance change made the whole history *could not be read now* until it left the window of 256 changes. It now reads with `source_or_hidden` and **a change whose own text of a rules file is hidden** is listed with `RuleChange::hidden` (`ThisChange`) and none of its sentences (*The text of the rules in this change is hidden, so what it did is not shown.*), **and the change after it**, whose *before* is that text, says *The text of the earlier change is hidden, so no difference is shown.*; the others are listed whole. A store that cannot say what is hidden is still an error of the whole history. One new message, in both languages (`policy.history_hidden`; the second sentence is `tombstone.diff_from`). Tests: a store that fails at each read of the page (the place, and no summary text anywhere), and one hidden change among three (the others listed, the hidden one and the next say so, nothing of the hidden text, in both languages, and a restoring gives the sentences back).
- **G-T4 correction J-1 (0.4.0; RFC 006 D-8, INV-13; the review of H-1's corrections): the text of a path at a block is hidden when the change that last wrote the path has its content hidden, and by nothing else.** H-1 decided *hidden* by comparing bytes: a file at the block with the digest of a file a hidden change wrote, across up to 20 files of each, with the digests held in a 2,048-entry cache and the hidden changes read as a list cut at 1,000. A change that wrote 25 pages served the 25th, a page that included another page read it unchecked, bytes another change wrote independently were hidden with the first one's, and the cost grew with the hidden changes. **The rule is now the one that was meant, exactly:** the text of the path P at the block X is hidden **if and only if the change that last wrote P at or before X has its content hidden**; a *pure rename* of P (a move of the file with none of its bytes touched) wrote nothing and carries the writer of the path it came from, which is followed back (at most `MAX_RENAME_HOPS` = 32 renames; a longer chain cannot be attributed and is hidden); nothing else hides text, so **bytes another change wrote independently, equal or not, are not hidden**, and a hide covers the change it was made on, not the text a later change writes again. **What *wrote* means in prikk's block model** is in the rustdoc of `read/writes.rs` (a block is one or more patches, each an ordered list of operations on files, applied to the block's one parent; *create-file*, *create-symlink*, *edit-text* and *replace-binary* write a path, *delete-node* removes it, *rename-path* moves a file and keeps what it is, *change-perm* touches no bytes; an edit names the path its node has when its patch is done; a rename with edits is the mover's; **a path that was removed and written again is the later writer's, whatever the bytes**). **Any case the reader cannot settle hides, and no bound or failure answers *not hidden*:** a change that *may have* written a path (an operation whose path prikk could not resolve, an operation of a kind this reading does not know, a block too large to list: `TouchKind::Unreadable`, `WriteKind::Maybe`) is counted among the writers of every path after it, so the text is hidden when it **or** the change before it that certainly wrote the path is (exact: if neither is hidden, whichever wrote it is not); a block whose effect on the files its operations do not list (a merge, a repair, an import, prikk's own rollback; `WriteKind::Opaque`) cannot be passed by a text, which is then hidden while any change of the wiki is; a text that is there while nobody is recorded as having written it, a block that is in no view, an index not built that far yet and a log longer than the 10,000 blocks that are read are *unattributed* and hidden in the same way. A text that cannot be attributed is hidden with the mark of the newest hiding of a content in force in the wiki (a tombstone must say something; nothing of the text is given). **Gone:** the digest comparison (`MAX_COMPARED_FILES`, `MAX_DIGESTS`, the digest cache and `ReadService::texts`), `is_not_the_writer`, the move branch that hid text by equality at every path, and `hidden_ids`' 1,000-id cap on this path (`Tombstones::content_hidden_revisions`, which was an error past the cap). The tests of the hash rule were rewritten to the rule (the page a change left as it was, the same bytes again, a page moved) and none was weakened.
- **G-T4 correction J-2 (0.4.0; RFC 006 D-8; the review of H-1's corrections): a check is a lookup, whatever the history and the number of changes hidden.** The reader asks a derived **index of who wrote each path**, kept per view in the derived store (memory and SQLite, **version 19 amended in place**: `write_state`, `write_blocks`, `path_writes`; `DerivedStore::{writes_state, append_writes, reset_writes, indexed_block, indexed_block_at, last_writes, later_writes}`), one row for each path a block wrote, carried or removed, and one for the path `""` when the block may have written any path or cannot be attributed. A read is: *does any change of the wiki have its content hidden?* (**one** query, `GovernanceStore::content_hide_in_force`, over a partial index of the hides that cover a content; none: nothing more is asked), the block's place in the view's index (by id), the newest certain row of the path at or before it (and the rows after it that may have written it), and, for each change that decides it (one, normally), whether its content is hidden (`Tombstones::content_hidden`, that change's own records). **No call to prikk, and a cost that is the same with 0, 10 and 1,000 hidden changes and on a page of 3 revisions and one of 3,000** (counting-storage tests: one `cat` for the file, no `show`, no `log`, no `extract`). A hide or an unhide changes nothing of the index: it is a change more or less in the set the answer is read against, and that set is never listed. **How it is built:** from the repository's own record of each block (`show`, once, held), oldest block first, **by the first reader that needs it and by no one else** (a wiki in which nothing has its content hidden builds nothing and pays one query for a read), kept as the log grows (a new block costs one `show`), dropped by `clear_derived` and built again, and **bounded per call**: at most `MAX_INDEXED_SHOWS` (64) blocks that cost a process, so a first request on a long history, **at the first hide**, indexes what it may and answers *hidden* for the text it could not reach yet (never an error, never the text), and the next requests go on from where it stopped; a moderator's hide builds the default view's index toward the tip at once, in at most `MAX_WARM_ROUNDS` (4) calls (`ReadService::warm_writes`). **Every view is read under the same rule:** the index is per view (a view's log orders its blocks), built when a read names the view; a block that is not in the default view's log (a proposal's base in another view) is looked for in the wiki's other views, since the changes before a block are the block's own whichever view's log it is read in, and a block that no view has is unattributed. The index holds paths, block ids and numbers and **no text**. `ReadService::later_writers` answers *the changes after the block X that wrote the path P* with one indexed query (what J-4's form will list). The core test double's derived `show` now says what prikk's does (`create-file`, `delete-node`; it said `add-file` and `remove`), and `Operation::kind`'s rustdoc names prikk's kinds.
- **G-T4 correction J-3 (0.4.0; RFC 006 D-8, INV-13; the review of H-1's corrections): no way around the reader.** **`Tip` can be made only by `ReadService::tip`** (the fields are private, behind `view()`, `state_id()` and `block_id()`, and the one constructor is private to `read/tip.rs`), so no module can call a block a tip; a tip is read unchecked because the content of a view's tip cannot be hidden (the tip check keeps it so). Every other block is a **`BlockPoint`**, anyone can name one, and **every read through it passes the reader under J-1**: the text (`text_at`); **the pages a page includes** (a permalink reads each included page at the same block through the reader; one whose text is hidden makes the permalink *hidden* with that tombstone, and a held render is asked again of each page it included, so a hide and an unhide are in force at once; a page that did not exist at the block is not an error: the embed stays a link); **the knowledge and title indexes at a base** (`knowledge_index_at_base`, `title_index_at_base`: a claim or a source whose file a hidden change last wrote is not in the index and `KnowledgeIndex::hidden_files` names it with the mark, a title-index entry of a page so written keeps its path and has nothing read from the text, problem `hidden`; the proposal page names such a source *(hidden)* with the tombstone's facts instead of what it called itself); and the hunks of a diff (both sides asked of the reader, so a difference between two later blocks that both keep a hidden text is hidden on both sides and no `diff` is asked). A page's `PageView::tip` became **`PageView::at`** (`ReadAt::Tip` or `ReadAt::Block`); `rules_at` and `with_block_tree` take a `BlockPoint` (the acceptance's just-read block is not a tip). **The scan of the sources** that held *no module but the reader calls the storage's `read`* now covers six ways to reach a block's content, each with its list of the places that may and the reason for each, and a planted violation of its own: `read(`, `materialize`, `with_tree`, `with_block_tree`, `diff(` and a `Tip {` literal outside `read/tip.rs`; the allow-listed write-path reads stay listed (`acceptance/prepare.rs`, `knowledge/curation.rs`) and are joined by the archive of a tip (`export.rs`), the tip of an import (`import.rs`), the link graph of a tip (`read/graph.rs`), *Compare views* (two tips) and the judgement of an acceptance (`knowledge/check.rs`).
- **G-T4 correction J-5 (0.4.0; RFC 006 D-8; the review of H-1's corrections): one source of truth for *this change has its content hidden*.** `content_hidden_revisions` read the hides of the page revision alone while `of_change_from` also counts a hide of the content of the proposal revision that was sealed, so a hide made on the proposal's revision before its acceptance hid the change on the history and not the text at a block. The reader now asks **`Tombstones::content_hidden`**, which is `of_change_from`'s answer for the change (with the proposal its message names, which the index holds), and **`Tombstones::content_hide_in_force`** for the first question; there is no other reading of it.
- **G-T4 correction J-4 (0.4.0; RFC 006 D-8, RR-15; the review of H-1's corrections): the moderation form names the later changes that still hold the text.** Under J-1 a hide covers the change it was made on and not what a later change writes again, so the form of a change whose text may be hidden now lists, beside the sentence about the tip, **the later changes of each page the change wrote that still hold most of its lines**, and says in plain words that hiding this change does not hide them and that whether to hide them too is for the people who moderate to decide. **What *holds* means, exactly** (`read/holders.rs`): the lines the change *added* to a path are the distinct non-blank lines of its text there, trimmed, that its parent's text did not have (the parent's text read at the path the file was moved *from* when the change moved it, so a page that was only moved added nothing); a later change *holds* the text when **strictly more than half** of those lines are present in its text at the path as whole (trimmed) lines (`2 * present > added`); a change that added no non-blank line to a path names nothing for it. The candidates are the later writers of the path (`ReadService::later_writers`, one indexed query) and every text is read through the one reader (`text_at`): **a later change whose own text is hidden is skipped, not read, not listed and not counted as holding, and the form says how many were skipped.** The list is bounded and every case the bound leaves unchecked is said, never silently absent: at most 20 paths of a change are looked at (`MAX_HOLDER_PATHS`) and at most 50 later changes of a path are read (`MAX_HOLDER_CHECKS`), up to 10 holders are listed and the rest are counted (*and N more*), a later change too large to compare and those past the bound are counted (*N more later changes could not be checked*, *at least* when the list of later writers itself stopped at its bound), and an index that does not reach the change yet says *could not be listed now* instead of a list. Each listed change names its path, **the moment this server first saw it** (the history carries no time; the form says *first seen*), and links to the page as that change left it (the permalink form): **never the text and never a name**. The cost is the change's `show`, its own text and its parent's, one indexed query per path and at most 50 reads per path (20 paths), **the same for a page with 60 and with 1,000 later changes** (counting-storage test). **`later_writers` is now an answer only when the index goes on to the view's tip** (it was built until the block asked about and knew nothing of the blocks after it, so a list could be silently short; `settled` is false until `warm_writes` has reached the tip, within its bound), through `warm_writes_of(view)`. `Preview::later` carries it (`None` for an item that is not a change and for one whose text may not be hidden); a list that cannot be made at all is the *could not be listed now* sentence and does not stop the form. 8 new messages in both languages (`moderate.later_*`), with glossary rows. No new test that needs prikk.
- **The Japanese words after the owner's review (R-5 item 10).** *Wiki* is written `Wiki` in Latin letters in Japanese, not ウィキ: in every catalog message (the 0.3.0 messages included), the glossary and its Japanese examples. It is spaced as `Cookie` is, a half-width space on each side beside Japanese text (この Wiki のページ) and none beside Japanese punctuation or brackets (「Wiki」, Wiki、); ウィキ joins the retired renderings of the glossary's section 3.2, and a check fails a message where `Wiki` touches Japanese text (shown able to fail). English stays *wiki*. モデレーション and モデレーター stay, and say what they cover where a reader first meets them: the policy page's label (*Who may moderate (hide content, restrict an account for a time, protect a page)*) and the introductions of the moderation form and of the moderation log carry the clause, and the glossary's row says so.
- **The L round, part L2 (0.4.0; RFC 006 D-8, INV-13; the review of the J round: L-2, L-4, L-6, L-7, L-10 (the hide's tip check) and L-12).**
  - **L-2 — a change with an operation on no resolved path cannot be hidden.** `written_paths` dropped the operations whose path prikk could not resolve, so the tip check never compared the file such an operation may have written, and a hide could be allowed while a tip still showed the text. The paths of a change now say so (`TouchesOf::Unresolved`), `TipCheck::Unresolved` refuses the hide of its text by name (`ModerationError::TipUnresolved`, the form's disabled box and a new sentence, `moderate.tip_unresolved`, in both languages: its summary and its author can be hidden now), and the list of later holders answers *unsettled* for such a change.
  - **L-4 — the gate covers every content API, per call site.** (i) `Operation.content` (what prikk's `show` prints of the text an operation wrote) is **no longer a field of the driver's `Operation`**; nothing read it, and a type that held it would put text past the one reader. (ii) The gate's lists are of **call sites**: one function of one file and the number of its calls, each with a reason (`read/text/tests.rs`), for `read`, `materialize`, `with_tree`, `with_block_tree`, `diff` and `Tip {`, and **for the callers of the helpers that read past the check** (`bytes_unchecked_at`, `file_for_trace`, `rules_bytes_at`, `bytes_for_readability`, `bytes_at_tip`), each listed one by one (`holders.rs`'s two calls included); a second call in a listed function, or a call in another function of a listed file, fails the gate, as does a stale entry. (iii) `rules_at` is `pub(crate)` and takes a `GovernancePoint`, a type that says what it is (no revision's text; governance files are never hidden) and that only a tip or the write path that has just read the repository can make.
  - **L-6 — the list of later holders is never silently short.** The later changes that **may have written the page and cannot be told to have** (a `maybe` or `opaque` row of the writes index) are counted and said (`moderate.later_untraced`, `…_at_least`); a page **moved away with its bytes** is followed to where it went (a `carried` row found by the path it came from, `DerivedStore::later_moves`, an index on `path_writes(from_path)` added to **version 19, amended in place**), the later changes of the new path are candidates and so is the move, up to `MAX_FOLLOWED_MOVES` (8), and past it the form says so (`moderate.later_moves_unfollowed`). A rename that also edits the file in the same block is not followed (nothing in the index links the two paths). `DerivedStore::later_maybes` and `later_moves` are new, in both stores, with the invariant tests.
  - **L-7 — the moderation preview asks `moderate` in the core.** `ModerationService::preview` runs the tip check and the list of later holders (up to a thousand reads) and asked only `Read`; it answers `NotAllowed` to anyone who may not moderate, before it reads anything. The form's answer to such a person is the page it gave.
  - **L-10 — the tip check reads the tips as the repository has them now** (pinned by a test with a held tip an hour old: a change another process has just sealed as the tip is refused).
  - **L-12 — the appeal pages link the rules' change.** *Decided as admin, under the rules as of `abc123def456`* on the appeals page and on *My appeals* names the change with its own link, as the proposal page and the change view do (D-5).
- **R-5 items 1 and 2 (0.4.0 readiness; exit criteria 4 and 6): the end-to-end proof of governance and moderation on a real prikk, and a change of the rules after the upgrade from 0.3.0.** Tests only; no behaviour changed. (1) `governance_and_moderation_work_end_to_end_on_a_real_prikk` (`serve/writes_on/tests/readiness.rs`) is one scripted run of the real server over a real prikk, a real key store and a real SQLite store, in the shape of 0.3.0's R-2, and it **prints its transcript** (step-numbered, `-- --nocapture`): a change of the rules through the policy form, accepted under the old rules, makes a page proposal need two approvals from people other than the proposer (refused through the page and through the API as `approvals-missing`, still refused with one, accepted with two), the record names the block of the new rules, and the policy page says the rule and lists the change with its proposal; a temporary protection put in place through the moderation form is shown on the page and the policy page, refuses the acceptance it asks an admin for, and ends (the clock of the server is the system's, so the protection's two times are moved back two days in the store file, the way `World::new` ages the verification record); a hidden revision, a hidden comment on a proposal, a hidden comment in a claim's thread, a hidden summary of a change of the rules, a hidden removal summary and the hidden last text of a removed page are **served on no surface of `inklkunn_core::tombstone::surfaces::SURFACES`**, which the test iterates (every row, every address of it, as a reader with no account and as the moderator, in the HTML, the API, the Atom feed and the raw source, `15` rows), with the tombstone in their place, and the unhide brings each back where it is shown; an appeal against the hiding is filed by its author, decided by an admin who did not hide it, and the appeal pages say the rung and the block of the rules, the content is back and six pages of the revision are as they were, byte for byte; a page is removed (`410` with the removal's words), the offer to restore it copies nothing hidden (a form opened before the hiding is refused `409` after it), and the restore, accepted, brings back the last text; a claim is retired through the curation proposal, shown retired with its reason to a reader, and keeps its source and its thread. One prikk-dependent test. (2) The upgrade test of the 0.3.0 directory (`a_directory_made_by_the_0_3_0_binary_is_migrated_to_schema_19_and_its_wikis_behave_as_before`) now goes on after the upgrade with a **change of the rules through the policy form** (the maintainer 0.3.0 made asks one approval, accepts it under the old rules; the next page proposal is refused until the reviewer 0.3.0 made approves; the record names the block of the new rules; the policy page lists the change; the five governance tables stay empty) and prints each of its stages.
- **G-T4 corrections L-1, L-3, L-5, L-8, L-9, L-10 (the first bullet) and L-11 (0.4.0; RFC 006 D-8, INV-13; the review of the J round, part L1): a text that cannot be attributed is not hidden and is not served; looking for a block in other views costs once; a dropped index is no answer.** **L-11, the new outcome:** a text the index of who wrote each path cannot attribute (no one recorded as having written it, an index not built that far, a block that only a view the request did not ask holds, a block no view holds, a text under an opaque block) used to be answered with *the mark of the newest hide in force*, which named a hide that was not about it. It is now `ReadError::NotCheckedYet` (a new variant): **no text and no tombstone**, because a tombstone says that a moderator hid something and this is not that. The page answers *This text cannot be checked yet. Try again in a little while.* (`503` and `Retry-After`; two new catalog messages, `unchecked.heading` and `unchecked.body`, in both languages), the API `unavailable` with the `reason` `not-checked-yet` and its own sentence (`problem.unavailable.unchecked_detail`), described by `getRevision`, `getDiff` and the four operations that read a proposal's base, with the reasons-tie test. The permalink, both sides of a diff, the proposal page (and its base's indexes), the restore offer and the API's page as of a revision answer it; the sources a change attached count a file that cannot be checked among those that could not be listed (*N source files added in this change cannot be read*), the page of the rules is served without its list of changes, and the moderation form counts it among the later changes it did not look at. **The gate's table says it for every surface:** each row of `tombstone::surfaces::SURFACES` has an `Unchecked` (`TryAgain`, `LeavesOut`, or `NoBlockText` with its reason), and each of the first two has its test by name in `tests/tombstones/unchecked.rs`, which a gate test holds. `Authorship::Unattributed`, `Reading::Unattributed`, `Authorship::Shown::unattributed` and the lookup of the newest hide's mark for it are gone. **L-1, the fallback across views:** a block is looked for in the wiki's other views **only when the default view's log does not hold it** (`Located::NotInLog`), never because the index has not reached it yet (that is *not checked yet*, and the next request builds on). *This view does not hold this block* is **kept** in the derived store with the view's tip (`DerivedStore::{block_absent, note_block_absent}`, **version 19 amended in place** a fourth time: the table `write_absent`, at most 1,000 a view, dropped with the view's index), the list of open views is the one the tip holds (`ReadService::open_views_held`: no `branch list` of its own), and **at most `MAX_VIEWS_ASKED` (16) views not known not to hold the block are asked in one request**, the rest answered *not checked yet* and asked by the next. A second request for a block in a wiki of twenty views costs no `show`, no `branch list` and no `log`. **L-9:** the writes index has a generation (`DerivedStore::writes_generation`; V19: the table `write_generation`) that `reset_writes` and `clear` move forward, read before the index's state and again after the rows (`authorship_in`): a reader whose two numbers differ gives no answer, so a `clear_derived` or a reset between a read of a `Ready` index and its use is safe by construction. **L-3:** `hidden_text` and the read of a file take only the refusal that says *not found* for *no file* where nobody is recorded as having written the path (`path P does not exist at REF` of prikk 0.54.0 to 0.58.0, the `path-not-found` refusal of 0.57.0 and later, and the double's); any other refusal is *not checked yet*. **L-5:** the knowledge index at a base drops the places (anchors) of a claim on a page whose text is hidden there, by the page's frontmatter `id` (`KnowledgeIndex::without` takes the ids of the hidden pages), so no digest, state or path read from a hidden page's text survives; a claim's own file is judged as before. **L-8:** a hide that records no category is a hide (`Mark::of` gives it the category `other`; it answered *nothing hidden*), and a read service built without `with_tombstones` does not serve the text of a block (`Cause::ModerationNotConfigured`; it answered *nothing hidden*). **L-10:** the title index at a base with what a hidden change wrote taken out is held per `(view, base)` and **keyed by the newest event of the moderation log** (`Tombstones::newest_event`), so that a hide, an unhide, or an unhide while another hide is in force, is never answered from what was held before it. Tests, each mutation-checked: the counting storage with twenty views (found once, none the second time; asked of the views a request may ask and never again; a block the default log holds is not looked for elsewhere), a reading and a drop between it and the answer (`clear_derived` and a reset), a service without moderation, a refusal that is not *not found*, the anchors of a hidden page, the held title index across a hide, an unhide and an unhide beside another hide, the category-less hide, the two stores' generation and absence invariants, and, through the real router, the surfaces of the table.
- **R-5 defect D-1 (0.4.0; RFC 006 D-12; threat model C-14f): a bearer token reaches none of the web-only acts.** Found by the readiness gap tests: the forms of hiding, restoring and showing content, of granting a role, restricting, renewing and lifting, of a protection and of the decision of an appeal take their principal from the CSRF layer, and a token is judged there by the token alone and carries no CSRF token, so an admin's token of scope `accept` or `admin` could do each by posting the form (the grant form with scope `admin`), though the API document says these acts are web-only. **The route table now marks them** (`RouteEntry::web_only`, set with `RouteTable::register_web_only`; nine entries), and the router puts one layer (`web_only::refuse_a_token`) in front of each marked entry's handler: **a request that presents a bearer token is refused with `403` and its own page** (*This is done at the site, not with a token*; English and Japanese; three new messages), whatever the token's scope, the method (the form's page too) and the wiki the address names, and without asking whether the token is good, so the refusal is the same for a valid token, an invalid one and a wiki that is not there. A request with a token and a session cookie is a token request (as the identity layer already judged it). A session with its CSRF token does what it did. The tests walk the table: the marks and the list of web-only acts must be the same set, each act is sent as every scope's token, as a token beside the admin's session, and as a malformed credential, and nothing in the records changes; the previously ignored test of the strongest scope is a test again. One sentence in the API's introduction says a token is refused on the site's forms for these acts. The policy form is left as it was (it only makes a proposal, which the propose API makes as well).
- **R-5 defect D-2 (0.4.0; RFC 006 D-4; threat model C-3g): the detail of `governance-invalid` says the refusal.** The `detail` of the `unacceptable` problem for an acceptance refused for a governance file was the template `{explanation}` in both languages, because the problem never set the member the template names. `Request::refused_acceptance` now gives it the sentence the page of the same refusal shows (`proposals::governance::invalid_paragraphs`: each fault once, as the file, the line and the rule's own sentence, never what the file said, then that nothing was changed), in the caller's language. The test that no problem's detail is an unfilled template is a test again, and a second names the file and the closing sentence in both languages.
- **R-5 defect D-3 (0.4.0; RFC 006 D-4; threat model C-3g): the `word` of an `acceptance-failed` problem is written in the description of the API.** The words that say why a change was not made (`knowledge-invalid`, `refused`, `unavailable`, `memory-limit`, `wiki-busy`) were members of the problem and in no description. The `Problem` schema now has the member `word` with those words as its `enum` and in its description, **generated from the core's one list** (`acceptance::words::FAILED`, which also holds `retirement-unfinished`, left out of the API's list because that failure is a problem of its own); a core test ties the list to the words the signer's answers settle to (and the one for a knowledge file refused before the signer), so a word added to the acceptance's failures cannot be left out of the description. The test that the word is written in the description is a test again, and a second ties the schema's list to the core's.
- **R-5 item 6 (0.4.0 readiness): the writes index measured on a long history.** Tests only; no behaviour changed. `the_writes_index_on_a_long_history` (`serve/writes_on/tests/measure.rs`, `#[ignore]`d: no `skipping:` line, `EXPECTED_SKIPS` unchanged; run it with `-- --ignored --nocapture`, the file's head says how) builds a wiki of K sealed blocks through the real server, signer and prikk (every block an accepted proposal; half the edits to one page), keeps the history, and on copies of it measures, through a counting prikk wrapper, the first anonymous permalink request after a content hide near the middle, the requests until it settles, a warmed request, the hide's own cost, and the L-1 fallback across twenty views. Measured on prikk 0.58.0 (0.55.0 once, at 500 blocks, within noise) at 500 and 2,000 blocks; 5,000 was not run (building the history through the signer takes about 0.3 s a block at 500 and grows with the log, 24 min for 2,000). **What it found:** a first request is cheap at every size (about 0.3 to 0.7 s, one `show` per block it indexes, at most 64); requests to settle are K/64 for the newest block and about K/128 for the middle one, as designed; but **prikk's `show <block>` costs time proportional to the block's depth** (2 ms at block 11, 12 ms at 501, 21 ms at 1,001, 39 ms at 2,000, measured directly), so the 64 `show`s of one request cost 0.35 s early in a history and 1.5 s at 1,000 to 2,000 blocks, and the whole build is quadratic: 45 s of requests at 2,000 blocks, 4 s at 500. A moderator's hide costs the same at every size (the form page 0.3 to 0.7 s, the post about 1.7 to 2 s for its 256 `show`s); with the index warm at the tip, a hide and the first request cost no `show`.
- **The P round, part PA, P-1 (0.4.0; RFC 006 D-8, INV-13; the independent review of the L round): the tip check never takes a refusal for a file's absence, and what a claim was judged on is not said for a hidden page.** (a) `bytes_unchecked_at` (the tip check, the count of lines that survive, the list of later holders, the merge's verdict) read *the file is not there* from **any** refusal of `stat`; it now does so only from the refusal that says *not found* (`is_no_such_path`, as the rest of the reader), and any other refusal is a new outcome, `Unchecked::CannotTell`, which leaves the tip check **unchecked** (`TipCheck::Unchecked`: the hide of the change's text is refused with the refusal for a change that cannot be compared) and the merge not mergeable. (b) A link's `judgement` and a claim's `standing_judgement` (*current* or *earlier*) are the digest of the paragraph the claim names against the digest it was judged on, so for a claim said on a page whose text is hidden they told any reader of a proposal based there which paragraph the hidden change edited. For such a claim the knowledge index at a base now gives `none` (the word the types already have for nothing judged, which the pages and the API read as no note and `judged_on: none`); a claim on a page that is not hidden is as it was. No schema change.
- **The P round, part PA, P-2 (0.4.0; RFC 006 D-8; the independent review of the L round): looking for a block in the other views does not put out the server's own logs.** The fallback of L-1 reads the log of each view it asks (at most 16 per request, `MAX_VIEWS_ASKED`), and each was held among the sixteen log windows the server serves from, so one request that looked for a block no view holds put out the default view's window and the next request read it again. The logs of the views asked in turn are now read once and **not held** (`Hold::Once`); the view a request names, the default view's own and every other read keep theirs. A window that is held already still answers. The block found, or found not to be in a view, is kept by the derived store as before, so a view is not asked twice.
- **The P round, part PA, P-3 (scan half) (0.4.0; RFC 006 D-8, INV-13; the gate of the one reader): the scan finds a call written as a path, and skips a test file by its `#[cfg(test)]`, not by its name.** (a) The per-call-site gate matched `x.read(…)` and `Storage::read(…)` only; it now also matches the trait's call written with any type (`<dyn Storage>::read(…)`, `<S as Storage>::read(…)`, `S::read(…)`, which takes the receiver as one more argument) for `read` and `diff`, and as a call of any arguments for `materialize`, `with_tree`, `with_block_tree` and the helpers (`Self::…`, `ReadService::…` as before); a *module's* function (`cleanup::read(…)`) and a type's own (`Rules::read(…)`, four arguments) are not the storage's call. (b) A file was skipped when it was *named* `tests.rs`, `testing.rs`, `support.rs` or inside a directory `tests`, so a production file with such a name was never scanned. A file is now test code when a file that declares it does so under `#[cfg(test)]` (whatever it is called), when it lies under such a module's directory, or when it says `#![cfg(test)]` at its head; a `#[cfg(test)] mod name { … }` body is blanked where it stands, and `#[cfg(any(test, feature = "…"))]` is not test code. Each has a planted case, including a production file named `tests.rs`, `testing.rs`, `support.rs` and `page_tests.rs`. Tests only; nothing in the product changed.
- **The P round, part PA, P-4 (0.4.0; RFC 006 D-12; threat model C-14f): the web-only walk covers a write form outside a wiki too.** The check that every write form is web-only or ordinary, with its reason, looked at the `POST` addresses under `/{slug}/` only, so a form on the site itself (sign-in, joining, an account's own forms, the inbox, the language) was never asked which list it belongs to. It now takes every `POST` of the application origin that is not the API's (`/{slug}/-/api/v1/…`, `/-/api/v1/…`), and the eleven forms of the site are listed as ordinary, each with its reason. A planted unclassified `POST` outside the wiki prefix, in a table of the test's own, fails the check. Tests only.
- **P-8 (0.4.0 readiness; CI run 45512105485): the tests that start a server take their two ports together.** `a_started_server_answers_over_a_socket_with_its_headers_and_stops_when_told` failed once in CI: its two `free_port()` calls each bound a port and let it go, so the second could return the first, and the server rightly refused a content origin equal to the app origin. A test race, not a product defect. One helper, `two_free_ports()` (`serve/test_ports.rs`), binds both listeners before it drops either, and the four places that took two ports (the socket test, the acceptor's tests, the writes-on world's server and the old server of the upgrade tests) use it; the four copies of `free_port()` are gone. Tests only; no behaviour changed.
- **P-6 (a) (0.4.0 readiness; RFC 006 D-1; threat model C-3e): a governance file in another view is refused when a proposal is saved, sent and revised, not only when it is accepted.** The readiness review (decision request 3) asked that `governance-path` and `governance-mixed` be joined by the third refusal a proposal for another view would meet at acceptance. `ProposalService` now asks **the rule acceptance uses**, `refuse_outside_default_view`, when a draft is made or saved, when it is sent (`create_and_submit`, `submit`, the reconfirm step) and at each revision, with the view the proposal is for (`judge_files` takes it), after the syntax refusals; a proposal in the default view, and a page in another view, are as they were. The refusal is the acceptance's own: `ProposalError::GovernanceInvalid(Vec<Fault>)` (new), told as `governance-invalid` with `refusals` (`file`, `rule` `outside-default-view`, `field`, `line`) in the API, with the sentence `governance.rule_outside_default_view` in the `detail` in the caller's language, and as the `422` refusal page with the same sentence on the web (no new message; the acceptance's note about a proposal held for review is not said to someone whose proposal was never made). The OpenAPI descriptions of `createProposal`, `saveDraft`, `submitDraft` and `reviseProposal` name `governance-invalid`, and the reasons-tie test requires it. Tests: the service on both stores (create, send, save, send of a stored draft, revise, the default view as control, a page in another view, the syntax refusals first), the API through the real router, the page in both languages, the OpenAPI tie. The two acceptance tests that made such a proposal through the service (`a_governance_file_in_a_view_that_is_not_the_default_one_is_refused_by_name`, criterion 3 of `governance_accept`) now assert that the service refuses it and plant the record as one made before the rule (`Rig::propose_unjudged_in`; a revision written to the store), so the acceptance's own refusal is still tested on its own.
- **P-6 (b) (0.4.0 readiness; exit criteria 6 and 8, the readiness map's gaps 3, 2 and 5): three steps added to the end-to-end proof on a real prikk.** Tests only; no behaviour changed, and no prikk-dependent test is added (`EXPECTED_SKIPS` does not move). Part (c) of `governance_and_moderation_work_end_to_end_on_a_real_prikk` (the steps are in `readiness/hides.rs`) now also: (1) **exports the wiki** (`wiki export --bundle`, run in the test's process against the running server's data) with the hides in place, and holds that no file of the bundle carries any of the words the test hid, that the history line of the hidden revision says `suppressed` (content, summary, author) with a `reasons` category for each and no `summary` or `authors`, that the claim's thread has one tombstone with no body and no author, and that the manifest's `inklkunn.tombstones` says how entries are marked and that the hidden content is omitted; after the unhide a second export carries the words again and no tombstone, so the absence is the hide's; (2) **shows the hidden content** as the moderator (the web act `moderate/show`, for a hidden page revision): the answer is `Cache-Control: no-store` and holds the text, the summary and the author, each act is one allowed line of the audit trail naming the rung and the item and none of the words, a contributor who sends the same act is refused (403) and shown nothing and leaves no line, and the pages a reader is served are the same bytes before and after; (3) **a hide that declines**: hiding the text of the latest revision of an open proposal declines it in the same act (the form says so before and after), its author reads the neutral sentence on the proposal and in the inbox with a category and no name, the moderation log says *the proposal was declined in the same act*, and the proposal whose comment alone was hidden stays open. The transcript is 56 steps (it was 51). Mutations, each killed at the step named: the hide not declining (step 33), the export not suppressing (step 30), the show act not audited (step 31), the show act open to a contributor (step 31), the show answer without `no-store` (step 31).
- **P-5 (0.4.0 readiness; RFC 006 D-8): the writes index settles in the background after a hide, and a request's own part is bounded by time.** The index of who wrote each path (J-2) was built only by the readers that needed it, 64 `show`s a request, so after the first hide in a long wiki an old version of a page answered *cannot be checked yet* for as long as it took requests to walk the history (K = 2,000: 31 s of continuous requests; the whole build is quadratic in K because prikk's `show` costs time that grows with the block's depth, ledger PK-50). **Now the server builds it itself.** A hide of a content (`ReadService::warm_writes_after_hide`) asks a **background build** (`WritesBackground`, `AskedFor`) and does not wait for it (the post of a hide at K = 2,000 costs 0.15 s, not 1.9 s); the server's start asks it again for each wiki in which a content hide is in force (`ReadService::resume_writes_background`; one line at start says so), so a restart goes on where the last run stopped (the index is derived and kept); and a reader that meets *not checked yet* while a hide is in force asks it too, so a build that failed is tried again. The how is the binary's (`serve/index_warm.rs`; `inklkunn-core` starts no thread it cannot stop, as for the follow-ups of an acceptance): **one worker thread** takes the wikis **in turn, one step each** (`ReadService::background_step`: the default view first, then the other open views, at most `MAX_BACKGROUND_VIEWS` (16); a step indexes at most `BACKGROUND_STEP_SHOWS` (16) blocks that cost a `show`, or for `BACKGROUND_STEP_TIME` (1 s), and never fewer than one, and holds the view's lock for itself only), so there is **one prikk process of this kind at a time whatever the number of wikis** and a reader waits for a step at most; **a wiki asked for while it is queued or being built is the same task** (one builder per wiki; a task that finds nothing left leaves the set and is looked at once more, so an ask that came in between is not lost); **niced**: the worker pauses between steps for the time the step took (at least 200 ms: at most about half of one core) and yields to a request that is building the index (up to three waits of a second in a row, so it is never starved); **bounded**: a step by blocks and time, a task by 4,096 steps (the next ask goes on), the worker by the service (it holds it weakly and ends when the last handle to it is dropped); **resumable and never poisoning**: a step that fails (prikk, the store) or panics builds nothing wrong, ends the wiki's task, is said **once** to the operator until a step of that wiki succeeds again, and is retried by the next hide or start at once and by a reader's ask after 30 s (a task that found nothing left is not asked for by a reader for 5 s). It stops when the index reaches the tip of every view and when no change of the wiki has its content hidden any more. **A request's own part is time, not a count:** a request that has to build the index does so for about a second (`DEFAULT_REQUEST_BUDGET`, shared by every view the request asks, read from a clock the service is given: `ReadService::with_writes_budget`), and never fewer than one block, with `MAX_INDEXED_SHOWS` (now 512 blocks that cost a process) as a backstop for a clock that does not move; a request out of budget answers *cannot be checked yet* as before, never the text. `MAX_WARM_ROUNDS` is gone (`warm_writes` is one request's budget). A build that finds its index dropped under it (another process's refresh) appends nothing. Unit tests with a fake storage and a clock that ticks by itself: the background builds to the tip with no reader in bounded steps, stops at the tip and when the hide is lifted, resumes after a restart without asking for a block again, fails without building anything wrong and retries, a request stops at its deadline and at the backstop and builds at least one block, reads are never wrong while it builds (a concurrent test); the worker's tests (a script for the step): one task per wiki, wikis in turn, a failure said once, a reader's ask heard after a pause, a bound, a panic, yielding, ending with the service. **1 new test that needs prikk** (a server started with a content hide in force builds its index by itself with no request, and an old version then answers with its tombstone and its text with no `show`). No schema change, no new message.
- **P-3, the second half (0.4.0 readiness; RFC 006 D-8, L-9): a reader reads the writes index's generation before it places its block.** The reader read the generation after the block was placed in the view's index (and, for a block the index had not reached, after the index was built toward it), so an index dropped and built again in between was read under the new generation and answered. The generation is now read before anything of the view's index is read or built, and again after the rows, as before. A test drops the index and builds it again from another service while a reader builds toward its block, and the reader gives no answer (*cannot be checked yet*), then answers on the next request.
- **P-5 measured (0.4.0 readiness): the background build at K = 2,000, three runs, prikk 0.58.0.** The measurement test has a fourth scenario, `background`: the same hide, then **no reader at all**. It measures the time from the return of the hide's POST until the writes index reaches the default view's tip, polled once a second **in the derived store's file** (no request, no prikk process: a poll is no work of the server's), and then one request each for the old version of *Help* at the hidden block and for the newest block. Rerun: `INKLKUNN_MEASURE_SCENARIOS=natural,cold,warm,background` with the instructions in the file's head. **Result (K = 2,000 blocks, load average 5 to 13 on a shared machine, a debug build): the index reached the tip 99, 98 and 99 s after the hide, with 1,835 `show`s and 1,853 prikk calls in all (the 18 others are `branch list`s), by the background build alone; the CPU of the prikk children it waited for was 45.4 to 45.8 s (about half of one core over the 99 s; the build is paused as long as it works) and the CPU of the whole server process 2.2 to 2.7 s; the two requests after it cost no `show` (an old version answered with its tombstone in 53 to 64 ms and the newest block with its text in 37 to 38 ms).** For comparison, readers alone needed (the earlier measurement) 11 requests (11 s) for the middle block and 16 more (31 s) for the newest block, after a hide whose post took 1.9 s and 256 `show`s; the same scenario now (`natural`, readers asking continuously, which the background yields to): first request 1.06 s (112 `show`s, was 0.8 s and 64), the middle block settled in 14 requests (13.4 to 13.7 s), the newest in 33 to 36 (33.8 to 34.4 s), the hide's post 0.15 s with no `show` (was 1.9 s with 256), the form page 1.4 s with 187 `show`s (was 0.7 s with 65: it builds for its second); `cold`: 15 requests (14.2 to 14.6 s) and 33 to 35 (33.9 to 35.2 s); `warm`: 1 request, 65 to 69 ms and 35 to 37 ms, as before. The time to the tip is prikk's: a `show` costs 25 ms on average over this build (39 ms at the end of the log, PK-50), so the total is quadratic in K and, at half a core, the wall time is about twice the `show`s'. At K = 5,000 (not run: an extrapolation, not a measurement) the same arithmetic gives some 280 s of `show`s, about ten minutes at this pacing.
- **R-6 Q-5 — `moderate.tip_unchecked` says what is true for both causes.** The moderation form said *This change is too large to compare with the current text of the pages* also when the change could be compared in size but a file of it, or of the tip, could not be read (P-1). It now says *This change cannot be compared with the current pages, so its text cannot be hidden. Its summary and author can.* (Japanese: この変更は現在のページと照らし合わせられないため、本文は非表示にできません。要約と作成者は非表示にできます。), and the test asserts both languages and that *too large* is gone from the Japanese. Listed for the owner (a changed message).
- **The Q round, Q-1 and Q-4 (0.4.0 readiness; RFC 006 D-8; the independent review of the P round): the builder's pause is a whole pause, and the builder says what fails.** **Q-1:** the worker's pause between two steps (the time the step took, at least 200 ms) and its yield to readers (a second) ended at the first wiki asked for during it (`recv_timeout` returned at the first job), so under traffic in many wikis the busy wiki was stepped again at once and the worker ran at about one core, not half. The pause now waits **until its deadline**, queuing what arrives (a wiki asked for during it is queued once, by the set of wikis in flight, and taken up after the pause, never instead of it). **Q-4 (a):** the look at a task's end (`finish`) that fails is a failed step like another: it is said **once** to the operator (until a step of that wiki succeeds, and a task that ends with nothing left and a look that fails keeps the wiki marked as failing, so the line is not repeated at every task) and takes the 30 s retry pause for readers' asks; it was dropped without a word and with the 5 s pause. **(b)** the start-up's resume (`serve::index_warm::resume_notes`) says a store error in one line among the start-up notes, instead of skipping it: the wiki list failing (*the wikis could not be listed to resume the background build of the writes index*), or one wiki's check of a content hide in force failing (a line that names the wiki); the server starts as before, and a wiki not looked at is built when a hide or a reader asks. **(c)** the module's doc says the worker is **not joined at exit** and why that is safe: the append to the index is one transaction and a `show` only reads. Tests (`serve/index_warm/tests.rs`), each mutation-checked: a new wiki asked for every 10 ms does not cut the pause short (every two steps are at least the floor apart, and a handful of steps in 700 ms, not one for each ask), nor the yield pause (the first step is at least the yield pause after the ask), a look at a task's end that fails is said once and holds a reader's ask for the retry pause, and the resume says each of its two errors in one line. No schema change, no new message (the start-up lines are plain text, as the server's others), no new test that needs prikk.
- **The Q round, part QB, Q-2 (0.4.0 readiness; RFC 006 D-8, L-9): an append to the writes index is to the index the builder began with, and the store checks it.** The builder read the generation of a view's index just before it appended, and `append_writes` ran in a transaction of its own: a drop between the two would have left the new blocks under the old floor and `genesis`. It failed closed and no production drop runs at the same time, but the comment said more than the code did. `DerivedStore::append_writes` takes the **expected generation** (the one the builder read before it read the log) and compares it inside the one step that appends (the `IMMEDIATE` transaction of the SQLite store, the one lock of the memory store); when it differs **nothing is appended, state included**, and the answer is the new `Appended::Dropped` (`Appended::Done` otherwise; the type is `#[must_use]`). The look at the generation before the append is gone: it spared nothing but a refused call and could not be the guard. Test on both stores (`both_stores_refuse_an_append_to_an_index_that_was_dropped_since_the_builder_began`: a reset and a `clear` between the read and the append, other views and wikis unaffected, a generation that is not the view's refused); the tests of a drop during a build (`writes/tests/background.rs`) now pass through the store's check. No schema change (V19), no prikk-dependent test added.
- **The Q round, part QB, Q-3 (0.4.0 readiness; RFC 006 D-8): a request has one budget for its part in building the writes index.** Each lookup made a budget of its own (`request_budget()`, about a second), so a diff page spent up to two, a rollback or a list of later holders up to one for each page and each later change. The budget is now made **once where the request enters the read service** (`RequestBudget`, internal) and every lookup of the request draws from it: **`page_diff`** (both sides), **`page_at`** (the page and every page it includes), **`rollback_plan`** and **`way_back`**, **`later_holders`** (the block's place, the later writers of each path, their texts), **`attached_sources`** (the files of the change asked about), **`rule_history`**, and **`title_index_at_base`** / **`knowledge_index_at_base`**. A lookup that comes after the budget is spent builds nothing and is answered *not checked yet* with **no `show`** (never the text). The public entries that are one lookup (`text_at`, `hidden_text`, `source_at`, `source_or_hidden`, `later_writers`, `warm_writes`) keep their signatures and have a budget of their own *per call*, said in their doc and in the module's account (a proposal's page reads each file at the base through its own call; the base is one block, which the first call's build already reached or the next continues from). Public API: none changed besides `append_writes`. Tests: a request's second lookup is *not checked yet* with no `show`; a diff of two sides spends one budget (64 shows in all); a list of later holders is one request (150, not 152). One existing test changed (`a_list_of_later_writers_is_no_answer_while_the_index_stops_short_of_the_tip`): `later_writers` used to make two budgets, so the second request reached the tip of 300 later changes; with one budget the third does.

## [0.3.0] — 2026-11-19

**M3 — claims and views.** A page can now say where its statements come from. A *claim* is one statement on a page, kept
as a small file beside the page, with the *sources* it rests on; claims and sources are made and changed only by
proposals, through a form, and a reviewer accepts them like any other change. A reader sees, on the page, a quiet *Sources
and views* link at a claim's paragraph and *Why is this here?* among the page's tools. A claim's page names its sources
and how directly each speaks to it, what its status is (accepted, contested, unresolved, not decided) and the proposal
that decided it, and its own thread of discussion. *Why is this here?* shows, for each paragraph, the change that last
changed it and the one that first wrote it (*earliest wording found*, when it had to trace the paragraph by matching its
text), with the proposals and reviews behind them. A *view* is a named line of the
wiki (an experiment or an interpretation) that a reviewer creates and that changes can land in; the claim page states in
sentences how a view differs (wording, status, sources) and links to *Compare views*. *Sources to review* lists the
sources whose review date has passed, those nobody has recorded looking at, and those marked unavailable. Nothing
is scored, ranked or called true or false. The wiki's export carries the claims, sources, views and threads under a
declared extension. The API (OpenAPI 3.1) reads claims, sources, provenance and the comparison of views, and writes
curation proposals; **a claim's thread and the list of views are not in the API yet**.

**Not offered yet.** You cannot remove or retire a claim or a source, or replace a file that cannot be read (planned with
governance, the next cycle); there is no way to attach an existing source to another claim, so you add it again as a new
source (a duplicate file, never a wrong one); importing a bundle does not read threads and views back, though export
writes them (a later release); a restricted wiki's raw source is "not found" if the content origin has a host of its own
(governance, the next cycle); paths with non-ASCII letters stay percent-encoded until prikk ships them natively. Japanese
is a labelled preview; no person who uses assistive technology has tested the site yet (the about page says so; it is
planned before 1.0 or the first public deployment).

**Before you upgrade or deploy.**
- **The data migrates itself at the first start, and only forward.** The store's schema goes from 15 to 18 in one
  transaction (a failure rolls it back), and the knowledge index is built again when it is next asked for. There is
  nothing to run. **Back up the data directory first**: 0.2.0 refuses a store that 0.3.0 has opened, so going back means
  restoring.
- **If you ran 0.1.0 or 0.2.0 on Debian or Ubuntu, or in the project's image, they could not confine prikk there**
  (bubblewrap failed with `execvp /usr/bin/true: No such file or directory`), so you started them with `--dev-unconfined`.
  0.3.0 takes the host's own file layout, and **you should drop `--dev-unconfined`**: the server then starts confined. The
  release now runs the built image confined before it publishes it.
- **In a container**, bubblewrap needs `--security-opt seccomp=unconfined`, `apparmor=unconfined` and
  `systempaths=unconfined` (podman: `seccomp=unconfined` and `unmask=ALL`, measured on a host without AppArmor; on Debian or Ubuntu it may also
  need `apparmor=unconfined`). They lift the runtime's own layers, so bubblewrap's sandbox is then the confinement inside the container; add back `--cap-drop ALL`, `--security-opt
  no-new-privileges`, `--read-only` with `--tmpfs /tmp`. What each setting gives up and what each addition takes back is
  in SECURITY.md, *What a host needs for confinement*. Where that cost is not acceptable, run the server on the host: it
  needs only user namespaces (on Ubuntu 24.04 and later, `kernel.apparmor_restrict_unprivileged_userns=0`).
- Everything that held for 0.2.0 holds: behind TLS, `INKLKUNN_TRUSTED_PROXIES` declared, the secret file readable by the
  service's user only (SECURITY.md). Runtime: prikk 0.54.0 or later, bubblewrap and prlimit on the host (curl for OpenID
  Connect), or the container image.

The entries below are in the order the work landed.

- **R-4 (0.3.0 readiness): the lead above, the release body's limit, and `seal_pause`'s sentence.** The lead is what the
  GitHub release shows (with a link to this whole section), as at 0.2.0, whose section alone was longer than a release body
  may be. `.github/release-notes.sh` now **refuses a body over 100,000 bytes itself** (GitHub's limit is 125,000 characters;
  `release.yml`'s gates job keeps its own check), so a section that lacks the line *The entries below are in the order the
  work landed* fails with the reason where it is run, not only at the cut. A new test in `tools/floor-check`
  (`release_notes.rs`) runs the script on the newest section of this file, whatever its heading (*Unreleased* today, the
  release's own after the cut): it needs that line, fits the limit, holds none of the entries and ends with the link; a
  second test plants a 120,000-byte section and shows the refusal, the cut at the line, and the error for a missing tag.
  **`Signer::seal_pause`'s sentence** (the review of Z7 – Z9, ruling 2) named only `finish-retirement`, so an operator who
  had decided to give the retirement up was not told that `abandon-retirement` is a way out too; it now says the person
  who runs the wiki *finishes it with* the one command *or gives it up with* the other, like the sentence the editors see.
  The lifecycle test of the pause sentence holds both commands. Mutation-checked: the sentence returned to naming one
  command fails it; the script's limit raised, and the lead's closing line removed from this file, each fail the new tests.
  No prikk-dependent test is added or removed (the existing signer test already skips as before).

- **K-T6 (handoff 005; RFC 005 part 2 D-7): what a reader sees of the knowledge layer.** A paragraph that holds a claim
  carries one quiet link, *Sources and views*, at its end (named by the paragraph it is on, so every link's name is
  distinct; a paragraph with several claims has one link for each); the sanitized body is only cut at the paragraph's
  closing tag and printed in order, so **a page with no claims is the page it was, byte for byte** (its HTML, held against the
  pages as 0.2.0 drew them; the style sheet every page shares is 0.2.0's with the new rules added and `code` now wrapping long words, K32), plus one *Why is this here?* link among the page's tools (not on a permalink). The claim's
  page (`/{slug}/-/claim/{id}`, `?view=` for a view) says in words what kind of statement it is, where it is said, each
  source with its relation and how directly it speaks to it (*supports, directly*; *challenges, in part*), *judged on an
  earlier wording* where the paragraph's words are no longer those it was judged on, and its status in this view
  (accepted, contested, unresolved, not decided) with the proposal that decided it; it is read from the derived knowledge
  index (`claims_on_page`), authorized as pages are, and an address that names no claim is one plain page. *Other views*
  is filled in by K-T8 (below): it says that no view differs only for views it has checked.
  The *Why is this here?* link leads to `/{slug}/-/why/{title}` (K-T7, below). The retired-words test gains *true*, *false*, *verified* (only the
  verification badge's label, held to one message and one place), *proven*, *canonical*, *adopted*, *official* and their
  Japanese terms; a stylesheet test holds that nothing drawn for a claim is coloured apart, pictured or counted and that no
  rule is named for a verdict, a relation, a bearing or a status. Every message is in both languages with its glossary
  row; every state is in the structural tests.
- **K-T7 (handoff 005; RFC 005 part 2 D-8): *Why is this here?*.** `/{slug}/-/why/{title}` (`?view=` for a view), which
  until now answered *not available in this release*, lists the paragraphs of a page, each with an anchor so that a single
  paragraph can be linked to (`#w-^b1` for a paragraph with an `^id`, `#w-3` for any other), and for each the change that
  **last changed** it and the change that **first wrote** it, linked to the changes listed below them. For each change
  the page gives the people as its message records them (the history page's own sentences, no more), the proposal it was
  made from, the proposal's review (decisions and comments, at most twenty items, each cut where long, the rest counted),
  the sources the proposer gave, and the way to the change itself. **A proposal the visitor may not read is one plain
  sentence, and a proposal that the acceptance records do not tie to the change has no review shown.** Everything is derived
  from prikk's history and the service's records, read as the visitor may read them: no new store. **The chain never claims
  more than the method has.** A paragraph with an `^id` that is the one block with it on both sides of every step is
  followed *through its anchor*, and the page says *First written in*; any other paragraph is followed with the product's
  own segmentation and the merge's own matching and is labelled **traced by matching the text**, with what that means
  (*earliest wording found in…*, not *first written in…*, because two paragraphs reworded together have nothing to match).
  **Bounded by the history page's own step**: at most the 20 changes of the page that one history page lists (and so its
  inspection, `show` and log-window bounds), one `cat` per change read and one more for the page before the oldest,
  two texts held at a time, at most 400 paragraphs followed; where the bounds end the reading the page says so in words with the
  number of changes read, and a history that could not be followed to its start says that. The reads go through the same
  storage as the history page's, so the admission gate, the deadlines and the ceilings are the same. A paragraph that
  holds a claim carries the *Sources and views* link. `ChangeInfo` gains `proposal` (the message's `Proposal:` trailer);
  the core's read service gains `page_why`. Both languages, with glossary rows (and the word *anchor*); every state is in
  the structural tests.
- **K-T5 (handoff 005; RFC 005 part 1 D-1, part 2 D-3): making claims and attaching sources.** In the propose form's part
  menu every paragraph gains *Attach a source* and *Challenge this* (a heading or a list has neither): a form in plain
  words (what kind of source, its title, author, date and reference, how directly it speaks to the paragraph, a note; the
  kind of statement only when the paragraph is not a claim yet) that makes the claim and the source **in the same proposal
  as any page edit**, giving the paragraph its `^id` and the page an `id` where they were missing, and adds the source to
  the claim when the paragraph already is one. A web address is refused unless it is `http` or `https`. The `^id` of a
  paragraph others rely on is held by the form and never shown in the text box: it says in one sentence that others rely
  on the paragraph, puts the marker back on the first paragraph of what was written in the form for that one paragraph,
  and, in a form for several paragraphs, back on a paragraph that is exactly the words it was shown with; **removing**
  such a paragraph (or rewording it among others) is an explicit act the person confirms with a box, which also takes the
  expression out of the claim, and the reviewer sees it. A draft or a revision carries the claim and source files forward.
  A proposal's page lists the claims and sources it records, in facts and without a verdict, and says when it sets what only
  curation may. The **curation proposal** is its own small form at `/{slug}/-/proposals/curate?claim=<id>` (status, relation,
  bearing, `last_reviewed`, `availability`, and *judge the sources and the status again on the wording the claim has*; no
  page text), read as the base had the claim; `community_status`, a source's `last_reviewed` and its `availability` are set
  **only** by an accepted curation proposal (a revision of knowledge files alone, no rename: a fact about its content), refused
  before the signer is asked in any other (rule `status`), named by the accepting proposal whatever the file says, and a test
  tries every other way in (the page-edit form, a direct file change, the write API, the import, a system change, which no
  longer writes `knowledge/`). The proposal page also lists **the claims a change touches** (a paragraph reworded or
  removed) with the consequence for what was judged on the earlier wording (*judged on an earlier wording*), and, once
  the proposal is accepted, **one step** that proposes judging all of them again as a single curation proposal. 162
  messages in both languages with their glossary rows; every new state through the structural rules. **Not in this
  entry:** the reviewers' identity decisions and re-confirmations recorded and counted in the participation metrics (part 1
  D-1 d) need a store record the schema does not have (a decision request).
- **K-T8 (handoff 005; RFC 005 part 2 D-9): views.** *Creating a view is a reviewers' act* (the owner's ruling):
  `create-view` needs the reviewer role and the `review` token scope by default (it was the maintainer's). The form
  (`/{slug}/-/views/new`, no script, signed in, the session's token like every write) takes a name (lower case letters,
  digits, `.`, `-`, `_`, at most 64; never changed on the way), what the view is for (*experimental* or
  *interpretation*, neither preselected) and the view to fork from; the act goes through the acceptance path's steps
  (`ProposalAcceptor::create_view`: authorize first, the wiki's write lease, the guard against an unfinished act, the
  views read from prikk now, **the act recorded before the signer is asked**, the signer's `create_view` inside the lease,
  the end settled from the repository and not from the signer's answer). The signer's ledger now reads that record back (it
  answered *none* before, so `create_view` could not be called), and an unfinished key retirement pauses it as it pauses a
  seal. The record (`ViewActRecord`: name, the view and the block it was forked from, kind, creator) is the view's
  recorded origin; `ActStore` gains `begin_view_act`, `finish_view_act`, `open_view_act`, `view_acts` and
  `keeps_view_acts`, whose defaults keep none (**the SQLite store keeps none until the schema is decided**: a server over
  it says views cannot be created here, before showing a form), and the in-memory store keeps them. A holder that dies
  making a view flags nothing (`Purpose::View`: one ref, no history to recover); an act that never ended is settled from
  prikk before the next creation; a closed view's name stays taken; a wiki holds at most 100 open views. *Views*
  (`/{slug}/-/views`, linked from the about page) lists the default view first, called **the default view**, then the
  others by name, each with its recorded kind and origin (a view the service did not make says so in one plain sentence),
  bounded and counted. *Compare views* (`/{slug}/-/views/compare?a=&b=`) lists the claims that differ (in wording, in
  status, in sources; a claim only one view has; a file that cannot be read is not "no such claim") and the pages that
  differ, from the two views' derived knowledge indexes and **one** whole-tree `diff` of the two tips, bounded (200 each,
  the rest counted); `…/compare/{title}` is RFC 003's diff of one page between the two tips, with its word marks and its
  line bound. A claim's page now ends with *Other views*: each of at most ten other views where the claim reads
  differently, with a link to compare; it says that none does only when it looked at every other view, and says so when it
  could not, and prints nothing when the wiki has one view. No view is called canonical, adopted or official, and the
  comparison treats its two sides alike. Every message is in both languages with its glossary row; every state is in the
  structural tests; the route and enumeration tests carry `create-view`.

- **K8 (handoff 005 corrections): *Why is this here?* is exact only when it is.** A step where the alignment finds no
  earlier counterpart for a paragraph (*Attach a source* gives a paragraph its `^id` in the same change that rewords the
  next one: two blocks against two are never paired) now clears *followed through its anchor*; the paragraph is
  *traced by matching the text* and its beginning is *the earliest wording found*, not a claim that it was written
  there. Only a paragraph whose `^id` carried it through every step to the page's creation is still said to be followed
  through its anchor.

- **K13 (handoff 005 corrections): *Why is this here?*, smaller.** A request has a work budget
  (`MAX_WHY_WORK`, 32 million units: a byte read, a block looked at, a cell of an alignment's table) shared by the up to
  twenty alignments of a page's versions; the reading ends at the step that would pass it (`Reach::Spent`), the page
  lists only the changes it did read and says so in the existing *Only the latest N changes … were read here* words (a
  reading that could not read even one change has its own sentence, since *no change was found* would not be true). The
  merge's alignment counts nothing and is never stopped. A `^id` that two paragraphs carry gives way to the paragraphs'
  numbers for the element ids, so no two elements of the page have one id. A change whose message names a proposal the
  acceptance records do not tie to it reads *The message of this change names the proposal …*, not *Made from the
  proposal …*. The claim links' insertion relies on the sanitizer's serializer escaping `<` in attributes; that is now a
  tested fact (`</p>` and `<p id="h-^b1">` in an image's alt and a link's title).

- **K9 (handoff 005 corrections): a source has a name on the claim page.** The derived knowledge index keeps each
  source's title, author or publisher, date (as written) and reference, each cut at 300 characters when the index is
  built (on a character boundary, with a visible ellipsis where it was cut). The claim page's *Sources* line names a
  source by them (*“The Bridge Survey”, by The Harbour Authority, dated Spring 1950 (primary): supports, directly.*, with
  *Where it is found: …* after it, as words and never a link), one line each and escaped; a source that gives no title
  is *a source without a title*, and only one that gives nothing at all is told by its identifier. Never a score. **The
  store's schema moves from 15 to 17** (16 is the view-creation and review records of K3; this build's list skips it,
  the migration test's reserved list says so): four columns on `knowledge_sources`, and the derived knowledge index of
  every tip is dropped by the migration so that it is rebuilt, whole, when next asked for; an index cleared and built again
  is the same index.
- **K3 a (handoff 005 corrections): the SQLite store keeps the record of a view's creation (store schema 16).** Two
  tables, `view_acts` (the start, written before the signer is asked) and `view_act_ends` (how it ended, written once),
  added by an additive migration from 15 (tested on a version 15 file: the wikis are kept, the migrated schema is the
  fresh schema). Both carry the write-once triggers of the system acts. **A name is held by one act that stands** (open
  or created) in a wiki: the store checks it inside the `IMMEDIATE` transaction and a `BEFORE INSERT` trigger refuses it
  from any connection; an act that failed frees it. The database checks the name's form (lower case, 1 - 64 characters
  of `a-z 0-9 . - _`, starting with a letter or a digit, no `..`, no trailing `.`: the form `views::new_name` allows,
  and a test holds the two to agree; the memory store refuses the same names), a created view carries no word and a
  failed one always does, an end names an act that is there, and an index serves `(wiki_id, name)`.
  `ActStore::keeps_view_acts` is `true` for both stores, so a server over SQLite stops answering *Creating views is not
  available on this server* (the answer a store that keeps none, a stub, still gets; **creating views on a real server
  is enabled by K3 and K4 together**: K4 makes a killed creation recoverable). `inklkunn_store::views::is_view_name` is
  the form check. The pins move to 16.

- **K3 b (handoff 005 corrections; RFC 005 part 1 D-1 d): the review record, and the overrides in `inklkunn wiki
  metrics`.** Store schema 16 holds it in four tables written once (triggers refuse an `UPDATE`, a `DELETE` and a
  replacing `INSERT`): `change_claims` (per accepted change and per claim it touched: *kept*, the paragraph reworded and
  its marker continuing, the default of H-1 point 2, or *dropped*, the paragraph and the claim's expression in it
  removed), `claim_reconfirmations` (a kept claim later *re-confirmed by* the curation acceptance that judged it again,
  naming the sealed change it re-confirms; only a kept claim of a sealed change of the same wiki, by an acceptance still
  pending), `proposal_reconfirms` (a curation proposal made by the reconfirm step names the change it re-confirms from
  its creation or never) and `decision_claims` (the claims the revision of a *request changes* decision touched, written
  in the same step as the decision). **The acceptance writes the change's record after its own record and before the
  intent**, so a record that cannot be kept ends the acceptance as failed with nothing signed, a retry writes its own,
  and an acceptance that signs always has its record; the store refuses to add to an acceptance that has ended, and
  every read answers from acceptances that sealed only. `ProposalStore` gains `add_decision_touching`,
  `touching_decisions`, `record_claim_reviews`, `record_reconfirmations`, `claim_reviews_of`, `claim_reviews`,
  `create_reconfirm_proposal`, `reconfirm_of` and `reconfirmations_of` (defaults keep none and refuse every write);
  `ProposalService` gains `decide_touching`, `create_reconfirm`, `reconfirm_of`, `reconfirmations_of` and
  `claim_reviews_of`. A claim said in two places, one reworded and one removed, is told (and recorded) as removed.
  `inklkunn wiki metrics` gains `claims`: of the proposals submitted in the period, the claims their changes **kept**,
  **dropped** and, of the kept, **reconfirmed**, the **changes_requested** (requests for changes on a proposal that
  touches a claim, once per decision), and **overrides** = dropped + changes_requested (the default rejected). They are
  counts of what people did and say nothing of who was right; they begin with schema 16 (what came before left no
  record). Tested on both stores and, for the acceptance, against a real history (a failed acceptance writes records
  that are never read; a store that cannot keep a record stops the acceptance before the signer).

- **K11 (handoff 005 corrections): the reconfirm step.** It now works from **the revision that was accepted** (the one
  whose acceptance sealed), not the last; the curation proposal it makes is created with the note of the change it
  re-confirms (`create_reconfirm`), which the acceptance reads to record, per claim, that the change was re-confirmed;
  and it is **not offered again** while a proposal made for the same change is open (the page says *Judging these claims
  again is already proposed*, linking to it, and pressing the button again makes nothing), nor for claims an accepted
  one already judged again (the page says each was judged again). Closing the proposal without accepting it offers the
  step again.
- **K6 and K7 (handoff 005 corrections; RFC 005 part 2 D-3): the gate is D-3, and no proposal that can never be
  accepted.** What only a curation proposal sets now includes **every change to a source link a claim already has**: its
  `relation`, its `bearing`, the wording it was `judged_on`, or its removal (`Curated::Claim` carries the links'
  judgements; `Curated::departure` is the one comparison). Attaching a new link stays with the page edit it belongs to, a
  link's note stays words, and a new claim brings whatever links it likes; the refusal is the rule *status* with the key
  `sources` (the rule's sentence, its catalog and glossary rows now name the links). The same rule runs where it can be
  acted on: `ProposalService::submit` and `revise` refuse a proposal the acceptance would always refuse
  (`Invalid::KnowledgeCurated`, API reason `knowledge-curated`: a curated value, a link changed or taken away, or the
  removal of a claim whose standing was decided, none of them in a curation proposal), in the sentence the proposal page's
  warning uses; a draft may still be saved. `check::curated_by` judges the files against the base without a tree and is
  the one function behind the submission and the page's warning, and the acceptance's `validate` asks the same
  `Curated::departure` and `Curated::removal_refused`. The page's warning now covers removals and links as well (it
  ignored both); `summary::sets_curated` is removed in its favour.
- **K5 (handoff 005 corrections; RFC 005 part 1 H-1): trust never moves unseen.** A re-judgement, a source link's or a
  status's `judged_on` rebound to other wording, is now a line of its own on the proposal page
  (`ClaimChange::Rejudged`), with the wording it moved to: the whole paragraph, white space made single spaces and cut at
  240 characters, escaped when drawn; when no paragraph of the claim has that wording the line says so, and when the
  claim is no longer tied to a wording it says that. A status whose wording alone changes no longer reads *accepted to
  accepted* (`Standing` is only for a change of the word). The curation form's preview prints the same lines. The page
  says so when a proposal's claim and source files are the files the wiki already has (an empty list used to print
  nothing), and the knowledge section is drawn for a note alone. **A change the page would not describe cannot be sent**:
  `ProposalService::submit` and `revise` ask `summary::undescribed` (a file whose content differs from the base's, without
  the proposal ids the service stamps itself at acceptance, and for which `summarize` gives no item) and refuse with
  `Invalid::KnowledgeNotShown` (API reason `knowledge-not-shown`). *Described* is defined in that one place, and
  `claim_changes` and `source_changes` now take both files apart field by field with no `..`, so a field added to the
  format does not compile until it is described; property-style tests hold it over every field, from many starting points,
  and over thousands of random pairs. `Item::ClaimChanged` carries where the claim is said (`said`) for the surface that
  finds the wording.
- **K10 (handoff 005 corrections; RFC 005 part 1 D-1 b): markers.** A held `^id` is put back on the paragraph that is the
  same *occurrence* of its words in what was sent, by its place among the paragraphs with equal words as the form showed
  them, and no longer on the first one: untouched `Same.` / `Same. ^c1` comes back byte for byte. When the number of
  paragraphs with those words is not what the form showed (one taken out, one added) the text cannot say which the claim
  was, so the marker is *lost*, which asks the person to confirm a removal, instead of landing on a duplicate; words shown
  once and sent once are matched as before. (`marker::reattach_all`; two held paragraphs with the same words, one of them
  removed, now ask about both.) The one-paragraph form puts the marker back after the whitespace it had (a line break
  when it stood on a line of its own, two spaces when it had two), so a text nobody touched is not a whitespace-only
  edit: `marker::reattach_part` now takes the block the form was opened on (**public API: a new first argument**).
- **K14 (handoff 005 corrections): direction characters, and un-deciding.** No text of a claim or source file may hold a
  bidirectional control or format character (U+202A – U+202E, U+2066 – U+2069, U+200E, U+200F): the reader refuses it
  (rule *bad value*, the key of the text), so the acceptance and the derived index refuse it too (a file already in a
  wiki that has one now reads as invalid and is listed on the health page); the source and curation forms refuse it
  before anything is written, with a message of its own (`attach.direction`, English and Japanese, with its glossary
  row; `compose::Mistake::Direction`). A curation that sets a status back to *not decided* is a decision like any other:
  the acceptance writes its own proposal id into the claim's `community_status.proposal`, as it does for every other
  change of a standing, and a claim that nobody decided and a curation leaves so keeps none.
- **K4 (handoff 005 corrections; review finding K-c): a view's creation is a recoverable act.** `Purpose::View` is no
  longer one of the holders whose death leaves nothing to recover, and the guard of every write counts a view creation
  that never ended as an unfinished act: **a holder that dies creating a view flags the wiki.** The reason is prikk's
  (measured on 0.55.0 with real `SIGKILL`s of `branch create`): the ref's pointer is published and then the ref log is
  appended, and killed between them the view is **listed** while `verify` fails (`doctor`: exactly
  `PRIKK-VERIFY-REF-POINTER-LEADS-LOG`) and every other publication refuses until `prikk ref complete <ref>` (RFC 165 R4)
  finishes it; the listing alone cannot tell a whole view from that one. `settle_earlier_acts` is gone: the creation
  settles nothing from `branch list`, and when the view is listed and prikk did not say its call finished, the act
  stays open, the wiki is flagged, and the caller is told *uncertain*. **Recovery treats an open view creation as a
  known act** (`Witness::view_acts`, reason `open-view-act`; the listing now includes closed views, `Storage::all_views`,
  `branch list --all`): the view is listed at the block it was forked from and `doctor` names nothing unfinished: the
  act ends *created* (`end-view-created`); the same with exactly that ref's publication named: the new step
  `complete-view-creation`, **prikk's own recommendation, `ref complete`, which is not P15's `seal`**, run by the signer
  bound to the recovery act as `complete-publication` is (`RecoveryOp::CompleteViewCreation`, `Recover::complete_view_creation`;
  it re-checks `doctor`, the recorded creation, prikk's own `--plan-only` (first publication, sequence 1, no log tip, no
  tail, onto the block the source ref points at) and the lent lease, pauses for an unfinished key retirement, and refuses
  to call it done while `doctor` still names the lead), then the same end; the view is not listed and nothing is
  unfinished: *failed* (`interrupted`; `end-view-failed`); anything else is the new stop **`view-creation-unclear`**
  (the view at another block, its block unreadable, not listed while `doctor` names its publication, a queue or a torn
  commit beside it),
  with a new section in `docs/RECOVERY.md`. The end steps read prikk again at the step and refuse a state that moved
  since the plan. New signer verb `ref complete` (cost rule: `branch create`'s, flat); `Storage::all_views` has a default
  (the open views) and the driver answers `branch list --all`. Tests: real kills of `branch create` (a loop of real
  `SIGKILL`s whose landing is counted, and the state made on cue), the three plan rows and each stop, the signer's
  binding and every refusal, the runbook's statements against prikk's and recovery's words.

- **K12 (handoff 005 corrections; review finding K-i): views.** **The name check sees every view, closed ones
  included, ignoring case:** the creation reads `Storage::all_views` (`branch list --all`), so a closed `heads/a_` made
  outside the service (prikk keeps a closed branch's name, in any case) ends *a view of that name is there*, with no act
  recorded and prikk not asked, and not *Failed (refused)*; closed views do not count toward the bound on open ones, and a
  view created and closed before the creation looked is still created. **The name is validated before it enters any
  resource or audit name** (`create_view` checks `views::new_name` first, a pure check of what was typed). **Names that
  are retired words are refused, whole and in any case:** *official*, *canonical*, *adopted*, *true*, *false*,
  *verified*, *proven* (`NameFault::Retired`, `views::RETIRED_NAMES`; `official-draft` is a name), with a catalogued
  message (`views_new.problem_name_retired`, English and Japanese, glossary row). ***Compare views* is held by its two
  tips** (the wiki and the two block ids, in the order asked; both blocks are immutable, so nothing is forgotten when a
  view moves: a moved view is another block and another key): a pair seen again is answered without the whole-tree
  `diff`, the tips in the answer are the ones read now, an answer that could not be made is not held, and at most 32
  comparisons of each kind are held (`CACHED_COMPARISONS`, oldest first). A claim page's ***Other views* uses the same
  hold** (`ReadService::claim_differences`, the claims two tips differ in, held under the same key and used by the
  comparison too) instead of reading two indexes and comparing them for every other view on every request; the indexes
  of a comparison are read for the tips it read (`knowledge_at`), so that a view that moves meanwhile cannot put another
  block's claims under a block's key. Tests: the closed name against a real prikk (the signer makes a view and the
  stand-in closes it) and a fake listing, every retired word in three forms, the order of the checks, the hold and its
  bound, its key, its pinning, and the claim page through the same list.

- **M1 (handoff 010 maintenance): RUSTSEC-2026-0459 fixed by upgrading, no ignore.** `rusqlite` 0.40 → 0.42
  (`libsqlite3-sys` 0.38 → 0.40) carries SQLite **3.54.1** in place of 3.53.2 (a crafted database and `-wal` pair with
  different page sizes could return uninitialized page-cache memory); the lock keeps its 210 entries and no source
  line changed. **The minimum compiler rises from 1.88.0 to 1.89.0** (`rusqlite` 0.42 declares it; the `msrv` job, the
  README and `Cargo.toml` follow; the pinned compiler, 1.99.1, does not change). 0.2.0's exposure was a pair written
  into the operator's data directory by its own user; 0.3.0 ships the fixed SQLite.

- **M2 (handoff 010 maintenance): the curl ceiling test no longer assumes one curl build.** The real-vector test ran
  the real `curl` under a 1 MiB ceiling and expected it not to connect; curl 8.23.0 starts under 1 MiB. It is now
  three tests that hold what handoff 002's F3 is for without the host's curl version: the vector's child reports
  exactly the configured ceiling; a recording `prlimit` shows the wrapper's command is `--data=<ceiling> -- bwrap ...
  -- <the real curl>` with the ceiling once and nowhere else; and a stand-in that holds 96 MiB is stopped by a 48 MiB
  ceiling in the real bubblewrap while a 2 MiB one runs under the same ceiling and the 96 MiB one runs with room
  enough (so the vector is not what failed). No prikk-dependent test is added or removed.
- **K18 (handoff 005 corrections, second): schema 16 before it ships.** Version 16 is edited in place (it is
  unreleased): `view_acts.created_by` now `REFERENCES accounts(id)`, as every other actor column does, and
  `view_act_ends.word` refuses `''` where it is not null (the outcome and word check stays). Both stores follow: recording
  a view act for an account that is not there is `AccountNotFound` (the memory store as the database), and a failed end
  with an empty word is refused by both. Tests make real accounts for the views they record; the raw-connection test
  proves the foreign key and the check from the database, and both stores' suite proves the refusals.

- **K19 (handoff 005 corrections, second): views and the signer.** `ViewCreationFacts` carries the recorded `from_block`
  (the block the view's source pointed at when the act was written, under the lease), and finishing an interrupted view
  creation (`complete_view_creation`) requires prikk's `ref complete --plan-only` to target **that** block, not wherever
  the source ref points later; the doc now says exactly what the code checks (it chose the record over a re-read of the
  tip: the record is what the act was bound to, and a tip read at recovery time is not). **A key rotation, kept or
  retiring, refuses while `doctor` names a view's unfinished creation** (`PRIKK-VERIFY-REF-POINTER-LEADS-LOG`, whatever
  its wording), with the words of the cleanup case and `inklkunn wiki recover <wiki>`: completing it appends a record
  the then-current maintainer key signs. The recovery plan stops at `retirement-unfinished`, with the retirement's note
  and command, for a view lead beside an unfinished retirement, as it does for a queued patch (the creations that sign
  nothing are not held up). Tests: against a real prikk, the rotation refusal (both old-key choices, then the rotation
  after recovery) and a creation recorded at an older block than its interrupted ref points at; plan unit tests.

- **K20 (handoff 005 corrections, second): *Why is this here?* and a repeated `^id` at the creation.** A paragraph whose
  `^id` more than one block of the page carries is followed by its text, not through its anchor, also when the page's
  only change is its creation (there was no step comparing two versions' ids, so the page alone was believed). A
  paragraph alone with its id is still followed exactly to the creation. Test: a page created with a repeated id and a
  unique one.

- **K21 (handoff 005 corrections, second): the metrics do not add claims to decisions.** `inklkunn wiki metrics` no longer
  reports `claims.overrides` (`dropped` plus `changes_requested`): a drop counts claims and a request for changes counts
  decisions, and a sum is neither. `kept`, `dropped`, `reconfirmed` and `changes_requested` stay, each documented with what
  it counts, and the record now carries `claims.since_schema` (16) and `claims.note`: the review record begins with
  store schema 16, and a change accepted or a decision made before it is in none of the figures.
  `ClaimFigures::overrides` is removed (`REVIEW_RECORD_NOTE` and `REVIEW_RECORD_SCHEMA` are added). Tests: the hand count
  of the review-record figures, and the command's whole line.

- **K22 (handoff 005 corrections, second): the reconfirm step.** The curation proposal the step makes now **says which change
  it re-confirms** (a line on its page linking the proposal that made the change; catalog `touch.reconfirm_of`, English and
  Japanese preview, glossary row). **At most one open proposal per change, kept by the store:** schema 16 (edited, not
  followed) gets a trigger on `proposal_reconfirms` that refuses a second while a proposal that re-confirms the change is a
  draft, held for review or needing revision, from any connection, and the memory store does the same; the refusal is
  `AlreadyRecorded` and the proposal is not made. Two presses at once make one proposal and the other press is told
  *already proposed* (with the proposal, when the person may see it: another's draft is theirs alone). **The offer and the
  record are of the tip:** the claims the accepted change touched are read against the view's tip as the wiki has them
  now (a claim judged again since is not offered; one reworded again since is), the same tip the step reads the claim
  files it writes from; the proposal page of an accepted proposal uses the same reading. A **renamed page is read at the
  base by its base path:** a re-judgement's wording is looked for in the page at the proposal's base, found through the
  base's index (`ReadService::knowledge_index_at_base`) and not the tip's. Tests: the line and its link, the store's
  rule on both stores and through a raw connection, the press that loses (a draft nobody else can see), two presses at
  once, the offer at the tip, and a page renamed after the proposal was written.

- **K23 (handoff 005 corrections, second): small corrections.** **U+061C (the Arabic letter mark)** joins the direction
  characters that no text of a knowledge file may hold (the reader and the form check one set). **The work meter's factor is
  stated:** a cell of an alignment's table is one unit of work however long the two blocks it compares are (charging by
  length would multiply every charge by a block's size and the limits set for the callers would have to be set again);
  the bytes one table compares are bounded by its size limit, and the documentation of the meter, of the request's work
  budget and of the tracer say so. **`Storage::all_views` is a required method:** it no longer falls back to the open views
  (which would let a closed view's name be taken again unnoticed); every implementation, test doubles included, says what
  it has (`inklkunn-prikk` has a test that keeps a default body out of the declaration). **A claim page's *Other views*
  compare from the tip its own index was read at** (`ReadService::claim_differences_from`, with `knowledge_at` public):
  the tip is read once, so a view that moves meanwhile cannot put one state's index beside another's differences.
  **`complete_view_creation` keeps the *seeds not removed* note** when prikk's plan or `ref complete` fails and the
  temporary directory of decrypted seeds could not be removed, as an acceptance does: the failure is the news and the
  directory is told beside it. The stale comments of `sqlite.rs` (what the migrations remove) and of the migration-list
  test (no version is reserved now) are corrected. Tests: the direction set on the files and on the form, the
  declaration of `all_views`, the pinned tip of the other views, and (against a real prikk) both failures with a seed
  directory left.
- **K17 (handoff 005 corrections, second): *re-confirmed* is recorded only for what was judged again.** The review
  record written at the acceptance of a reconfirm's curation proposal (`acceptance/claims.rs`) now marks a claim
  *re-confirmed* only when the claim file it writes carries at least one judgement (its status's wording, a source link's)
  and **every** one of them names the wording one of the claim's paragraphs has in the accepted change
  (`judged_on_now`, against the tip's index: a curation proposal writes no page). A revision that changes only a note, or
  judges the status again and leaves a link on the older wording, records nothing for the claim, so the page no longer
  says *judged again on the wording it has now* of a claim it did not judge again. Tests: the predicate (every judgement,
  one stale, none carried, no paragraph) and, against a real prikk, a note-only revision, a half-judged one and a whole
  one through the acceptance (one prikk-dependent test).

- **K16 (handoff 005 corrections, second; review finding L-b): removal is curation when it would take anything curated
  with it.** `Curated::removal_refused` is now *the file's curated content is not what a fresh file's is*: a claim file
  with a decided status, an un-decided record **or a source link**, and a source file that was checked or marked
  available or not, is not removed by a page proposal (it was only a decided status before, so a page proposal could
  remove an undecided claim that held a *challenges* link and record another on the same paragraph with only *supports*:
  the challenge was laundered out although taking a link away is curation's). **A knowledge file the base has and the
  layer cannot read** (more of them since K14) **is not removed or written over by any other proposal either**: the
  rule is the acceptance's (`Touched::unreadable_before`, filled from the tree) and the submission's
  (`curated_by`), refused as `Rule::Status` with the field `unreadable`; the page gives it a line of its own
  (`Item::UnreadableReplaced`: *Replaces or removes a claim file that cannot be read … What it held is not known.*,
  never *Removes a claim*), and the sentence a refused proposal is shown names removals and replaced unreadable files.
  Tests: each curated content in a claim and a source (status, un-decided record, wording only, either relation of a
  link, availability, review date), the laundering shape at submit, in `validate` and through a real acceptance (one
  prikk-dependent test), the unreadable file removed and written over at submit, in `validate`, in `judge` over a tree
  and on the page.

- **K15 (handoff 005 corrections, second; review finding L-a): the page says everything the core describes, and
  which.** Every line of *Claims and sources in this proposal* names its subject: **a claim by an excerpt of a paragraph
  it is said in** (80 characters, escaped, in `<bdi>`; else, as the proposal leaves the pages, the paragraph the base
  had; a claim said nowhere that can be found is named by its identifier) and **a source by its name**, the title,
  author and date the claim page names it by (K9), **in `<cite>`** (`<cite><bdi>…</bdi></cite>`: a title written to read
  like another source's whole line stays inside its own boundary). A new claim's line carries its **community status**,
  its place in its life, the wording the status was decided on, each relation (naming the other claim) and each
  citation (naming the source); a new source's line carries its name, where it is found, **whether it can be had, the
  day it was checked**, that a copy is kept and what replaces it; a changed source's **identity and reference show their
  new values** (and a source no longer marked as replaced says so, which a *now replaced by another source* line could
  not); the lines under a changed claim name the paragraph that is added or let go, the other claim of a relation, and
  the source of a citation, a re-citation, a note and a re-judgement; a removal and a file that cannot be read are
  named by what they were. **No renderer arm drops a field with `..`:** `Item` carries what the file says
  (`ClaimMade`: lifecycle, relations, the wording of the status; `SourceRecorded`: identity, reference, copy, review day,
  replacement, availability in place of `title` and `checked`; `SourceChanged`: the name by which it was known;
  `SourceChange::{Identity, Reference, Superseded}`: what they become; `Unreadable`: the file's name), `summarize` takes
  `Claim` and `Source` apart field by field, and `lines` matches every field of every item (the one field named `_`,
  an unreadable file's family, is said by its name). New catalog slots: `Msg::rich` with `catalog::bdi` and
  `catalog::cite` (markup only the catalog builds); the lines are `Rich`, not text the page escapes. Eight messages are new,
  nineteen reworded, one (`know.source_recorded_untitled`) is gone: the name of a source without a title says so.
  **`KnowledgeNotShown`'s property tests moved to the rendered layer** (`tests/proposals/rendered.rs`, the generators of
  the core's `summary.rs` made to fit a wiki): for every single-field change of a claim and of a source, from five starting
  points, through the router and the real renderer, the page differs from the page of the proposal that changes nothing and
  names the claim by its paragraph or the source by its name; the printed fields of a new claim and a new source likewise;
  and the standing, availability, review day, identity and reference are asserted by their words. (The wording a status
  or a link was judged on is not printed when no paragraph has it: two such wordings read alike, as the line says they
  are *a wording none of the claim's paragraphs has*; a new link's note is not printed.)
- **M3 (maintenance handoff, 2026-11), prikk 0.56.0 confirmed.** The suite passes on the published 0.56.0 apart from
  the curl test (M2): 2,618 passed, 1 failed. Every verb the driver and the signer run was compared across 0.55.0,
  0.56.0 and 0.57.0 on one repository (`m3-measurements-2026-11.md` has the table): none of 0.56.0's output changes
  touches what inklkunn parses. `log --ref <block id>` now exits 1 (PK-36's fix), and the driver already refused a
  block id itself; `show`, `extract` and `worktree-status` gained fields the readers pass over; `unreached objects` now
  counts patches and blobs, in the warning shape recovery already treats as a note; the signer in `branch list` (PK-26)
  did **not** ship in 0.56.0 or 0.57.0. New tests (`inklkunn-prikk/tests/prikk_shapes.rs`, stand-ins that print the
  measured shapes, so no real prikk is needed): the fields 0.56.0 and 0.57.0 added are read past, and a log prikk
  refuses is an error with prikk's words, never an empty history.

- **M3, prikk 0.57.0 measured; one break found and fixed.** The whole suite on a 0.57.0 build (prikk `main` `bfd5b3c9`,
  not a published asset) failed 13 tests: the curl test (M2), two timing tests under load, and ten that read `prikk
  unlock`. 0.57.0 lists a lock it wrote with one more detail line, `recorded start: <time>`; the strict reader refused
  the listing, so **recovery could not read its witnesses and a wiki stayed flagged** after a killed prikk. The line is
  now read past (one place, with a value; anything else is still refused). Nine of the ten were fixtures that planted a
  lock body no prikk ever wrote (`note=planted`): 0.57.0 reads such a body as cut short, so the fixtures now write
  0.56.0's body byte for byte (0.55.0 and 0.56.0 read pid and kind only), and four assertions that named prikk's words
  for an old-style lock also accept 0.57.0's `unknown: written by an older prikk`. `docs/RECOVERY.md` names both
  wordings of an empty lock's `recorded pid`. **A repository created by 0.57.0 is format 8 and 0.55.0 and 0.56.0
  refuse to open it** (measured; `m3-measurements-2026-11.md`). Tests: the 0.57.0 listing with and without the line
  and every misplaced form, an incomplete body, and the `doctor` shapes of 0.56.0 and 0.57.0 for unreached content.

- **M3, PK-39 adopted: the late-seal check (C11) reads `sealed_by` where prikk provides it.** With prikk 0.57.0 the
  check reads who sealed each block from `verify --format json`'s `block_seals` (the key ids as recorded, trusted or
  not); a report without the field is an older prikk, and `prikk verify`'s `sealed-block` lines are read as before. The
  report is the better source: the text lists nothing for a repository whose verification fails, so up to 0.56.0 the
  check could not run after a retirement (and `keys status` said "this check cannot see <key>"); with 0.57.0 it runs
  there too, finds a block a retired key sealed after its replacement, and does not claim blindness. The field is read
  strictly (a list of objects with a 64-hex `block_id` and a `sealed_by` list of key ids prikk accepts, no block twice),
  a report that did not run to the end gives no list, and a stage that ran out of memory is the ceiling. New:
  `Signer::late_seal_check` (`LateSealCheck { late, sees_untrusted_keys }`; `seals_by_superseded_keys` is unchanged).
  **The floor stays 0.54.0**: nothing here needs 0.57.0, it uses the field where it is. Tests: the parser against every
  malformed form, a stand-in `prikk` for both shapes (the text is never asked when the report has the field), and four
  real-prikk tests made to expect the right behaviour on the prikk that is on `PATH` (a retirement, the late block after
  it, the blind-key message, the unfinished retirement).

- **M3, PK-43 adopted: recovery offers to take an orphan queued patch back, and does it only on a person's word.** A
  sound patch queued with no recorded act describing it is still the `foreign-queued-patch` stop, and recovery still
  never discards on its own judgement. With prikk 0.57.0 the plan also shows prikk's own preview (`prikk uncommit <patch>
  --plan-only`: the commit's message and the paths it changes, control characters replaced and lines cut) and the
  command that confirms it: `inklkunn wiki recover <wiki> --discard-queued-patch <patch id>`, the id typed in full. Then
  recovery takes that one patch back (`prikk uncommit`, kept in prikk's recovery log and undoable with `prikk doctor
  --recovery-restore <run>`, which the step prints), puts the worktree back to the tip, verifies, reconciles and clears
  the flag. The word is audited when the act begins, recorded in the plan the act keeps, and bound to that one patch in
  the signer (`RecoveryOp::DiscardQueued`, `Recover::discard_queued`); the signer also refuses unless the queue holds
  exactly that patch on the branch prikk's own plan names. It is never taken for a patch that is a recorded act's
  change, beside several queued patches, with a foreign process, a torn log or an interrupted state, or for a queue that
  targets another branch than the worktree's. `--plan` with the word is a usage error. **It degrades honestly**: on
  0.54.0 to 0.56.0 `uncommit` is `unknown command`, the plan says so, the word is ignored and the stop is all there is
  (`DiscardOffer::NoVerb`). The floor stays 0.54.0 (the feature is absent below 0.57.0, and a 0.57.0 floor needs the
  published asset's checksum). New: `Recovery::recover_with` and `RecoverOptions` (`recover` is unchanged),
  `plan::build_with`, `Step::DiscardQueued`, `Witnesses::uncommit_plan`, a cost rule for `uncommit` measured on 0.57.0
  (5.0 x the store, floor 16 MiB). Tests: the plan's rules against every other state, the signer's guards with a real
  prikk (and the undo), prikk's text read strictly, the verb absent, and the CLI's flag. Five new prikk-dependent tests in all across M3 (the shimmed run's self-skips: 289 to 294); the stand-in tests need no prikk.

Dependency updates (the architect, 2026-11-14).

- **`ammonia` 4.2.4 → 4.2.5** (RUSTSEC-2026-0533, mutation XSS through embedded SVG and MathML) and **`rustix` 1.1.5 → 1.1.6**
  (RUSTSEC-2026-0486, unsound `xattr` functions), lock only. inklkunn's sanitizer allows no MathML, SVG or raw-text element and drops
  them with their contents, and Markdown's raw HTML is escaped before it, so **0.2.0 is not affected**; `rustix`'s `xattr` functions
  are not called. The gates match by version, so the lock moves to the fixed releases.

- **K26 (handoff 005 corrections, third): a reconfirm never leaves a draft.** The reconfirm step created its curation
  proposal and submitted it in a second call; a submit that failed (the wiki's hourly limit, a check) or a crash between
  the two left a draft only its author could see, and the store's *one open proposal per change* counted a draft as open,
  so every later press (a curator's too) was told *already proposed* with no link. Now `ProposalService::create_reconfirm`
  runs the submission's own checks first (the finished text, the files, the knowledge files, the wiki's hourly limit,
  shared with `submit` in `judge_submission`, `check_submission_rate` and `submission`) and only then writes the proposal
  **already held for review**, with its creation, its submission (revision 1) and the note of the change, in one store
  transaction (`ProposalStore::create_held_reconfirm_proposal`, on both stores; it replaces `create_reconfirm_proposal`,
  which could only make a draft, and refuses a record that is not whole). A refusal leaves nothing behind: no proposal, no
  draft, no note, nothing counted. The press that loses a race gets the winner's link when it may read it, which a held
  proposal always allows. Schema stays 17; migration V16's trigger already names the open states and is unchanged, and a
  test now pins its list to `ProposalState::is_open` for every state, from a raw connection (a draft included) and on both
  stores. The returned record is the held proposal: callers no longer submit it. No prikk-dependent test is added or removed.
- **M7 (maintenance corrections, review finding N-e; the preview's lines): direction characters are replaced too.** The lines of
  prikk's `uncommit --plan-only` that recovery shows a person (a commit's message and paths: somebody's text) had only control
  characters replaced; now the bidirectional controls and format characters of K14 and K23 (U+202A - U+202E, U+2066 - U+2069,
  U+200E, U+200F, U+061C) become `?` as well, so a message cannot make a line of the preview read as another. The set has one
  definition, `inklkunn_signer::recover::text::is_direction_or_format` (the lowest crate that needs it); the knowledge files' check
  (`yaml::is_bidi_or_format`) calls it, so the two cannot drift. Test: every character of the set is replaced and its neighbours
  in the code space are kept.

- **M5 (maintenance corrections, review finding N-b): `recover --plan` writes nothing again.** prikk's `uncommit --plan-only`
  takes prikk's active lock, so asking it is writing, and a plan shown has no lease: a killed plan could leave a stale lock and
  a plan could meet a live seal. The preview is now asked only in a run, under the wiki's lease (`Mode::Run`); the plan shown
  (`Mode::PlanOnly`, `recover --plan`) never calls `uncommit`, and its note says the preview is shown in a run and that the run
  takes nothing back without the word (`DiscardOffer::InARun`). A run without the word stops with the preview and the command,
  as before. Tests (real prikk, which self-skips without it): a stand-in that logs every verb shows no `uncommit` call for a
  plan, with the verb made to fail and without; a run asks exactly once, and the stand-in holds the call open while the test
  sees the wiki's lease taken.
- **M6 (maintenance corrections, review finding N-d): a stale lock beside an orphan patch is not a dead end.** The
  `foreign-queued-patch` stop used to clear every step, the clearing of the stale lock included, and the lock (which holds
  prikk's own lock) kept the preview unreadable on every run. The plan now keeps the one `clear-locks` step before that stop
  (the existing rule: the lease record's word, locks of the kinds an acceptance leaves; any other stop is unchanged), the run
  takes it, asks for the preview with the lock gone, and stops with the preview and the command (`DiscardOffer::AfterLocks`
  for the plan recorded first). The offer works on the next run. Test: a stale lock and an orphan patch with a real prikk: the
  plan shows the step, the run clears the lock, shows the preview, stops, asks prikk once, and the next run with the word
  takes the patch back (on a prikk without the verb the plan says so).
- **M4 (maintenance corrections, review finding N-a; the plan's half): the plan says when the word typed was not used.**
  Whenever `--discard-queued-patch X` was given and no `discard-queued` step results (the patch is an act's own and is
  sealed, nothing is queued or several are, the offer was not honoured, the verb is absent, the plan was only shown, nothing
  needed recovering, a stale lock stood in the way), the plan carries the note *`--discard-queued-patch X` was not used:
  <why>* and `Plan::discard_unused`, which the operator command records (the next entry). The old "was ignored" sentences
  are folded into it.
- **M7 (maintenance corrections, review finding N-e; the note): the command is offered only when it would be honoured, and
  names the wiki.** The note's `recover <wiki> --discard-queued-patch X` is shown only when the queue targets the branch the
  worktree is on and prikk's own plan names that ref (the one test that also decides the confirmation); otherwise the note is
  the preview and the reason, and no command. The wiki's id replaces the literal `<wiki>`. `docs/RECOVERY.md` says where the
  preview is shown and that the word is "not used", not "ignored".

- **M4 (maintenance corrections, review finding N-a; the trail's half): the audit trail says what happened.** `inklkunn wiki
  recover` recorded, before any plan existed, that a person *confirmed* taking queued patch X back, even when the patch typed was
  an act's own (sealed, correctly) or nothing was to be done. The begin event now says the person *asked*; the end event adds
  `--discard-queued-patch X was not used: <why>` whenever no `discard-queued` step was taken (the plan's own reason, or that
  recovery did not run, or planned the step and did not reach it), and says nothing of the kind when the patch was taken back.
  Tests: the word on a flagged wiki with nothing queued (begin and end events, no "confirmed" anywhere), and the four fates of
  the word as a unit test of the report (`discard_word_fate`).
- **K24 (handoff 005 corrections, third): no two subjects read alike.** A claim was named by the first 80 characters of a
  paragraph it is said in and a source by its title, author and date, so two claims said in one paragraph, two paragraphs
  that begin alike and two sources of one name gave the same line: a curation that flipped a link on one read exactly as one
  on the other. **Every claim and source a line of the proposal's page names now carries its identifier** (`“It opened in
  1950.” [claim 0193…0001]`, `<cite>…</cite> [source 0193…0001]`), in `<code>`, shortened by one rule: the first four
  characters, `…`, and the last four, with as many more of the end as it takes for no two identifiers of the same kind on the
  page to be shortened alike (the whole identifier when that is what it takes). A page cannot know which other subjects the
  wiki holds, so the identifier is always there rather than only when the page itself has a pair; a claim named by its
  identifier already (no paragraph found) and a source with no name at all carry nothing more. The page is read twice to
  learn the identifiers before it prints them. Catalog: `know.subject_claim`, `know.subject_claim_id`,
  `know.subject_source_id` (English and Japanese preview, glossary rows); the quotation marks of a claim's name moved from
  the six messages that named a claim into the subject message, so the words around them read as before. Tests: two claims
  said in one paragraph, two paragraphs that share their first 80 characters, and two sources of one name, each at the
  message layer and through the real page (the proposals for A and B differ, each names its own identifier), and the
  abbreviation rule over identifiers that agree at both ends. No prikk-dependent test is added.

- **K27 (handoff 005 corrections, third): a removal's line names what leaves with it.** K16 made removing a file that
  holds a decision a curation; the line for it said only that the claim or the source was removed. Now the lines under it
  say what goes: for a claim, its community status and each link to a source (by the source's name, how it speaks to the
  claim and how directly); for a source, the day it was last checked (when it was) and what is recorded of whether it can
  be had. Core: `summary::Item::Removed` gains `leaves: Option<Leaves>` (`None`: the base has no readable file of that
  name) and `summary::Leaves` is new, taken apart with no `..` like the rest, so a field added to a claim or a source
  does not compile until the removal's line has been thought about. Catalog: `know.removed_had_standing`,
  `know.removed_had_link`, `know.removed_had_reviewed`, `know.removed_had_availability` (English and Japanese preview,
  glossary rows). Tests: the core's facts from the base's file; the lines in both languages; through the real page, a
  removal differs from another removal of a file that differs in only one of status, a link's relation, bearing or
  source, a link more or fewer, the review day, no review, availability. Each field was mutated away in the core and in
  the renderer and a test failed. No prikk-dependent test is added.

- **K31 (handoff 005 corrections, third): the proposal page reads the base it says it reads; its tests start from the real wording; a name and a paragraph's words are set apart by the style.** `Resolver::index()` of the proposal page read the
  knowledge index at the view's tip while its documentation, and the rest of the resolver (the pages, K22), say the
  proposal's base: a source retitled since, or a claim moved to another paragraph, was named as it has become and not
  as the proposal's author saw it. It now reads `knowledge_index_at_base`. What the proposal makes itself (a claim or a
  source it records, which have no row at the base) is named by its own files, which are asked first, as before. The
  rendered property test (`tests/proposals/rendered.rs`) now starts from a link and a status judged on the wording the
  paragraph really has as well as on wordings nobody has, and moves each to it (the page says that wording); its
  first run showed why the real digest has to be the paragraph's with its marker. `<cite>` (a source's name) and `<bdi>`
  (a paragraph's words) have a visible boundary in `site.css`, a box and a dotted line that the style draws and a text
  inside cannot (a title written to read like the end of the line is still one name): the page's own line colour, no
  `content`, no picture, no number. The stylesheet test reads rules for `cite` and `bdi` as it reads those for a claim
  (no colour that singles out), and a new check holds that both have a border (it fails on a missing, `none` or `0`
  border). No other test was loosened. No prikk-dependent test is added.
- **K28 (handoff 005 corrections, third): a reconfirm is judged on the claim as the acceptance leaves it.** The record of
  *re-confirmed* compares every judgement a written claim file carries with the wording of the places **the written file
  names**, read in the pages of the accepted result (a curation proposal writes none, so the tip's), and not with the
  places the tip's own file for the claim named: a reconfirm that judges on a paragraph and takes that paragraph out of the
  claim's places records nothing. A decided community status that names no wording is a judgement that fails. Tests: the
  rule on its own, and a real history in which a reconfirm drops its place and one whose decided status names no wording
  re-confirm nothing while the complete one does. No new prikk-dependent test file; one new prikk-dependent test.
- **K29 (handoff 005 corrections, third): a refusal names the field it is about, and its sentence says what it refuses.**
  Taking a claim or a source away is refused under the field that makes it curation's, not always `community_status`: a
  claim's `community_status`, else its `sources`; a source's `availability`, else its `last_reviewed` (the order the
  changes are read in); a file that cannot be read stays `unreadable`. The submission and the acceptance share the one
  function (`Curated::removal_field`; `removal_refused` is its yes-or-no). The core's sentence for the *status* rule and
  the health list's `health.rule_status` (English, Japanese, glossary) now name the removal of a claim or a source that
  holds any of these and the replacing or removing of a file that cannot be read, as `know.not_curation` already did.
- **K30 (handoff 005 corrections, third): a checked source is no other work after a page edit.** A source that has a review
  day or an availability has been checked by a person, and the check vouches for the work the source names. Changing its
  `identity` (title, author, date) or its `reference` is now curation's, like the check itself: refused in any other
  proposal at submit, at every revision and at acceptance (one function, `Curated::departure`, which `Curated::Source`
  now carries the two for), under the field `identity` or `reference`; a curation proposal may. Adding a source, and
  changing an unchecked source's identity or reference, stay a page edit's; so do a checked source's kind, snapshot and
  `superseded_by`. `know.not_curation` and the status rule's sentences (core, `health.rule_status`; English, Japanese,
  glossary) say it.
- **K25 (handoff 005 corrections, third): a new link is judged on a wording its claim has in the result.** A source link
  that a proposal adds to a claim must name, in `judged_on`, the wording (the digest of the paragraph, marker and all,
  which is what attaching writes) that one of the claim's own paragraphs has in the result of the proposal; otherwise a
  link judged on words nobody had written would read *current* the day a page edit wrote them, with no curation and
  neither page saying so. One rule for every surface, in any proposal (a curation proposal too): the proposal service at
  submit and at every revision (`Invalid::KnowledgeUnjudged`, API reason `knowledge-unjudged`; sentence
  `invalid.knowledge_unjudged`) over the pages as the proposal leaves them (those it writes, moves or takes away, else the
  base's), and the acceptance (`Rule::Judged`, code `judged-on`, field `sources`; `health.rule_judged`) over its tree; both
  call `new_links_unjudged`. A page the proposal writes in the same breath, a claim made with its links and a legitimate
  attach pass; links a claim already has are not asked again. The proposal page's cite line now says *judged on the
  wording it has now* and says instead *judged on a wording the claim does not have in this proposal's result* for a
  draft that holds a link which is not (with `know.not_judged`: it cannot be accepted as it is). New public API:
  `BaseSource::pages_with_id` (a default that reads every page; the read service answers from the title index at the
  base), `check::{new_links_unjudged, unjudged_by, Unjudged}`, `Rule::Judged` (so `Rule::ALL` is 18),
  `Invalid::KnowledgeUnjudged`; `knowledge_verdict` takes the pages. One new prikk-dependent test: the attach, the stale
  link at submit and at acceptance on a real history.
M8 (maintenance corrections, prikk 0.57.0's `block_seals`): the list of who sealed which block is used only where it is whole.
Measured on the published 0.57.0: `block_seals` is **not** filled independently of the other checks. With a block container (or
the ref pointer index) that cannot be read it is empty or short **while every stage is `evaluated`** (the verdict fails on
`item-failure`), a failed `local-tag-trust` or `objects` stage leaves it empty, and only a verdict that fails on publication trust
alone (a retired key) lists every block. A short list with `sees_untrusted_keys: true` would have read as *no late seals*.
New: `Verification::block_seals_are_whole` (every stage `evaluated`, and the verdict holds or fails on publication trust alone;
`is_partial` and the verdict are unchanged). `Writes::sealed_block_signers` refuses a list that is not whole as unavailable
("may be incomplete"; the text, which lists less, is no fallback); a report without the field (0.55.0, 0.56.0) is read in the
text as before. `docs/KEYS.md` says so. Tests: the rule against eleven report shapes, the signer's seven stand-in shapes (both the
refusals and the retired key and an older prikk), and one real-prikk test (a block container made unreadable). One new
prikk-dependent test.

M9 (maintenance corrections, the signer's cost table): the `uncommit` rule re-measured on the published 0.57.0 (tag 149a9e3d) by
the same method (the smallest `RLIMIT_DATA` that works, bisected to 256 KiB over a fresh copy per probe with new mtimes, the
plan and the real take-back alike): 5.5 MiB on 3,000 pages (a 3.2 MiB store), 35 MiB on 20,000 pages (51 MiB), under 256 KiB
for a sealed 64 MiB attachment with a few unrelated bytes queued, 128 MiB (2.0 x S) for a queued 64 MiB file, and **577 MiB (9.0
x S) for a queued edit of a sealed 64 MiB text file** (the same for 8 million short lines as for long ones; an edit of a page
needs no more than a new file). The rule's 5.0 x S did not hold the last (ceiling 480 MiB), so it is **9.0 x S, floor 16 MiB**; the
build before the release had been measured at 5.0 x S for what was taken to be that shape and the published one was not
reproduced there. `BOUND_TO` is the floor and does not move.

M11 (maintenance corrections, format 8): prikk 0.57.0 makes new repositories in format 8 and prikk 0.55.0 and 0.56.0 refuse them on
every command with `error: unsupported format version: 8` (stderr, exit 1, no report; measured, and the same words for any version
number). The driver turns exactly that sentence into a typed outcome, `StorageError::UnsupportedFormat { verb, version }` (read
whole and only after the prefix, a number of at most nine digits: never a substring, so a page named like it is not a mismatch),
and the signer into `SignerError::UnsupportedFormat { version }`. It is an operator's mismatch, **not damage and not a case for
recovery**: an acceptance meets it before anything is committed and ends as *could not run* (never refused, queued or dirty), a
recovery operation as *unavailable*, a verification as *could not be checked* with the last verdict kept, and no wiki is flagged.
A reader is told *could not be read now* and nothing of the cause; the operator's log carries the sentence naming the version
(`unsupported_format_sentence`, one text for the driver and the signer). New: `StorageError::UnsupportedFormat`,
`SignerError::UnsupportedFormat` (public enums gain a variant), `inklkunn_prikk::{unsupported_format_version,
unsupported_format_sentence}`. `prikk_format_version` (the wiki record's column, always empty until now) is filled when the wiki
is created from prikk's own `.prikk/FORMAT` (a short run of digits, else nothing), for information and never read to decide
anything. `SECURITY.md` (operator notes), `docs/RECOVERY.md` (a section on what is not a case for recovery) and the README say that a
wiki made under 0.57.0 is format 8 and an older prikk refuses it. Tests: the sentence against nine near-misses, every read verb
through a stand-in prikk, the signer's classification and the acceptance and recovery mapping, a read, a check and a page (the
reader sees nothing of the version, the log does), and the creation's record against nine markers. No prikk-dependent test.

M10 (maintenance corrections, 0.57.0 measured on the published release): section 8 of `m3-measurements-2026-11.md` repeats every
statement made on the `bfd5b3c9` build on the host's published 0.57.0 (`prikk --version` prints `prikk 0.57.0`; the installed
binary's SHA-256 is recorded as the binary's, not the release asset's, which was not fetched). The whole suite: 2,686 passed, 0
failed on the tree before M8 - M11; 2,697 passed, 0 failed after them, with the host's 0.57.0, with 0.55.0 first on `PATH`, and with
prikk shimmed off `PATH` (299 self-skips). Everything holds, with three corrections to what was said: `block_seals` is **not**
whole when `verify` fails (M8); a path not in NFC is **refused** at `commit`, not rewritten; and the `uncommit` cost rule
needed 9.0 x S (M9). Also measured for the first time: `unlock --yes` refuses a live 0.57 holder and leaves its lock. The notes
file now says which tree and which binary every figure is about.
- **K-T9 (handoff 005, freshness; RFC 005 part 2 D-10, KN-8): a health list *Sources to review*.** A source is listed when a
  person marked it `unavailable`, when no one has recorded a `last_reviewed` for it (*never reviewed*), or when its
  `last_reviewed` is longer ago than `knowledge.review_after`; a row says which, in words, and names the claims that rely on
  it, each linked to its claim page and said with how the source bears on it (*supports, directly*), at most 50 beside a source
  with the whole count kept. Nothing ranks: the rows are in source-id order, and no word, number or colour says how good a
  source is. **Nothing is fetched**: the list reads the derived knowledge index of the tip and a day, and a test holds the file
  free of the network, a process and the system clock. The day comes from the read service's injected clock
  (`ReadService::with_clock`; a test fixes it); the setting is `ReadService::with_review_after_days`, and **a source reviewed
  exactly the setting's days ago is not yet old** (more than, not at least; a day in the future is not old, a day the index cannot read
  is *never reviewed*). `knowledge.review_after` is the operator's, for all wikis, in days: `INKLKUNN_KNOWLEDGE_REVIEW_AFTER_DAYS`
  (default `1096`, three years; 1 to 36,500). The list is the eighth in `-/health`, `-/health/sources-to-review` and the read API's
  `health?list=sources-to-review` (rows: the source id, `reasons`, `last_reviewed`, `claims`, `claims_total`, action
  `check-the-source`; the OpenAPI document and its drift tests follow). No store change. New: `knowledge::freshness`,
  `HealthList::SourcesToReview`, `HealthRows::SourcesToReview`, `ReadService::{with_clock, with_review_after_days,
  review_after_days, sources_to_review}`. Tests: the boundary of the setting, unavailable without a review, never reviewed, the
  claims, the cut, paging by a cursor stamped with the day, both languages, existence neutrality, escaping and the ranking words;
  no prikk-dependent test.

- **K-T10 (handoff 005, a claim's thread; RFC 005 part 2 D-11, KN-7): *Discussion of this claim*, and a store schema 18.** A claim
  has a thread of its own, the *epistemic* discussion of the claim, with the proposal thread's records and rules: service-authoritative
  and append-only (`claim_comments`, store schema 18: one table, its indexes and four triggers that refuse an `UPDATE`, a `DELETE`, a
  replacing `INSERT` and a reply that crosses to another thread; the migration is additive and tested from 17), keyed by the wiki and the
  claim's id (one claim is one claim in every view), each comment with its author, its time, its place in the thread and, for a reply,
  the comment it answers. **A thread never changes a claim**: the service writes one table and reads the knowledge index to see that the
  claim exists, holds no handle to a repository or a claim file, and the claim page says in one sentence that only a proposal people
  accept does (a test shows the repository, the index and the claim's status are what they were after comments, replies and a
  maintainer's word). **Who may comment is who may comment on a proposal**: the `Comment` action (a signed-in account from questioner up;
  an observer, an anonymous visitor and a read-only token may not), the same size, and **one** hourly limit that counts a person's comments
  on proposals and in claim threads together (halved for a new account); a test sets the two services side by side for nine kinds of
  principal. **Who may read is who may read the wiki**; a thread nobody has written in is an empty thread whether or not the claim exists, and a
  wiki the visitor may not read is the page that is not there, for the page and for the post. The claim page shows the thread (comment
  numbers, *In reply to comment N*, escaped text, fifty to a page with *Show the next comments* and *Show the first comments*), and a
  plain form with the session's CSRF token for whoever may comment (a reply opens the same form with the comment it answers); after a
  comment the page that has it opens. Exported with the bundle (XFER-10): `discussions/claims/<claim id>.jsonl`, one line per comment in
  the order written, listed in `SHA256SUMS`, the authors in `users.yaml`, and the manifest then says `discussions: true` with
  `discussions_representation: jsonl` (a wiki with no thread has the bundle it had), valid against wiki-commons' schema.
  Retention and moderation are what a proposal's comments have: none yet (RFC 006). The API is K-T11's; the service methods are ready
  (`ProposalService::{comment_on_claim, claim_thread, may_comment_on_claim, all_claim_comments}`). New: `ClaimThreadStore`
  (`MemoryStore`, `SqliteStore`), `ProposalService::with_claim_threads`, `Quotas::with_claim_threads`, `export::{claim_discussions,
  export_bundle_with}` (`export_bundle` is unchanged), `bundle::with_discussions`, the route `POST /{slug}/-/claim/{id}/discuss`
  (`Comment`). Tests: one trait suite on both stores and the database's own refusals, the service on both stores, the pages through the
  router, the export without prikk (a stand-in repository) and the command's export in the existing prikk test; no new
  prikk-dependent test.

- **M12 (handoff 010 corrections, second round): the stale lock beside an orphan patch is cleared only when a preview can follow.**
  `inklkunn wiki recover` clears the stale lock of an orphan queued patch (M6) only on a prikk that has `uncommit` (0.57.0 and
  later): on 0.55.0 and 0.56.0 there is no preview to read afterwards, so the stop clears nothing, as no other stop does (a note
  says so). Whether the verb exists is asked of prikk as `prikk uncommit` with no patch id, which prikk refuses while it reads its
  arguments, before it takes a lock; it is asked while a stale lock is held and in a plan shown (a read-only mount), and an answer
  that is neither *unknown command* nor a usage error is *could not be read*, which clears nothing. A plan promises *the command that
  does it* only when a run would offer it, that is, when the queue targets the branch the worktree is on; otherwise it says the
  preview is shown and no command is offered, and the word a person typed is answered with the same reason. New:
  `Witnesses::has_uncommit`. Tests: the plan's rows for each answer, no other stop clears a lock, the command promised or not, the
  question answered with a lock held on both sides of 0.57.0, and one real-prikk test on 0.57.0: a held stale lock makes `uncommit
  --plan-only` refuse (PK-47) and the run that clears it reads the preview. One new prikk-dependent test (it prints `skipping: prikk
  0.57.0 or newer not found` otherwise).

- **M14 (handoff 010 corrections, second round): the cleanup-pending step says what it checks.** The signer's comment, the step's
  line in the plan and `docs/RECOVERY.md` say that the queue's *content* is checked, not only its size: `verify` reports
  `PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING` only when the queue holds exactly the patches of the tip block (prikk's answer, ledger
  PK-44), and the step requires a tip block of exactly the one published patch. The size check from the plain text stays. Test: the
  step's line.

- **M16 (handoff 010 corrections, second round): a lone metadata-debris warning is not in the way.** `DoctorReport::others` never
  counts `PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS` (PK-46: harmless, and the next commit replaces the stale metadata). Recovery
  notes it in one line (*prikk's stale ref metadata; the next accepted change clears it*) and goes on, so a wiki whose `seal` was
  killed just after it published recovers and takes writes again, where it used to stop at `doctor-trouble` for good (only the
  service commits, and only after recovery). Beside a pending cleanup or an unfinished view creation the warning is still trouble,
  because the signer's step for those two asks for *exactly one* finding. The `docs/RECOVERY.md` section for it is the one sentence.
  Nothing runs `seal` with nothing queued. Tests: the plan's rows, the doctor reader, and one real-state test on any prikk and one on
  0.57.0 that recover, then show the next acceptance's commit clearing the warning (the kill matrix's rows that ended at
  `doctor-trouble` for it now recover). One new prikk-dependent test on 0.57.0, and the old fail-closed test now recovers.

- **M18 (handoff 010 corrections, second round): the word's fate says what the run did.** The end event of `inklkunn wiki recover
  --discard-queued-patch` is derived from the steps that finished, never from the plan's intent: *taken back* whenever
  `discard-queued` finished, whatever failed after it; *the lock was not cleared: <why>* when `clear-locks` failed; *recovery ended in
  an error before it took the patch back* only when it did end before that. A recovery error that follows steps carries them:
  `RecoveryError::AfterSteps { done, cause }` and `RecoveryError::steps_done()` (new; the other variants are unchanged and the text
  of the new one is the cause's, then `steps already done: …`). Tests, both orders: a trail that refuses its last record after the
  take-back (the error carries `discard-queued`, the queue is empty) and one that refuses before any step; a `clear-locks` that
  fails (no step done, the plan still carries its intent, the sentence does not); the derivation for every outcome. Two new
  prikk-dependent tests, both on 0.57.0.
M13 (handoff 010 corrections, second round): `block_seals` is whole by prikk's rule as well as ours. prikk's reply of 2026-11-14
(PK-39, measured on 0.57.0): the list is whole when the `objects` stage is `evaluated` and `failed_objects` is empty; a damaged Block
is missing from it and named there, and a failure found after the objects stage does not shorten it. `Verification` now reads
`failed_objects`, and `block_seals_are_whole` also requires an `objects` stage that is `evaluated` and a `failed_objects` that is
present and empty (a report without the field is not whole); the existing conditions stay until prikk's reference states the rule.
`docs/KEYS.md` says what prikk says and no longer says that a later failure leaves blocks out. New: `Verification::failed_objects`.
Tests: the rule against five more report shapes (a damaged Block named beside a verdict that fails on publication trust alone or
holds, no field, a field that is not a list, no `objects` stage) and the signer's stand-in shape with every stage evaluated and
`failed_objects` not empty; the stand-ins now carry `failed_objects`, as 0.57.0's report does. No new prikk-dependent test.

M19 (handoff 010 corrections, second round): the preview's line separators. A line of prikk's text shown to a person (the
`uncommit --plan-only` preview) now has U+2028 and U+2029 replaced by `?` as well as the control characters, as a message, a trail field,
a token label, a history summary and a display name already treat them, so one line of prikk's output cannot show as two. The set is the
same everywhere, so it is one definition now, `inklkunn_store::record::is_line_or_control`, used by all of them (the signer's
`message.rs`, the trail's `clean_field`, the token label, `DisplayName`, the history summary and the preview). New: that function.
Tests: the preview with each separator; the test that kept U+2029 no longer lists it among the characters kept. No new prikk-dependent test.

M15 (handoff 010 corrections, second round): an empty lock, the operator's step that keeps working. Recovery stays fail-closed on it
(prikk's reply of 2026-11-14, PK-45: an empty lock names no process, so no lease record proves it ours). `docs/RECOVERY.md`'s step is now
`prikk unlock --lock <that path> --force`, after the checks it already lists (size 0, no prikk or bwrap working in the repository): prikk
0.58.0 refuses `--yes` for it. The section says that `--force` also overrides a holder that appears running, so it is for this one file
only and only after those checks, and no longer says that `--force` is not needed. inklkunn's own stale-lock step keeps `--yes`. The runbook
test now runs exactly that form against a real prikk (measured on 0.55.0 and 0.57.0: it clears the file, asks nothing, and leaves every
other lock) and checks that the runbook says it. No new prikk-dependent test.

M17 (handoff 010 corrections, second round): a format error is classified, never assumed. M11 read every `unsupported format version: N` as
an older prikk meeting a newer repository and said *nothing is damaged*; prikk 0.57.0 itself says it when `.prikk/FORMAT` holds `8`
without its newline (measured), so a damaged marker kept the last *Verified* verdict on a repository no prikk opens. Now one classifier in
`inklkunn-prikk` (`format::classify_format_error`), asked by the driver and the signer with the same conditions (exit 1, no `refusal-v1`
report, prikk's sentence whole, a number of at most nine digits **without a leading zero**: `08` is refused), calls it **a mismatch**
(`StorageError::UnsupportedFormat`, `SignerError::UnsupportedFormat`: not flagged, as before) only when the running prikk's version is
known not to read format N, by one table (`format::first_reader`: format 8 is read from 0.57.0 on); anything else is **a damaged or
unknown format marker** (`StorageError::FormatMarker`, `SignerError::FormatMarker`). The signer asks `prikk --version` (new
`inklkunn_prikk::probe_version`) only when it meets the sentence. A marker error: the check records a *failed* verdict and flags the wiki
(`Verifier::flag_format_markers_in`, set by `serve` and the one-off check of `wiki keys`; the flag is the existing *interrupted* reason and
an existing flag keeps its reason), recovery stops with a new word, `format-marker` (`Stop::FormatMarker`, `Witness::format_marker`: nothing
else of prikk is read), and `docs/RECOVERY.md` has its section (compare `.prikk/FORMAT` with a backup; the section for the mismatch says a
wiki created in format 8 is the ordinary case). No sentence says *nothing is damaged* any more: the mismatch names the number prikk gave and
the first prikk that reads it, the marker sentence names the number prikk gave (never a fixed 8) and says not to take the rest to be
intact. Tests: the classifier table, the driver against every verb (0.55.0, 0.56.0, 0.57.0 and unknown versions, near misses, leading
zeros), the signer's `outcome` with stand-in `--version` binaries, the check (flag, failed verdict, an existing flag kept, no flag store),
the plan, recovery through the real state (a stand-in `format-marker` control: check, stop, a run that changes nothing, then recovered), and
two real-prikk tests that find their binaries themselves (`8` without its newline and `9` on 0.57.0, format 8 on a prikk older than
0.57.0). One new prikk-dependent test counted by `EXPECTED_SKIPS` (recovery), two more that print their own skip line.
- K33 (handoff 005 corrections, fourth round): **every judgement names a wording the result has** (RFC 005 part 2 D-3, *every
  judgement*). K25's rule held for a new link only; it now holds for every `judged_on` a proposal **sets or changes** in a claim file: a
  source link's (new, or an existing link whose `judged_on` moves) and the community status's, in a page edit or in a curation proposal,
  through the form, the API or a raw edit. One function (`check::unjudged_in`, replacing `new_links_unjudged`) is asked at submit, at
  every revision and at acceptance; what a change leaves as the tip had it is left alone (a link judged on an earlier wording says so and
  stays), and the compose path's digests are as they were. **The refusal names the field**: at acceptance `Rule::Judged` with `sources` or
  `community_status` (`Unjudged` now carries `field`, and `source` is `None` for the status); at submit `Invalid::KnowledgeUnjudged` for a
  link and the new `Invalid::KnowledgeStatusUnjudged` (API reason `knowledge-status-unjudged`, catalog `invalid.knowledge_status_unjudged`,
  both languages and the glossary row) for the status; the sentences of `invalid.knowledge_unjudged`, `know.not_judged` and
  `health.rule_judged` say *sets or changes* and name the status. Tests: the rule's cases in the unit suite (left alone, link moved, status
  moved, both, cleared, a claim the tip did not have), the service and the raw file through the acceptance for a changed link and a status
  (both fields named, nothing sealed), the proposal page's note for a status; fixtures of the status and link tests that used a digest of no
  wording now name a wording the claim has. One new prikk-dependent test (the acceptance).
- K35 (handoff 005 corrections, fourth round): **the reconfirm reads the acceptance's tip**. `reconfirmed` takes the tip block the
  acceptance prepared on, as `claim_outcomes` does, and reads the pages of exactly that block from one extract of it
  (`ReadService::page_entries_at_block`, crate-private, under the wiki's build lock): nothing it uses comes through the TTL cache, so a
  write that did not go through this process no longer makes it judge an older wording and record *re-confirmed* (or not) for a wording
  the result does not have. Test: an operator's write behind an acceptor whose read service still holds the older tip, then a reconfirm
  judged on the wording the tip has is recorded as re-confirming. One new prikk-dependent test.
- K38 (handoff 005 corrections, fourth round): **the create paths**. A reconfirm answers *already proposed* (with the link) **before any
  quota**: `create_reconfirm` reads the change's open proposal under the admission lock, so a contributor who presses it right after
  someone else is no longer told the hourly limit is reached. **The curation form's create and submit are one step**, the shape of K26:
  `ProposalService::create_and_submit` checks the proposal as a submission is, then writes it held for review with its submission in one
  store transaction (`ProposalStore::create_held_proposal`, a provided method with the memory and SQLite implementations beside
  `create_held_reconfirm_proposal`); a refusal leaves no draft behind. Tests: on both stores, a press right after another under each
  limit, a sent proposal's records and a refused send; through the form, a send the wiki's hourly limit refuses leaves no draft; no new
- **K39 (handoff 005 corrections, fourth round): the curation form is reachable.** `…/proposals/curate?claim=<id>[&view=]` is the
  only place a community status, a review day or an availability is proposed, and nothing led to it. Now it is linked, **for those who may
  propose** (an account the authorizer lets propose to the wiki) and for nobody else: from **a claim's page** (*Propose a change to its
  status or sources*, in the view the page is read in), from **each claim named in a row of *Sources to review*** (on the claim's own
  line, after its link), and from **every refusal that says a change needs a curation proposal** (the proposal's page, where the note says
  it, and the page-edit form when the submission of a draft that carries such a change is refused): one link to the form of the one claim the
  change touches, or, where it touches several (a claim's file, or the claims that cite a source file it changes; at most five), one link for
  each that names the claim by its whole identifier. The API's refusal (`knowledge-curated`) is a document with an explanation and no
  page, so it carries no link. New: the catalog entries `know.curate_link`, `know.curate_link_of` (both languages, glossary rows),
  `knowledge::curate`, the address `proposals::paths::curate`. Tests through the router: the link on a claim's page, in a row and in a
  view (and that it opens that claim's form), nothing for a reader who may not propose or an anonymous visitor, the proposal page
  with one claim and with two, the refused submission of a draft, Japanese; each fails when the link is taken away or offered to all.
  No prikk-dependent test.

- **K40 (handoff 005 corrections, fourth round): the freshness list's cost, its pages, and a day that has not come.** The knowledge
  index builds the source-to-links, claim-to-links and claim-to-anchors maps **once**, so `claims_citing`, `links_of` and `anchors_of`
  cost what they return (they were a pass over every link or anchor for each source or claim listed: with 2,000 unreviewed sources and
  200,000 links a request did 4 x 10^8 comparisons, and the new test shows it taking seconds before and milliseconds after). The list is
  computed **once for a tip, a day and a setting** and kept with the index (`freshness::sources_to_review_kept`; the first reader of a day
  computes it while the others wait), and the API and the page read slices of it. **The web list pages like the API**: fifty rows
  and a cursor (`?after=`, the API's cursor, stamped with the tip, the day and the setting), with *Showing sources 1 to 50 of 55*, *Show
  the next sources* and *Show the first sources*; a cursor that is not one this service gave out begins the list (as the claim thread
  does). **A `last_reviewed` after today is no longer hidden**: a person cannot have looked on a day that has not come, and a mistyped year
  would have kept the source out of review for years, so it is listed with its own reason, *Recorded as reviewed on {day}, a day that has not
  come* (`LastReview::Ahead`, the code `review-in-future` in the API's `reasons`, the OpenAPI enum, both languages, the glossary). The
  setting stays the operator's, one value for every wiki of the instance until RFC 006's policy as data. New: `ReadService::
  sources_to_review_page`, `SourcesToReviewPage`, `freshness::sources_to_review_kept`, `LastReview::Ahead`, the catalog entries
  `health.sources_future`, `health.sources_showing`, `health.sources_more`, `health.sources_first`. `ReadService::sources_to_review` still
  gives the whole list (from the kept one). Tests: the future day (tomorrow listed, today not, and read as any day when it has come), the
  list kept (the same list for the same day and setting, another for another), the service's pages sharing one list, 2,000 sources
  bounded in work (killed by putting the filters back), the web list in fifty-row pages with the way on and back and a lost cursor, Japanese,
  and the API item with the new reason, checked against the OpenAPI document by the existing shape test. No store change; no
  prikk-dependent test.
- **K32 (handoff 005 corrections, fourth round): a line names every claim and source by its whole identifier, linked to its page.**
  An identifier is written by whoever writes the file, so the shortened form K24 printed (the first four characters, `…`, the last
  four or more) could be copied: a twin source with the same name and an identifier that shares its first and last eight characters
  read on another proposal's page exactly as the real one did. The abbreviation (`proposals/knowledge/names.rs`) and the two-pass render
  that settled it are gone; every claim and source a line names carries its **whole** identifier in `<code>`, which wraps where the line
  is narrow (`overflow-wrap` on `code`). A claim's identifier leads to the claim's page when the wiki has the claim (a claim only the
  proposal makes has no page yet, so no link that would end in *no such claim*); a source has no page of its own, so its identifier
  leads to **its line on the page of the claim the line is about** (`/{slug}/-/claim/{id}#source-{source id}`; the claim page now gives
  each source's line that `id`), and a source named with no claim (recorded, changed, removed, or the one a source is replaced by) is
  the identifier alone. A source that names itself in no way is *A source without a title, author or date*, its identifier following
  like every other (`know.source_nameless` no longer holds the identifier; `know.subject_claim` is now just the identifier). New helper
  `catalog::code_link`; `Subjects` gains `claim_href` and `cited_href`. Tests: a twin source and a twin claim, each with the same
  name or paragraph and an identifier that shares both ends, read differently on a page that names only one of them, in both languages;
  the links on the real page (and the claim page's `id`); a claim only the proposal makes is not linked. No prikk-dependent test.

- **K34 (handoff 005 corrections, fourth round): the proposal page judges against the service's pages.** The web `Resolver`, which
  says whether a link is *judged on the wording it has now*, looked a page id up in the base and ignored what the proposal removes,
  moves or gives another `id:`, where the service (`ProposedPages`) does not: a draft that removed the page, or rewrote its `id:`,
  and added a link judged on its paragraph was shown as sound and was then refused at submit with `knowledge_unjudged`. The resolver
  now reads the proposal's pages through **the core's `ProposedPages`** (removals, renames, a rewritten `id:`; the same reading the
  checks at submit, at every revision and at acceptance use), so the page cannot say what the submission refuses; the new-proposal
  form's lines read the pages of the same proposal (not only its claim and source files). Public: `proposal::files::ProposedPages`
  (`new`, `failure`) is now `pub`; the page's `Place` carries the proposal's renames. Tests: the page and the submission agree on a
  proposal that removes the page and on one that rewrites its `id:` (the page says the link is judged on a wording the result does not
  have; submit answers `KnowledgeUnjudged`), and on the sound control; the old behaviour (the base's pages only) fails it. No
  prikk-dependent test.

- **K36 (handoff 005 corrections, fourth round): the sentences say the rule, the same in both languages.** (1) `know.not_curation`
  says a file that cannot be read is *replaced or removed* (ja: 置き換えるか削除), as the rule and `health.rule_status` always did.
  (2) K30's protected fields are named alike in English and Japanese, here and in the core's `Rule::Status` sentence: the title, author,
  date and reference of a source that was checked (English no longer says *who or what it is*, which suggested the kind is protected;
  it is not). (3) **`superseded_by` set, changed or taken away on a checked source is a curation change**, as its identity and its
  reference are (it points readers at another work): the field is named `superseded_by` in the refusal, at submit, at every revision
  and at acceptance (`Curated::Source` holds it), and the sentences name it (*the source that replaces it*); an unchecked source's is
  still a page edit's. (4) `know.cite` says the claim is *judged on the wording it has in this proposal's result* (it said *now*, which
  reads as the wiki's present wording; the sister line already said *in this proposal's result*). (5) The list of sources to review says
  *Claims that cite it* (it said *rely on it*, which counted claims the source challenges: *1 claim relies on it: Foo (challenges,
  direct)*); the OpenAPI text says the same. (6) The API, its OpenAPI text and the core's doc comments call `knowledge.review_after` the
  **operator's**, one value for every wiki of the instance (RFC 005 part 2 D-10), not the wiki's. The glossary follows each. Tests: the
  field in the refusal for set, changed and cleared on a checked source and not on an unchecked one, on both surfaces; the sentences
  of the page, the note and the core name the same fields and the same actions in both languages; the cite line in both; the OpenAPI
  document. No prikk-dependent test.

- **K37 (handoff 005 corrections, fourth round): a paragraph line names its page.** `know.change_said` and `know.change_unsaid` named a
  paragraph only by its first 80 characters, with no page, so a claim moving between two paragraphs that begin alike read as *said in
  “X…”* and *no longer said in “X…”*, which looks like no change. A paragraph is now named by an excerpt of its words **and the
  page it is on** (“…” on the page Bridge), and **by the block's marker as well when another paragraph of that page begins with the
  same words** (“…” (the paragraph marked k2) on the page Bridge); three new catalog messages (`know.subject_words`,
  `know.subject_paragraph`, `know.subject_paragraph_block`, English and Japanese, with glossary rows), and the two lines now hold the
  paragraph's name whole. The page's title is the one the proposal leaves (a moved page by its new title), else the base's; a page
  whose title cannot be found, or a paragraph that cannot be found (named by its marker), is named as before. `Subjects` gains
  `page_title` and `begins_alike`. Tests: the move between two paragraphs that begin alike names a different paragraph on each line,
  in both languages, on the unit level and through the real page, and two paragraphs that do not begin alike carry no marker.
  No prikk-dependent test.
- **K-T11, interchange (handoff 005; RFC 005 part 2 D-12, XFER-1) and K41 (handoff 005 corrections, fourth round; RFC 005 part 2 D-11,
  *a thread in the bundle*): the bundle declares the knowledge extension, carries a claim's thread where it belongs and says what it
  carries; an inklkunn bundle's `knowledge/` is imported, judged as an acceptance judges it.** *Export.* `knowledge/` is exported as it
  is stored (byte for byte, with the rest of the tip), and the manifest declares the extension that gives it meaning:
  `extensions_used: [{name: inklkunn-knowledge, version: "1", directory: extensions/inklkunn-knowledge}]`, valid against wiki-commons'
  schema (a test with a name-less entry shows the check catches it), written exactly when the bundle carries anything of the knowledge
  layer. **A claim's thread is the extension's data, not a page's discussion** (the review's S-d): XFER-10's `discussions/` is one file per
  *page* with Markdown bodies, so `discussions/claims/<id>.jsonl` and `discussions: true` are gone; the threads are
  `extensions/inklkunn-knowledge/threads/<claim id>.jsonl` (one file per claim, one line per comment in the order written) and the
  manifest's `discussions` stays `false`. **A body is escaped to portable Markdown** (`bundle::markdown_text`): every character that could
  begin a link, an image, HTML, an entity, a list, a quotation, a heading, a table or a directive is escaped, white space at the edges of a
  line is a character reference, and a line break is a hard break, so a reader of the bundle sees the plain text inklkunn showed and
  `[x](https://…)`, `![pixel](https://…)` and `<b>` stay letters (a round trip through the real renderer for thirteen kinds of text, and the
  scanner finds no link, tag, block id, directive or callout in an escaped text). `extensions/inklkunn-knowledge/views.jsonl` is the
  record of each alternative view that was created (name, kind, the view and block it was forked from, who, when); an act that failed or
  was interrupted is not listed. The people who wrote or made a view are in `users.yaml`, everything is in `SHA256SUMS`. An export that
  was not given the service's records (`export_bundle`, used by tests) says so in `fidelity.dropped` rather than look complete; the
  command's export (`wiki export --bundle`) reads them. *Import.* `wiki import-folder` reads `knowledge/claims/` and `knowledge/sources/`
  **only when the folder's manifest declares `inklkunn-knowledge` at the version it reads** (another version, or none, is said by name in
  the report), reads each file with the format's own reader (a file that does not read is refused by rule and field, never by its words;
  a file that is neither a claim nor a source is refused; the keep-file is skipped), takes what the wiki already has into account like a
  page (`--replace-existing`, *unchanged*), and judges the whole set against the wiki's tip as an acceptance judges **a change that is
  not a curation proposal** (the dry run says what the run would refuse). **`SystemActs::run` no longer refuses `knowledge/` for an
  import, deliberately and only for one**: it judges the files under the lease before the signer is asked, so an import sets nothing that
  only a curation proposal sets: a claim that arrives with a community status, a source with a review day or an availability, a link
  judged on wording the claim does not have, a reference or an anchor the result does not have, each refuses the import by file and rule.
  A system change of the other kind still may not write the knowledge layer, and a service that cannot read the wiki does not wave the
  files through. The threads and the views' records under `extensions/` are the exporting service's own and are listed as not imported.
  The summary of the change names the knowledge files it carries. The hold note for an import that adopts history is in `docs/KEYS.md`.
  New: `export::{KnowledgeRecords, ViewCreation, knowledge_records, view_creations}`, `ClaimDiscussion.claim` is a `ClaimId`,
  `Exported::{threads, views, knowledge_files}` (replacing `discussions`), `export_bundle_with` takes the records, `bundle::{markdown_text,
  KNOWLEDGE_EXTENSION, KNOWLEDGE_EXTENSION_VERSION, KNOWLEDGE_EXTENSION_DIR, KNOWLEDGE_THREADS_DIR, KNOWLEDGE_VIEWS_FILE}`,
  `ExportFacts::{knowledge_extension, records_read}`, `import::judge_knowledge`, `ImportPlan::knowledge_count`; removed:
  `bundle::with_discussions`. Not owed for 0.3.0 and recorded: an import that sets a status or a review day from the bundle (it is
  refused; a curation proposal sets them), the threads and the views' records on import, and attaching an existing source. Tests: the
  export through a stand-in repository and the import through the service's own path over the in-memory repository, both in both test
  runs; the command's export in the existing prikk test (updated, not added); no new prikk-dependent test.

- **K-T11, the API (handoff 005; RFC 005 part 2 D-12; ruling 4 of the K3–K14 review): the read API gains a claim, a source, a
  page's provenance and a comparison of two views; the write API gains the curation proposal and the explicit drop; all in the OpenAPI
  document.** *Reads*, each authorized as the pages are (`Read`) and existence-neutral (a wiki that is absent and one the caller may
  not read are one `not-found`, byte for byte, and a claim or a source the wiki does not hold is the same `not-found` as an id that is
  not an id): `GET /{slug}/-/api/v1/claims/{id}` (kind, lifecycle, where it is said and whether the paragraph is there, each source
  with `supports`/`challenges`, how directly, and whether it was judged on the wording the claim has now, its relations, and its
  community status; the deciding proposal is named only to a caller who may read it, and `proposal_unlisted` says one decided it
  and is not among the records), `GET …/sources/{id}` (kind, availability, the day it was last reviewed, what it says of itself as
  written and cut at 300 characters, the claims that cite it, at most 50 and counted; nothing is fetched), `GET …/provenance/{title}`
  (*Why is this here?* as data: each paragraph with the change that last changed it and the one that first wrote it, whether it was
  followed through its `^id` or traced by its text, how far back the history was read; the changes carry what their messages say
  of the people and, **only when the acceptance records seal the proposal as that change and the caller may read it**, the proposal's
  id, summary and the sources given with it) and `GET …/views/compare?a=&b=` (claims and pages where two views differ, bounded, with
  what is left out counted; no verdict; the same view twice is `invalid-parameter`). *Writes*: `POST …/proposals/curation` opens the
  curation proposal from a JSON body (`claim`, `summary`, `submit`, optional `view`, `status`, `links`, `sources`, `confirm`) through
  the very function the curation form uses (`knowledge::compose::curate`), over the claim and its sources **as the base named in
  `If-Match` has them**: a member left out is left as the base has it, a body that changes nothing is `unacceptable`
  (`nothing-to-curate`), a source the claim does not cite is `unknown-source`, a day that is not a day `not-a-day`, a claim the base
  does not hold `not-found`; it is a proposal like any other (held for review, accepted by someone who may, the status it sets names
  it), judged by the same rules at submit and at acceptance, and a status is still set by nothing else. **The explicit drop**: a page
  proposal of the write API (`POST …/proposals`, a draft, a revision) that leaves out a paragraph a claim is said in, or removes a
  page that has one, is refused (`claim-paragraph-removed`, naming the marker and how the paragraph begins) unless the body names its
  marker in the new `drops`; a name in `drops` that is not such a paragraph is refused too (`drop-not-removed`), so the flag stands
  for nothing else; a named paragraph's claims are written without that expression, in the same proposal, as the form writes them
  (the claim stays, said nowhere, for a reviewer to decide about). The OpenAPI document describes all five endpoints, the
  `knowledge` tag, the schemas (their enumerations are read from the format's own words) and `drops`; the document is built from the
  route table as before, drift is still tested both ways, and the shape test holds every real answer of the new endpoints to its
  schema and finds every declared member in some answer. Two choices to know: the provenance endpoint is `provenance/{title}`
  and not `pages/{title}/provenance`, because `pages/{*title}` takes the rest of the path (a title may hold `/`; `history/{title}`
  is the same), and the curation endpoint is `proposals/curation`, because the route table's rule is that a write under the API is
  under `proposals`. New: `Sent.drops` (internal), `ProposalService::{claim_thread_place, claim_thread_last_page}`, `ClaimThreadStore::
  claim_comment_at` (both stores), `proposals::curate::{Loaded::cited, load_with}`, `proposals::claims::mistake_text` is `pub(crate)`,
  catalog `api.claim_lost`, `api.drop_unused`. Tests: the read endpoints and the shape test in `tests/api/knowledge.rs` and `shapes.rs`,
  the writes in `tests/api/write/knowledge.rs`, the existence-neutrality sweep in `main.rs`, all without prikk; no new prikk-dependent test.

- **K42 (handoff 005 corrections, fourth round): a claim's thread, the small points.** (1) After a post the page that has the
  comment is found with **two lookups**, however long the thread is: the thread's count and the comment the last page follows
  (`ProposalService::claim_thread_last_page`, `ClaimThreadStore::claim_comment_at`, one lookup by the thread's key on both stores),
  not a walk of every page (`last_page` made a count, a page query and an authorization per page). (2) `ClaimDiscussion.claim` is a
  `ClaimId`, so the bundle's path is built only from a checked id (K41); a record under an id that is not one is an error of the export,
  never a path. (3) *In reply to comment N* **links to that comment on its own page**: within the page by the page's address and the
  comment, on an earlier page by that page's address (the comment its page follows, by two lookups per place, at most one reply page's
  worth) and the comment (`claim_thread.in_reply_to_link`, `claim_thread.comment_label`, both languages; the plain sentence stays
  where no place can be found). (4) V18's comment says one index of its own beside the UNIQUE key's. Tests: the count of lookups and the
  place on every length of thread and page size (both stores through the service), the store's suite for the new lookup on both
  stores, the claim page through the router for a thread of two pages in both languages (a reply on the first page, a reply on the
  second to the first page's comment).
- **K53 (handoff 005 corrections, fifth round; RFC 005 part 2 D-11 amended): a thread's body in the bundle is a fenced text block.** The
  reviewer's probe showed that escaping Markdown construct by construct cannot be shown complete against every reader (an extended
  autolink, a mail address, a lone carriage return, a line of only no-break spaces, `$…$`, `%%`). `bundle::markdown_text` now carries
  each body as a fenced code block with the info string `text`, fenced with **one more backtick than the longest run of backticks
  in the body** (never fewer than three), line endings normalised to LF first and **nothing else changed**; every CommonMark and GFM
  reader shows exactly the text and renders no construct inside it. The construct-by-construct escaping is gone. A bundle exported
  before this change carries the escaped form and is not rewritten. Tests read the output through `pulldown-cmark` itself with every
  extension on (a dev-dependency of the core crate; already in the lock and the workspace manifest, no new crate), apart from
  inklkunn's renderer: the reviewer's cases and the old thirteen, a body full of backticks and fence-like lines, and every text of up
  to five characters from an awkward alphabet round-trip through the fence.
- **K54, V-e to V-g (handoff 005 corrections, fifth round): the small points of the K-T11 review.** (V-e) A drop of a removed paragraph
  **names its page as well as its block**: `drops` in the write API is a list of `{path, marker}` (it was bare `^id`s, so one name
  approved the removal on every page of a multi-page proposal); both refusals (`claim-paragraph-removed`, `drop-not-removed`) name the
  page; `api.claim_lost` says *claims are said there* (it said *has sources attached*); the doc comment says the tip's index;
  `drop-not-removed` is mutation-checked; OpenAPI gains `ProposalDrop`. (V-f) The provenance reply reads the knowledge index **at the
  tip the page was read at**, so its `claims` and its `tip` cannot come from two tips. (V-g) (1) The curation endpoint's doc says
  `POST …/proposals/curation`. (2, 3) The import lists a top-level `extensions/` as the data of the extensions the exporting service
  used, in the directory its manifest names, none of it read (it said *the service's own records* for any bundle), and the import's
  documentation says the manifest's `directory:` is not read. (4) A float, an empty or a missing version of the extension in a
  manifest is shown as written (`1.5`, `(empty)`, `(none)`), not as `(none)`. (5) `compare_views` lists pages **in path order**, as
  documented (decision 5), before the bound cuts. Tests: each of these; the two-page proposal for V-e.

- **M20, M24 (handoff 010 corrections, third round): every damaged marker is a marker error; `failed_objects` is read leniently.**
  prikk calls a marker it cannot read as a number an *integrity error*, not `unsupported format version`: measured on 0.55.0 and
  0.57.0 with `8\r\n`, ` 8\n`, `x\n`, an empty file (and quotes, backslashes, non-UTF-8 bytes, a 20-digit number, a 300-byte line)
  the stderr, exit 1, is `integrity error: the repository format marker .prikk/FORMAT holds "<text>", which is not a format number this
  version reads (it reads formats 6 and 7)` (`6, 7 and 8` on 0.57.0), `<text>` being the first line in Rust's `Debug` escapes. That
  became *Refused*, then *could not be checked*: the verdict stayed *Verified*, nothing was flagged, and recovery blamed a witness. The
  classifier (`classify_format_error`, the driver's and the signer's one) now also matches that sentence, whole (the escapes `Debug`
  writes, no bare quote, the list of formats as numbers; never a substring), under the same conditions (exit 1, no `refusal-v1`
  report), and calls it a damaged marker on **every** prikk: `FormatError::Marker`, `StorageError::FormatMarker` and
  `SignerError::FormatMarker` carry `Option<u64>` now (`None`: prikk named no number; the text of the marker is never kept), with
  `unreadable_format_marker`, `unreadable_marker_sentence` and `marker_sentence` beside the existing sentences, and the recovery
  witness's `format_marker` is `Option<Option<u64>>`. The check flags the wiki and recovery stops at `format-marker` for these markers
  too. **The flag's reason:** the store's reason for a flag whose act is not known is `interrupted`, fixed by the schema (a reason
  of its own would be a schema change), so the plan's line now says *interrupted: the reason the store gives a flag whose act is not
  known, which is also what a check records for a damaged format marker* when the plan stops at the marker, and the runbook says no
  act of the service is unfinished because of it. **`docs/RECOVERY.md` and `SECURITY.md`** say that only a check flags the wiki, and
  when a check runs (the verify button, at most once a minute; after an accepted change is sealed; after a key retirement ends), and
  that until then readers see *could not be read now* while the badge shows the last verdict. **M24:** `Verification.failed_objects`
  is read leniently: a value that is not a list (`null`, a string, a number, a boolean, an object) is `None`, so the list is not whole
  and the rest of the report (verdict, stages) is still read, instead of failing the whole `verify` report. Tests: the classifier
  on the measured sentences and their escapes, and on every near miss, in `format/tests.rs`; the driver on every verb's class and on
  `failed_objects`; the driver and the signer against real 0.55.0 and 0.57.0 repositories with the four markers
  (`inklkunn-signer/tests/format_marker.rs`); the check, the flag, the plan's lines and recovery's stop and its finish after the marker
  is put back, on real 0.55.0 and 0.57.0 (`inklkunn-core/tests/recovery.rs`); the plan's two lines. **Four new prikk-dependent tests**
  (two in the signer's `format_marker.rs`, two in core's `recovery.rs`, each printing its skip line when its prikk is absent).
- **K49 (handoff 005 corrections, fifth round): a future day, in any timezone.** *A day that has not come* is a day after the
  current date in the earliest timezone, UTC+14 (`freshness::day_has_not_come`, `EARLIEST_ZONE_SECS`, `ReadService::day_has_not_come`
  by the service's clock), so a reviewer in Japan or Kiritimati who records their own today is no longer told it has not come; the list
  of *Sources to review* classifies `review-in-future` by the same rule, and the list kept with an index is keyed by the UTC day and
  that date. The curation form and `POST …/proposals/curation` refuse such a day **at its field** before a proposal exists: the form
  says it as a problem naming the source and the day (`curate.day_not_come`, both languages), the API as `422 unacceptable`
  with `reason: day-not-come`, `member: sources[i].reviewed` and `source`; a day the base already has is not a new record and is left
  as it is. Tests: the boundary at 09:59:59 and 10:00:00 UTC, the kept list across it, the list's reason, the form and the API for a
  day ahead, the date in UTC+14 itself, and a day already recorded; the tests that sent a 2026 day through the form now send a
  2023 one (the web tests' clock is 2023-11-14). A test that sends a `reviewed` day through the form or the API must use a day on or
  before 2023-11-15. No new prikk-dependent test.

- **K50 (handoff 005 corrections, fifth round): the list's cursor survives other edits.** The cursor of *Sources to review* (the page
  and `GET …/health/sources-to-review`) is `s1` and the last source id shown, not an offset stamped with the tip and the day: the
  list continues **after that id** in the list's order (`Position::Source`), so an accepted edit elsewhere, a new day or a changed
  setting no longer sends the reader back to row 1. A cursor past the last source is an empty page and the page says *No more
  sources.* (`health.sources_no_more`, both languages) with the way back to the first, instead of *Showing sources 56 to 55 of 55*;
  the places shown (`Showing sources 51 to 55 of 55`) are where the id stands in the list as it is now. A cursor of another list,
  or one that is not an id, is still `invalid-cursor` (the page starts the list). **K54 U-i point 3:** the count that tells two claims
  said on one page apart (`Home`, `Home (2)`, …) continues across pages: `SourcesToReviewPage.whole` carries the whole list and a page
  names the claims of the rows before it first. New: `Cursor` tag `s1` (opaque), `SourcesToReviewPage.whole`. Tests: the walk across
  tips and days, a cursor past the end and exactly at the end, forged cursors, the page through the router in both languages, and
  the numbering on the second page. No new prikk-dependent test.

- **K43, K46, K48 and K54's U-i and U-j (handoff 005 corrections, fifth round): the proposal page and the claim page's lines.**
  (K43) The claim page's source lines and *Sources to review* carry each source's **whole identifier in `<code>`**, always (it was told
  only of a source that named itself in no way), as the proposal page's lines do; *Sources to review* names each claim by its page and
  its whole identifier (`health.sources_claim_id`, `[claim <code>…</code>]`). A twin source (the same title, author, date and
  reference) now gives two lines that differ, on both surfaces, in both languages; the test that said the claim page shows no
  identifier is turned around. `source_name` returns the sentences as `Rich`; the claim page's line is `Rich` (so a source's text is
  escaped by the catalog's escaper: `&lt;`, not `&#60;`). (K46) The page-edit and revise form passes the edit's renames to the
  reading of the pages (`Place { renames: &sub.renames }`), so a proposal that renames and edits a page has the lines its page and the
  submission give. (K48) A claim is linked from a proposal's page only when **the view's tip** has it, and a source's `#source-…`
  fragment only when that claim's page at the tip lists the source (a link the proposal is only adding links the claim, without the
  fragment); the tip's index is read once per page (`Resolver::tip_index`). (U-i) The curation link on a proposal's page or a refusal
  **names its claim, one claim too** (*Propose a change to the status or sources of the claim `<code>id</code>`*), because the page is
  not the claim's; `link_of` returns markup; beyond five claims the page says **how many more** (`know.curate_more`, singular and
  plural, both languages) instead of cutting in silence: `knowledge::curate::Offers { links, more }` replaces the list of links on
  the proposal's page, the form's problem list and the refusal notice (`wiki::notice_offering`, `proposals::refused_offering`). (U-j)
  `begins_alike` compares a paragraph with the others of **the base's page and the result's together**, so a paragraph removed and
  retyped under a new marker with the same opening reads as two lines with their markers. Not here: the numbering of claims across
  pages (K3). Tests: `tests/knowledge_pages/main.rs` and `freshness.rs` (the twins, both surfaces, en and ja), `tests/proposals/claims.rs`
  (the rename revise, the retyped paragraph), `rendered.rs` (the links), `curate_link.rs` (the named link, the count of more); all
  without prikk; no new prikk-dependent test.

- **M21 (handoff 010 corrections, third round): the plan promises only what the run will do.** `recover --plan` now asks prikk
  whether it has `uncommit` (the question with no patch id, which takes no lock and is safe in a plan, M12), in a plan as in a run. On
  a prikk without the verb the plan says so and the word is *not used*, where it used to promise a take-back the run then refused
  (0.55.0). `InARun`, the offer that promises the take-back, is now said only for a prikk that has the verb and a wiki with no lock
  held; with a stale lock held the plan says what a run does, *a run clears it and stops with the preview, and the next run takes the
  patch back* (the library says it whatever offer it is given: `build_with` turns `InARun` with a lock held into `AfterLocks`). No
  new public name. Tests, each comparing the plan's sentence with what the run did: the floor with and without a lock and 0.57.0
  without one (`a_plan_promises_what_the_run_does_...`, the plan's `discard_unused` equals the run's on the floor, the take-back
  happens when promised), and 0.57.0 with a stale lock (clear-locks done, the patch still queued, the lock gone); the plan's unit
  rows. Two new prikk-dependent tests: one counted by `skipping: prikk not on PATH`, one by `skipping: prikk 0.57.0 or newer not
  found`.

- **M22 (handoff 010 corrections, third round): the sentences are true.** (1) A `RecoveryError::AfterSteps` over an audit failure no
  longer says *nothing was done* beside *steps already done: …*; the bare audit error still says it. (2) The `clear-locks` step's
  reason is a whole sentence of what happened: *the lock was not cleared: <why>* only when the clear itself failed; *<n> lock(s)
  cleared, but the locks could not be listed again to check: <why>* when the re-listing failed; *<n> lock(s) cleared, but still held:
  <kind> (recorded pid <pid>), …* naming the locks that are (their kind and recorded process, as the plan names them, never a path of
  the repository); the word's end event prints it as it stands. (3) `is_line_or_control` is the definition of one line also for the
  summary of a block somebody else made and for a rollback's `fit` (U+2028 and U+2029 no longer pass); its doc names them. Tests assert
  the whole sentences: the error text both ways, the three reasons against the real `unlock` (a stand-in that fails the listing after a
  clear, and one that puts the lock back), the end event for each, and U+2028/U+2029 in both summaries. One new prikk-dependent test
  (0.57.0).

- **M23 (handoff 010 corrections, third round): debris is never in the way, in the signer too.** The signer's two steps that ask for
  *exactly this one finding* (`DoctorReport::is_only_cleanup_pending` for the cleanup-pending step, `only_ref_lead` for the
  view-creation step) read the report through the same rule as `others()` for the metadata-debris warning (an acknowledged damage still
  counts there: a step does not go on over it). The plan's stop at `doctor-trouble` for a debris warning beside a pending cleanup or an
  unfinished view creation is gone, so `docs/RECOVERY.md`'s *it is never a stop* is true. Tests: the doctor reader and the plan's rows;
  on the real state, a `seal` killed after it published (the debris, recovered and left) followed by a view's creation killed between
  its two writes (both findings in the real `doctor`; the plan and the signer's step go on and the view is *created*); a real pending
  cleanup with the debris warning as prikk prints it (the two cannot be made in one repository: the debris needs an empty queue and the
  cleanup a queue equal to the tip's patches), whose step finishes. Two new prikk-dependent tests (counted by `skipping: prikk not on
  PATH`).

- **K52 (handoff 005 corrections, fifth round): an import is judged as the service, not as a proposer.** An import's knowledge
  judgement (`import::judge_knowledge`, and the service's own judgement under the lease, `SystemActs`) applied the rule that keeps a
  *proposer* off the page keys only the service writes (`kind`, `visibility`, `system`), so a bundle with claims and a page that is a
  `kind: redirect` was refused whole ("the change also changes a page key that only the service writes"), though the same pages import
  without knowledge files: the import is the service writing, and its page rules are the import plan's own. `check::Written` gains
  `by_service`; for an import the owned-key rule is not applied and every knowledge rule is (references, anchors, a decided status, a
  review day, an availability, a link's judgement, the unreadable file), and an acceptance (`by_service: false`) is judged as before.
  Tests: the reviewer's fixture (a redirect page with claims and a source) through the dry run and the run at the service's own path,
  and the same bundle with a decided status still refused by the claim's file; mutation-checked (the rule applied again fails the
  first). No prikk-dependent test is added.

- **K51 (handoff 005 corrections, fifth round): one extract cannot remove another's, and a vanished extract is an error.** The read
  path's extract (`ReadService::with_tree`, which every index build, every acceptance's `check_change` and now `wiki import-folder`
  go through) was named `index-<pid>-<n>` and swept **every** `index-*` directory in the wiki's scratch directory first, on the
  assumption that the build lock made one build per wiki; that lock is in the process, and the command line builds a read service of
  its own, so a second process (an import beside a running server, a dry run, which takes no lease) removed the other's tree in the
  middle of its work, and a missing `pages/` or `knowledge/` read as an empty wiki (so an import could be judged against an empty
  tip and overwrite an accepted status with *undecided*). Now each extract is named for the process that made it, `index-<pid>-<start
  time>-<n>` (the pid and start time as the lease records name a holder; the count is the process's, so two services in one process
  choose different names), and the sweep (`read/scratch.rs`) removes only the directories of processes that are **gone**: no
  `/proc/<pid>`, or another start time than the name records (a pid given to another process since); never on a guess (no `/proc`,
  a name of another shape) and never a live process's, this one's included. The earlier build's `index-<pid>-<n>` leftovers are swept
  by their pid alone. `with_tree` checks that the extract's root is still there after the work: a root that has gone is
  `could not be read now` (`Cause::Scratch`), never an empty tree. `lease::start_time_of(pid)` is the one reader of a process's start
  time (the lease's own `start_time` uses it). Tests: the sweep on a gone pid, the earlier name, this process's, a name that is no
  extract's; another live process's extract (the init process's) stays, a reused pid keeps nothing; two read services on one
  layout, each extracting while the other builds in the middle of its work (neither is judged on an empty tree, each removes its own);
  a root that vanished under the work. Mutation-checked: a sweep that removes every `index-*` fails the first three, a `with_tree`
  without the check fails the last. No prikk-dependent test is added.

- **K54, V-d (handoff 005 corrections, fifth round): the import judges with the operator's read limits.** `wiki import-folder` built
  its read service (the one that extracts the tip to judge an import's knowledge files, dry run and run alike) with
  `ReadConfig::default()`, so an import could pass or fail where the server, under the operator's `INKLKUNN_INDEX_MAX_MIB`,
  `INKLKUNN_INDEX_MAX_FILES` and `INKLKUNN_PAGE_MAX_KIB`, would not. The read settings now have one reading, `ReadSettings::load`
  (which needs no origin, as `serve`'s `WebSettings::load` calls it too), and one translation, `ReadSettings::read_config`, which
  `serve` and the import both use; the command reads them from the environment before anything is opened (a value that is not a
  number stops it by name; `--config FILE` is `serve`'s, as for the other settings of the administrative commands). `admin::execute`
  takes the environment for it. Tests: the settings without origins and their translation (`config/tests.rs`), and the command
  itself against a wiki on prikk: a dry run of a bundle with a source is clean under the defaults and "the knowledge files could not
  be judged" with `INKLKUNN_INDEX_MAX_FILES=1` (mutation-checked: the default config back in the import fails it). One prikk-dependent
  test is added.

- **M25 (handoff 010 corrections, third round): CI runs the tests that need prikk 0.57.0.** `ci.yml`'s build job and `release.yml`'s gates job
  install the prikk **0.57.0** release asset as well as the floor, checked against the checksum recorded in the workflow
  (`PRIKK_TEST_SHA256_X86_64`, the architect's measurement of the asset against its `.sha256`, `4e621147…`), into a directory of its own
  that comes **after** the floor on `PATH` (its step is the earlier one, because each `$GITHUB_PATH` entry is prepended), so the floor stays
  the prikk every other test uses; a step after both asserts the order, the floor first and the test-only prikk second. The with-prikk run is
  now `cargo test … -- --nocapture` with its output kept, and **fails if either `skipping: prikk 0.57.0 or newer not found` or
  `skipping: no prikk older than 0.57.0` appears** (a passing test's skip line was never printed, so nothing counted those before). The
  shimmed run removes both directories, and `EXPECTED_SKIPS` counts what it counts today (307). The second pin is **test-only, never a
  floor**: it is not `PRIKK_VERSION`, not in the Dockerfile, not the driver's `MIN_PRIKK_VERSION`. `floor-check` holds the version and the
  checksum equal in the two workflows, newer than the floor and at least 0.57.0, kept out of the floor's rules and out of the image, and
  `test_prikk_shape_violations` holds the shape of every use (the order, the checksum check, `--nocapture`, both skip lines failing the run,
  both directories removed in the shimmed run), each with a planted failure. The workflows cannot be run here: they were parsed (every job
  and step), every `run:` script was checked with `bash -n`, the new shell steps were run on a copy of the 0.57.0 asset, and the pin-check
  and floor-check tests were mutated against the real files. No prikk-dependent test is added or removed.

- **M26 (handoff 010 corrections, third round): no test fails because the machine is busy.** The lock test
  (`the_in_process_turn_is_given_up_only_after_the_file_lock_is_released`) runs **in a process of its own**, where nothing forks, and its waiter
  takes the lock with no grace at all (the product's 250 ms would hide the 40 ms gap the test widens on purpose); what it asserts is
  unchanged. The Argon2 test asserts the default costs (`64 MiB, 3 passes, 1 lane`) and keeps only a lower bound (no load breaks it) and an
  upper bound of 60 s (the unoptimized build takes about 1.5 s here; the slowest supported runner is taken as 10x that); it is renamed
  `…_is_neither_free_nor_unbearable`, since it never took *a fraction of a second* in a debug build. K40's two bounds are **counts of work**: the
  index counts, in test builds only, its lookups of a source's claims and its reads of the whole rows, and the list of 2,000 sources must make
  2,000 lookups and no whole read, a second ask none and the same allocation. The hostile hash is asserted refused by `is_verifiable` (the one
  check `verify` makes first) and no longer timed. Tests that waited for a lease and then timed how soon a refusal came (`NotAllowed` against
  `Busy` already says it), the follow-up queue's *asking never waits* (a held job that cannot finish makes any wait a hang), the endless
  body's *the cap, not the deadline* (the error's kind says it) and the tip, hint and cache holds of 20 to 40 ms (a hold of an hour and a hold
  of nothing, or a set read back in a repeated try) are changed; the child that outlives its deadline sleeps two minutes against a bound of
  one, `try_acquire` is judged against a wait of a minute and a bound of half of it, the signer's *busy is an answer* against the holder's
  minute and half of it, and the export that must wait for the server's signing call is compared with the stand-in's own `inside-seal`
  marker instead of a fixed pause. The report lists every other wall-clock assertion and why it is safe. No prikk-dependent test added or
  removed.

- **M27 (handoff 010 corrections, third round): the checkout builds with the compiler CI pins.** `rust-toolchain.toml` names exactly
  `1.99.1` with the components CI installs (`rustfmt`, `clippy`) and the minimal profile, so a plain `cargo` in a checkout is the pinned
  compiler's, and its clippy the one CI runs (the first commit of M27, `1808d1c`, was the one line the pinned clippy refused). **A toolchain
  file beats `rustup default`**, so the `msrv` job now names its compiler on every command (`cargo +1.89.0 check …`, `rustc +1.89.0
  --version`) and keeps its explicit installation; no other job installs a compiler other than the pin. `pin-check` holds the file's channel
  equal to the compiler every workflow installs and to `release.yml`'s `RUST_TOOLCHAIN`, its components equal to what CI installs, every
  `rustup default` equal to the pin or the declared minimum, and every `cargo` or `rustc` of a job that installs the minimum naming it, each
  with a planted failure. The Dockerfile names no toolchain (its builder compiles nothing: the release binaries are prebuilt); the
  measurement tool and `tools/spikes/lock-inventory.py` use a plain `cargo` and now get the pin.

- **K44 (handoff 005 corrections, fifth round): curation can make every change only curation may.** The one `Curation` in `compose`
  gains **removing a link** (`removed`: the sources a claim no longer cites; the source's own file stays and other claims keep their
  links) and, **on a checked source** (it has a review day or an availability), **who and what it is** (title, author, date), **where it
  is found** (reference) and **which source replaces it** (`SourceEdit::work`, a `Work`; `None` leaves them). A link is changed or
  removed, not both (`Mistake::RemovedAndChanged`); the texts are cleaned and bounded as a new source's are (a source still names a
  work, a web address is one); the source that replaces another is a source the wiki has, as the base has it, and not itself
  (`UnknownSuccessor`, `ReplacedByItself`); what an unchecked source is stays the page edit's (`NotChecked`). The form shows each
  link's box (*The claim no longer cites this source*) and, for a checked source, its fields, line by line before it is sent like the
  rest; the write API takes `{"source", "remove": true}` in `links` and `title`, `author`, `date`, `reference` (`{type, value}`),
  `superseded_by` in `sources` (a member left out is left as the base has it; `reviewed` and `availability` are still required), with
  the stable reasons `removed-and-changed`, `not-checked`, `replaced-by-itself` and `unknown-successor`; the OpenAPI schemas say so.
  Acceptance judges them as it judged every curation (no new rule: a curation proposal may change what only curation may, and the
  service's submit and the proposal page ask the same functions). **K39's link is offered only for a refusal the form can then make**
  (`Refusal::curation_form_can_make`; `Refusal.removes` is new): the removal of a claim or a source file, and the replacement of a file
  that cannot be read, are a reviewer's, so for those the page and the refused send add *Removing a claim or a source file, or
  replacing a file that cannot be read, is decided by a reviewer: the curation form does not offer it.* (`know.not_by_form`) and
  lead nowhere. New: `compose::{Work, is_checked}`, `Curation::removed`, `SourceEdit::work`, four `Mistake` variants, nine catalog
  entries with glossary rows (both languages), `proposals::refused_noting`. Tests: the core's `curate` for every case, the whole path on
  a real history (a link let go and a checked source corrected in one proposal; no page proposal does either), the form (its boxes
  and fields, the lines, every refusal on the form with the text still in the fields), the write API, and, for each newly reachable
  change, the refusal's link followed to the form and the form's file equal to the file the refused proposal carried.

- **K45 (handoff 005 corrections, fifth round): every judgement, every way.** One function (`check::unjudged_in`, asked at acceptance,
  at submit and at every revision, and by the proposal page) now asks, of every judgement a proposal **sets or changes**: a link is
  *changed* when it is new or its relation, its bearing or its `judged_on` differs from the tip's, the community status when its value
  or its `judged_on` does. A judgement changed names a wording the claim has in the result **even when its digest is the one the tip
  had** (the wording may be gone), and **a decided status must name one**: a status set to anything but *not decided* with no
  `judged_on` is refused like one that names words nobody wrote (a raw or API curation that keeps `contested` and drops `judged_on`,
  or sets `accepted` with none). What a change leaves as the tip had it is still not asked. The `cleared` test is turned around.
  Tests: the function for each way (relation, bearing, value, cleared, bare, new), the acceptance on a real history, the reconfirm
  with a decided status that names no wording; fixtures that decided a status with no `judged_on` now give one.

- **K47 (handoff 005 corrections, fifth round): the API's curation is one step.** `POST …/proposals/curation` with `submit: true` makes
  and sends in one step (`create_and_submit`, as the form does since K38): a refused send leaves nothing, not a draft that counts
  against the caller, so the `draft` member a refusal used to carry is gone. Test: the wiki's hourly limit refuses the second, and the
  author's own proposals, drafts included, are only the one that was sent.

- **K54 U-l (handoff 005 corrections, fifth round): the reconfirm reads the pages from the index.** The acceptance of a reconfirm
  curation proposal asks the title index of exactly the state it prepared on (`title_index_at_base`, with the block's own state from
  the same read of the log, `shared::tip_pair`) instead of extracting the whole tree under the wiki's build lock; the index is kept
  in memory and in the derived store and built from one extract only when absent. The block is still the one named, never the read
  service's held tip (K35's test passes unchanged). `ReadService::page_entries_at_block` goes. Test: with the index held, the
  acceptance asks for one extract (the knowledge check's) and not two.

- **K56 (handoff 005 corrections, sixth round): one owned-key rule.** The knowledge check reads `proposal::files::{front_keys,
  changed_owned_keys}`, the proposal service's own function with ruling D8's redirect exemption, instead of a comparison of its own:
  a proposer's page that becomes (or is) a `kind: redirect`, written beside claim and source files, passes acceptance as it passed
  submit, where it used to be refused as `Owned`, pointing at a key anyone may set. Any other owned key beside it is still refused.
  Test: a contributor's redirect page (new, and an existing page turned into one) plus a claim and a source, through submit and
  acceptance; an owned key beside the redirect refused at submit, and for an administrator at acceptance.

- **K62 (handoff 005 corrections, sixth round): say what is not offered.** `know.not_by_form` (under the refusal of a send, of a late
  send, and on a proposal's page) no longer sends anyone to "a reviewer" who cannot act, and names no form: *Removing a claim or a
  source file, or replacing a file that cannot be read, is not offered in this version.* (ja: このバージョンでは提供されていません.) The
  glossary row, the comments that said a reviewer's, and the operator notes (`docs/KEYS.md`, a bundle's knowledge) say the same,
  following RFC 005 part 2, *what is not offered in 0.3.0*. The sentences that describe the validator's rule (`know.not_curation`,
  `health.rule_status`, `Rule::Status`) are unchanged. Test: both languages' sentence ends as said and holds none of the words
  reviewer, form, curation, proposal; the proposal page and the refused send assert the new sentence.

- **K63 (handoff 005 corrections, sixth round): the numbering costs nothing per page.** The count that tells claims said on one page
  title apart (`Home`, `Home (2)`, …) is made once for the list and kept in its memo, with the list, for a tip, a day and a setting
  (`freshness::ClaimNumbers`, `sources_to_review_numbered`; `SourcesToReviewPage::numbers` replaces `whole`): a page reads a claim's
  number from it and no longer re-walks every row before its offset (`health.rs` `claim_said`), so a page costs what it shows, and a
  claim has the number of the list it belongs to wherever the walk meets it. `freshness::claim_title` is the one place a claim's
  page title is found. Tests: the numbering of a list with one claim cited twice and the numbering kept (one `Arc` for every page of a
  walk, a new one on the next day); a claim cited on a later page is named as the list numbers it.

- **K64 (handoff 005 corrections, sixth round): small points.** A comment on a claim is stored trimmed, so a body never ends in a line
  feed (the bundle's fenced text block would show a blank line more); a test sends bodies ending in `\n`, `\r\n`, tabs and other white
  space and asserts none is stored with it. A comment that holds U+0000 is refused (`Invalid::CommentNul`, the API's reason
  `comment-nul`, `invalid.comment_nul` in both languages with its glossary row): every Markdown reader reads it as U+FFFD, so a bundle
  could not carry it as written; `bundle::markdown_text` writes it as U+FFFD explicitly and says so, for a body from any other
  source. The exhaustive alphabet of the fence test gains `\t` and `\0` (177,156 texts). `docs/dependency-policy.md` gets the ledger
  row of `pulldown-cmark` as a dev-dependency of `inklkunn-core` (the owner's decision 4: 210 → 210, deny and audit ok, test-only).
- **M28 (handoff 010 corrections, fourth round): CI takes a patch back on 0.57.0.** The tests whose subject needs a 0.57.0 verb (the
  take-back and its worktree restore, the person's confirmation, the stale-lock preview, the kill matrix's take-back row) used to take
  the first prikk on `PATH` and branch on its version, so in CI (the floor first) they ran only their *no verb* branch and printed no
  line the guard looks for. Each is now two tests: the 0.57.0 subject runs on the first prikk 0.57.0 or newer on `PATH`
  (`World::new_057`, `fixture_057`) and prints `skipping: prikk 0.57.0 or newer not found` when there is none; the floor's *no verb*
  answer is a test of its own on the first prikk on `PATH` (`World::new_floor`, `fixture_floor`), which prints
  `skipping: no prikk older than 0.57.0 (and at the floor) found` when that one has the verb (CI fails on either line). The comments
  in `ci.yml` and `release.yml` say so. No test lost a branch; the number of tests that print `skipping: prikk not on PATH` does not
  change.

- **M31 (handoff 010 corrections, fourth round): the sentences hold in every order.** (1) A step that failed and was followed by an
  audit failure keeps its own sentence: `RecoveryError::AfterSteps` has a `failed` member (`RecoveryFailedStep`: the step's name and
  its sentence; `RecoveryError::failed_step()`), set when the run had stopped at a step, so a lock cleared and then a listing that
  cannot be read is not reported as *nothing was done*; the end event of `--discard-queued-patch` says the step's sentence too. (2)
  `AfterLocks` promises the clear and the preview only when no held lock is one prikk says **appears running** (`unlock --yes`
  refuses that holder on 0.57.0); otherwise the plan says the run tries the clear (step 1), stops at it with no preview and takes
  nothing back, as the run does. Tests: the plan for each liveness, the same plan beside a real run with a stand-in that prints and
  refuses as 0.57.0 does, and the failed step beside a refusing trail.

- **M33 (handoff 010 corrections, fourth round): `Witness.format_marker` is an enum.** `Option<Option<u64>>` becomes
  `Option<MarkerError>` with `MarkerError::Numbered(u64)` (prikk named a format) and `MarkerError::NotANumber` (prikk's integrity
  error about a marker that is no number); `recovery::MarkerError` is public.
- **M29 (handoff 010 corrections, fourth round): every install of the pinned compiler names its components.** `ci.yml`'s
  supply-chain job, `supply-chain.yml` and `release.yml`'s binaries and crates jobs installed 1.99.1 without
  `--component rustfmt --component clippy`, so `rust-toolchain.toml` made the first plain `cargo` of the job download
  them (a step the job did not plan for, and one more way for it to fail); all four now name both, as the other three
  installs did. `pin-check` holds every install of the pin (a command continued over lines read whole) to the file's
  components: the old rule compared the union of what the workflows install with the file and could not see a single
  install that left them out. No job downloads anything it did not already download: the same two components came with
  the first `cargo`, and now come with the install. Tests: the rule on the real workflows and on three planted
  installs (none, one of two, a continuation line), one good install beside a bad one.

- **M30 (handoff 010 corrections, fourth round): tests that fail rather than pass or hang.** (1) K40's counters count work, not
  calls: the index's rows sit behind `index/counted.rs`, whose methods count every link and anchor read (a lookup by a
  position, a pass over the anchors, or a whole-rows handout that counts all of them), and whose rows are a private field,
  so a `claims_citing` rewritten as a scan of the links cannot avoid the count. The two-thousand-source list now asserts
  200,000 links read (each listed once), no anchor and no whole read, and each lookup reads what it returns. A scan of
  every link for each source fails it with `(400000000, 400000000, 2000)`. (2) The follow-up flood test runs its asks on
  a thread and waits for them with a `recv_timeout` of 30 seconds, so an ask that waits for the held job fails the test
  (with `try_send` made a blocking `send`: after 30 seconds) and does not hang it; the second test does the same.
  (3) Every CI job has a `timeout-minutes`: twice its slowest successful run of the last runs (`gh run view`), rounded up
  and never under 5 minutes: build 28, msrv 8, supply-chain 12, release gates 36, binaries 5, image 5, manifest 5, release
  5, checkpoint 11; the crates job 60, since no run of it has published (a stop in the middle of nine publishes would leave a
  half-published release). `pin-check` fails a job without one (planted failures).

- **M32 (handoff 010 corrections, fourth round): the documents.** `docs/RELEASING.md` and `docs/dependency-policy.md` describe
  the test-only prikk (its own checksum, second on `PATH`, never a floor or in the image), the skip guard (the lines the
  with-prikk run fails on) and `rust-toolchain.toml` with its components; `SECURITY.md` and `docs/RECOVERY.md` say
  that the check after a seal shares the verify button's throttle (at most one a minute for a wiki, so a seal within a
  minute of the last check runs none) and that the check after a key retirement is not throttled, and both say a retirement
  *ends or is given up*. `inklkunn-fetch`'s scrubbed excerpt drops U+2028 and U+2029 with the control characters (it kept
  them; the crate may depend on the driver alone, so it holds its own copy of the store's `is_line_or_control`, with a test).
- **K55 (handoff 005 corrections, sixth round): an extract is live while its lock is held (K51 redone).** K51 decided from `/proc`
  whether the process that made an extract was gone, which means nothing across PID namespaces: the image runs the server as PID 1,
  and so does a `docker run … wiki import-folder` beside it, so each swept the other's live extract; and a sweep that overlapped a
  read still left a root with children missing, which read as a smaller wiki (review X-a, X-b). Now each extract has a lock file
  beside it (`index-<pid>-<start>-<n>.lock`, made before `materialize`), held with an exclusive `flock` for the extract's whole life
  and let go only after the directory and then the lock file are removed (`read::scratch::Extract`; a directory that will not go
  keeps its lock file). The sweep takes the lock **without waiting**, removes the directory and then the lock file, and leaves what
  it cannot lock: a live extract is never half removed, so a read never meets a partial tree (the root check stays). A lock holds
  across PID namespaces, containers and users, and the kernel drops it when its holder dies; `/proc` is no longer read for this.
  `wiki_state`'s extract (`wiki import-folder`) goes through the same module, so it is swept when its process crashed (it used to
  leak a whole copy of the wiki per crash as `import-<pid>-<nanos>`) and bounded by the operator's `INKLKUNN_INDEX_MAX_MIB` and
  `INKLKUNN_INDEX_MAX_FILES` (it takes the `ReadConfig`). The signer's `flock` module is shared as `inklkunn_signer::flock` (the
  core already depends on the signer and on `rustix`'s `fs`, so there is no new edge and no copy; `FileLock::is_at` is new).
  **Operators:** the data directory must be on a filesystem where `flock` works between the processes that share it (a local
  filesystem or a bind mount of one), as the key store already needs (`SECURITY.md`, the configuration table). Tests: the sweep
  removes a directory with a free lock, a lock file alone, a directory alone and the earlier build's name, and nothing else; held
  extracts (this process's and another's) stay whole at 200 files while builds sweep around them; the lock file exists before the
  directory and is gone after it; a directory that will not go keeps its lock file and the next sweep finishes it; a link under an
  extract's name is not followed; the two-`ReadService` test; an import's extract beside a server's (and a sweep running all the
  while never takes it); the import's bounds; and a sweep as PID 1 of a fresh PID namespace (`unshare -Urpf --mount-proc`, in
  `inklkunn-signer/tests/extract_pid_namespace.rs`, the one crate whose tests may start a process) leaves a held extract and
  removes a dead one.

- **K57 (handoff 005 corrections, sixth round): the import is judged by the operator's limits throughout.** The plan took the
  default page cap (1 MiB) while its knowledge judgement took the operator's, so with `INKLKUNN_PAGE_MAX_KIB=256` it wrote pages
  the server cannot read and judged claims anchored in them sound, and with the cap raised it refused pages the server would
  serve; `wiki_state` missed an existing page's id between the two caps (review X-d). Now `plan_folder` and `wiki_state` take the
  `ReadConfig` (public API: one more argument each), a page is judged under its `page_max_bytes`, the plan keeps the cap it was made
  under and the run reads each page again under it, and `wiki_state` reads a page's id from every page the server would read. And
  `wiki import-folder` takes `--config FILE`, the file `serve --config FILE` reads (the environment still wins over it), so a
  `serve --config` operator gets the same limits on import instead of the environment's or the defaults (X-f); a file that cannot be
  read, or names no setting, stops the import before anything is opened. Tests: a page one byte under, exactly at and one byte over a
  lowered cap and a raised one (a raised cap takes a page over the default; the default would have refused it), the run's second
  read under the plan's cap, a page that grew since the plan, `wiki_state`'s page ids at the cap and one byte under it, and the
  command line end to end against a real wiki (the file's cap refuses a 3 KiB page at 1 KiB and takes it at 8 KiB, the environment
  wins over the file, a missing file and a misspelt name are refused). The existing test of the operator's index limits now sees the
  refusal at the extract of the wiki's current files (K55 bounds it), before the plan.
- **K59 (handoff 005 corrections, sixth round): a curation changes only the fields it names.** Each part of what a source is (title,
  author, date, reference, `superseded_by`) is compared with what the source has and replaced **on its own**; a part that is as it
  was is never cleaned, judged again or rewritten, so a title with a space at its end or a line break in it (an import, older data)
  stays byte for byte when only the status is curated, and an API call that names only `author` is not refused for a control
  character in a `title` it never sent. The form keeps its texts as sent (no trimming before the comparison) and takes a browser's
  removal of a line break from a one-line field for no change. In the write API every source member but `source` is optional and
  left out means unchanged: `reviewed: ""` and `availability: unknown` clear, and the OpenAPI document says so. Tests: the core for
  each field, the form for the trailing space and the line break as a browser sends them, the API for `author` alone, `title`
  alone (the review day stays) and the two ways to clear.

- **K60 (handoff 005 corrections, sixth round): curation corrects any source.** No page edit writes an existing source file, so the
  `not-checked` refusal (K44) left an unchecked source's title, author, date, reference and `superseded_by` correctable nowhere,
  short of recording a review nobody made. Curation now corrects them as it does a checked source's, in the form (the fields are
  offered for every source whose file can be read) and in the API; the correction records no check. `Mistake::NotChecked`,
  `compose::is_checked`, the catalog entry `curate.not_checked` (English, Japanese, glossary) and the API reason `not-checked` go,
  and `curate.work_hint` and the OpenAPI texts no longer send anyone to a page edit. The page-edit rule of K30 is unchanged: a
  proposal that is not a curation still may not change a checked source's work. Tests: the core for an unchecked and a reviewed
  source, the form's fields for both, a correction through the form and through the API that sets no review and no availability, and
  the real history (a curation corrects the unchecked source, then the whole K44 path as before).

- **K58 (handoff 005 corrections, sixth round): the OpenAPI request shapes are what the handler takes.** `CurationLink` made `relation`
  and `bearing` required beside `remove`, so a client that followed the document could not let a link go, and the handler refused the
  body the schema allowed. The write bodies' schemas now say what the handlers take: a curation link is one of two shapes (changed:
  `source`, `relation`, `bearing`; or removed: `source` and `remove: true`, nothing else), every member but `source` of a curation
  source is optional, ids are `format: uuid`, a page of a proposal is a page that exists (`path`, `text` or `null`) or one that does
  not (`title`, `text`), and every request schema is closed (`additionalProperties: false`) and carries `examples`. A new test sends
  every example, and a table of the shapes each handler takes and refuses (about a hundred, for the curation, the proposal, its
  revision, the comment, the decision, the reason and the empty body), through both the schema (the walk the answers are held to,
  which now also knows `const`, `format: uuid`, `maxLength` and `additionalProperties: false`) and the handler, and fails where they
  disagree. No JSON-schema crate was added.

- **K61 (handoff 005 corrections, sixth round): no `superseded_by` cycle.** One curation could write A replaced by B and B replaced by
  A, and two could do it between them. The acceptance's reference rule (`Rule::Reference`, field `superseded_by`) now refuses a written
  source whose chain of replacing sources returns to a source it passed (`check::successor_returns`, a source replaced by itself and a
  chain that joins a circle included), reading the result's own files. The form and the API apply the same function to the files the
  curation writes, with the base for the rest, before a proposal exists: the form lists the new sentence `curate.successor_cycle`
  (English, Japanese, glossary), the API answers `unacceptable` with the reason `successor-cycle` and the member
  `sources[i].superseded_by`. The sentences of the reference rule (`health.rule_reference`, `Rule::Reference`) say a circle too.
  Tests: the validator for a chain, itself, two in one change, two across changes, a longer circle, a chain joining one and a circle
  opened; the walk's own reads; the whole path on a real history (two curations on one base, the second refused at its acceptance and
  nothing signed); the form (a circle through the base, then the same body let through once the base has none); the API (one body, two
  across the base, the member named).
- **M37 (handoff 010 corrections, fifth round): CI parts.** The release's `binaries` job has `timeout-minutes: 10`. Both
  workflows lift the runner's restriction on unprivileged user namespaces
  (`sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0`, Ubuntu 24.04) before their tests, so the PID-namespace test of
  the extract locks (K55) runs, and the bubblewrap probe (`probe_bwrap`, which needs a user namespace) succeeds, so the confined
  policies of the sandbox tests run there too. The with-prikk run's guard fails on `skipping: PID namespaces unavailable` as on the
  0.57.0 lines. `floor-check` holds both: the guard names all three lines, and the lift comes before the first `cargo test`
  (planted failures: no lift, a lift after the tests, the restriction set instead, no test).

- **K65 (handoff 005 corrections, seventh round): no liveness from `/proc` in the scratch directory, the export included (review A-a,
  A-b, A-c, A-d).** The export still swept `export-<pid>-<nanos>` and `.<name>.partial-<pid>-<nanos>` when `/proc/<pid>` was missing,
  which means nothing across PID namespaces: `docker exec … wiki export` beside `docker run … wiki export` (PID 1) removed the first
  export's live tree, and the first wrote a bundle with files missing, checksums that matched what it held, and success; a crashed
  PID-1 export leaked a whole copy for good. Now the export extracts through `read::scratch::Extract` (K55), and the directory it
  builds the bundle in beside its destination is held the same way (`read::scratch::Partial`: a lock file `.<name>.partial-<pid>-<start>-<n>.lock`
  beside it, made before the directory, swept only when its lock can be taken, removed after it). `process_has_ended`, `leftover_pid`
  and every `/proc` sweep are gone. `build` compares the files it bundles with the `Materialized` report (their number and their bytes)
  and refuses a difference, with nothing written, so a tree that lost a file is an error and never a bundle. **Docs:** network
  filesystems (NFS, SMB, anything mounted with `local_lock`) are **unsupported** for the data directory and for the directory an export
  is written to (there `flock` may be per process or local to one host, and nothing detects that; `SECURITY.md`, the configuration
  table, the threat model's RR-10 and `scratch.rs` no longer promise a failure there), and recovery's foreign-process check
  (`recovery/processes.rs`) reads `/proc` and so sees only its own PID namespace: before a recovery the operator stops every process
  that writes the repository, in every container (`docs/RECOVERY.md`, `SECURITY.md`). **Upgrading from 0.2.x:** stop every 0.2.x
  process (the server, a `wiki import-folder`, a `wiki export`) before starting 0.3.0. A 0.2.x process beside this build would remove
  the other's live extracts both ways (0.2.0 sweeps every `index-*`, and this build reads a lockless `index-<pid>-<n>` as a leftover).
  Then look in each wiki's scratch directory, `<INKLKUNN_DATA_DIR>/wikis/<xx>/<wiki id>.scratch/` (`<xx>` is the first two characters of
  the id), and delete any `import-<pid>-<nanos>` directory there: a crashed 0.2.0 `wiki import-folder` left a whole copy of the wiki in
  one, and nothing sweeps that name any more; likewise any `export-<pid>-<nanos>` there, the same for a crashed 0.2.0 export (a
  `.<name>.partial-<pid>-<nanos>` directory beside an export's destination is no longer swept: remove it by hand, see K74). Tests: a
  sweep as PID 1 of a fresh PID namespace beside an export, at the two moments it is exposed (its extraction just made, its bundle
  being built), leaves both whole and the bundle has every page (`inklkunn-signer/tests/extract_pid_namespace.rs`, which prints
  `skipping: PID namespaces unavailable` where there is no namespace); a `build` given a tree with a file missing, one more, or the
  bytes of one different from the report is refused and writes nothing; a held partial bundle is whole through a second claim and a
  sweep and a free one goes with its lock file; the export's sweep of a killed export's leftovers (rewritten for the locks); and the
  reviewer's two-second stress of `FileLock::is_at` (four claimers and four sweepers, every claimer reads a whole tree), which fails
  every time with the check forced true.

- **K70 (handoff 005 corrections, seventh round): `--config` once (review A-e).** `wiki import-folder … --config FILE` given twice
  kept the last without a word, and `--config --dry-run` read `--dry-run` as the file's name (and dropped the dry run). Both are
  now a usage error (exit status 2) that names `--config`: a second `--config`, or an option (a word that starts with `--`) in the
  file's place. Test: the parse table of `inklkunn/src/admin/tests.rs` (two files, a second `--config` with no file, an option in
  its place, `--config --config FILE`, `--config --replace-existing`); each of the two checks, removed, fails it.

- **K66 (handoff 005 corrections, seventh round): a changed reference clears the check.** A curation could turn a checked source into
  another work and keep *checked on …, available*. `compose::curate` now clears a source's `last_reviewed` and `availability` when its
  reference (the form or the value) changes, unless the same edit records a new review day (the availability beside it is then that
  check's) or another availability (recorded without a day: the old day, which was for the old reference, goes). The form's day and
  availability sent back as they are, and the API's omitted members, are not a new record. A correction of the title, the author or the
  date, or of what replaces the source, keeps both. The proposal's page says it: a source whose title, author, date or reference
  changes under the same review day gets `SourceChange::ReviewStays` (*The review of … stays: accept only if this is still the same
  work.*) with a line for each other claim that cites it and that the proposal does not write (five, then a count); a part that
  differs by white space alone is `SourceChange::WhiteSpace` (title, author, date or the reference's value), shown as *Only the white
  space in its title changes … X becomes Y* with every space, tab and line break marked (`␣ ⇥ ↵`, any other white space by its code
  point), and no longer as *X … is now X*. New catalog entries `know.source_spacing_title|author|date|reference`,
  `know.source_review_stays`, `know.source_cited_by`, `know.source_cited_by_more`; the form's `curate.work_hint` says that a new place
  clears the check. The API's operation text says it too. Public: `summary::Spelled`, `SourceChange::{WhiteSpace, ReviewStays}`.
  Tests through the core (the clearing table, the summary's two cases), the form, the proposal's page and the API, English and
  Japanese.
- **K69 (handoff 005 corrections, seventh round): the cycle refusal and its cost.** The form's cycle refusal names the source whose
  chain returns (`curate.successor_cycle_at`: *Source: …*, as the field's legend names it) instead of saying *this one* at the top of a
  form of several. The form and the API read each source once for a request (`curate::SourceReads`, seeded with the sources the claim
  cites), and `check::SuccessorWalk` remembers which sources are known to lead into a circle and which are not, so the acceptance's
  `validate` and the surfaces walk a source once however many chains pass through it: a chain of N sources costs N steps, not N²
  (`successor_returns` stays, as one walk). The form's hint says that a change of line breaks alone cannot be made there (a browser
  takes the breaks out of a field) and is made through the API. Tests: 200 sources walked from every start in four shapes agree with
  walking each alone in 200 steps; one read per source across the checks; the form of two sources names the right one, English and
  Japanese; the line-break change through the API.

- **K67 (handoff 005 corrections, seventh round): the removal clause, said once.** A removal of a claim or a source file read *… which
  only a curation proposal may do* beside *not offered in this version*, and the first was untrue: no curation proposal removes a file.
  `know.not_curation`, `health.rule_status` and the core's `Rule::Status` sentence (English, Japanese, glossary) lose the clauses for
  removing a claim or a source that holds a judgement and for replacing or removing a file that cannot be read; they say what a
  curation proposal can do. A refusal that is about a removal (`Refusal::removes`) or an unreadable file (`UNREADABLE`) says it is not
  offered: `check::Refusal::sentence` (and its `Display`, the operators' log) chooses `check::NOT_OFFERED` for those, and the proposal
  page, the refused send and the refused revision choose `know.not_by_form` through one function (`knowledge::curate::sentences`):
  a change that is only a removal or an unreadable file carries `know.not_by_form` alone; a change that is both carries each
  sentence once. The write API's `knowledge-curated` explanation is the rule's sentence without the clauses (the API can
  change a claim or a source through a curation or a dropped paragraph, but removes no file, so it never meets the other sentence). Tests: the sentences in both languages (the clauses are in
  `know.not_by_form` and in no other), the refusal's own words, the choice for every mix of refusals, the proposal page, the refused
  send and the Japanese page for a removal and for an unreadable file.

- **K68 (handoff 005 corrections, seventh round): the request schemas are standard and the test sees closedness.**
  `CurationSource.superseded_by` was a `oneOf` of a `format: uuid` string and `const: ""`, and `""` is a valid `uuid` for a validator that
  treats `format` as an annotation (OpenAPI 3.1): two alternatives matched. It is an `anyOf` of the lower-case version-7 id (with
  white space around it, which the handler trims) and of white space only. Ids of claims and sources carry the `pattern`
  `^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$`, besides `format: uuid`, so an id in upper case or of another
  version is invalid for the schema as it is for the handler. The `reason`'s description says it counts bytes (JSON Schema's
  `maxLength` counts characters, and stays as the first check). The test's walk (`tests/api/shapes.rs`) reads `pattern` (a small subset
  of regular expressions, refusing one it cannot read) and `anyOf`, and holds a request to what its schema says: an object is open
  unless `additionalProperties` is `false` (`Checker::for_request`); answers are still held to every member they declare. A new test
  opens every closed place of the request schemas in a copy of the document, one at a time, and fails unless a refused row is then
  valid (it found four places no row covered: the comment, the decision, a rename and a drop; they have rows now). Rows for a trimmed
  and for an empty `superseded_by`, for ids in upper case or of another version (claim, link, source, replacement), and a test of a
  reason counted in bytes (4096 bytes taken, 2049 two-byte characters refused by the handler and not by `maxLength`).

- **M34 (handoff 010 corrections, fifth round): no test of a 0.57.0 subject passes by not reaching it.** The four tests that read
  `block_seals` branched on the first prikk on `PATH`, so CI (whose first prikk is the floor) ran only their pre-0.57 side, and
  `a_block_prikk_cannot_read_makes_the_late_seal_check_unavailable_and_never_clean`, whose subject is the measured 0.57.0 case (an
  unreadable block gives an empty `block_seals`, which must read *Unavailable*, never *no late seals*), returned without a line.
  They are split as M28 split the take-back: a floor test on the first prikk when it is older than 0.57.0, and an `on_0_57_0_...`
  test on the first prikk of 0.57.0 or newer on `PATH`, each printing its guarded line (`skipping: no prikk older than 0.57.0 ...` or
  `skipping: prikk 0.57.0 or newer not found`, the two the with-prikk run fails on) when it cannot run. The signer's lifecycle tests
  (the retirement's record, the unreadable block; the unreadable block on the floor is refused by the failed verification and never
  clean) and the command-line tests (a retirement with a late block, `status` after a retirement of a key it cannot see) are the
  eight; the command-line world now runs, and passes its stand-ins to, the prikk it was built over. A new test of `floor-check`
  (`tests/guarded_skips.rs`, a function of its own) reads every test source of the workspace and fails on any `return` after a
  prikk-capability probe (`probe_version`, `prikk_where`, `real_prikk_at_least_057`, `reports_block_seals`, `parse_version`) with no
  guarded line before it in its block; a second test plants eight failures (Z-a's silent return among them) and four shapes that are right,
  and the check counts the sources, the probe functions and the guarded returns it saw so that it cannot pass without reading.

- **M36 (handoff 010 corrections, fifth round): `scrub` filters before it redacts; a lock whose holder appears running is planned as an attempt.**
  `inklkunn-fetch`'s `scrub` redacted a secret and then filtered line separators and controls, so a secret split by U+2028 escaped
  the redaction and the filter joined it back (`token=abcd<U+2028>efgh1234` came out as `token=abcdefgh1234`). It now flattens the
  excerpt first, and looks for each secret (whole and in pieces) in the same flattened form; a secret of only controls is not hunted.
  Tests: that case for U+2028, U+2029, U+0085, a bell and a NUL, a secret that holds a separator itself, and a parity test that holds
  the crate's copy of `is_line_or_control` equal to `inklkunn_store::record::is_line_or_control` over every Unicode scalar value
  (`inklkunn-fetch` gets `inklkunn-store` as a **dev-dependency** for it: a workspace path dependency, no new crate; the boundary gate
  reads runtime dependencies only and is unchanged). And a `clear-locks` step with a lock prikk says appears running (M31 had covered
  only the lock in front of a take-back) now says so in the plan's line: prikk says the holder appears running, prikk 0.57.0's
  `unlock --yes` does not clear such a holder, and the run tries and, if prikk refuses, stops at that step with the lock held and
  nothing after it done; the reading of prikk's words is `HeldLock::appears_running`. Tests: the plan's lines for 0.57.0's listing,
  an older prikk's, `does not appear` and `unknown`; and, on a real 0.57.0 (`on_0_57_0_...`, one new test that prints its own guarded
  skip line), the plan and then the run of a plain stale lock behind prikk 0.57.0's refusal, and the same lock cleared once prikk no
  longer says it is running.

- **M37 (handoff 010 corrections, fifth round), the kill matrix's 0.57.0 row.** The row checked only that recovery *offers* the
  take-back of the queued patch a commit kill leaves; it never took the patch back from that state. On a prikk with `uncommit`
  (`on_0_57_0_the_runbooks_way_out_of_an_orphan_queued_patch_is_true_of_the_state_a_commit_kill_leaves`) the test now goes on from
  the state the kill left: a person types the patch's id, the run takes the patch back (`discard-queued`, `restore-worktree`,
  `verify`, `reconcile`, `clear-flag`), the queue is empty, no block was made or taken away, the page in the worktree is the tip's
  again and the repository verifies. No new test, so no change to the skip count.

- **K74 (handoff 005 corrections, eighth round): the export's partial sweep stays inside what the export made (review C-b, C-c).**
  Beside a destination, which a person chose, the sweep took the lock of any `.<name>.partial-<digits>-<digits>` it found, made the
  lock file if there was none, and removed the directory: `~/exports/.notes.partial-2026-11/` holding a person's files was removed
  by `wiki export … ~/exports/notes`. Now a partial is swept there **only when its lock file already exists and its name ends in
  the three-part tail** `<pid>-<start time>-<n>`; a directory with no lock file, or with the earlier build's two-part `<pid>-<n>`
  tail, is never touched there, and no lock file is made beside it. The two-part tail is swept only inside the service's own scratch
  directory (`index-<pid>-<n>`, where every such name was made by an extract). **Upgrading from 0.2.x:** a crashed 0.2.x export left
  a `.<name>.partial-<pid>-<nanos>` directory beside its destination, and nothing sweeps that name any more (this corrects the
  K65 note above, which said the next export removes it): remove it by hand. `build` now compares the files it bundles with the
  tip's listing (`storage.tree`) path by path with their sizes, and refuses a difference, a file listed without a size included, with
  nothing written; the totals alone passed a missing file together with an extra one of the same size (prikk's report of the
  extraction must still agree in its totals). A destination whose partial bundle's name, or its lock file's, the file system could not
  hold (a name of about 215 bytes and up) is refused before anything is read as *the name is too long by N bytes* (`partial_name_too_long_by`;
  N can be up to five bytes more than the claim needs: the measure reserves six digits for the claim count), where it used to fail as
  *the destination's directory could not be used*. Tests: the reviewer's `.notes.partial-2026-11/` and a three-part name with no lock
  file are whole after `export notes` and after sweeps and claims (`export_discussions.rs`, `read/tests/scratch.rs`; with the old
  rule restored they fail, as does the roundtrip's sweep test, which now also keeps both names); a swap of two files of equal size
  (one missing, one extra), two files of other sizes with the same total, a listed file the extraction lacks, an extracted file the tip
  does not list and a listing without sizes are each refused by `build`; a name too long is refused with its bytes, and a name cut by
  them can be claimed while one six bytes longer cannot. No prikk-dependent test is added or removed.
- **M40 (handoff 010 corrections, sixth round), `scrub`, the bubblewrap probe's reason and the serve refusal test.**
  - `scrub` (the excerpt of `curl`'s standard error in an error text) now drops the **format characters** (Unicode category Cf: a
    zero-width space, a direction override, a soft hyphen, a byte-order mark, a tag) as well as controls and line separators, from
    the text and from every secret alike, so `s3cr3t<U+200B>T0ken` is the secret `s3cr3tT0ken` and is redacted. It **measures a
    piece after flattening**: a secret `o<control><control>r` is no longer the two-character needle `or` that blanked `example.org`
    (a piece, or a whole secret that flattening shortened, with fewer than four characters left is not hunted; a short secret as
    given still is). It **flattens the whole text before it chooses the line**, so a secret split by `\n` is found across the break
    and hidden on the line that is shown (it showed its first half). The set of format characters is
    `inklkunn_prikk::sandbox::is_format_character` (new, public, additive: the lowest crate that needs it; `inklkunn-fetch` already
    depends on it), held to the 170 code points of the category by a test; `inklkunn-fetch` has the signer as a dev-dependency for
    one test that holds the set to cover `is_direction_or_format`. Tests: one for each of the reviewer's three cases.
  - `probe_bwrap`'s error, and so every skip line that prints it (`skipping: ...; running unconfined`, `skipping the confined
    policy: ...`, the driver tests' and the fetcher's), now carries **bubblewrap's own reason**: the first line of its standard
    error (cleaned like `scrub`, at most 200 characters), or its exit status when it said nothing. The next CI run shows why
    bubblewrap cannot confine on the runner. Tests with a stand-in `bwrap` that fails with a given standard error.
  - The serve refusal test (`without_the_dev_flag_a_host_that_cannot_confine_prikk_refuses_to_start`) runs on every host through an
    injected *cannot confine* answer (`Settings::sandbox_probed`, `prepare_probing`), so it no longer prints a skip line where
    bubblewrap works; a second test shows the decision follows the answer both ways, and a third, where the real bubblewrap works,
    shows the injected refusal still holds. No change to the skip count; the bubblewrap lines do not join the CI guard yet.
- **M39 (handoff 010 corrections, sixth round): a test reaches a prikk capability only through one module of its crate.** M34's
  scanner looked for the keyword `return` after five probe names and missed eight of the reviewer's nine shapes (a branch with no
  `return`, an `if let`, a `match` with an empty arm, `continue`, a helper using `?`, probes such as `at_least_057`, `world_057`,
  `fixture_057`, `new_057` that were not on its list, a guarded string that was never printed). It is replaced by a rule a
  scanner can check completely. Each test crate has one module, a file named `prikk_probes.rs`: `inklkunn-core`'s
  `tests/support/prikk_probes.rs` (mounted by `tests/recovery.rs`), `inklkunn-signer`'s `tests/support/prikk_probes.rs` (mounted by
  `acceptance_kill.rs`, `format_marker.rs` and `recover.rs`) and `src/signer/lifecycle/tests/prikk_probes.rs` (its unit tests), and
  `inklkunn`'s `src/keys/tests/prikk_probes.rs`. What a module makes public is a function that returns a binary (an `Option`) and
  **prints the guarded line itself** on every path that returns none, or one that asserts; what decides (`prikk_where`,
  `real_prikk_at_least_057`, `at_least_057`, `reports_block_seals`, `has_uncommit`, the calls of `probe_version` and
  `parse_version`) is private to the module. The worlds and fixtures take their binary from the module and assert the side they
  name where it matters (`assert_reports_block_seals`, `assert_has_verb`), so the shared subjects of the paired floor and
  `on_0_57_0_...` tests are handed that side (`retire_with_a_late_block(&w, lists_who_sealed)`) instead of asking prikk again.
  `tools/floor-check/tests/guarded_skips.rs` is now structural: it finds the probes by their definition in the modules (and the
  driver's free functions a module calls by path), fails on any use of one in another test source of the workspace (a call, a
  function passed as a value, a second definition), and fails on a public function of a module that returns anything but an
  `Option` or nothing, or that can return none without a `println!` of a guarded line at the level of its own block before each
  `None` and `return`, that uses `?`, or whose last expression is not `Some(..)`. Tests: the reviewer's shapes and the rest as
  planted failures, thirteen shapes of a module that fail, and the shapes that are right; the check counts the modules, the entries,
  the asserts, the printed exits and the probes it found so that it cannot pass without reading. One other test-side change:
  the signer's `VersionOnly` stand-in waits for its script to be runnable by running it, not through `probe_version`. No new test
  that needs prikk, so no change to the skip count.
- **K73 (handoff 005 corrections, eighth round): the cited-by line and the sentence of a held draft.** The line under a source whose
  check stays said *another claim that cites it* and listed from the base's index, so a claim that began citing the source after the
  proposal was made went unnamed to the reviewer who accepts at the tip. It says *a claim that cites it* (in Japanese likewise) and
  lists from the view's tip. The write API's send of a held draft (`POST …/proposals/{id}/submission`) explained a refusal for a
  claim file removed, or a file replaced that cannot be read, with `know.not_curation` (*only a curation proposal may do this*), where
  the pages say `know.not_by_form` (not offered in this version): it now reads the draft's files and chooses its sentences through
  `curate::sentences`, as the pages do, and `words.rs`'s sentence for the refusal is chosen through the same function. Tests: a held
  draft that removes a claim and one that writes over a claim file that cannot be read, sent through the API in both languages; the
  proposal page names a claim that began citing the source after the base and not one that stopped.

- **K75 (handoff 005 corrections, eighth round): small points.** The test's pattern reader (`tests/api/shapes.rs`) refuses any
  escape or class it does not implement (`\d`, `\w`, `\S`, `\b`, `\u…`, `[^…]`, an out-of-order range or repetition, a bare `]`) and
  no longer reads them as the letters they spell; it implements `\s` as ECMA-262's set (the byte order mark and the line terminators
  are in it, U+0085 is not), also inside a class. `oneOf` and `anyOf` no longer return before the sibling keywords (`type`, `enum`,
  `pattern`, `required`) are checked. The handler of `superseded_by` trims with that set and not with `str::trim` (which takes
  U+0085 and not U+FEFF), so the schema and the handler take the same text: rows for both in the shapes table. White space shown (a
  proposal's page): a mark or a `[` the text holds is written by its code point (`[U+2423]`, `[U+005B]`), so no text imitates a mark;
  the legend names `[U+XXXX]`; a spelling that is nothing says *(none)* (in Japanese, *（なし）*) and is no empty `<bdi>`. A
  white-space-only change of a reference is told as that by `summary.rs` (tested: one line, no *review stays*, no changed
  reference). The cycle refusal names the source by its title and by its whole id in `<code>`.
- **K71 (handoff 005 corrections, eighth round): the reference rule holds at acceptance, and in the merge.** K66 cleared the check of
  a source whose reference the `compose` path changed, and nothing else: the merge took `reference`, `last_reviewed` and
  `availability` as independent values, so a source unchecked at address A, moved to a DOI B by one accepted proposal, and checked
  at A by another made on the old base, merged cleanly to *B, checked, available* when the second was re-authored at the tip (and the
  same in the other order): a check of one place shown on another. Now (1) at acceptance a written source whose reference is
  elsewhere than the tip's (white space alone is not elsewhere) may carry a review day or an availability only if this proposal
  states that check: a day other than the tip's (the tip's day carries the proposal that set it, so a day restated on the same date
  is told from one kept) or an availability other than the tip's; otherwise it is refused by the field `last_reviewed`, in a
  curation and in any other proposal (`Curated::carries_unstated_check`, `Refusal::carries`, whose sentence is
  `check::UNSTATED_CHECK`); (2) the submit and every revision refuse the same (`check::carried_by`, `Invalid::KnowledgeCheckUnstated`,
  API reason `knowledge-check-unstated`, `invalid.knowledge_check_unstated`, en and ja, with its glossary row); (3) the merge makes a
  reference moved on one side and a check changed on the other an overlap (key `reference`, with the reference and the check of each
  side), whichever side did which and whatever the values, so the re-authoring asks a person; a move that states its own check is taken,
  and so is a check beside a white-space respelling. `compose` is unchanged. Public API: `Reference::is_elsewhere`,
  `check::{carried_by, UNSTATED_CHECK}`, the field `Refusal::carries`, `Invalid::KnowledgeCheckUnstated`. Tests (`reference_check.rs`):
  the reviewer's two orders as a merge and through the acceptance (the signer is not asked, both texts recorded), the rule's truth table,
  the validator and the tree-free rule, the acceptance refusing a hand-made source and accepting it with the check stated, the submit
  and the revision refusing it; each of the four hooks (the merge's two halves, the validator's, the submit's) was mutated and the tests
  failed. No prikk-dependent test is added.

- **K72 (handoff 005 corrections, eighth round): a check of a new reference is stated, never inferred.** K66 took any review day
  other than the old one, even an earlier one, for the check of a changed reference (an API test kept `2023-11-10` as the check of a
  reference introduced over a 2026-11-01 check), cleared silently a check made today over an old check of today, and the hints said
  what the code did not. Now a curation that changes a reference (another place: white space alone is not) **ends the check of the old
  one**, whatever `reviewed` and `availability` hold beside it (they are the old reference's and are not read), and the new
  reference has a check only if the edit states one: in the form, two separate fields that open **empty**, *the day you checked the new
  reference* and *whether it can be had at the new reference* (`c<i>_checked_day`, `c<i>_checked_availability`, with their hints);
  in the API, the member `checked: {day, availability}` of a source (in OpenAPI's `CurationSource`, closed; core:
  `SourceEdit::checked`, `compose::{Checked, CheckFault}`, `Mistake::Check(at, why)`). The day is written `YYYY-MM-DD`, **no earlier
  than the source's previous review day** (the same date is allowed) and **not after today in UTC+14** (`freshness::day_has_not_come`,
  as `day-not-come` naming `sources[i].checked.day`); an answer needs its day; a check with no new reference is refused; each is
  refused by field and names its source: API reasons `check-before-review`, `check-no-day`, `check-not-a-day`,
  `check-no-new-reference` (members `sources[i].checked.day` or `sources[i].checked`), and the form's problems say the same with the
  source's title (`curate.check_*`, en and ja, with their glossary rows). An empty day with *not known* states nothing. A check
  stated on the date the old one had is told from one that was carried by the proposal it names: the file names none until the
  acceptance does, where the base's own check names its own (`curation::stamp`), and the proposal's page says *the day it was last
  checked becomes D*, not that the review stays. A change of white space alone in a reference keeps the check
  (`Reference::is_elsewhere`; K71's rule and the merge use it too). `curate`'s doc comment, the form hint (`curate.work_hint`, en and
  ja, glossary row rewritten), the OpenAPI member descriptions and the endpoint's description say exactly this. The API test that kept
  `2023-11-10` is turned around (the day beside a new reference is not read; the same day in `checked` is before the old check and is
  refused); the form's likewise. Tests: the compose rule (states, refusals, white space, an empty check), the same through the API
  (cases, the refused members, the sentence naming the source) and the form (the cases, the fields opening empty, the five refusals
  in both languages, nothing made), the acceptance naming a same-date check and refusing the carried one, the page's line, and three
  rows of the request-schema walk for `checked`. One limit, by design: a base whose review names no proposal (hand-written data) cannot
  tell a same-date restatement from a carried check, and refuses it as carried; the day after is stated as ever. No prikk-dependent
  test is added.
- **M41 (handoff 010 corrections, seventh round), the probe modules (review result E-b).** The real tree already broke M39's first
  rule: `inklkunn-core`'s module asked `super::real_prikk()`, a probe defined in the test file that mounted it, and so did
  `recovery.rs`, `views.rs`, `acceptance.rs` and `view_recovery.rs`; the signer's integration and unit tests and the command-line
  crate's admin and server tests each defined their own copy. Now each of the four `prikk_probes.rs` has the entry
  **`prikk_first`** (the first `prikk` on `PATH`, in whatever version; it prints `skipping: prikk not on PATH` when there is none),
  and every one of those copies is gone: the callers use the module (the core tests `views.rs`, `acceptance.rs` and
  `view_recovery.rs` and the signer tests `import_kind.rs`, `maintenance.rs`, `creation_kill.rs` and `accept.rs` now mount it; the
  command-line crate's admin and server tests reach the keys tests' module, which is `pub(crate)` for that). To let every core test
  file mount the core module, its two `World` methods became `assert_has_verb(&witnesses, &wiki_id, expected)`, a free function
  (the module no longer names the test file's `World`). `tools/floor-check/tests/guarded_skips.rs` enforces two more rules on an
  entry: it returns **only** `Option<PathBuf>` or an `Option` of a world type the crate's test sources define (a `struct` or `enum`;
  no `Option<bool>`, version, tuple or alias of one), and its **last expression is exactly `Some(<binding>)`** (a name in the
  parentheses and nothing after them, so `Some(p).filter(..)`, `Some(p.unwrap())` and `Some(p).or(None)` are refused). Planted
  failures for each, with the right shapes (`Option<std::path::PathBuf>`, a world defined in the module or in a sibling test source,
  and not one defined in another crate). `accept.rs` no longer prints `skipping: prikk not on PATH` at each of its 46 call sites:
  its fixture now asks the module, which prints it once; the shimmed run's count of the line is unchanged (315). The first bullet
  of M41 (the with-prikk run also failing on that line) is a workflow edit and is not here. `prikk_on_path()` of the
  command-line tests and `inklkunn-core`'s other test files, which only ask whether `prikk` exists, are not changed. No
  prikk-dependent test is added or removed.
- **M42 (handoff 010 corrections, seventh round), small points (review result E-c, E-d; decision 1).**
  - `pin-check` refuses a `+<toolchain>` on a `cargo` or `rustc` command anywhere but the `msrv` job, and there any other than
    the declared minimum (`plus_toolchains_outside_the_minimum`): a `cargo +nightly fmt` step would have installed and used a second
    compiler with no `rustup` line in sight (rustup 1.28 and later install what a `+X` names), so the canonical reader never saw
    it. Planted failures: `cargo +nightly fmt` in the build job, `rustc +1.99.1`, the minimum itself outside its job, another
    compiler inside it, one after `&&`, one in a release job.
  - `user_namespace_violations` compares the **whole** `if:` value, folded lines included (a folded `if: >-` of two different
    conditions had compared equal by its first line), refuses a lift that is `continue-on-error` (anything but `false`), and sees
    `cargo +<toolchain> test` as a test. Planted failures for each, and the same text on two lines or folded is one guard.
  - The serve proof (`the_real_probe_decides_the_real_start_and_an_injected_answer_refuses_on_any_host`, was `a_host_where_the_real_bwrap_works_still_refuses_...`)
    no longer skips where the real bubblewrap cannot confine: there it asserts that `Settings::sandbox()` refuses and carries
    bubblewrap's own reason; where it can, it asserts the confined policy; the injected refusal is shown on both.
  - `inklkunn-fetch` no longer has `inklkunn-signer` (a key-material crate) as a dev-dependency (`Cargo.toml` and the one
    `Cargo.lock` edge line): the parity test names the twelve direction characters as a constant list, since a test that asked the
    signer would show only that twelve characters are in Cf.
  - The doc comments of `is_direction_or_format` (signer) and `is_format_character` (prikk's sandbox) say why the two sets differ:
    the knowledge files must not refuse the zero-width non-joiner and joiner (Persian, Indic text, emoji sequences), the soft
    hyphen, the Arabic number signs or the tags, which are in Cf; Cf is dropped for display only. No prikk-dependent test is added
    or removed; two tests are added (pin-check's and the world-type one of the guarded-skip check).

- **M43 (handoff 010 corrections, seventh round; IS-19, first): the sandboxes take their root layout from the host.**
  **0.1.0 and 0.2.0 could not confine anything on Debian or Ubuntu, nor in the project's own image:** the bubblewrap probe, prikk's
  sandbox and `curl`'s vector all made `/lib64` a link to `usr/lib` (Arch's layout), but there the loader
  `/lib64/ld-linux-x86-64.so.2` lives under `usr/lib64`, so a dynamically linked program was `bwrap: execvp /usr/bin/true: No such
  file or directory` and the server started only under `--dev-unconfined` (found by CI on Ubuntu 24.04; the confined tests had only
  ever run on an Arch host). **One function, `inklkunn_prikk::sandbox::root_layout(root)`, now builds the layout for every
  bubblewrap use:** `/usr` read-only; then for each of `/bin`, `/sbin`, `/lib`, `/lib64` and `/lib32` the host's own entry is read: a
  link is recreated with its own target, a real directory is bound read-only, an absent entry is left out. Nothing assumes a
  distribution's layout (the one new public function; the signature takes the root so a test can plant one). Tests: a planted Arch-style,
  a Debian-style (`/lib64 -> usr/lib64`, `/sbin -> usr/sbin`) and a mixed root (an absent entry, a real directory, an absolute link), a
  file where an entry is expected, the vector holding exactly the driver's layout, and the real probe on the host (it may skip only for
  a reason bubblewrap gives, never `No such file or directory`). **CI's confined tests now run on Ubuntu with no bubblewrap skip:** the
  with-prikk guard in `ci.yml` and `release.yml` and floor-check's shape test also fail on `skipping: bubblewrap cannot confine`,
  `skipping the confined policy` and the real vector's `skipping: bwrap or curl not available` (the line the fetch crate's own confined tests print). **The release workflow runs the
  built image once before it pushes it** (`wiki create` on a scratch volume, with the container settings SECURITY.md now gives under
  *What a host needs for confinement*; the job fails with bubblewrap's reason if the image cannot confine). For operators who started
  0.2.0 on Debian or Ubuntu with `--dev-unconfined` for this reason: drop the flag once a release with this change is installed and
  the server starts confined. No prikk-dependent test is added or removed (the new tests are bubblewrap's, not prikk's).

- **M41, first point (handoff 010 corrections, seventh round): the with-prikk run also fails on `skipping: prikk not on PATH`.**
  Prikk is always on `PATH` in that run (the floor is installed and checked first), so the line there can only be a silent skip, and
  the guarded-skip check lets a probe answer *no 0.57.0* with it. The `grep` in `ci.yml` and `release.yml` and floor-check's shape
  rule (`WITH_PRIKK_GUARDED`, with a planted failure) name it; the shimmed run still counts it, against `EXPECTED_SKIPS`, unchanged.
  Measured: the whole workspace on a host with prikk 0.55.0 first on `PATH` prints none of the guarded lines. No prikk-dependent
  test is added or removed.

- **K78 (handoff 005 corrections, ninth round): the sentences and small points (review F-c, F-d, F-e).** (1) The acceptance outcome
  says the refusal's own sentence: `Unchanged::KnowledgeInvalid` carries the refusals, and the page says each one's sentence from the
  catalog once (the rule's, `health.rule_*`; a source found elsewhere that carries the check of its old reference, the new
  `know.check_unstated`; a removal, `know.not_by_form`), never `outcome_note.knowledge_invalid` for a rule refusal. That note stays,
  after the sentences, only when a file is not in the form the wiki reads (the twelve rules about a file's form); any other refusal ends
  with the new `outcome_note.knowledge_kept` (nothing was changed, the proposal is held). The proposal's page warns through
  `check::carried_by` with the same `know.check_unstated` before a reviewer accepts (a draft may hold such a file; the submission
  refuses it), so `carried_by`'s doc is true: the page calls it. (2) The check refusals name the source by its whole id in `<code>`
  beside its title, as the cycle refusal does (the four `curate.check_*` messages carry `{id}`; the API's sentence has it as words), and
  `curate.check_no_new_reference` says that a change of white space alone does not move the reference; a day that has not come is
  K49's own sentence and is unchanged. (3) Small points: the core test of a checked source's departure takes its expectation from its
  own table, not from `carries_unstated_check`; K74's message says *path or size*; the form trims `superseded_by` with the ECMA-262
  `\s` set the API uses (`fields::is_pattern_space`, one place); the white-space line escapes `]` as it does `[` (`Smith [1962]` shows
  its characters) and a text that is the marker's own words (`(none)`, `（なし）`) has its first character written by its code point
  so that it cannot pass for the marker (the four legends say `[` and `]`); the test's pattern reader refuses an unclosed `{`; one test
  measures the six digits `partial_name_too_long_by` reserves against the name a claim really makes (a reserve of 5 or of 7 fails
  it). Public API: `Unchanged::KnowledgeInvalid(Vec<Refusal>)` (and `Unchanged` is no longer `Copy`). Tests: the acceptance's
  paragraphs in both languages (a status rule, a carried check, a removal, a rule about a file's form, a dangling reference), the
  page's note for a draft that moves a source and leaves its check (and none when the check is cleared), the check refusals with
  their ids in the form (en, ja) and the API, the form's trim, `]`, `(none)` and `（なし）`, the unclosed brace, the export message,
  the reserve; each was mutated, seen to fail and restored. No prikk-dependent test is added.

- **K76 (handoff 005 corrections, ninth round): the old fields beside a move are refused, not dropped.** K72 said that beside a
  changed reference `reviewed` and `availability` "are not read", but the day was still parsed before the move was seen: `reviewed:
  "yesterday"` was refused (`not-a-day`), a future day was refused (`day-not-come`), and a valid new day, which is what a client
  following K66's text sends, was **discarded with a 2xx**, the check gone without a word. Now, when a curation moves a reference
  (`SourceEdit::moves_reference`; white space alone is not a move), a `reviewed` or an `availability` that **differs from the
  base's** is refused by its field before anything is parsed, whatever it holds: a valid new day, a day that is no day, a day that
  has not come, the day cleared and another answer alike (`CheckFault::OldDay`, `CheckFault::OldAnswer`; the form's
  `days_not_come` leaves the `reviewed` of a moved source to it). What the base has, sent back, is no change, so the form (which
  opens with the base's values) and a client that leaves the members out are not refused. API reasons `reviewed-needs-checked` and
  `availability-needs-checked` name the member (`sources[i].reviewed`, `sources[i].availability`) and the `source`, and say that the
  check of the new place is `checked`; the form's problems (`curate.check_old_day`, `curate.check_old_answer`, en and ja, with
  their glossary rows) name the source and the field for the new reference. `curate`'s doc comment, the form's hint
  (`curate.work_hint`, en and ja, row rewritten), the OpenAPI member descriptions and the endpoint's description say exactly this.
  The tests that kept the old fields as "not read" are turned around: the compose rule (a valid new day, a day that is no day, a
  future day, the day cleared, another answer, a day with a check stated beside it, and the base's own values accepted), the same
  through the API (seven cases, the members, the sentence, nothing made) and the form (five cases, the preview, Japanese, the
  base's values accepted). Each refusal and the form's `days_not_come` leave-out were mutated and the tests failed. No
  prikk-dependent test is added.

- **K77 (handoff 005 corrections, ninth round): one rule for what a proposal *states*.** The submit and the acceptance decided
  differently whether a check on a moved source was the proposal's own. The acceptance compared the whole review record, proposal
  id included; the submit's `carried_by` compared texts. So the tip's date with *another* proposal's id passed the submit, was
  re-stamped to the tip's id by `curation::stamp` and refused at the acceptance; the same carried date with `proposal:` left out
  passed everywhere (and the page said *becomes D*); the same date stated explicitly over a review that names no proposal was
  refused as carried; and the acceptance did not hold K72's bounds. Now there is **one rule**, `Curated::unstated_check(was,
  proposal, now)` (`carries_unstated_check` is its carrying alone): a source found at another reference than the tip's has a check
  **only when this proposal states it, by naming itself in the day** (`last_reviewed.proposal`, whatever the date is: the tip's own
  date included); a day that names another proposal or none, and an answer without such a day, are the old reference's, carried.
  Where a clock is given (the acceptance's own) a stated check also holds K72's bounds: **not before the previous review day, not
  after today in UTC+14** (`freshness::day_has_not_come`), refused with a sentence of its own (`DayBound`, `Refusal::bound`; an
  answer needs a stated day, so an answer alone is carried). The rule is asked at submit and every revision with the proposal's own
  id (`carried_by(files, before, proposal)`, `ProposalService::judge_knowledge`) and at acceptance (`check::Stating`, the
  accepting proposal's id and the service's clock, in `Written::curation`, `Touched::{proposal, now}`); `stamp` leaves a moved
  source's review as the file says (it never names it by the date). The compose path writes the check naming the proposal
  (`Curation::proposal`; a curation made for none cannot state one: `Mistake::Unwritable`), and so the proposal is named **before
  it is made**: the curation form and the API choose its id (`ProposalId::new()`) and make it with the new
  `ProposalService::create_named` and `create_and_submit_named` (the plain `create` and `create_and_submit` are as they were); a
  client of the generic write API that states a check by hand reads the id of its draft and writes it into the day. Tests: the
  rule's table (the tip's date with another id, no `proposal:` at all, the same date stated over a review that names no proposal,
  each bound with and without a clock, a source not found elsewhere, a claim), the validator and the tree-free rule, the submit
  and the revision, the acceptance on the double (the carried cases refused with the signer not asked, the stated cases and
  each bound, a same-date check over a review with no proposal id accepted) and the same on a real history (a curation states
  the check on the old date, is accepted and names itself; a hand-made carried one is refused), through the form and the API
  (the stated check names the proposal made). Each hook was mutated and the tests failed. One prikk-dependent test is added.

- **M44, first point (handoff 010 corrections, eighth round): main green on Ubuntu.** CI run 44065172543 ran prikk and the real
  vector confined on Ubuntu, and stopped at one red: the stand-in `curl` of `the_real_vector_runs_under_the_configured_ceiling`
  (and `standin.rs`'s twin) read `/proc/self/limits` with `awk`, which on Ubuntu is `/usr/bin/awk -> /etc/alternatives/awk` and no
  sandbox mounts `/etc`, so it read `""` for the ceiling. Both stand-ins now read the file with the shell's own builtins
  (`while read -r a b c d rest; do ...; done < /proc/self/limits`), so they need no program but the shell. The with-prikk
  `cargo test` step of `ci.yml` and `release.yml` is now `--no-fail-fast`, so one red never hides the tests of the crates after
  it, and `floor-check` holds it (`test_prikk_shape_violations`: the with-prikk run's line must say `--no-fail-fast`; a planted
  test removes it). No prikk-dependent test is added or removed.

- **M44, first point's question (handoff 010 corrections, eighth round): a production bind that is a link.** It can be one.
  bubblewrap follows the *source* of a bind but not its *destination*: `--ro-bind <link> <link>` is refused (`Can't mount on
  symlink destination`) wherever the link lies inside a tree the sandbox already mounts, such as `/usr/bin/prikk ->
  /etc/alternatives/prikk` or `/usr/local/bin/prikk -> /opt/prikk/bin/prikk` under the sandbox's `/usr` (measured on the host
  with `/usr/bin/awk -> gawk`), and the program then also runs by a path whose target no sandbox has. A link elsewhere (home,
  `/opt`) already worked. New `inklkunn_prikk::sandbox::bind_target(path)` (the path with every link resolved; the path itself when
  it cannot be resolved, so the program's own error is reported): prikk's binary in `BwrapConfig::command` and `curl` in the
  fetcher (`CurlFetcher::curl_path`) are bound at, and run as, the file they lead to; the CA bundle already was. Tests: the
  target of a chain of relative and absolute links, a dangling one and a missing one; the command's arguments name the file and
  not the link; a confined run of a prikk that is a link in the repository (a mounted tree; it fails without the change with
  bubblewrap's own words, and prints `skipping: <bubblewrap's reason>` where bubblewrap cannot confine); the fetcher's `curl_path`.
  Each call site was reverted and its test failed. No prikk-dependent test is added.

- **M44, the rest (handoff 010 corrections, eighth round): a missing bubblewrap is a guarded skip, never a silent one.** The
  probe's spawn error read `` `bwrap` could not run: … ``, which matches no fragment of the with-prikk run's guard, so dropping
  `bubblewrap` from CI's packages would have made the confined half of about twelve test files skip without a word. It now reads
  `bubblewrap cannot confine a process here (`bwrap` could not run: …)`, as every other error of `probe_bwrap` does (the doc says
  so), so every `skipping: {why}` line for it carries the guard's `bubblewrap cannot confine`. A planted test
  (`every_way_the_probe_fails_gives_a_line_the_with_prikk_guard_catches`: a missing binary, a refusal and a silent exit) holds the
  line; it failed with the old wording. The real-probe test (`the_real_root_confines_a_dynamically_linked_program_or_says_why_not`)
  skipped on the old wording's `No such file or directory` and so failed on any host without bubblewrap (`os error 2`); it now
  prints the guarded line and fails only on bubblewrap's own `execvp … No such file or directory`, the loader not found
  (IS-19). That half was not mutation-checked on a host without bubblewrap (this host has it). No prikk-dependent test is added.

- **M45 (handoff 010 corrections, eighth round): prikk's sandbox and the probe are tied to `root_layout`.** Only the vector had a
  test that its layout is the driver's, so with `BwrapConfig::command` or `probe_bwrap` reverted to a list written out, every test
  stayed green on a host whose root happens to equal the list. Both now take the root as a private argument
  (`BwrapConfig::command_in(root, ..)`, `probe_bwrap_in(root, ..)`; `command` and `probe_bwrap` pass the real root, `/`, so no
  public item changes) and two tests plant an Arch-style root (`/lib64` is `usr/lib`) and a Debian-style one (`usr/lib64`, `usr/sbin`,
  `/lib32`), so that a list written out agrees with one of them at most, **on any host**: the sandbox's command is asserted to
  open with `root_layout(root)`'s arguments, and the probe's through a stand-in `bwrap` that records what it was given; the
  probe's flags are asserted to be the sandbox's and both calls to ask the host's own root. Each call site was changed to
  `root_layout(Path::new("/"))` and its test failed. No prikk-dependent test is added.

- **M46 (handoff 010 corrections, eighth round): what an operator reads.** SECURITY.md's container paragraph now says what the
  three settings take away (docker's seccomp filter, its AppArmor profile, the masks over `/proc` and `/sys`), that the server and
  everything it starts in the container lose those layers with them, that bubblewrap's sandbox around prikk and `curl` is then the
  confinement inside the container (what stays is the container's own isolation from the host), what an operator who cannot
  accept that does, and that the docker names are the ones the release workflow runs with while only podman's have been
  measured by hand, docker's by the maintainers' rehearsal before a candidate. The release notes' runtime-prerequisites line
  links to *What a host needs for confinement* at the release's tag, and the image carries an
  `org.opencontainers.image.documentation` label with that URL (`DOCUMENTATION_URL`, a build argument the release workflow passes;
  the Dockerfile's default is the page on `main`). Small points: the vector's module doc names all five root entries (`/bin`,
  `/sbin`, `/lib`, `/lib64`, `/lib32`) and says curl is bound as the file it leads to; the module docs of the four
  `prikk_probes.rs` and of `guarded_skips.rs` name the guard as it is (`WITH_PRIKK_GUARDED`, seven fragments) and no longer say
  CI fails only on the two 0.57.0 lines; the with-prikk step's name in `ci.yml` (and the comment in `release.yml`) says what the
  guard holds and no longer *every test must run, none may skip* (the `/dev/shm`, `flock`, tmpfs and root-mode skips are not
  guarded); the refusal of `serve` and the commands for bubblewrap's own `execvp … No such file or directory` advises on the
  host's loader and libraries (SECURITY.md, *What a host needs for confinement*), not on user namespaces, which are not what
  failed (`loader_not_found`; the test checks both advices on every host). Mutated: the advice's test fails without the branch.
  No prikk-dependent test is added.
- **K79 (handoff 005 corrections, tenth round): a bound refusal at acceptance says its own sentence (review H-a).** A refusal of a
  stated check whose day is out of K77's bounds (`Refusal::bound`) is a `Rule::Status` refusal, and `sentence_key` never looked at
  the bound, so the page of an acceptance told the reviewer of a curation proposal the rule's sentence (*outside a curation
  proposal*), which is false, while the true one was only in the log. Two catalog entries (en, ja, with glossary rows):
  `know.check_before_review` and `know.check_not_come`; `sentence_key` routes `DayBound::BeforeReview` and `DayBound::NotCome` to
  them before the rule's key. Test: the K78 test (`knowledge_paragraphs`) gains both bounds in both languages; mutated (the bound
  branch off), it failed. No prikk-dependent test is added.

- **K80 (handoff 005 corrections, tenth round): the check sentences name the source and say what is true (review H-b, H-c).** (1)
  `curate.day_not_come` (K49) names the source by its whole id beside the title (`{id}`; in `<code>` on the form, as words in the
  API's problem), as the other `curate.check_*` do: two sources may share a title, and one may have none. (2) `curate.check_old_day`
  and `curate.check_old_answer` (K76) carry `{id}` and no longer say the old value "stays as it is", which read as *kept* while the
  move clears it: they say the move clears it, that the old value **must stay as the base has it** (put it back if it was cleared or
  changed), and that the check of the new place goes in the field for the new reference. (3) `invalid.knowledge_check_unstated` and
  `know.check_unstated` say the source carries a day or an answer **that this proposal does not state** (a new day naming no
  proposal, or another, is refused too, not only the old reference's) and name the way: `checked` in a curation, the proposal's own
  id in `last_reviewed.proposal` in files written by hand; the core's `check::UNSTATED_CHECK` (the log's sentence) and the OpenAPI
  descriptions of `createProposal` and `reviseProposal` say the same. Glossary rows are updated in the same order. Tests: the form
  and the API name the whole id for every check refusal, the old-field sentences say the base's value stays, the carried-check
  sentences name `checked` and `last_reviewed.proposal` in both languages (the form's and the draft's page), and a unit test of
  `DayNotCome` in both forms. Mutated (`{id}` of the day-not-come sentence left empty), the API test and the unit test failed. No
  prikk-dependent test is added.

- **K81 (handoff 005 corrections, tenth round): small points (review H-d).** (1) The submit page's lines (`submit.rs`) pass the
  existing proposal's own id to `file_lines` on a revision (`""` only for a proposal being opened), so `.carried` is the rule
  K77 asks for wherever someone reads it; today only the proposal's page reads it, so no test can see the difference. (2) The
  status table's expectation (`knowledge/tests/status.rs`) compares references as the rule does, white space ignored, in its own
  words, and gains a respelling case on every kind of checked source: a reference with other white space is a change of the
  reference for a page edit (K30) and not a move for a curation proposal; mutated (the table comparing the raw text), it failed.
  (3) `mistake_text`'s `"-"` fallback for a refused check says why it is unreachable. No prikk-dependent test is added.
- **M48 (handoff 010 corrections, ninth round): a ceiling hit in bubblewrap's own loader is a ceiling hit (review J-0).** On Debian and Ubuntu bwrap links `libselinux` and `libpcre2-8`, and under a small ceiling the loader dies with `bwrap: error while loading shared libraries: libpcre2-8.so.0: failed to map segment from shared object` (exit 127). `Run::died_of_ceiling`'s loader rule knew *Cannot allocate memory*, *cannot allocate* and *cannot map* but not *failed to map segment*, so the run fell through to the `bwrap:` rule and became `Unavailable::Prerequisite`, which told an operator whose ceiling was too small that bubblewrap was broken (CI run 44077152844, `a_too_small_ceiling_is_unavailable_never_a_verdict`). The rule now holds that sentence too. It stays a list of the loader's memory sentences, not *any exit 127 under a ceiling*: a loader that cannot **find** a library (`cannot open shared object file`, the IS-19 shape) exits 127 the same way, and reading it as the ceiling would send an operator to raise a limit when the host's libraries are what is missing; measured on glibc under ceilings from 16 KiB to 2 MiB (bwrap, curl, git, python), the loader's only memory sentences were *cannot map zero-fill pages* and *failed to map segment from shared object*. Tests: the classifier's table gains CI's exact line (a ceiling), the missing-library line at exit 127 and the segment sentence at exit 1 (neither); a driver test through a stand-in bwrap shows the same line as `CeilingExceeded` with a ceiling and the missing-library line as `Prerequisite`.
- **M47 (handoff 010, readiness items of 2026-11-17): small points and the container paragraph (review J-a – J-f).** The confined link test's comment says the failure a reverted bind really gives there (`execvp …: No such file or directory`: the prikk bind comes before the repository's) and where the production shape is held. SECURITY.md's *What a host needs for confinement* is a heading (`### …`); the release-notes link, the image's `org.opencontainers.image.documentation` label (and its default) and `config.rs`'s advice for a loader refusal carry its anchor `#what-a-host-needs-for-confinement`. The container paragraph says `seccomp=unconfined` **opens the whole system-call surface to the server**, not only bubblewrap's calls; names the setuid programs the image carries; has its operator sentence rewritten (run on the host, or give the container these three settings and its volumes and nothing more) and no longer carries a note to maintainers; and says podman's names were measured on a host without AppArmor (`apparmor=unconfined` may be needed there too). The start refusal says *bubblewrap cannot confine* once (the probe's own reason already says it; a reason that does not gets the sentence put before it). The Dockerfile's `ARG DOCUMENTATION_URL` and `LABEL` follow the package layer, so a new tag does not rebuild it. The shimmed run is `--no-fail-fast` too in `ci.yml` and `release.yml`, and floor-check holds it (a planted case). `vector.rs`'s `bwrap_command` doc says its paths are absolute and resolved. **Not done, waits for the architect's rehearsal:** what can be added back beside the three settings (`--cap-drop ALL`, `--security-opt no-new-privileges`, `--read-only`) and the release step running with them.
- **K82 (handoff 005, readiness items of 2026-11-17): two one-line points (review L-a, L-b).** The Japanese sentences of a carried check (`invalid.knowledge_check_unstated`, `know.check_unstated` and their glossary rows) say 「…提案の中で示してください」, which is grammatical, instead of 「提案が示してください」. `submitDraft`'s description names `knowledge-check-unstated` and the way to state a check (`checked` in a curation; the proposal's own id in `last_reviewed.proposal` in a hand-written file), as `createProposal`'s and `reviseProposal`'s do.
- **M49 (handoff 010, readiness): what an operator can add back to the container, measured, and run by the release step (review M47's ruling).** Under podman 6.2 (the image built from the repository's `Dockerfile` on Debian 13 with bubblewrap 0.12; the host-built binary needs a newer glibc than Debian 12's, so the measurement could not use the release's base), `wiki create` on a scratch volume succeeds with `--cap-drop ALL`, with `--security-opt no-new-privileges`, with `--read-only` (podman already gives `/tmp` a tmpfs; docker's does not, hence the explicit `--tmpfs /tmp`) and with all of them together, beside the three settings; in the container the effective and bounding capability sets are empty, `NoNewPrivs` is 1 and `/usr` is read-only, and `serve` starts under all of them and says `confined by bubblewrap`. None failed, so none is dropped. The release step's `docker run` carries `--cap-drop ALL --security-opt no-new-privileges --read-only --tmpfs /tmp` beside the three settings (docker's own run of them is the architect's rehearsal), and SECURITY.md's container paragraph names them as what an operator adds, with the measurement. The paragraph *A server started without the means to sign still serves* has its own heading, `### When the server cannot sign`.
- **M49, the sentence that remained (handoff 010, readiness, 2026-11-17): the docker measurement is stated as made.** SECURITY.md's *What an operator adds back* said docker's run of the four additions was what the release workflow's image step measures; it now says it **was measured**, in the release rehearsal of 2026-11-17 (run 44103325108): the release's own image on Debian 12, amd64 and arm64, with the three settings and all four additions. The Debian 13 caveat stays with the podman measurement only.
- **R-2 (0.3.0 readiness): the end-to-end proof of the knowledge layer on a real prikk (2026-11-18).** One test,
  `serve::writes_on::tests::knowledge::the_knowledge_layer_works_end_to_end_on_a_real_prikk`, in the shape of U6: the binary's own
  `prepare` over a real prikk, key store and SQLite store behind a real socket, accounts from the operator's invitations, every
  form read off its page with its CSRF token. **The story, as a reader would live it:** a contributor attaches a source to a
  paragraph of *Help* through the form, and while the proposal is held no reader sees a claim and nothing is written; a maintainer
  approves and accepts it; a reader with no account sees one quiet *Sources and views* link on that paragraph only (and still
  one *Why is this here?* link), the claim's page with its source, relation and bearing in words, the API's answer for the same
  claim, and *Why is this here?* for the claim's paragraph and for an ordinary one (the ordinary one labelled *traced by matching
  the text*); a reviewer creates a view and a contributor is offered no form for it; a change of wording, a curation of the status
  (with the one confirmation step) and a challenging source land in the view; the claim reads *judged on an earlier wording* in
  the view that rewrote the paragraph until the confirmation clears it, and *compare views* (and the page's own diff) shows the
  wording, the status and the sources; three proposals written against one tip (a status, a second source, a status again) are
  accepted in turn, the second merges key by key and loses no relation, the third stops with *changes overlap* and writes
  nothing; a script's proposal that names a claim file is refused (`path-outside-pages`) and records nothing; *Sources to review*
  lists the source reviewed in March 2022 with its reason and the claim that relies on it and does not list the one reviewed
  today; a thread of two comments is written and shown (markup as letters); the server is stopped and `wiki export` writes a
  bundle whose manifest validates against wiki-commons' schema (the core's own checker and copy) with `inklkunn-knowledge`
  declared, whose claim and source files, thread (fenced text, authors named) and views record are there and in `SHA256SUMS`;
  offered to another wiki, that bundle is refused whole, by file and rule, for the status and review days it carries (an import
  brings no curated state), and a claim file that is not one is refused by name, each with nothing written. Every assertion names
  the acceptance criterion of RFC 005 part 2 it carries (`AC D-n`); the pages of the story pass a retired-words check (no
  *true*, *false*, *verified*, *proven*, *canonical*, *official*, *adopted* as a word a reader reads). **Harness, shared with U6's
  tests:** `forms_of` now reads menus (`<select>`, the chosen or first option) and radio buttons and boxes (`Form::check`), as a
  browser sends them; U6's helpers `json_field`, `json_quote`, `api` and `API` are `pub(super)`. **Dev-dependencies of `inklkunn`:**
  `serde_json` and `inklkunn-markup`, both already in the lock (one more line each in the `inklkunn` entry of `Cargo.lock`; no new
  crate): the core's JSON Schema checker is reused through `#[path]`, not copied. **One new prikk-dependent test** (it prints
  `skipping: prikk not on PATH` once). Run on prikk 0.55.0 and on the host's 0.57.0. Mutations that kill it (each restored): the
  comparison's sources and its status made equal; the judgement made always current; the knowledge merge made to take one side;
  the API's page-only rule lifted; the import's knowledge judgement skipped, and its read of a file skipped; freshness's `overdue`
  made false; the export's threads dropped, and the manifest's extension left out, and the manifest's `format` misspelt (the
  schema check fails); the claim link removed from the page; *Why is this here?* made to say every paragraph is traced by its
  anchor; a retired word put in a claim sentence; the API's claim without its sources; the thread's comments not shown. Not
  mutation-checked: that an open proposal changes nothing a reader sees (D-3), the negative half of D-7 (no control on a paragraph
  with no claim), the view's listing, the people and review lines of *Why is this here?*.
- **R-3 (0.3.0 readiness): the release the upgrade test starts from is a pinned asset.** The upgrade from 0.2.0 is shown with the 0.2.0 release binary itself (a data directory it made is opened by this tree), so `ci.yml` and `release.yml` install it the way they install the test-only prikk: `UPGRADE_FROM_VERSION: "0.2.0"` and `UPGRADE_FROM_SHA256_X86_64` (`e29814e0…`, the checksum of the release asset `inklkunn-x86_64-unknown-linux-gnu.tar.gz`, which GitHub's release records and the release's own `.sha256` file says; measured 2026-11-18) are recorded in both files, the asset is downloaded from this project's release of that version, checked with `sha256sum -c` before it is unpacked, its `--version` must be that release's, and it goes on `PATH` in a directory of its own (`~/.local/inklkunn-old/bin`). The skip line of a test that does not find it, `skipping: inklkunn 0.2.0 not found`, is **guarded**: it is in `WITH_PRIKK_GUARDED` (`tools/floor-check`, now eight lines) and in the with-prikk run's `grep` in both workflows (the two stay equal: the shape rule reads every fragment of the constant in the `grep`), so the run fails on it. `floor-check` holds the pin as it holds the test-only prikk's: `upgrade_from` and `upgrade_from_shape_violations` (recorded, 64 hex digits, downloaded from `github.com/prikk-vcs/inklkunn/releases/download/${UPGRADE_FROM_VERSION}/`, checked between the download and the unpacking, on `PATH`), and a test that the two workflows record one version and one checksum, that it is not recorded as a prikk's, and that the Dockerfile does not carry it. Tests: the shape rules against seven planted failures, the grep's new fragment against one; mutated (the fragment taken out of `ci.yml`'s `grep`; one digit of `release.yml`'s checksum), `floor-check` failed. No prikk-dependent test is added by this entry.
- **R-2/R-3 (0.3.0 readiness), a defect found and fixed: the crate was built with dead code when it was a dependency of the product.** `merge::page::align_blocks` is called only by `merge::align_blocks`, which exists under `any(test, feature = "measurement-alignment")`; without either, a plain `cargo test -p inklkunn` or `cargo clippy -p inklkunn --all-targets -- -D warnings` warned `function align_blocks is never used` (workspace clippy was clean only through feature unification). It carries the same `cfg`.
- **R-3 (0.3.0 readiness), the test: a directory made by the 0.2.0 release binary is opened by this tree.** `serve/writes_on/tests/upgrade.rs` (U6's harness, nothing copied) finds the 0.2.0 release binary on `PATH` (by the commit it was built from, `c6c7939c…`, since this tree's own binary still says 0.2.0), has it make a wiki, two invitations and a server of its own, redeems them on its pages (a maintainer and a contributor), signs both in, has the contributor propose two edits and the maintainer accept one, and leaves the other open; it stops that server with SIGTERM (status 0) and reads the store's schema: 15. It then opens the same directory with this tree's server (the binary's `prepare`, as U6 does): the signer opens over the key store 0.2.0 made, the store is at schema 18, the history is the two blocks 0.2.0 wrote, the page and the history page show the accepted change, both accounts sign in with the passwords chosen in 0.2.0, and the open proposal is accepted (one new block, the page holds both changes). **D-7 against 0.2.0's own output:** fourteen pages captured from the 0.2.0 process are compared with this tree's over the same directory (ports, the stylesheet's content-addressed name and the sign-in form's token masked): the page views are identical except the one *Why is this here?* line, on the page and on no other page of the sample; the wiki's About and health index differ by exactly one line each (the link to the views, the *Sources to review* entry); the stylesheet holds every line of 0.2.0's in order with additions, and one changed rule (`code` may break anywhere, K32). No secret reaches either half's output. It prints `skipping: prikk not on PATH` without prikk (one more prikk-dependent test) and the guarded `skipping: inklkunn 0.2.0 not found` without the binary. Mutated (the schema version not recorded; the migrations not run; one catalog word of the page's tools; one line of the stylesheet), it failed each time. The one file that starts a process outside the driver, the signer and the fetcher is exempted in `tools/boundary-check` by name, its `Command::new` arguments limited to the binary it found or was handed.
- **R-3 (0.3.0 readiness), a sentence made true: *a page with no claims is the page it was, byte for byte*.** Compared against the 0.2.0 release binary's own pages (the upgrade test), the HTML of a page with no claims is 0.2.0's except the one *Why is this here?* link; the style sheet is 0.2.0's with additions and one changed rule, `code { overflow-wrap: anywhere }` (K32), which applies to every page. K-T6's entry now says *its HTML*.
- **RC-2 (0.3.0 readiness, correction round): the lead says only what is true.** The API sentence names what it reaches (claims, sources, provenance and the comparison of views, and the curation proposals it writes) and says a claim's thread and the list of views are not in it yet; the claim page *states* how a view differs and links to *Compare views*; *Sources to review* also lists sources nobody has recorded looking at and those marked unavailable; *Why is this here?* says *earliest wording found* when it traced a paragraph by matching its text; podman's settings carry SECURITY.md's AppArmor caveat.
- **RC-1 (0.3.0 readiness, correction round), a defect fixed: *Why is this here?* no longer says *No source was given with the proposal* on a change that attached a source.** The section printed only the proposal's own free-text *Sources* field, while the normal way to attach a source fills the claim's file instead, so the page denied what the change had done. The section is now named for what it shows (*The proposal's Sources field*, as the form's label has it; ja *提案の「出典」欄*) and is shown only when that field is not empty; there is no sentence for an empty one (the catalog entry and its glossary row are gone). The claim paragraph's link to the claim page stays the way to the attached sources. The API's `provenance` change member `proposal.sources` carries the same free-text list and its OpenAPI description now says so, and that the sources attached to a claim are at `claims/{id}`. Listing the sources attached in that change (RFC 005 part 2 D-8's full sentence) is recorded for 0.4.0. Tests: an empty field shows no section and no *No source* sentence; a filled one shows the new heading and each line. Mutated (the section shown again when the field is empty), the first failed.
- **RC-3 (0.3.0 readiness, correction round): R-2's assertions match their labels (review P-d).** In `serve/writes_on/tests/knowledge.rs`:
  the thread is asserted by position (the first comment's text comes before the second's), the overlap shows both texts (the wiki's
  `status: contested` in the *In the wiki now* column, before the proposal's `status: unresolved`, in the claim's file), the
  paragraph that carries the claim is named (the one that begins *Pages link to each other with double brackets*, under *Reading*,
  and not the one a change is proposed in); the API's `422` is labelled as the API's scope rule (a script's proposal names pages
  only), not as D-3's whole property; the server's secret check is no longer labelled D-12; and the claim paragraph of *Why is this
  here?* says it is traced by matching its text (the paragraph gained its `^id` in the very change that made it a claim; the `^id`
  chain is `tests/why_page/`'s). Mutations that kill the new assertions (each restored): the overlap's two columns swapped; the
  thread's comments read newest first. Not mutation-checked: the paragraph's name. No product code changed; no prikk-dependent
  test added.
- **RC-4 (0.3.0 readiness, correction round): the upgrade test uses 0.3.0 on the migrated store (review P-e), and compares
  `/handbook`'s redirect.** After the store has migrated from 15 to 18, `upgrade.rs` reuses R-2's helpers (now `pub(super)`):
  the contributor attaches a source to a paragraph by proposal, the maintainer accepts it, an anonymous reader sees the claim link
  and the claim page with the source, and a comment is written in the claim's thread and shown. Replacing version 18's migration by
  a statement that makes no table fails the test (the comment form is gone). D-7's comparison also compares the `Location` of the
  303 that `/handbook` answers (0.2.0's and this tree's, with the ports masked): the comparison covers 14 paths, 13 of them by
  status and body and `/handbook` by status and `Location`. No prikk-dependent test added.
- **RC-5 (0.3.0 readiness, correction round): two of §7.4's gaps closed.** (1) *A restricted wiki that holds a claim* (`inklkunn-web/tests/route_enumeration`): a wiki the visitor may not read, whose `Home` says a claim with a source and which has a second view, is asked for the claim page (and in another view), *Why is this here?* (and in another view), the list of views, *Compare views*, and the API's `claims/{id}`, `sources/{id}`, `provenance/{title}` and view comparison, by `GET` and `HEAD`, as an anonymous visitor and as a signed-in person with no role; each answer is the answer of a wiki that is not there, in status, headers and bytes (the visitor's own address echoed in the language buttons aside), and nothing of the claim, the sentence or the wiki's name is in it. The same addresses on a public wiki with the same claim, and on the restricted wiki for a reader, answer `200`, so the refusal is not a wrong address. (2) *An import that moves a checked source's reference, or states a check* (`inklkunn-core/src/import/tests/knowledge.rs`, through the import's own judge and the service's own path, no prikk): a wiki that holds a source a person checked is offered, with `--replace-existing`, the same source at another reference with the old check left on it, at another reference with a new day, at another reference with the check taken away, at the same reference with a new day, and at the same reference with another answer, and a new source that comes already checked: the dry run and the run each refuse it by the source's file and the field (`reference`, `last_reviewed` or `availability`), refuse nothing else, and the signer is never asked, no act is recorded and the tip has not moved; the same bundle with the source as the wiki has it is not refused (the source is unchanged and the rest is written). **No product code changed. No prikk-dependent test added** (a CLI import with knowledge files, `admin/tests.rs`, needs prikk; this test is below it and runs in both test runs). Mutations that kill them (each restored): the web's `open_as` made to let any signed-in person read (the existing `api` suite does not notice that for the API alone, and the new test does, for the claim page and the API's `claims/{id}`); the departure check for a moved reference, for a changed review day, and for a change outside a curation proposal each switched off.
- **RC-6 (0.3.0 readiness, correction round), two tool tests.** `tools/boundary-check`: the spawn gate's per-file policy is now one function, `spawn_gate_violations(root, path, text)` (with `UPGRADE_TEST_FILE` and `UPGRADE_SPAWN_ALLOWED_ARGS`), which the real tree and a planted one are judged by; a planted test shows that the exemption of the upgrade test (R-3) is exactly one path and `Command::new(c|bin)`: the file with another argument (`"prikk"`, `"sh"`, a computed name) is refused by its line, a second file that spawns (beside it, in another crate, with the same bindings, under the same name in another directory, or under the file's name as a directory) is refused, a spawner planted beside it is found by the walk, and the driver and the signer still spawn. Killed by: the exemption keyed on the file's name, on its directory, and `"prikk"` added to the allowed arguments. `tools/floor-check`: `release-notes.sh` is run on a body of exactly 100,000 bytes (passes), 100,001 (refused, saying so and printing nothing) and a Japanese lead of fewer characters than the limit and more bytes (refused: the limit counts bytes). Killed by: `-le` made `-lt`, the limit made 100,001, and `wc -c` made `wc -m`. No product code changed; no prikk-dependent test added.
- **M50 – M55 (maintenance, prikk 0.58.0, released 2026-11-18): recovery works on prikk 0.58.0 as it did on 0.57.0, and the test-only prikk is 0.58.0.** prikk 0.58.0 ships three changes inklkunn asked for (asks 3, 4 and 5); on the 0.3.0 candidate the whole workspace had 23 failing tests, all in recovery, and **one was a defect of 0.3.0 against the current prikk** (IS-20): `unlock --yes` is refused for a lock whose holder's liveness is unknown (an empty lock; a lock written by an older prikk, which recorded no start time), so recovery stopped at `clear-locks` and the wiki stayed flagged (it failed closed; the way out was a manual `prikk unlock --force`). **Recovery now clears each stale lock with `prikk unlock --lock <path> --force` on the lease record's word, on every prikk from 0.54.0 on** (measured on 0.54.0, 0.55.0, 0.57.0 and 0.58.0: `--force` is the only form that clears every case on all four); the plan no longer promises a stop at a holder prikk calls running, because the lease record decides (PL-8), and every other guard stays (the lock is held, of a kind an acceptance leaves, inside the wiki's own `.prikk`, no foreign process in the repository); an empty lock is still never cleared by recovery. **The cleanup-pending state** (a `seal` killed after it published): `status --format json` now reads it on 0.58.0 and carries `queue.already_sealed`; recovery requires that block to be the history's tip, the queue to be the tip block's patches and `doctor` to name the cleanup, else it stops with nothing done, and its decision is the same on 0.57.0 and 0.58.0. **The metadata-debris notice** is `info` on 0.58.0 and is recognized at either severity. `PRIKK-VERIFY-REF-PUBLICATION-IN-FLIGHT` (`info`) is read by nothing that acts; inklkunn never runs `sync seal`, so prikk's residual for it does not apply. The test-only prikk in CI and the release is **0.58.0** (checksum measured against the published `.sha256`); the floor stays 0.54.0, and 0.57.0 stays in the architect's gates. The ledger (v1.8), `docs/UPSTREAM.md` and `docs/RECOVERY.md` say so by version; `EXPECTED_SKIPS` is 321 (three new prikk-dependent tests). **The lead's runtime line stays *prikk 0.54.0 or later*, and it holds for 0.58.0.**

## [0.2.0] — 2026-11-04

**M2 — propose and accept.** People sign in, propose changes to pages, review them, and a maintainer accepts them into the
wiki's signed history. Accounts come into being by the operator's invitation (`inklkunn account invite`), or by joining
where the server allows it (`INKLKUNN_JOIN`, default `off`); sign-in is a local password or an OpenID Connect provider. A
proposal is written through a form that needs no script — a whole page, a section, a paragraph, or a new page (every link
to a page that does not exist leads there) — and its page shows what changes, word by word. Reviewers comment, approve or
ask for changes (nobody decides on their own proposal); accepting seals the change into the history with the wiki's key,
shows it on the page, and checks the history again. A proposal whose base moved is re-authored without its author; two
edits of the same paragraph stop with both texts side by side. The same through a write API with scoped tokens
(OpenAPI 3.1). Also: undo as a proposal, an inbox and following, quotas that refuse by name, recovery from a stopped
acceptance (`inklkunn wiki recover`, `docs/RECOVERY.md`), key rotation and retirement (`docs/KEYS.md`), participation
metrics (`inklkunn wiki metrics`), and the knowledge layer's files and checks without a surface yet.

**Before you upgrade or deploy.** The server now opens the key store and holds the means to sign (0.1.0's held none): keep
the operator's secret file readable by the service's user only (SECURITY.md), and **restart the server after the key store
first appears**. It must sit **behind TLS** (the cookies are `Secure`), and **declare your reverse proxy** in
`INKLKUNN_TRUSTED_PROXIES` (its own addresses only), or every visitor counts as one address and thirty bad passwords by anyone lock
every password sign-in for fifteen minutes. The store migrates itself from 0.1.0's schema at the first start; 0.1.0's key records open as they are.
**Not in this release:** the knowledge layer's pages (M3), governance and removal of content (M4: removal from a signed
history is lossy; do not host content you may have to erase). OpenID Connect has run against a stand-in provider and a
real browser, not yet against a third-party provider; no person who uses assistive technology has tested the site yet
(the about page says so); Japanese is a labelled preview. Runtime: prikk ≥ 0.54.0, bubblewrap and prlimit on the host
(curl for OpenID Connect), or the container image.

The entries below are in the order the work landed.

- **Proposals T2 (RFC 004 D-5; handoff 004): the block-aware three-way merge.** `inklkunn_markup::blocks` segments a body
  into its top-level blocks from the parser's own structure (paragraph, heading, list, quotation, table, code block, HTML,
  container, footnote), each with its `^id` (a trailing one on a paragraph, a line of its own after a table, code block,
  list or quotation) and its whitespace-trimmed text; a container is one block, and anything the parser consumes without a
  token (a link reference definition) is a block of its own, so only whitespace lies between blocks. `inklkunn_core::merge`
  merges three sides (base, tip, proposal) of a set of pages: pages by page id (an edit lands on the renamed file; removed
  on one side and changed on the other, two new paths for one page, and two pages at one path are overlaps), the
  frontmatter key by key (unreadable frontmatter as one unit), the body block by block (matched by `^id`, then by unique
  content, then by a bounded longest-common-subsequence alignment). A change on one side is taken, the same change on both
  sides once, anything else is an **overlap carrying both texts and where**; the code never resolves one, and two sides
  that add different blocks at one place overlap too. `MergeOutcome` is `Clean { pages }` or `Overlaps { overlaps }`. The
  measurement hook says, for each overlap, whether a line-level merge of the block would have been clean
  (`LineLevel`, `MergeOutcome::line_level_clean`), made with the same engine and no dependency, and never applied: on the
  spike's 21 overlaps it is 0. The 120 pairs of spike B are a committed fixture
  (`crates/inklkunn-core/tests/fixtures/merge-spike-b-pairs.json`, regenerated without prikk by
  `inklkunn-corpus merge-fixture`, which refuses to write if its replay of the generator differs from the report) and yield
  exactly 99 clean merges and 21 overlaps, the same verdict as the spike's own model on every pair. `tools/corpus` now
  measures with the product function (a workspace path edge to `inklkunn-core`) and reports the hook's count.
- **Handoff 004 T1: store schema 9, the proposal records.** Explicit migration from 8, tested on a copy built from
  `MIGRATIONS` up to 8 (and the migrated schema is compared with a fresh one): proposals, their revisions, the log of every
  transition, comments (with their anchors: a block's `^id`, or a quote selector and an ordinal), reviewers' decisions,
  acceptances and their results, intents and their completions, the wiki's lease holder, watches and inbox events. New ids
  are UUID v7 (`CommentId`, `DecisionId`, `AcceptanceId`, `IntentId`, `InboxEventId`). **Revisions, transitions, comments,
  decisions, acceptances, acceptance results, intents and intent completions are written once, in the database itself**:
  triggers abort an `UPDATE`, a `DELETE` and an `INSERT` over a key already taken, counting every unique key of a table (a
  replacing insert on the decisions' second key, one per reviewer per revision, removes a row without firing a delete
  trigger). The memory store refuses the same writes through the trait; one suite runs on both. An acceptance and an intent
  end by a second record, so nothing is updated; a retry of an accept of the same revision finds the pending or sealed
  record and starts nothing (CON-6), and a failed one does not stand in the way. **A draft is its author's alone, in the
  store**: every read takes the viewer, and a proposal that was never submitted (a withdrawn draft included) is absent to
  anyone else; it is a working copy replaced by each save and turned into revision 1 by the submission, so saving does not
  use up the revision quota.
- **Handoff 004 T1: `inklkunn_core::proposal`.** Create (the base from `Storage::views` through the read service: the
  view's state id and the block it belongs to), save and resume a draft, submit, revise, comment, decide (one per
  reviewer per revision, on the latest), ask for a revision, decline, withdraw, supersede, and the reads. **The state
  machine** (`proposal::machine`) names every transition and every other is refused (`NotInThisState`). Every act is
  authorized first through `authorize()` (propose on each page touched, comment, review, accept); only an account acts;
  a proposal of another wiki is as absent as one that does not exist. Refusals are typed (`ProposalError`) and carry no
  path or text; the glossary words arrive with the pages (T3). **Quotas** (`QuotaConfig`, the RFC's defaults, halved for
  an account in its first week): open proposals, revisions per proposal, proposals per hour per principal and per wiki,
  accepted bytes per day, the acceptance queue; a refusal names the limit and carries the allowed value, the current
  one, what was asked and when it resets (rolling windows). **Participation metrics** (`proposal::metrics`) are computed
  from the records alone: proposals by state, medians to the first review and to a decision, acceptance and decline
  rates, distinct and first-time proposers, reviewers per proposal; drafts are in no figure and a proposer's decision on
  her own proposal is not a review. Tests: one invariant suite per record family on both stores; every sequence of up to
  four acts (three on SQLite) held to the state machine; every quota at its boundary; drafts invisible to other accounts;
  reopen persistence; the metrics against a hand count.
- **Handoff 004 T6: undo as a proposal, the inbox and following, the flags (RFC 004 D-8, D-9, D-10).** *Store schema
  10*: `proposal_rollbacks` (a proposal is a rollback from its creation, in the same step, and the block it undoes is
  written once; the migration from 9 adds one table and changes nothing), `ProposalStore::create_rollback_proposal`,
  `rollback_of` and `revision_flags` (the flags of the latest revision of each proposal asked for, in one step).
  **Propose a rollback**: `ReadService::rollback_plan` computes the inverse of a change at content level (one `show`,
  two `cat`s per page): the pages as they were before it, byte for byte, a page the change created removed, one it
  removed written again, one it moved put back. The plan is written against the *undone block* (its state and id are the
  proposal's base), so the merge reads it as "take back what this block did": later edits elsewhere on a page stay and a
  later change to the very text is an overlap for a person, and the message's `Base:` trailer names the undone change.
  A rollback of a rollback restores the change because an accepted rollback is a change like any other. What cannot be
  undone says why (the first change, a file that is not a page, text that is not text, more than 200 pages, a change
  that left the pages as they were). `ProposalService::propose_rollback` plans, opens and submits it (authorized before
  the repository is asked); `create_rollback`, `rollback_of` and `RollbackSource` are the parts. **The inbox**
  (`inklkunn_core::notify`, `inbox`): the proposal service, given a `Notifier` (`with_notifier`), tells the proposer of
  a review, a decline, a request for a revision and a supersession, the people who held a proposal (those who may
  accept, and those who reviewed or commented) of its withdrawal, the author of a comment replied to and the proposer
  of a comment on their proposal, and each account a comment mentions by sign-in name (`@name`; at most ten; the writer
  never learns whether a name exists). Telling is best effort and counted (`Notifier::failures`); an act never fails
  for want of an inbox record. **An event is ids and a kind** and is made only for someone who may read the proposal
  now; the inbox then reads what it is about *as the person who opens it*, so an event about a wiki that stopped being
  theirs to read is one sentence that names nothing. `Notifier::accepted` and `Notifier::page_changed` are what the
  acceptance calls after the seal (a watch is told of a change that is in the history and of nothing else). Channels
  are a trait (`Channel`) with the in-app inbox as its one implementation. Watching a page or the pages under a title
  (`Inbox::watch`, `unwatch`, `followed`) needs the right to read it and an account, and is bounded (500). **Flags**:
  recent changes carry the accepted revision's *minor* (real now) and *machine-assisted* flags
  (`ReadService::with_revision_flags`), filter on them (`minor`, and `automated`, which now covers what the service
  made itself and what a machine assisted; a filter the records cannot answer is refused, never answered as if nothing
  were flagged), and label machine-assisted content with the person who accepted it. *Web*: `/-/inbox` (an account
  is needed and said in words; each kind of event a sentence in the reader's language, other people's text escaped;
  mark everything read and stop following are `POST`s from this site), `POST /<slug>/-/watch/<Title>` (the generic
  not-found page for a wiki the visitor may not read, then an account, then a page the account may read), the *minor*
  choice and the labels on the changes page, `minor=` on the feed and the API (`minor`, `machine_assisted` in each
  item, drawn in the OpenAPI document), `<category term="minor|automated"/>` in the feed. Forty-one catalog
  messages in English and the Japanese preview, with their glossary rows; three existing messages say that the
  *automated* filter covers machine-assisted changes too. Tests: the inverse on exact text (multibyte, CRLF, no final
  newline), a creation, a removal, a move and a rollback of a rollback; every refusal; the events of every act and who
  is not told; a wiki restricted after the event; watches fired by the acceptance's function only (against a channel
  that remembers); the flags on both stores, in the list, the feed and the API; the migration from 9; the structure
  rules on every new page state in both languages; the route-enumeration harness over the new routes.
- **Handoff 004 T3: the propose form, the proposal's page and review (`inklkunn_web::proposals`).** Routes under
  `/<slug>/-/proposals` and `/<slug>/-/discussion/<Title>`, each registered with the action its handler authorizes
  (`propose`, `comment`, `review`, `accept`), and every one begins with the wiki's read check, so a wiki the visitor
  may not read, a proposal of another wiki and a draft that is not the visitor's own are the one not-found page. The
  **form** (a page, a section by its heading, a part by its position, or a new page; the page view and the page that
  is not there link to it) holds the current text, a summary (required, at most 120 characters), sources, and *Preview*,
  *Show changes*, *Save as draft* and *Submit*, all server round trips and none needing a script; a section or part goes
  back into the **base text the form was opened on** (so the page may have moved since); a page keeps its own line
  endings (a browser sends CR LF whatever the page had). **Sizes are judged before anything is parsed** (a page over
  1 MiB, a proposal over 2 MiB, a body no form can be); the keys the service owns (`kind`, `visibility`, `system`) are
  refused when a proposal changes them unless the principal administers the wiki; a new page's title goes through
  `title_to_path` and a refusal names the rule, never the path; the linter's findings are suggestions on *Preview* and
  *Show changes*. Everything wrong is said at once on the form, with the person's text still in it, and a refused
  submission leaves no draft behind. **The proposal's page** shows its state in the glossary's seven words, who
  proposed it, what it changes page by page and part by part (the history's line diff and word marks over
  `inklkunn_markup::blocks`), the thread with comments anchored to parts, each decision with the revision it is bound
  to ("on revision 1", and a note once a newer revision exists), and the actions the viewer's role and the state allow.
  A comment's anchor (the part's `^id`, else a quote with its surroundings and position) is **re-anchored every time
  the page is drawn** and shown as *orphaned*, with the text it was about, when nothing matches. Decline, withdraw and
  ask for a revision are thin forms with a required reason; *Accept* is a form whose answer says it is **not available
  yet** (`review::accept` is the one function the acceptance replaces; `AcceptOutcome` and `render_accept_outcome` hold
  the words for every outcome of an acceptance). A page's discussion lists the proposals that change it with their
  threads. An anonymous visitor is told in words that proposing needs an account. **Words:** a catalog entry in English
  and Japanese (preview) and a glossary row, in the same order, for every state, outcome, named limit, refusal, label
  and suggestion; the concept rows for proposal, held for review, accepted and declined are now in use, and draft,
  needs a revision, withdrawn, superseded and orphaned are added. Additive changes outside the crate: `Services`
  gains `proposals`, `accounts` and `acceptances`, `ReadService` gains `source_at` (a file at a block) and `preview`
  (source text drawn and sanitized as the page would be), and the binary builds the service. The route table's unit
  test and the route-enumeration harness now hold the proposals' writes to their actions; the structural harness
  runs 49 more states, both languages.
- **Handoff 004 T4: acceptance under the lease (RFC 004 D-4, D-6, D-14).** *Store schema 11*: the message an
  intent means to seal (`intents.message`; the facts a seal is bound to and the reconciliation compares are read from
  it, so a later rename of a person changes nothing), `wiki_flags` (the recovery flag: set once, the first reason
  stays, cleared by recovery), `proposal_overlaps` (both texts of every overlap, written once), `system_acts` and
  `system_act_ends` (the service's own changes, which have no proposal; written once), `ActStore`,
  `AcceptanceStore::pending_acceptance` and `sealed_acceptances`; the migration from 10 adds tables and one column and
  changes nothing. **The write lease** (`inklkunn_core::lease`, `inklkunn_signer::lease`): one writer per wiki across
  processes (the per-wiki `flock` of the 002 corrections, held for the whole act, so the command line and a running
  server exclude each other), a fair in-process queue of at most 64 waiting per wiki, a bounded wait after which the
  waiter is told *busy* with how many acts are ahead and an estimate from what leases of that wiki have taken, and a
  durable holder record written at the take and cleared at the release (a record of another holder found at the take
  is a holder that died). The acts inside a lease on one thread (the signer's `accept`, the export, the checkpoint
  refresh) *borrow* it (`Signer::with_leases`, `Maintenance::with_leases`, `WriteLease::scope`): `Accept` is
  unchanged. It blocks the calling thread, as every service here does; there is no async runtime in the crate.
  `WikiLeases::export_archive` and `refresh_checkpoint` take the lease. **Acceptance** (`ProposalAcceptor::accept`):
  `authorize(_, accept, proposal)` first, before the lease; the lease; the guard against an unfinished earlier act;
  the tip read again through `Storage::views`; the revision as it is when its base is the tip, else re-authored by
  the merge against the tip (only the pages whose text differs there are written, a rename the tip can still carry
  out stays a rename); on an overlap both texts are recorded on the proposal, which needs a revision, the proposer is
  told and nothing in prikk changes; else the acceptance record (*pending seal*, with the digest of the files) and
  the intent, both **before** `Accept::accept`, which reads them back through `StoreLedger` (nothing is kept in
  memory between the records and the signer). The signer's outcomes are read as typed: *sealed* (ids recorded,
  proposal accepted, caches forgotten, reconciliation run, lease released, then the proposer and the watchers told
  and the title index and verification asked for through `AfterSeal`), *nothing happened* (the record says *failed*
  with a fixed word, the intent is abandoned, the proposal stays open), *queued*, *worktree dirty* or *sealed but
  unconfirmed without ids* (the record stays pending, the intent open, the wiki is flagged *needs recovery*, writes
  are refused with the word, reads are served, and nothing is committed again); a seal that could not be confirmed
  but has its block is recorded as sealed and flags the wiki for a look. A retry finds the record and answers
  `AlreadySigned`; a retry behind the first waits and finds it. A maintainer accepts their own proposal only in a
  wiki with fewer than three; the accepted-bytes quota and the queue bound refuse by name. `^id`s are attached to
  commented blocks that had none in the same change (CM-5; paragraphs, tables and code blocks, each checked by
  reading the page again). A proposal created as a rollback is signed as `Kind: rollback`. **One path**:
  `SystemActs` (authorize as the system principal, lease, record, `Accept`, end, reconciliation) is how
  `import-folder` and any system change are made; `run_import` takes it, and `ImportLedger` is gone (the signer's
  guard reads the store). Tests: the lease on its own (queue order, bound, estimate, the other process, the holder
  record, export and refresh), the acceptance against an in-memory repository and a scripted signer (every outcome,
  the race, the retry, the quotas, the flag, ids, who is told), the sides of the merge, and eleven against a real
  repository (`tests/acceptance.rs`) including the reconciliation finding nothing after every kind of act.
- **Handoff 004 T4b: Accept on the web, and the creation of a wiki is a recorded act.** *The web*: `Services` gains
  `acceptor` (`Option<Arc<dyn Acceptor>>`; `ProposalAcceptor` implements the trait; `None` is a build that does not
  accept, and the page says so, as before) and `acts` (the recorded overlaps). The Accept form posts the revision
  it shows; after the checks that precede an acceptance (a form from this site, an account, a proposal the visitor
  may read, the `accept` action) the handler asks the acceptor on a blocking thread, and **every** `Accepted` and
  `AcceptFailure` is a page in the words of RFC 004 D-12 (the match is exhaustive): *signed into the history* (also
  for a retry that finds the record), *stopped: changes overlap*, *not allowed* (a proposal the acceptance cannot
  find looks exactly the same), *the wiki is busy* (with the depth, and `Retry-After` from the estimate, never a
  depth of zero), *the wiki needs recovery*, *refused: the named limit*, and for the rest a fixed word each: *not
  signed: the history refused it*, *too large to sign now*, *this revision is being signed*, *nothing to change*,
  *could not be done now*, *the result is not certain* (the records failed after the change may have been made).
  A missing or unreadable revision is a refusal in words and asks nobody. Nothing of prikk's text, a path or a cause
  is on a page; operators get it through `services.log`. A proposal that *needs a revision* shows the overlaps its
  acceptance recorded, both texts side by side in a table (the wiki's now, the proposal's), for the revision they
  were found for. 27 catalog messages (English, Japanese preview) with glossary rows; the structural harness
  draws the seven new outcome pages and the overlaps, both languages. The binary passes `acceptor: None`: sign-in is
  not served, and the server holds no write signer. **Creation**: `create_wiki` (and `create_wiki_observed`, and the
  start-up sweep) take an `ActStore`; once the wiki's record is stored (the act's table refers to it) the first
  change is kept as the sealed `Kind: system` act `SystemActs` writes (a new step, `CreationStep::ActRecorded`, after
  `Stored`), so a production reconciliation no longer reports the first block as an unrecorded system change. A
  creation killed between the record and the act is made whole by the sweep, which writes the act from the history
  before it removes the mark (and keeps the mark when it cannot); `CreatedWiki::first_change_recorded` says whether
  the act was kept. Tests: every outcome in both languages, the revision field, nothing run for a visitor who may
  not accept or a form from elsewhere, the log, the overlaps; the creation against a repository double (steps, the
  act, the kill after the record, a store that cannot take the act, the sweep's refusals), and against a real
  repository (the reconciliation of a created wiki, the kill test over the new step).
- **The write API (handoff 004 T7; RFC 004 D-13; API-03 … API-05).** `POST` under the versioned path
  `/{slug}/-/api/v1/`: `proposals` (open one: a draft, or sent for review at once), `proposals/{id}/draft` (save),
  `…/submission` (send a draft), `…/revisions`, `…/comments`, `…/decisions`, `…/acceptances`, `…/declines`,
  `…/withdrawals`, and `GET proposals/{id}` (the proposal and the base to write against). Each is registered in
  `routes.rs` with its `Action` (the one its description names, so the router and the document cannot say two things),
  and appears in the OpenAPI document, which now has request bodies, an `If-Match` header, the scope each needs
  (`x-inklkunn-scope`), a bearer security scheme and the problems each can answer; the drift tests hold the table and
  the document both ways, for writes as for reads. **Each write names its base** in `If-Match`: the proposal
  revision's `ETag` (`"<id>-r<n>"`, `-r0` for a draft; one strong tag, never `*` or a list), or for a new proposal
  the `state_id` of the view's tip (now in the read API's `tip`). No header is `428 base-required`, a tag that is not
  one is `invalid-parameter`, and a base that is not the current one is **`409 stale-base`** carrying the current
  value; nothing is recorded. **Credentials**: a request that presents `Authorization: Bearer …` is the token's
  account with the token's scope whatever cookies it carries, and a token that does not authenticate is `401
  invalid-token` (the header says it was presented), before any wiki is looked at; a request with only a session cookie
  must pass the pages' same-site check and send JSON, which a form cannot; none is needed for a token. The web layer
  still never makes a principal: `Identify::principal` is the seam, now documented to resolve the bearer token
  (the binary's implementation over `Authenticator::principal_for_token` comes with sign-in; `AnonymousOnly` stays
  until then). **Order of the checks** (each stops the request and none depends on a fact a caller must not learn):
  credential, wiki (absent and unreadable are the same `404`, byte for byte), an account (`401
  authentication-required`), the action for this principal (a token's scope intersected with the account's role, AZ-3:
  a `propose` token is `403 forbidden` at `accept` whatever its account is, before the body is read), the base, the
  body. **Bodies** are JSON objects, bounded before a byte is parsed (a declared length over the bound is refused
  unread; the bound is the form's texts, six bytes a byte, for a proposal and for a comment or a reason), read
  strictly (an unknown, repeated, missing or mistyped member is `400 invalid-body` naming it, at any depth), and the
  texts are carried as they are; the pages follow the proposal form's rules (a page over 1 MiB or a proposal over
  2 MiB before the parser, the keys the service owns, a title that is taken, a path inside `pages/`). **Refusals** are
  problem details with stable `type`s (eighteen new: `authentication-required`, `invalid-token`, `forbidden`,
  `base-required`, `stale-base`, `invalid-body`, `body-too-large`, `unsupported-media-type`, `unacceptable` with a
  `reason` word and the pages' own sentence, `not-in-this-state`, `already-decided`, `refused-limit` with the limit's
  name, `allowed`/`current`/`asked` and `reset`, `busy`, `needs-recovery`, `overlap`, `nothing-to-change`,
  `acceptance-in-progress`, `acceptance-failed`), each with a catalog entry and a glossary row; a quota that waiting
  lifts carries **`Retry-After`** (a rate: the seconds to its reset; a full queue; a busy or recovering wiki), one that
  waiting cannot lift does not. Problem bodies now write `<`, `>` and `&` as escapes like every answer of the API.
  `Services` gains `acceptor: Option<Arc<ProposalAcceptor>>`. Tests: the document names every write (and drift both
  ways, and a write guarded by another action is drift), every endpoint is in the route registry and the
  enumeration harness walks the writes, the stale base (new proposal, revision, decision, draft), a token with
  `propose` cannot accept, `Retry-After` on a refused rate, a private wiki's writes answer `404` as an absent one
  for four kinds of caller, multibyte JSON round trips, hostile content is data, the bounds, the strict body, the
  same-site check, and an acceptance through a real `ProposalAcceptor` over a scripted signer.

- **Proposals T5 (RFC 004 D-7; handoff 004): recovery and the kill test.** *Two reads in the driver and the signer.*
  `Storage::status` (the read driver's ninth verb: a flat cost rule, measured at 2 MiB on 3,000 pages; `status-report-v1`
  pinned; the queue's patches with their messages and operations, the torn bytes at the end of the log, the interrupted
  states; a report of another schema is refused, one of another shape or that disagrees with itself is `Damaged`; the
  default method fails closed, so a storage that cannot report is never taken for one that found nothing). `doctor` and
  the lock listing have no JSON form, and the boundary gate keeps `doctor` and `unlock` out of the read driver, so they are
  `Witnesses` in the signer (keyless, read-only, cost rules for `doctor` as `verify`'s, `unlock` flat, `cat` as the read
  driver's) with strict readers that refuse a shape they do not know; unreached-object warnings are a note, never damage
  (ledger PL-12). *The signer's recovery operations* (`Recover`: `seal` alone on the one queued patch, `doctor
  --discard-damaged-commits`, `unlock --lock <path> --yes` for the five lock kinds an acceptance leaves, and putting a
  worktree back to the tip) are bound as an acceptance is: each is given a token naming a **recorded recovery act**, read
  back through the ledger, and does nothing unless the act is the wiki's, still open, and names this very operation;
  sealing is also bound to the pending acceptance or system act whose change is queued (its message, its base, and its files
  by the digest, with the renames' order proven, because prikk lists them sorted); and none runs unless the wiki's write
  lease is lent to the calling thread. **A lock's liveness is decided by the lease record, never by prikk's process check**
  (ledger PL-8): the listing's `liveness` line is read, kept in the plan and used for nothing. *The procedure*
  (`Recovery::recover`, at start and on demand, `RecoveryMode::PlanOnly | Run`): under the lease, the witnesses are read
  (the flag, the open intents, acceptances with no end with or without an intent, system acts with no end, the record of a
  holder that died, `status`, `doctor`, the locks, the history, the worktree, and processes of somebody else's that may be
  working in the repository), a pure function makes the plan (`recovery::build`: steps in order, or a *stop* with a fixed
  word), the plan is recorded as a recovery act before any step and every step is an audit record before it is taken. A
  queued patch that is the change of the unfinished act is sealed alone and its records ended; a commit prikk calls torn
  is discarded and its act ended as failed (`interrupted`) with its intent `discarded`; stale locks are cleared first;
  a worktree that is not the baseline is put back; then `verify`, the reconciliation, and the flag is cleared. **A sound
  queued patch that matches no recorded act is a stop, not a discard**: prikk 0.55.0 has no verb that removes one
  (`--discard-damaged-commits` answers an acknowledged commit the log no longer holds soundly and refuses over anything
  else), and sealing it would put an unaccepted change in the history. *The surfaces:* `inklkunn wiki recover <wiki>
  [--plan]` (the plan alone changes nothing and writes nothing; a stop is exit 1) and a recovery of every wiki that needs
  it in the start-up work, before anything is served; a wiki that stays flagged serves reads and refuses writes with the
  word. *API and records:* store **schema 12** (`recovery_acts` and their ends, written once, with the triggers of the
  acceptance records; a version 11 database migrates with its data) and `AcceptanceStore::{pending_acceptances,
  acceptance_entry}`; `ProposalAcceptor::with_observer` and `AcceptStep` (the nine steps of D-4, observed and nothing
  more; nothing in production sets one); `words::INTERRUPTED`; `WikiLeases::holder_name`. **The kill test**
  (`inklkunn-signer/tests/acceptance_kill.rs`: the one crate besides the driver that may spawn a process, with a
  dev-dependency on core): the acceptance runs in a child process that is `SIGKILL`ed at each of D-4's steps and at
  each prikk call of the signer's write sequence, held by a stand-in `prikk`; after each of fourteen kills a fresh
  recovery leaves `verify` green, exactly the expected blocks in `log`, the acceptance record and the intent
  consistent with them, the plan recorded and ended, the reconciliation clean, and the wiki taking writes (a retry of a
  sealed acceptance seals nothing twice). Also tested against a real repository: a planted queued patch that no intent
  describes (a stop, the repository untouched), the same torn (discarded and reported), a planted lock whose recorded
  pid this namespace shows as alive (cleared all the same), a lock of another kind (a stop), recovery refused without the
  lease, a step that fails (the flag kept, the plan ended as stopped), an interrupted recovery, a doctor report of an
  unknown shape.

Handoff 004 T8 (RFC 004: proposals).

- **The participation metrics are exposed.** `inklkunn wiki metrics <wiki> [--days N | --from T --to T]` prints one JSON Lines record
  on standard output (`Metrics::json_line`: the wiki's id, the period, the proposals by state, the medians, the acceptance and
  decline shares as `{num, den}`, the proposers and the reviewers per proposal; an absent figure is `null`), after an audit event
  begins the act; `operator_metrics` is the command line's computation (no principal; the same figures as the service's).
- **Threat model v0.2.** The write path (the lease, the intent journal, the overlap rule, recovery and its recorded acts: C-1g – C-1k),
  the write API's scope ∩ role rule, the proposal quotas and the verification claim (C-3b, C-9d), RR-9 – RR-11, and the
  verification record §7.2 (what carries each item and what does not).
- **Two retired words.** *conflict* (コンフリクト) and *merge* (マージ) join the retired-words table; the one message that said
  "Nothing was merged" says "Nothing was changed".

Spike C, the measurement tool (RFC 005 part 1; no product crate changes).

- **`inklkunn-corpus claims`** (`tools/corpus`, see `CLAIMS.md`): `plan` pins the newest N revision ids of listed public-wiki
  articles (ids and parent ids only, through `curl`, one request a second, no editor identity requested), `get` fetches exactly those
  ids into a cache outside any repository and counts the ones deleted upstream, `convert` runs wiki-commons' converter as a
  subprocess, `replay` walks each history through `inklkunn_markup::blocks` and `inklkunn_core::align_blocks` and writes one event
  per edited block (metrics, never text), `pool` draws the seeded, language-balanced, per-article-equal items the two labellers see,
  and `measure` computes M-1 … M-6 (and M-2b, Cohen's kappa) from their labels. `inklkunn-markup` is a workspace edge of the tool.

Knowledge layer K-T1 – K-T4 (RFC 005 part 2, D-1 … D-6, on part 1's decisions D-1 … D-4; `inklkunn-core::knowledge`; no new crate, no new dependency).

- **The two files and their reader (K-T1).** `knowledge/claims/<id>.yaml` and `knowledge/sources/<id>.yaml` as values (`Claim`,
  `Source`), read in the frontmatter's plain YAML subset on `inklkunn_markup::frontmatter` (no anchor, no tag, no repeated key,
  flow mappings included) and written back in one canonical form (`to_yaml`; the lists in one order). The enumerations are
  closed (`bearing` is `direct | partial | indirect`), a key the format does not have is refused, a number is refused wherever
  it stands (dates and years are text), and nothing is read from a file that is not wholly well formed. `judged_on` is the SHA-256
  of an expression's block text as `inklkunn_markup::blocks` trims it, by one function (`block_digest`), tested on English and
  Japanese against digests computed outside the product.
- **Validation at acceptance (K-T2).** Before the signer is asked, a change that touches `knowledge/` (or lands on a tip that has
  knowledge files) is judged on the files as it would leave them: the schema and ids, every source and claim a file names present
  and readable in the same view, every anchor naming a page and a block the result has once, no key only the service writes
  (`kind`, `visibility`, `system`) changed beside it, a removed file not still named, and a claim left pointing at a block the change
  took out. The refusal is typed (`AcceptFailure::KnowledgeInvalid`, the word `knowledge-invalid`), names each file (escaped as the
  import escapes a name) and the rule, never what the file said; no acceptance is recorded. A wiki with no knowledge layer (the `knowledge/.keep` every new wiki has is no knowledge file) pays one
  `tree` call; otherwise the tip is extracted once. Files that were already invalid, and not touched, do not hold up other changes.
  The accept page has its own outcome (*Not signed: a claim or source file is not acceptable*), the write API its word.
- **A seventh health list, *Knowledge files that cannot be read*.** `-/health/knowledge-files`, the API's `health?list=knowledge-files`
  (rows: the file's repository path as `title`, `rule` as a code, `action` `fix-or-remove-file`), catalog entries in English and
  the Japanese preview with their glossary rows, the structural scenarios (listed and empty) and the OpenAPI shapes. A repository
  that already holds invalid files serves its pages all the same, and no claim is read from them.
- **The knowledge files in the merge (K-T3).** RFC 004's merge gains a third file family: `expressions` matched by anchor,
  `relations` by `(type, claim)`, `sources` by source id, a source link merged by its keys, the standing one value; a value changed
  on both sides is an overlap with both texts (`Place::Knowledge`), an entry one side removed and the other changed is one, and
  nothing is lost. A file one side left alone is taken as written. The corpus: 324 hand pairs (306 clean, 18 overlaps) and 216
  pairs derived from spike C's replay facts (209 clean, 7 overlaps), the counts held by a test, a lost-nothing rule and an oracle
  checked on every pair (`tests/fixtures/KNOWLEDGE-MERGE-CORPUS.md`).
- **The derived knowledge index (K-T4), store schema version 13.** Claims, sources, relations, expressions with what each block
  is now, and per link (and per standing) whether it was judged on the wording the claim has now (`current` or `earlier`), built
  in the same pass over the same `extract` as the title index (one extract serves both), stored in seven derived tables (migrated
  from 12, dropped and rebuilt with the rest of the derived store, a count that says an index is whole), bounded by the walk's
  entry bound and the file size, and asked for by `ReadService::knowledge_index`. A tip whose knowledge directory is over the
  bound still serves its pages.
Corrections from the review of 2026-10-31 (handoff 004, P4, P5, P8, P9, P11, P12; handoff 003 T1, T2; spike K1).

- **P4 — every path is checked in the proposal service.** Every file path and both ends of every rename must be a `.md`
  file inside `pages/` (`Invalid::PathOutsidePages`); a path that is not in the repository at the proposal's base is a new
  page and must be exactly what its title gives, `title_to_path(path_to_title(path))` (`PathNotCanonical`); a new path may
  not collide with a page that stays, or with another new path, by `collision_key`, and a rename may not land on a page that
  stays (`PathCollides`). The rules hold for a draft, a submission, a revision and a rollback plan alike, and the base is read
  through `BaseSource::page_paths` (one `tree`). The form and the API keep their checks as the first line; the API's reasons
  are `path-outside-pages`, `path-not-canonical`, `path-collides`, and the catalog gains `invalid.path_collides`.
- **P5 — the owned-keys rule lives in the service.** `kind`, `visibility` and `system` are checked in `ProposalService`
  (`proposal::files`) on every edit, removal, rename and rollback plan: removing or renaming a page that carries one counts as
  changing it (`ProposalError::OwnedKeys`, API reason `front-owned`), and information at the top of a page that cannot be read
  is refused (`Invalid::FrontUnreadable`). Owned keys stay administrators' alone, **except `kind: redirect`** (ruling D8): a
  page may become a redirect, or stop being one, for anyone who may propose. The form and the API use the service's rule
  (`changed_owned_keys`, `front_keys`) for their first-line check, so there is one rule.
- **P8 — the creation act and the wiki record are one transaction.** `ActStore::insert_wiki_with_creation_act` stores the
  wiki's record and its sealed creation act together, on both stores (one SQLite transaction); a kill leaves both or neither.
  `CreationStep::ActRecorded` and `CreatedWiki::first_change_recorded` retire (the creation is complete at `Stored`), and the
  sweep's repair of a missing act stays as the second line, for a wiki an earlier build stored in two steps.
- **P8 (D9) — a proposer's own approve or request for changes is refused by name.** `ProposalError::OwnProposal`, the API's
  `own-proposal` problem type (403), and the page's words (`refused.own_proposal`; `problem.own_proposal.*`); a comment on
  one's own proposal stays.
- **P8 (D3) — the operator's way out of a stop on a queued patch that matches no intent** is `docs/RECOVERY.md`: how to look
  (read-only commands), what to keep, why recovery will not seal or discard it, when prikk 0.57.0 lets the operator discard it
  (PK-43), a new wiki from an export if writes cannot wait, and the actions that must not be taken.
- **P9 — maintenance goes through the wiki leases.** The command line's checkpoint refresh and archive export take the wiki's
  lease (the holder record, the queue) through `WikiLeases::refresh_checkpoint` and `export_archive`, and wait their turn behind
  an acceptance; the start-up refresh leaves a wiki alone that still needs recovery and says so.
- **P11 — abuse bounds.** A per-principal comment quota (`comments_per_hour_per_principal`, 60, half for a new account;
  limit `comments-per-hour-per-principal`); at most 10 mention events (`MAX_MENTION_EVENTS_PER_HOUR`) one actor may send one
  recipient in an hour, the rest dropped and counted (`Notifier::suppressed`); the per-wiki hourly proposals quota counts
  proposals **sent for review** (checked at the submit, not when a draft is opened), is not bound by and does not count
  reviewers and above, and its refusal shows the limit and not the count. The write forms take the raw body (`urlencoded::Raw`)
  and parse it after the checks (the site, the wiki, the account), no longer through axum's `Form` extractor; a parity test holds
  the parser to that extractor.
- **P12 — `PRAGMA synchronous = FULL`** is set explicitly on every SQLite connection the store opens, with a test.
- **Handoff 003 T1 — one RFC 3339 function.** The web crate's `time::rfc3339` is `inklkunn_store::record::rfc3339`, and the
  binary's `keys.rs` calls it; their tests stay.
- **Handoff 003 T2 — an export refused by a file system that cannot move without replacing says so.** `renameat2` answering
  `EINVAL` or `ENOTSUP` now reads "this file system cannot place the bundle without the risk of replacing an existing one".
- **Spike K1 — `align_blocks` is tool-only.** `inklkunn_core::align_blocks` is behind the non-default `measurement-alignment`
  feature, which only `tools/corpus` enables; the boundary gate lists it as a tool-only feature and refuses it in a product
  crate's dependencies.
Serving sign-in (the sign-in and acceptance handoff U1, U2, U4; handoff 004's P6).

- **U4: a real `Identify`, and the identity authority claimed once.** `inklkunn_web::AuthIdentity` replaces `AnonymousOnly` in
  the binary. A **session cookie** resolves through `Authenticator::principal_for_session` for a read and **only** through
  `principal_for_write` (the cookie and the session's CSRF token, checked together) for a write; a **bearer token** resolves
  through `principal_for_token` (a hashed lookup; scope intersected with the account's role); and **a request that presents a
  bearer token is judged by the token alone**: a token that is unknown, expired, revoked, of a disabled account or malformed
  is *invalid token* (a write) or an anonymous visitor (a read), never a fall back to a cookie the request also carries,
  and a valid one is not widened or narrowed by one. Another scheme in `Authorization` (a proxy's Basic) is not a token of
  ours and does not stop a cookie. `Identify` gains `session` (the live session for drawing a page; none for a token's
  request), `may_be_signed_in` (a cheap no-lookup answer) and `for_write` (`WriteIdentity`: a principal, *CSRF mismatch*, or
  *invalid token*). `serve` claims the `IdentityAuthority` once (`cli.rs`) and the authenticator keeps it (C7); the
  authenticator is built over the store with the declared trusted proxies (`INKLKUNN_TRUSTED_PROXIES`, which now also decide
  which address the sign-in throttle counts) and the audit sink. Tested for: cookie only, token only, both (the token wins),
  an invalid token with a valid cookie (refused; and not "forbidden" or "authentication required"), an expired session, a
  revoked token, an expired token, a disabled account, and a Basic header beside a cookie.
- **P6: one CSRF mechanism for every write a signed-in person can make.** A layer in front of **every route** of the
  application origin (`crate::csrf`; the only place it is decided, so a new route is covered the day it is registered) asks a
  request that changes something and carries a live session for the session's synchronizer token: the form's hidden field
  `csrf`, or the header `X-CSRF-Token` for a client that is not a form. It is checked **before any handler runs, so before the
  wiki is looked up**: the refusal (403, *the form has expired*; for the API a `forbidden` problem) is byte-for-byte the same for a
  wiki that is there, one that is private and one that is not there. The token of another session, an empty one, a prefix of the
  right one and none are all refused. The same-site check stays in every handler as the second wall. The posts that need no
  session token are listed in one place and each has its reason: the language form (a cookie of the visitor's own), and the
  three pages that make a session (sign-in, joining, an invitation), which carry a double-submit token in a `__Host-` cookie.
  The body is read in the layer only for a request with a **live** session (a stranger's flood costs a lookup, not a buffer).
  Every form the pages draw (proposals, comments, decisions, accept, decline, ask, withdraw, the inbox, the check-now
  verification, following, and the account page) includes `templates/csrf.html`; a structural rule over every page state
  (`form-token`, with planted failures) finds a form that does not. The write API asks `for_write` too. A test walks the route
  registry and posts to every write route with a live cookie and no token.
- **U1: the sign-in pages.** `/-/sign-in` (a sign-in name and a password; constant-work and throttled as built; the client
  address is the peer's, or the one a *declared* trusted proxy forwards, so a forged `X-Forwarded-For` buys nothing; the
  refusal is one sentence for a wrong password, an unknown name, a disabled account and a name nobody could have, and the
  pages are the same but for the typed name and the fresh token), `/-/sign-out` (a button; a form with the session's token),
  `/-/account` (the display name; the account's live sessions, newest first, with *End this session* each, the one in use marked;
  API tokens made with a scope and an expiry of 1, 7, 30, 90 or 365 days, **shown once** on a page that is never cached, listed
  and revoked), no script anywhere. The session cookie is `__Host-inklkunn-session`, `Secure`, `HttpOnly`, `SameSite=Strict`,
  no `Domain`. The banner names who is signed in and offers *Sign out*; a signed-out visitor is offered *Sign in* only where
  sign-in is served. A token alone has no account page and cannot make another token. The authenticator gains `sessions`,
  `end_session_of` (by a handle that is a piece of the stored hash, never the cookie) and `set_display_name`; the store gains
  `SessionStore::sessions_of` and `AccountStore::set_display_name`. 93 catalog messages in English and a Japanese preview
  (the glossary's rows in the catalog's order, five concept rows: account, sign in, session, invitation, API token); the
  structural rules and the retired-words test hold every new state in both languages.
- **U2: how accounts come into being (DR-11).** Store schema **14**: `invitations` and `invitation_uses`, **written once in
  the database itself** (triggers abort an `UPDATE`, a `DELETE` and an `INSERT` over a key already taken, counting every
  unique key), the link's secret kept only as its SHA-256, a wiki and a role together or neither, an end after the beginning,
  and one account from at most one invitation. Redeeming is **one store step** that checks the invitation, adds the account,
  grants the role it named (granted by no account: the operator did) and records the use, all or none: a taken name or a short
  password spends nothing, and eight threads opening one link make one account on either store. (Version 13 is the
  knowledge tables'; `MIGRATIONS` skips it here, and the migration-chain tests allow that one gap and no longer pin the schema
  number.) `inklkunn account invite [--role <role> --wiki <wiki>] [--days <1-30>]` makes a one-time link, seven days by
  default, and shows it **once** on standard output (under `INKLKUNN_APP_ORIGIN` when it is set; never in the audit trail or
  the error stream); `/-/invite/<secret>` is where the person who opens it chooses a sign-in name, a display name and a
  password (the form checks the invitation before it hashes anything, so a stranger's bad link costs a lookup), and is the
  same page for a link that was used, one that ended and one that never was. No password is ever sent or printed. The first
  administrator is made this way (`--role admin --wiki <wiki>`). `INKLKUNN_JOIN = off | provider | anyone`, **default
  `off`**: a first sign-in through the configured provider makes an account (for an organization's own provider; a public
  provider makes this open registration), and `anyone` also lets a person make a local account with a password at `/-/join`,
  throttled per client address; a joined account has no role beyond what the wiki gives everyone and the new-account quotas.
  Accounts are never matched or linked by e-mail address. The sign-in page shows only what exists: *Join* only where joining
  is open, otherwise the one sentence *Ask the person who runs this wiki for an invitation.* The seam for a provider is the
  next task's: an invitation names no credential. `account disable | enable <login or id>`, `account grant <login or id>
  <role> <wiki>` and `account revoke-grant <login or id> <wiki>`: **every act is audited before it is done** (an act the trail
  cannot take is not begun) and again when it ends, principal `system:operator-cli`; the store must exist (a typo in the data
  directory never makes an empty one).
Corrections from the review of 2026-10-31 (handoff 004, P1 – P3, P7, P8, P10).

- **P1 — an ambiguous `commit` is queued, never undone.** After a `commit` error the signer reads `status` before it touches the
  worktree (`Signer::after_commit_error`): a patch that is queued leaves the files exactly as they are and answers
  `AcceptError::Queued { step: "commit" }` (recovery seals it alone); nothing queued and nothing torn puts the worktree back, as
  before; a torn log, or a `status` that cannot be read, undoes nothing and answers `WorktreeDirty`. Before this, a `commit`
  stopped at its deadline (or over its output bound, or by its ceiling) *after* its patch was durable had its files put back,
  and the queued patch then matched no worktree: `seal-queued` and `restore-worktree` both refused and the wiki was flagged for
  good. Tests: the signer's `a_commit_that_fails_after_its_patch_is_durable_is_queued_and_its_files_are_left_never_undone` and
  `a_commit_error_with_nothing_queued_is_undone_and_one_with_an_unreadable_state_is_not`; core's
  `an_ambiguous_commit_is_queued_never_undone_and_recovery_seals_it` (a stand-in that runs the real `commit` and then fails);
  the kill matrix's `prikk commit #0 done` rows (the real `commit` ran to completion and its caller was never answered).
- **P2 — a retired key never freezes the wiki (DR-10).** What the check reads, in prikk 0.55.0's own output (measured; ledger
  PK-34): after `trust maintainer remove`, `prikk verify --format json` has `verdict.ok` false and **one** failed condition,
  `{"id": "publication-trust"}`, with every stage `evaluated`; `prikk verify` (text) prints `publication trust issues: N` and N
  lines of exactly `publication-trust [PRIKK-TRUST-PUBLICATION-UNTRUSTED]: <block|ref-state|ref-update> <64 hex> has no trusted
  MAINTAINER signature`, one for each block, ref state and ref update the removed key signed; `doctor` prints the same N as
  errors with the code `PRIKK-TRUST-PUBLICATION-UNTRUSTED`. **"Exactly and only by publication trust" is: the report is complete
  (no partial stage); its failed conditions are that one condition and no other; every `publication-trust` line is of that one
  shape and they are as many as prikk counts; every named block is in the history up to a tip the key record kept for a
  *retired* key when the rotation replaced it (handoff 002 C11), so a block newer than that point, or a third key's, is not
  excused; a ref state that follows a block follows an excused block; a ref state that follows no block (a branch's publication)
  is excused up to one per view, and ref updates (which prikk's reports give no link to a block) up to the number of ref states.**
  A retirement with no recorded point excuses nothing. Then an acceptance whose `verify` fails that way is **confirmed**
  (`Ok(SealedChange)`, not `SealedUnconfirmed { VerifyFailed }`), recovery's plan takes `doctor`'s publication-trust errors for a
  note instead of `DoctorTrouble` and its `verify` step passes with that note (`Recover::verify_after_retirement`, new, read-only,
  default "no"); the badge still says *Verification failed*, as DR-10 ruled. Any other failed condition, an unreadable line, or
  an untrusted block outside the retired key's point still stops. Tests: `signer/retirement/tests.rs` (every row of the
  judgement, no repository); the signer's `after_a_retirement_writes_continue_and_the_repository_still_fails_its_verification`
  (three acceptances after a retirement; prikk's own verify still fails; the canary for PK-34) and
  `a_second_failure_planted_after_a_retirement_still_stops_the_wiki` (a real block sealed by a stranger's key that is then
  removed from trust); core's `a_retirement_never_freezes_the_wiki_and_recovery_passes_verify_with_a_note` and
  `a_failure_the_signer_does_not_excuse_keeps_the_flag_even_after_a_retirement`. `docs/KEYS.md` says so.
- **P3 — recovery keeps the flag on disagreement.** The reconciliation step judges its findings against the act being finished:
  a finding that names the act's record, or a block of the act's view newer than the block the act was made on, **stops the
  recovery** (`Stopped { at: reconcile }`, the flag kept, the findings named by their audit words); a finding about an older
  block is reported (audit trail, `RecoveryReport::reconciliation`, the step's detail) and does not block; a base that cannot be
  found in the part of the history read stops it too. `Finding` gains `block_id`, `record_id` and `describe`. Tests (core's
  `tests/recovery.rs`): `a_disagreement_that_touches_what_the_act_did_stops_the_recovery_with_the_flag_kept` and
  `a_disagreement_older_than_the_act_is_reported_and_does_not_block_the_recovery`.
- **P7 — the inline reconciliation is bounded.** After a seal, the acceptance and the system act reconcile only the blocks of the
  act's view since the block the intent was made on (`reconcile::reconcile_since`, `ReconcileError::BaseNotFound`): the history is
  read from the tip as far as the base, the first read small and each four times larger; a record whose block was not read is
  not a missing block here. The records are still read in full (a store query; no prikk call). The full pass stays in recovery
  and on its schedule. Tests: core's `tests/reconcile.rs` (a bound too small for the whole history refuses the full pass and
  not the bounded one; a lost record for a block read is found, one far below the base is not this pass's to find; a base the
  view does not hold is an error) and `tests/recovery.rs` (`the_inline_reconciliation_reads_the_blocks_since_the_base_and_the_full_pass_still_finds_the_rest`).
- **P8 — recovery and acceptance edges (the parts the review listed for this change).**
  - *An unclean precondition is its own error and flags the wiki.* `AcceptError::Unclean { queued, detail }` (a patch is queued, or
    the worktree has changes, when the act begins and no record explains it) is settled as *incomplete*: the wiki is flagged
    `queued` or `worktree-dirty` and recovery looks first. It was `Refused`, which flagged nothing.
  - *The foreign-process witness stops every step.* A `prikk` or `bwrap` of somebody else's in the repository is the plan's first
    stop (`foreign-process`), before any seal, restore, discard or lock is attempted. Note for operators and tests: a process of
    another user that is a `prikk` or a `bwrap` and whose working directory cannot be read counts as foreign, as it did for
    locks, and now holds every recovery.
  - *A lease holder is named by pid and start time and an instance id.* `WikiLeases::new` records `<name>@<start time>-<random>`
    (`lease::instance_name`; `/proc/self/stat` field 22, and 64 random bits from the standard library's seeded hasher), so the
    record an earlier process left under the same pid is another holder's and a holder that died, not this process's own.
    `recovery_guard` also sees pending acceptances, whether or not their intent was written.
  - *`is_lent` also requires the lease to be held.* Every in-process turn has a generation; a loan (`LeaseScope`) records the
    generation of the lease it was made under and counts only while that turn is the one held (a leaked scope no longer lets an
    act on that thread believe a lease it does not hold, after the lease or after another lease of the same wiki).
  - *The `AlreadySigned` path settles the proposal.* A retry that finds a sealed acceptance of a proposal still *held for review*
    marks it accepted (by the acceptor of the sealed acceptance) before it answers.
  Tests: signer `a_loan_is_good_only_while_the_lease_it_was_made_under_is_the_one_held`; core `lease/tests.rs`
  (`a_holder_is_named_by_its_pid_and_start_time_and_an_instance_id_…`), `recovery/plan/tests.rs`
  (`a_foreign_process_stops_the_seal_the_restore_and_the_tail_too`) and `tests/recovery.rs`
  (`an_unclean_repository_at_the_start_of_an_acceptance_flags_the_wiki_and_names_what_it_found`,
  `a_foreign_process_in_the_repository_stops_every_step_of_a_recovery_not_only_a_lock`,
  `an_acceptance_with_no_end_blocks_the_next_act_even_when_its_intent_was_never_written`,
  `a_retry_of_a_sealed_acceptance_settles_a_proposal_still_held_for_review`).
- **P10 — the kill matrix reaches inside prikk.** `tests/acceptance_kill.rs` now kills the child's whole **process group** (a shell
  already waiting on its input sends the signal, so nothing the child had begun goes on to write) at 33 points (14 before; 19 new): the acceptance's
  steps and prikk calls as before; **`done` rows** where the stand-in runs the real `commit` / `seal` to completion and then
  holds (the effect durable, the caller never answered: deterministic); **`inside` rows** where the stand-in starts the real verb,
  waits half a millisecond (`INKLKUNN_AK_INSIDE` changes it) and the parent kills the whole group at once (the state is whatever
  the verb had got to; the plan is checked against what the kill left, and every other invariant is asserted as in the other
  rows); **the system act's rows** (`SystemActs::with_observer`, `SystemStep`, and the same prikk calls); and **a kill of recovery
  itself** after its `seal-queued` step sealed (the real seal ran, none of it recorded, a recovery act begun and never ended): the
  next recovery ends the interrupted act as stopped and finishes the records. What the rows that kill inside a verb found (100
  runs of the matrix: 0 failures; the classes below are asserted, not avoided): most kills leave a queued patch or a sealed
  block, and recovery finishes them as in any other row; about one `seal` kill in ten lands before the seal has finished; and three
  states recovery has no answer for, each of which it meets by **failing closed** (nothing changed, the wiki stays flagged, the
  stop or the error named) rather than guessing:
  (1) a kill at the instant prikk creates a lock file leaves it **empty** (`prikk unlock` lists `kind:` empty and `recorded pid:
  (unparseable)`), which the strict reader of `unlock` refuses (a witness error) until an operator clears the file; the rows
  assert the refusal, clear the empty lock as an operator would, and go on;
  (2) a `seal` killed just after it published the block and drained the queue leaves only a `doctor` *warning* about stale
  reference metadata ("no repair is required") beside a stale `active` lock: the plan stops at `doctor-trouble`, because
  `Diagnostic::is_metadata_debris` rides along only with an acknowledged damage;
  (3) a `seal` killed after it published the block and before it drained the queue leaves `prikk status --format json`
  refusing with an integrity error (the queued patch replayed on a tip that already has it) while `doctor` says
  `PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING` and recommends *run `prikk seal --allow-no-audit` for the affected ref*: recovery
  cannot read `status` and stops; a second `seal` is prikk's own answer. These three are decision requests in the handoff
  report; `INKLKUNN_AK_KEEP=<dir>` keeps a copy of the repository of a row that stopped or failed closed, for study.
Serving sign-in and accepting, U5: the server's acceptor (decision D1 of the review of handoff 004).

- **`inklkunn serve` opens the signer and builds the acceptor.** After the start-up work (the sweep of unfinished creations,
  recovery, the checkpoint refresh) the server opens the key store as the command line does (`INKLKUNN_KEY_DIR`, the secret from
  `INKLKUNN_SECRET_FILE`, the seeds decrypted per call onto the tmpfs; bubblewrap required as for every prikk call) and builds a
  `ProposalAcceptor` with `Signer::with_leases` over the **same** `WriteLeases` that its `WikiLeases` wrap, `StoreLedger` as the
  ledger, the notifier, the audit trail and the reconciliation, so the command line and the server exclude each other (each is told
  *busy*, naming the process, when the other holds the wiki). `Services.acceptor` is set. The banner says
  *accepting proposals: the signer is open …*. The serving process now holds the key store (threat model RR-1, RR-11, SECURITY.md).
- **After a seal, the title index is warmed and the wiki verified off the request path.** `AfterSeal` is implemented by one worker thread
  with a bounded queue (16 jobs, a repeated job for the same wiki collapses, a full queue drops the ask, because the next acceptance
  asks again): a flood of acceptances makes no thread and no memory.
- **A server started without the means to sign still serves.** With no secret file, or a key store that does not open (a wrong secret,
  a key directory open to others, no keys made yet, a seed directory off the tmpfs) the server prints **one line** at start naming the
  setting and the cause, serves every read, and refuses every write with one plain sentence (`accept.unconfigured`, with a heading and a
  note beside the button; the API's `signing-not-configured` problem, 503, distinct from `not-available`). It never asks for the secret
  on a terminal and does not retry on its own: fix the cause and restart. `inklkunn_web::NoSigner` is that acceptor; `Acceptor` gains
  `is_configured` (default `true`); `AcceptOutcome::SigningNotConfigured` is the page's outcome; `inklkunn_web::HeaderMap` is re-exported
  so that the binary can implement `Identify`.
- **Tests (real prikk, a real key store and a real socket)**: a start without the secret file serves a page and refuses a write with the
  sentence; a start with the secret accepts a proposal end to end (the history has the block, the page says *Signed into the history*,
  a retry writes nothing, the verification after the seal is recorded, no seed directory is left) and a search of the operator's lines,
  the log and every answer for the secret's value finds nothing; a wrong secret is the same unconfigured server; a wiki the command line
  holds makes the server's acceptance busy and it accepts when released; a wiki the server is signing is refused to the command line by
  name; a wiki flagged *needs recovery* refuses the accept with the signer open, and a flagged wiki is recovered before the acceptor
  exists. SECURITY.md says where the secret file lives and what the signer checks of it, the key directory and the seed directory.

Serving sign-in, U3 (handoff `serve-sign-in-and-accept-handoff-v1`) with handoff 002's follow-ups F2, F3 and F4: **OpenID Connect switched on**.

- **U3 — the provider's sign-in, from the settings.** `INKLKUNN_OIDC_ISSUER` (an `https` address, no query or fragment) and
  `INKLKUNN_OIDC_CLIENT_ID` switch it on, together or not at all (half a provider is refused naming the missing setting);
  `INKLKUNN_OIDC_CLIENT_SECRET_FILE` names the file the client secret is read from once at start (absolute; a link is followed;
  at most 4 KiB, one line, trailing line breaks dropped, never printed; none means a public client with the PKCE proof alone);
  `INKLKUNN_OIDC_SCOPES` adds scopes to the `openid` that is always asked (default: nothing more, only `iss` and `sub` are ever
  read). The start checks the secret file and probes the vector (`curl`, the CA bundle, `prlimit`, bubblewrap) **before anything
  is opened**, and says at every start that the provider is on and which redirect address to register
  (`<app origin>/-/sign-in/oidc/callback`). Routes: `GET /-/sign-in/oidc` (start; `?next=` is a local path), `GET
  /-/sign-in/oidc/callback`, `GET /-/invite/{secret}/oidc` (an invitation's start). They are **links, not forms**: browsers
  apply the page policy's `form-action 'self'` to the redirects that follow a form submission, so a form that ends at the
  provider would be refused. Without a provider all three are the generic not-found page and no page offers the button.
- **A login in flight remembers what it is for, on the server.** `Authenticator::begin_oidc(OidcPurpose, client, now)` takes
  `SignIn { next, after_joining }` or `Invitation { secret, next }` and keeps it with the state (ten minutes, one-shot): the
  invitation's secret and the landing path are in no cookie, no callback address and no provider log, and `OidcPurpose`'s
  `Debug` prints neither. `finish_oidc(state, cookies, code, client, now)` decides by the purpose: a linked identity signs in (a
  disabled account does not); **an identity nobody linked makes an account only where `INKLKUNN_JOIN` is `provider` or `anyone`**
  (counted per client address with the join throttle, no password, a placeholder name `member-xxxxxx` to change on the account
  page, no role in any wiki, the new-account quotas from that moment) and otherwise is `OidcSignInError::NotLinked`, which
  the page says in a sentence of its own (*ask for an invitation*); never matched or linked by e-mail address (the provider's
  claims other than `iss` and `sub` are not read, not even a name). An **invitation may be redeemed with the provider instead
  of a password**: the person who opens the link chooses (the invitation page offers the button only when a provider is
  configured), the account is made with the identity and the role the invitation named and the link is spent in one store
  step; a provider identity that already has an account spends nothing (`IdentityTaken`, *sign in with it instead*); a link
  used meanwhile is the one *unusable* page. `inklkunn-store`: `AccountStore::add_account_with_identity` and
  `InvitationStore::redeem_invitation_with_identity` (memory and SQLite, one transaction each; **no schema change**).
- **`inklkunn account link <login | account id> <issuer> <subject>`** is the administrative link: audited before it is done
  (`account-link`, principal `system:operator-cli`, the issuer and subject in the detail) and again when it ends; an identity
  another account holds is refused (*one person has one account*); the usage and the all-commands trail test include it.
- **C9 — the login-state cookie and the session cookie are checked in a real browser (F2).** The state cookie is `__Host-`,
  `Secure`, `HttpOnly`, **`SameSite=Lax`**, ten minutes, removed by the answer that uses it (and by every refusal); the
  session cookie stays `SameSite=Strict`. `rfcs/handoffs/002-identity-keys-and-signing/evidence/c9-browser-run.py` drives a
  headless Chromium 156 over the DevTools protocol (a WebSocket client and a request matcher in the standard library; no new
  crate) against the real router on a real port and a stand-in provider on `https://idp.example` (a different site); Chromium
  reports which cookies each request sent or had blocked. 33 checks pass (`c9-browser-run.out.txt`): the Lax cookie is carried
  back by the provider's cross-site redirect, the callback is a 200 page, the browser's own follow-up request carries the Strict
  session, a cross-site navigation into the wiki is sent without it (so a redirect would have landed the person signed out), a
  callback this browser did not start and a replayed one sign nobody in. The same script against a build with the state
  cookie `Strict` fails (`...mutated-strict-state-cookie.out.txt`, 6 checks). The run needs `cargo`, `openssl` and `chromium`; its
  server is the ignored test `browser::the_server_the_real_browser_run_drives` of the `signin` tests, which normal runs skip.
- **F3 — `prlimit` on the `curl` vector.** `prlimit --data=<N> --` goes in front of `bwrap` (and of `curl` in the tests'
  unconfined mode), as on the driver's vector; the wrapper is **one function**, `inklkunn_prikk::sandbox::with_data_ceiling`,
  now used by both (so the fetch crate still has no `Command::new` of its own for the gate to count). The default ceiling is
  256 MiB (`DEFAULT_DATA_CEILING`, `CurlFetcher::with_data_ceiling`); `probe()` checks `prlimit`; a `prlimit` that cannot run its
  command is the typed `SandboxUnavailable` (`Spawn` when unconfined and it is `curl` that cannot start). Tests: a stand-in
  `curl` reports the limit it runs under (the configured one, in the unconfined vector and inside the real bubblewrap), a child
  that allocates past a small ceiling is stopped, and the real `curl` is stopped by a 1 MiB ceiling before it connects. The
  `Dockerfile`'s runtime image gains `curl` (with `ca-certificates`, as before) and checks both are usable.
- **F4 — the landing page is drawn by the web layer from the catalog.** `inklkunn_auth::Landing` no longer writes a sentence: it
  hands over the status (always 200), the target path, the cookies and the headers; `templates/landing.html` draws the page in
  the reader's language (`title.landing`, `landing.body`, `landing.continue`; English and a Japanese preview, glossary rows).
  The page is standalone, has no script, style or sub-resource, and says `<meta name="referrer" content="no-referrer">`,
  because the site's header layer sends `Referrer-Policy: same-origin` and the callback's address holds the provider's code.
- **Catalog.** Twelve messages, appended at the tails (`sign_in.provider`, `.provider_joins`, `.provider_failed`,
  `.provider_state`, `.provider_not_linked`, `.provider_unreachable`; `invite.provider_intro`, `.provider_link`,
  `.provider_taken`; `title.landing`, `landing.body`, `landing.continue`) with glossary rows in the same order, and a concept
  row for *provider* (プロバイダー). The structural rules and the retired-words test hold every new state in both languages
  (`tests/signin/provider_states.rs`: 11 states each); the route enumeration lists the three routes with their public reasons.
- **Tests that fail without each behaviour (mutated, see the handoff report):** a callback without the state cookie (the
  comparison removed), a replayed state (the state kept after use), the Lax cookie and its single use (Strict; the removal
  dropped), linking only where the policy says (the join check made `true`), the button hidden when unconfigured (a provider
  name always present), the ceiling (`prlimit` removed, a wrong number), the store's one-step redemption, and the audit of
  `account link` (taken out).

Corrections from the review of 2026-11-01 (handoff 004, P2′, P13, P14).

- **P2′ — a retirement excuses its own recorded findings and nothing wider.** The first rule (any block at or before the retired key's
  recorded point, ref updates by count, ref states up to the number of views *now*) let a rollback of `heads/main`, or a branch
  published from an old block, after a retirement read as the retirement's own cost; the counting rules and the `views` allowance are
  gone. Now a retirement (`rotate_keys` with `OldKey::Retire`, under the wiki's write lock) runs `prikk verify` **before anything
  changes** and **refuses to retire** unless it passes (or fails only by what an earlier retirement recorded): the old key stays
  trusted, nothing else is touched, and the error is `SignerError::NeedsRecovery` (*the wiki needs recovery first; nothing was
  changed*). It removes the key from trust, runs `verify` again, and records **the exact set of blocks, ref states and ref updates
  it names** in the authenticated key record (`excused`, in format `inklkunn-key-record/3`, bound into the seal; formats 1 and 2
  still open and a retirement recorded in them **excuses nothing**). A later failing `verify` is excused **only if** its report has
  no failed condition but `publication-trust`, its text has exactly one `publication trust issues:` count line (two are refused, as
  is any line of another shape) and as many findings as it counts, **and every block, ref state and ref update it names is in the
  recorded set**. Nothing is excused by count or by position. Measured on prikk 0.55.0: the text of the verify *before* lists the
  signer of every sealed block (`sealed-block <id>: <key id>`); after the key is removed it lists none (`sealed blocks: 0`), and the
  JSON report names no block at all. So a **block** is recorded only when the verify before listed the retired key as its signer
  (a named block with another signer, or none, is left out and reported in `OldKeyOutcome::RetiredUnrecorded`, and stops the wiki).
  **What the record can prove:** that the ids were there, signed by a trusted key, when `verify` passed just before the removal, and
  that they lost their trusted signature at that moment; the signer of each block. **What it cannot:** the signer of a *ref state* or
  *ref update* (prikk 0.55 names none, so they are in the set because the removal made them fail), and that the retired key's blocks
  were honest before the retirement (that is what a compromise puts in doubt). A second retirement starts from a repository that fails
  only by the first one's record and records the findings the first had not; the union is what is excused. A retirement that would
  name more than 150,000 findings is refused before the key leaves trust (the record's bound, 16 MiB). A retirement made before
  this change, or one whose record could not be taken (`RetiredUnrecorded`), excuses nothing: every later `verify` failure stops
  the wiki, and there is no command that repairs that record. The verification page (after *Check now*) adds *The only failures are
  those the retirement of key … recorded* when that is so (`CheckOutcome::Failed::explained_by_retirement`, filled by the signer
  through `Verifier::explain_retirements_with`); the badge still says *Verification failed* (DR-10). The persisted state shows the
  sentence only after a check made now, not on the page's first load: showing it from the record would need a store field (a schema
  change), which was not made. Tests (real prikk, self-skipping): the signer's `a_branch_published_from_an_old_block_after_a_retirement_is_not_excused`,
  `a_rollback_after_a_retirement_is_not_excused`, `a_block_sealed_by_a_third_key_before_the_rotation_is_not_excused`,
  `a_block_sealed_after_a_retirement_by_the_retired_key_itself_is_not_excused`, `a_retirement_is_refused_while_verify_fails_and_nothing_changes`,
  `a_second_retirement_starts_from_what_the_first_recorded_and_the_two_add_up`, the lifecycle tests
  `a_retirement_recorded_without_findings_excuses_nothing` and `a_verdict_and_a_text_that_disagree_conclude_nothing`, plus the
  existing writes-continue and planted-second-failure tests; the pure judgement in `signer/retirement/tests.rs`; the key record's
  `a_retirements_recorded_findings_survive_a_reopen_and_are_bound_into_the_seal` and the format-2 test; core's check tests and the
  web's `a_failure_a_retirement_recorded_is_said_so_beside_a_badge_that_still_says_failed`. A catalog message and its glossary row
  (English and a Japanese preview): `verification.explained_by_retirement`.
- **P13 — recovery removes only the `doctor` findings the excuse names.** `Recover::verify_after_retirement` now answers with a
  `RetirementExcuse` (the note, the retired key ids and the ids of the findings), and the plan takes out of `doctor`'s report the
  `PRIKK-TRUST-PUBLICATION-UNTRUSTED` diagnostics whose kind and id are in it (`DoctorReport::without_excused_publication_findings`,
  `Diagnostic::publication_subject`); one that names anything else, or whose message is not of the known shape, stays and the plan stops
  on it. Tests: core's `recovery_takes_out_only_the_doctor_findings_the_excuse_names`; the reader's
  `only_the_publication_findings_an_excuse_names_are_taken_out_of_the_report`.
- **P14 — one look at `verify`, and exactly one count line.** The verdict and the findings come from one `Writes::verify_run`: prikk
  0.55.0 prints the verdict as JSON **or** the findings as text, never both in a run, so the two are asked for back to back (under the
  wiki's write lock or the recovery lease) and the answer is refused when they disagree on whether the repository verifies. The text
  parse refuses a report with two `publication trust issues:` lines (it used to take the last). A question to the signer is now one
  such pair of runs (it used to be a verdict, then a text read by a separate call, with the caller's own run before them), and none at
  all when the wiki has no retirement that recorded anything; the acceptance's and recovery's own first `verify` is still separate.
Corrections from the review of 2026-11-01 (handoff 004, P15, P16).

- **P15 — recovery finishes a publication a killed `seal` left, with prikk's own recommendation, as a recorded step.** A `seal`
  killed between publishing its block and draining the queue (about 3 % of the kill matrix's `inside prikk seal` runs) leaves
  the block in the history and the patch in the queue: `prikk status --format json` and `worktree-status` refuse with an
  integrity error, and `doctor` reports one error, `PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING`, recommending `seal
  --allow-no-audit` for the ref. Recovery now answers it with the step `complete-publication`, taken **only when** `doctor`
  names that code and nothing else (any other code beside it is `doctor-trouble`), and the block published is the one
  unfinished act's own: the newest block of the act's view seals exactly one patch, whose message has the act's digest,
  made on the block the act was made on, and the history found the act's message in it; otherwise the new stop
  `published-block-is-not-the-act` (nothing changed, flag kept). The signer's new `Recover::complete_publication` (a
  `RecoveryOp::CompletePublication` in the recorded plan, the lent lease, the recorded act) re-checks `doctor`, the record,
  the base, the one patch's message, and the patch's files read **from the block** (`show` for the operations, `cat` at the tip
  for the bytes, against the accepted change's digest), refuses a queue that holds anything but that patch, runs `seal` once,
  and calls it done only when the tip is the same block and `doctor` no longer reports the cleanup (`show` joins the signer's
  cost table at the read driver's measured rule). The default method is *unable*, as `Storage::status`'s is. The plan clears a
  stale `active.lock` first, puts the worktree back after the seal if it cannot be compared (prikk refuses to report it until
  the publication is finished), and ends the act as sealed in that block. The empty lock file (`prikk unlock` lists it with
  `recorded pid: (unparseable)`) and a lone `ACTIVE-REF-METADATA-DEBRIS` warning stay **fail-closed** (a witness that cannot be
  read, and `doctor-trouble`; nothing changed, flag kept), each with its operator steps, what to check before and after, in
  `docs/RECOVERY.md`; they join the next letter to prikk. Tests: the plan table (the code exactly, the block the act's mark by
  mark: another message, two patches, another base, another view, the history not finding it, an ended act, no act; other
  codes and a second error are `doctor-trouble`; the step is in the recorded plan and read back as the signer's operation); the
  signer against a real prikk (the state made by putting back the three files of the active session that a `seal` empties:
  finished with one more `seal` and no second block, renames and a removal proven against the digest, a message, files or
  base that is not the record's refused with the cleanup still pending, every guard); recovery against a real prikk with a
  stand-in `prikk` whose `seal` publishes and then fails (`dies-after-publishing-seal`, with and without the stale lock): the
  plan, the run, the records, the audit, the next acceptance; the empty lock and the debris asserted fail-closed, and the
  runbook's step for the empty lock followed; the real kill matrix gains two rows that make the state every time (the stand-in's
  `halfway-seal`, for an acceptance and a system act), and its `inside` rows that land in it now recover (measured, 76 runs of the
  real matrix: 3 recovered and 4 ended fail-closed, as the runbook says they do; corrected from "56 runs, 2 landed" by Q8). 8 new prikk-dependent tests (and
  2 rows of the matrix).
- **P16 — the runbook for an orphan queued patch is tested against a real queued patch.** A test builds the state the kill
  matrix's `prikk commit` rows leave when the service's records of the act are gone (a database restored from a copy older
  than the repository), reads the commands out of `docs/RECOVERY.md` and runs them as written (`prikk status --format json`,
  `show`, `worktree-status`, `log`), and checks each statement: the STOP word and its meaning in the plan, the witnesses it
  names, that `prikk` 0.55 has no discard but `doctor --discard-damaged-commits`, which refuses over a sound patch, that the
  stop records the plan and that it stopped and changes nothing. It found two errors, now fixed: `prikk status` (text) does not
  print the patch id (the runbook asks for `--format json`), and `prikk show` prints the replaced and the new text of each
  operation, not whole pages (the worktree, which is the patch's result, has them). The auth crate's timing test
  `unknown_account_and_wrong_password_cost_the_same_within_noise` believes a difference between the two paths only when five
  measurements in a row show it (each with names and addresses of its own, taken one by one and stopped at the first in which
  the two cost alike), as the markup crate's scaling tests do (R10): a descheduled sample can only make a path look dearer.
  The cheaper-than-a-hash checks are not retried, and the decision has a test of its own on synthetic measurements
  (`a_difference_between_the_two_paths_is_believed_only_when_every_measurement_shows_it`). 20 runs in a row beside 8 busy loops
  pinned to the test's two CPUs hold. 1 new prikk-dependent test.
- **U6 — writes switched on (the sign-in handoff).** Two end-to-end tests in `crates/inklkunn/src/serve/writes_on/`, over the
  binary's own `prepare` and `Identify` (nothing stood in), a real prikk, a real key store, a real SQLite store and a real
  socket. *The web:* accounts are made by the operator's `account invite` and the invitation page (a maintainer, a
  contributor, a reviewer; the link works once), signed in through `/-/sign-in` with a cookie jar that obeys the `__Host-`
  rules and forms read off the pages (the hidden `csrf` field, the double-submit cookie, the same-site headers, a text area
  sent with CR LF as a browser sends it); a forged, another session's, a missing and an empty CSRF token and a post from
  another site each change nothing; an anonymous visitor and a contributor cannot accept (even by posting the form), a
  contributor cannot review and a reviewer cannot approve or ask for changes on her own proposal (D9); then propose, comment,
  approve, accept: the page shows the change, the proposal says *Signed into the history*, the history and the change page
  show the message and both people, `prikk log` has exactly one new block, a retry writes nothing, the badge comes from a check
  that ran afterwards (the verification page says *Verified* with that time), a second person's proposal written against the
  old tip is re-authored and accepted (both changes on the page), and a proposal that overlaps stops with *Stopped: changes
  overlap*, shows both texts and leaves the repository as it was; an open proposal never changes the page every reader sees;
  an ended session is no session; no password, operator secret or session value reaches a log, a note or a page. *The write
  API:* a script with `propose` / `review` / `accept` tokens does the same (`reauthored: true` on the moved base, `overlap`
  as a problem); a `propose` token cannot review or accept, a `review` token cannot accept, a contributor's `accept` token
  cannot review or accept, an invalid token is `invalid-token`, a cookie with no CSRF token cannot write. **What still said
  writes were off is gone:** a link to a page that is not there leads to the form that proposes it (in the default view; NAV-3),
  the missing-page notice no longer waits for "the next release", the build-without-an-acceptor sentences (kept, for the tests
  and for any build that serves no acceptor) say *this build* rather than *yet* (`accept.not_served*`,
  `AcceptOutcome::NotServed`), the API's `405` no longer says the API only reads, the README's status and quick start, the
  health module's note; the threat model gains §7.3 (the cells §7.1 and §7.2 left open until sign-in was served). The
  readiness report for the owner is `docs/releases/0.2.0-readiness.md`. Mutations: the CSRF layer made to pass everything fails
  the web test at the forged token; the follow-up's verify job made to return fails both at the fresh check; the acceptor
  unset fails both with the 501; `create_href` made `None` fails its unit test and the page test. 2 new prikk-dependent tests.
- **Corrections from the review of 2026-11-01 (sign-in handoff, G1 – G10, A1 – A4).**
  - **G1.** The proxy warning at start fires for a loopback bind too (the default bind, and the likeliest deployment is a
    TLS proxy on the same host), and the server says once, at run time, the first time a loopback peer sends
    `X-Forwarded-For` while no proxy is trusted: *every client counts as one address*. `SECURITY.md` gains "Deployment
    notes", which lead with `INKLKUNN_TRUSTED_PROXIES`.
  - **G2.** A provider sign-in start keeps its client key with the pending login and is refunded when the callback
    succeeds (to the address that started it); the start requires `Sec-Fetch-Mode: navigate` and `Sec-Fetch-Dest: document`
    when the browser sends them (a request without them is served as before; a refusal spends nothing); pending logins are
    bounded per address (32) as well as overall, and a full table drops the oldest login of the address with the most.
  - **G3.** Redeeming an invitation is throttled like joining (`by_join`, per client address) and tells a taken sign-in name
    before the password is hashed (`new_local_account` checks the cheap things first; the store still checks in the step that
    spends the link). `Authenticator::redeem_with_password` takes the client address.
  - **G4.** The CSRF layer decides with `Identify::for_write` (closed: a session it could not read is a refusal) and lets
    through only a request that is signed out, a valid token, or a session with its token; the decision goes into the
    request's extensions (`csrf::Decided`) and every write handler (the proposal pages, accept, the inbox, following, the
    verification check, the write API, the account page) takes its principal from there. The wiki lookup of a read takes the
    principal it already has (`wiki::open_as`), so a read resolves once instead of twice.
  - **G5.** Sign-out with a bearer token does nothing to any cookie session and does not touch its cookie.
  - **G6.** Making an API token asks for the password again; an account with no password (it signs in through a provider)
    needs a session started within ten minutes (`Authenticator::confirm_for_sensitive_act`, `FRESH_SESSION_SECS`),
    throttled and constant-work like a sign-in and counted under the account's sign-in name.
  - **G7.** `X-Forwarded-For` is read from the right and stops at the first valid hop that is not a trusted proxy; what a
    client prepended on the left (junk, a long hop, any number of hops) is never read. The header-length limit is gone with
    it; 32 hops are examined at most.
  - **G8.** Signing in, joining or redeeming an invitation while signed in ends the session the request presented (a
    provider sign-in cannot: its callback is a cross-site navigation and the `Strict` cookie is not sent).
  - **G9.** The OpenAPI document describes the cookie client's `X-CSRF-Token` (the `sessionCookie` and `csrfToken` security
    schemes, the header on every write, and the two alternatives of a write's `security`), with a drift test against the
    server's own constants. One term, *the person who runs this wiki*, replaces *server* in the needs-account message
    (catalog, Japanese preview, glossary row and a concept row).
  - **G10.** The account page changes the password (`POST /-/account/password`): the current password is asked and judged
    first, throttled and constant-work like a sign-in; every other session of the account ends and every API token is
    revoked; the CSRF token is on the form. Catalog, Japanese preview and glossary; structural states in both languages.
    An account with no password sees a sentence and no form.
  - **A1.** The process makes itself non-dumpable when a command starts (`rustix::process::set_dumpable_behavior`, no new
    crate; recorded in `docs/dependency-policy.md`), and `SECURITY.md` says `LimitCORE=0`.
  - **A2.** A start-up warning, not a refusal, when the secret file can be read or changed by group or others or is owned by
    a user who is neither the server's nor root.
  - **A3.** The docs say the secret is read **at start** (up to three times, each copy zeroized) and that a server without a
    signer refuses **every change to the history** while proposals and comments are still stored: `SECURITY.md`,
    `serve/acceptor.rs` (comments and the start-up line), threat model C-1c and RR-11, and the API's `signing-not-configured`
    detail (it said *accepts no proposals*).
  - **A4.** The follow-up worker runs each job under `catch_unwind` (the panic is a line and the next job runs) and says
    once if its queue is closed.
  Tests are in the files of the code they hold; 1 new prikk-dependent test (`a_secret_file_that_others_can_read_is_a_warning_at_start_and_the_server_still_signs`).

Spike C (RFC 005 part 1: claim identity), measurement only.

- **`inklkunn-corpus claims`** (`plan`, `get`, `convert`, `replay`, `pool`, `measure`) replays real revision histories (24 articles,
  English and Japanese, 2,160 pinned revisions) through the product's own block segmentation and the merge's own alignment,
  with two labellers under a published rule sheet; the results and the report are in `rfcs/handoffs/005-knowledge-layer/spikes/`.
  No article text and no editor identity is in the repository; the text lives in a cache outside it.
- **`inklkunn_core::align_blocks`**: the merge's own block alignment between a base page and a side, exposed for measurement tools
  (no behaviour changed).

Follow-up K2 (handoff 005, review of 2026-11-01).

- **One list of owned page keys.** `knowledge/check.rs` re-exports the proposal service's `OWNED_KEYS` as `OWNED_PAGE_KEYS` instead of keeping a copy
  (`kind`, `visibility`, `system`): the two rules cannot drift apart.

Corrections from the review of 2026-11-03 (handoff 004, Q1 – Q8).

- **Q1 — a retirement never strands a wiki.** `rotate --retire-old` writes a `retiring` state into the authenticated key record
  **before** the old maintainer key leaves the trust store: the blocks the `verify` just before listed as the key's, how many
  publication-trust records prikk checked, and the newest block of every view. The record format is `inklkunn-key-record/4`
  (`/1` – `/3` still open and mean nothing is retiring; the AAD binds the state, a `/3` record cannot carry one). If anything
  after the removal fails to complete the record (the `verify` after cannot run, the two looks disagree, the count line is
  missing or differs, the findings exceed the record's limit, the key store cannot be written) the state stays;
  `OldKeyOutcome::RetiredUnrecorded` makes `inklkunn wiki keys rotate` **exit 1 naming the command**, and
  **`inklkunn wiki keys finish-retirement <wiki>`** (new; claims the `KeyAuthority`, audited before and after as
  `keys-finish-retirement`) completes the after-`verify` and the record **from the kept state**, under the write lock, and only
  while every view's tip is the block the state kept; it refuses, changing nothing, when no retirement is unfinished, when the
  key is still trusted (a removal that failed keeps the state too: remove it by hand, then finish), when the `verify` is not a
  clean publication-trust failure with the kept count, and when anything was written since. `rotate` is refused while a
  retirement is unfinished; `status` prints `UNFINISHED` with the command. While it is unfinished nothing is excused: an
  acceptance answers *sealed, not confirmed* with the command in its detail, and **recovery stops with the new word
  `retirement-unfinished`**, names the command and runs nothing (it needs the key authority). `OldKeyOutcome` gains
  `RetiredPartly` (the record is as complete as it can be, but some block lacks a trusted signature without being the retired
  key's: also exit 1, with no command to run); the module docs no longer say "a later rotation repairs it" (none could).
  Tests (the ways in each end in a state the command finishes: after-`verify` unavailable, the runs disagreeing, the count line
  missing after, the count differing, the key directory read-only, the limit exceeded; a write after the failure makes it
  refuse; rotation refused meanwhile; a removal that failed; the CLI end to end with its audit trail; the plan rows; recovery
  against a real repository and the accept path), and the key store's (round trip, binding of every field of the state, shape
  checks, `/3` opens, `update_meta` keeps the seeds and cannot change an id).
- **Q2 — the publication a killed seal left is finished only if the queue is exactly the published patch.** Measured on prikk
  0.55.0 in the cleanup-pending state: `status --format json`, `worktree-status` and the other JSON reads refuse (an integrity
  error), `doctor` and `verify` print no queue, and **the plain-text `prikk status` reads** and prints `active WAL records: N`,
  `trailing partial WAL bytes: N` and `queued patches: N targeting REF`. `complete_publication` now reads that text (each line
  exactly once, in the known shape) and refuses unless it shows one patch on the view, in a log of one record with no torn byte;
  an unreadable text is a failure to read, not a mismatch. **It is a real check of the queue's size, not of its content**: the
  text names no patch id, so that the one queued patch is the published one rests on `doctor` naming a publication whose active
  state matches and on the block's own patch (read from the history); the question for prikk (a read that lists the queued
  patch ids in this state) is recorded in `docs/UPSTREAM.md` for the next letter. 1 prikk-dependent test (nine refusals of
  queues and texts, then the finish).
- **Q3.** The text of a P14 `verify` run is refused when it holds a finding line (`<condition> [PRIKK-…]: …`) of any condition
  but publication trust and the verdict is a failure. Test: a retirement's failure with an injected `ref-publication` finding
  is no longer excused (refused with the condition named), and the parser's rows.
- **Q4.** A retirement records only if prikk's `checked publication trust records` is the same before and after the removal
  (the count is kept in the `retiring` state; a missing or different count leaves the state for `finish-retirement`, which
  applies the same rule); a retirement is not even begun from a `verify` that prints no count.
- **Q5.** `explained_by_retirement` is **stored with the verdict**: store schema **15** (`wikis.verification_explained_by`, a JSON
  array of key ids, `NULL` for none, with a `CHECK` that only a failed verdict carries one; migration from 14 tested on a
  database with a failed and a verified wiki, once, and equal to the fresh schema). `WikiStore::set_verification_explained`
  writes verdict and explanation in one statement (refused for a verdict that did not fail, for what is not a key id, for more
  than 64); `set_verification` clears it, an attempt that could not run leaves it with the verdict (R1). The verification page
  says *the only failures are those the retirement of key … recorded* whenever it is so, on the first load as well, beside a
  badge that still says *Verification failed* (DR-10); *Check now* shows it once. A verdict recorded before schema 15 carries no
  explanation until the next check.
- **Q6.** `complete_publication` filters `doctor` as the plan does (P13: it asks the signer's own question and takes out
  exactly the excused findings). Measured: while a cleanup is pending `verify` fails by **two** conditions
  (`blocking-ref-publication` and `publication-trust`), so no retirement's record excuses the retired key's findings there; the
  plan therefore never offered the step on such a wiki, and now **stops with the word `cleanup-beside-trust-findings`** instead
  of the generic `doctor-trouble`. The question for prikk joins `docs/UPSTREAM.md`; `docs/RECOVERY.md` has both new words.
- **Q7.** Duplicate `sealed-block` lines are refused (the retirement is not made from such a look); the `verify` before a
  retirement also asks `is_partial()` when the verdict is ok; **the signer enforces the base for every acceptance**: a record
  whose `pinned_tip` is `None` is refused by `accept` (nothing written), by `seal_queued` and by `complete_publication`
  (the field keeps its type; its documentation says every acceptance names one, as the service's records always did). The
  concurrent-acceptance test now asserts that the second of two changes planned on one tip is refused when its turn comes.
- **Q8.** The real-kill evidence is stated as measured: 76 runs of the real matrix, 3 recovered and 4 ended fail-closed (the P15
  entry above is corrected).

Q1 – Q8 add **17 prikk-dependent tests** (lifecycle 8, the accept tests 3, the recovery tests of the signer 3, of the core 2, the
command line 1): `EXPECTED_SKIPS` 183 → 200. Every fix was mutated (reverted, the test seen to fail, restored).

Corrections from the review of 2026-11-03 (sign-in handoff, H1 – H6, E1, E2).

- **H1 — `SECURITY.md` says only what is true.** `INKLKUNN_TRUSTED_PROXIES` lists **only the proxies' own addresses, never a
  network clients are in** (a client inside it would choose its own address); the `10.0.0.0/8` example is gone from
  `SECURITY.md`, the `config.rs` table and the start-up error for a typo. Signing in while signed in ends the presented
  session **except through the provider** (the `Strict` cookie is not sent on its callback: end it from the account page). A
  provider start cannot be spent by another site's images, scripts or frames (a top-level navigation can). The owner of an
  account whose sign-in is locked from a stolen session ends that session at the account page, which needs no password; the
  account page and the sign-in page share one bucket per sign-in name. Pending provider logins are per IPv4 address or IPv6
  /64, so a /48 can still push out other people's logins (a retried sign-in).
- **H2 — a declared proxy whose header cannot be read is said once.** `Authenticator::first_unreadable_forwarded_for`
  (beside `first_ignored_forwarded_for`, an atomic swap) and one run-time line naming `INKLKUNN_TRUSTED_PROXIES`: a proxy that
  appends ports, writes `unknown` or sends none puts every client on the proxy's address (`ClientAddress::fell_back`, which
  nothing read before).
- **H3 — no decision, no principal.** `csrf::Decided` with nothing attached answers `Anonymous` and its `write_identity` is
  the refusal (*the form expired* for a page, `forbidden` for the API); it no longer asks the credential again, so
  `principal()` and `write_identity()` take no arguments (and `Ctx::open_deciding` and the watch lookup lose their headers).
  The registry test now walks every `POST`, `PUT`, `PATCH` and `DELETE` of the application table (the content origin has no
  write), proves each refuses a cookie write with no token and answers a wiki that is not there identically, and fails for
  any write that is not in its list of exemptions.
- **H4 — a redemption that succeeds gives its join budget back** (a refused one stays counted).
- **H5 — a password change rotates the session.** `Authenticator::change_own_password` loses its `session_secret`
  argument and returns the new `NewSession`: every session of the account ends (the one that made the change too), a new one
  starts, every token is revoked, and the account page answers with the new `__Host-` cookie (`no-store`) so the following
  page carries the new CSRF token. The credential, the sessions and the tokens change in **one store step**:
  `CredentialStore::change_credential` (new trait, in `MemoryStore` and `SqliteStore`; `Authenticator::new` needs it), tested
  for all-or-nothing on both stores (a refusal met after the writes leaves the old password, sessions and tokens) and through
  the authenticator over a store whose step fails. `Sessions::end_all_but` is gone. The G10 tests are rewritten.
- **H6 — words.** The OpenAPI text says the token is in the hidden field `csrf` of the forms of the pages served (not that a
  page shows it); the stale comment in `api/write.rs` and the one above `mod hardening` in `main.rs`; the unused
  `account:<id>` throttle key is removed (the password asked at the account page is counted under the account's sign-in name,
  as at the sign-in page; an account with no password has none to ask), and `SECURITY.md` says the one bucket.
- **E1 — the decide form is not shown to the proposer.** A proposer who is a reviewer sees the existing sentence
  `refused.own_proposal` where the form would be; the POST is still refused by the service (the web test pins both).
- **E2 — *Propose this page* on the health page's wanted rows**, beside *who links here*, to the new-page form of the default
  view (the view these lists are of): `health.propose_page` (catalog, Japanese preview, glossary row after `health.see_links`);
  the row cell holds a list of links; the module note of `health.rs` says so.

Every fix was mutated (reverted, the test seen to fail, restored).
Corrections from the review of 2026-11-03, second (handoff 004, W1 – W8).

- **W1 — writes pause while a retirement is unfinished.** While the key record's `retiring` state is set the signer refuses every
  new seal before it changes anything: `accept`, recovery's `seal_queued` and the creation of a view (a new ref in the history whose
  views the state recorded), in one sentence that names `inklkunn wiki keys finish-retirement <wiki>`. This replaces Q1's *sealed,
  not confirmed meanwhile*. The refusal is typed (`AcceptError::RetirementUnfinished`, `RecoverError::RetirementUnfinished`) and
  mapped to a fixed word of its own, `retirement-unfinished` (`acceptance::words`): the acceptance record ends *failed* with that
  word, the intent is abandoned, the proposal stays held for review, the wiki is not flagged, and the same proposal is accepted
  once the retirement is finished or given up. The web answers it as its own outcome (`Unchanged::RetirementUnfinished`, 503: *a
  change to this wiki's keys is not finished; the person who runs this wiki must finish it; the proposal is kept*; catalog English
  and Japanese preview, glossary rows in the same order); the API as the problem **`retirement-unfinished`** (36 problem codes;
  listed on the accept endpoint, so the OpenAPI document and its drift test follow). The recovery plan stops with
  `retirement-unfinished` for a queued patch too (before, only for `doctor`'s findings) and names both commands. `docs/KEYS.md` and
  `docs/RECOVERY.md` say so. Of the three points of `rotate --retire-old` a kill can come at, the first (before the key record is
  replaced) leaves nothing unfinished (the new key is adopted and harmless): there is nothing to pause or finish, and a test says so.
- **W2 — `finish-retirement` finishes from whatever step remains.** With the old key *still trusted* (a kill before the removal, or
  a removal that failed) it takes a fresh `verify` under the write lock (it must pass, as `rotate` requires), writes the `retiring`
  state again from it, **removes the key itself**, then takes the `verify` after and records. No message or document tells an
  operator to run `prikk trust maintainer remove` any more (the rotation's failure text, the CLI, `docs/KEYS.md` and the tests were
  fixed). With the key already removed it works from the kept state as before.
- **W3 — `inklkunn wiki keys abandon-retirement <wiki> --confirm <slug>`** (audited before and after as `keys-abandon-retirement`,
  under the write lock): with the key still trusted it clears the state (the rotation stands, as a rotation that kept the old key);
  with the key already removed it adopts it again in the repository's trust under its own id with the public key the state kept
  (`prikk trust maintainer add --key-id ID --public-key HEX`: the public key is all that adding needs, and it is read from
  `trust maintainer list --format json` when the retirement begins, so no seed is touched), then clears the state. It prints *the old
  maintainer key … is trusted again; nothing is retired*. Every refusal of `finish-retirement` that no later run can cure (the
  repository changed outside inklkunn, the count differs, `verify` after the removal is not a clean publication-trust failure, the
  trusted keys are not those the retirement began with, a block was left out, the record limit) says so and names this command; the
  ones a later run can cure (`verify` cannot run, the key record cannot be written) say to run `finish-retirement` again.
- **The record format changed: `inklkunn-key-record/5`.** A `retiring` state now also holds the retired key's **public** key and
  the sorted ids of the maintainer keys the repository trusted when it was written (both inside the AAD, in that order, after the
  existing fields). `/1` – `/3` open and mean nothing is retiring; a `/4` record opens too, and a `/4` state (which has neither) opens
  with both empty: it can be finished (the list is not compared) and cannot be abandoned after the key was removed (the refusal says
  so and names `finish-retirement`); a `/5` state must hold both (the retired key among the ids, sorted), `/4` must hold neither.
  Every record written is `/5`. No store schema change (15 stays).
- **W4.** A finish that would leave blocks out (`left_out > 0`) records **nothing** and keeps the state; its refusal names
  `abandon-retirement`. `OldKeyOutcome::RetiredPartly` and `RetirementFinished::note` are gone (nothing else produced them).
- **W5.** Finishing, with the key already removed, requires the trust list now to be exactly the kept list without the retired key;
  a key added or removed outside inklkunn in the window makes it refuse (naming abandon).
- **W6 — the stored explanation never outlives its truth.** `rotate --retire-old`, `finish-retirement` and `abandon-retirement` each
  end by recording a fresh verdict through the check the server uses: the binary builds the same `Verifier` over the same store and
  prikk, with the signer as its retirement reader (`Verifier::check_unthrottled`, new: `check` without the recency rule, because the
  operator at the host is not a visitor and a verdict a minute old is exactly what a retirement makes untrue). If the check cannot run
  or its verdict cannot be recorded, the stored explanation is cleared with `set_verification` (the verdict itself stays) and the
  command says so. Test: K1 retired and recorded (verdict *Failed, explained by K1*), then K2's retirement left unfinished: the
  explanation is gone; finishing or giving K2 up records a fresh one.
- **W7 — a killed seal on a retired wiki is finished, narrowly.** `complete-publication` is offered beside a recorded retirement
  only when `verify` fails by exactly `blocking-ref-publication` and `publication-trust` (run to the end), the text names the pending
  cleanup once (`ref publication issues: 1`), every publication-trust finding is in a recorded set (`judge`'s rule, unchanged), and
  `doctor`, with those findings taken out, shows only the cleanup. After the step the plain rule must hold (the `Verify` step is
  unchanged: publication trust alone, all of it recorded) or recovery stops and the flag stays. The verdict's rule and the
  acceptance's rule do not change. `Recover::verify_beside_cleanup` is the new question (default: no); `cleanup-beside-trust-findings`
  stays for anything else. Tested against real prikk (the state a kill leaves, measured) and with stand-ins for each way the answer
  could be wider.
- **W8.** `ExpectedMessage.pinned_tip` is a `BlockId`; the refusals of `None` and the two tests that made one go with the `Option`.

W1 – W8 add **21 prikk-dependent tests** and remove 3 (the two tests of a missing base, and Q1's *sealed, not confirmed* test, replaced by
the W1 tests): `EXPECTED_SKIPS` 203 → 221 (measured with prikk shimmed off). 2,144 tests pass in both runs. Every fix was mutated
(reverted, the test seen to fail, restored): 23 mutations, three of which first survived and got a sharper test (a stale `retiring`
state left in the key record by a finish that stops at the removal; the trust list inside the AAD edited without changing its count).

Corrections from the review of 2026-11-03, third (handoff 004, X1 – X5).

- **X1 — any key that left the service can be retired, by its id.** `inklkunn wiki keys retire <wiki> --key <maintainer key id>
  --confirm <slug>` (audited before and after as `keys-retire`, then a fresh verdict as for the other retirement commands) retires a
  **superseded** maintainer key that is still trusted in the repository: the same before-`verify` (which must pass), `retiring`
  state (that key's id and public key), removal, after-`verify` and record as `rotate --retire-old`, with the record made on **that
  key's** superseded entry found by its id (`conclude_retirement` no longer takes `last_mut()`). It refuses, changing nothing, the
  wiki's current key (*rotate first*), an id the key record does not know (it lists the ones still to be retired), a key already
  retired, a key the repository does not trust, and any key while another retirement is unfinished. **One code path:**
  `Signer::retire_superseded` is the begin, the removal and the end for both commands; `rotate --retire-old` is the rotation
  (taken after the `verify` that must pass, which still refuses the whole rotation when it does not pass) followed by that
  retirement of the key it just replaced. The key record's check (`Meta::check`) now accepts a `retiring` state about any superseded
  key that is not retired and holds no findings, found by id (it was the newest only). `OldKeyOutcome` gains
  `RetireNotBegun(String)` (the rotation happened, the old key is trusted, nothing is paused, the state could not be begun; the
  text names `retire`); `Signer::retire_key` and `retire_command` are new public API. Abandon's sentence, every refusal that names
  abandon (`abandon_text`), `status`'s `UNFINISHED` line, recovery's `retirement-unfinished` stop, `docs/KEYS.md` and
  `docs/RECOVERY.md` say what abandoning costs (*the old key … is trusted again; nothing is retired; to retire it later run
  `inklkunn wiki keys retire <wiki> --key <id>`*). The compromise playbook says to retire (a kept key too), and the false sentence
  that a retirement can be tried again with `rotate --retire-old` after an abandon is gone: it retires the *current* key.
- **X2 — abandon never re-trusts a key whose retirement finished.** `abandon_retirement` takes the audit trail (`&dyn AuditLog`) and,
  before it adopts a removed key again, reads the whole trail (a page of 500 at a time) for an *allowed* event of `keys-rotate`,
  `keys-retire` or `keys-finish-retirement` for this wiki whose detail **begins** `retirement recorded: key <id>` (the fixed form,
  written first because an event keeps 200 characters and an id up to 128; `trail::recorded_detail` writes it, `recorded_key` reads
  it strictly: a key id as prikk accepts one, then the end or `; `). The commands write it only when the record was made. If the
  trail says so, abandon refuses and changes nothing: *the key record looks older than the audit trail; restore the key directory
  from a later backup*; a trail that cannot be read is no answer (the key is not adopted, nothing is changed, run it again). Events
  written before this carry no such form and count as *not known to be finished*. `docs/KEYS.md`'s restore paragraph says the same.
- **X3 — words.** Finish's refusal after a failed fresh look no longer says *retire the key afterwards* (the shared look's
  texts are neutral; `rotate` and `retire` add their own *run `inklkunn wiki recover <wiki>`, then …*, which also replaces the old
  `inklkunn recover`, a command that does not exist); abandon's audit text and sentence are true when the key was added again
  outside inklkunn (*the key was trusted in the repository when this ran*; *is trusted* where it was not put back, *is trusted
  again* where it was); every error on abandon's trust path says what is true and names the command: the trust list unreadable
  (*nothing was changed*), the add failing (*the key may or may not have been added*, run abandon again, which looks first), the
  add that did not show in the list, the list unreadable after the add; finish's first read of the list says the same.
- **X4 — fail closed.** `seal_pause` returns `Result<Option<String>, String>`: a key record that cannot be read (a damaged one, a
  missing one) refuses the seal before the ledger is asked or a seed is read (`AcceptError::Unavailable`, `RecoverError::Unavailable`;
  `create_view` on a wiki with no key record is now this refusal instead of *not pending*). Abandon's *still trusted* check compares the
  public key as well as the id; another public key under the id is a refusal that names it and changes nothing.
- **X5 — the never-released `/4` record format is refused**: *format /4 was never released, so this record did not come from a released
  inklkunn and is not read; restore the key directory from a backup made by a released build or by this one*. `/1` – `/3` and `/5`
  open as before. A `/5` state must hold the public key and the sorted trusted ids (the empty-list path of W5, the *older build*
  refusal of abandon and `KeyStore::rewrite_as_format_four` are gone).

X1 – X5 add **18 prikk-dependent tests** net (19 added, one removed: the `/4` state test): `EXPECTED_SKIPS` 221 → 239 (measured with
prikk shimmed off). 2,172 tests pass in both runs. Every fix was mutated (reverted, the test seen to fail, restored): 28 mutations, one of which first survived
(the cost sentence of abandon's refusals) and got a sharper assertion.

Corrections from the review of 2026-11-03, fourth (handoff 004, Y1 – Y6).

- **Y1 — a retirement never excuses a late seal.** A retirement records only the blocks the key sealed **up to the tips the key
  record kept when that key was superseded**. `signer/superseded.rs` has one function for that set (`known_when_replaced`), used by
  the late-seal check of `status` and by the end of every retirement (`conclude_retirement` →
  `findings_after_retirement` → `record_of`), so a block the check calls a late seal is a block no retirement records. A block the
  key sealed afterwards is **not recorded**, is **not** W4's *left out* (W4 still refuses for any other block that lost its
  signature), and is **not** a reason to keep a leaked key trusted: the key is still removed and the record holds its set less the
  late blocks. The key record keeps nothing new. The verification page and recovery therefore do not describe a failure on a late
  block as *only a retired key* (no recorded set holds it, so `judge` does not explain the failure). It is said where the operator
  reads it: `OldKeyOutcome::Retired` became `Retired { late_seals: Vec<String> }` and `RetirementFinished` gained `late_seals`; the
  CLI of `retire`, `rotate --retire-old` and `finish-retirement` prints `WARNING: block <id> was sealed with maintainer key <key>`
  for each and `LATE_SEALS_SENTENCE` (*these blocks were sealed with this key after it was replaced, so this service did not make
  them; verification keeps failing on them, and nothing excuses them*), notes the count in the audit detail, and **exits 1** as
  `status` does for the same blocks (the retirement itself is done, recorded and audited as finished). prikk names no signer for a
  ref state or a ref update, so the two the thief's seal made are in the record beside the service's own; the late block is what keeps
  the failure unexplained. `Signer::view_histories` is the one reading of every view's history. `docs/KEYS.md`'s compromise runbook
  says what a late seal means (a block in the history the service did not make: export, read, decide; nothing rewrites history).
- **Y2 — `status` says what the repository trusts.** A superseded key whose record is not marked retired is *not retired*; *still
  trusted* / *out of the trust store* come from the repository's trust list (`Signer::trusted_maintainer_ids`, one read); if the
  list cannot be read, `status` says it cannot tell. An unfinished retirement that removed the key no longer reads *still trusted*.
- **Y3.** `status` names `inklkunn wiki keys retire <wiki> --key <id> --confirm <the wiki's slug> --accept-unverifiable-history`
  beside every superseded key that is still trusted and not retired (for the key whose retirement is unfinished it names nothing:
  `UNFINISHED` names what ends that; for another key it adds *once the unfinished retirement above is finished or given up*).
- **Y4.** `OldKeyOutcome::RetireNotBegun`'s text drops the inner *nothing was changed* (`NOTHING_CHANGED` closes the refusals made
  before the state is written, and `not_begun_text` takes it off after a rotation): the keys were rotated, the old key is still
  trusted, and the command that retires it is named.
- **Y5 — `docs/KEYS.md` says only what is true.** A failed retirement after a rotation is a table of what each outcome names
  (`retire` for *not begun*; `finish-retirement` / `abandon-retirement` for an unfinished one, where the key may already be out of
  the trust store). The restore paragraph: back up the key directory after every key command; finishing after a restore works only
  if nothing was written and no key changed since; after restoring the key directory and the store together, run `status` and retire
  again whatever should be retired. One sentence on X2's limits (a retirement whose ending event was never written, or lost when the
  audit store and key directory are restored together, is invisible to abandon's check). `docs/RECOVERY.md` names the late seal.
- **Y6 — `retire` takes `--accept-unverifiable-history`.** One flag for one cost: `retire` is refused without it, changing nothing
  and before the audit trail is touched, with the sentence `rotate --retire-old` says (`refusal_without_acceptance`). The usage
  line, `docs/KEYS.md`'s command list, `retire_command` (and so every text that names `retire`: abandon's sentences, `status`,
  `RetireNotBegun`, recovery's `retirement-unfinished` stop) show the flag.

Public API: `OldKeyOutcome::Retired` is now `Retired { late_seals }`, `RetirementFinished::late_seals`, `LATE_SEALS_SENTENCE`,
`Signer::trusted_maintainer_ids` (new); `retire_command` carries the flag. Store schema unchanged (15).

Y1 – Y6 add **12 prikk-dependent tests** (`EXPECTED_SKIPS` 239 → 251, measured with prikk shimmed off): five in
`signer/lifecycle/tests.rs` (a late seal named and not recorded; the same with none; finish with the key removed and with it still
trusted; abandon then retire again; a rotation that retires the replaced key beside a kept key's late seal) and seven in
`keys/tests.rs` (`retire` and `finish-retirement` with a late seal; `retire` without and with the flag; `status` for a kept key, for
an unfinished retirement, for an unreadable trust list, and for the unfinished key beside another). Two tests need no prikk
(`record_of` with a late seal; `RetireNotBegun`'s text). Every fix was mutated (reverted, the test seen to fail, restored): 31
mutations, none survived; one first did not apply (a formatting split) and was redone as two.

Corrections from the review of 2026-11-04 (handoff 004, Z1 – Z6).

**Z1 amends Y1: there is no separate late-seal path any more.** The fifth round on retirement had added a path each time; this one
removes one.

- **Z1 — a retirement records only what it can trace, or nothing.** After the removal every finding of the fresh `verify` must be
  traceable to the key's own history as the service made it: a block in `known_when_replaced` (the one function the late-seal check
  of `status` uses too); a ref state in the same function's other half — the `ref_state_id` of each view's log entries from the
  **oldest** entry whose block is the recorded tip back to the start (`Writes::view_blocks` keeps the ref state it used to drop, so
  one function yields blocks and ref states); ref updates as they were. A `tag` finding is now parsed (`PublicationTrust::tags`)
  instead of being a line of an unknown shape, and is untraceable, as is a late block, a ref state nothing in the history explains
  (a `branch close`, a `branch create` or any other act with the stolen key that seals no block), a block another key lost
  (W4's case, now one rule) and a recorded tip the repository no longer shows (said in its own words). If **anything** is
  untraceable the retirement records nothing and stays unfinished: the key is out of the trust store, writes stay paused (W1), the
  key record gains nothing. `retire` / `rotate --retire-old` (as `RetiredUnrecorded`), `finish-retirement` (a refusal) and `status`'s
  `UNFINISHED` line (`Signer::untraceable_in_unfinished_retirement`, the same trace made read-only) name every finding (the first 20
  by name, then a count) and say `UNTRACEABLE_SENTENCE` once: *the repository holds acts with this key that cannot be traced to what
  it sealed for this service; nothing excuses them, and this service seals nothing more until the history is restored from before
  them (`docs/KEYS.md`, compromise) or the retirement is given up with `abandon-retirement`, which trusts the key again*. Removed:
  `OldKeyOutcome::Retired { late_seals }` (a plain `Retired` again), `RetirementFinished::late_seals`, `LATE_SEALS_SENTENCE`, the
  exit-1 late path of the command line and the audit detail's late-seal count. A compromised key whose acts the service cannot
  trace is therefore never half-retired: it is out of trust, the wiki is paused, and the operator is told the two ways out.
- **Z2 — no loop.** Recovery stops with `retirement-unfinished` (never `doctor-trouble`) with the same sentence in its note; no
  text sends the operator to `inklkunn wiki recover` for it. A `verify` that fails by publication trust alone on findings no
  retirement recorded is a `Refused` that says recovery does not cure it (it used to be `NeedsRecovery`, whose wrapper said
  *run `inklkunn wiki recover`, then retire*). `docs/RECOVERY.md` says so in a paragraph of its own.
- **Z3 — `docs/KEYS.md`.** An act made with a key after it was replaced needs write access to the wiki's repository outside this
  service: a host compromise. Restore the repository, the key directory and the store **together** from a backup taken before it
  (every later write is lost) and retire again, or abandon and accept the key as trusted. Step 5 no longer says the acceptance
  records do not exist.
- **Z-b.** `status` no longer says *no block was sealed by a superseded key after its rotation* when a superseded key is out of the
  trust store (prikk lists the signer of a block only for trusted keys): it says the check cannot see that key.
- **Z4.** `status` says *the repository looks older than the key record: restore the key directory from the same backup, then
  retire it again* when the record calls a key retired and the repository trusts it again.
- **Z5.** A rotation, `Keep` or `Retire`, refuses while a publication is pending (the state recovery's `complete-publication`
  finishes), naming `inklkunn wiki recover <wiki>`.
- **Z6.** This entry and the readiness report say what Z1 makes of a compromised key.

Public API: `OldKeyOutcome::Retired` is a unit variant again; `RetirementFinished` loses `late_seals`; `LATE_SEALS_SENTENCE` is
`UNTRACEABLE_SENTENCE`; `untraceable_text` and `Signer::untraceable_in_unfinished_retirement` are new. Store schema unchanged (15).

Z1 – Z6 add **8 prikk-dependent tests** (`EXPECTED_SKIPS` 251 → 259, measured with prikk shimmed off; 11 added and 5 Y1 tests removed in
`signer/lifecycle/tests.rs`: a late block; a `branch close`; a `branch create`; a tag; all three beside the service's own acts; a lost
tip; the same retirement with none of them; a view the service made; finish with the key still trusted; a failure no retirement
recorded does not send anyone to recover; a rotation that retires beside a kept key's acts. One in `tests/recover.rs`, a rotation
while a publication is pending. In `keys/tests.rs` the two Y1 tests became one plus `status` for a key it cannot see (Z-b) and for
a repository older than the record (Z4)). The tests that need no prikk: `record_of` with everything untraceable, the tag, the
long list, `known_when_replaced` counting from the oldest entry, the plan's note and stop. Every fix was mutated (reverted, the test
seen to fail, restored): 24 mutations; three survived at first (the finish and retirement texts, and `status`'s sentence when the check
runs) and their tests were strengthened until they were killed; two were reapplied after a formatting split.

Follow-ups from the review of 2026-11-04, second (handoff 004, Z7, Z8).

- **Z7.** `inklkunn wiki keys status` exits non-zero whenever a retirement is unfinished (writes are paused), whatever the late-seal
  check could see. The check cannot see a key that is out of trust, so after `retire` ended unfinished (a close, a tag, a late block)
  every `status` used to exit 0. The `UNFINISHED` line is still printed; the error says to look at it. A wiki with no unfinished
  retirement keeps its exits.
- **Z8.** A recorded tip that is not in its view's log is named **first** among the untraceable findings, so the cap of twenty names
  never hides it; while a tip is lost, the blocks the key sealed that are not known are worded *not in that view's history up to the
  newest block recorded when the key was replaced*, not *sealed with the key after it was replaced* (which is not known to be true
  then). The sentence shown to people whose proposal is held while a retirement is unfinished (the API's detail and hint, and the
  outcome's note, English and the Japanese preview) says writes resume *when the person who runs this wiki finishes or gives up a
  change to its keys*; it no longer promises that finishing does.

Z7 and Z8 add **1 prikk-dependent test** (`EXPECTED_SKIPS` 259 → 260): `status` after a `branch close` and after a tag by the
superseded key. The tests that need no prikk: a lost tip named first and the neutral wording, the lost tip inside the cap, the
pause sentence. The three `keys/tests.rs` tests that pinned exit 0 for an unfinished retirement now pin 1. Every fix was mutated
(reverted, the tests seen to fail, restored). Store schema unchanged (15).

## [0.1.0] — 2026-10-31

**M1 — read a wiki.** The first release: a standalone server that serves a prikk repository as a wiki. Pages in the
Portable Wiki Markdown profile with free links, backlinks, dangling links, redirects and aliases; history, differences
and permalinks read from prikk; an honest verification badge on every page (*Verified*, *Verification failed*, or
*Could not be checked now*, never a guess); serve-stale when prikk cannot be asked; search, recent changes and Atom
feeds; the raw source of each page on a separate content origin; export as a Portable Wiki Bundle and as a prikk
archive; `inklkunn wiki create`, `import-folder` and the key lifecycle on the command line; a read API with an OpenAPI
3.1 document; English, and Japanese as a labelled preview. **Not in this release:** signing in, proposing and
accepting changes (M2, 0.2.0). Every visitor is anonymous, and only public wikis are readable. Runtime: prikk ≥ 0.54.0,
bubblewrap and prlimit on the host, or the container image.

The entries below are in the order the work landed, M0's foundations first.

M0 — foundations (RFC 001, RFC 010).

- **The workspace and its gates.** Eight crates in three layers (`inklkunn-prikk`, `inklkunn-signer`,
  `inklkunn-store`; `inklkunn-markup`, `inklkunn-core`, `inklkunn-auth`; `inklkunn-web`, `inklkunn`) and four
  gates as tests: layering, key reachability (only `inklkunn-core` may depend on the signer; its key store
  stays private), prikk spawn (only the driver and the signer spawn prikk; the driver names no write verb),
  markup purity. Pinned build chain: one compiler for CI and release, MSRV 1.88.0 built separately, actions
  by commit SHA, images by digest, the prikk floor 0.54.0 in one place.
- **`inklkunn-markup`.** Frontmatter in the plain YAML subset (anchors and tags refused, YAML's date and
  boolean coercions kept visible), the Portable Wiki Markdown Layer 2 scanner, MKUP-5 link resolution, HTML
  rendering with the MKUP-12 conventions, advisory lint with guideline ids, and `title_to_path` under a
  property test. wiki-commons' conformance corpus (24 scan cases, 10 resolution cases) passes.
- **`inklkunn-prikk`.** The `Storage` trait and `PrikkCli`: eight read verbs with pinned `schema_version`s
  and typed outcomes, bubblewrap with the repository read-only, a server-kept deadline, a `prlimit` ceiling
  from a per-verb cost table, and a light/heavy admission gate.
- **`inklkunn-store`.** The wiki record, validated slugs, opaque time-ordered ids, the `<root>/<shard>/<id>/`
  layout, in-memory and SQLite stores under one invariant suite.
- **`inklkunn-core` and `inklkunn-signer`.** The `authorize()` seam (default deny), the `Accept` trait, the
  `Assurance` values, the egress guard, the bundle layout, and *create wiki* end to end through a bootstrap
  signer (plain-text key directory; RFC 002 replaces it).
- **The two spikes** (RFC 001 D-10), measured on prikk 0.54.1 and reported under `rfcs/handoffs/001-foundations/`:
  the per-verb cost table is inklkunn's own (`diff` 4.6 × the store size is the expensive read; `tree` and `cat`
  1.0 ×; `verify` 2.0 ×; `branch` and `log` flat), and the content-merge spike shows that prikk's merge is
  confluent for 53 of 120 concurrent-edit pairs while a block-aware three-way merge is clean for 99 — the
  justification for inklkunn's own merge in RFC 004. `tools/corpus` generates both corpora from a seed;
  `tools/spikes/` holds the harnesses. prikk refuses repository paths over 1024 bytes, which bounds a wiki's
  hierarchy depth (about 500 one-character levels).
- **The M0 review's corrections** (2026-10-27; review requests v2). The driver reads a ceiling hit through
  bubblewrap (exit 128 + n, or bwrap's "Out of memory") as a ceiling, charges the admission gate the real 1.5 ×
  ceiling, checks every argument's shape before prikk runs, binds exactly the caller's scratch directory for
  `materialize` and resolves every mount against symlinks, bounds a call's output, and refuses bubblewrap's own
  failures as prerequisites rather than prikk's refusals. The store validates ids, slugs and display names on
  every path including deserialization, refuses a newer schema before touching the file, and runs each change
  in a transaction. *Create wiki* stores its record last and removes a failed attempt's directories. The signer
  exposes only named operations; the bootstrap signer is behind the `bootstrap` feature. The egress guard
  refuses control characters, port 0, Teredo, ORCHID and more, and resolves through a seam. The markup crate
  bounds frontmatter nesting, takes code and heading ranges from CommonMark's parser, replaces constructs at
  their scanned spans, writes the scanner's anchors as ids, never emits a `javascript:` or `data:` href, and
  is linear on every pathological input in a bounded test. `title_to_path` percent-encodes non-ASCII titles
  (prikk refuses non-ASCII paths) exactly reversibly. The gates read manifests in every spelling, scan tests
  and nested files, require the lints and `forbid(unsafe_code)` in every crate, and keep test features out of
  product crates; `pin-check` understands job-level guards and pins `cargo install`; `floor-check` records
  the prikk assets' checksums; CI counts the shimmed self-skips; the release gates run both test passes, join
  the images under one tag and attest them.
- **Conventions and ledgers** (RFC 001 D-11; RFC 010): README, this changelog, `SECURITY.md` stating RR-1, the
  dependency policy with a generated lock inventory that a test keeps equal to `Cargo.lock`, the upstream
  dependency ledger (PK/PL/WC rows), `docs/UPSTREAM.md`, `docs/RELEASING.md`, the mdBook.

RFC 002 and RFC 003 — the first handoffs after M0, in progress. Still nothing serves pages.

- **The patch message** (RFC 002 D-5; handoff 002 T5). One grammar, in `inklkunn-signer::message` and
  re-exported as `inklkunn-core::message`, writes and reads what every signed change carries: a one-line
  summary of at most 120 characters, then `Proposal`, `Proposed-By`, `Accepted-By`, `Base`, `Kind` and
  `Imported-From` once each in that order, for the four kinds (proposal, rollback, import, system). The parser
  is strict and total: only canonical text parses, and an error never repeats the text it refused. A real
  prikk returns a sealed change's message byte for byte, which a test checks for every kind. The text M0
  wrote for a created wiki still parses.
  *Output change:* `DisplayName` now refuses U+2028 and U+2029 as well as controls, as its error text always
  said: a reader that splits lines on them would otherwise see a forged trailer in a signed message.
- **`authorize()` and the roles** (RFC 002 D-2; handoff 002 T2). The decision is a pure rule (`decide`) over a
  snapshot that an `Authorizer` loads itself, so a handler can no longer say that a wiki is public: a
  resource names its wiki and nothing about it. The ladder is observer, questioner, contributor, reviewer,
  maintainer, admin; a token's scope (`read ⊂ propose ⊂ review ⊂ accept ⊂ admin`) is intersected with the
  account's role. A principal with no grant may read what the wiki's visibility lets it read, and nothing else;
  a wiki that is not there and a restricted one it has no role in give the same answer, the same audit event
  and the same number of lookups. The decision fails closed, records consequential decisions (accept,
  moderate, admin, export, import) allowed or not, and refuses an allowed one it could not record. The
  system principal cannot be built outside `inklkunn-core`. `inklkunn-store` gains the role grants and the
  audit sink trait, and its SQLite file now migrates forward from M0's schema (schema version 2).
  Two gates join the others: routes are registered in the web crate's `routes.rs` only (so the route table is
  complete), and no web source names a system principal or builds an account one.
  *Output change:* `inklkunn_core::authorize` (the free function that denied everything) is replaced by
  `Authorizer::authorize`; `Resource::Wiki` no longer carries a visibility; `Principal::Account` carries the
  credential's scope.
- **The key store** (RFC 002 D-3; handoff 002 T3). Each wiki's author and maintainer seeds are sealed in one
  record, `<wiki id>.key.json`, under a master key that Argon2id derives once at start from the operator's
  secret (a file; 16 to 1024 bytes without its trailing line break) and a store header that detects a wrong
  secret when the store is opened. Records use XChaCha20-Poly1305 with a fresh 192-bit nonce each, and bind
  the wiki, key ids, generation and times as associated data, so none can be edited or moved to another wiki.
  A seed is decrypted only into a new 0700 directory on a verified tmpfs with 0600 files, for one write call,
  overwritten and removed afterwards (and on a panic); a removal that fails is reported, never swallowed.
  Randomness comes from `/dev/urandom` with no fallback. Nothing in the module is public, and a new gate fails
  if any public item of the signer crate mentions a seed, a secret or a key directory. The module is built
  and tested here and is wired to `Accept` by the next task. Dependencies: `argon2`, `chacha20poly1305`,
  `zeroize` (+22 lock entries, measured; see the dependency policy).
- **`Accept` and `create_view`** (RFC 002 D-4; handoff 002 T4). `Accept` is now defined in `inklkunn-signer`, the
  crate that implements and enforces it, and re-exported by `inklkunn-core`; `Signer` implements it. Before a byte
  is written the signer reads the acceptance record the token names (through an `AcceptanceLedger`) and
  refuses unless it is pending seal for this wiki and view and the message says exactly what the record says
  (proposal, proposer, acceptor, base, kind). Then: nothing unsealed and a clean worktree, the view's worktree,
  the renames, writes and removals (paths validated whole beforehand: ASCII, prikk's rules, the bundle's
  roots), `commit`, `seal`, read the block back and check it is this change, `verify`. A failure before
  `commit` puts the worktree back and says so; a failure after is `Incomplete` for recovery. A view is created
  only for a recorded act. The first change of a new wiki goes through `RepositoryBootstrap`, which now
  refuses anything but a `system` message to a repository with no history. A start-up sweep removes the
  seed directories a killed server left behind.
  *Output change:* `inklkunn_core::accept` re-exports the signer's types; `PreparedChange.message` is the text
  of a `Message`; `SignerConfig` is built with `SignerConfig::new`.
- **The audit trail and the reconciliation** (RFC 002 D-7, D-9; handoff 002 T6). The audit log is a SQLite
  table that the database itself refuses to update or delete from (two triggers abort with *the audit log is
  append-only*, so a stray `UPDATE` or `DELETE` fails even from a hand-opened connection); the store's schema
  is now version 3 and migrates forward from M0's schema. Every sink cleans each field again on the way in
  (control characters and U+2028/U+2029 become `?`, at most 200 characters), so an event built by hand cannot
  forge a second line. `AuditLog` reads the trail in pages after a position, and `export_jsonl` writes it, oldest
  first, one object per line with fixed keys. The reconciliation (`inklkunn_core::reconcile`) reads every
  view's whole history, a page of 500 blocks at a time, and compares it with the acceptance records and the
  system-act records: a block whose message cannot be read, a seal no record explains, a system change no act
  explains, a record whose block is not in the history, and a record that disagrees with the message it names
  (kind, proposal, proposer, acceptor, base, source) or puts the change in a view that does not hold it. It
  only reads: it repairs nothing, and `record_findings` writes ids and
  a fixed word to the audit trail (outcome *reported*), never a message, a name or a path. Tested against a
  fake storage for every finding and against a real prikk history, where it also leaves the history and the
  current view as they were.
- **Principals and credentials** (RFC 002 D-1; handoff 002 T1; the owner's ruling DR-9). `inklkunn-auth` turns a
  presented credential into a principal. *Local passwords* are Argon2id (19 MiB, two passes) in the PHC format,
  NFKC-normalised, with a cost ceiling on what a stored hash may ask for; a new password has ten characters
  and no composition rule. *Sign-in is constant-work*: past the throttles every attempt does exactly one
  verification (against a dummy hash made at start, and of the same cost, when there is nothing usable to
  check, a stored string nobody can verify included), after taking a permit from a bounded gate, and unknown
  name, wrong password, disabled account and correct-password-for-a-disabled-account are one answer. *Throttles
  are counted before they are judged*: an attempt is checked against the lock and counted in one step, so a
  burst of simultaneous guesses is held to the limit exactly as a sequence is (sixty at once at one name: five
  judged, fifty-five turned away); an attempt that was right, or that the service was too busy to judge, gives
  its count back. They count failures per sign-in name as typed (so a made-up name locks exactly like a real
  one) and per client address (an IPv4 address or an IPv6 /64), five and thirty failures lock for fifteen
  minutes, a correct password is refused while locked, a lock is written to the audit trail (no name, no
  address), and the address comes from `X-Forwarded-For` only when the peer is a declared trusted proxy (a
  trusted proxy whose header cannot be read says so). *Sessions* are opaque random ids kept only as a hash, in
  `__Host-` cookies that are `Secure`, `HttpOnly` and `SameSite=Strict`, each with its own CSRF token (a
  double-submit cookie for the sign-in form), a new one at every sign-in; a request that changes anything goes
  through `principal_for_write`, which cannot be answered without the token. *Changing a password* proves the
  old one (throttled like a sign-in) and, like an administrator's reset or a disabling, ends every session
  **and revokes every API token**; enabling an account again does not bring them back. *API tokens* are `ink_`
  plus 256 random bits, kept as a hash, with a scope, a lifetime of at most a year and a day, at most a hundred
  live per account, and a revocation; a token's principal carries its scope, which `authorize()` intersects with
  the account's role (a test runs every scope, role, visibility and action). *OpenID Connect* is the
  authorization code flow with PKCE, owned by the authenticator: starting one spends the client address's
  budget; the state is one-shot, server-side and must also be in the browser's state cookie, which the
  authenticator reads from the `Cookie` header itself (login CSRF); ID tokens are verified by `kid` against
  the provider's keys with `jsonwebtoken` on the `aws_lc_rs` backend (RS256, RS384, RS512, ES256, ES384 and
  EdDSA only; the key must be published for signatures; issuer, audience, `azp`, nonce and times checked,
  `iat` required and at most fifteen minutes old; every refusal carries the reason for the log); the provider's
  keys are refetched for an unknown `kid` at most once a minute, and a provider that is down is not asked again
  for five seconds. An identity nobody linked signs nobody in, and an e-mail address is only a hint. The
  network is reached through one seam, `HttpsFetcher`, and the token verifier is a seam with a test double.
  The store gains accounts, linked identities, sessions and tokens (schema version 4, with `CHECK` and
  foreign-key rules in the database, and a password hash that is not an Argon2id string refused). Dependencies:
  `jsonwebtoken` (`aws_lc_rs`) and `sha2` (+27 lock entries, measured, `rsa` and `crypto-bigint` absent, no
  advisory ignored; see the dependency policy). *Changed after an independent reading of this task:* the
  throttle ordering above, the cost of an unverifiable stored hash, the credential revocations, the typed
  state-cookie path, the audit of locks, the reasons, the redacted `Debug` output of the OpenID Connect types,
  the token cap, the configuration checks, and `Sessions`, `Tokens`, the throttles and the gate becoming
  private to the crate.
- **Key lifecycle** (RFC 002 D-8; handoff 002 T7). `inklkunn wiki keys status|create|rotate <wiki>` shows a
  wiki's key ids, generation and dates (never a secret), makes keys for an initialised repository that has
  none, and rotates them: new author and maintainer keys under **new ids** (prikk binds an id to one key for
  good), the new maintainer key adopted first, the sealed record replaced last, so a failure leaves the wiki as
  it was. Rotation needs the wiki's slug typed (`--confirm`) and is audited. **The old maintainer key stays
  trusted by default** and its history keeps verifying; `--retire-old --accept-unverifiable-history` removes it
  from the repository's trust, after which it can seal nothing and **prikk 0.54.1 cannot verify what it sealed**
  (ledger PK-34, a test that fails the day prikk changes this; RFC 002 D-8's "the repository still verifies"
  cannot hold with retirement until then). The binary gains its configuration (`INKLKUNN_DATA_DIR`,
  `INKLKUNN_SECRET_FILE`, `INKLKUNN_KEY_DIR`, `INKLKUNN_SEED_DIR`, `INKLKUNN_PRIKK`, and the `--dev-unconfined`
  flag, which prints a banner and is not settable from the environment). `docs/KEYS.md` is the runbook,
  including the compromise procedure and what a lost key store means.

- **Changes after an independent reading of T2 – T7** (the second of the two readings of handoff 002).
  *The reconciliation read only the newest page of a long history*: it paged by block id, which real prikk
  answers with an empty list and exit 0 (ledger PK-36), so past 500 blocks it saw a prefix and called the rest
  missing or clean. It now reads each view whole (one `log --limit`, repeated four times larger while it comes
  back full, an error at a stated bound), the driver refuses a block point for `history`, and a standing finding
  is reported once, not at every run. *Acceptance outcomes say what state the repository is in*:
  `Queued { step }` (one patch queued, nothing sealed), `SealedUnconfirmed { sealed, why }` (sealed; do not
  retry), `WorktreeDirty` (a failure that could not be undone), beside `Refused`, `Unavailable` and
  `SeedsNotRemoved`; after a retirement every acceptance is `SealedUnconfirmed { VerifyFailed }`, which a test
  pins. *Two acceptances on one wiki in one process no longer interleave* (a lock per wiki; they once sealed one
  change's message over the other's file). A rotation whose retirement fails is a `Rotation` that says the old
  key is still trusted, the command line audits an act before and after it and refuses to begin one it cannot
  record, and the wiki record follows the key store. A failed wiki creation now removes its sealed key record.
  The audit table also refuses `INSERT OR REPLACE` over an existing position. Seed paths are scrubbed from
  prikk's words before they become errors; the seed directory must be owned by the service's user and not
  writable by others, and a live call touches it so a long acceptance is not taken for a dead one. The gates
  catch `Principal as P`, glob and group imports, function-call spellings of route registration and
  `routes.rs` at any depth, and a surface naming the signer; their matcher is a lexer now, so `impl X` or
  `dyn X` cannot hide `X`. `Decision` is `#[must_use]`. `inklkunn audit export` writes the trail as JSON
  Lines. The write ceiling of the signer's prikk calls is **still the fixed 1 GiB** the handoff asked to
  measure and replace; that measurement was not done (see the review request).

Corrections to handoff 002 (the architect's review of 2026-10-29, `identity-keys-and-signing-corrections-handoff-v1`).

- **A key store is never made by accident, and its creation is one critical section** (C4, IS-17).
  `Signer::open` refuses a key directory with no store and names the path; `Signer::open_creating_store` (what
  `inklkunn wiki keys create` uses) makes one. Creation takes an exclusive `flock` across the emptiness check and
  the header's link, so the loser of a race opens the winner's store instead of being told its directory "is not
  a key store", and a crash's leftover temporary file no longer blocks creation for good. `rustix` (`fs`) joins
  the signer for `flock(2)` (no new lock entry); `std::fs::File::lock` needs Rust 1.89 and the minimum is 1.88.
- **A memory ceiling is never a refusal or an unconfirmed seal** (C1, threat model C-9a). Every call the signer
  makes runs under a ceiling from a costed rule per verb, sized from the store and the bytes of the change
  (measured on prikk 0.55.0, ledger PK-38), replacing a fixed 1 GiB that `verify` of one 300 MiB attachment
  exceeded; a 300 MiB attachment is now accepted, and so is the change after it. A death by the ceiling uses the
  driver's own classifier and is `CeilingExceeded` (nothing committed, worktree as it was), `Queued { ceiling }`
  (a patch is queued) or `SealedUnconfirmed { CeilingExceeded }` (sealed, not confirmed; never "verify failed"); a
  `verify` stage that failed with the whole message `i/o error: out of memory` is the ceiling too.
- **Each write verb sees only the seed it signs with** (C2). `commit` the author seed; `seal` and `branch create`
  the maintainer seed; `init`, `trust`, `mv`, `branch switch`, `verify` and `log` none (a stand-in lists what each
  can see).
- **One writer per wiki across processes** (C3). Every act that writes a wiki's repository or key record takes an
  exclusive `flock` on `<root>/<shard>/<id>.lock` (never inside `.prikk/`); another process, such as the command
  line beside a running server, is refused at once with `Busy`, naming the process that holds it. The kernel drops
  the lock with a killed holder.
- **The signer checks the files, not only the message** (C5). A SHA-256 over the prepared change (files sorted,
  removals, renames in order) joins `ExpectedMessage`; a change altered after the record is `ChangeMismatch`
  before one prikk call, seed or file. `sha2` joins the signer (no new lock entry).
- **Seed directories are swept by liveness, not age** (C6). A seed directory is born locked and held for its
  call; a start removes every directory it can lock, at once, and none a live call holds; removal is by handle
  (`O_NOFOLLOW`), never following a link. The heartbeat is gone.
- **Principals and key operations need a witness** (C7). An account principal is built only with the process's one
  `IdentityAuthority` (held by the authenticator) and has private fields; `create_keys`, `rotate_keys` and
  `create_repository` (so `create_wiki`) take the process's one `KeyAuthority`. Compile-fail doctests show the
  refusals. *API changes:* `Principal::Account` holds an `AccountPrincipal`; `Authenticator::new` takes the
  authority; `create_wiki` takes the key authority; `RepositoryBootstrap::create_repository` takes it.
- **Outbound HTTPS is a confined `curl`** (C8, IQ-3). New lower-layer crate `inklkunn-fetch` runs `curl` in its
  own bubblewrap vector (network shared; no repository, key or seed; `/usr` and the CA bundle read-only; fresh
  `/tmp`; cleared environment) at exactly the addresses the egress guard pinned: https only, no redirects,
  bounded time and bytes, no proxy, no config file. The `Authorization` header and the form body travel on
  curl's standard input and appear in no argument, error, `Debug` output or log. No TLS crate enters the lock
  (209 → 210: the new member). The boundary gate makes it the third crate allowed to spawn (`bwrap` or `curl`
  only), depended on by the binary alone, and the only one that may name `curl`. The binary carries the
  `HttpsFetcher` adapter (guard + fetcher), unused until OpenID Connect is switched on in M2.
- **The OIDC round trip survives the browser** (C9). The callback is answered with a `Landing`, a 200 page that
  moves the browser on with a same-site request (a `SameSite=Strict` session cookie is withheld after a redirect
  from a cross-site-initiated navigation); the login-state cookie is `Lax`, `__Host-`, `HttpOnly`, `Secure`, ten
  minutes, and removed by the callback. Checked once in headless Chromium 156. *API change:*
  `Authenticator::finish_oidc` takes the path to land on and returns `OidcSignedIn { signed_in, landing }`.
- **Smaller items from the readings** (C10). Store schema **6**: `role_grants` has foreign keys to `accounts`
  (the migration rebuilds the table and refuses by name, rolling back, when a grant names an account that does
  not exist); `inklkunn serve` warns on a non-loopback bind with no declared trusted proxy (no setting exists
  yet); an account holds at most 100 live sessions (a sign-in beyond that ends the oldest, never refused).
- **A rotation records where the old key stopped, and a seal after that point is reported** (C11, DR-10). The
  key record (now format 2; format 1 still opens) keeps, for every maintainer key a rotation replaced, the
  newest block of every view at that moment and whether the key was retired. `inklkunn wiki keys status` (and
  every rotation, into the audit trail) reports every block such a key sealed that is not in the history up to
  those points: a leaked seed used against the repository while the service's records are intact. It changes
  nothing, `status` exits non-zero on a finding, and it cannot run on a repository that does not verify (after
  `--retire-old`; ledger PK-39: prikk prints who sealed what only in `verify`'s text).

RFC 003 — the read path, in progress (handoff 003 T1 – T3). Still no wiki page is served; the pages that exist
are the language switcher and the notices.

- **The web foundations** (RFC 003 D-5; handoff 003 T1). `inklkunn-web` holds what every later page inherits.
  *Two origins, one listener:* a request goes to the router of the origin its `Host` names, and a host that
  names neither is misdirected (421), so the content origin never answers an application route and the
  application never serves wiki-authored bytes. *Headers on every response* (200, 304, 404, 405, 421, errors),
  set in one function that a handler cannot override for the security headers: a Content-Security-Policy with
  `default-src 'none'` and **no script source at all** (one stylesheet from the application origin), a
  sandboxed policy on the content origin, `nosniff`, `Referrer-Policy: same-origin`, `Permissions-Policy`,
  frame denial, cross-origin policies, HSTS on https, and `Cache-Control: private, no-cache` with `Vary` unless
  a handler says otherwise. *One route registry:* routes are registered in `routes.rs` only (a gate), each with
  an action or a stated public reason, and a test fails any route that could shadow a page title (nothing but a
  wiki's slug and the reserved prefix `-/` may precede one). *Validated at start, every refusal named:* the
  bind address and the two origins are checked together (http only for loopback; the origins differ; on a
  reachable address the content origin has its own host), `Sandbox::Unconfined` needs the `--dev-unconfined`
  flag and prints a banner, prikk must be found at the floor, the store must open. `inklkunn serve [--config
  FILE]` reads `NAME=value` lines (a typo is refused with its line number) under the environment;
  `--version` prints the floor and the prikk found. The only route is `/-/health`. Dependencies: `axum`,
  `tokio` (1.54.1, past RUSTSEC-2026-0386) and `tower-service` (+26 lock entries, measured).

- **The words, the layout and the stylesheet** (RFC 003 D-6; handoff 003 T2; no new dependency). Every sentence
  a page says is a message in a catalog (`inklkunn-web::catalog`): stable keys, whole sentences with named
  placeholders, plural forms, and typed slots for a link or for a name in another language, so a message cannot
  carry markup. English is the source; Japanese is compiled in as a **preview**: the language switcher offers it
  with the word "preview" beside it, and it is chosen only by the reader (one `HttpOnly`, `SameSite=Lax` cookie
  holding a language code), never from a browser's `Accept-Language`, until the reviewers named under DR-7
  sign it off. The switcher at `/-/lang` is a form per language that needs no script, answers a form from
  another site with a refusal page, and returns only to a local address. `docs/glossary.md` fixes the words in
  both languages (a test holds it equal to both catalogs) and retires the version-control vocabulary (`seal`,
  `commit`, `rebase`, `patch`, `block`, `ref`) outside explanations a reader opens on demand. One base layout (a
  skip link first, a banner, one `main`, a footer, `lang` and `dir` on `<html>`) and one stylesheet with light
  and dark colour tokens, served from the application origin under a name made of its own bytes with a
  year-long `immutable` cache lifetime. The tests every later page inherits, each with its planted violation:
  the catalog audit (missing, orphan, duplicate, mismatched placeholders, plural forms, markup, braces),
  literal text in a template or a source file outside an allowlist whose dead lines fail, `|safe`, the retired
  words, nineteen structural rules over every page state in both languages parsed with `html5ever`, and the
  stylesheet checks (contrast of every pair in both schemes computed from the tokens, colours only as tokens,
  logical properties only, focus, reduced motion, 24 px targets, forced colours, nothing loaded). A one-off
  headless-Chromium run, which is not part of the build, found no sideways scroll at 320 px, with or without
  the text-spacing override, in either language; no person using assistive technology has tested any of it,
  and no fluent reader has read the Japanese. *Output change:* an unknown address on the application origin is
  now a 404 page in the visitor's language, not the text `Not found.`; the content origin's 404 and the 421 are
  one catalog sentence of plain text; `/-/health` and the 404 handler moved out of `routes.rs`.

- **The read path** (RFC 003 D-2; handoff 003 T3; no new dependency). `inklkunn-core::read` serves a page from a
  held tip: the title index (titles, aliases, redirects, page ids) is built from **one `extract` of the tip** into
  the wiki's scratch directory, once per tip however many readers meet it, and rendered pages are cached by the
  tip's state id, the path, the catalog language and the link base. A cached view makes no prikk call and a miss
  makes one once the index is there (a counting harness holds both). Everything a page carries reaches a template
  only as `SafeHtml`, which only the `ammonia` sanitizer can construct (a policy built from the markup's own
  vocabulary plus the profile's raw-HTML subset, empty today; a cached row is sanitized again on the way out); the
  cache has no field for a verification result. `extract`'s refusal for want of prikk's checkpoint record is the
  ordinary "could not be read now" and flags the wiki for a refresh; a request never passes
  `--allow-full-replay` (a test scans the driver's sources). The store gains **schema 5** (derived pages, the title
  index, and the wiki's checkpoint refresh; a database at 4 migrates forward with its data) and the driver an
  optional size hint that stands in for the store walk (flat verbs no longer walk the store). `inklkunn-markup`
  writes a block identifier as the `id` of its block (MKUP-12) and renders `![[Page]]` to depth 2, refusing a cycle
  and naming it (and a budget of 32 pages and 4 MiB per page, which the handoff does not state). Measured on
  spike A's corpora with prikk 0.54.1, a cold page on 10,000 pages takes about 0.55 s at 76 MiB and **about
  0.98 s at 212 MiB** (0.38 s and 0.64 s of it the index build), which is at the 1 s PERF-1 draws; a cached view
  takes 0.2 ms. *Not done and stated:* an author's own HTML that spells an element the renderer writes (a plain
  `<a href>`) passes the sanitizer, without `rel="nofollow"`; a stale page is not served when prikk is busy
  (OP-03). *Output change:* a block identifier is the `id` of its paragraph or block (`<p id="^p1">`), no longer a
  separate empty `<span>`; `![[Page]]` of a page shows that page (it was a link). *API changes:*
  `StorageError::Refused` carries the refusal's `reason`; `WikiStore` has two more methods
  (`request_checkpoint_refresh`, `record_checkpoint_refresh`); `RenderLinks` has three more for transclusion.

Follow-on to RFC 001 (issue IS-7, `verify-verdict-honesty-handoff-v1`).

- **A memory limit reached while checking a repository is reported as *could not be checked now*, never as a failed
  verification.** Under a memory ceiling prikk's `verify` may print a *complete* failing report whose `objects` stage
  failed with `i/o error: out of memory` (ledger PK-22). The driver now returns a failing report as a verdict only
  when every stage ran to an outcome: `evaluated`, `failed` with a finding, or `not_evaluated` behind a stage of the
  same report that failed with a finding. A stage that ran out of memory, a `halted` stage, a status the driver does
  not know, or a `not_evaluated` stage with no such blocker makes the report partial, and a partial report is
  `CeilingExceeded`. The out-of-memory message is matched only whole, after the prefix `i/o error:`, never as a
  substring. *API change:* `Stage` carries `message` and `blocked_by` and is read through `Stage::outcome()`;
  `Verification::is_partial()` and `stage_summary()` are new.
- **The completeness rule holds whatever the exit code, and an empty stage list is partial** (review V1, V2 of the
  driver follow-on). A failing report on exit 0, which prikk's contract says never comes, is a verdict only if it is
  complete; a report with no stages is not one prikk prints and is read as the memory limit.

Handoff 003, the notes before T4 (the architect's review of 2026-10-29).

- **Raw HTML an author wrote is shown as text, never as markup** (IS-14). While the profile declares no raw-HTML
  subset, an element a page's author spells out — a link that looks like an internal wiki link, a callout, a heading
  id, a block marker — is rendered as visible, escaped text, and a hidden comment stays hidden. The markup crate
  records the byte ranges of the Markdown source that *it* wrote and treats an HTML event that is not wholly inside one
  as the author's, so no spelling of the renderer's own elements can pass as it. The sanitizer stays as the second line.
  *API:* `AuthorHtml` and `render_page_with_html`; `render_page` and `render_html` escape.
- **Reads are pinned to the tip's block.** A view's tip is its state id and the block that state belongs to (one `log`
  per new state); `cat` and `extract` read at the block, so a write between two calls of a request cannot cache newer
  content under an older key. The first miss at a new tip is four prikk calls (the list, the log, the extract, the
  `cat`), a hit none.

Handoff 003 T4 (the page view; RFC 003 D-1, D-5).

- **A wiki's pages are served.** `/<wiki>/<Title>` (and `/<wiki>/~<view>/<Title>`), with the wiki's front door
  (`/<wiki>`: the page *Home*, else the about page), `/<wiki>/-/about` (license, default view, the accessibility
  statement that says no person using assistive technology has tested the site yet), `/<wiki>/-/verification` and
  `/-/wikis`. A title that resolves through an alias or a redirect says *redirected from*; a near title says what
  was asked; a missing page is a 404 that says so, with *Propose a change* shown disabled and a note that proposals
  arrive with the next release (no dead link); an ambiguous title lists its candidates; a redirect that leads nowhere,
  a page that cannot be shown, an unknown view and a title that cannot name a page each have a page in the reader's
  language. A page's own headings move down one level (its title is the page's one `h1`).
- **Existence is neutral.** A wiki that is not there and a wiki the visitor may not read give the same answer, byte
  for byte, for every address under it, including the verification form.
- **The badge is the record's.** Every page shows *Verification: Verified | Verification failed | Could not be checked
  now | Not checked yet*, read from the wiki record for that request, never from a cache; a page served stale says
  *Could not be checked now* whatever the record says. The verification page runs `verify` on request (a form, same-site
  only, never repeated within a minute), records the outcome, names the stages that did not come out well, and keeps a
  check that could not run (busy, over its limit, not started) apart from a verdict.
- **Serve-stale** (OP-03): when prikk cannot be asked, a page whose copy this server holds for the last tip it saw is
  served labelled as possibly out of date; a page it does not hold is *could not be read now* (503, `Retry-After`),
  never rendered from nothing.
- **405 and undecodable addresses are pages** in the reader's language with the shared headers.
- **Settings** (all optional, see `inklkunn` config): `INKLKUNN_TIP_TTL_SECS` (5), `INKLKUNN_INDEX_MAX_MIB` (4096; the
  index build extracts the wiki into the data directory for a moment, so it needs that much free disk),
  `INKLKUNN_INDEX_MAX_FILES` (200000), `INKLKUNN_PAGE_MAX_KIB` (1024), and `INKLKUNN_TRUSTED_PROXIES`, which ends the
  start-up warning for a reachable bind. *Not yet:* sign-in is not served, so every visitor is anonymous and only public
  wikis can be read.

Handoff 003 T9, the measurements (IS-12; corrections follow-up F1).

- **The read driver's cost table, measured on the single-large-attachment shape through the driver's own vector**
  (`prlimit` + bubblewrap, the repository mounted read-only) at 24, 64 and 200 MiB on prikk 0.55.0: `tree`, `cat`,
  `extract`, `show` and `diff` need **2.0 × S**, `verify` **3.0 × S**, at every size. The table (`tree`/`cat` 2.1 ×,
  `verify` 4.1 ×, ceilings 1.5 ×) holds with margin; **no multiple changes**. (The 5.0 × S for `verify` that PK-20 and
  PK-38 record is the *writable* `verify` of the signer's write path; the read vector is read-only.)
- **`tools/spikes/spike-a-write.py`** measures the write verbs the signer's table (`cost.rs`, PK-38) is derived from;
  `crates/inklkunn-prikk/examples/measure_vector.rs` the read verbs through the vector; `tools/spikes/make-attachment-shape.sh`
  builds the attachment shapes. Their outputs are under `rfcs/handoffs/001-foundations/spikes/`, and `docs/UPSTREAM.md`
  step 5 names them.

Handoff 003 T8 (the read API; RFC 003 D-13; no new crate).

- **The read API, GET half** (external design API-01, API-02, API-04). Under `/<wiki>/-/api/v1/` (the reserved
  `-/`, so no title can collide; the version is in the path): `pages` (a list, in cursor pages of at most 100, with
  the `namespace` and `kind` filters and a `view`), `pages/<title>` (metadata, table of contents and the sanitized
  HTML fragment; an alias or a redirect leads to its page and says so; served stale and labelled when prikk cannot be
  asked), `raw/<title>` (where the source is: the storage path; the source itself stays on the content origin),
  `fragment/<title>` (the HTML alone). **Not in this build, and answering the problem `not-available` (501) with the
  missing read named:** `history/<title>`, `revisions/<id>`, `diff` (which refuses a request without `path` first: there
  is no diff of a whole tree), `backlinks/<title>`, `health`, `search`, `changes`, and the list's `tag` and
  `changed_since` filters. Their reads are methods of `ReadService` in `crates/inklkunn-core/src/read/api.rs`, which
  the tasks that own them fill in.
- **Problem details (RFC 9457)** with a registry of 14 stable codes. The `type` is `urn:inklkunn:problem:<code>`, so
  it never depends on the host and is never a link that might not resolve; `title`, `detail` and `hint` are catalog
  messages in the reader's language (the language cookie, else `Accept-Language`, else English; Japanese stays a
  preview chosen only by the reader), and the `type`, `status` and extension members do not change with it. Unknown or
  repeated query parameters are refused by name, a page size above 100 is refused and never trimmed.
- **`ETag` and `304`** on every success (a hash of the body; checked only after the caller was allowed to read), a
  `Link: </-/api/v1/openapi.json>; rel="service-desc"` header on every API answer, and **existence-neutral 404s**: a
  wiki that is absent and a wiki the caller may not read give the same problem, byte for byte, whatever the path,
  query or `If-None-Match`; the right to read is checked before the query is.
- **The OpenAPI 3.1 document** at `/-/api/v1/openapi.json`, generated from the router's route table and the
  per-endpoint descriptions in `crates/inklkunn-web/src/api/describe.rs` (the handlers check the query with the same
  parameter descriptions the document is built from). A route without a description, or a description without a route,
  fails the build of the document; tests hold it both ways and check the document's structure.
- **Dependency:** `serde_json` becomes a direct dependency of `inklkunn-web` (already locked; the lock gains one edge,
  no package). axum's `json` feature stays off.

Handoff 003 T8, completion (the read API's seven stubs become real reads; no new crate, no new external dependency).

- **`history/<title>`, `revisions/<id>`, `diff`, `backlinks/<title>`, `health`, `search` and `changes` are real.** Each
  calls the read the corresponding web page calls (`page_history`, `change` and `page_at`, `page_diff`, the link graph,
  `stale_pages_in`, `search`, `changes`) and shapes the result as JSON, described in the OpenAPI document (a schema
  for each answer, an `enum` for a parameter that takes words) and held to it by a test in both directions (every answer
  validates against its schema; every declared member is seen). The history is stepped by cursor (a step is at most 20
  rows and may be empty with a cursor: the same step the page takes); a revision is a change by its `id` and, with
  `?title=`, carries that page as it stood after it; **`diff`'s `path` is the page's title** (the web diff's address; it
  was the storage path) and the points may be left out (`to` is the tip, `from` the change before it); `backlinks`, `health`
  (`list` is required: `wanted`, `orphans`, `dead-ends`, `redirects`, `wants-help`, `stale`) and `changes` are in cursor pages of at
  most 100; `search` returns at most 50 hits whose snippet is an **array of `{text, marked}` segments, never HTML**.
  Health rows carry what would resolve them as a **code** (`link-to-it`, `retarget-or-remove`, …) from one list shared
  with the pages (`Resolve`), so the words and the codes cannot disagree. `changes` takes `view`, `namespace`,
  `automated` (`show`, `hide`, `only`), `limit` and `cursor`, checks every change against the principal exactly as the
  changes page does, and says how many it left out (`left_out`).
- **People are what the message says.** Every row that has people carries `provenance` (`kind`, `proposed_by`,
  `accepted_by`; `not-recorded` for a message not in the service's form, which names nobody) and `people`, the sentences
  the pages say, produced by the pages' own functions; no member says a person signed.
- **Cursors.** A cursor of one list is refused by every other (`invalid-cursor`): paths for pages, the change number for a
  history, an offset stamped with the tip and the list for backlinks and health (a cursor does not outlive its tip), and a
  hash of the last change for the changes (a cursor never carries a block id).
- **One new problem code, `change-not-found` (404)**, for an id that is not a change of the view (and for the diff
  of the first change, which has nothing before it); the registry has 15 codes. `not-available` stays, for the list's
  `tag` and `changed_since` filters. Three catalog messages (English and Japanese, glossary rows).
- **JSON answers write `<`, `>` and `&` as `\u003c`, `\u003e` and `\u0026`** (the same document to any JSON reader), so no
  markup of an author's is markup on the wire in any endpoint.

Handoff 003 T5 (history, change, difference and permalinks; RFC 003 D-4).

- **A page has a past you can read.** `/<wiki>/-/history/<Title>` lists the changes that touched the page, newest
  first, each with the change's number, its summary, what it did to the page (created, edited, removed, moved from or
  to another title — a rename is an event, and the history goes on under the old title), who proposed and who accepted
  it as the change's message records them (CT-03; a message in another form names nobody and is said to), and flags
  (an undo, an import, made by the wiki service, the first change). `/<wiki>/-/change/<block>` says *Signed into the
  history* and, for a change that came from a proposal, *signed by the wiki service on behalf of …, accepted by …* —
  never that a person signed — and lists what the change did (pages by title; attachments and other files unnamed).
  `/<wiki>/-/diff/<from>/<to>/<Title>` shows what changed on the page between two changes with `ins` and `del` that
  carry a text alternative, a text summary, and the changed words marked by inklkunn (labelled as inklkunn's; the
  lines are prikk's, and writing the marked model back gives prikk's hunk byte for byte).
  `/<wiki>/-/at/<block>/<Title>` shows the page as it was after a change, with a banner that links to the current page
  and no proposal button. A view other than the default is named by `?view=`. There is no time on any of these pages:
  prikk's log carries none. Every address opens with the wiki's read check, so a private wiki and an absent one give
  the same answer.
- **Bounded reads.** prikk's `log` lists a view's changes and nothing about paths, so a page's history is the view's
  log, read once per tip and held (at most 10,000 changes), with each change's `show` kept by block id for good and
  filtered to the page's path; a request makes at most 24 `show`s it did not already hold and inspects at most 400
  changes, and when it stops early it says where to go on. A difference is exactly one `diff`, always `--path <the
  page>`, between two changes of the view's history; a whole-tree diff is never asked for. A permalink reads the page's text at the block (one `cat`) and decides
  which links lead to pages from the titles of the view's tip, because an index of every block a reader names would
  cost an extract each; its render is held in memory only. A change too large for prikk's report to fit the server's
  output bound is listed as such, never skipped. *API:* `ReadService::{page_history, change, page_diff, page_at}` and
  the types of `read::history`/`read::linediff`; `forget_wiki` also forgets the log.

Handoff 003 T7 (RFC 003 D-11, D-12; hold notes IS-8, IS-9, IS-13).

- **Handoff 003 T7: `inklkunn wiki create`, `import-folder` and `export` in the binary.** `wiki create <slug> --name
  <name>` is *create wiki* with the real signer and key store (`--license`, `--lang`, `--visibility` optional); it
  makes the deployment's store and key store when it is the first act. `wiki import-folder <wiki> <dir>` commits a
  folder (`pages/**/*.md`, `attachments/**`) as **one accepted change under the system principal** (`Kind: import`,
  `Imported-From: folder sha256:<digest of the files>`) through `Accept`: the plan is the dry run (`--dry-run` prints
  the same report and writes nothing), it walks the folder without following a link, and **any refusal refuses the
  whole import** with every reason named and no content repeated: a link, a device or a pipe, a name that is not UTF-8
  or not ASCII, a path over prikk's 1024- and 255-byte caps, a name a repository refuses (the signer's own rule), a
  page that is not UTF-8 text or whose frontmatter the parser refuses, a duplicate page id, two paths one
  case-insensitive file system cannot tell apart, a path the wiki already has (`--replace-existing` replaces it).
  `wiki export <wiki> [--bundle <dir>] [--archive <file>]` writes a Portable Wiki Bundle at fidelity level 3 (the
  files of one tip as stored, extracted by block id; `history/<page id>.jsonl` from `history()` and `change()` with
  the message's people as authors; `users.yaml`; `wiki-bundle.yaml` with the fidelity, the real counts, the block it
  is as of, the interwiki map and the SHA-256 of every other file) and/or prikk's own archive. A bundle is built
  beside its destination and renamed into place only when complete; the destination is never overwritten. Every one
  of these acts is audited (`system:operator-cli`; begun and ended). *Not built:* offering the exports from `-/admin`
  as downloads from the content origin, which needs sign-in pages that do not exist yet; `users.yaml`'s
  pseudonymization option.
- **R6 (handoff 003 corrections): the bundle manifest follows wiki-commons.** `checksums` is now the *name* of a
  `SHA256SUMS` file (`checksums: SHA256SUMS`), written beside the manifest, with one `"<sha256>  <path>"` line for
  every other file of the bundle, in path order (`sha256sum -c` reads it); the object that held the sums is gone. A
  path with a line break is refused rather than written into the file. `inklkunn_core::bundle::ExportFacts` loses
  its `checksums` field; `bundle::CHECKSUMS` and `bundle::sha256sums` are new. Every manifest the code writes (the
  creation manifest, an export's, and a real wiki's export) is validated in tests against wiki-commons'
  `schemas/bundle-manifest.schema.json` (a copy under `crates/inklkunn-core/tests/fixtures/`, wiki-commons 0.4.0, its
  commit recorded beside it), by a small checker of the tests' own that fails on any schema keyword it does not
  apply (no JSON Schema crate is in the lock). `import-folder` lists `SHA256SUMS` among the entries it does not read.
- **R8 (handoff 003 corrections): the export sweeps, never replaces, and counts.** An export begins by removing what
  a killed one left: `export-<pid>-<nanos>` in the wiki's scratch directory and `.<name>.partial-<pid>-<nanos>`
  beside the destination, only when the process that made it has ended. The finished bundle is moved in over an empty
  directory the export has just made itself with `mkdir`, so a name taken meanwhile (even by an empty directory) is
  refused and left alone; `std` has no `RENAME_NOREPLACE`, so a window remains in which another process removes that
  empty directory and makes its own. Pages whose history has no file because the page id cannot name one, or two pages
  share it, are counted: `export.histories_not_written` in the manifest, `Exported::histories_not_written`, and a
  clause in `inklkunn wiki export`'s report. A shared id's one mixed history file is no longer written.
- **The signer's keyless writable mode** (IS-8, IS-9). `inklkunn_signer::Maintenance`: the repository writable, **no
  key store, no secret, no key directory mounted and no seed variable**, for exactly two operations that write inside
  `.prikk/` and sign nothing. `archive export` (its own cost rule, a flat 16 MiB measured at 0.4 to 3.5 MiB on stores
  of 3 to 200 MiB, and the pinned report schema `prepo-export-report-v1`) copies the archive to the destination with
  mode 0600 after checking its size against prikk's report. The **checkpoint refresh** is a `verify` with the
  repository writable (the existing `verify` rule; 2.0 × S, 5.0 × S for one attachment, re-measured) and re-records
  prikk's checkpoint record that `extract` anchors on. Both take the wiki's write lock, so an export never runs beside
  an acceptance, a key act or another export, in this process or another (a second is told the wiki is busy). The
  binary runs the refresh at every start for each wiki whose last refresh ran under another prikk version or whose
  refresh a reader asked for, and records it in the wiki record (`record_checkpoint_refresh`) only when `verify`
  ran to a complete passing verdict. New sandbox constructor `Mounts::write_keyless_with_output`, named in the
  signer-only list of the key-reachability gate. *No new dependency crate:* `sha2` and `serde_json` are added as
  direct dependencies of `inklkunn-core` (lock +0 crates).
- **R2, R3 (handoff 003 corrections): the archive copy no longer follows a link or removes a stranger's file.** The
  archive's temporary file is opened with `O_NOFOLLOW` (and `O_NONBLOCK`), checked with `fstat` to be a regular file
  on the scratch directory's device, and measured and copied from that one handle; a link there is refused as damage
  (a compromised prikk could otherwise have inklkunn copy any file it can read into the operator's archive). A failed
  copy removes the destination only when this call created it. No new dependency (`rustix` was already the signer's).
- **Wiki creation is kill-safe** (IS-13). A creation is bracketed by a **creation mark** (`<id>.creating` beside the
  repository, made durable before the first directory, locked while the creation runs, removed after the record is
  stored), and `sweep_unfinished_creations`, run by every `wiki create` and every `serve` start, removes whole what a
  creation whose process is gone left: the sealed key record, the repository, the scratch directory, the lock file
  and the mark. A creation that has stored its record keeps the wiki and only loses its mark; a creation that is still
  running (another process) is left alone; one the sweep cannot remove whole keeps its mark and is retried at the next
  start. Proved by a `SIGKILL` inside each prikk call of the signer's part (`init`, three `key` calls, `trust`, `log`,
  `commit`, `seal`, `log`; `crates/inklkunn-signer/tests/creation_kill.rs`) and by a stop after each of the seven
  steps with the real signer and key store (`crates/inklkunn-core/tests/creation_kill.rs`). *API:* `create_wiki`
  gains `create_wiki_observed` (the same, naming each step), `CreateWikiError::Marked`, `sweep_unfinished_creations`;
  a failed creation's cleanup now removes the key record before the lock file, which stops the lock file being
  re-made after it was removed. `RootLayout` gains `creation_mark` and `creation_marks`.
- **F5** (handoff 002 corrections). Opening a key directory that holds files but no store header says so ("the
  directory holds files but no header; it is not a key store (or its header was removed)"), not "there is no key
  store … check the key directory setting"; an empty directory (the creation lock and a creator's temporary file
  aside) is still "no key store".
Handoff 003 T6 (recent changes, feeds, search, health, discovery; RFC 003 D-7 … D-10). No new external crate
(`unicode-normalization`, already locked for the markup crate, is now also a dependency of `inklkunn-core`).

- **Recent changes** at `/<wiki>/-/changes`, over the changes of all the wiki's open views (a change the views share is
  listed once): the summary, the people from the patch message (proposed by, accepted by; *made by the wiki service* for
  an import; a change sealed outside the service is listed by its first line with *the people are not known*), the pages
  it touched as links, the view, and *First seen here*. Filters by namespace (a title prefix), view, the wiki service's own
  changes (show, hide, only) and, for a feed, one page; a filtered list says so, names the filters in use and links to the
  unfiltered one. Every change is checked with `authorize(Read)` against its view and each page it touched; changes the
  reader may not read are left out and the page says so. **prikk's log carries no time**, so the time shown (and every
  Atom `updated`) is when this server first saw the change, kept in the service store (schema 7, `block_seen`; the cache's
  `clear` leaves it alone) and named so on the page. **No change is marked minor**: the patch message has no such trailer,
  so the `minor` filter exists in the query and passes everything, and the page offers no control for it.
- **Atom feeds** for the wiki, a namespace and a page (`-/changes.atom`, `?namespace=`, `?page=`): well-formed, every
  text escaped and characters XML cannot carry dropped, ids `urn:inklkunn:<wiki id>:<block id>` (stable across a rename of
  the address), absolute links, `rel=self`, newest first. The tests read them with a strict XML reader and check
  Atom's structure (RFC 4287 §4.1, §4.2), each rule with a planted violation. A wiki the reader may not read answers its feed
  exactly as a wiki that is not there.
- **Search** at `-/search?q=` over titles and aliases: **SQLite FTS5 with the trigram tokenizer** (the bundled SQLite has
  both; a test says so), one index per (wiki, tip) built from the title index in memory and replaced with the tip (store
  schema 7: `search_docs`, `search_fts`, `search_tips`). Texts are folded before they are stored and before they are
  asked (`fold`: NFKC, diacritics removed, kana voicing marks kept, lower case), so width variants, accents and case are one
  letter, and a Japanese title is found by any part of it (a query of fewer than three characters is a scan of the tip's
  texts, the same answer). Results show the title or alias that matched with the matching part in `<strong>`; the text is
  escaped and passes the page sanitizer, so an alias that is a script element is shown as its letters. When no page has the
  title searched for, the pages with similar titles come first, then *Create “…”* as a button that cannot be pressed (proposals
  arrive with RFC 004; no dead link). `-/opensearch.xml` describes the search.
- **Health lists** at `-/health` and `-/health/{wanted,orphans,dead-ends,redirects,wants-help,stale}`, from a link graph of
  the tip built on demand from one extract (every page read, parsed and its links resolved by the renderer's rules; held
  in memory per tip, never stored): wanted pages ranked by the pages that link to them, orphans, dead ends, redirects that
  lead nowhere, loop, run long or lead to a redirect, pages with status `wip`/`draft` or marked `stub`, and the pages unchanged
  longest (judged within the newest 100 changes, and said so). Each row says what would resolve it. **Backlinks** at
  `-/links/<Title>` list the pages that link to a page (or to a wanted title), each with the line of its source that makes the
  link, shown as text.
- **The stored file** at `/<wiki>/-/raw/<Title>`, byte for byte, **on the content origin only**: `text/markdown;
  charset=UTF-8`, `ETag` (the tip's block and the path), `Last-Modified` (when this server first saw the tip's block),
  conditional requests answered 304, `nosniff`, the content origin's sandbox policy, `noindex`, a `Link` to the page. The
  application origin refuses the address with the generic not-found page; a wiki that is not there, one the reader may not
  read and a title that leads nowhere are one plain-text answer. The content origin sees no session cookie on a deployment
  with its own host, so it serves the wikis anyone may read (a way to carry a signed-in reader across is an open question).
- **Discovery.** Every wiki page's head carries `canonical`, `license`, `search`, `alternate` (the wiki's feed; on a page also its
  Markdown source on the content origin and its feed) and `describedby`; a page adds `version-history` and `bookmark` (these
  two point at routes of handoff 003 T5). **schema.org JSON-LD is a document of its own** at `-/describe/<Title>`
  (`application/ld+json`, linked with `rel="describedby"`): the page policy is `default-src 'none'` with no `script-src`,
  and JSON-LD inside a page needs a `<script>` element, so the policy is not weakened for it. The site description document
  (`-/site.json`), `-/sitemap.xml` (public wikis only) and `/robots.txt` (the sitemaps of the public wikis, naming no other).
  A wiki that is not public says `noindex` in the page and in `X-Robots-Tag`.
- **Messages:** 126 catalog messages in English and Japanese (the preview), glossary rows for each, five concept rows
  (*orphan page*, *dead-end page*, *wiki health*, *first seen here*, and *wanted page*, *alias* and *the wiki service* are now in use).
  `-/changes`, `-/search`, the six lists, the index and the backlinks join the structural states in both languages.
- **Measured** (`cargo run --release -p inklkunn-core --example measure_search` and `measure_index`, 10,000 pages, prikk 0.55.0): building a
  tip's search index 20 ms (a rebuild 35 – 100 ms), an index of 8 MiB; a query through the index 0.3 ms at p95 (6 ms with twenty
  wikis' indexes in the same table), a one- or two-character query 3 ms (4 ms); the link graph's first use 1.9 s (one extract,
  every page read), then free; the first recent-changes page 1.7 s for 21 rows (one `show` of about 80 ms each, remembered
  afterwards), then 30 ms; the raw source of a page 0.13 s.

RFC 003 — corrections from the review of 2026-10-30 (R1 – R10, before 0.1.0).

- **A check that could not run never replaces a verdict** (R1; INT-6). The wiki record keeps the last verdict (*Verified* or
  *Failed*, with its time) apart from the last attempt that could not run (its time and why: busy, a limit, unavailable); a
  later verdict clears the attempt, an attempt never touches the verdict. The badge and the verification page read the
  verdict; *Could not be checked now* is said when there is no verdict yet, when the page itself is served stale, and, as a
  sentence of its own, for the attempt. **Store schema 8** adds `attempt_at` / `attempt_why`; a row that held `could-not-check`
  becomes `unknown` with the attempt kept. A check is claimed before it runs: one per wiki at a time (a concurrent request is
  told *a check is running*), at most `CONCURRENT_CHECKS` (2) at once overall, and the 60-second guard is read inside the
  claim from the record as it stands (a recorded time in the future counts as recent; an attempt the gate turned away does
  not). `VerificationState::CouldNotCheck` is gone; `WikiStore::record_attempt` and `WikiRecord::last_attempt` are new.
- **R4 — `import-folder` does not trust the folder between the plan and the run.** The plan records the device and
  inode of every directory it walked and every file it found; the run checks that each directory above a file is still
  that directory (not a link, the same inode), opens the file with `O_NOFOLLOW | O_NONBLOCK`, compares the open
  handle's identity with the plan's, and refuses a file with more than one hard link (at the plan too). A directory
  swapped for a link, a file replaced by another with the same bytes and a pipe swapped in are each refused, and the open
  never waits on a pipe. Not `openat` from a directory handle: that needs `rustix` in `inklkunn-core` (decision request
  in the review request); the open flags are spelled per architecture (x86-64, aarch64) and a test proves them. The
  signer gains `make_fifo_for_tests` (behind `test-knobs`): the tests may not spawn `mkfifo`.
- **R5 — no refusal reason carries a byte of the folder's content.** A repeated frontmatter key is reported by line and
  rule (`line 2: a key is repeated (keys are unique)`), never by the key; every reason passes through the escaping
  names get.
- **R7 — `import-folder` against the wiki.** The wiki's files are read at one tip (`wiki_state`, one extraction): a name
  that collides in case with the wiki's, a page id the wiki keeps, a page path that is not the canonical one of its
  title, an attachment over the cap of one acceptance and an overflowing sum are refused at the plan. The plan carries
  that tip and the signer refuses the change if the view has moved (`pinned_tip` of the acceptance record; the message has no
  `Base` for an import) and writes nothing. Re-importing a folder the wiki already has, byte for byte (with
  `--replace-existing`), is *nothing changed* (exit 0, no act begun), and a mixed folder writes only what differs.
- **Correction R9: the start-up sweep.** Each unfinished creation the sweep removes (or cannot remove) is one audit event
  (`creation-sweep`, `wiki:<id>`; *allowed* for a removal, *failed* for one left behind), from `serve` and from `wiki create`
  alike. The sweep removes nothing when the store was made by this start (`wiki create` or `serve` found no `store.sqlite`), and
  nothing from a repository that already holds a sealed block (asked through the driver's `branch list` and `log`): both are
  reported as left behind, with the mark kept, for the operator. `sweep_unfinished_creations` takes the `Storage` and a
  `store_is_new` flag.
- **Correction R10: hardening and small points.** An image source is refused when it holds a backslash or any control
  character (tab, CR, LF among them) anywhere, so `/\host` and `/<tab>/host` no longer pass as paths. The content origin's
  `Cross-Origin-Resource-Policy` is `same-site` (nothing of ours embeds it: the page policy's `img-src` is `'self'` and the
  raw source is a link). The discovery documents (`site.json`, JSON-LD) write `<`, `>` and `&` as JSON escapes through the API's
  helper. The page body's heading and block ids are prefixed `h-` (`RenderOptions::id_prefix`), with the contents list, the API's
  `toc` and every link to one, so a heading "Main" cannot take the template's `main`; the derived cache is keyed by the prefix,
  so rows drawn without it are drawn again. Markdown on the line right after a closing `:::` renders as Markdown. A permalink's
  banner says that its links lead to the pages as they are now (`at.links`). The markup crate's scaling tests believe a ratio
  over the bound only when five measurements in a row are over it.

Follow-ups from the review of 2026-10-31 (handoff 003, S2 – S4).

- **S2 — the export's history count has a unit test of its shared-id branch.** The rule (a history file is written only for a
  safe id that exactly one page of the tip carries) is now one function, `history_file_allowed`, tested for a shared id, an id no
  page carries, and unsafe ids; a repository written by prikk directly can still hold two pages with one id.
- **S3 — the manifest uses wiki-commons' key for the export time.** `exported_at` is an RFC 3339 date-time (`inklkunn_store::record::rfc3339`);
  inklkunn's own export facts (`as_of_block`, `history_changes_without_a_page`, `histories_not_written`) are under the manifest's
  `inklkunn:` key, and the top-level `export:` is gone. The schema check in the tests now checks `date-time`.
- **S4 — the start-up sweep audits before it removes.** `sweep_unfinished_creations` takes a `SweepAudit`: `before` is asked ahead of each
  removal and a refusal (the trail cannot take the event) leaves the creation in place with its mark; `after` records the outcome
  (*allowed* when removed, *failed* when left behind). `NoSweepAudit` is for tests of the sweep itself.
- **S1 (follow-up of the review of handoff 003's corrections): `rustix` in core; the import walk anchored at one
  handle; the export's move with `RENAME_NOREPLACE`.** `rustix` 1 (`fs`, `std`, no default features, as the signer declares
  it) is a direct dependency of `inklkunn-core` (no crate added to the lock; a row in `docs/dependency-policy.md`, the
  inventory regenerated). `import-folder` opens the folder the operator named once (a link there is followed, as before, and its
  identity recorded), then opens every directory with `openat` relative to its parent's handle (`O_DIRECTORY | O_NOFOLLOW`),
  lists it through its own handle, and opens every file the same way (`O_NOFOLLOW | O_NONBLOCK`) and examines it with `fstat`
  on the handle; at the run each planned file is reached again from a fresh handle on the folder, component by component, each
  directory checked against the identity the plan recorded, the file against its identity and link count. A directory swapped
  for a link or another directory while the walk is in it can no longer redirect the walk. The inode pins stay as the second
  line; the reasons are the same, except that a file swapped for a link now says it is a symbolic link. The hand-written open
  flags and the `compile_error!` for two architectures are gone. The export puts the finished bundle in place with one
  `renameat2(RENAME_NOREPLACE)` instead of a `mkdir` and a `rename`: an existing destination, an empty directory included,
  is refused by the kernel in the same step, so the race with a process that makes the destination meanwhile is closed, not
  narrowed.

- **M38 (handoff 010 corrections, sixth round): `pin-check` refuses what it cannot read.** M35's YAML parser is not built: no
  YAML crate is in the lock, and none is added. Instead the three workflows are held to one canonical form that
  `pin_check::read_workflow` reads whole, and every line outside it is a refusal with its line number. `jobs:` is a line of its
  own, once (not `jobs: # all`, not `"jobs":`, not flow style); each job key is `^  [a-z0-9-]+:$` (no comment, quote or
  trailing space), and a job whose key is refused is read as no job, so the next job's timeout is never credited to the one
  before it; each job has `steps:` and one `timeout-minutes: <N>` among its own keys before it; every line that mentions
  `rustup` (in any case) is, whole, the pin's install with the components `rust-toolchain.toml` names, the minimum's install,
  `rustup default <pin or minimum>` or one of the two lines of the shimmed run, inside a block `run: |` of a job: a one-line
  `run:`, `rustup install`, `set -e; rustup toolchain install …`, `… && …`, `… || …`, a continued command, a trailing comment,
  `RUSTUP_TOOLCHAIN` and a `run: |-` block are all refused. `jobs_without_timeout` is now the reader's. The reviewer's shapes
  are planted failures, each refused; the guards count what the reader finds in the real workflows (at least 10 jobs, 6
  installs of the pin, 1 of the minimum) and hold that its install count equals the count of lines that start `rustup toolchain
  install`. The three workflows were already canonical and are unchanged. No new test that needs prikk.
- **M40 (handoff 010 corrections, sixth round), `user_namespace_violations`.** The rule compared the lift of the runner's
  user-namespace restriction with the first `cargo test` anywhere in the file and ignored `if:`. It now reads the jobs and checks
  each step that runs `cargo test`: a step of the same job before it (or an earlier line of the same step) must lift the
  restriction, and every `if:` in force on that lift (its job's and its own) must also hold on the test step, so a lift guarded by
  a condition the test does not share does not count. A lift in another job does not count, and the message names the job that is
  wrong. Planted failures: no lift, a lift after the test, the restriction set instead of lifted, a lift made optional with
  `|| true`, a lift under a condition the test lacks, a lift in another job, one job of two without a lift, no test at all.
