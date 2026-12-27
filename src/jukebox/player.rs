//! Playing songs, which the browser does: one `<audio>` element that is never
//! on the page.
//!
//! One element for every song, not one each. A browser that will not make a
//! sound before somebody has pressed something remembers that they have by the
//! element.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::HtmlAudioElement;

use super::shelf::{Shelf, Source};
use super::{News, Queue};

/// What position is when there is no song: before any beginning.
const NOWHERE: f64 = -1.0;

/// The song that is on.
struct Song {
    name: String,
    /// What audium knows this time of playing it by.
    id: u64,
    /// Where to start, once there is something to start.
    at: f64,
    paused: bool,
    /// Whether the element has it, rather than what was on before.
    ready: bool,
}

struct Inner {
    element: HtmlAudioElement,
    song: RefCell<Option<Song>>,
    /// An address made for a song out of the shelf, which holds on to it until
    /// it is given back.
    address: RefCell<Option<String>>,
    news: Queue,
}

/// Something the element says, and what is done about it.
type Event = (&'static str, fn(&Rc<Inner>));

/// The same, once it is listening.
type Listener = (&'static str, Closure<dyn FnMut()>);

pub struct Player {
    inner: Rc<Inner>,
    shelf: Rc<Shelf>,
    /// What the element calls, kept for as long as it might.
    listeners: Vec<Listener>,
}

impl Player {
    pub fn new(shelf: Rc<Shelf>, news: Queue) -> Result<Self, String> {
        let element =
            HtmlAudioElement::new().map_err(|_| "this browser cannot play sound".to_owned())?;
        element.set_preload("auto");
        let inner = Rc::new(Inner {
            element,
            song: RefCell::default(),
            address: RefCell::default(),
            news,
        });

        let events: [Event; 3] = [
            ("loadedmetadata", Inner::arrived),
            ("ended", Inner::ended),
            ("error", Inner::failed),
        ];
        let listeners = events
            .into_iter()
            .map(|(event, react)| {
                let heard = Rc::clone(&inner);
                let listener = Closure::<dyn FnMut()>::new(move || react(&heard));
                let _ = inner
                    .element
                    .add_event_listener_with_callback(event, listener.as_ref().unchecked_ref());
                (event, listener)
            })
            .collect();
        Ok(Self {
            inner,
            shelf,
            listeners,
        })
    }

    /// Plays a song from `at` seconds, or has it ready there when `paused`.
    pub fn play(&self, name: &str, at: f64, paused: bool, id: u64) {
        let inner = &self.inner;
        let same =
            inner.song.borrow().as_ref().is_some_and(|song| {
                song.ready && song.name == name && inner.element.error().is_none()
            });
        inner.song.replace(Some(Song {
            name: name.to_owned(),
            id,
            at,
            paused,
            ready: same,
        }));
        // Another place in the song that is on, which is what seeking is.
        if same {
            inner.element.set_current_time(at);
            inner.go();
            return;
        }

        let _ = inner.element.pause();
        if inner.address.borrow().is_none() && inner.element.src().is_empty() {
            // Nothing to load yet, but whoever pressed the key is still here,
            // and they will not be once the song has been found.
            inner.element.load();
        }
        let inner = Rc::clone(inner);
        let songs = Rc::clone(&self.shelf);
        let name = name.to_owned();
        leptos::task::spawn_local(async move {
            let source = songs.find(&name).await;
            // Something else may have been put on since.
            if inner
                .song
                .borrow()
                .as_ref()
                .is_some_and(|song| song.id == id)
            {
                match source {
                    Some(source) => inner.load(source),
                    None => inner.fail("it is not in this browser any more"),
                }
            }
        });
    }

    pub fn pause(&self) {
        self.set_paused(true);
    }

    pub fn resume(&self) {
        self.set_paused(false);
    }

    fn set_paused(&self, paused: bool) {
        let ready = self.inner.song.borrow_mut().as_mut().is_some_and(|song| {
            song.paused = paused;
            song.ready
        });
        if ready {
            self.inner.go();
        }
    }

    pub fn stop(&self) {
        self.inner.song.replace(None);
        let _ = self.inner.element.pause();
    }

    pub fn volume(&self, volume: f32) {
        self.inner
            .element
            .set_volume(f64::from(volume).clamp(0.0, 1.0));
    }

    pub fn speed(&self, speed: f32) {
        // The default is what a newly loaded song goes back to.
        self.inner
            .element
            .set_default_playback_rate(f64::from(speed));
        self.inner.element.set_playback_rate(f64::from(speed));
    }

    /// Where the song has got to, in seconds. Where it will start, while it is
    /// still on its way.
    pub fn position(&self) -> f64 {
        self.inner.song.borrow().as_ref().map_or(NOWHERE, |song| {
            if song.ready {
                self.inner.element.current_time()
            } else {
                song.at
            }
        })
    }
}

/// Quiet, once nobody is there to stop it.
impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
        for (event, listener) in &self.listeners {
            let _ = self
                .inner
                .element
                .remove_event_listener_with_callback(event, listener.as_ref().unchecked_ref());
        }
        let _ = self.inner.element.remove_attribute("src");
        self.inner.element.load();
        self.inner.let_go();
    }
}

impl Inner {
    fn load(&self, source: Source) {
        self.let_go();
        let address = match source {
            Source::Site(address) => address,
            Source::Shelf(file) => {
                let Ok(address) = web_sys::Url::create_object_url_with_blob(&file) else {
                    self.fail("the browser would not open it");
                    return;
                };
                self.address.replace(Some(address.clone()));
                address
            }
        };
        self.element.set_src(&address);
        self.element.load();
    }

    /// Gives back the last address made, and with it the song.
    fn let_go(&self) {
        if let Some(address) = self.address.take() {
            let _ = web_sys::Url::revoke_object_url(&address);
        }
    }

    /// The element knows what it has been given, which is when it can be told
    /// where in it to start.
    fn arrived(self: &Rc<Self>) {
        let at = self.song.borrow_mut().as_mut().and_then(|song| {
            let first = !song.ready;
            song.ready = true;
            first.then_some(song.at)
        });
        if let Some(at) = at {
            if at > 0.0 {
                self.element.set_current_time(at);
            }
            self.go();
        }
    }

    /// Makes the element do what the song is supposed to be doing.
    fn go(self: &Rc<Self>) {
        let Some((id, paused)) = self
            .song
            .borrow()
            .as_ref()
            .map(|song| (song.id, song.paused))
        else {
            return;
        };
        if paused {
            let _ = self.element.pause();
            return;
        }
        let Ok(started) = self.element.play() else {
            return;
        };
        let inner = Rc::clone(self);
        leptos::task::spawn_local(async move {
            let Err(problem) = JsFuture::from(started).await else {
                return;
            };
            // Being told to stop before it had started is no problem, and one
            // with the song itself comes as an `error`.
            let name = js_sys::Reflect::get(&problem, &JsValue::from_str("name"));
            let refused = name.is_ok_and(|name| name == "NotAllowedError");
            let current = inner
                .song
                .borrow()
                .as_ref()
                .is_some_and(|song| song.id == id);
            if refused && current {
                inner.fail("the browser will not play it until you press something");
            }
        });
    }

    fn ended(self: &Rc<Self>) {
        // Late, if the song has been wound back since.
        if self.element.ended()
            && let Some(id) = self.id_if_ready()
        {
            self.news.borrow_mut().push_back(News::Ended(id));
        }
    }

    fn failed(self: &Rc<Self>) {
        // An element with nothing in it has nothing to say about a song.
        let Some(problem) = self.element.error() else {
            return;
        };
        self.fail(match problem.code() {
            web_sys::MediaError::MEDIA_ERR_NETWORK => "it could not be fetched",
            web_sys::MediaError::MEDIA_ERR_DECODE => "the file is damaged",
            _ => "this browser cannot play that kind of file",
        });
    }

    fn fail(&self, why: &str) {
        if let Some(song) = self.song.borrow().as_ref() {
            self.news
                .borrow_mut()
                .push_back(News::Failed(song.id, why.to_owned()));
        }
    }

    fn id_if_ready(&self) -> Option<u64> {
        self.song
            .borrow()
            .as_ref()
            .filter(|song| song.ready)
            .map(|song| song.id)
    }
}
