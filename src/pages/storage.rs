//! `/storage`: what the browser keeps for the site, and a button to have each of
//! them deleted.
//!
//! A page and not a command in the tty, because it has to work without one:
//! audium has a page of its own and no shell, and a file that is kept can be one
//! that stops the shell from starting.

use leptos::config::LeptosOptions;
use leptos::prelude::*;

use super::TextFont;
use crate::kept::{Kept, Reset};
use crate::seo::Seo;

const KEPT: &[(Kept, &str, &str)] = &[
    (
        Kept::Home,
        "swagsh",
        "the files in the home directory of its machine: yours, its settings and its history, \
         and doom's saved games",
    ),
    (
        Kept::Audium,
        "audium",
        "the songs you added, your playlists and edits, and its settings",
    ),
];

#[component]
pub fn Storage() -> impl IntoView {
    let options = expect_context::<LeptosOptions>();

    view! {
        <Seo
            page="storage"
            description="What takashialpha.com keeps in your browser between visits, and how to \
                         delete it."
            path="/storage"
        />
        <TextFont/>
        <HydrationScripts options islands=true/>

        <main class="page storage">
            <nav class="bar">
                <a class="home" href="/">
                    "takashialpha.com"
                </a>
            </nav>

            <header>
                <h1>"storage"</h1>
                <p>
                    "what you do in the terminal is kept in this browser, so it is there the next \
                     time. none of it is ever sent anywhere. close the tabs it is open in before \
                     you reset it, or they will keep it again."
                </p>
            </header>

            <ul class="kept">
                {KEPT
                    .iter()
                    .map(|(what, name, summary)| {
                        view! {
                            <li>
                                <h2>{*name}</h2>
                                <p>{*summary}</p>
                                <Reset what=*what/>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        </main>
    }
}
