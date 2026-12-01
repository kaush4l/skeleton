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
//! - a change to an advanced setting (a parameter or a safety switch) makes
//!   the proposal high impact, so an agent cannot loosen its own limits;
//! - settings are stored as JSON:
//!   `{"way": "<way id>", "settings": {...}, "way_settings": {...}}`. The
//!   job reads only `settings`; `way_settings` belongs to the active way
//!   alone (and is left out when the way has none).
//!
//! It lives here rather than in `wick-core` because it reads and writes
//! JSON, and core depends on serde alone.

use std::marker::PhantomData;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wick_core::{
    About, Action, Answer, Answers, Changes, Choice, Field, FieldKind, Job, Level, Look, Need, Node, Plan, Problem, Proposal, Thing, Way,
    WayAbout, WayStatus, LOOK_ROUNDS,
};

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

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
        let kept = Kept { way, own: W::Own::default(), facts: W::Facts::default(), job: PhantomData };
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
        let holding =
            Holding { job, ways: Vec::new(), missing: Vec::new(), active: 0, settings: J::Settings::default(), seen: J::Seen::default() };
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
        self.ways().into_iter().find(|w| w.active && w.missing.is_empty()).map(|w| w.about)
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
    /// core never does. With no way available, nothing is asked.
    pub fn look(&mut self, answer: &mut dyn FnMut(&WayAbout, &Look) -> Answer) -> Answers {
        self.held.look(answer)
    }

    /// The facts part of the page.
    pub fn page(&self) -> Node<Action> {
        self.held.page()
    }

    /// The form: which way (when there is more than one), the job's fields,
    /// then the active way's own fields, if it has any.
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
        self.held.adopt(answer);
    }

    /// The settings file's text (JSON). May hold secrets: only for the file.
    pub fn settings(&self) -> String {
        self.held.settings()
    }

    /// Take settings from the text of their file.
    pub fn load(&mut self, text: &str) -> Result<(), String> {
        self.held.load(text)
    }
}

/// The private face of a job with its ways. See [`Concept`].
trait Held: Send + Sync {
    fn about(&self) -> About;
    fn ways(&self) -> Vec<WayStatus>;
    fn probe(&mut self, has: &dyn Fn(&Thing) -> bool);
    fn look(&mut self, answer: &mut dyn FnMut(&WayAbout, &Look) -> Answer) -> Answers;
    fn page(&self) -> Node<Action>;
    fn fields(&self) -> Vec<Field>;
    fn propose(&self, typed: &[(String, String)]) -> Proposal;
    fn adopt(&mut self, answer: &mut dyn FnMut(&WayAbout, &Look) -> Answer);
    fn settings(&self) -> String;
    fn load(&mut self, text: &str) -> Result<(), String>;
}

/// The private face of one way, with its own settings and facts, for one
/// job. The job only ever sees its own types through it.
trait HeldWay<J: Job>: Send + Sync {
    fn about(&self) -> WayAbout;
    /// Look in rounds; keep this way's facts, return the job's.
    fn look(&mut self, settings: &J::Settings, answer: &mut dyn FnMut(&WayAbout, &Look) -> Answer) -> (Answers, J::Seen);
    fn in_use(&self, seen: &J::Seen) -> bool;
    /// Adopt what runs: keep this way's own settings, return the job's.
    fn adopt(&mut self, seen: &J::Seen) -> J::Settings;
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
}

/// One way, with what only it knows.
struct Kept<J: Job, W: Way<J>> {
    way: W,
    own: W::Own,
    facts: W::Facts,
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

impl<J: Job, W: Way<J>> HeldWay<J> for Kept<J, W> {
    fn about(&self) -> WayAbout {
        self.way.about()
    }

    fn look(&mut self, settings: &J::Settings, answer: &mut dyn FnMut(&WayAbout, &Look) -> Answer) -> (Answers, J::Seen) {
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
                    Err(refused) => Answer::Failed(refused),
                };
                answers.insert(question, reply);
            }
            (seen, facts) = self.way.see(settings, &self.own, &answers);
        }
        self.facts = facts;
        (answers, seen)
    }

    fn in_use(&self, seen: &J::Seen) -> bool {
        self.way.in_use(seen, &self.facts)
    }

    fn adopt(&mut self, seen: &J::Seen) -> J::Settings {
        let (settings, own) = self.way.adopt(seen, &self.facts);
        self.own = own;
        settings
    }

    fn fields(&self) -> Vec<Field> {
        self.way.fields(&self.own)
    }

    fn propose(
        &self,
        old: &J::Settings,
        new: &J::Settings,
        seen: &J::Seen,
        changes: &Changes,
    ) -> Result<(Option<Value>, Plan), Vec<Problem>> {
        let mut own = self.own.clone();
        let mut problems = self.way.take(&mut own, changes);
        problems.extend(self.way.check(old, new, &own, seen, &self.facts));
        if !problems.is_empty() {
            return Err(problems);
        }
        Ok((own_value(&own), self.way.plan(old, new, &own, seen, &self.facts)))
    }

    fn own(&self) -> Option<Value> {
        own_value(&self.own)
    }

    fn load_own(&mut self, value: Option<Value>) -> Result<(), String> {
        self.own = match value {
            None => W::Own::default(),
            Some(value) => serde_json::from_value(value).map_err(|e| format!("way_settings: {e}."))?,
        };
        Ok(())
    }
}

struct Holding<J: Job> {
    job: J,
    ways: Vec<Box<dyn HeldWay<J>>>,
    /// Per way: the needs not installed here.
    missing: Vec<Vec<Need>>,
    /// Index of the active way.
    active: usize,
    settings: J::Settings,
    seen: J::Seen,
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

/// The form key for choosing a way.
const WAY_KEY: &str = "way";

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

    fn file_text(&self, way: &str, settings: &J::Settings, way_settings: Option<Value>) -> String {
        let file = SettingsFile { way: way.to_string(), settings: settings.clone(), way_settings };
        serde_json::to_string_pretty(&file).unwrap_or_default()
    }

    /// The labels of advanced fields whose value these changes alter.
    fn advanced_changes(&self, fields: &[Field], changes: &Changes) -> Vec<String> {
        let altered = |f: &&Field| f.level == Level::Advanced && changes.get(&f.key).is_some_and(|new| new != f.value);
        fields.iter().filter(altered).map(|f| f.label.clone()).collect()
    }
}

impl<J: Job> Held for Holding<J> {
    fn about(&self) -> About {
        self.job.about()
    }

    fn ways(&self) -> Vec<WayStatus> {
        let ways = self.ways.iter().enumerate();
        ways.map(|(i, w)| WayStatus {
            about: w.about(),
            missing: self.missing.get(i).cloned().unwrap_or_default(),
            active: i == self.active,
        })
        .collect()
    }

    fn probe(&mut self, has: &dyn Fn(&Thing) -> bool) {
        self.missing = self.ways.iter().map(|w| w.about().needs.iter().filter(|n| !has(&n.thing)).copied().collect()).collect();
        if !self.available(self.active) {
            self.active = (0..self.ways.len()).find(|&i| self.available(i)).unwrap_or(self.active);
        }
    }

    fn look(&mut self, answer: &mut dyn FnMut(&WayAbout, &Look) -> Answer) -> Answers {
        if !self.available(self.active) {
            return Answers::new();
        }
        let Some(way) = self.ways.get_mut(self.active) else { return Answers::new() };
        let (answers, seen) = way.look(&self.settings, answer);
        self.seen = seen;
        answers
    }

    fn page(&self) -> Node<Action> {
        self.job.page(&self.settings, &self.seen)
    }

    fn fields(&self) -> Vec<Field> {
        let mut fields = Vec::new();
        if self.ways.len() > 1 {
            let options = self.ways.iter().enumerate().map(|(i, w)| {
                let about = w.about();
                let note = if self.available(i) { "" } else { " (not installed here)" };
                Choice::new(about.id, &format!("{}{note}", about.title))
            });
            let current = self.ways.get(self.active).map(|w| w.about().id).unwrap_or_default();
            fields.push(Field::new(
                WAY_KEY,
                "Way",
                "implementation",
                "Which program does this job. Each way's trade-off is listed on this page, above the form. Switching is not written yet: today the way is the one wickd found running when it first started.",
                FieldKind::Choice { options: options.collect() },
                current,
            ));
        }
        fields.extend(self.job.fields(&self.settings));
        if let Some(way) = self.active_way() {
            fields.extend(way.fields());
        }
        fields
    }

    fn propose(&self, typed: &[(String, String)]) -> Proposal {
        let Some(way) = self.active_way() else {
            return Proposal::refused(Problem::general("No way of doing this job can run here; this page lists what each way needs."));
        };
        let about = way.about();
        let fields = self.fields();
        let changes = match Changes::check(typed, &fields) {
            Ok(changes) => changes,
            Err(problems) => return Proposal::new(String::new(), problems, Plan::empty()),
        };
        if changes.get(WAY_KEY).is_some_and(|chosen| chosen != about.id) {
            let says = "Switching to another way needs a handover plan (stop one program, start the other), which is not written yet. Today the way is the one wickd found running when it first started.";
            return Proposal::refused(Problem::about(WAY_KEY, says));
        }
        let mut wanted = self.settings.clone();
        let mut problems = self.job.take(&mut wanted, &changes);
        problems.extend(self.job.check(&wanted, &self.seen));
        let (own, plan) = match way.propose(&self.settings, &wanted, &self.seen, &changes) {
            Ok(done) if problems.is_empty() => done,
            Ok(_) => return Proposal::new(String::new(), problems, Plan::empty()),
            Err(more) => {
                problems.extend(more);
                return Proposal::new(String::new(), problems, Plan::empty());
            }
        };
        let advanced = self.advanced_changes(&fields, &changes);
        Proposal::from_way(about, self.file_text(about.id, &wanted, own), plan).changing_advanced(advanced)
    }

    fn adopt(&mut self, answer: &mut dyn FnMut(&WayAbout, &Look) -> Answer) {
        let mut first_available = None;
        for index in 0..self.ways.len() {
            if !self.available(index) {
                continue;
            }
            let Some(way) = self.ways.get_mut(index) else { continue };
            let (_, seen) = way.look(&self.settings, answer);
            if way.in_use(&seen) {
                self.active = index;
                self.settings = way.adopt(&seen);
                return;
            }
            first_available.get_or_insert((index, seen));
        }
        // Nothing runs yet: the first available way, adopting what it saw
        // (usually its defaults).
        if let Some((index, seen)) = first_available {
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
        let file: SettingsFile<J::Settings> = serde_json::from_str(text).map_err(|e| format!("{id}.json: {e}."))?;
        if let Some(problem) = self.job.check_file(&file.settings).first() {
            return Err(format!("{id}.json: {}", problem.says));
        }
        let Some(index) = self.ways.iter().position(|w| w.about().id == file.way) else {
            return Err(format!("{id}.json names the way \"{}\", which this job does not have.", file.way));
        };
        if let Some(way) = self.ways.get_mut(index) {
            way.load_own(file.way_settings).map_err(|e| format!("{id}.json: {e}"))?;
        }
        self.active = index;
        self.settings = file.settings;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_core::{Allow, Change, Command, Step};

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
    }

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
                needs: &[Need { thing: Thing::Program("greeter"), why: "says it", install: "apt install greeter" }],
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
    fn switching_ways_is_refused_until_handover_plans_exist() {
        let proposal = concept().propose(&pairs(&[("way", "second")]));
        assert!(proposal.problems()[0].says.contains("handover"));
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
}
