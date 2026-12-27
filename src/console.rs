//! What is on the terminal: the bytes a shell writes, read into a grid, and the
//! grid read out as runs of text to draw.
//!
//! `vt100` does the reading. This is what is left over: the colours a console
//! has rather than the ones a file format has, links, and the lines that have
//! run off the top.

use std::num::NonZeroU16;
use std::ops::Range;

use linkify::{LinkFinder, LinkKind};
use vt100::{Color, Parser};

/// How many lines are kept once they are off the top.
const HISTORY: usize = 2000;

/// The most rows that are read out at once. Past this, nobody is listening.
const SAID: usize = 200;

/// The colour that means "brighter" is this far along from the one it is
/// brighter than.
const BRIGHT: u8 = 8;
const DARK_GREY: u8 = 8;
const GREY: u8 = 7;
const WHITE: u8 = 15;

/// How a cell is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Look {
    fg: Color,
    bg: Color,
    underline: bool,
}

/// Characters drawn alike, side by side.
#[derive(Clone, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub class: String,
    /// For the colours past the sixteen that have a class.
    pub style: String,
    pub href: Option<String>,
    /// How many cells wide this has to be, for a character that may not be in
    /// the console font. Another font would draw it at its own width and push
    /// the rest of the row along.
    pub cells: Option<u8>,
}

/// Which quarters of its cell a block character fills: upper right, lower
/// right, lower left and upper left, the way a clock goes. `None` for any
/// other character.
const fn quarters(letter: char) -> Option<[bool; 4]> {
    let bits: u8 = match letter {
        '█' => 0b1111,
        '▀' => 0b1001,
        '▄' => 0b0110,
        '▌' => 0b0011,
        '▐' => 0b1100,
        '▖' => 0b0010,
        '▗' => 0b0100,
        '▘' => 0b0001,
        '▙' => 0b0111,
        '▚' => 0b0101,
        '▛' => 0b1011,
        '▜' => 0b1101,
        '▝' => 0b1000,
        '▞' => 0b1010,
        '▟' => 0b1110,
        _ => return None,
    };
    Some([
        bits & 0b1000 != 0,
        bits & 0b0100 != 0,
        bits & 0b0010 != 0,
        bits & 0b0001 != 0,
    ])
}

/// A block character as a background, going round the middle of the cell a
/// quarter at a time. The font has them too, but type is only sharp at its own
/// size, and at any other what should be one shape comes out as a grid of
/// blocks with seams between them.
fn block(quarters: [bool; 4]) -> String {
    let mut stops = String::new();
    for (quarter, filled) in (0..).zip(quarters) {
        let colour = if filled { "currentColor" } else { "#0000" };
        let comma = if quarter == 0 { "" } else { "," };
        stops.extend([format!("{comma}{colour} 0 {}%", 25 * (quarter + 1))]);
    }
    format!("background-image:conic-gradient({stops});")
}

/// One cell with something in it, on its way to being part of a [`Run`].
struct Glyph {
    text: String,
    look: Look,
    cells: u8,
    /// Which of the links on the screen it is part of.
    link: Option<usize>,
}

pub struct Console {
    parser: Parser,
    /// How far down the cursor was when what had been printed was last read
    /// out, counted from the first line there still is.
    said: usize,
}

impl Console {
    pub fn new(cols: u16, rows: u16) -> Self {
        Self {
            parser: Parser::new(some(rows), some(cols), HISTORY),
            said: 0,
        }
    }

    pub fn write(&mut self, bytes: &[u8]) {
        self.parser.process(bytes);
    }

    /// `(columns, rows)`, the way a person says it.
    pub fn size(&self) -> (u16, u16) {
        let (rows, cols) = self.parser.screen().size();
        (cols.get(), rows.get())
    }

    /// Changes size. What no longer fits goes off the top, so the line being
    /// typed stays where it can be seen when a phone opens its keyboard.
    pub fn resize(&mut self, cols: u16, rows: u16) {
        self.parser.screen_mut().set_size(some(rows), some(cols));
    }

    /// How many lines are off the top.
    pub fn history(&mut self) -> usize {
        // Asked for by looking further back than there is and seeing how far
        // that got.
        let at = self.looking_back();
        self.look_back(usize::MAX);
        let all = self.looking_back();
        self.look_back(at);
        all
    }

    /// How many lines back what [`Console::rows`] shows is.
    pub fn looking_back(&self) -> usize {
        self.parser.screen().scrollback()
    }

    pub fn look_back(&mut self, lines: usize) {
        self.parser.screen_mut().set_scrollback(lines);
    }

    /// Where the cursor is, as `(column, row)`, if it is to be seen.
    pub fn cursor(&self) -> Option<(u16, u16)> {
        let screen = self.parser.screen();
        let (row, col) = screen.cursor_position();
        let last = screen.size().1.get() - 1;
        (!screen.hide_cursor() && screen.scrollback() == 0).then_some((col.min(last), row))
    }

    /// Whether the program in front wants the arrows its own way.
    pub fn application_cursor(&self) -> bool {
        self.parser.screen().application_cursor()
    }

    /// Whether it wants telling what was pasted rather than typed.
    pub fn bracketed_paste(&self) -> bool {
        self.parser.screen().bracketed_paste()
    }

    /// What has been printed since the last time this was asked, up to the line
    /// the cursor is on, as plain text to be read out. Empty while a program has
    /// the whole screen, since what it draws there is not lines.
    ///
    /// `newlines` is how many there were in it. Only a guess at how much that
    /// is, because a prompt goes up and down again to draw itself, so it is for
    /// when the history is full and where the cursor is says nothing.
    pub fn unsaid(&mut self, newlines: usize) -> String {
        if self.parser.screen().alternate_screen() {
            return String::new();
        }
        let at = self.looking_back();
        self.look_back(0);
        let above = usize::from(self.parser.screen().cursor_position().0);
        let history = self.history();
        let here = history + above;
        let fresh = if history >= HISTORY {
            newlines.min(here)
        } else {
            // Cleared, if it is further up than it was, and all of it is new.
            here.checked_sub(self.said).unwrap_or(above)
        };
        self.said = here;

        // Upwards from the cursor, off the top of the screen if need be.
        let mut lines: Vec<String> = Vec::new();
        for up in 1..=fresh.min(SAID) {
            let back = up.saturating_sub(above);
            self.look_back(back);
            let screen = self.parser.screen();
            let row = above + back - up;
            let text = screen.rows(0, screen.size().1.get()).nth(row);
            // The blocks are pictures, and have terrible names.
            let text: String = text
                .unwrap_or_default()
                .chars()
                .filter(|letter| !matches!(letter, '\u{2580}'..='\u{259f}'))
                .collect();
            // A line too long for the screen is several rows of it.
            if u16::try_from(row).is_ok_and(|row| screen.row_wrapped(row))
                && let Some(line) = lines.last_mut()
            {
                line.insert_str(0, &text);
            } else {
                lines.push(text);
            }
        }
        self.look_back(at);
        lines.reverse();
        let lines: Vec<&str> = lines.iter().map(|line| line.trim()).collect();
        lines.join("\n").trim().to_owned()
    }

    /// Every row on the screen, as runs.
    pub fn rows(&self) -> Vec<Vec<Run>> {
        let (_, rows) = self.size();
        let mut grid: Vec<Vec<Glyph>> = (0..rows).map(|row| self.glyphs(row)).collect();
        let links = self.find_links(&mut grid);
        grid.into_iter().map(|row| runs(row, &links)).collect()
    }

    /// A row's cells, without the blank ones after the last thing on it, so
    /// what is copied off the screen does not come with them.
    fn glyphs(&self, row: u16) -> Vec<Glyph> {
        let screen = self.parser.screen();
        let mut glyphs: Vec<Glyph> = (0..screen.size().1.get())
            .filter_map(|col| screen.cell(row, col))
            .filter(|cell| !cell.is_wide_continuation())
            .map(|cell| Glyph {
                text: if cell.has_contents() {
                    cell.contents().to_owned()
                } else {
                    " ".to_owned()
                },
                look: look(cell),
                cells: if cell.is_wide() { 2 } else { 1 },
                link: None,
            })
            .collect();

        let blank = |glyph: &Glyph| {
            glyph.text == " " && glyph.look.bg == Color::Default && !glyph.look.underline
        };
        let end = glyphs
            .iter()
            .rposition(|glyph| !blank(glyph))
            .map_or(0, |last| last + 1);
        // A line that carries on below is full, whatever it is full of.
        if !screen.row_wrapped(row) {
            glyphs.truncate(end);
        }
        glyphs
    }

    /// Marks the cells that are part of an address, and says what each address
    /// is. Lines are put back together first: a long address runs over the edge
    /// of the screen, and half of one leads nowhere.
    fn find_links(&self, grid: &mut [Vec<Glyph>]) -> Vec<String> {
        let finder = LinkFinder::new();
        let mut links = Vec::new();
        let mut row = 0;
        while row < grid.len() {
            let mut end = row + 1;
            while end < grid.len()
                && u16::try_from(end - 1).is_ok_and(|above| self.parser.screen().row_wrapped(above))
            {
                end += 1;
            }

            let line: String = grid[row..end]
                .iter()
                .flatten()
                .map(|glyph| glyph.text.as_str())
                .collect();
            for link in finder.links(&line) {
                mark(
                    &mut grid[row..end],
                    &(link.start()..link.end()),
                    links.len(),
                );
                links.push(match link.kind() {
                    LinkKind::Email => format!("mailto:{}", link.as_str()),
                    _ => link.as_str().to_owned(),
                });
            }
            row = end;
        }
        links
    }
}

/// A screen is never less than a cell either way.
fn some(cells: u16) -> NonZeroU16 {
    NonZeroU16::new(cells).unwrap_or(NonZeroU16::MIN)
}

/// Marks the cells whose text is in a range of their line's bytes.
fn mark(rows: &mut [Vec<Glyph>], range: &Range<usize>, link: usize) {
    let mut at = 0;
    for glyph in rows.iter_mut().flatten() {
        if range.contains(&at) {
            glyph.link = Some(link);
        }
        at += glyph.text.len();
    }
}

/// Puts cells drawn alike together.
fn runs(glyphs: Vec<Glyph>, links: &[String]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    // What the last run was made of, if more can be added to it.
    let mut open: Option<(Look, Option<usize>)> = None;
    for glyph in glyphs {
        // Only ascii is sure to be in the font, whatever the font is.
        let sure = glyph.text.is_ascii();
        if sure
            && open == Some((glyph.look, glyph.link))
            && let Some(run) = runs.last_mut()
        {
            run.text.push_str(&glyph.text);
            continue;
        }
        open = sure.then_some((glyph.look, glyph.link));
        let mut class = glyph.look.class();
        let mut style = glyph.look.style();
        let mut letters = glyph.text.chars();
        if let (Some(letter), None) = (letters.next(), letters.next())
            && let Some(quarters) = quarters(letter)
        {
            class.push_str(" block");
            style.push_str(&block(quarters));
        }
        runs.push(Run {
            text: glyph.text,
            class,
            style,
            href: glyph.link.and_then(|link| links.get(link).cloned()),
            cells: (!sure).then_some(glyph.cells),
        });
    }
    runs
}

/// The console font has no bold and no faint, so both are colours, the way a
/// console does it: bold is the bright one, and faint is grey.
fn look(cell: &vt100::Cell) -> Look {
    let fg = match cell.fgcolor() {
        Color::Default if cell.bold() => Color::Idx(WHITE),
        Color::Default if cell.dim() => Color::Idx(DARK_GREY),
        Color::Idx(colour) if cell.bold() && colour < BRIGHT => Color::Idx(colour + BRIGHT),
        colour => colour,
    };
    let bg = cell.bgcolor();
    let (fg, bg) = if cell.inverse() {
        let or = |colour, default| match colour {
            Color::Default => Color::Idx(default),
            colour => colour,
        };
        (or(bg, 0), or(fg, GREY))
    } else {
        (fg, bg)
    };
    Look {
        fg,
        bg,
        underline: cell.underline(),
    }
}

impl Look {
    fn class(self) -> String {
        let mut classes = Vec::new();
        for (colour, letter) in [(self.fg, 'f'), (self.bg, 'b')] {
            if let Color::Idx(colour @ 0..=WHITE) = colour {
                classes.push(format!("{letter}{colour}"));
            }
        }
        if self.underline {
            classes.push("under".to_owned());
        }
        classes.join(" ")
    }

    fn style(self) -> String {
        let mut style = String::new();
        for (colour, property) in [(self.fg, "color:"), (self.bg, "background-color:")] {
            if let Some((r, g, b)) = rgb(colour) {
                style.extend([property, &format!("#{r:02x}{g:02x}{b:02x};")]);
            }
        }
        style
    }
}

/// What a colour past the first sixteen is: every terminal numbers them the
/// same way, a cube six to a side and then a ramp of greys.
const fn rgb(colour: Color) -> Option<(u8, u8, u8)> {
    const fn side(step: u8) -> u8 {
        if step == 0 { 0 } else { 55 + step * 40 }
    }
    match colour {
        Color::Rgb(r, g, b) => Some((r, g, b)),
        Color::Idx(index @ 232..) => {
            let grey = 8 + (index - 232) * 10;
            Some((grey, grey, grey))
        }
        Color::Idx(index @ 16..) => {
            let cube = index - 16;
            Some((side(cube / 36), side(cube / 6 % 6), side(cube % 6)))
        }
        Color::Default | Color::Idx(_) => None,
    }
}
