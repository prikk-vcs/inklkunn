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

Each start also says what it found and did: a staging directory a killed backup left, a creation a killed process
left, how many seed directories it removed after an unclean stop, and the warnings the other pages name (no trusted
proxy declared, a secret file others can read, an open `INKLKUNN_JOIN`).
