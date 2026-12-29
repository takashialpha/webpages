//! `/audium`: the music player, in a terminal with no shell and no machine.

use leptos::config::LeptosOptions;
use leptos::prelude::*;

use super::Needs;
use crate::manifest::{PROGRAMS, SONGS};
use crate::requests::Facts;
use crate::seo::Seo;
use crate::terminal::{Terminal, Visit};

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
            facts=Facts {
                programs: PROGRAMS.read(&options.site_root),
                songs: SONGS.read(&options.site_root),
                ..Facts::default()
            }
        />
    }
}
