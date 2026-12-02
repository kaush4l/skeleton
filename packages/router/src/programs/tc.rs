//! `tc`, from iproute2: the queues in front of each network interface, and
//! `modinfo`, which says whether the kernel has a queue's module.
//!
//! Every interface sends through a queue discipline ("qdisc"). The root one
//! decides the order packets leave in; the kernel's default on Ubuntu is
//! `fq_codel` (systemd sets `net.core.default_qdisc`), `mq` with one
//! `fq_codel` per hardware queue on multi-queue cards (the board's `end0`),
//! and `noqueue` on bridges and on Wi-Fi radios, which queue inside mac80211.
//! Traffic shaping replaces the uplink's root with its own; arriving traffic
//! is shaped by redirecting it through an `ifb` device with an `ingress`
//! qdisc and a `mirred` action (tc-mirred(8)).
//!
//! `tc -j qdisc show` prints JSON; this reader keeps only the fields wick
//! uses (kind, handle, device, whether it is the root, its parent). Shaping
//! wick set up is found by its handle, [`OUR_HANDLE`], on the root of a
//! device.
//!
//! `modinfo -F filename <module>` prints where a module is (or `(builtin)`)
//! and fails when the kernel has no such module, without loading anything.

use serde::Deserialize;
use wick_core::state::{Column, Row, Shown, Table};
use wick_core::{Allow, Look};

pub const READ_QDISCS: Allow = Allow::Program { program: "tc", args: &["-j", "qdisc", "show"] };
pub const READ_MODULE: Allow = Allow::Program { program: "modinfo", args: &["-F", "filename", "*"] };

/// The handle of every root qdisc wick sets up: `77:` (hexadecimal, as tc
/// reads handles). Nobody else on the board uses it, so a root with this
/// handle is wick's.
pub const OUR_HANDLE: &str = "77:";

/// The `ifb` device that arriving traffic is redirected through, so it can
/// be queued (Linux queues only what leaves). Eight characters, well inside
/// the fifteen an interface name may have.
pub const INGRESS_DEVICE: &str = "wick-ifb";

/// `tc -j qdisc show`
pub fn qdiscs() -> Look {
    Look::command("tc", &["-j", "qdisc", "show"])
}

/// What the board printed for this read, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[super::Recorded { asks: qdiscs, said: include_str!("../../fixtures/board/tc-qdisc.json") }];

/// `modinfo -F filename <module>`
pub fn module(name: &str) -> Look {
    Look::command("modinfo", &["-F", "filename", name])
}

/// One queue discipline.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Qdisc {
    pub kind: String,
    pub handle: String,
    #[serde(default)]
    pub dev: String,
    #[serde(default)]
    pub root: bool,
    pub parent: Option<String>,
}

impl Qdisc {
    /// Set up by wick (its root handle).
    pub fn is_ours(&self) -> bool {
        self.root && self.handle == OUR_HANDLE
    }

    /// One of the queues a device has before anyone shapes it: what undo
    /// gets back by deleting the root (the kernel puts its default back).
    pub fn is_default(&self) -> bool {
        matches!(self.kind.as_str(), "noqueue" | "fq_codel" | "mq" | "pfifo_fast" | "fq") && !self.is_ours()
    }
}

/// Read `tc -j qdisc show`. Leading `#` lines (a synthetic recording's
/// note) are skipped.
pub fn parse_qdiscs(text: &str) -> Result<Vec<Qdisc>, String> {
    let json: String = text.lines().filter(|l| !l.starts_with('#')).collect::<Vec<_>>().join("\n");
    serde_json::from_str(&json).map_err(|e| format!("Could not read the output of `tc -j qdisc show`: {e}."))
}

/// The root qdisc of one device.
pub fn root_of<'a>(qdiscs: &'a [Qdisc], dev: &str) -> Option<&'a Qdisc> {
    qdiscs.iter().find(|q| q.dev == dev && q.root)
}

/// The `ingress` qdisc of one device, if it has one.
pub fn ingress_of<'a>(qdiscs: &'a [Qdisc], dev: &str) -> Option<&'a Qdisc> {
    qdiscs.iter().find(|q| q.dev == dev && q.kind == "ingress")
}

/// Did `modinfo` find the module? `None` when it could not be asked.
pub fn has_module(answer: Option<&wick_core::Answer>) -> Option<bool> {
    match answer? {
        wick_core::Answer::Text(text) => Some(!text.trim().is_empty()),
        wick_core::Answer::Failed(why) if why.contains("not found") => Some(false),
        _ => None,
    }
}

// ------------------------------------------------ the state view (ST-2)

/// `tc -j qdisc show`: the queues in front of each interface.
pub static QUEUES: Table = super::machine_table(
    [
        "queues",
        "The queues",
        "tc -j qdisc show",
        "one queue on an interface: its kind, its handle, where it hangs and whether wick set it up",
    ],
    &[
        Column { key: "interface", plain: "Interface", expert: "dev", shown: Shown::Open },
        Column { key: "kind", plain: "Kind", expert: "kind", shown: Shown::Open },
        Column { key: "handle", plain: "Handle", expert: "handle", shown: Shown::Open },
        Column { key: "under", plain: "Hangs under", expert: "root or parent", shown: Shown::Open },
        Column { key: "wicks", plain: "Set up by wick", expert: "root handle 77:", shown: Shown::Open },
    ],
    &super::read_at_look("qdiscs", "parse_qdiscs"),
    file!(),
);

/// The rows of [`QUEUES`].
pub fn queues_rows(text: &str) -> Result<Vec<Row>, String> {
    let row = |q: Qdisc| {
        let wicks = if q.is_ours() { "yes" } else { "no" };
        let under = if q.root { "root".to_string() } else { super::or_dash(q.parent.clone()) };
        Row::new()
            .cell("interface", q.dev.clone())
            .cell("kind", q.kind.clone())
            .cell("handle", q.handle.clone())
            .cell("under", under)
            .cell("wicks", wicks)
    };
    Ok(parse_qdiscs(text)?.into_iter().map(row).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;
    use wick_core::Answer;

    #[test]
    fn the_board_queues_with_the_kernels_defaults_and_nothing_of_ours() {
        let qdiscs = parse_qdiscs(&fixture("tc-qdisc.json")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(root_of(&qdiscs, "end0").map(|q| q.kind.as_str()), Some("mq"));
        assert_eq!(root_of(&qdiscs, "br-wick").map(|q| q.kind.as_str()), Some("noqueue"));
        assert_eq!(root_of(&qdiscs, "wlx020000000a90").map(|q| q.kind.as_str()), Some("noqueue"), "the uplink radio queues in mac80211");
        assert!(qdiscs.iter().filter(|q| q.root).all(Qdisc::is_default));
        assert_eq!(qdiscs.iter().filter(|q| q.dev == "end0" && q.kind == "fq_codel").count(), 4, "one per hardware queue, not roots");
        assert!(ingress_of(&qdiscs, "wlx020000000a90").is_none());
    }

    #[test]
    fn a_root_with_our_handle_is_ours() {
        // Synthetic: what tc prints for a cake root wick set up.
        let text = "# synthetic: a cake root with wick's handle\n[{\"kind\":\"cake\",\"handle\":\"77:\",\"dev\":\"wlx020000000a90\",\"root\":true,\"refcnt\":2,\"options\":{\"bandwidth\":2500000}}]";
        let qdiscs = parse_qdiscs(text).unwrap_or_default();
        assert!(root_of(&qdiscs, "wlx020000000a90").is_some_and(|q| q.is_ours() && !q.is_default()));
    }

    #[test]
    fn modinfo_says_present_absent_or_unknown() {
        assert_eq!(has_module(Some(&Answer::Text("/lib/modules/6.8.0/kernel/net/sched/sch_cake.ko.zst\n".into()))), Some(true));
        assert_eq!(has_module(Some(&Answer::Text("(builtin)\n".into()))), Some(true));
        assert_eq!(
            has_module(Some(&Answer::Failed(
                "`modinfo -F filename sch_cake` failed (exit 1): modinfo: ERROR: Module sch_cake not found.".into()
            ))),
            Some(false)
        );
        assert_eq!(has_module(Some(&Answer::Failed("Could not start modinfo".into()))), None);
        assert_eq!(has_module(None), None);
    }

    #[test]
    fn text_that_is_not_json_is_a_sentence() {
        assert!(parse_qdiscs("Error: Cannot find device").is_err_and(|e| e.starts_with("Could not read")));
    }
}
