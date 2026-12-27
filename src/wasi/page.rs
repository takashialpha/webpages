//! The `page` module, which only audium asks for: a player, a shelf, and news
//! of both. The other side of it is bin/audium/src/page.rs, and what answers is
//! [`Jukebox`].

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::closure::Closure;

use super::host::Host;
use super::imports::install;
use crate::jukebox::Jukebox;

/// The module, for an import object.
pub fn build(host: &Rc<RefCell<Host>>, jukebox: &Rc<Jukebox>) -> js_sys::Object {
    let page = js_sys::Object::new();

    /// One import: what it is called, what it takes, and what it does with it,
    /// the host and the jukebox at hand.
    macro_rules! import {
        ($name:literal, |$host:ident, $jukebox:ident $(, $arg:ident: $type:ty)*| $(-> $result:ty)? $body:block) => {
            let ($host, $jukebox) = (Rc::clone(host), Rc::clone(jukebox));
            install(
                &page,
                $name,
                &Closure::<dyn FnMut($($type),*) $(-> $result)?>::new(move |$($arg: $type),*| {
                    let _ = (&$host, &$jukebox);
                    $body
                })
                .into_js_value(),
            );
        };
    }

    import!("next", |host, jukebox| -> u32 { jukebox.next() });
    import!("length", |host, jukebox, part: u32| -> u32 {
        jukebox.part(part).map_or(0, |part| part.length())
    });
    import!("read", |host, jukebox, part: u32, into: u32| {
        if let Some(part) = jukebox.part(part) {
            host.borrow().copy(into, &part);
        }
    });

    import!("play", |host,
                     jukebox,
                     name: u32,
                     len: u32,
                     at: f64,
                     paused: u32,
                     id: u64| {
        let name = host.borrow().text(name, len);
        jukebox.player.play(&name, at, paused != 0, id);
    });
    import!("pause", |host, jukebox| { jukebox.player.pause() });
    import!("resume", |host, jukebox| { jukebox.player.resume() });
    import!("stop", |host, jukebox| { jukebox.player.stop() });
    import!("volume", |host, jukebox, volume: f32| {
        jukebox.player.volume(volume);
    });
    import!("speed", |host, jukebox, speed: f32| {
        jukebox.player.speed(speed);
    });
    import!("position", |host, jukebox| -> f64 {
        jukebox.player.position()
    });

    import!("save", |host,
                     jukebox,
                     name: u32,
                     len: u32,
                     contents: u32,
                     contents_len: u32| {
        let host = host.borrow();
        Jukebox::save(&host.text(name, len), &host.text(contents, contents_len));
    });
    import!("discard", |host, jukebox, name: u32, len: u32| {
        Jukebox::discard(&host.borrow().text(name, len));
    });
    import!("pick", |host, jukebox| { jukebox.pick() });
    import!("keep", |host, jukebox, name: u32, len: u32| {
        jukebox.keep(&host.borrow().text(name, len));
    });
    import!("remove", |host, jukebox, name: u32, len: u32| {
        jukebox.remove(&host.borrow().text(name, len));
    });

    page
}
