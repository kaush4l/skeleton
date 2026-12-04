//! The guest network job: visitors get the internet, but not the family's
//! computers or the router's settings.
//!
//! In plain words: a friend visiting wants the Wi-Fi. Giving them the
//! family's Wi-Fi password lets their phone see the family's printer, the
//! photo frame, and the router's own page. A guest network is a second
//! network just for visitors, with its own name on the radio, its own
//! addresses, and a wall around it: guests can ask the router for an address
//! and look up names, and go out to the internet. Nothing else. Not the
//! home, not the router's settings, not the hotel's network behind the
//! router, and nobody outside can start a conversation with a guest.
//!
//! A guest network takes four parts, and this job owns one of them:
//!
//! 1. **The wall** (this job): wick's own table `table inet wick_guest`.
//! 2. **The guest network** itself, a bridge called `br-guest` with its own
//!    address range (10.78.0.1/24 unless set otherwise): the home network
//!    job makes it.
//! 3. **The address pool** on it, which hands guests addresses and answers
//!    their name lookups (the address pool job; NetworkManager's shared
//!    mode or wick's own dnsmasq there).
//! 4. **The guest Wi-Fi name** on the radio, in that bridge, with guests
//!    kept apart from each other: the wireless network job's "Guest Wi-Fi",
//!    a second network block in hostapd's file. It goes on the air only
//!    while this wall is loaded, and this job refuses to take the wall down
//!    while a guest Wi-Fi is in the bridge.
//!
//! The page shows each part as there or missing, read from the machine.
//! 5. **The gatekeeper** knowing `br-guest` as a guest connection, or its
//!    own drop-by-default would turn guests away.
//!
//! The wall goes up before the rest exists, so the moment `br-guest`
//! appears, it is already walled in (fail closed). This job never reads
//! another job's settings: it looks at what the others left on the machine
//! (the bridge, its address, an access point in it, NetworkManager's shared
//! table for it, the gatekeeper's table) (A23, A26).
//!
//! Expert terms: an isolated guest zone (`docs/standard.md` A-06): input
//! limited to DHCP, DHCPv6, DNS and the ICMP/ICMPv6 messages the network
//! needs; forward only to the uplink, never to private (RFC 1918), shared
//! (RFC 6598), link-local or unique local (RFC 4193) destinations; replies
//! only into the guest network; source addresses checked (BCP 38, RFC 2827).

pub mod nftables;

use std::fmt;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Field, FieldKind, Job, Metric, Node, Problem, Reading, Status};

use crate::address_plan::{self, Claim, Prefix};
use crate::net::Cidr;
use crate::net::IfName;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "guest-network",
    title: "Guest network",
    expert: "Isolated guest zone: own bridge and subnet, internet only (nftables)",
    summary: "Visitors get the internet, but not the family's computers or the router's settings.",
    parameters: &[],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/guest-network.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd {
        at_restart: wick_core::AtRestart::FirewallTable { table_file: nftables::TABLE.file },
        ..wick_core::FromWickd::NOTHING
    },
};

/// The guest bridge's name when the settings name none (named once, in
/// the networks module, for the three jobs that use it).
pub const DEFAULT_BRIDGE: &str = crate::networks::GUEST.bridge;

/// The router's address on the guest network when the settings name none
/// (proposed in docs/parity.md, guest-network; next to the board's home
/// network 10.77.0.0/24).
pub const DEFAULT_ADDRESS: &str = "10.78.0.1/24";

/// The longest `address/prefix` text.
const ADDRESS_TEXT_MOST: usize = 18;

pub struct GuestNetwork;

/// What the owner wants. Stored as `guest-network.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Put the wall up.
    pub on: bool,
    /// The guest bridge; `None`: `br-guest`.
    pub bridge: Option<IfName>,
    /// The router's address on it, with the range; `None`: 10.78.0.1/24.
    pub address: Option<GuestAddress>,
}

impl Settings {
    pub fn bridge(&self) -> String {
        self.bridge.as_ref().map_or_else(|| DEFAULT_BRIDGE.to_string(), |b| b.to_string())
    }

    pub fn address(&self) -> GuestAddress {
        self.address.clone().unwrap_or_else(GuestAddress::default_one)
    }
}

/// The router's IPv4 address on the guest network with its range
/// (`10.78.0.1/24`): an address block read by the address plan's one
/// reader ([`Prefix`]), and then the guest network's own rules: IPv4, a
/// private address (RFC 1918), a range from /16 to /29, and neither the
/// range's first nor last address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct GuestAddress(Prefix);

impl GuestAddress {
    pub fn parse(text: &str) -> Result<GuestAddress, String> {
        let prefix = Prefix::parse(text)?;
        if prefix.is_ipv6() {
            return Err(format!("\"{prefix}\" is not an IPv4 address with its range, like 10.78.0.1/24."));
        }
        if !(16..=29).contains(&prefix.length()) {
            return Err(format!("{prefix}: the range must be from /16 (65534 guests) to /29 (6 guests)."));
        }
        if !address_plan::is_private_v4(prefix.address()) {
            return Err(format!("{prefix}: a guest network uses private addresses (10.x, 172.16-31.x or 192.168.x, RFC 1918)."));
        }
        if !prefix.is_usable_host() {
            return Err(format!("{prefix}: the router needs an address inside the range, not its first or last one."));
        }
        Ok(GuestAddress(prefix))
    }

    fn default_one() -> GuestAddress {
        // A constant, checked by a test (the_default_guest_address_is_valid).
        GuestAddress::parse(DEFAULT_ADDRESS).unwrap_or_else(|why| unreachable!("{why}"))
    }

    pub fn cidr(&self) -> Cidr {
        self.0.cidr()
    }

    /// The range as nftables reads it: `10.78.0.0/24`.
    pub fn network(&self) -> String {
        self.0.network().to_string()
    }
}

impl fmt::Display for GuestAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl TryFrom<String> for GuestAddress {
    type Error = String;
    fn try_from(text: String) -> Result<GuestAddress, String> {
        GuestAddress::parse(&text)
    }
}

impl From<GuestAddress> for String {
    fn from(address: GuestAddress) -> String {
        address.to_string()
    }
}

/// What the machine is doing, as this job sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The guest bridge exists, with these IPv4 addresses (with ranges).
    pub bridge_addresses: Option<Vec<Cidr>>,
    /// Access points that are ports of the guest bridge: the guest Wi-Fi.
    pub access_points: Vec<String>,
    /// NetworkManager's shared mode runs on the guest bridge (it hands out
    /// addresses and answers names there).
    pub pool: bool,
    /// The address blocks the router's other networks use (the address
    /// plan's claims, the guest bridge's own left out).
    pub claims: Vec<Claim>,
    /// The connections the roads to the internet leave by.
    pub uplinks_now: Vec<String>,
    /// The gatekeeper's table: `None` not loaded; `Some(true)` it names the
    /// guest bridge.
    pub gatekeeper_knows: Option<bool>,
    pub running: bool,
    /// The running firewall rules were read (they need root): without
    /// them, whether the wall runs is not known.
    pub ruleset_read: bool,
    pub drift: Option<String>,
    pub at_boot: bool,
    pub source: String,
    pub notes: Vec<String>,
}

impl Job for GuestNetwork {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        vec![
            Field::new(
                "on",
                "Guest wall on",
                "load table inet wick_guest",
                "On: guests on the guest network reach the internet and nothing else. It may go on before the guest network exists; then it is walled in from its first moment.",
                FieldKind::Toggle,
                if s.on { "on" } else { "off" },
            ),
            Field::new(
                "bridge",
                "Guest network connection",
                "guest bridge interface",
                "The name of the guest network's bridge (br-guest). The home network job makes it.",
                FieldKind::Text { max_len: crate::net::IFNAMSIZ_MOST },
                s.bridge(),
            ),
            Field::new(
                "address",
                "Guest addresses",
                "router's address on the guest subnet, CIDR",
                "The router's address on the guest network, with its range: 10.78.0.1/24 gives guests 10.78.0.2 to 10.78.0.254. It must not overlap any other network of the router.",
                FieldKind::Text { max_len: ADDRESS_TEXT_MOST },
                s.address().to_string(),
            ),
        ]
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(value) = changes.get("on") {
            s.on = value == "on";
        }
        if let Some(text) = changes.get("bridge").map(str::trim) {
            match IfName::parse(text) {
                Ok(name) => s.bridge = (name.as_str() != DEFAULT_BRIDGE).then_some(name),
                Err(why) => problems.push(Problem::about("bridge", why)),
            }
        }
        if let Some(text) = changes.get("address").map(str::trim) {
            match GuestAddress::parse(text) {
                Ok(address) => s.address = (address.to_string() != DEFAULT_ADDRESS).then_some(address),
                Err(why) => problems.push(Problem::about("address", why)),
            }
        }
        problems
    }

    fn check(&self, s: &Settings, seen: &Seen) -> Vec<Problem> {
        let mut problems = Vec::new();
        let bridge = s.bridge();
        let wanted = s.address().cidr();
        if seen.uplinks_now.contains(&bridge) {
            problems.push(Problem::about("bridge", format!("{bridge} is the uplink; the guest network needs a bridge of its own.")));
        }
        // The address plan's one overlap check (docs/standard.md N-04), with
        // the guest bridge's own block left out, then the reserved ranges.
        let claims: Vec<Claim> = seen.claims.iter().filter(|c| c.interface.as_deref() != Some(bridge.as_str())).cloned().collect();
        let mut clashes = address_plan::conflicts(&wanted, "the guest network", &claims);
        clashes.extend(address_plan::reserved(&wanted, "the guest network"));
        for clash in clashes {
            problems.push(Problem::about("address", format!("{clash} Choose a range no other network of the router uses.")));
        }
        if !s.on && seen.running && !seen.access_points.is_empty() {
            problems.push(Problem::about(
                "on",
                format!(
                    "The guest Wi-Fi ({}) is in {bridge}: without the wall, guests could reach the home. Switch the Guest Wi-Fi off on the Wireless network page first.",
                    seen.access_points.join(", ")
                ),
            ));
        }
        if let Some(now) = &seen.bridge_addresses {
            if !now.is_empty() && !now.contains(&wanted) {
                let shown: Vec<String> = now.iter().map(Cidr::to_string).collect();
                problems.push(Problem::about(
                    "address",
                    format!(
                        "{bridge} has {} now, but this page says {}. The wall checks guests' addresses against this range, so make them the same.",
                        shown.join(", "),
                        s.address()
                    ),
                ));
            }
        }
        problems
    }

    fn metrics(&self, settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(settings, seen)
    }
}

/// The numbers the guest network measures now: does its wall run (and is
/// that what the owner asked), is its bridge there with room for how many
/// guests, does it hand out addresses, and how many guest Wi-Fi networks
/// it has. Without the running firewall rules, the wall is not known.
fn metrics(s: &Settings, seen: &Seen) -> Vec<Metric> {
    let wall = if !seen.ruleset_read {
        Reading::Unknown("the running firewall rules could not be read (it needs root)".into())
    } else {
        let words = match (seen.running, s.on) {
            (true, _) => "up",
            (false, true) => "down, but it should be up",
            (false, false) => "off",
        };
        Reading::State { words: words.into(), good: Some(seen.running == s.on) }
    };
    let room = match seen.bridge_addresses.as_ref().and_then(|a| a.iter().find(|c| c.address.is_ipv4())) {
        Some(cidr) if cidr.prefix <= 30 => Reading::Count((1u64 << (32 - u32::from(cidr.prefix))).saturating_sub(2)),
        Some(_) => Reading::Count(0),
        None => Reading::State { words: format!("no {} with an address", s.bridge()), good: if s.on { Some(false) } else { None } },
    };
    let pool = Reading::State { words: if seen.pool { "yes" } else { "no" }.into(), good: s.on.then_some(seen.pool) };
    vec![
        Metric::new("guest_wall", "The wall", "nftables table inet wick_guest", wall),
        Metric::new("guest_room", "Room for guests", "usable IPv4 host addresses on the guest bridge", room),
        Metric::new("guest_pool", "Hands out addresses", "DHCP on the guest bridge", pool),
        Metric::new(
            "guest_wifi",
            "Guest Wi-Fi networks",
            "access points in the guest bridge",
            Reading::Count(u64::try_from(seen.access_points.len()).unwrap_or(u64::MAX)),
        ),
    ]
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let bridge = s.bridge();
    let mut status = vec![Node::heading("The guest network")];
    let (word, state) = match (s.on, seen.running) {
        (true, true) => ("the wall is up", Status::Ok),
        (true, false) => ("on in the settings, but the wall is not loaded", Status::Warning),
        (false, true) => ("off in the settings, but the wall is still loaded", Status::Warning),
        (false, false) => ("off: no guest network", Status::Neutral),
    };
    status.push(Node::row(vec![Node::badge(word, state), Node::muted("table inet wick_guest")]));
    status.push(Node::body(format!(
        "Guests on {bridge} ({}) may: get an address and look up names from the router, and reach the internet. Nothing else: not the home, not the router's own pages, not the networks around the router (the hotel's, other private addresses), and nobody outside can start a conversation with a guest.",
        s.address()
    )));
    let part = |done: bool, label: String, needs: &str| {
        if done {
            Node::row(vec![Node::badge("there", Status::Ok), Node::body(label)])
        } else {
            Node::row(vec![Node::badge(needs.to_string(), Status::Warning), Node::body(label)])
        }
    };
    let mut parts = vec![Node::heading("What a guest network takes")];
    parts.push(part(seen.running, "1. The wall: this page's table.".into(), "off"));
    let bridge_now = seen.bridge_addresses.as_ref().map(|list| list.iter().map(Cidr::to_string).collect::<Vec<_>>().join(", "));
    parts.push(part(
        seen.bridge_addresses.is_some(),
        match &bridge_now {
            Some(addresses) if !addresses.is_empty() => format!("2. The guest network {bridge}, with {addresses}."),
            Some(_) => format!("2. The guest network {bridge} exists, without an IPv4 address yet."),
            None => format!(
                "2. A second network called {bridge} with the address {}: make it on the Home network page. The wall is ready for it.",
                s.address()
            ),
        },
        "needs a second network",
    ));
    parts.push(part(
        seen.pool,
        format!("3. Addresses and names for guests on {bridge}: an address pool there (the Address pool page; NetworkManager's shared mode or wick's own dnsmasq)."),
        "needs an address pool",
    ));
    parts.push(part(
        !seen.access_points.is_empty(),
        if seen.access_points.is_empty() {
            format!("4. A guest Wi-Fi name on the radio, in {bridge}, with guests kept apart from each other: turn on the Guest Wi-Fi on the Wireless network page. It goes on the air only while this wall is up.")
        } else {
            format!("4. The guest Wi-Fi: {} in {bridge}.", seen.access_points.join(", "))
        },
        "needs a second Wi-Fi name",
    ));
    let gate = match seen.gatekeeper_knows {
        Some(true) => part(true, format!("5. The gatekeeper knows {bridge} as a guest connection."), ""),
        Some(false) => part(
            false,
            format!(
                "5. The gatekeeper is on but does not know {bridge}: it would turn guests away. Add {bridge} to its Guest connections."
            ),
            "needs gatekeeper",
        ),
        None => Node::row(vec![
            Node::badge("gatekeeper off", Status::Neutral),
            Node::body("5. The gatekeeper is off: this wall alone keeps guests in, which it does on its own."),
        ]),
    };
    parts.push(gate);
    parts.push(Node::row(vec![
        Node::link("Gatekeeper", Action::open("gatekeeper")),
        Node::link("Home network", Action::open("home-network")),
        Node::link("Wireless network", Action::open("wireless-network")),
    ]));
    if seen.uplinks_now.is_empty() {
        parts.push(Node::muted("No road to the internet was found, so guests would reach nothing beyond the router."));
    }
    if let Some(drift) = &seen.drift {
        parts.push(Node::row(vec![Node::badge("changed by hand", Status::Warning), Node::body(drift.clone())]));
    }
    if seen.running && !seen.at_boot {
        parts.push(Node::badge("not loaded at boot: see the Gatekeeper guide, \"At boot\"", Status::Warning));
    }
    parts.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        parts.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let later = vec![
        Node::heading("Not here"),
        Node::body(GUEST_NAMES),
        Node::body("A sign-in page for guests (captive portal): not planned now."),
        Node::body("A speed limit for guests: the traffic shaping job, later."),
    ];
    Node::column(vec![Node::card(status), Node::card(parts), Node::card(later)])
}

/// What guests can learn from the name server, said plainly (round-3
/// judging NW3-11). NetworkManager gives every shared network's dnsmasq the
/// same folder of settings, so the guest network's reads the home's local
/// names too; nothing in dnsmasq limits a name to one network.
pub const GUEST_NAMES: &str = "Home names kept from guests: not built. The guest network's name server reads the same folder as the home network's (NetworkManager gives every shared network's dnsmasq one folder), so a guest who asks for a home name such as printer.home.arpa gets its address. The wall still drops every connection from a guest to that address. Keeping the names themselves from guests needs a name server of the guest network's own.";

/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(GuestNetwork).way(nftables::Nftables).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert_eq!(on_board("guest_wall"), Some(Reading::State { words: "off".into(), good: Some(true) }));
        assert_eq!(on_board("guest_wifi"), Some(Reading::Count(0)));
    }

    #[test]
    fn a_wall_nobody_could_read_is_not_known() {
        let on = Settings { on: true, ..Settings::default() };
        let metrics = metrics(&on, &Seen::default());
        assert!(matches!(&metrics[0].reading, Reading::Unknown(why) if why.contains("root")));
        let read = Seen { ruleset_read: true, ..Seen::default() };
        assert_eq!(metrics_of(&on, &read), Reading::State { words: "down, but it should be up".into(), good: Some(false) });
    }

    fn metrics_of(s: &Settings, seen: &Seen) -> Reading {
        metrics(s, seen).remove(0).reading
    }

    fn net(text: &str) -> Cidr {
        Cidr::parse(text).unwrap_or_else(|| panic!("{text}"))
    }

    #[test]
    fn the_default_guest_address_is_valid() {
        assert_eq!(GuestAddress::parse(DEFAULT_ADDRESS).map(|a| a.network()), Ok("10.78.0.0/24".into()));
    }

    fn claim(range: &str, interface: &str) -> Claim {
        Claim { range: address_plan::network(net(range)), what: format!("the network on {interface}"), interface: Some(interface.into()) }
    }

    fn board() -> Seen {
        Seen {
            claims: vec![claim("10.77.0.1/24", "br-wick"), claim("192.168.10.212/22", "wlx020000000a90")],
            uplinks_now: vec!["wlx020000000a90".into()],
            ..Seen::default()
        }
    }

    fn with(address: &str) -> Settings {
        Settings { on: true, address: GuestAddress::parse(address).ok(), ..Settings::default() }
    }

    #[test]
    fn the_guest_address_is_private_and_inside_its_range() {
        assert!(GuestAddress::parse("10.78.0.1/24").is_ok());
        for bad in
            ["10.78.0.1", "10.78.0.0/24", "10.78.0.255/24", "8.8.8.1/24", "10.78.0.1/8", "10.78.0.1/30", "fd00::1/64", "10.78.0.1/24\n"]
        {
            assert!(GuestAddress::parse(bad).is_err(), "{bad:?}");
        }
        assert_eq!(GuestAddress::parse("10.78.0.1/24").map(|a| a.network()), Ok("10.78.0.0/24".into()));
    }

    #[test]
    fn a_guest_range_overlapping_another_network_is_a_problem() {
        assert!(GuestNetwork.check(&with("10.78.0.1/24"), &board()).is_empty());
        let problems = GuestNetwork.check(&with("10.77.0.129/25"), &board());
        assert!(problems
            .iter()
            .any(|p| p.says.contains("10.77.0.128/25 (the guest network) overlaps 10.77.0.0/24 used by the network on br-wick")));
        let problems = GuestNetwork.check(&with("192.168.9.1/24"), &board());
        assert!(problems.iter().any(|p| p.says.contains("on wlx020000000a90")), "the hotel's network too");
        let problems = GuestNetwork.check(&with("10.78.0.1/24"), &Seen { claims: vec![claim("10.78.0.1/24", "br-guest")], ..board() });
        assert!(problems.is_empty(), "the guest bridge's own block is not a clash: {problems:?}");
    }

    #[test]
    fn the_uplink_cannot_be_the_guest_bridge() {
        let s = Settings { bridge: IfName::parse("wlx020000000a90").ok(), ..with("10.78.0.1/24") };
        assert!(GuestNetwork.check(&s, &board())[0].says.contains("is the uplink"));
    }

    #[test]
    fn a_bridge_with_another_range_than_the_settings_is_a_problem() {
        let seen = Seen { bridge_addresses: Some(vec![net("10.79.0.1/24")]), ..board() };
        assert!(GuestNetwork.check(&with("10.78.0.1/24"), &seen)[0].says.contains("br-guest has 10.79.0.1/24 now"));
    }

    #[test]
    fn the_page_says_which_parts_need_other_jobs() {
        let text = page(&with("10.78.0.1/24"), &board()).labels().join("\n");
        assert!(text.contains("needs a second network") && text.contains("needs a second Wi-Fi name"));
        assert!(text.contains("this wall alone keeps guests in"));
    }

    /// NW3-11: the page says plainly that guests can look up home names.
    #[test]
    fn the_page_says_guests_can_look_up_home_names_but_never_reach_them() {
        let text = page(&with("10.78.0.1/24"), &board()).labels().join("\n");
        assert!(text.contains("Home names kept from guests: not built") && text.contains("drops every connection"), "{text}");
    }

    #[test]
    fn the_wall_stays_while_a_guest_wifi_is_in_the_bridge() {
        let seen = Seen { running: true, access_points: vec!["wlp3s0-guest".into()], ..board() };
        let off = Settings { on: false, ..with("10.78.0.1/24") };
        assert!(GuestNetwork.check(&off, &seen).iter().any(|p| p.says.contains("Switch the Guest Wi-Fi off")));
        let no_wifi = Seen { running: true, ..board() };
        assert!(GuestNetwork.check(&off, &no_wifi).is_empty(), "without a guest Wi-Fi the wall may go");
    }

    #[test]
    fn the_page_names_where_each_missing_part_is_made() {
        let text = page(&with("10.78.0.1/24"), &board()).labels().join("\n");
        assert!(text.contains("make it on the Home network page"));
        assert!(text.contains("needs an address pool") && text.contains("the Address pool page"));
        assert!(text.contains("turn on the Guest Wi-Fi on the Wireless network page"));
        let wifi = Seen { access_points: vec!["wlp3s0-guest".into()], pool: true, ..board() };
        assert!(page(&with("10.78.0.1/24"), &wifi).labels().join("\n").contains("4. The guest Wi-Fi: wlp3s0-guest in br-guest."));
    }

    #[test]
    fn default_bridge_and_address_are_not_stored() {
        let mut s = Settings::default();
        let changes = wick_core::Changes::check(
            &[("bridge".to_string(), "br-guest".to_string()), ("address".to_string(), "10.78.0.1/24".to_string())],
            &GuestNetwork.fields(&Settings::default()),
        )
        .unwrap_or_default();
        assert!(GuestNetwork.take(&mut s, &changes).is_empty());
        assert_eq!(s, Settings::default());
    }
}
