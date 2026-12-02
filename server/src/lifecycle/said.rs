//! What the machine said: one answer per question (P-24, ARCH-17).
//!
//! A look asks the machine questions: run `ip -j addr`, read a file. Many
//! jobs ask the same ones (twenty ask for the addresses, fifteen for the
//! firewall's rules), so an answer is kept here once per question, with
//! when it was read and which jobs asked it, and every job's look that
//! uses it holds the same answer (`Arc`), never a copy. A job's look is
//! then "these questions, as fresh as I need them" ([`Fresh`]): a page
//! takes an answer younger than `look_cache_seconds`, a plan only answers
//! read for it.
//!
//! The rules it keeps:
//!
//! - **Counted, under a cap.** The answers kept are counted in bytes and
//!   held under [`ANSWERS_KEPT_MOST`]: past it, the oldest go first.
//! - **Forgotten after a change.** Apply, keep and undo forget every answer
//!   ([`Said::forget`]); an answer read by a look that began before that is
//!   handed to its look but not kept, because it shows the machine as it
//!   was.
//! - **Let go by the tick** once no look may take it ([`Said::let_go`]).
//! - **Never shown as it is.** An answer may be a whole file or random
//!   bytes read for a new key; a page shows what a job made of it.
//! - **Asked only as a way that declared it.** A kept answer is handed to
//!   a way only when that way may ask the question itself.
//! - **The last survey outlives the kernel's memory** (W-3). The kernel
//!   forgets what a radio heard about 30 s after a survey, so a page would
//!   lose the neighbours at once; when `iw dev <radio> scan dump` comes
//!   back empty, a page gets the last answer that named networks, up to
//!   [`SURVEY_KEPT`] old, with the time it was read. A plan never does: it
//!   reads the machine as it is.
//!
//! Beside the answers, a look run without holding the lifecycle
//! ([`LookOrder`], [`Looked`]) lives here; the lifecycle's `order_look`
//! and `take_look` hand it out and take it back.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use wick_core::state::{At, Cap, Column, Counted, Held, Row, Shown, Table, Touch};
use wick_core::{Answer, Answers, Look, Stage, WayAbout};
use wick_router::machine::Machine;
use wick_router::programs::iw;
use wick_router::Concept;

/// The most bytes of answers kept at once. On the recorded board every
/// job's look together is about 135 KB of different answers; the cap
/// leaves room for a busy firewall's rules and a full scan of the air.
pub const ANSWERS_KEPT_MOST: usize = 2 * 1024 * 1024;

/// How long a page may show the last survey's networks after the kernel
/// forgot them (W-3): long enough to read the channel ranking and choose,
/// short enough that the air it describes is still the air around.
pub const SURVEY_KEPT: Duration = Duration::from_secs(5 * 60);

/// How fresh an answer must be for a look to take it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fresh {
    /// Read less than this long ago (a page: `look_cache_seconds`).
    Within(Duration),
    /// Read for this round only: a plan reads everything it stands on for
    /// itself, once, and the jobs it looks at for that plan share it.
    Round(u64),
}

/// One look's terms: when it asks, how fresh its answers must be, and
/// after which forgetting it began.
#[derive(Clone, Copy, Debug)]
pub struct Asking {
    pub now: Duration,
    pub fresh: Fresh,
    generation: u64,
}

impl Asking {
    /// After which forgetting this look began: a look that began before
    /// the latest one read the machine as it was before a change.
    pub fn generation(&self) -> u64 {
        self.generation
    }
}

/// One kept answer: what was said, when, in which round, and who asked.
struct Heard {
    answer: Arc<Answer>,
    when: Duration,
    round: u64,
    askers: Vec<&'static str>,
}

#[derive(Default)]
struct Kept {
    answers: BTreeMap<Look, Heard>,
    bytes: usize,
    /// How many times everything was forgotten (after each change).
    generation: u64,
    /// The last round given out ([`Said::round`]).
    rounds: u64,
    /// The last survey of each radio that named networks (W-3). A change
    /// does not forget it: it is about the air, which wick does not set.
    last_survey: BTreeMap<Look, Heard>,
}

/// One kept question, for the state view: what was asked, how large its
/// answer is, how old, and which jobs asked it. Never the answer itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub asked: String,
    pub bytes: usize,
    pub age: Duration,
    pub askers: Vec<&'static str>,
}

/// What the machine said, once per question. Shared (`Arc`) by the
/// lifecycle and the looks it hands out, behind its own lock, so a look
/// made without holding the lifecycle still asks each question once.
pub struct Said {
    kept: Mutex<Kept>,
    most_bytes: usize,
    /// How long a page may show a radio's last survey (`survey_kept_minutes`).
    survey_kept: Duration,
}

impl Said {
    pub fn new(most_bytes: usize) -> Said {
        Said { kept: Mutex::new(Kept::default()), most_bytes, survey_kept: SURVEY_KEPT }
    }

    /// The same, showing a radio's last survey for `survey_kept` instead.
    pub fn keeping_surveys(self, survey_kept: Duration) -> Said {
        Said { survey_kept, ..self }
    }

    /// The terms for a look starting now.
    pub fn asking(&self, now: Duration, fresh: Fresh) -> Asking {
        Asking { now, fresh, generation: lock(&self.kept).generation }
    }

    /// A new round, for a look that must read everything for itself.
    pub fn round(&self) -> u64 {
        let mut kept = lock(&self.kept);
        kept.rounds = kept.rounds.wrapping_add(1);
        kept.rounds
    }

    /// How many times everything was forgotten so far.
    pub fn generation(&self) -> u64 {
        lock(&self.kept).generation
    }

    /// The answer to one question for `way`, asked by the job `asker`, and
    /// when it was read: a kept one when it is fresh enough, else the
    /// machine's, kept for the next look. The lock is not held while the
    /// machine answers.
    pub fn ask(&self, machine: &dyn Machine, way: &WayAbout, look: &Look, asker: &'static str, asking: Asking) -> (Arc<Answer>, Duration) {
        if let Err(refused) = wick_core::reach::check_look(way, look) {
            return (Arc::new(Answer::Failed(refused)), asking.now);
        }
        if let Some(found) = self.kept_answer(look, asker, asking) {
            return self.or_last_survey(look, found, asking);
        }
        let answer = Arc::new(machine.look(way, look));
        self.remember(look, &answer, asker, asking);
        self.or_last_survey(look, (answer, asking.now), asking)
    }

    /// For a page, an empty survey is answered by the last one that named
    /// networks, while it is younger than [`SURVEY_KEPT`] (W-3).
    fn or_last_survey(&self, look: &Look, said: (Arc<Answer>, Duration), asking: Asking) -> (Arc<Answer>, Duration) {
        let empty = matches!(said.0.as_ref(), Answer::Text(text) if text.trim().is_empty());
        if !empty || !matches!(asking.fresh, Fresh::Within(_)) || !is_a_survey(look) {
            return said;
        }
        let kept = lock(&self.kept);
        match kept.last_survey.get(look) {
            Some(heard) if asking.now.saturating_sub(heard.when) < self.survey_kept => (Arc::clone(&heard.answer), heard.when),
            _ => said,
        }
    }

    fn kept_answer(&self, look: &Look, asker: &'static str, asking: Asking) -> Option<(Arc<Answer>, Duration)> {
        let mut kept = lock(&self.kept);
        let heard = kept.answers.get_mut(look)?;
        let fresh = match asking.fresh {
            Fresh::Within(age) => asking.now.saturating_sub(heard.when) < age,
            Fresh::Round(round) => heard.round == round,
        };
        if !fresh {
            return None;
        }
        if !heard.askers.contains(&asker) {
            heard.askers.push(asker);
        }
        Some((Arc::clone(&heard.answer), heard.when))
    }

    fn remember(&self, look: &Look, answer: &Arc<Answer>, asker: &'static str, asking: Asking) {
        let mut kept = lock(&self.kept);
        if asking.generation != kept.generation {
            return;
        }
        let round = match asking.fresh {
            Fresh::Round(round) => round,
            Fresh::Within(_) => 0,
        };
        let mut askers = vec![asker];
        if let Some(old) = kept.answers.remove(look) {
            kept.bytes = kept.bytes.saturating_sub(size(&old.answer));
            askers.extend(old.askers.into_iter().filter(|a| *a != asker));
        }
        kept.bytes += size(answer);
        if is_a_survey(look) && matches!(answer.as_ref(), Answer::Text(text) if !text.trim().is_empty()) {
            let heard = Heard { answer: Arc::clone(answer), when: asking.now, round, askers: askers.clone() };
            if let Some(old) = kept.last_survey.insert(look.clone(), heard) {
                kept.bytes = kept.bytes.saturating_sub(size(&old.answer));
            }
            kept.bytes += size(answer);
        }
        kept.answers.insert(look.clone(), Heard { answer: Arc::clone(answer), when: asking.now, round, askers });
        while kept.bytes > self.most_bytes {
            let Some(oldest) = kept.answers.iter().min_by_key(|(_, heard)| heard.when).map(|(look, _)| look.clone()) else { break };
            if let Some(gone) = kept.answers.remove(&oldest) {
                kept.bytes = kept.bytes.saturating_sub(size(&gone.answer));
            }
        }
    }

    /// Forget every answer: the machine changed. A look that began before
    /// keeps nothing it reads afterwards.
    pub fn forget(&self) {
        let mut kept = lock(&self.kept);
        kept.answers.clear();
        kept.bytes = kept.last_survey.values().map(|h| size(&h.answer)).sum();
        kept.generation = kept.generation.wrapping_add(1);
    }

    /// Let go of every answer read `longest` ago or more (a survey after
    /// [`SURVEY_KEPT`]): no look takes it.
    pub fn let_go(&self, now: Duration, longest: Duration) {
        let mut kept = lock(&self.kept);
        let surveys: Vec<Look> =
            kept.last_survey.iter().filter(|(_, h)| now.saturating_sub(h.when) >= self.survey_kept).map(|(l, _)| l.clone()).collect();
        for look in surveys {
            if let Some(gone) = kept.last_survey.remove(&look) {
                kept.bytes = kept.bytes.saturating_sub(size(&gone.answer));
            }
        }
        let old: Vec<Look> = kept.answers.iter().filter(|(_, h)| now.saturating_sub(h.when) >= longest).map(|(l, _)| l.clone()).collect();
        for look in old {
            if let Some(gone) = kept.answers.remove(&look) {
                kept.bytes = kept.bytes.saturating_sub(size(&gone.answer));
            }
        }
    }

    /// The answer kept for one question and when it was read, when it is
    /// fresh enough for `asking` (a page's terms); never asks the machine.
    /// For the state view's list, which counts a machine table's rows from
    /// a kept answer and shows none of its text.
    pub fn kept(&self, look: &Look, asking: Asking) -> Option<(Arc<Answer>, Duration)> {
        let kept = lock(&self.kept);
        let heard = kept.answers.get(look)?;
        let fresh = match asking.fresh {
            Fresh::Within(age) => asking.now.saturating_sub(heard.when) < age,
            Fresh::Round(round) => heard.round == round,
        };
        fresh.then(|| (Arc::clone(&heard.answer), heard.when))
    }

    /// The bytes of answers kept now, for the state view's count of its
    /// table beside [`ANSWERS_KEPT_MOST`].
    pub fn bytes(&self) -> usize {
        lock(&self.kept).bytes
    }

    /// Every kept question with its size, its age and who asked it: what
    /// the state view's machine tables read (P-24), never the answers.
    pub fn questions(&self, now: Duration) -> Vec<Question> {
        let kept = lock(&self.kept);
        kept.answers
            .iter()
            .map(|(look, heard)| Question {
                asked: look.shown(),
                bytes: size(&heard.answer),
                age: now.saturating_sub(heard.when),
                askers: heard.askers.clone(),
            })
            .collect()
    }
}

/// How long a look handed in by [`super::Lifecycle::take_look`] waits for the page
/// that ordered it, whatever `look_cache_seconds` says; after that the tick
/// lets it go (research RQ-H4). The page takes it at once, so this only
/// bounds a look nobody came back for.
pub(super) const HANDED_LOOK_WAIT: Duration = Duration::from_secs(30);

/// A look to run without holding the lifecycle: a copy of one job, with
/// the same settings and the same ways available, the machine, and what
/// the machine said lately ([`Said`]), so the copy asks only what no other
/// look asked recently enough.
pub struct LookOrder {
    pub(super) copy: Concept,
    pub(super) machine: Arc<dyn Machine>,
    pub(super) said: Arc<Said>,
    pub(super) asking: Asking,
}

/// What a look outside the lock made: the copy of the job that looked, with
/// what it saw, and its answers. The copy takes the job's place, so what
/// it read is not read or worked out again under the lock (research
/// RQ-H2, RUN-7).
pub struct Looked {
    pub(super) copy: Concept,
    pub(super) answers: Answers,
    /// When its oldest answer was read.
    pub(super) when: Duration,
    pub(super) generation: u64,
}

impl LookOrder {
    /// Run the look. This may take as long as the job's commands take; no
    /// lock is held but [`Said`]'s own, never while the machine answers.
    pub fn run(mut self) -> Looked {
        let (machine, said, asking) = (self.machine.as_ref(), &self.said, self.asking);
        let job = self.copy.about().id;
        let mut when = asking.now;
        let answers = self.copy.look_shared(&mut |way, look| {
            let (answer, read) = said.ask(machine, way, look, job, asking);
            when = when.min(read);
            answer
        });
        Looked { copy: self.copy, answers, when, generation: asking.generation() }
    }
}

/// Draw a job's picture for a page (A151, K-55): the job's settings and way
/// are taken under the lifecycle, briefly; the picture is drawn after it is
/// let go, and every question it asks is answered from what the machine
/// said lately, as a page's look would be. So the channel map takes the
/// answers the Wi-Fi page's own look just read, and no job reads a file or
/// names the machine to draw. `None`: no job draws this mark, or there is
/// nothing to draw.
pub fn draw_picture(life: &Mutex<super::Lifecycle>, name: &str, now: Duration, machine: &dyn Machine) -> Option<String> {
    let job = wick_router::registry::picture_job(name)?;
    let (settings, way, said, asking) = {
        let life = lock(life);
        let concept = life.concept(job)?;
        let (said, asking) = life.said_for_a_page(now);
        (concept.settings(), concept.way()?, said, asking)
    };
    wick_router::registry::picture(name, &settings, &way, &mut |way, look| said.ask(machine, way, look, job, asking).0)
}

/// Is this question a radio's last survey (`iw dev <radio> scan dump`)?
fn is_a_survey(look: &Look) -> bool {
    match look {
        Look::Command { args, .. } => args.get(1).is_some_and(|radio| *look == iw::survey(radio)),
        _ => false,
    }
}

/// What one answer costs to keep, in bytes of text.
fn size(answer: &Answer) -> usize {
    match answer {
        Answer::Text(text) | Answer::Failed(text) => text.len(),
        Answer::NoSuchFile => 0,
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

// ------------------------------------------------- the state view (ST-4)

/// What the machine said, kept once per question: the first table of
/// wickd's memory in the state view (P-24).
pub static ANSWERS: Table = Table {
    id: "answers",
    plain: "What the machine said",
    expert: "one answer per question (P-24, ARCH-17)",
    row: "one question asked of the machine, and its answer's size",
    columns: &[
        Column { key: "asked", plain: "Question", expert: "look", shown: Shown::Open },
        Column { key: "bytes", plain: "Answer's size", expert: "bytes", shown: Shown::Open },
        Column { key: "age", plain: "Read", expert: "age", shown: Shown::Open },
        Column { key: "askers", plain: "Asked by", expert: "jobs", shown: Shown::Open },
    ],
    held: Held::Memory,
    cap: Cap::Parameter(&crate::config::ANSWERS_KEPT_MOST),
    steps: &[
        Touch { at: At::Stage(Stage::Look), writes: true, function: "Said::remember" },
        Touch { at: At::Tick, writes: true, function: "Said::let_go" },
        Touch { at: At::Request, writes: false, function: "Said::questions" },
    ],
    source: file!(),
};

/// The plans shown and not yet applied (`Lifecycle::plans`).
pub static PLANS: Table = Table {
    id: "plans",
    plain: "Plans waiting",
    expert: "proposals held for Apply",
    row: "one plan shown and not yet applied, turned down or let go",
    columns: &[
        Column { key: "plan", plain: "Plan", expert: "id", shown: Shown::Open },
        Column { key: "job", plain: "Job", expert: "concept", shown: Shown::Open },
        Column { key: "by", plain: "Made by", expert: "actor", shown: Shown::Open },
        Column { key: "waiting", plain: "Waits for the owner", expert: "approval", shown: Shown::Open },
    ],
    held: Held::Memory,
    cap: Cap::Parameter(&crate::config::MOST_PLANS),
    steps: &[
        Touch { at: At::Stage(Stage::Plan), writes: true, function: "Lifecycle::propose" },
        Touch { at: At::Stage(Stage::Apply), writes: true, function: "Lifecycle::apply" },
    ],
    source: "server/src/lifecycle.rs",
};

/// How the newest plans ended (`lifecycle/endings.rs`): what ran or was
/// decided, and what was let go.
pub static ENDINGS: Table = Table {
    id: "endings",
    plain: "How the newest plans ended",
    expert: "plan outcomes (RQ-M5)",
    row: "one plan that left the list, and how",
    columns: &[
        Column { key: "plan", plain: "Plan", expert: "id", shown: Shown::Open },
        Column { key: "job", plain: "Job", expert: "concept", shown: Shown::Open },
        Column { key: "when", plain: "When", expert: "UTC", shown: Shown::Open },
    ],
    held: Held::Memory,
    cap: Cap::Constant("ENDINGS_KEPT, of each kind", super::endings::ENDINGS_KEPT as u64),
    steps: &[Touch { at: At::Stage(Stage::Keep), writes: true, function: "end" }],
    source: "server/src/lifecycle/endings.rs",
};

/// The lifecycle's tables in wickd's memory, counted under the lifecycle's
/// lock and, for the answers, under their own: each with at most `rows`
/// rows copied out (0 for the list, which needs only the counts).
pub fn tables(life: &super::Lifecycle, now: Duration, rows: usize) -> Vec<(Counted, Vec<Row>)> {
    let said = &life.said;
    let questions = if rows == 0 { Vec::new() } else { said.questions(now) };
    let held = lock(&said.kept).answers.len();
    let mut answers = Counted::new(&ANSWERS, held, said.bytes());
    answers.fullest = Some(said.most_bytes);
    answers.cap_in_use = i64::try_from(said.most_bytes / 1024).ok();
    let answer_rows = questions
        .into_iter()
        .take(rows)
        .map(|q| {
            Row::new()
                .cell("asked", q.asked)
                .cell("bytes", q.bytes.to_string())
                .cell("age", seconds(q.age))
                .cell("askers", q.askers.join(", "))
        })
        .collect();
    let plan_bytes = life.plans.len() * std::mem::size_of::<super::Planned>();
    let plans = Counted { cap_in_use: i64::try_from(life.rules.most_plans).ok(), ..Counted::new(&PLANS, life.plans.len(), plan_bytes) };
    let plan_rows = life
        .plans
        .iter()
        .take(rows)
        .map(|p| {
            let by = format!("{:?}", p.by);
            Row::new().cell("plan", p.id.clone()).cell("job", p.job.clone()).cell("by", by).cell("waiting", yes_or_no(p.waiting_for_owner))
        })
        .collect();
    let (ended, dropped) = (life.ended.len(), life.dropped.len());
    let ending_bytes = (ended + dropped) * std::mem::size_of::<super::Ended>();
    let mut endings = Counted::new(&ENDINGS, ended + dropped, ending_bytes);
    endings.fullest = Some(2 * super::endings::ENDINGS_KEPT * std::mem::size_of::<super::Ended>());
    let ending_rows = life
        .ended
        .iter()
        .chain(&life.dropped)
        .take(rows)
        .map(|e| Row::new().cell("plan", e.plan.clone()).cell("job", e.job.clone()).cell("when", e.when.clone()))
        .collect();
    vec![(answers, answer_rows), (plans, plan_rows), (endings, ending_rows)]
}

fn seconds(age: Duration) -> String {
    format!("{} s ago", age.as_secs())
}

fn yes_or_no(yes: bool) -> &'static str {
    if yes {
        "yes"
    } else {
        "no"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use wick_core::{Allow, Command, Thing};

    /// A made-up machine: `/etc/said-N` holds `N` hundred bytes; it counts
    /// how many times it was asked.
    #[derive(Default)]
    struct Files {
        asked: AtomicUsize,
    }

    impl Machine for Files {
        fn name(&self) -> &'static str {
            "simulated"
        }
        fn look(&self, _: &WayAbout, look: &Look) -> Answer {
            self.asked.fetch_add(1, Ordering::SeqCst);
            let hundreds = look.shown().rsplit('-').next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
            Answer::Text("x".repeat(hundreds * 100))
        }
        fn run(&self, _: &WayAbout, _: &Command) -> Result<String, String> {
            Err("this machine only answers".into())
        }
        fn has(&self, _: &Thing) -> bool {
            true
        }
    }

    const READS: &[Allow] = &[Allow::File { path: "/etc/said-*" }];

    fn reader() -> WayAbout {
        WayAbout { reads: READS, ..wick_router::jobs::schedules::systemd_timers::WAY }
    }

    fn file(n: usize) -> Look {
        Look::file(&format!("/etc/said-{n}"))
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn a_question_two_jobs_ask_is_kept_once_and_shared() {
        let (machine, said) = (Files::default(), Said::new(1000));
        let asking = said.asking(secs(1), Fresh::Within(secs(2)));
        let (first, _) = said.ask(&machine, &reader(), &file(1), "one", asking);
        let (second, _) = said.ask(&machine, &reader(), &file(1), "two", asking);
        assert!(Arc::ptr_eq(&first, &second), "the second job gets the same answer, not a copy");
        assert_eq!(machine.asked.load(Ordering::SeqCst), 1, "the machine was asked once");
        assert_eq!(said.bytes(), 100);
        let asked = said.questions(secs(2));
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].askers, vec!["one", "two"]);
        assert_eq!(asked[0].age, secs(1));
    }

    #[test]
    fn an_answer_older_than_the_look_allows_is_asked_again() {
        let (machine, said) = (Files::default(), Said::new(1000));
        let _ = said.ask(&machine, &reader(), &file(1), "one", said.asking(secs(1), Fresh::Within(secs(2))));
        let _ = said.ask(&machine, &reader(), &file(1), "one", said.asking(secs(3), Fresh::Within(secs(2))));
        assert_eq!(machine.asked.load(Ordering::SeqCst), 2);
        said.let_go(secs(5), secs(2));
        assert_eq!(said.bytes(), 0, "the tick lets go of what no look may take");
    }

    #[test]
    fn the_kept_bytes_never_pass_the_cap_and_the_oldest_go_first() {
        let (machine, said) = (Files::default(), Said::new(1000));
        for n in 4..=6 {
            let asking = said.asking(secs(n as u64), Fresh::Within(secs(60)));
            let _ = said.ask(&machine, &reader(), &file(n), "job", asking);
            assert!(said.bytes() <= 1000, "{} bytes kept, over the cap", said.bytes());
        }
        let kept: Vec<String> = said.questions(secs(7)).into_iter().map(|q| q.asked).collect();
        assert_eq!(kept, vec!["read /etc/said-6".to_string()], "the oldest went first");
        let (huge, _) = said.ask(&machine, &reader(), &file(20), "job", said.asking(secs(8), Fresh::Within(secs(60))));
        assert!(matches!(huge.as_ref(), Answer::Text(t) if t.len() == 2000), "an answer over the cap is still answered");
        assert!(said.bytes() <= 1000, "but not kept: {}", said.bytes());
    }

    #[test]
    fn a_plan_takes_only_answers_read_in_its_own_round() {
        let (machine, said) = (Files::default(), Said::new(1000));
        let page = said.asking(secs(1), Fresh::Within(secs(60)));
        let (old, _) = said.ask(&machine, &reader(), &file(1), "page", page);
        let plan = said.asking(secs(1), Fresh::Round(said.round()));
        let (fresh, _) = said.ask(&machine, &reader(), &file(1), "plan", plan);
        assert!(!Arc::ptr_eq(&old, &fresh), "the plan asked the machine again");
        let (again, _) = said.ask(&machine, &reader(), &file(1), "target", plan);
        assert!(Arc::ptr_eq(&fresh, &again), "inside its round the answer is shared");
    }

    #[test]
    fn an_answer_read_before_a_change_is_not_kept() {
        let (machine, said) = (Files::default(), Said::new(1000));
        let before = said.asking(secs(1), Fresh::Within(secs(60)));
        said.forget();
        let _ = said.ask(&machine, &reader(), &file(1), "late", before);
        assert_eq!(said.bytes(), 0, "a look begun before the change keeps nothing");
    }

    /// A radio that heard two networks in its survey, then (as the kernel
    /// forgets them about 30 s later) nothing.
    #[derive(Default)]
    struct Air {
        asked: AtomicUsize,
    }

    const HEARD: &str = "BSS 02:00:00:00:00:01(on wlan0)\n\tSSID: Next door\nBSS 02:00:00:00:00:02(on wlan0)\n\tSSID: Upstairs\n";

    impl Machine for Air {
        fn name(&self) -> &'static str {
            "simulated"
        }
        fn look(&self, _: &WayAbout, _: &Look) -> Answer {
            let first = self.asked.fetch_add(1, Ordering::SeqCst) == 0;
            Answer::Text(if first { HEARD } else { "" }.to_string())
        }
        fn run(&self, _: &WayAbout, _: &Command) -> Result<String, String> {
            Err("this machine only answers".into())
        }
        fn has(&self, _: &Thing) -> bool {
            true
        }
    }

    /// W-3: the neighbours a survey heard stay on the page for
    /// SURVEY_KEPT after the kernel forgot them, with when they were heard;
    /// a plan reads the air as it is, and a change does not lose them.
    #[test]
    fn the_last_survey_stays_on_a_page_after_the_kernel_forgets_it() {
        let (air, said) = (Air::default(), Said::new(1000));
        let way = WayAbout { reads: &[iw::READ_SURVEY], ..reader() };
        let page = |at: u64| said.asking(secs(at), Fresh::Within(secs(2)));
        let survey = iw::survey("wlan0");
        let heard = |answer: &Answer| matches!(answer, Answer::Text(text) if text.contains("Next door"));
        let (first, _) = said.ask(&air, &way, &survey, "wireless-network", page(1));
        assert!(heard(&first));
        said.forget();
        let (later, when) = said.ask(&air, &way, &survey, "wireless-network", page(40));
        assert!(heard(&later), "40 s on, the page still shows the neighbours");
        assert_eq!(when, secs(1), "with when they were heard");
        let plan = said.asking(secs(41), Fresh::Round(said.round()));
        let (now, _) = said.ask(&air, &way, &survey, "wireless-network", plan);
        assert!(!heard(&now), "a plan reads the air as it is");
        said.let_go(secs(1) + SURVEY_KEPT, secs(2));
        let (gone, _) = said.ask(&air, &way, &survey, "wireless-network", page(1 + SURVEY_KEPT.as_secs()));
        assert!(!heard(&gone), "after SURVEY_KEPT the page says what the kernel says");
    }

    #[test]
    fn a_way_gets_a_kept_answer_only_for_a_question_it_declared() {
        let (machine, said) = (Files::default(), Said::new(1000));
        let asking = said.asking(secs(1), Fresh::Within(secs(60)));
        let _ = said.ask(&machine, &reader(), &file(1), "one", asking);
        let stranger = WayAbout { reads: &[], ..reader() };
        let (answer, _) = said.ask(&machine, &stranger, &file(1), "two", asking);
        assert!(matches!(answer.as_ref(), Answer::Failed(why) if why.starts_with("Refused")), "{answer:?}");
    }

    /// A machine that counts what it is asked, and answers as the board.
    struct Counted {
        board: wick_router::simulated::Simulated,
        asked: Arc<AtomicUsize>,
    }

    impl Machine for Counted {
        fn name(&self) -> &'static str {
            "simulated"
        }
        fn look(&self, way: &WayAbout, look: &Look) -> Answer {
            self.asked.fetch_add(1, Ordering::SeqCst);
            self.board.look(way, look)
        }
        fn run(&self, way: &WayAbout, command: &Command) -> Result<String, String> {
            self.board.run(way, command)
        }
        fn has(&self, thing: &Thing) -> bool {
            self.board.has(thing)
        }
    }

    /// K-55: the Wi-Fi page's channel map is drawn from the answers the
    /// page's own look just read, so the machine is not asked again, and
    /// the job reads no file to draw it.
    #[test]
    fn a_pictures_questions_are_answered_from_what_the_pages_look_just_read() {
        use crate::config::{Autonomy, Mode};
        let folder = std::env::temp_dir().join(format!("wickd-said-picture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let asked = Arc::new(AtomicUsize::new(0));
        let machine = || Counted { board: wick_router::simulated::Simulated::new(), asked: Arc::clone(&asked) };
        let rules = super::super::Rules {
            mode: Mode::Apply,
            keep_window: secs(90),
            plan_lifetime: secs(900),
            most_plans: 8,
            look_cache: secs(60),
            agent_autonomy: Autonomy::Low,
            agent_pause: secs(300),
            without_wicks_firewall: true,
            answers_kept_most: ANSWERS_KEPT_MOST,
            survey_kept: SURVEY_KEPT,
        };
        let layouts = wick_router::layout::built_in(&wick_router::registry::all_ids()).unwrap_or_default();
        let pending = wick_router::applier::Pending::in_file(folder.join("state/pending-apply.json"), 4 << 20);
        let journal = wick_router::journal::Journal::in_memory();
        let mut life = super::super::Lifecycle::start(Box::new(machine()), folder.join("settings"), journal, pending, layouts, rules)
            .unwrap_or_else(|why| panic!("{why}"));
        while life.adopt_one() {}
        assert!(life.look("wireless-network", secs(100)).is_some(), "the page looks first");
        let before = asked.load(Ordering::SeqCst);
        let life = Mutex::new(life);
        let map = draw_picture(&life, "wifi-channel-map", secs(101), &machine()).unwrap_or_default();
        assert!(map.contains("Channel map"), "{map}");
        assert_eq!(asked.load(Ordering::SeqCst), before, "the picture asked the machine nothing the page's look had not");
        assert_eq!(draw_picture(&life, "not-a-picture", secs(101), &machine()), None);
        let _ = std::fs::remove_dir_all(folder);
    }
    /// The state view's list: a kept answer is handed back while it is
    /// fresh, and nothing is ever asked of the machine for it.
    #[test]
    fn a_kept_answer_is_handed_back_without_asking() {
        let (machine, said) = (Files::default(), Said::new(1000));
        assert!(said.kept(&file(1), said.asking(secs(1), Fresh::Within(secs(2)))).is_none(), "nothing kept yet");
        let _ = said.ask(&machine, &reader(), &file(1), "one", said.asking(secs(1), Fresh::Within(secs(2))));
        let found = said.kept(&file(1), said.asking(secs(2), Fresh::Within(secs(2))));
        assert!(found.is_some_and(|(answer, when)| when == secs(1) && matches!(answer.as_ref(), Answer::Text(t) if t.len() == 100)));
        assert!(said.kept(&file(1), said.asking(secs(5), Fresh::Within(secs(2)))).is_none(), "too old for a page");
        assert_eq!(machine.asked.load(Ordering::SeqCst), 1, "only the look asked");
    }
}
