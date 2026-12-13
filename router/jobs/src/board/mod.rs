//! The board: what machine wick runs on, and the parts it was built with.
//!
//! In plain words: a router is a small computer. Before it can promise
//! anything ("two Wi-Fi networks", "160 MHz wide", "a gigabit port"), it has
//! to know what it is made of. This module finds out, once, for every page
//! and plan: the machine's name, each Wi-Fi radio (its bands, how wide it
//! may send, its antennas, whether it can be an access point and how many
//! at once), each cable port (is a cable in, how fast it talks), the little
//! lights (LEDs) and the heat sensors. Some facts no chip can report, such
//! as "this board has one antenna printed on it": those come from a short
//! table of known boards ([`profiles`]), matched by the name the board gives
//! itself. Where something cannot be read, the board says so and why; it
//! never makes a fact up.
//!
//! It is not a job: any job may use it, the way jobs use `net.rs` or
//! `address_plan.rs`, without reading another job's settings (A23) or
//! importing another job (A33).
//!
//! How to use it, in three items: a way puts [`READS`] in its declaration;
//! its `looks` returns [`looks`] of what it has seen so far, and its `see`
//! keeps [`see`] of the answers. [`read`] does the same rounds through a
//! [`Machine`] in one call. Everything else is parsing, behind these.
//!
//! Expert terms: hardware inventory. Identity from the flattened device
//! tree (`/proc/device-tree/model`, `compatible`) or the SMBIOS/DMI table
//! (`/sys/class/dmi/id/`); radio capabilities from nl80211 as `iw phy` prints
//! them (bands, HT/VHT/HE channel widths, antenna masks, interface
//! combinations); network devices from `ip -j link` and sysfs
//! (`/sys/class/net/<if>/{uevent,device/uevent,speed}`,
//! Documentation/ABI/testing/sysfs-class-net); LEDs from the LED class
//! (`/sys/class/leds/`, Documentation/leds/leds-class.rst); temperatures
//! from the thermal zones (`/sys/class/thermal/thermal_zone*/{type,temp}`,
//! millidegrees Celsius, Documentation/ABI/testing/sysfs-class-thermal).
//!
//! What is read: only files and the read-only programs `iw phy`, `iw
//! dev`, `ip -j link`, `ls` and `ethtool <port>`, as [`READS`] lists them. What it changes:
//! nothing. A Compute Module's antenna choice is read from `config.txt`,
//! never written.

pub mod config_txt;
pub mod identity;
pub mod kernel_files;
pub mod ports;
pub mod profiles;
pub mod radios;
pub mod sensors;

#[cfg(test)]
mod pi_tests;

use wick_core::{Allow, Answer, Answers, Look, WayAbout, LOOK_ROUNDS};

use crate::machine::Machine;
use crate::programs::{ip, iw};

pub use config_txt::{AntennaChoice, Chosen};
pub use identity::Identity;
pub use ports::{Port, PortSource};
pub use profiles::{Antenna, EthernetProfile, Profile, WifiProfile};
pub use radios::{Band, BandFacts, Radio};
pub use sensors::{Led, Sensor};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// Everything a way must declare to read the board: put these in its
/// `reads`. Files only, and three read-only programs.
pub const READS: &[Allow] = &[
    identity::READ_MODEL,
    identity::READ_COMPATIBLE,
    identity::READ_MAKER,
    identity::READ_PRODUCT,
    identity::READ_MAINBOARD,
    iw::READ_RADIOS,
    iw::READ_DEVICES,
    ip::READ_LINKS,
    radios::READ_RADIO_DEVICE,
    ports::READ_NET_UEVENT,
    ports::READ_NET_DEVICE,
    ports::READ_NET_SPEED,
    ports::READ_LINK_MODES,
    sensors::READ_LED_LIST,
    sensors::READ_LED_BRIGHTNESS,
    sensors::READ_LED_TRIGGER,
    sensors::READ_THERMAL_LIST,
    sensors::READ_THERMAL_TYPE,
    sensors::READ_THERMAL_TEMP,
    config_txt::READ_BOOT_CONFIG,
    config_txt::READ_OLD_BOOT_CONFIG,
];

/// What wick knows about the machine it runs on. Each part that could not
/// be read is `Err` with the reason, never an empty list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    /// What the machine calls itself.
    pub identity: Identity,
    /// The known board it is, by its device tree's `compatible` names: the
    /// facts no chip reports (the antenna, the port's top speed).
    pub profile: Option<&'static Profile>,
    /// For a board whose antenna is chosen in `config.txt` (a Compute
    /// Module), what the file chooses.
    pub antenna_choice: Option<AntennaChoice>,
    /// The Wi-Fi radios.
    pub radios: Result<Vec<Radio>, String>,
    /// The cable (Ethernet) ports.
    pub ports: Result<Vec<Port>, String>,
    /// The little lights.
    pub leds: Result<Vec<Led>, String>,
    /// The heat sensors.
    pub sensors: Result<Vec<Sensor>, String>,
    /// The questions the first round's answers lead to (each port's
    /// files, each light's, each sensor's), asked in the next round.
    follow_ups: Vec<Look>,
}

/// The reason given for a part before anything was read.
const NOT_READ_YET: &str = "not read yet";

impl Default for Board {
    fn default() -> Board {
        Board {
            identity: Identity::Unknown(NOT_READ_YET.into()),
            profile: None,
            antenna_choice: None,
            radios: Err(NOT_READ_YET.into()),
            ports: Err(NOT_READ_YET.into()),
            leds: Err(NOT_READ_YET.into()),
            sensors: Err(NOT_READ_YET.into()),
            follow_ups: Vec::new(),
        }
    }
}

/// The questions to ask now, given what was seen so far: the first round's
/// always, then whatever those answers led to.
pub fn looks(so_far: &Board) -> Vec<Look> {
    let mut looks = identity::looks();
    looks.extend([iw::radios(), iw::devices(), ip::links()]);
    looks.extend(sensors::looks());
    looks.extend(config_txt::looks());
    looks.extend(so_far.follow_ups.iter().cloned());
    looks
}

/// What the answers so far say about the board.
pub fn see(answers: &Answers) -> Board {
    let identity = identity::read(answers);
    let profile = profiles::matching(identity.compatible());
    let antenna_choice = profile.and_then(|p| config_txt::choice(p, answers));
    let mut follow_ups = radios::follow_ups(answers);
    follow_ups.extend(ports::follow_ups(answers));
    follow_ups.extend(sensors::follow_ups(answers));
    Board {
        identity,
        profile,
        antenna_choice,
        radios: radios::read(answers),
        ports: ports::read(answers),
        leds: sensors::read_leds(answers),
        sensors: sensors::read_sensors(answers),
        follow_ups,
    }
}

/// Read the board through a machine, in the same rounds a way's looks
/// take, for the way `asking`, which must declare [`READS`] (the machine
/// refuses anything else, and the refusal becomes that part's reason).
pub fn read(machine: &dyn Machine, asking: &WayAbout) -> Board {
    in_rounds(&mut |look| machine.look(asking, look))
}

/// Ask [`looks`], see the answers, and ask again what they led to, at most
/// [`LOOK_ROUNDS`] rounds, as a way's looks are asked.
fn in_rounds(ask: &mut dyn FnMut(&Look) -> Answer) -> Board {
    let mut answers = Answers::new();
    let mut board = Board::default();
    for _ in 0..LOOK_ROUNDS {
        let new: Vec<Look> = looks(&board).into_iter().filter(|look| !answers.has(look)).collect();
        if new.is_empty() {
            break;
        }
        for look in new {
            let answer = ask(&look);
            answers.insert(look, answer);
        }
        board = see(&answers);
    }
    board
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulated::Simulated;
    use wick_core::reach::check_look;

    /// A way that declares exactly the board's reads.
    const READER: WayAbout =
        WayAbout { job: "board", id: "test", title: "test", trade_off: "", reads: READS, changes: &[], needs: &[], source: "" };

    #[test]
    fn every_question_the_board_asks_is_one_it_declares() {
        let board = read(&Simulated::new(), &READER);
        for look in looks(&board) {
            assert!(check_look(&READER, &look).is_ok(), "{} is not in READS", look.shown());
        }
    }

    #[test]
    fn on_the_recorded_board_two_rounds_find_its_radios_and_ports() {
        let board = read(&Simulated::new(), &READER);
        let radios = match &board.radios {
            Ok(radios) => radios,
            Err(why) => panic!("{why}"),
        };
        assert_eq!(radios.len(), 2, "the access point's radio and the USB radio");
        let ports = match &board.ports {
            Ok(ports) => ports,
            Err(why) => panic!("{why}"),
        };
        let names: Vec<&str> = ports.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["end0", "enx020000000e70"]);
    }

    #[test]
    fn the_recorded_board_is_not_named_because_nothing_names_it() {
        let board = read(&Simulated::new(), &READER);
        assert!(matches!(&board.identity, Identity::Unknown(why) if why.contains("/proc/device-tree/model")), "{:?}", board.identity);
        assert_eq!(board.profile, None);
    }

    #[test]
    fn a_way_that_did_not_declare_the_reads_learns_nothing() {
        let stranger = WayAbout { reads: &[], ..READER };
        let board = read(&Simulated::new(), &stranger);
        assert!(matches!(&board.radios, Err(why) if why.contains("Refused")), "{:?}", board.radios);
    }

    #[test]
    fn before_any_answer_every_part_says_it_was_not_read() {
        let board = Board::default();
        assert_eq!(board.radios, Err(NOT_READ_YET.to_string()));
        assert!(looks(&board).contains(&iw::radios()));
    }
}
