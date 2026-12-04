//! The next-generation addresses job: IPv6 at home.
//!
//! In plain words: IPv6 addresses are the newer, much longer house numbers
//! (`fd4a:7f13:c290::1`). There are so many that every home gets whole
//! streets of its own. A router that has IPv6 from its internet provider
//! hands a piece of it to the home network; devices then make their own
//! addresses from the router's announcement ("here is our street's name"),
//! without asking anyone.
//!
//! The board's uplink (a hotel Wi-Fi) offers no IPv6 at all, so there is no
//! public piece to hand out. What the router can still do is give the home a
//! private IPv6 street of its own (a unique local prefix, made once at
//! random and kept), so devices and names at home work over IPv6 too. It
//! then says in every announcement "I am not a road to the internet", so no
//! device tries IPv6 to the internet and waits.
//!
//! When the uplink does have IPv6, the router can ask it for a public
//! piece to hand out (prefix delegation): NetworkManager does that when the
//! home profile "shares" IPv6 (`ipv6.method shared`), and then announces
//! the piece itself. And devices that want to be handed an address, or
//! their name server, can also ask the router over DHCPv6.
//!
//! This file is the **job**: settings (on or off, the local prefix, a
//! public prefix from the uplink, DHCPv6, the announcement timing), the
//! form, the checks and the page (with RFC 7084's requirements for a home
//! router, each marked met or not). One way does it today, [`nm_dnsmasq`]:
//! the home profile gets the prefix's first address, and NetworkManager's
//! dnsmasq sends the announcements (or, with a delegated prefix,
//! NetworkManager itself).
//!
//! Expert terms: unique local addresses (ULA, RFC 4193: `fd00::/8` with a
//! random 40-bit global id, a /48 per site, a /64 per network); router
//! advertisements and SLAAC (RFC 4861, RFC 4862); a router lifetime of 0
//! means "not a default router" (RFC 7084 G-4, L-4: no default route offered
//! without IPv6 upstream); prefix lifetimes capped as RFC 9096 asks; prefix
//! delegation (DHCPv6 IA_PD, RFC 9915; RFC 7084 WPD-1) through
//! NetworkManager 1.46's `ipv6.method shared`, which asks the device with
//! the best IPv6 default route for a prefix, puts a /64 of it and `::1` on
//! the home bridge and sends router advertisements itself (no DHCPv6 server
//! there); a DHCPv6 server on the home network (RFC 7084 L-8), stateless
//! (name servers only, the O flag) or with addresses (the M flag, SLAAC
//! kept), from dnsmasq's `ra-stateless` and `slaac` modes.
//!
//! **Public addresses need the guard first.** A device with a public IPv6
//! address can be reached from the whole internet unless the router turns
//! unasked knocks away (RFC 7084 S-1, RFC 6092, docs/standard.md B-08). So
//! the home network may hold public IPv6 addresses only while wick's
//! gatekeeper table runs with its drop policy, which this job reads from the
//! running rules (`nft -j list ruleset`), a machine fact, never the
//! gatekeeper's settings (architecture A23). [`public_needs_the_guard`] is
//! that rule: it refuses a delegated prefix while the guard does not run,
//! and is checked against public addresses already on the home network.
//!
//! What is read and what Apply does is the way's; changing IPv6 restarts the
//! home network, so it is high impact.

pub mod nm_dnsmasq;

use std::fmt;
use std::net::{IpAddr, Ipv6Addr};

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Choice, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::address_plan::{self, Claim, Prefix};
use crate::net::Cidr;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "ipv6",
    title: "Next-generation addresses",
    expert: "IPv6: unique local prefix (RFC 4193), router advertisements and SLAAC (RFC 4861, 4862), DHCPv6 server, prefix delegation (RFC 9915), RFC 7084 home-router rules",
    summary: "The newer, longer addresses, handed out to each home network and guarded like the old ones.",
    parameters: &[ANNOUNCE_EVERY, ADDRESS_LIFETIME],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/ipv6.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd::NOTHING,
};

/// dnsmasq's `ra-param` interval; RFC 4861 allows a MaxRtrAdvInterval of 4
/// to 1800 s, 600 s by default.
pub const ANNOUNCE_EVERY: Parameter = Parameter {
    key: "announce_every_seconds",
    label: "Time between announcements",
    help: "How often the router tells the home network its IPv6 street name. Devices that join ask at once anyway.",
    unit: "seconds",
    default: 600,
    min: 4,
    max: 1_800,
};

/// The prefix's lifetime in the announcements. RFC 9096 caps the preferred
/// lifetime at 2700 s and the valid one at 5400 s; dnsmasq takes one number
/// (the range's lease time) for the prefix (how it splits it is unverified),
/// so it is capped at the lower of the two.
pub const ADDRESS_LIFETIME: Parameter = Parameter {
    key: "address_lifetime_seconds",
    label: "Address lifetime in announcements",
    help: "How long devices may keep an address made from the local prefix without hearing from the router again. Short lifetimes let a changed prefix fade out sooner.",
    unit: "seconds",
    default: 2_700,
    min: 600,
    max: 2_700,
};

/// The length of a site's local prefix (RFC 4193: 8 bits `fd`, 40 bits of
/// random global id).
pub const SITE_PREFIX: u8 = 48;

/// The length of one network's prefix: SLAAC needs a /64 (RFC 4862, RFC 7084
/// L-2).
pub const NETWORK_PREFIX: u8 = 64;

pub struct Ipv6;

/// A unique local prefix for this site: a /48 inside `fd00::/8` with its
/// host part zero (RFC 4193). Made once from random bits, then kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct LocalPrefix(Prefix);

impl LocalPrefix {
    pub fn parse(text: &str) -> Result<LocalPrefix, String> {
        let prefix = Prefix::parse(text)?;
        let local = Cidr::parse("fd00::/8").is_some_and(|fd| fd.contains(prefix.address()));
        if !prefix.is_ipv6() || !local || prefix.length() != SITE_PREFIX || !prefix.is_network() {
            return Err(format!(
                "\"{prefix}\" is not a local IPv6 prefix: it must be fd and 40 more bits, then ::/48, like fd4a:7f13:c290::/48."
            ));
        }
        Ok(LocalPrefix(prefix))
    }

    /// `fd` followed by 40 random bits (the first five bytes given).
    pub fn from_random(bytes: &[u8]) -> Option<LocalPrefix> {
        let id = bytes.get(..5)?;
        let mut address = [0u8; 16];
        address[0] = 0xfd;
        address[1..6].copy_from_slice(id);
        LocalPrefix::parse(&format!("{}/{SITE_PREFIX}", Ipv6Addr::from(address))).ok()
    }

    /// The home network's /64: subnet 0 of the site.
    pub fn home(&self) -> Cidr {
        Cidr { address: self.0.address(), prefix: NETWORK_PREFIX }
    }

    /// The router's own address on the home network: `<prefix>::1/64`.
    pub fn router(&self) -> Option<Prefix> {
        let IpAddr::V6(network) = self.0.address() else { return None };
        Prefix::parse(&format!("{}/{NETWORK_PREFIX}", Ipv6Addr::from(u128::from(network) | 1))).ok()
    }

    pub fn cidr(&self) -> Cidr {
        self.0.cidr()
    }
}

impl fmt::Display for LocalPrefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl TryFrom<String> for LocalPrefix {
    type Error = String;
    fn try_from(text: String) -> Result<LocalPrefix, String> {
        LocalPrefix::parse(&text)
    }
}

impl From<LocalPrefix> for String {
    fn from(prefix: LocalPrefix) -> String {
        prefix.to_string()
    }
}

/// What the home network's DHCPv6 server hands out, besides the
/// announcements every device hears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dhcpv6 {
    /// No DHCPv6: devices make their own addresses (SLAAC) and learn the
    /// name server from the announcement (RDNSS, RFC 8106).
    #[default]
    Off,
    /// Stateless DHCPv6: the name server and domain for devices that ask
    /// (the O flag); addresses stay SLAAC.
    Stateless,
    /// Addresses too: stateful DHCPv6 from a range (the M flag), and SLAAC
    /// kept for devices without DHCPv6 (Android has none).
    Addresses,
}

impl Dhcpv6 {
    pub fn value(self) -> &'static str {
        match self {
            Dhcpv6::Off => "off",
            Dhcpv6::Stateless => "stateless",
            Dhcpv6::Addresses => "addresses",
        }
    }
}

/// What the owner wants. Stored as `ipv6.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// IPv6 at home on or off.
    pub enabled: bool,
    /// The site's local prefix, made once and kept even while IPv6 is off.
    pub local_prefix: Option<LocalPrefix>,
    /// Ask the uplink for a public prefix and hand it out (prefix
    /// delegation): public addresses at home, guarded first.
    #[serde(default)]
    pub delegated: bool,
    /// The home network's DHCPv6 server.
    #[serde(default)]
    pub dhcpv6: Dhcpv6,
    #[serde(default)]
    pub tuning: Tuning,
}

/// What IPv6 looks like on the machine now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The home bridge.
    pub bridge: Option<String>,
    /// How NetworkManager runs IPv4 and IPv6 on the home profile.
    pub ipv4_method: Option<String>,
    pub ipv6_method: Option<String>,
    /// IPv6 addresses on the bridge, link-local ones left out.
    pub home_addresses: Vec<Cidr>,
    /// The announcement file is in place.
    pub announcing: bool,
    /// The uplink (the interface with the IPv4 road to the internet).
    pub uplink: Option<String>,
    /// Global IPv6 addresses on the uplink (none on the board).
    pub uplink_global: Vec<Cidr>,
    /// The IPv6 road to the internet, if there is one: its interface.
    pub ipv6_road: Option<String>,
    /// A fresh random local prefix, offered when none is chosen yet.
    pub suggested: Option<LocalPrefix>,
    /// Is wick's gatekeeper table running, turning away unasked knocks for
    /// IPv4 and IPv6 (`nft -j list ruleset`)? `None`: the rules could not
    /// be read.
    pub inbound_guarded: Option<bool>,
    /// Every address block on the machine.
    pub claims: Vec<Claim>,
    /// The bridges of the other networks NetworkManager shares beside the
    /// home one (the guest's, each VLAN network's): their dnsmasq reads the
    /// same folder as the home network's (round-3 judging NW3-03). `None`:
    /// the profile list could not be read.
    pub other_networks: Option<Vec<String>>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Seen {
    /// The uplink has IPv6 of its own: a global address and a road.
    pub fn has_upstream(&self) -> bool {
        !self.uplink_global.is_empty() && self.ipv6_road.is_some()
    }

    /// Public (global) IPv6 addresses on the home network now, or
    /// NetworkManager sharing the uplink's IPv6 with it (`ipv6.method
    /// shared` asks the uplink for a prefix and hands it out).
    pub fn home_public(&self) -> Vec<String> {
        let global = Cidr::parse("2000::/3");
        let mut public: Vec<String> =
            self.home_addresses.iter().filter(|a| global.is_some_and(|g| g.contains(a.address))).map(Cidr::to_string).collect();
        if self.ipv6_method.as_deref() == Some("shared") {
            public.push("the uplink's prefix, shared by NetworkManager (ipv6.method shared)".into());
        }
        public
    }
}

/// The public IPv6 the home would hold with these settings: what is there
/// now, and a delegated prefix when it is asked for.
pub fn wanted_public(s: &Settings, seen: &Seen) -> Vec<String> {
    let mut public = seen.home_public();
    if s.delegated && seen.ipv6_method.as_deref() != Some("shared") {
        public.push("a public prefix from the uplink (prefix delegation)".into());
    }
    public
}

/// The rule for public IPv6 at home: allowed only while wick's guard runs,
/// read from the machine. `public` names the addresses, in words; `None`
/// when they may stay.
pub fn public_needs_the_guard(public: &[String], seen: &Seen) -> Option<Problem> {
    if public.is_empty() || seen.inbound_guarded == Some(true) {
        return None;
    }
    let guard = match seen.inbound_guarded {
        Some(_) => "wick's gatekeeper is not running (table inet wick_gatekeeper is not loaded with its drop policy)",
        None => "whether wick's gatekeeper runs could not be read (nft -j list ruleset needs root)",
    };
    Some(Problem::about(
        "enabled",
        format!(
            "The home network has public IPv6 addresses ({}), which the whole internet could reach, and {guard}. Turn the gatekeeper on first (RFC 7084 S-1, RFC 6092).",
            public.join(", ")
        ),
    ))
}

impl Job for Ipv6 {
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
                "enabled",
                "Use IPv6 at home",
                "router advertisements with a ULA prefix (SLAAC)",
                "When on, home devices also get IPv6 addresses from the router's local prefix, so they reach each other and the router over IPv6. Without IPv6 from the uplink, they still use the old addresses for the internet.",
                FieldKind::Toggle,
                if s.enabled { "on" } else { "off" },
            ),
            Field::new(
                "local_prefix",
                "Local prefix",
                "ULA /48 (RFC 4193): fd + 40-bit random global id",
                "The home's private IPv6 street name, made once at random. Keep it: devices, names and rules remember it. Type another only to keep the one an old router used.",
                FieldKind::Text { max_len: 43 },
                s.local_prefix.map(|p| p.to_string()).unwrap_or_default(),
            ),
            Field::new(
                "delegated",
                "Public prefix from the uplink",
                "DHCPv6 prefix delegation (IA_PD) through NetworkManager's ipv6.method shared",
                "When on, the router asks the uplink for a public IPv6 prefix and hands it to the home network, so devices reach the internet over IPv6. Only while the gatekeeper runs: public addresses can be reached from the whole internet.",
                FieldKind::Toggle,
                if s.delegated { "on" } else { "off" },
            ),
            Field::new(
                "dhcpv6",
                "Also answer DHCPv6",
                "DHCPv6 server: off (SLAAC only), stateless (RFC 7084 L-8, O flag), or stateful with SLAAC (M flag)",
                "Every device makes its own IPv6 address from the announcement. Some also ask for one, or for the name server, over DHCPv6: say what the router answers them.",
                FieldKind::Choice {
                    options: vec![
                        Choice::new("off", "No: announcements only"),
                        Choice::new("stateless", "Name server only (stateless)"),
                        Choice::new("addresses", "Addresses too (stateful)"),
                    ],
                },
                s.dhcpv6.value(),
            ),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(on) = changes.get("enabled") {
            s.enabled = on == "on";
        }
        if let Some(on) = changes.get("delegated") {
            s.delegated = on == "on";
        }
        match changes.get("dhcpv6") {
            Some("stateless") => s.dhcpv6 = Dhcpv6::Stateless,
            Some("addresses") => s.dhcpv6 = Dhcpv6::Addresses,
            Some("off") => s.dhcpv6 = Dhcpv6::Off,
            _ => {}
        }
        match changes.get("local_prefix").map(str::trim) {
            None => {}
            Some("") => s.local_prefix = None,
            Some(text) => match LocalPrefix::parse(text) {
                Ok(prefix) => s.local_prefix = Some(prefix),
                Err(why) => problems.push(Problem::about("local_prefix", why)),
            },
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

    fn metrics(&self, settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(settings, seen)
    }
}

/// The numbers IPv6 at home measures now: the home bridge's IPv6
/// addresses, whether devices are told about them, the uplink's public
/// IPv6 addresses and road, and whether unasked knocks are turned away.
fn metrics(s: &Settings, seen: &Seen) -> Vec<Metric> {
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    let home = match seen.bridge {
        Some(_) => count(seen.home_addresses.len()),
        None => Reading::Unknown("the home bridge was not found".into()),
    };
    let yes_no = |yes: bool| if yes { "yes" } else { "no" }.to_string();
    let guarded = match seen.inbound_guarded {
        Some(guarded) => Reading::State { words: yes_no(guarded), good: s.enabled.then_some(guarded) },
        None => Reading::Unknown("the running firewall rules could not be read (it needs root)".into()),
    };
    let road = match &seen.ipv6_road {
        Some(through) => Reading::State { words: format!("through {through}"), good: None },
        None => Reading::State { words: "none".into(), good: None },
    };
    vec![
        Metric::new("ipv6_home_addresses", "IPv6 addresses at home", "IPv6 addresses on the home bridge (link-local left out)", home),
        Metric::new(
            "ipv6_announcing",
            "Telling devices",
            "router advertisements (RA) from the home bridge",
            Reading::State { words: yes_no(seen.announcing), good: s.enabled.then_some(seen.announcing) },
        ),
        Metric::new(
            "ipv6_public_addresses",
            "Public IPv6 on the uplink",
            "global IPv6 addresses on the WAN",
            count(seen.uplink_global.len()),
        ),
        Metric::new("ipv6_road", "IPv6 road out", "IPv6 default route", road),
        Metric::new("ipv6_inbound_guarded", "Unasked knocks turned away", "gatekeeper drops unsolicited inbound IPv4 and IPv6", guarded),
    ]
}

/// Rules for every way: a local prefix when IPv6 is on, no overlap with any
/// other IPv6 block on the router (Tailscale's among them), and no public
/// IPv6 at home without the guard.
fn check(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems: Vec<Problem> =
        if s.enabled { public_needs_the_guard(&wanted_public(s, seen), seen).into_iter().collect() } else { Vec::new() };
    if s.enabled {
        problems.extend(other_networks_problem(seen));
    }
    if s.enabled && s.delegated && s.dhcpv6 != Dhcpv6::Off {
        problems.push(Problem::about(
            "dhcpv6",
            "With a public prefix from the uplink, NetworkManager announces the home network itself and runs no DHCPv6 server there; choose \"No: announcements only\", or turn the public prefix off.",
        ));
    }
    problems.extend(check_prefix(s, seen));
    problems
}

/// Why IPv6 cannot be on beside other shared networks (round-3 judging
/// NW3-03). NetworkManager gives every shared network's dnsmasq one folder
/// of settings, and the line that makes the home network's dnsmasq answer
/// names at the router's IPv6 address (`listen-address`) cannot be limited
/// to one network: every other network's dnsmasq would try to listen there
/// too, find it taken, and stop, taking that network's addresses and names
/// with it (or, starting first, stop the home network's). Turning IPv6 off
/// is always allowed.
fn other_networks_problem(seen: &Seen) -> Option<Problem> {
    match &seen.other_networks {
        Some(others) if others.is_empty() => None,
        Some(others) => Some(Problem::about(
            "enabled",
            format!(
                "IPv6 at home cannot be on while another network is shared ({}): NetworkManager gives every network's dnsmasq the same folder of settings, and the line that makes the home network's dnsmasq answer names at the router's IPv6 address would make theirs try the same address, find it taken, and stop. Leave IPv6 off, or remove the other networks on the Home network page first; IPv6 from a dnsmasq of each network's own is not built yet.",
                others.join(", ")
            ),
        )),
        None => Some(Problem::about(
            "enabled",
            "The profile list could not be read (nmcli connection show), so it is not known whether another network's dnsmasq shares the home network's folder of settings; IPv6 would stop it.",
        )),
    }
}

/// A local prefix when IPv6 is on, and no overlap with any other block.
fn check_prefix(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let Some(prefix) = s.local_prefix else {
        if !s.enabled {
            return Vec::new();
        }
        let offer = seen.suggested.map(|p| format!(" A fresh random one: {p}.")).unwrap_or_default();
        return vec![Problem::about("local_prefix", format!("IPv6 at home needs a local prefix, made once at random and kept.{offer}"))];
    };
    let others: Vec<Claim> = seen.claims.iter().filter(|c| c.interface.is_none() || c.interface != seen.bridge).cloned().collect();
    let clashes = address_plan::reserved(&prefix.cidr(), "the local prefix").into_iter().chain(address_plan::conflicts(
        &prefix.cidr(),
        "the local prefix",
        &others,
    ));
    clashes.map(|clash| Problem::about("local_prefix", format!("{clash} Choose another local prefix."))).collect()
}

/// One line of RFC 7084's checklist, as it stands here.
struct Requirement {
    id: &'static str,
    asks: &'static str,
    met: Option<bool>,
    because: String,
}

fn requirements(s: &Settings, seen: &Seen) -> Vec<Requirement> {
    let upstream = seen.has_upstream();
    let shared = s.enabled && s.delegated;
    vec![
        Requirement {
            id: "G-4, L-4",
            asks: "Never offer to be the road to the internet without IPv6 from the uplink.",
            met: if shared { None } else { Some(true) },
            because: if shared {
                "With a delegated prefix NetworkManager sends the announcements itself, with a router lifetime of 900 s; whether it does so before a prefix arrives is not documented for 1.46, so it is to be confirmed on a board with IPv6.".into()
            } else {
                "Every announcement says router lifetime 0 (\"not a road to the internet\"): this way announces only the local prefix.".into()
            },
        },
        Requirement {
            id: "L-2",
            asks: "Give each home network its own /64.",
            met: Some(s.local_prefix.is_some()),
            because: s.local_prefix.map_or("No local prefix is chosen yet.".into(), |p| format!("The home network gets {}.", p.home())),
        },
        Requirement {
            id: "ULA-1, ULA-2",
            asks: "Make a unique local prefix, and keep it the same across restarts.",
            met: Some(s.local_prefix.is_some()),
            because: "It is made once from the kernel's random source and kept in ipv6.json.".into(),
        },
        Requirement {
            id: "L-13",
            asks: "When a prefix changes, tell devices the old one is gone (lifetime 0).",
            met: Some(false),
            because:
                "Not done: after a change of local prefix, devices drop the old addresses only when they expire (the address lifetime)."
                    .into(),
        },
        Requirement {
            id: "S-1",
            asks: "Refuse unasked knocks from the internet before any device gets a public IPv6 address (RFC 6092).",
            met: seen.inbound_guarded,
            because: match seen.inbound_guarded {
                Some(true) => {
                    "wick's gatekeeper table runs, turning away unasked IPv4 and IPv6 alike (read from the running rules).".into()
                }
                Some(false) => "wick's gatekeeper is not running: public IPv6 addresses at home are refused until it is.".into(),
                None => "The running rules could not be read, so public IPv6 addresses at home are refused.".into(),
            },
        },
        Requirement {
            id: "WPD-1",
            asks: "Ask the uplink for a prefix to hand out (DHCPv6 prefix delegation).",
            met: if shared || upstream { Some(shared) } else { None },
            because: match (shared, upstream) {
                (true, _) => "NetworkManager asks the uplink for a prefix (ipv6.method shared on the home profile) and hands a /64 of it to the home network.".into(),
                (false, true) => "The uplink has IPv6: turn on \"Public prefix from the uplink\" to ask it for a prefix.".into(),
                (false, false) => "Off, and the uplink offers no IPv6 now, so there would be nothing to ask for.".into(),
            },
        },
        Requirement {
            id: "L-8",
            asks: "Offer a DHCPv6 server on the home network (stateless or with addresses).",
            met: Some(s.dhcpv6 != Dhcpv6::Off && !shared),
            because: match (shared, s.dhcpv6) {
                (true, _) => "With a delegated prefix NetworkManager announces the network itself and runs no DHCPv6 server.".into(),
                (false, Dhcpv6::Off) => "Off: devices make their own addresses and learn the name server from the announcement (RDNSS).".into(),
                (false, Dhcpv6::Stateless) => "dnsmasq answers DHCPv6 with the name server (stateless, the O flag).".into(),
                (false, Dhcpv6::Addresses) => "dnsmasq hands out addresses over DHCPv6 (the M flag), and devices may still make their own.".into(),
            },
        },
    ]
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let unknown = || "unknown".to_string();
    let homes: Vec<String> = seen.home_addresses.iter().map(Cidr::to_string).collect();
    let on_now = seen.announcing && !seen.home_addresses.is_empty();
    let rows = vec![
        ("IPv6 at home", "router advertisements", if on_now { "on".to_string() } else { "off".to_string() }),
        (
            "Local prefix",
            "ULA /48",
            s.local_prefix.map(|p| p.to_string()).or(seen.suggested.map(|p| format!("none chosen (offered: {p})"))).unwrap_or_else(unknown),
        ),
        ("Home network", "LAN /64", s.local_prefix.map(|p| p.home().to_string()).unwrap_or_else(unknown)),
        ("Router's IPv6 addresses", "on the bridge", if homes.is_empty() { "none".to_string() } else { homes.join(", ") }),
        ("Bridge", "LAN interface", seen.bridge.clone().unwrap_or_else(unknown)),
        ("Run as", "ipv6.method", seen.ipv6_method.clone().unwrap_or_else(unknown)),
        ("Public prefix", "prefix delegation", if s.delegated { "asked from the uplink".to_string() } else { "not asked".to_string() }),
        ("DHCPv6", "DHCPv6 server", s.dhcpv6.value().to_string()),
    ];
    let rows = rows.into_iter().map(|(plain, expert, value)| vec![Node::body(plain), Node::muted(expert), Node::body(value)]).collect();
    let columns = vec![ColumnName::new("what", "setting"), ColumnName::term(), ColumnName::new("now", "value")];
    let mut home =
        vec![Node::heading("IPv6 at home now"), Node::Table { columns, rows }, Node::muted(format!("Read from: {}.", seen.source))];
    for note in &seen.notes {
        home.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    if let (true, Some(others)) = (seen.announcing, seen.other_networks.as_ref().filter(|o| !o.is_empty())) {
        home.push(Node::row(vec![
            Node::badge("stops other networks", Status::Warning),
            Node::body(format!(
                "IPv6's settings are in the folder every shared network's dnsmasq reads, and {} cannot answer names at the home network's IPv6 address the way the home network's does: its dnsmasq stops at its next start. Turn IPv6 off here, or remove the other networks.",
                others.join(", ")
            )),
        ]));
    }
    let globals: Vec<String> = seen.uplink_global.iter().map(Cidr::to_string).collect();
    let uplink_says = if seen.has_upstream() {
        format!(
            "The uplink has IPv6 of its own ({}). {}",
            globals.join(", "),
            if seen.ipv6_method.as_deref() == Some("shared") {
                "NetworkManager asks it for a prefix and hands a piece to the home network (prefix delegation)."
            } else {
                "Turn on \"Public prefix from the uplink\" to hand a piece of it to the home network (prefix delegation)."
            }
        )
    } else {
        format!(
            "The uplink{} offers no IPv6 prefix: it has link-local addresses only and no IPv6 road to the internet. Home devices get local IPv6 addresses only, and use the old addresses for the internet.",
            seen.uplink.as_ref().map(|u| format!(" ({u})")).unwrap_or_default()
        )
    };
    let upstream = vec![
        Node::anchor("uplink-v6"),
        Node::heading("IPv6 from the uplink"),
        Node::row(vec![Node::badge(if seen.has_upstream() { "has IPv6" } else { "no IPv6" }, Status::Neutral), Node::body(uplink_says)]),
    ];
    let mut checklist = vec![Node::heading("What RFC 7084 asks of a home router")];
    let rows = requirements(s, seen)
        .into_iter()
        .map(|r| {
            let (word, status) = match r.met {
                Some(true) => ("met", Status::Ok),
                Some(false) => ("not met", Status::Warning),
                None => ("not yet", Status::Neutral),
            };
            vec![Node::code(r.id), Node::body(r.asks), Node::badge(word, status), Node::muted(r.because)]
        })
        .collect();
    let columns = vec![
        ColumnName::new("rule", "RFC 7084"),
        ColumnName::new("asks", "requirement"),
        ColumnName::new("here", "status"),
        ColumnName::new("why", "detail"),
    ];
    checklist.push(Node::Table { columns, rows });
    checklist.push(Node::muted("Inbound IPv6 from the internet must be refused before any device gets a public IPv6 address: the gatekeeper does it, for IPv4 and IPv6 in one table, once it is on, and this job checks the running rules before it allows one. With local addresses only, nothing from the internet can reach them."));
    let public = if s.enabled { wanted_public(s, seen) } else { seen.home_public() };
    if let Some(problem) = public_needs_the_guard(&public, seen) {
        checklist.push(Node::row(vec![Node::badge("unguarded", Status::Problem), Node::body(problem.says)]));
    }
    Node::column(vec![
        Node::card(home),
        Node::card(upstream),
        Node::card(checklist),
        Node::card(vec![Node::link("The home network (its IPv4 address and bridge)", Action::open("home-network"))]),
        Node::not_here(&[
            (
                "tunnels",
                "IPv6 through a tunnel over IPv4 (6in4 to a tunnel broker, RFC 4213; 6rd from the provider, RFC 5969): not built. 6in4 needs a public IPv4 address that IP protocol 41 reaches, which the board's uplink behind the hotel's address sharing cannot give, so it could never be tried here. NetworkManager has the tunnel (ip-tunnel mode sit) but nothing to keep a broker's endpoint up to date, and no 6rd at all.",
            ),
            (
                "nptv6",
                "Prefix translation (NPTv6, RFC 6296, Experimental) and NAT66: not built. With a delegated prefix every device has its own address, as RFC 7084 asks. The one case it would help, an uplink that gives the router an address but no prefix, means sharing the home's local (fd..) addresses out, and the gatekeeper keeps local addresses off the uplink on purpose (RFC 6092 REC-7); that needs a decision first.",
            ),
        ]),
    ])
}

/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Ipv6).way(nm_dnsmasq::NmDnsmasq).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert_eq!(on_board("ipv6_public_addresses"), Some(Reading::Count(0)), "the board's provider gives no IPv6");
        assert_eq!(on_board("ipv6_road"), Some(Reading::State { words: "none".into(), good: None }));
        assert!(matches!(on_board("ipv6_home_addresses"), Some(Reading::Count(_))));
    }

    #[test]
    fn unread_rules_and_a_missing_bridge_are_not_known() {
        let metrics = metrics(&Settings::default(), &Seen::default());
        for id in ["ipv6_home_addresses", "ipv6_inbound_guarded"] {
            assert!(metrics.iter().any(|m| m.id == id && matches!(m.reading, Reading::Unknown(_))), "{id}");
        }
    }

    /// A look that read the profile list and found no other network.
    fn read() -> Seen {
        Seen { other_networks: Some(Vec::new()), ..Seen::default() }
    }

    fn prefix(text: &str) -> LocalPrefix {
        LocalPrefix::parse(text).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn a_local_prefix_is_fd_with_forty_random_bits_as_a_48() {
        assert_eq!(
            LocalPrefix::from_random(&[0x4a, 0x7f, 0x13, 0xc2, 0x90]).map(|p| p.to_string()),
            Some("fd4a:7f13:c290::/48".to_string())
        );
        assert_eq!(prefix("fd4a:7f13:c290::/48").home().to_string(), "fd4a:7f13:c290::/64");
        assert_eq!(prefix("fd4a:7f13:c290::/48").router().map(|r| r.to_string()), Some("fd4a:7f13:c290::1/64".to_string()));
        for bad in ["fc00:1:2::/48", "fd4a:7f13:c290::/56", "fd4a:7f13:c290::1/48", "2001:db8::/48", "10.0.0.0/8", "fd4a:7f13:c290::"] {
            assert!(LocalPrefix::parse(bad).is_err(), "{bad}");
        }
        assert_eq!(LocalPrefix::from_random(&[1, 2]), None, "too few random bytes");
    }

    #[test]
    fn turning_ipv6_on_needs_a_local_prefix_and_offers_one() {
        let seen = Seen { suggested: LocalPrefix::from_random(&[0x4a, 0x7f, 0x13, 0xc2, 0x90]), ..read() };
        let problems = check(&Settings { enabled: true, ..Settings::default() }, &seen);
        assert!(problems[0].says.contains("A fresh random one: fd4a:7f13:c290::/48"));
        assert!(check(&Settings::default(), &seen).is_empty(), "off needs nothing");
    }

    #[test]
    fn tailscales_ipv6_range_is_not_a_local_prefix_for_home() {
        let s = Settings { enabled: true, local_prefix: Some(prefix("fd7a:115c:a1e0::/48")), ..Settings::default() };
        assert!(check(&s, &read())[0].says.contains("Tailscale's IPv6 range"));
    }

    #[test]
    fn public_ipv6_at_home_is_refused_until_the_gatekeeper_runs() {
        let public = Seen {
            home_addresses: vec![Cidr::parse("2001:db8:77::1/64").unwrap_or_else(|| panic!("a prefix"))],
            inbound_guarded: Some(false),
            ..read()
        };
        let s = Settings { enabled: true, local_prefix: Some(prefix("fd4a:7f13:c290::/48")), ..Settings::default() };
        let said: String = check(&s, &public).iter().map(|p| p.says.clone()).collect();
        assert!(said.contains("public IPv6 addresses (2001:db8:77::1/64)") && said.contains("Turn the gatekeeper on first"), "{said}");
        let unknown = Seen { inbound_guarded: None, ..public.clone() };
        assert!(check(&s, &unknown).iter().any(|p| p.says.contains("could not be read")), "unknown counts as unguarded");
        let guarded = Seen { inbound_guarded: Some(true), ..public };
        assert!(check(&s, &guarded).is_empty());
        let shared = Seen { ipv6_method: Some("shared".into()), inbound_guarded: Some(false), ..read() };
        assert!(
            public_needs_the_guard(&shared.home_public(), &shared).is_some(),
            "NetworkManager sharing the uplink's prefix is public too"
        );
        assert!(
            public_needs_the_guard(&Seen::default().home_public(), &Seen::default()).is_none(),
            "local addresses only: nothing to guard"
        );
    }

    #[test]
    fn without_ipv6_from_the_uplink_the_checklist_says_so() {
        let text = page(&Settings::default(), &Seen { uplink: Some("wlx020000000a90".into()), ..read() }).labels().join("\n");
        assert!(text.contains("The uplink (wlx020000000a90) offers no IPv6 prefix"));
        assert!(text.contains("G-4, L-4") && text.contains("WPD-1") && text.contains("not yet"));
    }
}
