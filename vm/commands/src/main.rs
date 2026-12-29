//! The commands this machine has of its own, in one program that is linked to
//! under each of their names, the way busybox is.
//!
//! Nearly all of them ask the page for something, since the games are its and not
//! the machine's: that is `page.rs`.
//! `keep.rs` is what makes the home directory outlive a visit.

mod keep;
mod page;

use std::io::{self, Write as _};
use std::process::ExitCode;

use clap::{CommandFactory as _, Parser};

#[derive(Parser)]
#[command(multicall = true, disable_help_subcommand = true, max_term_width = 80)]
enum Command {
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
    Page { name: String },
    /// Has the page keep the home directory, whenever something in it changes.
    #[command(hide = true)]
    Keep,
    /// Says what this is to be linked to as, for vm/build.sh.
    #[command(hide = true)]
    Links,
}

fn main() -> ExitCode {
    match run(Command::parse()) {
        Ok(code) => code,
        // Whoever was reading has read enough.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(error) => fail(&error.to_string()),
    }
}

fn run(command: Command) -> io::Result<ExitCode> {
    match command {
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
