//! The front page: who this is, the ways in, and a feed.
//!
//! What can be tried is a big door each; the rest are cards.
//!
//! The feed is what is going on, read off things rather than posted: the last
//! releases and some numbers from GitHub, and at the end some ASCII art, read
//! off the server's disk. An item with nothing to show is left out, not shown
//! empty. The one that is written is the one that asks for something.

use leptos::prelude::*;

use super::TextFont;
use crate::resume::RESUME;
use crate::seo::{Graph, Seo};
use crate::server::{art, github};

/// What a project's repository is under.
const GITHUB: &str = "https://github.com/";

/// Where to give. The same place the `FUNDING.yaml` in each repository says.
const SPONSOR: &str = "https://github.com/sponsors/takashialpha";

/// Somewhere else at takashialpha.com.
struct Place {
    name: &'static str,
    summary: &'static str,
    href: &'static str,
}

/// What there is to try, and it runs right there.
const DOORS: &[Place] = &[
    Place {
        name: "try swagsh",
        summary: "my Linux shell, on a real Linux in your browser",
        href: "/tty",
    },
    Place {
        name: "try audium",
        summary: "my terminal music player, with a few songs to start with",
        href: "/audium",
    },
];

const PLACES: &[Place] = &[
    Place {
        name: "resume",
        summary: "the resume, to read or to print",
        href: "/resume",
    },
    Place {
        name: "status",
        summary: "how everything here is doing",
        href: "/status",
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

            <ul class="doors">{DOORS.iter().map(door).collect_view()}</ul>

            <ul class="places">{PLACES.iter().map(card).collect_view()}</ul>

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
                <a href="/NOTICE.txt">"licenses"</a>
            </footer>
        </main>
    }
}

fn door(place: &Place) -> impl IntoView {
    view! {
        <li>
            <a class="door" href=place.href>
                <span class="door-name">{place.name}</span>
                <span class="door-summary">{place.summary}</span>
            </a>
        </li>
    }
}

fn card(place: &Place) -> impl IntoView {
    view! {
        <li>
            <a class="card" href=place.href>
                <span class="card-name">{place.name}</span>
                <span class="card-summary">{place.summary}</span>
            </a>
        </li>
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
