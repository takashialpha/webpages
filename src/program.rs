//! Programs: draw a frame, take a key, say when to stop.
//!
//! The terminal owns the loop and calls in. It has to: WebAssembly cannot
//! suspend a synchronous call, so a program running its own loop would hold the
//! page still until it finished.

use crate::screen::Screen;

/// What a program does with a frame.
pub enum Step {
    /// Carry on. The screen is drawn as it stands.
    Running,
    /// Finished. The screen goes back to the shell as it was.
    Done,
}

pub trait Program {
    /// Called once before the first frame, with the screen already sized.
    fn start(&mut self, _screen: &mut Screen) {}

    /// One frame. `elapsed` is milliseconds since the last, so a program runs
    /// at the same speed on any refresh rate.
    fn frame(&mut self, screen: &mut Screen, elapsed: f64) -> Step;

    /// One keypress, named the way a browser names it: one character for an
    /// ordinary key, or a word like `ArrowLeft`.
    fn key(&mut self, _key: &str) {}
}

/// The programs there are. The machine has a command for each, and running one
/// is what asks the page for it: see `requests.rs`.
pub const NAMES: &[&str] = &["life", "snake", "stars", "tetris"];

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

/// Fetches a guest and works out which shape it is.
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
pub async fn open_guest(url: &str) -> Result<Opened, String> {
    use crate::wasi::Finished;

    let mut guest = crate::wasi::open(url).await?;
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
pub async fn open_guest(_url: &str) -> Result<Opened, String> {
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
        if self.advance(screen, elapsed) {
            Step::Done
        } else {
            Step::Running
        }
    }

    fn key(&mut self, key: &str) {
        self.press(key);
    }
}
