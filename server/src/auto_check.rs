//! The auto check inside wickd: who starts it, where its reports are kept,
//! and its journal line (architecture A148). The fixed list itself, the
//! same for every caller, is `wick_router::monitoring` ([`monitoring::run`]).
//!
//! Who starts it:
//!
//! - the built-in monitor, when it sees a drop start (an outage, a
//!   slowdown, a speed drop), at most once per "Auto check at most once
//!   per" (`health.rs`);
//! - the owner, with the button on the Status page (`POST
//!   /admin/auto-check`, `monitor.rs`);
//! - an agent, with the MCP tool `check` (read scope, `mcp.rs`);
//! - `wickd check` on the command line (`main.rs`), for a script or a
//!   timer: it prints and exits 0, 1 or 2, and writes no journal line (the
//!   running wickd stays the journal's one writer).
//!
//! However it is started, a check asked for within
//! `auto_check_spacing_seconds` of the last one's end answers with that
//! one's report: nothing runs and no line is written (black-box BB-3,
//! security SEC-8).
//!
//! It changes nothing: every question is a look. Inside wickd, one run at a
//! time; the newest [`REPORTS_KEPT`] reports stay in memory for the Status
//! page, and each one's summary goes to the journal as talk (counted, not
//! written, when the journal is full). No lock is held while the machine
//! answers: the machine is taken from the lifecycle, each job's numbers
//! come from a look made outside it ([`crate::Wick::look_first`]), and the
//! monitor's usual values are copied out of its own lock first.
//!
//! Expert terms: runbook, read-only diagnostics, bounded report ring.

use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use wick_core::metric::Reading;
use wick_router::journal::{Kind, NO_PLAN};
use wick_router::monitoring::{self, drops, Inputs, Itself, Report};

use crate::Wick;

/// How many reports wickd keeps in memory for the Status page (the journal
/// keeps every one's summary).
pub const REPORTS_KEPT: usize = 5;

/// The newest reports, oldest first, whether one is running now, and when
/// the last one finished.
#[derive(Debug, Default)]
pub struct Reports {
    kept: VecDeque<Report>,
    running: bool,
    finished: Option<Instant>,
}

/// What asking for a check leads to.
#[derive(Debug)]
pub enum Begin {
    /// Run it now (it is marked as running).
    Run,
    /// One is running already.
    Running,
    /// The last one finished within the spacing: its report answers.
    Recent(Report),
}

impl Reports {
    /// Ask for a check: one at a time, and none within `spacing` of the
    /// last one's end (black-box BB-3, security SEC-8): that one's report
    /// answers instead.
    pub fn begin(&mut self, spacing: Duration) -> Begin {
        if self.running {
            return Begin::Running;
        }
        if let (Some(finished), Some(last)) = (self.finished, self.kept.back()) {
            if finished.elapsed() < spacing {
                return Begin::Recent(last.clone());
            }
        }
        self.running = true;
        Begin::Run
    }

    /// Keep a finished report (the oldest is forgotten beyond [`REPORTS_KEPT`]).
    pub fn finish(&mut self, report: Option<Report>) {
        self.running = false;
        self.finished = Some(Instant::now());
        if let Some(report) = report {
            if self.kept.len() >= REPORTS_KEPT {
                self.kept.pop_front();
            }
            self.kept.push_back(report);
        }
    }

    /// The reports kept, newest first.
    pub fn newest_first(&self) -> impl Iterator<Item = &Report> {
        self.kept.iter().rev()
    }

    pub fn is_running(&self) -> bool {
        self.running
    }
}

/// Seconds since 1970, now.
pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// wickd's own resident memory in kB, from `/proc/self/status` (Linux).
/// This reads wickd's own process, not the machine: no declaration needed.
pub fn own_memory_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with("VmRSS:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

/// Run inside wickd: kept in memory and written to the journal. `None`
/// when another run is going on (one at a time); within
/// `auto_check_spacing_seconds` of the last run's end, that run's report,
/// with nothing run and nothing written. The rule is here, so every way a
/// check is started (the button, an agent's `check`, the monitor) meets
/// it. Blocking: call it off the web server's thread.
pub fn run_in_server(wick: &Wick, why: &str) -> Option<Report> {
    run_with(wick, why, |inputs, why| monitoring::report(inputs, why))
}

/// One turn at the auto check: given back when dropped, also when a bug in
/// the check unwinds through it (K-38), so one panic cannot leave the check
/// marked as running for good.
struct Turn<'a> {
    reports: &'a std::sync::Mutex<Reports>,
    report: Option<Report>,
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.reports.lock().unwrap_or_else(|p| p.into_inner()).finish(self.report.take());
    }
}

/// [`run_in_server`] with the check itself handed in (`make`), so a test
/// can make it fail.
fn run_with(wick: &Wick, why: &str, make: impl FnOnce(&Inputs, &str) -> Report) -> Option<Report> {
    let spacing = Duration::from_secs(wick.parameter(&crate::config::AUTO_CHECK_SPACING).unsigned_abs());
    match wick.checks.lock().unwrap_or_else(|p| p.into_inner()).begin(spacing) {
        Begin::Run => {}
        Begin::Running => return None,
        Begin::Recent(report) => return Some(report),
    }
    let mut turn = Turn { reports: &wick.checks, report: None };
    let machine = wick.life().machine();
    let numbers = |job: &str| {
        wick.look_first(job);
        wick.life().concept(job).map(|c| c.metrics()).unwrap_or_default()
    };
    let usual: Vec<(&str, &str, Reading)> = {
        let monitor = wick.health.lock().unwrap_or_else(|p| p.into_inner());
        drops::WATCHED.iter().filter_map(|w| monitor.usual(w.job, w.metric).map(|r| (w.job, w.metric, r))).collect()
    };
    let usual = |job: &str, id: &str| usual.iter().find(|(j, i, _)| *j == job && *i == id).map(|(_, _, r)| r.clone());
    let itself = Itself::Inside { rss_kb: own_memory_kb(), up: wick.now() };
    let inputs = Inputs { machine: machine.as_ref(), numbers: &numbers, usual: &usual, itself, unix: unix_now() };
    let report = make(&inputs, why);
    // Talk: when the journal is full a report is counted, not written.
    let _ = wick.journal.note_as(Kind::Talk, NO_PLAN, &report.journal_line());
    turn.report = Some(report.clone());
    Some(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Black-box BB-3 and security SEC-8: 200 presses of "Check now" ran
    /// 186 full checks in a second, and a read token could run 60 a minute.
    #[test]
    fn a_check_asked_for_within_the_spacing_answers_with_the_last_report() {
        let report = Report { at: "x".into(), why: "test".into(), findings: Vec::new(), took: std::time::Duration::ZERO };
        let spacing = Duration::from_secs(60);
        let mut reports = Reports::default();
        let mut runs = 0;
        for press in 0..200 {
            match reports.begin(spacing) {
                Begin::Run => {
                    runs += 1;
                    reports.finish(Some(report.clone()));
                }
                Begin::Recent(kept) => assert_eq!(kept.at, "x", "press {press} gets the kept report"),
                Begin::Running => panic!("nothing runs between presses here"),
            }
        }
        assert_eq!(runs, 1, "one check for 200 presses");
        assert!(matches!(reports.begin(Duration::ZERO), Begin::Run), "past the spacing a check runs again");
        assert!(matches!(reports.begin(Duration::ZERO), Begin::Running), "and only one at a time");
    }

    /// K-38: a bug inside one auto check (a panic) gives the turn back, so
    /// the next check still runs; before, every later check answered
    /// "running" until wickd restarted.
    #[test]
    fn after_one_auto_check_panics_the_next_one_still_runs() {
        let (wick, folder) = crate::handler_tests::wick("auto-check-panic");
        let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_with(&wick, "a bug", |_, _| panic!("a test bug inside the auto check"))
        }));
        assert!(crashed.is_err(), "the first check panicked");
        assert!(!wick.checks.lock().unwrap_or_else(|p| p.into_inner()).is_running(), "its turn was given back");
        let report = Report { at: "x".into(), why: "again".into(), findings: Vec::new(), took: Duration::ZERO };
        let again = run_with(&wick, "again", |_, _| report.clone());
        assert!(again.is_some_and(|r| r.why == "again"), "the next check ran");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn one_run_at_a_time_and_only_the_newest_reports_are_kept() {
        let report = Report { at: "x".into(), why: "test".into(), findings: Vec::new(), took: std::time::Duration::ZERO };
        let mut reports = Reports::default();
        assert!(
            matches!(reports.begin(Duration::ZERO), Begin::Run) && matches!(reports.begin(Duration::ZERO), Begin::Running),
            "one run at a time"
        );
        for _ in 0..(REPORTS_KEPT + 2) {
            reports.finish(Some(report.clone()));
        }
        assert_eq!(reports.newest_first().count(), REPORTS_KEPT);
        assert!(!reports.is_running());
    }
}
