# Backup, restore and upgrading

A backup is **one archive (a tar) of everything the server's state is, taken at one moment**: the store, the sealed key
records and every wiki's repository. The server may keep running while it is taken.

**A backup is not encrypted, and it holds people's names, password hashes, API token hashes and what moderation hides.**
inklkunn says so on standard error every time, and cannot encrypt for you: encrypt it before it leaves the machine.
**A backup that has never been restored is a hope**, so [rehearse a restore](#rehearse-a-restore) once.

## What is in a backup, and what is not

| In the archive | Not in it |
|---|---|
| the store, copied as one consistent snapshot (an older schema is copied as it is: nothing is migrated) | **the secret file**, ever |
| the key records, as sealed | `status.json`, and any staging directory |
| every wiki's repository, file by file, verified by prikk after the copy | a wiki's write lock, scratch directory and creation mark |
| a manifest with every entry's size and SHA-256, each wiki's state, the versions and the time, **authenticated by an HMAC under a key derived from the secret** | each wiki's `<id>.import-report.txt` |

The report an import of a bundle leaves beside a repository (`wikis/<aa>/<id>.import-report.txt`) is **not** in a
backup. It is for the operator: what the plan said before the run. A lost one costs only that text; the wiki, its
history and its page that says it was imported are not touched.

## Take a backup

Run it as the service's user, with the settings the server has:

```sh
sudo -u inklkunn inklkunn backup --to /srv/backups/inklkunn-2026-12-01.tar --config /etc/inklkunn/inklkunn.conf
```

`--to FILE` makes a new file (mode `0600`) and **refuses one that exists**. It also refuses a path inside the data
directory or the key directory, since a backup beside what it protects is lost with it. Keep backups on another disk,
and another machine as well.

**What happens, in order.** It checks the free space in the data directory (a backup stages a copy of the data there:
`.backup-<random>/`; **when `--to` is a file on the same file system as the data directory, the archive needs as much
room again**, and the check counts it); pauses the making of new wikis; **takes every wiki's write lease within 30 seconds**; copies the
store and the key records; copies each repository and releases its lease at once; asks prikk to verify every copy,
with no lease held; and only then writes the archive. Readers are never stopped. **A person who writes while a wiki's
lease is held** waits their usual ten seconds and is told *this wiki is being backed up*, and
the lease is held only for the local copy, never while the archive is being written to a slow pipe.

**It refuses**, naming why and leaving nothing behind: a file that exists, a path inside the data or key directory, a
terminal as standard output, too little free space, a lease not free within 30 seconds (it names the wiki and what
holds it, and no wiki has been changed), a repository missing from the data directory, and a copy that fails
verification where the wiki was sound. **A wiki that was already flagged** (see
[RECOVERY.md](https://github.com/prikk-vcs/inklkunn/blob/main/docs/RECOVERY.md)) is backed up as it is, with its
findings in the manifest and in the summary. It prints to standard error, first the sentence that says the backup is
not encrypted (every time, before it begins), and on success the two lines that follow. This is what a run said, taken
from a one-wiki server with one page:

```text
inklkunn does not encrypt backups: this one holds people's names, password hashes and API token hashes, and what moderation hides; encrypt it before it leaves this machine.
backed up 1 wiki(s), 51 file(s) and 26 directories (810 KiB), store schema 19, to /srv/backups/inklkunn-2026-12-01.tar
backup id: 896c7f3e245c6ab310f8220bd2ce7d16
```

The file was made with mode `0600`. Run again with the same `--to`, it said ``inklkunn: `<path>` exists already; a
backup never replaces a file``; with a path inside the data directory, *the destination `<path>` is inside the data
directory: the archive would be lost with what it protects; choose a path elsewhere*; and with standard output a
terminal, *standard output is a terminal, and a backup is not text: write it to a file with --to FILE, or pipe it into
an encryptor with --to - | …*. In a container, the same command runs in the running container, writing to a directory
you mounted for backups (the root is read-only, and `/tmp` is a tmpfs that goes with the container):
`docker exec inklkunn inklkunn backup --to /srv/backups/inklkunn-2026-12-01.tar` (see
[the container](operator-running.md#the-container)).

Keep the lines: the schema and **the backup id** are what the restore will say back. The id is 128 random bits, made
for this one backup and held in its manifest, which the HMAC covers, so it cannot be changed on an archive; it names a
backup and nothing of the server it came from. Write it beside the archive's name, and when a restore says an id, compare.

### Encrypt it as it is written

`--to -` writes the archive to standard output, which is refused when it is a terminal (`docker exec` has none unless
you give it `-t`). Pipe it into an encryptor, so no unencrypted copy is ever written. With
[age](https://age-encryption.org):

```sh
set -o pipefail   # bash or zsh: the pipe's status is the first failure's
sudo -u inklkunn inklkunn backup --to - --config /etc/inklkunn/inklkunn.conf \
  | age -R /etc/inklkunn/backup-recipients.txt > /srv/backups/inklkunn-2026-12-01.tar.age
```

**Look at the exit status.** The encryptor produces a file from whatever it is given, a failed backup's stream
included: a backup refused at its start (the data directory held an unfinished restore) went through `gzip` as a file
of 20 bytes, and the pipeline's status was 1 only because of `set -o pipefail`. (A backup that fails part-way, and
leaves a stream that stops short, was not made to happen for this page.) A restore refuses a stream that stops short,
since it has no manifest at its end: *the archive is cut short or cannot be read: a backup that ends before its
manifest is not a backup*. Where a redirect makes the archive a file in the data or key
directory, the backup refuses (*standard output is a file inside the data directory (`<path>`): the archive would be
lost with what it protects; redirect it elsewhere*, and the empty file the shell made stays there for you to remove); a
file others could read is made `0600`, and it says so: *standard output is a file that others could read (mode 644); it
was made owner-only (0600), as a backup is*.

**What was run with a pipe:** `backup --to - | gzip` and `gunzip | restore --from -`, with `gzip` standing in for the
encryptor. The age commands above were not run for this page (age was not installed there); the release workflow's
rehearsal mode (started by hand, never by a release tag) pipes a backup through age and back into a restore.

Keep the age identity (the private key) **somewhere else than the backups and the secret**.

## Restore

A restore brings a backup back **only if it can prove it is this server's, unchanged, and all of it or none of it**.

1. **Stop the server.** A restore goes into the data directory and the key directory the settings name (`serve` looks
   there), and each must be **empty or absent**. A non-empty one is refused, naming up to five of the entries that make it so, and nothing is ever
   mixed with what was there. (An empty `lost+found`, which a file system makes when it is formatted, does not count, and is left
   where it is.) Move a damaged directory aside instead of deleting it.
2. **Have the same secret file**, byte for byte (without trailing line breaks), at `INKLKUNN_SECRET_FILE`, and prikk and
   bubblewrap working on the host: the restore runs `prikk verify` on every repository.
3. **Run it as the service's user:**

```sh
sudo -u inklkunn inklkunn restore --from /srv/backups/inklkunn-2026-12-01.tar --config /etc/inklkunn/inklkunn.conf
age -d -i /secure/backup-identity.txt /srv/backups/inklkunn-2026-12-01.tar.age \
  | sudo -u inklkunn inklkunn restore --from - --config /etc/inklkunn/inklkunn.conf   # an encrypted one
```

**What it does.** It reads the archive to its end into `<data dir>/.restoring/`, as untrusted input (no path that
escapes, no link, no device); **checks the manifest's HMAC first**; checks every file against its size and SHA-256 and
that no file is unnamed; opens the store with `trusted_schema` off and checks it (a newer schema than this inklkunn knows is refused, naming both
versions; an older one is left as it is, and `serve` migrates it as an upgrade does); removes every session, revokes
every API token and clears the write-lease records, all in one transaction; verifies each repository with prikk; and
only then moves the entries into place. Anything that fails leaves the directories as they were found. A backup made
under another secret, or changed after it was made, is refused before anything is written:

```text
inklkunn: this backup was not made with this server's secret file, or it was changed after it was made
```

A data directory that is not empty is refused too, naming what is in it:

```text
inklkunn: the data directory /var/lib/inklkunn/data is not empty (it holds `keys`, `store.sqlite`, `wikis`): a restore goes only into a directory that is empty or absent, so that nothing is mixed with what is there
```

In a container the restore needs the same settings as the server (it runs prikk, confined), the secret file, and the
archive, either through a mounted directory or on standard input; the volume is the one the server will use, or an empty
one to try it in:

```sh
docker run --rm -i --security-opt seccomp=unconfined --security-opt apparmor=unconfined --security-opt systempaths=unconfined \
  --cap-drop ALL --security-opt no-new-privileges --read-only --tmpfs /tmp \
  -v inklkunn-restored:/var/lib/inklkunn -v /etc/inklkunn/secret:/run/secrets/inklkunn-secret:ro \
  --env-file /etc/inklkunn/inklkunn.env \
  ghcr.io/prikk-vcs/inklkunn:<version> restore --from - < /srv/backups/inklkunn-2026-12-01.tar
```

**A restore that is killed** leaves `.restoring/`. `serve` and every other command except `status` refuse to start
over it, saying *a restore did not finish: run `inklkunn restore` again (`<data dir>/.restoring` is what it left)*, and
the next restore clears it first. (`status` reads the store, which a killed restore into an empty directory has not made
yet, and says *the store at `<data dir>/store.sqlite` could not be read*.)

### The summary

When it is done the restore says, on standard output (this is what the restore of the backup above said, run in a
container, whose data directory is `/var/lib/inklkunn/data`):

```text
restored the backup made at 2026-12-01 23:35:32 UTC (backup id: 896c7f3e245c6ab310f8220bd2ce7d16) into /var/lib/inklkunn/data (1 wiki(s), store schema 19).
everyone signs in again; API tokens must be issued again; an account disabled or a password changed since the backup's time is as it was then: check them.
Moderation hides, restrictions, protections, role grants and invitations are as they were at the backup's time: a hide or a restriction made since is gone, a grant taken away since is back, and an invitation used since can be used again until it expires. A removal made since (`wiki remove`, `account delete`) is undone too: what it took out is back, with the old ids, and it must be run again. Check them.
```

- **The backup's time and its id** (the one `backup` printed on its last line), and the store's schema in it. When it is older than this inklkunn's, the line says so, and
  starting `serve` migrates it.
- **A wiki the backup took as flagged** has a line of its own, with its findings: it is flagged still, and
  [RECOVERY.md](https://github.com/prikk-vcs/inklkunn/blob/main/docs/RECOVERY.md) is how to deal with it.
- **Everyone signs in again** because every session was removed; **API tokens must be issued again** because every
  one was revoked at the restore's time. **That is all a restore does to access.** Accounts, passwords, grants and invitations are as they were at the backup's time: an account you disabled since is enabled again, an old password works again, a grant you took away is back and a used invitation can be used again. Check them before you let anyone in.

**The summary's two sentences say what rolls back.** The whole store is as it was at the backup's time, so besides
accounts and passwords (the first sentence) the second one names what follows, which the list below spells out:

- **Moderation hides, restrictions and protections** made since the backup are gone. Content a moderator hid after the
  backup is visible again, and the moderation log, restored with the store, does not mention the hide.
- **Role grants** are as they were: one taken away since comes back, and one given since is gone.
- **Invitations** are as they were: **an invitation that was used since can be used again until it expires**, and one
  made since no longer exists.
- Every change accepted since, and every proposal, review and comment since, are gone with the repositories' history.

**Check them before you let people back in.** Write down when each moderation act and each account change was made,
so that you know which ones lie after the backup's time; re-do each hide, restriction and protection (a moderator does
it in the wiki), and each `inklkunn account disable <login>` and `inklkunn account revoke-grant <login> <wiki>`; look at
the accounts, and at any invitation you remember using since. The older the backup, the more there is to check.

### Rehearse a restore

Restore into scratch directories, under the real secret, as often as you take backups seriously. (In a container, the
flags above and only `-e INKLKUNN_DATA_DIR=…`, `-e INKLKUNN_KEY_DIR=…` and `-e INKLKUNN_SECRET_FILE=…`, the first two
pointing into the volume, worked: a restore reads no origins, and it put `store.sqlite` and `wikis/` in the data
directory and the key records in the key directory.)

```sh
sudo -u inklkunn mkdir -p /var/tmp/rehearsal
sudo -u inklkunn env INKLKUNN_DATA_DIR=/var/tmp/rehearsal/data INKLKUNN_KEY_DIR=/var/tmp/rehearsal/keys \
  INKLKUNN_SECRET_FILE=/etc/inklkunn/secret inklkunn restore --from /srv/backups/inklkunn-2026-12-01.tar
```

It needs room for the archive's whole content. Delete the scratch directories afterwards (they hold what the backup
holds).

## Where the secret lives

**The secret is kept apart from the backups, and as carefully.** The key records in a backup are sealed under it, and
its HMAC authenticates the manifest. Two things follow:

- **Without it inklkunn cannot restore a backup.** A backup restores only under the secret file that made it; there is no
  way to restore one without it, and it cannot be recovered from a backup.
- **Its repositories stay readable with prikk alone.** The pages and history in a repository are plain prikk
  repositories, and `prikk` reads, verifies and exports them without inklkunn and without the secret. What is lost is
  inklkunn's ability to sign new changes for those wikis.

So keep a copy of the secret **in a different place from every backup** (a password manager, a sealed envelope), and
treat that place as you treat the backups. A backup and the secret together open the keys of every wiki.
[KEYS.md](https://github.com/prikk-vcs/inklkunn/blob/main/docs/KEYS.md) says what to do when the key store is lost.

## Takedown of a file and a backup

A moderator can hide one attachment (a per-file hide). **The hide is bound to the change that last wrote the file**: it
hides the file as that change left it, and its sidecar (the note of its licence and attribution) with it, wherever the
sidecar was written. A proposal cannot write an attachment, and `wiki import-bundle` makes a new wiki, so the one way to
write a file again in an existing wiki is `wiki import-folder`; **it refuses, by name, a path (a file or its sidecar) that
carries a hide in force**, with or without `--replace-existing`. Unhide the file first if you mean to replace it, and hide it
again after. A write that goes around the server (a change made straight in the repository with prikk) is not seen by the
hide; do not do that to a wiki that has hidden files.

An export (`wiki export`) leaves a hidden file and its sidecar out, **and its manifest names none of them**: it says how many
files were left out for each reason (`tombstones.files`: a reason and a count) and how many were left out because their
writer could not be told (`files_withheld`: a count), never a path. A bundle is made to be carried to another wiki, and a
hidden file's name is for the moderators of this one. A backup holds a hidden file as every copy of a repository does:
hiding is not removing (see [SECURITY.md](https://github.com/prikk-vcs/inklkunn/blob/main/SECURITY.md)).

## Upgrading

**Back up first, with the new binary.** A release may migrate the store at its first start, and a migration is not
undone. The new binary's `backup` does not migrate: it copies an older store as it is, and the restore of that backup
gives the older schema back. So:

1. Read the release's entry in
   [CHANGELOG.md](https://github.com/prikk-vcs/inklkunn/blob/main/CHANGELOG.md) (what to do before deploying).
2. **Stop the server.**
3. **Install the new binary** (or pull the new image, without starting it as the server).
4. **Take a backup with it**, as above, and keep its summary line.
5. **Start the server.** It migrates the store as it starts, and says what it did.
6. Look at [`inklkunn status`](operator-watching.md) and the application.

If something is wrong, the way back is the backup: restore it into empty directories with the new binary, and the
store is the older schema as it was.

## What was run for this page

**Run**, in the container described on [the running page](operator-running.md#what-was-run-and-what-was-not) (podman
6.2.1, rootless; the server's own settings through an env file, and `--config` with a file of the same lines for `backup`
and `restore`): a backup to a file while the server ran, with `--to -` into `gzip`, with a refused existing file, a
refused path in the data directory, a refused terminal and a refused redirect into the data and key directories, and a
redirect into a file others could read; a restore from a file and from standard input into an empty volume, into a
volume that was not empty, under another secret, from a stream cut short, and from a restore that was killed (the
refusal of `serve` and the other commands over `.restoring/`, then the restore run again); `status` on a restored
volume; `serve` on a restored volume, which answered `ok` and read the page; and the restore in scratch directories. The
output shown above is copied from those runs; where something machine-specific is shown as `<path>`, `<data dir>`,
`<version>` or `<token>`, that is the only change.

**Not run:** age (the commands that name it); the `sudo -u inklkunn` forms on a host; a backup that fails part-way; the
free-space, lease-wait, missing-repository and failed-verification refusals; a wiki that was already flagged; a
backup of a store with an older schema and a restore refused for a newer one; an empty `lost+found`; and the upgrade
steps.
