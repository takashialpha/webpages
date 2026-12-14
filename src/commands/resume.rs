//! `resume`: the resume, in a console.
//!
//! The words are `crate::resume`'s, the same ones the `/resume` page shows, so
//! this is a second way to read it rather than a second resume.

use crate::args::Args;
use crate::resume::{Entry, RESUME};
use crate::shell::{Line, Output, Session, Span};

pub fn resume(_session: &mut Session, _args: &Args<'_>) -> Output {
    let resume = &RESUME;

    let mut lines: Vec<Line> = vec![
        vec![Span::new(resume.name, "accent")],
        vec![Span::plain(resume.headline)],
        contact(),
    ];

    heading(&mut lines, "summary");
    lines.push(vec![Span::plain(resume.summary)]);

    heading(&mut lines, "projects");
    entries(&mut lines, resume.projects);
    lines.push(vec![Span::link(
        resume.more_projects.label,
        resume.more_projects.href,
    )]);

    heading(&mut lines, "open-source contributions");
    entries(&mut lines, resume.contributions);

    heading(&mut lines, "skills");
    entries(&mut lines, resume.skills);

    heading(&mut lines, "current focus");
    for item in resume.focus {
        lines.push(vec![Span::new("  - ", "dim"), Span::plain(*item)]);
    }

    // Where it is laid out properly, and where the PDF comes from.
    lines.push(Vec::new());
    lines.push(vec![
        Span::new("laid out, or saved as a pdf: ", "dim"),
        Span::link("takashialpha.com/resume", "/resume"),
    ]);

    Output::Lines(lines)
}

/// The ways to reach me, on one line.
fn contact() -> Line {
    let mut line = Line::new();
    for (index, link) in RESUME.contact.iter().enumerate() {
        if index > 0 {
            line.push(Span::new("  ", ""));
        }
        line.push(Span::link(link.label, link.href));
    }
    line
}

/// A blank line, then the section's name.
fn heading(lines: &mut Vec<Line>, title: &str) {
    lines.push(Vec::new());
    lines.push(vec![Span::new(title, "accent")]);
}

/// Names in a column, padded so what they are lines up beside them. The
/// padding is its own span, so a linked name is underlined and its gap is not.
fn entries(lines: &mut Vec<Line>, entries: &[Entry]) {
    let width = entries
        .iter()
        .map(|entry| entry.name.chars().count())
        .max()
        .unwrap_or_default();

    for entry in entries {
        let name = entry.href.map_or_else(
            || Span::plain(entry.name),
            |href| Span::link(entry.name, href),
        );
        let gap = " ".repeat(width - entry.name.chars().count() + 2);
        lines.push(vec![
            Span::plain("  "),
            name,
            Span::plain(gap),
            Span::plain(entry.summary),
        ]);
    }
}
