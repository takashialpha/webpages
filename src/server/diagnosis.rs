//! What the status page says about this server beyond its being up: each
//! thing it depends on, checked, with what was found.
//!
//! The asset checks also run at startup, so the log and the page give the same
//! cause for the same fault.

use std::path::Path;

use leptos::config::LeptosOptions;

use super::{github, wall};
use crate::clock;

/// Worst last, so the worst of several is their maximum.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Health {
    Ok,
    /// Something is missing, and the site still works without it.
    Degraded,
    /// Visitors are getting a broken site.
    Down,
}

pub struct Finding {
    pub name: &'static str,
    pub health: Health,
    pub detail: String,
}

impl Finding {
    fn new(name: &'static str, health: Health, detail: impl Into<String>) -> Self {
        Self {
            name,
            health,
            detail: detail.into(),
        }
    }
}

/// Everything, in the order the page lists it.
pub fn diagnose(options: &LeptosOptions) -> Vec<Finding> {
    let mut findings = assets(options);
    findings.push(github());
    findings.push(wall());
    findings
}

/// The worst of them; [`Health::Ok`] when there are none.
pub fn overall(findings: &[Finding]) -> Health {
    findings
        .iter()
        .map(|finding| finding.health)
        .max()
        .unwrap_or(Health::Ok)
}

/// The two ways a deploy comes up clean and serves nothing.
pub fn assets(options: &LeptosOptions) -> Vec<Finding> {
    let mut findings = Vec::new();

    // The quiet one: it starts fine, but `LEPTOS_SITE_ROOT` points nowhere and
    // every page renders without CSS or wasm.
    let site_root = &*options.site_root;
    findings.push(if Path::new(site_root).is_dir() {
        Finding::new("site root", Health::Ok, site_root)
    } else {
        Finding::new(
            "site root",
            Health::Down,
            format!("{site_root} is not a directory, so static assets 404"),
        )
    });

    // The loud one, and the one that actually bit. Leptos resolves the hashed
    // bundle names through this file and looks for it beside the binary, not
    // under the site root. Leave it behind and every render panics on an
    // unguarded read, the connection drops, and a proxy answers 502.
    if options.hash_files {
        let beside_binary = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join(&*options.hash_file)));
        findings.push(match beside_binary {
            Some(path) if path.is_file() => {
                Finding::new("hash file", Health::Ok, path.display().to_string())
            }
            // Naming the path is the point: otherwise this looks the same as
            // the file simply being somewhere else.
            Some(path) => Finding::new(
                "hash file",
                Health::Down,
                format!(
                    "{} not found, so every render panics; put it there or point \
                     LEPTOS_HASH_FILE_NAME at it",
                    path.display()
                ),
            ),
            None => Finding::new(
                "hash file",
                Health::Down,
                "cannot locate this binary, so the hash file cannot be found",
            ),
        });
    }

    findings
}

fn github() -> Finding {
    let stats = github::stats();
    let numbers = |updated: i64| {
        format!(
            "{} commits, {} stars on pinned repos, as of {}",
            stats.commits.unwrap_or_default(),
            stats.stars.unwrap_or_default(),
            clock::format_utc(updated),
        )
    };
    match (stats.updated, &stats.error) {
        (Some(updated), None) => Finding::new("github", Health::Ok, numbers(updated)),
        (Some(updated), Some(error)) => Finding::new(
            "github",
            Health::Degraded,
            format!("last ask failed ({error}); showing {}", numbers(updated)),
        ),
        (None, Some(error)) => Finding::new(
            "github",
            Health::Degraded,
            format!("never answered ({error}); the front page leaves the numbers out"),
        ),
        (None, None) => Finding::new("github", Health::Degraded, "not answered yet"),
    }
}

fn wall() -> Finding {
    let Some(path) = wall::path() else {
        return Finding::new(
            "wall archive",
            Health::Degraded,
            "WALL_PATH is not set, so the front page has no wall",
        );
    };
    match wall::read() {
        Ok(Some(board)) => Finding::new(
            "wall archive",
            Health::Ok,
            format!("{}, {} cells written", path.display(), board.written()),
        ),
        Ok(None) => Finding::new("wall archive", Health::Degraded, "WALL_PATH is not set"),
        Err(error) => Finding::new(
            "wall archive",
            Health::Degraded,
            format!("{}: {error}", path.display()),
        ),
    }
}
