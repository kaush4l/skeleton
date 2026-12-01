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
//! Nothing in this file names a way: what only one way needs (the bridge
//! hostapd joins, the hostapd file, the NetworkManager profile) lives in
//! that way's own types, and so do the numbers only one way can tune (how
//! many devices hostapd lets join, how often it announces the name: the
//! hostapd way's own parameters; NetworkManager's hotspot has none). A
//! third way is a new file and one more `.way(...)` in [`concept`].
//!
//! Expert terms: an 802.11 access point ("AP mode"); security is WPA2
//! (pre-shared key, CCMP) or WPA3 (SAE, the "dragonfly" handshake, RFC 7664)
//! or both at once ("transition mode"); WPA3 requires protected management
//! frames (802.11w). A 5 GHz channel can be 20, 40 or 80 MHz wide inside a
//! fixed block; channels 52-64 and 100-144 are shared with radar (DFS) and
//! the radio must listen for at least a minute before it may send there,
//! which only some radios can do as an access point. Both ways read the
//! radio's own rules (`iw phy`), and a channel the radio may not start a
//! network on is refused here, before any plan.

pub mod hostapd;
pub mod nm_hotspot;

use std::fmt;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Choice, ColumnName, Field, FieldKind, Job, Node, Problem, Status, Tuning};

use crate::net::is_interface_name;
use crate::programs::iw::RadioRules;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "wireless-network",
    title: "Wireless network",
    expert: "Wi-Fi access point (IEEE 802.11, WPA2/WPA3)",
    summary: "The radio network phones and laptops join.",
    // The numbers that tune the radio are the hostapd way's own
    // (`hostapd::PARAMETERS`): NetworkManager's hotspot cannot set them.
    parameters: &[],
    guide: include_str!("../../../../../docs/manual/wireless-network.md"),
    source: file!(),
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

/// The longest network name, in bytes (IEEE 802.11: an SSID is 0 to 32 octets).
pub const SSID_MOST_BYTES: usize = 32;

/// How long a WPA passphrase may be, in characters (IEEE 802.11i: 8 to 63
/// printable ASCII characters).
pub const PASSPHRASE_CHARS: std::ops::RangeInclusive<usize> = 8..=63;

/// The channel widths this job offers, in MHz.
pub const WIDTHS_MHZ: [u32; 3] = [20, 40, 80];

/// The one 5 GHz channel with no neighbour to pair with in the US list.
pub const LONE_CHANNEL: u32 = 165;

/// How long a radio listens on a radar channel before sending (DFS channel
/// availability check, at least 60 s in ETSI EN 301 893 and FCC rules).
pub const RADAR_LISTEN_SECONDS: u32 = 60;

/// The job.
pub struct WirelessNetwork;

/// A network name (SSID): at most [`SSID_MOST_BYTES`] bytes and no control
/// characters, so it can never start a new line in a settings file. It may
/// be empty only until the owner sets one; [`Job::check`] refuses that.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Ssid(String);

impl Ssid {
    pub fn parse(text: &str) -> Result<Ssid, String> {
        if text.len() > SSID_MOST_BYTES {
            return Err(format!("The network name can be at most {SSID_MOST_BYTES} bytes long."));
        }
        if text.chars().any(|c| c.is_control()) {
            return Err("The network name cannot contain line breaks or control characters.".into());
        }
        Ok(Ssid(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Ssid {
    type Error = String;
    fn try_from(text: String) -> Result<Ssid, String> {
        Ssid::parse(&text)
    }
}

impl From<Ssid> for String {
    fn from(ssid: Ssid) -> String {
        ssid.0
    }
}

/// The Wi-Fi password (WPA passphrase): empty when wickd does not know it,
/// otherwise 8 to 63 printable ASCII characters, not starting or ending with
/// a space. `{:?}` never shows it; [`Passphrase::expose`] gives it to the one
/// place that needs it, the access point's own file.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Passphrase(String);

impl Passphrase {
    pub fn parse(text: &str) -> Result<Passphrase, String> {
        if text.is_empty() {
            return Ok(Passphrase::default());
        }
        match check_password(text) {
            Some(problem) => Err(problem.says),
            None => Ok(Passphrase(text.to_string())),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The password itself: only for the file the access point reads (and
    /// marked secret there, so every display shows "(hidden)").
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Passphrase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_empty() { "Passphrase(not known)" } else { "Passphrase((hidden))" })
    }
}

impl TryFrom<String> for Passphrase {
    type Error = String;
    fn try_from(text: String) -> Result<Passphrase, String> {
        Passphrase::parse(&text)
    }
}

impl From<Passphrase> for String {
    fn from(passphrase: Passphrase) -> String {
        passphrase.0
    }
}

/// What the owner wants. Stored as `wireless-network.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The Wi-Fi is on (the access point sends). Off keeps every other
    /// setting for when it is switched on again; schedules switch it at set
    /// times ("Wi-Fi off at night": `on=off/on`).
    #[serde(default = "switched_on")]
    pub on: bool,
    /// The radio's interface, e.g. `wlp3s0`. Adopted; changed by editing the
    /// settings file, not the page (moving an access point to another radio
    /// is a bigger job than one plan).
    pub interface: String,
    pub country: String,
    /// The network name (SSID).
    pub name: Ssid,
    /// The password (WPA passphrase). Never shown, never logged. Empty when
    /// the way could not read it (NetworkManager keeps it to itself).
    pub password: Passphrase,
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
    /// Only to read files kept before the radio's numbers became the
    /// hostapd way's own (`way_settings` -> `tuning`). It must be empty:
    /// [`Job::check_file`] refuses a file that still keeps values here and
    /// says where they go now. Never written.
    #[serde(default, rename = "tuning", skip_serializing)]
    pub old_tuning: Tuning,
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

/// A settings file from before the on/off switch means "on".
fn switched_on() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            on: true,
            interface: String::new(),
            country: "US".into(),
            name: Ssid::default(),
            password: Passphrase::default(),
            band: Band::Five,
            channel: 36,
            width: 80,
            security: Security::Wpa2Wpa3,
            hidden: false,
            isolation: false,
            old_tuning: Tuning::default(),
        }
    }
}

/// What the machine is doing, as this job sees it. Both ways fill every
/// fact, each from its own source; what only one way needs for planning is
/// in that way's own facts, not here.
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
    /// What was read and needs the owner's eye (an old hostapd), in
    /// sentences.
    pub warnings: Vec<String>,
    /// Every access-point interface the machine has.
    pub access_points: Vec<String>,
    /// The rules of the radio behind the interface in use (`iw phy`): which
    /// channels it may start a network on. `None` when they could not be
    /// read; then radar channels are refused, since nothing says the radio
    /// can listen for radar.
    pub radio: Option<RadioRules>,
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
        fields(settings)
    }

    fn take(&self, settings: &mut Settings, changes: &Changes) -> Vec<Problem> {
        take_changes(settings, changes)
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        let mut problems = check(settings);
        if problems.is_empty() && settings.on {
            problems.extend(check_radio(settings, seen.radio.as_ref()));
        }
        problems
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        if settings.old_tuning.is_empty() {
            return Vec::new();
        }
        vec![Problem::general(format!(
            "wireless-network.json keeps {} under \"settings\" -> \"tuning\", where wick kept the radio's numbers before they became the hostapd way's own. Move them to \"way_settings\" -> \"tuning\" in the same file.",
            settings.old_tuning.keys().join(", ")
        ))]
    }
}

/// The radio found for these settings, read with `iw dev` (which interface
/// belongs to which radio) and `iw phy` (each radio's rules). Both ways
/// ask the same two questions and fill [`Seen::radio`] with this.
pub fn radio_rules(settings: &Settings, seen: &Seen, devices: Option<&str>, radios: Option<&str>) -> Option<RadioRules> {
    let interface = interface(settings, seen)?;
    let phy = crate::programs::iw::parse_devices(devices?).into_iter().find(|r| r.interface == interface)?.phy;
    crate::programs::iw::parse_radios(radios?).into_iter().find(|r| r.phy == phy)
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
            "on",
            "Wi-Fi on",
            "access point enabled (hostapd running, or the profile up)",
            "Off stops the Wi-Fi: every Wi-Fi device drops, and the other settings are kept for when it is on again. Schedules can switch it at set times (Wi-Fi off at night).",
            FieldKind::Toggle,
            toggle(s.on),
        ),
        Field::new(
            "name",
            "Network name",
            "SSID (1 to 32 bytes)",
            "The name devices show in their Wi-Fi list.",
            FieldKind::Text { max_len: SSID_MOST_BYTES },
            s.name.as_str(),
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
            "How joining is protected. WPA2 + WPA3 lets new devices use the stronger WPA3 while old ones still join, but an attacker nearby can make a device fall back to WPA2 and try passwords against it. WPA3 only closes that door and tells devices never to fall back for this network again; choose it once every device has WPA3.",
            FieldKind::Choice {
                options: vec![
                    Choice::new("wpa2-wpa3", "WPA2 + WPA3 (old and new devices; WPA2 can be forced)"),
                    Choice::new("wpa3", "WPA3 only (safest; every device must have WPA3)"),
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
/// for shape against the fields; the name and the password are read into
/// their checked types here; meaning is checked afterwards in [`check`].
fn take_changes(s: &mut Settings, changes: &Changes) -> Vec<Problem> {
    let mut problems = Vec::new();
    if let Some(name) = changes.get("name") {
        match Ssid::parse(name) {
            Ok(name) => s.name = name,
            Err(why) => problems.push(Problem::about("name", why)),
        }
    }
    if let Some(password) = changes.get("password") {
        match Passphrase::parse(password) {
            Ok(password) => s.password = password,
            Err(why) => problems.push(Problem::about("password", why)),
        }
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
    if let Some(on) = changes.get("on") {
        s.on = on == "on";
    }
    if let Some(hidden) = changes.get("hidden") {
        s.hidden = hidden == "on";
    }
    if let Some(isolation) = changes.get("isolation") {
        s.isolation = isolation == "on";
    }
    problems
}

// ---------------------------------------------------------------------------
// Checks: why settings cannot be applied, in plain words. These hold for
// every way; each way adds what it alone cannot do.
// ---------------------------------------------------------------------------

fn check(s: &Settings) -> Vec<Problem> {
    let mut problems = Vec::new();
    if s.name.as_str().is_empty() {
        problems.push(Problem::about("name", "The network name must be 1 to 32 bytes long, with no line breaks or control characters."));
    }
    if !is_interface_name(&s.interface) {
        problems.push(Problem::general("The radio's name in wireless-network.json must be an interface name like wlp3s0."));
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
    if !PASSPHRASE_CHARS.contains(&password.chars().count()) {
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

/// Is this channel shared with radar (DFS)? On 5 GHz, 52 to 144; every 40
/// and 80 MHz block there is all radar or all not, so the first channel
/// says it for the whole block.
pub fn is_radar(band: Band, channel: u32) -> bool {
    band == Band::Five && RADAR_CHANNELS.contains(&channel)
}

/// What the radio itself allows (`iw phy`): a channel it lists as disabled
/// or "no IR" cannot carry a network it starts; a radar channel needs a
/// radio that can listen for radar as an access point at this width.
fn check_radio(s: &Settings, radio: Option<&RadioRules>) -> Vec<Problem> {
    let problem = |says: String| vec![Problem::about("channel", says)];
    let radar = is_radar(s.band, s.channel);
    let Some(radio) = radio else {
        if radar {
            return problem(format!(
                "The radio's channel rules (iw phy) could not be read, so nothing says this radio can listen for radar as an access point. Pick a channel outside {} to {}.",
                RADAR_CHANNELS.start(),
                RADAR_CHANNELS.end()
            ));
        }
        return Vec::new();
    };
    let Some(rule) = radio.channel(s.channel, s.band == Band::Five) else {
        return problem(format!("The radio ({}) does not list channel {} at all.", radio.phy, s.channel));
    };
    if rule.disabled {
        return problem(format!("The radio ({}) may not use channel {} here.", radio.phy, s.channel));
    }
    if radar && !radio.radar_widths_mhz.contains(&s.width) {
        return problem(format!(
            "Channel {} is shared with radar, and this radio ({}) cannot listen for radar as an access point at {} MHz. Pick a channel outside {} to {}.",
            s.channel,
            radio.phy,
            s.width,
            RADAR_CHANNELS.start(),
            RADAR_CHANNELS.end()
        ));
    }
    if rule.no_ir && !radar {
        return problem(format!(
            "The radio ({}) may not start a network on channel {} (no initiating radiation there).",
            radio.phy, s.channel
        ));
    }
    Vec::new()
}

fn check_channel(band: Band, channel: u32, width: u32) -> Vec<Problem> {
    let problem = |says: String| vec![Problem::about("channel", says)];
    if !WIDTHS_MHZ.contains(&width) {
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
            if channel == LONE_CHANNEL && width > 20 {
                return problem(format!("Channel {LONE_CHANNEL} has no neighbour to pair with; it can only be 20 MHz wide."));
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
    if is_radar(new.band, new.channel) {
        says.push(format!(
            "Channel {} is shared with radar: the radio listens for at least {RADAR_LISTEN_SECONDS} s before it sends, so Wi-Fi is off for over a minute.",
            new.channel
        ));
    }
    says.join(" ")
}

// ---------------------------------------------------------------------------
// The page: the facts.
// ---------------------------------------------------------------------------

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("radio"), Node::heading("On the air now")];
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
    for warning in &seen.warnings {
        card.push(Node::row(vec![Node::badge("check", Status::Warning), Node::body(warning.clone())]));
    }
    let mut settings_card = vec![Node::anchor("network"), Node::anchor("advanced"), Node::heading("Settings")];
    settings_card.push(facts_table(&[
        ("Network name", "SSID", s.name.as_str().to_string()),
        ("Password", "passphrase", if s.password.is_empty() { "not known to wickd".into() } else { "set (never shown)".into() }),
        ("Security", "key management", security_label(s.security).into()),
        ("Band and channel", "hw_mode / channel", format!("{} GHz, channel {}, {} MHz", band_label(s.band), s.channel, s.width)),
        ("Wi-Fi on", "access point enabled", yes_no(s.on)),
        ("Name hidden", "ignore_broadcast_ssid", yes_no(s.hidden)),
        ("Devices kept apart", "ap_isolate", yes_no(s.isolation)),
    ]));
    if is_radar(s.band, s.channel) {
        settings_card.push(Node::row(vec![
            Node::badge("radar channel", Status::Warning),
            Node::body("This channel is shared with radar: after a restart the radio waits at least a minute before sending."),
        ]));
    }
    let not_here = Node::not_here(&[
        (
            "who-may-join",
            "A list of which devices may join (MAC filter): not offered. A hardware address is sent in the clear and easy to copy, so it keeps nobody out; the password (WPA2/WPA3) is the lock. Access rules can keep one device off the internet.",
        ),
        (
            "roaming",
            "Handing devices between several access points (802.11r/k/v, usteer, DAWN): not built; the board has one access point.",
        ),
        (
            "scan",
            "A survey of the other networks around (channel analysis): not built; the radio is busy being the access point.",
        ),
    ]);
    Node::column(vec![Node::card(card), Node::card(settings_card), not_here])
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
    crate::concept::Concept::new(WirelessNetwork).way(hostapd::Hostapd).way(nm_hotspot::NmHotspot).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings {
            interface: "wlp3s0".into(),
            name: Ssid::parse("Wick").unwrap_or_default(),
            password: Passphrase::parse("a-good-password").unwrap_or_default(),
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
        let s = Settings { name: Ssid::default(), ..settings() };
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
    fn a_hostile_network_name_cannot_even_be_held() {
        assert!(Ssid::parse("Wick\nwpa=0").is_err());
        assert!(Ssid::parse(&"x".repeat(33)).is_err());
        let file = r#""Wick\nwpa=0""#;
        assert!(serde_json::from_str::<Ssid>(file).is_err(), "nor read from a hand-edited file");
    }

    #[test]
    fn a_password_never_shows_in_debug_output() {
        let s = settings();
        assert!(!format!("{s:?}").contains("a-good-password"));
        assert!(serde_json::from_str::<Passphrase>("\"short\"").is_err());
    }
}
