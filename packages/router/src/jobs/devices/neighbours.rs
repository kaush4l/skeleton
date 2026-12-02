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
//! 4. When no lease file can be read (on the board it is root's own, and
//!    wickd may run without its root helper): the home network's own name
//!    server, asked who each unnamed address is (a PTR question to
//!    `<home address>:53`; dnsmasq answers with the name the device gave
//!    when it asked for an address). A probe wickd sends itself: no root,
//!    no program. At most [`MOST_NAMES_ASKED`] questions a look, each
//!    waiting at most [`NAME_WAIT_MS`].
//!
//! The station list also gives what each device got and sent since it
//! joined, and when it was last heard ([`super::traffic`]).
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

use wick_core::{Allow, Answer, Answers, Change, Look, Need, Plan, Probe, ProbeKind, Problem, Step, Thing, Way, WayAbout};

use super::{Device, Devices, Seen, Settings};
use crate::net::{is_private_mac, mac_text, parse_mac};
use crate::programs::{dnsmasq, ip, iw, wickd};

pub const WAY: WayAbout = WayAbout {
    job: "devices",
    id: "neighbours",
    title: "Neighbour table, station list and leases",
    trade_off: "Needs nothing extra and changes nothing but a wake-up packet when asked; a device that is asleep may be missing until it talks again.",
    reads: &[
        ip::READ_NEIGHBOURS,
        ip::READ_ADDRESSES,
        iw::READ_DEVICES,
        iw::READ_STATIONS,
        dnsmasq::READ_LEASES,
        dnsmasq::READ_OWN_LEASES,
        Allow::Probe(ProbeKind::Name),
    ],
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

/// The most names one look asks the home name server for. Each is one
/// small question on the home network; a server that does not answer costs
/// at most this many waits.
pub const MOST_NAMES_ASKED: usize = 16;

/// How long one name question waits for the home name server, which is on
/// the router itself and answers at once when it answers at all.
pub const NAME_WAIT_MS: u32 = 300;

/// The name server's port (RFC 1035 4.2).
const NAME_SERVER_PORT: u16 = 53;

/// The question for the name of `address`, asked of the name server at
/// `server` (the home network's own address).
fn name_look(server: std::net::Ipv4Addr, address: std::net::Ipv4Addr) -> Look {
    Look::Probe(Probe::Name {
        server: std::net::SocketAddr::from((server, NAME_SERVER_PORT)),
        address: std::net::IpAddr::V4(address),
        timeout_ms: NAME_WAIT_MS,
    })
}

/// The names to ask for: each unnamed device's IPv4 address on a home
/// network, with that network's own address, when no lease file could be
/// read.
fn names_to_ask(seen: &Seen) -> Vec<(String, Look)> {
    if seen.leases_unreadable.is_none() {
        return Vec::new();
    }
    let server_of = |d: &Device| {
        let home = d.interface.as_ref().filter(|i| seen.homes.contains(i)).or(seen.homes.first())?;
        seen.name_servers.iter().find(|(network, _)| network == home).map(|(_, address)| *address)
    };
    seen.devices
        .iter()
        .filter(|d| d.name.is_none())
        .filter_map(|d| {
            let address = d.addresses.iter().find_map(|a| a.parse::<std::net::Ipv4Addr>().ok())?;
            Some((d.mac.clone(), name_look(server_of(d)?, address)))
        })
        .take(MOST_NAMES_ASKED)
        .collect()
}

/// Each home network's own IPv4 address, from `ip -j addr`.
fn name_servers(answers: &Answers, homes: &[String]) -> Vec<(String, std::net::Ipv4Addr)> {
    let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
    interfaces
        .iter()
        .filter(|i| homes.contains(&i.ifname))
        .flat_map(|i| i.addr_info.iter().filter(|a| a.family == "inet").filter_map(|a| Some((i.ifname.clone(), a.local.parse().ok()?))))
        .collect()
}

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
        // Third round, only when no lease file could be read: the names.
        looks.extend(names_to_ask(seen).into_iter().map(|(_, look)| look));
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
                    device.neighbour_state = n.state.first().cloned();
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
                device.inactive_ms = station.inactive_ms;
                if let (Some(got), Some(sent)) = (station.tx_bytes, station.rx_bytes) {
                    device.counted = Some(super::traffic::Counted { got, sent });
                }
            }
        }
        let mut unreadable: Option<String> = None;
        let mut read_one = false;
        for (bridge, file) in homes.iter().flat_map(|b| [(b, dnsmasq::leases(b)), (b, dnsmasq::own_leases(b))]) {
            match answers.get(&file) {
                Some(Answer::Text(text)) => {
                    read_one = true;
                    for lease in dnsmasq::parse_leases(text) {
                        let device = by_mac.entry(lease.mac.clone()).or_insert_with(|| new_device(&lease.mac));
                        device.name = lease.name.map(|n| super::safe_name(&n));
                        device.lease_ends = Some(lease.expires);
                        if !device.addresses.contains(&lease.address) {
                            device.addresses.push(lease.address);
                        }
                    }
                }
                Some(Answer::Failed(why)) => {
                    unreadable.get_or_insert(format!("The lease file of {bridge} could not be read: {why}"));
                }
                _ => {}
            }
        }
        if !read_one {
            seen.leases_unreadable = unreadable;
        } else if let Some(why) = unreadable {
            seen.notes.push(why);
        }

        seen.devices = by_mac.into_values().collect();
        seen.name_servers = name_servers(answers, &homes);
        seen.homes.clone_from(&homes);
        for (mac, look) in names_to_ask(&seen) {
            let Some(Answer::Text(text)) = answers.get(&look) else { continue };
            let mut words = text.split_whitespace();
            let (Some("NOERROR"), Some(name)) = (words.next(), words.next()) else { continue };
            if let Some(device) = seen.devices.iter_mut().find(|d| d.mac == mac) {
                device.name = Some(super::safe_name(name));
                seen.names_from_name_server += 1;
            }
        }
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
    use crate::simulated::test_board::{adopted, Board};
    use crate::simulated::Simulated;
    use wick_core::Reading;

    fn looked() -> (Concept, Answers) {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        let answers = concept.look(&mut |way, look| board.look(way, look));
        (concept, answers)
    }

    /// What the board says when wickd runs without the root helper: the
    /// NetworkManager folder is root's own (0700), so its lease file
    /// cannot be read (synthetic: the words `no_links` gives).
    const NOT_ROOT: &str = "Could not look at /var/lib/NetworkManager: Permission denied (os error 13).";

    fn without_the_helper() -> Board {
        Board::recorded().answer_with(dnsmasq::leases("br-wick"), wick_core::Answer::Failed(NOT_ROOT.into()))
    }

    /// The home name server's question for the name of the phone's
    /// address (PTR).
    fn name_of_the_phone() -> Look {
        Look::Probe(wick_core::Probe::Name {
            server: std::net::SocketAddr::from(([10, 77, 0, 1], 53)),
            address: std::net::IpAddr::from([10, 77, 0, 203]),
            timeout_ms: NAME_WAIT_MS,
        })
    }

    #[test]
    fn when_the_lease_file_needs_root_the_page_says_why_names_are_missing_and_what_gives_them() {
        // Synthetic: the home name server does not know the phone either.
        let board = without_the_helper().answer_with(name_of_the_phone(), wick_core::Answer::Text("NXDOMAIN 1".into()));
        let text = board.adopted(super::super::concept()).page().labels().join("\n");
        assert!(text.contains("Names are missing"), "{text}");
        assert!(text.contains("root helper") && text.contains("wickd install"), "{text}");
        assert!(!text.contains("pixel-9"), "{text}");
    }

    #[test]
    fn without_the_lease_file_a_name_comes_from_the_home_name_server() {
        // Synthetic: dnsmasq answers the phone's address with the name it
        // gave when it asked for one.
        let board = without_the_helper().answer_with(name_of_the_phone(), wick_core::Answer::Text("NOERROR pixel-9 1".into()));
        let concept = board.adopted(super::super::concept());
        let text = concept.page().labels().join("\n");
        assert!(text.contains("pixel-9"), "{text}");
        assert!(text.contains("home name server"), "{text}");
    }

    #[test]
    fn a_wifi_device_shows_what_it_got_and_sent_how_long_it_has_been_joined_and_when_it_was_last_heard() {
        let text = adopted(super::super::concept()).page().labels().join("\n");
        // The recorded dump: tx 106,843,693 bytes to the phone, rx 3,222,855
        // from it, inactive 9,982 ms, connected 394 s.
        assert!(text.contains("106.8 MB") && text.contains("3.2 MB"), "{text}");
        assert!(text.contains("10 s ago"), "{text}");
        assert!(text.contains("6 min 34 s"), "{text}");
    }

    #[test]
    fn the_rate_is_the_bytes_between_two_station_dumps_over_the_seconds_between() {
        let mut concept = adopted(super::super::concept());
        let first = concept.metrics();
        assert!(matches!(reading(&first, "house_down_rate"), Some(Reading::Unknown(_))), "one dump gives no rate");
        // Synthetic: ten seconds later the phone got 12.5 MB more (10 Mbit/s)
        // and sent 1.25 MB more (1 Mbit/s).
        let later = Board::recorded().changing(iw::stations("wlp3s0"), |text| {
            text.replace("connected time:\t394 seconds", "connected time:\t404 seconds")
                .replace("tx bytes:\t106843693", "tx bytes:\t119343693")
                .replace("rx bytes:\t3222855", "rx bytes:\t4472855")
        });
        later.look_again(&mut concept);
        let metrics = concept.metrics();
        assert_eq!(reading(&metrics, "house_down_rate"), Some(Reading::BitsPerSecond(10_000_000)));
        assert_eq!(reading(&metrics, "house_up_rate"), Some(Reading::BitsPerSecond(1_000_000)));
        assert_eq!(reading(&metrics, "house_down"), Some(Reading::Bytes(119_343_693)));
        assert_eq!(reading(&metrics, "house_up"), Some(Reading::Bytes(4_472_855)));
        let text = concept.page().labels().join("\n");
        assert!(text.contains("10.0 Mbit/s"), "{text}");
        // The same dump again (an answer reused) keeps the rate it had.
        later.look_again(&mut concept);
        assert_eq!(reading(&concept.metrics(), "house_down_rate"), Some(Reading::BitsPerSecond(10_000_000)));
    }

    fn reading(metrics: &[wick_core::Metric], id: &str) -> Option<Reading> {
        metrics.iter().find(|m| m.id == id).map(|m| m.reading.clone())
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
