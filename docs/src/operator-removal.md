# Removing content for good, and deleting an account

A removal cannot reach everything, and you are to know what before you begin. This is what it does not reach:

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

**The claim is this and no more: no line of what you remove survives whole anywhere inklkunn reads or writes, except where the plan lists it.**
The plans give the same list, word for word, and so does the outcome of every run that ends. The words above are the program's.

## When to use it

Hiding (the moderation form) keeps the content: the repository, every backup and every export still hold it, and a moderator
can restore it. **Removal is for content that must not exist**: a court order, a leaked secret, personal data a law says to
delete. It is the **operator's** act: it is run from the command line on the server's host, as the service's user, and
there is no way to ask for it, or to run it, from the web. Only what a moderator hid can be removed (**nothing removes what
was not hidden**), and only a hide that is in force and has no appeal open.

A removal rebuilds the wiki's history without the removed parts, which **changes the id of every change from the first one
that held them**. Every change keeps its number and its date, and an address that holds an old id is answered with a redirect (`308`) to the new one. The people
who wrote the wiki are not asked: the wiki is the same wiki afterwards, and says, where a hidden part was, that it was
removed.

Do not use it to remove something that was never hidden, or to remove a person from a wiki's history other than by
deleting their account (below).

## Before you begin

1. **Decide which backups you will destroy**, and where else the content went (exports, archives, clones, another wiki
   that received this one's history). The list above is what inklkunn cannot do for you.
2. **List the hides in force:** `inklkunn wiki remove <wiki> --list` prints each act with its id, the kind of item, the
   item's id, the views, the parts, the reason's category, the date and how its appeals stand. It never prints content, a
   path or a name. A hide whose content a removal has already removed ends its line with `removed` and the time: the act
   stays in force, and a plan that names it says nothing is left.
3. **Read what the wiki is**: `inklkunn status` says whether it is flagged, being recovered or under another removal. A
   removal refuses a wiki in any of those states.

## The plan

```sh
inklkunn wiki remove <wiki> --plan --act <act id> [--act <act id> ...]
```

The plan reads everything and **writes nothing**. It says, in this order:

- **What a removal does not reach** (the list above).
- **What it would remove**: the acts named, each with the parts it hides, and the changes of the history that are rebuilt.
- **What it refuses, each by name and with its way forward:** an open appeal; an act not in force; a hidden part that is held
  by something not hidden (in another view, earlier, at the tip, in an open proposal); a hide by an act you did not name;
  a revision that cannot be traced; history received from another wiki; a change inklkunn did not seal; a wiki that is
  flagged; a key retirement that is unfinished; another removal; a format of repository the running prikk cannot make.
  **A plan that refuses prints no digest**, so it cannot be run.
- **What it lists, for you to judge** ("listed, not refused"): the shared whole lines, the near copies and the strings it
  found, each by place. **A near copy is a run of eight words in a row** (in a script written without spaces, twenty
  letters in a row) **shared with a removed line**. The plan gives each by the change that holds it, and for a removed
  line the number of the line: compare those numbers with what a moderator sees under *show hidden content*. A listed place is
  not removed by the run; if it is the same content, hide it as text and plan again.
- **How long the wiki takes no changes**, and the room needed beside the old repository.
- **A digest**, which the run needs. Plan again whenever anything changes: the run refuses a digest that no longer matches.

`--all` prints every entry of every list; without it each list stops at 100.

An imported author's name, which the history carries as text, is removed too, with `--imported-name -`: the name is
read from standard input, one line, and is **never an argument** (a command line is in the process list and the shell's
history). The plan says how many changes carry it and lists where else it is found.

## The run

```sh
inklkunn wiki remove <wiki> --act <act id> [--act <act id> ...] --plan-digest <digest>
```

It takes the wiki's write lease and works in **five phases**, each said as it goes: build the new repository and the key
record beside the live ones and verify them; mark the wiki and pause reads; rewrite the store in one transaction (the ids,
the redacted text, the map); swap the repositories; clean up and checkpoint the store's log. **While it runs the wiki takes
no changes** (a person who writes is told that the operator is working on the wiki, and to try later), and **from phase 2 to the end
reads are paused too**. `serve` may keep running, and the other wikis take writes throughout. A backup and a recovery refuse
this wiki while it is marked.

**A stopped run is not lost.** The marker beside the wiki says which phase it reached:

- **Before the store's transaction commits (phases 1 and 2),** `inklkunn wiki remove <wiki> --abandon` discards the new
  repository and the marker and leaves the wiki exactly as it was. It says that the store stays at version 20.
- **After it (phases 3 and 4),** only finishing is possible: `inklkunn wiki remove <wiki> --finish` completes the swap
  where it stopped. `--abandon` says so and does nothing. **`serve`'s start also completes a removal that was stopped after the commit**, and
  refuses that wiki until then.
- `inklkunn status` names a wiki with an unfinished removal, with the command that mends it.

## Afterwards: compact the store, and destroy the older backups

1. **Stop `serve` and run `inklkunn compact`.** The store's free pages, and the search index's old segments, may still hold
   removed text, or a deleted account's earlier names, until then; the outcome of a run and `inklkunn status` say so
   ("compaction due since …", naming the removal or the account deletion that made it due), after a removal and after an
   account deletion, even one that rebuilt no wiki.
   `compact` refuses while another process holds the store open. A backup made after the run does not carry the free pages.
2. **Destroy every backup, export and archive made before the run.** The outcome names the date. A restore of an older
   backup **brings the removed content back**, with the old ids, and says so in its summary; it must then be run again.
3. **Look at what the plan listed** and was left: each listed place is yours to judge.

The audit trail has the run: begun, and finished, with ids and fixed words and nothing else. **No content, path or name is
in a plan's digest, an outcome, a log line or the audit trail**: only ids, counts, categories, dates and line numbers.

## Deleting an account

```sh
inklkunn account delete <login | account id> --plan [--all]
inklkunn account delete <login | account id> --plan-digest <digest>
```

A person asks that their name be removed. The plan reads every wiki and writes nothing: the account's roles, open
proposals and open appeals, what each wiki's history says of it, what would be refused and why, and the same list of what
is not reached. The run has two steps:

1. **At once, in the store:** the account is disabled; its sessions and tokens end; its login, password, linked identities,
   watches, inbox, token labels, drafts and display name are cleared; it is marked deleted; its roles are taken away (each
   recorded as the operator's decision); and its open proposals are withdrawn. **The last administrator of a wiki cannot be
   deleted**: grant the role to someone else first.
2. **Each wiki in turn,** under the wiki's own hold: it is planned again and rebuilt with the account's name taken out of
   the messages that name it (`Proposed-By`, `Accepted-By`), **keeping its id**. Everywhere the wiki shows the person, it shows
   *a former member*, never a name. A wiki that cannot be rebuilt is named, with the reason, and the others go on; the command
   then says how to go on from where it stopped (plan the account again **by its id**, since its sign-in name is gone, and run
   what the plan prints). **The deletion is reported finished only when no wiki is left that may still carry the
   name.** What it keeps is in the plan's list above (the audit trail's `account link` lines, an imported history's names,
   a name someone else wrote in free text).

A deleted account stays deleted: it cannot be brought back. The outcome ends with
the same list and the date before which to destroy backups, and says that `inklkunn compact` is due (`inklkunn status`
says it too, naming the deletion, whether or not any wiki was rebuilt).
