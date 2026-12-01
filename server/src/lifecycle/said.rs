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
//!
//! Beside the answers, a look run without holding the lifecycle
//! ([`LookOrder`], [`Looked`]) lives here; the lifecycle's `order_look`
//! and `take_look` hand it out and take it back.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use wick_core::{Answer, Answers, Look, WayAbout};
use wick_router::machine::Machine;
use wick_router::Concept;

/// The most bytes of answers kept at once. On the recorded board every
/// job's look together is about 135 KB of different answers; the cap
/// leaves room for a busy firewall's rules and a full scan of the air.
pub const ANSWERS_KEPT_MOST: usize = 2 * 1024 * 1024;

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
}

impl Said {
    pub fn new(most_bytes: usize) -> Said {
        Said { kept: Mutex::new(Kept::default()), most_bytes }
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
            return found;
        }
        let answer = Arc::new(machine.look(way, look));
        self.remember(look, &answer, asker, asking);
        (answer, asking.now)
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
        kept.bytes = 0;
        kept.generation = kept.generation.wrapping_add(1);
    }

    /// Let go of every answer read `longest` ago or more: no look takes it.
    pub fn let_go(&self, now: Duration, longest: Duration) {
        let mut kept = lock(&self.kept);
        let old: Vec<Look> = kept.answers.iter().filter(|(_, h)| now.saturating_sub(h.when) >= longest).map(|(l, _)| l.clone()).collect();
        for look in old {
            if let Some(gone) = kept.answers.remove(&look) {
                kept.bytes = kept.bytes.saturating_sub(size(&gone.answer));
            }
        }
    }

    /// The bytes of answers kept now, for the state view's count of its
    /// table beside [`ANSWERS_KEPT_MOST`].
    #[cfg_attr(not(test), expect(dead_code, reason = "the state view (ST-4) counts it"))]
    pub fn bytes(&self) -> usize {
        lock(&self.kept).bytes
    }

    /// Every kept question with its size, its age and who asked it: what
    /// the state view's machine tables read (P-24), never the answers.
    #[cfg_attr(not(test), expect(dead_code, reason = "the state view (ST-4) reads it"))]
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

    #[test]
    fn a_way_gets_a_kept_answer_only_for_a_question_it_declared() {
        let (machine, said) = (Files::default(), Said::new(1000));
        let asking = said.asking(secs(1), Fresh::Within(secs(60)));
        let _ = said.ask(&machine, &reader(), &file(1), "one", asking);
        let stranger = WayAbout { reads: &[], ..reader() };
        let (answer, _) = said.ask(&machine, &stranger, &file(1), "two", asking);
        assert!(matches!(answer.as_ref(), Answer::Failed(why) if why.starts_with("Refused")), "{answer:?}");
    }
}
