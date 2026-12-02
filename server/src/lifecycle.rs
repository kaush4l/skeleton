//! The lifecycle: the one place every page and every MCP call goes through.
//!
//! look -> choose -> check -> plan -> apply -> keep (or undo)
//!
//! Pages and the MCP endpoint never touch a job, the machine or a file
//! directly; they call these methods. That is how a person and an agent get
//! exactly the same checks, the same plans, the same observe-mode refusal,
//! the same keep timer and the same journal (docs/standard.md D-06).
//!
//! What it holds: every job (as a [`Concept`]), the machine, the journal,
//! the pending-apply record, the [`Keeper`] (core's apply-keep-undo rules),
//! the plans shown but not yet applied, and the one change in flight.
//!
//! The rules it adds on top of core:
//!
//! - **Mode.** In observe mode (the default) nothing is applied.
//! - **Plans are single-use and short-lived.** A plan has a random id; it
//!   can be applied once, within the plan lifetime. Applying a plan forgets
//!   every other one (they were made against an older machine); saving a
//!   job's settings forgets that job's other plans. An asker keeps one plan
//!   per job (a newer one replaces it), and the once-a-second tick lets go
//!   of plans too old to apply and of looks no page will reuse, so what
//!   wickd holds comes back down (research RQ-H4). Plans and looks are
//!   shared (`Arc`) with the pages that show them, never copied.
//! - **Agents** (docs/standard.md D-04, D-07). An agent may apply only plans
//!   it proposed, one change at a time, and not again until the
//!   `agent_apply_pause_seconds` parameter has passed since its last change
//!   ended. A plan that is high impact (any step rated high by its way's
//!   declaration, or a change to an advanced setting) waits for the owner,
//!   who approves it on the page. An agent may keep only a low-impact
//!   change it applied itself, and undo only its own change.
//! - **Settings are saved on Keep**, never before, owner-only. Keep either
//!   finishes completely (settings saved and the undo record removed) or the
//!   change is undone and the old settings stay: never a machine and a
//!   settings file that disagree.
//! - **After a crash or a panic** (in an apply, a keep or an undo) the undo
//!   record undoes the change, so the keeper never waits for a change
//!   nobody holds. If that cannot be done fully, applying stays off until
//!   the owner has looked (the reason is on every page and in the journal).
//! - **Only a plan changes the machine.** Apply, keep and undo here are
//!   the one road; the few other places in wickd that write on the machine
//!   are named, with why, in the test
//!   `only_a_plan_changes_the_machine_except_the_places_named_here`.
//! - **The clock** (a schedule the owner approved, `schedule.rs`) applies
//!   and keeps through the same path, as its own actor: only a plan the
//!   owner approved when the line was made, and only in apply mode.
//! - **A restore** changes no kept settings: the backup job leaves each
//!   job's restored settings in `/etc/wick/restored/`, and each job's own
//!   plan, applied and kept here like any other, is what uses them
//!   (docs/judging WB2-03). Nothing here reads that folder.
//! - **Standing approvals** (what each standing order was approved to run,
//!   for a job whose declaration asks through `AfterKeep`) are worked out
//!   when that job's plan is made, shown on its plan page, and kept only
//!   when the owner keeps that plan ([`standing`], ARCH-12).
//! - **Looks run outside the lock** (docs/judging WB2-07). A look may run
//!   commands for many seconds (diagnostics pings), so the server does not
//!   hold the lifecycle while it runs: [`Lifecycle::order_look`] hands out a
//!   copy of the job with the same settings, the copy looks with no lock
//!   held ([`LookOrder::run`]), and [`Lifecycle::take_look`] gives the
//!   answers back to the job, which reads them without running anything.
//!   A look ordered before a change was applied, kept or undone is dropped
//!   when it comes back (research RQ-M2). Only a caller that did not look
//!   first looks while holding the lock.
//! - **Plans belong to the token that proposed them** (docs/judging
//!   WB2-09): an agent may apply only a plan its own token proposed, and
//!   keep or undo only a change its own token applied.
//! - **Time** is passed in by the caller (time since the server started),
//!   so the keep deadline is tested with plain numbers.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use wick_core::plan::HIDDEN;
use wick_core::screen::{changed_fields, file_changes_hiding, job_screen, not_built_screen, proposal_screen, Changed, FileChange};
use wick_core::{
    About, Action, AfterKeep, Answers, AtRestart, Command, Event, Impact, KeepState, Keeper, Look, Node, Offer, Order, Proposal, Stage,
    Status, UndoReason, WayAbout,
};
use wick_router::applier::{self, Applied, Pending, Recovery, UndoReport};
use wick_router::files::{read_own, write_private};
use wick_router::journal::Journal;
use wick_router::layout::{elsewhere, Layout};
use wick_router::machine::Machine;
use wick_router::{registry, Concept};

use crate::config::{Autonomy, Mode, Scope, TOKEN_NAME_MOST};
use crate::secrets;

mod endings;
mod hidden;
pub mod said;
pub mod standing;
#[cfg(test)]
use endings::ENDINGS_KEPT;
pub use endings::{Dropped, Ended, How, LastUndo, UndoCause, UNKNOWN_PLAN};
use hidden::{fields_after, secret_values, secrets_changed, HIDDEN_WHY};
use said::HANDED_LOOK_WAIT;
pub use said::{draw_picture, Asking, Fresh, LookOrder, Looked, Said, ANSWERS_KEPT_MOST, SURVEY_KEPT};
use standing::{Approval, LinesOf, Standing};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

// A panic in an apply, a keep or an undo is caught here and the change is
// undone from its record (`catch_unwind`), which needs panics to unwind.
// Built with `panic = "abort"`, a bug would leave a change on the machine
// with nobody waiting for Keep until the next start (research RQ-M3).
#[cfg(panic = "abort")]
compile_error!("wickd needs panic = \"unwind\": the lifecycle undoes a change after a panic (server/src/lifecycle.rs).");

/// The most a job's settings file may be.
const LONGEST_SETTINGS: u64 = 256 * 1024;

/// How many hex characters of randomness a plan id carries (128 bits).
const PLAN_ID_HEX: usize = 32;

/// How much of an unknown job id a refusal repeats.
const LONGEST_ECHO: usize = 40;

/// An agent token's name, kept in a small fixed box so an [`Actor`] stays a
/// plain value that is copied, never shared. Token names are at most
/// [`TOKEN_NAME_MOST`] plain characters (`config.rs` checks them when they
/// are made); anything longer is cut.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TokenName {
    bytes: [u8; TOKEN_NAME_MOST],
    length: usize,
}

impl TokenName {
    pub const fn new(name: &str) -> TokenName {
        let given = name.as_bytes();
        let mut bytes = [0u8; TOKEN_NAME_MOST];
        let mut length = 0;
        while length < given.len() && length < TOKEN_NAME_MOST {
            bytes[length] = given[length];
            length += 1;
        }
        TokenName { bytes, length }
    }

    pub fn as_str(&self) -> &str {
        self.bytes.get(..self.length).and_then(|b| std::str::from_utf8(b).ok()).unwrap_or_default()
    }
}

impl std::fmt::Debug for TokenName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Who asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor {
    /// A person logged in on the pages.
    Owner,
    /// An agent with an MCP token: what that token may do, and its name.
    Agent(Scope, TokenName),
    /// wickd's clock, running a standing order the owner approved.
    Clock,
    /// wickd at boot, putting back settings the owner kept (`wickd
    /// apply-kept`, `boot.rs`).
    Boot,
}

impl Actor {
    pub fn says(self) -> &'static str {
        match self {
            Actor::Owner => "the owner",
            Actor::Agent(..) => "the agent (MCP token)",
            Actor::Clock => "a schedule the owner approved",
            Actor::Boot => "wickd at boot, putting back what the owner kept",
        }
    }

    pub fn is_agent(self) -> bool {
        matches!(self, Actor::Agent(..))
    }

    /// The same agent token as `other`? (False when either is not an agent.)
    fn same_token_as(self, other: Actor) -> bool {
        matches!((self, other), (Actor::Agent(_, mine), Actor::Agent(_, theirs)) if mine == theirs)
    }
}

/// The rules the server was started with.
#[derive(Clone, Debug)]
pub struct Rules {
    pub mode: Mode,
    pub keep_window: Duration,
    pub plan_lifetime: Duration,
    /// The most plans each asker (the owner, each agent token, the clock,
    /// boot) keeps; the asker's oldest is forgotten first (SEC-7).
    pub most_plans: usize,
    pub look_cache: Duration,
    pub agent_autonomy: Autonomy,
    /// After an agent's change ends, how long before it may apply another.
    pub agent_pause: Duration,
    /// `wickd.json`'s `without_wicks_firewall`: the owner says another
    /// firewall guards this router, so high-impact plans need not wait for
    /// wick's gatekeeper.
    pub without_wicks_firewall: bool,
    pub answers_kept_most: usize,
    pub survey_kept: Duration,
}

/// A plan that was shown and may be applied.
pub struct Planned {
    pub id: String,
    pub job: String,
    /// Shared, so a page or a tool that shows the plan holds it without
    /// copying the files it writes (research RQ-H4).
    pub proposal: Arc<Proposal>,
    pub by: Actor,
    /// An agent asked to apply it, and it waits for the owner.
    pub waiting_for_owner: bool,
    /// For a job that holds standing orders: what each order would run,
    /// which Keep turns into their approvals.
    pub approvals: Vec<Approval>,
    /// The job's secret values before and after this plan, read from its
    /// settings files when it was made: "What changes" hides every one of
    /// them, on both sides ([`Lifecycle::file_changes`]). Never shown.
    hidden: Vec<String>,
    made: Duration,
}

/// The one change applied and not yet kept.
struct InFlight {
    applied: Applied,
    job: String,
    settings: String,
    by: Actor,
    impact: Impact,
    approvals: Vec<Approval>,
    /// What the job's page warned about before the change ran
    /// ([`Lifecycle::attention`]); Keep names only what is new (UI-10).
    attention_before: Vec<String>,
}

/// What applying did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing needed to run; the settings were saved.
    Saved,
    /// The steps ran; keep or undo within this many seconds.
    Applied { seconds: u64 },
    /// An agent's high-impact plan now waits for the owner.
    WaitingForOwner,
}

/// What a change wickd makes by itself came to (the clock, boot): it is
/// planned, checked, applied and kept at once, with nobody to press Keep
/// ([`Lifecycle::apply_and_keep`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ByItself {
    /// No plan could be made, and why.
    NotPlanned(String),
    /// Planned, but not run, and why (its problems, the actor's own check,
    /// a refusal).
    NotRun(String),
    /// Not run because the job's check stopped to tell the owner something,
    /// and nothing is wrong (W-4): what it tells.
    Told(String),
    /// The machine and the settings already are as asked: nothing ran.
    AlreadySo,
    /// Nothing needed to run; the settings were saved.
    Saved,
    /// It ran and was kept.
    Kept { plan: String, steps: usize },
    /// It ran but could not be kept, so it was undone, and why.
    Undone(String),
}

/// A job's look kept for reuse: when its oldest answer was read, which
/// answers it used, and whether it was handed in by a look outside the
/// lock and not used yet (the next look takes it whatever its age, so a
/// page drawn right after its look never looks twice).
struct Cached {
    when: Duration,
    /// Shared with every page drawn from it, never copied (research RQ-H4);
    /// each answer is the one [`Said`] keeps for its question (P-24).
    answers: Arc<Answers>,
    handed: bool,
    /// The first card of the job's page drawn from this look, kept with it
    /// for the Status page ([`Lifecycle::first_card`]).
    first_card: Option<Node<Action>>,
}

pub struct Lifecycle {
    machine: Arc<dyn Machine>,
    concepts: Vec<Concept>,
    layouts: Vec<Layout>,
    looked: BTreeMap<String, Cached>,
    /// What the machine said, once per question, shared by every job's look
    /// (P-24). It counts how many times everything was forgotten (after
    /// each change): a look ordered before the latest forgetting read the
    /// machine as it was before that change, so [`Lifecycle::take_look`]
    /// drops it (research RQ-M2). The settings alone cannot tell: they
    /// change only on Keep.
    said: Arc<Said>,
    journal: Journal,
    pending: Pending,
    /// core's keep rules, holding the one change in flight while it waits
    /// for Keep: the only record of it (research RQ-M3, P-1).
    keeper: Keeper<InFlight>,
    plans: Vec<Planned>,
    /// How plans ended that ran or were decided (kept, saved, undone,
    /// failed, turned down), newest last; at most [`ENDINGS_KEPT`].
    ended: Vec<Ended>,
    /// Plans let go before they ran, newest last; at most [`ENDINGS_KEPT`].
    dropped: Vec<Ended>,
    settings_dir: PathBuf,
    rules: Rules,
    /// Why applying is off until the owner has looked, if it is.
    blocked: Option<String>,
    /// When the agent's last change ended (kept, undone or saved).
    agent_last_change: Option<Duration>,
    /// What wickd may run by itself, approved in advance (ARCH-12).
    standing: Standing,
    /// Jobs whose settings file could not be read or loaded at boot, with
    /// why (only [`Lifecycle::start_at_boot`] leaves a job out).
    left_out: Vec<(String, String)>,
    /// Whether wick's guard ran when the pages last asked, and when that
    /// was ([`Lifecycle::guard_banner`]); forgotten after every change.
    guard_seen: Option<(Duration, Result<bool, String>)>,
    /// Jobs with no settings file yet (a first start), not adopted yet:
    /// each is adopted from the machine the first time it is looked at, or
    /// in the background once wickd listens ([`Lifecycle::adopt_one`]), so
    /// the first start asks the machine nothing before it serves (BD-06).
    unadopted: Vec<String>,
    /// The last change undone, and why ([`Lifecycle::last_undo`]).
    last_undo: Option<LastUndo>,
}

/// How long the pages reuse "wick's guard runs" (or not) before reading
/// the machine again; every apply, keep or undo reads it again at once.
/// An apply itself always reads it fresh ([`NO_GUARD`]).
const GUARD_FACT_REUSE: Duration = Duration::from_secs(15);

/// How a start treats each job's settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Loading {
    /// wickd serving: a file that cannot be read stops the start (wickd
    /// does not guess), and a job with no file adopts what runs and saves
    /// it.
    Strict,
    /// `wickd apply-kept` at boot (docs/judging WB2-01): a job whose file
    /// cannot be read or loaded is left out, with why, and the rest go on;
    /// nothing is adopted or written, because before the network the
    /// machine is not yet as it will be.
    AtBoot,
}

/// The few places wickd writes on the machine outside a plan, each named
/// with why (P-2): every other change is a plan's step, applied, kept or
/// undone here. Each place may only write or only remove a file, as its
/// way declared; the machine checks the declaration again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutsideAPlan {
    /// The health checks' results file, on every due round: a reading, not
    /// a setting.
    HealthResults,
    /// The names wickd's pages answer to, at start: wickd's own file.
    AdminNames,
    /// A new tunnel end's one-time file, once the owner has seen it.
    ShownTunnelEnd,
    /// A standing order's due note, before it runs, so it runs once.
    DueNote,
}

/// Write on the machine outside a plan, for one of the named reasons only.
pub fn outside_a_plan(machine: &dyn Machine, why: OutsideAPlan, way: &WayAbout, command: &Command) -> Result<String, String> {
    let fits = match why {
        OutsideAPlan::HealthResults | OutsideAPlan::AdminNames => matches!(command, Command::WriteFile { .. }),
        OutsideAPlan::ShownTunnelEnd | OutsideAPlan::DueNote => matches!(command, Command::RemoveFile { .. }),
    };
    if !fits {
        return Err(format!("Refused: `{}` is not what wickd may do outside a plan for {why:?}.", command.short()));
    }
    machine.run(way, command)
}

/// Why a high-impact plan waits while wick's gatekeeper is not running.
pub const NO_GUARD: &str = "wick's gatekeeper is not running: turn it on first on the Gatekeeper page, or set \"without_wicks_firewall\": true in wickd.json if another firewall guards this router.";

const OBSERVE: &str = "Apply is switched off: wickd runs in observe mode, so it looks and plans but changes nothing. The owner can turn on apply mode in wickd.json (\"mode\": \"apply\").";

impl Lifecycle {
    /// Start: undo any change a crash left un-kept, check what each way
    /// needs, then load each job's settings (or adopt what is running, the
    /// first time, and save it). A settings file that cannot be read stops
    /// the start: wickd does not guess.
    pub fn start(
        machine: Box<dyn Machine>,
        settings_dir: PathBuf,
        journal: Journal,
        pending: Pending,
        layouts: Vec<Layout>,
        rules: Rules,
    ) -> Result<Lifecycle, String> {
        Lifecycle::begin(machine, settings_dir, journal, pending, layouts, rules, Loading::Strict)
    }

    /// Start for `wickd apply-kept` at boot: as [`Lifecycle::start`], but a
    /// job whose settings file cannot be read or loaded is left out
    /// ([`Lifecycle::left_out`]) instead of stopping every other job, and
    /// nothing is adopted or saved.
    pub fn start_at_boot(
        machine: Box<dyn Machine>,
        settings_dir: PathBuf,
        journal: Journal,
        pending: Pending,
        layouts: Vec<Layout>,
        rules: Rules,
    ) -> Result<Lifecycle, String> {
        Lifecycle::begin(machine, settings_dir, journal, pending, layouts, rules, Loading::AtBoot)
    }

    fn begin(
        machine: Box<dyn Machine>,
        settings_dir: PathBuf,
        journal: Journal,
        pending: Pending,
        layouts: Vec<Layout>,
        rules: Rules,
        loading: Loading,
    ) -> Result<Lifecycle, String> {
        let keeper = Keeper::new(rules.keep_window);
        let mut life = Lifecycle {
            machine: Arc::from(machine),
            concepts: registry::built(),
            layouts,
            looked: BTreeMap::new(),
            said: Arc::new(Said::new(rules.answers_kept_most).keeping_surveys(rules.survey_kept)),
            journal,
            pending,
            keeper,
            plans: Vec::new(),
            ended: Vec::new(),
            dropped: Vec::new(),
            settings_dir,
            rules,
            blocked: None,
            agent_last_change: None,
            standing: Standing::default(),
            left_out: Vec::new(),
            guard_seen: None,
            unadopted: Vec::new(),
            last_undo: None,
        };
        let recovery = applier::recover(
            life.machine.as_ref(),
            &life.journal,
            &life.pending,
            &registry::find_way,
            "wickd stopped before anyone pressed Keep",
        );
        life.after_recovery(recovery);
        if life.blocked.is_none() {
            if let Some(kept) = life.pending.unrecovered_path().filter(|p| p.exists()) {
                life.blocked = Some(format!(
                    "Apply is off: a change from before a stop could not be undone automatically, and its record is still at {}. Check the machine, then remove that file and start wickd again.",
                    kept.display()
                ));
            }
        }
        let machine = life.machine.as_ref();
        let mut left_out = Vec::new();
        let mut unadopted = Vec::new();
        for concept in &mut life.concepts {
            concept.probe(&|thing| machine.has(thing));
            let id = concept.about().id;
            let path = life.settings_dir.join(format!("{id}.json"));
            let read = read_own(&path, LONGEST_SETTINGS).and_then(|text| match text {
                Some(text) => concept.load(&text).map(|()| true),
                None => Ok(false),
            });
            match (read, loading) {
                (Ok(true), _) | (Ok(false), Loading::AtBoot) => {}
                // Adopted later, when first looked at or in the background
                // (BD-06): nothing is asked of the machine before wickd
                // listens.
                (Ok(false), Loading::Strict) => unadopted.push(id.to_string()),
                (Err(why), Loading::Strict) => return Err(why),
                (Err(why), Loading::AtBoot) => left_out.push((id.to_string(), why)),
            }
        }
        life.left_out = left_out;
        life.unadopted = unadopted;
        let _ = life.journal.note("-", "wickd started");
        Ok(life)
    }

    /// Adopt one job that has no settings file yet from what runs on the
    /// machine, and keep the adopted settings, so nothing changes until the
    /// owner changes it. Nothing when it was adopted or loaded already.
    fn adopt_now(&mut self, id: &str) {
        let Some(at) = self.unadopted.iter().position(|u| u == id) else { return };
        self.unadopted.remove(at);
        let machine = self.machine.as_ref();
        let Some(concept) = self.concepts.iter_mut().find(|c| c.about().id == id) else { return };
        concept.adopt(&mut |way, look| machine.look(way, look));
        let path = self.settings_dir.join(format!("{id}.json"));
        if let Err(why) = write_private(&path, &concept.settings()) {
            eprintln!("wickd: {why} The adopted settings for {id} are kept in memory only.");
        }
    }

    /// Adopt the next job that has no settings file yet: wickd calls this
    /// in the background once it listens, one job per call, so a page asked
    /// for meanwhile waits for one job at most. `false` when none is left.
    pub fn adopt_one(&mut self) -> bool {
        match self.unadopted.first().cloned() {
            Some(id) => {
                self.adopt_now(&id);
                true
            }
            None => false,
        }
    }

    /// How many jobs still wait to be adopted (a first start only).
    #[cfg(test)]
    pub fn waiting_to_adopt(&self) -> usize {
        self.unadopted.len()
    }

    /// The jobs a start at boot left out, each with why its settings file
    /// could not be used.
    pub fn left_out(&self) -> &[(String, String)] {
        &self.left_out
    }

    /// What a recovery (at start, or after a panic) means for applying.
    fn after_recovery(&mut self, recovery: Recovery) {
        match recovery {
            Recovery::Nothing => {}
            Recovery::Undone { plan, job, report } if report.complete() => {
                eprintln!("wickd: plan {plan} was applied but never kept; it was undone.");
                self.remember_undo(&plan, &job, UndoCause::StoppedBeforeKeep, true);
            }
            Recovery::Undone { plan, job, report } => {
                self.remember_undo(&plan, &job, UndoCause::StoppedBeforeKeep, false);
                let says = format!(
                    "Apply is off: plan {plan} was undone after a stop, but some undo commands failed ({}). The machine may not be as it was; check it (the journal lists every command), then start wickd again.",
                    report.failures.join(" ")
                );
                eprintln!("wickd: {says}");
                self.blocked = Some(says);
            }
            Recovery::Unrecoverable { why, kept_at } => {
                let says = format!(
                    "Apply is off: a change from before a stop could not be undone automatically ({why}). Its record is kept at {}. Check the machine, then remove that file and start wickd again.",
                    kept_at.display()
                );
                eprintln!("wickd: {says}");
                self.blocked = Some(says);
            }
        }
    }

    pub fn mode(&self) -> Mode {
        self.rules.mode
    }

    /// `wickd.json`'s `without_wicks_firewall`: the owner says another
    /// firewall guards this router. Only then does boot take wick's first
    /// guard down (`boot.rs`).
    pub fn without_wicks_firewall(&self) -> bool {
        self.rules.without_wicks_firewall
    }

    pub fn machine_name(&self) -> &'static str {
        self.machine.name()
    }

    /// The machine, for work done without holding the lifecycle (the
    /// health tick's probes).
    pub fn machine(&self) -> Arc<dyn Machine> {
        Arc::clone(&self.machine)
    }

    /// Keep the standing approvals in this file (owner-only), read the
    /// ones kept there before, and read standing orders with `lines`.
    pub fn keep_approvals_in(&mut self, path: PathBuf, lines: LinesOf) {
        if let Some(says) = self.standing.keep_in(path, lines) {
            self.note(&says);
        }
    }

    /// The standing approvals, and the note for the owner.
    pub fn standing(&self) -> &Standing {
        &self.standing
    }

    pub fn standing_mut(&mut self) -> &mut Standing {
        &mut self.standing
    }

    /// A handle to the journal, for lines written without holding the
    /// lifecycle (the guard's and the agent endpoint's notes).
    pub fn journal(&self) -> Journal {
        self.journal.clone()
    }

    pub fn concepts(&self) -> &[Concept] {
        &self.concepts
    }

    pub fn layouts(&self) -> &[Layout] {
        &self.layouts
    }

    pub fn concept(&self, id: &str) -> Option<&Concept> {
        self.concepts.iter().find(|c| c.about().id == id)
    }

    /// What wickd does once this job's plan is kept, as the job's own
    /// declaration says (`About::wickd`): the server names no job itself.
    /// What wickd does once this job's plan is kept, from the job's own
    /// declaration (`About::wickd.after_keep`).
    pub fn after_keep(&self, id: &str) -> AfterKeep {
        self.concept(id).map_or(AfterKeep::SaveSettings, |c| c.about().wickd.after_keep)
    }

    /// The keep window, in whole seconds, for sentences that name it.
    pub fn keep_seconds(&self) -> u64 {
        self.keeper.window().as_secs()
    }

    /// The last change that was undone, and why (research RQ-M5): what the
    /// pages' "undone by itself" notice and `wickd apply-kept` read, instead
    /// of matching the journal's sentences.
    pub fn last_undo(&self) -> Option<&LastUndo> {
        self.last_undo.as_ref()
    }

    fn remember_undo(&mut self, plan: &str, job: &str, cause: UndoCause, complete: bool) {
        let when = wick_router::journal::utc_timestamp(std::time::SystemTime::now());
        self.last_undo = Some(LastUndo { plan: plan.to_string(), job: job.to_string(), when, cause, complete });
        self.end(plan, job, How::Undone(cause));
    }

    /// What the job's page warns about now, after a look: each row of its
    /// first card that starts with a warning or problem badge, as "badge:
    /// what it says". Keep compares this before and after a change and
    /// names what is new: the job's own next step, in its own words (UI-10).
    fn attention(&mut self, job: &str, now: Duration) -> Vec<String> {
        let Some((_, Node::Card { children })) = self.first_card(job, now) else { return Vec::new() };
        children
            .iter()
            .filter_map(|row| match row {
                Node::Row { children, .. } => match children.split_first() {
                    Some((Node::Badge { text, status: Status::Warning | Status::Problem }, rest)) => {
                        let says: Vec<&str> = rest.iter().flat_map(Node::labels).collect();
                        Some(format!("{text}: {}", says.join(" ")))
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    /// Why applying is off until the owner has looked, if it is.
    pub fn blocked(&self) -> Option<&str> {
        self.blocked.as_deref()
    }

    /// The first card of a job's page (what the Status page shows of it),
    /// after a look. It is drawn once per look and kept with it: drawing a
    /// whole page (the Wi-Fi's channel map) on every view of the Status
    /// page, while the lifecycle is held, made those views wait for each
    /// other (RUN-7). A change forgets the looks, and with them the cards.
    pub fn first_card(&mut self, id: &str, now: Duration) -> Option<(About, Node<Action>)> {
        self.look(id, now)?;
        let about = self.concept(id)?.about();
        if let Some(card) = self.looked.get(id).and_then(|c| c.first_card.clone()) {
            return Some((about, card));
        }
        let card = self.concept(id)?.page().first_card()?.clone();
        if let Some(cached) = self.looked.get_mut(id) {
            cached.first_card = Some(card.clone());
        }
        Some((about, card))
    }

    /// Look at one job's machine state: a look handed in by
    /// [`Lifecycle::take_look`] and not used yet, or one younger than the
    /// look-cache parameter, or (for a caller that did not look first) a
    /// fresh look made here, while the caller holds the lifecycle.
    pub fn look(&mut self, id: &str, now: Duration) -> Option<Arc<Answers>> {
        self.adopt_now(id);
        if let Some(cached) = self.looked.get_mut(id) {
            if cached.handed || now.saturating_sub(cached.when) < self.rules.look_cache {
                cached.handed = false;
                return Some(Arc::clone(&cached.answers));
            }
        }
        let asking = self.said.asking(now, Fresh::Within(self.rules.look_cache));
        self.look_as(id, asking)
    }

    /// Look at one job now, on these terms: each question is answered by
    /// what the machine said lately when that is fresh enough, else asked.
    fn look_as(&mut self, id: &str, asking: Asking) -> Option<Arc<Answers>> {
        self.adopt_now(id);
        let (machine, said) = (self.machine.as_ref(), &self.said);
        let concept = self.concepts.iter_mut().find(|c| c.about().id == id)?;
        let job = concept.about().id;
        let mut when = asking.now;
        let answers = Arc::new(concept.look_shared(&mut |way, look| {
            let (answer, read) = said.ask(machine, way, look, job, asking);
            when = when.min(read);
            answer
        }));
        self.looked.insert(id.to_string(), Cached { when, answers: Arc::clone(&answers), handed: false, first_card: None });
        Some(answers)
    }

    /// What the machine said, with a page's terms for how fresh an answer
    /// must be: for reads made after the lifecycle is let go (the glance).
    pub fn said_for_a_page(&self, now: Duration) -> (Arc<Said>, Asking) {
        (Arc::clone(&self.said), self.said.asking(now, Fresh::Within(self.rules.look_cache)))
    }

    /// What the machine said, once per question, for the state view: read
    /// under its own lock, never the lifecycle's.
    #[cfg_attr(not(test), expect(dead_code, reason = "the state view (ST-4) reads it"))]
    pub fn said(&self) -> Arc<Said> {
        Arc::clone(&self.said)
    }

    /// A look to run without holding the lifecycle (docs/judging WB2-07),
    /// or `None` when no look is needed (a recent one can be reused, or
    /// there is no such job). The copy has this job's settings and the same
    /// ways missing, so it asks exactly the questions the job would.
    pub fn order_look(&self, id: &str, now: Duration) -> Option<LookOrder> {
        if self.looked.get(id).is_some_and(|c| c.handed || now.saturating_sub(c.when) < self.rules.look_cache) {
            return None;
        }
        // Not adopted yet: the look under the lock adopts it first.
        if self.unadopted.iter().any(|u| u == id) {
            return None;
        }
        let concept = self.concept(id)?;
        let missing: Vec<wick_core::Thing> = concept.ways().iter().flat_map(|w| w.missing.iter().map(|n| n.thing)).collect();
        let mut copy = registry::one(id)?;
        copy.probe(&|thing| !missing.contains(thing));
        copy.load(&concept.settings()).ok()?;
        let asking = self.said.asking(now, Fresh::Within(self.rules.look_cache));
        Some(LookOrder { copy, machine: Arc::clone(&self.machine), said: Arc::clone(&self.said), asking })
    }

    /// Give a look made outside the lock back to its job: the copy that
    /// looked takes the job's place, with what it saw, so nothing is read
    /// or worked out again under the lock, and the next
    /// [`Lifecycle::look`] of this job uses it. A look made with settings
    /// that changed in the meantime, or ordered before a change was
    /// applied, kept or undone, is dropped.
    pub fn take_look(&mut self, looked: Looked, now: Duration) {
        if looked.generation != self.said.generation() {
            return;
        }
        let job = looked.copy.about().id;
        let Some(concept) = self.concepts.iter_mut().find(|c| c.about().id == job) else { return };
        if concept.settings() != looked.copy.settings() {
            return;
        }
        *concept = looked.copy;
        let when = looked.when.min(now);
        self.looked.insert(job.to_string(), Cached { when, answers: Arc::new(looked.answers), handed: true, first_card: None });
    }

    /// A job's page (after a fresh look), or the honest page of a planned
    /// job, or `None` for an unknown id. `extra`: cards of wickd's own facts
    /// after the job's (the owner's login cards on Admin access, the
    /// journal's chain on System, the approvals on Schedules); the job draws
    /// them, the server only hands in what it alone knows.
    pub fn screen_with(&mut self, id: &str, now: Duration, extra: Option<Node<Action>>) -> Option<Node<Action>> {
        if let Some(answers) = self.look(id, now) {
            let concept = self.concept(id)?;
            let page = match extra {
                Some(extra) => Node::column(vec![concept.page(), extra]),
                None => concept.page(),
            };
            return Some(job_screen(&concept.about(), &concept.ways(), page, concept.fields(), &answers));
        }
        let planned = registry::PLANNED.iter().find(|a| a.id == id)?;
        Some(not_built_screen(planned, &elsewhere(&self.layouts, id)))
    }

    /// Check changes and make a plan. Returns the plan's id; the plan (or
    /// its problems) is then shown with [`Lifecycle::plan_screen`].
    pub fn propose(&mut self, id: &str, typed: &[(String, String)], by: Actor, now: Duration) -> Result<String, String> {
        if self.concept(id).is_none() {
            return Err(format!("There is no built job called \"{}\".", id.chars().take(LONGEST_ECHO).collect::<String>()));
        }
        // A plan is made against a fresh look: one handed in just now by a
        // look outside the lock, or one made here, in a round of its own:
        // no answer read before this plan is used, and a question the
        // plan's jobs share is asked once.
        let fresh = self.said.asking(now, Fresh::Round(self.said.round()));
        if self.looked.get(id).is_some_and(|c| c.handed) {
            self.look(id, now);
        } else {
            self.look_as(id, fresh);
        }
        let proposal = self.concept(id).map(|c| c.propose(typed)).ok_or("The job disappeared.")?;
        let plan_id = format!("p-{}", secrets::token()?.get(..PLAN_ID_HEX).unwrap_or_default());
        let note = if proposal.is_ready() {
            format!("{} proposed a change to {id}: {} step(s), {}", by.says(), proposal.plan().steps.len(), proposal.impact().says())
        } else {
            format!("{} proposed a change to {id}: {} problem(s), nothing can run", by.says(), proposal.problems().len())
        };
        // A proposal changes nothing: talk, so a flood of them cannot push
        // the oldest journal file (and its changes) out early (RUN-1).
        let _ = self.journal.note_as(wick_router::journal::Kind::Talk, &plan_id, &note);
        let approvals = if self.after_keep(id) == AfterKeep::StoreTimetableApprovals && proposal.is_ready() {
            // Each order's job is looked at afresh first, in the plan's own
            // round, so its plan is worked out against what the machine
            // does now, never a look kept for a page (K-56).
            for job in self.standing.jobs_to_look_at(proposal.settings()) {
                self.look_as(&job, fresh);
            }
            let made = wick_router::journal::utc_timestamp(std::time::SystemTime::now());
            self.standing.work_out(&self.concepts, proposal.settings(), &made)
        } else {
            Vec::new()
        };
        let hidden = self.concept(id).map(|c| secret_values(c, &proposal)).unwrap_or_default();
        // One plan per job and asker: a newer one replaces the older, so a
        // page checked again and again does not pile up plans that each
        // hold whole files (research RQ-H4).
        self.drop_plans(Dropped::Replaced, |p| p.job == id && p.by == by);
        self.plans.push(Planned {
            id: plan_id.clone(),
            job: id.to_string(),
            proposal: Arc::new(proposal),
            by,
            waiting_for_owner: false,
            approvals,
            hidden,
            made: now,
        });
        // Past the limit, this asker's own oldest plans are forgotten, never
        // another's: an agent's imports cannot push out the owner's open
        // plan, or one waiting for the owner's approval (SEC-7).
        let most = self.rules.most_plans.max(1);
        let extra = self.plans.iter().filter(|p| p.by == by).count().saturating_sub(most);
        let oldest: Vec<String> = self.plans.iter().filter(|p| p.by == by).take(extra).map(|p| p.id.clone()).collect();
        self.drop_plans(Dropped::Forgotten, |p| oldest.contains(&p.id));
        Ok(plan_id)
    }

    pub fn plan(&self, plan_id: &str) -> Option<&Planned> {
        self.plans.iter().find(|p| p.id == plan_id)
    }

    /// "What changes" in each file a plan writes, every secret hidden on
    /// both sides: what its commands mark secret, every value of the job's
    /// secret settings before and after the plan, and every setting named
    /// like a secret (round-3 judging WB3-03; `screen::file_changes_hiding`).
    /// `answers` is the job's look (the files as they are now). Pages and
    /// MCP both show this, never their own diff.
    pub fn file_changes(&self, plan_id: &str, answers: &Answers) -> Vec<FileChange> {
        let Some(planned) = self.plan(plan_id) else { return Vec::new() };
        file_changes_hiding(planned.proposal.plan(), &|path| answers.text(&Look::file(path)).map(str::to_string), &planned.hidden)
    }

    /// "What changes" in the settings: each setting the plan changes, old
    /// to new, as the job's form would show it once kept, and each secret
    /// it changes as one more row with the value hidden on both sides (UI-9:
    /// a secret's field never holds its value, so the form alone cannot
    /// tell). The plan page and MCP both show this, never their own.
    pub fn setting_changes(&self, plan_id: &str) -> Vec<Changed> {
        let Some(planned) = self.plan(plan_id) else { return Vec::new() };
        let Some(concept) = self.concept(&planned.job) else { return Vec::new() };
        let before = concept.fields();
        let after = fields_after(&planned.job, planned.proposal.settings()).unwrap_or_else(|| before.clone());
        let mut changed = changed_fields(&before, &after);
        // A plan that is not ready has no settings of its own: a kept secret
        // would read as going to none. Only a ready plan says a secret
        // changes (the bits lane's need).
        if planned.proposal.is_ready() {
            changed.extend(secrets_changed(&concept.settings(), planned.proposal.settings(), &after));
        }
        // A line of a file shown as "(hidden)" is not always a password: in
        // a file that holds one, every old value it drops is hidden too.
        // Say so once, under the rows (K-11).
        let files = self.looked.get(&planned.job).map(|c| self.file_changes(plan_id, &c.answers)).unwrap_or_default();
        if files.iter().flat_map(|f| f.gone.iter().chain(&f.added)).any(|line| line.contains(HIDDEN)) {
            let (label, before, after) = HIDDEN_WHY;
            changed.push(Changed { label: label.into(), before: before.into(), after: after.into() });
        }
        changed
    }

    /// The page for a plan, with Apply (or the reason it is off, or the
    /// owner's Approve when an agent's plan waits).
    pub fn plan_screen(&self, plan_id: &str, now: Duration) -> Option<Node<Action>> {
        let planned = self.plan(plan_id)?;
        let about = self.concept(&planned.job)?.about();
        let keep_seconds = self.keep_seconds();
        let offer = match self.may_run(planned, now) {
            Err(why) => Offer::Off(why),
            Ok(()) if planned.waiting_for_owner => Offer::Approve { keep_seconds },
            Ok(()) => Offer::Apply { keep_seconds },
        };
        Some(proposal_screen(&about, &planned.proposal, plan_id, offer))
    }

    /// May this plan be applied now, by its own asker?
    fn may_apply(&self, planned: &Planned, now: Duration) -> Result<(), String> {
        self.may_run(planned, now)?;
        if planned.waiting_for_owner {
            return Err("This plan waits for the owner's approval.".into());
        }
        Ok(())
    }

    /// Could this plan run now at all (mode, a blocking problem, its age,
    /// another change in flight)?
    ///
    /// Observe mode refuses every plan that would run something. A plan
    /// with no steps changes nothing on the machine: keeping it only saves
    /// the job's settings (choosing a diagnostics tool, a page's own
    /// limits), so observe mode lets it through, journaled like any save
    /// (architecture A28).
    fn may_run(&self, planned: &Planned, now: Duration) -> Result<(), String> {
        if self.rules.mode == Mode::Observe && !planned.proposal.plan().is_empty() {
            return Err(OBSERVE.into());
        }
        if let Some(why) = &self.blocked {
            return Err(why.clone());
        }
        if now.saturating_sub(planned.made) > self.rules.plan_lifetime {
            return Err(
                "This plan is too old to apply: the machine may have changed since. Check the settings again for a fresh plan.".into()
            );
        }
        if self.keeper.plan().is_some() {
            return Err("Another change is still in flight. Keep it or undo it first.".into());
        }
        match self.waits_for_the_guard(planned) {
            Some(why) => Err(why),
            None => Ok(()),
        }
    }

    /// Why this plan waits for wick's gatekeeper, if it does (docs/judging
    /// WB2-01: wick does not run without its gatekeeper by accident). In
    /// apply mode a high-impact plan of any job but the guard itself waits
    /// while the guard's table is not running, read from the machine
    /// ([`crate::boot::guard_on_machine`]), never from the gatekeeper's
    /// settings (A23). The owner can say in `wickd.json` that another
    /// firewall guards the router (`without_wicks_firewall`); no agent can
    /// write that file. Observe mode runs nothing, so it never waits.
    fn waits_for_the_guard(&self, planned: &Planned) -> Option<String> {
        let plan = planned.proposal.plan();
        if self.rules.mode != Mode::Apply || self.rules.without_wicks_firewall || plan.is_empty() {
            return None;
        }
        if planned.proposal.impact() != Impact::High || self.is_the_guard(&planned.job) {
            return None;
        }
        match crate::boot::guard_on_machine(self) {
            Ok(true) => None,
            Ok(false) => Some(NO_GUARD.to_string()),
            Err(why) => Some(format!("{NO_GUARD} (Whether it runs could not be told: {why})")),
        }
    }

    /// Is this job the router's guard (`About::wickd.at_restart`)?
    pub fn is_the_guard(&self, id: &str) -> bool {
        self.concept(id).is_some_and(|c| matches!(c.about().wickd.at_restart, AtRestart::Guard { .. }))
    }

    /// The job that is the router's guard, for a link to its page.
    pub fn guard_job(&self) -> Option<&'static str> {
        self.concepts.iter().map(|c| c.about()).find(|a| matches!(a.wickd.at_restart, AtRestart::Guard { .. })).map(|a| a.id)
    }

    /// The sentence every page shows while wick's guard is not running, in
    /// apply mode, unless the owner said another firewall guards the
    /// router (docs/judging WB2-01, NW-06). Observe mode changes nothing,
    /// so the gatekeeper's own page says it there, not every page. The
    /// machine is read at most once per [`GUARD_FACT_REUSE`].
    pub fn guard_banner(&mut self, now: Duration) -> Option<String> {
        if self.rules.mode != Mode::Apply || self.rules.without_wicks_firewall {
            return None;
        }
        match self.guard_runs(now) {
            Ok(true) => None,
            Ok(false) => Some(
                "wick has no firewall of its own yet: the gatekeeper's table is not running, so every other high-impact change waits. Turn the gatekeeper on first, or set \"without_wicks_firewall\": true in wickd.json if another firewall guards this router."
                    .into(),
            ),
            Err(why) => Some(format!("Whether wick's gatekeeper runs could not be told ({why}), so every other high-impact change waits.")),
        }
    }

    /// Whether the guard's table runs on the machine: read at most once
    /// per [`GUARD_FACT_REUSE`] and kept until a change (the banner's fact,
    /// shared with the "does nothing yet" cards, so a job's page does not
    /// read the firewall again while it holds the lifecycle: research
    /// RQ-H2).
    pub fn guard_runs(&mut self, now: Duration) -> Result<bool, String> {
        let fresh = self.guard_seen.as_ref().is_some_and(|(when, _)| now.saturating_sub(*when) < GUARD_FACT_REUSE);
        if !fresh {
            self.guard_seen = Some((now, crate::boot::guard_on_machine(self)));
        }
        self.guard_seen.as_ref().map_or(Ok(true), |(_, seen)| seen.clone())
    }

    /// Forget every look (and whether the guard runs): after a change, the
    /// next page reads the machine again.
    fn forget_looks(&mut self) {
        self.looked.clear();
        self.said.forget();
        self.guard_seen = None;
    }

    /// Apply a plan. An agent's high-impact plan is not run: it waits for
    /// the owner ([`Outcome::WaitingForOwner`]).
    pub fn apply(&mut self, plan_id: &str, by: Actor, now: Duration) -> Result<Outcome, String> {
        let Some(planned) = self.plan(plan_id) else { return Err(self.not_planned(plan_id)) };
        self.may_apply(planned, now)?;
        if !planned.proposal.is_ready() {
            return Err("This plan has problems; fix them and check again.".into());
        }
        let impact = planned.proposal.impact();
        if planned.by == Actor::Clock && by != Actor::Clock {
            return Err("This plan was made by a schedule; only the schedule runs it.".into());
        }
        if (planned.by == Actor::Boot) != (by == Actor::Boot) {
            return Err("Only wickd at boot runs its own plans, and only its own.".into());
        }
        if let Actor::Agent(scope, _) = by {
            if scope < Scope::Apply {
                return Err("This MCP token may not apply plans (its scope is read or plan).".into());
            }
            if !by.same_token_as(planned.by) {
                return Err("An agent may only apply plans its own token proposed.".into());
            }
            if let Some(ended) = self.agent_last_change {
                let ready = ended + self.rules.agent_pause;
                if now < ready {
                    let pause = i64::try_from(self.rules.agent_pause.as_secs()).unwrap_or(i64::MAX);
                    return Err(format!(
                        "The agent's last change ended {} s ago; its next may be applied in {} s (set with {} in wickd.json).",
                        now.saturating_sub(ended).as_secs(),
                        ready.saturating_sub(now).as_secs().max(1),
                        crate::config::tuning_advice(&crate::config::AGENT_PAUSE, pause)
                    ));
                }
            }
            if !self.rules.agent_autonomy.allows(impact) {
                let job = planned.job.clone();
                let _ = self.journal.note(
                    plan_id,
                    &format!("the agent asked to apply a change to {job} ({}); it waits for the owner's approval", impact.says()),
                );
                if let Some(planned) = self.plans.iter_mut().find(|p| p.id == plan_id) {
                    planned.waiting_for_owner = true;
                }
                return Ok(Outcome::WaitingForOwner);
            }
        }
        self.run(plan_id, by, now)
    }

    /// The owner approves an agent's waiting plan: it runs now, and only
    /// the owner can keep it.
    pub fn approve(&mut self, plan_id: &str, now: Duration) -> Result<Outcome, String> {
        let planned = self.plans.iter_mut().find(|p| p.id == plan_id).ok_or("There is no plan with that id.")?;
        if !planned.waiting_for_owner {
            return Err("This plan is not waiting for approval.".into());
        }
        let _ = self.journal.note(plan_id, "the owner approved the agent's plan");
        let planned = self.plan(plan_id).ok_or("The plan disappeared.")?;
        self.may_run(planned, now)?;
        self.run(plan_id, Actor::Owner, now)
    }

    /// The owner turns down an agent's waiting plan (round-3 UI3-06): it is
    /// dropped, nothing runs, and the journal says who asked for what. The
    /// sentence it returns is the one journaled. Saying no needs no
    /// password: it changes nothing.
    pub fn decline(&mut self, plan_id: &str) -> Result<String, String> {
        let index = self.plans.iter().position(|p| p.id == plan_id).ok_or("There is no plan with that id.")?;
        if !self.plans[index].waiting_for_owner {
            return Err("This plan is not waiting for approval.".into());
        }
        let planned = self.plans.remove(index);
        self.end(&planned.id, &planned.job, How::TurnedDown);
        let asker = match planned.by {
            Actor::Agent(_, name) => format!("the agent \"{}\"", name.as_str()),
            other => other.says().to_string(),
        };
        let title = self.concept(&planned.job).map_or(planned.job.as_str(), |c| c.about().title);
        let says = format!("The owner turned down {asker}'s plan to change {title}. Nothing ran.");
        let _ = self.journal.note(plan_id, &says);
        Ok(says)
    }

    fn run(&mut self, plan_id: &str, by: Actor, now: Duration) -> Result<Outcome, String> {
        let index = self.plans.iter().position(|p| p.id == plan_id).ok_or("The plan disappeared.")?;
        let planned = self.plans.remove(index);
        let way = *planned.proposal.way().ok_or("This plan names no way to run it with.")?;
        let impact = planned.proposal.impact();
        if planned.proposal.plan().is_empty() {
            self.save(&planned.job, planned.proposal.settings())?;
            if self.after_keep(&planned.job) == AfterKeep::StoreTimetableApprovals {
                self.store_approvals(planned.approvals.clone());
            }
            // The job's other plans were made against the old settings, and
            // a look made before may show facts the saved plan changed (a
            // backup shown as text): the next page looks again, as after Keep.
            self.drop_plans(Dropped::Overtaken, |p| p.job == planned.job);
            self.forget_looks();
            if by.is_agent() {
                self.agent_last_change = Some(now);
            }
            self.end(plan_id, &planned.job, How::Saved);
            let _ =
                self.journal.note(plan_id, &format!("{} saved settings for {}; nothing on the machine changed", by.says(), planned.job));
            return Ok(Outcome::Saved);
        }
        self.keeper.handle(Event::Apply { plan: plan_id.to_string() })?;
        let attention_before = self.attention(&planned.job, now);
        self.forget_looks();
        let machine = self.machine.as_ref();
        let ran = catch_unwind(AssertUnwindSafe(|| {
            applier::apply(machine, &self.journal, &self.pending, plan_id, &way, planned.proposal.plan())
        }));
        match ran {
            Ok(Ok(applied)) => {
                let settings = planned.proposal.settings().to_string();
                let flight =
                    InFlight { applied, job: planned.job.clone(), settings, by, impact, approvals: planned.approvals, attention_before };
                if let Err((why, flight)) = self.keeper.applied(now, flight) {
                    // The keeper would not wait for Keep: undo at once, so no
                    // change stays on the machine with nobody holding it
                    // (research RQ-M3).
                    let report = self.undo_guarded(flight.applied, &format!("the keeper did not take it ({why})"));
                    self.remember_undo(plan_id, &planned.job, UndoCause::KeepFailed, report.complete());
                    let _ = self.keeper.handle(Event::ApplyFailed);
                    self.drop_plans(Dropped::Overtaken, |_| true);
                    return Err(format!(
                        "The change ran, but its keep window could not start ({why}), so it was undone. {}",
                        said(&report)
                    ));
                }
                self.drop_plans(Dropped::Overtaken, |_| true);
                Ok(Outcome::Applied { seconds: self.keeper.seconds_left(now).unwrap_or(0) })
            }
            Ok(Err(failure)) => {
                let _ = self.keeper.handle(Event::ApplyFailed);
                self.remember_undo(plan_id, &planned.job, UndoCause::StepFailed, failure.undo.complete());
                self.end(plan_id, &planned.job, How::Failed(failure.says.clone()));
                let back = if failure.undo.complete() {
                    "Everything that had run was undone.".to_string()
                } else {
                    format!("Undo had problems: {}", failure.undo.failures.join(" "))
                };
                Err(format!("{} {back}", failure.says))
            }
            Err(_) => {
                // A bug inside the apply: undo whatever ran, from the record
                // on disk, the same way a restart would.
                let undone = self.undo_from_the_record(plan_id, "the apply stopped on an internal error").is_some_and(|r| r.complete());
                let _ = self.keeper.handle(Event::ApplyFailed);
                self.drop_plans(Dropped::Overtaken, |_| true);
                Err(if undone {
                    "The apply stopped on an internal error; everything that had run was undone. The journal has the details.".to_string()
                } else {
                    "The apply stopped on an internal error and could not be undone fully; apply is off until the owner has looked. The journal has the details.".to_string()
                })
            }
        }
    }

    /// Keep the change in flight. An agent may keep only a low-impact change
    /// it applied itself.
    pub fn keep(&mut self, by: Actor, now: Duration) -> Result<String, String> {
        let flight = self.keeper.change().ok_or("There is no change waiting to be kept.")?;
        if by.is_agent() && !(by.same_token_as(flight.by) && flight.impact == Impact::Low) {
            return Err(
                "Only the owner can keep this change, on the page: it is high impact, or this agent's token did not apply it.".into()
            );
        }
        if by == Actor::Clock && flight.by != Actor::Clock {
            return Err("A schedule may keep only the change it applied itself.".into());
        }
        if by == Actor::Boot && flight.by != Actor::Boot {
            return Err("wickd at boot may keep only the change it applied itself.".into());
        }
        match self.keeper.handle(Event::Keep { now })? {
            Order::SaveSettings(flight) => {
                if flight.by.is_agent() {
                    self.agent_last_change = Some(now);
                }
                let (plan, job) = (flight.applied.plan().to_string(), flight.job.clone());
                let before = self.concept(&job).map(|c| c.settings());
                match catch_unwind(AssertUnwindSafe(|| self.finish_keep(flight, by, now))) {
                    Ok(kept) => kept,
                    Err(_) => self.keep_panicked(&plan, &job, before),
                }
            }
            Order::UndoSteps(why, flight) => {
                self.undo_now(why, flight, None, now);
                Err("Too late: the time to keep ran out, so the change was undone.".into())
            }
            _ => Ok(String::new()),
        }
    }

    /// Save the settings, then remove the undo record. If either cannot be
    /// done, the change is undone and the old settings stay, so the machine
    /// and its settings never disagree.
    fn finish_keep(&mut self, flight: InFlight, by: Actor, now: Duration) -> Result<String, String> {
        let plan = flight.applied.plan().to_string();
        let after = self.after_keep(&flight.job);
        let before = self.concept(&flight.job).map(|c| c.settings());
        if let Err(why) = self.save(&flight.job, &flight.settings) {
            return Err(self.keep_failed(flight, &format!("the settings could not be saved ({why})")));
        }
        if let Err(why) = self.pending.clear() {
            if let Some(before) = before {
                let _ = self.save(&flight.job, &before);
            }
            return Err(self.keep_failed(flight, &format!("the undo record could not be removed ({why}), so the next start would undo it")));
        }
        let _ = self.journal.note(&plan, &format!("kept by {}", by.says()));
        if after == AfterKeep::StoreTimetableApprovals {
            self.store_approvals(flight.approvals);
        }
        // A fresh look with the kept settings: the step still waiting is
        // the job's own answer (K-71); what its page warns about now and
        // did not before is said as news, never as a step (UI-10, UI-28).
        self.looked.remove(&flight.job);
        let new: Vec<String> = self.attention(&flight.job, now).into_iter().filter(|w| !flight.attention_before.contains(w)).collect();
        let next = self.concept(&flight.job).and_then(Concept::next_step);
        let title = self.concept(&flight.job).map_or("The job", |c| c.about().title);
        let says = match (&next, new.is_empty()) {
            (Some(next), _) => format!("Kept. The new settings are saved. {title} has one more step: {next}"),
            (None, false) => format!("Kept. The new settings are saved. Its page now says: {}", new.join(" ")),
            (None, true) => "Kept. The new settings are saved.".to_string(),
        };
        self.end(&plan, &flight.job, How::Kept { next });
        Ok(says)
    }

    /// Remember what each standing order may run, on disk too.
    fn store_approvals(&mut self, approvals: Vec<Approval>) {
        if let Err(why) = self.standing.store(approvals) {
            let _ = self.journal.note("-", &format!("the schedule approvals could not be saved: {why}"));
        }
    }

    /// Keep stopped on a panic. If its record is still there, the change is
    /// undone from it and the old settings go back, so the machine and the
    /// settings file agree; if the record was already removed, the keep had
    /// finished saving and the change is kept.
    fn keep_panicked(&mut self, plan: &str, job: &str, before: Option<String>) -> Result<String, String> {
        self.forget_looks();
        let Some(report) = self.undo_from_the_record(plan, "the keep stopped on an internal error") else {
            return Ok("Kept, but wickd hit an internal error after saving; the journal has the details.".to_string());
        };
        if let Some(before) = before {
            let _ = self.save(job, &before);
        }
        Err(format!("Not kept: wickd hit an internal error while keeping, so the change was undone from its record. {}", said(&report)))
    }

    fn keep_failed(&mut self, flight: InFlight, why: &str) -> String {
        let _ = self.journal.note(flight.applied.plan(), &format!("could not be kept: {why}"));
        let plan = flight.applied.plan().to_string();
        let report = self.undo_guarded(flight.applied, &format!("it could not be kept: {why}"));
        self.remember_undo(&plan, &flight.job, UndoCause::KeepFailed, report.complete());
        self.forget_looks();
        let back = if report.complete() {
            "The change was undone instead, so the machine and its settings agree.".to_string()
        } else {
            format!("Undoing it had problems too: {}", report.failures.join(" "))
        };
        format!("Not kept: {why}. {back}")
    }

    /// Undo the change in flight now. The owner may undo any change; an
    /// agent only one it applied itself.
    pub fn undo(&mut self, by: Actor, now: Duration) -> Result<String, String> {
        if let (Actor::Agent(..), Some(flight)) = (by, self.keeper.change()) {
            if !by.same_token_as(flight.by) {
                return Err("An agent may undo only a change its own token applied; this one is not.".into());
            }
        }
        match self.keeper.handle(Event::Undo { who: by.says() })? {
            Order::UndoSteps(why, flight) => Ok(self.undo_now(why, flight, Some(by), now)),
            _ => Ok(String::new()),
        }
    }

    /// Time passed: undo the change in flight if its time ran out, and let
    /// go of what can no longer be used.
    pub fn tick(&mut self, now: Duration) {
        if let Ok(Order::UndoSteps(why, flight)) = self.keeper.handle(Event::Tick { now }) {
            self.undo_now(why, flight, None, now);
        }
        self.let_go(now);
    }

    /// Let go of looks no page will reuse (older than look_cache_seconds,
    /// or handed in and not taken within [`HANDED_LOOK_WAIT`]) and of plans
    /// too old to apply (plan_lifetime_minutes), so what wickd keeps comes
    /// back down after a crawl of every page (research RQ-H4). An agent's
    /// plan that waited for the owner past its lifetime is journaled.
    fn let_go(&mut self, now: Duration) {
        let cache = self.rules.look_cache;
        self.looked.retain(|_, c| {
            let age = now.saturating_sub(c.when);
            age < cache || (c.handed && age < HANDED_LOOK_WAIT)
        });
        self.said.let_go(now, cache);
        let lifetime = self.rules.plan_lifetime;
        let too_old = |p: &Planned| now.saturating_sub(p.made) > lifetime;
        let expired: Vec<(String, String)> =
            self.plans.iter().filter(|p| p.waiting_for_owner && too_old(p)).map(|p| (p.id.clone(), p.job.clone())).collect();
        for (plan, job) in expired {
            let _ = self
                .journal
                .note(&plan, &format!("the agent's plan to change {job} waited for the owner too long and is let go; nothing ran"));
        }
        self.drop_plans(Dropped::TooOld, too_old);
    }

    /// Undo the change the keeper handed back; `by`: who asked, when
    /// someone did.
    fn undo_now(&mut self, why: UndoReason, flight: InFlight, by: Option<Actor>, now: Duration) -> String {
        if flight.by.is_agent() {
            self.agent_last_change = Some(now);
        }
        let (plan, job, cause) = (flight.applied.plan().to_string(), flight.job, UndoCause::of(why, by));
        let report = self.undo_guarded(flight.applied, &cause.says());
        self.remember_undo(&plan, &job, cause, report.complete());
        let _ = self.keeper.handle(Event::Undone);
        self.forget_looks();
        if report.complete() {
            "Undone: every undo command ran, newest first. The journal lists them.".into()
        } else {
            format!("Undone, but some undo commands failed: {}", report.failures.join(" "))
        }
    }

    /// Undo an applied change; a panic on the way is caught and the change
    /// is undone from its record instead (research RQ-M3), so the keeper
    /// never waits for a change nobody holds.
    fn undo_guarded(&mut self, applied: Applied, why: &str) -> UndoReport {
        let plan = applied.plan().to_string();
        let (machine, journal, pending) = (self.machine.as_ref(), &self.journal, &self.pending);
        match catch_unwind(AssertUnwindSafe(|| applier::undo(machine, journal, pending, applied, why))) {
            Ok(report) => report,
            Err(_) => self
                .undo_from_the_record(&plan, "the undo stopped on an internal error")
                .unwrap_or_else(|| UndoReport { failures: vec!["There was no undo record to finish it from.".to_string()] }),
        }
    }

    /// After a panic in the middle of a change: undo whatever ran from the
    /// record on disk, the way a restart would. `None` when there was no
    /// record. When undo cannot finish (or panics again), applying stays
    /// off until the owner has looked, with the reason on every page.
    fn undo_from_the_record(&mut self, plan_id: &str, why: &str) -> Option<UndoReport> {
        let _ = self.journal.note(plan_id, &format!("{why} (a panic); undoing from the record"));
        let (machine, journal, pending) = (self.machine.as_ref(), &self.journal, &self.pending);
        let recovered = catch_unwind(AssertUnwindSafe(|| applier::recover(machine, journal, pending, &registry::find_way, why)));
        let Ok(recovery) = recovered else {
            let says = format!(
                "Apply is off: undoing plan {plan_id} stopped on an internal error twice, so the machine may not be as it was. Check it (the journal lists every command), then start wickd again: the next start undoes it from its record."
            );
            let _ = self.journal.note(plan_id, &says);
            self.blocked = Some(says.clone());
            return Some(UndoReport { failures: vec![says] });
        };
        let (report, job) = match &recovery {
            Recovery::Nothing => (None, None),
            Recovery::Undone { report, job, .. } => (Some(UndoReport { failures: report.failures.clone() }), Some(job.clone())),
            Recovery::Unrecoverable { why, .. } => (Some(UndoReport { failures: vec![why.clone()] }), None),
        };
        self.after_recovery(recovery);
        if let (Some(report), Some(job)) = (&report, job) {
            self.remember_undo(plan_id, &job, UndoCause::Panicked, report.complete());
        }
        report
    }

    /// Save a job's settings file (owner-only) and give the job the new
    /// settings. If the file cannot be written, the job keeps its old
    /// settings: it never holds settings its file does not.
    fn save(&mut self, id: &str, text: &str) -> Result<(), String> {
        let path = self.settings_dir.join(format!("{id}.json"));
        let concept = self.concepts.iter_mut().find(|c| c.about().id == id).ok_or("The job disappeared.")?;
        let before = concept.settings();
        concept.load(text)?;
        if let Err(why) = write_private(&path, text) {
            let _ = concept.load(&before);
            return Err(why);
        }
        Ok(())
    }

    /// The change in flight: plan id, job, seconds left.
    pub fn in_flight(&self, now: Duration) -> Option<(String, String, u64)> {
        let flight = self.keeper.change()?;
        Some((flight.applied.plan().to_string(), flight.job.clone(), self.keeper.seconds_left(now)?))
    }

    /// Plan, check, apply and keep at once, for an actor that is not a
    /// person (the clock, boot): the one road wickd takes by itself, so
    /// neither spells out the protocol (ARCH-3). `allowed` is the actor's
    /// own check of the proposal (a standing order's approval).
    pub fn apply_and_keep(
        &mut self,
        id: &str,
        typed: &[(String, String)],
        by: Actor,
        now: Duration,
        allowed: &dyn Fn(&Proposal) -> Result<(), String>,
    ) -> ByItself {
        let plan = match self.propose(id, typed, by, now) {
            Ok(plan) => plan,
            Err(why) => return ByItself::NotPlanned(why),
        };
        let Some(planned) = self.plan(&plan) else { return ByItself::NotPlanned("the plan disappeared".into()) };
        let proposal = Arc::clone(&planned.proposal);
        if !proposal.is_ready() {
            let problems: Vec<String> = proposal.problems().iter().map(|p| p.says.clone()).collect();
            if proposal.problems().iter().all(|p| p.news) {
                return ByItself::Told(problems.join(" "));
            }
            return ByItself::NotRun(format!("its plan has problems: {}", problems.join(" ")));
        }
        if proposal.plan().is_empty() && self.concept(id).is_some_and(|c| c.settings() == proposal.settings()) {
            self.drop_plans(Dropped::Overtaken, |p| p.id == plan);
            return ByItself::AlreadySo;
        }
        if let Err(why) = allowed(&proposal) {
            return ByItself::NotRun(why);
        }
        match self.apply(&plan, by, now) {
            Ok(Outcome::Saved) => ByItself::Saved,
            Ok(Outcome::Applied { .. }) => match self.keep(by, now) {
                Ok(_) => ByItself::Kept { plan, steps: proposal.plan().steps.len() },
                Err(why) => ByItself::Undone(why),
            },
            Ok(Outcome::WaitingForOwner) => ByItself::NotRun("it waits for the owner".into()),
            Err(why) => ByItself::NotRun(why),
        }
    }

    /// Would this job's plan from its kept settings, against a fresh look,
    /// change the machine? (A watched job lost its work: a PPPoE login
    /// made `ppp0` again.)
    pub fn differs_from_kept(&mut self, id: &str, now: Duration) -> bool {
        self.look(id, now);
        self.concept(id).map(|c| c.propose(&[])).is_some_and(|p| p.is_ready() && !p.plan().is_empty())
    }

    /// Plans an agent asked for that wait for the owner.
    pub fn waiting_for_owner(&self) -> impl Iterator<Item = &Planned> {
        self.plans.iter().filter(|p| p.waiting_for_owner)
    }

    /// Where the change in flight is in the lifecycle, for the lifecycle view.
    pub fn stage(&self) -> Option<(Stage, String)> {
        match self.keeper.stage() {
            KeepState::Quiet => self.waiting_for_owner().next().map(|p| (Stage::Plan, p.id.clone())),
            KeepState::Applying { plan } => Some((Stage::Apply, plan.clone())),
            KeepState::Waiting { plan, .. } | KeepState::Undoing { plan, .. } => Some((Stage::Keep, plan.clone())),
        }
    }

    /// Write one line in the journal (logins, agent calls).
    pub fn note(&mut self, what: &str) {
        let _ = self.journal.note("-", what);
    }

    pub fn recent(&self, count: usize) -> Vec<String> {
        self.journal.recent(count)
    }
}

/// How an undo went, in a sentence.
fn said(report: &UndoReport) -> String {
    if report.complete() {
        "Every undo command ran.".to_string()
    } else {
        format!("Some undo commands failed: {}", report.failures.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule;
    use wick_core::{Answer, Command, Field, FieldKind, Look, Thing, WayAbout};
    use wick_router::jobs::address_pool::dnsmasq;
    use wick_router::simulated::Simulated;

    const LIMIT: usize = 4 * 1024 * 1024;

    /// An agent whose token may apply.
    const AGENT: Actor = Actor::Agent(Scope::Apply, TokenName::new("desk-agent"));

    struct Test {
        life: Lifecycle,
        folder: PathBuf,
    }

    impl Drop for Test {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    /// Every text a person or an agent sees about a plan: "What changes",
    /// each step's commands and undo, the plan page, the journal.
    fn everything_shown(life: &mut Lifecycle, id: &str, plan: &str, now: Duration) -> String {
        let answers = life.look(id, now).unwrap_or_default();
        let mut shown = format!("{:?}{:?}", life.file_changes(plan, &answers), life.setting_changes(plan));
        if let Some(planned) = life.plan(plan) {
            for step in &planned.proposal.plan().steps {
                shown.extend(step.commands.iter().chain(&step.undo).map(|c| c.shown()));
            }
        }
        shown.push_str(&life.plan_screen(plan, now).map(|n| n.labels().join("\n")).unwrap_or_default());
        shown.push_str(&life.recent(400).join("\n"));
        shown
    }

    /// The changes to try on a job, one at a time: every other option of
    /// each choice, each switch the other way, and a new value for each
    /// secret.
    fn every_change(fields: &[Field], round: usize) -> Vec<Vec<(String, String)>> {
        let mut changes = Vec::new();
        for (n, field) in fields.iter().enumerate() {
            match &field.kind {
                FieldKind::Choice { options } => {
                    changes.extend(options.iter().filter(|o| o.value != field.value).map(|o| vec![(field.key.clone(), o.value.clone())]));
                }
                FieldKind::Toggle => changes.push(vec![(field.key.clone(), if field.value == "on" { "off" } else { "on" }.to_string())]),
                FieldKind::Secret { .. } => changes.push(vec![(field.key.clone(), canary(n, round))]),
                _ => {}
            }
        }
        changes
    }

    /// A secret nobody would type, different for each field and round.
    fn canary(field: usize, round: usize) -> String {
        format!("Canary{field}r{round}SecretXyzzy42")
    }

    /// Round-3 judging WB3-03 and NW3-02 (docs/standard.md D-10, E-02,
    /// F-06): with each job's secrets set and kept on the simulated board,
    /// no plan any job makes next, whatever it changes, shows one of them,
    /// old or new: not in "What changes", not in a step's commands or undo,
    /// not on the plan page, not in the journal.
    #[test]
    fn no_plan_of_any_job_ever_shows_a_secret_old_or_new() {
        let mut test = start_with("secret-walk", rules(Mode::Apply), Box::new(Simulated::new()));
        let life = &mut test.life;
        let ids: Vec<String> = life.concepts().iter().map(|c| c.about().id.to_string()).collect();
        let (mut tick, mut planned, mut kept, mut enterprise) = (1u64, 0usize, 0usize, false);
        let mut now = || {
            tick += 1;
            Duration::from_secs(tick)
        };
        for id in &ids {
            let fields = life.concept(id).map(|c| c.fields()).unwrap_or_default();
            if !fields.iter().any(Field::is_secret) {
                continue;
            }
            let mut secrets: Vec<String> = Vec::new();
            // Set every secret the job has at once, then keep it, so the
            // board's files hold them; one job at a time.
            let first: Vec<(String, String)> =
                fields.iter().enumerate().filter(|(_, f)| f.is_secret()).map(|(n, f)| (f.key.clone(), canary(n, 0))).collect();
            secrets.extend(first.iter().map(|(_, v)| v.clone()));
            let at = now();
            let plan = life.propose(id, &first, Actor::Owner, at).unwrap_or_default();
            let shown = everything_shown(life, id, &plan, at);
            assert!(!secrets.iter().any(|s| shown.contains(s.as_str())), "{id}: a new secret shows:\n{shown}");
            let ready = life.plan(&plan).is_some_and(|p| p.proposal.is_ready());
            match if ready { life.apply(&plan, Actor::Owner, now()) } else { Err(String::new()) } {
                Ok(Outcome::Applied { .. }) if life.keep(Actor::Owner, now()).is_ok() => kept += 1,
                Ok(Outcome::Saved) => kept += 1,
                _ => {}
            }
            for mut change in every_change(&fields, 1) {
                secrets.extend(change.iter().filter(|(_, v)| v.contains("SecretXyzzy")).map(|(_, v)| v.clone()));
                let at = now();
                let Ok(mut plan) = life.propose(id, &change, Actor::Owner, at) else { continue };
                // A choice that needs an empty text setting filled (Enterprise
                // Wi-Fi needs its RADIUS server): fill it with an address and
                // plan again, so the switch itself is walked.
                let missing: Vec<String> =
                    life.plan(&plan).map(|p| p.proposal.problems().iter().filter_map(|p| p.setting.clone()).collect()).unwrap_or_default();
                let empty_text =
                    |key: &String| fields.iter().any(|f| f.key == *key && f.value.is_empty() && matches!(f.kind, FieldKind::Text { .. }));
                if !missing.is_empty() && missing.iter().all(empty_text) {
                    change.extend(missing.into_iter().map(|key| (key, "10.77.0.5".to_string())));
                    plan = life.propose(id, &change, Actor::Owner, at).unwrap_or_default();
                }
                planned += 1;
                let ready = life.plan(&plan).is_some_and(|p| p.proposal.is_ready());
                enterprise |= ready && change.iter().any(|(k, v)| k == "security" && v == "enterprise");
                let shown = everything_shown(life, id, &plan, at);
                let leaked: Vec<&String> = secrets.iter().filter(|s| shown.contains(s.as_str())).collect();
                assert!(leaked.is_empty(), "{id}, changing {change:?}: {leaked:?} shows:\n{shown}");
            }
        }
        assert!(kept >= 4, "the Wi-Fi's, the uplink's, the hosting's and the backup's secrets were kept ({kept})");
        assert!(planned > 50, "every job's changes were walked ({planned})");
        assert!(enterprise, "the switch to Enterprise Wi-Fi was walked with the old passphrase on the board (NW3-02)");
    }

    fn rules(mode: Mode) -> Rules {
        Rules {
            mode,
            keep_window: Duration::from_secs(90),
            plan_lifetime: Duration::from_secs(900),
            most_plans: 8,
            look_cache: Duration::ZERO,
            agent_autonomy: Autonomy::Low,
            agent_pause: Duration::from_secs(300),
            // Most tests are not about the guard; its own tests set this false.
            without_wicks_firewall: true,
            answers_kept_most: crate::lifecycle::ANSWERS_KEPT_MOST,
            survey_kept: crate::lifecycle::SURVEY_KEPT,
        }
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("wickd-life-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    fn start_with(name: &str, rules: Rules, machine: Box<dyn Machine>) -> Test {
        let folder = folder(name);
        let pending = Pending::in_file(folder.join("state/pending-apply.json"), LIMIT);
        let layouts = wick_router::layout::built_in(&registry::all_ids()).unwrap_or_default();
        match Lifecycle::start(machine, folder.join("settings"), Journal::in_memory(), pending, layouts, rules) {
            Ok(mut life) => {
                // As wickd does in the background once it listens (BD-06).
                while life.adopt_one() {}
                life.keep_approvals_in(folder.join("state/schedule-approvals.json"), schedule::lines);
                Test { life, folder }
            }
            Err(why) => panic!("start failed: {why}"),
        }
    }

    fn start(name: &str, mode: Mode, board: Simulated) -> Test {
        start_with(name, rules(mode), Box::new(board))
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn typed(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    fn propose_channel(t: &mut Test, by: Actor) -> String {
        t.life.propose("wireless-network", &typed(&[("channel", "36")]), by, secs(1)).unwrap_or_default()
    }

    /// A board without NetworkManager whose home network is served by the
    /// address pool's own dnsmasq (files written by hand, synthetic).
    fn dnsmasq_board() -> Simulated {
        let board = Simulated::new().without(Thing::Program("nmcli"));
        let conf = "# Written by wick-router (address pool, dnsmasq way). wickd rewrites it; change the pool on its page.\ninterface=br-wick\nexcept-interface=lo\nbind-interfaces\ndhcp-range=10.77.0.100,10.77.0.200,3600\ndhcp-leasefile=/var/lib/wick-dnsmasq/br-wick.leases\ndhcp-hostsfile=/etc/wick-dnsmasq/br-wick.hosts\ndhcp-name-match=set:wpad-ignore,wpad\ndhcp-ignore-names=tag:wpad-ignore\n";
        let _ = wick_router::machine::Machine::run(&board, &dnsmasq::WAY, &Command::write_file("/etc/wick-dnsmasq/br-wick.conf", conf));
        let _ = wick_router::machine::Machine::run(&board, &dnsmasq::WAY, &Command::write_file("/etc/wick-dnsmasq/br-wick.hosts", ""));
        board
    }

    fn agent_adds_a_fixed_address(t: &mut Test, line: &str, now: u64) -> String {
        t.life.propose("address-pool", &typed(&[("fixed", line)]), AGENT, secs(now)).unwrap_or_default()
    }

    /// The recorded board, but its running rules show wick's guard loaded
    /// (the simulated board's own answer never changes when a table loads).
    struct GuardedBoard(Simulated);

    const GUARDED_RULESET: &str = r#"{"nftables": [{"table": {"family": "inet", "name": "wick_gatekeeper"}},
        {"chain": {"family": "inet", "table": "wick_gatekeeper", "name": "input", "type": "filter", "hook": "input", "prio": 0, "policy": "drop"}},
        {"chain": {"family": "inet", "table": "wick_gatekeeper", "name": "forward", "type": "filter", "hook": "forward", "prio": 0, "policy": "drop"}}]}"#;

    impl Machine for GuardedBoard {
        fn name(&self) -> &'static str {
            "simulated"
        }
        fn look(&self, asking: &WayAbout, look: &Look) -> Answer {
            match look {
                Look::Command { program, args } if program == "nft" && args.join(" ") == "-j list ruleset" => {
                    Answer::Text(GUARDED_RULESET.into())
                }
                _ => self.0.look(asking, look),
            }
        }
        fn run(&self, asking: &WayAbout, command: &Command) -> Result<String, String> {
            self.0.run(asking, command)
        }
        fn has(&self, thing: &Thing) -> bool {
            self.0.has(thing)
        }
    }

    fn guard_rules() -> Rules {
        Rules { without_wicks_firewall: false, ..rules(Mode::Apply) }
    }

    #[test]
    fn in_apply_mode_a_high_impact_plan_waits_until_wicks_gatekeeper_runs() {
        let mut t = start_with("needs-guard", guard_rules(), Box::new(Simulated::new()));
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(t.life.plan(&plan).is_some_and(|p| p.proposal.impact() == Impact::High));
        let refused = t.life.apply(&plan, Actor::Owner, secs(2));
        assert!(
            refused.as_ref().is_err_and(|e| e.contains("gatekeeper is not running") && e.contains("without_wicks_firewall")),
            "{refused:?}"
        );
        let page = format!("{:?}", t.life.plan_screen(&plan, secs(2)));
        assert!(page.contains("gatekeeper is not running"), "the plan page says why Apply is off");
    }

    #[test]
    fn the_gatekeeper_itself_and_low_impact_plans_do_not_wait_for_it() {
        let mut t = start_with("guard-first", guard_rules(), Box::new(Simulated::new()));
        let on = t.life.propose("gatekeeper", &typed(&[("on", "on")]), Actor::Owner, secs(1)).unwrap_or_default();
        assert!(matches!(t.life.apply(&on, Actor::Owner, secs(2)), Ok(Outcome::Applied { .. })), "turning the guard on never waits");
        assert!(t.life.keep(Actor::Owner, secs(3)).is_ok());
        let mut t = start_with("guard-low", guard_rules(), Box::new(dnsmasq_board()));
        let plan = t.life.propose("address-pool", &typed(&[("fixed", "02:00:00:00:00:0e 10.77.0.50 tablet")]), Actor::Owner, secs(1));
        let plan = plan.unwrap_or_default();
        assert!(t.life.plan(&plan).is_some_and(|p| p.proposal.impact() == Impact::Low));
        assert!(matches!(t.life.apply(&plan, Actor::Owner, secs(2)), Ok(Outcome::Applied { .. })));
    }

    #[test]
    fn with_wicks_guard_running_or_the_owners_word_high_impact_plans_go_ahead() {
        let mut t = start_with("guarded", guard_rules(), Box::new(GuardedBoard(Simulated::new())));
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(matches!(t.life.apply(&plan, Actor::Owner, secs(2)), Ok(Outcome::Applied { .. })));
        let rules = Rules { without_wicks_firewall: true, ..guard_rules() };
        let mut t = start_with("other-firewall", rules, Box::new(Simulated::new()));
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(matches!(t.life.apply(&plan, Actor::Owner, secs(2)), Ok(Outcome::Applied { .. })), "another firewall guards it");
    }

    #[test]
    fn the_first_start_adopts_and_saves_every_jobs_settings_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let folder = folder("adopt-lazily");
        let layouts = wick_router::layout::built_in(&registry::all_ids()).unwrap_or_default();
        let raw = Lifecycle::start(
            Box::new(Simulated::new()),
            folder.join("settings"),
            Journal::in_memory(),
            Pending::nowhere(),
            layouts,
            rules(Mode::Observe),
        );
        let Ok(mut raw) = raw else { panic!("start failed") };
        assert_eq!(raw.waiting_to_adopt(), registry::built().len(), "nothing is asked of the machine before wickd listens (BD-06)");
        assert!(!folder.join("settings/wireless-network.json").exists());
        raw.look("wireless-network", secs(1));
        assert!(folder.join("settings/wireless-network.json").exists(), "a job looked at is adopted at once");
        let _ = std::fs::remove_dir_all(&folder);
        let t = start("adopt", Mode::Observe, Simulated::new());
        let file = t.folder.join("settings/wireless-network.json");
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        assert!(text.contains("\"way\": \"hostapd\""));
        assert_eq!(std::fs::metadata(&file).map(|m| m.permissions().mode() & 0o777).unwrap_or(0), 0o600, "it holds the Wi-Fi password");
    }

    #[test]
    fn observe_mode_shows_plans_but_refuses_to_apply() {
        let mut t = start("observe", Mode::Observe, Simulated::new());
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(t.life.plan(&plan).is_some_and(|p| p.proposal.is_ready()));
        assert!(t.life.apply(&plan, Actor::Owner, secs(2)).is_err_and(|e| e.contains("observe mode")));
    }

    #[test]
    fn observe_mode_saves_a_change_with_no_steps_and_journals_it() {
        let mut t = start("observe-save", Mode::Observe, Simulated::new());
        let typed = typed(&[("tool", "ping"), ("target", "9.9.9.9")]);
        let plan = t.life.propose("diagnostics", &typed, Actor::Owner, secs(1)).unwrap_or_default();
        assert!(t.life.plan(&plan).is_some_and(|p| p.proposal.is_ready() && p.proposal.plan().is_empty()), "choosing a tool runs nothing");
        assert_eq!(t.life.apply(&plan, Actor::Owner, secs(2)), Ok(Outcome::Saved));
        let saved = std::fs::read_to_string(t.folder.join("settings/diagnostics.json")).unwrap_or_default();
        assert!(saved.contains("9.9.9.9"), "{saved}");
        assert!(t.life.recent(5).iter().any(|line| line.contains("saved settings for diagnostics; nothing on the machine changed")));
        let steps = propose_channel(&mut t, Actor::Owner);
        assert!(
            t.life.apply(&steps, Actor::Owner, secs(3)).is_err_and(|e| e.contains("observe mode")),
            "a plan with steps is still refused"
        );
    }

    #[test]
    fn apply_then_keep_saves_the_new_settings() {
        let mut t = start("keep", Mode::Apply, Simulated::new());
        let plan = propose_channel(&mut t, Actor::Owner);
        assert_eq!(t.life.apply(&plan, Actor::Owner, secs(2)), Ok(Outcome::Applied { seconds: 90 }));
        assert!(t.life.in_flight(secs(10)).is_some_and(|(_, job, left)| job == "wireless-network" && left == 82));
        assert!(t.life.keep(Actor::Owner, secs(50)).is_ok());
        let saved = std::fs::read_to_string(t.folder.join("settings/wireless-network.json")).unwrap_or_default();
        assert!(saved.contains("\"channel\": 36"));
        assert!(!t.folder.join("state/pending-apply.json").exists());
    }

    #[test]
    fn no_keep_in_time_undoes_the_change() {
        let mut t = start("timeout", Mode::Apply, Simulated::new());
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(t.life.apply(&plan, Actor::Owner, secs(2)).is_ok());
        t.life.tick(secs(91));
        assert!(t.life.in_flight(secs(91)).is_some(), "applied at 2 s: the deadline is 92 s");
        t.life.tick(secs(92));
        assert!(t.life.in_flight(secs(92)).is_none());
        let saved = std::fs::read_to_string(t.folder.join("settings/wireless-network.json")).unwrap_or_default();
        assert!(saved.contains("\"channel\": 149"), "the settings never changed");
        assert!(t.life.recent(50).join("\n").contains("undo, because nobody pressed Keep within 90 seconds"));
    }

    #[test]
    fn the_journal_and_the_plan_page_name_the_keep_window_in_use() {
        let mut t = start_with("window", Rules { keep_window: secs(120), ..rules(Mode::Apply) }, Box::new(Simulated::new()));
        let plan = propose_channel(&mut t, Actor::Owner);
        let page = t.life.plan_screen(&plan, secs(1)).map(|n| n.labels().join("\n")).unwrap_or_default();
        assert!(page.contains("120 seconds") && !page.contains("90 seconds"));
        assert_eq!(t.life.apply(&plan, Actor::Owner, secs(2)), Ok(Outcome::Applied { seconds: 120 }));
        t.life.tick(secs(122));
        assert!(t.life.recent(50).join("\n").contains("nobody pressed Keep within 120 seconds"));
    }

    #[test]
    fn a_failing_step_is_undone_and_reported() {
        let board = Simulated::new();
        board.fail_when("systemctl");
        let mut t = start("fail", Mode::Apply, board);
        let plan = propose_channel(&mut t, Actor::Owner);
        let result = t.life.apply(&plan, Actor::Owner, secs(2));
        // The undo's own restart fails too here, and the reply says so.
        assert!(result.is_err_and(|e| e.contains("Step 1") && e.contains("failed") && e.contains("Undo had problems")));
        assert!(t.life.in_flight(secs(3)).is_none());
    }

    #[test]
    fn a_plan_can_be_applied_once_and_not_after_it_is_too_old() {
        let mut t = start("once", Mode::Apply, Simulated::new());
        let old = propose_channel(&mut t, Actor::Owner);
        assert!(t.life.apply(&old, Actor::Owner, secs(1000)).is_err_and(|e| e.contains("too old")));
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(t.life.apply(&plan, Actor::Owner, secs(2)).is_ok());
        assert!(t.life.apply(&plan, Actor::Owner, secs(3)).is_err());
    }

    #[test]
    fn an_agents_high_impact_plan_waits_for_the_owner() {
        let mut t = start("approve", Mode::Apply, Simulated::new());
        let plan = propose_channel(&mut t, AGENT);
        assert_eq!(t.life.apply(&plan, AGENT, secs(2)), Ok(Outcome::WaitingForOwner));
        assert!(t.life.in_flight(secs(2)).is_none(), "nothing ran");
        assert_eq!(t.life.waiting_for_owner().count(), 1);
        let page = t.life.plan_screen(&plan, secs(2)).map(|n| n.labels().join("\n")).unwrap_or_default();
        assert!(page.contains("Approve and apply"));
        assert_eq!(t.life.approve(&plan, secs(3)), Ok(Outcome::Applied { seconds: 90 }));
        assert!(t.life.keep(AGENT, secs(4)).is_err_and(|e| e.contains("Only the owner")));
        assert!(t.life.keep(Actor::Owner, secs(5)).is_ok());
    }

    #[test]
    fn the_owner_can_turn_down_an_agents_waiting_plan_and_the_journal_names_the_agent() {
        let mut t = start("decline", Mode::Apply, Simulated::new());
        let plan = propose_channel(&mut t, AGENT);
        assert!(t.life.decline(&plan).is_err_and(|e| e.contains("not waiting")), "only a waiting plan is turned down");
        assert_eq!(t.life.apply(&plan, AGENT, secs(2)), Ok(Outcome::WaitingForOwner));
        let page = t.life.plan_screen(&plan, secs(2)).map(|n| n.labels().join("\n")).unwrap_or_default();
        assert!(page.contains("Turn it down"), "{page}");
        let says = t.life.decline(&plan).unwrap_or_default();
        assert!(says.contains("turned down the agent \"desk-agent\"'s plan to change Wireless network"), "{says}");
        assert_eq!(t.life.waiting_for_owner().count(), 0);
        assert!(t.life.plan(&plan).is_none() && t.life.in_flight(secs(3)).is_none(), "dropped, and nothing ran");
        assert!(t.life.approve(&plan, secs(3)).is_err(), "a plan turned down cannot be approved after");
        // UI-19: the agent that applies it again is told it was turned down.
        assert!(t.life.apply(&plan, AGENT, secs(4)).is_err_and(|e| e.contains("The owner turned this plan down")), "UI-19");
        assert!(t.life.recent(20).join("\n").contains("turned down the agent \"desk-agent\""));
    }

    #[test]
    fn an_address_pool_plan_that_brings_the_bridge_up_is_high_impact_and_waits_for_the_owner() {
        let mut t = start("bridge", Mode::Apply, Simulated::new());
        let plan = agent_adds_a_fixed_address(&mut t, "02:00:00:00:00:0e 10.77.0.50 tablet", 1);
        let proposal = &t
            .life
            .plan(&plan)
            .map(|p| p.proposal.clone())
            .unwrap_or_else(|| Arc::new(Proposal::refused(wick_core::Problem::general("none"))));
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert!(proposal.plan().steps.iter().flat_map(|s| &s.commands).any(|c| c.shown() == "nmcli connection up wick-lan"));
        assert_eq!(proposal.impact(), Impact::High);
        assert_eq!(t.life.apply(&plan, AGENT, secs(2)), Ok(Outcome::WaitingForOwner));
        assert!(t.life.in_flight(secs(2)).is_none(), "the home network was not restarted");
    }

    #[test]
    fn an_agent_may_apply_and_keep_a_low_impact_plan_itself() {
        let mut t = start("low", Mode::Apply, dnsmasq_board());
        let plan = agent_adds_a_fixed_address(&mut t, "02:00:00:00:00:0e 10.77.0.50 tablet", 1);
        assert_eq!(t.life.plan(&plan).map(|p| p.proposal.impact()), Some(Impact::Low), "a dnsmasq reload drops nobody");
        assert_eq!(t.life.apply(&plan, AGENT, secs(2)), Ok(Outcome::Applied { seconds: 90 }));
        assert!(t.life.keep(AGENT, secs(3)).is_ok());
    }

    #[test]
    fn an_agent_must_pause_between_its_changes() {
        let mut t = start("pause", Mode::Apply, dnsmasq_board());
        let first = agent_adds_a_fixed_address(&mut t, "02:00:00:00:00:0e 10.77.0.50", 1);
        assert!(t.life.apply(&first, AGENT, secs(2)).is_ok());
        assert!(t.life.undo(AGENT, secs(3)).is_ok());
        let again = agent_adds_a_fixed_address(&mut t, "02:00:00:00:00:0e 10.77.0.51", 4);
        // UI-25: the sentence says how to set it the way wickd.json reads it.
        let refused = t.life.apply(&again, AGENT, secs(5));
        assert!(refused.as_ref().is_err_and(|e| e.contains(r#""tuning": {"agent_apply_pause_seconds": 300}"#)), "{refused:?}");
        let later = agent_adds_a_fixed_address(&mut t, "02:00:00:00:00:0e 10.77.0.51", 303);
        assert!(t.life.apply(&later, AGENT, secs(304)).is_ok(), "after the pause it may");
    }

    #[test]
    fn an_agents_change_to_an_advanced_setting_waits_for_the_owner() {
        let mut t = start("guard-switch", Mode::Apply, Simulated::new());
        let plan = t.life.propose("road-map", &typed(&[("may_change_internet_road", "on")]), AGENT, secs(1)).unwrap_or_default();
        assert!(t.life.plan(&plan).is_some_and(|p| p.proposal.plan().is_empty()), "nothing runs");
        assert_eq!(t.life.apply(&plan, AGENT, secs(2)), Ok(Outcome::WaitingForOwner));
    }

    #[test]
    fn the_owner_may_undo_anything_and_an_agent_only_its_own() {
        let mut t = start("undo", Mode::Apply, Simulated::new());
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(t.life.apply(&plan, Actor::Owner, secs(2)).is_ok());
        assert!(t.life.undo(AGENT, secs(3)).is_err_and(|e| e.contains("only a change its own token applied")));
        assert!(t.life.in_flight(secs(3)).is_some(), "the owner's change is untouched");
        assert!(t.life.undo(Actor::Owner, secs(4)).is_ok_and(|s| s.starts_with("Undone")));
        assert!(t.life.recent(50).join("\n").contains("undo, because the owner asked to undo it"));
    }

    #[test]
    fn a_plan_belongs_to_the_token_that_proposed_it() {
        let other = Actor::Agent(Scope::Apply, TokenName::new("other-agent"));
        let mut t = start("token-bound", Mode::Apply, dnsmasq_board());
        let plan = agent_adds_a_fixed_address(&mut t, "02:00:00:00:00:0e 10.77.0.50 tablet", 1);
        let refused = t.life.apply(&plan, other, secs(2));
        assert!(refused.is_err_and(|e| e.contains("its own token proposed")), "another token cannot apply it");
        assert!(matches!(t.life.apply(&plan, AGENT, secs(2)), Ok(Outcome::Applied { .. })), "its own token can");
        assert!(t.life.keep(other, secs(3)).is_err_and(|e| e.contains("this agent's token did not apply it")));
        assert!(t.life.undo(other, secs(3)).is_err_and(|e| e.contains("its own token applied")));
        assert!(t.life.keep(AGENT, secs(3)).is_ok(), "the token that applied it keeps it");
    }

    #[test]
    fn a_look_made_outside_the_lock_is_used_by_the_next_page_without_running_anything() {
        let mut t = start("look-outside", Mode::Observe, Simulated::new());
        let Some(order) = t.life.order_look("wireless-network", secs(1)) else { panic!("a look is needed") };
        let looked = order.run();
        t.life.take_look(looked, secs(1));
        assert!(t.life.order_look("wireless-network", secs(1)).is_none(), "the handed look is waiting to be used");
        assert!(t.life.screen_with("wireless-network", secs(50), None).is_some(), "the page uses it, whatever its age");
        assert!(t.life.order_look("wireless-network", secs(50)).is_some(), "and once used, a new page looks again");
    }

    #[test]
    fn saving_settings_forgets_that_jobs_older_plans() {
        let mut t = start("stale", Mode::Apply, Simulated::new());
        let older = t.life.propose("devices", &typed(&[("strong_signal_dbm", "-55")]), Actor::Owner, secs(1)).unwrap_or_default();
        let newer = t.life.propose("devices", &typed(&[("strong_signal_dbm", "-50")]), Actor::Owner, secs(2)).unwrap_or_default();
        assert_eq!(t.life.apply(&newer, Actor::Owner, secs(3)), Ok(Outcome::Saved));
        assert!(t.life.apply(&older, Actor::Owner, secs(4)).is_err(), "made against settings that are gone");
    }

    #[test]
    fn after_settings_are_saved_with_no_steps_the_next_page_looks_again() {
        let rules = Rules { look_cache: secs(10), ..rules(Mode::Apply) };
        let mut t = start_with("saved-looks-again", rules, Box::new(Simulated::new()));
        let plan = t.life.propose("devices", &typed(&[("strong_signal_dbm", "-50")]), Actor::Owner, secs(1)).unwrap_or_default();
        assert!(t.life.order_look("devices", secs(2)).is_none(), "a look this young is reused");
        assert_eq!(t.life.apply(&plan, Actor::Owner, secs(2)), Ok(Outcome::Saved));
        assert!(t.life.order_look("devices", secs(2)).is_some(), "after a save the page reads the machine again");
    }

    #[test]
    fn keep_with_an_undo_record_that_cannot_be_removed_undoes_the_change_instead() {
        use std::os::unix::fs::PermissionsExt;
        let mut t = start("keep-fails", Mode::Apply, Simulated::new());
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(t.life.apply(&plan, Actor::Owner, secs(2)).is_ok());
        let state = t.folder.join("state");
        let _ = std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o500));
        let kept = t.life.keep(Actor::Owner, secs(3));
        let _ = std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700));
        assert!(kept.is_err_and(|e| e.starts_with("Not kept") && e.contains("undo record could not be removed")));
        let saved = std::fs::read_to_string(t.folder.join("settings/wireless-network.json")).unwrap_or_default();
        assert!(saved.contains("\"channel\": 149"), "the old settings stay, matching the machine");
        assert!(t.life.recent(50).join("\n").contains("could not be kept"));
    }

    /// The simulated board, except that restarting hostapd hits a bug.
    struct Buggy(Simulated);

    impl Machine for Buggy {
        fn name(&self) -> &'static str {
            "simulated"
        }
        fn look(&self, asking: &WayAbout, look: &Look) -> Answer {
            self.0.look(asking, look)
        }
        fn run(&self, asking: &WayAbout, command: &Command) -> Result<String, String> {
            if command.shown().starts_with("systemctl restart") && self.0.ran().len() == 1 {
                panic!("a bug in the machine");
            }
            self.0.run(asking, command)
        }
        fn has(&self, thing: &Thing) -> bool {
            self.0.has(thing)
        }
    }

    #[test]
    fn a_panic_during_apply_is_undone_from_the_record() {
        let mut t = start_with("panic", rules(Mode::Apply), Box::new(Buggy(Simulated::new())));
        let plan = propose_channel(&mut t, Actor::Owner);
        let result = t.life.apply(&plan, Actor::Owner, secs(2));
        assert!(result.is_err_and(|e| e.contains("internal error") && e.contains("undone")));
        assert!(t.life.in_flight(secs(3)).is_none());
        assert!(t.life.recent(50).join("\n").contains("undo, because the apply stopped on an internal error"));
        let again = propose_channel(&mut t, Actor::Owner);
        assert!(t.life.apply(&again, Actor::Owner, secs(4)).is_ok(), "the keeper is not stuck");
    }

    #[test]
    fn a_change_left_unkept_by_a_crash_is_undone_at_the_next_start() {
        let mut t = start("crash", Mode::Apply, Simulated::new());
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(t.life.apply(&plan, Actor::Owner, secs(2)).is_ok());
        let record = t.folder.join("state/pending-apply.json");
        assert!(record.exists());
        // wickd stops here without Keep. A new start, on the same disk:
        let board = Simulated::new();
        let pending = Pending::in_file(record.clone(), LIMIT);
        let layouts = wick_router::layout::built_in(&registry::all_ids()).unwrap_or_default();
        let restarted =
            Lifecycle::start(Box::new(board), t.folder.join("settings"), Journal::in_memory(), pending, layouts, rules(Mode::Apply));
        assert!(restarted
            .is_ok_and(|life| life.recent(50).join("\n").contains("wickd stopped before anyone pressed Keep") && life.blocked().is_none()));
        assert!(!record.exists());
    }

    #[test]
    fn an_unreadable_undo_record_at_start_turns_apply_off_and_says_why() {
        let folder = folder("broken-record");
        let record = folder.join("state/pending-apply.json");
        let _ = std::fs::create_dir_all(folder.join("state"));
        let _ = std::fs::write(&record, "{ broken");
        let layouts = wick_router::layout::built_in(&registry::all_ids()).unwrap_or_default();
        let start = |pending| {
            Lifecycle::start(
                Box::new(Simulated::new()),
                folder.join("settings"),
                Journal::in_memory(),
                pending,
                layouts.clone(),
                rules(Mode::Apply),
            )
        };
        let Ok(mut life) = start(Pending::in_file(record.clone(), LIMIT)) else { panic!("start failed") };
        assert!(life.blocked().is_some_and(|b| b.contains("could not be undone automatically")));
        let plan = life.propose("wireless-network", &typed(&[("channel", "36")]), Actor::Owner, secs(1)).unwrap_or_default();
        assert!(life.apply(&plan, Actor::Owner, secs(2)).is_err_and(|e| e.contains("Apply is off")));
        let again = start(Pending::in_file(record.clone(), LIMIT));
        assert!(again.is_ok_and(|life| life.blocked().is_some()), "it stays off while the moved record is there");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A timetable with one window, kept by the owner: the line is approved.
    fn approved_night_hide(t: &mut Test) -> String {
        let line = "night-hide daily 23:00-07:00 wireless-network hidden=on/off";
        let plan = t.life.propose("schedules", &typed(&[("entries", line)]), Actor::Owner, secs(1)).unwrap_or_default();
        let approvals = t.life.plan(&plan).map(|p| p.approvals.clone()).unwrap_or_default();
        assert_eq!(approvals.len(), 1);
        assert!(approvals[0].usable(), "{:?}", approvals[0]);
        assert!(approvals[0].start.commands.iter().any(|c| c == "systemctl restart hostapd@wlp3s0.service"));
        assert!(t.life.standing().approval(line).is_none(), "nothing is approved before Keep");
        assert!(t.life.apply(&plan, Actor::Owner, secs(2)).is_ok());
        assert!(t.life.keep(Actor::Owner, secs(3)).is_ok());
        assert!(t.life.standing().approval(line).is_some(), "Keep approves the line");
        line.to_string()
    }

    fn timer_fires(t: &Test, file: &str) {
        let way = wick_router::jobs::schedules::systemd_timers::WAY;
        assert!(t.life.machine().run(&way, &Command::write_file(file, "")).is_ok());
    }

    #[test]
    fn a_kept_timetable_line_runs_its_approved_change_when_its_timer_fires_and_keeps_it() {
        let mut t = start("schedule-run", Mode::Apply, Simulated::new());
        approved_night_hide(&mut t);
        timer_fires(&t, "/var/lib/wick/schedules/due/night-hide");
        let mut runner = schedule::Runner::default();
        schedule::tick(&mut t.life, &mut runner, secs(10));
        let journal = t.life.recent(80).join("\n");
        assert!(journal.contains("schedule night-hide (start) ran plan"), "{journal}");
        assert!(t.life.in_flight(secs(11)).is_none(), "kept at once: nobody is there to press Keep");
        let saved = std::fs::read_to_string(t.folder.join("settings/wireless-network.json")).unwrap_or_default();
        assert!(saved.contains("\"hidden\": true"));
        assert!(
            t.life
                .machine()
                .look(&wick_router::jobs::schedules::systemd_timers::WAY, &Look::file("/var/lib/wick/schedules/due/night-hide"))
                == Answer::NoSuchFile,
            "the note is picked up once"
        );
    }

    #[test]
    fn a_line_nobody_approved_does_not_run_and_the_owner_is_told() {
        let mut t = start("schedule-unapproved", Mode::Apply, Simulated::new());
        approved_night_hide(&mut t);
        // The timetable file edited by hand: a line the owner never kept.
        let way = wick_router::jobs::schedules::systemd_timers::WAY;
        let forged = "{\"entries\":[\"sneaky daily 23:00 wireless-network channel=36\"]}";
        assert!(t.life.machine().run(&way, &Command::write_file(wick_router::jobs::schedules::TIMETABLE, forged)).is_ok());
        timer_fires(&t, "/var/lib/wick/schedules/due/sneaky");
        schedule::tick(&mut t.life, &mut schedule::Runner::default(), secs(10));
        assert!(t.life.standing().note().is_some_and(|n| n.contains("never approved")));
        assert!(t.life.in_flight(secs(11)).is_none());
        let saved = std::fs::read_to_string(t.folder.join("settings/wireless-network.json")).unwrap_or_default();
        assert!(saved.contains("\"channel\": 149"), "nothing changed");
    }

    #[test]
    fn in_observe_mode_a_due_line_does_not_run() {
        let mut t = start("schedule-observe", Mode::Apply, Simulated::new());
        approved_night_hide(&mut t);
        t.life.rules.mode = Mode::Observe;
        timer_fires(&t, "/var/lib/wick/schedules/due/night-hide");
        schedule::tick(&mut t.life, &mut schedule::Runner::default(), secs(10));
        assert!(t.life.standing().note().is_some_and(|n| n.contains("observe mode")));
    }

    #[test]
    fn an_agents_timetable_waits_for_the_owner_because_it_arms_changes() {
        let mut t = start("schedule-agent", Mode::Apply, Simulated::new());
        let line = "sunday-restart sun 04:00 system reboot=on";
        let plan = t.life.propose("schedules", &typed(&[("entries", line)]), AGENT, secs(1)).unwrap_or_default();
        assert_eq!(t.life.apply(&plan, AGENT, secs(2)), Ok(Outcome::WaitingForOwner));
        assert!(t.life.standing().approval(line).is_none());
    }

    /// An opened backup (synthetic) holding devices settings, on the board.
    fn opened_backup(t: &Test, strong: i64) {
        let way = wick_router::jobs::backup::plain::WAY;
        let devices = serde_json::json!({ "way": "neighbours", "settings": { "tuning": { "strong_signal_dbm": strong } } });
        let copy = serde_json::json!({ "format": "wick-backup", "version": 1, "made": "unknown", "files": { "devices": devices } });
        assert!(t.life.machine().run(&way, &Command::write_file(wick_router::jobs::backup::OPENED, copy.to_string())).is_ok());
    }

    #[test]
    fn a_kept_restore_changes_no_kept_settings() {
        let mut t = start("restore", Mode::Apply, Simulated::new());
        opened_backup(&t, -55);
        let plan = t.life.propose("backup", &typed(&[("task", "restore")]), Actor::Owner, secs(1)).unwrap_or_default();
        assert!(t.life.plan(&plan).is_some_and(|p| p.proposal.is_ready() && p.proposal.impact() == Impact::Low));
        assert!(t.life.apply(&plan, Actor::Owner, secs(2)).is_ok());
        assert!(t.life.keep(Actor::Owner, secs(3)).is_ok());
        let saved = std::fs::read_to_string(t.folder.join("settings/devices.json")).unwrap_or_default();
        assert!(!saved.contains("-55"), "the kept settings are unchanged: {saved}");
        let waiting =
            t.life.machine().look(&wick_router::jobs::backup::plain::WAY, &wick_core::Look::file("/etc/wick/restored/devices.json"));
        assert!(
            matches!(&waiting, Answer::Text(text) if text.contains("\"strong_signal_dbm\": -55")),
            "the restored settings wait for their own job's plan: {waiting:?}"
        );
    }

    #[test]
    fn a_restore_with_settings_a_job_cannot_load_is_refused_before_it_runs() {
        let mut t = start("restore-bad", Mode::Apply, Simulated::new());
        opened_backup(&t, 50);
        let plan = t.life.propose("backup", &typed(&[("task", "restore")]), Actor::Owner, secs(1)).unwrap_or_default();
        let proposal = t.life.plan(&plan).map(|p| p.proposal.clone());
        assert!(proposal.as_ref().is_some_and(|p| !p.is_ready()), "{proposal:?}");
        assert!(
            proposal
                .as_ref()
                .is_some_and(|p| p.problems().iter().any(|why| why.says.contains("devices: its settings cannot be used here"))),
            "{proposal:?}"
        );
    }

    #[test]
    fn a_corrupt_settings_file_stops_the_start() {
        let t = start("corrupt", Mode::Observe, Simulated::new());
        let _ = std::fs::write(t.folder.join("settings/road-map.json"), "{ not json");
        let layouts = wick_router::layout::built_in(&registry::all_ids()).unwrap_or_default();
        let again = Lifecycle::start(
            Box::new(Simulated::new()),
            t.folder.join("settings"),
            Journal::in_memory(),
            Pending::nowhere(),
            layouts,
            rules(Mode::Observe),
        );
        assert!(again.is_err_and(|e| e.contains("road-map.json")));
    }

    /// Research RQ-H4: what a look read and what a plan holds are let go
    /// once they can no longer be used, by the once-a-second tick, not
    /// kept until the next change.
    #[test]
    fn the_tick_lets_go_of_old_looks_and_plans_past_their_lifetime() {
        let rules = Rules { look_cache: secs(2), plan_lifetime: secs(60), ..rules(Mode::Apply) };
        let mut t = start_with("let-go", rules, Box::new(Simulated::new()));
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(t.life.looked.contains_key("wireless-network") && t.life.plan(&plan).is_some());
        t.life.tick(secs(30));
        assert!(!t.life.looked.contains_key("wireless-network"), "a look older than look_cache_seconds is let go");
        assert!(t.life.plan(&plan).is_some(), "a plan still young enough to apply stays");
        t.life.tick(secs(62));
        assert!(t.life.plan(&plan).is_none(), "a plan too old to apply is let go");
    }

    /// Research RQ-H4: one asker keeps one plan per job; a newer one
    /// replaces it, so a person checking the same page again and again
    /// does not pile up plans that each hold whole files.
    #[test]
    fn a_newer_plan_for_the_same_job_by_the_same_asker_replaces_the_older() {
        let mut t = start("one-per-job", Mode::Apply, Simulated::new());
        let older = propose_channel(&mut t, Actor::Owner);
        let agents = propose_channel(&mut t, AGENT);
        let newer = t.life.propose("wireless-network", &typed(&[("channel", "40")]), Actor::Owner, secs(2)).unwrap_or_default();
        assert!(t.life.plan(&older).is_none(), "the owner's older plan for the same job is replaced");
        assert!(t.life.plan(&newer).is_some() && t.life.plan(&agents).is_some(), "another asker's plan stays");
    }

    /// Research RQ-H4: pages drawn from the look cache share its answers;
    /// they are not copied for every page.
    #[test]
    fn pages_share_the_cached_look_instead_of_copying_it() {
        let rules = Rules { look_cache: secs(10), ..rules(Mode::Observe) };
        let mut t = start_with("shared-look", rules, Box::new(Simulated::new()));
        let (Some(first), Some(second)) = (t.life.look("wireless-network", secs(1)), t.life.look("wireless-network", secs(2))) else {
            panic!("the job looks")
        };
        assert!(Arc::ptr_eq(&first, &second), "both pages hold the same answers");
    }

    /// Research RQ-M2: a look ordered before an apply and handed back after
    /// it read the machine as it was before the change: it is dropped,
    /// though the job's settings (saved only on Keep) did not change.
    #[test]
    fn a_look_ordered_before_an_apply_is_not_used_after_it() {
        let mut t = start("look-then-apply", Mode::Apply, Simulated::new());
        let Some(order) = t.life.order_look("wireless-network", secs(1)) else { panic!("a look is needed") };
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(matches!(t.life.apply(&plan, Actor::Owner, secs(2)), Ok(Outcome::Applied { .. })));
        let before_the_change = order.run();
        t.life.take_look(before_the_change, secs(3));
        assert!(!t.life.looked.contains_key("wireless-network"), "the next page reads the machine again");
    }

    /// The simulated board, except that the machine hits a bug on any
    /// command once `broken` is set (after the apply ran).
    struct BreaksLater {
        board: Simulated,
        broken: Arc<std::sync::atomic::AtomicBool>,
    }

    impl Machine for BreaksLater {
        fn name(&self) -> &'static str {
            "simulated"
        }
        fn look(&self, asking: &WayAbout, look: &Look) -> Answer {
            self.board.look(asking, look)
        }
        fn run(&self, asking: &WayAbout, command: &Command) -> Result<String, String> {
            if self.broken.load(std::sync::atomic::Ordering::SeqCst) {
                panic!("a bug in the machine");
            }
            self.board.run(asking, command)
        }
        fn has(&self, thing: &Thing) -> bool {
            self.board.has(thing)
        }
    }

    /// Research RQ-M3: an undo that stops on a panic does not leave the
    /// keeper waiting for a change nobody holds: the change is undone from
    /// the record, and the next change can be applied.
    #[test]
    fn a_panic_during_undo_leaves_the_keeper_and_the_change_in_flight_agreeing() {
        let broken = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let machine = BreaksLater { board: Simulated::new(), broken: Arc::clone(&broken) };
        let mut t = start_with("panic-undo", rules(Mode::Apply), Box::new(machine));
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(matches!(t.life.apply(&plan, Actor::Owner, secs(2)), Ok(Outcome::Applied { .. })));
        broken.store(true, std::sync::atomic::Ordering::SeqCst);
        let undone = catch_unwind(AssertUnwindSafe(|| t.life.undo(Actor::Owner, secs(3))));
        assert!(undone.is_ok(), "the panic does not leave the lifecycle");
        assert_eq!(t.life.keeper.plan(), None, "the keeper is not left undoing a change nobody holds");
        broken.store(false, std::sync::atomic::Ordering::SeqCst);
        let again = propose_channel(&mut t, Actor::Owner);
        let applied = t.life.apply(&again, Actor::Owner, secs(4));
        assert!(
            applied.is_ok() || t.life.blocked().is_some(),
            "either the next change runs, or applying is off with the reason: {applied:?}"
        );
    }

    /// Research RQ-M5: the last undo is a typed value with its cause, so a
    /// page reads it rather than matching the journal's English.
    #[test]
    fn the_last_undo_is_kept_as_a_value_with_its_cause() {
        let mut t = start("last-undo", Mode::Apply, Simulated::new());
        assert!(t.life.last_undo().is_none());
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(t.life.apply(&plan, Actor::Owner, secs(2)).is_ok());
        t.life.tick(secs(92));
        let Some(last) = t.life.last_undo().cloned() else { panic!("the undo is kept") };
        assert_eq!((last.plan.as_str(), last.job.as_str()), (plan.as_str(), "wireless-network"));
        assert_eq!(last.cause, UndoCause::NoKeepInTime { window_seconds: 90 });
        assert!(last.complete && last.cause.by_itself() && !last.when.is_empty());
        let again = propose_channel(&mut t, Actor::Owner);
        assert!(t.life.apply(&again, Actor::Owner, secs(93)).is_ok());
        assert!(t.life.undo(Actor::Owner, secs(94)).is_ok());
        assert_eq!(t.life.last_undo().map(|u| u.cause), Some(UndoCause::Asked(Actor::Owner)));
        assert!(t.life.last_undo().is_some_and(|u| !u.cause.by_itself()), "the owner's own undo is not news to the owner");
        // A change left un-kept by a stop is undone at the next start, and said so.
        let third = propose_channel(&mut t, Actor::Owner);
        assert!(t.life.apply(&third, Actor::Owner, secs(95)).is_ok());
        let pending = Pending::in_file(t.folder.join("state/pending-apply.json"), LIMIT);
        let layouts = wick_router::layout::built_in(&registry::all_ids()).unwrap_or_default();
        let Ok(restarted) = Lifecycle::start(
            Box::new(Simulated::new()),
            t.folder.join("settings"),
            Journal::in_memory(),
            pending,
            layouts,
            rules(Mode::Apply),
        ) else {
            panic!("the restart")
        };
        assert_eq!(restarted.last_undo().map(|u| (u.plan.clone(), u.cause)), Some((third, UndoCause::StoppedBeforeKeep)));
    }

    /// Black-box M1: a field drawn for a way the job may be handed to is
    /// checked for shape even when the change hands nothing over, so the
    /// same wrong value gets the same answer whichever way is in use.
    /// BB-16 (the rest of BB-M1): a value of the right kind but the wrong
    /// shape for a way not in use (a borrowed MAC, a tunnel address, a
    /// peer line) is refused by that way's own check, naming its setting.
    #[test]
    fn a_way_not_in_use_checks_its_own_shapes() {
        let mut t = start("beside-own-shapes", Mode::Observe, Simulated::showcase());
        for (job, key, wrong) in
            [("uplink", "cable_mac", "zz"), ("tunnel", "wg_address", "not an address"), ("tunnel", "wg_peers", "garbage line")]
        {
            let _ = t.life.look(job, secs(1));
            let drawn = t.life.concept(job).is_some_and(|c| c.fields().iter().any(|f| f.key == key && f.help.starts_with("Only for")));
            assert!(drawn, "{job}: {key} is a field of a way not in use here");
            let plan = t.life.propose(job, &typed(&[(key, wrong)]), Actor::Owner, secs(2)).unwrap_or_default();
            let problems = t.life.plan(&plan).map(|p| p.proposal.problems().to_vec()).unwrap_or_default();
            assert!(problems.iter().any(|p| p.setting.as_deref() == Some(key)), "{job}: {key} = {wrong:?} was taken: {problems:?}");
        }
    }

    #[test]
    fn a_badly_shaped_value_for_a_way_not_in_use_is_refused_not_dropped() {
        let mut t = start("beside-shapes", Mode::Observe, Simulated::new());
        let ids: Vec<String> = t.life.concepts().iter().map(|c| c.about().id.to_string()).collect();
        let mut tried = 0;
        for id in &ids {
            let _ = t.life.look(id, secs(1));
            let fields = t.life.concept(id).map(|c| c.fields()).unwrap_or_default();
            for field in fields.iter().filter(|f| f.help.starts_with("Only for")) {
                let wrong = match field.kind {
                    FieldKind::Number { .. } => "-99999999999",
                    FieldKind::Text { .. } | FieldKind::Secret { .. } | FieldKind::Lines { .. } => "a\u{0}b",
                    _ => "not one of the choices",
                };
                if field.accept(wrong).is_ok() {
                    continue;
                }
                let plan = t.life.propose(id, &typed(&[(field.key.as_str(), wrong)]), Actor::Owner, secs(2)).unwrap_or_default();
                assert!(t.life.plan(&plan).is_some_and(|p| !p.proposal.is_ready()), "{id}: {} = {wrong:?} was taken", field.key);
                tried += 1;
            }
        }
        assert!(tried > 0, "the simulated board draws fields of a way beside the active one");
    }

    /// SEC-7: past the limit, an asker's own oldest plans are forgotten,
    /// never another's: an agent's many proposals leave the owner's open
    /// plan in place.
    #[test]
    fn many_proposals_of_an_agent_leave_the_owners_plan_in_place() {
        let mut t = start("per-asker", Mode::Observe, Simulated::new());
        let owners = propose_channel(&mut t, Actor::Owner);
        let ids: Vec<String> = t.life.concepts().iter().map(|c| c.about().id.to_string()).collect();
        assert!(ids.len() > t.life.rules.most_plans, "more jobs than plans kept, so one plan per job is not the bound here");
        for id in ids.iter().cycle().take(40) {
            let _ = t.life.propose(id, &[], AGENT, secs(2));
        }
        assert!(t.life.plan(&owners).is_some(), "the owner's plan is still there");
    }

    /// UI-9: a Wi-Fi password change has its own row in "What changes",
    /// its value hidden on both sides, as the DD-WRT import shows it.
    #[test]
    fn a_password_only_change_has_one_row_in_what_changes_with_the_value_hidden() {
        let mut t = start("secret-row", Mode::Observe, Simulated::new());
        let password = "Canary0SecretXyzzy42";
        let plan = t.life.propose("wireless-network", &typed(&[("password", password)]), Actor::Owner, secs(1)).unwrap_or_default();
        assert!(t.life.plan(&plan).is_some_and(|p| p.proposal.is_ready()), "the new password plans");
        let rows: Vec<Changed> = t.life.setting_changes(&plan).into_iter().filter(|r| r.label != HIDDEN_WHY.0).collect();
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows.first().map(|r| (r.before.as_str(), r.after.as_str())), Some(("(hidden)", "changed (hidden)")));
        assert!(!format!("{rows:?}").contains(password), "the value never shows");
    }

    /// The bits lane's need: a refused plan has no settings, so a kept
    /// secret must not read as going to none; a ready plan that changes the
    /// secret still says so.
    #[test]
    fn a_refused_plan_never_says_a_kept_secret_goes_to_none() {
        let mut t = start_with("secret-refused", guard_rules(), Box::new(Simulated::new()));
        let on = t.life.propose("gatekeeper", &typed(&[("on", "on")]), Actor::Owner, secs(1)).unwrap_or_default();
        assert!(
            matches!(t.life.apply(&on, Actor::Owner, secs(2)), Ok(Outcome::Applied { .. })) && t.life.keep(Actor::Owner, secs(3)).is_ok()
        );
        let kept =
            t.life.propose("wireless-network", &typed(&[("password", "Canary0SecretXyzzy42")]), Actor::Owner, secs(4)).unwrap_or_default();
        assert!(
            matches!(t.life.apply(&kept, Actor::Owner, secs(5)), Ok(Outcome::Applied { .. })) && t.life.keep(Actor::Owner, secs(6)).is_ok()
        );
        let refused =
            t.life.propose("wireless-network", &typed(&[("password", ""), ("channel", "999")]), Actor::Owner, secs(7)).unwrap_or_default();
        assert!(t.life.plan(&refused).is_some_and(|p| !p.proposal.is_ready()), "the channel is refused");
        let rows = t.life.setting_changes(&refused);
        assert!(!rows.iter().any(|r| r.after == "(none)"), "{rows:?}");
    }

    /// K-11: when a line of "What changes" shows "(hidden)", the change
    /// list says why, once; a plan that hides nothing says nothing of it.
    #[test]
    fn a_plan_that_hides_a_line_says_why_once() {
        let mut t = start("hidden-why", Mode::Observe, Simulated::new());
        let plan =
            t.life.propose("wireless-network", &typed(&[("password", "Canary0SecretXyzzy42")]), Actor::Owner, secs(1)).unwrap_or_default();
        let answers = t.life.look("wireless-network", secs(1)).unwrap_or_default();
        let files = format!("{:?}", t.life.file_changes(&plan, &answers));
        assert!(files.contains(HIDDEN), "the passphrase's line is hidden in the file: {files}");
        let why: Vec<Changed> = t.life.setting_changes(&plan).into_iter().filter(|r| r.label == HIDDEN_WHY.0).collect();
        assert_eq!(why.len(), 1, "one row says why");
        assert!(why[0].before.contains("secret") && why[0].after.contains("never shown"), "{why:?}");
        let plan = propose_channel(&mut t, Actor::Owner);
        let rows = t.life.setting_changes(&plan);
        assert!(!rows.iter().any(|r| r.label == HIDDEN_WHY.0), "nothing hidden, nothing to explain: {rows:?}");
    }

    /// RUN-1 (the lifecycle's line): a proposal changes nothing, so it is
    /// written as talk. A flood of proposals into a full journal then stops
    /// at its limit instead of pushing the oldest file, and the change
    /// lines in it, out early.
    #[test]
    fn many_proposals_leave_every_change_line_in_the_journal() {
        let folder = folder("proposal-talk");
        let path = folder.join("journal.log");
        let journal = Journal::in_file(path, 4096, 1).keeping_files_for(30);
        let layouts = wick_router::layout::built_in(&registry::all_ids()).unwrap_or_default();
        let pending = Pending::in_file(folder.join("state/pending-apply.json"), LIMIT);
        let started =
            Lifecycle::start(Box::new(Simulated::new()), folder.join("settings"), journal.clone(), pending, layouts, rules(Mode::Apply));
        let Ok(life) = started else { panic!("start failed") };
        let mut t = Test { life, folder };
        while t.life.adopt_one() {}
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(matches!(t.life.apply(&plan, Actor::Owner, secs(2)), Ok(Outcome::Applied { .. })));
        assert!(t.life.keep(Actor::Owner, secs(3)).is_ok());
        let changes = |j: &Journal| -> Vec<String> {
            let everything: String = j.files().iter().filter_map(|f| std::fs::read_to_string(f).ok()).collect();
            everything.lines().filter(|l| l.contains(&plan) && !l.contains("proposed")).map(str::to_string).collect()
        };
        let before = changes(&journal);
        assert!(before.iter().any(|l| l.contains("kept by")), "{before:?}");
        for n in 0..400u64 {
            let _ = t.life.propose("wireless-network", &typed(&[("channel", "40")]), AGENT, secs(4 + n));
        }
        assert_eq!(changes(&journal), before, "every change line is still in the journal");
    }

    /// RUN-7: the Status page's card of a job is drawn once per look, not on
    /// every view, and a change (which forgets the looks) draws it again.
    #[test]
    fn a_home_jobs_first_card_is_drawn_once_per_look() {
        let rules = Rules { look_cache: secs(60), ..rules(Mode::Apply) };
        let mut t = start_with("first-card", rules, Box::new(Simulated::new()));
        let first = t.life.first_card("wireless-network", secs(1));
        assert!(first.is_some(), "the Wi-Fi has a first card");
        assert!(t.life.looked.get("wireless-network").is_some_and(|c| c.first_card.is_some()), "it is kept with the look");
        assert_eq!(t.life.first_card("wireless-network", secs(2)), first, "the same card, from the same look");
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(matches!(t.life.apply(&plan, Actor::Owner, secs(3)), Ok(Outcome::Applied { .. })));
        assert!(t.life.looked.get("wireless-network").is_none_or(|c| c.first_card.is_none()), "a change forgets it");
    }

    /// UI-10: a change kept while its job still has a step to take (the ad
    /// block fetched its lists but uses them only with the next Apply) says
    /// so in the Keep result, with that step; once nothing is left, Keep
    /// says only that it is kept.
    #[test]
    fn keep_says_the_jobs_next_step_when_one_is_left() {
        let mut t = start("next-step", Mode::Apply, Simulated::new());
        let walk = |t: &mut Test, job: &str, typed: &[(String, String)], at: u64| -> (String, String) {
            let plan = t.life.propose(job, typed, Actor::Owner, secs(at)).unwrap_or_default();
            assert!(matches!(t.life.apply(&plan, Actor::Owner, secs(at + 1)), Ok(Outcome::Applied { .. })), "{job}");
            (plan, t.life.keep(Actor::Owner, secs(at + 2)).unwrap_or_else(|why| why))
        };
        let (plan, says) = walk(&mut t, "blocklist", &typed(&[("list_hagezi_fake", "on")]), 1);
        assert!(
            says.starts_with("Kept. The new settings are saved. Blocklist has one more step: ") && says.contains("not in use yet"),
            "{says}"
        );
        assert!(!says.contains("forced DNS off"), "a warning the page gave before the change is not news: {says}");
        let next = t.life.ended(&plan).map(|e| e.how.clone());
        assert!(matches!(&next, Some(How::Kept { next: Some(n) }) if n.contains("not in use yet")), "{next:?}");
        let (plan, says) = walk(&mut t, "wireless-network", &typed(&[("channel", "36")]), 10);
        assert_eq!(says, "Kept. The new settings are saved.");
        assert_eq!(t.life.ended(&plan).map(|e| e.how.clone()), Some(How::Kept { next: None }));
    }

    /// The plain board, but the kernel's safety switches cannot be read
    /// (a laptop, a container): every sysctl read fails.
    struct NoSysctl(Simulated);

    impl Machine for NoSysctl {
        fn name(&self) -> &'static str {
            "simulated"
        }
        fn look(&self, asking: &WayAbout, look: &Look) -> Answer {
            if look.shown().contains("/proc/sys/") || look.shown().contains("sysctl") {
                return Answer::Failed("not readable here".into());
            }
            self.0.look(asking, look)
        }
        fn run(&self, asking: &WayAbout, command: &Command) -> Result<String, String> {
            self.0.run(asking, command)
        }
        fn has(&self, thing: &Thing) -> bool {
            self.0.has(thing)
        }
    }

    /// UI-28 (and K-71): a warning that is new after Keep but names nothing
    /// to do (a read that failed) is said as what the page says now, not as
    /// a step left; the step is the job's own answer (`Job::next_step`).
    #[test]
    fn a_new_warning_that_is_no_step_is_not_called_one() {
        let mut t = start_with("no-step", rules(Mode::Apply), Box::new(NoSysctl(Simulated::new())));
        let plan = t.life.propose("gatekeeper", &typed(&[("on", "on")]), Actor::Owner, secs(1)).unwrap_or_default();
        assert!(matches!(t.life.apply(&plan, Actor::Owner, secs(2)), Ok(Outcome::Applied { .. })));
        let says = t.life.keep(Actor::Owner, secs(3)).unwrap_or_else(|why| why);
        assert!(says.starts_with("Kept. The new settings are saved. Its page now says: could not read"), "{says}");
        assert_eq!(t.life.ended(&plan).map(|e| e.how.clone()), Some(How::Kept { next: None }), "no step is left");
    }

    /// RQ-M5 and black-box L7: how each plan ended is a value the pages
    /// read (never the journal's words), and a plan that cannot be applied
    /// says which reason it is. A flood of replaced plans does not push out
    /// a kept change.
    #[test]
    fn every_plan_says_how_it_ended_and_a_second_apply_says_which() {
        let mut t = start("endings", Mode::Apply, Simulated::new());
        let replaced = propose_channel(&mut t, Actor::Owner);
        let kept = t.life.propose("wireless-network", &typed(&[("channel", "40")]), Actor::Owner, secs(2)).unwrap_or_default();
        assert_eq!(t.life.ended(&replaced).map(|e| e.how.clone()), Some(How::Dropped(Dropped::Replaced)));
        assert!(t.life.apply(&replaced, Actor::Owner, secs(3)).is_err_and(|e| e.contains("A newer plan for the same job")));
        let overtaken = t.life.propose("time-server", &[], Actor::Owner, secs(3)).unwrap_or_default();
        assert!(matches!(t.life.apply(&kept, Actor::Owner, secs(4)), Ok(Outcome::Applied { .. })));
        assert!(t.life.apply(&overtaken, Actor::Owner, secs(5)).is_err_and(|e| e.contains("Another change was applied or saved")));
        assert!(t.life.keep(Actor::Owner, secs(5)).is_ok());
        assert!(t.life.apply(&kept, Actor::Owner, secs(6)).is_err_and(|e| e == "This plan was applied and kept already."));
        let when = t.life.ended(&kept).map(|e| e.when.clone()).unwrap_or_default();
        assert!(t.life.kept_after("2000-01-01T00:00:00Z") && !t.life.kept_after(&when), "kept after an older time only");
        for n in 0..(ENDINGS_KEPT as u64 * 2) {
            let _ = t.life.propose("wireless-network", &typed(&[("channel", "44")]), AGENT, secs(10 + n));
        }
        assert!(matches!(t.life.ended(&kept).map(|e| &e.how), Some(How::Kept { .. })), "the kept change is still known");
        let undone = t.life.propose("wireless-network", &typed(&[("channel", "48")]), Actor::Owner, secs(300)).unwrap_or_default();
        assert!(matches!(t.life.apply(&undone, Actor::Owner, secs(301)), Ok(Outcome::Applied { .. })));
        assert!(t.life.undo(Actor::Owner, secs(302)).is_ok());
        assert_eq!(t.life.ended(&undone).map(|e| e.how.clone()), Some(How::Undone(UndoCause::Asked(Actor::Owner))));
        assert_eq!(t.life.apply("p-0000", Actor::Owner, secs(303)), Err(UNKNOWN_PLAN.to_string()));
    }

    /// The recorded board, writing down every question it is asked for a
    /// look, so a test can say what a page or a refresh costs.
    struct CountedBoard {
        board: Simulated,
        asked: Arc<std::sync::Mutex<Vec<Look>>>,
    }

    impl CountedBoard {
        fn new(board: Simulated) -> (CountedBoard, Arc<std::sync::Mutex<Vec<Look>>>) {
            let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
            (CountedBoard { board, asked: Arc::clone(&asked) }, asked)
        }
    }

    impl Machine for CountedBoard {
        fn name(&self) -> &'static str {
            "simulated"
        }
        fn look(&self, asking: &WayAbout, look: &Look) -> Answer {
            self.asked.lock().unwrap_or_else(|p| p.into_inner()).push(look.clone());
            self.board.look(asking, look)
        }
        fn run(&self, asking: &WayAbout, command: &Command) -> Result<String, String> {
            self.board.run(asking, command)
        }
        fn has(&self, thing: &Thing) -> bool {
            self.board.has(thing)
        }
    }

    /// Every program asked since the last call, and empty the list.
    fn programs_asked(asked: &std::sync::Mutex<Vec<Look>>) -> Vec<Look> {
        let mut asked = asked.lock().unwrap_or_else(|p| p.into_inner());
        std::mem::take(&mut *asked).into_iter().filter(|l| matches!(l, Look::Command { .. })).collect()
    }

    /// ARCH-17 (P-24): on the recorded board, a look at every job (a full
    /// refresh) runs each different program once, and what is kept is one
    /// answer per question, far under the cap. Before: 192 program runs for
    /// 83 different programs, and 619,910 bytes kept for 134,974 different.
    #[test]
    fn a_full_refresh_runs_each_program_once_and_keeps_each_answer_once() {
        let (board, asked) = CountedBoard::new(Simulated::showcase());
        let mut t = start_with("one-answer", Rules { look_cache: secs(2), ..rules(Mode::Observe) }, Box::new(board));
        let ids: Vec<String> = t.life.concepts().iter().map(|c| c.about().id.to_string()).collect();
        programs_asked(&asked);
        for id in &ids {
            t.life.look(id, secs(10));
        }
        let runs = programs_asked(&asked);
        let mut different = runs.clone();
        different.sort();
        different.dedup();
        eprintln!("a full refresh: {} program runs, {} different; {} bytes kept", runs.len(), different.len(), t.life.said().bytes());
        assert_eq!(runs.len(), different.len(), "a program asked twice in one refresh");
        assert!(t.life.said().bytes() < 140 * 1024, "{} bytes kept", t.life.said().bytes());
        // One page of the Wi-Fi a moment later asks nothing at all.
        t.life.looked.clear();
        let _ = t.life.screen_with("wireless-network", secs(11), None);
        assert_eq!(programs_asked(&asked), Vec::new(), "the page took what the refresh read");
    }

    /// The glance at the top of a skinned page reads what the looks read
    /// lately instead of asking the machine four more times (ARCH-17).
    #[test]
    fn the_glance_asks_nothing_a_look_read_lately() {
        let mut t = start_with("glance", Rules { look_cache: secs(2), ..rules(Mode::Observe) }, Box::new(Simulated::showcase()));
        let ids: Vec<String> = t.life.concepts().iter().map(|c| c.about().id.to_string()).collect();
        for id in &ids {
            t.life.look(id, secs(10));
        }
        let (board, asked) = CountedBoard::new(Simulated::showcase());
        let glance = crate::look::glance_with(&crate::look::glance_ways(&t.life, secs(11)), &board);
        assert!(glance.uplink.is_some() && glance.name.is_some(), "{glance:?}");
        assert_eq!(programs_asked(&asked), Vec::new(), "nothing asked again");
        let later = crate::look::glance_with(&crate::look::glance_ways(&t.life, secs(13)), &board);
        assert_eq!(later.uplink, glance.uplink);
        assert_eq!(programs_asked(&asked).len(), 2, "two seconds on, the glance reads its two programs itself");
    }

    /// K-56 (and 2.7 of the architect's second record): with answers reused
    /// for a whole minute, a plan is still made from what the machine says
    /// now, both for its own job and for each job a timetable line names.
    #[test]
    fn a_plan_is_made_from_a_fresh_look() {
        let (board, asked) = CountedBoard::new(Simulated::new());
        let mut t = start_with("fresh-plan", Rules { look_cache: secs(60), ..rules(Mode::Apply) }, Box::new(board));
        t.life.look("wireless-network", secs(1));
        programs_asked(&asked);
        let _ = propose_channel(&mut t, Actor::Owner);
        assert!(!programs_asked(&asked).is_empty(), "the plan's own job read the machine again");
        t.life.look("wireless-network", secs(2));
        programs_asked(&asked);
        let line = "night-hide daily 23:00-07:00 wireless-network hidden=on/off";
        let plan = t.life.propose("schedules", &typed(&[("entries", line)]), Actor::Owner, secs(3)).unwrap_or_default();
        assert!(t.life.plan(&plan).is_some_and(|p| p.approvals.len() == 1));
        let asked_for_the_line = programs_asked(&asked);
        let wifi_only = Look::command("iw", &["dev"]);
        assert!(asked_for_the_line.contains(&wifi_only), "the line's job was looked at afresh: {asked_for_the_line:?}");
    }
}
