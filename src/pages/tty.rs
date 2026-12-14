//! The terminal, as a page of its own.

use leptos::prelude::*;
use leptos_meta::Link;

use crate::seo::Seo;
use crate::terminal::Terminal;

#[component]
pub fn Tty() -> impl IntoView {
    view! {
        <Seo title="takashialpha: tty" path="/tty"/>
        // The console font, asked for early because nothing here can be
        // measured until it lands. See main.css and viewport.rs.
        <Link
            rel="preload"
            href="/fonts/vga.woff2"
            as_="font"
            type_="font/woff2"
            crossorigin=""
        />

        <Terminal/>
    }
}
