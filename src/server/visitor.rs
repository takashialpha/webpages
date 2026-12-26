//! Who is asking, for the terminal's login line.

use std::net::IpAddr;

use axum::http::request::Parts;
use leptos::prelude::use_context;

use crate::clock;

/// `Last login: <now> from <address>`, the way sshd greets you.
///
/// This login, since nothing is stored to know an earlier one by. `None` when
/// there is no saying where the visitor is, as in a local run with no proxy.
pub fn login() -> Option<String> {
    let now = clock::format_utc(clock::now_millis());
    address().map(|address| format!("Last login: {now} from {address}"))
}

/// The visitor's public address, which only Cloudflare sees: to the proxy the
/// visitor is Cloudflare, and to this server it is the proxy.
///
/// A header is whatever its sender says, so this is for showing people their
/// own address and not for deciding anything. Parsed, so that what goes on the
/// page is an address and nothing else.
fn address() -> Option<IpAddr> {
    use_context::<Parts>()?
        .headers
        .get("cf-connecting-ip")?
        .to_str()
        .ok()?
        .parse()
        .ok()
}
