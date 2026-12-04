//! The tunnel job: a private, locked road between two places over the
//! internet.
//!
//! In plain words: a tunnel is a pipe through the public internet that only
//! its two ends can open. A phone far away can use it to reach home as if it
//! were on the home Wi-Fi; or the router can send some of its traffic out
//! somewhere else. Nobody along the way can read what goes through.
//!
//! This file is the **job**: one safety switch shared by every way (may the
//! tunnel carry everything, the "full tunnel"), the page (is it running,
//! this end's addresses and key, the other ends, what goes through it) and
//! the guide. Two ways do it, each in its own file, each with its own
//! settings:
//!
//! - [`wireguard_nm`]: a WireGuard tunnel run by NetworkManager, from one
//!   profile file wick writes (the private key lives only there). The board
//!   has no `wg` tool and does not need one.
//! - [`tailscale`]: Tailscale, the mesh VPN the board runs: which exit node
//!   to use, whether to use the home networks other devices offer, which of
//!   this router's networks to offer.
//!
//! [`keys`] holds the WireGuard key arithmetic (X25519, RFC 7748), the
//! pre-shared key type and base64; [`new_end`] a new end's one-time config
//! and its QR code.
//!
//! The two ways hand the job to each other ([`wick_core::Way::HANDOVER`]):
//! on the board Tailscale is found running, and choosing WireGuard under
//! Way is one plan that starts the WireGuard tunnel while Tailscale keeps
//! running untouched (it may carry the owner's own way in; the tests in
//! `way_in_tests.rs` fail if any handover step stops, changes or logs it
//! out). Handing back takes the WireGuard tunnel down and keeps its keys.
//!
//! Expert terms: a VPN; WireGuard (Noise IK handshake, Curve25519,
//! ChaCha20-Poly1305; cryptokey routing: a peer's AllowedIPs are both its
//! routes and the addresses it may send from); a full tunnel (`0.0.0.0/0`,
//! `::/0`, or a Tailscale exit node) versus a split tunnel (only listed
//! ranges). Rules every way keeps: a tunnel's addresses and a peer's ranges
//! never overlap the home network, the uplink, Docker, Tailscale or each
//! other (`crate::address_plan`, docs/standard.md N-04, J-02); carrying
//! everything needs the owner's explicit switch.
//!
//! What is read and what Apply does is each way's. Changing a tunnel can cut
//! the owner off when they come in through it, so it is always high impact.

pub mod keys;
pub mod new_end;
pub mod tailscale;
#[cfg(test)]
mod way_in_tests;
pub mod wireguard_nm;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::address_plan::{Claim, Prefix};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "tunnel",
    title: "Tunnel",
    expert: "VPN: WireGuard through NetworkManager, or Tailscale (exit node, subnet routes); split or full tunnel",
    summary: "A private, encrypted road between two places over the internet.",
    parameters: &[MOST_PEERS],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/tunnel.md") } else { "" },
    source: file!(),
    // A new end's config is shown once by wickd itself, after the password
    // (docs/standard.md J-01): the card and its page are wickd's.
    wickd: wick_core::FromWickd { card: Some(wick_core::WickdCard::NewTunnelEnd), ..wick_core::FromWickd::NOTHING },
};

pub const MOST_PEERS: Parameter = Parameter {
    key: "most_peers",
    label: "Most other ends",
    help: "How many other ends (phones, laptops, other routers) one WireGuard tunnel may list.",
    unit: "peers",
    default: 64,
    min: 1,
    max: 1_024,
};

/// A range at least this wide (a shorter prefix) carries most of the
/// internet, so it counts as a full tunnel: more than one /8 of IPv4, or
/// more than one /16 of IPv6 (the same rule as the road map's).
pub const WIDEST_SPLIT_IPV4: u8 = 8;
pub const WIDEST_SPLIT_IPV6: u8 = 16;

pub struct Tunnel;

/// What the owner wants for every way. Each way keeps its own settings (the
/// WireGuard peers, the Tailscale exit node) in its own types.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// May the tunnel carry all internet traffic (a WireGuard peer with
    /// `0.0.0.0/0`, a Tailscale exit node)? Off unless the owner says so.
    pub full_tunnel_allowed: bool,
    #[serde(default)]
    pub tuning: Tuning,
}

/// One other end of the tunnel, as the page shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PeerNow {
    pub name: String,
    /// Its addresses (Tailscale), or the ranges it may use (WireGuard).
    pub addresses: String,
    /// Where it is reached, or whether it is online.
    pub reach: String,
    /// "exit node in use", "offers an exit node", its key...
    pub note: String,
}

/// What the tunnel is doing now, as both ways see it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// "WireGuard" or "Tailscale".
    pub kind: String,
    pub running: Option<bool>,
    pub interface: Option<String>,
    /// This end's addresses in the tunnel.
    pub addresses: Vec<String>,
    /// This end's name in the tunnel's network (Tailscale).
    pub name: Option<String>,
    /// This end's public key (WireGuard): give it to the other ends.
    pub public_key: Option<String>,
    pub listen_port: Option<u16>,
    pub peers: Vec<PeerNow>,
    /// What goes through the tunnel, in sentences.
    pub carries: Vec<String>,
    /// The name of the new end whose one-time config waits to be shown.
    pub new_end_waiting: Option<String>,
    /// Every address block on the machine.
    pub claims: Vec<Claim>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Job for Tunnel {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, _settings: &Settings, seen: &Seen) -> Node<Action> {
        page(seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let mut fields = vec![Field::new(
            "full_tunnel_allowed",
            "Allow carrying all internet traffic",
            "full tunnel: AllowedIPs 0.0.0.0/0 or ::/0, or a Tailscale exit node",
            "Off keeps a typo from sending everything through the tunnel. Turn it on only if you mean the router's whole internet to go out the other end.",
            FieldKind::Toggle,
            if s.full_tunnel_allowed { "on" } else { "off" },
        )
        .advanced()];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        if let Some(on) = changes.get("full_tunnel_allowed") {
            s.full_tunnel_allowed = on == "on";
        }
        s.tuning.apply(changes, ABOUT.parameters);
        Vec::new()
    }

    fn check(&self, _settings: &Settings, _seen: &Seen) -> Vec<Problem> {
        // Every rule here is about a way's own settings (WireGuard's peers,
        // Tailscale's exit node), which the job does not see; each way
        // checks them with `full_tunnel_refused` and the address plan.
        Vec::new()
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(seen)
    }
}

/// The numbers the tunnel measures now: is it up, how many other ends it
/// has, how many addresses this end holds in it, and what it carries.
/// When its program could not be asked, whether it runs is not known.
fn metrics(seen: &Seen) -> Vec<Metric> {
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    let kind = if seen.kind.is_empty() { "the tunnel" } else { seen.kind.as_str() };
    let running = match seen.running {
        Some(true) => Reading::State { words: "up".into(), good: Some(true) },
        Some(false) => Reading::State { words: "down".into(), good: None },
        None => Reading::Unknown(format!("{kind} did not say whether it runs")),
    };
    let ends = match seen.running {
        None => Reading::Unknown(format!("{kind} did not say whether it runs")),
        Some(_) => count(seen.peers.len()),
    };
    vec![
        Metric::new("tunnel_up", "Tunnel up", "tunnel interface state (WireGuard or Tailscale)", running),
        Metric::new("tunnel_peers", "Other ends", "peers", ends),
        Metric::new("tunnel_addresses", "Addresses in the tunnel", "this end's tunnel addresses", count(seen.addresses.len())),
        Metric::new("tunnel_carries", "Networks it carries", "allowed IPs and routes through the tunnel", count(seen.carries.len())),
    ]
}

/// Does this range carry most of the internet (a full tunnel)?
pub fn carries_everything(range: &Prefix) -> bool {
    range.length() < if range.is_ipv6() { WIDEST_SPLIT_IPV6 } else { WIDEST_SPLIT_IPV4 }
}

/// The full-tunnel rule every way keeps: carrying everything needs the
/// owner's switch. `what` names the thing in the way's words.
pub fn full_tunnel_refused(s: &Settings, setting: &str, what: &str) -> Option<Problem> {
    (!s.full_tunnel_allowed).then(|| {
        Problem::about(
            setting,
            format!("{what} would send all of the router's internet traffic through the tunnel. Turn on \"Allow carrying all internet traffic\" if you mean it."),
        )
    })
}

fn page(seen: &Seen) -> Node<Action> {
    let unknown = || "unknown".to_string();
    let (badge, status) = match seen.running {
        Some(true) => ("running", Status::Ok),
        Some(false) => ("not running", Status::Neutral),
        None => ("unknown", Status::Warning),
    };
    let mut rows = vec![
        ("Kind", "VPN", seen.kind.clone()),
        ("Interface", "tunnel device", seen.interface.clone().unwrap_or_else(unknown)),
        ("This end's addresses", "tunnel addresses", if seen.addresses.is_empty() { "none".into() } else { seen.addresses.join(", ") }),
    ];
    if let Some(name) = &seen.name {
        rows.push(("This end's name", "DNS name", name.clone()));
    }
    if let Some(port) = seen.listen_port {
        rows.push(("Listens on", "UDP port", port.to_string()));
    }
    let rows = rows.into_iter().map(|(plain, expert, value)| vec![Node::body(plain), Node::muted(expert), Node::body(value)]).collect();
    let columns = vec![ColumnName::new("what", "setting"), ColumnName::term(), ColumnName::new("now", "value")];
    let mut now = vec![
        Node::anchor("status"),
        Node::heading("The tunnel now"),
        Node::row(vec![Node::badge(badge, status), Node::body(seen.kind.clone())]),
        Node::Table { columns, rows },
    ];
    if let Some(key) = &seen.public_key {
        now.push(Node::body("This end's public key (give it to the other ends; the private key never leaves the router):"));
        now.push(Node::code(key.clone()));
    }
    if let Some(name) = &seen.new_end_waiting {
        now.push(Node::row(vec![
            Node::badge("waiting", Status::Warning),
            Node::body(format!("The new end {name}'s config waits to be shown once: see \"A new end's config\" below.")),
        ]));
    }
    now.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("note", Status::Warning), Node::body(note.clone())]));
    }
    let mut peers = vec![Node::anchor("wireguard"), Node::heading("The other ends")];
    if seen.peers.is_empty() {
        peers.push(Node::muted("None yet."));
    } else {
        let rows = seen
            .peers
            .iter()
            .map(|p| {
                vec![Node::body(p.name.clone()), Node::code(p.addresses.clone()), Node::body(p.reach.clone()), Node::muted(p.note.clone())]
            })
            .collect();
        let columns = vec![
            ColumnName::new("name", "peer"),
            ColumnName::new("addresses", "AllowedIPs / Tailscale IPs"),
            ColumnName::new("reached", "endpoint / online"),
            ColumnName::new("note", "detail"),
        ];
        peers.push(Node::Table { columns, rows });
    }
    let mut carries = vec![Node::heading("What goes through the tunnel")];
    if seen.carries.is_empty() {
        carries.push(Node::muted("Nothing but traffic between the tunnel's own ends."));
    }
    carries.extend(seen.carries.iter().map(|c| Node::body(c.clone())));
    carries.push(Node::muted(
        "Which home devices the other ends may reach, and the tunnel's port on the uplink, are the gatekeeper's to decide: list the tunnel's connection (wg0, tailscale0) in its tunnel zone; it opens a listed WireGuard tunnel's port, and lets tunnel devices reach home devices or the admin doors only when you say so.",
    ));
    Node::column(vec![
        Node::card(now),
        Node::card(peers),
        Node::card(carries),
        Node::card(vec![
            Node::link("The road rules (send one device through the tunnel)", Action::open("road-rules")),
            Node::link("The gatekeeper (the tunnel zone and its door)", Action::open("gatekeeper")),
            // Round-3 UI3-07: the kill switch where people look for it.
            Node::body("Keep a device off the internet when the tunnel is down (a kill switch): on the gatekeeper's Roads by port or protocol, a rule ending in only wg0."),
            Node::link(
                "Add a kill switch (Gatekeeper, Roads by port or protocol)",
                Action::OpenSection { job: "gatekeeper".into(), section: "marks".into() },
            ),
        ]),
        Node::not_here(&[(
            "openvpn",
            "OpenVPN: not planned as a way. WireGuard and Tailscale do the same job with less code and better defaults; openvpn is not on the board.",
        )]),
    ])
}

/// The concept: this job with its ways, best first.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Tunnel).way(wireguard_nm::WireguardNm).way(tailscale::Tailscale).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert_eq!(on_board("tunnel_up"), Some(Reading::State { words: "up".into(), good: Some(true) }), "the board runs Tailscale");
        assert_eq!(on_board("tunnel_peers"), Some(Reading::Count(1)));
        assert_eq!(on_board("tunnel_addresses"), Some(Reading::Count(2)), "an IPv4 and an IPv6 address");
    }

    #[test]
    fn a_tunnel_nobody_asked_is_not_known() {
        assert!(metrics(&Seen::default()).iter().take(2).all(|m| matches!(m.reading, Reading::Unknown(_))));
    }

    fn prefix(text: &str) -> Prefix {
        Prefix::parse(text).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn a_range_as_wide_as_most_of_the_internet_is_a_full_tunnel() {
        assert!(carries_everything(&prefix("0.0.0.0/0")) && carries_everything(&prefix("::/0")));
        assert!(carries_everything(&prefix("0.0.0.0/1")) && carries_everything(&prefix("2000::/3")));
        assert!(!carries_everything(&prefix("10.0.0.0/8")) && !carries_everything(&prefix("fd00::/16")));
    }

    #[test]
    fn a_full_tunnel_needs_the_owners_switch() {
        assert!(full_tunnel_refused(&Settings::default(), "x", "Peer phone")
            .is_some_and(|p| p.says.contains("Allow carrying all internet traffic")));
        assert!(full_tunnel_refused(&Settings { full_tunnel_allowed: true, ..Settings::default() }, "x", "y").is_none());
    }
}
