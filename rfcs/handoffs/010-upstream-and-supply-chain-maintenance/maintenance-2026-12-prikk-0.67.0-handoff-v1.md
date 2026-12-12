# prikk 0.67.0: a closed current branch no longer stops an acceptance — Developer Handoff v1 (RFC 010)

| | |
|---|---|
| Document | What changes for inklkunn on prikk 0.67.0 (released 2026-12-12; ledger PK-61), and moving CI's test prikk to it. |
| Status | Written by the architect 2026-12-13. **Assignable now.** Lands with the next push of the removal work (RM-F1 – RM-F9), as its last commit. About half a dev day. |
| Basis | prikk's letter `upstream/prikk/receive/2026-12-12-0-67-0-is-out-a-closed-current-branch-is-read.md`; the architect's run and probe (below); M0-1, M0-5, M0-25 |
| Handback | a section in the removal round's review request |

## What the architect measured

**The run:** the published asset (archive `3f6aefb9…`, GitHub's record; binary `a777ffc0…`, prikk's letter) first on
`PATH`, workspace on `634b962e`, under the load rules. **4,914 passed, 6 failed:**
- signer `changed_outside`:
  - `a_closed_current_branch_is_recorded_with_its_own_word_on_prikk_0_57_0_and_newer`;
  - `…_on_the_first_prikk_on_path`;
- signer `current_branch`:
  - `a_change_is_sealed_and_read_back_on_its_own_view_though_the_current_branch_is_closed`;
  - `a_first_change_asked_of_a_wiki_with_history_is_refused_in_inklkunns_words`;
  - `a_closed_current_branch_is_said_and_the_way_out_works_on_prikk_0_57_0_and_newer` and `…_on_the_first_prikk_on_path`.

**All six are one thing.** With the current branch closed outside inklkunn, prikk 0.67.0 lets `worktree-status` and the
reads that name no ref read it. So:
- an acceptance on another view (`heads/main`) is **sealed**, where 0.66.0 refused it with `CurrentBranchClosed`;
- the fixtures' precondition (a bare `log` refuses, with prikk's advice) no longer holds.

**Probe (`arch_probe_a_closed_current_branch_behind_main_in_another_file`, kept in
`.git-exclude/tmp/arch/arch-probe-current_branch.rs`):**
- `heads/side` was made from `heads/main`, then `heads/main` took a newer `pages/Other.md`, then `heads/side` was
  switched to and closed. An acceptance on `heads/main` then changed `pages/Main.md`.
- On 0.67.0 it was sealed. `heads/main` kept `pages/Other.md`'s newer text, `pages/Main.md` is the new one, and `verify`
  and `worktree-status` exit 0.
- On 0.66.0 the same acceptance is refused (`CurrentBranchClosed`), as before.
- **No stale file of the closed branch reaches `heads/main`.**

**Ruling:** this is right, and inklkunn takes it. A closed current branch that is not the view being written no longer
stops the wiki. What still stops it is unchanged:
- **a closed view** that is written to (M0-8, `ViewClosed`, with the compromise sentence);
- **a closed `heads/main`** (M0-28).

So the sign that someone with a maintainer key closed a branch is still said wherever it matters.

## P67-1 — the tests

- The six tests branch on the running prikk's version, through the probe modules as P66-4 does (*no test branches on
  a probe's answer*).
  - **Below 0.67.0:** as now.
  - **From 0.67.0:** the acceptance is sealed, and the probe's assertions hold: the newer file on `heads/main` is kept,
    the changed file is the new one, and `verify` passes. Nothing of prikk's advice appears anywhere.
- **The fixtures' precondition** (`close_the_current_branch` and its kin) asserts what each prikk does. It never asserts
  a refusal that 0.67.0 no longer makes.
- **No product code changes** unless a test shows one is needed. If one does, stop and say so.

## P67-2 — CI's test prikk 0.67.0

- `PRIKK_TEST_VERSION` 0.66.0 → **0.67.0**, `PRIKK_TEST_SHA256_X86_64`
  `3f6aefb9653a8245dbbee7369f5c01123c1e4d67770568280140099ef41f8058`, in `ci.yml` and `release.yml`.
- The requirement line (*tested up to*), README and `dependency-policy.md` follow. KEYS.md's 0.66.0 paragraph is
  unchanged: 0.67.0 keeps that rule.
- `release.yml` changes, so the architect rehearses.

## Not this handoff

- prikk 0.67.0 §2 (*the trust chain is damaged* no longer said falsely while a trust change lands): nothing to change.
  The ledger records it for 0.8.0's floor target.
- §3 (a received signature whose `created_at` is not 0 is refused on import): inklkunn imports no prikk bundle or
  archive. It only makes one, with `archive export`. Nothing to change.
