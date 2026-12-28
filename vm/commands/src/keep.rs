//! Keeps the home directory from one visit to the next.
//!
//! The machine is all in memory and gone with the tab, so what is kept is with
//! the page, which puts it in the browser's storage. It is a cpio archive, as
//! the root filesystem is, and the page hands the next machine one after the
//! other: Linux unpacks both before anything starts, so there is nothing to
//! restore.
//!
//! Only what differs from `/etc/skel` is in it, which is the home directory a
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
use inotify::{Inotify, WatchMask};

use crate::page;

const HOME: &str = "/home/guest";
const SKEL: &str = "/etc/skel";

/// What was deleted out of `/etc/skel`'s files, a path to a line. `/etc/rc`
/// deletes them again.
const GONE: &str = "etc/gone";

/// The most there is room for. A browser gives the whole site about five
/// million characters, and this is more than half of them once it is text.
const MOST: u64 = 2 << 20;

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

/// Adds a file to an archive, in the format the kernel reads: a header of
/// thirteen numbers, the name and the contents, each filled up to a multiple of
/// four bytes.
fn pack(archive: &mut Vec<u8>, name: &OsStr, mode: u32, owner: (u32, u32), contents: &[u8]) {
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
    fill(archive);
    archive.extend_from_slice(contents);
    fill(archive);
}

/// The home directory, as far as it is not what it started as. Nothing at all
/// when it is. `None` when it is too much.
fn archive() -> Option<Vec<u8>> {
    let (home, skel) = (Path::new(HOME), Path::new(SKEL));
    let (now, before) = (walk(home), walk(skel));
    let mut archive = Vec::new();

    for (name, about) in &now {
        // Before reading it: it could be more than there is memory.
        if archive.len() as u64 + about.len() > MOST {
            return None;
        }
        let path = home.join(name);
        let Some(inside) = contents(&path, about) else {
            continue;
        };
        let same = before.get(name).is_some_and(|before| {
            before.mode() == about.mode()
                && contents(&skel.join(name), before).as_ref() == Some(&inside)
        });
        if !same {
            // From the root, and without the slash.
            let path = path.strip_prefix("/").unwrap_or(&path);
            let owner = (about.uid(), about.gid());
            pack(&mut archive, path.as_os_str(), about.mode(), owner, &inside);
        }
    }

    let gone: Vec<u8> = before
        .keys()
        .filter(|name| !now.contains_key(*name))
        .flat_map(|name| [name.as_os_str().as_bytes(), b"\n"].concat())
        .collect();
    if !gone.is_empty() {
        pack(&mut archive, OsStr::new(GONE), 0o100_644, (0, 0), &gone);
    }
    if !archive.is_empty() {
        pack(&mut archive, OsStr::new("TRAILER!!!"), 0, (0, 0), &[]);
    }
    Some(archive)
}

fn send(archive: &[u8]) -> io::Result<()> {
    page::tell(&format!("keep {}", BASE64_STANDARD.encode(archive)))
}

/// Sends it as it is now. For when the shell has ended, and the visit with it.
pub fn once() -> io::Result<()> {
    archive().map_or(Ok(()), |archive| send(&archive))
}

/// Sends it whenever it changes, for as long as the machine runs. It sleeps in
/// between, because an idle machine should cost nothing.
pub fn watch() -> io::Result<()> {
    // Until then nobody is listening. See /etc/lines.
    while !Path::new("/tmp/sized").exists() {
        sleep(SETTLE);
    }

    let mut inotify = Inotify::init()?;
    let mut buffer = [0; 4096];
    let (mut last, mut full) = (None, false);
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

        let now = archive();
        if let Some(archive) = &now {
            full = false;
            if last.as_ref() != Some(archive) {
                send(archive)?;
                last.clone_from(&now);
            }
        } else if !full {
            full = true;
            say("~ is over 2 MB: until it is not, changes here last only as long as this visit")?;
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
