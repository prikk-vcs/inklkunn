# Running the server

## The settings

Every setting is an environment variable named `INKLKUNN_…`. The table of all of them, with their meaning and their
defaults, is at the top of
[`crates/inklkunn/src/config.rs`](https://github.com/prikk-vcs/inklkunn/blob/main/crates/inklkunn/src/config.rs);
this guide names the ones a deployment needs. Four are required:

| Setting | Meaning |
|---|---|
| `INKLKUNN_DATA_DIR` | the data directory (absolute); [its layout](#the-data-directorys-layout) is below |
| `INKLKUNN_SECRET_FILE` | the file with the secret that opens the key records (absolute, 16 to 1024 bytes) |
| `INKLKUNN_APP_ORIGIN` | where pages and the API are served, such as `https://wiki.example` |
| `INKLKUNN_CONTENT_ORIGIN` | where files and page sources are served: [another host](operator-hosts-and-proxy.md) |

The ones a deployment usually adds: `INKLKUNN_BIND` (default `127.0.0.1:8080`), `INKLKUNN_TRUSTED_PROXIES` (the
proxy's own address; [see the proxy page](operator-hosts-and-proxy.md#the-proxy-and-tls)), `INKLKUNN_KEY_DIR`
(default `<data dir>/keys`), `INKLKUNN_FILE_MAX_BYTES` (the largest file the content host serves) and
`INKLKUNN_JOIN` (who may make an account without an invitation; the default, `off`, means nobody).

**Put them in one file** and give it to every command that takes `--config FILE` (`serve`, `backup`, `restore`,
`wiki import-folder` and `wiki import-bundle`): one `NAME=value` per line, `#` for comments, no quotes. The environment
wins over the file, and a name that is not a setting is refused with its line number, so a typo cannot mean the default.

```sh
# /etc/inklkunn/inklkunn.conf
INKLKUNN_DATA_DIR=/var/lib/inklkunn
INKLKUNN_SECRET_FILE=/etc/inklkunn/secret
INKLKUNN_APP_ORIGIN=https://wiki.example
INKLKUNN_CONTENT_ORIGIN=https://files.wiki.example
INKLKUNN_TRUSTED_PROXIES=127.0.0.1
```

The other commands (`wiki create`, `wiki keys`, `account`, `audit export`) read the environment only. With a
file like the one above (values with no spaces or quotes) the shell can load it for them:

```sh
sudo -u inklkunn sh -c 'set -a; . /etc/inklkunn/inklkunn.conf; exec inklkunn wiki keys status handbook'
```

## The secret

The secret opens every wiki's sealed signing keys, and it tags every backup. Make it once, readable by the service's
user alone, **outside the data directory**:

```sh
install -d -m 0700 -o inklkunn -g inklkunn /etc/inklkunn
( umask 077; head -c 48 /dev/urandom | base64 -w0 > /etc/inklkunn/secret )
chown inklkunn:inklkunn /etc/inklkunn/secret && chmod 0400 /etc/inklkunn/secret
```

Trailing line breaks are not part of it. The server warns at start when others can read or change the file, or when
its owner is neither the service's user nor root. This release has no command that changes it; choose it once and
[keep it apart from the backups](operator-backup-and-restore.md#where-the-secret-lives).

## Install

- **prikk** 0.54.0 or later, and `bubblewrap` and `prlimit` from your distribution. This release is tested with prikk
  0.54.0 (the floor) and 0.72.0. A wiki made on prikk 0.63.0 or later is repository format 10, which prikk 0.62.0 and
  earlier do not open: **once a server has made a wiki, do not move it back to an older prikk.** After you change the
  prikk the server runs, restart the server; it reads prikk's version when it starts.
- **inklkunn:** the release's tarball `inklkunn-x86_64-unknown-linux-gnu.tar.gz` (or the `aarch64` one, each with its `.sha256`) holds the
  `inklkunn` binary, which needs glibc 2.35 or later. Its provenance is attested: `gh attestation verify <tarball> --repo prikk-vcs/inklkunn`.
- **The service's user**, which owns the data directory and the secret and runs every command:

```sh
useradd --system --home-dir /var/lib/inklkunn --shell /usr/sbin/nologin inklkunn
install -d -m 0700 -o inklkunn -g inklkunn /var/lib/inklkunn
```

Start with `inklkunn --version` (it names the prikk it finds):

```text
inklkunn <version> (commit <commit>; requires prikk >= 0.54.0, bubblewrap, prlimit; found prikk 0.54.0)
```

Then confirm the host can confine prikk: the first `wiki create` below refuses, with bubblewrap's own words, if it
cannot. In a container that has none of [the settings below](#the-container) it said:

```text
inklkunn: bubblewrap cannot confine a process here (`bwrap`): bwrap: Can't mount proc on /newroot/proc: Operation not permitted; install bubblewrap and allow user namespaces, or, for development only, start with --dev-unconfined
```

## The first start

Make the first wiki, and an invitation for its administrator. Both are run as the service's user with the settings above:

```sh
sudo -u inklkunn sh -c 'set -a; . /etc/inklkunn/inklkunn.conf; \
  inklkunn wiki create handbook --name "Documentation" --visibility public'
sudo -u inklkunn sh -c 'set -a; . /etc/inklkunn/inklkunn.conf; \
  inklkunn account invite --role admin --wiki handbook'
```

`wiki create` makes the wiki's repository and its keys (and the key store, if this is the first), and says:

```text
inklkunn: made a new store at <data dir>/store.sqlite
created wiki handbook (01a233ef-8812-7b08-8667-f70a8e81594d)
  name:            Documentation
  repository:      <data dir>/wikis/01/01a233ef-8812-7b08-8667-f70a8e81594d
  first block:     52d9587dd21851cf723421c8e31fa87f7b8b00847a6d88d015b9126357bbdc20
  author key:      inklkunn-01a233ef-8812-7b08-8667-f70a8e81594d-author
  maintainer key:  inklkunn-01a233ef-8812-7b08-8667-f70a8e81594d-maintainer
```

`account invite` prints **a one-time link, once**, under the application origin, valid for seven days; the person opens
it and makes their account:

```text
An invitation was made. It works once and ends at 2026-12-08T23:27:46Z (UTC).
https://wiki.example/-/invite/inv_<token>
This link is shown only now and cannot be shown again. Pass it on to the person it is for.
```

(`<data dir>` and `<token>` stand for what a run puts there; the wiki id, the times and the block id are one run's.) A
wiki's slug cannot be a word the service keeps for itself (among them `api`, `admin`, `docs`, `help`, `search`, `static`,
`users` and `wikis`): `wiki create docs` says *`docs` is not a usable slug (that name is reserved for the service)*.
Then start the server (below), with the proxy in front. **Make the first wiki before the server's first start**: the
server opens its signing keys when it starts, and one started before any wiki exists says `signing=no` and
`start.signer_off` (see [the log](operator-watching.md#what-a-start-says)) and refuses every change to the history until
it is started again.

## The data directory's layout

```text
<data dir>/                      INKLKUNN_DATA_DIR, owned by the service's user
  store.sqlite                   the service's records: accounts, sessions, API tokens, invitations,
                                 proposals, reviews, moderation, and the audit trail
                                 (beside it, store.sqlite-wal and -shm while the server runs)
  keys/                          INKLKUNN_KEY_DIR (mode 0700): the sealed key records, a store.json header
                                 and one *.key.json per wiki; they open only with the secret
  wikis/<aa>/<wiki id>/          a wiki's repository: its pages, files and signed history (inside, .prikk/)
  wikis/<aa>/<wiki id>.lock      the wiki's write lock
  wikis/<aa>/<wiki id>.scratch/  scratch space for reading the wiki
  wikis/<aa>/<wiki id>.import-report.txt   what a bundle import's plan said (see the backup page)
  .backup-<random>/              a backup's staging directory, while it runs (mode 0700)
  .restoring/                    a restore's staging directory, while it runs, or if it was killed
  status.json                    the server's counters, rewritten every ten seconds
```

`<aa>` is the first two characters of the wiki's id. A wiki's name appears nowhere on disk.

- **On prikk 0.66.0 and later, a wiki that retired a key takes no change** (transitional, until inklkunn 0.8.0 converts
  it; `docs/KEYS.md`). prikk 0.66.0 writes nothing on history that a key taken out of the repository's trust signed, and
  that is how inklkunn 0.7.0 retires a key. A contributor reads *Not signed: this wiki cannot take changes right now*
  (or *Not created: …* for a view); nothing is committed and the proposal is kept; the log says
  `event=acceptance.failed` with `word=history-frozen`. `inklkunn wiki keys status <wiki>` and every refused write name
  the prikk that still writes the wiki: from the first prikk that reads its format to 0.65.x. Run that one for the
  server. Do not follow prikk's own advice in its refusal (add the key back, then retire it with prikk): the retired key
  is trusted again in between, and can sign. On 0.66.0 and later a key retirement is refused before anything is
  written; a rotation that keeps the old key is not affected.
- **Do not run `prikk branch close` on a wiki's repository.** inklkunn closes no branch, and prikk does not open a closed
  one again.
  - **If you did not do it, and no one you know did:** closing a branch needs a maintainer key the repository trusts, and
    whoever can write the repository's files can add one of their own. Treat the wiki's maintainer key as exposed and the
    data directory as written by someone else: follow the compromise runbook in `docs/KEYS.md`.
    `prikk trust maintainer list` in the repository shows every key it trusts.
  - **The repository's current branch is closed, and `heads/main` is open:** every change to that wiki is refused. A
    contributor reads *Not signed: this wiki's history cannot take changes now*; the log says `event=acceptance.failed`
    with `word=history-blocked`; `inklkunn wiki recover <wiki> --plan` says which branch it is. To repair it: stop the
    server; in the wiki's directory (`wikis/<aa>/<wiki id>/`) run `prikk branch switch heads/main` there as the service's
    user. If prikk answers that the switch is in the way of its files (prikk before 0.64.0), move everything except
    `.prikk` to a place outside the data directory first, then run it again; start the server. The command needs no
    key, and the closed branch stays closed. **Keep what you moved until the wiki takes changes again.**
  - **Another view is closed:** it takes no more changes, the wiki no longer lists it, and its pages say *This view is
    closed*. A contributor who asks for a change to it to be signed reads *Not signed: this view was closed outside the
    wiki*; the log says `word=view-closed`. The other views are not affected, the wiki is not flagged, and `--plan` names
    every closed view in a note.
  - **inklkunn has no way back for a closed `heads/main`,** whether or not it was the current branch. The wiki's pages, its search,
    its list of changes and of views, the pages that link to a page and the form that proposes a change to the rules
    say *This view is closed* (the sitemap is not served); no change to it is signed. The rules are still read from it,
    so people keep their roles: an acceptance reads *Not signed: this wiki's history cannot take changes now* and logs
    `word=history-blocked`, and what needs no signature, such as a comment, is still recorded.
    `inklkunn wiki recover <wiki> --plan` names the closed branch.
  - **To have a closed view open again,** restore the server from a backup taken before it was closed. Every change made
    after that backup is lost.
  - **Why not prikk's own `seal`?** Through prikk 0.64.0 a `commit --ref` and `seal --ref` onto a closed branch, signed with
    a key an operator adopted, does open it again, and measured on 0.64.0 inklkunn does not notice: for `heads/main` the wiki
    is not flagged, the next acceptance is signed, and the history now holds a block no proposal made; for a view the next
    acceptance is refused and `wiki recover --plan` stops at *doctor-trouble* until `prikk branch switch heads/main` brings the
    worktree's record up to date. inklkunn gives no instruction for it: the backup is the way back. From prikk 0.65.0 a
    `commit --ref` or `seal --ref` onto a closed branch is refused before it writes anything and the branch stays closed; prikk then
    offers its own command to open a closed branch, which inklkunn does not use and does not relay.

- **The data directory must be on a filesystem where `flock` works between the processes that share it**: a local
  filesystem, or a bind mount of one. A network filesystem (NFS, SMB) is unsupported.
- **Free space.** A wiki is extracted into its scratch directory for a moment when its title index is built, and a
  backup stages a copy of everything in the data directory. Keep at least as much free as the data holds.
- **`.restoring/`** makes `serve` (and `backup`, and every other command) refuse to start until `inklkunn restore` has
  been run again. **`.backup-*`** is removed by the backup, and at the next start of `serve` or `backup` if the backup
  was killed.
- **The seed directory** (`INKLKUNN_SEED_DIR`, default `/dev/shm/inklkunn`) is a tmpfs the signer uses for the length of
  a signing call; it is not part of the data.

## A service unit

```ini
# /etc/systemd/system/inklkunn.service
[Unit]
Description=A wiki server (inklkunn)
After=network-online.target
Wants=network-online.target

[Service]
User=inklkunn
Group=inklkunn
ExecStart=/usr/local/bin/inklkunn serve --config /etc/inklkunn/inklkunn.conf
Restart=on-failure
LimitCORE=0
NoNewPrivileges=yes

[Install]
WantedBy=multi-user.target
```

`LimitCORE=0` is the second wall beside the server's own refusal to dump core
([SECURITY.md](https://github.com/prikk-vcs/inklkunn/blob/main/SECURITY.md), deployment note 2). **Add hardening
directives one at a time and start the server after each**: bubblewrap makes namespaces and mounts, so a unit that
restricts namespaces (`RestrictNamespaces=`) or filters system calls can stop it, and the server then refuses to run
prikk. `systemctl stop` sends `SIGTERM`, which the server takes as the request to stop.

## The container

The image `ghcr.io/prikk-vcs/inklkunn:<version>` holds `inklkunn`, a pinned prikk (the floor, 0.54.0), bubblewrap,
`prlimit`, `curl` and the CA bundle. It runs as the user `inklkunn` (uid 10001), keeps its data in the volume
`/var/lib/inklkunn` and listens on port 8080; its entry point is `inklkunn`, so the command is `serve`.

**Bubblewrap needs three `--security-opt` settings in a container**, which lift the runtime's default seccomp, AppArmor
and `/proc` protections. What that costs, what to add back, and what was measured under which runtime is in
[SECURITY.md](https://github.com/prikk-vcs/inklkunn/blob/main/SECURITY.md) (*What a host needs for confinement*);
read it before you accept it. With docker's names, which are the ones the release workflow runs the image with (podman
takes the same names, as [the end of this section](#what-was-run-and-what-was-not) says):

```sh
# /etc/inklkunn/inklkunn.env   (paths are the container's)
INKLKUNN_DATA_DIR=/var/lib/inklkunn/data
INKLKUNN_SECRET_FILE=/run/secrets/inklkunn-secret
INKLKUNN_BIND=0.0.0.0:8080
INKLKUNN_APP_ORIGIN=https://wiki.example
INKLKUNN_CONTENT_ORIGIN=https://files.wiki.example
INKLKUNN_TRUSTED_PROXIES=172.17.0.1
```

```sh
docker run -d --name inklkunn --restart on-failure \
  --security-opt seccomp=unconfined --security-opt apparmor=unconfined --security-opt systempaths=unconfined \
  --cap-drop ALL --security-opt no-new-privileges --read-only --tmpfs /tmp \
  -v inklkunn-data:/var/lib/inklkunn \
  -v /etc/inklkunn/secret:/run/secrets/inklkunn-secret:ro \
  --env-file /etc/inklkunn/inklkunn.env \
  -p 127.0.0.1:8080:8080 \
  ghcr.io/prikk-vcs/inklkunn:<version> serve
```

- **The secret file must be readable by the image's user, uid 10001**: owned by it, mode `0400`
  (`chown 10001 /etc/inklkunn/secret`). A file the user cannot read does not stop the server: it starts, says
  `signing=no` and `start.signer_off`, serves pages and refuses every change to the history. A file owned by a user who
  is neither uid 10001 nor root, or open to group or others, makes the server warn at start
  (`start.secret_file_exposed`). **Under rootless podman a host user id is not the container's**: `chown 10001` on the
  host names another user inside the container. Use `podman unshare chown 10001:10001 /etc/inklkunn/secret` (the file
  then belongs to uid 10001 in the container), or add `:U` to the volume option (`...:/run/secrets/inklkunn-secret:ro,U`),
  which makes podman do it.
- **`INKLKUNN_TRUSTED_PROXIES` is the proxy's address as the container sees it.** With a proxy on the host and a
  published port, on docker's default bridge that is the bridge network's gateway, `172.17.0.1` (check yours with
  `docker network inspect bridge`; docker has not been run for this page). **Under rootless podman there is no such
  gateway**: with its default `pasta` network a connection made from the host reached the server from the container's own
  address (read in `/proc/net/tcp` inside the container: the peer's address was the container's own), so look at what
  your setup shows before you declare an address. The server warns at start while none is declared.
- **The data directory is a directory inside the volume** (`data`), so a restore finds it absent or empty. The key
  directory is `data/keys`, inside the volume, so a backup and a restore see both.
- **The other commands run in the same container**, as the same user, while the server runs. On a new volume the
  server was started before any wiki existed, so make the first wiki and the invitation, and restart the container once,
  so that the server opens the signing keys that now exist (see [the first start](#the-first-start)):

  ```sh
  docker exec inklkunn inklkunn wiki create handbook --name "Documentation" --visibility public
  docker exec inklkunn inklkunn account invite --role admin --wiki handbook
  docker restart inklkunn
  ```

  Without the restart the server's start line says `signing=no`; with it, `signing=yes`.
- **Backups need a directory that is not the data directory and that outlives the container** (the root is read-only,
  and `/tmp` is a tmpfs): mount one, owned by uid 10001 (`:U` under rootless podman), such as
  `-v /srv/backups:/srv/backups`, and see [the backup page](operator-backup-and-restore.md).
- **`docker stop` sends `SIGTERM`**, which the server takes as the request to stop: under podman it ended at once with
  exit status 0.

### What was run, and what was not

**Run (podman 6.2.1, rootless, crun 1.31, on a Linux 7.3 host with no AppArmor, pasta networking):** the image built from
this repository's `Dockerfile`, with the release build of these sources in it, and with the guide's flags above
(`docker` replaced by `podman`; the volume, the secret file and the env file are the ones shown here, with the
secret file owned as the first bullet says). The server started and its first line says what the next page shows;
`/-/health` answered `ok`; `wiki create`, `wiki import-folder`, `account invite`, `backup` and `status` ran by `exec` in
the running container, and a page was created and read, which needs prikk to be confined by bubblewrap in the
container; the container's capability sets were empty, `NoNewPrivs` was 1 and `/usr` was read-only; and the backup and
restore commands on [the backup page](operator-backup-and-restore.md) were run in that image and their output is
copied from those runs. Podman took docker's `systempaths=unconfined` as well as its own `unmask=ALL`. The image
bundled prikk 0.54.0, the floor.

**Not run:** docker (the release workflow runs the built image under docker once, before it pushes it, and that is what
the docker names rest on); the image as the release builds it (the release's own binaries are built on Ubuntu 22.04,
for an older C library than a recent workstation's, so the build here ran with its own copy of the C library laid over
the image: nothing else differed); a container behind a proxy; the systemd unit and the host install above;
`serve --config` (the `--config` of `backup` and `restore` was read, in a container); and a host with AppArmor.
