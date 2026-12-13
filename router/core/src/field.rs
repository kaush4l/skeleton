//! One line of a settings form: what it is called, what it holds, and what
//! kind of value it takes.
//!
//! A job lists its fields; the renderer draws them (a text box, a
//! drop-down, a checkbox) and the server sends back what the owner typed.
//! Every field has plain help (shown behind a "?" beside it) and an expert
//! note, and is either **basic** (shown first) or **advanced** (shown under
//! "Advanced details", where parameters live).
//! Before a job ever sees a typed value, [`Field::accept`] checks its
//! shape: no longer than its field states, a number in range, one of the
//! offered choices. That check is the same for every job, so every job
//! gets bounded input for free and only checks meaning (is this channel
//! allowed?).
//!
//! A secret field (a password) is never filled in: its value is always
//! empty, and an empty answer means "keep the current one".
//!
//! Three things on a field are filled in by the server, never by a job:
//! the words shown beside the label (`beside`: the old product's name for
//! the setting, from the layout, or its expert term), and, when the owner
//! sent the form and something was wrong, what they typed (`value`) and the
//! problem with it (`problem`), so the form comes back as they left it with
//! each problem under its field.

use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;

use crate::plan::{shown, Problem, ECHO_MOST};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// The longest one line of a list may be, in bytes. Every value is bounded
/// by what its own field states, never by a hidden cap (black-box M2): a
/// text by its `max_len`, a list by its `max_lines` lines of at most this
/// many bytes each. The longest line any list takes is an SSH key (an RSA
/// 16384-bit key is about 2,800 characters; the admin access job reads
/// lines of up to 4,096). Above every field's limit is the web server's
/// own: a whole form post or MCP request is at most `request_limit_kib`.
pub const LONGEST_LIST_LINE: usize = 4096;

/// A word of a list's line still to be filled in: a suggested line leaves
/// it for the owner ("printer tcp ? 10.77.0.150"), and a row sends it for a
/// cell left empty inside the row, so the job's reader names that column
/// instead of reading the line a word short (UI-33, UI-34). A page draws
/// it as an empty box marked "?".
pub const UNFILLED: &str = "?";

/// Unicode "format" characters (general category Cf) that can hide or
/// reorder text: the soft hyphen, Arabic and Syriac marks, the Mongolian
/// vowel separator, zero-width spaces and joiners, left-to-right and
/// right-to-left marks, embeddings, overrides and isolates, invisible
/// operators, the byte-order mark, interlinear annotation, and tags.
pub const FORMAT_CHARACTERS: &[(char, char)] = &[
    ('\u{00AD}', '\u{00AD}'),
    ('\u{0600}', '\u{0605}'),
    ('\u{061C}', '\u{061C}'),
    ('\u{06DD}', '\u{06DD}'),
    ('\u{070F}', '\u{070F}'),
    ('\u{180E}', '\u{180E}'),
    ('\u{200B}', '\u{200F}'),
    ('\u{202A}', '\u{202E}'),
    ('\u{2060}', '\u{2064}'),
    ('\u{2066}', '\u{206F}'),
    ('\u{FEFF}', '\u{FEFF}'),
    ('\u{FFF9}', '\u{FFFB}'),
    ('\u{E0001}', '\u{E0001}'),
    ('\u{E0020}', '\u{E007F}'),
];

/// Is this one of the [`FORMAT_CHARACTERS`]: invisible, and able to hide
/// or reorder the text around it? A field refuses it (BB-L1); the page and
/// the agent's text show none of it.
pub fn is_invisible(c: char) -> bool {
    FORMAT_CHARACTERS.iter().any(|(first, last)| (*first..=*last).contains(&c))
}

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
    /// A problem with what the owner typed here, shown under the field.
    pub problem: Option<String>,
    /// Words shown beside the label: the old product's name for this
    /// setting ("DD-WRT: WAN Connection Type") or its expert term. Set by
    /// the server from the layout in use.
    pub beside: Option<String>,
    /// A secret that asks for the password already in use (the browser
    /// may fill it in), not a new one.
    pub asks_current: bool,
    /// The page opens with the focus here: the one field a page asks for
    /// first (the password asked again, UI-26). A page's look, not data
    /// an agent reads.
    #[serde(skip)]
    pub autofocus: bool,
    /// Left empty, this field keeps what the machine has ("Leave it empty
    /// to keep the name the router has"), so emptying it is no change a
    /// person sees (K-37).
    pub empty_keeps: bool,
    /// This field must be filled once the list it names has a line (the
    /// blocklist's server for the devices that skip it): a page that adds a
    /// line to that list opens on this field while it is empty (UI-34).
    #[serde(skip)]
    pub needed_with: Option<String>,
    /// The page this form is on has a guide chapter with a heading for
    /// this field ("More in the guide" links to it).
    pub in_guide: bool,
    /// For a list: the name of each word of a line ("name", "hardware
    /// address", "always or days", "time span"). Set, the list is drawn as
    /// rows, one input per word and one row per line, with blank rows to
    /// add and a remove box per row; the plain lines stay one click away.
    /// The server joins the rows back into lines before the job sees them,
    /// so the job still reads lines. Empty: one box of lines.
    pub columns: Vec<String>,
    /// For a list drawn as rows: a column that takes one of a fixed set of
    /// words (`(1, ["tcp", "udp", "both"])`), drawn as a choice (UI-16).
    pub column_choices: Vec<(usize, Vec<String>)>,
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

/// A whole number's range with its unit, in the words a person would say
/// (black-box L6): "from 1 to 60 seconds", "from -100 to 0 dBm", or, when
/// the unit names what the number is, "a UDP port from 0 to 65535" (never
/// "from 0 to 65535 UDP port"). For a sentence that ends "must be from ...;
/// it is 7" and for a parameter's expert note.
pub fn range_words(min: i64, max: i64, unit: &str) -> String {
    if unit.is_empty() || said_after_a_number(unit) {
        format!("from {min} to {max} {unit}").trim_end().to_string()
    } else {
        format!("{} {unit} from {min} to {max}", article(unit))
    }
}

/// What a whole-number field takes, as a person would say it: "a whole
/// number from 1 to 60 seconds", or "a priority from 1 to 32765".
pub fn number_words(min: i64, max: i64, unit: &str) -> String {
    let range = range_words(min, max, unit);
    if range.starts_with("from ") {
        format!("a whole number {range}")
    } else {
        range
    }
}

/// Words that end the part of a unit that names what is counted: in
/// "lines per minute" the count is of "lines", in "% of usual" of "%".
const COUNTED_ENDS_AT: &[&str] = &[" per ", " of ", " in ", " to ", " outside ", " written ", " ("];

/// Is `unit` said after a number? It is when the word that names what is
/// counted is a word for many ("seconds", "lines", "ms") or a symbol
/// ("dBm", "KiB", "MB", "%", "°C", "kbit/s"; a word in capitals alone is
/// taken as a symbol). One thing ("priority", "UDP port", "VLAN id") is the
/// name of the number itself, said before its range.
fn said_after_a_number(unit: &str) -> bool {
    let counted = COUNTED_ENDS_AT.iter().filter_map(|end| unit.find(end)).min().map_or(unit, |at| &unit[..at]);
    let word = counted.rsplit(' ').next().unwrap_or(counted);
    let many = word.ends_with('s') && !word.ends_with("ss");
    let symbol = word.chars().any(|c| !c.is_ascii_lowercase());
    many || symbol
}

/// "a" or "an" before a unit's name, by how its first word sounds: "an
/// address", "a UDP port", "an SNMP port" (capitals are read letter by
/// letter).
fn article(unit: &str) -> &'static str {
    let first = unit.split(' ').next().unwrap_or(unit);
    let spelled = first.len() > 1 && first.chars().all(|c| c.is_ascii_uppercase());
    let vowel_sound = match first.chars().next() {
        Some(letter) if spelled => "AEFHILMNORSX".contains(letter),
        Some(letter) => "aeioAEIO".contains(letter),
        None => false,
    };
    if vowel_sound {
        "an"
    } else {
        "a"
    }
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
            problem: None,
            beside: None,
            asks_current: false,
            autofocus: false,
            empty_keeps: false,
            needed_with: None,
            in_guide: true,
            columns: Vec::new(),
            column_choices: Vec::new(),
        }
    }

    /// Draw this list as rows, one input per word, named in order:
    /// `.rows(&["name", "hardware address", "always or days", "time span"])`.
    /// The last word takes the rest of a line.
    pub fn rows(mut self, columns: &[&str]) -> Field {
        self.columns = columns.iter().map(|c| c.to_string()).collect();
        self
    }

    /// A column of the rows that takes one of these words, drawn as a
    /// choice: `.column_choices(1, &["tcp", "udp", "both"])`.
    pub fn column_choices(mut self, column: usize, words: &[&str]) -> Field {
        self.column_choices.push((column, words.iter().map(|w| w.to_string()).collect()));
        self
    }

    /// A secret that asks for the password already in use, not a new one.
    pub fn current_password(mut self) -> Field {
        self.asks_current = true;
        self
    }

    /// The page opens with the focus in this field (at most one a page).
    pub fn autofocus(mut self) -> Field {
        self.autofocus = true;
        self
    }

    /// Left empty, this field keeps what the machine has: emptying it is
    /// not shown as a change.
    pub fn empty_keeps(mut self) -> Field {
        self.empty_keeps = true;
        self
    }

    /// This field must be filled once the list `list` has a line.
    pub fn needed_with(mut self, list: &str) -> Field {
        self.needed_with = Some(list.to_string());
        self
    }

    /// A field on a page with no guide chapter (no "More in the guide").
    pub fn without_guide(mut self) -> Field {
        self.in_guide = false;
        self
    }

    /// Move this field under "Advanced details".
    pub fn advanced(mut self) -> Field {
        self.level = Level::Advanced;
        self
    }

    pub fn is_secret(&self) -> bool {
        matches!(self.kind, FieldKind::Secret { .. })
    }

    /// Check the shape of a typed value and return it tidied up (line ends
    /// become "\n"). Only one spelling is accepted for each kind: a toggle
    /// is `on` or `off`, a number is digits with an optional `-`. Meaning is
    /// the job's to check; shape is checked here.
    pub fn accept(&self, typed: &str) -> Result<String, Problem> {
        let problem = |says: String| Problem::about(&self.key, says);
        // The form reader puts U+FFFD where the bytes sent were not UTF-8.
        if typed.contains(char::REPLACEMENT_CHARACTER) {
            return Err(problem(format!("{} holds bytes that are not readable text (not UTF-8).", self.label)));
        }
        if let Some(hidden) = typed.chars().find(|c| is_invisible(*c)) {
            return Err(problem(format!(
                "{} holds an invisible character (U+{:04X}) that hides or reorders text. Type it again without it.",
                self.label,
                u32::from(hidden)
            )));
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
            FieldKind::Number { min, max, unit } => {
                let digits = typed.strip_prefix('-').unwrap_or(typed);
                let plain = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit());
                match typed.parse::<i64>() {
                    Ok(n) if plain && n >= *min && n <= *max => Ok(n.to_string()),
                    _ => Err(problem(format!("{} must be {}.", self.label, number_words(*min, *max, unit)))),
                }
            }
            FieldKind::Choice { options } => match options.iter().find(|o| o.value == typed) {
                Some(option) => Ok(option.value.clone()),
                None => {
                    let allowed: Vec<&str> = options.iter().map(|o| o.value.as_str()).collect();
                    Err(problem(format!("{} must be one of: {}.", self.label, allowed.join(", "))))
                }
            },
            FieldKind::Toggle => match typed {
                "on" | "off" => Ok(typed.to_string()),
                _ => Err(problem(format!("{} must be on or off.", self.label))),
            },
            FieldKind::Lines { max_lines, .. } => {
                let most_lines = format!("{} can have at most {max_lines} lines, each at most {LONGEST_LIST_LINE} bytes long.", self.label);
                // Blank lines are dropped below, so the whole value is bounded
                // here too, by the same two numbers.
                if typed.len() > max_lines.saturating_mul(LONGEST_LIST_LINE + 1) {
                    return Err(problem(most_lines));
                }
                let lines: Vec<&str> = typed.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
                if lines.len() > *max_lines {
                    return Err(problem(most_lines));
                }
                if let Some(number) = lines.iter().position(|l| l.len() > LONGEST_LIST_LINE) {
                    return Err(problem(format!("Line {} of {} is longer than {LONGEST_LIST_LINE} bytes.", number + 1, self.label)));
                }
                if lines.iter().any(|l| l.chars().any(char::is_control)) {
                    return Err(problem(format!("{} cannot contain control characters.", self.label)));
                }
                Ok(lines.join("\n"))
            }
        }
    }
}

/// Settings the owner wants to change, as `key = value`, each one already
/// checked against its field (known key, right shape, bounded length).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Changes {
    values: BTreeMap<String, String>,
}

impl Changes {
    /// Check typed pairs against the fields. Unknown keys and badly shaped
    /// values are problems. When a key comes twice the last one wins (that is
    /// how an HTML checkbox says "on" after its hidden "off"), except a list
    /// given two different ways, which is a problem. An empty secret means
    /// "keep the current one" and is left out.
    pub fn check(typed: &[(String, String)], fields: &[Field]) -> Result<Changes, Vec<Problem>> {
        let mut values = BTreeMap::new();
        let mut problems = Vec::new();
        for (key, value) in typed {
            let Some(field) = fields.iter().find(|f| &f.key == key) else {
                problems.push(Problem::general(format!("There is no setting called \"{}\" here.", shown(key, ECHO_MOST))));
                continue;
            };
            if field.is_secret() && value.is_empty() {
                values.remove(key);
                continue;
            }
            match field.accept(value) {
                // A list given twice, two different ways (its rows and its
                // typed lines), is not settled by whichever came last (BB-L8).
                Ok(tidy) if matches!(field.kind, FieldKind::Lines { .. }) && values.get(key).is_some_and(|first| *first != tidy) => {
                    problems.push(Problem::about(
                        key,
                        format!("{} was changed two ways at once, in its rows and in its typed lines. Change it one way.", field.label),
                    ));
                }
                Ok(tidy) => {
                    values.insert(key.clone(), tidy);
                }
                Err(problem) => problems.push(problem),
            }
        }
        if problems.is_empty() {
            Ok(Changes { values })
        } else {
            Err(problems)
        }
    }

    /// The new value for a setting, if the owner gave one.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    /// A list setting (one entry per line), each line read with `read`:
    /// `None` when the owner did not change it, else every entry, or the
    /// problems, each reason once with every line it is about ("Line 2:
    /// ...", "Lines 1 and 3: ...", K-37). Blank lines were already dropped
    /// by the field, so the numbers count the lines the owner sees.
    pub fn lines<T>(&self, key: &str, read: impl Fn(&str) -> Result<T, String>) -> Option<Result<Vec<T>, Vec<Problem>>> {
        self.read_lines(key, ("Line", "Lines"), &[], |line| read(line).map_err(|why| (None, why)))
    }

    /// A list drawn as rows (`Field::rows`), read like [`Changes::lines`],
    /// but a reader may name the column (counted from 0) it could not read,
    /// and a problem says the row and the column by the words its inputs
    /// are labelled with: "Row 1, device address: ..." (UI-16).
    pub fn rows<T>(
        &self,
        key: &str,
        columns: &[&str],
        read: impl Fn(&str) -> Result<T, (Option<usize>, String)>,
    ) -> Option<Result<Vec<T>, Vec<Problem>>> {
        self.read_lines(key, ("Row", "Rows"), columns, read)
    }

    fn read_lines<T>(
        &self,
        key: &str,
        named: (&str, &str),
        columns: &[&str],
        read: impl Fn(&str) -> Result<T, (Option<usize>, String)>,
    ) -> Option<Result<Vec<T>, Vec<Problem>>> {
        let text = self.get(key)?;
        let mut entries = Vec::new();
        // Each reason once, with every line it is about (K-37).
        let mut reasons: Vec<(Option<usize>, String, Vec<usize>)> = Vec::new();
        for (number, line) in text.lines().enumerate() {
            match read(line) {
                Ok(entry) => entries.push(entry),
                Err((column, why)) => match reasons.iter_mut().find(|(at, said, _)| *at == column && *said == why) {
                    Some((_, _, numbers)) => numbers.push(number + 1),
                    None => reasons.push((column, why, vec![number + 1])),
                },
            }
        }
        if reasons.is_empty() {
            return Some(Ok(entries));
        }
        let said = |(column, why, numbers): (Option<usize>, String, Vec<usize>)| {
            let place = match column.and_then(|c| columns.get(c)) {
                Some(column) => format!("{}, {column}", line_words(named, &numbers)),
                None => line_words(named, &numbers),
            };
            Problem::about(key, format!("{place}: {why}"))
        };
        Some(Err(reasons.into_iter().map(said).collect()))
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

/// "Line 2", or "Lines 1, 3 and 4" (or "Row", "Rows"): the lines a
/// problem is about.
fn line_words((one_word, many_word): (&str, &str), numbers: &[usize]) -> String {
    match numbers {
        [one] => format!("{one_word} {one}"),
        [first @ .., last] => {
            let first: Vec<String> = first.iter().map(usize::to_string).collect();
            format!("{many_word} {} and {last}", first.join(", "))
        }
        [] => String::new(),
    }
}

/// Changes may hold a new password, so `{:?}` shows only the keys.
impl fmt::Debug for Changes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.values.keys()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(kind: FieldKind) -> Field {
        Field::new("k", "Thing", "thing", "", kind, "")
    }

    /// BB-L1: an invisible character that hides or reorders text is
    /// refused with a sentence that names it, the same for a page and an
    /// agent, never stripped and written without a word.
    #[test]
    fn an_invisible_character_is_refused_by_name() {
        let text = field(FieldKind::Text { max_len: 32 });
        let refused = text.accept("abc\u{202E}").err().map(|p| p.says);
        assert_eq!(
            refused.as_deref(),
            Some("Thing holds an invisible character (U+202E) that hides or reorders text. Type it again without it.")
        );
        assert!(text.accept("a\u{200B}b").is_err() && text.accept("\u{FEFF}abc").is_err());
        let lines = field(FieldKind::Lines { example: String::new(), max_lines: 3 });
        assert!(lines.accept("ok\nab\u{2066}c").is_err_and(|p| p.says.contains("U+2066")));
        assert!(text.accept("Café ☕ 家").is_ok(), "letters of every language are welcome");
        assert!(is_invisible('\u{202E}') && !is_invisible('é'));
    }

    /// BB-L8: a list given two different ways in one change (its rows and
    /// its typed lines, both changed) is refused, not settled silently by
    /// whichever came last.
    #[test]
    fn a_list_given_two_ways_is_refused() {
        let fields = [field(FieldKind::Lines { example: String::new(), max_lines: 9 })];
        let two = [("k".to_string(), "a\nb".to_string()), ("k".to_string(), "a\nc".to_string())];
        let says: Vec<String> = Changes::check(&two, &fields).err().unwrap_or_default().into_iter().map(|p| p.says).collect();
        assert_eq!(says, ["Thing was changed two ways at once, in its rows and in its typed lines. Change it one way."]);
        let same = [("k".to_string(), "a\nb".to_string()), ("k".to_string(), "a\r\nb\n".to_string())];
        assert!(Changes::check(&same, &fields).is_ok(), "the same lines twice are one change");
    }

    /// UI-16: a list drawn as rows names the row and the column a problem
    /// is about, in the words its inputs are labelled with.
    #[test]
    fn a_row_problem_names_its_row_and_column() {
        let fields = [field(FieldKind::Lines { example: String::new(), max_lines: 9 })];
        let typed = [("k".to_string(), "game tcp 1.2.3.999\nok\nweb tcp 9.9.9.999\nx".to_string())];
        let Ok(changes) = Changes::check(&typed, &fields) else { panic!("the lines are taken") };
        let read = |line: &str| match line.split_whitespace().count() {
            1 if line == "ok" => Ok(()),
            3 => Err((Some(2), "that is not an address.".to_string())),
            _ => Err((None, "write a name, a protocol and an address.".to_string())),
        };
        let Some(Err(problems)) = changes.rows("k", &["name", "protocol", "address"], read) else { panic!("rows do not read") };
        let says: Vec<_> = problems.iter().map(|p| p.says.as_str()).collect();
        assert_eq!(says, ["Rows 1 and 3, address: that is not an address.", "Row 4: write a name, a protocol and an address."]);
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
        assert_eq!(f.accept("7").ok().as_deref(), Some("7"));
        assert!(f.accept("11").is_err_and(|p| p.says.contains("from 1 to 10 seconds")));
        for odd in ["7.5", " 7 ", "+7", "07x", ""] {
            assert!(f.accept(odd).is_err(), "{odd:?} has one spelling only");
        }
    }

    #[test]
    fn a_range_reads_as_a_person_says_it() {
        assert_eq!(number_words(1, 60, "seconds"), "a whole number from 1 to 60 seconds");
        assert_eq!(number_words(1, 32765, "priority"), "a priority from 1 to 32765");
        assert_eq!(range_words(0, 65535, "UDP port"), "a UDP port from 0 to 65535");
        assert_eq!(range_words(1, 9, "address"), "an address from 1 to 9");
        assert_eq!(range_words(1, 9, "SNMP port"), "an SNMP port from 1 to 9");
        assert_eq!(range_words(1, 9, "% of usual"), "from 1 to 9 % of usual");
        assert_eq!(number_words(1, 9, ""), "a whole number from 1 to 9");
    }

    #[test]
    fn a_choice_must_be_one_offered() {
        let f = field(FieldKind::Choice { options: vec![Choice::new("20", "20 MHz"), Choice::new("40", "40 MHz")] });
        assert!(f.accept("40").is_ok());
        assert!(f.accept("80").is_err());
    }

    #[test]
    fn a_toggle_is_on_or_off_and_nothing_else() {
        let f = field(FieldKind::Toggle);
        assert_eq!(f.accept("on").ok().as_deref(), Some("on"));
        assert_eq!(f.accept("off").ok().as_deref(), Some("off"));
        for odd in ["true", "yes", "1", "", "maybe"] {
            assert!(f.accept(odd).is_err(), "{odd:?}");
        }
    }

    #[test]
    fn bytes_that_were_not_utf8_are_refused() {
        assert!(field(FieldKind::Text { max_len: 30 }).accept("\u{fffd}\u{fffd}abc").is_err_and(|p| p.says.contains("not UTF-8")));
    }

    /// Black-box M2: a hidden 16 KiB cap on every value cut a list long
    /// before the line count its field states (900 local names of 4096).
    #[test]
    fn a_list_takes_every_line_its_field_states() {
        let f = field(FieldKind::Lines { example: String::new(), max_lines: 4096 });
        let names: Vec<String> = (0..4096).map(|n| format!("printer-{n} 10.77.{}.{}", n / 256, n % 256)).collect();
        assert!(f.accept(&names.join("\n")).is_ok(), "4096 short lines are what the field states");
    }

    #[test]
    fn a_list_line_over_its_limit_is_refused_by_a_sentence_that_names_the_limit() {
        let f = field(FieldKind::Lines { example: String::new(), max_lines: 4 });
        let long = format!("a\n{}", "x".repeat(LONGEST_LIST_LINE + 1));
        let said = f.accept(&long).err().map(|p| p.says).unwrap_or_default();
        assert!(said.contains("Line 2") && said.contains(&LONGEST_LIST_LINE.to_string()), "{said}");
        assert!(f.accept(&"x".repeat(LONGEST_LIST_LINE)).is_ok(), "a line of exactly the limit is taken");
        let blanks = "\n".repeat(4 * (LONGEST_LIST_LINE + 1) + 1);
        assert!(f.accept(&blanks).is_err_and(|p| p.says.contains("at most 4 lines")), "the whole value is bounded too");
    }

    /// K-37: the same problem on several lines is said once, naming them.
    #[test]
    fn one_problem_on_many_lines_is_said_once() {
        let fields = [field(FieldKind::Lines { example: String::new(), max_lines: 9 })];
        let typed = [("k".to_string(), "bad\nok\nbad\nbad\nworse".to_string())];
        let Ok(changes) = Changes::check(&typed, &fields) else { panic!("the lines are taken") };
        let read = |line: &str| if line == "ok" { Ok(()) } else { Err(format!("{line} is not a door.")) };
        let Some(Err(problems)) = changes.lines("k", read) else { panic!("two lines do not read") };
        let says: Vec<_> = problems.iter().map(|p| p.says.as_str()).collect();
        assert_eq!(says, ["Lines 1, 3 and 4: bad is not a door.", "Line 5: worse is not a door."]);
    }

    #[test]
    fn lines_drop_blanks_and_respect_the_limit() {
        let f = field(FieldKind::Lines { example: String::new(), max_lines: 2 });
        assert_eq!(f.accept("a\r\n\n  b  \n").ok().as_deref(), Some("a\nb"));
        assert!(f.accept("a\nb\nc").is_err());
    }
}
