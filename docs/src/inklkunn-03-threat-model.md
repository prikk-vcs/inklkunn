# inklkunn — Threat Model

| | |
|---|---|
| Document | inklkunn Threat Model (security): what inklkunn must defend, against whom, and how, so that the design and the tests can be checked against it. A first-class release deliverable (project rules): updated by any release that touches identity, signing, the prikk boundary, rendering or inbound content; re-verified by the others. |
| Version | **v0.7.1, 2026-12-13** (C-20f: the store file's free pages, and `inklkunn compact`, the owner's ruling; the search index merged after the commit, not FTS5 secure-delete, measured in RM-F9). **v0.7, 2026-12-08** (0.7.0: RFC 013, permanent removal and account deletion: T-20 with C-20a – C-20h, C-15b, C-15c and C-15g amended, RR-15 amended, RR-19; the tests of §7 are named at 0.7.0's readiness: §7.8, 2026-12-30). Before it: **v0.6, 2026-11-28** (0.6.0: RFC 011, attachments: C-4c amended, C-6d, C-6e, C-15i, INV-13's surfaces, RR-14 closed; RFC 012, operations: T-19 with C-19a – C-19e, RR-18; the tests of §7 are named at 0.6.0's readiness: §7.7, 2026-12-02). Before it: **v0.5, 2026-11-26** (0.5.0: RFC 007, interchange: T-5 rewritten with C-5a – C-5h, C-15g, C-15h, C-17k, INV-13's surfaces, RR-17; the tests of §7 are named at 0.5.0's readiness: §7.6, 2026-11-27). Before it: **v0.4, 2026-11-19** (0.4.0: RFC 006, governance and moderation: C-3d – C-3g, C-14f – C-14h, C-15d – C-15f, INV-13, INV-14, RR-15, RR-16; the tests of §7 are named at 0.4.0's readiness: §7.5, 2026-11-25). Before it: **v0.3, 2026-11-18**, four sentences of C-17d and C-17g made exact at the readiness review (0.3.0: RFC 005 part 2, the knowledge layer: A-KNOWLEDGE, T-17 and C-17a – C-17j, INV-11; the November 2026 maintenance: T-18 and C-18a – C-18e, INV-12, the sandbox's host layout (IS-19) and the container settings; RR-12 – RR-14; §7 items for both). Earlier: v0.2, 2026-10-31 (RFC 004: the write path, the lease, the intent journal and recovery; C-1g – C-1k, additions to C-3, C-7, C-9 and C-12, RR-9 – RR-11). Earlier: v0.1, amended 2026-10-29 (C-1d and RR-8: key rotation on prikk as it is, the owner's DR-10 ruling after prikk confirmed it). **Section 7's tests re-verified** at the end of handoff 003 (M1; the record is §7.1) and **at the end of handoff 004 (M2; §7.2)** |
| Date | 2026-10-27 |
| Basis | Requirements v0.1 (SEC/PRV/ID/GV/INT), the external design v0.1 (BD/WEB/API/AUTH/PK/FL/CT/OP), the rulings DR-2 and DR-4, prikk's trust and threat model, planeter's threat model v0.4 (the house precedent and the neighbour whose guarantees inklkunn must not weaken), wiki-commons chapter 14, the requirements register items 7, 8, 14, 17. |
| ID scheme | `A-` asset · `TB-` trust boundary · `T-` threat · `C-` control · `INV-` security invariant · `RR-` residual risk · `ASSUME-` assumption |

**The essence, in one paragraph.** inklkunn differs from planeter on the axis that matters most: **it holds
history-signing keys.** By the owner's ruling (DR-4) the wiki service is the author and the maintainer of its
own repositories, because wiki contributors hold no keys and must not need to. So the central property of a
prikk forge, "a compromised service can deny history but never forge it", does **not** hold for inklkunn as
a whole; what inklkunn offers instead is that a forged change is **detectable and attributable**: every
signature is the wiki service's and says so, every change names the proposal and the people behind it in a
signed message, planeter can hold the same repository read-only as an independent witness, and the keys live
behind a boundary no web request can cross. The second signature danger is the familiar one: a service that
renders and stores text from strangers, faces the network, and serves mutually distrusting users inherits
every web threat a wiki has ever had, plus the social ones a wiki's thesis invites, since the same low
friction that makes participation inclusive makes abuse cheap (register item 7). The modern addition is AI in
the loop, answered by keeping content as data and keeping any AI out of the authority path. **The design
consequence that follows is the signer boundary (TB-5, INV-2): keys reachable from one component only, that
component reachable from the web tier through one narrow call, and the whole arrangement a property of the
build graph.**

---

## 1. Assets (A-…)

- **A-HISTORY** — the integrity and prikk-verifiability of each wiki's history. Its value: anyone holding the
  repository can `prikk verify` it offline and read who accepted what.
- **A-KEYS** — the per-wiki author and maintainer keys. The highest-value secret: whoever holds a wiki's
  maintainer key can seal history that prikk accepts.
- **A-ATTRIBUTION** — the truth of "who proposed, who accepted": in the signed patch message and in the
  service records, cross-checkable.
- **A-AUTHZ** — roles, policy, protections; corruption grants writes or reads to the wrong people.
- **A-CREDS** — passwords, sessions, tokens.
- **A-CONTENT** — private wikis' pages and proposals; held-for-review content that is not yet public.
- **A-RECORD** — the service store: review state, audit log; and the derived cache, whose corruption could
  mislead a page.
- **A-HOST**, **A-AVAILABILITY**, **A-SUPPLY** — as for any service.
- **A-KNOWLEDGE** — the claims and sources beside the pages, their community status, the record of when a source was
  last checked and by which proposal, the alternative views and the claims' threads (RFC 005 part 2). Their value is a
  reader's trust in the answers to *what supports this?* and *do people disagree?*. A forged status, a check carried
  onto a source it was never made for, or a thread shown to someone who may not read it misleads exactly where the
  product promises not to.
- **A-COMMUNITY** — the social system's health: a wiki captured by a faction or buried in spam is as lost as
  a corrupted one (register item 7, 12 of the main transcript).

## 2. Trust boundaries (TB-…)

| ID | Boundary | Direction and trust |
|---|---|---|
| **TB-1** | anonymous internet → inklkunn | untrusted in: every byte attacker-controlled |
| **TB-2** | authenticated principal → inklkunn | semi-trusted, scoped by `authorize()`; an account may be hostile or stolen |
| **TB-3** | proposed and pasted content → rendering and, on acceptance, the repository | untrusted text that becomes a file: path, frontmatter, body, attachment, and (0.3.0) a claim or source file under `knowledge/` |
| **TB-4** | inklkunn → prikk subprocess | inklkunn drives; prikk verifies; the process is a containment boundary for a parser fault |
| **TB-5** | web and API tier → the signer | **the key boundary**: one narrow call in, a sealed result out; no key material crosses it |
| **TB-6** | inklkunn → external services (OpenID Connect, interwiki checks, link previews, webhooks) | every user-influenced URL is an SSRF vector |
| **TB-7** | inklkunn → the viewer's browser | rendered content in a privileged origin: the XSS boundary |
| **TB-8** | operator ↔ inklkunn | trusted; the operator supplies the key-store secret |
| **TB-9** | planeter ↔ inklkunn | semi-trusted peer: identity assertions in, read-only hosting out |
| **TB-10** | imported bundles and archives → inklkunn | untrusted archives: traversal, bombs, hostile frontmatter, and (0.3.0) knowledge files that claim a status or a check |
| **TB-11** | the host and the container runtime ↔ inklkunn's sandboxes | the host's root layout is read to build every sandbox; a container's own settings decide whether bubblewrap can confine at all, and what the server keeps around it |

## 3. Threats and controls (T-…, C-…)

### T-1 — Forged history: a change sealed without an authorized acceptance
The maintainer key is used by something other than FL-04's acceptance: a compromised web tier calling the
signer directly, a stolen key, an insider with the key store secret, a bug that seals without a proposal.
(A-HISTORY, A-KEYS, A-ATTRIBUTION.)

- **C-1a — The signer is the only holder and the only user of keys** (TB-5; INV-2). Key material is loaded
  by the signer component alone; the web and API tiers depend on an interface whose one operation is
  *accept this prepared change for this proposal* and whose result is the sealed change's ids. A build gate
  fails if any other crate depends on the key store.
- **C-1b — Every seal is bound to a recorded proposal and acceptance.** The signer refuses a change that
  names no proposal in an *accepted-pending-seal* state with an intent record; the patch message (CT-03)
  carries the proposal id and the acceptor; the acceptance record carries the block and patch ids. A seal
  that matches no acceptance record is detectable by a reconciliation that runs after every seal and on a
  schedule, and is reported, never hidden.
- **C-1c — Keys at rest are encrypted under the operator's secret**, decrypted for one write onto a private
  mount only the sandboxed prikk can read, removed after; never logged, never in content, never exported
  (SEC-4, OP-07). The secret is supplied at start, not stored beside the keys: the process that opens the key store, the command
  line or the server, reads the file `INKLKUNN_SECRET_FILE` names **at start** (the serving process opens the signer up to three
  times, for the sweep of leftover seed directories, for recovery and for the acceptor, and each copy of the secret
  is zeroized when its signer is dropped); it is never asked for on a
  terminal, never taken from a variable, and a test searches the server's log lines and every page for its value.
- **C-1d — Per-wiki keys and rotation.** A compromise is bounded to one wiki; rotation adopts a new key id
  and the service seals only with it from then on; the procedure is documented and rehearsed. **On prikk,
  removing a key from trust is revocation** (it makes everything that key ever sealed fail verification; prikk
  confirmed this is by design, 2026-10-29; ledger PK-34), so by the owner's ruling DR-10 a rotation **keeps the
  old maintainer key trusted** and destroys the service's copy of its seed, and **retiring** it is an explicit,
  named act for a compromise, which turns the wiki's verification label to *Verification failed* until prikk can
  rotate without revoking. A kept key's leaked seed could still seal changes that verify; the rotation records
  the point where the old key stopped, and inklkunn reports any block sealed by it after that point (RR-8).
- **C-1e — Independent witness.** The repository can be hosted read-only by planeter and exported as an
  archive at any time (MD-5, IX-2), so a forged change is visible to a path the wiki does not control.
- **C-1g — Acceptance is one act under the wiki's write lease** (RFC 004 D-4; CON-1). The lease is the signer's
  per-wiki `flock` (so the command line and the server exclude each other) with a durable holder record written at
  the take and cleared at the release, and a fair queue bounded at 64 per wiki; a waiter is told *the wiki is
  busy* with the depth and an estimate, never a surprising prikk `lock conflict`. Archive export and the checkpoint
  refresh take the same lease. Authorization is asked **before** the lease is taken.
- **C-1h — The intent journal: nothing is sealed that was not recorded first.** The acceptance record (*pending
  seal*, with the prepared change's digest) and the intent (acceptance, wiki, view, base, the composed message)
  are written **before** `Accept::accept`; the endings are second, write-once records (the store refuses an
  update, a delete, or an insert over a taken key, by trigger, tested on raw SQL); a retry of the same revision
  finds the record and seals nothing twice (CON-6). Wiki creation and every system change record their act the
  same way, so the reconciliation (C-1b) has nothing to report after any kind of act.
- **C-1i — An overlap is never resolved by the service** (INT-7; HIST-9). The merge is a pure function over
  blocks; an overlap stops the acceptance **before `commit`**, records both texts on the proposal, and leaves the
  repository unchanged.
- **C-1j — Recovery completes or discards, and never guesses** (RFC 004 D-7; INV-7). A wiki whose acceptance was
  incomplete is flagged *needs recovery*: it refuses writes, serves reads, and is recovered at start and on demand
  under the lease. Recovery reads the witnesses (intents, the lease record, prikk `status` and `doctor`, the lock
  listing, foreign processes), builds a **plan that is recorded before any step is taken**, audits each step before
  taking it, and takes only these: *seal alone* a queued patch that matches the intent's message, base and files
  (never commit again), `doctor --discard-damaged-commits` for a torn commit, put the worktree back, clear the
  five lock kinds an acceptance leaves. **A queued patch that matches no intent is a stop, not a seal**: sealing
  it would put an unaccepted change in the history. A doctor or lock report of a shape nobody knows is a stop. **A
  lock's holder is judged by inklkunn's lease record, never by prikk's process check**, which means nothing inside
  the sandbox's PID namespace (ledger PL-8). `verify` and the reconciliation run before the flag is cleared.
- **C-1k — Every recovery act is bound and recorded like an acceptance.** The signer's recovery operations
  need the wiki's lease lent to the calling thread and a recorded recovery act naming the operation; `seal` is
  bound to the pending acceptance or system act it completes.
- **C-1f — Honest labels.** Every change is labelled *signed by the wiki service on behalf of …* (ID-5): the
  reader is never told a person signed.

### T-2 — Authentication and session attacks
Credential stuffing, session theft, OpenID Connect misconfiguration, token leakage (A-CREDS).

- **C-2a** Argon2id passwords; OpenID Connect with PKCE, one-shot state, nonce-bound tokens verified against
  the provider's keys; constant-work sign-in so account existence does not leak by timing (planeter's IS-31
  lesson, adopted from the start).
- **C-2b** Per-account and per-client-IP throttles; the client IP only from a declared trusted proxy.
- **C-2c** `Secure`, `HttpOnly`, `SameSite` cookies (the session cookie is `__Host-`); the session's CSRF synchronizer
  token on every cookie-authenticated write, checked in one layer in front of every route and before any wiki is looked
  up, with the same-site check as the second wall (a double-submit token guards only the pages that make a session:
  sign-in, joining, an invitation); a request that presents a bearer token is judged by the token alone and never also by
  a cookie; scoped, hashed, expiring, revocable tokens; one-time, expiring, hashed invitations (accounts are never
  matched or linked by e-mail address); re-authentication for key operations and role grants.
- **C-2d** A second factor is a stated gap for v1 (RR-4); an OpenID Connect provider that enforces it is the
  interim answer.

### T-3 — Authorization bypass and confused deputy
A reader reaches a private wiki, a proposer accepts their own proposal, a token with `read` proposes, a role
is escalated through a policy edit (A-AUTHZ, A-CONTENT).

- **C-3a** One pure default-deny `authorize()` on every path (ID-7); a test enumerates every route and verb
  and asserts the call (planeter's ENF-4, written before the first write handler).
- **C-3b** Scopes intersected with roles per endpoint; existence-neutral denials. The write API checks the
  endpoint's action against the authorizer (token scope ∩ role) **before the body is read**; a token with
  `propose` cannot accept even when its account is a maintainer; an unauthenticated token is `invalid-token`
  before any wiki lookup; a private wiki's write endpoints answer 404 byte for byte as an absent wiki does.
  A proposer accepts their own proposal only where the policy allows (a wiki with fewer than three maintainers).
- **C-3c** Policy changes are proposals under the constitutional layers (GV-1); the bootstrap roles cannot
  be removed by a policy edit; protections are authorization outcomes, not UI.
- **C-3d** A governance file that cannot be read makes the wiki refuse every write, naming the file and the line,
  while it still reads by its visibility (RFC 006 D-1): fail closed, with the reason shown.
- **C-3e** Governance files are read only from the default view's tip, and refused in a proposal in any other view
  (RFC 006 D-1).
- **C-3f** The hatch: an admin of a wiki can always accept a change to `governance/`, with no approvals, and the
  acceptance record names the hatch (RFC 006 D-4; INV-14).
- **C-3g** Protections and restrictions are decided in the core, never in a template, and each refusal names its cause,
  reason and end (RFC 006 D-7).
  - A restriction caps the rung inside `authorize()`.
  - A protection limits acceptance. The acceptance's `judge` evaluates it through the authorizer, before the lease and
    again under it (AZ-3; G-T3 F-3).
  - Under the lease the acceptor must still hold the accept rung (G-T1 F-1).

### T-4 — Hostile proposed content
Attacker-controlled text that becomes a file in a repository: a title that is a path (`../`, reserved names,
case collisions), frontmatter that is YAML with surprises, a body that is a bomb, an attachment that lies
about its type, a rename to a path outside `pages/` (TB-3; A-HOST, A-HISTORY).

- **C-4a** Title-to-path mapping is a pure, documented, fuzz-tested function that refuses anything not a safe
  relative component under the wiki's directories (CT-01); the repository root and `.prikk/` are never a
  destination; prikk's own path safety is the second line, never the first.
- **C-4b** Frontmatter is parsed with a plain YAML subset (scalars, lists, maps; no anchors, no tags) and
  validated against the metadata schema; unknown keys preserved as data; secrets and control fields
  (`visibility`, `kind: system`) are set by the service, not by the proposer, unless the role allows.
- **C-4c** Sizes bounded before parsing (PERF-4); attachments type-checked by content, served as attachments
  from the content origin; SVG sanitized or served inert. (v0.6, RFC 011 D-2: **a file is served inline only when its
  bytes and its name agree on a raster type** (PNG, JPEG, GIF, WebP, AVIF), **or as SVG under the content origin's
  sandbox**; everything else is a download, and its name reaches `Content-Disposition` encoded as RFC 6266's
  `filename*`, never raw.)
- **C-4d** Pasted and proposed Markdown is data; no directive executes (NG-8); raw HTML reduced to the
  documented subset.

### T-5 — Hostile imports (TB-10)
Archive traversal, symbolic links, deep nesting, size bombs, a bundle whose manifest lies, a prikk archive
carrying keys to adopt, and (v0.5, RFC 007) **a history that lies**: forged times, authors, licences and revision
ids, a converter's output taken for the source's.

- **C-5a** Imports are admin-only, dry-run first and bounded. A bundle is read as a **directory only** (no archive
  parser), walked without following a link, with every entry's path validated. **Checksums are verified strictly
  when present** (every file against the manifest's `checksums` file, and every file the file does not name), and
  their absence is said in the report and in the wiki's notice (wiki-commons SEC-7; RFC 007 D-5).
- **C-5b** A prikk archive import never adopts carried keys; the wiki's own keys remain the only trusted
  signers (prikk's own rule: carried, not adopted).
- **C-5c** Imported content goes through the same sanitizer and the same path mapping as a proposal, **at every
  revision**, and arrives as the wiki's own changes. **The author and time from the wiki it was imported from are data, never a
  signature or a trust label** (*Imported. Originally by …*), such a name is never linked to or matched with a local account,
  and the import report is the plan, shown before anything is written (IX-3; RFC 007 D-3, D-6).
- **C-5d** (v0.5) **A bundle's history is a claim.** Its `at`, author, licence and `rev` are recorded as the imported wiki's
  and never shown as inklkunn's facts. Within a page, its file's order is its history: a `parent` or `at` that breaks
  it refuses the import, so a forged time cannot rearrange a page (RFC 007 D-2).
- **C-5e** (v0.5) **Bounds:** a revision cap (`INKLKUNN_IMPORT_MAX_REVISIONS`, set from measurement), the page cap
  at every revision, a cap on the bytes of `history/`, record fields read by type, and the replay's cost stated
  before the run. Nothing in a bundle is fetched, and no converter is run (RFC 007 D-2, D-5).
- **C-5f** (v0.5) **No half-history is ever served.** `wiki import-bundle` is *create wiki* extended to the whole
  history: the wiki appears only when complete. What a killed import leaves is reported by the start-up sweep and
  removed only by `wiki discard-unfinished`, a person's audited act, refused for any wiki that was ever stored
  (RFC 007 D-1; IS-13; R9).
- **C-5g** (v0.5) **Checksums show integrity, not authorship.** Anyone can write them: they prove that the bundle the
  admin checked is the bundle that was read, and nothing about who made it.
- **C-5h** (v0.5) **A licence is never relabelled.** The new wiki takes the bundle's licence (or one the admin
  declares when the bundle has none, which the notice says), and a page's or an attachment's own licence that is
  incompatible is refused, never imported under another (RFC 007 D-4).

### T-6 — Cross-site scripting through rendered content (TB-7)
- **C-6a** Strict CSP, no inline script, no third-party scripts; `nosniff`, `frame-ancestors 'none'`,
  `Referrer-Policy`.
- **C-6b** Allowlist sanitizer on every render, including previews and diffs (a diff renders attacker text
  twice).
- **C-6c** Raw source, attachments and downloads only from the isolated content origin, as inert
  attachments; the host gate enforced, not only configured (planeter's IS-16 lesson).
- **C-6d** (v0.6) **The application's CSP admits the content origin for images only** (`img-src 'self' <content
  origin>`, nothing else changed; RFC 011 D-3), and the content origin's CORP stays `same-site` for a content origin
  under the application's registrable name (`cross-origin` for images only when it is not), so a third party's page
  cannot embed a wiki's bytes.
- **C-6e** (v0.6) **A restricted wiki's content-origin address is a capability of ten to fifteen minutes** (RFC 011
  D-4): an HMAC-SHA256 under a key derived from the server's secret (`inklkunn content address v1`) over the route, the
  wiki, the decoded path and the expiry, each length-prefixed; an expiry further than the lifetime is refused. Absent or
  wrong, it is the absent-wiki answer; expired, it says so. It is never logged, a page carrying one is `no-store`, and a
  removed reader's addresses die within fifteen minutes. Closes IS-18 (RR-14).

### T-7 — Confidentiality of private wikis and held content
- **C-7a** `authorize()` on reads, feeds, search, backlinks, sitemaps, link previews and the API; `noindex`;
  existence-neutral errors (PRV-4).
- **C-7b** Held-for-review content is visible only to those the policy names; notifications never carry
  content the recipient could not read (PRV-5).
- **C-7c** Secrets committed into pages are carried by prikk and cannot be un-leaked; the risk is stated to
  operators (SEC-9; RR-2).

### T-8 — Server-side request forgery (TB-6)
- **C-8** One egress guard for every outbound fetch (SEC-6): public unicast only, pinned addresses, HTTPS
  only, no redirects followed blindly; link previews and interwiki checks are click-to-load or server-side
  through the guard; webhooks the same when they come.

### T-9 — Denial of service
Expensive prikk calls on large repositories, proposal floods, huge pages, acceptance queues, import bombs
(A-AVAILABILITY, A-HOST).

- **C-9a** Every prikk call under a time and memory budget with weighted admission and a per-call ceiling
  (SEC-7; planeter RFC 011 pattern); a ceiling hit is *unavailable*, never a verification verdict.
- **C-9b** Quotas per principal and per wiki (PR-14); rate limits with `Retry-After`; bounded page and
  attachment sizes; the acceptance queue bounded and visible.
- **C-9d** (RFC 004 D-11) The proposal quotas (open proposals, revisions, proposals per hour per principal and per
  wiki, accepted bytes per day) refuse **by name** with the limit, the current value and the reset time; new
  accounts get half; a verification check is claimed per wiki (one at a time) and capped overall, and a check that
  could not run never replaces a verdict (R1).
- **C-9c** Metering and alerts on disk (repositories only grow; prikk deletes nothing) and on queue depth.

### T-10 — The service store or the cache as a false source of truth
A corrupted record or cache shows a page that is not the history, or marks a proposal accepted that was not
sealed (A-RECORD, A-HISTORY).

- **C-10a** The repository is the source of truth for content and history; the cache is keyed by prikk's
  content ids and rebuilt from prikk; a verification badge is never served from a cache (RD-4, CM-7).
- **C-10b** The reconciliation of C-1b runs both ways: every acceptance record names a block that exists and
  verifies; every sealed block names an acceptance record; disagreement is reported.
- **C-10c** A test rebuilds every view with the derived store cleared and compares (CM-7).

### T-11 — Supply chain
- **C-11** Pinned and locked dependencies, `cargo deny` and `cargo audit` at every project event, a license
  allow-list, `forbid(unsafe_code)`, measured growth, a preference for confined subprocesses over
  in-process protocol stacks (planeter's dependency policy, adopted); CI actions pinned by digest.
- **C-11b** Release provenance: the release tag is signed by the owner's key (readers check it with
  `git verify-tag`), and every binary and image carries a keyless build attestation naming the commit and the
  workflow run. CI does not re-check the tag's signature (owner, 2026-10-29: little gain for its cost), so a
  release is as trustworthy as push access to the repository.

### T-12 — Repudiation
"I never proposed that", "I never accepted that" (A-ATTRIBUTION).

- **C-12a** The signed patch message names the proposal, the proposer and the acceptor (CT-03); the service
  records hold the same with timestamps; the audit log is append-only and exportable (ID-8).
- **C-12b** The limit is stated: prikk's signature proves the wiki service signed, not the person; the
  person's act is proven by the service's records and the audit log, which the operator controls (RR-1).

### T-13 — The AI-era surface
Prompt injection through page text against any future assistant; AI-scaled proposal spam; dependency
hallucination in the build (A-CONTENT, A-COMMUNITY, A-SUPPLY).

- **C-13a** No AI holds authority: nothing can propose, accept, moderate or change policy autonomously; any
  assistance is advisory, labelled, attributed to the human who accepted it (NG-5; C-13; AUTH-14).
- **C-13b** Content is data, never instructions, for inklkunn and for any integration it hosts.
- **C-13c** No private content leaves to an external AI without explicit per-use opt-in.
- **C-13d** AI-scaled abuse is bounded like any abuse: quotas, the ladder, review before acceptance, and the
  inclusiveness metrics that show concentration and flood.

### T-14 — Abuse of the social system
Astroturfing, brigading, sock puppets, source flooding, citation laundering, harassment dressed as epistemic
discussion, strategic forks, capture of the maintainer role (register item 7; A-COMMUNITY).

- **C-14a** Every consequential act is attributed, logged and visible: who proposed, reviewed, accepted,
  moderated, changed policy (PR-12, GV-3).
- **C-14b** Soft security first, then progressive friction set by policy: quotas, new-account limits,
  protections per page, review required (GV-4, GV-7).
- **C-14c** Moderation hides with a tombstone and an appeal; nothing is erased silently (GV-5, GV-8).
- **C-14d** The constitutional layers keep the root roles out of reach of a captured policy (GV-1); no
  opaque reputation becomes a lever for capture (GV-2).
- **C-14e** The inclusiveness metrics expose concentration and silence (GV-9).
- **C-14f** Moderation is a recorded, attributed and reversible act. Its log is readable by the wiki's readers and
  never carries the hidden content, and it is never scripted through the API (RFC 006 D-8, D-12).
- **C-14g** Appeals are bounded (one open per action per person, plus RFC 004 D-11's quotas) and are decided by
  someone other than the person who acted (RFC 006 D-9).
- **C-14h** A maintainer cannot restrict a maintainer or an admin; a restriction is time-limited by the platform's
  limit and is told to the person with its reason and end (RFC 006 D-7).

### T-15 — Removal, privacy and the immutable record
Personal data, defamation, infringing or illegal content in a sealed change; a person's right to be
forgotten (register item 14; A-CONTENT).

- **C-15a** Suppression on the view is immediate: the content, summary or author of a revision hidden behind
  a tombstone with a reason, logged, reversible (GV-5, HIST-12).
- **C-15b** Permanent removal is a documented operator procedure that states its cost: prikk cannot delete an
  object, so the repository is re-created without the content and the ids of affected history change; the
  procedure exists and is rehearsed before any public deployment (GV-6). **(v0.7) It exists: `inklkunn wiki remove`,
  T-20.**
- **C-15c** Pseudonymous participation, no published addresses, account deletion replaces the name with a
  stable pseudonym (PRV-2, PRV-3). **(v0.7) `inklkunn account delete`, T-20 (C-20h):** the account is a typed
  `deleted` actor in history, with no name, shown as *former member* and the id's random part in the reader's
  language.
- **C-15d** No surface serves hidden content (INV-13). For a revision, that is the history row, the change view and
  any diff from or to it, the page as of the revision with its permalink and raw source, *Why is this here?*, *Compare
  views*, and the API members for each. A tip's content cannot be hidden; its author and summary can (RFC 006 D-8).
- **C-15e** The export carries tombstones, never hidden content (RFC 006 D-13; wiki-commons XFER-7).
- **C-15f** Seeing hidden content through inklkunn is the `moderate` rung's alone, by an explicit act that is audited
  (RFC 006 D-8).
- **C-15g** (v0.5) **An imported history's people are permanent.** The names a bundle's history carries enter the
  repository's signed history, which nothing short of the permanent removal procedure (C-15b) changes. The dry run's
  report says how many people the history names, SECURITY.md says it, and a `users.yaml` entry with an e-mail
  address refuses the import (RFC 007 D-3). **(v0.7) The operator can take one out** (`account delete
  --imported-name -`, T-20): the name is removed from the trailer, never replaced, and stored nowhere.
- **C-15h** (v0.5) **The export reads every revision's text through the one reader** (`text_at`), so a hidden
  revision is a record with `suppressed: [content]` and no text, and an export never has a gap where the index has not
  settled (RFC 007 D-7).
- **C-15i** (v0.6) **One attachment, with its sidecar, can be hidden at the tip** (RFC 011 D-6): the hide is per file
  (a per-path record, no migration), RFC 006 D-8's tip rule is unchanged for pages, and the content origin then answers
  `410`, the embed is a tombstone, and the export leaves the file and its sidecar out (`suppressed`). A proposal may
  remove a file with its sidecar, **never a sidecar alone**, so a served file never loses its attribution. Every file
  answer is `Cache-Control: private, no-cache`, so a takedown takes effect at the next view.

### T-16 — The planeter boundary (TB-9)
A forged identity assertion from a fake planeter; planeter's guarantees weakened by inklkunn.

- **C-16a** Identity assertions are verified cryptographically (OpenID Connect tokens or signed tokens per
  RFC 008), never trusted from a header alone except behind a declared trusted proxy.
- **C-16b** inklkunn never gives planeter a key, never writes to a planeter-hosted software repository, and
  planeter never writes to a wiki repository (MD-1, MD-5).

### T-17 — Hostile or misleading knowledge (RFC 005 part 2; TB-3, TB-10)
Claims and sources are text from strangers that a reader is invited to trust. The ways they mislead:
- **Status without a decision:** a status, a review day or a link set outside a curation proposal, or by an import.
- **Check laundering:** a source's *last checked* day, or its *can be had* answer, carried onto a new reference that
  nobody checked, by moving the reference and keeping the old day.
- **A relation lost or invented** when two proposals merge.
- **A malformed file** that half-reads.
- **Spoofed text:** direction controls that make a reference or an identifier read as something else.
- **A reference or archive address** used as a link to a hostile site, a tracker, or an internal address.
- **A copy of a source** kept against its licence.
- **Views and threads:** a view made by anyone, a view called *canonical*, a thread that leaks a restricted wiki or
  changes a claim.
- **The provenance walk** (*Why is this here?*) or the knowledge index used to exhaust the server.

(A-KNOWLEDGE, A-COMMUNITY, A-CONTENT, A-AVAILABILITY.)

- **C-17a — Knowledge changes only through accepted proposals** (D-3).
  - Every claim and source file is written by an acceptance, like a page.
  - Community status, a source's review day and its *can be had* answer change only through a **curation proposal**.
  - A page-edit proposal, an import and every system act that touches them are refused by name.
- **C-17b — A check is stated, never inferred or carried** (D-3; the clarification *correcting a source*; K72 – K77).
  - When a source's reference moves (white space alone is not a move), its old check is cleared.
  - A check of the new place counts only when **this** proposal states it: `last_reviewed.proposal` names the proposal
    itself. One rule decides it at submit, at every revision and at acceptance.
  - Acceptance also holds the bounds: not before the previous review day, not after today in UTC+14, and an answer
    only with such a day.
  - An old `reviewed` or `availability` sent beside a move is refused by its field, never dropped.
  - Imports are judged as the service (no curation), so they cannot move a checked source or state a check.
- **C-17c — Validation before the signer is asked; never half-read** (D-5).
  - The YAML subset of C-4b, the schema, whole identifiers, and references to claims, sources and blocks that exist.
  - A refusal names the file and the rule.
  - A repository that holds invalid knowledge files (planted, or from before a rule) still serves its pages, lists the
    files in the health list, and reads none of them.
- **C-17d — Text is data, escaped, and cannot impersonate.**
  - Every field is printed escaped, with its white space collapsed.
  - The twelve bidirectional controls are refused in knowledge text (the signer's `is_direction_or_format`). The other
    format characters (ZWNJ, ZWJ and those real text needs) stay as written. The wider Cf scrub is for subprocess
    output only: bubblewrap's reason line and `curl`'s stderr.
  - Identifiers are shown whole, in `<code>`, wherever two sources could share a title.
  - **A reference is shown as text, never as a link. A snapshot's archive address and attachment path are not shown at
    all. Nothing is fetched.** No crawler, no link check, no preview: the knowledge layer adds no fetch site, so T-8 is
    unchanged.
  - A snapshot kept as an attachment is served like any attachment, from the content origin (C-6c).
- **C-17e — The knowledge files merge and never resolve** (D-4).
  - Key by key; an overlap stops with both texts, as C-1i does for pages.
  - A relation is never lost, and a check is never carried across a reference that moved on either side.
- **C-17f — Views** (D-9; the owner's ruling of 2026-10-31).
  - Creating an alternative view needs a reviewer or above. The creation is recorded as an act before prikk is asked,
    and a killed creation flags the wiki (C-1h, C-1j).
  - *Compare views* shows differences in words; *canonical* appears nowhere a reader sees.
- **C-17g — Threads** (D-11).
  - Append-only records (the store refuses an update, a delete and a replacing insert, by trigger), read under the
    claim page's own `authorize()` (C-7a).
  - A comment raises no notification in 0.3.0, so nothing of a thread reaches an inbox (C-7b holds trivially).
  - A thread never changes a claim; only a curation proposal does.
  - Exported as one JSON line per comment, the body a fenced text block, so no Markdown reader of the bundle sees a
    construct in it.
- **C-17h — Derived, bounded, rebuildable** (D-6, D-8).
  - The knowledge index is built from the same `extract` as the title index, bounded the same way
    (`INKLKUNN_INDEX_MAX_MIB`, the file count), never authoritative (INV-5), and rebuilt with the derived store cleared.
  - *Why is this here?* walks the history within the history page's bounds, says so beyond them, and labels a chain
    traced by matching text.
- **C-17i — No word or number says *true*** (D-7; INV-6). The retired-words test holds both languages. *Verified* stays
  prikk's word for the history alone. *Bearing* describes how a source speaks to a claim, not how good either is.
- **C-17j — Scratch and export paths take nothing that is not theirs** (K74; TB-4).
  - Scratch extracts are held by `flock` on a lock file beside each, with an inode check.
  - An export's leftover partial beside its destination is swept only when its own lock file exists and its name has
    the three-part tail. A user's directory that looks like one is left alone.
  - Network filesystems stay unsupported (RR-10).

- **C-17k** (v0.5) **The interwiki map is a governance file** (`governance/interwiki.yaml`, RFC 007 D-8): one change to
  a template redirects every link with its prefix, in every page, so it needs the policy-change rung and is validated
  at acceptance. Templates are `https:` with a host, no user information and `{title}` as the only placeholder, in the
  path or the query; the links are rendered external (`rel="nofollow ugc"`). An imported map is judged the same way.

### T-18 — The sandbox and the container (TB-4, TB-11; IS-19)
prikk and `curl` run in bubblewrap so that a parser fault, or a hostile response, stays contained (C-9a, RR-3). Three
ways that containment can fail or weaken:
- **The sandbox does not fit the host,** so nothing runs confined and the operator reaches for the development flag.
  This was IS-19: 0.1.0 and 0.2.0 laid out `/lib64` as Arch does, and could not confine on Debian or Ubuntu.
- **The layout itself exposes the host:** a link followed into a bind, or a host path outside the system directories.
- **A container weakens around the server:** the settings bubblewrap needs inside a container take away the
  container's own layers.

(A-HOST, A-KEYS, A-AVAILABILITY.)

- **C-18a — One layout, taken from the host, failing closed.**
  - `sandbox::root_layout` builds the root of every sandbox: the probe, prikk's, and curl's vector. It binds `/usr`
    read-only. For `/bin`, `/sbin`, `/lib`, `/lib64` and `/lib32` it reads the host's entry **without following it**: a
    link is recreated with its own target, so one that leads outside the bound tree dangles; a real directory is bound
    read-only; an absent one is left out.
  - Nothing else of the host is added: no home, no `/etc`, no repository but the call's own.
  - A host where the loader is elsewhere (NixOS, for example) fails closed, with bubblewrap's reason.
- **C-18b — The program bound is the program run.** prikk's binary and `curl` are bound at, and run as, the file their
  path resolves to (`bind_target`). bubblewrap already followed a bind's source, so the content is the same file; a
  link inside a mounted tree is no longer refused as a destination.
- **C-18c — Confined or refused.**
  - The server and every command probe bubblewrap at start, and refuse to run prikk when it cannot confine. The
    refusal carries bubblewrap's own first line.
  - There is no fallback but `--dev-unconfined` (an argument, never an environment variable), which prints a banner.
  - A memory ceiling hit, in prikk or in bubblewrap's own loader, is *unavailable*, never a verdict and never a missing
    prerequisite (C-9a; M48).
- **C-18d — The container's settings are stated with their cost, and the hardening is run** (SECURITY.md, *What a host
  needs for confinement*).
  - In a container, bubblewrap needs `seccomp=unconfined`, `apparmor=unconfined` and `systempaths=unconfined` (docker's
    names). These take away the runtime's layers for the **whole** container: the server meets the kernel's whole
    system-call surface. Bubblewrap around prikk and `curl` is then the confinement inside the container (RR-12).
  - What can be added back is measured and run, not assumed: `--cap-drop ALL`, `--security-opt no-new-privileges` (the
    image's setuid programs gain nothing), and `--read-only` with `--tmpfs /tmp`.
  - The alternative, running on the host, needs only user namespaces.
- **C-18e — The release proves it before it publishes.**
  - CI runs the confined tests on Ubuntu with no bubblewrap skip line allowed. A guarded skip fails the run, and so does
    a missing bubblewrap.
  - The release workflow runs the built image once, under docker with the settings and the hardening of C-18d, and
    publishes only if `wiki create` succeeds. That command cannot succeed unless prikk is confined. The rehearsal of
    2026-11-17 (run 44103325108) did it on Debian 12, amd64 and arm64.

### T-19 — Backups, restore and the operator's view (v0.6, RFC 012)
A backup taken in a moment that is not one, or copied out unencrypted; an archive changed by someone who can write it
and restored; a restore that gives back, unsaid, an access taken away since; a health answer that tells a stranger about the
wikis, or lets one wiki take the server down; logs that carry what the wikis hold (A-CONTENT, A-PEOPLE, A-KEYS,
A-AVAILABILITY).

- **C-19a** **A backup never holds the secret file**, is owner-only (`0600`) on disk, says in one line that it is not
  encrypted, can be written to standard output for an encryptor, and **stages nothing outside the data directory**. It
  is taken under every wiki's write lease (bounded at 30 seconds, wiki creation paused by the lock on the wikis' root
  directory, RFC 012 D-1), staged locally, and verified
  with `prikk verify` before the archive is written; no lease is held while it streams.
- **C-19b** **A restore treats its archive as untrusted:** the manifest's HMAC-SHA256 under a key derived from the
  server's secret (`inklkunn backup v1`) first, then every checksum, no escaping path or link, no unnamed file, the store
  opened with `trusted_schema=OFF`, `prikk verify` on every repository, and all or nothing (staged inside the
  destination; `serve` refuses an unfinished restore).
- **C-19c** **Health says only `ok` or `degraded`**, `503` only when the server cannot serve at all, and makes at most
  one check every ten seconds. `status` and `status.json` are the operator's, owner-only.
- **C-19d** **Logs carry no content, names, email or IP addresses, request paths or queries, error details or
  secrets** (an error is logged by its kind), and a capture test with planted markers holds it.
- **C-19e** **No session or API token survives a restore:** every session is removed and every API token revoked, so
  a session ended or a token revoked since the backup does not come back. **Everything else that decides access is as
  it was at the backup's time** (an account disabled, a password changed, a grant taken away or an invitation used since
  is as it was then), and the restore's summary says so and tells the operator to check it. *(Corrected 2026-12-02: this
  row said a restore gives back no access taken away after the backup, which only sessions and tokens make true.)*

### T-20 — Permanent removal and account deletion (v0.7, RFC 013)
A removal that misses a copy and claims it did not; a removal that makes a mistaken hide, or one under appeal,
permanent; a rebuild that re-signs history inklkunn did not seal as the wiki's own; a kill that leaves a store and a
repository that disagree; a hide not named that stops hiding when ids change; an old link that dies or silently names
another change; a deleted person's name, or their account's creation time, left in what readers see (A-CONTENT,
A-PEOPLE, A-KEYS, A-AVAILABILITY).

- **C-20a** The operator alone, from the command line, on a named wiki and named hide acts (never a web route); a plan
  first, and a run pinned to its keyed digest, checked again when the store commits.
- **C-20b** A hide act with an open appeal on any of its events, or not in force, is refused.
- **C-20c** Removed text held whole (more than half its added lines) in any revision of any view, earlier or later, the
  tip included, or in an open proposal, refuses the run; an untraced revision refuses it; shared lines, near copies
  (eight words in a row) and removed summaries and names found as strings are listed with the removed revision's line
  numbers and excluded from the claim by name; the build checks again before the swap.
- **C-20d** Only history inklkunn sealed is rebuilt, by one recorded rebuild act through the signer's `Rebuild` entry
  point, verified once before the swap; **every change keeps its place and its number** (one left with nothing to
  write is a two-patch block over a reserved path); a rebuilt message differs from its original only in what was taken
  out (by structure, never by words), `Base:`, `Removed:` and `Rebuilt-From:`; a closed view is closed again and named
  as closed outside inklkunn.
- **C-20e** Five phases with a per-wiki marker (a sibling of the wiki's directory); a kill leaves the wiki as it was or
  finishes on a run again; `--abandon` until the store commits; the store names the repository and key record it
  describes, and nothing reads the wiki between the swap's start and end.
- **C-20f** The store's block ids are rewritten and its copies of the text redacted in one recorded transaction, with
  triggers recreated from the migrations' text; `secure_delete`, the search index merged by `inklkunn compact`, and a truncated
  write-ahead log (no `VACUUM` in the run); the claim waits for the checkpoint. **Text freed before the run stays in the
  store file's free pages until `inklkunn compact` (`VACUUM`, offline) has run**; the outcome and `inklkunn status` name
  that step until then (owner's ruling 2026-12-13).
- **C-20g** The id map holds ids only, for ids from outside; an old id answers `308` to the same change's new address,
  with a notice, never a dead end; the tombstone says *removed*, with its reason and both dates.
- **C-20h** Account deletion clears private data first, refuses to remove a wiki's last administrator, and names any
  wiki it could not rebuild; a former member is a typed actor shown through the catalog, as a status no display name can
  take; an imported name is read from standard input, taken out and stored nowhere.

## 4. Security invariants (INV-…) — a change that breaks one is a security bug

- **INV-1 — No history without an authorized acceptance.** Every sealed change names a recorded proposal and
  acceptance; the reconciliation detects any other.
- **INV-2 — Keys are reachable from the signer alone.** No web, API or storage-read code path can read key
  material; the build graph enforces it; keys are encrypted at rest and never leave the host unencrypted.
- **INV-3 — All network input is untrusted; no content-provided code executes; the prikk parser runs confined;
  every user-influenced URL is SSRF-filtered.**
- **INV-4 — Authorization is default-deny on every access path**, enforced by one function and one test.
- **INV-5 — prikk is the source of truth; the service store and the cache are never authoritative for history;
  a verification badge is never served stale.**
- **INV-6 — Honesty of labels:** nothing says *verified* unless prikk verified it just now; nothing implies a
  person signed cryptographically; held-for-review content is never shown as the record.
- **INV-7 — Content is data, never instructions; no AI holds authority.**
- **INV-8 — Removal is suppression plus a documented procedure, never a silent rewrite.**
- **INV-9 — The supply chain is pinned, minimized and audited; every crate forbids unsafe code.**
- **INV-10 — Attribution survives either store:** the signed message and the service records agree, and
  disagreement is reported.
- **INV-11 — No knowledge without a decision.**
  - A claim or source changes only through an accepted proposal.
  - Its status and its checks change only through a curation proposal that states them itself.
  - Nothing the knowledge layer shows is fetched, and no reference is a link.
- **INV-12 — Confined or refused.** prikk and `curl` run inside bubblewrap on every supported host layout. Otherwise
  the server refuses to run them, unless an operator passed the development flag and the banner says so.
- **INV-13 — Hidden is hidden everywhere.** No inklkunn surface, page or API member serves content hidden by
  moderation to a principal without the `moderate` rung (RFC 006 D-8; C-15d). (v0.5: the surfaces include the export's revision `content`,
  `listProposals`, `listProposalComments` and the proposals feed; RFC 007 D-7, D-9. v0.6: the content origin's file
  route, the attachment page, an embed in a page and in an older version of it, and the export's attachments; RFC 011.
  **A hidden file's name is the moderate rung's alone** on every surface that could carry it (the 0.6.0 build's N-4): the
  moderation log, the change view's list of what a change did (*a file (hidden)* to everyone else), a removal proposal's
  page and the default summary of its draft, and the export's manifest, which gives counts by reason and never a path;
  the API never names a file, and the lists of pages name none.)
- **INV-14 — A wiki cannot lock itself.** An admin of a wiki can always change its `governance/` (RFC 006 D-4; C-3f).

## 5. Residual risks and assumptions (RR-…, ASSUME-…)

- **RR-1 — The service holds the keys.** A total compromise of the host or of the key-store secret lets an
  attacker seal history that prikk accepts, in every wiki whose keys they obtained. The ruling DR-4 accepts
  this for the sake of keyless participation; the controls make it bounded (per-wiki keys), detectable
  (reconciliation, independent witness), attributable (every seal says it is the service's) and recoverable
  (rotation). This is the central difference from planeter and must be said plainly in SECURITY.md.
  **The serving process now opens the key store** (it did not in 0.1.0, whose server held no write signer): it reads
  the operator's secret file at start and decrypts a wiki's seed onto the tmpfs for the one signing call that needs
  it, so the secret and the sealed records are within reach of the process that parses visitors' requests, and a
  compromise of that process is a compromise of every wiki's keys, as a compromise of the host always was. The
  controls that bound it are unchanged and remain the ones that matter here: the signer is reached only through
  `Accept` (C-1a), refuses any seal not bound to a recorded acceptance (C-1b), is opened `with_leases` over the one
  lock the command line uses, and every call runs in the sandbox under a memory ceiling with only the seed it signs
  with. There is no second signer process (IQ-4 stays). A server started without the secret file never holds a key.
- **RR-2 — Secrets committed into pages** are carried faithfully; rotation in the real world is the only
  remedy.
- **RR-3 — The prikk subprocess parses attacker-influenced bytes** (paths, content, imported archives); a
  prikk parser fault is confined, not eliminated.
- **RR-4 — No second factor in v1** on local accounts; an OpenID Connect provider that enforces one is the
  interim answer.
- **RR-5 — Social capture is bounded, not prevented.** A faction holding the admin role can govern badly in
  the open; the model makes it visible and forkable, not impossible.
- **RR-6 — Removal is lossy.** A legal removal changes the ids of affected history and breaks permalinks;
  the procedure says so.
- **RR-7 — Throttles and leases are per process** in v1; a multi-replica deployment needs the proxy to
  throttle and a shared lease (operations RFC before 1.0).
- **RR-8 — A rotation cannot both stop the old key and keep its history verifying** (prikk 0.54 – 0.55; a
  rotation that does both is "not built yet, not refused" by prikk and **not scheduled**: a waiting dependency
  with no date, prikk's letter of 2026-10-29). Routine rotations keep the old key trusted; its seed, if it leaked,
  can seal anything that verifies. inklkunn detects such a seal in the wiki's own repository from its record of
  the rotation point while the host's records are intact; **a copy of the repository** (planeter as a read-only
  witness, an archive) sees which key sealed each block but **cannot prove** that a block came after the
  rotation, because prikk records the adoption of a key nowhere a copy can check. A host compromise is
  `--retire-old`'s case, at the cost of the *Verified* label.
- **RR-9 — Recovery stops where it cannot be sure.** A sound queued patch that matches no recorded intent, a
  lock of a kind an acceptance does not leave, or a doctor report of an unknown shape leaves the wiki flagged
  and read-only until a person decides: automating the choice would either seal an unaccepted change or hide
  damage. The plan is recorded either way.
- **RR-10 — The lease is per host.** The `flock` and the in-process queue exclude every process on one host; a
  multi-host deployment on shared storage needs a shared lease (the same operations RFC as RR-7). Network filesystems
  (NFS, SMB, any `local_lock` setup) are **unsupported** for the data directory: there `flock` may be per process or
  local to one host, so two hosts can each hold the same lock, and nothing detects it. Recovery's foreign-process check
  reads `/proc` and sees only its own PID namespace, so the operator stops every process that writes the repository, in
  any container, before a recovery.
- **RR-11 — Accepting is served once sign-in and the acceptor are configured.** The server builds its acceptor at
  start (`inklkunn/src/serve/acceptor.rs`) when the operator's secret file is there and the key store opens; it then
  accepts proposals for the people its sign-in identifies, under the same write lease as the command line (C-1g), and
  asks for the title index and a verification after each seal off the request path, on one worker with a bounded
  queue. A server started **without** the secret file, or whose key store does not open, still serves every read,
  **still stores proposals and comments**, and refuses **every change to the history** (an acceptance) with one
  sentence (*this server is not set up to sign changes into the history …*), prints one
  line at start naming the setting, never asks for the secret on a terminal, and does not retry behind a visitor's
  back. Until the sign-in pages and the real `Identify` are served (handoff `serve-sign-in-and-accept`, U1 – U4, U6)
  every visitor is anonymous and `Accept` is refused for want of an account; this model is re-verified when they are
  (U6).
- **RR-12 — A container that runs bubblewrap gives up its own layers.**
  - With `seccomp=unconfined`, `apparmor=unconfined` and `systempaths=unconfined`, a compromise of the server process
    meets the kernel's whole system-call surface, including the creation of user namespaces, which is a common entry
    for kernel exploits.
  - The hardening of C-18d takes back capabilities, new privileges and a writable root, but not the system-call
    filter.
  - An operator who cannot accept this runs the server on the host, where bubblewrap needs only user namespaces.
    SECURITY.md says so.
- **RR-13 — Knowledge is a social record, not a proof.**
  - inklkunn records who stated a claim, a source and a check, and what the community decided. It cannot know whether
    a source says what a claim says, or whether a check was honest.
  - Citation laundering and source flooding are bounded by attribution, review and the curation rules (T-14, C-17a,
    C-17b), not prevented.
  - A snapshot kept as an attachment *only where its licence allows* is the reviewer's judgement; no code reads a
    licence (T-15 covers its removal).
- **RR-14 — (closed in v0.6) A restricted wiki's raw source was not served when the content origin had its own host** (IS-18).
  **Closed in v0.6 by RFC 011 D-4's signed addresses (C-6e);** the text below is kept as the record of 0.5.0 and before. The
  session cookie does not cross hosts, so the raw source answers *not found* to its own members. This fails closed: a
  loss of availability, not of confidentiality. The page itself reads, and a way across is designed with RFC 006.
- **RR-15 — Hiding is not removal** (RFC 006). Content hidden by moderation remains in the repository (prikk keeps
  every object), in the operator's backups and `archive export`, and in any copy or clone made before the hide. Anyone
  given the repository itself can read it, including a future read-only host (MD-5). Removal from all of those is the
  permanent removal procedure: 0.7.0's, by itself, and due before any public deployment (0.4.0 plan, P-1; 0.6.0 plan,
  P-1; C-15b). An `inklkunn backup` holds what was hidden too (RR-18). The moderation form and SECURITY.md say so.
  **(v0.7) The procedure exists (T-20), and removal is not reach:** backups, exports and copies made before a removal
  still hold the content, and a restore of an older backup brings it back with the old ids.
- **RR-16 — One kill-matrix failure was never explained.** The kill matrix (`acceptance_kill`: *nothing lost or made
  twice* after a SIGKILL at each step of an acceptance) failed once with `rc 101` in the soak of 2026-11-21, on prikk
  0.58.0, and its log was lost.
  - It was **not reproduced in 480 runs since**: 80 after M61, 300 at 0.4.0's readiness and 100 on the final tree, every
    log kept, with the inside-kill delay varied.
  - M61 and M62 fixed the state that soak did find, so this may have been an instance of it. That is not shown.
  - **If it recurs, the kept log is the first thing to read.** The dev team keeps the soak harness, and
    the release rehearsal runs the matrix once.
- **RR-17 — A long history cannot yet be imported with its history** (RFC 007 D-2; ledger PK-50). One source
  revision is one block, and prikk's cost per block grows with the log (500 blocks: 154 s; 2,000: 1,438 s). The
  revision cap refuses longer histories with the count, the cap and the way on (`--no-history`, the final state as
  one change). The cap moves only on a measurement, at the re-baseline of prikk 0.60.0's `show` fix or later.
- **RR-18 — A backup is as safe as the operator's handling of it** (v0.6, RFC 012). inklkunn cannot encrypt it for
  them (P-2): it holds names, password and token hashes, and what moderation hides (RR-15), and it says so when it is
  made. A lost secret file makes a backup unrestorable by inklkunn (its manifest is authenticated under the secret);
  its repositories stay readable with prikk alone. The guide says to keep the secret apart from the backups, as
  carefully.
- **RR-19 — A removal is as complete as what it can reach** (v0.7, RFC 013). Older backups and copies given away, the
  places the plan lists (shared lines, near copies, strings), an edited copy that shares neither a whole line nor eight
  words in a row, an imported change's source, and the disk's freed blocks are beyond it. The outcome names the date
  before which backups should be destroyed; inklkunn cannot reach them.
- **ASSUME-1** The operator and the host are trusted; inklkunn defends against network actors and malicious
  users, not a hostile operator.
- **ASSUME-2** prikk's offline `verify` is correct and is the arbiter of history integrity.
- **ASSUME-3** planeter, when integrated, enforces its own invariants; inklkunn does not rely on planeter for
  any of its own.

## 6. Controls × threats

| Control ↓ / Threat → | T-1 | T-2 | T-3 | T-4 | T-5 | T-6 | T-7 | T-8 | T-9 | T-10 | T-11 | T-12 | T-13 | T-14 | T-15 | T-16 | T-17 | T-18 | T-19 | T-20 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| C-1 signer boundary, bound seals, keys at rest, witness, labels | ● | | | | | | | | | ○ | | ○ | | | | ○ | ○ | | ○ | ○ |
| C-2 authentication | | ● | ○ | | | | | | | | | | | | | | | | | |
| C-3 default-deny authz, scopes, constitution | | ○ | ● | | | | ○ | | | | | | | ○ | | | ○ | | | |
| C-4 title→path, frontmatter subset, bounds, no execution | | | | ● | ○ | | | | ○ | | | | | | | | ○ | | | |
| C-5 import handling | | | | ○ | ● | | | | ○ | | | | | | | | ○ | | | |
| C-6 CSP, sanitizer, content origin | | ○ | | | | ● | ○ | | | | | | | | | | ○ | | | |
| C-7 confidentiality | | | ○ | | | | ● | | | | | | | | ○ | | ○ | | | |
| C-8 egress guard | | | | | | | | ● | | | | | | | | | | | | |
| C-9 budgets, quotas, metering | | | | ○ | ○ | | | | ● | | | | ○ | ○ | | | ○ | ○ | | |
| C-10 source of truth, reconciliation, rebuild | ○ | | | | | | | | | ● | | ○ | | | | | ○ | | ○ | ○ |
| C-11 supply chain | | | | | | | | | | | ● | | ○ | | | | | ○ | | |
| C-12 attribution, audit | ○ | | | | | | | | | | | ● | | ○ | | | ○ | | | ○ |
| C-13 AI outside authority, content as data | | | | | | | | | | | | | ● | ○ | | | | | | |
| C-14 visibility, friction, tombstones, constitution, metrics | | | ○ | | | | | | | | | | ○ | ● | ○ | | ○ | | | |
| C-15 suppression, procedure, pseudonymity | | | | | | | ○ | | | | | | | | ● | | | | | ○ |
| C-16 verified assertions, no key sharing | ○ | | | | | | | | | | | | | | | ● | | | | |
| C-17 knowledge by proposal, stated checks, validation, text as data, merge, views, threads, bounds | | | | | | | | | | | | | | | | | ● | | | |
| C-18 host layout, bound program, confined or refused, container cost, release proof | | | | ○ | ○ | | | | ○ | | ○ | | | | | | | ● | | |
| C-19 backup without the secret, untrusted restore, the operator's view, logs without content | | | | | | | ○ | | | ○ | | | | | ○ | | | | ● | ○ |
| C-20 removal by named act, plan and pin, holders, own history only, places kept, phases, ids rewritten, typed former member | ○ | | | | | | ○ | | | ○ | | ○ | | | ○ | | | | ○ | ● |

(● primary, ○ contributing.)

## 7. What must be tested from day one

INV-2 (a build gate on key reachability and a test that the web tier cannot obtain a signer with keys);
INV-1 and INV-10 (the reconciliation, with a planted unrecorded seal and a planted unsealed acceptance);
INV-4 (the route enumeration test); INV-3 (the title-to-path fuzz, a hostile bundle fixture, an SSRF fixture
per fetch site); INV-5 and INV-6 (the cache-cleared rebuild; a stale badge never served; an open proposal
never rendered as the record).

**Added by v0.3 (0.3.0):**
- **INV-11:** each path that could change a claim or a source without an accepted proposal, or a status or a check
  without a curation proposal that states it, is refused (a test per path: a page edit, an import, a system act, the
  generic write API; a check carried across a moved reference, at submit and at acceptance).
- **C-17c:** a repository with planted invalid knowledge files serves its pages and lists the files.
- **C-17d:** a reference is text, never `href`, and an archive address is not rendered; a bidirectional control in
  knowledge text is refused.
- **C-17g:** a restricted wiki's thread through every route answers as an absent wiki does (the route enumeration).
- **C-17i:** the retired-words test in both languages.
- **INV-12, C-18a:** `root_layout` for planted Arch-style, Debian-style and mixed roots; the probe and prikk's sandbox
  tied to it; the real probe; CI's confined tests on Ubuntu with no guarded skip.
- **C-18e:** the release workflow's image step.

The record for these is §7.4, written at 0.3.0's readiness and re-verified by the architect.

### 7.1 Verification record (2026-10-29, handoff 003 T9)

Every item of §7 below was re-run with the workspace test suite (`cargo test --workspace --locked`, prikk 0.55.0 on
`PATH`, and again with prikk shimmed off, where the prikk-dependent tests print their `skipping: prikk not on PATH`
line and the count is held to `EXPECTED_SKIPS`). A row says which tests carry the item and what they do **not**
cover; nothing is claimed beyond that. The dev team wrote this record; the architect's review re-verifies it.

| Item | Tests that carry it | Not covered |
|---|---|---|
| **INV-2** keys reachable from one component only; the web tier cannot obtain a signer with keys | `tools/boundary-check/tests/gates.rs`: `only_core_depends_on_the_signer_and_no_product_crate_enables_a_test_feature`, `key_reachability_gate_catches_planted_dependencies_and_features`, `the_key_store_module_is_private_unmentioned_and_the_signer_names_stay_in_the_signer`, `a_web_handler_receives_a_principal_it_never_builds` (each gate is shown to fail on a planted violation); the compile-fail doctests of `IdentityAuthority`, `AccountPrincipal` and `KeyAuthority` (`cargo test --doc`) | the running service's memory; the tests are the build graph and the types |
| **INV-1, INV-10** the reconciliation, with a planted unrecorded seal and a planted unsealed acceptance | `inklkunn-core/tests/reconcile.rs`: `an_unrecorded_seal_and_an_unsealed_acceptance_are_both_reported_and_nothing_is_changed`; `src/reconcile/tests.rs` | the schedule (it is run by the write path of RFC 004, which does not exist yet) |
| **INV-4** the route enumeration | `inklkunn-web/tests/route_enumeration`: `every_guarded_route_answers_a_restricted_wiki_exactly_as_one_that_is_not_there` walks the route registry (application and content origins), asks every guarded route of a restricted and of an absent wiki and requires the same refusal, byte for byte but for the echoed address (mutation: `open()` ignoring its decision is caught); `wiki_pages::a_private_wiki_and_a_wiki_that_is_not_there_are_the_same_answer`; the API's `a_wiki_you_may_not_read_answers_every_endpoint_exactly_as_a_wiki_that_is_not_there`; `boundary-check`: `routes_are_registered_in_the_registry_file_and_nowhere_else` (a planted bare route fails) | an authenticated principal with a role: sign-in is not served in this release, so only anonymous requests reach the router |
| **INV-3** the title-to-path fuzz | `inklkunn-markup/tests/path_props.rs` (property tests, with the regression file) | |
| **INV-3** a hostile bundle fixture | `inklkunn-core/src/import` tests and `crates/inklkunn/src/admin` tests: `a_hostile_folder_is_refused…` (links, device names, non-UTF-8 name and content, bad frontmatter, over-cap path, case collision, duplicate id, socket, non-ASCII name; every reason named, nothing written) | the Portable Wiki Bundle import (RFC 007); this is the folder import (RFC 003 D-12) |
| **INV-3** an SSRF fixture per fetch site | `inklkunn-core/src/egress/tests.rs` (24 refused literal ranges, schemes, the pin), `inklkunn-fetch/tests/standin.rs` and `real_vector.rs` (the confined `curl`: no redirect followed, caps, deadline) | the only fetch site in this release is the OIDC fetcher, which is not switched on |
| **INV-5** the cache-cleared rebuild | `inklkunn-core/src/read/tests/cache.rs`: `the_cache_cleared_and_every_view_rebuilt_yields_identical_pages`; `tests/read_path.rs` (real prikk) | |
| **INV-5, INV-6** a stale badge is never served | `wiki_pages::the_badge_is_the_records_and_never_the_caches`; `…when_prikk_is_busy_a_page_with_no_copy_is_unavailable_and_one_with_a_copy_is_served_stale` (a page served stale says *Could not be checked now* whatever the record says); the derived cache has no field for a verification (a type-level rule, `inklkunn-store/tests/derived.rs`) | |
| **INV-6** a memory limit is never a failed verification | `inklkunn-prikk` `verdict_of` unit tables; the real-prikk sweep `inklkunn-signer/tests/verify_verdicts.rs` (fails on the old driver); `inklkunn-core/src/check/tests.rs` | |
| **INV-6** an open proposal is never rendered as the record | **not testable yet**: proposals arrive with RFC 004. What exists: the `Assurance` values and the retired-words and glossary tests, and the change page that says only *Signed into the history* and who the message names (`wiki_history`: `a_change_the_service_made_itself_and_one_nobody_is_named…`) | the proposal states themselves |

Also re-run: the structural, catalog, glossary, retired-words and stylesheet tests on every page state in both languages
(`inklkunn-web/tests/structure`, `catalog_checks`, `glossary`, `retired_words`, `stylesheet`), the sanitizer tests
(`inklkunn-core/tests/sanitizer.rs`, `read/sanitize/tests.rs`, `inklkunn-markup/tests/author_html.rs` for IS-14), and
the supply-chain gates (`cargo deny check`, `cargo audit`).

### 7.2 Verification record (2026-10-31, handoff 004 T8)

The items RFC 004 adds to §7, re-run with the workspace test suite (prikk 0.55.0 on `PATH`, and again with prikk
shimmed off, where the count of `skipping: prikk not on PATH` lines is held to `EXPECTED_SKIPS`). As in §7.1, a row
says which tests carry the item and what they do **not** cover. The dev team wrote this record; the architect's
review re-verifies it.

| Item | Tests that carry it | Not covered |
|---|---|---|
| **INV-1, C-1g** an acceptance seals once, under the lease; busy with a depth; unauthorized refused before the lease | `inklkunn-core/tests/acceptance.rs` (real prikk): `an_acceptance_whose_base_is_the_tip_seals_and_the_log_shows_the_message`, `two_acceptances_racing_on_one_wiki_serialize_and_the_second_is_told_busy_with_a_depth`, `a_retried_accept_of_the_same_revision_seals_once`, `an_unauthorized_acceptor_is_refused_before_the_lease_is_taken`, `an_archive_export_and_a_checkpoint_refresh_hold_the_wiki_lease_and_an_acceptance_waits_for_them`; `inklkunn-core` `lease` and `acceptance` unit tests | Two **processes** racing (the unit tests race threads; the `flock` itself is tested in the signer) |
| **INV-1, INV-10, C-1b, C-1h** the reconciliation after every kind of act | `acceptance.rs`: `the_reconciliation_finds_nothing_after_every_kind_of_act`, `import_folder_produces_one_block_with_kind_import`; `create_wiki.rs`: `a_created_wikis_first_change_is_a_recorded_act_and_the_reconciliation_reports_nothing`; `inklkunn-core/tests/reconcile.rs` | A production history written before RFC 004 (no act rows): the reconciliation reports it, by design |
| **C-1h** the journal's records are write-once | `inklkunn-store/tests/acceptance_records.rs`, `acts.rs`, `recovery_acts.rs`, `proposals.rs`: raw-SQL refusals of an update, a delete and an insert over any taken key, per table, on both stores | A hand-edited database file (the triggers guard code paths, not someone with the file; the audit log note applies) |
| **C-1i** an overlap stops before `commit` and records both texts | `acceptance.rs`: `an_overlap_stops_before_commit_records_both_texts_and_the_repository_is_unchanged`; `inklkunn-core/tests/merge_corpus.rs` (the 120 spike pairs: exactly 99 clean, 21 overlaps, both texts); `merge/tests.rs` properties | Within-block merging (deferred by D-5 with a measurement hook) |
| **C-1g** failures: before `commit` nothing changes; after `commit` the wiki is flagged and reads are served | `acceptance.rs`: `a_failure_injected_before_commit_leaves_the_repository_unchanged_and_the_record_failed_with_the_word`, `a_failure_injected_after_commit_flags_the_wiki_and_reads_still_serve` | |
| **RR-1, RR-11, C-1c, C-1g** the serving process opens the key store; a server without the secret file reads, stores proposals and comments, and refuses every change to the history with one sentence; the command line and the server exclude each other; no secret reaches a log or a page | `inklkunn/src/serve/acceptor/tests.rs` (real prikk, real key store, a real socket): `a_start_without_the_secret_file_serves_a_page_and_refuses_a_write_with_one_sentence`, `a_start_with_the_secret_accepts_a_proposal_end_to_end_and_no_secret_reaches_a_log_or_a_page`, `a_secret_that_does_not_open_the_key_store_is_the_same_server_with_one_line_that_names_no_secret`, `a_wiki_the_command_line_holds_makes_the_servers_acceptance_busy_and_it_accepts_when_it_lets_go`, `a_wiki_the_server_is_signing_is_refused_to_the_command_line_by_name`, `a_wiki_flagged_needs_recovery_refuses_the_accept_though_the_signer_is_open`, `the_acceptor_is_built_after_the_start_up_work_has_recovered_a_flagged_wiki`; `serve/follow_up/tests.rs` (one worker, a bounded queue); `inklkunn-web/tests/proposals/accept.rs`, `tests/api/write.rs` (the sentence and the `signing-not-configured` problem) | The sign-in pages and the real `Identify` (U1 – U4): the tests stand a header-named identity behind the real router. A key store that appears after the start (a first `wiki create` while the server runs) is used from the next start |
| **C-1j** the kill test: SIGKILL at each step of an acceptance, then recovery | `inklkunn-signer/tests/acceptance_kill.rs`: `a_sigkill_at_each_step_of_an_acceptance_is_recovered_with_nothing_lost_or_made_twice` (fourteen kill points; the matrix is in the review request); `inklkunn-core/tests/recovery.rs` (15 tests: a queued patch completed, a torn commit discarded, a foreign queued patch a stop, a stale lock cleared even when prikk's pid check says alive (PL-8), an unknown lock kind a stop, no recovery without the lease, an interrupted recovery resumed, unreached-object warnings recorded, an unknown doctor shape a stop) | A kill of **recovery itself** at every step (one interrupted recovery is tested, not each step); a real SIGKILL inside each prikk call of the *creation* is the signer's `creation_kill.rs` |
| **C-1k** recovery operations need the lease and a recorded act | `inklkunn-signer/tests/recover.rs` (8, real prikk); `recovery_never_runs_without_the_lease_and_a_busy_wiki_is_told_so_with_nothing_done` | |
| **INV-4** the route enumeration covers every proposal route, the inbox, the watch form and every write endpoint | `inklkunn-web/tests/route_enumeration`, `routes::tests::every_route_that_can_show_wiki_data_is_guarded_and_the_rest_are_public`, the OpenAPI drift tests in both directions (`tests/api`) | |
| **C-3b** scope ∩ role; existence-neutral 404 on writes | `inklkunn-web/tests/api/write.rs` (a token with `propose` cannot accept, a private wiki answers as an absent one for four kinds of caller, an unauthenticated token is `invalid-token` first, `Retry-After`) | A real bearer token resolved from the store: sign-in is not served yet (RR-11); the test identity stands in |
| **INV-6** an open proposal is never rendered as the record | `inklkunn-web/tests/proposals/flows.rs` (`submitting_makes_a_proposal_held_for_review_with_the_text_that_was_sent`) and `review.rs` (`an_accepted_proposal_says_it_is_signed_into_the_history_and_links_to_its_change`: only an accepted proposal says so); the structural harness's proposal states and accept outcomes in both languages | |
| **T-7** a draft is its author's alone; the inbox leaks nothing to a non-reader | `inklkunn-store/tests/proposals.rs` and `inklkunn-core` `proposal/tests/drafts.rs` (a draft is invisible to another account and survives a restart); `inklkunn-web/tests/proposals/flows.rs` (`the_list_shows_what_was_sent_and_a_draft_only_to_its_author`, `a_draft_survives_a_session_and_is_resumed_with_its_text_and_summary`); `inklkunn-web/tests/inbox_watch` (a wiki restricted after the event leaks nothing) | |
| **T-4, INV-3** hostile proposed content is data | `inklkunn-web/tests/proposals/safety.rs` (hostile content in preview, diff output and the page), `tests/api/write.rs` (hostile JSON stored as text, escaped on output) | |
| **C-9b, C-9d** every quota refuses by name | `inklkunn-core/src/proposal/tests/quotas.rs` (both sides of each boundary); `inklkunn-core/src/check/tests.rs` (one check per wiki, the cap, a time in the future) | |

### 7.3 Verification record (2026-11-03, sign-in handoff U6: writes switched on)

The two tests of `crates/inklkunn/src/serve/writes_on/` (real prikk, a real key store, a real SQLite store, a real
socket; the binary's own `prepare` with its own `Identify`, nothing stood in) close the cells that §7.1 and §7.2 left
open because sign-in was not served: *a real bearer token resolved from the store* (C-3b), *an authenticated principal
with a role* (INV-4), and the stand-in identity of the RR-1 / RR-11 row. Accounts are made by the operator's
invitation and its page, sessions by `/-/sign-in` with a cookie jar that obeys the `__Host-` rules and the forms read
off the pages (a text area is sent with CR LF, as a browser sends it).

| Item | Tests that carry it | Not covered |
|---|---|---|
| **T-2, C-2a** sign-in through the page; the session cookie is `__Host-`, `Secure`, `HttpOnly`, `SameSite=Strict`, `Path=/`, no `Domain`; the double-submit cookie is spent; a wrong password and a forged double-submit token are refused; an invitation link works once; an ended session is no session | `writes_on::tests::an_invited_person_signs_in_proposes_is_reviewed_and_accepted_and_the_pages_say_so` | The throttles behind a proxy (G1 – G3), OpenID Connect against a real provider (F2) |
| **C-2b** a write by a signed-in person needs the session's CSRF token: a forged one, another session's, none, an empty one, and a post from another site each change nothing | the same test (mutation: the CSRF layer's `needs_token` made always false fails it at the forged token) | A cross-site form post in a real browser |
| **C-3a, C-3b** scope ∩ role: a `propose` token cannot review or accept, a `review` token cannot accept, a contributor's `accept` token cannot review or accept, an invalid token is `invalid-token`, a cookie with no CSRF token cannot write through the API | `writes_on::tests::api::a_script_with_scoped_tokens_proposes_comments_reviews_and_is_accepted_and_a_narrow_token_is_refused` | Token creation through the account page (G6 changes it) |
| **D9** nobody approves or asks for changes on their own proposal (a contributor is refused by role, a reviewer by D9, through the page and the API) | both tests | The page still offers the form to a proposer who is a reviewer; it is refused in words (observation, not a hole) |
| **INV-1, C-1g** propose, comment, approve, accept: one new block in `prikk log`, *Signed into the history* on the proposal, the change and the history; a retry writes nothing; a proposal whose base moved is re-authored (`reauthored: true`); an overlap stops with both texts and the repository unchanged | both tests | A kill during a web accept (the kill matrix of §7.2 stands) |
| **INV-5, INV-6** an open proposal is not the record (the page every reader sees and its badge are unchanged until acceptance); after an acceptance the badge comes from a check that ran afterwards (the verification page says *Verified*, with a time at or after the acceptance) | the first test (mutation: the follow-up's verify job made to return fails both) | |
| **RR-1, RR-11** the serving process opens the key store and no secret, password or cookie value reaches a log, a note or a page | the first test (the search covers what the operator and every visitor saw) | A core dump (A1: non-dumpable, `LimitCORE=0`) |

Also re-run: the structural, catalog, glossary, retired-words and stylesheet tests on every page state in both
languages; the sanitizer tests; the supply-chain gates (`cargo deny check`, `cargo audit`).

### 7.4 Verification record (2026-11-18, 0.3.0 readiness R-5; re-verified at R-6)

The items that "Added by v0.3 (0.3.0)" names, each test found by its name in the workspace and run with
`cargo test -p <crate> <name>` on the pinned compiler (1.99.1) with prikk 0.55.0 first on `PATH`. None of them printed
a `skipping:` line, so the tests that need a real prikk or a real bubblewrap ran. As in §7.1 – §7.3 a row says which
tests carry the item and what they do **not** cover; nothing is claimed beyond that, and where a path the threat model
names has no test, the cell says so. A file is named from `crates/` (`tools/` and `.github/` in full); a crate's unit
tests sit beside its code, its integration tests under `tests/`. The dev host's own root is Arch's (`/lib64` is a link
to `usr/lib`), so the tests that use the host's real bubblewrap ran on that layout only; the Debian and Ubuntu layouts
are the planted roots below, CI's Ubuntu run and the release image (the last two rows). The workspace-wide runs (with
prikk, and with prikk shimmed off) belong to the readiness report and are not repeated here. The dev team wrote this
record; the architect's review re-verifies it.

| Item | Tests that carry it | Not covered |
|---|---|---|
| **INV-11, C-17a** a **page edit** cannot set a status, a check, a link or a removal that only a curation proposal may; refused when sent, at every revision and at acceptance, before the signer | `inklkunn-core/src/knowledge/tests/curation.rs`: `a_page_edit_that_also_sets_a_status_is_refused_and_the_signer_is_not_asked`, `a_new_claim_that_arrives_decided_in_a_page_edit_is_refused_too`, `a_decided_claim_is_not_removed_by_a_page_edit`, `a_status_beside_a_page_edit_is_refused_when_it_is_sent_and_at_every_revision`, `every_way_the_acceptance_refuses_is_refused_when_it_is_sent` (a source's availability, each field of an existing link, a link taken away, a decided claim removed: each refused as `KnowledgeCurated` at submit and at revision), `a_review_date_is_named_by_the_proposal_that_set_it_and_only_a_curation_may_set_it`; `inklkunn-core/src/knowledge/tests/status.rs`: `a_new_claim_that_arrives_decided_is_refused_unless_the_proposal_is_a_curation`, `a_change_of_status_in_a_claim_that_exists_is_refused_unless_the_proposal_is_a_curation`, `a_sources_review_and_availability_are_set_by_a_curation_proposal_only`, `the_rule_the_page_and_the_submission_use_is_the_one_the_acceptance_uses`, `the_acceptance_refuses_the_same_outside_a_curation_proposal`; on a real history (real prikk), `inklkunn-core/tests/acceptance.rs`: `a_page_proposal_does_not_take_a_claim_and_its_links_away_and_a_curation_proposal_may` (sent: refused; accepted through the service: refused with `Rule::Status` naming the claim file, the history unchanged; the same files as a curation proposal are signed) | Someone with the repository's files rather than the service: the reconciliation (§7.1) finds a change nobody accepted, and does not judge knowledge text. The unit tests use a signer stand-in and a fake repository; only the last test is end to end. A rollback proposal that restores knowledge files: no test rolls back a change that wrote them |
| **INV-11, C-17a** an **import** sets no claim, source, status or check that only a curation proposal sets | `inklkunn-core/src/import/tests/knowledge.rs`: `an_import_sets_nothing_that_only_a_curation_proposal_sets` (a claim arriving with a decided community status and a source arriving with an availability answer: each refused naming its file, the signer never asked, no act recorded), `an_import_is_held_to_what_an_acceptance_holds_a_change_to`, `the_dry_run_says_what_the_run_would_refuse`, `knowledge_is_read_only_when_the_manifest_declares_the_extension_this_build_reads` (nine manifest shapes: a bundle that does not declare the extension imports no `knowledge/`), `a_bundle_that_declares_the_extension_has_its_claim_and_source_files_planned_and_the_extensions_directory_named` (the extension's own directory, with its claim threads, is named as not imported and "none of it is read"), `a_knowledge_file_that_does_not_read_or_is_not_a_claim_or_source_is_refused_by_rule_and_never_by_its_words`; `inklkunn-core/src/import/tests.rs`: `a_folder_that_carries_claims_with_a_community_status_imports_none_of_them`; and, for a source that already has a check, `inklkunn-core/src/import/tests/knowledge.rs`: `an_import_that_moves_a_checked_sources_reference_or_states_a_check_is_refused_by_name_and_nothing_is_written` (six cases: the reference moved with the old check left, with a new day, with the check cleared; the same reference with a new day or another answer; a new source that arrives already checked: each refused with the file and the field named, by the dry run and by the run, the signer never asked, no act recorded, the tip unchanged; the unchanged source is the control and the rest of the bundle is written); the 0.3.0 readiness test `serve::writes_on::tests::knowledge::the_knowledge_layer_works_end_to_end_on_a_real_prikk` offers the real exported bundle to a second wiki on a real prikk, and it is refused whole by file and rule for the status and review days it carries, nothing written | The import tests use a fake repository and a signer stand-in; the readiness test is the one that runs on a real prikk, and it exercises the refusal, not an accepted import of knowledge files onto a real history (this record claims none). `admin/tests.rs` judges a knowledge import under the operator's read limits through the command; it needs prikk and is not one of this row's tests |
| **INV-11, C-17a** a **system act** does not write the knowledge layer | `inklkunn-core/src/knowledge/tests/curation.rs`: `a_change_the_service_makes_for_itself_does_not_write_the_knowledge_layer` (a system act whose file is a claim: `Invalid`, the signer not asked; a page is still the system's to write); `inklkunn-core/src/import/tests/knowledge.rs`: `a_system_change_still_may_not_write_the_knowledge_layer_and_an_import_cannot_be_judged_by_a_service_that_cannot_read` (the refusal's sentence; an import through a service that cannot read the wiki is *unavailable* and the signer sees nothing) | A system act that renames a knowledge file (the guard looks at renames too; no test sends one). The only kinds are *system* and *import*; the recovery and maintenance operations are not system acts in this sense, and no test shows them leaving the knowledge layer alone |
| **INV-11, C-17a** the **generic write API** cannot write a knowledge file | `inklkunn-web/tests/api/write.rs`: `the_write_api_writes_no_claim_or_source_file_so_it_cannot_set_a_community_status` (a proposal carrying a claim that arrives *accepted* beside its page, and one carrying a source file: each answered 422 `path-outside-pages`, and no proposal is made) | The refusal is the API's own path check (`is_inside_pages`), not the acceptance's rule: the proposal service accepts knowledge paths, for the forms. Only the create-and-submit call is tried; the revision and draft calls share `propose/files.rs::prepare` and are not tried |
| **INV-11, C-17b** a **check carried across a moved reference** is refused at submit and at acceptance, and a check counts only when the proposal states itself | `inklkunn-core/src/knowledge/tests/reference_check.rs`: `a_source_moved_with_a_check_that_this_proposal_does_not_state_is_refused_before_the_signer_is_asked` (the old check carried, the tip's date with another proposal's id, a date with no proposal: each refused at acceptance on `last_reviewed`, the signer not asked, the proposal still held; the same move with its own check is accepted), `the_same_rule_refuses_it_when_it_is_sent_and_at_every_revision` (submit and revision: `KnowledgeCheckUnstated`; the check naming the draft's own id is sent; the same text on another proposal's revision is refused), `a_stated_check_holds_the_bounds_of_a_check_at_the_acceptance`, `the_validator_refuses_a_source_found_elsewhere_that_carries_the_old_check_by_field`, `a_check_stated_on_the_date_the_old_one_had_is_named_by_the_accepting_proposal_and_a_kept_one_is_refused`, `a_same_date_check_over_a_review_that_names_no_proposal_is_accepted_when_it_is_stated_and_refused_when_it_is_carried`; the merge (C-17e): `a_reference_moved_on_one_side_and_a_check_made_on_the_other_is_an_overlap_in_either_order`, `the_reviewers_two_orders_stop_the_acceptance_with_both_texts_and_never_write_a_check_on_the_new_reference` (an overlap, both texts recorded, the signer not asked); `inklkunn-core/src/knowledge/tests/status.rs`: `what_a_checked_source_is_and_where_it_is_found_is_curation_and_before_the_check_it_is_not` (a page edit may not move a checked source's reference, on both surfaces); on a real history, `inklkunn-core/tests/acceptance.rs`: `a_check_stated_by_the_proposal_that_moves_a_reference_is_accepted_and_a_carried_one_is_refused_on_a_real_history`; the form, `inklkunn-web/tests/proposals/curate_check.rs`: `a_changed_reference_ends_the_check_and_the_new_one_has_only_the_check_the_form_states`, `the_old_fields_beside_a_new_reference_are_refused_on_the_form_by_their_field_and_nothing_is_made` | The API has no curation call yet, so the rule is not shown through it; an import that moves a source is the gap of the *import* row above. White space alone as no move (K81) is in `status.rs` and is not repeated here |
| **C-17c** validation before the signer is asked, a refusal that names the file and the rule, never a half-read file; **a repository with planted invalid knowledge files serves its pages and lists them** | `inklkunn-core/src/knowledge/tests/index.rs`: `a_file_that_cannot_be_read_is_listed_and_nothing_is_read_from_it` (five planted files, an unknown key, a bad value, a stray file, a name that is no identifier and an over-long file: each listed with its rule, no claim or source read from any, the page still served), `the_index_is_bounded_and_a_tip_over_the_bound_still_serves_its_pages`; `inklkunn-core/src/knowledge/tests/health.rs`: `each_file_that_cannot_be_read_is_listed_with_its_rule_and_the_pages_are_still_served`, `the_list_is_walked_in_pages_by_a_cursor_stamped_with_the_tip`; `inklkunn-web/tests/search_health/main.rs`: `every_health_list_shows_its_planted_case_with_what_would_resolve_it` (the *knowledge files* page: path, rule and what would resolve it; a file named with markup shown as letters); `inklkunn-core/src/knowledge/tests/acceptance.rs`: `an_unsound_claim_stops_the_acceptance_before_the_signer_is_asked`, `a_claim_whose_source_is_missing_is_refused_by_name_and_rule`, `a_repository_with_invalid_files_still_takes_unrelated_changes`; `inklkunn-core/src/knowledge/tests/check.rs`: `a_file_that_is_not_sound_is_named_with_its_rule`, `a_refusal_names_the_file_and_the_rule_and_never_what_the_file_said`; `inklkunn-core/src/knowledge/tests/refusals.rs`: `a_missing_key_gives_no_half_read_claim`, `a_refusal_never_repeats_what_the_file_said`; real prikk, `inklkunn-core/tests/acceptance.rs`: `a_claim_with_its_source_and_its_block_is_signed_and_an_unsound_change_is_refused_before_the_signer` | The planted files are in a fake repository (the unit tests) or in the web test's world; no test plants them in a real prikk repository and then serves a page. The health list is read in one web test; its Japanese page is not read here |
| **C-17d** a reference is text, never `href`, and an archive address is not rendered; nothing is fetched; a bidirectional control in knowledge text is refused; text is printed escaped | `inklkunn-core/src/knowledge/tests/roundtrip.rs`: `a_text_of_a_claim_or_source_file_with_a_direction_character_does_not_read` (each of the twelve controls in a note and in a source's title, author, date and reference: refused as `Rule::Value` on its field; eight neighbouring code points, U+200B – U+200D among them, still read in a title), `a_form_refuses_a_direction_character_in_every_text_it_takes`; `inklkunn-web/tests/proposals/claims.rs`: `a_source_text_with_a_direction_character_is_refused_on_the_form_with_a_message_of_its_own`; `inklkunn-web/tests/knowledge_pages/main.rs`: `a_source_is_named_by_what_it_says_of_itself_and_its_whole_identifier_follows_in_code` (a reference that is a URL is printed in a sentence and there is no `href` to it; the whole identifier in `<code>`, once), `what_a_source_says_of_itself_is_escaped_and_on_one_line`; `inklkunn-web/tests/proposals/rendered.rs`: `a_changed_sources_new_identity_and_reference_are_on_its_lines` (the new reference is printed in `<bdi>`); `inklkunn-web/tests/knowledge_pages/thread.rs`: `every_text_is_printed_as_letters`; never fetched, by structure, `tools/boundary-check/tests/gates.rs`: `only_the_binary_depends_on_the_fetch_crate_and_the_fetch_crate_depends_on_the_driver_alone`, `only_the_fetch_crate_names_curl` (only the binary crate can reach the fetcher) | **An archive address is shown nowhere**: the only trace of a snapshot is *the snapshot changes* on a proposal's summary, so *never a link* holds because it is never shown, and no test shows an archive address as text. The no-`href` assertion is for the reference on the claim page; the proposal pages' `<bdi>` line asserts the markup, not the absence of a link. The scrub of the whole of Cf is `is_format_character`, which the code uses for bubblewrap's reason and `curl`'s standard error; no test shows the knowledge pages scrubbing it (they escape and collapse white space), and the zero-width joiners stay writable and shown, as C-17d intends. The structural gates show that the core cannot fetch; they do not read the knowledge code |
| **C-17g** a restricted wiki's thread answers through every route as an absent wiki does (the route enumeration); a thread is append-only and changes no claim | `inklkunn-web/tests/route_enumeration/main.rs`: `every_guarded_route_answers_a_restricted_wiki_exactly_as_one_that_is_not_there` (walks the route registry itself, so the claim page `/{slug}/-/claim/{id}` as a read and the post `/{slug}/-/claim/{id}/discuss` as a comment are each asked of a restricted and of an absent wiki, and the answers must be the same but for the echoed address); `inklkunn-web/tests/knowledge_pages/thread.rs`: `a_claim_the_wiki_does_not_hold_and_a_wiki_that_may_not_be_read_are_the_pages_they_always_were` (a restricted wiki that holds a claim: the post answers as the post to an absent wiki, in status, body and language header, and nothing of the wiki is in it), `a_comment_is_recorded_shown_in_order_with_its_number_and_never_changes_the_claim`; `inklkunn-core/src/proposal/tests/claim_thread.rs`: `the_thread_of_a_wiki_that_may_not_be_read_is_not_there_to_read_or_to_write_in` (on both stores: an account with no grant, an outsider and an anonymous visitor cannot read the thread; an observer reads and may not comment, and neither may an account with no grant), `a_discussion_changes_no_claim_no_file_and_makes_no_proposal`; `inklkunn-store/tests/claim_threads.rs`: `the_database_refuses_what_the_store_would_not_write` (raw SQL: an update, a delete, a replacing insert and a taken place in a thread are each refused as append-only), `the_memory_store_keeps_claim_threads`, `the_sqlite_store_keeps_the_same_claim_threads`; `inklkunn-core/tests/export_discussions.rs`: `a_claims_thread_is_exported_in_the_knowledge_extension_beside_the_claim_and_changes_nothing_of_it` (one JSON line per comment; the body a fenced text block, `<b>` kept as letters) | The enumeration's restricted wiki holds no claim and no thread, so the route walk shows that the refusal is made before any data is read, not that a thread's text never appears; the restricted wiki that holds a claim is tried for the post (`…_the_pages_they_always_were`), for the thread at the service (`claim_thread.rs`) and, since the 0.3.0 correction round, for every knowledge address: `inklkunn-web/tests/route_enumeration/main.rs`: `a_restricted_wiki_that_holds_a_claim_answers_every_knowledge_address_as_an_absent_wiki_does` (a restricted wiki whose page says a claim with a source, and a second view: the claim page, plain and `?view=`, *Why is this here?*, the views list and the comparison, and the API's `claims/{id}`, `sources/{id}`, `provenance/{title}` and `views/compare`, by GET and HEAD, to an anonymous visitor and to a signed-in non-member, each 404 and equal to an absent wiki's answer, with no sentence, wiki name or claim id in it; controls: the same addresses on a public wiki hold the claim, and a reader of the restricted wiki is let in; mutations: admitting any signed-in person fails it at the claim page, and admitting one only in the API's `run` fails it at `claims/{id}` while the whole API suite stays green). `views/compare/{page}` is not in the list (its control answers 503 on the fake repository). There is no thread route in the API. A claim comment raises no notification in this release (nothing in `notify` names a claim), so C-7b's rule has nothing to test here. The append-only triggers guard code paths, not someone with the database file |
| **C-17i** no word or number says *true*: the retired-words test holds both languages | `inklkunn-web/tests/retired_words.rs`: `no_message_of_any_language_uses_a_retired_word_and_the_allowlist_has_no_dead_lines` (every catalog message, English and Japanese, against the glossary's §3.1 list, which retires *true*, *false*, *proven*, *canonical*, *official*, *adopted* and *verified* and the Japanese terms), `the_check_covers_english_and_japanese`, `every_retired_english_word_is_found_wherever_it_hides`, `every_retired_japanese_term_is_found_and_ordinary_words_are_not_mistaken_for_one` (the check is shown able to fail), `verified_stays_prikks_word_for_the_history_alone` (the allowlist holds exactly the badge's label, once per language, and `Key::AssuranceVerified` is used by `wiki.rs` alone), `the_claim_pages_say_nothing_that_ranks` (every `claim.`, `why.` and `title.claim` message, at least forty keys); `inklkunn-core/src/knowledge/tests/refusals.rs`: `the_format_has_no_key_for_a_score_a_rank_or_a_truth`, `nothing_numeric_is_accepted_anywhere`; `inklkunn-core/src/knowledge/tests/index.rs`: `nothing_in_the_index_is_a_number_or_a_rank` | Text that is not a catalog message: a claim's own words, a source's title or a note (people's text), and the API's field names, which this test does not read. A word the glossary does not list. What *bearing* means (how a source speaks to a claim) is the glossary's and a reviewer's reading, not a test's |
| **INV-12, C-18a** `root_layout` for planted Arch-style, Debian-style and mixed roots | `inklkunn-prikk/src/sandbox/tests.rs`: `an_arch_style_root_gets_its_links_to_usr_lib_and_usr_bin` (the exact argument list), `a_debian_style_root_gets_its_loader_directory_not_arch_s` (`/lib64` to `usr/lib64`, `/sbin` to `usr/sbin`; Arch's `usr/lib` for `/lib64` is not assumed), `an_absent_entry_is_left_out_a_real_directory_is_bound_and_a_link_keeps_its_own_target` (a real `/bin` bound read-only, an absolute and a relative link target kept as read, an absent `/lib64` left out, a `/lib32` link), `a_file_where_an_entry_is_expected_is_left_out` | Only the argument lists are asserted: that a link leading outside the bound tree dangles is bubblewrap's behaviour, not the test's. No planted root is run through bubblewrap, and no NixOS-shaped root is planted at all (the fail-closed answer for one is the code's, and the real-probe row's). A link that cannot be read is left out in the code, and no test plants one |
| **INV-12, C-18a** the probe, prikk's sandbox and `curl`'s vector are tied to `root_layout` | `inklkunn-prikk/src/sandbox/tests.rs`: `prikks_sandbox_lays_out_its_root_as_root_layout_does_for_the_root_it_is_given` (two planted roots that differ in every entry that matters: the layout is in the command, first, whatever the root; the production command asks `/`), `the_probe_lays_out_its_root_as_root_layout_does_for_the_root_it_is_given` (a stand-in `bwrap` records what the probe gave it; the probe's flags are the sandbox's); `inklkunn-fetch/src/vector/tests.rs`: `the_system_view_is_the_hosts_own_layout_the_driver_builds`, `only_the_system_curl_the_ca_bundle_and_scratch_are_mounted` (nothing writable bound from the host; nothing but two read-only binds beside `/usr`); `inklkunn-fetch/tests/real_vector.rs` (real bubblewrap): `inside_the_vector_there_is_no_repository_no_key_no_home_and_a_read_only_system` | `curl`'s vector is tied to the host's root (`/`) only; its test plants no root. For prikk's sandbox no test lists the whole argument set, so *nothing else of the host is added* (no home, no `/etc`) is shown for `curl`'s vector in a real bubblewrap, and for prikk's by the mounts' test (`bwrap_binds_the_repository_read_only_and_the_scratch_read_write`), not by a closed list |
| **INV-12, C-18a, C-18b** the real probe, and the program bound is the program run | `inklkunn-prikk/src/sandbox/tests.rs`: `the_real_root_confines_a_dynamically_linked_program_or_says_why_not` (the probe runs `/usr/bin/true`, dynamically linked, on the host's own root; a host that cannot confine prints the guarded line, and the only failure is the layout's own, bubblewrap's `execvp … No such file or directory`), `a_prikk_that_is_a_link_is_bound_and_run_as_the_file_it_leads_to`, `a_prikk_that_is_a_link_inside_a_mounted_tree_runs_confined` (real bubblewrap), `the_bind_target_of_a_link_is_the_file_it_leads_to_and_of_anything_else_itself`; `inklkunn-fetch/src/fetcher/tests.rs`: `a_curl_that_is_a_link_is_the_file_it_leads_to`; `inklkunn/src/serve/tests.rs`: `the_real_probe_decides_the_real_start_and_an_injected_answer_refuses_on_any_host` | On the dev host the layout is Arch's; the same tests pass or skip, as the host allows, on other hosts, and the first prints its skip line. The Debian and Ubuntu layouts run in CI's Ubuntu job and in the image of the last row, not here. A host whose loader is elsewhere (NixOS) fails closed *in the code*; no host of that kind runs a test. `curl`'s bound link is tested at the path (`curl_path`), not in a real bubblewrap |
| **INV-12, C-18c** confined or refused: the server and the commands refuse to run prikk when bubblewrap cannot confine, with bubblewrap's first line; the only way round is `--dev-unconfined`, which prints a banner | `inklkunn/src/serve/tests.rs`: `without_the_dev_flag_a_host_that_cannot_confine_prikk_refuses_to_start` (an injected answer, so it holds on every host: the refusal carries bubblewrap's reason and names `--dev-unconfined`; nothing is created), `the_sandbox_decision_follows_the_answer_it_is_given_not_the_host` (a yes gives the confined policy, a no is refused, the dev flag never asks), `a_refusal_for_a_program_bubblewrap_cannot_find_names_the_loader_not_user_namespaces`, `a_started_server_answers_over_a_socket_with_its_headers_and_stops_when_told` (with the flag, the start's banner has the UNCONFINED line; it self-skips without prikk); `inklkunn/src/config/tests.rs`: `unconfined_is_a_flag_and_the_sandbox_follows_it` (no environment variable turns it on); `inklkunn-prikk/src/sandbox/tests.rs`: `a_bwrap_that_cannot_confine_says_why_in_its_own_first_line`, `the_reason_is_cleaned_and_bounded`, `a_bwrap_that_says_nothing_is_reported_by_its_exit_status`, `a_bwrap_that_works_and_one_that_is_missing_are_told_apart`, `every_way_a_call_dies_of_its_memory_ceiling_is_read_as_the_ceiling_and_a_refusal_is_not`; `inklkunn-prikk/tests/driver.rs`: `sandbox_tool_failures_and_deadlines_and_output_bounds_are_typed` (a failing bubblewrap at a call is *unavailable* and carries its own words); `inklkunn-fetch/tests/standin.rs`: `bubblewraps_own_refusal_is_a_sandbox_error_whatever_its_exit_code`, `the_probe_reports_a_sandbox_that_cannot_confine`, `a_program_that_cannot_be_started_is_a_typed_error` (`curl` is never run unconfined) | The refusals are tested through `Settings::sandbox_probed`, which the server and every command share, but no test runs a *command* (`wiki create`, `import-folder`, `export`, `recover`, `metrics`) on a host that cannot confine, and none shows a command's banner. `PrikkCli::open`'s own probe of bubblewrap (the driver, which the signer uses) is not tried with a bubblewrap that says no. The server's banner is asserted in a test that needs prikk |
| **INV-12, C-18e (CI half)** CI's confined tests on Ubuntu with no bubblewrap skip line allowed | `tools/floor-check/tests/floor.rs`: `the_test_only_prikk_is_one_value_in_both_workflows_and_is_never_a_floor` (applies the shape rules to the real `ci.yml` and `release.yml`: the with-prikk run keeps its output with `--nocapture` and `--no-fail-fast`, and has a `grep` of `with-prikk.log` that names all eight guarded fragments, `bubblewrap cannot confine`, `the confined policy`, `bwrap or curl not available` and `inklkunn 0.2.0 not found` among them, followed by `exit 1`), `the_test_only_prikk_shape_rules_catch_planted_failures` (the rules fail on a workflow with a fragment taken out), `both_workflows_lift_the_user_namespace_restriction_before_their_tests`, `the_user_namespace_rule_catches_planted_failures`; `tools/floor-check/tests/guarded_skips.rs`: `a_prikk_capability_is_reached_only_through_the_probe_module_of_each_test_crate`, `the_reviewers_shapes_are_planted_failures_of_the_rule`, `a_public_function_that_can_return_none_without_printing_is_a_planted_failure` (a test that needs prikk cannot skip without printing a guarded line); `inklkunn-prikk/src/sandbox/tests.rs`: `every_way_the_probe_fails_gives_a_line_the_with_prikk_guard_catches` (a missing, a refusing and a silent bubblewrap all give a line that has `skipping: bubblewrap cannot confine a process here`) | The Ubuntu run is CI's: no test here runs it. The guard is a `grep`; floor-check holds its shape. That a bubblewrap-dependent test which skips prints one of the guarded lines holds by the probe modules for prikk and by each test's own `println!` for the others (`real_vector.rs`, the sandbox tests): no test enforces the second part for every confined test. The user-namespace lift is read only for the jobs that run `cargo test`, not for the image job. R-6 re-reads the candidate's CI run (the last green run on record when this was written is 44108905975, on 67edaea) |
| **C-18e** the release workflow's image step: the built image is run once under docker with C-18d's settings and hardening, and nothing is published unless `wiki create` succeeds | **No test in the workspace reads this step**: nothing in `tools/` or `crates/` names it. What a test does hold is the line the step greps for, `inklkunn/src/admin/tests.rs`: `a_wiki_is_created_filled_exported_and_archived_through_the_commands_and_no_seed_shows_anywhere` (`wiki create` prints `created wiki <slug>`, with real prikk). The step is in `.github/workflows/release.yml`, job `image`, *The built image confines prikk*: `set -euo pipefail`, `--security-opt seccomp=unconfined`, `apparmor=unconfined` and `systempaths=unconfined`, `--cap-drop ALL`, `--security-opt no-new-privileges`, `--read-only --tmpfs /tmp`, a failure that ends the job before the two push steps that follow it in the same job, and a `grep` for `created wiki confine-check`. The record of its run: the rehearsal of 2026-11-17, run 44103325108, whose image jobs for amd64 and arm64 and the job after them succeeded (read from the run's record, not a test) | The step's text, its order before the push steps and the settings it passes are held by reading them and by the rehearsal, not by a test: an edit that moved the push before the check, or dropped a hardening option, would fail no test and would show only in the next rehearsal. `wiki create` is not tested to fail on a host that cannot confine (the refusal is tested at `Settings::sandbox_probed`, the row above). The rehearsal publishes nothing (`crates` and `release` are skipped in it). Podman's and Debian 13's measurements are SECURITY.md's, not this record's |

Also re-run: the structural, catalog, glossary, retired-words and stylesheet tests on every page state in both
languages; the sanitizer tests; the supply-chain gates (`cargo deny check`, `cargo audit`).

*End of Threat Model v0.3. Its headline is RR-1, stated so no one discovers it after depending on it: inklkunn
holds its wikis' signing keys by the owner's ruling, and everything in this model is built to make that
custody bounded, detectable, attributable and recoverable rather than invisible.*
### 7.5 Verification record (2026-11-25, 0.4.0 readiness R-5; re-verified at R-6)

The items v0.4 (0.4.0, RFC 006) adds: C-3d – C-3g, C-14f – C-14h, C-15d – C-15f, INV-13 and INV-14. The acceptance
criteria's half of the map is kept with the readiness review.
- **Written by the dev team** (the readiness map, Part B).
- **Re-verified by the architect:**
  - every test named below was found by its name in the tree at `b6d005f`;
  - the whole workspace passed on the pinned 1.99.1 with prikk 0.55.0 first (no guarded `skipping:` line), shimmed
    off, on 0.57.0 and on 0.58.0;
  - an independent review read the token layer (D-1) and the hidden-text reader.

`[P]` marks a test on a real prikk. A file is named from `crates/` without the `inklkunn-` prefix, as the map writes
it. **A GAP line says what no test covers**; nothing beyond the named tests is claimed.

#### C-3d. A governance file that cannot be read makes the wiki refuse every write, naming file and line, while it still reads
- `core/tests/governance_accept.rs::criterion_5_a_file_of_the_wrong_shape_written_outside_inklkunn_refuses_every_write_naming_the_file_and_line_while_reads_work` : [P] refused, named, reads work
- `core/tests/governance_accept.rs::criterion_5_a_directory_where_a_governance_file_belongs_refuses_every_write_naming_the_path` : [P] not-a-file state
- `core/src/authorize/tests/rules.rs::a_wiki_whose_governance_cannot_be_read_refuses_every_write_and_reads_on` : writes denied, reads allowed
- `core/src/authorize/tests/rules.rs::only_someone_who_may_read_the_wiki_is_told_why_its_writes_refuse` : reason only to readers
- `core/src/read/tests/rules.rs::a_governance_file_that_cannot_be_read_is_a_fault_with_its_file_and_line_and_the_defaults_decide` : fault with file, line
- `core/src/read/tests/rules.rs::a_directory_where_a_governance_file_belongs_is_a_fault_naming_the_path_and_never_the_defaults` : not-a-file fault
- `core/src/acceptance/tests/governance.rs::every_write_of_a_wiki_whose_governance_cannot_be_read_is_refused_naming_the_file_and_the_line` : acceptance refuses
- `core/src/appeal/tests/decide.rs::a_wiki_whose_rules_cannot_be_read_refuses_to_file_and_to_decide_like_every_write_and_says_why` : appeals refuse too
- `core/src/people/tests/grants.rs::a_wiki_that_cannot_be_seen_is_not_found_for_the_one_who_may_not_see_it_and_a_wiki_whose_rules_cannot_be_read_refuses` : grants refuse
- `web/tests/proposals/accept.rs::every_cause_of_a_refusal_has_a_case_that_names_it_on_the_page_in_both_languages` : unreadable-rules page cases
- `web/tests/api/governance.rs::a_wiki_with_no_rules_says_the_defaults_and_one_that_cannot_be_read_says_which_file_and_where` : API says file
- GAP: see criterion 5 (nothing through the running product).

#### C-3e. Governance files are read only from the default view's tip, and refused in a proposal in any other view
- `core/src/read/tests/rules.rs::only_the_default_views_tip_is_read` : other view's files ignored
- `core/src/acceptance/tests/governance.rs::a_governance_file_in_a_view_that_is_not_the_default_one_is_refused_by_name` : refused at acceptance
- `core/src/acceptance/tests/governance.rs::a_proposal_in_another_view_is_judged_under_the_lease_by_the_rules_of_the_default_view_as_it_is_now` : rules of default view
- `core/tests/governance_accept.rs::criterion_3_each_refusal_of_a_change_to_the_rules_is_by_name_and_leaves_the_repository_and_the_proposal_alone` : [P] alt view refused, untouched
- `core/src/governance/tests/refusals.rs::a_governance_file_in_an_alternative_view_is_refused` : validator rule
- GAP: refused at acceptance only. `refuse_outside_default_view` has no caller outside the acceptance (`core/src/acceptance/governance.rs:266`), so creating or submitting such a proposal succeeds and no test asserts otherwise.

#### C-3f. The hatch: an admin can always accept a change to `governance/`, no approvals; the record names it
- `core/tests/governance_accept.rs::criterion_4_a_policy_asking_for_more_approvals_than_anyone_can_give_is_accepted_with_a_warning_and_an_admin_repairs_it_by_the_hatch` : [P] hatch accepted, record names it
- `core/src/acceptance/tests/governance.rs::the_hatch_is_an_admins_with_a_credential_that_carries_the_admin_scope_and_never_a_maintainers` : admin scope only
- `core/src/acceptance/tests/governance.rs::the_hatch_is_for_a_change_to_governance_only_and_an_admin_needs_the_approvals_for_a_page` : rules only
- `core/src/acceptance/tests/governance.rs::an_admin_cannot_carry_a_page_through_the_hatch_beside_a_no_op_edit_of_the_rules` : no smuggling
- `core/src/acceptance/tests/governance.rs::the_hatch_checks_for_itself_that_every_path_it_covers_is_a_governance_file` : path check
- `core/src/acceptance/tests/governance.rs::the_hatch_lifts_the_rule_against_accepting_ones_own_change_to_the_rules_and_no_other` : own-change rule lifted
- `core/src/acceptance/tests/governance.rs::a_constitution_that_asks_an_admin_for_a_policy_change_is_obeyed_and_the_admin_uses_the_hatch` : constitution cannot bar
- `bin/src/serve/writes_on/tests/governance.rs::a_policy_accepted_through_the_api_changes_who_may_accept_and_the_warning_and_the_hatch_are_the_pages_and_the_tokens` : [P] admin token hatch
- `web/tests/policy/decisions.rs::an_acceptance_under_no_rules_of_the_wikis_own_says_the_default_rules_and_the_hatch_says_it_was_used` : page names hatch
- GAP: none.

#### C-3g. Protections and restrictions decided in the core, never in a template; each refusal names cause, reason and end
- a restriction caps the rung inside `authorize()`:
  - `core/src/authorize/tests/rules.rs::a_cap_lowers_the_rung_after_entry_and_none_caps_nothing` : cap inside authorize
  - `core/src/people/tests/restrictions.rs::the_restriction_is_asked_about_for_every_write_by_an_account_and_never_for_a_read` : every write, no read
- a protection limits acceptance, judged before the lease and again under it:
  - `core/src/acceptance/tests/protections.rs::a_protection_set_between_the_early_judgement_and_the_lease_is_seen_under_the_lease` : judged again under lease
  - `core/tests/protections.rs::criterion_7_a_protection_set_after_the_early_judgement_and_before_the_signer_is_seen_under_the_lease` : [P] same, real signer
  - `core/src/acceptance/tests/protections.rs::a_protection_limits_acceptance_only_so_declining_asking_for_a_revision_and_superseding_stay_with_the_policy` : acceptance only
- the acceptor must still hold the accept rung under the lease (G-T1 F-1):
  - `core/src/acceptance/tests/lease_rung.rs::an_acceptor_demoted_by_a_grant_between_the_early_judgement_and_the_lease_is_refused_not_allowed_and_nothing_is_signed` : demoted, refused
  - `core/src/acceptance/tests/lease_rung.rs::an_acceptor_restricted_between_the_early_judgement_and_the_lease_is_refused_restricted_and_nothing_is_signed` : restricted, refused
  - `core/src/acceptance/tests/lease_rung.rs::the_rung_is_judged_before_the_protection_so_a_restricted_acceptor_is_told_the_restriction_and_not_the_protection` : cause order
- each refusal names its cause (closed list, no wildcard), page and API:
  - `web/tests/common/causes.rs::there_is_a_sample_of_every_cause_and_the_list_of_causes_is_whole` : every cause sampled
  - `web/tests/proposals/accept.rs::every_cause_of_a_refusal_has_a_case_that_names_it_on_the_page_in_both_languages` : page case per cause
  - `web/tests/api/write/refusals.rs::every_cause_of_a_refusal_comes_to_a_problem_that_names_it_in_both_languages` : problem per cause
  - `web/tests/api/write/refusals.rs::each_code_and_each_name_of_a_refusal_is_written_in_the_description_of_the_api` : OpenAPI names them
  - `web/tests/api/write/refusals.rs::every_word_the_acceptance_can_fail_with_is_in_the_description_of_the_problem_and_is_the_one_sent` : failure words in OpenAPI
  - `web/tests/proposals/accept.rs::every_answer_of_the_acceptance_is_a_page_in_the_words_of_the_glossary_in_both_languages` : words, no operator leak
- reason and end are said:
  - `core/src/people/tests/restrictions.rs::the_restricted_person_is_told_the_reason_and_the_end_by_every_service_that_refuses_them_and_no_one_else_is` : restriction reason, end
  - `web/tests/people/refusals.rs::a_restricted_person_is_told_the_reason_and_the_end_by_the_form_that_would_have_let_them_propose` : page shows both
  - `web/tests/proposals/protections.rs::the_display_is_in_both_languages_and_the_reason_is_text_never_markup` : protection reason, escaped
- never in a template:
  - `web/tests/catalog_checks/refusals.rs::no_template_says_a_sentence_of_a_refusal_in_any_language` : scan templates for sentences
  - `web/tests/catalog_checks/refusals.rs::no_template_decides_anything_a_template_shows_a_presence_and_nothing_more` : scan templates for decisions
  - `web/tests/catalog_checks/refusals.rs::the_scans_of_the_refusals_are_shown_able_to_fail` : scans proven able to fail
- GAP: none.

#### C-14f. Moderation is a recorded, attributed, reversible act; its log is readable by the wiki's readers and never carries hidden content; never scripted through the API
- never through the API:
  - `web/tests/route_enumeration/web_only.rs::every_write_form_of_a_wiki_is_listed_as_web_only_or_as_ordinary` : new POST form must be classed
  - `web/tests/route_enumeration/web_only.rs::a_token_of_the_strongest_scope_reaches_no_web_only_act_and_nothing_is_changed` : accept and admin tokens refused
  - `web/tests/route_enumeration/web_only.rs::a_token_that_does_not_carry_the_scope_of_the_act_reaches_no_web_only_act` : weak scopes refused
  - `web/tests/route_enumeration/web_only.rs::the_session_of_an_admin_does_each_web_only_act_with_the_body_the_token_tests_send` : control: session does act
  - `web/tests/route_enumeration/web_only.rs::the_route_table_marks_exactly_the_web_only_acts` : marks equal the list
  - `web/tests/route_enumeration/web_only.rs::a_request_with_a_token_and_the_admin_session_is_a_token_request_and_is_refused` : token wins over session
  - `web/tests/route_enumeration/web_only.rs::the_api_document_says_these_acts_are_web_only_and_has_no_path_that_does_one` : OpenAPI has no path
  - `web/tests/api/governance.rs::the_document_says_moderation_restrictions_protections_grants_and_appeal_decisions_are_web_only` : document says so
- recorded and attributed:
  - `web/tests/tombstones/acts.rs::one_hide_is_one_act_with_one_id_and_one_time_and_the_audit_trail_names_the_act` : act id, audit
  - `core/src/people/tests/restrictions.rs::each_restriction_act_is_audited_with_the_rung_and_the_block_and_the_record_names_them_too` : restriction audited
  - `core/src/acceptance/tests/protections.rs::setting_renewing_and_lifting_are_audited_with_the_actor_the_rung_and_the_block` : protection audited
  - `core/src/people/tests/grants.rs::each_grant_is_an_audited_act_naming_the_rung_the_block_and_what_changed_and_it_is_recorded_before_the_record` : grant audited
  - `core/src/appeal/tests/decide.rs::each_decision_is_audited_with_the_rung_and_the_block_before_the_record_and_never_the_words` : appeal audited
- reversible:
  - `web/tests/tombstones/acts.rs::an_unhide_restores_every_surface_exactly` : hide undone
  - `core/src/people/tests/restrictions.rs::a_renewal_replaces_the_restriction_and_ends_from_now_and_a_lifting_ends_it_early` : restriction lifted
  - `core/src/acceptance/tests/protections.rs::renewing_extends_it_lifting_ends_it_and_neither_works_on_nothing` : protection lifted
- log public to readers, no hidden content:
  - `web/tests/tombstones/acts.rs::the_log_lists_the_item_the_category_the_role_and_the_date_never_the_content` : page log, no content
  - `web/tests/api/governance.rs::the_moderation_log_is_rows_with_no_text_no_name_and_no_note_and_is_read_by_everyone_who_reads_the_wiki` : API log, readers
  - `web/tests/api/governance.rs::a_wiki_you_may_not_read_answers_every_member_as_one_that_is_not_there` : restricted wiki closed
  - `web/tests/tombstones/acts.rs::the_note_is_for_the_moderate_rung_and_no_name_is_in_a_tombstone` : note private, no name
  - `bin/src/serve/writes_on/tests/readiness.rs::governance_and_moderation_work_end_to_end_on_a_real_prikk` : [P] public log, no words, no name
- GAP: none.

#### C-14g. Appeals are bounded (one open per action per person, plus quotas) and decided by someone other than the actor
- `core/src/appeal/tests/file.rs::a_second_open_appeal_against_the_same_action_by_the_same_person_is_refused_and_names_the_first` : one open per action
- `core/src/appeal/tests/limits.rs::a_person_files_so_many_appeals_a_day_and_the_next_is_refused_by_name_with_when_it_will_be_possible` : daily quota
- `core/src/appeal/tests/limits.rs::a_wiki_holds_so_many_open_appeals_and_the_next_is_refused_by_name_until_one_is_decided` : wiki queue bound
- `core/src/appeal/tests/limits.rs::a_person_holds_so_many_open_appeals_and_the_next_is_refused_by_name_until_one_of_theirs_is_decided` : person bound
- `core/src/appeal/tests/limits.rs::the_default_limits_are_the_documented_ones` : defaults documented
- `core/src/appeal/tests/decide.rs::nobody_decides_an_appeal_against_their_own_action_and_it_is_said_by_name` : not the actor
- `core/src/appeal/tests/decide.rs::nobody_decides_their_own_appeal` : not the appellant
- `core/src/appeal/tests/file.rs::an_appeal_is_one_bounded_text_with_line_breaks_and_without_control_characters` : text bounded
- `web/tests/appeals/decisions.rs::a_person_files_so_many_appeals_a_day_and_the_next_is_refused_naming_the_limit` : page names limit
- `web/tests/appeals/decisions.rs::the_one_who_acted_and_the_appellant_are_refused_by_name_and_the_appeal_stays_open` : page refuses by name
- `bin/src/config/tests.rs::the_three_limits_on_appeals_have_the_documented_defaults_and_named_refusals` : operator settings
- GAP: none.

#### C-14h. A maintainer cannot restrict a maintainer or an admin; a restriction is time-limited by the platform's limit and told with reason and end
- `core/src/people/tests/restrictions.rs::a_maintainer_cannot_restrict_a_maintainer_or_an_admin_an_admin_can_restrict_a_maintainer_and_nobody_restricts_an_admin_or_themselves` : rung rule exact
- `core/src/people/tests/rules.rs::a_maintainer_cannot_restrict_a_maintainer_or_an_admin_an_admin_can_restrict_a_maintainer_and_nobody_restricts_an_admin` : rule table
- `web/tests/people/forms.rs::a_maintainer_cannot_restrict_a_maintainer_or_an_admin_and_an_admin_restricts_a_maintainer_but_not_an_admin` : form refuses
- `core/src/people/tests/restrictions.rs::a_restriction_is_at_most_the_operators_limit_and_the_refusal_names_it` : limit enforced, named
- `web/tests/people/forms.rs::a_restriction_longer_than_the_operators_limit_is_refused_naming_the_limit_and_so_is_one_with_no_reason` : page refuses, names
- `core/src/people/tests/restrictions.rs::a_restriction_ends_by_the_clock_at_its_end_and_not_a_second_before_and_nothing_is_written_for_it_to_end` : ends by clock
- `core/src/people/tests/restrictions.rs::the_restricted_person_is_told_the_reason_and_the_end_by_every_service_that_refuses_them_and_no_one_else_is` : told reason, end
- `bin/src/serve/writes_on/tests/people.rs::a_restriction_set_through_the_product_refuses_the_restricted_accounts_writes_with_the_reason_and_the_end` : [P] through the product
- GAP: none.

#### C-15d. No surface serves hidden content (INV-13); a tip's content cannot be hidden, its author and summary can
- as 8-i (the 15 `surface_*` tests, the gate, the unchecked tests, the end-to-end test) and 8-v (tip)
- `web/tests/tombstones/reader.rs::a_difference_between_two_later_blocks_that_both_keep_the_hidden_text_is_hidden_on_both_sides` : later diffs masked
- `web/tests/tombstones/reader.rs::a_page_moved_without_touching_its_bytes_is_hidden_and_a_move_with_an_edit_is_not` : moves tracked
- `web/tests/tombstones/texts.rs::why_is_this_here_quotes_nothing_of_a_hidden_text_and_still_follows_the_page_across_it` : provenance masks text
- `web/tests/tombstones/texts.rs::the_apis_revise_refuses_to_copy_the_hidden_text_into_a_new_revision` : API revise cannot copy
- `web/tests/policy/closed.rs::a_store_that_cannot_say_what_is_hidden_shows_the_tombstones_place_and_never_the_summary` : fails closed
- `core/tests/read_path.rs::a_real_historys_writers_are_what_prikks_show_says_and_a_hide_hides_exactly_what_its_change_wrote` : [P] real history
- GAP: none (the hidden claim thread has no API member, by design).

#### C-15e. The export carries tombstones, never hidden content
- as 13-ii; `core/tests/export_suppression.rs::nothing_hidden_or_hiding_a_person_is_in_any_file_and_a_person_is_listed_only_for_what_is_not_hidden` is the whole-bundle check
- GAP: as 13-ii (stand-in only for proposal revisions, content parts and thread comments hidden through the form) and 13-i (no schema for history/users).

#### C-15f. Seeing hidden content is the `moderate` rung's alone, by an explicit act that is audited
- `web/tests/tombstones/acts.rs::show_hidden_content_is_audited_and_only_the_moderate_rung_gets_it` : audit, rung gate, no-store
- `web/tests/tombstones/reveal.rs::the_moderate_rung_shows_the_hidden_text_of_each_kind_of_item_to_nobody_else_and_an_unhide_restores_every_surface` : three kinds, nobody else
- `web/tests/tombstones/reveal.rs::the_comment_of_a_claims_thread_is_hidden_shown_by_the_moderate_rung_alone_and_restored_by_an_unhide` : thread comment
- `web/tests/route_enumeration/web_only.rs::a_token_of_the_strongest_scope_reaches_no_web_only_act_and_nothing_is_changed` : show act refused to tokens
- GAP: [S] only; no real-prikk test of the show act.

#### INV-13. No surface serves hidden content to a principal without the `moderate` rung
- as C-15d; the `moderate` rung itself reads tombstones everywhere but the one reveal (`surfaces.rs` loops over four viewers including the moderator; `gate.rs` allows exactly one reveal route)
- GAP: none beyond C-15d.

#### INV-14. An admin of a wiki can always change its `governance/`
- `core/src/acceptance/tests/hatch.rs::a_protection_that_names_the_rules_does_not_hold_the_hatch_up_and_does_not_open_it_to_anyone_else` : protection on rules, hatch passes
- `core/src/acceptance/tests/hatch.rs::the_hatch_is_not_held_up_by_a_protection_that_asks_a_review_when_the_policy_asks_for_no_approval` : review protection
- `core/src/acceptance/tests/hatch.rs::a_platform_limit_lowered_after_the_rules_were_accepted_does_not_hold_the_hatch_up` : lowered limit
- `core/src/acceptance/tests/hatch.rs::a_change_that_stays_above_a_lowered_limit_is_refused_naming_the_limit_even_to_an_admin_and_the_admin_lowers_it_in_the_same_change` : limit still binds the content
- `core/src/authorize/tests/rules.rs::an_admin_is_never_capped_so_that_the_wiki_can_always_change_its_rules_and_every_other_rung_is` : admin never capped
- `core/src/people/tests/restrictions.rs::an_admin_is_not_held_down_by_a_restriction_it_has_on_record_so_the_rules_can_always_be_changed` : old restriction ignored
- `core/src/people/tests/atomic.rs::the_store_will_not_take_the_last_admin_who_can_sign_in_and_does_not_count_a_disabled_one` : last admin kept
- `core/src/people/tests/rules.rs::the_last_admin_who_can_sign_in_is_not_demoted_or_revoked_and_a_change_that_changes_nothing_is_refused` : last admin guard
- `core/src/acceptance/tests/governance.rs::a_constitution_that_asks_an_admin_for_a_policy_change_is_obeyed_and_the_admin_uses_the_hatch` : constitution cannot lock
- `core/tests/governance_accept.rs::criterion_4_a_policy_asking_for_more_approvals_than_anyone_can_give_is_accepted_with_a_warning_and_an_admin_repairs_it_by_the_hatch` : [P] locked wiki unlocked
- `core/tests/governance_accept.rs::criterion_5_the_repair_by_an_admin_works_end_to_end_and_nothing_else_does` : [P] unreadable rules repaired
- `core/tests/governance_accept.rs::d1_a_directory_where_the_policy_belongs_is_cleared_and_the_file_written_by_one_admins_proposal` : [P] stuck state repaired
- `core/src/acceptance/tests/governance.rs::the_repair_does_not_open_the_wiki_to_anything_but_the_rules` : repair limited to rules
- GAP: the two obstacles named by the readiness gap (a protection naming `governance/`, a lowered limit) are [S] only; the [P] hatch tests do not plant them. Note the design choice the lowered-limit test records: the hatch lifts approvals and the rung, not the limit on the content.

### 7.6 Verification record (2026-11-27, 0.5.0 readiness R-5; re-verified at R-6)

The items v0.5 (0.5.0, RFC 007) adds: C-5a – C-5h (T-5 rewritten), C-15g, C-15h, C-17k, INV-13's new surfaces and RR-17.
The acceptance criteria's half of the map is kept with the readiness review.
- **Written by the dev team** (the readiness map, Part B).
- **Re-verified by the architect:**
  - every test named below (167 across the whole map) was found by its name in its file in the tree at `30f94ea`;
  - the gates ran on that tree;
  - every GAP line is kept as written.
- A file is named from `crates/` without the `inklkunn-` prefix, and `[P]` marks a real prikk.
- **A GAP line says what no test covers**, and nothing beyond the named tests is claimed.

- **C-5a** checksums verified strictly when present (every file against the file the manifest names, and every file the import reads that it does not name); their absence said; a directory only, no link followed; dry run first, bounded; admin's act.
  - `core/src/import/bundle/tests.rs::checksums_that_are_present_are_verified_for_every_file_and_a_lie_a_gap_and_a_stranger_each_refuse_by_name` : lie, gap, stranger, every kind of file hashed; `none in the bundle` said
  - `core/src/import/bundle/tests.rs::the_checksums_are_the_file_the_manifest_names_and_never_a_fixed_name` : the manifest's name is read, no fixed name
  - `core/src/import/bundle/tests.rs::a_hostile_walk_is_refused_by_the_folder_imports_rules_for_the_files_a_bundle_shares_with_it` : symlinks, hard links, reserved names, path caps
  - `core/src/import/bundle/tests.rs::the_plan_reads_and_judges_and_writes_nothing_at_all` and `bin/src/admin/bundle_tests.rs::a_dry_run_prints_the_plan_of_each_fixture_and_writes_nothing_anywhere` : dry run writes nothing
  - `bin/src/admin/bundle_tests.rs::import_bundle_parses_with_create_options_and_its_own_and_has_no_way_to_skip_checksums_or_change_the_licence` : no flag skips checksums
  - `bin/src/admin/tests/import_bundle_tests.rs::a_run_makes_the_wiki_with_its_history_one_block_a_revision_and_audits_it` : [P] one audited act of the operator's CLI
  - `core/tests/import_replay.rs::a_mediawiki_dump_comes_in_with_its_history_every_revision_a_block_and_the_pages_end_as_the_bundle_has_them` : [P] a run with checksums: every block's notice says `Verified`
  - `core/src/import/bundle/tests/corrections.rs::the_bundles_identity_is_the_checksums_files_digest_or_a_digest_of_the_files_read` : V-6
  - `web/tests/route_enumeration/main.rs::no_web_or_api_route_imports_discards_or_creates_a_wiki` : no web or API route imports, discards or creates a wiki (closed at R-6's Z round, Z-3)
  - GAP: the walk is the folder import's (shared), proven here only through the bundle's own refusals.
- **C-5b** a prikk archive import never adopts carried keys. **Unchanged by 0.5.0** (no archive import is added; a bundle carries no key input: only pages, attachments, sidecars, history, `users.yaml`, the manifest are read).
  - `core/src/import/bundle/tests.rs::what_the_bundle_says_that_this_build_does_not_know_is_kept_in_the_report_and_never_read` : an unknown key or field is reported and never read
  - `core/tests/import_interwiki.rs::a_bundles_own_policy_and_constitution_are_never_written_by_an_import` : [P] a bundle's own `governance/policy.yaml`, `constitution.yaml`, `interwiki.yaml` are never written: only the map from the manifest
  - `core/tests/import_replay.rs::a_mediawiki_dump_comes_in_with_its_history_every_revision_a_block_and_the_pages_end_as_the_bundle_has_them` : [P] every block is the wiki's own system act, signed with the wiki's keys (`verify` ok)
  - GAP: no new test of an archive import; nothing in 0.5.0 changes it.
- **C-5c** imported content goes through the same sanitizer and path mapping as a proposal, at every revision, and arrives as the wiki's own changes; the author and time are data, never a signature or trust label; never linked to a local account; the report is the plan, before anything is written.
  - `core/src/import/bundle/tests.rs::every_revision_text_is_judged_as_a_page_is_by_its_frontmatter_and_the_page_cap` : every revision
  - `core/src/import/bundle/tests/corrections.rs::two_paths_that_differ_only_in_case_are_refused_when_held_at_the_same_moment` : the path mapping's case rule over lifetimes
  - `core/tests/import_replay_history.rs::each_kind_of_record_does_what_the_plan_said_and_the_sources_facts_are_the_messages` : [P] the wiki's change, the source's facts as typed trailers
  - `web/tests/imported_history/main.rs::a_source_name_is_text_and_is_never_linked_to_an_account_even_one_of_the_same_name_or_one_with_markup` : no link, no match
  - `web/tests/imported_history/main.rs::an_imported_revision_says_who_wrote_it_in_the_wiki_it_came_from_and_when_and_the_page_says_where_it_came_from` : nothing says "Made by"; no trust label
  - `bin/src/admin/bundle_tests.rs::a_dry_run_prints_the_plan_of_each_fixture_and_writes_nothing_anywhere` : the report before a run
- **C-5d** a bundle's history is a claim: `at`, author, licence, `rev` recorded as the imported wiki's and never shown as inklkunn's facts; within a page its file's order is its history.
  - `core/src/import/bundle/tests.rs::a_history_files_own_order_is_its_history_and_times_are_compared_as_instants` : wrong `parent`, repeated `rev`, `at` out of order, instants
  - `bin/src/admin/bundle_tests.rs::every_refusal_of_the_criterion_is_named_the_same_on_a_dry_run_and_on_a_run_and_nothing_is_written` : the `order` and `time-order` cases through the command
  - `core/src/import/bundle/tests/corrections.rs::a_time_after_the_year_9999_is_refused_in_the_plan_and_the_last_second_of_it_is_not` : V-5
  - `core/src/import/bundle/tests/corrections.rs::two_histories_that_hold_one_path_at_overlapping_times_are_refused_naming_both` : V-7
  - `bin/src/admin/tests/import_bundle_tests.rs::an_exported_wiki_imported_and_exported_again_keeps_its_times_as_the_sources_and_its_authors_as_names` : [P] the time is recorded `at_from: source`, never the wiki's own act time
  - `web/tests/imported_history/main.rs::an_imported_revision_says_who_wrote_it_in_the_wiki_it_came_from_and_when_and_the_page_says_where_it_came_from` : the source's date is labelled *originally*, the import's day is in the notice only
- **C-5e** bounds: revision cap (set from measurement), page cap at every revision, bytes of `history/`, record fields by type; cost stated before the run; nothing fetched, no converter run.
  - `core/src/import/bundle/tests.rs::a_bundle_over_the_revision_cap_is_refused_with_the_count_the_cap_and_the_way_on` : the cap and the history-bytes cap
  - `core/src/import/bundle/tests/corrections.rs::the_revision_cap_is_applied_before_any_patch_is_applied` : V-3, the count is the whole answer
  - `core/src/import/bundle/tests/corrections.rs::a_planted_history_over_the_cap_is_refused_in_the_time_it_takes_to_read_it` : V-3, 20,000 records, under 5 s
  - `core/src/import/bundle/tests/corrections.rs::the_bytes_the_patches_of_a_bundle_handle_are_bounded_apart_from_the_revision_cap` : V-3, the bytes patches handle
  - `core/src/import/bundle/tests.rs::every_revision_text_is_judged_as_a_page_is_by_its_frontmatter_and_the_page_cap` : page cap at every revision
  - `core/src/import/bundle/tests.rs::what_the_bundle_says_that_this_build_does_not_know_is_kept_in_the_report_and_never_read` : record fields by their types, a known field of the wrong type refuses
  - `core/src/import/bundle/tests.rs::the_replays_estimate_is_the_fit_to_the_two_measurements` and `bin/src/admin/bundle_tests.rs::a_dry_run_prints_the_plan_of_each_fixture_and_writes_nothing_anywhere` : the estimate and *one block each (the cap is 1000)* said before the run
  - `tools/boundary-check/tests/gates.rs::only_the_driver_the_signer_and_the_fetcher_spawn_a_process` and `tools/boundary-check/tests/gates.rs::only_the_fetch_crate_names_curl` : the import code cannot start a converter or fetch a URL (structural; no hostile-URL fixture)
- **C-5f** no half-history is ever served; the wiki appears only when complete; a killed import's leftovers are reported by the sweep and removed only by `wiki discard-unfinished`, refused for any wiki ever stored.
  - `core/tests/import_replay.rs::an_import_stopped_after_any_step_leaves_nothing_a_reader_can_reach_and_what_the_sweep_keeps_a_person_discards` : [P] every step
  - `core/tests/import_replay.rs::a_mediawiki_dump_comes_in_with_its_history_every_revision_a_block_and_the_pages_end_as_the_bundle_has_them` : [P] invisible at every step before `Stored`
  - `core/tests/import_replay_history.rs::a_file_that_changed_since_the_plan_fails_the_import_in_the_middle_and_nothing_of_it_remains` : [P] a survived failure leaves nothing
  - `bin/src/admin/tests/import_bundle_tests.rs::discard_unfinished_asks_for_the_id_again_removes_exactly_what_the_start_would_not_and_is_audited` : [P] the person's act, audited
  - `bin/src/admin/tests/import_bundle_tests.rs::discard_unfinished_checks_the_mark_and_the_store_before_it_says_what_it_found` : [P] refused for a stored wiki
  - `core/tests/import_replay_history.rs::a_creation_that_is_alive_is_not_discarded_and_an_import_counts_for_no_participation` : [P] refused while alive
  - `store/tests/acts.rs::the_sqlite_store_stores_a_wiki_with_its_whole_history_or_nothing` : one transaction
  - `bin/src/serve/writes_on/tests/readiness_0_5_0/kill_real.rs` : [P] a real `SIGKILL` of a running `wiki import-bundle` between two blocks; not listed, answered as absent, kept by the sweep, removed exactly by `discard-unfinished`, imported again (closed at R-6's Z round, Z-2)
  - GAP: the other steps' kills are a panic in the step observer, as the core kill tests'.
- **C-5g** checksums show integrity, not authorship.
  - `web/tests/imported_history/main.rs::an_imported_revision_says_who_wrote_it_in_the_wiki_it_came_from_and_when_and_the_page_says_where_it_came_from` : the notice words (*the files of the bundle were checked against its checksums*) say what was checked and claim no author
  - GAP: gap 11: no operator document and no test says it in words; the threat model alone.
- **C-5h** a licence is never relabelled; the wiki takes the bundle's (or the one the admin declares, said); an incompatible licence refuses.
  - `core/src/import/bundle/tests.rs::the_wiki_takes_the_bundles_licence_and_never_another` : a different licence given is refused
  - `core/src/import/bundle/tests.rs::a_page_whose_licence_the_wiki_cannot_take_refuses_and_leaving_out_leaves_exactly_it_out` : a page
  - `core/src/import/bundle/tests.rs::an_old_revision_under_a_licence_the_wiki_cannot_take_makes_its_page_incompatible_too` : an old revision
  - `core/src/import/bundle/tests.rs::an_attachment_whose_sidecar_licence_the_wiki_cannot_take_refuses_and_goes_with_its_sidecar_when_left_out` : an attachment's sidecar
  - `core/src/import/bundle/tests/corrections.rs::the_history_of_a_removed_page_is_judged_for_its_licences_as_a_pages_is` : V-1
  - `core/tests/import_replay_history.rs::files_with_no_history_come_in_as_one_change_with_their_sidecars_and_a_level_two_bundle_has_no_other` : [P] a page's and an attachment's own licence is kept as written
  - `core/tests/import_replay.rs::a_mediawiki_dump_comes_in_with_its_history_every_revision_a_block_and_the_pages_end_as_the_bundle_has_them` : [P] the notice's licence word is *declared by the importing admin* when the bundle had none
  - `web/tests/imported_history/main.rs::an_imported_revision_says_who_wrote_it_in_the_wiki_it_came_from_and_when_and_the_page_says_where_it_came_from` : the page says who declared it
- **C-15g** an imported history's people are permanent: the dry run says how many people the history names; SECURITY.md says it; an e-mail address in `users.yaml` refuses.
  - `core/src/import/bundle/tests.rs::the_mediawiki_fixture_reports_its_history_people_suppressions_and_unmapped_prefix` : `people.total` 3, `none is linked to an account`
  - `bin/src/admin/bundle_tests.rs::a_dry_run_prints_the_plan_of_each_fixture_and_writes_nothing_anywhere` : the dry run prints `people named: 3`
  - `core/src/import/bundle/tests.rs::an_address_in_users_yaml_refuses_naming_the_entry_and_never_repeating_the_address` : the refusal
  - GAP: gap 10: SECURITY.md does not say it; the report's *stay in the repository's history for good* (`report.rs:461`) is asserted by no test.
- **C-15h** the export reads every revision's text through the one reader (`text_at`), so a hidden revision is `suppressed: [content]` with no text, and an export never has a gap where the index has not settled.
  - `core/tests/export_history.rs::a_hidden_revision_has_no_text_and_the_next_revisions_text_is_whole` : the record
  - `core/tests/export_history.rs::an_index_that_is_only_short_is_waited_for_a_round_at_a_time_and_then_the_text_is_given` : waits only while the index is short
  - `core/tests/export_history.rs::an_index_that_keeps_moving_for_more_rounds_than_the_export_waits_is_not_yet_and_nothing_is_written` : never written with a gap
  - `core/tests/export_history.rs::a_text_no_index_can_attribute_is_withheld_with_its_reason_not_waited_for_and_the_export_goes_on` : a text no index attributes is withheld, never given
  - `core/tests/export_history.rs::an_index_that_cannot_be_built_fails_the_export_with_a_sentence_that_says_what_failed` : fails with a sentence
  - `core/tests/export_history.rs::a_text_the_reader_cannot_settle_though_the_index_is_at_the_tip_is_asked_a_few_times_and_then_withheld` : the reader's own `unchecked`
  - `bin/src/serve/writes_on/tests/readiness.rs::governance_and_moderation_work_end_to_end_on_a_real_prikk` : [P] a real export while a revision's text is hidden
- **C-17k** the interwiki map is a governance file: the policy-change rung, validated at acceptance, `https:` with a host, no user information, `{title}` only in the path or the query; links external (`rel="nofollow ugc"`); an imported map judged the same.
  - `core/src/acceptance/tests/interwiki.rs::each_rule_of_the_file_is_refused_by_name_before_the_signer_is_asked` : the rules at acceptance
  - `core/src/acceptance/tests/interwiki.rs::a_maintainer_accepts_a_sound_map_at_the_policy_change_rung_under_the_default_constitution` : the policy-change rung (maintainer by default)
  - `core/src/acceptance/tests/interwiki.rs::the_constitutions_policy_change_rung_and_approvals_are_what_a_change_to_the_map_needs` : the constitution's rung and approvals are the map's
  - `core/src/governance/tests/interwiki.rs::the_file_is_a_governance_file_and_a_change_to_it_is_a_policy_change` : the validator's own statement
  - `core/src/read/tests/interwiki.rs::a_mapped_prefix_is_an_external_link_with_the_title_percent_encoded` : external, `nofollow ugc`
  - `core/src/import/bundle/tests/interwiki.rs::a_template_that_fails_is_left_out_and_named_the_import_goes_on_and_its_links_are_missing_again` : an imported map is judged the same
  - `core/src/governance/tests/interwiki.rs::the_same_judgement_serves_the_file_and_the_import` : one judgement for file and import
  - `core/src/import/tests/interwiki.rs::the_maps_path_is_the_exact_string_every_other_spelling_of_it_is_refused` : W-8, an import writes that one path
  - `core/tests/import_interwiki.rs::a_bundles_own_policy_and_constitution_are_never_written_by_an_import` : [P] an import writes no other governance file
  - `bin/src/serve/writes_on/tests/policy.rs::an_interwiki_map_changed_through_the_form_is_accepted_and_the_policy_page_the_form_and_the_site_follow_it` : [P] through the form
  - GAP: a broken map refusing writes on a real prikk (gap 7).
- **INV-13 (v0.5 surfaces)** the export's revision `content`, `listProposals`' summaries, `listProposalComments`, the proposals feed.
  - export `content`: `core/tests/export_history.rs::a_hidden_revision_has_no_text_and_the_next_revisions_text_is_whole`; `core/tests/export_suppression.rs::nothing_hidden_or_hiding_a_person_is_in_any_file_and_a_person_is_listed_only_for_what_is_not_hidden`; [P] `bin/src/serve/writes_on/tests/readiness.rs::governance_and_moderation_work_end_to_end_on_a_real_prikk`
  - `listProposalComments`: `web/tests/tombstones/surfaces.rs::surface_proposal_comments`
  - `listProposals` and the feed: `web/tests/tombstones/surfaces.rs::surface_proposal_list`; `web/tests/api/write/feed.rs::the_feed_says_when_each_proposal_was_opened_and_decided_the_same_to_every_reader_and_never_a_draft`
  - the gate: `web/tests/tombstones/gate.rs::every_surface_has_its_test_in_the_surfaces_file` and `web/tests/tombstones/gate.rs::every_guarded_route_is_a_surface_shows_none_or_is_the_one_reveal`
  - same-reader comparison (D-9): `web/tests/api/write/lists.rs::the_list_holds_what_the_proposals_page_holds_for_each_reader_and_never_a_draft`; restricted: `web/tests/api/write/lists.rs::a_restricted_wiki_is_absent_to_both_lists_and_the_feed_for_whoever_may_not_read_it`
  - GAP: the export has no row in `SURFACES`; the three new addresses are [S] only (gap 4). RE.
- **RR-17** a history longer than the cap cannot be imported with its history; it is said, and `--no-history` is the way on.
  - `core/src/import/bundle/tests.rs::a_bundle_over_the_revision_cap_is_refused_with_the_count_the_cap_and_the_way_on` : count, cap, `--no-history`
  - `bin/src/admin/bundle_tests.rs::leaving_out_and_no_history_are_the_ways_on_and_the_run_still_writes_nothing` : the refusal names `--no-history`, and taking it imports
  - `core/tests/import_replay_history.rs::no_history_imports_the_pages_as_they_are_in_one_change_and_a_bundle_over_the_cap_has_that_way_on` : [P] taken, on a real prikk
  - `bin/src/admin/bundle_tests.rs::the_two_caps_are_settings_that_a_file_sets_and_a_bad_value_names` : default 1000; the cap is a setting
  - GAP: nothing asserts RR-17's last sentence (the cap moves only on a measurement; prikk 0.60.0's `show` fix is re-measured at its re-baseline); it is a rule of the cycle (gap 9).

### 7.7 Verification record (2026-12-02, 0.6.0 readiness R-5; re-verified at R-6)

The items v0.6 (0.6.0, RFC 011 and RFC 012) adds: C-4c amended, C-6d, C-6e, C-15i, INV-13's new surfaces, RR-14 closed, T-19 with
C-19a – C-19e, and RR-18. The acceptance criteria's half of the map is kept with the readiness review.
- **Written by the dev team** (the readiness map, Part B), with the three tests R-5 added (R, U and H).
- **Re-verified by the architect:**
  - every test named below was found by its name in its file in the tree at `4ab62430`;
  - the gates ran on that tree;
  - every GAP line is kept as written, and a line the three new tests closed says so.
- A file is named from `crates/` without the `inklkunn-` prefix, and `[P]` marks a real prikk.
- **A GAP line says what no test covers**, and nothing beyond the named tests is claimed.

- **C-4c** (amended) served inline only when bytes and name agree on a raster type, or an SVG under the sandbox; anything else a download, its name encoded.
  - `web/tests/files/main.rs::each_type_is_served_as_it_is_and_every_answer_is_inert`
  - `web/tests/files/main.rs::a_downloads_name_reaches_the_header_encoded_never_raw`
  - `web/src/file/tests.rs::a_download_name_reaches_the_header_encoded_and_never_raw`
  - `web/src/file/tests.rs::a_raster_image_is_inline_only_when_its_bytes_and_its_name_agree`
  - `web/src/file/tests.rs::an_svg_is_inline_under_its_name_alone_and_anything_else_is_a_download`
  - [P] the BookStack proof (`bin/src/serve/writes_on/tests/readiness_0_5_0.rs`, part (B)): `notes.txt` a download, `tray.png` inline
  - GAP: no browser runs an SVG's script in a test; inertness is the sandbox CSP and `nosniff`, asserted on the route.
- **C-6d** the application's CSP admits the content origin for images only; CORP `same-site` where the two origins are one site.
  - `web/src/headers/tests.rs::an_application_response_has_every_header`
  - `web/src/headers/tests.rs::the_application_policy_names_the_content_origin_it_was_given_and_no_other`
  - `web/src/headers/tests.rs::an_image_is_cross_origin_only_where_the_two_origins_are_not_one_site_and_nothing_else_ever_is`
  - `web/tests/files/main.rs::an_image_is_same_site_where_the_origins_are_one_site_and_cross_origin_only_for_an_image_where_they_are_not`
  - [P] the BookStack proof's head assertion
- **C-6e** a restricted wiki's content-origin address is a ten-to-fifteen-minute capability bound to route, wiki and path, signed under a derived key; absent or wrong is the absent wiki's answer; expired says so; never logged; the page `no-store`.
  - `web/tests/signed/main.rs::a_restricted_wikis_file_and_source_read_for_a_good_signature_and_not_without_one`
  - `web/tests/signed/main.rs::no_signature_a_wrong_one_one_for_another_path_wiki_or_route_and_one_too_far_away_are_the_absent_wikis_not_found`
  - `web/tests/signed/main.rs::a_signature_that_verifies_and_is_over_says_so_and_a_wrong_one_never_does`
  - `web/tests/signed/main.rs::a_percent_encoded_spelling_of_a_path_is_the_decoded_paths_one_address`
  - `web/tests/signed/main.rs::the_sign_in_cookie_opens_nothing_on_the_content_origin_where_it_reaches_it`
  - `web/tests/signed/main.rs::a_page_of_a_restricted_wiki_writes_a_signed_address_for_every_image_and_for_its_source_and_each_one_opens`
  - `web/tests/signed/main.rs::the_content_origin_writes_no_query_string_in_any_line_the_operator_reads`
  - `signer/src/content_address/tests.rs::the_key_is_not_the_backups_nor_the_secret`
  - `signer/src/content_address/tests.rs::the_signature_is_the_hmac_under_the_derived_key_over_the_length_prefixed_fields`
  - `signer/src/content_address/tests.rs::a_signature_is_compared_by_the_macs_own_constant_time_check_and_never_by_hand`
  - `bin/src/serve/writes_on/tests/readiness_0_6_0.rs::a_restricted_wikis_images_are_signed_taken_down_backed_up_and_restored_on_a_real_prikk` : [P] the address's shape and window, five refusals byte-equal to the absent wiki's `404`, the expired `403`, one too far ahead `404`, no other route or origin opened, a session cookie on the content origin opens nothing
  - GAP: a removed reader's addresses dying within fifteen minutes is the stateless design; test R shows the window and the expiry with the key's own clock, not a removed reader on a real clock. The proxy's access log (where `?sig=` is exposed) is the operator's guide's sentence.
- **C-15i** one attachment with its sidecar hidden at the tip: `410`, a tombstone embed, the export leaves it out; a sidecar never removed alone; `private, no-cache`.
  - `web/tests/tombstones/attachment.rs::one_file_is_hidden_with_its_sidecar_while_the_page_its_change_wrote_stays_whole_and_an_unhide_brings_both_back`
  - `web/tests/tombstones/attachment.rs::a_hide_of_a_page_at_the_tip_is_still_refused_with_the_sentence_and_a_file_is_not_a_page`
  - `core/src/read/attachment/tests.rs::a_per_file_hide_hides_that_file_through_the_one_reader_and_not_the_pages_its_change_wrote`
  - `core/src/read/attachment/tests.rs::a_sidecar_written_after_its_files_hide_is_hidden_with_the_file_wherever_it_is_read`
  - `core/tests/export_suppression.rs::a_hidden_file_and_its_sidecar_are_left_out_and_listed_in_the_manifest_and_an_unhide_brings_them_back`
  - `core/src/proposal/tests/files.rs::a_file_is_removed_with_its_sidecar_and_nothing_else_under_attachments_is_proposed`
  - `bin/src/serve/writes_on/tests/upgrade_0_5_0.rs::a_store_this_tree_wrote_after_a_per_file_hide_is_opened_served_and_exported_by_the_0_5_0_binary`
  - `bin/src/serve/writes_on/tests/readiness_0_6_0.rs::a_restricted_wikis_images_are_signed_taken_down_backed_up_and_restored_on_a_real_prikk` : [P] on a restricted wiki: the hide through its form makes a still-valid address `410` with no bytes, the unhide brings it back, a removal proposal makes it the plain `404`
  - [P] `bookstack.rs` and `readiness.rs` part (g)
  - The four mutations A-T4's handoff names, N-7's sidecar-alone refusal and N-4's manifest were each killed by an existing test (0.6.0 readiness request, G-5).
- **INV-13** (v0.6 surfaces) the file route, the attachment page, an embed in a page and in an older version, the export's attachments; a hidden file's name is the moderate rung's alone.
  - `web/tests/tombstones/surfaces.rs::surface_attachment`
  - `web/tests/tombstones/surfaces.rs::attachment_file_hidden_with_its_change_is_gone_with_none_of_its_bytes`
  - `web/tests/tombstones/unchecked.rs::unchecked_attachment`
  - `web/tests/tombstones/names.rs::the_change_view_says_a_file_until_it_is_hidden_then_a_file_hidden_and_the_name_to_the_moderate_rung_alone`
  - `web/tests/tombstones/gate.rs::every_surface_has_its_test_in_the_surfaces_file`
  - `web/tests/tombstones/gate.rs::every_surface_has_its_unchecked_test_in_the_unchecked_file`
  - `web/tests/tombstones/gate.rs::every_guarded_route_is_a_surface_shows_none_or_is_the_one_reveal`
  - `web/tests/files/main.rs::a_hide_is_a_tombstone_in_the_page_at_the_next_view_and_an_unhide_brings_the_image_back`
  - [P] `readiness.rs` part (g)
  - GAP: the export is a command and is not a row of `SURFACES` (as in 0.5.0).
- **RR-14** (closed) a restricted wiki's raw source and images are served through signed addresses on a content origin with its own host.
  - `web/tests/signed/main.rs::the_sign_in_cookie_opens_nothing_on_the_content_origin_where_it_reaches_it`
  - `web/tests/signed/main.rs::a_restricted_wikis_file_and_source_read_for_a_good_signature_and_not_without_one`
  - `web/tests/files/main.rs::a_restricted_wikis_images_are_not_served_to_a_reader_the_content_origin_cannot_tell_from_nobody`
  - `bin/src/serve/writes_on/tests/readiness_0_6_0.rs::a_restricted_wikis_images_are_signed_taken_down_backed_up_and_restored_on_a_real_prikk` : [P] the page's source is signed too, and opens
- **C-19a** no secret, `0600`, says it is not encrypted, standard output for an encryptor, nothing staged outside the data directory, leases bounded at 30 seconds, verified before the archive, no lease while it streams.
  - `bin/src/backup/tests.rs::a_backup_to_a_file_is_one_owner_only_archive_of_the_whole_state_that_holds_no_secret`
  - `bin/src/backup/tests/refusals.rs::a_file_is_made_with_the_exclusive_open_and_owner_only_and_removed_when_the_backup_fails`
  - `bin/src/backup/tests/hardening.rs::a_redirect_of_standard_output_to_a_world_readable_file_is_made_owner_only_by_a_real_backup`
  - `bin/src/backup/tests/stalled.rs::a_reader_that_stalls_holds_no_lease_and_the_archive_is_whole_when_it_goes_on`
  - `bin/src/backup/tests.rs::a_lease_that_is_not_free_within_the_bound_refuses_naming_the_wiki_and_what_holds_it`
  - `bin/src/backup/tests.rs::a_staged_copy_corrupted_between_the_copy_and_the_check_refuses_the_backup`
  - `bin/src/restore/tests/pipe.rs::an_archive_goes_through_an_encryptor_and_back_unchanged_and_is_restored`
  - `bin/src/backup/stage/tests.rs::a_staging_directory_is_owner_only_held_by_a_lock_and_gone_when_it_ends`
  - `bin/src/serve/writes_on/tests/readiness_0_6_0.rs::a_restricted_wikis_images_are_signed_taken_down_backed_up_and_restored_on_a_real_prikk` : [P] backed up to standard output through an encryptor and a decryptor over real pipes, said once that it is not encrypted
  - `bin/src/serve/writes_on/tests/upgrade_0_5_0.rs::a_backup_taken_by_this_tree_of_the_store_the_0_5_0_binary_made_changes_nothing_and_restores_and_serves` : [P+0.5.0] a backup before the first start, of the store 0.5.0 made: no index made, schema 19, every row equal, restored and served here and by 0.5.0. It takes the leases (the lease files are written) and folds the store's write-ahead log, as a server does: no row, schema, index or file set changes
  - GAP: the real `age` and a real SIGKILL of a backup are run by the release rehearsal's script only (`scripts/rehearse-operations.sh`), not by a test.
- **C-19b** a restore treats its archive as untrusted: the HMAC first, the checksums, no escaping path or link, no unnamed file, `trusted_schema=OFF`, `prikk verify`, all or nothing.
  - `bin/src/restore/tests/tampering.rs::a_manifest_rewritten_to_match_changed_files_is_refused_for_its_tag_and_so_is_another_secret`
  - `bin/src/restore/tests/tampering.rs::a_byte_changed_a_file_removed_and_a_file_added_are_each_refused_naming_the_entry`
  - `bin/src/restore/tests/tampering.rs::a_path_that_escapes_a_link_a_device_a_fifo_and_a_duplicate_are_refused_before_a_byte_of_them_is_trusted`
  - `bin/src/restore/tests/tampering.rs::an_authentic_archive_whose_repository_does_not_verify_is_refused_and_a_sound_one_is_not`
  - `bin/src/restore/tests/kill.rs::a_restore_killed_at_each_step_leaves_the_directories_as_found_or_its_staging_alone_and_the_next_one_finishes`
  - `store/src/backup/tests.rs::every_connection_here_is_opened_with_trusted_schema_off_and_makes_nothing`
  - `bin/src/restore/tests/hardening.rs::a_store_in_an_authentic_archive_is_looked_at_before_it_is_trusted`
  - `bin/src/serve/writes_on/tests/readiness_0_6_0.rs::a_restricted_wikis_images_are_signed_taken_down_backed_up_and_restored_on_a_real_prikk` : [P] one byte of a repository file in the decrypted archive is refused, naming the file, and the destination is left as found
- **C-19c** health says `ok` or `degraded` only, `503` only when the server cannot serve, one check every ten seconds; `status` and `status.json` owner-only.
  - `web/src/probe/tests.rs::each_check_has_its_answer_and_the_body_is_the_one_word`
  - `web/src/probe/tests.rs::a_flood_of_probes_makes_one_check_and_the_next_waits_for_ten_seconds`
  - `bin/src/health/tests.rs::each_check_finds_its_own_failure_and_only_that`
  - `bin/src/serve/writes_on/tests/observability.rs::a_wiki_whose_keys_are_gone_is_degraded_with_200_named_to_the_operator_and_refused_in_the_contributors_words`
  - `bin/src/serve/writes_on/tests/observability.rs::the_running_server_writes_its_counters_and_status_reads_them_and_a_clean_stop_removes_the_file`
  - `bin/src/status/file/tests.rs::the_file_is_written_owner_only_through_a_temporary_file_and_read_back`
  - `bin/src/serve/writes_on/tests/observability.rs::a_server_whose_prikk_falls_under_the_floor_is_degraded_with_503_and_a_flagged_wiki_is_named_by_status` : [P] a prikk under the floor makes `/-/health` `503 degraded` and back to `200 ok`; a wiki whose verification failed, then one flagged for recovery, is named by `status` while `/-/health` stays `ok`
  - GAP: the store not answering is shown by a stand-in only; it cannot be done to a running real server.
- **C-19d** logs carry no content, names, addresses, paths, error details or secrets.
  - `bin/src/serve/writes_on/tests/observability.rs::nothing_planted_in_a_page_a_name_an_address_a_path_a_query_or_a_prikk_message_reaches_the_log`
  - `bin/src/serve/acceptor/tests.rs::a_marker_planted_in_every_place_that_can_reach_a_start_line_is_in_none_of_them`
  - `web/src/logline/tests.rs::a_value_is_escaped_so_that_it_cannot_make_another_field_or_another_line`
  - `prikk/src/log_kind/tests.rs::a_kind_is_chosen_by_the_variant_and_never_holds_the_text`
- **C-19e** a restore removes every session and revokes every API token.
  - `store/tests/backup.rs::the_access_is_taken_out_in_one_transaction_and_nothing_else_is_touched`
  - `bin/src/restore/tests.rs::a_backup_is_restored_exactly_into_empty_directories_and_no_session_or_token_survives`
  - `bin/src/serve/writes_on/tests/rehearsal.rs::a_backup_taken_while_the_server_runs_and_a_write_waits_is_restored_into_a_server_that_is_the_same_wiki_and_no_session_or_token_survives`
  - `bin/tests/operator_guide.rs::what_the_guide_quotes_of_the_program_is_the_programs`
  - `bin/src/serve/writes_on/tests/readiness_0_6_0.rs::a_restricted_wikis_images_are_signed_taken_down_backed_up_and_restored_on_a_real_prikk` : [P] no session came back with the restore
- **RR-18** a backup is as safe as the operator's handling of it; a lost secret makes it unrestorable by inklkunn. A residual risk.
  - `bin/src/backup/tests.rs::a_backup_to_a_file_is_one_owner_only_archive_of_the_whole_state_that_holds_no_secret`
  - `bin/src/backup/tests/refusals.rs::standard_output_that_is_a_terminal_is_refused_before_anything_is_done`
  - `bin/src/restore/tests/tampering.rs::a_manifest_rewritten_to_match_changed_files_is_refused_for_its_tag_and_so_is_another_secret`
  - `bin/tests/operator_guide.rs::the_sentences_a_deployment_must_not_lose_are_there`
  - GAP: the guide's *keep the secret apart* sentence is held by `bin/tests/operator_guide.rs::the_sentences_a_deployment_must_not_lose_are_there` alone.

### 7.8 Verification record (2026-12-30, 0.7.0 readiness R-5; re-verified at R-6)

The items v0.7 (0.7.0, RFC 013) adds: T-20 with C-20a – C-20h. The acceptance criteria's half of the map, the kill matrix
included, is kept with the readiness review.
- **Written by the dev team** (the readiness map, Part B), with the tests R-5 and the corrections of R-6 added.
- **Re-verified by the architect:**
  - every test named below was found by its name in its file in the tree at `a3fb8f08`;
  - the gates and the release rehearsal ran on that tree;
  - every GAP line is kept as written, and a line a later test closed says so.
- A file is named from `crates/` without the `inklkunn-` prefix; `bin/` is `crates/inklkunn/`, and `e2e/` is
  `crates/inklkunn/src/serve/writes_on/tests/`. `[P]` marks a real prikk: the rehearsal runs those on the floor (0.54.0)
  and on CI's test prikk.
- **A GAP line says what no test covers**, and nothing beyond the named tests is claimed.

- **C-20a** the operator alone, from the command line (never a web route).
  - `tools/boundary-check/tests/gates.rs::no_surface_names_the_signer`
  - `tools/boundary-check/tests/gates.rs::only_core_depends_on_the_signer_and_no_product_crate_enables_a_test_feature` (the web tier cannot reach `Rebuild`; structural)
  - `web/tests/route_enumeration/main.rs::no_web_or_api_route_removes_for_good_rebuilds_compacts_or_deletes_an_account` (both route tables, more than 50 routes)
  - `bin/src/remove/tests.rs::real::a_plan_made_where_the_seed_directory_is_not_there_makes_it_private` : [P] the command makes what it needs (the seed directory, found by the container run)
- **C-20a** a named wiki and named acts.
  - `bin/src/remove/tests.rs::list_parses_and_anything_else_is_a_usage_error_that_shows_the_usage`
  - `bin/src/remove/tests.rs::list_prints_each_act_in_force_with_its_fields_and_never_a_content_a_path_or_a_name` : [P]
- **C-20a** a plan first, a run pinned to its keyed digest, checked again when the store commits.
  - `core/tests/removal_plan.rs::the_digest_is_keyed_and_changes_when_any_fact_it_covers_changes`
  - `store/tests/removal.rs::a_rewrite_that_does_not_commit_leaves_the_store_as_it_was_and_its_triggers_standing` (a stale cell, a hide gone, a wrong digest: `PlanChanged`)
  - `bin/src/remove/tests.rs::plan_writes_nothing_and_says_what_is_not_reached_first_and_ends_with_a_digest_the_run_needs`
  - `bin/src/remove/tests.rs::real::a_run_with_a_digest_that_is_not_the_plans_is_refused_and_changes_nothing` : [P]
  - `bin/src/remove/tests.rs::a_run_without_the_plans_digest_or_with_two_is_a_usage_error_naming_the_way_forward`
- **C-20b** an act under appeal, unknown or not in force is refused, and every refusal states its way forward.
  - `core/tests/removal_plan.rs::an_act_that_is_unknown_gone_or_under_appeal_is_refused_by_name`
  - `core/tests/removal_plan.rs::every_refusal_carries_its_way_forward_or_says_plainly_that_there_is_none_yet` (every variant; those with no action today are listed by name)
  - `bin/src/remove/tests.rs::real::a_flagged_wiki_an_unfinished_removal_and_an_unfinished_retirement_each_refuse_the_real_plan` : [P] the wiki's own refusals read from the store and the key record (the retirement case on a prikk that lets inklkunn retire: the floor)
- **C-20c** removed text held whole (more than half the added lines) in any revision of any view, earlier or later, the tip included.
  - `core/src/removal/measure/tests.rs::a_text_holds_it_when_strictly_more_than_half_of_the_added_lines_are_in_it_whole`
  - `core/tests/removal_plan.rs::an_earlier_revision_that_holds_it_refuses_as_well`
  - `core/tests/removal_plan.rs::a_later_revision_that_holds_the_text_refuses_unless_the_run_names_the_act_that_hides_it`
  - `core/tests/removal_plan.rs::a_copy_on_another_path_is_found_as_well_and_a_rename_carries_the_text_to_where_it_went`
  - `core/src/removal/measure/tests.rs::a_paragraph_set_again_is_found_across_its_line_breaks_with_the_removed_revisions_numbers`
  - `core/src/removal/measure/tests.rs::a_japanese_paragraph_set_again_is_a_holder_and_one_edited_at_an_end_is_listed`
  - `core/tests/views.rs::a_change_in_another_view_that_holds_the_removed_text_refuses_the_plan_and_names_the_view` : [P] any view
- **C-20c** an open proposal refuses; an untraced revision refuses.
  - `core/tests/removal_plan_store.rs::an_open_proposal_holding_the_text_refuses_a_draft_and_a_closed_one_are_redacted_and_a_near_copy_is_listed`
  - `core/tests/removal_plan.rs::a_revision_that_names_no_path_is_not_counted_as_clear`
- **C-20c** shared lines, near copies (eight words in a row), summaries and names found as strings are listed with line numbers and excluded by name.
  - `core/src/removal/measure/tests.rs::an_edited_copy_is_a_near_copy_by_a_run_of_eight_words_and_never_when_the_line_is_whole`
  - `core/tests/removal_plan.rs::an_edited_copy_is_listed_as_a_near_copy_with_the_line_numbers_of_the_removed_revision`
  - `core/tests/removal_plan.rs::a_changes_own_message_is_searched_for_the_removed_summary_and_name`
  - `core/tests/removal_plan_store.rs::a_removed_name_is_listed_where_it_is_a_word_and_never_where_it_is_part_of_one_and_no_free_text_is_changed`
  - `core/tests/removal_plan_store.rs::a_removed_line_the_changes_own_summary_repeats_is_listed_in_the_message_and_not_redacted`
  - `core/tests/removal_plan.rs::all_prints_every_entry_and_the_plain_report_says_what_it_left_out`
- **C-20c** the build checks again before the swap.
  - `signer/tests/rebuild.rs::a_new_repository_that_does_not_verify_is_not_a_rebuild` : [P] the verify
  - `bin/src/remove/tests.rs::real::a_plan_that_changed_while_the_new_repository_was_built_abandons_the_run_and_writes_nothing` : [P] the plan made again inside the run (the default view closed with prikk at the `built` hook); with the second plan not read at all it fails
  - `bin/src/remove/run.rs::plan_still_holds_tests::a_plan_made_again_holds_only_when_it_is_runnable_and_has_the_digest_of_the_first` : the comparison itself (`plan_still_holds`): the same plan holds; a runnable plan that differs in one fact, a refusing plan with the same digest, and another key do not (R7-1; it closes the GAP line this record had at `a3fb8f08`: no test could make the plan change and stay runnable)
- **C-20d** only history inklkunn sealed is rebuilt.
  - `core/tests/removal_plan.rs::a_block_no_record_explains_refuses_and_names_the_way_forward`
  - `signer/src/accept/tests.rs::a_rebuilt_message_is_not_the_message_of_an_act`
- **C-20d** one recorded rebuild act, through the signer's `Rebuild` entry, verified once before the swap.
  - `signer/tests/rebuild.rs::a_history_is_made_again_beside_the_live_one_block_by_block_in_the_list_order_with_new_ids_and_one_verify` : [P]
  - `signer/tests/rebuild.rs::a_rebuild_for_an_act_the_store_does_not_hold_open_seals_nothing` : [P]
  - `signer/tests/rebuild.rs::a_step_that_is_not_what_the_act_recorded_is_refused_before_a_byte_is_written` : [P]
  - `store/tests/removal.rs::the_phases_are_recorded_in_order_and_the_rewrite_needs_the_pause_of_reads`
- **C-20d** every change keeps its place and number; one with nothing left is a two-patch block over a reserved path, which no writer may name.
  - `signer/tests/rebuild.rs::a_change_with_nothing_left_keeps_its_place_as_two_patches_and_verify_passes` : [P]
  - `core/src/removal/rebuilt/tests.rs::a_removed_edit_writes_the_parents_text_and_a_change_left_with_nothing_keeps_its_place`
  - `core/tests/removal_plan.rs::a_hidden_change_nothing_next_door_holds_is_planned_and_every_change_keeps_its_place`
  - `core/src/proposal/tests/files.rs::the_reserved_no_effect_path_is_refused_as_a_file_and_as_either_end_of_a_rename` (the service, whatever the surface)
  - `web/tests/api/write.rs::a_proposal_that_names_the_reserved_no_effect_path_is_refused_and_nothing_is_made` (the API route as a whole, `422` with each reason)
  - [P] the removal rehearsal (`e2e/removal_rehearsal.rs`): numbers and dates
- **C-20d** a rebuilt message differs only in what was taken out (by structure), `Base:`, `Removed:` and `Rebuilt-From:`.
  - `signer/src/message/removed/tests.rs::the_trailers_are_read_strictly`
  - `signer/src/message/removed/tests.rs::a_change_nothing_is_taken_from_gets_the_two_ids_and_nothing_else`
  - `signer/src/message/removed/tests.rs::a_removed_summary_leaves_an_empty_first_line`
  - `signer/src/message/removed/tests.rs::a_second_removal_names_the_block_just_before_and_the_union_of_what_was_taken`
  - `core/src/removal/redact/tests.rs::what_a_copy_is_compared_by_leaves_out_the_trailer_lines_and_never_the_summary`
  - `core/src/removal/rebuilt/tests.rs::nothing_removed_writes_every_change_as_it_was`
- **C-20d** a closed view is closed again and named as closed outside inklkunn.
  - `signer/tests/rebuild.rs::a_view_is_made_from_its_fork_point_and_a_closed_one_comes_back_closed_with_the_current_branch_the_olds` : [P]
  - [P] the removal rehearsal asserts after the run that the view closed outside the wiki is closed and the others open
  - GAP: the plan's sentence naming a view closed outside inklkunn is printed in the readiness transcript and asserted by no test.
- **C-20e** five phases, a per-wiki marker, a sibling of the wiki's directory.
  - `core/src/removal/swap/tests.rs::a_marker_is_written_whole_read_back_and_removed_and_none_is_none`
  - `core/src/removal/swap/tests.rs::a_marker_that_cannot_be_read_still_stands`
  - `bin/src/remove/tests.rs::a_marker_of_a_finished_removal_is_removed_by_each_command_and_by_the_start` : [P]
  - `bin/src/remove/tests.rs::a_marker_that_no_abandoned_act_explains_is_left_alone` : [P]
- **C-20e** a kill leaves the wiki as it was or finishes on a run again; `--abandon` until the store commits.
  - `bin/src/remove/tests.rs::a_run_killed_at_each_point_is_abandoned_before_the_commit_and_finished_after_it_and_the_wiki_is_whole` : [P] the kill matrix (its five soak passes are R-7's, on the candidate)
  - `bin/src/remove/tests.rs::the_start_completes_a_removal_stopped_after_the_commit_and_holds_one_stopped_before_it` : [P]
  - `store/tests/removal.rs::finished_needs_phase_five_and_both_cleanup_steps_each_by_itself`
- **C-20e** the store names the repository and key record it describes.
  - `bin/src/remove/tests.rs::a_new_repository_taken_away_after_the_commit_is_not_taken_for_a_swap_that_was_done` : [P] the swap asks the store which is current
  - GAP: no test reads the stored names themselves (0.8.0 list, G-14).
- **C-20e** nothing reads the wiki between the swap's start and end.
  - `bin/src/remove/tests.rs::the_serve_gate_forgets_a_wiki_once_when_a_removal_raises_its_generation_and_pauses_reads_while_a_marker_stands` : [P]
  - `store/tests/removal.rs::the_phases_are_recorded_in_order_and_the_rewrite_needs_the_pause_of_reads`
  - `signer/src/lease/removal_tests.rs::a_standing_marker_refuses_every_write_of_its_wiki_with_no_lock_held_and_the_removal_itself_still_takes_the_lease`
  - `store/tests/removal_guard.rs::a_write_the_guard_refuses_changes_nothing`
  - `store/tests/removal_guard.rs::a_bypass_row_lets_through_the_writes_of_its_own_wiki_and_no_other`
- **C-20f** ids rewritten and text redacted in one recorded transaction; triggers recreated from the migrations' text.
  - `store/tests/removal.rs::a_rewrite_moves_every_block_id_keeps_the_triggers_and_leaves_an_unnamed_hide_hiding`
  - `store/tests/removal.rs::redactions_change_the_named_cells_and_are_listed_without_the_old_text`
  - `store/tests/removal.rs::the_message_a_block_is_rebuilt_with_replaces_the_stored_copy_and_its_digest`
  - `store/tests/removal.rs::the_digest_of_a_removed_change_is_replaced_with_the_rebuilt_ones_and_is_nowhere`
  - `store/tests/removal_guard.rs::a_store_whose_guard_is_of_another_version_gets_the_triggers_made_again`
- **C-20f** `secure_delete`, a truncated write-ahead log, the index merge; the claim waits for the checkpoint; the free pages wait for `inklkunn compact`, and the outcome and `status` name that step until then.
  - `store/tests/removal.rs::what_the_run_frees_is_gone_from_the_file_and_the_write_ahead_log_after_the_checkpoint`
  - `store/tests/removal.rs::the_merge_takes_the_removed_titles_out_of_the_indexs_segments`
  - `store/tests/removal.rs::phase_five_is_the_checkpoint_and_finished_needs_it_and_makes_the_store_due_for_compaction`
  - `store/tests/removal.rs::the_checkpoint_says_it_did_not_finish_while_a_reader_holds_the_log`
  - `store/tests/removal.rs::compaction_writes_the_store_again_without_its_free_pages_and_is_refused_while_another_connection_has_it`
  - `store/tests/removal.rs::an_open_act_after_its_rewrite_is_listed_and_a_compaction_covers_only_the_rewrites_before_it`
  - [P] the removal rehearsal: due, then compact, then not due, then no marker in the store file
  - [P] the release rehearsal's operations script (`scripts/rehearse-operations.sh`, step 7), in the built image, confined: an imported author's name is in the data directory before the run and in none of its files after it and after `compact`; the rebuilt wiki is served
  - GAP: that the run issues no `VACUUM` is asserted by no test (0.8.0 list, G-14).
- **C-20g** the id map holds ids only, for ids from outside; maps compose.
  - `store/tests/removal.rs::a_second_removal_moves_the_map_so_a_lookup_is_one_step`
  - `store/tests/removal.rs::a_composed_map_that_names_a_block_the_act_did_not_give_is_refused`
  - GAP: no test says the map's table has no text column (0.8.0 list, G-14).
- **C-20g** an old id answers `308` with a notice, never a dead end, and leaks nothing; the tombstone says *removed*, with its reason and both dates.
  - `web/tests/tombstones/moved.rs::an_old_id_on_each_route_that_takes_a_block_id_answers_308_to_the_new_address_and_the_page_says_so_once`
  - `web/tests/tombstones/moved.rs::an_id_no_removal_moved_is_still_not_found_and_a_forged_mark_makes_a_page_say_nothing`
  - `web/tests/tombstones/moved.rs::the_unmoved_end_of_a_diff_is_an_id_or_the_answer_is_not_found`
  - `web/tests/tombstones/removal.rs::a_removed_hide_reads_removed_by_the_operator_on_every_surface_and_a_hide_beside_it_does_not`
  - `store/tests/removal.rs::the_hides_a_removal_removed_are_read_back_with_the_removals_time_and_only_those`
  - [P] the removal rehearsal follows the older addresses
- **C-20h** private data cleared first, in one step; the row and the id stay; nothing brings the account back.
  - `store/tests/account_deletion.rs::every_role_held_at_that_moment_is_taken_away`
  - `store/tests/removal.rs::deleting_an_account_clears_what_is_private_in_one_step_and_the_row_and_the_id_stay`
  - `store/tests/account_deletion.rs::a_deleted_account_cannot_be_enabled_linked_named_granted_or_given_a_session`
  - `store/tests/account_deletion.rs::no_statement_brings_a_deleted_account_back_or_moves_something_to_it`
  - `bin/src/account/tests.rs::a_deleted_account_is_not_brought_back_by_enable_grant_or_link`
  - `store/tests/account_deletion.rs::nothing_is_written_for_an_account_that_was_deleted_and_a_withdrawn_proposal_is_not_accepted`
- **C-20h** open proposals withdrawn by the operator; those who decide are told, readers only.
  - `store/tests/account_deletion.rs::open_proposals_are_withdrawn_by_the_operator_and_the_people_who_decide_are_told`
  - `store/tests/account_deletion.rs::only_those_who_may_read_the_proposal_are_told_of_a_withdrawal`
  - `store/tests/account_deletion.rs::a_proposal_whose_acceptance_sealed_is_never_withdrawn`
  - `store/tests/account_deletion.rs::a_proposal_with_an_acceptance_under_way_is_not_withdrawn_until_the_acceptance_failed`
  - `e2e/account_deletion.rs::the_withdrawal_of_a_proposal_whose_author_is_hidden_says_only_that_the_operator_did_it` : [P]
- **C-20h** the last administrator is refused: the acceptance criteria's refusals (criterion 2, kept with the readiness review).
- **C-20h** names any wiki it could not rebuild, and goes on from where it stopped.
  - `e2e/account_deletion.rs::a_wiki_that_cannot_be_rebuilt_after_step_one_is_named_and_the_others_go_on` : [P]
  - `e2e/account_deletion.rs::a_run_that_stops_names_the_wikis_not_done_and_the_account_by_its_id` : [P]
  - `e2e/account_deletion.rs::a_run_killed_before_step_one_changes_nothing_and_the_same_digest_runs` : [P]
  - `e2e/account_deletion.rs::a_run_killed_after_step_one_and_before_any_wiki_goes_on_from_the_plan_by_the_id` : [P]
  - `e2e/account_deletion.rs::a_wiki_that_never_named_the_account_is_recorded_done_by_the_run` : [P]
  - `e2e/account_deletion.rs::a_change_accepted_after_the_plan_was_made_does_not_stop_the_run` : [P]
  - `e2e/account_deletion.rs::an_acceptance_in_flight_across_step_one_leaves_the_wiki_named_and_not_done` : [P]
  - `e2e/account_deletion.rs::a_proposal_accepted_after_the_plan_was_read_and_before_step_one_is_rebuilt_out_all_the_same` : [P]
  - `bin/src/remove/delete.rs::the_deletion_is_not_finished_while_a_wiki_or_a_proposal_is_left`
  - `store/tests/removal.rs::an_account_deletion_is_marked_once_with_the_wikis_done`
- **C-20h** a former member is a typed actor shown through the catalog, a status no display name can take.
  - `signer/src/message/removed/tests.rs::a_deleted_account_keeps_its_id_and_loses_its_name`
  - `signer/src/message/removed/tests.rs::a_removed_author_is_a_word_and_takes_the_acceptance_only_of_the_same_account`
  - `core/src/read/tests/history.rs::what_a_removal_took_out_of_a_message_is_hidden_and_a_deleted_account_is_a_former_member`
  - `core/src/read/tests/history.rs::a_deleted_accounts_tag_that_cannot_be_read_fails_the_read_and_nothing_is_held`
  - `core/src/appeal/tests/deleted.rs::an_open_appeal_of_a_deleted_account_stays_open_names_a_former_member_and_can_be_decided`
  - `core/tests/removal_plan_store.rs::the_rebuilt_message_of_a_deleted_accounts_change_has_no_name_and_keeps_the_id`
  - `core/tests/removal_plan_store.rs::two_deletions_in_a_row_leave_a_copy_that_names_neither`
  - `e2e/account_deletion.rs::a_deleted_account_is_a_former_member_everywhere_and_its_name_is_nowhere` : [P]
- **C-20h** an imported name is read from standard input, taken out, and stored nowhere.
  - `bin/src/remove/tests.rs::an_imported_authors_name_is_taken_out_of_the_history_and_said_nowhere` : [P]
  - `bin/src/remove/tests.rs::the_imports_report_is_scrubbed_of_a_name_as_the_report_writes_it` : [P]
  - `bin/src/remove/tests.rs::a_report_that_still_holds_the_name_after_the_scrub_is_refused`
  - `bin/src/remove/tests.rs::an_imported_name_given_as_an_argument_is_refused_and_never_repeated` (the name as an argument; the map's GAP line for it is closed by this test)
  - `core/tests/removal_plan_store.rs::an_imported_authors_name_is_found_as_the_message_holds_it_and_is_said_nowhere`
  - `core/src/removal/selection.rs::a_name_is_never_in_what_a_selection_prints`
  - `core/src/removal/selection.rs::a_name_is_one_line_and_its_line_end_is_not_part_of_it`
  - [P] the removal rehearsal, and the release rehearsal's operations script (step 7, in the image)
