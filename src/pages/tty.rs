//! The terminal, as pages of its own: swagsh, to be tried, and audium without
//! the shell around it.

use axum::http::HeaderValue;
use axum::http::header::CACHE_CONTROL;
use leptos::config::LeptosOptions;
use leptos::prelude::*;
use leptos_axum::ResponseOptions;
use leptos_meta::Link;

use crate::clock;
use crate::manifest::{MACHINE, PROGRAMS, SONGS};
use crate::requests::Facts;
use crate::seo::Seo;
use crate::server::visitor;
use crate::terminal::{Terminal, Visit};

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
                         read, songs to listen to and doom to play."
            path="/tty"
        />
        <Needs/>

        <Terminal
            visit=Visit::Machine(MACHINE.read(&options.site_root))
            title="swagsh".to_owned()
            summary="A Linux shell I wrote in Rust, and this is the real one: a small Linux is \
                     starting in your browser to run it. It is about 4 MB, and what you do on \
                     it stays in your browser, where it is kept for the next time."
                .to_owned()
            facts=Facts {
                login: visitor::login(),
                uptime: clock::uptime_secs(),
                ..facts(&options)
            }
        />
    }
}

/// `audium`, for somebody who came for the music player and not for a shell.
#[component]
pub fn Audium() -> impl IntoView {
    let options = expect_context::<LeptosOptions>();

    view! {
        <Seo
            page="audium in the browser"
            description="Try audium, a music player for the terminal written in Rust, without \
                         installing it: a few songs to start with, and your own if you like, \
                         which never leave your browser."
            path="/audium"
        />
        <Needs/>

        <Terminal
            visit=Visit::Program("audium".to_owned())
            title="audium".to_owned()
            summary="A music player for the terminal that I wrote in Rust, running in your \
                     browser. It has a few songs to start with. The ones you add stay in your \
                     browser."
                .to_owned()
            facts=facts(&options)
        />
    }
}

/// What a program needs told, whichever page it is run from.
fn facts(options: &LeptosOptions) -> Facts {
    Facts {
        programs: PROGRAMS.read(&options.site_root),
        songs: SONGS.read(&options.site_root),
        ..Facts::default()
    }
}

/// What a page with a terminal on it asks for early.
#[component]
fn Needs() -> impl IntoView {
    let options = expect_context::<LeptosOptions>();

    view! {
        // The console font, because nothing here can be measured until it
        // lands. See main.css and viewport.rs.
        <Link
            rel="preload"
            href="/fonts/vga-2.woff2"
            as_="font"
            type_="font/woff2"
            crossorigin=""
        />

        // The wasm bundle, on the only pages with an island in them. In the
        // document shell it would be on every page, and it is most of what a
        // page weighs.
        <HydrationScripts options islands=true/>
    }
}
