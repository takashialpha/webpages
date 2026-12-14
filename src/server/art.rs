//! The ASCII art on the front page, read from the server's disk.
//!
//! `ART_PATH` names the file. It is read on every render, which for a few
//! kilobytes is nothing, and means an edit to it shows on the next load with
//! no restart. Without the variable, or the file, the page has no art.

use std::io;

/// The art as drawn, trailing blank lines dropped; `None` when no file is
/// configured.
///
/// # Errors
///
/// When one is configured and cannot be read.
pub fn read() -> io::Result<Option<String>> {
    std::env::var_os("ART_PATH")
        .map(|path| std::fs::read_to_string(path).map(|text| text.trim_end().to_owned()))
        .transpose()
}
