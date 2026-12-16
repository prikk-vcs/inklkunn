# prikk 0.68.0: the judgement note's second half is reworded — Developer Handoff v1 (RFC 010)

| | |
|---|---|
| Document | What changes for inklkunn on prikk 0.68.0 (released 2026-12-16; ledger PK-62), and moving CI's test prikk to it. |
| Status | Written by the architect 2026-12-16. **Assignable after RM-J is committed.** Lands with the push of the RM-T3/T4 round, as its last commits, as P67 did. About half a dev day. |
| Basis | prikk's letter `upstream/prikk/receive/2026-12-16-0-68-0-is-out-one-key-one-id.md`; the architect's run (below); P66-2 (the note lines), PK-59 (b) |
| Handback | a section in the removal round's review request |

## What the architect measured

**The run:**
- **Binary:** the published asset first on `PATH`. The archive is `81bdfb38…`, which equals its `.sha256`; the binary is
  `4d213725…`.
- **Tree and conditions:** the workspace on `main` at `8d70de59`, under the load rules.
- **Result: 4,932 passed, 9 failed.**

The failures:
- signer `accept`: seven `on_0_66_0_…` tests:
  - `a_strangers_block_with_no_retirement…`;
  - `a_key_removed_by_hand…`;
  - `a_wiki_that_retired_a_key_takes_no_change…`;
  - `a_check_that_cannot_answer…`;
  - `a_strangers_block_after_a_retirement…`;
  - `a_late_block_by_the_retired_key_itself…`;
  - `finishing_is_refused_while_the_key_is_trusted…`.
- signer `recover`: two `on_0_66_0_…` tests:
  - `recoverys_seal_over_records_no_retirement_explains…`;
  - `a_queued_patch_on_a_wiki_that_retired_a_key_stays_queued…`.

**All nine are one thing.** prikk prints its judgement note before the `history-not-trusted` refusal, and 0.68.0
reworded the note's second half:

| prikk | the note |
|---|---|
| 0.66.0 – 0.67.0 | `note: judging the whole history this write builds on (<why>); this takes about 2 seconds for each 10,000 blocks` |
| 0.68.0 | `note: judging the whole history this write builds on (<why>); the time grows with the number of blocks and with the number of key retirements` |

The four reasons (`<why>`) are unchanged in the 0.68.0 binary.

**What goes wrong:**
- `without_leading_notices` (`inklkunn-prikk/src/storage.rs`) recognises a note only whole, word for word, so the
  0.68.0 note is kept as the refusal's first line.
- `history_not_trusted` (`writes.rs`) then does not find its sentence on the first line, and the refusal falls through
  to `Queued { step: "seal" }`, with prikk's raw text, note included.

**What it means for an operator:** on a wiki that retired a key, run on 0.68.0:
- nothing is sealed, so this fails closed;
- the operator gets prikk's words instead of inklkunn's (*this wiki retired a maintainer key …*, or the compromise
  sentence);
- the refused patch stays queued instead of being taken back.

So this is a wrong message and a stranded patch, not a security hole. It still has to be fixed before 0.7.0 can say
*tested up to 0.68.0*.

**The rest of the letter changes nothing for inklkunn:**
- **§1, one key, one id:** inklkunn never adopts one key under two ids. Keys are fresh per wiki on creation and on
  rotation; a cancelled retirement and the rebuild put the same key back under the same id. The trust-list reader
  ignores fields it does not use (`keys[].also_adopted_as`).
- **§2, imports:** inklkunn imports no prikk archive or bundle.
- **§3, merge:** inklkunn runs no `merge`.

## P68-1 — the note, for every prikk that prints it

- `is_judgement_note` takes the note with **either** second half above, each word for word, with one of the four
  reasons. Put the two halves in a named list beside `JUDGEMENT_REASONS`, with the prikk versions that print each.
- **Do not loosen it** into a prefix match. A line that is not exactly a known note stays the refusal's first line, as
  P66-2 ruled. A future rewording therefore shows up as a test failure, never as a wrong reading.
- **Tests:**
  - `format/tests.rs` covers the new half with each reason.
  - A line with the 0.68.0 half and an unknown reason is not dropped.
  - A line with neither half is not dropped.
  - The nine tests above pass on 0.67.0 and on 0.68.0.
- **No other product code changes.** If a test shows one is needed, stop and say so.

## P68-2 — CI's test prikk 0.68.0

- `PRIKK_TEST_VERSION` goes from 0.67.0 to **0.68.0**, with `PRIKK_TEST_SHA256_X86_64`
  `81bdfb38dcff12cedeb5fa70c671ebc97f1b650e0f03ce12c5b63fda36a5a297`, in `ci.yml` and `release.yml`.
- The requirement line (*tested up to*), README and `dependency-policy.md` follow.
- `EXPECTED_SKIPS` is taken from CI's own shimmed command on the final tree, as in RM-I15.
- `release.yml` changes, so the architect rehearses.

## Not this handoff

- A line for prikk's next letter, bundled and not sent alone: the letter said *no new command and no new JSON schema*,
  but the note's printed sentence changed. inklkunn reads that note word for word because prikk prints no id for it.
  The ask: an id for the note, or a word that the note's wording is stable. The architect drafts this; the owner sends.
