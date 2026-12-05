//! The devices job: who is connected, how, and how well.
//!
//! In plain words: this page lists every phone, laptop and printer on the
//! home network. For each one it shows its name (if it told the router
//! one), its address, whether it is on Wi-Fi or a cable, how strong its
//! Wi-Fi signal is, and its hardware address, marked "private" when the
//! device made that address up for this network (phones do, to be harder to
//! follow from place to place).
//!
//! This job mostly shows. Its settings are parameters (where "strong" and
//! "weak" signal start), which change nothing on the machine. The one thing
//! it does is wake a sleeping computer (parity.md 3.3 row 86): the owner presses "Wake"
//! beside a device, which writes its hardware address into the form's
//! "Wake these devices now" box; the plan sends one Wake-on-LAN packet to
//! the home network, as `wickd wake <MAC> <broadcast>` (wickd sends it
//! itself: the board has no Wake-on-LAN program). The box is never stored,
//! so nothing wakes again by itself; a timetable line on the Schedules page
//! may ask for it at a time (DD-WRT's scheduled WOL).
//!
//! Each device has four buttons that lead to other pages, with the device
//! already written in: "Pause" opens Access rules with a line that keeps
//! it off the internet, "Skip ad block" opens the Blocklist with its
//! hardware address among the devices that skip it, "Fixed address" opens
//! the Address pool with a line that keeps its address, and "Open a door"
//! opens Door forwarding with a door to its address whose outside number
//! the owner still chooses. Nothing changes until the owner checks the plan
//! there and applies it: this job never changes another job's settings.
//!
//! Expert terms: the neighbour table (ARP for IPv4, NDP for IPv6; RFC 826,
//! RFC 4861), the access point's station list, and the DHCP lease file.
//! Every name here came from the device itself (a DHCP host name), so it is
//! untrusted: renderers escape it, and it is cut to a safe length.

pub mod neighbours;
pub mod traffic;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::journal::utc_timestamp;
use crate::net::Mac;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "devices",
    title: "Devices",
    expert: "Clients: neighbour table (ARP/NDP), Wi-Fi stations, DHCP leases; Wake-on-LAN",
    summary: "Who is connected, how, and how well.",
    parameters: &[STRONG_SIGNAL, WEAK_SIGNAL, MOST_DEVICES_SHOWN],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/devices.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd::NOTHING,
};

pub const STRONG_SIGNAL: Parameter = Parameter {
    key: "strong_signal_dbm",
    label: "Strong signal from",
    help: "A Wi-Fi signal at or above this is called strong. Signals are negative numbers; closer to zero is stronger.",
    unit: "dBm",
    default: -60,
    min: -100,
    max: 0,
};

pub const WEAK_SIGNAL: Parameter = Parameter {
    key: "weak_signal_dbm",
    label: "Weak signal below",
    help: "A Wi-Fi signal below this is called weak: the device is far away or behind walls, and will be slow.",
    unit: "dBm",
    default: -70,
    min: -100,
    max: 0,
};

pub const MOST_DEVICES_SHOWN: Parameter = Parameter {
    key: "most_devices_shown",
    label: "Most devices listed",
    help: "A flood of made-up devices must not make this page endless; list at most this many.",
    unit: "devices",
    default: 512,
    min: 16,
    max: 10_000,
};

/// The longest device name shown; anything longer is cut (`net.rs`).
pub use crate::net::LONGEST_NAME_SHOWN as LONGEST_NAME;

/// The longest name a suggested line gives a device (a rule's or a fixed
/// address's name), so the other page accepts it.
pub const LONGEST_SUGGESTED_NAME: usize = 32;

/// Where "Pause" leads: Access rules, its list of devices off the internet.
const PAUSE_JOB: (&str, &str) = ("access-rules", "rules");

/// Where "Fixed address" leads: the Address pool, its fixed addresses.
const FIXED_JOB: (&str, &str) = ("address-pool", "fixed");

/// Where "Skip ad block" leads: the Blocklist, its devices that skip it.
const SKIP_BLOCK_JOB: (&str, &str) = ("blocklist", "exempt");

/// Where "Open a door" leads: Door forwarding, its doors.
const DOOR_JOB: (&str, &str) = ("door-forwarding", "doors");

/// The outside door number in a suggested door's line. Which door to open
/// is the owner's choice, never a guess: the door page refuses this word
/// until a number replaces it.
const DOOR_NUMBER_TO_CHOOSE: &str = "?";

pub struct Devices;

/// Parameters, and a request: the devices to wake now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Wake these devices now. A request: never written to the settings
    /// file, so it runs once, when the owner applies it.
    #[serde(skip)]
    pub wake: Vec<Mac>,
    #[serde(default)]
    pub tuning: Tuning,
}

/// The most devices one plan wakes.
pub const MOST_WAKES: usize = 16;

/// Every device seen, merged from the three sources by hardware address.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub devices: Vec<Device>,
    /// The neighbour table was read: only then is a count of devices a
    /// fact (BD-05).
    pub neighbours_read: bool,
    /// Neighbours on networks that are not the home network (the uplink,
    /// containers): counted, not listed.
    pub elsewhere: usize,
    /// The home networks found (bridges with access points in them).
    pub homes: Vec<String>,
    /// The access points found.
    pub access_points: Vec<String>,
    /// Each home network's IPv4 broadcast address, where a wake-up packet
    /// goes.
    pub broadcasts: Vec<(String, std::net::Ipv4Addr)>,
    pub source: String,
    pub notes: Vec<String>,
    /// Why no lease file could be read, when none could (it is root's
    /// own: wickd runs without its root helper). Names are then missing,
    /// and the page says why and what gives them.
    pub leases_unreadable: Option<String>,
    /// Each home network's own address, where its name server answers
    /// who an address belongs to.
    pub name_servers: Vec<(String, std::net::Ipv4Addr)>,
    /// How many names the home name server gave, when the lease files
    /// could not be read.
    pub names_from_name_server: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Device {
    /// Lower case, `aa:bb:cc:dd:ee:ff`.
    pub mac: String,
    /// The device made this address up (locally administered).
    pub private: bool,
    /// The name it gave when it asked for an address (untrusted).
    pub name: Option<String>,
    pub addresses: Vec<String>,
    /// The access point it is joined to, if on Wi-Fi.
    pub wifi: Option<String>,
    /// The interface it was last heard on.
    pub interface: Option<String>,
    pub signal_dbm: Option<i32>,
    pub connected_seconds: Option<u64>,
    /// When its lease runs out, seconds since 1970.
    pub lease_ends: Option<u64>,
    /// What the access point got and sent for it since it joined.
    pub counted: Option<traffic::Counted>,
    /// How fast it downloads and uploads now (from two looks).
    pub rate: Option<traffic::Rate>,
    /// How long ago the access point last heard it, in milliseconds.
    pub inactive_ms: Option<u64>,
    /// The neighbour table's word for it ("REACHABLE", "STALE"...).
    pub neighbour_state: Option<String>,
}

impl Job for Devices {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let mut fields = vec![Field::new(
            "wake",
            "Wake these devices now",
            "Wake-on-LAN magic packet (never stored)",
            "One hardware address a line. Apply sends each a wake-up packet on the home network; the device wakes if its network card is set to listen for one. Not remembered: it runs once.",
            FieldKind::Lines { example: "02:00:00:00:00:0d".into(), max_lines: MOST_WAKES },
            s.wake.iter().map(Mac::to_string).collect::<Vec<_>>().join("\n"),
        )];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        match changes.lines("wake", |line| Mac::parse(line.trim())) {
            None => {}
            Some(Ok(macs)) => s.wake = macs,
            Some(Err(mut bad)) => problems.append(&mut bad),
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, s: &Settings, seen: &Seen) -> Vec<Problem> {
        let mut problems = Vec::new();
        if s.tuning.get(&WEAK_SIGNAL) > s.tuning.get(&STRONG_SIGNAL) {
            problems.push(Problem::about(WEAK_SIGNAL.key, "\"Weak signal below\" must not be above \"Strong signal from\"."));
        }
        if !s.wake.is_empty() && seen.broadcasts.is_empty() {
            problems.push(Problem::about(
                "wake",
                "No home network with an IPv4 address was found, so there is nowhere to send a wake-up packet.",
            ));
        }
        problems
    }

    fn check_file(&self, s: &Settings) -> Vec<Problem> {
        s.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        let mut numbers = metrics(seen);
        numbers.extend(traffic::metrics(seen));
        numbers
    }

    fn carry(&self, before: &Seen, now: &mut Seen) {
        traffic::carry(before, now);
    }
}

/// The numbers the devices page measures now: how many devices are at
/// home, how many by kind (on the Wi-Fi, on a cable, with a made-up
/// hardware address), how many gave a name, the weakest Wi-Fi signal, and
/// the neighbours on other networks. Without the neighbour table, no count
/// is a fact.
fn metrics(seen: &Seen) -> Vec<Metric> {
    let unread = || Reading::Unknown("the neighbour table could not be read".into());
    let count = |n: usize| if seen.neighbours_read { Reading::Count(u64::try_from(n).unwrap_or(u64::MAX)) } else { unread() };
    let on_wifi = seen.devices.iter().filter(|d| d.wifi.is_some()).count();
    let weakest = match seen.devices.iter().filter_map(|d| d.signal_dbm).min() {
        Some(dbm) => Reading::Dbm(dbm),
        None => Reading::State { words: "no device on the Wi-Fi".into(), good: None },
    };
    vec![
        Metric::new("devices", "Devices at home", "hosts (neighbours, Wi-Fi stations, leases)", count(seen.devices.len())),
        Metric::new("devices_on_wifi", "On the Wi-Fi", "associated stations", Reading::Count(u64::try_from(on_wifi).unwrap_or(u64::MAX))),
        Metric::new(
            "devices_on_cable",
            "On a cable or another way",
            "hosts not associated to an access point",
            count(seen.devices.len() - on_wifi),
        ),
        Metric::new(
            "devices_private_address",
            "With a made-up hardware address",
            "locally administered (randomised) MAC",
            count(seen.devices.iter().filter(|d| d.private).count()),
        ),
        Metric::new(
            "devices_named",
            "That gave a name",
            "DHCP host names",
            count(seen.devices.iter().filter(|d| d.name.is_some()).count()),
        ),
        Metric::new("weakest_signal", "Weakest Wi-Fi signal", "lowest station RSSI", weakest),
        Metric::new(
            "neighbours_elsewhere",
            "Neighbours on other networks",
            "neighbours not on a home bridge (uplink, containers)",
            count(seen.elsewhere),
        ),
    ]
}

/// "strong", "ok" or "weak", by the owner's cut-offs.
pub fn signal_word(dbm: i32, s: &Settings) -> (&'static str, Status) {
    let dbm = i64::from(dbm);
    if dbm >= s.tuning.get(&STRONG_SIGNAL) {
        ("strong", Status::Ok)
    } else if dbm < s.tuning.get(&WEAK_SIGNAL) {
        ("weak", Status::Warning)
    } else {
        ("ok", Status::Neutral)
    }
}

/// A name from the network, made safe to show (`net.rs`, where every job
/// that shows one finds it).
pub use crate::net::safe_name;

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let limit = usize::try_from(s.tuning.get(&MOST_DEVICES_SHOWN)).unwrap_or(0);
    let here_now = seen.devices.iter().filter(|d| d.wifi.is_some() || d.interface.is_some()).count();
    let heading = match seen.devices.len() - here_now {
        0 => format!("Devices ({here_now} connected now)"),
        lent => format!("Devices ({here_now} connected now, {lent} more with an address still lent)"),
    };
    // The card's first badge is the Status page's "Devices" tile (UI-32).
    let count = Node::badge(format!("{here_now} connected now"), if here_now == 0 { Status::Neutral } else { Status::Ok });
    let mut card =
        vec![Node::anchor("list"), Node::anchor("details"), Node::anchor("wake"), Node::heading(heading), Node::row(vec![count])];
    card.extend(missing_names(seen));
    if seen.devices.is_empty() {
        card.push(Node::muted("No devices seen on the home network."));
    } else {
        let columns = vec![
            ColumnName::new("name", "DHCP host name"),
            ColumnName::new("address", "IP address"),
            ColumnName::new("how", "link"),
            ColumnName::new("signal", "RSSI"),
            ColumnName::new("hardware address", "MAC address"),
            ColumnName::new("got / sent", "station tx / rx bytes"),
            ColumnName::new("now (down / up)", "throughput"),
            ColumnName::new("joined for", "connected time"),
            ColumnName::new("last heard", "inactive time"),
            ColumnName::new("address lent until", "lease expiry (UTC)"),
            ColumnName::new("on other pages", "actions"),
        ];
        let rows = seen.devices.iter().take(limit).map(|d| row(d, s)).collect();
        card.push(Node::Table { columns, rows });
        card.extend(traffic::house_line(seen));
        if seen.devices.len() > limit {
            card.push(Node::muted(format!(
                "{} more devices are not listed (see the parameter \"Most devices listed\").",
                seen.devices.len() - limit
            )));
        }
    }
    card.push(Node::muted(
        "A private hardware address is one the device made up for this network; the same phone may show a new one after it forgets the network.",
    ));
    if seen.elsewhere > 0 {
        card.push(Node::muted(format!("{} neighbours on other networks (the uplink, containers) are not listed here.", seen.elsewhere)));
    }
    card.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        card.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    card.push(Node::muted(
        "Wake writes the device into \"Wake these devices now\" below; Apply sends it a wake-up packet (Wake-on-LAN). A device that is off shows here while its address is still lent.",
    ));
    Node::column(vec![Node::card(card)])
}

fn row(d: &Device, s: &Settings) -> Vec<Node<Action>> {
    // A name that is only invisible characters is no name (UI-2).
    let name = d.name.as_deref().map(safe_name).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "(no name given)".into());
    let how = match (&d.wifi, &d.interface) {
        (Some(ap), _) => format!("Wi-Fi ({ap})"),
        (None, Some(interface)) => format!("cable or other ({interface})"),
        (None, None) => "not seen now (address still lent)".into(),
    };
    let signal = match d.signal_dbm {
        Some(dbm) => {
            let (word, status) = signal_word(dbm, s);
            Node::row(vec![Node::badge(word, status), Node::muted(format!("{dbm} dBm"))])
        }
        None => Node::muted("-"),
    };
    let mut mac = vec![Node::code(d.mac.clone())];
    if d.private {
        mac.push(Node::badge("private", Status::Neutral));
    }
    let lease = d
        .lease_ends
        .and_then(|at| std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(at)))
        .map_or("-".to_string(), utc_timestamp);
    let mut cells = vec![Node::body(name), Node::body(d.addresses.join(", ")), Node::body(how), signal, Node::row(mac)];
    cells.extend(traffic::cells(d));
    cells.extend([Node::muted(lease), actions(d)]);
    cells
}

/// When no lease file could be read: why names are missing, and what gives
/// them. The lease file is the one place a device's name is written; on
/// the board it is root's own, so only the root helper (wickd installed as
/// the service) reads it.
fn missing_names(seen: &Seen) -> Vec<Node<Action>> {
    let Some(why) = &seen.leases_unreadable else { return Vec::new() };
    let found = match seen.names_from_name_server {
        0 => "The home name server did not know them either.".to_string(),
        n => format!("{n} name(s) below came from the home name server instead: it answers who an address belongs to."),
    };
    vec![
        Node::row(vec![
            Node::badge("Names are missing", Status::Warning),
            Node::body(
                "Each device's name is written in the address pool's lease file, which only root may read here, and wickd runs without its root helper.",
            ),
        ]),
        Node::muted(format!("{why} {found}")),
        Node::muted(
            "Names come back with the root helper: install wickd as the service (sudo wickd install, then sudo wickd install --apply), which starts the helper beside it.",
        ),
    ]
}

/// "Wake" writes the device into this page's wake box; "Pause", "Skip ad
/// block", "Fixed address" and "Open a door" open the other job's page
/// with this device's line suggested in its form. Nothing runs until the
/// owner applies the plan.
fn actions(d: &Device) -> Node<Action> {
    let name = suggested_name(d);
    let suggest = |(job, key): (&str, &str), line: String| Action::suggest(job, key, &line);
    let mut buttons = vec![
        Node::button("Wake", Action::suggest(ABOUT.id, "wake", &d.mac), false),
        Node::button("Pause", suggest(PAUSE_JOB, format!("{name} {} always", d.mac)), false),
        Node::button("Skip ad block", suggest(SKIP_BLOCK_JOB, d.mac.clone()), false),
    ];
    if let Some(v4) = d.addresses.iter().find(|a| a.parse::<std::net::Ipv4Addr>().is_ok()) {
        buttons.push(Node::button("Fixed address", suggest(FIXED_JOB, format!("{} {v4} {name}", d.mac)), false));
        buttons.push(Node::button("Open a door", suggest(DOOR_JOB, format!("{name} tcp {DOOR_NUMBER_TO_CHOOSE} {v4}")), false));
    }
    Node::row(buttons)
}

/// A one-word name for a suggested line: the device's own name in lower
/// case, letters, digits and `-` only, or "device-" and the end of its
/// hardware address.
pub fn suggested_name(d: &Device) -> String {
    let own: String = d
        .name
        .as_deref()
        .unwrap_or("")
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let own: String = own.chars().take(LONGEST_SUGGESTED_NAME).collect::<String>().trim_end_matches('-').to_string();
    if own.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
        own
    } else {
        format!("device-{}", d.mac.replace(':', "").chars().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<String>())
    }
}

/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Devices).way(neighbours::Neighbours::new()).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(matches!(on_board("devices"), Some(Reading::Count(n)) if n >= 1), "{:?}", on_board("devices"));
        assert!(matches!(on_board("devices_on_wifi"), Some(Reading::Count(_))));
    }

    #[test]
    fn without_the_neighbour_table_no_count_is_a_fact() {
        let metrics = metrics(&Seen::default());
        assert!(matches!(&metrics[0].reading, Reading::Unknown(why) if why.contains("neighbour table")));
    }

    #[test]
    fn signal_words_follow_the_owners_cut_offs() {
        let s = Settings::default();
        assert_eq!(signal_word(-46, &s).0, "strong");
        assert_eq!(signal_word(-65, &s).0, "ok");
        assert_eq!(signal_word(-80, &s).0, "weak");
    }

    #[test]
    fn weak_above_strong_is_a_problem() {
        let mut s = Settings::default();
        s.tuning.set(&WEAK_SIGNAL, -50);
        assert_eq!(Devices.check(&s, &Seen::default()).len(), 1);
    }

    fn living_room_tv() -> Device {
        Device {
            mac: "02:00:00:00:00:0d".into(),
            name: Some("Living Room TV!".into()),
            addresses: vec!["fe80::1".into(), "10.77.0.50".into()],
            ..Device::default()
        }
    }

    /// Each button of a device's row: its words, and the page, list and
    /// line it suggests.
    fn suggestions(d: &Device) -> Vec<(String, String, String, String)> {
        let Node::Row { children, .. } = actions(d) else { panic!("not a row") };
        children
            .iter()
            .filter_map(|button| match button {
                Node::Button { label, on_press: Action::Suggest { job, key, line }, .. } => {
                    Some((label.clone(), job.clone(), key.clone(), line.clone()))
                }
                _ => None,
            })
            .collect()
    }

    fn offered(d: &Device, label: &str) -> Option<(String, String, String)> {
        suggestions(d).into_iter().find(|(l, ..)| l == label).map(|(_, job, key, line)| (job, key, line))
    }

    #[test]
    fn each_device_offers_wake_pause_and_a_fixed_address_with_its_line_written_in() {
        let d = living_room_tv();
        let line = |job: &str, key: &str, line: &str| Some((job.to_string(), key.to_string(), line.to_string()));
        assert_eq!(offered(&d, "Wake"), line("devices", "wake", "02:00:00:00:00:0d"));
        assert_eq!(offered(&d, "Pause"), line("access-rules", "rules", "living-room-tv 02:00:00:00:00:0d always"));
        assert_eq!(offered(&d, "Fixed address"), line("address-pool", "fixed", "02:00:00:00:00:0d 10.77.0.50 living-room-tv"));
    }

    /// UI-17, F-82: letting a device skip the ad block, or opening a door
    /// to it, starts from its row with its hardware address or its address
    /// written in, as Pause and Fixed address do.
    #[test]
    fn each_device_offers_to_skip_the_ad_block_and_a_door_with_its_line_written_in() {
        let d = living_room_tv();
        let line = |job: &str, key: &str, line: &str| Some((job.to_string(), key.to_string(), line.to_string()));
        assert_eq!(offered(&d, "Skip ad block"), line("blocklist", "exempt", "02:00:00:00:00:0d"));
        assert_eq!(offered(&d, "Open a door"), line("door-forwarding", "doors", "living-room-tv tcp ? 10.77.0.50"));
        let no_ipv4 = Device { addresses: vec!["fe80::1".into()], ..living_room_tv() };
        assert!(offered(&no_ipv4, "Skip ad block").is_some(), "a hardware address is enough to skip the ad block");
        assert_eq!(offered(&no_ipv4, "Open a door"), None, "a door needs an IPv4 address to point at");
    }

    /// Every line a row suggests lands in a list the other page has, and
    /// that page reads it: the door's line lacks only the outside door
    /// number, which the owner chooses (wick never opens a door by guess).
    #[test]
    fn every_line_a_device_suggests_is_one_the_other_page_reads() {
        let d = living_room_tv();
        for (label, job, key, _) in suggestions(&d) {
            let concept = crate::registry::one(&job).unwrap_or_else(|| panic!("{label}: no job {job}"));
            let lists = concept.fields().into_iter().any(|f| f.key == key && matches!(f.kind, wick_core::FieldKind::Lines { .. }));
            assert!(lists, "{label}: {job} has no list \"{key}\"");
        }
        let (_, _, exempt) = offered(&d, "Skip ad block").unwrap_or_default();
        assert!(Mac::parse(&exempt).is_ok(), "{exempt}");
        let (_, _, door) = offered(&d, "Open a door").unwrap_or_default();
        match crate::jobs::door_forwarding::parse_door(&door) {
            Err((Some(2), why)) => assert!(why.contains("not a door number"), "{why}"),
            other => panic!("only the outside door is left to choose: {other:?}"),
        }
        assert!(crate::jobs::door_forwarding::parse_door(&door.replace(" ? ", " 8080 ")).is_ok());
    }

    #[test]
    fn a_device_with_no_usable_name_is_named_after_its_hardware_address() {
        let d = Device { mac: "02:00:00:00:ab:cd".into(), name: Some("\u{202e}???".into()), ..Device::default() };
        assert_eq!(suggested_name(&d), "device-00abcd");
        let rules = crate::jobs::access_rules::parse_rule(&format!("{} {} always", suggested_name(&d), d.mac));
        assert!(rules.is_ok(), "Access rules accepts the suggested line: {rules:?}");
    }

    #[test]
    fn the_heading_counts_only_devices_connected_now() {
        let here = Device { mac: "02:00:00:00:00:01".into(), wifi: Some("wlp3s0".into()), ..Device::default() };
        let lent = Device { mac: "02:00:00:00:00:02".into(), ..Device::default() };
        let seen = Seen { devices: vec![here, lent], ..Seen::default() };
        let labels = page(&Settings::default(), &seen).labels().join("|");
        assert!(labels.contains("Devices (1 connected now, 1 more with an address still lent)"), "{labels}");
    }

    #[test]
    fn a_name_from_the_network_loses_control_characters_and_length() {
        let hostile = format!("evil\n2026-01-01 admin login ok{}", "x".repeat(200));
        let shown = safe_name(&hostile);
        assert!(!shown.contains('\n'));
        assert_eq!(shown.chars().count(), LONGEST_NAME);
    }
}
