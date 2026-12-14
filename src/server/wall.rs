//! The wall as visitors left it, read from the server's disk.
//!
//! `WALL_PATH` names the archive: the old board file, 24 lines of 80
//! characters. It is read on every render, which for under two kilobytes is
//! nothing, and means an edit to the file shows on the next load with no
//! restart. Without the variable there is no wall, and the page leaves it out.

use std::io;
use std::path::PathBuf;

pub const ROWS: usize = 24;
pub const COLS: usize = 80;

/// The board, exactly [`ROWS`] by [`COLS`], whatever shape the file was.
pub struct Board {
    rows: Vec<Vec<char>>,
}

impl Board {
    /// Pads short lines and rows, cuts long ones, and blanks anything but
    /// printable ASCII, which is all the wall ever took.
    fn parse(text: &str) -> Self {
        let mut rows: Vec<Vec<char>> = text
            .lines()
            .take(ROWS)
            .map(|line| {
                let mut row: Vec<char> = line
                    .chars()
                    .take(COLS)
                    .map(|cell| if cell.is_ascii_graphic() { cell } else { ' ' })
                    .collect();
                row.resize(COLS, ' ');
                row
            })
            .collect();
        rows.resize(ROWS, vec![' '; COLS]);
        Self { rows }
    }

    pub fn into_rows(self) -> Vec<Vec<char>> {
        self.rows
    }

    /// How many cells somebody wrote in.
    pub fn written(&self) -> usize {
        self.rows
            .iter()
            .flatten()
            .filter(|cell| **cell != ' ')
            .count()
    }
}

/// Where the archive is, if anywhere.
pub fn path() -> Option<PathBuf> {
    std::env::var_os("WALL_PATH").map(PathBuf::from)
}

/// The board, or `None` when no archive is configured.
///
/// # Errors
///
/// When one is configured and cannot be read.
pub fn read() -> io::Result<Option<Board>> {
    path()
        .map(|path| std::fs::read_to_string(path).map(|text| Board::parse(&text)))
        .transpose()
}
