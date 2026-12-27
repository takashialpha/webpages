//! `server`: what runs at takashialpha.com, and how each service is doing.
//! The list is `crate::status`'s, so this grows as the services do.

use super::{accent, faint, wrap};
use crate::clock;
use crate::status::{Check, SERVICES};

/// Each service: its name and its state, what it is, and where it answers.
///
/// `uptime` is what the server said when it sent the page.
pub fn server(uptime: i64, cols: usize) -> String {
    let width = SERVICES
        .iter()
        .map(|service| service.name.chars().count())
        .max()
        .unwrap_or_default();

    let mut text = Vec::new();
    for service in SERVICES {
        let state = match service.check {
            Check::Itself => format!(
                "up {}",
                clock::format_duration(uptime + clock::since_load_secs())
            ),
        };
        text.push(format!("{:width$}  {}", service.name, accent(&state)));
        text.push(format!("  {}", faint(&wrap(service.summary, cols, 2))));
        text.push(format!("  https://{}", service.address));
    }
    text.join("\n")
}
