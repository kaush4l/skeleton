//! One line of a settings form: what it is called, what it holds, and what
//! kind of value it takes.
//!
//! A concept lists its fields; the renderer draws them (a text box, a
//! drop-down, a checkbox) and the server sends back what the owner typed.
//! Every field has plain help (shown behind a "?" beside it) and an expert
//! note, and is either **basic** (shown first) or **advanced** (shown under
//! "Advanced details", where parameters live).
//! Before a concept ever sees a typed value, [`Field::accept`] checks its
//! shape: not too long, a number in range, one of the offered choices. That
//! check is the same for every concept, so every concept gets bounded input
//! for free and only checks meaning (is this channel allowed?).
//!
//! A secret field (a password) is never filled in: its value is always
//! empty, and an empty answer means "keep the current one".

use serde::Serialize;

use crate::plan::Problem;

/// The longest any single value may be, whatever its field says. A bound for
/// every input, so nothing typed can grow without limit.
pub const LONGEST_VALUE: usize = 16 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Field {
    /// The name the form sends back: `channel`.
    pub key: String,
    /// The plain name people read: "Channel".
    pub label: String,
    /// The expert name beside it: "802.11 channel number".
    pub expert: String,
    /// One sentence that helps someone choose.
    pub help: String,
    pub kind: FieldKind,
    /// Basic fields come first; advanced ones sit under "Advanced details".
    pub level: Level,
    /// The current value, as text. Always empty for secrets.
    pub value: String,
    /// The default, for fields that have one (every parameter does).
    pub default: Option<String>,
}

/// Where a field sits on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Level {
    /// What most people change.
    Basic,
    /// Fine tuning, shown under "Advanced details".
    Advanced,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum FieldKind {
    /// One line of text, at most `max_len` bytes.
    Text { max_len: usize },
    /// A password. Never shown; empty means "keep the current one".
    Secret { max_len: usize },
    /// A whole number from `min` to `max`, in `unit` ("seconds", "dBm").
    Number { min: i64, max: i64, unit: String },
    /// One of a fixed list.
    Choice { options: Vec<Choice> },
    /// On or off.
    Toggle,
    /// A list, one entry per line, like the `example`.
    Lines { example: String, max_lines: usize },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

impl Choice {
    pub fn new(value: &str, label: &str) -> Choice {
        Choice { value: value.to_string(), label: label.to_string() }
    }
}

impl Field {
    /// A basic field. `help` is the plain sentence behind the "?"; `expert`
    /// is the expert term or note beside it.
    pub fn new(key: &str, label: &str, expert: &str, help: &str, kind: FieldKind, value: impl Into<String>) -> Field {
        let value = if matches!(kind, FieldKind::Secret { .. }) { String::new() } else { value.into() };
        Field {
            key: key.to_string(),
            label: label.to_string(),
            expert: expert.to_string(),
            help: help.to_string(),
            kind,
            level: Level::Basic,
            value,
            default: None,
        }
    }

    /// Move this field under "Advanced details".
    pub fn advanced(mut self) -> Field {
        self.level = Level::Advanced;
        self
    }

    pub fn is_secret(&self) -> bool {
        matches!(self.kind, FieldKind::Secret { .. })
    }

    /// Check the shape of a typed value and return it tidied up (toggles
    /// become "on" or "off", numbers lose stray spaces, line ends become
    /// "\n"). Meaning is the concept's job; shape is checked here.
    pub fn accept(&self, typed: &str) -> Result<String, Problem> {
        let problem = |says: String| Problem::about(&self.key, says);
        if typed.len() > LONGEST_VALUE {
            return Err(problem(format!("{} is far too long.", self.label)));
        }
        match &self.kind {
            FieldKind::Text { max_len } | FieldKind::Secret { max_len } => {
                if typed.len() > *max_len {
                    return Err(problem(format!("{} can be at most {max_len} bytes long.", self.label)));
                }
                if typed.chars().any(char::is_control) {
                    return Err(problem(format!("{} cannot contain control characters or line breaks.", self.label)));
                }
                Ok(typed.to_string())
            }
            FieldKind::Number { min, max, unit } => match typed.trim().parse::<i64>() {
                Ok(n) if n >= *min && n <= *max => Ok(n.to_string()),
                _ => Err(problem(format!("{} must be a whole number from {min} to {max} {unit}.", self.label))),
            },
            FieldKind::Choice { options } => match options.iter().find(|o| o.value == typed.trim()) {
                Some(option) => Ok(option.value.clone()),
                None => {
                    let allowed: Vec<&str> = options.iter().map(|o| o.value.as_str()).collect();
                    Err(problem(format!("{} must be one of: {}.", self.label, allowed.join(", "))))
                }
            },
            FieldKind::Toggle => match typed.trim() {
                "on" | "true" | "yes" | "1" => Ok("on".to_string()),
                "off" | "false" | "no" | "0" | "" => Ok("off".to_string()),
                _ => Err(problem(format!("{} must be on or off.", self.label))),
            },
            FieldKind::Lines { max_lines, .. } => {
                let lines: Vec<&str> = typed.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
                if lines.len() > *max_lines {
                    return Err(problem(format!("{} can have at most {max_lines} lines.", self.label)));
                }
                if lines.iter().any(|l| l.chars().any(char::is_control)) {
                    return Err(problem(format!("{} cannot contain control characters.", self.label)));
                }
                Ok(lines.join("\n"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(kind: FieldKind) -> Field {
        Field::new("k", "Thing", "thing", "", kind, "")
    }

    #[test]
    fn a_secret_field_never_carries_its_value() {
        let f = Field::new("password", "Password", "WPA passphrase", "", FieldKind::Secret { max_len: 63 }, "hunter2hunter2");
        assert_eq!(f.value, "");
    }

    #[test]
    fn text_longer_than_its_limit_is_a_problem() {
        assert!(field(FieldKind::Text { max_len: 3 }).accept("abcd").is_err());
        assert_eq!(field(FieldKind::Text { max_len: 3 }).accept("abc").ok().as_deref(), Some("abc"));
    }

    #[test]
    fn text_with_a_line_break_is_a_problem() {
        assert!(field(FieldKind::Text { max_len: 30 }).accept("a\nb").is_err());
    }

    #[test]
    fn numbers_must_be_whole_and_in_range() {
        let f = field(FieldKind::Number { min: 1, max: 10, unit: "seconds".into() });
        assert_eq!(f.accept(" 7 ").ok().as_deref(), Some("7"));
        assert!(f.accept("11").is_err_and(|p| p.says.contains("from 1 to 10 seconds")));
        assert!(f.accept("7.5").is_err());
    }

    #[test]
    fn a_choice_must_be_one_offered() {
        let f = field(FieldKind::Choice { options: vec![Choice::new("20", "20 MHz"), Choice::new("40", "40 MHz")] });
        assert!(f.accept("40").is_ok());
        assert!(f.accept("80").is_err());
    }

    #[test]
    fn toggles_become_on_or_off() {
        let f = field(FieldKind::Toggle);
        assert_eq!(f.accept("true").ok().as_deref(), Some("on"));
        assert_eq!(f.accept("").ok().as_deref(), Some("off"));
        assert!(f.accept("maybe").is_err());
    }

    #[test]
    fn lines_drop_blanks_and_respect_the_limit() {
        let f = field(FieldKind::Lines { example: String::new(), max_lines: 2 });
        assert_eq!(f.accept("a\r\n\n  b  \n").ok().as_deref(), Some("a\nb"));
        assert!(f.accept("a\nb\nc").is_err());
    }
}
