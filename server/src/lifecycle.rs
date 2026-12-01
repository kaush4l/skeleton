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
//!   can be applied once, within the plan lifetime, and applying any plan
//!   forgets every other one (they were made against an older machine).
//! - **Agents and impact** (docs/standard.md D-07). An agent may apply a
//!   low-impact plan itself (if its token's autonomy allows). A plan with a
//!   high-impact step waits for the owner, who approves it on the page. An
//!   agent may keep only a low-impact change it applied itself; anyone may
//!   undo.
//! - **Settings are saved on Keep**, never before, owner-only.
//! - **Time** is passed in by the caller (time since the server started),
//!   so the keep deadline is tested with plain numbers.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use wick_core::screen::{concept_screen, not_built_screen, proposal_screen, Phase};
use wick_core::{Action, Answers, Event, Impact, Keeper, Node, Order, Proposal, Stage, Status, UndoReason};
use wick_router::applier::{self, Applied, Pending};
use wick_router::files::{read_own, write_private};
use wick_router::journal::Journal;
use wick_router::layout::{elsewhere, Layout};
use wick_router::machine::Machine;
use wick_router::{registry, Concept};

use crate::config::{Autonomy, Mode, Scope};
use crate::secrets;

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// The most a job's settings file may be.
const LONGEST_SETTINGS: u64 = 256 * 1024;

/// Who asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor {
    /// A person logged in on the pages.
    Owner,
    /// An agent with the MCP token.
    Agent,
}

impl Actor {
    pub fn says(self) -> &'static str {
        match self {
            Actor::Owner => "the owner",
            Actor::Agent => "the agent (MCP token)",
        }
    }
}

/// The rules the server was started with.
#[derive(Clone, Debug)]
pub struct Rules {
    pub mode: Mode,
    pub keep_window: Duration,
    pub plan_lifetime: Duration,
    pub most_plans: usize,
    pub look_cache: Duration,
    pub agent_scope: Scope,
    pub agent_autonomy: Autonomy,
}

/// A plan that was shown and may be applied.
pub struct Planned {
    pub id: String,
    pub concept: String,
    pub proposal: Proposal,
    pub by: Actor,
    /// An agent asked to apply it, and it waits for the owner.
    pub waiting_for_owner: bool,
    made: Duration,
}

/// The one change applied and not yet kept.
struct InFlight {
    applied: Applied,
    concept: String,
    settings: String,
    by: Actor,
    impact: Impact,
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

pub struct Lifecycle {
    machine: Box<dyn Machine>,
    concepts: Vec<Concept>,
    layouts: Vec<Layout>,
    looked: BTreeMap<String, (Duration, Answers)>,
    journal: Journal,
    pending: Pending,
    keeper: Keeper,
    in_flight: Option<InFlight>,
    plans: Vec<Planned>,
    settings_dir: PathBuf,
    rules: Rules,
}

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
        let keeper = Keeper::new(rules.keep_window);
        let mut life = Lifecycle {
            machine,
            concepts: registry::built(),
            layouts,
            looked: BTreeMap::new(),
            journal,
            pending,
            keeper,
            in_flight: None,
            plans: Vec::new(),
            settings_dir,
            rules,
        };
        if let Some((plan, report)) = applier::recover(life.machine.as_ref(), &mut life.journal, &life.pending, &registry::find_way) {
            let how = if report.complete() { "fully".to_string() } else { format!("with problems: {}", report.failures.join(" ")) };
            eprintln!("wickd: plan {plan} was applied but never kept before wickd stopped; it was undone {how}.");
        }
        let machine = life.machine.as_ref();
        for concept in &mut life.concepts {
            concept.probe(&|thing| machine.has(thing));
            let id = concept.about().id;
            let path = life.settings_dir.join(format!("{id}.json"));
            match read_own(&path, LONGEST_SETTINGS)? {
                Some(text) => concept.load(&text)?,
                None => {
                    concept.adopt(&mut |way, look| machine.look(way, look));
                    if let Err(why) = write_private(&path, &concept.settings()) {
                        eprintln!("wickd: {why} The adopted settings for {id} are kept in memory only.");
                    }
                }
            }
        }
        let _ = life.journal.note("-", "wickd started");
        Ok(life)
    }

    pub fn mode(&self) -> Mode {
        self.rules.mode
    }

    pub fn machine_name(&self) -> &'static str {
        self.machine.name()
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

    /// Look at one job's machine state, reusing a look younger than the
    /// look-cache parameter.
    pub fn look(&mut self, id: &str, now: Duration) -> Option<Answers> {
        if let Some((when, answers)) = self.looked.get(id) {
            if now.saturating_sub(*when) < self.rules.look_cache {
                return Some(answers.clone());
            }
        }
        let machine = self.machine.as_ref();
        let concept = self.concepts.iter_mut().find(|c| c.about().id == id)?;
        let answers = concept.look(&mut |way, look| machine.look(way, look));
        self.looked.insert(id.to_string(), (now, answers.clone()));
        Some(answers)
    }

    /// A job's page (after a fresh look), or the honest page of a planned
    /// job, or `None` for an unknown id.
    pub fn screen(&mut self, id: &str, now: Duration) -> Option<Node<Action>> {
        if let Some(answers) = self.look(id, now) {
            let concept = self.concept(id)?;
            return Some(concept_screen(&concept.about(), &concept.ways(), concept.page(), concept.fields(), &answers));
        }
        let planned = registry::PLANNED.iter().find(|a| a.id == id)?;
        Some(not_built_screen(planned, &elsewhere(&self.layouts, id)))
    }

    /// Check changes and make a plan. Returns the plan's id; the plan (or
    /// its problems) is then shown with [`Lifecycle::plan_screen`].
    pub fn propose(&mut self, id: &str, typed: &[(String, String)], by: Actor, now: Duration) -> Result<String, String> {
        if self.concept(id).is_none() {
            return Err(format!("There is no built job called \"{}\".", id.chars().take(40).collect::<String>()));
        }
        self.looked.remove(id);
        self.look(id, now);
        let proposal = self.concept(id).map(|c| c.propose(typed)).ok_or("The job disappeared.")?;
        let plan_id = format!("p-{}", secrets::token()?.get(..32).unwrap_or_default());
        let note = if proposal.is_ready() {
            format!("{} proposed a change to {id}: {} step(s), {}", by.says(), proposal.plan().steps.len(), proposal.plan().impact().says())
        } else {
            format!("{} proposed a change to {id}: {} problem(s), nothing can run", by.says(), proposal.problems().len())
        };
        let _ = self.journal.note(&plan_id, &note);
        self.plans.push(Planned { id: plan_id.clone(), concept: id.to_string(), proposal, by, waiting_for_owner: false, made: now });
        let most = self.rules.most_plans.max(1);
        if self.plans.len() > most {
            let extra = self.plans.len() - most;
            self.plans.drain(..extra);
        }
        Ok(plan_id)
    }

    pub fn plan(&self, plan_id: &str) -> Option<&Planned> {
        self.plans.iter().find(|p| p.id == plan_id)
    }

    /// The page for a plan, with Apply (or the reason it is off, or the
    /// owner's Approve when an agent's plan waits).
    pub fn plan_screen(&self, plan_id: &str, now: Duration) -> Option<Node<Action>> {
        let planned = self.plan(plan_id)?;
        let about = self.concept(&planned.concept)?.about();
        let apply = self.may_apply(planned, now);
        let mut screen = proposal_screen(&about, &planned.proposal, plan_id, apply);
        if planned.waiting_for_owner {
            if let Node::Column { children, .. } = &mut screen {
                children.insert(
                    1,
                    Node::card(vec![
                        Node::badge("waiting for you", Status::Warning),
                        Node::body("An agent asked to apply this plan. It could cut someone off or open the router up, so it only runs if you approve it here."),
                        Node::button("Approve and apply", Action::Approve { plan: plan_id.to_string() }, true),
                    ]),
                );
            }
        }
        Some(screen)
    }

    fn may_apply(&self, planned: &Planned, now: Duration) -> Result<(), String> {
        if self.rules.mode == Mode::Observe {
            return Err(OBSERVE.into());
        }
        if now.saturating_sub(planned.made) > self.rules.plan_lifetime {
            return Err(
                "This plan is too old to apply: the machine may have changed since. Check the settings again for a fresh plan.".into()
            );
        }
        if self.keeper.plan().is_some() {
            return Err("Another change is still in flight. Keep it or undo it first.".into());
        }
        if planned.waiting_for_owner {
            return Err("This plan waits for the owner's approval.".into());
        }
        Ok(())
    }

    /// Apply a plan. An agent's high-impact plan is not run: it waits for
    /// the owner ([`Outcome::WaitingForOwner`]).
    pub fn apply(&mut self, plan_id: &str, by: Actor, now: Duration) -> Result<Outcome, String> {
        let planned =
            self.plan(plan_id).ok_or("There is no plan with that id: it was applied, replaced by a newer change, or is too old.")?;
        self.may_apply(planned, now)?;
        if !planned.proposal.is_ready() {
            return Err("This plan has problems; fix them and check again.".into());
        }
        let impact = planned.proposal.plan().impact();
        if by == Actor::Agent {
            if self.rules.agent_scope < Scope::Apply {
                return Err("The MCP token may not apply plans (its scope in wickd.json is read or plan).".into());
            }
            if planned.by != Actor::Agent {
                return Err("An agent may only apply plans it proposed itself.".into());
            }
            if !self.rules.agent_autonomy.allows(impact) {
                let _ = self.journal.note(
                    plan_id,
                    &format!(
                        "the agent asked to apply a change to {} ({}); it waits for the owner's approval",
                        planned.concept,
                        impact.says()
                    ),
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
        planned.waiting_for_owner = false;
        let _ = self.journal.note(plan_id, "the owner approved the agent's plan");
        let planned = self.plan(plan_id).ok_or("The plan disappeared.")?;
        self.may_apply(planned, now)?;
        self.run(plan_id, Actor::Owner, now)
    }

    fn run(&mut self, plan_id: &str, by: Actor, now: Duration) -> Result<Outcome, String> {
        let index = self.plans.iter().position(|p| p.id == plan_id).ok_or("The plan disappeared.")?;
        let planned = self.plans.remove(index);
        let way = *planned.proposal.way().ok_or("This plan names no way to run it with.")?;
        let impact = planned.proposal.plan().impact();
        if planned.proposal.plan().is_empty() {
            self.save(&planned.concept, planned.proposal.settings())?;
            let _ = self
                .journal
                .note(plan_id, &format!("{} saved settings for {}; nothing on the machine changed", by.says(), planned.concept));
            return Ok(Outcome::Saved);
        }
        self.keeper.handle(Event::Apply { plan: plan_id.to_string() })?;
        self.looked.clear();
        match applier::apply(self.machine.as_ref(), &mut self.journal, &self.pending, plan_id, &way, planned.proposal.plan()) {
            Ok(applied) => {
                self.keeper.handle(Event::Applied { now })?;
                let settings = planned.proposal.settings().to_string();
                self.in_flight = Some(InFlight { applied, concept: planned.concept, settings, by, impact });
                self.plans.clear();
                Ok(Outcome::Applied { seconds: self.keeper.seconds_left(now).unwrap_or(0) })
            }
            Err(failure) => {
                let _ = self.keeper.handle(Event::ApplyFailed);
                let back = if failure.undo.complete() {
                    "Everything that had run was undone.".to_string()
                } else {
                    format!("Undo had problems: {}", failure.undo.failures.join(" "))
                };
                Err(format!("{} {back}", failure.says))
            }
        }
    }

    /// Keep the change in flight. An agent may keep only a low-impact change
    /// it applied itself.
    pub fn keep(&mut self, by: Actor, now: Duration) -> Result<String, String> {
        let flight = self.in_flight.as_ref().ok_or("There is no change waiting to be kept.")?;
        if by == Actor::Agent && !(flight.by == Actor::Agent && flight.impact == Impact::Low) {
            return Err("Only the owner can keep this change, on the page: it is high impact, or the agent did not apply it.".into());
        }
        match self.keeper.handle(Event::Keep { now })? {
            Order::SaveSettings => {
                let Some(flight) = self.in_flight.take() else { return Err("The change disappeared.".into()) };
                let plan = flight.applied.plan().to_string();
                let saved = self.save(&flight.concept, &flight.settings);
                let _ = self.pending.clear();
                let _ = self.journal.note(&plan, &format!("kept by {}", by.says()));
                saved.map(|()| "Kept. The new settings are saved.".to_string())
            }
            Order::UndoSteps(why) => {
                self.undo_now(why);
                Err("Too late: the time to keep ran out, so the change was undone.".into())
            }
            _ => Ok(String::new()),
        }
    }

    /// Undo the change in flight now. Anyone may undo.
    pub fn undo(&mut self, by: Actor) -> Result<String, String> {
        match self.keeper.handle(Event::Undo)? {
            Order::UndoSteps(why) => {
                let _ = self.journal.note(self.keeper.plan().unwrap_or("-"), &format!("{} asked to undo", by.says()));
                Ok(self.undo_now(why))
            }
            _ => Ok(String::new()),
        }
    }

    /// Time passed: undo the change in flight if its time ran out.
    pub fn tick(&mut self, now: Duration) {
        if let Ok(Order::UndoSteps(why)) = self.keeper.handle(Event::Tick { now }) {
            self.undo_now(why);
        }
    }

    fn undo_now(&mut self, why: UndoReason) -> String {
        let Some(flight) = self.in_flight.take() else {
            let _ = self.keeper.handle(Event::Undone);
            return "There was nothing to undo.".into();
        };
        let report = applier::undo(self.machine.as_ref(), &mut self.journal, &self.pending, flight.applied, why.says());
        let _ = self.keeper.handle(Event::Undone);
        self.looked.clear();
        if report.complete() {
            "Undone: the machine is back to how it was.".into()
        } else {
            format!("Undone, but some undo commands failed: {}", report.failures.join(" "))
        }
    }

    /// Save a job's settings file (owner-only) and give the job the new
    /// settings.
    fn save(&mut self, id: &str, text: &str) -> Result<(), String> {
        let concept = self.concepts.iter_mut().find(|c| c.about().id == id).ok_or("The job disappeared.")?;
        concept.load(text)?;
        write_private(&self.settings_dir.join(format!("{id}.json")), text)
    }

    /// The change in flight: plan id, job, seconds left.
    pub fn in_flight(&self, now: Duration) -> Option<(String, String, u64)> {
        let flight = self.in_flight.as_ref()?;
        Some((flight.applied.plan().to_string(), flight.concept.clone(), self.keeper.seconds_left(now)?))
    }

    /// Plans an agent asked for that wait for the owner.
    pub fn waiting_for_owner(&self) -> impl Iterator<Item = &Planned> {
        self.plans.iter().filter(|p| p.waiting_for_owner)
    }

    /// Where the change in flight is in the lifecycle, for the lifecycle view.
    pub fn phase(&self) -> Option<(Phase, String)> {
        match self.keeper.stage() {
            Stage::Quiet => self.waiting_for_owner().next().map(|p| (Phase::Plan, p.id.clone())),
            Stage::Applying { plan } => Some((Phase::Apply, plan.clone())),
            Stage::Waiting { plan, .. } | Stage::Undoing { plan, .. } => Some((Phase::Keep, plan.clone())),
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

#[cfg(test)]
mod tests {
    use super::*;
    use wick_router::simulated::Simulated;

    struct Test {
        life: Lifecycle,
        folder: PathBuf,
    }

    impl Drop for Test {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    fn rules(mode: Mode) -> Rules {
        Rules {
            mode,
            keep_window: Duration::from_secs(90),
            plan_lifetime: Duration::from_secs(900),
            most_plans: 8,
            look_cache: Duration::ZERO,
            agent_scope: Scope::Apply,
            agent_autonomy: Autonomy::Low,
        }
    }

    fn start(name: &str, mode: Mode, board: Simulated) -> Test {
        let folder = std::env::temp_dir().join(format!("wickd-life-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let pending = Pending::in_file(folder.join("state/pending-apply.json"));
        let layouts = wick_router::layout::built_in(&registry::all_ids()).unwrap_or_default();
        let life = Lifecycle::start(Box::new(board), folder.join("settings"), Journal::in_memory(), pending, layouts, rules(mode));
        match life {
            Ok(life) => Test { life, folder },
            Err(why) => panic!("start failed: {why}"),
        }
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

    #[test]
    fn the_first_start_adopts_and_saves_every_jobs_settings_owner_only() {
        use std::os::unix::fs::PermissionsExt;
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
        let plan = propose_channel(&mut t, Actor::Agent);
        assert_eq!(t.life.apply(&plan, Actor::Agent, secs(2)), Ok(Outcome::WaitingForOwner));
        assert!(t.life.in_flight(secs(2)).is_none(), "nothing ran");
        assert_eq!(t.life.waiting_for_owner().count(), 1);
        assert_eq!(t.life.approve(&plan, secs(3)), Ok(Outcome::Applied { seconds: 90 }));
        assert!(t.life.keep(Actor::Agent, secs(4)).is_err_and(|e| e.contains("Only the owner")));
        assert!(t.life.keep(Actor::Owner, secs(5)).is_ok());
    }

    #[test]
    fn an_agent_may_apply_and_keep_a_low_impact_plan_itself() {
        let mut t = start("low", Mode::Apply, Simulated::new());
        let plan =
            t.life.propose("address-pool", &typed(&[("fixed", "02:00:00:00:00:0d 10.77.0.50")]), Actor::Agent, secs(1)).unwrap_or_default();
        assert_eq!(t.life.apply(&plan, Actor::Agent, secs(2)), Ok(Outcome::Applied { seconds: 90 }));
        assert!(t.life.keep(Actor::Agent, secs(3)).is_ok());
    }

    #[test]
    fn anyone_may_undo() {
        let mut t = start("undo", Mode::Apply, Simulated::new());
        let plan = propose_channel(&mut t, Actor::Owner);
        assert!(t.life.apply(&plan, Actor::Owner, secs(2)).is_ok());
        assert!(t.life.undo(Actor::Agent).is_ok_and(|s| s.starts_with("Undone")));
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
        let pending = Pending::in_file(record.clone());
        let layouts = wick_router::layout::built_in(&registry::all_ids()).unwrap_or_default();
        let restarted =
            Lifecycle::start(Box::new(board), t.folder.join("settings"), Journal::in_memory(), pending, layouts, rules(Mode::Apply));
        assert!(restarted.is_ok_and(|life| life.recent(50).join("\n").contains("wickd stopped before anyone pressed Keep")));
        assert!(!record.exists());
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
}
