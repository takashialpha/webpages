//! Time: the server's clock, and in the browser how long the page has been open.
//!
//! What the server says about itself, it says with its own clock. The browser
//! is told the server's uptime once, when the page is rendered, and only
//! measures how long ago that was, so its answer does not depend on whether the
//! visitor's clock is right.

/// Milliseconds since the unix epoch, UTC.
#[cfg(not(feature = "hydrate"))]
#[must_use]
pub fn now_millis() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};

    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(0))
}

/// Seconds this process has been up.
///
/// Pinned by the first call, which the server makes at startup, so this is the
/// process's life and not the machine's. `Instant` only counts up, so putting
/// the wall clock back cannot move it.
#[cfg(not(feature = "hydrate"))]
#[must_use]
pub fn uptime_secs() -> i64 {
    use std::sync::OnceLock;
    use std::time::Instant;

    static START: OnceLock<Instant> = OnceLock::new();
    i64::try_from(START.get_or_init(Instant::now).elapsed().as_secs()).unwrap_or(i64::MAX)
}

/// Milliseconds since this page was rendered.
///
/// `performance.now()` only counts up and keeps running in a background tab,
/// unlike an interval, which browsers throttle and which would undercount.
#[cfg(feature = "hydrate")]
#[must_use]
pub fn since_load_millis() -> f64 {
    leptos::prelude::window()
        .performance()
        .map_or(0.0, |performance| performance.now())
}

/// Milliseconds since the unix epoch, by the visitor's own clock: what a
/// program that asks for the time is told.
#[cfg(feature = "hydrate")]
#[expect(
    clippy::cast_possible_truncation,
    reason = "a date that does not fit is not one"
)]
#[must_use]
pub fn now_millis() -> i64 {
    js_sys::Date::now() as i64
}

/// `4 days, 2:11`, the way `uptime` says it.
#[must_use]
pub fn format_duration(secs: i64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3600;
    let minutes = (secs % 3600) / 60;

    let clock = format!("{hours}:{minutes:02}");
    match days {
        0 => clock,
        1 => format!("1 day, {clock}"),
        _ => format!("{days} days, {clock}"),
    }
}

/// `Tue Aug 25 21:33:24 UTC 2026`, the way `date -u` prints it.
#[cfg(not(feature = "hydrate"))]
#[must_use]
pub fn format_utc(millis: i64) -> String {
    // Const-evaluated by the macro, so nothing parses this at runtime.
    let shape = time::macros::format_description!(
        "[weekday repr:short] [month repr:short] [day padding:space] \
         [hour]:[minute]:[second] UTC [year]"
    );

    time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(millis) * 1_000_000)
        .unwrap_or(time::OffsetDateTime::UNIX_EPOCH)
        .format(shape)
        .unwrap_or_default()
}

/// The server has no page to have been open and never runs a frame.
#[cfg(not(feature = "hydrate"))]
#[must_use]
pub const fn since_load_millis() -> f64 {
    0.0
}

/// The same, in seconds.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a page open for 10^9 years is not a case worth handling"
)]
#[must_use]
pub fn since_load_secs() -> i64 {
    (since_load_millis() / 1000.0) as i64
}
