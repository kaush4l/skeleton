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
//! scan (the kernel keeps them about 30 s: cfg80211 drops older results
//! when they are listed, `IEEE80211_SCAN_RESULT_EXPIRE`), each with the
//! channels it spans (its HT and VHT operation elements: the primary
//! channel, the second channel of a 40 MHz pair, the centre of an 80 or
//! 160 MHz block); `iw dev <if> scan ap-force` makes
//! an access point scan, leaving its channel for a moment. `iw dev <if>
//! survey dump` says how busy each channel was when the radio last listened
//! there (noise, and the milliseconds it listened, found the air busy,
//! received and sent: nl80211's channel survey); reading it disturbs
//! nothing. `iw dev <if> set
//! txpower limit <mBm>` caps how loud the radio sends (mBm: hundredths of a
//! dBm; the radio's own legal limit per channel still applies), `auto`
//! lifts the cap.
//!
//! The iw authors say this output is not meant for scripts and may change;
//! these readers therefore take only a few well-known lines, ignore the rest,
//! and are tested against the board's recordings (`iw phy` recorded on the
//! board on 2026-12-01: phy0 is the access point's radio, which can listen
//! for radar; phy1 the uplink's USB radio, which cannot).

use wick_core::state;
use wick_core::{Allow, Change, Command, Look};

pub const READ_DEVICES: Allow = Allow::Program { program: "iw", args: &["dev"] };
pub const READ_RADIOS: Allow = Allow::Program { program: "iw", args: &["phy"] };

/// `iw phy`: every radio, with the channels it may use and how.
pub fn radios() -> Look {
    Look::command("iw", &["phy"])
}

pub const READ_REGULATORY: Allow = Allow::Program { program: "iw", args: &["reg", "get"] };

/// `iw reg get`: the country whose radio rules the kernel follows, and the
/// country of each radio that keeps its own (a "self-managed" one).
pub fn regulatory() -> Look {
    Look::command("iw", &["reg", "get"])
}

/// One country line of `iw reg get`: whose rules apply, for every radio
/// (`phy: None`, the `global` block) or for one radio that keeps its own.
///
/// ```text
/// global
/// country DE: DFS-ETSI
///     (2400 - 2483 @ 40), (N/A, 20), (N/A)
///
/// phy#0 (self-managed)
/// country US: DFS-FCC
/// ```
///
/// The ranges under each line are the kernel's regulatory database; wick
/// does not read them: each radio's own list (`iw phy`) already says, per
/// channel, what that country allows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Regulatory {
    /// `None` for the `global` block; `phy0` for a radio's own block.
    pub phy: Option<String>,
    /// The radio decides its country itself (its firmware or driver), so
    /// a country set from outside may not change it.
    pub self_managed: bool,
    /// Two letters (ISO 3166-1 alpha-2), or `00` for the world rules.
    pub country: String,
    /// The radar rules the country follows (`DFS-FCC`, `DFS-ETSI`,
    /// `DFS-JP`), if named.
    pub radar_rules: Option<String>,
}

/// Read `iw reg get`. Lines it does not know are skipped.
pub fn parse_regulatory(text: &str) -> Vec<Regulatory> {
    let mut found = Vec::new();
    let (mut phy, mut self_managed) = (None, false);
    for line in text.lines().map(str::trim) {
        if line == "global" {
            (phy, self_managed) = (None, false);
        } else if let Some(rest) = line.strip_prefix("phy#") {
            let number = rest.split_whitespace().next().unwrap_or_default();
            (phy, self_managed) = (Some(format!("phy{number}")), rest.contains("self-managed"));
        } else if let Some(rest) = line.strip_prefix("country ") {
            let (country, rules) = rest.split_once(':').unwrap_or((rest, ""));
            let rules = rules.trim();
            found.push(Regulatory {
                phy: phy.clone(),
                self_managed,
                country: country.trim().to_string(),
                radar_rules: (!rules.is_empty() && rules != "DFS-UNSET").then(|| rules.to_string()),
            });
        }
    }
    found
}

/// The country a radio follows: its own block when it keeps one, else the
/// global one.
pub fn country_of<'a>(list: &'a [Regulatory], phy: &str) -> Option<&'a Regulatory> {
    list.iter().find(|r| r.phy.as_deref() == Some(phy)).or_else(|| list.iter().find(|r| r.phy.is_none()))
}
pub const READ_STATIONS: Allow = Allow::Program { program: "iw", args: &["dev", "*", "station", "dump"] };

/// `iw dev`: every Wi-Fi interface.
pub fn devices() -> Look {
    Look::command("iw", &["dev"])
}

/// What the board printed for these reads, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[
    super::Recorded { asks: devices, said: include_str!("../../fixtures/board/iw-dev.txt") },
    super::Recorded {
        asks: || Look::command("iw", &["dev", "wlp3s0", "info"]),
        said: include_str!("../../fixtures/board/iw-wlp3s0-info.txt"),
    },
    super::Recorded { asks: || stations("wlp3s0"), said: include_str!("../../fixtures/board/iw-wlp3s0-station-dump.txt") },
    super::Recorded { asks: regulatory, said: include_str!("../../fixtures/board/iw-reg.txt") },
    super::Recorded { asks: radios, said: include_str!("../../fixtures/board/iw-phy.txt") },
    super::Recorded { asks: || survey("wlp3s0"), said: include_str!("../../fixtures/board/iw-wlp3s0-scan-dump.txt") },
    super::Recorded { asks: || channel_load("wlp3s0"), said: include_str!("../../fixtures/board/iw-wlp3s0-survey-dump.txt") },
    super::Recorded { asks: || link("wlx020000000a90"), said: include_str!("../../fixtures/board/iw-a9000-link.txt") },
];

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
    /// How long ago the access point last heard it, in milliseconds
    /// (`inactive time`).
    pub inactive_ms: Option<u64>,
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
    /// hostapd can run WPA3's handshake (SAE) itself: the driver hands it
    /// the authentication frames (`Device supports SAE with AUTHENTICATE
    /// command`, nl80211's `NL80211_FEATURE_SAE`).
    pub sae_by_host: bool,
    /// The radio's firmware runs SAE for an access point itself
    /// (`[ SAE_OFFLOAD_AP ]` among its extended features).
    pub sae_offload_ap: bool,
    /// iw printed the radio's extended features at all (`Supported
    /// extended features:`; an older iw does not), so a missing
    /// `SAE_OFFLOAD_AP` there means the radio lacks it.
    pub lists_extended_features: bool,
}

/// Whether WPA3's handshake (SAE) can run on a radio that is an access
/// point, as `iw phy` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sae {
    /// hostapd runs it (a radio whose driver hands it the frames).
    ByHostapd,
    /// The radio's firmware runs it.
    ByFirmware,
    /// Neither: iw lists the radio's features and names neither.
    No,
    /// iw does not list the radio's extended features, so nothing says.
    NotKnown,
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
    /// On a radar channel, how long the radio must listen before it may
    /// send (`DFS CAC time: 600000 ms` under the channel), in ms, when iw
    /// prints it. Some countries ask for ten minutes on the weather radar
    /// channels (ETSI EN 301 893, section 4.2.6).
    pub radar_wait_ms: Option<u32>,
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

    /// Can WPA3's handshake (SAE) run on it as an access point?
    pub fn sae(&self) -> Sae {
        match (self.sae_by_host, self.sae_offload_ap, self.lists_extended_features) {
            (true, _, _) => Sae::ByHostapd,
            (false, true, _) => Sae::ByFirmware,
            (false, false, true) => Sae::No,
            (false, false, false) => Sae::NotKnown,
        }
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
        } else if line == "Device supports SAE with AUTHENTICATE command" {
            radio.sae_by_host = true;
        } else if line == "Supported extended features:" {
            radio.lists_extended_features = true;
        } else if line.starts_with("* [ SAE_OFFLOAD_AP ]") {
            radio.sae_offload_ap = true;
        }
        if let Some(wait) = line.strip_prefix("DFS CAC time:") {
            if let Some(channel) = radio.channels.last_mut() {
                channel.radar_wait_ms = first_number(wait);
            }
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
        radar_wait_ms: None,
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
            "inactive time" => station.inactive_ms = first_number(value).map(u64::from),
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
    /// Its main (primary) 20 MHz channel's frequency.
    pub frequency_mhz: Option<u32>,
    pub signal_dbm: Option<i32>,
    /// How long ago it was last heard, in milliseconds.
    pub heard_ms_ago: Option<u64>,
    /// How wide it sends (20, 40, 80 or 160 MHz) and the centre of that
    /// block, from its HT and VHT operation elements; `None` when it
    /// announced neither (then it is 20 MHz wide on its main channel).
    pub block: Option<Bonded>,
}

/// The block of channels a network sends on: its width and the centre
/// frequency of the whole block (for 20 MHz, its main channel).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bonded {
    pub width_mhz: u32,
    pub centre_mhz: u32,
}

impl Neighbour {
    /// The lowest and highest frequency it sends on, in MHz: its block, or
    /// 20 MHz around its main channel. `None` without a frequency.
    pub fn span_mhz(&self) -> Option<(u32, u32)> {
        let primary = self.frequency_mhz?;
        let Bonded { width_mhz, centre_mhz } = self.block.unwrap_or(Bonded { width_mhz: CHANNEL_MHZ, centre_mhz: primary });
        Some((centre_mhz.checked_sub(width_mhz / 2)?, centre_mhz + width_mhz / 2))
    }
}

/// One Wi-Fi channel is 20 MHz wide; wider blocks join two, four or eight.
pub const CHANNEL_MHZ: u32 = 20;

/// The centre frequency of a 20 MHz channel number, on the band of another
/// frequency (`band_of`): 2.4 GHz channels 1 to 13 are 2407 + 5 x n MHz and
/// 14 is 2484; 5 GHz channels are 5000 + 5 x n; 6 GHz channels 5950 + 5 x
/// n, and 2 is 5935 (IEEE 802.11-2020, the channel numbering of the DSSS,
/// OFDM and HE PHYs, and Annex E's operating classes). `None` for a number
/// the band does not have.
pub fn channel_frequency(channel: u32, band_of: u32) -> Option<u32> {
    match band_of {
        2400..=2500 => match channel {
            1..=13 => Some(2407 + 5 * channel),
            14 => Some(2484),
            _ => None,
        },
        BAND_5_LOWEST_MHZ..BAND_6_LOWEST_MHZ => (1..=196).contains(&channel).then(|| 5000 + 5 * channel),
        BAND_6_LOWEST_MHZ..=7125 => match channel {
            2 => Some(5935),
            1..=233 => Some(5950 + 5 * channel),
            _ => None,
        },
        _ => None,
    }
}

/// The most characters of a heard network name that are kept (an SSID is
/// at most 32 bytes; `iw` writes bytes it cannot print as `\xNN`).
const HEARD_NAME_MOST: usize = 64;

/// Which part of a heard network's block the lines are in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    /// `HT operation:` (802.11n): the main channel, and where the second
    /// channel of a 40 MHz pair is.
    Ht,
    /// `VHT operation:` (802.11ac): the width code and the centre channels.
    Vht,
    Other,
}

/// What a heard network's HT and VHT operation elements say, as read.
#[derive(Clone, Copy, Default)]
struct Operation {
    /// The second channel of a 40 MHz pair: above (+1) or below (-1).
    second: Option<i8>,
    /// The VHT channel width code: 0 is 20 or 40 MHz (then HT says), 1 is
    /// 80 MHz (160 when the second centre is one 80 MHz block away), 2 is
    /// 160 MHz, 3 is 80+80 MHz.
    vht_width: Option<u32>,
    /// The VHT centre channels ("center freq segment 1" and "2").
    centre: Option<u32>,
    centre_two: Option<u32>,
}

/// Read `iw dev <if> scan dump`: one `BSS <mac>(on <if>)` block per network,
/// with its `freq:`, `signal:`, `last seen:` and `SSID:` lines, and the
/// `* secondary channel offset:` line of its `HT operation:` and the `*
/// channel width:` and `* center freq segment` lines of its `VHT
/// operation:` (iw's scan.c prints them so).
pub fn parse_survey(text: &str) -> Vec<Neighbour> {
    let mut heard: Vec<Neighbour> = Vec::new();
    let mut operation = Operation::default();
    let mut part = Part::Other;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("BSS ") {
            finish_block(heard.last_mut(), operation);
            let bssid: String = rest.chars().take_while(|c| c.is_ascii_hexdigit() || *c == ':').collect();
            heard.push(Neighbour { bssid: bssid.to_lowercase(), ..Neighbour::default() });
            (operation, part) = (Operation::default(), Part::Other);
            continue;
        }
        let trimmed = line.trim();
        if let Some(item) = trimmed.strip_prefix("* ") {
            read_operation(&mut operation, part, item);
            continue;
        }
        part = match trimmed {
            "HT operation:" => Part::Ht,
            "VHT operation:" => Part::Vht,
            _ => Part::Other,
        };
        let (Some(network), Some((key, value))) = (heard.last_mut(), trimmed.split_once(':')) else { continue };
        let value = value.trim();
        match key {
            "freq" => network.frequency_mhz = value.split('.').next().and_then(|f| f.parse().ok()),
            "signal" => network.signal_dbm = value.split('.').next().and_then(|s| s.trim().parse().ok()),
            "last seen" if value.ends_with("ms ago") => network.heard_ms_ago = first_number(value).map(u64::from),
            "SSID" if network.ssid.is_none() => network.ssid = heard_name(value),
            _ => {}
        }
    }
    finish_block(heard.last_mut(), operation);
    heard
}

/// One `* key: value` line inside an HT or VHT operation element.
fn read_operation(operation: &mut Operation, part: Part, item: &str) {
    let Some((key, value)) = item.split_once(':') else { return };
    let value = value.trim();
    match (part, key.trim()) {
        (Part::Ht, "secondary channel offset") => {
            operation.second = match value {
                "above" => Some(1),
                "below" => Some(-1),
                _ => None,
            }
        }
        (Part::Vht, "channel width") => operation.vht_width = first_number(value),
        (Part::Vht, "center freq segment 1") => operation.centre = first_number(value).filter(|c| *c > 0),
        (Part::Vht, "center freq segment 2") => operation.centre_two = first_number(value).filter(|c| *c > 0),
        _ => {}
    }
}

/// Work out a heard network's block from its main channel and what its
/// operation elements said (IEEE 802.11-2020, the HT Operation and VHT
/// Operation elements: a VHT width code of 1 with a second centre one 80
/// MHz block away from the first is 160 MHz, centred on the second; 80+80
/// is counted as the 80 MHz block that holds the main channel).
fn finish_block(network: Option<&mut Neighbour>, operation: Operation) {
    let Some(network) = network else { return };
    let Some(primary) = network.frequency_mhz else { return };
    let centre = |channel: Option<u32>| channel.and_then(|c| channel_frequency(c, primary));
    let eighty = |at: Option<u32>| at.map(|centre_mhz| Bonded { width_mhz: 80, centre_mhz });
    let five_ghz = (BAND_5_LOWEST_MHZ..BAND_6_LOWEST_MHZ).contains(&primary);
    let vht = match (five_ghz, operation.vht_width) {
        (true, Some(1)) => match (centre(operation.centre), centre(operation.centre_two)) {
            (Some(one), Some(two)) if one.abs_diff(two) == 40 => Some(Bonded { width_mhz: 160, centre_mhz: two }),
            (one, _) => eighty(one),
        },
        (true, Some(2)) => centre(operation.centre).map(|centre_mhz| Bonded { width_mhz: 160, centre_mhz }),
        (true, Some(3)) => eighty(centre(operation.centre)),
        _ => None,
    };
    let ht = operation.second.map(|side| Bonded { width_mhz: 40, centre_mhz: primary.saturating_add_signed(i32::from(side) * 10) });
    network.block = vht.or(ht);
}

/// `iw dev <interface> survey dump`: how busy each channel was when the
/// radio last listened there (nl80211's channel survey, `NL80211_CMD_GET_SURVEY`).
/// Like `scan dump` it only reads what the kernel already counted: the
/// radio does not leave its channel, nobody's Wi-Fi pauses.
pub const READ_CHANNEL_LOAD: Allow = Allow::Program { program: "iw", args: &["dev", "*", "survey", "dump"] };

pub fn channel_load(interface: &str) -> Look {
    Look::command("iw", &["dev", interface, "survey", "dump"])
}

/// The same reading as a step of a plan, for a schedule that checks the
/// channel ("is a better one there?"): a schedule can only run a plan with
/// something in it. It reads and changes nothing, so it is low impact.
pub const READ_CHANNEL_LOAD_AGAIN: Change = Change::low(
    Allow::Program { program: "iw", args: &["dev", "*", "survey", "dump"] },
    "reads again how busy each channel is; changes nothing and disturbs nobody",
);

/// `iw dev <interface> survey dump`, as a command.
pub fn channel_load_now(interface: &str) -> Command {
    Command::program_with("iw", vec!["dev".into(), interface.into(), "survey".into(), "dump".into()])
}

/// One channel's load, from `iw dev <if> survey dump`. Times are what the
/// driver counted, in milliseconds: how long the radio listened on the
/// channel (`channel active time`), how long of that the air was busy
/// (`channel busy time`: someone sent, its own sending included), and how
/// long it received and sent itself. A driver may leave any of them out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChannelLoad {
    pub frequency_mhz: u32,
    /// The channel the radio is on now (`[in use]`).
    pub in_use: bool,
    /// The noise floor, in dBm.
    pub noise_dbm: Option<i32>,
    pub active_ms: Option<u64>,
    pub busy_ms: Option<u64>,
    pub receive_ms: Option<u64>,
    pub transmit_ms: Option<u64>,
}

impl ChannelLoad {
    /// How much of the time the radio listened the air was busy with
    /// others, in tenths of a percent: busy time less its own sending (when
    /// the driver counts it), over the time it listened. `None` when it did
    /// not listen there, or when the counts do not add up (busy longer
    /// than listened: one board's USB radio reports that, so its numbers
    /// mean something else and are not used).
    pub fn busy_per_mille(&self) -> Option<u16> {
        let active = self.active_ms.filter(|a| *a > 0)?;
        let busy = self.busy_ms?;
        if busy > active {
            return None;
        }
        let others = busy.saturating_sub(self.transmit_ms.unwrap_or(0));
        u16::try_from(others * 1000 / active).ok()
    }
}

/// Read `iw dev <if> survey dump`: one `Survey data from <if>` block per
/// channel, with its `frequency:` (and `[in use]`), `noise:` and `channel
/// ... time:` lines.
pub fn parse_channel_load(text: &str) -> Vec<ChannelLoad> {
    let mut loads: Vec<ChannelLoad> = Vec::new();
    for line in text.lines() {
        if line.starts_with("Survey data from ") {
            loads.push(ChannelLoad::default());
            continue;
        }
        let (Some(load), Some((key, value))) = (loads.last_mut(), line.trim().split_once(':')) else { continue };
        let value = value.trim();
        let ms = || value.strip_suffix(" ms").and_then(|n| n.trim().parse().ok());
        match key {
            "frequency" => {
                load.frequency_mhz = first_number(value).unwrap_or(0);
                load.in_use = value.contains("[in use]");
            }
            "noise" => load.noise_dbm = value.strip_suffix(" dBm").and_then(|n| n.trim().parse().ok()),
            "channel active time" => load.active_ms = ms(),
            "channel busy time" => load.busy_ms = ms(),
            "channel receive time" => load.receive_ms = ms(),
            "channel transmit time" => load.transmit_ms = ms(),
            _ => {}
        }
    }
    loads.retain(|l| l.frequency_mhz > 0);
    loads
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

// The radio's hardware, beside its rules (added for the board facts,
// `packages/router/src/board/`). `iw phy` also says how many antennas the
// driver knows of, how many interfaces the radio can run at once, and, in
// its HE (802.11ax) abilities, how wide an access point may send on each
// band. `parse_radios` above reads the rules; this second, separate reader
// takes only these lines, so neither changes the other.

/// The HT capability bit "Supported Channel Width Set": the radio can send
/// 40 MHz wide (bit 1 of the HT Capability Information field, IEEE
/// 802.11-2020).
pub const HT_CAN_SEND_40_MHZ: u16 = 0x0002;

/// The VHT capability bits "Supported Channel Width Set": 1 means 160 MHz,
/// 2 means 160 and 80+80 MHz (bits 2 and 3 of the VHT Capabilities
/// Information field, IEEE 802.11-2020).
pub const VHT_CAN_SEND_160_MHZ: u32 = 0b1100;

/// Which antennas a radio has, or uses, as `iw phy` prints them: one bit per
/// antenna, for sending (TX) and for hearing (RX). `0x3` is two antennas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AntennaMasks {
    /// One bit per antenna used to send.
    pub transmit: u32,
    /// One bit per antenna used to hear.
    pub receive: u32,
}

impl AntennaMasks {
    /// How many antennas: the larger of the sending and hearing counts.
    pub fn count(&self) -> u32 {
        self.transmit.count_ones().max(self.receive.count_ones())
    }
}

/// A radio's hardware facts from `iw phy`, beside the rules
/// [`parse_radios`] reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RadioHardware {
    /// `phy0`.
    pub phy: String,
    /// `Available Antennas: TX 0x3 RX 0x3`: the antennas the driver says
    /// the radio has. `None` when the driver does not say (brcmfmac, the
    /// Raspberry Pi's, has no antenna operations).
    pub available_antennas: Option<AntennaMasks>,
    /// `Configured Antennas: ...`: the antennas it uses now.
    pub configured_antennas: Option<AntennaMasks>,
    /// The most interfaces of any kind it can run at once (`total <= 16`),
    /// the largest of its valid interface combinations.
    pub most_interfaces: Option<u32>,
    /// For each band, in the order `iw phy` lists them (the order of
    /// [`RadioRules::bands`]), the widths in MHz its HE abilities allow an
    /// access point (`HE40/HE80/5GHz`, `HE160/5GHz` under `HE Iftypes:
    /// AP`). Empty for a band without HE.
    pub access_point_he_widths: Vec<Vec<u32>>,
}

impl BandAbilities {
    /// The widths in MHz this band allows by its HT and VHT abilities: 20
    /// always, 40 with HT's 40 MHz bit, 80 with VHT on top, 160 with
    /// VHT's 160 MHz bits. HE (802.11ax) widths are in
    /// [`RadioHardware::access_point_he_widths`]; 6 GHz has only those.
    pub fn widths_mhz(&self) -> Vec<u32> {
        let forty = self.ht.is_some_and(|ht| ht & HT_CAN_SEND_40_MHZ != 0);
        let mut widths = vec![CHANNEL_MHZ];
        if forty {
            widths.push(40);
        }
        if forty && self.vht.is_some() {
            widths.push(80);
        }
        if forty && self.vht.is_some_and(|vht| vht & VHT_CAN_SEND_160_MHZ != 0) {
            widths.push(160);
        }
        widths
    }
}

/// Read the hardware lines of `iw phy`: per radio, its antennas, the most
/// interfaces it can run at once and its HE access point widths per band.
/// Lines it does not know are skipped.
pub fn parse_radio_hardware(text: &str) -> Vec<RadioHardware> {
    let mut radios: Vec<RadioHardware> = Vec::new();
    // Inside the HE abilities an access point has (`HE Iftypes: AP`).
    let mut in_access_point_he = false;
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix("Wiphy ") {
            radios.push(RadioHardware { phy: name.trim().to_string(), ..RadioHardware::default() });
            in_access_point_he = false;
            continue;
        }
        let Some(radio) = radios.last_mut() else { continue };
        if line.starts_with("Band ") {
            radio.access_point_he_widths.push(Vec::new());
            in_access_point_he = false;
        } else if let Some(masks) = line.strip_prefix("Available Antennas:") {
            radio.available_antennas = read_antenna_masks(masks);
        } else if let Some(masks) = line.strip_prefix("Configured Antennas:") {
            radio.configured_antennas = read_antenna_masks(masks);
        } else if let Some(kinds) = line.strip_prefix("HE Iftypes:") {
            in_access_point_he = kinds.split(',').any(|kind| kind.trim() == "AP");
        } else if line.starts_with("EHT Iftypes:") || line.starts_with("Bitrates") || line.starts_with("Frequencies") {
            in_access_point_he = false;
        } else if in_access_point_he {
            if let Some(band) = radio.access_point_he_widths.last_mut() {
                add_he_widths(band, line);
            }
        }
        if let Some(most) = read_total_limit(line) {
            radio.most_interfaces = Some(radio.most_interfaces.map_or(most, |seen| seen.max(most)));
        }
    }
    radios
}

/// ` TX 0x3 RX 0x3` -> the two masks.
fn read_antenna_masks(text: &str) -> Option<AntennaMasks> {
    let hex = |word: &str| u32::from_str_radix(word.trim_start_matches("0x"), 16).ok();
    let words: Vec<&str> = text.split_whitespace().collect();
    match words.as_slice() {
        ["TX", transmit, "RX", receive] => Some(AntennaMasks { transmit: hex(transmit)?, receive: hex(receive)? }),
        _ => None,
    }
}

/// `total <= 16, #channels <= 1, ...` -> 16.
fn read_total_limit(line: &str) -> Option<u32> {
    let (_, rest) = line.split_once("total <=")?;
    first_number(rest)
}

/// One HE PHY capability line, as iw names the "Channel Width Set" bits
/// (IEEE 802.11ax-2021, the HE PHY Capabilities Information field):
/// `HE40/2.4GHz` is 40 MHz on 2.4 GHz,
/// `HE40/HE80/5GHz` is 40 and 80 MHz on 5 and 6 GHz, `HE160/5GHz` and
/// `HE160/HE80+80/5GHz` are 160 MHz there.
fn add_he_widths(band: &mut Vec<u32>, line: &str) {
    let widths: &[u32] = match line {
        "HE40/2.4GHz" => &[40],
        "HE40/HE80/5GHz" => &[40, 80],
        "HE160/5GHz" | "HE160/HE80+80/5GHz" => &[160],
        _ => &[],
    };
    for width in widths {
        if !band.contains(width) {
            band.push(*width);
        }
    }
}

// ------------------------------------------------ the state view (ST-2)

/// `iw dev`: the interfaces on the router's radios. The names are the
/// router's own networks (an access point's, or the one it joined).
pub static RADIOS: state::Table = super::machine_table(
    ["radios", "The radios", "iw dev", "one interface on a radio: its kind, its network's name, its channel and how loud it sends"],
    &[
        state::Column { key: "interface", plain: "Interface", expert: "Interface", shown: state::Shown::Open },
        state::Column { key: "radio", plain: "Radio", expert: "phy", shown: state::Shown::Open },
        state::Column { key: "kind", plain: "Kind", expert: "type (AP, managed)", shown: state::Shown::Open },
        state::Column { key: "name", plain: "Network name", expert: "ssid", shown: state::Shown::Open },
        state::Column { key: "channel", plain: "Channel", expert: "channel", shown: state::Shown::Open },
        state::Column { key: "width", plain: "Width", expert: "width (MHz)", shown: state::Shown::Open },
        state::Column { key: "power", plain: "Sends at", expert: "txpower (dBm)", shown: state::Shown::Open },
    ],
    &super::read_at_look("devices", "parse_devices"),
    file!(),
);

/// The rows of [`RADIOS`].
pub fn radios_rows(text: &str) -> Result<Vec<state::Row>, String> {
    let row = |r: Radio| {
        state::Row::new()
            .cell("interface", r.interface)
            .cell("radio", r.phy)
            .cell("kind", r.kind)
            .cell("name", super::or_dash(r.ssid))
            .cell("channel", super::or_dash(r.channel))
            .cell("width", super::or_dash(r.width_mhz.map(|w| format!("{w} MHz"))))
            .cell("power", super::or_dash(r.power_mbm.map(|p| format!("{} dBm", p / 100))))
    };
    Ok(parse_devices(text).into_iter().map(row).collect())
}

/// `iw dev <interface> station dump`, for each access point: the devices
/// joined to the router's Wi-Fi. A row is a person's device: personal.
pub static STATIONS: state::Table = super::machine_table(
    [
        "stations",
        "Devices on the Wi-Fi",
        "iw dev <interface> station dump",
        "one device joined to an access point: its hardware address, its signal, how long it has been joined and its bytes",
    ],
    &[
        state::Column { key: "interface", plain: "Access point", expert: "dev", shown: state::Shown::Open },
        state::Column { key: "hardware", plain: "Hardware address", expert: "Station", shown: state::Shown::Personal },
        state::Column { key: "signal", plain: "Signal", expert: "signal (dBm)", shown: state::Shown::Open },
        state::Column { key: "joined", plain: "Joined for", expert: "connected time (s)", shown: state::Shown::Open },
        state::Column { key: "received", plain: "Bytes from it", expert: "rx bytes", shown: state::Shown::Open },
        state::Column { key: "sent", plain: "Bytes to it", expert: "tx bytes", shown: state::Shown::Open },
    ],
    &super::read_at_look("stations", "parse_stations"),
    file!(),
);

/// The rows of [`STATIONS`], from one access point's station dump (the
/// state view adds which access point).
pub fn stations_rows(text: &str) -> Result<Vec<state::Row>, String> {
    let row = |s: Station| {
        state::Row::new()
            .cell("hardware", s.mac)
            .cell("signal", super::or_dash(s.signal_dbm.map(|d| format!("{d} dBm"))))
            .cell("joined", super::or_dash(s.connected_seconds.map(|c| format!("{c} s"))))
            .cell("received", super::or_dash(s.rx_bytes))
            .cell("sent", super::or_dash(s.tx_bytes))
    };
    Ok(parse_stations(text).into_iter().map(row).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn the_country_each_radio_follows_comes_from_iw_reg_get() {
        let board = parse_regulatory(&fixture("iw-reg.txt"));
        let global = Regulatory { phy: None, self_managed: false, country: "US".into(), radar_rules: Some("DFS-FCC".into()) };
        let own = Regulatory { phy: Some("phy0".into()), self_managed: true, ..global.clone() };
        assert_eq!(board, [global.clone(), own.clone()]);
        assert_eq!(country_of(&board, "phy0"), Some(&own), "a self-managed radio keeps its own");
        assert_eq!(country_of(&board, "phy1"), Some(&global), "the others follow the kernel's");
        let germany = parse_regulatory(&fixture("iw-reg-de.txt"));
        assert_eq!(germany.first().map(|r| (r.country.as_str(), r.radar_rules.as_deref())), Some(("DE", Some("DFS-ETSI"))));
    }

    #[test]
    fn whether_hostapd_can_run_wpa3_is_read_from_iw_phy() {
        let board = parse_radios(&fixture("iw-phy.txt"));
        let sae = |phy: &str| board.iter().find(|r| r.phy == phy).map(RadioRules::sae);
        assert_eq!(sae("phy0"), Some(Sae::ByHostapd), "the board's access point radio lists the AUTHENTICATE line");
        let without = parse_radios(&fixture("iw-phy.txt").replace("\tDevice supports SAE with AUTHENTICATE command\n", ""));
        assert_eq!(without.iter().find(|r| r.phy == "phy0").map(RadioRules::sae), Some(Sae::No), "the extended features are listed");
        let old_iw = parse_radios("Wiphy phy0\n\tSupported interface modes:\n\t\t * AP\n");
        assert_eq!(old_iw.first().map(RadioRules::sae), Some(Sae::NotKnown));
    }

    #[test]
    fn a_radar_channels_wait_is_read_where_iw_prints_it() {
        let germany = parse_radios(&fixture("iw-phy-de.txt"));
        let radio = germany.first().cloned().unwrap_or_default();
        let wait = |channel: u32| radio.channel(channel, true).and_then(|c| c.radar_wait_ms);
        assert_eq!((wait(52), wait(124), wait(36)), (Some(60_000), Some(600_000), None));
        assert_eq!(radio.channel(13, false).map(|c| c.disabled), Some(false), "13 is allowed in this country");
        let board = parse_radios(&fixture("iw-phy.txt"));
        assert!(board.iter().flat_map(|r| &r.channels).all(|c| c.radar_wait_ms.is_none()), "the board's iw prints no wait");
    }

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
            inactive_ms: Some(9_982),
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
            ChannelRule { number: 52, frequency_mhz: 5260, no_ir: true, radar: true, most_power_mbm: Some(2000), ..ChannelRule::default() };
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
            block: Some(Bonded { width_mhz: 40, centre_mhz: 5190 }),
        };
        assert_eq!(heard[0], hotel, "its HT operation says the second channel is below 40: the pair 36 and 40");
        assert_eq!(hotel.span_mhz(), Some((5170, 5210)));
        assert_eq!(heard[1].block, None, "Hotel-Staff announced no operation element: 20 MHz");
        assert_eq!(heard[1].span_mhz(), Some((5190, 5210)));
        assert_eq!(heard[3].ssid, None, "a name of zero bytes is a hidden network");
        assert_eq!(parse_survey("BSS 02:00:00:00:00:01(on wlp3s0)\n\tSSID: bad\u{1b}[31mname\n")[0].ssid.as_deref(), Some("bad [31mname"));
    }

    /// As iw's scan.c prints the HT and VHT operation elements (synthetic:
    /// the board's own scan dump was never recorded, see the fixtures README).
    fn heard_with(primary: &str, operation: &str) -> Neighbour {
        let text = format!("BSS 02:00:00:00:00:21(on wlp3s0)\n\tfreq: {primary}\n\tsignal: -55.00 dBm\n{operation}\tRSN:\t * Version: 1\n");
        parse_survey(&text).into_iter().next().unwrap_or_default()
    }

    #[test]
    fn a_heard_networks_block_comes_from_its_ht_and_vht_operation() {
        let ht = |offset: &str| {
            format!(
                "\tHT operation:\n\t\t * primary channel: 0\n\t\t * secondary channel offset: {offset}\n\t\t * STA channel width: any\n"
            )
        };
        let vht = |width: &str, one: u32, two: u32| {
            format!("\tVHT operation:\n\t\t * channel width: {width}\n\t\t * center freq segment 1: {one}\n\t\t * center freq segment 2: {two}\n\t\t * VHT basic MCS set: 0xfffc\n")
        };
        let block = |n: &Neighbour| n.block.map(|b| (b.width_mhz, b.centre_mhz));
        let eighty = heard_with("5180.0", &(ht("above") + &vht("1 (80 MHz)", 42, 0)));
        assert_eq!(block(&eighty), Some((80, 5210)), "36 to 48, centred on channel 42");
        assert_eq!(eighty.span_mhz(), Some((5170, 5250)));
        let one_sixty = heard_with("5500.0", &(ht("above") + &vht("1 (80 MHz)", 106, 114)));
        assert_eq!(block(&one_sixty), Some((160, 5570)), "160 MHz the new way: the second centre is the whole block's");
        let old_way = heard_with("5180.0", &vht("2 (160 MHz)", 50, 0));
        assert_eq!(block(&old_way), Some((160, 5250)));
        let split = heard_with("5745.0", &vht("3 (80+80 MHz)", 155, 42));
        assert_eq!(block(&split), Some((80, 5775)), "80+80 counts as the 80 MHz block that holds its main channel");
        let forty = heard_with("5200.0", &(ht("below") + &vht("0 (20 or 40 MHz)", 0, 0)));
        assert_eq!(block(&forty), Some((40, 5190)), "VHT width 0 leaves it to HT: 36 and 40");
        let two_four = heard_with("2412.0", &ht("above"));
        assert_eq!(two_four.span_mhz(), Some((2402, 2442)), "channel 1 with its pair 5 above");
        let plain = heard_with("2437.0", &ht("no secondary"));
        assert_eq!(plain.block, None);
        assert_eq!(heard_with("2437.0", &vht("1 (80 MHz)", 42, 0)).block, None, "a VHT element on 2.4 GHz is not a 5 GHz block");
    }

    #[test]
    fn channel_numbers_become_frequencies_on_each_band() {
        assert_eq!(channel_frequency(1, 2412), Some(2412));
        assert_eq!(channel_frequency(14, 2412), Some(2484));
        assert_eq!(channel_frequency(42, 5180), Some(5210));
        assert_eq!(channel_frequency(165, 5180), Some(5825));
        assert_eq!(channel_frequency(1, 5955), Some(5955), "6 GHz channel 1, not 2.4 GHz channel 1");
        assert_eq!(channel_frequency(2, 5955), Some(5935));
        assert_eq!(channel_frequency(36, 2412), None);
    }

    #[test]
    fn the_board_counted_how_busy_each_of_99_channels_was() {
        let loads = parse_channel_load(&fixture("iw-wlp3s0-survey-dump.txt"));
        assert_eq!(loads.len(), 99, "2.4, 5 and 6 GHz, as the board printed them");
        let in_use: Vec<&ChannelLoad> = loads.iter().filter(|l| l.in_use).collect();
        let expected = ChannelLoad {
            frequency_mhz: 5745,
            in_use: true,
            noise_dbm: Some(-111),
            active_ms: Some(150),
            busy_ms: Some(4),
            receive_ms: None,
            transmit_ms: None,
        };
        assert_eq!(in_use, [&expected], "channel 149, as iw dev says");
        assert_eq!(expected.busy_per_mille(), Some(26), "4 of 150 ms: 2.6 %");
        let eleven = loads.iter().find(|l| l.frequency_mhz == 2462).and_then(ChannelLoad::busy_per_mille);
        assert_eq!(eleven, Some(320), "2.4 GHz channel 11: 16 of 50 ms");
        assert!(loads.iter().all(|l| l.noise_dbm.is_some_and(|n| (-112..=-108).contains(&n))), "a quiet floor everywhere");
    }

    #[test]
    fn a_count_that_does_not_add_up_is_not_used() {
        let loads = parse_channel_load(&fixture("iw-a9000-survey-dump.txt"));
        assert_eq!(loads.len(), 98);
        assert!(loads.iter().all(|l| l.noise_dbm.is_none() && !l.in_use), "the USB radio reports no noise and no channel in use");
        let odd = loads.iter().find(|l| l.frequency_mhz == 5955).copied().unwrap_or_default();
        assert_eq!((odd.active_ms, odd.busy_ms, odd.transmit_ms), (Some(40_133_252), Some(1_619_198_288), Some(2012)));
        assert_eq!(odd.busy_per_mille(), None, "busy for longer than it listened");
        assert!(loads.iter().all(|l| l.busy_per_mille().is_none()), "it listened nowhere else (0 ms)");
        let ours = ChannelLoad { active_ms: Some(1000), busy_ms: Some(600), transmit_ms: Some(400), ..ChannelLoad::default() };
        assert_eq!(ours.busy_per_mille(), Some(200), "its own sending is not someone else's load");
        assert_eq!(channel_load_now("wlp3s0").shown(), "iw dev wlp3s0 survey dump");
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

    #[test]
    fn the_boards_radios_say_how_many_antennas_they_have_and_use() {
        let radios = parse_radio_hardware(&fixture("iw-phy.txt"));
        let names: Vec<&str> = radios.iter().map(|r| r.phy.as_str()).collect();
        assert_eq!(names, ["phy1", "phy0"], "as the board printed them");
        let two = AntennaMasks { transmit: 0x3, receive: 0x3 };
        assert_eq!(radios[0].available_antennas, Some(two), "the USB radio: two antennas");
        assert_eq!(radios[0].configured_antennas, Some(two));
        let one = AntennaMasks { transmit: 0x1, receive: 0x1 };
        assert_eq!(radios[1].available_antennas, Some(one), "the access point's radio: one antenna");
        assert_eq!(one.count(), 1);
        assert_eq!(two.count(), 2);
    }

    #[test]
    fn the_most_interfaces_at_once_is_the_largest_total_of_any_combination() {
        let radios = parse_radio_hardware(&fixture("iw-phy.txt"));
        assert_eq!(radios[0].most_interfaces, Some(2), "the USB radio: total <= 2");
        assert_eq!(radios[1].most_interfaces, Some(16), "total <= 16 and total <= 3: the larger");
    }

    #[test]
    fn each_band_lists_the_widths_an_access_point_may_use() {
        let text = fixture("iw-phy.txt");
        let hardware = parse_radio_hardware(&text);
        let rules = parse_radios(&text);
        let access_point = (&rules[1], &hardware[1]);
        assert_eq!(access_point.0.bands.len(), access_point.1.access_point_he_widths.len(), "one entry per band");
        let five = access_point.0.abilities(true).map(BandAbilities::widths_mhz);
        assert_eq!(five, Some(vec![20, 40, 80, 160]), "VHT with the 160 MHz bit");
        let two = access_point.0.abilities(false).map(BandAbilities::widths_mhz);
        assert_eq!(two, Some(vec![20, 40]), "HT40 and no VHT on 2.4 GHz");
        assert_eq!(access_point.1.access_point_he_widths, [vec![40], vec![40, 80, 160], vec![40, 80, 160]]);
    }

    #[test]
    fn a_driver_that_names_no_antennas_leaves_them_unknown() {
        // Synthetic, in iw's own layout: a radio with no antenna lines (the
        // brcmfmac driver has no antenna operations).
        let text = "Wiphy phy0\n\tSupported interface modes:\n\t\t * managed\n\t\t * AP\n\tvalid interface combinations:\n\t\t * #{ managed } <= 1, #{ AP } <= 1,\n\t\t   total <= 2, #channels <= 1\n";
        let radios = parse_radio_hardware(text);
        assert_eq!(radios.len(), 1);
        assert_eq!((radios[0].available_antennas, radios[0].configured_antennas), (None, None));
        assert_eq!(radios[0].most_interfaces, Some(2));
        let plain = BandAbilities { ht: Some(0x1020), ..BandAbilities::default() };
        assert_eq!(plain.widths_mhz(), [20], "no 40 MHz bit: 20 MHz only");
    }
}
