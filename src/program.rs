//! Programs: draw a frame, take a key, say when to stop.
//!
//! The terminal owns the loop and calls in. It has to: WebAssembly cannot
//! suspend a synchronous call, so a program running its own loop would hold the
//! page still until it finished.

use crate::keys::Press;
use crate::screen::Screen;
use crate::viewport::Text;

/// What a program does with a frame.
pub enum Step {
    /// Carry on. The screen is drawn as it stands.
    Running,
    /// Finished. The screen goes back to the shell as it was.
    Done,
    /// The same, but not because it was meant to be. This is why.
    Failed(String),
}

pub trait Program {
    /// Called once before the first frame, with the screen already sized.
    fn start(&mut self, _screen: &mut Screen) {}

    /// One frame. `elapsed` is milliseconds since the last, so a program runs
    /// at the same speed on any refresh rate.
    fn frame(&mut self, screen: &mut Screen, elapsed: f64) -> Step;

    /// One keypress. Whether it is a key a program can be given at all: the
    /// others are the browser's.
    fn key(&mut self, _press: Press<'_>) -> bool {
        false
    }

    /// A key let go, or with `None` all of them, because whoever was holding
    /// them is no longer here. Only for a program that minds: a terminal has no
    /// way to say it.
    fn release(&mut self, _key: Option<&str>) {}
}

/// What sort of thing a program is, which is what the terminal does for it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Draws, on as few cells as the screen will go to. The terminal keeps `q`
    /// and ctrl-c for itself, so there is always a way out of one, and it
    /// stands still while nobody is looking.
    Picture,
    /// Something to read and type into, set like the shell and given every
    /// key. It goes on running in a tab nobody is looking at, because somebody
    /// may well be listening.
    App,
    /// Draws pixels, on a canvas, and is told when a key is let go. Every key
    /// is its own but ctrl-c, which is the way out.
    Canvas,
}

impl Kind {
    /// What it is set in.
    #[must_use]
    pub const fn text(self) -> Text {
        match self {
            Self::Picture => Text::Picture,
            Self::App | Self::Canvas => Text::Shell,
        }
    }
}

/// The programs there are. audium has a page of its own. The machine has a
/// command for each of the others, and running one is what asks the page for it:
/// see `requests.rs`.
const PROGRAMS: &[(&str, Kind)] = &[
    ("audium", Kind::App),
    ("doom", Kind::Canvas),
    ("life", Kind::Picture),
    ("snake", Kind::Picture),
    ("stars", Kind::Picture),
    ("tetris", Kind::Picture),
];

/// What a program is, or `None` when there is none by that name.
#[must_use]
pub fn kind(name: &str) -> Option<Kind> {
    let (_, kind) = PROGRAMS.iter().find(|(known, _)| *known == name)?;
    Some(*kind)
}

/// Where a program's code is, with its content hash in the name.
///
/// `manifest` is what `just guests` wrote beside the programs, one `name: hash`
/// to a line. `None` when the program is not in it, which is a build that
/// skipped that step.
#[must_use]
pub fn url(manifest: &str, name: &str) -> Option<String> {
    manifest.lines().find_map(|line| {
        let hash = line.strip_prefix(name)?.strip_prefix(": ")?;
        Some(format!("/bin/{name}.{}.wasm", hash.trim()))
    })
}

/// What opening a guest produced.
pub enum Opened {
    Draws(Box<dyn Program>),
    /// It ran to the end, and this is what it had to say.
    Printed {
        code: i32,
        output: String,
    },
}

/// Fetches a guest and works out which shape it is. An app gets a jukebox,
/// with `songs`, the ones that come with the site, already in it.
///
/// One that exports `frame` draws, a frame at a time. One that only exports
/// `_start` runs to the end here, since it takes microseconds.
///
/// # Errors
///
/// A message to print, if it cannot be fetched or instantiated.
#[cfg(feature = "hydrate")]
#[expect(
    clippy::future_not_send,
    reason = "the browser is single threaded and nothing here crosses a thread"
)]
pub async fn open_guest(url: &str, kind: Kind, songs: &str) -> Result<Opened, String> {
    use crate::wasi::Finished;

    let jukebox = match kind {
        Kind::App => Some(crate::jukebox::Jukebox::open(songs).await?),
        Kind::Picture => None,
        Kind::Canvas => {
            let doom = crate::doom::Doom::open(url).await?;
            return Ok(Opened::Draws(Box::new(doom)));
        }
    };
    let mut guest = crate::wasi::open(url, jukebox).await?;
    if guest.draws() {
        return Ok(Opened::Draws(Box::new(guest)));
    }
    match guest.run() {
        Finished::Exited { code, output } => Ok(Opened::Printed { code, output }),
        Finished::Trapped { output } => Err(format!("{output}the program stopped unexpectedly")),
    }
}

/// The server runs nothing. This exists so the terminal compiles there.
///
/// # Errors
///
/// Always.
#[cfg(not(feature = "hydrate"))]
#[expect(clippy::unused_async, reason = "matches the client signature")]
pub async fn open_guest(_url: &str, _kind: Kind, _songs: &str) -> Result<Opened, String> {
    Err("no browser to run a program in".to_owned())
}

/// The trait is what lets the terminal hold a program without knowing whether
/// its build has a browser to run one in.
#[cfg(feature = "hydrate")]
impl Program for crate::wasi::Guest {
    fn start(&mut self, screen: &mut Screen) {
        self.begin(screen);
    }

    fn frame(&mut self, screen: &mut Screen, elapsed: f64) -> Step {
        self.advance(screen, elapsed)
    }

    fn key(&mut self, press: Press<'_>) -> bool {
        self.press(press)
    }
}
