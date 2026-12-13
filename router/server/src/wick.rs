//! `Wick`: everything a request handler can reach, built once at start
//! (`main.rs`) and shared by every worker. It holds each part of wickd that
//! keeps something between requests, each under its own lock: the
//! lifecycle, the guard, the monitor and its auto check, the schedules
//! runner, the wrong passwords ([`logins`]), the live graphs' readings
//! ([`speeds`]), the web layer's numbers, and the facts fixed at start
//! (the layouts, every job's declaration, the warnings for the owner).
//!
//! Every door (a page, the API, MCP, a tick) names `Wick` from here; `Wick`
//! names only what it holds, never a door, so the server's modules have an
//! order and no circle (ARCH-13, ARCH-9): a part with its own memory keeps
//! it in a type of its own, below `Wick` (in this folder when it has no
//! other home), and its routes and cards above.
//!
//! Locks, in the order they may be taken together: the lifecycle, then
//! the schedules runner; every other lock alone, and never while the
//! machine answers (research RQ-H2; `docs/engineering/ownership.md`).
//!
//! Expert terms: application state (`web::Data<Wick>`), shared ownership
//! with interior mutability (`Mutex`, `Condvar`).

pub mod logins;
pub mod speeds;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use actix_web::body::MessageBody;
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::middleware::Next;
use actix_web::{web, Error, HttpMessage};
use wick_core::metric::Reading;
use wick_core::{Action, Node, Parameter, WickdCard, LOOK_ROUNDS};
use wick_router::journal::{Journal, Kind, NO_PLAN};
use wick_router::layout::Layout;
use wick_router::machine::{Machine, TIME_LIMIT};
use wick_router::monitoring::{self, drops, Inputs, Itself, Monitor, Report};

use crate::auto_check::{own_memory_kb, unix_now, Begin, Turn};
use crate::guard::{Guard, Visitor};
use crate::lifecycle::Lifecycle;
use crate::{auto_check, schedule, steady};

/// This file, for the lifecycle view (`places.rs`).
pub const SOURCE: &str = file!();

/// Everything a request handler can reach.
pub struct Wick {
    pub life: Mutex<Lifecycle>,
    /// Shared with the gate, which reaches it as the app's own data.
    pub guard: Arc<Guard>,
    pub started: Instant,
    pub css: String,
    pub default_layout: String,
    pub tuning: wick_core::Tuning,
    /// The settings folder (`wickd.json` is rewritten here by the owner's
    /// forms).
    pub settings: PathBuf,
    /// The app's files (the browser build of `ui/`), served under `/app/`
    /// from the router's storage (`app_api.rs`).
    pub app_folder: PathBuf,
    /// Where wickd listens, and why the listen rule allowed each address.
    pub listening: Vec<(String, String)>,
    /// The health checks' running tally (the health tick's memory): the
    /// monitor's histories and drops, under their own lock, never the
    /// lifecycle's.
    pub health: Mutex<Monitor>,
    /// The auto check's newest reports, and whether one runs now.
    pub checks: Mutex<auto_check::Reports>,
    /// The schedules runner's memory between ticks.
    pub clock: Mutex<schedule::Runner>,
    /// A handle to the journal, for lines written without holding the
    /// lifecycle.
    pub journal: Journal,
    /// The jobs being looked at right now, outside the lifecycle: one look
    /// per job at a time.
    pub looking: Mutex<BTreeSet<String>>,
    /// Wakes whoever waits for a look of the same job to finish.
    pub look_done: Condvar,
    /// The layouts (built in and the owner's), fixed at start: the pages
    /// read them without waiting for the lifecycle.
    pub layouts: Vec<Layout>,
    /// Every built job's declaration, fixed at start (titles and links for
    /// pages drawn without the lifecycle).
    pub pages: Vec<wick_core::About>,
    /// Wrong passwords, one journal line a minute per address.
    pub wrong_passwords: Mutex<logins::WrongPasswords>,
    /// What was wrong in the settings files at start (a skipped layout
    /// file, a tuning key at the top of wickd.json): every page says so to
    /// the owner, (badge, words), until it is fixed and wickd starts again.
    pub warnings: Vec<(String, String)>,
    /// The live graphs' last readings, kept only while someone watches
    /// (`graphs.rs`, row 96).
    pub graphs: Mutex<speeds::Readings>,
    /// The machine, for reads done without the lifecycle (the live graphs):
    /// the same one the lifecycle holds, taken once at start (RQ-H2).
    pub machine: Arc<dyn Machine>,
    /// The web server's limits on one request and its own answer times
    /// (`steady.rs`, A147).
    pub steady: Arc<steady::Steady>,
    /// The cards the parts of wickd draw on pages that are not their own.
    pub cards: Cards,
}

/// The cards a part of wickd draws on a page that is not its own, listed
/// once at start (`main.rs`'s `cards`), so the pages name no part and a new
/// part adds its card here, not in `pages.rs` (ARCH-9).
pub struct Cards {
    /// The Status page's cards under "Waiting for you": the monitor's, and
    /// how fast wickd answers.
    pub status: fn(&Wick) -> Vec<Node<Action>>,
    /// The card of facts only wickd knows that a part draws for a job whose
    /// declaration asks for it (`About::wickd.card`): the owner's logins
    /// and tokens, the backup files, a new tunnel end. `None` for the
    /// cards the pages draw themselves. (wick, lifecycle, the card, the
    /// job, the owner's session, the journal's newest lines)
    pub own: OwnCard,
}

/// See [`Cards::own`].
pub type OwnCard = fn(&Wick, &mut Lifecycle, WickdCard, &str, &str, &[String]) -> Option<Node<Action>>;

/// One job's turn to look; dropping it ends the turn and wakes the waiters.
struct LookTurn<'a> {
    wick: &'a Wick,
    job: String,
}

impl Drop for LookTurn<'_> {
    fn drop(&mut self) {
        lock(&self.wick.looking).remove(&self.job);
        self.wick.look_done.notify_all();
    }
}

impl Wick {
    /// Time since wickd started: the clock the keep deadline runs on
    /// (monotonic, so a wall-clock jump cannot cut or stretch it).
    pub(crate) fn now(&self) -> Duration {
        self.started.elapsed()
    }

    pub(crate) fn life(&self) -> MutexGuard<'_, Lifecycle> {
        self.life.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn parameter(&self, parameter: &Parameter) -> i64 {
        self.tuning.get(parameter)
    }

    /// A built job's declaration, without the lifecycle.
    pub(crate) fn about(&self, job: &str) -> Option<wick_core::About> {
        self.pages.iter().find(|a| a.id == job).copied()
    }

    /// A wrong password from `source`: journaled once a minute per
    /// address, the rest of the minute counted (`logins::WrongPasswords`).
    pub(crate) fn wrong_password(&self, source: std::net::IpAddr, asked: &str) {
        let line = lock(&self.wrong_passwords).wrong(source, asked, self.now());
        if let Some(line) = line {
            self.note(&line);
        }
    }

    /// Write the summary of every wrong-password minute that is over.
    pub(crate) fn wrong_password_minutes_over(&self) {
        let lines = lock(&self.wrong_passwords).due(self.now());
        for line in lines {
            self.note(&line);
        }
    }

    /// Write one journal line without holding the lifecycle, so a refusal
    /// or a login line never waits for a change being applied. Blocking (a
    /// file is written): from a request's own async code use [`note_off`].
    pub(crate) fn note(&self, what: &str) {
        let _ = self.journal.note(NO_PLAN, what);
    }

    /// Look at a job without holding the lifecycle (docs/judging WB2-07):
    /// take a copy of the job under the lock, look with the copy while
    /// nothing is held, and hand the answers back under the lock. The page
    /// or tool that asks next uses them. Blocking: call it off the web
    /// server's thread. When another look of the same job is running, wait
    /// for it and use its answers instead of starting a second one.
    pub(crate) fn look_first(&self, job: &str) {
        let Some(_turn) = self.turn_to_look(job) else { return };
        let order = self.life().order_look(job, self.now());
        if let Some(order) = order {
            let looked = order.run();
            self.life().take_look(looked, self.now());
        }
    }

    /// This job's turn to look, or `None` after waiting for another look of
    /// the same job (at most as long as that look may take).
    fn turn_to_look(&self, job: &str) -> Option<LookTurn<'_>> {
        let longest = Duration::from_secs(self.parameter(&TIME_LIMIT).unsigned_abs()).saturating_mul(LOOK_ROUNDS as u32 + 1);
        let started = Instant::now();
        let mut looking = lock(&self.looking);
        if !looking.contains(job) {
            looking.insert(job.to_string());
            return Some(LookTurn { wick: self, job: job.to_string() });
        }
        while looking.contains(job) && started.elapsed() < longest {
            looking =
                self.look_done.wait_timeout(looking, longest.saturating_sub(started.elapsed())).map_or_else(|p| p.into_inner().0, |r| r.0);
        }
        None
    }

    /// Run the auto check inside wickd: kept in memory and written to the journal. `None`
    /// when another run is going on (one at a time); within
    /// `auto_check_spacing_seconds` of the last run's end, that run's report,
    /// with nothing run and nothing written. The rule is here, so every way a
    /// check is started (the button, an agent's `check`, the monitor) meets
    /// it. Blocking: call it off the web server's thread.
    pub(crate) fn run_auto_check(&self, why: &str) -> Option<Report> {
        self.run_check_with(why, monitoring::report)
    }

    /// [`Wick::run_auto_check`] with the check itself handed in (`make`), so a test
    /// can make it fail.
    fn run_check_with(&self, why: &str, make: impl FnOnce(&Inputs, &str) -> Report) -> Option<Report> {
        let spacing = Duration::from_secs(self.parameter(&crate::config::AUTO_CHECK_SPACING).unsigned_abs());
        match self.checks.lock().unwrap_or_else(|p| p.into_inner()).begin(spacing) {
            Begin::Run => {}
            Begin::Running => return None,
            Begin::Recent(report) => return Some(report),
        }
        let mut turn = Turn::taken(&self.checks);
        let machine = self.life().machine();
        let numbers = |job: &str| {
            self.look_first(job);
            self.life().concept(job).map(|c| c.metrics()).unwrap_or_default()
        };
        let usual: Vec<(&str, &str, Reading)> = {
            let monitor = self.health.lock().unwrap_or_else(|p| p.into_inner());
            drops::WATCHED.iter().filter_map(|w| monitor.usual(w.job, w.metric).map(|r| (w.job, w.metric, r))).collect()
        };
        let usual = |job: &str, id: &str| usual.iter().find(|(j, i, _)| *j == job && *i == id).map(|(_, _, r)| r.clone());
        let itself = Itself::Inside { rss_kb: own_memory_kb(), up: self.now() };
        let inputs = Inputs { machine: machine.as_ref(), numbers: &numbers, usual: &usual, itself, unix: unix_now() };
        let report = make(&inputs, why);
        // Talk: when the journal is full a report is counted, not written.
        let _ = self.journal.note_as(Kind::Talk, NO_PLAN, &report.journal_line());
        turn.report = Some(report.clone());
        Some(report)
    }
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Write one journal line from a request's own async code: on a blocking
/// thread, so a slow disk or a busy journal never stops the worker that
/// answers every other request (research RQ-M4). The line is written before
/// this returns, so what the journal says follows the order of the answers.
pub(crate) async fn note_off(wick: &web::Data<Wick>, what: String) {
    let shared = wick.clone();
    let _ = web::block(move || shared.note(&what)).await;
}

/// A wrong password, journaled ([`Wick::wrong_password`]) on a blocking
/// thread, as [`note_off`].
pub(crate) async fn wrong_password_off(wick: &web::Data<Wick>, source: std::net::IpAddr, asked: &'static str) {
    let shared = wick.clone();
    let _ = web::block(move || shared.wrong_password(source, asked)).await;
}

/// Before a job's page (`GET` or `POST /c/<job>`), look at the job without
/// holding the lifecycle ([`Wick::look_first`]), so the page's own handler
/// finds a fresh look and runs no command while it holds the lifecycle.
/// Runs after the guard, so only a logged-in owner's request looks.
pub(crate) async fn look_before_job_pages(
    req: ServiceRequest,
    next: Next<impl MessageBody>,
) -> Result<ServiceResponse<impl MessageBody>, Error> {
    let job = req.path().strip_prefix("/c/").filter(|id| !id.is_empty() && !id.contains('/')).map(str::to_string);
    let owner = req.extensions().get::<Visitor>().is_some_and(|v| matches!(v, Visitor::Owner { .. }));
    if let (Some(job), true, Some(wick)) = (job, owner, req.app_data::<web::Data<Wick>>().cloned()) {
        let _ = web::block(move || wick.look_first(&job)).await;
    }
    next.call(req).await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// K-38: a bug inside one auto check (a panic) gives the turn back, so
    /// the next check still runs; before, every later check answered
    /// "running" until wickd restarted.
    #[test]
    fn after_one_auto_check_panics_the_next_one_still_runs() {
        let (wick, folder) = crate::handler_tests::wick("auto-check-panic");
        let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            wick.run_check_with("a bug", |_, _| panic!("a test bug inside the auto check"))
        }));
        assert!(crashed.is_err(), "the first check panicked");
        assert!(!wick.checks.lock().unwrap_or_else(|p| p.into_inner()).is_running(), "its turn was given back");
        let report = Report { at: "x".into(), why: "again".into(), findings: Vec::new(), took: Duration::ZERO };
        let again = wick.run_check_with("again", |_, _| report.clone());
        assert!(again.is_some_and(|r| r.why == "again"), "the next check ran");
        let _ = std::fs::remove_dir_all(folder);
    }
}
