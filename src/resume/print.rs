//! The button that turns the resume page into a PDF.

use leptos::prelude::*;

/// Opens the browser's print dialog, where "save as PDF" is one of the
/// printers. The print styles in main.css lay the page out for paper, and the
/// file is named after the page title.
///
/// An island, because it is the one thing on the page that does anything.
#[island]
pub fn PrintButton() -> impl IntoView {
    view! {
        <button
            class="print"
            type="button"
            on:click=|_| {
                // Refused only where printing is switched off, as in a
                // sandboxed frame, and then there is nothing else to offer.
                let _ = window().print();
            }
        >
            "download pdf"
        </button>
    }
}
