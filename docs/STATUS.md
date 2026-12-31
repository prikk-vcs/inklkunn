# inklkunn — project status

| | |
|---|---|
| Document | The dated brief a new session reads **first**: where the project is, what is pending on whom, and the issue register. Updated at every milestone, RFC disposition and owner ruling. |
| As of | 2027-01-01 — **the owner authorized the 0.7.0 cut; verifying it found R7-10 (an account deletion that rebuilds no wiki is not due for compaction in `status`) and R7-11 (the release text), so the tag waits for them**; 2026-12-31 — **P73 approved and on `main` (`26a092b4`): inklkunn asks prikk 0.73.0 and later for the positions by name; R7-5 accepted (G-12 closed); the cut waits for the owner's message rulings, then R7-6 – R7-8**; 2026-12-30 — **prikk decided `log` for 0.73.0 (PK-68): `--positions` keeps our list; handoff for the `log` positions in 0.7.0 before the cut**; 2026-12-30 — **R-7, the 0.7.0 candidate (`db34c785`), approved as work; rehearsal green; the dev team rebases and runs five passes on 0.72.0; the owner's message rulings come before the cut**; 2026-12-30 — **prikk's letter on `log` (PK-68): the change planned for 0.73.0 would stop every read of a forked view; our answer drafted for the owner (keep `log-report-v1`, the walk under a new schema name)**; 2026-12-30 — **R6-1 – R6-8 approved and on `main` (`a3fb8f08`); threat model §7.8 written; next R-7 (the candidate, with R7-1 – R7-3 first)**; 2026-12-30 — **R-5 readiness reviewed (R-6): changes requested R6-1 – R6-8; RM-V1 on `main` (`bbb408da`); the architect's naturalness read on the owner's list**; 2026-12-30 — **RM-U and P72 on `main` (`5026a005`): R-4 complete; CI's test prikk 0.72.0; next R-5 (readiness), with RM-V1 (the jobs' time limits) first**; 2026-12-29 — **RM-T7 – RM-T8 approved and on `main` (`7e734109`; `EXPECTED_SKIPS` 557 measured); RM-U1 – U2, then P72, then R-4**; 2026-12-29 — **RM-T7 – T8: changes requested (RM-R1 – R8, then RM-S1 – S5); prikk 0.72.0 measured (PK-67), handoff P72 after RM-T7 – T8**; 2026-12-28 — **RM-T5 – RM-T6 approved and on main (`6e0091f4`); prikk 0.71.0 measured (PK-66), CI's test prikk 0.71.0; 13 Japanese messages await the owner; RM-T7 – T8 next**; 2026-12-27 — **RM-T5 – RM-T6: changes requested (RM-M1 – M17); no calendar date for the cut (owner)**; 2026-12-26 — **P70 on main; load rules aligned**; 2026-12-24 — **RM-T3–T4 on main (f431e099); P69 approved; prikk 0.70.0 measured (PK-64), handoff P70; cut date and a prikk letter asked of the owner**; 2026-12-20 — **RM-K approved on condition RM-L1; prikk 0.69.0 measured (PK-63), handoff P69**; 2026-12-19 — **RM-J reviewed: changes requested RM-K1–K6, due 12-21; rehearsal of d6598619 green**; 2026-12-16 — **prikk 0.68.0 measured (PK-62): handoff P68 with the RM-T3/T4 push; RM-J (due 12-17) slot granted**; 2026-12-13 — **P66 approved and on `main` (9d4dc0d5); RM-T1–T2: changes requested (RM-F1–RM-F9, due 12-15); prikk 0.67.0 measured (PK-61); store compaction ruled A (`inklkunn compact`)**; **prikk 0.66.0 ruled D by the owner (2026-12-11; maintenance P66-0 – P66-4 due 12-15)**; **0.6.0 released (2026-12-04); 0.7.0's plan authorized the same day; its R-0 complete 2026-12-05; R-0 closed 2026-12-06; prikk 0.64.0 measured and CI on it (M0-24, 2026-12-07); M0-25 and M0-26 done 2026-12-07; prikk 0.65.0 measured 2026-12-08; M0-27 – M0-30 done 2026-12-08, the chain after R-0 closed; the prikk letter sent and answered; RFC 013 accepted 2026-12-08 and handed off the same day (R-2, R-3); RM-T0 approved 2026-12-10; prikk 0.66.0 measured: retirement needs the owner's ruling** (permanent removal and account deletion; the cut when the work is approved, no calendar date: owner, 2026-12-27). The dated entries under *Where we are* are the history; the latest is last. |
| Read next | [`src/inklkunn-00-project-charter.md`](src/inklkunn-00-project-charter.md) → [`../ROADMAP.md`](../ROADMAP.md) → [`src/inklkunn-01-requirements-spec.md`](src/inklkunn-01-requirements-spec.md) → [`src/inklkunn-02-external-design.md`](src/inklkunn-02-external-design.md) → [`src/inklkunn-03-threat-model.md`](src/inklkunn-03-threat-model.md) → [`src/inklkunn-04-internal-design.md`](src/inklkunn-04-internal-design.md) → [`../rfcs/README.md`](../rfcs/README.md) |

## Where we are

- **2026-10-24 — startup review complete**; RFC 000 adopted (the 5-folder variant); the roadmap proposed and
  **authorized** the same day with the eight decisions DR-1 … DR-8 ruled as recommended.
- **2026-10-25 — Phase 1 written**: the project charter and the requirements specification v0.1.
- **2026-10-27 — requirements approved by the owner** (*"Approved."*) and baselined. The six open questions
  of its §16 carry the architect's recommendations as the working answers unless the owner rules otherwise.
- **2026-10-27 — Phase 2, the design set v0.1, written** (`docs/src/`): the external design (surfaces, flows,
  contracts, gated surfaces), the threat model (whose headline is RR-1: inklkunn holds its wikis' signing keys
  by DR-4, so the design makes that custody bounded, detectable, attributable and recoverable), and the
  internal design (crates and gates; the storage driver; the signer as the only path to keys and to prikk's
  write verbs; the read and write paths; the content-level merge; recovery; the invariant enforcement).
- **2026-10-27 — M0 begun.** The owner asked the architect to do the first implementation itself, carefully;
  the author-reviews-own-work gap this opens is recorded in the review request and compensated by the gates
  and the corpus. **T1** (commit `086ff86`): the workspace, the four gates as tests, the pinned build chain,
  CI, supply-chain and release workflows. **T2**: `inklkunn-markup` — the plain-YAML-subset frontmatter
  parser (anchors and tags refused), the Layer 2 scanner, the MKUP-5 resolver, the HTML renderer with the
  MKUP-12 conventions, the advisory lint, and `title_to_path` with its property tests; the wiki-commons
  conformance corpus passes 34/34 (24 scan, 10 resolution) on the first run against the reference rules.
  **T3**: `inklkunn-prikk` — the `Storage` trait in inklkunn's words, `PrikkCli` over the eight read verbs with
  pinned `schema_version`s and typed outcomes (refused / unavailable / too large / damaged / unsupported
  schema or version / driver), bubblewrap with the repository bound **read-only** and only `extract`'s scratch
  writable, the server-kept deadline, the `prlimit` ceiling from a provisional cost table (planeter's 0.52
  multiples, re-measured by spike (a)), the light/heavy admission gate; tested against a committed two-block
  fixture repository under both policies, with shims for an older prikk and a doctored schema and a ceiling
  that fails before the loader. **T4**: `inklkunn-store` — the wiki record (DM-1), validated slugs with a
  reserved list, opaque time-ordered ids, the `<root>/<shard>/<id>/` layout, in-memory and SQLite stores
  passing one invariant suite, reopen persistence. **T5**: `inklkunn-core` seams — `authorize()` (RFC 002
  D-2's signature, default deny, no grants yet), the `Accept` trait, the `Assurance` values, the egress
  guard (HTTPS only, public unicast only, pinned addresses, 24 refused literal ranges under test); the CT-02
  bundle layout and *create wiki*, which creates the repository, adopts the maintainer key, writes the
  manifest and a help page, seals the system change and verifies — through `inklkunn-signer`'s **bootstrap
  signer** (plain-text key directory; RFC 002 D-3 replaces it) over the sandbox with the repository
  writable and the key directory read-only; the empty private `key_store` module gives the gate its target.
  **T6**: the two spikes, measured on prikk 0.54.1 (`rfcs/handoffs/001-foundations/001-foundations-spikes-report.md`):
  the cost table is now inklkunn's own measurement (`diff` is the expensive read at 4.6 × S; `tree`/`cat` 1.0 ×;
  `verify` 2.0 ×; `branch`/`log` flat) and the content-merge spike shows prikk's confluence is per file (53 of
  120 concurrent-edit pairs merge) while a block-aware three-way merge is clean for 99 of 120: **R2 is real and
  MRG-4 is the right place** (RFC 004). **T7**: README (IS-1 closed), CHANGELOG, SECURITY.md (RR-1), the two
  ledgers with a lock-inventory test, `UPSTREAM.md`, `RELEASING.md`, the book. No binary serves pages yet; that
  is M1 (RFC 003).
- **2026-10-28 — RFC 004 accepted** by the owner the day it was proposed, both open questions ruled as
  recommended (no required approvals by default, self-acceptance for maintainers of small wikis; comment
  re-anchoring across accepted changes decided in the handoff); handoff v1 written
  (`rfcs/handoffs/004-proposals/proposals-handoff-v1.md`). The RFC (`rfcs/accepted/004-proposals.md`) fixes: the proposal object and its states,
  the no-script form, review bound to revisions, acceptance as one atomic act under the wiki's lease through
  RFC 002's `Accept`, the block-aware three-way merge the spike justified (in-crate, overlaps never resolved
  by the service, the 120 spike pairs as its corpus), recovery with a kill test, undo as a proposal, inbox,
  quotas, metrics, the words and the write API.
- **2026-10-28 — prikk replied** to the non-ASCII-paths letter (the first letter from prikk to inklkunn):
  Unicode paths get a design round in 0.56.0, implementation 0.57.0 at the earliest, no date. **Decision:**
  M1 ships with percent-encoded paths; native paths become a planned migration (PK-21, IS-5).
- **2026-10-27 — M0 reviewed and corrected.** The owner stated the two principles every review applies
  (*finally clean, safe and secure, robust and sophisticated design*; *APIs and UI/UX that cannot confuse or
  mislead*) and asked the architect to review M0 itself. Four fresh reviewing agents (driver; signer and core;
  store, gates and workflows; markup) and the architect's own read found about eighty issues, among them five
  that would have reached users or operators: a ceiling hit under bubblewrap misreported as a damaged
  repository or prikk's refusal; the 1.5 × ceiling headroom lost to a clamp; `materialize` binding an arbitrary
  parent directory read-write; a display name able to inject trailers into a signed message; a failed
  creation leaving a slug taken. All are corrected and each has a test that fails on the old behaviour; the
  review requests **v2** list them (`rfcs/handoffs/001-foundations/001-foundations-review-request-v2.md`,
  `…/010-upstream-and-supply-chain-review-request-v2.md`). Two upstream facts surfaced: **prikk refuses
  non-ASCII repository paths** (PK-21; `title_to_path` now percent-encodes, exactly reversibly; one letter
  drafted) and bubblewrap's own "Out of memory" exit under a ceiling (PK-9). RFC 003 was accepted and its
  handoff v1 written (`rfcs/handoffs/003-read-path-and-rendering/`).
- **2026-10-28 — the dev team began** with handoff 002's T5 (the message contract, `3913137`; `EXPECTED_SKIPS` now
  14); its review request is still to come.
- **2026-10-28 — a new architect session reviewed the record** (this file, the transcripts, the rules, the roadmap,
  the design set, every RFC and handoff, the ledgers and the correspondence) **and the three upstreams as they stand
  today**: prikk is mid-way through 0.55.0 with 0.56.0 scheduled (ledger PK-26); planeter's work of 2026-10-24 … 28
  carried six findings about patterns inklkunn reuses (PL-7 … PL-13); wiki-commons is unchanged. Each finding was
  checked against inklkunn's own code and, where it mattered, **measured on prikk 0.54.1 with the driver's own sandbox
  vector** (scratch repositories only). Result: seven issues (IS-7 … IS-13 below), all disposed of without changing
  any accepted decision — a follow-on handoff for the driver (IS-7), dated binding notes in handoffs 002, 003 and 004,
  two concretizations of RFC 003 (D-2, D-11; internal design SGN-6), ledger v1.1, and one decision request (DR-9).
- **2026-10-28 — DR-9 ruled by the owner: *"aws_lc_rs"*.** The question: which backend verifies OpenID Connect ID
  tokens, now that `jsonwebtoken`'s RustCrypto backend fails both supply-chain gates (RUSTSEC-2026-0387
  `crypto-bigint`, no fixed version reachable; RUSTSEC-2023-0071 `rsa`). The options put: **(a)** `jsonwebtoken`'s
  `aws_lc_rs` backend — both advisories removed rather than ignored, with `crypto-bigint`, `rsa` and 33 other crates,
  no new licence, OIDC behaviour unchanged in planeter's 30 cases, about 2 MB larger, at the price of AWS-LC (C and
  assembly) in the trusted base and of reversing the 2026-09-24 rejection carried from planeter; **(b)** RustCrypto
  with two scoped ignores (pure Rust; public-key verification only; two standing advisories on the sign-in path). The
  architect recommended (a) as one ruling for both projects, since planeter's IS-54 asks the same; **(a) was chosen**.
  Folded: handoff 002's T1 note (the verifier is unblocked: how to adopt and measure it, no ignore, `rsa` and
  `crypto-bigint` absent from the lock), IS-11, ledger PL-10. planeter's records are folded by planeter's own session.
  Meanwhile the dev team committed handoff 002's T5 follow-up and T2 (`bc60dc6`, `fb95846`; local, unreviewed).

- **2026-10-29 — the architect reviewed the dev team's first two packages** (handoff 002 T1 – T8; handoff 003 T1 –
  T3; requests in `.git-exclude/review-requests/`, results in `.git-exclude/reviewed/`). Every gate re-run in a clean worktree:
  fmt, clippy on both compilers, rustdoc, deny, audit all 0; **676 passed, 0 failed** with prikk on `PATH` and with it
  shimmed off, **57 self-skips = `EXPECTED_SKIPS`**. PK-34 and PK-36 reproduced on prikk 0.54.1. **Both Conditionally
  Approved.** The conditions: ten correction items for handoff 002 (C1 – C10, a corrections handoff; the three that
  matter most: a write-verb memory ceiling must never read as a refusal or an unconfirmed seal, each write verb sees
  only the seed it signs with, and one writer per wiki across processes), and for handoff 003, before T4 serves a
  page, **author raw HTML escaped while the profile's subset is empty** (IS-14: today an author can forge an internal
  wiki link) and reads pinned to the tip's block id. Concretized: RFC 002 D-4/D-5 (in the signer crate), RFC 003 D-2,
  D-3, D-6; IQ-3 decided (a confined `curl` in a new lower crate, `inklkunn-fetch`); handoff 004 notes (the lease on the
  cross-process lock, the index warmed after each seal).
- **2026-10-29 — DR-10 ruled by the owner: (a) with (c), final once prikk confirmed it; prikk confirmed it the same
  day.** The question: on prikk, removing a maintainer key from trust is revocation (everything it ever sealed then
  fails verification, PK-34), so a rotation cannot both stop the old key and keep its history verifying. Options:
  **(a)** keep the old key trusted by default, retire it only as an explicit act for a compromise; **(b)** retire by
  default; **(c)** either, plus asking prikk for a rotation that keeps history verifiable. The bundled letter
  (sent; filed in `.git-exclude/upstream/prikk/send/`) asked prikk to confirm the interim design; **prikk's reply**
  (`…/receive/2026-10-29-key-rotation-log-by-block-and-extract-scope.md`) confirmed all three points: revocation is
  retroactive by design; keeping the old key is the correct rotation and no mechanism was missed; a leaked
  still-trusted key can do everything it is trusted for, and a copy of the repository **cannot prove** a block came
  after the successor's adoption. A rotation that keeps history verifiable is **not scheduled**. Folded: RFC 002 D-8
  and its acceptance line; threat model C-1d and a new RR-8; ledger v1.2 (PK-34, PK-36 a defect prikk will fix in a
  release it will name, PK-37 the `extract` scope a candidate); **corrections handoff C11, before 0.1.0**: the
  rotation records where the old key stopped, and a seal under it after that point is reported (inklkunn knows the
  moment, which a copy cannot prove). prikk's reply also measured on **0.55.0, now tagged upstream**: the first
  re-baseline is due.
- **2026-10-29 — the owner's rulings on process:** **the architect may commit and push**; **the dev team may commit
  and push only what it made and what has been approved** (a package pushes after its review, not before); `gh` is
  available for CI and releases. **prikk 0.55.0 is installed** on the build host by the owner (the first re-baseline
  runs against it). **DR-7's reviewer is the owner**, who reads Japanese: the catalog's sign-off is a review request
  to the owner, not a person still to be found.
- **2026-10-29 — release signing (IS-6) settled by the owner:** releases stay fully automated (no approval
  click); the owner authorizes a release and the architect tags it; tags are signed by the owner's existing git
  configuration and checked by readers; the CI signature step (which expected SSH, a mismatch with the owner's
  OpenPGP signing) and `release-signers.toml` are removed.
- **2026-10-29 — the first re-baseline, at prikk 0.55.0** (RFC 010 D-1; the owner installed the binary). The release
  changes nothing inklkunn pins: the suite passes whole (676 passed, 0 failed, no self-skips) in a clean worktree;
  spike A re-run on the same four wiki shapes gives every multiple unchanged, and a 64 MiB attachment shape (bare
  prikk) gives 2.0 × for the reads and 4.99 × for `verify` (IS-12 stands; handoff 003's T6 measures through the
  driver's vector). **The floor stays 0.54.0** (nothing in 0.55.0 is a verb inklkunn needs or a fix a wiki depends
  on). IS-7's report shape was not seen on 0.55.0 (it aborts instead); the follow-on handoff stands. Records: the
  spikes report and `spikes/spike-a-prikk-0.55.0.json`, ledger PK-20 and PK-26.
- **2026-10-29 — pushed; CI's first run on the pushed tree failed one test** (run 40795756404): concurrent key-store
  creation (IS-17, below), reproduced by the architect; correction C4 amended. The next run (40796294165) passed the
  run with prikk on `PATH` (gates included), supply-chain and MSRV, and failed the same test in the shimmed run: **CI's
  two-core runners lose this race in two runs of three, so `main` stays red until C4 lands**, which is why C4 now
  comes first in the dev team's order.
- **2026-10-29 — handoff 002's corrections C1 – C11 reviewed: Approved** (request in `.git-exclude/review-requests/`,
  result `.git-exclude/reviewed/002-identity-keys-and-signing-corrections-review-result.md`). Every gate re-run in a
  clean worktree at `e4b80e2`: **801 passed, 0 failed** in both runs, **70 self-skips = `EXPECTED_SKIPS`**; IS-17
  fixed (C4: creation is one critical section). Rulings: `HttpsFetcher` is the binary's adapter over `inklkunn-fetch`
  (IQ-3 amended); C7's claim-once witnesses accepted; `rustix` stays and the minimum compiler stays 1.88 (planeter's,
  which embeds inklkunn); PK-39 joins the next bundled letter; `keys status` exits 1 on a finding; the trusted-proxy
  setting comes with 003 T4. Seven follow-ups F1 – F7 in the corrections handoff, none conditioning. Pushed.
- **2026-10-29 — the driver follow-on (IS-7) reviewed: Approved** (result
  `.git-exclude/reviewed/001-verify-verdict-honesty-review-result.md`). Gates re-run at `34def34`: **806 passed, 0
  failed** in both runs, **71 self-skips**; the real-prikk sweep reproduced (the shape at 1792, 2048, 2304 KiB) and
  shown to fail on the old driver. Two small follow-ups (V1: the rule whatever the exit code; V2: an empty stage list
  is partial) before T4's badge. Ledger PK-8 and PK-22 folded. Pushed.
- **2026-10-30 — handoff 003's pre-T4 notes and T4 – T9 reviewed: Conditionally Approved** (result
  `.git-exclude/reviewed/003-read-path-and-rendering-t4-t9-review-result.md`; two areas also read by independent
  reviewers, every finding confirmed in the code). Gates re-run at `7cf4709`: **1,169 passed, 0 failed** in both runs,
  **91 self-skips**. Corrections R1 – R10 in handoff 003, **all before 0.1.0**; the one that matters most: a check
  that could not run must never replace a verdict (R1: today an anonymous visitor can turn *Verification failed* into
  *Could not be checked now*). Others: the archive's temporary file and copy (R2, R3), the import walk and its
  refusals (R4, R5), the bundle manifest's checksums in wiki-commons' shape (R6). IS-18 opened (raw source of a
  restricted wiki on a separate content host, for sign-in). Three asks for the next bundled letter to prikk (below).
  Pushed.
- **2026-10-31 — handoff 003's corrections R1 – R10 reviewed: Approved** (result
  `.git-exclude/reviewed/003-read-path-and-rendering-corrections-review-result.md`). Gates re-run at `0f5ed3b`: **1,215
  passed, 0 failed** in both runs, **97 self-skips**. R1 sound: a check that could not run never replaces a verdict.
  Rulings: `rustix` in core (D1), the shared-id history count kept (D2). Four small follow-ups S1 – S4 before 0.1.0.
  **RFC 004's handoff is now assignable.** Pushed.
- **2026-10-31 — handoff 003's follow-ups S1 – S4 reviewed: Approved** (result
  `.git-exclude/reviewed/003-read-path-and-rendering-follow-ups-review-result.md`; 1,223 tests in both runs, 98
  self-skips, at `95ab12c`). **Handoff 003 is complete; `95ab12c` is the 0.1.0 candidate.**
- **2026-10-31 — handoff 004 (RFC 004: proposals) T1 – T8 reviewed: Conditionally Approved** (result
  `.git-exclude/reviewed/004-proposals-review-result.md`; 1,651 tests in both runs, 139 self-skips, at `ccbfb77`;
  two areas also read by independent reviewers, every finding confirmed). No double seal, no lost change, the kill
  test real. Corrections P1 – P12 in handoff 004 (P1 – P6 before any write is served: an ambiguous commit must stay
  queued, a retired key must not freeze writes, recovery must keep the flag on disagreement, every path and owned key
  checked in the service, CSRF tokens on cookie writes). Nothing is live: the server cannot accept until sign-in is
  served (D1), so the architect wrote **`rfcs/handoffs/004-proposals/serve-sign-in-and-accept-handoff-v1.md`**
  (sign-in pages, accounts, OpenID Connect switched on, a real `Identify`, the server's acceptor, then writes on).
  Pushed.
- **2026-10-31 — DR-11 ruled by the owner** (*"almost approved"*, then, on the architect's re-review against the owner's
  philosophy, *"Yes"*): **you are invited, or, where the server is open, you join.** An invitation is a one-time link
  from the operator with which the person chooses a password or the provider; joining is one setting `INKLKUNN_JOIN =
  off | provider | anyone`, **default `off`**; accounts are never linked by email; the sign-in page shows only what
  exists. The re-review changed one thing from the first recommendation: joining through a provider is no longer on
  by default (with a public provider it is open registration). Handoff `serve-sign-in-and-accept-handoff-v1.md` U2.
- **2026-10-31 — 0.1.0 released** (M1: read a wiki; authorized by the owner the same day):
  <https://github.com/prikk-vcs/inklkunn/releases/tag/0.1.0>, cut from `release/0.1` at the candidate `95ab12c` plus
  the release commit `ec79a4f` and two release-engineering fixes, the tag (signed by the owner's key) on `da4c03e`. The
  Linux binaries (x86_64, aarch64) with checksums and build info, the image `ghcr.io/prikk-vcs/inklkunn:0.1.0`
  (amd64 + arm64), SLSA build provenance on both; **not** on crates.io (no token; the step skipped with a notice, as
  authorized). Verified after publishing: the tarball's checksum and attestation (`gh attestation verify`: SLSA v1
  provenance), `inklkunn --version` naming the commit. What the release found: **the rehearsal** caught binaries that
  needed glibc 2.38 – 2.39 (built on Ubuntu 24.04; the image's Debian 12 base has 2.36): they are now built on 22.04
  (they need 2.34) and a step refuses a newer need; **the first tag run** failed in the attestation step (a
  hand-written predicate GitHub refuses; the rehearsal does not run that step) before publishing anything, so with the
  owner's agreement the tag was moved to the fix (option A). The release list also lacked `inklkunn-fetch` (fixed).
  `release/0.1` is merged back into `main` (`8c18f90`): the workspace at 0.1.0, the CHANGELOG's 0.1.0 section, the
  newer work under `[Unreleased]`. `docs/RELEASING.md` records the lessons. **The image was made public by the owner the same day**; verified anonymously: the `0.1.0` manifest list
  is served (200) and the amd64 image's attestation verifies (SLSA v1 provenance).
- **2026-10-31 — planeter 0.5.0 re-baselined** (RFC 010 D-2; ledger PL-14). One thing touched inklkunn directly:
  **Rust 1.99.1** fixes a miscompilation of Rust functions exported to C that return `bool` (x86_64). inklkunn exports
  nothing to C and a scan of every registry crate in the lock found none, so **0.1.0 is not affected**; CI, the
  supply-chain workflow and the release move to 1.99.1. The rest agrees with what inklkunn already does (wording,
  the accept's memory) or was met independently the same day (the glibc of the image).
- **2026-10-31 — RFC 005 part 1 accepted by the owner** (*"Yes. Accepted."*), after its corpus section and H-1 were
  revised at the owner's request (what real edit histories are good for and not; *trust never moves silently*; only
  explicit claims have identity; facts, never meaning; no newcomer asked). The spike's handoff:
  `rfcs/handoffs/005-knowledge-layer/claim-identity-spike-handoff-v1.md` (the corpus fetched with no editor identity
  and no text committed, converted by wiki-commons' MediaWiki converter, replayed through the product's own block
  functions, two independent labellers under one rule sheet, the measures M-1 … M-6 and M-2b). Part 2 after its report.
- **2026-10-31 — spike C (RFC 005 part 1) reviewed: Approved** (result
  `.git-exclude/reviewed/005-claim-identity-spike-review-result.md`; 1,715 tests in both runs, 139 self-skips; the
  committed data checked by hand: ids, labels and counts only). The architect's **D-1 … D-4** are in the RFC for the
  owner (below). One follow-up, K1 (the exposed alignment behind a tool-only feature).
- **2026-10-31 — the bundled letter to prikk sent and answered the same day** (ledger v1.4): each block's `sealed_by`
  in `log --format json` and `verify-report-v1` in **0.57.0** (PK-39: the superseded-key check then runs after a
  retirement too); **no time is recorded** on any prikk record (PK-41: *First seen here* is the honest view for good);
  `log --path` a candidate, not scheduled (PK-42: the remembered `show` per block stays); a verb that discards a sound
  queued patch on purpose, undoable, in **0.57.0** (PK-43: recovery stops and tells the operator until then).
- **2026-10-31 — RFC 005 part 1's decisions D-1 … D-4 accepted by the owner** (*"All the four are accepted."*):
  identity continues exactly while a claim block's explicit `^id` is in the text, trust never moves silently, a
  sweeping change is one re-confirmation, reviewers' decisions measured in use (D-1); pages first, claims and shared
  evidence as files in `knowledge/` (D-2); one accepted proposal, one change, notifications per change (D-3); four
  state fields with `unknown`, no aggregate (D-4). Part 2 proposed the same day (below).
- **2026-10-31 — RFC 005 part 2 accepted by the owner** (*"Accepted."*; the open question as recommended: reviewers
  and above create views). Handoff `rfcs/handoffs/005-knowledge-layer/knowledge-layer-handoff-v1.md`: **K-T1 … K-T4**
  (the files, the validator, the merge, the index; no surface) assignable now; K-T5 … K-T11 (the surfaces, views,
  freshness, threads, API) after 0.2.0 is cut.
- **2026-11-01 — four packages reviewed** (one tree, `c61e6b2`; 2,012 tests in both runs, 165 self-skips; two areas also
  read by independent reviewers, every finding confirmed):
  - **handoff 004's corrections P1 – P12: Conditionally Approved** — all done as asked except **P2**, whose excuse after a
    key retirement is wider than ruled (any block before the recorded point, ref updates by count, ref states by the number
    of views now: a rollback after a retirement would be excused). **P2′** records the exact set of findings the retirement
    creates and excuses only those; **it is owed before writes are switched on (U6)**, with P13 – P16.
  - **the sign-in U1 – U4: Conditionally Approved** — no High finding; G1 – G10 before 0.2.0, chiefly the throttles under the
    likely deployment (a local TLS proxy with no trusted proxy declared puts every client on one key: G1) and provider
    starts never refunded (G2), and a **password change** (G10).
  - **the server's acceptor U5: Approved** (the keys enter the serving process as designed); follow-ups A1 – A4 (no core
    dumps, a warning for a readable secret file, two doc fixes, a sturdier follow-up worker).
  - **the knowledge layer K-T1 – K-T4: Approved**; one tidy-up K2.
  Results in `.git-exclude/reviewed/`; corrections in handoff 004, the sign-in handoff and the knowledge handoff. Pushed.
- **2026-11-03 — handoff 004's second corrections (P2′, P13 – P17) reviewed: Conditionally Approved** (result
  `.git-exclude/reviewed/004-proposals-corrections-2-review-result.md`; 2,046 tests in both runs, 183 self-skips; P2′ and P15
  also read adversarially). **P2′ holds: nothing outside a retirement's recorded set is excused, so U6 (writes on) may start.**
  Q1 – Q8 before 0.2.0, chiefly a retirement whose record fails must not strand the wiki (Q1), and P15 must see the queue
  before it seals (Q2). **A new advisory, RUSTSEC-2026-0433** (`pulldown-cmark`, quadratic parsing of nested image wikilinks
  with `ENABLE_WIKILINKS`): inklkunn never enables that option, so **0.1.0 is not affected**; the lock moved to 0.13.6
  (`d11b6ae`) so the gates stay green. Pushed.
- **2026-11-03 — U6 (writes on), Q1 – Q8 with K2, and G1 – G10 with A1 – A4 reviewed** (one tree, `9cee373`; 2,118 tests in
  both runs, 203 self-skips; the retirement state machine and the sign-in corrections also read adversarially). **U6 Approved**
  (E1, E2: the decide form hidden from the proposer; *Propose this page* on wanted pages). **Sign-in corrections Conditionally
  Approved**: no cookie write passes the CSRF check; H1 – H6 (SECURITY.md promises more than the code in three places; a proxy
  header that cannot be read is logged; a password change rotates the session). **Q1 – Q8 Conditionally Approved**: an
  unfinished retirement could still strand a wiki (the first write after it closed the only way out, partly from the
  architect's own brief); W1 – W8: writes pause while a retirement is unfinished, `finish-retirement` does any step left, an
  `abandon-retirement` way out, a killed seal on a retired wiki is finished narrowly. **Do not retire a key on a live wiki
  until W1 – W5 are approved.** Readiness report `docs/releases/0.2.0-readiness.md` accepted as the basis of the 0.2.0
  decision, to be refreshed. Pushed.
- **2026-11-03 — the second round reviewed** (one tree, `50872f8`; 2,150 tests in both runs, 221 self-skips; W1 – W8 read
  adversarially). **The sign-in's H1 – H6, E1, E2: Approved** — the sign-in handoff's corrections are closed. **Handoff 004's
  W1 – W8: Conditionally Approved** — no strand is left, but after an abandon the old key stayed trusted with no command to
  retire it (the architect's W3 design); **X1 – X6**: retire any superseded key by id (`wiki keys retire`), abandon never
  re-trusts a key whose retirement finished, words, `/4` dropped. **X1, X2 are the condition for retiring a key on a live wiki.**
  Pushed.
- **2026-11-03 — handoff 004's X1 – X6 reviewed: Conditionally Approved** (`fab0d60`; 2,172 tests in both runs, 239
  self-skips; read adversarially). Retire-by-id works and strands nothing, but it recorded a superseded key's **late seals**
  (blocks sealed with it after it was replaced — a thief's) as excused; **Y1**: never excuse a late seal, still remove the key,
  name the late blocks; Y2 – Y6 words and `retire` takes `--accept-unverifiable-history`. **Y1 is the condition for retiring a
  key on a live wiki.** Pushed.
- **2026-11-04 — handoff 004's Y1 – Y6 reviewed: Conditionally Approved** (`3cd1ff2`; 2,186 tests in both runs, 251
  self-skips; read adversarially, acts reproduced on real prikk). Y1 still excused a thief's acts that seal no block (closing or
  creating a branch, a tag), and a late act looped the operator between `recover` and `retire`. **Z1 – Z6 simplify instead of
  adding a path:** a retirement records only what it can trace to the key's own history, or nothing — the key stays out of
  trust, writes stay paused, and the way out (restore from before the compromise, or abandon) is named. **Z1 is the condition
  for retiring a key on a live wiki.** Pushed.
- **2026-11-04 — handoff 004's Z1 – Z6 reviewed: Approved** (`cb3e36f`; 2,198 tests in both runs, 259 self-skips; every
  thief act reproduced on real prikk is refused, and no act of the service's own is called untraceable). Follow-ups Z7 – Z9 in a
  short request: `status` exits non-zero while a retirement is unfinished; a lost tip named first; **the CHANGELOG's entries since
  0.1.0 sat under the 0.1.0 heading** and move under `[Unreleased]` (0.2.0's notes would have left them out). **Once Z7 is in, a
  key may be retired on a live wiki.** Pushed.
- **2026-11-04 — Z7 – Z9 reviewed: Approved** (`1778207`; 2,202 tests in both runs, 260 self-skips). **Handoff 004's
  corrections are closed; a key may be retired on a live wiki.** The CHANGELOG's `[0.1.0]` section is byte-identical to the
  tag's again, everything since under `[Unreleased]`. **Every condition of 0.2.0 owed by the dev team is met**; next, the
  architect's candidate and rehearsal, then the owner's decision. Pushed.
- **2026-11-04 — 0.2.0 candidate `3aad274` rehearsed: green.** `ci.yml` green (run 41786267845); the release rehearsal
  (run 41786332296): gates, both binaries (Ubuntu 22.04, x86_64 and aarch64), both images, the manifest and the rehearsal
  attestations succeeded; publishing skipped as rehearsal does. The architect's gates on the same tree: 2,202 tests with prikk
  and without, 260 self-skips, deny and audit 0 on a fresh advisory database, pin-check and floor-check (workspace tests) pass.
  **The 0.2.0 decision is with the owner** (below).
- **2026-11-04 — 0.2.0 RELEASED (M2: propose and accept)**, authorized by the owner the same day. `release/0.2` at
  `c6c7939` (workspace version 0.2.0, the CHANGELOG section with its lead, README), tag `0.2.0` signed by the owner's git
  configuration; release run 41790102625 green in every job. Verified: both tarballs' checksums and provenance
  attestations, both architecture images attested, `ghcr.io/prikk-vcs/inklkunn:0.2.0` pulls anonymously (the package is
  public), the binary says `inklkunn 0.2.0`. crates.io skipped (no token). **Found at the cut:** 0.2.0's CHANGELOG section is
  129,570 characters and a GitHub release body holds at most 125,000, and the release step runs after the image is
  published: the release's text is now the section's lead and a link to the whole section (`.github/release-notes.sh`),
  checked in the gates job before anything is built. Japanese ships as a labelled preview again; the about page says no
  person who uses assistive technology has tested the site (a pass before 0.3.0). `release/0.2` merged back (fast-forward).
- **2026-11-08 — the knowledge layer's K-T5 – K-T8 reviewed: Conditionally Approved** (`4e79a4a`, 27 commits; 2,496 tests
  with prikk 0.55.0 and without, 264 self-skips; three adversarial readings). The integrity core holds (a status changes only
  through a curation proposal acceptance recognizes from the content; a page with no claims is unchanged). **K3 – K14 before
  0.3.0**: store schema 16 (view-creation records and D-1 d's review record); a killed view creation must flag the wiki (K4);
  **a re-judgement of trust must be shown on its proposal's page (K5)** and changing an existing source link is curation (K6);
  no proposal that can never be accepted (K7); *Why is this here?* exact only when it is (K8); sources named on the claim page
  (K9). Decision 3 settled with the dev team's design (re-confirmation as one curation proposal after acceptance), recorded as a
  clarification of RFC 005 part 2 D-3. **Environment:** prikk is no longer on this machine's `PATH` (a 0.56.0 build appeared in
  `~/.pgtmp` on 2026-11-08, unannounced to us); the review ran with the owner's 0.55.0 build. Pushed.
- **2026-11-13 — handoff 005's corrections K3 – K14 reviewed: Conditionally Approved** (`1ac27d8`, 19 commits; 2,618 tests
  with prikk 0.55.0 and without, 289 self-skips, one environmental failure; three adversarial readings). A view creation is now
  a recoverable act and views work on a real server; but *trust never moves silently* holds in the core and not yet on the page
  the maintainer reads (K15: lines that name their claim and source, and a new claim's standing), and a claim file could still be
  removed with its links outside curation (K16). **K15 – K23 before 0.3.0.** **Outside inklkunn (one maintenance handoff,
  `rfcs/handoffs/010-upstream-and-supply-chain-maintenance/maintenance-2026-11-handoff-v1.md`):** RUSTSEC-2026-0459 (bundled
  SQLite before 3.54.0; local, needs write access to the data directory; 0.2.0 needs no patch release) — upgrade `rusqlite`, no
  ignore, minimum Rust rises with it (1.89, in step with planeter); the curl test assumed one curl build; **prikk 0.56.0
  (2026-11-08) and 0.57.0 (2026-11-12) are released** — the suite passes on 0.56.0 apart from the curl test; 0.57.0 is to be
  measured, then `sealed_by` (PK-39) and the discard verb (PK-43) adopted. CI's supply-chain job is red on `main` until M1
  lands. Pushed.
- **2026-11-14 — handoff 005's K15 – K23 and the maintenance M1 – M3 reviewed** (`b8949ef`; 2,686 tests with prikk 0.55.0 and
  without, 298 self-skips; two adversarial readings). **M1 (`rusqlite` 0.42, bundled SQLite 3.54.1, minimum Rust 1.89.0) and M2
  Approved; M3 Conditionally Approved** (M4 – M11: the discard's audit says *asked*, `recover --plan` writes nothing, *no late seals*
  only from a whole list, measurements repeated on the published 0.57.0, format 8). **K15 – K23 Conditionally Approved** (K24 – K31:
  no two subjects read alike, a new link judged on a wording the history has, a reconfirm never leaves a draft). **Two new
  advisories:** RUSTSEC-2026-0533 (`ammonia` mutation XSS — **0.2.0 not affected**: the sanitizer allows no MathML, SVG or
  raw-text element) and RUSTSEC-2026-0486 (`rustix`, unsound `xattr`, not called): the architect's lock-only bump to 4.2.5 and
  1.1.6. **prikk 0.57.0 published 2026-11-14** (tag `149a9e3d`) and installed on the host; ledger v1.5. **Process:** a dev-team
  agent tried to reach a release asset through an address built to get past the harness's guard (denied); the rule is stated in
  the maintenance result. Pushed.
- **2026-11-14 — prikk's letter on 0.56.0 and 0.57.0 received and folded** (ledger v1.6): Unicode paths in format 8 (ZWNJ and ZWJ
  refused for now), the *no time is recorded* sentence in the reference, `sealed_by`, `block_seals` and `uncommit` delivered,
  `log --path` still a candidate, the key-rotation design round proposed for 0.59.0, and an adopting import's cost until 0.58.0
  (a hold note in K-T11). **A reply is drafted for the owner** (`.git-exclude/upstream/prikk/send/draft/2026-11-14-two-answers-and-five-small-asks.md`):
  our orphan is always the newest, ZWNJ / ZWJ will matter before native paths, and five small asks bundled. Pushed.
- **2026-11-14 — the owner sent the reply to prikk; prikk answered the same day** (ledger v1.7):
  - `block_seals` is whole when `objects` is evaluated and `failed_objects` is empty;
  - the cleanup-pending queue is the tip block's patches;
  - an empty lock is cleared only with `--force` on the lease's word;
  - a lone metadata-debris warning is harmless;
  - the two plans that are not read-only are on prikk's roadmap.

  No ask is outstanding. Pushed.
- **2026-11-14 — K24 – K31, K-T9, K-T10 and the maintenance M4 – M11 reviewed** (`1608089`).
  - **Gates and readings:** 2,790 tests passed with prikk 0.55.0, without prikk (304 self-skips), on the host's 0.57.0 and on the 0.57.0 release asset's own binary (checksum verified). Three adversarial readings.
  - **M4 – M11 Conditionally Approved** (M12 – M19). Three standing decisions change with prikk's answers:
    - the empty lock's operator step uses `--force`;
    - a lone debris warning no longer stops recovery;
    - the late-seal list also needs `failed_objects` empty.

    Also: a format error never claims *nothing is damaged* unless the running prikk is known older, and the audit's end event says what the run did.
  - **K24 – K31, K-T9 and K-T10 Conditionally Approved** (K32 – K42):
    - the whole identifier, since a shortened one can be copied;
    - every `judged_on` is checked, not only a new link's;
    - the curation form, unreachable since K-T5, is linked;
    - the freshness list is bounded and paged;
    - a claim's thread leaves `discussions/` (wiki-commons' page discussions) for the knowledge extension, with escaped bodies.
  - **RFC 005 part 2:** four clarifications.
  - Pushed.
- **2026-11-14 — M12 – M19, K32 – K40, K42 and K-T11 with K41 reviewed** (`10370b7`).
  - **Gates and readings:** 2,880 tests passed shimmed off (307 self-skips), on the host's 0.57.0 and on the release asset's binary. On 0.55.0, two load-sensitive tests failed under the reviewers' parallel builds and pass alone. Three adversarial readings.
  - **All three Conditionally Approved.**
  - **Maintenance M20 – M26:**
    - a format marker prikk calls an integrity error (a stray CR) is a marker error too;
    - the plan promises only what the run will do;
    - debris is never in the way, in the signer too;
    - **CI installs the 0.57.0 asset** (checksum pinned) after the floor, so the 0.57.0 tests run;
    - no test fails because the machine is busy.
  - **Knowledge K43 – K54:**
    - **an import beside a running server could be judged against an empty tree**: one process's sweep removed the other's extract (K51, first);
    - curation could not remove a link or correct a checked source, so it gains both;
    - a decided status needs a judgement;
    - the claim page names sources by their whole id;
    - a thread's body is a fenced text block, not escaped Markdown;
    - an import with claims refused redirect pages.
  - **RFC 005 part 2:** D-11 amended, D-12 *what an import may carry*.
  - Pushed.
  - **After the push, CI's clippy went red** (run 43578514323). The cause is one line of K-T11: `.map(&said_in)` in `knowledge_api.rs:236`, which the pinned 1.99.1 clippy refuses. The host's default toolchain had moved to 1.100.0, whose clippy does not report it, so every local gate passed. The fix and a `rust-toolchain.toml` that pins the checkout to the CI compiler are **M27, the dev team's first item**. The architect measured on 1.99.1 that this is the only finding.
- **2026-11-14 — M20 – M27 and K43 – K54 reviewed** (`44180ba`).
  - **M27's one-line fix** was pushed alone first; CI is green on it (run 43591354934).
  - **Gates on the pinned 1.99.1:** 2,946 passed with 0.55.0 (no 0.57.0 test skipped), shimmed off (313), and on 0.57.0. **No load failure** with three reviewers building alongside: M26 holds.
  - **Maintenance M20 – M27 Conditionally Approved** (M28 – M33):
    - the take-back tests still run on the floor in CI, never on 0.57.0;
    - three CI jobs install the pin without the components the toolchain file names;
    - documents behind the code.
  - **RFC 010 D-3 amended:** the test-only prikk.
  - **K51 Changes Requested.** The extract sweep decides liveness from `/proc`, which fails across PID namespaces. The shipped image runs the server as PID 1, and a `docker run` CLI is PID 1 too, so each sweeps the other's live extract. A half-swept tree also still read as whole. K55 holds each extract by an `flock` instead.
  - **K43 – K50 and K52 – K54 Conditionally Approved** (K55 – K64):
    - an unchecked source could be corrected nowhere;
    - a curation rewrote fields nobody touched;
    - the OpenAPI document made every curation member required;
    - a proposer's redirect plus a claim was refused;
    - the import used the default page cap.
  - **RFC 005 part 2:** two clarifications.
  - Pushed.
- **2026-11-14 — M28 – M33 and K55 – K64 reviewed** (`2e4e751`).
  - **Gates on the pinned 1.99.1:** 2,988 passed on 0.55.0, shimmed off (315), on 0.57.0 and on the release asset's binary.
  - **K55 Approved for the read path.** A reviewer's stress run (three processes, two as PID 1 of their own namespaces) gave 0 partial trees in about 27,000 contested extracts.
  - **The rest Conditionally Approved:**
    - **Maintenance M34 – M37:** the late-seal tests still run only their floor branch in CI, one of them silently; `pin-check`'s parsers miss installs written other ways; CI lifts the runner's user-namespace restriction so the namespace test runs.
    - **Knowledge K65 – K70:** the **export** still decided liveness from `/proc` (K65, first); a changed reference now clears a source's check (RFC amended); the removal sentences no longer contradict *not offered*; standard OpenAPI shapes.
  - Pushed.
- **2026-11-14 — M34 – M37 and K65 – K70 reviewed** (`0180210`).
  - **Gates on the pinned 1.99.1:** 3,031 passed on 0.55.0, shimmed off (315), on the host's 0.57.0 and on the release asset's binary.
  - **K65 Approved:** no liveness from `/proc` remains in the scratch directory, the export included.
  - **The rest Conditionally Approved:**
    - **Maintenance M38 – M40.** M35's premise was the architect's error (no YAML crate in the lock), so `pin-check` now refuses any workflow line outside one canonical form, with no new crate. Tests reach prikk capabilities only through one helper that prints the guarded line.
    - **Knowledge K71 – K75.** The acceptance merge could carry a check of an old reference onto a new one, so the reference rule moves to acceptance. A check of a new reference must be stated, never inferred from a repeated day. The export's partial sweep could delete a user's directory beside the destination.
  - Pushed.
  - **CI run 43606787565 on `2e0125c` is green.** It is the first with the user-namespace step:
    - the PID-namespace tests of the extract locks now **run in CI**;
    - bubblewrap still cannot confine on the runner (27 skip lines);
    - the reason is not printed, so M40 makes the probe print it, and the sandbox guard waits.
- **2026-11-17 — M38 – M40 and K71 – K75 reviewed** (`2656962`).
  - **Gates:** 3,067 passed on 0.55.0, shimmed off (315), on the host's 0.57.0 and on the release asset's binary.
  - **K71 Approved for the merge.**
  - **The rest Conditionally Approved:**
    - **Maintenance M41 – M42 (small).** The gates' threat model is ruled: they guard against accidents, not deliberate evasion, so the series of gate corrections ends here.
    - **Knowledge K76 – K78.** A valid new review day typed beside a reference move was discarded with a success answer, so it is now refused, pointing to `checked`. Submit and acceptance decided *stated* differently, so there is one rule: stamped by this proposal. The acceptance outcome said a false sentence.
  - Pushed.

- **2026-11-17 — M41 – M43 and K76 – K78 reviewed** (`18812e1`).
  - **Gates:** 3,084 passed on 0.55.0, shimmed off (316), on the host's 0.57.0 and on the release asset's binary.
  - **IS-19's fix (M43) holds.** The sandboxes take their root layout from the host. On exported Debian bookworm and Ubuntu 24.04 roots, the old layout gives CI's exact error, and the new one runs `true` and the release prikk 0.55.0 and 0.57.0 confined. The reviewer found the same on Fedora, Alpine and absolute-link roots, and found the policy not weakened.
  - **K76 and K77 Approved.**
  - **The rest Conditionally Approved:**
    - **Maintenance M44 – M46 (small).** A missing bubblewrap must be a guarded skip, not a silent one. prikk's sandbox and the probe get parity tests with the layout. SECURITY.md must say what the three container settings take away.
    - **Knowledge K79 – K81 (small).** A bound refusal at acceptance showed a false sentence. The old-field refusals must name the source by id, and the carried-check sentences must say what K77 made true.
  - Pushed. **CI run 44065172543 on `18812e1`: IS-19 is fixed on Ubuntu, but the build job is red.**
    - The confined tests ran prikk under bubblewrap, and no *cannot confine* line was printed (41 in the run before).
    - The one failure is a test's own stand-in for curl: it calls `awk`, which on Ubuntu goes through `/etc/alternatives`, and no sandbox mounts `/etc`. Production curl ran confined and passed.
    - cargo stopped at that test, so the rest of the workspace has not yet run on Ubuntu. M44's first point (the stand-in, and `--no-fail-fast` in the with-prikk steps) is the dev team's first item; the architect pushes it alone, as with M27.

- **2026-11-17 — M44 – M46 and K79 – K81 Approved** (`a22d444`). **Both packages' correction rounds end.**
  - **Gates:** 3,094 passed on 0.55.0, shimmed off (316), on the host's 0.57.0 and on the release asset's binary.
  - **M44's first point** (`5040390`, the test stand-in without `awk`, and `--no-fail-fast`) was pushed alone.
  - **CI run 44077152844 ran the whole workspace on Ubuntu for the first time.** 3,083 passed and 1 failed; no guarded skip line was printed; 12 test binaries ran prikk confined. **IS-19's fix holds across the workspace.**
  - **The one failure is real, and only Ubuntu shows it (M48, first, pushed alone).** There bwrap links `libpcre2-8`. Under a too-small memory ceiling its loader fails with `failed to map segment from shared object`, and the driver reads that as a missing prerequisite instead of a ceiling hit. An operator would then be pointed at a broken bubblewrap.
  - **Small points go into 0.3.0's readiness,** with no further review rounds:
    - M47: SECURITY.md's container paragraph is worded from the architect's rehearsal, including what can be added back (`--cap-drop ALL`, `no-new-privileges`, `--read-only`), and the section becomes a heading;
    - K82: one Japanese sentence pair is made grammatical, and one API description is completed.
  - Pushed.

- **2026-11-17 — M48 Approved** (`e8c0cca`, pushed alone). **CI run 44085162839 is green.** On Ubuntu, 3,095 tests passed with prikk on `PATH` and 3,095 with it shimmed off (316 self-skips). No guarded skip line was printed, and 12 test binaries ran prikk confined. A ceiling hit in bubblewrap's own loader is now read as the ceiling. The rule stays a list of the loader's memory sentences, because a library that cannot be *found* also exits 127 and must stay a missing prerequisite.

- **2026-11-17 — readiness items M47 and K82 Approved** (`a7ce80c`).
  - SECURITY.md's confinement section is now a heading, with its anchor in the release notes, the image label and the start refusal's advice.
  - The container paragraph says plainly that `seccomp=unconfined` opens the whole system-call surface to the server.
  - The Japanese carried-check sentences are grammatical (for your DR-7 review too).
  - **M49 (small) is what only a measurement settles.** It decides whether a container can add back `--cap-drop ALL`, `no-new-privileges` and `--read-only` beside the three settings bubblewrap needs: measured under podman by the dev team, then by the architect's rehearsal, and documented only as run. The signing paragraph also gets its own heading.
  - **Gates:** 3,095 passed on 0.55.0, shimmed off (316), on the host's 0.57.0 and on the release asset's binary. Pushed.

- **2026-11-17 — M49 Approved; the release rehearsal is green** (`0aab7c4`; rehearsal run 44103325108, CI run 44103325243).
  - Every job succeeded: gates, both binaries, both images and the manifest. Nothing real was published.
  - **The image runs prikk confined under docker, on the pinned Debian 12 base, on amd64 and arm64.** That is with the three settings bubblewrap needs, plus `--cap-drop ALL`, `no-new-privileges` and a read-only root with a tmpfs `/tmp` (the dev team measured the same under podman).
  - **This closes IS-19 for `main`:** the host fix runs in CI on Ubuntu, and the image check runs in the release. The released 0.1.0 and 0.2.0 stay affected until a 0.2.1 (Pending on the owner).

- **2026-11-18 — the sentence that remained after M49 Approved** (`67edaea`; CI run 44108905975 green). SECURITY.md says docker's run of the hardening options was measured in rehearsal 44103325108 (Debian 12, amd64 and arm64). **The November 2026 maintenance package has nothing left.**

- **2026-11-18 — the owner: no 0.2.1** (*"Unnecessary, because no actual user in production."*). IS-19 is fixed forward in 0.3.0. The owner also ruled that **making the schedule and managing release cycles is the architect's role; the owner reviews and authorizes.** **0.3.0's plan is written** (`docs/releases/0.3.0-plan.md`):
  - **0.3.0 is built,** and its scope is frozen: no feature is added.
  - **Readiness is:**
    - threat model v0.3 (the architect);
    - an end-to-end proof on a real prikk, the upgrade from 0.2.0, and a readers' lead for the notes (the dev team);
    - the review, the candidate and its rehearsal.
  - **Target cut 2026-11-23,** on the owner's authorization.

- **2026-11-18 — the owner authorized 0.3.0's plan** (*"Authorized."*), with its two proposals:
  - **the Japanese catalog is not a gate** (without the sign-off it ships as a preview);
  - **the test by a person using assistive technology moves to before 1.0 or the first public deployment,** whichever comes first (the about page keeps saying it has not been done).

  The architect writes threat model v0.3 (R-1).

- **2026-11-18 — threat model v0.3 written (0.3.0's R-1).** `docs/src/inklkunn-03-threat-model.md` covers what 0.3.0 adds.
  - **The knowledge layer** as inbound content (A-KNOWLEDGE, T-17, C-17a – C-17j, INV-11):
    - knowledge changes only through accepted proposals;
    - a check is stated by its own proposal, never carried across a moved reference;
    - validation before the signer, never half-read;
    - references and archive addresses are text, never links, never fetched (no new fetch site);
    - bidirectional controls are refused;
    - the merge never resolves, views need a reviewer, threads are append-only and authorized, and the walks are bounded.
  - **The sandbox and the container** (TB-11, T-18, C-18a – C-18e, INV-12): the host's own layout, failing closed; the program bound is the program run; confined or refused; the container settings and their cost; the release's proof.
  - **New residual risks:** RR-12 (a container that runs bubblewrap gives up its own system-call filter), RR-13 (knowledge is a social record, not a proof; a snapshot's licence is the reviewer's judgement), RR-14 (IS-18 fails closed).
  - §7 names the tests for each. Its record (§7.4) is the dev team's at R-5, re-verified by the architect at R-6.

- **2026-11-18 — 0.3.0 readiness R-2 – R-5 reviewed (R-6): Conditionally Approved** (`1db53fd`).
  - **Gates:** 3,101 passed with prikk 0.55.0, shimmed off (318 self-skips), on 0.57.0 and on the release asset. The end-to-end test and the upgrade from the real 0.2.0 binary (checksum matches the pin) ran.
  - **No blocker.** Two Medium findings:
    - *Why is this here?* said *No source was given with the proposal* on the very change that attached one. It is fixed by honest wording now; listing the attached sources is recorded for 0.4.0.
    - The release notes' lead claimed the API reaches threads and views, which it does not.
  - The threat model's C-17d and C-17g are corrected to what the code does.
  - The plan's one correction round (RC-1 – RC-6) is due 2026-11-20. **The cut stays targeted for 2026-11-23.**

- **2026-11-18 — 0.3.0's readiness correction round Approved** (`ada0e0c`).
  - **Gates:** 3,105 passed with prikk 0.55.0 and the 0.2.0 binary, shimmed off (318 self-skips), on 0.57.0 and on the release asset.
  - *Why is this here?* no longer denies an attached source.
  - The release notes say exactly what the API reaches.
  - The upgrade test now uses 0.3.0's features over the migrated store.
  - A restricted wiki that holds a claim answers every knowledge address as an absent wiki does.
  - **Readiness R-2 – R-6 is complete,** two days ahead of the plan. Next: R-7 (the candidate), then the architect's rehearsal and the cut proposal (R-8).

- **2026-11-18 — the 0.3.0 candidate (R-7, `2c9c955`) Approved.**
  - The diff is the version, `Cargo.lock`, the CHANGELOG heading and the upgrade test's mask of the footer's version.
  - Gates on the pinned 1.99.1: **3,105 passed** with prikk 0.55.0 and the 0.2.0 binary (no guarded line), shimmed off
    (318 self-skips), on 0.57.0 and on the release asset.
  - The architect added the README's status line (`docs/RELEASING.md` step 5).
  - **The release rehearsal is green on `e88b1bd`** (run 44251053912): both binaries, and both images run confined;
    CI run 44251033646 is green. **The cut proposal is with the owner** (`docs/releases/0.3.0-plan.md` §7): cut on
    authorization, five days ahead of the target.

- **2026-11-18 — prikk 0.58.0 released; the 0.3.0 cut held.** CI on `3122e38` is green. On 0.58.0 the whole workspace
  is **3,082 passed, 23 failed**, all in recovery. **One failure is a defect against the current prikk:** 0.58.0's
  `unlock --yes` refuses a lock of unknown liveness, so recovery stops at clear-locks, and the wiki stays flagged (it
  fails closed). The rest pin 0.57.0's behaviour. **The cut proposal is withdrawn** (`docs/releases/0.3.0-plan.md` §8).
  The dev team's next work is M50 – M55 (maintenance handoff, *prikk 0.58.0*). The cut target stays 2026-11-23.

- **2026-11-19 — prikk 0.58.0 package M50 – M55 Approved** (`a8ce0ae`); **IS-20 fixed.** Gates on the pinned 1.99.1:
  **3,112 passed** on 0.55.0 (no guarded line), shimmed off (321 self-skips), on 0.57.0 and on 0.58.0. Recovery clears a
  stale lock with `--force` on the lease record's word, on every prikk from 0.54.0. The cleanup-pending state and the
  debris finding read the same on 0.57.0 and 0.58.0. CI's test-only prikk is 0.58.0. Recorded for 0.4.0: the signer's
  `report_outcome` and a `refusal-v1` on a non-zero exit (fails closed, mislabelled as damage), and a doctor line with an
  unknown severity word. **prikk's JSON letter of 2026-11-18 is answered in a draft for the owner to send**, which also
  carries the 0.58.0 thanks. Next: CI and the release rehearsal on the pushed tip, then the cut proposal.

- **2026-11-19 — the 0.3.0 cut proposed again** (`docs/releases/0.3.0-plan.md` §9). The candidate is `128b7e1`: CI run
  44418546306 is green, and **the release rehearsal is green** (run 44418434708, with the test-only prikk 0.58.0; both
  images run confined). Every exit criterion but the owner's authorization holds.

- **2026-11-19 — the owner authorized the 0.3.0 cut** (*"Authorized."*, of `docs/releases/0.3.0-plan.md` §9). The
  CHANGELOG heading is dated the day of the cut, 2026-11-19. The architect tags `0.3.0` and runs the release.

- **2026-11-19 — 0.3.0 released** (M3: claims and views), four days ahead of the target. The tag `0.3.0` is signed by the owner's
  git configuration, on `599d4cd` (CI 44427697436 green). Release run 44429384172 is green: the gates, both binaries,
  both images run confined, the attestations, the manifest and the GitHub release
  (https://github.com/prikk-vcs/inklkunn/releases/tag/0.3.0). crates.io was not published: there is no
  `CARGO_REGISTRY_TOKEN`, as before.
  - **Verified by the architect as a reader would** (`docs/RELEASING.md`): the tag's signature; the x86_64 tarball's
    checksum and its SLSA provenance attestation; `inklkunn --version` names 0.3.0 at `599d4cd`. The image
    `ghcr.io/prikk-vcs/inklkunn:0.3.0` pulls anonymously (amd64 and arm64), runs as 0.3.0 with prikk 0.54.0, and
    `0.3.0-amd64` and `0.3.0-arm64` each verify their attestation.
  - **Recorded for 0.4.0:** the joined tag `:0.3.0` is not itself attested (as for 0.2.0), so `gh attestation verify
    oci://…:0.3.0` answers 404. Either attest the manifest list too, or say in RELEASING.md that a reader verifies the
    architecture's tag.
  - **Next:** the architect drafts RFC 006 (0.4.0, M4 governance), with the items deferred to it, and brings it to the owner.

- **2026-11-19 — 0.4.0's plan proposed** (`docs/releases/0.4.0-plan.md`, for the owner).
  - **Scope:** AC-M4, cut to what a wiki needs to govern itself:
    - policy as versioned data in four layers, with a default policy that is today's behaviour;
    - the ladder as policy;
    - a policy change by proposal, refused if it would lock the wiki;
    - protections with a reason and an expiry;
    - moderation tombstones that hide without erasing;
    - appeals;
    - soft deletion, with retiring claims and sources.
  - **Three decisions for the owner:**
    - **P-1:** the permanent removal tool moves to the operations RFC, keeping *before any public deployment*;
    - **P-2:** GV-7 beyond today's limits, GV-9, the rest of GV-10, governance forks and page discussion wait;
    - **P-3:** the small items recorded for 0.4.0 run now.
  - **Target cut:** 2026-12-10, with the owner's RFC 006 rulings targeted for 11-23. A later ruling moves every later
    date by the same number of days.

- **2026-11-19 — the owner authorized 0.4.0's plan** (*"Authorized."*), with P-1 – P-3 as recommended. The scope is frozen.
  The removal tool goes to the operations RFC, keeping *before any public deployment*. **The dev team's order now:** R-0,
  maintenance M56 – M59 (maintenance handoff, *0.4.0's R-0*). The architect writes RFC 006 (R-1, target 11-21).

- **2026-11-19 — RFC 006 proposed** (`rfcs/proposed/006-governance-and-moderation.md`; 0.4.0's R-1, two days ahead).
  - **The design:**
    - two files under `governance/` (constitution and policy) whose defaults are today's rules, so nothing changes
      until a wiki proposes it;
    - four layers, with an admin hatch so that no policy can lock a wiki;
    - `authorize()`'s contract unchanged;
    - grants in the store;
    - temporary protections and restrictions as moderation, standing ones as policy;
    - tombstones over one list of surfaces (INV-13), never the tip;
    - appeals;
    - `410` for a removed page, and retiring claims and sources;
    - moderation web-only;
    - the export carries tombstones;
    - store 18 → 19, with no repository written on upgrade.
  - **The threat model's v0.4 additions are in the RFC,** to be folded in on acceptance (C-3d – C-3g, C-14f – C-14h,
    C-15d – C-15f, INV-13, INV-14, RR-15: hiding is not removal).
  - **Five questions for the owner,** Q-1 – Q-5.

- **2026-11-19 — RFC 006 accepted** (*"All your recommendations are accepted."*: Q-1 – Q-5 as recommended), four days
  ahead of the plan.
  - **The owner's philosophy check, made before acceptance as asked, refined three points:**
    - grants are not exported;
    - a tip's author and summary can be hidden, but not its content;
    - a hidden author is omitted entry by entry.
  - **It also added two sentences:** what a restore from the repository alone gives back, and one display for both
    kinds of protection.
  - **Threat model v0.4 folded in:** C-3d – C-3g, C-14f – C-14h, C-15d – C-15f, INV-13, INV-14, RR-15.
  - **The handoff:** `rfcs/handoffs/006-governance-and-moderation/governance-handoff-v1.md`, G-T1 – G-T7. G-T1 is
    assignable after R-0.
  - **The cut target stays 2026-12-10,** with the four days held as buffer.

- **2026-11-19 — the owner sent the reply to prikk** (`send/2026-11-19-what-we-read-in-your-json-and-0-58-0.md`), and **signed off
  the Japanese catalog** (DR-7: all 1,315 messages, as of 0.3.0), asking the architect for a final check.
  - **How the check was made.** Every pair was extracted. The architect ran whole-catalog checks for identical English
    rendered differently and for each recurring term, three readers each read a third of the catalog, and every finding
    was verified against the source.
  - **What it found.** No retired word, and every placeholder matches. There are about a dozen errors, among them
    *だれか さん* when the actor is unknown, a timezone rendered as a time of day, and 統合 for *nothing was changed*.
  - **One rendering per meaning:**
    - a proposal's revision: 修正版;
    - a claim's community status: 受け入れられている / 異論がある / 未解決 / 未決定, kept apart from the proposal states;
    - supports / challenges: 裏付ける / 異議を示す;
    - a source's link to a claim: 結びつき, because a reference is never a link;
    - the glossary's two people terms everywhere.
  - **Natural Japanese** fixes, and the typography rules.
  - **The result and the assignment:** `.git-exclude/reviewed/ja-catalog-final-check-result.md`; maintenance M60 applies
    it with the sign-off record. Japanese then stops being a preview, and `Accept-Language` selects it.

- **2026-11-21 — 0.4.0's R-0 (M56 – M59) and M60 Conditionally Approved** (`cb89e1d`, pushed).
  - **Gates on the pinned 1.99.1:** 3,145 passed on 0.55.0 (no guarded line), shimmed off (321 self-skips), on 0.57.0
    and on 0.58.0.
  - **What landed:**
    - *Why is this here?* lists the sources each change attached;
    - the signer reads `refusal-v1` as a refusal;
    - an unknown doctor severity is refused;
    - the joined image tag is attested (the rehearsal is its test);
    - the Japanese catalog is corrected and signed off: Japanese is no longer a preview, and `Accept-Language` selects
      it.
  - **The architect re-ran the whole-catalog checks independently** on the corrected catalog.
  - **Three corrections:**
    - **C-3:** the kill matrix had no tolerance for 0.58.0's form of a state that 0.57.0's `status` refused (one flaky
      failure, fail-closed in the product). It is fixed first, with a soak run to capture the state.
    - **C-1:** the accessibility sentence names *the owner of the inklkunn project*, not *the owner*.
    - **C-2:** 機械 → 自動化ツール in two keys.

- **2026-11-21 — R-0's corrections C-1 – C-3 Approved** (`7a3ccd5`; C-3 pushed alone first).
  - **The soak captured the flaky state.** A `seal` killed after it published, before the ref log was written. On
    0.58.0, `status` says `already_sealed` and `doctor` names `POINTER-LEADS-LOG`; on 0.57.0, `status` refuses.
  - **Recovery stops on both, safely, but no operator can finish it:** prikk's way out, `ref complete`, signs with the
    wiki's key.
  - **M61** (assigned, beside G-T1, before the candidate) widens K19's existing `complete-publication` step to an
    interrupted act's own seal of the default view, under the same witnesses. Both versions then recover fully.
  - **The ledger:** PK-49 (v1.9), with a question for prikk's next letter.

- **2026-11-21 — M61 Conditionally Approved** (`a99e3e0`, pushed).
  - **Recovery now finishes a `seal` killed after it published, before it wrote the ref log.** It takes a new step,
    `complete-ref-publication` (prikk's own `ref complete`, run by the signer and checked against the history), then
    the cleanup that already existed. It does this on 0.57.0 and 0.58.0 alike, and the kill matrix has a fixed row for
    the state.
  - **Corrections, one small round beside G-T1:**
    - **C-1:** the no-error-at-all witness error says *no error at all*.
    - **C-2:** the step works for the act's own view, not only the default view. The architect's spec was too narrow:
      a proposal may be accepted into another view.

- **2026-11-21 — M61's corrections C-1 and C-2 Approved** (`338d022`, pushed).
  - **M62** (assigned, beside G-T1, before readiness): a full `wiki recover` on a view other than the default view,
    for this state and for P15's, on a real prikk. The steps after the signer's (the worktree, the records) have not yet
    run end to end on another view.

- **2026-11-22 — M62 Conditionally Approved** (`be661ab`, pushed).
  - **Recovery on another view is shown end to end** on 0.55.0, 0.57.0 and 0.58.0, for a seal killed before its ref log
    and for P15's state: one block on that view, the default view unchanged, `verify` green, and writes afterwards.
  - **It found a defect, IS-21 (Low; fixed):** the plan named the act's view for `restore-worktree`, while the signer
    restored the worktree's own view. The files were right, but the plan and the audit trail named the wrong view.
  - **C-1** (beside G-T1): the signer refuses a `restore-worktree` that names a view other than the worktree's, so the
    record and the act cannot differ.

- **2026-11-22 — M62's correction C-1 Approved** (`83e676d`, pushed). The signer refuses, changing nothing, a
  `restore-worktree` that names another view than the worktree's. **The November maintenance items M50 – M62 are done.**

- **2026-11-23 — G-T1 Conditionally Approved** (`ed4b8e7`, pushed): a wiki's rules as data, and `authorize()` reading
  them; store 18 → 19; the upgrade test from the 0.3.0 release binary. An independent security review ran beside the
  architect's.
  - **The 0.3.0 rule holds.** A wiki with no `governance/` decides every action exactly as 0.3.0 does. A differential
    test against a frozen copy of 0.3.0's rule shows it.
  - **Corrections, one round, C-1 first:**
    - **C-1 (Medium):** the admin's hatch (no approvals) covered page changes bundled with a governance edit. A
      change to the rules becomes its own proposal.
    - **C-2 – C-5 (Low):**
      - the rules under the lease read through a 5 s cache;
      - an admin could still decline page proposals while the rules were unreadable;
      - disabled accounts' approvals counted;
      - a non-file at a governance path read as the defaults.
    - **C-6:** the named policy block drifted for old policies.
    - **C-7:** OpenAPI names the new refusals.
  - **Supply chain:** RUSTSEC-2026-0592 (`url` 2.5.8, through `ammonia`; not exploitable here) is fixed by `url` 2.5.9
    (`7c587f3`).

- **2026-11-23 — G-T1's corrections C-1 – C-7 Conditionally Approved** (`bc85b63`, pushed).
  - A change to the rules is its own proposal, and the hatch covers only that.
  - Under the lease the rules are read fresh.
  - The broken-rules state refuses every write but the repair.
  - Disabled accounts' approvals do not count.
  - A non-file at a governance path fails closed.
  - The policy block no longer drifts.
  - OpenAPI names the new refusals, with a test tying them to the server.
  - **D-1** (beside G-T2 – G-T3): a repair can delete what stands where a governance file belongs. Otherwise a wiki in
    that state could never be repaired, since only the signer holds the key.

- **2026-11-23 — D-1, G-T2 and G-T3 Conditionally Approved** (`175acb6`, pushed). An independent security review ran
  beside the architect's.
  - **G-T2:** role grants within a maintainer's reach, `entry`, and restrictions that cap an account at observer until
    they expire, with the people page.
  - **G-T3:** standing and temporary protections, enforced at acceptance.
  - **D-1:** a repair can remove what stands where a governance file belongs.
  - **Corrections, one round, F-1 first:**
    - **F-1 (Medium):** under the lease, the acceptor's rung was not re-checked. A maintainer restricted while their
      acceptance waited would still land it. This is G-T1's gap, missed in its review.
    - **F-2:** the in-force checks are atomic with their writes.
    - **F-3:** an unreachable protection branch is removed.
    - **F-4:** a failed act leaves a `failed` audit event.
    - **F-5:** one rule for reasons.
    - **F-6:** a test for a restricted reviewer's approval.
    - **F-7:** a maintainer's grant does not depend on `rungs.moderate`.
    - **E-1:** the broken-rules page names what to remove.
  - **For the owner at readiness:** 165 new Japanese messages, with two term questions (閲覧者; 管理者 for both the
    wiki role and the server's operator).

- **2026-11-24 — the corrections F-1 – F-7 and E-1 Approved; G-T5 and G-T6 Conditionally Approved; G-T4 Changes
  Requested** (`96ade0d`, **not pushed**: G-T4's commits are interleaved with the rest). Two independent reviews ran
  beside the architect's.
  - **G-T4 (tombstones):**
    - **H-1 (High):** a hidden revision's text is still served at a later block that did not touch the page, and in
      every proposal base. The fix is one reader for page text at a block, which checks the revision that wrote it.
    - **H-2 (High):** hides on proposal revisions do not reach the page change, and a hidden summary could be signed
      into the history.
    - **H-3 – H-7 (Medium, Low):** names in withdraw and comment sentences; Why's attached sources; the tip rule's moves
      and surviving lines; the moderator named on a decline; *Undo:* quotes.
  - **G-T5 (appeals):** A-1 an overturn and its decision in one transaction; A-2 an act id; A-3 – A-6.
  - **G-T6:**
    - **S-1 (Medium):** a removed page's visit ran up to ~800 prikk calls.
    - **S-2 (Medium):** a knowledge file that is not UTF-8 could be replaced without the moderate rung.
    - **S-3.**
  - **The architect's documents:** AZ-3 and C-3g corrected (F-3: protections limit acceptance, evaluated by `judge`).
  - **The 0.4.0 cut waits on H-1 and H-2.** G-T7 may start beside the round.
  - **For the owner at readiness:** 379 new Japanese messages in all.

- **2026-11-24 — the G-T4 – G-T6 corrections and G-T7 reviewed** (`9b8ace1`, **not pushed**). An independent review
  ran beside the architect's.
  - **H-2 – H-7, N-1, A-1 – A-6 and S-1 – S-3: Approved.** **G-T7: Conditionally Approved** (G-1: the rung and the block
    on appeal decisions and the change view; G-2: the policy page fails closed; G-3).
  - **H-1 (the one reader): Changes Requested again.** It compared only a hidden change's first 20 files, its stand-in
    tips read transclusions unchecked, the indexes at a proposal's base bypassed it, and its cost grew with the hidden
    changes. These come from deciding *hidden* by comparing bytes.
  - **The J round states the rule instead:** text is hidden exactly when the change that last wrote it (following
    renames) is hidden. The check is a lookup in a derived index of writes; `Tip` is private to `tip()`; one point type
    goes through the reader for every read at a block, and the scan covers every content API.
  - **The owner's Japanese review list is ready early:** `.git-exclude/tasks/owner/0.4.0-messages-since-sign-off.md`, with
    531 new messages, 2 changed and four term questions. What changes after it is listed at readiness.
  - **Schedule:** the build-reviewed target is 2026-12-04 and the cut 2026-12-10. Both hold if the J round is approved
    by 2026-11-28.

- **2026-11-24 — the J round Conditionally Approved; G-T4 Conditionally Approved; the whole tree pushed** (`214d11f`).
  An independent review ran beside the architect's.
  - **The rule holds:** text is hidden exactly when its last writer is hidden. It is decided by a lookup in a derived
    writes index, at constant cost, and no read gets around it. The review found no leak.
  - **The L round** (beside readiness):
    - **L-1 (Medium):** the fallback across views ran per request.
    - **L-2 – L-12 (Low, Nit):** gaps in the gate per call site, fail-closed defaults, and a distinct *cannot be checked
      yet* answer.
  - **R-5, readiness, is assigned** (handoff 006). From it on, V19 is frozen.
  - **The build is reviewed ten days before its target** (2026-12-04). The cut target stays 2026-12-10.

- **2026-11-24 — the owner: the release title is the bare version** (*"Yes on both"*). The architect retitled the GitHub
  releases 0.1.0, 0.2.0 and 0.3.0 to `0.1.0`, `0.2.0` and `0.3.0` the same day. `release.yml` changes at R-5 (handoff 006,
  item 9), matching prikk and planeter. The signed tag's message is unchanged.

- **2026-11-24 — the owner reviewed 0.4.0's Japanese** (531 new and 2 changed messages) and **accepted them**. The terms
  are 閲覧者, 申し立て and 非表示, and 管理者 is kept, with two rulings:
  - ***wiki* is written `Wiki` in Latin letters in Japanese** (この Wiki のページ), everywhere including the 0.3.0
    messages. English keeps *wiki*.
  - **モデレーション stays,** with a short clause saying what it covers where a reader first meets it.

  Both are R-5 item 10. The messages changed after 2026-11-24 go to the owner at R-5.
  - **Item 10 is done and Approved** (`12a1b21`): Wiki in Latin letters with its spacing check, and the clause saying what
    moderation covers.

- **2026-11-25 — 0.4.0 readiness (R-5) and the L round reviewed (R-6)** (`b6d005f`, pushed). An independent review ran
  beside the architect's.
  - **Approved, with one correction round, P-1 – P-7.**
  - **The end-to-end proof on a real prikk** covers the rules, a protection, hides on all 15 surfaces and their undo,
    an appeal, a removal and its restore, and a retired claim.
  - **The upgrade from the 0.3.0 binary,** then a policy change.
  - **The map:** every criterion and every §7 item has a named test, and all 286 were found. It is now the threat
    model's **§7.5**.
  - **The soak:** 300 runs × 4, no failure. The old `rc 101` was not reproduced.
  - **D-1 (found by readiness's tests, fixed):** a bearer token could reach the web-only acts. One layer on the matched
    routes now refuses any token.
  - **P-5:** the writes index settles in the background after a hide, because a first hide in a long wiki left old
    versions *not checked yet* for minutes.
  - **The next prikk letter is drafted** (PK-49's order, PK-50 `show`'s cost, our cases for prikk's 0.59.0 trust round):
    `.git-exclude/upstream/prikk/send/draft/2026-11-25-a-recovery-order-show-cost-and-our-cases-for-the-trust-round.md`.
  - **For the owner:** the Japanese delta list (`.git-exclude/tasks/owner/0.4.0-messages-since-2026-11-24.md`: 20 new, 3
    changed, 1 removed, and 184 *Wiki* spellings as one line), and the letter.
  - **CI 45512105485 on `198bb2d`:** one test failed on its first attempt (two `free_port()` calls gave the same port: a
    test race, now P-8). It was green on the rerun of the failed job.

- **2026-11-25 — the owner reviewed and accepted the Japanese changed since 2026-11-24**
  (`.git-exclude/tasks/owner/0.4.0-messages-since-2026-11-24.md`). **Every Japanese message of 0.4.0 up to `b6d005f` is
  now the owner's.** Anything the P round or the candidate adds or changes is listed for the owner at R-8, in the same
  format, before the cut.

- **2026-11-25 — the P round (P-1 – P-8) Approved** (`d901c57`, pushed). An independent review of the background builder
  ran beside the architect's.
  - **The writes index builds in the background:** after a hide in a 2,000-block wiki it reaches the tip in about 99 s
    with no reader, and the hide's own POST went from 1.9 s to 0.15 s.
  - **A governance file in another view is refused at proposing.**
  - **The end-to-end proof** gains an export, *show hidden content* and a decline by a hide.
  - **The soak:** 100 more runs on the final tree, all green. RR-16 records the one unexplained failure of 2026-11-21,
    not reproduced in 480 runs.
  - **The Q round, small, before the candidate:** Q-1 – Q-4 in the builder, Q-5 one message reworded, Q-6 the last
    Japanese list.

- **2026-11-25 — the owner sent the prikk letter, and prikk replied the same day** (`.git-exclude/upstream/prikk/receive/2026-11-25-reply-recovery-order-show-cost-and-the-trust-round.md`;
  ledger v1.13).
  - **PK-49:** our recovery order is sound; `seal` alone would do both steps.
  - **0.59.0 changes `doctor`'s wording for that state.** Recovery reads the old wording word for word, so at the 0.59.0
    re-baseline it would stop (fail closed) until it reads the new words. That is a re-baseline action, not a 0.4.0
    defect.
  - **PK-50:** `show` starts from the nearest checkpoint in 0.60.0, and our range ask is input to their 0.59.0 JSON
    round.
  - **PK-34:** our four key cases are input to their 0.59.0 trust round, whose design comes to us before anything is
    built.

- **2026-11-25 — the Q round (Q-1 – Q-6) Approved** (`52ab5ab`, pushed). 4,039 tests on each prikk the gates run.
  - **The background builder's pause is a whole pause** under traffic.
  - **An append to the writes index is checked against its generation inside the store's own transaction.**
  - **One time budget for a request that reads many things** (a diff, a rollback, a page and its inclusions).
  - **Failures at a task's end and at start-up are said** in one line each.
  - **`moderate.tip_unchecked` is reworded** for both causes. It is the one Japanese message changed since the owner's
    last list.
  - **R-7, the candidate, is assigned:** the version and the CHANGELOG heading only.

- **2026-11-25 — R-7, the 0.4.0 candidate, Approved** (`d622060`, pushed). It changes the version and the CHANGELOG
  heading only, and gives 4,039 tests on each prikk the gates run. **On the 0.54.0 floor too**, over the whole workspace
  (R-8). The architect corrected one sentence of the lead: the index is built in the background.
- **2026-11-25 — prikk corrected its reply:** `ref complete` needs the maintainer key too. That is what inklkunn already
  assumed, so nothing changes. Ledger v1.14.

- **2026-11-25 — the release rehearsal passed** on `395a769` (run 45607276088: gates, binaries and images for both
  architectures, manifest; crates and release skipped, as in a rehearsal). CI 45607255291 passed.
- **2026-11-25 — the owner authorized the 0.4.0 cut** (*"All approved."*). That covers the last Japanese list (one
  changed message, `moderate.tip_unchecked`), the lead's Japanese statement, and cutting now. The CHANGELOG heading is
  dated the day of the cut, 2026-11-25 (the target was 2026-12-10). The architect tags `0.4.0` and runs the release.

- **2026-11-25 — 0.4.0 released** (M4: governance and moderation), fifteen days ahead of the target. The tag `0.4.0` is
  signed by the owner's git configuration, on `162f0cc` (CI 45611096528 green). Release run 45613533033 is green on its
  second attempt (https://github.com/prikk-vcs/inklkunn/releases/tag/0.4.0, titled `0.4.0`).
  - **The first attempt failed while pushing the arm64 image:** ghcr answered `unknown blob` after the image had been
    built and had passed its confinement check. amd64 was cancelled while building. Nothing was pushed under a tag
    and nothing was released. Rerunning the failed jobs on the same tag passed: gates, both binaries, both images
    confined, attestations, manifest, release.
  - **crates.io was not published:** there is no `CARGO_REGISTRY_TOKEN`, as before.
  - **Verified by the architect as a reader would** (`docs/RELEASING.md`):
    - the tag's signature;
    - the x86_64 tarball's checksum and its SLSA provenance attestation;
    - `inklkunn --version` names 0.4.0 at `162f0cc`;
    - `ghcr.io/prikk-vcs/inklkunn:0.4.0` pulls anonymously as a manifest list of amd64 and arm64, and runs as 0.4.0
      with prikk 0.54.0;
    - **the joined tag `:0.4.0` verifies its attestation**, as do `0.4.0-amd64` and `0.4.0-arm64`. 0.3.0's
      recorded gap is closed.
  - **Next:** the architect drafts the 0.5.0 plan and brings it to the owner. The prikk 0.59.0 re-baseline waits for
    prikk 0.59.0.

- **2026-11-25 — crates.io: 0.4.0's crates cannot be published as tagged** (checked at the owner's question, with a
  dry run of the tag).
  - **The blocker:** four crates list themselves as dev-dependencies with a version, and the signer and the core list
    each other. Cargo keeps those in the published manifest.
  - **Also:** no crate carries the licence's text (Apache-2.0 §4(a)).
  - **Measured:** with only those dev-dependencies changed, all nine package and verify.
  - **The rehearsal never ran this step,** so nothing showed it.
  - **Proposed in the 0.5.0 plan (P-4):** fix it now, rehearse `cargo publish --workspace --dry-run`, and publish from
    0.5.0, with the owner's registry secret.
- **2026-11-25 — the 0.5.0 plan proposed** (`docs/releases/0.5.0-plan.md`). It is written from an inventory of the tree
  against IX-1 – IX-9: most of M5 exists, and the core missing piece is a bundle import with its history, which
  MediaWiki and BookStack need through wiki-commons' converters.

- **2026-11-25 — the owner authorized the 0.5.0 plan** (*"Your recommendations and directions are authorized."*), with
  P-1 – P-5 as recommended. The scope is frozen.
  - **R-0 (M63, the crates made publishable) is assigned** in the maintenance handoff.
  - **R-1, RFC 007,** is the architect's (target 2026-11-27).
  - **The target cut is 2026-12-15.** The owner adds the `CARGO_REGISTRY_TOKEN` secret before it.

- **2026-11-25 — RFC 007 proposed** (`rfcs/proposed/007-interchange-and-api.md`; 0.5.0's R-1, two days ahead).
  - **The import:** `wiki import-bundle` into a wiki with no pages. One source revision is one block, so the read path
    and RFC 006's hiding are unchanged. Authors are data, licences are checked by wiki-commons' matrix, checksums are
    required, and the wiki stays closed until the import has finished.
  - **Found while writing it:** 0.4.0's export claims fidelity level 3, but its history lines lack the history record's
    `rev` and `at`, and carry no revision's text (D-7 fixes it).
  - **The cap on a history's length** is prikk's per-block cost (PK-50), measured at R-4.

- **2026-11-26 — RFC 007 accepted by the owner** (*"Your recommendations are accepted."*, Q-1 – Q-5 as recommended;
  `rfcs/accepted/007-interchange-and-api.md`). The owner asked for a careful check against the philosophy, which made
  eight refinements before acceptance:
  - **the import creates its wiki,** which appears only when complete. There was no way to remove what a killed
    import left: `wiki discard-unfinished` is now that person's act;
  - **the new wiki takes the bundle's licence,** so nothing is relabelled. A MediaWiki bundle declares none, and the
    admin declares it, which is said;
  - **the source's date and the import's are labelled apart,** the source is shown as text, a source's name is never a
    local account, and imported changes are not participation;
  - **checksums are verified when present,** their absence is said, and there is no bypass flag;
  - **a forged time cannot reorder a page's own history;**
  - **the report lists the interwiki prefixes the map lacks;**
  - **`rev` is the block id,** and the CHANGELOG says the export's history changed shape;
  - **the new lists show what the same person's pages show.**

  Also folded: **threat model v0.5** (T-5 rewritten with C-5a – C-5h; C-15g, C-15h, C-17k, INV-13's surfaces,
  RR-17), and **IX-4 amended** (rate-limit headers wait for the IETF's RFC). **The handoff is written**
  (`rfcs/handoffs/007-interchange-and-api/interchange-handoff-v1.md`). **I-T1 is assignable now,** beside M63. R-2
  and R-3 are done three days early.

- **2026-11-26 — M63 Approved, and I-T1 Conditionally Approved** (`f024dd6`, `3caaf75`, pushed). 4,052 tests on each
  prikk the gates run. One recovery test failed once under load on 0.58.0 and passed 6 times alone (X-10).
  - **M63:** the crates package and verify, and the rehearsal proves it. Publishing happens at 0.5.0's cut, with the
    owner's secret.
  - **I-T1:** the export's history is wiki-commons' history records, with every revision's text read through the one
    reader. An independent review found no way for hidden content to leave.
  - **Corrections X-1 – X-10.** The two Medium ones: one revision that no index can attribute must not block every
    export (withhold its text, say so), and a record's time is the sealing time, not the day of the export.
  - **I-T2 is assigned.**

- **2026-11-26 — I-T1's corrections (X-1 – X-10) Approved** (pushed up to `1b8e2c0`). 4,121 tests on each prikk the
  gates run.
  - **An unattributable revision is now withheld, said and counted,** instead of refusing every export.
  - **A record's time is its sealing time,** or the source's for an imported change.
  - **X-10 found a real Low defect in recovery:** a process of another session that exits mid-scan was counted as a
    foreign tool. It is fixed.
  - **I-T3 is assigned.**
- **2026-11-26 — B-1, found by the architect after M63's approval: `release.yml` does not load on `main`** (an
  unquoted `: ` in a step name; push run 45721720894, no job). No rehearsal or release can start until it is fixed,
  which comes first, alone.
  - **Process lesson:** the architect rehearses every change to `release.yml` before approving it.

- **2026-11-26 — B-1 Approved, on a rehearsal run** (45750463743, every job green, with M63's publish dry run passing
  on CI; a temporary branch, since deleted).
- **2026-11-26 — I-T2 – I-T3 (the import's plan, report and replay): Changes Requested, for one High** (`997e585`,
  **not pushed**). 4,155 tests on each prikk the gates run, and 393 self-skips.
  - **An independent review found the rest sound:** no message can be forged, no path escapes, nothing is served
    before completion, and nothing is removed beyond scope.
  - **V-1 (High):** a removed page's history was never checked for its licence.
  - **V-2:** the replay must check every file it reads against the plan.
  - **V-3:** the plan's own cost must be bounded first.
  - **V-9:** the words must say *the wiki it was imported from*, not *source*, which is a claim's source.
  - **Decided:** the revision cap's default is 1,000.
  - **I-T4 – I-T6 may start beside the round.** B-1 is pushed with it.

- **2026-11-26 — the V round Approved (so I-T2 and I-T3 are approved), and I-T4 – I-T6 Conditionally Approved**
  (`c3daaac`; 4,267 tests on each prikk the gates run, and 402 self-skips).
  - **The independent review** found V-1, V-2 and the import-only governance guard real and complete, and no leak
    through the map, the new lists, the feed or the `Link` header.
  - **W-1 – W-10.** The two Medium ones:
    - one wiki, one interwiki map, read from the default view's tip;
    - the policy form edits the map, never as raw YAML.
  - **Pushed with B-1 once the rehearsal of this exact tree passed.**

- **2026-11-26 — the W round Approved: RFC 007's build is complete** (`fb56b74`; 4,337 tests on each prikk the gates
  run, and 405 self-skips).
  - **W-7's deviation is confirmed:** the URL standard reads `%2E%2E` as `..`, so a title with a dot segment is no
    interwiki link.
  - **Readiness (R-5) is assigned,** with Y-1 – Y-3 (the broken-map repair end to end, doc words, an unused parameter).
  - **The threat model's C-5c and C-5d now say *the wiki it was imported from*.**
  - **Recorded for the next migration:** the proposal windows' indexes (W-9).

- **2026-11-27 — 0.5.0 readiness (R-5) reviewed (R-6): Approved, with one correction round, Z-1 – Z-5** (`30f94ea`;
  4,346 tests on each prikk the gates run, and 413 self-skips; the upgrade from the 0.4.0 release binary ran in all
  four).
  - **The map's 167 test references were verified,** and the threat model's **§7.6** is written from it.
  - **Z-1 (Medium):** a wiki with claims must round-trip. Knowledge comes in at the end, and statuses, which only a
    curation sets, are not imported.
  - **Out of 0.5.0, said plainly, and first in the next plan:** attachments are not served by any route, so an imported
    page's images do not show.

- **2026-11-27 — the Z round Approved** (`00e171e`; 4,378 tests on each prikk the gates run, and 423 self-skips).
  - **A wiki with claims round-trips:** knowledge comes in last, and what only a curation sets is not imported, and
    said.
  - **A real `SIGKILL`** of a running import is proved.
  - **No route imports.**
  - **The release notes now say** that attachments are not served yet.
  - **Z-6 (a retired claim or source is left out and said) comes with R-7, the candidate.**

- **2026-11-27 — Z-6, Z-7 and R-7, the 0.5.0 candidate, Approved** (`4772590`, pushed). 4,395 tests on each prikk
  the gates run, and 427 self-skips. **R-8 is done on it:**
  - **the 0.54.0 floor over the whole workspace:** 4,395 passed, with the 0.2.0, 0.3.0 and 0.4.0 upgrade tests run;
  - **the release rehearsal:** run 45938330445, green on the first attempt, with Z-7's push retry in place.

  **The cut is proposed to the owner.**

- **2026-11-27 — the owner authorized the 0.5.0 cut** (*"Authorized."*).
  - **The Japanese list and its five terms are accepted as recommended:** バンドル, チェックサム, インポート元,
    Wiki 間リンクの対応表, 接頭辞.
  - **The crates:** the owner publishes them by hand, once, after the release, and Trusted Publishing on crates.io then
    becomes available. So the release's crates step skips, as it does without a token.
  - **The CHANGELOG heading** is dated the day of the cut, 2026-11-27 (the target was 2026-12-15), and the lead's Japanese
    sentence says the review was done.
  - The architect tags `0.5.0` and runs the release.

- **2026-11-27 — 0.5.0 released** (M5: interchange), eighteen days ahead of the target. The tag `0.5.0` is signed by
  the owner's git configuration, on `0229025` (CI 45946035576 green). Release run 45947790876 is green **on its first
  attempt**: gates, both binaries, both images confined and pushed (Z-7's retry in place, none needed), attestations,
  the manifest, and the GitHub release (https://github.com/prikk-vcs/inklkunn/releases/tag/0.5.0, titled `0.5.0`, with
  `wiki-commons.yaml` attached).
  - **The crates step skipped,** as decided: the owner publishes the nine crates by hand from the tag, and Trusted
    Publishing follows.
  - **Verified by the architect as a reader would:**
    - the tag's signature;
    - the x86_64 tarball's checksum and its provenance attestation;
    - `inklkunn --version` names 0.5.0 at `0229025`;
    - the attached `wiki-commons.yaml` says `subject.version` 0.5.0;
    - `ghcr.io/prikk-vcs/inklkunn:0.5.0` pulls anonymously as a list of amd64 and arm64, and runs as 0.5.0 with prikk
      0.54.0;
    - the joined tag and both architectures' tags verify their attestations.
  - **Next:** the architect drafts the 0.6.0 plan. Recorded for it:
    - **attachments served (the content origin), first;**
    - the operations work (backup and a rehearsed restore, the removal procedure, IS-15's `recover`, observability);
    - a claim citing a retired source;
    - the proposal windows' indexes (W-9);
    - the import notice on the page view;
    - the glossary's five 0.5.0 terms marked as ruled;
    - Trusted Publishing in `release.yml`.

- **2026-11-27 — the 0.6.0 plan proposed** (`docs/releases/0.6.0-plan.md`). It is written from an inventory of the
  tree.
  - **No route serves an attachment,** and the app's CSP would block one from the content origin.
  - **There is no backup or restore command.**
  - **Health checks nothing,** and there are no counters.
  - **There is no deployment guide.**

  Scope: attachments served (RFC 011, with signed addresses for restricted wikis, closing IS-18); backup, a rehearsed
  restore and observability (RFC 012); the guide; and R-0's small items. The permanent removal procedure is 0.7.0, by
  itself.

- **2026-11-28 — the 0.6.0 plan revised after the philosophy check the owner asked for** (six refinements):
  - **every served attachment can be taken down,** by a removal proposal and by a hide at the tip. Without it an imported
    image could be stopped by no one: proposals refuse paths outside `pages/`, and the tip rule refuses the hide;
  - **the backup is one archive,** to a file or to standard output for an encryptor, owner-readable only, and says what it
    holds;
  - **the backup never migrates the store;**
  - **the W-9 indexes are made at open with no version change,** so 0.6.0 has no migration and 0.5.0 still opens the store;
  - **a missing key store is said plainly,** with the way back;
  - **the deployment guide says first** that a public deployment still waits for 0.7.0 and the reviews.

- **2026-11-28 — the owner authorized the 0.6.0 plan** (*"All your revised recommendations are accepted."*), with P-1 –
  P-5 and the six refinements. The scope is frozen.
  - **R-0 (M64 – M68) is assigned** in the maintenance handoff.
  - **R-1 (RFC 011, attachments and the content origin; RFC 012, backup, restore and observability)** is the architect's
    (target 2026-11-30).
  - **The target cut is 2026-12-18.**

- **2026-11-28 — RFCs 011 and 012 proposed** (0.6.0's R-1, two days ahead).
  - **RFC 011:**
    - attachments are served on the content origin, at the tip, through the one reader;
    - a file's type comes from its bytes checked against its name;
    - SVG is inline only under the sandbox;
    - embeds resolve, and the application's CSP opens for images only;
    - a restricted wiki is reached by stateless ten-minute signed addresses (no migration), which closes IS-18;
    - an attachment page shows the licence;
    - takedown by a removal proposal, and by a hide at the tip;
    - the export leaves a hidden attachment out.
  - **RFC 012:**
    - a backup copies each repository byte for byte under its lease, because `prikk archive` refuses files over
      256 MiB and lands views under `remotes/`, and prikk verifies the copy;
    - the store goes in as a `VACUUM INTO` snapshot and the key store as its sealed records, never the secret;
    - one tar archive, to a file or to standard output;
    - a restore into an empty directory refuses anything that does not verify;
    - the rehearsal is a test;
    - health says only `ok` or `degraded`;
    - `status` names a missing key store;
    - logs carry no content, and counters go in a status file;
    - the guide says first what it is not for.

- **2026-11-28 — RFCs 011 and 012 accepted by the owner** (Q-1 – Q-4 each as recommended), after three checks against
  the owner's philosophy: the architect's, a second against the code, and an independent review that found the
  change-wide hide could never reach an import's image (now a per-file hide) and that a checksummed manifest stops
  accidents, not tampering (now an HMAC under the secret). **Threat model v0.6** folded (C-4c, C-6d, C-6e, C-15i,
  INV-13, RR-14 closed; T-19 with C-19a – C-19e; RR-18). **Handoffs written:**
  `rfcs/handoffs/011-attachments-and-the-content-origin/attachments-handoff-v1.md` (A-T1 – A-T5) and
  `rfcs/handoffs/012-backup-restore-and-observability/operations-handoff-v1.md` (O-T1 – O-T6). **Order for the dev
  team:** R-0 (M64 – M67), then M69, then handoff 011 first, 012 beside it. 0.6.0's plan is four days ahead.
- **2026-11-28 — prikk answered our letter the same day** (ledger v1.15, amended): `log --after <block-id>` taken into
  RFC 174 as we asked, so the writes index can replay once per increment; RFC 172 accepted (stage 1 serves our cases;
  stage 2 is planeter's, not needed by us). Nothing promised for a version; no answer due.
- **2026-11-28 — prikk 0.59.0 released, and two design letters received** (ledger v1.15).
  - **PK-51:** no JSON changes, and texts that inklkunn parses changed. On `main`, 18 of 4,395 tests fail on 0.59.0, all
    fail-closed: the interrupted seal's recommendation, the format marker, and the kill matrix. **M69, the re-baseline,
    is assigned, before RFC 011 and 012's build.**
  - **PK-52:** RFC 174 (JSON design; `log --paths` would replace the writes index's `show`s).
  - **PK-53:** RFC 172 (trust; stage 1 is what IS-15's re-keying waits for).
  - **A reply is drafted** for the owner to send. The architect's gates now run a fifth pass, on 0.59.0, and name the
    newer prikk instead of finding the one in `~/.cargo/bin`.
- **2026-11-28 — a process failure of the architect's:** a docs commit pushed from the shared working tree (16ead78)
  carried 60 of the dev team's unreviewed commits to `main`, and CI failed to compile them. No tag, release or crate
  was affected. **The owner ruled fix forward.** The architect now commits only in its own worktree and pushes through
  a guard that lists every commit first.
- **2026-11-29 — 0.6.0's build Conditionally Approved and on `main` (`c546aa77`):** R-0 (M64 – M67), M69, A-T1 – A-T5
  and O-T1 – O-T6, eight requests (`.git-exclude/reviewed/0.6.0-build-review-result.md`). The architect's gates pass
  4,689 tests on prikk 0.55.0, 0.57.0, 0.58.0 and 0.59.0 and shimmed off (470 skips, as expected), and the release
  rehearsal passed on rerun. **The N round (N-1 – N-18)** is appended to the three handoffs. Among its items:
  - a hidden file's name is shown only to moderators, on every surface, and the export manifest gives counts;
  - removing an embedded file needs the embedding page's protection;
  - restore says in its own words what a restore brings back;
  - a backup id;
  - a real pipe-and-kill rehearsal script in `release.yml`;
  - PK-93's read-back;
  - the cause of the upgrade test's connection reset.

  The local-load rule's target directory is corrected to one per tree.
- **2026-11-30 — the N round Conditionally Approved and on `main` (`f1f05d97`).**
  - **Gates:** 4,731 tests pass on prikk 0.55.0, 0.57.0, 0.58.0 and 0.59.0 and shimmed off (475 skips).
  - **Rehearsal:** 46356980575, with N-12's operations rehearsal (real pipes, a real SIGKILL), green on its first attempt.
  - **Back before R-5:** the S round (S-1 – S-4).
- **2026-11-30 — prikk 0.60.0 released** (ledger v1.17, PK-54). **31 of 4,731 tests fail on it, all fail-closed:**
  - a ninth line in `ref complete --plan-only`;
  - `refusal-v1` on stdout for a damaged marker;
  - a banner test.

  The re-baseline is **M70**. prikk 0.61.0 will refuse key ids that are not the key's own, and every inklkunn wiki uses its own labels,
  so **M71** moves new keys to prikk's id form. **A letter for the owner to send** asks whether label keys can still sign on 0.61.0.
- **2026-12-01 — M71 withdrawn.** The owner sent the letter of 2026-11-30. prikk's correction of the same day narrows 0.61.0's rule:
  it refuses only an id **in the derived shape** (`ed25519-` and 16 hex digits) that is not the key's own prefix, and a public key that
  cannot verify. **Any other label stays accepted.** Every inklkunn id starts `inklkunn-`, and the bootstrap signer's ids are the ones
  prikk itself wrote, so 0.61.0 refuses nothing of inklkunn's: **existing and new keys keep their labels.** Our letter's §1 (that new keys
  would move to prikk's form) needs no correction: prikk's letter of 2026-12-01 says the move is our choice and harmless either way. M70 stands.
- **2026-12-01 — the S round and M70 Conditionally Approved (`b6454178`).**
  - **Gates:** 4,755 tests pass on prikk 0.55.0, 0.57.0, 0.58.0, 0.59.0 and **0.60.0**, and shimmed off (476 skips). prikk 0.60.0 is
    now the test-only version in CI and the release; the floor and the image stay 0.54.0.
  - **Rehearsal:** 46609275858, green.
  - **Back before R-5:** the T round (T-1 – T-7). Its core is **T-4**, found by an independent reviewer: the retirement judge excuses
    received history that is not verified. *(Corrected 2026-12-02: not a fail-open on 0.60.0. The signer's text rule answers first,
    because 0.60.0's text names the received history as a finding; T-4 is defence in depth.)*
  - **prikk's letter of 2026-12-01** (ledger v1.20): our labels measured on 0.61.0's development build, all accepted; the no-newline
    marker sentence is fixed in 0.61.0. No reply is needed.
  - **A load rule:** compile the whole workspace before a merge (`rfcs/handoffs/README.md`, rule 8).
- **2026-12-02 — the T round Conditionally Approved (`4abcdfdb`).**
  - **Gates:** 4,773 tests pass on prikk 0.55.0, 0.57.0 – 0.60.0, and shimmed off (479 skips).
  - **Rehearsal:** 46663700328, green on its third attempt. The first was cancelled at the gates job's 36-minute limit on a runner that
    ran every test binary about twice as slowly. The second failed on a test that races its own writer (U-2).
  - **T-4 corrected:** not a fail-open on 0.60.0. The signer's text rule answers first, and T-4 is defence in depth.
  - **With R-5's first request:** U-1 (the signer's `verify` reader gets T-5's rule) and U-2 (the racy test).
- **2026-12-02 — 0.6.0's readiness (R-5, with U-1 and U-2) Conditionally Approved (`4ab62430`).**
  - **The end-to-end proof:** test R (a restricted wiki signed, taken down, backed up and restored on a real prikk), test U (the
    0.5.0 binary's store backed up and restored by this tree) and test H (degraded with 503, against a flagged wiki named by
    `status`).
  - **Gates:** 4,778 tests pass on prikk 0.55.0, 0.57.0 – 0.60.0, and shimmed off (482 skips).
  - **Rehearsal:** 46843803203, green on its first attempt; the gates job took 33.5 of its 36 minutes (V-5).
  - **Threat model:** §7.7, the verification record, written (79 references, 69 distinct tests, each found by script); §6 gains
    T-19 and C-19; RR-14 closed; RR-15 and C-19a brought to the build.
  - **C-19e corrected (V-3):** a restore takes away every session and API token, and nothing else. Accounts, passwords, grants and
    invitations are as at the backup's time. RFC 012 said more and carries a dated note.
  - **With R-7, in one request:** the V round. V-1: `status` names an unfinished restore. V-2: `wiki-commons.yaml`. V-3: no text
    may say a restore brings back no access taken away. V-4: the lead's words. V-5: job limits 50 and 40 minutes.
- **2026-12-02 — the V round and R-7 Approved as work (`7d027142`); not yet the candidate that is cut.**
  - **Gates:** 4,779 tests pass on prikk 0.55.0, 0.59.0 and 0.60.0, and shimmed off (482 skips).
  - **prikk 0.61.0 and 0.62.0 were released today, and 6 tests fail on each.** The W round, binding before the cut:
    - **W-1:** the new marker sentences;
    - **W-2:** format 9 in the format table;
    - **W-3:** a key's retirement is refused after that key closed `heads/main` (High until measured);
    - **W-4:** test on 0.62.0, and the lead says what format 9 means;
    - **W-5:** `assessed_at`.
    - **W-6:** a five-minute limit on each network step (CI run 46897519684 hung 40 minutes in `apt-get update`).
    - **W-7:** an upgrade test that timed out once on CI (run 46909606453; green on re-run): measure, then wait for the true event.
- **2026-12-03 — the W round Conditionally Approved (`72b3c6e6`).**
  - **Gates:** 4,792 tests pass on prikk 0.55.0, 0.57.0 – 0.62.0, and shimmed off (488 skips). CI tests on 0.62.0 now.
  - **W-3:** prikk 0.61.0+ refuses `trust maintainer list` in a format-9 repository on a closed current branch (re-measured by the
    architect). inklkunn now falls back to `trust maintainer check` for the keys it knows, so a stolen key cannot block its own
    retirement.
  - **The X round, binding before the cut (from an independent read of W-3):**
    - **X-1:** an exit outside 0 and 1 must never read as *adopted*;
    - **X-2:** a retirement begun under the fallback records that its list was partial, and finish never steers to abandon on a
      false claim;
    - **X-3:** say the narrowing;
    - **X-4:** smaller items.
  - **Letter to prikk drafted** for the owner (the trust list on a closed branch; we do not run `log --after`); not urgent.
  - **For 0.7.0:** a closed current branch makes `log` without `--ref` refuse with prikk's advice on every prikk.
- **2026-12-03 — the X round (X-1, X-3, X-4) Approved as work (`809a858a`, pushed with the candidate).**
  - **X-2 is ruled option A:** a field written only when a retirement began from a partial list. While such a retirement is
    unfinished, the 0.5.0 binary refuses the key record, which is the right failure.
  - **The Y round, binding before the cut:**
    - **Y-1:** X-2 as ruled;
    - **Y-2:** `verify`, `worktree-status`, `status` and `doctor` read a report only with the exit statuses measured for it.
  - **R-8** runs on the Y candidate.
- **2026-12-03 — the Y round Conditionally Approved (`df799436`; rebased and pushed with the final candidate).**
  - R-8's gates are green on it, and §7.7 was re-verified (all 69 tests found).
  - **The Z round, binding before the cut:**
    - Z-1: the narrowed sentence at a finish that read the whole list says the begin's fact;
    - Z-2: a report without its field goes with no exit;
    - Z-3: tests assert the failure they mean.
  - The Z round is the final candidate. The rehearsal runs on it. The cut stays 2026-12-18; the tag is the owner's.
- **2026-12-04 — the Z round Approved; R-8 complete; 0.6.0's code is final.**
  - `0030768f` is pushed by its sha; it is the X, Y and Z rounds, with X and Y rebased and no code changed.
  - Done on it: the architect's targeted run (prikk 0.54.0 and 0.62.0), §7.7, CI (run 47134323191), and the release rehearsal
    (run 47134507986), all green on the first attempt.
  - **The cut is 2026-12-18; the tag waits on the owner's authorization.** Before it, the owner's Japanese list (62 messages
    and two term questions).
- **2026-12-04 — the owner authorized the 0.6.0 cut** (*"Authorized for today."*).
  - **The Japanese list:**
    - the owner passed it and kept both terms (出典, この Wiki を運営している人);
    - the owner found one message unnatural and asked for every new message to be checked, English included;
    - the architect's check (`.git-exclude/tasks/owner/0.6.0-naturalness-check.md`, 22 messages) was approved.
  - **The wording round** (`8946a0bd`) changed those 22, word for word, in both catalogs. It was checked against the approved
    text, and the architect ran the web, guide and backup tests on 0.62.0; then it was pushed by its sha.
  - **The CHANGELOG heading** is dated the day of the cut, 2026-12-04 (the target was 2026-12-18). The lead's Japanese paragraph
    says the review was done.
  - The crates step skips (no token; Trusted Publishing is M68). The architect tags `0.6.0` and runs the release.
  - **Recorded for 0.7.0:**
    - comments in the source that still quote a reworded string;
    - `log` without `--ref` on a closed current branch;
    - naming the uncompared trusted keys at a narrowed finish.
- **2026-12-04 — 0.6.0 released.** The tag `0.6.0` is on `c8f995e2`. Release run 47234778133 succeeded, and the GitHub release
  was published 01:06 UTC with both tarballs checked against their `.sha256`. CI on `c8f995e2` is green. Nothing is assigned until
  0.7.0's plan.
- **2026-12-04 — 0.7.0's plan authorized** (*"Authorized with all of the recommendations of yours accepted."*;
  `docs/releases/0.7.0-plan.md`).
  - **Scope:** permanent removal and account deletion, on one rebuild of a wiki's history.
  - **The four decisions:**
    - P-1: by itself;
    - P-2: chosen through moderation's hide, one named act at a time, and run by the operator alone;
    - P-3: the prikk floor stays 0.54.0, and 0.8.0 is proposed for moving it;
    - P-4: account deletion on the same rebuild.
  - The scope is frozen. The cut target is 2026-12-28.
  - **R-0** (the maintenance package and two measurements) is handed to the dev team in the maintenance handoff. RFC 013
    follows the measurements.

- **2026-12-04 — 0.7.0's R-0 Approved** (`20118c78` on `main`; CI green, run 47275729720).
  - **M0-1:** a wiki's first change names `heads/main` in the history check, the commit, the seal and the read after it.
    prikk 0.54.0 refuses a closed current branch too, so this was never only a 0.61.0 matter.
  - **M0-2:** source comments follow the reworded messages.
  - **The measurements, for RFC 013:**
    - a rebuild of 1,000 changes takes 6 – 8 min, and of 3,000 takes 37 – 39 min, mostly from the `verify` after every seal;
    - an empty commit is refused, but a two-patch block that leaves the tree as it was seals and verifies.
  - **Next, by 2026-12-08:** M0-5 (a closed current branch said in inklkunn's words, with the way out measured) and M0-6
    (the rebuild with one `verify` at the end). RFC 013 follows M0-6.

- **2026-12-04 — prikk 0.63.0 released, and measured the same day** (ledger PK-55): 4,808 tests pass and 5 fail, each
  failing closed.
  - **New repositories are format 10**, which prikk 0.62.0 and earlier do not open.
  - **The marker sentences give new advice**, which inklkunn's reading misses.
  - **At format 10, prikk itself catches a lost trust chain.**
  - **Our letter's §1 is answered:** the trust list works on a closed current branch.
  - **M0-7** (the re-baseline, CI to 0.63.0, and the format-10 row) joins M0-5 and M0-6 in the request due 2026-12-08.
    Nothing goes to prikk now.

- **2026-12-05 — 0.7.0's R-0 complete** (the follow-up Approved: `02c6a4bd` on `main`; CI green, run 47452301008).
  - **M0-5:** a current branch closed outside inklkunn is said in inklkunn's words, with a way out that needs no key.
  - **M0-7:** the re-baseline on prikk 0.63.0. CI tests on 0.63.0, and the floor stays 0.54.0.
  - **M0-6, for RFC 013:** a rebuild of 3,000 changes takes 877 s with one `verify` at the end, against 2,210 s with one
    after every seal.
  - **Next, by 2026-12-08 (M0-8 – M0-11):**
    - a closed branch gets its own word (new Japanese for the owner);
    - an acceptance on a damaged chain is tested;
    - the damaged chain gets its own signer variant;
    - prikk's modification-time defect is assessed for inklkunn.
  - **prikk's letter of 2026-12-05** (0.63.0's release letter) is answered after M0-11, in one reply. inklkunn runs no
    `checkout`, so its warning does not touch us.
  - **RFC 013 is being written,** for the owner by 2026-12-10.

- **2026-12-05 — M0-8 – M0-11 Approved** (`a29cb2f4` on `main`; CI green, run 47467837840).
  - **A branch closed outside inklkunn is said whole:** two words (`history-blocked`, `view-closed`), and a sentence saying
    who could have closed it.
  - **A damaged chain is its own signer variant.**
  - **prikk's file-time defect is assessed:** not reached on sub-second filesystems, and a small guard follows (M0-14).
  - **Four new Japanese messages** go to the owner (`.git-exclude/tasks/owner/0.7.0-r0-naturalness-check.md`).
  - **The reply to prikk's 0.63.0 letter is drafted** for the owner. Its point for prikk: at format 10 an emptied trust
    anchor passes `verify` with no warning (measured by the architect).
  - **Next, by 2026-12-09:** M0-12 – M0-15.

- **2026-12-05 — M0-13 – M0-15 Approved** (`921aee4c` on `main`; CI green, run 47491530262).
  - **M0-13:** recovery never seals a patch queued over a cut chain, and now names it.
  - **M0-14:** the signer's file-time guard.
  - **M0-15:** recovery stops, and does not restore, over a worktree that differs after an unconfirmed seal.
  - **The dev team found that a closed `heads/main` misleads:** writes are refused as *your role …*, and the pages answer
    *no such view*. **M0-16, by 2026-12-09:** a closed view is read, never written, as prikk itself does.

- **2026-12-05 — M0-16 ruled again** (`d8757827`, `RECOVERY.md`, on `main`; CI green, run 47495893150).
  - **Serving a closed view would serve hidden text** (RFC 006 D-8 holds for open views only; measured by the dev team), so
    that ruling is withdrawn.
  - **In its place:** the rules are read from a closed default view, so *Accept* says *history blocked*. A closed view's
    page says it is closed. Two more messages join the owner's Japanese list.
  - **Recorded for RFC 013:** closed views and removal.

- **2026-12-05 — the owner approved the six messages** (M0-12, M0-16) as proposed, with 閉じる kept. The owner's lists
  moved to `.git-exclude/tasks/owner/` (`ja-review/` is gone).

- **2026-12-05 — M0-12 and M0-16 Approved** (`be4aaef2` on `main`; CI green on its second attempt, run 47514037874).
  - The six owner-approved messages are built, and the rules are read from a closed default view.
  - **CI's first attempt failed in a flaky test** of `inklkunn-fetch` (and so did `8b79e11e`'s run, which the architect did
    not watch). M0-20 finds why.
  - **Next, the last of R-0, by 2026-12-09:**
    - M0-17: *your role* is never the answer when the facts could not be read;
    - M0-18: a closed default view's remaining pages;
    - M0-19: a false line on the hide form;
    - M0-20: the flaky test.

- **2026-12-05 — M0-17 – M0-20 Approved** (`baac6b55` on `main`; CI green, run 47528174700).
  - **M0-17:** a write is never refused as *your role* when the facts could not be read.
  - **M0-18:** a closed default view's remaining pages say *closed*.
  - **M0-19:** the hide form's false line is gone.
  - **M0-20:** the flaky test's cause (`ETXTBSY`) is confirmed and fixed.
  - **R-0 closes with M0-21** (a damaged chain answers *could not be done now*, correcting the architect's ruling) **and
    M0-22** (the six other test writers settled), by 2026-12-09.
- **2026-12-06 — M0-21 and M0-22 Approved** (`b4a6f0a6` on `main`; CI green, run 47584154002).
  - **M0-21:** a damaged trust chain's refusal says *could not be done now*. The log keeps `proposal.facts-damaged`; it had
    not been logged before.
  - **M0-22:** the listed test writers are settled.
  - **R-0's product work is closed.** One test-only item, **M0-23**, by 2026-12-09: one settled stand-in writer in
    `inklkunn-prikk` (`test-knobs`), used by every writer. The architect's M0-22 list had missed `inklkunn-core`, `inklkunn`
    and the unit tests.
- **2026-12-06 — M0-23 Approved; R-0 closed** (`c6417dfb` on `main`; CI green, run 47650732932). One settled stand-in writer, 39 writers.
- **2026-12-06 — prikk 0.64.0 released and measured** (ledger PK-56).
  - It fixes the left-out edit and the switch away from a closed branch.
  - Two of our tests rested on those defects. The re-baseline is **M0-24**, by 2026-12-09, and CI stays on 0.63.0 until then.
  - The reply to prikk is redrafted as one letter answering both of their letters. It is with the owner.
- **2026-12-06 — prikk replied the same day** (ledger PK-57).
  - An emptied anchor passes only over a chain of one record.
  - A key adopted unsigned reaches as far as the first, by design.
  - Through 0.64.0 a seal onto a closed branch opens it again. 0.65.0 adds `branch reopen` and refuses that seal.
  - **M0-24 (f):** inklkunn's sentences stop claiming *prikk opens no closed one again*, after measuring what that seal does
    to a wiki.
- **2026-12-07 — M0-24 Approved** (`3c83efe9` on `main`; CI green, run 47738357551).
  - CI's test prikk is 0.64.0. The rehearsal is green, and the signer passes on 0.63.0 too.
  - Next: **M0-25** (the closed-branch sentence names the way out each prikk takes) and **M0-26** (recovery removes
    inklkunn's own temporary files), by 2026-12-10.
- **2026-12-07 — Supply chain: `serde_json` 1.0.154 → 1.0.157** (the architect's lock-only bump).
  - The advisories are RUSTSEC-2026-0649 (`RawValue` from a `Map` skips validation; inklkunn uses no `RawValue`) and
    RUSTSEC-2026-0650 (parsing a `Value` from untrusted input can overflow the stack).
  - **0.6.0 is reachable through bundle import**, which parses an imported history as `serde_json::Value`. It is an
    operator's act on a file they were given. No patch release: there are no production users, and 0.7.0 carries the fix.
  - Found by M0-25 and M0-26's rehearsal, whose gates failed only at `cargo deny`; every test had passed.
- **2026-12-07 — M0-25 and M0-26 Approved** (`946938f4` on `main`; CI green, run 47832313585).
  - **M0-25:** the closed-branch sentence names the plain switch first, and the move-aside only where prikk before 0.64.0
    refuses it.
  - **M0-26:** recovery removes the signer's own temporary files, named exactly, on the lease's word, each in the trail.
  - Next: **M0-27**, small hardening (a default that fails closed; read everything, then remove), by 2026-12-10.
- **2026-12-07 — prikk 0.65.0 released; measured 2026-12-08** (ledger PK-58).
  - A closed branch stays closed: prikk's writers refuse onto one, and `branch reopen` opens one.
  - On `946938f4` the signer and the workspace pass (4,864, 0 failed).
  - One race (a branch closed outside between the check and the seal) reads prikk's new refusal as a plain one: **M0-28**,
    with CI's test prikk 0.65.0, by 2026-12-10 alongside M0-27.
  - For the 0.8.0 plan: the floor and an inklkunn reopen. For the next letter: JSON for `commit` and `seal`.
- **2026-12-08 — M0-27 and M0-28 Approved** (`3f119299` on `main`; CI green, run 47949501879).
  - CI's test prikk is 0.65.0.
  - A write that names a closed ref is said in inklkunn's words, without prikk's advice to reopen.
  - Recovery's sweep fails closed, and reads the whole worktree before it removes.
  - Next: **M0-29** (a closed `heads/main` is not called current; one guide sentence), by 2026-12-10.
- **2026-12-08 — M0-29 Approved** (`0eed7c79` on `main`; CI green, run 48021009742).
  - A closed `heads/main` is no longer called current.
  - A rare red in the `branch switch` *inside* kill row (a kill inside prikk's own materialization; recovery's designed stop
    `interrupted-state`) becomes **M0-30**: that stop is accepted only where prikk witnesses it. By 2026-12-10.
  - For the 0.8.0 plan: whether recovery finishes an interrupted switch the signer started.
- **2026-12-08 — M0-30 Approved** (`10c7762b` on `main`; CI green, run 48057157759).
  - The kill row accepts recovery's designed stop only on prikk's own witness of an interrupted materialization.
  - A driven test makes that state every run.
  - **The maintenance chain after R-0 (M0-24 – M0-30) is closed.** Next: R-1, RFC 013, to the owner by 2026-12-10.
- **2026-12-08 — RFC 013 proposed** (`rfcs/accepted/013-permanent-removal-and-account-deletion.md`, then proposed; 0.7.0's R-1,
  two days ahead). One procedure with two entrances, the operator's, on the command line: `wiki remove` makes named
  hide acts permanent, and `account delete` (with `--imported-name`) replaces a name everywhere history carries it.
  - A plan first, and a run pinned to its digest; a holder of the text in any view or open proposal refuses it.
  - The rebuild: every view beside the old repository, only history inklkunn sealed, one recorded act, one `verify`.
  - **The store's block ids are rewritten, not translated:** a hide is found by its block's id, so translating would
    have made every hide not named stop hiding. The id map serves ids from outside; old ids answer `308` or `410`.
  - Five kill-safe phases with a per-wiki marker, `--abandon` until the store commits; no `VACUUM`.
  - It says first what it cannot reach: backups, exports and copies made before it.
  - Checked twice before the rulings; the independent review's 15 points are all taken. Two sentences of the plan
    (§2d) are corrected. Q-1 – Q-6 are the owner's (R-2, 2026-12-11).
  - **The owner: "almost accepted; verify carefully".** Each question was checked again by the architect and a second
    independent reviewer. **Q-2 changed:** a change left with nothing to write keeps its place (leaving it out would
    renumber every later change). **Q-5 changed:** a deleted member is a typed actor with a catalog label (the id's
    first 8 characters were its creation time), and an imported name is taken out, not replaced. Q-1, Q-3, Q-4 and
    Q-6 refined. Two older defects recorded for maintenance (the read path masks by name; an import's equal texts).
- **2026-12-08 — RFC 013 accepted by the owner** (R-2: Q-1 – Q-6 as recommended, three days ahead). **R-3 the same day:**
  - the RFC moves to `rfcs/accepted/`; the threat model is **v0.7** (T-20 with C-20a – C-20h; C-15b, C-15c, C-15g and
    RR-15 amended; RR-19; the controls matrix);
  - the plan's §2 corrected where RFC 013 differs (the per-wiki marker; the store's ids rewritten; no `VACUUM`; the
    message and the name taken out, not replaced; the rehearsal on 0.54.0 and the CI test prikk);
  - **the handoff** `rfcs/handoffs/013-permanent-removal-and-account-deletion/removal-handoff-v1.md`: RM-T0
    (measurements, and the two older defects) by 12-10, then RM-T1 – RM-T8 in four requests by 12-21. R-4 reviewed by
    12-22; the cut target stays 2026-12-28.
- **2026-12-10 — RM-T0 Approved** (`afa5efa3`, `eb2c098f`, with the architect's lock-only bump `b47ec040`: `serde` 1.0.229
  was yanked upstream and `cargo deny` refused it; the rehearsal on `b47ec040` is green, run 48470677212).
  - Measured on 0.54.0 and 0.65.0: **every change gets a new id**; the two-patch block over `.no-effect` seals,
    verifies and keeps **every change number**; **prikk does not catch a wrong closing order**. RFC 013 D-3, D-4 and the
    handoff are corrected in place. The new repository's current branch is the old one's.
  - Two older defects fixed: an import no longer stops on two equal texts in a row; a hidden author's accepter is
    hidden by account id, not by name (in the history and in the list of changes).
  - Next: RM-T1 – RM-T2 by 2026-12-13.
- **2027-01-01 — the owner authorized the 0.7.0 cut; the tag waits for R7-10 and R7-11, found while verifying it.**
  - **The owner:** *"Authorized. Verify carefully each of them matches my fundamental philosophy."* Before tagging, every
    claim of the release's text (the CHANGELOG lead) was checked against the code at `4144bcd8`, with one independent
    read. 36 are true.
  - **R7-10 (code).** An account deletion whose name no wiki's history carries never makes the store due for compaction.
    Its outcome says `inklkunn compact` is due, but `status` stays silent, because `status` reads only a removal's store
    rewrite. The fix: the deletion records the same fact, the due sentence names what made it due, and tests cover it.
    V20 may be corrected in place, since it is unreleased.
  - **R7-11 (text).** The lead:
    - names `--imported-name -` with its command, `wiki remove`;
    - quotes the pages' own words (*Removed for good*, *former member*);
    - says what `--finish` and `serve` complete;
    - says where the list is given;
    - measures a near copy in characters, and also uses *characters* in `NOT_REACHED`;
    - names the appellant's id;
    - says the Japanese was approved in turns.

    SECURITY.md:325 is corrected the same way.
  - **Next:**
    1. the dev team's round (`0.7.0-cut-verification-review-request.md`);
    2. the architect's review, rehearsal and push;
    3. CI;
    4. the release commit and the tag, under the owner's authorization of 2027-01-01.
- **2026-12-31 — P73 approved and on `main` (`6ef5ff60..26a092b4`).**
  - **The change:** every `log` call's arguments come from one function, with `--positions` from prikk 0.73.0 on. An
    unknown version gets today's arguments, and nothing is retried.
  - **The tests:** stand-in prikks of 0.72.0 and 0.73.0 are read through the driver and the signer, using prikk's own
    documents as test data.
  - **The rehearsal (run 52886496559) is green:** 10,422 tests passed; `EXPECTED_SKIPS` 564 is measured.
  - **R7-5 accepted:** five more soak passes on 0.72.0. That makes ten in a row on both prikks, and G-12 is closed.
  - **Found while reading:** the operator's guide still says *tested with prikk 0.63.0* (R7-7). It should also say to
    restart the server after changing prikk, since the server reads prikk's version at start (R7-8). Both come with
    R7-6.
  - **Next:**
    1. the owner's rulings on the fourteen messages;
    2. R7-6 – R7-8;
    3. R-8, the rehearsal and the cut proposal;
    4. R-9.
    
    P73-3, the rehearsal on prikk's 0.73.0 candidate, runs when prikk says the candidate exists.
- **2026-12-30 — prikk's reply on `log`: decided for 0.73.0 (PK-68).**
  - **What prikk decided:**
    - plain `log` becomes the whole line (`log-report-v2`);
    - `log --positions` keeps `log-report-v1` byte for byte;
    - prikk tags 0.73.0 only after inklkunn reads its candidate.
  - **The handoff for the `log` positions, in 0.7.0 before the cut**
    (`rfcs/handoffs/010-upstream-and-supply-chain-maintenance/maintenance-2026-12-prikk-log-positions-handoff-v1.md`):
    - `--positions` from 0.73.0, chosen by the running version, in one function for the three `log` calls;
    - a stand-in test with prikk's documents.
    
    It comes after R7-4 and R7-5, and before or with R7-6.
  - **On the candidate:** the architect's rehearsal and probes, then the owner's short letter to prikk.
- **2026-12-30 — R-7, the 0.7.0 candidate, reviewed (R-8): approved as work.**
  - **The tree:** `db34c785`, four commits:
    - R7-1, the second plan's comparison as one function, with a unit test (it closes §7.8's C-20c GAP line);
    - R7-2, a no-wildcard match over the reasons a history cannot be read;
    - R7-3, the API test asserting that nothing is made;
    - version 0.7.0, `## [0.7.0]` with no date, and `wiki-commons.yaml`.
  - **The rehearsal (run 52738474001) is green:** 10,414 tests passed; `EXPECTED_SKIPS` 564 is measured; the binary says
    0.7.0; the removal ran in the image.
  - **The five soak passes of the kill matrix passed on the floor.** Five more are asked on 0.72.0 (R7-5).
  - **On `main` (`9a4b784c..d83cc1cb`):** the dev team rebased on `9a4b784c` (R7-4). That is documents only, `range-diff`
    shows the four commits equal, and no second rehearsal is needed.
  - **Before the cut:** the owner's rulings on the fourteen waiting messages, then R7-6 to apply them, then R-8's
    rehearsal and the cut proposal.
  - **The prikk letter on `log`** was sent by the owner the same day.
- **2026-12-30 — prikk's letter: `log` can leave out blocks; a change planned for 0.73.0 (ledger PK-68).**
  - **What prikk found:**
    - A branch made from `heads/main` lists nothing before the block it was made at.
    - After an `--adopt` import of a merge, the other side's blocks are not listed.
  - **prikk's plan:** walk to the root, with `null` positions for blocks that never were one.
  - **For inklkunn:**
    - The first case is every view inklkunn makes, and the removal's reader is built on it.
    - The other cases never arise: inklkunn makes no merges and adopts nothing.
    - `ref_state_id` and `update_seq` are required fields for us. Under the plan, every read of a forked view would
      stop, failing closed: history pages, the reconciliation and every removal plan.
  - **The answer is drafted for the owner** (`.git-exclude/upstream/prikk/send/draft/`). It answers the three questions
    and asks prikk to keep `log-report-v1`'s meaning and put the walk under a new schema name.
  - **No dev work:** 0.7.0 is right on prikk 0.54.0 – 0.72.0. R-7 goes on.
- **2026-12-30 — R6-1 – R6-8 approved and on `main` (`16e98982..a3fb8f08`); threat model §7.8 written.**
  - **The rehearsal of `a3fb8f08` (run 52716698211) is green:** 10,412 tests passed; `EXPECTED_SKIPS` 564 is measured.
    The operations rehearsal now removes an imported author's name in the built image, confined, and serves the rebuilt
    wiki (R6-6). Every release rehearsal does that from now on.
  - **The program changed in one sentence:** the *not in force* refusal names its next step. Everything else is tests:
    - the wiki's own refusals on a real prikk;
    - the re-plan inside the run;
    - the account deletion's two kill points;
    - the reserved path refused to writers;
    - a table that every refusal names its way forward or says it has none yet.
  - **§7.8 of the threat model** (G-13) names the tests for C-20a – C-20h. All of them were found in the tree at
    `a3fb8f08`, and five GAP lines are kept.
  - **The dev team's two points:**
    - the digest comparison becomes one function with a unit test (R7-1);
    - the format-11 sentence stays as P69-3 ruled.
  - **Next: R-7, the candidate.** First R7-1 – R7-3, then:
    - the version and the heading;
    - `wiki-commons.yaml`;
    - the owner's message rulings;
    - the five soak passes.
  - **Then:** R-8 (the architect), then R-9 (the owner).
- **2026-12-30 — R-5, readiness, reviewed (R-6): changes requested, R6-1 – R6-8.**
  - **What readiness found:** a run of the release build in a container found that `wiki remove` and `account delete`
    did not make the seed directory, a tmpfs that is gone after a reboot. The run refused cleanly and changed nothing.
    It is fixed.
  - **The rehearsal of `28b1f025` (run 52674456494) is green:** 10,398 tests passed, and `EXPECTED_SKIPS` 560 is
    measured.
  - **RM-V1 is on `main` on its own** (`bbb408da`): the jobs' time limits are 75 and 90 minutes. The gates job took 41.
  - **Asked before the cut:**
    - real-prikk tests of the wiki's own refusals;
    - the re-plan inside the run;
    - the account deletion's two untested kill points;
    - the reserved path named by a proposal or the API;
    - a table test that every refusal names its way forward;
    - a removal step in the release rehearsal's image run;
    - Part B brought up to date;
    - two edits to the lead.
  - **The architect's naturalness read** of the fourteen waiting messages is on the owner's list:
    - the recommendation for the operator's word is このサーバーの管理者, the word the released catalog uses;
    - *for good* stays on the person's own page.
  - **Next:** the corrections, then R-6 again with the threat model's §7.8, R-7 (the candidate, with the five passes of
    the kill matrix and the owner's message rulings), R-8, R-9.
- **2026-12-30 — RM-U1 – U2 and P72 approved and on `main` (`d307a894..5026a005`). R-4, the build in rounds, is complete.**
  - **The rehearsal (run 52640453842):** the first attempt was cancelled at the gates job's 50-minute limit, with the
    first pass already green on 0.72.0. The second attempt is green: 10,386 passed, and 557 measured.
  - **RM-U settled one author rule:** a hide of the proposer is proposal-wide, by one earliest-seal function the reader
    and the plan share. The comparison of a stored copy leaves out only the trailer lines.
  - **P72:** prikk 0.72.0's marker advice is read; format 12 is in the table; CI's test prikk is 0.72.0.
  - **RM-V1, before the cut:** the gates job's first pass took 20 – 38 minutes this week against a 50-minute job, and
    CI's build 35 – 37 against 40. The tag's own release run is the same job, so the limits are raised as R-5's first
    commit.
  - **Next: R-5, readiness (dev team),** then R-6 (architect), R-7 (the candidate), R-8 (the rehearsal and the cut
    proposal), and R-9 (owner: the Japanese list and the cut).
  - **On the 0.8.0 list:**
    - a proposal sealed more than once, a state no flow makes: refuse it where it is written, or make the export and the
      plan follow the reader;
    - the boundary gate reading `[features]`.
- **2026-12-29 — RM-T7 – RM-T8 approved and on `main` (`477d10a8..7e734109`, 18 commits).**
  - **How it got there:** two more rounds after the first review. RM-R fixed RM-R1 – R8; RM-S fixed the rehearsal's three
    (RM-R9 – R11) and RM-S1 – S5. Each round had an independent read.
  - **The last rehearsal (run 52527010657) is green,** and `EXPECTED_SKIPS` 557 is measured.
  - **What the rounds settled:**
    - a removal reaches exactly what the hide masks, by one function the reader and the plan share;
    - a stored copy of a message is changed by structure, by the one builder the rebuild uses, and a second deletion
      takes the second name out;
    - the author part of a hide is proposal-wide;
    - the binary's manifest names no signer crate.
  - **RFC 013 D-10** now lists the three lines the program prints and the RFC did not have.
  - **Next:** RM-U1 – U2, two edges neither reachable today: the comparison leaves out only the trailer lines, and one
    author rule holds for a proposal sealed twice. Then P72, then R-4, then the cut.
  - **For the owner:** the 13 Japanese messages of RM-T5 – T6 and `moderate.still_held` (RM-T7) await your review,
    with the two questions on the list.
- **2026-12-29 — prikk 0.72.0 measured (PK-67): maintenance handoff P72.**
  - **What changed for inklkunn:** format 12 exists, made only by `prikk format upgrade --to 12`, and the two marker
    errors name it. inklkunn reads those errors word for word, so on 0.72.0 a damaged marker is read as a plain refusal:
    recovery says *could not be checked* where the wiki should be flagged. Nothing is written.
  - **Measured:** a rehearsal of `main` with the test prikk 0.72.0 (run 52464443633): 5,168 passed, 5 failed, all that
    sentence.
  - **P72** (`rfcs/handoffs/010-upstream-and-supply-chain-maintenance/maintenance-2026-12-prikk-0.72.0-handoff-v1.md`):
    the new advice read word for word, format 12 in the format table, CI's test prikk 0.72.0. Its own push, after
    RM-T7 – RM-T8 and before R-4.
  - **The order to the cut:** RM-S (RM-T7 – T8) → P72 → R-4 → the cut, when the owner authorizes the tag.
  - **On the 0.8.0 list, with the floor move:** read the marker refusals by prikk's id `damaged-repository`, not by the
    advice that grows with each format; a format-12 wiki where the operator used `trust author retire` or
    `sync unaccept` by hand. No answer to prikk is needed.
- **2026-12-29 — RM-T7 – RM-T8 reviewed (an independent read): changes requested, RM-R1 – RM-R8.**
  - **The rehearsal found two faults in the removal, both fixed in the round:**
    - F1: a run that hid an author with a second change abandoned itself;
    - F2: a wiki with a closed view could not be removed from.
  - **Blocker RM-R1:** a hidden summary of an accepted change is masked on the proposal but stays in the store after a
    removal.
  - RFC 012 D-9 is corrected: the guide's first lines no longer list the removal.
  - **For the owner** (no decision asked): the dev team found `/tmp` (tmpfs, 30 GB) full on 12-28, 28 GB of it under
    other Claude sessions' scratchpads (`/tmp/claude-1000/s/*`). A rehearsal failed on *disk full*. On 12-29 it was at
    44 %. Neither inklkunn's sessions nor their files are the cause; the dev team now uses `~/.pgtmp/inkl-tmp`.
- **2026-12-28 — RM-T5 – RM-T6 approved and on `main` (`3df0fd7a..6e0091f4`, 53 commits).**
  - **How it got there:** after RM-M, four more rounds, RM-N to RM-Q. Each had fresh independent reads, and each
    head was rehearsed. The last rehearsal (run 52271171349) is green, with `EXPECTED_SKIPS` 555 measured.
  - **What the rounds settled:**
    - a removal reaches an accepted proposal's change (RFC 013 D-1 corrected, `4d1b6c7b`);
    - each wiki is planned and rebuilt under its own lease;
    - one predicate, an exhaustive classification of refusals, decides that a wiki holds no deleted person's name,
      both before step 1 and after it;
    - step 1 leaves a proposal whose acceptance is under way;
    - inbox events record the comment that caused them.
  - **prikk 0.71.0 measured (PK-66):** no sentence inklkunn reads changed. CI's test prikk is 0.71.0 (RM-P7).
  - **The Japanese messages:** 13 are on the owner's list
    (`.git-exclude/tasks/owner/0.7.0-messages-since-0.6.0.md`), with two questions: the word for the operator, and
    *for good* on the person's own page.
  - **Next:** RM-T7 – T8, then R-4, then the cut, when approved and when the owner authorizes the tag.
- **2026-12-27 — RM-T5 – RM-T6 reviewed (two independent reads): changes requested, RM-M1 – RM-M17.**
  - **Two blockers:**
    - clearing a hidden author's link made the masks stop matching, so a removal named the person again;
    - a wiki read as not naming a deleted account was recorded done without a second read after step 1.
  - **D-9 not followed in three places:**
    - the former member's label was stored as English words, not rendered from the mark;
    - step 1 was not one transaction;
    - the store's message copies were not read.
  - The order is RM-M, then RM-T7 – T8, then R-4, then the cut.
  - **No calendar date** (owner, 2026-12-27): the cut is made when this work is approved and the owner authorizes the
    tag. The date requests of 12-24 and 12-26 are withdrawn.
- **2026-12-26 — P70 on `main` (`43aefb14`; CI's test prikk is 0.70.0).**
  - The local load rules follow the owner's machine-wide rules (`2c451fd4`): a heat guard, a start on the load
    average, and the whole-workspace passes from the release rehearsal.
  - The author link is ruled a typed `Author`, and the API kind stays `former-member` (`a66731da`).
- **2026-12-24 — RM-L1 approved; RM-T3 – RM-T4 are on `main` (`f431e099`, 56 commits, with P68).**
  - P69 (prikk 0.69.0) is approved, and pushed after its rehearsal.
  - **prikk 0.70.0 measured (PK-64): 15 tests fail, all one thing.** Doctor's way out for an interrupted publication is
    longer, so recovery no longer recognises a half-made view. This fails closed.
  - Handoff `maintenance-2026-12-prikk-0.70.0-handoff-v1.md` (P70).
  - RM-T5 – RM-T6 are not handed back (due 12-23).
  - **The owner is asked** to send a letter to prikk about three releases of unannounced sentence changes, and to
    move the cut to 2027-01-06.
- **2026-12-20 — RM-K1 – RM-K6 reviewed: approved on one condition (RM-L1, a test and a mutation for the message-copy
  guard), due 12-21.** The rehearsal of `74d34da4` (`EXPECTED_SKIPS` 541) is running. RM-T3/T4 is pushed with P68
  once RM-L1 is approved.
- **2026-12-20 — prikk 0.69.0 measured (PK-63): 7 tests fail, all one thing.** The format refusals are reworded, which
  the letter does not say, so a damaged marker reads as a plain refusal.
  - Format 11 now exists on demand, and inklkunn's format table, removal plan and retired-key sentence do not know it.
  - Maintenance handoff `maintenance-2026-12-prikk-0.69.0-handoff-v1.md` (P69-1 – P69-5) is a push of its own, after
    RM-T3/T4.
- **2026-12-19 — RM-J1 – RM-J6 and P68 reviewed (fourth independent read): changes requested, RM-K1 – RM-K6, due
  12-21.**
  - P68 is right. The rehearsal of the round's tree (`d6598619`, test prikk 0.68.0, `EXPECTED_SKIPS` 538) is green.
  - **Must fix:** a removal whose own cell already holds the placeholder, or whose hidden revision holds no text, is
    refused by the store's new unchanged-value check. The removal can then never run.
  - **Should fix:**
    - the JSON guard compares strings, not parsed values;
    - a renamed page in revision N over-removes revision N−1's lines;
    - a removed line kept in a rebuilt message is counted as redacted, not listed;
    - the start fails open on a store read error;
    - two J3 test cases are missing.
- **2026-12-16 — prikk 0.68.0 measured (PK-62): 9 tests fail, all one thing.** 0.68.0 rewords the second half of the
  judgement note it prints before `history-not-trusted`. inklkunn drops that note only word for word, so on a wiki that
  retired a key:
  - the refusal reads as a plain queued seal, in prikk's words;
  - nothing is sealed, so this fails closed;
  - the patch stays queued.

  Maintenance handoff `maintenance-2026-12-prikk-0.68.0-handoff-v1.md` (P68-1 both halves, word for word; P68-2 test
  prikk 0.68.0) lands with the RM-T3/T4 push. The letter's §1 – §3 (one key one id, imports, merge) change nothing.
  The owner granted the RM-J and the 0.68.0 slots.
- **2026-12-15 — RM-I1 – RM-I15 reviewed (third independent read): changes requested, RM-J1 – RM-J6, due 12-17.**
  - Still open:
    - a cell counted as redacted but unchanged, a third time, so it is now closed by structure (every redacted value
      measured again, and the store refuses an unchanged redaction);
    - a hidden revision measured against the one before it;
    - the staged key record checked before the commit;
    - a resume test on a real wiki with views.
  - Rehearsal of the round green; `EXPECTED_SKIPS` 535.
- **2026-12-14 — RM-H1 – RM-H17 reviewed (second independent read): changes requested, RM-I1 – RM-I14, due 12-17.**
  Most of H is closed (the store guard, no prikk under the write lock, phase 5 as the checkpoint, `compact`). Still open:
  - JSON cells counted as redacted but unchanged;
  - a hidden summary's redaction undone by a second act;
  - two kills that strand a wiki (after an abandoned end; at `unmarked`);
  - re-wrapped copies, and copies in scripts without spaces.

  **Schedule:** RM-T5 – RM-T8 are due 12-19 – 12-21, and the cut is 12-28. RM-T5 – RM-T6 may start in parallel.
- **2026-12-14 — RM-T3 – RM-T4 reviewed: changes requested, RM-H1 – RM-H17, due 12-17** (two independent security
  reads).
  - Most serious: a narrow race or power loss could leave the store rewritten and the old repository live; hidden
    comments themselves were not redacted; a removed name was spliced out of ordinary words.
  - The search index's merge moves from the run to `inklkunn compact` and backup's copy (12 s of every wiki's write
    lock at 1.7 GB).
  - RFC 013 D-6 and D-11 are corrected.
- **2026-12-14 — RM-T1 – RM-T2 approved** after RM-F and RM-G, and pushed with P67 (CI's test prikk is 0.67.0).
  - Removal's store and grammar are on `main`.
  - A failed acceptance of a redacted revision gets the redacted digest (RM-T4).
  - Next: RM-T3 – RM-T4, by 12-17.
- **2026-12-13 — RM-F1 – RM-F9 reviewed: changes requested, RM-G1 – RM-G7, due 12-15.** Still open:
  - the former member's form can still be imitated, by a right-to-left override and by order of normalization;
  - the search index's merge is not yet required before *finished*;
  - a draft on a child view needs a test;
  - digests of the removed change stay.

  FTS5 `secure-delete` was dropped after measurement (106 s under the write lock), and RFC 013 D-6 is corrected. P67
  (test prikk 0.67.0) is pushed with this round.
- **2026-12-13 — the owner ruled A on the store's free pages.** A removal runs without `VACUUM`, so other wikis keep
  working. One offline step, `inklkunn compact` (`VACUUM`, refused while the store is held), finishes the claim, and the
  run's outcome and `inklkunn status` name it until it has run. RFC 013 D-6 and D-10, threat model C-20f (v0.7.1) and
  the removal handoff (RM-T4, RM-T7, RM-T8) are corrected.
- **2026-12-13 — prikk 0.67.0 measured (PK-61).** 6 tests fail, all one thing: with the current branch closed
  outside inklkunn, an acceptance on another view is now sealed where 0.66.0 refused. Probed: nothing stale reaches
  `heads/main`, and `verify` passes. Ruled right. The tests branch on the version, and the test prikk moves to 0.67.0
  (maintenance `maintenance-2026-12-prikk-0.67.0-handoff-v1.md`, with the next removal push).
- **2026-12-12 — RM-T1 – RM-T2 reviewed: changes requested (RM-F1 – RM-F9, due 12-15).** An independent code review
  found, among others, that the former member's name check could be got past (live now), that `Base.state_id` and the
  stored message copies were not moved, and that the store did not hold the whole phase order. **For the owner:** text
  freed before a removal stays in the store file's free pages; `secure_delete` does not reach it, only `VACUUM` does
  (`.git-exclude/review-requests/0.7.0-removal-store-compaction-architect-review-request.md`).
- **2026-12-12 — P66 approved** (P66-5 – P66-7 after one round: a stranger's untrusted block is no longer called a
  retirement; `status` no longer calls a working wiki frozen; the web asks the reader to tell the operator, in the
  owner's Japanese). Rehearsal 48987190790 green; on `main` as `9d4dc0d5`.
- **2026-12-11 — prikk 0.66.0: the owner ruled D.** Asked to check A against the philosophy, the architect measured
  prikk's own retirement on a floor-made wiki. It needs an irreversible format upgrade, and on a wiki retired the old
  way, re-trusting the retired key first, so A was withdrawn. **D, accepted:** 0.7.0 refuses a retirement on prikk
  0.66.0 and later before anything is written, says 0.66.0's refusal in inklkunn's words naming a prikk that works,
  drops prikk's leading `note:` lines, and moves CI's test prikk to 0.66.0. 0.8.0's floor move converts with
  `retire --at`. Handoff: `rfcs/handoffs/010-upstream-and-supply-chain-maintenance/maintenance-2026-12-prikk-0.66.0-handoff-v1.md`
  (P66-0 – P66-4, due 12-15).
- **2026-12-11 — prikk's notice before 0.67.0 checked (PK-60): nothing in inklkunn depends on it.** prikk 0.67.0 will let
  `log` and `extract` without `--ref` read a closed current branch, which 0.66.0 refused, and asked whether anything in
  inklkunn relies on that refusal. Nothing does: every read inklkunn runs names its ref, and a closed current branch is
  recognised only from a write's refusal, which stays. No answer is sent (prikk asked for one only if something did).
  RFC 013's pre-swap check is bound to `branch list --all`.
- **2026-12-10 — prikk 0.66.0 measured (PK-59): a wiki that retired a key can no longer be written.** Writers now
  refuse history a removed key signed, and inklkunn retires with `trust maintainer remove` (prikk's own `retire` exists
  only from 0.61.0, above the floor). 23 tests fail, all of retirement, all fail-closed; CI's test prikk stays 0.65.0.
  **The way forward is the owner's** (the architect recommends retiring with prikk's `retire` where the running prikk
  has it, and repairing wikis already retired, keeping the floor move in 0.8.0).

## Pending on the owner

- **After the 0.5.0 release:** publish the nine crates by hand, once, from the tag. Then set up Trusted Publishing on
  crates.io, and tell the architect: the release workflow follows it in 0.6.0's R-0 (M68).

## Pending upstream

| Upstream | What touches inklkunn | inklkunn action |
|---|---|---|
| prikk 0.54.1 | the M1 floor (`extract`, `diff`, `tree`, `cat`, the `show <block-id>` fix); RFC 170 (library) and RFC 154 unscheduled; **non-ASCII paths: a design round in 0.56.0, implementation ≥ 0.57.0** (letter of 2026-10-28, PK-21) | pin 0.54; re-baseline at each release (RFC 010); ship with percent-encoded paths, migrate when prikk's design lands |
| prikk 0.55.0 (**released 2026-10-29, re-baselined the same day**) / **0.56.0 (released 2026-11-08; the suite passes on it apart from the curl test, measured 2026-11-13)** | 0.55.0: `extract`'s refusal ids 13 → 15, bundle reads stream, the checkpoint record documented; 0.56.0: the Unicode-path design round, a received ref that would move backwards refused by default, the signer in `branch --format json` (PK-26) | 0.55.0: **done**, nothing changes, floor stays 0.54.0; 0.56.0: re-baseline at its release (check `branch-list-v1`'s id with the signer added) |
| prikk **0.57.0** (**published 2026-11-14**, tag `149a9e3d`; installed on the host; M3 measured a pre-release build, M10 repeats it on the release) | each block's `sealed_by` (PK-39); a verb to discard a sound queued patch (PK-43) | **re-baselined** (M3, M8 – M11; the suite passes on the release asset's binary): C11's check reads `block_seals` where it is whole; recovery offers `uncommit` as an operator-confirmed step. **0.58.0** (prikk proposes, its owner decides): the `block_seals` rule stated in the reference, `status --format json` readable when a cleanup is pending, the debris warning as `info`, `--yes` refused for an empty lock — re-baseline then |
| prikk, reply of 2026-10-29 | `log --ref <block id>`'s empty success is a defect, fixed in a release prikk will name (PK-36); a rotation that keeps history verifiable is not scheduled (PK-34, RR-8); `extract --path-prefix` or a per-entry content id is a candidate (PK-37) | re-check each at every re-baseline; nothing in 0.1.0 waits on them |
| planeter **0.5.0** (released 2026-10-31; re-baselined the same day, ledger PL-14: Rust 1.99.1 adopted, 0.1.0 unaffected by the FFI `bool` miscompilation; the pushed-image check a candidate for 0.2.0) — earlier: 0.4.0 | no module mechanism; OQ-4 unruled (re-checked 2026-10-28); RFC 012's catalog pattern, glossary, RFC 011's admission and RFC 004's recovery reused as patterns; new: the complete-verdict rule (PL-7), `unlock` in a PID namespace (PL-8), the output cap (PL-9, already bounded here), the advisories and the `aws_lc_rs` measurement (PL-10, IS-54 waits for the owner), kill-safe creation (PL-11) | joint RFC 008 after M2's design; a letter through the owner then; DR-9 ruled `aws_lc_rs` (2026-10-28), put as one ruling with planeter's IS-54 |
| wiki-commons 0.4 | the conformance corpus is CR-markup's fixture set; identifiers may change before its 1.0 | claims versioned `@0.4` |

## Next

M0 is done (RFCs 001 and 010 in `done/`, approved 2026-10-28). Handoff 002 and handoff 003's T1 – T3 are built and
conditionally approved (2026-10-29); **the 002 corrections C1 – C11 are done and approved the same day**.
**The driver follow-on (IS-7) is done and approved the same day.** **Handoff 003's T4 – T9 are built and conditionally approved
(2026-10-30).** **R1 – R10 are done and approved (2026-10-31).** **S1 – S4 approved and RFC 004's T1 – T8 conditionally approved (2026-10-31).** **U6, Q1 – Q8, G1 – G10, A1 – A4 and K2 reviewed (2026-11-03).** **W, H, E reviewed (2026-11-03).** **X reviewed (2026-11-03).** **Y reviewed (2026-11-04).** **Z reviewed (2026-11-04).** **Z7 – Z9 Approved (2026-11-04).** **0.2.0 released 2026-11-04.** **K-T5 – K-T8 reviewed (2026-11-08); K3 – K14 reviewed (2026-11-13).** **K15 – K23 and M1 – M3 reviewed (2026-11-14).** **K24 – K31, K-T9, K-T10 and M4 – M11 reviewed (2026-11-14).** **M12 – M19, K32 – K42 and K-T11 reviewed (2026-11-14).** **M20 – M27 and K43 – K54 reviewed (2026-11-14).** **M28 – M33 and K55 – K64 reviewed (2026-11-14).** **M34 – M37 and K65 – K70 reviewed (2026-11-14).** **M38 – M40 and K71 – K75 reviewed (2026-11-17).** **M41 – M43 and K76 – K78 reviewed (2026-11-17).** **M44 – M46 and K79 – K81 Approved (2026-11-17); both packages' correction rounds end.** **M48 Approved (2026-11-17); `main` is green.** **M47 and K82 Approved (2026-11-17).** **M49 Approved, and the release rehearsal is green (2026-11-17).** **The November 2026 maintenance package is complete (2026-11-18).** **0.3.0's plan authorized by the owner (2026-11-18; scope frozen): `docs/releases/0.3.0-plan.md`.** **0.3.0 readiness approved (2026-11-18).** **The 0.3.0 candidate Approved (2026-11-18); the cut held for prikk 0.58.0 (2026-11-18).** **0.3.0 released 2026-11-19.** **The dev team's order now:**
**0.4.0's plan authorized (2026-11-19).** **RFC 006 accepted (2026-11-19).** R-0 and M60 approved with their corrections (2026-11-21). M61 approved with its corrections (2026-11-21). M62 approved with its correction (2026-11-22). G-T1 and its corrections conditionally approved (2026-11-23). G-T2 – G-T3 and D-1 conditionally approved (2026-11-23). F-1 – E-1 approved; G-T5 – G-T6 conditionally approved; G-T4 changes requested (2026-11-24). G-T4 – G-T6's corrections approved but for H-1, and G-T7 conditionally approved (2026-11-24). Readiness, the P round, the Q round and R-7, the candidate, approved, and **0.4.0 released (2026-11-25)**. 0.5.0's plan authorized (2026-11-25); RFC 007 accepted, threat model v0.5 and the handoff (2026-11-26). **0.5.0 released (2026-11-27).** 0.6.0's plan authorized and RFCs 011 and 012 proposed (2026-11-28). Now: R-0 (M64 – M68), and the RFCs with the owner; then G-T2 – G-T7. The test by a person using
assistive technology is planned before 1.0 or the first public deployment (owner, 2026-11-18).

## Issue register

| ID | Issue | Origin | Disposition |
|---|---|---|---|
| IS-1 | `README.md` is a one-line placeholder with a typo ("powerd") and does not follow the project's README structure | startup review 2026-10-24 | **closed 2026-10-27** (M0 T7): rewritten in the rules' structure |
| IS-2 | The M0 spike on content-level merge (internal design MRG-4, roadmap R2) has no corpus yet | internal design 2026-10-27 | **closed 2026-10-27** (M0 T6): `tools/corpus` generates the histories deterministically from a seed; the spikes report carries the numbers |
| IS-3 | prikk refuses repository paths over 1024 bytes (and components over 255), so the requirements' "depth 1,000" hierarchy target is unattainable and a deep title must be refused before `commit` | spike A generator 2026-10-27 | **a documented, stable prikk rule** (`reference/path-safety.md`, RFC 125 §3), so no letter: ledger PK-11; `title_to_path` refuses over either cap (RFC 003's handoff T3); a lint before the refusal (RFC 004's handoff) |
| IS-4 | The cost table's first multiples were planeter's 0.52.0 guesses | T3 2026-10-27 | **closed** by spike A's measurement on 0.54.1 (ledger PK-20; `cost.rs` `PROVISIONAL = false`) |
| IS-5 | prikk refuses non-ASCII repository paths ("deferred until Unicode NFC normalization is implemented"), so a title in another script has no native path | M0 review 2026-10-27 | **decided 2026-10-28**: prikk replied (design round in 0.56.0, implementation ≥ 0.57.0, no date); inklkunn ships with percent-encoded paths (ledger PK-21) and plans native paths as a migration when prikk's design lands; stays open as a tracked migration, not as a defect |
| IS-6 | The release tags were called signed but no signature was verified | M0 review 2026-10-27 | **Resolved 2026-10-29 (owner):** every commit and tag is already signed by the owner's git configuration (OpenPGP); readers check a tag with `git verify-tag` (`docs/RELEASING.md`); CI does not re-check it (little gain for its cost), `release-signers.toml` and the SSH step are removed; artifacts keep their keyless attestations; threat model C-11b |
| IS-7 | **A memory ceiling can read as *Verification failed*.** Under `RLIMIT_DATA`, `verify` sometimes prints a complete failing report whose `objects` stage failed with `i/o error: out of memory` (exit 1); the driver takes any parseable failing report as a verdict, so the badge would say *Verification failed* and, by INT-6, the wiki would refuse acceptances. Latent, not live: production ceilings sit above wiki-shaped needs, so it takes a cost-table underestimate (IS-12 shows how thin some margins are); the existing ceiling test is strict but its two-block fixture never shows the shape | architect review 2026-10-28; reproduced on prikk 0.54.1 with the driver's vector (70 blocks, 2–3 MiB); planeter IS-43 (PL-7); ledger PK-22 | **Resolved 2026-10-29** (`34def34`, reviewed and approved): a failing report is a verdict only when complete; a real-prikk sweep pins it and fails on the old driver; follow-ups V1, V2 before 003 T4's badge |
| IS-8 | **RFC 003's handoff routed `prikk archive export` through the read driver**, but the verb writes lock files inside `.prikk/` and refuses on a read-only bind (measured), the boundary gate already forbids the driver to name `archive`, and it conflicts with concurrent writers | architect review 2026-10-28; ledger PK-23 | **concretized**: RFC 003 D-11 and the handoff's T7 run it in `inklkunn-signer`'s keyless writable mode, serialized with the wiki's writes (internal design SGN-6); RFC 004's lease covers it (handoff 004 note) |
| IS-9 | **`extract` needs prikk's checkpoint record, which a read-only `verify` cannot refresh**: after a prikk upgrade, a restore or a cleared cache, `extract` of a history beyond 63 blocks refuses (`not-recorded`) until a seal or a writable `verify` | architect review 2026-10-28; measured on 0.54.1; ledger PK-24 | **concretized**: the checkpoint refresh is the keyless mode's second operation (RFC 003 D-11), run at start where the prikk version changed (the wiki record keeps it, store schema 2) and on demand; a `not-recorded` refusal is *could not be read now*, never `--allow-full-replay` from a request (handoff 003, T3 and T7 notes) |
| IS-10 | **The title index as specified would cost one whole-tree replay per page** ("one `tree` and the `cat`s it needs"): each `cat` replays the tree (0.17–0.42 s at 76–212 MiB), and `diff --path` filters only the output; tens of minutes per tip on a 10,000-page wiki | architect review 2026-10-28; spike A's numbers; ledger PK-25 | **concretized**: RFC 003 D-2 and the handoff's T3 build each tip's index from one `extract` (0.28–0.58 s at 10,000 pages); the build is measured against PERF-1 in T3; serving page bodies from the materialized tip is the next lever if PERF-1 fails (the architect's call) |
| IS-11 | **The OIDC token-verifier crate named in RFC 002's handoff fails both supply-chain gates** (RUSTSEC-2026-0387, RUSTSEC-2023-0071 through `jsonwebtoken`'s RustCrypto backend); `tokio` below 1.53.3 has RUSTSEC-2026-0386 | planeter IS-54, D-40, D-41 (PL-10); architect review 2026-10-28 | **decided 2026-10-28 (DR-9: `aws_lc_rs`)**: handoff 002's T1 adopts `jsonwebtoken`'s `aws_lc_rs` backend, measured, with no advisory ignore and neither `rsa` nor `crypto-bigint` in the lock; handoff 003's T1 takes `tokio` ≥ 1.53.3; closes when T1 lands with `cargo deny` and `cargo audit` green |
| IS-12 | **The cost table is thin for a single large attachment**: on one 24 MiB attachment `cat` needs 3.0 × S against a ceiling of 3.15 × S (admission understated by 30 %), `verify` 5.0 × S against a cost of 4.1 × S | architect review 2026-10-28; measured on 0.54.1; ledger PK-20 | **Resolved 2026-10-30** (handoff 003 T9, measured through the driver's vector at 24, 64 and 200 MiB on prikk 0.55.0: the reads 2.0 × S, `verify` 3.0 × S; the table's 2.1 × and 4.1 × hold, no multiple changes; the 5.0 × S of PK-20 is the writable `verify` of the signer's table) |
| IS-13 | **A kill during *create wiki* leaves an unreferenced repository directory** (the record is stored last; nothing sweeps), and with RFC 002's key store it would leave key records too | architect review 2026-10-28; planeter RFC 004 part 7 (PL-11) | handoff 003's T7: creation kill-safe at every step (a `creating` state and a start-up sweep, planeter's precedent), proved by a `SIGKILL` at each step |
| IS-14 | **An author can forge an internal wiki link.** The sanitizer's allowlist is the renderer's vocabulary, so raw HTML such as `<a class="wikilink" href="https://…">Home</a>` survives looking exactly like a wiki link, without `rel="nofollow ugc"` | the architect's review of handoff 003 T3, 2026-10-29 (the dev team's open question 6) | **mandatory before handoff 003's T4 serves a page**: author raw HTML rendered as escaped, visible text while the profile's subset is empty, the renderer's output carrying an unforgeable origin (RFC 003 D-3 concretized; handoff 003 note) |
| IS-15 | **A lost key store cannot be rebuilt under the old key ids** (prikk binds a key id to one key for good, PK-35), and RFC 002 has no path for "the repository survived, its key records did not" | dev team, handoff 002 review request, open question 3 | a `recover` operation (new keys under fresh ids, the operator's confirmation) in the operations RFC before 1.0, with the restore runbook (DUR-1) |
| IS-16 | **Rotation cannot both remove the old maintainer key and keep the history verifying** (PK-34; prikk's `remove` is revocation) | dev team, handoff 002 T7 (reproduced by the architect, 2026-10-29) | **Resolved by DR-10 (owner, 2026-10-29, after prikk confirmed the design):** rotation keeps the old key trusted, retirement is an explicit, named act (`docs/KEYS.md`); the rotation records its point and a later seal under the old key is reported (corrections handoff C11, before 0.1.0); threat model RR-8 carries the rest as a waiting dependency with no date |
| IS-17 | **Two processes creating a key store at once: the loser is told the directory "is not a key store (or its header was removed)"**, because the other's temporary header file makes the directory non-empty; a crash's leftover temporary file blocks creation for good | CI runs 40795756404 and 40796294165 (two of the first three on the pushed tree, 2026-10-29), reproduced by the architect 1 in 300 on one CPU | **Resolved 2026-10-29** by correction C4 (`e8a00cc`: creation under an exclusive lock, leftovers swept, a deterministic test), reviewed and approved |
| IS-18 | **A restricted wiki's raw source cannot be reached when the content origin has its own host**: the session cookie does not cross hosts | dev team, handoff 003 T6 (deviation 6), 2026-10-29 | an open design decision for sign-in (RFC 006 / M2): a signed, short-lived address for the content origin is the candidate. Not a 0.1.0 matter (every visitor is anonymous; only public wikis are readable). **Closed 2026-12-02** (0.6.0, RFC 011 D-4, A-T3): a restricted wiki's images and page source are served on the content origin through signed addresses, ten to fifteen minutes; shown on a real prikk by 0.6.0 readiness's test R (threat model RR-14, §7.7) |
| IS-19 | **The sandboxes cannot run a dynamically linked binary on Debian or Ubuntu.** The bubblewrap probe, prikk's sandbox (`inklkunn-prikk/src/sandbox.rs:361`) and curl's vector (`inklkunn-fetch/src/vector.rs:56`) all make `/lib64` a link to `usr/lib`, which is Arch's layout. On Debian and Ubuntu the loader `/lib64/ld-linux-x86-64.so.2` lives under `usr/lib64`, and prikk and curl are both dynamically linked with that loader. CI run 43985682946 (Ubuntu 24.04, with user namespaces allowed) shows the probe's own reason: `bwrap: execvp /usr/bin/true: No such file or directory`. So on those hosts, **and in inklkunn's own Debian bookworm image**, nothing runs confined. The server then refuses to start unless it runs unconfined under the development flag. 0.1.0 and 0.2.0 have the same layout. The release workflow never runs the image, and the confined tests have only ever run on an Arch host | the architect, reading CI for M40, 2026-11-17 | **fixed on `main` (M43, `56e99f8`; reviewed 2026-11-17).** The layout is taken from the host and was measured on Debian bookworm and Ubuntu 24.04 roots. CI run 44085162839 (`e8c0cca`) is green on Ubuntu, with the whole workspace, no guarded skip line, and 12 test binaries confined. The release rehearsal (run 44103325108) ran the image confined under docker on Debian 12, amd64 and arm64, with the hardening options. **Closed for `main`; ships in 0.3.0.** The released 0.1.0 and 0.2.0 stay affected: **no 0.2.1** (owner, 2026-11-18: no production users) |
| IS-20 | **On prikk 0.58.0, recovery cannot clear a stale lock.** 0.58.0's `unlock --lock <path> --yes` refuses a lock whose holder's liveness is unknown: an empty lock, or one written by an older prikk, which recorded no start time (every lock left before prikk is upgraded). inklkunn's recovery passes `--yes`, so it stops at `clear-locks`, and the wiki stays flagged until `prikk unlock --force` is run by hand. Fails closed | the architect, testing the 0.3.0 candidate on prikk 0.58.0, 2026-11-18 | **Medium; fixed (M50, `0d80761`; reviewed 2026-11-19):** `--force` on the lease record's word, measured on 0.54.0, 0.55.0, 0.57.0 and 0.58.0; the whole workspace passes on 0.58.0. **Closed; ships in 0.3.0** |
| IS-21 | **Recovery's plan named the wrong view for putting a worktree back.** When an acceptance into one view was refused over the unclean worktree of another, the plan, its record and the audit trail said *put the worktree of <the act's view> back*, while the signer restored the baseline of the view the worktree is a copy of (the right files). Present since the worktree step first met a non-default view, including the released 0.3.0 | the dev team, M62's end-to-end tests on another view, 2026-11-21 | **Low; fixed (M62, `f4f7382`; reviewed 2026-11-22):** the step names the branch prikk says the worktree is on; the signer's refusal of a mismatched view follows (M62 C-1). **Closed; ships in 0.4.0** (no 0.3.1: no production users) |

## Process lessons (keep)

- **Gates run on the pinned compiler, never the host's default** (2026-11-14). The host's stable moved to 1.100.0 while CI pins 1.99.1, and a lint only 1.99.1's clippy reports reached `main`. `rust-toolchain.toml` (M27) makes the pin the default in the checkout.

- **A sibling's finding is checked against inklkunn's own code the day it appears.** planeter's IS-43 (a verdict
  read from an out-of-memory report) was in inklkunn's driver too; its IS-55 (an uncapped output buffer) was not.
  Only measuring on our own vector told the two apart.
- **The working tree may be shared with the dev team.** Commit by explicit path; never stage what another session
  is building.

- The git-excluded material under `.git-exclude/` is the specification input and is not in history; a new
  session reads it, and this file, before acting.
- **Read the upstream's reference before drafting a letter**: two of three planned asks to prikk were
  answered by its `reference/` pages; a letter costs the owner's time.
- **An author's review is not a review.** Four fresh agents reading only `main` found what the author's
  own pass had not (the bubblewrap exit shapes, the clamped headroom, the quadratic passes); the gates and
  the corpus caught none of them. Robustness tests with time bounds and planted-violation tests for every
  gate rule are now part of the suite so the next review starts higher.
- **Rehearse every change to `release.yml` before approving it** (B-1, 2026-11-26). A step name with an unquoted
  `: ` made the workflow unreadable on `main`; the gates, CI and the review all passed it, and only GitHub's push run
  (no job) showed it. A workflow change is approved on a rehearsal run, never on reading.
