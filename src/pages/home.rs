//! The front page: who this is, the ways in, and a feed.
//!
//! The terminal is the big way in; the rest are cards. One that is not ready
//! yet is listed already and says so, rather than being a link that goes
//! nowhere.
//!
//! The feed is what is going on, read off things rather than posted: numbers
//! from GitHub, and some ASCII art, read off the server's disk.
//! An item with nothing to show is left out, not shown empty.

use leptos::prelude::*;

use super::TextFont;
use crate::seo::{Graph, Seo};
use crate::server::{art, github};

/// Somewhere else at takashialpha.com.
struct Place {
    name: &'static str,
    summary: &'static str,
    /// `None` until it exists.
    href: Option<&'static str>,
}

const PLACES: &[Place] = &[
    Place {
        name: "resume",
        summary: "the resume, to read or to print",
        href: Some("/resume"),
    },
    Place {
        name: "status",
        summary: "how everything here is doing",
        href: Some("/status"),
    },
];

#[component]
pub fn Home() -> impl IntoView {
    view! {
        <Seo page="systems software in Rust and Linux" description=crate::INTRO path="/"/>
        <Graph/>
        <TextFont/>

        <main class="page home">
            <header class="hero">
                <h1>"takashialpha"</h1>
                <p class="intro">{crate::INTRO}</p>
            </header>

            <a class="door" href="/tty">
                <span class="door-name">"try swagsh"</span>
                <span class="door-summary">"my Linux shell, written in Rust, running for real in your browser"</span>
            </a>

            <ul class="places">
                {PLACES.iter().map(|place| view! { <li>{card(place)}</li> }).collect_view()}
            </ul>

            <section class="feed">{github()}{art()}</section>

            <footer class="foot">
                <a href="https://github.com/takashialpha" target="_blank" rel="noreferrer">
                    "github"
                </a>
                <a
                    href="https://github.com/takashialpha/webpages"
                    target="_blank"
                    rel="noreferrer"
                >
                    "source"
                </a>
            </footer>
        </main>
    }
}

/// A place as a card: a link when it exists, a promise when it does not.
fn card(place: &Place) -> AnyView {
    place.href.map_or_else(
        || {
            view! {
                <div class="card soon">
                    <span class="card-name">{place.name}</span>
                    <span class="card-summary">{place.summary}</span>
                    <span class="badge">"soon"</span>
                </div>
            }
            .into_any()
        },
        |href| {
            view! {
                <a class="card" href=href>
                    <span class="card-name">{place.name}</span>
                    <span class="card-summary">{place.summary}</span>
                </a>
            }
            .into_any()
        },
    )
}

/// The GitHub numbers, once GitHub has given them. See `crate::server::github`.
fn github() -> Option<impl IntoView> {
    let github::Stats {
        commits: Some(commits),
        stars: Some(stars),
        ..
    } = github::stats()
    else {
        return None;
    };
    Some(view! {
        <article class="item github">
            <h2>
                <a href="https://github.com/takashialpha" target="_blank" rel="noreferrer">
                    "github"
                </a>
            </h2>
            <div class="stats">
                <p class="stat">
                    <span class="stat-number">{commits}</span>
                    <span class="stat-label">"commits, past year"</span>
                </p>
                <p class="stat">
                    <span class="stat-number">{stars}</span>
                    <span class="stat-label">"stars on pinned repos"</span>
                </p>
            </div>
        </article>
    })
}

/// The art, when the server has it. One that cannot be read is only left
/// out: it is decoration, not something to report.
fn art() -> Option<impl IntoView> {
    let art = art::read()
        .ok()
        .flatten()
        .filter(|art| !art.trim().is_empty())?;
    let cols = art.lines().map(|line| line.chars().count()).max()?;
    Some(view! {
        <article class="item art">
            <h2>"ascii art"</h2>
            <p class="item-note">"some ascii art by me."</p>
            // One picture, not rows of punctuation to be read out. The columns
            // are what main.css sizes it by, to fit whatever screen it is on.
            <pre
                class="screen-art"
                role="img"
                aria-label="a picture drawn in text characters"
                style=format!("--cols: {cols}")
            >
                {art}
            </pre>
        </article>
    })
}
