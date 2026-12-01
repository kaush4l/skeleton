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
//! This file is the **job**: settings (on or off, the local prefix, the
//! announcement timing), the form, the checks and the page (with RFC 7084's
//! requirements for a home router, each marked met or not). One way does it
//! today, [`nm_dnsmasq`]: the home profile gets the prefix's first address,
//! and NetworkManager's dnsmasq sends the announcements.
//!
//! Expert terms: unique local addresses (ULA, RFC 4193: `fd00::/8` with a
//! random 40-bit global id, a /48 per site, a /64 per network); router
//! advertisements and SLAAC (RFC 4861, RFC 4862); a router lifetime of 0
//! means "not a default router" (RFC 7084 G-4, L-4: no default route offered
//! without IPv6 upstream); prefix lifetimes capped as RFC 9096 asks; prefix
//! delegation (DHCPv6 IA_PD, RFC 9915) when an uplink offers it.
//!
//! What is read and what Apply does is the way's; changing IPv6 restarts the
//! home network, so it is high impact.

pub mod nm_dnsmasq;

use std::fmt;
use std::net::{IpAddr, Ipv6Addr};

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Node, Parameter, Problem, Status, Tuning};

use crate::address_plan::{self, Claim, Prefix};
use crate::net::Cidr;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "ipv6",
    title: "Next-generation addresses",
    expert: "IPv6: unique local prefix (RFC 4193), router advertisements and SLAAC (RFC 4861, 4862), RFC 7084 home-router rules",
    summary: "The newer, longer addresses, handed out to each home network and guarded like the old ones.",
    parameters: &[ANNOUNCE_EVERY, ADDRESS_LIFETIME],
    guide: include_str!("../../../../../docs/manual/ipv6.md"),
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

/// What the owner wants. Stored as `ipv6.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// IPv6 at home on or off.
    pub enabled: bool,
    /// The site's local prefix, made once and kept even while IPv6 is off.
    pub local_prefix: Option<LocalPrefix>,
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
    /// Every address block on the machine.
    pub claims: Vec<Claim>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Seen {
    /// The uplink has IPv6 of its own: a global address and a road.
    pub fn has_upstream(&self) -> bool {
        !self.uplink_global.is_empty() && self.ipv6_road.is_some()
    }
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
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(on) = changes.get("enabled") {
            s.enabled = on == "on";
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
}

/// Rules for every way: a local prefix when IPv6 is on, and no overlap with
/// any other IPv6 block on the router (Tailscale's among them).
fn check(s: &Settings, seen: &Seen) -> Vec<Problem> {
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
    vec![
        Requirement {
            id: "G-4, L-4",
            asks: "Never offer to be the road to the internet without IPv6 from the uplink.",
            met: Some(true),
            because:
                "Every announcement says router lifetime 0 (\"not a road to the internet\"): this way announces only the local prefix."
                    .into(),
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
            id: "WPD-1",
            asks: "Ask the uplink for a prefix to hand out (DHCPv6 prefix delegation).",
            met: None,
            because: if upstream {
                "The uplink has IPv6, but asking it for a prefix is not written yet.".into()
            } else {
                "The uplink offers no IPv6 prefix, so there is nothing to ask for.".into()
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
    ];
    let rows = rows.into_iter().map(|(plain, expert, value)| vec![Node::body(plain), Node::muted(expert), Node::body(value)]).collect();
    let columns = vec![ColumnName::new("what", "setting"), ColumnName::new("expert term", "term"), ColumnName::new("now", "value")];
    let mut home =
        vec![Node::heading("IPv6 at home now"), Node::Table { columns, rows }, Node::muted(format!("Read from: {}.", seen.source))];
    for note in &seen.notes {
        home.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let globals: Vec<String> = seen.uplink_global.iter().map(Cidr::to_string).collect();
    let uplink_says = if seen.has_upstream() {
        format!(
            "The uplink has IPv6 of its own ({}). Handing a piece of it to the home network (prefix delegation) is not written yet.",
            globals.join(", ")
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
    checklist.push(Node::muted("Inbound IPv6 from the internet must be refused before any device gets a public IPv6 address: the gatekeeper does it, for IPv4 and IPv6 in one table, once it is on. With local addresses only, nothing from the internet can reach them."));
    Node::column(vec![
        Node::card(home),
        Node::card(upstream),
        Node::card(checklist),
        Node::card(vec![Node::link("The home network (its IPv4 address and bridge)", Action::open("home-network"))]),
    ])
}

/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Ipv6).way(nm_dnsmasq::NmDnsmasq).build()
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let seen = Seen { suggested: LocalPrefix::from_random(&[0x4a, 0x7f, 0x13, 0xc2, 0x90]), ..Seen::default() };
        let problems = check(&Settings { enabled: true, ..Settings::default() }, &seen);
        assert!(problems[0].says.contains("A fresh random one: fd4a:7f13:c290::/48"));
        assert!(check(&Settings::default(), &seen).is_empty(), "off needs nothing");
    }

    #[test]
    fn tailscales_ipv6_range_is_not_a_local_prefix_for_home() {
        let s = Settings { enabled: true, local_prefix: Some(prefix("fd7a:115c:a1e0::/48")), ..Settings::default() };
        assert!(check(&s, &Seen::default())[0].says.contains("Tailscale's IPv6 range"));
    }

    #[test]
    fn without_ipv6_from_the_uplink_the_checklist_says_so() {
        let text = page(&Settings::default(), &Seen { uplink: Some("wlx020000000a90".into()), ..Seen::default() }).labels().join("\n");
        assert!(text.contains("The uplink (wlx020000000a90) offers no IPv6 prefix"));
        assert!(text.contains("G-4, L-4") && text.contains("WPD-1") && text.contains("not yet"));
    }
}
