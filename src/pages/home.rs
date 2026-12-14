//! The front page: who this is, the ways in, and a feed.
//!
//! The terminal is the big way in; the rest are cards. One that is not ready
//! yet is listed already and says so, rather than being a link that goes
//! nowhere.
//!
//! The feed is what is going on, read off things rather than posted: numbers
//! from GitHub, and the wall as visitors left it, read off the server's disk.
//! An item with nothing to show is left out, not shown empty.

use leptos::prelude::*;

use super::TextFont;
use crate::seo::Seo;
use crate::server::{github, wall};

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
        <Seo title="takashialpha" path="/"/>
        <TextFont/>

        <main class="page home">
            <header class="hero">
                <h1>"takashialpha"</h1>
                <p class="intro">{crate::INTRO}</p>
            </header>

            <a class="door" href="/tty">
                <span class="door-name">"enter the terminal"</span>
                <span class="door-summary">"a tty in the browser, with things to read and run"</span>
            </a>

            <ul class="places">
                {PLACES.iter().map(|place| view! { <li>{card(place)}</li> }).collect_view()}
            </ul>

            <section class="feed">{github()}{wall()}</section>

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
                    <span class="stat-label">"commits, all time"</span>
                </p>
                <p class="stat">
                    <span class="stat-number">{stars}</span>
                    <span class="stat-label">"stars on pinned repos"</span>
                </p>
            </div>
        </article>
    })
}

/// The wall, to read, when the server has the archive. A broken one is for
/// the status page to report; here it is only left out.
fn wall() -> Option<impl IntoView> {
    let board = wall::read().ok().flatten()?;
    let written = board.written();
    Some(view! {
        <article class="item wall">
            <h2>"the wall"</h2>
            <p class="item-note">
                "visitors wrote on it one character at a time, " {written}
                " cells of it. it closed in december 2026, and this is how they left it."
            </p>
            <figure class="board" aria-label="the wall, 80 by 24">
                <div class="ruler" aria-hidden="true">
                    {ruler()}
                </div>
                <pre>{board.into_rows().into_iter().map(|row| view! { <div>{cells(&row)}</div> }).collect_view()}</pre>
            </figure>
        </article>
    })
}

/// Column numbers along the top, every ten, the way the board was addressed.
fn ruler() -> String {
    (0..wall::COLS)
        .map(|column| {
            if column % 10 == 0 {
                char::from_digit(u32::try_from(column / 10).unwrap_or_default(), 10).unwrap_or(' ')
            } else if column % 5 == 0 {
                '\''
            } else {
                ' '
            }
        })
        .collect()
}

/// A row as runs: what was written, bright, and the cells nobody touched,
/// dotted so the grid shows.
fn cells(row: &[char]) -> impl IntoView + use<> {
    let mut runs: Vec<(bool, String)> = Vec::new();
    for cell in row {
        let blank = *cell == ' ';
        let shown = if blank { '\u{b7}' } else { *cell };
        match runs.last_mut() {
            Some((run_blank, text)) if *run_blank == blank => text.push(shown),
            _ => runs.push((blank, shown.to_string())),
        }
    }
    runs.into_iter()
        .map(
            |(blank, text)| view! { <span class=if blank { "blank" } else { "ink" }>{text}</span> },
        )
        .collect_view()
}
