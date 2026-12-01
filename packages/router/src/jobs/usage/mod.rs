//! The usage job: how much each connection and each device sent and
//! received.
//!
//! In plain words: "who used all the internet?" Every connection of the
//! router (the uplink, the home bridge, the Wi-Fi) has a counter that goes
//! up with every byte, like a water meter, since the router started. Those
//! counters cost nothing to read. Counting each home device separately
//! takes a small table in the firewall that keeps one counter per device
//! address; the router fills it in as traffic passes.
//!
//! The numbers are good estimates of what went through the router. They do
//! not see traffic that stays between two devices at home, they start again
//! from zero when the router restarts (or when the per-device table is
//! loaded again), and a phone that makes up a new hardware address shows up
//! as a new device.
//!
//! Per-device counts are personal: who used how much, and when. wick keeps
//! them only in the router's memory (the kernel's counters), never in a
//! file, and keeps no history (`docs/standard.md` K-01, K-02).
//!
//! This file is the **job**: settings, form, checks and page. Two ways do
//! it, each in its own file:
//!
//! - [`nft_counters`]: per-connection counters, plus one counter per device
//!   in wick's own table `table inet wick_usage` (a dynamic set of
//!   addresses with a counter on each);
//! - [`link_counters`]: per-connection counters only (`ip -j -s link`);
//!   nothing to load, nothing per device.
//!
//! Expert terms: interface statistics (`stats64` in `ip -j -s link`, the
//! same numbers as `/proc/net/dev`), nftables per-element counters in a
//! dynamic set (`update @set { ip saddr counter }`), the neighbour table to
//! join a device's IPv4 and IPv6 addresses to its MAC address.

pub mod link_counters;
pub mod nft_counters;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Node, Parameter, Problem, Status, Tuning};

use crate::firewall::{amount, names_text, parse_names};
use crate::net::IfName;
use crate::programs::ip::LinkStats;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "usage",
    title: "Usage",
    expert: "Bandwidth accounting: interface counters, per-device nftables set counters",
    summary: "How much each device or link sent and received.",
    parameters: &[MOST_DEVICES],
    guide: include_str!("../../../../../docs/manual/usage.md"),
    source: file!(),
    wickd: wick_core::FromWickd {
        at_restart: wick_core::AtRestart::FirewallTable { table_file: nft_counters::TABLE.file },
        ..wick_core::FromWickd::NOTHING
    },
};

pub const MOST_DEVICES: Parameter = Parameter {
    key: "most_devices_counted",
    label: "Most device addresses counted",
    help: "How many device addresses the per-device table holds (IPv4 and IPv6 each). A device with several addresses takes several places; once full, new addresses are not counted.",
    unit: "addresses",
    default: 1_024,
    min: 16,
    max: 65_536,
};

/// The longest list of network names the form takes.
const NAMES_TEXT_MOST: usize = 256;

pub struct Usage;

/// What the owner wants. Stored as `usage.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Keep one counter per device.
    pub count_devices: bool,
    /// The home networks whose devices are counted.
    pub networks: Vec<IfName>,
    #[serde(default)]
    pub tuning: Tuning,
}

/// One connection's counters since it came up.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinkUse {
    pub name: String,
    pub received: u64,
    pub sent: u64,
    /// The bridge it is a port of, if any.
    pub bridge: Option<String>,
}

/// One device's counters, from the per-device table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceUse {
    /// Its hardware address, when the neighbour table knows it.
    pub mac: Option<String>,
    pub addresses: Vec<String>,
    /// Bytes it sent out through the router.
    pub sent: u64,
    /// Bytes the router passed to it.
    pub received: u64,
}

/// What the machine is doing, as this job sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub links: Vec<LinkUse>,
    pub uplinks_now: Vec<String>,
    pub devices: Vec<DeviceUse>,
    /// The per-device table is loaded.
    pub counting: bool,
    pub drift: Option<String>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Job for Usage {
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
                "count_devices",
                "Count each device",
                "per-device counters (nftables dynamic sets)",
                "On: the router keeps one counter per device address, in its memory only. Who used how much is personal: turn it on only if the household agrees.",
                FieldKind::Toggle,
                if s.count_devices { "on" } else { "off" },
            ),
            Field::new(
                "networks",
                "Counted networks",
                "interfaces whose forwarded traffic is counted per address",
                "The home networks whose devices are counted, by connection name, separated by spaces (br-wick).",
                FieldKind::Text { max_len: NAMES_TEXT_MOST },
                names_text(&s.networks),
            ),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(value) = changes.get("count_devices") {
            s.count_devices = value == "on";
        }
        if let Some(text) = changes.get("networks") {
            match parse_names(text) {
                Ok(names) => s.networks = names,
                Err(why) => problems.push(Problem::about("networks", why)),
            }
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, s: &Settings, seen: &Seen) -> Vec<Problem> {
        let mut problems = Vec::new();
        if s.count_devices && s.networks.is_empty() {
            problems.push(Problem::about("networks", "Name at least one home network whose devices to count, or turn counting off."));
        }
        for name in &s.networks {
            if seen.uplinks_now.iter().any(|u| u == name.as_str()) {
                problems.push(Problem::about(
                    "networks",
                    format!("{name} is the uplink; count the home networks, whose devices the uplink's traffic belongs to."),
                ));
            }
        }
        problems
    }

    fn check_file(&self, s: &Settings) -> Vec<Problem> {
        s.tuning.check(ABOUT.parameters)
    }
}

/// The links as this job shows them: every interface but loopback.
pub fn links_from(stats: &[LinkStats]) -> Vec<LinkUse> {
    stats
        .iter()
        .filter(|l| l.ifname != "lo")
        .map(|l| {
            let counts = l.stats64.clone().unwrap_or_default();
            LinkUse { name: l.ifname.clone(), received: counts.rx.bytes, sent: counts.tx.bytes, bridge: l.master.clone() }
        })
        .collect()
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut links = vec![Node::anchor("now"), Node::anchor("connections"), Node::heading("Each connection, since it came up")];
    let rows = seen
        .links
        .iter()
        .map(|l| {
            let mut name = vec![Node::code(l.name.clone())];
            if seen.uplinks_now.contains(&l.name) {
                name.push(Node::badge("uplink", Status::Neutral));
            }
            if let Some(bridge) = &l.bridge {
                name.push(Node::muted(format!("in {bridge}")));
            }
            vec![Node::row(name), Node::body(amount(l.received)), Node::body(amount(l.sent))]
        })
        .collect();
    let columns =
        vec![ColumnName::new("connection", "interface"), ColumnName::new("received", "rx bytes"), ColumnName::new("sent", "tx bytes")];
    links.push(Node::Table { columns, rows });
    links.push(Node::muted(
        "On the uplink, received is what the home downloaded and sent what it uploaded. Counters start at zero when the router starts.",
    ));
    links.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        links.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let mut devices = vec![Node::anchor("per-device"), Node::heading("Each device")];
    match (s.count_devices, seen.counting) {
        (false, false) => devices
            .push(Node::muted("Not counted. Turn on \"Count each device\" to keep one counter per device, in the router's memory only.")),
        (true, false) => devices.push(Node::badge("on in the settings, but the counting table is not loaded", Status::Warning)),
        (_, true) if seen.devices.is_empty() => devices.push(Node::muted("Counting; nothing has passed yet.")),
        (_, true) => {
            let rows = seen
                .devices
                .iter()
                .map(|d| {
                    vec![
                        Node::code(d.mac.clone().unwrap_or_else(|| "(not in the neighbour table)".into())),
                        Node::body(d.addresses.join(", ")),
                        Node::body(amount(d.received)),
                        Node::body(amount(d.sent)),
                    ]
                })
                .collect();
            let columns = vec![
                ColumnName::new("device", "MAC address"),
                ColumnName::new("addresses", "IPv4 and IPv6"),
                ColumnName::new("received", "bytes to it"),
                ColumnName::new("sent", "bytes from it"),
            ];
            devices.push(Node::Table { columns, rows });
        }
    }
    if let Some(drift) = &seen.drift {
        devices.push(Node::row(vec![Node::badge("changed by hand", Status::Warning), Node::body(drift.clone())]));
    }
    devices.push(Node::muted(
        "Traffic between two devices at home is not counted (it never passes the router's forwarding). A phone with a new private hardware address counts as a new device.",
    ));
    devices.push(Node::link("See every device and its name", Action::open("devices")));
    let later = vec![
        Node::heading("Not yet"),
        Node::anchor("history"),
        Node::anchor("settings"),
        Node::body("History by day and month, and a period that starts on a chosen day: later (wick keeps nothing on disk for it today; per-device history is personal data)."),
        Node::body("Per-connection-flow counting (the nlbwmon model) and the live rate: later."),
    ];
    Node::column(vec![Node::card(links), Node::card(devices), Node::card(later)])
}

/// The concept: this job with its ways, best first.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Usage).way(nft_counters::NftCounters).way(link_counters::LinkCounters).build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::{fixture, ip};

    #[test]
    fn the_boards_links_are_counted_without_loopback() {
        let links = links_from(&ip::parse_link_stats(&fixture("ip-link-stats.json")).unwrap_or_default());
        assert!(links.iter().all(|l| l.name != "lo"));
        let uplink = links.iter().find(|l| l.name == "wlx020000000a90");
        assert_eq!(uplink.map(|l| (l.received, l.sent)), Some((750_359_410, 76_391_348)));
    }

    #[test]
    fn counting_with_no_network_or_the_uplink_is_a_problem() {
        let s = Settings { count_devices: true, ..Settings::default() };
        assert!(Usage.check(&s, &Seen::default())[0].says.contains("at least one home network"));
        let s = Settings { count_devices: true, networks: parse_names("wlx020000000a90").unwrap_or_default(), ..Settings::default() };
        let seen = Seen { uplinks_now: vec!["wlx020000000a90".into()], ..Seen::default() };
        assert!(Usage.check(&s, &seen)[0].says.contains("is the uplink"));
    }

    #[test]
    fn the_page_marks_the_uplink_and_says_what_is_not_counted() {
        let seen = Seen {
            links: vec![LinkUse { name: "wlx020000000a90".into(), received: 750_359_410, sent: 76_391_348, bridge: None }],
            uplinks_now: vec!["wlx020000000a90".into()],
            ..Seen::default()
        };
        let text = page(&Settings::default(), &seen).labels().join("\n");
        assert!(text.contains("uplink") && text.contains("750.4 MB") && text.contains("76.4 MB"));
        assert!(text.contains("Not counted"));
    }
}
