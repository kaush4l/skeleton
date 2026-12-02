//! The one way to see the board: ask the kernel, `iw` and `ip`.
//!
//! In plain words: Linux already knows the hardware it drives. This way
//! asks it, in two rounds: first what the machine is called and which
//! radios, network devices, lights and heat sensors there are; then each
//! of those for its own details. It installs nothing, runs only programs
//! that read (`iw phy`, `iw dev`, `ip -j link`, `ls`), and changes nothing.
//! All of the reading is the board module's (`packages/router/src/board/`),
//! which any job may use; this way only hands it the answers.
//!
//! Expert terms: sysfs, procfs and the device tree, nl80211 through `iw`,
//! rtnetlink through `ip -j` (the board module's header lists every file).

use wick_core::{Answers, Look, Plan, Problem, Way, WayAbout};

use super::{Seen, Settings, ThisBoard};
use crate::board;

/// The way's declaration: it reads the board's files and programs, and
/// changes nothing.
pub const WAY: WayAbout = WayAbout {
    job: "board",
    id: "kernel-files",
    title: "The kernel's own files, iw and ip",
    trade_off: "Needs nothing installed and changes nothing; without iw the radios are not known, without ethtool a port's top speed is known only for boards in wick's list, and an antenna's kind is known only for those.",
    reads: board::READS,
    changes: &[],
    needs: &[],
    source: file!(),
};

/// The way: the kernel's own files, `iw` and `ip`.
#[derive(Debug)]
pub struct KernelFiles;

impl Way<ThisBoard> for KernelFiles {
    type Own = ();
    type Facts = ();

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Vec<Look> {
        // First round: what the machine is and which parts it has; second
        // round, from those answers: each part's own files.
        board::looks(&seen.board)
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, ()) {
        (Seen { board: board::see(answers) }, ())
    }

    fn in_use(&self, _seen: &Seen, _facts: &()) -> bool {
        // It runs nothing of its own: reading is all this job does, and
        // this way is the one that reads.
        true
    }

    fn check(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Problem> {
        // The job's only settings are how its page marks a hot sensor;
        // there is nothing this way cannot do with them.
        Vec::new()
    }

    fn plan(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Plan {
        // The settings change only what the page shows: nothing runs.
        Plan::empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::Impact;

    fn looked_at() -> crate::concept::Concept {
        crate::simulated::test_board::adopted(super::super::concept())
    }

    #[test]
    fn it_asks_each_radio_and_port_for_its_own_files_once_it_knows_them() {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        let answers = concept.look(&mut |way, look| board.look(way, look));
        assert!(answers.has(&Look::file("/sys/class/ieee80211/phy0/device/uevent")));
        assert!(answers.has(&Look::file("/sys/class/net/end0/speed")));
    }

    #[test]
    fn changing_how_hot_is_marked_runs_nothing_and_is_kept() {
        let proposal = looked_at().propose(&[("hot_celsius".to_string(), "70".to_string())]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert!(proposal.plan().is_empty());
        assert!(proposal.settings().contains("\"hot_celsius\": 70"));
        assert_eq!(proposal.impact(), Impact::High, "a parameter is an advanced setting");
    }

    #[test]
    fn nothing_to_change_is_an_empty_plan() {
        let proposal = looked_at().propose(&[]);
        assert!(proposal.is_ready() && proposal.plan().is_empty());
    }

    #[test]
    fn it_declares_no_change_at_all() {
        assert!(WAY.changes.is_empty());
    }
}
