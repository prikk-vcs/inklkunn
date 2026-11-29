# Watching the server

## The health answer

`GET /-/health` on the application host (see [the probe](operator-hosts-and-proxy.md#the-liveness-probe-goes-to-the-application-host))
is the proxy's or the orchestrator's liveness probe. **To anyone it answers one word**, and nothing more: no wiki, no
path, no count.

| Answer | Status | When |
|---|---|---|
| `ok` | `200` | the store answers, prikk runs at or above the floor, and the key store holds the records of every wiki |
| `degraded` | `503` | **the server cannot serve at all**: the store does not answer, or prikk is missing or older than the floor |
| `degraded` | `200` | one wiki's key records are missing: the server serves its other wikis |

The status is `503` only for what stops every wiki, so one wiki can never make an orchestrator restart, or a proxy
drop, a server whose other wikis are fine. **The checks are made at most once every ten seconds**, and the answer is
kept between them, so no number of probes can make the server start a process.

When the answer is `degraded`, the reason is the operator's, not the visitor's: ask `inklkunn status`.

## `inklkunn status`

Run as the service's user with the server's settings. It lists every wiki: its prikk format; its verification state;
whether it is flagged and why, in [RECOVERY.md](https://github.com/prikk-vcs/inklkunn/blob/main/docs/RECOVERY.md)'s
words; its writes-index queue; and **whether its key records are present**. It reads the store read-only and the
repositories without taking a lease, so it can be run beside the server and beside a backup.

A wiki whose key records are missing is named with exactly that, in the operator's words: *the key records of wiki X
are missing: restore the key directory from a backup (KEYS.md); re-keying is not available yet*. A contributor whose
write is refused for that reason is told something else, in their own words: *this wiki cannot take changes until the
operator restores its keys.*

### The counters

The running server writes its counters every ten seconds to `<data dir>/status.json` (atomically, readable by its
owner alone), and `status` shows them **with their age**: the admissions, the refusals (by kind), the
acceptances, the background builder's queue and the number of prikk calls. There is **no endpoint** that serves them.
When the file is **older than a minute**, `status` says that the server may not be running, and shows no counter as
current. The file is not part of a backup.

## The log

The server writes one structured line per event, to standard error (the service manager's journal, or the container's
log): `logfmt`-shaped, with `level`, `event`, the wiki's id where there is one, and the request's id. A request is
logged by its method, its route's declared pattern (the placeholders as declared, never the address asked for), its status
and its time:

```
level=info event=request request=0123456789abcdef method=GET route=/{slug}/{title} status=200 ms=4
```

The method is one of `GET`, `HEAD`, `POST`, `PUT`, `PATCH`, `DELETE` and `OPTIONS`, or `other` for any method outside
those: a client may send any word as its method, and none of its words reaches the log.

**A line never holds** page text, a comment or a name; an email or IP address; a request's path or query; an error's
detail text (an error is logged by its kind: prikk's own messages can name paths); or a secret. A test runs the
end-to-end tests with a capture of the log and fails on any planted marker of those it finds in any line.

**That is the server's log only.** The reverse proxy's access log holds addresses and paths, and on the content host
the query string that carries a signed address; what it keeps is your choice, and
[the proxy page](operator-hosts-and-proxy.md#the-proxys-logs-hold-what-inklkunns-log-never-does) says what to leave out.

### What a start says

**A start's lines are the same kind of line, and hold nothing you set.** The first is `event=start.server`:

```
level=info event=start.server version=0.6.0 bind=127.0.0.1:8080 confined=yes signing=yes floor=0.54.0 prikk=0.59.0 wikis=3
```

The address is the one the server binds, prikk's version is read as three numbers, `floor` is the oldest prikk this
version runs with, and `wikis` is how many the store lists. **The origins, the data, key and seed directories, the
secret file's path and the wikis' names are not in it, nor in any line below**: a wiki is named by its id (`wiki=…`;
`inklkunn status` lists the wikis with their names), and what to do about it is a sentence the program carries (`msg=…`),
never the text of an error. A line at `level=warn` is one to read:

| `event=` | Said when |
|---|---|
| `start.server` | the server is up (at `warn` when prikk is not confined by bubblewrap: `confined=no`) |
| `start.proxy_not_declared` | no trusted proxy is declared (`INKLKUNN_TRUSTED_PROXIES`); `loopback=yes` for a loopback bind |
| `start.join_open` | `INKLKUNN_JOIN` is `anyone` or `provider` (`join=…`): an open door is said at every start |
| `start.signer_off` | the server cannot sign (`kind=secret-file-missing`, `seed-directory-not-private` or `signer-not-opened`); it still reads, stores proposals and comments, and refuses every change to the history |
| `start.secret_file_exposed` | the secret file can be read or changed by others (`problem=group-or-others`) or is owned by another user (`problem=foreign-owner`) |
| `start.content_addresses_off` | the content origin has no key for signed addresses, so it serves no wiki anonymous may not read |
| `start.key_directories_removed` | the signer removed leftover key directories of a killed call (`directories=…`) |
| `start.creation_removed`, `start.creation_completed`, `start.creation_live`, `start.creation_left_behind`, `start.creation_audit_unwritten` | what the sweep of unfinished wiki creations did to a wiki (`wiki=…`); the last: the act was done and its outcome could not be written to the audit trail |
| `start.creations_not_examined`, `start.creations_not_removed` | the sweep could not look at the creations, or could not remove them for want of the signer (`kind=…`); the next start tries again |
| `start.recovery_done`, `start.recovery_nothing`, `start.recovery_stopped`, `start.recovery_busy`, `start.recovery_failed`, `start.recovery_not_begun`, `start.recovery_audit_unwritten`, `start.recovery_unavailable` | what the start's recovery of a wiki that needed it came to (`reason=…`, and `at=…` where a step stopped it); a wiki recovery did not mend refuses writes and serves reads until a person runs `inklkunn wiki recover` |
| `start.checkpoint_refreshed`, `start.checkpoint_not_refreshed`, `start.checkpoints_not_refreshed` | prikk's checkpoint record for a wiki (`kind=…` says why not), or for all of them |
| `start.wikis_not_listed` | the store could not list the wikis for a step (`step=recovery`, `checkpoint` or `resume`); the step is tried again at the next start |
| `start.writes_index_resumed`, `start.writes_index_not_resumed` | a wiki's background build of who wrote each page |
| `start.provider_on`, `start.provider_missing` | provider sign-in, and joining through one that is not configured |

A staging directory a killed backup left is `event=backup.staging_removed`. A start that cannot go on says why on the
terminal, in words that name the setting; that is a refusal and not a log line.
