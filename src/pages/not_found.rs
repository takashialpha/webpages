//! What any path that is not a page gets.
//!
//! The server sends it with a 404 status; the router shows the same thing when
//! a link inside the site goes nowhere.

use leptos::prelude::*;
use leptos_meta::{Meta, Title};
use leptos_router::hooks::use_location;

use super::TextFont;
use crate::seo::title;

#[component]
pub fn NotFound() -> impl IntoView {
    let path = use_location().pathname;

    view! {
        <Title text=title("not found")/>
        // A 404 already keeps it out of an index. This says so to anything
        // that reads the page and not the status.
        <Meta name="robots" content="noindex"/>
        <TextFont/>

        <main class="page missing">
            <p class="code">"404"</p>
            <h1>"couldn't find"</h1>
            <p class="path">{move || path.get()}</p>
            <a class="back" href="/">
                "back to the front page"
            </a>
        </main>
    }
}
