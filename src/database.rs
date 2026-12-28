//! The browser's own database, for what is too large for its local storage. Each
//! has one drawer in it, by the name the database has.
//!
//! A browser may refuse one, in a private window or when the disk is full.

#![cfg(feature = "hydrate")]

use js_sys::Promise;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    IdbDatabase, IdbObjectStore, IdbOpenDbRequest, IdbRequest, IdbTransaction, IdbTransactionMode,
};

/// A drawer, opened for one go at it.
pub struct Drawer {
    pub store: IdbObjectStore,
    transaction: IdbTransaction,
}

/// Opens a database, making it on the first visit.
#[expect(
    clippy::future_not_send,
    reason = "the browser is single threaded and nothing here crosses a thread"
)]
pub async fn open(name: &str, drawer: &'static str) -> Option<IdbDatabase> {
    let request: IdbOpenDbRequest = leptos::prelude::window()
        .indexed_db()
        .ok()??
        .open_with_u32(name, 1)
        .ok()?;
    let opening = request.clone();
    let upgrade = Closure::once_into_js(move || {
        if let Ok(database) = opening
            .result()
            .map(wasm_bindgen::JsCast::unchecked_into::<IdbDatabase>)
        {
            let _ = database.create_object_store(drawer);
        }
    });
    request.set_onupgradeneeded(Some(upgrade.unchecked_ref()));
    answer(&request).await.ok()?.dyn_into().ok()
}

/// Waits for the database to answer. The `Err` is an event, and says nothing
/// that anybody here could use.
pub fn answer(request: &IdbRequest) -> JsFuture {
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

impl Drawer {
    pub fn open(database: &IdbDatabase, drawer: &str, mode: IdbTransactionMode) -> Option<Self> {
        let transaction = database.transaction_with_str_and_mode(drawer, mode).ok()?;
        let store = transaction.object_store(drawer).ok()?;
        Some(Self { store, transaction })
    }

    /// Waits until what was done here is on the disk, and says whether it is. A
    /// request that worked can still be undone, when there is no room.
    #[expect(
        clippy::future_not_send,
        reason = "the browser is single threaded and nothing here crosses a thread"
    )]
    pub async fn closed(self) -> bool {
        let closed = Promise::new(&mut |resolve, reject| {
            self.transaction.set_oncomplete(Some(&resolve));
            self.transaction.set_onabort(Some(&reject));
        });
        JsFuture::from(closed).await.is_ok()
    }
}
