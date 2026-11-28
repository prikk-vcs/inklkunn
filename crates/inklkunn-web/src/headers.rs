//! The headers every response carries (RFC 003 D-5; threat model T-6, T-10; WEB-09), set in **one** place so
//! no handler can forget them. A handler that needs a different value for one of them sets it first; this
//! layer fills in only what is absent. `Content-Security-Policy` and the other security headers are **never**
//! overridden by a handler: they are set here, always, to the origin's own policy.

use axum::extract::Request;
use axum::http::{HeaderName, HeaderValue, header};
use axum::middleware::Next;
use axum::response::Response;

use crate::config::ImageCorp;

/// Which kind of origin a response leaves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Surface {
    /// Pages, forms and the API.
    Application {
        /// Whether the origin is `https` (then `Strict-Transport-Security` is sent).
        https: bool,
        /// The content origin, as `scheme://host[:port]`: the one origin besides the page's own that an image may be loaded from.
        content_origin: String,
    },
    /// Wiki-authored bytes as inert attachments.
    Content {
        /// Whether the origin is `https`.
        https: bool,
        /// What an image of this origin says of who may embed it (decided once, at configuration).
        image_corp: ImageCorp,
    },
}

/// Marks a response as **an image the application's pages embed** (RFC 011 D-2): the headers layer, which alone writes
/// `Cross-Origin-Resource-Policy`, lets such an answer be `cross-origin` where the two origins are not one site. Nothing else is: a
/// handler cannot widen the policy of anything but an image by saying so, since it does not write the header.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SharedImage;

/// The page policy: nothing is allowed that is not named. **No `script-src`**: no script runs on any page
/// (the application works without one); the one stylesheet comes from the application origin itself; images
/// only from it and from the content origin (`content_origin`, an address with no path) and nowhere else; forms only to it; nothing
/// may frame a page.
#[must_use]
pub fn application_csp(content_origin: &str) -> String {
    format!(
        "default-src 'none'; style-src 'self'; img-src 'self' {content_origin}; form-action 'self'; \
base-uri 'none'; frame-ancestors 'none'"
    )
}

/// The content origin's policy: no resource of any kind, and the document is sandboxed, so even a hostile
/// file opened directly has no origin, no script, no form and no frame.
pub const CONTENT_CSP: &str =
    "default-src 'none'; sandbox; base-uri 'none'; frame-ancestors 'none'";

const PERMISSIONS: &str = "accelerometer=(), camera=(), geolocation=(), gyroscope=(), magnetometer=(), \
microphone=(), payment=(), usb=(), interest-cohort=()";

fn set(res: &mut Response, name: HeaderName, value: &'static str) {
    res.headers_mut()
        .insert(name, HeaderValue::from_static(value));
}

fn fill(res: &mut Response, name: HeaderName, value: &'static str) {
    if !res.headers().contains_key(&name) {
        set(res, name, value);
    }
}

/// A response that carries signed addresses is **never stored** (RFC 011 D-4): a copy brought back from a browser's cache would show
/// addresses that are over, and a shared cache would hand one reader's capability to another.
pub(crate) fn no_store(res: &mut Response) {
    set(res, header::CACHE_CONTROL, "no-store");
}

/// Put the headers on a finished response.
pub fn apply(res: &mut Response, surface: &Surface) {
    let (csp, https) = match surface {
        Surface::Application {
            https,
            content_origin,
        } => (application_csp(content_origin), *https),
        Surface::Content { https, .. } => (CONTENT_CSP.to_owned(), *https),
    };
    // Always ours, whatever the handler said.
    if let Ok(value) = HeaderValue::from_str(&csp) {
        res.headers_mut()
            .insert(header::CONTENT_SECURITY_POLICY, value);
    }
    set(res, header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    // A file of the content origin is never told where it was asked from (its address may carry a signature, RFC 011 D-4).
    set(
        res,
        header::REFERRER_POLICY,
        match surface {
            Surface::Application { .. } => "same-origin",
            Surface::Content { .. } => "no-referrer",
        },
    );
    set(
        res,
        HeaderName::from_static("permissions-policy"),
        PERMISSIONS,
    );
    set(res, header::X_FRAME_OPTIONS, "DENY");
    set(
        res,
        HeaderName::from_static("cross-origin-opener-policy"),
        "same-origin",
    );
    let shared_image = res.extensions().get::<SharedImage>().is_some();
    set(
        res,
        HeaderName::from_static("cross-origin-resource-policy"),
        match surface {
            Surface::Application { .. } => "same-origin",
            // A page of ours embeds an image of the content origin (the page policy's `img-src` names it), and a third party's page
            // must not embed a wiki's bytes: `same-site` is enough where the two are one site, and it is what every answer but an
            // image says. Where they are not, the image alone is `cross-origin`, or the application's pages could not show it
            // (`config::image_corp`).
            Surface::Content {
                image_corp: ImageCorp::CrossOrigin,
                ..
            } if shared_image => "cross-origin",
            Surface::Content { .. } => "same-site",
        },
    );
    if https {
        set(res, header::STRICT_TRANSPORT_SECURITY, "max-age=31536000");
    }
    // Dynamic by default: never stored by a shared cache, revalidated by a private one, and different for
    // different cookies and languages. A handler (the stylesheet, an attachment) says otherwise itself.
    fill(res, header::CACHE_CONTROL, "private, no-cache");
    fill(res, header::VARY, "Accept-Language, Cookie");
}

/// The layer: run the handler, then [`apply`].
pub async fn layer(surface: Surface, req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    apply(&mut res, &surface);
    res
}

#[cfg(test)]
mod tests;
