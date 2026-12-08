# Upstream and supply-chain maintenance, November 2026 — Developer Handoff v1 (RFC 010)

| | |
|---|---|
| Document | Three things on `main` that changed outside inklkunn, found at the review of 2026-11-13: an advisory against the bundled SQLite (M1), a test that assumed one curl build's memory footprint (M2), and prikk 0.56.0 and 0.57.0, both released (M3). |
| Status | Written by the architect 2026-11-13. **Assignable now**, beside handoff 005's K15 – K23. M1 first: CI's supply-chain job is red on `main` until it lands. |
| Decision | M1 by the owner's standing rule (`docs/dependency-policy.md`: **no standing ignore**): fix by upgrading. Reachability is low and is **not** the reason to wait (below). planeter is making the same change for the same advisory (its `advisory-rusqlite-handoff-v1`); the two projects' minimum Rust versions move in step. |
| Basis | RUSTSEC-2026-0459 (`libsqlite3-sys` < 0.39.0, bundled SQLite < 3.54.0: a crafted database and `-wal` pair with different page sizes can return uninitialized page-cache memory; local; CVSS 4.0 medium); `rusqlite` 0.41 / 0.42 release notes; prikk's `CHANGELOG.md` for 0.56.0 (2026-11-08) and 0.57.0 (2026-11-12); `docs/dependency-policy.md` rules 1 and 3; ledger PK-21, PK-26, PK-36, PK-39, PK-43. |
| Handback | One review request, `010-maintenance-2026-11-review-request.md`, with every gate, the prikk version of each with-prikk run, and the advisory database's HEAD. |

## M1 — RUSTSEC-2026-0459: upgrade `rusqlite`, no ignore

1. **Measure first, in a scratch worktree** (dependency policy rule 1), for `rusqlite` 0.41 and the newest release (0.42 today):
   the lock's crate count before and after, deny, audit (a fresh advisory database), new licenses, **the bundled SQLite version
   (≥ 3.54.0) with how you know it**, the declared Rust version of `rusqlite` and `libsqlite3-sys`, and the source lines each needs.
2. **Adopt the newest that clears the advisory with the fewest source changes** (say why if not the newest). If it declares a
   higher Rust version than the workspace's 1.88.0, raise `rust-version` to **exactly** what it declares, nothing more, and
   update everything that names it (the `msrv` CI job, `pin-check`'s rule, `docs/`, the CHANGELOG). The compiler pin (1.99.1) does
   not change.
3. Code changes in `inklkunn-store` (and wherever `rusqlite` is used) only for API changes; **no test edited to pass** except for a
   signature that no longer exists (list each).
4. **Reachability, as evidence:** list every `Connection::open*` and the file it opens and who can write it. (Today one: the store's
   own database in the operator's data directory.) Report anything that opens a path an outsider can influence.
5. A row in `docs/dependency-policy.md` (the advisory, the versions, the bundled SQLite, the lock counts, no ignore) and one line
   under `[Unreleased]` in `CHANGELOG.md`.

**0.2.0's exposure (for the record):** a crafted pair needs write access to the data directory as the service's user, which
already gives the attacker the store itself. No patch release; 0.3.0 ships the fixed SQLite.

## M2 — the curl ceiling test

`inklkunn-fetch`'s `the_real_vector_runs_under_the_ceiling_and_the_real_curl_is_stopped_by_a_small_one` assumes curl cannot start
under 1 MiB; curl 8.23.0 can. Keep what the test is for (handoff 002's F3: the ceiling reaches the real curl) without assuming any
curl build's footprint: the real vector runs curl through the one shared `prlimit` wrapper with exactly the configured ceiling
(assert the command the wrapper runs and the limit the child reports, as the first half does), and a deterministic stand-in that
allocates past a small ceiling is stopped. No test may depend on the host's curl version.

## M3 — prikk 0.56.0 and 0.57.0: the re-baseline

**Measured by the architect on 2026-11-13** (tree `1ac27d8`): the whole suite with prikk **0.56.0** on `PATH` passes except M2's test
(2,618 passed, 1 failed; the same failure as on 0.55.0). 0.56.0's security fixes (`bundle import`, `archive import` and
`extract --claim` admitted forged signatures) are in commands inklkunn never runs (it runs `archive export` only), so the floor does
not have to move for them; the operator notes say an operator who imports by hand should run ≥ 0.56.0.

1. **0.56.0 — confirm and record.** Read the 0.56.0 output changes against every verb the driver and the signer run (`log --ref` now
   exits 1 for a block id — PK-36's fix; `branch --format json` and its signer field — PK-26; `verify` and `doctor` may report
   `unreached objects` as a warning) and say for each whether inklkunn's parsing is affected; a test where one is. The ledger rows
   are the architect's, from your table.
2. **0.57.0 — measure, then adopt.** Install it privately (never over the host's `prikk`), run the suite with it, and report
   per failing test why. Then: C11's late-seal check reads `sealed_by` (PK-39) where prikk provides it, and recovery offers
   discarding a sound queued patch as an operator-confirmed step (PK-43) — or say why either cannot be taken yet. **The floor moves
   only with a feature that needs it,** and then to exactly the release that has it; say which.
3. The with-prikk gate runs name the prikk version they used; until the floor moves, CI's floor stays 0.54.0.

## Non-change scope

No `deny.toml` or `.cargo/audit.toml` ignore. No other dependency update unless the new `rusqlite` forces it (list it). No schema,
file layout or WAL change. No tag, no release, no version change.

## Corrections from the review of 2026-11-14 (binding; **before 0.3.0**)

M1 and M2 are **Approved**; M3 is **Conditionally Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-review-result.md`). The
architect applied the lock bump of `ammonia` 4.2.5 and `rustix` 1.1.6. Hand back M4 – M11 as one request,
`010-maintenance-2026-11-corrections-review-request.md`.

- **M4 — the audit trail says what happened.** The begin event records *asked to take back queued patch X*, not *confirmed*; whenever
  no `discard-queued` step results, the plan says *`--discard-queued-patch X` was not used: <why>* and the end event records it.
- **M5 — `recover --plan` writes nothing.** prikk's `uncommit --plan-only` preview is asked only in a run, under the lease; a run
  without the operator's word stops with the preview and the command, as now.
- **M6 — a stale lock beside an orphan patch is not a dead end:** recovery clears the stale lock (`ClearLocks`) and then stops at
  `foreign-queued-patch` with the preview; a test.
- **M7.** The discard command is offered only when it would be honoured, with the wiki's id in place of `<wiki>`; the preview's lines
  replace K23's direction characters as well as control characters.
- **M8 — *no late seals* only when the list is whole.** PK-39's list is used only when no stage of the report went unevaluated, or
  when the published 0.57.0 is shown to fill `block_seals` independently of the other stages (say which, with the evidence).
- **M9.** The `Uncommit` cost rule is re-measured on the published 0.57.0.
- **M10 — 0.57.0 measured on the published release** (tag `149a9e3d`; the host's `prikk` is now 0.57.0, installed by the owner): the
  suite, PK-39 and PK-43's behaviours and every statement of `m3-measurements-2026-11.md` that was made on the `bfd5b3c9` build. A binary
  the work needs is the owner's installation, or `gh release download` with its `.sha256` checked; **never an address built to get
  past a guard**.
- **M11 — format 8.** The operator notes say a wiki created under prikk 0.57.0 is format 8 and an older prikk refuses it; the driver
  turns prikk's `unsupported format version: N` into a typed error that names the version and does not flag the wiki;
  `prikk_format_version` is filled at creation for information.

## Corrections from the review of 2026-11-14, second round (binding; **before 0.3.0**)

M4 – M11 are **Conditionally Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-corrections-review-result.md`).
**prikk's reply of 2026-11-14** (ledger v1.7, PK-44 – PK-47) is the basis of M13 – M16. Hand back M12 – M19 as one
request, `010-maintenance-2026-11-corrections-2-review-request.md`.

- **M12 — M6 only where it helps.**
  - The stale lock beside an orphan patch is cleared only when prikk has `uncommit`. On 0.55.0 and 0.56.0 the stop clears nothing.
  - No other stop clears a lock.
  - A plan promises *the command that does it* only when a run would offer it: the queue targets the worktree's branch.
  - One real-prikk test on 0.57.0: a held stale lock makes `uncommit --plan-only` refuse (PK-47), and the run that clears it then reads the preview.
- **M13 — `block_seals` is whole by prikk's rule as well as ours.**
  - `block_seals_are_whole` also requires that the `objects` stage is `evaluated` and that `failed_objects` is empty (PK-39). The existing conditions stay until prikk's reference states the rule.
  - `docs/KEYS.md` says what prikk says: a damaged Block is missing from the list and named in `failed_objects`; a later failure does not shorten it.
  - A stand-in shape where every stage is evaluated but `failed_objects` is not empty.
- **M14 — the cleanup-pending step says what it checks.** The comment, the step's note in the plan, and `docs/RECOVERY.md` say this: the queue holds exactly the tip block's patches whenever `verify` reports the code (PK-44), and the step requires a tip block of exactly the one published patch. So the queue's **content** is checked, not only its size. Keep the size check from the plain text as well.
- **M15 — an empty lock: the operator's step that keeps working.** Recovery stays fail-closed (PK-45: an empty lock names no process, so no lease record proves it ours). `docs/RECOVERY.md`'s step:
  - becomes `prikk unlock --lock <that path> --force`, after the checks it already lists (size 0, no prikk or bwrap working in the repository);
  - says that `--force` also overrides a holder that appears running, so it is for this file only, and only after those checks;
  - drops the sentence *`--force` is not needed*.

  The runbook test runs exactly that form. On 0.55.0 it does what the help says. inklkunn's own stale-lock step keeps `--yes`.
- **M16 — a lone metadata-debris warning is not in the way.** `DoctorReport::others` never counts `PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS` (PK-46: harmless, and the next commit clears it). The plan notes it in one line: *prikk's stale ref metadata; the next accepted change clears it*.
  - The `doctor-trouble` section of `docs/RECOVERY.md` for it is replaced by that sentence.
  - Kill-matrix rows that ended at `doctor-trouble` for it now recover. One test through the real state on 0.57.0 shows the next acceptance's commit clearing it.
  - Never `seal` with nothing queued as a way out.
- **M17 — a format error is classified, never assumed** (R-a, R-h). It is an operator mismatch, not flagged, only when the running prikk's version is known not to read format N. The rule is one table in `inklkunn-prikk`: format 8 is read from 0.57.0 on. Any other case is a **damaged or unknown format marker**:
  - the wiki is flagged, so the verdict does not stay *Verified*;
  - recovery stops with a named stop (`format-marker`), and its runbook section says to compare `.prikk/FORMAT` with a backup;
  - nothing claims *nothing is damaged*.

  The sentence names the version prikk gave, never a fixed *8*. The signer and the driver use one classifier with the same conditions (exit 1, no `refusal-v1` report). Leading zeros are refused. RECOVERY.md covers a wiki that was created in format 8. Tests: the marker without its newline on 0.57.0, `9` on 0.57.0, `8` on 0.55.0.
- **M18 — the word's fate says what the run did** (R-b, R-c). The end event's sentence is derived from the steps that **finished**, never from the plan's intent:
  - *taken back* whenever `discard-queued` finished, whatever failed after it;
  - *the lock was not cleared: <why>* when `clear-locks` failed;
  - *recovery ended in an error before it took the patch back* only when it did end before that.

  A recovery error therefore carries the steps done, or the trail is written per step. Tests for both orders.
- **M19 — the preview's line separators.** The preview's replacement set gains U+2028 and U+2029, as `message.rs` and `audit.rs` treat them. Make it one shared definition if they are the same set; otherwise name why they differ. The test that keeps U+2029 changes with it.

Process: the dates of records are the day's real date (the request said 2026-11-15 on 2026-11-14).

## Corrections from the review of 2026-11-14, third round (binding; **before 0.3.0**)

M12 – M19 are **Conditionally Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-corrections-2-review-result.md`). Hand
back M20 – M26 as one request, `010-maintenance-2026-11-corrections-3-review-request.md`.

- **M20 — every damaged marker is a marker error** (T-a, T-e, T-f).
  - **What is classified.** The classifier also recognises prikk's own sentence for a marker it cannot read: `integrity error: the repository format marker .prikk/FORMAT holds "<text>", which is not a format number this version reads (it reads formats …)`. It is matched exactly as M17 matches the other, and measured on 0.55.0 and 0.57.0. Its result is `FormatMarker`.
  - **Tests:** the markers `8\r\n`, ` 8\n`, `x\n` and an empty file, each on 0.55.0 and 0.57.0, each ending flagged and at the `format-marker` stop.
  - **The flag's reason says what it is.** Add a reason for a damaged format marker, or say in the plan's line why `interrupted` is used; never print *interrupted* for it.
  - **`docs/RECOVERY.md` and `SECURITY.md`** say that the next check flags the wiki, and when checks run.
- **M21 — the plan promises only what the run will do** (T-b).
  - `--plan` asks `has_uncommit`, which is safe in a plan (M12).
  - `InARun` promises the take-back only when prikk has the verb and no stale lock stands in the way.
  - Otherwise the plan says what the run will do: clear the lock and stop with the preview, or nothing, and why.
  - Tests on 0.55.0 and on 0.57.0 with a stale lock, comparing the plan's sentence with what the run did.
- **M22 — the sentences are true** (T-c, T-g, T-h).
  - `AfterSteps` never says *nothing was done* when steps were done.
  - *The lock was not cleared* only when the clear itself failed; a failed re-listing after a clear says so.
  - *Still held* names the lock that is.
  - `is_line_or_control` is used by every text shown as one line, including the foreign-block summary and rollback's `fit`, or the doc comment claims less.
  - Tests assert the whole sentence.
- **M23 — debris is never in the way, in the signer too** (decision 1, T-d). The cleanup-pending step and the view-creation step read *only that finding* through the same rule as `others()`. RECOVERY.md's sentence is then true. Test: debris beside each of the two, on the real state where it can be made.
- **M24 — `failed_objects` read leniently** (T-i). A value that is not a list makes the list not whole; the rest of the report is still read. A driver test.
- **M25 — CI runs the 0.57.0 tests** (T-j, decision 4).
  - `ci.yml`'s build job and `release.yml` install the prikk **0.57.0** release asset as well as the floor. The asset's checksum is pinned in the workflow beside the floor's: `4e621147c3064c1f456803c67f120df9ea35d93e40554e920c9ea55e69d3f9a8` for `prikk-x86_64-unknown-linux-gnu.tar.gz`, measured by the architect against its `.sha256`.
  - It goes in its own directory **after** the floor on `PATH`, so the floor stays the prikk every other test uses.
  - The with-prikk run fails if any `skipping: prikk 0.57.0 or newer not found` or `skipping: no prikk older than 0.57.0` line appears.
  - The shimmed run removes both directories, and `EXPECTED_SKIPS` counts what it counts today.
  - `floor-check` and RFC 010's pin rule name the second pin as a **test-only** prikk, not a floor.
- **M26 — no test fails because the machine is busy** (T-k, and the knowledge result's U-k).
  - **The lock test:** the waiter takes the lock with the product's grace, or the test runs in its own process. What it asserts stays.
  - **The Argon2 test:** it asserts the parameters, and keeps a timing bound only as generous as the slowest supported runner needs (say how much that is).
  - **K40's bounds:** they become counts of work (lookups, or `Arc::ptr_eq` for the memo) instead of wall-clock times.
  - **Every other wall-clock assertion in the workspace:** list each, and say for each why it is safe under load or change it.
- **M27 — first: CI's clippy is red on `main`** (`ce3a3bf`, run 43578514323; T-l).
  - **The fault.** The pinned compiler's clippy (1.99.1) refuses `crates/inklkunn-web/src/api/endpoints/knowledge_api.rs:236`, `.map(&said_in)`, under `needless_borrows_for_generic_args`. The fix is `.map(said_in)`. The architect measured on 1.99.1 that this is the only finding (fmt is clean too).
  - **The cause.** The host's default toolchain is now **1.100.0**, whose clippy does not report it, and every local gate (the dev team's and the architect's) ran `cargo clippy` on the default.
  - **So, in this order:**
    1. The fix, alone, as the first commit, pushed by the architect.
    2. A `rust-toolchain.toml` naming exactly the pinned compiler and the components CI installs (`rustfmt`, `clippy`), so every plain `cargo` in the checkout uses the pin. `pin-check` holds it equal to `ci.yml`, `supply-chain.yml` and `release.yml`'s `RUST_TOOLCHAIN`.
    3. Checks of the rest:
       - The `msrv` job and `cargo +1.89.0 check` keep their explicit toolchain.
       - The Dockerfile's builder is named in the same check if it names a toolchain.
       - Say whether anything else (the measurement tool, the scripts) assumed the default.

## Corrections from the review of 2026-11-14, fourth round (binding; **before 0.3.0**)

M20 – M27 are **Conditionally Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-corrections-3-review-result.md`); M27
step 1 was pushed alone and CI is green on it. RFC 010 D-3 now names the test-only prikk. Hand back M28 – M33 as one request,
`010-maintenance-2026-11-corrections-4-review-request.md`.

- **M28 — CI takes a patch back on 0.57.0** (W-a).
  - Every test whose subject needs a 0.57.0 verb (the take-back, its worktree restore, the confirmation, the kill matrix's take-back row) runs that subject on the first prikk 0.57.0 or newer on `PATH` (`new_057`, `prikk_where`), and prints the guarded skip line when there is none.
  - The floor's *no verb* answer stays a test of its own on the first prikk on `PATH`.
  - List every test that branches on the prikk version, and say for each which prikk runs which branch.
  - The comments in `ci.yml` and `release.yml` say what is true.
- **M29 — every install of the pin names its components** (W-b).
  - `supply-chain.yml` and `release.yml` (`:144`, `:314`) install 1.99.1 with `--component rustfmt --component clippy`, as the toolchain file asks.
  - pin-check requires the file's components on every install of the pin (a planted-failure test).
  - Say whether any job now downloads anything it did not before.
- **M30 — tests that fail rather than pass or hang** (W-c, W-d).
  - K40's counters count units of work: links and anchors read. The quadratic rewrite above must fail.
  - The follow-up test bounds its wait (a `recv_timeout` long enough for a loaded runner) so a regression fails.
  - Every CI job gets a `timeout-minutes` (twice its slowest recent run, stated).
- **M31 — the sentences hold in every order** (W-e, W-f).
  - The sentence of a step that failed survives a later audit failure: the error carries it, and the steps done.
  - `AfterLocks` promises a clear only when prikk's liveness says the holder is not running. Otherwise the plan says the run will stop at the lock and why, as the run does.
  - A test of each.
- **M32 — the documents** (W-g).
  - `docs/RELEASING.md` and `docs/dependency-policy.md` describe the test-only prikk, the skip guard and `rust-toolchain.toml`.
  - `SECURITY.md` and `docs/RECOVERY.md` say that the check after a seal is throttled (at most once a minute), and use one wording for a retirement's end.
  - `inklkunn-fetch/src/scrub.rs` uses `is_line_or_control`.
- **M33 — `Witness.format_marker` is an enum** (decision 2): a marker error with a number, and a marker error without one. There is no `Option<Option<_>>`.

## Corrections from the review of 2026-11-14, fifth round (binding; **before 0.3.0**)

M28 – M33 are **Conditionally Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-corrections-4-review-result.md`). Hand
back M34 – M37 as one request, `010-maintenance-2026-11-corrections-5-review-request.md`.

- **M34 — no test of a 0.57.0 subject passes by not reaching it** (Z-a, decision 2).
  - The four `reports_block_seals` tests are split as M28 split the take-back: a floor test, and an `on_0_57_0_…` test on the first prikk 0.57.0 or newer, with the guarded lines.
  - `a_block_prikk_cannot_read_…` never returns without a guarded line.
  - A workspace check (a test in `floor-check`, or a grep in CI) fails on any early return after a prikk-capability probe that prints no guarded line.
- **M35 — `pin-check` reads the workflows as YAML** (Z-b).
  - Jobs and their `timeout-minutes` come from a YAML parser (`serde_yaml` is already in the lock for the workflow tests), not from line shapes.
  - An install is any `rustup toolchain install` or `rustup install` of the pin anywhere in a `run:` script, single-line or block, split at `;`, `&&`, `||` and newlines.
  - Every one of the reviewer's forms is a planted-failure test.
  - Each non-vacuity guard counts what it guards: jobs, and installs found by the parser.
- **M36 — `scrub` and the lock step** (Z-c, Z-d, decision 3).
  - `scrub` filters line separators and controls **before** it redacts, with the reviewer's case as a test.
  - A parity test (fetch's dev-dependency on the store) holds `scrub`'s copy of `is_line_or_control` equal to the store's over every code point.
  - A `ClearLocks` step whose lock prikk says appears running says so in the plan: the run will try it and stop there, and why. A test on 0.57.0's listing.
- **M37 — smaller points and CI** (Z-e; the knowledge result's decision 2).
  - The kill matrix's 0.57.0 row takes the patch back from the kill state and shows the worktree put back.
  - `binaries` gets `timeout-minutes: 10`.
  - **CI lifts the runner's restriction on unprivileged user namespaces** for the test steps (`sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0`, Ubuntu 24.04), so the PID-namespace test of K55 runs. The with-prikk run's guard fails on `skipping: PID namespaces unavailable` as on the 0.57.0 lines.
  - Say whether the bubblewrap self-skips then stop printing in CI, which would make the sandbox tests real there too.

## Corrections from the review of 2026-11-14, sixth round (binding; **before 0.3.0**)

M34, M36 and M37 are **Conditionally Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-corrections-5-review-result.md`).
**M35's premise was the architect's error** (no YAML crate is in the lock), and it is replaced by M38. Hand back M38 – M40 as one
request, `010-maintenance-2026-11-corrections-6-review-request.md`.

- **M38 — `pin-check` refuses what it cannot read** (replaces M35; no new crate). The workflows are held to one canonical form, and `pin-check` fails on anything outside it:
  - `jobs:` is a line of its own, and each job key is `^  [a-z0-9-]+:$`, with no comment or trailing space;
  - each job has `timeout-minutes: <N>` among its own keys, before its `steps:`;
  - every line that mentions `rustup` is one of the canonical install forms (`rustup toolchain install <pin> --profile minimal --component rustfmt --component clippy --no-self-update`, or the `msrv` job's form), inside a block `run: |`, never a one-line `run:` and never after `;`, `&&` or `||`.

  The reviewer's six shapes are planted failures, each **refused**. The non-vacuity guards count jobs and installs as the canonical reader finds them.
- **M39 — a test reaches a prikk capability only through one helper** (Z′-a; replaces the heuristic scanner).
  - One module per test crate (or one shared test-support module) holds every capability probe: `prikk_where`, `real_prikk_at_least_057`, `reports_block_seals`, `has_uncommit` and the version probes. It returns the binary or a world, and **prints the guarded line itself** when it returns none.
  - The workspace check fails on any call of a probe name outside those modules, and on any helper there that can return none without printing.
  - Probe names are found by their definition in those modules, never by a hand-kept list.
  - The reviewer's nine shapes become planted failures of the new rule where they still compile.
- **M40 — small points and the bubblewrap guard** (Z′-b, Z′-c, decision 2).
  - **`scrub`:** it filters the store's `is_line_or_control` set plus the format characters (Cf, as `yaml::is_bidi_or_format` names them) before it measures a piece. It chooses the line to show after flattening. A test for each of the three cases.
  - **`user_namespace_violations`** checks each job that runs `cargo test`, honouring `if:`.
  - **The bubblewrap lines: not yet in the guard.** The architect read CI run 43606787565 (`2e0125c`), the first run with the sysctl step:
    - the step ran (`kernel.apparmor_restrict_unprivileged_userns = 0`), and **the PID-namespace tests ran** in both test steps;
    - but bubblewrap still **cannot confine**: 27 skip lines (17 *running unconfined*, 6 plain, 4 *the confined policy*);
    - the line does not say why.

    So `probe_bwrap`'s skip line carries bubblewrap's own reason, the first line of its stderr (scrubbed, at most 200 characters). The next CI run then shows the cause. Name it in the request, and whether a further runner step (for example Ubuntu 24.04's `bwrap-userns-restrict` AppArmor profile) is needed and safe. The guard joins once a run shows the lines gone.
  - **The serve refusal test** runs everywhere through an injected *cannot confine* answer, so it never depends on the runner.

## Corrections from the review of 2026-11-17 (binding; **before 0.3.0**)

M38 – M40 are **Conditionally Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-corrections-6-review-result.md`), which
also states these gates' threat model: **accidents, not deliberate evasion**. Hand back M41 – M42 as one request,
`010-maintenance-2026-11-corrections-7-review-request.md`.

- **M41 — the guarded-skip rule, closed for honest edits** (E-a, E-b).
  - The with-prikk run in `ci.yml` and `release.yml` also fails on `skipping: prikk not on PATH`, since prikk is always on `PATH` there.
  - `real_prikk` moves into each `prikk_probes.rs`, as the entry `prikk_first`, and its callers use it.
  - Entries return only `Option<PathBuf>` or `Option<` a world type defined in that test file `>`. No `bool` or other answer is allowed.
  - An entry's tail must be exactly `Some(<binding>)`.
- **M42 — small points** (E-c, E-d; decision 1).
  - `pin-check` refuses any `cargo +X` or `rustc +X` outside the `msrv` job, and any `+X` there other than the MSRV.
  - `user_namespace_violations`:
    - compares the whole `if:` value, folded lines included;
    - refuses a lift with `continue-on-error`;
    - sees `cargo +<pin> test` as a test.
  - The serve proof asserts, where bwrap fails, that `sandbox()` refuses and carries bubblewrap's reason.
  - Fetch's parity test uses a constant list of the 12 direction characters, so the dev-dependency on the signer goes.
  - The doc comments of `is_direction_or_format` and `is_format_character` say why the two sets differ (ZWNJ and ZWJ in knowledge text).
- **M43 — first: the sandboxes take their layout from the host** (IS-19; read by the architect from CI run 43985682946, `bwrap: execvp /usr/bin/true: No such file or directory`).
  - **One function** builds the root layout for every bubblewrap use: the probe, prikk's sandbox and curl's vector. For each of `/bin`, `/sbin`, `/lib`, `/lib64` and `/lib32`, the host's own entry is read: a symlink is recreated with **its own target**, a real directory is bound read-only, and an absent one is left out. Nothing assumes Arch's or Debian's layout.
  - **Tests:**
    - the layout for a planted Arch-style and a planted Debian-style root;
    - CI's confined tests running on Ubuntu, with no bubblewrap skip line. The bubblewrap lines then join the guard: `skipping: bubblewrap cannot confine` and `skipping the confined policy`.
  - **The release workflow runs the built image once before it publishes:** `docker run` with the user-namespace setting the docs give, and a command that confines prikk, for example `wiki create` on a scratch volume, or a probe subcommand. It fails if the image cannot confine.
  - **`docs/` and the image's README** say what a host needs for confinement, measured in that run.
  - **For 0.2.1** (the owner's decision): the same change applies on `release/0.2`. Say whether it cherry-picks clean.

## Corrections from the review of 2026-11-17, second round (binding; **before 0.3.0**)

M41 – M43 are **Conditionally Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-corrections-7-review-result.md`).
M43's layout holds on Debian bookworm, Ubuntu 24.04, Fedora, Alpine and absolute-link roots. Hand back M44 – M46 as one
request, `010-maintenance-2026-11-corrections-8-review-request.md`, **except M44's first point, which comes first, on its
own commit, and is pushed alone by the architect** (main's CI is red, run 44065172543).

- **M44 — first: main green on Ubuntu; then a missing bubblewrap is a guarded skip, never a silent one** (G-0, G-a, G-b).
  - **First (G-0):**
    - The stand-ins in `real_vector.rs:216` and `standin.rs:371` read `/proc/self/limits` with shell builtins only, not
      `awk`. On Ubuntu `awk` is a link through `/etc/alternatives`, and no sandbox mounts `/etc`.
    - The with-prikk test step in `ci.yml` and `release.yml` runs `cargo test` with `--no-fail-fast`, so one red never
      hides the rest of the workspace. floor-check holds it.
    - Say whether a production bind (prikk's binary, curl's) can be a link through `/etc`. If it can, bind the resolved
      file, with a test.
  - The probe's spawn error says `bubblewrap cannot confine a process here (`bwrap` could not run: …)`, so every skip line
    for it matches the guard's `bubblewrap cannot confine` fragment. A planted test shows a missing binary's line is guarded.
  - The real-probe test in `sandbox/tests.rs` skips with that guarded line when bwrap cannot be spawned. It fails only on
    bubblewrap's own `execvp … No such file or directory` (the loader not found).
- **M45 — prikk's sandbox and the probe are tied to `root_layout`** (G-c). A parity test like the vector's for
  `BwrapConfig::command`, and one for the probe through the stand-in bwrap harness. Reverting either call site to a fixed
  list fails a test on any host.
- **M46 — what an operator reads** (G-d, G-e; decisions 1, 2).
  - **SECURITY.md** says what the three container settings take away (docker's seccomp filter, its AppArmor profile, the
    `/proc` masks), and that bubblewrap's sandbox around prikk and curl is then the confinement inside the container. It says
    the docker names are the ones the release workflow runs with; the architect's rehearsal measures them before a candidate.
  - **The release notes'** runtime-prerequisites line points to *What a host needs for confinement*. The image carries an
    `org.opencontainers.image.documentation` label with that URL.
  - **Small points:**
    - `vector.rs:7` names all five entries;
    - the two module docs (`guarded_skips.rs:30-31`, the signer's `prikk_probes.rs:5-6`) name the guard as it is;
    - the with-prikk step's name says what the guard holds, not *none may skip*;
    - `config.rs:158`'s advice for a refusal that is bubblewrap's `execvp … No such file or directory` names the host's
      loader and libraries (see SECURITY.md), not user namespaces.

## Carried into 0.3.0's readiness (2026-11-17; binding, reviewed with the readiness package)

M44 – M46 are **Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-corrections-8-review-result.md`), and this
package's correction rounds end, **except M48, which comes first** (main's CI is red, run 44077152844). M48 goes on its own commit
with a short request, `010-maintenance-2026-11-corrections-9-review-request.md`; the architect checks it and pushes it
alone. The rest goes into 0.3.0's readiness, with no separate request.

- **M48 — first: a ceiling hit in bubblewrap's own loader is a ceiling hit** (J-0).
  - `died_of_ceiling` reads glibc's `failed to map segment from shared object` (exit 127, under a ceiling) as the loader
    failing for memory, as it already does *cannot map*. On Debian and Ubuntu, bwrap's `libpcre2-8` is then what fails to
    load.
  - A unit test uses CI's exact line: `bwrap: error while loading shared libraries: libpcre2-8.so.0: failed to map segment
    from shared object`. With no ceiling set, the same line stays a prerequisite.
  - Say whether another loader sentence under a ceiling can still fall through to the `bwrap:` rule. If one can, make the
    rule *a ceiling was set and the loader (exit 127) failed* rather than a list of phrases. Name the cost of doing so.

- **M47 — small points and the container paragraph** (J-a – J-f; decisions 4, 5).
  - **The confined link test's comment** says the failure it really gives (`execvp …`), or the test plants the link
    inside a tree bound before it, so that it shows the production shape.
  - **SECURITY.md:**
    - The section becomes a heading, `### What a host needs for confinement`. The release-notes link, the image label and
      `config.rs`'s advice carry its anchor.
    - The container paragraph says that `seccomp=unconfined` opens the whole system-call surface to the server.
    - It names what can be added back, as measured by the architect's rehearsal: `--cap-drop ALL`,
      `--security-opt no-new-privileges`, `--read-only`. If they work, the release step runs with them too, so what is
      documented is what is tested.
    - The *operator who cannot accept that* sentence is rewritten, and the note to maintainers is dropped.
    - Podman's settings get `apparmor=unconfined`, or say they were measured on a host without AppArmor.
  - **The start refusal** says *bubblewrap cannot confine* once.
  - **The Dockerfile's** `ARG DOCUMENTATION_URL` and `LABEL` move after the package layer.
  - **The shimmed run** is `--no-fail-fast` too, and floor-check holds it.
  - **The vector's `bwrap_command` doc** says its paths are absolute and resolved.

## Readiness: M49 (2026-11-17; binding, before 0.3.0)

M47 is **Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-corrections-10-review-result.md`). What only a
measurement settles remains:

- **M49 — measure the container's add-backs, then run what is documented.**
  - **Measure first under podman,** and say what each addition did: `--cap-drop ALL`, `--security-opt no-new-privileges`
    and `--read-only`, with `--tmpfs /tmp` for the scratch secret.
  - **Add them to the release step's `docker run`.** The architect's rehearsal then measures docker's.
  - **Whichever works** is named in SECURITY.md's container paragraph as what an operator adds, and stays in the step.
    **Whichever fails** is dropped from both, with bubblewrap's reason recorded.
  - **SECURITY.md:** the paragraph *A server started without the means to sign still serves* gets its own heading,
    `### When the server cannot sign`, in place.

## M49 reviewed (2026-11-17)

M49 is **Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-corrections-11-review-result.md`). The release
rehearsal, run 44103325108, ran both images confined under docker on Debian 12 (amd64 and arm64), with every option
SECURITY.md names. One sentence remains, at the next touch of SECURITY.md (before 0.3.0):

- *What an operator adds back* should say that docker's run **was measured**: in that rehearsal, on Debian 12, amd64
  and arm64. The Debian 13 caveat then applies to the podman measurement only.

## prikk 0.58.0 (2026-11-18; binding, **before 0.3.0**)

prikk 0.58.0 was released on 2026-11-18. It ships our asks 3, 4 and 5 (`.git-exclude/upstream/prikk/receive/2026-11-18-prikk-0-58-0-released-your-asks-3-4-5-shipped.md`).
The architect ran the whole workspace on the 0.3.0 candidate (`3122e38`) against the published asset (sha256
`d2e2c389…`, the binary) and against a local build, with the same result on both: **3,082 passed, 23 failed**, all in
recovery (`inklkunn-core/tests/recovery.rs`, `inklkunn-signer/tests/recover.rs`, `inklkunn`'s `admin::tests`). Logs
are at the architect's; the causes are the three changes prikk made at our request. **One is a defect of 0.3.0
against the current prikk** (M50). The rest are tests that pin 0.57.0's behaviour (M51, M52). By the plan's rule, a
defect found during readiness is fixed in 0.3.0. **The cut waits for this package.** The version stays 0.3.0, and
the CHANGELOG heading stays as it is.

- **M50 — recovery cannot clear a stale lock on 0.58.0 (the defect).**
  - 0.58.0's `unlock --lock <path> --yes` refuses a lock whose holder's liveness is *unknown*: an empty lock, and a
    lock written by an older prikk, which recorded no start time. The second is every lock left before an operator
    upgrades prikk.
  - Recovery then stops at `clear-locks`. The wiki stays flagged, and the server's start says so: *recovery stopped at
    clear-locks: the lock was not cleared: prikk refused: precondition not met: …*. It fails closed, but the way out
    is a manual `prikk unlock --force`.
  - **Clear with `--force`, on the lease record's word,** which is already the only thing that decides (PL-8). prikk
    agrees: *"Your fail-closed handling is right, with `--force` on your own lease's word."*
  - **Every other guard stays:**
    - the lock is still held;
    - it is of a kind an acceptance leaves;
    - it is inside the wiki's own `.prikk`;
    - a foreign process in the repository stops every step.
  - **Measure `--force` on 0.54.0 (the floor), 0.55.0, 0.57.0 and 0.58.0** before relying on it. 0.55.0's help reads
    `[--yes|--force]`, so the two may be exclusive there. One rule across the range is preferred; if the range needs
    two, the rule is chosen by version and the choice is recorded.
  - Tests:
    - an empty lock and a lock in the older format are both cleared on 0.58.0;
    - the existing lock tests pass on every prikk in the range.
- **M51 — the cleanup-pending state on 0.58.0** (ask 4).
  - `status --format json` now exits 0 in that state, listing the queue, with `queue.already_sealed` =
    `{block_id, route}`. `doctor`'s way-out heading is new.
  - **Recovery's decision must be the same on 0.57.0 and 0.58.0:** doctor's cleanup-pending error, with the queue equal
    to the tip block's patches (PK-44).
  - Find why `a_pending_cleanup_is_not_finished_unless_doctor_names_exactly_that_and_the_block_is_the_acts` sees
    *another error beside it* on 0.58.0, and whether any product code depends on 0.57.0's wording or on its exit 1.
  - **Where 0.58.0 states `already_sealed`, it must agree** with the block that recovery found: the same `block_id`.
    If it disagrees, that is a stop, not a step. Read nothing else from it.
  - Assert the fixtures' preconditions per version: ≤ 0.57.0 refuses, ≥ 0.58.0 exits 0 with `already_sealed`.
- **M52 — the debris notice is `info` on 0.58.0** (ask 5).
  - `PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS` keeps its id. `is_metadata_debris` matches `Warning` only.
  - **Recognize it at either severity,** so that the plan's note and every decision read the same on both versions.
  - The tests assert per version.
- **M53 — `PRIKK-VERIFY-REF-PUBLICATION-IN-FLIGHT`** (`info`, exit 0: a publisher is still running).
  - Show that nothing in inklkunn treats it as a failure or acts on it. A parse-level test is enough.
  - prikk's residual (a `verify` during a running `sync seal` can fail `local-tag-trust`) does not apply if inklkunn
    never runs `sync seal`; say whether it does.
- **M54 — CI and the release.**
  - `PRIKK_TEST_VERSION` becomes **0.58.0** in `ci.yml` and `release.yml`, with sha256 (x86_64 tarball)
    `0462b9a590d0b945bb6266ce09983055768cb564415837bdb8ed462b5aa10dfe`. Check it yourself against prikk's published
    `.sha256`.
  - The floor stays 0.54.0. Update `EXPECTED_SKIPS` if it moves.
  - 0.57.0 stays in the architect's gates.
- **M55 — the record.**
  - The ledger: PK-44, PK-45 and PK-46 as shipped in 0.58.0; a new entry for the in-flight id and prikk's residual.
  - `docs/RECOVERY.md`, wherever it describes `unlock`'s behaviour by version.
  - One CHANGELOG entry under `## [0.3.0]` (entries, not the lead). The lead's runtime line stays *prikk 0.54.0 or
    later*, and it then holds for 0.58.0.

Hand back as `010-maintenance-2026-11-prikk-0-58-0-review-request.md`, with the whole workspace's numbers on 0.55.0
first, shimmed off, on 0.57.0 and on 0.58.0. **No letter to prikk now:** the release asks nothing of us. An
acknowledgement goes with the next letter.

## prikk 0.58.0 reviewed (2026-11-19)

M50 – M55 are **Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-prikk-0-58-0-review-result.md`), and
IS-20 is fixed. Every decision request is confirmed as the dev team chose:
- `--force` for every holder, on the lease's word;
- the witness errors, not a new named stop;
- the invented fixture text, labelled;
- the `info` ids left unhandled.

The handoff's bullet asking for an empty lock to be cleared was wrong, and the PK-45 rule stands. **Nothing is asked
for 0.3.0.** The architect runs CI and the rehearsal on the pushed tip, and brings the cut to the owner. Two small
points are recorded for 0.4.0 in the review result:
- `report_outcome` and a `refusal-v1` on a non-zero exit;
- a doctor line with an unknown severity word.

## 0.4.0's R-0: four small items (2026-11-19; binding)

0.4.0's plan is authorized (`docs/releases/0.4.0-plan.md`, the owner, 2026-11-19). Its P-3 runs four items recorded
for 0.4.0, now, before RFC 006 is accepted. **None of them adds a feature.** Each is reviewed as a correction is.

- **M56 — *Why is this here?* lists the sources attached in each change** (RFC 005 D-8 in full; recorded at the 0.3.0
  readiness review).
  - For each of a paragraph's two changes (the one that last changed it, and the one that first wrote it), list the
    source files that change added under `knowledge/`.
  - Each source is shown as its reference, as **text, never a link to the outside** (C-17a; threat model v0.3), with
    a link to its own source page in inklkunn.
  - **A change that attached none says nothing,** not *no source was given*.
  - *The proposal's Sources field* stays as it is: that section shows the proposal's own text, and is hidden when it
    is empty.
  - In both languages, the same in the API's provenance member, and in OpenAPI.
  - Tests:
    - a change that attaches two sources lists both;
    - a later change that touches the paragraph and attaches none lists none for itself;
    - a reference that holds markup or a bidirectional control is shown as text, or refused as at acceptance;
    - a restricted wiki answers as an absent wiki does (RC-5's test extended).
- **M57 — the signer reads a `refusal-v1` on a non-zero exit as prikk's refusal.**
  - `report_outcome` (`crates/inklkunn-signer/src/writes.rs`, used by `verify`, `worktree-status` and `status`) takes
    any stdout that begins with `{` as the report.
  - Check `schema_version` first: `refusal-v1` takes the refusal path, as the read driver's does (`driver.rs`), and its
    `message` is preferred over stderr.
  - Tests: a stand-in prints a `refusal-v1` document with exit 1 for each of the three verbs, and the answer is
    `Refused` naming its message, never `Damaged`.
- **M58 — a doctor line with an unknown severity is refused.**
  - In `parse_doctor_output` (`crates/inklkunn-signer/src/recover/text.rs`), a line of the shape `<word> [PRIKK-…]: …`
    whose word is not `error`, `warning` or `info` is now silently skipped.
  - Make it *unreadable `doctor` output*, naming the word.
  - Tests:
    - `critical [PRIKK-X]: …` is refused;
    - the three known words still parse;
    - real doctor text from 0.55.0, 0.57.0 and 0.58.0 still parses;
    - a line that is not of that shape is still not a finding.
- **M59 — the joined image tag is attested.** `gh attestation verify oci://ghcr.io/prikk-vcs/inklkunn:0.3.0` answers 404
  today, because only `0.3.0-amd64` and `0.3.0-arm64` are attested.
  - In `release.yml`'s `manifest` job, attest the manifest list's digest after the join, with `push-to-registry`. The
    job needs `id-token: write` and `attestations: write`.
  - **Run it in rehearsal too,** against the throwaway package's list (`inklkunn-rehearsal:rehearsal`), as the tarball's
    rehearsal attestation is labelled. Then the first tag run is not the step's first run. Rehearsal attestations may
    only name the rehearsal package.
  - `pin-check` keeps holding the shape: no step in rehearsal names the real image.
  - `docs/RELEASING.md`'s *Verifying a release* names the plain tag beside `-amd64`.
  - The architect's rehearsal on the result is the test.

Hand back as `010-maintenance-2026-11-r0-review-request.md`, with the whole workspace's numbers on 0.55.0 first,
shimmed off, on 0.57.0 and on 0.58.0. One CHANGELOG entry goes under `## [Unreleased]`.

## M60 — the Japanese catalog signed off (2026-11-19; binding, with R-0)

The owner signed off the Japanese catalog (DR-7), all 1,315 messages as of 0.3.0, and asked the architect for a final
check. That check is `.git-exclude/reviewed/ja-catalog-final-check-result.md`. **M60 applies it, and records the
sign-off, in one commit:**
- **The corrections:**
  - §1 (errors);
  - §2 (one rendering per meaning), with the new rows in `docs/glossary.md` §1 so that 0.4.0 takes them from there;
  - §3 (typography rules);
  - §4 (the adopted texts).

  For a rule, find every place by grep, and list the keys changed in the request. **`docs/glossary.md` §2's
  Japanese column changes with `ja.rs`**, because the test holds them equal.
- **The sign-off record:**
  - `JA_DEF.review` becomes `Review::Reviewed { by: "the owner, 2026-11-19" }`;
  - `ja.rs`'s module text, the glossary's status line and §4, the accessibility statement and the about page say so,
    with the one sentence of §6 about later messages;
  - from then on `Accept-Language: ja` selects Japanese. Test it, and test that a preview language still never is.
- **Tests that hold the rules:**
  - no ` さん` after a person placeholder;
  - no full-width colon;
  - a placeholder next to Japanese text is spaced, except inside 「」;
  - the §2 terms: for example, no 異議を唱え, no 争われ, no リビジョン, no 運用している人;
  - each added to the catalog tests, with a mutation.

Hand back with R-0, in `010-maintenance-2026-11-r0-review-request.md`.

## R-0 and M60 reviewed: three corrections (2026-11-21; binding)

M56 – M60 are **Conditionally Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-r0-review-result.md`), and
pushed. Every decision request is answered there. The corrections are one small round, and G-T1 may start beside it:
- **C-3, first, pushed alone when approved.** The kill matrix's *inside* rows tolerate 0.58.0's form of the state that
  0.57.0's `status` refused: prikk's `status` and `doctor` disagree, recovery fails closed, nothing is written, the
  wiki stays flagged, and the repository is kept for study.
  - Then soak the *inside prikk seal* rows on 0.58.0 until one lands there, and put that repository's `status`,
    `doctor` and `verify` output in the request.
  - Add a RECOVERY.md paragraph for the state.
- **C-1.** The accessibility sentence names *the owner of the inklkunn project* (inklkunn プロジェクトのオーナー), with a
  glossary row, in both languages as the result gives them.
- **C-2.** 機械 → 自動化ツール in `changes.machine_assisted*`, and 機械 joins the retired renderings.

Hand back as `010-maintenance-2026-11-r0-corrections-review-request.md`.

## R-0's corrections approved; M61 (2026-11-21; binding, before 0.4.0's candidate)

C-1 – C-3 are **Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-r0-corrections-review-result.md`). C-3 is
pushed alone first, then the rest. The soak found a deterministic state that recovery stops on today, on both prikk
versions, and that no operator can finish by hand: a `seal` killed after it published, before the ref log was written.
`doctor` names one `POINTER-LEADS-LOG` whose way out, `ref complete`, signs with the wiki's key. **M61, beside G-T1:**
- recovery plans K19's `complete-publication` for **the default view** when the leading block is the interrupted act's
  own block, under K19's witnesses (and on 0.58.0, `already_sealed` names that block);
- then the cleanup, as today;
- everything else stays a stop, and M51's witness error keeps only the true contradictions;
- the kill matrix's rows in that state recover fully, with a deterministic row added;
- RECOVERY.md and PK-49 follow.

The details and the tests are in the review result. Hand back as `010-maintenance-2026-11-m61-review-request.md`. A
longer kill-matrix soak with every failing log kept is part of 0.4.0's readiness (R-5), after M61.

## M61 reviewed: two corrections (2026-11-21; binding, beside G-T1)

M61 is **Conditionally Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-m61-review-result.md`) and pushed.
The step's name `complete-ref-publication` is accepted. *K19's `complete-publication`* above was the architect's slip:
K19's step is `complete-view-creation`, and `complete-publication` is P15's.
- **C-1.** The no-error-at-all witness error reads *… while prikk doctor names no error at all*, in `recovery/cleanup.rs`,
  C-3's helper and RECOVERY.md.
- **C-2.** The act's own view, not only *the default view*: the line above was too narrow, because a proposal may be
  accepted into another view.
  - Drop the default-view condition. The lead must still be the act's view.
  - Remove the clause from the stop's sentence and from RECOVERY.md.
  - Tests: a full recovery for an acceptance into a non-default view on a real prikk; the stop for a lead on another
    view; the mutation *the act's view not compared*.

Hand back as `010-maintenance-2026-11-m61-corrections-review-request.md`.

## M61's corrections approved; M62 (2026-11-21; beside G-T1, before readiness)

C-1 and C-2 are **Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-m61-corrections-review-result.md`) and
pushed. **M62:** widen the core integration world's acceptor to another view, then run `wiki recover` end to end on a
real prikk for a seal killed before its ref log on `heads/other`, and for P15's state there. Assert:
- `verify` green;
- one new block on that view, `heads/main` unchanged;
- the worktree as it was before the acceptance;
- the act ended and the flag cleared;
- a write afterwards on both views.

Fix any defect it finds in M62, and close the ledger's v1.11 parenthesis. The details are in the review result. Hand
back as `010-maintenance-2026-11-m62-review-request.md`.

## M62 reviewed: one correction (2026-11-22; binding, beside G-T1)

M62 is **Conditionally Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-m62-review-result.md`) and pushed. The
defect it found is IS-21 (Low; fixed).
- **The worktree.** *The worktree as it was before the acceptance* above was wrong: an acceptance switches the worktree
  to its own view. The invariant is *what an uninterrupted acceptance leaves*, as the tests now assert.
- **C-1.** `restore_worktree` refuses, changing nothing, when the worktree's `reference` is not the view the step names,
  and the refusal names both. Tests: a real-prikk signer test with a mismatched view, and the mutation of removing the
  check. RECOVERY.md gets one sentence.

Hand back as `010-maintenance-2026-11-m62-corrections-review-request.md`.

## M62's correction approved (2026-11-22)

C-1 is **Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-m62-corrections-review-result.md`) and pushed. M50 –
M62 are done. Still owed at 0.4.0's readiness (R-5): the longer kill-matrix soak, with every failing log kept. PK-49's
question goes into the next prikk letter.

## For the prikk 0.59.0 re-baseline (recorded 2026-11-25, from prikk's reply; not assigned yet)

When prikk 0.59.0 is released, the re-baseline (RFC 010) must cover these, besides the usual run:
- **`doctor`'s recommendation for a pointer that leads its log changes** (PK-49): it names `seal --allow-no-audit` first,
  then `ref complete <ref>`. **Both need the maintainer key** (prikk's correction of 2026-11-25; their reply had said
  `ref complete` needs none). 0.59.0 prints, on `verify`, `doctor` and a writer's refusal alike:
  *run `prikk seal --allow-no-audit`: it finishes the publication and the queue, and needs a maintainer key adopted
  here; `prikk ref complete heads/main` would finish the publication alone, needs the same key, and leaves the `seal`
  still due*. `status --format json`'s `route` is unchanged.
  - `Diagnostic::lead_ref` matches 0.55.0's words exactly, so on 0.59.0 both M61's seal lead and K19's view creation may
    stop as `doctor-trouble`, which fails closed.
  - Read the new wording, keep the old one for the floor, and decide with the architect whether M61's plan becomes
    `seal` alone, as prikk says it may.
  - The kill matrix's `LEAD` rows and K19's tests on 0.59.0 show it.
- **prikk's 0.59.0 design rounds** (JSON consumers read; trust) send drafts before building. The architect answers them.


## 0.5.0's R-0: M63, the crates made publishable (2026-11-25; binding)

0.5.0's plan is authorized (`docs/releases/0.5.0-plan.md`, the owner, 2026-11-25). Its P-4 runs this now, before RFC
007 is accepted. **It adds no feature**, and it is reviewed as a correction is.

**What the architect found** (a dry run of `cargo publish --workspace` on the `0.4.0` tag):
- **The blocker:** `inklkunn-prikk`, `inklkunn-auth`, `inklkunn-fetch` and `inklkunn-signer` list themselves as
  dev-dependencies with `version = "0.4.0"`, and `inklkunn-signer` lists `inklkunn-core` the same way, which itself
  depends on the signer. Cargo keeps a dev-dependency that has a version in the published manifest, so the first of
  these cannot be published (`no matching package named inklkunn-prikk`).
- **With only those five `version` keys removed, all nine crates package and verify.** The architect did not commit
  that edit.
- **No crate carries the licence's text.** Apache-2.0 §4(a) asks a redistributor to give it.

**M63 — the crates can be published, and a rehearsal proves it.**
- **(a)** Remove `version` from the five dev-dependencies above, so that cargo strips them when it packages.
  - Keep `cargo deny check` green. If its wildcard rule refuses a path dev-dependency without a version, **say so in
    the request**, with the narrowest change to `deny.toml` that allows exactly that. Do not loosen the rule for
    normal dependencies.
  - RELEASING.md's line about the version on every path dependency says which dependencies are the exception, and why.
- **(b)** Each of the nine published crates carries the workspace's `LICENSE`, byte for byte. Use a copy or a symlink:
  cargo packages a symlink's content.
  - **Test:** a packaged crate contains `LICENSE` equal to the root's, for each of the nine. This is a `floor-check`
    test over `cargo package --list`, or your better way.
- **(c) `release.yml`:**
  - **The rehearsal runs `cargo publish --workspace --dry-run --locked`** (package and verify, no upload), so a crate
    that cannot be published fails the rehearsal, before any tag.
  - **The tag run publishes with `cargo publish --workspace --locked`** (cargo orders the crates itself), instead of
    the hand-kept list, unless you find a reason to keep the list. If you keep it, a test must hold it equal to the
    dependency order.
  - Without the token, the tag run still skips with its notice.
  - `pin-check` keeps holding the shape: a rehearsal uploads nothing.
- **(d)** `docs/RELEASING.md`'s crates paragraph says that the rehearsal packages and verifies every crate, and that
  publishing needs the owner's `CARGO_REGISTRY_TOKEN` secret (0.5.0's P-4).
- **Not in M63:**
  - a README per crate;
  - keywords and categories;
  - publishing anything.

  0.5.0's cut publishes.

**The prikk 0.59.0 re-baseline** (the section above) **is assigned too, if prikk 0.59.0 is released during 0.5.0's
cycle.** It is a request of its own, when it comes.

Hand back as `010-maintenance-2026-11-m63-review-request.md`, with the whole workspace's numbers on 0.55.0 first,
shimmed off, on 0.57.0 and on 0.58.0, and the output of `cargo publish --workspace --dry-run --locked` on your tree.
One CHANGELOG entry goes under `## [Unreleased]`.

## M63 reviewed (2026-11-26)

**M63: Approved** (`.git-exclude/reviewed/010-maintenance-2026-11-m63-review-result.md`), and pushed. The crates package
and verify, and the rehearsal now proves it. Publishing waits for 0.5.0's cut and the owner's `CARGO_REGISTRY_TOKEN`
secret. The two load-dependent tests seen in its gates are assigned with I-T1's corrections (X-10, handoff 007).

## B-1: `release.yml` does not load (2026-11-26; binding, first and alone)

M63's new step name, `Every crate packages and verifies (a dry run: nothing is uploaded; …)`, is an unquoted YAML value
containing `: `. GitHub cannot read the workflow on `main` since `3b67fc0` (push run `45721720894`, no job), so no
rehearsal or release can start.
- **Quote or reword the name.**
- **Give `pin-check` a rule for the class:** in every workflow file, a single-line `key: value` whose value is not
  quoted contains no `: ` and does not begin with a character YAML treats as special. Planted cases: this exact line
  is refused, its quoted form passes, and a block scalar (`run: |`) is not judged.

Hand back as `010-maintenance-2026-11-m63-corrections-review-request.md`. The architect pushes it and runs the
rehearsal on `main`. **From now on, the architect rehearses every change to `release.yml` before approving it.**

## B-1 reviewed (2026-11-26)

**B-1: Approved on a rehearsal run** (`.git-exclude/reviewed/010-maintenance-2026-11-m63-corrections-review-result.md`).
Its changes, alone on `origin/main`, were rehearsed on a temporary branch: run 45750463743, every job green, with M63's
publish dry run passing on CI. The branch was deleted. **`3c161f7` is pushed with I-T2 – I-T3's corrections**, on which
it sits. Until then `main`'s `release.yml` stays unreadable, and no release is due.

## Recorded for the next cycle: Trusted Publishing (2026-11-27; not assigned yet)

The owner publishes 0.5.0's nine crates by hand, once, and then configures **Trusted Publishing** on crates.io. The
release workflow then follows it:
- the crates job takes a short-lived token through crates.io's OpenID Connect exchange, with `id-token: write` on that
  job only, instead of the `CARGO_REGISTRY_TOKEN` secret;
- the notice for a missing token becomes one for a missing trust;
- `pin-check` holds the shape;
- the rehearsal still uploads nothing.

It is assigned with the 0.6.0 plan, once the owner says Trusted Publishing is set up.

## 0.6.0's R-0: M64 – M68 (2026-11-28; binding)

0.6.0's plan is authorized (`docs/releases/0.6.0-plan.md`, the owner, 2026-11-28). Its P-5 runs these now, while RFCs
011 and 012 are written. Each is reviewed as a correction is, and **none touches the read path's rules or the schema's
version.**

- **M64 — planeter 0.9.0's re-baseline** (released 2026-11-24; the last re-baseline was 0.8.0, ledger v1.12).
  - Read its notes, and test nothing inklkunn depends on unless the notes call for it.
  - Write the ledger's PL rows as 0.8.0's were, including anything that bears on RFC 008, OQ-4, or the trust and key
    behaviour (PL-16).
  - The ledger goes to **v1.16** (v1.15 is the architect's fold of prikk 0.59.0, 2026-11-28). No inklkunn code changes
    unless a row says one must, and then say it in the request.
- **M65 — the five 0.5.0 terms marked as ruled.** In `docs/glossary.md`, the rows for バンドル, チェックサム, インポート元,
  Wiki 間リンクの対応表 and 接頭辞 move from *Drafted* to *ruled by the owner, 2026-11-27*, as earlier rulings are written.
  Whatever test reads the glossary still passes, and no message changes.
- **M66 — the proposal windows' indexes (W-9), with no schema change.**
  - Create the two indexes the windows need (`(wiki_id, submitted_at, id)` and `(wiki_id, closed_at, id)`, or what the
    queries' `ORDER BY` needs) **when the store is opened**, with `CREATE INDEX IF NOT EXISTS`, **without changing
    `SCHEMA_VERSION`** (19).
  - **Tests:**
    - `EXPLAIN QUERY PLAN` of each window uses its index;
    - a store a 0.5.0 binary made is opened, gets the indexes, and is then opened again by the 0.5.0 release binary
      (`~/.pgtmp`-style asset, or the upgrade test's), which reads it;
    - the schema test still holds version 19.
- **M67 — the import notice on an imported page's own view.** An imported page says it is imported where the page is
  read: the same notice as on its history (*Imported from {origin} on {date}*, the checksums' state, the licence
  declared by the admin when it was).
  - It is read from the history the view already has, with no new read of a block's text. If it needs more, say so
    before it is code.
  - A page with no imported change shows nothing.
  - **Tests:** an imported page shows the notice in both languages, a page edited after the import still does, and a
    wiki that was not imported shows none.
  - New messages are listed for the owner, if any (reuse the existing ones where they fit).
- **M68 — Trusted Publishing in `release.yml`, only once the owner says crates.io is set up.** The crates job exchanges
  GitHub's OIDC token for a short-lived crates.io token (with `id-token: write` on that job only) instead of reading
  `CARGO_REGISTRY_TOKEN`. The skip notice becomes one for a missing trust, `pin-check` holds the shape, and a rehearsal
  uploads nothing. **Until the owner's word, do not touch it;** the architect will name it.
- **prikk 0.59.0's re-baseline** (the section *For the prikk 0.59.0 re-baseline* above) **is assigned too, if prikk
  0.59.0 is released in 0.6.0's cycle**, as a request of its own.

Hand back M64 – M67 as `010-maintenance-2026-11-m64-m67-review-request.md`, with the gates. (The architect rehearses
any change to `release.yml`.) One CHANGELOG entry each goes under `## [Unreleased]`.

## M69: prikk 0.59.0's re-baseline (2026-11-28; binding)

**prikk 0.59.0 was released on 2026-11-28** (ledger PK-51; prikk's release letter
`.git-exclude/upstream/prikk/receive/2026-11-28-prikk-0-59-0-released-what-changed-in-what-you-parse.md`). The release
asset is at `~/.pgtmp/rel-0.59.0/x/prikk`; the x86_64 tarball's SHA-256 is
`a5c8a34aaf246c18127e5d383bc8f5717b1ee4cf115b3c59b633721f739be153`.

**What the architect measured:** `main` at `a497acc` with 0.59.0 first on `PATH` gives **4,377 passed, 18 failed**, in
three families:
- **the interrupted seal** (about 14 tests: `a_seal_killed_before_its_ref_log_*`, `a_seals_ref_log_is_completed_only_*`,
  `a_seal_lead_that_status_reads_is_decided_as_where_it_refuses`, `a_rotation_refuses_while_a_seals_ref_log_is_unwritten_and_names_recover`,
  `completing_a_seals_ref_log_is_bound_to_the_lease_*`, `a_completion_that_left_the_seals_publication_unfinished_is_not_called_done`);
- **the format marker** (`a_marker_prikk_0_57_0_cannot_read_as_a_number_*`, `a_marker_that_is_not_a_number_flags_the_wiki_*` ×2,
  `a_status_that_refuses_with_the_integrity_error_is_the_state_on_every_prikk`);
- **the kill matrix** (`a_sigkill_at_each_step_of_an_acceptance_*`).

The full log is `~/.pgtmp/gates-logs/main-on-059.log`.

**What to do** (each with tests on 0.59.0, and the old texts kept for the floor, 0.54.0 – 0.58.0):
- **(a) The interrupted seal.** `Diagnostic::lead_ref` reads 0.59.0's recommendation too: *run `prikk seal --allow-no-audit`:
  … `prikk ref complete heads/main` would finish the publication alone …*, with the finding id unchanged.
  - **Recovery's plan stays M61's** (`ref complete` checked against `--plan-only` and the history, then the cleanup): it is
    the order that is verified step by step, and prikk confirmed both orders end at the same block. Read the new
    wording as naming the same state, and nothing else.
  - Say in the request whether `status --format json`'s `already_sealed` reading changes on 0.59.0.
- **(b) The format marker.** The classifier reads the new `integrity error: the format marker is lost …` prefix and the
  `precondition not met` form for a killed `init`, beside the old `i/o error … absent: FORMAT`.
  - Re-check every refusal that the marker tests assert, on 0.59.0, and **keep each fail-closed answer as it is**: a
    flagged wiki, and a stopped recovery.
  - `init` over a populated repository whose marker is lost now exits 1. Check that nothing of inklkunn relies on it
    exiting 0.
- **(c) The lock wait.** Every prikk call the signer makes under inklkunn's write lease sets
  **`PRIKK_LOCK_WAIT_SECONDS=0`** in its environment (the sandbox's allowlist names it).
  - The lease already serializes inklkunn's writers, so a held lock there is a dead or foreign holder, which recovery
    decides. Waiting would only delay that answer.
  - Older prikk ignore the variable.
  - The refusal classifier also accepts the two new suffixes, and the one waiting line on stderr, without misreading
    either.
- **(d) The texts the release letter lists:**
  - `verify`'s way-out heading for a removed key (*a publication's signing key is not adopted*): read by the finding id,
    never by the heading's words, wherever inklkunn reads it;
  - `key status`'s new detail line over a torn key file: tolerated;
  - `unlock`'s *gone* reading.
  - `.prikk/refs/tmp` and `doctor --remove-ref-candidates`: recovery that meets that finding stops (fail closed) and
    names prikk's command in its STOP words. Do not run it automatically.
- **(e) CI and the gates:**
  - `ci.yml` and `release.yml`'s test-only prikk becomes **0.59.0** (`PRIKK_TEST_VERSION`, with the checksum above), and
    the floor stays 0.54.0;
  - `pin-check` and `floor-check` follow;
  - the release notes' *runtime prikk … (0.59.0 tested)*.
- **(f) The kill matrix** on 0.59.0: a soak of **30 runs** of the inside-seal rows, logs kept, under the local-load
  rules (`../README.md`, *Local machine load*; the owner, 2026-11-28). It was 100 at 0.4.0's readiness.

Hand back as `010-maintenance-2026-11-m69-review-request.md`, with the whole workspace's numbers on 0.55.0 first,
shimmed off, on 0.57.0, on 0.58.0 **and on 0.59.0** (the architect's gates now run all five). **It comes before RFC 011
and 012's build.** The architect rehearses the workflows.

## Local machine load (2026-11-28; binding on every request from now)

The owner asked that the machine's heat be respected, as the budget is. **`../README.md`, *Local machine load*,
binds every task here:**
- a quarter of the cores at the lowest priority;
- one heavy run at a time;
- one reused target directory;
- three passes for a request's evidence, with five only for prikk-facing code. **M69 is a re-baseline, so it runs all
  five, one after another**;
- named mutations only;
- soaks of at most 30 runs.

**M64 – M67** need three passes: none of them touches prikk-facing code.

## The 0.6.0 build's N round (2026-11-29; binding, one request back before R-5)

The build at `c546aa77` is **Conditionally Approved** (`.git-exclude/reviewed/0.6.0-build-review-result.md`) and is on
`main`. These corrections are this handoff's share (N-1, N-2, N-17); N-3 – N-7 are in handoff 011's and N-8 – N-16 and N-18 in handoff 012's. The local-load rules (`../README.md`) apply: three passes, and five for N-2,
N-17 and N-18, which touch prikk-facing code or its tests.

- **N-1 — M67, the import notice on a page's own view, from the writes index.**
  - **Source:** no `touches_of` and no `show`. The page has an imported change when one of the writers of its path,
    following its renames back as `authorship_of` does, is a block whose message records an import (the provenance the
    history page reads), looked up in the log window held per tip.
  - **When the index cannot decide** (being built, `more`, opaque), the notice is omitted. That lasts only while the
    index settles, never for good.
  - **Tests:**
    - an imported page;
    - a page made after the import;
    - an imported page edited later;
    - an imported page renamed;
    - the index unsettled.
  - **State the cost per view.** Reuse `import.notice*`.
- **N-2 — M69:** 0.55 – 0.58's *i/o error … absent: FORMAT* classifies as a lost marker, from its measured sentence
  only.
- **N-17 — PK-93: read back what was adopted.** After `trust maintainer add` in `writes.rs`'s `trust_maintainer`, read
  `trust maintainer list` and refuse, as a damaged adoption, unless the id is listed with exactly the public key
  given. **Tests:** the read-back and a mismatched stand-in. Ledger PK-93's action names it.

## The N round reviewed; S-1, M70 and M71 (2026-11-30; binding, before R-5)

The N round is **Conditionally Approved** and on `main` (`f1f05d97`; `.git-exclude/reviewed/0.6.0-n-round-review-result.md`). This
handoff's share of what comes back:

- **S-1 — N-1: the page view asks, and never builds.**
  - **The rule:** a reader must not wait for an index build. The page view **asks the background build** (the reader's ask, which
    exists) and shows the import notice only once the index answers. Until then the notice is omitted, as it already is while
    unsettled.
  - **Also asked:** the background build is asked **at start-up and after a seal** for any wiki whose held log window records an
    import, as it already is for a wiki with a hide in force.
  - **Tests:**
    - a view of an imported page with no index yet: no notice, one background ask, no `show` in the request;
    - the same page once the background has built: the notice;
    - start-up asks for such a wiki;
    - a seal asks for one.
  - **State the request's cost again,** now with no index build in it.

- **M70 — prikk 0.60.0's re-baseline** (released 2026-11-30; ledger PK-54). Measured by the architect on `f1f05d97`: **31 of 4,731
  tests fail on 0.60.0, all fail-closed.**
  - **(a) The completion plan's ninth line** (26 tests). `ref complete --plan-only` now prints *the real run needs: the maintainer
    seed at <path> …* after its eight lines.
    - Accept **exactly** that one line, from 0.60.0 on, as measured.
    - Anything else after the eighth line is still refused.
    - Don't read the path out of it: the signer knows where its seed is.
  - **(b) `refusal-v1` on stdout for every refusing command with a JSON form** (4 marker tests, and whatever else it reaches).
    - Where the driver reads a refusal, read the document's `refusal` / `reason` / `message` when it is there, and keep every
      classification the sentences gave on 0.54 – 0.59: a damaged marker, an unknown newer format, a damaged repository, a lock, a
      missing point.
    - Measure each marker case on 0.60.0.
    - A marker of `8` with no newline says *unsupported format version: 8* on 0.59.0 and 0.60.0 alike, while both read format 8. Keep
      classifying it as a damaged marker by its exact sentence, and say so in the ledger row.
  - **(c) Exit codes.**
    - `log --ref` / `worktree-status --ref` with a value that is no point now exit 2, with nothing on stdout.
    - `verify` exits 0 when its only finding is received history signed by an unadopted key (`received_unadopted[]`).
    - **List every path that reads either exit** (delivery, import, recovery, the readers), measure each on 0.60.0, and change only what
      changed meaning. A received history that is not verified must still never be shown as verified.
  - **(d) The banner test** asserts `prikk=0.5`: assert the version the test found instead.
  - **(e) CI and the release workflow** gain prikk 0.60.0 as the newest test version (`PRIKK_TEST_VERSION`, with its checksum) once the
    suite passes on it. The floor and the image stay at 0.54.0.
  - **(f) Not now:** rebuilding the writes index on `log --paths` / `log --after` (PK-52, PK-54 (e)) needs the floor at 0.60.0. It is
    recorded for the next plan.
  - **Load:** a re-baseline, so all six passes (0.55.0, shimmed, 0.57.0, 0.58.0, 0.59.0, 0.60.0), one after another. The ledger row
    PK-54 gets the dev team's measurements beside the architect's.

- **M71 — inklkunn's new keys take the key's own id** (ledger PK-54 (f)).
  - **Why:** prikk 0.61.0 will refuse `trust maintainer add` for an id that is not `ed25519-` and the key's first 16 hex digits. Every
    wiki's key is adopted today under `inklkunn-<wiki>-maintainer`, and a rotated one under `inklkunn-<wiki>-<role>-<generation>-<8
    hex>`. On 0.61.0, creation and rotation would be refused.
  - **The rule:** every key inklkunn makes from now on, at creation, rotation or restoration, author and maintainer alike, has exactly
    the id prikk's rule gives: `ed25519-` and the first 16 lower-case hex digits of its public key.
    - It is computed from the public key prikk printed, and checked against the id `key generate` wrote (`.key-id`) where that prikk
      writes one.
    - N-17's read-back stays.
    - **One id per key, the one prikk prints everywhere**, so a person reading `prikk` output, a log and inklkunn's `keys status`
      sees the same string.
  - **What the id carried goes to the sealed record:** role and generation are already in the key store's record. Find every place that
    reads either one out of an id, and remove it. `keys status` and the operator's lines show the generation and the role beside the
    id. `rotated_id`'s reason (a retried rotation gets fresh ids) holds by itself, since a fresh key has a fresh id.
  - **Existing wikis keep their labels.** Nothing is re-adopted or renamed, and an old wiki's first rotation gives own-id keys beside
    its old label.
    - Whether a label key can still **sign** on 0.61.0 is asked of prikk in the architect's letter (drafted 2026-11-30, the owner
      sends).
    - If prikk answers no, a re-key becomes 0.61.0's re-baseline. It is not this item.
  - **Tests:**
    - creation and rotation on 0.55.0 – 0.60.0 give own-form ids;
    - a wiki made by the 0.5.0 release binary rotates into an own-form id and keeps verifying;
    - no source file outside the key-id function formats an `inklkunn-…-author` / `-maintainer` id. A scan, as planeter's for
      `remove`.
  - **Words:** the guide and `KEYS.md` say what the id is. No catalog message names the old form.
  - **Load:** prikk-facing (the signer), so five passes; with M70, one run of six covers both.

## M71 withdrawn (2026-12-01; binding)

**Do not build M71.** prikk corrected its 0.60.0 notice the same day (ledger PK-54 (f), v1.18). 0.61.0 refuses only:
- an id **in the derived shape** (`ed25519-` and 16 hex digits) that is not the key's own prefix;
- a public key that cannot verify anything.

Any other label stays accepted. Every id inklkunn chooses starts `inklkunn-`, and the bootstrap signer uses the ids prikk wrote in
`.key-id`, so nothing inklkunn does is refused. **Keys keep their labels, at creation, rotation and restoration alike,** and
`rotated_id` stays as it is. If any M71 work has started, drop it. M70 and the S round are unchanged.

## The S round and M70 reviewed; the T round (2026-12-01; binding, before R-5)

The S round and M70 are **Conditionally Approved** (`b6454178`; `.git-exclude/reviewed/0.6.0-s-round-and-m70-review-result.md`). Gates:
4,755 passed on prikk 0.55.0, shimmed off (476 skips), 0.57.0, 0.58.0, 0.59.0 and 0.60.0. Rehearsal 46609275858 green. What comes
back, in one request:

- **T-1 — The start-up asks for every wiki; the background decides.** `resume_writes_for_imports` cannot act in production (no window
  is held at start-up), so it goes as it is.
  - **The rule:** at start-up, ask the background build (`AskedFor::Import`) for **every** wiki. Nothing is read before the server
    listens.
  - **The background step decides:** it reads the default view's window (one `log`, niced, one prikk process at a time) and is `Idle`
    for a wiki whose log records no import.
  - **Tests:** the start-up asks for a wiki with no hide; the step reads one `log` and is `Idle` for a wiki with no import; the
    `serve.rs` call is mutation-checked.
- **T-2 — A seal asks whenever the index is the build's work:** a hide in force **or** a log that records an import, by one rule in
  `ask_writes_after_seal`. **Test:** a seal asks for a wiki with a hide in force.
- **T-3 — The format marker is classified by prikk's sentence; the document's id is not checked.** `message` equal to the sentence is
  what tells a marker error from a refusal about the thing asked. A new id from a later prikk must not turn a damaged marker into an
  ordinary refusal and drop the flag. Drop the `refused` / `damaged-repository` list, and turn around the test that asserts a new id
  stays unclassified.
- **T-4 — The retirement excuse ignores received history that is not verified (fail-open).** `only_publication_trust` and
  `judge_beside_cleanup` (`signer/retirement.rs`) never look at `received_unadopted`.
  - **The failure, on 0.60.0:** with a finished retirement and a bundle imported without `--adopt`, `verify` fails by publication trust
    for the retired key alone. The judgement is then *Explained*. Recovery's `Verify` step clears the flag, the check blames the
    retired key, and the accept confirmation and `doctor`'s excuse pass.
  - **The fix:** both answer *Unexplained*, with their own reason, when `received_history_is_unverified()`.
  - **Tests:**
    - `judge` and `judge_beside_cleanup` on a report the retirement explains, plus a non-empty list;
    - recovery's `Verify` step keeps the flag;
    - the check is not marked explained;
    - the accept confirmation is refused;
    - a real-0.60.0 test (a retired key, then a bundle imported without `--adopt`) if one test can build it. If not, say why, and use
      the measured report as a fixture.
- **T-5 — From prikk 0.60.0 on, a `verify` report without `received_unadopted` is not verified.** Measured by the architect: 0.60.0
  prints `"received_unadopted": []` on a clean repository. Before 0.60.0, an absent field stays *none*.
- **T-6 — Tests for the sites that have none:**
  - recovery's `Step::Verify` branch for `verdict.ok` true with received history;
  - the backup copy check's `received-history-not-verified`;
  - wiki creation with a non-empty list.

  Mutate each back to `verdict.ok`.
- **T-7 — Say why.**
  - The backup copy check names the received history **whenever** the report has it, not only when the verdict passes.
  - A check that fails only because of received history carries its reason for the badge and the operator's line, in both languages.
    A new message goes to the owner's list.

**Rulings on the request's other points:**
- the cost restated: accepted;
- S-2 refusing at acceptance only: accepted;
- *shown or linked*: accepted;
- `verdict.ok` kept where it is true at accept confirmation, retirement and checkpoint refresh: accepted (T-4 is the false side);
- the `(not found)` plan refused: accepted;
- *the operator* / *the person who runs the wiki*: the owner's open term question, unified when answered.

**Load:** T-3 – T-6 are prikk-facing. Run six passes once, for the whole round, and follow rule 8 of `rfcs/handoffs/README.md` before
the merge.


## The T round reviewed; U-1 (2026-12-02; binding, with R-5's first request)

The T round is **Conditionally Approved** (`4abcdfdb`; `.git-exclude/reviewed/0.6.0-t-round-review-result.md`). Gates: 4,773 passed on
prikk 0.55.0, shimmed off (479 skips), 0.57.0, 0.58.0, 0.59.0 and 0.60.0.

- **T-4, corrected.** The section above says the retirement excuse failed open on 0.60.0. It did not: `Writes::verify_run` refuses a
  `verify` text that names a finding of any condition but publication trust (the Q3 rule), and on 0.60.0 the text names the received
  history as a `received-unadopted` finding, so every caller answered *not explained* before the judge was asked. The judge alone was
  checked, not the path to it. T-4 as built is **defence in depth**: the judgement no longer rests on a line of text. It is kept.
- **U-1 — The signer's `verify` reader gets T-5's rule.** `Writes::verify_under` reads the same prikk report as the driver and must not
  disagree with it about what a report is.
  - **The rule:** when `received_unadopted` is absent, ask prikk its version (`probe_version(&self.binary)`, as the plan's ninth line
    already does). From 0.60.0 on, or for a version that cannot be read, the report is `SignerError::Damaged`. Before 0.60.0, absent
    stays *none*. When the field is present, nothing is asked.
  - **The cost:** one `prikk --version` per signer `verify` on 0.54 – 0.59; nothing on 0.60.0.
  - **Tests:** the measured 0.60.0 report with the field removed, on a 0.60.0 and on a 0.59.0 version (`Damaged`, then *none*); a version
    that cannot be read (`Damaged`). Mutate the version gate and show a test fails.
  - **When:** with R-5's first request; it is not a round of its own.

**Rulings on the request's other points:** T-7's reason is not stored (accepted for 0.6.0; a stored reason is a 0.7.0 item if the owner
finds a later load confusing); *only because of*, never *also* (accepted); the seal asks `Hide` for a hide and `Import` for an import
(accepted); `777a2e83`'s message and the scrubbed stderr (noted, unchanged).

**U-2 — A test that races its own writer (with U-1).**
`status::file::tests::the_writer_writes_at_once_and_at_each_beat_and_removes_the_file_when_it_stops` asserts `!TEMPORARY.exists()` while
the writer still beats every 20 ms. Every beat writes that same temporary file before its rename, so the assertion can see the writer's
own file. It failed so on a slow rehearsal runner. Fix the test, not the writer: assert that no temporary file is left **after**
`drop(writer)`, when no write is in flight (or another way that cannot race).

**Then R-5, readiness.**

## 0.6.0 readiness reviewed; the V round, with R-7 (2026-12-02; binding)

Readiness (R-5, with U-1 and U-2) is reviewed (`4ab62430`; `.git-exclude/reviewed/0.6.0-readiness-review-result.md`). The V round comes
back **with R-7, the candidate, in one request**:

- **V-1 — `status` refuses an unfinished restore** with the sentence every other command uses (*a restore did not finish: run
  `inklkunn restore` again*), and reads nothing else. **Test:** a data directory with `.restoring/` left; `status` prints the sentence
  and exits non-zero.
- **V-2 — `wiki-commons.yaml`** (with R-7's version bump): every note that describes attachments or images (XFER-4 and XFER-5 in both
  lists, the embedded-image item) says what 0.6.0 does and names its tests.
- **V-3 — No text says a restore brings back no access that was taken away.** A restore removes every session and revokes every API
  token; everything else that decides access (accounts, passwords, grants, invitations) is as it was at the backup's time, and the
  summary says to check it. Correct: the lead; `SECURITY.md` (~307); `docs/src/operator-backup-and-restore.md` (~169); `restore.rs`'s
  module doc and step-6 comment; and rename the two tests that say it
  (`restore/tests.rs::a_backup_is_restored_exactly_into_empty_directories_and_no_access_taken_away_comes_back`,
  `writes_on/tests/rehearsal.rs::…_is_the_same_wiki_and_no_access_comes_back`) to say what they show (no session or token survives).
  The threat model's C-19e and RFC 012 are corrected by the architect.
- **V-4 — The lead's smaller words:**
  - name the six new `unacceptable` reasons (`attachment-write`, `attachment-sidecar-alone`, `attachment-sidecar-left`,
    `attachment-not-there`, `attachment-name`, `attachment-on-too-many-pages`) beside the two already named;
  - quote *This file is too large to be served.* where *too large to serve* is set as a message (the lead and `config.rs`'s table),
    and say `INKLKUNN_FILE_MAX_BYTES` lowers the limit and cannot raise it;
  - an SVG is served by its name alone (inert under the sandbox); the bytes-and-name rule is the raster types';
  - a signed address is not bound to a person: whoever holds it can use it until it expires.
- **V-5 — The job limits:** the release's `gates` job 36 → **50** minutes, CI's test job 28 → **40** (it took 33.5 of 36 in this
  readiness rehearsal, and the T round's first was cancelled at the limit on a slow runner). Nothing else in the workflows changes.

**Then R-7** (the version, the CHANGELOG heading, `wiki-commons.yaml`), in the same request. **Load:** V-1 is not prikk-facing; three
passes and the floor, under rule 8.

## The V round and R-7 reviewed; the W round, prikk 0.61.0 and 0.62.0 (2026-12-02; binding before the cut)

The V round and R-7 are **Approved as work** (`7d027142`, pushed; `.git-exclude/reviewed/0.6.0-candidate-review-result.md`). On
prikk 0.55.0, shimmed off (482 skips), 0.59.0 and 0.60.0, 4,779 tests pass. **On 0.61.0 and 0.62.0, released 2026-12-02, six fail.**
The W round comes back **as the candidate**, in one request; R-8 is run on that tree.

- **W-1 — 0.61.0's marker sentences.** `classify_format_error` knows only the old sentences, so on 0.61.0 and later a damaged marker
  is an ordinary refusal and a check says *could not be checked*: the wiki is not flagged (M17's fault, back).
  - **Fix:** recognize the new sentences, whole, beside the old:
    - *the repository format marker .prikk/FORMAT holds "<held>", which is not a well-formed format marker (…)*;
    - *the format marker is lost (.prikk/FORMAT is empty): …*.

    Take them from the published binaries. The rest of the rule stays: exit 1, the `refusal-v1` document agrees, and its id does not
    decide.
  - **Tests:** `format_marker.rs`'s two and `recovery.rs`'s two `a_marker_that_is_not_a_number_…` pass on 0.61.0 and 0.62.0. The old
    sentences still classify on 0.54 – 0.60.
- **W-2 — Format 9 in the table.** `FIRST_READER` gains `(9, 0.61.0)`, so a format-9 repository under 0.54 – 0.60 is the operator's
  mismatch (*install 0.61.0 or later*), not a damaged marker and a damage runbook.
  - A test that uses 9 as *a format no prikk reads* moves to a number no prikk has planned. **Not 10:** 0.63.0 plans it.
  - **Test:** format 9 under 0.60.0 is `Mismatch { format: 9 }` and the sentence names 0.61.0.
- **W-3 — A retirement refused after the superseded key closed `heads/main`.** On 0.61.0 and 0.62.0, `wiki keys retire` and
  `retire_by_id` fail with prikk's *precondition not met: .prikk/current-branch names heads/main, which is closed; run `prikk branch
  switch …`*. On 0.60.0 the same act ends the retirement unfinished, with the untraceable finding.
  - **Measure first,** on 0.60.0, 0.61.0 and 0.62.0, for a format-8 and a format-9 repository:
    - which prikk command refuses;
    - what was written before it (is the key retired?);
    - what `wiki keys status` says afterwards.
  - **Then the rule:** an act of the superseded key cannot stop its retirement. The outcome is the 0.60.0 one: retired, unfinished,
    untraceable, naming the ref state. No inklkunn sentence names a prikk command the operator cannot run through inklkunn.
  - **If a prikk trust command reads the current-branch pointer** (prikk 0.42.0 says trust does not), write the measurement up for
    the architect's next letter to prikk; do not work around it silently.
  - **Tests:** `keys/tests.rs::status_exits_non_zero_while_a_retirement_is_unfinished_after_a_close_or_a_tag_by_the_superseded_key`
    and `lifecycle/tests.rs::a_branch_closed_by_the_superseded_key_is_untraceable_and_ends_the_retirement_unfinished` pass on
    0.54 – 0.62 with the same finding.
- **W-4 — The tested range is today's.**
  - `PRIKK_TEST_VERSION` goes to **0.62.0** in both workflows.
  - The lead says *0.62.0 tested*.
  - Its *Before you upgrade* says that prikk 0.61.0 and later make new wikis at format 9, which 0.60.0 and earlier do not open: do
    not go back below 0.61.0 once a wiki is made there, and restore a backup with a prikk at least as new as the one that took it.
    inklkunn never runs `format upgrade`.
  - **Check, and say what you find:** does any inklkunn path replace an existing wiki's repository by a fresh one (an import, a
    recovery)? Under 0.61.0 or later, that path moves the wiki to format 9 without a word. If it does, the lead says so.
- **W-5 — `wiki-commons.yaml`'s `assessed_at`** is the day of R-7's reassessment, not `2026-11-26`.
- **W-6 — A step limit on each network step before the tests.** CI run 46897519684 was cancelled at the 40-minute job limit:
  `apt-get update` in *Install prikk at the floor … and the sandbox tools* hung for 40 minutes after fetching the index files (a
  normal run takes about 13 s). Give `timeout-minutes: 5` to every step that fetches before the tests, in `ci.yml` and in
  `release.yml`'s `gates` job: the apt install, the prikk downloads and the upgrade tests' release binaries. Nothing else changes.
- **W-7 — An upgrade test that failed once on CI.**
  `upgrade_0_5_0::a_store_the_0_5_0_binary_made_gets_the_window_indexes_here_and_is_read_again_by_0_5_0` timed out in `settled`
  (`upgrade.rs`) on run 46909606453. The 0.5.0 binary's verification page said *Last checked: … 15:11 UTC.* where 15:12 or later was
  wanted, with at least four long end-to-end tests running beside it; the second attempt was green.
  - **Measure why:** the check after the change did not run, ran late, or recorded a time the minute comparison misses.
  - **Then** make the wait wait for that event. Do not lengthen the bound to make it pass.

**Load:** prikk-facing, so five passes and the floor under rule 8: 0.55.0, shimmed off, 0.60.0, 0.61.0, 0.62.0, the floor 0.54.0.
**Then R-8** (the architect): the rehearsal with V-5's limits, §7.7 re-verified, the cut's date.

## The W round reviewed; the X round, the trust-list fallback (2026-12-03; binding before the cut)

The W round is **Conditionally Approved** (`72b3c6e6`, pushed; `.git-exclude/reviewed/0.6.0-w-round-review-result.md`). Gates:
4,792 tests pass on prikk 0.55.0, shimmed off (488 skips), and 0.57.0 – 0.62.0. An independent read of W-3 found the following. The
X round comes back **as the candidate**, in one request; R-8 runs on that tree.

- **X-1 — An exit outside 0 and 1 is never an answer of `trust maintainer check`.** Today `trusted_maintainer_check` sends such a
  run to `report_outcome`, which returns a `{`-led stdout as `Ok` whatever the exit status. It is then parsed with `exit_ok` set to
  `true`, so a whole `trusted: true` report followed by a panic, a signal or exit 2 reads as **adopted**.
  - **Fix:** classify it as the run's failure.
  - **Test:** at the run level, a stand-in that prints each report and exits 2, and one killed by a signal; neither is *adopted*.
  - **Measure and say:** what `check` answers, on 0.62.0, over a trust store that is damaged or cannot be read. If it says
    `trusted: false` with exit 1, the fallback must refuse there instead of reading *not adopted*.
- **X-2 — A retirement begun under the fallback must not record a partial list as whole.** `retiring_trust_facts` and
  `begun_state` drop `among`. The story:
  1. a key adopted outside inklkunn long ago is unseen;
  2. the retirement stops unfinished;
  3. the list reads again later;
  4. `finish` says *another key was added or removed outside inklkunn* (false) and names `abandon-retirement`, which trusts the
     retiring key, perhaps the stolen one, again.

  **Fix:**
  - the retiring state records whether its list was whole or only the keys the record knows;
  - finish compares over the same set;
  - no sentence claims a change a partial view cannot know.

  **The key record must stay readable by the 0.5.0 binary** (run the upgrade tests). If a field cannot be added compatibly, bring
  the alternative before building it. **Test:** this story, ending in a finish that says what is true and does not steer to abandon.
- **X-3 — Say the narrowing.** When the fallback was used, the outcome of `retire` and of `finish`, and the audit trail's detail,
  say in one clause: *prikk would not list the trust store (the current branch is closed); only the keys this wiki's key record
  knows were compared.*
- **X-4 — Smaller:**
  - drop `{why}` from the `MAX_ASKED` refusal (it echoes *prikk branch switch*) and correct its doc's bound (at most 258 ids);
  - the adoption read-back's Damaged text names `check` when `check` was read;
  - anchor `current_branch_is_closed` to one line: `precondition not met: .prikk/current-branch names <ref>, which is closed;`;
  - pass `--key-id=<id>` (or refuse a leading `-`) in `check`, `add` and `remove`;
  - `ci.yml:29` and `release.yml:2` say the test-only prikk is 0.62.0.

**Rulings:**
- W-1's numbers read as numbers: accepted.
- W-6's unlimited rustup and `cargo install` steps: accepted.
- The closed-branch echo on `log` without `--ref` (every prikk): recorded for 0.7.0.

**Load:** prikk-facing, so five passes and the floor under rule 8, with 0.61.0 and 0.62.0 among them. **Then R-8** (the
architect).

## The X round reviewed; X-2 ruled; the Y round (2026-12-03; binding before the cut)

X-1, X-3 and X-4 are **Approved as work** (`809a858a`; `.git-exclude/reviewed/0.6.0-x-round-review-result.md`). They are not pushed
yet: they go with the candidate, after the architect's gates on it. The empty-store refusal is accepted, with its named cost. The Y
round comes back **as the candidate**, in one request; R-8 runs on it.

- **Y-1 — X-2, option A.** An optional boolean in `retiring`, written only when the retirement began from the keys the record
  knows, bound into the seal only then.
  - A record without it is byte-identical to today's, seal included; the seal refuses the field removed or added.
  - When the field is set, finish compares over the keys the record knows, whatever this run can list. No sentence claims a change
    the begin could not have seen, nothing steers to `abandon` on such a claim, and the outcome says X-3's sentence.
  - The field is cleared with the state and set again only by a narrowed begin (W2 included).
  - The lead says once, where it speaks of going back to 0.5.0: *a wiki whose key retirement was begun while prikk would not list
    its trust store, and is unfinished, has a key record the 0.5.0 binary does not read; finish or abandon the retirement before
    going back.*
  - **Tests:**
    - X-2's story, ending true and without `abandon`;
    - a record without the field is byte-identical;
    - the seal refuses the field removed or added;
    - **the 0.5.0 release binary refuses a marked record** and opens an unmarked one (the upgrade tests).
- **Y-2 — A report is read only with the exit statuses measured for it.** `report_outcome` returns a `{`-led, non-`refusal-v1`
  stdout as the report whatever the exit status. Its callers are `verify_under` and `read_report` (`worktree-status`, `status`,
  `doctor`). So a whole passing `verify` report followed by a panic or a signal reads as a pass.
  - **Measure first,** on 0.54.0 and 0.62.0: the statuses that go with a report, per verb.
  - **Then one rule per verb:** any other end is the run's failure, and nothing it printed is parsed.
  - **Look at the driver's reader** and say what you find; the same rule applies if it has the shape.
  - **Tests** as X-1's, per verb: exit 2, 101, SIGTERM and SIGKILL after each report are not answers, with controls.

**Load:** prikk-facing, so five passes and the floor under rule 8 (0.61.0 and 0.62.0 among them), with the upgrade tests. **Then
R-8** (the architect): the gates, the rehearsal, §7.7, the cut's date.

## The Y round reviewed; R-8 on it; the Z round (2026-12-03; binding before the cut)

The Y round (`df799436`) is the candidate. R-8's gates and §7.7 ran on it (`.git-exclude/reviewed/0.6.0-y-round-review-result.md`).
Y-1 is option A as ruled, and its seal is unambiguous. Y-2 holds every reader the measurement named, three more than the finding
did. **Rulings:**
- A key added outside inklkunn during a narrowed retirement is not refused at finish: **accepted**, as A's consequence. Recorded for
  0.7.0: where finish lists under the mark, it may name the trusted keys it did not compare, as a fact and never as a change.
- The driver reads a failing `verify` report on exit 0 as *Failed*: **kept**.
- `status` with a report on exit 1 is no longer read: **accepted**.

The Z round comes back as **the final candidate**, in one request. **Rebase first:** the X and Y commits (`f3680dd7` –
`df799436`) go on `origin/main` before the Z commits. The request shows that `git diff df799436 <the rebased Y tip>` touches only
`docs/STATUS.md` and `rfcs/`, so that the architect's gates on `df799436` stand.

- **Z-1 — The narrowed sentence at a finish that read the whole list.** Where the narrowing comes from the mark alone, the outcome,
  the audit trail's entry and a refused finish's parenthesis say *this retirement was begun while prikk would not list the trust
  store; only the keys this wiki's key record knows were compared.* Where this run itself cannot list, X-3's sentence stays. One
  sentence per run. **Test:** a narrowed begin, then a finish that lists: the new sentence, not *the current branch is closed*,
  for a finish that passes and for one refused for another cause.
- **Z-2 — `report_goes_with` fails closed.** A report whose `/verdict/ok`, `/clean` or `/trusted` is missing or not a boolean goes
  with no exit (`is_some_and`, not `is_none_or`). **Test:** per verb, without the field and with a non-boolean, on exit 0 and on
  exit 1: not an answer.
- **Z-3 — Tests that prove what they say.**
  - Y-2's mismatch tests assert the run's failure, not just an error.
  - The key record's mark removed or added asserts an authentication failure, and `false` or `null` a parse failure, where the
    error type lets a test tell them apart.

**Load:** prikk-facing, so five passes and the floor under rule 8, with 0.61.0 and 0.62.0 among them, and the upgrade tests.
**Then the architect:**
- the signer's tests on 0.54.0 and 0.62.0;
- CI;
- the release rehearsal on that tree.

The cut stays 2026-12-18, and the tag is the owner's to authorize.

## The Z round Approved; R-8 complete; 0.6.0's code is final (2026-12-04)

The Z round is **Approved** (`.git-exclude/reviewed/0.6.0-z-round-review-result.md`). `0030768f` is pushed to `main` by its sha
and is **0.6.0's release tree**.
- **R-8 is complete:**
  - the architect's gates (the full set on `df799436`, which stands for the rebased tree; the changed crates on `0030768f` with
    prikk 0.54.0 and 0.62.0);
  - §7.7 re-verified;
  - CI green;
  - the release rehearsal green on `0030768f`, nothing tagged or published.
- **The dev team:** nothing more for 0.6.0. Push nothing. Change nothing on `main` before the cut, unless the owner's review of the
  Japanese list asks for it.
- **The cut is 2026-12-18.** The tag is the owner's to authorize.

## The wording round (2026-12-04; the cut's last condition, today)

The owner reviewed the Japanese list. *"Almost all passed"*, with one message found unnatural. The owner then asked for a careful
check of every new message, **English included**, for what may read unnaturally to a user. The architect's check proposes 22
messages; **the owner approved it, 2026-12-04**. The text is in `.git-exclude/tasks/owner/0.6.0-naturalness-check.md`: A, the eight
rows of B and the thirteen of C. Use its **proposed** columns **word for word**, in both catalogs; A is このファイルの最新の変更.

- **Change the 22 messages and nothing else.**
  - No other key, no new key, no change of code.
  - The parity tests between the catalogs must still hold.
- **Every test or document that quotes an old string follows it.** Look in particular at:
  - the web tests;
  - `bin/tests/operator_guide.rs`;
  - the API's problem documents;
  - the CHANGELOG.
  Say what you changed.
- **Regenerate the owner's list** (`0.6.0-messages-since-0.5.0.md`) so that it shows the 22 as they now are, under a section of
  their own. Its counts stay 62 new, 0 changed and 0 removed against 0.5.0.
- **Load:** catalog only. Three passes under rule 8 (prikk 0.55.0, shimmed off, 0.62.0). The skips stay 495.
- **One request.** The architect then:
  - reads the 22 against the approved text;
  - runs the web crate's tests;
  - pushes the tree by its sha and watches CI;
  - makes the release commit (CHANGELOG heading dated 2026-12-04, the Japanese paragraph, the plan and STATUS);
  - tags `0.6.0`, as the owner authorized for today.

  No rehearsal again: the rehearsed `0030768f` differs only in strings.

## 0.6.0 released (2026-12-04)

The wording round is **Approved** (`8946a0bd`; `.git-exclude/reviewed/0.6.0-wording-round-review-result.md`).
- The architect's release commit is `c8f995e2`, and the owner-authorized signed tag `0.6.0` is on it.
- Release run 47234778133 succeeded, and the GitHub release was published 2026-12-04, fourteen days ahead of the target.
- The crates step skips (no token; Trusted Publishing is M68).

**Recorded for 0.7.0:**
- source comments that quote a reworded string;
- `log` without `--ref` on a closed current branch;
- naming the uncompared trusted keys at a narrowed finish.

**Nothing is assigned until 0.7.0's plan.**

## 0.7.0's R-0: the maintenance package and two measurements (2026-12-04)

0.7.0's plan is authorized (`docs/releases/0.7.0-plan.md`, P-1 – P-4 as recommended; the scope is frozen). R-0 is yours,
and comes back in **one request by 2026-12-08**. RFC 013 (permanent removal and account deletion) is written after the
measurements, because its answers depend on them.

### The maintenance package (plan 2j)

- **M0-1 — The signer never reads the current branch by default.**
  - Two calls run `log --limit 1` without `--ref`:
    - the read of the tip after a seal (`writes.rs`, about 1130);
    - `head()` (`writes.rs`, about 1557).
  - On a closed current branch (prikk 0.61.0 or later, format 9), prikk refuses those and advises `prikk branch switch`,
    which inklkunn's operators do not run.
  - **Fix:** name the ref the signer means (the view it sealed, or the one `head()`'s callers mean), as every other `log`
    inklkunn runs already does. Say what each caller means.
  - **Then:** search for any other prikk call that depends on `.prikk/current-branch`, and say what you find.
  - **Test:** each call on a format-9 repository whose current branch is closed, on prikk 0.62.0: it answers, and no
    prikk advice reaches the operator.
- **M0-2 — Source comments that quote the 22 reworded messages follow them** (the wording round's request, point 3).
  Comments only; no code.

### Two measurements (plan §3; for RFC 013, not for code)

Run them one at a time, under the load rules (nice 19, 8 jobs), and report the shape, not milliseconds alone, with the
machine's load.

- **M0-3 — What a rebuild costs.** Build a wiki's history through the real signer, as 0.5.0's import does:
  - 1,000 and 3,000 changes, in one view;
  - and once with a second view forked at the middle;
  - on prikk 0.54.0 and 0.62.0.

  **Report:**
  - the total time, and the time per change at the start and at the end (ledger PK-50 says it grows);
  - the new repository's format on each prikk.

  If 3,000 takes more than an hour, stop it and say so; that is an answer too.
- **M0-4 — A change that writes nothing.** On prikk 0.54.0 and 0.62.0: does `commit` accept a change that leaves the tree as
  its parent had it, and does `seal` then seal it? What does `verify` say of it?
  - A rebuilt history needs this where every change of a chain of revisions is removed.
  - If prikk refuses, quote the refusal and its id.

**Load:** M0-1 is prikk-facing, so five passes and the floor under rule 8, with 0.61.0 and 0.62.0 among them. M0-2 is
comments only. **Push nothing.**

## R-0 Approved; M0-5 and M0-6 (2026-12-04; one request by 2026-12-08)

R-0 is **Approved** (`20118c78`, pushed to `main` by its sha; `.git-exclude/reviewed/0.7.0-r0-review-result.md`).
- The signer's tests pass on prikk 0.54.0 and 0.62.0 (423 each, no skips). The two new tests fail on the old code with
  prikk's advice. CI on `20118c78` is green (run 47275729720).
- **The handoff's premise is corrected:** prikk 0.54.0 refuses the same way. A closed current branch was never only a
  0.61.0 matter.

**Your `worktree-status` point is ruled (b) with (a):** the refusal in inklkunn's words, and the guide. inklkunn closes no
branch, prikk has no `reopen`, and `branch switch` refuses a closed branch, so a reordered sequence is not the answer.

**Recorded for RFC 013** (the RFC rules):
- the rebuild verifies once, at the end, before the swap;
- a revision emptied by removal is either left out, or made as a two-patch block (which puts a path into the history);
- reading the old history is part of what `--plan` says.

### M0-5 — A closed current branch says so in inklkunn's words (Low)

- **Where:** `worktree-status`'s refusal for a closed current branch, in the acceptance, recovery's two calls, and the
  restore after a refused commit. Recognise it with the anchored sentence you already have.
- **What the operator reads:** that the repository's current branch, `<ref>`, was closed outside inklkunn; that inklkunn
  closes no branch; and what to do. Never prikk's advice.
- **Measure the way out first,** on 0.54.0 and 0.62.0, for a closed current branch that never diverged and for one that
  did (for example: `heads/main`'s files put back in the worktree, then `branch switch`). Say the steps that work. If none
  works for the diverged case, the refusal says so and names restoring the wiki from a backup. Quote prikk's refusal, for
  the next letter.
- **The guide** (`docs/src/operator-running.md`, *The data directory's layout*): do not run `prikk branch close` on a
  wiki's repository, and what follows if it was done.
- **Test:** an acceptance on a closed current branch, on the real prikk, ends in inklkunn's sentence. The way out, if one
  exists, is followed to a working acceptance.
- **If a catalog message is needed** (an acceptance asked from the web), it is new Japanese for the owner's list: give
  both languages in the request.

### M0-6 — One more measurement, for RFC 013 (not code)

M0-3's 3,000 run on prikk **0.62.0 only**, with the `verify` after every seal left out (in the harness only) and one
`verify` at the end. Report the build time, and the per-change cost at 100, 1,000, 2,000 and 3,000. One run, with the
machine's load.

**Load:** M0-5 is prikk-facing, so five passes and the floor under rule 8, with 0.61.0 and 0.62.0 among them. **Push
nothing.**

## prikk 0.63.0 released; M0-7 (2026-12-04; in the same request as M0-5 and M0-6, by 2026-12-08)

**prikk 0.63.0 was released today** (asset `prikk-x86_64-unknown-linux-gnu.tar.gz` checked against its `.sha256`; build
commit `b019b800`). **The architect's run** on `20118c78`, with prikk 0.63.0 first on PATH (nice 19, 8 jobs), 2026-12-04
21:02 – 21:08 JST: **4,808 passed, 5 failed**, and each failure fails closed (ledger PK-55).

**What 0.63.0 changes for inklkunn:**
- **A new repository is format 10** (the trust chain's anchor, `.prikk/anchor/`). inklkunn's `prikk init` names no format,
  so every wiki made on 0.63.0 is format 10, and prikk 0.62.0 and earlier refuse it with `unsupported format version: 10`.
- **The advice in all three marker sentences is new** (measured on the release binary, for format 9 and 10 alike):
  - damaged: *… (one of 6, 7, 8, 9 or 10 followed by a newline): `prikk format upgrade` verifies the repository and
    writes format 9, or 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there (the number it held is
    not known); or restore …*;
  - lost: *the format marker is lost (.prikk/FORMAT is empty)* (or *is absent*)*: `prikk format upgrade` verifies the
    repository and writes format 9, or 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there; or
    restore …*.
  - The *(prikk before V does not open format N)* clause that `upgrade_advice` requires is gone from all three.
- **At format 10 a trust chain that is lost or cut is prikk's own `integrity error: the trust chain is damaged …`**, before
  inklkunn's fallback is reached.
- **Answered:** our letter of 2026-12-03, §1. `trust maintainer list` now answers on a closed current branch, with
  `for_a_statement.in_history` `null`. The suite passes on it.
- **No change needed:**
  - backups copy each repository whole, so `.prikk/anchor/` travels;
  - inklkunn's worktree temporaries (`.<name>.inklkunn-tmp-<pid>`) are not the shape `commit` now refuses;
  - the lock wait's line is unchanged, and the refusal after it is not parsed;
  - `verify`'s new key and `doctor`'s new codes are in open sets.

### M0-7 — Re-baseline on prikk 0.63.0 (Medium: a damaged or lost marker on 0.63.0 is not recognised)

**The failures:**
- **The marker sentences** (four tests: `format_marker.rs` ×2, `recovery.rs` ×2). On 0.63.0 a damaged marker is reported as
  *could not be checked* instead of a flagged wiki.
  - **The fix:** `upgrade_advice` (`inklkunn-prikk/src/storage.rs`) also reads 0.63.0's form:
    - `writes format 9, or 10 where the chain's anchor (`.prikk/anchor/trust.container`) is there`;
    - then `(the number it held is not known)` for a damaged marker, and nothing for a lost one;
    - then the tail.
  - Keep it anchored and whole, as now. Each of 0.61.0's and 0.63.0's forms is accepted, and a mix of the two is not.
  - Say why the lost-marker tests did not fail on 0.63.0, and make them run on it.
- **`a_trust_store_that_prikk_reads_as_empty_is_refused_under_the_fallback`** damages `.prikk/trust/` in a format-10
  repository, and the anchor now catches it.
  - **Keep the case where it is still reachable:** make that repository format 9 (`init --repository-format 9` where prikk
    takes it, and the version's own format below 0.62.0).
  - **Add the format-10 case:** prikk's *the trust chain is damaged* reaches the operator as damage (`SignerError::Damaged`
    and a flagged wiki, as inklkunn reports prikk's other integrity errors), never as a plain refusal. Say which way inklkunn
    reports it now.

**The format table:** add `(10, (0, 63, 0))` to `FIRST_READER` (`inklkunn-prikk/src/format.rs`), as our letter of
2026-12-03 promised on the day 10 is released and measured. Measure 0.62.0's refusal of a format-10 repository and test it
as a mismatch, naming 0.63.0.

**CI and the release workflow:** `PRIKK_TEST_VERSION` 0.62.0 → 0.63.0, with the asset's sha256 checked as now. The floor
stays 0.54.0 (plan P-3).

**The words:**
- **CHANGELOG:** 0.7.0 is tested on prikk 0.63.0. A wiki made on it is format 10, which prikk 0.62.0 and earlier do not
  open. One sentence, as W-4 said of format 9.
- **The operator's guide** (`docs/src/operator-running.md`, where it names prikk's versions): the same, and that a server
  is not moved back to an older prikk once it has made a wiki.

**Load and passes:**
- Five passes and the floor under rule 8: 0.54.0, shimmed, 0.61.0, 0.62.0 and **0.63.0**.
- M0-5's measurement and tests run on 0.63.0 too. Its sentence for a closed current branch is new: one way out, naming
  `branch create heads/<new> --from …` where no branch is open.

**Push nothing.**

**For RFC 013 (recorded):** a rebuilt repository is made at the format of the repository it replaces (`prikk format show`,
and `init --repository-format`), not at the running prikk's default. A rebuild must not move a wiki to a format the
operator did not choose. Below prikk 0.62.0, `init` cannot name a format; the RFC says what the rebuild does there.

## R-0 complete; M0-8 – M0-11 (2026-12-05; one request by 2026-12-08)

The follow-up is **Approved** (`02c6a4bd`, pushed to `main` by its sha; green, run 47452301008;
`.git-exclude/reviewed/0.7.0-r0-follow-up-review-result.md`). **R-0 is complete.**

The architect's run on `02c6a4bd`: 2,443 tests in `inklkunn-prikk`, `inklkunn-signer` and `inklkunn-core` pass on prikk
0.54.0 and 0.63.0, with no skips. CI's test-prikk checksum is confirmed.

**Rulings:**
- **The signer does not switch out of a closed branch by itself.** Closing one needs the wiki's maintainer key, so inklkunn
  stops and says so.
- **A closed branch gets its own word,** in place of `refused`, and a closed view that is not the current one is said in
  inklkunn's words too.
- **A damaged chain is its own signer variant.**

**For RFC 013 (recorded; M0-6):** 3,000 changes build in 877 s with one `verify` at the end, against 2,210 s with one after
every seal (prikk 0.62.0, load 7 – 21). The growth left is about 0.04 s a change per 1,000 blocks.

### M0-8 — A closed branch, said whole (Low)

- **The operator's sentence gains:**
  - *closing a branch needs this wiki's maintainer key; if no one you know closed it, treat that key as exposed*
    (`docs/KEYS.md`, the compromise runbook);
  - *keep what you moved until the wiki takes changes again*.
- **A closed view that is not the current one:**
  - measure on 0.54.0 and 0.63.0 what an acceptance on it meets, and whether its reads answer;
  - recognise prikk's refusal from the start of its first line;
  - say in inklkunn's words that the view was closed outside inklkunn and takes no more changes, with the key line;
  - the guide says it too.
- **Its own word** in `acceptance::words`, with glossary text in each language, for both cases, in place of `refused`.
  Propose the text in both languages; the architect checks it and sends it to the owner. The starting point (shaped like
  `retirement_unfinished`) is in the review result. If a closed view needs other words (it is never repaired), propose
  them.
- **Tests:** real prikk; the web and the log show the word.

### M0-9 — An acceptance on a damaged chain writes nothing (Low; a test)

A format-10 wiki with its chain cut, and an acceptance through core on prikk 0.63.0: no file is written, nothing is
queued, and the next check flags the wiki. If it does write, say what before fixing.

### M0-10 — The damaged chain is its own variant (Nit)

`SignerError::TrustChainDamaged`, made in `refused()`, so that `Damaged` again means only *prikk's output could not be
read*. `Damaged` no longer decides its `Display` by its text.

### M0-11 — prikk's modification-time defect, assessed for inklkunn (a judgement; no code until ruled)

prikk's letter of 2026-12-05, §4: `commit` left out an edit that kept a file's size and modification time (0.57.0 on;
fixed in 0.64.0, unreleased; in 0.63.0 the way out is `doctor --rebuild-caches`). Answer from the code, with a run where you
can:
- **The restore after a refused commit,** same size and same coarse tick: can a later commit record the refused bytes?
- **A server restore** (`restore/read.rs` sets times to the second): can the worktree and its cache disagree in the
  dangerous direction?
- **Does any check before `seal` compare what was committed with what inklkunn wrote?**
- **Say:** exposed or not, and the smallest guard if it is. The answer goes into the reply to prikk.

**Load:** M0-8 is prikk-facing, so five passes and the floor under rule 8, with 0.63.0 among them. **Push nothing.**

## M0-8 – M0-11 Approved; M0-12 – M0-15 (2026-12-05; one request by 2026-12-09)

M0-8 – M0-11 are **Approved** (`a29cb2f4`, pushed to `main` by its sha; green, run 47467837840;
`.git-exclude/reviewed/0.7.0-r0-m08-m11-review-result.md`). The architect's run on `a29cb2f4`: 3,696 tests in
`inklkunn-signer`, `inklkunn-core` and `inklkunn-web` pass on prikk 0.54.0 and 0.63.0, with no skips.

**Rulings:**
- **The key sentence is the dev team's** (`WHO_CAN_CLOSE`): closing a branch needs a key the repository trusts, and anyone
  who can write its files can adopt one.
- **Two words** (`history-blocked`, `view-closed`) and their status codes stand. A closed default view stops every view.
- **The four texts go to the owner** with four small changes (`.git-exclude/tasks/owner/0.7.0-r0-naturalness-check.md`).
- **The small file-time guard: yes.** The wider guard: no.
- **The reply to prikk is drafted for the owner**
  (`.git-exclude/upstream/prikk/send/draft/2026-12-05-0-63-0-measured-the-anchor-closed-branches-and-file-times.md`). It
  carries the architect's measurement: at format 10 an emptied anchor passes `verify` with no warning.

### M0-12 — The four messages as the owner answers

Change the catalog when the owner has answered; the architect forwards the answer. The proposal: Wiki を通さずに;
運営している人; 変更に署名; *once it is repaired, accept the proposal again* on `history_blocked`; *outside the wiki* in
both English texts.

### M0-13 — What recovery does with a patch queued over a cut chain (a measurement; Low)

A format-7 or format-9 wiki with its chain cut and an acceptance queued (M0-9's row), on 0.54.0 and 0.63.0: run
`wiki recover <wiki> --plan`, and the recovery if the plan runs anything.
- **The rule:** recovery never seals a patch queued while the trust store reads empty, and never drops it without saying
  so. It stops for the operator, naming the patch and the proposal.
- Test it. Change code only if today's plan breaks the rule.

### M0-14 — A file the signer writes never keeps the size and time of the file it replaces (Low)

- **Where:** `Applied::write` and `undo`.
- **What:** where the replaced file's size and time equal the new file's, set the new file's time **2 s earlier**, never in
  the future.
- **Test:** a write that would collide is moved, and one that would not is left.
- **Comment:** name prikk's defect (letter of 2026-12-05). The guard stays when the floor reaches 0.64.0.

### M0-15 — After `sealed-unconfirmed`, recovery does not restore over a differing worktree without the operator (Low)

- Where the plan finds the worktree differing from the tip after a seal `verify` refused, it names the paths and the
  proposal, and stops. It neither restores nor clears the flag, as 0.63.0's `doctor-trouble` stop already does; make
  0.54.0 the same.
- Say how the operator goes on (the proposal holds the change). If that needs more than a sentence, say so before building.
- **Test:** M0-11's stand-in run, on 0.54.0 and 0.63.0.

**Check, not code:** with `heads/main` closed, is a proposal's page still served, so that a reviewer can read
`history_blocked`? Say what a reviewer sees.

**Load:** M0-13 and M0-15 are prikk-facing, so five passes and the floor under rule 8, with 0.63.0 among them. **Push
nothing.**

## M0-13 – M0-15 Approved; M0-16 (2026-12-05; one request with M0-12, by 2026-12-09)

M0-13 – M0-15 are **Approved** (`921aee4c`, pushed to `main` by its sha; green, run 47491530262;
`.git-exclude/reviewed/0.7.0-r0-m12-m15-review-result.md`). The architect's run on `921aee4c`: 2,657 tests in
`inklkunn-signer`, `inklkunn-core` and `inklkunn` pass on prikk 0.54.0 and 0.63.0.

**The dev team's check found that a closed `heads/main` misleads.** Writes are refused with *your role … does not include*,
and pages answer *There is no such view*.

**M0-15's two ways round** (a kill between `seal` and `verify`; a torn log) **are known limits**, not built against. Each
needs a second failure on top of prikk's defect, which M0-14 guards and 0.64.0 fixes. `RECOVERY.md` names them, a
sentence each.

### M0-16 — A closed view is read, never written (Medium: the UI misleads)

- **The rule,** as prikk itself does: inklkunn reads a closed view and its rules (by `--ref`), and never writes to one.
- **What follows, with no new message and no new refusal path:**
  - its pages are served;
  - the rules come from the closed default view's tip, and the authorizer decides as always;
  - *Accept* reaches M0-8's check and answers *history blocked* (503) or *view closed* (409);
  - proposals and comments work as for a wiki whose keys are missing.
- **First, say the size:** where a view's tip is resolved from the open list (`views()`, `tip_pair`, the rules' source).
  More than a small change in one or two places: stop and propose. The dev team's proposal (refuse with *history blocked*
  in `Ctx::refusal`) is the fallback.
- **The view list** does not show closed views in this round (a marker would be a new message). Say what showing them would
  need.
- **Tests:**
  - the built server by HTTP, for a closed `heads/main` and a closed side view;
  - the authorizer built with `.with_rules`, as the server builds it.
- **Words:** the guide's closed-branch bullets and M0-8's changelog entry.

### M0-12 — Unchanged

The four messages as the owner answers.

**Load:** M0-16 is prikk-facing, so five passes and the floor under rule 8, with 0.63.0 among them. **Push nothing.**

## M0-16 ruled again (2026-12-05; with M0-12, by 2026-12-09)

`d8757827` (`RECOVERY.md`: M0-15's two limits) is **Approved** and pushed to `main` by its sha; green, run 47495893150
(`.git-exclude/reviewed/0.7.0-r0-m16-review-result.md`).

**M0-16 as first ruled is withdrawn.** Serving a closed view would serve hidden text: RFC 006 D-8's *text at a view's tip
cannot be hidden* is kept by `tip_check` over open views only, and a hide made after a close is allowed (measured by the
dev team on the built server).

### M0-16 — The rules of a closed default view; the page of a closed view says it is closed

- **The rules only:** `ReadService::rules_of` reads a closed default view's governance files from its newest block. No
  `Tip`, and no page or file of a closed view. *Accept* then answers 503 `history-blocked`, and records (comments,
  decisions, hides, grants) work as with missing keys.
- **A closed view's page** shows *This view is closed* / *The view {view} was closed outside the wiki, so its pages are not
  shown* (status 404), not *There is no such view*. A missing view keeps the old words, and the API's *no open view* stays.
  The two new messages (`closed_view.heading`, `closed_view.body`) are in the owner's list. Build them as the owner
  answers, with M0-12.
- **A written rule beside `tip_check`:** inklkunn serves nothing of a closed view, and its hide rule looks at open views
  only; the two hold together. A test ties them: a closed view's page shows no text of it, also after a hide made while it
  was closed.
- **Tests:**
  - the authorizer with `.with_rules` over the real prikk;
  - the HTTP check by hand (a closed `heads/main`: *Accept* 503 `history-blocked`; a comment accepted; a page *closed*);
  - the rule's test.
- **Words:** the guide's closed-branch bullet and M0-8's changelog entry.
- **Not built:** closed views in the view list, and serving a closed view's pages.

**Load:** five passes and the floor under rule 8, with 0.63.0 among them. **Push nothing.**

**For RFC 013 (recorded):** how removal treats a closed view (rebuilt and closed again, or refused while one exists), and
whether the surviving-text check (`read/holders.rs`) counts closed views.

## The owner approved the six messages; where the owner's lists live (2026-12-05)

**Approved by the owner, 2026-12-05** (*"Reviewed and approved."*): all six in
`.git-exclude/tasks/owner/0.7.0-r0-naturalness-check.md`, as the architect proposed, with 閉じる kept.
- **M0-12:** the four `history_blocked` and `view_closed` texts, as that file's *Proposed* column says.
- **M0-16:** `closed_view.heading` and `closed_view.body`, as its last section says.

Build both in the one request due 2026-12-09.

**The owner's lists now live in `.git-exclude/tasks/owner/`** (the owner, 2026-12-05: too many subdirectories are noise).
`.git-exclude/ja-review/` is gone. Its files were moved there, and every reference was repointed. Write the next
*messages since* list there. Do not make the old directory again (your `tmp/dev/jadelta*.py` scripts still name it).

## M0-12 and M0-16 Approved; M0-17 – M0-20, the last of R-0 (2026-12-05; by 2026-12-09)

M0-12 and M0-16 are **Approved** (`be4aaef2`, pushed to `main` by its sha; green on its second attempt, run 47514037874 (the first failed in a flaky test: M0-20);
`.git-exclude/reviewed/0.7.0-r0-m12-m16-review-result.md`).
- The six messages are word for word as the owner approved them, checked by script against 0.6.0.
- The architect's run: 3,708 tests in `inklkunn-signer`, `inklkunn-core` and `inklkunn-web` pass on prikk 0.54.0 and 0.63.0.

### M0-17 — *Your role* is never the answer when the facts could not be read (Medium)

- **The root:** `Authorizer::write_refusal` begins `self.facts(…).ok()?`, so a failure to read the facts becomes *no
  reason*, and the page falls to `NotAllowed`. M0-8's closed default view and M0-9's cut chain are the same gap.
- **The rule:** *your role* only when the rules were read and deny. Otherwise, in an existing message:
  - known damage (`TrustChainDamaged`, a damaged marker): *the wiki needs recovery*;
  - else: *could not be done now*.
- Say if this tells an anonymous visitor more than the pages already do. If no existing message is true for a case,
  propose words for the owner.
- **Tests:**
  - the authorizer with `.with_rules` over the real prikk, with a cut chain at format 10;
  - M0-9's tests rebuilt on `.with_rules`;
  - the HTTP check by hand after a restart.

### M0-18 — A closed default view's remaining pages say *closed* (Low)

- Search, `/-/links/{title}`, the rule-change form, `/-/changes` and `/-/views` show the closed page with the approved
  messages. The sitemap answers a plain 404.
- The guide's *waiting does not help* goes.

### M0-19 — The hide form shows no false line (Low)

For `TipContent` and `TipUnresolved`, `tombstone/form.rs` no longer passes `NoSuchPart`'s message. No new words unless the
form needs a line; if it does, propose them.

### M0-20 — A flaky test in CI (Low)

`inklkunn-fetch`'s `the_real_curl_is_the_command_the_wrapper_runs_with_exactly_the_configured_ceiling` failed on GitHub
in two of the last three runs: on `8b79e11e` (documents only) and on `be4aaef2`'s first attempt (run 47514037874). It
failed on a different iteration each time, with `prlimit.args` empty (`[]`): the recording wrapper never ran. The rerun
passed, and it passes 5 of 5 here.

- **A likely cause, for you to confirm:** the test writes its wrapper script and executes it at once. Another test thread
  that forks at that moment holds the script's write descriptor, so the exec fails with *text file busy* (`ETXTBSY`)
  before the wrapper runs.
- **Find the cause, and make the test deterministic.** For example, write the script and close it before any spawn
  (a lock around write-then-exec), or retry the spawn on `ETXTBSY` in the test helper only. Say whether production code
  can meet the same race (the fetcher spawns `prlimit`, which the operator installs, so it should not).

**Load:** M0-17 is prikk-facing, so five passes and the floor under rule 8, with 0.63.0 among them. **Push nothing.**
After this request R-0 closes.

## M0-17 – M0-20 Approved; M0-21 and M0-22 close R-0 (2026-12-05; by 2026-12-09)

M0-17 – M0-20 are **Approved** (`baac6b55`, pushed to `main` by its sha; green, run 47528174700;
`.git-exclude/reviewed/0.7.0-r0-m17-m20-review-result.md`). The architect's run: the workspace on prikk 0.63.0, 4,857
passed; four crates on 0.54.0, 3,776 passed. **The boundary gate's exception** for the fetch tests' `settle` stands.

### M0-21 — A damaged chain's refusal says *could not be done now* (Low; the architect's ruling corrected)

*The wiki needs recovery*'s note (*being checked after an interruption … until the check is done*) is not true of a cut
chain, and no existing message is.
- `FactsUnreadable { damaged: true }` answers the *unavailable* pair (503; API `unavailable`), as `damaged: false` does.
- The log keeps `proposal.facts-damaged`, and the check flags the wiki.
- **Test:** the cut-chain test asserts *unavailable*, and the log word.

### M0-22 — Settle the six other test writers (Low)

- `inklkunn-signer` (`accept.rs`, `acceptance_kill.rs`, `creation_kill.rs`, `changed_outside.rs`) and `inklkunn-prikk`
  (`tests/driver.rs`, `tests/prikk_shapes.rs`).
- **One `settle` per crate,** in its `tests/support/`, not one per file. No gate change.
- Say whether a shared test-support crate would be cleaner; do not build one.

**Load:** five passes and the floor under rule 8, with 0.63.0 among them. **Push nothing.** **Then R-0 closes.**

**For the build's polish list (not R-0):** a waiting proposal's page on a wiki whose facts cannot be read shows no *Accept*
and no reason.

## M0-21 and M0-22 Approved; M0-23 (tests only) remains (2026-12-06; by 2026-12-09)

M0-21 and M0-22 are **Approved** (`b4a6f0a6` on `main`, the dev team's `dc338d2f` cherry-picked onto `eaa3392b`; `.git-exclude/reviewed/0.7.0-r0-m21-m22-review-result.md`; CI green, run 47584154002). R-0's product
work is closed. `proposal.facts_unreadable` (kind `proposal.facts-damaged` or `proposal.facts-unreadable`) is now logged
where the refusal is rendered; nothing had logged it before.

### M0-23 — One settled stand-in writer for the whole workspace (Low; tests only; the architect's M0-22 list was incomplete)

- **Unsettled writers remain** in `inklkunn-core` (`tests/acceptance.rs`, `tests/recovery.rs`, `tests/view_recovery.rs`)
  and in the unit tests of `inklkunn-signer`, `inklkunn-prikk` (`src/sandbox/tests.rs`) and `inklkunn`. The review result
  lists them. Confirm each, since some modes may be directories.
- **One function in `inklkunn-prikk`, behind `test-knobs`.** `inklkunn-core` and `inklkunn` may not spawn (LAY-3), and unit
  tests cannot reach `tests/support/`. Both crates already depend on `inklkunn-prikk`, and `TEST_ONLY_FEATURES` keeps the
  feature out of the shipped build. So there is no new crate and no new gate entry. M0-22's two copies go. `inklkunn-fetch`
  keeps its own `settle`.
- **If a gate objects,** stop and name the rule before any exception.
- **The API arm's test:** `FactsUnreadable`, with both values of `damaged`, gives `unavailable`.
- **Changelog:** M0-22's *every test … is settled* becomes true, and the entry says where the helper is.

**Load:** three passes: the floor 0.54.0, the shimmed 0.55.0 and 0.63.0. **Push nothing.** **Then R-0 closes.**

## M0-23 Approved: R-0 closed; prikk 0.64.0 and M0-24 (2026-12-06; by 2026-12-09)

M0-23 is **Approved** (`c6417dfb` on `main`, CI green, run 47650732932; `.git-exclude/reviewed/0.7.0-r0-m23-review-result.md`). There is one settled
stand-in writer, `inklkunn_prikk::test_support::write_stand_in` (`test-knobs`), with 39 writers converted. **R-0 is closed.**

**prikk 0.64.0** was released 2026-12-06 (asset sha256 `bf6cd986…`; ledger PK-56). The workspace on it: 4,855 passed, 4
failed, all from 0.64.0's fixes; the product is unaffected. CI stays on 0.63.0 until M0-24.

### M0-24 — Re-baseline on prikk 0.64.0 (Low)

- **Two tests rest on defects 0.64.0 fixed:**
  - `changed_outside.rs`, `a_left_out_edit_is_not_restored_over_*`: the left-out edit is fixed;
  - `current_branch.rs`, `a_closed_current_branch_is_said_and_the_way_out_works_*`: the plain switch away from a closed
    branch now succeeds.

  Each keeps its row on a prikk with the defect, and gains a row that pins 0.64.0's answer. A probe that needs the defect
  asks for a prikk below 0.64.0, and skips visibly when there is none.
- **Kill inside `mv` and `branch switch`** (0.64.0's `mv` takes the active lock, so a kill leaves it). Recovery clears the lock,
  and the wiki takes the next acceptance, on the floor and on 0.64.0. If it does not, stop and report before changing anything.
- **CI's test prikk to 0.64.0** (`bf6cd986c75440906bd8125325cc36b2c741f425b9cd067fb4e769de8b4c6909`), in `ci.yml` and
  `release.yml`. `release.yml` is approved on a rehearsal run.
- **Words:**
  - `worktree.rs`'s comment says what 0.64.0 fixed and what it does not;
  - a sentence that says the plain switch *is refused* says *before 0.64.0*.
- **Nothing else changes:** no new format, and the floor stays 0.54.0.

**Load:** five passes and the floor under rule 8, with 0.64.0 among them. **Push nothing.**

## prikk's reply of 2026-12-06: M0-24 gains one item (2026-12-06; by 2026-12-09)

prikk answered our letter of 2026-12-06
(`.git-exclude/upstream/prikk/receive/2026-12-06-reply-the-anchor-a-key-s-reach-and-a-closed-branch.md`; ledger PK-57).
- **The anchor:** an anchor may be at most one record behind the chain, the state a kill leaves between two appends. An
  emptied anchor passes only where the chain holds one record. The table row is recorded for prikk 0.65.0.
- **A key's reach:** a key adopted unsigned signs seals and closes branches, by design: whoever can run `trust maintainer
  add` can already write the repository. `trust maintainer list`'s sentence is corrected in 0.65.0. This is what
  `WHO_CAN_CLOSE` already says.
- **A closed branch:** through 0.64.0, `commit --ref` then `seal --ref` onto a closed branch opens it again. In 0.65.0 both
  refuse, and a new `branch reopen heads/<name>` opens one without changing files or history, under a maintainer key.

### M0-24 (f) — *prikk opens no closed one again* is not true (Low; words, and one measurement)

- **Where:**
  - `writes.rs`: `CurrentBranchClosed` for `heads/main`, and `ViewClosed`;
  - `docs/src/operator-running.md`: *A closed `heads/main` has no way back*, and *To have a closed view open again*.
- **Measure first, on 0.64.0:** a wiki whose `heads/main` (and, separately, a side view) is closed. Then do what prikk's
  way needs: an operator adopts their own maintainer key, and runs `commit --ref` and `seal --ref` onto the branch with a
  change. **What does inklkunn do then?** Read the next acceptance, `wiki recover --plan` and the check.
- **Then the words say what is true, and make no claim about prikk:**
  - the signer's sentences say that **inklkunn** closes no branch and opens none again;
  - the guide keeps the backup as inklkunn's way back, and says in one sentence why not prikk's seal, from what you
    measured;
  - prikk 0.65.0's `branch reopen` is not named until we use it.
- **Not now:** an inklkunn command that opens a view again. When prikk 0.65.0 ships `branch reopen`, the architect plans
  whether inklkunn offers one. It would need the wiki's maintainer key, which only inklkunn holds.
- **Tests:** any test that asserts the old sentences changes with them. No new behaviour.

**Recorded for RFC 013's threat model:** write access to a wiki's data directory is authority over its history. Anyone who
has it can adopt a key that signs and closes, and prikk confirms that this is by design. The data directory's permissions
are the boundary, and the threat model says so.

**A known limit until prikk 0.65.0:** a branch closed outside inklkunn **while** an acceptance is between its check and its
`seal` would be opened again by that seal. It needs an outside act on a running server, inside one acceptance. prikk
0.65.0's refusing seal closes it. Nothing to build; the measurement in (f) says whether that seal also stops the wiki.

## M0-24 Approved; M0-25 and M0-26 (2026-12-07; by 2026-12-10)

**M0-24 is Approved** (`3c83efe9` on `main`, CI green in run 47738357551; review result
`.git-exclude/reviewed/0.7.0-r0-m24-review-result.md`).
- CI's test prikk is 0.64.0, checked by the **archive's** hash `60256627…`. The handoff above gave the binary's hash by
  mistake; the ledger's PK-56 now gives both.
- The release rehearsal on `3c83efe9` is green (run 47708885956). Its gates ran the floor 0.54.0 and 0.64.0.
- The architect's signer pass on prikk 0.63.0: 449 passed, 0 failed. It ran the *before 0.64.0* side of the new assertions.
- Rulings on the request's five points: the sentence changes (M0-25); the temporary file is a product defect (M0-26); the
  archive's hash is right; no *below 0.64.0* probe, rightly; the rehearsal was the architect's.

### M0-25 — The closed-branch sentence names the way out that works on each prikk (Low; the operator's text)

- **Why.** The way out inklkunn names (move everything except `.prikk` aside, then switch) is refused by 0.64.0, where the
  plain switch works.
- **The sentence.** `SignerError::CurrentBranchClosed` (not `heads/main`) says: *run `prikk branch switch heads/main`
  there. If prikk answers that the switch is in the way of its files (prikk before 0.64.0), move everything except `.prikk`
  aside first, then run it again.*
  - Keep *stop the server*, *as the service's user*, and *keep what you moved*.
  - The guide's matching bullet says the same, in the same order.
- **Test.** `current_branch.rs` follows the sentence word for word on both answers:
  - before 0.64.0, the plain switch is refused and the move-aside works;
  - from 0.64.0, the plain switch works.

  Drop `assert_the_documented_way_out_works_only_before_0_64_0`.
- No catalogue entry carries the sentence, so the owner's list is unchanged.

### M0-26 — Recovery removes inklkunn's own temporary files and goes on (Medium; a crash needs the operator)

- **Why.**
  - `Applied::write` writes `.<name>.inklkunn-tmp-<pid>` beside each file and renames it. A kill between the two leaves it.
  - Recovery then reads it as a path `repo_path` refuses, and stops, flagged.
  - Every acceptance writes through `Applied::write`, so this is wider than `branch switch`.
- **The rule.**
  - Before recovery reads or restores the worktree, it removes every file in the wiki's worktree named exactly
    `.<name>.inklkunn-tmp-<digits>`, with `<name>` not empty.
  - It decides on the lease record's word, as it does for locks: no PID is checked (PL-8).
  - Each removed path goes into the recovery record and the log.
  - Any other dot path still stops, as now.
- **Measure first, and say:** what `worktree-status` and `commit` make of such a file, on the floor and on 0.64.0. If a
  later `commit` could record it, say so before building.
- **Tests:**
  - the exact shape is `Recovered`, the file gone and named in the record;
  - near shapes (`.Home.md.inklkunn-tmp-x`, `.Home.md.tmp-1`, `..inklkunn-tmp-1`) stop as today;
  - the `branch switch` and `mv` kill rows require `Recovered`;
  - if the matrix has no step inside `Applied::write` (after the temporary is written, before the rename), add one.
- **Words:** `RECOVERY.md` says that recovery removes inklkunn's own temporary files, and names the shape.

**Load:** M0-26 is prikk-facing: five passes and the floor under rule 8, with 0.64.0 among them. **Push nothing.**

**Recorded for RFC 013 (from (f)):** a block sealed under an adopted key that no proposal made is not noticed on
`heads/main`. The wiki is not flagged, signs on top of it and serves its text. inklkunn knows every block it sealed, and
removal rebuilds history from them. RFC 013 decides whether the rebuild, and the check before it, refuse history that
inklkunn did not seal.

## M0-25 and M0-26 Approved; M0-27 (2026-12-07; by 2026-12-10)

**M0-25 and M0-26 are Approved** (`946938f4` on `main`, CI green in run 47832313585; review result
`.git-exclude/reviewed/0.7.0-m25-m26-review-result.md`).
- They were pushed as your three commits cherry-picked onto the architect's `91ef3df9`: **run `git rebase origin/main`.**
- **Why there:** the first rehearsal on `542c757d` failed only at `cargo deny`, after every test had passed.
  - Two advisories against `serde_json` 1.0.154 came out today: RUSTSEC-2026-0649 and RUSTSEC-2026-0650.
  - The architect bumped the lock alone to 1.0.157 (`91ef3df9`). The second rehearsal, on `946938f4`, is green (run
    47823996271).
- The architect's signer pass on prikk 0.63.0: 453 passed, 0 failed.
- **Rulings on the request's points:**
  - **1:** right to say that a later `commit` would record the temporary file, and right to build anyway.
  - **2:** the trail and the sentence are the record.
  - **3:** the method is right; its default is not (M0-27 (a)).
  - **4:** the `test-knobs` hold is accepted.

### M0-27 — Two small hardening steps (Low; no behaviour change on the product path)

- **(a) Fail closed.**
  - `Recover::remove_own_temp_files`'s default returns `RecoverError::Unavailable("this signer cannot remove its
    temporary files")`, as every other default on the trait refuses.
  - Each test `Recover` that runs the `restore-worktree` step delegates, or says `Ok(Vec::new())` explicitly.
  - Test: a `Recover` that keeps the default stops at `restore-worktree` with that sentence, and removes nothing.
- **(b) Read everything, then remove.**
  - `remove_own_temps` walks the whole worktree first, collecting the exact-shape files, and removes them only after the
    walk has succeeded.
  - A path that cannot be read then stops the step with **nothing removed**. On a remove failure, the error names the
    paths already removed.
  - Test: one exact-shape file and one unreadable directory give `Err`, and the file is still there. Skip the test as root.
- **(c) Words:** rewrap the closed-branch bullet in `operator-running.md`; its line 155 is 199 characters.

**Load:** this is not prikk-facing, so three passes, the floor among them. **Push nothing.** prikk 0.65.0 (released
2026-12-07) is being measured by the architect; if it needs a re-baseline, that comes as its own section below, and you
may take both in one request.

## prikk 0.65.0: M0-28, the re-baseline (2026-12-08; by 2026-12-10, with M0-27)

prikk 0.65.0 was released on 2026-12-07 (prikk's letter of that day; ledger PK-58).
- **The asset:** `prikk-x86_64-unknown-linux-gnu.tar.gz`, checked against its `.sha256`.
  - The **archive's** sha256, which CI checks: `a3829c019ffb9ef152bdf319614ab7d6c41f8bfad0c8af06dbd93c75fdf74a4c`.
  - The binary's: `255a25d2b03ce5218b94b06e2ce891a0732ee8f7372d491d46ad2db64b413113`.
  - The owner's installed `prikk` is another build (`6e498ad2…`): test with the asset.
- **The architect's measurement on `946938f4`:** the signer 453 passed, the workspace 4,864 passed, 0 failed.
- **What changed that touches us:**
  - `commit --ref`, `seal --ref`, `merge --into` and `branch create` onto a closed branch now refuse before their first write:
    *precondition not met: <ref> is closed; `prikk branch reopen <ref>` opens it again*.
  - The acceptance finds a closed branch or view before it commits, by calls whose words did not change, so no test meets the
    new sentence.
  - Only a branch closed from outside **between the check and the seal** meets it. That branch now stays closed (0.64.0 opened
    it again: the known limit in M0-24 (f)). But `refused()` in `writes.rs` reads it as a plain `Refused`, carrying prikk's
    advice to `branch reopen`, which inklkunn never relays.

### M0-28 — The signer reads 0.65.0's closed-branch refusal for what it is (Low; CI and one matcher)

- **(a) CI's test prikk is 0.65.0.**
  - In `ci.yml` and `release.yml`: `PRIKK_TEST_VERSION` and `PRIKK_TEST_SHA256_X86_64` (the archive's hash above), and the
    comments that name the version.
  - Then `EXPECTED_SKIPS` as the shimmed run counts it.
  - `RELEASING.md` and the changelog.
- **(b) Measure first, on 0.65.0, and say:**
  - what `commit --ref` and `seal --ref` print, onto a closed view and onto a closed `heads/main`, whole;
  - whether `commit --ref heads/main` is refused while the **current** branch is another, closed one.
- **(c) One more exact matcher.**
  - Where the **first line** is that sentence from its start, with the ref one word beginning `heads/`:
    - for `heads/main`, it is the closed-`heads/main` error the signer already has;
    - for any other view, it is `ViewClosed`.
  - Exact like its two siblings: a line that only holds the words, or a later line, is not it.
  - prikk's *`branch reopen`* advice is never in what inklkunn says.
- **(d) Tests.**
  - The matcher's unit test, as for `closed_view`.
  - A real-prikk row on **0.65.0 and newer** (the first such prikk on PATH; it skips on an older one):
    - close a view with prikk itself, then run the signer's own `commit` for it, past the acceptance's check;
    - the answer is `ViewClosed`, the branch is still closed, and the error's text has no *reopen*;
    - the same for `heads/main`, with its sentence.
- **Not now:** no inklkunn reopen, and no `branch reopen` in any sentence (the 0.8.0 plan decides, with the floor).

**Load:** prikk-facing: five passes and the floor under rule 8, with 0.65.0 among them. **Push nothing.** One review request may
carry M0-27 and M0-28. The architect runs the rehearsal (`release.yml` changes).

**For the 0.8.0 plan (the architect's, to the owner):**
- move the floor: 0.65.0 makes a closed branch's hold real, and removes most of the version branches;
- whether inklkunn offers a reopen; it needs the wiki's maintainer key, which only inklkunn holds.

**For our next prikk letter (bundled, not now):** JSON forms for `commit` and `seal`, the two writers whose refusals we read
by their words. **For RFC 013:** writers still build on history whose signer was removed; `verify` after a `trust maintainer
remove` is the check (PK-58 (f)).

## M0-27 and M0-28 Approved; M0-29 (2026-12-08; by 2026-12-10)

**M0-27 and M0-28 are Approved** (`3f119299` on `main`; review result `.git-exclude/reviewed/0.7.0-m27-m28-review-result.md`).
- CI's test prikk is 0.65.0, checked by the archive's hash `a3829c01…`.
- The release rehearsal on `3f119299` is green (run 47942378201).
- A write that names a closed ref is read exactly (`closed_ref`), and prikk's advice to reopen is never relayed.
- Recovery's sweep fails closed and reads everything before it removes.
- **Rulings:** point 1 changes (M0-29 (a)); points 2 – 5 are right as built.
- **A correction:** the RFC 013 note is not closed by 0.65.0. It refuses a seal onto a **closed** branch, but a block sealed
  under an adopted key onto an **open** `heads/main` still goes unnoticed (PK-58 (f)).

### M0-29 — Two sentences (Low; words only)

- **(a) `heads/main`, closed, is not called current.**
  - For `heads/main`, `CurrentBranchClosed`'s opening says *`heads/main` was closed outside inklkunn, and inklkunn closes
    no branch.*, without *the repository's current branch*. 0.65.0 makes a closed `heads/main` that is not current
    possible, and the sentence must be true there too.
  - The other branch's sentence is unchanged.
  - The tests that assert the old opening follow it. The real-prikk M0-28 row asserts the new one where `heads/main` is
    not current.
  - The variant's doc says it is also the answer for a closed `heads/main` that is not current.
- **(b)** In `operator-running.md`, drop *(whether it should is a decision for a later release)*: the guide states what is,
  not our plans.

**Load:** three passes, the floor and 0.65.0 among them. **Push nothing.**

## M0-29 Approved; M0-30 (2026-12-08; by 2026-12-10)

**M0-29 is Approved** (`0eed7c79` on `main`; review result `.git-exclude/reviewed/0.7.0-m29-review-result.md`).
- A closed `heads/main` is no longer called the current branch.
- The guide states what is, without our plans.

**Point 1, the flake:** the `branch switch` *inside* kill row failed once in a 0.65.0 pass, reproduced 1 in 40 under load.
- The kill landed inside prikk's own materialization of the switch, and recovery stopped at `interrupted-state`: the
  designed, safe stop.
- **Ruled: option (b), made exact.** The row accepts that stop only where prikk itself witnesses the interrupted
  materialization, and requires `Recovered` otherwise.

### M0-30 — The `branch switch` *inside* row accepts prikk's interrupted materialization, and only that (Low; tests only)

- **Before recovery,** the row reads prikk's own witness: the `status` sentence, or the `.prikk/worktree.marker` and
  `worktree.provisional` pair. Choose what holds on the floor and on 0.65.0, and say which.
- **With the witness:**
  - the plan and the run end at `STOP interrupted-state`;
  - the wiki stays flagged;
  - the history and the worktree are as the kill left them;
  - no `recovery-temp-file-removed` record is written;
  - one printed line names the state. It is not a skip line, and is not counted.
- **Without it:** `Recovered`, as now. A stop without the witness fails.
- **Only this row.**
- **Measure, and say:** does the reproduction (five rounds of eight) reach the state on the floor 0.54.0 and on 0.64.0, and
  in what words? If the floor's witness differs, read each version's own.
- **Tests:**
  - the *interrupted* branch, driven by a repository made as you kept it;
  - a mutation (the witness check always *yes*) seen to fail the row.

**Load:** prikk-facing: five passes and the floor under rule 8, with 0.65.0 among them. The reproduction counts as one run.
**Push nothing.**

**For the 0.8.0 plan (the architect's):** whether recovery finishes an interrupted switch that the signer itself started,
under its lease. prikk 0.65.0 names its own way: move aside the files it names, then switch again. Weighed with the floor.

## M0-30 Approved: the chain after R-0 is closed (2026-12-08)

**M0-30 is Approved, with no finding** (`10c7762b` on `main`; review result `.git-exclude/reviewed/0.7.0-m30-review-result.md`).
- The release rehearsal is green (run 48052219442).
- The `branch switch` *inside* kill row accepts `interrupted-state` only where prikk's own `status --format json` carries
  `interrupted_materialization`, the word recovery itself reads. Otherwise it requires `Recovered`.
- A driven test makes that state on every run. Every version reaches it when the kill lands inside the materialization.

**The maintenance chain that followed R-0 (M0-24 – M0-30) is closed.** Nothing is open in this handoff for the dev team.
The next work is **R-3**, the handoff that follows RFC 013 and the owner's rulings (0.7.0 plan §5 – §6, target 2026-12-11).
