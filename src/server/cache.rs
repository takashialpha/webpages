//! How long a browser, and Cloudflare on the way to it, may keep what this
//! server sends.
//!
//! Said here and not by the proxy, because only the server knows whether it
//! found the file. A missing one is answered with the 404 page, and a proxy that
//! goes by the address would have that kept for a year.

use std::path::Path;

use axum::extract::Request;
use axum::http::header::CACHE_CONTROL;
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::Response;

/// Where everything is named after what is in it, so a changed file is another
/// file and the old one is right for good. The exceptions are the notices and
/// the manifests, all of them text.
const HASHED: [&str; 4] = ["/pkg/", "/bin/", "/vm/", "/songs/"];

const FOREVER: &str = "public, max-age=31536000, immutable";
/// The fonts, the icons and the share image, which keep their names and hardly
/// ever change. One that does gets a new address; see main.css and seo.rs.
const A_MONTH: &str = "public, max-age=2592000";
/// Asked for again every time: the pages, which name the hashed files and must
/// not name yesterday's, and anything that was not found.
const NOT_AT_ALL: &str = "no-cache";

/// Puts the header on every answer that has not got one. A page with something
/// of its own to say, like `/swagsh` and the address on it, has said it already.
pub async fn cache_control(request: Request, next: Next) -> Response {
    let policy = policy(request.uri().path());
    let mut response = next.run(request).await;
    // A 304 is about a file that is there, and refreshes what was said of it.
    let status = response.status();
    let found = status.is_success() || status == StatusCode::NOT_MODIFIED;
    response
        .headers_mut()
        .entry(CACHE_CONTROL)
        .or_insert(HeaderValue::from_static(if found {
            policy
        } else {
            NOT_AT_ALL
        }));
    response
}

/// How long what is at a path is good for, if there is something there.
fn policy(path: &str) -> &'static str {
    let hashed = HASHED.iter().any(|dir| path.starts_with(dir));
    match Path::new(path).extension() {
        // A page. None of them has a dot in its name.
        None => NOT_AT_ALL,
        Some(kind) if hashed && kind == "txt" => NOT_AT_ALL,
        Some(_) if hashed => FOREVER,
        Some(_) => A_MONTH,
    }
}
