//! `iw`: the Wi-Fi tool. Which radios exist, what each is doing, and which
//! devices are joined to an access point.
//!
//! `iw` prints text meant for people, indented with tabs:
//!
//! ```text
//! phy#0
//!     Interface wlp3s0
//!         ssid Wick
//!         type AP
//!         channel 153 (5765 MHz), width: 80 MHz, center1: 5775 MHz
//! ```
//!
//! and, for `station dump`, one block per joined device:
//!
//! ```text
//! Station 02:00:00:00:00:0d (on wlp3s0)
//!     signal:      -46 [-46] dBm
//!     connected time:    394 seconds
//! ```
//!
//! and, for `phy`, one block per radio with the rules it follows: each
//! channel it knows, with its limits, and the channel widths at which it can
//! listen for radar while it is an access point:
//!
//! ```text
//! Wiphy phy0
//!     Band 2:
//!         Frequencies:
//!             * 5180.0 MHz [36] (22.0 dBm)
//!             * 5260.0 MHz [52] (22.0 dBm) (no IR, radar detection)
//!             * 5845.0 MHz [169] (disabled)
//!     valid interface combinations:
//!          * #{ AP } <= 4,
//!            total <= 4, #channels <= 1, radar detect widths: { 20 MHz (no HT), 20 MHz, 40 MHz, 80 MHz }
//! ```
//!
//! "no IR" (no initiating radiation) means the radio may not be the first to
//! send there, so it cannot start a network there; "radar detection" means
//! the channel is shared with radar (DFS), where an access point must listen
//! first and leave when it hears radar, which only radios listing "radar
//! detect widths" can do.
//!
//! `iw phy` also lists, per band, the radio's abilities as numbers
//! (`Capabilities: 0x19e3` is the HT capability field, `VHT Capabilities
//! (0x33800176)` the VHT one: IEEE 802.11-2020, the HT Capability
//! Information and VHT Capabilities Information fields),
//! its HE abilities as an access point (`HE Iftypes: AP`), the interface
//! kinds it can be, how many access points it can run at once
//! (`#{ AP } <= 16`), and whether it can listen to other networks while it
//! is one (`Device supports AP scan.`).
//!
//! `iw dev <if> scan dump` lists the networks the radio heard in its last
//! scan (the kernel keeps them a while); `iw dev <if> scan ap-force` makes
//! an access point scan, leaving its channel for a moment. `iw dev <if> set
//! txpower limit <mBm>` caps how loud the radio sends (mBm: hundredths of a
//! dBm; the radio's own legal limit per channel still applies), `auto`
//! lifts the cap.
//!
//! The iw authors say this output is not meant for scripts and may change;
//! these readers therefore take only a few well-known lines, ignore the rest,
//! and are tested against the board's recordings (`iw phy` recorded on the
//! board on 2026-12-01: phy0 is the access point's radio, which can listen
//! for radar; phy1 the uplink's USB radio, which cannot).

use wick_core::{Allow, Change, Command, Look};

pub const READ_DEVICES: Allow = Allow::Program { program: "iw", args: &["dev"] };
pub const READ_RADIOS: Allow = Allow::Program { program: "iw", args: &["phy"] };

/// `iw phy`: every radio, with the channels it may use and how.
pub fn radios() -> Look {
    Look::command("iw", &["phy"])
}
pub const READ_STATIONS: Allow = Allow::Program { program: "iw", args: &["dev", "*", "station", "dump"] };

/// `iw dev`: every Wi-Fi interface.
pub fn devices() -> Look {
    Look::command("iw", &["dev"])
}

/// `iw dev <interface> station dump`: devices joined to an access point.
pub fn stations(interface: &str) -> Look {
    Look::command("iw", &["dev", interface, "station", "dump"])
}

pub const READ_LINK: Allow = Allow::Program { program: "iw", args: &["dev", "*", "link"] };

/// `iw dev <interface> link`: the network a Wi-Fi client is joined to, and
/// how well it hears it.
pub fn link(interface: &str) -> Look {
    Look::command("iw", &["dev", interface, "link"])
}

/// What a Wi-Fi client is joined to, from `iw dev <if> link`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Link {
    /// The access point's hardware address (BSSID).
    pub access_point: String,
    pub ssid: Option<String>,
    pub frequency_mhz: Option<u32>,
    pub signal_dbm: Option<i32>,
}

/// Read `Connected to <bssid> (on <if>)` and its `SSID:`, `freq:` and
/// `signal:` lines. `Not connected.` (or anything else) is `None`.
pub fn parse_link(text: &str) -> Option<Link> {
    let first = text.lines().find(|l| l.starts_with("Connected to "))?;
    let access_point = first.trim_start_matches("Connected to ").split_whitespace().next()?.to_lowercase();
    let mut link = Link { access_point, ..Link::default() };
    for line in text.lines().map(str::trim) {
        let Some((key, value)) = line.split_once(':') else { continue };
        match key {
            "SSID" => link.ssid = Some(value.trim().to_string()),
            "freq" => link.frequency_mhz = value.trim().split('.').next().and_then(|f| f.parse().ok()),
            "signal" => link.signal_dbm = first_signed(value),
            _ => {}
        }
    }
    Some(link)
}

/// The two link rates of a joined Wi-Fi client, in bit/s, from the
/// `rx bitrate:` and `tx bitrate:` lines of `iw dev <if> link` ("270.0
/// MBit/s VHT-MCS 7 ..."): the speeds the two radios agreed to receive and
/// send at, not the traffic. `None` for a line that is not there.
pub fn parse_link_rates(text: &str) -> (Option<u64>, Option<u64>) {
    let rate = |key: &str| {
        let line = text.lines().map(str::trim).find_map(|l| l.strip_prefix(key))?;
        let mut words = line.split_whitespace();
        let number = words.next()?;
        let scale: u64 = match words.next()? {
            "MBit/s" => 1_000_000,
            "kBit/s" => 1_000,
            "GBit/s" => 1_000_000_000,
            _ => return None,
        };
        let (whole, tenths) = number.split_once('.').unwrap_or((number, "0"));
        let whole: u64 = whole.parse().ok()?;
        let tenth: u64 = tenths.chars().next().and_then(|c| c.to_digit(10)).map_or(0, u64::from);
        Some(whole.saturating_mul(scale).saturating_add(tenth * scale / 10))
    };
    (rate("rx bitrate:"), rate("tx bitrate:"))
}

/// One Wi-Fi interface from `iw dev`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Radio {
    pub interface: String,
    /// The radio it belongs to: `phy0` (from the `phy#0` line above it).
    pub phy: String,
    /// "AP" for an access point, "managed" for a client.
    pub kind: String,
    pub ssid: Option<String>,
    pub channel: Option<u32>,
    pub frequency_mhz: Option<u32>,
    pub width_mhz: Option<u32>,
    /// The centre of the whole channel block, for 40/80 MHz.
    pub center_mhz: Option<u32>,
    /// The interface's own hardware address (`addr`), lower case.
    pub address: Option<String>,
    /// How loud it sends now (`txpower 15.00 dBm`), in mBm: hundredths of
    /// a dBm, as nl80211 counts.
    pub power_mbm: Option<i32>,
}

impl Radio {
    pub fn is_access_point(&self) -> bool {
        self.kind == "AP"
    }
}

/// The access points that are ports of `bridge`: radios in AP mode whose
/// interface `ip -j addr` lists with that bridge as master.
pub fn access_points_in(bridge: &str, interfaces: &[crate::programs::ip::Interface], radios: &[Radio]) -> Vec<String> {
    let in_bridge = |name: &str| interfaces.iter().any(|i| i.ifname == name && i.master.as_deref() == Some(bridge));
    radios.iter().filter(|r| r.is_access_point() && in_bridge(&r.interface)).map(|r| r.interface.clone()).collect()
}

/// One device joined to an access point.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Station {
    pub mac: String,
    pub signal_dbm: Option<i32>,
    pub connected_seconds: Option<u64>,
    /// Bytes the access point received from this device.
    pub rx_bytes: Option<u64>,
    /// Bytes the access point sent to this device.
    pub tx_bytes: Option<u64>,
}

pub fn parse_devices(text: &str) -> Vec<Radio> {
    let mut radios: Vec<Radio> = Vec::new();
    let mut phy = String::new();
    for line in text.lines().map(str::trim) {
        if let Some(number) = line.strip_prefix("phy#") {
            phy = format!("phy{}", number.trim());
            continue;
        }
        if let Some(name) = line.strip_prefix("Interface ") {
            radios.push(Radio { interface: name.trim().to_string(), phy: phy.clone(), ..Radio::default() });
            continue;
        }
        let Some(radio) = radios.last_mut() else { continue };
        if let Some(ssid) = line.strip_prefix("ssid ") {
            radio.ssid = Some(ssid.to_string());
        } else if let Some(kind) = line.strip_prefix("type ") {
            radio.kind = kind.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("channel ") {
            read_channel(radio, rest);
        } else if let Some(address) = line.strip_prefix("addr ") {
            radio.address = Some(address.trim().to_lowercase());
        } else if let Some(power) = line.strip_prefix("txpower ") {
            radio.power_mbm = read_mbm(power);
        }
    }
    radios
}

/// `15.00 dBm` -> 1500 (mBm).
fn read_mbm(text: &str) -> Option<i32> {
    let dbm: f64 = text.split_whitespace().next()?.parse().ok()?;
    Some((dbm * 100.0).round() as i32)
}

/// `153 (5765 MHz), width: 80 MHz, center1: 5775 MHz`
fn read_channel(radio: &mut Radio, rest: &str) {
    radio.channel = first_number(rest);
    radio.frequency_mhz = rest.split_once('(').and_then(|(_, f)| first_number(f));
    for part in rest.split(',').map(str::trim) {
        if let Some(width) = part.strip_prefix("width:") {
            radio.width_mhz = first_number(width);
        } else if let Some(center) = part.strip_prefix("center1:") {
            radio.center_mhz = first_number(center);
        }
    }
}

/// One radio's rules, from `iw phy`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RadioRules {
    /// `phy0`.
    pub phy: String,
    pub channels: Vec<ChannelRule>,
    /// The channel widths (MHz) at which this radio can listen for radar
    /// while it is an access point. Empty: it cannot use radar channels as
    /// an access point at all (typical of chips made to be clients).
    pub radar_widths_mhz: Vec<u32>,
    /// What it can do on each band (`Band 1:`, `Band 2:`...).
    pub bands: Vec<BandAbilities>,
    /// The kinds of interface it can be (`managed`, `AP`, `mesh point`),
    /// from "Supported interface modes".
    pub modes: Vec<String>,
    /// The most access points it can run at once, from its valid interface
    /// combinations (`#{ AP } <= 16`); `None` when none is listed.
    pub most_access_points: Option<u32>,
    /// It can listen to other networks while it is an access point
    /// (`Device supports AP scan.`).
    pub scans_as_access_point: bool,
}

/// What a radio can do on one band, as `iw phy` lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BandAbilities {
    /// The lowest and highest channel frequency listed in this band, MHz.
    pub lowest_mhz: u32,
    pub highest_mhz: u32,
    /// The HT capability field (`Capabilities: 0x19e3`): IEEE 802.11-2020,
    /// HT Capability Information field.
    pub ht: Option<u16>,
    /// The VHT capabilities field (`VHT Capabilities (0x33800176):`): IEEE
    /// 802.11-2020, VHT Capabilities Information field. Only on 5 GHz.
    pub vht: Option<u32>,
    /// Its HE (802.11ax) abilities when it is an access point.
    pub he_access_point: Option<HeAbilities>,
}

/// HE abilities `iw phy` lists under `HE Iftypes: AP`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeAbilities {
    pub su_beamformer: bool,
    pub su_beamformee: bool,
}

/// One channel a radio knows, and its limits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChannelRule {
    pub number: u32,
    pub frequency_mhz: u32,
    /// The radio may not use it at all here.
    pub disabled: bool,
    /// "no IR": the radio may not be the first to send, so it cannot start
    /// a network here (before the radar listen, radar channels say this too).
    pub no_ir: bool,
    /// Shared with radar (DFS).
    pub radar: bool,
    /// The most the radio may send with here (`(24.0 dBm)`), in mBm.
    pub most_power_mbm: Option<i32>,
}

impl RadioRules {
    /// The rule for a channel number on one band (`five_ghz`: 5 GHz, else
    /// 2.4 GHz), if the radio lists it.
    pub fn channel(&self, number: u32, five_ghz: bool) -> Option<&ChannelRule> {
        let band = |mhz: u32| if five_ghz { (BAND_5_LOWEST_MHZ..BAND_6_LOWEST_MHZ).contains(&mhz) } else { mhz < BAND_5_LOWEST_MHZ };
        self.channels.iter().find(|c| c.number == number && band(c.frequency_mhz))
    }

    /// What it can do on 5 GHz (`five_ghz`) or 2.4 GHz, if it lists that band.
    pub fn abilities(&self, five_ghz: bool) -> Option<&BandAbilities> {
        let band = |mhz: u32| if five_ghz { (BAND_5_LOWEST_MHZ..BAND_6_LOWEST_MHZ).contains(&mhz) } else { mhz < BAND_5_LOWEST_MHZ };
        self.bands.iter().find(|b| band(b.lowest_mhz))
    }

    /// Can it be a mesh point (802.11s)?
    pub fn can_mesh(&self) -> bool {
        self.modes.iter().any(|m| m == "mesh point")
    }
}

/// 5 GHz channels start at 5150 MHz; below is 2.4 GHz (and 900 MHz).
const BAND_5_LOWEST_MHZ: u32 = 5000;
/// 6 GHz channels start at 5925 MHz (their numbers start again at 1).
const BAND_6_LOWEST_MHZ: u32 = 5925;

/// Read `iw phy`: per radio, its channels with their flags, the widths at
/// which it can listen for radar, its abilities per band, the interface
/// kinds it can be and how many access points it can run. Lines it does not
/// know are skipped.
pub fn parse_radios(text: &str) -> Vec<RadioRules> {
    let mut radios: Vec<RadioRules> = Vec::new();
    // Where in a radio's block the line is: its list of interface kinds, or
    // the HE abilities of an access point.
    let mut in_modes = false;
    let mut in_access_point_he = false;
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix("Wiphy ") {
            radios.push(RadioRules { phy: name.trim().to_string(), ..RadioRules::default() });
            continue;
        }
        let Some(radio) = radios.last_mut() else { continue };
        if in_modes {
            match line.strip_prefix("* ") {
                Some(mode) => {
                    radio.modes.push(mode.trim().to_string());
                    continue;
                }
                None => in_modes = false,
            }
        }
        if line == "Supported interface modes:" {
            in_modes = true;
        } else if line.starts_with("Band ") {
            radio.bands.push(BandAbilities::default());
            in_access_point_he = false;
        } else if let Some(hex) = line.strip_prefix("Capabilities: 0x") {
            if let Some(band) = radio.bands.last_mut() {
                band.ht = u16::from_str_radix(hex.trim(), 16).ok();
            }
        } else if let Some(rest) = line.strip_prefix("VHT Capabilities (0x") {
            if let Some(band) = radio.bands.last_mut() {
                band.vht = rest.split(')').next().and_then(|hex| u32::from_str_radix(hex, 16).ok());
            }
        } else if let Some(kinds) = line.strip_prefix("HE Iftypes:") {
            in_access_point_he = kinds.split(',').any(|k| k.trim() == "AP");
            if let (true, Some(band)) = (in_access_point_he, radio.bands.last_mut()) {
                band.he_access_point = Some(HeAbilities::default());
            }
        } else if line.starts_with("Bitrates") || line.starts_with("Frequencies") {
            in_access_point_he = false;
        } else if in_access_point_he && (line == "SU Beamformer" || line == "SU Beamformee") {
            if let Some(he) = radio.bands.last_mut().and_then(|b| b.he_access_point.as_mut()) {
                he.su_beamformer |= line == "SU Beamformer";
                he.su_beamformee |= line == "SU Beamformee";
            }
        } else if line == "Device supports AP scan." {
            radio.scans_as_access_point = true;
        }
        if let Some(channel) = line.strip_prefix("* ").and_then(read_channel_rule) {
            if let Some(band) = radio.bands.last_mut() {
                band.lowest_mhz = if band.lowest_mhz == 0 { channel.frequency_mhz } else { band.lowest_mhz.min(channel.frequency_mhz) };
                band.highest_mhz = band.highest_mhz.max(channel.frequency_mhz);
            }
            radio.channels.push(channel);
        }
        if let Some((_, widths)) = line.split_once("radar detect widths:") {
            radio.radar_widths_mhz.extend(read_widths(widths));
        }
        if let Some(most) = read_access_point_limit(line) {
            radio.most_access_points = Some(radio.most_access_points.map_or(most, |seen| seen.max(most)));
        }
    }
    radios
}

/// `* #{ managed } <= 2, #{ AP } <= 16,` -> 16: the limit of the group that
/// holds access points (`AP`), if the line has one.
fn read_access_point_limit(line: &str) -> Option<u32> {
    line.split("#{")
        .skip(1)
        .filter_map(|group| {
            let (kinds, rest) = group.split_once('}')?;
            if !kinds.split(',').any(|k| k.trim() == "AP") {
                return None;
            }
            first_number(rest.trim_start().strip_prefix("<=")?)
        })
        .max()
}

/// `5260.0 MHz [52] (22.0 dBm) (no IR, radar detection)`; older iw writes
/// `5260 MHz`.
fn read_channel_rule(line: &str) -> Option<ChannelRule> {
    let (frequency, rest) = line.split_once(" MHz [")?;
    let frequency_mhz = frequency.split('.').next()?.trim().parse().ok()?;
    let (number, flags) = rest.split_once(']')?;
    let has = |flag: &str| flags.contains(flag);
    let most_power_mbm = flags.split('(').find_map(|part| part.trim_end().strip_suffix(" dBm)")).and_then(read_mbm);
    Some(ChannelRule {
        number: number.trim().parse().ok()?,
        frequency_mhz,
        disabled: has("(disabled)"),
        no_ir: has("no IR") || has("passive scan"),
        radar: has("radar detection"),
        most_power_mbm,
    })
}

/// `{ 20 MHz (no HT), 20 MHz, 40 MHz, 80 MHz }` -> 20, 40, 80 (`80+80` is
/// not a width this file uses, so it is left out).
fn read_widths(text: &str) -> Vec<u32> {
    let inside = text.split_once('{').map_or(text, |(_, rest)| rest.split('}').next().unwrap_or_default());
    let mut widths: Vec<u32> = inside.split(',').filter_map(|w| w.trim().split_once(" MHz")?.0.parse().ok()).collect();
    widths.sort_unstable();
    widths.dedup();
    widths
}

pub fn parse_stations(text: &str) -> Vec<Station> {
    let mut stations: Vec<Station> = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("Station ") {
            let mac = rest.split_whitespace().next().unwrap_or_default();
            stations.push(Station { mac: mac.to_lowercase(), ..Station::default() });
            continue;
        }
        let (Some(station), Some((key, value))) = (stations.last_mut(), line.trim().split_once(':')) else { continue };
        match key.trim() {
            "signal" => station.signal_dbm = first_signed(value),
            "connected time" => station.connected_seconds = first_number(value).map(u64::from),
            "rx bytes" => station.rx_bytes = value.trim().parse().ok(),
            "tx bytes" => station.tx_bytes = value.trim().parse().ok(),
            _ => {}
        }
    }
    stations
}

/// `iw dev <interface> scan dump`: the networks the radio heard in its
/// last scan. It needs no root (nl80211 lets anyone ask), and it never
/// makes the radio listen: only a survey does.
pub const READ_SURVEY: Allow = Allow::Program { program: "iw", args: &["dev", "*", "scan", "dump"] };

pub fn survey(interface: &str) -> Look {
    Look::command("iw", &["dev", interface, "scan", "dump"])
}

/// Making an access point listen to the networks around (a site survey):
/// `iw dev <interface> scan ap-force`. Without `ap-force` the kernel
/// refuses a scan on an access point; with it the radio leaves its channel
/// for a moment on each channel it listens to.
pub const SURVEY: Change = Change::high(
    Allow::Program { program: "iw", args: &["dev", "*", "scan", "ap-force"] },
    "makes the radio leave its channel for a moment to listen: devices on the Wi-Fi may pause, and a few drivers drop them",
);

/// `iw dev <interface> scan ap-force`
pub fn survey_now(interface: &str) -> Command {
    Command::program_with("iw", vec!["dev".into(), interface.into(), "scan".into(), "ap-force".into()])
}

/// Capping how loud the radio sends: `iw dev <interface> set txpower limit
/// <mBm>`. The kernel (mac80211) takes whole dBm only and never goes above
/// the radio's legal limit for the channel.
pub const SET_POWER_LIMIT: Change = Change::high(
    Allow::Program { program: "iw", args: &["dev", "*", "set", "txpower", "limit", "?"] },
    "caps how loud the radio sends: devices far away may lose the Wi-Fi",
);

/// Lifting the cap: `iw dev <interface> set txpower auto`.
pub const SET_POWER_AUTO: Change = Change::high(
    Allow::Program { program: "iw", args: &["dev", "*", "set", "txpower", "auto"] },
    "lets the radio send as loud as its own rules allow",
);

/// Capping how loud the whole radio sends, every network it serves
/// included: `iw phy <phy> set txpower limit <mBm>`. mac80211 keeps a cap
/// set on the radio for each of its interfaces, and gives it to an
/// interface made later: the guest network's, which hostapd makes again at
/// every restart (round-3 judging NW3-16: a cap on `wlp3s0` alone left
/// `wlp3s0-guest` at full power).
pub const SET_RADIO_POWER_LIMIT: Change = Change::high(
    Allow::Program { program: "iw", args: &["phy", "*", "set", "txpower", "limit", "?"] },
    "caps how loud the radio sends on every network it serves: devices far away may lose the Wi-Fi",
);

/// Lifting the radio's cap: `iw phy <phy> set txpower auto`.
pub const SET_RADIO_POWER_AUTO: Change = Change::high(
    Allow::Program { program: "iw", args: &["phy", "*", "set", "txpower", "auto"] },
    "lets the radio send as loud as its own rules allow, on every network it serves",
);

/// Is this a radio's name as `iw` prints it (`phy0`)?
pub fn is_phy_name(name: &str) -> bool {
    name.strip_prefix("phy").is_some_and(|n| !n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The radio-wide command for "at most this many dBm" (`Some`) or "as the
/// radio decides" (`None`).
pub fn set_radio_power(phy: &str, most_dbm: Option<u32>) -> Command {
    let mut args: Vec<String> = vec!["phy".into(), phy.into(), "set".into(), "txpower".into()];
    match most_dbm {
        Some(dbm) => args.extend(["limit".into(), (dbm * 100).to_string()]),
        None => args.push("auto".into()),
    }
    Command::program_with("iw", args)
}

/// The command for "at most this many dBm" (`Some`) or "as the radio
/// decides" (`None`).
pub fn set_power(interface: &str, most_dbm: Option<u32>) -> Command {
    let mut args: Vec<String> = vec!["dev".into(), interface.into(), "set".into(), "txpower".into()];
    match most_dbm {
        Some(dbm) => args.extend(["limit".into(), (dbm * 100).to_string()]),
        None => args.push("auto".into()),
    }
    Command::program_with("iw", args)
}

/// One network the radio heard in a survey.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Neighbour {
    /// Its access point's hardware address (BSSID), lower case.
    pub bssid: String,
    /// Its name, cleaned for showing; `None` when it hides its name.
    pub ssid: Option<String>,
    pub frequency_mhz: Option<u32>,
    pub signal_dbm: Option<i32>,
    /// How long ago it was last heard, in milliseconds.
    pub heard_ms_ago: Option<u64>,
}

/// The most characters of a heard network name that are kept (an SSID is
/// at most 32 bytes; `iw` writes bytes it cannot print as `\xNN`).
const HEARD_NAME_MOST: usize = 64;

/// Read `iw dev <if> scan dump`: one `BSS <mac>(on <if>)` block per network,
/// with its `freq:`, `signal:`, `last seen:` and `SSID:` lines.
pub fn parse_survey(text: &str) -> Vec<Neighbour> {
    let mut heard: Vec<Neighbour> = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("BSS ") {
            let bssid: String = rest.chars().take_while(|c| c.is_ascii_hexdigit() || *c == ':').collect();
            heard.push(Neighbour { bssid: bssid.to_lowercase(), ..Neighbour::default() });
            continue;
        }
        let (Some(network), Some((key, value))) = (heard.last_mut(), line.trim().split_once(':')) else { continue };
        let value = value.trim();
        match key {
            "freq" => network.frequency_mhz = value.split('.').next().and_then(|f| f.parse().ok()),
            "signal" => network.signal_dbm = value.split('.').next().and_then(|s| s.trim().parse().ok()),
            "last seen" if value.ends_with("ms ago") => network.heard_ms_ago = first_number(value).map(u64::from),
            "SSID" if network.ssid.is_none() => network.ssid = heard_name(value),
            _ => {}
        }
    }
    heard
}

/// A heard name, safe to show: control characters become spaces, it is cut
/// to [`HEARD_NAME_MOST`] characters, and a name of only zero bytes (how
/// some hidden networks fill it) counts as no name.
fn heard_name(text: &str) -> Option<String> {
    let cleaned: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).take(HEARD_NAME_MOST).collect();
    let hidden = cleaned.trim().is_empty() || cleaned.split("\\x00").all(str::is_empty);
    (!hidden).then_some(cleaned)
}

fn first_number(text: &str) -> Option<u32> {
    text.split(|c: char| !c.is_ascii_digit()).find(|part| !part.is_empty())?.parse().ok()
}

fn first_signed(text: &str) -> Option<i32> {
    text.split_whitespace().next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn the_board_has_one_access_point_and_one_uplink_radio() {
        let radios = parse_devices(&fixture("iw-dev.txt"));
        assert_eq!(radios.len(), 2);
        let ap = radios.iter().find(|r| r.is_access_point());
        let expected = Radio {
            interface: "wlp3s0".into(),
            phy: "phy0".into(),
            kind: "AP".into(),
            ssid: Some("Wick".into()),
            channel: Some(149),
            frequency_mhz: Some(5745),
            width_mhz: Some(80),
            center_mhz: Some(5775),
            address: Some("02:00:00:00:00:04".into()),
            power_mbm: Some(1500),
        };
        assert_eq!(ap, Some(&expected));
        assert!(radios.iter().any(|r| r.kind == "managed" && r.ssid.as_deref() == Some("Hotel-Guest")));
    }

    #[test]
    fn one_phone_is_joined_with_a_strong_signal() {
        let stations = parse_stations(&fixture("iw-wlp3s0-station-dump.txt"));
        let expected = Station {
            mac: "02:00:00:00:00:0d".into(),
            signal_dbm: Some(-46),
            connected_seconds: Some(394),
            rx_bytes: Some(3_222_855),
            tx_bytes: Some(106_843_693),
        };
        assert_eq!(stations, [expected]);
    }

    #[test]
    fn the_uplink_radio_hears_the_hotel_at_minus_63_dbm() {
        let link = parse_link(&fixture("iw-a9000-link.txt"));
        let expected = Link {
            access_point: "02:00:00:00:00:0f".into(),
            ssid: Some("Hotel-Guest".into()),
            frequency_mhz: Some(5200),
            signal_dbm: Some(-63),
        };
        assert_eq!(link, Some(expected));
        assert_eq!(parse_link("Not connected.\n"), None);
        assert_eq!(parse_link_rates(&fixture("iw-a9000-link.txt")), (Some(270_000_000), Some(108_000_000)));
        assert_eq!(parse_link_rates("rx bitrate: 6.5 MBit/s\n"), (Some(6_500_000), None));
        assert_eq!(parse_link_rates("Not connected.\n"), (None, None));
    }

    #[test]
    fn a_radio_lists_its_channels_their_limits_and_its_radar_widths() {
        let radios = parse_radios(&fixture("iw-phy.txt"));
        let names: Vec<&str> = radios.iter().map(|r| r.phy.as_str()).collect();
        assert_eq!(names, ["phy1", "phy0"], "as the board printed them");
        let access_point = &radios[1];
        let rule = |n: u32| access_point.channel(n, true).copied();
        assert_eq!(rule(36), Some(ChannelRule { number: 36, frequency_mhz: 5180, most_power_mbm: Some(2400), ..ChannelRule::default() }));
        assert_eq!(rule(149).and_then(|c| c.most_power_mbm), Some(3000), "30 dBm on 149 to 165, as iw reg get says");
        assert!(rule(100).is_some_and(|c| c.radar && !c.no_ir && !c.disabled));
        assert!(rule(149).is_some_and(|c| !c.radar && !c.disabled));
        assert_eq!(access_point.channel(1, false).map(|c| c.frequency_mhz), Some(2412), "2.4 GHz channel 1, not 6 GHz channel 1");
        assert!(access_point.channel(14, false).is_some_and(|c| c.disabled));
        assert_eq!(
            access_point.radar_widths_mhz,
            [20, 40, 80, 160],
            "the access point's radio can listen for radar (80+80 is not one width)"
        );
        let uplink = &radios[0];
        assert_eq!(uplink.radar_widths_mhz, Vec::<u32>::new(), "the USB radio cannot listen for radar as an access point");
        assert!(uplink.channel(169, true).is_some_and(|c| c.no_ir));
    }

    #[test]
    fn older_iw_writes_whole_megahertz_and_passive_scan() {
        let radios = parse_radios("Wiphy phy1\n\t\t\t* 5260 MHz [52] (20.0 dBm) (passive scan, radar detection)\n");
        let expected =
            ChannelRule { number: 52, frequency_mhz: 5260, disabled: false, no_ir: true, radar: true, most_power_mbm: Some(2000) };
        assert_eq!(radios[0].channels, [expected]);
    }

    #[test]
    fn the_access_points_radio_lists_its_abilities_per_band() {
        let radios = parse_radios(&fixture("iw-phy.txt"));
        let radio = &radios[1];
        let five = radio.abilities(true);
        assert_eq!(five.map(|b| (b.lowest_mhz, b.highest_mhz)), Some((5180, 5885)));
        assert_eq!(five.and_then(|b| b.ht), Some(0x19e3));
        assert_eq!(five.and_then(|b| b.vht), Some(0x3380_0176));
        assert_eq!(five.and_then(|b| b.he_access_point), Some(HeAbilities { su_beamformer: true, su_beamformee: true }));
        let two = radio.abilities(false);
        assert_eq!(two.and_then(|b| b.ht), Some(0x19e3));
        assert_eq!(two.and_then(|b| b.vht), None, "no VHT on 2.4 GHz");
        assert_eq!(radio.modes, ["managed", "AP"], "no mesh point, no AP/VLAN");
        assert!(!radio.can_mesh());
        assert_eq!(radio.most_access_points, Some(16));
        assert!(radio.scans_as_access_point);
    }

    #[test]
    fn a_survey_lists_each_network_heard_with_hidden_names_left_out() {
        let heard = parse_survey(&fixture("iw-wlp3s0-scan-dump.txt"));
        assert_eq!(heard.len(), 6);
        let hotel = Neighbour {
            bssid: "02:00:00:00:00:0f".into(),
            ssid: Some("Hotel-Guest".into()),
            frequency_mhz: Some(5200),
            signal_dbm: Some(-63),
            heard_ms_ago: Some(410),
        };
        assert_eq!(heard[0], hotel);
        assert_eq!(heard[3].ssid, None, "a name of zero bytes is a hidden network");
        assert_eq!(parse_survey("BSS 02:00:00:00:00:01(on wlp3s0)\n\tSSID: bad\u{1b}[31mname\n")[0].ssid.as_deref(), Some("bad [31mname"));
    }

    #[test]
    fn transmit_power_is_capped_in_whole_dbm_or_left_to_the_radio() {
        assert_eq!(set_power("wlp3s0", Some(17)).shown(), "iw dev wlp3s0 set txpower limit 1700");
        assert_eq!(set_power("wlp3s0", None).shown(), "iw dev wlp3s0 set txpower auto");
        assert_eq!(survey_now("wlp3s0").shown(), "iw dev wlp3s0 scan ap-force");
    }

    #[test]
    fn lines_it_does_not_know_are_skipped() {
        assert_eq!(parse_stations("garbage\n\tsignal: -50 dBm\n"), []);
        assert_eq!(parse_devices("phy#0\n\tsomething new\n"), []);
    }
}
