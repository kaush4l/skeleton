//! The gatekeeper job: decides which traffic may come in, go out, or pass
//! through.
//!
//! In plain words: strangers on the internet knock on the router all day.
//! The gatekeeper lets in the replies to conversations the home started,
//! turns everyone else away, and keeps each group in its own room. The
//! groups are **zones**: home (the family's network), uplink (the road to
//! the internet), tunnel (the private road from far away), guest (visitors)
//! and containers (Docker's little networks). Every connection (interface)
//! is in one zone at most; one in no zone is turned away at the door.
//!
//! What each zone may do, like OpenWrt's firewall4 defaults:
//!
//! | zone | may reach the router | may go on to |
//! |---|---|---|
//! | home | everything | uplink, tunnel, other home networks |
//! | tunnel | everything | home, uplink (each a switch) |
//! | uplink | only what the router needs (below) and doors the owner opened | nothing new |
//! | guest | asking for an address and looking up names | uplink |
//! | containers | nothing | uplink, other containers |
//!
//! From the uplink the router still lets in: replies, the error messages
//! IPv4 and IPv6 need (RFC 4890 for ICMPv6, with neighbour discovery,
//! RFC 4861), its own DHCP and DHCPv6 replies, the tunnel's own UDP door
//! (Tailscale, 41641), and the UDP door of every WireGuard tunnel
//! NetworkManager runs (read from its profiles, `wireguard.listen-port`).
//!
//! **WireGuard tunnels** (`wg*`) are always in the tunnel zone: the tunnel
//! job makes `wg0` through NetworkManager, and the gatekeeper meets it on
//! the machine (architecture A23), by the interface's name and its
//! profile, never by the tunnel job's settings. Putting a `wg*` name in
//! another zone is a problem. The **admin doors** (SSH on 22, and whatever
//! doors sshd and wickd listen on) never open to the uplink: that closes the
//! board's real exposure, where sshd answers on every address, the hotel's
//! side included (`docs/standard.md` A-01, architecture O12).
//!
//! **Lock-out check.** Before any plan, this job looks at who is talking to
//! an admin door right now (`ss`) and through which connection. A plan
//! that would turn away a new knock from there is refused, with the reason.
//! And every plan is high impact, under the keep window: without Keep, the
//! old rules come back by themselves.
//!
//! This file is the **job**: settings, form, checks (the lock-out check
//! too), the zone rules every way follows ([`router_takes`]), the page. One
//! way does it, [`nftables`]: its own table `table inet wick_gatekeeper`.
//! Tables other programs keep (NetworkManager's `nm-shared-*`, Docker's and
//! Tailscale's iptables tables) are read and shown, never changed; a drop in
//! any of them still applies.
//!
//! Expert terms: a stateful zone firewall (connection tracking: new,
//! established, related, invalid), default-deny input and forward on the
//! uplink for IPv4 and IPv6 alike (`inet`), RFC 6092 (simple security for
//! IPv6 home routers), RFC 4890 (ICMPv6 filtering), SYN-flood limiting.

pub mod nftables;

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Choice, ColumnName, Field, FieldKind, Job, Node, Parameter, Problem, Status, Tuning};

use crate::firewall::{interface_holding, names_text, parse_names, Ports, Protocol};
use crate::net::IfName;
use crate::programs::ip::Interface;
use crate::programs::nft::Ruleset;
use crate::programs::ss::{self, Socket};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "gatekeeper",
    title: "Gatekeeper",
    expert: "Stateful zone firewall (nftables, inet family; RFC 6092, RFC 4890)",
    summary: "Decides which traffic may come in, go out, or pass through.",
    parameters: &[TUNNEL_PORT, ICMP_RATE, SYN_RATE, SYN_BURST],
    guide: include_str!("../../../../../docs/manual/gatekeeper.md"),
    source: file!(),
    wickd: wick_core::FromWickd {
        at_restart: wick_core::AtRestart::Guard {
            table_file: nftables::TABLE.file,
            fail_closed_file: nftables::FAIL_CLOSED_FILE,
            fail_closed: nftables::FAIL_CLOSED,
        },
        ..wick_core::FromWickd::NOTHING
    },
};

pub const TUNNEL_PORT: Parameter = Parameter {
    key: "tunnel_port",
    label: "The tunnel's own door",
    help: "The UDP door Tailscale listens on, opened on the uplink so other tunnel devices can reach this router directly. 0 keeps it closed; the tunnel then goes through Tailscale's relays, which is slower.",
    unit: "UDP port",
    default: 41_641,
    min: 0,
    max: 65_535,
};

pub const ICMP_RATE: Parameter = Parameter {
    key: "icmp_per_second",
    label: "Most error and ping answers per second",
    help: "How many error messages and pings from the uplink the router takes in each second; more are dropped, so nobody can flood it with them. firewall4 uses 1000.",
    unit: "packets per second",
    default: 1_000,
    min: 1,
    max: 100_000,
};

pub const SYN_RATE: Parameter = Parameter {
    key: "new_connections_per_second",
    label: "Most new connections per second from the uplink",
    help: "New connections from the internet to doors you opened, per second, before the rest are dropped (a SYN-flood shield). firewall4 uses 25.",
    unit: "connections per second",
    default: 25,
    min: 1,
    max: 100_000,
};

pub const SYN_BURST: Parameter = Parameter {
    key: "new_connections_burst",
    label: "Burst of new connections allowed",
    help: "How many new connections may arrive at once before the per-second limit starts. firewall4 uses 50.",
    unit: "connections",
    default: 50,
    min: 1,
    max: 100_000,
};

/// The longest list of connection names the form takes.
const NAMES_TEXT_MOST: usize = 256;

/// The most doors the owner may open to the internet.
const MOST_OPEN_DOORS: usize = 64;

/// Doors that never open to the uplink because the router would then serve
/// names or addresses to the internet (`docs/standard.md` A-08): DNS (53,
/// RFC 1035), DHCP (67, RFC 2131), DHCPv6 (547, RFC 9915).
const NEVER_TO_THE_UPLINK: &[(u16, &str)] =
    &[(53, "name lookups (DNS)"), (67, "handing out addresses (DHCP)"), (547, "handing out IPv6 addresses (DHCPv6)")];

pub struct Gatekeeper;

/// What the owner wants. Stored as `gatekeeper.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Load wick's own firewall table.
    pub on: bool,
    pub home: Vec<IfName>,
    pub uplink: Vec<IfName>,
    pub tunnel: Vec<IfName>,
    pub guest: Vec<IfName>,
    pub containers: Vec<IfName>,
    /// Doors on the router itself opened to the internet.
    pub open_doors: Vec<OpenDoor>,
    pub answer_pings: bool,
    pub tunnel_to_home: bool,
    pub tunnel_to_uplink: bool,
    /// What the router does with a knock from the uplink it does not let in.
    pub knocks: Knock,
    #[serde(default)]
    pub tuning: Tuning,
}

/// A door on the router opened to the internet: `tcp 443`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenDoor {
    pub protocol: Protocol,
    pub ports: Ports,
}

impl OpenDoor {
    pub fn line(&self) -> String {
        format!("{} {}", self.protocol.word(), self.ports)
    }
}

/// Answer a turned-away knock with "closed" (reject: TCP reset, or ICMP
/// "port unreachable"), or say nothing (drop).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Knock {
    #[default]
    Reject,
    Drop,
}

/// A group of connections treated alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Home,
    Uplink,
    Tunnel,
    Guest,
    Containers,
}

impl Zone {
    pub const ALL: [Zone; 5] = [Zone::Home, Zone::Uplink, Zone::Tunnel, Zone::Guest, Zone::Containers];

    pub fn word(self) -> &'static str {
        match self {
            Zone::Home => "home",
            Zone::Uplink => "uplink",
            Zone::Tunnel => "tunnel",
            Zone::Guest => "guest",
            Zone::Containers => "containers",
        }
    }

    /// The form key of its list.
    fn key(self) -> &'static str {
        self.word()
    }

    pub fn members(self, s: &Settings) -> &[IfName] {
        match self {
            Zone::Home => &s.home,
            Zone::Uplink => &s.uplink,
            Zone::Tunnel => &s.tunnel,
            Zone::Guest => &s.guest,
            Zone::Containers => &s.containers,
        }
    }

    fn members_mut(self, s: &mut Settings) -> &mut Vec<IfName> {
        match self {
            Zone::Home => &mut s.home,
            Zone::Uplink => &mut s.uplink,
            Zone::Tunnel => &mut s.tunnel,
            Zone::Guest => &mut s.guest,
            Zone::Containers => &mut s.containers,
        }
    }
}

/// The zone a connection is in, under these settings.
pub fn zone_of(s: &Settings, interface: &str) -> Option<Zone> {
    let listed = Zone::ALL.into_iter().find(|zone| zone.members(s).iter().any(|n| n.as_str() == interface));
    listed.or_else(|| is_wireguard(interface).then_some(Zone::Tunnel))
}

/// Would the router take a new TCP knock on `port` arriving through a
/// connection in `zone`? This is the rule the way writes; the lock-out
/// check asks it. Loopback is always taken (the way's first rule).
pub fn router_takes(s: &Settings, zone: Option<Zone>, port: u16, admin_doors: &[u16]) -> bool {
    if !s.on {
        return true;
    }
    match zone {
        Some(Zone::Home | Zone::Tunnel) => true,
        Some(Zone::Uplink) => {
            !admin_doors.contains(&port) && s.open_doors.iter().any(|d| d.protocol.meets(Protocol::Tcp) && d.ports.holds(port))
        }
        Some(Zone::Guest) => port == DNS_PORT,
        Some(Zone::Containers) | None => false,
    }
}

/// WireGuard interfaces: in the tunnel zone whatever the lists say, as an
/// nftables interface wildcard (`iifname "wg*"`).
pub const WIREGUARD_NAMES: &str = "wg*";

/// Is this a WireGuard interface by its name (`wg0`, `wg-office`)?
pub fn is_wireguard(interface: &str) -> bool {
    interface.starts_with("wg")
}

/// A WireGuard profile NetworkManager has, as the gatekeeper meets it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WireGuardDoor {
    /// The profile (`wick-wg0`).
    pub profile: String,
    /// Its interface (`wg0`), if the profile names one.
    pub interface: Option<String>,
    /// The UDP port it listens on; `None` when the kernel picks one (`0`)
    /// or it could not be read.
    pub port: Option<u16>,
}

/// Name lookups (DNS, RFC 1035): the one TCP door guests may use.
pub const DNS_PORT: u16 = 53;

/// What the machine is doing, as this job sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// Every interface and its addresses (`ip -j addr`).
    pub interfaces: Vec<Interface>,
    /// The connections the roads to the internet leave by now.
    pub uplinks_now: Vec<String>,
    /// Every socket, if `ss` could be read.
    pub sockets: Option<Vec<Socket>>,
    /// SSH's door and every door sshd or wickd listens on.
    pub admin_doors: Vec<u16>,
    /// The whole running ruleset, if `nft` could be read.
    pub ruleset: Option<Ruleset>,
    /// The gatekeeper's own table is loaded.
    pub running: bool,
    /// How the running table differs from its file, if it does.
    pub drift: Option<String>,
    /// The boot file loads wick's tables.
    pub at_boot: bool,
    /// The WireGuard profiles NetworkManager has (`nmcli`), with their doors.
    pub wireguard: Vec<WireGuardDoor>,
    pub source: String,
    pub notes: Vec<String>,
}

/// Someone talking to an admin door right now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visitor {
    pub from: IpAddr,
    pub door: u16,
    /// The connection it came through (the interface holding the router's
    /// side of it).
    pub through: Option<String>,
}

impl Seen {
    /// Who is talking to an admin door right now.
    pub fn visitors(&self) -> Vec<Visitor> {
        let sockets = self.sockets.as_deref().unwrap_or_default();
        ss::admin_conversations(sockets, &self.admin_doors)
            .into_iter()
            .filter_map(|s| Some(Visitor { from: s.peer?, door: s.local_port, through: interface_holding(&self.interfaces, s.local) }))
            .collect()
    }

    /// The bridge an interface is a port of, if it is one.
    fn bridge_of(&self, interface: &str) -> Option<&str> {
        self.interfaces.iter().find(|i| i.ifname == interface).and_then(|i| i.master.as_deref())
    }
}

impl Job for Gatekeeper {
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
        let names = |zone: Zone, label: &str, expert: &str, help: &str| {
            Field::new(zone.key(), label, expert, help, FieldKind::Text { max_len: NAMES_TEXT_MOST }, names_text(zone.members(s)))
        };
        let doors: Vec<String> = s.open_doors.iter().map(OpenDoor::line).collect();
        let mut fields = vec![
            Field::new(
                "on",
                "Gatekeeper on",
                "load table inet wick_gatekeeper",
                "On: the router guards its own doors with the zones below. Off: wick loads no firewall of its own.",
                FieldKind::Toggle,
                on_off(s.on),
            ),
            names(
                Zone::Home,
                "Home connections",
                "zone home: input accept; forward to uplink, tunnel, home",
                "The family's networks, by connection name, separated by spaces (br-wick). Devices here may reach the router and the internet.",
            ),
            names(
                Zone::Uplink,
                "Uplink connections",
                "zone uplink (WAN): input reject, forward drop",
                "The connections to the internet (the hotel Wi-Fi adapter, a cable). Strangers knocking here are turned away.",
            ),
            names(
                Zone::Tunnel,
                "Tunnel connections",
                "zone tunnel (VPN): input accept",
                "Private roads from far away (tailscale0). Devices on them may reach the router, like home devices.",
            ),
            names(
                Zone::Guest,
                "Guest connections",
                "zone guest: input DHCP and DNS only; forward to uplink only",
                "Visitors' networks (br-guest). Guests get an address, names and the internet, nothing else.",
            ),
            names(
                Zone::Containers,
                "Container connections",
                "zone containers: no input; forward to uplink and each other",
                "Docker's networks (docker0, br-...). Containers reach the internet, never the router or the home.",
            ),
            Field::new(
                "open_doors",
                "Doors open to the internet",
                "input accept on the uplink: <tcp|udp|both> <port or range>",
                "Doors on the router itself that strangers may knock on, one per line. The admin doors (SSH, this page) never open.",
                FieldKind::Lines { example: "tcp 443".into(), max_lines: MOST_OPEN_DOORS },
                doors.join("\n"),
            ),
            Field::new(
                "answer_pings",
                "Answer pings from the internet",
                "accept ICMP/ICMPv6 echo-request on the uplink, rate-limited",
                "On: the router says \"I am here\" when someone pings it, which helps tell whether the line works.",
                FieldKind::Toggle,
                on_off(s.answer_pings),
            ),
            Field::new(
                "tunnel_to_home",
                "Tunnel devices may reach home devices",
                "forward tunnel -> home",
                "On: from far away over the tunnel you can reach the printer or a camera at home, not only the router.",
                FieldKind::Toggle,
                on_off(s.tunnel_to_home),
            ),
            Field::new(
                "tunnel_to_uplink",
                "Tunnel devices may use the uplink",
                "forward tunnel -> uplink (exit node)",
                "On: a tunnel device may send its internet traffic out through this router's uplink (a Tailscale exit node).",
                FieldKind::Toggle,
                on_off(s.tunnel_to_uplink),
            ),
            Field::new(
                "knocks",
                "Strangers' knocks",
                "uplink input policy: reject or drop",
                "Answer \"closed\" (quick for honest mistakes) or say nothing (gives scanners less to learn). Either way nobody gets in.",
                FieldKind::Choice {
                    options: vec![Choice::new("reject", "Answer \"closed\" (reject)"), Choice::new("drop", "Say nothing (drop)")],
                },
                match s.knocks {
                    Knock::Reject => "reject",
                    Knock::Drop => "drop",
                },
            )
            .advanced(),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (key, slot) in [("on", &mut s.on), ("answer_pings", &mut s.answer_pings), ("tunnel_to_home", &mut s.tunnel_to_home)] {
            if let Some(value) = changes.get(key) {
                *slot = value == "on";
            }
        }
        if let Some(value) = changes.get("tunnel_to_uplink") {
            s.tunnel_to_uplink = value == "on";
        }
        for zone in Zone::ALL {
            if let Some(text) = changes.get(zone.key()) {
                match parse_names(text) {
                    Ok(names) => *zone.members_mut(s) = names,
                    Err(why) => problems.push(Problem::about(zone.key(), why)),
                }
            }
        }
        if let Some(lines) = changes.get("open_doors") {
            s.open_doors.clear();
            for (number, line) in lines.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
                match parse_door(line) {
                    Ok(door) => s.open_doors.push(door),
                    Err(why) => problems.push(Problem::about("open_doors", format!("Line {}: {why}", number + 1))),
                }
            }
        }
        match changes.get("knocks") {
            Some("drop") => s.knocks = Knock::Drop,
            Some(_) => s.knocks = Knock::Reject,
            None => {}
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        let mut problems = check_zones(settings, seen);
        problems.extend(check_doors(settings, seen));
        problems.extend(check_lock_out(settings, seen));
        problems
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }
}

/// `tcp 443`, `udp 51820`, `both 3478-3479`.
fn parse_door(line: &str) -> Result<OpenDoor, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [protocol, ports] = words.as_slice() else {
        return Err("write tcp, udp or both, then a door number or range, like: tcp 443".into());
    };
    Ok(OpenDoor { protocol: Protocol::parse(protocol)?, ports: Ports::parse(ports)? })
}

/// Each connection in one zone at most; never the router's own loopback;
/// never a port of a bridge (the bridge is what the firewall sees).
fn check_zones(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (index, zone) in Zone::ALL.iter().enumerate() {
        for name in zone.members(s) {
            if name.as_str() == "lo" {
                problems
                    .push(Problem::about(zone.key(), "lo is the router talking to itself; it is always allowed and belongs in no zone."));
            }
            if let Some(other) = Zone::ALL[..index].iter().find(|other| other.members(s).contains(name)) {
                problems.push(Problem::about(
                    zone.key(),
                    format!("{name} is in both the {} and the {} zone; a connection belongs to one zone.", other.word(), zone.word()),
                ));
            }
            if is_wireguard(name.as_str()) && *zone != Zone::Tunnel {
                problems.push(Problem::about(
                    zone.key(),
                    format!("{name} is a WireGuard tunnel; WireGuard tunnels (wg*) are always in the tunnel zone."),
                ));
            }
            if let Some(bridge) = seen.bridge_of(name.as_str()) {
                problems.push(Problem::about(
                    zone.key(),
                    format!(
                        "{name} is a port of the bridge {bridge}; the gatekeeper sees its traffic as {bridge}'s, so list {bridge} instead."
                    ),
                ));
            }
        }
    }
    problems
}

/// Doors opened to the internet: never an admin door, never DNS or DHCP,
/// and no two that overlap.
fn check_doors(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (index, door) in s.open_doors.iter().enumerate() {
        let problem = |says: String| Problem::about("open_doors", says);
        if door.protocol.meets(Protocol::Tcp) {
            if let Some(admin) = seen.admin_doors.iter().find(|p| door.ports.holds(**p)) {
                problems.push(problem(format!(
                    "{}: door {admin} is an admin door (SSH or this page) and never opens to the internet. Reach the router over the tunnel instead.",
                    door.line()
                )));
            }
        }
        for (port, what) in NEVER_TO_THE_UPLINK {
            if door.ports.holds(*port) {
                problems
                    .push(problem(format!("{}: door {port} is for {what}, which the router never offers to the internet.", door.line())));
            }
        }
        if s.open_doors[..index].iter().any(|other| other.protocol.meets(door.protocol) && other.ports.overlaps(&door.ports)) {
            problems.push(problem(format!("{} overlaps a door listed before it; keep one.", door.line())));
        }
    }
    problems
}

/// The lock-out check: every conversation with an admin door going on now
/// must still be let in by the new settings, or the plan is refused.
fn check_lock_out(s: &Settings, seen: &Seen) -> Vec<Problem> {
    if !s.on {
        return Vec::new();
    }
    let mut problems = Vec::new();
    if seen.sockets.is_none() {
        problems.push(Problem::general(
            "Who is talking to the router right now could not be read (ss), so the gatekeeper cannot check that you would not be shut out. Nothing can be planned until it can.",
        ));
        return problems;
    }
    for visitor in seen.visitors() {
        let through = visitor.through.as_deref().unwrap_or("an unknown connection");
        if through == "lo" {
            continue;
        }
        let zone = visitor.through.as_deref().and_then(|i| zone_of(s, i));
        if router_takes(s, zone, visitor.door, &seen.admin_doors) {
            continue;
        }
        let where_ = match zone {
            Some(zone) => format!("{through} (the {} zone)", zone.word()),
            None => format!("{through}, which these settings put in no zone"),
        };
        problems.push(Problem::general(format!(
            "You (or someone) are talking to the router right now from {} on door {}, through {where_}. These settings would turn away the next knock from there, so you could be shut out. Put {through} in the home or tunnel connections, or connect from home or over the tunnel first, then plan again.",
            visitor.from, visitor.door
        )));
    }
    problems
}

/// First-start settings from what the machine shows: the uplink is where
/// the roads to the internet leave; the tunnel is Tailscale's or
/// WireGuard's connection; home is `br-wick` and the bridges NetworkManager
/// shares; containers are the connections Docker's own tables name. The
/// gatekeeper starts off: turning it on is the owner's choice.
pub fn first_settings(seen: &Seen, running: bool) -> Settings {
    let exists = |name: &str| seen.interfaces.iter().any(|i| i.ifname == name && i.master.is_none() && name != "lo");
    let take = |names: Vec<String>| -> Vec<IfName> {
        let mut out: Vec<IfName> = Vec::new();
        for name in names {
            if let Ok(name) = IfName::parse(&name) {
                if exists(name.as_str()) && !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    };
    let ruleset = seen.ruleset.clone().unwrap_or_default();
    let uplink = take(seen.uplinks_now.clone());
    let tunnel = take(
        seen.interfaces
            .iter()
            .map(|i| i.ifname.clone())
            .filter(|n| n.starts_with("tailscale") || n.starts_with("wg"))
            .filter(|n| !seen.uplinks_now.contains(n))
            .collect(),
    );
    let shared: Vec<String> = ruleset.tables.iter().filter_map(|t| t.name.strip_prefix("nm-shared-")).map(String::from).collect();
    let home = take(std::iter::once("br-wick".to_string()).chain(shared).filter(|n| n != "br-guest").collect());
    let guest = take(vec!["br-guest".to_string()]);
    let zoned: Vec<&IfName> = home.iter().chain(&uplink).chain(&tunnel).chain(&guest).collect();
    let named: Vec<String> = ruleset
        .foreign()
        .iter()
        .filter(|t| t.made_by.contains("Docker"))
        .flat_map(|t| ruleset.interfaces_in(&t.family, &t.name))
        .filter(|n| !zoned.iter().any(|z| z.as_str() == n))
        .collect();
    let containers = take(named);
    Settings {
        on: running,
        home,
        uplink,
        tunnel,
        guest,
        containers,
        open_doors: Vec::new(),
        answer_pings: true,
        tunnel_to_home: true,
        tunnel_to_uplink: false,
        knocks: Knock::Reject,
        tuning: Tuning::default(),
    }
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut cards = vec![status_card(s, seen), zones_card(s, seen), doors_card(s, seen)];
    cards.push(foreign_card(seen));
    cards.push(live_card(seen));
    cards.push(Node::not_here(&[
        (
            "ip-sets",
            "Named lists of addresses for rules to use (LuCI's IP Sets): not offered. A rule here names zones and doors; one device is the access rules' work.",
        ),
        (
            "shields",
            "Dropping packets whose source address cannot be from the network they came in on (BCP 38, RFC 2827): the kernel's reverse-path filter (rp_filter) does this; the road rules page reads it and says when it matters. It is not changed here.",
        ),
    ]));
    Node::column(cards)
}

fn status_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("policy"), Node::heading("Is the gatekeeper on?")];
    let (word, status) = match (s.on, seen.running) {
        (true, true) => ("on, and its rules are loaded", Status::Ok),
        (true, false) => ("on in the settings, but its rules are not loaded", Status::Warning),
        (false, true) => ("off in the settings, but its rules are still loaded", Status::Warning),
        (false, false) => ("off: wick guards nothing of its own", Status::Problem),
    };
    card.push(Node::row(vec![Node::badge(word, status), Node::muted("table inet wick_gatekeeper")]));
    if !s.on {
        let open = open_to_the_uplink(seen);
        if !open.is_empty() {
            card.push(Node::body(format!(
                "Listening on every address or on the uplink's own, with nothing of wick's in front, so the uplink can knock on them right now: {}. Turn the gatekeeper on to close them to the uplink.",
                open.join(", ")
            )));
        }
    }
    let boot = if seen.at_boot {
        Node::badge("loaded at boot", Status::Ok)
    } else {
        Node::badge("not loaded at boot: see the guide, \"At boot\"", Status::Warning)
    };
    card.push(boot);
    if let Some(drift) = &seen.drift {
        card.push(Node::row(vec![Node::badge("changed by hand", Status::Warning), Node::body(drift.clone())]));
    }
    card.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        card.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    Node::card(card)
}

/// Listening doors reachable from the uplink when nothing guards them:
/// sockets on every address, or on an uplink address. `tcp 22 (sshd)`.
fn open_to_the_uplink(seen: &Seen) -> Vec<String> {
    let mut doors: Vec<String> = Vec::new();
    for socket in seen.sockets.iter().flatten().filter(|s| s.is_listening()) {
        let on_uplink = interface_holding(&seen.interfaces, socket.local).is_some_and(|i| seen.uplinks_now.contains(&i));
        if ss::everywhere(socket) || on_uplink {
            let who = socket.programs.first().map(|p| format!(" ({p})")).unwrap_or_default();
            let door = format!("{} {}{who}", socket.protocol, socket.local_port);
            if !doors.contains(&door) {
                doors.push(door);
            }
        }
    }
    doors
}

fn zones_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let says = |zone: Zone| -> (&'static str, String) {
        match zone {
            Zone::Home => ("everything", "uplink, tunnel, other home networks".to_string()),
            Zone::Uplink => ("only replies, errors, its own DHCP and tunnel doors, and doors you opened", "nothing new".into()),
            Zone::Tunnel => (
                "everything",
                match (s.tunnel_to_home, s.tunnel_to_uplink) {
                    (true, true) => "home, uplink".into(),
                    (true, false) => "home".into(),
                    (false, true) => "uplink".into(),
                    (false, false) => "nothing".into(),
                },
            ),
            Zone::Guest => ("an address and names (DHCP, DNS)", "uplink only".into()),
            Zone::Containers => ("nothing", "uplink, other containers".into()),
        }
    };
    let rows = Zone::ALL
        .iter()
        .map(|zone| {
            let (router, onward) = says(*zone);
            let members = zone.members(s);
            let mut shown = if members.is_empty() { "(none)".to_string() } else { names_text(members) };
            if *zone == Zone::Tunnel {
                shown = if members.is_empty() { WIREGUARD_NAMES.to_string() } else { format!("{shown} {WIREGUARD_NAMES}") };
            }
            vec![Node::body(zone.word()), Node::code(shown), Node::body(router), Node::body(onward)]
        })
        .collect();
    let columns = vec![
        ColumnName::new("zone", "firewall zone"),
        ColumnName::new("connections", "interfaces"),
        ColumnName::new("may reach the router", "input"),
        ColumnName::new("may go on to", "forward"),
    ];
    let mut card = vec![Node::anchor("zones"), Node::heading("Zones"), Node::Table { columns, rows }];
    let unzoned: Vec<String> = seen
        .interfaces
        .iter()
        .filter(|i| i.ifname != "lo" && i.master.is_none() && zone_of(s, &i.ifname).is_none())
        .map(|i| i.ifname.clone())
        .collect();
    if !unzoned.is_empty() {
        card.push(Node::body(format!(
            "In no zone, so turned away at the door and never let through: {}. Put one in a zone if it should work.",
            unzoned.join(", ")
        )));
    }
    let off_road: Vec<&String> = seen.uplinks_now.iter().filter(|u| zone_of(s, u) != Some(Zone::Uplink)).collect();
    if !off_road.is_empty() {
        card.push(Node::row(vec![
            Node::badge("check", Status::Warning),
            Node::body(format!(
                "The road to the internet leaves through {}, which is not in the uplink zone.",
                off_road.iter().map(|u| u.as_str()).collect::<Vec<_>>().join(", ")
            )),
        ]));
    }
    Node::card(card)
}

fn doors_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("rules"), Node::heading("Doors")];
    let opened =
        if s.open_doors.is_empty() { "none".to_string() } else { s.open_doors.iter().map(OpenDoor::line).collect::<Vec<_>>().join(", ") };
    card.push(Node::body(format!("Open to the internet: {opened}.")));
    let tunnel = s.tuning.get(&TUNNEL_PORT);
    if tunnel > 0 {
        card.push(Node::body(format!("The tunnel's own door: udp {tunnel} (Tailscale talks to other devices directly through it).")));
    }
    for door in &seen.wireguard {
        let interface = door.interface.clone().unwrap_or_else(|| "no interface named".into());
        card.push(Node::body(match door.port {
            Some(port) => format!("A WireGuard tunnel's door: udp {port} ({}, {interface}), so other ends can reach it.", door.profile),
            None => format!(
                "The WireGuard tunnel {} ({interface}) has no fixed port, so no door is opened for it: set its port on the Tunnel page.",
                door.profile
            ),
        }));
    }
    let admin: Vec<String> = seen.admin_doors.iter().map(u16::to_string).collect();
    card.push(Node::body(format!(
        "Admin doors (SSH, and the doors sshd and wickd listen on): tcp {}. They never open to the uplink.",
        admin.join(", ")
    )));
    let visitors = seen.visitors();
    if !visitors.is_empty() {
        let rows = visitors
            .iter()
            .map(|v| {
                let through = v.through.clone().unwrap_or_else(|| "?".into());
                let zone = v.through.as_deref().and_then(|i| zone_of(s, i)).map_or("no zone", Zone::word);
                vec![Node::body(v.from.to_string()), Node::body(v.door.to_string()), Node::body(format!("{through} ({zone})"))]
            })
            .collect();
        let columns = vec![
            ColumnName::new("talking from", "peer address"),
            ColumnName::new("door", "local port"),
            ColumnName::new("through", "interface (zone)"),
        ];
        card.push(Node::muted("Talking to an admin door right now (a plan that would shut any of them out is refused):"));
        card.push(Node::Table { columns, rows });
    }
    card.push(Node::muted(
        "Apps cannot open doors here by themselves (UPnP, NAT-PMP, PCP): see Door forwarding. Raw rule text is not taken: every rule comes from the settings above.",
    ));
    Node::card(card)
}

fn foreign_card(seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::heading("Other firewalls on this router")];
    let Some(ruleset) = &seen.ruleset else {
        card.push(Node::muted("The running rules could not be read."));
        return Node::card(card);
    };
    let foreign = ruleset.foreign();
    if foreign.is_empty() {
        card.push(Node::muted("None: wick's tables are the only ones."));
    }
    card.push(Node::muted(
        "wick never changes these. Every one of them still applies: a packet must get past all of them, and a drop in any one wins.",
    ));
    for table in foreign {
        card.push(Node::row(vec![
            Node::code(format!("table {} {}", table.family, table.name)),
            Node::body(format!("by {}", table.made_by)),
            Node::muted(format!(
                "{} rules, {} of them turn traffic away; runs at: {}",
                table.rules,
                table.refusals,
                table.hooks.join(", ")
            )),
        ]));
        let rules: Vec<String> = ruleset.rules_of(&table.family, &table.name).map(|r| format!("{}: {}", r.chain, r.shown())).collect();
        if !rules.is_empty() {
            card.push(Node::code(rules.join("\n")));
        }
    }
    Node::card(card)
}

fn live_card(seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("live"), Node::heading("The gatekeeper's own rules, as they run")];
    let rules: Vec<String> = seen
        .ruleset
        .iter()
        .flat_map(|r| r.rules_of("inet", nftables::TABLE.name))
        .map(|r| format!("{}: {}  ({})", r.chain, r.shown(), r.comment.clone().unwrap_or_else(|| "no reason given: added by hand?".into())))
        .collect();
    if rules.is_empty() {
        card.push(Node::muted("None loaded."));
    } else {
        card.push(Node::code(rules.join("\n")));
    }
    Node::card(card)
}

/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Gatekeeper).way(nftables::Nftables).build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::{fixture, ip, nft};

    fn seen() -> Seen {
        let interfaces = ip::parse_interfaces(&fixture("ip-addr.json")).unwrap_or_default();
        let sockets = ss::parse_sockets(&fixture("ss-tuanp.txt"));
        let admin_doors = ss::admin_doors(&sockets);
        Seen {
            interfaces,
            uplinks_now: vec!["wlx020000000a90".into()],
            sockets: Some(sockets),
            admin_doors,
            ruleset: nft::parse_ruleset(&fixture("nft-ruleset.json")).ok(),
            ..Seen::default()
        }
    }

    fn on() -> Settings {
        Settings { on: true, ..first_settings(&seen(), false) }
    }

    fn says(problems: &[Problem]) -> String {
        problems.iter().map(|p| p.says.as_str()).collect::<Vec<_>>().join(" | ")
    }

    fn names(text: &str) -> Vec<IfName> {
        parse_names(text).unwrap_or_default()
    }

    #[test]
    fn first_start_finds_the_boards_zones_and_stays_off() {
        let s = first_settings(&seen(), false);
        assert!(!s.on);
        assert_eq!(names_text(&s.home), "br-wick");
        assert_eq!(names_text(&s.uplink), "wlx020000000a90");
        assert_eq!(names_text(&s.tunnel), "tailscale0");
        assert_eq!(names_text(&s.containers), "docker0 br-a64306831755 br-aee2f3cc9290");
        assert!(s.guest.is_empty(), "there is no br-guest yet");
    }

    #[test]
    fn the_boards_settings_turned_on_have_no_problem() {
        assert_eq!(says(&Gatekeeper.check(&on(), &seen())), "");
    }

    #[test]
    fn a_connection_in_two_zones_is_a_problem() {
        let s = Settings { guest: names("br-wick"), ..on() };
        assert!(says(&check_zones(&s, &seen())).contains("br-wick is in both the home and the guest zone"));
    }

    #[test]
    fn a_bridge_port_or_loopback_in_a_zone_is_a_problem() {
        let s = Settings { guest: names("wlp3s0 lo"), ..on() };
        let all = says(&check_zones(&s, &seen()));
        assert!(all.contains("wlp3s0 is a port of the bridge br-wick") && all.contains("lo is the router talking to itself"));
    }

    #[test]
    fn admin_dns_and_dhcp_doors_never_open_to_the_internet() {
        for (line, why) in [
            ("tcp 22", "admin door"),
            ("tcp 8000-9000", "door 8088 is an admin door"),
            ("both 53", "name lookups"),
            ("udp 67", "handing out addresses"),
        ] {
            let s = Settings { open_doors: vec![parse_door(line).unwrap_or_else(|e| panic!("{e}"))], ..on() };
            assert!(says(&check_doors(&s, &seen())).contains(why), "{line}");
        }
        let fine = Settings { open_doors: vec![parse_door("tcp 443").unwrap_or_else(|e| panic!("{e}"))], ..on() };
        assert!(check_doors(&fine, &seen()).is_empty());
    }

    #[test]
    fn overlapping_doors_are_a_problem() {
        let doors = ["tcp 8000-8010", "both 8005"].iter().map(|l| parse_door(l).unwrap_or_else(|e| panic!("{e}"))).collect();
        let s = Settings { open_doors: doors, ..on() };
        assert!(says(&check_doors(&s, &seen())).contains("overlaps a door listed before it"));
    }

    #[test]
    fn a_door_line_must_say_protocol_and_door() {
        assert!(parse_door("tcp").is_err());
        assert!(parse_door("icmp 1").is_err());
        assert!(parse_door("tcp 0").is_err());
        assert!(parse_door("tcp 80 accept").is_err());
    }

    #[test]
    fn taking_the_tunnel_out_of_its_zone_would_shut_out_the_ssh_session_and_is_refused() {
        let s = Settings { tunnel: Vec::new(), ..on() };
        let all = says(&check_lock_out(&s, &seen()));
        assert!(all.contains("from 100.71.1.33 on door 22, through tailscale0, which these settings put in no zone"), "{all}");
    }

    #[test]
    fn moving_the_home_bridge_to_the_guest_zone_would_shut_out_the_phone_and_is_refused() {
        let s = Settings { home: Vec::new(), guest: names("br-wick"), ..on() };
        assert!(says(&check_lock_out(&s, &seen())).contains("from 10.77.0.203 on door 8088, through br-wick (the guest zone)"));
    }

    #[test]
    fn an_owner_on_the_uplink_cannot_turn_the_gatekeeper_on_from_there() {
        let mut seen = seen();
        // Synthetic: an SSH session from the hotel's network to the router's
        // uplink address.
        seen.sockets = Some(ss::parse_sockets("tcp ESTAB 0 0 192.168.10.212:22 192.168.10.5:50000 users:((\"sshd\",pid=1,fd=4))\n"));
        assert!(says(&check_lock_out(&on(), &seen)).contains("from 192.168.10.5 on door 22, through wlx020000000a90 (the uplink zone)"));
        let off = Settings { on: false, ..on() };
        assert!(check_lock_out(&off, &seen).is_empty(), "turning it off can never shut anyone out");
    }

    #[test]
    fn without_knowing_who_is_connected_nothing_is_planned() {
        let seen = Seen { sockets: None, ..seen() };
        assert!(says(&check_lock_out(&on(), &seen)).contains("could not be read (ss)"));
    }

    #[test]
    fn the_router_takes_admin_knocks_only_from_home_and_the_tunnel() {
        let s = on();
        let doors = [22, 8088];
        assert!(router_takes(&s, Some(Zone::Home), 22, &doors));
        assert!(router_takes(&s, Some(Zone::Tunnel), 8088, &doors));
        for zone in [Some(Zone::Uplink), Some(Zone::Guest), Some(Zone::Containers), None] {
            assert!(!router_takes(&s, zone, 22, &doors), "{zone:?}");
        }
        assert!(router_takes(&s, Some(Zone::Guest), 53, &doors), "guests may look up names");
    }

    #[test]
    fn the_page_warns_that_ssh_answers_the_uplink_while_the_gatekeeper_is_off() {
        let text = page(&first_settings(&seen(), false), &seen()).labels().join("\n");
        assert!(text.contains("off: wick guards nothing of its own"));
        assert!(text.contains("so the uplink can knock on them right now: udp 59138 (avahi-daemon)"));
        assert!(text.contains("tcp 22 (sshd)"));
        assert!(text.contains("table ip nm-shared-br-wick") && text.contains("by NetworkManager's shared mode"));
        assert!(text.contains("In no zone, so turned away at the door and never let through: end0, enx020000000e70"));
    }
}
