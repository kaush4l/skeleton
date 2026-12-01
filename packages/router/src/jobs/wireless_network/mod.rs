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
//! an access point. A channel planner ([`channel_plan`]) ranks every
//! channel and width the radio may use, for speed, stability or a balance,
//! from how busy each channel is (`iw dev <radio> survey dump`, read
//! without disturbing anyone), the networks the last survey heard, radar
//! and the power the rules allow; it recommends, and the owner applies the
//! move as a normal plan. A schedule can check for a better channel and say
//! so without changing anything. The [`channel_map`] draws the same
//! neighbours as a picture. WPA2/WPA3-Enterprise sends each login to a RADIUS
//! server (IEEE 802.1X, RFC 2865, RFC 3579). Not offered, with reasons on
//! the page: WPS (its PIN can be guessed, and push-button lets in whoever
//! presses first), mesh and WDS (this radio cannot be a mesh point or carry
//! 4-address frames).

pub mod channel_map;
pub mod channel_plan;
pub mod hostapd;
pub mod nm_hotspot;
pub mod pictures;

use std::fmt;
use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Choice, ColumnName, Field, FieldKind, Job, Metric, Node, Problem, Reading, Status, Tuning};

use crate::net::is_interface_name;
use crate::programs::iw::{ChannelLoad, Neighbour, RadioRules, Regulatory};
use crate::programs::wpa::Passphrase;
use channel_plan::{Advice, Goal, Ranking};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "wireless-network",
    title: "Wireless network",
    expert: "Wi-Fi access point (IEEE 802.11, WPA2/WPA3)",
    summary: "The radio network phones and laptops join.",
    // The numbers that tune the radio are the hostapd way's own
    // (`hostapd::PARAMETERS`): NetworkManager's hotspot cannot set them.
    // The channel planner's weights are the job's: every way plans alike.
    parameters: channel_plan::PARAMETERS,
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

// Which channels a country allows is not written here: the radio's own
// list (`iw phy`) says it per channel for the country the kernel follows
// (`iw reg get`), with its power, radar and radar wait (NET-14). The lists
// below are the band plan: the channels that exist, which the form offers
// and the radio's rules then narrow.

/// The 2.4 GHz channels wick offers (IEEE 802.11-2020 Annex E: 5 MHz
/// apart from 2412 MHz). Channel 14 (2484 MHz, Japan, 802.11b only) is
/// not offered.
pub const CHANNELS_2_4: std::ops::RangeInclusive<u32> = 1..=13;

/// The 2.4 GHz channels wick allows when the radio's rules cannot be read:
/// 1 to 11 are allowed in every country; 12 and 13 are not (the US and
/// Canada, for one, refuse them).
pub const CHANNELS_2_4_EVERYWHERE: std::ops::RangeInclusive<u32> = 1..=11;

/// The 5 GHz channels wick offers, 20 MHz apart (IEEE 802.11-2020 Annex
/// E). Each country allows some of them; the radio's list says which.
pub const CHANNELS_5: &[u32] =
    &[36, 40, 44, 48, 52, 56, 60, 64, 100, 104, 108, 112, 116, 120, 124, 128, 132, 136, 140, 144, 149, 153, 157, 161, 165];

/// The 5 GHz channels that may be shared with radar (DFS), 5250-5350 and
/// 5470-5730 MHz: used only when the radio's own list (which marks each
/// radar channel) cannot be read, so a radio that may need to listen first
/// is never taken to be free of it.
pub const RADAR_CHANNELS: std::ops::RangeInclusive<u32> = 52..=144;

/// The longest network name, in bytes (`net.rs`).
pub use crate::net::SSID_MOST_BYTES;

/// The channel widths this job offers, in MHz.
pub const WIDTHS_MHZ: [u32; 3] = [20, 40, 80];

/// The one 5 GHz channel with no neighbour to pair with in the US list.
pub const LONE_CHANNEL: u32 = 165;

/// How long a radio listens on a radar channel before sending (DFS channel
/// availability check, at least 60 s in ETSI EN 301 893 and FCC rules),
/// when its list does not say (`DFS CAC time`). Some countries ask for
/// ten minutes on some channels; the radio's list says so where it does.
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

/// A network name (SSID): the one SSID type, in `net.rs` (round-3 CD3-13).
pub use crate::net::Ssid;

/// A country, as two capital letters (ISO 3166-1 alpha-2): `US`, `DE`,
/// `JP`. Its only constructor refuses anything else, so the hostapd file
/// can never get another line through it. Which channels the country
/// allows is not known here: the radio reports it once it follows the
/// country (`iw phy`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Country(String);

impl Country {
    /// Two letters, either case; kept in capitals. The codes ISO 3166-1
    /// leaves for private use (AA, QM to QZ, XA to XZ, ZZ) name no country.
    pub fn parse(text: &str) -> Result<Country, String> {
        let code = text.trim().to_ascii_uppercase();
        let says = || {
            format!(
                "\"{}\" is not a country code: give the two letters of the country the router is in, like US, DE or JP (ISO 3166-1).",
                wick_core::plan::shown(text, wick_core::plan::ECHO_MOST)
            )
        };
        let &[first, second] = code.as_bytes() else { return Err(says()) };
        if !first.is_ascii_uppercase() || !second.is_ascii_uppercase() {
            return Err(says());
        }
        let private = matches!((first, second), (b'A', b'A') | (b'Q', b'M'..=b'Z') | (b'X', _) | (b'Z', b'Z'));
        if private {
            return Err(says());
        }
        Ok(Country(code))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The US, as the board was recorded (`iw reg get`: `country US: DFS-FCC`).
impl Default for Country {
    fn default() -> Self {
        Country("US".into())
    }
}

impl TryFrom<String> for Country {
    type Error = String;
    fn try_from(text: String) -> Result<Country, String> {
        Country::parse(&text)
    }
}

impl From<Country> for String {
    fn from(country: Country) -> String {
        country.0
    }
}

impl fmt::Display for Country {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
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
    /// The country whose radio rules apply where the router stands
    /// (hostapd's `country_code`, which sets the kernel's).
    pub country: Country,
    /// The network name (SSID).
    pub name: Ssid,
    /// The password (WPA passphrase). Never shown, never logged. Empty when
    /// the way could not read it (NetworkManager keeps it to itself).
    pub password: Passphrase,
    pub band: Band,
    /// The channel to send on; with [`Settings::channel_auto`], the one the
    /// page and the planner fall back to before the radio has chosen.
    pub channel: u32,
    /// The radio chooses its channel at each start (NET-15, F-14):
    /// hostapd's automatic channel selection (`channel=acs_survey`) among
    /// the channels the radio may use, radar channels left out
    /// (`acs_exclude_dfs=1`) so no start waits on a radar check.
    #[serde(default)]
    pub channel_auto: bool,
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
    /// What the channel planner aims for: speed, stability or a balance.
    #[serde(default)]
    pub goal: Goal,
    /// The channel planner's weights the owner changed
    /// ([`channel_plan::PARAMETERS`]); empty: every weight at its default.
    #[serde(default, skip_serializing_if = "Tuning::is_empty")]
    pub planner: Tuning,
    /// Check for a better channel now, and stop with a note when there is
    /// one (for a schedule). A one-time request, never stored.
    #[serde(skip)]
    pub channel_check: bool,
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
            country: Country::default(),
            name: Ssid::default(),
            password: Passphrase::default(),
            band: Band::Five,
            channel: 36,
            channel_auto: false,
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
            goal: Goal::default(),
            planner: Tuning::default(),
            channel_check: false,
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
    /// How busy each channel was when the radio last listened there, and
    /// its noise (`iw dev <radio> survey dump`); `None` when not read.
    pub channel_load: Option<Vec<ChannelLoad>>,
    /// The strongest signal of a joined device, as the radio hears it.
    pub best_signal_dbm: Option<i32>,
    /// The country whose rules the radio follows now (`iw reg get`): its
    /// own when it keeps one, else the kernel's. `None` when not read.
    pub regulatory: Option<Regulatory>,
    /// The radio's hardware, as the board facts read it from the same
    /// `iw phy` and `iw dev` (whether it can serve, how many access points,
    /// its antennas); `None` when not read.
    pub hardware: Option<crate::board::Radio>,
    /// The channel ranking made from this look, once, when first asked
    /// ([`channel_plan::rank_seen`], RUN-14).
    pub ranked: channel_plan::RankedOnce,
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
            match settings.channel_auto {
                true => problems.extend(check_auto(seen)),
                false => problems.extend(check_radio(settings, seen.radio.as_ref(), seen.regulatory.as_ref())),
            }
            problems.extend(check_radio_more(settings, seen.radio.as_ref()));
        }
        if problems.is_empty() && settings.channel_check {
            problems.extend(check_for_better_channel(settings, seen));
        }
        problems
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        let mut problems = settings.planner.check(channel_plan::PARAMETERS);
        problems.extend(check_planner(settings));
        if settings.old_tuning.is_empty() {
            return problems;
        }
        problems.push(Problem::general(format!(
            "wireless-network.json keeps {} under \"settings\" -> \"tuning\", where wick kept the radio's numbers before they became the hostapd way's own. Move them to \"way_settings\" -> \"tuning\" in the same file.",
            settings.old_tuning.keys().join(", ")
        )));
        problems
    }

    fn metrics(&self, settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(settings, seen)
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

/// The country the radio follows now, from `iw reg get` ([`iw::regulatory`],
/// which both ways ask): its own when it keeps one, else the kernel's.
/// Call it after [`Seen::radio`] is filled.
///
/// [`iw::regulatory`]: crate::programs::iw::regulatory
pub fn see_country(seen: &mut Seen, answers: &wick_core::Answers) {
    use crate::programs::iw;
    let Some(text) = answers.text(&iw::regulatory()) else { return };
    let list = iw::parse_regulatory(text);
    seen.regulatory = match &seen.radio {
        Some(radio) => iw::country_of(&list, &radio.phy).cloned(),
        None => list.into_iter().find(|r| r.phy.is_none()),
    };
}

/// The radio's hardware facts for [`Seen::hardware`], from the board facts
/// (`board::radios`), which read the `iw phy` and `iw dev` both ways ask
/// already. Call it after [`Seen::radio`] is filled.
pub fn see_hardware(seen: &mut Seen, answers: &wick_core::Answers) {
    let Some(phy) = seen.radio.as_ref().map(|r| r.phy.clone()) else { return };
    seen.hardware = crate::board::radios::read(answers).ok().and_then(|radios| radios.into_iter().find(|r| r.phy == phy));
}

/// A new country is a change of its own: the radio's list says what the
/// country it follows now allows, and the new country's rules are known
/// only once the radio follows it. So the band, the channel and the width
/// stay as they are while the country changes; the page then shows the
/// new country's channels.
pub fn check_country_change(old: &Settings, new: &Settings) -> Vec<Problem> {
    if old.country == new.country || (old.band, old.channel, old.width) == (new.band, new.channel, new.width) {
        return Vec::new();
    }
    let says = format!(
        "Change the country first, on its own, and keep it: the radio knows {}'s channels only once it follows {}'s rules. Then choose the channel.",
        new.country, new.country
    );
    vec![Problem::about("country", says)]
}

/// What every way reads about the air with the same `iw` questions
/// ([`air_looks`]): the networks the last survey heard, how busy each
/// channel is, and the strongest joined device's signal. Both ways call it
/// from `see`, and wickd's channel map page reads the same answers.
pub fn see_air(seen: &mut Seen, interface: &str, answers: &wick_core::Answers) {
    use crate::programs::iw;
    seen.survey = answers.text(&iw::survey(interface)).map(iw::parse_survey);
    seen.channel_load = answers.text(&iw::channel_load(interface)).map(iw::parse_channel_load);
    seen.best_signal_dbm =
        answers.text(&iw::stations(interface)).and_then(|t| iw::parse_stations(t).iter().filter_map(|s| s.signal_dbm).max());
}

/// The step a schedule's "check for a better channel" runs once the check
/// found none: the same passive reading again, so the line has something
/// to run (a schedule runs only a plan with a step). Low impact.
pub fn channel_check_step(interface: &str) -> wick_core::Step {
    wick_core::Step::new(format!("Read again how busy each channel is ({interface}); nothing changes"))
        .run(crate::programs::iw::channel_load_now(interface))
        .notice("Nobody's Wi-Fi pauses: this only reads what the radio already counted. No better channel was found for the goal.")
}

/// A check for a better channel is a request of its own: mixed with other
/// changes, it could not tell which channel to check.
pub fn check_alone(old: &Settings, new: &Settings) -> Vec<Problem> {
    let others_changed = (Settings { survey: false, channel_check: false, ..new.clone() }) != *old || new.survey;
    if new.channel_check && others_changed {
        return vec![Problem::about(
            "channel_check",
            "Check for a better channel as a change of its own: apply and keep the other changes first, then check.",
        )];
    }
    Vec::new()
}

/// The questions [`see_air`] reads the answers of: all three only read
/// what the kernel already knows, and disturb nobody.
pub fn air_looks(interface: &str) -> [wick_core::Look; 3] {
    use crate::programs::iw;
    [iw::survey(interface), iw::channel_load(interface), iw::stations(interface)]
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
            "802.11 channel number (the country's rules, as the radio reports them)",
            "Which slice of the air to use. Pick one your neighbours use less (a survey shows them). Channels marked radar wait at least a minute before sending. The country decides which channels may be used; one it does not allow is refused, saying why. \"Chosen at start\" lets the radio listen to every channel without radar each time it starts and take the quietest (hostapd's automatic channel selection, channel=acs_survey).",
            FieldKind::Choice { options: channel_choices() },
            if s.channel_auto { CHANNEL_AUTO.to_string() } else { s.channel.to_string() },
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
        Field::new(
            "goal",
            "Channel goal",
            "channel planner objective: throughput, reliability, or both",
            "What Best channel aims for when it compares channels. Speed picks the widest clean block, a radar channel too if it is clean. Stability picks a narrow channel without radar, with the least overlap and busy air. Balanced weighs both. It only recommends: nothing moves until you apply a plan.",
            FieldKind::Choice {
                options: vec![
                    Choice::new("balanced", "Balanced (speed and stability)"),
                    Choice::new("speed", "Speed (the widest clean block)"),
                    Choice::new("stability", "Stability (narrow, no radar, least overlap)"),
                ],
            },
            s.goal.word(),
        ),
        Field::new(
            "channel_check",
            "Check for a better channel",
            "channel planner check: iw dev <radio> survey dump, read only (never stored)",
            "For a schedule: reads again how busy each channel is (nobody's Wi-Fi pauses) and stops with a note when a better channel exists for the channel goal, which then shows on every page. It never moves the channel: you apply the move yourself.",
            FieldKind::Toggle,
            "off",
        ),
    ];
    fields.extend(guest_fields(&s.guest));
    fields.extend(roaming_fields(s));
    fields.extend(radius_fields(&s.radius));
    fields.push(
        Field::new(
            "country",
            "Country",
            "regulatory domain: ISO 3166-1 alpha-2 (hostapd country_code, ieee80211d)",
            "The two letters of the country the router is in (US, DE, JP). Each country allows its own channels, power and radar waits. Change it on its own: the radio learns the new country's channels when the Wi-Fi restarts, and this page then offers them.",
            FieldKind::Text { max_len: COUNTRY_LETTERS },
            s.country.as_str(),
        )
        .advanced(),
    );
    fields.push(
        Field::new(
            "transmit_power",
            "Transmit power",
            "tx power cap: iw phy <phy> set txpower limit <mBm> (or auto)",
            "How loud the radio may send. As the radio decides is the most its legal limit allows on this channel. Lower reaches less far: fewer neighbours hear it, and devices at the far end may lose the Wi-Fi.",
            FieldKind::Choice { options: power_choices() },
            s.most_power_dbm.map_or("auto".to_string(), |dbm| dbm.to_string()),
        )
        .advanced(),
    );
    fields.extend(s.planner.fields(channel_plan::PARAMETERS));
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

/// A country code's length on the form: two letters.
const COUNTRY_LETTERS: usize = 2;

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

/// The channel field's value for a channel the radio chooses at start.
pub const CHANNEL_AUTO: &str = "auto";

fn channel_choices() -> Vec<Choice> {
    let two = CHANNELS_2_4.map(|c| Choice::new(&c.to_string(), &format!("{c} (2.4 GHz)")));
    let five = CHANNELS_5.iter().map(|&c| {
        let radar = if RADAR_CHANNELS.contains(&c) { ", radar check" } else { "" };
        Choice::new(&c.to_string(), &format!("{c} (5 GHz{radar})"))
    });
    let auto = Choice::new(CHANNEL_AUTO, "Chosen at start (no radar channels)");
    std::iter::once(auto).chain(five).chain(two).collect()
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
    match changes.get("channel") {
        Some(CHANNEL_AUTO) => s.channel_auto = true,
        Some(number) => {
            if let Ok(channel) = number.parse() {
                s.channel = channel;
                s.channel_auto = false;
            }
        }
        None => {}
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
    if let Some(goal) = changes.get("goal").and_then(Goal::from_word) {
        s.goal = goal;
    }
    if let Some(check) = changes.get("channel_check") {
        s.channel_check = check == "on";
    }
    s.planner.apply(changes, channel_plan::PARAMETERS);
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
    if let Some(country) = changes.get("country") {
        match Country::parse(country) {
            Ok(country) => s.country = country,
            Err(why) => problems.push(Problem::about("country", why)),
        }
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
    problems.extend(check_channel(s.band, s.channel, s.width));
    problems.extend(check_guest(s));
    problems.extend(check_roaming(s));
    problems.extend(check_enterprise(s));
    if s.survey && !s.on {
        problems.push(Problem::about("survey", "Switch the Wi-Fi on first: a survey listens with the access point's radio."));
    }
    if s.channel_check && !s.on {
        problems
            .push(Problem::about("channel_check", "Switch the Wi-Fi on first: the check compares channels for the access point's radio."));
    }
    problems.extend(check_planner(s));
    problems
}

/// The planner's weights must make sense together: a network cannot count
/// fully before it counts at all.
fn check_planner(s: &Settings) -> Vec<Problem> {
    let (faint, loud) = (s.planner.get(&channel_plan::FAINT), s.planner.get(&channel_plan::LOUD));
    if faint < loud {
        return Vec::new();
    }
    let says = format!("\"{}\" ({faint} dBm) must be below \"{}\" ({loud} dBm).", channel_plan::FAINT.label, channel_plan::LOUD.label);
    vec![Problem::about(channel_plan::LOUD.key, says)]
}

/// A schedule's check: stop with a note when a better channel exists, so
/// the owner hears of it; change nothing either way. The better channel is
/// news (W-4: nothing is wrong); a radio that could not be read is not.
fn check_for_better_channel(s: &Settings, seen: &Seen) -> Vec<Problem> {
    match channel_plan::rank_seen(&as_on_air(s, seen), seen) {
        None => vec![Problem::about("channel_check", "The radio's rules (iw phy) could not be read, so no channel can be compared.")],
        Some(ranking) => match ranking.better_channel() {
            Some(better) => vec![Problem::news(
                "channel_check",
                format!("{better} Nothing was changed: open Wireless network, Best channel, to plan the move."),
            )],
            None => Vec::new(),
        },
    }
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

/// Is this block shared with radar (DFS)? The radio's list marks each
/// radar channel for the country it follows; any part of a 40 or 80 MHz
/// block makes the whole block wait. Without the list, 52 to 144 on 5 GHz
/// ([`RADAR_CHANNELS`]), where some country may ask for it.
pub fn is_radar(radio: Option<&RadioRules>, band: Band, channel: u32, width: u32) -> bool {
    if band != Band::Five {
        return false;
    }
    let parts = channel_plan::Block { band, channel, width }.parts().unwrap_or_else(|| vec![channel]);
    match radio {
        Some(radio) => parts.iter().any(|&part| radio.channel(part, true).is_some_and(|rule| rule.radar)),
        None => parts.iter().any(|part| RADAR_CHANNELS.contains(part)),
    }
}

/// How long the radio listens before it sends on this block, in seconds:
/// the longest `DFS CAC time` its list gives for a part of the block, else
/// [`RADAR_LISTEN_SECONDS`]. Only for a block [`is_radar`] says is radar.
pub fn radar_wait_seconds(radio: Option<&RadioRules>, band: Band, channel: u32, width: u32) -> u32 {
    let parts = channel_plan::Block { band, channel, width }.parts().unwrap_or_else(|| vec![channel]);
    let listed = radio.into_iter().flat_map(|radio| parts.iter().filter_map(|&part| radio.channel(part, true)?.radar_wait_ms)).max();
    listed.map_or(RADAR_LISTEN_SECONDS, |ms| ms / 1000)
}

/// A radar wait in words: "60 s", "10 minutes (600 s)".
pub fn wait_words(seconds: u32) -> String {
    const MINUTE: u32 = 60;
    if seconds > MINUTE && seconds.is_multiple_of(MINUTE) {
        format!("{} minutes ({seconds} s)", seconds / MINUTE)
    } else {
        format!("{seconds} s")
    }
}

/// Whose rules the radio follows, for a sentence: "DE's rules", or "the
/// country's rules" when `iw reg get` could not be read.
fn whose_rules(country: Option<&Regulatory>) -> String {
    country.map_or("the country's rules".to_string(), |c| format!("{}'s rules", c.country))
}

/// A channel chosen at start needs what hostapd's automatic choice reads:
/// the radio's list of channels for the country (`iw phy`), and how busy
/// each channel was (`iw dev <radio> survey dump`, the same survey ACS
/// runs before it starts).
fn check_auto(seen: &Seen) -> Vec<Problem> {
    let problem = |says: &str| vec![Problem::about("channel", says)];
    if seen.radio.is_none() {
        return problem(
            "The radio's channel rules (iw phy) could not be read, so which channels it may choose from is not known. Pick a channel.",
        );
    }
    let counted = seen.channel_load.as_deref().unwrap_or_default().iter().any(|l| l.busy_per_mille().is_some());
    if !counted {
        return problem("The radio's survey (iw survey dump) counts no busy time on any channel, and the radio's own choice compares exactly that. Pick a channel.");
    }
    Vec::new()
}

/// The settings as the radio runs them: with the channel chosen at start,
/// the channel it chose (`iw dev`), so the planner, the map and the
/// numbers compare what is on the air (NET-15). Before it has chosen, the
/// channel to fall back to.
pub fn as_on_air<'a>(s: &'a Settings, seen: &Seen) -> std::borrow::Cow<'a, Settings> {
    match seen.on_air.as_ref().and_then(|on_air| on_air.channel).filter(|_| s.channel_auto) {
        Some(channel) => std::borrow::Cow::Owned(Settings { channel, ..s.clone() }),
        None => std::borrow::Cow::Borrowed(s),
    }
}

/// What the radio itself allows (`iw phy`, for the country it follows): a
/// channel it lists as disabled or "no IR" cannot carry a network it
/// starts; a radar channel needs a radio that can listen for radar as an
/// access point at this width. Without the list, only what every country
/// allows.
fn check_radio(s: &Settings, radio: Option<&RadioRules>, country: Option<&Regulatory>) -> Vec<Problem> {
    let problem = |says: String| vec![Problem::about("channel", says)];
    let radar = is_radar(radio, s.band, s.channel, s.width);
    let Some(radio) = radio else {
        if radar {
            return problem(format!(
                "The radio's channel rules (iw phy) could not be read, so nothing says this radio can listen for radar as an access point. Pick a channel outside {} to {}.",
                RADAR_CHANNELS.start(),
                RADAR_CHANNELS.end()
            ));
        }
        if s.band == Band::TwoPointFour && !CHANNELS_2_4_EVERYWHERE.contains(&s.channel) {
            return problem(format!(
                "The radio's channel rules (iw phy) could not be read, and channel {} is not allowed in every country. Pick {} to {}.",
                s.channel,
                CHANNELS_2_4_EVERYWHERE.start(),
                CHANNELS_2_4_EVERYWHERE.end()
            ));
        }
        return Vec::new();
    };
    let rules = whose_rules(country);
    let five = s.band == Band::Five;
    let parts = channel_plan::Block { band: s.band, channel: s.channel, width: s.width }.parts().unwrap_or_else(|| vec![s.channel]);
    for part in parts {
        let Some(rule) = radio.channel(part, five) else {
            return problem(format!("The radio ({}) does not list channel {part} at all.", radio.phy));
        };
        if rule.disabled {
            let block =
                if part == s.channel { String::new() } else { format!(", part of the {} MHz block of channel {}", s.width, s.channel) };
            return problem(format!("Channel {part}{block} is not allowed under {rules} (the radio's list, iw phy)."));
        }
    }
    if radar && !radio.radar_widths_mhz.contains(&s.width) {
        return problem(format!(
            "Channel {} is shared with radar under {rules}, and this radio ({}) cannot listen for radar as an access point at {} MHz. Pick a channel without radar.",
            s.channel, radio.phy, s.width
        ));
    }
    if radio.channel(s.channel, five).is_some_and(|rule| rule.no_ir) && !radar {
        return problem(format!(
            "The radio ({}) may not start a network on channel {} under {rules} (no initiating radiation there).",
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
        // The one width rule (K-5): `iw::BandAbilities::widths_mhz`.
        let widths = abilities.widths_mhz();
        if s.width >= 40 && !widths.contains(&40) {
            problems
                .push(Problem::about("width", format!("This radio ({}) cannot use 40 MHz on this band (iw phy); use 20 MHz.", radio.phy)));
        } else if s.width == 80 && !widths.contains(&80) {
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
    if !radio.modes.iter().any(|mode| mode == "AP") {
        problems.push(Problem::about(
            "on",
            format!("This radio ({}) cannot be an access point: iw phy lists no \"AP\" among the kinds of interface it can be.", radio.phy),
        ));
    }
    let wpa3_asked = matches!(s.security, Security::Wpa2Wpa3 | Security::Wpa3)
        || (s.guest.on && matches!(s.guest.security, GuestSecurity::Wpa2Wpa3 | GuestSecurity::Wpa3));
    if wpa3_asked && radio.sae() == crate::programs::iw::Sae::No {
        let key = if matches!(s.security, Security::Wpa2Wpa3 | Security::Wpa3) { "security" } else { "guest_security" };
        problems.push(Problem::about(
            key,
            format!("This radio ({}) cannot run WPA3's handshake (SAE) as an access point: iw phy lists neither \"SAE with AUTHENTICATE command\" (hostapd runs it) nor SAE_OFFLOAD_AP (the firmware runs it). Choose WPA2 only.", radio.phy),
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

/// What the owner will notice while the radio restarts, for any way. The
/// radio's rules (`iw phy`) say how long a radar channel waits.
pub fn notice(old: &Settings, new: &Settings, radio: Option<&RadioRules>) -> String {
    let mut says = vec!["Wi-Fi devices drop for about 5 s while the access point restarts.".to_string()];
    if new.channel_auto && !old.channel_auto {
        says.push(format!(
            "At this start and every one after, the radio first listens to each {} GHz channel without radar (hostapd's automatic channel selection) and starts on the quietest: the Wi-Fi stays off while it listens, some seconds. Every device then joins again by itself; this page shows the channel it chose. Without Keep, or with Undo, {} comes back.",
            band_label(new.band),
            channel_plan::Block { band: old.band, channel: old.channel, width: old.width }.said()
        ));
    } else if (old.band, old.channel, old.width, old.channel_auto) != (new.band, new.channel, new.width, new.channel_auto) {
        says.push(format!(
            "Every device joins again on {} by itself (a few need their Wi-Fi switched off and on). Without Keep, or with Undo, {} comes back.",
            channel_plan::Block { band: new.band, channel: new.channel, width: new.width }.said(),
            channel_plan::Block { band: old.band, channel: old.channel, width: old.width }.said()
        ));
    }
    if old.name != new.name || old.password != new.password || old.security != new.security || old.hidden != new.hidden {
        says.push(
            "Devices must join again with the new settings. If you are on this Wi-Fi, join again and press Keep before the time runs out, or everything goes back."
                .to_string(),
        );
    }
    if (new.band, new.width) == (Band::TwoPointFour, 40) && (old.band, old.width) != (new.band, new.width) {
        says.push(format!("Check this: {}. Best channel suggests 20 MHz there.", channel_plan::TWO_FOUR_WIDE));
    }
    if (old.band, old.channel) != (new.band, new.channel) && !new.channel_auto {
        if let Some(warning) = channel_plan::off_the_three_warning(new) {
            says.push(format!("Check this: {warning}"));
        }
    }
    if is_radar(radio, new.band, new.channel, new.width) && !new.channel_auto {
        let wait = radar_wait_seconds(radio, new.band, new.channel, new.width);
        says.push(format!(
            "Channel {} is shared with radar: the radio listens for {} before it sends, so the Wi-Fi is off for that long.",
            new.channel,
            wait_words(wait)
        ));
    }
    if old.country != new.country {
        says.push(format!(
            "The radio follows {}'s rules after the restart. If channel {} is not allowed there, the access point does not start: without Keep, {} comes back.",
            new.country, new.channel, old.country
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
                ("Channel", "primary channel", channel_text(on_air, s.channel_auto)),
                ("Width", "channel width", on_air.width_mhz.map_or("unknown".into(), |w| format!("{w} MHz"))),
                ("Devices joined", "associated stations", seen.devices.map_or("unknown".into(), |n| n.to_string())),
                ("Radio", "interface", on_air.interface.clone()),
                ("Sending power", "txpower", seen.power_mbm.map_or("unknown".into(), |p| format!("{} dBm", f64::from(p) / 100.0))),
            ]));
            if on_air.channel.is_some_and(|c| c != s.channel) && !s.channel_auto {
                card.push(Node::muted(format!(
                    "The radio reports channel {}; the settings ask for {}. Inside one 40 or 80 MHz block the radio may report another channel of the block; if it stays outside the block, check the radio.",
                    on_air.channel.unwrap_or_default(),
                    s.channel
                )));
            }
        }
        None => {
            card.push(Node::badge("no access point is running", Status::Warning));
            if s.channel_auto && s.on {
                card.push(Node::muted("The channel is chosen at start: the radio listens to every channel without radar before it sends, so the access point appears some seconds after a start. If it stays away, pick a channel."));
            }
        }
    }
    for other in &seen.also_on_air {
        let name = other.name.clone().unwrap_or_else(|| "(no name)".into());
        card.push(Node::row(vec![Node::badge("also on the air", Status::Ok), Node::body(format!("{name} ({})", other.interface))]));
    }
    card.push(Node::muted(match &seen.radio {
        Some(radio) => format!("The radio's rules and abilities: read from iw phy ({}).", radio.phy),
        None => "The radio's rules and abilities could not be read (iw phy): radar channels, a second network and a survey are refused, and the capability lines stay the board's template.".into(),
    }));
    if let Some(radio) = &seen.radio {
        card.push(Node::muted(format!("WPA3 (SAE) on this radio: {}.", sae_words(radio.sae()))));
    }
    card.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        card.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    for warning in &seen.warnings {
        card.push(Node::row(vec![Node::badge("check", Status::Warning), Node::body(warning.clone())]));
    }
    Node::column(vec![
        Node::card(card),
        Node::card(settings_card(s, seen)),
        Node::card(guest_card(s)),
        Node::card(join_card(s)),
        Node::card(planner_card(&as_on_air(s, seen), seen)),
        Node::card(survey_card(&as_on_air(s, seen), seen)),
        not_here(seen.radio.as_ref()),
    ])
}

/// What the radio can do, from the board facts (K-6): whether it can be an
/// access point, how many at once, and its antennas.
fn hardware_table(seen: &Seen) -> Node<Action> {
    let Some(radio) = &seen.hardware else {
        return Node::muted("What the radio can do (access point, how many, antennas) could not be read (iw phy).");
    };
    let not_said = "not said by its driver".to_string();
    let antennas = match (radio.antennas, radio.antennas_in_use) {
        (Some(has), Some(uses)) => format!("{has} (uses {uses})"),
        (Some(has), None) => has.to_string(),
        _ => not_said.clone(),
    };
    facts_table(&[
        ("Can be an access point", "AP in supported interface modes", yes_no(radio.can_serve)),
        (
            "Access points at once",
            "#{ AP } in valid interface combinations",
            radio.most_access_points.map_or(not_said, |n| format!("at most {n}")),
        ),
        ("Antennas", "available (configured) antenna masks", antennas),
    ])
}

/// Whether WPA3's handshake can run on the radio, in words.
fn sae_words(sae: crate::programs::iw::Sae) -> &'static str {
    use crate::programs::iw::Sae;
    match sae {
        Sae::ByHostapd => "yes, hostapd runs it (iw phy: \"SAE with AUTHENTICATE command\")",
        Sae::ByFirmware => "yes, the radio's firmware runs it (iw phy: SAE_OFFLOAD_AP)",
        Sae::No => "no (iw phy lists neither way to run it): WPA2 only",
        Sae::NotKnown => "not known (this iw lists no extended features); if WPA3 devices cannot join, choose WPA2",
    }
}

fn settings_card(s: &Settings, seen: &Seen) -> Vec<Node<Action>> {
    // Three parts, each with its own heading, so "On this page" names
    // each once (UI-13); the anchors are the ones the layouts link to.
    let mut card = vec![Node::anchor("network"), Node::heading("The network")];
    let mut rows =
        vec![("Network name", "SSID", s.name.as_str().to_string()), ("Security", "key management", security_label(s.security).into())];
    if s.security != Security::Enterprise {
        rows.push(("Password", "passphrase", if s.password.is_empty() { "not known to wickd".into() } else { "set (never shown)".into() }));
    }
    rows.extend([
        ("Wi-Fi on", "access point enabled", yes_no(s.on)),
        ("Name hidden", "ignore_broadcast_ssid", yes_no(s.hidden)),
        ("Devices kept apart", "ap_isolate", yes_no(s.isolation)),
    ]);
    card.push(facts_table(&rows));
    card.extend([Node::anchor("enterprise"), Node::heading("Each person's own login")]);
    if s.security == Security::Enterprise {
        let server = s.radius.server.map_or("not set".into(), |a| format!("{a}, port {}", s.radius.port));
        card.push(facts_table(&[
            ("RADIUS server", "auth_server_addr", server),
            ("Second RADIUS server", "failover", s.radius.backup.map_or("none".into(), |a| a.to_string())),
            (
                "Who joined, told to the servers",
                "accounting",
                if s.radius.accounting { format!("on, port {RADIUS_ACCOUNTING_PORT}") } else { "off".into() },
            ),
            (
                "RADIUS secret",
                "auth_server_shared_secret",
                if s.radius.secret.is_empty() { "not set".into() } else { "set (never shown)".into() },
            ),
        ]));
    } else {
        card.push(Node::muted(
            "Off: everyone joins with the one password. With Enterprise security, each person logs in with their own name and password, checked by a RADIUS server.",
        ));
    }
    card.extend([Node::anchor("advanced"), Node::heading("The radio")]);
    card.push(facts_table(&[
        ("Country", "country_code (regulatory domain)", country_text(s, seen)),
        ("Band and channel", "hw_mode / channel", format!("{} GHz, channel {}, {} MHz", band_label(s.band), s.channel, s.width)),
        ("Transmit power", "txpower", s.most_power_dbm.map_or("as the radio decides".into(), |dbm| format!("at most {dbm} dBm"))),
    ]));
    card.push(hardware_table(seen));
    if is_radar(seen.radio.as_ref(), s.band, s.channel, s.width) {
        let wait = radar_wait_seconds(seen.radio.as_ref(), s.band, s.channel, s.width);
        card.push(Node::row(vec![
            Node::badge("radar channel", Status::Warning),
            Node::body(format!("This channel is shared with radar: after a restart the radio waits {} before sending.", wait_words(wait))),
        ]));
    }
    if let Some(warning) = country_warning(s, seen) {
        card.push(Node::row(vec![Node::badge("country", Status::Warning), Node::body(warning)]));
    }
    if let Some(warning) = channel_plan::off_the_three_warning(s) {
        card.push(Node::row(vec![Node::badge("overlaps the neighbours", Status::Warning), Node::body(warning)]));
    }
    if let Some(warning) = channel_plan::two_four_wide_warning(channel_plan::rank_seen(&as_on_air(s, seen), seen).as_deref(), s) {
        card.push(Node::row(vec![Node::badge("slows the neighbours", Status::Warning), Node::body(warning)]));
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

/// The country row: the one chosen, and whose rules the radio follows.
fn country_text(s: &Settings, seen: &Seen) -> String {
    match &seen.regulatory {
        Some(r) => {
            let radar = r.radar_rules.as_deref().map_or(String::new(), |rules| format!(", radar rules {rules}"));
            format!("{} (the radio follows {}{radar}; iw reg get)", s.country, r.country)
        }
        None => format!("{} (whose rules the radio follows could not be read: iw reg get)", s.country),
    }
}

/// When the radio follows another country's rules than the one chosen,
/// why, and what it means for the channels this page offers.
fn country_warning(s: &Settings, seen: &Seen) -> Option<String> {
    let followed = seen.regulatory.as_ref().filter(|r| r.country != s.country.as_str())?;
    let why = if followed.self_managed {
        format!(
            "this radio ({}) chooses its country itself (\"self-managed\" in iw reg get), whatever hostapd asks",
            followed.phy.as_deref().unwrap_or("its radio")
        )
    } else {
        "the access point has not restarted with the new country yet, or the kernel did not take it".to_string()
    };
    Some(format!(
        "The country chosen is {}, but the radio follows {}'s rules: {why}. Channels are checked against {}'s rules, the ones the radio sends by.",
        s.country, followed.country, followed.country
    ))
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
    // wickd draws the channel map here, after the page (A151, W-1).
    let mut card = vec![Node::anchor("scan"), Node::heading("The air around"), Node::anchor(&format!("picture-{}", pictures::CHANNEL_MAP))];
    let heard = seen.survey.as_deref().unwrap_or_default();
    if heard.is_empty() {
        let can = seen.radio.as_ref().map(|r| r.scans_as_access_point);
        card.push(Node::body(match can {
            Some(false) => "This radio cannot listen to other networks while it is the access point (iw phy), so no survey is offered: it would need the Wi-Fi off. Best channel still compares how busy each channel is.",
            _ => "No survey to show. \"Survey the air now\" lists the Wi-Fi networks around, and Best channel then counts them. The radio leaves its channel for a moment to listen: devices may pause, and a few drivers drop them. The kernel forgets what was heard after about 30 seconds; this page keeps showing the last survey for the server's survey_kept_minutes (5 unless changed).",
        }));
    } else {
        card.push(channel_map::table(&channel_map::Map::of(s, seen)));
        let ages: Vec<u64> = heard.iter().filter_map(|n| n.heard_ms_ago).collect();
        if let Some(oldest) = ages.iter().max() {
            card.push(Node::muted(format!(
                "Heard in the last survey, the oldest {} s before the survey was read. Once the kernel forgets them (about 30 s), this page keeps showing them for the server's survey_kept_minutes.",
                oldest / 1000
            )));
        }
    }
    card
}

/// The join code's card (F-12): words only. The code holds the password,
/// so it is never in this tree; wickd draws it after the marks, in the
/// logged-in owner's page alone ([`pictures`]).
fn join_card(s: &Settings) -> Vec<Node<Action>> {
    let mut card = vec![Node::anchor("join"), Node::heading("Join with a code")];
    if pictures::join_text(s).is_none() {
        card.push(Node::body(match (s.on, s.security) {
            (false, _) => "The Wi-Fi is off, so there is nothing to join.",
            (_, Security::Enterprise) => {
                "With Enterprise security each person logs in with their own name, so there is no one code to share."
            }
            _ => "wickd does not know the password (set it on this page once), so it cannot draw the code.",
        }));
        return card;
    }
    card.push(Node::body("Point a phone's camera at the code to join without typing the password."));
    card.push(Node::anchor(&format!("picture-{}", pictures::JOIN_CODE)));
    if pictures::guest_join_text(s).is_some() {
        card.push(Node::body(format!("For visitors, the guest network \"{}\":", s.guest.name.as_str())));
        card.push(Node::anchor(&format!("picture-{}", pictures::GUEST_JOIN_CODE)));
    }
    card.push(Node::muted("The code holds the password: anyone who sees it or photographs it can join. It is drawn only on this page, for the logged-in owner; never in a plan, the journal or an answer to an agent."));
    card
}

/// The channel planner's card: the goal, the recommendation (with the form
/// that plans the move), this channel's place, and the ranking.
fn planner_card(s: &Settings, seen: &Seen) -> Vec<Node<Action>> {
    let mut card = vec![Node::anchor("channels"), Node::heading("Best channel")];
    let Some(ranking) = channel_plan::rank_seen(s, seen) else {
        card.push(Node::body(
            "The radio's rules (iw phy) could not be read, so which channels it may use is not known and none is compared.",
        ));
        return card;
    };
    card.push(Node::muted(format!(
        "Goal: {} (\"Channel goal\" in the settings). Each channel and width the radio may use gets points against it; fewer is better.",
        ranking.goal.word()
    )));
    match ranking.advice() {
        Advice::Stay => card.push(Node::row(vec![Node::badge("this channel is fine", Status::Ok), Node::body(ranking.says())])),
        Advice::Move { to, .. } => {
            card.push(Node::row(vec![Node::badge("a better channel exists", Status::Warning), Node::body(ranking.says())]));
            card.push(move_form(s, &to.block));
            card.push(Node::muted("Nothing moves until you apply that plan. The access point restarts on the new channel and every device joins again (a few seconds; a radar channel first listens for a minute or more, as the table says). Press Keep once you are back on the Wi-Fi; without Keep, or with Undo, the old channel comes back."));
        }
    }
    card.push(Node::body(match ranking.place() {
        Some(place) => format!(
            "This network's {} is number {place} of the {} the radio may use.",
            ranking.current.block.said(),
            ranking.best_first.len()
        ),
        None => {
            format!("This network's {} is not one the radio may start a network on now (its rules, iw phy).", ranking.current.block.said())
        }
    }));
    card.push(ranking_table(&ranking, &ranking.best_first, true));
    if !ranking.wider.is_empty() {
        card.push(Node::muted(format!(
            "Wider than wick sets today: the radio and the rules allow {} MHz here, scored the same way for comparison; wick writes up to {} MHz.",
            ranking.wider[0].block.width,
            channel_plan::WIDEST_SETTABLE_MHZ
        )));
        card.push(ranking_table(&ranking, &ranking.wider, false));
    }
    card.push(Node::muted(planner_sources(&ranking)));
    card
}

/// How many blocks the ranking table shows (the block in use is added
/// when it is further down).
const ROWS_SHOWN: usize = 10;

fn ranking_table(ranking: &Ranking, list: &[channel_plan::Candidate], with_current: bool) -> Node<Action> {
    let mut rows: Vec<(usize, &channel_plan::Candidate)> = list.iter().enumerate().take(ROWS_SHOWN).collect();
    if with_current && ranking.place().is_none_or(|p| p > ROWS_SHOWN) {
        let at = ranking.place().map_or(0, |p| p - 1);
        rows.push((at, &ranking.current));
    }
    let rows = rows
        .into_iter()
        .map(|(at, c)| {
            let mine = if c.block == ranking.current.block { " (this network)" } else { "" };
            let place = if with_current && ranking.place().is_none() && c.block == ranking.current.block {
                "-".into()
            } else {
                (at + 1).to_string()
            };
            vec![
                Node::body(place),
                Node::body(match c.block.band {
                    Band::Five => format!("{}{mine}", c.block.channel),
                    Band::TwoPointFour => format!("{} (2.4 GHz){mine}", c.block.channel),
                }),
                Node::body(format!("{} MHz", c.block.width)),
                Node::body(c.block.centre_mhz().map_or("unknown".into(), |f| format!("{f} MHz"))),
                Node::body(c.sharing.len().to_string()),
                Node::body(c.overlapping.len().to_string()),
                Node::body(channel_plan::share(c.busy_per_mille)),
                Node::body(channel_plan::dbm(c.noise_dbm)),
                Node::body(if c.radar { format!("yes: {} check", wait_words(c.radar_wait_seconds)) } else { "no".into() }),
                Node::body(channel_plan::whole(c.points.total()).to_string()),
                Node::body(channel_plan::expect(c)),
            ]
        })
        .collect();
    let columns = vec![
        ColumnName::new("place", "rank"),
        ColumnName::new("channel", "primary channel"),
        ColumnName::new("width", "channel width"),
        ColumnName::new("centre", "centre frequency"),
        ColumnName::new("same channel", "co-channel BSSs"),
        ColumnName::new("overlapping", "overlapping BSSs"),
        ColumnName::new("busy", "busy time share"),
        ColumnName::new("noise", "noise floor"),
        ColumnName::new("radar", "DFS"),
        ColumnName::new("points", "cost"),
        ColumnName::new("what to expect", "effect"),
    ];
    Node::Table { columns, rows }
}

/// What the ranking was made from, in a sentence.
fn planner_sources(ranking: &Ranking) -> String {
    let heard = match ranking.heard {
        0 => "no networks heard (no survey the router still knows of)".to_string(),
        1 => "1 network heard in the last survey".to_string(),
        n => format!("{n} networks heard in the last survey"),
    };
    format!(
        "Made from: the radio's rules (iw phy: radar, the power each channel allows), how busy {} channels were when the radio last listened there and their noise (iw survey dump, read without disturbing anyone; on the channel in use, this network's own devices count too), and {heard}.",
        ranking.loads_counted
    )
}

/// The form that plans the move: the band, channel and width fields of
/// the settings form, filled with the recommendation. Sending it is the
/// same check, plan, apply and keep as typing them in the settings.
fn move_form(s: &Settings, to: &channel_plan::Block) -> Node<Action> {
    let mut fields: Vec<Field> = fields(s).into_iter().filter(|f| matches!(f.key.as_str(), "band" | "channel" | "width")).collect();
    for field in &mut fields {
        field.value = match field.key.as_str() {
            "band" => band_label(to.band).to_string(),
            "channel" => to.channel.to_string(),
            _ => to.width.to_string(),
        };
    }
    Node::Form { on_submit: Action::Propose { job: ABOUT.id.into() }, fields, submit: format!("Plan the move to {}", to.said()) }
}

// ---------------------------------------------------------------------------
// The numbers this job measures.
// ---------------------------------------------------------------------------

fn metrics(s: &Settings, seen: &Seen) -> Vec<Metric> {
    let unknown = |why: &str| Reading::Unknown(why.to_string());
    let off = "no access point is running";
    let on_air = seen.on_air.as_ref();
    let in_use = seen.channel_load.as_deref().and_then(|loads| loads.iter().find(|l| l.in_use));
    let not_counted = "the radio's survey dump could not be read, or counted no time on this channel";
    let ranking = channel_plan::rank_seen(&as_on_air(s, seen), seen);
    let heard = seen.survey.as_deref().unwrap_or_default();
    let on_our_channel = match (&ranking, heard.is_empty()) {
        (Some(r), false) => Reading::Count(u64::try_from(r.current.sharing.len()).unwrap_or(u64::MAX)),
        _ => unknown("no survey the router still knows of; survey the air to count"),
    };
    let better = match ranking.as_ref().map(|r| (r, r.advice())) {
        Some((r, Advice::Move { to, gain })) => Reading::State {
            words: format!("{}, {} points better {}", to.block.said(), channel_plan::whole(gain), r.goal.aim()),
            good: Some(false),
        },
        Some((r, Advice::Stay)) => Reading::State { words: format!("stay on {}", r.current.block.said()), good: Some(true) },
        None => unknown("the radio's rules (iw phy) could not be read"),
    };
    vec![
        Metric::new(
            "channel",
            "Channel",
            "primary channel (IEEE 802.11 channel number)",
            on_air.and_then(|a| a.channel).map_or(unknown(off), |c| Reading::State { words: c.to_string(), good: None }),
        ),
        Metric::new(
            "channel_width",
            "Channel width",
            "operating channel width",
            on_air.and_then(|a| a.width_mhz).map_or(unknown(off), Reading::Megahertz),
        ),
        Metric::new(
            "frequency",
            "Frequency",
            "primary channel centre frequency",
            on_air.and_then(|a| a.frequency_mhz).map_or(unknown(off), Reading::Megahertz),
        ),
        Metric::new(
            "devices_joined",
            "Devices on the Wi-Fi",
            "associated stations",
            seen.devices.map_or(unknown("the joined devices could not be read"), |n| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX))),
        ),
        Metric::new(
            "busy_share",
            "Air busy on this channel",
            "channel busy time / active time (survey dump)",
            in_use.and_then(ChannelLoad::busy_per_mille).map_or(unknown(not_counted), Reading::PerMille),
        ),
        Metric::new(
            "noise_floor",
            "Background noise",
            "noise floor",
            in_use.and_then(|l| l.noise_dbm).map_or(unknown(not_counted), Reading::Dbm),
        ),
        Metric::new(
            "best_signal",
            "Strongest device signal",
            "highest station signal (RSSI)",
            seen.best_signal_dbm.map_or(unknown("no joined device's signal was read"), Reading::Dbm),
        ),
        Metric::new("networks_on_our_channel", "Other networks on this channel", "co-channel BSSs (last survey)", on_our_channel),
        Metric::new("better_channel", "A better channel", "channel planner recommendation", better),
    ]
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

fn channel_text(on_air: &OnAir, chosen_at_start: bool) -> String {
    let chosen = if chosen_at_start { ", chosen by the radio at start" } else { "" };
    match (on_air.channel, on_air.frequency_mhz) {
        (Some(c), Some(f)) => format!("{c} ({f} MHz{chosen})"),
        (Some(c), None) => format!("{c}{}", if chosen_at_start { " (chosen by the radio at start)" } else { "" }),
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

/// The board's air as both ways see it, from its recordings: the access
/// point on 149 at 80 MHz, its radio's rules, the last survey (synthetic,
/// see the fixtures README), how busy each channel was and the one phone
/// joined. For the tests of this job's files.
#[cfg(test)]
pub(crate) fn board_air() -> (Settings, Seen) {
    use crate::programs::{fixture, iw};
    use wick_core::{Answer, Answers};
    let s = Settings {
        interface: "wlp3s0".into(),
        name: Ssid::parse("Wick").unwrap_or_default(),
        channel: 149,
        width: 80,
        ..Settings::default()
    };
    let (devices, radios) = (fixture("iw-dev.txt"), fixture("iw-phy.txt"));
    let radio = radio_rules(&s, &Seen::default(), Some(&devices), Some(&radios));
    let on_air = iw::parse_devices(&devices).into_iter().find(|r| r.is_access_point()).map(|r| OnAir {
        interface: r.interface,
        name: r.ssid,
        channel: r.channel,
        frequency_mhz: r.frequency_mhz,
        width_mhz: r.width_mhz,
    });
    let mut answers = Answers::new();
    for (look, file) in [
        (iw::survey("wlp3s0"), "iw-wlp3s0-scan-dump.txt"),
        (iw::channel_load("wlp3s0"), "iw-wlp3s0-survey-dump.txt"),
        (iw::stations("wlp3s0"), "iw-wlp3s0-station-dump.txt"),
    ] {
        answers.insert(look, Answer::Text(fixture(file)));
    }
    let mut seen = Seen { radio, on_air, devices: Some(1), ..Seen::default() };
    see_air(&mut seen, "wlp3s0", &answers);
    (s, seen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::wpa::check_password;

    #[test]
    fn the_job_measures_its_channel_its_air_and_its_devices() {
        let (s, seen) = board_air();
        let metrics = WirelessNetwork.metrics(&s, &seen);
        let reading = |id: &str| metrics.iter().find(|m| m.id == id).map(|m| m.reading.clone());
        assert_eq!(reading("channel"), Some(Reading::State { words: "149".into(), good: None }));
        assert_eq!(reading("channel_width"), Some(Reading::Megahertz(80)));
        assert_eq!(reading("frequency"), Some(Reading::Megahertz(5745)));
        assert_eq!(reading("devices_joined"), Some(Reading::Count(1)));
        assert_eq!(reading("busy_share"), Some(Reading::PerMille(26)), "4 of 150 ms on the channel in use");
        assert_eq!(reading("noise_floor"), Some(Reading::Dbm(-111)));
        assert_eq!(reading("best_signal"), Some(Reading::Dbm(-46)), "the phone, from iw station dump");
        assert_eq!(reading("networks_on_our_channel"), Some(Reading::Count(1)), "the hotel's other access point on 149");
        let stay = Reading::State { words: "stay on channel 149 at 80 MHz".into(), good: Some(true) };
        assert_eq!(reading("better_channel"), Some(stay));
        let ids: Vec<&str> = metrics.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids.len(), 9);
        assert!(metrics.iter().all(|m| !m.plain.is_empty() && !m.term.is_empty()));
    }

    #[test]
    fn what_could_not_be_read_is_unknown_never_zero() {
        let (s, _) = board_air();
        let metrics = WirelessNetwork.metrics(&s, &Seen::default());
        for id in ["channel", "busy_share", "noise_floor", "best_signal", "networks_on_our_channel", "better_channel", "devices_joined"] {
            let reading = metrics.iter().find(|m| m.id == id).map(|m| m.reading.clone());
            assert!(matches!(reading, Some(Reading::Unknown(_))), "{id}: {reading:?}");
        }
        let (s, mut seen) = board_air();
        seen.survey = Some(Vec::new());
        let quiet = WirelessNetwork.metrics(&s, &seen);
        let count = quiet.iter().find(|m| m.id == "networks_on_our_channel").map(|m| m.reading.text()).unwrap_or_default();
        assert!(
            count.starts_with("not known: no survey the router still knows of"),
            "an empty survey is not proof of an empty sky: {count}"
        );
    }

    #[test]
    fn the_planners_weights_are_checked_together_and_on_load() {
        let mut s = settings();
        assert!(s.planner.set(&channel_plan::FAINT, -50) && s.planner.set(&channel_plan::LOUD, -60));
        assert!(check(&s).iter().any(|p| p.says.contains("must be below")));
        assert!(WirelessNetwork.check_file(&s).iter().any(|p| p.says.contains("must be below")));
        let typed = Changes::check(&[("goal".to_string(), "speed".to_string())], &fields(&settings())).unwrap_or_else(|p| panic!("{p:?}"));
        let mut taken = settings();
        assert!(take_changes(&mut taken, &typed).is_empty());
        assert_eq!(taken.goal, Goal::Speed);
        let text = serde_json::to_string(&settings()).unwrap_or_default();
        assert!(text.contains("\"goal\":\"balanced\"") && !text.contains("planner") && !text.contains("channel_check"), "{text}");
    }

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
    fn any_country_is_taken_and_its_rules_come_from_the_radio_not_a_list() {
        let s = Settings { country: Country::parse("BO").unwrap_or_default(), ..settings() };
        assert!(check(&s).is_empty(), "no list of countries in the job: {:?}", check(&s));
        assert_eq!(Country::parse("de").map(String::from), Ok("DE".into()), "kept in capitals");
        for wrong in ["", "D", "DEU", "D1", "XA", "ZZ", "QM", "AA", "D\n"] {
            assert!(Country::parse(wrong).is_err(), "{wrong:?}");
        }
        let file = r#"{"interface":"wlp3s0","country":"US\ninterface=evil","name":"Wick","password":"","band":"5","channel":36,"width":80,"security":"wpa2","hidden":false,"isolation":false}"#;
        assert!(serde_json::from_str::<Settings>(file).is_err(), "a hand-edited country cannot carry a second line");
    }

    #[test]
    fn without_the_radios_list_only_what_every_country_allows_is_taken() {
        let s = Settings { band: Band::TwoPointFour, channel: 13, width: 20, ..settings() };
        let says = check_radio(&s, None, None);
        assert!(says.iter().any(|p| p.says.contains("channel 13 is not allowed in every country")), "{says:?}");
        assert!(check_radio(&Settings { channel: 11, ..s }, None, None).is_empty());
    }

    #[test]
    fn the_country_the_radio_follows_is_its_own_when_it_keeps_one() {
        use crate::programs::{fixture, iw};
        let mut answers = wick_core::Answers::new();
        answers.insert(iw::regulatory(), wick_core::Answer::Text(fixture("iw-reg.txt")));
        let (_, mut seen) = board_air();
        see_country(&mut seen, &answers);
        let followed = seen.regulatory.clone().unwrap_or_default();
        assert_eq!((followed.phy.as_deref(), followed.self_managed, followed.country.as_str()), (Some("phy0"), true, "US"));
        let s = Settings { country: Country::parse("DE").unwrap_or_default(), ..board_air().0 };
        let warning = country_warning(&s, &seen).unwrap_or_default();
        assert!(warning.contains("chooses its country itself") && warning.contains("checked against US's rules"), "{warning}");
    }

    #[test]
    fn a_radar_channel_warns_about_the_wait() {
        let new = Settings { channel: 100, ..settings() };
        assert!(notice(&settings(), &new, None).contains("shared with radar"));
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
