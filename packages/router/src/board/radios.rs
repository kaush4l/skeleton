//! The Wi-Fi radios: what each can do, and with how many antennas.
//!
//! In plain words: each Wi-Fi radio is a chip with antennas. For each one
//! this file says which bands it can use (2.4, 5, 6 GHz) and on how many
//! channels, how wide it may send on each band (wider is faster, but
//! crowds more of the air), how many antennas its driver says it has and
//! uses, whether it can be an access point (the thing phones join) and how
//! many at once, which network each of its interfaces is now, and which
//! driver and bus it hangs on. Whether a cable is screwed onto an antenna
//! socket is something no radio can tell; the board's profile says what is
//! built in.
//!
//! Expert terms: nl80211 wiphy capabilities as `iw phy` prints them
//! (`programs/iw.rs`: per-band channels and HT/VHT/HE channel widths,
//! antenna masks, supported interface modes, valid interface combinations);
//! `iw dev` for each wiphy's interfaces; the radio's parent device in sysfs
//! (`/sys/class/ieee80211/<phy>/device/uevent`: `DRIVER`, and the bus id
//! `PCI_ID`, `SDIO_ID` or a USB `PRODUCT`).

use wick_core::{Allow, Answers, Look};

use super::kernel_files::{one_name, uevent_value, why_not};
use crate::programs::iw;

/// The device each radio hangs on: its driver and bus.
pub const READ_RADIO_DEVICE: Allow = Allow::File { path: "/sys/class/ieee80211/*/device/uevent" };

/// The radio's device file, by radio name.
fn device_file(phy: &str) -> Look {
    Look::file(&format!("/sys/class/ieee80211/{phy}/device/uevent"))
}

/// A Wi-Fi band.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Band {
    /// 2.4 GHz: reaches far, few channels, crowded.
    TwoPointFour,
    /// 5 GHz: faster, more channels, shorter reach.
    Five,
    /// 6 GHz: the newest, for Wi-Fi 6E and 7.
    Six,
}

impl Band {
    /// The band a channel frequency is on, if it is a Wi-Fi band.
    pub fn of(frequency_mhz: u32) -> Option<Band> {
        match frequency_mhz {
            2400..=2500 => Some(Band::TwoPointFour),
            5000..5925 => Some(Band::Five),
            5925..=7125 => Some(Band::Six),
            _ => None,
        }
    }

    /// The band in words: "2.4 GHz".
    pub fn words(&self) -> &'static str {
        match self {
            Band::TwoPointFour => "2.4 GHz",
            Band::Five => "5 GHz",
            Band::Six => "6 GHz",
        }
    }
}

/// What a radio can do on one band.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BandFacts {
    /// The band.
    pub band: Band,
    /// Channels it may use here (listed and not disabled).
    pub channels: usize,
    /// Of those, channels shared with radar, where an access point must
    /// listen first (DFS).
    pub radar_channels: usize,
    /// The widths it may send at, in MHz, smallest first.
    pub widths_mhz: Vec<u32>,
}

/// One Wi-Fi radio.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Radio {
    /// `phy0`.
    pub phy: String,
    /// Its interfaces now, each with what it is (`wlp3s0`, "AP").
    pub interfaces: Vec<(String, String)>,
    /// The driver, from its device file (`mt7915e`, `brcmfmac`).
    pub driver: Option<String>,
    /// The bus and chip id, from its device file (`PCI 14C3:7915`).
    pub bus: Option<String>,
    /// What it can do on each band.
    pub bands: Vec<BandFacts>,
    /// It can be an access point (`AP` in its interface modes).
    pub can_serve: bool,
    /// The most access points it can run at once.
    pub most_access_points: Option<u32>,
    /// The most interfaces of any kind it can run at once.
    pub most_interfaces: Option<u32>,
    /// Antennas its driver says it has; `None` when the driver does not
    /// say.
    pub antennas: Option<u32>,
    /// Antennas it uses now.
    pub antennas_in_use: Option<u32>,
}

/// Each radio's device file, once `iw phy` named the radios.
pub fn follow_ups(answers: &Answers) -> Vec<Look> {
    let rules = answers.text(&iw::radios()).map(iw::parse_radios).unwrap_or_default();
    rules.iter().filter(|radio| one_name(&radio.phy)).map(|radio| device_file(&radio.phy)).collect()
}

/// The radios, from `iw phy`, `iw dev` and each radio's device file.
///
/// # Errors
///
/// Why `iw phy` could not be read (it is not installed, say): then nothing
/// about the radios is known. No radio at all is `Ok` and empty.
pub fn read(answers: &Answers) -> Result<Vec<Radio>, String> {
    let Some(text) = answers.text(&iw::radios()) else { return Err(why_not(answers, &iw::radios())) };
    let hardware = iw::parse_radio_hardware(text);
    let interfaces = answers.text(&iw::devices()).map(iw::parse_devices).unwrap_or_default();
    let mut rules = iw::parse_radios(text);
    rules.sort_by(|a, b| a.phy.cmp(&b.phy));
    let radios = rules
        .iter()
        .map(|rules| {
            let own = hardware.iter().find(|h| h.phy == rules.phy).cloned().unwrap_or_default();
            let device = answers.text(&device_file(&rules.phy)).unwrap_or_default();
            Radio {
                phy: rules.phy.clone(),
                interfaces: interfaces.iter().filter(|i| i.phy == rules.phy).map(|i| (i.interface.clone(), i.kind.clone())).collect(),
                driver: uevent_value(device, "DRIVER"),
                bus: bus(device),
                bands: bands(rules, &own),
                can_serve: rules.modes.iter().any(|mode| mode == "AP"),
                most_access_points: rules.most_access_points,
                most_interfaces: own.most_interfaces,
                antennas: own.available_antennas.map(|masks| masks.count()),
                antennas_in_use: own.configured_antennas.map(|masks| masks.count()),
            }
        })
        .collect();
    Ok(radios)
}

/// Each band's channels and widths: HT and VHT widths from the band's
/// abilities, joined with the HE widths an access point may use.
fn bands(rules: &iw::RadioRules, hardware: &iw::RadioHardware) -> Vec<BandFacts> {
    let mut facts: Vec<BandFacts> = Vec::new();
    for (n, abilities) in rules.bands.iter().enumerate() {
        let Some(band) = Band::of(abilities.lowest_mhz) else { continue };
        let on_band = |mhz: u32| (abilities.lowest_mhz..=abilities.highest_mhz).contains(&mhz);
        let usable: Vec<&iw::ChannelRule> = rules.channels.iter().filter(|c| on_band(c.frequency_mhz) && !c.disabled).collect();
        // 6 GHz lists no HT or VHT (so 20 MHz here): only HE says more.
        let mut widths = abilities.widths_mhz();
        widths.extend(hardware.access_point_he_widths.get(n).into_iter().flatten());
        widths.sort_unstable();
        widths.dedup();
        facts.push(BandFacts {
            band,
            channels: usable.len(),
            radar_channels: usable.iter().filter(|c| c.radar).count(),
            widths_mhz: widths,
        });
    }
    facts
}

/// The bus and chip id from a device's `uevent`: `PCI 14C3:7915`, `SDIO
/// 02D0:4345`, `USB e8d/7961/100`, or the device tree name of a radio
/// built into the chip.
fn bus(uevent: &str) -> Option<String> {
    let value = |key: &str| uevent_value(uevent, key);
    value("PCI_ID")
        .map(|id| format!("PCI {id}"))
        .or_else(|| value("SDIO_ID").map(|id| format!("SDIO {id}")))
        .or_else(|| value("PRODUCT").map(|id| format!("USB {id}")))
        .or_else(|| value("OF_COMPATIBLE_0").map(|name| format!("on the chip ({name})")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;
    use wick_core::Answer;

    fn board_answers() -> Answers {
        let mut answers = Answers::new();
        answers.insert(iw::radios(), Answer::Text(fixture("iw-phy.txt")));
        answers.insert(iw::devices(), Answer::Text(fixture("iw-dev.txt")));
        answers
    }

    fn radios(answers: &Answers) -> Vec<Radio> {
        match read(answers) {
            Ok(radios) => radios,
            Err(why) => panic!("{why}"),
        }
    }

    #[test]
    fn the_access_points_radio_can_serve_sixteen_networks_on_three_bands() {
        let radios = radios(&board_answers());
        let Some(ap) = radios.iter().find(|r| r.phy == "phy0") else { panic!("no phy0") };
        assert!(ap.can_serve);
        assert_eq!(ap.interfaces, [("wlp3s0".to_string(), "AP".to_string())]);
        assert_eq!((ap.most_access_points, ap.most_interfaces), (Some(16), Some(16)));
        assert_eq!((ap.antennas, ap.antennas_in_use), (Some(1), Some(1)));
        let bands: Vec<(Band, Vec<u32>)> = ap.bands.iter().map(|b| (b.band, b.widths_mhz.clone())).collect();
        assert_eq!(bands, [(Band::TwoPointFour, vec![20, 40]), (Band::Five, vec![20, 40, 80, 160]), (Band::Six, vec![20, 40, 80, 160])]);
        let five = ap.bands.iter().find(|b| b.band == Band::Five).map(|b| (b.channels > 20, b.radar_channels > 0));
        assert_eq!(five, Some((true, true)), "many 5 GHz channels, some shared with radar");
        assert_eq!(ap.driver, None, "its device file was not recorded");
    }

    #[test]
    fn the_usb_radio_has_two_antennas_and_runs_the_uplink() {
        let radios = radios(&board_answers());
        let Some(usb) = radios.iter().find(|r| r.phy == "phy1") else { panic!("no phy1") };
        assert_eq!((usb.antennas, usb.antennas_in_use), (Some(2), Some(2)));
        assert_eq!(usb.interfaces, [("wlx020000000a90".to_string(), "managed".to_string())]);
        assert_eq!(usb.most_access_points, Some(1));
    }

    #[test]
    fn the_driver_and_bus_come_from_the_radios_device_file() {
        let mut answers = board_answers();
        // Written from documentation, not recorded: a Raspberry Pi's radio
        // on the SDIO bus (the kernel's sdio uevent keys, drivers/mmc/core/
        // sdio_bus.c; brcmfmac's vendor and device, 02D0:4345).
        answers.insert(device_file("phy0"), Answer::Text("DRIVER=brcmfmac\nSDIO_CLASS=00\nSDIO_ID=02D0:4345\n".into()));
        let radios = radios(&answers);
        let ap = radios.iter().find(|r| r.phy == "phy0");
        assert_eq!(ap.and_then(|r| r.driver.clone()), Some("brcmfmac".into()));
        assert_eq!(ap.and_then(|r| r.bus.clone()), Some("SDIO 02D0:4345".into()));
        assert_eq!(bus("DRIVER=mt7915e\nPCI_ID=14C3:7915\n").as_deref(), Some("PCI 14C3:7915"));
        assert_eq!(bus("DEVTYPE=usb_interface\nPRODUCT=e8d/7961/100\n").as_deref(), Some("USB e8d/7961/100"));
    }

    #[test]
    fn without_iw_nothing_about_the_radios_is_known_and_it_says_why() {
        let mut answers = Answers::new();
        answers.insert(iw::radios(), Answer::Failed("iw: command not found".into()));
        assert_eq!(read(&answers), Err("`iw phy` could not be read: iw: command not found".to_string()));
        answers.insert(iw::radios(), Answer::Text(String::new()));
        assert_eq!(read(&answers), Ok(Vec::new()), "a machine with no radio");
    }

    #[test]
    fn each_named_radio_gets_its_device_file_asked() {
        let asked = follow_ups(&board_answers());
        assert_eq!(asked, [device_file("phy1"), device_file("phy0")]);
    }
}
