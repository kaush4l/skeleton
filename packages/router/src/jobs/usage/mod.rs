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
//! file (`docs/standard.md` K-01, K-02).
//!
//! Three more parts, the same for both ways (parity.md 3.3 rows 91, 92):
//!
//! - **History by month** (per connection, never per device): a snapshot
//!   of every connection's counters is added to `/var/lib/wick/usage/history`
//!   when the owner asks ("Add the counters to the history now"), usually
//!   by a timetable line each night. The plan runs
//!   `wickd usage-snapshot <months>`, which keeps the "Months of history
//!   kept" parameter's worth and forgets older lines. Its words are the same
//!   every night, so the line's approval fits every time (A49). The page
//!   adds up each month from the differences between snapshots; a counter
//!   that went down (the router restarted) counts from zero.
//! - **The connection table**: how full the kernel's connection tracking
//!   table is (anyone may read the two numbers), and, only when the owner
//!   turns on "Show the connection list", the conversations in it
//!   (`/proc/net/nf_conntrack`, root only, through the helper). Who talks
//!   to where is personal too: it is off until the owner turns it on, and
//!   never stored.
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
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use wick_core::{Answer, Answers, Look, Step};

use crate::firewall::{amount, names_text, parse_names};
use crate::net::IfName;
use crate::programs::conntrack::{self, Connection};
use crate::programs::ip::LinkStats;
use crate::programs::wickd::{self, Sample};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "usage",
    title: "Usage",
    expert: "Bandwidth accounting: interface counters, per-device nftables set counters",
    summary: "How much each device or link sent and received.",
    parameters: &[MOST_DEVICES, IPV6_FORGOTTEN_AFTER, HISTORY_MONTHS, MOST_CONNECTIONS],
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
    help: "How many device addresses the per-device table holds (IPv4 and IPv6 each). A device with several addresses takes several places; once full, new addresses are not counted (the page says so) and nobody's traffic is stopped.",
    unit: "addresses",
    default: 1_024,
    min: 16,
    max: 65_536,
};

/// Devices make a new temporary IPv6 address every day (RFC 8981), so the
/// IPv6 sets forget an address that has been silent this long (NET-30).
pub const IPV6_FORGOTTEN_AFTER: Parameter = Parameter {
    key: "ipv6_forgotten_after_hours",
    label: "Forget a silent IPv6 address after",
    help: "Phones and laptops make a new private IPv6 address every day. An IPv6 address that has sent and received nothing for this long leaves the per-device table, and its count with it, so new addresses always find a place. IPv4 addresses are kept.",
    unit: "hours",
    default: 24,
    min: 1,
    max: 720,
};

pub const HISTORY_MONTHS: Parameter = Parameter {
    key: "history_months",
    label: "Months of history kept",
    help: "How many months of the connections' counters the history keeps; each snapshot forgets what is older.",
    unit: "months",
    default: 13,
    min: 1,
    max: 120,
};

pub const MOST_CONNECTIONS: Parameter = Parameter {
    key: "most_connections_listed",
    label: "Most connections listed",
    help: "The connection list shows at most this many conversations, so a busy router still shows a short page.",
    unit: "connections",
    default: 200,
    min: 10,
    max: 5_000,
};

/// The timetable line the page suggests for a nightly snapshot.
pub const NIGHTLY_LINE: &str = "usage-day daily 23:55 usage snapshot=on";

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
    /// Show the conversations passing the router now (conntrack).
    #[serde(default)]
    pub list_connections: bool,
    /// Add the counters to the history now. A request: never stored.
    #[serde(skip)]
    pub snapshot: bool,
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
    /// The per-device sets that hold as many addresses as they may: a new
    /// address there is not counted (NET-30).
    pub full: Vec<String>,
    pub drift: Option<String>,
    /// The connection table: entries now, and its limit.
    pub tracked: Option<(u64, u64)>,
    /// The conversations in it, when the owner asked for the list.
    pub conversations: Option<Vec<Connection>>,
    /// The connections' counters at each snapshot, oldest first.
    pub history: Vec<Sample>,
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
            Field::new(
                "list_connections",
                "Show the connection list",
                "conntrack entries (/proc/net/nf_conntrack)",
                "On: this page lists every conversation passing the router now: which device talks to which address. It is personal, so it is off until you turn it on; nothing is stored. Changing it is high impact, so an agent's change waits for your approval.",
                FieldKind::Toggle,
                if s.list_connections { "on" } else { "off" },
            )
            // Personal data: an advanced field, so changing it is high
            // impact and an agent cannot turn it on by itself and then read
            // who talks to whom (round-3 judging WB3-08, docs/standard.md K-02).
            .advanced(),
            Field::new(
                "snapshot",
                "Add the counters to the history now",
                "wickd usage-snapshot (never stored)",
                "Adds every connection's counters to the monthly history once. A timetable line on the Schedules page can do it each night.",
                FieldKind::Toggle,
                "off",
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
        if let Some(value) = changes.get("list_connections") {
            s.list_connections = value == "on";
        }
        if let Some(value) = changes.get("snapshot") {
            s.snapshot = value == "on";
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

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(seen)
    }
}

/// The numbers usage measures now: bytes in and out through the uplinks,
/// the devices counted and the most one used, and how full the kernel's
/// conversation table is. Counters nobody could read are not known.
fn metrics(seen: &Seen) -> Vec<Metric> {
    let no_links = || Reading::Unknown("the link counters could not be read".into());
    let uplinks: Vec<&LinkUse> = seen.links.iter().filter(|l| seen.uplinks_now.contains(&l.name)).collect();
    let through_uplinks = |bytes: fn(&LinkUse) -> u64| {
        if seen.links.is_empty() {
            no_links()
        } else if uplinks.is_empty() {
            Reading::Unknown("no road to the internet was found, so no link is the uplink".into())
        } else {
            Reading::Bytes(uplinks.iter().map(|l| bytes(l)).sum())
        }
    };
    let devices = if seen.counting {
        Reading::Count(u64::try_from(seen.devices.len()).unwrap_or(u64::MAX))
    } else {
        Reading::State { words: "not counting: the per-device table is not loaded".into(), good: None }
    };
    let most = match seen.devices.iter().map(|d| d.sent.saturating_add(d.received)).max() {
        Some(bytes) if seen.counting => Reading::Bytes(bytes),
        _ => Reading::State { words: "no device counted".into(), good: None },
    };
    let no_table = || Reading::Unknown("the kernel's conversation table could not be read".into());
    let (tracked, full) = match seen.tracked {
        Some((now, limit)) if limit > 0 => {
            (Reading::Count(now), Reading::PerMille(u16::try_from((now.saturating_mul(1000) / limit).min(1000)).unwrap_or(1000)))
        }
        Some((now, _)) => (Reading::Count(now), Reading::Unknown("the table's limit was not read".into())),
        None => (no_table(), no_table()),
    };
    vec![
        Metric::new(
            "uplink_received",
            "Received through the uplink",
            "WAN rx bytes (since the link came up)",
            through_uplinks(|l| l.received),
        ),
        Metric::new("uplink_sent", "Sent through the uplink", "WAN tx bytes (since the link came up)", through_uplinks(|l| l.sent)),
        Metric::new("devices_counted", "Devices counted", "hosts in the per-device counter table", devices),
        Metric::new("most_by_one_device", "Most used by one device", "largest per-host byte count (in and out)", most),
        Metric::new("conversations", "Conversations now", "conntrack entries", tracked),
        Metric::new("conversation_table_full", "How full the conversation table is", "conntrack entries over nf_conntrack_max", full),
    ]
}

/// What both ways ask besides their own: the connection table's fill and
/// limit, the history, and the list when the owner asked for it.
pub fn more_looks(s: &Settings) -> Vec<Look> {
    let mut looks = vec![conntrack::count(), conntrack::max(), Look::file(wickd::HISTORY_FILE)];
    if s.list_connections {
        looks.push(conntrack::list());
    }
    looks
}

/// The answers to [`more_looks`], into the job's facts.
pub fn see_more(seen: &mut Seen, s: &Settings, answers: &Answers) {
    let number = |look: &Look| answers.text(look).and_then(conntrack::parse_number);
    seen.tracked = number(&conntrack::count()).zip(number(&conntrack::max()));
    if s.list_connections {
        let most = usize::try_from(s.tuning.get(&MOST_CONNECTIONS)).unwrap_or(0);
        match answers.get(&conntrack::list()) {
            Some(Answer::Text(text)) => seen.conversations = Some(conntrack::parse_list(text, most)),
            Some(Answer::Failed(why)) => seen.notes.push(format!("The connection list could not be read: {why}")),
            _ => seen.notes.push("The connection list is not there (the kernel tracks no connections).".into()),
        }
    }
    match answers.get(&Look::file(wickd::HISTORY_FILE)) {
        Some(Answer::Text(text)) => seen.history = wickd::parse_history(text),
        Some(Answer::Failed(why)) => seen.notes.push(format!("The history could not be read: {why}")),
        _ => {}
    }
}

/// The snapshot step, when the owner (or a timetable line) asked for one.
/// The same words every time, so a schedule's approval fits each night.
pub fn snapshot_step(s: &Settings) -> Option<Step> {
    let months = u32::try_from(s.tuning.get(&HISTORY_MONTHS)).unwrap_or(1);
    s.snapshot.then(|| {
        Step::new(format!("Add every connection's counters to the history (keeping {months} months)"))
            .run(wickd::snapshot_command(months))
            .notice("Nothing anyone uses changes; the history file gains one line per connection.")
    })
}

/// One month's traffic on one connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonthUse {
    /// `2026-12` (UTC).
    pub month: String,
    pub interface: String,
    pub received: u64,
    pub sent: u64,
}

/// Each month's traffic per connection, newest month first, from the
/// differences between snapshots. A counter that went down started again
/// (the router or the connection restarted): what it shows now is counted
/// from zero. The first snapshot of a connection only sets where it starts.
pub fn months(history: &[Sample]) -> Vec<MonthUse> {
    let mut sorted: Vec<&Sample> = history.iter().collect();
    sorted.sort_by(|a, b| (&a.interface, a.at).cmp(&(&b.interface, b.at)));
    let mut totals: std::collections::BTreeMap<(String, String), (u64, u64)> = std::collections::BTreeMap::new();
    for pair in sorted.windows(2) {
        let (before, after) = (pair[0], pair[1]);
        if before.interface != after.interface {
            continue;
        }
        let grew = |old: u64, new: u64| if new >= old { new - old } else { new };
        let month = month_of(after.at);
        let entry = totals.entry((month, after.interface.clone())).or_default();
        entry.0 = entry.0.saturating_add(grew(before.received, after.received));
        entry.1 = entry.1.saturating_add(grew(before.sent, after.sent));
    }
    let mut rows: Vec<MonthUse> = totals
        .into_iter()
        .filter(|(_, (received, sent))| received + sent > 0)
        .map(|((month, interface), (received, sent))| MonthUse { month, interface, received, sent })
        .collect();
    rows.sort_by(|a, b| b.month.cmp(&a.month).then(a.interface.cmp(&b.interface)));
    rows
}

/// `2026-12` for a time in seconds since 1970 (UTC).
fn month_of(at: u64) -> String {
    let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(at);
    crate::journal::utc_timestamp(when).chars().take(7).collect()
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
    // wickd's own page (server/src/graphs.rs): no job draws pictures.
    links.push(Node::Markdown {
        text: "[Watch each connection's speed live](/graphs) (a graph that reloads itself every few seconds)".into(),
    });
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
    for words in &seen.full {
        let most = s.tuning.get(&MOST_DEVICES);
        devices.push(Node::row(vec![
            Node::badge("full", Status::Warning),
            Node::body(format!("The table of {words} is full ({most} addresses): a new address there is not counted until an old one leaves. Nobody's traffic is stopped. Raise \"{}\" under Advanced details.", MOST_DEVICES.label)),
        ]));
    }
    devices.push(Node::muted(
        "Traffic between two devices at home is not counted (it never passes the router's forwarding). A phone with a new private hardware address counts as a new device.",
    ));
    devices.push(Node::link("See every device and its name", Action::open("devices")));
    Node::column(vec![Node::card(links), Node::card(devices), history_card(seen), table_card(s, seen)])
}

/// Traffic by month, per connection (parity.md 3.3 row 91).
fn history_card(seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("history"), Node::anchor("settings"), Node::heading("Traffic by month")];
    let rows: Vec<Vec<Node<Action>>> = months(&seen.history)
        .into_iter()
        .map(|m| {
            let mut name = vec![Node::code(m.interface.clone())];
            if seen.uplinks_now.contains(&m.interface) {
                name.push(Node::badge("uplink", Status::Neutral));
            }
            vec![Node::body(m.month), Node::row(name), Node::body(amount(m.received)), Node::body(amount(m.sent))]
        })
        .collect();
    if rows.is_empty() {
        card.push(Node::muted("No history yet: it needs two snapshots of the counters, a day apart."));
    } else {
        let columns = vec![
            ColumnName::new("month", "UTC"),
            ColumnName::new("connection", "interface"),
            ColumnName::new("received", "rx bytes"),
            ColumnName::new("sent", "tx bytes"),
        ];
        card.push(Node::Table { columns, rows });
    }
    if let Some(last) = seen.history.iter().map(|s| s.at).max() {
        card.push(Node::muted(format!("Last snapshot: {}.", stamp(last))));
    }
    card.push(Node::body(
        "Each snapshot adds every connection's counters to the history; each month is the sum of the differences. Per connection only, never per device.",
    ));
    card.push(Node::button("Take a snapshot every night (Schedules)", Action::suggest("schedules", "entries", NIGHTLY_LINE), false));
    Node::card(card)
}

/// A time in seconds since 1970, as the journal writes it.
fn stamp(at: u64) -> String {
    crate::journal::utc_timestamp(std::time::UNIX_EPOCH + std::time::Duration::from_secs(at))
}

/// The connection tracking table: how full, and the list when asked (parity.md 3.3 row 92).
fn table_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("conntrack"), Node::heading("Conversations through the router now")];
    card.push(match seen.tracked {
        Some((now, most)) => Node::body(format!(
            "{now} of at most {most} (the kernel's connection tracking table). When it is full, new conversations are refused."
        )),
        None => Node::muted("How full the connection table is could not be read."),
    });
    match &seen.conversations {
        None => card.push(Node::muted(
            "The list is off. Turn on \"Show the connection list\" to see which device talks to which address; nothing is stored.",
        )),
        Some(list) if list.is_empty() => card.push(Node::muted("No conversations right now.")),
        Some(list) => {
            let port = |p: Option<u16>| p.map_or(String::new(), |p| format!(" port {p}"));
            let rows = list
                .iter()
                .map(|c| {
                    vec![
                        Node::body(c.protocol.clone()),
                        Node::code(format!("{}{}", c.from, port(c.from_port))),
                        Node::code(format!("{}{}", c.to, port(c.to_port))),
                        Node::muted(c.state.clone().unwrap_or_default()),
                        Node::muted(c.bytes.map_or("-".to_string(), amount)),
                    ]
                })
                .collect();
            let columns = vec![
                ColumnName::new("kind", "protocol"),
                ColumnName::new("from", "original source"),
                ColumnName::new("to", "original destination"),
                ColumnName::new("state", "TCP state"),
                ColumnName::new("sent", "bytes (when accounting is on)"),
            ];
            card.push(Node::Table { columns, rows });
            let most = usize::try_from(s.tuning.get(&MOST_CONNECTIONS)).unwrap_or(0);
            if list.len() >= most {
                card.push(Node::muted(format!("Only the first {most} are listed (\"Most connections listed\").")));
            }
        }
    }
    Node::card(card)
}

/// The concept: this job with its ways, best first.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Usage).way(nft_counters::NftCounters).way(link_counters::LinkCounters).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(matches!(on_board("uplink_received"), Some(Reading::Bytes(n)) if n > 0), "{:?}", on_board("uplink_received"));
        assert!(matches!(on_board("uplink_sent"), Some(Reading::Bytes(n)) if n > 0));
    }

    #[test]
    fn counters_nobody_could_read_are_not_known_never_zero() {
        let metrics = metrics(&Seen::default());
        for id in ["uplink_received", "uplink_sent", "conversations", "conversation_table_full"] {
            assert!(metrics.iter().any(|m| m.id == id && matches!(m.reading, Reading::Unknown(_))), "{id}");
        }
    }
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

    fn adopted() -> crate::Concept {
        use crate::machine::Machine;
        let board = crate::simulated::Simulated::new();
        let mut concept = concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    fn sample(at: u64, interface: &str, received: u64, sent: u64) -> Sample {
        Sample { at, interface: interface.into(), received, sent }
    }

    #[test]
    fn each_month_adds_the_differences_and_a_restart_counts_from_zero() {
        let day = 86_400;
        let start = wickd::CLOCK_SET_AFTER + 330 * day; // 2026-11-27
        let history = [
            sample(start, "wlx020000000a90", 1_000, 100),
            sample(start + day, "wlx020000000a90", 5_000, 300), // +4000, +200 in November
            sample(start + 5 * day, "wlx020000000a90", 2_000, 50), // restarted: +2000, +50 in December
            sample(start + 6 * day, "wlx020000000a90", 9_000, 150), // +7000, +100 in December
        ];
        let rows = months(&history);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].month.as_str(), rows[0].received, rows[0].sent), ("2026-12", 9_000, 150));
        assert_eq!((rows[1].month.as_str(), rows[1].received, rows[1].sent), ("2026-11", 4_000, 200));
    }

    #[test]
    fn a_snapshot_runs_the_same_words_every_time_is_low_impact_and_is_never_stored() {
        let proposal = adopted().propose(&[("snapshot".to_string(), "on".to_string())]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let shown: Vec<String> = proposal.plan().steps.iter().flat_map(|s| s.commands.iter().map(|c| c.shown())).collect();
        assert_eq!(shown, ["/usr/local/bin/wickd usage-snapshot 13"]);
        assert_eq!(proposal.impact(), wick_core::Impact::Low);
        assert!(!proposal.settings().contains("snapshot"));
    }

    #[test]
    fn the_connection_list_is_off_until_the_owner_turns_it_on() {
        let concept = adopted();
        let text = concept.page().labels().join("\n");
        assert!(text.contains("4 of at most 262144"), "the table's fill is always shown");
        assert!(text.contains("The list is off") && !text.contains("198.51.100.14"));
        let proposal = concept.propose(&[("list_connections".to_string(), "on".to_string())]);
        assert!(proposal.is_ready() && proposal.plan().is_empty(), "showing the list runs nothing");
        assert_eq!(proposal.impact(), wick_core::Impact::High, "personal data: an agent's change waits for the owner (WB3-08)");
    }

    #[test]
    fn with_the_list_on_each_conversation_shows_who_talks_to_where() {
        let mut s = Settings { list_connections: true, ..Settings::default() };
        s.tuning.set(&MOST_CONNECTIONS, 10);
        let mut answers = Answers::new();
        answers.insert(conntrack::list(), Answer::Text(crate::programs::fixture("proc-net-nf-conntrack.txt")));
        let mut seen = Seen::default();
        see_more(&mut seen, &s, &answers);
        let text = page(&s, &seen).labels().join("\n");
        assert!(text.contains("10.77.0.13 port 51234") && text.contains("198.51.100.14 port 443") && text.contains("ESTABLISHED"));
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
