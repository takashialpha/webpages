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

impl Kept {
    /// What a name stands for, as the `forget` command has them.
    #[must_use]
    pub const fn named(name: &str) -> &'static [Self] {
        match name.as_bytes() {
            b"home" => &[Self::Home],
            b"audium" => &[Self::Audium],
            b"doom" => &[Self::Doom],
            b"all" => &[Self::Home, Self::Audium, Self::Doom],
            _ => &[],
        }
    }
}

#[cfg(feature = "hydrate")]
pub use browser::{forget, home, keep_home, storage};

#[cfg(feature = "hydrate")]
mod browser {
    use web_sys::Storage;

    use super::Kept;
    use crate::{doom, jukebox};

    /// Where the archive is, in the storage the whole site shares.
    const HOME: &str = "home";

    pub fn storage() -> Option<Storage> {
        leptos::prelude::window().local_storage().ok()?
    }

    /// The archive, or nothing: a first visit, or a browser that keeps none.
    pub fn home() -> Vec<u8> {
        let read = || {
            let text = storage()?.get_item(HOME).ok()??;
            let bytes = leptos::prelude::window().atob(&text).ok()?;
            // What it decodes to is a byte to a character.
            bytes
                .chars()
                .map(|letter| u8::try_from(u32::from(letter)).ok())
                .collect::<Option<Vec<_>>>()
        };
        read().unwrap_or_default()
    }

    /// Keeps the archive, as the text it arrives as. Empty is a home directory
    /// nobody changed. Whether there was room.
    pub fn keep_home(archive: &str) -> bool {
        storage().is_some_and(|storage| {
            if archive.is_empty() {
                storage.remove_item(HOME).is_ok()
            } else {
                storage.set_item(HOME, archive).is_ok()
            }
        })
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
            Kept::Home => {
                keep_home("");
            }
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
#[must_use]
pub const fn home() -> Vec<u8> {
    Vec::new()
}

#[cfg(not(feature = "hydrate"))]
#[must_use]
pub const fn keep_home(_archive: &str) -> bool {
    false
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
