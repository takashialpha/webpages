//! The terminal, as a page of its own.

use axum::http::HeaderValue;
use axum::http::header::CACHE_CONTROL;
use leptos::config::LeptosOptions;
use leptos::prelude::*;
use leptos_axum::ResponseOptions;
use leptos_meta::Link;

use crate::seo::Seo;
use crate::server::visitor;
use crate::terminal::Terminal;

#[component]
pub fn Tty() -> impl IntoView {
    let options = expect_context::<LeptosOptions>();

    // It has the visitor's address on it, so no cache on the way may keep it
    // and hand it to somebody else.
    if let Some(response) = use_context::<ResponseOptions>() {
        response.insert_header(CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    }

    view! {
        <Seo
            page="tty"
            description="A Linux-style terminal in the browser, written in Rust: a shell with \
                         files to read, a resume, and snake, tetris and life to run."
            path="/tty"
        />
        // The console font, asked for early because nothing here can be
        // measured until it lands. See main.css and viewport.rs.
        <Link
            rel="preload"
            href="/fonts/vga.woff2"
            as_="font"
            type_="font/woff2"
            crossorigin=""
        />

        // The wasm bundle, on the one page with an island in it. In the document
        // shell it would be on every page, and it is most of what a page weighs.
        <HydrationScripts options islands=true/>

        <Terminal>
            {visitor::login().map(|login| view! { <p class="line">{login}</p> })}
        </Terminal>
    }
}
