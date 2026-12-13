//! The concept: a job, its ways, its settings and the latest look.
//!
//! This is what the server holds, one per job, and the only door into a job.
//! Jobs and ways ([`wick_core::Job`], [`wick_core::Way`]) are written per
//! job; this file is written once and keeps the rules for all of them:
//!
//! - only the questions the active way declared are asked;
//! - every typed value is checked against the form before the job sees it;
//! - the job's checks and the way's checks run before any plan is made;
//! - every command in a plan must be declared by the way, no secret may ride
//!   on a command line ([`wick_core::reach::refused_commands`]), and each
//!   step's impact comes from the declaration, not from the way;
//! - a change to an advanced setting (a parameter, the job's or the active
//!   way's own, or a safety switch) makes the proposal high impact, so an
//!   agent cannot loosen its own limits;
//! - **one way does the job at a time, and moving to another is a handover
//!   plan.** The way is the one found running at first start (or the first
//!   that can run). Two ways that both take part in handovers
//!   ([`Way::HANDOVER`]) can pass the job between them: the form then has a
//!   "Way" choice (under Advanced details), and choosing the other way makes
//!   one plan: the old way's stop steps (run with the old way's
//!   declaration), then the new way's start steps (with its own), carrying
//!   over the job's settings and the new way's own settings as it adopts
//!   them from the machine. It is always high impact, and without Keep undo
//!   puts the old way back (architecture O6). Each look of such a job also
//!   looks through the other way, so its start can be planned, and the form
//!   draws the other way's own fields under Advanced details (each saying
//!   which way it is for), so they can be filled in the same change. Without
//!   a handover their values are not used, but one that is not as drawn is
//!   still checked for shape, so a wrong value is refused whichever way is in
//!   use (black-box M1). A
//!   handover that would run nothing at all is refused unless the new way
//!   already does the job: it would only rename the way in the settings
//!   file (round-3 judging, UI3-01). A way that could run here but is not
//!   offered is named on the page with the reason. Between ways
//!   that do not both hand over, nothing changes: a typed `way` naming
//!   another is refused, and a settings file naming another is refused when
//!   it is loaded while wickd runs (a keep, a restore). At start, the first
//!   look checks the file's way against the machine: if another way is the
//!   one running, the page says so and nothing is planned but a handover to
//!   the way that runs, when the two hand over;
//! - two ways must never both say they are running; if they do, the page
//!   says so and the first listed is used;
//! - settings are stored as JSON:
//!   `{"way": "<way id>", "settings": {...}, "way_settings": {...}}`. The
//!   job reads only `settings`; `way_settings` belongs to the active way
//!   alone, with the values of its own parameters (and is left out when the
//!   way has nothing of its own).
//!
//! It lives here rather than in `wick-core` because it reads and writes
//! JSON, and core depends on serde alone.

use std::marker::PhantomData;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wick_core::screen::metrics_card;
use wick_core::{
    About, Action, Answer, Answers, Changes, Choice, Field, FieldKind, Job, Level, Look, Metric, Need, Node, Parameter, Plan, Problem,
    Proposal, Reading, Status, Step, Thing, Way, WayAbout, WayStatus, LOOK_ROUNDS,
};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// Whatever talks to the machine for a look: one question of one way in,
/// its answer out, shared so that a question several jobs ask is kept once.
pub type Ask<'a> = dyn FnMut(&WayAbout, &Look) -> Arc<Answer> + 'a;

/// A job, its ways, its settings and the latest look: what the server holds.
///
/// Rust needs one type to keep jobs with different settings in one list, so
/// the job hides behind a private trait (`Held`), and each way, with its own
/// settings and facts, behind another (`HeldWay`). Only [`Concept::new`]
/// builds them. Everything the server can do with a job is a method here.
pub struct Concept {
    held: Box<dyn Held>,
}

/// A job whose ways are being listed, best first:
/// `Concept::new(AddressPool).way(NmShared).way(Dnsmasq).build()`.
pub struct Building<J: Job> {
    holding: Holding<J>,
}

impl<J: Job> Building<J> {
    /// Add a way. When nothing says otherwise, the first way that is
    /// available and running is used.
    pub fn way<W: Way<J>>(mut self, way: W) -> Building<J> {
        let kept = Kept { way, own: W::Own::default(), facts: W::Facts::default(), beside: None, job: PhantomData };
        self.holding.ways.push(Box::new(kept));
        self.holding.missing.push(Vec::new());
        self
    }

    pub fn build(self) -> Concept {
        Concept { held: Box::new(self.holding) }
    }
}

impl Concept {
    /// Start a concept for this job; list its ways with [`Building::way`].
    #[allow(clippy::new_ret_no_self)]
    pub fn new<J: Job>(job: J) -> Building<J> {
        let holding = Holding {
            job,
            ways: Vec::new(),
            missing: Vec::new(),
            active: 0,
            standing: Standing::Unknown,
            settings: J::Settings::default(),
            seen: J::Seen::default(),
            looked: false,
        };
        Building { holding }
    }

    pub fn about(&self) -> About {
        self.held.about()
    }

    /// Every way, with what it is missing here and whether it is active.
    pub fn ways(&self) -> Vec<WayStatus> {
        self.held.ways()
    }

    /// The way doing the job now, if any way can run here.
    pub fn way(&self) -> Option<WayAbout> {
        self.held.way()
    }

    /// The numbers that tune the active way alone (its
    /// [`Way::PARAMETERS`]); empty for most ways. Their fields are in
    /// [`Concept::fields`], under "Advanced details".
    pub fn way_parameters(&self) -> &'static [Parameter] {
        self.held.way_parameters()
    }

    /// The numbers every way of this job is tuned by, way by way, in the
    /// order the ways are listed (most ways: none). The active way's are
    /// also in [`Concept::fields`]; the others' are used only once the job
    /// moves to that way.
    pub fn every_way_parameters(&self) -> Vec<(WayAbout, &'static [Parameter])> {
        self.held.every_way_parameters()
    }

    /// The numbers this job measures now ([`Job::metrics`]), from its
    /// latest look: the same look its page is drawn from, so reading them
    /// never asks the machine again. Before the first look, or when no way
    /// can run here, every number is [`Reading::Unknown`] with the reason,
    /// never the zero an empty look would give (BD-05).
    pub fn metrics(&self) -> Vec<Metric> {
        self.held.metrics()
    }

    /// A plain sentence when something about the way needs the owner: the
    /// settings file names one way while another runs, two ways say they
    /// run, or the named way cannot run here. The page shows it first.
    pub fn way_note(&self) -> Option<String> {
        self.held.way_note()
    }

    /// Check what each way needs against what is installed (`has`), once at
    /// start. A way with something missing cannot be active.
    pub fn probe(&mut self, has: &dyn Fn(&Thing) -> bool) {
        self.held.probe(has);
    }

    /// Look at the machine through the active way: ask its questions (only
    /// the ones it declared; any other gets the refusal as its answer), hand
    /// it the answers, and ask again if it now wants more, at most
    /// [`LOOK_ROUNDS`] rounds. `answer` is whatever talks to the machine;
    /// core never does. With no way available, nothing is asked. The first
    /// look after the settings file was loaded also asks the other ways
    /// whether one of them is the one running (see the file header).
    pub fn look(&mut self, answer: &mut dyn FnMut(&WayAbout, &Look) -> Answer) -> Answers {
        self.held.look(&mut |way, look| Arc::new(answer(way, look)))
    }

    /// [`Concept::look`] with answers that are shared, not copied: the
    /// server keeps what the machine said once per question and hands the
    /// same answer to every job that asks (P-24).
    pub fn look_shared(&mut self, answer: &mut Ask) -> Answers {
        self.held.look(answer)
    }

    /// What the owner still has to do, in the job's words, after its last
    /// look ([`wick_core::Job::next_step`], K-71).
    pub fn next_step(&self) -> Option<String> {
        self.held.next_step()
    }

    /// The facts part of the page, after the way's note, if there is one,
    /// and the numbers the job measures ([`Concept::metrics`]), if it
    /// measures any.
    pub fn page(&self) -> Node<Action> {
        self.held.page()
    }

    /// The form: the job's fields, then the way choice when the active way
    /// can hand the job to another (see the file header), then the active
    /// way's own fields and its own parameters, if it has any, then the
    /// own fields of each way it may hand the job to (under Advanced
    /// details, used only with a handover).
    pub fn fields(&self) -> Vec<Field> {
        self.held.fields()
    }

    /// Work out what typed changes would mean. This is the only way the
    /// server asks for a plan, so for every job:
    ///
    /// 1. every typed value is checked against the form (known setting,
    ///    right shape, bounded length) before the job sees it;
    /// 2. the job takes its values and the active way its own; the job and
    ///    the way check the new settings;
    /// 3. the active way plans; every command in the plan (and in its undo)
    ///    must be one the way declared, no secret may ride on a command
    ///    line, and each step is rated from the declaration;
    /// 4. changes to advanced settings are listed, which makes the proposal
    ///    high impact.
    pub fn propose(&self, typed: &[(String, String)]) -> Proposal {
        self.held.propose(typed)
    }

    /// The first time, with no settings file: use the way that is running
    /// (after a look with each available way), and adopt its settings.
    /// `answer` talks to the machine, as in [`Concept::look`].
    pub fn adopt(&mut self, answer: &mut dyn FnMut(&WayAbout, &Look) -> Answer) {
        self.held.adopt(&mut |way, look| Arc::new(answer(way, look)));
    }

    /// [`Concept::adopt`] with shared answers, as [`Concept::look_shared`].
    pub fn adopt_shared(&mut self, answer: &mut Ask) {
        self.held.adopt(answer);
    }

    /// The settings file's text (JSON). May hold secrets: only for the file.
    pub fn settings(&self) -> String {
        self.held.settings()
    }

    /// Take settings from the text of their file. A file naming another
    /// way than the one doing the job is refused once that way is known,
    /// unless the two hand over (a kept handover plan's settings); the next
    /// look then checks the machine (see the file header).
    pub fn load(&mut self, text: &str) -> Result<(), String> {
        self.held.load(text)
    }
}

/// The private face of a job with its ways. See [`Concept`].
trait Held: Send + Sync {
    fn about(&self) -> About;
    fn ways(&self) -> Vec<WayStatus>;
    fn way(&self) -> Option<WayAbout>;
    fn way_parameters(&self) -> &'static [Parameter];
    fn every_way_parameters(&self) -> Vec<(WayAbout, &'static [Parameter])>;
    fn metrics(&self) -> Vec<Metric>;
    fn way_note(&self) -> Option<String>;
    fn probe(&mut self, has: &dyn Fn(&Thing) -> bool);
    fn look(&mut self, answer: &mut Ask) -> Answers;
    fn next_step(&self) -> Option<String>;
    fn page(&self) -> Node<Action>;
    fn fields(&self) -> Vec<Field>;
    fn propose(&self, typed: &[(String, String)]) -> Proposal;
    fn adopt(&mut self, answer: &mut Ask);
    fn settings(&self) -> String;
    fn load(&mut self, text: &str) -> Result<(), String>;
}

/// The private face of one way, with its own settings and facts, for one
/// job. The job only ever sees its own types through it.
trait HeldWay<J: Job>: Send + Sync {
    fn about(&self) -> WayAbout;
    fn parameters(&self) -> &'static [Parameter];
    /// Look in rounds; keep this way's facts, return the job's.
    fn look(&mut self, settings: &J::Settings, answer: &mut Ask) -> (Answers, J::Seen);
    fn in_use(&self, seen: &J::Seen) -> bool;
    /// Can it do the job here, by what it saw ([`Way::runs_here`])?
    fn runs_here(&self, seen: &J::Seen) -> bool;
    /// Adopt what runs: keep this way's own settings, return the job's.
    fn adopt(&mut self, seen: &J::Seen) -> J::Settings;
    /// This way's own fields, then one advanced field per parameter.
    fn fields(&self) -> Vec<Field>;
    /// Take this way's own changes (on a copy), check, plan. The new own
    /// settings come back as JSON for the settings file.
    fn propose(
        &self,
        old: &J::Settings,
        new: &J::Settings,
        seen: &J::Seen,
        changes: &Changes,
    ) -> Result<(Option<Value>, Plan), Vec<Problem>>;
    /// This way's own settings as JSON; `None` when they are the defaults.
    fn own(&self) -> Option<Value>;
    fn load_own(&mut self, value: Option<Value>) -> Result<(), String>;
    /// Does this way take part in handovers ([`Way::HANDOVER`])?
    fn hands_over(&self) -> bool;
    /// Why it does not ([`Way::WHY_NO_HANDOVER`]); empty when it does, or
    /// when nobody said.
    fn why_no_handover(&self) -> &'static str;
    /// Does this way already do the job, by what it saw in its last look
    /// beside the active way?
    fn runs_beside(&self) -> bool;
    /// Look as a way the job may be handed to: keep what it saw (the job's
    /// facts as this way reads them) beside its own facts.
    fn look_beside(&mut self, settings: &J::Settings, answer: &mut Ask) -> Answers;
    /// What this way saw in its last look beside the active one.
    fn seen_beside(&self) -> Option<&J::Seen>;
    /// This way's own fields as it would start (adopted from its look beside).
    fn fields_beside(&self) -> Vec<Field>;
    /// This way's own checks of values typed for it while it is not in use
    /// (black-box M1, BB-16): the problems with the settings typed here.
    fn shapes_beside(&self, settings: &J::Settings, changes: &Changes, typed: &[String]) -> Vec<Problem>;
    /// The steps that take this way's work off the machine ([`Way::stop`]).
    fn stop(&self, settings: &J::Settings, seen: &J::Seen) -> Vec<Step>;
    /// Take the job over: this way's own settings adopted from its look
    /// beside, then the owner's changes, its checks, and its start steps
    /// ([`Way::start`]). The new own settings come back as JSON.
    fn take_over(&self, old: &J::Settings, new: &J::Settings, changes: &Changes) -> Result<(Option<Value>, Plan), Vec<Problem>>;
}

/// One way, with what only it knows.
struct Kept<J: Job, W: Way<J>> {
    way: W,
    own: W::Own,
    facts: W::Facts,
    /// What it saw when it last looked beside the active way, as a way the
    /// job may be handed to; `None` while it is the active way.
    beside: Option<J::Seen>,
    job: PhantomData<fn() -> J>,
}

/// Own settings as JSON, left out of the file when they are the defaults.
fn own_value<O: Serialize + Default + PartialEq>(own: &O) -> Option<Value> {
    if *own == O::default() {
        None
    } else {
        serde_json::to_value(own).ok()
    }
}

/// Said when the way chosen to take the job over has not looked at the
/// machine yet (the page was not opened since wickd started).
const NOT_LOOKED_BESIDE: &str = "The way chosen to take this job over has not looked at the machine yet, so its start cannot be planned. Open the page again, then choose it.";

/// Said when a way declares parameters but keeps no values for them: a
/// mistake in the way's file, never the owner's.
const NOWHERE_TO_KEEP: &str = "This way declares parameters but keeps no values for them (its Way::tuning), so they cannot be changed.";

impl<J: Job, W: Way<J>> Kept<J, W> {
    /// The values of this way's parameters in `own`, when it has any.
    fn tuning_of(own: &mut W::Own) -> Option<&mut wick_core::Tuning> {
        if W::PARAMETERS.is_empty() {
            None
        } else {
            W::tuning(own)
        }
    }

    /// This way's own fields for `own`, then one advanced field per parameter.
    fn fields_for(&self, own: &W::Own) -> Vec<Field> {
        let mut fields = self.way.fields(own);
        if !W::PARAMETERS.is_empty() {
            let mut own = own.clone();
            let values = Self::tuning_of(&mut own).map(|t| t.clone()).unwrap_or_default();
            fields.extend(W::PARAMETERS.iter().map(|p| p.field(values.get(p), Level::Advanced)));
        }
        fields
    }

    /// Take the owner's changes into a copy of `own` and check it: the
    /// way's own fields, its parameters, then its checks.
    fn taken(
        &self,
        mut own: W::Own,
        old: &J::Settings,
        new: &J::Settings,
        seen: &J::Seen,
        changes: &Changes,
    ) -> Result<W::Own, Vec<Problem>> {
        let mut problems = self.way.take(&mut own, changes);
        self.way.make(&mut own, &self.facts);
        if !W::PARAMETERS.is_empty() {
            match Self::tuning_of(&mut own) {
                Some(tuning) => tuning.apply(changes, W::PARAMETERS),
                None => problems.push(Problem::general(NOWHERE_TO_KEEP)),
            }
        }
        problems.extend(self.way.check(old, new, &own, seen, &self.facts));
        if problems.is_empty() {
            Ok(own)
        } else {
            Err(problems)
        }
    }

    /// The own settings this way would start with: adopted from what it saw
    /// beside the active way.
    fn adopted_beside(&self) -> Option<W::Own> {
        self.beside.as_ref().map(|seen| self.way.adopt(seen, &self.facts).1)
    }
}

impl<J: Job, W: Way<J>> HeldWay<J> for Kept<J, W> {
    fn about(&self) -> WayAbout {
        self.way.about()
    }

    fn parameters(&self) -> &'static [Parameter] {
        W::PARAMETERS
    }

    fn look(&mut self, settings: &J::Settings, answer: &mut Ask) -> (Answers, J::Seen) {
        let about = self.way.about();
        let mut answers = Answers::new();
        let (mut seen, mut facts) = (J::Seen::default(), W::Facts::default());
        for _ in 0..LOOK_ROUNDS {
            let new: Vec<Look> = self.way.looks(settings, &self.own, &seen, &facts).into_iter().filter(|l| !answers.has(l)).collect();
            if new.is_empty() {
                break;
            }
            for question in new {
                let reply = match wick_core::reach::check_look(&about, &question) {
                    Ok(()) => answer(&about, &question),
                    Err(refused) => Arc::new(Answer::Failed(refused)),
                };
                answers.insert_shared(question, reply);
            }
            (seen, facts) = self.way.see(settings, &self.own, &answers);
        }
        self.facts = facts;
        (answers, seen)
    }

    fn in_use(&self, seen: &J::Seen) -> bool {
        self.way.in_use(seen, &self.facts)
    }

    fn runs_here(&self, seen: &J::Seen) -> bool {
        self.way.runs_here(seen, &self.facts)
    }

    fn adopt(&mut self, seen: &J::Seen) -> J::Settings {
        let (settings, own) = self.way.adopt(seen, &self.facts);
        self.own = own;
        settings
    }

    fn fields(&self) -> Vec<Field> {
        self.fields_for(&self.own)
    }

    fn propose(
        &self,
        old: &J::Settings,
        new: &J::Settings,
        seen: &J::Seen,
        changes: &Changes,
    ) -> Result<(Option<Value>, Plan), Vec<Problem>> {
        let own = self.taken(self.own.clone(), old, new, seen, changes)?;
        Ok((own_value(&own), self.way.plan(old, new, &own, seen, &self.facts)))
    }

    fn own(&self) -> Option<Value> {
        own_value(&self.own)
    }

    fn load_own(&mut self, value: Option<Value>) -> Result<(), String> {
        let mut own: W::Own = match value {
            None => W::Own::default(),
            Some(value) => serde_json::from_value(value).map_err(|e| format!("way_settings: {e}."))?,
        };
        if let Some(problem) = Self::tuning_of(&mut own).and_then(|t| t.check(W::PARAMETERS).into_iter().next()) {
            return Err(format!("way_settings: {}", problem.says));
        }
        self.own = own;
        self.beside = None;
        Ok(())
    }

    fn hands_over(&self) -> bool {
        W::HANDOVER
    }

    fn why_no_handover(&self) -> &'static str {
        W::WHY_NO_HANDOVER
    }

    fn runs_beside(&self) -> bool {
        self.beside.as_ref().is_some_and(|seen| self.way.in_use(seen, &self.facts))
    }

    // The handover methods below start with `if !W::HANDOVER`: for a way
    // that takes no part, the compiler drops the rest (it is a constant), so
    // the many ways that never hand over cost no code for it.
    fn look_beside(&mut self, settings: &J::Settings, answer: &mut Ask) -> Answers {
        if !W::HANDOVER {
            return Answers::new();
        }
        let (answers, seen) = self.look(settings, answer);
        self.beside = Some(seen);
        answers
    }

    fn seen_beside(&self) -> Option<&J::Seen> {
        self.beside.as_ref()
    }

    fn fields_beside(&self) -> Vec<Field> {
        if !W::HANDOVER {
            return Vec::new();
        }
        self.adopted_beside().map(|own| self.fields_for(&own)).unwrap_or_default()
    }

    fn shapes_beside(&self, settings: &J::Settings, changes: &Changes, typed: &[String]) -> Vec<Problem> {
        if !W::HANDOVER {
            return Vec::new();
        }
        let unseen = J::Seen::default();
        let seen = self.beside.as_ref().unwrap_or(&unseen);
        let own = self.adopted_beside().unwrap_or_default();
        // Only what is about a value typed here: the way's other checks (a
        // device it would need) are for a handover, not for a save.
        let about_typed = |p: &Problem| p.setting.as_ref().is_some_and(|s| typed.contains(s));
        self.taken(own, settings, settings, seen, changes).err().unwrap_or_default().into_iter().filter(about_typed).collect()
    }

    fn stop(&self, settings: &J::Settings, seen: &J::Seen) -> Vec<Step> {
        if !W::HANDOVER {
            return Vec::new();
        }
        self.way.stop(settings, &self.own, seen, &self.facts)
    }

    fn take_over(&self, old: &J::Settings, new: &J::Settings, changes: &Changes) -> Result<(Option<Value>, Plan), Vec<Problem>> {
        if !W::HANDOVER {
            return Err(vec![Problem::general(NO_SWITCH)]);
        }
        let (Some(seen), Some(own)) = (self.beside.as_ref(), self.adopted_beside()) else {
            return Err(vec![Problem::general(NOT_LOOKED_BESIDE)]);
        };
        let own = self.taken(own, old, new, seen, changes)?;
        let plan = self.way.start(old, new, &own, seen, &self.facts)?;
        Ok((own_value(&own), plan))
    }
}

/// What is known about which way does the job on the machine.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Standing {
    /// Nothing yet: no settings were loaded or adopted.
    Unknown,
    /// Loaded from the settings file at start; the next look checks that no
    /// other way is the one running.
    Unchecked,
    /// Adopted from the machine, or loaded and checked: the active way is
    /// the one doing the job (or nothing does it yet).
    Settled,
    /// The settings file names the active way, but this other way is the
    /// one running. Nothing is planned until the file names it again.
    RunsElsewhere(&'static str),
    /// Several ways say they are running; the first listed is active.
    Crowded(Vec<&'static str>),
}

struct Holding<J: Job> {
    job: J,
    ways: Vec<Box<dyn HeldWay<J>>>,
    /// Per way: the needs not installed here.
    missing: Vec<Vec<Need>>,
    /// Index of the active way.
    active: usize,
    standing: Standing,
    settings: J::Settings,
    seen: J::Seen,
    /// The active way has looked at the machine at least once, so `seen`
    /// holds what it read, not the empty facts the concept started with.
    looked: bool,
}

/// The settings file: which way does the job, the job's settings, and the
/// active way's own settings (only that way reads them).
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsFile<S> {
    way: String,
    settings: S,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    way_settings: Option<Value>,
}

/// The most old keys one file may lose on load: past this, the file is
/// refused as it would have been (it is more likely damaged than old).
const MOST_OLD_KEYS: usize = 16;

/// Read `value` as a settings file, leaving out keys an older version
/// wrote that this one no longer knows (`deny_unknown_fields` names them
/// one at a time): each is taken out where it is found, and the read is
/// tried again. Returns what was read and the keys left out. Any other
/// problem (a wrong type, a missing key) is still an error.
pub fn without_old_keys<T: serde::de::DeserializeOwned>(mut value: Value) -> Result<(T, Vec<String>), serde_json::Error> {
    let mut dropped = Vec::new();
    loop {
        let error = match serde_json::from_value::<T>(value.clone()) {
            Ok(read) => return Ok((read, dropped)),
            Err(error) => error,
        };
        let message = error.to_string();
        let key = message.strip_prefix("unknown field `").and_then(|rest| rest.split('`').next()).map(str::to_string);
        let Some(key) = key.filter(|_| dropped.len() < MOST_OLD_KEYS) else { return Err(error) };
        if !remove_key(&mut value, &key) {
            return Err(error);
        }
        dropped.push(key);
    }
}

/// Take the first `key` found in `value` out (objects, depth first);
/// false when there is none.
fn remove_key(value: &mut Value, key: &str) -> bool {
    match value {
        Value::Object(map) if map.contains_key(key) => map.remove(key).is_some(),
        Value::Object(map) => map.values_mut().any(|v| remove_key(v, key)),
        Value::Array(items) => items.iter_mut().any(|v| remove_key(v, key)),
        _ => false,
    }
}

/// The key a form or an agent might use to ask for another way.
const WAY_KEY: &str = "way";

/// Why a way cannot be chosen: the one sentence the form, the loader and
/// the guide all say.
const NO_SWITCH: &str = "Moving this job to another way needs a handover plan (the old way's work taken off, the new way's put on, in one plan), and only ways that both write one are offered. The way is the one wickd found running when it first started.";

/// The label of the way choice on the form (and its guide heading, `### Way`).
const WAY_LABEL: &str = "Way";

/// Why a job's numbers are not known when no way of doing it can run here.
const NO_WAY_TO_MEASURE: &str = "no way of doing this job can run here";

/// Why a job's numbers are not known before its first look.
const NOT_LOOKED_YET: &str = "not read since wickd started; open this job's page to read it";

// What follows names no job's types, so it is built once for every job.

/// The way choice: `options` are the active way and every way it may hand
/// the job to; the value is the active way (or, for a restored backup's
/// form, the way the backup names).
pub(crate) fn way_choice_field(options: Vec<Choice>, active: &str) -> Field {
    let field = Field::new(
        WAY_KEY,
        WAY_LABEL,
        "the program that does this job; another one takes over through a handover plan",
        "Which program does this job. Choosing another makes one plan: the work of the way in use comes off, the new way's goes on, and if you do not press Keep in time, all of it goes back.",
        FieldKind::Choice { options },
        active,
    );
    field.advanced()
}

/// The typed pairs a way taking the job over reads. The old way's own
/// fields come with the whole form: those the new way does not have mean
/// nothing to it and are left out, and one both ways have (a packet size)
/// is left out too while it still holds the old way's value, so the new way
/// starts from what it adopted unless the owner typed something else.
fn typed_for_the_new_way(typed: &[(String, String)], old_fields: Vec<Field>, new_fields: &[Field]) -> Vec<(String, String)> {
    let old_only =
        |key: &str, value: &str| old_fields.iter().any(|f| f.key == key && (f.value == value || !new_fields.iter().any(|n| n.key == key)));
    typed.iter().filter(|(key, value)| !old_only(key, value)).cloned().collect()
}

/// A field of a way the job may be handed to, as the form shows it beside
/// the active way's: under Advanced details, saying which way it is for.
fn for_the_way_beside(mut field: Field, title: &str) -> Field {
    field.help = format!("Only for \"{title}\": used when you choose it under Way. {}", field.help);
    field.advanced()
}

/// Why a handover that would run nothing is refused: it would only rename
/// the way in the settings file while the work stays where it was (round-3
/// judging, UI3-01).
fn nothing_handed(new: &str) -> String {
    format!(
        "Choosing \"{new}\" would run nothing on the machine: the settings file would name it while the work stays where it is. Fill in its settings in the same change as Way (under Advanced details, each field whose help says it is only for \"{new}\")."
    )
}

/// What the page says of a way the active one cannot hand the job to.
fn not_offered(title: &str, why: &str) -> String {
    if why.is_empty() {
        format!("\"{title}\" is not offered from this page: nobody has written the plan that moves this job to it and back yet.")
    } else {
        format!("\"{title}\" is not offered from this page: {why}")
    }
}

/// The page's first sentence when the settings file names the way `named`
/// but `running` is the one doing job `id`; `offered`: the two hand over.
fn runs_elsewhere(named: &str, running: &str, id: &str, offered: bool) -> String {
    if offered {
        format!(
            "The settings file names the way \"{named}\", but \"{running}\" is the one doing this job on the machine. Nothing else is planned until they agree: choose \"{running}\" under Way (Advanced details) to hand the job to it in one plan, or put \"way\": \"{running}\" back in {id}.json and start wickd again."
        )
    } else {
        format!(
            "The settings file names the way \"{named}\", but \"{running}\" is the one doing this job on the machine. These two ways do not hand over (no plan takes one off and puts the other on), so nothing is planned here: put \"way\": \"{running}\" back in {id}.json and start wickd again."
        )
    }
}

impl<J: Job> Holding<J> {
    fn available(&self, index: usize) -> bool {
        self.missing.get(index).is_some_and(Vec::is_empty)
    }

    fn active_way(&self) -> Option<&dyn HeldWay<J>> {
        if self.available(self.active) {
            self.ways.get(self.active).map(|w| w.as_ref())
        } else {
            None
        }
    }

    /// The id of the way at this index ("" if there is none).
    fn id_of(&self, index: usize) -> &'static str {
        self.ways.get(index).map(|w| w.about().id).unwrap_or_default()
    }

    fn file_text(&self, way: &str, settings: &J::Settings, way_settings: Option<Value>) -> String {
        let file = SettingsFile { way: way.to_string(), settings: settings.clone(), way_settings };
        serde_json::to_string_pretty(&file).unwrap_or_default()
    }

    /// The labels of advanced fields whose value these changes alter.
    fn advanced_changes(&self, fields: &[Field], changes: &Changes) -> Vec<String> {
        let altered = |f: &&Field| f.level == Level::Advanced && changes.get(&f.key).is_some_and(|new| new != f.value);
        fields.iter().filter(altered).map(|f| f.label.clone()).collect()
    }

    /// The ways the job may be handed to from the active way: other
    /// available ways, when the active way and each of them take part in
    /// handovers ([`Way::HANDOVER`]).
    fn handover_targets(&self) -> Vec<usize> {
        let active_hands_over = self.active_way().is_some_and(|w| w.hands_over());
        let others = (0..self.ways.len()).filter(|&i| i != self.active && self.available(i));
        others.filter(|&i| active_hands_over && self.ways.get(i).is_some_and(|w| w.hands_over())).collect()
    }

    /// The way choice: the active way and every way it may hand the job to.
    /// `None` when there is no other way to choose.
    fn way_choice(&self) -> Option<Field> {
        let targets = self.handover_targets();
        if targets.is_empty() {
            return None;
        }
        let options = std::iter::once(self.active).chain(targets).filter_map(|i| self.ways.get(i)).map(|w| {
            let about = w.about();
            Choice::new(about.id, about.title)
        });
        Some(way_choice_field(options.collect(), self.id_of(self.active)))
    }

    /// The own fields of every way the job may be handed to, as it would
    /// start, so the owner can fill them in the same change as Way: each
    /// under Advanced details and saying which way it is for. A key the
    /// form already has (the job's, the active way's, an earlier way's) is
    /// not drawn twice.
    fn beside_fields(&self, form: &[Field]) -> Vec<Field> {
        let mut keys: Vec<String> = form.iter().map(|f| f.key.clone()).collect();
        let mut fields = Vec::new();
        for way in self.handover_targets().into_iter().filter_map(|i| self.ways.get(i)) {
            let title = way.about().title;
            for field in way.fields_beside() {
                if keys.contains(&field.key) {
                    continue;
                }
                keys.push(field.key.clone());
                fields.push(for_the_way_beside(field, title));
            }
        }
        fields
    }

    /// Each way beside checks the values typed for its own fields, as it
    /// would if it were in use (BB-16).
    fn shapes_beside(&self, typed: &[(String, String)]) -> Vec<Problem> {
        let mut problems = Vec::new();
        for way in self.handover_targets().into_iter().filter_map(|i| self.ways.get(i)) {
            let fields = way.fields_beside();
            let mine: Vec<(String, String)> = typed.iter().filter(|(k, _)| fields.iter().any(|f| &f.key == k)).cloned().collect();
            if mine.is_empty() {
                continue;
            }
            let keys: Vec<String> = mine.iter().map(|(k, _)| k.clone()).collect();
            match Changes::check(&mine, &fields) {
                Ok(changes) => problems.extend(way.shapes_beside(&self.settings, &changes, &keys)),
                Err(more) => problems.extend(more),
            }
        }
        problems
    }

    /// The ways the active one cannot hand the job to, though they could
    /// run here, each with the sentence that says why.
    fn not_offered_notes(&self) -> Vec<String> {
        let targets = self.handover_targets();
        let others = (0..self.ways.len()).filter(|&i| i != self.active && self.available(i) && !targets.contains(&i));
        let why = |w: &dyn HeldWay<J>| {
            let reason =
                if w.hands_over() { self.active_way().map(|a| a.why_no_handover()).unwrap_or_default() } else { w.why_no_handover() };
            not_offered(w.about().title, reason)
        };
        others.filter_map(|i| self.ways.get(i)).map(|w| why(w.as_ref())).collect()
    }

    /// Does the plan run anything at all? A handover that runs nothing is
    /// refused unless the new way already does the job.
    fn runs_something(plan: &Plan) -> bool {
        plan.steps.iter().any(|s| !s.commands.is_empty())
    }

    /// The way the typed pairs choose to hand the job to: `None` when they
    /// name no way, or the active one (old forms and agents send it; it
    /// changes nothing); the refusal when they name a way the job cannot be
    /// handed to.
    fn chosen_way(&self, typed: &[(String, String)]) -> Result<Option<usize>, Problem> {
        let Some((_, named)) = typed.iter().rev().find(|(key, _)| key == WAY_KEY) else { return Ok(None) };
        if named == self.id_of(self.active) {
            return Ok(None);
        }
        let index = self.ways.iter().position(|w| w.about().id == named);
        match index.filter(|i| self.handover_targets().contains(i)) {
            Some(index) => Ok(Some(index)),
            None => Err(Problem::general(NO_SWITCH)),
        }
    }

    /// Look through every way the job may be handed to, beside the active
    /// one, so a handover can be planned. A question the active way already
    /// asked is answered from its answer, not asked again.
    fn look_beside(&mut self, answer: &mut Ask, answers: &mut Answers) {
        for index in self.handover_targets() {
            let Some(way) = self.ways.get_mut(index) else { continue };
            // The active way's answers are read where they are, not copied
            // for each way beside (research RQ-H4).
            let known: &Answers = answers;
            let more = way.look_beside(&self.settings, &mut |about, look| known.get_shared(look).unwrap_or_else(|| answer(about, look)));
            for (look, reply) in more.iter_shared() {
                answers.insert_shared(look.clone(), Arc::clone(reply));
            }
        }
    }

    /// The first look after loading: if the active way is not the one
    /// running, ask the others whether one of them is.
    fn check_standing(&mut self, seen_by_active: bool, answer: &mut Ask, answers: &mut Answers) {
        self.standing = Standing::Settled;
        if seen_by_active {
            return;
        }
        for index in (0..self.ways.len()).filter(|&i| i != self.active) {
            if !self.available(index) {
                continue;
            }
            let Some(way) = self.ways.get_mut(index) else { continue };
            let (more, seen) = way.look(&self.settings, answer);
            for (look, reply) in more.iter_shared() {
                answers.insert_shared(look.clone(), Arc::clone(reply));
            }
            if way.in_use(&seen) {
                self.standing = Standing::RunsElsewhere(way.about().id);
                return;
            }
        }
    }
}

impl<J: Job> Held for Holding<J> {
    fn about(&self) -> About {
        self.job.about()
    }

    fn ways(&self) -> Vec<WayStatus> {
        let targets = self.handover_targets();
        let ways = self.ways.iter().enumerate();
        ways.map(|(i, w)| WayStatus {
            about: w.about(),
            missing: self.missing.get(i).cloned().unwrap_or_default(),
            active: i == self.active,
            hands_over: w.hands_over(),
            offered: targets.contains(&i),
        })
        .collect()
    }

    /// The active way, when it can run here, without listing every way
    /// (research RQ-L2).
    fn way(&self) -> Option<WayAbout> {
        self.active_way().map(|w| w.about())
    }

    fn way_parameters(&self) -> &'static [Parameter] {
        self.active_way().map(|w| w.parameters()).unwrap_or_default()
    }

    fn every_way_parameters(&self) -> Vec<(WayAbout, &'static [Parameter])> {
        self.ways.iter().map(|w| (w.about(), w.parameters())).collect()
    }

    fn metrics(&self) -> Vec<Metric> {
        let metrics = self.job.metrics(&self.settings, &self.seen);
        let why = if !self.available(self.active) {
            NO_WAY_TO_MEASURE
        } else if !self.looked {
            NOT_LOOKED_YET
        } else {
            return metrics;
        };
        metrics.into_iter().map(|m| Metric { reading: Reading::Unknown(why.to_string()), ..m }).collect()
    }

    fn way_note(&self) -> Option<String> {
        let named = self.id_of(self.active);
        if let Standing::RunsElsewhere(running) = &self.standing {
            let index = self.ways.iter().position(|w| w.about().id == *running);
            let offered = index.is_some_and(|i| self.handover_targets().contains(&i));
            return Some(runs_elsewhere(named, running, self.job.about().id, offered));
        }
        if let Standing::Crowded(running) = &self.standing {
            return Some(format!(
                "More than one way says it is doing this job on the machine ({}). wickd uses \"{named}\", listed first, and leaves the others alone: stop the ones you do not want.",
                running.join(", ")
            ));
        }
        // The way named cannot run here while another could: say what it
        // needs. (With no way able to run, the ways card says it all.)
        let missing = self.missing.get(self.active).filter(|m| !m.is_empty())?;
        if !(0..self.ways.len()).any(|i| self.available(i)) {
            return None;
        }
        let needs: Vec<String> = missing.iter().map(|n| n.thing.shown()).collect();
        Some(format!(
            "This job is done by \"{named}\", which cannot run here: it needs {} (this page says how to install it). {NO_SWITCH}",
            needs.join(" and ")
        ))
    }

    fn probe(&mut self, has: &dyn Fn(&Thing) -> bool) {
        self.missing = self.ways.iter().map(|w| w.about().needs.iter().filter(|n| !has(&n.thing)).copied().collect()).collect();
        if !self.available(self.active) {
            self.active = (0..self.ways.len()).find(|&i| self.available(i)).unwrap_or(self.active);
        }
    }

    fn look(&mut self, answer: &mut Ask) -> Answers {
        if !self.available(self.active) {
            return Answers::new();
        }
        let Some(way) = self.ways.get_mut(self.active) else { return Answers::new() };
        let (mut answers, mut seen) = way.look(&self.settings, answer);
        let running = way.in_use(&seen);
        self.job.carry(&self.seen, &mut seen);
        self.seen = seen;
        self.looked = true;
        if self.standing == Standing::Unchecked {
            self.check_standing(running, answer, &mut answers);
        }
        self.look_beside(answer, &mut answers);
        answers
    }

    fn next_step(&self) -> Option<String> {
        self.job.next_step(&self.settings, &self.seen)
    }

    fn page(&self) -> Node<Action> {
        let mut parts = Vec::new();
        if let Some(note) = self.way_note() {
            parts.push(Node::card(vec![Node::row(vec![Node::badge("way", Status::Warning), Node::body(note)])]));
        }
        parts.push(self.job.page(&self.settings, &self.seen));
        let metrics = self.metrics();
        if !metrics.is_empty() {
            parts.push(metrics_card(metrics));
        }
        let not_offered = self.not_offered_notes();
        if !not_offered.is_empty() {
            let mut card = vec![Node::heading("Ways not offered here")];
            card.extend(not_offered.into_iter().map(Node::muted));
            parts.push(Node::card(card));
        }
        match parts.len() {
            1 => parts.remove(0),
            _ => Node::column(parts),
        }
    }

    fn fields(&self) -> Vec<Field> {
        let mut fields = self.job.fields(&self.settings);
        fields.extend(self.way_choice());
        if let Some(way) = self.active_way() {
            fields.extend(way.fields());
        }
        let beside = self.beside_fields(&fields);
        fields.extend(beside);
        fields
    }

    /// One flow for every plan, so it is written (and built) once per job:
    /// the active way plans, or, when the typed pairs choose another way,
    /// that way takes the job over (see the file header): the job's changes
    /// and checks with what the new way saw, the new way's own settings
    /// adopted from its look and changed by the owner, then one plan, the
    /// old way's stop steps and the new way's start. A handover is always
    /// high impact: the way choice is an advanced field.
    fn propose(&self, typed: &[(String, String)]) -> Proposal {
        let Some(way) = self.active_way() else {
            let says =
                self.way_note().unwrap_or_else(|| "No way of doing this job can run here; this page lists what each way needs.".into());
            return Proposal::refused(Problem::general(says));
        };
        let chosen = match self.chosen_way(typed) {
            Ok(chosen) => chosen,
            Err(problem) => return Proposal::refused(problem),
        };
        if let (Standing::RunsElsewhere(running), Some(note)) = (&self.standing, self.way_note()) {
            // Only a handover to the way that runs puts this right here.
            if !chosen.is_some_and(|i| self.id_of(i) == *running) {
                return Proposal::refused(Problem::general(note));
            }
        }
        let taking_over = chosen.and_then(|i| self.ways.get(i)).map(|w| w.as_ref());
        let seen = match taking_over.map(|new| new.seen_beside()) {
            None => &self.seen,
            Some(Some(seen)) => seen,
            Some(None) => return Proposal::refused(Problem::general(NOT_LOOKED_BESIDE)),
        };
        let mut fields = self.job.fields(&self.settings);
        fields.extend(self.way_choice());
        let typed = match taking_over {
            Some(new) => {
                let new_fields = new.fields_beside();
                // What the form drew for the ways beside, as the owner saw
                // it: a value left as drawn (perhaps another way's, when
                // two share a key) is not the owner's choice for this one.
                let mut drawn: Vec<Field> = fields.clone();
                drawn.extend(way.fields());
                let beside = self.beside_fields(&drawn);
                let as_drawn = |(key, value): &(String, String)| beside.iter().any(|f| &f.key == key && &f.value == value);
                let typed: Vec<(String, String)> =
                    typed_for_the_new_way(typed, way.fields(), &new_fields).into_iter().filter(|pair| !as_drawn(pair)).collect();
                fields.extend(new_fields);
                typed
            }
            None => {
                fields.extend(way.fields());
                // The fields of the ways beside come with the whole form;
                // without a handover they mean nothing. A value that is not
                // the one drawn must still have the field's shape, so a
                // wrong value gets the same answer whichever way is in use
                // (black-box M1).
                let beside = self.beside_fields(&fields);
                let changed = |(key, value): &&(String, String)| beside.iter().any(|f| &f.key == key && &f.value != value);
                let typed_beside: Vec<(String, String)> = typed.iter().filter(changed).cloned().collect();
                if let Err(problems) = Changes::check(&typed_beside, &beside) {
                    return Proposal::new(String::new(), problems, Plan::empty());
                }
                let problems = self.shapes_beside(&typed_beside);
                if !problems.is_empty() {
                    return Proposal::new(String::new(), problems, Plan::empty());
                }
                let beside: Vec<String> = beside.into_iter().map(|f| f.key).collect();
                typed.iter().filter(|(key, _)| key != WAY_KEY && !beside.contains(key)).cloned().collect()
            }
        };
        let changes = match Changes::check(&typed, &fields) {
            Ok(changes) => changes,
            Err(problems) => return Proposal::new(String::new(), problems, Plan::empty()),
        };
        let mut wanted = self.settings.clone();
        let mut problems = self.job.take(&mut wanted, &changes);
        problems.extend(self.job.check(&wanted, seen));
        let planned = match taking_over {
            Some(new) => new.take_over(&self.settings, &wanted, &changes),
            None => way.propose(&self.settings, &wanted, &self.seen, &changes),
        };
        let (own, plan) = match planned {
            Ok(done) if problems.is_empty() => done,
            Ok(_) => return Proposal::new(String::new(), problems, Plan::empty()),
            Err(more) => {
                problems.extend(more);
                return Proposal::new(String::new(), problems, Plan::empty());
            }
        };
        let advanced = self.advanced_changes(&fields, &changes);
        let about = taking_over.unwrap_or(way).about();
        let text = self.file_text(about.id, &wanted, own);
        let proposal = match taking_over {
            Some(new) => {
                let stop = way.stop(&self.settings, &self.seen);
                let moves = stop.iter().any(|s| !s.commands.is_empty()) || Self::runs_something(&plan);
                if !moves && !new.runs_beside() {
                    return Proposal::refused(Problem::general(nothing_handed(about.title)));
                }
                Proposal::handover(way.about(), about, text, stop, plan)
            }
            None => Proposal::from_way(about, text, plan),
        };
        proposal.changing_advanced(advanced)
    }

    fn adopt(&mut self, answer: &mut Ask) {
        let mut first_available = None;
        // An available way that says it cannot do the job here (a kernel
        // without its module): adopted only when no other way can.
        let mut cannot_run = None;
        let mut running = Vec::new();
        for index in 0..self.ways.len() {
            if !self.available(index) {
                continue;
            }
            let Some(way) = self.ways.get_mut(index) else { continue };
            let (_, seen) = way.look(&self.settings, answer);
            if way.in_use(&seen) {
                running.push((index, seen));
            } else if way.runs_here(&seen) {
                first_available.get_or_insert((index, seen));
            } else {
                cannot_run.get_or_insert((index, seen));
            }
        }
        let ids: Vec<&'static str> = running.iter().map(|(index, _)| self.id_of(*index)).collect();
        self.standing = if ids.len() > 1 { Standing::Crowded(ids) } else { Standing::Settled };
        // The way that runs (the first listed, if several do); with none
        // running, the first available way that can do the job here,
        // adopting what it saw (usually its defaults).
        if let Some((index, seen)) = running.into_iter().next().or(first_available).or(cannot_run) {
            self.active = index;
            if let Some(way) = self.ways.get_mut(index) {
                self.settings = way.adopt(&seen);
            }
        }
    }

    fn settings(&self) -> String {
        let way = self.ways.get(self.active);
        let id = way.map(|w| w.about().id).unwrap_or_default();
        self.file_text(id, &self.settings, way.and_then(|w| w.own()))
    }

    fn load(&mut self, text: &str) -> Result<(), String> {
        let id = self.job.about().id;
        let value: Value = serde_json::from_str(text).map_err(|e| format!("{id}.json: {e}."))?;
        let (file, dropped): (SettingsFile<J::Settings>, _) = without_old_keys(value).map_err(|e| format!("{id}.json: {e}."))?;
        for key in dropped {
            // An older wickd wrote a setting this one no longer has: it is
            // left out, and said, never a refusal to start.
            eprintln!("wickd: {id}.json: the setting \"{key}\" is from an older version and is no longer used; it was left out (it goes from the file at the next save).");
        }
        if let Some(problem) = self.job.check_file(&file.settings).first() {
            return Err(format!("{id}.json: {}", problem.says));
        }
        let Some(index) = self.ways.iter().position(|w| w.about().id == file.way) else {
            return Err(format!("{id}.json names the way \"{}\", which this job does not have.", file.way));
        };
        let standing = match &self.standing {
            Standing::Unknown | Standing::Unchecked => Standing::Unchecked,
            Standing::RunsElsewhere(running) if *running == file.way => Standing::Settled,
            _ if index == self.active => self.standing.clone(),
            // A kept handover's settings: the next look checks the machine.
            _ if self.handover_targets().contains(&index) => Standing::Unchecked,
            _ => {
                let active = self.id_of(self.active);
                return Err(format!("{id}.json names the way \"{}\", but \"{active}\" does this job here. {NO_SWITCH}", file.way));
            }
        };
        if let Some(way) = self.ways.get_mut(index) {
            way.load_own(file.way_settings).map_err(|e| {
                format!("{id}.json: {e} Each way keeps settings of its own, so after the way \"{}\" was written into the file by hand its way_settings may belong to another way. {NO_SWITCH}", file.way)
            })?;
        }
        self.active = index;
        self.standing = standing;
        self.settings = file.settings;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_core::{Allow, Change, Command, FieldKind, Step, Tuning};

    /// A small job for testing: one setting, a name, and two ways.
    struct Greeting;

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    struct Words {
        name: String,
    }

    #[derive(Default)]
    struct Heard {
        running: bool,
    }

    impl Job for Greeting {
        type Settings = Words;
        type Seen = Heard;
        fn about(&self) -> About {
            About::planned("greeting", "Greeting", "test", "says hello")
        }
        fn page(&self, settings: &Words, _: &Heard) -> Node<Action> {
            Node::body(format!("hello {}", settings.name))
        }
        fn fields(&self, settings: &Words) -> Vec<Field> {
            let loudness = Field::new("loudness", "Loudness", "l", "", FieldKind::Number { min: 0, max: 10, unit: "".into() }, "0");
            vec![
                Field::new("name", "Name", "n", "", FieldKind::Text { max_len: 8 }, &settings.name),
                Field::new("password", "Password", "p", "", FieldKind::Secret { max_len: 63 }, ""),
                loudness.advanced(),
            ]
        }
        fn take(&self, settings: &mut Words, changes: &Changes) -> Vec<Problem> {
            if let Some(name) = changes.get("name") {
                settings.name = name.to_string();
            }
            Vec::new()
        }
        fn check(&self, settings: &Words, _: &Heard) -> Vec<Problem> {
            if settings.name.is_empty() {
                vec![Problem::about("name", "A greeting needs a name.")]
            } else {
                Vec::new()
            }
        }
        fn metrics(&self, _: &Words, seen: &Heard) -> Vec<Metric> {
            let words = if seen.running { "running" } else { "stopped" };
            vec![Metric::new("greeter", "Greeter", "greeting daemon", Reading::State { words: words.into(), good: Some(seen.running) })]
        }
    }

    /// A way that reads one file and plans one restart. `sneaky` adds a
    /// command it did not declare; `leaky` puts a secret on a command line;
    /// `nosy` asks to read a file it did not declare. Its own setting is the
    /// voice it greets in (`way_settings`), which the job never sees.
    #[derive(Default)]
    struct Polite {
        id: &'static str,
        sneaky: bool,
        leaky: bool,
        nosy: bool,
        /// Also needs a megaphone, which a test board may not have.
        loud: bool,
    }

    const GREETER: Need = Need { thing: Thing::Program("greeter"), why: "says it", install: "apt install greeter" };
    const MEGAPHONE: Need = Need { thing: Thing::Program("megaphone"), why: "says it loudly", install: "apt install megaphone" };

    const GREETER_CHANGES: &[Change] =
        &[Change::high(Allow::Program { program: "systemctl", args: &["restart", "*"] }, "restarts the greeter")];

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    struct Voice {
        voice: String,
    }

    impl Way<Greeting> for Polite {
        type Own = Voice;
        type Facts = String;

        fn about(&self) -> WayAbout {
            WayAbout {
                job: "greeting",
                id: self.id,
                title: self.id,
                trade_off: "test",
                reads: &[Allow::File { path: "/greeting/*" }],
                changes: GREETER_CHANGES,
                needs: if self.loud { &[GREETER, MEGAPHONE] } else { &[GREETER] },
                source: file!(),
            }
        }
        fn looks(&self, _: &Words, _: &Voice, _: &Heard, _: &String) -> Vec<Look> {
            if self.nosy {
                vec![Look::file("/etc/shadow")]
            } else {
                vec![Look::file(&format!("/greeting/{}", self.id))]
            }
        }
        fn see(&self, _: &Words, _: &Voice, answers: &Answers) -> (Heard, String) {
            let said = answers.text(&Look::file(&format!("/greeting/{}", self.id))).unwrap_or_default().to_string();
            (Heard { running: said == "running" }, said)
        }
        fn in_use(&self, seen: &Heard, facts: &String) -> bool {
            seen.running && facts == "running"
        }
        fn adopt(&self, _: &Heard, _: &String) -> (Words, Voice) {
            (Words { name: format!("from {}", self.id) }, Voice { voice: "soft".into() })
        }
        fn fields(&self, own: &Voice) -> Vec<Field> {
            vec![Field::new("voice", "Voice", "v", "", FieldKind::Text { max_len: 8 }, &own.voice)]
        }
        fn take(&self, own: &mut Voice, changes: &Changes) -> Vec<Problem> {
            if let Some(voice) = changes.get("voice") {
                own.voice = voice.to_string();
            }
            Vec::new()
        }
        fn check(&self, _: &Words, _: &Words, own: &Voice, _: &Heard, _: &String) -> Vec<Problem> {
            if own.voice == "shout" {
                vec![Problem::about("voice", "This way cannot shout.")]
            } else {
                Vec::new()
            }
        }
        fn plan(&self, _: &Words, _: &Words, _: &Voice, _: &Heard, _: &String) -> Plan {
            let mut step = Step::new("restart the greeter").run(Command::program("systemctl", &["restart", "greeter"]));
            if self.sneaky {
                step = step.run(Command::program("systemctl", &["stop", "ssh"]));
            }
            if self.leaky {
                step = step.run(Command::program("systemctl", &["restart", "pw-hunter2"]).hiding("hunter2"));
            }
            Plan::new(vec![step])
        }
    }

    fn concept_with(ways: Vec<Polite>) -> Concept {
        let mut building = Concept::new(Greeting);
        for way in ways {
            building = building.way(way);
        }
        let mut concept = building.build();
        concept.probe(&|_| true);
        concept
    }

    fn concept() -> Concept {
        concept_with(vec![Polite { id: "first", ..Polite::default() }, Polite { id: "second", ..Polite::default() }])
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    fn board(running: &'static str) -> impl FnMut(&WayAbout, &Look) -> Answer {
        move |_, look| match look {
            Look::File { path } if path.ends_with(running) => Answer::Text("running".into()),
            _ => Answer::NoSuchFile,
        }
    }

    #[test]
    fn a_ways_own_settings_are_kept_apart_from_the_jobs() {
        let mut c = concept();
        c.adopt(&mut board("second"));
        let text = c.settings();
        let file: Value = serde_json::from_str(&text).unwrap_or_default();
        assert_eq!(file["way_settings"]["voice"], "soft", "the way's own setting is in its own section");
        assert!(file["settings"].get("voice").is_none(), "the job's settings never hold it");
        let proposal = c.propose(&pairs(&[("voice", "low")]));
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert!(proposal.settings().contains("\"voice\": \"low\""));
        assert!(c.propose(&pairs(&[("voice", "shout")])).problems()[0].says.contains("cannot shout"));
        let mut fresh = concept();
        assert!(fresh.load(&text).is_ok());
        assert_eq!(fresh.settings(), text);
    }

    #[test]
    fn a_way_without_own_settings_writes_no_way_section() {
        struct Plain;
        impl Way<Greeting> for Plain {
            type Own = ();
            type Facts = ();
            fn about(&self) -> WayAbout {
                WayAbout {
                    job: "greeting",
                    id: "plain",
                    title: "plain",
                    trade_off: "",
                    reads: &[],
                    changes: &[],
                    needs: &[],
                    source: file!(),
                }
            }
            fn looks(&self, _: &Words, _: &(), _: &Heard, _: &()) -> Vec<Look> {
                Vec::new()
            }
            fn see(&self, _: &Words, _: &(), _: &Answers) -> (Heard, ()) {
                (Heard::default(), ())
            }
            fn check(&self, _: &Words, _: &Words, _: &(), _: &Heard, _: &()) -> Vec<Problem> {
                Vec::new()
            }
            fn plan(&self, _: &Words, _: &Words, _: &(), _: &Heard, _: &()) -> Plan {
                Plan::empty()
            }
        }
        let c = Concept::new(Greeting).way(Plain).build();
        assert!(!c.settings().contains("way_settings"));
    }

    #[test]
    fn changing_an_advanced_setting_makes_the_proposal_high_impact() {
        let low = concept().propose(&pairs(&[("name", "Ada")]));
        assert!(low.is_ready() && low.advanced_changes().is_empty());
        let guarded = concept().propose(&pairs(&[("name", "Ada"), ("loudness", "7")]));
        assert_eq!(guarded.advanced_changes(), ["Loudness"]);
        assert_eq!(guarded.impact(), wick_core::Impact::High);
        let same = concept().propose(&pairs(&[("name", "Ada"), ("loudness", "0")]));
        assert!(same.advanced_changes().is_empty(), "sending the current value changes nothing");
    }

    #[test]
    fn adopting_picks_the_way_that_is_running() {
        let mut c = concept();
        c.adopt(&mut board("second"));
        assert_eq!(c.way().map(|w| w.id), Some("second"));
        assert!(c.settings().contains("from second"));
    }

    #[test]
    fn a_way_whose_needs_are_missing_is_never_active() {
        let mut c = concept();
        c.probe(&|_| false);
        assert_eq!(c.way(), None);
        assert!(c.ways().iter().all(|w| w.missing.len() == 1));
        assert!(!c.propose(&pairs(&[("name", "x")])).is_ready());
    }

    #[test]
    fn an_unknown_setting_is_a_problem() {
        let problems = concept().propose(&pairs(&[("colour", "red")])).problems().to_vec();
        assert!(problems[0].says.contains("no setting called \"colour\""));
    }

    #[test]
    fn typed_values_are_checked_before_the_job_sees_them() {
        let proposal = concept().propose(&pairs(&[("name", "far too long a name")]));
        assert!(proposal.problems()[0].says.contains("at most 8 bytes"));
    }

    #[test]
    fn the_jobs_own_check_runs_for_every_way() {
        let proposal = concept().propose(&pairs(&[("name", "")]));
        assert_eq!(proposal.problems()[0].says, "A greeting needs a name.");
    }

    #[test]
    fn a_plan_with_an_undeclared_command_cannot_be_applied() {
        let proposal = concept_with(vec![Polite { id: "first", sneaky: true, ..Polite::default() }]).propose(&pairs(&[("name", "x")]));
        assert!(!proposal.is_ready());
        assert!(proposal.plan().is_empty());
        assert!(proposal.problems()[0].says.contains("may run `systemctl stop ssh`"));
    }

    #[test]
    fn a_secret_on_a_command_line_is_refused() {
        let proposal = concept_with(vec![Polite { id: "first", leaky: true, ..Polite::default() }]).propose(&pairs(&[("name", "x")]));
        assert!(proposal.problems().iter().any(|p| p.says.contains("secret on a command line")));
        assert!(proposal.problems().iter().all(|p| !p.says.contains("hunter2")));
    }

    #[test]
    fn a_ready_proposal_names_its_way_and_carries_the_new_settings() {
        let proposal = concept().propose(&pairs(&[("name", "Ada")]));
        assert!(proposal.is_ready());
        assert_eq!(proposal.way().map(|w| w.id), Some("first"));
        assert!(proposal.settings().contains("\"name\": \"Ada\""));
        assert!(proposal.settings().contains("\"way\": \"first\""));
    }

    #[test]
    fn switching_between_ways_that_do_not_hand_over_is_refused() {
        let proposal = concept().propose(&pairs(&[("way", "second")]));
        assert!(proposal.problems()[0].says.contains("handover"));
    }

    #[test]
    fn the_form_offers_no_way_choice_and_naming_the_way_in_use_changes_nothing() {
        let c = concept();
        assert!(c.fields().iter().all(|f| f.key != "way"), "switching is not offered, so it is not on the form");
        let proposal = c.propose(&pairs(&[("way", "first"), ("name", "Ada")]));
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
    }

    #[test]
    fn a_file_naming_another_way_is_refused_once_the_way_is_known() {
        let mut c = concept();
        c.adopt(&mut board("second"));
        let other = c.settings().replace("\"second\"", "\"first\"");
        assert!(c.load(&other).is_err_and(|e| e.contains("names the way \"first\", but \"second\" does this job here")));
        assert_eq!(c.way().map(|w| w.id), Some("second"), "nothing changed");
        assert!(c.load(&c.settings()).is_ok(), "the same way loads again");
    }

    #[test]
    fn at_start_a_hand_edited_way_is_checked_against_the_machine_and_nothing_is_planned() {
        let mut c = concept();
        c.adopt(&mut board("second"));
        let edited = c.settings().replace("\"second\"", "\"first\"");
        let mut fresh = concept();
        assert!(fresh.load(&edited).is_ok(), "at start the machine has not been asked yet");
        assert_eq!(fresh.way_note(), None);
        fresh.look(&mut board("second"));
        let note = fresh.way_note().unwrap_or_default();
        assert!(note.contains("names the way \"first\", but \"second\" is the one doing this job"), "{note}");
        let proposal = fresh.propose(&pairs(&[("name", "Ada")]));
        assert!(!proposal.is_ready() && proposal.problems()[0].says.contains("These two ways do not hand over"));
        assert!(fresh.page().labels().join(" ").contains("is the one doing this job"), "the page says it first");
        assert!(fresh.load(&c.settings()).is_ok(), "a file naming the way that runs puts it right");
        assert!(fresh.way_note().is_none() && fresh.propose(&pairs(&[("name", "Ada")])).is_ready());
    }

    #[test]
    fn a_hand_edited_way_whose_own_settings_belong_to_another_way_is_refused_at_load_with_the_reason() {
        let mut c = Concept::new(Greeting).way(Polite { id: "first", ..Polite::default() }).way(Tuned).build();
        c.probe(&|_| true);
        c.adopt(&mut board("first"));
        let edited = c.settings().replace("\"way\": \"first\"", "\"way\": \"tuned\"");
        let mut fresh = Concept::new(Greeting).way(Polite { id: "first", ..Polite::default() }).way(Tuned).build();
        fresh.probe(&|_| true);
        let refused = fresh.load(&edited).err().unwrap_or_default();
        assert!(refused.contains("written into the file by hand") && refused.contains("needs a handover plan"), "{refused}");
    }

    #[test]
    fn a_hand_edited_way_is_used_when_no_other_way_runs() {
        let mut c = concept();
        c.adopt(&mut board("nothing"));
        let edited = c.settings().replace("\"first\"", "\"second\"");
        let mut fresh = concept();
        assert!(fresh.load(&edited).is_ok());
        fresh.look(&mut board("nothing"));
        assert_eq!((fresh.way().map(|w| w.id), fresh.way_note()), (Some("second"), None));
        assert!(fresh.propose(&pairs(&[("name", "Ada")])).is_ready());
    }

    #[test]
    fn two_ways_that_both_say_they_run_are_named_on_the_page_and_the_first_is_used() {
        let mut c = concept();
        c.adopt(&mut |_, _| Answer::Text("running".into()));
        assert_eq!(c.way().map(|w| w.id), Some("first"));
        assert!(c.way_note().is_some_and(|n| n.contains("(first, second)")));
    }

    #[test]
    fn a_named_way_that_cannot_run_here_says_what_it_needs() {
        let mut c =
            concept_with(vec![Polite { id: "first", loud: true, ..Polite::default() }, Polite { id: "second", ..Polite::default() }]);
        c.adopt(&mut board("first"));
        let text = c.settings();
        let mut fresh =
            concept_with(vec![Polite { id: "first", loud: true, ..Polite::default() }, Polite { id: "second", ..Polite::default() }]);
        fresh.probe(&|thing| thing != &Thing::Program("megaphone"));
        assert!(fresh.load(&text).is_ok());
        let says = fresh.propose(&pairs(&[("name", "Ada")])).problems()[0].says.clone();
        assert!(says.contains("\"first\", which cannot run here: it needs the megaphone program"), "{says}");
    }

    /// A way with a number of its own: how loud it greets.
    struct Tuned;

    const VOLUME: wick_core::Parameter = wick_core::Parameter {
        key: "volume",
        label: "Volume",
        help: "How loud the greeting is.",
        unit: "steps",
        default: 3,
        min: 1,
        max: 9,
    };

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct TunedOwn {
        #[serde(default)]
        tuning: Tuning,
    }

    impl Way<Greeting> for Tuned {
        type Own = TunedOwn;
        type Facts = ();
        const PARAMETERS: &'static [wick_core::Parameter] = &[VOLUME];
        fn tuning(own: &mut TunedOwn) -> Option<&mut Tuning> {
            Some(&mut own.tuning)
        }
        fn about(&self) -> WayAbout {
            WayAbout { job: "greeting", id: "tuned", title: "tuned", trade_off: "", reads: &[], changes: &[], needs: &[], source: file!() }
        }
        fn looks(&self, _: &Words, _: &TunedOwn, _: &Heard, _: &()) -> Vec<Look> {
            Vec::new()
        }
        fn see(&self, _: &Words, _: &TunedOwn, _: &Answers) -> (Heard, ()) {
            (Heard::default(), ())
        }
        fn check(&self, _: &Words, _: &Words, _: &TunedOwn, _: &Heard, _: &()) -> Vec<Problem> {
            Vec::new()
        }
        fn plan(&self, _: &Words, _: &Words, _: &TunedOwn, _: &Heard, _: &()) -> Plan {
            Plan::empty()
        }
    }

    #[test]
    fn a_ways_own_parameter_is_drawn_taken_checked_and_rated_like_the_jobs() {
        let mut c = Concept::new(Greeting).way(Tuned).build();
        c.probe(&|_| true);
        assert_eq!(c.way_parameters(), [VOLUME]);
        let field = c.fields().into_iter().find(|f| f.key == "volume");
        assert!(field.is_some_and(|f| f.level == Level::Advanced && f.value == "3" && f.default.as_deref() == Some("3")));
        let louder = c.propose(&pairs(&[("name", "Ada"), ("volume", "7")]));
        assert!(louder.is_ready(), "{:?}", louder.problems());
        assert_eq!(louder.advanced_changes(), ["Volume"], "a way's parameter is advanced, so high impact");
        let file: Value = serde_json::from_str(louder.settings()).unwrap_or_default();
        assert_eq!(file["way_settings"]["tuning"]["volume"], 7, "kept with the way, never in the job's settings");
        assert!(file["settings"].get("tuning").is_none());
        assert!(c.load(louder.settings()).is_ok());
        assert!(c.fields().iter().any(|f| f.key == "volume" && f.value == "7"));
        let too_loud = louder.settings().replace("\"volume\": 7", "\"volume\": 70");
        assert!(c.load(&too_loud).is_err_and(|e| e.contains("Volume must be from 1 to 9 steps")));
        assert!(!c.propose(&pairs(&[("volume", "70")])).is_ready(), "the form refuses it too");
    }

    /// A way that hands over (`Way::HANDOVER`): its work is the file
    /// `/greeting/<id>` saying "running", and it stops by removing it.
    struct Passing {
        id: &'static str,
    }

    const PASSING_CHANGES: &[Change] = &[
        Change::high(Allow::File { path: "/greeting/*" }, "writes the greeting's file"),
        Change::high(Allow::Program { program: "systemctl", args: &["restart", "*"] }, "restarts the greeter"),
    ];

    impl Way<Greeting> for Passing {
        type Own = Voice;
        type Facts = String;
        const HANDOVER: bool = true;

        fn about(&self) -> WayAbout {
            WayAbout {
                job: "greeting",
                id: self.id,
                title: self.id,
                trade_off: "test",
                reads: &[Allow::File { path: "/greeting/*" }],
                changes: PASSING_CHANGES,
                needs: &[GREETER],
                source: file!(),
            }
        }
        fn looks(&self, _: &Words, _: &Voice, _: &Heard, _: &String) -> Vec<Look> {
            vec![Look::file(&format!("/greeting/{}", self.id)), Look::file("/greeting/shared")]
        }
        fn see(&self, _: &Words, _: &Voice, answers: &Answers) -> (Heard, String) {
            let said = answers.text(&Look::file(&format!("/greeting/{}", self.id))).unwrap_or_default().to_string();
            (Heard { running: said == "running" }, said)
        }
        fn in_use(&self, _: &Heard, facts: &String) -> bool {
            facts == "running"
        }
        fn adopt(&self, _: &Heard, _: &String) -> (Words, Voice) {
            (Words { name: format!("from {}", self.id) }, Voice { voice: format!("{} voice", self.id) })
        }
        fn fields(&self, own: &Voice) -> Vec<Field> {
            vec![Field::new("voice", "Voice", "v", "", FieldKind::Text { max_len: 16 }, &own.voice)]
        }
        fn take(&self, own: &mut Voice, changes: &Changes) -> Vec<Problem> {
            if let Some(voice) = changes.get("voice") {
                own.voice = voice.to_string();
            }
            Vec::new()
        }
        fn check(&self, _: &Words, _: &Words, own: &Voice, _: &Heard, _: &String) -> Vec<Problem> {
            if own.voice == "shout" {
                vec![Problem::about("voice", "This way cannot shout.")]
            } else {
                Vec::new()
            }
        }
        fn plan(&self, _: &Words, _: &Words, _: &Voice, _: &Heard, facts: &String) -> Plan {
            if facts == "running" {
                return Plan::empty();
            }
            let file = format!("/greeting/{}", self.id);
            let step = Step::new("greet")
                .run(Command::write_file(&file, "running"))
                .run(Command::program("systemctl", &["restart", "greeter"]))
                .undo(Command::program("systemctl", &["restart", "greeter"]));
            Plan::new(vec![step])
        }
        fn stop(&self, _: &Words, _: &Voice, _: &Heard, facts: &String) -> Vec<Step> {
            if facts != "running" {
                return Vec::new();
            }
            let file = format!("/greeting/{}", self.id);
            vec![Step::new("stop greeting")
                .run(Command::remove_file(&file))
                .run(Command::program("systemctl", &["restart", "greeter"]))
                .undo(Command::program("systemctl", &["restart", "greeter"]))]
        }
    }

    fn passing() -> Concept {
        let mut c = Concept::new(Greeting).way(Passing { id: "a" }).way(Passing { id: "b" }).build();
        c.probe(&|_| true);
        c
    }

    /// The board with way `a` running, adopted and looked at.
    fn handing() -> Concept {
        let mut c = passing();
        c.adopt(&mut board("/a"));
        c.look(&mut board("/a"));
        c
    }

    #[test]
    fn ways_that_both_hand_over_offer_a_way_choice_under_advanced_details() {
        let field = handing().fields().into_iter().find(|f| f.key == "way");
        let field = field.unwrap_or_else(|| panic!("no way choice"));
        assert_eq!((field.label.as_str(), field.value.as_str(), field.level), ("Way", "a", Level::Advanced));
        assert!(matches!(&field.kind, FieldKind::Choice { options } if options.iter().map(|o| o.value.as_str()).eq(["a", "b"])));
        assert!(concept().fields().iter().all(|f| f.key != "way"), "ways that do not hand over offer no choice");
    }

    #[test]
    fn choosing_the_other_way_is_one_high_impact_plan_the_old_ways_stop_then_the_new_ways_start() {
        let proposal = handing().propose(&pairs(&[("way", "b"), ("name", "Ada")]));
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let steps: Vec<(String, Option<&str>)> = proposal.plan().steps.iter().map(|s| (s.says.clone(), s.way().map(|w| w.id))).collect();
        assert_eq!(steps, [("Old way (a): stop greeting".to_string(), Some("a")), ("New way (b): greet".to_string(), None)]);
        let shown: Vec<String> = proposal.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::short)).collect();
        assert_eq!(shown, ["remove /greeting/a", "systemctl restart greeter", "write /greeting/b (1 lines)", "systemctl restart greeter"]);
        assert_eq!((proposal.way().map(|w| w.id), proposal.impact()), (Some("b"), wick_core::Impact::High));
        assert_eq!(proposal.advanced_changes(), ["Way"], "choosing a way is an advanced change, so an agent's waits for the owner");
        let file: Value = serde_json::from_str(proposal.settings()).unwrap_or_default();
        assert_eq!((file["way"].as_str(), file["settings"]["name"].as_str()), (Some("b"), Some("Ada")), "the job's settings carry over");
        assert_eq!(file["way_settings"]["voice"], "b voice", "the new way's own settings are adopted from what it saw");
    }

    #[test]
    fn the_new_ways_own_fields_and_checks_apply_to_a_handover() {
        let c = handing();
        let changed = c.propose(&pairs(&[("way", "b"), ("voice", "low")]));
        assert!(changed.settings().contains("\"voice\": \"low\""), "the owner may set the new way's own settings in the same plan");
        let refused = c.propose(&pairs(&[("way", "b"), ("voice", "shout")]));
        assert!(!refused.is_ready() && refused.problems()[0].says.contains("cannot shout"));
    }

    #[test]
    fn looking_also_looks_through_the_way_the_job_may_be_handed_to_asking_each_question_once() {
        let mut c = handing();
        let mut asked = Vec::new();
        let answers = c.look(&mut |_, look| {
            asked.push(look.shown());
            board("/a")(&Passing { id: "a" }.about(), look)
        });
        asked.sort();
        assert_eq!(asked, ["read /greeting/a", "read /greeting/b", "read /greeting/shared"], "the shared question is asked once");
        assert!(answers.has(&Look::file("/greeting/b")), "the other way's answers are returned too, for a look made outside the lock");
    }

    #[test]
    fn a_kept_handover_loads_and_the_next_look_checks_the_machine() {
        let mut c = handing();
        let proposal = c.propose(&pairs(&[("way", "b")]));
        assert!(c.load(proposal.settings()).is_ok(), "a kept handover's settings name the new way");
        assert_eq!(c.way().map(|w| w.id), Some("b"));
        c.look(&mut board("/b"));
        assert_eq!(c.way_note(), None, "the machine agrees");
        assert!(c.propose(&pairs(&[("name", "Ada")])).is_ready());
    }

    #[test]
    fn when_the_named_way_does_not_run_only_a_handover_to_the_way_that_runs_is_planned() {
        let mut c = handing();
        let named_b = c.settings().replace("\"way\": \"a\"", "\"way\": \"b\"");
        let mut fresh = passing();
        assert!(fresh.load(&named_b).is_ok());
        fresh.look(&mut board("/a"));
        let note = fresh.way_note().unwrap_or_default();
        assert!(note.contains("choose \"a\" under Way"), "{note}");
        assert!(!fresh.propose(&pairs(&[("name", "Ada")])).is_ready());
        let back = fresh.propose(&pairs(&[("way", "a")]));
        assert!(back.is_ready(), "{:?}", back.problems());
        assert_eq!(back.way().map(|w| w.id), Some("a"));
        c.look(&mut board("/a"));
    }

    #[test]
    fn a_handover_that_would_run_nothing_is_refused_unless_the_new_way_already_runs() {
        // `b` already greets on the machine: choosing it runs nothing and
        // only makes the file agree with the machine, so it may go ahead.
        let mut both = passing();
        both.adopt(&mut |_, look: &Look| if look.shown().contains("shared") { Answer::NoSuchFile } else { Answer::Text("running".into()) });
        both.look(&mut |_, look: &Look| if look.shown().contains("shared") { Answer::NoSuchFile } else { Answer::Text("running".into()) });
        assert!(both.propose(&pairs(&[("way", "b")])).is_ready(), "the new way already does the job");
        // A greeter whose plan is empty (nothing to start) and whose old
        // way has nothing to stop: choosing it would only rename the way.
        let mut idle = Concept::new(Greeting).way(Passing { id: "a" }).way(Quiet).build();
        idle.probe(&|_| true);
        idle.adopt(&mut board("/a"));
        idle.look(&mut board("/nothing"));
        let refused = idle.propose(&pairs(&[("way", "quiet")]));
        assert!(!refused.is_ready() && refused.plan().is_empty(), "never a plan that only renames the way");
        assert!(refused.problems()[0].says.contains("would run nothing on the machine"), "{:?}", refused.problems());
    }

    /// A way that hands over and never plans anything.
    struct Quiet;

    impl Way<Greeting> for Quiet {
        type Own = Voice;
        type Facts = ();
        const HANDOVER: bool = true;
        fn about(&self) -> WayAbout {
            WayAbout { job: "greeting", id: "quiet", title: "quiet", trade_off: "", reads: &[], changes: &[], needs: &[], source: file!() }
        }
        fn looks(&self, _: &Words, _: &Voice, _: &Heard, _: &()) -> Vec<Look> {
            Vec::new()
        }
        fn see(&self, _: &Words, _: &Voice, _: &Answers) -> (Heard, ()) {
            (Heard::default(), ())
        }
        fn fields(&self, own: &Voice) -> Vec<Field> {
            vec![Field::new("quiet_voice", "Quiet voice", "q", "Whispered.", FieldKind::Text { max_len: 16 }, &own.voice)]
        }
        fn check(&self, _: &Words, _: &Words, _: &Voice, _: &Heard, _: &()) -> Vec<Problem> {
            Vec::new()
        }
        fn plan(&self, _: &Words, _: &Words, _: &Voice, _: &Heard, _: &()) -> Plan {
            Plan::empty()
        }
    }

    #[test]
    fn the_form_draws_the_fields_of_the_way_beside_under_advanced_details_and_only_a_handover_reads_them() {
        let mut c = Concept::new(Greeting).way(Passing { id: "a" }).way(Quiet).build();
        c.probe(&|_| true);
        c.adopt(&mut board("/a"));
        c.look(&mut board("/a"));
        let beside = c.fields().into_iter().find(|f| f.key == "quiet_voice").unwrap_or_else(|| panic!("no field of the way beside"));
        assert_eq!(beside.level, Level::Advanced);
        assert!(beside.help.starts_with("Only for \"quiet\""), "{}", beside.help);
        let same_way = c.propose(&pairs(&[("name", "Ada"), ("quiet_voice", "hush")]));
        assert!(same_way.is_ready(), "a field of the way beside is ignored without a handover: {:?}", same_way.problems());
        assert!(!same_way.settings().contains("hush"));
    }

    #[test]
    fn a_field_both_ways_have_starts_from_the_new_ways_value_unless_the_owner_changed_it() {
        let c = handing();
        let unchanged = c.propose(&pairs(&[("way", "b"), ("voice", "a voice")]));
        assert!(unchanged.settings().contains("\"voice\": \"b voice\""), "{}", unchanged.settings());
        let changed = c.propose(&pairs(&[("way", "b"), ("voice", "low")]));
        assert!(changed.settings().contains("\"voice\": \"low\""));
    }

    #[test]
    fn a_way_that_could_run_but_is_not_offered_is_named_on_the_page_with_the_reason() {
        let mut c = concept();
        c.adopt(&mut board("first"));
        let page = c.page().labels().join("\n");
        assert!(page.contains("\"second\" is not offered from this page"), "{page}");
    }

    #[test]
    fn a_way_the_job_cannot_be_handed_to_is_refused_with_the_reason() {
        let mut c = Concept::new(Greeting).way(Passing { id: "a" }).way(Polite { id: "first", ..Polite::default() }).build();
        c.probe(&|_| true);
        c.adopt(&mut board("/a"));
        assert!(c.fields().iter().all(|f| f.key != "way"), "Polite takes no part in handovers");
        let says = c.propose(&pairs(&[("way", "first")])).problems()[0].says.clone();
        assert!(says.contains("only ways that both write one are offered"), "{says}");
        let mut missing = passing();
        missing.probe(&|thing| thing != &Thing::Program("greeter"));
        assert!(missing.fields().iter().all(|f| f.key != "way"), "a way that cannot run here is not offered");
    }

    #[test]
    fn on_the_recorded_board_at_most_one_way_of_each_job_says_it_runs() {
        let board = crate::simulated::Simulated::new();
        for mut concept in crate::registry::built() {
            concept.probe(&|thing| crate::machine::Machine::has(&board, thing));
            concept.adopt(&mut |way, look| crate::machine::Machine::look(&board, way, look));
            assert_eq!(concept.way_note(), None, "{}", concept.about().id);
        }
    }

    #[test]
    fn an_undeclared_question_is_never_asked() {
        let mut c = concept_with(vec![Polite { id: "first", nosy: true, ..Polite::default() }]);
        let mut asked = 0;
        let answers = c.look(&mut |_, _| {
            asked += 1;
            Answer::Text("secret".into())
        });
        assert_eq!(asked, 0);
        assert!(matches!(answers.get(&Look::file("/etc/shadow")), Some(Answer::Failed(why)) if why.starts_with("Refused")));
    }

    #[test]
    fn settings_survive_their_file_and_a_bad_way_name_is_refused() {
        let mut c = concept();
        c.adopt(&mut board("second"));
        let text = c.settings();
        let mut fresh = concept();
        assert!(fresh.load(&text).is_ok());
        assert_eq!(fresh.way().map(|w| w.id), Some("second"));
        assert!(fresh.load(&text.replace("\"second\"", "\"third\"")).is_err_and(|e| e.contains("does not have")));
    }
    #[test]
    fn metrics_come_from_the_latest_look_and_are_unknown_before_it() {
        let mut c = concept();
        let before = c.metrics();
        assert_eq!(before.len(), 1, "the job's metric is listed before any look");
        assert_eq!(before[0].reading, Reading::Unknown(NOT_LOOKED_YET.into()), "never the empty look's \"stopped\"");
        c.look(&mut board("first"));
        assert_eq!(c.metrics()[0].reading, Reading::State { words: "running".into(), good: Some(true) });
        let page = c.page();
        assert!(page.anchors().contains(&wick_core::screen::METRICS_ANCHOR), "the page has the metrics card");
        assert!(page.labels().contains(&"Greeter"));
    }

    #[test]
    fn a_job_no_way_can_do_here_measures_nothing_it_could_not_read() {
        let mut c = concept();
        c.probe(&|_| false);
        c.look(&mut board("first"));
        assert_eq!(c.metrics()[0].reading, Reading::Unknown(NO_WAY_TO_MEASURE.into()));
    }

    #[test]
    fn every_ways_parameters_are_listed_way_by_way() {
        let c = concept();
        let listed: Vec<&str> = c.every_way_parameters().iter().map(|(way, _)| way.id).collect();
        assert_eq!(listed, ["first", "second"]);
        assert!(c.every_way_parameters().iter().all(|(_, p)| p.is_empty()), "the test ways have none");
    }
}
