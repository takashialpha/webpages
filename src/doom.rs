//! Doom, in the terminal. The game is somebody's build of the real one, which
//! `doom/build.sh` fetches; this is the machine it thinks it is on.
//!
//! It is not a guest like the programs in `bin/`: it draws pixels and not
//! characters, wants to know when a key is let go as well as pressed, and has
//! ten imports of its own. They are all here:
//! <https://github.com/jacobenget/doom.wasm>.

#![cfg(feature = "hydrate")]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use js_sys::{Function, Object, Reflect, Uint8Array, WebAssembly};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::JsValue;
use wasm_bindgen::{Clamped, JsCast};
use wasm_bindgen_futures::JsFuture;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, ImageData};

use crate::kept::Home;
use crate::keys::Press;
use crate::program::{Program, Step};
use crate::screen::Screen;

/// Where the saved games are in the home directory, before a number and `.dsg`.
const SAVES: &str = ".local/share/doom/doomsav";

/// Longer than this between frames and nobody was looking, in milliseconds. The
/// game's clock leaves it out, or it would play the time it missed all at once.
const AWAY: f64 = 250.0;

/// The least a key is held for, in milliseconds. The game looks at what is down
/// 35 times a second, and would not see a quicker tap than that.
const TAP: f64 = 60.0;

/// The keys that are not a letter to Doom: what the browser calls each, and what
/// the game's own name for it is. Also `wasd`, which it never heard of, and `f`
/// to fire, because its own key for that is ctrl, and ctrl and `w` closes the
/// page. Enter opens doors as well, to be one key less under a thumb.
const KEYS: [(&str, &str); 19] = [
    ("arrowup", "KEY_UPARROW"),
    ("arrowdown", "KEY_DOWNARROW"),
    ("arrowleft", "KEY_LEFTARROW"),
    ("arrowright", "KEY_RIGHTARROW"),
    ("w", "KEY_UPARROW"),
    ("s", "KEY_DOWNARROW"),
    ("a", "KEY_STRAFE_L"),
    ("d", "KEY_STRAFE_R"),
    (",", "KEY_STRAFE_L"),
    (".", "KEY_STRAFE_R"),
    ("f", "KEY_FIRE"),
    (" ", "KEY_USE"),
    ("shift", "KEY_SHIFT"),
    ("tab", "KEY_TAB"),
    ("escape", "KEY_ESCAPE"),
    ("enter", "KEY_ENTER"),
    ("enter", "KEY_USE"),
    ("backspace", "KEY_BACKSPACE"),
    ("alt", "KEY_ALT"),
];

/// What the game listens for being typed, and only if nothing else comes
/// between the letters. Some of those are bound to something above.
const CHEATS: [&str; 6] = ["iddqd", "idkfa", "idfa", "idclip", "idspispopd", "iddt"];

/// What the game and the page both reach.
#[derive(Default)]
struct Shared {
    memory: Option<WebAssembly::Memory>,
    width: u32,
    height: u32,
    /// The last frame, as the browser wants one.
    pixels: Vec<u8>,
    /// Whether it has been shown.
    fresh: bool,
    /// How much of the time since the page was opened the game was not there
    /// for.
    away: f64,
    /// The saved games, by number.
    saves: BTreeMap<i32, Vec<u8>>,
    /// The last thing it complained of.
    complaint: Option<String>,
}

impl Shared {
    fn view(&self, at: u32, length: u32) -> Option<Uint8Array> {
        let whole = Uint8Array::new(&self.memory.as_ref()?.buffer());
        let end = at.checked_add(length)?;
        (end <= whole.length()).then(|| whole.subarray(at, end))
    }
}

type Handle = Rc<RefCell<Shared>>;

/// A key that is down, as far as the game knows.
#[derive(Default)]
struct Held {
    /// How long it has been, in milliseconds.
    age: f64,
    /// Whether it still is.
    let_go: bool,
}

pub struct Doom {
    shared: Handle,
    exports: JsValue,
    /// What is held down, by the numbers the game has for keys.
    held: BTreeMap<i32, Held>,
    /// As much of a cheat as has been typed.
    cheat: String,
    canvas: Option<CanvasRenderingContext2d>,
}

impl Doom {
    /// Fetches the game and starts it.
    ///
    /// # Errors
    ///
    /// A message to print, if it cannot be fetched or will not run.
    #[expect(
        clippy::future_not_send,
        reason = "the browser is single threaded and nothing here crosses a thread"
    )]
    pub async fn open(url: &str) -> Result<Self, String> {
        let failed = |_| format!("{url}: could not be fetched");
        let response: web_sys::Response =
            JsFuture::from(leptos::prelude::window().fetch_with_str(url))
                .await
                .map_err(failed)?
                .unchecked_into();
        if !response.ok() {
            return Err(format!("{url}: {}", response.status()));
        }
        let bytes = JsFuture::from(response.array_buffer().map_err(failed)?)
            .await
            .map_err(failed)?;

        let home = Home::open().await;
        let shared = Handle::default();
        shared.borrow_mut().saves = home
            .files(home::places("doom"))
            .await
            .into_iter()
            .filter_map(|(path, game)| {
                let id = path.strip_prefix(SAVES)?.strip_suffix(".dsg")?;
                Some((id.parse().ok()?, game))
            })
            .collect();
        let code = Uint8Array::new(&bytes).to_vec();
        let exports = async {
            let made = JsFuture::from(WebAssembly::instantiate_buffer(
                &code,
                &imports(&shared, home),
            ))
            .await?;
            let exports = get(&get(&made, "instance")?, "exports")?;
            shared.borrow_mut().memory = Some(get(&exports, "memory")?.dyn_into()?);
            Ok::<_, JsValue>(exports)
        }
        .await
        .map_err(|_| format!("{url}: this browser cannot run it"))?;

        let doom = Self {
            shared,
            exports,
            held: BTreeMap::new(),
            cheat: String::new(),
            canvas: None,
        };
        if doom.call("initGame", None) {
            Ok(doom)
        } else {
            Err(doom.complaint())
        }
    }

    /// Calls something it exports. Whether it came back.
    fn call(&self, name: &str, argument: Option<i32>) -> bool {
        let Ok(function) = get(&self.exports, name).and_then(JsCast::dyn_into::<Function>) else {
            return false;
        };
        argument
            .map_or_else(
                || function.call0(&JsValue::NULL),
                |argument| function.call1(&JsValue::NULL, &argument.into()),
            )
            .is_ok()
    }

    fn complaint(&self) -> String {
        let said = self.shared.borrow_mut().complaint.take();
        said.unwrap_or_else(|| "doom stopped unexpectedly".to_owned())
    }

    /// The game's numbers for a key. A letter is itself as well as whatever it
    /// is bound to, since it may be the name of a saved game being typed.
    fn numbers(&self, key: &str) -> Vec<i32> {
        let key = key.to_lowercase();
        let bound = KEYS
            .iter()
            .filter(|(name, _)| *name == key)
            .filter_map(|(_, number)| {
                let global: WebAssembly::Global =
                    get(&self.exports, number).ok()?.dyn_into().ok()?;
                get(&global, "value").ok()?.as_f64()
            })
            .map(whole);
        let mut letters = key.chars();
        let letter = match (letters.next(), letters.next()) {
            (Some(letter), None) if letter.is_ascii() => i32::try_from(u32::from(letter)).ok(),
            _ => None,
        };
        bound.chain(letter).collect()
    }

    /// Whether a key is the next letter of a cheat, and so nothing but a letter.
    fn cheats(&mut self, key: &str) -> bool {
        self.cheat.push_str(&key.to_lowercase());
        if !CHEATS.iter().any(|cheat| cheat.starts_with(&self.cheat)) {
            self.cheat.clear();
        }
        !self.cheat.is_empty()
    }

    /// Tells the game of the keys that were let go, once it has seen them.
    fn let_go(&mut self, elapsed: f64) {
        let mut done = Vec::new();
        self.held.retain(|number, held| {
            held.age += elapsed;
            let keep = !held.let_go || held.age < TAP;
            if !keep {
                done.push(*number);
            }
            keep
        });
        for number in done {
            self.call("reportKeyUp", Some(number));
        }
    }

    /// Puts the last frame on the page. The canvas is the terminal's, and there
    /// once the game has been given the screen.
    fn show(&mut self) {
        let mut shared = self.shared.borrow_mut();
        if !shared.fresh {
            return;
        }
        if self.canvas.is_none() {
            self.canvas = find_canvas(shared.width, shared.height);
        }
        if let Some(canvas) = &self.canvas
            && let Ok(image) = ImageData::new_with_u8_clamped_array_and_sh(
                Clamped(&shared.pixels),
                shared.width,
                shared.height,
            )
        {
            let _ = canvas.put_image_data(&image, 0.0, 0.0);
            shared.fresh = false;
        }
    }
}

impl Program for Doom {
    fn frame(&mut self, _screen: &mut Screen, elapsed: f64) -> Step {
        if elapsed > AWAY {
            self.shared.borrow_mut().away += elapsed;
        }
        self.let_go(elapsed);
        // It ends by not coming back, whether somebody quit or it broke, and
        // only in the second case is there a complaint. Quitting is a crash:
        // the way out was left out of this build.
        if !self.call("tickGame", None) {
            let complaint = self.shared.borrow_mut().complaint.take();
            return complaint.map_or(Step::Done, Step::Failed);
        }
        self.show();
        Step::Running
    }

    fn key(&mut self, press: Press<'_>) -> bool {
        let mut numbers = self.numbers(press.key);
        // The letter is the last of them.
        if self.cheats(press.key) && numbers.len() > 1 {
            numbers.drain(..numbers.len() - 1);
        }
        let known = !numbers.is_empty();
        for number in numbers {
            // A key held down is pressed again and again, by the browser.
            let new = !self.held.contains_key(&number);
            self.held.entry(number).or_default().let_go = false;
            if new {
                self.call("reportKeyDown", Some(number));
            }
        }
        known
    }

    fn release(&mut self, key: Option<&str>) {
        let numbers = key.map(|key| self.numbers(key));
        for (number, held) in &mut self.held {
            if numbers
                .as_ref()
                .is_none_or(|numbers| numbers.contains(number))
            {
                held.let_go = true;
            }
        }
    }
}

/// The canvas on the page, made the size of a frame.
fn find_canvas(width: u32, height: u32) -> Option<CanvasRenderingContext2d> {
    let canvas: HtmlCanvasElement = leptos::prelude::document()
        .query_selector(".alt canvas")
        .ok()??
        .dyn_into()
        .ok()?;
    canvas.set_width(width);
    canvas.set_height(height);
    canvas.get_context("2d").ok()??.dyn_into().ok()
}

/// A number that is a key or a length, out of the only kind JavaScript has.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the game's keys are all less than 256"
)]
const fn whole(number: f64) -> i32 {
    number as i32
}

fn get(object: &JsValue, name: &str) -> Result<JsValue, JsValue> {
    Reflect::get(object, &name.into())
}

/// The ten things it asks for.
fn imports(shared: &Handle, home: Home) -> Object {
    let imports = Object::new();
    let module = |name: &str, functions: Vec<(&str, JsValue)>| {
        let module = Object::new();
        for (name, function) in functions {
            let _ = Reflect::set(&module, &name.into(), &function);
        }
        let _ = Reflect::set(&imports, &name.into(), &module);
    };

    let sized = Rc::clone(shared);
    module(
        "loading",
        vec![
            (
                "onGameInit",
                Closure::<dyn FnMut(u32, u32)>::new(move |width: u32, height: u32| {
                    let mut shared = sized.borrow_mut();
                    (shared.width, shared.height) = (width, height);
                })
                .into_js_value(),
            ),
            // Left alone, these two mean the episode it has in it.
            (
                "wadSizes",
                Closure::<dyn FnMut()>::new(|| ()).into_js_value(),
            ),
            (
                "readWads",
                Closure::<dyn FnMut()>::new(|| ()).into_js_value(),
            ),
        ],
    );

    let drawn = Rc::clone(shared);
    module(
        "ui",
        vec![(
            "drawFrame",
            Closure::<dyn FnMut(u32)>::new(move |at: u32| {
                let mut shared = drawn.borrow_mut();
                let length = shared.width * shared.height * 4;
                if let Some(frame) = shared.view(at, length) {
                    shared.pixels.resize(length as usize, 0);
                    frame.copy_to(&mut shared.pixels);
                    // Blue first, and nothing in the last byte, which to the
                    // browser is how solid it is.
                    for pixel in shared.pixels.as_chunks_mut::<4>().0 {
                        pixel.swap(0, 2);
                        pixel[3] = 255;
                    }
                    shared.fresh = true;
                }
            })
            .into_js_value(),
        )],
    );

    let clock = Rc::clone(shared);
    module(
        "runtimeControl",
        vec![(
            "timeInMilliseconds",
            Closure::<dyn FnMut() -> i64>::new(move || now(clock.borrow().away)).into_js_value(),
        )],
    );

    let complained = Rc::clone(shared);
    module(
        "console",
        vec![
            (
                "onInfoMessage",
                Closure::<dyn FnMut()>::new(|| ()).into_js_value(),
            ),
            (
                "onErrorMessage",
                Closure::<dyn FnMut(u32, u32) -> Result<(), JsValue>>::new(
                    move |at: u32, length: u32| {
                        let mut shared = complained.borrow_mut();
                        let said = shared.view(at, length).map(|text| text.to_vec());
                        let said = String::from_utf8_lossy(&said.unwrap_or_default())
                            .trim()
                            .to_owned();
                        shared.complaint = Some(said);
                        // It is for errors and nothing else, and after one this
                        // build goes round in circles for ever, and the page
                        // with it. So it is thrown out of its own call.
                        Err(JsValue::NULL)
                    },
                )
                .into_js_value(),
            ),
        ],
    );

    let measured = Rc::clone(shared);
    let loaded = Rc::clone(shared);
    let kept = Rc::clone(shared);
    module(
        "gameSaving",
        vec![
            (
                "sizeOfSaveGame",
                Closure::<dyn FnMut(i32) -> u32>::new(move |id: i32| {
                    let shared = measured.borrow();
                    let game = shared.saves.get(&id);
                    game.map_or(0, |game| u32::try_from(game.len()).unwrap_or(0))
                })
                .into_js_value(),
            ),
            (
                "readSaveGame",
                Closure::<dyn FnMut(i32, u32) -> u32>::new(move |id: i32, at: u32| {
                    let shared = loaded.borrow();
                    let Some(game) = shared.saves.get(&id) else {
                        return 0;
                    };
                    let length = u32::try_from(game.len()).unwrap_or(0);
                    shared.view(at, length).map_or(0, |room| {
                        room.copy_from(game);
                        length
                    })
                })
                .into_js_value(),
            ),
            (
                "writeSaveGame",
                Closure::<dyn FnMut(i32, u32, u32) -> u32>::new(
                    move |id: i32, at: u32, length: u32| {
                        let mut shared = kept.borrow_mut();
                        let Some(game) = shared.view(at, length).map(|game| game.to_vec()) else {
                            return 0;
                        };
                        home.write(&format!("{SAVES}{id}.dsg"), &game);
                        shared.saves.insert(id, game);
                        length
                    },
                )
                .into_js_value(),
            ),
        ],
    );
    imports
}

/// The game's clock.
#[expect(
    clippy::cast_possible_truncation,
    reason = "no page is open for 300 million years"
)]
fn now(away: f64) -> i64 {
    (crate::clock::since_load_millis() - away) as i64
}
