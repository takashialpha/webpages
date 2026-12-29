//! The front page: who this is, the ways in, and a feed.
//!
//! A card each, one under the other. What can be tried comes first, in a colour
//! of its own.
//!
//! The feed is what is going on, read off things rather than posted: the last
//! releases and some numbers from GitHub, and at the end some ASCII art, read
//! off the server's disk. An item with nothing to show is left out, not shown
//! empty. The one that is written is the one that asks for something.

use leptos::config::LeptosOptions;
use leptos::prelude::*;

use super::TextFont;
use crate::clock;
use crate::resume::RESUME;
use crate::seo::{Graph, Seo};
use crate::server::diagnosis::{diagnose, overall};
use crate::server::{art, github};

/// What a project's repository is under.
const GITHUB: &str = "https://github.com/";

/// Where to give. The same place the `FUNDING.yaml` in each repository says.
const SPONSOR: &str = "https://github.com/sponsors/takashialpha";

/// Something to try, which runs right there.
struct Door {
    name: &'static str,
    summary: &'static str,
    note: &'static str,
    href: &'static str,
    /// A character of the console font.
    icon: &'static str,
    /// Its own colour, by the class that sets it.
    class: &'static str,
}

const DOORS: &[Door] = &[
    Door {
        name: "try swagsh",
        summary: "my Linux shell, written in Rust, running for real in your browser",
        note: "a whole small Linux, about 4 MB",
        href: "/swagsh",
        icon: "$",
        class: "door",
    },
    Door {
        name: "try audium",
        summary: "my terminal music player, with a few songs to start with",
        note: "about 1 MB, best with a keyboard",
        href: "/audium",
        icon: "♪",
        class: "door audium",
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

            <ul class="cards">
                {DOORS.iter().map(|way| view! { <li>{door(way)}</li> }).collect_view()}
                <li>{resume()}</li>
                <li>{status()}</li>
            </ul>

            <section class="feed">{releases()} {support()} {numbers()} {art()}</section>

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
                <a href=SPONSOR target="_blank" rel="noreferrer">
                    "sponsor"
                </a>
                <a href="/storage">"storage"</a>
                <a href="/NOTICE.txt">"licenses"</a>
            </footer>
        </main>
    }
}

fn door(door: &Door) -> impl IntoView {
    view! {
        <a class=format!("card {}", door.class) href=door.href>
            <span class="card-icon" aria-hidden="true">
                {door.icon}
            </span>
            <span class="card-body">
                <span class="card-name">{door.name}</span>
                <span>{door.summary}</span>
                <span class="card-note">{door.note}</span>
            </span>
        </a>
    }
}

/// The resume, by its own first line and what it is about.
fn resume() -> impl IntoView {
    view! {
        <a class="card" href="/resume">
            <span class="card-icon" aria-hidden="true">
                "¶"
            </span>
            <span class="card-body">
                <span class="card-name">"resume"</span>
                <span>{RESUME.headline}</span>
                <span class="card-note">"to read, or to save as a pdf"</span>
            </span>
        </a>
    }
}

/// What the status page would say, in a line.
fn status() -> impl IntoView {
    let health = overall(&diagnose(&expect_context::<LeptosOptions>()));
    view! {
        <a class=format!("card {}", health.class()) href="/status">
            <span class="card-icon" aria-hidden="true">
                <span class="dot"></span>
            </span>
            <span class="card-body">
                <span class="card-name">"status"</span>
                <span>{health.summary()}</span>
                <span class="card-note">
                    "up " {clock::format_duration(clock::uptime_secs())} ", build "
                    {crate::short_build()}
                </span>
            </span>
        </a>
    }
}

/// The last release of each project, once GitHub has said. What a project is
/// comes from the resume, so it is described once.
fn releases() -> Option<impl IntoView> {
    let releases = github::stats().releases;
    (!releases.is_empty()).then(|| {
        view! {
            <article class="item">
                <h2>"latest releases"</h2>
                <ul class="releases">{releases.into_iter().map(release).collect_view()}</ul>
            </article>
        }
    })
}

fn release(release: github::Release) -> impl IntoView {
    let name = release.name();
    let summary = RESUME
        .projects
        .iter()
        .find(|project| {
            project.href.and_then(|href| href.strip_prefix(GITHUB)) == Some(release.repo)
        })
        .map(|project| project.summary);
    view! {
        <li class="release">
            <a class="release-name" href=release.url target="_blank" rel="noreferrer">
                {name}
                " "
                {release.version}
            </a>
            <time class="release-date" datetime=release.date.clone()>
                {release.date.clone()}
            </time>
            <span class="release-summary">{summary}</span>
        </li>
    }
}

/// Asking, in as many words. It goes beside the work it is for, and not next to
/// the art, which is not what anybody would be giving to.
fn support() -> impl IntoView {
    view! {
        <article class="item support">
            <h2>"support my work"</h2>
            <p>
                "swagsh, audium and this site are free and open source. if you use them, or just \
                 like that they exist, please consider a donation: it helps me keep working on \
                 them."
            </p>
            <a class="button" href=SPONSOR target="_blank" rel="noreferrer">
                "donate on github sponsors"
            </a>
        </article>
    }
}

/// The GitHub numbers, once GitHub has given them. See `crate::server::github`.
fn numbers() -> Option<impl IntoView> {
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
