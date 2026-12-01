//! Small networking words as Rust values: address ranges, MAC addresses,
//! interface names and host names, each with a strict reader.
//!
//! - A [`Cidr`] is an address and a prefix length, `10.77.0.0/24`: "the
//!   addresses that start with the same first 24 bits". It is how routes and
//!   home networks are written (RFC 4632 for IPv4, RFC 4291 for IPv6).
//! - A MAC address is a device's hardware name, six bytes. When the second
//!   lowest bit of the first byte is set, the address was made up locally
//!   (IEEE 802 "locally administered"); phones do this on purpose, a new one
//!   per network, to be harder to track ("private Wi-Fi address").
//!
//! Everything here reads strictly: anything that is not exactly the expected
//! shape is `None`, never a guess.

use std::net::IpAddr;

/// An address with a prefix length: `10.77.0.0/24`, `fd7a:115c:a1e0::/48`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cidr {
    pub address: IpAddr,
    pub prefix: u8,
}

impl Cidr {
    /// Read `address/prefix`. A bare address is a single host (/32 or /128).
    pub fn parse(text: &str) -> Option<Cidr> {
        let (address, prefix) = match text.split_once('/') {
            Some((address, prefix)) => (address.parse::<IpAddr>().ok()?, Some(prefix)),
            None => (text.parse::<IpAddr>().ok()?, None),
        };
        let longest = if address.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            Some(p) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => p.parse::<u8>().ok()?,
            Some(_) => return None,
            None => longest,
        };
        (prefix <= longest).then_some(Cidr { address, prefix })
    }

    /// Does this range hold that address?
    pub fn contains(&self, address: IpAddr) -> bool {
        match (self.address, address) {
            (IpAddr::V4(net), IpAddr::V4(ip)) => same_prefix(u32::from(net).into(), u32::from(ip).into(), self.prefix, 32),
            (IpAddr::V6(net), IpAddr::V6(ip)) => same_prefix(u128::from(net), u128::from(ip), self.prefix, 128),
            _ => false,
        }
    }

    /// True when the host part is all zeros (`10.77.0.0/24`, not
    /// `10.77.0.5/24`), which is how a route's destination must be written.
    pub fn is_network(&self) -> bool {
        let host_bits = |value: u128, width: u32| match width - u32::from(self.prefix) {
            0 => true,
            128 => value == 0,
            host => value & ((1u128 << host) - 1) == 0,
        };
        match self.address {
            IpAddr::V4(a) => host_bits(u32::from(a).into(), 32),
            IpAddr::V6(a) => host_bits(u128::from(a), 128),
        }
    }

    /// The first and last addresses of an IPv4 range (network and
    /// broadcast). `None` for IPv6.
    pub fn ipv4_bounds(&self) -> Option<(u32, u32)> {
        let IpAddr::V4(a) = self.address else { return None };
        let host = 32 - u32::from(self.prefix);
        let mask = if host == 32 { 0 } else { u32::MAX << host };
        let first = u32::from(a) & mask;
        Some((first, first | !mask))
    }
}

impl std::fmt::Display for Cidr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.address, self.prefix)
    }
}

fn same_prefix(a: u128, b: u128, prefix: u8, width: u32) -> bool {
    let host = width - u32::from(prefix);
    if host >= 128 {
        return true;
    }
    (a >> host) == (b >> host)
}

/// Read `aa:bb:cc:dd:ee:ff` (any case). Exactly six two-digit hex parts.
pub fn parse_mac(text: &str) -> Option<[u8; 6]> {
    let parts: Vec<&str> = text.split(':').collect();
    if parts.len() != 6 || parts.iter().any(|p| p.len() != 2) {
        return None;
    }
    let mut mac = [0u8; 6];
    for (byte, part) in mac.iter_mut().zip(&parts) {
        *byte = u8::from_str_radix(part, 16).ok()?;
    }
    Some(mac)
}

/// The MAC address written the one way we show and store it: lower case.
pub fn mac_text(mac: [u8; 6]) -> String {
    mac.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(":")
}

/// A made-up ("locally administered") address, as phones use for privacy.
pub fn is_private_mac(mac: [u8; 6]) -> bool {
    mac[0] & 0b0000_0010 != 0
}

/// A Linux interface name: 1 to 15 bytes of letters, digits, `.`, `_`, `-`
/// and `@`, and never `.` or `..`. Strict, because names end up in file
/// paths and command arguments.
pub fn is_interface_name(name: &str) -> bool {
    (1..=15).contains(&name.len())
        && name != "."
        && name != ".."
        && !name.starts_with('-')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-@".contains(c))
}

/// A device's host name, as DHCP hands it out: letters, digits and `-`,
/// 1 to 63 bytes, not starting or ending with `-` (RFC 1123).
pub fn is_host_name(name: &str) -> bool {
    (1..=63).contains(&name.len())
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))
    }

    #[test]
    fn a_home_network_holds_its_devices_and_nothing_else() {
        let home = Cidr::parse("10.77.0.0/24");
        assert!(home.is_some_and(|c| c.contains(ip("10.77.0.203"))));
        assert!(home.is_some_and(|c| !c.contains(ip("10.77.1.1"))));
        assert!(home.is_some_and(|c| !c.contains(ip("fd00::1"))));
    }

    #[test]
    fn ipv6_ranges_work_too() {
        let tailscale = Cidr::parse("fd7a:115c:a1e0::/48");
        assert!(tailscale.is_some_and(|c| c.contains(ip("fd7a:115c:a1e0::10"))));
    }

    #[test]
    fn badly_written_ranges_are_refused() {
        for bad in ["10.77.0.0/33", "10.77.0/24", "10.77.0.0/", "10.77.0.0/+4", "x/24", "::/129"] {
            assert_eq!(Cidr::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_route_destination_must_have_no_host_bits() {
        assert!(Cidr::parse("10.77.0.0/24").is_some_and(|c| c.is_network()));
        assert!(Cidr::parse("10.77.0.5/24").is_some_and(|c| !c.is_network()));
        assert!(Cidr::parse("0.0.0.0/0").is_some_and(|c| c.is_network()));
    }

    #[test]
    fn ipv4_bounds_are_the_network_and_broadcast_addresses() {
        let bounds = Cidr::parse("10.77.0.1/24").and_then(|c| c.ipv4_bounds());
        assert_eq!(bounds, Some((u32::from(std::net::Ipv4Addr::new(10, 77, 0, 0)), u32::from(std::net::Ipv4Addr::new(10, 77, 0, 255)))));
    }

    #[test]
    fn private_mac_addresses_have_the_local_bit() {
        assert_eq!(parse_mac("02:00:00:00:00:0D").map(is_private_mac), Some(true));
        assert_eq!(parse_mac("00:00:5e:00:53:01").map(is_private_mac), Some(false));
        assert_eq!(parse_mac("00:00:5e:00:53"), None);
        assert_eq!(parse_mac("0:00:5e:00:53:01:02"), None);
    }

    #[test]
    fn interface_names_are_strict() {
        assert!(is_interface_name("wlp3s0"));
        assert!(is_interface_name("br-wick"));
        assert!(!is_interface_name("../etc"));
        assert!(!is_interface_name("-x"));
        assert!(!is_interface_name("a-very-long-interface-name"));
    }
}
