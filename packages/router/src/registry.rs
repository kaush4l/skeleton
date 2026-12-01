//! The registry: the closed list of jobs this package has.
//!
//! Every job the router package knows is listed here, once: the built ones
//! with their ways ([`built`]), and the planned ones by name only
//! ([`PLANNED`]), so every layout can show every job, and a planned one can
//! say honestly that it is not built yet. Adding a job means: write its
//! folder under `jobs/`, move its line from `PLANNED` to `built`, and
//! check the layouts (`docs/writing-a-job.md` walks through it).

use wick_core::{About, WayAbout};

use crate::concept::Concept;
use crate::jobs::{address_pool, devices, road_map, wireless_network};

/// Every built job, each with its ways, in the order the overview lists them.
pub fn built() -> Vec<Concept> {
    vec![wireless_network::concept(), address_pool::concept(), road_map::concept(), devices::concept()]
}

/// Jobs that are planned but not written yet. Plain title first, expert
/// term beside it (the same words as `GLOSSARY.md`).
pub const PLANNED: &[About] = &[
    About::planned(
        "home-network",
        "Home network",
        "LAN, Linux bridge",
        "The private network behind the router; every home device is on it.",
    ),
    About::planned("uplink", "Uplink", "WAN", "The connection from the router to the internet (a cable, or another Wi-Fi)."),
    About::planned(
        "name-lookup",
        "Name lookup",
        "DNS forwarder and cache (dnsmasq)",
        "Turns names like example.com into addresses, and remembers answers.",
    ),
    About::planned(
        "blocklist",
        "Blocklist",
        "DNS sinkhole ad blocking",
        "Names on a list get \"no such place\", so ads and trackers don't load.",
    ),
    About::planned(
        "road-rules",
        "Road rules",
        "policy routing (ip rule, tables, fwmark)",
        "Pick a different road map by who is sending or what kind of traffic it is.",
    ),
    About::planned("gatekeeper", "Gatekeeper", "firewall (zones, nftables)", "Decides which traffic may come in, go out, or pass through."),
    About::planned("address-sharing", "Address sharing", "NAT, masquerade", "Many home devices share the uplink's one address."),
    About::planned(
        "door-forwarding",
        "Door forwarding",
        "port forwarding, DNAT, DMZ",
        "A knock on one of the router's doors from outside is passed to one home device.",
    ),
    About::planned("tunnel", "Tunnel", "VPN (WireGuard)", "A private, encrypted road between two places over the internet."),
    About::planned(
        "traffic-shaping",
        "Traffic shaping",
        "QoS, SQM, CAKE/fq_codel",
        "Keeps the line from clogging so calls and games stay smooth while big downloads run.",
    ),
    About::planned(
        "load-balancing",
        "Load balancing",
        "multi-WAN, failover (mwan3)",
        "Spread traffic over several uplinks, and stop using one that fails.",
    ),
    About::planned(
        "health-checks",
        "Health checks",
        "ping/TCP/HTTP/DNS probes with up/down rules",
        "Repeated small tests that say whether a link or service is up.",
    ),
    About::planned(
        "hosting",
        "Hosting",
        "local services, reverse proxy, dynamic DNS",
        "Give a service at home a name and a way to reach it.",
    ),
    About::planned("usage", "Usage", "bandwidth accounting", "How much each device or link sent and received."),
    About::planned(
        "schedules",
        "Schedules",
        "cron, access-restriction times",
        "Do something at set times (Wi-Fi off at night, a device off the internet at bedtime).",
    ),
    About::planned(
        "access-rules",
        "Access rules",
        "per-device internet access (MAC/IP rules)",
        "Which devices may use the internet, and when.",
    ),
    About::planned("diagnostics", "Diagnostics", "ping, traceroute, DNS lookup", "Tools to find out where a connection breaks."),
    About::planned(
        "system",
        "System",
        "hostname, time/NTP, status, logs, reboot",
        "The router's own housekeeping: its name, the time, how it is feeling, what happened.",
    ),
    About::planned(
        "guest-network",
        "Guest network",
        "isolated SSID on its own subnet and zone",
        "Visitors get the internet, but not the family's computers or the router's settings.",
    ),
    About::planned(
        "ipv6",
        "Next-generation addresses",
        "IPv6: router advertisements, SLAAC, DHCPv6, prefix delegation, ULA",
        "The newer, longer addresses, handed out to each home network and guarded like the old ones.",
    ),
    About::planned(
        "software",
        "Software and updates",
        "OS package updates, missing programs, wick self-update",
        "Take the fixes safely, install what a chosen way needs, and have a way back.",
    ),
    About::planned(
        "backup",
        "Backup",
        "save, restore, factory reset",
        "Keep a copy of the settings, put it back, or wipe everything before giving the router away.",
    ),
    About::planned(
        "admin-access",
        "Admin access",
        "admin login, listen addresses, HTTPS, SSH, MCP tokens",
        "Only the owner may change the router: a strong password, and a page that answers only at home.",
    ),
];

/// Every job's id, built or planned.
pub fn all_ids() -> Vec<&'static str> {
    built().iter().map(|c| c.about().id).chain(PLANNED.iter().map(|a| a.id)).collect()
}

/// The declaration of a job's way, by ids (used to undo a plan recorded
/// before a restart).
pub fn find_way(job: &str, way: &str) -> Option<WayAbout> {
    built().iter().filter(|c| c.about().id == job).flat_map(Concept::ways).map(|w| w.about).find(|w| w.id == way)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_job_has_exactly_one_entry() {
        let mut ids = all_ids();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "no job is both built and planned, or listed twice");
        assert_eq!(count, 27);
    }

    #[test]
    fn every_built_job_has_its_guide_and_its_source_file() {
        for concept in built() {
            let about = concept.about();
            assert!(about.guide.len() > 200, "{} has a real guide chapter", about.id);
            let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
            assert!(std::path::Path::new(root).join(about.source).exists(), "{} names its own file", about.id);
            for way in concept.ways() {
                assert!(std::path::Path::new(root).join(way.about.source).exists(), "{} names its own file", way.about.id);
                assert_eq!(way.about.job, about.id, "{} belongs to {}", way.about.id, about.id);
            }
        }
    }

    #[test]
    fn every_field_has_a_heading_in_its_guide_so_its_help_can_link_there() {
        for concept in built() {
            let guide = concept.about().guide;
            for field in concept.fields() {
                assert!(
                    guide.contains(&format!("### {}\n", field.label)),
                    "{}: the guide needs a heading \"### {}\"",
                    concept.about().id,
                    field.label
                );
            }
        }
    }

    #[test]
    fn every_forms_keys_are_unique_job_and_way_together() {
        for concept in built() {
            let mut keys: Vec<String> = concept.fields().into_iter().map(|f| f.key).collect();
            let count = keys.len();
            keys.sort();
            keys.dedup();
            assert_eq!(keys.len(), count, "{}: a way's own field may not reuse a job's key", concept.about().id);
        }
    }

    #[test]
    fn every_way_rates_every_change_it_declares_with_a_reason() {
        for concept in built() {
            for way in concept.ways() {
                for change in way.about.changes {
                    assert!(
                        change.does.len() > 10,
                        "{} ({}): say what {} does to people",
                        way.about.job,
                        way.about.id,
                        change.allow.shown()
                    );
                }
            }
        }
    }

    #[test]
    fn a_recorded_way_can_be_found_again() {
        assert_eq!(find_way("wireless-network", "hostapd").map(|w| w.title), Some("hostapd"));
        assert_eq!(find_way("wireless-network", "nope"), None);
    }
}
