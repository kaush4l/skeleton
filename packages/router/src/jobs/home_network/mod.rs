//! The home network job: the private streets every home device lives on.
//!
//! In plain words: the router joins its cable ports and its home Wi-Fi into
//! one neighbourhood, so a laptop on Wi-Fi and a printer on a cable can talk
//! as if they shared one switch. The router has its own house number on that
//! street (10.77.0.1 on the board), and the street's size says how many
//! houses fit (a /24 holds 254: the router and 253 more). Every device gets its number from the
//! router (the address pool page), so changing the router's number moves
//! the whole street: everyone drops and must ask again.
//!
//! A home can have more than one street. The guest network is a second
//! one (`br-guest`, 10.78.0.1/24), so visitors never share the family's
//! street; cameras or smart plugs can have a third. Each other street has
//! its own name, its own bridge (`br-<name>`), its own addresses and its
//! own address pool. A street can also reach a switch down a cable as a
//! **VLAN**: the router and the switch put a small tag with a number on
//! every frame of that street, so one cable carries several streets apart.
//!
//! **Wired out**: the board's cable ports (`end0`, and a USB one such as
//! `enx…`) can join the main home network as plain ports: a computer, a
//! switch, or a Wi-Fi access point (a mesh) plugged in there gets a home
//! address and the blocklist's names over a cable, with no Wi-Fi hop on
//! the board. Each is a NetworkManager Ethernet profile `wick-wired-<port>`
//! in `br-wick` (setting `wired_ports`).
//!
//! This file is the **job**: settings (the main network's address and
//! spanning tree; the other networks; the VLAN ports; the wired-out ports), the form, the checks
//! and the page. Two ways do it, over the same NetworkManager profiles
//! (`wick-lan` with bridge `br-wick`, `wick-net-<name>` with `br-<name>` for
//! each other network, VLAN profiles `wick-vlan-<id>`):
//!
//! - [`nm_bridge`]: the main network in NetworkManager's shared mode, which
//!   lends its addresses, answers names, shares the uplink and turns away
//!   every new connection into the bridge (the board's way);
//! - [`routed`]: the main network as a plain routed bridge
//!   (`ipv4.method manual`), once the address pool lends with dnsmasq of
//!   its own and address sharing runs on wick's own table: the way out of
//!   shared mode, so doors, the DMZ, one-to-one addresses and tunnels to
//!   home devices work (round-3 judging, NW3-01).
//!
//! Leaving shared mode is three handovers, each its own job's plan, each
//! checked by machine facts (jobs never read each other's settings): the
//! address pool to dnsmasq of its own, address sharing to wick's table,
//! then this job to the routed way, which is refused until the other two
//! run. The page leads through them in order ([`leaving_card`]).
//!
//! Expert terms: the LAN, Linux bridges (IEEE 802.1D/802.1Q learning
//! bridges) with the router's address on each bridge device, private IPv4
//! subnets (RFC 1918), spanning tree (STP), 802.1Q VLAN interfaces (VID 1 to
//! 4094; IEEE 802.1Q, VID 0 and 4095 are reserved) as bridge ports. The
//! address plan's overlap check (`crate::address_plan`, docs/standard.md
//! N-04) runs first: no home network may share a single address with
//! another, the uplink, Docker's bridges, Tailscale (`100.64.0.0/10`) or a
//! tunnel. **Bonding** (802.3ad link aggregation) is not planned: see the
//! page's "Not here" card and the guide.
//!
//! What is read: the profiles' fields, the profile list, `ip -j addr` (the
//! bridges, their ports, every other network), the IPv4 routes (which one
//! is the uplink), `iw dev` and NetworkManager's device list (what each
//! port is, which cable ports exist), the address pool's fixed-address
//! files (so a new address does not strand the fixed addresses) and whether
//! the address pool's own dnsmasq runs on a bridge. What Apply does is the
//! way's: change, add or remove profiles, bring them up again, restart the
//! access points (and the pool's own dnsmasq) on a rebuilt bridge; undo puts
//! back what was read. Always high impact.

pub mod nm_bridge;
pub mod routed;

use std::fmt;
use std::net::{IpAddr, Ipv4Addr};

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::address_plan::{self, Claim, Prefix};
use crate::net::{Cidr, IfName};
use crate::networks;
use crate::programs::nmcli;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "home-network",
    title: "Home network",
    expert: "LAN: Linux bridges with the router's address, private IPv4 subnets (RFC 1918), spanning tree, 802.1Q VLANs",
    summary: "The private networks behind the router; every home device is on one of them.",
    parameters: &[WIDEST_HOME, MOST_NETWORKS, MOST_VLANS],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/home-network.md") } else { "" },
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

pub const MOST_NETWORKS: Parameter = Parameter {
    key: "most_other_networks",
    label: "Most other networks",
    help: "How many networks this page makes besides the main one. Each is a bridge with its own address pool and name server, which costs memory on a small router.",
    unit: "networks",
    default: 8,
    min: 1,
    max: 32,
};

pub const MOST_VLANS: Parameter = Parameter {
    key: "most_vlans",
    label: "Most VLAN ports",
    help: "How many VLAN ports (a VLAN id on a cable port) the list may hold.",
    unit: "VLAN ports",
    default: 16,
    min: 1,
    max: 64,
};

/// The narrowest home network: a /30 holds the router and one device; the
/// address pool needs at least that.
pub const NARROWEST_HOME: u8 = 30;

/// The word a VLAN line uses for the main home network.
pub const MAIN: &str = "home";

/// The longest network name: `br-` and the name must fit an interface
/// name's 15 bytes (IFNAMSIZ less its NUL).
pub const NETWORK_NAME_MOST: usize = crate::net::IFNAMSIZ_MOST - nmcli::NETWORK_BRIDGE_PREFIX.len();

/// The VLAN ids 802.1Q leaves for networks: 0 marks a frame that carries
/// only a priority and 4095 (0xFFF) is reserved (IEEE 802.1Q, the VID
/// table "Reserved VID values").
pub const VLAN_IDS: std::ops::RangeInclusive<u16> = 1..=4094;

/// The longest `address/prefix` text.
const ADDRESS_TEXT_MOST: usize = 18;

/// The most characters of a refused value a problem sentence echoes back
/// (`wick_core::plan::shown` drops control characters too).
const ECHO_MOST: usize = 40;

pub struct HomeNetwork;

/// A short name for another home network: `guest`, `cameras`. Its bridge
/// is `br-<name>`, its NetworkManager profile `wick-net-<name>`. Lower-case
/// letters, digits and `-`, starting with a letter, at most
/// [`NETWORK_NAME_MOST`] long; `home` is the main network's word and is
/// refused. A checked type: a hand-edited file with a bad one does not load.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HomeNetworkName(String);

impl HomeNetworkName {
    pub fn parse(text: &str) -> Result<HomeNetworkName, String> {
        let shown = wick_core::plan::shown(text, ECHO_MOST);
        let fits = (1..=NETWORK_NAME_MOST).contains(&text.len())
            && text.starts_with(|c: char| c.is_ascii_lowercase())
            && !text.ends_with('-')
            && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !fits {
            return Err(format!(
                "\"{shown}\" is not a network name: 1 to {NETWORK_NAME_MOST} lower-case letters, digits or -, starting with a letter (like guest or cameras)."
            ));
        }
        if text == MAIN {
            return Err(format!("\"{MAIN}\" is the main home network's word; give this network another name."));
        }
        Ok(HomeNetworkName(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// `br-<name>`
    pub fn bridge(&self) -> String {
        nmcli::network_bridge(&self.0)
    }

    /// `wick-net-<name>`
    pub fn profile(&self) -> String {
        nmcli::network_profile(&self.0)
    }
}

impl fmt::Display for HomeNetworkName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Another home network: its name and the router's address on it, with its
/// size. As the owner writes it, and as the settings file keeps it (one
/// spelling, read back through the same checks): `guest 10.78.0.1/24`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Network {
    pub name: HomeNetworkName,
    pub address: Prefix,
}

impl Network {
    pub fn line(&self) -> String {
        format!("{} {}", self.name, self.address)
    }
}

impl TryFrom<String> for Network {
    type Error = String;
    fn try_from(line: String) -> Result<Network, String> {
        parse_network(&line)
    }
}

impl From<Network> for String {
    fn from(network: Network) -> String {
        network.line()
    }
}

/// Which network a VLAN port joins: the main one (`home`) or another one by
/// name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Joins {
    Main,
    Other(HomeNetworkName),
}

impl Joins {
    pub fn parse(text: &str) -> Result<Joins, String> {
        if text == MAIN {
            Ok(Joins::Main)
        } else {
            HomeNetworkName::parse(text).map(Joins::Other)
        }
    }
}

impl fmt::Display for Joins {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Joins::Main => f.write_str(MAIN),
            Joins::Other(name) => write!(f, "{name}"),
        }
    }
}

/// An 802.1Q VLAN id, 1 to 4094 ([`VLAN_IDS`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct VlanId(u16);

impl VlanId {
    pub fn parse(text: &str) -> Result<VlanId, String> {
        let shown = wick_core::plan::shown(text, ECHO_MOST);
        let number = (!text.starts_with('0') && text.chars().all(|c| c.is_ascii_digit())).then(|| text.parse::<u16>().ok()).flatten();
        number.and_then(|n| VlanId::try_from(n).ok()).ok_or_else(|| format!("\"{shown}\" is not a VLAN id: a number from 1 to 4094."))
    }

    pub fn get(self) -> u16 {
        self.0
    }
}

impl TryFrom<u16> for VlanId {
    type Error = String;
    fn try_from(id: u16) -> Result<VlanId, String> {
        if VLAN_IDS.contains(&id) {
            Ok(VlanId(id))
        } else {
            Err(format!("{id} is not a VLAN id: 1 to 4094 (802.1Q reserves 0 and 4095)."))
        }
    }
}

impl fmt::Display for VlanId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A VLAN port: frames tagged `id` on the cable `port` join a network. As
/// the owner writes it, and as the settings file keeps it: `20 end0 cameras`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Vlan {
    pub id: VlanId,
    pub port: IfName,
    pub joins: Joins,
}

impl Vlan {
    pub fn line(&self) -> String {
        format!("{} {} {}", self.id, self.port, self.joins)
    }
}

impl TryFrom<String> for Vlan {
    type Error = String;
    fn try_from(line: String) -> Result<Vlan, String> {
        parse_vlan(&line)
    }
}

impl From<Vlan> for String {
    fn from(vlan: Vlan) -> String {
        vlan.line()
    }
}

/// What the owner wants. Stored as `home-network.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The router's own address on the main network, with the network's
    /// size: `10.77.0.1/24`.
    pub address: Option<Prefix>,
    /// Spanning tree on the main network: switch off one path when cables
    /// make a loop. Costs about 30 s at every link-up while it listens
    /// (2 x 15 s forward delay).
    pub spanning_tree: bool,
    /// The other home networks (guest, cameras...).
    #[serde(default)]
    pub networks: Vec<Network>,
    /// The VLAN ports.
    #[serde(default)]
    pub vlans: Vec<Vlan>,
    /// Wired out: cable ports joined to the main home network as plain
    /// ports (`end0`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wired_ports: Vec<IfName>,
    #[serde(default)]
    pub tuning: Tuning,
}

impl Settings {
    /// The bridge a VLAN line joins, given the main network's bridge.
    fn bridge_of(joins: &Joins, main: &str) -> String {
        match joins {
            Joins::Main => main.to_string(),
            Joins::Other(name) => name.bridge(),
        }
    }
}

/// One port of a bridge.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Member {
    pub interface: String,
    /// "Wi-Fi access point", "cable port", or what NetworkManager calls it.
    pub kind: String,
    /// The kernel's state: "UP", "DOWN"...
    pub state: String,
}

/// Another home network, as it runs now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NetworkSeen {
    /// Its name, from its profile (`wick-net-<name>`).
    pub name: String,
    pub profile: String,
    pub bridge: String,
    pub address: Option<Prefix>,
    /// How NetworkManager runs it: "shared" hands out addresses and names.
    pub method: Option<String>,
    pub active: bool,
    pub members: Vec<Member>,
    /// Wi-Fi access points in its bridge (a guest Wi-Fi name).
    pub access_points: Vec<String>,
}

/// A VLAN port, as it runs now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VlanSeen {
    pub id: u16,
    pub profile: String,
    /// The cable port it rides on (`vlan.parent`).
    pub port: String,
    /// The bridge it is a port of (`connection.master`).
    pub bridge: String,
    pub active: bool,
}

/// A wired-out port, as it runs now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WiredSeen {
    /// The cable port (`connection.interface-name`).
    pub port: String,
    pub profile: String,
    /// The bridge it is a port of (`connection.master`).
    pub bridge: String,
    pub active: bool,
}

/// A cable (Ethernet) port of the router.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CablePort {
    pub interface: String,
    /// NetworkManager's word: `connected`, `unavailable` (no cable)...
    pub state: String,
    /// The bridge it is a plain port of, if any.
    pub bridge: Option<String>,
}

/// What the home networks are doing now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The main bridge (`br-wick`) and its profile (`wick-lan`).
    pub bridge: Option<String>,
    pub profile: Option<String>,
    /// The router's address on it, with the size.
    pub address: Option<Prefix>,
    /// How NetworkManager runs it: "shared" hands out addresses and names.
    pub method: Option<String>,
    pub spanning_tree: Option<bool>,
    pub members: Vec<Member>,
    /// The other home networks wick made.
    pub networks: Vec<NetworkSeen>,
    /// The VLAN ports wick made.
    pub vlans: Vec<VlanSeen>,
    /// The wired-out ports wick made.
    pub wired: Vec<WiredSeen>,
    /// The router's cable ports.
    pub cable_ports: Vec<CablePort>,
    /// The interface the road to the internet leaves by.
    pub uplink: Option<String>,
    /// Every interface an uplink rides on: those a road to the internet
    /// leaves by in any routing table, and the ports under a PPPoE login or
    /// a provider's VLAN. No home VLAN may ride on one.
    pub uplink_ports: Vec<String>,
    /// The address pool's own dnsmasq lends on the main bridge (a machine
    /// fact: its unit runs there).
    pub own_pool_runs: Option<bool>,
    /// That pool lends addresses only and answers no names (its
    /// configuration from the time NetworkManager answered them); read by
    /// the routed way only, `None` otherwise (UI-31).
    pub pool_lends_only: Option<bool>,
    /// A table other than NetworkManager's shares the main network's
    /// addresses (wick's own, from address sharing); `None` when the
    /// running rules could not be read.
    pub shared_elsewhere: Option<bool>,
    /// Every interface's name (to tell a bridge that exists already).
    pub interfaces: Vec<String>,
    /// Every other address block on the machine.
    pub claims: Vec<Claim>,
    /// Fixed addresses the address pool gives out now (its files).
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
        let lines = |list: Vec<String>| list.join("\n");
        let most = |p: &Parameter| usize::try_from(s.tuning.get(p)).unwrap_or(0);
        let mut fields = vec![
            Field::new(
                "address",
                "Router address and network size",
                "LAN IPv4 address with prefix length (RFC 1918 subnet)",
                "The router's own address at home with the size of the home network, like 10.77.0.1/24 (room for 253 devices besides the router). Changing it drops every device.",
                FieldKind::Text { max_len: ADDRESS_TEXT_MOST },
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
            Field::new(
                "networks",
                "Other networks",
                "more LAN bridges, one subnet and DHCP server each (NetworkManager shared mode)",
                "One network per line: a short name and the router's address on it with its size, like guest 10.78.0.1/24. Each gets its own bridge (br-guest), its own addresses and its own address pool. The guest network is the one called guest.",
                FieldKind::Lines { example: "guest 10.78.0.1/24".into(), max_lines: most(&MOST_NETWORKS) },
                lines(s.networks.iter().map(Network::line).collect()),
            )
            .rows(&["name", "router address and size"]),
            Field::new(
                "vlans",
                "VLAN ports",
                "802.1Q VLAN interfaces on a cable port, each a port of a network's bridge",
                "One per line: the VLAN number, the cable port, and the network it joins (home, or another network's name), like 20 end0 cameras. A switch that understands VLANs must tag the same number.",
                FieldKind::Lines { example: "20 end0 cameras".into(), max_lines: most(&MOST_VLANS) },
                lines(s.vlans.iter().map(Vlan::line).collect()),
            )
            .rows(&["VLAN number", "cable port", "network"]),
            Field::new(
                "wired_ports",
                WIRED_LABEL,
                "plain Ethernet ports of the main LAN bridge (NetworkManager bridge-slave profiles, DHCP and DNS from the home network)",
                "One cable port per line, like end0. Whatever is plugged in there joins the home network: it gets a home address and the blocklist's names over a cable, with no Wi-Fi hop on the router. Best for the main computer, or for a Wi-Fi access point or mesh (set it to access point or bridge mode, not router mode).",
                FieldKind::Lines { example: "end0".into(), max_lines: 4 },
                lines(s.wired_ports.iter().map(|p| p.as_str().to_string()).collect()),
            )
            .rows(&["cable port"]),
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
        match changes.lines("networks", parse_network) {
            Some(Ok(list)) => s.networks = list,
            Some(Err(bad)) => problems.extend(bad),
            None => {}
        }
        match changes.lines("vlans", parse_vlan) {
            Some(Ok(list)) => s.vlans = list,
            Some(Err(bad)) => problems.extend(bad),
            None => {}
        }
        match changes.lines("wired_ports", |line| IfName::parse(line.trim())) {
            Some(Ok(list)) => s.wired_ports = list,
            Some(Err(bad)) => problems.extend(bad),
            None => {}
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        check(settings, seen)
    }

    /// Out of shared mode, names on the bridge wait for the address pool
    /// to be planned again: its dnsmasq still lends only (UI-31).
    fn next_step(&self, _settings: &Settings, seen: &Seen) -> Option<String> {
        let bridge = seen.bridge.as_deref().unwrap_or("the home bridge");
        (seen.pool_lends_only == Some(true)).then(|| {
            format!("plan the Address pool once more (open it, then Check and show the plan, Apply and Keep): until then its dnsmasq lends addresses on {bridge} but answers no names, so names there stop.")
        })
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(seen)
    }
}

/// The numbers the home networks measure now: the networks and how many
/// are up, the ports in the main bridge and how many are up, the cables
/// plugged in, the VLANs, and how many devices the main network has room
/// for. With no interface read at all, the counts are not known.
fn metrics(seen: &Seen) -> Vec<Metric> {
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    // The machine always has interfaces (lo at least): none means the
    // interface list could not be read, so no count here means anything.
    let read = !seen.interfaces.is_empty();
    let known = |n: usize| if read { count(n) } else { Reading::Unknown("the router's interfaces could not be read".into()) };
    let up = |members: &[Member]| members.iter().filter(|m| m.state == "UP").count();
    let networks = usize::from(seen.bridge.is_some()) + seen.networks.len();
    let networks_up = usize::from(seen.bridge.is_some()) + seen.networks.iter().filter(|n| n.active).count();
    let room = match seen.address {
        Some(address) if address.length() <= 30 => Reading::Count((1u64 << (32 - u32::from(address.length()))).saturating_sub(2)),
        Some(_) => Reading::Count(0),
        None if read => Reading::Unknown("the main bridge has no address the router could read".into()),
        None => Reading::Unknown("the router's interfaces could not be read".into()),
    };
    vec![
        Metric::new("home_networks", "Home networks", "LAN bridges (the main one and wick's others)", known(networks)),
        Metric::new("home_networks_up", "Home networks up", "active bridge profiles", known(networks_up)),
        Metric::new("bridge_ports", "Ports in the home network", "bridge ports (main bridge)", known(seen.members.len())),
        Metric::new("bridge_ports_up", "Ports up", "bridge ports in state UP", known(up(&seen.members))),
        Metric::new(
            "cables_plugged_in",
            "Cables plugged in",
            "Ethernet ports with carrier (connected)",
            known(seen.cable_ports.iter().filter(|p| p.state == "connected").count()),
        ),
        Metric::new("home_vlans", "Home VLANs", "802.1Q VLAN ports", known(seen.vlans.len())),
        Metric::new("home_room", "Room for devices", "usable IPv4 host addresses on the main network", room),
    ]
}

/// `guest 10.78.0.1/24`: a name and an address with its size.
fn parse_network(line: &str) -> Result<Network, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [name, address] = words.as_slice() else {
        return Err("write a name and the router's address with its size, like guest 10.78.0.1/24.".into());
    };
    Ok(Network { name: HomeNetworkName::parse(name)?, address: Prefix::parse(address)? })
}

/// `20 end0 cameras`: a VLAN id, a cable port and a network.
fn parse_vlan(line: &str) -> Result<Vlan, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [id, port, joins] = words.as_slice() else {
        return Err("write the VLAN number, the cable port and the network, like 20 end0 cameras.".into());
    };
    Ok(Vlan { id: VlanId::parse(id)?, port: IfName::parse(port)?, joins: Joins::parse(joins)? })
}

/// Rules for every way: each network a private IPv4 address that one
/// machine may have, a sensible size, no overlap with any other network,
/// room for the address pool's fixed addresses; names and VLANs that can
/// be made, on cable ports that exist.
fn check(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let Some(main) = s.address else {
        return vec![Problem::about("address", "The home network needs the router's address with its size, like 10.77.0.1/24.")];
    };
    let mut problems = check_main(s, main, seen);
    problems.extend(check_networks(s, main, seen));
    problems.extend(check_vlans(s, seen));
    problems.extend(check_wired(s, seen));
    problems.extend(stranded(s, main, seen));
    problems
}

/// The address rules every home network keeps, said about `field`.
fn address_problems(field: &str, address: Prefix, widest: i64) -> Vec<Problem> {
    let problem = |says: String| Problem::about(field, says);
    let IpAddr::V4(own) = address.address() else {
        return vec![problem(format!(
            "{address}: a home network's router address must be IPv4 here; IPv6 at home is the next-generation addresses page."
        ))];
    };
    let mut problems = Vec::new();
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
    problems
}

/// The claims on the machine that are not one of the home networks (main,
/// the other networks seen now, and the ones the settings want): those are
/// checked against each other from the settings instead, so a network that
/// moves is not refused for the address it is leaving.
fn foreign_claims(s: &Settings, seen: &Seen) -> Vec<Claim> {
    let mut ours: Vec<String> = seen.bridge.iter().cloned().collect();
    ours.extend(seen.networks.iter().map(|n| n.bridge.clone()));
    ours.extend(s.networks.iter().map(|n| n.name.bridge()));
    seen.claims.iter().filter(|c| c.interface.as_ref().is_none_or(|i| !ours.contains(i))).cloned().collect()
}

/// Overlaps of one wanted block with the machine's other blocks, as problems.
fn overlap_problems(field: &str, wanted: &Cidr, what: &str, claims: &[Claim]) -> Vec<Problem> {
    let clashes = address_plan::reserved(wanted, what).into_iter().chain(address_plan::conflicts(wanted, what, claims));
    clashes.map(|clash| Problem::about(field, format!("{clash} Two networks cannot share addresses; choose another range."))).collect()
}

fn check_main(s: &Settings, main: Prefix, seen: &Seen) -> Vec<Problem> {
    let mut problems = address_problems("address", main, s.tuning.get(&WIDEST_HOME));
    problems.extend(overlap_problems("address", &main.cidr(), "the home network", &foreign_claims(s, seen)));
    problems
}

fn check_networks(s: &Settings, main: Prefix, seen: &Seen) -> Vec<Problem> {
    let problem = |says: String| Problem::about("networks", says);
    let mut problems = Vec::new();
    let most = s.tuning.get(&MOST_NETWORKS);
    if i64::try_from(s.networks.len()).unwrap_or(i64::MAX) > most {
        problems.push(problem(format!("At most {most} other networks (the parameter Most other networks).")));
    }
    let foreign = foreign_claims(s, seen);
    let wick_bridges: Vec<&str> = seen.networks.iter().map(|n| n.bridge.as_str()).collect();
    for (index, network) in s.networks.iter().enumerate() {
        let bridge = network.name.bridge();
        let what = format!("the network {}", network.name);
        for mut p in address_problems("networks", network.address, s.tuning.get(&WIDEST_HOME)) {
            p.says = format!("{}: {}", network.name, p.says);
            problems.push(p);
        }
        problems.extend(overlap_problems("networks", &network.address.cidr(), &what, &foreign));
        if address_plan::overlaps(&network.address.cidr(), &main.cidr()) {
            problems.push(problem(format!(
                "{} ({}) overlaps the main home network {}.",
                network.name,
                network.address.network(),
                main.network()
            )));
        }
        for earlier in &s.networks[..index] {
            if earlier.name == network.name {
                problems.push(problem(format!("The name {} is listed twice.", network.name)));
            } else if address_plan::overlaps(&network.address.cidr(), &earlier.address.cidr()) {
                problems.push(problem(format!("{} and {} overlap; each network needs its own range.", network.name, earlier.name)));
            }
        }
        if seen.interfaces.contains(&bridge) && !wick_bridges.contains(&bridge.as_str()) {
            problems.push(problem(format!(
                "{bridge} already exists on the router and is not one of this page's networks; choose another name."
            )));
        }
        if seen.uplink.as_deref() == Some(bridge.as_str()) {
            problems.push(problem(format!("{bridge} is the uplink; choose another name.")));
        }
    }
    for gone in seen.networks.iter().filter(|n| !s.networks.iter().any(|w| w.name.as_str() == n.name)) {
        if !gone.access_points.is_empty() {
            problems.push(problem(format!(
                "The Wi-Fi name on {} is in {}; take it off on the Wireless network page before removing the network {}.",
                gone.access_points.join(", "),
                gone.bridge,
                gone.name
            )));
        }
    }
    problems
}

fn check_vlans(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let problem = |says: String| Problem::about("vlans", says);
    let mut problems = Vec::new();
    let most = s.tuning.get(&MOST_VLANS);
    if i64::try_from(s.vlans.len()).unwrap_or(i64::MAX) > most {
        problems.push(problem(format!("At most {most} VLAN ports (the parameter Most VLAN ports).")));
    }
    let main_bridge = seen.bridge.clone().unwrap_or_else(|| networks::MAIN.bridge.to_string());
    for (index, vlan) in s.vlans.iter().enumerate() {
        if s.vlans[..index].iter().any(|v| v.id == vlan.id) {
            problems.push(problem(format!(
                "VLAN {} is listed twice; one VLAN number is one network (its interface is vlan{}).",
                vlan.id, vlan.id
            )));
        }
        if let Joins::Other(name) = &vlan.joins {
            if !s.networks.iter().any(|n| &n.name == name) {
                problems.push(problem(format!("VLAN {} joins {name}, which is not in Other networks; add the network first.", vlan.id)));
            }
        }
        problems.extend(port_problems(vlan, seen, &main_bridge));
    }
    problems
}

/// The plain words for wired out, on the form and the page.
pub const WIRED_LABEL: &str = "Wired out: plug a computer or a Wi-Fi access point in here";

/// Wired-out ports: cable ports of this router, not the uplink, each once,
/// with no VLAN of this page on them and in no other bridge.
fn check_wired(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let problem = |says: String| Problem::about("wired_ports", says);
    let mut problems = Vec::new();
    let main_bridge = seen.bridge.clone().unwrap_or_else(|| networks::MAIN.bridge.to_string());
    for (index, port) in s.wired_ports.iter().enumerate() {
        let port = port.as_str();
        if s.wired_ports[..index].iter().any(|p| p.as_str() == port) {
            problems.push(problem(format!("{port} is listed twice.")));
            continue;
        }
        if seen.uplink.as_deref() == Some(port) || seen.uplink_ports.iter().any(|u| u == port) {
            problems.push(problem(format!("{port} carries the uplink (the road to the internet leaves by it): joining it to the home network would put the home on the provider's wire. Choose another cable port.")));
            continue;
        }
        let Some(cable) = seen.cable_ports.iter().find(|c| c.interface == port) else {
            let ports: Vec<&str> = seen.cable_ports.iter().map(|c| c.interface.as_str()).collect();
            let known = if ports.is_empty() { "none could be read".to_string() } else { ports.join(", ") };
            problems.push(problem(format!("{port} is not a cable port of this router (cable ports: {known}).")));
            continue;
        };
        if s.vlans.iter().any(|v| v.port.as_str() == port) {
            problems.push(problem(format!("{port} carries a VLAN port of this page; a plain port of the bridge takes all its frames first, so the VLAN would see none. Use the other cable port, or remove the VLAN.")));
        }
        let ours = seen.wired.iter().any(|w| w.port == port);
        if let Some(bridge) = cable.bridge.as_deref().filter(|b| *b != main_bridge && !ours) {
            problems.push(problem(format!("{port} is already a port of {bridge}; take it out there first.")));
        }
    }
    problems
}

/// Can VLAN `vlan` ride on its port? Only a cable port of this router that
/// is not the uplink and not already a plain port of a bridge (a bridge
/// takes every frame of its ports first, so the VLAN would see none).
fn port_problems(vlan: &Vlan, seen: &Seen, main_bridge: &str) -> Vec<Problem> {
    let port = vlan.port.as_str();
    let says = |text: String| vec![Problem::about("vlans", text)];
    if seen.uplink.as_deref() == Some(port) || seen.uplink_ports.iter().any(|u| u == port) {
        return says(format!("{port} carries an uplink (a road to the internet leaves by it, or a login or the provider's VLAN rides on it): home frames would leave tagged on the provider's wire. A VLAN from the internet provider belongs on the Uplink page, not in a home network."));
    }
    let Some(cable) = seen.cable_ports.iter().find(|c| c.interface == port) else {
        let ports: Vec<&str> = seen.cable_ports.iter().map(|c| c.interface.as_str()).collect();
        let known = if ports.is_empty() { "none could be read".to_string() } else { ports.join(", ") };
        return says(format!("VLAN {}: {port} is not a cable port of this router (cable ports: {known}).", vlan.id));
    };
    match &cable.bridge {
        Some(bridge) => says(format!(
            "{port} is a plain port of {bridge}, which takes all its frames first; a VLAN on it would see none. Use a cable port that is in no bridge (main bridge: {main_bridge})."
        )),
        None => Vec::new(),
    }
}

/// A fixed address the address pool gives must stay inside one of the
/// networks after the change, or it stops working.
fn stranded(s: &Settings, main: Prefix, seen: &Seen) -> Vec<Problem> {
    let mut networks = vec![main.network()];
    networks.extend(s.networks.iter().map(|n| n.address.network()));
    let lost: Vec<String> =
        seen.fixed_addresses.iter().filter(|f| !networks.iter().any(|n| n.contains(IpAddr::V4(**f)))).map(Ipv4Addr::to_string).collect();
    if lost.is_empty() {
        return Vec::new();
    }
    let list: Vec<String> = networks.iter().map(Cidr::to_string).collect();
    vec![Problem::about(
        "address",
        format!(
            "The address pool gives fixed addresses outside {}: {}. Change or remove them on the address pool page first, or they stop working.",
            list.join(" and "),
            lost.join(", ")
        ),
    )]
}

/// How many devices fit: every address but the network's, the broadcast and
/// the router's own.
fn room(address: &Prefix) -> u64 {
    let host_bits = 32 - u32::from(address.length());
    (1u64 << host_bits).saturating_sub(3)
}

fn table_of(rows: Vec<(&str, &str, String)>) -> Node<Action> {
    let rows = rows.into_iter().map(|(plain, expert, value)| vec![Node::body(plain), Node::muted(expert), Node::body(value)]).collect();
    let columns = vec![ColumnName::new("what", "setting"), ColumnName::term(), ColumnName::new("now", "value")];
    Node::Table { columns, rows }
}

fn method_words(method: Option<&str>) -> String {
    match method {
        Some("shared") => "shared: NetworkManager hands out addresses and names, and shares the uplink".to_string(),
        Some("manual") => "routed: a plain bridge with its address; the address pool and address sharing are wick's".to_string(),
        Some(other) => other.to_string(),
        None => "unknown".to_string(),
    }
}

fn now_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let unknown = || "unknown".to_string();
    let address = seen.address.or(s.address);
    let rows = vec![
        ("Bridge", "LAN bridge device", seen.bridge.clone().unwrap_or_else(unknown)),
        ("Profile", "NetworkManager connection", seen.profile.clone().unwrap_or_else(unknown)),
        ("Router's address", "LAN IPv4 address", seen.address.map(|a| a.address().to_string()).unwrap_or_else(unknown)),
        ("Network", "subnet", address.map(|a| a.network().to_string()).unwrap_or_else(unknown)),
        ("Room for", "usable host addresses", address.map(|a| format!("{} devices", room(&a))).unwrap_or_else(unknown)),
        ("Run as", "IPv4 method", method_words(seen.method.as_deref())),
        (
            "Cable loop protection",
            "spanning tree (STP)",
            seen.spanning_tree.map_or_else(unknown, |on| if on { "on".into() } else { "off".into() }),
        ),
        ("Other networks", "more bridges", seen.networks.len().to_string()),
    ];
    let mut now = vec![Node::heading("The home network now"), table_of(rows), Node::muted(format!("Read from: {}.", seen.source))];
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    Node::card(now)
}

fn members_table(members: &[Member]) -> Node<Action> {
    let rows =
        members.iter().map(|m| vec![Node::code(m.interface.clone()), Node::body(m.kind.clone()), Node::body(m.state.clone())]).collect();
    let columns =
        vec![ColumnName::new("port", "bridge port"), ColumnName::new("what it is", "type"), ColumnName::new("state", "operstate")];
    Node::Table { columns, rows }
}

fn members_card(seen: &Seen) -> Node<Action> {
    let mut members = vec![Node::heading("What is joined into it")];
    if seen.members.is_empty() {
        members.push(Node::muted("No ports are in the bridge now."));
    } else {
        members.push(members_table(&seen.members));
    }
    members.push(Node::muted("A cable port joins the home network as a wired-out port (below), or another network as a VLAN port."));
    Node::card(members)
}

/// Wired out: which cable ports are joined to the home network, and what
/// is plugged in.
fn wired_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("wired"), Node::heading(WIRED_LABEL)];
    card.push(Node::body(
        "A cable is the fastest way into the home network: no Wi-Fi hop on the router. A computer plugged in here gets a home address and the blocklist's names. For Wi-Fi in more rooms, plug in a Wi-Fi access point or mesh set to access point (bridge) mode: its devices then reach the router over the cable, not over a second Wi-Fi hop.",
    ));
    if seen.cable_ports.is_empty() {
        card.push(Node::muted("No cable ports could be read."));
    } else {
        let rows = seen
            .cable_ports
            .iter()
            .map(|c| {
                let joined = seen.wired.iter().any(|w| w.port == c.interface) || seen.bridge.is_some() && c.bridge == seen.bridge;
                let wanted = s.wired_ports.iter().any(|p| p.as_str() == c.interface);
                let uplink = seen.uplink.as_deref() == Some(c.interface.as_str()) || seen.uplink_ports.contains(&c.interface);
                let role = match (joined, wanted, uplink) {
                    (_, _, true) => "the uplink",
                    (true, _, _) => "wired out (home network)",
                    (false, true, _) => "wired out after Apply",
                    _ => "not used",
                };
                let plugged = if c.state == "unavailable" { "no cable".to_string() } else { c.state.clone() };
                vec![Node::code(c.interface.clone()), Node::body(role), Node::body(plugged)]
            })
            .collect();
        let columns = vec![
            ColumnName::new("cable port", "Ethernet device"),
            ColumnName::new("used as", "role"),
            ColumnName::new("cable", "NetworkManager state"),
        ];
        card.push(Node::Table { columns, rows });
    }
    card.push(Node::muted("Add a port under the setting of the same name, then Check, Apply and Keep. Nothing drops: the port joins the bridge when a cable is plugged in."));
    Node::card(card)
}

fn networks_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("networks"), Node::heading("Other home networks")];
    if seen.networks.is_empty() && s.networks.is_empty() {
        card.push(Node::muted(
            "None. Add one under Other networks, like guest 10.78.0.1/24: it gets its own bridge, addresses and address pool.",
        ));
    }
    if !seen.networks.is_empty() {
        let rows = seen
            .networks
            .iter()
            .map(|n| {
                let ports: Vec<&str> = n.members.iter().map(|m| m.interface.as_str()).collect();
                vec![
                    Node::body(n.name.clone()),
                    Node::code(n.bridge.clone()),
                    Node::body(n.address.map_or("unknown".into(), |a| a.to_string())),
                    Node::body(n.address.map_or("unknown".into(), |a| format!("{} devices", room(&a)))),
                    Node::body(method_words(n.method.as_deref())),
                    Node::badge(if n.active { "up" } else { "down" }, if n.active { Status::Ok } else { Status::Warning }),
                    Node::body(if ports.is_empty() { "none yet".to_string() } else { ports.join(", ") }),
                ]
            })
            .collect();
        let columns = vec![
            ColumnName::new("name", "network"),
            ColumnName::new("bridge", "bridge device"),
            ColumnName::new("router's address", "IPv4 address/prefix"),
            ColumnName::new("room for", "usable host addresses"),
            ColumnName::new("run as", "IPv4 method"),
            ColumnName::new("state", "profile active"),
            ColumnName::new("ports", "bridge ports"),
        ];
        card.push(Node::Table { columns, rows });
    }
    card.push(Node::muted("Each is its own street: devices on it reach the internet through NetworkManager's sharing, and reach the other networks only if the gatekeeper lets them. While the gatekeeper is on, a new network's devices are turned away (even from an address) until it is named in one of the gatekeeper's zones."));
    card.extend(seen.networks.iter().filter(|n| n.name != "guest").map(zone_buttons));
    card.push(Node::row(vec![
        Node::link("Gatekeeper zones", Action::open("gatekeeper")),
        Node::link("Guest network", Action::open("guest-network")),
    ]));
    Node::card(card)
}

/// Two suggestions for the gatekeeper's "Other zones" (its own page plans
/// them): the network isolated (cameras, smart plugs: the internet only,
/// never the other networks) or like home. The guest network's bridge is
/// the gatekeeper's own guest zone.
fn zone_buttons(network: &NetworkSeen) -> Node<Action> {
    let (name, bridge) = (&network.name, &network.bridge);
    Node::row(vec![
        Node::body(format!("Zone {name} in the gatekeeper:")),
        Node::button("isolated", Action::suggest("gatekeeper", "zones", &format!("{name} isolated {bridge}")), false),
        Node::button("like home", Action::suggest("gatekeeper", "zones", &format!("{name} home {bridge}")), false),
    ])
}

fn vlans_card(seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("vlans"), Node::heading("VLAN ports")];
    if seen.vlans.is_empty() {
        card.push(Node::muted(
            "None. A VLAN port lets one cable to a managed switch carry several networks apart, each tagged with its own number.",
        ));
    } else {
        let rows = seen
            .vlans
            .iter()
            .map(|v| {
                vec![
                    Node::body(v.id.to_string()),
                    Node::code(v.port.clone()),
                    Node::code(v.bridge.clone()),
                    Node::badge(if v.active { "up" } else { "waiting" }, if v.active { Status::Ok } else { Status::Neutral }),
                ]
            })
            .collect();
        let columns = vec![
            ColumnName::new("VLAN number", "802.1Q VID"),
            ColumnName::new("cable port", "vlan.parent"),
            ColumnName::new("joins", "bridge (connection.master)"),
            ColumnName::new("state", "profile active"),
        ];
        card.push(Node::Table { columns, rows });
    }
    let cables: Vec<String> = seen
        .cable_ports
        .iter()
        .map(|c| match &c.bridge {
            Some(bridge) => format!("{} ({}, in {bridge})", c.interface, c.state),
            None => format!("{} ({})", c.interface, c.state),
        })
        .collect();
    card.push(Node::muted(if cables.is_empty() {
        "No cable ports could be read.".to_string()
    } else {
        format!(
            "Cable ports: {}. The router has no switch chip of its own: VLANs ride on a cable port to a switch that tags the same numbers.",
            cables.join(", ")
        )
    }));
    Node::card(card)
}

fn others_card(seen: &Seen) -> Node<Action> {
    let mut others = vec![Node::heading("Other networks on this router")];
    let ours: Vec<&str> = seen.bridge.iter().map(String::as_str).chain(seen.networks.iter().map(|n| n.bridge.as_str())).collect();
    let shown: Vec<&Claim> = seen.claims.iter().filter(|c| c.interface.as_deref().is_none_or(|i| !ours.contains(&i))).collect();
    if shown.is_empty() {
        others.push(Node::muted("None could be read."));
    } else {
        let rows = shown.iter().map(|c| vec![Node::body(c.range.to_string()), Node::body(c.what.clone())]).collect();
        others.push(Node::Table { columns: vec![ColumnName::new("addresses", "prefix"), ColumnName::new("used by", "interface")], rows });
        others.push(Node::muted(
            "No home network may share a single address with any of these, nor with 100.64.0.0/10 (Tailscale and carrier-grade NAT).",
        ));
    }
    Node::card(others)
}

/// Leaving NetworkManager's shared mode, step by step, each step's state
/// read from the machine: what doors, the DMZ, one-to-one addresses and
/// tunnels to home devices need (round-3 judging, NW3-01).
fn leaving_card(seen: &Seen) -> Node<Action> {
    let state = |done: Option<bool>| match done {
        Some(true) => Node::badge("done", Status::Ok),
        Some(false) => Node::badge("to do", Status::Neutral),
        None => Node::badge("not known", Status::Warning),
    };
    let bridge = seen.bridge.clone().unwrap_or_else(|| networks::MAIN.bridge.to_string());
    let routed = seen.method.as_deref() == Some(routed::MANUAL);
    let mut card = vec![Node::anchor("leave-shared-mode"), Node::heading("Out of NetworkManager's shared mode")];
    if routed {
        card.push(Node::body(format!(
            "{bridge} is a plain routed bridge: wick's dnsmasq lends its addresses and answers its names (passing them to the router's own resolver), and wick's own table shares the uplink. Doors, the DMZ, one-to-one addresses and tunnels to home devices can work. Name lookup's own settings (servers, DNSSEC, rebinding protection, wildcard lists) apply only to NetworkManager's dnsmasq and not on this bridge, until Name lookup has a way for a routed bridge."
        )));
        card.push(Node::muted("To go back, choose \"NetworkManager bridges, shared mode\" under Way (Advanced details), then hand address sharing and the address pool back to NetworkManager."));
        return Node::card(card);
    }
    card.push(Node::body(format!(
        "In shared mode NetworkManager turns away every new connection into {bridge}, so doors, the DMZ, one-to-one addresses and tunnels to home devices cannot work. Three plans take it out, in this order; each is high impact, each has the keep window, and each can be undone by handing back."
    )));
    let steps = [
        (seen.own_pool_runs, "1. Address pool: choose \"dnsmasq of its own\" under Way, with a range. It lends the addresses; the leases and fixed addresses are carried across.", "address-pool"),
        (seen.shared_elsewhere, "2. Address sharing: choose \"nftables: wick's own table\" under Way. It shares the uplink beside NetworkManager for a while.", "address-sharing"),
    ];
    for (done, says, job) in steps {
        card.push(Node::row(vec![state(done), Node::body(says), Node::link("open", Action::open(job))]));
    }
    let ready = seen.own_pool_runs == Some(true) && seen.shared_elsewhere == Some(true);
    card.push(Node::row(vec![
        state(Some(false)),
        Node::body(format!(
            "3. This page: choose \"{}\" under Way (Advanced details).{}",
            routed::WAY.title,
            if ready { " Steps 1 and 2 run: it can be planned now." } else { " It is refused until steps 1 and 2 run." }
        )),
    ]));
    card.push(Node::muted(
        "4. Afterwards, plan the address pool once more: its dnsmasq then answers names on the bridge too (NetworkManager's stops with shared mode, so names wait until then).",
    ));
    Node::card(card)
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    Node::column(vec![
        now_card(s, seen),
        leaving_card(seen),
        wired_card(s, seen),
        members_card(seen),
        networks_card(s, seen),
        vlans_card(seen),
        others_card(seen),
        Node::card(vec![
            Node::link("Addresses handed to devices (address pool)", Action::open("address-pool")),
            Node::link("Who is connected (devices)", Action::open("devices")),
            Node::link("IPv6 at home (next-generation addresses)", Action::open("ipv6")),
        ]),
        Node::not_here(&[
            (
                "bonding",
                "Joining two cables into one link (bonding, IEEE 802.1AX / 802.3ad): not planned. The board has one built-in cable port and one USB cable port; a bond takes both, leaving none for the uplink or a second network, needs a switch that speaks LACP, and one conversation never goes faster than one cable. On a router with more ports it would be another way of this page.",
            ),
            (
                "ports",
                "Joining a plain (untagged) cable port into another network than the home one: not written yet. A cable port joins another network as a VLAN port above, and the home network as a wired-out port.",
            ),
        ]),
    ])
}

/// The concept: this job with its ways, best first.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(HomeNetwork).way(nm_bridge::NmBridge).way(routed::Routed).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert_eq!(on_board("home_networks"), Some(Reading::Count(1)));
        assert_eq!(on_board("home_room"), Some(Reading::Count(254)), "br-wick is a /24");
        assert!(matches!(on_board("bridge_ports"), Some(Reading::Count(n)) if n >= 1));
    }

    #[test]
    fn with_no_interface_read_nothing_is_counted() {
        let metrics = metrics(&Seen::default());
        assert!(metrics.iter().all(|m| matches!(m.reading, Reading::Unknown(_))), "{metrics:?}");
    }
    use crate::programs::{fixture, ip};

    fn seen() -> Seen {
        let interfaces = ip::parse_interfaces(&fixture("ip-addr.json")).unwrap_or_default();
        let named = [("wlx020000000a90".to_string(), "the uplink".to_string()), ("br-wick".to_string(), "the home network".to_string())];
        Seen {
            bridge: Some("br-wick".into()),
            claims: address_plan::seen_claims(&interfaces, &named),
            interfaces: interfaces.iter().map(|i| i.ifname.clone()).collect(),
            fixed_addresses: vec![Ipv4Addr::new(10, 77, 0, 50)],
            uplink: Some("wlx020000000a90".into()),
            cable_ports: vec![
                CablePort { interface: "end0".into(), state: "unavailable".into(), bridge: None },
                CablePort { interface: "enx020000000e70".into(), state: "unavailable".into(), bridge: None },
            ],
            ..Seen::default()
        }
    }

    fn with(address: &str, networks: &[&str], vlans: &[&str]) -> Settings {
        let network = |l: &&str| parse_network(l).unwrap_or_else(|e| panic!("{l}: {e}"));
        let vlan = |l: &&str| parse_vlan(l).unwrap_or_else(|e| panic!("{l}: {e}"));
        Settings {
            address: Prefix::parse(address).ok(),
            networks: networks.iter().map(network).collect(),
            vlans: vlans.iter().map(vlan).collect(),
            ..Settings::default()
        }
    }

    fn says_for(s: &Settings) -> String {
        check(s, &seen()).iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ")
    }

    fn says(address: &str) -> String {
        says_for(&with(address, &[], &[]))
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

    #[test]
    fn a_guest_network_beside_the_main_one_passes() {
        assert_eq!(says_for(&with("10.77.0.1/24", &["guest 10.78.0.1/24"], &[])), "");
    }

    #[test]
    fn other_networks_may_not_overlap_the_main_one_each_other_or_the_uplink() {
        assert!(says_for(&with("10.77.0.1/24", &["guest 10.77.0.129/25"], &[])).contains("overlaps the main home network 10.77.0.0/24"));
        let two = says_for(&with("10.77.0.1/24", &["guest 10.78.0.1/24", "iot 10.78.0.129/25"], &[]));
        assert!(two.contains("iot and guest overlap"), "{two}");
        assert!(says_for(&with("10.77.0.1/24", &["guest 192.168.9.1/24"], &[])).contains("used by the uplink"));
        assert!(says_for(&with("10.77.0.1/24", &["guest 8.8.8.1/24"], &[])).contains("guest: 8.8.8.1 is not a private address"));
    }

    #[test]
    fn moving_the_main_network_onto_a_range_another_network_leaves_is_fine() {
        let mut seen = seen();
        seen.networks.push(NetworkSeen { name: "guest".into(), bridge: "br-guest".into(), ..NetworkSeen::default() });
        seen.claims.push(Claim {
            range: address_plan::network(Cidr::parse("10.78.0.1/24").unwrap_or_else(|| panic!())),
            what: "the network on br-guest".into(),
            interface: Some("br-guest".into()),
        });
        seen.fixed_addresses.clear();
        let s = with("10.78.0.1/24", &["guest 10.79.0.1/24"], &[]);
        assert_eq!(check(&s, &seen).len(), 0, "{:?}", check(&s, &seen));
    }

    #[test]
    fn a_name_a_bridge_already_uses_or_twice_is_refused() {
        assert!(says_for(&with("10.77.0.1/24", &["guest 10.78.0.1/24", "guest 10.79.0.1/24"], &[])).contains("listed twice"));
        let mut s = with("10.77.0.1/24", &["wick 10.78.0.1/24"], &[]);
        assert!(says_for(&s).contains("br-wick already exists"), "the main bridge's name is taken");
        s.networks.clear();
        assert!(
            HomeNetworkName::parse("home").is_err()
                && HomeNetworkName::parse("Guest").is_err()
                && HomeNetworkName::parse("abcdefghijklm").is_err()
        );
        assert!(
            HomeNetworkName::parse("abcdefghijkl").is_ok()
                && HomeNetworkName::parse("iot-2").is_ok()
                && HomeNetworkName::parse("2iot").is_err()
        );
    }

    #[test]
    fn fixed_addresses_inside_another_network_are_not_stranded() {
        let mut seen = seen();
        seen.fixed_addresses.push(Ipv4Addr::new(10, 78, 0, 9));
        assert!(check(&with("10.77.0.1/24", &["guest 10.78.0.1/24"], &[]), &seen).is_empty());
        let gone = check(&with("10.77.0.1/24", &[], &[]), &seen);
        assert!(gone.iter().any(|p| p.says.contains("outside 10.77.0.0/24: 10.78.0.9")), "removing the network strands it: {gone:?}");
    }

    #[test]
    fn a_vlan_needs_a_free_cable_port_and_a_network_that_exists() {
        assert_eq!(says_for(&with("10.77.0.1/24", &["cameras 10.79.0.1/24"], &["20 end0 cameras", "30 end0 home"])), "");
        assert!(says_for(&with("10.77.0.1/24", &[], &["20 end0 cameras"])).contains("joins cameras, which is not in Other networks"));
        assert!(says_for(&with("10.77.0.1/24", &[], &["20 wlp3s0 home"])).contains("wlp3s0 is not a cable port"));
        assert!(says_for(&with("10.77.0.1/24", &[], &["20 wlx020000000a90 home"])).contains("carries an uplink"));
        assert!(says_for(&with("10.77.0.1/24", &[], &["20 end0 home", "20 enx020000000e70 home"])).contains("listed twice"));
        let mut seen = seen();
        seen.cable_ports[0].bridge = Some("br-wick".into());
        let in_bridge = check(&with("10.77.0.1/24", &[], &["20 end0 home"]), &seen);
        assert!(in_bridge.iter().any(|p| p.says.contains("plain port of br-wick")), "{in_bridge:?}");
    }

    #[test]
    fn a_vlan_line_with_a_typo_says_what_is_wrong() {
        assert!(parse_vlan("0 end0 home").is_err_and(|e| e.contains("1 to 4094")));
        assert!(parse_vlan("4095 end0 home").is_err_and(|e| e.contains("1 to 4094")));
        assert!(parse_vlan("020 end0 home").is_err());
        assert!(parse_vlan("20 end0").is_err_and(|e| e.contains("VLAN number")));
        assert!(parse_vlan("20 -x home").is_err());
        assert_eq!(parse_vlan("4094 end0 home").map(|v| v.line()), Ok("4094 end0 home".to_string()));
    }

    #[test]
    fn a_network_with_its_guest_wifi_cannot_be_removed_from_here() {
        let mut seen = seen();
        seen.networks.push(NetworkSeen {
            name: "guest".into(),
            bridge: "br-guest".into(),
            access_points: vec!["wlp3s0-1".into()],
            ..NetworkSeen::default()
        });
        let problems = check(&with("10.77.0.1/24", &[], &[]), &seen);
        assert!(problems.iter().any(|p| p.says.contains("Wireless network page")), "{problems:?}");
    }

    #[test]
    fn a_settings_file_from_before_other_networks_still_loads() {
        let old = r#"{"address": "10.77.0.1/24", "spanning_tree": true}"#;
        let s: Settings = serde_json::from_str(old).unwrap_or_else(|e| panic!("{e}"));
        assert!(s.networks.is_empty() && s.vlans.is_empty());
        let good = r#"{"address": "10.77.0.1/24", "spanning_tree": true, "networks": ["guest 10.78.0.1/24"], "vlans": ["20 end0 guest"]}"#;
        let s: Settings = serde_json::from_str(good).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((s.networks[0].line(), s.vlans[0].line()), ("guest 10.78.0.1/24".to_string(), "20 end0 guest".to_string()));
        for bad in [
            r#"["5000 end0 home"]"#,
            r#"["20 -end0 home"]"#,
            r#"["20 end0 home
x"]"#,
        ] {
            let text = format!(r#"{{"address": "10.77.0.1/24", "spanning_tree": true, "vlans": {bad}}}"#);
            assert!(serde_json::from_str::<Settings>(&text).is_err(), "a hand-edited bad VLAN line does not load: {bad}");
        }
    }
}
