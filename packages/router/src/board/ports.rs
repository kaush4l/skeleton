//! The cable ports: which sockets the board has, and how each is doing.
//!
//! In plain words: an Ethernet port is the socket a network cable plugs
//! into. The computer also has pretend network devices (bridges, tunnels,
//! the pipes containers use) and Wi-Fi ones; only real sockets count here.
//! For each port this file says whether a cable is in, how fast the two
//! ends agreed to talk, which driver runs it, and how fast it could talk at
//! best: the kernel's files do not say that, so it is read from the link
//! modes `ethtool <port>` lists (round-5 K-30), and the board's profile
//! adds what it knows of a known board.
//!
//! How a port is told from the rest: the kernel's own file for the device
//! (`uevent`) says what kind it is (`DEVTYPE=wlan`, `bridge`; none for
//! plain Ethernet), and a real device has a `device` link to the hardware.
//! When those files cannot be read, the port is found by its name, as
//! systemd names network devices (`en` for Ethernet: `end0` on the board's
//! own chip, `enp1s0` on a PCI bus, `enx…` after its hardware address,
//! often a USB adapter), and the page says so.
//!
//! Expert terms: `ip -j link` (`link_type` `ether`; stacked devices, VLANs
//! and veths, carry `link` or `link_index` and are never ports); sysfs
//! `/sys/class/net/<if>/uevent`, `device/uevent` and `speed`, "the latest
//! or current speed value ... in Mbits/sec" (Linux
//! Documentation/ABI/testing/sysfs-class-net); predictable interface names
//! (systemd.net-naming-scheme(7): `en` Ethernet; `o` on-board index, `d`
//! device tree alias, `s` hot-plug slot, `p` PCI location, `x` MAC address);
//! ethtool(8) with only a device name prints its settings, among them
//! "Supported link modes" (`1000baseT/Full`: the number is Mbit/s), with no
//! root needed (the kernel's ETHTOOL_MSG_LINKMODES_GET).

use wick_core::{Allow, Answer, Answers, Look};

use super::kernel_files::{number, uevent_value, why_not};
use crate::net::is_interface_name;
use crate::programs::ip;

/// Each network device's own kernel file: what kind it is.
pub const READ_NET_UEVENT: Allow = Allow::File { path: "/sys/class/net/*/uevent" };
/// Each network device's hardware: its driver and bus.
pub const READ_NET_DEVICE: Allow = Allow::File { path: "/sys/class/net/*/device/uevent" };
/// The speed the two ends of a cable agreed, in Mbit/s.
pub const READ_NET_SPEED: Allow = Allow::File { path: "/sys/class/net/*/speed" };
/// A port's settings as ethtool prints them: the link modes it supports.
pub const READ_LINK_MODES: Allow = Allow::Program { program: "ethtool", args: &["*"] };

/// The look for a port's link modes.
pub fn link_modes(name: &str) -> Look {
    Look::command("ethtool", &[name])
}

/// The fastest supported link mode in ethtool's answer, in Mbit/s:
/// `Supported link modes:` and the lines that go on from it, each mode
/// like `1000baseT/Full`. `None` when it lists none (`Not reported`).
pub fn top_speed(text: &str) -> Option<u32> {
    let mut lines = text.lines().skip_while(|line| !line.trim_start().starts_with("Supported link modes:"));
    let first = lines.next()?.split_once(':')?.1;
    let rest = lines.take_while(|line| !line.contains(':'));
    std::iter::once(first)
        .chain(rest)
        .flat_map(str::split_whitespace)
        .filter_map(|mode| mode.split_once("base").and_then(|(mbit, _)| mbit.parse::<u32>().ok()))
        .max()
}

/// How a port was recognised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortSource {
    /// The kernel's files: a real device, not Wi-Fi, not a bridge.
    Kernel,
    /// Its name only (`en…`, `eth…`), because the kernel's files could not
    /// be read.
    Name,
}

/// One cable port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Port {
    /// `end0`.
    pub name: String,
    /// How it was recognised as a port.
    pub source: PortSource,
    /// Where it sits, from its name (systemd's naming): "on the board".
    pub where_from_name: Option<&'static str>,
    /// A cable is in and the other end answers: `Some(true)`; switched on
    /// with nothing there: `Some(false)`; switched off: `None`.
    pub cable: Option<bool>,
    /// The speed both ends agreed now, in Mbit/s, or why it is not known.
    pub speed_mbit: Result<u32, String>,
    /// Its driver (`r8169`, `bcmgenet`).
    pub driver: Option<String>,
    /// The fastest it can talk, in Mbit/s (ethtool's supported link
    /// modes), or why it is not known.
    pub top_mbit: Result<u32, String>,
}

/// A network device's three files, by name.
fn files(name: &str) -> [Look; 3] {
    let at = |file: &str| Look::file(&format!("/sys/class/net/{name}/{file}"));
    [at("uevent"), at("device/uevent"), at("speed")]
}

/// The devices that might be ports: Ethernet-like, not loopback, not
/// stacked on another, with a plain name.
fn candidates(answers: &Answers) -> Result<Vec<ip::LinkInfo>, String> {
    let text = answers.text(&ip::links()).ok_or_else(|| why_not(answers, &ip::links()))?;
    let links = ip::parse_links(text)?;
    Ok(links
        .into_iter()
        .filter(|link| link.link_type.as_deref() == Some("ether") && !link.is_stacked() && is_interface_name(&link.ifname))
        .collect())
}

/// Each candidate's three files, once `ip -j link` named them.
pub fn follow_ups(answers: &Answers) -> Vec<Look> {
    candidates(answers)
        .unwrap_or_default()
        .iter()
        .flat_map(|link| files(&link.ifname).into_iter().chain([link_modes(&link.ifname)]))
        .collect()
}

/// The cable ports, from `ip -j link` and each device's files.
///
/// # Errors
///
/// Why `ip -j link` could not be read: then no port is known.
pub fn read(answers: &Answers) -> Result<Vec<Port>, String> {
    let mut ports = Vec::new();
    for link in candidates(answers)? {
        let [uevent, device, speed] = files(&link.ifname);
        let source = match (answers.text(&uevent), answers.get(&device)) {
            (Some(own), Some(Answer::Text(_))) if uevent_value(own, "DEVTYPE").is_none() => PortSource::Kernel,
            (Some(_), _) => continue,
            (None, _) if named_as_ethernet(&link.ifname) => PortSource::Name,
            (None, _) => continue,
        };
        let cable = link.has_carrier();
        let speed_mbit = match (answers.text(&speed).and_then(number), cable) {
            (Some(mbit), _) if mbit > 0 => u32::try_from(mbit).map_err(|_| format!("the kernel said {mbit}, not a speed")),
            (_, Some(false)) => Err("no cable, so no speed was agreed".into()),
            (Some(_), _) => Err("the kernel does not know it now".into()),
            (None, _) => Err(why_not(answers, &speed)),
        };
        let driver = answers.text(&device).and_then(|text| uevent_value(text, "DRIVER"));
        let modes = link_modes(&link.ifname);
        let top_mbit = match answers.text(&modes) {
            Some(text) => top_speed(text).ok_or_else(|| "ethtool lists no link mode for it".to_string()),
            None => Err(why_not(answers, &modes)),
        };
        ports.push(Port { where_from_name: where_from_name(&link.ifname), name: link.ifname, source, cable, speed_mbit, driver, top_mbit });
    }
    Ok(ports)
}

/// Is it named as Ethernet: systemd's `en…`, or the kernel's own `eth…`?
fn named_as_ethernet(name: &str) -> bool {
    name.starts_with("en") || name.starts_with("eth")
}

/// Where an `en…` port sits, from the letter after `en`
/// (systemd.net-naming-scheme(7)).
fn where_from_name(name: &str) -> Option<&'static str> {
    let rest = name.strip_prefix("en")?;
    match rest.chars().next()? {
        'o' | 'd' => Some("on the board"),
        's' => Some("in a slot"),
        'p' if rest.contains('u') => Some("on USB"),
        'p' => Some("on a PCI bus"),
        'x' => Some("named after its hardware address (often USB)"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    fn recorded() -> Answers {
        let mut answers = Answers::new();
        answers.insert(ip::links(), Answer::Text(fixture("ip-link.json")));
        answers
    }

    fn ports(answers: &Answers) -> Vec<Port> {
        match read(answers) {
            Ok(ports) => ports,
            Err(why) => panic!("{why}"),
        }
    }

    #[test]
    fn on_the_recorded_board_the_two_ports_are_found_by_name_and_have_no_cable() {
        let found = ports(&recorded());
        let names: Vec<(&str, PortSource, Option<bool>)> = found.iter().map(|p| (p.name.as_str(), p.source, p.cable)).collect();
        assert_eq!(names, [("end0", PortSource::Name, Some(false)), ("enx020000000e70", PortSource::Name, Some(false))]);
        assert_eq!(found[0].where_from_name, Some("on the board"));
        assert_eq!(found[0].speed_mbit, Err("no cable, so no speed was agreed".to_string()));
    }

    #[test]
    fn the_kernels_files_tell_a_real_port_from_a_bridge_and_a_radio() {
        let mut answers = recorded();
        // Synthetic, in the kernel's shapes (sysfs-class-net): end0 a real
        // port at 1000 Mbit/s, br-wick a bridge, wlp3s0 a Wi-Fi device.
        let [own, device, speed] = files("end0");
        answers.insert(own, Answer::Text("INTERFACE=end0\nIFINDEX=2\n".into()));
        answers.insert(device, Answer::Text("DRIVER=st_gmac\nOF_NAME=ethernet\n".into()));
        answers.insert(speed, Answer::Text("1000\n".into()));
        let [own, device, _] = files("br-wick");
        answers.insert(own, Answer::Text("DEVTYPE=bridge\nINTERFACE=br-wick\n".into()));
        answers.insert(device, Answer::NoSuchFile);
        let [own, device, _] = files("wlp3s0");
        answers.insert(own, Answer::Text("DEVTYPE=wlan\nINTERFACE=wlp3s0\n".into()));
        answers.insert(device, Answer::Text("DRIVER=mt7915e\n".into()));
        let found = ports(&answers);
        let end0 = found.iter().find(|p| p.name == "end0");
        assert_eq!(
            end0.map(|p| (p.source, p.speed_mbit.clone(), p.driver.clone())),
            Some((PortSource::Kernel, Ok(1000), Some("st_gmac".into())))
        );
        assert!(found.iter().all(|p| p.name != "br-wick" && p.name != "wlp3s0"));
    }

    #[test]
    fn a_device_with_its_own_file_but_no_hardware_is_not_a_port() {
        let mut answers = recorded();
        let [own, device, _] = files("end0");
        answers.insert(own, Answer::Text("INTERFACE=end0\n".into()));
        answers.insert(device, Answer::NoSuchFile);
        assert!(ports(&answers).iter().all(|p| p.name != "end0"));
    }

    #[test]
    fn stacked_and_loopback_devices_are_never_asked_about() {
        let asked = follow_ups(&recorded());
        assert!(asked.contains(&Look::file("/sys/class/net/end0/speed")));
        assert!(!asked.iter().any(|l| l.shown().contains("vethfa59ed0") || l.shown().contains("/lo/") || l.shown().contains("tailscale0")));
    }

    /// K-30: a port's top speed on a board wick does not know, from the
    /// link modes `ethtool <port>` lists (synthetic, in ethtool 6.7's shape:
    /// the board's recordings have no ethtool answer); without one, why.
    #[test]
    fn a_ports_top_speed_is_its_fastest_supported_link_mode() {
        let mut answers = recorded();
        let modes = "Settings for end0:\n\tSupported ports: [ TP MII ]\n\tSupported link modes:   10baseT/Half 10baseT/Full\n\t                        100baseT/Half 100baseT/Full\n\t                        1000baseT/Full\n\tSupported pause frame use: Symmetric Receive-only\n\tAdvertised link modes:  2500baseT/Full\n\tSpeed: Unknown!\n";
        answers.insert(link_modes("end0"), Answer::Text(modes.into()));
        let found = ports(&answers);
        assert_eq!(found.iter().find(|p| p.name == "end0").map(|p| p.top_mbit.clone()), Some(Ok(1000)));
        let usb = found.iter().find(|p| p.name == "enx020000000e70").map(|p| p.top_mbit.clone());
        assert!(usb.is_some_and(|top| top.is_err_and(|why| why.contains("ethtool"))), "no answer says why");
        assert!(follow_ups(&recorded()).contains(&link_modes("end0")));
        assert_eq!(top_speed("Settings for x:\n\tSupported link modes:   Not reported\n"), None);
    }

    #[test]
    fn a_name_says_where_a_port_sits() {
        assert_eq!(where_from_name("enp1s0"), Some("on a PCI bus"));
        assert_eq!(where_from_name("enp0s20u1"), Some("on USB"));
        assert_eq!(where_from_name("eth0"), None);
        assert!(named_as_ethernet("eth0") && !named_as_ethernet("wlan0") && !named_as_ethernet("br-wick"));
    }

    #[test]
    fn without_ip_no_port_is_known_and_it_says_why() {
        assert!(matches!(read(&Answers::new()), Err(why) if why.contains("`ip -j link` was not read yet")));
    }
}
