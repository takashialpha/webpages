//! Keeps the home directory from one visit to the next.
//!
//! The machine is all in memory and gone with the tab, so what is kept is with
//! the page, which puts it in the browser's database. Each file goes there when
//! it changes, as a cpio archive of its own, which is what the root filesystem is
//! too. The page hands the next machine all of them, and Linux unpacks them
//! before anything starts, so there is nothing to restore.
//!
//! Only what differs from `/etc/skel` is kept, which is the home directory a
//! machine starts with. Somebody who never touched a file gets the new one when
//! the site changes it.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{self, Metadata, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use base64::write::EncoderWriter;
use inotify::{Inotify, WatchMask};

use crate::page;

const HOME: &str = "/home/guest";
const SKEL: &str = "/etc/skel";

/// What was deleted out of `/etc/skel`'s files, a path to a line. `/etc/rc`
/// deletes them again.
const GONE: &str = "etc/gone";

/// The most that is kept. A browser would take more, but the line to the page
/// carries about 2 MB a second, and all of it has to fit in memory twice while
/// the machine starts.
const MOST: u64 = 16 << 20;

/// Written to when the shell has ended, and the visit with it. `/etc/rc` makes
/// it.
const LEAVING: &str = "/tmp/leaving";

/// How long to wait for whatever is writing to be done.
const SETTLE: Duration = Duration::from_millis(200);

/// Everything in a directory that is not a socket or the like, by its path from
/// there. What disappears while this looks was not there.
fn walk(root: &Path) -> BTreeMap<PathBuf, Metadata> {
    let mut found = BTreeMap::new();
    let mut left = vec![root.to_owned()];
    while let Some(directory) = left.pop() {
        for entry in fs::read_dir(&directory).into_iter().flatten().flatten() {
            let path = entry.path();
            let (Ok(about), Ok(name)) = (entry.metadata(), path.strip_prefix(root)) else {
                continue;
            };
            let kind = about.file_type();
            if kind.is_dir() {
                left.push(path.clone());
            }
            if kind.is_dir() || kind.is_file() || kind.is_symlink() {
                found.insert(name.to_owned(), about);
            }
        }
    }
    found
}

/// What is in a file, or where a link points.
fn contents(path: &Path, about: &Metadata) -> Option<Vec<u8>> {
    if about.is_dir() {
        Some(Vec::new())
    } else if about.is_symlink() {
        Some(fs::read_link(path).ok()?.as_os_str().as_bytes().to_vec())
    } else {
        fs::read(path).ok()
    }
}

/// An archive of one file, in the format the kernel reads: a header of thirteen
/// numbers, the name and the contents, each filled up to a multiple of
/// four bytes.
fn pack(name: &OsStr, mode: u32, owner: (u32, u32), contents: &[u8]) -> Vec<u8> {
    let mut archive = Vec::with_capacity(contents.len() + name.len() + 128);
    let fill = |archive: &mut Vec<u8>| archive.resize(archive.len().next_multiple_of(4), 0);
    let (uid, gid) = owner;
    let (size, length) = (contents.len(), name.len() + 1);
    archive.extend_from_slice(
        format!(
            "070701{0:08x}{mode:08x}{uid:08x}{gid:08x}{1:08x}{0:08x}{size:08x}\
             {0:08x}{0:08x}{0:08x}{0:08x}{length:08x}{0:08x}",
            0, 1
        )
        .as_bytes(),
    );
    archive.extend_from_slice(name.as_bytes());
    archive.push(0);
    fill(&mut archive);
    archive.extend_from_slice(contents);
    fill(&mut archive);
    archive
}

/// Has the page keep an archive under a path from the root, or nothing there any
/// more. Both as text, since the line ends where a line does.
fn send(path: &OsStr, archive: &[u8]) -> io::Result<()> {
    page::say(|page| {
        write!(page, "keep {} ", BASE64_STANDARD.encode(path.as_bytes()))?;
        let mut text = EncoderWriter::new(page, &BASE64_STANDARD);
        text.write_all(archive)?;
        text.finish().map(drop)
    })
}

/// Tells one state of a file from the next. The time is that of any change to
/// it, and nobody can set it.
type Stamp = (u64, i64, i64, u64);

/// What the page has: every file there was when it was last told, and the
/// paths under [`GONE`].
struct Told {
    files: BTreeMap<PathBuf, Stamp>,
    gone: Vec<u8>,
}

fn stamps(files: &BTreeMap<PathBuf, Metadata>) -> BTreeMap<PathBuf, Stamp> {
    files
        .iter()
        .map(|(name, about)| {
            let stamp = (about.ino(), about.ctime(), about.ctime_nsec(), about.len());
            (name.clone(), stamp)
        })
        .collect()
}

/// What of `/etc/skel` is not in the home directory, a path to a line.
fn gone(now: &BTreeMap<PathBuf, Metadata>) -> Vec<u8> {
    walk(Path::new(SKEL))
        .keys()
        .filter(|name| !now.contains_key(*name))
        .flat_map(|name| [name.as_os_str().as_bytes(), b"\n"].concat())
        .collect()
}

impl Told {
    /// As a machine starts, when what is there is what the page had.
    fn at_first() -> Self {
        let now = walk(Path::new(HOME));
        Self {
            files: stamps(&now),
            gone: gone(&now),
        }
    }

    /// Tells the page what is different by now. Whether there was not too much.
    fn update(&mut self) -> io::Result<bool> {
        let (home, skel) = (Path::new(HOME), Path::new(SKEL));
        let now = walk(home);
        if now.values().map(Metadata::len).sum::<u64>() > MOST {
            return Ok(false);
        }
        // From the root, and without the slash.
        let place = |name: &Path| home.join(name).strip_prefix("/").map(Path::to_owned);

        // Taken before anything is read: what changes meanwhile has another one
        // the next time.
        let files = stamps(&now);
        for (name, about) in &now {
            if self.files.get(name) == files.get(name) {
                continue;
            }
            let (Ok(place), Some(inside)) = (place(name), contents(&home.join(name), about)) else {
                continue;
            };
            let from = skel.join(name);
            let same = from.symlink_metadata().is_ok_and(|before| {
                before.mode() == about.mode() && contents(&from, &before).as_ref() == Some(&inside)
            });
            let archive = if same {
                Vec::new()
            } else {
                let owner = (about.uid(), about.gid());
                pack(place.as_os_str(), about.mode(), owner, &inside)
            };
            drop(inside);
            send(place.as_os_str(), &archive)?;
        }
        for name in self.files.keys().filter(|name| !now.contains_key(*name)) {
            if let Ok(place) = place(name) {
                send(place.as_os_str(), &[])?;
            }
        }

        let gone = gone(&now);
        if gone != self.gone {
            let archive = if gone.is_empty() {
                Vec::new()
            } else {
                pack(OsStr::new(GONE), 0o100_644, (0, 0), &gone)
            };
            send(OsStr::new(GONE), &archive)?;
        }
        *self = Self { files, gone };
        Ok(true)
    }
}

/// Tells the page whenever something changes, for as long as the machine runs,
/// and that the visit has ended once it has. It sleeps in between, because an
/// idle machine should cost nothing.
pub fn watch() -> io::Result<()> {
    // Before anybody has logged in, who could change something.
    let mut told = Told::at_first();
    // Until then nobody is listening. See /etc/lines.
    while !Path::new("/tmp/sized").exists() {
        sleep(SETTLE);
    }

    let mut inotify = Inotify::init()?;
    inotify.watches().add(LEAVING, WatchMask::CLOSE_WRITE)?;
    let mut buffer = [0; 4096];
    let mut full = false;
    loop {
        // Every directory, again each time, since there may be new ones: one
        // that is watched already stays so. Before looking, so that whatever
        // changes from here on is seen by one or the other.
        let directories = walk(Path::new(HOME))
            .into_iter()
            .filter(|(_, about)| about.is_dir())
            .map(|(name, _)| Path::new(HOME).join(name));
        for directory in directories.chain([PathBuf::from(HOME)]) {
            let changes = WatchMask::CLOSE_WRITE
                | WatchMask::CREATE
                | WatchMask::DELETE
                | WatchMask::MOVE
                | WatchMask::ATTRIB;
            // Gone again already, or it would have worked.
            let _ = inotify.watches().add(directory, changes);
        }

        // Before looking too, so that everything the shell left is told.
        let leaving = fs::metadata(LEAVING)?.len() > 0;
        let fits = told.update()?;
        if !fits && !full {
            say("~ is over 16 MB: until it is not, changes here last only as long as this visit")?;
        }
        full = !fits;
        if leaving {
            page::tell("exit")?;
        }

        inotify.read_events_blocking(&mut buffer)?;
        sleep(SETTLE);
        while inotify.read_events(&mut buffer).is_ok() {}
    }
}

/// Tells whoever is at the terminal, whatever is running there.
fn say(what: &str) -> io::Result<()> {
    let mut terminal = OpenOptions::new().write(true).open("/dev/ttyS0")?;
    write!(terminal, "\r\n{what}\r\n")
}
