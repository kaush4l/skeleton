//! The home network job: the private street every home device lives on.
//!
//! In plain words: the router joins its cable ports and its home Wi-Fi into
//! one neighbourhood, so a laptop on Wi-Fi and a printer on a cable can talk
//! as if they shared one switch. The router has its own house number on that
//! street (10.77.0.1 on the board), and the street's size says how many
//! houses fit (a /24 holds 254: the router and 253 more). Every device gets its number from the
//! router (the address pool page), so changing the router's number moves
//! the whole street: everyone drops and must ask again.
//!
//! This file is the **job**: settings (the router's address with the
//! network's size, spanning tree), the form, the checks and the page. One way
//! does it today, [`nm_bridge`]: a NetworkManager bridge profile in shared
//! mode (`wick-lan`, bridge `br-wick`).
//!
//! Expert terms: the LAN, a Linux bridge (an IEEE 802.1D/802.1Q learning
//! bridge) with the router's address on the bridge device, a private IPv4
//! subnet (RFC 1918), spanning tree (STP). The address plan's overlap check
//! (`crate::address_plan`, docs/standard.md N-04) runs here first: the home
//! network may not share a single address with the uplink, Docker's bridges,
//! Tailscale (`100.64.0.0/10`) or a tunnel.
//!
//! What is read: the home profile's fields, `ip -j addr` (the bridge, its
//! ports, every other network), the IPv4 routes (which one is the uplink),
//! `iw dev` and NetworkManager's device list
//! (what each port is), and the address pool's fixed-address file (so a new
//! address does not strand the fixed addresses). What Apply does is the
//! way's: change the profile, bring it up again, restart the access points;
//! undo does the same with the values that were read. Always high impact.

pub mod nm_bridge;

use std::net::{IpAddr, Ipv4Addr};

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Node, Parameter, Problem, Status, Tuning};

use crate::address_plan::{self, Claim, Prefix};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "home-network",
    title: "Home network",
    expert: "LAN: Linux bridge with the router's address, private IPv4 subnet (RFC 1918), spanning tree",
    summary: "The private network behind the router; every home device is on it.",
    parameters: &[WIDEST_HOME],
    guide: include_str!("../../../../../docs/manual/home-network.md"),
    source: file!(),
    wickd: wick_core::FromWickd::NOTHING,
};

pub const WIDEST_HOME: Parameter = Parameter {
    key: "widest_home_prefix",
    label: "Widest home network",
    help: "The largest home network this page accepts, as a prefix length: 16 allows up to 65,534 devices. Wider networks overlap other networks easily and slow every broadcast.",
    unit: "prefix length",
    default: 16,
    min: 8,
    max: 24,
};

/// The narrowest home network: a /30 holds the router and one device; the
/// address pool needs at least that.
pub const NARROWEST_HOME: u8 = 30;

pub struct HomeNetwork;

/// What the owner wants. Stored as `home-network.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The router's own address with the network's size: `10.77.0.1/24`.
    pub address: Option<Prefix>,
    /// Spanning tree: switch off one path when cables make a loop. Costs
    /// about 30 s at every link-up while it listens (2 x 15 s forward delay).
    pub spanning_tree: bool,
    #[serde(default)]
    pub tuning: Tuning,
}

/// One port of the bridge.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Member {
    pub interface: String,
    /// "Wi-Fi access point", "cable port", or what NetworkManager calls it.
    pub kind: String,
    /// The kernel's state: "UP", "DOWN"...
    pub state: String,
}

/// What the home network is doing now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The bridge (`br-wick`) and its profile (`wick-lan`).
    pub bridge: Option<String>,
    pub profile: Option<String>,
    /// The router's address on it, with the size.
    pub address: Option<Prefix>,
    /// How NetworkManager runs it: "shared" hands out addresses and names.
    pub method: Option<String>,
    pub spanning_tree: Option<bool>,
    pub members: Vec<Member>,
    /// Every other address block on the machine.
    pub claims: Vec<Claim>,
    /// Fixed addresses the address pool gives out now (its file).
    pub fixed_addresses: Vec<Ipv4Addr>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Job for HomeNetwork {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let mut fields = vec![
            Field::new(
                "address",
                "Router address and network size",
                "LAN IPv4 address with prefix length (RFC 1918 subnet)",
                "The router's own address at home with the size of the home network, like 10.77.0.1/24 (room for 253 devices besides the router). Changing it drops every device.",
                FieldKind::Text { max_len: 18 },
                s.address.map(|a| a.to_string()).unwrap_or_default(),
            ),
            Field::new(
                "spanning_tree",
                "Protect against cable loops",
                "Spanning Tree Protocol (STP, IEEE 802.1D)",
                "When on, the router switches off one path if cables make a loop. It makes every port wait about 30 s before it carries anything, which can make devices give up asking for an address. Leave off unless you plug switches into each other.",
                FieldKind::Toggle,
                if s.spanning_tree { "on" } else { "off" },
            ),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(text) = changes.get("address").map(str::trim) {
            match Prefix::parse(text) {
                Ok(address) => s.address = Some(address),
                Err(why) => problems.push(Problem::about("address", why)),
            }
        }
        if let Some(on) = changes.get("spanning_tree") {
            s.spanning_tree = on == "on";
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        check(settings, seen)
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }
}

/// Rules for every way: a private IPv4 address that one machine may have,
/// a sensible size, no overlap with any other network, and room for the
/// address pool's fixed addresses.
fn check(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let problem = |says: String| Problem::about("address", says);
    let Some(address) = s.address else {
        return vec![problem("The home network needs the router's address with its size, like 10.77.0.1/24.".into())];
    };
    let IpAddr::V4(own) = address.address() else {
        return vec![problem("The router's home address must be IPv4 here; IPv6 at home is the next-generation addresses page.".into())];
    };
    let mut problems = Vec::new();
    let widest = s.tuning.get(&WIDEST_HOME);
    if i64::from(address.length()) < widest || address.length() > NARROWEST_HOME {
        problems.push(problem(format!(
            "The home network's size must be from /{widest} to /{NARROWEST_HOME}; {address} is /{}.",
            address.length()
        )));
    } else if !address.is_usable_host() {
        problems.push(problem(format!("{own} is the first or last address of {}, which no machine may have; the router is usually the first usable one (like 10.77.0.1).", address.network())));
    }
    if !address_plan::is_private_v4(IpAddr::V4(own)) {
        problems.push(problem(format!("{own} is not a private address. A home network uses 10.0.0.0/8, 172.16.0.0/12 or 192.168.0.0/16 (RFC 1918), so it never hides a real place on the internet.")));
    }
    let others: Vec<Claim> = seen.claims.iter().filter(|c| c.interface.is_none() || c.interface != seen.bridge).cloned().collect();
    let clashes = address_plan::reserved(&address.cidr(), "the home network").into_iter().chain(address_plan::conflicts(
        &address.cidr(),
        "the home network",
        &others,
    ));
    problems.extend(
        clashes.map(|clash| problem(format!("{clash} Two networks cannot share addresses; choose another range, like 10.78.0.1/24."))),
    );
    let stranded: Vec<String> =
        seen.fixed_addresses.iter().filter(|f| !address.network().contains(IpAddr::V4(**f))).map(Ipv4Addr::to_string).collect();
    if !stranded.is_empty() {
        problems.push(problem(format!(
            "The address pool gives fixed addresses outside {}: {}. Change or remove them on the address pool page first, or they stop working.",
            address.network(),
            stranded.join(", ")
        )));
    }
    problems
}

/// How many devices fit: every address but the network's, the broadcast and
/// the router's own.
fn room(address: &Prefix) -> u64 {
    let host_bits = 32 - u32::from(address.length());
    (1u64 << host_bits).saturating_sub(3)
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let unknown = || "unknown".to_string();
    let address = seen.address.or(s.address);
    let rows = vec![
        ("Bridge", "LAN bridge device", seen.bridge.clone().unwrap_or_else(unknown)),
        ("Profile", "NetworkManager connection", seen.profile.clone().unwrap_or_else(unknown)),
        ("Router's address", "LAN IPv4 address", seen.address.map(|a| a.address().to_string()).unwrap_or_else(unknown)),
        ("Network", "subnet", address.map(|a| a.network().to_string()).unwrap_or_else(unknown)),
        ("Room for", "usable host addresses", address.map(|a| format!("{} devices", room(&a))).unwrap_or_else(unknown)),
        (
            "Run as",
            "IPv4 method",
            match seen.method.as_deref() {
                Some("shared") => "shared: NetworkManager hands out addresses and names, and shares the uplink".to_string(),
                Some(other) => other.to_string(),
                None => unknown(),
            },
        ),
        (
            "Cable loop protection",
            "spanning tree (STP)",
            seen.spanning_tree.map_or_else(unknown, |on| if on { "on".into() } else { "off".into() }),
        ),
    ];
    let rows = rows.into_iter().map(|(plain, expert, value)| vec![Node::body(plain), Node::muted(expert), Node::body(value)]).collect();
    let columns = vec![ColumnName::new("what", "setting"), ColumnName::new("expert term", "term"), ColumnName::new("now", "value")];
    let mut now =
        vec![Node::heading("The home network now"), Node::Table { columns, rows }, Node::muted(format!("Read from: {}.", seen.source))];
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let mut members = vec![Node::heading("What is joined into it")];
    if seen.members.is_empty() {
        members.push(Node::muted("No ports are in the bridge now."));
    } else {
        let rows = seen
            .members
            .iter()
            .map(|m| vec![Node::code(m.interface.clone()), Node::body(m.kind.clone()), Node::body(m.state.clone())])
            .collect();
        let columns =
            vec![ColumnName::new("port", "bridge port"), ColumnName::new("what it is", "type"), ColumnName::new("state", "operstate")];
        members.push(Node::Table { columns, rows });
    }
    members.push(Node::muted("Adding or removing ports from this page is not written yet."));
    let mut others = vec![Node::heading("Other networks on this router")];
    let shown: Vec<&Claim> = seen.claims.iter().filter(|c| c.interface != seen.bridge).collect();
    if shown.is_empty() {
        others.push(Node::muted("None could be read."));
    } else {
        let rows = shown.iter().map(|c| vec![Node::body(c.range.to_string()), Node::body(c.what.clone())]).collect();
        others.push(Node::Table { columns: vec![ColumnName::new("addresses", "prefix"), ColumnName::new("used by", "interface")], rows });
        others.push(Node::muted(
            "The home network may not share a single address with any of these, nor with 100.64.0.0/10 (Tailscale and carrier-grade NAT).",
        ));
    }
    Node::column(vec![
        Node::card(now),
        Node::card(members),
        Node::card(others),
        Node::card(vec![
            Node::link("Addresses handed to devices (address pool)", Action::open("address-pool")),
            Node::link("Who is connected (devices)", Action::open("devices")),
            Node::link("IPv6 at home (next-generation addresses)", Action::open("ipv6")),
        ]),
        Node::not_here(&[(
            "vlans",
            "Splitting ports into separate networks (VLANs, a switch's port groups): not built. The board has no built-in switch; each network here is its own bridge, and a second one is the guest network.",
        )]),
    ])
}

/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(HomeNetwork).way(nm_bridge::NmBridge).build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::{fixture, ip};

    fn seen() -> Seen {
        let interfaces = ip::parse_interfaces(&fixture("ip-addr.json")).unwrap_or_default();
        let named = [("wlx020000000a90".to_string(), "the uplink".to_string()), ("br-wick".to_string(), "the home network".to_string())];
        Seen {
            bridge: Some("br-wick".into()),
            claims: address_plan::seen_claims(&interfaces, &named),
            fixed_addresses: vec![Ipv4Addr::new(10, 77, 0, 50)],
            ..Seen::default()
        }
    }

    fn says(address: &str) -> String {
        let s = Settings { address: Prefix::parse(address).ok(), ..Settings::default() };
        check(&s, &seen()).iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn the_boards_own_address_passes() {
        assert_eq!(says("10.77.0.1/24"), "");
    }

    #[test]
    fn a_home_network_overlapping_the_uplink_docker_or_tailscale_is_refused() {
        assert!(says("192.168.9.1/24").contains("overlaps 192.168.8.0/22 used by the uplink (wlx020000000a90)"));
        assert!(says("172.17.0.1/24").contains("a Docker bridge (docker0)"));
        assert!(says("100.64.1.1/24").contains("RFC 6598"));
    }

    #[test]
    fn a_public_address_is_not_a_home_network() {
        assert!(says("203.0.113.1/24").contains("not a private address"));
    }

    #[test]
    fn the_size_must_leave_room_and_not_swallow_everything() {
        assert!(says("10.0.0.1/8").contains("from /16 to /30"));
        assert!(says("10.77.0.1/31").contains("from /16 to /30"));
        assert!(says("10.77.0.0/24").contains("first or last address"));
        assert!(says("10.77.0.255/24").contains("first or last address"));
    }

    #[test]
    fn a_new_network_that_strands_the_pools_fixed_addresses_is_refused() {
        assert!(says("10.78.0.1/24").contains("fixed addresses outside 10.78.0.0/24: 10.77.0.50"));
    }

    #[test]
    fn room_counts_every_address_but_three() {
        assert_eq!(room(&Prefix::parse("10.77.0.1/24").unwrap_or_else(|e| panic!("{e}"))), 253);
        assert_eq!(room(&Prefix::parse("10.77.0.1/30").unwrap_or_else(|e| panic!("{e}"))), 1);
    }
}
