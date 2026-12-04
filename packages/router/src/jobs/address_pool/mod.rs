//! The address pool job: hands each device a free address when it joins.
//!
//! In plain words: every device on the home network needs its own address,
//! like a house number. When a phone joins, it asks "which number may I
//! use?", and the pool lends it a free one for a while (the lease). Some
//! devices, like a printer, should always get the same number: that is a
//! fixed address.
//!
//! A router can have more than one home network (the guest network, a
//! network for cameras): each has its own pool, and the page shows them
//! all. A fixed address may be on any network a pool serves.
//!
//! Besides the address, the pool tells each device a few things: the
//! gateway, the name servers, the time servers, a boot server. Usually the
//! router names itself; the **DHCP options** list names others, per
//! network ([`options`]).
//!
//! This file is the **job**: settings, form, checks and page. Two ways do
//! it, each in its own file:
//!
//! - [`nm_shared`]: NetworkManager's "shared" mode runs dnsmasq for the home
//!   bridge (what the board runs). NetworkManager before 1.52 chooses the
//!   range and lease itself, so with it only fixed addresses can change.
//!   Fixed addresses live in wick's shared `dhcp-hosts.d` folder
//!   (docs/architecture.md, A24), so a new one needs no restart.
//! - [`dnsmasq`]: a standalone dnsmasq that wickd configures, for machines
//!   without NetworkManager's shared mode, or to choose the range.
//!
//! Moving from one way to the other is a **handover** through the concept's
//! one seam (architecture A67, A74): the old way's `stop` (NetworkManager's
//! dnsmasq stops lending on the bridge; or the dnsmasq way's unit turned
//! off), then the new way's `start` (the dnsmasq way's files, with the
//! fixed addresses and leases carried across, and its unit; or
//! NetworkManager's files back). Each half runs, is undone and is recovered
//! with its own way's declaration, so neither way may run the other's
//! commands in its everyday plans (round-3 judging, CD3-03). The owner
//! chooses the other way under Advanced details › Way; the tests are in
//! `handover_tests.rs`.
//!
//! Expert terms: a DHCP server (DHCPv4, RFC 2131) with a dynamic range,
//! leases with a lifetime, static leases (reservations) by MAC address, and
//! DHCP options (RFC 2132), one pool per home network (subnet).
//! IPv6 address handout (DHCPv6, RFC 9915; router advertisements) is not
//! part of this page yet.
//!
//! What a fixed address may never do, checked here for every way: be given
//! to a group (multicast or broadcast) or all-zero MAC, publish a reserved
//! name (`wpad`, `localhost`, ... see [`crate::net::RESERVED_NAMES`]), the
//! router's own name or a name another device uses now, or take an address
//! another device holds right now (that would cut it off).

pub mod dnsmasq;
#[cfg(test)]
mod handover_tests;
pub mod nm_shared;
pub mod options;

use std::net::{IpAddr, Ipv4Addr};

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::net::{Cidr, HostName, Mac};
use crate::programs::dnsmasq::Lease;
pub use options::DhcpOption;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "address-pool",
    title: "Address pool",
    expert: "DHCP server (DHCPv4, RFC 2131): range, leases, static leases",
    summary: "Hands each device a free address when it joins, for a while.",
    parameters: &[SHORTEST_LEASE, LONGEST_LEASE, MOST_FIXED, MOST_OPTIONS],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/address-pool.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd::NOTHING,
};

pub const SHORTEST_LEASE: Parameter = Parameter {
    key: "shortest_lease_seconds",
    label: "Shortest lease allowed",
    help: "The shortest time this page accepts for lending an address. Very short leases make devices ask again and again.",
    unit: "seconds",
    default: 120,
    min: 120,
    max: 86_400,
};

pub const LONGEST_LEASE: Parameter = Parameter {
    key: "longest_lease_seconds",
    label: "Longest lease allowed",
    help: "The longest time this page accepts for lending an address. Long leases keep addresses taken by devices that left.",
    unit: "seconds",
    default: 604_800,
    min: 3_600,
    max: 31_536_000,
};

pub const MOST_FIXED: Parameter = Parameter {
    key: "most_fixed_addresses",
    label: "Most fixed addresses",
    help: "How many fixed addresses the list may hold.",
    unit: "addresses",
    default: 256,
    min: 1,
    max: 4_096,
};

pub const MOST_OPTIONS: Parameter = Parameter {
    key: "most_dhcp_options",
    label: "Most DHCP options",
    help: "How many lines the DHCP options list may hold.",
    unit: "options",
    default: 32,
    min: 1,
    max: 256,
};

/// The longest IPv4 address as text: `255.255.255.255`.
const IPV4_TEXT_MOST: usize = 15;

pub struct AddressPool;

/// What the owner wants. Stored as `address-pool.json`. Nothing here names a
/// way: each way keeps what only it needs in its own settings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// First and last address the pool lends. Both `None`: the program's
    /// own default range.
    pub first: Option<Ipv4Addr>,
    pub last: Option<Ipv4Addr>,
    /// How long an address is lent. 0: the program's own default.
    pub lease_seconds: u32,
    pub fixed: Vec<Fixed>,
    /// What the pool tells devices besides their address, per network.
    #[serde(default)]
    pub options: Vec<DhcpOption>,
    #[serde(default)]
    pub tuning: Tuning,
}

/// A device that always gets the same address. Each part is a checked type,
/// so a configuration line built from it can never carry anything else.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixed {
    pub mac: Mac,
    pub address: Ipv4Addr,
    /// A host name for it, if any.
    pub name: Option<HostName>,
}

impl Fixed {
    /// As the owner writes it: `02:00:00:00:00:0d 10.77.0.50 printer`.
    pub fn line(&self) -> String {
        match &self.name {
            Some(name) => format!("{} {} {name}", self.mac, self.address),
            None => format!("{} {}", self.mac, self.address),
        }
    }

    /// The value of a dnsmasq `dhcp-host=` line, and one line of a
    /// `dhcp-hostsdir` file: `<mac>,<address>[,<name>]`.
    pub fn dhcp_host(&self) -> String {
        crate::programs::dnsmasq::dhcp_host_line(self.mac, self.address, self.name.as_ref())
    }

    /// Read back a `dhcp-host=` value this job wrote; anything else is `None`.
    pub fn from_dhcp_host(value: &str) -> Option<Fixed> {
        let (mac, address, name) = crate::programs::dnsmasq::parse_dhcp_host_line(value)?;
        Some(Fixed { mac, address, name })
    }
}

/// The pool on another home network (the guest network, a VLAN's
/// network), as it runs now.
#[derive(Clone, Debug, PartialEq)]
pub struct OtherPool {
    pub bridge: String,
    /// The router's address on it, with its prefix.
    pub home: Cidr,
    pub range: Option<(Ipv4Addr, Ipv4Addr)>,
    pub lease_seconds: Option<u32>,
    pub chosen_by: Option<String>,
    pub leases: Option<Vec<Lease>>,
}

/// What the machine is doing, as this job sees it. Every way fills these.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The router's own address on the home network, with its prefix.
    pub home: Option<Cidr>,
    /// The interface the pool serves.
    pub bridge: Option<String>,
    /// The range lent now.
    pub range: Option<(Ipv4Addr, Ipv4Addr)>,
    pub lease_seconds: Option<u32>,
    /// Who chose the range and lease, when it was not the owner: "the
    /// NetworkManager 1.46 default".
    pub chosen_by: Option<String>,
    /// The fixed addresses as configured now.
    pub fixed: Vec<Fixed>,
    /// The addresses lent right now, if the lease file could be read.
    pub leases: Option<Vec<Lease>>,
    /// The router's own names (`/etc/hostname`).
    pub router_names: Vec<String>,
    /// The pools on the other home networks this way serves too.
    pub others: Vec<OtherPool>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Seen {
    /// Every network this pool serves, with its bridge: the main one first
    /// (when its address could be read), then the others.
    pub fn networks(&self) -> Vec<(String, Cidr)> {
        let main = self.home.map(|home| (self.bridge.clone().unwrap_or_default(), home));
        main.into_iter().chain(self.others.iter().map(|o| (o.bridge.clone(), o.home))).collect()
    }

    /// Every address lent right now, on every network.
    fn all_leases(&self) -> Vec<&Lease> {
        let main = self.leases.iter().flatten();
        main.chain(self.others.iter().flat_map(|o| o.leases.iter().flatten())).collect()
    }
}

impl Job for AddressPool {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        draw_page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let fixed_lines: Vec<String> = s.fixed.iter().map(Fixed::line).collect();
        let option_lines: Vec<String> = s.options.iter().map(DhcpOption::line).collect();
        let most = usize::try_from(s.tuning.get(&MOST_FIXED)).unwrap_or(0);
        let most_options = usize::try_from(s.tuning.get(&MOST_OPTIONS)).unwrap_or(0);
        let text = |address: Option<Ipv4Addr>| address.map(|a| a.to_string()).unwrap_or_default();
        let mut fields = vec![
            Field::new(
                "first",
                "First address to lend",
                "dynamic range start",
                "Leave both empty for the range NetworkManager lends in the network (10.77.0.10 to 10.77.0.254 for 10.77.0.1/24), whichever way lends.",
                FieldKind::Text { max_len: IPV4_TEXT_MOST },
                text(s.first),
            ),
            Field::new(
                "last",
                "Last address to lend",
                "dynamic range end",
                "Must not be lower than the first, and must leave out the router's own address.",
                FieldKind::Text { max_len: IPV4_TEXT_MOST },
                text(s.last),
            ),
            Field::new(
                "lease_seconds",
                "How long an address is lent",
                "lease time",
                &format!(
                    "0 means the program's own default; any other time is from {} to {} seconds (the two lease limits under Advanced details). One hour (3600) suits most homes.",
                    s.tuning.get(&SHORTEST_LEASE),
                    s.tuning.get(&LONGEST_LEASE)
                ),
                FieldKind::Number { min: 0, max: s.tuning.get(&LONGEST_LEASE), unit: "seconds".into() },
                s.lease_seconds.to_string(),
            ),
            Field::new(
                "fixed",
                "Fixed addresses",
                "static leases (dhcp-host)",
                "One device per line: its hardware (MAC) address, the address it should always get, and a name if you like.",
                FieldKind::Lines { example: "02:00:00:00:00:0d 10.77.0.50 printer".into(), max_lines: most },
                fixed_lines.join("\n"),
            )
            .rows(&["hardware address (MAC)", "address", "name (if you like)"]),
            Field::new(
                "options",
                "DHCP options",
                "DHCP options (RFC 2132): router, dns, domain, ntp, tftp-server, boot",
                "What the pool tells devices besides their address, one per line: the network's bridge, the option and its value, like br-wick ntp 10.77.0.5. Options: router, dns, domain, ntp, tftp-server, boot (file, server name, server address). Leave empty and the router names itself.",
                FieldKind::Lines { example: "br-wick ntp 10.77.0.5".into(), max_lines: most_options },
                option_lines.join("\n"),
            )
            .advanced()
            .rows(&["network (bridge)", "option", "value"]),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (key, slot) in [("first", &mut s.first), ("last", &mut s.last)] {
            match changes.get(key).map(str::trim) {
                None => {}
                Some("") => *slot = None,
                Some(text) => match text.parse::<Ipv4Addr>() {
                    Ok(address) => *slot = Some(address),
                    Err(_) => problems.push(Problem::about(key, format!("\"{text}\" is not an IPv4 address like 10.77.0.100."))),
                },
            }
        }
        if let Some(lease) = changes.get("lease_seconds").and_then(|v| v.parse().ok()) {
            s.lease_seconds = lease;
        }
        match changes.lines("fixed", parse_fixed) {
            Some(Ok(list)) => s.fixed = list,
            Some(Err(bad)) => problems.extend(bad),
            None => {}
        }
        match changes.lines("options", DhcpOption::parse) {
            Some(Ok(list)) => s.options = list,
            Some(Err(bad)) => problems.extend(bad),
            None => {}
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        check_settings(settings, seen)
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(seen)
    }
}

/// The numbers the address pool measures now: how many addresses are lent
/// out of how many, how full the pool is, the fixed addresses, how long
/// each is lent, and the pools on the other home networks. The leases are
/// not known when their file could not be read.
fn metrics(seen: &Seen) -> Vec<Metric> {
    let count = |n: u64| Reading::Count(n);
    let size = seen.range.map(|(first, last)| u64::from(u32::from(last)).saturating_sub(u64::from(u32::from(first))) + 1);
    let lent = seen.leases.as_ref().map(|l| u64::try_from(l.len()).unwrap_or(u64::MAX));
    let no_leases = || Reading::Unknown("the lease file could not be read".into());
    let no_range = || Reading::Unknown("the range lent now was not read".into());
    let full = match (lent, size) {
        (Some(lent), Some(size)) if size > 0 => Reading::PerMille(u16::try_from((lent * 1000 / size).min(1000)).unwrap_or(1000)),
        (None, _) => no_leases(),
        _ => no_range(),
    };
    vec![
        Metric::new("leases_in_use", "Addresses lent now", "active DHCP leases", lent.map_or_else(no_leases, count)),
        Metric::new("pool_size", "Addresses in the pool", "DHCP range size", size.map_or_else(no_range, count)),
        Metric::new("pool_full", "How full the pool is", "lease occupancy", full),
        Metric::new(
            "fixed_addresses",
            "Fixed addresses",
            "static leases (reservations)",
            count(u64::try_from(seen.fixed.len()).unwrap_or(u64::MAX)),
        ),
        Metric::new(
            "lease_seconds",
            "Each address lent for",
            "DHCP lease time",
            seen.lease_seconds.map_or_else(|| Reading::Unknown("the lease time was not read".into()), |s| Reading::Seconds(u64::from(s))),
        ),
        Metric::new(
            "other_pools",
            "Pools on other home networks",
            "DHCP ranges on other bridges",
            count(u64::try_from(seen.others.len()).unwrap_or(u64::MAX)),
        ),
    ]
}

/// `02:00:00:00:00:0d 10.77.0.50 printer`: MAC, address, optional name.
fn parse_fixed(line: &str) -> Result<Fixed, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let (mac, address, name) = match words.as_slice() {
        [mac, address] => (mac, address, None),
        [mac, address, name] => (mac, address, Some(*name)),
        _ => return Err("write a MAC address, an address and (if you like) a name, separated by spaces.".into()),
    };
    let mac = Mac::parse(mac)?;
    let address: Ipv4Addr = address.parse().map_err(|_| format!("\"{address}\" is not an IPv4 address like 10.77.0.50."))?;
    let name = name.map(HostName::parse).transpose()?;
    Ok(Fixed { mac, address, name })
}

fn check_settings(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    let Some(home) = seen.home else {
        return vec![Problem::general(
            "The home network's address could not be read, so the pool cannot be checked. Nothing can be planned until it can.",
        )];
    };
    let Some((network, broadcast)) = home.ipv4_bounds() else {
        return vec![Problem::general("The home network has no IPv4 address; this pool lends IPv4 addresses only.")];
    };
    let router = match home.address {
        IpAddr::V4(a) => u32::from(a),
        IpAddr::V6(_) => network,
    };
    let usable = |a: u32| a > network && a < broadcast && a != router;
    match (s.first, s.last) {
        (None, None) => {}
        (Some(first), Some(last)) => {
            let (first, last) = (u32::from(first), u32::from(last));
            if !home.contains(IpAddr::from(Ipv4Addr::from(first))) || !home.contains(IpAddr::from(Ipv4Addr::from(last))) {
                problems.push(Problem::about("first", format!("The pool must be inside the home network {home}.")));
            } else if first > last {
                problems.push(Problem::about("last", "The last address must not be lower than the first."));
            } else if first <= router && router <= last {
                problems
                    .push(Problem::about("first", format!("The pool must leave out the router's own address {}.", Ipv4Addr::from(router))));
            } else if !usable(first) || !usable(last) {
                problems.push(Problem::about("first", "The pool cannot use the network's first or last address."));
            }
        }
        _ => problems.push(Problem::about("first", "Give both the first and the last address, or leave both empty.")),
    }
    let (shortest, longest) = (s.tuning.get(&SHORTEST_LEASE), s.tuning.get(&LONGEST_LEASE));
    let lease = i64::from(s.lease_seconds);
    if lease != 0 && (lease < shortest || lease > longest) {
        problems.push(Problem::about("lease_seconds", format!("A lease must be 0 (the default) or from {shortest} to {longest} seconds.")));
    }
    for (index, fixed) in s.fixed.iter().enumerate() {
        problems.extend(check_fixed(fixed, &s.fixed[..index], seen));
    }
    problems.extend(check_options(s, seen));
    problems
}

/// The networks a fixed address may be on, in words: "the home network
/// 10.77.0.1/24", or "a home network (10.77.0.1/24, 10.78.0.1/24)".
fn networks_words(seen: &Seen) -> String {
    let networks: Vec<String> = seen.networks().iter().map(|(_, home)| home.to_string()).collect();
    match networks.as_slice() {
        [one] => format!("the home network {one}"),
        many => format!("a home network ({})", many.join(", ")),
    }
}

/// Is this address one machine's inside `network` (not its first or last)?
fn usable_in(network: Cidr, address: Ipv4Addr) -> bool {
    let Some((first, last)) = network.ipv4_bounds() else { return false };
    let a = u32::from(address);
    network.contains(IpAddr::V4(address)) && a != first && a != last
}

/// Is this a free address for one device on one of the pool's networks:
/// inside it, not its first or last address, not the router's own?
fn usable_anywhere(seen: &Seen, address: Ipv4Addr) -> bool {
    seen.networks().iter().any(|(_, home)| usable_in(*home, address) && home.address != IpAddr::V4(address))
}

/// One fixed address, against the home networks, the ones before it in the
/// list, and the devices that hold addresses right now.
fn check_fixed(fixed: &Fixed, before: &[Fixed], seen: &Seen) -> Vec<Problem> {
    let problem = |says: String| Problem::about("fixed", says);
    let mut problems = Vec::new();
    if !usable_anywhere(seen, fixed.address) {
        problems.push(problem(format!("Fixed address {} is not a free address inside {}.", fixed.address, networks_words(seen))));
    }
    if before.iter().any(|other| other.mac == fixed.mac) {
        problems.push(problem(format!("{} is listed twice.", fixed.mac)));
    }
    if before.iter().any(|other| other.address == fixed.address) {
        problems.push(problem(format!("Address {} is given to two devices.", fixed.address)));
    }
    let leases = seen.all_leases();
    if let Some(holder) = leases.iter().find(|l| l.address == fixed.address.to_string() && l.mac != fixed.mac.to_string()) {
        problems.push(problem(format!(
            "Address {} is lent right now to another device ({}); giving it to {} would cut that device off. Choose a free address.",
            fixed.address, holder.mac, fixed.mac
        )));
    }
    if let Some(name) = &fixed.name {
        if before.iter().any(|other| other.name.as_ref() == Some(name)) {
            problems.push(problem(format!("The name {name} is given to two devices.")));
        }
        if seen.router_names.iter().any(|own| own.eq_ignore_ascii_case(name.as_str())) {
            problems.push(problem(format!("{name} is the router's own name; a device cannot have it.")));
        }
        let taken = leases
            .iter()
            .find(|l| l.mac != fixed.mac.to_string() && l.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(name.as_str())));
        if let Some(other) = taken {
            problems.push(problem(format!("Another device ({}) uses the name {name} now; choose another name.", other.mac)));
        }
    }
    problems
}

/// Every option line: on a network this pool serves, one of each kind per
/// network, a gateway inside its own network, within the list's limit.
fn check_options(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let problem = |says: String| Problem::about("options", says);
    let mut problems = Vec::new();
    let most = s.tuning.get(&MOST_OPTIONS);
    if i64::try_from(s.options.len()).unwrap_or(i64::MAX) > most {
        problems.push(problem(format!("At most {most} DHCP options (the parameter Most DHCP options).")));
    }
    let networks = seen.networks();
    for (index, option) in s.options.iter().enumerate() {
        let bridge = option.network.as_str();
        let Some((_, home)) = networks.iter().find(|(b, _)| b == bridge) else {
            let served: Vec<&str> = networks.iter().map(|(b, _)| b.as_str()).collect();
            problems.push(problem(format!(
                "{bridge} is not a network this pool serves ({}); options are given per network's bridge.",
                served.join(", ")
            )));
            continue;
        };
        if s.options[..index].iter().any(|o| o.network == option.network && o.says.word() == option.says.word()) {
            problems.push(problem(format!("{bridge} has two {} lines; write one, with every value in it.", option.says.word())));
        }
        if let options::Says::Router(gateway) = option.says {
            if !usable_in(*home, gateway) {
                problems.push(problem(format!(
                    "The gateway {gateway} is not on {bridge}'s network {home}: a device can only send to a gateway on its own network (RFC 2132, section 3.5)."
                )));
            }
        }
    }
    problems
}

fn draw_page(s: &Settings, seen: &Seen) -> Node<Action> {
    let by = seen.chosen_by.as_ref().map(|who| format!(" (chosen by {who})")).unwrap_or_default();
    let range_now = match seen.range {
        Some((first, last)) => format!("{first} to {last}{by}"),
        None => "unknown".to_string(),
    };
    let lease_now = match seen.lease_seconds {
        Some(seconds) => format!("{seconds} s{by}"),
        None => "unknown".to_string(),
    };
    let lent = seen.leases.as_ref().map_or("unknown".into(), |l| l.len().to_string());
    let rows = vec![
        ("Home network", "LAN subnet", seen.home.map_or("unknown".into(), |h| h.to_string())),
        ("Served on", "interface", seen.bridge.clone().unwrap_or_else(|| "unknown".into())),
        ("Addresses lent", "dynamic range", range_now),
        ("Lent for", "lease time", lease_now),
        ("Lent right now", "active leases", lent),
    ];
    let rows = rows.into_iter().map(|(plain, expert, value)| vec![Node::body(plain), Node::muted(expert), Node::body(value)]).collect();
    let columns = vec![ColumnName::new("what", "setting"), ColumnName::term(), ColumnName::new("now", "value")];
    let mut now = vec![Node::heading("The pool now"), Node::Table { columns, rows }, Node::muted(format!("Read from: {}.", seen.source))];
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    now.push(Node::link("See every device and its address", Action::open("devices")));
    let mut fixed = vec![Node::anchor("fixed"), Node::heading("Fixed addresses")];
    if s.fixed.is_empty() {
        fixed.push(Node::muted("None yet. Every device gets whatever address is free."));
    } else {
        let rows = s
            .fixed
            .iter()
            .map(|f| {
                vec![
                    Node::code(f.mac.to_string()),
                    Node::body(f.address.to_string()),
                    Node::body(f.name.as_ref().map(|n| n.to_string()).unwrap_or_default()),
                ]
            })
            .collect();
        let columns = vec![
            ColumnName::new("device", "MAC address"),
            ColumnName::new("always gets", "IPv4 address"),
            ColumnName::new("name", "host name"),
        ];
        fixed.push(Node::Table { columns, rows });
    }
    Node::column(vec![Node::card(now), others_card(seen), Node::card(fixed), options_card(s)])
}

/// The pools on the other home networks (the guest network, a VLAN's).
fn others_card(seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("networks"), Node::heading("Pools on the other home networks")];
    if seen.others.is_empty() {
        card.push(Node::muted("None: only the home network has a pool. Each network the Home network page makes gets its own."));
        return Node::card(card);
    }
    let rows = seen
        .others
        .iter()
        .map(|o| {
            let by = o.chosen_by.as_ref().map(|who| format!(" (chosen by {who})")).unwrap_or_default();
            let range = o.range.map_or("unknown".to_string(), |(a, b)| format!("{a} to {b}{by}"));
            let lease = o.lease_seconds.map_or("unknown".to_string(), |l| format!("{l} s"));
            let lent = o.leases.as_ref().map_or("unknown".to_string(), |l| l.len().to_string());
            vec![Node::code(o.bridge.clone()), Node::body(o.home.to_string()), Node::body(range), Node::body(lease), Node::body(lent)]
        })
        .collect();
    let columns = vec![
        ColumnName::new("network", "bridge"),
        ColumnName::new("router's address", "subnet"),
        ColumnName::new("addresses lent", "dynamic range"),
        ColumnName::new("lent for", "lease time"),
        ColumnName::new("lent right now", "active leases"),
    ];
    card.push(Node::Table { columns, rows });
    Node::card(card)
}

/// The DHCP options the owner set, per network.
fn options_card(s: &Settings) -> Node<Action> {
    let mut card = vec![Node::anchor("options"), Node::heading("DHCP options")];
    if s.options.is_empty() {
        card.push(Node::muted("None: each network's router names itself as gateway and name server, and nothing else is sent."));
    } else {
        let rows = s
            .options
            .iter()
            .map(|o| vec![Node::code(o.network.to_string()), Node::body(o.says.word()), Node::code(o.dnsmasq_line())])
            .collect();
        let columns = vec![
            ColumnName::new("network", "bridge"),
            ColumnName::new("option", "RFC 2132 option"),
            ColumnName::new("as dnsmasq reads it", "line"),
        ];
        card.push(Node::Table { columns, rows });
    }
    Node::card(card)
}

/// The concept: this job with its ways, best first.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(AddressPool).way(nm_shared::NmShared).way(dnsmasq::Dnsmasq).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(matches!(on_board("pool_size"), Some(Reading::Count(n)) if n > 100), "{:?}", on_board("pool_size"));
        assert!(matches!(on_board("leases_in_use"), Some(Reading::Count(_))));
        assert!(matches!(on_board("pool_full"), Some(Reading::PerMille(_))));
    }

    #[test]
    fn leases_nobody_could_read_are_not_known_never_zero() {
        let seen = Seen { range: "10.77.0.10".parse().ok().zip("10.77.0.254".parse().ok()), ..Seen::default() };
        let metrics = metrics(&seen);
        assert_eq!(metrics[1].reading, Reading::Count(245));
        assert!(matches!(&metrics[0].reading, Reading::Unknown(why) if why.contains("lease file")));
        assert!(matches!(&metrics[2].reading, Reading::Unknown(_)));
    }

    fn seen() -> Seen {
        let lease = |mac: &str, address: &str, name: Option<&str>| Lease {
            expires: 0,
            mac: mac.into(),
            address: address.into(),
            name: name.map(String::from),
        };
        Seen {
            home: Cidr::parse("10.77.0.1/24"),
            router_names: vec!["wick-board".into()],
            leases: Some(vec![
                lease("02:00:00:00:00:0d", "10.77.0.203", Some("pixel-9")),
                lease("00:00:5e:00:53:01", "10.77.0.150", Some("printer")),
            ]),
            ..Seen::default()
        }
    }

    fn with_range(first: &str, last: &str) -> Settings {
        Settings { first: first.parse().ok(), last: last.parse().ok(), ..Settings::default() }
    }

    fn says(problems: &[Problem]) -> String {
        problems.iter().map(|p| p.says.as_str()).collect::<Vec<_>>().join(" | ")
    }

    fn fixed(line: &str) -> Fixed {
        parse_fixed(line).unwrap_or_else(|e| panic!("{line}: {e}"))
    }

    #[test]
    fn a_pool_outside_the_home_network_is_a_problem() {
        assert!(says(&check_settings(&with_range("10.78.0.10", "10.78.0.20"), &seen())).contains("inside the home network 10.77.0.1/24"));
    }

    #[test]
    fn a_pool_holding_the_routers_own_address_is_a_problem() {
        assert!(says(&check_settings(&with_range("10.77.0.1", "10.77.0.50"), &seen())).contains("router's own address 10.77.0.1"));
    }

    #[test]
    fn the_last_address_must_not_come_before_the_first() {
        assert!(says(&check_settings(&with_range("10.77.0.200", "10.77.0.100"), &seen())).contains("not be lower than the first"));
    }

    #[test]
    fn half_a_range_is_a_problem() {
        assert!(says(&check_settings(&with_range("10.77.0.100", ""), &seen())).contains("or leave both empty"));
    }

    #[test]
    fn a_good_range_and_the_default_are_fine() {
        assert!(check_settings(&with_range("10.77.0.100", "10.77.0.200"), &seen()).is_empty());
        assert!(check_settings(&with_range("", ""), &seen()).is_empty());
    }

    #[test]
    fn a_lease_outside_the_sane_range_is_a_problem() {
        let s = Settings { lease_seconds: 60, ..with_range("", "") };
        assert!(says(&check_settings(&s, &seen())).contains("from 120 to 604800 seconds"));
        let s = Settings { lease_seconds: 3600, ..with_range("", "") };
        assert!(check_settings(&s, &seen()).is_empty());
    }

    /// BB-17 (A171): the lease field states the range the job takes: its
    /// largest is the longest lease allowed now, which is taken, and one
    /// more is refused; its help says what lies between 0 and the shortest.
    #[test]
    fn the_lease_field_states_the_longest_lease_the_job_takes() {
        let s = with_range("", "");
        let fields = AddressPool.fields(&s);
        let Some(lease) = fields.iter().find(|f| f.key == "lease_seconds") else { panic!("no lease field") };
        let FieldKind::Number { min, max, .. } = &lease.kind else { panic!("not a number") };
        let longest = s.tuning.get(&LONGEST_LEASE);
        assert_eq!((*min, *max), (0, longest));
        assert!(lease.help.contains(&format!("from {} to {longest}", s.tuning.get(&SHORTEST_LEASE))), "{}", lease.help);
        let at = |seconds: i64| Settings { lease_seconds: u32::try_from(seconds).unwrap_or(0), ..with_range("", "") };
        assert!(check_settings(&at(*max), &seen()).is_empty());
        assert!(!check_settings(&at(*max + 1), &seen()).is_empty());
    }

    #[test]
    fn fixed_addresses_must_be_inside_and_unique() {
        let s = Settings {
            fixed: vec![
                fixed("02:00:00:00:00:0e 10.77.0.50"),
                fixed("02:00:00:00:00:0e 10.77.0.51"),
                fixed("02:00:00:00:00:0f 10.77.0.50"),
                fixed("02:00:00:00:00:10 10.99.0.1"),
            ],
            ..with_range("", "")
        };
        let all = says(&check_settings(&s, &seen()));
        assert!(all.contains("listed twice") && all.contains("given to two devices") && all.contains("10.99.0.1 is not a free address"));
    }

    #[test]
    fn a_fixed_address_another_device_holds_now_is_refused() {
        let s = Settings { fixed: vec![fixed("02:00:00:00:00:0e 10.77.0.203")], ..Settings::default() };
        assert!(says(&check_settings(&s, &seen())).contains("lent right now to another device (02:00:00:00:00:0d)"));
        let own = Settings { fixed: vec![fixed("02:00:00:00:00:0d 10.77.0.203")], ..Settings::default() };
        assert!(check_settings(&own, &seen()).is_empty(), "the device that holds it may keep it");
    }

    #[test]
    fn the_routers_name_and_another_devices_name_are_refused() {
        let s = Settings { fixed: vec![fixed("02:00:00:00:00:0e 10.77.0.50 Wick-Board")], ..Settings::default() };
        assert!(says(&check_settings(&s, &seen())).contains("router's own name"));
        let s = Settings { fixed: vec![fixed("02:00:00:00:00:0e 10.77.0.50 printer")], ..Settings::default() };
        assert!(says(&check_settings(&s, &seen())).contains("uses the name printer now"));
        let s = Settings {
            fixed: vec![fixed("02:00:00:00:00:0e 10.77.0.50 tv"), fixed("02:00:00:00:00:0f 10.77.0.51 tv")],
            ..Settings::default()
        };
        assert!(says(&check_settings(&s, &seen())).contains("given to two devices"));
    }

    #[test]
    fn reserved_names_and_group_macs_are_refused_with_the_line_number() {
        for line in [
            "02:00:00:00:00:0e 10.77.0.50 wpad",
            "02:00:00:00:00:0e 10.77.0.50 localhost",
            "02:00:00:00:00:0e 10.77.0.50 isatap",
            "ff:ff:ff:ff:ff:ff 10.77.0.67",
            "01:00:5e:00:00:01 10.77.0.67",
            "00:00:00:00:00:00 10.77.0.68",
        ] {
            assert!(parse_fixed(line).is_err(), "{line}");
        }
    }

    #[test]
    fn a_fixed_line_with_a_typo_says_which_line() {
        assert!(parse_fixed("02:00:00:00:00:0d 10.77.0.50 printer").is_ok());
        assert!(parse_fixed("02:00:00:00:0d 10.77.0.50").is_err_and(|e| e.contains("not a MAC address")));
        assert!(parse_fixed("02:00:00:00:00:0d 10.77.0.50 bad_name!").is_err_and(|e| e.contains("not a host name")));
        assert!(parse_fixed("02:00:00:00:00:0d 10.77.0.50 x\ndhcp-range=1").is_err());
    }

    #[test]
    fn a_dhcp_host_line_reads_back_what_was_written() {
        let f = fixed("02:00:00:00:00:0d 10.77.0.50 pixel-9");
        assert_eq!(f.dhcp_host(), "02:00:00:00:00:0d,10.77.0.50,pixel-9");
        assert_eq!(Fixed::from_dhcp_host(&f.dhcp_host()), Some(f));
        assert_eq!(Fixed::from_dhcp_host("ff:ff:ff:ff:ff:ff,10.77.0.5"), None);
    }

    #[test]
    fn without_the_home_network_nothing_can_be_checked() {
        assert!(says(&check_settings(&with_range("", ""), &Seen::default())).contains("could not be read"));
    }
}
