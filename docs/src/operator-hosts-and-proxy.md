# Two hosts, the proxy and TLS

## Two hosts

The server answers to two host names, from one listener, and tells them apart by the request's `Host` header:

| Setting | What it serves | Example |
|---|---|---|
| `INKLKUNN_APP_ORIGIN` | the pages, the forms and the API | `https://wiki.example` |
| `INKLKUNN_CONTENT_ORIGIN` | what people wrote, as inert bytes: a page's source and an attachment's file, and nothing else | `https://files.wiki.example` |

Both are required. The reason for two is that a file a person uploaded must never run in the origin where people are
signed in: the content origin carries no session, answers with a sandboxing content policy, and serves only what is
under `/{wiki}/-/file/…` and `/{wiki}/-/raw/…`. A request whose `Host` is neither name is answered `421`, and a request
for a page on the content host (or for a file on the application host) is answered with a plain not-found.

**Point both names at the proxy** (two DNS records, or one wildcard), and **get a certificate that covers both**.
The server refuses to start when:

- the two origins are the same; or
- they have the same host and the server is bound to an address that is not loopback (a cookie is shared by every port
  of a host, so a different port is not a different origin that matters).

The session cookie is a `__Host-` cookie (`Secure`, no `Domain`), so a browser never sends it to the content host, even
when that host is a subdomain of the application's. It also means that **signing in needs HTTPS** (or a browser that
treats `localhost` as secure).

### The content origin under the application's registrable name

Choose the content host **under the application's own host name**: `files.wiki.example` for `wiki.example`. Then a
browser counts the two as one *site*, and the content host can say `Cross-Origin-Resource-Policy: same-site` on every
answer, which is what stops another site's page from embedding a wiki's images and files.

The server decides this once, at start, **without the public-suffix list**, and it says *one site* only when it cannot
be otherwise:

- both origins have the same scheme, **and**
- they have the same host (the ports may differ), **or** one host is a subdomain of the other and the parent has at
  least two labels (`files.wiki.example` under `wiki.example`; `files.example.org` under `example.org`).

Anything else is treated as two sites, among them **siblings**: `wiki.example.org` and `files.example.org` are one site
to a browser, but only the public-suffix list could tell `example.org` from `co.uk`, so the server does not guess. For
siblings, and for two unrelated names, **an image** served by the content host says `cross-origin` (the application's
pages could not show it otherwise) and everything else on it still says `same-site`. The cost is that another site's
page can embed an image of a wiki that anyone may read; a restricted wiki's images are reached by signed addresses that
end after ten to fifteen minutes, whoever embeds them.

Your choices are therefore two. **Put the content host under the application's host** (the first rule above), or
**accept cross-origin images** and keep the two names as they are. You can see which you have with
`curl -I <the address of an image on the content host>` and a look at `Cross-Origin-Resource-Policy`. Nothing else
changes between the two.

## The proxy and TLS

The server has no TLS and binds `127.0.0.1:8080` by default (`INKLKUNN_BIND`). The usual deployment is a proxy on the
same host: it holds the certificate for both names, ends TLS, and passes every request to the server. The server sends
`Strict-Transport-Security` itself when the application origin is `https`. What the proxy must do:

- **Pass `Host` as the browser sent it.** The server tells the two hosts apart by it, and answers `421` to a name it
  does not know. (nginx's default replaces it with the upstream's address; set it.)
- **Set `X-Forwarded-For` to the client's address** (replacing what the client sent, not appending to it) and **declare
  the proxy: `INKLKUNN_TRUSTED_PROXIES=127.0.0.1`** (comma-separated addresses of the proxies *themselves*, never a
  network that clients are in). Without it every client counts as the proxy's address and thirty wrong passwords by
  anyone lock every password sign-in for fifteen minutes; the server says so at every start while no proxy is declared.
  [SECURITY.md](https://github.com/prikk-vcs/inklkunn/blob/main/SECURITY.md) has the whole rule.
- **Add no caching of its own.** The server sets `Cache-Control` on its answers (a page is `private, no-cache`; a file
  is too, so that a takedown takes effect at the next view), and a shared cache must obey it.
- **Send both hosts to the same listener.**

### The proxy's logs hold what inklkunn's log never does

inklkunn's own log writes no request path, no query and no client address (RFC 012 D-7). **A proxy's access log holds
all three.** Two things follow.

- **On the application host** the log holds each visitor's address and the path of each page, and a page's path is its
  name. Whether to keep that, and for how long, is your decision.
- **On the content host the query string is a credential.** For a wiki that anonymous visitors may not read, the
  application writes each image and each source link with `?sig=…&exp=…`: a signature that opens that one file or
  source until `exp`, ten to fifteen minutes. **Anyone who can read a log line that holds the query can open that file
  until it ends.** So **the proxy must not log the query of the content host**: do not write the access log for that
  host at all (the content host's paths are not needed by anyone), or log it with the query removed.

An example for nginx (a sketch to adapt, not a tested file):

```nginx
server {
    listen 443 ssl;
    server_name wiki.example;
    ssl_certificate     /etc/ssl/wiki.example.pem;
    ssl_certificate_key /etc/ssl/wiki.example.key;
    access_log /var/log/nginx/wiki.access.log;      # addresses and paths: your choice
    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_set_header Host $http_host;
        proxy_set_header X-Forwarded-For $remote_addr;
    }
}

server {
    listen 443 ssl;
    server_name files.wiki.example;
    ssl_certificate     /etc/ssl/wiki.example.pem;  # a certificate that covers both names
    ssl_certificate_key /etc/ssl/wiki.example.key;
    access_log off;                                  # the query string carries the signature
    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_set_header Host $http_host;
        proxy_set_header X-Forwarded-For $remote_addr;
    }
}
```

**The error log is a log too.** nginx writes the request line, query included, into its error log when an upstream
fails. Whatever proxy you use, look at what its error log quotes for a failed request to the content host, and keep
that log at a level that does not.

### The liveness probe goes to the application host

`/-/health` answers on the application host only. A probe must send that host's name, or it is answered `421`:

```sh
curl -fsS -H 'Host: wiki.example' http://127.0.0.1:8080/-/health
```

What it answers is in [Watching the server](operator-watching.md). (The wiki pages named *health*, at
`/{wiki}/-/health`, are something else: lists of what can be improved in a wiki, for its readers.)
