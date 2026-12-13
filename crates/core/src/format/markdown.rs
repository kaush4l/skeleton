//! A `.md` file: exactly five kinds of line. A theme, for example:
//!
//! ```markdown
//! # Ocean
//!
//! ## dark
//! - color-accent: #409CFF
//! <!-- - color-error: #F5394F -->
//! ```
//!
//! `# name` (once, before any section), `## section` (starts one),
//! `- key: value` (one value), `<!-- ... -->` (a comment, on one line;
//! a default is written as one) and blank lines. Any other line is kept as
//! a problem, with its line number, and the rest still reads.

use std::fmt::Write;

use super::{File, Format, Pair, Section};

pub struct Markdown;

impl Format for Markdown {
    fn extension(&self) -> &'static str {
        "md"
    }

    fn read(&self, text: &str) -> File {
        let mut file = File { name: None, sections: Vec::new(), problems: Vec::new() };
        for (index, line) in text.lines().enumerate() {
            let number = index + 1;
            let line = line.trim();
            if line.is_empty() || (line.starts_with("<!--") && line.ends_with("-->")) {
                continue;
            }
            if let Some(section) = line.strip_prefix("## ") {
                file.sections.push(Section { name: section.trim().to_string(), pairs: Vec::new() });
            } else if let Some(name) = line.strip_prefix("# ") {
                if file.name.is_none() && file.sections.is_empty() {
                    file.name = Some(name.trim().to_string());
                } else {
                    file.problems.push(format!("line {number}: `# name` comes once, before any section"));
                }
            } else if let Some(pair) = line.strip_prefix("- ") {
                match (pair.split_once(':'), file.sections.last_mut()) {
                    (Some((key, value)), Some(section)) => section.pairs.push(Pair {
                        key: key.trim().to_string(),
                        value: value.trim().to_string(),
                        is_default: false,
                    }),
                    (Some(_), None) => file.problems.push(format!("line {number}: a value before any `## section`")),
                    (None, _) => file.problems.push(format!("line {number}: `{line}` is not `- key: value`")),
                }
            } else {
                file.problems
                    .push(format!("line {number}: `{line}` is not `# name`, `## section`, `- key: value` or a comment"));
            }
        }
        file
    }

    fn write(&self, file: &File) -> String {
        let mut text = String::from("<!-- A line in a comment is a default this file does not set. -->\n");
        if let Some(name) = &file.name {
            // One line: a line break in the name would start a new line of the file.
            let _ = writeln!(text, "\n# {}", name.lines().collect::<Vec<_>>().join(" "));
        }
        for section in &file.sections {
            let _ = writeln!(text, "\n## {}", section.name);
            for pair in &section.pairs {
                let _ = match pair.is_default {
                    false => writeln!(text, "- {}: {}", pair.key, pair.value),
                    true => writeln!(text, "<!-- - {}: {} -->", pair.key, pair.value),
                };
            }
        }
        text
    }
}
