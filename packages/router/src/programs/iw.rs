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
//! The iw authors say this output is not meant for scripts and may change;
//! these readers therefore take only a few well-known lines, ignore the rest,
//! and are tested against the board's recordings (`iw phy` recorded on the
//! board on 2026-12-01: phy0 is the access point's radio, which can listen
//! for radar; phy1 the uplink's USB radio, which cannot).

use wick_core::{Allow, Look};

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
        }
    }
    radios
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
}

impl RadioRules {
    /// The rule for a channel number on one band (`five_ghz`: 5 GHz, else
    /// 2.4 GHz), if the radio lists it.
    pub fn channel(&self, number: u32, five_ghz: bool) -> Option<&ChannelRule> {
        let band = |mhz: u32| if five_ghz { (BAND_5_LOWEST_MHZ..BAND_6_LOWEST_MHZ).contains(&mhz) } else { mhz < BAND_5_LOWEST_MHZ };
        self.channels.iter().find(|c| c.number == number && band(c.frequency_mhz))
    }
}

/// 5 GHz channels start at 5150 MHz; below is 2.4 GHz (and 900 MHz).
const BAND_5_LOWEST_MHZ: u32 = 5000;
/// 6 GHz channels start at 5925 MHz (their numbers start again at 1).
const BAND_6_LOWEST_MHZ: u32 = 5925;

/// Read `iw phy`: per radio, its channels with their flags, and the widths
/// at which it can listen for radar. Lines it does not know are skipped.
pub fn parse_radios(text: &str) -> Vec<RadioRules> {
    let mut radios: Vec<RadioRules> = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix("Wiphy ") {
            radios.push(RadioRules { phy: name.trim().to_string(), ..RadioRules::default() });
            continue;
        }
        let Some(radio) = radios.last_mut() else { continue };
        if let Some(channel) = line.strip_prefix("* ").and_then(read_channel_rule) {
            radio.channels.push(channel);
        }
        if let Some((_, widths)) = line.split_once("radar detect widths:") {
            radio.radar_widths_mhz.extend(read_widths(widths));
        }
    }
    radios
}

/// `5260.0 MHz [52] (22.0 dBm) (no IR, radar detection)`; older iw writes
/// `5260 MHz`.
fn read_channel_rule(line: &str) -> Option<ChannelRule> {
    let (frequency, rest) = line.split_once(" MHz [")?;
    let frequency_mhz = frequency.split('.').next()?.trim().parse().ok()?;
    let (number, flags) = rest.split_once(']')?;
    let has = |flag: &str| flags.contains(flag);
    Some(ChannelRule {
        number: number.trim().parse().ok()?,
        frequency_mhz,
        disabled: has("(disabled)"),
        no_ir: has("no IR") || has("passive scan"),
        radar: has("radar detection"),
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
    }

    #[test]
    fn a_radio_lists_its_channels_their_limits_and_its_radar_widths() {
        let radios = parse_radios(&fixture("iw-phy.txt"));
        let names: Vec<&str> = radios.iter().map(|r| r.phy.as_str()).collect();
        assert_eq!(names, ["phy1", "phy0"], "as the board printed them");
        let access_point = &radios[1];
        let rule = |n: u32| access_point.channel(n, true).copied();
        assert_eq!(rule(36), Some(ChannelRule { number: 36, frequency_mhz: 5180, ..ChannelRule::default() }));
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
        assert_eq!(radios[0].channels, [ChannelRule { number: 52, frequency_mhz: 5260, disabled: false, no_ir: true, radar: true }]);
    }

    #[test]
    fn lines_it_does_not_know_are_skipped() {
        assert_eq!(parse_stations("garbage\n\tsignal: -50 dBm\n"), []);
        assert_eq!(parse_devices("phy#0\n\tsomething new\n"), []);
    }
}
