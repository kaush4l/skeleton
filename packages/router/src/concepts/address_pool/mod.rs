//! The address pool job: hands each device a free address when it joins.
//!
//! In plain words: every device on the home network needs its own address,
//! like a house number. When a phone joins, it asks "which number may I
//! use?", and the pool lends it a free one for a while (the lease). Some
//! devices, like a printer, should always get the same number: that is a
//! fixed address.
//!
//! This file is the **job**: settings, form, checks and page. One way does
//! it today, [`nm_shared`]: NetworkManager's "shared" mode runs dnsmasq for
//! the home bridge. (Later ways: a standalone dnsmasq, or odhcpd.)
//!
//! Expert terms: a DHCP server (DHCPv4, RFC 2131) with a dynamic range,
//! leases with a lifetime, and static leases (reservations) by MAC address.
//! IPv6 address handout (DHCPv6, RFC 9915; router advertisements) is not
//! part of this page yet.

pub mod nm_shared;

use std::net::{IpAddr, Ipv4Addr};

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Node, Parameter, Problem, Status, Tuning};

use crate::net::{is_host_name, mac_text, parse_mac, Cidr};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "address-pool",
    title: "Address pool",
    expert: "DHCP server (DHCPv4, RFC 2131): range, leases, static leases",
    summary: "Hands each device a free address when it joins, for a while.",
    parameters: &[SHORTEST_LEASE, LONGEST_LEASE, MOST_FIXED],
    guide: include_str!("../../../../../docs/manual/address-pool.md"),
    source: file!(),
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

pub struct AddressPool;

/// What the owner wants. Stored as `address-pool.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The NetworkManager profile of the home network (nm-shared way).
    pub profile: String,
    /// First and last address the pool lends. Both empty: the program's
    /// own default range.
    pub first: String,
    pub last: String,
    /// How long an address is lent. 0: the program's own default.
    pub lease_seconds: u32,
    pub fixed: Vec<Fixed>,
    #[serde(default)]
    pub tuning: Tuning,
}

/// A device that always gets the same address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixed {
    pub mac: String,
    pub address: String,
    /// A host name for it, or empty.
    pub name: String,
}

/// What the machine is doing, as this job sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The router's own address on the home network, with its prefix.
    pub home: Option<Cidr>,
    /// The bridge the pool serves.
    pub bridge: Option<String>,
    /// The range as configured now (both empty: the default).
    pub range: Option<(String, String)>,
    pub lease_seconds: Option<u32>,
    /// The fixed addresses as configured now.
    pub fixed: Vec<Fixed>,
    /// How many addresses are lent right now.
    pub leases: Option<usize>,
    /// Access points that are ports of the bridge (they must be restarted
    /// when the bridge is).
    pub access_points: Vec<String>,
    pub source: String,
    pub notes: Vec<String>,
    /// The nm-shared way's fixed-address file, as read.
    pub fixed_file: Option<String>,
}

impl Job for AddressPool {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let fixed_lines: Vec<String> = s.fixed.iter().map(|f| format!("{} {} {}", f.mac, f.address, f.name).trim().to_string()).collect();
        let most = usize::try_from(s.tuning.get(&MOST_FIXED)).unwrap_or(0);
        let mut fields = vec![
            Field::new(
                "first",
                "First address to lend",
                "dynamic range start",
                "Leave both empty for the program's own range.",
                FieldKind::Text { max_len: 15 },
                &s.first,
            ),
            Field::new(
                "last",
                "Last address to lend",
                "dynamic range end",
                "Must not be lower than the first, and must leave out the router's own address.",
                FieldKind::Text { max_len: 15 },
                &s.last,
            ),
            Field::new(
                "lease_seconds",
                "How long an address is lent",
                "lease time",
                "0 means the program's own default. One hour (3600) suits most homes.",
                FieldKind::Number { min: 0, max: LONGEST_LEASE.max, unit: "seconds".into() },
                s.lease_seconds.to_string(),
            ),
            Field::new(
                "fixed",
                "Fixed addresses",
                "static leases (dhcp-host)",
                "One device per line: its hardware (MAC) address, the address it should always get, and a name if you like.",
                FieldKind::Lines { example: "02:00:00:00:00:0d 10.77.0.50 printer".into(), max_lines: most },
                fixed_lines.join("\n"),
            ),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(first) = changes.get("first") {
            s.first = first.trim().to_string();
        }
        if let Some(last) = changes.get("last") {
            s.last = last.trim().to_string();
        }
        if let Some(lease) = changes.get("lease_seconds").and_then(|v| v.parse().ok()) {
            s.lease_seconds = lease;
        }
        if let Some(lines) = changes.get("fixed") {
            s.fixed.clear();
            for (number, line) in lines.lines().enumerate() {
                match parse_fixed(line) {
                    Ok(fixed) => s.fixed.push(fixed),
                    Err(why) => problems.push(Problem::about("fixed", format!("Line {}: {why}", number + 1))),
                }
            }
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

/// `02:00:00:00:00:0d 10.77.0.50 printer`: MAC, address, optional name.
fn parse_fixed(line: &str) -> Result<Fixed, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let (mac, address, name) = match words.as_slice() {
        [mac, address] => (mac, address, ""),
        [mac, address, name] => (mac, address, *name),
        _ => return Err("write a MAC address, an address and (if you like) a name, separated by spaces.".into()),
    };
    let mac = parse_mac(mac).ok_or_else(|| format!("\"{mac}\" is not a MAC address like 02:00:00:00:00:0d."))?;
    let address: Ipv4Addr = address.parse().map_err(|_| format!("\"{address}\" is not an IPv4 address like 10.77.0.50."))?;
    if !name.is_empty() && !is_host_name(name) {
        return Err(format!("\"{name}\" is not a host name (letters, digits and -, up to 63)."));
    }
    Ok(Fixed { mac: mac_text(mac), address: address.to_string(), name: name.to_string() })
}

fn check(s: &Settings, seen: &Seen) -> Vec<Problem> {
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
    match (s.first.is_empty(), s.last.is_empty()) {
        (true, true) => {}
        (false, false) => match (s.first.parse::<Ipv4Addr>(), s.last.parse::<Ipv4Addr>()) {
            (Ok(first), Ok(last)) => {
                let (first, last) = (u32::from(first), u32::from(last));
                if !home.contains(IpAddr::from(Ipv4Addr::from(first))) || !home.contains(IpAddr::from(Ipv4Addr::from(last))) {
                    problems.push(Problem::about("first", format!("The pool must be inside the home network {home}.")));
                } else if first > last {
                    problems.push(Problem::about("last", "The last address must not be lower than the first."));
                } else if first <= router && router <= last {
                    problems.push(Problem::about(
                        "first",
                        format!("The pool must leave out the router's own address {}.", Ipv4Addr::from(router)),
                    ));
                } else if !usable(first) || !usable(last) {
                    problems.push(Problem::about("first", "The pool cannot use the network's first or last address."));
                }
            }
            _ => problems.push(Problem::about("first", "Write the first and last addresses like 10.77.0.100.")),
        },
        _ => problems.push(Problem::about("first", "Give both the first and the last address, or leave both empty.")),
    }
    let (shortest, longest) = (s.tuning.get(&SHORTEST_LEASE), s.tuning.get(&LONGEST_LEASE));
    let lease = i64::from(s.lease_seconds);
    if lease != 0 && (lease < shortest || lease > longest) {
        problems.push(Problem::about("lease_seconds", format!("A lease must be 0 (the default) or from {shortest} to {longest} seconds.")));
    }
    for (index, fixed) in s.fixed.iter().enumerate() {
        let address = fixed.address.parse::<Ipv4Addr>().map(u32::from).unwrap_or(0);
        if !home.contains(IpAddr::from(Ipv4Addr::from(address))) || !usable(address) {
            problems.push(Problem::about(
                "fixed",
                format!("Fixed address {} is not a free address inside the home network {home}.", fixed.address),
            ));
        }
        if s.fixed[..index].iter().any(|other| other.mac == fixed.mac) {
            problems.push(Problem::about("fixed", format!("{} is listed twice.", fixed.mac)));
        }
        if s.fixed[..index].iter().any(|other| other.address == fixed.address) {
            problems.push(Problem::about("fixed", format!("Address {} is given to two devices.", fixed.address)));
        }
    }
    problems
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let range_now = match &seen.range {
        Some((first, last)) if first.is_empty() && last.is_empty() => "the program's own default".to_string(),
        Some((first, last)) => format!("{first} to {last}"),
        None => "unknown".to_string(),
    };
    let lease_now = match seen.lease_seconds {
        Some(0) => "the program's own default".to_string(),
        Some(seconds) => format!("{seconds} s"),
        None => "unknown".to_string(),
    };
    let rows = vec![
        ("Home network", "LAN subnet", seen.home.map_or("unknown".into(), |h| h.to_string())),
        ("Served on", "interface", seen.bridge.clone().unwrap_or_else(|| "unknown".into())),
        ("Addresses lent", "dynamic range", range_now),
        ("Lent for", "lease time", lease_now),
        ("Lent right now", "active leases", seen.leases.map_or("unknown".into(), |n| n.to_string())),
    ];
    let rows = rows.into_iter().map(|(plain, expert, value)| vec![Node::body(plain), Node::muted(expert), Node::body(value)]).collect();
    let columns = vec![ColumnName::new("what", "setting"), ColumnName::new("expert term", "term"), ColumnName::new("now", "value")];
    let mut now = vec![Node::heading("The pool now"), Node::Table { columns, rows }, Node::muted(format!("Read from: {}.", seen.source))];
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    now.push(Node::link("See every device and its address", Action::open("devices")));
    let mut fixed = vec![Node::heading("Fixed addresses")];
    if s.fixed.is_empty() {
        fixed.push(Node::muted("None yet. Every device gets whatever address is free."));
    } else {
        let rows =
            s.fixed.iter().map(|f| vec![Node::code(f.mac.clone()), Node::body(f.address.clone()), Node::body(f.name.clone())]).collect();
        let columns = vec![
            ColumnName::new("device", "MAC address"),
            ColumnName::new("always gets", "IPv4 address"),
            ColumnName::new("name", "host name"),
        ];
        fixed.push(Node::Table { columns, rows });
    }
    Node::column(vec![Node::card(now), Node::card(fixed)])
}

/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(AddressPool, vec![Box::new(nm_shared::NmShared)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen() -> Seen {
        Seen { home: Cidr::parse("10.77.0.1/24"), ..Seen::default() }
    }

    fn with_range(first: &str, last: &str) -> Settings {
        Settings { profile: "wick-lan".into(), first: first.into(), last: last.into(), ..Settings::default() }
    }

    fn says(problems: &[Problem]) -> String {
        problems.iter().map(|p| p.says.as_str()).collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn a_pool_outside_the_home_network_is_a_problem() {
        assert!(says(&check(&with_range("10.78.0.10", "10.78.0.20"), &seen())).contains("inside the home network 10.77.0.1/24"));
    }

    #[test]
    fn a_pool_holding_the_routers_own_address_is_a_problem() {
        assert!(says(&check(&with_range("10.77.0.1", "10.77.0.50"), &seen())).contains("router's own address 10.77.0.1"));
    }

    #[test]
    fn the_last_address_must_not_come_before_the_first() {
        assert!(says(&check(&with_range("10.77.0.200", "10.77.0.100"), &seen())).contains("not be lower than the first"));
    }

    #[test]
    fn half_a_range_is_a_problem() {
        assert!(says(&check(&with_range("10.77.0.100", ""), &seen())).contains("or leave both empty"));
    }

    #[test]
    fn a_good_range_and_the_default_are_fine() {
        assert!(check(&with_range("10.77.0.100", "10.77.0.200"), &seen()).is_empty());
        assert!(check(&with_range("", ""), &seen()).is_empty());
    }

    #[test]
    fn a_lease_outside_the_sane_range_is_a_problem() {
        let s = Settings { lease_seconds: 60, ..with_range("", "") };
        assert!(says(&check(&s, &seen())).contains("from 120 to 604800 seconds"));
        let s = Settings { lease_seconds: 3600, ..with_range("", "") };
        assert!(check(&s, &seen()).is_empty());
    }

    #[test]
    fn fixed_addresses_must_be_inside_and_unique() {
        let fixed = |mac: &str, address: &str| Fixed { mac: mac.into(), address: address.into(), name: String::new() };
        let s = Settings {
            fixed: vec![
                fixed("02:00:00:00:00:0d", "10.77.0.50"),
                fixed("02:00:00:00:00:0d", "10.77.0.51"),
                fixed("02:00:00:00:00:0e", "10.77.0.50"),
                fixed("02:00:00:00:00:0f", "10.99.0.1"),
            ],
            ..with_range("", "")
        };
        let all = says(&check(&s, &seen()));
        assert!(all.contains("listed twice") && all.contains("given to two devices") && all.contains("10.99.0.1 is not a free address"));
    }

    #[test]
    fn a_fixed_line_with_a_typo_says_which_line() {
        assert!(parse_fixed("02:00:00:00:00:0d 10.77.0.50 printer").is_ok());
        assert!(parse_fixed("02:00:00:00:0d 10.77.0.50").is_err_and(|e| e.contains("not a MAC address")));
        assert!(parse_fixed("02:00:00:00:00:0d 10.77.0.50 bad_name!").is_err_and(|e| e.contains("not a host name")));
        assert!(parse_fixed("02:00:00:00:00:0d 10.77.0.50 x\ndhcp-range=1").is_err());
    }

    #[test]
    fn without_the_home_network_nothing_can_be_checked() {
        assert!(says(&check(&with_range("", ""), &Seen::default())).contains("could not be read"));
    }
}
