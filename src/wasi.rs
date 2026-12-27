//! A WASI preview1 shim, big enough for a terminal program.
//!
//! The browser runs the guest; this only hands it the imports it asks for.
//! Fetching and driving one is here, `host.rs` is the state a running guest
//! has, and `imports.rs` is the operating system it thinks it is talking to.
//!
//! A `wasm32-wasip1` binary that prints, reads, asks the time and exits needs
//! exactly eight WASI calls. Nothing else is stubbed: a missing import fails at
//! instantiation and names itself, which is where it should be noticed.
//!
//! WASI has no screen and no keyboard, so a program that draws uses `tty`:
//!
//! ```text
//! tty::cols() -> u32          tty::rows() -> u32
//! tty::put(x, y, ch, fg, bg)  tty::clear()
//! tty::key() -> i32           // -1 when the queue is empty
//! ```
//!
//! audium also plays songs and keeps them, for which there is `page.rs`.

#![cfg(feature = "hydrate")]

mod host;
mod imports;
mod page;

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::JsValue;

use host::Host;

use crate::jukebox::Jukebox;
use crate::keys::Press;
use crate::program::Step;
use crate::screen::Screen;

/// A guest, instantiated and ready to be driven.
pub struct Guest {
    host: Rc<RefCell<Host>>,
    start: Option<js_sys::Function>,
    frame: Option<js_sys::Function>,
    /// Kept so that it goes when the guest does. The imports hold one too, and
    /// the browser clears those away when it gets round to it, which is no way
    /// to stop a song.
    jukebox: Option<Rc<Jukebox>>,
}

/// What a guest that stopped without saying why gets said about it.
const TRAPPED: &str = "the program stopped unexpectedly";

/// Fetches and instantiates a guest.
///
/// # Errors
///
/// A message to print: could not fetch, not wasm, or wants an import that is
/// not here.
#[expect(
    clippy::future_not_send,
    reason = "the browser is single threaded and nothing here crosses a thread"
)]
pub async fn open(url: &str, jukebox: Option<Rc<Jukebox>>) -> Result<Guest, String> {
    use wasm_bindgen_futures::JsFuture;

    let host = Rc::new(RefCell::new(Host::new()));
    let imports = imports::build(&host, jukebox.as_ref());

    let response = JsFuture::from(leptos::prelude::window().fetch_with_str(url))
        .await
        .map_err(|_| format!("{url}: could not be fetched"))?
        .dyn_into::<web_sys::Response>()
        .map_err(|_| format!("{url}: unexpected answer"))?;
    if !response.ok() {
        return Err(format!("{url}: {}", response.status()));
    }

    let bytes = JsFuture::from(
        response
            .array_buffer()
            .map_err(|_| format!("{url}: no body"))?,
    )
    .await
    .map_err(|_| format!("{url}: body was cut short"))?;

    let result = JsFuture::from(js_sys::WebAssembly::instantiate_buffer(
        &js_sys::Uint8Array::new(&bytes).to_vec(),
        &imports,
    ))
    .await
    .map_err(|error| format!("{url}: {}", describe(&error)))?;

    let instance = js_sys::Reflect::get(&result, &JsValue::from_str("instance"))
        .map_err(|_| format!("{url}: no instance"))?;
    let exports = js_sys::Reflect::get(&instance, &JsValue::from_str("exports"))
        .map_err(|_| format!("{url}: no exports"))?;

    let memory = js_sys::Reflect::get(&exports, &JsValue::from_str("memory"))
        .ok()
        .and_then(|memory| memory.dyn_into::<js_sys::WebAssembly::Memory>().ok())
        .ok_or_else(|| format!("{url}: exports no memory"))?;
    host.borrow_mut().memory = Some(memory);

    let export = |name: &str| {
        js_sys::Reflect::get(&exports, &JsValue::from_str(name))
            .ok()
            .and_then(|value| value.dyn_into::<js_sys::Function>().ok())
    };

    let start = export("_start");
    let frame = export("frame");
    if start.is_none() && frame.is_none() {
        return Err(format!("{url}: exports neither `_start` nor `frame`"));
    }

    Ok(Guest {
        host,
        start,
        frame,
        jukebox,
    })
}

/// The message out of a thrown JS value, which is what names a missing import.
fn describe(error: &JsValue) -> String {
    js_sys::Reflect::get(error, &JsValue::from_str("message"))
        .ok()
        .and_then(|message| message.as_string())
        .or_else(|| error.as_string())
        .unwrap_or_else(|| "could not be instantiated".to_owned())
}

/// How a guest's turn ended.
pub enum Finished {
    /// It returned or exited. Whatever it printed comes with it.
    Exited { code: i32, output: String },
    /// It stopped in a way it did not choose.
    Trapped { output: String },
}

impl Guest {
    /// Whether it draws, rather than printing and exiting.
    #[must_use]
    pub const fn draws(&self) -> bool {
        self.frame.is_some()
    }

    /// Runs a program that prints and exits.
    ///
    /// A trap is the normal ending, since `proc_exit` never returns. The code
    /// recorded just before is what tells a clean exit from a crash.
    pub fn run(&mut self) -> Finished {
        let outcome = self.start.as_ref().map(|start| start.call0(&JsValue::NULL));

        let mut host = self.host.borrow_mut();
        let output = String::from_utf8_lossy(&host.out).into_owned();
        host.out.clear();

        match (host.exit, outcome) {
            (Some(code), _) => Finished::Exited { code, output },
            (None, Some(Err(_))) => Finished::Trapped { output },
            (None, _) => Finished::Exited { code: 0, output },
        }
    }

    /// Lends the screen to the guest for one call and takes it back after.
    /// Swapped rather than shared, so the terminal owns it between frames.
    fn lending<T>(&self, screen: &mut Screen, call: impl FnOnce() -> T) -> T {
        std::mem::swap(screen, &mut self.host.borrow_mut().screen);
        let result = call();
        std::mem::swap(screen, &mut self.host.borrow_mut().screen);
        result
    }

    /// One frame. A guest says zero to carry on, one when it is finished, and
    /// anything else when something went wrong.
    ///
    /// Not called `frame`: the trait the terminal drives this through has a
    /// method by that name, and an inherent one would quietly shadow it.
    pub fn advance(&mut self, screen: &mut Screen, elapsed: f64) -> Step {
        let Some(frame) = self.frame.clone() else {
            return Step::Done;
        };
        let code = self.lending(screen, || {
            frame
                .call1(&JsValue::NULL, &JsValue::from_f64(elapsed))
                .ok()
                .and_then(|code| code.as_f64())
        });
        match code {
            Some(0.0) => Step::Running,
            Some(1.0) => Step::Done,
            _ => Step::Failed(self.last_words()),
        }
    }

    /// What a guest printed before it failed, or that it did.
    fn last_words(&self) -> String {
        let out = std::mem::take(&mut self.host.borrow_mut().out);
        let words = String::from_utf8_lossy(&out).trim().to_owned();
        if words.is_empty() {
            TRAPPED.to_owned()
        } else {
            words
        }
    }

    /// Runs `_start` with the screen lent out, so a guest can set itself up.
    /// One that could not has the first frame to say so in, and what it prints
    /// until then is part of that.
    pub fn begin(&mut self, screen: &mut Screen) {
        let Some(start) = self.start.clone() else {
            return;
        };
        self.lending(screen, || {
            let _ = start.call0(&JsValue::NULL);
        });
    }

    /// Queues a keypress, as the bytes a terminal would send. Whether there are
    /// any: some keys are the browser's.
    pub fn press(&mut self, press: Press<'_>) -> bool {
        let Some(bytes) = press.bytes(false) else {
            return false;
        };
        let keys = bytes.bytes().map(i32::from);
        self.host.borrow_mut().keys.extend(keys);
        true
    }
}

/// Nothing goes on playing after the program that was playing it.
impl Drop for Guest {
    fn drop(&mut self) {
        if let Some(jukebox) = &self.jukebox {
            jukebox.player.stop();
        }
    }
}
