//! What audium has in place of a sound card and a disk.
//!
//! audium runs in the page as a guest, and a guest can draw and read keys and
//! nothing else. The rest of what a music player does is here: `player.rs`
//! plays, `shelf.rs` keeps, and this is the two of them with a queue of what
//! has happened, which the guest reads in its own time. All of it is this
//! visitor's own browser; no song that is imported goes anywhere.

#![cfg(feature = "hydrate")]

mod player;
mod shelf;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use js_sys::Uint8Array;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;
use wasm_bindgen_futures::JsFuture;

use player::Player;
use shelf::Shelf;
pub use shelf::{REMOVED, forget_songs};

/// Something for audium to hear about.
pub enum News {
    /// The song played with this id came to its end.
    Ended(u64),
    /// It cannot be played, and why.
    Failed(u64, String),
    /// A song the visitor picked, with all that is in it.
    Song(web_sys::File, Uint8Array),
    /// Something audium saved on an earlier visit.
    Document(String, String),
    /// A song there is, and its tags if it came with the site.
    Stored(String, [String; 4]),
}

impl News {
    /// As the guest gets it: a kind, and parts that are all bytes. The numbers
    /// and the order are the ones in bin/audium/src/page.rs.
    fn parts(&self) -> (u32, Vec<Uint8Array>) {
        let text = |text: &str| Uint8Array::from(text.as_bytes());
        match self {
            Self::Ended(id) => (1, vec![text(&id.to_string())]),
            Self::Failed(id, why) => (2, vec![text(&id.to_string()), text(why)]),
            Self::Song(file, bytes) => (3, vec![text(&file.name()), bytes.clone()]),
            Self::Document(name, contents) => (4, vec![text(name), text(contents)]),
            Self::Stored(name, tags) => (
                5,
                std::iter::once(name)
                    .chain(tags)
                    .map(|part| text(part))
                    .collect(),
            ),
        }
    }
}

/// The queue of it, which everything here adds to.
type Queue = Rc<RefCell<VecDeque<News>>>;

/// The dialog that is open, kept because nothing else would.
type Dialog = Option<(web_sys::HtmlInputElement, Closure<dyn FnMut()>)>;

pub struct Jukebox {
    pub player: Player,
    shelf: Rc<Shelf>,
    news: Queue,
    /// The piece being read.
    parts: RefCell<Vec<Uint8Array>>,
    /// The song in it, until the next piece: audium may ask to have it kept.
    offered: RefCell<Option<web_sys::File>>,
    dialog: RefCell<Dialog>,
}

impl Jukebox {
    /// Opens the shelf, and has everything on it ready to be read. `manifest`
    /// is the songs that come with the site.
    ///
    /// # Errors
    ///
    /// A message to print, in a browser with no sound at all.
    #[expect(
        clippy::future_not_send,
        reason = "the browser is single threaded and nothing here crosses a thread"
    )]
    pub async fn open(manifest: &str) -> Result<Rc<Self>, String> {
        let shelf = Rc::new(Shelf::open(manifest).await);
        let mut news: VecDeque<News> = shelf.documents().await.into();
        news.extend(shelf.songs().await);
        let news = Rc::new(RefCell::new(news));
        Ok(Rc::new(Self {
            player: Player::new(Rc::clone(&shelf), Rc::clone(&news))?,
            shelf,
            news,
            parts: RefCell::default(),
            offered: RefCell::default(),
            dialog: RefCell::default(),
        }))
    }

    /// Moves on to the next piece of news, and says of what kind it is. Zero
    /// when there is none.
    pub fn next(&self) -> u32 {
        let news = self.news.borrow_mut().pop_front();
        let (kind, parts) = news.as_ref().map_or((0, Vec::new()), News::parts);
        self.parts.replace(parts);
        self.offered.replace(match news {
            Some(News::Song(file, _)) => Some(file),
            _ => None,
        });
        kind
    }

    /// One part of the piece being read.
    pub fn part(&self, index: u32) -> Option<Uint8Array> {
        self.parts.borrow().get(index as usize).cloned()
    }

    /// Keeps the song being read about for the next visit.
    pub fn keep(&self, name: &str) {
        let offered = self.offered.borrow_mut().take();
        if let Some(file) = offered.filter(|file| file.name() == name) {
            self.shelf.keep(file);
        }
    }

    pub fn remove(&self, name: &str) {
        self.shelf.remove(name);
    }

    pub fn save(&self, name: &str, contents: &str) {
        self.shelf.save(name, contents);
    }

    pub fn discard(&self, name: &str) {
        self.shelf.discard(name);
    }

    /// Asks the visitor for songs. The dialog is the browser's, and it only
    /// opens for somebody who has just pressed a key.
    pub fn pick(&self) {
        let Ok(input) = leptos::prelude::document()
            .create_element("input")
            .map(wasm_bindgen::JsCast::unchecked_into::<web_sys::HtmlInputElement>)
        else {
            return;
        };
        input.set_type("file");
        input.set_multiple(true);
        input.set_accept("audio/*");

        let picked = input.clone();
        let news = Rc::clone(&self.news);
        let changed = Closure::<dyn FnMut()>::new(move || {
            let Some(files) = picked.files() else { return };
            let files: Vec<web_sys::File> =
                (0..files.length()).filter_map(|at| files.get(at)).collect();
            let news = Rc::clone(&news);
            // One after another: an album at once is an album in memory.
            leptos::task::spawn_local(async move {
                for file in files {
                    // One that cannot be read was moved since it was picked.
                    if let Ok(bytes) = JsFuture::from(file.array_buffer()).await {
                        let song = News::Song(file, Uint8Array::new(&bytes));
                        news.borrow_mut().push_back(song);
                    }
                }
            });
        });
        input.set_onchange(Some(changed.as_ref().unchecked_ref()));
        input.click();
        self.dialog.replace(Some((input, changed)));
    }
}
