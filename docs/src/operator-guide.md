# The operator's guide

This guide is for evaluation and private deployments; a public deployment waits for the assistive-technology test and an external security review.

This guide is in English only. The application's own pages are in English and Japanese; the guide for the person who runs the server is not translated.

## What a public deployment waits for

- **The assistive-technology test.** A test of the pages with the assistive technology itself, by people who use it,
  has not been done.
- **An external security review.** The design, its threat model and its gates are the project's own work, read by
  reviewers the project chose; a review by someone outside it has not been done.

Content can be removed for good: see [Removing content for good, and deleting an account](operator-removal.md),
which says first what a removal cannot reach.

If you run inklkunn for yourself, your team or an organisation whose members you know, none of this stops you. Read
[SECURITY.md](https://github.com/prikk-vcs/inklkunn/blob/main/SECURITY.md) first, in particular what the service holds
(the signing keys of every wiki) and the risk it accepts.

## What you are running

- **One binary, `inklkunn`.** `inklkunn serve` is the server. The other commands (`wiki …`, `account …`, `backup`,
  `restore`, `status`, `audit export`) are run on the same host, as the same user, with the same settings.
- **prikk**, the version-control tool each wiki's pages and history are stored in, version 0.54.0 or later, on the
  host's `PATH` (or named by `INKLKUNN_PRIKK`). The container image carries one.
- **bubblewrap (`bwrap`) and `prlimit`** (util-linux): every call to prikk runs confined and under a memory ceiling,
  and the server and every command refuse to run prikk at all when the host cannot confine it. What a host needs for
  that is in [SECURITY.md](https://github.com/prikk-vcs/inklkunn/blob/main/SECURITY.md) (*What a host needs for
  confinement*).
- **`curl` and the system's CA bundle**, only if you sign people in through an OpenID Connect provider.
- **A reverse proxy with TLS.** The server speaks plain HTTP and has no TLS of its own.
- **A data directory** with the store, the wikis' repositories and the sealed key records, and **a secret file** that
  opens the key records. The secret is kept apart from everything else: see
  [Where the secret lives](operator-backup-and-restore.md#where-the-secret-lives).

`inklkunn --version` says the build, the prikk floor it needs, and the prikk it finds on this host.

## The pages of this guide

1. [Two hosts, the proxy and TLS](operator-hosts-and-proxy.md): the two names the server answers to, which one
   serves what, and what the proxy must and must not do.
2. [Running the server](operator-running.md): the settings, the secret, the data directory's layout, the first start,
   the container and a service unit.
3. [Backup, restore and upgrading](operator-backup-and-restore.md): taking a backup and encrypting it, restoring it,
   what a restore brings back as it was, and upgrading.
4. [Watching the server](operator-watching.md): the health answer, `inklkunn status`, the counters and the log.
5. [Removing content for good, and deleting an account](operator-removal.md): what a removal cannot reach (first), the
   plan, the run, `--abandon` and `--finish`, `inklkunn compact` and the older backups.

## The order to do it in

1. Choose two host names and point both at the proxy; get a certificate for both.
2. Install prikk, bubblewrap and `prlimit`, and the `inklkunn` binary or its image.
3. Make the service's user, the data directory and the secret file.
4. Write the settings file.
5. Make the first wiki (`inklkunn wiki create`), and the first administrator's invitation (`inklkunn account invite`).
6. Start `inklkunn serve` and put the proxy in front of it, with the content host's query string not logged.
7. **Take a backup, encrypt it, and restore it once into scratch directories** before you rely on it.
8. Keep the secret apart from the backups.
