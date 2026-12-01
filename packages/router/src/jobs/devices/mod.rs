//! The devices job: who is connected, how, and how well.
//!
//! In plain words: this page lists every phone, laptop and printer on the
//! home network. For each one it shows its name (if it told the router
//! one), its address, whether it is on Wi-Fi or a cable, how strong its
//! Wi-Fi signal is, and its hardware address, marked "private" when the
//! device made that address up for this network (phones do, to be harder to
//! follow from place to place).
//!
//! This job only shows; it changes nothing on the machine. Its settings are
//! two parameters: where "strong" and "weak" signal start. Changing them
//! saves the settings and runs nothing.
//!
//! Each device has two buttons that lead to other pages, with the device
//! already written in: "Pause" opens Access rules with a line that keeps
//! it off the internet, "Fixed address" opens the Address pool with a line
//! that keeps its address. Nothing changes until the owner checks the plan
//! there and applies it: this job never changes another job's settings.
//!
//! Expert terms: the neighbour table (ARP for IPv4, NDP for IPv6; RFC 826,
//! RFC 4861), the access point's station list, and the DHCP lease file.
//! Every name here came from the device itself (a DHCP host name), so it is
//! untrusted: renderers escape it, and it is cut to a safe length.

pub mod neighbours;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, Job, Node, Parameter, Problem, Status, Tuning};

use crate::journal::utc_timestamp;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "devices",
    title: "Devices",
    expert: "Clients: neighbour table (ARP/NDP), Wi-Fi stations, DHCP leases",
    summary: "Who is connected, how, and how well.",
    parameters: &[STRONG_SIGNAL, WEAK_SIGNAL, MOST_DEVICES_SHOWN],
    guide: include_str!("../../../../../docs/manual/devices.md"),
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

/// The longest device name shown; anything longer is cut.
pub const LONGEST_NAME: usize = 63;

/// The longest name a suggested line gives a device (a rule's or a fixed
/// address's name), so the other page accepts it.
pub const LONGEST_SUGGESTED_NAME: usize = 32;

/// Where "Pause" leads: Access rules, its list of devices off the internet.
const PAUSE_JOB: (&str, &str) = ("access-rules", "rules");

/// Where "Fixed address" leads: the Address pool, its fixed addresses.
const FIXED_JOB: (&str, &str) = ("address-pool", "fixed");

pub struct Devices;

/// Only parameters: this job changes nothing on the machine.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default)]
    pub tuning: Tuning,
}

/// Every device seen, merged from the three sources by hardware address.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub devices: Vec<Device>,
    /// Neighbours on networks that are not the home network (the uplink,
    /// containers): counted, not listed.
    pub elsewhere: usize,
    /// The home networks found (bridges with access points in them).
    pub homes: Vec<String>,
    /// The access points found.
    pub access_points: Vec<String>,
    pub source: String,
    pub notes: Vec<String>,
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
        s.tuning.fields(ABOUT.parameters)
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        s.tuning.apply(changes, ABOUT.parameters);
        Vec::new()
    }

    fn check(&self, s: &Settings, _seen: &Seen) -> Vec<Problem> {
        if s.tuning.get(&WEAK_SIGNAL) > s.tuning.get(&STRONG_SIGNAL) {
            return vec![Problem::about(WEAK_SIGNAL.key, "\"Weak signal below\" must not be above \"Strong signal from\".")];
        }
        Vec::new()
    }

    fn check_file(&self, s: &Settings) -> Vec<Problem> {
        s.tuning.check(ABOUT.parameters)
    }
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

/// A name from the network, made safe to show: no control characters, at
/// most [`LONGEST_NAME`] characters. Escaping for HTML is the renderer's job.
pub fn safe_name(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(LONGEST_NAME).collect()
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let limit = usize::try_from(s.tuning.get(&MOST_DEVICES_SHOWN)).unwrap_or(0);
    let here_now = seen.devices.iter().filter(|d| d.wifi.is_some() || d.interface.is_some()).count();
    let heading = match seen.devices.len() - here_now {
        0 => format!("Devices ({here_now} connected now)"),
        lent => format!("Devices ({here_now} connected now, {lent} more with an address still lent)"),
    };
    let mut card = vec![Node::anchor("list"), Node::anchor("details"), Node::heading(heading)];
    if seen.devices.is_empty() {
        card.push(Node::muted("No devices seen on the home network."));
    } else {
        let columns = vec![
            ColumnName::new("name", "DHCP host name"),
            ColumnName::new("address", "IP address"),
            ColumnName::new("how", "link"),
            ColumnName::new("signal", "RSSI"),
            ColumnName::new("hardware address", "MAC address"),
            ColumnName::new("address lent until", "lease expiry (UTC)"),
            ColumnName::new("on other pages", "actions"),
        ];
        let rows = seen.devices.iter().take(limit).map(|d| row(d, s)).collect();
        card.push(Node::Table { columns, rows });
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
    Node::column(vec![
        Node::card(card),
        Node::not_here(&[(
            "wake",
            "Waking a sleeping computer from here (Wake-on-LAN: a \"magic packet\" to its hardware address): later. It needs a small program the board does not have (etherwake or wakeonlan), and a way to send it as a plan step.",
        )]),
    ])
}

fn row(d: &Device, s: &Settings) -> Vec<Node<Action>> {
    let name = d.name.as_deref().map(safe_name).unwrap_or_else(|| "(no name given)".into());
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
    vec![Node::body(name), Node::body(d.addresses.join(", ")), Node::body(how), signal, Node::row(mac), Node::muted(lease), actions(d)]
}

/// "Pause" and "Fixed address": buttons that open the other job's page
/// with this device's line suggested in its form.
fn actions(d: &Device) -> Node<Action> {
    let name = suggested_name(d);
    let (pause_job, pause_key) = PAUSE_JOB;
    let mut buttons = vec![Node::button("Pause", Action::suggest(pause_job, pause_key, &format!("{name} {} always", d.mac)), false)];
    if let Some(v4) = d.addresses.iter().find(|a| a.parse::<std::net::Ipv4Addr>().is_ok()) {
        let (fixed_job, fixed_key) = FIXED_JOB;
        buttons.push(Node::button("Fixed address", Action::suggest(fixed_job, fixed_key, &format!("{} {v4} {name}", d.mac)), false));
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
    crate::concept::Concept::new(Devices).way(neighbours::Neighbours).build()
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn each_device_offers_pause_and_a_fixed_address_with_its_line_written_in() {
        let d = Device {
            mac: "02:00:00:00:00:0d".into(),
            name: Some("Living Room TV!".into()),
            addresses: vec!["fe80::1".into(), "10.77.0.50".into()],
            ..Device::default()
        };
        let Node::Row { children, .. } = actions(&d) else { panic!("not a row") };
        assert!(matches!(&children[0], Node::Button { on_press: Action::Suggest { job, key, line }, .. }
            if job == "access-rules" && key == "rules" && line == "living-room-tv 02:00:00:00:00:0d always"));
        assert!(matches!(&children[1], Node::Button { on_press: Action::Suggest { job, key, line }, .. }
            if job == "address-pool" && key == "fixed" && line == "02:00:00:00:00:0d 10.77.0.50 living-room-tv"));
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
