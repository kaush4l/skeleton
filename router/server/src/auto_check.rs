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
//! come from a look made outside it ([`crate::wick::Wick::look_first`]), and the
//! monitor's usual values are copied out of its own lock first.
//!
//! Expert terms: runbook, read-only diagnostics, bounded report ring.

use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use wick_core::state::{At, Cap, Column, Counted, Held, Row, Shown, Table, Touch};
use wick_router::monitoring::Report;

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

/// One turn at the auto check: given back when dropped, also when a bug in
/// the check unwinds through it (K-38), so one panic cannot leave the check
/// marked as running for good.
pub struct Turn<'a> {
    reports: &'a std::sync::Mutex<Reports>,
    /// The report to keep, once the check has made one.
    pub report: Option<Report>,
}

impl<'a> Turn<'a> {
    /// The turn of a check that [`Reports::begin`] let run.
    pub fn taken(reports: &'a std::sync::Mutex<Reports>) -> Turn<'a> {
        Turn { reports, report: None }
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.reports.lock().unwrap_or_else(|p| p.into_inner()).finish(self.report.take());
    }
}

/// The auto check's newest reports: the state view's table.
pub static REPORTS: Table = Table {
    id: "auto-check-reports",
    plain: "The auto check's newest reports",
    expert: "diagnostic reports",
    row: "one run of the auto check",
    columns: &[
        Column { key: "at", plain: "Ran at", expert: "UTC", shown: Shown::Open },
        Column { key: "why", plain: "Why", expert: "trigger", shown: Shown::Open },
        Column { key: "found", plain: "Found", expert: "summary", shown: Shown::Open },
    ],
    held: Held::Memory,
    cap: Cap::Constant("REPORTS_KEPT", REPORTS_KEPT as u64),
    steps: &[Touch { at: At::Request, writes: true, function: "Reports::finish" }],
    source: file!(),
};

impl Reports {
    /// The reports table, with at most `rows` rows, newest first.
    pub fn state(&self, rows: usize) -> (Counted, Vec<Row>) {
        let bytes: usize = self.kept.iter().map(|r| std::mem::size_of::<Report>() + r.at.len() + r.why.len()).sum();
        let counted = Counted::new(&REPORTS, self.kept.len(), bytes);
        let shown = self
            .newest_first()
            .take(rows)
            .map(|r| Row::new().cell("at", r.at.clone()).cell("why", r.why.clone()).cell("found", r.summary()));
        (counted, shown.collect())
    }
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
