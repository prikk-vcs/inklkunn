# Releasing inklkunn

Releases are **bare version tags** (`X.Y.Z`); `release.yml` does the rest, with no manual step. The owner
authorizes a release and the architect tags it (the project rules). Every commit and tag is signed by the owner's
git configuration (OpenPGP), so a reader can check a tag by hand (below); CI does not re-check it, and the built
artifacts carry GitHub's keyless provenance attestations (owner, 2026-10-29). Until 1.0 the
minor version moves at each milestone (roadmap §milestones) and the patch version for fixes. Nothing is
released from M0; this document exists so that the first release is a rehearsed act, not a first attempt.

## Before the tag (the release-candidate commit)

1. **The gates are green on `main`** for the exact commit: `ci.yml` (build, MSRV, supply chain) and the
   gates as tests (`cargo test --workspace --locked`), run twice: with prikk on `PATH` (the floor first, the
   test-only prikk second; see below) and with prikk shimmed off. The first run fails if a test that needs the
   test-only prikk printed its skip line (`skipping: prikk 0.57.0 or newer not found`, or `skipping: no prikk
   older than 0.57.0 (and at the floor) found`); the second fails unless exactly `EXPECTED_SKIPS` tests printed
   `skipping: prikk not on PATH`. A prikk-dependent test added or removed moves that number in `ci.yml` and
   `release.yml` together.
2. **A fresh advisory database on the exact commit**: `cargo audit` and `cargo deny check` locally after
   `cargo audit fetch`; the result goes into the release notes' supply-chain line.
3. **The pins reviewed**: `pin-check` passes (actions by SHA, images by digest, runners named, the
   toolchain and the supply-chain tools pinned, every install of the pinned compiler naming the components
   `rust-toolchain.toml` names, `rust-toolchain.toml` equal to the compiler the workflows install, the MSRV job
   equal to `rust-version` and naming it on every command, every job with a `timeout-minutes`, the rehearsal
   guard exact); `floor-check` passes (one prikk floor and one set of asset checksums; the test-only prikk
   recorded once, with its own checksum, installed first so that it comes after the floor on `PATH`, and in no
   floor or image; the corpus digest).
4. **`CHANGELOG.md`**: the release's entries move under `## [X.Y.Z] — YYYY-MM-DD`, after a lead a reader needs and the line
   `The entries below are in the order the work landed.`; an empty `## [Unreleased]` stays above it. The GitHub release's
   body is that lead and a link to the whole section at the tag (`.github/release-notes.sh`; a release body holds at most
   125,000 characters, and 0.2.0's section alone is longer); the gates job checks it exists and fits before anything is
   built or published (the brackets in the heading matter).
5. **Versions**: `Cargo.toml`'s workspace version is `X.Y.Z`, and so is the `version = "…"` beside every
   intra-workspace `path` dependency (cargo-deny's wildcard rule wants one; `grep -rn 'version = "' crates/*/Cargo.toml`), **except a
   crate's dev-dependencies on itself, and `inklkunn-signer`'s on `inklkunn-core`**: those carry no `version` on purpose. Cargo keeps a
   dev-dependency that has a version in the published manifest, and a crate that names itself, or a crate that depends on the one that
   depends on it, cannot then be published (`no matching package named …`); without a version cargo drops the line when it packages.
   `deny.toml`'s `allow-wildcard-paths` covers them, so the wildcard rule is not loosened for normal dependencies;
   `README.md` and `docs/STATUS.md` say so. **`wiki-commons.yaml`** (the self-assessment, RFC 007 D-10) carries the same version in
   `subject.version`; `crates/inklkunn-core/tests/self_assessment.rs` fails until it does. At a release the architect also
   re-reads every `partial` and `no` in it (and every `yes`) against what the release now does.
6. **Dry run**: `release.yml` in rehearsal mode (`workflow_dispatch`, `mode: rehearsal`) on the candidate
   commit; it builds everything, attests under a rehearsal label and pushes only the throwaway image
   package; the real image name is never touched (the `pin-check` test proves the guard). In the `image` job's
   rehearsal steps (amd64) it also runs **`scripts/rehearse-operations.sh` against the image it built**, with a pinned
   `age` (`AGE_VERSION`, `AGE_SHA256_X86_64`): a backup piped through `age` into a fresh volume, a restore killed with
   SIGKILL mid-way and run again, and `serve` on the restored volumes (N-12). The script runs on a machine too:
   `INKLKUNN_BIN=<binary> INKLKUNN_FLAGS=--dev-unconfined bash scripts/rehearse-operations.sh`, with prikk and `age` on `PATH`.

## The tag (the architect, once the owner has authorized the release)

When `main` has moved past the candidate, the release is cut from a branch `release/X.Y` at the candidate; the version
and CHANGELOG commit lands there, the rehearsal runs there, and the branch is merged back into `main` afterwards (the
release's entries under its heading, everything newer under `[Unreleased]`).

```sh
git tag -s X.Y.Z <release commit> -m "inklkunn X.Y.Z"   # signed by the owner's git configuration
git push origin X.Y.Z
```

A tag whose version differs from the workspace version fails the gates job before anything is built. **The rehearsal
does not run the tarball's and the per-architecture images' attestation steps** (they need a tag push), so the first tag
run is their first run: watch it. The joined image's attestation does run in the rehearsal, against the throwaway
package's list (`inklkunn-rehearsal:rehearsal`), and only there. If a
tag run fails before anything is published (no GitHub release, no image under the real name, no crate), the tag may
be moved to the fixed commit, with the owner's agreement, and the move recorded in `docs/STATUS.md`. Once anything is
published, a fix is a new patch release, never a moved tag.

**crates.io is optional per release:** with no `CARGO_REGISTRY_TOKEN` secret the crates step skips with a notice. When
it is set, nine crates are published (the eight libraries and the `inklkunn` binary) by one `cargo publish --workspace --locked`, which
orders them itself; the tools are never published. The token is the owner's `CARGO_REGISTRY_TOKEN` secret (0.5.0's P-4). **The gates job,
in the rehearsal and on a tag alike, runs `cargo publish --workspace --dry-run --locked`**: every crate is packaged and built from its
package, and nothing is uploaded, so a crate that cannot be published fails before any tag. Each crate carries the workspace's `LICENSE`
(Apache-2.0 §4(a)), held by `tools/floor-check`'s `crate_licence` test. A published crate cannot be deleted, only yanked.

**The binaries are built on Ubuntu 22.04** (glibc 2.35) so they run on the image's Debian 12 base and on any Linux with
glibc 2.35 or newer; a step refuses a binary that needs a newer glibc. The container package on `ghcr.io` must be
**public** for readers to pull it (a new organization package is private; the owner sets it once).

## The two prikks and the one compiler

**The floor and the test-only prikk.** The floor (`PRIKK_VERSION`, today 0.54.0) is the oldest prikk inklkunn
runs against: it is the driver's `MIN_PRIKK_VERSION`, the prikk in the image, and the first prikk on `PATH` in the
test runs, so every test that takes "the prikk" takes it. CI and the release gates also install **one test-only
prikk** (`PRIKK_TEST_VERSION`, today 0.65.0; RFC 010 D-3, amended by maintenance M25): a newer release, with its own
checksum recorded in the workflow (`PRIKK_TEST_SHA256_X86_64`, the checksum of the release asset inklkunn measured,
not one fetched beside it), whose only use is to run the tests of what the floor cannot (the take-back, the
stale-lock preview, the format-marker classifier). It is never a floor, never in the driver's constant or the image,
and it is the second prikk on `PATH`. Each such test finds it itself, runs its subject on it, and prints
`skipping: prikk 0.57.0 or newer not found` (or `skipping: no prikk older than 0.57.0 (and at the floor) found`
for the test of the floor's *no verb* answer, or `skipping: prikk 0.65.0 or newer not found` for the test of the
refusal of a write onto a closed ref, M0-28) when it is not there; the with-prikk run fails if any of the three lines
appears, so in CI no such test passes by skipping. The `0.57.0` and the `0.65.0` in those lines are the releases that added what the
tests exercise, thresholds and not the test-only prikk's version (which is 0.65.0, so the tests run on it);
0.57.0 itself is run by the architect's gates, not by a workflow. Moving the test-only prikk is a one-value change in `ci.yml`
and `release.yml` (version and checksum), checked by `floor-check`; moving the floor is a decision (RFC 010 D-3).

**The releases the upgrade tests start from.** The upgrade tests have an **earlier release binary of inklkunn** make a data directory and this tree open it: the 0.2.0 binary (0.3.0 readiness, R-3; store schema 15 to this tree's) and the 0.3.0 binary (0.4.0, G-T1, RFC 006 D-14; schema 18 to 19, with a claim, a source, a curation, a thread comment and a view in the directory) and the 0.4.0 binary (0.5.0 readiness, RU; the schema is 19 in both, so no migration runs, and the directory holds the rows of governance and moderation: a change of the rules, a protection, a restriction, a hidden revision, an appeal, a removed page and a rename) and the 0.5.0 binary (0.6.0, M66 and CI5; the schema is 19 in both, so no migration runs: this tree makes the two proposal-window indexes at the opening, and the 0.5.0 binary then reads the directory again). CI and the release gates install all four (`UPGRADE_FROM_0_2_0_SHA256_X86_64`, `UPGRADE_FROM_0_3_0_SHA256_X86_64`, `UPGRADE_FROM_0_4_0_SHA256_X86_64` and `UPGRADE_FROM_0_5_0_SHA256_X86_64` in `ci.yml` and `release.yml`, the version spelled in the name: the checksum of the release asset, checked before it is unpacked, held equal in both by `floor-check`, which holds each release to the same rules: downloaded from this project's release of that version, checked against its checksum before it is unpacked, checked to be that version, on `PATH` in a directory of its own, and its skip line failing the with-prikk run). Each binary is on `PATH` in a directory of its own and only its test looks for it; it prints `skipping: inklkunn 0.3.0 not found` (or 0.2.0, 0.4.0 or 0.5.0) when it is not there, and the with-prikk run fails if that line appears. A release after 0.5.0 is added, if the owner wants the upgrade shown from it, by recording one more `UPGRADE_FROM_<version>_SHA256_X86_64` and one more install step in both workflows, the skip line in the guard of the with-prikk run, and a test that looks for the binary by the commit it was built from (a release's `inklkunn --version` names its commit); `floor-check` holds the new one without a rule being written for it.

**The compiler.** `rust-toolchain.toml` pins the compiler (`channel = "X.Y.Z"`, today 1.99.1, with `rustfmt` and
`clippy`), so a plain `cargo` in a checkout is the compiler CI and the release build with. `pin-check` holds the
file equal to the compiler `ci.yml`, `supply-chain.yml` and `release.yml` install and to `RUST_TOOLCHAIN`, and
holds every install of it to `--component rustfmt --component clippy` (without them the first plain `cargo` of a job
would download them, a step the job did not plan for). Moving the compiler is one change to the file and to every
install, in one commit. The declared minimum (`rust-version` in `Cargo.toml`, the `msrv` job) is the one exception
and is named explicitly on every command (`cargo +1.89.0 check ...`), because a toolchain file beats
`rustup default`.

## What the workflow does

`release.yml` on a tag: the gates job (fmt, clippy, the tests **with prikk at the floor on PATH (and the test-only
prikk beside it) and shimmed off**, deny, audit, pin-check, floor-check) → the binaries (Linux x86_64 and aarch64, `--locked`, the pinned
toolchain) with a build-info file naming the commit, the toolchain and the prikk floor, and the self-assessment
`wiki-commons.yaml` as it is at the tag, added to the x86_64 job's `dist/` so that the release carries it beside the tarballs (the
rehearsal's artifact `dist-x86_64-unknown-linux-gnu` shows it) → the container image
per architecture (`…:X.Y.Z-amd64`, `…:X.Y.Z-arm64`, from a digest-pinned base, carrying prikk at the floor
checked against the recorded checksum, bubblewrap and prlimit; **each image is run once before it is pushed**, with the
settings SECURITY.md gives for confinement, and the job fails unless `wiki create` on a scratch volume succeeds, which it
cannot unless prikk is confined in the image (IS-19)) → provenance attestations for the tarballs and
for each image digest → a manifest list under `ghcr.io/prikk-vcs/inklkunn:X.Y.Z` → the GitHub release with the
`CHANGELOG.md` section and the checksums → `cargo publish --workspace` of the crates (after the
release run is green).

## Verifying a release

```sh
curl -fsSL https://github.com/nabbisen.gpg | gpg --import   # the owner's public key, once
git verify-tag X.Y.Z                                          # in a clone: the tag is the owner's
sha256sum -c inklkunn-x86_64-unknown-linux-gnu.tar.gz.sha256
gh attestation verify inklkunn-x86_64-unknown-linux-gnu.tar.gz --repo prikk-vcs/inklkunn
./inklkunn --version   # names the commit and the prikk floor it was built for
gh attestation verify oci://ghcr.io/prikk-vcs/inklkunn:X.Y.Z --repo prikk-vcs/inklkunn          # the joined tag (the manifest list)
gh attestation verify oci://ghcr.io/prikk-vcs/inklkunn:X.Y.Z-amd64 --repo prikk-vcs/inklkunn    # one architecture's image
```

The plain tag `X.Y.Z` is the manifest list that `docker pull` resolves; its digest is attested after the join, and so
is each architecture's image. Verify the one you pull.

## If a job fails

A failed job before "release" leaves nothing published: fix on `main`, delete the tag locally and remotely
(`git push --delete origin X.Y.Z`), tag again at the fixed commit. A failure **after** the release step
(crates.io) is completed by hand with `cargo publish --locked -p <crate>` for each crate not yet published, in dependency order
(`inklkunn-markup`, `-prikk`, `-fetch`, `-store`, `-signer`, `-auth`, `-core`, `-web`, `inklkunn`); a published GitHub release is
never deleted: a follow-up patch release supersedes it.

## Rollback

There is no in-place rollback of a release. Operators pin the previous image tag; a regression that matters
gets a patch release with the fix and a `CHANGELOG.md` entry naming what regressed.

## Security releases

A fix for a reported vulnerability ships as a patch release whose `CHANGELOG.md` entry names the advisory
and the affected versions; `SECURITY.md` is updated in the same commit when the policy itself changes.
