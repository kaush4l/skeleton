//! A Raspberry Pi 4 and a Compute Module 4, read end to end.
//!
//! No Raspberry Pi was ever recorded for wick. These answers are **written
//! from documentation, not recorded** (`packages/router/fixtures/README.md`
//! lists them): the device tree names from raspberrypi/linux branch
//! rpi-6.12.y (`bcm2711-rpi-4-b.dts`, `bcm2711-rpi-cm4.dts`: model,
//! compatible, the Ethernet controller `brcm,bcm2711-genet-v5`, the light
//! label PWR; ACT is the Pi 5's label, assumed here), `ip -j link`'s JSON
//! as iproute2 prints it, the zone `cpu-thermal` (Linux's bcm283x.dtsi), the
//! kernel's sysfs shapes (Documentation/ABI/testing/sysfs-class-net,
//! sysfs-class-thermal, leds-class.rst), and the interface names `wlan0`
//! (as Raspberry Pi's hotspot tutorial names the built-in radio's) and
//! `eth0` (assumed). Values a document does not give (the speed agreed,
//! the temperature, which light is lit) are made up and plausible.
//! `iw phy` is answered with a failure: no Pi's was recorded, and one
//! written from memory would teach the tests something untrue.

use wick_core::{Answer, Look};

use super::{in_rounds, Board, Chosen, Identity, PortSource};

const PI4_MODEL: &str = "Raspberry Pi 4 Model B Rev 1.4\0";
const PI4_COMPATIBLE: &str = "raspberrypi,4-model-b\0brcm,bcm2711\0";
const CM4_MODEL: &str = "Raspberry Pi Compute Module 4 Rev 1.0\0";
const CM4_COMPATIBLE: &str = "raspberrypi,4-compute-module\0brcm,bcm2711\0";
const LINKS: &str = r#"[{"ifindex":1,"ifname":"lo","flags":["LOOPBACK","UP","LOWER_UP"],"mtu":65536,"link_type":"loopback"},{"ifindex":2,"ifname":"eth0","flags":["BROADCAST","MULTICAST","UP","LOWER_UP"],"mtu":1500,"link_type":"ether"},{"ifindex":3,"ifname":"wlan0","flags":["NO-CARRIER","BROADCAST","MULTICAST","UP"],"mtu":1500,"link_type":"ether"}]"#;

/// The written Pi's answer to one look; `config` is its `config.txt`.
fn pi(model: &str, compatible: &str, config: Option<&str>, look: &Look) -> Answer {
    let text = |text: &str| Answer::Text(text.to_string());
    let Look::File { path } = look else {
        return match look.shown().as_str() {
            "ip -j link" => text(LINKS),
            "ls -1 -- /sys/class/leds" => text("ACT\nPWR\nmmc0::\n"),
            "ls -1 -- /sys/class/thermal" => text("cooling_device0\nthermal_zone0\n"),
            _ => Answer::Failed("written from documentation: no Raspberry Pi answer to this was recorded".into()),
        };
    };
    match path.as_str() {
        "/proc/device-tree/model" => text(model),
        "/proc/device-tree/compatible" => text(compatible),
        "/boot/firmware/config.txt" => config.map_or(Answer::NoSuchFile, text),
        "/sys/class/net/eth0/uevent" => text("INTERFACE=eth0\nIFINDEX=2\n"),
        "/sys/class/net/eth0/device/uevent" => text("DRIVER=bcmgenet\nOF_NAME=ethernet\nOF_COMPATIBLE_0=brcm,bcm2711-genet-v5\n"),
        "/sys/class/net/eth0/speed" => text("1000\n"),
        "/sys/class/net/wlan0/uevent" => text("DEVTYPE=wlan\nINTERFACE=wlan0\nIFINDEX=3\n"),
        "/sys/class/leds/ACT/brightness" => text("0\n"),
        "/sys/class/leds/ACT/trigger" => text("none [mmc0] timer heartbeat\n"),
        "/sys/class/leds/PWR/brightness" => text("255\n"),
        "/sys/class/leds/PWR/trigger" => text("none [default-on] timer\n"),
        "/sys/class/thermal/thermal_zone0/type" => text("cpu-thermal\n"),
        "/sys/class/thermal/thermal_zone0/temp" => text("51121\n"),
        _ => Answer::NoSuchFile,
    }
}

fn read_pi(model: &str, compatible: &str, config: Option<&str>) -> Board {
    in_rounds(&mut |look| pi(model, compatible, config, look))
}

#[test]
fn a_pi_4_is_named_and_its_profile_gives_what_no_chip_reports() {
    let board = read_pi(PI4_MODEL, PI4_COMPATIBLE, None);
    assert_eq!(board.identity.name().as_deref(), Some("Raspberry Pi 4 Model B Rev 1.4"));
    assert!(matches!(&board.identity, Identity::DeviceTree { compatible, .. } if compatible[0] == "raspberrypi,4-model-b"));
    let profile = board.profile.map(|p| (p.name, p.wifi.and_then(|w| w.chip), p.ethernet.map(|e| e.link_mbit)));
    assert_eq!(profile, Some(("Raspberry Pi 4 Model B", Some("Infineon CYW43455"), Some(1000))));
    assert_eq!(board.antenna_choice, None, "a Pi 4's antenna is not chosen in config.txt");
}

#[test]
fn a_pi_4s_one_port_its_lights_and_its_sensor_are_read_from_the_kernel() {
    let board = read_pi(PI4_MODEL, PI4_COMPATIBLE, None);
    let ports = board.ports.unwrap_or_else(|why| panic!("{why}"));
    let names: Vec<&str> = ports.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["eth0"], "wlan0 is a radio, not a port");
    assert_eq!((ports[0].source, ports[0].cable, ports[0].speed_mbit.clone()), (PortSource::Kernel, Some(true), Ok(1000)));
    assert_eq!(ports[0].driver.as_deref(), Some("bcmgenet"));
    let leds = board.leds.unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(leds.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["ACT", "PWR", "mmc0::"]);
    let sensors = board.sensors.unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(sensors.iter().map(|s| s.millicelsius.clone()).collect::<Vec<_>>(), [Ok(51_121)]);
}

#[test]
fn without_iw_a_pi_says_its_radios_are_not_known_rather_than_none() {
    let board = read_pi(PI4_MODEL, PI4_COMPATIBLE, None);
    assert!(matches!(&board.radios, Err(why) if why.contains("`iw phy` could not be read")), "{:?}", board.radios);
}

#[test]
fn a_compute_module_shows_the_antenna_its_config_txt_chooses() {
    let outside = read_pi(CM4_MODEL, CM4_COMPATIBLE, Some("[cm4]\ndtparam=ant2\n[all]\n"));
    assert_eq!(outside.profile.map(|p| p.name), Some("Raspberry Pi Compute Module 4"));
    assert_eq!(outside.antenna_choice.map(|c| c.chosen), Some(Ok(Chosen::Outside)));
    let default = read_pi(CM4_MODEL, CM4_COMPATIBLE, Some("dtparam=audio=on\n"));
    assert_eq!(default.antenna_choice.map(|c| c.chosen), Some(Ok(Chosen::Default)));
    let missing = read_pi(CM4_MODEL, CM4_COMPATIBLE, None);
    assert!(matches!(missing.antenna_choice.map(|c| c.chosen), Some(Err(why)) if why.contains("/boot/config.txt is not on this machine")));
}
