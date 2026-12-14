//! The resume, written once.
//!
//! The `/resume` page and the tty's `resume` command both read [`RESUME`], so
//! the two cannot say different things. The page is how it is meant to be read
//! and printed; the command is the same words in a console.
//!
//! The PDF is the visitor's browser printing the page, with the print styles in
//! main.css. Nothing here makes one: a request costs what any page does.

mod print;

pub use print::PrintButton;

/// A place to find someone or something, shown as `label` and pointing at
/// `href`.
pub struct Link {
    pub label: &'static str,
    pub href: &'static str,
}

/// A name, a line about it, and where it lives.
pub struct Entry {
    pub name: &'static str,
    pub summary: &'static str,
    pub href: Option<&'static str>,
}

pub struct Resume {
    pub name: &'static str,
    pub headline: &'static str,
    pub contact: &'static [Link],
    pub summary: &'static str,
    pub projects: &'static [Entry],
    /// Said after the projects, since they are a selection.
    pub more_projects: Link,
    pub contributions: &'static [Entry],
    pub skills: &'static [Entry],
    pub focus: &'static [&'static str],
}

pub const RESUME: Resume = Resume {
    name: "takashialpha",
    headline: "Systems software developer · Rust · Linux · Infrastructure",
    contact: &[
        Link {
            label: "github.com/takashialpha",
            href: "https://github.com/takashialpha",
        },
        Link {
            label: "takashialpha.com",
            href: "https://takashialpha.com",
        },
        Link {
            label: "dev@takashialpha.com",
            href: "mailto:dev@takashialpha.com",
        },
    ],
    summary: "Systems software developer who works mostly in Rust and spends most of the day in a \
              terminal. Enjoys low-level work above all, and has used Linux as the only operating \
              system for years. Thinks about systems as a whole and puts time into getting the \
              fundamentals right, since a weak foundation makes everything built on top of it \
              harder to reason about and maintain.",
    projects: &[
        Entry {
            name: "audium",
            summary: "Terminal (TUI) music app written in Rust.",
            href: Some("https://github.com/takashialpha/audium"),
        },
        Entry {
            name: "swagsh",
            summary: "A shell written in Rust.",
            href: Some("https://github.com/takashialpha/swagsh"),
        },
        Entry {
            name: "carboxyl",
            summary: "Rust project; current maintainer.",
            href: Some("https://github.com/carboxyl-rs/carboxyl"),
        },
        Entry {
            name: "webpages",
            summary: "Personal site built with Leptos (Rust), live at takashialpha.com.",
            href: Some("https://github.com/takashialpha/webpages"),
        },
    ],
    more_projects: Link {
        label: "More in the pinned repositories at github.com/takashialpha.",
        href: "https://github.com/takashialpha",
    },
    contributions: &[
        Entry {
            name: "Cloudflare Foundations",
            summary: "Several contributions merged.",
            href: Some("https://github.com/cloudflare/foundations"),
        },
        Entry {
            name: "Ratatui",
            summary: "Worked in the Rust terminal UI library.",
            href: Some("https://github.com/ratatui/ratatui"),
        },
        Entry {
            name: "Servo",
            summary: "Worked in the Rust web engine.",
            href: Some("https://github.com/servo/servo"),
        },
    ],
    skills: &[
        Entry {
            name: "Rust",
            summary: "Low-level code, terminal apps, systems work, and occasional web development \
                      (Leptos).",
            href: None,
        },
        Entry {
            name: "Linux",
            summary: "Daily driver for years; in-depth study of syscalls, memory management, init, \
                      filesystems and context switches.",
            href: None,
        },
        Entry {
            name: "Infrastructure",
            summary: "End-to-end ownership from servers and backend services to the client: VPS \
                      and self-hosting, routing, DNS, proxying, and containers where they make \
                      sense.",
            href: None,
        },
    ],
    focus: &[
        "Building more terminal-first tools",
        "Low-level and performance work",
    ],
};
