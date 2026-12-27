//! What the front page says about GitHub, asked of GitHub a few times a day:
//! the past year's commit count and the stars on the pinned repositories.
//!
//! Both are asked for without a token, and both as searches: those are limited
//! by the minute, where everything else shares sixty calls an hour that a few
//! restarts would use up. The commit search counts what an author
//! has on the default branches of public repositories. Pins are not in the
//! REST API at all, only in GraphQL, which wants a token, so the pinned
//! repositories are listed here and this list is the one to keep in step with
//! the profile.
//!
//! A round that fails keeps the numbers from the last one that worked; until
//! one has, there are none, and the page leaves them out rather than show a
//! number that is not one.

use std::error::Error;
use std::sync::RwLock;
use std::time::Duration;

use serde_json::Value;
use tracing::{info, warn};

const API: &str = "https://api.github.com";
const PINNED: &[&str] = &[
    "takashialpha/audium",
    "takashialpha/swagsh",
    "takashialpha/webpages",
    "carboxyl-rs/carboxyl",
];

/// How far back the commit count goes: a rolling year, the way the profile's own
/// graph counts, so it does not start from nothing every January.
const YEAR: time::Duration = time::Duration::days(365);

/// Often enough for numbers that move a few times a day.
const EVERY: Duration = Duration::from_hours(6);

/// After a round that failed. Soon, because what fails is usually over in a
/// moment, and the status page says so until one works.
const AGAIN: Duration = Duration::from_mins(5);

/// The numbers, and how asking for them last went.
#[derive(Clone, Default)]
pub struct Stats {
    pub commits: Option<u64>,
    pub stars: Option<u64>,
    /// When a round last worked, in milliseconds since the epoch.
    pub updated: Option<i64>,
    /// Why the last round failed, if it did.
    pub error: Option<String>,
}

static STATS: RwLock<Stats> = RwLock::new(Stats {
    commits: None,
    stars: None,
    updated: None,
    error: None,
});

/// The numbers as they stand.
pub fn stats() -> Stats {
    // Poisoned only by a panic while writing, which nothing in a write can
    // do; the numbers before it are still the best there are.
    STATS.read().map_or_else(
        |poisoned| poisoned.into_inner().clone(),
        |stats| stats.clone(),
    )
}

/// Asks now, then every [`EVERY`], or [`AGAIN`] after a failure, for as long as
/// the server runs.
pub fn keep_counting() {
    tokio::spawn(async {
        loop {
            // Blocking, so on a thread of its own rather than the runtime's.
            let round = tokio::task::spawn_blocking(ask)
                .await
                .map_err(|error| error.to_string())
                .and_then(|asked| asked.map_err(|error| error.to_string()));
            let wait = if round.is_ok() { EVERY } else { AGAIN };
            record(round);
            tokio::time::sleep(wait).await;
        }
    });
}

fn record(round: Result<(u64, u64), String>) {
    let mut current = STATS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match round {
        Ok((commits, stars)) => {
            info!(commits, stars, "github stats");
            *current = Stats {
                commits: Some(commits),
                stars: Some(stars),
                updated: Some(crate::clock::now_millis()),
                error: None,
            };
        }
        Err(error) => {
            warn!(%error, "could not get the github stats, keeping the last ones");
            current.error = Some(error);
        }
    }
}

/// One round: the commit count, then the pinned repositories' stars. All of
/// it or none, so the two numbers are always from the same moment.
fn ask() -> Result<(u64, u64), Box<dyn Error + Send + Sync>> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .new_agent();
    let search = |query: &str| -> Result<Value, Box<dyn Error + Send + Sync>> {
        let body = agent
            .get(format!("{API}/search/{query}"))
            .header("Accept", "application/vnd.github+json")
            .call()?
            .body_mut()
            .read_to_string()?;
        Ok(serde_json::from_str(&body)?)
    };

    let since = (time::OffsetDateTime::now_utc() - YEAR).date();
    let commits = search(&format!(
        "commits?q=author:takashialpha+author-date:{since}..*&per_page=1"
    ))?
    .get("total_count")
    .and_then(Value::as_u64)
    .ok_or("no commit count in the answer")?;

    let pinned: Vec<String> = PINNED.iter().map(|repo| format!("repo:{repo}")).collect();
    let found = search(&format!("repositories?q={}", pinned.join("+")))?;
    let stars: Vec<u64> = found
        .get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|repo| repo.get("stargazers_count")?.as_u64())
        .collect();
    // One renamed or made private is simply not found, and the sum would be
    // short without anybody knowing.
    if stars.len() != PINNED.len() {
        return Err(format!(
            "found {} of {} pinned repositories",
            stars.len(),
            PINNED.len()
        )
        .into());
    }
    Ok((commits, stars.iter().sum()))
}
