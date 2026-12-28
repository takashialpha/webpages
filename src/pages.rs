//! The pages, one module each. Which path is which is said once, in `app.rs`.
//!
//! All of them are rendered by the server and stay its markup. The terminal is
//! a page like the others: [`Tty`] is the route, and what it shows is the
//! `terminal` module, an island. The other one is a button on [`Storage`].

mod home;
mod not_found;
mod resume;
mod status;
mod storage;
mod tty;

use leptos::prelude::*;
use leptos_meta::Link;

pub use home::Home;
pub use not_found::NotFound;
pub use resume::Resume;
pub use status::Status;
pub use storage::Storage;
pub use tty::{Audium, Tty};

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
