//! The address plan: which address ranges this router already uses, and the
//! one check every job calls before it claims another.
//!
//! In plain words: every network the router is part of is a street with its
//! own block of house numbers. Two streets must never share numbers, or a
//! letter for "10.77.0.5" would not know which street to go to. The home
//! network, a guest network, the uplink (the hotel's or the provider's
//! network), Docker's container bridges, Tailscale and every tunnel each
//! have a block. Before a job gives a network a block, it asks this file
//! "is that block free?".
//!
//! Expert terms: overlap detection between connected prefixes (docs/standard.md
//! N-04). Two prefixes of one family overlap when the shorter one contains
//! the other's network address (CIDR, RFC 4632; IPv6 RFC 4291). Ranges are
//! compared as parsed numbers, never as text. Some ranges are reserved
//! whatever the machine shows now: the shared address space of RFC 6598
//! (`100.64.0.0/10`, used by carrier-grade NAT and by Tailscale for its
//! devices) and Tailscale's IPv6 range.
//!
//! What is read: nothing by itself. Each job hands in what its way read
//! (`ip -j addr`, parsed by `programs/ip.rs`) and names the interfaces it
//! knows (the uplink, the home bridge). What it does: nothing on the
//! machine; it only answers in sentences.

use std::fmt;
use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use crate::net::Cidr;
use crate::programs::ip::Interface;

/// Ranges no home, guest or tunnel network may take, whatever the machine
/// shows now, with why.
pub const RESERVED: &[(&str, &str)] = &[
    ("100.64.0.0/10", "the shared address space for carrier-grade NAT (RFC 6598), which Tailscale also uses for its devices"),
    ("fd7a:115c:a1e0::/48", "Tailscale's IPv6 range"),
    ("127.0.0.0/8", "this machine itself (loopback)"),
    ("169.254.0.0/16", "link-local addresses, which are never routed (RFC 3927)"),
    ("224.0.0.0/4", "group (multicast) addresses"),
    ("::1/128", "this machine itself (loopback)"),
    ("fe80::/10", "IPv6 link-local addresses, which are never routed"),
    ("ff00::/8", "IPv6 group (multicast) addresses"),
];

/// The private IPv4 ranges a home or tunnel network may use (RFC 1918).
pub const PRIVATE_V4: &[&str] = &["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"];

/// The shared address space (RFC 6598): carrier-grade NAT in front of an
/// uplink, and Tailscale's devices behind `tailscale0`.
pub const SHARED_V4: &str = "100.64.0.0/10";

/// One block of addresses that something on the router already uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    /// The block, in network form (`10.77.0.0/24`).
    pub range: Cidr,
    /// Who uses it, in plain words: "the uplink (wlx020000000a90)".
    pub what: String,
    /// The interface it is on, when it came from one.
    pub interface: Option<String>,
}

/// The same prefix with every host bit cleared: `10.77.0.1/24` becomes
/// `10.77.0.0/24`.
pub fn network(cidr: Cidr) -> Cidr {
    let address = match cidr.address {
        IpAddr::V4(a) => {
            let host = 32 - u32::from(cidr.prefix);
            let mask = if host >= 32 { 0 } else { u32::MAX << host };
            IpAddr::V4((u32::from(a) & mask).into())
        }
        IpAddr::V6(a) => {
            let host = 128 - u32::from(cidr.prefix);
            let mask = if host >= 128 { 0 } else { u128::MAX << host };
            IpAddr::V6((u128::from(a) & mask).into())
        }
    };
    Cidr { address, prefix: cidr.prefix }
}

/// Do two blocks share any address? Never across families.
pub fn overlaps(a: &Cidr, b: &Cidr) -> bool {
    let (a, b) = (network(*a), network(*b));
    if a.address.is_ipv4() != b.address.is_ipv4() {
        return false;
    }
    let (wide, narrow) = if a.prefix <= b.prefix { (a, b) } else { (b, a) };
    wide.contains(narrow.address)
}

/// Is this an RFC 1918 private IPv4 address?
pub fn is_private_v4(address: IpAddr) -> bool {
    PRIVATE_V4.iter().filter_map(|r| Cidr::parse(r)).any(|r| r.contains(address))
}

/// Is this in the shared address space of RFC 6598 ([`SHARED_V4`])?
pub fn is_shared_v4(address: IpAddr) -> bool {
    Cidr::parse(SHARED_V4).is_some_and(|r| r.contains(address))
}

/// Can the internet not reach this uplink address directly: private (RFC
/// 1918) or shared by a carrier-grade NAT (RFC 6598)? An uplink with only
/// such addresses sits behind someone else's NAT ("double NAT"): the
/// internet works, but no knock from outside arrives. The one test every
/// job uses (door forwarding, uplink, diagnostics, hosting).
pub fn is_behind_another_nat(address: IpAddr) -> bool {
    is_private_v4(address) || is_shared_v4(address)
}

/// Every block the machine shows on its interfaces (`ip -j addr`), in plain
/// words. `named` gives words for interfaces the caller knows (the uplink,
/// the home bridge); Docker bridges, Tailscale and WireGuard tunnels are
/// recognised by their usual names. Loopback and IPv6 link-local addresses
/// are left out: every interface has those, and they are never routed.
pub fn seen_claims(interfaces: &[Interface], named: &[(String, String)]) -> Vec<Claim> {
    let mut claims = Vec::new();
    for interface in interfaces.iter().filter(|i| i.ifname != "lo") {
        for address in &interface.addr_info {
            let Some(cidr) = Cidr::parse(&format!("{}/{}", address.local, address.prefixlen)) else { continue };
            if cidr.address.is_loopback() || Cidr::parse("fe80::/10").is_some_and(|ll| ll.contains(cidr.address)) {
                continue;
            }
            let what = describe(&interface.ifname, named);
            claims.push(Claim { range: network(cidr), what, interface: Some(interface.ifname.clone()) });
        }
    }
    claims
}

/// Plain words for an interface: what the caller named it, or what its
/// usual name says.
fn describe(ifname: &str, named: &[(String, String)]) -> String {
    if let Some((_, words)) = named.iter().find(|(name, _)| name == ifname) {
        return format!("{words} ({ifname})");
    }
    let docker = ifname == "docker0"
        || ifname.strip_prefix("br-").is_some_and(|rest| rest.len() == 12 && rest.chars().all(|c| c.is_ascii_hexdigit()));
    if docker {
        format!("a Docker bridge ({ifname})")
    } else if ifname == "tailscale0" {
        "Tailscale (tailscale0)".to_string()
    } else if ifname.starts_with("wg") {
        format!("a tunnel ({ifname})")
    } else {
        format!("the network on {ifname}")
    }
}

/// Why `wanted` (described as `what`) may not be used: every claim it
/// overlaps, as sentences. Empty means the block is free. Callers leave out
/// the claims that are the thing itself (the home bridge's own address when
/// the home network changes), and add [`reserved`] where those ranges are
/// not theirs to use.
pub fn conflicts(wanted: &Cidr, what: &str, claims: &[Claim]) -> Vec<String> {
    let wanted = network(*wanted);
    let overlapping = claims.iter().filter(|claim| overlaps(&wanted, &claim.range));
    overlapping.map(|claim| format!("{wanted} ({what}) overlaps {} used by {}.", claim.range, claim.what)).collect()
}

/// The reserved ranges `wanted` touches, as sentences. Home, guest and
/// tunnel networks may use none of them; an uplink may be handed a
/// shared-space address by its provider, so it is told, not refused.
pub fn reserved(wanted: &Cidr, what: &str) -> Vec<String> {
    let wanted = network(*wanted);
    let touched = RESERVED.iter().filter(|(range, _)| Cidr::parse(range).is_some_and(|r| overlaps(&wanted, &r)));
    touched.map(|(range, why)| format!("{wanted} ({what}) overlaps {range}, {why}.")).collect()
}

/// An address block as a setting: `10.77.0.1/24` (an address with the size
/// of its network) or `10.20.0.0/16` (a whole network). Read strictly
/// (docs/standard.md N-01, N-02): the standard library's address parser (no
/// octal, hex or shortened IPv4 forms, no zone ids), a prefix of 0 to 32 or
/// 0 to 128 written in plain digits, and IPv4-mapped IPv6 addresses
/// (`::ffff:a.b.c.d`) refused, so one address has one spelling. Written back
/// in its canonical form (RFC 5952 for IPv6). A hand-edited settings file
/// with a bad one does not load.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Prefix(Cidr);

impl Prefix {
    pub fn parse(text: &str) -> Result<Prefix, String> {
        let shown: String = text.chars().filter(|c| !c.is_control()).take(50).collect();
        if !text.contains('/') {
            return Err(format!("\"{shown}\" needs its size after a slash, like 10.77.0.1/24."));
        }
        let cidr =
            Cidr::parse(text).ok_or_else(|| format!("\"{shown}\" is not an address block like 10.77.0.1/24 or fd12:3456:789a::/48."))?;
        if let IpAddr::V6(v6) = cidr.address {
            if v6.to_ipv4_mapped().is_some() {
                return Err(format!("\"{shown}\" is an IPv4 address written as IPv6; write it as IPv4."));
            }
        }
        Ok(Prefix(cidr))
    }

    pub fn cidr(&self) -> Cidr {
        self.0
    }

    pub fn address(&self) -> IpAddr {
        self.0.address
    }

    pub fn length(&self) -> u8 {
        self.0.prefix
    }

    pub fn is_ipv6(&self) -> bool {
        self.0.address.is_ipv6()
    }

    /// The whole network it is in: `10.77.0.0/24` for `10.77.0.1/24`.
    pub fn network(&self) -> Cidr {
        network(self.0)
    }

    /// Written as a network already (no host bits set).
    pub fn is_network(&self) -> bool {
        self.0.is_network()
    }

    /// For IPv4: the address is neither the network's first (the network
    /// itself) nor its last (broadcast), for networks of /30 and larger.
    pub fn is_usable_host(&self) -> bool {
        match (self.0.address, self.0.ipv4_bounds()) {
            (IpAddr::V4(a), Some((first, last))) => self.0.prefix > 30 || (u32::from(a) != first && u32::from(a) != last),
            _ => !self.is_network() || self.0.prefix == 128,
        }
    }
}

impl fmt::Display for Prefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl TryFrom<String> for Prefix {
    type Error = String;
    fn try_from(text: String) -> Result<Prefix, String> {
        Prefix::parse(&text)
    }
}

impl From<Prefix> for String {
    fn from(prefix: Prefix) -> String {
        prefix.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::{fixture, ip};

    fn cidr(text: &str) -> Cidr {
        Cidr::parse(text).unwrap_or_else(|| panic!("{text}"))
    }

    fn board() -> Vec<Claim> {
        let interfaces = ip::parse_interfaces(&fixture("ip-addr.json")).unwrap_or_default();
        let named = [("br-wick".to_string(), "the home network".to_string()), ("wlx020000000a90".to_string(), "the uplink".to_string())];
        seen_claims(&interfaces, &named)
    }

    #[test]
    fn blocks_overlap_when_one_holds_the_others_network() {
        assert!(overlaps(&cidr("10.77.0.0/24"), &cidr("10.77.0.128/25")));
        assert!(overlaps(&cidr("10.0.0.0/8"), &cidr("10.77.0.1/32")));
        assert!(overlaps(&cidr("0.0.0.0/0"), &cidr("192.0.2.0/24")), "the whole internet holds everything");
        assert!(!overlaps(&cidr("10.77.0.0/24"), &cidr("10.77.1.0/24")));
        assert!(!overlaps(&cidr("10.77.0.0/24"), &cidr("::/0")), "IPv4 and IPv6 never overlap");
        assert!(overlaps(&cidr("fd12:3456:789a::/48"), &cidr("fd12:3456:789a:1::/64")));
    }

    #[test]
    fn host_bits_are_cleared_before_comparing() {
        assert_eq!(network(cidr("10.77.0.1/24")), cidr("10.77.0.0/24"));
        assert_eq!(network(cidr("255.255.255.255/31")), cidr("255.255.255.254/31"));
        assert_eq!(network(cidr("10.1.2.3/0")), cidr("0.0.0.0/0"));
        assert_eq!(network(cidr("ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff/127")).to_string(), "ffff:ffff:ffff:ffff:ffff:ffff:ffff:fffe/127");
        assert_eq!(network(cidr("fd7a:115c:a1e0::10/48")), cidr("fd7a:115c:a1e0::/48"));
    }

    #[test]
    fn the_board_has_its_home_uplink_docker_and_tailscale_blocks() {
        let claims = board();
        let has = |range: &str, words: &str| claims.iter().any(|c| c.range == cidr(range) && c.what.contains(words));
        assert!(has("10.77.0.0/24", "the home network (br-wick)"));
        assert!(has("192.168.8.0/22", "the uplink (wlx020000000a90)"));
        assert!(has("172.17.0.0/16", "a Docker bridge (docker0)"));
        assert!(has("172.18.0.0/16", "a Docker bridge (br-aee2f3cc9290)"));
        assert!(has("100.64.0.10/32", "Tailscale"));
        assert!(claims.iter().all(|c| !c.range.to_string().starts_with("fe80") && !c.range.to_string().starts_with("127.")));
    }

    #[test]
    fn a_block_inside_the_hotels_network_or_dockers_is_refused_in_words() {
        let said = conflicts(&cidr("192.168.10.0/24"), "a new home network", &board()).join(" ");
        assert!(
            said.contains("192.168.10.0/24 (a new home network) overlaps 192.168.8.0/22 used by the uplink (wlx020000000a90)"),
            "{said}"
        );
        let said = conflicts(&cidr("172.16.0.0/12"), "a tunnel", &board()).join(" ");
        assert!(said.contains("docker0") && said.contains("br-a64306831755"), "{said}");
    }

    #[test]
    fn the_shared_address_space_and_tailscales_range_are_reserved() {
        assert!(reserved(&cidr("100.100.0.0/16"), "x").join(" ").contains("RFC 6598"));
        assert!(reserved(&cidr("fd7a:115c:a1e0:ab12::/64"), "x").join(" ").contains("Tailscale's IPv6 range"));
        assert!(reserved(&cidr("10.99.0.0/24"), "x").is_empty());
        assert!(conflicts(&cidr("10.99.0.0/24"), "x", &board()).is_empty());
    }

    #[test]
    fn a_prefix_setting_reads_one_spelling_only() {
        assert_eq!(
            Prefix::parse("10.77.0.1/24").map(|p| (p.to_string(), p.network().to_string())),
            Ok(("10.77.0.1/24".into(), "10.77.0.0/24".into()))
        );
        assert_eq!(Prefix::parse("FD12:3456:789A:0::/48").map(|p| p.to_string()), Ok("fd12:3456:789a::/48".into()));
        for bad in [
            "010.0.0.1/24",
            "10.1/8",
            "0x0a.0.0.1/8",
            "10.0.0.1 /24",
            "10.0.0.1/33",
            "10.0.0.1/-1",
            "::ffff:192.168.1.1/120",
            "fe80::1%eth0/64",
            "1.2.3.4.5/8",
            "256.1.1.1/8",
            "10.0.0.1",
        ] {
            assert!(Prefix::parse(bad).is_err(), "{bad}");
        }
        assert!(serde_json::from_str::<Prefix>("\"10.0.0.1/33\"").is_err(), "a hand-edited file cannot carry a bad block");
    }

    #[test]
    fn the_first_and_last_address_of_a_network_are_not_hosts() {
        let host = |t: &str| Prefix::parse(t).map(|p| p.is_usable_host()).unwrap_or(false);
        assert!(host("10.77.0.1/24") && !host("10.77.0.0/24") && !host("10.77.0.255/24"));
        assert!(host("10.0.0.0/31") && host("10.0.0.1/32"), "point-to-point and single addresses have no network or broadcast");
    }

    #[test]
    fn private_ranges_are_rfc_1918_only() {
        assert!(is_private_v4("10.77.0.1".parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))));
        assert!(is_private_v4("172.31.255.1".parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))));
        assert!(!is_private_v4("172.32.0.1".parse().unwrap_or(IpAddr::from([10, 0, 0, 1]))));
        assert!(!is_private_v4("100.64.0.1".parse().unwrap_or(IpAddr::from([10, 0, 0, 1]))));
        let at = |text: &str| text.parse().unwrap_or(IpAddr::from([0, 0, 0, 0]));
        assert!(is_behind_another_nat(at("192.168.10.212")), "the board's hotel address");
        assert!(is_behind_another_nat(at("100.72.1.1")), "carrier-grade NAT");
        assert!(!is_behind_another_nat(at("203.0.113.7")));
    }
}
