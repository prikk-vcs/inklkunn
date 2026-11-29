//! The repository layout (external design CT-02; RFC 001 D-5): a Portable Wiki Bundle. `wiki-bundle.yaml`,
//! `pages/`, `attachments/` with `<name>.meta.yaml` sidecars, `knowledge/` and `governance/` (reserved;
//! schemas by RFCs 005 and 006), `.prikkignore` for service-local paths. Nothing of inklkunn's inside
//! `.prikk/`. Every value that came from a person is quoted or escaped for the file it enters.

use std::path::Path;

use inklkunn_store::WikiRecord;
use inklkunn_store::record::uuid_v7;

/// The manifest file name.
pub const MANIFEST: &str = "wiki-bundle.yaml";
/// The directories a bundle has.
pub const DIRECTORIES: &[&str] = &["pages", "attachments", "knowledge", "governance"];
/// The keep-file that makes an empty directory exist in a repository of files.
pub const KEEP: &str = ".keep";
/// prikk's ignore file: literal path prefixes, one per line.
pub const PRIKKIGNORE: &str = ".prikkignore";
/// The file the manifest's `checksums` names (wiki-commons: "path of a file of `<sha256>  <path>` lines"), beside
/// the manifest, under wiki-commons' conventional name (chapter 10). **An export names it in the manifest, and a reader reads
/// whatever the manifest names, never this name** (0.3.0's exports named it `SHA256SUMS`).
pub const CHECKSUMS: &str = "sha256sums.txt";
/// The first page of every wiki.
pub const HELP_PAGE: &str = "pages/Help.md";
/// The name of the extension that gives `knowledge/` its meaning (RFC 005 part 2 D-12), as the manifest's
/// `extensions_used` declares it.
pub const KNOWLEDGE_EXTENSION: &str = "inklkunn-knowledge";
/// The version of [`KNOWLEDGE_EXTENSION`] this build writes and reads.
pub const KNOWLEDGE_EXTENSION_VERSION: &str = "1";
/// Where the extension's own data lives in a bundle, beside `knowledge/` and never under `discussions/`: wiki-commons'
/// `discussions/` is one file per **page** with portable Markdown bodies (XFER-10), and a claim's thread is neither
/// (RFC 005 part 2 D-11, the clarification of 2026-11-14).
pub const KNOWLEDGE_EXTENSION_DIR: &str = "extensions/inklkunn-knowledge";
/// The directory of the extension's claim threads, one JSON Lines file per claim: `<claim id>.jsonl`.
pub const KNOWLEDGE_THREADS_DIR: &str = "extensions/inklkunn-knowledge/threads";
/// The extension's record of how the alternative views came to be, one JSON line per view.
pub const KNOWLEDGE_VIEWS_FILE: &str = "extensions/inklkunn-knowledge/views.jsonl";
/// The worktree prefix reserved for files the service may keep beside the content and that must never
/// enter history. Nothing lives there yet (the scratch directory is a sibling of the repository, not
/// inside it); the reservation is made now so no page can ever take the name.
pub const SERVICE_PREFIX: &str = ".inklkunn/";

/// What a manifest says about the bundle's contents and provenance, beyond what the wiki record gives it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ManifestFacts {
    /// `None` for the counts at creation (one page, nothing else), which the manifest says so about; an export
    /// gives the real ones.
    pub exported: Option<ExportFacts>,
}

/// The facts an export writes into its manifest.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportFacts {
    /// Pages in the bundle.
    pub pages: usize,
    /// Attachments in the bundle.
    pub attachments: usize,
    /// Unix seconds of the export.
    pub exported_at: i64,
    /// The block the files are as of.
    pub tip: String,
    /// The wiki's interwiki map (prefix and target), in the order given; empty when it has none.
    pub interwiki: Vec<(String, String)>,
    /// Changes in the history to paths that are not pages of the tip (a page since removed or renamed), which
    /// no `history/<page id>.jsonl` holds.
    pub unattributed_changes: usize,
    /// Pages whose history file was not written: the file's name would be longer than a file system's name may be, or two
    /// pages that were never at one time both there held one path. A page whose id cannot name a file, or that shares its id,
    /// is named by its path and is not counted here (the I-T2 review's V-11).
    pub histories_not_written: usize,
    /// The bundle carries the knowledge layer's data (a claim or source file, a claim's thread or a view's record), so the
    /// manifest declares [`KNOWLEDGE_EXTENSION`] in `extensions_used`.
    pub knowledge_extension: bool,
    /// The export was given the service's records (claim threads and view-creation records, possibly none). `false`: it
    /// was not, and the manifest says in `fidelity.dropped` that they are not in it.
    pub records_read: bool,
    /// Entries (history lines, thread comments) of the bundle with a part hidden by moderation, omitted and marked
    /// `suppressed` (RFC 006 D-13). Above zero, the manifest declares it ([`manifest_with`]); zero writes nothing of it, so a
    /// bundle with nothing hidden is the manifest it always was.
    pub suppressed_entries: usize,
    /// How many attachments (and sidecars) of the tip that moderation hides the bundle **leaves out**, by the reason category each was hidden
    /// for (RFC 011 D-6; `inklkunn.tombstones.files`), in the order of the reasons' words. **Counts, never a path** (the 0.6.0 build's N-4): an
    /// export is made to be carried to another wiki, and **a hidden file's name is the moderate rung's alone**. They count in
    /// [`ExportFacts::suppressed_entries`] too.
    pub suppressed_files_by_reason: Vec<(String, usize)>,
    /// How many attachments the bundle **leaves out because the index cannot say whose they are**, so that they cannot be told from a file
    /// moderation hides (`inklkunn.files_withheld`): a count, never a path, and written only when it is above zero.
    pub withheld_files: usize,
    /// History records whose text is **withheld** because no index can attribute it (`inklkunn.withheld`): the manifest counts them
    /// (`inklkunn.revisions_withheld`), always, zero included.
    pub revisions_withheld: usize,
    /// The history files whose records pass a block whose effect on the files is not listed (`inklkunn.after_untraced`), as paths
    /// of the bundle: the manifest lists them (`inklkunn.histories_after_untraced`), always, an empty list included.
    pub histories_after_untraced: Vec<String>,
}

/// `text` as portable Markdown that shows exactly that text and nothing else (RFC 005 part 2 D-11, amended): a fenced
/// code block with the info string `text`, fenced with one more backtick than the longest run of backticks in the text
/// (and never fewer than three), so no line of the text can close it. Line endings are normalised to LF first (a lone
/// `\r` is a line ending to CommonMark); nothing else is changed. Every CommonMark and GFM reader then shows the text as
/// it was typed (`white-space: pre-wrap`) and renders no construct inside it: a link, an image, HTML, an autolink, a
/// list, a table, a math span or an entity stays letters, whatever the reader's extensions. The text is the block's
/// content less the one line feed that ends its last line, so a text that ends in a line feed shows a blank line more
/// (the service stores a comment trimmed, and never writes such a text). **One character is carried as another:** U+0000
/// is written as U+FFFD, which is what every CommonMark reader makes of it (K64); the service refuses a comment that
/// holds one, so a thread of this wiki has none.
pub fn markdown_text(text: &str) -> String {
    let body = text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\0', "\u{FFFD}");
    let (mut longest, mut run) = (0, 0);
    for c in body.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let fence = "`".repeat((longest + 1).max(3));
    format!("{fence}text\n{body}\n{fence}")
}

/// The bundle manifest for a new wiki (wiki-commons chapter 10). `pages_prefix` is `pages`; fidelity is
/// level 3 with nothing degraded, since nothing was converted. The `contents` counts are those at creation
/// and say so; an export rewrites them ([`manifest_with`]).
pub fn manifest(record: &WikiRecord, inklkunn_version: &str) -> String {
    manifest_with(record, inklkunn_version, &ManifestFacts::default())
}

/// The manifest with an export's facts: the real counts, when and as of which block, the interwiki map and the
/// name of the file of checksums ([`CHECKSUMS`]). Without them, the creation manifest.
pub fn manifest_with(record: &WikiRecord, inklkunn_version: &str, facts: &ManifestFacts) -> String {
    let lang = record.languages.first().map_or("en", String::as_str);
    let langs = record
        .languages
        .iter()
        .map(|l| yaml_quote(l))
        .collect::<Vec<_>>()
        .join(", ");
    let mut lines = vec![
        "format: portable-wiki-bundle".to_owned(),
        "version: '0.4'".to_owned(),
        "generator:".to_owned(),
        "  name: inklkunn".to_owned(),
        format!("  version: {}", yaml_quote(inklkunn_version)),
        "source:".to_owned(),
        format!("  name: {}", yaml_quote(record.display_name.as_str())),
        "  engine: inklkunn".to_owned(),
        format!("lang: {}", yaml_quote(lang)),
        format!("languages: [{langs}]"),
        format!("license: {}", yaml_quote(&record.default_license)),
        format!("visibility_default: {}", record.visibility.as_str()),
        "markup:".to_owned(),
        "  profile: portable-wiki-markdown/2".to_owned(),
        "  link_label_order: target-first".to_owned(),
        "  hierarchy_separator: /".to_owned(),
        "  heading_anchor_algorithm: github".to_owned(),
        "  pages_prefix: pages".to_owned(),
        "  directives: [toc, children]".to_owned(),
        "  html_subset: []".to_owned(),
        "contents:".to_owned(),
    ];
    match &facts.exported {
        None => {
            lines.push("  # Counts at creation; the export rewrites them.".to_owned());
            lines.push("  pages: 1".to_owned());
            lines.push("  attachments: 0".to_owned());
            lines.push("  history: true".to_owned());
            lines.push("  discussions: false".to_owned());
            lines.push("  users: false".to_owned());
            lines.push("  structured: false".to_owned());
        }
        Some(e) => {
            lines.push(format!("  pages: {}", e.pages));
            lines.push(format!("  attachments: {}", e.attachments));
            lines.push("  history: true".to_owned());
            lines.push("  discussions: false".to_owned());
            lines.push("  users: true".to_owned());
            lines.push("  structured: false".to_owned());
        }
    }
    let unread = facts.exported.as_ref().is_some_and(|e| !e.records_read);
    let suppressed = facts.exported.as_ref().map_or(0, |e| e.suppressed_entries);
    // What the bundle leaves out, as wiki-commons' `fidelity.dropped` says it (a construct, how many, and how).
    let mut dropped: Vec<String> = Vec::new();
    if unread {
        // An export that was not given the service's records says so, rather than look complete.
        dropped.push(format!(
            "{{construct: {}, how: {}}}",
            yaml_str("claim threads and view-creation records"),
            yaml_str(
                "this export was not given the service's records, so they are not in the bundle"
            ),
        ));
    }
    if suppressed > 0 {
        dropped.push(format!(
            "{{construct: {}, count: {suppressed}, how: {}}}",
            yaml_str("content, summaries and authors hidden by moderation"),
            yaml_str(
                "left out; each entry that had a part hidden is marked `suppressed` with its `reasons`, and none carries what was hidden"
            ),
        ));
    }
    lines.extend([
        "fidelity:".to_owned(),
        "  level: 3".to_owned(),
        "  degraded: []".to_owned(),
        if dropped.is_empty() {
            "  dropped: []".to_owned()
        } else {
            format!("  dropped: [{}]", dropped.join(", "))
        },
        "  note: native; nothing was converted".to_owned(),
    ]);
    if facts
        .exported
        .as_ref()
        .is_some_and(|e| e.knowledge_extension)
    {
        // wiki-commons XFER-1: the extensions the bundle uses. `knowledge/` is readable YAML beside readable pages
        // without it; the extension's own directory holds what is not a file of the repository.
        lines.extend([
            "extensions_used:".to_owned(),
            format!("  - name: {KNOWLEDGE_EXTENSION}"),
            format!("    version: {}", yaml_str(KNOWLEDGE_EXTENSION_VERSION)),
            format!("    directory: {KNOWLEDGE_EXTENSION_DIR}"),
        ]);
    }
    if let Some(e) = &facts.exported {
        // wiki-commons' own key, an RFC 3339 date-time (S3).
        lines.push(format!(
            "exported_at: {}",
            yaml_quote(&inklkunn_store::record::rfc3339(e.exported_at))
        ));
        if e.interwiki.is_empty() {
            lines.push("interwiki: {}".to_owned());
        } else {
            lines.push("interwiki:".to_owned());
            for (prefix, target) in &e.interwiki {
                lines.push(format!("  {}: {}", yaml_str(prefix), yaml_str(target)));
            }
        }
        lines.push(format!("checksums: {CHECKSUMS}"));
    }
    lines.extend([
        "inklkunn:".to_owned(),
        format!("  default_view: {}", yaml_quote(&record.default_view)),
        format!(
            "  policy_bootstrap: {}",
            yaml_quote(&record.policy_bootstrap)
        ),
    ]);
    // inklkunn's own facts of an export live under its own key, not under a top-level one in the schema's namespace.
    if let Some(e) = &facts.exported {
        lines.push(format!("  as_of_block: {}", yaml_str(&e.tip)));
        lines.push(format!(
            "  history_changes_without_a_page: {}",
            e.unattributed_changes
        ));
        lines.push(format!(
            "  histories_not_written: {}",
            e.histories_not_written
        ));
        lines.push(format!("  revisions_withheld: {}", e.revisions_withheld));
        if e.histories_after_untraced.is_empty() {
            lines.push("  histories_after_untraced: []".to_owned());
        } else {
            lines.push("  histories_after_untraced:".to_owned());
            for file in &e.histories_after_untraced {
                lines.push(format!("    - {}", yaml_str(file)));
            }
        }
        if e.withheld_files > 0 {
            lines.push(format!("  files_withheld: {}", e.withheld_files));
        }
        if e.suppressed_entries > 0 {
            // The declaration of RFC 006 D-13, in inklkunn's own key (wiki-commons' schema allows members there, and a reader
            // that does not know it still finds the loss in `fidelity.dropped`).
            lines.extend([
                "  tombstones:".to_owned(),
                format!("    entries: {}", e.suppressed_entries),
                "    marked_by: suppressed".to_owned(),
                "    reasons_in: reasons".to_owned(),
                "    hidden_content: omitted".to_owned(),
            ]);
            // The files left out, **counted by reason and never named** (a hidden file's name is the moderate rung's alone, and a bundle is
            // carried to a wiki that has no such rung over this one), so that a reader of the bundle can tell that files are not there
            // because they were hidden.
            if !e.suppressed_files_by_reason.is_empty() {
                lines.push("    files:".to_owned());
                for (reason, count) in &e.suppressed_files_by_reason {
                    lines.push(format!("      - reason: {}", yaml_str(reason)));
                    lines.push(format!("        count: {count}"));
                }
            }
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// The body of the [`CHECKSUMS`] file: one `"<sha256>  <path>"` line per `(path, sha-256 hex)`, paths relative to
/// the manifest's directory, in path order (the format `sha256sum -c` reads). A path with a line break cannot be
/// one of these lines and is refused (`None`).
pub fn sha256sums(entries: &[(String, String)]) -> Option<String> {
    let mut sorted: Vec<&(String, String)> = entries.iter().collect();
    sorted.sort();
    let mut out = String::new();
    for (path, hex) in sorted {
        if path.contains(['\n', '\r']) {
            return None;
        }
        out.push_str(hex);
        out.push_str("  ");
        out.push_str(path);
        out.push('\n');
    }
    Some(out)
}

/// A YAML scalar that is **always** double-quoted: for values that must never be read as anything but text (a
/// digest such as `1e5…` is a number to a YAML reader).
pub(crate) fn yaml_str(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Quote a YAML scalar when it needs it (always, when it could be read as anything but a string).
pub(crate) fn yaml_quote(s: &str) -> String {
    let plain = !s.is_empty()
        && s.len() <= 200
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'/' | b'+'))
        && !s.starts_with(['-', '.', '+'])
        && !matches!(
            s.to_ascii_lowercase().as_str(),
            "true" | "false" | "yes" | "no" | "on" | "off" | "null" | "~"
        )
        && !s.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    if plain {
        s.to_owned()
    } else {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// Escape text for a Markdown heading or paragraph so that it reads as itself, not as markup.
fn md_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(
            c,
            '\\' | '`'
                | '*'
                | '_'
                | '{'
                | '}'
                | '['
                | ']'
                | '<'
                | '>'
                | '('
                | ')'
                | '#'
                | '+'
                | '-'
                | '!'
                | '|'
                | '~'
                | ':'
                | '^'
                | '='
        ) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The first help page: what a reader needs to start, in the profile's own constructs. `page_id` is the
/// page's own UUID (fresh per wiki).
pub fn help_page(record: &WikiRecord, page_id: &str) -> String {
    let lang = record.languages.first().map_or("en", String::as_str);
    let lines = [
        "---".to_owned(),
        "title: Help".to_owned(),
        format!("id: {page_id}"),
        "kind: page".to_owned(),
        "status: stable".to_owned(),
        format!("lang: {}", yaml_quote(lang)),
        "tags: [help]".to_owned(),
        "description: How this wiki works, in a page.".to_owned(),
        "---".to_owned(),
        String::new(),
        format!("## Welcome to {}", md_escape(record.display_name.as_str())),
        String::new(),
        "This wiki keeps every page in a signed, verifiable history. Anyone who may read can see what changed,".to_owned(),
        "when, and who proposed and accepted it.".to_owned(),
        String::new(),
        "## Reading".to_owned(),
        String::new(),
        "Pages link to each other with double brackets, like [[Help]]. A link to a page that does not exist yet".to_owned(),
        "is shown differently: it is an invitation to write it.".to_owned(),
        String::new(),
        "## Changing a page".to_owned(),
        String::new(),
        "A change is proposed, reviewed, and accepted. Until it is accepted it is *held for review*; once".to_owned(),
        "accepted it is *signed into the history* by the wiki service on behalf of the proposer and the acceptor.".to_owned(),
        String::new(),
        "## Trust".to_owned(),
        String::new(),
        "The wiki checks its own history and says one of three things about it: *Verified*, *Verification".to_owned(),
        "failed*, or *Could not be checked now*. It never claims more than it checked.".to_owned(),
        String::new(),
        "## License".to_owned(),
        String::new(),
        format!(
            "Unless a page says otherwise, contributions are licensed {}.",
            md_escape(&record.default_license)
        ),
    ];
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// The ignore file: the service's reserved prefix, so nothing of the service's ever enters history.
pub fn prikkignore() -> String {
    format!("{SERVICE_PREFIX}\n")
}

/// Write the bundle files into `repo`'s worktree (the repository already exists). The help page gets a
/// fresh id.
pub fn write_layout(
    repo: &Path,
    record: &WikiRecord,
    inklkunn_version: &str,
) -> std::io::Result<()> {
    for d in DIRECTORIES {
        let dir = repo.join(d);
        std::fs::create_dir_all(&dir)?;
        if *d != "pages" {
            std::fs::write(dir.join(KEEP), b"")?;
        }
    }
    std::fs::write(repo.join(MANIFEST), manifest(record, inklkunn_version))?;
    std::fs::write(repo.join(PRIKKIGNORE), prikkignore())?;
    std::fs::write(repo.join(HELP_PAGE), help_page(record, &uuid_v7()))?;
    Ok(())
}

/// Why a layout is not CT-02.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutError {
    /// A required entry is missing.
    Missing(String),
    /// Something of inklkunn's is inside `.prikk/`.
    InsidePrikk(String),
}

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LayoutError::Missing(p) => write!(f, "the bundle lacks {p}"),
            LayoutError::InsidePrikk(p) => write!(
                f,
                "{p} is inside .prikk, where nothing of inklkunn's may be"
            ),
        }
    }
}

impl std::error::Error for LayoutError {}

/// Check a worktree against CT-02: the directories and files exist, and none of the names inklkunn writes
/// (its manifest, its service prefix, anything named `inklkunn`) appears inside `.prikk/`.
pub fn check_layout(repo: &Path) -> Result<(), LayoutError> {
    for d in DIRECTORIES {
        if !repo.join(d).is_dir() {
            return Err(LayoutError::Missing(format!("{d}/")));
        }
    }
    for f in [MANIFEST, PRIKKIGNORE] {
        if !repo.join(f).is_file() {
            return Err(LayoutError::Missing(f.to_owned()));
        }
    }
    if let Ok(entries) = std::fs::read_dir(repo.join(".prikk")) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            if name.contains("inklkunn") || name == MANIFEST {
                return Err(LayoutError::InsidePrikk(
                    e.file_name().to_string_lossy().into_owned(),
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
