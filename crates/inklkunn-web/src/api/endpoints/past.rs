//! The endpoints about a page's past: its history, one change, and the difference between two changes of a
//! page. Each calls the read service's own reads (the ones the history pages call) and shapes the result
//! (`shape.rs`); the shapes are described in `describe.rs` and `openapi.rs`.

use axum::extract::State;
use axum::http::{HeaderMap, Uri};
use axum::response::Response;
use inklkunn_core::read::{
    AtOutcome, ChangeOutcome, Cursor, DiffOutcome, DiffStatus, HistoryAnswer,
};
use inklkunn_markup::path::path_to_title;
use serde_json::{Value, json};

use super::{ambiguous, cursor_of, short, tip_json, view_of};
use crate::api::describe;
use crate::api::problem::{Code, Problem};
use crate::api::reply::Reply;
use crate::api::request::{from_api, from_read, hex_id, serve};
use crate::api::shape;
use crate::pages::PageState;
use crate::present::WikiLinks;
use crate::services::Services;
use inklkunn_store::WikiRecord;

pub(super) async fn history(
    State(state): State<PageState>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    serve(
        state,
        headers,
        uri,
        &describe::HISTORY,
        |services, wiki, params, ctx| {
            let view = view_of(params)?;
            let title = ctx.title()?;
            let after = cursor_of(params)?;
            let answer = services
                .read
                .api_history(wiki, view.full.as_deref(), &title, after.as_ref())
                .map_err(|e| from_api(services, wiki, e))?;
            let (history, next) = match answer {
                HistoryAnswer::Page { history, next } => (history, next),
                HistoryAnswer::Ambiguous { candidates } => return Err(ambiguous(&candidates)),
            };
            let items: Vec<Value> = history
                .rows
                .iter()
                .map(|row| {
                    let mut item = shape::change_head(ctx.t, &row.change);
                    // The title the page had after this change: before a move it is the old title.
                    item.insert(
                        "page_title".to_owned(),
                        json!(path_to_title(&row.path).unwrap_or_else(|| history.title.clone())),
                    );
                    item.insert(
                        "events".to_owned(),
                        Value::Array(row.events.iter().map(shape::event).collect()),
                    );
                    Value::Object(item)
                })
                .collect();
            Reply::json(&json!({
                "title": history.title,
                "tip": tip_json(&history.tip),
                "items": items,
                "next_cursor": next.as_ref().map(Cursor::as_str),
                "beyond_window": history.beyond_window,
            }))
        },
    )
    .await
}

pub(super) async fn revision(
    State(state): State<PageState>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    serve(
        state,
        headers,
        uri,
        &describe::REVISION,
        |services, wiki, params, ctx| {
            let view = view_of(params)?;
            let id = hex_id(&ctx.rest, 64, "id")?;
            let detail = match services
                .read
                .change(wiki, view.full.as_deref(), &id)
                .map_err(|e| from_read(services, wiki, e))?
            {
                ChangeOutcome::Found(detail) => detail,
                ChangeOutcome::NoSuchChange => {
                    return Err(moved_or_not_found(ctx, wiki, services, &view, &id));
                }
            };
            // The page as it stood after the change, when a title was given: the permalink of that version.
            let page = match params.text("title") {
                None => Value::Null,
                Some(title) => {
                    let links = WikiLinks::new(ctx.t, wiki.slug.as_str(), view.name.as_deref());
                    match services
                        .read
                        .page_at(wiki, view.full.as_deref(), &id, title, &links)
                        .map_err(|e| from_read(services, wiki, e))?
                    {
                        AtOutcome::Found { view: page, .. } => shape::page(wiki, &page),
                        // The text at this change is hidden: the member says so, and why, in place of the page.
                        AtOutcome::Hidden { text, .. } => {
                            let mut hidden = serde_json::Map::new();
                            shape::tombstones(
                                &mut hidden,
                                &inklkunn_core::tombstone::Hidden::from_marks([*text]),
                            );
                            Value::Object(hidden)
                        }
                        AtOutcome::PageMissing { .. } => {
                            return Err(Problem::new(Code::PageNotFound));
                        }
                        AtOutcome::Ambiguous { candidates } => {
                            return Err(ambiguous(&candidates));
                        }
                        AtOutcome::NoSuchChange => {
                            return Err(moved_or_not_found(ctx, wiki, services, &view, &id));
                        }
                    }
                }
            };
            let mut body = shape::change_head(ctx.t, &detail.info);
            body.insert(
                "view".to_owned(),
                json!(short(view.full.as_deref().unwrap_or(&wiki.default_view))),
            );
            body.insert(
                "did".to_owned(),
                Value::Array(detail.did.iter().map(shape::did).collect()),
            );
            body.insert("omitted".to_owned(), json!(detail.omitted));
            body.insert("too_large".to_owned(), json!(detail.too_large));
            // Absent unless a removal left this change with nothing to do.
            if let Some(since) = detail.no_effect_since {
                body.insert("no_effect_since".to_owned(), json!(since));
            }
            body.insert("page".to_owned(), page);
            Reply::json(&Value::Object(body))
        },
    )
    .await
}

/// **An id from before a permanent removal rebuilt the history** (RFC 013 D-8) is `moved` (`308`, `Location` the same endpoint with the
/// new id, and the new id and when it moved as members); any other id that is not a change is `change-not-found`, whatever the reason.
fn moved_or_not_found(
    ctx: &crate::api::request::Ctx,
    wiki: &WikiRecord,
    services: &Services,
    view: &super::View,
    old: &str,
) -> Problem {
    let moved = match services.read.moved_block(wiki, old) {
        Ok(Some(moved)) => moved,
        Ok(None) => return Problem::new(Code::ChangeNotFound),
        Err(e) => return from_read(services, wiki, e),
    };
    let mut location = format!(
        "/{}/-/api/v1/revisions/{}",
        wiki.slug.as_str(),
        moved.new_block
    );
    let mut query = Vec::new();
    if let Some(name) = &view.name {
        query.push(format!("view={name}"));
    }
    if let Some(query_string) = &ctx.query {
        // A `title` the request gave stays: the page as it stood at the same change.
        for pair in query_string.split('&') {
            if pair.starts_with("title=") {
                query.push(pair.to_owned());
            }
        }
    }
    if !query.is_empty() {
        location.push('?');
        location.push_str(&query.join("&"));
    }
    Problem::new(Code::Moved)
        .located(location)
        .named("id", moved.new_block)
        .member("moved_at", json!(moved.at))
}

/// The same for a diff: either end may be an id a removal moved (RFC 013 D-8); `Location` is the diff with the new ids.
fn diff_moved_or_not_found(
    services: &Services,
    wiki: &WikiRecord,
    view: &super::View,
    params: &crate::api::request::Params,
    path: &str,
) -> Problem {
    let moved = |name: &str| -> Result<Option<inklkunn_store::MovedBlock>, Problem> {
        match params.text(name) {
            None => Ok(None),
            Some(id) => services
                .read
                .moved_block(wiki, id)
                .map_err(|e| from_read(services, wiki, e)),
        }
    };
    let (from, to) = match (moved("from"), moved("to")) {
        (Ok(from), Ok(to)) => (from, to),
        (Err(problem), _) | (_, Err(problem)) => return problem,
    };
    if from.is_none() && to.is_none() {
        return Problem::new(Code::ChangeNotFound);
    }
    let mut query = vec![format!("path={}", crate::url::encode_title(path))];
    if let Some(name) = &view.name {
        query.push(format!("view={name}"));
    }
    let mut at = 0_i64;
    for (name, new) in [("from", &from), ("to", &to)] {
        let id = match new {
            Some(moved) => {
                at = at.max(moved.at);
                Some(moved.new_block.clone())
            }
            // **The end that did not move is the request's own text**: it goes into `Location` only as an id (RM-M13).
            None => match params.text(name) {
                Some(text) if !crate::url::is_block_id(text) => {
                    return Problem::new(Code::ChangeNotFound);
                }
                other => other.map(str::to_owned),
            },
        };
        if let Some(id) = id {
            query.push(format!("{name}={id}"));
        }
    }
    Problem::new(Code::Moved)
        .located(format!(
            "/{}/-/api/v1/diff?{}",
            wiki.slug.as_str(),
            query.join("&")
        ))
        .member("moved_at", json!(at))
}

pub(super) const fn status_code(status: DiffStatus) -> &'static str {
    match status {
        DiffStatus::Unchanged => "unchanged",
        DiffStatus::Added => "added",
        DiffStatus::Removed => "removed",
        DiffStatus::Modified => "modified",
        DiffStatus::Other => "other",
    }
}

pub(super) async fn diff(State(state): State<PageState>, headers: HeaderMap, uri: Uri) -> Response {
    serve(
        state,
        headers,
        uri,
        &describe::DIFF,
        |services, wiki, params, _| {
            // `path` is required by the parameter's own description, so a diff of nothing in particular is
            // refused before any read could be asked for it.
            let Some(title) = params.text("path") else {
                return Err(Problem::new(Code::DiffPathRequired));
            };
            let view = view_of(params)?;
            let diff = match services
                .read
                .api_diff(
                    wiki,
                    view.full.as_deref(),
                    params.text("from"),
                    params.text("to"),
                    title,
                )
                .map_err(|e| from_api(services, wiki, e))?
            {
                DiffOutcome::Found(diff) => diff,
                DiffOutcome::NoSuchChange => {
                    return Err(diff_moved_or_not_found(
                        services, wiki, &view, params, title,
                    ));
                }
                // A side that is hidden gives no difference: the member says which side, and why (never the lines).
                DiffOutcome::Hidden(hidden) => {
                    let mut body = serde_json::Map::new();
                    body.insert("title".to_owned(), json!(hidden.title));
                    body.insert("from".to_owned(), json!(hidden.from));
                    body.insert("to".to_owned(), json!(hidden.to));
                    body.insert("from_number".to_owned(), json!(hidden.from_number));
                    body.insert("to_number".to_owned(), json!(hidden.to_number));
                    body.insert("status".to_owned(), json!("hidden"));
                    body.insert("hunks".to_owned(), json!([]));
                    body.insert(
                        "from_hidden".to_owned(),
                        json!(hidden.from_hidden.is_some()),
                    );
                    body.insert("to_hidden".to_owned(), json!(hidden.to_hidden.is_some()));
                    shape::tombstones(
                        &mut body,
                        &inklkunn_core::tombstone::Hidden::from_marks(
                            hidden
                                .from_hidden
                                .iter()
                                .chain(hidden.to_hidden.iter())
                                .cloned(),
                        ),
                    );
                    return Reply::json(&Value::Object(body));
                }
                DiffOutcome::Ambiguous { candidates } => return Err(ambiguous(&candidates)),
            };
            Reply::json(&json!({
                "title": diff.title,
                "from": diff.from,
                "to": diff.to,
                "from_number": diff.from_number,
                "to_number": diff.to_number,
                "status": status_code(diff.status),
                "added": diff.added,
                "removed": diff.removed,
                "truncated": diff.truncated,
                "no_lines": diff.no_lines,
                "hunks": diff.hunks.iter().map(shape::hunk).collect::<Vec<_>>(),
            }))
        },
    )
    .await
}
