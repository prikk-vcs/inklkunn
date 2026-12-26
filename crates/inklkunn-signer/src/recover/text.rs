//! The text prikk prints for `doctor` and `unlock`, read into typed values (RFC 004 D-7; handoff 004 T5).
//!
//! Recovery removes locks of the storage engine and, once, a damaged commit, so what it reads must be exactly what it
//! thinks it is. Neither verb has a JSON form (prikk 0.55.0), so both readers are strict: an output of a shape they do
//! not know is an **error and nothing is concluded**.
//!
//! * `prikk doctor` prints `doctor repository: <path>`, many `name: value` lines, the diagnostics
//!   (`error|warning|info [CODE]: message`, each optionally followed by an indented `recommendation: …`) and, last,
//!   `issue summary: errors=E, warnings=W, info=I`. The diagnostics must add up to the summary.
//! * `prikk unlock` prints either `no locks currently held`, or for each lock an absolute path line followed by
//!   indented `kind:`, `recorded pid:` and `liveness:` lines, and then an advisory paragraph. **The liveness line is
//!   read and kept, and never used to decide that a lock is clear to take** (ledger PL-8: inside the sandbox's PID
//!   namespace it means nothing); a positive answer is used for what a plan promises (maintenance M31).

/// The code prikk gives to an object that nothing refers to (`verify` counts the same as `unreached objects`;
/// prikk 0.54 and later; ledger PL-12). A warning, not damage.
pub const UNREACHED_OBJECT_CODE: &str = "PRIKK-DOCTOR-UNREACHED-OBJECT";
/// The trust chain is damaged: no writer trusts it, and nothing repairs it by itself (prikk 0.63.0, format 10; M0-7).
pub const TRUST_CHAIN_BROKEN_CODE: &str = "PRIKK-TRUST-CHAIN-BROKEN";
/// A commit the repository acknowledged and the active WAL no longer holds soundly (RFC 166 row 4 of prikk).
pub const ACKNOWLEDGED_DAMAGE_CODE: &str = "PRIKK-DOCTOR-COMMIT-WITNESS-ACKNOWLEDGED-DAMAGE";
/// A commit the repository acknowledged and the active WAL no longer holds at all (RFC 166 row 5 of prikk).
pub const ACKNOWLEDGED_LOSS_CODE: &str = "PRIKK-DOCTOR-COMMIT-WITNESS-ACKNOWLEDGED-LOSS";
/// The finding prikk gives beside an acknowledged damage, or alone after a killed `seal`: stale ref metadata for an
/// empty WAL, "no repair is required" (measured on prikk 0.55.0). A warning up to 0.57.0, `info` from 0.58.0 (the id
/// is the same; ledger PK-46).
pub const ACTIVE_REF_METADATA_DEBRIS_CODE: &str = "PRIKK-DOCTOR-ACTIVE-REF-METADATA-DEBRIS";
/// The error prikk gives when a `seal` published its block and stopped before it drained the queue: "pointer and log
/// agree but matching active publication state remains", recommending `prikk seal --allow-no-audit` for the ref
/// (measured on prikk 0.55.0; handoff 004, P15).
pub const ACTIVE_CLEANUP_PENDING_CODE: &str = "PRIKK-VERIFY-REF-ACTIVE-CLEANUP-PENDING";
/// The error prikk gives when a ref's publication was begun and not finished: "authoritative pointer leads committed
/// ref log by one transition", recommending ``prikk ref complete <ref>`` (prikk 0.49.0 and later, RFC 165 R4; measured on
/// 0.55.0 for an interrupted `branch create`; handoff 005 K4). While it stands, every other publication refuses.
pub const POINTER_LEADS_LOG_CODE: &str = "PRIKK-VERIFY-REF-POINTER-LEADS-LOG";

/// The flag of prikk 0.59.0's `doctor` that removes a file or a directory left in `.prikk/refs/tmp` (ledger PK-51).
/// Recovery names it in a stop and never runs it.
pub const REMOVE_REF_CANDIDATES_FLAG: &str = "--remove-ref-candidates";

/// What prikk 0.59.0 says for a pointer that leads its log, before the ref's name: the `seal` first, then `ref
/// complete` (ledger PK-49).
const SEAL_FIRST_HEAD: &str = "run `prikk seal --allow-no-audit`: it finishes the publication and the queue, and needs a maintainer key adopted here; `prikk ref complete ";
/// The rest of that sentence, after the ref's name.
const SEAL_FIRST_TAIL: &str =
    "` would finish the publication alone, needs the same key, and leaves the `seal` still due";

/// What prikk 0.70.0 says for a pointer that leads its log (ledger PK-64): `ref complete` first, in the words of a
/// repository that has no maintainer key to sign with. The sentence names the ref twice: after [`LEAD_LOG_HEAD`] and
/// after [`LEAD_LOG_MIDDLE`], and the two names must be one. [`LEAD_LOG_TAIL`] follows the second.
const LEAD_LOG_HEAD: &str = "run `prikk ref complete ";
/// The words of prikk 0.70.0 between the first name of the ref and the second.
const LEAD_LOG_MIDDLE: &str = "` (it signs: it needs a maintainer key adopted here); a repository without one runs the cut `prikk bundle import --adopt` (or `prikk archive import --adopt`) again, with that bundle or archive or any `--with-ref-log` bundle that carries the record of the state ";
/// The words of prikk 0.70.0 after the second name of the ref.
const LEAD_LOG_TAIL: &str = "'s pointer leads the log by";
/// The clause every form of the recommendation ends with.
const DOCTOR_DOES_NOT_SIGN: &str = "; doctor does not sign or append";

/// The kinds of lock an acceptance leaves behind: `commit` takes the active session's lock and the object store's,
/// and `seal` a ref's lock and the ref pointer index's and ref log's. A lock of any other kind (the trust policy's,
/// the received index's, one this build has not seen) is not an acceptance's, and is evidence we do not have.
pub const ACCEPTANCE_LOCK_KINDS: [&str; 5] = [
    "active",
    "ref",
    "container:object-store",
    "container:ref-pointer-index",
    "container:ref-log",
];

/// How serious a diagnostic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// `error [CODE]`.
    Error,
    /// `warning [CODE]`.
    Warning,
    /// `info [CODE]`.
    Info,
}

/// One diagnostic of `doctor`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// How serious.
    pub severity: Severity,
    /// `PRIKK-DOCTOR-VERIFY-OK`, …
    pub code: String,
    /// prikk's message: **operator text**, which may name a path.
    pub message: String,
    /// The indented `recommendation:` lines that followed, joined by a space.
    pub recommendation: Option<String>,
}

impl Diagnostic {
    /// A **warning of exactly [`UNREACHED_OBJECT_CODE`] that names no repair** ("the bytes stay; no command removes
    /// them yet"): there is nothing to do and nothing to wait for, so recovery notes it and goes on. An error of that
    /// code, a differently coded warning, or one that names a repair is not this.
    pub fn is_unreached_note(&self) -> bool {
        self.severity == Severity::Warning
            && self.code == UNREACHED_OBJECT_CODE
            && self.named_flags().is_empty()
    }

    /// An error of one of the two codes that `--discard-damaged-commits` answers.
    pub fn is_acknowledged_damage(&self) -> bool {
        self.severity == Severity::Error
            && (self.code == ACKNOWLEDGED_DAMAGE_CODE || self.code == ACKNOWLEDGED_LOSS_CODE)
    }

    /// What a [`PUBLICATION_UNTRUSTED_CODE`] diagnostic names, as `(kind, id)` (`block`, `ref-state` or `ref-update`,
    /// and 64 lower-case hex characters): the message must be exactly `<kind> <id> has no trusted MAINTAINER
    /// signature` (prikk 0.55.0). `None` for any other code and for any other shape.
    pub fn publication_subject(&self) -> Option<(&str, &str)> {
        if self.code != PUBLICATION_UNTRUSTED_CODE {
            return None;
        }
        let (kind, id) = self
            .message
            .strip_suffix(" has no trusted MAINTAINER signature")?
            .split_once(' ')?;
        let hex = id.len() == 64 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        (hex && matches!(kind, "block" | "ref-state" | "ref-update")).then_some((kind, id))
    }

    /// The finding that asks for nothing: stale ref metadata, which the next commit replaces (it rides along with an
    /// acknowledged damage, or stands alone after a `seal` was killed). A `warning` up to prikk 0.57.0 and `info` from
    /// 0.58.0 (ledger PK-46, maintenance M52), and it is the same finding either way, so the plan's note and every
    /// decision read it alike on both. An error of that code is not this: nothing prikk has said makes it harmless.
    pub fn is_metadata_debris(&self) -> bool {
        matches!(self.severity, Severity::Warning | Severity::Info)
            && self.code == ACTIVE_REF_METADATA_DEBRIS_CODE
    }

    /// An error of exactly [`TRUST_CHAIN_BROKEN_CODE`].
    pub fn is_damaged_trust_chain(&self) -> bool {
        self.severity == Severity::Error && self.code == TRUST_CHAIN_BROKEN_CODE
    }

    /// The error of exactly [`ACTIVE_CLEANUP_PENDING_CODE`]: a publication whose cleanup a `seal` did not finish.
    pub fn is_cleanup_pending(&self) -> bool {
        self.severity == Severity::Error && self.code == ACTIVE_CLEANUP_PENDING_CODE
    }

    /// An error of exactly [`POINTER_LEADS_LOG_CODE`], whatever its wording: a publication of some ref (a view's
    /// creation, in this service) was begun and not finished (handoff 005 K19). Where [`Diagnostic::lead_ref`] asks for
    /// the wording recovery may *act* on, this is the wider question a key rotation asks: is there one at all?
    pub fn is_publication_lead(&self) -> bool {
        self.severity == Severity::Error && self.code == POINTER_LEADS_LOG_CODE
    }

    /// The ref of an error of exactly [`POINTER_LEADS_LOG_CODE`] whose recommendation is, word for word, one of the
    /// three forms prikk has used: the interrupted publication of that one ref. `None` for any other code, any other
    /// severity and any other wording. The three forms name the same state and nothing else:
    ///
    /// * prikk 0.55.0 to 0.58.0, and 0.69.0: ``run `prikk ref complete <ref>`; doctor does not sign or append``, the
    ///   message ending ``; run `prikk ref complete <ref>` ``;
    /// * prikk 0.59.0 (ledger PK-49): ``run `prikk seal --allow-no-audit`: it finishes the publication and the queue,
    ///   and needs a maintainer key adopted here; `prikk ref complete <ref>` would finish the publication alone, needs
    ///   the same key, and leaves the `seal` still due; doctor does not sign or append``, the message ending with the
    ///   same sentence without the last clause;
    /// * prikk 0.70.0 (ledger PK-64): ``run `prikk ref complete <ref>` (it signs: it needs a maintainer key adopted
    ///   here); a repository without one runs the cut `prikk bundle import --adopt` (or `prikk archive import
    ///   --adopt`) again, with that bundle or archive or any `--with-ref-log` bundle that carries the record of the
    ///   state <ref>'s pointer leads the log by; doctor does not sign or append``, the message ending with the same
    ///   sentence without the last clause. **The two names must be one ref.**
    ///
    /// Each is read whole: a sentence with any word changed, cut short or followed by more is not one of them.
    /// Reading the new words changes nothing recovery does: its plan stays `ref complete`, checked against prikk's own
    /// plan and the history, and then the cleanup (maintenance M61, M69, P70). The clause about `bundle import` is for
    /// a repository without a maintainer key, which a wiki of this service never is; recovery never runs it.
    pub fn lead_ref(&self) -> Option<&str> {
        if self.severity != Severity::Error || self.code != POINTER_LEADS_LOG_CODE {
            return None;
        }
        let sentence = self
            .recommendation
            .as_deref()?
            .strip_suffix(DOCTOR_DOES_NOT_SIGN)?;
        let ref_name = if let Some(rest) = sentence.strip_prefix(LEAD_LOG_HEAD) {
            if let Some(ref_name) = rest.strip_suffix('`') {
                ref_name
            } else {
                let (ref_name, after) = rest.split_at(rest.find('`')?);
                let again = after
                    .strip_prefix(LEAD_LOG_MIDDLE)?
                    .strip_suffix(LEAD_LOG_TAIL)?;
                (again == ref_name).then_some(ref_name)?
            }
        } else {
            sentence
                .strip_prefix(SEAL_FIRST_HEAD)?
                .strip_suffix(SEAL_FIRST_TAIL)?
        };
        self.message
            .ends_with(&format!("; {sentence}"))
            .then_some(())?;
        (!ref_name.is_empty()
            && ref_name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'-' | b'.')))
        .then_some(ref_name)
    }

    /// Does this error or warning name prikk's `doctor --remove-ref-candidates`: a file or a directory in
    /// `.prikk/refs/tmp` (prikk 0.59.0, ledger PK-51), which keeps `verify` and `doctor` failing and which nothing in
    /// prikk reads. The
    /// recommendation names the command and the finding's own code is the verification stage that failed, so the flag is
    /// the one thing read here; **it is read to be named and never to be run** (the command removes what is there, after
    /// saving its bytes to prikk's recovery log: a person reads its `--plan-only` first).
    pub fn names_ref_candidate_removal(&self) -> bool {
        self.severity != Severity::Info
            && self
                .named_flags()
                .iter()
                .any(|flag| flag == REMOVE_REF_CANDIDATES_FLAG)
    }

    /// The `--flags` this diagnostic's message and recommendation name (without `--plan-only`), in order, without
    /// repeats. Text for the plan; what may be *run* is decided by recovery, never by this.
    pub fn named_flags(&self) -> Vec<String> {
        let text = format!(
            "{} {}",
            self.message,
            self.recommendation.as_deref().unwrap_or("")
        );
        let mut out: Vec<String> = Vec::new();
        for tok in text.split(|c: char| {
            c.is_whitespace() || matches!(c, '`' | ',' | ';' | '(' | ')' | '\'' | '"')
        }) {
            let tok = tok.trim_end_matches('.');
            if tok.starts_with("--")
                && tok.len() > 2
                && tok != "--plan-only"
                && !out.iter().any(|t| t == tok)
            {
                out.push(tok.to_owned());
            }
        }
        out
    }
}

/// What `doctor` reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorReport {
    /// The error count prikk summarized.
    pub errors: u32,
    /// The warning count prikk summarized.
    pub warnings: u32,
    /// The information count prikk summarized.
    pub info: u32,
    /// The diagnostics, in prikk's order. They add up to the summary (or the report was not read).
    pub diagnostics: Vec<Diagnostic>,
}

/// The code `doctor` gives a block, ref state or ref update with no trusted signature (the same finding as
/// `verify`'s `publication-trust` line; after a retirement, ledger PK-34, one for each thing the retired key signed).
pub const PUBLICATION_UNTRUSTED_CODE: &str = "PRIKK-TRUST-PUBLICATION-UNTRUSTED";

impl DoctorReport {
    /// The same report without the [`PUBLICATION_UNTRUSTED_CODE`] diagnostics whose subject `excused` accepts (called
    /// with the kind and id each names), the counts recomputed, and how many were taken out. Only those: a
    /// diagnostic of that code that names anything else, or whose message is not of the known shape, stays (handoff
    /// 004, P13: a retirement's record accounts for exactly what it recorded).
    #[must_use]
    pub fn without_excused_publication_findings(
        &self,
        excused: impl Fn(&str, &str) -> bool,
    ) -> (DoctorReport, usize) {
        let kept: Vec<Diagnostic> = self
            .diagnostics
            .iter()
            .filter(|d| !d.publication_subject().is_some_and(|(k, i)| excused(k, i)))
            .cloned()
            .collect();
        let count = |s: Severity| {
            u32::try_from(kept.iter().filter(|d| d.severity == s).count()).unwrap_or(u32::MAX)
        };
        let removed = self.diagnostics.len() - kept.len();
        (
            DoctorReport {
                errors: count(Severity::Error),
                warnings: count(Severity::Warning),
                info: count(Severity::Info),
                diagnostics: kept,
            },
            removed,
        )
    }

    /// How many diagnostics are [`Diagnostic::is_unreached_note`]s.
    pub fn unreached_notes(&self) -> u32 {
        let n = self
            .diagnostics
            .iter()
            .filter(|d| d.is_unreached_note())
            .count();
        u32::try_from(n).unwrap_or(u32::MAX)
    }

    /// Nothing but information and unreached-object notes: recovery may go on (the notes are recorded and do not
    /// block, ledger PL-12).
    pub fn is_clean_for_recovery(&self) -> bool {
        self.diagnostics
            .iter()
            .all(|d| d.severity == Severity::Info || d.is_unreached_note())
    }

    /// Whether `doctor` names an acknowledged commit that the WAL no longer holds soundly.
    pub fn has_acknowledged_damage(&self) -> bool {
        self.diagnostics
            .iter()
            .any(Diagnostic::is_acknowledged_damage)
    }

    /// The errors and warnings a step that asks for "exactly this one finding" counts: not information, not an
    /// unreached-object note and **not the metadata debris**, which is nobody's business (ledger PK-46; maintenance
    /// M16, M23). The same rule as [`DoctorReport::others`], which also leaves out an acknowledged damage; here that
    /// damage stays, since a step must not go on over it.
    fn named(&self) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics.iter().filter(|d| {
            d.severity != Severity::Info && !d.is_unreached_note() && !d.is_metadata_debris()
        })
    }

    /// `doctor` names **exactly** one thing, the error [`ACTIVE_CLEANUP_PENDING_CODE`]: beside it there is only
    /// information, unreached-object notes (which do not block) and the metadata debris warning (which is never in
    /// the way). Any other error or warning, a second one of this code, or a warning of the same code, is not this.
    pub fn is_only_cleanup_pending(&self) -> bool {
        let mut named = self.named();
        matches!((named.next(), named.next()), (Some(d), None) if d.is_cleanup_pending())
    }

    /// `doctor` names **exactly** one thing, an interrupted publication of one ref ([`Diagnostic::lead_ref`]), and
    /// returns that ref: beside it there is only information, unreached-object notes and the metadata debris warning.
    /// Any other error or warning, a second lead, or a lead whose wording is not prikk's, is not this.
    pub fn only_ref_lead(&self) -> Option<&str> {
        let mut named = self.named();
        match (named.next(), named.next()) {
            (Some(d), None) => d.lead_ref(),
            _ => None,
        }
    }

    /// The diagnostics that stand in the way of every automatic step: errors and warnings that are not an unreached
    /// note, not an acknowledged damage (which `--discard-damaged-commits` answers) and **not the metadata debris**,
    /// whether it rides along with a damage or stands alone: prikk says it is harmless and that the next commit replaces
    /// the stale metadata (ledger PK-46, maintenance M16).
    pub fn others(&self) -> Vec<&Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.severity != Severity::Info)
            .filter(|d| {
                !d.is_unreached_note() && !d.is_acknowledged_damage() && !d.is_metadata_debris()
            })
            .collect()
    }
}

fn unreadable(what: &str) -> String {
    format!("unreadable `doctor`/`unlock` output: {what}")
}

/// The severity word of a line shaped `<word> [PRIKK-<CODE>]: <message>` when the word is none of the three this
/// reader knows (`error`, `warning`, `info`); `None` for those and for every line of another shape.
///
/// A severity is **one word of letters**. The verification part of `doctor`'s text prints lines of the same shape
/// under the *name of what it checked*, which is hyphenated (`ref-publication [PRIKK-VERIFY-…]: …`,
/// `publication-trust [PRIKK-TRUST-…]: …`, `signature-envelope [PRIKK-…]: …`; measured on prikk 0.55.0, 0.57.0 and
/// 0.58.0): those are not findings of the summary's three counts and stay skipped, as before.
fn unknown_severity(line: &str) -> Option<&str> {
    let (word, rest) = line.split_once(" [PRIKK-")?;
    let (code, _message) = rest.split_once("]: ")?;
    let word_ok = !word.is_empty() && word.bytes().all(|b| b.is_ascii_alphabetic());
    let code_ok = !code.is_empty()
        && code
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-');
    (word_ok && code_ok && !matches!(word, "error" | "warning" | "info")).then_some(word)
}

/// Read the stdout of `prikk doctor` (no repair flag).
pub fn parse_doctor_output(stdout: &str) -> Result<DoctorReport, String> {
    let mut lines = stdout.lines().filter(|l| !l.trim().is_empty());
    match lines.next() {
        Some(first) if first.starts_with("doctor repository: ") => {}
        _ => return Err(unreadable("the first line is not `doctor repository: …`")),
    }
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let mut summary: Option<(u32, u32, u32)> = None;
    for line in lines {
        if let Some(rec) = line.trim_start().strip_prefix("recommendation:") {
            if !line.starts_with(' ') {
                continue;
            }
            match diagnostics.last_mut() {
                Some(d) => {
                    let text = rec.trim();
                    d.recommendation = Some(match d.recommendation.take() {
                        Some(prev) => format!("{prev} {text}"),
                        None => text.to_owned(),
                    });
                }
                None => return Err(unreadable("a recommendation with no diagnostic")),
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("issue summary: ") {
            let (mut e, mut w, mut i) = (None, None, None);
            for part in rest.split(", ") {
                let (k, v) = part
                    .split_once('=')
                    .ok_or_else(|| unreadable("the issue summary has a part without `=`"))?;
                let v: u32 = v
                    .trim()
                    .parse()
                    .map_err(|_| unreadable("a count in the issue summary is not a number"))?;
                match k {
                    "errors" => e = Some(v),
                    "warnings" => w = Some(v),
                    "info" => i = Some(v),
                    _ => return Err(unreadable("the issue summary names something else")),
                }
            }
            summary = Some((
                e.ok_or_else(|| unreadable("no errors count"))?,
                w.ok_or_else(|| unreadable("no warnings count"))?,
                i.ok_or_else(|| unreadable("no info count"))?,
            ));
            continue;
        }
        // A finding of a severity this reader does not know is never skipped: the counts it reads would be short of
        // what prikk found (M58). The shape is `<word> [PRIKK-…]: …`; any other line is not a finding.
        if let Some(word) = unknown_severity(line) {
            return Err(unreadable(&format!(
                "a finding has the severity `{}`, which is not error, warning or info",
                word.chars().take(32).collect::<String>()
            )));
        }
        for (prefix, severity) in [
            ("error [", Severity::Error),
            ("warning [", Severity::Warning),
            ("info [", Severity::Info),
        ] {
            if let Some(rest) = line.strip_prefix(prefix) {
                let (code, message) = rest
                    .split_once("]: ")
                    .ok_or_else(|| unreadable("a diagnostic has no `]: `"))?;
                diagnostics.push(Diagnostic {
                    severity,
                    code: code.to_owned(),
                    message: message.trim().to_owned(),
                    recommendation: None,
                });
                break;
            }
        }
    }
    let (errors, warnings, info) = summary.ok_or_else(|| unreadable("no issue summary"))?;
    let count = |s: Severity| {
        u32::try_from(diagnostics.iter().filter(|d| d.severity == s).count()).unwrap_or(u32::MAX)
    };
    if (
        count(Severity::Error),
        count(Severity::Warning),
        count(Severity::Info),
    ) != (errors, warnings, info)
    {
        return Err(unreadable(
            "the diagnostics do not add up to the issue summary",
        ));
    }
    Ok(DoctorReport {
        errors,
        warnings,
        info,
        diagnostics,
    })
}

/// One lock `unlock` lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldLock {
    /// The lock file's absolute path, as prikk prints it.
    pub path: String,
    /// `active`, `container:object-store`, …
    pub kind: String,
    /// The process id the lock file records.
    pub recorded_pid: u32,
    /// prikk's own words about whether that process is running: kept for the record, **never used to decide that a
    /// lock is clear to take** (ledger PL-8).
    pub liveness: String,
}

/// Read the stdout of `prikk unlock` (the listing; it clears nothing).
pub fn parse_unlock_output(stdout: &str) -> Result<Vec<HeldLock>, String> {
    let mut out: Vec<HeldLock> = Vec::new();
    let mut lines = stdout.lines().peekable();
    let mut saw_anything = false;
    while let Some(line) = lines.next() {
        if line.trim().is_empty() {
            continue;
        }
        saw_anything = true;
        if line.trim() == "no locks currently held" {
            if !out.is_empty() {
                return Err(unreadable("locks and `no locks currently held` together"));
            }
            continue;
        }
        if line.starts_with("liveness is advisory only") {
            // The advisory paragraph closes the listing; nothing may follow it but blank lines.
            if lines.any(|l| !l.trim().is_empty()) {
                return Err(unreadable("text after the advisory paragraph"));
            }
            break;
        }
        if !line.starts_with('/') || line.contains(' ') || line.bytes().any(|b| b < 0x20) {
            return Err(unreadable(
                "a line that is neither a lock path nor the known text",
            ));
        }
        let mut field = |name: &str| -> Result<String, String> {
            let mut next = lines
                .next()
                .ok_or_else(|| unreadable("a lock without its detail lines"))?;
            // prikk 0.57.0 prints the holder's start time between the pid and the liveness line, when the lock records
            // one (0.55.0 and 0.56.0 print no such line, and a lock they wrote records none). It is read only so that
            // it is not a line of an unknown shape; nothing is concluded from it (ledger PL-8).
            if name == "liveness"
                && next
                    .strip_prefix("  recorded start: ")
                    .is_some_and(|v| !v.trim().is_empty())
            {
                next = lines
                    .next()
                    .ok_or_else(|| unreadable("a lock without its detail lines"))?;
            }
            next.strip_prefix("  ")
                .and_then(|l| l.strip_prefix(name))
                .and_then(|l| l.strip_prefix(": "))
                .map(|v| v.trim().to_owned())
                .ok_or_else(|| {
                    unreadable("a lock's detail lines are not kind, recorded pid, liveness")
                })
        };
        let kind = field("kind")?;
        let pid = field("recorded pid")?;
        let liveness = field("liveness")?;
        out.push(HeldLock {
            path: line.to_owned(),
            kind,
            recorded_pid: pid
                .parse()
                .map_err(|_| unreadable("a recorded pid is not a number"))?,
            liveness,
        });
    }
    if !saw_anything {
        return Err(unreadable("empty unlock output"));
    }
    Ok(out)
}

/// What ``prikk ref complete <ref> --plan-only`` said it would write (prikk 0.55.0), read strictly: the signer binds the
/// step to a recorded view creation by these fields, so a text of any other shape is an error and nothing is
/// concluded from it. `kind` is kept as prikk prints it (`Branch`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionPlan {
    /// The ref it would complete.
    pub ref_name: String,
    /// The leading RefState (64 hex characters).
    pub leading_ref_state: String,
    /// The target block (64 hex characters).
    pub target: String,
    /// The kind of the ref, as printed.
    pub kind: String,
    /// The ref log's tip for this ref; `None` for a first publication.
    pub log_tip: Option<String>,
    /// The sequence number of the record it would append.
    pub sequence: u64,
    /// Bytes of a partial tail its write would remove first.
    pub partial_tail_bytes: u64,
}

fn is_id(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The first prikk whose ``ref complete <ref> --plan-only`` prints a ninth line, *the real run needs: the maintainer seed
/// at `<path>` (…), which signs as `<key id>`* (prikk 0.60.0, RFC 172 §2; ledger PK-54 (a)). A plan of an older prikk with
/// that line is not a text any of them prints, and is refused like any other line that is not prikk's.
pub const SEED_LINE_FROM: (u64, u64, u64) = (0, 60, 0);

/// The words of the ninth line before the seed's path.
const SEED_LINE_BEFORE_PATH: &str = "the real run needs: the maintainer seed at ";
/// The words of the ninth line between the seed's path and the key id, when prikk found the seed: **measured** on prikk
/// 0.60.0. (When it did not, prikk says `(not found)` there; the signer put the seed in prikk's reach, so a plan that
/// cannot find it is not read.)
const SEED_LINE_AFTER_PATH: &str =
    " (found; a plan does not read it, and the real run refuses if it cannot), which signs as ";

/// Does `line` read, whole, as prikk 0.60.0's ninth line for a plan whose completing key is `key_id`? **The path is not
/// read** (the signer knows where its seed is; nothing is concluded from what prikk prints of it): it must only be there,
/// on this one line, with no control character.
fn is_seed_line(line: &str, key_id: &str) -> bool {
    let Some(rest) = line.strip_prefix(SEED_LINE_BEFORE_PATH) else {
        return false;
    };
    let Some(path) = rest
        .strip_suffix(key_id)
        .and_then(|r| r.strip_suffix(SEED_LINE_AFTER_PATH))
    else {
        return false;
    };
    !key_id.is_empty() && !path.is_empty() && !path.chars().any(char::is_control)
}

/// Read the stdout of ``prikk ref complete <ref> --plan-only``: eight lines, in prikk's order, and nothing else, **except
/// that from prikk 0.60.0 on** (`prikk`, the running prikk's version; an unknown one is never read as that one) **one
/// ninth line** is read and dropped: the seed line of [`SEED_LINE_FROM`]. Anything else after the eighth line is refused,
/// as is that line before 0.60.0, or twice, or for another key than the one the plan names.
pub fn parse_completion_plan(
    stdout: &str,
    prikk: Option<(u64, u64, u64)>,
) -> Result<CompletionPlan, String> {
    let bad = |what: &str| format!("unreadable `ref complete --plan-only` output: {what}");
    let mut lines = stdout.lines().filter(|l| !l.trim().is_empty());
    let mut field = |name: &str| -> Result<String, String> {
        lines
            .next()
            .and_then(|l| l.strip_prefix(name))
            .and_then(|l| l.strip_prefix(": "))
            .map(|v| v.trim().to_owned())
            .ok_or_else(|| bad(&format!("expected the line `{name}: …`")))
    };
    let ref_name = field("ref")?;
    let leading = field("leading RefState")?;
    let _original_signer = field("original signer")?;
    let target_line = field("target")?;
    let log_tip = field("log tip")?;
    let sequence = field("sequence")?;
    let completing_key = field("completing key")?;
    let tail = field("partial tail to remove")?;
    if let Some(ninth) = lines.next() {
        let reads_it = prikk.is_some_and(|v| v >= SEED_LINE_FROM);
        if !reads_it || !is_seed_line(ninth, &completing_key) || lines.next().is_some() {
            return Err(bad("text after the last line"));
        }
    }
    let (target, kind) = target_line
        .split_once(" (")
        .and_then(|(t, k)| k.strip_suffix(')').map(|k| (t, k)))
        .ok_or_else(|| bad("the target is not `<block id> (<kind>)`"))?;
    if !is_id(&leading) || !is_id(target) {
        return Err(bad("an id is not 64 lower-case hex characters"));
    }
    let log_tip = if log_tip.starts_with("(none") {
        None
    } else if is_id(&log_tip) {
        Some(log_tip)
    } else {
        return Err(bad("the log tip is neither `(none …)` nor an id"));
    };
    let partial_tail_bytes = tail
        .strip_suffix(" byte(s)")
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| bad("the partial tail is not `<n> byte(s)`"))?;
    Ok(CompletionPlan {
        ref_name,
        leading_ref_state: leading,
        target: target.to_owned(),
        kind: kind.to_owned(),
        log_tip,
        sequence: sequence
            .parse()
            .map_err(|_| bad("the sequence is not a number"))?,
        partial_tail_bytes,
    })
}

/// What `doctor --discard-damaged-commits` said it did, as far as it could be read. Every field is a courtesy for
/// the record: none of them decides anything.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Discarded {
    /// The patch id of the acknowledged commit that was removed, when prikk named it.
    pub patch_id: Option<String>,
    /// The id of the recovery run prikk saved the removed bytes under (`doctor --recovery-list` shows it), when named.
    pub recovery_run: Option<String>,
    /// prikk said the content may still be in the worktree.
    pub worktree_may_hold_content: bool,
}

/// Read what `doctor --discard-damaged-commits` printed. `None` unless it said `damaged commit discarded`, which is
/// the only line that means it happened.
pub fn parse_discard_output(stdout: &str) -> Option<Discarded> {
    if !stdout
        .lines()
        .any(|l| l.trim() == "damaged commit discarded")
    {
        return None;
    }
    let mut out = Discarded::default();
    for line in stdout.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("acknowledged commit at sequence ")
            && let Some((_, patch)) = rest.split_once("(patch ")
        {
            let id = patch.trim_end_matches(')').trim();
            if id.bytes().all(|b| b.is_ascii_hexdigit()) && !id.is_empty() {
                out.patch_id = Some(id.to_owned());
            }
        }
        if let Some((_, run)) = line.split_once("recovery/log, run ") {
            let id = run.split_whitespace().next().unwrap_or("");
            if id.bytes().all(|b| b.is_ascii_hexdigit()) && !id.is_empty() {
                out.recovery_run = Some(id.to_owned());
            }
        }
        if line == "this content may still be in your working tree" {
            out.worktree_may_hold_content = true;
        }
    }
    Some(out)
}

/// What ``prikk uncommit <patch> --plan-only`` said it would do (prikk 0.57.0, ledger PK-43), read strictly: it is shown
/// to the person who decides, and the step is bound to the patch it names. The first line is `commit <patch id>
/// (sequence <n> on <ref>)` and the last, `plan only -- nothing written`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UncommitPlan {
    /// The patch (64 lower-case hex characters).
    pub patch_id: String,
    /// The ref the queue targets.
    pub target: String,
    /// The lines between the first and the last, as prikk printed them: control characters replaced, each cut at
    /// [`PLAN_LINE_CHARS`], at most [`PLAN_LINES`] of them. **Operator text**: they hold the commit's message and the
    /// paths it changes.
    pub lines: Vec<String>,
}

/// The longest line of an [`UncommitPlan`] kept, in characters.
pub const PLAN_LINE_CHARS: usize = 200;
/// The most lines of an [`UncommitPlan`] kept.
pub const PLAN_LINES: usize = 40;

/// `error: unknown command: uncommit` on exit 2: a prikk before 0.57.0, which has no such verb. Leading notices prikk
/// prints before what it has to say ([`inklkunn_prikk::without_leading_notices`]) are not part of it.
pub fn uncommit_is_unknown(exit_code: Option<i32>, stderr: &str) -> bool {
    exit_code == Some(2)
        && inklkunn_prikk::without_leading_notices(stderr.trim()).trim()
            == "error: unknown command: uncommit"
}

/// Read the stdout of ``prikk uncommit <patch_id> --plan-only``.
pub fn parse_uncommit_plan(stdout: &str, patch_id: &str) -> Result<UncommitPlan, String> {
    let bad = |what: &str| format!("unreadable `uncommit --plan-only` output: {what}");
    let mut lines = stdout.lines().filter(|l| !l.trim().is_empty());
    let first = lines.next().ok_or_else(|| bad("empty"))?;
    let (id, rest) = first
        .strip_prefix("commit ")
        .and_then(|l| l.split_once(" (sequence "))
        .ok_or_else(|| bad("the first line is not `commit <id> (sequence <n> on <ref>)`"))?;
    let (sequence, target) = rest
        .strip_suffix(')')
        .and_then(|r| r.split_once(" on "))
        .ok_or_else(|| bad("the first line is not `commit <id> (sequence <n> on <ref>)`"))?;
    if !is_id(id) || id != patch_id {
        return Err(bad("the plan is not for the patch that was asked about"));
    }
    if sequence.is_empty() || !sequence.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad("the sequence is not a number"));
    }
    if target.is_empty() || target.len() > 255 || target.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(bad("the ref is not a ref name"));
    }
    let mut kept: Vec<String> = Vec::new();
    let mut last = None;
    for line in lines {
        if let Some(prev) = last.replace(line)
            && kept.len() < PLAN_LINES
        {
            kept.push(clean_line(prev));
        }
    }
    if last != Some("plan only -- nothing written") {
        return Err(bad("the last line is not `plan only -- nothing written`"));
    }
    Ok(UncommitPlan {
        patch_id: id.to_owned(),
        target: target.to_owned(),
        lines: kept,
    })
}

/// Is `c` a bidirectional control or a format character that changes how text reads without being seen (U+202A -
/// U+202E, U+2066 - U+2069, U+200E, U+200F and the Arabic letter mark U+061C)? **The one definition**: the knowledge
/// files refuse these in every text they hold (handoff 005 corrections K14, K23), and a line of prikk's text that is
/// shown to a person has them replaced (maintenance M7), so neither can make a line read as another.
///
/// **This set is narrower than Unicode's format category (Cf), on purpose.** What a knowledge file refuses must not
/// include the zero-width non-joiner and joiner (U+200C, U+200D), which Persian and Indic text and emoji sequences
/// need, nor the soft hyphen, the Arabic number signs or the tag characters: refusing them would refuse legitimate
/// knowledge text (review of 2026-11-17, ruling 1). `inklkunn_prikk::sandbox::is_format_character` is the whole of Cf;
/// it is used where text is only *shown* or compared with a secret, and drops those characters for display, refusing
/// nothing.
pub fn is_direction_or_format(c: char) -> bool {
    matches!(
        c,
        '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{061c}'
    )
}

/// A line of prikk's text for a person: control characters, the line separators U+2028 and U+2029 (as every other text
/// shown as one line treats them, [`inklkunn_store::record::is_line_or_control`]) and direction characters become `?`
/// (the commit's message and paths are somebody's text), and it is cut at [`PLAN_LINE_CHARS`].
fn clean_line(line: &str) -> String {
    let mut out: String = line
        .chars()
        .map(|c| {
            if inklkunn_store::record::is_line_or_control(c) || is_direction_or_format(c) {
                '?'
            } else {
                c
            }
        })
        .take(PLAN_LINE_CHARS)
        .collect();
    if line.chars().count() > PLAN_LINE_CHARS {
        out.push('…');
    }
    out
}

/// The recovery run that ``prikk uncommit <patch>`` saved the commit under, from its closing line ``commit taken back;
/// undo with `prikk doctor --recovery-restore <run>` (...)``, when that line is there exactly once.
pub fn parse_uncommit_done(stdout: &str) -> Option<String> {
    const HEAD: &str = "commit taken back; undo with `prikk doctor --recovery-restore ";
    let mut runs = stdout.lines().filter_map(|l| l.strip_prefix(HEAD));
    let run = runs.next()?.split('`').next()?;
    if runs.next().is_some() {
        return None;
    }
    (!run.is_empty() && run.len() <= 64 && run.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| run.to_owned())
}

#[cfg(test)]
mod tests;
