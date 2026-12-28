//! Head metadata for the pages.
//!
//! The structured data is built here rather than kept in a JSON file so that
//! [`SITE_URL`] is the only place the domain is written. The old site spelled it
//! out twelve times across four schema files and they quietly went stale.

use leptos::prelude::*;
use leptos_meta::{Link, Meta, Title};

use crate::SITE_URL;

/// Pages that work but are not for search results. They say so in their head,
/// and the sitemap leaves them out; both read this.
pub const UNLISTED: &[&str] = &["/status", "/storage"];

/// The share image. The number goes up when the picture changes: everything
/// that shows one, Cloudflare included, caches it by its address.
const IMAGE: &str = "/og.png?v=2";

/// A page's title: whose site it is, then what the page is. Every page's, so
/// they read the same in a row of tabs.
#[must_use]
pub fn title(page: &str) -> String {
    format!("takashialpha · {page}")
}

/// Title, description, canonical and Open Graph.
///
/// `page` is what the page is, for [`title`], and `description` is its own
/// line, not the site's. `path` is where it lives, so its canonical link and
/// its card point at it rather than at the front page.
#[component]
pub fn Seo(page: &'static str, description: &'static str, path: &'static str) -> impl IntoView {
    let title = title(page);
    let url = crate::page_url(path);
    let image = format!("{SITE_URL}{IMAGE}");

    view! {
        <Title text=title.clone()/>
        <Meta name="description" content=description/>
        <Link rel="canonical" href=url.clone()/>
        {UNLISTED.contains(&path).then(|| view! { <Meta name="robots" content="noindex"/> })}

        <Meta property="og:type" content="website"/>
        <Meta property="og:site_name" content="takashialpha"/>
        <Meta property="og:locale" content="en_US"/>
        <Meta property="og:title" content=title.clone()/>
        <Meta property="og:description" content=description/>
        <Meta property="og:url" content=url/>
        <Meta property="og:image" content=image.clone()/>
        <Meta property="og:image:width" content="1200"/>
        <Meta property="og:image:height" content="630"/>
        <Meta property="og:image:type" content="image/png"/>
        <Meta property="og:image:alt" content="takashialpha, with the t_ logo"/>

        <Meta name="twitter:card" content="summary_large_image"/>
        <Meta name="twitter:title" content=title/>
        <Meta name="twitter:description" content=description/>
        <Meta name="twitter:image" content=image/>
    }
}

/// The schema.org graph: the person, and the site. The front page's alone,
/// since that is the page about both.
#[component]
pub fn Graph() -> impl IntoView {
    // The intro is prose from a text file, and it goes into the graph below as
    // a JSON string. A quote or a backslash in it would end the string early
    // and leave invalid markup that nothing here would notice.
    let quoted = crate::INTRO.replace('\\', "\\\\").replace('"', "\\\"");

    let json_ld = format!(
        r#"{{"@context":"https://schema.org","@graph":[
{{"@type":"Person","name":"takashialpha","url":"{SITE_URL}","jobTitle":"Systems Developer",
"description":"{quoted}",
"knowsAbout":["Rust","Linux","Systems programming","Terminal applications"],
"sameAs":["https://github.com/takashialpha","https://x.com/takashialphax","https://www.reddit.com/user/takashialpha"]}},
{{"@type":"WebSite","name":"takashialpha","url":"{SITE_URL}","inLanguage":"en"}}]}}"#
    );

    // `inner_html` keeps the JSON raw: script content is not HTML-decoded.
    view! { <script type="application/ld+json" inner_html=json_ld></script> }
}
