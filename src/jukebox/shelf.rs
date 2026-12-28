//! What audium keeps between visits: songs, and what it has written down.
//!
//! The songs are files, so they go in the browser's database, and the
//! documents are a few lines of text, so they go in its local storage. A
//! browser may refuse either, in a private window or when the disk is full.
//! Then they last as long as the page does, and nothing else changes.

use std::cell::RefCell;
use std::collections::HashMap;

use js_sys::{Array, Promise};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    File, IdbDatabase, IdbObjectStore, IdbOpenDbRequest, IdbRequest, IdbTransactionMode,
};

use super::News;
use crate::kept::storage;

/// What the name of everything here starts with.
pub const NAMES: &str = "audium";

const DATABASE: &str = "audium";
const SONGS: &str = "songs";

/// What the names of audium's documents start with in local storage, which is
/// one drawer for the whole site.
const DOCUMENTS: &str = "audium/";

/// Which of the site's songs have been removed, one to a line. They would be
/// back on the next visit otherwise. Outside [`DOCUMENTS`], since it is not
/// audium's.
const REMOVED: &str = "audium-removed";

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
    offers: Vec<Offer>,
    /// What was imported since the page was opened, wherever else it went.
    recent: RefCell<HashMap<String, File>>,
}

/// Waits for the database to answer. The `Err` is an event, and says nothing
/// that anybody here could use.
fn answer(request: &IdbRequest) -> JsFuture {
    JsFuture::from(Promise::new(&mut |resolve, reject| {
        let answered = request.clone();
        let done = Closure::once_into_js(move || {
            let result = answered.result().unwrap_or(JsValue::UNDEFINED);
            let _ = resolve.call1(&JsValue::NULL, &result);
        });
        request.set_onsuccess(Some(done.unchecked_ref()));
        request.set_onerror(Some(&reject));
    }))
}

/// Opens the database, making it on the first visit.
#[expect(
    clippy::future_not_send,
    reason = "the browser is single threaded and nothing here crosses a thread"
)]
async fn open_database() -> Option<IdbDatabase> {
    let request: IdbOpenDbRequest = leptos::prelude::window()
        .indexed_db()
        .ok()??
        .open_with_u32(DATABASE, 1)
        .ok()?;
    let opening = request.clone();
    let upgrade = Closure::once_into_js(move || {
        if let Ok(database) = opening
            .result()
            .map(wasm_bindgen::JsCast::unchecked_into::<IdbDatabase>)
        {
            let _ = database.create_object_store(SONGS);
        }
    });
    request.set_onupgradeneeded(Some(upgrade.unchecked_ref()));
    answer(&request).await.ok()?.dyn_into().ok()
}

/// Deletes every song that was imported.
#[expect(
    clippy::future_not_send,
    reason = "the browser is single threaded and nothing here crosses a thread"
)]
pub async fn forget_songs() {
    // Emptied and not deleted, which would wait for every tab that has it open.
    let emptied = open_database().await.and_then(|database| {
        database
            .transaction_with_str_and_mode(SONGS, IdbTransactionMode::Readwrite)
            .ok()?
            .object_store(SONGS)
            .ok()?
            .clear()
            .ok()
    });
    if let Some(emptied) = emptied {
        let _ = answer(&emptied).await;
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
            database: open_database().await,
            offers,
            recent: RefCell::default(),
        }
    }

    fn store(&self, mode: IdbTransactionMode) -> Option<IdbObjectStore> {
        self.database
            .as_ref()?
            .transaction_with_str_and_mode(SONGS, mode)
            .ok()?
            .object_store(SONGS)
            .ok()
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

        let removed = read(REMOVED).unwrap_or_default();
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
            let mut removed = read(REMOVED).unwrap_or_default();
            removed.push_str(name);
            removed.push('\n');
            write(REMOVED, &removed);
        }
    }
}

// -- Documents ----------------------------------------------------------------

fn read(key: &str) -> Option<String> {
    storage()?.get_item(key).ok()?
}

fn write(key: &str, contents: &str) {
    if let Some(storage) = storage() {
        let _ = storage.set_item(key, contents);
    }
}

/// Everything audium has written down.
pub fn documents() -> Vec<News> {
    let Some(storage) = storage() else {
        return Vec::new();
    };
    (0..storage.length().unwrap_or(0))
        .filter_map(|index| {
            let key = storage.key(index).ok()??;
            let name = key.strip_prefix(DOCUMENTS)?.to_owned();
            Some(News::Document(name, storage.get_item(&key).ok()??))
        })
        .collect()
}

pub fn save(name: &str, contents: &str) {
    write(&format!("{DOCUMENTS}{name}"), contents);
}

pub fn discard(name: &str) {
    if let Some(storage) = storage() {
        let _ = storage.remove_item(&format!("{DOCUMENTS}{name}"));
    }
}
