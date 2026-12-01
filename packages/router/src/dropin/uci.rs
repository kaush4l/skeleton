//! Reads OpenWrt's settings as text: what `uci export` prints, which is
//! the same words as the files in `/etc/config` (one file's text, or
//! several one after another, works too).
//!
//! The words, as OpenWrt's own reader (`uci`, `file.c`) takes them, read
//! for the facts only:
//!
//! - `package <name>` starts a file's settings (`network`, `wireless`).
//! - `config <kind> [<name>]` starts a section (`config interface 'lan'`);
//!   a section without a name is called `@<kind>[<n>]`, its place among
//!   the sections of that kind in its file, counted from 0.
//! - `option <name> <value>` sets one value; `list <name> <value>` adds one
//!   value to a list.
//! - A value is bare, in `'single'` quotes (taken as written) or in
//!   `"double"` quotes (where `\` keeps the next character); `#` outside
//!   quotes starts a comment.
//!
//! What this reader does not take is said, never guessed: a quote left
//! open at the end of a line (OpenWrt lets a value run over lines), and
//! `;` between two statements on one line. Such a line is skipped, with a
//! note naming the line's number.

use std::collections::BTreeMap;

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// One `config` section.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Section {
    /// The file it is in (`network`), from the `package` line or, without
    /// one, from its kind ([`package_of`]).
    pub package: String,
    /// `interface`, `wifi-iface`, `redirect`.
    pub kind: String,
    /// `lan`, or `@wifi-iface[0]` for a section without a name.
    pub id: String,
    /// Whether the section was given a name (`config interface 'lan'`).
    pub named: bool,
    options: Vec<(String, Vec<String>)>,
}

impl Section {
    /// The value of `option`; for a list, its first value.
    pub fn get(&self, option: &str) -> Option<&str> {
        self.list(option).first().map(String::as_str)
    }

    /// Every value of `option` (one for an `option`, more for a `list`).
    pub fn list(&self, option: &str) -> &[String] {
        self.options.iter().find(|(name, _)| name == option).map_or(&[], |(_, values)| values.as_slice())
    }

    /// The options set, in the order written.
    pub fn options(&self) -> impl Iterator<Item = &str> {
        self.options.iter().map(|(name, _)| name.as_str())
    }

    /// How one option is called in notes: `network.lan.ipaddr`.
    pub fn name_of(&self, option: &str) -> String {
        format!("{}.{}.{option}", self.package, self.id)
    }
}

/// Everything read from the text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Uci {
    pub sections: Vec<Section>,
    /// Lines that could not be read, and why.
    pub notes: Vec<String>,
}

impl Uci {
    /// The sections of one kind, in order.
    pub fn of_kind<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Section> {
        self.sections.iter().filter(move |s| s.kind == kind)
    }

    /// The section called `id` of `kind` (`interface`, `lan`).
    pub fn named(&self, kind: &str, id: &str) -> Option<&Section> {
        self.sections.iter().find(|s| s.kind == kind && s.id == id)
    }
}

/// The file a kind of section lives in, for text pasted without its
/// `package` line.
fn package_of(kind: &str) -> &'static str {
    match kind {
        "system" | "timeserver" => "system",
        "interface" | "device" | "route" | "globals" | "switch" | "switch_vlan" => "network",
        "dnsmasq" | "dhcp" | "host" | "domain" | "odhcpd" => "dhcp",
        "wifi-device" | "wifi-iface" => "wireless",
        "defaults" | "zone" | "forwarding" | "rule" | "redirect" | "include" => "firewall",
        _ => "unknown",
    }
}

/// Read the text. Never fails: what cannot be read is a note.
pub fn parse(text: &str) -> Uci {
    let mut uci = Uci::default();
    let mut package: Option<String> = None;
    let mut counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    for (index, line) in text.lines().enumerate() {
        let words = match words(line) {
            Ok(words) => words,
            Err(why) => {
                uci.notes.push(format!("Line {} was not read: {why}.", index + 1));
                continue;
            }
        };
        match words.as_slice() {
            [] => {}
            [keyword, name] if keyword == "package" => package = Some(name.clone()),
            [keyword, kind, rest @ ..] if keyword == "config" && rest.len() <= 1 => {
                let file = package.clone().unwrap_or_else(|| package_of(kind).to_string());
                let place = counts.entry((file.clone(), kind.clone())).or_default();
                let id = rest.first().cloned().unwrap_or_else(|| format!("@{kind}[{place}]"));
                *place += 1;
                uci.sections.push(Section { package: file, kind: kind.clone(), id, named: !rest.is_empty(), options: Vec::new() });
            }
            [keyword, name, value] if keyword == "option" || keyword == "list" => match uci.sections.last_mut() {
                Some(section) => set(section, name, value, keyword == "list"),
                None => uci.notes.push(format!("Line {} was not read: an {keyword} before any config section.", index + 1)),
            },
            _ => uci.notes.push(format!("Line {} was not read: it is not package, config, option or list as uci writes them.", index + 1)),
        }
    }
    uci
}

fn set(section: &mut Section, name: &str, value: &str, list: bool) {
    match section.options.iter_mut().find(|(n, _)| n == name) {
        Some((_, values)) if list => values.push(value.to_string()),
        Some((_, values)) => *values = vec![value.to_string()],
        None => section.options.push((name.to_string(), vec![value.to_string()])),
    }
}

/// One line's words, quotes taken off.
fn words(line: &str) -> Result<Vec<String>, &'static str> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '#' => break,
            ';' => return Err("two statements on one line (;)"),
            c if c.is_whitespace() => words.extend(word.take()),
            '\'' | '"' => {
                let quoted = quoted(&mut chars, c).ok_or("a quoted value runs over more than one line")?;
                word.get_or_insert_with(String::new).push_str(&quoted);
            }
            c => word.get_or_insert_with(String::new).push(c),
        }
    }
    words.extend(word);
    Ok(words)
}

/// The rest of a value quoted with `quote`, up to its closing quote;
/// `None` when the line ends first. Inside double quotes `\` keeps the next
/// character; inside single quotes every character is taken as written.
fn quoted(chars: &mut std::str::Chars<'_>, quote: char) -> Option<String> {
    let mut value = String::new();
    while let Some(c) = chars.next() {
        match c {
            c if c == quote => return Some(value),
            '\\' if quote == '"' => value.extend(chars.next()),
            c => value.push(c),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_options_and_lists_are_read_with_their_quotes_taken_off() {
        let uci = parse(
            "package network\n\nconfig interface 'lan'\n\toption proto 'static'\n\tlist ipaddr '192.168.1.1/24' # the router\n\
             \tlist ipaddr \"10.0.0.1/8\"\n\noption orphan 1\nconfig rule\n\toption name \"a \\\"b\\\"\"\nconfig rule\n",
        );
        let lan = uci.named("interface", "lan");
        assert_eq!(lan.and_then(|s| s.get("proto")), Some("static"));
        assert_eq!(lan.map(|s| s.list("ipaddr").to_vec()), Some(vec!["192.168.1.1/24".to_string(), "10.0.0.1/8".to_string()]));
        assert_eq!(lan.map(|s| s.name_of("proto")).as_deref(), Some("network.lan.proto"));
        let rules: Vec<&str> = uci.of_kind("rule").map(|s| s.id.as_str()).collect();
        assert_eq!(rules, ["@rule[0]", "@rule[1]"], "a section without a name is counted by kind");
        assert_eq!(uci.of_kind("rule").next().and_then(|s| s.get("name")), Some("a \"b\""));
        assert!(uci.notes.is_empty(), "{:?}", uci.notes);
    }

    #[test]
    fn a_file_without_its_package_line_is_placed_by_its_kind_and_odd_lines_are_noted() {
        let uci = parse("config wifi-iface\n\toption ssid 'Home\nconfig host\n\toption name x; option ip y\nhello\n");
        assert_eq!(uci.sections.iter().map(|s| s.package.as_str()).collect::<Vec<_>>(), ["wireless", "dhcp"]);
        assert_eq!(uci.notes.len(), 3, "{:?}", uci.notes);
        assert!(uci.notes[0].starts_with("Line 2 was not read: a quoted value runs over"));
        assert!(uci.notes[1].contains("(;)") && uci.notes[2].starts_with("Line 5"));
    }
}
