//! `resume`: the resume, in a console.
//!
//! The words are `crate::resume`'s, the same ones the `/resume` page shows, so
//! this is a second way to read it rather than a second resume.

use super::{accent, faint, wrap};
use crate::resume::{Entry, RESUME};

pub fn resume(cols: usize) -> String {
    let resume = &RESUME;
    let mut text = vec![
        accent(resume.name),
        wrap(resume.headline, cols, 0),
        String::new(),
    ];
    // An address says what it is by itself, and the terminal links it.
    text.extend(
        resume
            .contact
            .iter()
            .map(|link| link.href.trim_start_matches("mailto:").to_owned()),
    );

    heading(&mut text, "summary");
    text.push(wrap(resume.summary, cols, 0));

    heading(&mut text, "projects");
    entries(&mut text, resume.projects, cols);
    text.push(wrap(resume.more_projects.label, cols, 0));

    heading(&mut text, "open-source contributions");
    entries(&mut text, resume.contributions, cols);

    heading(&mut text, "skills");
    entries(&mut text, resume.skills, cols);

    heading(&mut text, "current focus");
    text.extend(
        resume
            .focus
            .iter()
            .map(|item| format!("  - {}", wrap(item, cols, 4))),
    );

    // Where it is laid out properly, and where the PDF comes from.
    text.push(String::new());
    text.push(faint("laid out, or saved as a pdf:"));
    text.push(crate::page_url("/resume"));
    text.join("\n")
}

/// A blank line, then the section's name.
fn heading(text: &mut Vec<String>, title: &str) {
    text.push(String::new());
    text.push(accent(title));
}

/// Each name, and what it is and where it lives beside it in a column.
fn entries(text: &mut Vec<String>, entries: &[Entry], cols: usize) {
    let width = entries
        .iter()
        .map(|entry| entry.name.chars().count())
        .max()
        .unwrap_or_default();
    let column = width + 4;

    for entry in entries {
        text.push(format!(
            "  {:width$}  {}",
            entry.name,
            wrap(entry.summary, cols, column)
        ));
        if let Some(href) = entry.href {
            text.push(format!("{:column$}{href}", ""));
        }
    }
}
