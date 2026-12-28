//! What the visitor's browser keeps for the site from one visit to the next, and
//! how to have it forgotten.
//!
//! All of it stays there. The files on swagsh's machine are kept by this, as the
//! archive `vm/commands/src/keep.rs` makes of them; audium and Doom keep their
//! own, and only the forgetting is here.

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kept {
    /// The home directory on swagsh's machine.
    Home,
    Audium,
    Doom,
}

#[cfg(feature = "hydrate")]
pub use browser::{Home, forget, storage};

#[cfg(feature = "hydrate")]
mod browser {
    use js_sys::{Array, Uint8Array};
    use wasm_bindgen::prelude::JsValue;
    use web_sys::{IdbDatabase, IdbTransactionMode, Storage};

    use super::Kept;
    use crate::database::{self, Drawer, answer};
    use crate::{doom, jukebox};

    /// Where the home directory is: a database, and the drawer in it. Until
    /// December 2026 it was all one archive, by this name in local storage.
    const HOME: &str = "home";

    /// The home directory, as far as it is not what every machine starts with.
    ///
    /// Each file is an archive of its own, by its path: Linux takes any number
    /// of them, one after the other, and in the order the database has them a
    /// directory comes before what is in it.
    #[derive(Clone)]
    pub struct Home(Option<IdbDatabase>);

    pub fn storage() -> Option<Storage> {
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

    /// Takes the old archive apart into one for each file. Every one is a header
    /// of `070701` and thirteen numbers, a name and the contents, and the last
    /// two are filled up to a multiple of four bytes.
    fn apart(archive: &[u8]) -> Vec<(String, &[u8])> {
        let mut files = Vec::new();
        let mut left = archive;
        while let Some(header) = left.get(..110) {
            let number = |which: usize| {
                let digits = header.get(6 + which * 8..14 + which * 8)?;
                usize::from_str_radix(str::from_utf8(digits).ok()?, 16).ok()
            };
            let (Some(size), Some(length)) = (number(6), number(11)) else {
                break;
            };
            let named = (110 + length).next_multiple_of(4);
            let end = named + size.next_multiple_of(4);
            let (Some(file), Some(name)) = (left.get(..end), left.get(110..109 + length)) else {
                break;
            };
            if name == b"TRAILER!!!" {
                break;
            }
            files.push((name.iter().copied().map(char::from).collect(), file));
            left = &left[end..];
        }
        files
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

        /// Brings over what was kept the old way.
        async fn move_in(&self) {
            let old = || decode(&storage()?.get_item(HOME).ok()??);
            let (Some(old), Some(drawer)) = (old(), self.drawer(IdbTransactionMode::Readwrite))
            else {
                return;
            };
            for (name, file) in apart(&bytes(&old)) {
                let _ = drawer
                    .store
                    .put_with_key(&Uint8Array::from(file), &JsValue::from_str(&name));
            }
            if drawer.closed().await {
                delete(HOME);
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

    /// Deletes everything whose name starts with this.
    fn delete(prefix: &str) {
        let Some(storage) = storage() else { return };
        // The names first, because deleting one renumbers the rest.
        let names: Vec<String> = (0..storage.length().unwrap_or(0))
            .filter_map(|index| storage.key(index).ok()?)
            .filter(|name| name.starts_with(prefix))
            .collect();
        for name in names {
            let _ = storage.remove_item(&name);
        }
    }

    #[expect(
        clippy::future_not_send,
        reason = "the browser is single threaded and nothing here crosses a thread"
    )]
    pub async fn forget(what: Kept) {
        match what {
            Kept::Home => Home::open().await.empty().await,
            Kept::Audium => {
                delete(jukebox::NAMES);
                jukebox::forget_songs().await;
            }
            Kept::Doom => delete(doom::SAVES),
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
