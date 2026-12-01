//! The CAKE way of traffic shaping: one `cake` queue each way.
//!
//! CAKE (Common Applications Kept Enhanced; Høiland-Jørgensen, Täht and
//! Morton, IEEE LANMAN 2018; tc-cake(8)) shapes to a rate, keeps each flow's
//! queue short (COBALT, a CoDel and BLUE mix), shares the line fairly
//! between hosts, and compensates the line's per-packet overhead itself.
//!
//! - Uploads: the uplink's root becomes
//!   `cake bandwidth <up>kbit overhead <bytes> <noatm|atm|ptm> nat dual-srchost`
//!   (`nat`: look up the home device behind address sharing, so fairness is
//!   per home device; `dual-srchost`: fair between those devices first).
//! - Downloads: the same on `wick-ifb` with `dual-dsthost ingress wash`
//!   (`ingress`: count packets that arrived, dropped or not; `wash`: clear
//!   the priority marks strangers set), and everything arriving on the
//!   uplink is redirected there.
//!
//! Needs the kernel's `sch_cake` module (and `ifb`, `act_mirred`,
//! `cls_matchall` for downloads), asked with `modinfo` before anything is
//! planned. It is the way adopted when the kernel has `sch_cake` and nothing
//! of wick's shapes yet. The steps (and their undo) are the job's
//! [`super::steps`]; this file only says how a CAKE queue is written.

use wick_core::{Allow, Answers, Change, Command, Look, Need, Plan, Problem, Thing, Way, WayAbout};

use super::{Direction, LinkLayer, Seen, Settings, Shape, TrafficShaping};
use crate::programs::{ip, tc};

/// The modules this way asks about: its queue, then the download path.
const MODULES: [&str; 4] = ["sch_cake", "ifb", "act_mirred", "cls_matchall"];

pub const WAY: WayAbout = WayAbout {
    job: "traffic-shaping",
    id: "cake",
    title: "CAKE",
    trade_off: "The best result with the fewest knobs: fair between home devices, and it counts each line type's overhead itself; it needs the kernel's sch_cake module.",
    reads: &[ip::READ_ROUTES_V4, tc::READ_QDISCS, tc::READ_MODULE],
    changes: &[
        Change::high(
            Allow::Program {
                program: "tc",
                args: &["qdisc", "replace", "dev", "*", "root", "handle", "77:", "cake", "bandwidth", "?", "overhead", "?", "?", "nat", "dual-srchost"],
            },
            "sets how fast uploads may leave through the uplink; a speed too low slows every device",
        ),
        Change::high(
            Allow::Program {
                program: "tc",
                args: &[
                    "qdisc", "replace", "dev", "wick-ifb", "root", "handle", "77:", "cake", "bandwidth", "?", "overhead", "?", "?", "nat", "dual-dsthost",
                    "ingress", "wash",
                ],
            },
            "sets how fast downloads may arrive; a speed too low slows every device",
        ),
        super::DEL_ROOT,
        super::ADD_INGRESS,
        super::ADD_REDIRECT,
        super::DEL_INGRESS,
        super::ADD_DEVICE,
        super::DEVICE_UP,
        super::DEL_DEVICE,
        super::WRITE_NOTE,
    ],
    needs: &[
        Need { thing: Thing::Program("tc"), why: "sets the queues", install: "apt install iproute2" },
        Need { thing: Thing::Program("modinfo"), why: "says whether the kernel has the queue modules", install: "apt install kmod" },
    ],
    source: file!(),
};

pub struct Cake;

impl Way<TrafficShaping> for Cake {
    type Own = ();
    type Facts = ();

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Look> {
        super::looks(&MODULES)
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, ()) {
        (super::see(answers, &MODULES, "cake"), ())
    }

    /// Wick's CAKE queue is on the uplink; or nothing of wick's shapes yet
    /// and the kernel has `sch_cake`, so this is the way to use.
    fn in_use(&self, seen: &Seen, _facts: &()) -> bool {
        seen.ours || (!seen.wick_root && !seen.ingress_device && seen.has_module("sch_cake") == Some(true))
    }

    fn adopt(&self, seen: &Seen, _facts: &()) -> (Settings, ()) {
        (super::adopt(seen), ())
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Vec<Problem> {
        super::check_queues(new, seen, &MODULES[..1], "CAKE")
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Plan {
        Plan::new(super::steps(new, seen, build))
    }
}

/// One CAKE queue on `dev`. Every value is a checked number or a fixed word.
fn build(dev: &str, shape: &Shape, direction: Direction) -> Vec<Command> {
    let bandwidth = format!("{}kbit", shape.kbit);
    let overhead = shape.overhead.to_string();
    let link = match shape.link {
        LinkLayer::Ethernet => "noatm",
        LinkLayer::Atm => "atm",
        LinkLayer::Ptm => "ptm",
    };
    let mut args = vec![
        "qdisc",
        "replace",
        "dev",
        dev,
        "root",
        "handle",
        tc::OUR_HANDLE,
        "cake",
        "bandwidth",
        &bandwidth,
        "overhead",
        &overhead,
        link,
        "nat",
    ];
    match direction {
        Direction::Upload => args.push("dual-srchost"),
        Direction::Download => args.extend(["dual-dsthost", "ingress", "wash"]),
    }
    vec![Command::program("tc", &args)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Answer, Impact, Proposal};

    /// The board's recordings, with `modinfo` answered (synthetic: the
    /// board's modules were not recorded) and, when `shaped`, wick's CAKE
    /// queues and note in place.
    fn board(shaped: bool) -> Concept {
        let sim = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::Command { program, args } if program == "modinfo" => {
                Answer::Text(format!("/lib/modules/6.8.0/kernel/net/sched/{}.ko.zst\n", args[2]))
            }
            _ if shaped && look == &tc::qdiscs() => Answer::Text(SHAPED.into()),
            Look::File { path } if shaped && path == super::super::APPLIED_FILE => Answer::Text(NOTE.into()),
            _ => sim.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| sim.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        concept
    }

    // Synthetic: tc's list once wick shaped both ways on the board's uplink.
    const SHAPED: &str = "[{\"kind\":\"cake\",\"handle\":\"77:\",\"dev\":\"wlx020000000a90\",\"root\":true,\"options\":{}},{\"kind\":\"ingress\",\"handle\":\"ffff:\",\"dev\":\"wlx020000000a90\",\"parent\":\"ffff:fff1\",\"options\":{}},{\"kind\":\"cake\",\"handle\":\"77:\",\"dev\":\"wick-ifb\",\"root\":true,\"options\":{}}]";
    const NOTE: &str = "uplink=wlx020000000a90\nupload_kbit=9000\ndownload_kbit=45000\noverhead=0\nlink=ethernet\n";

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    fn shown(commands: &[Command]) -> Vec<String> {
        commands.iter().map(Command::shown).collect()
    }

    #[test]
    fn with_sch_cake_and_nothing_shaped_this_way_is_adopted_and_off() {
        let concept = board(false);
        assert_eq!(concept.way().map(|w| w.id), Some("cake"));
        assert!(concept.settings().contains("\"download_kbit\": 0"));
        let page = concept.page().labels().join("\n");
        assert!(page.contains("wlx020000000a90") && page.contains("noqueue") && page.contains("off"));
    }

    #[test]
    fn shaping_both_ways_sets_the_upload_then_redirects_downloads_with_exact_undo() {
        let proposal = propose(&board(false), &[("upload_kbit", "9000"), ("download_kbit", "45000")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let steps = &proposal.plan().steps;
        assert_eq!(
            shown(&steps[0].commands),
            ["tc qdisc replace dev wlx020000000a90 root handle 77: cake bandwidth 9000kbit overhead 0 noatm nat dual-srchost"]
        );
        assert_eq!(shown(&steps[0].undo), ["tc qdisc del dev wlx020000000a90 root"], "undo gives back the kernel's own queue");
        let download = shown(&steps[1].commands);
        assert_eq!(
            download[..5],
            [
                "ip link add name wick-ifb type ifb",
                "ip link set dev wick-ifb up",
                "tc qdisc replace dev wick-ifb root handle 77: cake bandwidth 45000kbit overhead 0 noatm nat dual-dsthost ingress wash",
                "tc qdisc add dev wlx020000000a90 handle ffff: ingress",
                "tc filter add dev wlx020000000a90 parent ffff: protocol all prio 10 matchall action mirred egress redirect dev wick-ifb",
            ]
        );
        assert!(download[5].starts_with("write /var/lib/wick-traffic-shaping/applied:"));
        assert_eq!(shown(&steps[1].undo), ["tc qdisc del dev wlx020000000a90 ingress", "ip link del dev wick-ifb"]);
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn a_new_speed_changes_the_queue_and_undo_puts_the_old_speed_back() {
        let concept = board(true);
        assert!(concept.settings().contains("\"upload_kbit\": 9000"), "what runs is adopted");
        let proposal = propose(&concept, &[("upload_kbit", "8000")]);
        let step = &proposal.plan().steps[0];
        assert!(shown(&step.commands)[0].contains("bandwidth 8000kbit"));
        assert!(shown(&step.undo)[0].contains("bandwidth 9000kbit"));
        assert_eq!(proposal.plan().steps.len(), 1);
    }

    #[test]
    fn turning_shaping_off_removes_everything_and_undo_rebuilds_it() {
        let proposal = propose(&board(true), &[("upload_kbit", "0"), ("download_kbit", "0")]);
        let steps = &proposal.plan().steps;
        assert_eq!(shown(&steps[0].commands), ["tc qdisc del dev wlx020000000a90 root"]);
        assert_eq!(shown(&steps[1].commands)[..2], ["tc qdisc del dev wlx020000000a90 ingress", "ip link del dev wick-ifb"]);
        assert!(shown(&steps[1].undo).iter().any(|c| c.contains("redirect dev wick-ifb")));
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        assert!(propose(&board(true), &[("upload_kbit", "9000")]).plan().is_empty());
        assert!(propose(&board(false), &[("upload_kbit", "0")]).plan().is_empty());
    }

    #[test]
    fn without_knowing_the_modules_nothing_is_planned() {
        let sim = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| sim.has(thing));
        concept.adopt(&mut |way, look| sim.look(way, look));
        concept.look(&mut |way, look| sim.look(way, look));
        let proposal = propose(&concept, &[("upload_kbit", "9000")]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("Could not tell whether the kernel has the sch_cake module")));
    }

    #[test]
    fn the_atm_line_type_and_overhead_reach_cake() {
        let shape = Shape { kbit: 900, overhead: 44, link: LinkLayer::Atm };
        assert_eq!(
            shown(&build("ppp0", &shape, Direction::Upload)),
            ["tc qdisc replace dev ppp0 root handle 77: cake bandwidth 900kbit overhead 44 atm nat dual-srchost"]
        );
    }
}
