# prikk 0.69.0: format 11, and the format refusals reworded — Developer Handoff v1 (RFC 010)

| | |
|---|---|
| Document | What changes for inklkunn on prikk 0.69.0 (released 2026-12-20; ledger PK-63), and moving CI's test prikk to it. |
| Status | Written by the architect 2026-12-20. **Assignable after RM-L1.** A push of its own, after the RM-T3/T4 push. About one dev day. |
| Basis | prikk's letter `upstream/prikk/receive/2026-12-20-0-69-0-is-out-format-11-on-demand.md`; the dev team's workspace run under 0.69.0 (RM-K handback, `.git-exclude/tmp/dev/gate34-test.log`); the architect's probes (below); M11, M17, M0-7 |
| Handback | a review request of its own, `.git-exclude/review-requests/0.7.0-prikk-0.69.0-maintenance-review-request.md` |

## What was measured

**The asset:** archive `38fe8a3c…`, which equals its `.sha256`; binary `57b6a4e4…`.

**The run.** The dev team's whole-workspace run on `74d34da4` happened to have 0.69.0 on `PATH`: **5,072 passed, 7
failed.**
- **`inklkunn-signer/tests/format_marker.rs`** (3):
  - `a_marker_prikk_0_57_0_will_not_read_is_a_damaged_or_unknown_marker…`;
  - `a_marker_prikk_0_57_0_cannot_read_as_a_number…`;
  - `a_lost_marker_is_a_damaged_marker…`.
- **`inklkunn-core/tests/recovery.rs`** (4):
  - `a_lost_marker_flags_the_wiki…`, ×2;
  - `a_marker_that_is_not_a_number_flags_the_wiki…`, ×2.

**All seven are one thing: prikk reworded its format refusals.** The letter does not say so. The architect probed
`status --format json` on 0.68.0 and 0.69.0, with a marker of `99`, an empty marker and `8\r\n`:

| case | 0.68.0 | 0.69.0 |
|---|---|---|
| marker `99` | `unsupported format version: 99` | `unsupported format version: 99; this repository may have been written by a newer prikk (format version 99): upgrade prikk before restoring or changing anything` |
| marker not well-formed | `… (one of 6, 7, 8, 9 or 10 followed by a newline): `prikk format upgrade` verifies the repository and writes format 9, or 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there (the number it held is not known); or restore …` | `… (one of 6, 7, 8, 9, 10 or 11 followed by a newline): `prikk format upgrade` verifies the repository and writes format 9, format 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there, or format 11 where the chain holds a record that moves a retired key's point earlier (the number it held is not known); or restore …` |
| marker lost | `… writes format 9, or 10 where the chain's anchor (…) is there; or restore …` | `… writes format 9, format 10 where the chain's anchor (…) is there, or format 11 where the chain holds a record that moves a retired key's point earlier; or restore …` |

**What goes wrong.** inklkunn reads these sentences word for word (`storage.rs`: `unsupported_format_version`,
`unreadable_format_marker` and its parts). So on 0.69.0:
- an unknown or damaged marker is read as a plain refusal;
- recovery says *could not be checked* (`Unavailable`), where the wiki should be flagged as damaged.

Nothing is written either way, but the operator is told the wrong thing about a damaged repository.

The `refusal-v1` document carries a typed kind:
- `damaged-repository` for both marker sentences;
- `refused` for the unknown format.

**Format 11, probed:**
- `init` still makes 10, and `init --repository-format 11` is refused: *takes 8, 9 or 10, not "11"*.
- `format upgrade --to 11` exits 0.
- 0.68.0 refuses the result: *unsupported format version: 11*.

inklkunn never upgrades a format, so a wiki is in format 11 only if its operator upgraded it by hand. Three gaps follow:
- the format table has no row for 11;
- a removal cannot rebuild 11, but its plan does not say so;
- the retired-key sentence is wrong for 11.

**The rest of the letter:**
- §2 (a closed standard output): inklkunn runs neither `setup` nor `sync seal`, and reads every output whole. Nothing
  to change.
- §3 (0.70.0's `author.public_key`): inklkunn's readers of prikk's JSON ignore fields they do not use. It is checked
  when 0.70.0 comes.

## P69-1 — The format refusals, in both wordings

- **`unsupported_format_version`** takes the 0.69.0 sentence whole:
  `unsupported format version: N; this repository may have been written by a newer prikk (format version N): upgrade prikk before restoring or changing anything`.
  The two `N` must be the same number. The old sentence stays accepted as it is.
- **The marker sentences** take the 0.69.0 advice and the list *6, 7, 8, 9, 10 or 11*, each word for word, beside the
  wordings already known. Put each version's wording in a named list with the prikk versions that print it, as
  `JUDGEMENT_ENDINGS` does.
- **Not a prefix match.** A sentence that is not exactly a known one stays a plain refusal.
- **Where the `refusal-v1` document is printed, its kind must agree:** `damaged-repository` for a marker, `refused` for
  an unknown format.
  - Check whether `refusal_document_agrees` already asks this. If it does not, make it ask, with a test.
- **Tests:**
  - the seven above pass on 0.68.0 and on 0.69.0;
  - unit tests for each new sentence;
  - unit tests for a sentence with two different `N`, one cut short, and one with a word added; none is taken.

## P69-2 — Format 11 in the table

- Add `(11, (0, 69, 0))` to `FIRST_READER`. 0.69.0 is the first released prikk that reads 11; the table's rule is
  met.
- **Test:** a format-11 repository read by a prikk below 0.69.0 is the operator's mismatch, naming 0.69.0, not a
  damaged marker. If the probe module can run 0.68.0, run it there; otherwise do it at unit level through
  `classify_format_error`.

## P69-3 — A removal on a format it cannot make: refused by the plan

- The plan refuses a repository whose format the running prikk cannot make. Today `FormatNotMade` covers formats below
  8 only; extend it to formats above 10, which means 11 today.
- Name the formats in one place: those `init --repository-format` takes, 8 – 10, as measured on 0.62.0 – 0.69.0.
  Do not scatter the numbers.
- **The refusal's sentence** says that a removal rebuilds the repository in its own format, that no prikk makes format
  11 from scratch, and that the removal cannot be run on this wiki. It offers no way out: there is none in 0.7.0, so
  it promises none.
  - If you think a way out exists, write it in your handback; do not build it.
- **Test:** plan level, a wiki whose marker reads 11 is refused before phase 1.

## P69-4 — The retired-key sentence on format 11

- `writing_prikk(Some(11))` today says the marker *names no format this build knows*. With P69-2 that is false, and
  the truth is that **no prikk writes such a wiki**: 11 needs 0.69.0 or later, and every prikk from 0.66.0 refuses
  that history.
- Say that, in inklkunn's words, naming both versions. It is the same family of sentence as `writing_prikk`'s range.
- **Test:** the sentence for 10 (a range) and for 11 (none).

## P69-5 — CI's test prikk 0.69.0

- In `ci.yml` and `release.yml`:
  - `PRIKK_TEST_VERSION` → **0.69.0**;
  - `PRIKK_TEST_SHA256_X86_64` → `38fe8a3cbfe9c77384b4ae4878c0a87ab3b28a65073cfa9ae79a232dd56a5f5a`.
- The requirement line (*tested up to*), README, `dependency-policy.md` and CHANGELOG follow.
- `EXPECTED_SKIPS` comes from CI's own shimmed command on the final tree.
- `release.yml` changes, so the architect rehearses.

## Runs

The owner's slot of 2026-12-16 covers these runs, with the waiting rule: the `pgrep` waits. Run:
1. the targeted tests;
2. fmt, clippy and doc;
3. the whole workspace once on the final tree under 0.69.0;
4. the prikk-facing suites on 0.69.0, 0.68.0 and 0.54.0;
5. CI's shimmed command;
6. mutations for P69-1 (the old sentence only), P69-2 (the row removed) and P69-3 (the bound back to `< 8`).

## Not this handoff

- **A line for prikk's next letter,** bundled and not sent alone. This is the second release running whose letter says
  *no new command and no new JSON schema* while a sentence inklkunn reads changed (P68's note; P69's format
  refusals).
  - **The ask:** that a letter name every changed refusal sentence, or that the format refusals carry a typed `reason`.
    The `refusal-v1` document has a `reason` field, and these refusals leave it `null`.
  - The architect drafts the line; the owner sends it.
