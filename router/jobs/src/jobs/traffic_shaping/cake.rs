//! The CAKE way of traffic shaping: one `cake` queue each way.
//!
//! CAKE (Common Applications Kept Enhanced; Høiland-Jørgensen, Täht and
//! Morton, IEEE LANMAN 2018; tc-cake(8)) shapes to a rate, keeps each flow's
//! queue short (COBALT, a CoDel and BLUE mix), shares the line fairly
//! between hosts, and compensates the line's per-packet overhead itself.
//!
//! - Uploads: the uplink's root becomes
//!   `cake bandwidth <up>kbit overhead <bytes> mpu <bytes> <noatm|atm|ptm> nat dual-srchost`
//!   (`nat`: look up the home device behind address sharing, so fairness is
//!   per home device; `dual-srchost`: fair between those devices first).
//! - Downloads: the same on `wick-ifb` with `dual-dsthost ingress wash`
//!   (`ingress`: count packets that arrived, dropped or not; `wash`: clear
//!   the priority marks strangers set), and everything arriving on the
//!   uplink is redirected there.
//!
//! Its own setting, "Priority classes" (parity.md 3.3 row 71): CAKE sorts traffic into
//! tins by the DSCP field (tc-cake(8)): `besteffort` one tin, `diffserv3`
//! (CAKE's default when no word is given) three, `diffserv4` four (Bulk,
//! Best Effort, Video, Voice), the one a fresh start chooses. The job's
//! priority rules set DSCP for it to read.
//!
//! Needs the kernel's `sch_cake` module (and `ifb`, `act_mirred`,
//! `cls_matchall` for downloads), asked with `modinfo` before anything is
//! planned. It is the way adopted when the kernel has `sch_cake` and nothing
//! of wick's shapes yet. The steps (and their undo) are the job's
//! [`super::steps`]; this file only says how a CAKE queue is written.

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answers, Change, Changes, Choice, Command, Field, FieldKind, Look, Plan, Problem, Way, WayAbout};

use super::{table, Direction, LinkLayer, Seen, Settings, Shape, TrafficShaping};
use crate::programs::nft::{self, TableState};
use crate::programs::{self, tc};

/// CAKE's priority classes (its "tins").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tins {
    /// One class: `besteffort`.
    One,
    /// Three: CAKE's own default (no word on the command line), so
    /// settings kept before this setting existed keep what ran.
    #[default]
    Three,
    /// Four: `diffserv4`, Bulk, Best Effort, Video, Voice.
    Four,
}

impl Tins {
    /// The word on tc's command line, or `None` for CAKE's default.
    pub fn word(self) -> Option<&'static str> {
        match self {
            Tins::One => Some("besteffort"),
            Tins::Three => None,
            Tins::Four => Some("diffserv4"),
        }
    }

    fn choice(self) -> &'static str {
        match self {
            Tins::One => "one",
            Tins::Three => "three",
            Tins::Four => "four",
        }
    }
}

/// The CAKE way's own settings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    #[serde(default)]
    pub tins: Tins,
}

/// The modules this way asks about: its queue, then the download path.
const MODULES: [&str; 4] = ["sch_cake", "ifb", "act_mirred", "cls_matchall"];

/// A CAKE queue's words after its device: the rate, the line's overhead,
/// its smallest packet and its framing, then `nat` (tc-cake(8)).
const QUEUE_WORDS: [&str; 12] = ["root", "handle", "77:", "cake", "bandwidth", "?", "overhead", "?", "mpu", "?", "?", "nat"];
/// The upload queue: on the uplink, fair between home devices.
const UPLOAD_WORDS: [&str; 4 + QUEUE_WORDS.len() + 1] =
    programs::join(&[&["qdisc", "replace", "dev", "*"], &QUEUE_WORDS, &["dual-srchost"]]);
/// The download queue: on wick-ifb, fair between home devices, counting
/// what arrived and clearing strangers' marks.
const DOWNLOAD_WORDS: [&str; 4 + QUEUE_WORDS.len() + 3] =
    programs::join(&[&["qdisc", "replace", "dev", "wick-ifb"], &QUEUE_WORDS, &["dual-dsthost", "ingress", "wash"]]);

/// CAKE on the uplink, with CAKE's own priority classes.
const UPLOAD_QUEUE: Change = Change::high(
    Allow::Program { program: "tc", args: &UPLOAD_WORDS },
    "sets how fast uploads may leave through the uplink; a speed too low slows every device",
);
/// CAKE on wick-ifb, with CAKE's own priority classes.
const DOWNLOAD_QUEUE: Change = Change::high(
    Allow::Program { program: "tc", args: &DOWNLOAD_WORDS },
    "sets how fast downloads may arrive; a speed too low slows every device",
);
/// CAKE on the uplink, with the classes the owner chose.
const UPLOAD_QUEUE_CLASSES: Change = Change::high(
    Allow::Program { program: "tc", args: &programs::join::<&str, { UPLOAD_WORDS.len() + 1 }>(&[&UPLOAD_WORDS, &["*"]]) },
    "sets how fast uploads may leave, and how many priority classes they are sorted into",
);
/// CAKE on wick-ifb, with the classes the owner chose.
const DOWNLOAD_QUEUE_CLASSES: Change = Change::high(
    Allow::Program { program: "tc", args: &programs::join::<&str, { DOWNLOAD_WORDS.len() + 1 }>(&[&DOWNLOAD_WORDS, &["*"]]) },
    "sets how fast downloads may arrive, and how many priority classes they are sorted into",
);

/// This way's own queues, then what both ways change.
const CHANGES: [Change; 4 + super::CHANGES.len()] =
    programs::join(&[&[UPLOAD_QUEUE, DOWNLOAD_QUEUE, UPLOAD_QUEUE_CLASSES, DOWNLOAD_QUEUE_CLASSES], &super::CHANGES]);

pub const WAY: WayAbout = WayAbout {
    job: "traffic-shaping",
    id: "cake",
    title: "CAKE",
    trade_off: "The best result with the fewest knobs: fair between home devices, and it counts each line type's overhead itself; it needs the kernel's sch_cake module.",
    reads: super::READS,
    changes: &CHANGES,
    needs: super::NEEDS,
    source: file!(),
};

pub struct Cake;

impl Way<TrafficShaping> for Cake {
    type Own = Own;
    type Facts = TableState;
    const HANDOVER: bool = true;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &Own, _seen: &Seen, _facts: &TableState) -> Vec<Look> {
        let mut looks = super::looks(&MODULES);
        looks.extend(nft::table_looks(&table::TABLE));
        looks
    }

    fn see(&self, _settings: &Settings, _own: &Own, answers: &Answers) -> (Seen, TableState) {
        let mut seen = super::see(answers, &MODULES, "cake");
        let facts = nft::see_table(&table::TABLE, answers);
        seen.table_loaded = facts.running();
        (seen, facts)
    }

    /// Wick's CAKE queue is on the uplink: a positive claim from its own
    /// queue (A32). Whether the kernel has CAKE is this way's check.
    fn in_use(&self, seen: &Seen, _facts: &TableState) -> bool {
        seen.ours
    }

    /// What runs, and its classes; a fresh start chooses four (diffserv4).
    /// Unless the kernel says it has no `sch_cake`: then the other way is
    /// adopted on a first start (a claim about this way's own module).
    fn runs_here(&self, seen: &Seen, _facts: &TableState) -> bool {
        seen.has_module("sch_cake") != Some(false)
    }

    fn adopt(&self, seen: &Seen, _facts: &TableState) -> (Settings, Own) {
        let applied = seen.applied.and_then(|a| a.upload.or(a.download));
        let tins = match applied.map(|shape| shape.classes) {
            None => Tins::Four,
            Some(Some("besteffort")) => Tins::One,
            Some(Some("diffserv4")) => Tins::Four,
            Some(_) => Tins::Three,
        };
        (super::adopt(seen), Own { tins })
    }

    fn fields(&self, own: &Own) -> Vec<Field> {
        vec![Field::new(
            "priority_classes",
            "Priority classes",
            "CAKE tins: besteffort, diffserv3, diffserv4 (tc-cake(8))",
            "How many queues CAKE sorts traffic into by its priority label: four puts calls and video before downloads and bulk last.",
            FieldKind::Choice {
                options: vec![
                    Choice::new("four", "Four: bulk, normal, video, voice"),
                    Choice::new("three", "Three: bulk, normal, voice"),
                    Choice::new("one", "One: no classes"),
                ],
            },
            own.tins.choice(),
        )]
    }

    fn take(&self, own: &mut Own, changes: &Changes) -> Vec<Problem> {
        own.tins = match changes.get("priority_classes") {
            Some("one") => Tins::One,
            Some("three") => Tins::Three,
            Some("four") => Tins::Four,
            _ => own.tins,
        };
        Vec::new()
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &Own, seen: &Seen, facts: &TableState) -> Vec<Problem> {
        let mut problems = super::check_queues(new, seen, &MODULES[..1], "CAKE");
        problems.extend(table::problems(new, facts));
        problems
    }

    fn plan(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &TableState) -> Plan {
        let mut steps = super::steps(new, seen, build, own.tins.word());
        steps.extend(table::steps(new, facts));
        Plan::new(steps)
    }

    /// Hand the job to HTB: CAKE's queues off, undone exactly.
    fn stop(&self, settings: &Settings, own: &Own, seen: &Seen, _facts: &TableState) -> Vec<wick_core::Step> {
        super::stop_steps(settings, seen, build, own.tins.word())
    }

    /// Take the job from HTB: CAKE's queues on, as if none were there.
    fn start(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &TableState) -> Result<Plan, Vec<Problem>> {
        let mut steps = super::start_steps(new, seen, build, own.tins.word());
        steps.extend(table::steps(new, facts));
        Ok(Plan::new(steps))
    }
}

/// What every packet costs on the line beyond what Linux counts, when the
/// owner leaves it at 0: the line type's usual, by tc-cake(8)'s own keywords,
/// never 0, which would count every packet short (round-3 judging, NW3-17;
/// NET-28). Ethernet: `ethernet`, 38 bytes (header, preamble, gap and
/// checksum).
pub const ETHERNET_OVERHEAD: u32 = 38;
/// ATM (ADSL): `conservative`, 48 bytes, more than any ADSL encapsulation
/// the page lists (`ipoa-vcmux` 8 to `pppoe-llcsnap` 40), so a line whose
/// encapsulation nobody typed is never counted short; a few bytes too many
/// cost a little speed, too few move the queue back into the modem.
pub const ATM_OVERHEAD: u32 = 48;
/// PTM (VDSL2): `pppoe-ptm`, 30 bytes, the larger of its two keywords
/// (`bridged-ptm` is 22).
pub const PTM_OVERHEAD: u32 = 30;
/// The smallest packet an Ethernet line carries, counted with its overhead:
/// `ethernet`'s `mpu 84` (a 64-byte frame, preamble and gap). The ATM and
/// PTM keywords set none, so those lines say 0; it is always written, so a
/// queue replaced on a line whose type changed keeps no old minimum.
pub const ETHERNET_SMALLEST: u32 = 84;

pub(super) fn cake_overhead(shape: &Shape) -> u32 {
    match (shape.overhead, shape.link) {
        (0, LinkLayer::Ethernet) => ETHERNET_OVERHEAD,
        (0, LinkLayer::Atm) => ATM_OVERHEAD,
        (0, LinkLayer::Ptm) => PTM_OVERHEAD,
        (owners, _) => owners,
    }
}

/// CAKE's `mpu`: the smallest packet the line carries.
pub(super) fn smallest_packet(link: LinkLayer) -> u32 {
    match link {
        LinkLayer::Ethernet => ETHERNET_SMALLEST,
        LinkLayer::Atm | LinkLayer::Ptm => 0,
    }
}

/// One CAKE queue on `dev`. Every value is a checked number or a fixed word.
fn build(dev: &str, shape: &Shape, direction: Direction) -> Vec<Command> {
    let bandwidth = format!("{}kbit", shape.kbit);
    let overhead = cake_overhead(shape).to_string();
    let link = match shape.link {
        LinkLayer::Ethernet => "noatm",
        LinkLayer::Atm => "atm",
        LinkLayer::Ptm => "ptm",
    };
    let mpu = smallest_packet(shape.link).to_string();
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
        "mpu",
        &mpu,
        link,
        "nat",
    ];
    match direction {
        Direction::Upload => args.push("dual-srchost"),
        Direction::Download => args.extend(["dual-dsthost", "ingress", "wash"]),
    }
    args.extend(shape.classes);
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
    fn cakes_queues_hand_over_to_htb_in_one_plan_cake_off_then_htb_on_with_exact_undo() {
        let proposal = propose(&board(true), &[("way", "htb-fq-codel")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(proposal.way().map(|w| w.id), Some("htb-fq-codel"));
        let ways: Vec<Option<&str>> = proposal.plan().steps.iter().map(|s| s.way().map(|w| w.id)).collect();
        assert_eq!(ways, [Some("cake"), Some("cake"), None, None], "CAKE's queues come off as its way, then HTB's go on");
        let off: Vec<String> = proposal.plan().steps[..2].iter().flat_map(|s| shown(&s.commands)).collect();
        assert!(off.contains(&"tc qdisc del dev wlx020000000a90 root".to_string()), "{off:?}");
        let on = shown(&proposal.plan().steps[2].commands);
        assert!(on[0].contains("htb default 1") && on.iter().any(|c| c.contains("rate 9000kbit")), "{on:?}");
        let download = shown(&proposal.plan().steps[3].commands);
        assert_eq!(download[0], "ip link add name wick-ifb type ifb", "HTB makes the ingress device CAKE's stop removed: {download:?}");
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn a_kernel_without_cake_starts_on_htb_and_each_way_claims_only_its_own_queue() {
        let sim = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::Command { program, args } if program == "modinfo" && args[2] == "sch_cake" => {
                Answer::Failed("`modinfo -F filename sch_cake` failed (exit 1): modinfo: ERROR: Module sch_cake not found.".into())
            }
            Look::Command { program, args } if program == "modinfo" => {
                Answer::Text(format!("/lib/modules/6.8.0/kernel/net/sched/{}.ko.zst\n", args[2]))
            }
            _ => sim.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| sim.has(thing));
        concept.adopt(&mut { answer });
        assert_eq!(concept.way().map(|w| w.id), Some("htb-fq-codel"), "the first way that can run here");
        assert_eq!(concept.way_note(), None, "neither way claims a queue it did not set");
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
            ["tc qdisc replace dev wlx020000000a90 root handle 77: cake bandwidth 9000kbit overhead 38 mpu 84 noatm nat dual-srchost diffserv4"],
            "a fresh start sorts into four classes"
        );
        assert_eq!(shown(&steps[0].undo), ["tc qdisc del dev wlx020000000a90 root"], "undo gives back the kernel's own queue");
        let download = shown(&steps[1].commands);
        assert_eq!(
            download[..5],
            [
                "ip link add name wick-ifb type ifb",
                "ip link set dev wick-ifb up",
                "tc qdisc replace dev wick-ifb root handle 77: cake bandwidth 45000kbit overhead 38 mpu 84 noatm nat dual-dsthost ingress wash diffserv4",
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
    fn queues_kept_before_classes_existed_keep_cakes_own_three_and_a_change_is_planned_with_undo() {
        let concept = board(true);
        assert!(propose(&concept, &[("upload_kbit", "9000")]).plan().is_empty(), "an old note means CAKE's default, three");
        let proposal = propose(&concept, &[("priority_classes", "four")]);
        let step = &proposal.plan().steps[0];
        assert!(shown(&step.commands)[0].ends_with("dual-srchost diffserv4"));
        assert!(shown(&step.undo)[0].ends_with("dual-srchost"), "undo puts back the queue as it ran");
    }

    #[test]
    fn a_device_limit_and_a_voice_rule_load_the_shaping_table_after_checking_it() {
        let proposal = propose(&board(false), &[("limits", "10.77.0.50 20000 5000"), ("priorities", "voice udp 3478-3481")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let steps = &proposal.plan().steps;
        let first = shown(&steps[0].commands);
        assert!(first[0].starts_with("write /etc/wick/nftables/wick_shaping.check:"));
        assert_eq!(first[1], "nft -c -f /etc/wick/nftables/wick_shaping.check");
        let load = shown(&steps[1].commands);
        assert!(load[0].contains("ip daddr 10.77.0.50 limit rate over 2500000 bytes/second"));
        assert!(load[0].contains("ip saddr 10.77.0.50 limit rate over 625000 bytes/second"));
        assert!(load[0].contains("udp dport 3478-3481 ip dscp set ef"));
        assert_eq!(load[1], "nft -f /etc/wick/nftables/wick_shaping.nft");
        assert_eq!(shown(&steps[1].undo), ["nft destroy table inet wick_shaping"]);
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn a_limit_below_the_slowest_speed_is_a_problem() {
        let proposal = propose(&board(false), &[("limits", "10.77.0.50 100 0")]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("at least 256 kbit/s")), "{:?}", proposal.problems());
    }

    #[test]
    fn the_atm_line_type_and_overhead_reach_cake() {
        let shape = Shape { kbit: 900, overhead: 44, link: LinkLayer::Atm, classes: None };
        assert_eq!(
            shown(&build("ppp0", &shape, Direction::Upload)),
            ["tc qdisc replace dev ppp0 root handle 77: cake bandwidth 900kbit overhead 44 mpu 0 atm nat dual-srchost"]
        );
    }

    /// NET-28: an overhead left at 0 is the line type's usual, by
    /// tc-cake(8)'s keywords (`ethernet`, `conservative`, `pppoe-ptm`), never
    /// 0; an Ethernet line's smallest packet is 84 bytes on the wire.
    #[test]
    fn an_overhead_left_at_0_is_the_line_types_usual_and_ethernet_has_its_smallest_packet() {
        let queue = |overhead: u32, link: LinkLayer| {
            let shape = Shape { kbit: 10_000, overhead, link, classes: Some("diffserv4") };
            shown(&build("eth1", &shape, Direction::Upload)).concat()
        };
        let words = |overhead: u32, link: LinkLayer| {
            let line = queue(overhead, link);
            line.split_once("10000kbit ").and_then(|(_, rest)| rest.split_once(" nat")).map(|(w, _)| w.to_string()).unwrap_or(line)
        };
        assert_eq!(words(0, LinkLayer::Ethernet), "overhead 38 mpu 84 noatm");
        assert_eq!(words(0, LinkLayer::Atm), "overhead 48 mpu 0 atm");
        assert_eq!(words(0, LinkLayer::Ptm), "overhead 30 mpu 0 ptm");
        assert_eq!(words(42, LinkLayer::Ethernet), "overhead 42 mpu 84 noatm", "a VLAN tag on Ethernet: the owner's number");
        assert_eq!(words(10, LinkLayer::Atm), "overhead 10 mpu 0 atm", "the owner's number stands");
        for link in [LinkLayer::Ethernet, LinkLayer::Atm, LinkLayer::Ptm] {
            for (dev, direction) in [("eth1", Direction::Upload), (tc::INGRESS_DEVICE, Direction::Download)] {
                for classes in [None, Some("diffserv4")] {
                    let shape = Shape { kbit: 10_000, overhead: 0, link, classes };
                    for command in build(dev, &shape, direction) {
                        assert!(Simulated::new().run(&WAY, &command).is_ok(), "declared: {}", command.short());
                    }
                }
            }
        }
    }
}
