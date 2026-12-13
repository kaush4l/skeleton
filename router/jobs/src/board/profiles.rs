//! Known boards: the facts no chip can report.
//!
//! In plain words: the Wi-Fi chip can say which channels it may use, but
//! not whether its antenna is printed on the board or plugged into a
//! socket; a network chip can say how fast it talks now, but not that the
//! board joins it over a slow USB 2.0 line. People who made the board wrote
//! those facts in its datasheet. This file keeps them, one entry per board,
//! found by the short name the board gives itself (its device tree's
//! `compatible`, see `identity.rs`). A board that is not here is shown with
//! only what it reports.
//!
//! **Adding a board** is one entry in [`PROFILES`]: its exact `compatible`
//! name (from the kernel's device tree source for it), its name, its Wi-Fi
//! chip and antenna, its cable port, and the documents each fact came from.
//! A test checks every entry has a source and a name no other entry uses.
//! The table is Rust, not a JSON file, on purpose: the compiler checks every
//! field, nothing is parsed at run time, so a mistake cannot appear on the
//! router, and the router needs no extra file to find.
//!
//! Expert terms: device tree board compatibles (Linux
//! Documentation/devicetree/bindings/arm/bcm/bcm2835.yaml; raspberrypi/linux
//! branch rpi-6.12.y, `arch/arm64/boot/dts/broadcom/`). Every fact below
//! names its source; `docs/boards/raspberry-pi.md` has them with sections.

/// One known board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    /// The board's exact device tree name: `raspberrypi,4-model-b`.
    pub compatible: &'static str,
    /// Its name in words: "Raspberry Pi 4 Model B".
    pub name: &'static str,
    /// Its built-in Wi-Fi, if it has one.
    pub wifi: Option<WifiProfile>,
    /// Its built-in cable port, if it has one.
    pub ethernet: Option<EthernetProfile>,
    /// Where these facts come from: document and section.
    pub sources: &'static [&'static str],
}

/// A board's built-in Wi-Fi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WifiProfile {
    /// The chip, when the maker names it.
    pub chip: Option<&'static str>,
    /// Its bands and standard, in words.
    pub bands: &'static str,
    /// Its antenna.
    pub antenna: Antenna,
}

/// A board's Wi-Fi antenna.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Antenna {
    /// One antenna the owner cannot change, in words: "an antenna on the
    /// board".
    Fixed(&'static str),
    /// An antenna on the board and a socket for one outside, chosen in
    /// `config.txt` (`dtparam=ant1` inside, `ant2` outside, `noant`
    /// neither); `filters` are the `config.txt` sections that apply to
    /// this board (see `config_txt.rs`).
    Chosen {
        /// The section names (`cm4`, `pi4`) whose lines apply to it.
        filters: &'static [&'static str],
    },
}

/// A board's built-in cable port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EthernetProfile {
    /// The fastest the port can talk, in Mbit/s.
    pub link_mbit: u32,
    /// The most it can carry, in Mbit/s, when the board's own wiring
    /// limits it below the link speed.
    pub most_mbit: Option<u32>,
    /// How it is built, in words.
    pub how: &'static str,
}

/// The Raspberry Pi product briefs and datasheets these facts come from.
const PI5_NEWS: &str = "raspberrypi.com/news/introducing-raspberry-pi-5 (\"New platform, new chipset\", \"RP1\")";
const PI4_NEWS: &str = "raspberrypi.com/news/raspberry-pi-4-on-sale-now-from-35 (\"Ethernet and USB\")";
const PI_WIFI_SAME_CHIP: &str =
    "github.com/raspberrypi/linux/issues/3010 (Raspberry Pi engineers, 2023-10-31: Pi 4 and Pi 5 have the same chip)";
const PI400_BRIEF: &str = "Raspberry Pi 400 product brief, p. 3 (\"Specification\")";
const CM4_BRIEF: &str = "Compute Module 4 product brief, p. 2 (\"Specification\")";
const CM_ANTENNA: &str = "raspberrypi.com/documentation/computers/compute-module.html (\"Antenna (CM4 and CM5)\")";
const CM5_DATASHEET: &str = "Compute Module 5 datasheet, sections 2.1 (\"Wireless\") and 2.2 (\"Ethernet\")";
const PI3BPLUS_BRIEF: &str = "Raspberry Pi 3 Model B+ product brief, p. 3 (\"Specification\")";
const PI3BPLUS_NEWS: &str = "raspberrypi.com/news/raspberry-pi-3-model-bplus-sale-now-35 (\"New features, new chips\", and its comments)";
const ZERO2W_NEWS: &str = "raspberrypi.com/news/new-raspberry-pi-zero-2-w-2 (comments: Raspberry Pi staff on the antenna)";
const ZERO2W_BRIEF: &str = "Raspberry Pi Zero 2 W product brief, p. 3; PCN 38 (the chip change, 1 Nov 2025)";

/// A built-in antenna the documents read for this table do not describe
/// (its kind, a socket for another): said plainly instead of guessed.
const BUILT_IN_UNDESCRIBED: &str = "built in; the maker's documents read for wick do not describe it";

/// Every known board. Add one here (see the file header).
pub const PROFILES: &[Profile] = &[
    Profile {
        compatible: "raspberrypi,5-model-b",
        name: "Raspberry Pi 5",
        wifi: Some(WifiProfile {
            chip: Some("Infineon CYW43455"),
            bands: "2.4 and 5 GHz, 802.11ac (Wi-Fi 5), one stream",
            antenna: Antenna::Fixed(BUILT_IN_UNDESCRIBED),
        }),
        ethernet: Some(EthernetProfile { link_mbit: 1000, most_mbit: None, how: "RP1's Gigabit controller and a Broadcom BCM54213 PHY" }),
        sources: &[PI5_NEWS, "Raspberry Pi 5 product brief, p. 2"],
    },
    Profile {
        compatible: "raspberrypi,4-model-b",
        name: "Raspberry Pi 4 Model B",
        wifi: Some(WifiProfile {
            chip: Some("Infineon CYW43455"),
            bands: "2.4 and 5 GHz, 802.11ac (Wi-Fi 5), one stream",
            antenna: Antenna::Fixed(BUILT_IN_UNDESCRIBED),
        }),
        ethernet: Some(EthernetProfile {
            link_mbit: 1000,
            most_mbit: None,
            how: "the BCM2711's own Gigabit controller and an external Broadcom PHY over RGMII",
        }),
        sources: &[PI_WIFI_SAME_CHIP, PI4_NEWS],
    },
    Profile {
        compatible: "raspberrypi,400",
        name: "Raspberry Pi 400",
        wifi: Some(WifiProfile { chip: None, bands: "2.4 and 5 GHz, 802.11ac (Wi-Fi 5)", antenna: Antenna::Fixed(BUILT_IN_UNDESCRIBED) }),
        ethernet: Some(EthernetProfile { link_mbit: 1000, most_mbit: None, how: "the BCM2711's own Gigabit controller" }),
        sources: &[PI400_BRIEF],
    },
    Profile {
        compatible: "raspberrypi,4-compute-module",
        name: "Raspberry Pi Compute Module 4",
        wifi: Some(WifiProfile {
            chip: None,
            bands: "2.4 and 5 GHz, 802.11ac (Wi-Fi 5)",
            antenna: Antenna::Chosen { filters: &["pi4", "cm4", "board-type=0x14"] },
        }),
        ethernet: Some(EthernetProfile { link_mbit: 1000, most_mbit: None, how: "a Gigabit PHY on the module (IEEE 1588)" }),
        sources: &[CM4_BRIEF, CM_ANTENNA],
    },
    Profile {
        compatible: "raspberrypi,5-compute-module",
        name: "Raspberry Pi Compute Module 5",
        wifi: Some(WifiProfile {
            chip: Some("Cypress CYW43455"),
            bands: "2.4 and 5 GHz, 802.11ac (Wi-Fi 5)",
            antenna: Antenna::Chosen { filters: &["pi5", "cm5"] },
        }),
        ethernet: Some(EthernetProfile { link_mbit: 1000, most_mbit: None, how: "a Broadcom BCM54210PE PHY on the module" }),
        sources: &[CM5_DATASHEET, CM_ANTENNA],
    },
    Profile {
        compatible: "raspberrypi,3-model-b-plus",
        name: "Raspberry Pi 3 Model B+",
        wifi: Some(WifiProfile {
            chip: Some("Cypress CYW43455"),
            bands: "2.4 and 5 GHz, 802.11ac (Wi-Fi 5)",
            antenna: Antenna::Fixed("a Proant antenna printed on the board; an outside antenna is not supported"),
        }),
        ethernet: Some(EthernetProfile {
            link_mbit: 1000,
            most_mbit: Some(300),
            how: "Gigabit Ethernet over USB 2.0 (a LAN7515), so at most about 300 Mbit/s",
        }),
        sources: &[PI3BPLUS_BRIEF, PI3BPLUS_NEWS],
    },
    Profile {
        compatible: "raspberrypi,model-zero-2-w",
        name: "Raspberry Pi Zero 2 W",
        wifi: Some(WifiProfile {
            chip: Some("SYN43436S, or SYN43436P on boards made from November 2025"),
            bands: "2.4 GHz only, 802.11b/g/n (Wi-Fi 4)",
            antenna: Antenna::Fixed("an antenna on the board, with no socket (u.FL) for another"),
        }),
        ethernet: None,
        sources: &[ZERO2W_BRIEF, ZERO2W_NEWS],
    },
];

/// The known board with one of these device tree names, if any.
pub fn matching(compatible: &[String]) -> Option<&'static Profile> {
    PROFILES.iter().find(|profile| compatible.iter().any(|name| name == profile.compatible))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_known_board_has_its_own_name_and_a_source() {
        for (n, profile) in PROFILES.iter().enumerate() {
            assert!(!profile.sources.is_empty(), "{} needs a source", profile.name);
            assert!(PROFILES[n + 1..].iter().all(|other| other.compatible != profile.compatible), "{} twice", profile.compatible);
            assert!(profile.compatible.contains(','), "{}: a device tree name is maker,board", profile.compatible);
        }
    }

    #[test]
    fn a_board_is_found_by_any_of_its_short_names_and_a_chip_alone_finds_none() {
        let pi4 = ["raspberrypi,4-model-b".to_string(), "brcm,bcm2711".to_string()];
        assert_eq!(matching(&pi4).map(|p| p.name), Some("Raspberry Pi 4 Model B"));
        assert_eq!(matching(&["brcm,bcm2711".to_string()]), None, "the chip is shared by several boards");
        assert_eq!(matching(&[]), None);
    }

    #[test]
    fn only_the_compute_modules_choose_their_antenna() {
        let choosing: Vec<&str> =
            PROFILES.iter().filter(|p| matches!(p.wifi.map(|w| w.antenna), Some(Antenna::Chosen { .. }))).map(|p| p.compatible).collect();
        assert_eq!(choosing, ["raspberrypi,4-compute-module", "raspberrypi,5-compute-module"]);
    }
}
