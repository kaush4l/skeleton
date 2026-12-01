//! DD-WRT keeps every setting as a pair: a name and a value, like
//! `lan_ipaddr=192.168.1.1`. The pairs live in a small memory called
//! **nvram** (non-volatile RAM: flash that keeps them across restarts).
//! This file reads those pairs from the two forms a DD-WRT owner can take
//! off their router:
//!
//! - **the text form**: what `nvram show` prints in DD-WRT's command shell
//!   (Administration › Commands, or SSH). One `name=value` per line, in no
//!   order, with a line `size: N bytes (M left)` somewhere in it. A value
//!   that holds line breaks (a startup script, a certificate) goes on over
//!   the next lines with no name in front, so the text form cannot always
//!   tell where one value ends: [`Nvram::from_text`] keeps every line that
//!   does not start with a name as part of the value before it, and a name
//!   that comes twice with two different values is not trusted at all.
//! - **the backup file**: Administration › Backup › Backup saves
//!   `nvrambak.bin`. Its layout ([`Nvram::from_backup`]): the six letters
//!   `DD-WRT`, a count of pairs in two bytes (low byte first), then each
//!   pair as one byte giving the name's length, the name, two bytes (low
//!   byte first) giving the value's length, and the value.
//!
//! Where the format knowledge comes from: public descriptions only (a forum
//! post with a small decoder, an MIT-licensed converter, a format note and
//! a gist; every link is in `docs/dropin/dd-wrt.md`, "The settings file").
//! This reader was written from those descriptions; no DD-WRT code was
//! copied or read for it.
//!
//! Nothing here decides what a pair means: that is [`super::dd_wrt`]. A
//! value may be a password, so [`Nvram`]'s `{:?}` shows only how many pairs
//! it holds, never a value.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// The six letters a DD-WRT backup file starts with.
pub const MAGIC: &[u8] = b"DD-WRT";

/// The most bytes read from either form. A full DD-WRT nvram is 32 or 64
/// KiB on most routers; 1 MiB leaves room for any build and bounds memory.
pub const LARGEST_INPUT: usize = 1024 * 1024;

/// The most pairs read. A DD-WRT router holds about one to three thousand.
pub const MOST_PAIRS: usize = 16_384;

/// The longest name the text form takes as a name. DD-WRT's names are short
/// (`wlan0.1_security_mode` is 21); a longer "name" is part of a value.
pub const LONGEST_NAME: usize = 64;

/// The most notes kept about lines that could not be read, so a broken file
/// cannot make an endless page.
const MOST_NOTES: usize = 20;

/// Which form the pairs were read from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    /// `nvram show` text.
    #[default]
    Text,
    /// `nvrambak.bin`.
    Backup,
}

/// DD-WRT's settings: every pair read, the names that came twice with
/// different values (not trusted), and notes on what could not be read.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Nvram {
    values: BTreeMap<String, String>,
    twice: BTreeSet<String>,
    notes: Vec<String>,
    form: Form,
}

/// Values may be passwords: show only the count.
impl fmt::Debug for Nvram {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Nvram({:?}, {} pairs, {} twice)", self.form, self.values.len(), self.twice.len())
    }
}

impl Nvram {
    /// Read either form: a file that starts with `DD-WRT` is a backup file,
    /// anything else must be text.
    pub fn read(bytes: &[u8]) -> Result<Nvram, String> {
        if bytes.len() > LARGEST_INPUT {
            return Err(format!("That is {} bytes; a DD-WRT settings file is at most {LARGEST_INPUT}.", bytes.len()));
        }
        if bytes.starts_with(MAGIC) {
            return Nvram::from_backup(bytes);
        }
        let text = std::str::from_utf8(bytes)
            .map_err(|_| "That is neither a DD-WRT backup file (it would start with DD-WRT) nor text from nvram show.".to_string())?;
        Nvram::from_text(text)
    }

    /// Read `nvram show` text: one `name=value` per line. The `size:` line
    /// is skipped; a line that does not start with a name goes on the value
    /// before it (a value with line breaks).
    pub fn from_text(text: &str) -> Result<Nvram, String> {
        if text.len() > LARGEST_INPUT {
            return Err(format!("That is {} bytes; a DD-WRT settings text is at most {LARGEST_INPUT}.", text.len()));
        }
        let mut nvram = Nvram { form: Form::Text, ..Nvram::default() };
        // The pair being read: its name and its value so far.
        let mut open: Option<(String, String)> = None;
        for (number, line) in text.lines().enumerate() {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if is_size_line(line) {
                continue;
            }
            match line.split_once('=').filter(|(name, _)| is_name(name)) {
                Some((name, value)) => {
                    if let Some((name, value)) = open.take() {
                        nvram.keep(name, value)?;
                    }
                    open = Some((name.to_string(), value.to_string()));
                }
                None => match open.as_mut() {
                    Some((_, value)) => {
                        value.push('\n');
                        value.push_str(line);
                    }
                    None if line.trim().is_empty() => {}
                    None => nvram.note(format!("Line {} is not name=value and comes before any setting; it was not read.", number + 1)),
                },
            }
        }
        if let Some((name, value)) = open.take() {
            nvram.keep(name, value)?;
        }
        if nvram.values.is_empty() {
            return Err("No name=value line was found. Paste what nvram show prints, or choose the backup file (nvrambak.bin).".into());
        }
        Ok(nvram)
    }

    /// Read a backup file (`nvrambak.bin`), layout in the file header.
    ///
    /// Pairs are read until the end of the file and counted against the
    /// count in the header; a difference is a note, not a refusal (some
    /// readers trust the count, some the end of the file). Zero bytes after
    /// the last pair are padding. A value that is not text (UTF-8) is left
    /// out with a note: no setting the importer reads is binary.
    pub fn from_backup(bytes: &[u8]) -> Result<Nvram, String> {
        if bytes.len() > LARGEST_INPUT {
            return Err(format!("That is {} bytes; a DD-WRT backup file is at most {LARGEST_INPUT}.", bytes.len()));
        }
        let body = bytes.strip_prefix(MAGIC).ok_or("This is not a DD-WRT backup file: it does not start with DD-WRT.")?;
        let (count, mut rest) = take_u16(body).ok_or("The backup file ends before its count of settings.")?;
        let mut nvram = Nvram { form: Form::Backup, ..Nvram::default() };
        let mut read = 0usize;
        while !rest.is_empty() {
            if rest.iter().all(|b| *b == 0) {
                break;
            }
            let at = read + 1;
            let (&name_length, after) = rest.split_first().ok_or("The backup file ends inside a setting.")?;
            if name_length == 0 {
                return Err(format!("Setting {at} in the backup file has an empty name; the file is damaged."));
            }
            let (name, after) =
                split(after, usize::from(name_length)).ok_or(format!("The backup file ends inside setting {at}'s name."))?;
            let (value_length, after) = take_u16(after).ok_or(format!("The backup file ends before setting {at}'s value length."))?;
            let (value, after) =
                split(after, usize::from(value_length)).ok_or(format!("The backup file ends inside setting {at}'s value."))?;
            rest = after;
            read += 1;
            if read > MOST_PAIRS {
                return Err(format!("The backup file holds more than {MOST_PAIRS} settings; that is not a DD-WRT router's."));
            }
            let name = match std::str::from_utf8(name) {
                Ok(name) if name.chars().all(|c| c.is_ascii_graphic()) => name.to_string(),
                _ => {
                    nvram.note(format!("Setting {at}'s name is not plain text; it was not read."));
                    continue;
                }
            };
            match String::from_utf8(value.to_vec()) {
                Ok(value) => nvram.keep(name, value)?,
                Err(_) => nvram.note(format!("{name}: its value is not text; it was not read.")),
            }
        }
        if read != usize::from(count) {
            nvram.note(format!("The backup file's header says {count} settings; the file holds {read}. All {read} were read."));
        }
        Ok(nvram)
    }

    /// The value of `name`, if it was read once (or twice the same). A name
    /// read twice with different values gives `None`: see
    /// [`Nvram::is_twice`].
    pub fn get(&self, name: &str) -> Option<&str> {
        if self.twice.contains(name) {
            return None;
        }
        self.values.get(name).map(String::as_str)
    }

    /// Was `name` read twice, with different values? (Then it is not used:
    /// the text form cannot tell which line is the setting.)
    pub fn is_twice(&self, name: &str) -> bool {
        self.twice.contains(name)
    }

    /// Every name read, in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.values.keys().map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// What could not be read, in plain sentences (never a value).
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    pub fn form(&self) -> Form {
        self.form
    }

    /// Pairs from a list, for tests and for callers that already split them.
    pub fn from_pairs(pairs: &[(&str, &str)]) -> Nvram {
        let mut nvram = Nvram::default();
        for (name, value) in pairs {
            let _ = nvram.keep((*name).to_string(), (*value).to_string());
        }
        nvram
    }

    fn keep(&mut self, name: String, value: String) -> Result<(), String> {
        match self.values.get(&name) {
            Some(before) if *before != value => {
                self.twice.insert(name);
            }
            Some(_) => {}
            None => {
                if self.values.len() >= MOST_PAIRS {
                    return Err(format!("More than {MOST_PAIRS} settings; that is not a DD-WRT router's."));
                }
                self.values.insert(name, value);
            }
        }
        Ok(())
    }

    fn note(&mut self, says: String) {
        if self.notes.len() < MOST_NOTES {
            self.notes.push(says);
        } else if self.notes.len() == MOST_NOTES {
            self.notes.push("More lines could not be read; only the first ones are listed.".into());
        }
    }
}

/// `size: 32775 bytes (-7 left)`: `nvram show`'s last word, which can land
/// anywhere in the text (it is printed on the error stream).
fn is_size_line(line: &str) -> bool {
    line.starts_with("size: ") && line.contains(" bytes (") && line.ends_with(" left)")
}

/// A DD-WRT setting's name, as the text form shows it: letters, digits and
/// `_ . : /` (`wlan0.1_ssid`, `pci/1/1/ccode`, `0:ccode`), starting with a
/// letter, a digit or `_`. A `-` or a space means the line is part of a
/// value (a dnsmasq option, a shell line).
fn is_name(name: &str) -> bool {
    (1..=LONGEST_NAME).contains(&name.len())
        && name.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "_.:/".contains(c))
}

/// Two bytes, low byte first, and what follows them.
fn take_u16(bytes: &[u8]) -> Option<(u16, &[u8])> {
    let (two, rest) = split(bytes, 2)?;
    Some((u16::from_le_bytes([two[0], two[1]]), rest))
}

/// The first `length` bytes and the rest, or `None` when there are fewer.
fn split(bytes: &[u8], length: usize) -> Option<(&[u8], &[u8])> {
    (bytes.len() >= length).then(|| bytes.split_at(length))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A backup file made here, byte by byte, from the layout in the file
    /// header (no real backup: every value is made up).
    fn backup(pairs: &[(&str, &[u8])], count: u16) -> Vec<u8> {
        let mut file = MAGIC.to_vec();
        file.extend_from_slice(&count.to_le_bytes());
        for (name, value) in pairs {
            file.push(u8::try_from(name.len()).unwrap_or(u8::MAX));
            file.extend_from_slice(name.as_bytes());
            file.extend_from_slice(&u16::try_from(value.len()).unwrap_or(u16::MAX).to_le_bytes());
            file.extend_from_slice(value);
        }
        file
    }

    #[test]
    fn the_text_form_is_one_name_and_value_per_line_and_the_size_line_is_skipped() {
        let text = "lan_ipaddr=192.168.1.1\r\nsize: 32775 bytes (-7 left)\nwan_proto=dhcp\nempty=\n";
        let nvram = Nvram::from_text(text).unwrap_or_default();
        assert_eq!(nvram.get("lan_ipaddr"), Some("192.168.1.1"), "a carriage return is not part of the value");
        assert_eq!(nvram.get("wan_proto"), Some("dhcp"));
        assert_eq!(nvram.get("empty"), Some(""));
        assert_eq!(nvram.len(), 3);
        assert_eq!(nvram.form(), Form::Text);
    }

    #[test]
    fn a_value_with_line_breaks_keeps_its_lines_and_a_dash_or_space_never_starts_a_name() {
        let text = "rc_startup=#!/bin/sh\nexport PATH=/bin\ndnsmasq_options=dhcp-option=6,10.0.0.1\nlocal-ttl=60\nwan_proto=static";
        let nvram = Nvram::from_text(text).unwrap_or_default();
        assert_eq!(nvram.get("dnsmasq_options"), Some("dhcp-option=6,10.0.0.1\nlocal-ttl=60"));
        assert_eq!(nvram.get("rc_startup"), Some("#!/bin/sh\nexport PATH=/bin"), "export PATH has a space before =");
        assert_eq!(nvram.get("wan_proto"), Some("static"));
    }

    #[test]
    fn a_name_read_twice_with_two_values_is_not_trusted() {
        let nvram = Nvram::from_text("wan_proto=dhcp\nrc_startup=x\nwan_proto=static\nlan_stp=0\nlan_stp=0").unwrap_or_default();
        assert_eq!(nvram.get("wan_proto"), None);
        assert!(nvram.is_twice("wan_proto"));
        assert_eq!(nvram.get("lan_stp"), Some("0"), "the same value twice is fine");
    }

    #[test]
    fn text_with_no_pair_or_not_text_at_all_is_refused_plainly() {
        assert!(Nvram::from_text("hello\nworld").is_err_and(|e| e.contains("nvram show")));
        assert!(Nvram::read(&[0xff, 0xfe, 0x00]).is_err_and(|e| e.contains("neither")));
        assert!(Nvram::read(&vec![b'a'; LARGEST_INPUT + 1]).is_err());
    }

    #[test]
    fn a_backup_file_is_read_name_by_name_with_lengths_low_byte_first() {
        let long = "x".repeat(300);
        let file = backup(&[("lan_ipaddr", b"10.0.0.1"), ("rc_startup", b"line one\nline two"), ("long", long.as_bytes())], 3);
        let nvram = Nvram::read(&file).unwrap_or_default();
        assert_eq!(nvram.form(), Form::Backup);
        assert_eq!(nvram.get("lan_ipaddr"), Some("10.0.0.1"));
        assert_eq!(nvram.get("rc_startup"), Some("line one\nline two"), "a value may hold line breaks");
        assert_eq!(nvram.get("long").map(str::len), Some(300), "300 needs both length bytes: 0x2c 0x01");
        assert!(nvram.notes().is_empty());
    }

    #[test]
    fn a_backup_files_count_that_differs_is_a_note_and_padding_is_skipped() {
        let mut file = backup(&[("a", b"1"), ("b", b"2")], 5);
        file.extend_from_slice(&[0, 0, 0]);
        let nvram = Nvram::from_backup(&file).unwrap_or_default();
        assert_eq!(nvram.len(), 2);
        assert!(nvram.notes().iter().any(|n| n.contains("says 5") && n.contains("holds 2")));
    }

    #[test]
    fn a_damaged_backup_file_is_refused_saying_where() {
        let file = backup(&[("lan_ipaddr", b"10.0.0.1")], 1);
        let cut = &file[..file.len() - 3];
        assert!(Nvram::from_backup(cut).is_err_and(|e| e.contains("setting 1's value")));
        assert!(Nvram::from_backup(b"DD-WRT").is_err_and(|e| e.contains("count")));
        assert!(Nvram::from_backup(b"OPENWRT").is_err());
        let not_text = backup(&[("bin", &[0xff, 0x00]), ("ok", b"1")], 2);
        let nvram = Nvram::from_backup(&not_text).unwrap_or_default();
        assert_eq!(nvram.get("bin"), None);
        assert_eq!(nvram.get("ok"), Some("1"));
        assert!(nvram.notes().iter().any(|n| n.starts_with("bin: its value is not text")));
    }

    #[test]
    fn debug_never_shows_a_value() {
        let nvram = Nvram::from_pairs(&[("wlan0_wpa_psk", "correct-horse-battery")]);
        let shown = format!("{nvram:?}");
        assert!(!shown.contains("correct-horse") && shown.contains("1 pairs"), "{shown}");
    }
}
