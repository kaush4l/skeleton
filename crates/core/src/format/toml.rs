//! A `.toml` file: a `name = "..."` line, then `[section]`s of
//! `key = "value"` lines. A default is written as a `#` comment.
//!
//! (`::toml` below is the TOML library; plain `toml` would be this module.)

use std::fmt::Write;

use super::{File, Format, Pair, Section};

pub struct Toml;

impl Format for Toml {
    fn extension(&self) -> &'static str {
        "toml"
    }

    fn read(&self, text: &str) -> File {
        let mut file = File { name: None, sections: Vec::new(), problems: Vec::new() };
        let table: ::toml::Table = match text.parse() {
            Ok(table) => table,
            Err(e) => {
                file.problems.push(format!("not read at all: {e}"));
                return file;
            }
        };
        for (key, value) in table {
            match value {
                ::toml::Value::Table(pairs) => file.sections.push(Section {
                    name: key,
                    pairs: pairs
                        .into_iter()
                        .map(|(key, value)| Pair { key, value: as_text(value), is_default: false })
                        .collect(),
                }),
                ::toml::Value::String(name) if key == "name" => file.name = Some(name),
                _ => file.problems.push(format!("{key}: neither `name` nor a section")),
            }
        }
        file
    }

    fn write(&self, file: &File) -> String {
        let mut text = String::from("# A line that starts with # is a default this file does not set.\n");
        if let Some(name) = &file.name {
            let _ = writeln!(text, "\nname = {}", quoted(name));
        }
        for section in &file.sections {
            let _ = writeln!(text, "\n[{}]", section.name);
            for pair in &section.pairs {
                let comment = if pair.is_default { "# " } else { "" };
                let _ = writeln!(text, "{comment}{} = {}", pair.key, quoted(&pair.value));
            }
        }
        text
    }
}

/// A TOML string, quoted and escaped by the TOML library.
fn quoted(text: &str) -> String {
    ::toml::Value::String(text.to_string()).to_string()
}

/// A value as text: a string's contents, anything else as TOML writes it.
fn as_text(value: ::toml::Value) -> String {
    match value {
        ::toml::Value::String(text) => text,
        other => other.to_string(),
    }
}
