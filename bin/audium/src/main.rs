//! audium, my music player, in the terminal.
//!
//! All of it is audium: the same crate its own command is built from. What is
//! here is the [`Host`] it asks for, which is the page. The screen and the
//! keyboard are the ones every program here has; the songs, the sound and what
//! is remembered between visits are in `page.rs`, and nowhere else.

#![deny(unsafe_code)]

mod keys;
mod page;

use std::cell::RefCell;
use std::time::Duration;

use anyhow::{Context as _, Result};
use audium::{Audium, Event, Host, Saved, Tags};
use guest::tty;

use keys::Keys;
use page::News;

/// The page, as audium sees it.
struct Page {
    keys: Keys,
}

/// A count of cells the way audium counts them. No screen is anywhere near
/// the limit.
fn cells(count: usize) -> u16 {
    u16::try_from(count).unwrap_or(u16::MAX)
}

impl Host for Page {
    fn size(&self) -> (u16, u16) {
        (cells(tty::width()), cells(tty::height()))
    }

    fn put(&mut self, x: u16, y: u16, ch: char, fg: u8, bg: u8) {
        tty::draw(usize::from(x), usize::from(y), ch, fg, bg);
    }

    fn next(&mut self) -> Option<Event> {
        if let Some((code, held)) = self.keys.read() {
            return Some(Event::Key(code, held));
        }
        loop {
            match page::next()? {
                News::Ended(id) => return Some(Event::Ended(id)),
                News::Failed(id, why) => return Some(Event::Failed(id, why)),
                News::Song(name, bytes) => return Some(Event::Song(name, bytes)),
                // These come before the start, and never after it.
                News::Document(..) | News::Stored(..) => {}
            }
        }
    }

    fn play(&mut self, song: &str, at: Duration, paused: bool, id: u64) {
        page::play(song, at.as_secs_f64(), paused, id);
    }
    fn pause(&mut self) {
        page::pause();
    }
    fn resume(&mut self) {
        page::resume();
    }
    fn stop(&mut self) {
        page::stop();
    }
    fn set_volume(&mut self, volume: f32) {
        page::volume(volume);
    }
    fn set_speed(&mut self, speed: f32) {
        page::speed(speed);
    }
    fn position(&self) -> Option<Duration> {
        // Less than nothing is how the page says that nothing is loaded.
        Duration::try_from_secs_f64(page::position()).ok()
    }

    fn save(&mut self, document: &str, contents: &str) {
        page::save(document, contents);
    }
    fn discard(&mut self, document: &str) {
        page::discard(document);
    }
    fn pick_songs(&mut self) {
        page::pick();
    }
    fn keep_song(&mut self, song: &str) {
        page::keep(song);
    }
    fn remove_song(&mut self, song: &str) {
        page::remove(song);
    }
}

thread_local! {
    static AUDIUM: RefCell<Option<Audium<Page>>> = const { RefCell::new(None) };
}

/// Starts from what the page has kept, all of which it hands over first.
fn main() -> Result<()> {
    let mut saved = Saved::default();
    while let Some(news) = page::next() {
        match news {
            News::Document(name, contents) => saved.documents.push((name, contents)),
            News::Stored(name, tags) => saved.songs.push((name, tags)),
            News::Ended(_) | News::Failed(..) | News::Song(..) => {}
        }
    }
    let audium = Audium::new(Page { keys: Keys::new() }, saved)?;
    AUDIUM.set(Some(audium));
    Ok(())
}

/// One frame. Anything but zero is the end. An error is said on the way out,
/// and the page shows it once the shell is back.
#[expect(
    unsafe_code,
    reason = "an export needs its own name, and asking for one is unsafe"
)]
// SAFETY: nothing else in the program is called `frame`.
#[unsafe(no_mangle)]
pub extern "C" fn frame(_elapsed: f64) -> u32 {
    let going = AUDIUM.with_borrow_mut(|audium| {
        audium
            .as_mut()
            .context("audium did not start")
            .and_then(Audium::frame)
    });
    match going {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(problem) => {
            page::complain(&problem);
            2
        }
    }
}

/// The tags a song came with, in the order the page sends them.
fn tags(mut next: impl FnMut() -> Option<String>) -> Tags {
    Tags {
        title: next(),
        artist: next(),
        album: next(),
        duration_secs: next().and_then(|seconds| seconds.parse().ok()),
        lyrics: None,
    }
}
