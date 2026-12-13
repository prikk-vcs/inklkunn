//! The schemas of the answers of the past, links, search and changes endpoints (`shape.rs` and `endpoints/` are
//! what produce them). Kept beside the others in the document's `components`; a test holds each endpoint's
//! real answer to its schema's members (`tests/api/shapes.rs`).

use serde_json::{Map, Value, json};

use crate::api::describe::SIZES;

pub(super) fn schema_ref(name: &str) -> Value {
    json!({"$ref": format!("#/components/schemas/{name}")})
}

fn array_of(name: &str) -> Value {
    json!({"type": "array", "items": schema_ref(name)})
}

fn or_null(name: &str) -> Value {
    json!({"oneOf": [schema_ref(name), {"type": "null"}]})
}

/// A schema of something a request body holds: a member it does not list is refused (`invalid-body`), as the handler does.
pub(super) fn closed(mut schema: Value) -> Value {
    if let Some(map) = schema.as_object_mut() {
        map.insert("additionalProperties".to_owned(), Value::Bool(false));
    }
    schema
}

/// The schema of a request body: [`closed`], with `examples`, bodies that the schema accepts and the server takes. A
/// test sends each through the schema and through the handler (`tests/api/write/shapes.rs`), so an example that stops
/// being true fails the build.
pub(super) fn request(schema: Value, examples: Value) -> Value {
    let mut schema = closed(schema);
    if let Some(map) = schema.as_object_mut() {
        map.insert("examples".to_owned(), examples);
    }
    schema
}

/// An object schema whose `required` members are all its properties but the ones in `optional`.
pub(super) fn object(description: &str, properties: Value, optional: &[&str]) -> Value {
    let required: Vec<String> = properties
        .as_object()
        .map(|map| {
            map.keys()
                .filter(|k| !optional.contains(&k.as_str()))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    json!({
        "type": "object",
        "description": description,
        "required": required,
        "properties": properties,
    })
}

/// A schema made of `base`'s properties and `extra`'s (the members every description of a change has, and the
/// members one kind of description adds).
fn with(base: &Value, description: &str, extra: Value) -> Value {
    let mut properties: Map<String, Value> = base
        .get("properties")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Value::Object(more) = extra {
        properties.extend(more);
    }
    // The one member a description of a change has only where it applies.
    object(description, Value::Object(properties), &["no_effect_since"])
}

/// The three members an answer carries when moderation hides something of what it describes (RFC 006 D-8; RFC 007 D-9): which
/// parts, the newest hiding, and every hiding in force. They are absent when nothing is hidden. **A tombstone never names a person
/// and never carries the moderator's note.**
pub(super) fn hidden_members() -> Value {
    let why = json!({
        "category": {"type": "string", "description": "Why, in the closed set of reasons."},
        "rung": {"type": "string", "description": "The role that hid it."},
        "at": {"type": "integer", "description": "When, in Unix seconds."},
    });
    let one = |description: &str| {
        let mut properties = why.clone();
        if let Some(map) = properties.as_object_mut() {
            map.insert(
                "hidden".to_owned(),
                json!({"type": "array", "items": {"type": "string", "enum": ["content", "summary", "author"]}, "description": "Which parts this hiding covers."}),
            );
        }
        object(description, properties, &["hidden"])
    };
    json!({
        "hidden": {"type": "array", "items": {"type": "string", "enum": ["content", "summary", "author"]}, "description": "Only when moderation hides something of it: the parts hidden. What is hidden is not given to any caller; this says that it is, and why, in its place."},
        "tombstone": one("Only when moderation hides something of it: the newest hiding."),
        "tombstones": {"type": "array", "items": one("One hiding in force, with the parts it covers."), "description": "Only when moderation hides something of it: every hiding in force."},
    })
}

/// `schema` with [`hidden_members`] among its properties (never among the required ones).
pub(super) fn with_hidden(mut schema: Value) -> Value {
    if let Some(Value::Object(properties)) = schema.get_mut("properties")
        && let Value::Object(more) = hidden_members()
    {
        properties.extend(more);
    }
    schema
}

/// The schemas, by name.
pub(super) fn schemas() -> Map<String, Value> {
    let tip = schema_ref("Tip");
    let cursor = json!({"type": ["string", "null"], "description": "Where the next page begins; `null` on the last. Opaque."});
    let people = json!({"type": "array", "items": {"type": "string"}, "description": "The sentences the pages say about the people of the change, in the language of `Content-Language`, from the change's message and no more. The wiki service signs a change into the history; no sentence says a person signed."});
    let change = object(
        "What every description of a change has, from the history's record of it. There is no time: the history carries none. When moderation hides something of the change (RFC 006 D-8; moderation is done in the web by the `moderate` rung, never through this API), the object also has `hidden` (the parts hidden: `content`, `summary`, `author`), `tombstone` (the newest hiding: `category`, `rung`, `at`) and `tombstones` (every hiding in force, each with its own `hidden`, `category`, `rung` and `at`): the `summary` is then empty, the people are of `kind` `hidden`, and nothing hidden is given to any caller. A tombstone never names a person and never carries the moderator's note.",
        json!({
            "id": {"type": "string", "description": "The change's id: 64 lower-case hexadecimal digits. Give it to `revisions/{id}` and `diff`."},
            "number": {"type": "integer", "minimum": 1, "description": "The change's number in its view's history (1 for the first)."},
            "parent": {"type": ["string", "null"], "description": "The id of the change before this one, when the history the server reads holds it and this is not the first."},
            "first": {"type": "boolean", "description": "The first change of the view."},
            "undoes": {"type": "boolean", "description": "The version control says this change undoes earlier ones."},
            "summary": {"type": "string", "description": "The first line of the change's message: one line of plain text, at most 120 characters. Untrusted text."},
            "provenance": schema_ref("Provenance"),
            "people": people.clone(),
            "flags": {"type": "array", "items": {"type": "string", "enum": ["undo", "import", "service", "first"]}, "description": "What the change is marked as, beyond its people."},
        }),
        &[],
    );
    let mut out = Map::new();
    out.insert(
        "Person".to_owned(),
        object(
            "Who a message names. `name` is the text of a person as written (an account's display name then, an anonymous proposer's pseudonym, the service's label); it is plain text. `former-member` is a deleted account: no name, and in `tag` the last 8 characters of its id.",
            json!({
                "kind": {"type": "string", "enum": ["account", "anonymous", "service", "hidden", "former-member"]},
                "name": {"type": ["string", "null"]},
                "tag": {"type": "string"},
            }),
            &["tag"],
        ),
    );
    out.insert(
        "Provenance".to_owned(),
        object(
            "What a change's message says about the people, and nothing it does not say. `proposed_by` and `accepted_by` are the people the message names; the wiki service signed the change into the history, whoever they were. `not-recorded` is a message that is not in the service's form: it names nobody, and nobody is assumed.",
            json!({
                "kind": {"type": "string", "enum": ["proposal", "rollback", "import", "system", "not-recorded"]},
                "proposed_by": or_null("Person"),
                "accepted_by": or_null("Person"),
            }),
            &[],
        ),
    );
    out.insert("Change".to_owned(), change.clone());
    out.insert(
        "PageEvent".to_owned(),
        object(
            "What a change did to the page a history is of. `title` is set for a move: the title the page had (`moved-from`) or has (`moved-to`). `not-inspected` is a change too large to list what it did, so it is not known whether it touched the page.",
            json!({
                "kind": {"type": "string", "enum": ["created", "edited", "deleted", "moved-from", "moved-to", "not-inspected"]},
                "title": {"type": "string"},
            }),
            &["title"],
        ),
    );
    out.insert(
        "HistoryRow".to_owned(),
        with(
            &change,
            "One change that touched the page.",
            json!({
                "page_title": {"type": "string", "description": "The title the page had after this change: before a move it is the old title."},
                "events": array_of("PageEvent"),
            }),
        ),
    );
    out.insert(
        "History".to_owned(),
        object(
            "One step of a page's history, newest change first.",
            json!({
                "title": {"type": "string", "description": "The page's title (an alias or a redirect led to it)."},
                "tip": tip.clone(),
                "items": {"type": "array", "maxItems": 20, "items": schema_ref("HistoryRow")},
                "next_cursor": cursor.clone(),
                "beyond_window": {"type": "boolean", "description": "The log is longer than the server reads, so the oldest changes are not listed."},
            }),
            &[],
        ),
    );
    out.insert(
        "Did".to_owned(),
        object(
            "One thing a change did. `subject` is set for `added`, `edited` and `removed`; `from` and `to` for `moved`. A page is named by title; any other file (an attachment, the manifest) is a `file` and is not named.",
            json!({
                "action": {"type": "string", "enum": ["added", "edited", "removed", "moved"]},
                "subject": schema_ref("Subject"),
                "from": schema_ref("Subject"),
                "to": schema_ref("Subject"),
            }),
            &["subject", "from", "to"],
        ),
    );
    out.insert(
        "Subject".to_owned(),
        object(
            "What a change did something to.",
            json!({
                "kind": {"type": "string", "enum": ["page", "file"]},
                "title": {"type": ["string", "null"]},
            }),
            &[],
        ),
    );
    out.insert(
        "Revision".to_owned(),
        with(
            &change,
            "One change of a view's history.",
            json!({
                "view": {"type": "string", "description": "The view the change was found in."},
                "did": {"type": "array", "maxItems": 200, "items": schema_ref("Did")},
                "omitted": {"type": "integer", "minimum": 0, "description": "How many more things it did than are listed."},
                "too_large": {"type": "boolean", "description": "The change is too large to list what it did."},
                "no_effect_since": {"type": "integer", "description": "Present where the change does nothing since a permanent removal rebuilt the history: when that was, in Unix seconds."},
                "page": {"oneOf": [schema_ref("Page"), {"type": "null"}], "description": "The page titled by the `title` parameter as it stood after this change; `null` when no `title` was given."},
            }),
        ),
    );
    out.insert(
        "Segment".to_owned(),
        object(
            "A run of plain text. The runs of a line or a snippet join to the text, and a run never holds markup of its own: the client escapes it.",
            json!({
                "text": {"type": "string"},
                "marked": {"type": "boolean"},
            }),
            &[],
        ),
    );
    out.insert(
        "DiffLine".to_owned(),
        object(
            "One line of a hunk. `marked` segments are the wiki's word-level refinement; the line is the version control's own.",
            json!({
                "kind": {"type": "string", "enum": ["context", "removed", "added", "no-newline-marker"]},
                "segments": array_of("Segment"),
            }),
            &[],
        ),
    );
    out.insert(
        "Hunk".to_owned(),
        object(
            "One hunk. `lines` for a unified hunk, `text` for one that is not in that shape (shown as the text it is).",
            json!({
                "kind": {"type": "string", "enum": ["lines", "raw"]},
                "old_start": {"type": ["integer", "null"]},
                "new_start": {"type": ["integer", "null"]},
                "lines": array_of("DiffLine"),
                "text": {"type": "string"},
            }),
            &["old_start", "new_start", "lines", "text"],
        ),
    );
    out.insert(
        "Diff".to_owned(),
        object(
            "What changed in one page between two changes of a view's history.",
            json!({
                "title": {"type": "string"},
                "from": {"type": "string", "description": "The id of the older change."},
                "to": {"type": "string", "description": "The id of the newer change."},
                "from_number": {"type": "integer"},
                "to_number": {"type": "integer"},
                "status": {"type": "string", "enum": ["unchanged", "added", "removed", "modified", "other"]},
                "added": {"type": "integer", "minimum": 0, "description": "Lines added, over all hunks the version control gave."},
                "removed": {"type": "integer", "minimum": 0},
                "truncated": {"type": "boolean", "description": "More lines were given than the 4000 returned."},
                "no_lines": {"type": "boolean", "description": "The page differs and no lines were given: it is not text, or could not be compared."},
                "hunks": array_of("Hunk"),
            }),
            &[],
        ),
    );
    out.insert(
        "Backlink".to_owned(),
        object(
            "A page that links to the page.",
            json!({
                "title": {"type": "string", "description": "The linking page's title."},
                "kind": {"type": "string", "enum": ["link", "include", "redirect"], "description": "A link in the text, an inclusion, or a redirect page whose target this is."},
                "context": {"type": "string", "description": "The line of the linking page's source that makes the link, trimmed and shortened: plain text. Empty for a redirect."},
            }),
            &[],
        ),
    );
    out.insert(
        "Backlinks".to_owned(),
        object(
            "One page of the pages that link to a title.",
            json!({
                "title": {"type": "string"},
                "exists": {"type": "boolean", "description": "The title leads to a page. When it does not, these are the pages that link to it anyway (a wanted title)."},
                "tip": tip.clone(),
                "items": {"type": "array", "maxItems": SIZES.1, "items": schema_ref("Backlink")},
                "total": {"type": "integer", "minimum": 0},
                "cut": {"type": "boolean", "description": "The graph keeps at most 500 links for a title and holds that many: there may be others."},
                "next_cursor": cursor.clone(),
            }),
            &[],
        ),
    );
    out.insert(
        "HealthItem".to_owned(),
        object(
            "One row of a health list. `action` is what would resolve it, as a code: `add-page-or-fix-links` (wanted), `link-to-it` (orphans), `link-from-it` (dead-ends), `retarget-or-remove`, `break-the-loop`, `point-at-final-page` (redirects), `finish-and-unmark` (wants-help), `review` (stale), `fix-or-remove-file` (knowledge-files), `check-the-source` (sources-to-review). The other members depend on the list. For `knowledge-files` the `title` is the file's path in the repository (a storage path, not a page); for `sources-to-review` it is the source's id.",
            json!({
                "title": {"type": "string"},
                "action": {"type": "string", "enum": ["add-page-or-fix-links", "link-to-it", "link-from-it", "retarget-or-remove", "break-the-loop", "point-at-final-page", "finish-and-unmark", "review", "fix-or-remove-file", "check-the-source"]},
                "linked_from": {"type": "integer", "description": "`wanted`: how many different pages link to the title."},
                "target": {"type": "string", "description": "`redirects`: the target as the redirect page wrote it."},
                "problem": {"type": "string", "enum": ["broken", "loop", "too-long", "double"], "description": "`redirects`: what is wrong."},
                "mark": {"type": "string", "enum": ["wip", "draft", "stub"], "description": "`wants-help`: how the page is marked."},
                "last_touched": {"type": ["integer", "null"], "description": "`stale`: when this server first saw the newest change that touched the page, in Unix seconds; `null` when none of the changes looked through touched it."},
                "reasons": {"type": "array", "items": {"type": "string", "enum": ["unavailable", "never-reviewed", "overdue", "review-in-future"]}, "description": "`sources-to-review`: why the source is listed, at least one. `unavailable`: a person who checked marked it so. `never-reviewed`: no one recorded looking at it. `overdue`: the day it was last reviewed is longer ago than the operator's `knowledge.review_after` (one value for every wiki of the instance). `review-in-future`: the file says a person reviewed it on a day that has not come (after the current date in UTC+14, so no timezone's own today is one). It says what a person recorded, never how good the source is."},
                "last_reviewed": {"type": ["string", "null"], "description": "`sources-to-review`: the day a person last reviewed the source, as written (`YYYY-MM-DD`); `null` when none did."},
                "claims": {"type": "array", "maxItems": 50, "items": {"type": "object", "required": ["claim", "relation", "bearing"], "properties": {"claim": {"type": "string"}, "relation": {"type": "string", "enum": ["supports", "challenges"]}, "bearing": {"type": "string", "enum": ["direct", "partial", "indirect"], "description": "How directly the source speaks to the claim, never how true either is."}}}, "description": "`sources-to-review`: the claims that cite the source, by claim id, at most 50."},
                "claims_total": {"type": "integer", "minimum": 0, "description": "`sources-to-review`: how many claims cite the source in all."},
                "rule": {"type": "string", "enum": ["path", "not-text", "too-long", "syntax", "missing-key", "unknown-key", "wrong-type", "number", "bad-value", "bad-id", "duplicate", "bounds", "reference", "anchor", "in-use", "owned-key"], "description": "`knowledge-files`: the rule the file broke."},
            }),
            &["linked_from", "target", "problem", "mark", "last_touched", "rule", "reasons", "last_reviewed", "claims", "claims_total"],
        ),
    );
    out.insert(
        "Health".to_owned(),
        object(
            "One page of one of the health lists.",
            json!({
                "list": {"type": "string", "enum": ["wanted", "orphans", "dead-ends", "redirects", "wants-help", "stale", "knowledge-files", "sources-to-review"]},
                "tip": tip.clone(),
                "items": {"type": "array", "maxItems": SIZES.1, "items": schema_ref("HealthItem")},
                "total": {"type": "integer", "minimum": 0, "description": "How many rows the whole list has."},
                "next_cursor": cursor.clone(),
                "scan": {
                    "type": ["object", "null"],
                    "description": "`stale` only: how far the list looked.",
                    "required": ["looked_through", "complete"],
                    "properties": {
                        "looked_through": {"type": "integer", "minimum": 0},
                        "complete": {"type": "boolean", "description": "The whole history was looked through: a page with no touch has none at all, rather than none lately."},
                    },
                },
            }),
            &[],
        ),
    );
    out.insert(
        "SearchHit".to_owned(),
        object(
            "A page the search found, by the text that matched.",
            json!({
                "title": {"type": "string", "description": "The page's title."},
                "kind": {"type": "string", "enum": ["title", "alias"], "description": "Did the page's title match, or one of its aliases?"},
                "snippet": {"type": "array", "items": schema_ref("Segment"), "description": "The text that matched (the title or the alias), cut into the part that matched (`marked`) and the rest. Plain text, never HTML."},
            }),
            &[],
        ),
    );
    out.insert(
        "Search".to_owned(),
        object(
            "What a search found, best first.",
            json!({
                "query": {"type": "string", "description": "The query as searched (trimmed, cut to a length)."},
                "tip": tip.clone(),
                "names_a_page": {"type": "boolean", "description": "The query is itself a title, an alias or a redirect."},
                "truncated": {"type": "boolean", "description": "More pages matched than are listed."},
                "items": {"type": "array", "maxItems": 50, "items": schema_ref("SearchHit")},
            }),
            &[],
        ),
    );
    out.insert(
        "ChangePage".to_owned(),
        object(
            "A page the change touched.",
            json!({
                "title": {"type": "string", "description": "Its title at the view's tip if the page is still there, else the one its path spells."},
                "exists": {"type": "boolean", "description": "The page is still there at the view's tip."},
            }),
            &[],
        ),
    );
    out.insert(
        "ChangeRow".to_owned(),
        object(
            "One recent change.",
            json!({
                "id": {"type": "string", "description": "The change's id (64 lower-case hexadecimal digits): give it to `revisions/{id}`."},
                "view": {"type": "string", "description": "The view it was listed from."},
                "summary": {"type": "string", "description": "The first line of the change's message: plain text. Untrusted text."},
                "provenance": schema_ref("Provenance"),
                "people": people,
                "rollback": {"type": "boolean", "description": "It is an undo."},
                "automated": {"type": "boolean", "description": "The wiki service made it itself (an import, creating the wiki), or it was proposed as machine-assisted (`machine_assisted`)."},
                "minor": {"type": "boolean", "description": "It was proposed as a minor change."},
                "machine_assisted": {"type": "boolean", "description": "It was proposed as machine-assisted content. The person who accepted it (`provenance.accepted_by`) answers for it."},
                "no_effect": {"type": "boolean", "description": "Present, and `true`, where a permanent removal left the change with nothing to do: it keeps its place in the history and does nothing since the history was rebuilt (`revisions/{id}` says when)."},
                "first_seen": {"type": ["integer", "null"], "description": "When this server first saw the change, in Unix seconds; not when it was made, which the history does not say. `null` when unknown."},
                "pages": {"type": ["array", "null"], "items": schema_ref("ChangePage"), "description": "What it touched; `null` when that could not be asked just now (`pages_missing`)."},
            }),
            &["no_effect"],
        ),
    );
    out.insert(
        "Changes".to_owned(),
        object(
            "One page of the recent changes.",
            json!({
                "items": {"type": "array", "maxItems": SIZES.1, "items": schema_ref("ChangeRow")},
                "next_cursor": cursor,
                "views": {"type": "array", "items": {"type": "string"}, "description": "The wiki's open views by name, the default first: what `view` can name."},
                "left_out": {"type": "integer", "minimum": 0, "description": "How many changes of this page were left out because the caller may not read them. Which is not said."},
                "pages_missing": {"type": "boolean", "description": "Some changes are listed without their pages because the server could not ask just now."},
                "beyond_window": {"type": "boolean", "description": "The list is the newest part of the history: the server looks through the newest 100 changes of each view."},
            }),
            &[],
        ),
    );
    out
}
