# inklkunn

[![CI](https://github.com/prikk-vcs/inklkunn/actions/workflows/ci.yml/badge.svg)](https://github.com/prikk-vcs/inklkunn/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Rust 1.89+](https://img.shields.io/badge/rust-1.89%2B-orange.svg)](Cargo.toml)

**A wiki whose every page has a signed, verifiable history — built for inclusion and shared knowledge.**

*inklkunn* (Norwegian *inkludering* + *kunnskap*: inclusion, knowledge) is a wiki engine whose storage is
the [prikk](https://github.com/prikk-vcs/prikk) patch-theoretic version control system. Changes are
proposed, reviewed and accepted; what is accepted is sealed into a history anyone can verify; what the
reader is told about that history is never more than what was checked.

## Overview

inklkunn is a Rust service with a web interface. It reads and writes
[Portable Wiki Markdown](https://github.com/kos-commons/wiki-commons) (wiki-commons' profile: free links,
embeds, block identifiers, tags, callouts, directives), keeps each wiki as a Portable Wiki Bundle in a prikk
repository, and signs on the wiki's behalf with per-wiki keys it holds. It is designed to run alone and,
later, as a module of the [planeter](https://github.com/prikk-vcs/planeter) forge.

**Status: 0.6.0 (attachments served, backup and restore, an operator's guide) is the latest release; 0.7.0 (the operator's
permanent removal of hidden content, and the deletion of an account) is the candidate in preparation and is not released.** Read [`CHANGELOG.md`](CHANGELOG.md) for what each release holds and what to do before upgrading, and
[`docs/src/operator-guide.md`](docs/src/operator-guide.md) before running a server (it is for evaluation and private deployments).
See [`docs/STATUS.md`](docs/STATUS.md) for the read-first brief, and [`ROADMAP.md`](ROADMAP.md) for where it goes.

## Why

- **Honesty about trust.** A wiki should be able to say *this page's history is signed and verifies*, and
  should say *could not be checked now* when it cannot. inklkunn's vocabulary has exactly those words.
- **Inclusion by design.** Proposals, review and acceptance are the normal path for everyone, with
  attribution to proposer and acceptor on every change; the default view shows little, and every
  pattern comes from a published guideline ([wiki-commons](https://github.com/kos-commons/wiki-commons)).
- **Portable knowledge.** Pages are plain Markdown files in a documented bundle. Export is the repository.

## Quick start

To build and test (running a server also needs a key store and the operator's secret file: see the operator notes in
[`SECURITY.md`](SECURITY.md) and [`docs/KEYS.md`](docs/KEYS.md)):

```sh
# prerequisites: Rust 1.89+, prikk 0.54.0 or later on PATH (tested up to 0.72.0), bubblewrap (bwrap), prlimit (util-linux)
# (a wiki created under prikk 0.57.0 is format 8 and prikk 0.55.0/0.56.0 refuse it: SECURITY.md)
# (on prikk 0.66.0 and later a key retirement is refused, and a wiki that already retired a key needs a prikk below
#  0.66.0 until inklkunn 0.8.0: docs/KEYS.md)
cargo build --workspace --locked
cargo test --workspace --locked          # prikk-dependent tests self-skip with a visible line without prikk
```

## Design notes

- **One storage boundary.** `inklkunn-prikk` drives the prikk CLI's `--format json` read verbs through
  bubblewrap, pinned to a floor version and to each report's `schema_version`; the repository is bound
  read-only. Only `inklkunn-signer` runs a write verb or touches a key; a CI gate enforces both.
- **Pure markup.** `inklkunn-markup` does no I/O; wiki-commons' conformance corpus is its acceptance test.
- **Default deny.** One `authorize()` is consulted on every path. It loads the wiki's visibility and the
  caller's role itself, fails closed, answers the same for a wiki that is restricted and one that does not
  exist, and records every consequential decision before allowing it. Each route is declared in one table
  with the action that guards it, or as public with a reason.
- **Measured dependencies.** Every crate enters with its measured cost, license and advisory state
  ([`docs/dependency-policy.md`](docs/dependency-policy.md)); upstream behaviours we rely on are a ledger.

## More detail

- [Status brief](docs/STATUS.md) · [Roadmap](ROADMAP.md) · [RFCs](rfcs/README.md)
- [Project charter](docs/src/inklkunn-00-project-charter.md) · [Requirements](docs/src/inklkunn-01-requirements-spec.md) ·
  [External design](docs/src/inklkunn-02-external-design.md) · [Threat model](docs/src/inklkunn-03-threat-model.md) ·
  [Internal design](docs/src/inklkunn-04-internal-design.md)
- [Upstream and re-baseline](docs/UPSTREAM.md) · [Releasing](docs/RELEASING.md) · [Security policy](SECURITY.md)

## License

Apache-2.0. Author: nabbisen.
