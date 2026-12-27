//! The terminal, as a page of its own: swagsh, to be tried.

use axum::http::HeaderValue;
use axum::http::header::CACHE_CONTROL;
use leptos::config::LeptosOptions;
use leptos::prelude::*;
use leptos_axum::ResponseOptions;
use leptos_meta::Link;

use crate::clock;
use crate::manifest::{MACHINE, PROGRAMS, SONGS};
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
            page="swagsh in the browser"
            description="Try swagsh, a Linux shell written in Rust, without installing it: the \
                         real shell on a real Linux, running in your browser, with a resume to \
                         read, songs to listen to and tetris to play."
            path="/tty"
        />
        // The console font, asked for early because nothing here can be
        // measured until it lands. See main.css and viewport.rs.
        <Link
            rel="preload"
            href="/fonts/vga-2.woff2"
            as_="font"
            type_="font/woff2"
            crossorigin=""
        />

        // The wasm bundle, on the one page with an island in it. In the document
        // shell it would be on every page, and it is most of what a page weighs.
        <HydrationScripts options=options.clone() islands=true/>

        <Terminal
            login=visitor::login()
            uptime=clock::uptime_secs()
            programs=PROGRAMS.read(&options.site_root)
            songs=SONGS.read(&options.site_root)
            machine=MACHINE.read(&options.site_root)
        />
    }
}
