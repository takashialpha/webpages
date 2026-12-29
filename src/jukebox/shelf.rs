//! What audium keeps between visits: songs, and what it has written down.
//!
//! Each goes in a database of its own. A browser may refuse one, in a private
//! window or when the disk is full. Then they last as long as the page does, and
//! nothing else changes.

use std::cell::RefCell;
use std::collections::HashMap;

use js_sys::Array;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::JsValue;
use web_sys::{File, IdbDatabase, IdbObjectStore, IdbTransactionMode};

use super::News;
use crate::database::{self, Drawer, answer};

/// Where the songs are: a database, and the drawer in it.
const DATABASE: &str = "audium";
const SONGS: &str = "songs";

/// And what it has written down, text by the name of the document.
const DESK: &str = "audium-documents";
const DOCUMENTS: &str = "documents";

/// Which of the site's songs have been removed, one to a line. They would be
/// back on the next visit otherwise. Kept with the documents, and not one that
/// audium knows of.
const REMOVED: &str = "removed";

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
    songs: Option<IdbDatabase>,
    documents: Option<IdbDatabase>,
    offers: Vec<Offer>,
    /// What is in [`REMOVED`].
    removed: RefCell<String>,
    /// What was imported since the page was opened, wherever else it went.
    recent: RefCell<HashMap<String, File>>,
}

/// Deletes every song that was imported, and every document.
#[expect(
    clippy::future_not_send,
    reason = "the browser is single threaded and nothing here crosses a thread"
)]
pub async fn forget() {
    // Emptied and not deleted, which would wait for every tab that has it open.
    for (database, drawer) in [(DATABASE, SONGS), (DESK, DOCUMENTS)] {
        if let Some(database) = database::open(database, drawer).await
            && let Some(drawer) = Drawer::open(&database, drawer, IdbTransactionMode::Readwrite)
            && drawer.store.clear().is_ok()
        {
            drawer.closed().await;
        }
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
        Self {
            songs: database::open(DATABASE, SONGS).await,
            documents: database::open(DESK, DOCUMENTS).await,
            offers,
            removed: RefCell::default(),
            recent: RefCell::default(),
        }
    }

    fn store(&self, mode: IdbTransactionMode) -> Option<IdbObjectStore> {
        Drawer::open(self.songs.as_ref()?, SONGS, mode).map(|songs| songs.store)
    }

    fn desk(&self, mode: IdbTransactionMode) -> Option<IdbObjectStore> {
        Drawer::open(self.documents.as_ref()?, DOCUMENTS, mode).map(|desk| desk.store)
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
            self.save(REMOVED, &removed);
        }
    }
}

// -- Documents ----------------------------------------------------------------

impl Shelf {
    /// Everything audium has written down. What was removed is with it, so this
    /// is also when the shelf learns of that: ask for it before the songs.
    #[expect(
        clippy::future_not_send,
        reason = "the browser is single threaded and nothing here crosses a thread"
    )]
    pub async fn documents(&self) -> Vec<News> {
        let Some(desk) = self.desk(IdbTransactionMode::Readonly) else {
            return Vec::new();
        };
        let (Ok(names), Ok(contents)) = (desk.get_all_keys(), desk.get_all()) else {
            return Vec::new();
        };
        // Both are listened to before either is waited for, or the second could
        // answer to nobody.
        let (names, contents) = (answer(&names), answer(&contents));
        let (Ok(names), Ok(contents)) = (names.await, contents.await) else {
            return Vec::new();
        };
        let mut documents: Vec<(String, String)> = Array::from(&names)
            .iter()
            .zip(Array::from(&contents).iter())
            .filter_map(|(name, contents)| Some((name.as_string()?, contents.as_string()?)))
            .collect();
        for (_, names) in documents.extract_if(.., |(name, _)| name == REMOVED) {
            self.removed.replace(names);
        }
        documents
            .into_iter()
            .map(|(name, contents)| News::Document(name, contents))
            .collect()
    }

    /// Nobody has to wait for this: a later look comes after it.
    pub fn save(&self, name: &str, contents: &str) {
        if let Some(desk) = self.desk(IdbTransactionMode::Readwrite) {
            let _ = desk.put_with_key(&JsValue::from_str(contents), &JsValue::from_str(name));
        }
    }

    pub fn discard(&self, name: &str) {
        if let Some(desk) = self.desk(IdbTransactionMode::Readwrite) {
            let _ = desk.delete(&JsValue::from_str(name));
        }
    }
}
