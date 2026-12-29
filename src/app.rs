//! The document the server renders, and which page goes where in it.

use leptos::prelude::*;
use leptos_meta::{HashedStylesheet, Link, MetaTags, provide_meta_context};
use leptos_router::components::{Route, Router, Routes};
use leptos_router::path;

use crate::pages::{Audium, Home, NotFound, Resume, Status, Storage, Swagsh};

#[must_use]
pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="en">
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
                // href cannot be written out. The wasm bundle is not here: only
                // a terminal needs it, so only those pages ask for it. See pages.rs.
                <HashedStylesheet options id="leptos"/>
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
        // For search results, which want one larger than 48 pixels.
        <Link rel="icon" type_="image/png" sizes="192x192" href="/android-chrome-192x192.png"/>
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
                <Route path=path!("/swagsh") view=Swagsh/>
                <Route path=path!("/audium") view=Audium/>
                <Route path=path!("/resume") view=Resume/>
                <Route path=path!("/status") view=Status/>
                <Route path=path!("/storage") view=Storage/>
            </Routes>
        </Router>
    }
}
