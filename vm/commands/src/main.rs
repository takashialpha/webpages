//! The commands this machine has of its own, in one program that is linked to
//! under each of their names, the way busybox is.
//!
//! Nearly all of them ask the page for something, since the music player and the
//! games are its and not the machine's: that is `page.rs`.
//! `keep.rs` is what makes the home directory outlive a visit.

mod keep;
mod page;

use std::io::{self, Write as _};
use std::process::ExitCode;

use clap::{CommandFactory as _, FromArgMatches as _, Parser};

#[derive(Parser)]
#[command(multicall = true, disable_help_subcommand = true, max_term_width = 80)]
enum Command {
    // What it says of itself is in its own code. Not a doc comment, which would
    // be said instead. The version is put right in `parse`.
    Audium(audium::Cli),
    /// The first episode of the 1993 one, in 3D.
    Doom,
    /// Stack the falling blocks.
    Tetris,
    /// Eat, grow, do not bite yourself.
    Snake,
    /// Conway's game of life.
    Life,
    /// A drifting starfield.
    Stars,

    /// Asks the page for something by name, and prints what it answers.
    #[command(hide = true)]
    Page {
        name: String,
    },
    /// Has the page keep the home directory, whenever something in it changes.
    #[command(hide = true)]
    Keep,
    /// Says what this is to be linked to as, for vm/build.sh.
    #[command(hide = true)]
    Links,
}

/// audium's own command line. build.rs is where it comes from.
mod audium {
    include!(concat!(env!("OUT_DIR"), "/audium.rs"));
}

/// Reads the arguments. audium's version is audium's, and `version` in its own
/// code means that of whatever it is compiled into.
fn parse() -> Command {
    let matches = Command::command()
        .mut_subcommand("audium", |audium| audium.version(env!("AUDIUM_VERSION")))
        .get_matches();
    Command::from_arg_matches(&matches).unwrap_or_else(|error| error.exit())
}

fn main() -> ExitCode {
    match run(parse()) {
        Ok(code) => code,
        // Whoever was reading has read enough.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(error) => fail(&error.to_string()),
    }
}

fn run(command: Command) -> io::Result<ExitCode> {
    match command {
        // The one thing the real one does that this one cannot: it plays with
        // the browser's sound and disk, and there is no way in from here.
        Command::Audium(audium::Cli { file: Some(file) }) => Ok(fail(&format!(
            "audium: {}: it cannot open files from this machine. Start it and press f to add \
             songs from yours.",
            file.display()
        ))),
        Command::Audium(audium::Cli { file: None }) => page::show("audium"),
        Command::Doom => page::show("doom"),
        Command::Tetris => page::show("tetris"),
        Command::Snake => page::show("snake"),
        Command::Life => page::show("life"),
        Command::Stars => page::show("stars"),
        Command::Page { name } => page::show(&name),
        Command::Keep => keep::watch().map(|()| ExitCode::SUCCESS),
        Command::Links => {
            let mut out = io::stdout().lock();
            for command in Command::command().get_subcommands() {
                let place = if command.is_hide_set() {
                    "/bin"
                } else {
                    "/usr/bin"
                };
                writeln!(out, "{place}/{}", command.get_name())?;
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn fail(problem: &str) -> ExitCode {
    let _ = writeln!(io::stderr(), "{problem}");
    ExitCode::FAILURE
}
