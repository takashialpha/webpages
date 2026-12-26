//! The login screen: what the box is, what it runs, and how to start.

use leptos::prelude::*;

use crate::{short_build, uname};

/// The login banner. Rendered by the server, so it is what a crawler or a
/// visitor without JavaScript sees of the terminal.
#[component]
pub fn Banner(children: Children) -> impl IntoView {
    view! {
        <div class="banner">
            <h1 class="line">"takashialpha: a tty in the browser"</h1>
            <p class="line dim">{uname()}</p>
            <p class="line">""</p>
            // A motd says what the box runs, which is the natural place to
            // credit the work this is built on.
            <p class="line">
                <span class="dim">" * built with: "</span>
                <a href="https://leptos.dev" target="_blank" rel="noreferrer">"leptos"</a>
                <span class="dim">" and "</span>
                <a
                    href="https://github.com/tokio-rs/axum"
                    target="_blank"
                    rel="noreferrer"
                >
                    "axum"
                </a>
                <span class="dim">", in rust"</span>
            </p>
            <p class="line">
                <span class="dim">" * build:      "</span>
                <span class="accent">{short_build()}</span>
            </p>
            <p class="line">
                <span class="dim">" * front page: "</span>
                <a href="/">"takashialpha.com"</a>
            </p>
            <p class="line">""</p>
            // Who this is was said on the front page, the way into here. The
            // banner only says what the box is and where to start.
            <p class="line dim">
                "type " <span class="accent">"help"</span> " for the command list, or "
                <span class="accent">"cat README.md"</span> " to start reading."
            </p>
            <p class="line">""</p>
            // Last, right above the prompt, where ssh puts it.
            {children()}
        </div>
    }
}
