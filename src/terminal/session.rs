//! One visit to the machine: what it prints goes on the screen, what is typed
//! goes to it, and what it asks of the page gets answered. Or a visit to one
//! program, with no machine at all.
//!
//! Like [`Alt`], everything here is a signal or a stored value, so a
//! [`Session`] is `Copy` and every handler can keep one.

use std::time::Duration;

use leptos::html;
use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use super::alt::Alt;
use super::next_frame;
use crate::console::{Console, Run};
use crate::kept::Home;
use crate::machine::{Line, Machine};
use crate::program::{self, Kind, Opened};
use crate::requests::{Facts, Reply, Request};
use crate::viewport::{Text, cell_size};

/// How long nothing has to be printed for before what was is read out.
const PAUSE: Duration = Duration::from_millis(250);

/// How many pieces of what was printed are there to be read again.
const REMEMBERED: usize = 20;

/// What a terminal is opened on. The page it is on says which.
#[derive(Clone, Serialize, Deserialize)]
pub enum Visit {
    /// swagsh, on its machine, whose parts are called this. See `manifest.rs`.
    Machine(String),
    /// One of the site's own programs, by name, and nothing else. A machine is
    /// a lot to wait for on the way to a program that does not run on it.
    Program(String),
}

/// How far along the visit is.
#[derive(Clone, PartialEq, Eq)]
pub enum Stage {
    /// Something is on its way, and it is too small to count.
    Opening,
    /// The parts are on their way, and this many hundredths of them are here.
    Fetching(u8),
    /// It is on, and swagsh has not said anything yet.
    Starting,
    Running,
    Failed(String),
}

#[derive(Clone, Copy)]
pub struct Session {
    pub stage: RwSignal<Stage>,
    /// One signal per row, so output rewrites only the rows it changed.
    pub rows: RwSignal<Vec<RwSignal<Vec<Run>>>>,
    /// The cursor's `(column, row)`, when there is one to draw.
    pub cursor: RwSignal<Option<(u16, u16)>>,
    /// How many lines are off the top, which is how far there is to scroll.
    pub history: RwSignal<usize>,

    /// What has been printed lately, for reading out: a piece for each time
    /// the machine stopped to think, numbered so that saying the same thing
    /// twice is two pieces.
    pub said: RwSignal<Vec<(u32, String)>>,
    /// How many lines have been printed and not said.
    unsaid: StoredValue<usize>,
    /// The wait to see whether there is more coming.
    pause: StoredValue<Option<TimeoutHandle>>,

    console: StoredValue<Console, LocalStorage>,
    machine: StoredValue<Option<Machine>, LocalStorage>,
    /// Whether anybody in the machine is listening for the screen's size yet.
    listening: StoredValue<bool>,
    /// Printed, and not on the screen yet.
    printed: StoredValue<Vec<u8>>,
    /// As much of the next request as has arrived.
    asked: StoredValue<Vec<u8>>,
    facts: StoredValue<Facts>,
    /// What the browser has of the home directory, once there is a machine.
    home: StoredValue<Option<Home>, LocalStorage>,
    /// Whether the visitor was told that nothing can be kept. Once is enough.
    refused: StoredValue<bool>,

    alt: Alt,
    /// The scroller, and where this last put it. A scroll to anywhere else was
    /// the visitor's.
    screen: NodeRef<html::Div>,
    put: StoredValue<i32>,
}

impl Session {
    pub fn new(facts: Facts, alt: Alt, screen: NodeRef<html::Div>) -> Self {
        Self {
            stage: RwSignal::new(Stage::Fetching(0)),
            rows: RwSignal::new(Vec::new()),
            cursor: RwSignal::new(None),
            history: RwSignal::new(0),
            said: RwSignal::new(Vec::new()),
            unsaid: StoredValue::new(0),
            pause: StoredValue::new(None),
            console: StoredValue::new_local(Console::new(80, 24)),
            machine: StoredValue::new_local(None),
            listening: StoredValue::new(false),
            printed: StoredValue::new(Vec::new()),
            asked: StoredValue::new(Vec::new()),
            facts: StoredValue::new(facts),
            home: StoredValue::new_local(None),
            refused: StoredValue::new(false),
            alt,
            screen,
            put: StoredValue::new(0),
        }
    }

    pub fn start(self, visit: Visit) {
        match visit {
            Visit::Machine(manifest) => self.switch_on(manifest),
            Visit::Program(name) => self.open(&name),
        }
    }

    /// Runs a program with no shell under it, and leaves when it does.
    fn open(self, name: &str) {
        self.stage.set(Stage::Opening);
        match self.facts.with_value(|facts| facts.program(name)) {
            Ok((url, kind)) => self.run(url, kind, move |status, text| {
                if status == 0 {
                    leave();
                } else {
                    self.stage.set(Stage::Failed(text.to_owned()));
                }
            }),
            Err(problem) => self.stage.set(Stage::Failed(problem)),
        }
    }

    /// Switches the machine on. `manifest` is what its parts are called.
    fn switch_on(self, manifest: String) {
        leptos::task::spawn_local(async move {
            let progress = move |here: f64| {
                let stage = if here < 1.0 {
                    Stage::Fetching(hundredths(here))
                } else {
                    Stage::Starting
                };
                // Thousands of chunks, and a hundred things worth showing. When
                // one part fails the others still arrive, and are not news.
                if self
                    .stage
                    .with_untracked(|now| *now != stage && !matches!(now, Stage::Failed(_)))
                {
                    self.stage.set(stage);
                }
            };
            let home = Home::open().await;
            let files = home.archive().await;
            self.home.set_value(Some(home));
            match Machine::start(&manifest, &files, progress, move |line, byte| {
                self.heard(line, byte);
            })
            .await
            {
                Ok(machine) => self.machine.set_value(Some(machine)),
                Err(problem) => self.stage.set(Stage::Failed(problem)),
            }
        });
    }

    pub fn is_running(self) -> bool {
        self.stage.with_untracked(|stage| *stage == Stage::Running)
    }

    fn send(self, line: Line, bytes: &[u8]) {
        self.machine.with_value(|machine| {
            if let Some(machine) = machine {
                machine.send(line, bytes);
            }
        });
    }

    /// One byte from the machine.
    fn heard(self, line: Line, byte: u8) {
        if line == Line::Terminal {
            // Drawn once a frame, however much is printed in one.
            let first = self.printed.with_value(Vec::is_empty);
            self.printed.update_value(|printed| printed.push(byte));
            if first {
                next_frame(move || self.draw());
            }
        } else if byte == b'\n' {
            let request = self.asked.try_update_value(std::mem::take);
            self.asked_for(&String::from_utf8_lossy(&request.unwrap_or_default()));
        } else {
            self.asked.update_value(|asked| asked.push(byte));
        }
    }

    /// Puts what has been printed on the screen.
    fn draw(self) {
        let Some(printed) = self.printed.try_update_value(std::mem::take) else {
            return;
        };
        self.console.update_value(|console| console.write(&printed));
        self.overheard(&printed);
        self.running();
        self.repaint();
    }

    /// Takes the loading screen down, if it is still up.
    fn running(self) {
        self.stage.maybe_update(|stage| {
            let first = *stage != Stage::Running;
            *stage = Stage::Running;
            first
        });
    }

    /// Has what was printed read out, once there is a pause in it. A screen
    /// reader reads what is new, and a screen of rows that are rewritten in
    /// place never has anything new on it.
    fn overheard(self, printed: &[u8]) {
        let lines = printed.split(|byte| *byte == b'\n').count() - 1;
        self.unsaid.update_value(|unsaid| *unsaid += lines);
        if let Some(waiting) = self.pause.get_value() {
            waiting.clear();
        }
        let speak = move || {
            let lines = self.unsaid.try_update_value(std::mem::take);
            let said = self
                .console
                .try_update_value(|console| console.unsaid(lines.unwrap_or_default()))
                .unwrap_or_default();
            if !said.is_empty() {
                self.said.update(|all| {
                    let next = all.last().map_or(0, |(id, _)| id + 1);
                    all.push((next, said));
                    if all.len() > REMEMBERED {
                        all.remove(0);
                    }
                });
            }
        };
        self.pause.set_value(set_timeout(speak, PAUSE).ok());
    }

    /// Rewrites the rows that changed.
    fn repaint(self) {
        let next = self.console.with_value(Console::rows);
        if self.rows.with_untracked(Vec::len) != next.len() {
            self.rows
                .set(next.iter().map(|_| RwSignal::new(Vec::new())).collect());
        }
        self.rows.with_untracked(|rows| {
            for (row, next) in rows.iter().zip(next) {
                if row.with_untracked(|now| *now != next) {
                    row.set(next);
                }
            }
        });
        self.cursor.set(self.console.with_value(Console::cursor));

        let history = self
            .console
            .try_update_value(Console::history)
            .unwrap_or_default();
        if history != self.history.get_untracked() {
            self.history.set(history);
        }
        // Whoever is reading further up is left there.
        if self.console.with_value(Console::looking_back) == 0 {
            next_frame(move || self.to_bottom());
        }
    }

    /// Scrolls to the prompt.
    ///
    /// The scroller's own `scrollTop`, rather than scrolling an element into
    /// view: that walks every scrollable ancestor on the way up, and ios will
    /// scroll the document itself even with `overflow: hidden` on the body,
    /// which is exactly what drags the fixed terminal out of place.
    fn to_bottom(self) {
        if let Some(screen) = self.screen.get_untracked() {
            screen.set_scroll_top(screen.scroll_height());
            self.put.set_value(screen.scroll_top());
        }
    }

    /// The scroller moved. What it shows is always the same few rows, held
    /// still; where it is says which lines go in them.
    pub fn scrolled(self) {
        let Some(screen) = self.screen.get_untracked() else {
            return;
        };
        let (top, (_, height)) = (screen.scroll_top(), cell_size(Text::Shell));
        // Its own doing, and by now perhaps not even the bottom any more.
        if top == self.put.get_value() || height <= 0.0 {
            return;
        }
        self.put.set_value(top);
        let above = super::fits(f64::from(top) + height / 2.0, height, 0);
        let back = self.history.get_untracked().saturating_sub(above);
        if back != self.console.with_value(Console::looking_back) {
            self.console.update_value(|console| console.look_back(back));
            self.repaint();
        }
    }

    /// Sends what was typed, and shows where it lands.
    pub fn enter(self, bytes: &str) {
        self.send(Line::Terminal, bytes.as_bytes());
        if self.console.with_value(Console::looking_back) > 0 {
            self.console.update_value(|console| console.look_back(0));
            self.repaint();
        }
    }

    /// Text from the clipboard. A shell that asks is told that it was pasted,
    /// so that a line ending in it is not run on the spot.
    pub fn paste(self, text: &str) {
        let text = text.replace("\r\n", "\r").replace('\n', "\r");
        if self.console.with_value(Console::bracketed_paste) {
            // Without its escapes, or the text could end the paste itself.
            self.enter(&format!("\x1b[200~{}\x1b[201~", text.replace('\x1b', "")));
        } else {
            self.enter(&text);
        }
    }

    pub fn application_cursor(self) -> bool {
        self.console.with_value(Console::application_cursor)
    }

    /// Makes the terminal the size of the screen it is on, and says so to the
    /// machine.
    pub fn fit(self) {
        let Some(screen) = self.screen.get_untracked() else {
            return;
        };
        let (width, height) = cell_size(Text::Shell);
        let cells = |span: i32, cell: f64| {
            u16::try_from(super::fits(f64::from(span), cell, 1)).unwrap_or(u16::MAX)
        };
        let size = (
            cells(screen.client_width(), width),
            cells(screen.client_height(), height),
        );
        if size != self.console.with_value(Console::size) {
            self.console
                .update_value(|console| console.resize(size.0, size.1));
            self.repaint();
            self.say_size();
        } else if self.console.with_value(Console::looking_back) == 0 {
            next_frame(move || self.to_bottom());
        }
    }

    fn say_size(self) {
        if self.listening.get_value() {
            let (cols, rows) = self.console.with_value(Console::size);
            self.send(Line::Requests, format!("{cols} {rows}\n").as_bytes());
        }
    }

    /// The machine wants something. Three things are not questions: that it is
    /// listening, what changed in its home directory, and that the shell has ended.
    fn asked_for(self, line: &str) {
        match line.trim() {
            "ready" => {
                self.listening.set_value(true);
                self.fit();
                self.say_size();
            }
            "exit" => self.end(),
            line => {
                if let Some(change) = line.strip_prefix("keep ") {
                    self.keep(change.to_owned());
                } else if let Some(request) = Request::read(line) {
                    self.answer(request);
                }
            }
        }
    }

    fn keep(self, change: String) {
        let Some(home) = self.home.get_value() else {
            return;
        };
        leptos::task::spawn_local(async move {
            if !home.keep(&change).await && !self.refused.get_value() {
                self.refused.set_value(true);
                self.console.update_value(|console| {
                    console.write(
                        b"\r\nno room in your browser for these files: they last only as long as \
                          this visit\r\n",
                    );
                });
                self.repaint();
            }
        });
    }

    /// Leaves, once the browser has everything it was given to keep.
    fn end(self) {
        let home = self.home.get_value();
        leptos::task::spawn_local(async move {
            if let Some(home) = home {
                home.settled().await;
            }
            leave();
        });
    }

    fn answer(self, request: Request) {
        match self.facts.with_value(|facts| request.answer(facts)) {
            Reply::Said(text) => self.reply(&request, 0, &text),
            Reply::Refused(problem) => self.reply(&request, 1, &problem),
            Reply::Files(places) => {
                let home = self.home.get_value();
                leptos::task::spawn_local(async move {
                    let files = match home {
                        Some(home) => home.handed(places).await,
                        None => String::new(),
                    };
                    self.reply(&request, 0, &files);
                });
            }
            Reply::Run(url, kind) => self.run(url, kind, move |status, text| {
                self.reply(&request, status, text);
            }),
        }
    }

    /// Runs a program. `ended` is told its status, and what it had to say.
    ///
    /// Fetched when it is run, so none of it is loaded until then.
    fn run(self, url: String, kind: Kind, ended: impl FnOnce(i32, &str) + 'static) {
        leptos::task::spawn_local(async move {
            let songs = self.facts.with_value(|facts| facts.songs.clone());
            match program::open_guest(&url, kind, &songs).await {
                // It draws, so it takes the screen, and whoever asked waits.
                Ok(Opened::Draws(program)) => {
                    self.running();
                    self.alt.mount(program, kind, move |outcome| match outcome {
                        Ok(()) => ended(0, ""),
                        Err(problem) => ended(1, &problem),
                    });
                }
                Ok(Opened::Printed { code, output }) => ended(code, &output),
                Err(problem) => ended(1, &problem),
            }
        });
    }

    fn reply(self, request: &Request, status: i32, text: &str) {
        self.send(Line::Answers, request.reply(status, text).as_bytes());
    }
}

/// Leaves for the front page, the way logging out of a console puts you back
/// where you came in. A page load, because the pages are the server's and an
/// island has no router to ask.
fn leave() {
    // Refused only for a malformed address, and this one is fixed.
    let _ = window().location().set_href("/");
}

/// A share of one, as a whole number of hundredths.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped into 0..=100 before the cast"
)]
fn hundredths(share: f64) -> u8 {
    (share * 100.0).floor().clamp(0.0, 100.0) as u8
}
