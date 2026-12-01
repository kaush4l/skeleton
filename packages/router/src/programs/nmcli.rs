//! `nmcli`: NetworkManager's command line, which owns the board's home
//! network bridge and its uplink.
//!
//! With `-t` ("terse") and `-f <fields>`, `nmcli connection show <profile>`
//! prints one `field:value` line per field. A `:` or `\` inside a value is
//! written as `\:` or `\\`; the reader undoes that. An unset value prints as
//! nothing after the colon.
//!
//! Asking for a field this NetworkManager does not have fails the whole
//! command ("invalid field"), so fields that came later are asked only when
//! `nmcli --version` says they exist: the shared-mode pool fields arrived in
//! NetworkManager 1.52 (its NEWS file: "Add new ipv4.shared-dhcp-range and
//! ipv4.shared-dhcp-lease-time"); the board runs 1.46.

use std::collections::BTreeMap;

use wick_core::{Allow, Change, Command, Look};

/// The profile fields every NetworkManager this project knows has.
pub const PROFILE_FIELDS: &str = "connection.interface-name,ipv4.method,ipv4.addresses";

/// The shared-mode pool fields, only in NetworkManager 1.52 and later.
pub const POOL_FIELDS: &str = "ipv4.shared-dhcp-range,ipv4.shared-dhcp-lease-time";

/// The first NetworkManager version with [`POOL_FIELDS`].
pub const POOL_FIELDS_SINCE: Version = Version(1, 52, 0);

pub const READ_PROFILE: Allow = Allow::Program { program: "nmcli", args: &["-t", "-f", PROFILE_FIELDS, "connection", "show", "*"] };
pub const READ_POOL: Allow = Allow::Program { program: "nmcli", args: &["-t", "-f", POOL_FIELDS, "connection", "show", "*"] };
pub const READ_VERSION: Allow = Allow::Program { program: "nmcli", args: &["--version"] };

/// What NetworkManager last found when it checked the internet: `full`,
/// `portal` (a sign-in page is in the way), `limited`, `none` or `unknown`
/// (its check is off, or has not run). Without `check` nmcli only prints
/// what NetworkManager already knows, so this question sends nothing out.
pub const READ_CONNECTIVITY: Allow = Allow::Program { program: "nmcli", args: &["-t", "networking", "connectivity"] };

/// Bringing a profile up again restarts everything on it. On the board that
/// is the home network: the bridge, its address and NetworkManager's
/// dnsmasq (the address pool and the name server of the home network).
pub const BRING_UP: Change = Change::high(
    Allow::Program { program: "nmcli", args: &["connection", "up", "*"] },
    "restarts the home network: every device drops for a few seconds",
);

/// A NetworkManager version: major, minor, micro.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// `nmcli -t -f <profile fields> connection show <profile>`
pub fn profile(name: &str) -> Look {
    Look::command("nmcli", &["-t", "-f", PROFILE_FIELDS, "connection", "show", name])
}

/// `nmcli -t -f <pool fields> connection show <profile>` (1.52 and later).
pub fn pool(name: &str) -> Look {
    Look::command("nmcli", &["-t", "-f", POOL_FIELDS, "connection", "show", name])
}

/// `nmcli --version`
pub fn version() -> Look {
    Look::command("nmcli", &["--version"])
}

/// `nmcli -t networking connectivity`
pub fn connectivity() -> Look {
    Look::command("nmcli", &["-t", "networking", "connectivity"])
}

/// `nmcli connection up <profile>`
pub fn bring_up(profile: &str) -> Command {
    Command::program_with("nmcli", vec!["connection".into(), "up".into(), profile.to_string()])
}

/// Read `nmcli tool, version 1.46.0` (other lines are skipped).
pub fn parse_version(text: &str) -> Option<Version> {
    let line = text.lines().find(|l| l.starts_with("nmcli tool, version "))?;
    let number = line.trim_start_matches("nmcli tool, version ").split(['-', ' ']).next()?;
    let mut parts = number.split('.').map(|p| p.parse::<u32>().ok());
    Some(Version(parts.next()??, parts.next()??, parts.next().flatten().unwrap_or(0)))
}

/// Read terse `field:value` lines into a map. Lines without a colon (or
/// that start with `#`, as the synthetic fixture's first line does) are
/// skipped.
pub fn parse_fields(text: &str) -> BTreeMap<String, String> {
    let mut fields = BTreeMap::new();
    for line in text.lines() {
        if line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            fields.insert(key.to_string(), unescape(value));
        }
    }
    fields
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn the_home_profile_is_shared_on_its_bridge() {
        let fields = parse_fields(&fixture("nmcli-wick-lan.txt"));
        assert_eq!(fields.get("ipv4.method").map(String::as_str), Some("shared"));
        assert_eq!(fields.get("ipv4.addresses").map(String::as_str), Some("10.77.0.1/24"));
        assert_eq!(fields.get("connection.interface-name").map(String::as_str), Some("br-wick"));
        assert!(!fields.contains_key("ipv4.shared-dhcp-range"), "1.46 has no such field, so it is never asked");
    }

    #[test]
    fn the_boards_networkmanager_is_too_old_for_the_pool_fields() {
        let version = parse_version(&fixture("nmcli-version.txt"));
        assert_eq!(version, Some(Version(1, 46, 0)));
        assert!(version.is_some_and(|v| v < POOL_FIELDS_SINCE));
        assert_eq!(parse_version("nmcli tool, version 1.52.0-1ubuntu1\n"), Some(Version(1, 52, 0)));
        assert_eq!(parse_version("Error: something"), None);
    }

    #[test]
    fn escaped_colons_come_back() {
        let fields = parse_fields("ipv6.addresses:fd00\\:\\:1/64\n");
        assert_eq!(fields.get("ipv6.addresses").map(String::as_str), Some("fd00::1/64"));
    }

    #[test]
    fn bringing_up_the_home_profile_is_one_plain_command_rated_high() {
        assert_eq!(bring_up("wick-lan").shown(), "nmcli connection up wick-lan");
        assert_eq!(BRING_UP.impact, wick_core::Impact::High);
    }
}
