# RFC 013 — Permanent removal and account deletion: a wiki that can forget, and says what it cannot

**Status.** **Accepted by the owner 2026-12-08** (R-2: Q-1 – Q-6 as recommended, after the re-check at the owner's request). **Corrected by the owner's ruling of 2026-12-13** (D-6, D-10: the store file's free pages; one offline step, `inklkunn compact`), **and by the architect's corrections of 2026-12-13, 12-14 and 12-27** (D-6: the search index's merge, and where a summary or a name is redacted; D-11: when reads pause; D-1: a hide on an accepted proposal revision reaches the change it became), **and of 2026-12-29** (D-10: three lines the program already prints, an open proposal's author, the moderation record's ids and a hidden author's other changes), each with the claim unchanged. Proposed the same day as 0.7.0's R-1 (`docs/releases/0.7.0-plan.md`,
authorized 2026-12-04 with P-1 – P-4). Checked against the owner's philosophy three times: by the architect against the
code; by an independent, code-grounded review (15 points, all taken); and, at the owner's request (*"almost accepted;
verify carefully"*), each question again, by the architect and a second independent reviewer (the review record is at
the end). **Two sentences of the authorized plan are corrected here** (§*Corrections to the plan*). **Tracks.** ROADMAP
T11; requirements GV-6, GV-8, PRV-3, DUR-1, OPS-5; register item 14; threat model C-15b, C-15c, C-15g, RR-15; RFC 006 D-8
and D-9; RFC 007 D-3; RFC 011 D-6; RFC 012 (leases, markers). **Measured first** (R-0, maintenance handoff M0-3, M0-4,
M0-6):
- a rebuild through the signer: 1,000 changes in 6 – 8 min and 3,000 in 37 – 39 min with a `verify` after every seal;
  **3,000 in 877 s with one `verify` at the end** (prikk 0.62.0), about 0.04 s more a change per 1,000 blocks;
- an empty commit is refused by the signer and by prikk; a two-patch block that leaves the tree as it was seals.

**Touches.**
- `inklkunn` (the binary): `wiki remove`, `account delete`, the operator's guide;
- `inklkunn-core`: the plan, the rebuild, the per-wiki maintenance answer, old ids, the account's acts;
- `inklkunn-signer`: a rebuild entry point bound to one recorded act, the message grammar, the key record's reset;
- `inklkunn-store`: schema version 20 (applied by the first removal only), the id map, rewriting ids and redacting text;
- `inklkunn-web`: the *removed* tombstone, old ids, a deleted member's label, the moderation form and log.

**Not here:**
- removal requested or run from the web, and any unhide after removal (plan §2, *not planned*);
- removal from copies outside this server (not possible; D-10 says so);
- a person's export of their own data (PRV-3's other half; before the first public deployment);
- moving the prikk floor (0.8.0, P-3).

## Summary

Today a moderator can hide, and nothing can forget. What was hidden stays in the repository's signed history, in the
service store, and in every backup (RR-15). A person cannot leave: their name is signed into every change they proposed
or accepted, and no account can be deleted.

**This RFC adds one procedure with two entrances**, both the operator's and both on the command line:
- **`inklkunn wiki remove <wiki> --act <hide act> …`** makes named hide acts permanent;
- **`inklkunn account delete <account>`** removes a person's sign-in and private data, and takes their name out of
  every history that carries it. **`--imported-name -`** does the same for a name only imported history carries
  (C-15g).

Each works in two steps. **`--plan`** reads everything and writes nothing: what would go (by reason and kind, never by
content), what blocks it, which other places share some of the text, and how long the wiki will take no changes. **The
run** is pinned to that plan. It builds a new repository beside the old one with the removed parts left out, **every
change kept in its place and its number**, verifies it once, rewrites the store's ids and redacts its copies of the text
in one transaction, swaps the repositories, and says what it could not reach. **A kill at any step leaves the wiki as it
was, or the run finishes when it is run again; until the store commits, it can also be abandoned.**

**What it claims is what it measured:** no line of the removed text survives whole anywhere inklkunn reads or writes,
except the places the plan lists. **Every backup, export and copy made before the run still holds it, and a restore of an
older backup brings it back.** The plan, the outcome, SECURITY.md and the guide all say so.

## Decisions

- **D-1 — What can be removed: a hide act, whole, named by the operator.**
  - **The unit is the hide act** (`tombstones.act_id`), not the event. One act writes several events (a content record
    per path; one for summary and author), and an appeal's overturn reverses the act whole (`appeal/reverse.rs`).
    Removing part of an act would leave the rest reversible by an appeal that no longer has its remedy.
  - **`inklkunn wiki remove <wiki> --list`** prints every hide act in force: the act id, the item kind, **the item's id**
    (a change's block id or a comment's id, which the web log links to), the view, the parts, the reason category, the
    date and the appeal state. **Never content, a path or a name.** The web moderation log shows each event's act id to
    the moderator, so a takedown on the web can be matched to the act the operator names.
  - **What each kind means:**

    | Hidden | Where it lives | What removal does |
    |---|---|---|
    | a page revision's content (per path) | signed history | that change writes the parent's text for that path (D-4) |
    | a page revision's summary, or author | signed history | taken out of the rebuilt message (D-5) |
    | a file (RFC 011 D-6), with its sidecar | signed history | the change that wrote it writes neither path; later operations on them are dropped |
    | an unaccepted proposal revision's content, summary or author | the store | redacted (D-6); no rebuild |
    | **an accepted** proposal revision's content, summary or author (the reader masks the change it was accepted as through that hide) | the store **and** signed history | redacted in the store (D-6), **and** taken out of the change it was accepted as, as a page revision's part is (D-4, D-5); the history is rebuilt (architect's correction, 2026-12-27, RM-N1) |
    | a comment's body or author (proposal or claim thread) | the store | redacted (D-6); no rebuild |

    A removal that touches only the store **rebuilds nothing, and no id changes**. Its plan says so.
  - **Refused, by name, each with its way forward:**
    - an act with an **open appeal on any of its events**: an overturn would undo it. *Decide the appeal first.*
    - an act **no longer in force**. *Nothing to remove.*
    - a wiki whose repository holds **history received from another wiki** (`remotes/`, plan 2g), or **a block inklkunn
      did not seal** (D-4). *Export the wiki (hidden parts stay out of an export) and import it as a new wiki; the plan
      names both commands.*
    - a wiki **flagged for recovery**, with an **unfinished retirement**, or with **another removal unfinished**. *Recover,
      finish the retirement, or finish or abandon that removal (D-11).*
    - a text that **survives next door** (D-2). *Hide each holder named, or name the act that already hides it, then plan
      again.*

- **D-2 — Removed text must not survive next door; what only partly survives is listed** (Q-1).
  - **What is measured is whole lines.** Moderation's measure (`read/holders.rs`) compares trimmed, non-blank lines: a
    later revision *holds* a change's text when more than half of the lines that change added are present in it whole.
    The plan runs it **without the form's bounds** (the form stops at 50 checks and lists 10), over **every revision of
    every path in every view**, earlier ones and the tip included, moves followed.
  - **A holder refuses the run**, named by view and change, never by text, unless it is hidden by an act named in this
    removal. A holder hidden by an act not named says *name act `<id>` too*. **A revision the index cannot trace or check
    refuses** the run, named: the claim cannot rest on an unchecked place. An open view's tip that holds it cannot be
    hidden (RFC 006 D-8): a proposal must change the tip first. A closed view's tip can be hidden.
  - **What partly survives is listed, not refused, and the claim excludes it by name:**
    - **shared lines:** each change that holds any whole line the removed change added, with **the line numbers in the
      removed revision** it shares, so a moderator can compare the two (*show hidden content*, RFC 006) and judge whether
      it is a common line (a heading, a link) or the text itself;
    - **near copies:** each change that holds a run of eight words in a row from a removed line, without the whole line
      (an edited copy), with the same line numbers;
    - **a removed summary or name**, searched as a string (case-folded) in every message, every free-text column of the
      store and every tip page: each place is listed.

    A moderator may hide any of them first, and the plan then changes. Refusing on every shared line would refuse a text
    that contains a common line, with no way forward.
  - **The build checks it again.** Every text the rebuild writes is compared with the removed lines during the build; a
    result that differs from the plan's stops the run before the swap.
  - **A file's bytes** are matched by their digest: another path or change with the same bytes is a holder.
  - **The store is read by the same measures, over every free-text column** (D-6 lists them, and a schema test holds the
    list): proposals' summaries, sources, revisions, drafts, decisions' bodies, transitions' reasons, overlap texts,
    comment bodies and anchors on any item.
    - **An open proposal** that holds it **refuses the run**, named. *A moderator hides that revision, or the proposal is
      declined.*
    - **Drafts and closed proposals** that hold it are redacted by the run (D-6). A draft is its author's alone, and no one
      else could clear it.

- **D-3 — The plan, and a run pinned to it.**
  - **`--plan` reads everything and writes nothing.** Its report says, never with content, paths or names:
    - what goes, by reason category and kind, with counts;
    - every holder that blocks it, and every shared line, near copy and string found (D-2);
    - that **every change keeps its place and its number, and gets a new id** (D-4), with how many changes, proposals, claims and permalinks that touches; each change the removal leaves **with no
      effect** (D-4);
    - **how long the wiki will take no changes**, from the history's length and M0-6's measurement (about 0.3 s a change,
      plus 0.04 s a change per 1,000 blocks, plus one `verify`), and the space the new repository needs;
    - the repository format before and after, and the prikk that will build it;
    - every closed view, and that it will be closed again (D-4);
    - the key record's reset (D-7);
    - **what is not reached** (D-10), in the same words as the outcome.
  - **A plan has a digest,** keyed with a random value the plan prints, over the wiki, every view's tip, the named acts
    and their events' states, the holders' and listed places' states, the store rows to redact, the account (or, for an
    imported name, the set of blocks it selects, never the name), the prikk version and the format. **The run needs it**
    (`--plan-digest <digest>`), **refuses if anything it covers has changed**, naming what, and **checks it again inside
    the store transaction** (D-11). There is no way to run without a plan.
  - **Nothing is guessed.** A history that cannot be read whole (a block whose message the parser refuses, a fork point
    that cannot be found) refuses the plan, naming the change.

- **D-4 — The rebuild: every view, every change in its place, by one recorded act, verified once.**
  - **Only history inklkunn sealed is rebuilt.** Every block in every view must be one inklkunn's records know (an
    acceptance result, a system act's end, a view act, the wiki's first block), with a message the strict parser reads.
    `prikk verify` must pass, **or fail with exactly the failures the key record excuses** (a retirement's, as
    `retirement_explains` accepts them). **Otherwise the plan refuses, naming the block.**
    - **Why:** the rebuild re-signs everything with the wiki's key. A block sealed outside inklkunn (an adopted key, a
      seal by hand; ledger PK-57, PK-58 (f)) would otherwise come out signed as the wiki's own.
  - **Where:** a sibling of the wiki's directory, `<wiki id>.rebuild`, in `RootLayout` beside `.lock` and `.creating`,
    owner-only. Never inside the live worktree. Reads go on from the live repository while it is built.
  - **By one recorded act.** The run records one **rebuild act** (version 20): its plan digest and, for each block it will
    seal, the expected message and change digest. A new signer entry point, **`Rebuild`**, binds every seal to that act's
    list (as `ExpectedMessage` binds an acceptance), writes only into the sibling path, and skips the per-seal `verify`.
    **One `verify` runs at the end** (M0-6); a failure stops the run with the live wiki untouched. No per-change acts are
    written; the reconciliation reads a rebuilt block through `Rebuilt-From:` and the rebuild act. **Only `Rebuild` may
    close a branch, and only in the sibling path** (a test holds it).
  - **Every block gets a new id** (measured, RM-T0 (a), on 0.54.0 and 0.65.0: prikk gives a created file an identity of
    its own, and a wiki's first block creates files), so D-6's map covers every block. A block two views share stays
    shared, with one new id.
  - **The format is the old one.** From prikk 0.62.0, `init --repository-format <the old format>`. Below 0.62.0 prikk
    makes one format only: the rebuild **refuses before building if it differs from the old one**, naming both.
  - **The keys are the wiki's own** author and maintainer keys, adopted as at creation. No key is made.
  - **Every view, with its fork point, depth first.** inklkunn runs no merge, so views only diverge. Each view's fork
    point is **read from the history** (the last block it shares with the view it was made from); `view_acts` lacks it
    for views made outside the service. The schedule replays a view until it reaches a fork point, runs
    `branch create <child> --from <view>` (prikk takes a ref, not a block: PK-30), replays the child (and its children)
    to their tips, and returns.
  - **A closed view is rebuilt and closed again** (Q-6), **only after** its own replay and every `branch create` from
    it, with `heads/main` last. **prikk does not catch a wrong order** (RM-T0 (d)): `branch create --from` a closed view
    is accepted on the floor and on 0.65.0, and a write onto a closed view is refused on 0.65.0 but silently reopens it
    on the floor. So a test holds the schedule itself (every close after the view's last write and last `branch
    create`), and **before the swap the run checks that every view of the new repository is open or closed as the old
    one's was**. **The new repository's current branch is the old one's:** where that one was closed, every other view
    is closed first and it is closed last while current (accepted on both). inklkunn never closes a branch otherwise, so every close it
    finds was made outside it: the plan names each one with the sentence the signer already gives for such a close (who
    can close a branch, M0-8), and the outcome says *closed again by this wiki's key on `<date>`; first closed outside
    inklkunn*. Tested on the floor 0.54.0 and on the CI test prikk.
  - **Each change, as it was, minus the removed parts, in its place:**
    - its operations are replayed (renames as renames, so prikk keeps each page's identity), and each rebuilt tree equals
      the recorded tree minus the removed parts;
    - a removed content path writes the parent's text; a removed file writes neither path. An operation on a path the
      rebuilt tree does not have (a later rename of a page whose creation was removed, a sidecar rewrite) is dropped, and
      the tree is written as recorded;
    - **a change left with nothing to write keeps its place** (Q-2) as a block of two patches that write and remove one
      reserved path no page or file can have, **`.no-effect` at the repository's root** (the signer's `repo_path`,
      which every write and rename of a change and recovery's restore pass, refuses a dot component other than `.keep`
      and any path outside `pages/`, `attachments/`, `knowledge/`, `governance/` and the manifest; RM-T0 (b)).
      **`read/history.rs`'s `classify`** leaves it out: the write index, the change page and a page's events read a
      change's operations through it. The rollback plan answers a change with no effect on its own, and the
      reconciliation reads the block's two patch messages as one change. Its message stays, minus what was removed. So **every change keeps its number
      and every old id has exactly one new id**. That includes an innocent change that only restored what the removed one
      changed (a clean-up, a rollback): its page says *this change has no effect since the history was rebuilt on
      `<date>`*. Measured on the floor and on 0.65.0 (RM-T0 (b), (c)): the block seals, `diff` shows no difference,
      `verify` passes, and every view's change numbers are kept.

- **D-5 — The rebuilt message: the original, with the removed parts taken out by structure, never replaced by words**
  (Q-3, Q-5).
  - **Every trailer stays, in its order**, except:
    - `Base:` names the new id of the block it named;
    - **what reading masks today is taken out,** with one correction: people are compared by **account id**, not by
      name. (Today `ChangeInfo::with_hidden` masks `Accepted-By` when its *name* equals the proposer's, which also masks
      a different person with the same display name; the read path is corrected the same way, recorded below.)
      - a removed summary is taken out of the summary line and wherever a rollback quotes it (`Undo: <summary>`);
      - a removed author: `Proposed-By: removed`, and `Accepted-By: removed` where it is the same account;
      - an imported change's removed author or summary: **`Imported-Author` or `Imported-Summary` is left out**, because
        those trailers are the source's words, and writing anything there would make the repository say the source said
        it;
      - a deleted account: `Proposed-By: <account id> deleted` (a typed actor, `Actor::Deleted`), with no name;
      - an imported name taken out: `Imported-Author: <kind>`, with no name;
  - **two trailers are added:** **`Removed:`** lists what was taken out of this change (`content`, `summary`, `author`,
    `name`); **`Rebuilt-From: <id>`** names the block it was rebuilt from. After a second removal, `Rebuilt-From:` names
    the block just before (it appears once) and `Removed:` holds the union of both removals.
  - The grammar (`message.rs`, CT-03) gains the two trailers, the `removed` and `deleted` actors and an imported author
    with no name; the parser stays strict and maps a taken-out part to the reader's *hidden here*.
  - **No rebuilt message says anything the old one did not,** except that something was taken out and where it came from.
  - **Dates do not move.** prikk's log has no time; inklkunn takes a change's time from the acceptance or system act that
    sealed it (or `Imported-At`), whose block ids D-6 rewrites. The rebuild act's own time is never a change's time (a
    test holds it).

- **D-6 — The store: ids rewritten, text redacted, one map for ids from outside, and a clean file.**
  - **Schema version 20, applied by the run's first write** (Q-4): the rebuild act, or an account deletion's first step.
    `--plan` never applies it. A store that never had a removal stays at 19, and **0.6.0 still opens it** (exit criterion
    6); once applied, **0.6.0 refuses it, naming the version**, and `--abandon` says the store stays at 20.
    - **This is transitional, and says so in the code:** fresh stores start at 19; every reader of version-20 data (the
      id map, a deleted account) treats a missing table as empty; tests run both states; a backup of a version-20 store
      is checked against a fresh version-20 store. **The next release that changes the schema applies 20 on open and
      deletes the on-demand path**, and a test fails if version 21 is added without doing so.
  - **Block ids in the store are rewritten to the new ids, in the run's one transaction.** A stored id is how a reader
    finds a repository object: a page revision's hide is `tombstones.item_id` = its block id, read by the block the
    repository now gives. **Left as written, every hide not named in the run would stop hiding.** Every column that holds
    a block id is rewritten: `tombstones.item_id` (page revisions), every `policy_block`, `acceptance_results.block_id`,
    `system_act_ends.block_id`, `intents.base_block`, `system_acts.base_block`, `view_acts.from_block`,
    `proposal_rollbacks.undoes`, `proposal_overlaps.tip_block`, `appeals.decided_block`, the bases inside proposal
    revisions' and drafts' content, and `block_seen` (with the old first-seen times). Every change keeps its place
    (D-4), so every old id has exactly one new id. **A schema test fails when a column that holds a block id is not in
    this list.**
  - **Redaction:** the removed text in every free-text column that holds it (D-2's list; a schema test holds it); the
    removed items' own cells, every part the act hid; **a removed summary or name only in structured places** (those
    cells, and the store's copies of the rebuilt messages). In free text a summary or a name is **listed, never
    redacted** (D-2, D-9): a moderator hides a listed place as text, and the claim excludes it by name (architect's
    correction, 2026-12-14: a substring rule spliced *removed* into ordinary words). Also redacted: the digests that
    commit to removed text
    (`acceptances.digest`, `intents.message_digest`), and, for each removed act, **its tombstone notes, its appeals' texts
    and decisions' reasons**, which are about the content. What stays: every row, every reason category and date, and the
    audit log, which holds ids and fixed words only.
  - **How the one rewrite is done:** inside the transaction, each affected table's protecting triggers are dropped, the
    rows are rewritten, and the triggers are **recreated from the migrations' own text**; a test compares
    `sqlite_master.sql` before and after. Each rewritten row is listed in a version-20 record (table, row, removal), never
    with its old text. The store stays append-only to every other path.
  - **The id map** serves ids that arrive from outside: URLs, API clients, the audit log's details and ended recovery
    plans, which keep ids as written. It holds **old block id → new block id** and the removal. **A later removal composes
    it:** every entry that pointed at a block the new rebuild changes is moved to that block's newest id, so a lookup is
    always one step.
  - **A clean file without stopping other wikis:**
    - the run's connection sets `secure_delete`, so every row it rewrites, redacts or drops is overwritten in place;
    - the wiki's derived rows (pages, titles, search, knowledge, governance, the write index) are dropped and rebuilt;
      the wiki's rows of the shared search table are deleted. Searches no longer find them, but the index's old segments
      still hold their trigrams, with positions that spell the text, until the index is merged. **The merge runs in
      `inklkunn compact`** (`optimize`, then `VACUUM`), **and in a backup's own copy while a compaction is due**, never
      in the run. Measured in RM-T4, one merge holds the write lock for about 7 s per GB of the whole shared index, every
      wiki's. FTS5's own `secure-delete` setting is not used either: in RM-F9 it held the lock for 106 s and changes the
      index's format for good (architect's corrections, 2026-12-13 and 12-14);
    - `wal_checkpoint(TRUNCATE)` runs, retried for 60 seconds. **No `VACUUM` in the run:** it would lock the whole
      store, and other wikis' writes would fail after the 5-second busy timeout. Phase 5 is this checkpoint, recorded;
      *finished* needs it.
    - **`secure_delete` reaches only what the run itself rewrites, redacts or drops.** Text freed before the run (an
      earlier draft, copies left by page rebalancing) stays in the store file's free pages: measured in RM-T1, and only
      `VACUUM` cleared it. So **one offline step finishes the claim** (the owner's ruling, 2026-12-13): `inklkunn
      compact` merges the search index and runs `VACUUM`, refused while `serve` or anything else holds the store. A
      store row, written with the act's end, says a compaction is due. The run's outcome, `inklkunn status` and
      `backup` name it until it has run.
    - If `serve`'s readers keep the checkpoint from completing, **the marker stays in its last phase**, the outcome says
      so, and `inklkunn wiki remove <wiki> --finish` completes it; if `serve` never lets it, *stop `serve`, then run
      `--finish`*. The claim of D-10 is made only when the checkpoint has completed, and **its claim about the store file
      only after `inklkunn compact` has run** since the removal.

- **D-7 — The key record is reset, as its own step, and says so.**
  - The key record is a sealed file (`<wiki id>.key.json`), not a store row. Its superseded keys' recorded tips, excused
    blocks and views name old block ids, and every rebuilt block is signed by the current key.
  - **The run refuses during an unfinished retirement.** Otherwise it writes the reset record durably beside the live one
    at the end of the build (phase 1), keeping each key and its dates, clearing the block ids that no longer exist,
    **marking every superseded key retired** (none of its blocks remain), and adding one entry: *rebuilt on `<date>`;
    every block signed by key `<id>`*. The store transaction names it, and the swap puts it in place (D-11).
  - The plan and the outcome say that blocks once signed by earlier keys are now signed by the current one.

- **D-8 — Afterwards: tombstones that say *removed*, and old ids that say where they went.**
  - **The tombstone stays** and reads *Removed for good by the person who runs this server: `<part>`. Reason:
    `<category>`. Date hidden: `<date>`. Date removed: `<date>`.* (the owner's ruling of 2026-12-31: one name for the
    operator, one for the removal; it read *Removed by the operator* until then). It offers no unhide, and its appeal is closed. Never just *removed* (RFC 006). Because the store's ids are
    rewritten, it stands on the change's new id, wherever the hidden part was shown before (the change, the page as it
    was, a diff).
  - **An old id is never a dead end, and never silently swapped** (GV-6): a change, permalink, diff or API revision under
    an old id answers **`308`** to the same change's new address, and the page reached that way says once that the
    address changed when the history was rebuilt, with the date. The API's answer carries a `moved` problem with the new
    id, so a client can update what it stored. **Change numbers do not change.**

- **D-9 — Account deletion, and imported names, on the same rebuild.**
  - **`account delete <account> --plan`** checks **every wiki** whose history or store names the account (found by
    **account id**, so a name the person later changed is found too) and gives each wiki's D-3 plan. It also lists the
    account's role grants, open proposals and open appeals.
    - **Refused while the account is the last administrator who can sign in** of any wiki (`people/rule.rs`), naming the
      operator's grant command for another account.
    - A wiki that **cannot be rebuilt** (D-1's refusals) is named in the plan, with the reason.
  - **The run:**
    1. **at once, in the store:** the account is disabled; its sessions and API tokens end; **its private data is
       cleared** (login, password hash, linked identities, drafts, watches, inbox, token labels, display name); it is
       marked deleted; its grants are revoked as recorded operator decisions; its open proposals are withdrawn. Its open
       appeals stay open, to be decided as any other;
    2. **then each wiki** is rebuilt in turn (D-4, D-11), its `Proposed-By` and `Accepted-By` for the account made the
       `deleted` actor (D-5), and the names in the store's message copies redacted. Each wiki is its own pinned unit; the
       account's record lists the wikis done, and a run again goes on from it.

    A wiki that could not be rebuilt is named in the outcome: **its history still carries the name**, and the way
    forward is D-1's.
  - **How a deleted member is shown** (Q-5): never a name, and never words stored in history or the store. Every
    surface renders the `deleted` actor and the store's mark through one catalog key, in English and Japanese: *former
    member `<the last 8 characters of the account id>`* (the id's random part; its first characters are the time the
    account was made). Distinct pseudonyms are checked against the server's deleted accounts and lengthened on a clash.
    It is shown as a status, not a name (no profile link), and a display name cannot take that form in either language.
  - **What stays, attributed to the former member:** the person's accepted changes, comments, decisions and moderation
    acts. Their content is the wiki's (its license), and the history is kept (PRV-3). **The account id stays in
    history,** and with it the time the account was made.
  - **`--imported-name -`** reads the name from standard input (never the command line, which other users and the shell's
    history can see) and selects the `Imported-Author` trailers that carry exactly that name in one wiki. The plan says
    how many changes carry it. **The name is taken out, not replaced** (`Imported-Author: <kind>`, `Removed: name`), and
    the page says *imported; the author's name was removed by this wiki's operator*. It is stored nowhere, and no number
    stands in for it.
  - A name written in a summary or a page is text, not a name the procedure selects: D-2 lists where it is found, and a
    moderator hides it as text.

- **D-10 — What it says it cannot reach, in the plan, the outcome, SECURITY.md and the guide.**
  - **Every backup, export and archive made before the run still holds the content, and a restore of one brings it back,
    with the old ids.** The outcome names the date before which backups should be destroyed, and restore's own outcome
    says that removals made after the backup are undone.
  - Copies outside this server: clones, archives given away, another wiki that received this one's history.
  - The disk's freed blocks (the old repository's files, the store's earlier file), filesystem snapshots and host backups.
  - **The store file's free pages, until `inklkunn compact` has run** (D-6). Until then the outcome and `inklkunn status`
    say so and name the step; a backup made after the run does not carry them.
  - **What D-2 lists:** shared lines, near copies and strings found, by place. **An edited copy that shares neither a
    whole line nor eight words in a row is not found.**
  - An imported change's source: `Imported-From`, `Imported-Rev` and `Imported-At` stay, and the source names its author.
  - A name written in free text by someone else, and the same person under an imported history: inklkunn cannot tell
    them apart.
  - **The author of a hidden proposal that is still open:** the store keeps the link to the account (an id), because it
    is whose proposal this is; the text is redacted. Closing the proposal and planning again clears it.
  - **The moderation record** keeps the account id of the person a hiding was about (`tombstones.affected`) and of the
    person who appealed (`appeals.appellant`): the record of a decision about that person (RM-O5).
  - **The name of a hidden author in the person's other changes:** one hide takes it out of one change; deleting the
    account takes it out of all (RM-S5).
  - Old block ids stay in `Rebuilt-From:` and the map. They commit to the old history but say nothing without it.
  - **The claim is "no line of it survives whole anywhere inklkunn reads or writes, except where listed",** never more.
    The run takes no backup of its own: the old repository, kept until the swap, covers a kill.

- **D-11 — Kill-safe in five phases, with a per-wiki marker, and a way to abandon.**
  - **A per-wiki marker,** `<wiki id>.removing`, a sibling in `RootLayout` (JSON: the plan digest, the phase, the rebuild
    and key-record paths), written durably as restore's is (RFC 012). While it exists:
    - **every write to that wiki** (changes, proposals, comments, moderation, appeals) answers that the wiki is under
      maintenance by its operator, and to try later (a new message; the lease's *being backed up* sentence is its model).
      The run also holds the wiki's write lease for its whole length;
    - recovery and backup refuse that wiki, naming the marker;
    - reads go on, except from phase 2 to the end of phase 5, while the marker stands, when they answer the same
      maintenance sentence; phase 5 is a checkpoint, so it adds milliseconds.
  - **The phases:**
    1. **build** the new repository and the reset key record beside the live ones; check D-2 again; verify once. A kill:
       the run again discards the sibling and starts over.
    2. **swap starting:** the marker records it; reads pause.
    3. **the store transaction:** the plan digest checked again; ids rewritten, text redacted, the map, the wiki's
       generation raised, and the names of the new repository and key record. A kill before it commits: nothing in the
       store changed but the rebuild act, and the run again resumes at 2.
    4. **the swap:** the live repository and key record are renamed aside, the new ones into place, the old ones deleted.
       A kill: the store says which are current, and the run again (or `serve`'s start, which refuses that wiki until
       then) completes the renames.
    5. **clean:** `serve` sees the raised generation and drops its memory of the wiki (link graphs, indexes, the last
       view); derived rows are rebuilt; the checkpoint runs (D-6); the marker goes.
  - **`--abandon`**, valid until phase 3 commits, discards the sibling and the marker and leaves the wiki's content and
    history exactly as they were; it says the store stays at version 20. After phase 3, only finishing is possible, and
    `--abandon` says so.
  - **Never a store and a repository that do not match:** the store's transaction names what it describes, and nothing
    reads the wiki between 2 and 4.

- **D-12 — The words, where people read them.**
  - **The moderation form** (`moderate.still_held`) and SECURITY.md (*What still holds hidden content*) say that removal
    exists, that only the server's operator runs it, and what it cannot reach. They no longer say *not offered yet*.
  - **The operator's guide gains a page,** *Removing content for good, and deleting an account*: what it cannot reach
    (first), when to use it, the plan and how to judge what it lists, how long the wiki takes no changes, `--abandon` and
    `--finish`, and older backups.
  - **New messages** (English and Japanese, for the owner's list): the maintenance answer, the *removed* tombstone, the
    moved-address notice, *no effect since the history was rebuilt*, the former member's label, the imported author whose
    name was removed, the act id in the moderation log.

## Corrections to the plan

- **§2d says the marker makes `serve` answer the wiki as under maintenance "as restore's marker does".** Restore's marker
  covers the whole data directory, and `serve` does not start while it exists. The per-wiki marker and its answer are new
  (D-11).
- **§2d says the store's "append-only rows are never rewritten".** That cannot hold: a hide is recorded under its block's
  id, and the rebuilt repository gives new ids, so every hide not named would stop hiding. The store's ids are rewritten
  in the run's one recorded transaction (D-6), and the map serves only ids from outside.

## What "done" means (acceptance criteria)

1. **The rehearsal on a real prikk** (plan 2h), on the floor 0.54.0 and on the CI test prikk: a wiki with nested views
   (one closed), a hidden revision whose text a later revision and an earlier one also held (both hidden), an edited
   copy, a change that only restored what the removed one changed, a hidden summary and author, a hidden file, a hidden
   comment, **a hide that is not named, which must still hide afterwards**, an imported name, a key once retired, and an
   account to delete. The plan; the run; **a kill at each phase, a run again, and an `--abandon` at phases 1 and 2**;
   then:
   - **planted markers in the removed text, summary, names and file are found nowhere inklkunn reads or writes, except
     where the plan listed them:** the repository's objects, the store file and its write-ahead log, the search index,
     the derived tables, a new export and a new backup;
   - every other page, claim, proposal and permalink works; **every change has its old number and date**; every old id
     answers `308`; `verify` passes; other wikis took writes throughout.
2. **Refusals, each by name and with its way forward:** an open appeal; an act not in force; a holder not hidden (in
   another view, earlier, at the tip, in an open proposal) or hidden by an act not named; an untraced revision; received
   history; a block inklkunn did not seal; a flagged wiki; a retirement; another removal; the last administrator; a plan
   whose digest no longer matches; a format the running prikk cannot make.
3. **The upgrade:** a store with no removal opens in 0.6.0; one with a removal is refused by 0.6.0, naming version 20;
   0.7.0 reads both.
4. **The kill matrix** over the five phases, in five passes, prikk-facing.
5. **Schema and grammar tests:** every column holding a block id is rewritten; every free-text column is scanned; the
   triggers come back as the migrations wrote them; the reserved path is refused to writers and left out by `classify`;
   a display name cannot take the former member's form; a rebuilt change's time is its original's.
6. **The words** of D-12 are as stated, in both languages, and a test holds the guide's first lines.

## How this was checked against the owner's two lenses

- **Finally clean, safe and secure, robust and sophisticated.**
  - **One procedure, two entrances,** one recorded act per rebuild, and the store's one rewrite in one transaction.
  - **Every change keeps its place:** one old id, one new id; numbers and dates unchanged.
  - **Nothing foreign is laundered:** only history inklkunn sealed is re-signed, and a close made outside is named.
  - **Nothing unnamed stops hiding,** and no store row points at an id that no longer exists.
  - **Kill-safe at every phase,** abandonable until the store commits, and other wikis keep working throughout.
  - **The one transitional piece,** version 20 applied on demand, is marked as such and ends at the next schema change.
- **APIs and UI that cannot confuse.**
  - **A plan before a run, and the run only as planned.** Every refusal names its way forward, and every listed place
    names the lines to compare.
  - **The claim is what was measured,** and what it cannot reach is said first, in the same words everywhere.
  - **No history says what was not said:** a removed part is taken out, never replaced by words; the source's trailers
    never carry inklkunn's words; a former member is a status in the reader's language, not a name anyone can take.
  - **No old link is a dead end,** none is silently swapped, and a change number means what it meant.

## Alternatives considered

- **Keep store ids as written and translate through the map.** **Rejected:** readers hold new ids from the repository and
  look up rows written under old ones; a hide not named would stop hiding.
- **Leave out a change left with nothing to write.** Q-2's alternative: every later change's number in that view moves,
  so *change 812* in a comment names another change; and a left-out id names a change for some addresses and a tree for
  others.
- **Refuse on any shared line.** Q-1's alternative: no way forward for a text with a common line.
- **Replace a removed part with words** (`(removed)`, *former member 1a2b3c4d* in the trailer). **Rejected:** the words
  would be English in signed history, would make an imported trailer say what the source never said, and could be taken
  as a name.
- **`VACUUM` the store inside the run, or stop `serve` for it.** **Rejected:** either stops every wiki for one wiki's
  removal. The compaction is its own offline step, run when the operator chooses (D-6; the owner's ruling 2026-12-13).
  A narrower claim with no step was rejected too: *removed* would then not mean removed from the server's own disk.
- **One act per rebuilt change.** **Rejected:** thousands of records that say the same thing; one act lists them all.
- **Remove every hide at once.** Rejected by P-2.
- **Store a deleted name's mapping or hash, or number removed imported names.** **Rejected:** the store would keep the
  name, or the number would tell which changes one removed person made.

## Threat model v0.7 additions (folded 2026-12-08)

- **T-20 (new) — Permanent removal and account deletion.** Its controls:
  - **C-20a:** the operator alone, from the command line, on a named wiki and named acts; a plan first, and a run pinned
    to its keyed digest, checked again when the store commits.
  - **C-20b:** a hide under an open appeal, or not in force, is refused.
  - **C-20c:** removed text held in any revision of any view, or in an open proposal, refuses the run; shared lines,
    near copies and strings are listed and excluded from the claim; the build checks again.
  - **C-20d:** only history inklkunn sealed is rebuilt, by one recorded act, verified before the swap; every change
    keeps its place; a rebuilt message differs from its original only in what was taken out, `Base:`, `Removed:` and
    `Rebuilt-From:`.
  - **C-20e:** five phases with a per-wiki marker; a kill leaves the wiki as it was or finishes on a run again;
    `--abandon` until the store commits; the store names the repository and key record it describes.
  - **C-20f:** the store's ids are rewritten and its text redacted in one recorded transaction, with triggers restored
    from the migrations; `secure_delete` and a truncated write-ahead log; the claim waits for the checkpoint, and its
    claim about the store file (free pages, the search index's segments) for `inklkunn compact`.
  - **C-20g:** the id map holds ids only; an old id answers `308`, never a dead end.
  - **C-20h:** account deletion clears private data first and refuses to remove a wiki's last administrator; a former
    member is a typed actor shown through the catalog; an imported name is read from standard input and stored nowhere.
- **C-15b, C-15c, C-15g** amended: the procedure exists (T-20); account deletion exists; an imported name can be taken
  out.
- **RR-15** amended: hiding is not removal, and **removal is not reach**: backups, exports and copies made before a
  removal still hold the content, and a restore of an older backup brings it back.
- **RR-19 (new):** a removal is as complete as the operator's handling of older backups and copies given away, of the
  places it lists, and of edited copies it cannot recognize. The outcome names the date; inklkunn cannot reach them.

## Questions for the owner

- **Q-1 — Holders refuse; what partly survives is listed, and the claim is what was measured.** A revision anywhere that
  holds more than half of the removed lines whole refuses the run until it is hidden too. Shared whole lines and edited
  copies (eight words in a row) are listed with the removed revision's line numbers, and a removed summary or name is
  searched as a string; the outcome's claim excludes each place by name. **Recommended.** Refusing on every shared line
  leaves no way forward for a text with a common line; listing nothing would make a claim the measure cannot support.
- **Q-2 — A change left with nothing to write keeps its place,** as a block of two patches over one reserved path that no
  reader shows, with its message minus what was removed. **Recommended (changed in this check).** Every change keeps its
  number and every old id has one new id. The alternative, leaving it out, renumbers every later change in the view (a
  comment's *change 812* would name another change) and makes old ids mean a change for some addresses and a tree for
  others.
- **Q-3 — The rebuilt message is the original with the removed parts taken out by structure,** `Base:` mapped, and two new
  trailers, `Removed:` and `Rebuilt-From:`. People are compared by account id, and an imported trailer that was removed
  is left out, never rewritten. **Recommended.** A new message per change would lose the original's words; words in place
  of a removed part would say something no one said.
- **Q-4 — The store reaches version 20 at a removal's or account deletion's first write;** until then 0.6.0 opens it.
  This is transitional: the next release that changes the schema applies version 20 on open and removes the on-demand
  path. **Recommended.** Version 20 on every 0.7.0 open would lock every store out of 0.6.0 for tables it does not use.
- **Q-5 — A deleted member and a removed imported name** (**changed in this check**).
  - **A deleted account** becomes a typed actor in history (`<account id> deleted`), with no name. Readers see *former
    member* plus the last 8 characters of its id, in their language, as a status no display name can imitate.
  - **An imported name** is taken out, not replaced: readers see that the operator removed the author's name, with no
    number.

  **Recommended.** The first draft's *former member* plus the id's first 8 characters was the account's creation time,
  shared by accounts made in the same minute; and *former contributor N* in an imported trailer would read as the name
  the source gave.
- **Q-6 — A closed view is rebuilt and closed again,** after every view made from it, with `heads/main` last; the plan
  names each close as made outside inklkunn, and the outcome says it was closed again by this wiki's key. **Recommended.**
  It keeps what was closed, in a repository no one reads yet. The alternative refuses a wiki with a closed view, which
  could then never have content removed.

## Sequencing and handoff

On acceptance (2026-12-08) the architect folded the threat model additions (v0.7), made the plan's corrections, and wrote
`rfcs/handoffs/013-permanent-removal-and-account-deletion/removal-handoff-v1.md`. The order:
1. **measurements first:** whether an unchanged rebuilt block keeps its id; the two-patch block on the floor and the CI
   test prikk; the import case below;
2. the store (version 20, the rebuild act, the id rewrite and redaction with their schema tests) and the message grammar;
3. the plan (D-1 – D-3) with its refusals and listings;
4. the rebuild (D-4, D-5, D-7) and the phases (D-11);
5. old ids and tombstones (D-8);
6. account deletion (D-9) and the words (D-12);
7. the rehearsal.

**Recorded for maintenance (found in this RFC's checks, older than it):**
- **The read path masks a different person who shares a hidden author's display name.** `ChangeInfo::with_hidden`
  (`read/history.rs`) compares `Accepted-By` with `Proposed-By` by name, so a different accepter with the same display
  name is shown as hidden. It should compare account ids.
- **An import may stop on two equal texts in a row.** The replay writes a page's text even when it equals the live text
  (`import/bundle/replay.rs`, `Step::Text`), and prikk refuses a commit that changes nothing. A measurement and a test
  first.

## Review record (2026-12-08)

1. **The architect's draft**, against the code: the hide act as the unit; holders in every view and in the store; only
   history inklkunn sealed is rebuilt; the format kept; a per-wiki marker (the plan's restore comparison corrected); the
   name selected by account id.
2. **An independent, code-grounded review against the owner's philosophy found 15 points, all taken.** The ones that
   changed the design:
   - **design-breaking: the store's ids are rewritten, not translated.** A hide is found by its block's id, so a map read
     the other way would have made every hide not named stop hiding. The map now serves only ids from outside, and
     composes across removals;
   - **the holder measure** runs unbounded over every revision of every view, untraced revisions refuse, and the build
     checks again;
   - **the marker and the rebuild are siblings in `RootLayout`,** never inside the live worktree;
   - **one recorded rebuild act** binds every seal, through a new signer entry point with one `verify`;
   - **no dead ends:** a retirement's excused failures are accepted; received or foreign history names its way out;
     `--abandon`; drafts redacted, not refused; account deletion clears private data first and names any wiki it could
     not rebuild.

   **The rest:** the message replaces what reading masks, rollbacks' quotes included; the last administrator; no
   `VACUUM`, FTS5's secure delete, `serve` dropping its memory; the key record as its own step, with superseded keys
   retired; every free-text column, and the digest checked again at commit; the act id in the web log; triggers restored
   from the migrations and compared; the imported name from standard input; nested forks depth first.
3. **The owner: "almost accepted; verify carefully each matches my philosophy."** Each question was checked again, by
   the architect and by a second independent reviewer given the questions and the code only. **Two recommendations
   changed, and every one was refined:**
   - **Q-1:** the claim now says what was measured (whole lines); edited copies (eight words in a row), and removed
     summaries and names (as strings) are listed; each listed place names the removed lines it shares, so it can be
     judged; a holder hidden by another act says to name it.
   - **Q-2, changed:** leaving a change out would renumber every later change, and an old id would mean a change for
     some addresses and a tree for others. The change keeps its place instead, and every address maps one to one.
   - **Q-3:** people compared by account id (today's masking compares names, an older defect recorded above); an
     imported trailer is left out, never rewritten; a second removal's `Rebuilt-From:` and `Removed:` defined; which
     blocks get new ids measured first; dates shown to be kept, with a test.
   - **Q-4:** version 20 applies at the run's first write, not at the store transaction, so `--abandon` says so; the
     on-demand version is marked transitional, with its end and a test.
   - **Q-5, changed:** the id's first 8 characters are its creation time and clash within a minute; English words in
     signed history cannot be translated and can be imitated by a display name; an imported pseudonym would read as the
     source's name. Now a typed actor with a catalog label, and an imported name taken out with no number.
   - **Q-6:** the order of closes (0.65.0 refuses writes to a closed branch); every close named as made outside
     inklkunn; only the rebuild may close, and only in its sibling.
