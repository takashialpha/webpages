//! The document the server renders, and which page goes where in it.

use leptos::prelude::*;
use leptos_meta::{HashedStylesheet, Link, MetaTags, provide_meta_context};
use leptos_router::components::{Route, Router, Routes};
use leptos_router::path;

use crate::pages::{Home, NotFound, Resume, Status, Tty};
use crate::{clock, theme, uname};

#[must_use]
pub fn shell(options: LeptosOptions) -> impl IntoView {
    // Read before the view moves `options` into it.
    let programs = crate::program::manifest(&options.site_root);

    view! {
        <!DOCTYPE html>
        <html
            lang="en"
            data-uname=uname()
            // The programs' hashed filenames, which the build worked out and
            // the browser has no other way to know. See program.rs.
            data-programs=programs
            // The server's clock, which the browser carries forward rather than
            // consulting its own. See clock.rs.
            data-time=clock::now_millis().to_string()
            data-uptime=clock::uptime_secs().to_string()
            data-theme=theme::DEFAULT
        >
            <head>
                <meta charset="utf-8"/>
                // `interactive-widget` is what keeps the on-screen keyboard
                // off the key row. By default a keyboard shrinks only the
                // visual viewport, so a fixed element stays pinned to the
                // bottom of the layout one, behind the keys. Resizing the
                // content shrinks the layout viewport too, which is also what
                // makes `100dvh` mean the part of the screen you can see.
                <meta
                    name="viewport"
                    content="width=device-width, initial-scale=1, interactive-widget=resizes-content"
                />
                <meta name="theme-color" content="#000000"/>
                <AutoReload options=options.clone()/>
                // Looks the hashed stylesheet name up in `hash.txt`, so the
                // href cannot be written out. Before the hydration scripts, so
                // the CSS request goes out first.
                <HashedStylesheet options=options.clone() id="leptos"/>
                <HydrationScripts options islands=true/>
                <MetaTags/>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

    view! {
        <Link rel="icon" type_="image/x-icon" href="/favicon.ico"/>
        <Link rel="icon" type_="image/png" sizes="32x32" href="/favicon-32x32.png"/>
        <Link rel="icon" type_="image/png" sizes="16x16" href="/favicon-16x16.png"/>
        <Link rel="apple-touch-icon" sizes="180x180" href="/apple-touch-icon.png"/>
        <Link rel="manifest" href="/site.webmanifest"/>

        // Every page the site has. The server serves exactly these and the
        // sitemap lists exactly these, both read from here; anything else is
        // the fallback, with a 404 status.
        <Router>
            <Routes fallback=NotFound>
                <Route path=path!("/") view=Home/>
                <Route path=path!("/tty") view=Tty/>
                <Route path=path!("/resume") view=Resume/>
                <Route path=path!("/status") view=Status/>
            </Routes>
        </Router>
    }
}
