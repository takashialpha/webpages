//! What the visitor's browser keeps for the site from one visit to the next, and
//! how to have it forgotten.
//!
//! All of it stays there, and all of it is one home directory: the one on
//! swagsh's machine. `vm/commands/src/keep.rs` tells this what changes in it, and
//! audium and Doom, which run in the page, have their files in it too, machine
//! or not. Only audium's songs are elsewhere, in `jukebox/shelf.rs`, since a few
//! of them are more than the machine has memory.

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kept {
    /// The home directory on swagsh's machine.
    Home,
    /// The songs that were added to audium.
    Songs,
}

#[cfg(feature = "hydrate")]
pub use browser::{Home, document_path, forget};

#[cfg(feature = "hydrate")]
mod browser {
    use home::File;
    use js_sys::{Array, Uint8Array};
    use wasm_bindgen::prelude::JsValue;
    use web_sys::{IdbDatabase, IdbTransactionMode, Storage};

    use super::Kept;
    use crate::database::{self, Drawer, answer};
    use crate::jukebox;

    /// Where the home directory is: a database, and the drawer in it.
    const HOME: &str = "home";

    /// Until the end of December 2026 it was in local storage, all one archive by
    /// that same name, and audium and Doom had names of their own there. This is
    /// what those started with, and the directory their files are in now.
    const BEFORE: [(&str, &str); 3] = [
        ("audium/", ".local/share/audium/"),
        ("audium-removed", ".local/share/audium/removed"),
        ("doom/", ".local/share/doom/doomsav"),
    ];

    /// An ordinary file, and an ordinary directory, that are the visitor's.
    const FILE: u32 = 0o100_644;
    const DIRECTORY: u32 = 0o040_755;
    const GUEST: (u32, u32) = (1000, 1000);

    /// The home directory, as far as it is not what every machine starts with.
    ///
    /// Each file is an archive of its own, by its path: Linux takes any number
    /// of them, one after the other, and in the order the database has them a
    /// directory comes before what is in it.
    #[derive(Clone)]
    pub struct Home(Option<IdbDatabase>);

    fn storage() -> Option<Storage> {
        leptos::prelude::window().local_storage().ok()?
    }

    /// What text from the machine stands for, a character to a byte. That is
    /// also how a path is kept, since one does not have to be text.
    fn decode(text: &str) -> Option<String> {
        leptos::prelude::window().atob(text).ok()
    }

    fn bytes(text: &str) -> Vec<u8> {
        text.chars()
            .filter_map(|letter| u8::try_from(u32::from(letter)).ok())
            .collect()
    }

    /// A byte to a character, the other way round.
    fn text(bytes: &[u8]) -> String {
        bytes.iter().copied().map(char::from).collect()
    }

    /// Whether a path is in one of these directories, or is one.
    fn within(path: &str, places: &[&str]) -> bool {
        places.iter().any(|place| {
            path.strip_prefix(place)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
    }

    /// Where audium has one of its documents.
    #[must_use]
    pub fn document_path(name: &str) -> String {
        let directory = match name {
            "settings.json" => ".config",
            "state.json" => ".local/state",
            _ => ".local/share",
        };
        format!("{directory}/audium/{name}")
    }

    #[expect(
        clippy::future_not_send,
        reason = "the browser is single threaded and nothing here crosses a thread"
    )]
    impl Home {
        pub async fn open() -> Self {
            let home = Self(database::open(HOME, HOME).await);
            home.move_in().await;
            home
        }

        fn drawer(&self, mode: IdbTransactionMode) -> Option<Drawer> {
            Drawer::open(self.0.as_ref()?, HOME, mode)
        }

        /// Brings over what was kept the old way. Each goes from there only once
        /// it is here, since the browser may have no room for it.
        async fn move_in(&self) {
            let Some(storage) = storage() else { return };
            let names: Vec<String> = (0..storage.length().unwrap_or(0))
                .filter_map(|index| storage.key(index).ok()?)
                .filter(|name| {
                    name == HOME || BEFORE.iter().any(|(before, _)| name.starts_with(before))
                })
                .collect();
            if names.is_empty() || self.0.is_none() {
                return;
            }
            for name in &names {
                let Some(old) = storage.get_item(name).ok().flatten() else {
                    continue;
                };
                let drawer = if name == HOME {
                    let old = decode(&old).map_or_default(|old| bytes(&old));
                    self.drawer(IdbTransactionMode::Readwrite).filter(|drawer| {
                        home::unpack(&old).all(|File { path, archive, .. }| {
                            drawer
                                .store
                                .put_with_key(&Uint8Array::from(archive), &text(path).into())
                                .is_ok()
                        })
                    })
                } else if let Some(id) = name.strip_prefix("doom/") {
                    self.put(&format!("{}{id}.dsg", BEFORE[2].1), &bytes(&old))
                } else if let Some(document) = name.strip_prefix("audium/") {
                    self.put(&document_path(document), old.as_bytes())
                } else {
                    self.put(BEFORE[1].1, old.as_bytes())
                };
                if let Some(drawer) = drawer
                    && drawer.closed().await
                {
                    let _ = storage.remove_item(name);
                }
            }
        }

        /// The files in some directories, by their paths from the home directory.
        pub async fn files(&self, places: &[&str]) -> Vec<(String, Vec<u8>)> {
            let archive = self.archive().await;
            home::unpack(&archive)
                .filter(|file| file.mode & 0o170_000 == FILE & 0o170_000)
                .filter_map(|file| {
                    let path = text(file.path);
                    let path = path.strip_prefix(home::HOME)?.strip_prefix('/')?;
                    within(path, places).then(|| (path.to_owned(), file.contents.to_vec()))
                })
                .collect()
        }

        /// The same, for the machine, with the directories too.
        pub async fn handed(&self, places: &[&str]) -> String {
            let archive = self.archive().await;
            let files: Vec<u8> = home::unpack(&archive)
                .filter(|file| {
                    text(file.path)
                        .strip_prefix(home::HOME)
                        .and_then(|path| path.strip_prefix('/'))
                        .is_some_and(|path| within(path, places))
                })
                .flat_map(|file| file.archive.to_vec())
                .collect();
            leptos::prelude::window()
                .btoa(&text(&files))
                .unwrap_or_default()
        }

        /// Writes a file of the page's own. The order these are asked for in is
        /// the order they happen in, so nobody has to wait.
        pub fn write(&self, path: &str, contents: &[u8]) {
            self.put(path, contents);
        }

        /// The same, for whoever does want to know: it is there once this closes.
        fn put(&self, path: &str, contents: &[u8]) -> Option<Drawer> {
            // Its directories first, unless they are there: Linux does not make
            // the ones that are missing. Each by itself, since one that is there
            // undoes whatever else was asked for with it.
            for (end, _) in path.match_indices('/') {
                let directory = format!("{}/{}", home::HOME, &path[..end]);
                let archive = home::pack(directory.as_bytes(), DIRECTORY, GUEST, &[]);
                if let Some(drawer) = self.drawer(IdbTransactionMode::Readwrite) {
                    let _ = drawer
                        .store
                        .add_with_key(&Uint8Array::from(archive.as_slice()), &directory.into());
                }
            }
            let path = format!("{}/{path}", home::HOME);
            let archive = home::pack(path.as_bytes(), FILE, GUEST, contents);
            let drawer = self.drawer(IdbTransactionMode::Readwrite)?;
            drawer
                .store
                .put_with_key(&Uint8Array::from(archive.as_slice()), &path.into())
                .ok()?;
            Some(drawer)
        }

        pub fn remove(&self, path: &str) {
            if let Some(drawer) = self.drawer(IdbTransactionMode::Readwrite) {
                let _ = drawer
                    .store
                    .delete(&format!("{}/{path}", home::HOME).into());
            }
        }

        /// All of it, for Linux to unpack. Nothing on a first visit, or in a
        /// browser that keeps none.
        pub async fn archive(&self) -> Vec<u8> {
            let Some(files) = self
                .drawer(IdbTransactionMode::Readonly)
                .and_then(|drawer| drawer.store.get_all().ok())
            else {
                return Vec::new();
            };
            let files = answer(&files).await.unwrap_or(JsValue::UNDEFINED);
            Array::from(&files)
                .iter()
                .flat_map(|file| Uint8Array::new(&file).to_vec())
                .collect()
        }

        /// Keeps a change, as the machine tells it: a path, and the file as it is
        /// now, or no file. Whether there was room.
        pub async fn keep(&self, change: &str) -> bool {
            let (path, file) = change.split_once(' ').unwrap_or((change, ""));
            let (Some(path), Some(file)) = (decode(path), decode(file)) else {
                return false;
            };
            let Some(drawer) = self.drawer(IdbTransactionMode::Readwrite) else {
                return false;
            };
            let path = JsValue::from_str(&path);
            let asked = if file.is_empty() {
                drawer.store.delete(&path)
            } else {
                let file = Uint8Array::from(bytes(&file).as_slice());
                drawer.store.put_with_key(&file, &path)
            };
            asked.is_ok() && drawer.closed().await
        }

        /// Waits for every change so far, since each has its turn.
        pub async fn settled(&self) {
            if let Some(drawer) = self.drawer(IdbTransactionMode::Readwrite)
                && drawer.store.count().is_ok()
            {
                drawer.closed().await;
            }
        }

        async fn empty(&self) {
            if let Some(drawer) = self.drawer(IdbTransactionMode::Readwrite)
                && drawer.store.clear().is_ok()
            {
                drawer.closed().await;
            }
        }
    }

    #[expect(
        clippy::future_not_send,
        reason = "the browser is single threaded and nothing here crosses a thread"
    )]
    pub async fn forget(what: Kept) {
        match what {
            Kept::Home => Home::open().await.empty().await,
            Kept::Songs => {
                Home::open().await.remove(jukebox::REMOVED);
                jukebox::forget_songs().await;
            }
        }
    }
}

/// The server keeps nothing. Here so the islands compile there.
#[cfg(not(feature = "hydrate"))]
pub fn forget(_what: Kept) -> std::future::Ready<()> {
    std::future::ready(())
}

#[cfg(not(feature = "hydrate"))]
#[derive(Clone)]
pub struct Home;

#[cfg(not(feature = "hydrate"))]
impl Home {
    pub fn open() -> std::future::Ready<Self> {
        std::future::ready(Self)
    }

    pub fn archive(&self) -> std::future::Ready<Vec<u8>> {
        std::future::ready(Vec::new())
    }

    pub fn keep(&self, _change: &str) -> std::future::Ready<bool> {
        std::future::ready(false)
    }

    pub fn handed(&self, _places: &[&str]) -> std::future::Ready<String> {
        std::future::ready(String::new())
    }

    pub fn settled(&self) -> std::future::Ready<()> {
        std::future::ready(())
    }
}

/// How far along a [`Reset`] is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Offered,
    Asked,
    Done,
}

/// A button that forgets one of them. Pressed twice, because there is no way
/// back.
#[island]
pub fn Reset(what: Kept) -> impl IntoView {
    let step = RwSignal::new(Step::Offered);
    let press = move |_| match step.get_untracked() {
        Step::Offered => step.set(Step::Asked),
        Step::Asked => leptos::task::spawn_local(async move {
            forget(what).await;
            step.set(Step::Done);
        }),
        Step::Done => {}
    };

    view! {
        <button
            class="button reset"
            type="button"
            disabled=move || step.get() == Step::Done
            on:click=press
            on:blur=move |_| {
                if step.get_untracked() == Step::Asked {
                    step.set(Step::Offered);
                }
            }
        >
            <span aria-live="polite">
                {move || match step.get() {
                    Step::Offered => "reset",
                    Step::Asked => "press again to delete",
                    Step::Done => "deleted",
                }}
            </span>
        </button>
    }
}
