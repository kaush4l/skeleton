//! What a command writes to the file it is told to (`--output`), on the
//! simulated machine: a download and a sealed or opened copy.
//!
//! In plain words: on the board, `curl --output <file>` saves what it
//! fetched and `gpg --output <file>` saves what it sealed or opened; the
//! next look reads that file. The simulated machine fetches nothing and
//! seals nothing, so it writes a stand-in that says so, and the next look
//! reads the stand-in (round-5 UI-21):
//!
//! - a download is a short list of documentation names (RFC 2606's
//!   `example.com`, `example.net`, `example.org`), in the hosts format every
//!   blocklist reads, its first line saying it is synthetic;
//! - a sealed copy is an armoured block that says it is synthetic, and the
//!   machine remembers what it sealed and with which passphrase, so opening
//!   it with the same passphrase gives the copy back, and with another one
//!   fails as gpg fails ("Bad session key"). A copy it did not seal (one
//!   uploaded from elsewhere) cannot be opened here, and says so.
//!
//! Expert terms: curl(1) `--output`; gpg(1) `--symmetric` and `--decrypt`
//! with `--passphrase-file` and `--output`, the input file last; OpenPGP's
//! ASCII armour (RFC 9580 section 6).

use std::collections::BTreeMap;

/// The names every stand-in download holds: documentation names (RFC
/// 2606), which no real place answers to.
const STAND_IN_NAMES: &[&str] = &["ads.example.com", "tracker.example.net", "banner.example.org"];

/// What gpg says when the passphrase is not the one a copy was sealed with.
const WRONG_PASSPHRASE: &str = "gpg: decryption failed: Bad session key";

/// A copy the machine sealed: what it holds, and the passphrase's text.
pub struct Sealed {
    pub plain: String,
    pub passphrase: String,
}

/// The file a `curl` run writes and the stand-in it holds; `None` for a
/// run that writes no file (`--output /dev/null`, or no `--output`).
pub fn download(args: &[&str]) -> Option<(String, String)> {
    let path = after(args, "--output")?;
    if path == "/dev/null" {
        return None;
    }
    let from = args.last().copied().unwrap_or_default();
    let mut text = format!("# synthetic: the simulated machine fetched nothing from {from}; a stand-in list of documentation names\n");
    for name in STAND_IN_NAMES {
        text.push_str(&format!("0.0.0.0 {name}\n"));
    }
    Some((path.to_string(), text))
}

/// Keep what one `gpg` run writes: a sealed copy (`--symmetric`) or an
/// opened one (`--decrypt`). `files` are the machine's files;
/// `sealed`, the copies it sealed. An `Err` is gpg's own failure.
pub fn gpg(args: &[&str], files: &mut BTreeMap<String, String>, sealed: &mut BTreeMap<String, Sealed>) -> Result<(), String> {
    let (Some(output), Some(input)) = (after(args, "--output"), args.last()) else { return Ok(()) };
    let passphrase = after(args, "--passphrase-file").and_then(|path| files.get(path)).cloned().unwrap_or_default();
    let text = files.get(*input).cloned().ok_or_else(|| format!("gpg: can't open '{input}': No such file or directory"))?;
    if args.contains(&"--symmetric") {
        let armoured = "-----BEGIN PGP MESSAGE-----\n\nsynthetic: sealed by the simulated machine, which seals nothing; it remembers the copy in memory\n-----END PGP MESSAGE-----\n".to_string();
        files.insert(output.to_string(), armoured);
        sealed.insert(output.to_string(), Sealed { plain: text, passphrase });
    } else if args.contains(&"--decrypt") {
        let copy = sealed
            .get(*input)
            .ok_or_else(|| format!("gpg: the simulated machine can open only the copies it sealed itself, not {input}"))?;
        if copy.passphrase != passphrase {
            return Err(WRONG_PASSPHRASE.to_string());
        }
        files.insert(output.to_string(), copy.plain.clone());
    }
    Ok(())
}

/// The word after `option`, if any.
fn after<'a>(args: &[&'a str], option: &str) -> Option<&'a str> {
    args.iter().position(|word| *word == option).and_then(|at| args.get(at + 1)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_is_a_stand_in_that_says_so() {
        let args = ["--fail", "--output", "/var/lib/wick-blocklist/x.download", "https://lists.example/x"];
        let Some((path, text)) = download(&args) else { panic!("a file is written") };
        assert_eq!(path, "/var/lib/wick-blocklist/x.download");
        assert!(text.starts_with("# synthetic:") && text.contains("0.0.0.0 ads.example.com"));
        assert_eq!(download(&["--output", "/dev/null", "http://x"]), None);
    }

    #[test]
    fn a_sealed_copy_opens_with_its_passphrase_only() {
        let mut files: BTreeMap<String, String> =
            [("/s/p", "one\n"), ("/s/plain", "{}")].map(|(a, b)| (a.to_string(), b.to_string())).into();
        let mut sealed = BTreeMap::new();
        let seal = ["--passphrase-file", "/s/p", "--symmetric", "--output", "/b/x.asc", "/s/plain"];
        assert!(gpg(&seal, &mut files, &mut sealed).is_ok());
        assert!(files.get("/b/x.asc").is_some_and(|t| t.contains("synthetic")));
        let open = ["--passphrase-file", "/s/p", "--decrypt", "--output", "/s/opened", "/b/x.asc"];
        assert!(gpg(&open, &mut files, &mut sealed).is_ok());
        assert_eq!(files.get("/s/opened").map(String::as_str), Some("{}"));
        files.insert("/s/p".into(), "two\n".into());
        assert_eq!(gpg(&open, &mut files, &mut sealed), Err(WRONG_PASSPHRASE.to_string()));
    }
}
