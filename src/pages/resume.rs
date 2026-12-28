//! The resume, laid out to be read on a screen and printed to paper.
//!
//! The same markup does both; main.css switches between them. See
//! `crate::resume` for the words.

use leptos::prelude::*;

use super::TextFont;
use crate::resume::{Entry, RESUME};
use crate::seo::Seo;

#[component]
pub fn Resume() -> impl IntoView {
    let resume = &RESUME;

    view! {
        // Also the name a browser gives the PDF.
        <Seo
            page="resume"
            description="Resume of takashialpha, systems software developer: Rust and Linux \
                         projects, open-source contributions, skills and current focus."
            path="/resume"
        />
        <TextFont/>

        <main class="page resume">
            // Screen only: paper has no front page to go back to.
            <nav class="bar">
                <a class="home" href="/">
                    "takashialpha.com"
                </a>
                // This page, printed by `just pdf`, because every browser
                // prints one its own way. Another address with every build, or
                // the last one would be kept for a month.
                <a
                    class="button"
                    href=format!("/resume.pdf?v={}", crate::short_build())
                    download="takashialpha-resume.pdf"
                >
                    "download pdf"
                </a>
            </nav>

            <header>
                <h1>{resume.name}</h1>
                <p class="headline">{resume.headline}</p>
                <p class="contact">
                    {resume
                        .contact
                        .iter()
                        .map(|link| view! { <a href=link.href>{link.label}</a> })
                        .collect_view()}
                </p>
            </header>

            <section>
                <h2>"summary"</h2>
                <p>{resume.summary}</p>
            </section>

            <section>
                <h2>"projects"</h2>
                <Entries entries=resume.projects/>
                <p class="more">
                    <a href=resume.more_projects.href>{resume.more_projects.label}</a>
                </p>
            </section>

            <section>
                <h2>"open-source contributions"</h2>
                <Entries entries=resume.contributions/>
            </section>

            <section>
                <h2>"skills"</h2>
                <Entries entries=resume.skills/>
            </section>

            <section>
                <h2>"current focus"</h2>
                <ul class="focus">
                    {resume.focus.iter().map(|item| view! { <li>{*item}</li> }).collect_view()}
                </ul>
            </section>
        </main>
    }
}

/// Names down the left, what they are beside them. A list of terms is what
/// this is, so it is marked up as one.
#[component]
fn Entries(entries: &'static [Entry]) -> impl IntoView {
    view! {
        <dl class="entries">
            {entries
                .iter()
                .map(|entry| {
                    view! {
                        <dt>
                            {entry
                                .href
                                .map_or_else(
                                    || entry.name.into_any(),
                                    |href| view! { <a href=href>{entry.name}</a> }.into_any(),
                                )}
                        </dt>
                        <dd>{entry.summary}</dd>
                    }
                })
                .collect_view()}
        </dl>
    }
}
