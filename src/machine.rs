//! The computer swagsh runs on: a small Linux in v86, a pc written in
//! WebAssembly and JavaScript, all of it in the visitor's own browser.
//!
//! This fetches the parts, puts them together and passes bytes along. It knows
//! nothing about what they say: the terminal is on one serial line, and
//! `requests.rs` is what goes over the others. How the parts are made is `vm/`.

/// The emulator itself, which is a script and not something handed to one. The
/// names of the parts are the ones `just vm` gives them.
const EMULATOR: &str = "v86.js";

/// The serial lines, as `vm/root/etc/inittab` has them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// What is typed and what is printed.
    Terminal,
    /// What the machine asks of the page, and how large the page says it is.
    Requests,
    /// What the page answers.
    Answers,
}

#[cfg(feature = "hydrate")]
pub use browser::Machine;

#[cfg(feature = "hydrate")]
mod browser {
    use std::cell::Cell;
    use std::rc::Rc;

    use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::convert::{FromWasmAbi, ReturnWasmAbi};
    use wasm_bindgen::prelude::JsValue;
    use wasm_bindgen_futures::{JsFuture, future_to_promise};

    use super::{EMULATOR, Line};
    use crate::network;

    /// Twice what Linux needs, because the emulator puts the root filesystem 64
    /// megabytes in and it has to land somewhere. What is never touched costs
    /// the visitor nothing.
    const MEMORY: u32 = 128 << 20;
    /// Nothing looks at the screen, and it has to have one.
    const VIDEO: u32 = 1 << 20;

    /// Quiet, because the terminal is the kernel's console too and the first
    /// thing on it should be swagsh.
    const KERNEL_LINE: &str = "console=ttyS0 quiet loglevel=0 tsc=reliable";

    /// A machine that is running. Handles to it are cheap and all the same one.
    #[derive(Clone)]
    pub struct Machine {
        emulator: JsValue,
        send: Function,
    }

    /// One of the parts: where it is, and how large, which is what lets the
    /// page say how far along it is.
    struct Part {
        name: String,
        url: String,
        size: f64,
    }

    /// Reads the manifest, one `name: file size` to a line.
    fn parts(manifest: &str) -> Vec<Part> {
        manifest
            .lines()
            .filter_map(|line| {
                let (name, rest) = line.split_once(": ")?;
                let (file, size) = rest.split_once(' ')?;
                Some(Part {
                    name: name.to_owned(),
                    url: format!("/vm/{file}"),
                    size: size.trim().parse().ok()?,
                })
            })
            .collect()
    }

    impl Machine {
        /// Fetches the parts and switches it on.
        ///
        /// `home` is a second root filesystem, unpacked over the first: the
        /// files kept from the last visit, or nothing.
        ///
        /// `progress` is told how much is here, from 0 to 1. `heard` is told
        /// every byte the machine sends, for as long as it runs.
        ///
        /// # Errors
        ///
        /// A message to show: a part that could not be fetched, or a browser
        /// that cannot run it.
        #[expect(
            clippy::future_not_send,
            reason = "the browser is single threaded and nothing here crosses a thread"
        )]
        pub async fn start(
            manifest: &str,
            home: &[u8],
            progress: impl Fn(f64) + 'static,
            heard: impl Fn(Line, u8) + 'static,
        ) -> Result<Self, String> {
            let parts = fetch_all(parts(manifest), progress).await?;
            let part = |name: &str| {
                parts
                    .iter()
                    .find(|(part, _)| part == name)
                    .map(|(_, bytes)| bytes.clone())
                    .ok_or_else(|| format!("{name} is not in this build of the site"))
            };
            // The way it wants a file that has been fetched already.
            let wrap = |bytes: &Uint8Array| object(&[("buffer", bytes.buffer().into())]);
            let file = |name: &str| Ok::<_, String>(wrap(&part(name)?));
            let root = followed_by(&part("root.gz")?, home);

            let options = object(&[
                ("wasm_fn", processor(part("v86.wasm")?)),
                ("bios", file("seabios.bin")?),
                ("vga_bios", file("vgabios.bin")?),
                ("bzimage", file("kernel.bin")?),
                ("initrd", wrap(&root)),
                ("cmdline", KERNEL_LINE.into()),
                ("memory_size", MEMORY.into()),
                ("vga_memory_size", VIDEO.into()),
                // The lines the page and the machine talk over.
                ("uart1", true.into()),
                ("uart2", true.into()),
                // It has no keyboard, mouse or speaker of its own: left to
                // itself it would listen to the whole page for keys.
                ("disable_keyboard", true.into()),
                ("disable_mouse", true.into()),
                ("disable_speaker", true.into()),
                // A network that is the page. See `network.rs`.
                (
                    "net_device",
                    object(&[
                        ("type", "ne2k".into()),
                        ("relay_url", "fetch".into()),
                        ("dns_method", "doh".into()),
                    ]),
                ),
                ("autostart", true.into()),
            ]);

            let failed = |error: JsValue| format!("the machine did not start: {}", say(&error));
            let constructor = Reflect::get(&js_sys::global(), &"V86".into())
                .and_then(JsCast::dyn_into::<Function>)
                .map_err(failed)?;
            let emulator =
                Reflect::construct(&constructor, &Array::of1(&options)).map_err(failed)?;

            let heard = Rc::new(heard);
            for (line, event) in [
                (Line::Terminal, "serial0-output-byte"),
                (Line::Requests, "serial1-output-byte"),
            ] {
                let heard = Rc::clone(&heard);
                method(&emulator, "add_listener")
                    .and_then(|listen| {
                        let byte = forever(move |byte: u8| heard(line, byte));
                        listen.call2(&emulator, &event.into(), &byte)
                    })
                    .map_err(failed)?;
            }

            let plugged_in = emulator.clone();
            // It has one only once it is set up. Without this it still has it.
            let ready = forever(move |_: JsValue| {
                let _ = network::attach(&plugged_in);
            });
            method(&emulator, "add_listener")
                .and_then(|listen| listen.call2(&emulator, &"emulator-loaded".into(), &ready))
                .map_err(failed)?;

            let send = method(&emulator, "serial_send_bytes").map_err(failed)?;
            Ok(Self { emulator, send })
        }

        /// Sends bytes down a line.
        pub fn send(&self, line: Line, bytes: &[u8]) {
            let number: u8 = match line {
                Line::Terminal => 0,
                Line::Requests => 1,
                Line::Answers => 2,
            };
            // It only queues them, so there is nothing for it to refuse.
            let _ = self
                .send
                .call2(&self.emulator, &number.into(), &Uint8Array::from(bytes));
        }
    }

    /// One root filesystem after another, which is how Linux takes more than one:
    /// each has to start at a multiple of four bytes.
    fn followed_by(first: &Uint8Array, second: &[u8]) -> Uint8Array {
        let start = first.length().next_multiple_of(4);
        let mut bytes = first.to_vec();
        bytes.resize(start as usize, 0);
        bytes.extend_from_slice(second);
        Uint8Array::from(bytes.as_slice())
    }

    /// Everything at once, and counted together: it is one wait to whoever is
    /// waiting.
    #[expect(
        clippy::future_not_send,
        reason = "the browser is single threaded and nothing here crosses a thread"
    )]
    async fn fetch_all(
        parts: Vec<Part>,
        progress: impl Fn(f64) + 'static,
    ) -> Result<Vec<(String, Uint8Array)>, String> {
        let total: f64 = parts.iter().map(|part| part.size).sum();
        let here = Cell::new(0.0);
        let arrived = Rc::new(move |bytes: f64| {
            here.set(here.get() + bytes);
            progress(here.get() / total);
        });

        // Each with its name, because the names go with the parts.
        let (names, fetching): (Vec<_>, Vec<_>) = parts
            .into_iter()
            .map(|part| {
                let name = part.name.clone();
                let arrived = Rc::clone(&arrived);
                let fetching = future_to_promise(async move {
                    if part.name == EMULATOR {
                        load_script(&part.url).await?;
                        arrived(part.size);
                        return Ok(JsValue::UNDEFINED);
                    }
                    fetch(&part, &*arrived).await.map(JsValue::from)
                });
                (name, fetching)
            })
            .unzip();
        // Its failures are messages already, from the two below.
        let fetched = JsFuture::from(Promise::all(&fetching.into_iter().collect::<Array>()))
            .await
            .map_err(|error| say(&error))?;

        Ok(names
            .into_iter()
            .zip(Array::from(&fetched).iter())
            .filter_map(|(name, bytes)| Some((name, bytes.dyn_into().ok()?)))
            .collect())
    }

    /// One part, counted as it arrives.
    #[expect(
        clippy::future_not_send,
        reason = "the browser is single threaded and nothing here crosses a thread"
    )]
    async fn fetch(part: &Part, arrived: &dyn Fn(f64)) -> Result<Uint8Array, JsValue> {
        let lost = |_| JsValue::from(format!("{} could not be fetched", part.name));

        let response: web_sys::Response =
            JsFuture::from(leptos::prelude::window().fetch_with_str(&part.url))
                .await
                .map_err(lost)?
                .unchecked_into();
        if !response.ok() {
            return Err(format!("{}: {}", part.name, response.status()).into());
        }
        let reader: web_sys::ReadableStreamDefaultReader = response
            .body()
            .ok_or_else(|| lost(JsValue::NULL))?
            .get_reader()
            .unchecked_into();

        let mut bytes = Vec::new();
        loop {
            let read = JsFuture::from(reader.read()).await.map_err(lost)?;
            let Ok(chunk) = Reflect::get(&read, &"value".into())?.dyn_into::<Uint8Array>() else {
                break;
            };
            arrived(f64::from(chunk.length()));
            bytes.extend(chunk.to_vec());
        }
        Ok(Uint8Array::from(bytes.as_slice()))
    }

    /// The emulator's own script, put on the page the way any script is.
    #[expect(
        clippy::future_not_send,
        reason = "the browser is single threaded and nothing here crosses a thread"
    )]
    async fn load_script(url: &str) -> Result<(), JsValue> {
        let document = leptos::prelude::document();
        let script: web_sys::HtmlElement = document.create_element("script")?.unchecked_into();
        script.set_attribute("src", url)?;
        let loaded = Promise::new(&mut |resolve, reject| {
            script.set_onload(Some(&resolve));
            script.set_onerror(Some(&reject));
        });
        document
            .document_element()
            .ok_or(JsValue::NULL)?
            .append_child(&script)?;
        JsFuture::from(loaded)
            .await
            .map(drop)
            .map_err(|_| format!("{EMULATOR} could not be fetched").into())
    }

    /// How the emulator asks for its processor: it hands over the imports and
    /// wants the exports back.
    fn processor(code: Uint8Array) -> JsValue {
        forever(move |imports: Object| {
            let code = code.to_vec();
            future_to_promise(async move {
                let result =
                    JsFuture::from(js_sys::WebAssembly::instantiate_buffer(&code, &imports))
                        .await?;
                let instance = Reflect::get(&result, &"instance".into())?;
                Reflect::get(&instance, &"exports".into())
            })
        })
    }

    /// A function for the emulator to keep. It lives as long as the page does,
    /// so this does too.
    fn forever<A, R>(function: impl Fn(A) -> R + 'static) -> JsValue
    where
        A: FromWasmAbi + 'static,
        R: ReturnWasmAbi + 'static,
    {
        Closure::<dyn Fn(A) -> R>::new(function).into_js_value()
    }

    fn method(object: &JsValue, name: &str) -> Result<Function, JsValue> {
        Reflect::get(object, &name.into())?.dyn_into()
    }

    fn object(entries: &[(&str, JsValue)]) -> JsValue {
        let object = Object::new();
        for (key, value) in entries {
            // Only a frozen object refuses, and this one is a line old.
            let _ = Reflect::set(&object, &(*key).into(), value);
        }
        object.into()
    }

    /// What a thrown value has to say for itself.
    fn say(error: &JsValue) -> String {
        error
            .as_string()
            .or_else(|| Reflect::get(error, &"message".into()).ok()?.as_string())
            .unwrap_or_else(|| "no reason given".to_owned())
    }
}

/// The server has no browser to run one in. Here so the terminal compiles there.
#[cfg(not(feature = "hydrate"))]
#[derive(Clone)]
pub struct Machine;

#[cfg(not(feature = "hydrate"))]
impl Machine {
    /// # Errors
    ///
    /// Always.
    pub fn start(
        _manifest: &str,
        _home: &[u8],
        _progress: impl Fn(f64) + 'static,
        _heard: impl Fn(Line, u8) + 'static,
    ) -> std::future::Ready<Result<Self, String>> {
        std::future::ready(Err(format!("no browser to run {EMULATOR} in")))
    }

    pub const fn send(&self, _line: Line, _bytes: &[u8]) {}
}
