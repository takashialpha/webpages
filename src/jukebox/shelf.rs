//! What audium keeps between visits: songs, and what it has written down.
//!
//! The songs go in a database of their own, and what it has written down goes
//! where it would on any Linux: in the home directory, which the machine in the
//! tty has too. A browser may refuse either, in a private window or when the disk
//! is full. Then they last as long as the page does, and nothing else changes.

use std::cell::RefCell;
use std::collections::HashMap;

use js_sys::Array;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::JsValue;
use web_sys::{File, IdbDatabase, IdbObjectStore, IdbTransactionMode};

use super::News;
use crate::database::{self, Drawer, answer};
use crate::kept::{Home, document_path};

const DATABASE: &str = "audium";
const SONGS: &str = "songs";

/// Which of the site's songs have been removed, one to a line. They would be
/// back on the next visit otherwise.
pub const REMOVED: &str = ".local/share/audium/removed";

/// A song that comes with the site.
struct Offer {
    address: String,
    name: String,
    tags: [String; 4],
}

/// Where a song is.
pub enum Source {
    Site(String),
    Shelf(File),
}

pub struct Shelf {
    database: Option<IdbDatabase>,
    home: Home,
    offers: Vec<Offer>,
    /// What is in [`REMOVED`].
    removed: RefCell<String>,
    /// What was imported since the page was opened, wherever else it went.
    recent: RefCell<HashMap<String, File>>,
}

/// Deletes every song that was imported.
#[expect(
    clippy::future_not_send,
    reason = "the browser is single threaded and nothing here crosses a thread"
)]
pub async fn forget_songs() {
    // Emptied and not deleted, which would wait for every tab that has it open.
    if let Some(database) = database::open(DATABASE, SONGS).await
        && let Some(songs) = Drawer::open(&database, SONGS, IdbTransactionMode::Readwrite)
        && songs.store.clear().is_ok()
    {
        songs.closed().await;
    }
}

impl Shelf {
    /// Opens it. `manifest` is the songs that come with the site, one to a
    /// line, as songs/build.sh wrote them.
    #[expect(
        clippy::future_not_send,
        reason = "the browser is single threaded and nothing here crosses a thread"
    )]
    pub async fn open(manifest: &str) -> Self {
        let offers = manifest
            .lines()
            .filter_map(|line| {
                let mut fields = line.split('\t').map(ToOwned::to_owned);
                Some(Offer {
                    address: fields.next()?,
                    name: fields.next()?,
                    tags: [
                        fields.next()?,
                        fields.next()?,
                        fields.next()?,
                        fields.next()?,
                    ],
                })
            })
            .collect();
        let home = Home::open().await;
        let removed = home.files(&[REMOVED]).await.pop();
        Self {
            database: database::open(DATABASE, SONGS).await,
            home,
            offers,
            removed: RefCell::new(removed.map_or_else(String::new, |(_, names)| text(&names))),
            recent: RefCell::default(),
        }
    }

    fn store(&self, mode: IdbTransactionMode) -> Option<IdbObjectStore> {
        Drawer::open(self.database.as_ref()?, SONGS, mode).map(|songs| songs.store)
    }

    /// Every song there is. An imported one has no tags here: audium keeps
    /// those in a document of its own.
    #[expect(
        clippy::future_not_send,
        reason = "the browser is single threaded and nothing here crosses a thread"
    )]
    pub async fn songs(&self) -> Vec<News> {
        let request = self
            .store(IdbTransactionMode::Readonly)
            .and_then(|store| store.get_all_keys().ok());
        let mut names: Vec<String> = Vec::new();
        if let Some(request) = request
            && let Ok(keys) = answer(&request).await
        {
            names.extend(Array::from(&keys).iter().filter_map(|key| key.as_string()));
        }

        let removed = self.removed.borrow();
        let offered: Vec<News> = self
            .offers
            .iter()
            .filter(|offer| !names.contains(&offer.name))
            .filter(|offer| !removed.lines().any(|name| name == offer.name))
            .map(|offer| News::Stored(offer.name.clone(), offer.tags.clone()))
            .collect();
        names
            .into_iter()
            .map(|name| News::Stored(name, <[String; 4]>::default()))
            .chain(offered)
            .collect()
    }

    #[expect(
        clippy::future_not_send,
        reason = "the browser is single threaded and nothing here crosses a thread"
    )]
    pub async fn find(&self, name: &str) -> Option<Source> {
        if let Some(file) = self.recent.borrow().get(name) {
            return Some(Source::Shelf(file.clone()));
        }
        let request = self
            .store(IdbTransactionMode::Readonly)
            .and_then(|store| store.get(&JsValue::from_str(name)).ok());
        if let Some(request) = request
            && let Ok(found) = answer(&request).await
            && let Ok(file) = found.dyn_into::<File>()
        {
            return Some(Source::Shelf(file));
        }
        self.offers
            .iter()
            .find(|offer| offer.name == name)
            .map(|offer| Source::Site(offer.address.clone()))
    }

    pub fn keep(&self, file: File) {
        let name = file.name();
        if let Some(store) = self.store(IdbTransactionMode::Readwrite) {
            let _ = store.put_with_key(&file, &JsValue::from_str(&name));
        }
        self.recent.borrow_mut().insert(name, file);
    }

    pub fn remove(&self, name: &str) {
        self.recent.borrow_mut().remove(name);
        if let Some(store) = self.store(IdbTransactionMode::Readwrite) {
            let _ = store.delete(&JsValue::from_str(name));
        }
        if self.offers.iter().any(|offer| offer.name == name) {
            let mut removed = self.removed.borrow_mut();
            removed.push_str(name);
            removed.push('\n');
            self.home.write(REMOVED, removed.as_bytes());
        }
    }
}

// -- Documents ----------------------------------------------------------------

impl Shelf {
    /// Everything audium has written down, or somebody has for it.
    #[expect(
        clippy::future_not_send,
        reason = "the browser is single threaded and nothing here crosses a thread"
    )]
    pub async fn documents(&self) -> Vec<News> {
        self.home
            .files(home::places("audium"))
            .await
            .into_iter()
            .filter_map(|(path, contents)| {
                let name = path.rsplit('/').next()?;
                // Where audium would look for it, and nowhere else.
                (document_path(name) == path && path != REMOVED)
                    .then(|| News::Document(name.to_owned(), text(&contents)))
            })
            .collect()
    }

    pub fn save(&self, name: &str, contents: &str) {
        self.home.write(&document_path(name), contents.as_bytes());
    }

    pub fn discard(&self, name: &str) {
        self.home.remove(&document_path(name));
    }
}

fn text(contents: &[u8]) -> String {
    String::from_utf8_lossy(contents).into_owned()
}
