//! What runs at takashialpha.com, and how each one is checked.
//!
//! One list, read by `server status` in the tty and later by a status page.
//! How a service is checked is part of the entry, so a new kind of check is a
//! new [`Check`] variant and every place that reports on services has to say
//! what it does with it before it compiles.

pub struct Service {
    pub name: &'static str,
    /// Where it answers, without the scheme.
    pub address: &'static str,
    pub summary: &'static str,
    pub check: Check,
}

/// How to tell whether a service is up.
pub enum Check {
    /// The server that sent this page. That it answered is the check, and it
    /// says how long it has been up.
    Itself,
}

pub const SERVICES: &[Service] = &[Service {
    name: "webpages",
    address: "takashialpha.com",
    summary: "this site: the pages, the tty and the resume",
    check: Check::Itself,
}];
