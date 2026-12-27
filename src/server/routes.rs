//! What is mounted where.
//!
//! The pages, a sitemap, and a fallback for everything under the site root. The
//! health check is a page too: `/status`, which answers 503 when it finds the
//! site broken.

use std::path::Path;

use axum::Router;
use axum::http::header;
use axum::middleware::from_fn;
use axum::routing::get;
use leptos::config::LeptosOptions;
use leptos::context::provide_context;
use leptos_axum::{LeptosRoutes as _, generate_route_list};
use tower_http::services::ServeDir;

use crate::app::{App, shell};
use crate::seo::UNLISTED;

use super::{cache, logging};

pub fn router(options: LeptosOptions) -> Router {
    // The pages, read out of the app's own route table, so a page is served
    // and listed the moment it is added there and nowhere else.
    let pages = generate_route_list(App);

    // Leaked because it never changes.
    let sitemap: &'static str =
        sitemap(pages.iter().map(leptos_axum::AxumRouteListing::path)).leak();

    // On their own because of what the fallback leaves out: it answers a
    // request for part of a file with all of it. That is how a browser gets to
    // the middle of a song, and it should not have to fetch the first half.
    let songs = ServeDir::new(Path::new(&*options.site_root).join("songs"));

    Router::new()
        .nest_service("/songs", songs)
        .route(
            "/sitemap.xml",
            get(move || async move {
                (
                    [
                        (header::CONTENT_TYPE, "application/xml; charset=utf-8"),
                        (header::CACHE_CONTROL, "public, max-age=3600"),
                    ],
                    sitemap,
                )
            }),
        )
        // The options go to the pages too, for the status page's checks.
        .leptos_routes_with_context(
            &options,
            pages,
            {
                let options = options.clone();
                move || provide_context(options.clone())
            },
            {
                let options = options.clone();
                move || shell(options.clone())
            },
        )
        // Everything under the site root, and the 404 page for anything else.
        .fallback(leptos_axum::file_and_error_handler(shell))
        .layer(from_fn(cache::cache_control))
        .layer(from_fn(logging::log_request))
        .with_state(options)
}

/// Every page meant to be found, by its full address.
fn sitemap<'a>(paths: impl Iterator<Item = &'a str>) -> String {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">"#,
    );
    for path in paths.filter(|path| !UNLISTED.contains(path)) {
        xml.extend(["<url><loc>", &crate::page_url(path), "</loc></url>"]);
    }
    xml.push_str("</urlset>");
    xml
}
