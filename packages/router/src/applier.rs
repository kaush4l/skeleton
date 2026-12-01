//! The applier: runs a plan's steps through a machine, and undoes them.
//!
//! Applying a plan:
//!
//! 1. Write "apply" to the journal first. If the journal cannot be written,
//!    nothing runs (a change nobody can trace is not made).
//! 2. Before each command, write down on disk how to undo everything so far
//!    (the [`Pending`] record). If wickd stops (a crash, a power cut) before
//!    the owner presses Keep, the next start finds the record and undoes the
//!    change ([`recover`]). If the record cannot be written, the command
//!    does not run: an apply that cannot be undone after a crash is not made.
//! 3. Run each step's commands in order. Before a command overwrites or
//!    removes a file, read the old content and keep it, so undo can put it
//!    back. If the old content cannot be read, the file is not touched and
//!    the step fails.
//! 4. If any command fails, undo at once: the failing step, then every step
//!    before it, newest first. The caller gets a [`Failure`] saying what
//!    broke and whether everything went back.
//! 5. If every step ran, the caller gets an [`Applied`] record: everything
//!    needed to undo the plan later (when nobody presses Keep in time).
//!
//! Undoing a step: first put back every file it overwrote (or remove a file
//! that did not exist before), then run its undo commands. That order is what
//! "restart the service" undo commands need: the old file is back before the
//! restart. Undo keeps going when an undo command fails, and reports every
//! failure, because stopping half way would leave the machine in a state
//! nobody planned.
//!
//! Keep, the waiting and the decision to undo are not here: they are the
//! keeper's rules in `wick_core::keep`. The applier only does what it is
//! told, and writes down everything it does.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use wick_core::{Answer, Command, Look, Plan, Step, WayAbout};

use crate::files::{read_own, write_private};
use crate::journal::Journal;
use crate::machine::Machine;

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// A plan that ran: what is needed to undo it.
pub struct Applied {
    plan: String,
    /// The way whose plan it is: undo runs with its declaration.
    about: WayAbout,
    done: Vec<DoneStep>,
}

impl Applied {
    pub fn plan(&self) -> &str {
        &self.plan
    }

    pub fn way(&self) -> &WayAbout {
        &self.about
    }
}

/// One step that ran (or partly ran), with the files it overwrote.
#[derive(Clone, Serialize, Deserialize)]
struct DoneStep {
    says: String,
    undo: Vec<Saved>,
    saved: Vec<SavedFile>,
}

/// A file as it was before a step wrote over it.
#[derive(Clone, Serialize, Deserialize)]
struct SavedFile {
    path: String,
    /// The old content; `None` when there was no file.
    old: Option<String>,
    /// The new content held a secret, so the old one probably did too: put it
    /// back owner-only, and never show it.
    secret: bool,
}

/// A command as the pending record keeps it on disk. Only undo commands are
/// kept, and the record file is owner-only.
#[derive(Clone, Serialize, Deserialize)]
enum Saved {
    Run { program: String, args: Vec<String> },
    Write { path: String, content: String, secret: bool },
    Remove { path: String },
}

impl Saved {
    fn from(command: &Command) -> Saved {
        match command {
            Command::Run { program, args, .. } => Saved::Run { program: program.clone(), args: args.clone() },
            Command::WriteFile { path, content, .. } => {
                Saved::Write { path: path.clone(), content: content.clone(), secret: command.holds_a_secret() }
            }
            Command::RemoveFile { path } => Saved::Remove { path: path.clone() },
        }
    }

    fn command(&self) -> Command {
        match self {
            Saved::Run { program, args } => Command::program_with(program, args.clone()),
            Saved::Write { path, content, secret: true } => Command::write_file(path, content.clone()).hiding(content),
            Saved::Write { path, content, secret: false } => Command::write_file(path, content.clone()),
            Saved::Remove { path } => Command::remove_file(path),
        }
    }
}

/// A plan that did not finish, already undone as far as possible.
#[derive(Debug)]
pub struct Failure {
    /// What broke, in a sentence.
    pub says: String,
    pub undo: UndoReport,
}

/// How an undo went.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct UndoReport {
    /// One sentence per undo command that failed. Empty: everything went back.
    pub failures: Vec<String>,
}

impl UndoReport {
    pub fn complete(&self) -> bool {
        self.failures.is_empty()
    }
}

/// Where the record of an applied, not yet kept plan is kept: a file
/// (`<state folder>/pending-apply.json`, owner-only) on a real machine, or
/// nowhere in tests that do not need it.
pub struct Pending {
    path: Option<PathBuf>,
}

/// The pending record on disk.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    plan: String,
    job: String,
    way: String,
    done: Vec<DoneStep>,
}

/// The most a pending record may be (it holds old files, which are small).
const LONGEST_RECORD: u64 = 16 * 1024 * 1024;

impl Pending {
    pub fn in_file(path: PathBuf) -> Pending {
        Pending { path: Some(path) }
    }

    /// Keep no record. Only for tests and tools that never apply for real.
    pub fn nowhere() -> Pending {
        Pending { path: None }
    }

    fn save(&self, applied: &Applied) -> Result<(), String> {
        let Some(path) = &self.path else { return Ok(()) };
        let record = Record {
            plan: applied.plan.clone(),
            job: applied.about.job.to_string(),
            way: applied.about.id.to_string(),
            done: applied.done.clone(),
        };
        let text = serde_json::to_string(&record).map_err(|e| format!("Could not write the pending record: {e}."))?;
        write_private(path, &text)
    }

    /// Forget the record: the plan was kept, or fully undone.
    pub fn clear(&self) -> Result<(), String> {
        match &self.path {
            Some(path) => match std::fs::remove_file(path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(format!("Could not remove the pending record {}: {e}.", path.display())),
            },
            None => Ok(()),
        }
    }
}

/// Run every step of a plan for the way `about`. See the file header for
/// the rules.
pub fn apply(
    machine: &dyn Machine,
    journal: &mut Journal,
    pending: &Pending,
    plan_id: &str,
    about: &WayAbout,
    plan: &Plan,
) -> Result<Applied, Failure> {
    let count = plan.steps.len();
    let plural = if count == 1 { "" } else { "s" };
    if let Err(why) = journal.note(plan_id, &format!("apply {} ({} way): {count} step{plural}", about.job, about.id)) {
        let says = format!("Nothing was changed, because the journal could not be written: {why}");
        return Err(Failure { says, undo: UndoReport::default() });
    }
    let mut applied = Applied { plan: plan_id.to_string(), about: *about, done: Vec::new() };
    for (index, step) in plan.steps.iter().enumerate() {
        let _ = journal.note(plan_id, &format!("step {} of {count}: {}", index + 1, step.says));
        applied.done.push(DoneStep { says: step.says.clone(), undo: step.undo.iter().map(Saved::from).collect(), saved: Vec::new() });
        if let Err(why) = run_step(machine, journal, pending, &mut applied, step) {
            let says = format!("Step {} ({}) failed: {why}", index + 1, step.says);
            let _ = journal.note(plan_id, &format!("failed: {says}"));
            let undo = undo(machine, journal, pending, applied, "a step failed");
            return Err(Failure { says, undo });
        }
    }
    let _ = journal.note(plan_id, "applied; waiting for keep");
    Ok(applied)
}

/// Undo an applied plan, newest step first. `why` goes in the journal.
/// The pending record is cleared afterwards.
pub fn undo(machine: &dyn Machine, journal: &mut Journal, pending: &Pending, applied: Applied, why: &str) -> UndoReport {
    let mut report = UndoReport::default();
    let _ = journal.note(&applied.plan, &format!("undo, because {why}"));
    for done in applied.done.iter().rev() {
        for saved in done.saved.iter().rev() {
            carry_out(machine, journal, &applied, &put_back(saved), &mut report);
        }
        for command in &done.undo {
            carry_out(machine, journal, &applied, &command.command(), &mut report);
        }
    }
    let ending = if report.complete() { "undone".to_string() } else { format!("undone, with {} failures", report.failures.len()) };
    let _ = journal.note(&applied.plan, &ending);
    if let Err(why) = pending.clear() {
        let _ = journal.note(&applied.plan, &why);
        report.failures.push(why);
    }
    report
}

/// At start: if a plan was applied and never kept (wickd stopped while it
/// waited), undo it now. `find_way` turns the recorded job and way ids back
/// into the way's declaration, so the machine checks undo commands against
/// it like any other. Returns the plan id and how the undo went.
pub fn recover(
    machine: &dyn Machine,
    journal: &mut Journal,
    pending: &Pending,
    find_way: &dyn Fn(&str, &str) -> Option<WayAbout>,
) -> Option<(String, UndoReport)> {
    let path = pending.path.as_ref()?;
    let text = match read_own(path, LONGEST_RECORD) {
        Ok(Some(text)) => text,
        Ok(None) => return None,
        Err(why) => return Some(("unknown".into(), UndoReport { failures: vec![why] })),
    };
    let record: Record = match serde_json::from_str(&text) {
        Ok(record) => record,
        Err(e) => return Some(("unknown".into(), UndoReport { failures: vec![format!("The pending record cannot be read: {e}.")] })),
    };
    let Some(about) = find_way(&record.job, &record.way) else {
        let why = format!("The pending record names {} ({} way), which this wickd does not have.", record.job, record.way);
        return Some((record.plan, UndoReport { failures: vec![why] }));
    };
    let applied = Applied { plan: record.plan.clone(), about, done: record.done };
    let report = undo(machine, journal, pending, applied, "wickd stopped before anyone pressed Keep");
    Some((record.plan, report))
}

fn run_step(machine: &dyn Machine, journal: &mut Journal, pending: &Pending, applied: &mut Applied, step: &Step) -> Result<(), String> {
    for command in &step.commands {
        if let Command::WriteFile { path, .. } | Command::RemoveFile { path } = command {
            let old = match machine.look(&applied.about, &Look::file(path)) {
                Answer::Text(text) => Some(text),
                Answer::NoSuchFile => None,
                Answer::Failed(why) => return Err(format!("could not keep a copy of {path}, so it was not changed: {why}")),
            };
            if let Some(done) = applied.done.last_mut() {
                done.saved.push(SavedFile { path: path.clone(), old, secret: command.holds_a_secret() });
            }
        }
        pending.save(applied).map_err(|why| format!("the undo record could not be saved, so nothing more was run: {why}"))?;
        let _ = journal.note(&applied.plan, &format!("ran: {}", command.short()));
        machine.run(&applied.about, command)?;
    }
    Ok(())
}

fn put_back(saved: &SavedFile) -> Command {
    match &saved.old {
        Some(old) if saved.secret => Command::write_file(&saved.path, old.clone()).hiding(old),
        Some(old) => Command::write_file(&saved.path, old.clone()),
        None => Command::remove_file(&saved.path),
    }
}

fn carry_out(machine: &dyn Machine, journal: &mut Journal, applied: &Applied, command: &Command, report: &mut UndoReport) {
    let _ = journal.note(&applied.plan, &format!("undo ran: {}", command.short()));
    if let Err(why) = machine.run(&applied.about, command) {
        let _ = journal.note(&applied.plan, &format!("undo failed: {why}"));
        report.failures.push(why);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulated::Simulated;
    use wick_core::Allow;

    const TEST: WayAbout = WayAbout {
        job: "test",
        id: "test",
        title: "test",
        trade_off: "",
        reads: &[],
        changes: &[
            Allow::Program { program: "systemctl", args: &["restart", "hostapd@*.service"] },
            Allow::Program { program: "nmcli", args: &["connection", "up", "*"] },
            Allow::File { path: "/etc/hostapd/*.conf" },
            Allow::File { path: "/etc/NetworkManager/dnsmasq-shared.d/*.conf" },
        ],
        needs: &[],
        source: "",
    };

    const CONF: &str = "/etc/hostapd/wlp3s0.conf";
    const SNIPPET: &str = "/etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf";

    fn restart() -> Command {
        Command::program("systemctl", &["restart", "hostapd@wlp3s0.service"])
    }

    fn wifi_plan() -> Plan {
        Plan::new(vec![Step::new("Write the Wi-Fi settings and restart the access point")
            .run(Command::write_file(CONF, "ssid=New\nwpa_passphrase=new-secret-pass\n").hiding("new-secret-pass"))
            .run(restart())
            .undo(restart())])
    }

    fn shorts(board: &Simulated) -> Vec<String> {
        board.ran().iter().map(Command::short).collect()
    }

    fn applied(board: &Simulated, journal: &mut Journal, pending: &Pending) -> Applied {
        match apply(board, journal, pending, "p-1", &TEST, &wifi_plan()) {
            Ok(applied) => applied,
            Err(failure) => panic!("apply failed: {}", failure.says),
        }
    }

    #[test]
    fn apply_runs_every_command_in_order() {
        let board = Simulated::new();
        applied(&board, &mut Journal::in_memory(), &Pending::nowhere());
        assert_eq!(shorts(&board), ["write /etc/hostapd/wlp3s0.conf (2 lines)", "systemctl restart hostapd@wlp3s0.service"]);
        assert!(board.file(CONF).is_some_and(|text| text.starts_with("ssid=New")));
    }

    #[test]
    fn undo_puts_the_old_file_back_before_restarting() {
        let board = Simulated::new();
        let before = board.file(CONF);
        let mut journal = Journal::in_memory();
        let done = applied(&board, &mut journal, &Pending::nowhere());
        assert!(undo(&board, &mut journal, &Pending::nowhere(), done, "nobody pressed Keep").complete());
        assert_eq!(board.file(CONF), before);
        assert_eq!(shorts(&board)[2..], ["write /etc/hostapd/wlp3s0.conf (40 lines)", "systemctl restart hostapd@wlp3s0.service"]);
    }

    #[test]
    fn undoing_a_removal_brings_the_file_back() {
        let board = Simulated::new();
        let before = board.file(CONF);
        let plan = Plan::new(vec![Step::new("Remove the file").run(Command::remove_file(CONF))]);
        let mut journal = Journal::in_memory();
        let Ok(done) = apply(&board, &mut journal, &Pending::nowhere(), "p-1", &TEST, &plan) else { panic!("apply failed") };
        assert_eq!(board.file(CONF), None);
        assert!(undo(&board, &mut journal, &Pending::nowhere(), done, "test").complete());
        assert_eq!(board.file(CONF), before);
    }

    #[test]
    fn a_failing_step_undoes_the_steps_before_it() {
        let board = Simulated::new();
        board.fail_when("nmcli");
        let plan = Plan::new(vec![
            Step::new("Write fixed addresses").run(Command::write_file(SNIPPET, "dhcp-host=x\n")),
            Step::new("Restart the home network").run(Command::program("nmcli", &["connection", "up", "wick-lan"])),
        ]);
        let failure = apply(&board, &mut Journal::in_memory(), &Pending::nowhere(), "p-2", &TEST, &plan).err();
        let Some(failure) = failure else { panic!("the plan should have failed") };
        assert!(failure.says.contains("Step 2 (Restart the home network) failed"));
        assert!(failure.undo.complete());
        assert_eq!(board.file(SNIPPET), None, "the file that did not exist is removed again");
    }

    #[test]
    fn undo_keeps_going_when_an_undo_command_fails_and_reports_it() {
        let board = Simulated::new();
        let mut journal = Journal::in_memory();
        let done = applied(&board, &mut journal, &Pending::nowhere());
        board.fail_when("restart");
        let report = undo(&board, &mut journal, &Pending::nowhere(), done, "the owner asked");
        assert_eq!(report.failures.len(), 1);
        assert!(board.file(CONF).is_some_and(|text| text.contains("ssid=Wick")), "the file still went back");
    }

    #[test]
    fn the_journal_never_holds_a_password() {
        let board = Simulated::new();
        let mut journal = Journal::in_memory();
        let done = applied(&board, &mut journal, &Pending::nowhere());
        undo(&board, &mut journal, &Pending::nowhere(), done, "test");
        let all = journal.recent(100).join("\n");
        assert!(!all.contains("new-secret-pass"));
        assert!(!all.contains("example-passphrase"), "nor the old password from the restored file");
        assert!(all.contains("p-1 undone"));
    }

    #[test]
    fn an_undeclared_file_is_neither_read_nor_written() {
        let board = Simulated::new();
        let plan = Plan::new(vec![Step::new("Write somewhere odd").run(Command::write_file("/etc/hostapd/../passwd", "x"))]);
        let failure = apply(&board, &mut Journal::in_memory(), &Pending::nowhere(), "p-1", &TEST, &plan).err();
        assert!(failure.is_some_and(|f| f.says.contains("could not keep a copy") && f.says.contains("Refused")));
        assert!(board.ran().is_empty());
    }

    #[test]
    fn a_crash_before_keep_is_undone_at_the_next_start() {
        let folder = std::env::temp_dir().join(format!("wick-pending-test-{}", std::process::id()));
        let record = folder.join("pending-apply.json");
        let board = Simulated::new();
        let before = board.file(CONF);
        let mut journal = Journal::in_memory();
        let done = applied(&board, &mut journal, &Pending::in_file(record.clone()));
        assert!(record.exists(), "the undo record is on disk while the plan waits for keep");
        drop(done); // wickd stops: the Applied value in memory is lost.

        let find = |job: &str, way: &str| (job == "test" && way == "test").then_some(TEST);
        let recovered = recover(&board, &mut journal, &Pending::in_file(record.clone()), &find);
        assert!(recovered.is_some_and(|(plan, report)| plan == "p-1" && report.complete()));
        assert_eq!(board.file(CONF), before, "the old file is back");
        assert!(!record.exists(), "the record is gone once undone");
        assert!(journal.recent(100).join("\n").contains("wickd stopped before anyone pressed Keep"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_record_on_disk_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("wick-pending-mode-{}", std::process::id()));
        let record = folder.join("pending-apply.json");
        applied(&Simulated::new(), &mut Journal::in_memory(), &Pending::in_file(record.clone()));
        let mode = std::fs::metadata(&record).map(|m| m.permissions().mode() & 0o777).unwrap_or(0);
        assert_eq!(mode, 0o600);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn with_no_record_there_is_nothing_to_recover() {
        let pending = Pending::in_file(std::env::temp_dir().join("wick-no-such-pending.json"));
        assert!(recover(&Simulated::new(), &mut Journal::in_memory(), &pending, &|_, _| None).is_none());
    }
}
