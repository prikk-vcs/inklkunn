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
sudo -u inklkunn sh -c 'set -a; . /etc/inklkunn/inklkunn.conf; exec inklkunn wiki keys status docs'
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

- **prikk** 0.54.0 or later, and `bubblewrap` and `prlimit` from your distribution.
- **inklkunn:** the release's tarball `inklkunn-x86_64-unknown-linux-gnu.tar.gz` (or the `aarch64` one, each with its `.sha256`) holds the
  `inklkunn` binary, which needs glibc 2.35 or later. Its provenance is attested: `gh attestation verify <tarball> --repo prikk-vcs/inklkunn`.
- **The service's user**, which owns the data directory and the secret and runs every command:

```sh
useradd --system --home-dir /var/lib/inklkunn --shell /usr/sbin/nologin inklkunn
install -d -m 0700 -o inklkunn -g inklkunn /var/lib/inklkunn
```

Start with `inklkunn --version` (it names the prikk it finds), then confirm the host can confine prikk: the first
`wiki create` below refuses, with bubblewrap's own words, if it cannot.

## The first start

Make the first wiki, and an invitation for its administrator. Both are run as the service's user with the settings above:

```sh
sudo -u inklkunn sh -c 'set -a; . /etc/inklkunn/inklkunn.conf; \
  inklkunn wiki create docs --name "Documentation" --visibility public'
sudo -u inklkunn sh -c 'set -a; . /etc/inklkunn/inklkunn.conf; \
  inklkunn account invite --role admin --wiki docs'
```

`wiki create` makes the wiki's repository and its keys (and the key store, if this is the first). `account invite`
prints **a one-time link, once**, under the application origin, valid for seven days; the person opens it and makes
their account. Then start the server (below), with the proxy in front.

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

The image `ghcr.io/prikk-vcs/inklkunn:<version>` holds `inklkunn`, a pinned prikk, bubblewrap, `prlimit`, `curl` and
the CA bundle. It runs as the user `inklkunn` (uid 10001), keeps its data in the volume `/var/lib/inklkunn` and
listens on port 8080; its entry point is `inklkunn`, so the command is `serve`.

**Bubblewrap needs three `--security-opt` settings in a container**, which lift the runtime's default seccomp, AppArmor
and `/proc` protections. What that costs, what to add back, and what was measured under which runtime is in
[SECURITY.md](https://github.com/prikk-vcs/inklkunn/blob/main/SECURITY.md) (*What a host needs for confinement*);
read it before you accept it. With docker's names, and with what the release workflow runs the image with:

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

- **The secret file on the host is owned by uid 10001** (`chown 10001 /etc/inklkunn/secret`, mode `0400`), so the
  server does not warn about its owner.
- **`INKLKUNN_TRUSTED_PROXIES` is the proxy's address as the container sees it.** With a proxy on the host and a
  published port, that is the bridge network's gateway (`172.17.0.1` on docker's default bridge; check yours with
  `docker network inspect bridge`). The server warns at start while none is declared.
- **The data directory is a directory inside the volume** (`data`), so a restore finds it absent or empty. The key
  directory is `data/keys`, inside the volume, so a backup and a restore see both.
- The other commands run in the same container: `docker exec inklkunn inklkunn account invite --role admin --wiki docs`.
