//! The traffic shaping job: keeps the internet line from clogging.
//!
//! In plain words: when a big download fills the line, a long waiting line
//! of packets builds up in the provider's box, and a video call has to wait
//! behind it (that lag is "bufferbloat"). If the router sends and receives a
//! little slower than the line can carry, the waiting line forms here
//! instead, where the router can be fair: every conversation gets a small,
//! quick turn, so calls and games stay smooth while the download still
//! finishes.
//!
//! Expert terms: smart queue management (SQM) on the uplink, egress shaped
//! by a root qdisc, ingress shaped by redirecting arriving packets through
//! an IFB device (tc-mirred(8)) and shaping them there. Active queue
//! management: CoDel (RFC 8289) per flow, FQ-CoDel (RFC 8290), or CAKE
//! (Høiland-Jørgensen, Täht and Morton, 2018). Link-layer overhead
//! compensation for ATM (ADSL) and PTM (VDSL2) lines. RFC 7567 recommends
//! deploying AQM.
//!
//! This file is the **job**: the speeds, the checks, the page, and when a
//! queue is set, changed or removed (with its undo). Two ways build the
//! queue itself. Each says it runs the job only when its own queue is on the
//! uplink (a positive claim, A32); whether the kernel has a way's modules is
//! a check of that way, so a kernel without CAKE says so on the CAKE way and
//! the owner hands the job to HTB under Way (round-3 judging, CD3-09). The
//! two hand over ([`wick_core::Way::HANDOVER`]): the old way's stop takes its
//! queues off ([`stop_steps`]), the new way's start sets its own as if none
//! were there ([`start_steps`]); the per-device table is shared and stays:
//!
//! - [`cake`]: one `cake` qdisc each way. The best result, fewest knobs.
//! - [`htb_fq_codel`]: an HTB rate limit with `fq_codel` under it, as
//!   sqm-scripts' simplest setup, for kernels without `sch_cake`.
//!
//! Rules (docs/research/networking-sources.md, section 12; docs/standard.md
//! O-06): shape the uplink only (the interface with the default route),
//! never the home bridge; speeds are whole kbit/s, checked, and at least the
//! "slowest" parameter, so a typo cannot stop the internet; a module that is
//! missing is found before anything runs, never half applied; undo puts back
//! the root queue that was there (the kernel's default, by deleting ours, or
//! the speeds wick had set before).
//!
//! Two lists, the same for both ways, live in the job's own firewall table
//! ([`table`], `table inet wick_shaping`): a speed limit per device (row
//! 70: a policer in the forward path, as LuCI's nft-qos writes it) and
//! priority rules that set the DSCP field (parity.md 3.3 row 71) for CAKE's tins to read
//! (the CAKE way's "Priority classes", `diffserv4` for a fresh start; the
//! HTB way has one queue and refuses the rules). No packet mark is set.
//!
//! What a plan writes besides queues: a small note of what was applied
//! (`/var/lib/wick-traffic-shaping/applied`), so the next plan knows the
//! speeds to put back on undo. Queues do not survive a restart of the router
//! (or of the uplink): the page then says shaping is not in place, and Apply
//! puts it back. Doing that by itself at start needs a start-up hook, which
//! is not built.

pub mod cake;
pub mod htb_fq_codel;
pub mod table;

use serde::{Deserialize, Serialize};
use wick_core::{
    Action, Allow, Answer, Answers, Change, Changes, Choice, ColumnName, Command, Field, FieldKind, Job, Look, Metric, Need, Node,
    Parameter, Problem, Reading, Status, Step, Thing, Tuning,
};

use crate::net::is_interface_name;
use crate::programs::tc::{self, Qdisc, INGRESS_DEVICE};
use crate::programs::{self, ip, nft};
use table::{DeviceLimit, PriorityRule};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "traffic-shaping",
    title: "Traffic shaping",
    expert: "SQM: CAKE or HTB + fq_codel on the uplink, ingress through IFB (RFC 8289, RFC 8290)",
    summary: "Keeps the line from clogging so calls and games stay smooth while big downloads run.",
    parameters: &[OVERHEAD, SLOWEST],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/traffic-shaping.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd {
        at_restart: wick_core::AtRestart::PlannedAgain {
            why: "tc queues live in the kernel",
            // A PPPoE login makes ppp0 again, and its queues go with the
            // old one: put back within a minute while wickd runs.
            watched: true,
        },
        ..wick_core::FromWickd::NOTHING
    },
};

pub const OVERHEAD: Parameter = Parameter {
    key: "overhead_bytes",
    label: "Bytes added per packet",
    help: "What the line adds to every packet on the way (PPPoE, VLAN tags, ATM cells). 0: the line type's usual, as CAKE names it: Ethernet 38 (header, preamble, gap and checksum), ATM 48 (more than any ADSL line adds), PTM 30 (PPPoE over VDSL). Set it when you know the line's own (DOCSIS 18, PPPoA 10). A value too small shapes small packets too late.",
    unit: "bytes",
    default: 0,
    min: 0,
    max: 256,
};

pub const SLOWEST: Parameter = Parameter {
    key: "slowest_kbit",
    label: "Slowest speed allowed",
    help: "The lowest speed this page accepts, so a typo cannot make the internet unusable.",
    unit: "kbit/s",
    default: 256,
    min: 64,
    max: 100_000,
};

/// The fastest speed the form takes: 10 Gbit/s. Faster than any home line;
/// a shaper set above the real line does nothing anyway.
pub const FASTEST_KBIT: i64 = 10_000_000;

/// Where each plan notes what it applied (read back to undo a change).
pub const APPLIED_FILE: &str = "/var/lib/wick-traffic-shaping/applied";

pub struct TrafficShaping;

/// What the owner wants. Stored as `traffic-shaping.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Shape what arrives to this, in kbit/s. 0: do not shape downloads.
    pub download_kbit: u32,
    /// Shape what leaves to this, in kbit/s. 0: do not shape uploads.
    pub upload_kbit: u32,
    pub link: LinkLayer,
    /// Speed caps for single devices (parity.md 3.3 row 70).
    #[serde(default)]
    pub limits: Vec<DeviceLimit>,
    /// Priority rules: what to label voice, video or bulk (parity.md 3.3 row 71).
    #[serde(default)]
    pub priorities: Vec<PriorityRule>,
    #[serde(default)]
    pub tuning: Tuning,
}

/// How the line carries packets, for the overhead each one costs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkLayer {
    /// Ethernet, Wi-Fi, cable, fibre: whole packets.
    #[default]
    Ethernet,
    /// ADSL: 53-byte ATM cells with 48 bytes of payload each.
    Atm,
    /// VDSL2: PTM, 64/65 encoding.
    Ptm,
}

impl LinkLayer {
    pub fn word(self) -> &'static str {
        match self {
            LinkLayer::Ethernet => "ethernet",
            LinkLayer::Atm => "atm",
            LinkLayer::Ptm => "ptm",
        }
    }

    fn from_word(word: &str) -> Option<LinkLayer> {
        [LinkLayer::Ethernet, LinkLayer::Atm, LinkLayer::Ptm].into_iter().find(|l| l.word() == word)
    }
}

/// One direction's queue, as a way builds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub kbit: u32,
    pub overhead: u32,
    pub link: LinkLayer,
    /// The way's word for its priority classes (`diffserv4`), or `None`
    /// for the queue's own default. Only CAKE has one.
    pub classes: Option<&'static str>,
}

/// The class words a way may put in the note ([`Shape::classes`]).
pub const CLASS_WORDS: [&str; 3] = ["besteffort", "diffserv3", "diffserv4"];

/// Which way traffic goes through a queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Leaving through the uplink: the uplink's root qdisc.
    Upload,
    /// Arriving on the uplink: the root qdisc of [`INGRESS_DEVICE`].
    Download,
}

/// What a plan applied, read back from [`APPLIED_FILE`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    pub upload: Option<Shape>,
    pub download: Option<Shape>,
}

/// What the machine is doing, as this job sees it. Both ways fill it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The interface with the default route.
    pub uplink: Option<String>,
    /// Its root queue now (`noqueue`, `fq_codel`, `cake`...).
    pub root_kind: Option<String>,
    /// The uplink's root queue is wick's (by its handle) and of this way's
    /// kind.
    pub ours: bool,
    /// The uplink's root queue is wick's, of either way's kind.
    pub wick_root: bool,
    /// The uplink has an `ingress` qdisc (ours or someone else's).
    pub ingress: bool,
    /// The ingress device exists (it has a root queue).
    pub ingress_device: bool,
    /// What wick applied, when its queue is in place.
    pub applied: Option<Applied>,
    /// The device wick's note says it shaped, when that differs.
    pub applied_on: Option<String>,
    /// Kernel modules: name, and whether the kernel has it (`None`: could
    /// not tell).
    pub modules: Vec<(&'static str, Option<bool>)>,
    /// The per-device limits and marks are loaded (`table inet wick_shaping`).
    pub table_loaded: bool,
    pub source: String,
    pub notes: Vec<String>,
}

impl Seen {
    pub fn has_module(&self, name: &str) -> Option<bool> {
        self.modules.iter().find(|(m, _)| *m == name).and_then(|(_, has)| *has)
    }
}

impl Job for TrafficShaping {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        draw_page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let speed = || FieldKind::Number { min: 0, max: FASTEST_KBIT, unit: "kbit/s".into() };
        let mut fields = vec![
            Field::new(
                "download_kbit",
                "Download speed",
                "ingress shaper rate (through IFB)",
                "A little below the download speed you measured, about nine tenths of it. 0 leaves downloads alone.",
                speed(),
                s.download_kbit.to_string(),
            ),
            Field::new(
                "upload_kbit",
                "Upload speed",
                "egress shaper rate on the uplink",
                "A little below the upload speed you measured, about nine tenths of it. 0 leaves uploads alone.",
                speed(),
                s.upload_kbit.to_string(),
            ),
            Field::new(
                "link",
                "Line type",
                "link-layer adaptation (overhead compensation)",
                "Ethernet for cable, fibre and Wi-Fi uplinks; ATM for ADSL; PTM for VDSL.",
                FieldKind::Choice {
                    options: vec![
                        Choice::new("ethernet", "Ethernet, cable, fibre or Wi-Fi"),
                        Choice::new("atm", "ADSL (ATM cells)"),
                        Choice::new("ptm", "VDSL (PTM)"),
                    ],
                },
                s.link.word(),
            )
            .advanced(),
            Field::new(
                "limits",
                "Device speed limits",
                "per-host policers (nftables limit rate over)",
                "One device a line: its address, then its download and upload limit in kbit/s (0: none), like 10.77.0.50 20000 5000. Give the device a fixed address first.",
                FieldKind::Lines { example: "10.77.0.50 20000 5000".into(), max_lines: table::MOST_LINES },
                s.limits.iter().map(DeviceLimit::to_string).collect::<Vec<_>>().join("\n"),
            )
            .rows(&["device address", "download kbit/s", "upload kbit/s"]),
            Field::new(
                "priorities",
                "Priority rules",
                "DSCP marks (ef, af41, cs1) for CAKE's diffserv4 tins",
                "One rule a line: voice, video or bulk, then a device's address or a door (udp 3478-3481). Voice and video go first; bulk waits. They sort uploads only: downloads are queued as they arrive, before the router labels them.",
                FieldKind::Lines { example: "voice udp 3478-3481".into(), max_lines: table::MOST_LINES },
                s.priorities.iter().map(PriorityRule::to_string).collect::<Vec<_>>().join("\n"),
            ),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        for (key, slot) in [("download_kbit", &mut s.download_kbit), ("upload_kbit", &mut s.upload_kbit)] {
            if let Some(value) = changes.get(key).and_then(|v| v.parse().ok()) {
                *slot = value;
            }
        }
        if let Some(link) = changes.get("link").and_then(LinkLayer::from_word) {
            s.link = link;
        }
        let mut problems = Vec::new();
        match changes.lines("limits", DeviceLimit::parse) {
            Some(Ok(limits)) => s.limits = limits,
            Some(Err(mut bad)) => problems.append(&mut bad),
            None => {}
        }
        match changes.lines("priorities", PriorityRule::parse) {
            Some(Ok(rules)) => s.priorities = rules,
            Some(Err(mut bad)) => problems.append(&mut bad),
            None => {}
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        check_settings(settings, seen)
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(settings, seen)
    }
}

/// The numbers traffic shaping measures now: the uplink's queue, whether
/// wick's shaping is in place as asked, the speeds it shapes to, the
/// per-device caps, and the kernel parts it lacks. With no uplink or no
/// queue read, the queue is not known.
fn metrics(s: &Settings, seen: &Seen) -> Vec<Metric> {
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    let queue = match (&seen.uplink, &seen.root_kind) {
        (None, _) => Reading::Unknown("no road to the internet was found, so there is no uplink queue".into()),
        (Some(uplink), None) => Reading::Unknown(format!("the queues of {uplink} could not be read")),
        (Some(_), Some(kind)) => Reading::State { words: kind.clone(), good: None },
    };
    let wanted = s.upload_kbit > 0 || s.download_kbit > 0;
    let shaping = Reading::State {
        words: match (seen.ours, wanted) {
            (true, _) => "on",
            (false, true) => "off, but asked for",
            (false, false) => "off",
        }
        .into(),
        good: Some(seen.ours == wanted),
    };
    let rate = |shape: Option<&Shape>| match shape {
        Some(shape) => Reading::BitsPerSecond(u64::from(shape.kbit) * 1000),
        None => Reading::State { words: "not shaped".into(), good: None },
    };
    let applied = seen.applied.as_ref();
    vec![
        Metric::new("uplink_queue", "Queue on the uplink", "root qdisc", queue),
        Metric::new("shaping", "Shaping", "wick's qdisc on the uplink", shaping),
        Metric::new("upload_shaped_to", "Uploads shaped to", "egress shaper rate", rate(applied.and_then(|a| a.upload.as_ref()))),
        Metric::new(
            "download_shaped_to",
            "Downloads shaped to",
            "ingress shaper rate (IFB)",
            rate(applied.and_then(|a| a.download.as_ref())),
        ),
        Metric::new("device_caps", "Speed caps for devices", "per-device rate limits", count(s.limits.len())),
        Metric::new(
            "kernel_parts_missing",
            "Kernel parts missing",
            "qdisc kernel modules not available",
            count(seen.modules.iter().filter(|(_, has)| *has == Some(false)).count()),
        ),
    ]
}

impl Settings {
    /// The queue for one direction, or `None` when it is not shaped.
    /// `classes` is the way's word for its priority classes.
    pub fn shape(&self, direction: Direction, classes: Option<&'static str>) -> Option<Shape> {
        let kbit = match direction {
            Direction::Upload => self.upload_kbit,
            Direction::Download => self.download_kbit,
        };
        let overhead = u32::try_from(self.tuning.get(&OVERHEAD)).unwrap_or(0);
        (kbit > 0).then_some(Shape { kbit, overhead, link: self.link, classes })
    }
}

fn check_settings(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = table::check(s);
    let slowest = s.tuning.get(&SLOWEST);
    for (key, kbit) in [("download_kbit", s.download_kbit), ("upload_kbit", s.upload_kbit)] {
        if kbit != 0 && i64::from(kbit) < slowest {
            problems
                .push(Problem::about(key, format!("A speed must be 0 (not shaped) or at least {slowest} kbit/s (Slowest speed allowed).")));
        }
    }
    let shaping = s.download_kbit > 0 || s.upload_kbit > 0;
    if shaping && seen.uplink.is_none() {
        problems.push(Problem::general("No default route, so there is no uplink to shape. Connect to the internet first."));
    }
    if let (Some(applied_on), Some(uplink)) = (&seen.applied_on, &seen.uplink) {
        problems.push(Problem::general(format!(
            "Shaping was set up on {applied_on}, but the uplink is now {uplink}. Set both speeds to 0 and apply, then set them again."
        )));
    }
    problems
}

// ---- Looking: what both ways read ------------------------------------------

/// The modules every way needs for downloads (the IFB device, the redirect
/// action and the match-everything filter).
pub const INGRESS_MODULES: [&str; 3] = ["ifb", "act_mirred", "cls_matchall"];

/// The questions both ways ask: the routes (for the uplink), every queue,
/// wick's note, and one `modinfo` per module the way needs.
pub fn looks(modules: &[&'static str]) -> Vec<Look> {
    let mut looks = vec![ip::routes_v4(), tc::qdiscs(), Look::file(APPLIED_FILE)];
    looks.extend(modules.iter().map(|m| tc::module(m)));
    looks
}

/// Read the answers into the job's facts. `kind` is the root qdisc kind
/// this way sets (`cake` or `htb`).
pub fn see(answers: &Answers, modules: &[&'static str], kind: &str) -> Seen {
    let mut seen = Seen::default();
    match answers.text(&ip::routes_v4()).map(|t| ip::parse_routes(t, false)) {
        Some(Ok(routes)) => seen.uplink = ip::default_route(&routes).and_then(|r| r.dev.clone()).filter(|d| is_interface_name(d)),
        Some(Err(why)) => seen.notes.push(why),
        None => seen.notes.push("The routes could not be read, so the uplink is unknown.".into()),
    }
    let qdiscs: Vec<Qdisc> = match answers.get(&tc::qdiscs()) {
        Some(Answer::Text(text)) => tc::parse_qdiscs(text).unwrap_or_else(|why| {
            seen.notes.push(why);
            Vec::new()
        }),
        Some(Answer::Failed(why)) => {
            seen.notes.push(format!("The queues could not be read: {why}"));
            Vec::new()
        }
        _ => Vec::new(),
    };
    let note = answers.text(&Look::file(APPLIED_FILE)).map(read_applied);
    if let Some(uplink) = &seen.uplink {
        let root = tc::root_of(&qdiscs, uplink);
        seen.root_kind = root.map(|q| q.kind.clone());
        seen.wick_root = root.is_some_and(Qdisc::is_ours);
        seen.ours = seen.wick_root && root.is_some_and(|q| q.kind == kind);
        seen.ingress = tc::ingress_of(&qdiscs, uplink).is_some();
        seen.ingress_device = tc::root_of(&qdiscs, INGRESS_DEVICE).is_some();
        if let Some((on, applied)) = &note {
            let in_place = (seen.ours || applied.upload.is_none()) && (seen.ingress_device || applied.download.is_none());
            let anything = seen.ours || seen.ingress_device;
            if on != uplink && anything {
                seen.applied_on = Some(on.clone());
            } else if in_place && anything {
                seen.applied = Some(*applied);
            }
        }
    }
    seen.modules = modules.iter().map(|m| (*m, tc::has_module(answers.get(&tc::module(m))))).collect();
    seen.source = "the routes, tc's list of queues and modinfo".into();
    seen
}

/// Settings from what is applied now (nothing: off), so the first start
/// changes nothing.
pub fn adopt(seen: &Seen) -> Settings {
    let applied = seen.applied.unwrap_or_default();
    let mut settings = Settings {
        upload_kbit: applied.upload.map_or(0, |s| s.kbit),
        download_kbit: applied.download.map_or(0, |s| s.kbit),
        ..Settings::default()
    };
    if let Some(shape) = applied.upload.or(applied.download) {
        settings.link = shape.link;
        settings.tuning.set(&OVERHEAD, i64::from(shape.overhead));
    }
    settings
}

// ---- What both ways may run ----------------------------------------------

/// Deleting the uplink's root queue: the kernel puts its default back.
pub const DEL_ROOT: Change = Change::high(
    Allow::Program { program: "tc", args: &["qdisc", "del", "dev", "*", "root"] },
    "gives an interface back the kernel's own queue; its traffic is not shaped any more",
);
pub const ADD_INGRESS: Change = Change::high(
    Allow::Program { program: "tc", args: &["qdisc", "add", "dev", "*", "handle", "ffff:", "ingress"] },
    "lets the uplink hand arriving packets to a filter",
);
pub const ADD_REDIRECT: Change = Change::high(
    Allow::Program {
        program: "tc",
        args: &[
            "filter",
            "add",
            "dev",
            "*",
            "parent",
            "ffff:",
            "protocol",
            "all",
            "prio",
            "10",
            "matchall",
            "action",
            "mirred",
            "egress",
            "redirect",
            "dev",
            INGRESS_DEVICE,
        ],
    },
    "sends everything arriving from the internet through wick-ifb to be shaped; if that went wrong, downloads would stop",
);
pub const DEL_INGRESS: Change = Change::high(
    Allow::Program { program: "tc", args: &["qdisc", "del", "dev", "*", "ingress"] },
    "stops redirecting arriving packets; downloads are not shaped any more",
);
pub const ADD_DEVICE: Change = Change::high(
    Allow::Program { program: "ip", args: &["link", "add", "name", INGRESS_DEVICE, "type", "ifb"] },
    "makes the wick-ifb device that downloads are shaped on",
);
pub const DEVICE_UP: Change =
    Change::high(Allow::Program { program: "ip", args: &["link", "set", "dev", INGRESS_DEVICE, "up"] }, "switches the wick-ifb device on");
pub const DEL_DEVICE: Change =
    Change::high(Allow::Program { program: "ip", args: &["link", "del", "dev", INGRESS_DEVICE] }, "removes the wick-ifb device");
pub const WRITE_NOTE: Change = Change::low(
    Allow::File { path: APPLIED_FILE },
    "notes the speeds that were applied, so a later change can be undone; nothing else reads it",
);

/// What both ways read: the uplink's road, the queues, the kernel's
/// modules, and the job's own table (ARCH-18: named once).
pub const READS: &[Allow] = &[ip::READ_ROUTES_V4, tc::READ_QDISCS, tc::READ_MODULE, nft::READ_RULESET, nft::READ_BOOT_FILE];

/// What both ways change after their own queues, in this order: the job's
/// table, then the download path and the note of what was applied.
pub const CHANGES: [Change; 13] =
    programs::join(&[&table::CHANGES, &[DEL_ROOT, ADD_INGRESS, ADD_REDIRECT, DEL_INGRESS, ADD_DEVICE, DEVICE_UP, DEL_DEVICE, WRITE_NOTE]]);

/// The programs both ways need.
pub const NEEDS: &[Need] = &[
    Need { thing: Thing::Program("tc"), why: "sets the queues", install: "apt install iproute2" },
    Need { thing: Thing::Program("modinfo"), why: "says whether the kernel has the queue modules", install: "apt install kmod" },
];

/// What either way cannot do on this machine now: a module it needs is
/// missing (or unknown), or someone else's queue is on the uplink. Found
/// before anything runs, so shaping is never half applied
/// (docs/standard.md O-06, M-08).
pub fn check_queues(new: &Settings, seen: &Seen, root_modules: &[&str], way_title: &str) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut needed: Vec<&str> = Vec::new();
    if new.upload_kbit > 0 || new.download_kbit > 0 {
        needed.extend(root_modules);
    }
    if new.download_kbit > 0 {
        needed.extend(INGRESS_MODULES);
    }
    for module in needed {
        match seen.has_module(module) {
            Some(true) => {}
            Some(false) => problems.push(Problem::general(format!(
                "This kernel has no {module} module, so {way_title} cannot shape here. Nothing was changed."
            ))),
            None => problems.push(Problem::general(format!(
                "Could not tell whether the kernel has the {module} module (modinfo), so nothing can be planned."
            ))),
        }
    }
    if let Some(kind) = seen.root_kind.as_deref().filter(|_| !seen.wick_root) {
        let default = Qdisc { kind: kind.to_string(), root: true, ..Qdisc::default() }.is_default();
        if !default {
            problems.push(Problem::general(format!(
                "The uplink already has a {kind} queue that wick did not set up; this page will not replace it."
            )));
        }
    }
    if seen.ingress && !seen.ingress_device {
        problems.push(Problem::general("The uplink already has an ingress queue that wick did not set up; this page will not touch it."));
    }
    problems
}

// ---- Planning: when to set, change or remove a queue ---------------------

/// A way's stop in a handover: its queues off the uplink and the ingress
/// device, as if both speeds were 0, built with the way's own `build` so
/// undo puts them back exactly. The per-device table is the job's, shared
/// by both ways, and stays for the new way to rewrite.
pub fn stop_steps(settings: &Settings, seen: &Seen, build: Build, classes: Option<&'static str>) -> Vec<Step> {
    if !seen.ours {
        return Vec::new();
    }
    let off = Settings { upload_kbit: 0, download_kbit: 0, ..settings.clone() };
    steps(&off, seen, build, classes)
}

/// A way's start in a handover: its queues set as if nothing were applied
/// (the old way's stop, run first, took its own off).
pub fn start_steps(new: &Settings, seen: &Seen, build: Build, classes: Option<&'static str>) -> Vec<Step> {
    let bare =
        Seen { applied: None, ours: false, wick_root: false, ingress: false, ingress_device: false, root_kind: None, ..seen.clone() };
    steps(new, &bare, build, classes)
}

/// How a way builds one direction's queue: the commands that set it on a
/// device (they replace whatever root is there, so they also change it).
pub type Build = fn(dev: &str, shape: &Shape, direction: Direction) -> Vec<Command>;

/// The steps from what is applied now to what the settings want, for either
/// way. `build` is the way's queue. Upload first, then download; each its
/// own step, so a failure undoes only what ran.
pub fn steps(new: &Settings, seen: &Seen, build: Build, classes: Option<&'static str>) -> Vec<Step> {
    let Some(uplink) = seen.uplink.as_deref() else { return Vec::new() };
    let now = seen.applied.unwrap_or_default();
    let want = Applied { upload: new.shape(Direction::Upload, classes), download: new.shape(Direction::Download, classes) };
    if now == want {
        return Vec::new();
    }
    let note = |applied: &Applied| Command::write_file(APPLIED_FILE, applied_text(uplink, applied));
    let mut steps = Vec::new();
    match (now.upload, want.upload) {
        (None, Some(n)) => steps.push(set_step(uplink, &n, Direction::Upload, build).undo(tc_del_root(uplink))),
        (Some(o), Some(n)) if o != n => {
            let mut step = set_step(uplink, &n, Direction::Upload, build);
            for command in build(uplink, &o, Direction::Upload) {
                step = step.undo(command);
            }
            steps.push(step);
        }
        (Some(o), None) => {
            let mut step = Step::new(format!("Stop shaping uploads on {uplink}")).run(tc_del_root(uplink));
            for command in build(uplink, &o, Direction::Upload) {
                step = step.undo(command);
            }
            steps.push(step);
        }
        _ => {}
    }
    match (now.download, want.download) {
        (None, Some(n)) => {
            let mut step = Step::new(format!("Shape downloads arriving on {uplink} to {} kbit/s, through {INGRESS_DEVICE}", n.kbit));
            for command in redirect(uplink, &n, build, !seen.ingress_device, !seen.ingress) {
                step = step.run(command);
            }
            steps.push(step.undo(tc_del_ingress(uplink)).undo(ip_del_ingress_device()));
        }
        (Some(o), Some(n)) if o != n => {
            let mut step = set_step(INGRESS_DEVICE, &n, Direction::Download, build);
            for command in build(INGRESS_DEVICE, &o, Direction::Download) {
                step = step.undo(command);
            }
            steps.push(step);
        }
        (Some(o), None) => {
            let mut step =
                Step::new(format!("Stop shaping downloads on {uplink}")).run(tc_del_ingress(uplink)).run(ip_del_ingress_device());
            for command in redirect(uplink, &o, build, true, true) {
                step = step.undo(command);
            }
            steps.push(step);
        }
        _ => {}
    }
    // The note goes last: the applier puts the old note back on undo.
    if let Some(last) = steps.pop() {
        steps.push(last.run(note(&want)).notice(
            "Connections through the uplink pause for a moment while its queues change; nobody is disconnected. A speed set too low slows every device until you change it.",
        ));
    }
    steps
}

/// A step that sets (or changes) one direction's queue.
fn set_step(dev: &str, shape: &Shape, direction: Direction, build: Build) -> Step {
    let what = match direction {
        Direction::Upload => "uploads leaving",
        Direction::Download => "downloads arriving",
    };
    let mut step = Step::new(format!("Shape {what} through {dev} to {} kbit/s", shape.kbit));
    for command in build(dev, shape, direction) {
        step = step.run(command);
    }
    step
}

/// Make the ingress device (when it is missing), give it the download
/// queue, then redirect everything arriving on the uplink into it. The
/// queue comes before the redirect, so nothing is ever sent to a device
/// without one.
fn redirect(uplink: &str, shape: &Shape, build: Build, make_device: bool, add_ingress: bool) -> Vec<Command> {
    let mut commands = Vec::new();
    if make_device {
        commands.push(Command::program("ip", &["link", "add", "name", INGRESS_DEVICE, "type", "ifb"]));
    }
    commands.push(Command::program("ip", &["link", "set", "dev", INGRESS_DEVICE, "up"]));
    commands.extend(build(INGRESS_DEVICE, shape, Direction::Download));
    if add_ingress {
        commands.push(Command::program("tc", &["qdisc", "add", "dev", uplink, "handle", "ffff:", "ingress"]));
        commands.push(Command::program(
            "tc",
            &[
                "filter",
                "add",
                "dev",
                uplink,
                "parent",
                "ffff:",
                "protocol",
                "all",
                "prio",
                "10",
                "matchall",
                "action",
                "mirred",
                "egress",
                "redirect",
                "dev",
                INGRESS_DEVICE,
            ],
        ));
    }
    commands
}

/// Deleting a root gives the device back the kernel's default queue.
fn tc_del_root(dev: &str) -> Command {
    Command::program("tc", &["qdisc", "del", "dev", dev, "root"])
}

/// Deleting the ingress qdisc also deletes the redirect filter on it.
fn tc_del_ingress(dev: &str) -> Command {
    Command::program("tc", &["qdisc", "del", "dev", dev, "ingress"])
}

fn ip_del_ingress_device() -> Command {
    Command::program("ip", &["link", "del", "dev", INGRESS_DEVICE])
}

/// The note of what was applied. Every value is a checked number, a word
/// from [`LinkLayer`] or an interface name.
fn applied_text(uplink: &str, applied: &Applied) -> String {
    let shape = applied.upload.or(applied.download);
    let kbit = |s: Option<Shape>| s.map_or(0, |s| s.kbit);
    [
        "# Written by wick-router (traffic shaping): what Apply set, so the next change can be undone.".to_string(),
        format!("uplink={uplink}"),
        format!("upload_kbit={}", kbit(applied.upload)),
        format!("download_kbit={}", kbit(applied.download)),
        format!("overhead={}", shape.map_or(0, |s| s.overhead)),
        format!("link={}", shape.map_or(LinkLayer::Ethernet, |s| s.link).word()),
        format!("classes={}", shape.and_then(|s| s.classes).unwrap_or("default")),
    ]
    .join("\n")
        + "\n"
}

/// Read the note back: the device, and what was applied on it.
fn read_applied(text: &str) -> (String, Applied) {
    let value =
        |key: &str| text.lines().find_map(|l| l.trim().strip_prefix(key).and_then(|rest| rest.strip_prefix('='))).unwrap_or_default();
    let number = |key: &str| value(key).parse::<u32>().unwrap_or(0);
    let link = LinkLayer::from_word(value("link")).unwrap_or_default();
    let classes = CLASS_WORDS.iter().find(|w| **w == value("classes")).copied();
    let shape = |kbit: u32| (kbit > 0).then_some(Shape { kbit, overhead: number("overhead"), link, classes });
    let uplink = Some(value("uplink").to_string()).filter(|u| is_interface_name(u)).unwrap_or_default();
    (uplink, Applied { upload: shape(number("upload_kbit")), download: shape(number("download_kbit")) })
}

// ---- The page --------------------------------------------------------------

fn draw_page(s: &Settings, seen: &Seen) -> Node<Action> {
    let unknown = || "unknown".to_string();
    let speed = |shape: Option<Shape>| shape.map_or("not shaped".to_string(), |s| format!("{} kbit/s", s.kbit));
    let state = match (&seen.applied, s.download_kbit > 0 || s.upload_kbit > 0) {
        (Some(_), _) => Node::badge("shaping", Status::Ok),
        (None, true) => Node::badge("not in place: Apply puts it back (queues do not survive a restart)", Status::Warning),
        (None, false) => Node::badge("off", Status::Neutral),
    };
    let applied = seen.applied.unwrap_or_default();
    let rows = vec![
        vec![Node::body("Uplink"), Node::muted("WAN interface"), Node::body(seen.uplink.clone().unwrap_or_else(unknown))],
        vec![Node::body("Its queue now"), Node::muted("root qdisc"), Node::code(seen.root_kind.clone().unwrap_or_else(unknown))],
        vec![Node::body("Shaping"), Node::muted("SQM"), state],
        vec![Node::body("Uploads"), Node::muted("egress rate"), Node::body(speed(applied.upload))],
        vec![Node::body("Downloads"), Node::muted("ingress rate"), Node::body(speed(applied.download))],
    ];
    let columns = vec![ColumnName::new("what", "setting"), ColumnName::term(), ColumnName::new("now", "value")];
    let mut now = vec![
        Node::anchor("line"),
        Node::heading("The line now"),
        Node::Table { columns, rows },
        Node::muted(format!("Read from: {}.", seen.source)),
    ];
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let modules: Vec<Vec<Node<Action>>> = seen
        .modules
        .iter()
        .map(|(name, has)| {
            let badge = match has {
                Some(true) => Node::badge("present", Status::Ok),
                Some(false) => Node::badge("missing", Status::Problem),
                None => Node::badge("could not tell", Status::Warning),
            };
            vec![Node::code(*name), badge]
        })
        .collect();
    let kernel = vec![
        Node::heading("What the kernel has"),
        Node::Table { columns: vec![ColumnName::new("module", "kernel module"), ColumnName::new("here", "modinfo")], rows: modules },
        Node::link("Measure the line first: find a problem", Action::open("diagnostics")),
    ];
    let loaded = if seen.table_loaded { Node::badge("loaded", Status::Ok) } else { Node::badge("not loaded", Status::Neutral) };
    let mut lists = vec![
        Node::anchor("per-device"),
        Node::anchor("priorities"),
        Node::heading("Per device and by priority"),
        Node::row(vec![loaded, Node::muted("table inet wick_shaping")]),
        Node::body("CAKE already shares the line fairly between home devices. A device limit caps one device below that (a policer: what is over the rate is dropped, and TCP slows down). Priority rules label traffic for CAKE's classes: voice and video first, bulk last."),
    ];
    lists.extend(s.limits.iter().map(|l| Node::code(format!("limit {l}"))));
    lists.extend(s.priorities.iter().map(|p| Node::code(p.to_string())));
    Node::column(vec![Node::card(now), Node::card(lists), Node::card(kernel)])
}

/// The concept: this job with its ways, best first. CAKE is adopted when
/// the kernel has `sch_cake`; otherwise HTB with fq_codel (see each way's
/// `in_use`).
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(TrafficShaping).way(cake::Cake).way(htb_fq_codel::HtbFqCodel).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(matches!(on_board("uplink_queue"), Some(Reading::State { .. })), "{:?}", on_board("uplink_queue"));
        assert_eq!(on_board("shaping"), Some(Reading::State { words: "off".into(), good: Some(true) }));
        assert_eq!(on_board("upload_shaped_to"), Some(Reading::State { words: "not shaped".into(), good: None }));
    }

    #[test]
    fn a_queue_nobody_could_read_is_not_known() {
        let seen = Seen { uplink: Some("end0".into()), ..Seen::default() };
        assert!(matches!(&metrics(&Settings::default(), &seen)[0].reading, Reading::Unknown(why) if why.contains("end0")));
    }

    fn seen() -> Seen {
        Seen { uplink: Some("wlx020000000a90".into()), ..Seen::default() }
    }

    fn says(problems: &[Problem]) -> String {
        problems.iter().map(|p| p.says.as_str()).collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn a_speed_below_the_slowest_allowed_is_a_problem_and_zero_is_off() {
        let s = Settings { download_kbit: 100, upload_kbit: 0, ..Settings::default() };
        assert!(says(&check_settings(&s, &seen())).contains("at least 256 kbit/s"));
        let s = Settings { download_kbit: 50_000, upload_kbit: 0, ..Settings::default() };
        assert!(check_settings(&s, &seen()).is_empty());
    }

    #[test]
    fn without_an_uplink_nothing_can_be_shaped() {
        let s = Settings { upload_kbit: 10_000, ..Settings::default() };
        assert!(says(&check_settings(&s, &Seen::default())).contains("no uplink to shape"));
        assert!(check_settings(&Settings::default(), &Seen::default()).is_empty(), "off needs no uplink");
    }

    #[test]
    fn the_note_reads_back_what_was_applied() {
        let shape = |kbit| Some(Shape { kbit, overhead: 18, link: LinkLayer::Atm, classes: Some("diffserv4") });
        let applied = Applied { upload: shape(900), download: shape(7_000) };
        assert_eq!(read_applied(&applied_text("ppp0", &applied)), ("ppp0".to_string(), applied));
        assert_eq!(read_applied("uplink=../x\nupload_kbit=-5\n").0, "", "a bad note reads as nothing");
    }

    #[test]
    fn a_shape_is_only_made_for_a_speed_above_zero() {
        let s = Settings { upload_kbit: 1_000, ..Settings::default() };
        assert!(s.shape(Direction::Upload, None).is_some() && s.shape(Direction::Download, None).is_none());
    }
}
