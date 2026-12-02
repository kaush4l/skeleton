//! The one way to see devices today: merge three things the machine knows.
//!
//! 1. `ip -j neigh`: every address the router heard from recently, with the
//!    hardware address that answered (the neighbour table).
//! 2. `iw dev <ap> station dump`: every device joined to an access point,
//!    with its signal.
//! 3. The pool's lease file: the name a device gave and how long its address
//!    is lent (NetworkManager's, or the address pool's own dnsmasq's,
//!    whichever exists).
//!
//! Which networks count as "home": the bridges our access points are ports
//! of (from `ip -j addr`), or the access points themselves if they are not
//! bridged. A first look finds them; a second look reads their station lists
//! and lease files. Neighbours anywhere else (the uplink, containers) are
//! counted, not listed. Devices are merged by hardware address.
//!
//! Its one change: waking a device (Wake-on-LAN, row 86). The plan runs
//! `wickd wake <MAC> <broadcast>` once per home network with an IPv4
//! address (the device may be asleep on any of them); wickd sends the magic
//! packet itself (`programs/wickd.rs`). Low impact: one packet to the home
//! network cannot cut anyone off. There is nothing to undo.

use std::collections::BTreeMap;

use wick_core::{Answers, Change, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{Device, Devices, Seen, Settings};
use crate::net::{is_private_mac, mac_text, parse_mac};
use crate::programs::{dnsmasq, ip, iw, wickd};

pub const WAY: WayAbout = WayAbout {
    job: "devices",
    id: "neighbours",
    title: "Neighbour table, station list and leases",
    trade_off: "Needs nothing extra and changes nothing but a wake-up packet when asked; a device that is asleep may be missing until it talks again.",
    reads: &[ip::READ_NEIGHBOURS, ip::READ_ADDRESSES, iw::READ_DEVICES, iw::READ_STATIONS, dnsmasq::READ_LEASES, dnsmasq::READ_OWN_LEASES],
    changes: &[Change::low(
        wickd::WAKE,
        "sends one wake-up packet (Wake-on-LAN) to the home network; it cannot cut anyone off, and there is nothing to undo",
    )],
    needs: &[
        Need { thing: Thing::Program("ip"), why: "reads the neighbour table", install: "apt install iproute2" },
        Need { thing: Thing::Program("iw"), why: "reads who is joined to the Wi-Fi", install: "apt install iw" },
    ],
    source: file!(),
};

pub struct Neighbours;

/// Each home network's IPv4 broadcast address, from `ip -j addr`.
fn broadcasts(answers: &Answers, homes: &[String]) -> Vec<(String, std::net::Ipv4Addr)> {
    let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
    let mut found = Vec::new();
    for interface in interfaces.iter().filter(|i| homes.contains(&i.ifname)) {
        for address in interface.addr_info.iter().filter(|a| a.family == "inet" && a.prefixlen < 31) {
            let range = crate::net::Cidr::parse(&format!("{}/{}", address.local, address.prefixlen));
            if let Some((_, last)) = range.and_then(|r| r.ipv4_bounds()) {
                found.push((interface.ifname.clone(), std::net::Ipv4Addr::from(last)));
            }
        }
    }
    found
}

/// The home networks and access points, from a first look.
fn home(answers: &Answers) -> (Vec<String>, Vec<String>) {
    let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
    let radios = answers.text(&iw::devices()).map(iw::parse_devices).unwrap_or_default();
    let access_points: Vec<String> = radios.iter().filter(|r| r.is_access_point()).map(|r| r.interface.clone()).collect();
    let mut homes: Vec<String> = Vec::new();
    for ap in &access_points {
        let bridge = interfaces.iter().find(|i| &i.ifname == ap).and_then(|i| i.master.clone()).unwrap_or_else(|| ap.clone());
        if crate::net::is_interface_name(&bridge) && !homes.contains(&bridge) {
            homes.push(bridge);
        }
    }
    (homes, access_points)
}

impl Way<Devices> for Neighbours {
    type Own = ();
    type Facts = ();

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Vec<Look> {
        // First round: these three. Second round, once the first found the
        // access points and home networks: their station lists and leases.
        let mut looks = vec![ip::neighbours(), ip::addresses(), iw::devices()];
        looks.extend(seen.access_points.iter().map(|ap| iw::stations(ap)));
        looks.extend(seen.homes.iter().flat_map(|home| [dnsmasq::leases(home), dnsmasq::own_leases(home)]));
        looks
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, ()) {
        let (homes, access_points) = home(answers);
        let mut seen = Seen::default();
        let mut by_mac: BTreeMap<String, Device> = BTreeMap::new();
        let tidy = |mac: &str| -> Option<String> { parse_mac(mac).map(mac_text) };

        match answers.text(&ip::neighbours()).map(ip::parse_neighbours) {
            Some(Ok(neighbours)) => {
                seen.neighbours_read = true;
                for n in neighbours {
                    let Some(mac) = n.lladdr.as_deref().and_then(tidy) else { continue };
                    if !homes.contains(&n.dev) && !access_points.contains(&n.dev) {
                        seen.elsewhere += 1;
                        continue;
                    }
                    let device = by_mac.entry(mac.clone()).or_insert_with(|| new_device(&mac));
                    device.interface = Some(n.dev.clone());
                    if !device.addresses.contains(&n.dst) {
                        device.addresses.push(n.dst.clone());
                    }
                }
            }
            Some(Err(why)) => seen.notes.push(why),
            None => seen.notes.push("The neighbour table could not be read.".into()),
        }
        for ap in &access_points {
            for station in answers.text(&iw::stations(ap)).map(iw::parse_stations).unwrap_or_default() {
                let Some(mac) = tidy(&station.mac) else { continue };
                let device = by_mac.entry(mac.clone()).or_insert_with(|| new_device(&mac));
                device.wifi = Some(ap.clone());
                device.signal_dbm = station.signal_dbm;
                device.connected_seconds = station.connected_seconds;
            }
        }
        for (bridge, file) in homes.iter().flat_map(|b| [(b, dnsmasq::leases(b)), (b, dnsmasq::own_leases(b))]) {
            match answers.get(&file) {
                Some(wick_core::Answer::Text(text)) => {
                    for lease in dnsmasq::parse_leases(text) {
                        let device = by_mac.entry(lease.mac.clone()).or_insert_with(|| new_device(&lease.mac));
                        device.name = lease.name.map(|n| super::safe_name(&n));
                        device.lease_ends = Some(lease.expires);
                        if !device.addresses.contains(&lease.address) {
                            device.addresses.push(lease.address);
                        }
                    }
                }
                Some(wick_core::Answer::Failed(why)) => seen.notes.push(format!("The lease file of {bridge} could not be read: {why}")),
                _ => {}
            }
        }
        seen.devices = by_mac.into_values().collect();
        seen.source = "the neighbour table, the station lists and the lease files".into();
        seen.broadcasts = broadcasts(answers, &homes);
        seen.homes = homes;
        seen.access_points = access_points;
        (seen, ())
    }

    fn in_use(&self, _seen: &Seen, _facts: &()) -> bool {
        true
    }

    fn check(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Problem> {
        // The job checks there is a home network to wake a device on; there
        // is nothing more this way cannot do.
        Vec::new()
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Plan {
        // Parameters change nothing on the machine; a wake request sends
        // one packet per device and home network.
        let steps = new
            .wake
            .iter()
            .map(|mac| {
                let mut step = Step::new(format!("Send a wake-up packet for {mac} to the home network (UDP port {})", wickd::WAKE_PORT));
                for (_, broadcast) in &seen.broadcasts {
                    step = step.run(wickd::wake_command(*mac, *broadcast));
                }
                step.notice("The device starts if its network card listens for Wake-on-LAN (set in its BIOS or system settings); nothing else changes, and there is nothing to undo.")
            })
            .collect();
        Plan::new(steps)
    }
}

fn new_device(mac: &str) -> Device {
    let private = parse_mac(mac).is_some_and(is_private_mac);
    Device { mac: mac.to_string(), private, ..Device::default() }
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;

    fn looked() -> (Concept, Answers) {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        let answers = concept.look(&mut |way, look| board.look(way, look));
        (concept, answers)
    }

    #[test]
    fn it_asks_for_the_station_list_and_leases_once_it_knows_the_home_network() {
        let (_, answers) = looked();
        assert!(answers.has(&iw::stations("wlp3s0")));
        assert!(answers.has(&dnsmasq::leases("br-wick")));
    }

    #[test]
    fn the_phone_appears_once_with_name_signal_and_wifi() {
        let (concept, _) = looked();
        let text = concept.page().labels().join("\n");
        assert!(text.contains("pixel-9"));
        assert!(text.contains("Wi-Fi (wlp3s0)"));
        assert!(text.contains("strong") && text.contains("-46 dBm"));
        assert_eq!(text.matches("02:00:00:00:00:0d").count(), 1, "merged by hardware address");
    }

    #[test]
    fn private_addresses_are_flagged_and_documentation_ones_are_not() {
        let (concept, _) = looked();
        let text = concept.page().labels().join("\n");
        assert!(text.contains("private"));
        assert!(text.contains("00:00:5e:00:53:01") && text.contains("printer"));
    }

    #[test]
    fn neighbours_on_the_uplink_are_counted_not_listed() {
        let (concept, _) = looked();
        let text = concept.page().labels().join("\n");
        assert!(!text.contains("192.168.8.1"));
        assert!(text.contains("2 neighbours on other networks"));
    }

    #[test]
    fn wake_sends_one_magic_packet_to_the_home_networks_broadcast_and_is_low_impact() {
        let (concept, _) = looked();
        let proposal = concept.propose(&[("wake".to_string(), "00:00:5e:00:53:01".to_string())]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let shown: Vec<String> = step.commands.iter().map(|c| c.shown()).collect();
        assert_eq!(shown, ["/usr/local/bin/wickd wake 00:00:5e:00:53:01 10.77.0.255"]);
        assert!(step.undo.is_empty(), "a packet cannot be taken back");
        assert_eq!(proposal.impact(), wick_core::Impact::Low);
        assert!(!proposal.settings().contains("wake"), "a request is never stored");
    }

    #[test]
    fn a_group_address_cannot_be_woken() {
        let (concept, _) = looked();
        let proposal = concept.propose(&[("wake".to_string(), "ff:ff:ff:ff:ff:ff".to_string())]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("group")), "{:?}", proposal.problems());
    }

    #[test]
    fn changing_a_cut_off_saves_settings_and_runs_nothing() {
        let (concept, _) = looked();
        let proposal = concept.propose(&[("strong_signal_dbm".to_string(), "-55".to_string())]);
        assert!(proposal.is_ready() && proposal.plan().is_empty());
        assert!(proposal.settings().contains("\"strong_signal_dbm\": -55"));
    }
}
