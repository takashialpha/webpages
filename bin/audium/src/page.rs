//! What the page does for audium and nobody else: play songs, keep them, and
//! remember things.
//!
//! All the unsafe is here, the way it is in `guest::tty`. The other side of it
//! is `src/wasi/page.rs`.
//!
//! What a call says it says in its arguments. What the page has to say comes
//! as news, one piece at a time: `next` says of what kind, and the parts of it
//! are there to be read until `next` is called again.
#![expect(
    unsafe_code,
    reason = "a wasm import can only be declared and called unsafely"
)]

use std::io::Write as _;

use audium::Tags;

#[link(wasm_import_module = "page")]
unsafe extern "C" {
    #[link_name = "next"]
    fn next_kind() -> u32;
    fn length(part: u32) -> u32;
    fn read(part: u32, into: *mut u8);

    #[link_name = "play"]
    fn play_song(name: *const u8, len: usize, at: f64, paused: u32, id: u64);
    #[link_name = "pause"]
    fn pause_song();
    #[link_name = "resume"]
    fn resume_song();
    #[link_name = "stop"]
    fn stop_song();
    #[link_name = "volume"]
    fn set_volume(volume: f32);
    #[link_name = "speed"]
    fn set_speed(speed: f32);
    #[link_name = "position"]
    fn song_position() -> f64;

    #[link_name = "save"]
    fn save_document(name: *const u8, len: usize, contents: *const u8, contents_len: usize);
    #[link_name = "discard"]
    fn discard_document(name: *const u8, len: usize);
    #[link_name = "pick"]
    fn pick_songs();
    #[link_name = "keep"]
    fn keep_song(name: *const u8, len: usize);
    #[link_name = "remove"]
    fn remove_song(name: *const u8, len: usize);
}

/// Something the page has to say.
pub enum News {
    /// The song played with this id came to its end.
    Ended(u64),
    /// It cannot be played, and why.
    Failed(u64, String),
    /// A song the visitor picked, and all of it.
    Song(String, Vec<u8>),
    /// Something saved on an earlier visit, by name.
    Document(String, String),
    /// A song there is, by name.
    Stored(String, Tags),
}

/// One part of the news, whole.
fn part(index: u32) -> Vec<u8> {
    // SAFETY: the host provides this. A module asking for an import it does
    // not provide fails to instantiate rather than linking to nothing.
    let length = unsafe { length(index) };
    let mut bytes = vec![0; usize::try_from(length).unwrap_or(0)];
    // SAFETY: `read` writes as many bytes as `length` just said there are, and
    // `bytes` is that long. Nothing runs in between.
    unsafe { read(index, bytes.as_mut_ptr()) };
    bytes
}

fn text(index: u32) -> String {
    String::from_utf8_lossy(&part(index)).into_owned()
}

fn id() -> u64 {
    text(0).parse().unwrap_or(0)
}

/// The next piece of news, or `None` once there is no more.
pub fn next() -> Option<News> {
    // SAFETY: as for `length`.
    match unsafe { next_kind() } {
        1 => Some(News::Ended(id())),
        2 => Some(News::Failed(id(), text(1))),
        3 => Some(News::Song(text(0), part(1))),
        4 => Some(News::Document(text(0), text(1))),
        5 => {
            let mut parts = 1..;
            let tags = crate::tags(|| parts.next().map(text).filter(|text| !text.is_empty()));
            Some(News::Stored(text(0), tags))
        }
        _ => None,
    }
}

pub fn play(name: &str, at: f64, paused: bool, id: u64) {
    // SAFETY: the pointer and the length are one string's, and the host is
    // done with it when it returns. The same goes for every string below.
    unsafe { play_song(name.as_ptr(), name.len(), at, u32::from(paused), id) };
}

pub fn pause() {
    // SAFETY: as for `length`, and so are the ones like it below.
    unsafe { pause_song() };
}

pub fn resume() {
    // SAFETY: as for `length`.
    unsafe { resume_song() };
}

pub fn stop() {
    // SAFETY: as for `length`.
    unsafe { stop_song() };
}

pub fn volume(volume: f32) {
    // SAFETY: as for `length`.
    unsafe { set_volume(volume) };
}

pub fn speed(speed: f32) {
    // SAFETY: as for `length`.
    unsafe { set_speed(speed) };
}

/// In seconds, and less than nothing when no song is loaded.
pub fn position() -> f64 {
    // SAFETY: as for `length`.
    unsafe { song_position() }
}

pub fn save(name: &str, contents: &str) {
    // SAFETY: as for `play`, twice.
    unsafe { save_document(name.as_ptr(), name.len(), contents.as_ptr(), contents.len()) };
}

pub fn discard(name: &str) {
    // SAFETY: as for `play`.
    unsafe { discard_document(name.as_ptr(), name.len()) };
}

pub fn pick() {
    // SAFETY: as for `length`.
    unsafe { pick_songs() };
}

pub fn keep(name: &str) {
    // SAFETY: as for `play`.
    unsafe { keep_song(name.as_ptr(), name.len()) };
}

pub fn remove(name: &str) {
    // SAFETY: as for `play`.
    unsafe { remove_song(name.as_ptr(), name.len()) };
}

/// Prints what went wrong, for the shell to show.
pub fn complain(problem: &anyhow::Error) {
    // Nowhere is left to report that this failed.
    let _ = writeln!(std::io::stderr(), "audium: {problem:#}");
}
