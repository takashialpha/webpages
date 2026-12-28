//! What the machine asks of the page.
//!
//! The terminal is a computer of its own, and some of what is worth having on
//! it is the site's: the resume, how the server is doing, the programs in
//! `bin/`. So the machine has a command for each, `vm/commands`, that
//! sends its name down a serial line, and this is what answers.
//!
//! ```text
//! machine: <id> <name> [argument]
//! page:    <id> <status>\n<text>\x04
//! ```

mod resume;
mod server;

use serde::{Deserialize, Serialize};

use crate::kept::Kept;
use crate::program::{self, Kind};

/// Ends an answer: end of transmission, which text has no use for.
const END: char = '\x04';

/// Text is no wider than this, however wide the screen: past it, the eye loses
/// its place on the way back to the next line.
const WIDEST: usize = 80;

/// What the page knows that a request may be about.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Facts {
    /// `Last login: ...`, if the server could tell where from.
    pub login: Option<String>,
    /// How many seconds the server had been up when it sent the page.
    pub uptime: i64,
    /// The programs' manifest. See `manifest.rs`.
    pub programs: String,
    /// The songs' manifest, which is for audium.
    pub songs: String,
}

/// One request, on its way to an answer.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    id: String,
    name: String,
    argument: Option<String>,
}

/// What a request comes to.
pub enum Reply {
    /// Something to print.
    Said(String),
    /// A program to run first. The answer comes when it is done.
    Run(String, Kind),
    /// Something to delete first.
    Forget(&'static [Kept]),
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
            argument: words.next().map(ToOwned::to_owned),
        })
    }

    pub fn answer(&self, facts: &Facts, cols: usize) -> Reply {
        let cols = cols.min(WIDEST);
        match self.name.as_str() {
            "login" => Reply::Said(facts.login.clone().unwrap_or_default()),
            "resume" => Reply::Said(resume::resume(cols)),
            "server" => Reply::Said(server::server(facts.uptime, cols)),
            "forget" => Reply::Forget(Kept::named(self.argument.as_deref().unwrap_or_default())),
            name => match facts.program(name) {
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

/// The escapes for the two colours these use. Accent is the terminal's green
/// and faint its grey; see `console.rs`.
fn accent(text: &str) -> String {
    format!("\x1b[32m{text}\x1b[m")
}

fn faint(text: &str) -> String {
    format!("\x1b[2m{text}\x1b[m")
}

/// Breaks text between words to fit a width, with every line after the first
/// indented. A terminal breaks a long line wherever the edge is.
fn wrap(text: &str, cols: usize, indent: usize) -> String {
    let mut out = String::new();
    let mut at = indent;
    for word in text.split_whitespace() {
        let width = word.chars().count();
        if at > indent && at + 1 + width > cols {
            out.push('\n');
            out.push_str(&" ".repeat(indent));
            at = indent;
        } else if at > indent {
            out.push(' ');
            at += 1;
        }
        out.push_str(word);
        at += width;
    }
    out
}
