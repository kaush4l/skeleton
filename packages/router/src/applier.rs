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
//!    the step fails. A copy of a file that was owner-only (or whose new
//!    content holds a secret, or that is being removed when the machine
//!    cannot tell its mode) goes back owner-only.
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
//! The pending record can never be bigger than what [`recover`] reads back:
//! both use the record's one size limit, and a record that would be bigger
//! stops the apply before the next command runs. A record that cannot be
//! read back at start (unreadable, broken, or naming a way this wickd does
//! not have) is never overwritten: it is moved aside to
//! `pending-apply.unrecovered.json`, and the server refuses to apply until
//! the owner has looked at it ([`Recovery::Unrecoverable`]).
//!
//! Whose declaration: every command runs (and is undone) as the plan's way,
//! except a step that names another way ([`Step::way`]): in a handover plan
//! the old way's stop steps run, and are undone, as the old way, so the
//! machine and the root helper check each command against the way that
//! wrote it. The pending record keeps that way's id beside the step, and
//! [`recover`] finds it again.
//!
//! Keep, the waiting and the decision to undo are not here: they are the
//! keeper's rules in `wick_core::keep`. The applier only does what it is
//! told, and writes down everything it does.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use wick_core::{state, Stage};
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
    /// Other ways whose steps ran in this plan (a handover's old way): each
    /// such step is undone with its own way's declaration.
    others: Vec<WayAbout>,
    done: Vec<DoneStep>,
}

impl Applied {
    pub fn plan(&self) -> &str {
        &self.plan
    }

    pub fn way(&self) -> &WayAbout {
        &self.about
    }

    /// The way a step ran as: the one it names, else the plan's.
    fn way_of(&self, done: &DoneStep) -> &WayAbout {
        let named = done.way.as_deref().and_then(|id| self.others.iter().find(|w| w.id == id));
        named.unwrap_or(&self.about)
    }
}

/// One step that ran (or partly ran), with the files it overwrote.
#[derive(Clone, Serialize, Deserialize)]
struct DoneStep {
    says: String,
    undo: Vec<Saved>,
    saved: Vec<SavedFile>,
    /// A command of this step was started. A step that failed before any
    /// command started has nothing to undo, so its undo commands do not run.
    #[serde(default)]
    started: bool,
    /// The id of the way this step ran as, when it is not the plan's way
    /// (a handover's old way, [`Step::way`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    way: Option<String>,
}

/// A file as it was before a step wrote over it.
#[derive(Clone, Serialize, Deserialize)]
struct SavedFile {
    path: String,
    /// The old content; `None` when there was no file.
    old: Option<String>,
    /// The file was owner-only, or the new content held a secret (so the
    /// old one probably did too): put it back owner-only, and never show it.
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
    /// The most bytes the record may be, written or read.
    limit: u64,
}

/// How many full-size answers (old files) one pending record may hold: the
/// record's limit is this many times the answer limit
/// (`answer_limit_kib`), so it grows with the largest file wickd may read.
pub const RECORD_ANSWERS: u64 = 4;

/// What [`recover`] found at start.
#[derive(Debug, PartialEq, Eq)]
pub enum Recovery {
    /// No change was waiting for Keep.
    Nothing,
    /// A change nobody kept was undone; which job's, and how that went.
    Undone { plan: String, job: String, report: UndoReport },
    /// A record was there but could not be used. It was moved to `kept_at`
    /// (never overwritten), and nothing was undone.
    Unrecoverable { why: String, kept_at: PathBuf },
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

/// The same record, written from the [`Applied`] it describes without
/// copying it: it is written before every command, and its steps hold the
/// old content of every file changed so far (research RQ-H4).
#[derive(Serialize)]
struct RecordToWrite<'a> {
    plan: &'a str,
    job: &'a str,
    way: &'a str,
    done: &'a [DoneStep],
}

impl Pending {
    /// A record in this file, for a machine whose answers are at most
    /// `answer_limit` bytes (see [`RECORD_ANSWERS`]).
    pub fn in_file(path: PathBuf, answer_limit: usize) -> Pending {
        let limit = u64::try_from(answer_limit).unwrap_or(u64::MAX).saturating_mul(RECORD_ANSWERS);
        Pending { path: Some(path), limit }
    }

    /// Keep no record. Only for tests and tools that never apply for real.
    pub fn nowhere() -> Pending {
        Pending { path: None, limit: u64::MAX }
    }

    /// Where a record that could not be used is moved to.
    pub fn unrecovered_path(&self) -> Option<PathBuf> {
        self.path.as_ref().map(|p| p.with_file_name("pending-apply.unrecovered.json"))
    }

    fn save(&self, applied: &Applied) -> Result<(), String> {
        let Some(path) = &self.path else { return Ok(()) };
        let record = RecordToWrite { plan: &applied.plan, job: applied.about.job, way: applied.about.id, done: &applied.done };
        let text = serde_json::to_string(&record).map_err(|e| format!("Could not write the pending record: {e}."))?;
        if u64::try_from(text.len()).unwrap_or(u64::MAX) > self.limit {
            return Err(format!(
                "the undo record would be larger than wickd reads back after a crash ({} KiB; raise answer_limit_kib or change fewer files at once)",
                self.limit / 1024
            ));
        }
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
    journal: &Journal,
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
    let mut applied = Applied { plan: plan_id.to_string(), about: *about, others: Vec::new(), done: Vec::new() };
    for (index, step) in plan.steps.iter().enumerate() {
        let _ = journal.note(plan_id, &format!("step {} of {count}: {}", index + 1, step.says));
        if let Some(other) = step.way().filter(|w| !applied.others.contains(w)) {
            applied.others.push(*other);
        }
        applied.done.push(DoneStep {
            says: step.says.clone(),
            undo: step.undo.iter().map(Saved::from).collect(),
            saved: Vec::new(),
            started: false,
            way: step.way().map(|w| w.id.to_string()),
        });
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
pub fn undo(machine: &dyn Machine, journal: &Journal, pending: &Pending, applied: Applied, why: &str) -> UndoReport {
    let mut report = UndoReport::default();
    let _ = journal.note(&applied.plan, &format!("undo, because {why}"));
    for done in applied.done.iter().rev() {
        let way = applied.way_of(done);
        for saved in done.saved.iter().rev() {
            carry_out(machine, journal, &applied.plan, way, &put_back(saved), &mut report);
        }
        if done.started {
            for command in &done.undo {
                carry_out(machine, journal, &applied.plan, way, &command.command(), &mut report);
            }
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

/// At start (or after a panic during apply): if a plan was applied and
/// never kept, undo it now. `find_way` turns the recorded job and way ids
/// back into the way's declaration, so the machine checks undo commands
/// against it like any other. A record that cannot be used is moved aside,
/// never left to be overwritten, and journaled.
pub fn recover(
    machine: &dyn Machine,
    journal: &Journal,
    pending: &Pending,
    find_way: &dyn Fn(&str, &str) -> Option<WayAbout>,
    why: &str,
) -> Recovery {
    let Some(path) = pending.path.as_ref() else { return Recovery::Nothing };
    let record = match read_own(path, pending.limit) {
        Ok(None) => return Recovery::Nothing,
        Ok(Some(text)) => serde_json::from_str::<Record>(&text).map_err(|e| format!("The pending record cannot be read: {e}.")),
        Err(why) => Err(why),
    };
    let found = record.and_then(|record| {
        let mut ids: Vec<&str> = record.done.iter().filter_map(|d| d.way.as_deref()).collect();
        ids.dedup();
        let missing = |way: &str| format!("The pending record names {} ({way} way), which this wickd does not have.", record.job);
        let about = find_way(&record.job, &record.way).ok_or_else(|| missing(&record.way))?;
        let others = ids.iter().map(|id| find_way(&record.job, id).ok_or_else(|| missing(id))).collect::<Result<Vec<_>, _>>()?;
        Ok((record, about, others))
    });
    match found {
        Ok((record, about, others)) => {
            let applied = Applied { plan: record.plan.clone(), about, others, done: record.done };
            let report = undo(machine, journal, pending, applied, why);
            Recovery::Undone { plan: record.plan, job: record.job, report }
        }
        Err(problem) => {
            let kept_at = pending.unrecovered_path().unwrap_or_else(|| path.clone());
            let moved = std::fs::rename(path, &kept_at).map_err(|e| format!(" It could not be moved aside either ({e})."));
            let says = format!("{problem}{}", moved.err().unwrap_or_default());
            let _ = journal.note(
                "-",
                &format!("a change from before a stop could not be undone: {says} The record is kept at {}.", kept_at.display()),
            );
            Recovery::Unrecoverable { why: says, kept_at }
        }
    }
}

fn run_step(machine: &dyn Machine, journal: &Journal, pending: &Pending, applied: &mut Applied, step: &Step) -> Result<(), String> {
    let about = step.way().copied().unwrap_or(applied.about);
    for (index, command) in step.commands.iter().enumerate() {
        if let Command::WriteFile { path, .. } | Command::RemoveFile { path } = command {
            let old = match machine.look(&about, &Look::file(path)) {
                Answer::Text(text) => Some(text),
                Answer::NoSuchFile => None,
                Answer::Failed(why) => return Err(format!("could not keep a copy of {path}, so it was not changed: {why}")),
            };
            let secret = keep_private(machine, &about, command, path);
            if let Some(done) = applied.done.last_mut() {
                done.saved.push(SavedFile { path: path.clone(), old, secret });
            }
        }
        // The record on disk says the step started before its command runs:
        // if wickd stops while it runs, or any time before Keep, the next
        // start must run this step's undo. A step that only runs a program
        // has no file to put back, so its undo is all there is
        // (research-blackbox.md C1). Undo commands put back how things were,
        // so running them for a command that never ran changes nothing.
        let was_started = applied.done.last().is_some_and(|done| done.started);
        if let Some(done) = applied.done.last_mut() {
            done.started = true;
        }
        if let Err(why) = pending.save(applied) {
            // This command never runs: its file has nothing to put back, and
            // the step is only as started as it was before.
            if let Some(done) = applied.done.last_mut() {
                if matches!(command, Command::WriteFile { .. } | Command::RemoveFile { .. }) {
                    done.saved.pop();
                }
                done.started = was_started;
            }
            return Err(format!("the undo record could not be saved, so nothing more was run: {why}"));
        }
        let _ = journal.note(&applied.plan, &format!("ran: {}", command.short()));
        match machine.run(&about, command) {
            Ok(_) => {}
            // A command the step may do without (a download into a cache):
            // say why it failed, and go on.
            Err(why) if step.may_fail(index) => {
                let _ = journal.note(&applied.plan, &format!("skipped, and the rest go on: {} failed: {why}", command.short()));
            }
            Err(why) => return Err(why),
        }
    }
    Ok(())
}

/// Must the copy of this file go back owner-only (mode 0600) on undo?
/// Yes when the file is owner-only now, or when the new content holds a
/// secret (the old one probably did too). When the machine cannot tell the
/// file's mode, a file about to be removed is treated as private: undo must
/// never put a removed key back where everyone can read it
/// (docs/judging WB2-06).
fn keep_private(machine: &dyn Machine, about: &WayAbout, command: &Command, path: &str) -> bool {
    let removing = matches!(command, Command::RemoveFile { .. });
    command.holds_a_secret() || machine.is_private(about, path).unwrap_or(removing)
}

fn put_back(saved: &SavedFile) -> Command {
    match &saved.old {
        Some(old) if saved.secret => Command::write_file(&saved.path, old.clone()).hiding(old),
        Some(old) => Command::write_file(&saved.path, old.clone()),
        None => Command::remove_file(&saved.path),
    }
}

fn carry_out(machine: &dyn Machine, journal: &Journal, plan: &str, way: &WayAbout, command: &Command, report: &mut UndoReport) {
    let _ = journal.note(plan, &format!("undo ran: {}", command.short()));
    if let Err(why) = machine.run(way, command) {
        let _ = journal.note(plan, &format!("undo failed: {why}"));
        report.failures.push(why);
    }
}

// ------------------------------------------------ the state view (ST-5)

/// The undo record: none, or one change in flight with the old contents
/// of every file it rewrote. Those contents may hold any secret, so only
/// the record's file and size are ever shown.
pub static UNDO_RECORD: state::Table = state::Table {
    id: "undo-record",
    plain: "What to put back",
    expert: "pending-apply.json: the undo record of the change in flight",
    row: "the change in flight: its plan, its job and way, and each step done with the old contents of each file it rewrote",
    columns: &[
        state::Column { key: "file", plain: "File", expert: "path", shown: state::Shown::Open },
        state::Column { key: "bytes", plain: "Size", expert: "bytes", shown: state::Shown::Open },
        state::Column { key: "contents", plain: "Old contents", expert: "steps done, with old files", shown: state::Shown::Secret },
    ],
    held: state::Held::Disk,
    cap: state::Cap::Constant("RECORD_ANSWERS answers of answer_limit_kib", RECORD_ANSWERS),
    steps: &[
        state::Touch { at: state::At::Stage(Stage::Apply), writes: true, function: "Pending::save" },
        state::Touch { at: state::At::Stage(Stage::Keep), writes: true, function: "Pending::clear" },
        state::Touch { at: state::At::Start, writes: false, function: "recover" },
    ],
    source: file!(),
};

impl Pending {
    /// The undo record as a table: whether it is there and its size, never
    /// what it holds; at most `rows` rows copied out (0 for the list).
    pub fn state(&self, rows: usize) -> (state::Counted, Vec<state::Row>) {
        let found = self.path.as_ref().and_then(|p| std::fs::metadata(p).ok().map(|m| (p, m.len())));
        let bytes = found.map_or(0, |(_, size)| usize::try_from(size).unwrap_or(usize::MAX));
        let mut counted = state::Counted::new(&UNDO_RECORD, usize::from(found.is_some()), bytes);
        counted.fullest = self.path.as_ref().map(|_| usize::try_from(self.limit).unwrap_or(usize::MAX));
        let row = found
            .filter(|_| rows > 0)
            .map(|(path, size)| state::Row::new().cell("file", path.display().to_string()).cell("bytes", size.to_string()));
        (counted, row.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulated::Simulated;
    use wick_core::{Allow, Change};

    const TEST: WayAbout = WayAbout {
        job: "test",
        id: "test",
        title: "test",
        trade_off: "",
        reads: &[],
        changes: &[
            Change::high(Allow::Program { program: "systemctl", args: &["restart", "hostapd@*.service"] }, "restarts"),
            Change::high(Allow::Program { program: "nmcli", args: &["connection", "up", "*"] }, "restarts"),
            Change::high(Allow::File { path: "/etc/hostapd/*.conf" }, "sets the radio"),
            Change::low(Allow::File { path: "/etc/NetworkManager/dnsmasq-shared.d/*.conf" }, "writes a list"),
        ],
        needs: &[],
        source: "",
    };

    const CONF: &str = "/etc/hostapd/wlp3s0.conf";
    const LIMIT: usize = 4 * 1024 * 1024;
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

    fn applied(board: &Simulated, journal: &Journal, pending: &Pending) -> Applied {
        match apply(board, journal, pending, "p-1", &TEST, &wifi_plan()) {
            Ok(applied) => applied,
            Err(failure) => panic!("apply failed: {}", failure.says),
        }
    }

    #[test]
    fn apply_runs_every_command_in_order() {
        let board = Simulated::new();
        applied(&board, &Journal::in_memory(), &Pending::nowhere());
        assert_eq!(shorts(&board), ["write /etc/hostapd/wlp3s0.conf (2 lines)", "systemctl restart hostapd@wlp3s0.service"]);
        assert!(board.file(CONF).is_some_and(|text| text.starts_with("ssid=New")));
    }

    #[test]
    fn undo_puts_the_old_file_back_before_restarting() {
        let board = Simulated::new();
        let before = board.file(CONF);
        let journal = Journal::in_memory();
        let done = applied(&board, &journal, &Pending::nowhere());
        assert!(undo(&board, &journal, &Pending::nowhere(), done, "nobody pressed Keep").complete());
        assert_eq!(board.file(CONF), before);
        assert_eq!(shorts(&board)[2..], ["write /etc/hostapd/wlp3s0.conf (40 lines)", "systemctl restart hostapd@wlp3s0.service"]);
    }

    #[test]
    fn undoing_a_removal_brings_the_file_back() {
        let board = Simulated::new();
        let before = board.file(CONF);
        let plan = Plan::new(vec![Step::new("Remove the file").run(Command::remove_file(CONF))]);
        let journal = Journal::in_memory();
        let Ok(done) = apply(&board, &journal, &Pending::nowhere(), "p-1", &TEST, &plan) else { panic!("apply failed") };
        assert_eq!(board.file(CONF), None);
        assert!(undo(&board, &journal, &Pending::nowhere(), done, "test").complete());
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
        let failure = apply(&board, &Journal::in_memory(), &Pending::nowhere(), "p-2", &TEST, &plan).err();
        let Some(failure) = failure else { panic!("the plan should have failed") };
        assert!(failure.says.contains("Step 2 (Restart the home network) failed"));
        assert!(failure.undo.complete());
        assert_eq!(board.file(SNIPPET), None, "the file that did not exist is removed again");
    }

    #[test]
    fn undo_keeps_going_when_an_undo_command_fails_and_reports_it() {
        let board = Simulated::new();
        let journal = Journal::in_memory();
        let done = applied(&board, &journal, &Pending::nowhere());
        board.fail_when("restart");
        let report = undo(&board, &journal, &Pending::nowhere(), done, "the owner asked");
        assert_eq!(report.failures.len(), 1);
        assert!(board.file(CONF).is_some_and(|text| text.contains("ssid=Wick")), "the file still went back");
    }

    #[test]
    fn the_journal_never_holds_a_password() {
        let board = Simulated::new();
        let journal = Journal::in_memory();
        let done = applied(&board, &journal, &Pending::nowhere());
        undo(&board, &journal, &Pending::nowhere(), done, "test");
        let all = journal.recent(100).join("\n");
        assert!(!all.contains("new-secret-pass"));
        assert!(!all.contains("example-passphrase"), "nor the old password from the restored file");
        assert!(all.contains("p-1 undone"));
    }

    #[test]
    fn an_undeclared_file_is_neither_read_nor_written() {
        let board = Simulated::new();
        let plan = Plan::new(vec![Step::new("Write somewhere odd").run(Command::write_file("/etc/hostapd/../passwd", "x"))]);
        let failure = apply(&board, &Journal::in_memory(), &Pending::nowhere(), "p-1", &TEST, &plan).err();
        assert!(failure.is_some_and(|f| f.says.contains("could not keep a copy") && f.says.contains("Refused")));
        assert!(board.ran().is_empty());
    }

    #[test]
    fn a_crash_before_keep_is_undone_at_the_next_start() {
        let folder = std::env::temp_dir().join(format!("wick-pending-test-{}", std::process::id()));
        let record = folder.join("pending-apply.json");
        let board = Simulated::new();
        let before = board.file(CONF);
        let journal = Journal::in_memory();
        let done = applied(&board, &journal, &Pending::in_file(record.clone(), LIMIT));
        assert!(record.exists(), "the undo record is on disk while the plan waits for keep");
        drop(done); // wickd stops: the Applied value in memory is lost.

        let find = |job: &str, way: &str| (job == "test" && way == "test").then_some(TEST);
        let recovered =
            recover(&board, &journal, &Pending::in_file(record.clone(), LIMIT), &find, "wickd stopped before anyone pressed Keep");
        assert!(matches!(recovered, Recovery::Undone { ref plan, ref report, .. } if plan == "p-1" && report.complete()));
        assert_eq!(board.file(CONF), before, "the old file is back");
        assert!(!record.exists(), "the record is gone once undone");
        assert!(journal.recent(100).join("\n").contains("wickd stopped before anyone pressed Keep"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A step that only runs a program (sets a name, adds a route) leaves no
    /// file to put back: its undo commands are all there is. The record on
    /// disk must say the step started before its program runs, or a stop in
    /// the keep window leaves the change in place while the journal says
    /// "undone" (research-blackbox.md C1).
    #[test]
    fn a_crash_after_a_step_that_only_ran_a_program_still_runs_its_undo() {
        let folder = std::env::temp_dir().join(format!("wick-pending-program-test-{}", std::process::id()));
        let record = folder.join("pending-apply.json");
        let board = Simulated::new();
        let journal = Journal::in_memory();
        let up = Command::program("nmcli", &["connection", "up", "wick-lan"]);
        let plan = Plan::new(vec![Step::new("Bring the home network up").run(up).undo(restart())]);
        let done = apply(&board, &journal, &Pending::in_file(record.clone(), LIMIT), "p-3", &TEST, &plan);
        assert!(done.is_ok(), "the plan applies");
        drop(done); // wickd stops in the keep window.

        let find = |job: &str, way: &str| (job == "test" && way == "test").then_some(TEST);
        let recovered = recover(&board, &journal, &Pending::in_file(record.clone(), LIMIT), &find, "wickd stopped");
        assert!(matches!(recovered, Recovery::Undone { ref report, .. } if report.complete()));
        assert_eq!(
            shorts(&board).last().map(String::as_str),
            Some("systemctl restart hostapd@wlp3s0.service"),
            "the step's undo ran after the stop"
        );
        assert!(journal.recent(100).join("\n").contains("undo ran: systemctl restart hostapd@wlp3s0.service"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A handover's old way: it may change only its own file and restart
    /// its own program, which the plan's way (`TEST`) may not.
    const OLD: WayAbout = WayAbout {
        id: "old",
        changes: &[
            Change::high(Allow::File { path: "/etc/systemd/resolved.conf.d/*.conf" }, "sets the old way's servers"),
            Change::high(Allow::Program { program: "systemctl", args: &["restart", "systemd-resolved.service"] }, "restarts the old way"),
        ],
        ..TEST
    };

    const OLD_FILE: &str = "/etc/systemd/resolved.conf.d/wick.conf";

    /// The old way's file comes off (as the old way), then the plan's own
    /// Wi-Fi step runs (as `TEST`).
    fn handover_plan(board: &Simulated) -> Plan {
        assert!(board.run(&OLD, &Command::write_file(OLD_FILE, "[Resolve]\nDNS=9.9.9.9\n")).is_ok());
        let resolved = || Command::program("systemctl", &["restart", "systemd-resolved.service"]);
        let stop = vec![Step::new("Take the old way's file off").run(Command::remove_file(OLD_FILE)).run(resolved()).undo(resolved())];
        wick_core::Proposal::handover(OLD, TEST, "{}".into(), stop, wifi_plan()).plan().clone()
    }

    #[test]
    fn a_handover_runs_and_undoes_each_step_with_its_own_ways_declaration() {
        let board = Simulated::new();
        let plan = handover_plan(&board);
        let journal = Journal::in_memory();
        let done = apply(&board, &journal, &Pending::nowhere(), "p-h", &TEST, &plan).unwrap_or_else(|f| panic!("{}", f.says));
        assert_eq!(board.file(OLD_FILE), None, "the old way's file came off, run as the old way");
        let report = undo(&board, &journal, &Pending::nowhere(), done, "nobody pressed Keep");
        assert!(report.complete(), "{:?}", report.failures);
        assert_eq!(board.file(OLD_FILE).as_deref(), Some("[Resolve]\nDNS=9.9.9.9\n"), "undo put it back as the old way");
        assert_eq!(shorts(&board).last().map(String::as_str), Some("systemctl restart systemd-resolved.service"));
    }

    #[test]
    fn after_a_crash_a_handover_is_undone_with_both_ways_found_again() {
        let folder = std::env::temp_dir().join(format!("wick-pending-handover-{}", std::process::id()));
        let record = folder.join("pending-apply.json");
        let board = Simulated::new();
        let plan = handover_plan(&board);
        let journal = Journal::in_memory();
        let pending = Pending::in_file(record.clone(), LIMIT);
        drop(apply(&board, &journal, &pending, "p-h", &TEST, &plan).unwrap_or_else(|f| panic!("{}", f.says)));
        let text = std::fs::read_to_string(&record).unwrap_or_default();
        assert!(text.contains("\"way\":\"old\""), "the record says which way the step ran as");
        let only_test = |job: &str, way: &str| (job == "test" && way == "test").then_some(TEST);
        let refused = recover(&board, &journal, &pending, &only_test, "restart");
        assert!(matches!(refused, Recovery::Unrecoverable { ref why, .. } if why.contains("(old way)")), "{refused:?}");
        let kept_at = folder.join("pending-apply.unrecovered.json");
        assert!(std::fs::rename(&kept_at, &record).is_ok());
        let both = |job: &str, way: &str| match (job, way) {
            ("test", "test") => Some(TEST),
            ("test", "old") => Some(OLD),
            _ => None,
        };
        let recovered = recover(&board, &journal, &pending, &both, "restart");
        assert!(matches!(recovered, Recovery::Undone { ref report, .. } if report.complete()), "{recovered:?}");
        assert_eq!(board.file(OLD_FILE).as_deref(), Some("[Resolve]\nDNS=9.9.9.9\n"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_record_on_disk_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("wick-pending-mode-{}", std::process::id()));
        let record = folder.join("pending-apply.json");
        applied(&Simulated::new(), &Journal::in_memory(), &Pending::in_file(record.clone(), LIMIT));
        let mode = std::fs::metadata(&record).map(|m| m.permissions().mode() & 0o777).unwrap_or(0);
        assert_eq!(mode, 0o600);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn with_no_record_there_is_nothing_to_recover() {
        let pending = Pending::in_file(std::env::temp_dir().join("wick-no-such-pending.json"), LIMIT);
        assert_eq!(recover(&Simulated::new(), &Journal::in_memory(), &pending, &|_, _| None, "test"), Recovery::Nothing);
    }

    #[test]
    fn a_record_too_big_to_read_back_stops_the_apply_before_the_next_command() {
        let folder = std::env::temp_dir().join(format!("wick-pending-big-{}", std::process::id()));
        let record = folder.join("pending-apply.json");
        let tiny = Pending::in_file(record.clone(), 64);
        let board = Simulated::new();
        let failure = apply(&board, &Journal::in_memory(), &tiny, "p-1", &TEST, &wifi_plan()).err();
        assert!(failure.is_some_and(|f| f.says.contains("larger than wickd reads back after a crash")));
        assert!(board.ran().is_empty(), "nothing ran, because a crash could not have been undone");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_unreadable_record_is_moved_aside_and_never_overwritten() {
        let folder = std::env::temp_dir().join(format!("wick-pending-broken-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&folder);
        let record = folder.join("pending-apply.json");
        assert!(std::fs::write(&record, "{ broken").is_ok());
        let pending = Pending::in_file(record.clone(), LIMIT);
        let journal = Journal::in_memory();
        let found = recover(&Simulated::new(), &journal, &pending, &|_, _| None, "test");
        let kept = folder.join("pending-apply.unrecovered.json");
        assert!(matches!(&found, Recovery::Unrecoverable { kept_at, .. } if *kept_at == kept));
        assert!(!record.exists() && std::fs::read_to_string(&kept).is_ok_and(|t| t == "{ broken"));
        assert!(journal.recent(5).join("\n").contains("could not be undone"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn undoing_a_removal_puts_the_file_back_owner_only_when_its_mode_is_unknown() {
        let board = Simulated::new();
        let plan = Plan::new(vec![Step::new("Remove the file").run(Command::remove_file(CONF))]);
        let journal = Journal::in_memory();
        let Ok(done) = apply(&board, &journal, &Pending::nowhere(), "p-1", &TEST, &plan) else { panic!("apply failed") };
        assert!(undo(&board, &journal, &Pending::nowhere(), done, "test").complete());
        let put_back = board.ran().into_iter().rev().find(|c| matches!(c, Command::WriteFile { .. }));
        assert!(put_back.is_some_and(|c| c.holds_a_secret()), "written back owner-only, and hidden in the journal");
    }
}
