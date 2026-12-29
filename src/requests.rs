//! What the machine asks of the page.
//!
//! The terminal is a computer of its own, and some of what is worth having on
//! it is the site's: Doom, the games in `bin/`. So the machine has a
//! command for each, `vm/commands`, that sends its name down a serial line, and
//! this is what answers.
//!
//! ```text
//! machine: <id> <name>
//! page:    <id> <status>\n<text>\x04
//! ```

use serde::{Deserialize, Serialize};

use crate::program::{self, Kind};

/// Ends an answer: end of transmission, which text has no use for.
const END: char = '\x04';

/// What the page knows that a request may be about.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Facts {
    /// `Last login: ...`, if the server could tell where from.
    pub login: Option<String>,
    /// The programs' manifest. See `manifest.rs`.
    pub programs: String,
    /// The songs' manifest, for audium's own page and empty on the machine's.
    pub songs: String,
}

/// One request, on its way to an answer.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    id: String,
    name: String,
}

/// What a request comes to.
pub enum Reply {
    /// Something to print.
    Said(String),
    /// A program to run first. The answer comes when it is done.
    Run(String, Kind),
    /// The files in these directories, which a program may have changed.
    Files(&'static [&'static str]),
    Refused(String),
}

impl Facts {
    /// Where a program is and what sort it is, or why it cannot be run.
    ///
    /// # Errors
    ///
    /// A message to print, when there is no such program.
    pub fn program(&self, name: &str) -> Result<(String, Kind), String> {
        let kind = program::kind(name)
            .ok_or_else(|| format!("{name}: the page does not know that one"))?;
        let url = program::url(&self.programs, name)
            .ok_or_else(|| format!("{name}: not in this build of the site"))?;
        Ok((url, kind))
    }
}

impl Request {
    /// Reads a line the machine sent. `None` for one that is not a request.
    pub fn read(line: &str) -> Option<Self> {
        let mut words = line.split_whitespace();
        Some(Self {
            id: words.next()?.to_owned(),
            name: words.next()?.to_owned(),
        })
    }

    pub fn answer(&self, facts: &Facts) -> Reply {
        match self.name.as_str() {
            "login" => Reply::Said(facts.login.clone().unwrap_or_default()),
            name if let Some(program) = name.strip_prefix("files/") => {
                Reply::Files(home::places(program))
            }
            name => match facts.program(name) {
                // audium, which is not on the machine. It has a page of its own.
                Ok((_, Kind::App)) => {
                    Reply::Refused(format!("{name}: it does not run on this machine"))
                }
                Ok((url, kind)) => Reply::Run(url, kind),
                Err(problem) => Reply::Refused(problem),
            },
        }
    }

    /// An answer as it goes down the line. The text ends its last line, the way
    /// a command's output does.
    pub fn reply(&self, status: i32, text: &str) -> String {
        let text = text.trim_end();
        let end = if text.is_empty() { "" } else { "\n" };
        format!("{} {status}\n{text}{end}{END}", self.id)
    }
}
