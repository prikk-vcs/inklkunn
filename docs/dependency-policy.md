# inklkunn — dependency policy and supply-chain ledger

| | |
|---|---|
| Document | The rules that produce inklkunn's dependency tree, and the record of every supply-chain decision (accepted with its measured cost, rejected with its reason), so settled battles are not refought and new ones are decided the same way. |
| As of | 2026-11-28 (lock: 213 entries — the 13 workspace members and 195 external crates, five of which (`chacha20`, `cpufeatures`, `getrandom`, `rand_core`, `syn`) are locked at two versions) |
| Basis | RFC 010 D-5 (the triage ladder), D-6 (this policy and ledger), D-9 (the pinned build chain); threat model T-11, INV-9; planeter's dependency policy, whose settled rejections are carried in as evidence |

## Rules

1. **Measure before commit.** Any manifest change is a visible, separate step: build with the candidate,
   count the lock (`grep -c '^name = ' Cargo.lock`), run `cargo deny check` and `cargo audit`, and record
   the delta here in the form "N → M crates (+K); deny: …; audit: …; new licenses: …" before the commit
   that adopts it.
2. **Licenses are an allow-list** (`deny.toml`): Apache-2.0, MIT, Apache-2.0 WITH LLVM-exception,
   Unicode-3.0, BSD-3-Clause, ISC, MPL-2.0 (file-level copyleft). Adding one is a decision request to the
   owner with the crate, the path by which it enters, and the compatibility argument.
3. **Advisories are triaged on the ladder** (RFC 010 D-5): upgrade; remove the path; a scoped ignore with
   the reachability shown and a `reason` in both `deny.toml` and `.cargo/audit.toml`; never silent.
   No ignore exists today.
4. **Prefer a confined subprocess to an in-process protocol stack**: prikk runs under bubblewrap; an
   outbound HTTPS client is a confined `curl` through the egress guard unless a measurement justifies an
   in-process client.
5. **`forbid(unsafe_code)` in every crate** and `[lints] workspace = true` in every manifest (the boundary
   gate checks both); no crate may bring a signing path outside `inklkunn-signer` (the key-reachability
   gate, which also keeps the writable sandbox mounts and the bootstrap signer out of every other crate);
   the layering gate refuses an upward dependency and an unlayered crate.
6. **`--locked` everywhere**; the lock is committed. `deny.toml` checks the graph with `all-features`, so
   a crate that is locked but never built is still in what deny scans.
7. **Test-only features never reach a product crate**: `inklkunn-prikk`'s `test-knobs` and
   `inklkunn-signer`'s `bootstrap` are enabled only from dev-dependencies (the boundary gate checks).
8. **One compiler builds everything, and a file says which.** `rust-toolchain.toml` pins the compiler
   (`channel = "X.Y.Z"` with `rustfmt` and `clippy`), so a plain `cargo` in a checkout is the compiler CI and the
   release build with; `pin-check` holds the file equal to the compiler every workflow installs and to
   `RUST_TOOLCHAIN`, and holds every install of that compiler to the file's components (without them the first
   `cargo` of a job downloads them unasked). The declared minimum (`rust-version`, the `msrv` job) is the one
   exception, named on every command it runs (`cargo +1.89.0 check ...`) because a toolchain file beats
   `rustup default`. Moving the compiler is one commit: the file, every install, `RUST_TOOLCHAIN`.
9. **The prikk floor is one value; the test-only prikk is a second, and never a floor** (RFC 010 D-3, amended by
   maintenance M25). The floor is the driver's `MIN_PRIKK_VERSION`, the prikk of the image and the first prikk on
   `PATH` in the test runs. CI and the release gates also install one newer, **test-only** prikk (today 0.68.0)
   with its own checksum recorded in the workflow, measured against the release asset and not fetched beside it,
   after the floor on `PATH`, never in the image. A test of what only it can do runs on it and prints a guarded
   skip line (`skipping: prikk 0.57.0 or newer not found`) when it is absent; the with-prikk run fails if one
   printed, so such a test cannot pass in CI by skipping. A test-only prikk is a supply-chain input like a pinned
   action: moving it is a one-value change, checked by `floor-check`. Every CI job has a `timeout-minutes`
   (`pin-check`), so a hung test fails a job in minutes and not in six hours.

## Ledger — accepted

| Date | Crate(s) | Cost (lock) | Notes |
|---|---|---|---|
| 2026-11-28 | `hmac` 0.12 (workspace dependency; direct dependency of `inklkunn-signer`) and `tar` 0.4 (`default-features = false`; workspace dependency; direct dependency of the `inklkunn` binary), with `sha2` 0.10 as a direct dependency of the binary (already locked) — RFC 012 D-2, D-3, handoff 012 O-T1 – O-T3 (0.6.0): the backup's archive and its manifest's authentication (an HMAC-SHA256 under a key derived from the operator's secret). `hmac` is added to the workspace table **once, here**, so that RFC 011's signed addresses (A-T3) find it | 210 → 213 (+3: `hmac` 0.12.1 (its one dependency, `digest`, is locked and built already), `tar` 0.4.46 and `filetime` 0.2.30 (`tar`'s one other dependency; `cfg-if` and `libc` are locked already)); deny: advisories, bans, licenses, sources ok (exit 0); audit: 0 vulnerabilities, 1,571 advisories, 213 crates (exit 0); new licenses: none (`hmac` MIT OR Apache-2.0, `tar` MIT OR Apache-2.0, `filetime` MIT OR Apache-2.0); MSRV: `cargo +1.89.0 check --workspace --all-targets --locked` ok (`tar` declares Rust 1.63, `hmac` 0.12.1 declares none beyond `digest`'s) | **`hmac`**: RustCrypto's, the crate beside the `sha2`, `subtle` and `digest` this tree has; the tag is checked with `Mac::verify_slice` (constant time), never by comparing bytes by hand, and nothing is hand-written. 0.12.1 is on the `digest` 0.10 the tree has (see the alternatives below). **`tar`** is the pure-Rust archive crate with the most users (3.0e8 downloads; 0.4.46 of 2026-05-18, 0.4.45 of 2026-03-19). Its `unpack` and `unpack_in` are **never called**: the restore reads each entry's header and bytes and checks and writes them with this repository's own code (RFC 012 D-3, C-19b); the crate is the format's reader and writer and nothing else. `default-features = false` turns off `xattr`: extended attributes are not part of a backup. **Measured alternatives** (one probe project each; the crates a candidate would add to *this* lock, `cargo generate-lockfile` against this lock's names): `tar` with its default features +3 (`tar`, `filetime`, `xattr`: one more than chosen, for attributes nobody wants; rejected); `astral-tokio-tar` 0.6 +4 (itself, `tokio-stream`, `portable-atomic`, `xattr`; async, and the backup is blocking code; rejected); `tar-no-std` 0.4 +1 (itself; **reads only**, no writer; rejected); `binstall-tar` 0.4 +3 (a fork of `tar` with the same code and `xattr`; rejected); `hmac` 0.13 +4 (`hmac`, `cmov`, `ctutils`, `hybrid-array`, and a second `digest` generation; rejected for 0.12.1, which sits on the `digest` 0.10 the tree has). A hand-written ustar reader and writer was not chosen: a format with long-name, PAX and GNU extensions that an untrusted archive may use is what a restore must not parse by hand. |
| 2026-11-14 | `pulldown-cmark` 0.13 (`default-features = false`, through the workspace manifest) as a **dev-dependency** of `inklkunn-core` (handoff 005 K53, accepted at the review of 2026-11-14, decision 4; row asked for by K64) | 210 → 210 (+0: the crate is the Markdown parser of `inklkunn-markup` and is locked and built already; `Cargo.lock` changes only in the dependency list of `inklkunn-core`; one workspace edge, no new feature: the parser is used for its events only, so the `html` feature the markup crate turns on is not asked for here); deny: advisories, bans, licenses, sources ok; audit: 0 vulnerabilities; new licenses: none | **Test-only.** An exported claim-thread body is a fenced `text` block, and the test reads it as a bundle's reader does, with a CommonMark and GFM parser other than inklkunn's renderer, every extension on (`bundle/tests.rs` `text_block_of`; the export's round trip). It is under `[dev-dependencies]`, so no product build links it for this crate. Written here as the policy asks of a new edge (rule 1). |
| 2026-11-14 | `ammonia` 4.2.4 → **4.2.5** and `rustix` 1.1.5 → **1.1.6** (patch; the architect, at the review of 2026-11-14) | 210 → 210 (+0; the lock changes only these two crates' versions and checksums); deny: advisories, bans, licenses, sources ok; audit: 0 vulnerabilities, no ignore; MSRV 1.89.0 check ok; the suite 2,686 passed with prikk 0.55.0 and with the published 0.57.0 | **RUSTSEC-2026-0533** (2026-11-12): mutation XSS when an application allows a MathML text integration point or SVG `foreignObject` **and** a raw-text element. inklkunn's sanitizer allows only the renderer's vocabulary (`inklkunn-markup` `ELEMENTS`: no `math`, `mi`, `mo`, `mn`, `ms`, `mtext`, `svg`, `foreignObject`, no raw-text element), drops `math`, `svg` and every raw-text element with their contents (`inklkunn-core/src/read/sanitize.rs` `DROPPED_WHOLE`), and Markdown's raw HTML is escaped first: **0.2.0 is not affected**. **RUSTSEC-2026-0486** (*unsound*, `xattr` with a zero-length buffer): not called. |
| 2026-11-14 | `rusqlite` 0.40.2 → **0.42.0** (and `libsqlite3-sys` 0.38.2 → **0.40.0**), `bundled`, no default features, unchanged; **the minimum compiler rises 1.88.0 → 1.89.0** (maintenance handoff M1, RFC 010) | 210 → 210 (+0; `Cargo.lock` changes only these two packages' versions and checksums); **RUSTSEC-2026-0459** (`libsqlite3-sys` < 0.39.0: bundled SQLite < 3.54.0, CVE-2026-119375) is cleared, **no ignore** in `deny.toml` or `.cargo/audit.toml`; advisory database `RustSec/advisory-db` at `4ef2df8e806a65e2f1ecc14f56f51249062b23d6` (1,509 advisories, fetched fresh 2026-11-14); the bundled SQLite is **3.54.1** (was 3.53.2), read from the built crate with `select sqlite_version()` and `rusqlite::version()` (both 3.54.1) and from `#define SQLITE_VERSION` in the crate's `sqlite3.c`; deny: bans, licenses, sources ok, new licenses: none (`rusqlite`, `libsqlite3-sys` MIT); declared Rust: `rusqlite` 0.41.1 and 0.42.0 **1.89.0** (0.40.2 declared none), `libsqlite3-sys` 0.39.1 and 0.40.0 1.88.0; source lines changed in the workspace: **0** (`cargo check --workspace --all-targets --locked` is clean on 0.41.1 and on 0.42.0); the suite passes | Measured in a scratch copy first (rule 1), for the two candidates: `rusqlite` 0.41.1 (`libsqlite3-sys` 0.39.1) and 0.42.0 (`libsqlite3-sys` 0.40.0) are the same on every measured axis (210 crates, SQLite 3.54.1, Rust 1.89.0, no source change), so the newest was adopted. `libsqlite3-sys` 0.39 stops compiling in `SQLITE_ENABLE_MEMORY_MANAGEMENT`; nothing here calls `sqlite3_release_memory` or the heap-limit functions. **Reachability** (evidence, not the reason to wait): the one non-test `Connection::open` is `SqliteStore::open` (`inklkunn-store/src/sqlite.rs`), which opens `<INKLKUNN_DATA_DIR>/store.sqlite` (`store_path()`; the `audit`, `account`, `admin`, `keys` and `serve` commands) — a file only the service's user can write, and a crafted database-and-`-wal` pair there needs that access, which already gives the store itself; every other open is `open_in_memory` or a path a test or the `measure_*` examples create in their own scratch directory. No path an outsider can influence. **Not M1's, open on this tree**: RUSTSEC-2026-0533 (`ammonia` 4.2.4, 2026-11-12; fixed in 4.2.5) and RUSTSEC-2026-0486 (`rustix` 1.1.5, unsound; 1.1.6), both lock-only patch updates (measured: the two together leave 210 crates and make deny and audit exit 0), left to the architect's decision. |
| 2026-11-03 | `rustix` 1 (`process`, `std`; no default features) as a direct dependency of the `inklkunn` binary — `prctl(PR_SET_DUMPABLE, 0)` through the safe wrapper `rustix::process::set_dumpable_behavior`, so the serving process, which holds the key store's derived master key for its life and a seed for the length of one signing call, is never in a core file and cannot be `ptrace`d or read through `/proc/<pid>/mem` by another process of its user (corrections A1 of the sign-in handoff's U5 review); `rustix::process::getuid` for the secret file's owner (A2) | 210 → 210 (+0: `rustix` and its `bitflags`, `errno`, `libc`, `linux-raw-sys` and `windows-sys` are locked and built already for `inklkunn-core` and `inklkunn-signer` with `fs` and `std`; `Cargo.lock` changes only in the dependency list of `inklkunn`; the one feature added is `rustix/process`, which turns on `linux-raw-sys/prctl`, a feature of a crate already in the tree); deny: advisories, bans, licenses, sources ok (exit 0); audit: 0 vulnerabilities (exit 0); new licenses: none | `std` has no `prctl`, and every crate forbids `unsafe`. The alternative was `LimitCORE=0` in the unit file alone, which is the operator's to keep and does not stop `ptrace` or `/proc/<pid>/mem`; both are said in `SECURITY.md` now, the second as the second wall. |
| 2026-11-03 | `pulldown-cmark` 0.13.5 → **0.13.6** (patch; the architect, at the review of 2026-11-03) | 210 → 210 (+0; the lock changes only this crate's version and checksum); deny: advisories, bans, licenses, sources ok; audit: 0 vulnerabilities; MSRV 1.88.0 check ok; the suite 2,046 passed | **RUSTSEC-2026-0433** (2026-10-28, severity 7.5): quadratic parsing of nested image wikilinks **with `ENABLE_WIKILINKS`**. inklkunn never enables that option (`inklkunn-markup/src/structure.rs` sets only tables, footnotes, strikethrough and task lists; wikilinks are inklkunn's own pre-pass), so **0.1.0 is not affected**; the gates match by version, so the lock moves to the fixed release. |
| 2026-10-31 | `rustix` 1 (`fs`, `std`; no default features, exactly as `inklkunn-signer` declares it) as a direct dependency of `inklkunn-core` — the import's handle-anchored walk (`openat` with `O_DIRECTORY \| O_NOFOLLOW`, `fstat` on the open handle, `Dir` listing through the handle) and the export's `RENAME_NOREPLACE` (handoff 003 S1; the architect's ruling D1 of the review of 2026-10-31) | 210 → 210 (+0: `rustix` and its `bitflags`, `errno`, `libc`, `linux-raw-sys` and `windows-sys` are already locked and built for `inklkunn-signer`; `Cargo.lock` changes only in the dependency list of `inklkunn-core`); deny: advisories, bans, licenses, sources ok (exit 0); audit: 0 vulnerabilities, 1,395 advisories, 210 crates (exit 0); new licenses: none | `std` has neither `openat` nor `RENAME_NOREPLACE`, and every crate forbids `unsafe`. The alternative was hand-written open-flag constants per architecture behind a `compile_error!`, and a `mkdir`-then-`rename` that leaves a window; both are the fragile code the first lens rules out. A walk anchored at one directory handle cannot be redirected by a link swapped in above a file, and `RENAME_NOREPLACE` refuses an existing destination, an empty directory included. |
| 2026-10-29 | `serde_json` 1 as a direct dependency of `inklkunn-web` — the read API's JSON bodies and the OpenAPI document (handoff 003 T8) | 210 → 210 (+0: `serde_json` is already in the tree for `inklkunn-store`, `inklkunn-prikk` and `inklkunn-markup`; one workspace edge); deny: advisories, bans, licenses, sources ok; audit: 0 vulnerabilities; new licenses: none | Bodies are built as `serde_json::Value`s and written by hand, so axum's `json` feature (an extractor and a responder this crate does not use) stays off and `axum`'s own tree is unchanged. |
| 2026-10-29 | `sha2` 0.10 and `serde_json` 1 as direct dependencies of `inklkunn-core` — the SHA-256 of every file of an exported bundle for the manifest's checksums, and the JSON of the per-page history lines (handoff 003 T7, RFC 003 D-11) | 210 → 210 (+0: both are already in the tree for `inklkunn-auth`, `inklkunn-signer` and `inklkunn-markup`; two workspace edges, `Cargo.lock` +2 lines); deny and audit unchanged | No archive writer (zip, tar) was adopted: a bundle is a directory, and the archive is prikk's own (`prikk archive export`, run by the signer's keyless mode). `sha2` is the hash the signer already uses for a prepared change's digest. |
| 2026-10-29 | `unicode-normalization` 0.1 as a direct dependency of `inklkunn-core`; `inklkunn-store`, `inklkunn-markup` and `inklkunn-prikk` as direct dependencies of `inklkunn-web` (internal crates) — the folding of search text (width variants, diacritics; handoff 003 T6) and the pages' wiring (T4) | 210 → 210 (+0: `unicode-normalization` is already locked for `inklkunn-markup` and `inklkunn-auth`; the SQLite bundled by `rusqlite` has FTS5 and the trigram tokenizer, so the search index adds no crate and no feature); deny: advisories, bans, licenses, sources ok; audit: 0 | RFC 003 D-8: the search folds width variants and diacritics, which is NFKC without combining marks, and the markup crate's dependency does exactly that. |
| 2026-10-29 | `sha2` 0.10 as a direct dependency of `inklkunn-signer` — the SHA-256 of a prepared change, which the acceptance guard compares with the record's digest (correction C5 of handoff 002) | 209 → 209 (+0: `sha2` is already in the tree for `inklkunn-auth`; one workspace edge); deny and audit unchanged | The acceptance record binds the files as well as the message; a hash is the only honest way to bind them, and the signer must not depend on `inklkunn-auth` for it. |
| 2026-10-29 | `rustix` 1 (`fs`, `std`; no default features) as a direct dependency of `inklkunn-signer` — `flock(2)` for the key store's creation and, next, the per-wiki write lock and the seed directories' liveness (corrections C3, C4, C6 of handoff 002) | 209 → 209 (+0: `rustix` was already in the tree through `tempfile`, dev-only; it becomes a runtime crate, with the same `bitflags`, `errno`, `libc`, `linux-raw-sys` and `windows-sys` it already had); deny: advisories, bans, licenses, sources ok; audit: 0 vulnerabilities | `std::fs::File::lock` is stable only from Rust 1.89 and the declared minimum is 1.88; a safe wrapper is needed because every crate forbids `unsafe`. The alternative is raising the minimum compiler to 1.89 and using the standard library, which costs no dependency: the architect may prefer it (review request, deviation). |
| 2026-10-29 | `inklkunn-fetch` (new lower-layer crate: a confined `curl`, handoff 002 corrections C8, IQ-3) — depends on `inklkunn-prikk` alone; `inklkunn-auth` and `inklkunn-fetch` as runtime dependencies of the `inklkunn` binary (the outbound wiring) | 209 → 210 (+1: the new workspace member `inklkunn-fetch` itself; both binary edges are workspace-internal; no external crate); deny: advisories, bans, licenses, sources ok (exit 0); audit: 0 vulnerabilities, 1,381 advisories, 210 crates (exit 0); new licenses: none | **No TLS crate and no HTTP client**: TLS is `curl`'s, run in its own bubblewrap vector (network shared, nothing else; no repository, no key). The boundary gate keeps `inklkunn-fetch`'s dependencies to the driver alone, lets only the binary depend on it, and lets nothing else name `curl`. The fetcher reuses the driver's bounded runner (`inklkunn_prikk::sandbox::run_command`) instead of a second copy. |
| 2026-10-28 | `askama` 0.16 (`derive`, `std`; no default features) — runtime of `inklkunn-web`; `ammonia` 4 — runtime of `inklkunn-core`; `html5ever` 0.40 — dev-only in `inklkunn-web` (handoff 003 T2 and T3, adopted together so both tasks start from one measured tree) | 155 → 209 (+54: `askama`, `askama_derive`, `askama_macros`, `askama_parser`; `ammonia` and its HTML stack `html5ever`, `markup5ever`, `web_atoms`, `string_cache`, `string_cache_codegen`, `phf`, `phf_codegen`, `phf_generator`, `phf_shared`, `siphasher`, `tendril`, `utf8_iter`, `new_debug_unreachable`, `precomputed-hash`, `parking_lot`, `parking_lot_core`, `lock_api`, `scopeguard`, `redox_syscall`, `log`, `maplit`, `cssparser`, `dtoa`, `dtoa-short`, `synstructure`, `displaydoc`; and `url`, `idna`, `idna_adapter`, `stable_deref_trait` with the Unicode data crates they need: `icu_collections`, `icu_locale_core`, `icu_normalizer`, `icu_normalizer_data`, `icu_properties`, `icu_properties_data`, `icu_provider`, `litemap`, `potential_utf`, `tinystr`, `writeable`, `yoke`, `yoke-derive`, `zerofrom`, `zerofrom-derive`, `zerotrie`, `zerovec`, `zerovec-derive`; `rustc-hash` was already locked); deny: advisories, bans, licenses, sources ok (exit 0); audit: 0 vulnerabilities, 1,380 advisories, 209 crates (exit 0); new licenses: `Unicode-3.0` (the ICU crates; already allowed for `unicode-ident`), `MPL-2.0` (`cssparser`, `dtoa-short`: file-level weak copyleft, in the allow-list and now encountered), the rest MIT or Apache-2.0 | RFC 003 D-3 requires every rendered page to pass a strict HTML sanitizer before any template sees it (threat model T-6); `ammonia` is the house choice (planeter) and its tree is the cost, mostly the Unicode tables behind `url`. RFC 003 D-5/D-6 want compiled, auto-escaping templates: `askama` with the `config` feature off (it would pull a TOML parser this project has no use for) is +4. The structural tests (D-6) parse rendered pages with `html5ever`, which `ammonia` already locks, so it adds nothing beyond the sanitizer's own tree. No Markdown change: `pulldown-cmark` stays the one renderer. **MSRV** — `cargo +1.88.0 check --workspace --all-targets` passes. |
| 2026-10-28 | `axum` 0.8 (`http1`, `query`, `form`, `tokio`; no default features), `tokio` 1 (`rt-multi-thread`, `net`, `macros`, `sync`, `time`, `signal`), `tower-service` 0.3 — runtime of `inklkunn-web`; `tower` 0.5 (`util`) — dev-only (handoff 003 T1) | 129 → 155 (+26: `axum`, `axum-core`, `hyper`, `hyper-util`, `http`, `http-body`, `http-body-util`, `httparse`, `httpdate`, `mime`, `matchit`, `tower`, `tower-layer`, `tower-service`, `sync_wrapper`, `atomic-waker`, `tokio`, `tokio-macros`, `mio`, `socket2`, `signal-hook-registry`, `form_urlencoded`, `percent-encoding`, `serde_urlencoded`, `serde_path_to_error`, `ryu`); deny: advisories, bans, licenses, sources ok (exit 0); audit: 0 vulnerabilities, 1,380 advisories, 155 crates (exit 0); **`tokio` is 1.54.1, past RUSTSEC-2026-0386's 1.53.3**; new licenses: none outside the allow-list (MIT for axum, hyper, tokio, tower; `matchit` MIT AND BSD-3-Clause; `ryu` Apache-2.0 OR BSL-1.0; `sync_wrapper` Apache-2.0; the rest MIT or Apache-2.0) | RFC 003 D-5 and planeter's measured choice (STD-3): the standard async stack, HTTP/1.1 only behind the operator's TLS proxy. Features are trimmed to what the foundations use: no `json` extractor, no `ws`, no `multipart`, no `tracing`, no `tower-http` (the headers are one function, tested), no HTTP/2. `tower-service` is axum's own dependency, named so the origin dispatcher can hold two routers. Measured: **build time** — a clean debug build of `inklkunn-web` after `inklkunn-core` takes 3.7 s wall (14.5 s CPU); a clean release build of the `inklkunn` binary 26 s wall (70 s CPU against 48 s CPU before). **Binary size** — release `inklkunn` 3.41 MB (3.03 MB stripped) before, 4.90 MB (4.01 MB stripped) after: +1.5 MB (+1.0 MB stripped). **MSRV** — `cargo +1.88.0 check -p inklkunn-web` passes. `askama` 0.16 (+5 crates, measured on the same tree, deny and audit exit 0) is *not* added here: the task that writes the first template adds it with its own row. |
| 2026-10-28 | `inklkunn-core` and `inklkunn-store` as runtime dependencies of the `inklkunn` binary (handoff 002 T7, the key commands) | 129 → 129 (+0: workspace-internal edges); deny: advisories, bans, licenses, sources ok (exit 0); audit: 0 vulnerabilities, 1,380 advisories, 129 crates (exit 0); new licenses: none | The commands open the real signer (re-exported by `inklkunn-core`; only core may depend on the signer, and the binary does not), the SQLite store and its audit trail. No command-line or configuration crate: the grammar is four subcommands and five variables, hand-parsed and tested, as planeter does. |
| 2026-10-28 | `jsonwebtoken` 11 (`aws_lc_rs` backend, no default features), `sha2` 0.10, and `subtle` 2, `base64ct` 1, `unicode-normalization` 0.1 as direct dependencies — runtime of `inklkunn-auth` (handoff 002 T1; the owner's ruling DR-9); `argon2` 0.5 gains its `password-hash` feature there | 102 → 129 (+27: `jsonwebtoken`, `aws-lc-rs`, `aws-lc-sys`, `untrusted`, `signature`, `zeroize_derive`, `base64`, `getrandom` 0.2.17 (a second version), `sha2`; build-only `cc`-side helpers `jobserver`, `cmake`, `dunce`, `fs_extra`; and, locked for `wasm32` targets this workspace never builds, `js-sys`, `wasm-bindgen`, `wasm-bindgen-macro`, `wasm-bindgen-macro-support`, `wasm-bindgen-shared`, `bumpalo`, `rustversion`, `wasi`, `futures-core`, `futures-task`, `futures-util`, `pin-project-lite`, `slab`, `syn` 2.0.119 (a second version); `subtle`, `base64ct`, `unicode-normalization` and `password-hash` were already locked: +0); deny: advisories, bans, licenses, sources ok (exit 0); audit: 0 vulnerabilities, 1,380 advisories, 129 crates (exit 0); **`rsa`, `crypto-bigint`, `ring`, `p256`, `p384` and `num-bigint-dig` are not in the lock** (`grep -c '^name = "rsa"' Cargo.lock` is 0 for each), and no advisory is ignored; new licenses: none outside the allow-list (`aws-lc-rs` ISC AND (Apache-2.0 OR ISC); `aws-lc-sys` ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause; `untrusted` ISC; the rest MIT or Apache-2.0, `dunce` CC0-1.0 OR MIT-0 OR Apache-2.0) | RFC 002 D-1 needs OpenID Connect ID-token verification against the provider's keys (RS256, RS384, RS512, ES256, ES384 and EdDSA; never `none` or `HS*`). The RustCrypto backend of `jsonwebtoken` fails both supply-chain gates (RUSTSEC-2026-0387 `crypto-bigint`, RUSTSEC-2023-0071 `rsa`); the owner ruled the `aws_lc_rs` backend (DR-9, 2026-10-28; planeter D-41, ledger PL-10), which drops them. Measured here: **build time** — a clean debug build of `inklkunn-core` takes 4.4 s wall (14.6 s CPU) on the measuring machine, and the auth stack adds 5.1 s wall (31.4 s CPU, most of it compiling AWS-LC); a clean release build of a probe using argon2, sha2 and `jsonwebtoken` takes 28 s wall (91 s CPU). **Binary size** — a release probe that hashes a password and verifies a token with all four algorithms is 3.98 MB (3.51 MB stripped) against 0.54 MB (0.42 MB stripped) without `jsonwebtoken`: +3.4 MB (+3.1 MB stripped). **MSRV** — `cargo +1.88.0 check -p inklkunn-auth` passes. **No `cmake` binary is needed** (the machine measured on has none: AWS-LC builds through the `cc` crate, as the release job's compiler already does for SQLite); **both release architectures** are built on native GitHub runners (`ubuntu-24.04`, `ubuntu-24.04-arm`) that have a C toolchain, but only x86_64 was built here, so the first CI run is what confirms aarch64. `jsonwebtoken` 10.4.0 resolves to the same 26 packages and was not preferred: 11.1.0 is current. The PEM features are off (`use_pem` would add `pem` and `simple_asn1`): verification takes JWKs, and the tests sign with a DER key. `sha2` is also the PKCE `S256` digest. No `getrandom` use of ours: salts, nonces, session ids and tokens are read from `/dev/urandom` with no fallback (`random.rs`). |
| 2026-10-28 | `inklkunn-signer`'s `bootstrap` and `test-knobs` features, enabled from `inklkunn-core`'s dev-dependency (handoff 002 T6, the reconciliation's end-to-end test) | 102 → 102 (+0: a feature of a workspace crate, no new package); deny: advisories, bans, licenses, sources ok (exit 0); audit: 0 vulnerabilities, 1,380 advisories, 102 crates (exit 0); new licenses: none | The test opens the real `Signer` (cheapest key derivation, `test-knobs`) and creates its wiki through the bootstrap signer, then compares a real prikk history with the acceptance records. Both features stay behind dev-dependencies (rule 7; the boundary gate checks). |
| 2026-10-28 | `argon2` 0.5 (`alloc` only), `chacha20poly1305` 0.10 (`alloc` only), `zeroize` 1, and `serde`/`serde_json` as direct dependencies — runtime of `inklkunn-signer` (handoff 002 T3, the key store) | 80 → 102 (+22: `aead`, `argon2`, `base64ct`, `blake2`, `block-buffer`, `chacha20`, `chacha20poly1305`, `cipher`, `cpufeatures`, `crypto-common`, `digest`, `generic-array`, `inout`, `opaque-debug`, `password-hash`, `poly1305`, `rand_core`, `subtle`, `typenum`, `universal-hash`, `version_check`, `zeroize`; `chacha20`, `cpufeatures` and `rand_core` are second versions beside the dev-only ones `proptest` locks, which `cargo deny` reports as a warning and does not fail); deny: advisories, bans, licenses, sources ok (exit 0); audit: 0 vulnerabilities, 1,380 advisories, 102 crates (exit 0); new licenses: none (every new crate is MIT or Apache-2.0 or both, `subtle` is BSD-3-Clause, already allowed) | RFC 002 D-3 asks for an AEAD and a memory-hard derivation. Argon2id (RFC 9106) derives the master key once at start from the operator's secret; XChaCha20-Poly1305 seals each wiki's two seeds under a 192-bit random nonce, so a repeated nonce is not a practical concern; `zeroize` clears seeds, the secret and the master key when dropped. All three are RustCrypto crates, as planeter carries for its auth (`argon2`: +15 there with `sha2`, `subtle`, `base64ct`). Smaller alternatives were not found: an AEAD is not hand-rolled, and AES-GCM would add a comparable tree. No `getrandom` crate: nonces and salts are read from `/dev/urandom` with no fallback (a weak source would silently weaken the cipher). The derivation costs 56 ms and 64 MiB in a release build, once per process. `serde` and `serde_json` were already locked for other crates. |
| 2026-10-28 | `inklkunn-store` as a runtime dependency of `inklkunn-signer`; `proptest` 1 (dev-only) in `inklkunn-signer` — handoff 002 T5 | 80 → 80 (+0: a workspace-internal edge, and a crate already locked for `inklkunn-markup`'s tests); deny: advisories, bans, licenses, sources ok (exit 0); audit: 0 vulnerabilities, 1,380 advisories, 80 crates (exit 0); new licenses: none | The signer composes and re-parses the patch message (RFC 002 D-5) and, from T3 on, names key files by wiki id: both need the validated identifiers and `DisplayName`, which live in the lower `inklkunn-store`. Both crates are lower-layer, so the layering gate allows the edge; the key-reachability gate constrains who depends on the signer and is unaffected. |
| 2026-10-27 | `inklkunn-signer` and `inklkunn-core`: no external crate | 79 → 79 (+0) | The signer drives prikk's write verbs through the same sandbox; the egress guard parses URLs and classifies addresses with `std::net` alone (no `url` crate: the guard needs scheme, host and port, and refuses userinfo and anything it cannot read, which a lenient parser would accept). |
| 2026-10-27 | `rusqlite` 0.40 (`bundled`, no default features) — runtime of `inklkunn-store` | 69 → 79 (+10: `rusqlite`, `libsqlite3-sys`, `fallible-iterator`, `fallible-streaming-iterator`, `smallvec`; build-time `cc`, `find-msvc-tools`, `pkg-config`, `shlex`, `vcpkg`); deny ok; audit: 0 vulnerabilities; new licenses: none (MIT, MIT OR Apache-2.0) | RFC 001 D-8, internal design IQ-5: SQLite first, the PostgreSQL path kept by the trait. `bundled` compiles SQLite from source so the floor does not depend on the host's library (planeter's choice, 2026-09-23). `rusqlite`'s own tree is 5 crates; the other 5 are the C build. |
| 2026-10-27 | `serde` 1, `serde_json` 1 — runtime of `inklkunn-prikk` (the typed `--format json` reports) | 69 → 69 (+0: both already in the tree for `inklkunn-markup`); deny ok; audit: 0 vulnerabilities | RFC 001 D-3. No crate for the sandbox or the ceiling: `bwrap` and `prlimit` are confined subprocesses (rule 4), as in planeter. |
| 2026-10-27 | `pulldown-cmark` 0.13 (no default features; `html`), `serde` 1 (derive), `serde_json` 1, `unicode-normalization` 0.1 — runtime of `inklkunn-markup`; `proptest` 1 — dev-only | 11 → 69 (+58, of which the runtime set is `pulldown-cmark`, `pulldown-cmark-escape`, `bitflags`, `memchr`, `unicase`, `serde`, `serde_core`, `serde_derive`, `serde_json`, `itoa`, `zmij`, `unicode-ident`, `proc-macro2`, `quote`, `syn`, `unicode-normalization`, `tinyvec`; the rest is `proptest`'s test-only tree: `rand`, `regex-syntax`, `tempfile`, `rustix`, `bit-set`, `rusty-fork`, `wait-timeout`); deny: advisories, bans, licenses, sources ok; audit: 0 vulnerabilities; new licenses: `Unlicense OR MIT` (memchr, taken as MIT), `Zlib OR Apache-2.0 OR MIT` (tinyvec, taken as MIT), `(MIT OR Apache-2.0) AND Unicode-3.0` (unicode-ident, unicode-normalization) | RFC 001 D-7: a CommonMark-conformant parser is a requirement (MKUP-2) and `pulldown-cmark` is the house choice (planeter); NFC normalization is required by MKUP-19 and I18N-1; `proptest` carries the title-to-path fuzz (D-6). `pulldown-cmark`'s default features (`getopts`, `simd`) are off: no binary, no SIMD dependency. |

## Ledger — rejected (do not re-propose without new facts)

| Date | Candidate | Why |
|---|---|---|
| 2026-10-27 | a YAML crate for frontmatter | the vocabulary needs only the plain subset (META-1), and the subset must *refuse* anchors and tags (threat model C-4b); a small in-crate parser (≈ 400 lines, corpus-tested) is smaller than any YAML crate's tree and makes the refusals explicit |
| carried from planeter (2026-09-23, 2026-09-24) | `ssh-key`; in-process `rustls` + `russh`; `jsonwebtoken` on `ring`/`aws-lc` (**overturned for `aws-lc` by DR-9, 2026-10-28**: re-measured against inklkunn's own tree, see the accepted row of that date; `ring` stays rejected); `reqwest`/`hyper` for outbound HTTPS | each locked an unfixable advisory or a license failure into planeter's lock; the same facts apply here until re-measured against inklkunn's own tree |

## Runtime prerequisites (not crates, but part of the supply chain)

prikk ≥ 0.54.0 (the floor; checksum-verified release asset in the image; CI and the release gates add the test-only 0.68.0 beside it, checksum-verified too, never shipped; tested up to 0.68.0, where, from 0.66.0, a key retirement is refused and a wiki that already retired a key needs a prikk below 0.66.0 until inklkunn 0.8.0: docs/KEYS.md), bubblewrap, prlimit (util-linux), curl (outbound HTTPS for OpenID Connect, run only by `inklkunn-fetch`, in its own bubblewrap under `prlimit`; needed when OpenID Connect is configured, `INKLKUNN_OIDC_ISSUER`; in the image) and a system CA bundle.

## Appendix — lock inventory

Generated by `python3 tools/spikes/lock-inventory.py` from `Cargo.lock` and `cargo tree`; the test
`tools/pin-check/tests/ledger.rs` fails when this table and the lock disagree. A crate marked *dev-only* or
*build-only* never ships in the binary; one marked *locked but never built* is in the lock because Cargo
resolves optional dependencies of dependencies ahead of any feature choice, and is never compiled here.

195 crates.

| crate | version | enters through |
|---|---|---|
| `aead` | 0.5.2 | `chacha20poly1305` via `inklkunn-signer` |
| `ammonia` | 4.2.5 | `ammonia` via `inklkunn-core` |
| `argon2` | 0.5.3 | `argon2` via `inklkunn-auth`; `argon2` via `inklkunn-signer` |
| `askama` | 0.16.1 | `askama` via `inklkunn-web` |
| `askama_derive` | 0.16.1 | `askama` via `inklkunn-web` |
| `askama_macros` | 0.16.1 | `askama` via `inklkunn-web` |
| `askama_parser` | 0.16.1 | `askama` via `inklkunn-web` |
| `atomic-waker` | 1.1.2 | `axum` via `inklkunn-web` |
| `autocfg` | 1.5.1 | `proptest` via `inklkunn-markup` (dev-only); `proptest` via `inklkunn-signer` (dev-only) |
| `aws-lc-rs` | 1.18.2 | `jsonwebtoken` via `inklkunn-auth` |
| `aws-lc-sys` | 0.46.0 | `jsonwebtoken` via `inklkunn-auth` |
| `axum` | 0.8.9 | `axum` via `inklkunn-web` |
| `axum-core` | 0.5.6 | `axum` via `inklkunn-web` |
| `base64` | 0.22.1 | `jsonwebtoken` via `inklkunn-auth` |
| `base64ct` | 1.8.3 | `argon2` via `inklkunn-auth`; `argon2` via `inklkunn-signer`; +1 more |
| `bit-set` | 0.11.1 | `proptest` via `inklkunn-markup` (dev-only); `proptest` via `inklkunn-signer` (dev-only) |
| `bit-vec` | 0.10.1 | `proptest` via `inklkunn-markup` (dev-only); `proptest` via `inklkunn-signer` (dev-only) |
| `bitflags` | 2.13.2 | `ammonia` via `inklkunn-core`; `pulldown-cmark` via `inklkunn-markup`; +4 more |
| `blake2` | 0.10.6 | `argon2` via `inklkunn-auth`; `argon2` via `inklkunn-signer` |
| `block-buffer` | 0.10.4 | `argon2` via `inklkunn-auth`; `argon2` via `inklkunn-signer`; +5 more |
| `borsh` | 1.8.1 | locked but never built: an optional dependency of a dependency that no feature of this workspace enables (still scanned by deny and audit) |
| `borsh-derive` | 1.8.1 | locked but never built: an optional dependency of a dependency that no feature of this workspace enables (still scanned by deny and audit) |
| `bumpalo` | 3.20.3 | `jsonwebtoken` via `inklkunn-auth` |
| `bytes` | 1.12.1 | `axum` via `inklkunn-web` |
| `cc` | 1.10.0 | `jsonwebtoken` via `inklkunn-auth` (build-only); `rusqlite` via `inklkunn-store` (build-only) |
| `cfg-if` | 1.0.5 | `ammonia` via `inklkunn-core`; `chacha20poly1305` via `inklkunn-signer`; +6 more |
| `cfg_aliases` | 0.2.2 | locked but never built: an optional dependency of a dependency that no feature of this workspace enables (still scanned by deny and audit) |
| `chacha20` | 0.10.2 | `chacha20poly1305` via `inklkunn-signer` |
| `chacha20poly1305` | 0.10.1 | `chacha20poly1305` via `inklkunn-signer` |
| `cipher` | 0.4.4 | `chacha20poly1305` via `inklkunn-signer` |
| `cmake` | 0.1.58 | `jsonwebtoken` via `inklkunn-auth` (build-only) |
| `core_detect` | 1.0.0 | `proptest` via `inklkunn-markup` (dev-only); `proptest` via `inklkunn-signer` (dev-only) |
| `cpufeatures` | 0.3.1 | `argon2` via `inklkunn-auth`; `argon2` via `inklkunn-signer`; +5 more |
| `crypto-common` | 0.1.7 | `argon2` via `inklkunn-auth`; `argon2` via `inklkunn-signer`; +6 more |
| `cssparser` | 0.38.0 | `ammonia` via `inklkunn-core` |
| `digest` | 0.10.7 | `argon2` via `inklkunn-auth`; `argon2` via `inklkunn-signer`; +5 more |
| `displaydoc` | 0.2.7 | `ammonia` via `inklkunn-core` |
| `dtoa` | 1.0.11 | `ammonia` via `inklkunn-core` |
| `dtoa-short` | 0.3.5 | `ammonia` via `inklkunn-core` |
| `dunce` | 1.0.5 | `jsonwebtoken` via `inklkunn-auth` (build-only) |
| `equivalent` | 1.0.3 | locked but never built: an optional dependency of a dependency that no feature of this workspace enables (still scanned by deny and audit) |
| `errno` | 0.3.14 | `axum` via `inklkunn-web`; `rustix` via `inklkunn-core`; +3 more |
| `fallible-iterator` | 0.3.0 | `rusqlite` via `inklkunn-store` |
| `fallible-streaming-iterator` | 0.1.9 | `rusqlite` via `inklkunn-store` |
| `fastrand` | 2.5.0 | `ammonia` via `inklkunn-core` (build-only) |
| `filetime` | 0.2.30 | `tar` via `inklkunn` |
| `find-msvc-tools` | 0.1.15 | `jsonwebtoken` via `inklkunn-auth` (build-only); `rusqlite` via `inklkunn-store` (build-only) |
| `fnv` | 1.0.7 | `proptest` via `inklkunn-markup` (dev-only); `proptest` via `inklkunn-signer` (dev-only) |
| `form_urlencoded` | 1.2.3 | `ammonia` via `inklkunn-core`; `axum` via `inklkunn-web` |
| `fs_extra` | 1.3.0 | `jsonwebtoken` via `inklkunn-auth` (build-only) |
| `futures-core` | 0.3.34 | `axum` via `inklkunn-web`; `jsonwebtoken` via `inklkunn-auth` |
| `futures-task` | 0.3.34 | `axum` via `inklkunn-web`; `jsonwebtoken` via `inklkunn-auth` |
| `futures-util` | 0.3.34 | `axum` via `inklkunn-web`; `jsonwebtoken` via `inklkunn-auth` |
| `generic-array` | 0.14.7 | `argon2` via `inklkunn-auth`; `argon2` via `inklkunn-signer`; +6 more |
| `getrandom` | 0.4.3 | `jsonwebtoken` via `inklkunn-auth` |
| `hashbrown` | 0.17.1 | locked but never built: an optional dependency of a dependency that no feature of this workspace enables (still scanned by deny and audit) |
| `hmac` | 0.12.1 | `hmac` via `inklkunn-signer` |
| `html5ever` | 0.40.1 | `ammonia` via `inklkunn-core` |
| `http` | 1.5.0 | `axum` via `inklkunn-web` |
| `http-body` | 1.1.0 | `axum` via `inklkunn-web` |
| `http-body-util` | 0.1.5 | `axum` via `inklkunn-web` |
| `httparse` | 1.10.1 | `axum` via `inklkunn-web` |
| `httpdate` | 1.0.3 | `axum` via `inklkunn-web` |
| `hyper` | 1.12.0 | `axum` via `inklkunn-web` |
| `hyper-util` | 0.1.21 | `axum` via `inklkunn-web` |
| `icu_collections` | 2.4.0 | `ammonia` via `inklkunn-core` |
| `icu_locale_core` | 2.4.0 | `ammonia` via `inklkunn-core` |
| `icu_normalizer` | 2.4.0 | `ammonia` via `inklkunn-core` |
| `icu_normalizer_data` | 2.4.0 | `ammonia` via `inklkunn-core` |
| `icu_properties` | 2.4.0 | `ammonia` via `inklkunn-core` |
| `icu_properties_data` | 2.4.0 | `ammonia` via `inklkunn-core` |
| `icu_provider` | 2.4.0 | `ammonia` via `inklkunn-core` |
| `idna` | 1.1.0 | `ammonia` via `inklkunn-core` |
| `idna_adapter` | 1.2.2 | `ammonia` via `inklkunn-core` |
| `indexmap` | 2.14.2 | locked but never built: an optional dependency of a dependency that no feature of this workspace enables (still scanned by deny and audit) |
| `inout` | 0.1.4 | `chacha20poly1305` via `inklkunn-signer` |
| `itoa` | 1.0.18 | `ammonia` via `inklkunn-core`; `askama` via `inklkunn-web`; +11 more |
| `jobserver` | 0.1.35 | `jsonwebtoken` via `inklkunn-auth` (build-only); `rusqlite` via `inklkunn-store` (build-only) |
| `js-sys` | 0.3.106 | `jsonwebtoken` via `inklkunn-auth` |
| `jsonwebtoken` | 11.1.0 | `jsonwebtoken` via `inklkunn-auth` |
| `libc` | 0.2.191 | `ammonia` via `inklkunn-core`; `argon2` via `inklkunn-auth`; +13 more |
| `libsqlite3-sys` | 0.40.0 | `rusqlite` via `inklkunn-store` |
| `linux-raw-sys` | 0.12.1 | `rustix` via `inklkunn-core`; `rustix` via `inklkunn-signer`; +1 more |
| `litemap` | 0.8.3 | `ammonia` via `inklkunn-core` |
| `lock_api` | 0.4.14 | `ammonia` via `inklkunn-core` |
| `log` | 0.4.34 | `ammonia` via `inklkunn-core` |
| `maplit` | 1.0.2 | `ammonia` via `inklkunn-core` |
| `markup5ever` | 0.40.0 | `ammonia` via `inklkunn-core` |
| `matchit` | 0.8.4 | `axum` via `inklkunn-web` |
| `memchr` | 2.8.3 | `ammonia` via `inklkunn-core`; `askama` via `inklkunn-web`; +12 more |
| `mime` | 0.3.17 | `axum` via `inklkunn-web` |
| `mio` | 1.2.4 | `axum` via `inklkunn-web`; `tokio` via `inklkunn-web` |
| `new_debug_unreachable` | 1.0.6 | `ammonia` via `inklkunn-core` |
| `num-traits` | 0.2.19 | `proptest` via `inklkunn-markup` (dev-only); `proptest` via `inklkunn-signer` (dev-only) |
| `once_cell` | 1.21.4 | `jsonwebtoken` via `inklkunn-auth` |
| `opaque-debug` | 0.3.1 | `chacha20poly1305` via `inklkunn-signer` |
| `parking_lot` | 0.12.5 | `ammonia` via `inklkunn-core` |
| `parking_lot_core` | 0.9.12 | `ammonia` via `inklkunn-core` |
| `password-hash` | 0.5.0 | `argon2` via `inklkunn-auth`; `argon2` via `inklkunn-signer` |
| `percent-encoding` | 2.3.2 | `ammonia` via `inklkunn-core`; `axum` via `inklkunn-web` |
| `phf` | 0.14.0 | `ammonia` via `inklkunn-core` |
| `phf_codegen` | 0.14.0 | `ammonia` via `inklkunn-core` (build-only) |
| `phf_generator` | 0.14.0 | `ammonia` via `inklkunn-core` (build-only) |
| `phf_shared` | 0.14.0 | `ammonia` via `inklkunn-core` |
| `pin-project-lite` | 0.2.17 | `axum` via `inklkunn-web`; `jsonwebtoken` via `inklkunn-auth`; +1 more |
| `pkg-config` | 0.3.34 | `jsonwebtoken` via `inklkunn-auth` (build-only); `rusqlite` via `inklkunn-store` (build-only) |
| `poly1305` | 0.8.0 | `chacha20poly1305` via `inklkunn-signer` |
| `potential_utf` | 0.1.6 | `ammonia` via `inklkunn-core` |
| `precomputed-hash` | 0.1.1 | `ammonia` via `inklkunn-core` |
| `proc-macro-crate` | 3.5.0 | locked but never built: an optional dependency of a dependency that no feature of this workspace enables (still scanned by deny and audit) |
| `proc-macro2` | 1.0.107 | `ammonia` via `inklkunn-core`; `askama` via `inklkunn-web`; +21 more |
| `proptest` | 1.12.0 | `proptest` via `inklkunn-markup` (dev-only); `proptest` via `inklkunn-signer` (dev-only) |
| `pulldown-cmark` | 0.13.6 | `pulldown-cmark` via `inklkunn-markup` |
| `pulldown-cmark-escape` | 0.11.0 | `pulldown-cmark` via `inklkunn-markup` |
| `quick-error` | 1.2.3 | `proptest` via `inklkunn-markup` (dev-only); `proptest` via `inklkunn-signer` (dev-only) |
| `quote` | 1.0.47 | `ammonia` via `inklkunn-core`; `askama` via `inklkunn-web`; +21 more |
| `r-efi` | 6.0.0 | `jsonwebtoken` via `inklkunn-auth` (build-only); `rusqlite` via `inklkunn-store` (build-only) |
| `rand` | 0.10.3 | `proptest` via `inklkunn-markup` (dev-only); `proptest` via `inklkunn-signer` (dev-only) |
| `rand_core` | 0.10.1 | `argon2` via `inklkunn-auth`; `argon2` via `inklkunn-signer` |
| `rand_xorshift` | 0.5.0 | `proptest` via `inklkunn-markup` (dev-only); `proptest` via `inklkunn-signer` (dev-only) |
| `redox_syscall` | 0.5.18 | `ammonia` via `inklkunn-core` |
| `regex-syntax` | 0.8.11 | `proptest` via `inklkunn-markup` (dev-only); `proptest` via `inklkunn-signer` (dev-only) |
| `rusqlite` | 0.42.0 | `rusqlite` via `inklkunn-store` |
| `rustc-hash` | 2.1.3 | `askama` via `inklkunn-web` |
| `rustix` | 1.1.6 | `rustix` via `inklkunn-core`; `rustix` via `inklkunn-signer`; +1 more |
| `rustversion` | 1.0.23 | `jsonwebtoken` via `inklkunn-auth` (build-only) |
| `rusty-fork` | 0.3.1 | `proptest` via `inklkunn-markup` (dev-only); `proptest` via `inklkunn-signer` (dev-only) |
| `ryu` | 1.0.23 | `axum` via `inklkunn-web` |
| `scopeguard` | 1.2.0 | `ammonia` via `inklkunn-core` |
| `serde` | 1.0.229 | `axum` via `inklkunn-web`; `jsonwebtoken` via `inklkunn-auth`; +16 more |
| `serde_core` | 1.0.229 | `axum` via `inklkunn-web`; `jsonwebtoken` via `inklkunn-auth`; +16 more |
| `serde_derive` | 1.0.229 | `axum` via `inklkunn-web`; `jsonwebtoken` via `inklkunn-auth`; +16 more |
| `serde_json` | 1.0.154 | `jsonwebtoken` via `inklkunn-auth`; `serde_json` via `inklkunn-auth`; +8 more |
| `serde_path_to_error` | 0.1.20 | `axum` via `inklkunn-web` |
| `serde_urlencoded` | 0.7.1 | `axum` via `inklkunn-web` |
| `sha2` | 0.10.9 | `sha2` via `inklkunn-auth`; `sha2` via `inklkunn-core`; +2 more |
| `shlex` | 2.0.1 | `jsonwebtoken` via `inklkunn-auth` (build-only); `rusqlite` via `inklkunn-store` (build-only) |
| `signal-hook-registry` | 1.4.8 | `axum` via `inklkunn-web`; `tokio` via `inklkunn-web` |
| `signature` | 2.2.0 | `jsonwebtoken` via `inklkunn-auth` |
| `siphasher` | 1.0.4 | `ammonia` via `inklkunn-core` |
| `slab` | 0.4.12 | `axum` via `inklkunn-web`; `jsonwebtoken` via `inklkunn-auth` |
| `smallvec` | 1.16.4 | `ammonia` via `inklkunn-core`; `axum` via `inklkunn-web`; +1 more |
| `socket2` | 0.6.5 | `axum` via `inklkunn-web`; `tokio` via `inklkunn-web` |
| `stable_deref_trait` | 1.2.1 | `ammonia` via `inklkunn-core` |
| `string_cache` | 0.11.0 | `ammonia` via `inklkunn-core` |
| `string_cache_codegen` | 0.11.2 | `ammonia` via `inklkunn-core` (build-only) |
| `subtle` | 2.6.1 | `argon2` via `inklkunn-auth`; `argon2` via `inklkunn-signer`; +7 more |
| `syn` | 3.0.9 | `ammonia` via `inklkunn-core`; `askama` via `inklkunn-web`; +21 more |
| `sync_wrapper` | 1.0.2 | `axum` via `inklkunn-web` |
| `synstructure` | 0.14.0 | `ammonia` via `inklkunn-core` |
| `tar` | 0.4.46 | `tar` via `inklkunn` |
| `tempfile` | 3.27.0 | `proptest` via `inklkunn-markup` (dev-only); `proptest` via `inklkunn-signer` (dev-only) |
| `tendril` | 0.5.1 | `ammonia` via `inklkunn-core` |
| `tinystr` | 0.8.5 | `ammonia` via `inklkunn-core` |
| `tinyvec` | 1.13.3 | `unicode-normalization` via `inklkunn-auth`; `unicode-normalization` via `inklkunn-core`; +1 more |
| `tokio` | 1.54.1 | `axum` via `inklkunn-web`; `tokio` via `inklkunn-web` |
| `tokio-macros` | 2.7.2 | `axum` via `inklkunn-web`; `tokio` via `inklkunn-web` |
| `toml_datetime` | 1.1.2+spec-1.1.0 | locked but never built: an optional dependency of a dependency that no feature of this workspace enables (still scanned by deny and audit) |
| `toml_edit` | 0.25.17+spec-1.1.0 | locked but never built: an optional dependency of a dependency that no feature of this workspace enables (still scanned by deny and audit) |
| `toml_parser` | 1.1.5+spec-1.1.0 | locked but never built: an optional dependency of a dependency that no feature of this workspace enables (still scanned by deny and audit) |
| `tower` | 0.5.3 | `axum` via `inklkunn-web` |
| `tower-layer` | 0.3.3 | `axum` via `inklkunn-web` |
| `tower-service` | 0.3.3 | `axum` via `inklkunn-web`; `tower-service` via `inklkunn-web` |
| `typenum` | 1.20.1 | `argon2` via `inklkunn-auth`; `argon2` via `inklkunn-signer`; +6 more |
| `unarray` | 0.1.4 | `proptest` via `inklkunn-markup` (dev-only); `proptest` via `inklkunn-signer` (dev-only) |
| `unicase` | 2.10.0 | `pulldown-cmark` via `inklkunn-markup` |
| `unicode-ident` | 1.0.27 | `ammonia` via `inklkunn-core`; `askama` via `inklkunn-web`; +21 more |
| `unicode-normalization` | 0.1.26 | `unicode-normalization` via `inklkunn-auth`; `unicode-normalization` via `inklkunn-core`; +1 more |
| `universal-hash` | 0.5.1 | `chacha20poly1305` via `inklkunn-signer` |
| `untrusted` | 0.7.1 | `jsonwebtoken` via `inklkunn-auth` |
| `url` | 2.5.9 | `ammonia` via `inklkunn-core` |
| `utf8_iter` | 1.0.4 | `ammonia` via `inklkunn-core` |
| `vcpkg` | 0.2.15 | `rusqlite` via `inklkunn-store` (build-only) |
| `version_check` | 0.9.5 | `argon2` via `inklkunn-auth` (build-only); `argon2` via `inklkunn-signer` (build-only); +6 more |
| `wait-timeout` | 0.2.1 | `proptest` via `inklkunn-markup` (dev-only); `proptest` via `inklkunn-signer` (dev-only) |
| `wasi` | 0.11.1+wasi-snapshot-preview1 | `axum` via `inklkunn-web`; `jsonwebtoken` via `inklkunn-auth`; +1 more |
| `wasm-bindgen` | 0.2.129 | `jsonwebtoken` via `inklkunn-auth` |
| `wasm-bindgen-macro` | 0.2.129 | `jsonwebtoken` via `inklkunn-auth` |
| `wasm-bindgen-macro-support` | 0.2.129 | `jsonwebtoken` via `inklkunn-auth` |
| `wasm-bindgen-shared` | 0.2.129 | `jsonwebtoken` via `inklkunn-auth` |
| `web_atoms` | 0.3.0 | `ammonia` via `inklkunn-core` |
| `windows-link` | 0.2.1 | `ammonia` via `inklkunn-core`; `axum` via `inklkunn-web`; +4 more |
| `windows-sys` | 0.61.2 | `axum` via `inklkunn-web`; `rustix` via `inklkunn-core`; +3 more |
| `winnow` | 1.0.4 | `askama` via `inklkunn-web` |
| `writeable` | 0.6.4 | `ammonia` via `inklkunn-core` |
| `yoke` | 0.8.4 | `ammonia` via `inklkunn-core` |
| `yoke-derive` | 0.8.4 | `ammonia` via `inklkunn-core` |
| `zerofrom` | 0.1.8 | `ammonia` via `inklkunn-core` |
| `zerofrom-derive` | 0.1.8 | `ammonia` via `inklkunn-core` |
| `zeroize` | 1.9.1 | `chacha20poly1305` via `inklkunn-signer`; `jsonwebtoken` via `inklkunn-auth`; +1 more |
| `zeroize_derive` | 1.5.0 | `chacha20poly1305` via `inklkunn-signer`; `jsonwebtoken` via `inklkunn-auth`; +1 more |
| `zerotrie` | 0.2.5 | `ammonia` via `inklkunn-core` |
| `zerovec` | 0.11.9 | `ammonia` via `inklkunn-core` |
| `zerovec-derive` | 0.11.7 | `ammonia` via `inklkunn-core` |
| `zmij` | 1.0.23 | `jsonwebtoken` via `inklkunn-auth`; `serde_json` via `inklkunn-auth`; +8 more |
