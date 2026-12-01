//! `nmcli`: NetworkManager's command line, which owns the board's home
//! network bridge and its uplink.
//!
//! With `-t` ("terse") and `-f <fields>`, `nmcli connection show <profile>`
//! prints one `field:value` line per field. A `:` or `\` inside a value is
//! written as `\:` or `\\`; the reader undoes that. An unset value prints as
//! nothing after the colon.

use std::collections::BTreeMap;

use wick_core::{Allow, Look};

/// The fields the address pool reads from the home network's profile.
pub const POOL_FIELDS: &str = "connection.interface-name,ipv4.method,ipv4.addresses,ipv4.shared-dhcp-range,ipv4.shared-dhcp-lease-time";

pub const READ_PROFILE: Allow = Allow::Program { program: "nmcli", args: &["-t", "-f", POOL_FIELDS, "connection", "show", "*"] };

/// `nmcli -t -f <pool fields> connection show <profile>`
pub fn pool_profile(profile: &str) -> Look {
    Look::command("nmcli", &["-t", "-f", POOL_FIELDS, "connection", "show", profile])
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
        assert_eq!(fields.get("ipv4.shared-dhcp-range").map(String::as_str), Some(""));
        assert_eq!(fields.get("connection.interface-name").map(String::as_str), Some("br-wick"));
    }

    #[test]
    fn escaped_colons_come_back() {
        let fields = parse_fields("ipv6.addresses:fd00\\:\\:1/64\n");
        assert_eq!(fields.get("ipv6.addresses").map(String::as_str), Some("fd00::1/64"));
    }
}
