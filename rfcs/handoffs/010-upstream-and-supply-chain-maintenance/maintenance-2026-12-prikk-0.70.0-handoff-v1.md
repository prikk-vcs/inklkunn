# prikk 0.70.0: doctor's way out for an interrupted publication is longer — Developer Handoff v1 (RFC 010)

| | |
|---|---|
| Document | What changes for inklkunn on prikk 0.70.0 (released 2026-12-24; ledger PK-64), and moving CI's test prikk to it. |
| Status | Written by the architect 2026-12-24. **Assignable after RM-T5 – RM-T6 are handed back**, before RM-T7 – RM-T8. A push of its own. About half a dev day. |
| Basis | prikk's letter `upstream/prikk/receive/2026-12-24-0-70-0-is-out-an-author-shows-a-key.md`; the architect's run and probe (below); handoff 005 K19, M61, M69, PK-49 |
| Handback | a review request of its own, `.git-exclude/review-requests/0.7.0-prikk-0.70.0-maintenance-review-request.md` |

## What the architect measured

**The run:**
- **Binary:** the published asset first on `PATH`. The archive is `bb7b2b7d…`, which equals its `.sha256`; the binary is
  `40f28d6f…`.
- **Tree:** the workspace at `1d0cf83b`, which is P69's final tree.
- **Result: 5,072 passed, 15 failed.**

The 15, every one about a **view creation killed after prikk published the ref's pointer**:
- signer `recover`: 8;
- core `view_recovery`: 6;
- core `recovery`: 1, `a_rotation_refuses_while_a_views_creation_is_unfinished…`.

**All fifteen are one thing.** prikk's doctor reports an interrupted publication as `PRIKK-VERIFY-REF-POINTER-LEADS-LOG`,
and 0.70.0 lengthens its message and recommendation. Probe: a `branch create heads/draft` whose ref log was put back
afterwards, which is what the stand-in does, run with the published 0.69.0 and 0.70.0:

| prikk | recommendation |
|---|---|
| 0.55.0 – 0.58.0, and 0.69.0 | ``run `prikk ref complete heads/draft`; doctor does not sign or append`` |
| 0.70.0 | ``run `prikk ref complete heads/draft` (it signs: it needs a maintainer key adopted here); a repository without one runs the cut `prikk bundle import --adopt` (or `prikk archive import --adopt`) again, with that bundle or archive or any `--with-ref-log` bundle that carries the record of the state heads/draft's pointer leads the log by; doctor does not sign or append`` |

The 0.70.0 message ends with the same sentence, without `; doctor does not sign or append`. **The ref is named twice.**

**What goes wrong.** `Diagnostic::lead_ref` (`inklkunn-signer/src/recover/text.rs`) knows the two earlier forms word for
word. On 0.70.0 it returns `None`, so:
- `only_ref_lead` names nothing;
- recovery's plan for a half-made view is empty;
- a rotation's check does not see the lead as one.

Nothing is written, and the wiki stays flagged. But a crash that recovery repaired on every earlier prikk now needs the
operator by hand.

**The rest of the letter changes nothing for inklkunn:**
- **§1:** `author.public_key`, `trust author list` and the extra value in `show`'s text. inklkunn reads `show` only as
  JSON (`--format json`), and its readers ignore fields they do not use. `author.outcome` is not read.
- **§2:** `bundle import --adopt` moving a branch. inklkunn imports nothing.
- **§3:** the security fix (GHSA-mpvf-89j5-w9rv). It concerns imports into a repository that retired a key, and
  inklkunn imports nothing. A closed or failing stderr no longer stops a command; nothing inklkunn does depends on it.

## P70-1 — The third form of the recommendation

- `lead_ref` reads the 0.70.0 form **whole and word for word**. Its fixed words go into named constants, beside
  `SEAL_FIRST_HEAD` and `SEAL_FIRST_TAIL`, with the prikk that prints them.
- **The two refs must be the same** (`run `prikk ref complete <ref>` …` and `… the state <ref>'s pointer leads the log
  by`), and of the ref shape already checked. The message must end with the recommendation's sentence, as for the other
  forms.
- **Not a prefix match.** A sentence with any word changed stays `None`.
- **Recovery's plan does not change:** it is still `ref complete`, checked against prikk's own plan, then the cleanup.
  The new clause about `bundle import` is for a repository without a maintainer key, which an inklkunn wiki never is;
  inklkunn never runs it.
- **Tests:**
  - the 15 pass on 0.69.0 and on 0.70.0;
  - unit tests for the 0.70.0 form;
  - unit tests where the two refs differ, a word is changed, the form is cut short, or text comes after it; none is
    read.

## P70-2 — CI's test prikk 0.70.0

- In `ci.yml` and `release.yml`:
  - `PRIKK_TEST_VERSION` → **0.70.0**;
  - `PRIKK_TEST_SHA256_X86_64` → `bb7b2b7d326514aca81c17bc7df62f5c14f689c097733d102e0cffee4a513fbb`.
- The requirement line, README, `dependency-policy.md` and CHANGELOG follow.
- `EXPECTED_SKIPS` comes from CI's own command.
- `release.yml` changes, so the architect rehearses.

## Runs

The owner's slot of 2026-12-16 covers these runs.
- **Waiting:** `wait-clear.sh` in its own command before every building one.
- **Run:**
  1. the targeted tests;
  2. fmt, clippy and doc;
  3. the whole workspace on the final tree under 0.70.0;
  4. the prikk-facing suites on 0.70.0, 0.69.0 and 0.54.0;
  5. CI's shimmed command;
  6. mutations: the 0.70.0 form not read, and the two refs not compared.

## prikk's reply of 2026-12-24, and why P70-1 stays as written

prikk answered our letter the same day (`upstream/prikk/receive/2026-12-24-re-the-sentences-you-read.md`):
- doctor's JSON carries this finding's way out as `repair.argv`, `["ref", "complete", "<ref>"]`. It has done so since
  0.60.0; the architect measured it on 0.69.0 and 0.70.0.
- From 0.71.0, each letter lists every changed sentence, and an unknown format gets its own refusal id.

**inklkunn reads doctor's text, not its JSON** (`recover/text.rs`), and its floor is 0.54.0, which has no `repair`.
Moving the whole reader to JSON is more than this release needs. So:
- **P70-1 stays as written** for 0.7.0: the third form, read word for word.
- **On the 0.8.0 list, with the floor move to 0.67.0 or later:**
  - read doctor as JSON, and act on `repair.argv` rather than the words;
  - read `unsupported-repository-format` where prikk gives it;
  - drop the word forms that only older prikk prints.

## Not this handoff

**prikk's letter.** The owner sent it on 2026-12-24 (`upstream/prikk/send/2026-12-24-0-68-0-to-0-70-0-sentences-we-read-changed.md`),
and prikk answered the same day (above).
