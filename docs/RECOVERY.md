# A wiki that needs recovery

When an act that writes a wiki's repository stops half-way (the process was killed, the machine lost power,
prikk failed between its two steps), the wiki is **flagged *needs recovery***. This page is for the operator:
what that means, what keeps working, the commands that look and the one that acts, and what to do when recovery
**stops** and leaves the decision to you. Nothing here rewrites a wiki's history, and nothing here needs you to
touch prikk's files by hand.

## What `inklkunn backup` and `inklkunn restore` do, and what they do not

Where this page says *restore from a backup*, the tool for a whole server is `inklkunn backup` and `inklkunn restore`
(the operator's guide, `docs/src/operator-backup-and-restore.md`, has the steps). **A backup** is one archive of every wiki's
repository, the service store and the key records, **taken together at one moment**; it never holds the secret file. **A restore**
is **all or nothing**: it goes only into a data directory and a key directory that are both empty or absent, checks the
archive before it moves anything, runs `prikk verify` on every repository, and, if it is killed, leaves `serve` and `backup`
refusing to run until the next restore has finished. **It cannot restore one wiki, or the key directory alone, and it
cannot restore into a directory that already holds data.** A wiki that was flagged when the backup was made is restored
flagged, and what recovery does for it is on this page. A restore needs the secret file that made the backup.

## What a flagged wiki does

- **Reads, search, history and exports keep working.** The wiki's sealed history is exactly as it was.
- **Writes are refused**: nothing is accepted into the history while the flag is set. Proposals already made are
  kept as they are.
- The flag is cleared only by recovery finishing, never by time and never by a restart alone. Each start of the
  service runs recovery for every flagged wiki, and says in its log which ones it could not finish.

## Not a case for recovery: a wiki that this prikk does not read (format 8, 9 or 10)

A wiki created under prikk 0.57.0 is **format 8**, and prikk 0.55.0 and 0.56.0 refuse it on every command with
`error: unsupported format version: 8` (the version in the sentence is the repository's). A wiki that was *created* in
format 8 is the ordinary case of this section: nothing was ever converted, and a prikk of 0.57.0 or later reads it. If the
service or a command says `prikk … cannot open this repository: it is format 8, which this prikk does not read (prikk
0.57.0 is the first that does)`, a prikk that is **known** not to read that format (older than the first that does) was put
back beside wikis made by a newer one. The wiki is **not flagged**, `wiki recover` has nothing to do, and readers are told
only that the page *could not be read now*. Install the prikk that made the wiki (0.57.0 or later), or restore the wiki
from a backup made before it was made in format 8. Nothing else is needed, and nothing here should be done by editing
prikk's files.

**Format 9 is the same case.** prikk 0.61.0 makes every new repository in **format 9**, and prikk 0.54.0 to 0.60.0 refuse
it with `error: unsupported format version: 9`. The sentence says the same (`it is format 9, which this prikk does not
read (prikk 0.61.0 is the first that does)`): install prikk 0.61.0 or later, or restore the wiki from a backup made before
it was made in format 9. Do not go back below 0.61.0 once a wiki is made there.

**So is format 10.** prikk 0.63.0 makes every new repository in **format 10**, and prikk 0.62.0 and earlier do not open
it (`unsupported format version: 10`; the sentence names 0.63.0). Do not go back below 0.63.0 once a wiki is made there.

**A damaged trust chain** (a format 10 repository under prikk 0.63.0 or later whose chain file was lost or cut) is a
case for the operator, not one recovery repairs. A check ends with *Verification failed* and the wiki is flagged; a
refused call says `prikk says the repository is damaged: integrity error: the trust chain is damaged (…)`;
`inklkunn wiki recover <wiki> --plan` stops at `doctor-trouble`. `prikk doctor`, run in the wiki's repository, says what
it found and the way out; otherwise restore the server from a backup.

**A wiki older than format 10** has no such check on the way in: with its trust files lost, an acceptance can leave its
change queued (the wiki is flagged at once, and nothing is sealed). `wiki recover <wiki> --plan` stops, and a note names
the queued patch and the proposal it came from. Recovery neither seals that patch nor removes it, and the proposal still
holds the change. Do not seal it by hand.

**The same words from a prikk that reads that format are not this case.** If prikk 0.57.0 or later says
`unsupported format version: 8`, or any prikk names a number it is not known to refuse (`99`, say), the format marker is
damaged or unknown, and the next section applies: the wiki is flagged and nothing is called intact.

## A format marker prikk will not read: recovery stops at `format-marker`

**What you see.** A check ends with *Verification failed* on a wiki that was verified, the wiki is flagged, and the log
says `prikk … cannot open this repository: prikk says the repository is format N and will not open it, but this prikk is
not known to refuse that format: the format marker (.prikk/FORMAT) may be damaged …` (N is the number prikk gave), or
`prikk says the format marker (.prikk/FORMAT) holds something that is not a format number it reads, or is lost …` when
prikk named no number. `inklkunn wiki recover <wiki> --plan` ends with `STOP (format-marker)`, and its first line says the wiki is
flagged *interrupted*: that is the one reason the store has for a flag whose act is not known, and the check records it
for this case too; no act of the service is unfinished because of it. **What it is.** `.prikk/FORMAT` holds a number
that prikk refuses although the running prikk should read it (`8` written without its newline makes prikk 0.57.0 say so
itself on 0.57.0 to 0.60.0, and from 0.61.0 prikk says *is not a well-formed format marker* for it),
a number this build has no table for, or something that is no format number at all (`8` with a carriage return
after it, a leading space, a word, an empty file: prikk 0.55.0 and 0.57.0 both call that an *integrity error*), or no
file at all. From prikk 0.59.0 an empty or absent marker reads *the format marker is lost* (an *integrity error* too),
and a `.prikk` that holds only what a killed `init` leaves reads *precondition not met … `prikk init` finishes it*: both
are this case, and nothing here runs that `init` or `prikk format upgrade` for you; each rewrites the marker, which is the
person's decision after the comparison below. Recovery can read nothing else, so it concludes nothing and changes nothing; do not take the rest of the repository to be intact.

**When the wiki is flagged.** Only a **check** flags it, and a check runs when somebody presses the wiki's verify button
and after a change has been accepted and sealed (each of these is throttled together, at most one check a minute for a
wiki, so a seal within a minute of the last check runs none), and after a key retirement ends or is given up
(`inklkunn wiki keys …`; never throttled). Until the next of these, readers are shown *could not be read now* (every prikk call fails)
while the wiki's badge still shows its last verdict, *Verified*: the damage is not noticed by itself. A host that
suspects a damaged marker presses the verify button, or runs `prikk verify` in the repository, to find out; the check
then flags the wiki and this section applies.

**Before.** From the repository directory:

```sh
prikk --version                    # the running prikk
cat .prikk/FORMAT | od -c          # what the marker holds, byte by byte (a number and a newline)
```

Compare `.prikk/FORMAT` with the same file in a backup of this wiki. The marker is one short file: a number and a final
newline. **The step.** If the backup's marker differs only in that, the marker is what is damaged: restore the whole
repository from the backup (preferred), or put the backup's marker back **only** after the backup's repository is shown to
be the same one (`prikk verify` on the restored copy). If the number is one a newer prikk wrote (a format this build has
no table for), run the prikk that made the wiki. **After.** `prikk verify` exits 0, a check records *Verified*, and
`inklkunn wiki recover <wiki>` clears the flag. Nothing here should be done by guessing a number into the file.

## A file or a directory left in `.prikk/refs/tmp`: recovery stops at `ref-candidates`

**What you see.** `inklkunn wiki recover <wiki> --plan` ends with `STOP (ref-candidates)`, and `prikk doctor` (run in the
repository as its owner) says the stage `refs` failed (*unexpected non-file in ref candidate directory*, or a file that
nothing in prikk writes or reads), with a recommendation that names `prikk doctor --remove-ref-candidates`. From prikk
0.59.0 such a thing no longer stops a writer, but `verify` and `doctor` fail on it until it is gone, and they name the
command. **What it is.** `.prikk/refs/tmp` is where prikk stages a ref's candidate files; something that is not one of
them is left there (a copy made by hand, an interrupted tool). Recovery makes no step beside it, because `doctor` is not
clean while the stage fails, and it never runs the command: the command removes things from the repository.

**The step.** Read what prikk would do, then do it, as the user that owns the repository:

```sh
prikk doctor --remove-ref-candidates --plan-only    # what would go, and where its bytes are saved first
prikk doctor --remove-ref-candidates                # removes it; prikk keeps the bytes in its recovery log
```

If the plan names anything that is not debris, stop there and compare with a backup. **After.** `prikk verify` exits 0,
and `inklkunn wiki recover <wiki>` goes on with whatever else the wiki was flagged for. prikk before 0.59.0 has no such
command (the file is removed by hand after a backup of `.prikk/`); inklkunn does not name one for it.

## The commands

Run on the host that runs the service, as the user that owns its data directory, with the same settings as the
service (see `docs/KEYS.md`):

```sh
inklkunn wiki recover <wiki> --plan   # shows what recovery would do, and changes nothing
inklkunn wiki recover <wiki>          # does it (audited before and after)
```

**Before a recovery, stop every process that writes the repository, in every container that shares the data directory**
(the service, a second `docker run` on the same volume, a `docker exec` shell where someone is running `prikk`). The
recovery's check for a foreign `prikk` or `bwrap` (`foreign-process`) reads `/proc`, so it sees only the processes of its
own PID namespace and cannot find one in another container; the lock on the wiki excludes the service's own acts, not a
`prikk` someone runs by hand. The data directory must be on a local filesystem (or a bind mount of one); a network
filesystem (NFS, SMB, any `local_lock` setup) is unsupported, and none of the locks here is promised to hold there.

**Stale locks.** A killed acceptance can leave prikk's lock files behind. The first step of a recovery clears each lock
the plan names, with `prikk unlock --lock <path> --force`, **on the word of the service's own lease record** (no holder of
the wiki is alive, and no foreign process is in the repository), and never on what `prikk unlock` says of the holder: a
lock's recorded process id means nothing inside another PID namespace. `--force` is the one form that clears on every
prikk from 0.54.0 on. `--yes` is refused by prikk 0.57.0 for a holder it says appears running, and by 0.58.0 also for a
holder whose liveness it cannot judge (a lock an older prikk wrote, which records no start time); 0.54.0 and 0.55.0
refuse `--yes` and `--force` together, so recovery gives one of them. Every other check stays: the lock must still be
held, of a kind an acceptance leaves, and inside the wiki's own `.prikk`. An *empty* lock is not cleared by recovery at
all (see below): it names no process, so no lease record can say it is ours.

`<wiki>` is the slug or the id. The plan names every witness recovery read (the lease record, the unfinished
acts, `prikk status`, `prikk doctor`, the worktree) and either lists the steps it will take, each one something
the acceptance itself would have done, or says **STOP** with a fixed word and what that word means. A recovery
that stops leaves the wiki flagged and the repository exactly as it found it; it records the plan and that it
stopped, so the trail shows what was seen.

## STOP `foreign-queued-patch`: a queued patch that no act of the service explains

**What it is.** prikk holds one patch that was committed and not yet sealed (it is *queued*), and no recorded act
of the service describes it. Recovery will not seal it: sealing would put a change into the history, signed in
the wiki's name, that nobody accepted. prikk 0.55 and 0.56 have no verb that discards a sound queued patch (a
patch that is not damaged), so recovery cannot remove it either; prikk 0.57.0 has `prikk uncommit`, which recovery
uses **only when you type the patch's id** (step 3 below). It stops and tells you. **A queued patch is not in the
history and does no harm while it waits**, which is why stopping is the safe thing to do.

**Where it comes from.** Usually one of these; recovery cannot tell which:

- someone ran `prikk commit` by hand in the wiki's repository directory, outside the service;
- the service's database was restored from a copy older than the repository, so the record of the act that made
  the patch is gone (the audit trail, `inklkunn audit export`, shows whether acts end where the repository does);
- a defect. If neither of the above fits, keep the plan text and the output of the commands below and report it.

**Look, without changing anything.** The wiki's repository is
`$INKLKUNN_DATA_DIR/wikis/<first two characters of the wiki id>/<wiki id>`. Every command here only reads:

```sh
inklkunn wiki recover <wiki> --plan       # the STOP, and the witnesses it rests on
cd $INKLKUNN_DATA_DIR/wikis/<xx>/<wiki id>
prikk status --format json                # one patch is queued: queue.count is 1, queue.patches names its patch_id
prikk show <patch id>                     # what the patch changes: the text each operation replaces and puts
prikk worktree-status                     # the worktree is the patch's result: clean against the baseline
prikk log                                 # the sealed history, which the patch is not part of
```

(`prikk status` without `--format json` counts the queue and does not print the patch id.) What the first command
prints is, line for line: what was read (`no act is unfinished`, `prikk status: 1 patch(es) queued`, `prikk
doctor: 0 error(s), 0 warning(s)`, `the worktree is the baseline`, `0 lock(s) held`), then `STOP
(foreign-queued-patch)` with the meaning above, `recovery changes nothing and the wiki stays flagged for a person
to decide`, and no step. `inklkunn wiki recover <wiki>` (without `--plan`) stops the same way, and records the plan
and that it stopped.

**What you may do.**

1. **Decide whether the change is wanted.** `prikk show` is the answer: it prints, for each operation, the text
   that is replaced and the text that takes its place. The worktree holds every page the patch changes whole, as
   the patch leaves it (that is what `prikk worktree-status` saying *clean against baseline* means while a patch
   is queued), so a page you want is copied out of the worktree now. It is put in through the front door, as an
   ordinary proposal, once the wiki takes writes again. It is never sealed from the side.
2. **Keep the evidence and wait.** This is the right choice when nothing is urgent. The wiki serves every read;
   only acceptances wait. `inklkunn wiki export <wiki> --bundle <dir> --archive <file>` writes the whole wiki
   (the sealed history, never the queued patch) to somewhere safe meanwhile. (The archive holds every object of the
   repository, anything moderation hid included; the bundle leaves out what was hidden before it was made. See
   `SECURITY.md`, *What still holds hidden content*.)
3. **Take the patch back (prikk 0.57.0 and later).** `prikk uncommit` takes the newest queued commit out of the
   queue and keeps it in prikk's own recovery log, so that `prikk doctor --recovery-restore <run>` puts it back. With
   0.57.0 a run of `inklkunn wiki recover <wiki>` (without `--plan`) adds a note that says what prikk would do (prikk's
   own preview, the commit's message and the paths it changes) and the command that is your confirmation, with the wiki's
   id in it: `inklkunn wiki recover <wiki id> --discard-queued-patch <patch id>`. `--plan` does not show the preview,
   because prikk takes its own lock to make it and a plan shown writes nothing: it says the preview is shown in a run
   (that run takes nothing back without your word). It does ask prikk whether it has the verb, which takes no lock, and
   it says what the run will do: on a prikk without the verb, that nothing is taken back; with a stale lock held, that
   the run clears it and stops with the preview. A stale lock left beside the patch holds prikk's own lock, so the
   preview cannot be read while it stands: with 0.57.0 that run clears the lock first and then stops with the preview;
   with an older prikk (no `uncommit`, so no preview can follow) it clears nothing, and neither does any other stop.
   The command is offered only when the queue targets the branch the worktree is on; the plan says so before a run.
   **You confirm by typing the patch's id** (64
   characters, as `prikk status --format json` prints it and the note repeats it); recovery never takes a patch
   back on its own, and not for a patch that is the change of a recorded act (that one is sealed, or stopped on),
   not when more than one patch is queued, and not for a queue that targets another branch than the worktree's.
   The step is audited with the id you typed, recorded in the plan the act keeps, and bound to that one patch in the
   signer. It leaves the queue empty, puts the worktree back to what the tip says (the patch's files in it go: copy out
   any page you want first, as in step 1), checks the repository, clears the flag, and prints the recovery run that
   undoes it. Before 0.57.0 there is no such verb: the plan says so, `--discard-queued-patch` is not used (the plan and the
   audit trail say that, and why: it is never recorded as a take-back that did not happen), and the wiki is meant to wait.
4. **If the wiki must take writes and the patch cannot be taken back** (prikk before 0.57.0, or you would rather keep it), make a new wiki from the old one's pages: export it as above,
   create a wiki (`inklkunn wiki create`), and `inklkunn wiki import-folder` the exported `pages/` and
   `attachments/` into it. This does not touch the old wiki, which stays flagged, readable and exportable as the
   record of its history; the new wiki's history begins with the import, so it has a new slug and new keys, and
   you decide what happens to the old address.

**What not to do.** Each of these is an action on the repository that the service did not sanction, and each
either rewrites the history or puts an unaccepted change into it:

- `prikk seal` (it publishes the queued patch, signed by whatever key is at hand);
- `prikk rollback-draft`, `prikk rollback-preview` and the rest of the rollback family (they add to what is
  queued; an undo in this wiki is a proposal, RFC 004 D-8);
- `prikk uncommit` run by hand, which does what step 3 does without its checks (that the queue holds exactly this patch, on the
  branch the worktree is on) and without the audit, and leaves the worktree as the patch left it;
- `prikk doctor --discard-damaged-commits` or any other repair, which prikk refuses over a patch that is sound,
  and which would be the wrong tool if it did not;
- deleting files under `.prikk/` or in the worktree, and `prikk unlock --force` on a lock a running process
  holds.

The other STOP words (`queued-patch-is-not-the-act`, `published-block-is-not-the-act`, `several-queued`,
`several-acts`, `tip-moved`, `interrupted-state`, `doctor-trouble`, `unknown-lock`, `foreign-process`,
`history-unreadable`, and those of the sections below: `retirement-unfinished`,
`cleanup-beside-trust-findings`, `view-creation-unclear`, `format-marker`, `ref-candidates` and
`sealed-worktree-differs`) are printed with their meaning by `inklkunn wiki recover <wiki> --plan`. Each one is a state
where the witnesses disagree or recovery has no answer; the principle is the same: read, export, decide, and do not
guess. Two states have no word, because recovery cannot even read them; they are the next two sections.

## STOP `sealed-worktree-differs`: signed, not confirmed, and the files differ

**What you see.** The wiki is flagged *sealed-unconfirmed* (a change was signed and the check after it did not pass), and
`inklkunn wiki recover <wiki> --plan` ends with `STOP`. Its notes name the proposal that was signed and each path in the
repository that differs from what the view holds. From prikk 0.57.0 the word is `doctor-trouble`, because `prikk doctor`
reports the difference itself; with an older prikk it is `sealed-worktree-differs`. The notes are the same.

**Why recovery stops.** The history may hold less than what was accepted, and the files may be the only other copy of the
rest. One known cause is prikk leaving an edited file out of a `commit` when its size and modification time did not
change (prikk 0.64.0 and later also read the file's change time and identity, which mends it, except on a file system that
keeps no change time). Restoring the files to the view would hide that, so recovery restores nothing and keeps the flag.

**How to go on.**

1. Read the proposal the note names: it holds the whole change.
2. In the wiki's repository, put each named path back to what the view holds:
   `prikk cat --ref <view> --path <path>`, written over the file. A file the view does not hold is removed.
3. Run `inklkunn wiki recover <wiki>` again.
4. Propose again what the history lacks, and accept it.

The notes are printed for you and are not kept in the recorded plan, which names no page.

**Two known limits.** Each needs prikk to have left a file out at the same time. If the service is killed between the
`seal` and the check after it, the wiki is flagged for another reason, and a second run of recovery can restore over the
file. If the log is torn or a publication is unfinished, the files are not compared until that is repaired, and the
restore that follows does not ask why the wiki was flagged. In either case, if a change looks partly missing, read its
proposal and propose the missing part again.

## A `seal` that was killed after it published its block: finished by recovery

Not a stop, and nothing for you to do: this is what recovery does by itself, so that you know what its plan means.
A `seal` publishes the block and then empties the queue. Killed between the two, it leaves the block in the history
**and** the patch in the queue. `prikk status --format json` then refuses (`integrity error`) up to 0.57.0, and from 0.58.0 exits 0, lists the queue and says
`queue.already_sealed` (`{block_id, route}`); and `prikk doctor`
reports exactly one error, `PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING`, whose recommendation is to run `prikk seal
--allow-no-audit` for the ref. The plan shows it as the step *run seal --allow-no-audit once, as prikk's doctor
recommends* (`complete-publication`), and recovery takes it **only when** `doctor` names that code and nothing
else, and the block that was published is the unfinished act's own: the one patch it seals has the act's message
and files, to the digest, and sits on the block the act was made on. The step makes no block (the ref is already
published); recovery checks that the tip is the same block afterwards, and that `doctor` no longer reports the
cleanup, **and that the queue is exactly that one patch**: `status --format json` refuses in this state up to 0.57.0, but the plain
text of `prikk status` reads (it prints `queued patches: N targeting REF` and `active WAL records: N`), and the step is
refused unless it shows one patch on the view in a log of one record with no torn byte. The queue's **content** is
checked as well as its size: `prikk verify` reports this code only when the queue holds exactly the patches of the
block the ref points at (prikk's answer, ledger PK-44), and the step requires that this tip block holds exactly the one
published patch, so the queue is that patch and no other. **From 0.58.0**, where `status --format json` reads this state, recovery also requires that its `queue.already_sealed.block_id` is the tip block and that its queued patch ids are the tip block's, and that `doctor` names the cleanup (an `already_sealed` that is `null` while `doctor` names one, or another block, is a witness error: nothing is done and the wiki stays flagged); the decision is the same on every prikk. Any other code beside it is `doctor-trouble`; a block that is not the act's, or no unfinished act, is the
stop `published-block-is-not-the-act`, with nothing changed. For that stop, look as under `foreign-queued-patch`
(`prikk log` shows the newest block; `prikk verify` says whether the repository is sound) and do not run `prikk
seal` yourself. (When the kill came earlier still, before the ref log's record was written, `doctor` names the
pointer leading the log instead, and recovery finishes that first: the next section.)

## A `seal` that was stopped after it published, before it wrote the ref log: finished by recovery

Not a stop, and nothing for you to do: this is what recovery does by itself, so that you know what its plan means. (Until
inklkunn 0.4.0 it was a stop, and no operator could finish it by hand: see below.)

**What you see.** `seal` publishes a block in three writes: it moves the ref's pointer to the block, appends the ref log's
record of that move, and then empties the queue. Stopped between the first and the second (the process killed; the kill
test's row *prikk seal published, ref log not written* makes the state every time, and the soak of 2026-11-21 met it by
chance), the repository is left like this, and `inklkunn wiki recover <wiki> --plan` shows the plan below:

- the block is in the history (`prikk log` shows it), and the patch is still in the queue;
- `prikk doctor` reports exactly one error, `PRIKK-VERIFY-REF-POINTER-LEADS-LOG` (*authoritative pointer leads committed
  ref log by one transition*), whose way out is `prikk ref complete <view>`; `prikk verify` exits 1 with the same finding;
- the locks of the dead process (the active session's, the ref's, the ref pointer index's and the ref log's) are held;
- `prikk status --format json` refuses (`integrity error`) up to 0.57.0, and from 0.58.0 exits 0 and says
  `queue.already_sealed` (the block); `prikk worktree-status` refuses on both.

`prikk ref complete` appends the missing record **signed with the wiki's maintainer key** (ledger PK-47), which only
inklkunn's signer holds, so there was nothing an operator could run by hand: the wiki stayed flagged until a developer
helped. The step is prikk's own recommendation, the same one the section *A view whose creation was killed* uses, and
the signer takes it for a `seal` under the same discipline.

**What recovery does.** The plan is: clear the stale locks (on the lease record's word, as always), then *run ref
complete once, as prikk's doctor recommends* (`complete-ref-publication`), then *run seal --allow-no-audit once*
(`complete-publication`, the section *A `seal` that was killed after it published its block*: with the ref log written
`doctor` names that cleanup next), then put the worktree back, record the act as sealed, `verify`, `reconcile`, and clear
the flag. Recovery plans it **only when** all of this holds, and the signer reads every part again at the step and
refuses (changing nothing) if it does not:

- `doctor` names exactly that one error, in prikk's own words, for **the act's own view** (the default view, or another view the proposal was accepted into), and nothing else (the debris
  warning and unreached-object notes do not count);
- there is exactly one unfinished act, on that view, and the block the pointer leads to is its own: the one patch the
  block seals has the act's message and files, to the digest, and the block sits on the block the act was made on;
- `prikk ref complete <view> --plan-only` names that ref, **that block** as its target (and the state the pointer leads
  with), the ref log's last record as the state before that block, and the block's own sequence next, with no partial tail
  to remove (prikk's plan is compared with the history, not taken on trust);
- the queue is that one patch: the plain text of `status` shows one patch for the view in a log of one record with no torn
  byte; on 0.58.0, `status --format json` also lists only that patch and says it is **already sealed in that block**; up
  to 0.57.0 it must refuse with the integrity error, and nothing else is read from it;
- no process of somebody else's is working in the repository, the wiki's write lease is held, and no key retirement is
  unfinished (the step signs: it waits for `inklkunn wiki keys finish-retirement`, as sealing does);
- afterwards the tip is the same block and `doctor` no longer names the lead.

The step makes no block: the pointer already moved. **The plan is the same on every prikk**; only the line *saw: prikk status
...* differs. The step is in the recorded plan, the audit trail names it before it is taken, and the step's sentence says
what it did (*the publication of block <id> on <view> is finished: the ref log's missing record is appended (no block is
made)*).

**Which view's worktree is put back.** The `restore-worktree` step restores the baseline of the view the worktree is a
copy of (the branch prikk calls current), never the act's view as such, and its sentence names that view. An acceptance
switches the worktree to its own view before it writes, so after a `seal` killed on `heads/other` the worktree is that
view's new tip and the step finds nothing to put back (a full recovery on a real prikk shows it: 0.55.0, 0.57.0 and
0.58.0); an acceptance into one view that was refused over the unclean worktree of another puts back the worktree's own
view, and the plan, its record and the audit trail say so. The signer refuses a step that names another view than the
worktree's, changing nothing, so the record cannot say one view while another is restored.

**The signer's own temporary files.** A file of the worktree is written to `.<name>.inklkunn-tmp-<digits>` (the digits are the
writing process's id) beside its place and renamed over it; a kill between the two leaves the temporary file, and prikk sees an
untracked file in the worktree. Before the `restore-worktree` step reads the worktree, it **removes every file in the wiki's
worktree whose name is exactly that shape** (a name, then `.inklkunn-tmp-`, then digits and nothing else), as it does for a
lock, on the lease's word that the writer is gone: no process id is checked. Each path removed is named in the step's sentence
and has its own record in the audit trail (`recovery-temp-file-removed`). The whole worktree is read first and the files are
removed only after that has succeeded: a directory that cannot be read stops the step with nothing removed. A dot file of any other shape (`.Home.md.tmp-1`,
`..inklkunn-tmp-1`, a non-numeric ending) is not inklkunn's: the step still stops at it, flagged, and nothing is guessed.

**What still stops.** Everything else is a stop or a witness that cannot be read; nothing is written and the wiki stays
flagged. (While the publication is unfinished prikk's own `status` (up to 0.57.0) and `worktree-status` refuse with an
integrity error; where recovery has not recognized the state it cannot read them, so the plan and the run end with the
witness error *prikk status: …* or *prikk worktree-status: …* instead of a stop with a word: the same fail-closed answer.)

- a lead for another ref, a second error, a second lead, the cleanup's error beside the lead, the lead in other words, or
  `status` reading an ordinary queue (not sealed in the block) beside it: `doctor-trouble`;
- a lead for a view that is not the act's, or a block that is not the act's (its message, its base or its patch
  differ), or the act's block elsewhere in the history: `published-block-is-not-the-act`; a lead with no unfinished act at
  all (its records are gone, say) is `doctor-trouble`: the publication is somebody else's;
- publication-trust findings that nothing excuses beside it: `cleanup-beside-trust-findings`; an unfinished key retirement:
  `retirement-unfinished`;
- `prikk status` naming another block than the view's newest, or a queue that is not that block's patches, or `already_sealed`
  while `doctor` names no error at all, or an ordinary queue while `doctor` names the pending cleanup: two answers of
  prikk's about one state that disagree (below).

Look as under `foreign-queued-patch` (`prikk log` shows the newest block; `prikk verify` says whether the repository is
sound), and do not run `prikk ref complete` or `prikk seal` yourself: `ref complete` signs with a key you do not hold and
`seal` would sign with another.

### When prikk's `status` and `doctor` disagree about a killed `seal`: recovery does not act

**What you see.** From prikk 0.58.0, `prikk status --format json` reads the state a `seal` leaves when it is killed after it
published its block, and says so in `queue.already_sealed`. If the kill landed where `status` and `doctor` do not tell the
same story about one repository, `inklkunn wiki recover` (the plan and the run alike) ends with a witness error that names
both answers, in one of two forms: `prikk status: it says the queue is already sealed in block <id>, while prikk doctor
names no error at all`, or `prikk status: it reads an ordinary queue,
while prikk doctor names a pending cleanup of a publication`. The wiki stays flagged and nothing was written. (A third form,
`it says the queue is already sealed in block <id>, but the newest block of the view is <id>`, and `the queue it lists is not the
patches of the newest block of the view`, is the same refusal for `status` against the history.) Up to 0.57.0 `status` refused
the state outright, and recovery stopped in the same way.

**What it is.** Two answers of prikk's about one state that do not agree. (`already_sealed` beside the one error
`PRIKK-VERIFY-REF-POINTER-LEADS-LOG` is **not** such a state any more: that is the state above, and recovery finishes it.
Before 0.4.0 recovery stopped there, on both versions; ledger PK-49.) Recovery acts on a cleanup or a publication only when
`status`, `doctor` and the history say the same thing (the block `status` names is the newest block of the view, the queue
is that block's patches, and `doctor` names exactly the one error), and **it does not act on two answers that disagree**: it
cannot know which one is right.

**What to run first.** Both are read-only, and run them in the repository's directory:

```sh
prikk doctor
prikk verify
```

Then run `inklkunn wiki recover <wiki> --plan` again: the answers are read afresh each time, and a state that was only
caught half way through a write may read the same everywhere by now. If `doctor` names exactly the one error
`PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING` or exactly `PRIKK-VERIFY-REF-POINTER-LEADS-LOG`, the plan is the one of the sections
above. If the answers still disagree, do not run `prikk seal` or `prikk uncommit` yourself, keep the repository as it is, and
report the output of `prikk status --format json`, `prikk doctor` and `prikk verify` to the project: it is a question for
prikk, and the project records it in the upstream ledger.

## A key retirement that was begun and not finished: `retirement-unfinished`

**What you see.** The plan says `STOP (retirement-unfinished)` and names the key and the commands, when a patch waits to
be sealed, when an interrupted view creation waits to be completed (both sign a record) or when `prikk doctor` reports `PRIKK-TRUST-PUBLICATION-UNTRUSTED` errors for blocks, ref states and ref
updates a retired key sealed. Acceptances on the web or through the API are answered *a change to this wiki's keys is
not finished* (the proposal is kept). The key record holds the state a retirement began from but not its findings
(`rotate --retire-old` stopped half way, or was killed, and said so with a non-zero exit when it could). **What it is.**
The retirement was begun and not ended: the old key may still be trusted (the removal never happened), or be out of the
repository's trust with nothing yet saying which failures are its. **Nothing new is sealed while it lasts** (the signer
refuses every acceptance, every `seal` of a queued patch and every new view, before it changes anything), because a
block written now could not be told from what the removal made fail. **What to do.** Run one of two commands (they need
the operator's secret, as every key command does; **recovery never runs them**):

```sh
inklkunn wiki keys finish-retirement <wiki>                    # does whatever step remains, the removal of the key included
inklkunn wiki keys abandon-retirement <wiki> --confirm <slug>  # gives it up: the old key is trusted again, nothing is retired
```

Abandoning leaves the old key trusted and retires nothing; `inklkunn wiki keys retire <wiki> --key <id> --confirm <slug>
--accept-unverifiable-history` retires it later, by its id (`docs/KEYS.md`).

After either command, run `inklkunn wiki recover <wiki>`. You never run `prikk trust maintainer` yourself. If `finish-retirement` refuses with
a reason no later run can cure (the repository changed outside inklkunn, the trusted keys are not the ones the retirement
began with, a block that lost its signature was not the old key's, prikk counted something different), it says so and
names `abandon-retirement`; do not edit the key record. See `docs/KEYS.md`.

**Findings that cannot be traced: recovery does not cure them.** When the retirement's `verify` after the removal names an
act the service did not make with the old key (a block sealed with it after the rotation that replaced it, a ref state
from a `branch close` or `branch create`, a tag), `retire` / `rotate --retire-old` / `finish-retirement` record nothing and
the retirement stays unfinished: the plan stops at `retirement-unfinished` (never at `doctor-trouble`), and the stop and
`status` carry one sentence: *the repository holds acts with this key that cannot be traced to what it sealed for this
service; nothing excuses them, and this service seals nothing more until the history is restored from before them
(`docs/KEYS.md`, compromise) or the retirement is given up with `abandon-retirement`, which trusts the key again*.
`inklkunn wiki recover` cannot cure this, and no text tells you to run it for it; `finish-retirement` refuses with the
same findings. The way out is in `docs/KEYS.md` (the compromise runbook, step 4): restore the repository, the key
directory and the store together from a backup taken before the act, or give the retirement up.

## A killed `seal` on a wiki with a retired key: finished by recovery, or `cleanup-beside-trust-findings`

**What you see.** The pending cleanup of the section above (a block published, its patch still queued) on a wiki whose
retirement is recorded. **What it is.** While the cleanup is pending `prikk verify` fails by two conditions
(`blocking-ref-publication` and `publication-trust`). Recovery finishes the cleanup (`complete-publication`, as above)
**only when** `verify` fails by exactly those two, **every** publication-trust finding is in a retirement's recorded set,
`doctor` shows nothing but the cleanup once those findings are taken out, and the published block is the unfinished act's;
the rule that excuses a failure (publication trust alone, all of it recorded) and the rule an acceptance confirms by do not
change. **After the step** the ordinary rule must hold: `verify` fails by publication trust alone, and all of it recorded;
otherwise recovery stops and the flag stays. **When it stops here** (`STOP (cleanup-beside-trust-findings)`), a
publication-trust finding is not in any retirement's record, or something else fails besides: nothing is changed, and it
is for the architect to decide. Do not run `prikk seal` yourself.

## An empty lock file: recovery cannot read the witness

**What you see.** `inklkunn wiki recover <wiki>` (or `--plan`) does not make a plan. It ends with `a witness could
not be read, so nothing is concluded: prikk unlock: … a recorded pid is not a number`, and the wiki stays
flagged. **What it is.** A process that was killed the instant prikk created a lock file, before prikk wrote a word
into it. `prikk unlock` lists it with `recorded pid: (unparseable)` (0.55.0, 0.56.0) or `recorded pid: (not read: the lock body is incomplete)` (0.57.0 and later). Recovery does not know
what the lock belongs to, so it clears nothing; nothing was changed.

**Before.** From the repository directory (as under `foreign-queued-patch`):

```sh
prikk unlock                       # the lock, with `recorded pid: (unparseable)` or `(not read: …)`; copy the path it prints
ls -l <that path>                  # size 0: the file was never written to
ps ax | grep -E 'prikk|bwrap'      # no prikk or bwrap of anybody is working in this repository
```

If the file is not empty, or any process is working in the repository, this is not the state; stop here and read
`foreign-process` instead. **The step.**

```sh
prikk unlock --lock <that path> --force    # clears that one file and nothing else
```

(`--force` is the form that keeps working: an empty lock names no process, so prikk will not take `--yes` for it from
0.58.0 on. It also overrides a holder that **appears running**, so use it for this one file only, and only after the three
checks above: size 0, and no prikk or bwrap of anybody working in this repository.) **After.**
`prikk unlock` prints `no locks currently held`, `prikk status` and `prikk verify` read as before, and `inklkunn
wiki recover <wiki> --plan` now makes a plan; run `inklkunn wiki recover <wiki>`. Nothing in the history was
touched at any point.

## A lone `ACTIVE-REF-METADATA-DEBRIS` warning: not in the way

prikk's stale ref metadata; the next accepted change clears it. `prikk doctor` reports one warning,
`PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS` (*active WAL is empty but stale ref metadata remains*), after a `seal` was
killed just after it published its block; prikk says it is harmless (`verify` and `doctor` exit 0 with it). Recovery
notes it in the plan and goes on: it is never a stop, beside a pending cleanup or an unfinished view creation too (the
signer's step for either reads only that one finding, apart from this warning). Do **not** run `prikk seal` with nothing queued to make it go
away (it clears the metadata and then exits 1), and do not delete files under `.prikk/active/`.

## A view whose creation was killed: finished by recovery, or `view-creation-unclear`

**What you see.** After the service died while a reviewer was creating a view (an alternative view of the wiki), the
wiki is flagged and `inklkunn wiki recover <wiki> --plan` says `view creation <id> for heads/<name> never ended`,
beside what prikk shows of the view and whether `doctor` names its publication. Nothing else is wrong with the wiki.
**What it is.** `prikk branch create` publishes the new ref in two writes: the ref's pointer, then the ref log.
Killed between them it leaves the view **listed** (`prikk branch list` shows it), `prikk verify` failing, and `prikk
doctor` reporting exactly one error, `PRIKK-VERIFY-REF-POINTER-LEADS-LOG` (*authoritative pointer leads committed ref
log by one transition*), whose recommendation is ``run `prikk ref complete heads/<name>` `` (prikk 0.70.0 says more after it:
that the command signs, and what a repository **without** a maintainer key does instead, a way that runs `bundle import` and that a
wiki of this service, which always has a key, never needs: recovery runs `ref complete` and nothing else). While it stands, prikk
refuses every other publication, a seal included, so no acceptance can run: that is why the wiki is flagged. (A kill
before the pointer leaves nothing in the repository; a kill after both writes leaves a whole view. Recovery tells the
three apart from what prikk shows, never from the listing alone, because the listing shows a half-published view
as it shows a whole one.)

**What recovery does by itself.** Not a stop, and nothing for you to do. Recovery reads the act's record (the name, the
view it was forked from, and the block that view was at), `prikk branch list --all` (closed views included) and
`prikk doctor`, and takes exactly one of these:

- the view is listed at the block it was forked from and `doctor` names nothing unfinished: the act ends *created*
  (`end-view-created`);
- the same, with `doctor` naming exactly that one ref's publication and nothing else: the step `complete-view-creation`,
  which is prikk's own recommendation (`prikk ref complete heads/<name>`, not `seal`), run by the signer once, and then
  the act ends *created*. The signer does it only when the recovery act records that very step for that very creation,
  `doctor` names exactly that lead, and prikk's own `ref complete heads/<name> --plan-only` says it will append the
  first record of the ref (no log tip, sequence 1, nothing to remove first) onto the block the creation's record names as
  the view's start (the block its source pointed at when the act was written, not wherever the source points later);
  afterwards `doctor` must no longer name it. It makes no block, and a key retirement that is not finished pauses
  it as it pauses a seal;
- the view is not listed and `doctor` names nothing unfinished: nothing happened, and the act ends *failed*
  (`interrupted`; `end-view-failed`), which frees the name.

**`STOP (view-creation-unclear)`.** Anything else is a stop, with the repository exactly as recovery found it: the
view is listed at **another block** than the one it was forked from, or its block cannot be read, or the view is not
listed while `doctor` names its publication, or a patch is queued, a seal's cleanup is pending or a commit is torn
beside it. (A second error in `doctor`, or a lead for another ref, is `doctor-trouble`; two creations that never
ended are `several-acts`.) The act stays open and the wiki stays flagged.

**Look, without changing anything.** From the repository directory (as under `foreign-queued-patch`):

```sh
inklkunn wiki recover <wiki> --plan   # the act, what prikk shows, and the STOP with its meaning
prikk branch list --all               # the view, with its closed mark; the name is never made again if it is closed
prikk doctor                          # the error PRIKK-VERIFY-REF-POINTER-LEADS-LOG, if the publication is unfinished
prikk ref complete heads/<name> --plan-only   # what prikk would append: the ref, the target block, the sequence; writes nothing
prikk log --ref heads/<name> --limit 1        # the view's newest block: it must be the one the plan names
```

**What you may do.** If the output shows the lead for exactly that view at the block it was forked from, the stop is not
this one: run `inklkunn wiki recover <wiki>` and recovery takes the step. For the stop itself, keep the output above
and wait, as under `foreign-queued-patch`: the wiki serves every read, the history is untouched, and `inklkunn wiki
export` writes it to somewhere safe meanwhile. Which block the view should have is a decision about the wiki's
records, for the architect, who needs that output. **Do not** run `prikk ref complete`, `prikk branch close` or any
`prikk doctor` repair yourself on a wiki the service runs: recovery runs the first only bound to its recorded act,
and none is a step to take beside a service that may be writing. **After.** Nothing changed: the plan stops at
`view-creation-unclear` again until the state is one of the three above.
