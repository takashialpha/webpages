//! What the machine's network card is plugged into.
//!
//! v86 answers most of it: it is the router, it asks Cloudflare what address a name has, and it has the browser
//! fetch what is asked for over HTTP. This is what it needs help with.
//!
//! Its answer to a ping is to say yes, whoever was pinged. A page cannot send
//! one, but it can ask the same host for its front page, and that takes a way
//! there and back too. So that is what a ping is here: the reply comes when the
//! host has answered, and never if it does not.

#![cfg(feature = "hydrate")]

use std::cell::RefCell;
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::rc::Rc;

use js_sys::{Function, Promise, Reflect, Uint8Array};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Headers, RequestCache, RequestCredentials, RequestInit, RequestMode};

/// Where the parts of a frame start: its addresses, and the packet in it.
const TO: usize = 0;
const FROM: usize = 6;
const PACKET: usize = 14;

const ICMP: u8 = 1;
const UDP: u8 = 17;
const DNS: u16 = 53;

const ECHO: u8 = 8;

/// An address, and the name somebody looked up to get it. A host only answers a
/// browser that calls it by its name.
type Names = Rc<RefCell<HashMap<Ipv4Addr, String>>>;

/// Takes a hand in the network of an emulator that has been set up.
///
/// # Errors
///
/// Whatever was thrown, if it has no network.
pub fn attach(emulator: &JsValue) -> Result<(), JsValue> {
    let network = Reflect::get(emulator, &"network_adapter".into())?;
    let method = |name: &str| Reflect::get(&network, &name.into())?.dyn_into::<Function>();
    let (send, receive) = (method("send")?, method("receive")?);
    let names = Names::default();

    let machine = (network.clone(), receive);
    let known = Rc::clone(&names);
    let router = network.clone();
    let from_machine = Closure::<dyn Fn(Uint8Array)>::new(move |frame: Uint8Array| {
        if let Some((host, reply)) = pinged(&frame.to_vec()) {
            let name = known.borrow().get(&host).cloned();
            let (network, receive) = machine.clone();
            leptos::task::spawn_local(async move {
                if !host.is_private() && answers(&name.unwrap_or_else(|| host.to_string())).await {
                    let _ = receive.call1(&network, &Uint8Array::from(reply.as_slice()));
                }
            });
        } else {
            let _ = send.call1(&router, &frame);
        }
    });

    let (network_too, receive) = (network.clone(), method("receive")?);
    let to_machine = Closure::<dyn Fn(Uint8Array)>::new(move |frame: Uint8Array| {
        if let Some((name, addresses)) = looked_up(&frame.to_vec()) {
            let mut names = names.borrow_mut();
            names.extend(addresses.into_iter().map(|address| (address, name.clone())));
        }
        let _ = receive.call1(&network_too, &frame);
    });

    let fetch = Closure::<dyn Fn(String, RequestInit) -> Promise>::new(fetch_plainly);
    Reflect::set(&network, &"send".into(), &from_machine.into_js_value())?;
    Reflect::set(&network, &"receive".into(), &to_machine.into_js_value())?;
    Reflect::set(&network, &"fetch".into(), &fetch.into_js_value())?;
    Ok(())
}

/// Fetches something without saying it is for wget. A browser asks a site first
/// whether it may send a header like that, and the answer is often no, where the
/// same request without it is let through.
#[expect(clippy::needless_pass_by_value, reason = "called from JavaScript")]
fn fetch_plainly(url: String, options: RequestInit) -> Promise {
    if let Ok(headers) = options.get_headers().dyn_into::<Headers>() {
        let _ = headers.delete("user-agent");
    }
    leptos::prelude::window().fetch_with_str_and_init(&url, &options)
}

/// Whether a host has anything to say. What it says is nobody's business here,
/// so it does not have to agree to being asked.
#[expect(
    clippy::future_not_send,
    reason = "the browser is single threaded and nothing here crosses a thread"
)]
async fn answers(host: &str) -> bool {
    let options = RequestInit::new();
    options.set_method("HEAD");
    options.set_mode(RequestMode::NoCors);
    options.set_cache(RequestCache::NoStore);
    options.set_credentials(RequestCredentials::Omit);
    options.set_referrer_policy(web_sys::ReferrerPolicy::NoReferrer);
    let asked =
        leptos::prelude::window().fetch_with_str_and_init(&format!("https://{host}/"), &options);
    JsFuture::from(asked).await.is_ok()
}

/// The packet in a frame: which protocol it is, and where what it carries
/// starts.
fn carried(frame: &[u8]) -> Option<(u8, usize)> {
    let packet = frame.get(PACKET..)?;
    let ipv4 = frame.get(12..PACKET)? == [8, 0];
    let start = PACKET + usize::from(packet.first()? & 15) * 4;
    ipv4.then_some((*packet.get(9)?, start))
}

/// Who a ping is for, if a frame is one, and the reply to it: the same thing the
/// other way round.
fn pinged(frame: &[u8]) -> Option<(Ipv4Addr, Vec<u8>)> {
    let (ICMP, start) = carried(frame)? else {
        return None;
    };
    let host: [u8; 4] = frame.get(PACKET + 16..PACKET + 20)?.try_into().ok()?;
    let host = Ipv4Addr::from(host);
    // The router is v86, and says so itself.
    if *frame.get(start)? != ECHO || host == Ipv4Addr::new(192, 168, 86, 1) {
        return None;
    }

    let mut reply = frame.to_vec();
    let (to, from) = reply.split_at_mut(FROM);
    to[TO..].swap_with_slice(from.get_mut(..6)?);
    let addresses = reply.get_mut(PACKET + 12..PACKET + 20)?;
    let (from, to) = addresses.split_at_mut(4);
    from.swap_with_slice(to);
    // The sum of it all changes by what this does.
    reply[start] = 0;
    let sum = u16::from_be_bytes(reply.get(start + 2..start + 4)?.try_into().ok()?);
    let (sum, over) = sum.overflowing_add(u16::from_be_bytes([ECHO, 0]));
    reply[start + 2..start + 4].copy_from_slice(&(sum + u16::from(over)).to_be_bytes());
    Some((host, reply))
}

/// The name that was asked for and the addresses it has, if a frame is the
/// answer to that.
fn looked_up(frame: &[u8]) -> Option<(String, Vec<Ipv4Addr>)> {
    let number =
        |from: &[u8], at: usize| Some(u16::from_be_bytes(from.get(at..at + 2)?.try_into().ok()?));
    let (UDP, start) = carried(frame)? else {
        return None;
    };
    if number(frame, start)? != DNS {
        return None;
    }
    let answer = frame.get(start + 8..)?;

    // One question, in parts that say how long they are.
    let mut name = Vec::new();
    let mut at = 12;
    loop {
        let length = usize::from(*answer.get(at)?);
        at += 1;
        if length == 0 {
            break;
        }
        name.push(str::from_utf8(answer.get(at..at + length)?).ok()?);
        at += length;
    }
    at += 4;

    // Then what there is about it: a name again, which is nearly always a
    // pointer to one, then its type, its class, how long it lasts and itself.
    let mut addresses = Vec::new();
    for _ in 0..number(answer, 6)? {
        while !matches!(answer.get(at)?, 0 | 0xc0..) {
            at += 1 + usize::from(answer[at]);
        }
        at += if answer[at] == 0 { 1 } else { 2 };
        let (kind, length) = (number(answer, at)?, usize::from(number(answer, at + 8)?));
        let data = answer.get(at + 10..at + 10 + length)?;
        if let (1, Ok(address)) = (kind, <[u8; 4]>::try_from(data)) {
            addresses.push(Ipv4Addr::from(address));
        }
        at += 10 + length;
    }
    Some((name.join("."), addresses))
}
