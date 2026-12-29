//! `/swagsh`: the shell, to be tried, on a machine of its own.

use axum::http::HeaderValue;
use axum::http::header::CACHE_CONTROL;
use leptos::config::LeptosOptions;
use leptos::prelude::*;
use leptos_axum::ResponseOptions;

use super::Needs;
use crate::manifest::{MACHINE, PROGRAMS};
use crate::requests::Facts;
use crate::seo::Seo;
use crate::server::visitor;
use crate::terminal::{Terminal, Visit};

#[component]
pub fn Swagsh() -> impl IntoView {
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
                         real shell on a real Linux, running in your browser, with lua to \
                         write in and doom to play."
            path="/swagsh"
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
                programs: PROGRAMS.read(&options.site_root),
                ..Facts::default()
            }
        />
    }
}
