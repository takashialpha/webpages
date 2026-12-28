//! The home directory in the tty, as the machine and the page hand it to each
//! other: a file at a time, each an archive of its own.
//!
//! The format is cpio's, as the kernel reads it, since the page only has to give
//! them all to Linux when a machine starts. A file is a header, its path from
//! the root and its contents, the last two filled up to a multiple of four
//! bytes. The header is `070701` and thirteen numbers, in eight digits each.

#![forbid(unsafe_code)]

/// Where the home directory is, from the root.
pub const HOME: &str = "home/guest";

const HEADER: usize = 6 + 13 * 8;

/// What is after the last file, when somebody else made the archive.
const END: &[u8] = b"TRAILER!!!";

/// A file in an archive.
pub struct File<'a> {
    pub path: &'a [u8],
    pub mode: u32,
    pub contents: &'a [u8],
    /// The archive of it alone.
    pub archive: &'a [u8],
}

/// The directories in the home directory where a program that runs in the page
/// has its files: the ones it would have on any Linux.
#[must_use]
pub fn places(program: &str) -> &'static [&'static str] {
    match program {
        "audium" => &[
            ".config/audium",
            ".local/share/audium",
            ".local/state/audium",
        ],
        "doom" => &[".local/share/doom"],
        _ => &[],
    }
}

/// An archive of one file. `mode` is of what kind it is and who may do what.
#[must_use]
pub fn pack(path: &[u8], mode: u32, owner: (u32, u32), contents: &[u8]) -> Vec<u8> {
    let mut archive = Vec::with_capacity(HEADER + path.len() + contents.len() + 8);
    let fill = |archive: &mut Vec<u8>| archive.resize(archive.len().next_multiple_of(4), 0);
    let (uid, gid) = owner;
    let (size, length) = (contents.len(), path.len() + 1);
    archive.extend_from_slice(
        format!(
            "070701{0:08x}{mode:08x}{uid:08x}{gid:08x}{1:08x}{0:08x}{size:08x}\
             {0:08x}{0:08x}{0:08x}{0:08x}{length:08x}{0:08x}",
            0, 1
        )
        .as_bytes(),
    );
    archive.extend_from_slice(path);
    archive.push(0);
    fill(&mut archive);
    archive.extend_from_slice(contents);
    fill(&mut archive);
    archive
}

/// The files in an archive, up to the first thing that is not one.
pub fn unpack(archive: &[u8]) -> impl Iterator<Item = File<'_>> {
    let mut left = archive;
    std::iter::from_fn(move || {
        let number = |which: usize| {
            let digits = left.get(6 + which * 8..14 + which * 8)?;
            u32::from_str_radix(str::from_utf8(digits).ok()?, 16).ok()
        };
        let (size, length) = (number(6)? as usize, number(11)? as usize);
        let mode = number(1)?;
        let path = left.get(HEADER..(HEADER + length).checked_sub(1)?)?;
        let start = (HEADER + length).next_multiple_of(4);
        let contents = left.get(start..start + size)?;
        let (archive, rest) = left.split_at_checked((start + size).next_multiple_of(4))?;
        left = rest;
        (path != END).then_some(File {
            path,
            mode,
            contents,
            archive,
        })
    })
}
