//! The keyboard, as audium names it.
//!
//! The page sends what a terminal would, so this reads what a terminal
//! program reads. More of it than [`guest::Keys`] does, which is for games:
//! audium has words typed into it.

use std::collections::VecDeque;

use audium::{KeyCode, KeyModifiers};
use guest::tty;

const ESCAPE: u8 = 0x1b;

pub struct Keys {
    /// Everything pressed and not read. A key arrives whole, so an escape with
    /// nothing after it in here is the escape key.
    waiting: VecDeque<u8>,
}

impl Keys {
    pub const fn new() -> Self {
        Self {
            waiting: VecDeque::new(),
        }
    }

    /// The next key, or `None` when nothing is waiting.
    pub fn read(&mut self) -> Option<(KeyCode, KeyModifiers)> {
        self.waiting.extend(std::iter::from_fn(tty::pressed));
        while let Some(byte) = self.waiting.pop_front() {
            let key = if byte != ESCAPE {
                self.plain(byte)
            } else if self.waiting.front() == Some(&b'[') {
                self.waiting.pop_front();
                self.sequence()
            } else if let Some(byte) = self.waiting.pop_front() {
                // Alt is an escape before the key.
                self.plain(byte)
                    .map(|(code, held)| (code, held | KeyModifiers::ALT))
            } else {
                Some((KeyCode::Esc, KeyModifiers::NONE))
            };
            if key.is_some() {
                return key;
            }
        }
        None
    }

    /// A key that is a character, or was one on a teletype.
    fn plain(&mut self, byte: u8) -> Option<(KeyCode, KeyModifiers)> {
        let code = match byte {
            b'\r' => KeyCode::Enter,
            b'\t' => KeyCode::Tab,
            0x7f => KeyCode::Backspace,
            0x08 => return Some((KeyCode::Backspace, KeyModifiers::CONTROL)),
            0..0x20 => {
                let letter = char::from(byte | 0x60);
                return Some((KeyCode::Char(letter), KeyModifiers::CONTROL));
            }
            _ => KeyCode::Char(self.letter(byte)?),
        };
        Some((code, KeyModifiers::NONE))
    }

    /// A character, which is as many bytes as its first one says.
    fn letter(&mut self, first: u8) -> Option<char> {
        let more = match first {
            0xc0..0xe0 => 1,
            0xe0..0xf0 => 2,
            0xf0.. => 3,
            _ => 0,
        };
        let mut bytes = vec![first];
        bytes.extend((0..more).filter_map(|_| self.waiting.pop_front()));
        std::str::from_utf8(&bytes).ok()?.chars().next()
    }

    /// The rest of `esc [`: numbers, and then what they are about.
    fn sequence(&mut self) -> Option<(KeyCode, KeyModifiers)> {
        let mut numbers = String::new();
        let last = loop {
            match self.waiting.pop_front()? {
                byte @ 0x20..0x40 => numbers.push(char::from(byte)),
                byte => break byte,
            }
        };
        let mut numbers = numbers.split(';').map(|number| number.parse::<u8>().ok());
        let first = numbers.next().flatten();
        let code = match (last, first) {
            (b'A', _) => KeyCode::Up,
            (b'B', _) => KeyCode::Down,
            (b'C', _) => KeyCode::Right,
            (b'D', _) => KeyCode::Left,
            (b'F', _) => KeyCode::End,
            (b'H', _) => KeyCode::Home,
            (b'Z', _) => KeyCode::BackTab,
            (b'~', Some(3)) => KeyCode::Delete,
            (b'~', Some(5)) => KeyCode::PageUp,
            (b'~', Some(6)) => KeyCode::PageDown,
            _ => return None,
        };
        // One more than a bit for each of shift, alt and ctrl.
        let bits = numbers
            .next()
            .flatten()
            .map_or(0, |held| held.saturating_sub(1));
        let mut held = KeyModifiers::NONE;
        if bits & 2 != 0 {
            held = held | KeyModifiers::ALT;
        }
        if bits & 4 != 0 {
            held = held | KeyModifiers::CONTROL;
        }
        Some((code, held))
    }
}
