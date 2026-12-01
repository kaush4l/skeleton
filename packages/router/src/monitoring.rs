//! Monitoring: what wickd's server needs from the built-in monitor, and the
//! auto check's fixed list (architecture A148).
//!
//! This is a shared module, not a job: the server reaches the monitor and
//! the auto check through it, and no job module or job id appears in the
//! server for them (round-3 CD3-11). The monitor itself, its histories and
//! its drop rules, are the health checks job's ([`Monitor`], [`drops`]);
//! the network doctor is the diagnostics job's ([`tools`]); this module
//! joins them, as `registry.rs` joins every job.
//!
//! **The auto check**, in plain words: when something goes wrong ("the
//! internet is slow!"), a person who knows routers asks the same few
//! questions in the same order. Is there a road out, and does the next
//! router answer? Do names turn into addresses? Does the internet answer?
//! How well does the uplink hear the network it joined, and how fast are
//! the two radios linked? Are devices at home getting addresses? Is the
//! Wi-Fi on? Is wickd itself well? [`run`] asks exactly those and
//! **changes nothing**: every question is a look (acting alone stays the
//! owner's decision, O19).
//!
//! Where each answer comes from, reused rather than written again: the
//! network doctor ([`tools::doctor_looks`] and its readers) for the road
//! out, names, the internet and the Wi-Fi, asked with the diagnostics way's
//! own declaration; one ping of the uplink's router with the same
//! declaration; the uplink's and the address pool's own numbers
//! ([`wick_core::Metric`], from a look of each job); the health tick's
//! results file and, from the command line, systemd's word on
//! `wickd.service`, with the health checks way's declaration.
//!
//! Expert terms: runbook, read-only diagnostics, default route and gateway
//! reachability (ICMP echo), DNS resolution, captive-portal detection,
//! RSSI and PHY rate, DHCP lease occupancy, process RSS, exit status.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use wick_core::metric::Reading;
use wick_core::{Answer, Answers, Look, Metric, Status};

pub use crate::jobs::diagnostics::Finding;
pub use crate::jobs::health_checks::drops::{self, Event, Kind, News, Rules};
pub use crate::jobs::health_checks::{Monitor, Number, Times};

use crate::jobs::diagnostics::tools;
use crate::jobs::health_checks::{self, native, read_armed, read_state, ARMED, STATE};
use crate::journal::utc_timestamp;
use crate::machine::Machine;
use crate::programs::{ip, iputils, systemctl};

/// The health checks job's id, for a link to its page.
pub const HEALTH_CHECKS: &str = health_checks::ABOUT.id;

/// The job whose numbers say how the uplink hears its network.
const UPLINK_JOB: &str = "uplink";

/// The job whose numbers say how many addresses are lent.
const POOL_JOB: &str = "address-pool";

/// The share a full pool reads (per mille): no address is left.
const POOL_FULL: u16 = 1000;

/// The longest a journal line about a report may be.
const JOURNAL_LINE_MOST: usize = 600;

/// What the auto check found, once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// When it ran (UTC).
    pub at: String,
    /// Who or what started it, in a few words.
    pub why: String,
    /// One finding per check, in the fixed order.
    pub findings: Vec<Finding>,
    pub took: Duration,
}

impl Report {
    /// How many findings have each status: fine, to look at, problems, not known.
    pub fn counts(&self) -> (usize, usize, usize, usize) {
        let count = |s: Status| self.findings.iter().filter(|f| f.status == s).count();
        (count(Status::Ok), count(Status::Warning), count(Status::Problem), count(Status::Neutral))
    }

    /// The worst status found (a problem before something to look at).
    pub fn worst(&self) -> Status {
        let (_, look, problems, _) = self.counts();
        match (problems, look) {
            (0, 0) => Status::Ok,
            (0, _) => Status::Warning,
            _ => Status::Problem,
        }
    }

    /// "6 fine, 1 to look at, no problem, 1 not known".
    pub fn summary(&self) -> String {
        let (fine, look, problems, unknown) = self.counts();
        let problems = match problems {
            0 => "no problem".to_string(),
            1 => "1 problem".to_string(),
            n => format!("{n} problems"),
        };
        format!("{fine} fine, {look} to look at, {problems}, {unknown} not known")
    }

    /// One line per check, a status word first: what `wickd check` prints.
    pub fn lines(&self) -> Vec<String> {
        self.findings.iter().map(|f| format!("{:<8} {}: {}", status_word(f.status), f.what, clean(&f.says))).collect()
    }

    /// 0: nothing wrong found; 1: a problem found. (2, the check could not
    /// run, is `wickd check`'s own.)
    pub fn exit_code(&self) -> i32 {
        i32::from(self.worst() == Status::Problem)
    }

    /// The journal's line: the summary and every finding that is not fine.
    pub fn journal_line(&self) -> String {
        let not_fine: Vec<String> = self
            .findings
            .iter()
            .filter(|f| f.status != Status::Ok)
            .map(|f| format!("{} ({}): {}", f.what, status_word(f.status), f.says))
            .collect();
        let mut line = format!("auto check, because {}, changed nothing: {}", self.why, self.summary());
        if !not_fine.is_empty() {
            line.push_str("; ");
            line.push_str(&not_fine.join("; "));
        }
        clean(&line).chars().take(JOURNAL_LINE_MOST).collect()
    }

    /// The same facts for an agent.
    pub fn json(&self) -> Value {
        let findings: Vec<Value> =
            self.findings.iter().map(|f| json!({ "what": f.what, "status": status_word(f.status), "says": clean(&f.says) })).collect();
        json!({ "at": self.at, "why": clean(&self.why), "summary": self.summary(), "changed": "nothing", "findings": findings })
    }
}

/// The plain word for a status.
pub fn status_word(status: Status) -> &'static str {
    match status {
        Status::Ok => "fine",
        Status::Warning => "look",
        Status::Problem => "problem",
        Status::Neutral => "unknown",
    }
}

/// One line of text, without anything that could start another.
fn clean(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// Is wickd asking about itself, or `wickd check` asking from outside?
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Itself {
    /// Inside the running wickd: its memory (kB, when the system says) and
    /// how long it has run.
    Inside { rss_kb: Option<u64>, up: Duration },
    /// From the command line: systemd is asked whether wickd runs.
    Outside,
}

/// Everything one run needs, handed in so it can run inside wickd and on
/// the command line alike.
pub struct Inputs<'a> {
    pub machine: &'a dyn Machine,
    /// A job's numbers now, from a look of the job.
    pub numbers: &'a dyn Fn(&str) -> Vec<Metric>,
    /// A watched number's usual value, when the monitor has learnt it
    /// (never on the command line, which has no memory).
    pub usual: &'a dyn Fn(&str, &str) -> Option<Reading>,
    pub itself: Itself,
    /// Seconds since 1970, now.
    pub unix: u64,
}

/// What the armed list says the check needs: the monitor's numbers, the
/// time a test may wait, and how often the health tick writes results
/// (`None`: nothing is armed).
struct Armed {
    rules: Rules,
    wait_seconds: u64,
    every_seconds: Option<u64>,
}

fn armed(machine: &dyn Machine) -> Armed {
    let nothing =
        Armed { rules: Rules::default(), wait_seconds: health_checks::WAIT_FOR_ANSWER.default.unsigned_abs(), every_seconds: None };
    match machine.look(&native::WAY, &Look::file(ARMED)) {
        Answer::Text(text) => match read_armed(&text) {
            Ok(a) => Armed { rules: a.rules(), wait_seconds: a.wait_seconds, every_seconds: Some(a.every_seconds) },
            Err(_) => nothing,
        },
        _ => nothing,
    }
}

/// Run the fixed list once. Every question is a look; nothing is run that
/// changes the machine.
pub fn run(inputs: &Inputs) -> Vec<Finding> {
    let machine = inputs.machine;
    let armed = armed(machine);
    let mut doctor = Answers::new();
    for look in tools::doctor_looks() {
        let answer = machine.look(&tools::WAY, &look);
        doctor.insert(look, answer);
    }
    let mut findings = tools::road(&doctor);
    findings.push(gateway(machine, &doctor, armed.wait_seconds));
    findings.push(tools::names(&doctor));
    findings.push(tools::internet(&doctor));
    findings.push(uplink(&(inputs.numbers)(UPLINK_JOB), &armed.rules, inputs.usual));
    findings.push(addresses(&(inputs.numbers)(POOL_JOB)));
    findings.push(tools::wifi(&doctor));
    findings.push(itself(machine, &armed, &inputs.itself, inputs.unix));
    findings
}

/// Run the list and make the report.
pub fn report(inputs: &Inputs, why: &str) -> Report {
    let started = Instant::now();
    let findings = run(inputs);
    Report { at: utc_timestamp(SystemTime::now()), why: clean(why), findings, took: started.elapsed() }
}

fn finding(what: &'static str, status: Status, says: impl Into<String>) -> Finding {
    Finding { what, status, says: says.into() }
}

/// Does the next router on the road out (the default route's gateway)
/// answer one ping?
fn gateway(machine: &dyn Machine, doctor: &Answers, wait_seconds: u64) -> Finding {
    const WHAT: &str = "The uplink's router";
    let routes = doctor.text(&ip::routes_v4()).and_then(|t| ip::parse_routes(t, false).ok()).unwrap_or_default();
    let Some(gateway) = ip::default_route(&routes).and_then(|r| r.gateway.clone()) else {
        return finding(WHAT, Status::Neutral, "The road out names no next router (no gateway), so there is nobody to ping.");
    };
    let wait = i64::try_from(wait_seconds).unwrap_or(4);
    match machine.look(&tools::WAY, &iputils::ping(1, wait, &gateway)) {
        Answer::Text(text) => match iputils::parse_ping(&text) {
            Some(p) if p.answered > 0 => {
                let time = p.average_ms.map(|ms| format!(" in {ms:.1} ms")).unwrap_or_default();
                finding(WHAT, Status::Ok, format!("{gateway} answered{time}."))
            }
            _ => finding(
                WHAT,
                Status::Problem,
                format!("{gateway} did not answer within {wait_seconds} s: the trouble is between the router and the next one (the cable, the Wi-Fi it joined, or that router)."),
            ),
        },
        Answer::Failed(why) => finding(WHAT, Status::Problem, format!("{gateway}: {}", iputils::ping_failed(&why))),
        Answer::NoSuchFile => finding(WHAT, Status::Neutral, "ping could not be run."),
    }
}

/// How well the uplink hears the network it joined, and how fast the two
/// radios are linked, from the uplink's own numbers.
fn uplink(metrics: &[Metric], rules: &Rules, usual: &dyn Fn(&str, &str) -> Option<Reading>) -> Finding {
    const WHAT: &str = "The uplink's signal and rate";
    let get = |id: &str| metrics.iter().find(|m| m.id == id).map(|m| &m.reading);
    let Some(signal) = get("uplink_signal") else {
        return match get("uplink_connected") {
            Some(Reading::State { words, good: Some(false) }) => {
                finding(WHAT, Status::Problem, format!("The uplink is {words}: the router has no road out."))
            }
            Some(Reading::State { words, .. }) => finding(
                WHAT,
                Status::Neutral,
                format!("The uplink is {words} without Wi-Fi (a cable, or a phone over USB): there is no radio signal to read."),
            ),
            _ => finding(WHAT, Status::Neutral, "The uplink's numbers could not be read."),
        };
    };
    let Reading::Dbm(dbm) = signal else {
        return finding(WHAT, Status::Neutral, format!("The signal is {}.", signal.text()));
    };
    let weak = rules.weak_signal_dbm();
    let mut status = if *dbm >= weak { Status::Ok } else { Status::Warning };
    let rate = get("uplink_rate");
    let mut says = format!(
        "The signal is {dbm} dBm ({} the weak line, {weak} dBm); the radios are linked at {}.",
        if *dbm >= weak { "above" } else { "below" },
        rate.map_or_else(|| "a rate not known".to_string(), Reading::text)
    );
    let usual_signal = usual(UPLINK_JOB, "uplink_signal");
    let usual_rate = usual(UPLINK_JOB, "uplink_rate");
    if let Some(Reading::Dbm(u)) = &usual_signal {
        if drops::signal_dropped(drops::signal_value(*dbm), drops::signal_value(*u), rules) {
            status = Status::Warning;
        }
    }
    if let (Some(Reading::BitsPerSecond(u)), Some(Reading::BitsPerSecond(now))) = (&usual_rate, rate) {
        if drops::rate_dropped(*now, *u, rules) {
            status = Status::Warning;
        }
    }
    if let (Some(s), Some(r)) = (&usual_signal, &usual_rate) {
        says.push_str(&format!(" Usually {} and {}.", s.text(), r.text()));
    }
    finding(WHAT, status, says)
}

/// How many devices hold an address from the router's pool.
fn addresses(metrics: &[Metric]) -> Finding {
    const WHAT: &str = "Addresses handed out";
    let get = |id: &str| metrics.iter().find(|m| m.id == id).map(|m| &m.reading);
    match (get("leases_in_use"), get("pool_full")) {
        (_, Some(Reading::PerMille(full))) if *full >= POOL_FULL => {
            finding(WHAT, Status::Problem, "The pool is full: a new device gets no address. Make the pool larger on the Address pool page.")
        }
        (Some(Reading::Count(n)), full) => {
            let share = match full {
                Some(f @ Reading::PerMille(_)) => format!(" ({} of the pool)", f.text()),
                _ => String::new(),
            };
            finding(WHAT, Status::Ok, format!("{n} device(s) hold an address lent by the router{share}."))
        }
        (Some(Reading::Unknown(why)), _) => finding(WHAT, Status::Neutral, format!("Not known: {why}.")),
        _ => finding(
            WHAT,
            Status::Neutral,
            "The address pool did not say how many addresses it lends (it may be off, or another program lends them).",
        ),
    }
}

/// Is wickd itself well: its memory, how long it has run, and whether the
/// health tick writes its results on time. From outside, systemd is asked
/// whether `wickd.service` runs.
fn itself(machine: &dyn Machine, armed: &Armed, itself: &Itself, unix: u64) -> Finding {
    const WHAT: &str = "wickd itself";
    let mut status = Status::Ok;
    let mut parts = Vec::new();
    match itself {
        Itself::Inside { rss_kb, up } => {
            let most_mb = armed.rules.get(&drops::WICKD_MEMORY_MOST);
            match rss_kb {
                Some(kb) => {
                    let bytes = kb.saturating_mul(1024);
                    let used = Reading::Bytes(bytes).text();
                    if bytes > most_mb.saturating_mul(1_000_000) {
                        status = Status::Warning;
                        parts.push(format!("it uses {used} of memory, more than {most_mb} MB"));
                    } else {
                        parts.push(format!("it uses {used} of memory"));
                    }
                }
                None => parts.push("its memory is not known on this system (no /proc)".into()),
            }
            parts.push(format!("it has run for {}", drops::duration_words(up.as_secs())));
        }
        Itself::Outside => match systemctl::running(Some(&machine.look(&native::WAY, &systemctl::active_state("wickd.service")))) {
            Some(true) => parts.push("wickd.service runs".into()),
            Some(false) => {
                status = Status::Problem;
                parts.push("wickd.service does not run: the pages, the health checks and the monitor are stopped".into());
            }
            None => {
                status = worse(status, Status::Neutral);
                parts.push("systemd could not say whether wickd.service runs".into());
            }
        },
    }
    match armed.every_seconds {
        None => parts.push("no health check is armed, so the health tick writes no results".into()),
        Some(every) => {
            let late = utc_timestamp(UNIX_EPOCH + Duration::from_secs(unix.saturating_sub(every.saturating_mul(3))));
            match machine.look(&native::WAY, &Look::file(STATE)) {
                Answer::Text(text) => match read_state(&text) {
                    Ok(state) if state.updated >= late => parts.push(format!("the health tick wrote its results at {}", state.updated)),
                    Ok(state) => {
                        status = worse(status, Status::Warning);
                        parts.push(format!("the health tick last wrote its results at {}, more than three intervals ago", state.updated));
                    }
                    Err(why) => {
                        status = worse(status, Status::Warning);
                        parts.push(why);
                    }
                },
                _ => {
                    status = worse(status, Status::Warning);
                    parts.push("checks are armed but the health tick has written no results".into());
                }
            }
        }
    }
    let says = parts.join("; ");
    let mut chars = says.chars();
    let says = chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect());
    finding(WHAT, status, says + ".")
}

/// The worse of two statuses (a problem, then a warning, then not known).
fn worse(a: Status, b: Status) -> Status {
    let rank = |s: Status| match s {
        Status::Ok => 0,
        Status::Neutral => 1,
        Status::Warning => 2,
        Status::Problem => 3,
    };
    if rank(b) > rank(a) {
        b
    } else {
        a
    }
}

/// A job's numbers for `wickd check`: the job read from the machine now,
/// with the settings the owner kept (`<settings>/<job>.json`) or, without
/// them, the settings it adopts from what runs. Only looks: nothing is
/// written, not even the adopted settings.
pub fn numbers_now(machine: &dyn Machine, settings: &Path, job: &str) -> Vec<Metric> {
    let Some(mut concept) = crate::registry::built().into_iter().find(|c| c.about().id == job) else { return Vec::new() };
    concept.probe(&|thing| machine.has(thing));
    let kept = std::fs::read_to_string(settings.join(format!("{job}.json"))).ok();
    let loaded = kept.is_some_and(|text| concept.load(&text).is_ok());
    if !loaded {
        concept.adopt(&mut |way, look| machine.look(way, look));
    }
    concept.look(&mut |way, look| machine.look(way, look));
    concept.metrics()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulated::Simulated;

    fn on_board(board: &Simulated, itself: Itself) -> Vec<Finding> {
        let numbers = |job: &str| numbers_now(board, Path::new("/nonexistent-wick-settings"), job);
        let usual = |_: &str, _: &str| None;
        run(&Inputs { machine: board, numbers: &numbers, usual: &usual, itself, unix: 1_796_083_200 })
    }

    fn says(findings: &[Finding], what: &str) -> (Status, String) {
        findings.iter().find(|f| f.what == what).map(|f| (f.status, f.says.clone())).unwrap_or((Status::Neutral, format!("no {what}")))
    }

    #[test]
    fn the_list_is_fixed_and_runs_on_the_recorded_board() {
        let board = Simulated::new();
        let found = on_board(&board, Itself::Outside);
        let whats: Vec<&str> = found.iter().map(|f| f.what).collect();
        assert_eq!(
            whats,
            [
                "The road out",
                "Another router in front",
                "The uplink's router",
                "Names",
                "The internet",
                "The uplink's signal and rate",
                "Addresses handed out",
                "The Wi-Fi",
                "wickd itself"
            ]
        );
        assert_eq!(says(&found, "The uplink's router"), (Status::Ok, "192.168.8.1 answered in 3.4 ms.".into()));
        let (status, signal) = says(&found, "The uplink's signal and rate");
        assert_eq!(status, Status::Ok, "{signal}");
        assert!(signal.contains("-63 dBm") && signal.contains("270.0 Mbit/s"), "{signal}");
        let lent = says(&found, "Addresses handed out");
        assert!(lent.1.starts_with("3 device(s) hold an address"), "{lent:?}");
        assert_eq!(says(&found, "The Wi-Fi").0, Status::Ok);
    }

    #[test]
    fn the_auto_check_changes_nothing() {
        let board = Simulated::new();
        let _ = on_board(&board, Itself::Inside { rss_kb: Some(12_000), up: Duration::from_secs(90) });
        assert!(board.ran().is_empty(), "only looks: {:?}", board.ran());
    }

    #[test]
    fn a_weak_or_dropped_signal_is_something_to_look_at() {
        let metrics = vec![
            Metric::new("uplink_signal", "Signal", "RSSI", Reading::Dbm(-80)),
            Metric::new("uplink_rate", "Rate", "rx bitrate", Reading::BitsPerSecond(54_000_000)),
        ];
        let none = |_: &str, _: &str| None;
        assert_eq!(uplink(&metrics, &Rules::default(), &none).status, Status::Warning, "below -75 dBm");
        let strong = vec![
            Metric::new("uplink_signal", "Signal", "RSSI", Reading::Dbm(-60)),
            Metric::new("uplink_rate", "Rate", "rx bitrate", Reading::BitsPerSecond(54_000_000)),
        ];
        let usual = |_: &str, id: &str| match id {
            "uplink_signal" => Some(Reading::Dbm(-58)),
            _ => Some(Reading::BitsPerSecond(270_000_000)),
        };
        let found = uplink(&strong, &Rules::default(), &usual);
        assert_eq!(found.status, Status::Warning, "a fifth of the usual link rate: {}", found.says);
        assert!(found.says.ends_with("Usually -58 dBm and 270.0 Mbit/s."), "{}", found.says);
        let cable =
            vec![Metric::new("uplink_connected", "Connected", "WAN", Reading::State { words: "connected".into(), good: Some(true) })];
        assert_eq!(uplink(&cable, &Rules::default(), &none).status, Status::Neutral);
    }

    #[test]
    fn a_full_pool_is_a_problem_and_an_unknown_one_says_why() {
        let full = vec![Metric::new("pool_full", "Pool used", "occupancy", Reading::PerMille(1000))];
        assert_eq!(addresses(&full).status, Status::Problem);
        let unknown = vec![Metric::new("leases_in_use", "Lent", "leases", Reading::Unknown("the lease file needs root".into()))];
        assert_eq!(addresses(&unknown).says, "Not known: the lease file needs root.");
    }

    #[test]
    fn wickds_memory_above_its_line_is_something_to_look_at() {
        let board = Simulated::new();
        let high = itself(&board, &armed(&board), &Itself::Inside { rss_kb: Some(30_000), up: Duration::from_secs(7_500) }, 0);
        assert_eq!(high.status, Status::Warning);
        assert!(high.says.starts_with("It uses 30.7 MB of memory, more than 20 MB; it has run for 2 h 5 min"), "{}", high.says);
    }

    #[test]
    fn a_report_reads_as_lines_a_journal_line_and_an_exit_code() {
        let report = Report {
            at: "2026-12-01T12:00:00Z".into(),
            why: "the owner\npressed".into(),
            findings: vec![finding("Names", Status::Ok, "fine"), finding("The internet", Status::Problem, "no answer\nforged line")],
            took: Duration::from_millis(30),
        };
        assert_eq!(report.lines(), ["fine     Names: fine", "problem  The internet: no answer forged line"]);
        assert_eq!(report.exit_code(), 1);
        assert_eq!(report.summary(), "1 fine, 0 to look at, 1 problem, 0 not known");
        let line = report.journal_line();
        assert!(!line.contains('\n') && line.contains("changed nothing") && line.contains("The internet (problem)"), "{line}");
        assert_eq!(report.json()["findings"][1]["says"], "no answer forged line");
    }
}
