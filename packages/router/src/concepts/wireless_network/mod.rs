//! The wireless network job: the Wi-Fi that phones and laptops join.
//!
//! In plain words: the router has a radio. It sends out a name ("Wick")
//! many times a second, and devices that know the password can join. Once
//! joined, they are part of the home network, as if they were plugged in.
//! This page shows the radio and who is joined, and changes the name, the
//! password, the channel and how wide a slice of the air it uses.
//!
//! This file is the **job**: the settings, the form, the checks and the
//! page, written once. Two **ways** can do it, each in its own file:
//!
//! - [`hostapd`]: hostapd runs the radio from `/etc/hostapd/<if>.conf`
//!   (what the board runs today).
//! - [`nm_hotspot`]: NetworkManager's hotspot runs the radio from a
//!   connection profile (what the board ran before).
//!
//! Expert terms: an 802.11 access point ("AP mode"); security is WPA2
//! (pre-shared key, CCMP) or WPA3 (SAE, the "dragonfly" handshake, RFC 7664)
//! or both at once ("transition mode"); WPA3 requires protected management
//! frames (802.11w). A 5 GHz channel can be 20, 40 or 80 MHz wide inside a
//! fixed block; channels 52-64 and 100-144 are shared with radar (DFS) and
//! the radio must listen for at least a minute before it may send there.

pub mod hostapd;
pub mod nm_hotspot;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Choice, ColumnName, Field, FieldKind, Job, Node, Parameter, Problem, Status, Tuning};

use crate::net::is_interface_name;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "wireless-network",
    title: "Wireless network",
    expert: "Wi-Fi access point (IEEE 802.11, WPA2/WPA3)",
    summary: "The radio network phones and laptops join.",
    parameters: &[MOST_DEVICES, BEACON_INTERVAL, DTIM_PERIOD],
    guide: include_str!("../../../../../docs/manual/wireless-network.md"),
    source: file!(),
};

/// hostapd `max_num_sta`.
pub const MOST_DEVICES: Parameter = Parameter {
    key: "most_devices",
    label: "Most devices at once",
    help: "How many devices may be joined at the same time. More are turned away.",
    unit: "devices",
    default: 32,
    min: 1,
    max: 2007,
};

/// hostapd `beacon_int`, in time units of 1.024 ms.
pub const BEACON_INTERVAL: Parameter = Parameter {
    key: "beacon_interval",
    label: "Time between name announcements",
    help: "How often the radio announces the network name. 100 is the usual value; longer saves a little power but devices find the network more slowly.",
    unit: "time units (1.024 ms)",
    default: 100,
    min: 15,
    max: 65_535,
};

/// hostapd `dtim_period`.
pub const DTIM_PERIOD: Parameter = Parameter {
    key: "dtim_period",
    label: "Wake-up interval for sleeping devices",
    help: "Every how many announcements sleeping phones wake to collect messages. Higher saves their battery but can delay messages.",
    unit: "announcements",
    default: 2,
    min: 1,
    max: 255,
};

/// The countries whose channel rules this file knows. Only the US for now
/// (the board's `iw reg get` says `country US: DFS-FCC`).
pub const COUNTRIES: &[&str] = &["US"];

/// 2.4 GHz channels allowed in the US.
pub const CHANNELS_2_4: std::ops::RangeInclusive<u32> = 1..=11;

/// 5 GHz channels allowed in the US.
pub const CHANNELS_5: &[u32] =
    &[36, 40, 44, 48, 52, 56, 60, 64, 100, 104, 108, 112, 116, 120, 124, 128, 132, 136, 140, 144, 149, 153, 157, 161, 165];

/// 5 GHz channels shared with radar (DFS): 5250-5330 and 5490-5730 MHz, as
/// `iw reg get` on the board lists them.
pub const RADAR_CHANNELS: std::ops::RangeInclusive<u32> = 52..=144;

/// The job.
pub struct WirelessNetwork;

/// What the owner wants. Stored as `wireless-network.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The radio's interface, e.g. `wlp3s0`. Adopted; changed by editing the
    /// settings file, not the page (moving an access point to another radio
    /// is a bigger job than one plan).
    pub interface: String,
    /// The home bridge the radio joins, e.g. `br-wick` (hostapd way).
    pub bridge: String,
    pub country: String,
    /// The network name (SSID).
    pub name: String,
    /// The password (WPA passphrase). Never shown, never logged. Empty when
    /// the way could not read it (NetworkManager keeps it to itself).
    pub password: String,
    pub band: Band,
    pub channel: u32,
    /// MHz: 20, 40 or 80.
    pub width: u32,
    pub security: Security,
    /// Do not announce the name (`ignore_broadcast_ssid`).
    pub hidden: bool,
    /// Joined devices cannot reach each other, only the router and the
    /// internet (`ap_isolate`).
    pub isolation: bool,
    #[serde(default)]
    pub tuning: Tuning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Band {
    #[serde(rename = "2.4")]
    TwoPointFour,
    #[serde(rename = "5")]
    Five,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Security {
    #[serde(rename = "wpa2")]
    Wpa2,
    #[serde(rename = "wpa2-wpa3")]
    Wpa2Wpa3,
    #[serde(rename = "wpa3")]
    Wpa3,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            interface: String::new(),
            bridge: String::new(),
            country: "US".into(),
            name: String::new(),
            password: String::new(),
            band: Band::Five,
            channel: 36,
            width: 80,
            security: Security::Wpa2Wpa3,
            hidden: false,
            isolation: false,
            tuning: Tuning::default(),
        }
    }
}

/// What the machine is doing, as this job sees it. Both ways fill the first
/// four facts; each way keeps what it alone needs for planning in its slot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// What the radio is sending now, if it is an access point.
    pub on_air: Option<OnAir>,
    /// How many devices are joined, if it could be read.
    pub devices: Option<usize>,
    /// Where these facts came from, in words.
    pub source: String,
    /// What could not be read, in sentences.
    pub notes: Vec<String>,
    /// Every access-point interface the machine has.
    pub access_points: Vec<String>,
    /// The hostapd way's file.
    pub hostapd_file: hostapd::FileState,
    /// The NetworkManager way's profile.
    pub hotspot: Option<nm_hotspot::Profile>,
}

/// What a radio in access-point mode is sending.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnAir {
    pub interface: String,
    pub name: Option<String>,
    pub channel: Option<u32>,
    pub frequency_mhz: Option<u32>,
    pub width_mhz: Option<u32>,
}

impl Job for WirelessNetwork {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        page(settings, seen)
    }

    fn fields(&self, settings: &Settings) -> Vec<Field> {
        let mut fields = fields(settings);
        fields.extend(settings.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, settings: &mut Settings, changes: &Changes) -> Vec<Problem> {
        take_changes(settings, changes);
        Vec::new()
    }

    fn check(&self, settings: &Settings, _seen: &Seen) -> Vec<Problem> {
        check(settings)
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }
}

/// The interface a way should look at: the one in the settings, or else the
/// first access point the machine has. Only a valid interface name.
pub fn interface(settings: &Settings, seen: &Seen) -> Option<String> {
    let chosen = if settings.interface.is_empty() { seen.access_points.first().cloned()? } else { settings.interface.clone() };
    is_interface_name(&chosen).then_some(chosen)
}

// ---------------------------------------------------------------------------
// The form, and reading it back.
// ---------------------------------------------------------------------------

fn fields(s: &Settings) -> Vec<Field> {
    let toggle = |on: bool| if on { "on" } else { "off" };
    vec![
        Field::new(
            "name",
            "Network name",
            "SSID (1 to 32 bytes)",
            "The name devices show in their Wi-Fi list.",
            FieldKind::Text { max_len: 32 },
            &s.name,
        ),
        Field::new(
            "password",
            "Password",
            "WPA passphrase (8 to 63 characters); SAE password for WPA3",
            "What people type to join. Leave empty to keep the current one. At least 8 characters; longer is safer.",
            FieldKind::Secret { max_len: 63 },
            "",
        ),
        Field::new(
            "security",
            "Security",
            "WPA2-PSK / WPA3-SAE / transition mode",
            "How joining is protected. WPA2 + WPA3 lets new devices use the stronger WPA3 while old ones still join.",
            FieldKind::Choice {
                options: vec![
                    Choice::new("wpa2-wpa3", "WPA2 + WPA3 (recommended)"),
                    Choice::new("wpa3", "WPA3 only (newest devices)"),
                    Choice::new("wpa2", "WPA2 only (very old devices)"),
                ],
            },
            security_value(s.security),
        ),
        Field::new(
            "band",
            "Band",
            "2.4 GHz (802.11b/g/n/ax) or 5 GHz (802.11a/n/ac/ax)",
            "5 GHz is faster but reaches less far through walls. 2.4 GHz reaches further but is slower and busier.",
            FieldKind::Choice { options: vec![Choice::new("5", "5 GHz"), Choice::new("2.4", "2.4 GHz")] },
            band_label(s.band),
        ),
        Field::new(
            "channel",
            "Channel",
            "802.11 channel number (US rules)",
            "Which slice of the air to use. Pick one your neighbours use less. Channels marked radar wait a minute before sending.",
            FieldKind::Choice { options: channel_choices() },
            s.channel.to_string(),
        ),
        Field::new(
            "width",
            "Channel width",
            "20/40/80 MHz (HT40, VHT80/HE80)",
            "Wider is faster, but uses more of the air and needs a 5 GHz channel inside one block.",
            FieldKind::Choice {
                options: vec![
                    Choice::new("80", "80 MHz (fastest, 5 GHz)"),
                    Choice::new("40", "40 MHz"),
                    Choice::new("20", "20 MHz (most compatible)"),
                ],
            },
            s.width.to_string(),
        ),
        Field::new(
            "hidden",
            "Hide the network name",
            "ignore_broadcast_ssid",
            "Devices must type the name to join. This hides nothing from anyone who looks, and some devices struggle with it.",
            FieldKind::Toggle,
            toggle(s.hidden),
        ),
        Field::new(
            "isolation",
            "Keep devices apart",
            "client isolation (ap_isolate)",
            "Devices on this Wi-Fi can reach the internet but not each other. Good for guests; breaks casting to a TV.",
            FieldKind::Toggle,
            toggle(s.isolation),
        ),
    ]
}

fn channel_choices() -> Vec<Choice> {
    let two = CHANNELS_2_4.map(|c| Choice::new(&c.to_string(), &format!("{c} (2.4 GHz)")));
    let five = CHANNELS_5.iter().map(|&c| {
        let radar = if RADAR_CHANNELS.contains(&c) { ", radar check" } else { "" };
        Choice::new(&c.to_string(), &format!("{c} (5 GHz{radar})"))
    });
    five.chain(two).collect()
}

fn security_value(security: Security) -> &'static str {
    match security {
        Security::Wpa2 => "wpa2",
        Security::Wpa2Wpa3 => "wpa2-wpa3",
        Security::Wpa3 => "wpa3",
    }
}

/// Put the owner's changes into the settings. Values were already checked
/// for shape against the fields; meaning is checked afterwards in [`check`].
fn take_changes(s: &mut Settings, changes: &Changes) {
    if let Some(name) = changes.get("name") {
        s.name = name.to_string();
    }
    if let Some(password) = changes.get("password") {
        s.password = password.to_string();
    }
    match changes.get("security") {
        Some("wpa2") => s.security = Security::Wpa2,
        Some("wpa2-wpa3") => s.security = Security::Wpa2Wpa3,
        Some("wpa3") => s.security = Security::Wpa3,
        _ => {}
    }
    match changes.get("band") {
        Some("2.4") => s.band = Band::TwoPointFour,
        Some("5") => s.band = Band::Five,
        _ => {}
    }
    if let Some(channel) = changes.get("channel").and_then(|c| c.parse().ok()) {
        s.channel = channel;
    }
    if let Some(width) = changes.get("width").and_then(|w| w.parse().ok()) {
        s.width = width;
    }
    if let Some(hidden) = changes.get("hidden") {
        s.hidden = hidden == "on";
    }
    if let Some(isolation) = changes.get("isolation") {
        s.isolation = isolation == "on";
    }
    s.tuning.apply(changes, ABOUT.parameters);
}

// ---------------------------------------------------------------------------
// Checks: why settings cannot be applied, in plain words. These hold for
// every way; each way adds what it alone cannot do.
// ---------------------------------------------------------------------------

fn check(s: &Settings) -> Vec<Problem> {
    let mut problems = Vec::new();
    if s.name.is_empty() || s.name.len() > 32 || s.name.chars().any(char::is_control) {
        problems.push(Problem::about("name", "The network name must be 1 to 32 bytes long, with no line breaks or control characters."));
    }
    if !s.password.is_empty() {
        problems.extend(check_password(&s.password));
    }
    if !is_interface_name(&s.interface) || !(s.bridge.is_empty() || is_interface_name(&s.bridge)) {
        let says = "The radio and bridge names in wireless-network.json must be interface names like wlp3s0 and br-wick.";
        problems.push(Problem::general(says));
    }
    if !COUNTRIES.contains(&s.country.as_str()) {
        let says = format!("The channel rules for country \"{}\" are not written yet; only {} is known.", s.country, COUNTRIES.join(", "));
        problems.push(Problem::general(says));
    }
    problems.extend(check_channel(s.band, s.channel, s.width));
    problems
}

/// WPA passphrase rules (IEEE 802.11i: 8 to 63 printable ASCII characters).
pub fn check_password(password: &str) -> Option<Problem> {
    let problem = |says: &str| Some(Problem::about("password", says));
    if !(8..=63).contains(&password.chars().count()) {
        return problem("The password must be 8 to 63 characters long.");
    }
    if !password.chars().all(|c| c.is_ascii() && !c.is_ascii_control()) {
        return problem("The password may use only plain letters, digits, spaces and the symbols on a US keyboard.");
    }
    if password.starts_with(' ') || password.ends_with(' ') {
        return problem("The password cannot start or end with a space (devices often drop it).");
    }
    None
}

fn check_channel(band: Band, channel: u32, width: u32) -> Vec<Problem> {
    let problem = |says: String| vec![Problem::about("channel", says)];
    if ![20, 40, 80].contains(&width) {
        return vec![Problem::about("width", "The channel width must be 20, 40 or 80 MHz.")];
    }
    match band {
        Band::TwoPointFour => {
            if !CHANNELS_2_4.contains(&channel) {
                return problem(format!("Channel {channel} is not a 2.4 GHz channel here; use 1 to 11."));
            }
            if width == 80 {
                return vec![Problem::about("width", "80 MHz only exists on 5 GHz; use 20 or 40 MHz on 2.4 GHz.")];
            }
        }
        Band::Five => {
            if !CHANNELS_5.contains(&channel) {
                return problem(format!("Channel {channel} is not a 5 GHz channel here."));
            }
            if channel == 165 && width > 20 {
                return problem("Channel 165 has no neighbour to pair with; it can only be 20 MHz wide.".to_string());
            }
        }
    }
    Vec::new()
}

/// What the owner will notice while the radio restarts, for any way.
pub fn notice(old: &Settings, new: &Settings) -> String {
    let mut says = vec!["Wi-Fi devices drop for about 5 s while the access point restarts.".to_string()];
    if old.name != new.name || old.password != new.password || old.security != new.security || old.hidden != new.hidden {
        says.push(
            "Devices must join again with the new settings. If you are on this Wi-Fi, join again and press Keep before the time runs out, or everything goes back."
                .to_string(),
        );
    }
    if new.band == Band::Five && RADAR_CHANNELS.contains(&new.channel) {
        says.push(format!(
            "Channel {} is shared with radar: the radio listens for at least 60 s before it sends, so Wi-Fi is off for over a minute.",
            new.channel
        ));
    }
    says.join(" ")
}

// ---------------------------------------------------------------------------
// The page: the facts.
// ---------------------------------------------------------------------------

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::heading("On the air now")];
    match &seen.on_air {
        Some(on_air) => {
            card.push(Node::badge("on the air", Status::Ok));
            card.push(facts_table(&[
                ("Network name", "SSID", on_air.name.clone().unwrap_or_else(|| "(none)".into())),
                ("Channel", "primary channel", channel_text(on_air)),
                ("Width", "channel width", on_air.width_mhz.map_or("unknown".into(), |w| format!("{w} MHz"))),
                ("Devices joined", "associated stations", seen.devices.map_or("unknown".into(), |n| n.to_string())),
                ("Radio", "interface", on_air.interface.clone()),
            ]));
            if on_air.channel.is_some_and(|c| c != s.channel) {
                card.push(Node::muted(format!(
                    "The radio reports channel {}; the settings ask for {}. Inside one 40 or 80 MHz block the radio may report another channel of the block; if it stays outside the block, check the radio.",
                    on_air.channel.unwrap_or_default(),
                    s.channel
                )));
            }
        }
        None => card.push(Node::badge("no access point is running", Status::Warning)),
    }
    card.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        card.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let mut settings_card = vec![Node::heading("Settings")];
    settings_card.push(facts_table(&[
        ("Network name", "SSID", s.name.clone()),
        ("Password", "passphrase", if s.password.is_empty() { "not known to wickd".into() } else { "set (never shown)".into() }),
        ("Security", "key management", security_label(s.security).into()),
        ("Band and channel", "hw_mode / channel", format!("{} GHz, channel {}, {} MHz", band_label(s.band), s.channel, s.width)),
        ("Name hidden", "ignore_broadcast_ssid", yes_no(s.hidden)),
        ("Devices kept apart", "ap_isolate", yes_no(s.isolation)),
    ]));
    if s.band == Band::Five && RADAR_CHANNELS.contains(&s.channel) {
        settings_card.push(Node::row(vec![
            Node::badge("radar channel", Status::Warning),
            Node::body("This channel is shared with radar: after a restart the radio waits at least a minute before sending."),
        ]));
    }
    Node::column(vec![Node::card(card), Node::card(settings_card)])
}

fn facts_table(rows: &[(&str, &str, String)]) -> Node<Action> {
    let rows =
        rows.iter().map(|(plain, expert, value)| vec![Node::body(*plain), Node::muted(*expert), Node::body(value.clone())]).collect();
    let columns = vec![ColumnName::new("what", "setting"), ColumnName::new("expert term", "term"), ColumnName::new("now", "value")];
    Node::Table { columns, rows }
}

fn channel_text(on_air: &OnAir) -> String {
    match (on_air.channel, on_air.frequency_mhz) {
        (Some(c), Some(f)) => format!("{c} ({f} MHz)"),
        (Some(c), None) => c.to_string(),
        _ => "unknown".into(),
    }
}

fn security_label(security: Security) -> &'static str {
    match security {
        Security::Wpa2 => "WPA2",
        Security::Wpa2Wpa3 => "WPA2 + WPA3",
        Security::Wpa3 => "WPA3",
    }
}

pub fn band_label(band: Band) -> &'static str {
    match band {
        Band::TwoPointFour => "2.4",
        Band::Five => "5",
    }
}

fn yes_no(on: bool) -> String {
    if on { "yes" } else { "no" }.to_string()
}

/// The concept: this job with its ways, best first.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(WirelessNetwork, vec![Box::new(hostapd::Hostapd), Box::new(nm_hotspot::NmHotspot)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings {
            interface: "wlp3s0".into(),
            bridge: "br-wick".into(),
            name: "Wick".into(),
            password: "a-good-password".into(),
            ..Settings::default()
        }
    }

    #[test]
    fn a_short_password_is_a_problem() {
        assert!(check_password("short").is_some());
        assert!(check_password(&"x".repeat(63)).is_none());
        assert!(check_password(&"x".repeat(64)).is_some());
        assert!(check_password(" leading-space").is_some());
    }

    #[test]
    fn an_empty_name_is_a_problem() {
        let s = Settings { name: String::new(), ..settings() };
        assert!(check(&s).iter().any(|p| p.setting.as_deref() == Some("name")));
    }

    #[test]
    fn eighty_mhz_on_2_4_ghz_is_a_problem() {
        let problems = check_channel(Band::TwoPointFour, 6, 80);
        assert!(problems.iter().any(|p| p.says.contains("80 MHz only exists on 5 GHz")));
    }

    #[test]
    fn channel_165_cannot_be_wide() {
        assert!(check_channel(Band::Five, 165, 80).iter().any(|p| p.says.contains("only be 20 MHz")));
        assert!(check_channel(Band::Five, 165, 20).is_empty());
    }

    #[test]
    fn a_5_ghz_channel_on_the_2_4_band_is_a_problem() {
        assert!(check_channel(Band::TwoPointFour, 36, 20).iter().any(|p| p.says.contains("not a 2.4 GHz channel")));
    }

    #[test]
    fn an_unknown_country_is_refused_rather_than_guessed() {
        let s = Settings { country: "BO".into(), ..settings() };
        assert!(check(&s).iter().any(|p| p.says.contains("country \"BO\"")));
    }

    #[test]
    fn a_radar_channel_warns_about_the_wait() {
        let new = Settings { channel: 100, ..settings() };
        assert!(notice(&settings(), &new).contains("shared with radar"));
    }

    #[test]
    fn a_hostile_network_name_is_refused() {
        let s = Settings { name: "Wick\nwpa=0".into(), ..settings() };
        assert!(check(&s).iter().any(|p| p.setting.as_deref() == Some("name")));
    }
}
