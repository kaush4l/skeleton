//! Words the firewall jobs share: connection names, door numbers, and which
//! addresses are not the internet.
//!
//! In plain words: a firewall rule says things like "a knock on door 443
//! from the uplink may come in", or "guests may not reach 10.0.0.0/8". The
//! gatekeeper, door forwarding, address sharing, access rules, usage and
//! the guest network all write such rules into nftables files. Every value
//! that lands in one of those files comes through a type in this file, and
//! each type refuses anything that could start a new word, a new rule or a
//! new line: a connection name is a Linux interface name, a door is a
//! number from 1 to 65535, a protocol is `tcp` or `udp`.
//!
//! Expert terms: interface names (`IFNAMSIZ`), transport ports (TCP and
//! UDP, 1 to 65535; port 0 is reserved), port ranges, the special-purpose
//! address registries (RFC 6890, with RFC 1918 private and RFC 6598 shared
//! address space), and "double NAT" (the uplink itself has a private
//! address, so the internet cannot knock on the router at all).
//!
//! Nothing here reads or changes the machine.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr};

use serde::{Deserialize, Serialize};

use crate::net::{is_interface_name, Cidr};
use crate::programs::ip::{Interface, Route};

/// The port sshd listens on unless told otherwise (IANA "ssh", RFC 4251).
pub const SSH_PORT: u16 = 22;

/// The ports a router's own address answers on the uplink side: DHCP
/// replies to the router as a client (RFC 2131: the client listens on UDP
/// 68) and DHCPv6 replies (RFC 9915: the client listens on UDP 546).
pub const CLIENT_REPLY_PORTS: [u16; 2] = [68, 546];

/// IPv4 ranges that are not "the internet": a device there is at home, on
/// the uplink's own network, in a container or a tunnel, or nowhere
/// (RFC 6890 registry; each line names its RFC).
pub const NOT_INTERNET_V4: &[(&str, &str)] = &[
    ("0.0.0.0/8", "\"this network\" (RFC 791)"),
    ("10.0.0.0/8", "private (RFC 1918)"),
    ("100.64.0.0/10", "shared address space: carrier-grade NAT and Tailscale (RFC 6598)"),
    ("127.0.0.0/8", "this machine itself (loopback, RFC 1122)"),
    ("169.254.0.0/16", "link-local (RFC 3927)"),
    ("172.16.0.0/12", "private (RFC 1918)"),
    ("192.168.0.0/16", "private (RFC 1918)"),
    ("224.0.0.0/4", "group addresses (multicast, RFC 5771)"),
    ("240.0.0.0/4", "reserved (RFC 1112)"),
];

/// IPv6 ranges that are not "the internet": unique local addresses
/// (RFC 4193) and link-local addresses (RFC 4291).
pub const NOT_INTERNET_V6: &[(&str, &str)] = &[("fc00::/7", "unique local (RFC 4193)"), ("fe80::/10", "link-local (RFC 4291)")];

/// A Linux interface name the owner typed (`br-wick`), checked: 1 to 15
/// letters, digits, `.`, `_`, `-` or `@`, never starting with `-`. Inside
/// an nftables file it is always written in double quotes, which it can
/// never contain.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct IfName(String);

impl IfName {
    pub fn parse(text: &str) -> Result<IfName, String> {
        if is_interface_name(text) {
            Ok(IfName(text.to_string()))
        } else {
            Err(format!("\"{text}\" is not a connection (interface) name like br-wick: 1 to 15 letters, digits, ., _, - or @."))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for IfName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for IfName {
    type Error = String;
    fn try_from(text: String) -> Result<IfName, String> {
        IfName::parse(&text)
    }
}

impl From<IfName> for String {
    fn from(name: IfName) -> String {
        name.0
    }
}

/// Read a list of connection names, separated by spaces or commas:
/// `br-wick br-lab`. Empty text is an empty list; a name twice is refused.
pub fn parse_names(text: &str) -> Result<Vec<IfName>, String> {
    let mut names: Vec<IfName> = Vec::new();
    for word in text.split(|c: char| c == ',' || c.is_whitespace()).filter(|w| !w.is_empty()) {
        let name = IfName::parse(word)?;
        if names.contains(&name) {
            return Err(format!("{name} is listed twice."));
        }
        names.push(name);
    }
    Ok(names)
}

/// The list as the form shows it: `br-wick br-lab`.
pub fn names_text(names: &[IfName]) -> String {
    names.iter().map(IfName::as_str).collect::<Vec<_>>().join(" ")
}

/// Interface names as an nftables value: `"br-wick"` for one,
/// `{ "br-wick", "br-lab" }` for more. Call only with a non-empty list.
pub fn nft_names(names: &[IfName]) -> String {
    nft_list(names.iter().map(|n| format!("\"{n}\"")).collect())
}

/// Plain strings (already checked) as an nftables value, quoted.
pub fn nft_strings(names: &[String]) -> String {
    nft_list(names.iter().map(|n| format!("\"{n}\"")).collect())
}

/// One word as itself, several as an anonymous set: `22` or `{ 22, 8088 }`.
pub fn nft_list(words: Vec<String>) -> String {
    match words.as_slice() {
        [one] => one.clone(),
        _ => format!("{{ {} }}", words.join(", ")),
    }
}

/// The longest name the owner may give a door or a rule.
pub const LABEL_MOST: usize = 32;

/// A short name the owner gives a door or a rule (`console`, `bedtime`):
/// 1 to 32 letters, digits, `-` or `_`. It ends up in a rule's comment.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Label(String);

impl Label {
    pub fn parse(text: &str) -> Result<Label, String> {
        let shaped = (1..=LABEL_MOST).contains(&text.len()) && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if shaped {
            Ok(Label(text.to_string()))
        } else {
            Err(format!("\"{text}\" is not a short name: 1 to {LABEL_MOST} letters, digits, - or _."))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Label {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for Label {
    type Error = String;
    fn try_from(text: String) -> Result<Label, String> {
        Label::parse(&text)
    }
}

impl From<Label> for String {
    fn from(label: Label) -> String {
        label.0
    }
}

/// A door: TCP or UDP port numbers, one (`443`) or a range (`3074-3076`),
/// 1 to 65535, the first not above the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Ports {
    pub first: u16,
    pub last: u16,
}

impl Ports {
    pub fn one(port: u16) -> Ports {
        Ports { first: port, last: port }
    }

    /// Read `443` or `3074-3076`.
    pub fn parse(text: &str) -> Result<Ports, String> {
        let number = |word: &str| -> Result<u16, String> {
            let shaped = !word.is_empty() && word.len() <= 5 && word.chars().all(|c| c.is_ascii_digit());
            match word.parse::<u32>() {
                Ok(n) if shaped && (1..=65_535).contains(&n) => Ok(n as u16),
                _ => Err(format!("\"{word}\" is not a door number from 1 to 65535.")),
            }
        };
        let (first, last) = match text.split_once('-') {
            Some((a, b)) => (number(a)?, number(b)?),
            None => {
                let n = number(text)?;
                (n, n)
            }
        };
        if first > last {
            return Err(format!("{text}: the first door number must not be above the last."));
        }
        Ok(Ports { first, last })
    }

    pub fn holds(&self, port: u16) -> bool {
        (self.first..=self.last).contains(&port)
    }

    pub fn overlaps(&self, other: &Ports) -> bool {
        self.first <= other.last && other.first <= self.last
    }

    pub fn is_range(&self) -> bool {
        self.first != self.last
    }
}

impl fmt::Display for Ports {
    /// `443` or `3074-3076`: the same text nftables reads.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_range() {
            write!(f, "{}-{}", self.first, self.last)
        } else {
            write!(f, "{}", self.first)
        }
    }
}

impl TryFrom<String> for Ports {
    type Error = String;
    fn try_from(text: String) -> Result<Ports, String> {
        Ports::parse(&text)
    }
}

impl From<Ports> for String {
    fn from(ports: Ports) -> String {
        ports.to_string()
    }
}

/// Which kind of knock: TCP (connections), UDP (single messages), or both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Tcp,
    Udp,
    Both,
}

impl Protocol {
    pub fn parse(text: &str) -> Result<Protocol, String> {
        match text.to_ascii_lowercase().as_str() {
            "tcp" => Ok(Protocol::Tcp),
            "udp" => Ok(Protocol::Udp),
            "both" | "tcp+udp" => Ok(Protocol::Both),
            _ => Err(format!("\"{text}\" is not tcp, udp or both.")),
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Protocol::Tcp => "tcp",
            Protocol::Udp => "udp",
            Protocol::Both => "both",
        }
    }

    /// Does this include that one (`both` includes `tcp`)?
    pub fn meets(self, other: Protocol) -> bool {
        self == other || self == Protocol::Both || other == Protocol::Both
    }

    /// The nftables match for these ports: `tcp dport 443`, or for both
    /// `meta l4proto { tcp, udp } th dport 443` (`th`: the transport header).
    pub fn nft_dport(self, ports: Ports) -> String {
        match self {
            Protocol::Tcp => format!("tcp dport {ports}"),
            Protocol::Udp => format!("udp dport {ports}"),
            Protocol::Both => format!("meta l4proto {{ tcp, udp }} th dport {ports}"),
        }
    }
}

/// Is this IPv4 address one the internet cannot reach directly: private
/// (RFC 1918) or shared by a carrier-grade NAT (RFC 6598)? An uplink with
/// only such addresses is behind someone else's NAT ("double NAT").
pub fn is_behind_another_nat(address: Ipv4Addr) -> bool {
    ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "100.64.0.0/10"]
        .iter()
        .filter_map(|range| Cidr::parse(range))
        .any(|range| range.contains(IpAddr::V4(address)))
}

/// The interfaces the roads to the internet leave by (the default routes,
/// IPv4 and IPv6), each once: what this router uses as its uplink now.
pub fn uplinks_now(routes: &[Route]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for route in routes.iter().filter(|r| r.dst == "default" && r.table() == "main" && r.kind() == "unicast") {
        if let Some(dev) = route.dev.as_ref().filter(|d| is_interface_name(d)) {
            if !out.contains(dev) {
                out.push(dev.clone());
            }
        }
    }
    out
}

/// The interface that holds this address, if any (`ip -j addr`).
pub fn interface_holding(interfaces: &[Interface], address: IpAddr) -> Option<String> {
    let address = match address {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
        v4 => v4,
    };
    interfaces.iter().find(|i| i.addr_info.iter().any(|a| a.local.parse::<IpAddr>().ok() == Some(address))).map(|i| i.ifname.clone())
}

/// Every IPv4 network on the router's interfaces, with its interface:
/// `(10.77.0.1/24, "br-wick")`. The address part is the router's own.
pub fn ipv4_networks(interfaces: &[Interface]) -> Vec<(Cidr, String)> {
    interfaces
        .iter()
        .flat_map(|i| i.addr_info.iter().filter(|a| a.family == "inet").map(move |a| (a, &i.ifname)))
        .filter_map(|(a, name)| Some((Cidr::parse(&format!("{}/{}", a.local, a.prefixlen))?, name.clone())))
        .collect()
}

/// Every address the router itself holds.
pub fn own_addresses(interfaces: &[Interface]) -> Vec<IpAddr> {
    interfaces.iter().flat_map(|i| &i.addr_info).filter_map(|a| a.local.parse().ok()).collect()
}

/// Do two IPv4 networks share any address?
pub fn overlap(a: Cidr, b: Cidr) -> bool {
    match (a.ipv4_bounds(), b.ipv4_bounds()) {
        (Some((a1, a2)), Some((b1, b2))) => a1 <= b2 && b1 <= a2,
        _ => false,
    }
}

/// A number of bytes as people read it: `1.2 GB`, `950 kB` (powers of
/// 1000, as network speeds and disk makers count).
pub fn amount(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["kB", "MB", "GB", "TB", "PB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = "B";
    for next in UNITS {
        if value < 1000.0 {
            break;
        }
        value /= 1000.0;
        unit = next;
    }
    format!("{value:.1} {unit}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::{fixture, ip};

    #[test]
    fn a_connection_name_is_a_plain_interface_name() {
        assert!(IfName::parse("br-wick").is_ok());
        for bad in ["", "-x", "a b", "br\"x", "a;b", "much-too-long-name", "../x"] {
            assert!(IfName::parse(bad).is_err(), "{bad:?}");
        }
        assert!(serde_json::from_str::<IfName>("\"br wick\"").is_err(), "a hand-edited file cannot carry a bad name");
    }

    #[test]
    fn a_list_of_names_reads_spaces_and_commas_and_refuses_doubles() {
        let names = parse_names("br-wick, br-lab  tailscale0").unwrap_or_default();
        assert_eq!(names_text(&names), "br-wick br-lab tailscale0");
        assert!(parse_names("br-wick br-wick").is_err_and(|e| e.contains("twice")));
        assert_eq!(parse_names("  ").map(|n| n.len()), Ok(0));
        assert_eq!(nft_names(&names), "{ \"br-wick\", \"br-lab\", \"tailscale0\" }");
    }

    #[test]
    fn doors_are_one_to_65535_and_ranges_go_upwards() {
        assert_eq!(Ports::parse("443").map(|p| p.to_string()), Ok("443".into()));
        assert_eq!(Ports::parse("3074-3076").map(|p| p.to_string()), Ok("3074-3076".into()));
        for bad in ["0", "65536", "80-79", "-1", "+80", "8 0", "80-", "1e3", "443\naccept", "000443"] {
            assert!(Ports::parse(bad).is_err(), "{bad:?}");
        }
        assert!(Ports::one(80).overlaps(&Ports { first: 79, last: 81 }));
        assert!(!Ports::one(80).overlaps(&Ports::one(81)));
    }

    #[test]
    fn protocols_are_tcp_udp_or_both() {
        assert_eq!(Protocol::parse("TCP"), Ok(Protocol::Tcp));
        assert!(Protocol::parse("icmp").is_err());
        assert_eq!(Protocol::Both.nft_dport(Ports::one(53)), "meta l4proto { tcp, udp } th dport 53");
        assert!(Protocol::Both.meets(Protocol::Udp) && !Protocol::Tcp.meets(Protocol::Udp));
    }

    #[test]
    fn the_boards_hotel_address_is_behind_another_nat() {
        assert!(is_behind_another_nat(Ipv4Addr::new(192, 168, 10, 212)));
        assert!(is_behind_another_nat(Ipv4Addr::new(100, 72, 1, 1)), "carrier-grade NAT");
        assert!(!is_behind_another_nat(Ipv4Addr::new(203, 0, 113, 7)));
    }

    #[test]
    fn the_boards_uplink_is_the_hotel_wifi() {
        let routes = ip::parse_routes(&fixture("ip4-route-all.json"), false).unwrap_or_default();
        assert_eq!(uplinks_now(&routes), ["wlx020000000a90"]);
    }

    #[test]
    fn an_address_is_found_on_its_interface_even_written_as_ipv6() {
        let interfaces = ip::parse_interfaces(&fixture("ip-addr.json")).unwrap_or_default();
        let at = |text: &str| interface_holding(&interfaces, text.parse().unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)));
        assert_eq!(at("10.77.0.1").as_deref(), Some("br-wick"));
        assert_eq!(at("::ffff:10.77.0.1").as_deref(), Some("br-wick"));
        assert_eq!(at("100.64.0.10").as_deref(), Some("tailscale0"));
        assert_eq!(at("10.77.0.9"), None);
    }

    #[test]
    fn amounts_read_like_people_say_them() {
        assert_eq!(amount(950), "950 B");
        assert_eq!(amount(2_941_710), "2.9 MB");
        assert_eq!(amount(318_849_442_341), "318.8 GB");
    }

    #[test]
    fn networks_that_share_an_address_overlap() {
        let net = |t: &str| Cidr::parse(t).unwrap_or(Cidr { address: IpAddr::V4(Ipv4Addr::UNSPECIFIED), prefix: 32 });
        assert!(overlap(net("10.77.0.1/24"), net("10.77.0.128/25")));
        assert!(!overlap(net("10.77.0.1/24"), net("10.78.0.1/24")));
    }
}
