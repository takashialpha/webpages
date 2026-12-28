//! Talking to the page. Its side is src/requests.rs.
//!
//! There is a serial line each way, and `/etc/lines` keeps both open. Anybody
//! may want to say something, so a line is written whole or not at all, and only
//! one at a time waits for an answer.

use std::fs::{File, OpenOptions};
use std::io::{self, BufRead as _, BufReader, BufWriter, Write as _};
use std::process::{self, ExitCode};

const ASK: &str = "/dev/ttyS1";
const ANSWERS: &str = "/dev/ttyS2";

/// Ends an answer: end of transmission, which text has no use for.
const END: u8 = 4;

/// Held by whoever is waiting for an answer, and by whoever is writing. Not one
/// lock for both: a game is an answer that can take an hour.
const WAITING: &str = "/tmp/waiting.lock";
const WRITING: &str = "/tmp/writing.lock";

/// Takes a lock, until what this returns is dropped. `/etc/rc` makes them.
fn hold(lock: &str) -> io::Result<File> {
    let file = File::open(lock)?;
    file.lock()?;
    Ok(file)
}

/// Sends a line, which `write` writes. It can be long, so it is not put together
/// first.
pub fn say(write: impl FnOnce(&mut BufWriter<File>) -> io::Result<()>) -> io::Result<()> {
    let _writing = hold(WRITING)?;
    let mut page = BufWriter::new(OpenOptions::new().write(true).open(ASK)?);
    write(&mut page)?;
    page.write_all(b"\n")?;
    page.flush()
}

pub fn tell(line: &str) -> io::Result<()> {
    say(|page| page.write_all(line.as_bytes()))
}

/// Asks for something and prints the answer, which comes with a status. A
/// program takes the screen, and its answer comes once it is done with it.
pub fn show(request: &str) -> io::Result<ExitCode> {
    let _waiting = hold(WAITING)?;
    let mut page = BufReader::new(File::open(ANSWERS)?);
    let id = process::id().to_string();
    tell(&format!("{id} {request}"))?;

    // An answer is whose it is, its status, a line, and then the text. One for
    // somebody else is left over from a request that was interrupted, and is let
    // go.
    loop {
        let (mut head, mut text) = (String::new(), Vec::new());
        page.read_line(&mut head)?;
        page.read_until(END, &mut text)?;
        text.pop_if(|last| *last == END);
        match head.trim().split_once(' ') {
            Some((whose, "0")) if whose == id => {
                io::stdout().write_all(&text)?;
                return Ok(ExitCode::SUCCESS);
            }
            Some((whose, status)) if whose == id => {
                io::stderr().write_all(&text)?;
                return Ok(ExitCode::from(status.parse().unwrap_or(1)));
            }
            _ => {}
        }
    }
}
