//! What a key is on a serial line.
//!
//! A browser names keys and a terminal sends bytes. This is the table between
//! them, the one every terminal emulator has.

/// A keypress, and what was held down with it.
#[derive(Clone, Copy)]
pub struct Press<'a> {
    /// Named the way a browser names it: the character it types, or a word
    /// like `ArrowLeft`.
    pub key: &'a str,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Press<'_> {
    /// The bytes to send, or `None` for a key that is the browser's to answer.
    ///
    /// `application` is the mode a full-screen program puts the arrows in.
    pub fn bytes(self, application: bool) -> Option<String> {
        let mut letters = self.key.chars();
        if let (Some(letter), None) = (letters.next(), letters.next()) {
            return self.letter(letter);
        }

        Some(match self.key {
            "Enter" => self.escaped("\r"),
            "Escape" => "\x1b".to_owned(),
            "Tab" if self.shift => "\x1b[Z".to_owned(),
            "Tab" => "\t".to_owned(),
            "Backspace" if self.ctrl => "\x08".to_owned(),
            "Backspace" => self.escaped("\x7f"),
            "ArrowUp" => self.cursor('A', application),
            "ArrowDown" => self.cursor('B', application),
            "ArrowRight" => self.cursor('C', application),
            "ArrowLeft" => self.cursor('D', application),
            "End" => self.cursor('F', application),
            "Home" => self.cursor('H', application),
            "Insert" if !self.shift => "\x1b[2~".to_owned(),
            "Delete" => "\x1b[3~".to_owned(),
            // With shift they look back through what has scrolled off, which
            // the browser does by itself.
            "PageUp" if !self.shift => "\x1b[5~".to_owned(),
            "PageDown" if !self.shift => "\x1b[6~".to_owned(),
            _ => return None,
        })
    }

    fn letter(self, letter: char) -> Option<String> {
        if !self.ctrl {
            // Alt on some keyboards is how a letter that is not on a key is
            // typed, and then it is that letter and nothing more.
            return Some(if letter.is_ascii() {
                self.escaped(&letter.to_string())
            } else {
                letter.to_string()
            });
        }
        match letter {
            // Paste, which comes back as an event of its own.
            'v' => None,
            // With shift, letters are the browser's, copy and paste among them.
            'a'..='z' | 'A'..='Z' if self.shift => None,
            ' ' | '@'..='_' | 'a'..='z' => control(letter),
            _ => None,
        }
    }

    /// Alt is an escape before the key.
    fn escaped(self, bytes: &str) -> String {
        if self.alt {
            format!("\x1b{bytes}")
        } else {
            bytes.to_owned()
        }
    }

    fn cursor(self, letter: char, application: bool) -> String {
        let held = 1 + u8::from(self.shift) + 2 * u8::from(self.alt) + 4 * u8::from(self.ctrl);
        match held {
            1 if application => format!("\x1bO{letter}"),
            1 => format!("\x1b[{letter}"),
            held => format!("\x1b[1;{held}{letter}"),
        }
    }
}

/// A letter with ctrl held is the letter with its top three bits gone.
fn control(letter: char) -> Option<String> {
    u8::try_from(letter)
        .ok()
        .filter(u8::is_ascii)
        .map(|byte| char::from(byte & 0x1f).to_string())
}
