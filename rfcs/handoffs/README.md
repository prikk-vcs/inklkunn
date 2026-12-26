# inklkunn handoffs — structure, storage and status

Companion execution documents to the RFCs, per the 5-folder lifecycle
([`../done/000-rfc-lifecycle-policy.md`](../done/000-rfc-lifecycle-policy.md)). An RFC defines and justifies a
change; a **handoff** directs its implementation and must not silently redefine its RFC. If handoff work finds a
design conflict, the RFC changes first, then the handoff.

## Layout and naming

- One directory per RFC: `NNN-slug/`. **Every handoff implements an RFC.** A follow-on handoff of a done RFC lives
  in that RFC's directory and is listed in the RFC's Status as deferred or follow-on work.
- Files: `<slug>-handoff-vN.md` (the handoff), `<slug>-review-request*.md` (the implementer's package back),
  `t<N>-*.md` (task-level records such as measurement reports). **A v2 supersedes a v1 and both stay**: the v1
  keeps the reasoning that the measurement overturned.
- Every handoff opens with the header table (Document · Status · Basis · Audience · Scope) and has three fixed
  parts: **the task breakdown in build order** (`T1…`, each with purpose, applicable RFC decisions, change scope,
  non-change scope, required tests), **the QA checklist** drawn from the RFC's acceptance criteria, and **the
  definition of done and handback** (which gates, which evidence, what the review request must contain).
- Evidence is by reference: commit hashes on `main`, CI run ids, gate outputs quoted with their exit codes. A claim
  without a reference is not evidence.

## State of handoffs

A handoff has no state of its own: it inherits its RFC's. **The RFC index ([`../README.md`](../README.md)) is the
single source of truth.** Under an RFC in `proposed/` a handoff is **not startable**; under `accepted/` it is
assignable; under `done/` it is history. A handoff may additionally name a prerequisite handoff that must have
landed and been approved first (RFC 002's names RFC 001's).

## What a review request carries back

**Where it lives (since 2026-10-28; results since 2026-10-29):** review requests are private files in
`.git-exclude/review-requests/` (named `<NNN>-<handoff slug>-review-request.md`), and the architect's result for each is a
private file in `.git-exclude/reviewed/` (named `<NNN>-<handoff slug>-review-result.md`), like the upstream
correspondence; the outcome and every correction that binds future work are folded into the committed record
(the RFC's Status, a corrections handoff or a dated note in the handoff, `docs/STATUS.md`). A handoff that still says
"beside this file" means that folder.

The implementation summary; the commits (hash → what landed); every gate with its command and exit code,
the local checks of the changed crates with the heat guard's cost line (rule 4 below); the whole-workspace runs **with**
prikk on PATH and **with prikk shimmed off PATH** come from the architect's release rehearsal of the handed-back sha, not
from a local run (since 2026-12-26); the dependency-tree
delta with `cargo deny` and `cargo audit` results when a manifest changed; deviations from the handoff and why;
known limitations; open questions for the architect. The architect answers *Approved*, *Conditionally
Approved*, *Corrections Required*, *Design Reconsideration Required*, *Requirements Clarification Required* or
*Owner Decision Required*.

## Local machine load (owner, 2026-11-28; aligned with the owner's machine-wide rules 2026-12-26; binding on the dev team and the architect)

The owner's machine runs every local build, test, soak and mutation of this project, and other projects' too. **Its heat
is a cost, like the budget,** and a long run at full load is not acceptable. These rules follow the owner's *Local
Machine Resource Rules*, which every project on the machine keeps. On that machine (32 cores):
1. **Through the heat guard, a quarter of the cores, at the lowest priority.** Every heavy local run (a build, a test
   pass, a mutation, a soak) goes through `.git-exclude/tmp/heat-guard.sh <command>`. The guard:
   - runs with `CARGO_BUILD_JOBS=8` and `RUST_TEST_THREADS=8`, under `nice -n 19` and `ionice -c 3`;
   - pauses the run at 85 °C and resumes it under 70 °C;
   - prints the run's duration and peak temperature.
2. **Start on the load average.** The guard waits while the 1-minute load average is above half the cores (16), the
   sign that another project or team member is building. Waiting for *no* `cargo` process at all is not the rule (it
   starved this project's runs: 2026-12-07, 2026-12-26). Never start two of this project's heavy runs at once, in any
   worktree or agent. Passes against several prikk versions run one after another.
3. **One target directory per tree, reused.** Each worktree that gives evidence keeps its own `CARGO_TARGET_DIR` and
   reuses it from run to run, so it never rebuilds from nothing. **Never share one target between worktrees:** a
   shared target once gave a stale build its evidence (corrected 2026-11-29). Remove a target only for a stated
   reason, and remove a worktree's target with the worktree.
4. **Locally, run what the change touches and what CI cannot run, and no more.**
   - **Local evidence:** `cargo fmt --all --check`; `clippy`, the tests and `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`
     of the changed crates (the rehearsal's gates stop on a broken doc link before the shimmed run: 2026-12-27).
   - **Also local, because CI does not run them:** the named mutations, the older-prikk passes (0.57.0, 0.58.0) for a
     change to prikk-facing code (`inklkunn-prikk`, the signer, recovery, the kill matrix), and the kill rehearsals.
   - **Never run the whole workspace suite locally** when a CI run gives it on the same commit. The architect pushes
     each handed-back sha to a `rehearse-<x>` branch and runs the release rehearsal. That covers `fmt`, `clippy`, the
     workspace with the floor and the test prikk, the shimmed run counted against `EXPECTED_SKIPS`, and `cargo deny`.
     The review waits for it to be green.
5. **Mutations are the ones the handoff names,** each run against its own test, never a whole-crate mutation sweep.
6. **Soaks and kill matrices are bounded:** at most 30 runs locally, under rules 1 and 2. A longer soak is asked for
   in the request, with its reason, before it runs.
7. **Say the load in the request:** which local runs went through the guard, each with the guard's last line (duration,
   time paused, peak temperature).
8. **Compile the whole workspace before a merge** (2026-12-01). An agent that worked on some crates runs `cargo check --workspace
   --all-targets` (compile only, through the guard) before its work is merged. A shared test double in another crate is then
   caught before the full run, not by it.

An independent reviewer or a subagent follows the same rules, and the architect's gates (`gates.sh`) apply them.
