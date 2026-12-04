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
//! | tunnel | everything but the admin doors (those only from the tunnels you chose) | home, uplink (each a switch, off at first) |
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
//! **WireGuard tunnels** are zoned by name like every other connection: the
//! tunnel job makes `wg0` through NetworkManager, and the first start puts
//! the ones it finds in the tunnel zone; one made later is in no zone, so it
//! is turned away until the owner lists it (`docs/standard.md` B-10, J-03).
//! Putting a `wg*` name in another zone is a problem. The **admin doors**
//! (SSH on 22, and whatever doors sshd and wickd listen on) answer only
//! loopback, the home connections and the tunnels the owner chose (Tailscale
//! at first), whatever address a knock is for: Linux answers a packet for
//! any of its addresses on any connection (the weak host model), so the
//! table, not the listen address, is the boundary (round-2 judging WB2-02,
//! WB2-11; `docs/standard.md` A-01, J-03).
//!
//! **Machine facts, not frozen lists.** The uplink zone in the table is the
//! owner's list plus every connection a road to the internet leaves through
//! now, in any routing table (a spare uplink waiting with a higher cost
//! included), so failover is not dropped (NW-02). The home networks' own
//! addresses, read from the machine, are the only sources the home may send
//! to the internet from (BCP 38, RFC 6092 REC-5); unique local IPv6 never
//! crosses the uplink (REC-7); addresses that cannot come from the internet
//! are turned away there (RFC 6890, REC-3, REC-6); and a `prerouting` chain
//! checks that a home device's source address belongs to the connection it
//! came in on (`fib saddr . iif`). The kernel's own safety switches
//! (redirects, source routing, SYN cookies) are kept too ([`hardening`]).
//!
//! **The owner's lists** ([`rules`]). Other zones (a VLAN's bridge, a
//! second guest network), each by name and behaving like home or like
//! guests; rules for traffic passing through, by zone, address or address
//! list, protocol and door (accept, drop or reject); roads by port or
//! protocol, which put a road mark ([`crate::firewall::RoadMark`]) on
//! traffic for the road rules page, with a kill switch ("only through
//! wg0"); address lists, typed or downloaded from an address the owner
//! names, and the lists to turn away in both directions. With "Log what is
//! turned away" on, the kernel writes a rate-limited line for what the
//! uplink and the rules turn away, and the page shows the newest from the
//! journal. IPv6 doors that door forwarding opens (pinholes) pass by their
//! connection mark ([`crate::firewall::PINHOLE_MARK`]).
//!
//! **Known address lists and hardening presets** ([`known`], [`presets`]).
//! Well-known lists of stolen and criminal networks (Spamhaus DROP and
//! DROPv6), each one switch, downloaded and checked like the owner's own
//! lists and turned away through the uplink both ways. And presets: well-
//! known safety rules kept as data (Windows file sharing stays at home, no
//! telnet logins out, no mail straight out on door 25, no discovery answered
//! from the internet, devices ask only the router for names, no IPv6
//! tunnels around the gate), each with why, what might break, how risky it
//! is and where the advice comes from, turned on one by one. Every rule of
//! theirs counts what it turns away, for the page and the metrics.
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

pub mod hardening;
pub mod known;
pub mod nftables;
pub mod presets;
pub mod rules;

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Choice, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::firewall::{interface_holding, names_text, parse_names, Label, Ports, Protocol};
use crate::net::{Cidr, IfName};
use crate::programs::ip::{Interface, Route};
use crate::programs::nft::{Dropped, Ruleset};
use crate::programs::ss::{self, Socket};
use known::{KnownChoice, KnownList, KNOWN};
use presets::{Preset, PresetChoice, Toward, PRESETS};
use rules::{AddressList, Feed, ForwardRule, MarkRule, NamedZone};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "gatekeeper",
    title: "Gatekeeper",
    expert: "Stateful zone firewall (nftables, inet family; RFC 6092, RFC 4890)",
    summary: "Decides which traffic may come in, go out, or pass through.",
    parameters: &[
        TUNNEL_PORT,
        ICMP_RATE,
        SYN_RATE,
        SYN_BURST,
        SYN_SENDERS,
        SYN_SENDER_SECONDS,
        HOME_CONNECTIONS,
        LOG_RATE,
        LOG_LINES,
        MOST_LIST_ADDRESSES,
        LIST_KIB,
        LIST_SECONDS,
    ],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/gatekeeper.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd {
        at_restart: wick_core::AtRestart::Guard {
            table_file: nftables::TABLE.file,
            first_guard_file: nftables::FIRST_GUARD_FILE,
            first_guard: nftables::FIRST_GUARD,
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

pub const SYN_SENDERS: Parameter = Parameter {
    key: "senders_counted",
    label: "Most senders counted at once",
    help: "The new-connection limit from the uplink, and the open-connection limit for home devices, count each sender on its own, so one sender cannot use up everyone's share. This is how many senders each keeps count of at once; a sender past this many is let through uncounted.",
    unit: "senders",
    default: 65_535,
    min: 1_024,
    max: 1_000_000,
};

pub const HOME_CONNECTIONS: Parameter = Parameter {
    key: "most_connections_per_home_device",
    label: "Most connections one home device may hold to the router",
    help: "How many TCP connections one home device may have open to the router itself at once (its pages, names over TCP). More are refused at once, so one device cannot use up the router's room for everyone. A browser opens about six; traffic to the internet is not counted.",
    unit: "connections",
    default: 256,
    min: 16,
    max: 65_535,
};

pub const SYN_SENDER_SECONDS: Parameter = Parameter {
    key: "flood_sender_forgotten_after",
    label: "Seconds before a quiet sender is forgotten",
    help: "A sender that opens no new connection for this long leaves the list of senders being counted, so the list never fills with old ones.",
    unit: "seconds",
    default: 60,
    min: 1,
    max: 3_600,
};

pub const LOG_RATE: Parameter = Parameter {
    key: "logged_drops_per_minute",
    label: "Most logged drops per minute",
    help: "With logging on, at most this many lines a minute for each kind of drop; the rest are dropped without a line, so a flood cannot fill the log. The nftables wiki's example uses 10.",
    unit: "lines per minute",
    default: 10,
    min: 1,
    max: 600,
};

pub const LOG_LINES: Parameter = Parameter {
    key: "log_lines_read",
    label: "Kernel log lines read",
    help: "How many of the newest kernel lines the page reads to find the logged drops.",
    unit: "lines",
    default: 200,
    min: 20,
    max: 2_000,
};

pub const MOST_LIST_ADDRESSES: Parameter = Parameter {
    key: "most_list_addresses",
    label: "Most addresses in all lists",
    help: "The most addresses and networks all address lists may hold together, typed and downloaded. Each costs about 20 bytes in the rules' file, which wickd writes at most answer_limit_kib (4096 KiB unless changed) of.",
    unit: "addresses",
    default: 20_000,
    min: 100,
    max: 150_000,
};

pub const LIST_KIB: Parameter = Parameter {
    key: "largest_list_download_kib",
    label: "Largest address list download",
    help: "A downloaded list bigger than this is not downloaded (curl stops at this size).",
    unit: "KiB",
    default: 1_024,
    min: 16,
    max: 4_096,
};

pub const LIST_SECONDS: Parameter = Parameter {
    key: "list_download_seconds",
    label: "Longest an address list download may take",
    help: "A download still running after this long is stopped, and the list in use stays as it was.",
    unit: "seconds",
    default: 15,
    min: 5,
    max: 120,
};

/// The longest list of connection names the form takes.
const NAMES_TEXT_MOST: usize = 256;

/// The most lines each of the owner's lists takes (zones, rules, roads,
/// address lists, downloaded lists).
const MOST_LINES: usize = 64;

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
    /// Tunnel connections whose devices may reach the admin doors (SSH,
    /// wickd); every other tunnel reaches the router's other services only.
    #[serde(default)]
    pub admin_tunnels: Vec<IfName>,
    pub guest: Vec<IfName>,
    pub containers: Vec<IfName>,
    /// Doors on the router itself opened to the internet.
    pub open_doors: Vec<OpenDoor>,
    pub answer_pings: bool,
    /// Let IPsec (ESP, AH, IKE) from the internet reach home devices' IPv6
    /// addresses, as RFC 6092 asks of a home router by default (REC-21 to
    /// REC-24). On unless the owner turns it off.
    #[serde(default = "ipsec_by_default")]
    pub ipsec_to_home: bool,
    pub tunnel_to_home: bool,
    pub tunnel_to_uplink: bool,
    /// What the router does with a knock from the uplink it does not let in.
    pub knocks: Knock,
    #[serde(default)]
    pub tuning: Tuning,
    /// The owner's own zones (VLAN bridges, a second guest network).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<NamedZone>,
    /// Rules for traffic passing through, in order: the first that matches
    /// decides.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forward_rules: Vec<ForwardRule>,
    /// Roads by port or protocol: road marks for the road rules page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mark_rules: Vec<MarkRule>,
    /// Address lists the owner typed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub address_lists: Vec<AddressList>,
    /// Address lists downloaded from addresses the owner names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feeds: Vec<Feed>,
    /// The lists whose addresses are turned away, in and out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked_lists: Vec<Label>,
    /// Write a rate-limited kernel log line for what is turned away.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub log_drops: bool,
    /// Well-known address lists turned away through the uplink, by id
    /// (Spamhaus DROP).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub known_lists: Vec<KnownChoice>,
    /// Hardening presets turned on, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<PresetChoice>,
    /// A request, not a setting: download the lists again in this plan.
    #[serde(skip)]
    pub fetch_lists: bool,
}

impl Settings {
    /// The presets that are on, in the order the page shows them.
    pub fn presets_on(&self) -> Vec<&'static Preset> {
        PRESETS.iter().filter(|p| self.presets.contains(&PresetChoice::of(p))).collect()
    }

    /// The known address lists that are on.
    pub fn known_on(&self) -> Vec<&'static KnownList> {
        KNOWN.iter().filter(|l| self.known_lists.contains(&KnownChoice::of(l))).collect()
    }

    /// Every list to download: the owner's, then each known list that is
    /// on, under its own name.
    pub fn all_feeds(&self) -> Vec<Feed> {
        self.feeds.iter().cloned().chain(self.known_on().into_iter().filter_map(KnownList::feed)).collect()
    }

    /// Every list turned away through the uplink: the owner's choice, then
    /// each known list that is on.
    pub fn turned_away_lists(&self) -> Vec<Label> {
        self.blocked_lists.iter().cloned().chain(self.known_on().into_iter().filter_map(KnownList::label)).collect()
    }
}

/// RFC 6092 REC-21 to REC-24: a home router lets IPsec through to its
/// IPv6 devices unless told not to.
fn ipsec_by_default() -> bool {
    true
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

/// The zone a connection is in, under these settings: the built-in zone
/// whose list names it, or how the owner's zone that names it behaves, or
/// none (turned away).
pub fn zone_of(s: &Settings, interface: &str) -> Option<Zone> {
    let named = || s.zones.iter().find(|z| z.members.iter().any(|m| m.as_str() == interface)).map(|z| z.like.zone());
    Zone::ALL.into_iter().find(|zone| zone.members(s).iter().any(|n| n.as_str() == interface)).or_else(named)
}

/// The connections a zone word names: a built-in zone (the uplink as the
/// table has it, `uplinks`), or one of the owner's zones; `None` for a
/// word that is no zone.
pub fn zone_members(s: &Settings, uplinks: &[IfName], word: &str) -> Option<Vec<IfName>> {
    if word == Zone::Uplink.word() {
        return Some(uplinks.to_vec());
    }
    let built_in = Zone::ALL.into_iter().find(|z| z.word() == word).map(|z| z.members(s).to_vec());
    built_in.or_else(|| s.zones.iter().find(|z| z.name.as_str() == word).map(|z| z.members.clone()))
}

/// May a knock on an admin door come in through this connection? Only
/// from the home connections listed as such, or from a tunnel the owner
/// chose for it (an owner's zone that behaves like home does not reach the
/// admin doors). Loopback is always taken (the way's first rule).
pub fn admin_allowed(s: &Settings, interface: &str) -> bool {
    s.home.iter().any(|h| h.as_str() == interface)
        || (s.tunnel.iter().any(|t| t.as_str() == interface) && s.admin_tunnels.iter().any(|t| t.as_str() == interface))
}

/// Would the router take a new TCP knock on `port` arriving through
/// `interface`? This is the rule the way writes; the lock-out check asks
/// it. Loopback is always taken (the way's first rule).
pub fn router_takes(s: &Settings, interface: Option<&str>, port: u16, admin_doors: &[u16]) -> bool {
    if !s.on {
        return true;
    }
    if admin_doors.contains(&port) {
        return interface.is_some_and(|i| admin_allowed(s, i));
    }
    match interface.and_then(|i| zone_of(s, i)) {
        Some(Zone::Home | Zone::Tunnel) => true,
        Some(Zone::Uplink) => {
            let opened = s.open_doors.iter().any(|d| d.protocol.meets(Protocol::Tcp) && d.ports.holds(port));
            opened && presets::closes_from_the_uplink(&s.presets_on(), true, port).is_none()
        }
        Some(Zone::Guest) => port == DNS_PORT,
        Some(Zone::Containers) | None => false,
    }
}

/// The uplink connections the table names: the owner's list, and every
/// connection a road to the internet leaves through now (in any routing
/// table, a spare uplink included) that no other zone lists. A machine
/// fact, read at each plan, so failover to a second uplink is never
/// dropped (round-2 judging, NW-02).
pub fn uplink_connections(s: &Settings, seen: &Seen) -> Vec<IfName> {
    let mut out = s.uplink.clone();
    for road in &seen.uplinks_now {
        if zone_of(s, road).is_none() {
            if let Ok(name) = IfName::parse(road) {
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
    }
    out
}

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
    /// The connections the roads to the internet leave by now, in any routing table ([`crate::firewall::roads_out`]).
    pub uplinks_now: Vec<String>,
    /// Every road in every table, both families: the networks behind a home device come from them (NET-24).
    pub routes: Vec<Route>,
    /// Every socket, if `ss` could be read.
    pub sockets: Option<Vec<Socket>>,
    /// SSH's door and every door sshd or wickd listens on.
    pub admin_doors: Vec<u16>,
    /// The whole running ruleset, if `nft` could be read.
    pub ruleset: Option<Ruleset>,
    /// The gatekeeper's own table is loaded (or the first guard, under the
    /// same name).
    pub running: bool,
    /// The table that runs is wick's first guard, the firewall every boot
    /// starts with, not the gatekeeper's kept rules
    /// ([`nftables::FIRST_GUARD`]).
    pub first_guard: bool,
    /// The table that runs is the fallback guard
    /// ([`nftables::FALLBACK_GUARD`]): the first guard would not load at
    /// this boot.
    pub fallback_guard: bool,
    /// How the running table differs from its file, if it does.
    pub drift: Option<String>,
    /// The boot file loads wick's tables.
    pub at_boot: bool,
    /// The WireGuard profiles NetworkManager has (`nmcli`), with their doors.
    pub wireguard: Vec<WireGuardDoor>,
    /// The kernel's safety switches now, in [`hardening::SETTINGS`] order,
    /// if they could be read.
    pub hardening: Option<Vec<String>>,
    /// The hardening drop-in as it is now, if there is one.
    pub hardening_file: Option<String>,
    /// Each road out's own reverse-path value (`conf/<uplink>/rp_filter`), where it could be read.
    pub uplink_rp_filter: Vec<(String, u8)>,
    /// Each connection's own `send_redirects` (`conf/<name>/send_redirects`),
    /// where it could be read (networking NET-10).
    pub send_redirects: Vec<(String, String)>,
    /// `/etc/nftables.conf`, if there is one: does it load wick's files, and
    /// does it flush every table first (NW-15)?
    pub boot_file: Option<String>,
    /// The routes could be read (both families): only then do the roads out say anything (round-2 board, BD-05).
    pub roads_read: bool,
    /// `ip -j addr` could be read.
    pub interfaces_read: bool,
    /// NetworkManager's list (WireGuard doors) could be read.
    pub wireguard_read: bool,
    /// The logged drops from the kernel's journal lines, or why they could
    /// not be read; `None` when not asked.
    pub drops: Option<Result<Vec<Dropped>, String>>,
    /// Each downloaded list, by name, as read from its download.
    pub feeds: Vec<(Label, FeedSeen)>,
    /// When each download that is there was made (seconds since 1970), by list name, where `stat` could read it.
    pub feeds_made: Vec<(Label, u64)>,
    /// Each downloaded list's site, and the addresses its name had when the router looked (K-108, A200).
    pub list_sites: Vec<(String, Vec<IpAddr>)>,
    /// The router's clock now (seconds since 1970), if it could be read.
    pub now: Option<u64>,
    pub source: String,
    pub notes: Vec<String>,
}

/// A downloaded list as the machine has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FeedSeen {
    /// Not downloaded yet.
    Missing,
    /// Read and checked: its networks.
    Read(Vec<Cidr>),
    /// The download is there but was refused: why.
    Refused(String),
    /// It could not be read: why (never a conclusion, BD-05).
    Unreadable(String),
}

impl Seen {
    /// What the machine has for this downloaded list.
    pub fn feed(&self, name: &Label) -> FeedSeen {
        self.feeds.iter().find(|(n, _)| n == name).map_or(FeedSeen::Missing, |(_, f)| f.clone())
    }

    /// How long ago this list was downloaded, in seconds, when both its
    /// file's time and the clock could be read.
    pub fn feed_age(&self, name: &Label) -> Option<u64> {
        let made = self.feeds_made.iter().find(|(n, _)| n == name).map(|(_, at)| *at)?;
        Some(self.now?.saturating_sub(made))
    }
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
                "zone tunnel (VPN): input accept, except the admin doors",
                "Private roads from far away (tailscale0, wg0). Devices on them may reach the router's services, but not SSH or this page unless the next list names them.",
            ),
            Field::new(
                "admin_tunnels",
                "Tunnels that may reach the admin doors",
                "admin doors (SSH, wickd) accepted from these tunnel interfaces",
                "Tunnel connections whose devices may reach SSH and this page (tailscale0). A WireGuard phone that is lost should not get your admin page, so list a tunnel here only if you mean it.",
                FieldKind::Text { max_len: NAMES_TEXT_MOST },
                names_text(&s.admin_tunnels),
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
                "ipsec_to_home",
                "Let IPsec reach home devices over IPv6",
                "accept ESP, AH and IKE (UDP 500, 4500) from the uplink to home IPv6 addresses (RFC 6092 REC-21 to REC-24)",
                "On: a home device with its own IPv6 address can take a VPN (IPsec) connection from outside, as RFC 6092 asks of a home router. Off: only the doors you open below get through.",
                FieldKind::Toggle,
                on_off(s.ipsec_to_home),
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
            Field::new(
                "zones",
                "Other zones",
                "named zones by interface: <name> <home|guest|isolated> <interfaces>",
                "More networks, each a zone of its own (a VLAN's bridge, a second guest network, cameras): a name, how it behaves (home; guest; or isolated, for cameras and smart plugs: the internet only, never the other networks, from the router only an address and names), then its connections. Rules below can name it.",
                FieldKind::Lines { example: "iot isolated br-iot".into(), max_lines: MOST_LINES },
                s.zones.iter().map(NamedZone::line).collect::<Vec<_>>().join("\n"),
            )
            .rows(&["name", "like home, guest or isolated", "connections"]),
            Field::new(
                "forward_rules",
                "Rules for traffic passing through",
                "forward rules: <name> <from> <to> <tcp|udp|both|any> <ports|-> <accept|drop|reject>",
                "Small rules on top of the zones, read in order; the first that fits decides. From and to are a zone, an address or network, @ and a list's name, or any; from may also be a device's hardware address (both its IPv4 and IPv6).",
                FieldKind::Lines { example: "camera-out 10.77.0.20 uplink any - drop".into(), max_lines: MOST_LINES },
                s.forward_rules.iter().map(ForwardRule::line).collect::<Vec<_>>().join("\n"),
            )
            .rows(&["name", "from", "to", "tcp, udp, both or any", "doors (- for all)", "accept, drop or reject"]),
            Field::new(
                "mark_rules",
                "Roads by port or protocol",
                "fwmark rules (prerouting, mangle): <name> <from> <protocol> <ports|-> road <1-7> [only <interface>]",
                "Send some traffic down another road: this puts road mark 1 to 7 on it, and a rule on the Road rules page (mark road 2) picks the road map. \"only wg0\" drops it if it would leave any other way (a kill switch). From may be a device's hardware address (02:00:00:00:00:0d), which marks its IPv4 and IPv6 alike.",
                FieldKind::Lines { example: "games home udp 3074-3076 road 2".into(), max_lines: MOST_LINES },
                s.mark_rules.iter().map(MarkRule::line).collect::<Vec<_>>().join("\n"),
            )
            .rows(&["name", "from", "tcp, udp, both or any", "doors (- for all)", "road 1-7 (and only <connection>)"]),
            Field::new(
                "address_lists",
                "Address lists",
                "named sets (nftables interval sets): <name> <addresses or networks>",
                "Lists of addresses and networks, by name, for the rules above (@name) and for turning away.",
                FieldKind::Lines { example: "nvr 10.77.0.30 10.77.0.31".into(), max_lines: MOST_LINES },
                s.address_lists.iter().map(AddressList::line).collect::<Vec<_>>().join("\n"),
            )
            .rows(&["name", "addresses or networks"]),
            Field::new(
                "feeds",
                "Downloaded address lists",
                "IP feeds over HTTPS (banIP model): <name> <https URL>",
                "Lists the router downloads from an address you name (a country's networks, a list of known attackers), one address or network per line. Checked line by line before use. The site's name is looked up first and the list fetched only from an address on the internet, so a list named now is downloaded at the next Apply.",
                FieldKind::Lines { example: "cn https://example.org/zones/cn.zone".into(), max_lines: MOST_LINES },
                s.feeds.iter().map(Feed::line).collect::<Vec<_>>().join("\n"),
            )
            .rows(&["name", "https address"]),
            Field::new(
                "blocked_lists",
                "Lists to turn away",
                "drop to and from these sets across the uplink",
                "Address lists, by name and separated by spaces, whose addresses the router never talks to through the uplink, either way.",
                FieldKind::Text { max_len: NAMES_TEXT_MOST },
                s.blocked_lists.iter().map(Label::as_str).collect::<Vec<_>>().join(" "),
            ),
        ];
        fields.extend(KNOWN.iter().map(|list| {
            Field::new(
                list.key,
                &format!("Turn away {}", list.title),
                &format!("known IP list over HTTPS: {} ({}), dropped both ways on the uplink", list.url, list.format),
                &format!(
                    "Kept by {}. Usually about {} networks ({} KiB). Licence: {}. Downloaded and checked like your own lists; the router never fetches it more often than once every {} hour(s).",
                    list.maintainer, list.typical_entries, list.typical_kib, list.licence, list.hours_apart
                ),
                FieldKind::Toggle,
                if s.known_lists.contains(&KnownChoice::of(list)) { "on" } else { "off" },
            )
        }));
        fields.extend(PRESETS.iter().map(|preset| {
            Field::new(
                preset.key,
                &format!("Preset: {}", preset.title),
                &format!("hardening preset {} ({} risk): {}", preset.id, preset.risk.word(), preset.references),
                &format!("{} What might break: {}", preset.why, preset.breaks),
                FieldKind::Toggle,
                if s.presets.contains(&PresetChoice::of(preset)) { "on" } else { "off" },
            )
        }));
        fields.extend([
            Field::new(
                "log_drops",
                "Log what is turned away",
                "log prefix \"wick-drop ...\" with limit rate, kernel log",
                "On: the kernel writes a line, a few a minute at most, for each knock from the uplink and each packet a rule or the zones turn away; this page shows the newest.",
                FieldKind::Toggle,
                on_off(s.log_drops),
            ),
            Field::new(
                "fetch_lists",
                "Download the address lists again now",
                "refresh the feeds (staging copies, the list in use is kept until checked)",
                "Downloads every downloaded list again in this plan; the next Apply uses the new copies.",
                FieldKind::Toggle,
                "off",
            ),
        ]);
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        let switches = [
            ("on", &mut s.on),
            ("answer_pings", &mut s.answer_pings),
            ("ipsec_to_home", &mut s.ipsec_to_home),
            ("tunnel_to_home", &mut s.tunnel_to_home),
        ];
        for (key, slot) in switches {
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
        if let Some(text) = changes.get("admin_tunnels") {
            match parse_names(text) {
                Ok(names) => s.admin_tunnels = names,
                Err(why) => problems.push(Problem::about("admin_tunnels", why)),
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
        take_lines(&mut problems, changes.lines("zones", rules::parse_zone), &mut s.zones);
        take_lines(&mut problems, changes.lines("forward_rules", rules::parse_forward_rule), &mut s.forward_rules);
        take_lines(&mut problems, changes.lines("mark_rules", rules::parse_mark_rule), &mut s.mark_rules);
        take_lines(&mut problems, changes.lines("address_lists", rules::parse_address_list), &mut s.address_lists);
        take_lines(&mut problems, changes.lines("feeds", rules::parse_feed), &mut s.feeds);
        if let Some(text) = changes.get("blocked_lists") {
            match text.split_whitespace().map(Label::parse).collect::<Result<Vec<_>, _>>() {
                Ok(names) => s.blocked_lists = names,
                Err(why) => problems.push(Problem::about("blocked_lists", why)),
            }
        }
        if let Some(value) = changes.get("log_drops") {
            s.log_drops = value == "on";
        }
        for list in KNOWN {
            match changes.get(list.key) {
                Some("on") if !s.known_lists.contains(&KnownChoice::of(list)) => s.known_lists.push(KnownChoice::of(list)),
                Some("off") => s.known_lists.retain(|c| c != &KnownChoice::of(list)),
                _ => {}
            }
        }
        for preset in PRESETS {
            match changes.get(preset.key) {
                Some("on") if !s.presets.contains(&PresetChoice::of(preset)) => s.presets.push(PresetChoice::of(preset)),
                Some("off") => s.presets.retain(|c| c != &PresetChoice::of(preset)),
                _ => {}
            }
        }
        s.fetch_lists = changes.get("fetch_lists") == Some("on");
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        let mut problems = check_zones(settings, seen);
        problems.extend(check_doors(settings, seen));
        problems.extend(rules::check_lists(settings, seen));
        problems.extend(check_lock_out(settings, seen));
        problems
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(settings, seen)
    }
}

/// Put a list the form sent into its setting, or its problems.
fn take_lines<T>(problems: &mut Vec<Problem>, read: Option<Result<Vec<T>, Vec<Problem>>>, slot: &mut Vec<T>) {
    match read {
        Some(Ok(list)) => *slot = list,
        Some(Err(bad)) => problems.extend(bad),
        None => {}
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
    let mut seen_names: Vec<&IfName> = Zone::ALL.iter().flat_map(|z| z.members(s)).collect();
    for (index, zone) in s.zones.iter().enumerate() {
        if s.zones[..index].iter().any(|other| other.name == zone.name) {
            problems.push(Problem::about("zones", format!("The zone {} is listed twice.", zone.name)));
        }
        for name in &zone.members {
            if seen_names.contains(&name) {
                problems.push(Problem::about("zones", format!("{name} is already in another zone; a connection belongs to one zone.")));
            }
            seen_names.push(name);
            if name.as_str() == "lo" || is_wireguard(name.as_str()) {
                problems
                    .push(Problem::about("zones", format!("{name} cannot be in a zone of your own (loopback, or a WireGuard tunnel).")));
            }
            if let Some(bridge) = seen.bridge_of(name.as_str()) {
                problems.push(Problem::about("zones", format!("{name} is a port of the bridge {bridge}; list {bridge} instead.")));
            }
        }
    }
    for name in &s.admin_tunnels {
        if !s.tunnel.contains(name) {
            problems.push(Problem::about(
                "admin_tunnels",
                format!("{name} is not in the tunnel connections; only a tunnel there can be let in to the admin doors."),
            ));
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
        for preset in s.presets_on() {
            let closed = preset.rules.iter().filter(|r| r.toward == Toward::In).any(|rule| {
                let carried = match rule.carried {
                    presets::Carried::Tcp => Protocol::Tcp,
                    presets::Carried::Udp => Protocol::Udp,
                    presets::Carried::TcpAndUdp | presets::Carried::Protocol(_) => Protocol::Both,
                };
                door.protocol.meets(carried) && rule.ports.iter().any(|p| door.ports.holds(*p))
            });
            if closed {
                problems.push(problem(format!(
                    "{}: the preset \"{}\" drops these doors from the internet, so it would stay shut. Turn one of the two off.",
                    door.line(),
                    preset.title
                )));
            }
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
        if router_takes(s, visitor.through.as_deref(), visitor.door, &seen.admin_doors) {
            continue;
        }
        let where_ = match zone {
            Some(zone) => format!("{through} (the {} zone)", zone.word()),
            None => format!("{through}, which these settings put in no zone"),
        };
        problems.push(Problem::general(format!(
            "You (or someone) are talking to the router right now from {} on door {}, through {where_}. These settings would turn away the next knock from there, so you could be shut out. Put {through} in the home connections, or in the tunnel connections and the tunnels that may reach the admin doors, or connect from home first, then plan again.",
            visitor.from, visitor.door
        )));
    }
    problems
}

/// First-start settings from what the machine shows: the uplink is where
/// the roads to the internet leave; the tunnel is Tailscale's or
/// WireGuard's connection, and only Tailscale's may reach the admin doors
/// (its devices are the owner's, authenticated by Tailscale, A25); home is
/// `br-wick`; guests are `br-guest`; every other bridge NetworkManager
/// shares (another home network, `br-<name>`) is an isolated zone of its
/// own, named after it, until the owner says otherwise; containers are the
/// connections Docker's own tables name. Tunnel devices reach the router,
/// not the home, until the owner says so (J-03). The gatekeeper starts on
/// when a table of wick's runs: on a router installed with the first guard
/// (`nftables::FIRST_GUARD`) that is every boot, so its settings start on
/// and a plan loads its own rules in the first guard's place. With nothing
/// of wick's running (no first guard installed) it starts off, and the page
/// says plainly that wick has no firewall of its own.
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
    // Home is br-wick only. Another bridge NetworkManager shares (a home
    // network the home network page made, br-<name>) gets an isolated zone
    // of its own, the safest kind, until the owner says otherwise; the
    // guest network's bridge is the guest zone.
    let shared: Vec<String> = ruleset.tables.iter().filter_map(|t| t.name.strip_prefix("nm-shared-")).map(String::from).collect();
    let home = take(vec![crate::networks::MAIN.bridge.to_string()]);
    let guest = take(vec![crate::networks::GUEST.bridge.to_string()]);
    let others = take(shared.into_iter().filter(|n| n != crate::networks::MAIN.bridge && n != crate::networks::GUEST.bridge).collect());
    let zones: Vec<NamedZone> = others.iter().filter_map(NamedZone::adopted).collect();
    let zoned: Vec<&IfName> =
        home.iter().chain(&uplink).chain(&tunnel).chain(&guest).chain(zones.iter().flat_map(|z| &z.members)).collect();
    let named: Vec<String> = ruleset
        .foreign()
        .iter()
        .filter(|t| t.made_by.contains("Docker"))
        .flat_map(|t| ruleset.interfaces_in(&t.family, &t.name))
        .filter(|n| !zoned.iter().any(|z| z.as_str() == n))
        .collect();
    let containers = take(named);
    let admin_tunnels = tunnel.iter().filter(|t| t.as_str().starts_with("tailscale")).cloned().collect();
    Settings {
        on: running,
        home,
        uplink,
        tunnel,
        admin_tunnels,
        guest,
        containers,
        open_doors: Vec::new(),
        answer_pings: true,
        ipsec_to_home: true,
        tunnel_to_home: false,
        tunnel_to_uplink: false,
        knocks: Knock::Reject,
        zones,
        ..Settings::default()
    }
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let cards = vec![
        status_card(s, seen),
        zones_card(s, seen),
        doors_card(s, seen),
        rules::lists_card(s, seen),
        presets_card(s, seen),
        rules::roads_card(s),
        log_card(s, seen),
        shields_card(),
        foreign_card(seen),
        live_card(seen),
    ];
    Node::column(cards)
}

/// The numbers the gatekeeper measures: what its address lists hold, how
/// old the downloaded ones are, and what each preset turned away since the
/// rules last loaded. A number that could not be read is not known, with
/// why, never zero.
pub fn metrics(s: &Settings, seen: &Seen) -> Vec<Metric> {
    let lists = rules::lists(s, seen);
    let turned_away = s.turned_away_lists();
    let held: usize = lists.iter().filter(|(name, _)| turned_away.contains(name)).map(|(_, l)| l.len()).sum();
    let mut out = vec![
        Metric::new(
            "addresses_turned_away",
            "Networks turned away through the uplink",
            "elements in the turned-away sets (both ways)",
            Reading::Count(held as u64),
        ),
        Metric::new("presets_on", "Hardening presets on", "enabled hardening presets", Reading::Count(s.presets.len() as u64)),
    ];
    for feed in s.all_feeds() {
        let key = feed.name.as_str().replace('-', "_");
        let size = match seen.feed(&feed.name) {
            FeedSeen::Read(list) => Reading::Count(list.len() as u64),
            FeedSeen::Missing => Reading::Unknown("not downloaded yet".into()),
            FeedSeen::Refused(why) => Reading::Unknown(format!("the download was refused: {why}")),
            FeedSeen::Unreadable(why) => Reading::Unknown(format!("the download could not be read: {why}")),
        };
        out.push(Metric::new(
            &format!("set_size_{key}"),
            &format!("Networks on the list {}", feed.name),
            "set elements (IPv4 and IPv6)",
            size,
        ));
        let age = match (seen.feed(&feed.name), seen.feed_age(&feed.name)) {
            (_, Some(age)) => Reading::Seconds(age),
            (FeedSeen::Missing, None) => Reading::Unknown("not downloaded yet".into()),
            (_, None) if seen.now.is_none() => Reading::Unknown("the router's clock could not be read".into()),
            (_, None) => Reading::Unknown("when the download was made could not be read".into()),
        };
        out.push(Metric::new(
            &format!("list_age_{key}"),
            &format!("Age of the list {}", feed.name),
            "seconds since the download (file mtime)",
            age,
        ));
    }
    for preset in PRESETS {
        let on = s.presets.contains(&PresetChoice::of(preset));
        let reading = match (&seen.ruleset, on) {
            (_, false) => Reading::State { words: "off".into(), good: None },
            (None, true) => Reading::Unknown("the running rules could not be read (they need root)".into()),
            (Some(ruleset), true) => match presets::turned_away(ruleset, nftables::TABLE.name, preset) {
                Some(packets) => Reading::Count(packets),
                None => Reading::Unknown("its rules are not loaded yet (Apply loads them)".into()),
            },
        };
        out.push(Metric::new(
            &format!("preset_drops_{}", preset.id.replace('-', "_")),
            &format!("Turned away by \"{}\"", preset.title),
            "packets matched by the preset's rules since the table loaded (nft counter)",
            reading,
        ));
    }
    out
}

/// The hardening presets: each with why, what might break, its risk and
/// where the advice comes from, whether it is on, and what it turned away.
fn presets_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("presets"), Node::heading("Hardening presets")];
    card.push(Node::muted("Well-known safety rules, one switch each (in the settings below). None is on until you turn it on: read what it might break first. Your own rules for traffic passing through come before them, so one device can be let through."));
    let rows = PRESETS
        .iter()
        .map(|preset| {
            let on = s.presets.contains(&PresetChoice::of(preset));
            let counted = match (&seen.ruleset, on) {
                (_, false) => "-".to_string(),
                (None, true) => "not known: the running rules need root".to_string(),
                (Some(ruleset), true) => presets::turned_away(ruleset, nftables::TABLE.name, preset)
                    .map_or("not loaded yet".to_string(), |n| format!("{n} packets")),
            };
            vec![
                Node::body(preset.title),
                if on { Node::badge("on", Status::Ok) } else { Node::muted("off") },
                Node::body(preset.why),
                Node::body(preset.breaks),
                Node::badge(
                    format!("{} risk", preset.risk.word()),
                    match preset.risk {
                        presets::Risk::Low => Status::Neutral,
                        presets::Risk::Medium => Status::Warning,
                        presets::Risk::High => Status::Problem,
                    },
                ),
                Node::muted(preset.references),
                Node::body(counted),
            ]
        })
        .collect();
    let columns = vec![
        ColumnName::new("preset", "hardening rule"),
        ColumnName::new("on", "enabled"),
        ColumnName::new("why", "threat"),
        ColumnName::new("might break", "side effects"),
        ColumnName::new("risk", "impact of enabling"),
        ColumnName::new("advice from", "references (RFC, CISA, CERT, CIS)"),
        ColumnName::new("turned away", "nft counter since load"),
    ];
    card.push(Node::Table { columns, rows });
    if s.presets_on().iter().any(|p| p.id == presets::NAMES_ONLY_THROUGH_ROUTER.id) {
        let forced = seen.ruleset.as_ref().map(|r| r.has_table("inet", "wick_names"));
        card.push(Node::row(vec![
            Node::badge(
                match forced {
                    Some(true) => "forced DNS runs",
                    Some(false) => "forced DNS is off",
                    None => "forced DNS not known",
                },
                if forced == Some(true) { Status::Ok } else { Status::Warning },
            ),
            Node::body("\"Devices ask only the router for names\" works best with name lookup's forced DNS on: then a device's plain questions to another server are answered by the router instead of refused."),
        ]));
        card.push(Node::link("Name lookup: forced DNS", Action::open("name-lookup")));
    }
    card.push(Node::muted("Always on, not a preset: addresses that cannot come from the internet (bogons and reserved ranges, RFC 6890; RFC 6092 REC-3) are turned away on the uplink, and home devices may send only from their own addresses (BCP 38). See Spoofing guards."));
    card.push(Node::muted("Every preset is high impact when applied: it changes the gatekeeper's table, which can cut access. The lock-out check still runs; no preset touches the admin doors."));
    Node::card(card)
}

/// What the shields do, in one place.
fn shields_card() -> Node<Action> {
    Node::card(vec![
        Node::anchor("shields"),
        Node::heading("Spoofing guards"),
        Node::body("Broken packets are dropped; new connections from the uplink are slowed past a rate (SYN flood); addresses that cannot come from the internet are turned away on the uplink; every home, guest and other zone's device may send only from its own network's addresses (BCP 38, RFC 2827: a reverse-path check in the table, IPv4 and IPv6, since the kernel's rp_filter covers IPv4 only); unique local IPv6 never crosses the uplink; and the kernel's safety switches are kept."),
    ])
}

/// The newest packets the rules turned away, from the kernel's lines in the
/// journal: never a guess when the journal cannot be read (BD-05).
fn log_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("log"), Node::heading("Turned away lately")];
    if !s.log_drops {
        card.push(Node::muted("Logging is off: turn on \"Log what is turned away\" to see what the uplink and the rules turn away."));
    }
    match &seen.drops {
        None => {}
        Some(Err(why)) => card.push(Node::row(vec![
            Node::badge("not known", Status::Neutral),
            Node::body(format!(
                "The kernel's lines in the journal could not be read (journalctl -k needs the systemd-journal or adm group): {why}"
            )),
        ])),
        Some(Ok(drops)) if drops.is_empty() => card.push(Node::muted("No logged drop in this boot's newest kernel lines.")),
        Some(Ok(drops)) => {
            let shown = |a: &Option<String>| a.clone().unwrap_or_else(|| "-".into());
            let rows = drops
                .iter()
                .rev()
                .map(|d| {
                    let what = format!("{} {}", shown(&d.protocol), d.door.map_or(String::new(), |p| p.to_string()));
                    vec![
                        Node::muted(d.at.map_or("?".to_string(), |at| {
                            crate::journal::utc_timestamp(std::time::UNIX_EPOCH + std::time::Duration::from_secs(at))
                        })),
                        Node::body(d.tag.clone()),
                        Node::body(format!("{} > {}", shown(&d.inbound), shown(&d.outbound))),
                        Node::code(format!(
                            "{} > {}",
                            d.from.map_or("?".into(), |a| a.to_string()),
                            d.to.map_or("?".into(), |a| a.to_string())
                        )),
                        Node::body(what.trim().to_string()),
                    ]
                })
                .collect();
            let columns = vec![
                ColumnName::new("when (UTC)", "journal time"),
                ColumnName::new("by", "log prefix"),
                ColumnName::new("connections", "in > out"),
                ColumnName::new("addresses", "source > destination"),
                ColumnName::new("what", "protocol, door"),
            ];
            card.push(Node::Table { columns, rows });
        }
    }
    card.push(Node::muted(format!(
        "At most {} lines a minute for each kind, so a flood cannot fill the log. The lines are the kernel's, kept by the journal until it rotates.",
        s.tuning.get(&LOG_RATE)
    )));
    Node::card(card)
}

fn status_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("policy"), Node::heading("Is the gatekeeper on?")];
    let (word, status) = match (s.on, seen.running) {
        _ if seen.fallback_guard => ("wick's fallback guard runs: the first guard would not load at this boot", Status::Problem),
        _ if seen.first_guard => ("wick's first guard runs: the firewall the router booted with", Status::Warning),
        (true, true) => ("on, and its rules are loaded", Status::Ok),
        (true, false) => ("on in the settings, but its rules are not loaded", Status::Warning),
        (false, true) => ("off in the settings, but its rules are still loaded", Status::Warning),
        (false, false) if seen.ruleset.is_none() => {
            ("off in the settings; whether its rules are loaded is not known (the running rules could not be read)", Status::Warning)
        }
        (false, false) => ("off: wick guards nothing of its own", Status::Problem),
    };
    card.push(Node::row(vec![Node::badge(word, status), Node::muted("table inet wick_gatekeeper")]));
    if seen.fallback_guard {
        card.push(Node::body(
            "The first guard would not load at this boot, so the smaller fallback guard loaded before it stayed: only loopback, the home bridge br-wick and Tailscale reach the router, and nothing new comes in from the uplink. Read why with journalctl -u wick-first-guard on the board. Applying the settings below loads the gatekeeper's own rules in its place.",
        ));
    } else if seen.first_guard {
        card.push(Node::body(
            "Every boot starts with wick's first guard: nothing new comes in from the uplink, and only loopback, the home bridge br-wick and Tailscale reach the router. It knows none of your zones, so guests, other networks and open doors get nothing yet. Apply the settings below to load the gatekeeper's own rules in its place; keep them, and they come back at every boot instead.",
        ));
    }
    if !s.on && !seen.running && seen.ruleset.is_some() {
        card.push(Node::body(
            "wick has no firewall of its own yet. Turn the gatekeeper on before anything else: its settings below are safe to start from (nothing new comes in from the uplink, the admin doors answer only home, Tailscale and the router itself, and the lock-out check keeps you in).",
        ));
    }
    if !s.on {
        let open = open_to_the_uplink(seen);
        if !open.is_empty() {
            card.push(Node::body(format!(
                "Listening on every address or on the uplink's own, with nothing of wick's in front, so the uplink can knock on them right now: {}. Turn the gatekeeper on to close them to the uplink.",
                open.join(", ")
            )));
        }
    }
    card.push(boot_row(seen));
    if let Some(hardening) = hardening_row(s, seen) {
        card.push(hardening);
    }
    if let Some(drift) = &seen.drift {
        card.push(Node::row(vec![Node::badge("changed by hand", Status::Warning), Node::body(drift.clone())]));
    }
    card.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        card.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    Node::card(card)
}

/// How the table comes back after a restart: wick's own unit loads its
/// kept file before the network (`wick-apply-kept.service`). An
/// `/etc/nftables.conf` that also includes wick's files and starts with
/// `flush ruleset` wipes NetworkManager's, Docker's and Tailscale's tables
/// whenever nftables.service is reloaded later (NW-15), so the page says so.
fn boot_row(seen: &Seen) -> Node<Action> {
    let text = seen.boot_file.as_deref().unwrap_or_default();
    let flushes = text.lines().map(str::trim).any(|l| l == "flush ruleset");
    if seen.at_boot && flushes {
        return Node::row(vec![
            Node::badge("nftables.conf flushes every table", Status::Warning),
            Node::body(format!(
                "{} includes wick's files and starts with flush ruleset: a reload of nftables.service later wipes NetworkManager's sharing table (the home loses the internet), Docker's and Tailscale's. wick loads its own tables at boot (wick-apply-kept.service), so remove the include line, or the flush ruleset line.",
                crate::programs::nft::BOOT_FILE
            )),
        ]);
    }
    Node::row(vec![
        Node::badge("put back at boot", Status::Neutral),
        Node::body("Before the network comes up, wick-first-guard.service loads wick's first guard, then wick-apply-kept.service loads this table from its kept file in its place (README, \"Run it on the board\"); if there is no kept file, or it will not load, the first guard stays. Only \"without_wicks_firewall\": true in wickd.json takes the first guard down."),
    ])
}

/// The kernel's safety switches: as they should be, or which differ.
fn hardening_row(s: &Settings, seen: &Seen) -> Option<Node<Action>> {
    let Some(now) = &seen.hardening else {
        return s.on.then(|| {
            Node::row(vec![
                Node::badge("could not read", Status::Warning),
                Node::body("The kernel's network safety switches (sysctl) could not be read, so the gatekeeper does not change them."),
            ])
        });
    };
    let differ: Vec<String> = hardening::SETTINGS
        .iter()
        .zip(now)
        .filter(|(setting, value)| setting.value != value.as_str())
        .map(|(setting, value)| format!("{} is {value}, not {}", setting.key, setting.value))
        .collect();
    let all =
        hardening::SETTINGS.iter().zip(now).find(|(s, _)| s.key == "net.ipv4.conf.all.rp_filter").and_then(|(_, v)| v.parse::<u8>().ok());
    let strict: Vec<&str> = seen
        .uplink_rp_filter
        .iter()
        .filter(|(_, own)| all.is_some_and(|all| hardening::rp_filter_in_effect(all, *own) == 1))
        .map(|(uplink, _)| uplink.as_str())
        .collect();
    let strict_hurts = !strict.is_empty() && seen.uplinks_now.len() > 1;
    let mut says = if differ.is_empty() {
        "redirects, source routing, SYN cookies, martians: as they should be.".to_string()
    } else {
        format!("{}. The gatekeeper's plan sets them.", differ.join("; "))
    };
    if strict_hurts {
        says.push_str(&format!(
            " The reverse-path check is strict on {} by its own value (the kernel uses the larger of all and the connection's own), so a reply that comes back by another uplink is dropped there; set that connection's rp_filter to 2.",
            strict.join(", ")
        ));
    }
    let status = if differ.is_empty() && !strict_hurts { Status::Ok } else { Status::Warning };
    Some(Node::row(vec![Node::badge("kernel switches", status), Node::body(says)]))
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
                "everything but the admin doors (those only from the tunnels you chose)",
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
            let members = if *zone == Zone::Uplink { uplink_connections(s, seen) } else { zone.members(s).to_vec() };
            let shown = if members.is_empty() { "(none)".to_string() } else { names_text(&members) };
            vec![Node::body(zone.word()), Node::code(shown), Node::body(router), Node::body(onward)]
        })
        .collect();
    let columns = vec![
        ColumnName::new("zone", "firewall zone"),
        ColumnName::new("connections", "interfaces"),
        ColumnName::new("may reach the router", "input"),
        ColumnName::new("may go on to", "forward"),
    ];
    let mut rows: Vec<Vec<Node<Action>>> = rows;
    for zone in &s.zones {
        let (router, onward) = match zone.like.zone() {
            Zone::Home => ("everything but the admin doors", "uplink, tunnel"),
            _ => ("an address and names (DHCP, DNS)", "uplink only"),
        };
        rows.push(vec![Node::body(zone.name.to_string()), Node::code(names_text(&zone.members)), Node::body(router), Node::body(onward)]);
    }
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
    let followed: Vec<&String> = seen.uplinks_now.iter().filter(|u| zone_of(s, u).is_none()).collect();
    if !followed.is_empty() {
        card.push(Node::row(vec![
            Node::badge("followed", Status::Neutral),
            Node::body(format!(
                "A road to the internet leaves through {} now, which is in no list, so the table treats it as an uplink too (failover keeps working). Plan again when the uplinks change.",
                followed.iter().map(|u| u.as_str()).collect::<Vec<_>>().join(", ")
            )),
        ]));
    }
    let elsewhere: Vec<&String> = seen.uplinks_now.iter().filter(|u| zone_of(s, u).is_some_and(|z| z != Zone::Uplink)).collect();
    if !elsewhere.is_empty() {
        card.push(Node::row(vec![
            Node::badge("check", Status::Warning),
            Node::body(format!(
                "The road to the internet leaves through {}, which is in another zone, not the uplink zone.",
                elsewhere.iter().map(|u| u.as_str()).collect::<Vec<_>>().join(", ")
            )),
        ]));
    }
    if s.tunnel_to_home {
        if let Some(blocked) = foreign_refusal_into_home(s, seen) {
            card.push(Node::row(vec![Node::badge("tunnel to home blocked", Status::Warning), Node::body(blocked)]));
        }
    }
    Node::card(card)
}

/// When another program's table turns away every new connection into a
/// home connection (NetworkManager's shared mode does, for its bridge), the
/// tunnel cannot reach home devices whatever this table says: an accept here
/// does not stop a refusal there (round-2 judging, NW-01).
pub fn foreign_refusal_into_home(s: &Settings, seen: &Seen) -> Option<String> {
    let ruleset = seen.ruleset.as_ref()?;
    let refused: Vec<String> = s
        .home
        .iter()
        .filter_map(|home| {
            ruleset.refuses_new_into(home.as_str()).map(|table| format!("{table} turns away every new connection into {home}"))
        })
        .collect();
    (!refused.is_empty()).then(|| {
        format!(
            "{}, so tunnel devices reach the router but no home device, whatever this switch says. That table belongs to NetworkManager's shared mode; a home network wick shares itself (Address sharing, wick's own table) has no such table.",
            refused.join("; ")
        )
    })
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
        let zoned = door.interface.as_deref().is_some_and(|i| zone_of(s, i) == Some(Zone::Tunnel));
        card.push(Node::body(match door.port {
            Some(port) if zoned => format!("A WireGuard tunnel's door: udp {port} ({}, {interface}), so other ends can reach it.", door.profile),
            Some(port) => format!(
                "The WireGuard tunnel {} ({interface}) listens on udp {port}, but {interface} is not in the tunnel zone, so its door stays shut: list it under Tunnel connections.",
                door.profile
            ),
            None => format!(
                "The WireGuard tunnel {} ({interface}) has no fixed port, so no door is opened for it: set its port on the Tunnel page.",
                door.profile
            ),
        }));
    }
    let admin: Vec<String> = seen.admin_doors.iter().map(u16::to_string).collect();
    let mut from: Vec<String> = vec!["the router itself".into()];
    from.extend(s.home.iter().map(|h| h.to_string()));
    from.extend(s.admin_tunnels.iter().map(|t| t.to_string()));
    card.push(Node::body(format!(
        "Admin doors (SSH, and the doors sshd and wickd listen on): tcp {}. They answer only {}, whatever address is knocked on.",
        admin.join(", "),
        from.join(", ")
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
    card.push(Node::heading("Rules for traffic passing through"));
    if s.forward_rules.is_empty() {
        card.push(Node::muted("None: the zones decide alone."));
    }
    for rule in &s.forward_rules {
        card.push(Node::code(rule.line()));
    }
    card.push(Node::muted("Read in order, before the zones; the first that fits decides. They see traffic the router passes between connections: two devices on the same network talk through the bridge and never pass here. A rule may let traffic out but never in from the uplink: doors in are Door forwarding's (IPv4 doors and IPv6 pinholes)."));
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
    if seen.ruleset.is_none() {
        card.push(Node::muted("Not known: the running rules could not be read (they need root)."));
    } else if rules.is_empty() {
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
        assert_eq!(names_text(&s.admin_tunnels), "tailscale0", "the owner's Tailscale devices may reach the admin doors");
        assert!(!s.tunnel_to_home, "tunnel devices reach the router, not the home, until the owner says so (J-03)");
        assert_eq!(names_text(&s.containers), "docker0 br-a64306831755 br-aee2f3cc9290");
        assert!(s.guest.is_empty(), "there is no br-guest yet");
    }

    #[test]
    fn other_home_networks_are_adopted_as_isolated_zones_of_their_own_and_never_as_home() {
        let mut seen = seen();
        for (name, master) in [("br-guest", None), ("br-iot", None), ("br-cameras", None), ("br-home", None), ("vlan20", Some("br-iot"))] {
            seen.interfaces.push(ip::Interface { ifname: name.into(), master: master.map(String::from), ..ip::Interface::default() });
        }
        if let Some(ruleset) = seen.ruleset.as_mut() {
            for bridge in ["br-guest", "br-iot", "br-cameras", "br-home"] {
                ruleset.tables.push(nft::Table { family: "ip".into(), name: format!("nm-shared-{bridge}") });
            }
        }
        let s = first_settings(&seen, false);
        assert_eq!(names_text(&s.home), "br-wick", "a shared bridge alone never makes a home connection");
        assert_eq!(names_text(&s.guest), "br-guest");
        let lines: Vec<String> = s.zones.iter().map(NamedZone::line).collect();
        assert_eq!(lines, ["iot isolated br-iot", "cameras isolated br-cameras"], "br-home's name is a reserved word: it stays in no zone");
        assert_eq!(zone_of(&s, "br-iot"), Some(Zone::Guest), "isolated follows the guests' rules");
        assert_eq!(zone_of(&s, "br-home"), None, "fail closed: turned away until the owner names it");
        assert_eq!(says(&check_zones(&Settings { on: true, ..s }, &seen)), "");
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
    fn the_router_takes_admin_knocks_only_from_home_and_the_tunnels_chosen_for_them() {
        let s = Settings { tunnel: names("tailscale0 wg0"), guest: names("br-guest"), ..on() };
        let doors = [22, 8088];
        assert!(router_takes(&s, Some("br-wick"), 22, &doors));
        assert!(router_takes(&s, Some("tailscale0"), 8088, &doors));
        for interface in [Some("wg0"), Some("wlx020000000a90"), Some("br-guest"), Some("docker0"), Some("end0"), None] {
            assert!(!router_takes(&s, interface, 22, &doors), "{interface:?}");
        }
        assert!(router_takes(&s, Some("wg0"), 53, &doors), "a WireGuard device still reaches the router's other services");
        assert!(router_takes(&s, Some("br-guest"), 53, &doors), "guests may look up names");
    }

    #[test]
    fn with_the_gatekeeper_on_unreadable_kernel_switches_are_said_plainly() {
        let text = page(&on(), &seen()).labels().join("\n");
        assert!(text.contains("The kernel's network safety switches (sysctl) could not be read, so the gatekeeper does not change them."));
    }

    #[test]
    fn a_strict_reverse_path_value_on_one_of_two_uplinks_is_said_although_all_is_loose() {
        let mut two = seen();
        two.uplinks_now.push("end0".into());
        two.hardening = Some(hardening::SETTINGS.iter().map(|s| s.value.to_string()).collect());
        two.uplink_rp_filter = vec![("wlx020000000a90".into(), 0), ("end0".into(), 1)];
        let text = page(&on(), &two).labels().join("\n");
        assert!(!text.contains("strict on end0"), "all is 2, and the larger value wins: loose");
        let mut strict_all = two.clone();
        if let Some(values) = strict_all.hardening.as_mut() {
            values[10] = "0".into();
        }
        let text = page(&on(), &strict_all).labels().join("\n");
        assert!(text.contains("The reverse-path check is strict on end0 by its own value"), "{text}");
    }

    #[test]
    fn a_tunnel_let_in_to_the_admin_doors_must_be_in_the_tunnel_zone() {
        let s = Settings { admin_tunnels: names("wg9"), ..on() };
        assert!(says(&check_zones(&s, &seen())).contains("wg9 is not in the tunnel connections"));
    }

    #[test]
    fn a_wireguard_ssh_session_would_be_shut_out_unless_its_tunnel_may_reach_the_admin_doors() {
        let mut seen = seen();
        // Synthetic: an SSH session from a WireGuard phone through wg0.
        seen.interfaces.push(ip::Interface {
            ifname: "wg0".into(),
            addr_info: vec![ip::Address { family: "inet".into(), local: "10.8.0.1".into(), prefixlen: 24 }],
            ..ip::Interface::default()
        });
        seen.sockets = Some(ss::parse_sockets("tcp ESTAB 0 0 10.8.0.1:22 10.8.0.2:50000 users:((\"sshd\",pid=1,fd=4))\n"));
        let s = Settings { tunnel: names("tailscale0 wg0"), ..on() };
        assert!(says(&check_lock_out(&s, &seen)).contains("from 10.8.0.2 on door 22, through wg0 (the tunnel zone)"));
        let allowed = Settings { admin_tunnels: names("tailscale0 wg0"), ..s };
        assert!(check_lock_out(&allowed, &seen).is_empty());
    }

    #[test]
    fn the_page_warns_that_ssh_answers_the_uplink_while_the_gatekeeper_is_off() {
        let text = page(&first_settings(&seen(), false), &seen()).labels().join("\n");
        assert!(text.contains("off: wick guards nothing of its own"));
        assert!(text.contains("wick has no firewall of its own yet. Turn the gatekeeper on before anything else"));
        assert!(text.contains("so the uplink can knock on them right now: udp 59138 (avahi-daemon)"));
        assert!(text.contains("tcp 22 (sshd)"));
        assert!(text.contains("table ip nm-shared-br-wick") && text.contains("by NetworkManager's shared mode"));
        assert!(text.contains("In no zone, so turned away at the door and never let through: end0, enx020000000e70"));
    }

    #[test]
    fn with_tunnel_to_home_on_networkmanagers_shared_table_is_said_to_block_it() {
        let s = Settings { tunnel_to_home: true, ..on() };
        let text = page(&s, &seen()).labels().join("\n");
        assert!(
            text.contains("table ip nm-shared-br-wick turns away every new connection into br-wick, so tunnel devices reach the router but no home device"),
            "{text}"
        );
        assert!(!page(&on(), &seen()).labels().join("\n").contains("tunnel to home blocked"), "said only when the switch is on");
    }

    /// The words under `### <label>` in the chapter, up to the next heading.
    fn chapter_section(label: &str) -> String {
        let heading = format!("### {label}\n");
        let guide = ABOUT.guide;
        let Some(start) = guide.find(&heading) else { return String::new() };
        let rest = &guide[start + heading.len()..];
        let end = rest.find("\n#").unwrap_or(rest.len());
        rest[..end].to_string()
    }

    #[test]
    fn the_chapter_says_each_switchs_default_and_what_the_first_start_stores() {
        // DOC-1: the chapter had the pings default and the tunnel-to-home
        // default swapped. "Default:" is a fresh settings file's value and
        // "First start:" what the first start stores (b1-docs P-1); each
        // switch's chapter section says each once, as the code has it.
        let first = Gatekeeper.fields(&first_settings(&seen(), false));
        let fresh = Gatekeeper.fields(&Settings::default());
        for key in ["answer_pings", "ipsec_to_home", "tunnel_to_home", "tunnel_to_uplink"] {
            let value = |fields: &[Field]| fields.iter().find(|f| f.key == key).map(|f| (f.label.clone(), f.value.clone()));
            let (Some((label, first)), Some((_, fresh))) = (value(&first), value(&fresh)) else { panic!("no field {key}") };
            let section = chapter_section(&label);
            for (word, value) in [("Default: ", fresh), ("First start: ", first.clone())] {
                let said: Vec<&str> = section.match_indices(word).map(|(at, _)| &section[at + word.len()..]).collect();
                if word == "First start: " && said.is_empty() && first == value {
                    continue;
                }
                assert_eq!(said.len(), 1, "### {label} says \"{word}\" once: {section}");
                assert!(
                    said.iter().all(|rest| rest.strip_prefix(value.as_str()).is_some_and(|after| after.starts_with([' ', '.', ',']))),
                    "### {label} must say \"{word}{value}\": {section}"
                );
            }
        }
    }

    #[test]
    fn a_road_out_through_a_connection_in_no_list_is_followed_as_an_uplink() {
        let mut spare = seen();
        spare.uplinks_now.push("end0".into());
        let s = on();
        assert_eq!(names_text(&uplink_connections(&s, &spare)), "wlx020000000a90 end0");
        assert!(page(&s, &spare).labels().join("\n").contains("A road to the internet leaves through end0 now, which is in no list"));
        let tunnel_road = Seen { uplinks_now: vec!["tailscale0".into()], ..seen() };
        assert_eq!(names_text(&uplink_connections(&s, &tunnel_road)), "wlx020000000a90", "an exit node's road stays in the tunnel zone");
    }
}
