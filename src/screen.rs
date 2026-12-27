//! The alternate screen: a grid a program draws into.
//!
//! A terminal keeps two buffers. The scrollback is the normal one and is left
//! alone; this is the other, thrown away when the program exits.
//!
//! Colours are indices into the sixteen a console has. The stylesheet turns
//! them into actual colours, so a program never has to know what they are.

use unicode_width::UnicodeWidthChar as _;

/// The sixteen colours a terminal has. Not public: a program says which one it
/// wants by number, through `tty::put`, and never names these.
const COLORS: usize = 16;

/// Default foreground and background, as indices into that set.
const FG: u8 = 7;
const BG: u8 = 0;

/// One character and the colours it is drawn in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: u8,
    pub bg: u8,
}

impl Cell {
    pub const BLANK: Self = Self {
        ch: ' ',
        fg: FG,
        bg: BG,
    };
}

impl Default for Cell {
    fn default() -> Self {
        Self::BLANK
    }
}

/// Characters sharing a pair of colours. Rows are drawn as runs, not cells, so
/// a mostly empty row costs almost nothing.
#[derive(Clone, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub fg: u8,
    pub bg: u8,
    /// How many cells wide this has to be, for a character that may not be in
    /// the console font. Another font would draw it at its own width and push
    /// the rest of the row along.
    pub cells: Option<u8>,
}

/// How many cells a character needs a box of, or `None` for one that is sure
/// to fit in one. The line and block characters are what everything here is
/// drawn with, so they are in the font.
fn boxed(ch: char) -> Option<u8> {
    if ch.is_ascii() || matches!(ch, '\u{2500}'..='\u{259f}') {
        return None;
    }
    Some(if ch.width() == Some(2) { 2 } else { 1 })
}

/// The grid itself.
pub struct Screen {
    cols: usize,
    rows: usize,
    cells: Vec<Cell>,
}

impl Screen {
    #[must_use]
    pub fn new(cols: usize, rows: usize) -> Self {
        Self {
            cols,
            rows,
            cells: vec![Cell::BLANK; cols * rows],
        }
    }

    #[must_use]
    pub const fn cols(&self) -> usize {
        self.cols
    }

    #[must_use]
    pub const fn rows(&self) -> usize {
        self.rows
    }

    /// Resizes, keeping whatever still fits.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        if cols == self.cols && rows == self.rows {
            return;
        }
        let mut next = vec![Cell::BLANK; cols * rows];
        for y in 0..rows.min(self.rows) {
            for x in 0..cols.min(self.cols) {
                next[y * cols + x] = self.cells[y * self.cols + x];
            }
        }
        self.cols = cols;
        self.rows = rows;
        self.cells = next;
    }

    pub fn clear(&mut self) {
        self.cells.fill(Cell::BLANK);
    }

    /// Writes one cell. Off the grid is ignored rather than an error: a box
    /// drawn slightly too wide should lose the overhang, not stop.
    pub fn put(&mut self, x: usize, y: usize, ch: char, fg: u8, bg: u8) {
        if x >= self.cols || y >= self.rows {
            return;
        }
        self.cells[y * self.cols + x] = Cell {
            ch,
            fg: fg % COLORS_U8,
            bg: bg % COLORS_U8,
        };
    }

    /// One row, cut into runs of matching colour.
    #[must_use]
    pub fn runs(&self, y: usize) -> Vec<Run> {
        if y >= self.rows {
            return Vec::new();
        }

        let mut runs: Vec<Run> = Vec::new();
        let mut cells = self.cells[y * self.cols..(y + 1) * self.cols].iter();
        while let Some(cell) = cells.next() {
            let boxed = boxed(cell.ch);
            if boxed == Some(2) {
                // It lies over the next one, whatever that is.
                cells.next();
            }
            match runs.last_mut() {
                Some(run)
                    if run.fg == cell.fg
                        && run.bg == cell.bg
                        && run.cells.is_none()
                        && boxed.is_none() =>
                {
                    run.text.push(cell.ch);
                }
                _ => runs.push(Run {
                    text: cell.ch.to_string(),
                    fg: cell.fg,
                    bg: cell.bg,
                    cells: boxed,
                }),
            }
        }
        runs
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "sixteen fits in a u8 by inspection"
)]
const COLORS_U8: u8 = COLORS as u8;
