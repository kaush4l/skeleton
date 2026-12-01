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
//!
//! More than one network on the radio (multiple BSS): a guest network
//! with its own name and password, in the guest network's bridge, guests
//! kept apart (`ap_isolate`). Helping devices choose: 802.11k (neighbour
//! reports) and 802.11v (BSS transition management); 802.11r (fast
//! transition, FT-PSK) is offered but off, since it helps only with a
//! second access point. Transmit power can be capped within the radio's
//! legal limit for the channel. A site survey listens to the networks
//! around, only when the owner asks, on a radio that can do it while it is
//! an access point. WPA2/WPA3-Enterprise sends each login to a RADIUS
//! server (IEEE 802.1X, RFC 2865, RFC 3579). Not offered, with reasons on
//! the page: WPS (its PIN can be guessed, and push-button lets in whoever
//! presses first), mesh and WDS (this radio cannot be a mesh point or carry
//! 4-address frames).

pub mod hostapd;
pub mod nm_hotspot;

use std::fmt;
use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Choice, ColumnName, Field, FieldKind, Job, Node, Problem, Status, Tuning};

use crate::net::is_interface_name;
use crate::programs::iw::{Neighbour, RadioRules};
use crate::programs::wpa::Passphrase;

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
    wickd: wick_core::FromWickd {
        at_restart: wick_core::AtRestart::PlannedAgain {
            why: "whether the access point is on: hostapd's unit may not start by itself",
            watched: false,
        },
        ..wick_core::FromWickd::NOTHING
    },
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

/// The channel widths this job offers, in MHz.
pub const WIDTHS_MHZ: [u32; 3] = [20, 40, 80];

/// The one 5 GHz channel with no neighbour to pair with in the US list.
pub const LONE_CHANNEL: u32 = 165;

/// How long a radio listens on a radar channel before sending (DFS channel
/// availability check, at least 60 s in ETSI EN 301 893 and FCC rules).
pub const RADAR_LISTEN_SECONDS: u32 = 60;

/// The first channel of each 80 MHz block of four 20 MHz channels (US).
pub const BLOCKS_80: &[u32] = &[36, 52, 100, 116, 132, 149];

/// The transmit power caps the form offers, in dBm (1 mW to 1 W). The
/// radio's own legal limit for the channel (`iw phy`) may be lower; a cap
/// above it is refused.
pub const POWER_DBM: std::ops::RangeInclusive<u32> = 1..=30;

/// The RADIUS authentication port (RFC 2865 section 3).
pub const RADIUS_PORT: u16 = 1812;

/// How long a RADIUS shared secret may be, in characters. RFC 2865
/// section 3 prefers at least 16 octets; 128 is wick's own upper bound.
pub const RADIUS_SECRET_CHARS: std::ops::RangeInclusive<usize> = 16..=128;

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
    /// A second network on this radio for visitors (a guest SSID).
    #[serde(default)]
    pub guest: Guest,
    /// 802.11k: answer devices that ask which access points are near
    /// (`rrm_neighbor_report`).
    #[serde(default)]
    pub neighbour_report: bool,
    /// 802.11v: the access point may suggest a better one to a device
    /// (`bss_transition`).
    #[serde(default)]
    pub transition_help: bool,
    /// 802.11r: fast handover between access points of this network
    /// (FT-PSK). Off unless chosen: with one access point there is nowhere
    /// to hand over to, and some older devices cannot join a network that
    /// offers it.
    #[serde(default)]
    pub fast_roaming: bool,
    /// The most the radio may send with, in dBm; `None`: as the radio
    /// decides, within its legal limit.
    #[serde(default)]
    pub most_power_dbm: Option<u32>,
    /// With WPA2/WPA3-Enterprise: the RADIUS server that checks each login.
    #[serde(default)]
    pub radius: Radius,
    /// Survey the networks around, now. A one-time request, never stored.
    #[serde(skip)]
    pub survey: bool,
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
    /// WPA2/WPA3-Enterprise: each person logs in with their own name and
    /// password, checked by a RADIUS server (IEEE 802.1X).
    #[serde(rename = "enterprise")]
    Enterprise,
}

/// The guest network: a second name on the same radio, in the guest
/// network's bridge (the Guest network page walls it in).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Guest {
    pub on: bool,
    pub name: Ssid,
    /// Never shown, never logged.
    pub password: Passphrase,
    pub security: GuestSecurity,
    /// Guests cannot reach each other (`ap_isolate`). On unless chosen.
    pub isolation: bool,
}

impl Default for Guest {
    fn default() -> Self {
        Guest { on: false, name: Ssid::default(), password: Passphrase::default(), security: GuestSecurity::Wpa2Wpa3, isolation: true }
    }
}

/// How joining the guest network is protected. Open has no password.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GuestSecurity {
    #[serde(rename = "wpa2-wpa3")]
    Wpa2Wpa3,
    #[serde(rename = "wpa3")]
    Wpa3,
    #[serde(rename = "wpa2")]
    Wpa2,
    #[serde(rename = "open")]
    Open,
}

impl GuestSecurity {
    /// The same protection as the home network's choice, or none.
    pub fn as_security(self) -> Option<Security> {
        match self {
            GuestSecurity::Wpa2Wpa3 => Some(Security::Wpa2Wpa3),
            GuestSecurity::Wpa3 => Some(Security::Wpa3),
            GuestSecurity::Wpa2 => Some(Security::Wpa2),
            GuestSecurity::Open => None,
        }
    }
}

/// The RADIUS server that checks each login with WPA2/WPA3-Enterprise
/// (hostapd's RADIUS client: `auth_server_addr`, `auth_server_port`,
/// `auth_server_shared_secret`), a second one asked when the first does
/// not answer, and whether the servers are told who was joined and for how
/// long (accounting, RFC 2866: `acct_server_addr`, port 1813). Both use the
/// same port for logins and the same secret (round-3 judging NW3-22).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Radius {
    /// The server's address; `None` until the owner sets one.
    pub server: Option<IpAddr>,
    pub port: u16,
    /// The secret the router and the server share. Never shown.
    pub secret: RadiusSecret,
    /// A second server, asked when the first does not answer.
    pub backup: Option<IpAddr>,
    /// Tell the servers who joined and for how long (RADIUS accounting).
    pub accounting: bool,
}

impl Default for Radius {
    fn default() -> Self {
        Radius { server: None, port: RADIUS_PORT, secret: RadiusSecret::default(), backup: None, accounting: false }
    }
}

/// The RADIUS accounting port (RFC 2866, section 3), the same on every
/// server wick knows of; not a choice.
pub const RADIUS_ACCOUNTING_PORT: u16 = 1813;

/// A RADIUS shared secret: empty while unknown, otherwise
/// [`RADIUS_SECRET_CHARS`] printable ASCII characters, not starting or
/// ending with a space, so it can never start a new line in a settings
/// file. `{:?}` never shows it.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RadiusSecret(String);

impl RadiusSecret {
    pub fn parse(text: &str) -> Result<RadiusSecret, String> {
        if text.is_empty() {
            return Ok(RadiusSecret::default());
        }
        let (least, most) = (RADIUS_SECRET_CHARS.start(), RADIUS_SECRET_CHARS.end());
        if !RADIUS_SECRET_CHARS.contains(&text.len()) {
            return Err(format!("The RADIUS secret must be {least} to {most} characters long (RFC 2865 asks for at least 16)."));
        }
        if !text.chars().all(|c| c.is_ascii_graphic() || c == ' ') || text.starts_with(' ') || text.ends_with(' ') {
            return Err("The RADIUS secret may hold letters, digits, spaces and the symbols on a US keyboard, and cannot start or end with a space.".into());
        }
        Ok(RadiusSecret(text.to_string()))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The secret itself: only for the file hostapd reads (marked secret
    /// there, so every display shows "(hidden)").
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for RadiusSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_empty() { "RadiusSecret(not known)" } else { "RadiusSecret((hidden))" })
    }
}

impl TryFrom<String> for RadiusSecret {
    type Error = String;
    fn try_from(text: String) -> Result<RadiusSecret, String> {
        RadiusSecret::parse(&text)
    }
}

impl From<RadiusSecret> for String {
    fn from(secret: RadiusSecret) -> String {
        secret.0
    }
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
            guest: Guest::default(),
            neighbour_report: false,
            transition_help: false,
            fast_roaming: false,
            most_power_dbm: None,
            radius: Radius::default(),
            survey: false,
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
    /// Other networks this radio sends now (the guest network).
    pub also_on_air: Vec<OnAir>,
    /// How loud the radio sends now, in mBm (hundredths of a dBm), if read.
    pub power_mbm: Option<i32>,
    /// The networks the radio heard in its last survey; `None` when they
    /// could not be read.
    pub survey: Option<Vec<Neighbour>>,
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
            problems.extend(check_radio_more(settings, seen.radio.as_ref()));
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
    let mut fields = vec![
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
                    Choice::new("enterprise", "WPA2/WPA3-Enterprise (each person logs in; needs a RADIUS server)"),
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
            "Which slice of the air to use. Pick one your neighbours use less (a survey shows them). Channels marked radar wait a minute before sending.",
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
        Field::new(
            "survey",
            "Survey the air now",
            "site survey: iw dev <radio> scan ap-force (never stored)",
            "Listen to the other Wi-Fi networks around, to pick a quieter channel. The radio leaves its channel for a moment on each channel it listens to: devices may pause, and a few drivers drop them. Only when you ask, and as a change of its own.",
            FieldKind::Toggle,
            "off",
        ),
    ];
    fields.extend(guest_fields(&s.guest));
    fields.extend(roaming_fields(s));
    fields.extend(radius_fields(&s.radius));
    fields.push(
        Field::new(
            "transmit_power",
            "Transmit power",
            "tx power cap: iw dev <radio> set txpower limit <mBm> (or auto)",
            "How loud the radio may send. As the radio decides is the most its legal limit allows on this channel. Lower reaches less far: fewer neighbours hear it, and devices at the far end may lose the Wi-Fi.",
            FieldKind::Choice { options: power_choices() },
            s.most_power_dbm.map_or("auto".to_string(), |dbm| dbm.to_string()),
        )
        .advanced(),
    );
    fields
}

fn guest_fields(g: &Guest) -> Vec<Field> {
    let toggle = |on: bool| if on { "on" } else { "off" };
    vec![
        Field::new(
            "guest_on",
            "Guest Wi-Fi on",
            "second BSS on this radio (hostapd bss=), in the guest bridge",
            "A second Wi-Fi name on the same radio for visitors. It joins the guest network (the Guest network page), which reaches the internet and nothing else. It goes on only once that network and its wall are there.",
            FieldKind::Toggle,
            toggle(g.on),
        ),
        Field::new(
            "guest_name",
            "Guest network name",
            "guest SSID (1 to 32 bytes)",
            "The name visitors see in their Wi-Fi list. It must differ from the home network's name.",
            FieldKind::Text { max_len: SSID_MOST_BYTES },
            g.name.as_str(),
        ),
        Field::new(
            "guest_password",
            "Guest password",
            "guest WPA passphrase (8 to 63 characters)",
            "What visitors type to join. Leave empty to keep the current one. It must differ from the home password.",
            FieldKind::Secret { max_len: 63 },
            "",
        ),
        Field::new(
            "guest_security",
            "Guest security",
            "WPA2-PSK / WPA3-SAE / transition mode / open",
            "How joining the guest Wi-Fi is protected. Open needs no password: anyone nearby can join it, and anyone nearby can read what a guest sends that is not itself encrypted (most websites are).",
            FieldKind::Choice {
                options: vec![
                    Choice::new("wpa2-wpa3", "WPA2 + WPA3"),
                    Choice::new("wpa3", "WPA3 only"),
                    Choice::new("wpa2", "WPA2 only"),
                    Choice::new("open", "Open (no password: anyone nearby joins and can listen)"),
                ],
            },
            guest_security_value(g.security),
        ),
        Field::new(
            "guest_isolation",
            "Keep guests apart",
            "client isolation on the guest BSS (ap_isolate)",
            "Guests reach the internet but not each other's phones. On unless you choose otherwise.",
            FieldKind::Toggle,
            toggle(g.isolation),
        ),
    ]
}

fn roaming_fields(s: &Settings) -> Vec<Field> {
    let toggle = |on: bool| if on { "on" } else { "off" };
    vec![
        Field::new(
            "neighbour_report",
            "Tell devices about access points near",
            "802.11k neighbour report (rrm_neighbor_report)",
            "A phone may ask which access points of this network are near, to move faster when the signal fades. With one access point the answer names only this one.",
            FieldKind::Toggle,
            toggle(s.neighbour_report),
        )
        .advanced(),
        Field::new(
            "transition_help",
            "Suggest a better access point",
            "802.11v BSS transition management (bss_transition)",
            "Lets the router suggest to a phone that another access point would serve it better. With one access point there is no other to suggest; it does no harm.",
            FieldKind::Toggle,
            toggle(s.transition_help),
        )
        .advanced(),
        Field::new(
            "fast_roaming",
            "Fast handover between access points",
            "802.11r fast BSS transition (FT-PSK, ft_psk_generate_local)",
            "Lets a phone move between access points of this network without logging in again. Off unless you choose it: it helps only with a second access point of the same name and password, and some older devices cannot join a network that offers it.",
            FieldKind::Toggle,
            toggle(s.fast_roaming),
        )
        .advanced(),
    ]
}

fn radius_fields(r: &Radius) -> Vec<Field> {
    vec![
        Field::new(
            "radius_server",
            "RADIUS server",
            "auth_server_addr (IPv4 or IPv6 address)",
            "With Enterprise security: the address of the server that checks each person's login. It is not on the router.",
            FieldKind::Text { max_len: RADIUS_ADDRESS_MOST },
            r.server.map_or(String::new(), |a| a.to_string()),
        ),
        Field::new(
            "radius_secret",
            "RADIUS secret",
            "auth_server_shared_secret (16 to 128 characters)",
            "With Enterprise security: the secret the router and the RADIUS server share. Leave empty to keep the current one. Never shown.",
            FieldKind::Secret { max_len: *RADIUS_SECRET_CHARS.end() },
            "",
        ),
        Field::new(
            "radius_port",
            "RADIUS port",
            "auth_server_port (UDP, default 1812, RFC 2865)",
            "With Enterprise security: the server's port for logins. 1812 unless the server says otherwise.",
            FieldKind::Number { min: 1, max: 65_535, unit: "port".into() },
            r.port.to_string(),
        )
        .advanced(),
        Field::new(
            "radius_backup_server",
            "Second RADIUS server",
            "a second auth_server_addr (failover)",
            "With Enterprise security: a second server, asked when the first does not answer. Same port and secret. Leave empty for none.",
            FieldKind::Text { max_len: RADIUS_ADDRESS_MOST },
            r.backup.map_or(String::new(), |a| a.to_string()),
        )
        .advanced(),
        Field::new(
            "radius_accounting",
            "Tell the RADIUS servers who joined",
            "RADIUS accounting (acct_server_addr, port 1813, RFC 2866)",
            "With Enterprise security: the servers are told when each person joins and leaves, and how much they sent, on port 1813 with the same secret.",
            FieldKind::Toggle,
            if r.accounting { "on" } else { "off" },
        )
        .advanced(),
    ]
}

/// The longest text of a server address the form takes (an IPv6 address).
const RADIUS_ADDRESS_MOST: usize = 45;

fn power_choices() -> Vec<Choice> {
    let mut choices = vec![Choice::new("auto", "As the radio decides (up to its legal limit)")];
    for (dbm, milliwatts) in POWER_DBM.rev().zip(MILLIWATTS.iter().rev()) {
        choices.push(Choice::new(&dbm.to_string(), &format!("{dbm} dBm ({milliwatts} mW)")));
    }
    choices
}

/// 1 to 30 dBm in milliwatts, rounded: 10 to the power of (dBm / 10).
const MILLIWATTS: [u32; 30] =
    [1, 2, 2, 3, 3, 4, 5, 6, 8, 10, 13, 16, 20, 25, 32, 40, 50, 63, 79, 100, 126, 158, 200, 251, 316, 398, 501, 631, 794, 1000];

fn guest_security_value(security: GuestSecurity) -> &'static str {
    match security {
        GuestSecurity::Wpa2Wpa3 => "wpa2-wpa3",
        GuestSecurity::Wpa3 => "wpa3",
        GuestSecurity::Wpa2 => "wpa2",
        GuestSecurity::Open => "open",
    }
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
        Security::Enterprise => "enterprise",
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
        Some("enterprise") => s.security = Security::Enterprise,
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
    if let Some(survey) = changes.get("survey") {
        s.survey = survey == "on";
    }
    for (key, switch) in
        [("neighbour_report", &mut s.neighbour_report), ("transition_help", &mut s.transition_help), ("fast_roaming", &mut s.fast_roaming)]
    {
        if let Some(on) = changes.get(key) {
            *switch = on == "on";
        }
    }
    if let Some(power) = changes.get("transmit_power") {
        s.most_power_dbm = power.parse().ok();
    }
    problems.extend(take_guest(&mut s.guest, changes));
    problems.extend(take_radius(&mut s.radius, changes));
    problems
}

fn take_guest(g: &mut Guest, changes: &Changes) -> Vec<Problem> {
    let mut problems = Vec::new();
    if let Some(on) = changes.get("guest_on") {
        g.on = on == "on";
    }
    if let Some(name) = changes.get("guest_name") {
        match Ssid::parse(name) {
            Ok(name) => g.name = name,
            Err(why) => problems.push(Problem::about("guest_name", why)),
        }
    }
    if let Some(password) = changes.get("guest_password") {
        match Passphrase::parse(password) {
            Ok(password) => g.password = password,
            Err(why) => problems.push(Problem::about("guest_password", why)),
        }
    }
    match changes.get("guest_security") {
        Some("wpa2-wpa3") => g.security = GuestSecurity::Wpa2Wpa3,
        Some("wpa3") => g.security = GuestSecurity::Wpa3,
        Some("wpa2") => g.security = GuestSecurity::Wpa2,
        Some("open") => g.security = GuestSecurity::Open,
        _ => {}
    }
    if let Some(isolation) = changes.get("guest_isolation") {
        g.isolation = isolation == "on";
    }
    problems
}

fn take_radius(r: &mut Radius, changes: &Changes) -> Vec<Problem> {
    let mut problems = Vec::new();
    if let Some(server) = changes.get("radius_server").map(str::trim) {
        match server {
            "" => r.server = None,
            text => match text.parse::<IpAddr>() {
                Ok(address) => r.server = Some(address),
                Err(_) => {
                    problems.push(Problem::about("radius_server", format!("\"{text}\" is not an address like 192.168.1.10 or fd00::10.")))
                }
            },
        }
    }
    if let Some(secret) = changes.get("radius_secret") {
        match RadiusSecret::parse(secret) {
            Ok(secret) => r.secret = secret,
            Err(why) => problems.push(Problem::about("radius_secret", why)),
        }
    }
    if let Some(port) = changes.get("radius_port").and_then(|p| p.parse().ok()) {
        r.port = port;
    }
    if let Some(backup) = changes.get("radius_backup_server").map(str::trim) {
        match backup {
            "" => r.backup = None,
            text => match text.parse::<IpAddr>() {
                Ok(address) => r.backup = Some(address),
                Err(_) => problems
                    .push(Problem::about("radius_backup_server", format!("\"{text}\" is not an address like 192.168.1.11 or fd00::11."))),
            },
        }
    }
    if let Some(value) = changes.get("radius_accounting") {
        r.accounting = value == "on";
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
    problems.extend(check_guest(s));
    problems.extend(check_roaming(s));
    problems.extend(check_enterprise(s));
    if s.survey && !s.on {
        problems.push(Problem::about("survey", "Switch the Wi-Fi on first: a survey listens with the access point's radio."));
    }
    problems
}

/// The guest network needs its own name, a password unless it is open,
/// and nothing that would let a guest into the home network.
fn check_guest(s: &Settings) -> Vec<Problem> {
    let g = &s.guest;
    let mut problems = Vec::new();
    if !g.on {
        return problems;
    }
    if g.name.as_str().is_empty() {
        problems.push(Problem::about("guest_name", "Give the guest network a name (1 to 32 bytes)."));
    } else if g.name == s.name {
        problems.push(Problem::about(
            "guest_name",
            "The guest network needs a name of its own; with the home network's name, devices could not tell the two apart.",
        ));
    }
    if g.security != GuestSecurity::Open && g.password.is_empty() {
        problems.push(Problem::about("guest_password", "Set a guest password, or choose Open for a network without one."));
    }
    if !g.password.is_empty() && g.password == s.password {
        problems.push(Problem::about(
            "guest_password",
            "The guest password must differ from the home password, or a guest could join the home network with it.",
        ));
    }
    problems
}

/// 802.11r as wick writes it is FT-PSK with keys made on this access
/// point (`ft_psk_generate_local`). FT-SAE and FT-EAP need the access
/// points to share keys with each other (hostapd's `r0kh`/`r1kh` lists),
/// which is not written.
fn check_roaming(s: &Settings) -> Vec<Problem> {
    let says = match (s.fast_roaming, s.security) {
        (true, Security::Wpa3) => "With WPA3 only, fast handover would need FT-SAE, whose keys the access points must share with each other (lists wick does not write yet). Use WPA2 + WPA3, or leave fast handover off.",
        (true, Security::Enterprise) => "With Enterprise security, fast handover would need FT-EAP, whose keys the access points must share with each other (lists wick does not write yet). Leave fast handover off.",
        _ => return Vec::new(),
    };
    vec![Problem::about("fast_roaming", says)]
}

/// Enterprise security needs the RADIUS server's address and secret.
fn check_enterprise(s: &Settings) -> Vec<Problem> {
    let mut problems = Vec::new();
    if s.security != Security::Enterprise {
        return problems;
    }
    match s.radius.server {
        None => problems.push(Problem::about("radius_server", "Enterprise security needs the RADIUS server's address.")),
        Some(address) if address.is_unspecified() || address.is_multicast() => {
            problems.push(Problem::about("radius_server", format!("{address} cannot be a RADIUS server: give the server's own address.")))
        }
        Some(_) => {}
    }
    if s.radius.secret.is_empty() {
        problems.push(Problem::about("radius_secret", "Enterprise security needs the secret the router shares with the RADIUS server."));
    }
    match s.radius.backup {
        Some(address) if address.is_unspecified() || address.is_multicast() => problems
            .push(Problem::about("radius_backup_server", format!("{address} cannot be a RADIUS server: give the server's own address."))),
        Some(address) if Some(address) == s.radius.server => problems
            .push(Problem::about("radius_backup_server", "The second RADIUS server is the first one; leave it empty or give another.")),
        _ => {}
    }
    problems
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

/// What else the radio's rules (`iw phy`) decide: the width its abilities
/// allow, the most power on this channel, a second network, a survey.
fn check_radio_more(s: &Settings, radio: Option<&RadioRules>) -> Vec<Problem> {
    let mut problems = Vec::new();
    let Some(radio) = radio else {
        if s.guest.on {
            problems.push(Problem::about(
                "guest_on",
                "The radio's rules (iw phy) could not be read, so nothing says it can send a second network name.",
            ));
        }
        if s.survey {
            problems.push(Problem::about("survey", "The radio's rules (iw phy) could not be read, so nothing says it can listen to other networks while it is the access point."));
        }
        return problems;
    };
    let five = s.band == Band::Five;
    if let Some(abilities) = radio.abilities(five) {
        let forty = abilities.ht.is_some_and(|ht| ht & HT_40_MHZ != 0);
        if s.width >= 40 && !forty {
            problems
                .push(Problem::about("width", format!("This radio ({}) cannot use 40 MHz on this band (iw phy); use 20 MHz.", radio.phy)));
        } else if s.width == 80 && abilities.vht.is_none() {
            problems.push(Problem::about(
                "width",
                format!("This radio ({}) has no 802.11ac (VHT) on 5 GHz, so it cannot use 80 MHz (iw phy).", radio.phy),
            ));
        }
    }
    let limit = radio.channel(s.channel, five).and_then(|c| c.most_power_mbm);
    if let (Some(dbm), Some(limit)) = (s.most_power_dbm, limit) {
        if i64::from(dbm) * 100 > i64::from(limit) {
            let most = f64::from(limit) / 100.0;
            problems.push(Problem::about(
                "transmit_power",
                format!("On channel {} this radio may send at most {most} dBm (iw phy); choose that or less.", s.channel),
            ));
        }
    }
    if s.guest.on && radio.most_access_points.unwrap_or(0) < 2 {
        problems.push(Problem::about(
            "guest_on",
            format!("This radio ({}) does not list two access points at once among its interface combinations (iw phy), so it cannot send a second network name.", radio.phy),
        ));
    }
    if s.survey && !radio.scans_as_access_point {
        problems.push(Problem::about(
            "survey",
            format!("This radio ({}) cannot listen to other networks while it is the access point (iw phy does not say \"AP scan\"). A survey would need the Wi-Fi off; it is not offered.", radio.phy),
        ));
    }
    problems
}

/// The bit of the HT capability field that says the radio can use 40 MHz
/// ("Supported Channel Width Set", bit 1 of the HT Capability Information
/// field, IEEE 802.11-2020).
pub const HT_40_MHZ: u16 = 0x0002;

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
    match (old.guest.on, new.guest.on) {
        (false, true) => {
            says.push(format!("The guest network \"{}\" goes on the air, in the guest network only.", new.guest.name.as_str()))
        }
        (true, false) => says.push("The guest network goes off the air: every guest drops.".to_string()),
        _ => {}
    }
    if new.fast_roaming && !old.fast_roaming {
        says.push("If a device cannot join any more, it may be one that cannot handle fast handover: switch it off again.".to_string());
    }
    says.join(" ")
}

/// The 802.11r mobility domain (4 hex digits) for a network name: the same
/// name gives the same domain on every wick access point, so two of them
/// with one name hand devices over (another make of access point needs it
/// set by hand). FNV-1a (32 bits) of the name, folded to 16 bits.
pub fn mobility_domain(name: &Ssid) -> String {
    let hash = name.as_str().bytes().fold(0x811c_9dc5u32, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193));
    format!("{:04x}", (hash >> 16) ^ (hash & 0xffff))
}

/// The 20 MHz channels a network on `channel` at `width` covers: itself at
/// 20 MHz, its pair at 40 (the HT40+/- rule), its block of four at 80.
pub fn channels_in_block(band: Band, channel: u32, width: u32) -> Vec<u32> {
    match (band, width) {
        (Band::Five, 80) => match BLOCKS_80.iter().find(|&&first| (first..first + 16).contains(&channel)) {
            Some(first) => vec![*first, first + 4, first + 8, first + 12],
            None => vec![channel],
        },
        (Band::Five, 40) => {
            let from = if channel >= 149 { 149 } else { 36 };
            let first = if ((channel - from) / 4).is_multiple_of(2) { channel } else { channel - 4 };
            vec![first, first + 4]
        }
        _ => vec![channel],
    }
}

/// One channel's share of the air in a survey: how many networks were heard
/// with it as their main channel, and the strongest of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelUse {
    pub channel: u32,
    pub networks: usize,
    pub strongest_dbm: Option<i32>,
}

/// The networks heard, counted per 20 MHz channel of the band in use (the
/// channel numbers come from the radio's own list, `iw phy`).
pub fn channel_use(s: &Settings, heard: &[Neighbour], radio: &RadioRules) -> Vec<ChannelUse> {
    let five = s.band == Band::Five;
    // Each channel of the band in use, in the radio's own order, with the
    // networks heard on its frequency.
    let on_band = radio.channels.iter().filter(|c| radio.channel(c.number, five) == Some(*c));
    on_band
        .filter_map(|c| {
            let here: Vec<&Neighbour> = heard.iter().filter(|n| n.frequency_mhz == Some(c.frequency_mhz)).collect();
            let strongest_dbm = here.iter().filter_map(|n| n.signal_dbm).max();
            (!here.is_empty()).then_some(ChannelUse { channel: c.number, networks: here.len(), strongest_dbm })
        })
        .collect()
}

/// The quietest channel this radio may start a network on, at the width in
/// use: the fewest networks heard in its block, then the weakest of them.
/// Only channels the settings' own checks and the radio's rules allow.
pub fn quietest_channel(s: &Settings, heard: &[Neighbour], radio: &RadioRules) -> Option<u32> {
    let uses = channel_use(s, heard, radio);
    let candidates: Vec<u32> = match s.band {
        Band::Five => CHANNELS_5.to_vec(),
        Band::TwoPointFour => CHANNELS_2_4.collect(),
    };
    let busy = |channel: u32| {
        let block = channels_in_block(s.band, channel, s.width);
        let here: Vec<&ChannelUse> = uses.iter().filter(|u| block.contains(&u.channel)).collect();
        (here.iter().map(|u| u.networks).sum::<usize>(), here.iter().filter_map(|u| u.strongest_dbm).max().unwrap_or(i32::MIN))
    };
    candidates
        .into_iter()
        .filter(|&channel| {
            let at = Settings { channel, ..s.clone() };
            check_channel(at.band, channel, at.width).is_empty() && check_radio(&at, Some(radio)).is_empty()
        })
        .min_by_key(|&channel| busy(channel))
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
                ("Sending power", "txpower", seen.power_mbm.map_or("unknown".into(), |p| format!("{} dBm", f64::from(p) / 100.0))),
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
    for other in &seen.also_on_air {
        let name = other.name.clone().unwrap_or_else(|| "(no name)".into());
        card.push(Node::row(vec![Node::badge("also on the air", Status::Ok), Node::body(format!("{name} ({})", other.interface))]));
    }
    card.push(Node::muted(match &seen.radio {
        Some(radio) => format!("The radio's rules and abilities: read from iw phy ({}).", radio.phy),
        None => "The radio's rules and abilities could not be read (iw phy): radar channels, a second network and a survey are refused, and the capability lines stay the board's template.".into(),
    }));
    card.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        card.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    for warning in &seen.warnings {
        card.push(Node::row(vec![Node::badge("check", Status::Warning), Node::body(warning.clone())]));
    }
    Node::column(vec![
        Node::card(card),
        Node::card(settings_card(s)),
        Node::card(guest_card(s)),
        Node::card(survey_card(s, seen)),
        not_here(seen.radio.as_ref()),
    ])
}

fn settings_card(s: &Settings) -> Vec<Node<Action>> {
    let mut card = vec![Node::anchor("network"), Node::anchor("advanced"), Node::anchor("enterprise"), Node::heading("Settings")];
    let mut rows =
        vec![("Network name", "SSID", s.name.as_str().to_string()), ("Security", "key management", security_label(s.security).into())];
    if s.security == Security::Enterprise {
        let server = s.radius.server.map_or("not set".into(), |a| format!("{a}, port {}", s.radius.port));
        rows.push(("RADIUS server", "auth_server_addr", server));
        rows.push(("Second RADIUS server", "failover", s.radius.backup.map_or("none".into(), |a| a.to_string())));
        rows.push((
            "Who joined, told to the servers",
            "accounting",
            if s.radius.accounting { format!("on, port {RADIUS_ACCOUNTING_PORT}") } else { "off".into() },
        ));
        rows.push((
            "RADIUS secret",
            "auth_server_shared_secret",
            if s.radius.secret.is_empty() { "not set".into() } else { "set (never shown)".into() },
        ));
    } else {
        rows.push(("Password", "passphrase", if s.password.is_empty() { "not known to wickd".into() } else { "set (never shown)".into() }));
    }
    rows.extend([
        ("Band and channel", "hw_mode / channel", format!("{} GHz, channel {}, {} MHz", band_label(s.band), s.channel, s.width)),
        ("Transmit power", "txpower", s.most_power_dbm.map_or("as the radio decides".into(), |dbm| format!("at most {dbm} dBm"))),
        ("Wi-Fi on", "access point enabled", yes_no(s.on)),
        ("Name hidden", "ignore_broadcast_ssid", yes_no(s.hidden)),
        ("Devices kept apart", "ap_isolate", yes_no(s.isolation)),
    ]);
    card.push(facts_table(&rows));
    if is_radar(s.band, s.channel) {
        card.push(Node::row(vec![
            Node::badge("radar channel", Status::Warning),
            Node::body("This channel is shared with radar: after a restart the radio waits at least a minute before sending."),
        ]));
    }
    card.push(Node::anchor("roaming"));
    card.push(Node::heading("Moving between access points"));
    let fast = if s.fast_roaming { format!("on (FT-PSK, mobility domain {})", mobility_domain(&s.name)) } else { "off".into() };
    card.push(facts_table(&[
        ("Tell devices about access points near", "802.11k rrm_neighbor_report", yes_no(s.neighbour_report)),
        ("Suggest a better access point", "802.11v bss_transition", yes_no(s.transition_help)),
        ("Fast handover", "802.11r", fast),
    ]));
    card.push(Node::muted("The board has one access point: 802.11k and 802.11v help phones decide sooner, and 802.11r only matters once a second access point sends the same name and password."));
    card
}

fn guest_card(s: &Settings) -> Vec<Node<Action>> {
    let g = &s.guest;
    let mut card = vec![Node::anchor("guest"), Node::heading("Guest Wi-Fi")];
    if !g.on {
        card.push(Node::badge("off", Status::Neutral));
        card.push(Node::body("A second Wi-Fi name on this radio for visitors, in the guest network: the internet and nothing else. It goes on only once the guest network and its wall are there (the Guest network page shows all four parts)."));
        return card;
    }
    card.push(Node::badge("on in the settings", Status::Ok));
    let password = match (g.security, g.password.is_empty()) {
        (GuestSecurity::Open, _) => "none: open".to_string(),
        (_, true) => "not set".to_string(),
        (_, false) => "set (never shown)".to_string(),
    };
    card.push(facts_table(&[
        ("Guest network name", "guest SSID", g.name.as_str().to_string()),
        ("Guest password", "passphrase", password),
        ("Guests kept apart", "ap_isolate", yes_no(g.isolation)),
    ]));
    if g.security == GuestSecurity::Open {
        card.push(Node::row(vec![
            Node::badge("open", Status::Warning),
            Node::body("Anyone nearby can join, and anyone nearby can read what a guest sends that is not encrypted by itself."),
        ]));
    }
    card.push(Node::link("Guest network", Action::open("guest-network")));
    card
}

fn survey_card(s: &Settings, seen: &Seen) -> Vec<Node<Action>> {
    let mut card = vec![Node::anchor("scan"), Node::heading("The air around")];
    let heard = seen.survey.as_deref().unwrap_or_default();
    let Some(radio) = seen.radio.as_ref().filter(|_| !heard.is_empty()) else {
        let can = seen.radio.as_ref().map(|r| r.scans_as_access_point);
        card.push(Node::body(match can {
            Some(false) => "This radio cannot listen to other networks while it is the access point (iw phy), so no survey is offered: it would need the Wi-Fi off.",
            _ => "No survey to show. \"Survey the air now\" lists the Wi-Fi networks around and the quietest channel. The radio leaves its channel for a moment to listen: devices may pause, and a few drivers drop them. The kernel keeps what was heard for a while; a new survey refreshes it.",
        }));
        return card;
    };
    let rows: Vec<Vec<Node<Action>>> = channel_use(s, heard, radio)
        .iter()
        .map(|u| {
            let mine = if u.channel == s.channel { " (this network's channel)" } else { "" };
            vec![
                Node::body(format!("{}{mine}", u.channel)),
                Node::body(u.networks.to_string()),
                Node::body(u.strongest_dbm.map_or("unknown".into(), |d| format!("{d} dBm"))),
            ]
        })
        .collect();
    let columns =
        vec![ColumnName::new("channel", "channel"), ColumnName::new("networks heard", "BSS count"), ColumnName::new("strongest", "signal")];
    card.push(Node::Table { columns, rows });
    let names: Vec<String> = heard.iter().map(|n| n.ssid.clone().unwrap_or_else(|| "(hidden)".into())).collect();
    card.push(Node::muted(format!("Heard: {}.", names.join(", "))));
    if let Some(quiet) = quietest_channel(s, heard, radio) {
        let radar = if is_radar(s.band, quiet) { " (radar check: the radio waits a minute after each restart)" } else { "" };
        card.push(Node::body(format!("Quietest channel this radio may use at {} MHz: {quiet}{radar}.", s.width)));
    }
    card.push(Node::muted("Each network is counted on its main channel; a wide one uses its neighbours too."));
    card
}

fn not_here(radio: Option<&RadioRules>) -> Node<Action> {
    let mesh = match radio {
        Some(r) if !r.can_mesh() => format!(
            "Mesh (802.11s) and WDS bridging: not planned. This radio ({}) lists only these interface kinds: {} (iw phy). It cannot be a mesh point or carry the 4-address frames WDS needs, and with one radio a relay would halve the speed. To use another Wi-Fi as the internet connection, use the Uplink page.",
            r.phy,
            r.modes.iter().map(|m| format!("\"{m}\"")).collect::<Vec<_>>().join(" and ")
        ),
        _ => "Mesh (802.11s) and WDS bridging: not planned. With one radio a relay would halve the speed, and the board has one radio serving the home. To use another Wi-Fi as the internet connection, use the Uplink page.".to_string(),
    };
    Node::not_here(&[
        (
            "who-may-join",
            "A list of which devices may join (MAC filter): not offered. A hardware address is sent in the clear and easy to copy, so it keeps nobody out; the password (WPA2/WPA3) is the lock. Access rules can keep one device off the internet.",
        ),
        (
            "wps",
            "One-button pairing (WPS): not planned. Its eight-digit PIN is checked in two halves, so about 11,000 guesses find it (US-CERT VU#723755), and the button lets in whoever presses first nearby.",
        ),
        ("mesh", mesh.as_str()),
    ])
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
        Security::Enterprise => "WPA2/WPA3-Enterprise (RADIUS)",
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
    use crate::programs::wpa::check_password;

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
    fn the_milliwatts_beside_each_dbm_are_ten_to_the_power_of_a_tenth() {
        for (dbm, milliwatts) in POWER_DBM.zip(MILLIWATTS) {
            assert_eq!(f64::from(milliwatts), 10f64.powf(f64::from(dbm) / 10.0).round(), "{dbm} dBm");
        }
    }

    #[test]
    fn a_password_never_shows_in_debug_output() {
        let s = settings();
        assert!(!format!("{s:?}").contains("a-good-password"));
        assert!(serde_json::from_str::<Passphrase>("\"short\"").is_err());
    }
}
