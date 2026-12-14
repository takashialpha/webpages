//! The commands that walk the tree: `ls`, `cd`, `cat`, `pwd`.

use crate::args::Args;
use crate::fs::{self, Node};
use crate::shell::{Line, Output, Session, Span, body_lines, error, error_line, line};

pub fn ls(session: &mut Session, args: &Args<'_>) -> Output {
    let here = ["."];
    let targets = if args.operands().is_empty() {
        &here[..]
    } else {
        args.operands()
    };

    let mut missing: Vec<Line> = Vec::new();
    let mut files: Vec<Line> = Vec::new();
    let mut dirs: Vec<(&str, &'static Node)> = Vec::new();

    for target in targets {
        match fs::resolve(&session.cwd, target).and_then(|segments| fs::node_at(&segments)) {
            None => missing.push(error_line(format!(
                "ls: {target}: No such file or directory"
            ))),
            // Naming a file lists the file, the way `ls` does.
            Some(Node::File(_) | Node::Program(_)) => {
                files.push(vec![Span::plain(*target)]);
            }
            Some(node) => dirs.push((target, node)),
        }
    }

    // The plain case keeps the grid: one directory, in columns.
    if missing.is_empty()
        && files.is_empty()
        && !args.has('1')
        && let [(_, node)] = dirs[..]
    {
        return Output::Columns(entry_lines(node, args.has('a')));
    }

    // Anything else is several blocks, and blocks need headers between them,
    // which one flowed grid cannot do.
    let mut lines = missing;
    lines.extend(files);

    // Only worth a header when there is more than one thing to tell apart.
    let labeled = dirs.len() > 1 || !lines.is_empty();
    for (name, node) in dirs {
        if !lines.is_empty() {
            lines.push(vec![]);
        }
        if labeled {
            lines.push(vec![Span::plain(format!("{name}:"))]);
        }
        lines.extend(entry_lines(node, args.has('a')));
    }

    Output::Lines(lines)
}

/// One line per entry, directories marked with a trailing slash.
fn entry_lines(node: &Node, all: bool) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    if all {
        lines.push(vec![Span::new("./", "dir")]);
        lines.push(vec![Span::new("../", "dir")]);
    }
    lines.extend(node.entries().iter().map(|entry| match entry.node {
        Node::Dir(_) => vec![Span::new(format!("{}/", entry.name), "dir")],
        // Coloured the way `ls` colours anything you run rather than read.
        Node::Program(_) => vec![Span::new(entry.name, "accent")],
        Node::File(_) => vec![Span::plain(entry.name)],
    }));
    lines
}

pub fn cd(session: &mut Session, args: &Args<'_>) -> Output {
    let target = args.first().unwrap_or("~");

    // `cd -` goes back and says where, the way bash does. It is why a lone
    // dash parses as an operand.
    if target == "-" {
        let back = std::mem::take(&mut session.prev);
        session.prev = std::mem::replace(&mut session.cwd, back);
        return line(session.prompt_path());
    }

    let Some(segments) = fs::resolve(&session.cwd, target) else {
        return error(format!("cd: {target}: No such file or directory"));
    };
    match fs::node_at(&segments) {
        Some(Node::Dir(_)) => {
            session.prev = std::mem::replace(&mut session.cwd, segments);
            Output::Nothing
        }
        Some(Node::File(_) | Node::Program(_)) => error(format!("cd: {target}: Not a directory")),
        None => error(format!("cd: {target}: No such file or directory")),
    }
}

/// Every operand in order, files as their text and anything else as the
/// complaint `cat` would make. `-n` numbers across the whole run, not per file.
pub fn cat(session: &mut Session, args: &Args<'_>) -> Output {
    let numbered = args.has('n');
    let mut lines: Vec<Line> = Vec::new();

    for target in args.operands() {
        let body = match fs::resolve(&session.cwd, target)
            .and_then(|segments| fs::node_at(&segments))
        {
            Some(Node::File(text)) => body_lines(text),
            Some(Node::Dir(_)) => vec![error_line(format!("cat: {target}: Is a directory"))],
            // Nothing to print. What it is instead is `ls`'s business.
            Some(Node::Program(_)) => vec![error_line(format!("cat: {target}: is a binary file"))],
            None => vec![error_line(format!(
                "cat: {target}: No such file or directory"
            ))],
        };
        lines.extend(body);
    }

    if numbered {
        for (count, line) in lines.iter_mut().enumerate() {
            line.insert(0, Span::new(format!("{:>6}  ", count + 1), "dim"));
        }
    }
    Output::Lines(lines)
}

pub fn pwd(session: &mut Session, _args: &Args<'_>) -> Output {
    line(session.prompt_path())
}
