//! Carrying a backup off the router and back on, through the page.
//!
//! In plain words: a copy kept only on the router is lost with the router.
//! So the page can show a kept copy as text, for you to copy into a file on
//! your own computer, and it takes a copy you paste back in, which then
//! sits with the others, ready to be opened and checked like any of them.
//! A sealed copy is written as letters and digits (ASCII armour), so it can
//! be shown and pasted; nobody can read it without its passphrase. A plain
//! copy has no secrets in it.
//!
//! Expert terms: OpenPGP ASCII armour (RFC 9580, section 6.2: a `BEGIN PGP
//! MESSAGE` line, optional `Key: value` header lines, a blank line, base64
//! lines, an optional `=` checksum line, an `END PGP MESSAGE` line), made by
//! `gpg --armor`; the plain copy is the job's own JSON format.
//!
//! What is read: the shown copy's file, `/var/lib/wick/backups/<name>.json`
//! or `<name>.json.asc` (the job's look asks for it). What Apply does: a
//! pasted copy is written into the backups folder by the job's step
//! ([`super::bring_in_step`]); undo removes it. Downloading and uploading a
//! file through the browser need two routes of the server's own; until they
//! exist, copy and paste is the way (judging round 2, UI-15).

use std::fmt;

use super::archive::{BackupFile, FORMAT, VERSION};
use super::Kind;

/// The first and last line of an armoured OpenPGP message.
const ARMOUR_BEGIN: &str = "-----BEGIN PGP MESSAGE-----";
const ARMOUR_END: &str = "-----END PGP MESSAGE-----";

/// The most lines a pasted copy may have. The size is limited by "Largest
/// backup" and, first, by the server's largest form; this only bounds the
/// count (an armoured line holds 64 characters). Not lower: a sealed copy
/// at the default "Largest backup" (2 MiB) is about 43,700 lines.
pub const PASTED_LINES_MOST: usize = 50_000;

/// A copy pasted into the form, checked: the text of a sealed copy (an
/// armoured OpenPGP message) or of a plain one (a backup in this job's
/// format). Never stored. `{:?}` never shows it: a pasted copy may hold
/// anything.
#[derive(Clone, PartialEq, Eq)]
pub struct Pasted {
    pub kind: Kind,
    /// The text to write, one line per line, ending with a line break.
    pub text: String,
}

impl fmt::Debug for Pasted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Pasted({:?}, (hidden))", self.kind)
    }
}

impl Pasted {
    /// Read pasted text. The form has already taken out blank lines and the
    /// spaces around each line, so an armoured message gets its one blank
    /// line back here.
    pub fn parse(text: &str) -> Result<Pasted, String> {
        let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        match lines.first() {
            Some(&ARMOUR_BEGIN) => armoured(&lines).map(|text| Pasted { kind: Kind::SealedText, text }),
            Some(first) if first.starts_with('{') => plain(&lines).map(|text| Pasted { kind: Kind::Plain, text }),
            _ => Err(format!("This is not a backup: a sealed one starts with {ARMOUR_BEGIN}, a plain one with {{. Paste the whole file.")),
        }
    }
}

/// An armoured message, rebuilt with its blank line after the headers.
/// Strict: only header lines, base64 lines and the checksum between the
/// first and last line, so nothing else can be written into the file.
fn armoured(lines: &[&str]) -> Result<String, String> {
    let refuse = |why: &str| {
        Err(format!("The sealed backup pasted is not whole: {why}. Paste the whole file, from {ARMOUR_BEGIN} to {ARMOUR_END}."))
    };
    let Some((last, inside)) = lines.get(1..).and_then(<[&str]>::split_last) else { return refuse("it has no end line") };
    if *last != ARMOUR_END {
        return refuse("its last line is not the end line");
    }
    let headers: Vec<&str> = inside.iter().copied().take_while(|l| is_header(l)).collect();
    let body = &inside[headers.len()..];
    if body.is_empty() {
        return refuse("it holds no sealed data");
    }
    if !body.iter().all(|l| is_base64(l)) {
        return refuse("a line holds characters a sealed backup never has");
    }
    let mut text = vec![ARMOUR_BEGIN];
    text.extend(headers);
    text.push("");
    text.extend(body);
    text.push(ARMOUR_END);
    Ok(text.join("\n") + "\n")
}

/// `Comment: made by wick` (an armour header: a word, `: `, printable text).
fn is_header(line: &str) -> bool {
    match line.split_once(": ") {
        Some((key, value)) => {
            !key.is_empty()
                && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                && value.chars().all(|c| c.is_ascii_graphic() || c == ' ')
        }
        None => false,
    }
}

/// A line of base64, or the `=` checksum line after it.
fn is_base64(line: &str) -> bool {
    line.chars().all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '=')
}

/// A plain copy: it must read as a backup this job makes. What it holds is
/// checked again, strictly, when it is opened.
fn plain(lines: &[&str]) -> Result<String, String> {
    let text = lines.join("\n") + "\n";
    match serde_json::from_str::<BackupFile>(&text) {
        Ok(copy) if copy.format == FORMAT && copy.version == VERSION => Ok(text),
        Ok(_) => Err(format!("The plain backup pasted is not one this page can read (format {FORMAT}, version {VERSION}).")),
        Err(e) => Err(format!("The plain backup pasted is not a backup this page made, or not all of it ({e}).")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEALED: &str = "-----BEGIN PGP MESSAGE-----\n\njA0ECQMCx8zQ0lJcSPb/0kABxQq1\n=AbCd\n-----END PGP MESSAGE-----\n";

    #[test]
    fn a_pasted_sealed_backup_gets_its_blank_line_back() {
        let pasted = Pasted::parse("  -----BEGIN PGP MESSAGE-----\njA0ECQMCx8zQ0lJcSPb/0kABxQq1\n=AbCd\n-----END PGP MESSAGE-----  ");
        assert_eq!(pasted, Ok(Pasted { kind: Kind::SealedText, text: SEALED.into() }));
    }

    #[test]
    fn armour_headers_are_kept_before_the_blank_line() {
        let pasted = Pasted::parse("-----BEGIN PGP MESSAGE-----\nComment: wick\njA0E\n-----END PGP MESSAGE-----").map(|p| p.text);
        assert_eq!(pasted.as_deref(), Ok("-----BEGIN PGP MESSAGE-----\nComment: wick\n\njA0E\n-----END PGP MESSAGE-----\n"));
    }

    #[test]
    fn a_cut_or_strange_sealed_backup_is_refused() {
        for bad in [
            "-----BEGIN PGP MESSAGE-----\njA0E",
            "-----BEGIN PGP MESSAGE-----\n-----END PGP MESSAGE-----",
            "-----BEGIN PGP MESSAGE-----\njA0E; rm -rf /\n-----END PGP MESSAGE-----",
            "-----BEGIN PGP MESSAGE-----\njA0E\n-----END PGP MESSAGE-----\nmore",
            "hello",
        ] {
            assert!(Pasted::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_pasted_plain_backup_must_be_in_this_jobs_format() {
        let good = "{\n\"format\": \"wick-backup\",\n\"version\": 1,\n\"made\": \"unknown\",\n\"files\": {}\n}";
        assert!(Pasted::parse(good).is_ok_and(|p| p.kind == Kind::Plain));
        assert!(Pasted::parse("{\"format\": \"tar\", \"version\": 1, \"made\": \"x\", \"files\": {}}").is_err());
        assert!(Pasted::parse("{\"format\": \"wick-backup\"").is_err());
    }

    #[test]
    fn a_pasted_backup_never_shows_in_debug_output() {
        let pasted = Pasted { kind: Kind::Plain, text: "example-passphrase".into() };
        assert!(!format!("{pasted:?}").contains("example"));
    }
}
