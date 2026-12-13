//! The machine: the one seam between jobs and the real computer.
//!
//! Jobs and ways never touch the computer. They ask read-only questions
//! ([`Look`]) and hand over plans made of [`Command`]s. Something has to
//! answer those questions and carry out those commands; that something is a
//! [`Machine`]. There are two:
//!
//! - [`crate::linux::Linux`] runs real programs on the router board (never
//!   through a shell), with a time limit, and reads and writes real files.
//! - [`crate::simulated::Simulated`] answers from outputs recorded on the
//!   board (the fixtures), keeps written files in memory, and records every
//!   command it was asked to run. Laptops and tests use it.
//!
//! Two adapters are what make this a real seam: the same job code and the
//! same applier run against both.
//!
//! Every call says which way is asking (its [`WayAbout`]), and both adapters
//! first check the request against that way's declaration
//! ([`wick_core::reach`]): a program, an argument that does not fit its pattern,
//! or a file the way did not declare is refused before anything happens, with a sentence that
//! starts with "Refused". Core already checked; this is the second lock on
//! the same door, so a mistake in one place is not enough to get through.

use wick_core::reach::{check_command, check_look};
use wick_core::{Answer, Command, Look, Parameter, Thing, WayAbout};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// The folder of wickd's settings (`wickd.json`, one file per job) on the
/// router. Jobs that keep or read files there (backup, admin access) name
/// it from here; on the real machine wickd uses no other settings folder
/// (docs/judging CD-02), so the jobs and the server never disagree.
pub const SETTINGS_FOLDER: &str = "/etc/wick";

/// The folder of wickd's state (journal, undo record, backups, health
/// results, the timetable) on the router; the same rule as
/// [`SETTINGS_FOLDER`].
pub const STATE_FOLDER: &str = "/var/lib/wick";

/// The most text one command output or one file may hold. More is refused
/// rather than read, so no answer can fill the router's memory.
pub const ANSWER_LIMIT: Parameter = Parameter {
    key: "answer_limit_kib",
    label: "Largest answer read from the machine",
    help: "The most output wickd reads from one program, or from one file. Anything larger is refused, not cut.",
    unit: "KiB",
    default: 4096,
    min: 64,
    max: 65_536,
};

/// The longest one program may run.
pub const TIME_LIMIT: Parameter = Parameter {
    key: "command_time_limit_seconds",
    label: "Longest a program may run",
    help:
        "A program still running after this long is stopped and counts as failed. Restarting a network can take a while, so not too short.",
    unit: "seconds",
    default: 20,
    min: 1,
    max: 300,
};

/// Answers questions and carries out commands, on a real or simulated
/// computer, for one way at a time.
pub trait Machine: Send + Sync {
    /// "linux" or "simulated": shown on every page, so nobody mistakes one
    /// for the other.
    fn name(&self) -> &'static str;

    /// Answer one read-only question for the way `asking`, if it declared it.
    fn look(&self, asking: &WayAbout, look: &Look) -> Answer;

    /// Carry out one command for the way `asking`, if it declared it.
    /// The program's output on success, or a sentence saying what went wrong.
    fn run(&self, asking: &WayAbout, command: &Command) -> Result<String, String>;

    /// Is this thing installed? Used once at start to mark ways whose needs
    /// are missing.
    fn has(&self, thing: &Thing) -> bool;

    /// Can only its owner read this file (mode 0600 or tighter), for the way
    /// `asking`, if it declared the file? `None` when the machine cannot tell
    /// (no such file, not declared, or a simulated machine). The applier
    /// uses it to put a file back as private as it was (WB2-06).
    fn is_private(&self, asking: &WayAbout, path: &str) -> Option<bool> {
        let _ = (asking, path);
        None
    }
}

/// The first check every adapter makes before answering a look.
pub fn admit_look(asking: &WayAbout, look: &Look) -> Result<(), String> {
    check_look(asking, look)
}

/// The first check every adapter makes before carrying out a command.
pub fn admit_command(asking: &WayAbout, command: &Command, answer_limit: usize) -> Result<(), String> {
    if let Command::WriteFile { path, content, .. } = command {
        if content.len() > answer_limit {
            return Err(format!("Refused: the new {path} would be larger than wickd allows."));
        }
    }
    check_command(asking, command)
}

/// The answer limit in bytes, from its parameter value in KiB.
pub fn bytes_from_kib(kib: i64) -> usize {
    usize::try_from(kib).unwrap_or(0).saturating_mul(1024)
}
