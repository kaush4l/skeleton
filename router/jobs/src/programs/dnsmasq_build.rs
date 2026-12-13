//! `dnsmasq --version`: which dnsmasq this is, and what it was built with.
//!
//! In plain words: dnsmasq can be built with or without some abilities.
//! Checking signatures on answers (DNSSEC) is one of them, and a dnsmasq
//! built without it refuses to start when its settings ask for it, which
//! would stop the home network's names and addresses at once. So before a
//! plan turns signature checks on, name lookup asks dnsmasq what it can do.
//!
//! Expert terms: the "Compile time options" line of `dnsmasq --version`
//! (dnsmasq 2.90 on the board: `... DNSSEC loop-detect inotify dumpfile`); an
//! option that was left out is printed with `no-` in front (`no-Lua`).
//!
//! Why a file of its own beside `programs/dnsmasq.rs`: that file holds what
//! jobs share in NetworkManager's dnsmasq folders (and belongs to the address
//! pool's builders this round); this one only reads the version. Both read
//! the same program; a later tidy may join them.

use wick_core::{Allow, Look};

pub const READ_VERSION: Allow = Allow::Program { program: "dnsmasq", args: &["--version"] };

/// `dnsmasq --version`
pub fn version() -> Look {
    Look::command("dnsmasq", &["--version"])
}

/// What the board printed for this read, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] =
    &[super::Recorded { asks: version, said: include_str!("../../fixtures/board/dnsmasq-version.txt") }];

/// What `dnsmasq --version` says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Build {
    /// `2.90`.
    pub version: String,
    /// The options it was built with, as printed (`DNSSEC`, `nftset`); an
    /// option printed as `no-Lua` is left out.
    pub options: Vec<String>,
}

impl Build {
    /// Was it built with this option (`DNSSEC`)?
    pub fn has(&self, option: &str) -> bool {
        self.options.iter().any(|o| o == option)
    }
}

/// Read `dnsmasq --version`. Text without a version line is an error
/// sentence.
pub fn parse_version(text: &str) -> Result<Build, String> {
    let mut build = Build::default();
    for line in text.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("Dnsmasq version ") {
            build.version = rest.split_whitespace().next().unwrap_or_default().to_string();
        } else if let Some(rest) = line.strip_prefix("Compile time options:") {
            build.options = rest.split_whitespace().filter(|o| !o.starts_with("no-")).map(str::to_string).collect();
        }
    }
    if build.version.is_empty() {
        return Err("Could not read the output of `dnsmasq --version`: it names no version.".into());
    }
    Ok(build)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn the_boards_dnsmasq_is_2_90_and_was_built_with_dnssec() {
        let build = parse_version(&fixture("dnsmasq-version.txt")).unwrap_or_default();
        assert_eq!(build.version, "2.90");
        assert!(build.has("DNSSEC") && build.has("nftset") && build.has("inotify"));
        assert!(!build.has("Lua") && !build.has("no-Lua"), "an option built without is not counted");
    }

    #[test]
    fn text_without_a_version_is_a_sentence() {
        assert!(parse_version("dnsmasq: command not found").is_err_and(|e| e.contains("names no version")));
    }
}
