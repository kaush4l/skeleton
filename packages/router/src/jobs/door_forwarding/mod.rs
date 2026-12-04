//! The door forwarding job: a knock on one of the router's doors from the
//! internet is passed to one home device.
//!
//! In plain words: sometimes someone outside must reach one device at home,
//! a game console or a camera. The router puts up a sign on its front door:
//! "visitors for door 8080, please go to the console". Every sign is a
//! **door** here. A device that should get every knock nobody else wants is
//! the **DMZ device**; that puts it on the internet with no gatekeeper, so
//! the page warns. A door must point at a device that always has the same
//! address (a fixed address from the address pool), or one day the sign
//! would send visitors to the wrong house.
//!
//! On the board this cannot work today, and the page says so: the uplink is
//! a hotel's Wi-Fi with a private address (192.168.10.212), so the hotel's
//! own router stands in front of ours and knocks from the internet never
//! reach us (double NAT); and NetworkManager's shared mode refuses every new
//! connection into `br-wick` that did not start there. The tunnel job is the
//! way in from outside.
//!
//! Apps opening doors by themselves (UPnP IGD, NAT-PMP, PCP) are not
//! planned: anything on the home network, malware included, could open a
//! door to itself with no password and nobody asked (CERT's UPnP advisory,
//! CallStranger CVE-2020-12695; `docs/standard.md` A-07).
//!
//! This file is the **job**: settings, form, checks and page. One way does
//! it, [`nftables`]: its own table `table inet wick_doors`. The gatekeeper
//! lets these knocks through by accepting `ct status dnat` (A22).
//!
//! Expert terms: destination NAT (DNAT, RFC 3022 port forwarding) in the
//! prerouting hook; a DMZ host (a catch-all DNAT, minus the router's own
//! doors); hairpinning, or NAT loopback (RFC 4787 REQ-9, RFC 5382 REQ-8):
//! reaching a forwarded door from home by the router's outside address,
//! which needs DNAT and SNAT together. IPv4 only: IPv6 has no NAT; its doors
//! are firewall pinholes. Whether they could matter is read from the
//! machine, as the next-generation addresses job leaves it (A23): an IPv6
//! road to the internet, and global IPv6 addresses at home. On the board
//! there are neither, and the page says so.

pub mod nftables;

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::address_plan::is_behind_another_nat;
use crate::firewall::{Label, Ports, Protocol, CLIENT_REPLY_PORTS};
use crate::net::Cidr;
use crate::programs::nft::Ruleset;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "door-forwarding",
    title: "Door forwarding",
    expert: "Port forwarding (DNAT), DMZ host, NAT loopback (RFC 4787 REQ-9), IPv6 pinholes (RFC 6092)",
    summary: "A knock on one of the router's doors from outside is passed to one home device.",
    parameters: &[MOST_DOORS],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/door-forwarding.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd {
        at_restart: wick_core::AtRestart::FirewallTable { table_file: nftables::TABLE.file },
        ..wick_core::FromWickd::NOTHING
    },
};

pub const MOST_DOORS: Parameter = Parameter {
    key: "most_doors",
    label: "Most doors",
    help: "How many doors the list may hold. Every door is one more way in from the internet.",
    unit: "doors",
    default: 64,
    min: 1,
    max: 1_024,
};

/// Outside doors that usually lead to a login or a web server; a door on
/// one of them gets a warning in the plan (networking research §10).
const WARN_DOORS: &[(u16, &str)] = &[(22, "SSH logins"), (80, "web servers"), (443, "web servers"), (3389, "remote desktops")];

/// The longest IPv4 address as text.
const IPV4_TEXT_MOST: usize = 15;

pub struct DoorForwarding;

/// What the owner wants. Stored as `door-forwarding.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub doors: Vec<Door>,
    /// The device that gets every knock no door takes (DMZ host).
    pub dmz: Option<Ipv4Addr>,
    /// Home devices may use a door by the uplink's address too (hairpin).
    pub hairpin: bool,
    /// IPv6 doors (pinholes): new connections from the internet to one
    /// device's own IPv6 address on these doors may come in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pinholes: Vec<Pinhole>,
    #[serde(default)]
    pub tuning: Tuning,
}

/// One IPv6 door: new connections from the internet to `to` on `ports`
/// (TCP, UDP or both) may come in. Nothing is rewritten: the device keeps
/// its own address and door numbers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pinhole {
    pub name: Label,
    pub protocol: Protocol,
    pub ports: Ports,
    pub to: Ipv6Addr,
}

impl Pinhole {
    /// As the owner writes it: `nas tcp 443 2001:db8:77::50`.
    pub fn line(&self) -> String {
        format!("{} {} {} {}", self.name, self.protocol.word(), self.ports, self.to)
    }
}

/// One door: knocks on `outside` (TCP, UDP or both) go to `to`, on
/// `inside` or, without it, on the same door number; with `only_from`, only
/// knocks from those senders (features 6.6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Door {
    pub name: Label,
    pub protocol: Protocol,
    pub outside: Ports,
    pub to: Ipv4Addr,
    pub inside: Option<u16>,
    /// The only senders this door is for; `None` is everyone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only_from: Option<Senders>,
}

/// The senders a door is kept for: one IPv4 address or network on the
/// internet, `198.51.100.7` or `198.51.100.0/24`. Expert: a source-restricted
/// port forward (`ip saddr` before the `dnat`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Senders(Cidr);

impl Senders {
    /// Read `198.51.100.0/24` or `198.51.100.7`: IPv4 (the doors are IPv4),
    /// a network written with its host part zero, and never everyone.
    pub fn parse(text: &str) -> Result<Senders, String> {
        let cidr = Cidr::parse(text)
            .filter(|c| c.address.is_ipv4())
            .ok_or_else(|| format!("\"{text}\" is not an IPv4 address or network like 198.51.100.0/24."))?;
        if !cidr.is_network() {
            return Err(format!("{text} has host bits set; write the network, like {}.", network_of(cidr)));
        }
        if cidr.prefix == 0 {
            return Err("0.0.0.0/0 is everyone: leave the senders out instead.".into());
        }
        Ok(Senders(cidr))
    }
}

/// The network a range written with host bits names.
fn network_of(cidr: Cidr) -> String {
    match cidr.ipv4_bounds() {
        Some((low, _)) => format!("{}/{}", Ipv4Addr::from(low), cidr.prefix),
        None => cidr.to_string(),
    }
}

impl std::fmt::Display for Senders {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0.prefix == 32 {
            write!(f, "{}", self.0.address)
        } else {
            write!(f, "{}", self.0)
        }
    }
}

impl TryFrom<String> for Senders {
    type Error = String;

    fn try_from(text: String) -> Result<Senders, String> {
        Senders::parse(&text)
    }
}

impl From<Senders> for String {
    fn from(senders: Senders) -> String {
        senders.to_string()
    }
}

impl Door {
    /// As the owner writes it: `console tcp 8080 10.77.0.50:80`, and the
    /// senders last when the door is only for them.
    pub fn line(&self) -> String {
        let to = match self.inside {
            Some(port) => format!("{}:{port}", self.to),
            None => self.to.to_string(),
        };
        let only = self.only_from.map(|f| format!(" {f}")).unwrap_or_default();
        format!("{} {} {} {to}{only}", self.name, self.protocol.word(), self.outside)
    }
}

/// What the machine is doing, as this job sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The connections the roads to the internet leave by.
    pub uplinks_now: Vec<String>,
    /// The uplinks' IPv4 addresses.
    pub uplink_addresses: Vec<Ipv4Addr>,
    /// There is an IPv6 road to the internet (a default route, `ip -6`).
    pub ipv6_upstream: bool,
    /// Global (internet-reachable) IPv6 addresses on the router's home side.
    pub ipv6_home_global: bool,
    /// The router's internet IPv6 networks on its home side, with their
    /// connection: where an IPv6 door may lead.
    pub inside_v6: Vec<(Cidr, String)>,
    /// Does the gatekeeper's forward chain let connections carrying the
    /// pinhole mark through? Read from the running rules; `None` when they
    /// could not be read.
    pub pinholes_pass: Option<bool>,
    /// The router's IPv4 networks other than the uplink, with their
    /// connection: where a door may lead.
    pub inside: Vec<(Cidr, String)>,
    /// Every address the router holds.
    pub own_addresses: Vec<IpAddr>,
    /// Fixed addresses the address pool left on the machine; `None` when
    /// none of its files could be read.
    pub fixed: Option<Vec<Ipv4Addr>>,
    /// Doors the router itself answers on from outside: (`tcp`/`udp`,
    /// door, program).
    pub router_doors: Vec<(String, u16, String)>,
    /// The whole running ruleset, if it could be read.
    pub ruleset: Option<Ruleset>,
    pub running: bool,
    pub drift: Option<String>,
    pub at_boot: bool,
    pub source: String,
    pub notes: Vec<String>,
}

impl Seen {
    /// Every uplink address is private or carrier-grade NAT: the internet
    /// cannot knock on this router at all (double NAT).
    pub fn behind_another_nat(&self) -> bool {
        !self.uplink_addresses.is_empty() && self.uplink_addresses.iter().all(|a| is_behind_another_nat(IpAddr::V4(*a)))
    }

    /// The inside network and connection holding this address.
    pub fn network_of(&self, address: Ipv4Addr) -> Option<&(Cidr, String)> {
        self.inside.iter().find(|(net, _)| net.contains(IpAddr::V4(address)))
    }
}

impl Job for DoorForwarding {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let lines: Vec<String> = s.doors.iter().map(Door::line).collect();
        let most = usize::try_from(s.tuning.get(&MOST_DOORS)).unwrap_or(0);
        let mut fields = vec![
            Field::new(
                "doors",
                "Doors",
                "port forwards: <name> <tcp|udp|both> <outside port or range> <address>[:<inside port>] [<source address or network>]",
                "One door per line: a name, tcp, udp or both, the door number outside (or a range), the device's fixed address (with its own door number if it differs), and, if the door is only for some senders, their address or network.",
                FieldKind::Lines { example: "console tcp 8080 10.77.0.50:80".into(), max_lines: most },
                lines.join("\n"),
            )
            .rows(&DOOR_COLUMNS)
            .column_choices(1, &PROTOCOLS),
            Field::new(
                "dmz",
                "Everything else to one device",
                "DMZ host: catch-all DNAT, minus the router's own doors",
                "The fixed address of one device that gets every knock no door takes. It then faces the whole internet: leave empty unless you must.",
                FieldKind::Text { max_len: IPV4_TEXT_MOST },
                s.dmz.map(|a| a.to_string()).unwrap_or_default(),
            ),
            Field::new(
                "hairpin",
                "Reach doors from home by the outside address",
                "NAT loopback (hairpin): DNAT plus SNAT for home-side traffic",
                "On: a home device may use a door by the router's outside address too, as a friend outside would. Off: use the device's own address at home.",
                FieldKind::Toggle,
                if s.hairpin { "on" } else { "off" },
            )
            .advanced(),
            Field::new(
                "pinholes",
                "IPv6 doors",
                "IPv6 pinholes: <name> <tcp|udp|both> <port or range> <device's global IPv6 address>",
                "One door per line: a name, tcp, udp or both, the door number (or a range), and the device's own internet IPv6 address. Nothing is rewritten: the device answers on its own address.",
                FieldKind::Lines { example: "nas tcp 443 2001:db8:77::50".into(), max_lines: most },
                s.pinholes.iter().map(Pinhole::line).collect::<Vec<_>>().join("\n"),
            )
            .rows(&PINHOLE_COLUMNS)
            .column_choices(1, &PROTOCOLS),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        match changes.rows("doors", &DOOR_COLUMNS, parse_door) {
            Some(Ok(list)) => s.doors = list,
            Some(Err(bad)) => problems.extend(bad),
            None => {}
        }
        match changes.get("dmz").map(str::trim) {
            None => {}
            Some("") => s.dmz = None,
            Some(text) => match text.parse::<Ipv4Addr>() {
                Ok(address) => s.dmz = Some(address),
                Err(_) => problems.push(Problem::about("dmz", format!("\"{text}\" is not an IPv4 address like 10.77.0.50."))),
            },
        }
        if let Some(value) = changes.get("hairpin") {
            s.hairpin = value == "on";
        }
        match changes.rows("pinholes", &PINHOLE_COLUMNS, parse_pinhole) {
            Some(Ok(list)) => s.pinholes = list,
            Some(Err(bad)) => problems.extend(bad),
            None => {}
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

/// The numbers door forwarding measures now: does its table run as the
/// doors ask, how many doors and IPv6 doors are open, whether one device
/// gets every other knock, and the doors the router itself answers on.
/// Without the running rules, whether the table runs is not known.
fn metrics(s: &Settings, seen: &Seen) -> Vec<Metric> {
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    let wanted = !s.doors.is_empty() || !s.pinholes.is_empty() || s.dmz.is_some();
    let table = match seen.ruleset {
        None => Reading::Unknown("the running firewall rules could not be read (it needs root)".into()),
        Some(_) => Reading::State {
            words: match (seen.running, wanted) {
                (true, _) => "running",
                (false, true) => "not running, but doors are set",
                (false, false) => "not needed: no doors",
            }
            .into(),
            good: Some(seen.running || !wanted),
        },
    };
    vec![
        Metric::new("doors_table", "Doors table", "nftables table inet wick_doors", table),
        Metric::new("doors_open", "Doors open", "IPv4 port forwards (DNAT)", count(s.doors.len())),
        Metric::new("ipv6_doors_open", "IPv6 doors open", "IPv6 pinholes", count(s.pinholes.len())),
        Metric::new(
            "every_other_knock",
            "Every other knock goes to",
            "DMZ host",
            Reading::State { words: s.dmz.map_or_else(|| "nobody".to_string(), |d| d.to_string()), good: None },
        ),
        Metric::new(
            "router_doors",
            "Doors the router answers on",
            "listening sockets reachable from the WAN",
            count(seen.router_doors.len()),
        ),
    ]
}

/// The words a door's row is drawn with, one per column of its line.
const DOOR_COLUMNS: [&str; 5] =
    ["name", "tcp, udp or both", "outside door (or range)", "device address (:its door)", "only from (optional)"];
const PINHOLE_COLUMNS: [&str; 4] = ["name", "tcp, udp or both", "door (or range)", "device IPv6 address"];
const PROTOCOLS: [&str; 3] = ["tcp", "udp", "both"];

/// Which column of a row a reading problem is about (`None`: the whole
/// line), so the page marks that cell and names it (UI-16).
type RowProblem = (Option<usize>, String);

fn at<T>(column: usize, read: Result<T, String>) -> Result<T, RowProblem> {
    read.map_err(|why| (Some(column), why))
}

/// `console tcp 8080 10.77.0.50:80`, `games udp 3074-3076 10.77.0.50`.
pub fn parse_door(line: &str) -> Result<Door, RowProblem> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let (name, protocol, outside, to, only_from) = match words.as_slice() {
        [name, protocol, outside, to] => (name, protocol, outside, to, None),
        [name, protocol, outside, to, from] => (name, protocol, outside, to, Some(at(4, Senders::parse(from))?)),
        _ => {
            return Err((None,
                "write a name, tcp, udp or both, the outside door, the device's address, and only if the door is for some senders their network, like: console tcp 8080 10.77.0.50:80 198.51.100.0/24".into()
            ))
        }
    };
    let (address, inside) = match to.split_once(':') {
        Some((address, port)) => (address, Some(at(3, Ports::parse(port))?)),
        None => (*to, None),
    };
    let outside = at(2, Ports::parse(outside))?;
    let inside = match inside {
        Some(port) if port.is_range() => {
            return Err((Some(3), format!("{to}: the inside door is one number; a range keeps its own numbers.")))
        }
        Some(_) if outside.is_range() => {
            return Err((
                Some(3),
                format!("{outside} is a range, so it keeps its own numbers inside; leave out \":{}\".", to.split(':').nth(1).unwrap_or("")),
            ))
        }
        Some(port) => Some(port.first),
        None => None,
    };
    let to = address.parse::<Ipv4Addr>().map_err(|_| (Some(3), format!("\"{address}\" is not an IPv4 address like 10.77.0.50.")))?;
    Ok(Door { name: at(0, Label::parse(name))?, protocol: at(1, Protocol::parse(protocol))?, outside, to, inside, only_from })
}

/// `nas tcp 443 2001:db8:77::50`, `games udp 3074-3076 2001:db8:77::51`.
pub fn parse_pinhole(line: &str) -> Result<Pinhole, RowProblem> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [name, protocol, ports, to] = words.as_slice() else {
        return Err((
            None,
            "write a name, tcp, udp or both, the door, and the device's IPv6 address, like: nas tcp 443 2001:db8:77::50".into(),
        ));
    };
    let to = to.parse::<Ipv6Addr>().map_err(|_| (Some(3), format!("\"{to}\" is not an IPv6 address like 2001:db8:77::50.")))?;
    Ok(Pinhole { name: at(0, Label::parse(name))?, protocol: at(1, Protocol::parse(protocol))?, ports: at(2, Ports::parse(ports))?, to })
}

fn check(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = check_pinholes(s, seen);
    for (index, door) in s.doors.iter().enumerate() {
        let problem = |says: String| Problem::about("doors", format!("{}: {says}", door.line()));
        let before = &s.doors[..index];
        if before.iter().any(|other| other.name == door.name) {
            problems.push(problem("another door has this name; give each its own.".into()));
        }
        if let Some(other) = before.iter().find(|o| o.protocol.meets(door.protocol) && o.outside.overlaps(&door.outside)) {
            problems.push(problem(format!("its outside door overlaps the door \"{}\"; one knock cannot go to two places.", other.name)));
        }
        for (protocol, port, program) in &seen.router_doors {
            let meets = Protocol::parse(protocol).is_ok_and(|p| p.meets(door.protocol));
            if meets && door.outside.holds(*port) {
                problems.push(problem(format!(
                    "{protocol} {port} is a door the router itself answers on ({program}); forwarding it would take it away from the router. Use another outside door number."
                )));
            }
        }
        problems.extend(check_target(door.to, seen).into_iter().map(problem));
    }
    if let Some(dmz) = s.dmz {
        problems.extend(check_target(dmz, seen).into_iter().map(|why| Problem::about("dmz", format!("{dmz}: {why}"))));
    }
    for (_, network_if) in s.doors.iter().map(|d| d.to).chain(s.dmz).filter_map(|to| seen.network_of(to)) {
        if let Some(table) = seen.ruleset.as_ref().and_then(|r| r.refuses_new_into(network_if)) {
            problems.push(Problem::general(format!(
                "{table} turns away every new connection into {network_if} that did not start there (NetworkManager's shared mode does this), so no door to a device on {network_if} could ever open. Its rules are not wick's to change: take that network out of shared mode first: the Home network page leads through the three plans (the address pool, address sharing, then the home network's routed way)."
            )));
            break;
        }
    }
    problems
}

/// The IPv6 doors: each name once, one door per device and knock, and
/// each pointing at a device's internet address on a home network.
fn check_pinholes(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (index, hole) in s.pinholes.iter().enumerate() {
        let problem = |says: String| Problem::about("pinholes", format!("{}: {says}", hole.line()));
        let before = &s.pinholes[..index];
        if before.iter().any(|other| other.name == hole.name) {
            problems.push(problem("another IPv6 door has this name; give each its own.".into()));
        }
        let same_knock = |o: &&Pinhole| o.to == hole.to && o.protocol.meets(hole.protocol) && o.ports.overlaps(&hole.ports);
        if let Some(other) = before.iter().find(same_knock) {
            problems.push(problem(format!("it opens the same door of the same device as \"{}\".", other.name)));
        }
        if let Some(why) = pinhole_target(hole.to, seen) {
            problems.push(problem(why));
        }
    }
    problems
}

/// Why an IPv6 door may not lead to this address, if it may not: only a
/// device's internet (global unicast, 2000::/3) address on one of the
/// router's home networks can be knocked on from the internet.
fn pinhole_target(to: Ipv6Addr, seen: &Seen) -> Option<String> {
    let global = Cidr::parse("2000::/3").is_some_and(|g| g.contains(IpAddr::V6(to)));
    if !global {
        return Some(format!(
            "{to} is not an internet IPv6 address (those start with 2 or 3): unique local (fd..), link-local (fe80..) and group addresses cannot be reached from the internet."
        ));
    }
    if seen.own_addresses.contains(&IpAddr::V6(to)) {
        return Some("that is the router itself; the gatekeeper's open doors are for the router's own services.".into());
    }
    if seen.inside_v6.iter().any(|(net, _)| net.contains(IpAddr::V6(to))) {
        return None;
    }
    let nets: Vec<String> = seen.inside_v6.iter().map(|(net, dev)| format!("{net} on {dev}")).collect();
    Some(if nets.is_empty() {
        format!("{to} is not on a home network: no home network has an internet IPv6 address now (the Next-generation addresses page says why).")
    } else {
        format!("{to} is not on any of the router's internet IPv6 home networks ({}).", nets.join(", "))
    })
}

/// Why a door may not lead to this address, if it may not: not on a home
/// network, the network's own first or last address, the router itself,
/// or not a fixed address.
fn check_target(to: Ipv4Addr, seen: &Seen) -> Vec<String> {
    let mut why = Vec::new();
    if seen.own_addresses.contains(&IpAddr::V4(to)) {
        why.push("that is the router itself; doors lead to home devices, never to the router's own doors.".into());
        return why;
    }
    match seen.network_of(to) {
        None => {
            let nets: Vec<String> = seen.inside.iter().map(|(net, dev)| format!("{net} on {dev}")).collect();
            why.push(format!("{to} is not on any of the router's own networks ({}).", nets.join(", ")));
            return why;
        }
        Some((net, _)) => {
            if let Some((first, last)) = net.ipv4_bounds() {
                if net.prefix < 31 && (u32::from(to) == first || u32::from(to) == last) {
                    why.push(format!("{to} is the first or last address of {net}, not a device."));
                }
            }
        }
    }
    match &seen.fixed {
        Some(fixed) if fixed.contains(&to) => {}
        Some(_) => why.push(format!(
            "{to} is not a fixed address yet. Give that device a fixed address on the Address pool page first, so the door keeps pointing at it (needs address-pool)."
        )),
        None => why.push("the address pool's fixed addresses could not be read, so the door cannot be checked to keep pointing at one device.".into()),
    }
    why
}

/// What the plan says about doors that usually lead to logins or web
/// servers (22, 80, 443, 3389), and about a DMZ device.
pub fn warnings(s: &Settings) -> Vec<String> {
    let mut said = Vec::new();
    for door in &s.doors {
        for (port, what) in WARN_DOORS {
            if door.outside.holds(*port) {
                said.push(format!(
                    "Door \"{}\" opens {port}, where {what} usually listen: the whole internet will try passwords there. Keep that device up to date and its passwords strong.",
                    door.name
                ));
            }
        }
    }
    for hole in &s.pinholes {
        for (port, what) in WARN_DOORS {
            if hole.ports.holds(*port) {
                said.push(format!(
                    "IPv6 door \"{}\" opens {port}, where {what} usually listen: the whole internet will try passwords there. Keep that device up to date and its passwords strong.",
                    hole.name
                ));
            }
        }
    }
    if let Some(dmz) = s.dmz {
        said.push(format!("{dmz} gets every knock no door takes: it faces the whole internet with no gatekeeper in front of it."));
    }
    said
}

/// The IPv6 doors card: what can reach a home device over IPv6, whether
/// the gatekeeper honours the mark, and the doors.
fn ipv6_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("pinholes"), Node::heading("IPv6 doors")];
    let reach = match (seen.ipv6_upstream, seen.inside_v6.is_empty()) {
        (false, _) => "The uplink has no IPv6 road to the internet now (the Next-generation addresses page shows why), so nothing from outside can knock on an IPv6 device.".to_string(),
        (true, true) => "The uplink has IPv6, but no home network has an internet IPv6 address (only local ones, fd00::/8, which the internet cannot reach). Nothing to open.".to_string(),
        (true, false) => {
            let nets: Vec<String> = seen.inside_v6.iter().map(|(net, dev)| format!("{net} on {dev}")).collect();
            format!("Home devices have internet IPv6 addresses ({}): an IPv6 door lets new connections from the internet reach one of them.", nets.join(", "))
        }
    };
    card.push(Node::body(reach));
    let (word, status, says) = match seen.pinholes_pass {
        Some(true) => ("passes", Status::Ok, "The gatekeeper lets connections an IPv6 door marked through (read from its running forward chain)."),
        Some(false) => ("not yet", Status::Warning, "The gatekeeper's running rules do not let marked connections through, so an IPv6 door opens nothing until its forward chain accepts the door mark (or it is not running, and nothing guards IPv6 at all)."),
        None => ("unknown", Status::Neutral, "The running rules could not be read, so whether the gatekeeper honours the door mark is unknown."),
    };
    card.push(Node::row(vec![Node::badge(word, status), Node::body(says)]));
    if s.pinholes.is_empty() {
        card.push(Node::muted("No IPv6 doors: the gatekeeper turns every new IPv6 knock from the internet away."));
    } else {
        let rows = s
            .pinholes
            .iter()
            .map(|h| {
                vec![
                    Node::body(h.name.to_string()),
                    Node::body(h.protocol.word()),
                    Node::body(h.ports.to_string()),
                    Node::body(h.to.to_string()),
                ]
            })
            .collect();
        let columns = vec![
            ColumnName::new("name", "rule name"),
            ColumnName::new("kind", "protocol"),
            ColumnName::new("door", "destination port"),
            ColumnName::new("device", "destination IPv6 address"),
        ];
        card.push(Node::Table { columns, rows });
    }
    card.push(Node::muted(format!(
        "How: a chain in table inet wick_doors at forward priority {} marks the first packet of such a connection (ct mark {:#010x}); the gatekeeper's forward chain, at priority 0, accepts what carries the mark.",
        nftables::PINHOLE_PRIORITY,
        crate::firewall::PINHOLE_MARK
    )));
    Node::card(card)
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut reach = vec![Node::heading("Can the internet knock here?")];
    if seen.behind_another_nat() {
        let addresses: Vec<String> = seen.uplink_addresses.iter().map(Ipv4Addr::to_string).collect();
        reach.push(Node::row(vec![
            Node::badge("no: double NAT", Status::Warning),
            Node::body(format!(
                "The uplink's address ({}) is a private one, so another router (the hotel's, or the provider's) stands in front of this one. Knocks from the internet stop there and never reach us: no door here can open to the internet. To reach home from outside, use the tunnel.",
                addresses.join(", ")
            )),
        ]));
        reach.push(Node::link("Tunnel: the private road in from outside", Action::open("tunnel")));
    } else if seen.uplink_addresses.is_empty() {
        reach.push(Node::muted("The uplink has no IPv4 address now, so nothing can knock."));
    } else {
        reach.push(Node::badge("yes: the uplink has a public address", Status::Neutral));
    }
    let mut doors = vec![Node::anchor("forwards"), Node::anchor("dmz"), Node::heading("Doors")];
    if s.doors.is_empty() {
        doors.push(Node::muted("No doors: nobody outside can reach a home device. That is the safe default."));
    } else {
        let rows = s
            .doors
            .iter()
            .map(|d| {
                let inside = d.inside.map_or_else(|| d.outside.to_string(), |p| p.to_string());
                vec![
                    Node::body(d.name.to_string()),
                    Node::body(d.protocol.word()),
                    Node::body(d.outside.to_string()),
                    Node::body(format!("{}:{inside}", d.to)),
                ]
            })
            .collect();
        let columns = vec![
            ColumnName::new("name", "rule name"),
            ColumnName::new("kind", "protocol"),
            ColumnName::new("outside door", "external port"),
            ColumnName::new("goes to", "internal address:port"),
        ];
        doors.push(Node::Table { columns, rows });
    }
    match s.dmz {
        Some(dmz) => {
            doors.push(Node::row(vec![Node::badge("DMZ device", Status::Warning), Node::body(format!("{dmz} gets every other knock."))]))
        }
        None => doors.push(Node::muted("No DMZ device.")),
    }
    doors.push(Node::muted(if s.hairpin {
        "From home, doors work by the outside address too (hairpin)."
    } else {
        "From home, use the device's own address; the outside address does not loop back (hairpin is off)."
    }));
    doors.push(Node::muted(format!(
        "Never forwarded: the router's own doors on the uplink, and the replies it needs as a client (udp {} and {}).",
        CLIENT_REPLY_PORTS[0], CLIENT_REPLY_PORTS[1]
    )));
    let mut table = vec![Node::heading("The doors' table")];
    let (word, status) = if seen.running { ("loaded", Status::Ok) } else { ("not loaded", Status::Neutral) };
    table.push(Node::row(vec![Node::badge(word, status), Node::muted("table inet wick_doors")]));
    if let Some(drift) = &seen.drift {
        table.push(Node::row(vec![Node::badge("changed by hand", Status::Warning), Node::body(drift.clone())]));
    }
    if seen.running && !seen.at_boot {
        table.push(Node::badge("not loaded at boot: see the Gatekeeper guide, \"At boot\"", Status::Warning));
    }
    let rules: Vec<String> =
        seen.ruleset.iter().flat_map(|r| r.rules_of("inet", nftables::TABLE.name)).map(|r| format!("{}: {}", r.chain, r.shown())).collect();
    if !rules.is_empty() {
        table.push(Node::code(rules.join("\n")));
    }
    table.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        table.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let not_planned = vec![
        Node::heading("Not here"),
        Node::anchor("auto"),
        Node::body(
            "Apps opening doors by themselves (UPnP IGD, NAT-PMP, PCP): not planned. Anything on the home network, malware included, could open a door to itself, with no password and nobody asked.",
        ),
        Node::body("Port triggering: not planned; it opens doors for whichever home device sent the trigger."),
    ];
    Node::column(vec![Node::card(reach), Node::card(doors), ipv6_card(s, seen), Node::card(table), Node::card(not_planned)])
}

/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(DoorForwarding).way(nftables::Nftables).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert_eq!(on_board("doors_open"), Some(Reading::Count(0)));
        assert!(matches!(on_board("doors_table"), Some(Reading::State { good: Some(true), .. })), "{:?}", on_board("doors_table"));
    }

    #[test]
    fn a_table_nobody_could_read_is_not_known() {
        let doors = metrics(&Settings::default(), &Seen::default());
        assert!(matches!(&doors[0].reading, Reading::Unknown(why) if why.contains("root")));
    }

    fn seen() -> Seen {
        let net = |t: &str| Cidr::parse(t).unwrap_or(Cidr { address: IpAddr::V4(Ipv4Addr::UNSPECIFIED), prefix: 32 });
        Seen {
            uplinks_now: vec!["wlx020000000a90".into()],
            uplink_addresses: vec![Ipv4Addr::new(192, 168, 10, 212)],
            inside: vec![(net("10.77.0.1/24"), "br-wick".into())],
            own_addresses: vec!["10.77.0.1".parse().unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED))],
            fixed: Some(vec![Ipv4Addr::new(10, 77, 0, 50)]),
            router_doors: vec![("udp".into(), 41641, "tailscaled".into()), ("tcp".into(), 22, "sshd".into())],
            ..Seen::default()
        }
    }

    fn with(lines: &str) -> Settings {
        Settings { doors: lines.lines().map(|l| parse_door(l).unwrap_or_else(|e| panic!("{l}: {e:?}"))).collect(), ..Settings::default() }
    }

    fn says(s: &Settings) -> String {
        check(s, &seen()).iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ")
    }

    /// UI-16: a bad address in a row names that row and that column, by
    /// the words its input is labelled with, and the protocol is a choice.
    #[test]
    fn a_bad_door_names_its_row_and_column_and_the_protocol_is_a_choice() {
        let fields = DoorForwarding.fields(&Settings::default());
        let typed = [("doors".to_string(), "game tcp 25565 10.77.0.999".to_string())];
        let changes = Changes::check(&typed, &fields).unwrap_or_else(|p| panic!("{p:?}"));
        let problems = DoorForwarding.take(&mut Settings::default(), &changes);
        let says: Vec<_> = problems.iter().map(|p| p.says.as_str()).collect();
        assert_eq!(says, ["Row 1, device address (:its door): \"10.77.0.999\" is not an IPv4 address like 10.77.0.50."]);
        for key in ["doors", "pinholes"] {
            let list = fields.iter().find(|f| f.key == key).unwrap_or_else(|| panic!("{key}"));
            assert_eq!(list.column_choices, [(1, vec!["tcp".to_string(), "udp".into(), "both".into()])], "{key}");
        }
    }

    #[test]
    fn a_door_line_reads_back_as_written() {
        for line in ["console tcp 8080 10.77.0.50:80", "games udp 3074-3076 10.77.0.50", "voice both 3478 10.77.0.50"] {
            assert_eq!(parse_door(line).map(|d| d.line()), Ok(line.to_string()));
        }
    }

    #[test]
    fn a_badly_written_door_says_what_is_wrong() {
        assert!(parse_door("console tcp 0 10.77.0.50").is_err_and(|(_, e)| e.contains("1 to 65535")));
        assert!(parse_door("console tcp 9000-8000 10.77.0.50").is_err_and(|(_, e)| e.contains("must not be above")));
        assert!(parse_door("console tcp 3074-3076 10.77.0.50:80").is_err_and(|(_, e)| e.contains("keeps its own numbers")));
        assert!(parse_door("console icmp 1 10.77.0.50").is_err());
        assert!(parse_door("con\"sole tcp 80 10.77.0.50").is_err(), "a name cannot carry a quote into a comment");
        assert!(parse_door("console tcp 80 example.com").is_err_and(|(_, e)| e.contains("not an IPv4 address")));
        let only = parse_door("console tcp 8080 10.77.0.50:80 198.51.100.0/24").unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(only.only_from.map(|f| f.to_string()).as_deref(), Some("198.51.100.0/24"));
        assert_eq!(only.line(), "console tcp 8080 10.77.0.50:80 198.51.100.0/24", "the line reads back as written");
        assert!(parse_door("console tcp 8080 10.77.0.50 198.51.100.7/24").is_err_and(|(_, e)| e.contains("198.51.100.0/24")), "host bits");
        assert!(parse_door("console tcp 8080 10.77.0.50 0.0.0.0/0").is_err_and(|(_, e)| e.contains("everyone")));
        assert!(parse_door("console tcp 8080 10.77.0.50 2001:db8::/32").is_err_and(|(_, e)| e.contains("IPv4")));
        let kept: Door = serde_json::from_str(&serde_json::to_string(&only).unwrap_or_default()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(kept, only, "the senders are stored and read back");
    }

    #[test]
    fn a_good_door_to_a_fixed_address_has_no_problem() {
        assert_eq!(says(&with("console tcp 8080 10.77.0.50:80")), "");
    }

    #[test]
    fn a_door_needs_a_fixed_address_from_the_address_pool() {
        assert!(says(&with("console tcp 8080 10.77.0.51")).contains("not a fixed address yet"));
    }

    #[test]
    fn a_door_never_leads_to_the_router_or_off_its_networks() {
        assert!(says(&with("x tcp 8080 10.77.0.1")).contains("the router itself"));
        assert!(says(&with("x tcp 8080 10.99.0.5")).contains("not on any of the router's own networks"));
        assert!(says(&with("x tcp 8080 10.77.0.255")).contains("first or last address"));
    }

    #[test]
    fn two_doors_on_one_knock_are_refused() {
        assert!(says(&with("a tcp 8000-8010 10.77.0.50\nb both 8005 10.77.0.50")).contains("overlaps the door \"a\""));
        assert_eq!(says(&with("a tcp 8000 10.77.0.50\nb udp 8000 10.77.0.50")), "", "TCP and UDP doors are different doors");
        assert!(says(&with("a tcp 8000 10.77.0.50\na tcp 9000 10.77.0.50")).contains("another door has this name"));
    }

    #[test]
    fn the_routers_own_doors_cannot_be_forwarded() {
        assert!(says(&with("ts udp 41641 10.77.0.50")).contains("a door the router itself answers on (tailscaled)"));
        assert!(says(&with("ssh tcp 22 10.77.0.50")).contains("(sshd)"));
        assert_eq!(says(&with("ssh tcp 2222 10.77.0.50:22")), "", "another outside number to the device's 22 is fine");
    }

    #[test]
    fn the_dmz_device_is_checked_like_a_door_and_warned_about() {
        let s = Settings { dmz: Some(Ipv4Addr::new(10, 77, 0, 1)), ..Settings::default() };
        assert!(says(&s).contains("10.77.0.1: that is the router itself"));
        let s = Settings { dmz: Some(Ipv4Addr::new(10, 77, 0, 50)), ..Settings::default() };
        assert!(warnings(&s).iter().any(|w| w.contains("faces the whole internet")));
    }

    #[test]
    fn doors_on_logins_and_web_servers_are_warned_about() {
        assert!(warnings(&with("web tcp 443 10.77.0.50")).iter().any(|w| w.contains("443, where web servers usually listen")));
    }

    #[test]
    fn the_boards_hotel_uplink_is_double_nat_and_the_page_points_at_the_tunnel() {
        let text = page(&Settings::default(), &seen()).labels().join("\n");
        assert!(text.contains("no: double NAT"));
        assert!(text.contains("never reach us") && text.contains("Tunnel: the private road in from outside"));
        assert!(text.contains("UPnP IGD, NAT-PMP, PCP): not planned"));
    }
}
