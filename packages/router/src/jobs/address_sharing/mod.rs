//! The address sharing job: many home devices share the uplink's one
//! address.
//!
//! In plain words: the internet gives the home one address, like one street
//! address for a whole block of flats. When a phone sends a letter out, the
//! router crosses out the phone's own flat number, writes the block's
//! address instead, and remembers who really sent it. When the answer comes
//! back to the block's address, the router knows which flat it is for and
//! hands it in. Without this, home devices could not use the internet at
//! all.
//!
//! This file is the **job**: settings (share or not, which networks, fixing
//! the packet size), checks, page. Two ways do it, each in its own file:
//!
//! - [`nm_shared`]: NetworkManager's shared mode already shares the home
//!   network (what the board runs). The page shows it; nothing here can
//!   change it, and a change is refused with "NetworkManager does this".
//! - [`wick_table`]: wick's own table `table inet wick_nat` shares the
//!   networks chosen here through whichever connection the road to the
//!   internet leaves by, and can fix the packet size (MSS clamping).
//!
//! The two hand the job to each other ([`wick_core::Way::HANDOVER`],
//! round-3 judging CD3-01, NW3-01): choosing wick's own table under Way is
//! one plan that loads it while NetworkManager keeps sharing as it does
//! (two masquerades of one network do no harm: the first that matches a
//! new conversation decides). It is the second of the steps that take the
//! home network out of NetworkManager's shared mode, so doors, the DMZ,
//! one-to-one addresses and the packet-size fix can work (the Home network
//! page leads through them). Handing back unloads wick's table, and is
//! refused while NetworkManager shares nothing (the home would lose the
//! internet).
//!
//! Two more rewriting rules, for owners with more than one outside address
//! (wick-table way only):
//!
//! - **rewriting rules** (SNAT): traffic from a network leaves with an
//!   outside address the owner names, instead of the uplink's own;
//! - **one-to-one addresses** (1:1 NAT, DD-WRT's "IP Forwarding"): a whole
//!   outside address belongs to one home device, both ways. Every door of
//!   that device is then open to the internet on that address (the
//!   gatekeeper lets through what is rewritten to a home device), so the
//!   page and the plan say so.
//!
//! Expert terms: source NAT with port translation (NAPT, RFC 3022), the
//! `masquerade` target (the outgoing interface's current address, so a
//! changing uplink address is fine); static SNAT and bidirectional 1:1 NAT
//! (RFC 2663, section 4.1.1, "static address assignment"); NAT behaviour
//! for UDP and TCP (RFC 4787, RFC 5382: how long the router remembers a
//! conversation); TCP MSS clamping to the route's MTU (B-07). IPv6 is never
//! shared this way: every IPv6 device has its own address.

pub mod nm_shared;
pub mod wick_table;

use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Answer, Answers, Changes, ColumnName, Field, FieldKind, Job, Look, Metric, Node, Problem, Reading, Status};

use crate::address_plan::Prefix;
use crate::firewall::{ipv4_networks, names_text, parse_names, Label};
use crate::net::Cidr;
use crate::net::IfName;
use crate::programs::nft::{self, Ruleset};
use crate::programs::{dnsmasq, ip};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "address-sharing",
    title: "Address sharing",
    expert: "Source NAT, masquerade (NAPT, RFC 3022); MSS clamping",
    summary: "Many home devices share the uplink's one address.",
    parameters: &[],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/address-sharing.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd {
        at_restart: wick_core::AtRestart::FirewallTable { table_file: wick_table::TABLE.file },
        ..wick_core::FromWickd::NOTHING
    },
};

/// How long a router must remember a quiet TCP conversation at least:
/// 2 hours 4 minutes (RFC 5382, REQ-5).
pub const TCP_ESTABLISHED_LEAST_SECONDS: u64 = 7_440;

/// How long a router must remember a UDP mapping at least: 2 minutes
/// (RFC 4787, REQ-5); 5 minutes or more is recommended.
pub const UDP_LEAST_SECONDS: u64 = 120;
pub const UDP_RECOMMENDED_SECONDS: u64 = 300;

/// Where Linux keeps those times (they are read, never set here).
pub const TCP_ESTABLISHED_FILE: &str = "/proc/sys/net/netfilter/nf_conntrack_tcp_timeout_established";
pub const UDP_FILE: &str = "/proc/sys/net/netfilter/nf_conntrack_udp_timeout";
pub const UDP_STREAM_FILE: &str = "/proc/sys/net/netfilter/nf_conntrack_udp_timeout_stream";

/// The longest list of network names the form takes.
const NAMES_TEXT_MOST: usize = 256;

/// The most rewriting rules, and the most one-to-one addresses, the form
/// takes (each list).
const MOST_REWRITES: usize = 32;

pub struct AddressSharing;

/// What the owner wants. Stored as `address-sharing.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Share the uplink's address with the networks below.
    pub share: bool,
    /// The networks whose devices share it.
    pub networks: Vec<IfName>,
    /// Fix the packet size for connections through the uplink.
    pub fix_packet_size: bool,
    /// Rewriting rules (SNAT): a network's traffic leaves with this address.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub snat: Vec<Rewrite>,
    /// One-to-one addresses (1:1 NAT): an outside address for one device.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub one_to_one: Vec<OneToOne>,
}

/// One rewriting rule: `office 10.77.0.0/24 203.0.113.7`, or with
/// `via end0` to apply only through that uplink.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rewrite {
    pub name: Label,
    /// The home network (or one device, `/32`) whose traffic is rewritten.
    pub from: Prefix,
    /// The outside address it leaves with.
    pub to: Ipv4Addr,
    /// Only through this uplink; every uplink when `None`.
    pub via: Option<IfName>,
}

/// Kept in the settings file as written, read back through [`parse_rewrite`].
impl TryFrom<String> for Rewrite {
    type Error = String;
    fn try_from(line: String) -> Result<Rewrite, String> {
        parse_rewrite(&line)
    }
}

impl From<Rewrite> for String {
    fn from(value: Rewrite) -> String {
        value.line()
    }
}

impl Rewrite {
    pub fn line(&self) -> String {
        match &self.via {
            Some(via) => format!("{} {} {} via {via}", self.name, self.from, self.to),
            None => format!("{} {} {}", self.name, self.from, self.to),
        }
    }
}

/// One one-to-one address: `nas 10.77.0.40 203.0.113.8`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct OneToOne {
    pub name: Label,
    /// The home device (its fixed address).
    pub inside: Ipv4Addr,
    /// The outside address that is all its own.
    pub outside: Ipv4Addr,
}

/// Kept in the settings file as written, read back through [`parse_one_to_one`].
impl TryFrom<String> for OneToOne {
    type Error = String;
    fn try_from(line: String) -> Result<OneToOne, String> {
        parse_one_to_one(&line)
    }
}

impl From<OneToOne> for String {
    fn from(value: OneToOne) -> String {
        value.line()
    }
}

impl OneToOne {
    pub fn line(&self) -> String {
        format!("{} {} {}", self.name, self.inside, self.outside)
    }
}

/// Read `office 10.77.0.0/24 203.0.113.7 [via end0]`.
pub fn parse_rewrite(line: &str) -> Result<Rewrite, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let (name, from, to, via) = match words.as_slice() {
        [name, from, to] => (name, from, to, None),
        [name, from, to, "via", via] => (name, from, to, Some(IfName::parse(via)?)),
        _ => return Err("write a name, the home network, then the outside address, like: office 10.77.0.0/24 203.0.113.7 (and \"via end0\" for one uplink only)".into()),
    };
    let from = Prefix::parse(from)?;
    if from.is_ipv6() || !from.is_network() {
        return Err(format!("{from}: write an IPv4 network with no host bits, like {}.", from.network()));
    }
    Ok(Rewrite { name: Label::parse(name)?, from, to: ipv4(to)?, via })
}

/// Read `nas 10.77.0.40 203.0.113.8`.
pub fn parse_one_to_one(line: &str) -> Result<OneToOne, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [name, inside, outside] = words.as_slice() else {
        return Err("write a name, the home device's address, then its outside address, like: nas 10.77.0.40 203.0.113.8".into());
    };
    Ok(OneToOne { name: Label::parse(name)?, inside: ipv4(inside)?, outside: ipv4(outside)? })
}

fn ipv4(text: &str) -> Result<Ipv4Addr, String> {
    text.parse().map_err(|_| format!("\"{}\" is not an IPv4 address.", wick_core::plan::shown(text, wick_core::plan::ECHO_MOST)))
}

/// Who shares which network's addresses now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sharing {
    /// "NetworkManager's shared mode", "Docker and Tailscale (iptables)",
    /// "wick".
    pub by: String,
    /// The source it shares (`10.77.0.0/24`), or which connections.
    pub from: String,
    /// `table ip nm-shared-br-wick`.
    pub table: String,
}

/// How long Linux remembers quiet conversations, in seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Remembers {
    pub tcp_established: Option<u64>,
    pub udp_one_way: Option<u64>,
    pub udp_both_ways: Option<u64>,
}

/// What the machine is doing, as this job sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The connections the roads to the internet leave by now, in any
    /// routing table, tunnels left out.
    pub uplinks_now: Vec<String>,
    /// The router's IPv4 networks other than the uplink.
    pub networks_now: Vec<(Cidr, String)>,
    /// The router's own IPv4 addresses on the uplinks.
    pub uplink_addresses: Vec<Ipv4Addr>,
    pub sharing: Vec<Sharing>,
    pub remembers: Remembers,
    pub ruleset: Option<Ruleset>,
    /// Every road in every table, both families (`ip -j route`): the
    /// owner's roads through a shared connection name the networks behind
    /// it (networking NET-24).
    pub routes: Vec<ip::Route>,
    /// Both families' routes could be read. When not, `uplinks_now` says
    /// nothing, and nothing is concluded from it (round-2 board, BD-05).
    pub routes_read: bool,
    /// The fixed addresses the address pool keeps on the machine (A33);
    /// `None` when none of its files could be read.
    pub fixed_addresses: Option<Vec<Ipv4Addr>>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Seen {
    /// The IPv4 sources these connections share: each one's own network,
    /// and each network behind a device on it that the owner's roads name
    /// (NET-24). Never any source: a packet from elsewhere is not shared.
    pub fn shared_sources(&self, connections: &[IfName]) -> Vec<Cidr> {
        let names: Vec<&str> = connections.iter().map(IfName::as_str).collect();
        let mut sources: Vec<Cidr> = Vec::new();
        let own =
            self.networks_now.iter().filter(|(_, dev)| names.contains(&dev.as_str())).map(|(cidr, _)| crate::address_plan::network(*cidr));
        for network in own.chain(crate::firewall::networks_behind(&self.routes, &names, false)) {
            if !sources.contains(&network) {
                sources.push(network);
            }
        }
        sources
    }
}

impl Job for AddressSharing {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let on_off = |b: bool| if b { "on" } else { "off" };
        vec![
            Field::new(
                "share",
                "Share the uplink's address",
                "masquerade (source NAT) on the uplink",
                "On: home devices reach the internet through the router's one outside address. Off cuts the whole home off the internet.",
                FieldKind::Toggle,
                on_off(s.share),
            ),
            Field::new(
                "networks",
                "Shared networks",
                "source interfaces for masquerade",
                "The home networks whose devices share the address, by connection name, separated by spaces (br-wick).",
                FieldKind::Text { max_len: NAMES_TEXT_MOST },
                names_text(&s.networks),
            ),
            Field::new(
                "fix_packet_size",
                "Fix the packet size",
                "TCP MSS clamping to the route MTU",
                "On: the router tells each new connection the largest packet the uplink carries, so pages do not stall on lines with smaller packets (some DSL, tunnels).",
                FieldKind::Toggle,
                on_off(s.fix_packet_size),
            ),
            Field::new(
                "snat",
                "Rewriting rules",
                "static SNAT: <name> <IPv4 network> <outside address> [via <uplink>]",
                "For owners with more than one outside address: traffic from a home network leaves with the address you name instead of the uplink's own. One per line.",
                FieldKind::Lines { example: "office 10.77.0.0/24 203.0.113.7".into(), max_lines: MOST_REWRITES },
                s.snat.iter().map(Rewrite::line).collect::<Vec<_>>().join("\n"),
            )
            .rows(&["name", "home network", "outside address", "via uplink (optional)"]),
            Field::new(
                "one_to_one",
                "One-to-one addresses",
                "1:1 NAT (DNAT and SNAT): <name> <inside address> <outside address>",
                "A whole outside address for one home device, both ways. Every door of that device is then open to the internet on that address. One per line.",
                FieldKind::Lines { example: "nas 10.77.0.40 203.0.113.8".into(), max_lines: MOST_REWRITES },
                s.one_to_one.iter().map(OneToOne::line).collect::<Vec<_>>().join("\n"),
            )
            .rows(&["name", "home device's address", "outside address"]),
        ]
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(value) = changes.get("share") {
            s.share = value == "on";
        }
        if let Some(value) = changes.get("fix_packet_size") {
            s.fix_packet_size = value == "on";
        }
        if let Some(text) = changes.get("networks") {
            match parse_names(text) {
                Ok(names) => s.networks = names,
                Err(why) => problems.push(Problem::about("networks", why)),
            }
        }
        match changes.lines("snat", parse_rewrite) {
            Some(Ok(list)) => s.snat = list,
            Some(Err(bad)) => problems.extend(bad),
            None => {}
        }
        match changes.lines("one_to_one", parse_one_to_one) {
            Some(Ok(list)) => s.one_to_one = list,
            Some(Err(bad)) => problems.extend(bad),
            None => {}
        }
        problems
    }

    fn check(&self, s: &Settings, seen: &Seen) -> Vec<Problem> {
        let mut problems = Vec::new();
        if s.share && s.networks.is_empty() {
            problems.push(Problem::about("networks", "Name at least one home network to share the address with, or turn sharing off."));
        }
        for name in &s.networks {
            if seen.uplinks_now.iter().any(|u| u == name.as_str()) {
                problems.push(Problem::about(
                    "networks",
                    format!("{name} is the uplink itself; the networks listed here are the home ones that share it."),
                ));
            }
        }
        problems.extend(check_rewrites(s, seen));
        problems
    }

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(seen)
    }
}

/// The numbers address sharing measures now: how many tables share an
/// address, the uplinks and home networks it can share between, and how
/// long Linux remembers a quiet conversation. What could not be read is
/// not known.
fn metrics(seen: &Seen) -> Vec<Metric> {
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    let sharing = match seen.ruleset {
        Some(_) => count(seen.sharing.len()),
        None => Reading::Unknown("the running firewall rules could not be read (it needs root)".into()),
    };
    let uplinks = if seen.routes_read { count(seen.uplinks_now.len()) } else { Reading::Unknown("the roads could not be read".into()) };
    let remembers = seen
        .remembers
        .tcp_established
        .map_or_else(|| Reading::Unknown("the conntrack timeout could not be read (conntrack may not be loaded)".into()), Reading::Seconds);
    vec![
        Metric::new("sharing_tables", "Tables sharing an address", "masquerade (NAT) tables running", sharing),
        Metric::new("uplinks_now", "Uplinks", "interfaces with a road to the internet", uplinks),
        Metric::new("home_networks_now", "Home networks", "IPv4 networks other than the uplink", count(seen.networks_now.len())),
        Metric::new("tcp_remembered_for", "A quiet conversation is remembered for", "conntrack TCP established timeout", remembers),
    ]
}

/// Rewriting rules and one-to-one addresses: unique names, sharing on,
/// home devices inside a home network, and never the router's own home
/// address or a home address as the outside one. A one-to-one address also
/// never takes the router's own uplink address (every door of the router,
/// Tailscale's and WireGuard's included, would go to the device), its device
/// must keep its address (a fixed address in the address pool), and its
/// outside address must not be one door forwarding already forwards doors
/// on (round-3 judging, WB3-10).
fn check_rewrites(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    if !s.share && (!s.snat.is_empty() || !s.one_to_one.is_empty()) {
        problems.push(Problem::about(
            "share",
            "Rewriting rules and one-to-one addresses live in the sharing table: turn sharing on, or empty them.",
        ));
    }
    let names: Vec<&Label> = s.snat.iter().map(|r| &r.name).chain(s.one_to_one.iter().map(|o| &o.name)).collect();
    for (index, name) in names.iter().enumerate() {
        if names[..index].contains(name) {
            problems.push(Problem::about("snat", format!("{name} is used twice; give each rule its own name.")));
        }
    }
    let at_home = |address: Ipv4Addr| seen.networks_now.iter().find(|(net, _)| net.contains(address.into()));
    let routers_own = |address: Ipv4Addr| seen.networks_now.iter().any(|(net, _)| net.address == std::net::IpAddr::V4(address));
    for (index, one) in s.one_to_one.iter().enumerate() {
        let problem = |says: String| Problem::about("one_to_one", format!("{}: {says}", one.line()));
        if at_home(one.inside).is_none() {
            problems.push(problem(format!("{} is not in a home network of this router.", one.inside)));
        }
        if routers_own(one.inside) {
            problems.push(problem(format!("{} is the router itself; one-to-one is for a home device.", one.inside)));
        }
        if at_home(one.outside).is_some() {
            problems.push(problem(format!("{} is a home address; the outside address must be one the internet reaches.", one.outside)));
        }
        if seen.uplink_addresses.contains(&one.outside) {
            problems.push(problem(format!(
                "{} is the router's own address on the uplink: every knock on the router (its admin doors, Tailscale's and WireGuard's ports) would go to {}. Use an outside address of its own.",
                one.outside, one.inside
            )));
        }
        match &seen.fixed_addresses {
            Some(fixed) if !fixed.contains(&one.inside) => problems.push(problem(format!(
                "{} is not a fixed address: the address pool could lend it to another device, which would then answer the internet at {}. Give the device a fixed address on the Address pool page first.",
                one.inside, one.outside
            ))),
            Some(_) => {}
            None => problems.push(problem(
                "whether the device keeps its address is not known: the address pool's fixed-address files could not be read.".into(),
            )),
        }
        let doors = seen.ruleset.as_ref().map_or(0, doors_on_every_address);
        if doors > 0 {
            problems.push(problem(format!(
                "door forwarding forwards {doors} door(s) on every outside address of the uplink ({}), {} included: a knock on one of them would go to that door's device, not to {}. Forward doors to {} only through this line, or remove those doors first.",
                nft::DOORS.shown(),
                one.outside,
                one.inside,
                one.inside
            )));
        }
        let before = &s.one_to_one[..index];
        if before.iter().any(|o| o.inside == one.inside || o.outside == one.outside) {
            problems.push(problem("another line already uses this inside or outside address.".into()));
        }
    }
    for rule in &s.snat {
        if at_home(rule.to).is_some() {
            problems.push(Problem::about("snat", format!("{}: {} is a home address, not an outside one.", rule.line(), rule.to)));
        }
    }
    problems
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut now = vec![Node::anchor("masquerade"), Node::heading("Sharing now")];
    if seen.ruleset.is_none() {
        // Never a conclusion from rules that were not read (BD-05).
        now.push(Node::row(vec![
            Node::badge("not known", Status::Neutral),
            Node::body("Who shares an address is not known: the running firewall rules could not be read (they need root to read; the reason is below)."),
        ]));
    } else if seen.sharing.is_empty() {
        now.push(Node::row(vec![
            Node::badge("nobody shares", Status::Warning),
            Node::body(
                "No rule shares an address now: home devices cannot reach the internet unless the uplink routes their own addresses.",
            ),
        ]));
    } else {
        let rows = seen
            .sharing
            .iter()
            .map(|sh| vec![Node::body(sh.by.clone()), Node::body(sh.from.clone()), Node::code(sh.table.clone())])
            .collect();
        let columns =
            vec![ColumnName::new("done by", "program"), ColumnName::new("for", "source"), ColumnName::new("rule in", "nftables table")];
        now.push(Node::Table { columns, rows });
    }
    let uplink = match (seen.routes_read, seen.uplinks_now.is_empty()) {
        (false, _) => "not known (the routes could not be read)".to_string(),
        (true, true) => "none found".to_string(),
        (true, false) => seen.uplinks_now.join(", "),
    };
    now.push(Node::body(format!("The road to the internet leaves through: {uplink}.")));
    let wanted = if s.share { format!("share it with {}", names_text(&s.networks)) } else { "do not share".to_string() };
    now.push(Node::muted(format!("These settings: {wanted}; fix the packet size: {}.", if s.fix_packet_size { "yes" } else { "no" })));
    now.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let r = seen.remembers;
    let seconds =
        |v: Option<u64>| v.map_or("unknown (the connection tracker is not loaded, or could not be read)".to_string(), |s| format!("{s} s"));
    let tcp_ok = r.tcp_established.map(|t| t >= TCP_ESTABLISHED_LEAST_SECONDS);
    let udp_ok = r.udp_both_ways.map(|t| t >= UDP_LEAST_SECONDS);
    let verdict = |ok: Option<bool>| match ok {
        Some(true) => Node::badge("meets the RFC", Status::Ok),
        Some(false) => Node::badge("shorter than the RFC asks", Status::Warning),
        None => Node::badge("unknown", Status::Neutral),
    };
    let rows = vec![
        vec![
            Node::body("a quiet TCP conversation"),
            Node::body(seconds(r.tcp_established)),
            Node::body(format!("at least {TCP_ESTABLISHED_LEAST_SECONDS} s (RFC 5382)")),
            verdict(tcp_ok),
        ],
        vec![
            Node::body("a UDP conversation with answers"),
            Node::body(seconds(r.udp_both_ways)),
            Node::body(format!("at least {UDP_LEAST_SECONDS} s, {UDP_RECOMMENDED_SECONDS} s recommended (RFC 4787)")),
            verdict(udp_ok),
        ],
        vec![
            Node::body("UDP sent one way only"),
            Node::body(seconds(r.udp_one_way)),
            Node::muted("forgotten sooner on purpose"),
            Node::muted("-"),
        ],
    ];
    let columns = vec![
        ColumnName::new("remembers", "conntrack timeout"),
        ColumnName::new("for", "seconds"),
        ColumnName::new("standard", "requirement"),
        ColumnName::new("verdict", "check"),
    ];
    let behaviour = vec![
        Node::heading("How long a shared conversation is remembered"),
        Node::Table { columns, rows },
        Node::muted("Linux's own numbers (read only; wick does not change them). Too short, and calls and games drop while quiet."),
    ];
    let not_here = Node::not_here(&[
        (
            "helpers",
            "VPN passthrough: no helpers are loaded, so IPsec (ESP, IKE) and WireGuard pass as they are. A PPTP helper is not planned: PPTP's encryption is broken.",
        ),
        ("ipv6", "IPv6 is never shared this way: every IPv6 device has its own address."),
    ]);
    Node::column(vec![Node::card(now), Node::card(behaviour), rewrites_card(s, seen), not_here])
}

/// The rewriting rules and one-to-one addresses, with what each means.
fn rewrites_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("snat"), Node::anchor("one-to-one"), Node::heading("Rewriting rules and one-to-one addresses")];
    if s.snat.is_empty() && s.one_to_one.is_empty() {
        card.push(Node::muted("None: everything leaves with the uplink's own address. These need more than one outside address from your provider, and the wick-table way (NetworkManager's shared mode cannot do them)."));
    }
    for rule in &s.snat {
        let through = rule.via.as_ref().map_or("every uplink".to_string(), |v| v.to_string());
        card.push(Node::body(format!("{}: {} leaves through {through} as {}.", rule.name, rule.from, rule.to)));
    }
    for one in &s.one_to_one {
        card.push(Node::row(vec![
            Node::badge("every door open", Status::Warning),
            Node::body(format!(
                "{}: {} is {} on the internet, both ways; every door of that device answers the internet there.",
                one.name, one.inside, one.outside
            )),
        ]));
    }
    for address in s.snat.iter().map(|r| r.to).chain(s.one_to_one.iter().map(|o| o.outside)) {
        if !seen.uplink_addresses.contains(&address) {
            card.push(Node::muted(format!("{address} is not an address of the uplink now: it works only if your provider routes it to this router (a routed block), or once the uplink holds it too.")));
        }
    }
    Node::card(card)
}

/// How many rules in door forwarding's table pass a knock on to a home
/// device whatever outside address it came to (a `dnat` with no `ip daddr`
/// match), read from the running rules.
fn doors_on_every_address(ruleset: &Ruleset) -> usize {
    let rules = ruleset.rules_of("inet", nft::DOORS.name);
    rules
        .filter(|r| {
            let text = serde_json::Value::Array(r.expr.clone()).to_string();
            text.contains("\"dnat\"") && !text.contains("\"daddr\"")
        })
        .count()
}

/// Who shares what, from the running ruleset's masquerade rules.
pub fn sharing(ruleset: &Ruleset) -> Vec<Sharing> {
    let foreign = ruleset.foreign();
    ruleset
        .masquerades()
        .into_iter()
        .map(|m| {
            let by = if m.table.starts_with(crate::programs::nft::OWN_PREFIX) {
                "wick".to_string()
            } else {
                foreign
                    .iter()
                    .find(|f| f.family == m.family && f.name == m.table)
                    .map_or("another program".to_string(), |f| f.made_by.clone())
            };
            let from = m.source.unwrap_or_else(|| format!("whatever its rule matches: {}", m.rule));
            Sharing { by, from, table: format!("table {} {}", m.family, m.table) }
        })
        .collect()
}

/// Read one `/proc/sys` number.
pub fn seconds_in(text: Option<&str>) -> Option<u64> {
    text.and_then(|t| t.trim().parse().ok())
}

/// What both ways read from the machine, the same way: the running rules,
/// the connections and roads, how long Linux remembers conversations, and
/// the address pool's fixed addresses (its own file on each home network
/// once the networks are known, from `seen`).
pub fn machine_looks(seen: &Seen) -> Vec<Look> {
    let mut looks = vec![
        nft::ruleset(),
        ip::addresses(),
        ip::routes_v4(),
        ip::routes_v6(),
        Look::file(TCP_ESTABLISHED_FILE),
        Look::file(UDP_FILE),
        Look::file(UDP_STREAM_FILE),
    ];
    let homes: Vec<String> = seen.networks_now.iter().map(|(_, dev)| dev.clone()).collect();
    looks.extend(dnsmasq::fixed_address_looks(&homes));
    looks
}

/// Read the answers to [`machine_looks`] into what this job sees.
pub fn see_machine(answers: &Answers, source: &str) -> Seen {
    let mut seen = Seen { source: source.to_string(), ..Seen::default() };
    match answers.get(&nft::ruleset()) {
        Some(Answer::Text(text)) => match nft::parse_ruleset(text) {
            Ok(ruleset) => {
                seen.sharing = sharing(&ruleset);
                seen.ruleset = Some(ruleset);
            }
            Err(why) => seen.notes.push(why),
        },
        Some(Answer::Failed(why)) => seen.notes.push(format!("The running firewall rules could not be read (it needs root): {why}")),
        _ => {}
    }
    let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
    let mut routes = Vec::new();
    seen.routes_read = true;
    for (look, ipv6) in [(ip::routes_v4(), false), (ip::routes_v6(), true)] {
        match answers.text(&look).map(|t| ip::parse_routes(t, ipv6)) {
            Some(Ok(more)) => routes.extend(more),
            Some(Err(why)) => {
                seen.routes_read = false;
                seen.notes.push(why);
            }
            None => {
                seen.routes_read = false;
                seen.notes.push(format!("The roads to the internet could not be read ({}).", look.shown()));
            }
        }
    }
    // Every connection a road to the internet leaves by, in any routing
    // table (a spare uplink waiting with a higher cost included), except a
    // tunnel's (an exit node's road): sharing follows failover (NW-02).
    seen.uplinks_now = crate::firewall::roads_out(&routes).into_iter().filter(|r| !crate::firewall::is_tunnel_interface(r)).collect();
    seen.routes = routes;
    let networks = ipv4_networks(&interfaces);
    seen.uplink_addresses = networks
        .iter()
        .filter(|(_, dev)| seen.uplinks_now.contains(dev))
        .filter_map(|(cidr, _)| match cidr.address {
            std::net::IpAddr::V4(v4) => Some(v4),
            std::net::IpAddr::V6(_) => None,
        })
        .collect();
    seen.networks_now = networks.into_iter().filter(|(_, dev)| dev != "lo" && !seen.uplinks_now.contains(dev)).collect();
    let homes: Vec<String> = seen.networks_now.iter().map(|(_, dev)| dev.clone()).collect();
    seen.fixed_addresses = dnsmasq::fixed_addresses(answers, &homes).ok().map(|f| f.into_iter().map(|f| f.address).collect());
    seen.remembers = Remembers {
        tcp_established: seconds_in(answers.text(&Look::file(TCP_ESTABLISHED_FILE))),
        udp_one_way: seconds_in(answers.text(&Look::file(UDP_FILE))),
        udp_both_ways: seconds_in(answers.text(&Look::file(UDP_STREAM_FILE))),
    };
    seen
}

/// The concept: this job with its ways, best first.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(AddressSharing).way(nm_shared::NmShared).way(wick_table::WickTable).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(matches!(on_board("sharing_tables"), Some(Reading::Count(n)) if n >= 1), "{:?}", on_board("sharing_tables"));
        assert_eq!(on_board("uplinks_now"), Some(Reading::Count(1)));
    }

    #[test]
    fn rules_nobody_could_read_are_not_known() {
        let metrics = metrics(&Seen::default());
        for id in ["sharing_tables", "uplinks_now", "tcp_remembered_for"] {
            assert!(metrics.iter().any(|m| m.id == id && matches!(m.reading, Reading::Unknown(_))), "{id}");
        }
    }
    use crate::programs::fixture;

    fn board() -> Ruleset {
        nft::parse_ruleset(&fixture("nft-ruleset.json")).unwrap_or_default()
    }

    #[test]
    fn the_board_is_shared_by_networkmanager_and_docker() {
        let found = sharing(&board());
        assert_eq!(
            found[0],
            Sharing { by: "NetworkManager's shared mode".into(), from: "10.77.0.0/24".into(), table: "table ip nm-shared-br-wick".into() }
        );
        assert!(found.iter().any(|s| s.from == "172.17.0.0/16" && s.by.starts_with("Docker")));
        assert!(found.iter().any(|s| s.from.starts_with("whatever its rule matches: mark & 16711680") && s.by.contains("Tailscale")));
    }

    #[test]
    fn sharing_with_no_network_is_a_problem() {
        let s = Settings { share: true, ..Settings::default() };
        assert!(AddressSharing.check(&s, &Seen::default())[0].says.contains("at least one home network"));
    }

    #[test]
    fn the_uplink_cannot_be_one_of_the_shared_networks() {
        let s = Settings { share: true, networks: parse_names("wlx020000000a90").unwrap_or_default(), ..Settings::default() };
        let seen = Seen { uplinks_now: vec!["wlx020000000a90".into()], ..Seen::default() };
        assert!(AddressSharing.check(&s, &seen)[0].says.contains("is the uplink itself"));
    }

    #[test]
    fn the_page_checks_how_long_conversations_are_remembered() {
        let seen = Seen {
            remembers: Remembers { tcp_established: Some(432_000), udp_one_way: Some(30), udp_both_ways: Some(60) },
            ..Seen::default()
        };
        let text = page(&Settings::default(), &seen).labels().join("\n");
        assert!(text.contains("432000 s") && text.contains("meets the RFC"));
        assert!(text.contains("shorter than the RFC asks"), "60 s is under RFC 4787's two minutes");
        assert!(text.contains("not known"), "no rules were read here");
    }

    /// Round-2 board, BD-05: the board's rules need root to read, and the
    /// page must not say "nobody shares" from a list it never read.
    #[test]
    fn rules_that_could_not_be_read_give_not_known_never_nobody_shares() {
        let unread = Seen { notes: vec!["The running firewall rules could not be read (it needs root)".into()], ..Seen::default() };
        let text = page(&Settings::default(), &unread).labels().join("\n");
        assert!(text.contains("not known") && text.contains("Who shares an address is not known"), "{text}");
        assert!(!text.contains("nobody shares"), "{text}");
        assert!(text.contains("The road to the internet leaves through: not known (the routes could not be read)."));
        let read = Seen { ruleset: Some(Ruleset::default()), routes_read: true, ..Seen::default() };
        assert!(page(&Settings::default(), &read).labels().join("\n").contains("nobody shares"), "a read, empty list is a fact");
    }

    fn home() -> Seen {
        let cidr = Cidr::parse("10.77.0.1/24").unwrap_or_else(|| panic!("a network"));
        Seen { networks_now: vec![(cidr, "br-wick".into())], uplinks_now: vec!["wlx020000000a90".into()], ..Seen::default() }
    }

    #[test]
    fn rewriting_lines_read_back_as_written_and_bad_ones_say_why() {
        for line in ["office 10.77.0.0/24 203.0.113.7", "office 10.77.0.0/24 203.0.113.7 via end0"] {
            assert_eq!(parse_rewrite(line).map(|r| r.line()), Ok(line.to_string()));
        }
        assert!(parse_rewrite("x 10.77.0.5/24 203.0.113.7").is_err_and(|e| e.contains("no host bits")));
        assert!(parse_rewrite("x fd00::/64 203.0.113.7").is_err());
        assert!(parse_rewrite("x 10.77.0.0/24 example.com").is_err_and(|e| e.contains("not an IPv4 address")));
        assert_eq!(parse_one_to_one("nas 10.77.0.40 203.0.113.8").map(|o| o.line()), Ok("nas 10.77.0.40 203.0.113.8".into()));
        assert!(parse_one_to_one("nas 10.77.0.40").is_err());
    }

    #[test]
    fn a_one_to_one_address_must_be_a_home_device_and_its_outside_address_not_a_home_one() {
        let one = |line: &str| parse_one_to_one(line).unwrap_or_else(|e| panic!("{e}"));
        let s = Settings {
            share: true,
            networks: parse_names("br-wick").unwrap_or_default(),
            one_to_one: vec![one("a 192.168.50.4 203.0.113.8"), one("b 10.77.0.1 203.0.113.9"), one("c 10.77.0.40 10.77.0.41")],
            ..Settings::default()
        };
        let said: Vec<String> = AddressSharing.check(&s, &home()).into_iter().map(|p| p.says).collect();
        assert!(said.iter().any(|p| p.contains("192.168.50.4 is not in a home network")), "{said:?}");
        assert!(said.iter().any(|p| p.contains("10.77.0.1 is the router itself")));
        assert!(said.iter().any(|p| p.contains("10.77.0.41 is a home address")));
        let off = Settings { share: false, ..s };
        assert!(AddressSharing.check(&off, &home()).iter().any(|p| p.says.contains("turn sharing on")));
    }

    #[test]
    fn a_proc_number_reads_and_anything_else_is_unknown() {
        assert_eq!(seconds_in(Some("432000\n")), Some(432_000));
        assert_eq!(seconds_in(Some("x")), None);
        assert_eq!(seconds_in(None), None);
    }
}
