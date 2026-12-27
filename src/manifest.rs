//! What a build step beside this one made, and what it called it.
//!
//! The programs and the machine are built apart from the site, with a hash of
//! what is in them in their names so a browser can keep one forever. Each
//! leaves a `hash.txt` saying what it named things, which the server reads once
//! and hands to the page. The names cannot be compiled in: the site has to
//! build without any of it having been built, or `just lint` would have to
//! build a kernel first.

use std::path::Path;
use std::sync::OnceLock;

/// One directory of the site root with a `hash.txt` in it.
pub struct Manifest {
    dir: &'static str,
    contents: OnceLock<String>,
}

/// The programs in `bin/`, from `just guests`.
pub static PROGRAMS: Manifest = Manifest::of("bin");

/// The songs audium has to start with, from `just songs`.
pub static SONGS: Manifest = Manifest::of("songs");

/// The machine swagsh runs on, from `just vm`.
pub static MACHINE: Manifest = Manifest::of("vm");

impl Manifest {
    const fn of(dir: &'static str) -> Self {
        Self {
            dir,
            contents: OnceLock::new(),
        }
    }

    /// The file as it is, for the browser to take apart. Empty when the step
    /// was skipped, and then whatever asks for a name out of it says so.
    pub fn read(&self, site_root: &str) -> String {
        self.contents
            .get_or_init(|| {
                std::fs::read_to_string(Path::new(site_root).join(self.dir).join("hash.txt"))
                    .unwrap_or_default()
            })
            .clone()
    }
}
