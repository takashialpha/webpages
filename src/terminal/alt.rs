//! The alternate screen, and the loop that drives whatever is drawing on it.
//!
//! A program takes the whole terminal and gives it back exactly as it was. The
//! terminal owns the frame loop and calls in, because WebAssembly cannot
//! suspend a synchronous call: a program running its own loop would hold the
//! page still until it finished.
//!
//! Everything here is a signal or a stored value, so [`Alt`] is `Copy` and the
//! terminal's closures can each keep one.

use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;

use crate::keys::Press;
use crate::program::{Kind, Program, Step};
use crate::screen::{Run, Screen};

/// How often an app gets a turn in a tab nobody is looking at, where there are
/// no frames. A browser makes it a second there, whatever is asked for.
const UNSEEN: Duration = Duration::from_millis(500);

/// How many cells fit. Held rather than taken per call, so the frame loop and
/// the mount agree.
type Measure = Rc<dyn Fn(Kind) -> (usize, usize)>;

/// What to do once the screen is handed back: whoever asked for the program is
/// waiting to hear that it is done, or what went wrong.
type Ended = Box<dyn FnOnce(Result<(), String>)>;

/// The frame loop, kept so it can schedule itself. Shared because it outlives
/// the call that set it up and has to be reachable from the frame it asked for.
type Tick = Rc<dyn Fn(f64)>;

#[derive(Clone, Copy)]
pub struct Alt {
    /// The running program and its screen. Local, because neither is `Send`
    /// and a browser has one thread anyway.
    running: StoredValue<Option<Box<dyn Program>>, LocalStorage>,
    screen: StoredValue<Screen, LocalStorage>,
    /// One signal per row, so a frame rewrites only the rows that changed.
    rows: RwSignal<Vec<RwSignal<Vec<Run>>>>,
    /// What is running, if anything is.
    showing: RwSignal<Option<Kind>>,
    /// What gives an app its turns while the tab is hidden.
    unseen: StoredValue<Option<IntervalHandle>>,
    tick: StoredValue<Option<Tick>, LocalStorage>,
    measure: StoredValue<Measure, LocalStorage>,
    ended: StoredValue<Option<Ended>, LocalStorage>,
}

impl Alt {
    pub fn new(measure: impl Fn(Kind) -> (usize, usize) + 'static) -> Self {
        let alt = Self {
            running: StoredValue::new_local(None),
            screen: StoredValue::new_local(Screen::new(0, 0)),
            rows: RwSignal::new(Vec::new()),
            showing: RwSignal::new(None),
            unseen: StoredValue::new(None),
            tick: StoredValue::new_local(None),
            measure: StoredValue::new_local(Rc::new(measure)),
            ended: StoredValue::new_local(None),
        };
        alt.tick
            .set_value(Some(Rc::new(move |last| alt.frame(last))));
        alt
    }

    /// What has the screen. Tracked, since the view swaps on it.
    pub fn showing(self) -> Option<Kind> {
        self.showing.get()
    }

    /// The same, for a handler, which has nothing to run again.
    pub fn is_showing(self) -> Option<Kind> {
        self.showing.get_untracked()
    }

    /// The rows to draw, one signal each.
    pub fn rows(self) -> Vec<RwSignal<Vec<Run>>> {
        self.rows.get()
    }

    /// Hands the screen to a program ready to draw. `ended` runs when it gives
    /// it back.
    pub fn mount(
        self,
        mut program: Box<dyn Program>,
        kind: Kind,
        ended: impl FnOnce(Result<(), String>) + 'static,
    ) {
        let (cols, rows) = (self.measure.get_value())(kind);
        self.screen.update_value(|screen| {
            screen.resize(cols, rows);
            screen.clear();
        });
        self.rows
            .set((0..rows).map(|_| RwSignal::new(Vec::new())).collect());
        self.screen.update_value(|screen| program.start(screen));
        self.running.set_value(Some(program));
        self.ended.set_value(Some(Box::new(ended)));
        self.showing.set(Some(kind));
        if kind == Kind::App {
            let turn = move || {
                if document().hidden() {
                    self.turn(0.0);
                }
            };
            self.unseen.set_value(set_interval(turn, UNSEEN).ok());
        }
        self.repaint();
        self.step(0.0);
    }

    /// Takes the screen back from a program that was told to go.
    pub fn leave(self) {
        self.give_back(Ok(()));
    }

    /// Takes the screen back, and says how it went.
    fn give_back(self, outcome: Result<(), String>) {
        if let Some(unseen) = self.unseen.try_update_value(Option::take).flatten() {
            unseen.clear();
        }
        self.running.set_value(None);
        self.showing.set(None);
        self.rows.set(Vec::new());
        if let Some(ended) = self.ended.try_update_value(Option::take).flatten() {
            ended(outcome);
        }
    }

    /// One keypress for whatever is running. Whether it was one for it.
    ///
    /// An app answers at once and not on the next frame. A browser lets a page
    /// make a sound or open a dialog for somebody who has pressed a key, and
    /// some only believe it while the key is still being dealt with.
    pub fn key(self, press: Press<'_>) -> bool {
        let taken = self
            .running
            .try_update_value(|program| program.as_mut().is_some_and(|program| program.key(press)))
            .unwrap_or_default();
        if taken && self.is_showing() == Some(Kind::App) {
            self.turn(0.0);
        }
        taken
    }

    /// A key let go, for whatever is running; `None` is all of them.
    pub fn release(self, key: Option<&str>) {
        self.running.update_value(|program| {
            if let Some(program) = program {
                program.release(key);
            }
        });
    }

    /// Asks for the next frame, unless the loop has been torn down.
    ///
    /// A frame refused is a program that never draws again, holding a screen
    /// nothing will ever change, so it gives the screen back instead.
    fn step(self, last: f64) {
        let Some(tick) = self.tick.get_value() else {
            return;
        };
        if request_animation_frame(move || tick(last)).is_err() {
            self.leave();
        }
    }

    /// One frame: a turn, and then ask for another unless that was the last.
    fn frame(self, last: f64) {
        let now = crate::clock::since_load_millis();
        let elapsed = if last <= 0.0 { 0.0 } else { now - last };
        if self.turn(elapsed) {
            self.step(now);
        }
    }

    /// Resizes to whatever the screen is now, lets the program draw, and paints
    /// what changed. Whether there is still a program after that.
    fn turn(self, elapsed: f64) -> bool {
        let Some(kind) = self.showing.try_get_untracked().flatten() else {
            return false;
        };
        let (cols, want) = (self.measure.get_value())(kind);
        self.screen.update_value(|screen| screen.resize(cols, want));
        self.rows.update(|rows| {
            if rows.len() != want {
                rows.resize_with(want, || RwSignal::new(Vec::new()));
            }
        });

        // `try_` throughout: a stored value is gone once the terminal is, and a
        // frame already asked for can still arrive after that. Gone counts as
        // done.
        let step = self
            .running
            .try_update_value(|program| {
                let program = program.as_mut()?;
                self.screen
                    .try_update_value(|screen| program.frame(screen, elapsed))
            })
            .flatten()
            .unwrap_or(Step::Done);

        match step {
            Step::Running => {
                self.repaint();
                true
            }
            Step::Done => {
                self.give_back(Ok(()));
                false
            }
            Step::Failed(problem) => {
                self.give_back(Err(problem));
                false
            }
        }
    }

    /// Rewrites only the rows whose contents actually changed.
    fn repaint(self) {
        self.screen.with_value(|screen| {
            self.rows.with_untracked(|rows| {
                for (y, row) in rows.iter().enumerate() {
                    let next = screen.runs(y);
                    if row.with_untracked(|current| *current != next) {
                        row.set(next);
                    }
                }
            });
        });
    }
}
