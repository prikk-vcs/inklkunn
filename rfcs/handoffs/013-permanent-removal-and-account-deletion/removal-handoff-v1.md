# Permanent removal and account deletion — Developer Handoff v1 (RFC 013; 0.7.0)

| | |
|---|---|
| Document | `inklkunn wiki remove` and `inklkunn account delete` (with `--imported-name`): the plan, the rebuild, the store's rewrite, old ids, tombstones, the words, and the rehearsal (RFC 013 D-1 … D-12). This is 0.7.0's R-4. |
| Status | RFC 013 accepted by the owner 2026-12-08 (Q-1 – Q-6 as recommended, after three checks against the owner's philosophy, two by independent reviews). **Assignable now.** R-0 and its maintenance chain (M0-1 – M0-30) are closed. |
| Basis | `rfcs/accepted/013-permanent-removal-and-account-deletion.md`: D-1 … D-12, *Corrections to the plan*, acceptance criteria 1 – 6, *How this was checked*, and the review record. Threat model v0.7: T-20 with C-20a – C-20h, C-15b, C-15c, C-15g, RR-15, RR-19. `docs/releases/0.7.0-plan.md` §2 (as corrected), §4 (exit criteria). R-0's measurements: maintenance handoff M0-3, M0-4, M0-6. Ledger PK-30, PK-57, PK-58. |
| Audience | The dev team. The two lenses of handoff 003 apply unchanged, and RFC 013's *How this was checked* is the reviewer's checklist. |
| Handback | One review request per group, in this order: **RM-T0** (measurements and two older defects), **RM-T1 – RM-T2** (store, grammar), **RM-T3 – RM-T4** (plan, rebuild, phases), **RM-T5 – RM-T6** (afterwards, accounts), **RM-T7 – RM-T8** (words, rehearsal), then RM-U1 – RM-U2, then the prikk 0.72.0 maintenance (P72, `../010-upstream-and-supply-chain-maintenance/maintenance-2026-12-prikk-0.72.0-handoff-v1.md`, a push of its own; all approved and on `main` by 2026-12-30, `5026a005`), then R-5, readiness, with RM-V1 first (the review result's last section). No calendar date (owner, 2026-12-27). **Evidence follows the local-load rules** (`../README.md`, *Local machine load*, rule C): the changed crates locally, with the doc build, the named mutations and the older-prikk passes a task asks for; the whole workspace and the shimmed pass come from the architect's release rehearsal. An independent reviewer reads each group that touches security. |

**The rules above every task:**
- **Nothing removes what was not hidden,** and nothing runs from the web. Every entrance is the operator's command line.
- **The claim is what was measured** (D-2, D-10). No sentence, in code, output or docs, says more than *no line of it
  survives whole anywhere inklkunn reads or writes, except where listed*.
- **No content, path or name in any plan, outcome, log, audit detail or record.** Ids, counts, categories, dates and
  line numbers only.
- **Every file written is owner-only, durable where the RFC says so, and a sibling of the wiki's directory in
  `RootLayout`,** never inside the live worktree.
- **The store stays append-only to every path but the run's one transaction** (D-6), and its triggers come back as the
  migrations wrote them.

## RM-T0 — Measurements first, and two older defects (RFC *Sequencing* 1; by 2026-12-10)

These decide how RM-T4 is built. Measure on the floor 0.54.0 and on 0.65.0, in a scratch repository made by the signer.
- **(a) Does a rebuilt block keep its id?** Build a short history, then build it again in a second repository with the
  same keys, parents, messages and trees. Say whether the ids are equal, and if not, what differs (D-4, *which blocks
  get new ids*).
- **(b) The two-patch block** (D-4, Q-2): a block of two patches that write and then remove one path, sealed onto a
  view, on both prikks. Its `log`, `show`, `verify`, and what the write index reads of it. Propose **the reserved path**
  (one no page or file can have: check `title→path`, attachments' `attachments/…`, and import-folder's rules) and
  quote the rule that makes it unreachable for writers.
- **(c) Change numbers:** after a rebuild of (a) with one two-patch block in place of a change, every view's
  `update_seq` for every change, old against new, including a child view made with `branch create --from`.
- **(d) Closing order:** on 0.65.0, `branch create --from` a closed view and a `commit --ref`/`seal --ref` onto it,
  refused; on 0.54.0, the same, and what it does. The order D-4 names (a view closed only after its own replay and every
  `branch create` from it; `heads/main` last) passes on both.
- **(e) The import's equal texts** (RFC *Recorded for maintenance*): a bundle whose history has two equal texts in a
  row. Does `import-bundle` stop on prikk's "nothing to commit"? If it does, the fix (the replay leaves a step out
  when the text equals the live text, as `Step::NotReplayed` does, and its report counts it) and a test.
- **(f) The read path masks by name** (RFC *Recorded for maintenance*): `ChangeInfo::with_hidden`
  (`crates/inklkunn-core/src/read/history.rs`) masks `Accepted-By` when its *name* equals the proposer's. Compare
  account ids (`who()` keeps the id), and a test with two accounts of one display name.
- **Mutations:** (e) the equal-text check removed; (f) the comparison by name restored.

Hand back as `.git-exclude/review-requests/0.7.0-removal-rm-t0-review-request.md`: (a) – (d) as tables with each
prikk's words quoted, (e) and (f) as commits.

## RM-T1 — The store: version 20 on demand, the rebuild act, the rewrite and redaction (D-6)

- **Version 20, applied by the run's first write** (the rebuild act, or an account deletion's first step), never by
  `open` and never by `--plan` (Q-4). Fresh stores start at 19.
  - **Transitional, and the code says so:** a doc comment on the on-demand path names its end (*the next release that
    changes the schema applies 20 on open and deletes this path*), and **a test fails if `SCHEMA_VERSION` passes 20
    while the on-demand path exists**.
  - Every reader of version-20 data treats a missing table as empty. Tests run both states.
  - `backup::check_untrusted` compares a version-20 backup with a fresh version-20 store.
- **Version 20 adds:**
  - **the rebuild act:** its plan digest, phase, the new repository's and key record's names, and per block the
    expected message and change digest; its end;
  - **the id map** (old block id → new block id, the removal), composed on a later removal so a lookup is one step;
  - **the redaction record** (table, row, removal), never old text;
  - **the account's deletion mark** (when, and the wikis done).
- **The rewrite, in one transaction** (a store method the run calls; nothing else can):
  - the plan digest checked again first;
  - every block-id column rewritten (D-6's list), the bases inside proposal revisions' and drafts' content included,
    `block_seen` with its old first-seen times;
  - every free-text column's copies of the removed text, summary or name redacted to a fixed marker; the message copies
    in `intents.message` and `system_acts.message`; the digests that commit to removed text; each removed act's
    tombstone notes, appeals' texts and decisions' reasons;
  - each affected table's protecting triggers dropped and **recreated from the migrations' text**;
  - the wiki's generation raised.
- **Schema tests (criterion 5):**
  - **every column that holds a block id is in the rewrite list** (a column added later without joining it fails);
  - **every free-text column is in the scan list**;
  - `sqlite_master.sql` is equal before and after a rewrite.
- **The clean file:** `secure_delete` on the run's connection; the wiki's derived rows dropped and rebuilt; FTS5's
  `secure-delete` and `optimize` on the shared search table; `wal_checkpoint(TRUNCATE)` retried for 60 seconds. No
  `VACUUM`.
- **Tests:** an unnamed hide still hides after a rewrite (the design-breaking case); a kill before commit leaves the
  store as it was; a v19 store opens and stays 19 through every 0.7.0 path but a run; the marker never appears in a
  rendered page or an export where a redacted text was shown (it says *removed*); planted text absent from the file and
  the write-ahead log after the checkpoint.
- **Mutations:** one block-id column left out of the rewrite; a trigger recreated from a hand-written string; the
  digest check at commit removed; `secure_delete` off.

## RM-T2 — The message grammar, the reserved path (D-4, D-5)

- **`message.rs` (CT-03)** gains, in its fixed order: **`Removed:`** (`content`, `summary`, `author`, `name`; the union
  across removals) and **`Rebuilt-From: <block id>`** (once); the actors **`removed`** and **`<account id> deleted`**
  (`Actor::Deleted`); **`Imported-Author: <kind>`** with no name. `Imported-Author` and `Imported-Summary` may be absent
  when `Removed:` names that part. The parser stays strict: each new form only with its `Removed:` entry.
- **The read side** maps each taken-out part to *hidden here*, never to a name or a word; `Who` gains the former member
  (by account id). `Who::Person`'s doc stays true.
- **The reserved path, `.no-effect` at the repository's root** (RM-T0 (b), ruled): refused to every writer by the
  signer's `repo_path` (proposal, import-folder, import-bundle, recovery's restore), and **left out by
  `read/history.rs`'s `classify`**, through which the write index, the change page and a page's events read a change's
  operations, so no surface lists it. A change whose only operations are on it is shown as *no effect since the history
  was rebuilt on `<date>`*. The rollback plan answers such a change on its own (not *not only pages*), and
  `reconcile.rs` reads the block's two patch messages as one change.
- **Dates:** a rebuilt change's time is its original's (the acceptance or system act whose block id RM-T1 rewrote, or
  `Imported-At`), **never the rebuild act's** (a test).
- **Tests:** round trips of every new form; each new form refused without its `Removed:` entry; an imported change with
  its author taken out reads *the author's name was removed by this wiki's operator*, never a source's name; a display
  name of the former member's form refused in both languages.
- **Mutations:** the parser accepting a nameless actor without `Removed:`; `classify` listing the reserved path.

## RM-T3 — `--list`, `--plan` and the refusals (D-1, D-2, D-3)

- **`inklkunn wiki remove <wiki> --list`:** every hide act in force, with D-1's fields; never content, a path or a name.
  The web moderation log shows each event's act id to the moderator (a new message).
- **`--plan --act <id> …`:** reads everything, writes nothing, applies nothing. Its report is D-3's list, in that order,
  ending with **what is not reached** (D-10) in the outcome's words.
- **Holders (D-2):** moderation's measure without bounds, over every revision of every path in every view, earlier and
  later, the tip, moves followed. A holder refuses unless hidden by a named act; *name act `<id>` too* when hidden by
  another; an untraced or unchecked revision refuses.
- **Listed, not refused:** shared whole lines, near copies (a run of eight words from a removed line), and a removed
  summary or name found as a case-folded string in messages, the store's free-text columns and tip pages; each with the
  removed revision's **line numbers**. A file's bytes by digest.
- **The store's free-text columns** by the same measures: an open proposal refuses; drafts and closed proposals are
  listed for redaction.
- **Every refusal of D-1 with its way forward,** named. Received history and blocks inklkunn did not seal name the
  export-and-import commands that exist.
- **The digest:** keyed with a random value the plan prints, over D-3's list (an imported name only as the set of blocks
  it selects). `--plan-digest` is required by the run.
- **Tests:** each refusal (criterion 2) by name; a holder in another view, an earlier holder, a holder at a closed
  view's tip; an edited copy listed as a near copy; the plan writes nothing (the store and the repository byte-equal
  before and after); the digest changes when any covered fact changes.
- **Mutations:** the holder bound restored to 50; earlier revisions skipped; an untraced revision counted as clear.

## RM-T4 — The rebuild, the phases, the marker (D-4, D-7, D-11)

- **The signer's `Rebuild` entry point:** bound to the rebuild act's list (as `ExpectedMessage` binds an acceptance),
  writing only into `<wiki id>.rebuild`, skipping the per-seal `verify`, **one `verify` at the end**, which passes or
  fails with exactly the key record's excused failures. Only `Rebuild` may close a branch, and only there (a test).
- **The history check first:** every block known to inklkunn's records and read by the strict parser; otherwise the
  plan refuses, naming the block.
- **The format:** `init --repository-format <old>` from 0.62.0; below it, refuse before building if the made format
  differs, naming both.
- **Views depth first, fork points from the history,** each closed view closed after its own replay and every
  `branch create` from it, `heads/main` last. Each close named in the plan with the signer's sentence for a close made
  outside inklkunn (M0-8). **prikk does not catch a wrong order** (RM-T0 (d)), so: a test of the schedule itself (every
  close after the view's last write and last `branch create`), and, **before the swap, a check that every view of the
  new repository is open or closed as the old one's was**, read from `branch list --all` in both and never from a
  command's refusal (prikk 0.67.0 lets a read without `--ref` read a closed current branch, ledger PK-60). **The new repository's current branch is the old one's;**
  where that one was closed, every other view is closed first and it is closed last while current.
- **Each change in its place:** operations replayed (renames as renames); removed content writes the parent's text;
  removed files write neither path; operations on paths the tree lacks dropped; a change left with nothing to write
  becomes the two-patch block (RM-T0 (b)); the message per RM-T2.
- **The build checks D-2 again** against every text it writes, and stops before the swap if the result differs from
  the plan's.
- **The key record (D-7):** the reset record written durably beside the live one at the end of phase 1; superseded keys
  marked retired; the *rebuilt on* entry. Refused during an unfinished retirement.
- **The marker `<wiki id>.removing`** (durable, as restore's): every write to that wiki answers the maintenance sentence
  (a new message, modelled on the lease's *being backed up*); recovery and backup refuse the wiki; reads pause from
  phase 2 to the end of phase 5 (the marker; phase 5 is a checkpoint). The run holds the wiki's write lease throughout.
- **The five phases** exactly as D-11 lists them; `serve` drops its memory of the wiki when it sees the raised
  generation; `serve`'s start completes an interrupted swap or refuses the wiki until it is done.
- **`--abandon`** until phase 3 commits (it says the store stays at version 20); after, it refuses and says to finish.
  **`--finish`** completes phase 5; if `serve`'s readers keep the checkpoint from completing, it says *stop `serve`,
  then run `--finish`*.
- **The act's states and digests** (RM-G3, RM-G4):
  - the planner reads every view's log and records each view's state at each block (`rebuild_states`);
  - for every failed acceptance whose revision the act redacts, it supplies the digest of the redacted revision's
    change against its moved base. The rewrite refuses if one is missing and lists each in `redactions`.
  - Test: no failed acceptance of a redacted revision keeps its digest.
- **Phase 5 is the checkpoint, recorded** (RM-T3 – RM-T4 review, ruling 1; replaces RM-G2's merge in the run). The
  search index's merge moves to `inklkunn compact` and to backup's staging copy while a compaction is due. RM-T4
  measured one merge at 12.3 s on a 1.7 GB store, and steps left three segments.
- **`inklkunn compact`** (the owner's ruling 2026-12-13; RFC 013 D-6): a top-level command beside `backup` and
  `restore`. It merges the search index (`optimize`), then runs `VACUUM` on the store, refused while `serve` or anything else holds the store (the same check
  `restore` makes), and audited. A store-wide record says *compaction due since <removal>*. The run's outcome and
  `inklkunn status` name the command until a compaction after the last removal has completed, and only then is the
  store file said to be clean. **Tests:** text freed before a run is in the file after the run and gone after
  `compact`; `compact` is refused while the store is held; status says it and stops saying it.
- **The kill matrix (criterion 4):** a kill in each phase, and between the store's commit and each rename, then a run
  again; `--abandon` at phases 1 and 2. Five passes, at most 30 runs locally per pass.
- **Tests:** other wikis take writes during every phase; a closed view comes back closed; nested views keep their fork
  points; every change keeps its number (RM-T0 (c)); a retired key's wiki rebuilds, on the floor and on prikk 0.66.0 (where, retired the old way, it cannot
  otherwise be written: ledger PK-59).
- **Mutations:** the final `verify` skipped; a close before a child's `branch create`; the generation not raised; the
  marker removed before the checkpoint.

## RM-T5 — Afterwards: tombstones and old ids (D-8)

- **The tombstone** reads *Removed for good by the person who runs this server: `<part>`. Reason: `<category>`. Date
  hidden: `<date>`. Date removed: `<date>`.* (the owner's words of 2026-12-31, applied in R7-6);
  no unhide; its appeal closed. It stands on the new id wherever the hidden part was shown.
- **Old ids:** a change, permalink, diff or API revision under an old id answers `308` to the same change's new address
  through the id map; the page reached says once that the address changed when the history was rebuilt, with the date;
  the API carries a `moved` problem with the new id.
- **Tests:** every route that takes a block id (`/-/change/`, `/-/at/`, `/-/diff/`, the API's revisions) under an old id;
  an id from before two removals resolves in one step; an unknown id is still *not found*.
- **The author link of a hidden store item goes** (RM-I4; D-1): version 20 makes the author columns of
  `proposal_comments`, `claim_comments` and `proposals` nullable (unreleased schema: a table rebuild in the migration).
  The removal clears the link where the act hid the author, and a removed author reads as *removed*: a typed author
  (`Account(id)` or `Removed`, no equality with an `Option`), never a reserved account id (ruled 2026-12-26). RM-T6's account
  deletion uses the same columns. Until then the plan says the link is kept (RM-I4).
- **The former member's label is never shown as a name** (RM-G1 (d)): never a link, marked as a kind (as imported names
  are), `kind: former-member` with its `tag` in the API (RM-T1 – T2 shipped it; `deleted` is a page event's kind) and never in the name field. A test: a living account named with Cyrillic look-alikes
  of the label renders as a name and links to the account; the deleted one renders as the label and does not.

## RM-T6 — Account deletion and imported names (D-9)

- **`inklkunn account delete <account> --plan`:** every wiki naming the account by id, each wiki's D-3 plan, the
  account's grants, open proposals and open appeals; refused while it is the last administrator who can sign in of any
  wiki, naming the grant command; a wiki that cannot be rebuilt named with its reason.
- **The run:** step 1 at once in the store (disable, sessions and tokens end, private data cleared, display name
  cleared, the deletion mark, grants revoked as recorded operator decisions, open proposals withdrawn; open appeals
  stay); step 2 each wiki rebuilt in turn (RM-T4) with `Proposed-By`/`Accepted-By` as the `deleted` actor; the record
  of wikis done, and a run again goes on from it. The outcome names any wiki whose history still carries the name.
- **The former member's label:** one catalog key, en and ja: *former member `<the last 8 characters of the account
  id>`*, lengthened on a clash with another deleted account; a status, not a link; a display name of that form refused.
- **`--imported-name -`:** the name from standard input only; the matching `Imported-Author` trailers in one wiki
  taken out (`Imported-Author: <kind>`, `Removed: name`); the name stored nowhere, not in the digest, the marker or any
  record.
- **Tests:** a person who changed their display name is found by id; the last administrator refused; a kill between
  wikis and a run again; the name absent from the store, the repository and every surface afterwards; the account row
  remains and every surface shows the label.

## RM-T7 — The words (D-10, D-12)

- **The moderation form** (`moderate.still_held`) and **SECURITY.md** (*What still holds hidden content*, and lines 31 –
  32 on backups): removal exists, only the server's operator runs it, and what it cannot reach, first. *Not offered
  yet* goes everywhere it appears.
- **The guide's new page,** *Removing content for good, and deleting an account*: what it cannot reach (first), when to
  use it, the plan and **how to judge what it lists** (a near copy is eight words in a row, or twenty characters in a row
  in scripts written without spaces, RM-I6) (comparing line numbers with *show hidden content*), how long the
  wiki takes no changes, `--abandon` and `--finish`, **`inklkunn compact` afterwards (with `serve` stopped)**, older
  backups. A test holds its first lines.
- **Restore's outcome** says that removals made after the backup are undone.
- **Every new message** (the maintenance answer, the *removed* tombstone, the moved-address notice, *no effect since
  the history was rebuilt*, the former member's label, the imported author whose name was removed, the act id in the
  moderation log, and each refusal's sentence) joins `.git-exclude/tasks/owner/0.7.0-messages-since-0.6.0.md` (DR-7).

## RM-T8 — The rehearsal and the upgrade (criteria 1, 3)

- **The rehearsal** exactly as criterion 1 lists it, on the floor 0.54.0 and on 0.65.0, as a test; the planted
  markers searched in the repository's objects, the store file and write-ahead log, the search index, the derived
  tables, a new export and a new backup. **The rehearsal's wiki has a forked view and a view closed through the
  product's own path** (the signer's test support if the product has none). The run is killed at `in-place` and at `key`
  and resumed, and the evidence check passes on both (RM-J5). **The store file is searched after `inklkunn compact`**, and the run's
  outcome before it is held to say the step is due.
- **The upgrade:** a 0.6.0 store opens in 0.7.0 and stays at 19; a store after a removal is refused by the 0.6.0
  binary, naming version 20 (run the released 0.6.0 binary in the test, as 0.6.0's upgrade test ran 0.5.0's).

## Not in this handoff

- Removal requested or run from the web; any unhide after removal; a person's export of their own data (PRV-3's other
  half); moving the prikk floor and an inklkunn reopen (0.8.0, P-3).

## After the build

- **Done means RFC 013's acceptance criteria 1 – 6,** each named by its test in the last review request.
- Threat model §7 gains the v0.7 test lines for C-20a – C-20h, verified at 0.7.0's readiness (R-5). **Done:** §7.8, written by the architect at R-6 (2026-12-30) from the readiness map, every test found in the tree at `a3fb8f08`.
- R-5's end-to-end proof is the rehearsal (RM-T8) on the release build, in the container.

## RM-T0 reviewed (2026-12-10; binding)

RM-T0 is **Approved** (`afa5efa3`, `eb2c098f`; `.git-exclude/reviewed/0.7.0-removal-rm-t0-review-result.md`). Its
measurements corrected RFC 013 D-3 and D-4 and this handoff's RM-T2 and RM-T4, in place:
- **every change gets a new id** (prikk gives a created file an identity of its own);
- **the reserved path is `.no-effect`** at the repository's root, refused by the signer's `repo_path`, and left out by
  `read/history.rs`'s `classify`; the rollback plan and `reconcile.rs` answer the two-patch block on their own;
- **prikk does not catch a wrong closing order:** a test of the schedule, and a check before the swap that every view
  is open or closed as the old one's was;
- **the new repository's current branch is the old one's;** where it was closed, it is closed last while current.

**prikk 0.66.0** (released 2026-12-10) refuses every write after an inklkunn key retirement (ledger PK-59). **Keep
every pass on 0.65.0** until the owner rules on the way forward. Next: **RM-T1 – RM-T2 by 2026-12-13.**

## RM-T1 – RM-T2 reviewed (2026-12-12; binding)

**Changes requested: RM-F1 – RM-F9** (`.git-exclude/reviewed/0.7.0-removal-rm-t1-t2-review-result.md`), due 12-15;
RM-T3 may start meanwhile. Where this handoff differs, the review result rules. In short:
- **RM-F1:** the former member's form is compared after NFKC and with every default-ignorable and format character
  dropped (live now).
- **RM-F2:** the imported removed-name sentence keeps its date frame (owner's message).
- **RM-F3:** *no effect* is a per-block flag, dated by the earliest act, and the list of changes says it.
- **RM-F4:** `Base.state_id` moves with a state map.
- **RM-F5:** each moved act's stored message is **replaced** by its rebuilt one, with its digest recomputed, and the
  rewrite is refused if any is missing.
- **RM-F6:** the store holds the whole phase order (the rewrite needs phase 2).
- **RM-F7:** `classify` leaves out an operation only if all its paths are reserved.
- **RM-F8:** ids left behind refuse the rewrite.
- **RM-F9:** the write lock's hold, measured; `optimize` after the commit if it holds beyond one second.
- **The store file's free pages** (text freed before the run): **the owner rules**
  (`.git-exclude/review-requests/0.7.0-removal-store-compaction-architect-review-request.md`). Claim no more than
  measured until then.
- **A rebuilt wiki's bundle elsewhere:** the importer never shows an id as a name, and the format is unchanged.

**prikk:** the owner ruled D (maintenance P66, on `main` as `9d4dc0d5`); CI's test prikk is 0.66.0, moving to 0.67.0 as
the last commit of this round (maintenance `maintenance-2026-12-prikk-0.67.0-handoff-v1.md`). Run every pass on the
floor and on the test prikk.
