//! The pages, one module each. Which path is which is said once, in `app.rs`.
//!
//! All of them are rendered by the server and stay its markup. The terminals are
//! pages like the others: [`Swagsh`] and [`Audium`] are routes, and what they show
//! is the `terminal` module, an island. The other one is a button on [`Storage`].

mod audium;
mod home;
mod not_found;
mod resume;
mod status;
mod storage;
mod swagsh;

use leptos::config::LeptosOptions;
use leptos::prelude::*;
use leptos_meta::Link;

pub use audium::Audium;
pub use home::Home;
pub use not_found::NotFound;
pub use resume::Resume;
pub use status::Status;
pub use storage::Storage;
pub use swagsh::Swagsh;

/// Asks for the text face early, on the pages set in it. Only the regular
/// weight: it is what nearly everything is set in, and the other one can land a
/// moment later without anything moving. See main.css.
#[component]
fn TextFont() -> impl IntoView {
    view! {
        <Link
            rel="preload"
            href="/fonts/fira-sans-400.woff2"
            as_="font"
            type_="font/woff2"
            crossorigin=""
        />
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
