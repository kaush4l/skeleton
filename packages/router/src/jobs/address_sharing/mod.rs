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
//! Expert terms: source NAT with port translation (NAPT, RFC 3022), the
//! `masquerade` target (the outgoing interface's current address, so a
//! changing uplink address is fine); NAT behaviour for UDP and TCP (RFC 4787,
//! RFC 5382: how long the router remembers a conversation); TCP MSS
//! clamping to the route's MTU (B-07). IPv6 is never shared this way: every
//! IPv6 device has its own address.

pub mod nm_shared;
pub mod wick_table;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Answer, Answers, Changes, ColumnName, Field, FieldKind, Job, Look, Node, Problem, Status};

use crate::firewall::{ipv4_networks, names_text, parse_names};
use crate::net::Cidr;
use crate::net::IfName;
use crate::programs::ip;
use crate::programs::nft::{self, Ruleset};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "address-sharing",
    title: "Address sharing",
    expert: "Source NAT, masquerade (NAPT, RFC 3022); MSS clamping",
    summary: "Many home devices share the uplink's one address.",
    parameters: &[],
    guide: include_str!("../../../../../docs/manual/address-sharing.md"),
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
    pub sharing: Vec<Sharing>,
    pub remembers: Remembers,
    pub ruleset: Option<Ruleset>,
    pub source: String,
    pub notes: Vec<String>,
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
        problems
    }
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut now = vec![Node::anchor("masquerade"), Node::heading("Sharing now")];
    if seen.sharing.is_empty() {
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
    let uplink = if seen.uplinks_now.is_empty() { "none found".to_string() } else { seen.uplinks_now.join(", ") };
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
        ("one-to-one", "One-to-one NAT (a whole outside address for one device): later."),
        (
            "snat",
            "Hand-written address rewriting rules (LuCI's NAT Rules, SNAT): not offered. Sharing the uplink's address, shown above, is the one rule; a door to a home device is door forwarding's.",
        ),
        ("ipv6", "IPv6 is never shared this way: every IPv6 device has its own address."),
    ]);
    Node::column(vec![Node::card(now), Node::card(behaviour), not_here])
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
/// the connections and roads, and how long Linux remembers conversations.
pub fn machine_looks() -> Vec<Look> {
    vec![
        nft::ruleset(),
        ip::addresses(),
        ip::routes_v4(),
        ip::routes_v6(),
        Look::file(TCP_ESTABLISHED_FILE),
        Look::file(UDP_FILE),
        Look::file(UDP_STREAM_FILE),
    ]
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
    for (look, ipv6) in [(ip::routes_v4(), false), (ip::routes_v6(), true)] {
        if let Some(Ok(more)) = answers.text(&look).map(|t| ip::parse_routes(t, ipv6)) {
            routes.extend(more);
        }
    }
    // Every connection a road to the internet leaves by, in any routing
    // table (a spare uplink waiting with a higher cost included), except a
    // tunnel's (an exit node's road): sharing follows failover (NW-02).
    seen.uplinks_now = crate::firewall::roads_out(&routes).into_iter().filter(|r| !crate::firewall::is_tunnel_interface(r)).collect();
    seen.networks_now = ipv4_networks(&interfaces).into_iter().filter(|(_, dev)| dev != "lo" && !seen.uplinks_now.contains(dev)).collect();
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
        assert!(text.contains("nobody shares"));
    }

    #[test]
    fn a_proc_number_reads_and_anything_else_is_unknown() {
        assert_eq!(seconds_in(Some("432000\n")), Some(432_000));
        assert_eq!(seconds_in(Some("x")), None);
        assert_eq!(seconds_in(None), None);
    }
}
