//! **The server's log lines** (RFC 012 D-7; threat model C-19d): one line per event, in the shape logfmt reads, hand-written
//! (no crate for it), and **made so that a line cannot hold content**.
//!
//! A line is `level=warn event=page.read_failed wiki=<id> request=<id> kind=prikk.unavailable`. The type is the rule: the event
//! and the kind are `&'static str`, so no text a person, a page or prikk wrote can be given to them, and every other field is a
//! number or a `&'static str` word too. There is no method that takes a message, an error's `Display` or a path. A call site that
//! has an error maps it to a kind with the error's own `log_kind()` (`StorageError`, `StoreError`, `AuthError`, `ReadError`,
//! `ProposalError`), which answers from the *variant* and never from the text (prikk's messages can name paths, and a cause can
//! name a page); an error with no `log_kind` is logged by its event alone.
//!
//! The wiki is named by its **id** (a UUID the store made, which names a directory and no person), never its slug or its name, and
//! the request by the id the server made for it. A request is logged by its route's declared pattern (`/{slug}/-/proposals/{id}`,
//! with the placeholders as they are declared, never the address asked for), its method (a word of the log's own: a method outside
//! a closed set is `other`), its status and its time.
//!
//! Values are escaped on the way out (a quote, a backslash, a line break or any control character, a space and an `=`): with
//! the type above nothing that needs it can arrive, and the escape is there so that a later field of another kind cannot break a
//! line into two.

use std::cell::Cell;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};

use inklkunn_store::WikiId;

pub mod vocabulary;

/// How much a line matters to the operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// What happened, as it should: a request served, a worker started.
    Info,
    /// Something the operator may need to look at: a read that could not be made now, a refused write that was the server's.
    Warn,
    /// Something is wrong and the server is not doing what it should.
    Error,
}

impl Level {
    const fn word(self) -> &'static str {
        match self {
            Level::Info => "info",
            Level::Warn => "warn",
            Level::Error => "error",
        }
    }
}

/// The id of a request, made when it arrived: sixteen hex digits, the same in every line that request caused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestId(u64);

static NEXT: AtomicU64 = AtomicU64::new(1);

impl RequestId {
    /// A new id: this process's start (so that two runs never repeat one) in the high half, a count in the low half.
    pub fn next() -> Self {
        static BOOT: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
        let boot = *BOOT.get_or_init(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs())
        });
        RequestId((boot << 32) ^ NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

impl std::fmt::Display for RequestId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

tokio::task_local! {
    /// The request an async task is serving.
    static REQUEST: RequestId;
}

thread_local! {
    /// The request a blocking thread is working for (set by [`blocking`] for the time of one closure).
    static WORKING_FOR: Cell<Option<RequestId>> = const { Cell::new(None) };
}

/// The request being served by the task or thread this runs on, if any.
pub fn current_request() -> Option<RequestId> {
    WORKING_FOR
        .with(Cell::get)
        .or_else(|| REQUEST.try_with(|id| *id).ok())
}

/// Run `future` as the work of the request `id`: every line it logs, and every line of the blocking work it starts through
/// [`blocking`], carries the id.
pub async fn serving<F: std::future::Future>(id: RequestId, future: F) -> F::Output {
    REQUEST.scope(id, future).await
}

/// `tokio::task::spawn_blocking`, with the request of the caller carried onto the blocking thread, so that a line logged there is
/// the request's. `None` when the task could not run (it panicked or the runtime is going down), as the caller of
/// `spawn_blocking(..).await.ok()` has it.
pub async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let request = current_request();
    tokio::task::spawn_blocking(move || {
        let before = WORKING_FOR.with(|cell| cell.replace(request));
        let done = work();
        WORKING_FOR.with(|cell| cell.set(before));
        done
    })
    .await
    .ok()
}

/// A value of a field: a count, a number of a version, an address (a type that holds digits and nothing else) or one of the program's own words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Value {
    Word(&'static str),
    Count(u64),
    /// A version, `major.minor.patch`.
    Version(u64, u64, u64),
    /// The address the server listens on: digits, dots, colons and brackets, whatever the setting held.
    Address(std::net::SocketAddr),
}

/// One event, ready to be written. See the module's text for what it cannot hold.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use = "a line is written by `emit`"]
pub struct Line {
    level: Level,
    event: &'static str,
    wiki: Option<WikiId>,
    kind: Option<&'static str>,
    says: Option<&'static str>,
    fields: Vec<(&'static str, Value)>,
}

impl Line {
    /// An event at `level`. `event` is a dotted name of the program's own (`page.read_failed`).
    pub fn new(level: Level, event: &'static str) -> Self {
        Line {
            level,
            event,
            wiki: None,
            kind: None,
            says: None,
            fields: Vec::new(),
        }
    }

    /// An event at [`Level::Info`].
    pub fn info(event: &'static str) -> Self {
        Line::new(Level::Info, event)
    }

    /// An event at [`Level::Warn`].
    pub fn warn(event: &'static str) -> Self {
        Line::new(Level::Warn, event)
    }

    /// An event at [`Level::Error`].
    pub fn error(event: &'static str) -> Self {
        Line::new(Level::Error, event)
    }

    /// The wiki it happened in, by id.
    pub fn wiki(mut self, wiki: &WikiId) -> Self {
        self.wiki = Some(wiki.clone());
        self
    }

    /// What kind of failure it was: a word of the program's own, from an error's own `log_kind()` or the [`vocabulary`]. Never an error's text.
    pub fn kind(mut self, kind: &'static str) -> Self {
        self.kind = Some(kind);
        self
    }

    /// A sentence of the program's own that tells the operator what to do (a fixed text in the source, never built from anything
    /// that happened), written as the line's `msg`.
    pub fn says(mut self, sentence: &'static str) -> Self {
        self.says = Some(sentence);
        self
    }

    /// A field that is one of the program's own words.
    pub fn word(mut self, key: &'static str, word: &'static str) -> Self {
        self.fields.push((key, Value::Word(word)));
        self
    }

    /// A field that is how many of something there were.
    pub fn size(self, key: &'static str, how_many: usize) -> Self {
        self.count(key, u64::try_from(how_many).unwrap_or(u64::MAX))
    }

    /// A field that is a count.
    pub fn count(mut self, key: &'static str, count: u64) -> Self {
        self.fields.push((key, Value::Count(count)));
        self
    }

    /// A field that is a version (`major.minor.patch`): three numbers, as a program parsed them from a version's text, never the text.
    pub fn version(mut self, key: &'static str, (major, minor, patch): (u64, u64, u64)) -> Self {
        self.fields.push((key, Value::Version(major, minor, patch)));
        self
    }

    /// A field that is the address the server listens on. The type is the rule: a socket address holds digits and separators and
    /// nothing a setting could have put there.
    pub fn address(mut self, key: &'static str, address: std::net::SocketAddr) -> Self {
        self.fields.push((key, Value::Address(address)));
        self
    }

    /// The line as text, without a line break: `level` and `event` first, then the wiki, the request (when the line is made while
    /// one is being served), the kind and the other fields in the order they were given.
    pub fn render(&self) -> String {
        self.render_for(current_request())
    }

    /// [`Line::render`] for the request `request`.
    pub fn render_for(&self, request: Option<RequestId>) -> String {
        let mut out = String::with_capacity(96);
        let _ = write!(
            out,
            "level={} event={}",
            self.level.word(),
            escape(self.event)
        );
        if let Some(wiki) = &self.wiki {
            let _ = write!(out, " wiki={}", escape(wiki.as_str()));
        }
        if let Some(request) = request {
            let _ = write!(out, " request={request}");
        }
        if let Some(kind) = self.kind {
            let _ = write!(out, " kind={}", escape(kind));
        }
        if let Some(sentence) = self.says {
            let _ = write!(out, " msg={}", escape(sentence));
        }
        for (key, value) in &self.fields {
            match value {
                Value::Word(word) => {
                    let _ = write!(out, " {key}={}", escape(word));
                }
                Value::Count(count) => {
                    let _ = write!(out, " {key}={count}");
                }
                Value::Version(major, minor, patch) => {
                    let _ = write!(out, " {key}={major}.{minor}.{patch}");
                }
                Value::Address(address) => {
                    let _ = write!(out, " {key}={}", escape(&address.to_string()));
                }
            }
        }
        out
    }

    /// Write it to `sink`, the operator's log.
    pub fn emit(&self, sink: &dyn Fn(&str)) {
        sink(&self.render());
    }
}

/// A logfmt value: as it is when it is plain, else in quotes with `\"`, `\\`, `\n`, `\r`, `\t` and `\u{..}` for the rest of the
/// control characters. A value is plain when it is not empty and holds no space, quote, backslash, `=` or control character.
pub fn escape(value: &str) -> String {
    let plain = !value.is_empty()
        && !value
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '\\' | '='));
    if plain {
        return value.to_owned();
    }
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The line one request leaves when it ends: its method (one of the log's own words, [`vocabulary::method`]), its route's declared
/// pattern, its status and its time in milliseconds:
/// `level=info event=request request=<id> method=GET route=/{slug}/{title} status=200 ms=4`.
pub fn request_line(method: &'static str, route: &'static str, status: u16, millis: u64) -> Line {
    Line::info("request")
        .word(vocabulary::field::METHOD, method)
        .word("route", route)
        .count("status", u64::from(status))
        .count("ms", millis)
}

/// Is this the line of [`request_line`]?
pub fn is_request_line(line: &str) -> bool {
    line.starts_with("level=info event=request ")
}

#[cfg(test)]
mod tests;
