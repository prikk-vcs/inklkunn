# prikk 0.73.0's `log`: ask for the positions by name — Developer Handoff v1 (RFC 010)

| | |
|---|---|
| Document | What inklkunn must do so that it keeps reading `log` on prikk 0.73.0 and later (ledger PK-68), before 0.7.0 is cut. |
| Status | Written by the architect 2026-12-30. **Assignable after R7-4 and R7-5** (`.git-exclude/reviewed/0.7.0-candidate-review-result.md`). Before R7-6, or with it. About half a dev day. |
| Basis | prikk's letter `.git-exclude/upstream/prikk/receive/2026-12-30-log-can-leave-out-blocks-three-questions.md`; our answer `.git-exclude/upstream/prikk/send/2026-12-30-re-log-three-answers-and-one-ask.md`; prikk's reply `.git-exclude/upstream/prikk/receive/2026-12-30-log-is-decided-and-positions-is-your-list/README.md` with its documents in `log-documents/`. |
| Audience | the dev team |
| Scope | the arguments of inklkunn's three `log` calls, chosen by the running prikk's version; tests; one CHANGELOG line. Nothing that reads the document changes. |
| Handback | `.git-exclude/review-requests/0.7.0-prikk-log-positions-review-request.md`. It may share R7-6's request, with P73's commits first. |

## What prikk decided (owner-approved for 0.73.0; not built yet)

- **Plain `prikk log` lists the history** from the newest block back to the root. Its JSON is **`log-report-v2`**:
  - the four position fields (`ref_state_id`, `previous_ref_state_id`, `update_seq`, `required_attestation_count`) are
    gone from each entry;
  - each entry has a new `mainline_parent_id`;
  - the document has a new `position`.
- **`prikk log --positions` lists what `log` lists in 0.72.0.** Its JSON is **`log-report-v1`, unchanged**. prikk
  compared the bytes with 0.72.0's for a branch, a received branch, a tag, and a branch closed and reopened.
  - It takes `--ref`, `--limit` and `--format json`.
  - With `--paths` or `--after` it is a usage error.
- **On 0.72.0 and older, `--positions` is unknown and refused** (exit 2).
- **prikk does not tag 0.73.0 until we tell them that inklkunn reads its candidate.** They tell us the day the candidate
  exists.

**What happens today on 0.73.0:** every `log` answer is refused, because `log-report-v2` is not the schema we pin. It
fails closed, but the history pages, the reconciliation, the recovery windows, acceptance's tip read, the signer's
`tip`, and every removal plan stop.

## What the architect checked

- **The `log` calls in the tree:**
  - `crates/inklkunn-prikk/src/driver.rs`, `history()`: `log --ref <view> --limit N --format json`;
  - `crates/inklkunn-signer/src/writes.rs`: two calls (`tip`, line ~1836, and the windowed read, line ~1966), the same
    shape.
  
  None uses `--paths` or `--after`.
- **Both callers know the running version:** the driver through `running()`, and the signer through `tool_version`.
- **prikk's documents** (checked with `python3 -I`):
  - `bob-positions.json` and `reopened-positions.json` are `log-report-v1`, with every field our `HistoryBlock`
    requires, of the right type;
  - the five `*-history*.json` and `*-by-block-id.json` documents are `log-report-v2`, with no position fields;
  - `reopened-positions.json` lists three entries at one block (made, closed, reopened). Our removal reader keeps these
    as entries (`read_whole`'s `again`).

## P73-1 — The arguments, chosen by version, in one place

- **One constant beside `FIRST_READER`:** `FIRST_POSITIONS = (0, 73, 0)`, *the first prikk whose plain `log` is not
  the list of positions*.
- **One function in `inklkunn-prikk`** builds the `log` arguments for a view, a limit and the running version. It adds
  `--positions` right after `log` from `FIRST_POSITIONS` on. All three calls use it: the driver's and the signer's two.
  No call site spells `log`'s arguments any more.
- **A version the driver cannot read** (`running()` is `None`) gets today's arguments.
  - A `log-report-v2` answer is then refused as an unsupported schema, exactly as now: fail-closed.
  - Do not retry with the other form: nothing is guessed from an answer.
- **Mark it transitional:** a comment says that the branch for prikk below 0.73.0 goes when the floor reaches 0.73.0.
  It goes on the 0.8.0 list beside the floor move.
- **The cost table** (`signer/src/cost.rs`) matches `["log", ..]`, so `--positions` after `log` changes nothing there.
  Add the case to its test.

## P73-2 — Tests

1. **A unit test of the arguments:**
   - 0.54.0 and 0.72.0 give today's;
   - 0.73.0 and a later one (0.80.1) give `--positions` right after `log`;
   - an unreadable version gives today's.
2. **A stand-in prikk** (the existing `test_support::write_stand_in`) that says it is 0.73.0:
   - it refuses `log` without `--positions` by printing a `log-report-v2` document (prikk's `bob-history.json`);
   - with `--positions` it prints prikk's `bob-positions.json` (v1).
   - The driver's `history()` and the signer's `tip` both read the v1 document.
   - **The mutation:** the flag never added. The read is refused as an unsupported schema, and the test fails.
3. **The documents as test data:** copy prikk's `bob-positions.json`, `reopened-positions.json` and `bob-history.json`
   into the prikk crate's test data, with a line naming where they came from (prikk's trial version, 2026-12-30). A
   parse test reads both v1 documents into `History`, and refuses the v2 one with the schema error.
4. **No CI change.** No released prikk has `--positions`. The real measurement is the architect's, on the candidate
   (P73-3).
5. **`EXPECTED_SKIPS`:** the new tests need no prikk on `PATH`, so it should stay 564. The rehearsal measures it.

## P73-3 — On the 0.73.0 candidate (the architect)

When prikk says the candidate exists, the architect:
- runs the release rehearsal of `main` with the candidate as the test prikk;
- probes `log --positions` against 0.72.0's `log` on a view made by `branch create`, a closed view and a reopened one;
- then drafts the owner's short letter: *inklkunn reads the candidate*.

prikk tags 0.73.0 only after that. CI's test prikk moves to 0.73.0 when it is released, in a maintenance round of its
own.

## P73-4 — The CHANGELOG

One line in the 0.7.0 section: inklkunn asks prikk 0.73.0 and later for the list of positions by name, so its history
reads keep working when prikk's plain `log` changes. **Live:** the arguments of `log` on 0.73.0 and later; nothing on
the prikk versions released so far.

## Not in this handoff

- **Reading `log-report-v2`** (the whole line, `mainline_parent_id`). That is the 0.8.0 list, with the floor move. The
  removal still needs the positions for its state map, so v1 stays whatever 0.8.0 adds.
- `log --ref <block>`: the driver refuses a block id itself, as now.
