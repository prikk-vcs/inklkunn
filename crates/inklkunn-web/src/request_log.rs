//! **The line a request leaves** (RFC 012 D-7): its method, its route's declared pattern, its status and its time, under the id the request
//! was given when it arrived. Two layers make it:
//!
//! - [`traced`] is the outermost layer of a router. It gives the request its id, runs it **as** that request (so that every line a
//!   handler logs, on the task or on a blocking thread, carries the id: [`crate::logline::serving`], [`crate::logline::blocking`]),
//!   and writes the line when the response is made.
//! - [`named`] is the layer of one route. It tells `traced` which route took the request, by the pattern the route table declares
//!   for it (`/{slug}/-/proposals/{id}`, the placeholders as declared, never the address asked for). A request no route took (the
//!   fallback, or one a layer inside the router answered first) is `unmatched`.
//!
//! **The address asked for, its query, the headers and the peer are never read here.** The method is read, and only as one of the
//! log's own words ([`vocabulary::method::word`]): a method the log has no word for is `other`.

use std::sync::{Arc, OnceLock};
use std::time::Instant;

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

use crate::logline::vocabulary::{self, field};
use crate::logline::{RequestId, request_line, serving};

/// The operator's log: where [`crate::services::Services::log`] goes.
pub(crate) type Sink = Arc<dyn Fn(&str) + Send + Sync>;

/// What the request's route was called, filled in by [`named`] and read by [`traced`].
#[derive(Debug, Default)]
pub(crate) struct RouteSeen(OnceLock<&'static str>);

/// The outermost layer: the request's id, and its line at the end. `sink` is the operator's log; without one the request is
/// given its id and nothing is written.
pub(crate) async fn traced(sink: Option<Sink>, mut req: Request, next: Next) -> Response {
    let id = RequestId::next();
    let seen = Arc::new(RouteSeen::default());
    req.extensions_mut().insert(seen.clone());
    let method = vocabulary::method::word(req.method());
    let started = Instant::now();
    let response = serving(id, next.run(req)).await;
    if let Some(sink) = sink {
        let millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let route = seen.0.get().copied().unwrap_or(field::UNMATCHED);
        let line = request_line(method, route, response.status().as_u16(), millis);
        sink(&line.render_for(Some(id)));
    }
    response
}

/// The layer of one route, called `route` (its declared pattern).
pub(crate) async fn named(route: &'static str, req: Request, next: Next) -> Response {
    if let Some(seen) = req.extensions().get::<Arc<RouteSeen>>() {
        let _ = seen.0.set(route);
    }
    next.run(req).await
}

#[cfg(test)]
mod tests;
