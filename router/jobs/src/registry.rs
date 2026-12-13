//! The registry: the closed list of jobs this package has.
//!
//! Every job the router package knows is listed here, once: the built ones
//! with their ways ([`built`]), and the planned ones by name only
//! ([`PLANNED`]), so every layout can show every job, and a planned one can
//! say honestly that it is not built yet. Every job is built today, so
//! `PLANNED` is empty. Adding a job means: write its folder under `jobs/`, add its
//! `concept()` to `built` (and take its line out of `PLANNED` if it had
//! one), and check the layouts (`docs/writing-a-job.md`, section 14, walks
//! through it).

use wick_core::{About, WayAbout};

use crate::concept::Concept;
use crate::jobs::board;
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
        board::concept(),
        time_server::concept(),
        software::concept(),
        backup::concept(),
        schedules::concept(),
        admin_access::concept(),
    ]
}

/// One built job by its id, built alone (research RQ-L2): a look's copy
/// and the form a plan would leave need one job, not all of them. A test
/// keeps this the same list as [`built`].
pub fn one(id: &str) -> Option<Concept> {
    let make: fn() -> Concept = match id {
        "uplink" => uplink::concept,
        "home-network" => home_network::concept,
        "wireless-network" => wireless_network::concept,
        "guest-network" => guest_network::concept,
        "ipv6" => ipv6::concept,
        "tunnel" => tunnel::concept,
        "address-pool" => address_pool::concept,
        "name-lookup" => name_lookup::concept,
        "blocklist" => blocklist::concept,
        "hosting" => hosting::concept,
        "road-map" => road_map::concept,
        "road-rules" => road_rules::concept,
        "load-balancing" => load_balancing::concept,
        "traffic-shaping" => traffic_shaping::concept,
        "gatekeeper" => gatekeeper::concept,
        "door-forwarding" => door_forwarding::concept,
        "address-sharing" => address_sharing::concept,
        "access-rules" => access_rules::concept,
        "devices" => devices::concept,
        "usage" => usage::concept,
        "diagnostics" => diagnostics::concept,
        "health-checks" => health_checks::concept,
        "system" => system::concept,
        "board" => board::concept,
        "time-server" => time_server::concept,
        "software" => software::concept,
        "backup" => backup::concept,
        "schedules" => schedules::concept,
        "admin-access" => admin_access::concept,
        _ => return None,
    };
    Some(make())
}

/// Jobs that are planned but not written yet. Plain title first, expert
/// term beside it (the same words as `GLOSSARY.md`).
pub const PLANNED: &[About] = &[];

/// A small command a job gives wickd: `wickd <name> <words>...`, run as a
/// look or a plan step in a process of its own, so what it reads never
/// sits in wickd's memory. The server knows none by name (round-3 CD3-11);
/// it runs whichever this table lists.
pub type JobCommand = fn(&[String]) -> Result<String, String>;

/// Every job's commands, by name.
pub const JOB_COMMANDS: &[(&str, JobCommand)] = &[
    // The blocklist's look and its build (round-4 S-1).
    ("blocklist-summary", crate::jobs::blocklist::build::summary_command),
    ("blocklist-build", crate::jobs::blocklist::build::build_command),
];

/// Run one of [`JOB_COMMANDS`]: `words` is its name, then its words. What it
/// did, to print.
pub fn run_job_command(words: &[String]) -> Result<String, String> {
    let (name, rest) = words.split_first().ok_or("No command was named.")?;
    let (_, run) = JOB_COMMANDS.iter().find(|(known, _)| known == name).ok_or_else(|| format!("wickd has no command \"{name}\"."))?;
    run(rest)
}

/// Where a job's command reads and writes its files: the disk on the
/// board. The simulated machine gives its own, kept in memory, so what a
/// plan wrote is what the command reads (round-5 UI-21).
pub use crate::jobs::blocklist::build::Files as JobFiles;

/// Run one of [`JOB_COMMANDS`] on files the caller keeps, as the simulated
/// machine does: the same code the command runs on the disk. `None` when
/// no job has that command.
pub fn run_job_command_on(words: &[String], files: &dyn JobFiles) -> Option<Result<String, String>> {
    use crate::jobs::blocklist::build::{self, Mode};
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let did = match words.as_slice() {
        ["blocklist-summary", own @ ..] => {
            return Some(Ok(build::summary(files, &own.iter().map(|id| id.to_string()).collect::<Vec<_>>())))
        }
        ["blocklist-build", "exact" | build::EXACT_FEWER] => build::build(Mode::Exact, files),
        ["blocklist-build", "wildcard"] => build::build(Mode::Wildcard, files),
        ["blocklist-build", "restore-exact"] => build::restore(Mode::Exact, files),
        ["blocklist-build", "restore-wildcard"] => build::restore(Mode::Wildcard, files),
        _ => return None,
    };
    Some(did.map(|said| format!("{said}\n")))
}

/// What a group of jobs looks after, for the concepts page (`/concepts`):
/// a place on that page, a plain name, one sentence on what the area is
/// for, and its jobs by id, in the order a person meets them. Every built
/// job is in exactly one area (a test says so); a job no area names is
/// still listed, last, under "Not sorted yet".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    /// The page anchor: `area-internet`.
    pub anchor: &'static str,
    pub name: &'static str,
    pub says: &'static str,
    pub jobs: &'static [&'static str],
}

/// The areas, in the order the concepts page lists them.
pub const AREAS: &[Area] = &[
    Area {
        anchor: "area-internet",
        name: "Internet",
        says: "The road out: the connection to the internet, the roads traffic takes, sharing one address, a private tunnel.",
        jobs: &["uplink", "address-sharing", "road-map", "road-rules", "tunnel"],
    },
    Area {
        anchor: "area-home",
        name: "Home network",
        says: "The network inside the home: the bridge, the addresses it hands out, a network for guests, and IPv6.",
        jobs: &["home-network", "address-pool", "guest-network", "ipv6"],
    },
    Area { anchor: "area-wifi", name: "Wi-Fi", says: "The radio network phones and laptops join.", jobs: &["wireless-network"] },
    Area {
        anchor: "area-safety",
        name: "Safety",
        says: "What may come in and go out, which devices may use the internet, ads and trackers kept away, and who may change the router.",
        jobs: &["gatekeeper", "door-forwarding", "access-rules", "blocklist", "admin-access"],
    },
    Area {
        anchor: "area-names",
        name: "Names",
        says: "Turning names into addresses, and names for services at home.",
        jobs: &["name-lookup", "hosting"],
    },
    Area {
        anchor: "area-speed",
        name: "Speed",
        says: "Keeping the line quick for everyone, and using two connections at once.",
        jobs: &["traffic-shaping", "load-balancing"],
    },
    Area {
        anchor: "area-watching",
        name: "Watching",
        says: "Who is connected, how much each used, where a connection breaks, and whether everything still works.",
        jobs: &["devices", "usage", "diagnostics", "health-checks"],
    },
    Area {
        anchor: "area-router",
        name: "The router itself",
        says: "Its name, clock and logs, the time it serves, its software, a copy of its settings, and timed changes.",
        jobs: &["system", "board", "time-server", "software", "backup", "schedules"],
    },
];

/// One area of the Control view (`/control`): its anchor and name, the
/// jobs a person sets first, then the rest, folded under "Advanced".
/// Every built job is in exactly one (a test says so). The server adds
/// the places that are not a job's page (what waits, backups, the import).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlArea {
    pub anchor: &'static str,
    pub name: &'static str,
    pub basic: &'static [&'static str],
    pub advanced: &'static [&'static str],
}

/// The Control view's areas, in the order it lists them.
pub const CONTROL_AREAS: &[ControlArea] = &[
    ControlArea {
        anchor: "internet",
        name: "Internet",
        basic: &["uplink", "health-checks"],
        advanced: &["load-balancing", "ipv6", "tunnel", "traffic-shaping", "road-map", "road-rules", "address-sharing"],
    },
    ControlArea {
        anchor: "home",
        name: "Home network",
        basic: &["wireless-network", "home-network", "guest-network"],
        advanced: &["address-pool", "name-lookup", "door-forwarding", "hosting", "time-server"],
    },
    ControlArea { anchor: "privacy", name: "Privacy & ad block", basic: &["blocklist"], advanced: &["gatekeeper"] },
    ControlArea { anchor: "devices", name: "Devices", basic: &["devices", "access-rules", "usage"], advanced: &["schedules"] },
    ControlArea {
        anchor: "router",
        name: "System",
        basic: &["backup", "admin-access"],
        advanced: &["system", "software", "diagnostics", "board"],
    },
];

/// The jobs whose page shows who is at home: the device list, and each
/// device's usage (decision A99, docs/standard.md D-10). An agent's token
/// sees them only with the owner's word (`server/src/mcp.rs`, K-1).
pub const SHOWS_PEOPLE: &[&str] = &["devices", "usage"];

/// Every job's id, built or planned.
pub fn all_ids() -> Vec<&'static str> {
    built().iter().map(|c| c.about().id).chain(PLANNED.iter().map(|a| a.id)).collect()
}

/// The declaration of a job's way, by ids (used to undo a plan recorded
/// before a restart).
pub fn find_way(job: &str, way: &str) -> Option<WayAbout> {
    built().iter().filter(|c| c.about().id == job).flat_map(Concept::ways).map(|w| w.about).find(|w| w.id == way)
}

/// The job whose page asked for a picture with this mark (`picture-<name>`),
/// if a job draws it: wickd hands that job's settings and way to
/// [`picture`].
pub fn picture_job(name: &str) -> Option<&'static str> {
    use crate::jobs::wireless_network::{pictures, ABOUT};
    name.starts_with(pictures::PREFIX).then_some(ABOUT.id)
}

/// A picture a job's page asked for with a mark, drawn by wickd after the
/// page for the logged-in owner (architecture A151): the job
/// [`picture_job`] names draws it from the text of its settings file and
/// what `ask` answers as its `way` (what the machine said lately). `None`:
/// no job draws it, or there is nothing to draw.
pub fn picture(name: &str, settings: &str, way: &WayAbout, ask: &mut crate::concept::Ask) -> Option<String> {
    use crate::jobs::wireless_network::pictures;
    name.starts_with(pictures::PREFIX).then(|| pictures::draw(name, settings, way, ask)).flatten()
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

    /// Every number a job measures has a key of its own in that job, a
    /// plain name and an expert term (the metrics card and MCP show all
    /// three), whatever the board answered.
    #[test]
    fn every_jobs_numbers_are_named_twice_and_keyed_once() {
        for concept in built() {
            let id = concept.about().id;
            let metrics = crate::simulated::test_board::adopted(concept).metrics();
            let mut keys: Vec<&str> = metrics.iter().map(|m| m.id.as_str()).collect();
            let count = keys.len();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(keys.len(), count, "{id}: two numbers share a key");
            for metric in &metrics {
                assert!(!metric.plain.is_empty() && !metric.term.is_empty(), "{id}: {} needs both names", metric.id);
                assert!(
                    metric.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                    "{id}: {} is a plain key",
                    metric.id
                );
            }
        }
    }

    #[test]
    fn every_built_job_is_in_exactly_one_area() {
        let known = all_ids();
        for id in &known {
            let areas: Vec<&str> = AREAS.iter().filter(|a| a.jobs.contains(id)).map(|a| a.name).collect();
            assert_eq!(areas.len(), 1, "place {id} in one area of registry::AREAS (it is in {areas:?})");
        }
        for id in built().iter().map(|c| c.about().id) {
            let areas = CONTROL_AREAS.iter().filter(|a| a.basic.contains(&id) || a.advanced.contains(&id)).count();
            assert_eq!(areas, 1, "place {id} in one area of registry::CONTROL_AREAS");
        }
        for id in AREAS.iter().flat_map(|a| a.jobs.iter()) {
            assert!(known.contains(id), "{id} is in an area but is not a job");
        }
    }

    #[test]
    fn every_job_has_exactly_one_entry() {
        let mut ids = all_ids();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "no job is both built and planned, or listed twice");
        assert_eq!(count, 29);
    }

    /// "Jobs never import jobs" (architecture A33, round-3 CD3-02): what one
    /// job leaves for another is named once in `programs/` or a shared
    /// module (`net.rs`, `firewall.rs`), never in the other job. This reads
    /// every job's code up to its tests and fails on a path into another
    /// job. The one job that reaches the registry is pinned with why; the
    /// list can only shrink.
    #[test]
    fn no_job_imports_another_job_in_its_production_code() {
        let jobs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/jobs");
        // Each reads the list of jobs (never another job's settings); all
        // three are open in the integration record: the catalogue could be
        // handed in through the job instead.
        let reaches_the_registry: &[(&str, &str)] = &[
            (
                "backup",
                "a backup is every other job's settings: it lists the jobs, their secret settings and defaults, and checks a restored file by loading it into a fresh copy of its job",
            ),
            ("schedules", "a timetable line names the job it changes, checked against the jobs built and planned"),
            ("software", "an upgrade lists the packages every way of every job needs"),
        ];
        let mut found = Vec::new();
        let mut folders: Vec<_> = std::fs::read_dir(&jobs).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        folders.retain(|p| p.is_dir());
        assert!(folders.len() >= 28, "every job folder is read: {}", folders.len());
        for folder in folders {
            let job = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            for file in std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|e| e.path()) {
                let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if !name.ends_with(".rs") || name.ends_with("tests.rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                let may_reach_the_registry = reaches_the_registry.iter().any(|(j, _)| *j == job);
                found.extend(reaches_of(&job, &name, &text, may_reach_the_registry));
            }
        }
        assert!(
            found.is_empty(),
            "a job imports another job; name the shared thing in programs/ or a shared module:\n{}",
            found.join("\n")
        );
    }

    /// The lines of a job's file outside its tests and comments, to the
    /// end of the file (K-84): each item behind `#[cfg(test)]` is left out,
    /// a `mod x;` as one line and an inline module to its closing brace, and
    /// the lines after it are read again. Braces are counted plainly, so a
    /// lone brace in a test's string could end the module early: that reads
    /// test lines as code and fails loudly, never hides code.
    fn production_code(text: &str) -> Vec<&str> {
        let mut kept = Vec::new();
        let mut depth = 0usize;
        let mut in_test = false;
        for line in text.lines().map(str::trim).filter(|l| !l.starts_with("//")) {
            if line.starts_with("#[cfg(test)]") {
                in_test = true;
            }
            if !in_test {
                kept.push(line);
                continue;
            }
            depth += line.matches('{').count();
            depth = depth.saturating_sub(line.matches('}').count());
            let item_ended = depth == 0 && (line.ends_with('}') || line.ends_with(';'));
            in_test = !item_ended;
        }
        kept
    }

    /// Each line of one job's file that reaches into another job, or into
    /// the registry when the job may not: `job/file reaches other: line`.
    fn reaches_of(job: &str, name: &str, text: &str, may_reach_the_registry: bool) -> Vec<String> {
        let mut found = Vec::new();
        for line in production_code(text) {
            for path in ["crate::jobs::", "super::super::"] {
                for rest in line.split(path).skip(1) {
                    let other: String = rest.chars().take_while(|c| c.is_ascii_lowercase() || *c == '_').collect();
                    if !other.is_empty() && other != job {
                        found.push(format!("{job}/{name} reaches {other}: {line}"));
                    }
                }
            }
            if line.contains("crate::registry::") && !may_reach_the_registry {
                found.push(format!("{job}/{name} reaches the registry: {line}"));
            }
        }
        found
    }

    /// K-84: a test module above the code (inline, or `mod x;`) hides none
    /// of the code below it, and the test module's own lines are not read.
    #[test]
    fn an_import_below_a_test_module_is_seen() {
        let text = "use super::Settings;\n#[cfg(test)]\nmod handover_tests;\n#[cfg(test)]\nmod tests {\n    use crate::jobs::tunnel::Seen;\n    fn f() { if a { b(); } }\n}\n\nuse crate::jobs::uplink::Settings;\nuse crate::registry::AREAS;\n";
        let found = reaches_of("address_pool", "mod.rs", text, false);
        assert_eq!(
            found,
            vec![
                "address_pool/mod.rs reaches uplink: use crate::jobs::uplink::Settings;".to_string(),
                "address_pool/mod.rs reaches the registry: use crate::registry::AREAS;".to_string(),
            ]
        );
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
    fn every_built_job_can_be_built_alone_by_its_id() {
        for concept in built() {
            let about = concept.about();
            assert_eq!(one(about.id).map(|c| c.about()), Some(about), "{}", about.id);
        }
        assert!(one("no-such-job").is_none());
    }

    #[test]
    fn a_recorded_way_can_be_found_again() {
        assert_eq!(find_way("wireless-network", "hostapd").map(|w| w.title), Some("hostapd"));
        assert_eq!(find_way("wireless-network", "nope"), None);
    }
}
