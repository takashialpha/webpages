//! The interactive terminal: swagsh, on a Linux of its own, in the page. Or one
//! of the site's own programs, with the terminal to itself.
//!
//! This is the component and the keyboard. What it is made of sits beside it:
//! `session.rs` is the visit, from switching the machine on to answering what
//! it asks for, and `alt.rs` is the screen one of the site's own programs takes
//! and the loop that drives it. Both are `Copy` handles, so the handlers here
//! can hold them without ceremony.

use leptos::ev::{ClipboardEvent, KeyboardEvent, MouseEvent, PointerEvent};
use leptos::html;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

mod alt;
mod session;

use alt::Alt;
pub use session::Visit;
use session::{Session, Stage};

use crate::console::Run;
use crate::keys::Press;
use crate::program::Kind;
use crate::requests::Facts;
use crate::viewport::cell_size;

/// What sits in the input when nothing is being typed. A phone's keyboard does
/// not say that backspace was pressed, only that a character is gone, so there
/// has to be one to take. It has no width and no meaning.
const NOTHING: &str = "\u{200b}";

/// How many characters the loading bar is wide.
const BAR: usize = 20;

/// The keys a phone's keyboard does not have, and what the browser calls them.
const KEYS: [(&str, &str); 6] = [
    ("esc", "Escape"),
    ("tab", "Tab"),
    ("left", "ArrowLeft"),
    ("down", "ArrowDown"),
    ("up", "ArrowUp"),
    ("right", "ArrowRight"),
];

/// Whether anything is selected. `ctrl-c` copies if so, interrupts if not.
#[cfg(feature = "hydrate")]
fn selecting() -> bool {
    window()
        .get_selection()
        .ok()
        .flatten()
        .and_then(|selection| selection.to_string().as_string())
        .is_some_and(|text| !text.is_empty())
}

/// The text of a paste.
#[cfg(feature = "hydrate")]
fn pasted(event: &ClipboardEvent) -> Option<String> {
    event.clipboard_data()?.get_data("text").ok()
}

/// Whether a click landed on a link, which then has somewhere else to be.
#[cfg(feature = "hydrate")]
fn on_link(event: &MouseEvent) -> bool {
    event_target::<web_sys::Element>(event)
        .closest("a")
        .is_ok_and(|link| link.is_some())
}

/// Nothing is pressed, clicked or pasted on the server. These are here so the
/// module compiles there.
#[cfg(not(feature = "hydrate"))]
const fn selecting() -> bool {
    false
}

#[cfg(not(feature = "hydrate"))]
const fn pasted(_event: &ClipboardEvent) -> Option<String> {
    None
}

#[cfg(not(feature = "hydrate"))]
const fn on_link(_event: &MouseEvent) -> bool {
    false
}

/// How many whole cells fit into a span of pixels, and never fewer than
/// `least`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to what a cast can take before it"
)]
fn fits(span: f64, cell: f64, least: u16) -> usize {
    if cell <= 0.0 {
        return usize::from(least);
    }
    (span / cell).floor().clamp(f64::from(least), 1e6) as usize
}

/// Runs something next frame, for the work here that only nudges the view.
///
/// The browser has no reason to refuse a frame, and if it ever did, the nudge
/// is lost and the next one puts it right, so a refusal is let go. The frame
/// loop is the one caller that cannot shrug it off; see [`Alt`].
fn next_frame(work: impl FnOnce() + 'static) {
    let _ = request_animation_frame(work);
}

/// The terminal, and the one island on the site: everything here runs in the
/// browser, and everything around it is the server's.
#[island]
pub fn Terminal(
    /// What to open.
    visit: Visit,
    /// What it is, for the loading screen.
    title: String,
    /// And what that is, in a sentence or two.
    summary: String,
    /// What the server knows and the terminal may be asked.
    facts: Facts,
) -> impl IntoView {
    let input_ref = NodeRef::<html::Input>::new();
    let screen_ref = NodeRef::<html::Div>::new();
    let frame_ref = NodeRef::<html::Div>::new();

    // A program takes the whole screen; this is the screen it takes and the
    // loop that drives it. See alt.rs.
    let alt = Alt::new(move |kind| {
        let (width, height) = cell_size(kind.text());
        frame_ref.get_untracked().map_or((80, 24), |frame| {
            (
                fits(f64::from(frame.client_width()), width, 1),
                fits(f64::from(frame.client_height()), height, 1),
            )
        })
    });
    let session = Session::new(facts, alt, screen_ref);

    Effect::new(move |_| session.start(visit.clone()));

    // Measuring is also what gives the terminal its height, so this runs on
    // mount as well as when the screen changes size, which is what an on-screen
    // keyboard opening looks like from here.
    Effect::new(move |_| crate::viewport::track(move || session.fit()));

    let focus = move || {
        if let Some(input) = input_ref.get_untracked() {
            let _ = input.focus();
        }
    };
    let settle = move || {
        if let Some(input) = input_ref.get_untracked() {
            input.set_value(NOTHING);
        }
    };

    // Focus on mount, so you can type without clicking first. On touch this
    // only arms the input: the keyboard still needs a tap, which no browser
    // will skip.
    Effect::new(move |_| {
        if let Some(input) = input_ref.get() {
            // A Safari attribute with no typed setter in leptos. Without it,
            // ios rewrites commands into prose as you type.
            let _ = input.set_attribute("autocorrect", "off");
            settle();
            focus();
        }
    });

    // The ctrl of the key row, held for the one key that comes after it.
    let ctrl = RwSignal::new(false);

    /// Hands a key to the program that has the screen. Whether it took it.
    ///
    /// The terminal answers `q` and `ctrl-c` itself and never hands them on, so
    /// nothing that draws can trap you: a phone has no ctrl key, and a program
    /// that stopped reading its keys would otherwise take a reload to leave.
    /// Every program offers `q: quit` in its own bar and answers it itself as
    /// well, which is what makes the promise good in any terminal; this is what
    /// makes it good in one that has wedged.
    ///
    /// An app gets both. `q` is a letter in the name of a song, and it has
    /// things to put away before it goes. What draws on a canvas gets `q`, which
    /// is as good a key as any to a game.
    #[expect(
        clippy::items_after_statements,
        reason = "it belongs beside the handlers that call it"
    )]
    fn play(alt: Alt, kind: Kind, press: Press<'_>) -> bool {
        let quits = press.key.eq_ignore_ascii_case("q");
        let interrupts = press.ctrl && press.key.eq_ignore_ascii_case("c");
        let leaves = match kind {
            Kind::Picture => quits || interrupts,
            Kind::Canvas => interrupts,
            Kind::App => false,
        };
        if leaves {
            alt.leave();
            return true;
        }
        alt.key(press)
    }

    // One key, from the keyboard or the key row. Whether it was one.
    let press = move |press: Press<'_>| {
        let held = ctrl.get_untracked();
        if held {
            ctrl.set(false);
        }
        let press = Press {
            ctrl: press.ctrl || held,
            ..press
        };
        if let Some(kind) = alt.is_showing() {
            return play(alt, kind, press);
        }
        let bytes = press.bytes(session.application_cursor());
        if let Some(bytes) = &bytes {
            session.enter(bytes);
        }
        bytes.is_some()
    };

    let on_keydown = move |event: KeyboardEvent| {
        // Half a character, or a phone that will only say what was typed once
        // it is in the input. `on_input` has those.
        if !session.is_running() || event.is_composing() || event.key_code() == 229 {
            return;
        }
        let key = event.key();
        // How some layouts type a symbol, and no more than that.
        let symbol = event.get_modifier_state("AltGraph");
        let held = event.ctrl_key() && !symbol;
        // The command key is the browser's, and so is ctrl-c with something
        // selected, the way any terminal emulator hands it back for a copy.
        if event.meta_key() || (held && key.eq_ignore_ascii_case("c") && selecting()) {
            return;
        }
        let taken = press(Press {
            key: &key,
            ctrl: held,
            alt: event.alt_key() && !symbol,
            shift: event.shift_key(),
        });
        if taken {
            event.prevent_default();
            focus();
        }
    };

    let on_keyup = move |event: KeyboardEvent| alt.release(Some(&event.key()));

    // What the input holds, as of the last time it was looked at. A phone's
    // keyboard may take back what it put there and put something else, a letter
    // at a time or a word, so what is sent is the difference.
    let typed = StoredValue::new(NOTHING.to_owned());
    let composing = StoredValue::new(false);
    let on_input = move |value: String| {
        let before = typed.get_value();
        let same = before
            .chars()
            .zip(value.chars())
            .take_while(|(before, now)| before == now)
            .count();
        let gone = before.chars().count() - same;
        if session.is_running() {
            for _ in 0..gone {
                press(plain("Backspace"));
            }
            for letter in value.chars().skip(same) {
                press(plain(letter.encode_utf8(&mut [0; 4])));
            }
            // Nor does it say when they were let go.
            alt.release(None);
        }
        // Not under a word still being composed: the keyboard loses its place.
        if composing.get_value() {
            typed.set_value(value);
        } else {
            typed.set_value(NOTHING.to_owned());
            settle();
        }
    };

    let on_paste = move |event: ClipboardEvent| {
        event.prevent_default();
        if let Some(text) = pasted(&event)
            && session.is_running()
            && alt.is_showing().is_none()
        {
            session.paste(&text);
        }
    };

    // Anywhere but a link hands the keyboard back, so the terminal never
    // quietly stops listening. Not while selecting: focus would undo it.
    let on_click = move |event: MouseEvent| {
        if !selecting() && !on_link(&event) {
            focus();
        }
    };

    let running = move || session.stage.with(|stage| *stage == Stage::Running);

    view! {
        // Focusable, so that after selecting something the keys still arrive
        // here.
        <main
            class="tty"
            tabindex="-1"
            on:click=on_click
            on:keydown=on_keydown
            on:keyup=on_keyup
            // A key let go somewhere else is never heard of here.
            on:focusout=move |_| alt.release(None)
            on:paste=on_paste
        >
            // Says what this is, while there is nothing else to look at, and
            // after that to whoever asks the page.
            <header class="loading" class:unseen=running>
                <h1>{title}</h1>
                <p>{summary}</p>
                <Show when=move || !running()>
                    <Progress stage=session.stage/>
                </Show>
            </header>

            <div node_ref=frame_ref class="frame">
                <Show when=move || alt.showing().is_some()>
                    <div
                        class="alt"
                        class:picture=move || alt.showing() == Some(Kind::Picture)
                        class:app=move || alt.showing() == Some(Kind::App)
                        class:canvas=move || alt.showing() == Some(Kind::Canvas)
                        // There is nothing to be read in a picture.
                        aria-hidden=move || {
                            (alt.showing() == Some(Kind::Picture)).then_some("true")
                        }
                    >
                        <Show when=move || alt.showing() == Some(Kind::Canvas)>
                            // Firing is the one thing a pointer is good for. The
                            // default is prevented so focus, and with it the
                            // keys, stays where it is.
                            <canvas
                                on:pointerdown=move |event| {
                                    event.prevent_default();
                                    press(plain("f"));
                                }
                                on:mousedown=move |event| event.prevent_default()
                                on:pointerup=move |_| alt.release(Some("f"))
                                on:pointerleave=move |_| alt.release(Some("f"))
                                // Nor does a tap bring a phone's keyboard back up
                                // over it.
                                on:click=move |event| {
                                    if JsCast::dyn_ref::<PointerEvent>(&event)
                                        .is_some_and(|event| event.pointer_type() == "touch")
                                    {
                                        event.stop_propagation();
                                    }
                                }
                            ></canvas>
                            <p class="controls touch">
                                "tap the picture to fire, enter opens doors"
                            </p>
                            <p class="controls">
                                "wasd or arrows to move, f or click to fire, space to open, shift \
                                 to run, esc for the menu, ctrl-c to leave"
                            </p>
                        </Show>
                        {move || {
                            alt.rows()
                                .into_iter()
                                .map(|row| {
                                    view! {
                                        <p class="row">
                                            {move || {
                                                row.get()
                                                    .into_iter()
                                                    .map(|run| {
                                                        let look = format!("f{} b{}", run.fg, run.bg);
                                                        run_view(Run {
                                                            text: run.text,
                                                            class: look,
                                                            style: String::new(),
                                                            href: None,
                                                            cells: run.cells,
                                                        })
                                                    })
                                                    .collect_view()
                                            }}
                                        </p>
                                    }
                                })
                                .collect_view()
                        }}
                    </div>
                </Show>

                // As tall as everything there is to read, with the part being
                // read held still in it. That is what makes the scrolling the
                // browser's own, touch and all.
                <div
                    node_ref=screen_ref
                    class="screen"
                    class:stashed=move || alt.showing().is_some()
                    on:scroll=move |_| session.scrolled()
                >
                    <div style:height=move || format!("calc(100% + {}em)", session.history.get())>
                        <div class="sheet">
                            {move || {
                                session
                                    .rows
                                    .get()
                                    .into_iter()
                                    .map(|row| {
                                        view! {
                                            <p class="row">
                                                {move || {
                                                    row.get().into_iter().map(run_view).collect_view()
                                                }}
                                            </p>
                                        }
                                    })
                                    .collect_view()
                            }}
                            // At the cursor, because a phone brings what is
                            // being typed into view and an input method opens
                            // its window beside it.
                            <span
                                class="caret"
                                style:left=move || {
                                    let (col, _) = session.cursor.get().unwrap_or_default();
                                    format!("calc({col} * var(--cell))")
                                }
                                style:top=move || {
                                    let (_, row) = session.cursor.get().unwrap_or_default();
                                    format!("{row}em")
                                }
                            >
                                // Only what is drawn comes and goes. The input
                                // has to stay, or it could not keep focus.
                                <span
                                    class="cursor"
                                    class:gone=move || {
                                        !running() || session.cursor.get().is_none()
                                    }
                                    aria-hidden="true"
                                >
                                    "_"
                                </span>
                                <input
                                    class="stdin"
                                    node_ref=input_ref
                                    type="text"
                                    autocapitalize="off"
                                    autocomplete="off"
                                    spellcheck="false"
                                    // Labels the phone's return key "go",
                                    // since that is what it does.
                                    enterkeyhint="go"
                                    aria-label="terminal input"
                                    on:input:target=move |event| on_input(event.target().value())
                                    on:compositionstart=move |_| composing.set_value(true)
                                    on:compositionend=move |event| {
                                        composing.set_value(false);
                                        on_input(event_target_value(&event));
                                    }
                                />
                            </span>
                        </div>
                    </div>
                </div>
            </div>

            // What was printed, again, for a screen reader: it reads out what is
            // added here, and the rows above are rewritten rather than added to.
            // It has no name: Orca would say everything twice, with and without.
            <div class="unseen" role="log">
                <For each=move || session.said.get() key=|(id, _)| *id let((_, text))>
                    <p>{text}</p>
                </For>
            </div>

            // Pointerdown with the default prevented, so focus never leaves the
            // input and the keyboard stays up.
            //
            // Its room is kept while it has nothing to press, so the terminal
            // does not change size as it starts.
            <div class="keys" class:waiting=move || !running()>
                <button
                    class="key"
                    type="button"
                    aria-pressed=move || ctrl.get().to_string()
                    on:pointerdown=move |event| {
                        event.prevent_default();
                        // What ctrl is wanted for there, and there may be no
                        // keyboard up to have a `c` on.
                        if alt.is_showing() == Some(Kind::Canvas) {
                            alt.leave();
                        } else {
                            ctrl.update(|held| *held = !*held);
                        }
                    }
                >
                    {move || if alt.showing() == Some(Kind::Canvas) { "quit" } else { "ctrl" }}
                </button>
                {KEYS
                    .map(|(label, key)| {
                        // A game has no use for tab, and does for enter.
                        let swapped = move |canvas| {
                            if canvas && key == "Tab" { ("enter", "Enter") } else { (label, key) }
                        };
                        let now = move || swapped(alt.is_showing() == Some(Kind::Canvas)).1;
                        view! {
                            <button
                                class="key"
                                type="button"
                                on:pointerdown=move |event| {
                                    event.prevent_default();
                                    press(plain(now()));
                                }
                                on:pointerup=move |_| alt.release(Some(now()))
                                on:pointerleave=move |_| alt.release(Some(now()))
                            >
                                {move || swapped(alt.showing() == Some(Kind::Canvas)).0}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
        </main>
    }
}

/// A key with nothing held down.
const fn plain(key: &str) -> Press<'_> {
    Press {
        key,
        ctrl: false,
        alt: false,
        shift: false,
    }
}

/// How far along the visit is, or what went wrong with it.
#[component]
fn Progress(stage: RwSignal<Stage>) -> impl IntoView {
    let percent = move || match stage.get() {
        Stage::Fetching(percent) => percent,
        _ => 100,
    };
    let problem = Memo::new(move |_| match stage.get() {
        Stage::Failed(problem) => Some(problem),
        _ => None,
    });

    view! {
        <Show
            when=move || problem.with(Option::is_none)
            fallback=move || {
                view! {
                    <p class="err" role="alert">
                        {problem}
                    </p>
                    <p>
                        // No address is this one, whichever page it is on.
                        <a href="">"try again"</a>
                        ", or go "
                        <a href="/">"back to the front page"</a>
                        "."
                    </p>
                }
            }
        >
            <p
                role="progressbar"
                aria-label="loading"
                aria-valuemin="0"
                aria-valuemax="100"
                aria-valuenow=move || percent().to_string()
            >
                <span
                    class="gauge"
                    class:gone=move || stage.get() == Stage::Opening
                    aria-hidden="true"
                >
                    {move || {
                        let done = usize::from(percent()) * BAR / 100;
                        "█".repeat(done) + &"░".repeat(BAR - done)
                    }}
                </span>
                " "
                <span class="dim">
                    {move || match stage.get() {
                        Stage::Opening => "loading".to_owned(),
                        Stage::Fetching(percent) => format!("{percent}%"),
                        _ => "starting linux".to_owned(),
                    }}
                </span>
            </p>
        </Show>
        <noscript>
            <p class="err">"It needs JavaScript, which is off."</p>
        </noscript>
    }
}

/// Some characters. One that may not be in the console font gets a box as wide
/// as it should be, so whatever font draws it cannot push the row along.
fn run_view(run: Run) -> AnyView {
    let mut class = run.class;
    let mut style = run.style;
    if let Some(cells) = run.cells {
        class.push_str(" cell");
        style.extend([format!("width:calc({cells} * var(--cell))")]);
    }
    match run.href {
        Some(href) => view! {
            <a class=class style=style href=href target="_blank" rel="noreferrer">
                {run.text}
            </a>
        }
        .into_any(),
        None => view! {
            <span class=class style=style>
                {run.text}
            </span>
        }
        .into_any(),
    }
}
