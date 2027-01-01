# Security policy

## Deployment notes (read before you put it on a network)

1. **Declare your reverse proxy: `INKLKUNN_TRUSTED_PROXIES`.** The server has no TLS of its own and binds
   `127.0.0.1:8080` by default, so the usual deployment is a TLS proxy on the same host, which reaches the server as a
   *loopback* peer. Unless the proxy's address is listed in `INKLKUNN_TRUSTED_PROXIES` (comma-separated addresses,
   such as `127.0.0.1`), `X-Forwarded-For` is ignored, as it must be, and **every client counts as one address**: thirty bad passwords by anyone lock every password sign-in for fifteen minutes, and
   repeatably (the same budget holds the provider sign-in starts and the new accounts). `inklkunn serve` says so at
   every start, for **any** bind address, while no proxy is declared, and once more at run time the first time a loopback
   peer sends `X-Forwarded-For` while none is; and once more if a proxy you did declare sends a header that cannot be
   read (ports, `unknown`, none), which puts every client on the proxy's own address again. The header is read from
   the right and stops at the first address that is not a declared proxy, so what a client writes on its left is never
   believed. **List only the proxies' own addresses, never a network that clients are in**: a client inside a listed
   network would be counted as a proxy and could choose its own address.
2. **No core files.** The serving process holds the key store's derived master key for its whole life and a wiki's seed
   for the length of a signing call. It makes itself non-dumpable when it starts (`prctl(PR_SET_DUMPABLE, 0)`, which
   also stops another process of the same user from attaching with `ptrace` or reading `/proc/<pid>/mem`), and **your
   unit says `LimitCORE=0` as well** (systemd; `ulimit -c 0` or `--ulimit core=0` elsewhere), so a change to the first
   is not the only wall. Keep swap off, or encrypted, for the same reason.
3. **The secret file.** Owned by the service's user with mode `0400` or `0600`, outside the data directory and out of
   any backup that holds the key records (see below). The server **warns at start**, and does not refuse, when group or
   others can read or change it, or when its owner is neither the service's user nor root.
4. **The seed directory** is a tmpfs owned by the service's user (see below), and **an unclean stop is a reason to look
   at the host**.
5. **Two hosts, and the content host's query is a credential.** From 0.6.0 the server answers on an application host and a
   content host (`INKLKUNN_APP_ORIGIN`, `INKLKUNN_CONTENT_ORIGIN`). For a restricted wiki a file or a page's source is reached
   by an address signed for the reader, whose query opens that file for ten to fifteen minutes, so **the proxy must not log
   the content host's query** (inklkunn's own log never holds it). The operator's guide says how:
   [`docs/src/operator-hosts-and-proxy.md`](docs/src/operator-hosts-and-proxy.md).
6. **Backups are not encrypted, and the secret is kept apart from them.** `inklkunn backup` holds people's data and what
   moderation hid, and never the secret file; a backup restores only under the secret that made it. **A removal does not
   reach a backup made before it, and a restore of one brings the removed content back, with the old ids**: destroy the
   older backups once a removal has run. Encrypt a backup before it leaves the machine and keep the secret somewhere else:
   [`docs/src/operator-backup-and-restore.md`](docs/src/operator-backup-and-restore.md).
7. **Watch the server.** `GET /-/health` answers `ok` or `degraded` and nothing more to anyone, and `inklkunn status` says
   which wiki is in what state and why: [`docs/src/operator-watching.md`](docs/src/operator-watching.md). The guide as a
   whole is for evaluation and private deployments: [`docs/src/operator-guide.md`](docs/src/operator-guide.md).

## What inklkunn holds, and the risk it accepts

inklkunn signs changes **on behalf of its wikis**: each wiki has an author key and a maintainer key, and the
service holds both (roadmap decision DR-4; threat model residual risk **RR-1**). A compromise of the service
is therefore a compromise of every hosted wiki's signing keys, in the sense that the attacker could seal
changes that verify. The design bounds, detects and attributes that risk rather than denying it:

- keys live only in `inklkunn-signer`'s key store, reachable through one call that takes a recorded,
  accepted proposal (RFC 001 D-2, RFC 002 D-3, D-4). A CI gate keeps every other crate away from the store
  and the writable sandbox mounts, and a second gate fails if any public item of the signer crate mentions a
  seed, a secret or a key directory, so nothing it exports can return key material or the path of any;
  the right to make or change keys, and the right to say who a request is, are values that exist once per process
  (`KeyAuthority`, `IdentityAuthority`): the binary claims each for the code that is meant to use it, and a
  surface never holds either, so the compiler, and not only the gate, refuses a handler that builds an account
  principal or opens a key operation;
- the seeds are sealed at rest (Argon2id from the operator's secret, XChaCha20-Poly1305 per record, with the
  wiki, key ids and times bound in, so no record can be edited or moved to another wiki), and are decrypted
  only into a fresh directory on a tmpfs for the one call that signs, overwritten and removed afterwards.
  **A call sees only the seed it signs with**: `commit` the author seed, `seal` and `branch create` the
  maintainer seed, and `init`, `trust`, `mv`, `branch switch`, `verify` and `log` none, so a fault in the parser
  that reads a proposal's paths and content cannot reach the maintainer seed. **Every call runs under a memory
  ceiling sized from the repository and the change** (measured per verb on prikk 0.55.0, in
  `crates/inklkunn-signer/src/cost.rs`); a call that runs out of memory is reported as that, *not refused and not
  a failed verification*, together with where the repository is (nothing committed; one patch queued; sealed,
  not confirmed).
  **A server killed in the middle of a signing call (`SIGKILL`) cannot clean up after itself**: its
  decrypted seeds stay on the tmpfs until the next start, which removes them at once: a seed directory is held
  under a lock for the life of its call and the kernel drops the lock with a killed process, so a start removes
  every directory it can lock and none a live call holds, however long the call runs. Run the seed directory on a tmpfs that is not swapped to disk, owned by the
  service's user and writable by nobody else (the signer refuses anything else), and treat an unclean stop as a
  reason to look at the host (the next start reports how many directories it removed);
- **Two things write a repository without a key.** `archive export` (which writes prikk's own lock files inside
  `.prikk/` and refuses a read-only repository) and the checkpoint refresh (a `verify` that re-records prikk's
  checkpoint) run in the signer's **keyless writable mode** (`Maintenance`): the repository writable, no key store,
  no secret, no key directory mounted and no seed variable, under the same per-wiki write lock, so an export never
  runs beside an acceptance. An archive and a bundle hold every page, private ones included: they are written
  readable by the operator alone, and the operator decides where they go. A **wiki being created** is marked
  (`<id>.creating`) from before its first directory until its record is stored, and every start removes whole the
  creation of a process that was killed in between (the repository, the scratch directory and the sealed key
  record), so a kill leaves either a complete wiki or nothing;
- every sealed change carries the proposer and the acceptor in its signed message, and a reconciliation
  (a function today; no command or schedule runs it yet) compares the history with the acceptance records so
  an unrecorded seal is reported (RFC 002 D-5, D-7). One wiki has one writer at a time: every act that
  writes its repository or its key record takes an exclusive `flock` on a lock file in the data directory (never
  inside `.prikk/`), so the command line beside a running server and a second server process are refused at once,
  naming the process that holds it, and a killed holder leaves nothing to clear (RFC 004's lease is built on it);
  The read path's extracts in a wiki's scratch directory (the import's and the export's too, and the export's partial
  bundle beside its destination) are held the same way, one lock file beside each: a sweep removes a directory only
  after taking its lock without waiting, so a server, the command line and a container of its own share a data
  directory without removing each other's live extract (nothing is decided from `/proc`). **The data directory (and
  the directory an export is written to) must be on a local filesystem, or a bind mount of one,** where `flock` is one
  lock for every process that has the file open. **Network filesystems (NFS, SMB, any `local_lock` setup) are
  unsupported:** there `flock` may be per process or local to one host, so two hosts can each hold the same lock
  without either being told, and nothing in inklkunn detects that or promises a failure there. **Recovery's
  foreign-process check** (a `prikk` or `bwrap` of somebody else working in the repository) reads `/proc` and so sees
  only the processes of its own PID namespace: before a recovery, stop every process that writes the repository, in
  every container that shares the data directory;
- keys rotate per wiki (`inklkunn wiki keys rotate`; the runbook is `docs/KEYS.md`, including the cost of
  retiring a key under prikk 0.54.1), and the surface tells readers only what was checked (*Verified*, *Verification
  failed*, *Could not be checked now*), never that a person signed cryptographically (RFC 002 D-6, D-8).

**Signing in** is built to give nothing away: past the throttles every password attempt costs one Argon2id
verification whether the name exists or not (a stored hash nobody can verify included), and one answer covers
every way to fail. Attempts are counted **before** they are judged, so a burst of simultaneous guesses is held to
the limit as a sequence is. Failures are counted per sign-in name and per client address (the address from a
declared trusted proxy only) **in the memory of one process** (threat model RR-7): a restart forgets them, and a
deployment with several replicas needs the proxy to limit too. Locking a name after five failures lets someone
who knows it lock its owner out for fifteen minutes; that is the price of refusing a correct password while
locked, and the address throttle bounds how many names one client can lock. The account page asks for the password again
(to change it, to make a token) and counts those guesses in the **same bucket as the sign-in page**, per name, so
someone who holds a stolen session cannot guess there with a second budget, and can lock the name's owner out of
the sign-in page for the fifteen minutes. The owner, from a session of their own, **ends the thief's session at the
account page, which needs no password**. **Declare your reverse proxy**
(`INKLKUNN_TRUSTED_PROXIES`, the first of the deployment notes above): behind one that is not declared, every client
shares the proxy's address and thirty bad attempts by anyone lock everyone. A provider sign-in's start is counted
against the address and **given back when that sign-in succeeds**; the start answers only a person's own navigation
when the browser says what a request is (`Sec-Fetch-Mode`, `Sec-Fetch-Dest`), so another site's images, scripts and
frames cannot spend it (a link or script that sends the person's own tab there can spend one, and a start is given back only
when its sign-in succeeds); and the logins in flight are bounded per address as well as overall (an address is an IPv4 address or an
IPv6 /64, so one /48 can still push out other people's pending logins, whose harm is a sign-in to start again).
Redeeming an invitation is throttled like joining, and **given back when it succeeds** (people invited together behind
one address all get in; a refused try stays counted). A sign-in, a join or an invitation made while signed in ends
the session the request presented, **except through the provider**: the `Strict` session cookie is not sent on the
provider's callback, so the old session is not seen there and stays until it ends; end it from the account page.
Sessions and API tokens are stored as hashes; a copy of the database opens neither. An account holds at most a
hundred live sessions and a hundred live tokens; a sign-in beyond the hundredth is never refused, it ends the
account's oldest session. The session cookie is `SameSite=Strict`; the one-shot login-state cookie of an OpenID
Connect sign-in is `SameSite=Lax` (the provider's redirect must carry it back), and the callback is answered with
a small page that moves the browser on, never with a redirect, so the Strict cookie is sent on the next request. A password change
(from the account page: the current password is asked) ends **every** session, the one making the change included,
and revokes every token, and the page that answers sets a new session cookie and carries its new CSRF token, so a
leaked copy of the old cookie dies with the change; the new password, the ended sessions and the revoked tokens change
in one store step, so a failure leaves all three as they were. An administrator's reset and a disabling end every
session and revoke every token too. **Making an API token asks for the
password again** (an account with none, which signs in through a provider, needs a sign-in of the last ten minutes),
because a token outlives the session that made it. OpenID Connect accounts are
reached by the provider's issuer and subject and by nothing else (**never by e-mail address**: the provider's other
claims are not read): the operator links one (`inklkunn account link`, audited), an invitation may be redeemed with
the provider instead of a password, and a first sign-in makes an account only where `INKLKUNN_JOIN` is `provider` or
`anyone` (off by default; **a public provider makes `provider` open registration**). The provider is switched on by
`INKLKUNN_OIDC_ISSUER` and `INKLKUNN_OIDC_CLIENT_ID`; the client secret is read from the file
`INKLKUNN_OIDC_CLIENT_SECRET_FILE` names (readable by the server's user only). The server reaches the provider only
through its egress guard and a confined, memory-limited `curl`.

The **operator's secret** opens every wiki's keys: it is a file named by the operator (never stored beside the
records), 16 to 1024 bytes, and anyone who holds both it and the key records holds every wiki's keys. Keep it
out of backups of the key records, readable by the server's user only, and long and random. There is **no
second factor** on local accounts in v1 (threat model RR-4); an OpenID Connect provider that enforces one is the
interim answer.

**The serving process opens the key store** (it did not in 0.1.0; threat model RR-1, RR-11). `inklkunn serve`
reads the operator's secret from the file `INKLKUNN_SECRET_FILE` names **at start** (not once: the sweep of leftover seed
directories, the start-up recovery and the acceptor each open the signer, so up to three times, and each copy is
zeroized when its signer is dropped), and opens the key store in `INKLKUNN_KEY_DIR`; a wiki's seed is decrypted onto the tmpfs (`INKLKUNN_SEED_DIR`) for the one signing
call that needs it and removed with the call. The secret is **never asked for on a terminal**, never read from an
environment variable, and never written to a log line or a page (a test searches both for its value). What the
signer checks, and what it does not:

- **The secret file**: an absolute path; a symbolic link is followed (secret mounts are often links) and the target
  must be a regular file; 16 to 1024 bytes once the line breaks at its end are taken off (so `echo` and an editor
  give the same secret). **It does not refuse on the file's owner or mode** (a Kubernetes secret mount is 0644 by
  default), **it warns at every start** when group or others can read or change it or its owner is neither the service's
  user nor root: make it owned by the service's user with mode 0400 or 0600, outside the data directory and out of any
  backup that holds the key records. Anyone who can read it, and the key records, holds every wiki's keys.
- **The key directory**: made with mode 0700 when it is absent; when it is there, it must be a real directory (not a
  link) that group and others cannot enter (any permission bit for them refuses the start of the signer). The sealed
  records inside are mode 0600. A key directory with no key store in it is refused, never made into one, by the
  server: only `inklkunn wiki create` and `wiki keys create` make a store.
- **The seed directory**: absolute, on a tmpfs or ramfs, owned by the user the server runs as, and not writable by
  group or others; the server makes it mode 0700 itself and refuses a directory it cannot do that to.
- **bubblewrap** must work on the host: every prikk call the signer makes is confined (`--dev-unconfined` is for
  development and prints a banner). See *What a host needs for confinement* below.

### What a host needs for confinement

The server and every command refuse to run prikk at all, unless started with
`--dev-unconfined`, when a probe (a confined `/usr/bin/true`) fails, and the refusal carries bubblewrap's own first line.
What the probe needs:

- **`bwrap` and `prlimit` (util-linux) on `PATH`**, and the host's usual `/usr` with its loader. **The sandboxes lay out
  their root from the host's own** (`/bin`, `/sbin`, `/lib`, `/lib64` and `/lib32`: a link is recreated with its own
  target, a real directory is bound read-only, an absent entry is left out), so Arch's `/lib64 -> usr/lib` and Debian's and
  Ubuntu's `/lib64 -> usr/lib64` both work. **Releases 0.1.0 and 0.2.0 assumed Arch's layout, and on Debian and Ubuntu
  (and in their image) could not confine anything** (`bwrap: execvp /usr/bin/true: No such file or directory`; IS-19):
  there, 0.2.0 starts only under `--dev-unconfined`.
- **Unprivileged user namespaces.** The kernel must allow them (`user.max_user_namespaces` above 0, and on a kernel that
  has the switch `kernel.unprivileged_userns_clone=1`). **On Ubuntu 24.04 and later, AppArmor restricts them by default:**
  `sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0` (persist it in `/etc/sysctl.d/`) or give `bwrap` an
  AppArmor profile; CI does the former. A host that refuses says `bwrap: setting up uid map: Permission denied` or
  `No permissions to create new namespace`.
- **In a container**, the container runtime's own defaults get in the way, because bubblewrap makes namespaces and
  mounts `/proc` itself. Run the image with `--security-opt seccomp=unconfined --security-opt apparmor=unconfined
  --security-opt systempaths=unconfined` (docker's names), as the user the image sets (`inklkunn`, uid 10001), on a
  host that allows user namespaces as above. Podman's names are `--security-opt seccomp=unconfined --security-opt
  unmask=ALL`, **measured on a host without AppArmor**: on Debian or Ubuntu podman's default AppArmor profile may refuse
  the mounts too, and `--security-opt apparmor=unconfined` is then needed as well. **Podman 6.2.1 also takes docker's name
  for the third setting** (`--security-opt systempaths=unconfined` gave the same result as `unmask=ALL`), so one command
  line runs under both. Without these settings the probe says `bwrap: Can't mount proc on /newroot/proc: Operation not
  permitted` (measured under podman) or `No permissions to create new namespace`. The release workflow runs the built
  image once, with the docker names, before it pushes it: `wiki create` on a scratch volume, which cannot succeed unless
  prikk is confined. **Docker itself has not been run by hand**: what was run by hand is podman, and docker's names are the
  ones the release workflow's run is made with.
  **What each setting was measured to be needed for, under rootless podman 6.2.1** (crun 1.31, Linux 7.3, no AppArmor on
  the host, the image built from this repository's `Dockerfile` on Debian 12, pasta networking): with none of the three
  settings the probe fails as above; with the `/proc` setting alone (`systempaths=unconfined`, or `unmask=ALL`) `wiki
  create` succeeds, and so it does with the `/proc` setting and either of the other two left out. So on that runtime and
  host only the `/proc` setting was needed, because podman's default seccomp profile let bubblewrap through and the host
  has no AppArmor profile to refuse it. That says nothing about docker's default seccomp profile or about AppArmor, which
  this host cannot show; **all three stay in the settings above** until a host that has them has been measured.
  **What the three settings take away.** Each lifts a layer the container runtime puts around every process in the
  container: `seccomp=unconfined` drops docker's default seccomp filter, **which opens the whole system-call surface to
  the server** (it is network-facing), not only the namespace and mount calls bubblewrap makes; `apparmor=unconfined`
  drops its default AppArmor profile (the one that refuses bubblewrap's mounts); and `systempaths=unconfined` drops the
  masks and read-only remounts over parts of `/proc` and `/sys` (the ones that refuse bubblewrap's own `/proc`).
  **With them lifted the server and everything it starts in the container lose those layers**, not only bubblewrap's
  children, so **bubblewrap's sandbox around prikk and around `curl` is then the confinement inside the container**;
  what stays is the container's own isolation from the host (its namespaces and cgroups, its capability set, and the
  unprivileged user). The image carries setuid programs (`su`, `mount`), which that user can still run unless the next
  options are given. An operator who cannot accept this runs the server on the host instead, where only user namespaces
  are needed (none of the container's seccomp, AppArmor or `/proc` settings is involved). An operator who runs the
  container gives it these three settings and the volumes it names, and nothing more: no added capabilities, no
  `--privileged`.
  **What an operator adds back.** Beside the three settings, bubblewrap works with **`--cap-drop ALL`** (the server and
  bubblewrap use user namespaces, not capabilities), **`--security-opt no-new-privileges`** (the setuid programs gain
  nothing) and **`--read-only`** with **`--tmpfs /tmp`** (the root is read-only; the server writes to the data volume,
  to the seed directory (`/dev/shm`, which the runtimes mount as a tmpfs) and, if you keep the secret file there, to
  `/tmp`). The release workflow's run of the image is made with all of them.
  **Measured under podman 6.2** with the image built from this repository's `Dockerfile` (on Debian 13 with bubblewrap
  0.12, not the Debian 12 the release builds on): `wiki create` succeeds with each of them alone and with all of them
  together, and in the container the effective and bounding capability sets are empty, `NoNewPrivs` is 1 and `/usr` is
  read-only; `serve` starts under all of them and says `prikk … (confined by bubblewrap)`. Podman's `--read-only`
  already gives `/tmp` a tmpfs; docker's does not, hence the explicit `--tmpfs /tmp`. **Measured under docker** in the
  release rehearsal of 2026-11-17 (workflow run 44103325108): the release's own image on Debian 12, amd64 and arm64, ran
  `wiki create` confined with the three settings and all four additions.
- **The data directory's filesystem** must support `flock` between the processes that share it (see `INKLKUNN_DATA_DIR`).

### When the server cannot sign

**A server started without the means to sign still serves.** If the secret file is not there, or the key store does
not open (a wrong secret, a key directory open to others, no keys made yet, a seed directory that is not on a
tmpfs), the server prints **one line** at start that names the setting and the cause, serves every page, **still
stores proposals and comments**, and refuses **every change to the history** (an acceptance) with one plain sentence
(*this server is not set up to sign changes into the history …*). It does not
ask for the secret and does not try again on its own: fix the cause and restart. Accepting a proposal from the web
and the command line (`wiki import-folder`, `wiki recover`, `wiki export`, key rotation) take the same per-wiki
write lock, so a command beside a running server is told the wiki is busy, naming the process that holds it.

**A wiki made under prikk 0.57.0 is format 8, and an older prikk refuses it.** The floor stays prikk 0.54.0, but prikk
0.57.0 makes new repositories in format 8 (`.prikk/FORMAT` holds `8`; 0.55.0 and 0.56.0 wrote 7), never upgrades an
existing one by itself, and prikk 0.55.0 and 0.56.0 refuse a format-8 repository on every command
(`error: unsupported format version: 8`). So an operator who creates wikis under 0.57.0 and later puts an older prikk
back loses those wikis until prikk 0.57.0 (or a later one) returns: pages are served only from what is cached, nothing is accepted, and the
log of each call says `prikk … cannot open this repository: it is format 8 …`. **That is a mismatch, not a case for
recovery, only where the running prikk is known not to read the format** (format 8 is read from 0.57.0 on: one table in
`inklkunn-prikk`): the wiki is not flagged, its verification record keeps its last verdict, readers are shown *could not
be read now* (never the version), and the repository is exactly as it was. Put the prikk that made the wiki back, or
restore the wiki from a backup made before. **The same sentence from any other prikk** (0.57.0 or later saying format 8,
or any prikk naming a number it is not known to refuse, or prikk's own *integrity error* for a marker that is no format
number at all, such as `8` with a carriage return, a leading space, a word or an empty file) **is a damaged or unknown
format marker**: the check records a failed verdict, the wiki is flagged, recovery stops at `format-marker`, and nothing
says the repository is intact (`docs/RECOVERY.md`). **Only a check flags the wiki**: one runs when somebody presses the
wiki's verify button, and after an accepted change is sealed (each of these is throttled together, at most one check
a minute for a wiki, so a seal within a minute of the last check runs none), and after a key retirement ends or is
given up (never throttled: the operator at the host asks); until then readers see *could not be read now* and the
badge shows the last verdict. The format prikk wrote is kept in the wiki's store record when the wiki is created
(`prikk_format_version`, for information: nothing reads it to decide anything, prikk is always the one asked).

The **bootstrap signer** over a plain-text key directory exists only behind the `bootstrap` cargo feature, for
tests; the gate fails if a product crate enables it.

## What still holds hidden content

**Hiding is not removal** (RFC 006 D-8, threat model RR-15). A moderator can hide the content, the summary or the author of
a revision, or the body or the author of a comment, behind a tombstone: the wiki stops showing it, and says what kind of
reason it was hidden for. What still holds the content: the repository (prikk keeps every object), this server's backups
and `archive export`, and any copy made before the hide. Only the person who runs this server can remove it for good, from the command line:
that takes it out of the repository and the store, and does not reach a backup, an export or a copy made before the removal, or one outside
this server. It is **0.7.0's** (`inklkunn wiki remove`, and `inklkunn account delete` for a person's name); the operator's guide
has its page ([`docs/src/operator-removal.md`](docs/src/operator-removal.md)), and what it cannot reach is listed
[below](#what-a-removal-does-not-reach).

- **A person who must have content removed cannot get that from the moderation form.** The form hides; it does not
  erase. Content that must not exist (a court order, a leaked secret, personal data a law says to delete) needs the
  operator's removal (`inklkunn wiki remove`, 0.7.0): the operator names the hiding acts, reads the plan, and runs it. The claim
  is exactly this: **no line of it survives whole anywhere inklkunn reads or writes, except where the plan lists it**, and what
  the removal does not reach is below.
- **Anyone who is given the repository can read what was hidden.** That is every clone, every backup and every archive
  made before the hide, and a read-only host of the repository, if the operator ever offers one.
- **What the wiki's own export does.** `inklkunn wiki export <wiki> --bundle <dir>` made **after** a hide leaves the hidden
  part out: an entry of `history/<page id>.jsonl` or of a claim thread whose content, summary or author is hidden is marked
  `suppressed` (a list of `content`, `summary` and `author`) with its `reasons` (the same reason categories the moderation
  log shows), omits that part, and names the person only for what is not hidden (`users.yaml`). The manifest says that the
  bundle carries such entries (`inklkunn.tombstones`, and a `fidelity.dropped` line); `wiki import-folder` refuses a
  bundle that says so (it imports no tombstones), while `wiki import-bundle` reads the history as the bundle gives it and
  says of a part the other wiki hid that it was *hidden in the wiki it was imported from*, never receiving the hidden text.
  A bundle made **before** the hide, and every `--archive` (prikk's own,
  which holds every object), still hold what was hidden.
- **What an import brings, and what it keeps for good.** `inklkunn wiki import-bundle` makes a new wiki from a bundle's
  folder, and it is the operator's act (never a web route). **Its checksums show that the files are the ones that were
  written, never who made them or that what they say is true**: anyone can write them. **The names a bundle's history
  carries become part of the repository's signed history**, as text and never as an account, and **only the operator's
  removal takes one out** (`inklkunn wiki remove <wiki> --plan --imported-name -`, 0.7.0: the name is read from standard
  input, never an argument, and the plan lists where else it is found): the dry run (`--dry-run`)
  says how many people the history names before anything is written, and a `users.yaml` entry with an e-mail address
  refuses the import.
- **An import never sets what only a curation sets.** `wiki import-bundle` writes a claim or a source without its community status, its review day and its availability (the claim arrives unsettled, after the history, and a curation proposal can then set what it sets for any claim), says in the dry run, in the report and in the history how many it left out, and **leaves out a claim or a source that is retired** (retiring is a curation here: an import neither writes a retirement nor takes one back, and says how many it did not import).
- **What `inklkunn backup` holds.** A backup (`inklkunn backup --to <file | ->`, 0.6.0) is one archive of the repositories, the
  service store and the key records, and it **holds what moderation hid**: the repositories in it keep every object, hidden or
  not, as they do on disk. It is **not encrypted**, and says so on standard error
  every time it is made (it holds people's names, password hashes and API token hashes besides); encrypt it before it leaves the
  machine, and keep the secret file apart from it (the archive never holds the secret, and the key records in it are sealed
  under it). **A restore brings back what was hidden after the backup was taken**: its summary says that moderation hides, restrictions, protections, role grants and invitations are as they were at the backup's
  time, so a hide or a restriction made since is gone, and the operator is to check them. It also removes every session and
  revokes every API token, and that is **all it does to access**: accounts, passwords, grants and invitations are as they were at
  the backup's time, so an account disabled since is enabled again, an old password works again, a grant taken away is back and a
  used invitation can be used again, and the operator is to check them (`docs/src/operator-backup-and-restore.md`).
- **A tip's page content cannot be hidden; one attachment can.** The text of a page at the tip is in every export as it is: its
  summary and its author can be hidden, and its content is first reverted or removed by a proposal. **One attachment at the tip can
  be hidden, with its sidecar, by a moderator** (one file at a time, `410` and a tombstone where it was shown, threat model C-15i),
  and `wiki export` made **after** the hide leaves the file and its sidecar out and says so in its manifest
  (`inklkunn.tombstones.files`: how many, by reason, never a name). A bundle made before the hide, every `--archive`, and every
  backup still hold the file.

### What a removal does not reach

The plans, the outcome of a run that ends and the operator's guide say this, in these words:

- Every backup, export and archive made before the run still holds the content, and a restore of one brings it back, with the old ids.
- Copies outside this server: clones, archives given away, another wiki that received this one's history.
- The disk's freed blocks (the old repository's files, the store's earlier file), filesystem snapshots and host backups.
- The store file's free pages, until `inklkunn compact` has run (with `serve` stopped).
- What this plan lists: shared lines, near copies and the strings found, each by place. An edited copy that shares neither a whole line nor eight words in a row (twenty characters in a row, in a script written without spaces) is not found.
- The author of a hidden proposal that is still open: the store keeps the link to the account (an id), because it is whose proposal this is; the text is redacted. Close the proposal and plan again to clear it.
- The moderation record keeps the account id of the person a hiding was about (`tombstones.affected`) and of the person who appealed (`appeals.appellant`). They are the record of a decision about that person, and how they see, on their own page, what was done to their writing: a hiding whose content was removed is shown there as removed, and nothing in them is a name.
- An imported change's source: `Imported-From`, `Imported-Rev` and `Imported-At` stay, and the source names its author.
- A name written in free text by someone else, and the same person under an imported history: inklkunn cannot tell them apart.
- The name of a hidden author in the person's other changes: one hide takes it out of one change; delete the account to take it out of all.
- Old block ids stay in `Rebuilt-From:` and the id map. They commit to the old history but say nothing without it.

**The claim is this and no more:** *no line of it survives whole anywhere inklkunn reads or writes, except where the plan lists it.* The run takes no backup of its own: the old repository is kept until the swap, and covers a kill. A restore of a backup made before a removal undoes it (the summary of `inklkunn restore` says so).

## Reporting a vulnerability

Please report privately through GitHub's security advisories for this repository
(**Security → Report a vulnerability**), or to the maintainer named in `Cargo.toml`. Do not open a public
issue. You will get an acknowledgement within seven days and a decision on severity and timeline after
triage; fixes ship as a release with a `CHANGELOG.md` entry naming the advisory.

## Supported versions

Until 1.0, only the latest release is supported. Security fixes are not backported.

## Dependencies and upstream

Dependency advisories are triaged on a fixed ladder (upgrade; remove the path; a scoped, reasoned ignore;
never silence) in CI on every push, at every release, and at every RFC disposition checkpoint on a freshly
fetched advisory database (`docs/dependency-policy.md`). inklkunn's storage is
prikk; a prikk security release moves inklkunn's floor by the re-baseline procedure in `docs/UPSTREAM.md`.
