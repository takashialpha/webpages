//! The content tree the shell walks.
//!
//! Everything is in `content/` and baked in at compile time, so a new section
//! is a file and a line in [`ROOT`]. `ls`, `cat`, `cd` and completion all read
//! this tree, so they cannot disagree.

/// A named entry in a directory.
pub struct Entry {
    pub name: &'static str,
    pub node: Node,
}

/// A directory, a file's text, or something runnable.
pub enum Node {
    Dir(&'static [Entry]),
    File(&'static str),
    Program(&'static crate::program::Listing),
}

impl Node {
    /// One name in this node. Files have no children.
    #[must_use]
    pub fn child(&self, name: &str) -> Option<&'static Self> {
        match *self {
            Self::Dir(entries) => entries
                .iter()
                .find(|entry| entry.name == name)
                .map(|entry| &entry.node),
            Self::File(_) | Self::Program(_) => None,
        }
    }

    /// The entries of a directory, or an empty slice for a file.
    #[must_use]
    pub const fn entries(&self) -> &'static [Entry] {
        match *self {
            Self::Dir(entries) => entries,
            Self::File(_) | Self::Program(_) => &[],
        }
    }
}

pub const ROOT: Node = Node::Dir(&[
    // Programs.
    Entry {
        name: "bin",
        node: Node::Dir(crate::program::BIN),
    },
    // The GitHub profile README, trimmed down to what reads well under `cat`.
    Entry {
        name: "README.md",
        node: Node::File(include_str!("../content/README.md")),
    },
]);

/// A path against a working directory. Handles `.`, `..` and `~`, and will not
/// walk above the top.
///
/// A leading `/` never resolves: this tree is a home directory and there is no
/// root above it.
///
/// Returns segments, which [`node_at`] turns back into a node.
#[must_use]
pub fn resolve(cwd: &[&'static str], path: &str) -> Option<Vec<&'static str>> {
    if path.starts_with('/') {
        return None;
    }

    let mut segments = if path.starts_with('~') {
        Vec::new()
    } else {
        cwd.to_vec()
    };

    for part in path.split('/') {
        match part {
            "" | "." | "~" => {}
            ".." => {
                segments.pop();
            }
            name => {
                // Only names that are really there can enter the path, which
                // is what keeps the segments `'static`.
                let here = node_at(&segments)?;
                let entry = here.entries().iter().find(|entry| entry.name == name)?;
                segments.push(entry.name);
            }
        }
    }
    Some(segments)
}

/// Segments back to the node they name.
#[must_use]
pub fn node_at(segments: &[&str]) -> Option<&'static Node> {
    let mut node = &ROOT;
    for segment in segments {
        node = node.child(segment)?;
    }
    Some(node)
}

/// A path the way the prompt and `pwd` show it, rooted at `~`.
#[must_use]
pub fn display_path(segments: &[&str]) -> String {
    if segments.is_empty() {
        "~".to_owned()
    } else {
        format!("~/{}", segments.join("/"))
    }
}
