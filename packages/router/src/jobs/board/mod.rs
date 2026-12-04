//! The board job: what machine this router is, and what it was built with.
//!
//! In plain words: this page is the router's identity card and parts
//! list. Its name; each Wi-Fi radio, with the bands it can use, how wide it
//! may send, its antennas, and whether it can be an access point (and how
//! many at once); each cable port, with whether a cable is in and how fast
//! it talks; the little lights; and how warm the heat sensors are. Facts no
//! chip reports (an antenna printed on the board, a port joined over a slow
//! line) come from wick's list of known boards, with the documents they
//! came from. Every other page can rely on the same facts, read the same
//! way (`packages/router/src/board/`).
//!
//! It changes nothing on the machine. Its one setting says from what
//! temperature the page marks a sensor hot.
//!
//! This file is the **job**: settings, form, page and numbers. One way
//! does it, in its own file:
//!
//! - [`kernel`]: the kernel's own files, `iw` and `ip`.
//!
//! Expert terms: hardware inventory; device tree or SMBIOS/DMI identity;
//! nl80211 wiphy capabilities (bands, HT/VHT/HE channel widths, antenna
//! masks, interface combinations); Ethernet link state and negotiated speed
//! (sysfs); the LED class; thermal zones.
//!
//! What is read: what `board::READS` lists (`/proc/device-tree/`,
//! `/sys/class/dmi/id/`, `/sys/class/{net,ieee80211,leds,thermal}/`,
//! `config.txt`, `iw phy`, `iw dev`, `ip -j link`, `ls`). What Apply does:
//! nothing; a change of its setting is only kept.

pub mod kernel;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::board::{Board, Identity, Led, Port, PortSource, Radio, Sensor};

/// The job's declaration.
pub const ABOUT: wick_core::About = wick_core::About {
    id: "board",
    title: "This board",
    expert: "Hardware inventory: device tree or DMI identity, Wi-Fi radios (nl80211: bands, widths, antennas, interface combinations), Ethernet ports, LEDs, thermal zones",
    summary: "What machine this is and the parts it was built with: radios and antennas, cable ports, lights and heat sensors.",
    parameters: &[HOT],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/board.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd::NOTHING,
};

/// From what temperature a sensor is marked hot. A Raspberry Pi starts to
/// slow its processor at 80 °C (raspberrypi.com/documentation/computers/
/// raspberry-pi.html, "Frequency management and thermal control").
pub const HOT: Parameter = Parameter {
    key: "hot_celsius",
    label: "Hot from",
    help: "A heat sensor at or above this is marked hot on this page. A Raspberry Pi starts to slow itself down at 80 °C. It changes nothing on the router.",
    unit: "°C",
    default: 80,
    min: 40,
    max: 120,
};

/// Thousandths of a degree in one degree (the kernel's unit).
const MILLI: i64 = 1000;

/// Bits per second in one Mbit/s (SI: k = 1000).
const BITS_PER_MBIT: u64 = 1_000_000;

/// The job.
#[derive(Debug)]
pub struct ThisBoard;

/// Only how the page marks a hot sensor.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The parameters' values that differ from their defaults.
    #[serde(default)]
    pub tuning: Tuning,
}

/// The board, as read now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// Everything `packages/router/src/board/` read.
    pub board: Board,
}

impl Job for ThisBoard {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        page(settings, &seen.board)
    }

    fn fields(&self, settings: &Settings) -> Vec<Field> {
        settings.tuning.fields(ABOUT.parameters)
    }

    fn take(&self, settings: &mut Settings, changes: &Changes) -> Vec<Problem> {
        settings.tuning.apply(changes, ABOUT.parameters);
        Vec::new()
    }

    fn check(&self, _settings: &Settings, _seen: &Seen) -> Vec<Problem> {
        // A temperature in its range cannot be wrong: it only colours the
        // page.
        Vec::new()
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(&seen.board)
    }
}

/// A count as a reading.
fn count(n: usize) -> Reading {
    Reading::Count(u64::try_from(n).unwrap_or(u64::MAX))
}

/// A count of a part's items, or why the part is not known.
fn counted<T>(part: &Result<Vec<T>, String>, keep: impl Fn(&T) -> bool) -> Reading {
    match part {
        Ok(items) => count(items.iter().filter(|item| keep(item)).count()),
        Err(why) => Reading::Unknown(why.clone()),
    }
}

/// The numbers the board page measures now. A part that could not be read
/// gives "not known" with the reason, never a zero.
fn metrics(board: &Board) -> Vec<Metric> {
    let name = match (board.identity.name(), &board.identity) {
        (Some(name), _) => Reading::State { words: name, good: None },
        (None, Identity::Unknown(why)) => Reading::Unknown(why.clone()),
        (None, _) => Reading::Unknown("the machine gave an empty name".into()),
    };
    let radios = board.radios.as_ref();
    let most_access_points = match radios.map(|r| r.iter().filter_map(|radio| radio.most_access_points).max()) {
        Ok(Some(most)) => Reading::Count(u64::from(most)),
        Ok(None) => Reading::Unknown("no radio lists how many access points it can run".into()),
        Err(why) => Reading::Unknown(why.clone()),
    };
    let antennas = match radios.map(|r| r.iter().filter_map(|radio| radio.antennas).collect::<Vec<u32>>()) {
        Ok(reported) if !reported.is_empty() => Reading::Count(reported.iter().map(|n| u64::from(*n)).sum()),
        Ok(_) => Reading::Unknown("no radio's driver reports its antennas".into()),
        Err(why) => Reading::Unknown(why.clone()),
    };
    let fastest = match board.ports.as_ref().map(|p| p.iter().filter_map(|port| port.speed_mbit.as_ref().ok().copied()).max()) {
        Ok(Some(mbit)) => Reading::BitsPerSecond(u64::from(mbit) * BITS_PER_MBIT),
        Ok(None) => Reading::Unknown("no port has agreed a speed (no cable, or the kernel's files were not read)".into()),
        Err(why) => Reading::Unknown(why.clone()),
    };
    let hottest = match board.sensors.as_ref().map(|s| s.iter().filter_map(|sensor| sensor.millicelsius.as_ref().ok().copied()).max()) {
        Ok(Some(milli)) => Reading::MilliCelsius(milli),
        Ok(None) => Reading::Unknown("no heat sensor could be read".into()),
        Err(why) => Reading::Unknown(why.clone()),
    };
    vec![
        Metric::new("board_name", "What this board is", "device tree model, or DMI maker and product", name),
        Metric::new("radios", "Wi-Fi radios", "wiphys (iw phy)", counted(&board.radios, |_: &Radio| true)),
        Metric::new(
            "radios_able_to_serve",
            "Radios that can be an access point",
            "wiphys with AP mode",
            counted(&board.radios, |r: &Radio| r.can_serve),
        ),
        Metric::new(
            "most_access_points",
            "Most Wi-Fi networks one radio can send",
            "AP interfaces per wiphy (interface combinations)",
            most_access_points,
        ),
        Metric::new("antennas", "Antennas the radios report", "available antenna chains (iw phy masks)", antennas),
        Metric::new("ethernet_ports", "Cable ports", "Ethernet ports", counted(&board.ports, |_: &Port| true)),
        Metric::new(
            "ethernet_ports_with_cable",
            "Cable ports with a cable in",
            "Ethernet ports with carrier",
            counted(&board.ports, |p: &Port| p.cable == Some(true)),
        ),
        Metric::new("fastest_link", "Fastest cable link now", "highest negotiated Ethernet speed", fastest),
        Metric::new("leds", "Little lights", "LED class devices", counted(&board.leds, |_: &Led| true)),
        Metric::new("temperature_sensors", "Heat sensors", "thermal zones", counted(&board.sensors, |_: &Sensor| true)),
        Metric::new("hottest_temperature", "Hottest sensor now", "highest thermal zone temperature", hottest),
    ]
}

/// One row of a facts table: plain words, the expert term, the value.
fn fact(plain: &str, expert: &str, value: Node<Action>) -> Vec<Node<Action>> {
    vec![Node::body(plain), Node::muted(expert), value]
}

/// A facts table.
fn facts(rows: Vec<Vec<Node<Action>>>) -> Node<Action> {
    let columns = vec![ColumnName::new("what", "fact"), ColumnName::term(), ColumnName::new("on this board", "value")];
    Node::Table { columns, rows }
}

/// A part that could not be read: a warning badge and the reason.
fn not_known(why: &str) -> Node<Action> {
    Node::row(vec![Node::badge("not known", Status::Warning), Node::body(why.to_string())])
}

fn page(settings: &Settings, board: &Board) -> Node<Action> {
    Node::column(vec![
        identity_card(board),
        radios_card(board),
        ports_card(board),
        leds_card(board),
        temperatures_card(settings, board),
        Node::not_here(&[
            ("change", "Changing the hardware: wick reads which antenna config.txt chooses but never writes it, because the firmware reads it only at start and a wrong choice silences the Wi-Fi until the card is edited by hand."),
            ("wifi-7", "Wi-Fi 7 (EHT) widths such as 320 MHz: iw lists them, and wick does not read them yet."),
        ]),
    ])
}

/// The "now" card: what the machine is, and what the known board's papers
/// add.
fn identity_card(board: &Board) -> Node<Action> {
    let heading = match board.identity.name() {
        Some(name) => format!("This board: {name}"),
        None => "This board: not named".to_string(),
    };
    let mut rows = Vec::new();
    match &board.identity {
        Identity::DeviceTree { model, compatible } => {
            rows.push(fact("Model", "device tree model", Node::body(model.clone())));
            rows.push(fact("Short names", "device tree compatible", Node::code(compatible.join(", "))));
        }
        Identity::Pc { maker, product, mainboard } => {
            let or_dash = |value: &Option<String>| Node::body(value.clone().unwrap_or_else(|| "-".into()));
            rows.push(fact("Maker", "DMI system manufacturer", or_dash(maker)));
            rows.push(fact("Product", "DMI product name", or_dash(product)));
            rows.push(fact("Main board", "DMI board name", or_dash(mainboard)));
        }
        Identity::Unknown(why) => rows.push(fact("Name", "device tree or DMI", not_known(why))),
    }
    let known = board.profile.map_or_else(
        || Node::muted("not in wick's list of known boards: only what it reports is shown"),
        |profile| Node::body(profile.name),
    );
    rows.push(fact("Known board", "board profile (board/profiles.rs)", known));
    let mut card = vec![Node::anchor("identity"), Node::heading(heading), facts(rows)];
    if let Some(profile) = board.profile {
        card.push(Node::muted(format!("What the known board adds comes from: {}.", profile.sources.join("; "))));
    }
    card.push(Node::muted("Read from: the device tree (/proc/device-tree) or the firmware's DMI table (/sys/class/dmi/id)."));
    Node::card(card)
}

fn radios_card(board: &Board) -> Node<Action> {
    let mut card = vec![Node::anchor("radios")];
    let radios = match &board.radios {
        Ok(radios) => radios,
        Err(why) => {
            card.extend([Node::heading("Wi-Fi radios"), not_known(why)]);
            return Node::card(card);
        }
    };
    card.push(Node::heading(format!("Wi-Fi radios ({})", radios.len())));
    if radios.is_empty() {
        card.push(Node::muted("iw lists no Wi-Fi radio on this machine."));
    } else {
        let columns = vec![
            ColumnName::new("radio", "wiphy"),
            ColumnName::new("now", "interfaces"),
            ColumnName::new("access point", "AP mode, interface combinations"),
            ColumnName::new("antennas", "available / configured masks"),
            ColumnName::new("chip", "driver, bus id"),
        ];
        card.push(Node::Table { columns, rows: radios.iter().map(radio_row).collect() });
        let columns = vec![
            ColumnName::new("radio", "wiphy"),
            ColumnName::new("band", "band"),
            ColumnName::new("channels it may use", "enabled channels (radar: DFS)"),
            ColumnName::new("widths", "channel widths, MHz"),
        ];
        let rows = radios.iter().flat_map(|radio| radio.bands.iter().map(|band| band_row(radio, band))).collect();
        card.push(Node::Table { columns, rows });
    }
    card.extend(built_in_wifi(board));
    card.push(Node::muted(
        "Whether a cable is on an antenna socket is something no radio can tell. \"Antennas\" is what the driver reports; a driver that reports none (brcmfmac, the Raspberry Pi's) leaves it unknown.",
    ));
    card.push(Node::muted("Read from: iw phy, iw dev, and each radio's device file in /sys/class/ieee80211."));
    Node::card(card)
}

fn radio_row(radio: &Radio) -> Vec<Node<Action>> {
    let now = if radio.interfaces.is_empty() {
        "no interface".to_string()
    } else {
        radio.interfaces.iter().map(|(name, kind)| format!("{name} ({})", kind_words(kind))).collect::<Vec<_>>().join(", ")
    };
    let serve = match (radio.can_serve, radio.most_access_points) {
        (false, _) => Node::badge("no", Status::Neutral),
        (true, Some(most)) => Node::body(format!("yes, up to {most} at once{}", interfaces_words(radio.most_interfaces))),
        (true, None) => Node::body("yes"),
    };
    let antennas = match (radio.antennas, radio.antennas_in_use) {
        (Some(has), Some(uses)) => Node::body(format!("{has} ({uses} in use)")),
        (Some(has), None) => Node::body(has.to_string()),
        (None, _) => Node::muted("not reported by its driver"),
    };
    let chip = [radio.driver.clone(), radio.bus.clone()].into_iter().flatten().collect::<Vec<_>>().join(", ");
    let chip = if chip.is_empty() { Node::muted("not read") } else { Node::code(chip) };
    vec![Node::code(radio.phy.clone()), Node::body(now), serve, antennas, chip]
}

fn interfaces_words(most: Option<u32>) -> String {
    most.map_or_else(String::new, |most| format!(" ({most} interfaces of any kind)"))
}

fn kind_words(kind: &str) -> &str {
    match kind {
        "AP" => "access point",
        "managed" => "joined to another network",
        other => other,
    }
}

fn band_row(radio: &Radio, band: &crate::board::BandFacts) -> Vec<Node<Action>> {
    let channels = match band.radar_channels {
        0 => band.channels.to_string(),
        radar => format!("{} ({radar} shared with radar)", band.channels),
    };
    let widths = band.widths_mhz.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
    vec![Node::code(radio.phy.clone()), Node::body(band.band.words()), Node::body(channels), Node::body(format!("{widths} MHz"))]
}

/// What the known board's papers say of its own radio and antenna.
fn built_in_wifi(board: &Board) -> Vec<Node<Action>> {
    let Some(wifi) = board.profile.and_then(|p| p.wifi) else { return Vec::new() };
    let chip = wifi.chip.unwrap_or("a chip its maker's documents do not name");
    let mut said = vec![Node::body(format!("The board's own Wi-Fi: {chip}; {}.", wifi.bands))];
    match (&wifi.antenna, &board.antenna_choice) {
        (crate::board::Antenna::Fixed(antenna), _) => said.push(Node::body(format!("Its antenna: {antenna}."))),
        (crate::board::Antenna::Chosen { .. }, Some(choice)) => {
            let chosen = match &choice.chosen {
                Ok(chosen) => Node::body(format!(
                    "Its antenna, chosen at start in {}: {}.",
                    choice.file.as_deref().unwrap_or("config.txt"),
                    chosen.words()
                )),
                Err(why) => not_known(&format!("which antenna config.txt chooses: {why}")),
            };
            said.push(chosen);
            for line in &choice.not_judged {
                said.push(Node::row(vec![Node::badge("not judged", Status::Warning), Node::code(line.clone())]));
            }
        }
        (crate::board::Antenna::Chosen { .. }, None) => {}
    }
    said
}

fn ports_card(board: &Board) -> Node<Action> {
    let mut card = vec![Node::anchor("ports")];
    let ports = match &board.ports {
        Ok(ports) => ports,
        Err(why) => {
            card.extend([Node::heading("Cable ports"), not_known(why)]);
            return Node::card(card);
        }
    };
    card.push(Node::heading(format!("Cable ports ({})", ports.len())));
    if ports.is_empty() {
        card.push(Node::muted("No Ethernet port was found."));
    } else {
        let columns = vec![
            ColumnName::new("port", "interface"),
            ColumnName::new("where", "naming scheme"),
            ColumnName::new("cable", "carrier"),
            ColumnName::new("speed now", "negotiated speed"),
            ColumnName::new("top speed", "fastest supported link mode"),
            ColumnName::new("driver", "driver"),
            ColumnName::new("found by", "source"),
        ];
        card.push(Node::Table { columns, rows: ports.iter().map(port_row).collect() });
    }
    if let Some(ethernet) = board.profile.and_then(|p| p.ethernet) {
        let most = ethernet.most_mbit.map_or_else(String::new, |most| format!(", carrying at most about {most} Mbit/s"));
        card.push(Node::body(format!("The board's own port talks at up to {} Mbit/s{most}: {}.", ethernet.link_mbit, ethernet.how)));
    }
    card.push(Node::muted(
        "\"Speed now\" is what both ends agreed; \"top speed\" is the fastest link mode the port supports, as ethtool lists it.",
    ));
    card.push(Node::muted("Read from: ip -j link, each device's files in /sys/class/net, and ethtool <port>."));
    Node::card(card)
}

fn port_row(port: &Port) -> Vec<Node<Action>> {
    let cable = match port.cable {
        Some(true) => Node::badge("in", Status::Ok),
        Some(false) => Node::badge("none", Status::Neutral),
        None => Node::muted("port switched off"),
    };
    let speed = match &port.speed_mbit {
        Ok(mbit) => Node::body(format!("{mbit} Mbit/s")),
        Err(why) => Node::muted(why.clone()),
    };
    let top = match &port.top_mbit {
        Ok(mbit) => Node::body(format!("{mbit} Mbit/s")),
        Err(why) => Node::muted(why.clone()),
    };
    let source = match port.source {
        PortSource::Kernel => "the kernel's files",
        PortSource::Name => "its name only",
    };
    vec![
        Node::code(port.name.clone()),
        Node::body(port.where_from_name.unwrap_or("-")),
        cable,
        speed,
        top,
        Node::body(port.driver.clone().unwrap_or_else(|| "-".into())),
        Node::muted(source),
    ]
}

fn leds_card(board: &Board) -> Node<Action> {
    let mut card = vec![Node::anchor("leds"), Node::heading("Little lights (LEDs)")];
    match &board.leds {
        Err(why) => card.push(not_known(why)),
        Ok(leds) if leds.is_empty() => card.push(Node::muted("The kernel lists no light.")),
        Ok(leds) => {
            let columns =
                vec![ColumnName::new("light", "LED"), ColumnName::new("lit", "brightness"), ColumnName::new("lights up for", "trigger")];
            let rows = leds
                .iter()
                .map(|led| {
                    let lit = match &led.lit {
                        Ok(true) => Node::badge("on", Status::Ok),
                        Ok(false) => Node::badge("off", Status::Neutral),
                        Err(why) => Node::muted(why.clone()),
                    };
                    vec![Node::code(led.name.clone()), lit, Node::body(led.shows.clone().unwrap_or_else(|| "-".into()))]
                })
                .collect();
            card.push(Node::Table { columns, rows });
        }
    }
    card.push(Node::muted("Read from: /sys/class/leds."));
    Node::card(card)
}

fn temperatures_card(settings: &Settings, board: &Board) -> Node<Action> {
    let hot = settings.tuning.get(&HOT).saturating_mul(MILLI);
    let mut card = vec![Node::anchor("temperatures"), Node::heading("Heat sensors")];
    match &board.sensors {
        Err(why) => card.push(not_known(why)),
        Ok(sensors) if sensors.is_empty() => card.push(Node::muted("The kernel lists no heat sensor.")),
        Ok(sensors) => {
            let columns = vec![
                ColumnName::new("sensor", "thermal zone"),
                ColumnName::new("what it measures", "type"),
                ColumnName::new("how hot", "temp"),
            ];
            let rows = sensors
                .iter()
                .map(|sensor| {
                    let how_hot = match &sensor.millicelsius {
                        Ok(milli) if i64::from(*milli) >= hot => {
                            Node::row(vec![Node::badge("hot", Status::Problem), Node::body(Reading::MilliCelsius(*milli).text())])
                        }
                        Ok(milli) => Node::body(Reading::MilliCelsius(*milli).text()),
                        Err(why) => Node::muted(why.clone()),
                    };
                    vec![Node::code(sensor.zone.clone()), Node::body(sensor.kind.clone().unwrap_or_else(|| "-".into())), how_hot]
                })
                .collect();
            card.push(Node::Table { columns, rows });
        }
    }
    card.push(Node::muted(format!(
        "A sensor at {} °C or more is marked hot (\"Hot from\" under Advanced details).",
        settings.tuning.get(&HOT)
    )));
    card.push(Node::muted("Read from: /sys/class/thermal."));
    Node::card(card)
}

/// The concept: this job with its one way.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(ThisBoard).way(kernel::KernelFiles).build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulated::test_board::on_the_board;

    #[test]
    fn on_the_recorded_board_it_counts_two_radios_and_two_ports_and_names_nothing() {
        let on_board = on_the_board(concept());
        assert_eq!(on_board("radios"), Some(Reading::Count(2)));
        assert_eq!(on_board("radios_able_to_serve"), Some(Reading::Count(2)));
        assert_eq!(on_board("most_access_points"), Some(Reading::Count(16)));
        assert_eq!(on_board("antennas"), Some(Reading::Count(3)), "one on the access point's radio, two on the USB radio");
        assert_eq!(on_board("ethernet_ports"), Some(Reading::Count(2)));
        assert_eq!(on_board("ethernet_ports_with_cable"), Some(Reading::Count(0)));
        assert!(matches!(on_board("board_name"), Some(Reading::Unknown(why)) if why.contains("nothing names this machine")));
    }

    #[test]
    fn a_number_it_could_not_read_is_not_known_never_zero() {
        let on_board = on_the_board(concept());
        for key in ["fastest_link", "leds", "temperature_sensors", "hottest_temperature"] {
            assert!(matches!(on_board(key), Some(Reading::Unknown(_))), "{key}: {:?}", on_board(key));
        }
        assert!(matches!(on_board("leds"), Some(Reading::Unknown(why)) if why.contains("no recording")));
    }

    #[test]
    fn the_page_shows_each_part_with_its_anchor() {
        let page = crate::simulated::test_board::adopted(concept()).page();
        let anchors = page.anchors();
        for anchor in ["identity", "radios", "ports", "leds", "temperatures"] {
            assert!(anchors.contains(&anchor), "{anchor} in {anchors:?}");
        }
        let labels = page.labels().join("\n");
        assert!(labels.contains("This board: not named"), "{labels}");
        assert!(labels.contains("wlp3s0 (access point)"));
        assert!(labels.contains("20, 40, 80, 160 MHz"));
        assert!(labels.contains("end0") && labels.contains("on the board"));
    }

    #[test]
    fn a_sensor_at_or_above_the_hot_mark_is_marked_hot() {
        let sensor = |milli: i32| Sensor { zone: "thermal_zone0".into(), kind: Some("cpu-thermal".into()), millicelsius: Ok(milli) };
        let mut board = Board::default();
        board.sensors = Ok(vec![sensor(80_000), sensor(79_999)]);
        let labels = temperatures_card(&Settings::default(), &board).labels().join("|");
        assert_eq!(labels.matches("|hot|").count(), 1, "{labels}");
        assert!(labels.contains("80.0 °C") && labels.contains("79.9 °C"));
        let hottest = metrics(&board).into_iter().find(|m| m.id == "hottest_temperature").map(|m| m.reading);
        assert_eq!(hottest, Some(Reading::MilliCelsius(80_000)));
    }
}
