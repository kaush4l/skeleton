//! dnsmasq's lease file: which device was lent which address, until when.
//!
//! On the board, NetworkManager's "shared" mode runs dnsmasq as the address
//! pool (DHCP server, RFC 2131) for the home bridge, and dnsmasq keeps its
//! leases in `/var/lib/NetworkManager/dnsmasq-<interface>.leases`. The
//! address pool's own dnsmasq way keeps them in
//! `/var/lib/wick-dnsmasq/<interface>.leases`. Same format, one line per
//! lease:
//!
//! ```text
//! 1796088963 02:00:00:00:00:0d 10.77.0.203 pixel-9 01:02:00:00:00:00:0d
//! <expires, seconds since 1970> <MAC> <address> <name or *> <client id or *>
//! ```

use wick_core::{Allow, Look};

use crate::net::{mac_text, parse_mac};

pub const READ_LEASES: Allow = Allow::File { path: "/var/lib/NetworkManager/dnsmasq-*.leases" };
pub const READ_OWN_LEASES: Allow = Allow::File { path: "/var/lib/wick-dnsmasq/*.leases" };

/// The lease file of NetworkManager's pool on `interface`.
pub fn leases(interface: &str) -> Look {
    Look::file(&format!("/var/lib/NetworkManager/dnsmasq-{interface}.leases"))
}

/// The lease file of the address pool's own dnsmasq on `interface`.
pub fn own_leases(interface: &str) -> Look {
    Look::file(&format!("/var/lib/wick-dnsmasq/{interface}.leases"))
}

/// One address lent to one device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lease {
    /// When the lease runs out, in seconds since 1970 (0: never).
    pub expires: u64,
    pub mac: String,
    pub address: String,
    /// The name the device gave, if any.
    pub name: Option<String>,
}

/// Read the lease lines. A line that is not exactly a lease (a comment, a
/// DUID line from IPv6, a broken line) is skipped.
pub fn parse_leases(text: &str) -> Vec<Lease> {
    text.lines().filter_map(parse_line).collect()
}

fn parse_line(line: &str) -> Option<Lease> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    let [expires, mac, address, name, _client] = parts.as_slice() else { return None };
    let expires = expires.parse().ok()?;
    let mac = mac_text(parse_mac(mac)?);
    address.parse::<std::net::IpAddr>().ok()?;
    let name = (*name != "*").then(|| name.to_string());
    Some(Lease { expires, mac, address: address.to_string(), name })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn the_synthetic_lease_file_has_three_leases() {
        let leases = parse_leases(&fixture("dnsmasq-br-wick.leases"));
        assert_eq!(leases.len(), 3, "the synthetic header line is skipped");
        assert_eq!(
            leases[0],
            Lease { expires: 1_796_088_963, mac: "02:00:00:00:00:0d".into(), address: "10.77.0.203".into(), name: Some("pixel-9".into()) }
        );
        assert_eq!(leases[2].name, None);
    }

    #[test]
    fn broken_lines_are_skipped() {
        assert_eq!(parse_leases("123 not-a-mac 10.0.0.1 x *\nduid 00:01:00:01\n"), []);
    }
}
