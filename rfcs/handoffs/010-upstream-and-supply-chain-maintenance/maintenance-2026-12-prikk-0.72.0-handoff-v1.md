# prikk 0.72.0: format 12, and the marker advice names it — Developer Handoff v1 (RFC 010)

| | |
|---|---|
| Document | What changes for inklkunn on prikk 0.72.0 (released 2026-12-29; ledger PK-67), and moving CI's test prikk to it. |
| Status | Written by the architect 2026-12-29. **Assignable after RM-T7 – RM-T8 are approved and pushed** (they are: `7e734109`, 2026-12-29), after RM-U1 – RM-U2 and before R-4. About half a dev day. |
| Basis | prikk's letter `upstream/prikk/receive/2026-12-29-0-72-0-is-out-every-sentence-that-changed.md` and its script-made list `…-0-72-0-every-changed-sentence.txt` (19 changed, 118 new, 0 gone); the architect's rehearsal and probes (below); P69 (`maintenance-2026-12-prikk-0.69.0-handoff-v1.md`), M11, M17, M20 |
| Audience | the dev team |
| Scope | the marker sentences, the format table, CI's test prikk. Nothing of the removal. |
| Handback | `.git-exclude/review-requests/0.7.0-removal-rm-u-and-prikk-0.72.0-review-request.md`, shared with RM-U1 – RM-U2 (RM-U's commits first), or a review request of its own, `.git-exclude/review-requests/0.7.0-prikk-0.72.0-maintenance-review-request.md` |

## What the architect measured

**The asset:** archive `1a3f85b9b6fcfffd0ab0d552d1c18323c407b5fac4cb1fb74a8b60329b0b5fcd`, which equals its `.sha256`;
binary `90a1390c…`.

**The run.** A release rehearsal of `main` (`b768c668`) with the test prikk moved to 0.72.0 and nothing else changed
(run 52464443633, a measurement commit never meant for `main`): **5,168 passed, 5 failed.**
- **`inklkunn-core/tests/recovery.rs`** (2), each saying `CouldNotBeChecked(Unavailable)`:
  - `a_lost_marker_flags_the_wiki_and_stops_recovery_on_prikk_0_57_0` (*an empty file*);
  - `a_marker_that_is_not_a_number_flags_the_wiki_and_stops_recovery_on_prikk_0_57_0` (*8 with a carriage return*).
- **`inklkunn-signer/tests/format_marker.rs`** (3):
  - `a_lost_marker_is_a_damaged_marker_for_the_driver_and_the_signer_on_prikk_0_57_0_and_newer`;
  - `a_marker_prikk_0_57_0_cannot_read_as_a_number_is_a_damaged_marker_for_the_driver_and_the_signer`;
  - `a_marker_prikk_0_57_0_will_not_read_is_a_damaged_or_unknown_marker_for_the_driver_and_the_signer`.

The shimmed run did not start after the failure, so `EXPECTED_SKIPS` was not measured.

**All five are one thing: the marker advice names format 12.** The letter says so (§1). Probed on the published binary,
`status` and `status --format json`:

| case | 0.69.0 – 0.71.0 | 0.72.0 |
|---|---|---|
| marker not well formed (`8\r\n`) | `… (one of 6, 7, 8, 9, 10 or 11 followed by a newline): `prikk format upgrade` verifies the repository and writes format 9, format 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there, or format 11 where the chain holds a record that moves a retired key's point earlier (the number it held is not known); or restore …` | `… (one of 6, 7, 8, 9, 10, 11 or 12 followed by a newline): `prikk format upgrade` verifies the repository and writes format 9, format 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there, format 11 where the chain holds a record that moves a retired key's point earlier, or format 12 where it holds a retirement of an AUTHOR key (the number it held is not known); or restore …` |
| marker lost (`absent`, `empty`) | `… writes format 9, format 10 where … is there, or format 11 where the chain holds a record that moves a retired key's point earlier; or restore …` | `… writes format 9, format 10 where … is there, format 11 where the chain holds a record that moves a retired key's point earlier, or format 12 where it holds a retirement of an AUTHOR key; or restore …` |

- The list of numbers already parses (`marker_not_well_formed` reads numbers). **The advice does not**:
  `advice_naming_format_11` wants `, or format 11` and `advice_naming_the_anchor` wants a number before `, or `.
- The `refusal-v1` document's id is `damaged-repository` for both, as before.
- **What goes wrong:** a damaged marker under 0.72.0 is read as a plain refusal, so recovery says *could not be checked*
  where the wiki should be flagged as damaged. Nothing is written, but the operator is told the wrong thing. It is
  P69's fault again.

**Format 12, probed:**
- `prikk format upgrade --to 12` exits 0 and writes the marker and `.prikk/unaccepted.container`.
- 0.71.0 refuses the result: `unsupported format version: 12; this repository may have been written by a newer prikk
  (format version 12): upgrade prikk before restoring or changing anything`, id `unsupported-repository-format`.
- `FIRST_READER` has no row for 12, so inklkunn would call that refusal a **damaged or unknown marker**, not the
  operator's mismatch. That is the wrong advice.
- inklkunn never upgrades a format, so a wiki is in format 12 only if its operator upgraded it by hand.

**The rest of the letter changes nothing for inklkunn:**
- **§2, `verify` and `doctor` exit 0 where a tracked file was replaced by a folder, a link or a pipe.** inklkunn's own
  worktree step checks what stands at each path with `lstat` (`inklkunn-signer/src/worktree.rs`) and does not rely on
  prikk's exit for it. No test failed.
- **§2, `archive verify` exits 1 for an archive that lacks content.** inklkunn runs `archive export` only; it never
  verifies or imports an archive. Its reader of the export's JSON does not read `left_out`, so the new
  `taken_back_claims` key changes nothing.
- **§3, format 12's two commands** (`prikk trust author retire`, `prikk sync unaccept`). inklkunn runs neither. An
  operator who runs them by hand on a format-12 wiki gets prikk's refusals in inklkunn's writes, which inklkunn reads as
  plain refusals: nothing is written. That is on the 0.8.0 list, below; not this handoff.
- The removal plan already refuses format 12 (`FormatNotMade`, P69-3: `old > MADE_FORMATS.end()`), with the right words,
  and that refusal does not stop an account deletion (`may_hold_or_receive_a_name` is false for it).
- Every other changed or new sentence belongs to a command inklkunn does not run (`sync`, `unlock --pid`,
  `trust author`, `doctor --unaccept-all`, `archive verify`) or to its help text.

## P72-1 — The marker advice that names format 12

- `upgrade_advice` reads 0.72.0's advice **whole and word for word**: `9, format 10 where the chain's anchor
  (`.prikk/anchor/trust.container`) is there, format 11 where the chain holds a record that moves a retired key's point
  earlier, or format 12 where it holds a retirement of an AUTHOR key`. Then ` (the number it held is not known)` for a
  marker that is not well formed, and nothing for a lost one.
- **Keep each wording in its named list with the prikk versions that print it**, as `FORMAT_11_ADVICE` does. Either
  extend that list into one list of whole advice forms, or add a second named one beside it. Do not build the clause
  list from the format numbers: each form is matched as prikk printed it.
- The older forms stay accepted as they are.
- **Not a prefix match.** A sentence with any word changed stays a plain refusal.
- **Where the `refusal-v1` document is printed, its id must still agree:** `damaged-repository` for a marker.
- **Tests:**
  - the five above pass on 0.71.0 and on 0.72.0;
  - unit tests for the 0.72.0 form of both sentences;
  - unit tests for a form with a word changed, one cut after `format 11 …`, one with `, or format 11` and the 12
    clause, and one with text after it; none is taken.

## P72-2 — Format 12 in the table

- Add `(12, (0, 72, 0))` to `FIRST_READER`. 0.72.0 is the first released prikk that reads 12; the table's rule is met.
  The table's doc gains the one sentence for 12, like the one for 11 (only by `format upgrade --to 12`; 0.71.0 refuses
  it).
- **What follows from the row, each with a test:**
  - a format-12 repository refused by a prikk below 0.72.0 is the operator's mismatch, naming 0.72.0, not a damaged
    marker. Unit level through `classify_format_error` is enough;
  - `no_prikk_writes(Some(12))` says no prikk writes such a wiki, as for 11 (P69-4);
  - the removal plan refuses a wiki whose marker reads 12 before phase 1 (`FormatNotMade`). The code needs no change;
    the test pins it.

## P72-3 — CI's test prikk 0.72.0

- In `ci.yml` and `release.yml`:
  - `PRIKK_TEST_VERSION` → **0.72.0**;
  - `PRIKK_TEST_SHA256_X86_64` → `1a3f85b9b6fcfffd0ab0d552d1c18323c407b5fac4cb1fb74a8b60329b0b5fcd`.
- The `ci.yml` comment gets one sentence for 0.72.0 (the marker advice names format 12, read word for word, P72-1).
- The requirement line (*tested up to*), README, `dependency-policy.md` and CHANGELOG follow.
- `EXPECTED_SKIPS` comes from CI's own shimmed command on the final tree.
- `release.yml` changes, so the architect rehearses.

## Runs

Under the load rules (rule C; `.git-exclude/tmp/heat-guard.sh` before every building command):
1. the targeted tests;
2. fmt, clippy and `RUSTDOCFLAGS="-D warnings" cargo doc` on the changed crates;
3. `cargo check --workspace --all-targets`;
4. the prikk-facing suites of the changed crates on 0.72.0, 0.71.0 and 0.54.0;
5. mutations: the 0.72.0 form not read (P72-1), and the row for 12 removed (P72-2).

The whole workspace and the shimmed run come from the architect's rehearsal.

## Not this handoff — on the 0.8.0 list, with the floor move

- **Read the marker refusals by prikk's id, not by the advice.** This is the third rewording of the same advice in four
  releases (0.63.0, 0.69.0, 0.72.0), and prikk says the list grows with each format. Once the floor is 0.60.0 or later,
  every prikk prints the `refusal-v1` document. Then a marker refusal is: id `damaged-repository`, the document's
  `message` equal to stderr, and one of the two fixed heads (`integrity error: the repository format marker
  .prikk/FORMAT holds "` with the escaped text, or `integrity error: the format marker is lost (.prikk/FORMAT is
  absent|empty)`). The advice after the head is not read. It joins the items already there: doctor as JSON with
  `repair.argv`, `unsupported-repository-format`, and dropping the word forms only older prikk prints.
- **Format 12 done by hand.** An operator who retires inklkunn's author key with `prikk trust author retire`, or takes
  work back with `prikk sync unaccept`, gets prikk's refusals read as plain ones. Say it in inklkunn's words then, with
  the way out, or refuse to run on a format-12 wiki at all; ruled with 0.8.0's plan.

No answer to prikk is needed (the letter says so), and none is drafted.
