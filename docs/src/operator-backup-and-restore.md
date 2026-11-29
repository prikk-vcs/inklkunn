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
lease is held** waits their usual ten seconds and is told *this wiki is being backed up; try again in a moment*, and
the lease is held only for the local copy, never while the archive is being written to a slow pipe.

**It refuses**, naming why and leaving nothing behind: a file that exists, a path inside the data or key directory, a
terminal as standard output, too little free space, a lease not free within 30 seconds (it names the wiki and what
holds it, and no wiki has been changed), a repository missing from the data directory, and a copy that fails
verification where the wiki was sound. **A wiki that was already flagged** (see
[RECOVERY.md](https://github.com/prikk-vcs/inklkunn/blob/main/docs/RECOVERY.md)) is backed up as it is, with its
findings in the manifest and in the summary. On success it prints one line to standard error:

```text
backed up 3 wiki(s), 412 file(s) and 96 directories (18 MiB), store schema 19, to /srv/backups/inklkunn-2026-12-01.tar
backup id: 3f9c1d0a7be24c56a8e0d5b1c97f2e84
```

Keep the lines: the schema and **the backup id** are what the restore will say back. The id is 128 random bits, made
for this one backup and held in its manifest, which the HMAC covers, so it cannot be changed on an archive; it names a
backup and nothing of the server it came from. Write it beside the archive's name, and when a restore says an id, compare.

### Encrypt it as it is written

`--to -` writes the archive to standard output, which is refused when it is a terminal. Pipe it into an encryptor, so no
unencrypted copy is ever written. With [age](https://age-encryption.org):

```sh
set -o pipefail   # bash or zsh: the pipe's status is the first failure's
sudo -u inklkunn inklkunn backup --to - --config /etc/inklkunn/inklkunn.conf \
  | age -R /etc/inklkunn/backup-recipients.txt > /srv/backups/inklkunn-2026-12-01.tar.age
```

**Look at the exit status.** A backup that fails part-way leaves a truncated stream, and the encryptor will still
produce a file from it. (A restore refuses such an archive: it has no manifest at its end.) Where a redirect makes the
archive a file in the data or key directory, the backup refuses; a file others could read is made `0600`, and it says so.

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
this backup was not made with this server's secret file, or it was changed after it was made
```

**A restore that is killed** leaves `.restoring/`. `serve` and every other command refuse to start over it, saying *a
restore did not finish: run `inklkunn restore` again*, and the next restore clears it first.

### The summary

When it is done the restore says, for example:

```text
restored the backup made at 2026-12-01 03:00:00 UTC (backup id: 3f9c1d0a7be24c56a8e0d5b1c97f2e84) into /var/lib/inklkunn (3 wiki(s), store schema 19).
everyone signs in again; API tokens must be issued again; an account disabled or a password changed since the backup's time is as it was then: check them.
Moderation hides, restrictions, protections, role grants and invitations are as they were at the backup's time: a hide or a restriction made since is gone, a grant taken away since is back, and an invitation used since can be used again until it expires. Check them.
```

- **The backup's time and its id** (the one `backup` printed on its last line), and the store's schema in it. When it is older than this inklkunn's, the line says so, and
  starting `serve` migrates it.
- **A wiki the backup took as flagged** has a line of its own, with its findings: it is flagged still, and
  [RECOVERY.md](https://github.com/prikk-vcs/inklkunn/blob/main/docs/RECOVERY.md) is how to deal with it.
- **Everyone signs in again** because every session was removed; **API tokens must be issued again** because every
  one was revoked at the restore's time. This is deliberate: no access taken away after the backup comes back.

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

Restore into scratch directories, under the real secret, as often as you take backups seriously:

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
