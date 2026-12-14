//! `server`: what runs at takashialpha.com, and how each service is doing.
//! The list is `crate::status`'s, so this grows as the services do.

use crate::args::Args;
use crate::clock;
use crate::shell::{Line, Output, Session, Span};
use crate::status::{Check, SERVICES};

/// One service to a line: its name, where it answers, and its state.
pub fn server(_session: &mut Session, _args: &Args<'_>) -> Output {
    // Characters, not bytes: these are columns to pad to. See `help`.
    let name_width = column("service", SERVICES.iter().map(|service| service.name));
    let address_width = column("address", SERVICES.iter().map(|service| service.address));

    let mut lines: Vec<Line> = vec![vec![Span::new(
        format!(
            "{:name_width$}  {:address_width$}  state",
            "service", "address"
        ),
        "dim",
    )]];
    for service in SERVICES {
        let state = match service.check {
            Check::Itself => format!("up {}", clock::format_duration(clock::uptime_secs())),
        };
        let padding = " ".repeat(address_width - service.address.chars().count() + 2);
        lines.push(vec![
            Span::plain(format!("{:name_width$}  ", service.name)),
            Span::link(service.address, format!("https://{}", service.address)),
            Span::plain(padding),
            Span::new(state, "accent"),
        ]);
        lines.push(vec![Span::new(format!("  {}", service.summary), "dim")]);
    }
    Output::Lines(lines)
}

/// The width of a column: its widest cell, or its header.
fn column<'a>(header: &str, cells: impl Iterator<Item = &'a str>) -> usize {
    cells
        .map(|cell| cell.chars().count())
        .fold(header.chars().count(), usize::max)
}
