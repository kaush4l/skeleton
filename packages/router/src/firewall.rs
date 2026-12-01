//! Words the firewall jobs share: connection names, door numbers, and which
//! addresses are not the internet.
//!
//! In plain words: a firewall rule says things like "a knock on door 443
//! from the uplink may come in", or "guests may not reach 10.0.0.0/8". The
//! gatekeeper, door forwarding, address sharing, access rules, usage and
//! the guest network all write such rules into nftables files. Every value
//! that lands in one of those files comes through a type in this file, and
//! each type refuses anything that could start a new word, a new rule or a
//! new line: a connection name is a Linux interface name ([`IfName`], the
//! one checked type for it, in `net.rs`), a door is a number from 1 to
//! 65535, a protocol is `tcp` or `udp`. Inside an nftables file a name is
//! always written in double quotes, which it can never contain.
//!
//! Expert terms: interface names (`IFNAMSIZ`), transport ports (TCP and
//! UDP, 1 to 65535; port 0 is reserved), port ranges, the special-purpose
//! address registries (RFC 6890, with RFC 1918 private and RFC 6598 shared
//! address space), and "double NAT" (the uplink itself has a private
//! address, so the internet cannot knock on the router at all).
//!
//! Nothing here reads or changes the machine.

use std::fmt;
use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use crate::net::{parse_port, Cidr, IfName};
use crate::programs::ip::{Interface, Route};
use crate::programs::nft::Ruleset;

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

/// IPv6 sources that can never start a conversation from the internet
/// (RFC 6890 registry, RFC 6092 REC-3 and REC-6): loopback, IPv4 written as
/// IPv6, unique local addresses and group (multicast) addresses. Link-local
/// sources are left out: neighbour discovery and DHCPv6 on the uplink's
/// own link need them.
pub const NEVER_FROM_THE_INTERNET_V6: &[(&str, &str)] = &[
    ("::1/128", "this machine itself (loopback, RFC 4291)"),
    ("::ffff:0:0/96", "IPv4 addresses written as IPv6 (RFC 4291)"),
    ("fc00::/7", "unique local (RFC 4193)"),
    ("ff00::/8", "group addresses (multicast, RFC 4291)"),
];

/// Unique local IPv6 addresses (RFC 4193): a home's private IPv6 street,
/// which never crosses to the internet (RFC 6092 REC-7, RFC 7084 ULA-4).
pub const UNIQUE_LOCAL_V6: &str = "fc00::/7";

/// Is this a tunnel's interface by its name: Tailscale's (`tailscale0`) or
/// a WireGuard one (`wg0`, `wg-office`)? Used where a road out through a
/// tunnel must not be taken for an uplink.
pub fn is_tunnel_interface(name: &str) -> bool {
    name.starts_with("tailscale") || name.starts_with("wg")
}

/// Every interface a road to the internet leaves through now, in any
/// routing table: a unicast default route's device, or each device of a
/// default route over several uplinks. The main table holds the uplink in
/// use; a second uplink waiting as a spare (a higher cost) or one with a
/// table of its own (load balancing's per-uplink tables) is here too, so a
/// job that follows this list follows failover (round-2 judging, NW-02).
pub fn roads_out(routes: &[Route]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let defaults = routes.iter().filter(|r| r.dst == "default" && r.kind() == "unicast");
    for dev in defaults.flat_map(|r| r.dev.iter().chain(r.nexthops.iter().filter_map(|h| h.dev.as_ref()))) {
        if crate::net::is_interface_name(dev) && dev != "lo" && !out.contains(dev) {
            out.push(dev.clone());
        }
    }
    out
}

/// The networks on these interfaces, as network addresses
/// (`10.77.0.0/24`), for one family (`inet` or `inet6`). Loopback and
/// IPv6 link-local addresses are left out: they never cross a router.
pub fn networks_on(interfaces: &[Interface], names: &[&str], family: &str) -> Vec<Cidr> {
    let link_local = Cidr::parse("fe80::/10");
    let mut out: Vec<Cidr> = Vec::new();
    for interface in interfaces.iter().filter(|i| names.contains(&i.ifname.as_str())) {
        for address in interface.addr_info.iter().filter(|a| a.family == family) {
            let Some(cidr) = Cidr::parse(&format!("{}/{}", address.local, address.prefixlen)) else { continue };
            let network = crate::address_plan::network(cidr);
            if !network.address.is_loopback() && !link_local.is_some_and(|ll| ll.contains(network.address)) && !out.contains(&network) {
                out.push(network);
            }
        }
    }
    out
}

/// A road at least this wide (a shorter prefix) reaches most of the
/// internet, so it is never a network behind a home device: more than one
/// /8 of IPv4, or more than one /16 of IPv6 (the road map counts the same
/// widths as roads to the internet).
pub const WIDEST_BEHIND_V4: u8 = 8;
pub const WIDEST_BEHIND_V6: u8 = 16;

/// Who made a road the owner added on the Road map: it runs
/// `ip route replace … proto static`, and `ip -j route` reads it back so.
pub const OWNERS_ROAD: &str = "static";

/// The networks behind a device on these connections, for one family: each
/// road the owner added on the Road map (`proto static`, the main table)
/// that leaves through one of them, as a network (`192.168.50.0/24`). A
/// network behind a home device (a lab router, a second router in router
/// mode) is inside only because the owner said so: a road the kernel, DHCP
/// or a VPN made is never one, nor is a road wide enough to be a road to
/// the internet (networking NET-24).
pub fn networks_behind(routes: &[Route], connections: &[&str], ipv6: bool) -> Vec<Cidr> {
    let widest = if ipv6 { WIDEST_BEHIND_V6 } else { WIDEST_BEHIND_V4 };
    let mut out: Vec<Cidr> = Vec::new();
    let owners = routes.iter().filter(|r| r.ipv6 == ipv6 && r.kind() == "unicast" && r.table() == "main");
    for route in owners.filter(|r| r.protocol.as_deref() == Some(OWNERS_ROAD)) {
        if !route.dev.as_deref().is_some_and(|d| connections.contains(&d)) {
            continue;
        }
        let Some(network) = Cidr::parse(&route.dst).map(crate::address_plan::network) else { continue };
        if network.prefix >= widest && !out.contains(&network) {
            out.push(network);
        }
    }
    out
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
        let (first, last) = match text.split_once('-') {
            Some((a, b)) => (parse_port(a)?, parse_port(b)?),
            None => {
                let n = parse_port(text)?;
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

/// The router's guard table: `table inet wick_gatekeeper`, the
/// gatekeeper's own. Jobs that must know whether the router is guarded
/// (the IPv6 job before it hands out addresses, wickd at boot) read the
/// running rules for it: a machine fact (architecture A23), never the
/// gatekeeper's settings.
pub const GUARD_TABLE: &str = "wick_gatekeeper";

/// Does wick's guard run now, turning away what no rule lets in, for IPv4
/// and IPv6 alike? Yes when `table inet wick_gatekeeper` is loaded with an
/// `input` and a `forward` base chain whose policy is drop (one `inet`
/// table holds both families, so IPv6 is guarded exactly when IPv4 is).
pub fn guards_inbound(ruleset: &Ruleset) -> bool {
    let drops = |hook: &str| {
        ruleset
            .chains
            .iter()
            .any(|c| c.family == "inet" && c.table == GUARD_TABLE && c.hook.as_deref() == Some(hook) && c.policy.as_deref() == Some("drop"))
    };
    ruleset.has_table("inet", GUARD_TABLE) && drops("input") && drops("forward")
}

/// The bits of a packet's mark that Tailscale uses (its `fwmark` rules
/// 5210 to 5270 match `0x80000/0xff0000`): never wick's.
pub const TAILSCALE_MARK_MASK: u32 = 0x00ff_0000;

/// The bits of a packet's mark (`meta mark`, and the connection's
/// `ct mark`) that wick may use: the top byte. In plain words: a mark is a
/// small number stuck on a packet so a later rule, or the road map, can
/// treat it differently. Other programs use marks too, so wick keeps to
/// its own bits, clear of Tailscale's ([`TAILSCALE_MARK_MASK`]). Every
/// mark wick sets or matches is one of [`WICK_MARKS`], named here and
/// nowhere else; a test reads every job's code and fails on a mark of its
/// own, a mark outside this mask, or two marks that share a bit
/// (architecture O17, A84; integration of round 3).
///
/// | bits         | name    | who sets it                                  |
/// |--------------|---------|----------------------------------------------|
/// | `0x07000000` | road    | gatekeeper's marks chain, read by road rules |
/// | `0x08000000` | pinhole | door forwarding (IPv6), read by gatekeeper   |
/// | `0xf0000000` | arrival | load balancing (`ct mark`, replies' road)    |
pub const WICK_MARK_MASK: u32 = 0xff00_0000;

/// The bits of [`WICK_MARK_MASK`] that say which road a packet takes
/// (road rules: "games on line 2", "only the TV through the tunnel"). The
/// value is a [`RoadMark`] from 1 to 7 shifted into these bits.
pub const ROAD_MARK_MASK: u32 = 0x0700_0000;

/// The words that mark a door the owner opened on the router itself: the
/// gatekeeper writes them as the start of that door's rule comment in its
/// `input` chain (`a door you opened: tcp 443`), and hosting reads them from
/// the running rules (a machine fact, A23) to know whether the router can
/// answer for its public name (K-78).
pub const OPENED_DOOR: &str = "a door you opened";

/// The one bit that says "the owner opened a door for this" on an IPv6
/// connection that is not address-shared (a pinhole: door forwarding sets
/// it on the connection, the gatekeeper's forward chain lets such
/// connections through). IPv4 forwarded doors need no mark: the
/// gatekeeper already lets through what door forwarding rewrote.
pub const PINHOLE_MARK: u32 = 0x0800_0000;

/// The connection-mark bits that say which uplink a conversation arrived
/// by (load balancing's arrival marks, round-3 NW3-10): the uplink's place
/// in the list plus one (`0x10000000` for the first), kept on the
/// connection and copied to the packets of its replies, so they leave by
/// the same uplink.
pub const ARRIVAL_MARK_MASK: u32 = 0xf000_0000;

/// Every mark wick uses, by name, with its bits. Together they fill
/// [`WICK_MARK_MASK`] and none shares a bit with another.
pub const WICK_MARKS: [(&str, u32); 3] = [("road", ROAD_MARK_MASK), ("pinhole", PINHOLE_MARK), ("arrival", ARRIVAL_MARK_MASK)];

/// Which road a marked packet takes: 1 to 7 (0 means "no road chosen").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct RoadMark(u8);

impl RoadMark {
    /// The highest road number that fits in [`ROAD_MARK_MASK`].
    pub const MOST: u8 = 7;

    /// The mark value as nftables and `ip rule` write it (`0x01000000`).
    pub fn value(self) -> u32 {
        u32::from(self.0) << ROAD_MARK_MASK.trailing_zeros()
    }

    /// `0x01000000/0x07000000`: how `ip rule ... fwmark` matches it.
    pub fn with_mask(self) -> String {
        format!("{:#010x}/{:#010x}", self.value(), ROAD_MARK_MASK)
    }
}

impl TryFrom<u8> for RoadMark {
    type Error = String;
    fn try_from(n: u8) -> Result<Self, String> {
        if (1..=Self::MOST).contains(&n) {
            Ok(RoadMark(n))
        } else {
            Err(format!("A road mark is a number from 1 to {}, not {n}.", Self::MOST))
        }
    }
}

impl From<RoadMark> for u8 {
    fn from(mark: RoadMark) -> u8 {
        mark.0
    }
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
    fn roads_out_follow_every_default_route_in_every_table_and_each_shared_hop() {
        let routes = ip::parse_routes(
            r#"[{"dst":"default","gateway":"192.168.8.1","dev":"wlx020000000a90","metric":100,"flags":[]},
                {"dst":"default","gateway":"198.51.100.1","dev":"end0","metric":200,"flags":[]},
                {"dst":"default","gateway":"203.0.113.1","dev":"enx020000000e70","table":"201","flags":[]},
                {"dst":"default","protocol":"static","metric":50,"flags":[],"nexthops":[{"gateway":"192.168.8.1","dev":"wlx020000000a90","weight":1}]},
                {"dst":"10.77.0.0/24","dev":"br-wick","flags":[]},
                {"dst":"default","dev":"lo","table":"local","type":"unreachable","flags":[]}]"#,
            false,
        )
        .unwrap_or_default();
        assert_eq!(roads_out(&routes), ["wlx020000000a90", "end0", "enx020000000e70"]);
    }

    #[test]
    fn the_networks_on_an_interface_are_written_as_networks_without_link_local() {
        let interfaces = ip::parse_interfaces(&fixture("ip-addr.json")).unwrap_or_default();
        let shown = |c: Vec<Cidr>| c.iter().map(Cidr::to_string).collect::<Vec<_>>();
        assert_eq!(shown(networks_on(&interfaces, &["wlx020000000a90"], "inet")), ["192.168.8.0/22"]);
        assert!(networks_on(&interfaces, &["wlx020000000a90"], "inet6").is_empty(), "only a link-local address there");
        assert_eq!(shown(networks_on(&interfaces, &["br-wick", "lo"], "inet")), ["10.77.0.0/24"]);
    }

    #[test]
    fn the_guard_is_up_only_with_its_table_dropping_in_and_through() {
        let board = crate::programs::nft::parse_ruleset(&fixture("nft-ruleset.json")).unwrap_or_default();
        assert!(!guards_inbound(&board), "the board runs no gatekeeper");
        let guarded = crate::programs::nft::parse_ruleset(
            r#"{"nftables": [{"table": {"family": "inet", "name": "wick_gatekeeper"}},
                {"chain": {"family": "inet", "table": "wick_gatekeeper", "name": "input", "type": "filter", "hook": "input", "prio": 0, "policy": "drop"}},
                {"chain": {"family": "inet", "table": "wick_gatekeeper", "name": "forward", "type": "filter", "hook": "forward", "prio": 0, "policy": "drop"}}]}"#,
        )
        .unwrap_or_default();
        assert!(guards_inbound(&guarded));
        let mut open = guarded.clone();
        open.chains[1].policy = Some("accept".into());
        assert!(!guards_inbound(&open), "a forward chain that lets everything through guards nothing");
    }

    #[test]
    fn a_connection_name_is_a_plain_interface_name() {
        assert!(IfName::parse("br-wick").is_ok());
        for bad in ["", "-x", "a b", "br\"x", "a;b", "much-too-long-name", "../x"] {
            assert!(IfName::parse(bad).is_err(), "{bad:?}");
        }
        assert!(serde_json::from_str::<IfName>("\"br wick\"").is_err(), "a hand-edited file cannot carry a bad name");
    }

    /// K-78: the words that mark a door the owner opened on the router are
    /// written once, here; the gatekeeper writes them and hosting reads
    /// them, each through [`OPENED_DOOR`].
    #[test]
    fn the_words_for_a_door_you_opened_are_written_only_here() {
        let quoted = ["\"a door", " you opened"].concat();
        let elsewhere: Vec<String> = production_code()
            .into_iter()
            .filter(|(name, code)| !name.ends_with("/firewall.rs") && code.contains(&quoted))
            .map(|(name, _)| name)
            .collect();
        assert!(elsewhere.is_empty(), "name it firewall::OPENED_DOOR instead: {elsewhere:?}");
    }

    /// Every `.rs` file under `src/`, with its code up to its tests.
    fn production_code() -> Vec<(String, String)> {
        let mut found = Vec::new();
        let mut folders = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                let path = entry.path();
                let name = path.display().to_string();
                if path.is_dir() {
                    folders.push(path);
                } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
                    let text = std::fs::read_to_string(&path).unwrap_or_default();
                    let code = text.split("#[cfg(test)]").next().unwrap_or_default().to_string();
                    found.push((name, code));
                }
            }
        }
        found
    }

    /// Mark bits (integration of round 3): every mark a job sets or
    /// matches is one of [`WICK_MARKS`]. This reads the code of every file
    /// and fails on a number-valued mark constant declared anywhere but
    /// here, a mark mask by a name that is not one of these, or a mark
    /// written as a number in a rule instead of through these constants.
    #[test]
    fn every_mark_any_job_uses_is_one_of_wicks_named_marks_inside_its_mask() {
        let known = ["TAILSCALE_MARK_MASK", "WICK_MARK_MASK", "ROAD_MARK_MASK", "PINHOLE_MARK", "ARRIVAL_MARK_MASK", "WICK_MARKS"];
        let rule_with_a_mark = |line: &str| ["meta mark", "ct mark", "fwmark", "mark set"].iter().any(|m| line.contains(m));
        let hex_number = |line: &str| line.match_indices("0x").any(|(at, _)| line[at + 2..].starts_with(|c: char| c.is_ascii_hexdigit()));
        let mut used = std::collections::BTreeSet::new();
        let files = production_code();
        assert!(files.len() > 100, "the walk found the code: {}", files.len());
        for (path, code) in &files {
            let here = path.ends_with("/firewall.rs");
            for line in code.lines().map(str::trim).filter(|l| !l.starts_with("//")) {
                let words: Vec<&str> = line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|w| !w.is_empty()).collect();
                if !here && (line.starts_with("pub const") || line.starts_with("const")) {
                    let is_mark = words.get(if line.starts_with("pub") { 2 } else { 1 }).is_some_and(|name| name.contains("MARK"));
                    assert!(!(is_mark && line.contains(": u32")), "{path}: a mark of its own; name it in firewall.rs: {line}");
                }
                for word in words.iter().filter(|w| w.ends_with("_MARK_MASK") || **w == "PINHOLE_MARK" || **w == "WICK_MARKS") {
                    assert!(known.contains(word), "{path}: {word} is not one of wick's named marks");
                    used.insert(*word);
                }
                if !here && rule_with_a_mark(line) {
                    assert!(!hex_number(line), "{path}: a mark written as a number; use firewall.rs's constants: {line}");
                }
            }
        }
        for (name, _) in WICK_MARKS {
            let constant = known.iter().find(|k| k.starts_with(&name.to_uppercase())).copied().unwrap_or_default();
            assert!(used.contains(constant), "{name} ({constant}) is named but no code uses it");
        }
    }

    #[test]
    fn wicks_mark_bits_stay_clear_of_tailscales_and_hold_every_road() {
        assert_eq!(WICK_MARK_MASK & TAILSCALE_MARK_MASK, 0);
        assert_eq!(WICK_MARKS.iter().fold(0, |all, (_, bits)| all | bits), WICK_MARK_MASK, "the named marks fill wick's mask");
        for (i, (name, bits)) in WICK_MARKS.iter().enumerate() {
            assert_ne!(*bits, 0, "{name}");
            assert_eq!(bits & !WICK_MARK_MASK, 0, "{name} stays inside wick's mask");
            for (other, other_bits) in &WICK_MARKS[i + 1..] {
                assert_eq!(bits & other_bits, 0, "{name} and {other} share no bit");
            }
        }
        for n in 1..=RoadMark::MOST {
            let mark = RoadMark::try_from(n).map(RoadMark::value).unwrap_or_default();
            assert_eq!(mark & !ROAD_MARK_MASK, 0, "road {n} leaves its bits");
            assert_ne!(mark, 0);
        }
        assert_eq!(RoadMark::try_from(1).map(RoadMark::with_mask), Ok("0x01000000/0x07000000".into()));
        assert!(RoadMark::try_from(0).is_err() && RoadMark::try_from(8).is_err());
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
    fn the_boards_uplink_is_the_hotel_wifi() {
        let routes = ip::parse_routes(&fixture("ip4-route-all.json"), false).unwrap_or_default();
        assert_eq!(ip::uplinks(&routes), ["wlx020000000a90"]);
    }

    #[test]
    fn an_address_is_found_on_its_interface_even_written_as_ipv6() {
        let interfaces = ip::parse_interfaces(&fixture("ip-addr.json")).unwrap_or_default();
        let at = |text: &str| interface_holding(&interfaces, text.parse().unwrap_or(IpAddr::from([0, 0, 0, 0])));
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
}
