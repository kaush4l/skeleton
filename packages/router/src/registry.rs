//! The registry: the closed list of jobs this package has.
//!
//! Every job the router package knows is listed here, once: the built ones
//! with their ways ([`built`]), and the planned ones by name only
//! ([`PLANNED`]), so every layout can show every job, and a planned one can
//! say honestly that it is not built yet. All 27 are built, so `PLANNED` is
//! empty today. Adding a job means: write its folder under `jobs/`, add its
//! `concept()` to `built` (and take its line out of `PLANNED` if it had
//! one), and check the layouts (`docs/writing-a-job.md`, section 14, walks
//! through it).

use wick_core::{About, WayAbout};

use crate::concept::Concept;
use crate::jobs::time_server;
use crate::jobs::{
    access_rules, address_pool, address_sharing, admin_access, backup, blocklist, devices, diagnostics, door_forwarding, gatekeeper,
    guest_network, health_checks, home_network, hosting, ipv6, load_balancing, name_lookup, road_map, road_rules, schedules, software,
    system, traffic_shaping, tunnel, uplink, usage, wireless_network,
};

/// Every built job, each with its ways, in the order the overview lists them.
pub fn built() -> Vec<Concept> {
    vec![
        uplink::concept(),
        home_network::concept(),
        wireless_network::concept(),
        guest_network::concept(),
        ipv6::concept(),
        tunnel::concept(),
        address_pool::concept(),
        name_lookup::concept(),
        blocklist::concept(),
        hosting::concept(),
        road_map::concept(),
        road_rules::concept(),
        load_balancing::concept(),
        traffic_shaping::concept(),
        gatekeeper::concept(),
        door_forwarding::concept(),
        address_sharing::concept(),
        access_rules::concept(),
        devices::concept(),
        usage::concept(),
        diagnostics::concept(),
        health_checks::concept(),
        system::concept(),
        time_server::concept(),
        software::concept(),
        backup::concept(),
        schedules::concept(),
        admin_access::concept(),
    ]
}

/// Jobs that are planned but not written yet. Plain title first, expert
/// term beside it (the same words as `GLOSSARY.md`).
pub const PLANNED: &[About] = &[];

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

    /// The lists people edit most are drawn as rows, one input per word
    /// (docs/judging UI-07); the settings stay lines underneath.
    #[test]
    fn the_most_used_lists_are_drawn_as_rows() {
        let wanted = [("door-forwarding", "doors"), ("address-pool", "fixed"), ("access-rules", "rules"), ("schedules", "entries")];
        for (job, key) in wanted {
            let concept = built().into_iter().find(|c| c.about().id == job).unwrap_or_else(|| panic!("{job}"));
            let field = concept.fields().into_iter().find(|f| f.key == key).unwrap_or_else(|| panic!("{job} {key}"));
            assert!(field.columns.len() >= 3, "{job}'s {key} is drawn as rows");
        }
    }

    #[test]
    fn every_job_has_exactly_one_entry() {
        let mut ids = all_ids();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "no job is both built and planned, or listed twice");
        assert_eq!(count, 28);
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
