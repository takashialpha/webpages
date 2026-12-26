//! `/status`: what runs at takashialpha.com, and what this server finds when
//! it checks itself.
//!
//! It is also the health check. It answers 503 when a check finds the site
//! broken, so a deploy script or a monitor need only look at the status code,
//! and it is never cached, since it is about the moment it was asked.

use axum::http::header::CACHE_CONTROL;
use axum::http::{HeaderValue, StatusCode};
use leptos::config::LeptosOptions;
use leptos::prelude::*;
use leptos_axum::ResponseOptions;

use super::TextFont;
use crate::clock;
use crate::seo::Seo;
use crate::server::diagnosis::{Finding, Health, diagnose, overall};
use crate::status::{Check, SERVICES, Service};

#[component]
pub fn Status() -> impl IntoView {
    let findings = diagnose(&expect_context::<LeptosOptions>());
    let health = overall(&findings);

    if let Some(response) = use_context::<ResponseOptions>() {
        response.insert_header(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        if health == Health::Down {
            response.set_status(StatusCode::SERVICE_UNAVAILABLE);
        }
    }

    let summary = match health {
        Health::Ok => "everything is working",
        Health::Degraded => "working, with something missing",
        Health::Down => "broken",
    };

    view! {
        <Seo
            page="status"
            description="What runs at takashialpha.com, how long it has been up, and what the \
                         server finds when it checks itself."
            path="/status"
        />
        <TextFont/>

        <main class="page status">
            <nav class="bar">
                <a class="home" href="/">
                    "takashialpha.com"
                </a>
            </nav>

            <header>
                <h1>"status"</h1>
                <p class=format!("overall {}", class(health))>
                    <span class="dot"></span>
                    {summary}
                </p>
                <p class="checked">"checked " {clock::format_utc(clock::now_millis())}</p>
            </header>

            <section>
                <h2>"services"</h2>
                <ul class="services">
                    {SERVICES.iter().map(|service| view! { <li>{service_card(service)}</li> }).collect_view()}
                </ul>
            </section>

            <section>
                <h2>"checks"</h2>
                <ul class="checks">{findings.into_iter().map(check).collect_view()}</ul>
            </section>
        </main>
    }
}

/// A service, what it is, and what its check says about it.
fn service_card(service: &Service) -> impl IntoView {
    let facts = match service.check {
        // Answering this page is the check, so it is up, and the server can
        // say for how long and what it is running.
        Check::Itself => {
            let uptime = clock::uptime_secs();
            let started = clock::now_millis() - uptime * 1000;
            view! {
                <dt>"up"</dt>
                <dd>{clock::format_duration(uptime)}</dd>
                <dt>"since"</dt>
                <dd>{clock::format_utc(started)}</dd>
                <dt>"build"</dt>
                <dd>{build()}</dd>
            }
        }
    };

    view! {
        <article class="service">
            <p class="service-head ok">
                <span class="dot"></span>
                <span class="service-name">{service.name}</span>
                <a href=format!("https://{}", service.address)>{service.address}</a>
            </p>
            <p class="service-summary">{service.summary}</p>
            <dl class="facts">{facts}</dl>
        </article>
    }
}

/// The commit, linked when there is one: a local build has none.
fn build() -> AnyView {
    if crate::BUILD == "dev" {
        crate::BUILD.into_any()
    } else {
        view! {
            <a href=format!(
                "https://github.com/takashialpha/webpages/commit/{}",
                crate::BUILD,
            )>{crate::short_build()}</a>
        }
        .into_any()
    }
}

fn check(finding: Finding) -> impl IntoView {
    view! {
        <li class=format!("check {}", class(finding.health))>
            <span class="dot"></span>
            <span class="check-name">{finding.name}</span>
            <span class="check-state">{word(finding.health)}</span>
            <span class="check-detail">{finding.detail}</span>
        </li>
    }
}

/// The state in a word, so the dot's colour is never the only way to tell.
const fn word(health: Health) -> &'static str {
    match health {
        Health::Ok => "ok",
        Health::Degraded => "degraded",
        Health::Down => "failing",
    }
}

const fn class(health: Health) -> &'static str {
    match health {
        Health::Ok => "ok",
        Health::Degraded => "degraded",
        Health::Down => "down",
    }
}
