# prikk 0.66.0: refuse before anything freezes — Developer Handoff v1 (RFC 010)

| | |
|---|---|
| Document | What inklkunn 0.7.0 does on prikk 0.66.0, where a wiki that ever retired a key can no longer be written (ledger PK-59). |
| Status | Written by the architect 2026-12-11. **Ruled by the owner 2026-12-11 (option D, accepted).** **Assignable now**, beside RM-T1 – RM-T2 (which keep 12-13). **Due 12-15.** About one dev day. |
| Decision | **0.7.0 keeps the floor (0.54.0) and inklkunn's retirement as they are**, refuses a retirement on prikk 0.66.0 and later before anything is written, and says 0.66.0's refusal on a wiki already retired in its own words, naming a prikk that works. **0.8.0's floor move converts every wiki** (`format upgrade`, then `retire --at` at every recorded tip) and deletes inklkunn's retirement machinery. A (prikk's `retire` where available) was withdrawn: it needs an irreversible format upgrade and, on a wiki retired by `remove`, re-trusting the retired key first (PK-59 (f) – (h)). |
| Basis | the owner's ruling on `.git-exclude/review-requests/0.7.0-prikk-0.66.0-key-retirement-architect-review-request.md`; ledger PK-59; prikk's letter `upstream/prikk/receive/2026-12-10-0-66-0-is-out-what-we-promised-in-0-65-0.md`; DR-10; KEYS.md |
| Handback | One review request, `.git-exclude/review-requests/0.7.0-prikk-0.66.0-maintenance-review-request.md`, with the measurements, every gate, and the prikk version of each with-prikk run. |

**Binding everywhere below:**
- **Transitional and visibly so.** Everything that names 0.66.0 as a bound is marked *transitional, deleted by 0.8.0's
  floor move (P-3)*, in one constant and its doc comment, not in scattered version literals.
- **Never repeat prikk's advice.** Its refusal says *add it back … and `prikk trust maintainer retire` it*. On a wiki
  retired by `remove`, that order re-trusts the retired key, which can then sign (measured, PK-59 (g)). No inklkunn text
  names `trust maintainer add`, `retire`, `rotate` or `format upgrade` as a way out.
- **Nothing written before a refusal,** and a refusal names its way out, and that way out works (a test runs it).

## P66-0 — measure first (0.54.0, 0.65.0, 0.66.0)

1. **The `note:` line:** its exact text and shape, which commands print it, and when. Today's knowledge: before a
   write's refusal, the first time after an upgrade or a trust change. Whether more than one can lead, and whether one
   can come before a success.
2. **The refusal sentence** of each write inklkunn runs on a history a removed key signed: `seal`,
   `branch create --from`, and every other writer the signer and recovery run. Measure the sentence's start, the ref it
   names, and the exit status. prikk types the id `history-not-trusted`, but prints it nowhere (no JSON for writers), so
   the match is on the sentence, at the start of the first line (X-4's rule).
3. **What each inklkunn path does today** with it: acceptance, recovery's seal, view creation, `finish-retirement`,
   `abandon-retirement`, `status`. Give the words each shows, on the CLI and on the web.

## P66-1 — leading `note:` lines dropped before a refusal is read

- Where the lock-wait lines go today: `without_lock_wait_lines` (`crates/inklkunn-prikk/src/storage.rs` ~876), used by
  the signer's runner (`crates/inklkunn-signer/src/writes.rs` ~603) and the read driver.
- **Only leading lines of exactly the measured shape go.** The same words later, or inside a longer line, stay.
- **Tests:** every first-line classifier, each with a leading `note:` line. That covers the format marker's,
  `unknown command`, `integrity error`, the closed current branch, the busy lock, and the new one in P66-2.
- inklkunn's own key rotation is a trust change, so on 0.66.0 the first write after every rotation meets the line. A
  test runs that, on 0.66.0.

## P66-2 — 0.66.0's refusal said in inklkunn's words, in one place

- **One new signer error** (for example `HistoryNotTrusted { branch }`), recognised in the signer's write runner, so
  acceptance, recovery and view creation all carry the same one. Its `AcceptError` and recovery mappings follow the
  closed-current-branch pattern (`writes.rs` ~52, `signer.rs` ~200 / ~434).
- **What it says to the operator:**
  - this wiki retired a key the way prikk before 0.61.0 needs;
  - prikk 0.66.0 and later no longer write on such a history;
  - nothing was lost, and the change stays queued;
  - **the way out:** run a prikk from `first_reader(<this wiki's format>)` (`crates/inklkunn-prikk/src/format.rs` ~29;
    0.54.0 for format 7) to 0.65.x for this server, until inklkunn 0.8.0 converts the wiki. Read the format the way
    inklkunn already reads it; if it cannot be read, say so rather than guess a range.
- **What a web user sees:** the wiki cannot take changes right now, and the operator has been told. Never a prikk
  version, never a key word. Reuse an existing sentence if one fits; a new one needs its Japanese, which the owner
  reviews (DR-7).
- **`status` and recovery** name the same way out for such a wiki. That way no stop is a dead end, and the restore
  sentence at `crates/inklkunn/src/keys.rs` ~1084 is never the answer.

## P66-3 — a retirement refused on prikk 0.66.0 and later, before anything is written

- **`rotate_keys` when the old key is to be removed** (`crates/inklkunn-signer/src/signer/lifecycle.rs` ~117), checked
  before the lock's work begins. A rotation that keeps the old key trusted is unaffected.
- **`finish_retirement` while the key is still trusted** (`signer/retirement.rs` ~1126): that step does the removal.
  Where the key is already removed, the finish writes nothing that freezes. Measure it, and refuse it only if it does.
- **`abandon_retirement` stays allowed** (~1263): it leaves the key trusted, so it unfreezes the wiki. A test proves a
  wiki that 0.66.0 froze takes a write again after it.
- **The refusal** says retirement needs a prikk below 0.66.0 until inklkunn 0.8.0, and names the range as P66-2 does.
  The version comes from the driver's `probe_version` (`crates/inklkunn-prikk/src/driver.rs` ~116). An unknown version
  is refused, not assumed old.
- **KEYS.md:** the retirement section says the same in one paragraph, marked transitional.

## P66-4 — the tested range stated, and CI's test prikk to 0.66.0

- **`ci.yml` and `release.yml`: `PRIKK_TEST_VERSION` 0.65.0 → 0.66.0**, with its checksum (archive
  `4a9a330be4fbc1ef2f85f75d916fa231bab86d10deef395e909d0197a98c693e`, GitHub's record). Also update every doc that
  names the test prikk (`docs/dependency-policy.md`, the workflow comments). `release.yml` changes, so the architect
  rehearses.
- **Retirement tests on prikk 0.66.0 and later** assert P66-3's refusal and P66-2's words. **The whole retirement
  stays tested at the floor run.** No test is skipped to pass. Any change to `EXPECTED_SKIPS` is listed with its reason.
- **The release notes' requirement line** (`release.yml` ~249, *prikk >= 0.54.0*) and the README / SECURITY wherever
  they state it:
  - prikk 0.54.0 or later, tested up to 0.66.0;
  - on 0.66.0 and later, a key retirement is refused, and a wiki that already retired one needs a prikk below 0.66.0
    until 0.8.0 (KEYS.md).
- **CHANGELOG** under `[Unreleased]`.

## Not in this handoff

- **The conversion** (`format upgrade`, then `retire --at` at every recorded view tip, before any write and under the
  lease) and deleting inklkunn's retirement machinery: **0.8.0, P-3.** Its floor target is decided again then (PK-59;
  0.67.0 or later).
- **A rebuild of a wiki retired by `remove`, on 0.66.0:** RM-T4's test (removal handoff v1), not this one.

## Reviewed (2026-12-12)

P66-0 – P66-4 changes requested (P66-5 – P66-7), then **Approved** (`.git-exclude/reviewed/0.7.0-prikk-0.66.0-maintenance-review-result.md`).
The four Japanese messages were approved by the owner on 2026-12-12. Rehearsal 48987190790 green; on `main` as
`9d4dc0d5` (fast-forward). **Done.**
