//! The commands this machine has of its own, in one program that is linked to
//! under each of their names, the way busybox is.
//!
//! Nearly all of them ask the page for something, since the resume, the music
//! player and the games are its and not the machine's: that is `page.rs`.
//! `keep.rs` is what makes the home directory outlive a visit.

mod keep;
mod page;

use std::io::{self, IsTerminal as _, Write as _};
use std::os::unix::process::CommandExt as _;
use std::process::{self, ExitCode};

use clap::{CommandFactory as _, FromArgMatches as _, Parser, Subcommand, ValueEnum};

/// Text is no wider than this, however wide the screen.
const WIDEST: u16 = 80;

#[derive(Parser)]
#[command(multicall = true, disable_help_subcommand = true, max_term_width = 80)]
enum Command {
    /// Who I am.
    About,
    /// My resume, which takashialpha.com/resume has too.
    Resume,
    /// What runs at takashialpha.com, and how it is doing.
    Server,
    /// What there is to play.
    Games,
    // What it says of itself is in its own code. Not a doc comment, which would
    // be said instead. The version is put right in `parse`.
    Audium(audium::Cli),
    #[command(flatten)]
    Game(Game),
    /// Reset: delete what your browser keeps for this site.
    ///
    /// Your files here, what audium has and Doom's saved games are kept in your
    /// browser from one visit to the next, and nowhere else. takashialpha.com/storage
    /// deletes them too, without a shell.
    Forget {
        /// What to delete
        what: What,
        /// Do not ask first
        #[arg(short, long)]
        yes: bool,
    },

    /// Asks the page for something by name, and prints what it answers.
    #[command(hide = true)]
    Page {
        name: String,
    },
    /// Has the page keep the home directory, whenever something in it changes.
    #[command(hide = true)]
    Keep {
        /// Now, and only now
        #[arg(long)]
        once: bool,
    },
    /// Says what this is to be linked to as, for vm/build.sh.
    #[command(hide = true)]
    Links,
}

#[derive(Subcommand)]
enum Game {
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
}

#[derive(Clone, Copy, ValueEnum)]
enum What {
    /// Your files on this machine
    Home,
    /// audium's songs, playlists and settings
    Audium,
    /// Doom's saved games
    Doom,
    /// All of it
    All,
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
        Command::About => Err(about()),
        Command::Resume => page::show("resume"),
        Command::Server => page::show("server"),
        Command::Games => {
            let mut out = io::stdout().lock();
            for game in Game::augment_subcommands(clap::Command::new("")).get_subcommands() {
                let about = game.get_about().map(ToString::to_string);
                writeln!(out, "  {:<8}{}", game.get_name(), about.unwrap_or_default())?;
            }
            Ok(ExitCode::SUCCESS)
        }
        // The one thing the real one does that this one cannot: it plays with
        // the browser's sound and disk, and there is no way in from here.
        Command::Audium(audium::Cli { file: Some(file) }) => Ok(fail(&format!(
            "audium: {}: it cannot open files from this machine. Start it and press f to add \
             songs from yours.",
            file.display()
        ))),
        Command::Audium(audium::Cli { file: None }) => page::show("audium"),
        Command::Game(game) => page::show(match game {
            Game::Doom => "doom",
            Game::Tetris => "tetris",
            Game::Snake => "snake",
            Game::Life => "life",
            Game::Stars => "stars",
        }),
        Command::Forget { what, yes } => {
            let (name, lost) = match what {
                What::Home => ("home", "your files on this machine"),
                What::Audium => ("audium", "audium's songs, playlists and settings"),
                What::Doom => ("doom", "Doom's saved games"),
                What::All => (
                    "all",
                    "your files here, audium's songs and Doom's saved games",
                ),
            };
            if !yes && !agreed(lost)? {
                return Ok(ExitCode::FAILURE);
            }
            page::show(&format!("forget {name}"))
        }
        Command::Page { name } => page::show(&name),
        Command::Keep { once: true } => keep::once().map(|()| ExitCode::SUCCESS),
        Command::Keep { once: false } => keep::watch().map(|()| ExitCode::SUCCESS),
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

/// README.md, broken between words to fit the screen, because `cat` breaks it
/// wherever the edge happens to be. The one the machine came with, not the copy
/// at home that is anybody's to change. It only comes back if it failed.
fn about() -> io::Error {
    let cols = terminal_size::terminal_size().map_or(WIDEST, |(width, _)| width.0.min(WIDEST));
    process::Command::new("fold")
        .args(["-s", "-w", &cols.to_string(), "/etc/skel/README.md"])
        .exec()
}

/// Asks before something is lost. Without somebody to ask, the answer is no.
fn agreed(lost: &str) -> io::Result<bool> {
    if !io::stdin().is_terminal() {
        return Err(io::Error::other("forget: nobody to ask, so say --yes"));
    }
    let mut out = io::stdout().lock();
    write!(out, "Delete {lost}? [y/N] ")?;
    out.flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
}

fn fail(problem: &str) -> ExitCode {
    let _ = writeln!(io::stderr(), "{problem}");
    ExitCode::FAILURE
}
