//! The health-checks job: is it working? Asked again and again, answered
//! calmly.
//!
//! In plain words: the router keeps knocking on things to see whether they
//! answer: the internet (ping a far address), the uplink's own router, a
//! name server, a web page, a program running on the router itself (the
//! Wi-Fi's hostapd, NetworkManager, Tailscale). One missed answer is no
//! reason to panic, so a thing is only called "down" after a few misses in a
//! row, and "up" again after a few good answers in a row. The page shows
//! each check, whether it is up or down, since when, and its last answers.
//!
//! This file is the **job**: the list of checks (each line has a strict
//! grammar), the numbers that tune them, the checks on the list, the page,
//! and the [`Monitor`]: the running tally of every check (core's up/down
//! rule, [`wick_core::health`], plus a small history ring per check) and the
//! state file it writes. One way does the knocking, [`native`]: probes the
//! machine does itself (TCP connect, HTTP status, DNS question), `ping`,
//! `curl` for HTTPS, and `systemctl show -p ActiveState --value` for
//! programs on the router.
//!
//! Expert terms: connectivity and service monitoring with hysteresis
//! (mwan3track's `up`/`down` counts, watchcat), ICMP echo (RFC 792, RFC
//! 4443), TCP connect, HTTP status (RFC 9110) in the clear or over TLS
//! (RFC 8446, the server's name checked by RFC 6125), a DNS query for one A record
//! (RFC 1035), systemd unit state.
//!
//! **Who knocks, and when.** Not this file and not a page: the server's
//! health tick (`server/src/health.rs`) sleeps, wakes every "Test every"
//! seconds, asks the machine the probes of the checks that are **armed**
//! (the file [`ARMED`], written by this job's plan), feeds each answer to
//! the [`Monitor`], and writes the results to [`STATE`] through the machine.
//! This job's page reads those two files, so opening the page sends no
//! probe. Other jobs read [`STATE`] too: load balancing takes a failing
//! uplink out of the mix from it (docs/architecture.md A23: jobs meet on the
//! machine, never in each other's settings).
//!
//! **How it has been** ([`drops`]): the monitor also keeps every answer
//! time for the last hour and one p99 a minute for the last day, and the
//! uplink's Wi-Fi signal and link rate (read once a minute, even with
//! nothing armed). From them it notices outages, slowdowns and speed drops,
//! each with a start and an end; the state file carries each check's p50,
//! p95 and p99, and the server draws the histories and a timeline. When a
//! drop starts, the server runs the auto check (read-only tests of the
//! whole router, `server/src/auto_check.rs`), at most once per
//! [`drops::AUTO_CHECK_GAP`] (architecture A148). Nothing acts on a drop
//! (O19).
//!
//! **What is read**: the armed list and the state file. **What Apply does**:
//! writes the armed list (high impact: it decides what the router tests,
//! and where it sends tests, every few seconds); undo puts the old list back.
//! Recovery actions (restart the uplink, reboot) are designed, not built:
//! acting without the owner needs the owner's standing approval (O19), so
//! these checks only watch (docs/manual/health-checks.md, "A watchdog").

pub mod drops;
pub mod native;

use std::collections::VecDeque;
use std::fmt;
use std::net::{IpAddr, SocketAddr};

use serde::{Deserialize, Serialize};
use wick_core::health::{DOWN_AFTER, UP_AFTER};
use wick_core::history::{History, Summary};
use wick_core::{
    Action, Changes, ColumnName, Field, FieldKind, Health, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning, UpDownRule,
    Verdict,
};

use crate::journal::utc_timestamp;
use crate::net::{is_interface_name, DomainName};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "health-checks",
    title: "Health checks",
    expert: "connectivity and service monitoring with up/down hysteresis (ping, TCP, HTTP, DNS, systemd units)",
    summary: "Repeated small tests that say whether a link or a service is up.",
    parameters: &[
        TEST_EVERY,
        WAIT_FOR_ANSWER,
        HTTPS_PAGE_MOST,
        DOWN_AFTER,
        UP_AFTER,
        HISTORY_KEPT,
        MOST_CHECKS,
        drops::DETAIL_MINUTES,
        drops::DAY_HOURS,
        drops::DAY_PACE,
        drops::DROP_MINUTES,
        drops::LEARN_MINUTES,
        drops::SLOWER_PERCENT,
        drops::SLOWER_BY_MS,
        drops::LOSSY_PERCENT,
        drops::SIGNAL_DROP_DB,
        drops::RATE_DROP_PERCENT,
        drops::SAMPLE_EVERY,
        drops::WEAK_SIGNAL,
        drops::AUTO_CHECK_GAP,
        drops::WICKD_MEMORY_MOST,
        drops::HISTORY_MEMORY_MOST,
    ],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/health-checks.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd::NOTHING,
};

/// How often every check runs (mwan3track's `interval`).
pub const TEST_EVERY: Parameter = Parameter {
    key: "test_every_seconds",
    label: "Test every",
    help: "How often each check knocks. Shorter notices trouble sooner but sends more tests to the places you check.",
    unit: "seconds",
    default: 10,
    min: 5,
    max: 3_600,
};

/// How long one whole test may take (mwan3track's `timeout`): one deadline
/// from the first byte sent to the last byte read, kept by the probes
/// (`probe.rs`) and by ping's `-w`.
pub const WAIT_FOR_ANSWER: Parameter = Parameter {
    key: "wait_for_answer_seconds",
    label: "Wait for an answer",
    help: "How long one whole test may take, from the first byte sent to the last byte read, before it counts as no answer. It must be shorter than \"Test every\".",
    unit: "seconds",
    default: 4,
    min: 1,
    max: 30,
};

/// The most of a page an HTTPS check reads (ARCH-27): curl's
/// `--max-filesize`. The check judges the status, which has come with the
/// head, so the rest of a large page is never fetched.
pub const HTTPS_PAGE_MOST: Parameter = Parameter {
    key: "https_page_most_kib",
    label: "Most of a page an HTTPS check reads",
    help: "An HTTPS check stops reading a page larger than this and judges its status alone. Its time is to the first byte of the answer, so a large page does not read as a slow server.",
    unit: "KiB",
    default: 64,
    min: 1,
    max: 4_096,
};

/// How many results each check remembers.
pub const HISTORY_KEPT: Parameter = Parameter {
    key: "history_kept",
    label: "Results remembered per check",
    help: "How many of each check's latest results are kept (in memory) and shown. Older ones are forgotten.",
    unit: "results",
    default: 60,
    min: 10,
    max: 1_000,
};

/// How many checks the list may hold.
pub const MOST_CHECKS: Parameter = Parameter {
    key: "most_checks",
    label: "Most checks",
    help: "How many checks the list may hold. Every check sends a test every interval, so keep it modest.",
    unit: "checks",
    default: 16,
    min: 1,
    max: 64,
};

/// The armed list: what the health tick tests. Written only by a plan.
pub const ARMED: &str = "/var/lib/wick/health/checks.json";

/// The latest results, written by the health tick. Other jobs may read it
/// (load balancing does, by the name in `programs/wickd.rs`); its shape is
/// [`StateFile`].
pub const STATE: &str = crate::programs::wickd::HEALTH_RESULTS;

/// The port a name server answers on (RFC 1035).
const DNS_PORT: u16 = 53;

/// A web check's port when its line leaves it out: the scheme's own (UI-40).
const HTTP_PORT: u16 = 80;
const HTTPS_PORT: u16 = 443;

/// The longest check name: short enough for a table and a journal line.
const NAME_MOST: usize = 32;

/// The longest systemd unit name (systemd's `UNIT_NAME_MAX`).
const UNIT_MOST: usize = 255;

/// How many of the newest results the page shows as marks.
const MARKS_SHOWN: usize = 20;

/// The format names of the two files, checked when they are read back.
const ARMED_FORMAT: &str = "wick-health-checks";
const STATE_FORMAT: &str = "wick-health";

pub struct HealthChecks;

/// What the owner wants. Stored as `health-checks.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub checks: Vec<Check>,
    #[serde(default)]
    pub tuning: Tuning,
}

/// A check's name: `[a-z0-9][a-z0-9-]{0,31}`. It names the check in the
/// journal and in the state file other jobs read.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CheckName(String);

impl CheckName {
    pub fn parse(text: &str) -> Result<CheckName, String> {
        let first_ok = text.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
        let rest_ok = text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if text.len() > NAME_MOST || !first_ok || !rest_ok {
            return Err(format!(
                "\"{text}\" is not a check name (small letters, digits and -, up to {NAME_MOST}, starting with a letter or digit)."
            ));
        }
        Ok(CheckName(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CheckName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for CheckName {
    type Error = String;
    fn try_from(text: String) -> Result<CheckName, String> {
        CheckName::parse(&text)
    }
}

impl From<CheckName> for String {
    fn from(name: CheckName) -> String {
        name.0
    }
}

/// One check: a name and what to test. Stored as its line, so a hand-edited
/// file goes through the same grammar as the form.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Check {
    pub name: CheckName,
    pub target: Target,
}

/// What a check tests. Every part is a checked value: an address, a port, a
/// DNS name, a path, an interface or a unit name, never free text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// One echo request; through `via` when given (a probe of one uplink).
    Ping { address: IpAddr, via: Option<String> },
    /// Open a TCP connection.
    Tcp { address: SocketAddr },
    /// Ask a web server for a path; up when the status is a success (2xx),
    /// or exactly the status the line expects (`expect 204`). A redirect is
    /// not up unless named: it is what a captive portal answers (NET-4).
    /// `tls`: over HTTPS (F-53), where the server must also show a
    /// certificate for `host` that the system's certificates vouch for.
    Http { address: SocketAddr, host: String, path: String, expect: Option<u16>, tls: bool },
    /// Ask a name server for a name; up when it answers NOERROR.
    Dns { server: SocketAddr, name: String },
    /// A program on the router, as a systemd unit; up when it is active.
    Service { unit: String },
}

impl Target {
    /// `ping`, `tcp`, `http`, `https`, `dns`, `service`.
    pub fn kind(&self) -> &'static str {
        match self {
            Target::Ping { .. } => "ping",
            Target::Tcp { .. } => "tcp",
            Target::Http { tls: false, .. } => "http",
            Target::Http { tls: true, .. } => "https",
            Target::Dns { .. } => "dns",
            Target::Service { .. } => "service",
        }
    }

    /// What it tests, as the line writes it (without the kind).
    pub fn written(&self) -> String {
        match self {
            Target::Ping { address, via: Some(via) } => format!("{address} via {via}"),
            Target::Ping { address, via: None } => address.to_string(),
            Target::Tcp { address } => address.to_string(),
            Target::Http { address, host, path, expect: None, .. } => format!("{address} {host} {path}"),
            Target::Http { address, host, path, expect: Some(code), .. } => format!("{address} {host} {path} expect {code}"),
            Target::Dns { server, name } => format!("{server} {name}"),
            Target::Service { unit } => unit.clone(),
        }
    }

    /// Does a passed test say how long the answer took? Every kind but a
    /// service check (systemd says only whether the program runs).
    pub fn has_answer_time(&self) -> bool {
        !matches!(self, Target::Service { .. })
    }

    /// The interface a test leaves through, when it is bound to one.
    pub fn via(&self) -> Option<&str> {
        match self {
            Target::Ping { via, .. } => via.as_deref(),
            _ => None,
        }
    }
}

impl Check {
    /// As the owner writes it: `internet ping 1.1.1.1 via wlx020000000a90`.
    pub fn line(&self) -> String {
        format!("{} {} {}", self.name, self.target.kind(), self.target.written())
    }
}

impl fmt::Display for Check {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.line())
    }
}

impl TryFrom<String> for Check {
    type Error = String;
    fn try_from(text: String) -> Result<Check, String> {
        parse_check(&text)
    }
}

impl From<Check> for String {
    fn from(check: Check) -> String {
        check.line()
    }
}

/// What the machine is doing, as this job sees it: what is armed, and the
/// latest results the health tick wrote.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The armed list, if one was written.
    pub armed: Option<Armed>,
    /// The latest results, if the health tick has written any.
    pub state: Option<StateFile>,
    pub source: String,
    pub notes: Vec<String>,
}

/// The armed list as the health tick reads it: the checks and the numbers
/// that tune them, copied from the settings when the owner kept them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Armed {
    pub format: String,
    pub version: u32,
    pub every_seconds: u64,
    pub wait_seconds: u64,
    pub down_after: u32,
    pub up_after: u32,
    pub history: usize,
    pub checks: Vec<Check>,
    /// The monitor's numbers the owner changed ([`drops::MONITOR_PARAMETERS`]);
    /// a list written before the monitor had them reads as the defaults.
    #[serde(default)]
    pub monitor: Tuning,
    /// [`HTTPS_PAGE_MOST`]; a list written before it reads as its default.
    #[serde(default = "https_page_default")]
    pub https_page_kib: u64,
}

fn https_page_default() -> u64 {
    HTTPS_PAGE_MOST.default.unsigned_abs()
}

impl Armed {
    /// What the settings arm.
    pub fn from_settings(s: &Settings) -> Armed {
        let number = |p: &Parameter| u64::try_from(s.tuning.get(p)).unwrap_or(0);
        Armed {
            format: ARMED_FORMAT.into(),
            version: 1,
            every_seconds: number(&TEST_EVERY),
            wait_seconds: number(&WAIT_FOR_ANSWER),
            down_after: u32::try_from(number(&DOWN_AFTER)).unwrap_or(u32::MAX),
            up_after: u32::try_from(number(&UP_AFTER)).unwrap_or(u32::MAX),
            history: usize::try_from(number(&HISTORY_KEPT)).unwrap_or(0),
            checks: s.checks.clone(),
            monitor: drops::Rules::from_tuning(&s.tuning).tuning().clone(),
            https_page_kib: number(&HTTPS_PAGE_MOST),
        }
    }

    /// The most bytes of a page an HTTPS check reads.
    pub fn https_page_bytes(&self) -> u64 {
        self.https_page_kib.saturating_mul(1024)
    }

    /// The monitor's numbers in use.
    pub fn rules(&self) -> drops::Rules {
        drops::Rules::from_tuning(&self.monitor)
    }

    /// The file's text.
    pub fn text(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default() + "\n"
    }

    pub fn rule(&self) -> UpDownRule {
        UpDownRule { down_after: self.down_after, up_after: self.up_after }
    }
}

/// Read the armed list. Its checks go through the same grammar as the form.
pub fn read_armed(text: &str) -> Result<Armed, String> {
    let armed: Armed = serde_json::from_str(text).map_err(|e| format!("The armed list {ARMED} cannot be read: {e}."))?;
    if armed.format != ARMED_FORMAT || armed.version != 1 {
        return Err(format!("{ARMED} is not a version 1 \"{ARMED_FORMAT}\" file."));
    }
    if let Some(problem) = armed.monitor.check(&drops::MONITOR_PARAMETERS).first() {
        return Err(format!("The armed list {ARMED} has a monitor value that cannot be used: {}", problem.says));
    }
    Ok(armed)
}

/// The state file: what other jobs may read. Times are UTC
/// (`2026-12-01T00:35:58Z`), as the board's clock says them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateFile {
    pub format: String,
    pub version: u32,
    pub updated: String,
    pub checks: Vec<CheckState>,
}

/// One check's latest state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckState {
    pub name: String,
    /// `ping`, `tcp`, `http`, `dns` or `service`.
    pub kind: String,
    /// What it tests, as written on the check's line.
    pub target: String,
    /// The interface the test leaves through, when bound to one (load
    /// balancing maps a check to an uplink by it).
    pub via: Option<String>,
    /// `up`, `down` or `unknown` (not enough results yet): the one
    /// `Verdict` type, which load balancing reads back (CD-07).
    pub verdict: Verdict,
    /// When the verdict last changed.
    pub since: Option<String>,
    /// The newest result.
    pub last: Option<Sample>,
    /// Passed results among those remembered, in percent.
    pub passed_percent: Option<u8>,
    /// The newest results, oldest first: `+` passed, `-` failed.
    pub marks: String,
    /// The answer times kept at full detail (the last hour by default):
    /// p50, p95, p99 and the tests with no good answer. Empty for a
    /// service check, which has no answer time.
    #[serde(default)]
    pub hour: Summary,
    /// The day history: the p99 of each step's answers (one a minute by
    /// default); a missed step had no test with a good answer.
    #[serde(default)]
    pub day: Summary,
    /// A slowdown is going on (slow or lossy).
    #[serde(default)]
    pub slow: bool,
    /// The share of tests lost over the last "A drop lasts at least"
    /// minutes, per mille ([`drops::Loss`]); `None` before any test.
    #[serde(default)]
    pub lost_lately: Option<u16>,
    /// How much one answer time differs from the one before, on average,
    /// over the full detail, in ms ([`drops::jitter`]).
    #[serde(default)]
    pub jitter_ms: Option<u64>,
}

/// One result of one test.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sample {
    pub at: String,
    pub passed: bool,
    /// How long the answer took, when there was one.
    pub ms: Option<u64>,
    /// What happened, in a few words (cleaned and cut).
    pub says: String,
}

/// Read the state file the health tick wrote.
pub fn read_state(text: &str) -> Result<StateFile, String> {
    let state: StateFile = serde_json::from_str(text).map_err(|e| format!("The results file {STATE} cannot be read: {e}."))?;
    if state.format != STATE_FORMAT || state.version != 1 {
        return Err(format!("{STATE} is not a version 1 \"{STATE_FORMAT}\" file."));
    }
    Ok(state)
}

impl Job for HealthChecks {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        draw_page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let most = usize::try_from(s.tuning.get(&MOST_CHECKS)).unwrap_or(0);
        let lines: Vec<String> = s.checks.iter().map(Check::line).collect();
        let mut fields = vec![Field::new(
            "checks",
            "Checks",
            "probes: ping, tcp, http, https (curl), dns, service",
            "One check per line: a name, what kind of test, and what to test. For example: internet ping 1.1.1.1, or wifi service hostapd@wlp3s0.",
            FieldKind::Lines { example: "uplink-router ping 192.168.8.1 via wlx020000000a90".into(), max_lines: most },
            lines.join("\n"),
        )];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(lines) = changes.get("checks") {
            s.checks.clear();
            for (number, line) in lines.lines().enumerate() {
                match parse_check(line) {
                    Ok(check) => s.checks.push(check),
                    Err(why) => problems.push(Problem::about("checks", format!("Line {}: {why}", number + 1))),
                }
            }
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, s: &Settings, _seen: &Seen) -> Vec<Problem> {
        check_settings(s)
    }

    fn check_file(&self, s: &Settings) -> Vec<Problem> {
        s.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(seen)
    }
}

/// The numbers the health checks measure now: how many checks are armed,
/// how many are up, down or not decided yet, the slowest last answer, the
/// most tests any check lost lately and the most jitter, and when the
/// results were written. Before the health tick has written any
/// results, the verdicts are not known.
fn metrics(seen: &Seen) -> Vec<Metric> {
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    let armed = seen.armed.as_ref().map_or(0, |a| a.checks.len());
    let no_results = || Reading::Unknown("the health tick has written no results yet".into());
    let verdicts =
        |verdict: Verdict| seen.state.as_ref().map_or_else(no_results, |s| count(s.checks.iter().filter(|c| c.verdict == verdict).count()));
    let slowest = match &seen.state {
        None => no_results(),
        Some(state) => match state.checks.iter().filter_map(|c| c.last.as_ref().and_then(|l| l.ms)).max() {
            Some(ms) => Reading::Milliseconds(ms),
            None => Reading::State { words: "no answer timed yet".into(), good: None },
        },
    };
    let worst = |of: fn(&CheckState) -> Option<u64>, show: fn(u64) -> Reading| match &seen.state {
        None => no_results(),
        Some(state) => state
            .checks
            .iter()
            .filter_map(of)
            .max()
            .map_or_else(|| Reading::State { words: "no answer timed yet".into(), good: None }, show),
    };
    let written = match &seen.state {
        Some(state) => Reading::State { words: state.updated.clone(), good: None },
        None => no_results(),
    };
    vec![
        Metric::new("checks_armed", "Checks armed", "health probes configured", count(armed)),
        Metric::new("checks_up", "Checks up", "probes with verdict up", verdicts(Verdict::Up)),
        Metric::new("checks_down", "Checks down", "probes with verdict down", verdicts(Verdict::Down)),
        Metric::new("checks_undecided", "Checks not decided yet", "probes with too few results", verdicts(Verdict::Unknown)),
        Metric::new("slowest_last_answer", "Slowest last answer", "highest latency of the newest results", slowest),
        Metric::new(
            "most_lost_lately",
            "Most tests lost lately",
            "highest round-trip packet loss ratio over the drop window (RFC 7680, RFC 2681)",
            worst(|c| c.lost_lately.map(u64::from), |n| Reading::PerMille(u16::try_from(n).unwrap_or(1000))),
        ),
        Metric::new(
            "most_jitter",
            "Most jitter",
            "highest mean delay variation between neighbouring answers (RFC 3393)",
            worst(|c| c.jitter_ms, Reading::Milliseconds),
        ),
        Metric::new("results_written", "Results written at", "state file timestamp (UTC)", written),
    ]
}

/// Read one line: `<name> <kind> <what>`.
///
/// - `<name> ping <address> [via <interface>]`
/// - `<name> tcp <address>:<port>` (IPv6 as `[fd00::1]:22`)
/// - `<name> http <address>[:<port>] <host> [<path>] [expect <status>]` (the
///   path is `/` when left out; without `expect`, any 2xx status is up)
/// - `<name> https ...`, the same over HTTPS (F-53); the port is the
///   scheme's own (80, 443) when left out (UI-40)
/// - `<name> dns <server>[:<port>] <name to look up>`
/// - `<name> service <unit>` (`.service` is added when left out)
pub fn parse_check(line: &str) -> Result<Check, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [name, kind, rest @ ..] = words.as_slice() else {
        return Err("write a name, a kind of test (ping, tcp, http, https, dns, service) and what to test, separated by spaces.".into());
    };
    let name = CheckName::parse(name)?;
    let target = match (*kind, rest) {
        ("ping", [address]) => Target::Ping { address: address_to_test(address)?, via: None },
        ("ping", [address, "via", interface]) => {
            if !is_interface_name(interface) {
                return Err(format!("\"{interface}\" is not an interface name like wlx020000000a90."));
            }
            Target::Ping { address: address_to_test(address)?, via: Some(interface.to_string()) }
        }
        ("tcp", [address]) => Target::Tcp { address: socket_to_test(address, None)? },
        ("http" | "https", [address, host]) => web_check(kind, address, host, "/", None)?,
        ("http" | "https", [address, host, "expect", code]) => web_check(kind, address, host, "/", Some(code))?,
        ("http" | "https", [address, host, path]) => web_check(kind, address, host, path, None)?,
        ("http" | "https", [address, host, path, "expect", code]) => web_check(kind, address, host, path, Some(code))?,
        ("dns", [server, name]) => Target::Dns { server: socket_to_test(server, Some(DNS_PORT))?, name: dns_name(name)? },
        ("service", [unit]) => Target::Service { unit: unit_name(unit)? },
        // UI-40: a site named where its address goes (or a whole address of a page).
        ("http" | "https", [site, ..]) if site.parse::<IpAddr>().is_err() && site.parse::<SocketAddr>().is_err() => {
            let host = site.trim_start_matches("https://").trim_start_matches("http://").split(['/', ':']).next().unwrap_or(site);
            return Err(format!(
                "{} names the site's address as well as its name, so no name lookup can move the test: find the address of {host} with the name lookup on the Diagnostics page, then write: <name> {kind} <that address> {host}.",
                kind_words(kind)
            ));
        }
        ("ping" | "tcp" | "http" | "https" | "dns" | "service", _) => {
            return Err(format!("{} is written: {}.", kind_words(kind), shape(kind)))
        }
        _ => return Err(format!("\"{kind}\" is not a kind of test; use ping, tcp, http, https, dns or service.")),
    };
    Ok(Check { name, target })
}

/// A kind of check as a sentence says it: "an HTTPS check".
fn kind_words(kind: &str) -> &'static str {
    match kind {
        "ping" => "A ping check",
        "tcp" => "A TCP check",
        "http" => "An HTTP check",
        "https" => "An HTTPS check",
        "dns" => "A DNS check",
        _ => "A service check",
    }
}

fn shape(kind: &str) -> &'static str {
    match kind {
        "ping" => "<name> ping <address> [via <interface>]",
        "tcp" => "<name> tcp <address>:<port>",
        "http" => "<name> http <address>[:<port>] <host> [<path>] [expect <status>] (port 80 when left out)",
        "https" => "<name> https <address>[:<port>] <host> [<path>] [expect <status>] (port 443 when left out)",
        "dns" => "<name> dns <server> <name to look up>",
        _ => "<name> service <unit>",
    }
}

/// A web check (`http` or `https`): every part read by its own reader.
fn web_check(kind: &str, address: &str, host: &str, path: &str, expect: Option<&str>) -> Result<Target, String> {
    let expect = expect.map(expected_status).transpose()?;
    let tls = kind == "https";
    let port = if tls { HTTPS_PORT } else { HTTP_PORT };
    let (address, host, path) = (socket_to_test(address, Some(port))?, dns_name(host)?, web_path(path)?);
    Ok(Target::Http { address, host, path, expect, tls })
}

/// The status a web check expects: three digits, 100 to 599 (RFC 9110
/// section 15).
fn expected_status(text: &str) -> Result<u16, String> {
    match text.parse::<u16>() {
        Ok(code) if text.len() == 3 && (100..=599).contains(&code) => Ok(code),
        _ => Err(format!("\"{text}\" is not a web status like 204 (three digits, 100 to 599).")),
    }
}

/// An address that can answer a test: not "every address", multicast or
/// the broadcast address.
fn address_to_test(text: &str) -> Result<IpAddr, String> {
    let address: IpAddr =
        text.parse().map_err(|_| format!("\"{text}\" is not an IP address like 1.1.1.1 (names are not allowed here)."))?;
    let broadcast = matches!(address, IpAddr::V4(v4) if v4.is_broadcast());
    if address.is_unspecified() || address.is_multicast() || broadcast {
        return Err(format!("{address} cannot answer a test: it means every address, a group, or everyone."));
    }
    Ok(address)
}

/// `address:port` (or a bare address when a default port is given).
fn socket_to_test(text: &str, default_port: Option<u16>) -> Result<SocketAddr, String> {
    let socket = match (text.parse::<SocketAddr>(), default_port) {
        (Ok(socket), _) => socket,
        (Err(_), Some(port)) => SocketAddr::new(address_to_test(text)?, port),
        (Err(_), None) => return Err(format!("\"{text}\" is not an address and port like 10.77.0.1:53 or [fd00::1]:22.")),
    };
    address_to_test(&socket.ip().to_string())?;
    if socket.port() == 0 {
        return Err(format!("{socket} has port 0, which nothing answers on."));
    }
    Ok(socket)
}

/// A DNS name, read by the one reader of names ([`DomainName`]): labels of
/// letters, digits and `-`, at most 253 in all (RFC 1035); written lower
/// case, without a final dot.
fn dns_name(text: &str) -> Result<String, String> {
    let name = DomainName::parse(text)?;
    if name.as_str().len() > wick_core::job::PROBE_NAME_MOST {
        return Err(format!("{name} is longer than a probe may ask."));
    }
    Ok(name.to_string())
}

/// A web path: starts with `/`, visible characters only, so it can never
/// end the request line or add a header.
fn web_path(text: &str) -> Result<String, String> {
    if !text.starts_with('/') || text.len() > wick_core::job::PROBE_PATH_MOST || !text.chars().all(|c| c.is_ascii_graphic()) {
        return Err(format!("\"{text}\" is not a web path like /health (it starts with /, no spaces)."));
    }
    Ok(text.to_string())
}

/// A systemd service unit: letters, digits, `@`, `.`, `_`, `-`, `:`; never
/// starting with `-`; `.service` added when left out.
fn unit_name(text: &str) -> Result<String, String> {
    let unit = if text.ends_with(".service") { text.to_string() } else { format!("{text}.service") };
    let ok = unit.len() <= UNIT_MOST
        && !unit.starts_with(['-', '.', '@'])
        && unit.chars().all(|c| c.is_ascii_alphanumeric() || "@._-:".contains(c));
    if !ok {
        return Err(format!("\"{text}\" is not a service name like hostapd@wlp3s0 or NetworkManager."));
    }
    Ok(unit)
}

fn check_settings(s: &Settings) -> Vec<Problem> {
    let mut problems = Vec::new();
    let most = usize::try_from(s.tuning.get(&MOST_CHECKS)).unwrap_or(0);
    if s.checks.len() > most {
        problems.push(Problem::about("checks", format!("The list holds {} checks; at most {most} are allowed.", s.checks.len())));
    }
    for (index, check) in s.checks.iter().enumerate() {
        if s.checks[..index].iter().any(|other| other.name == check.name) {
            problems.push(Problem::about("checks", format!("The name {} is used twice; each check needs its own.", check.name)));
        }
    }
    let with_times = s.checks.iter().filter(|c| c.target.has_answer_time()).count();
    let every = u64::try_from(s.tuning.get(&TEST_EVERY)).unwrap_or(1);
    let bytes = drops::bytes_at_fullest(with_times, every, &drops::Rules::from_tuning(&s.tuning));
    let most = s.tuning.get(&drops::HISTORY_MEMORY_MOST).saturating_mul(1024);
    if i64::try_from(bytes).unwrap_or(i64::MAX) > most {
        problems.push(Problem::about(
            drops::HISTORY_MEMORY_MOST.key,
            format!(
                "These checks and numbers would keep up to {} KiB of history when full, more than the {} KiB allowed. Keep fewer checks, less detail, a shorter day history or a longer step.",
                bytes.div_ceil(1024),
                most / 1024
            ),
        ));
    }
    if s.tuning.get(&WAIT_FOR_ANSWER) >= s.tuning.get(&TEST_EVERY) {
        problems.push(Problem::about(
            WAIT_FOR_ANSWER.key,
            "\"Wait for an answer\" must be shorter than \"Test every\", or one test would still wait when the next starts.",
        ));
    }
    problems
}

/// The running tally of every armed check: core's up/down rule, the newest
/// results, each check's answer times ([`Times`]), the numbers a speed drop
/// is judged on ([`Number`], [`drops::WATCHED`]) and the drops seen
/// ([`drops::Events`]), kept in
/// memory by the server's health tick. Pure: the tick hands in the time and
/// the answers. Two clocks come in: `now`, seconds since the server started
/// (when a check is due), and `unix`, seconds since 1970 (what the pages
/// show).
#[derive(Debug, Default)]
pub struct Monitor {
    tracks: Vec<Track>,
    /// The monitor's numbers from the latest armed list (or the defaults).
    rules: drops::Rules,
    /// "Test every" of the latest armed list.
    every: u64,
    /// The watched numbers' histories, in [`drops::WATCHED`]'s order.
    numbers: Vec<Number>,
    /// When (`now`) the watched numbers are next read.
    sample_due: u64,
    events: drops::Events,
    /// When (`now`) the monitor last started the auto check.
    last_auto: Option<u64>,
}

#[derive(Debug)]
struct Track {
    /// The check's line: a check whose line changes starts afresh.
    line: String,
    name: String,
    health: Health,
    /// When the verdict last changed (UTC).
    since: Option<String>,
    history: VecDeque<Sample>,
    /// Seconds since the server started when it is next due.
    due: u64,
    /// The answer times, for every check but a service check.
    times: Option<Times>,
    /// When the current run of failed tests started (seconds since 1970):
    /// an outage starts there, not at the test that turned it down.
    failing_since: Option<u64>,
    /// When the current run of passed tests started: an outage ends there.
    passing_since: Option<u64>,
}

/// One check's answer times: every one for the last hour, and one number a
/// step (a minute) for the last day.
#[derive(Debug)]
pub struct Times {
    /// Every test's answer time in ms; `None`: no good answer.
    pub detail: History,
    /// Each step's p99 in ms; `None`: a test in that step got no good answer.
    pub day: History,
    step: drops::Step,
    /// The sizes the two histories were made with (detail, day).
    kept: (usize, usize),
}

impl Times {
    fn new(kept: (usize, usize)) -> Times {
        Times { detail: History::new(kept.0), day: History::new(kept.1), step: drops::Step::default(), kept }
    }

    /// The same readings in histories of new sizes (the owner changed the
    /// rules): the newest readings that fit are kept.
    fn resized(&self, kept: (usize, usize)) -> Times {
        let mut times = Times::new(kept);
        for s in self.detail.samples() {
            times.detail.push(s.at, s.value);
        }
        for s in self.day.samples() {
            times.day.push(s.at, s.value);
        }
        times
    }
}

/// One watched number's day history, read from the job that measures it
/// ([`wick_core::Metric`]) at the sampler's pace.
#[derive(Debug)]
pub struct Number {
    pub job: String,
    /// The metric's key.
    pub id: String,
    /// Its plain name ("Signal from the network").
    pub plain: String,
    pub unit: drops::Unit,
    /// Which way it is good, from its [`drops::WATCHED`] row.
    pub better: wick_core::history::Better,
    /// `None`: the job could not read it then.
    pub history: History,
    kept: usize,
}

/// A verdict that changed, for the journal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turned {
    pub check: String,
    pub verdict: Verdict,
    pub says: String,
}

impl Monitor {
    pub fn new() -> Monitor {
        Monitor::default()
    }

    /// The armed checks due at `now` (seconds since the server started).
    /// Each is then next due one interval later. Checks no longer armed are
    /// forgotten, and a drop going on for one ends at `unix`.
    pub fn due(&mut self, armed: &Armed, now: u64, unix: u64) -> Vec<Check> {
        self.rules = armed.rules();
        self.every = armed.every_seconds.max(1);
        let kept = (self.rules.detail_kept(self.every), self.rules.day_kept());
        let lines: Vec<String> = armed.checks.iter().map(Check::line).collect();
        for gone in self.tracks.iter().filter(|t| !lines.contains(&t.line)) {
            self.events.end_all(&gone.name, unix);
        }
        self.tracks.retain(|t| lines.contains(&t.line));
        let mut due = Vec::new();
        for check in &armed.checks {
            let line = check.line();
            let track = match self.tracks.iter().position(|t| t.line == line) {
                Some(index) => &mut self.tracks[index],
                None => {
                    let times = check.target.has_answer_time().then(|| Times::new(kept));
                    self.tracks.push(Track {
                        line,
                        name: check.name.to_string(),
                        health: Health::default(),
                        since: None,
                        history: VecDeque::new(),
                        due: now,
                        times,
                        failing_since: None,
                        passing_since: None,
                    });
                    let last = self.tracks.len() - 1;
                    &mut self.tracks[last]
                }
            };
            if let Some(times) = track.times.as_mut().filter(|t| t.kept != kept) {
                *times = times.resized(kept);
            }
            if track.due <= now {
                track.due = now.saturating_add(self.every);
                due.push(check.clone());
            }
        }
        due
    }

    /// Seconds until the next check is due (at least 1).
    pub fn sleep_for(&self, now: u64, every: u64) -> u64 {
        self.tracks.iter().map(|t| t.due.saturating_sub(now)).min().unwrap_or(every).max(1)
    }

    /// Count one result, taken at `unix`. Returns the change of verdict, if
    /// it changed; an outage or a slowdown that starts or ends is kept for
    /// [`Monitor::take_news`].
    pub fn record(&mut self, armed: &Armed, check: &Check, sample: Sample, unix: u64) -> Option<Turned> {
        let line = check.line();
        let Monitor { tracks, events, rules, .. } = self;
        let track = tracks.iter_mut().find(|t| t.line == line)?;
        if sample.passed {
            track.failing_since = None;
            track.passing_since.get_or_insert(unix);
        } else {
            track.passing_since = None;
            track.failing_since.get_or_insert(unix);
        }
        if let Some(times) = &mut track.times {
            add_time(times, &track.name, &sample, unix, rules, events);
        }
        let says = sample.says.clone();
        let at = sample.at.clone();
        let turned = track.health.record(sample.passed, &armed.rule());
        track.history.push_back(sample);
        while track.history.len() > armed.history.max(1) {
            track.history.pop_front();
        }
        let verdict = turned?;
        match verdict {
            Verdict::Down => events.start(drops::Kind::Outage, &track.name, track.failing_since.unwrap_or(unix), &says),
            Verdict::Up => events.end(drops::Kind::Outage, &track.name, track.passing_since.unwrap_or(unix)),
            Verdict::Unknown => {}
        }
        track.since = Some(at);
        Some(Turned { check: check.name.to_string(), verdict, says })
    }

    /// Are the watched numbers due to be read at `now`?
    pub fn sample_due(&self, now: u64) -> bool {
        now >= self.sample_due
    }

    /// Seconds until the watched numbers are next read (at least 1).
    pub fn sample_sleep(&self, now: u64) -> u64 {
        self.sample_due.saturating_sub(now).max(1)
    }

    /// Count the numbers one job measured, read at `now` (since the server
    /// started) and `unix`: each watched one is kept, and a drop of it that
    /// starts or ends is kept for [`Monitor::take_news`]. A number the job
    /// does not measure now (the uplink is a cable) is not kept; one it
    /// could not read counts as a miss.
    pub fn record_numbers(&mut self, rules: &drops::Rules, now: u64, unix: u64, job: &str, metrics: &[wick_core::Metric]) {
        let every = rules.get(&drops::SAMPLE_EVERY).max(1);
        self.sample_due = now.saturating_add(every);
        let kept = rules.numbers_kept();
        let (window, learnt) = (rules.window(every), rules.learnt(every));
        for watched in drops::WATCHED.iter().filter(|w| w.job == job) {
            let found = metrics.iter().find(|m| m.id == watched.metric);
            let read = found.and_then(|m| drops::Unit::of(&m.reading));
            let index = self.numbers.iter().position(|n| n.job == job && n.id == watched.metric);
            let number = match (index, found, read) {
                (Some(index), _, Some(_)) => &mut self.numbers[index],
                (None, Some(metric), Some((Some(unit), _))) => {
                    self.numbers.push(Number {
                        job: job.to_string(),
                        id: metric.id.clone(),
                        plain: metric.plain.clone(),
                        unit,
                        better: watched.better,
                        history: History::new(kept),
                        kept,
                    });
                    let last = self.numbers.len() - 1;
                    &mut self.numbers[last]
                }
                _ => {
                    // Not measured now: no drop of it can go on.
                    self.events.end(watched.kind, &label(job, watched.metric), unix);
                    continue;
                }
            };
            if number.kept != kept {
                number.history = resized(&number.history, kept);
                number.kept = kept;
            }
            number.history.push(unix, read.and_then(|(_, value)| value));
            let what = label(job, watched.metric);
            let Some((recent, usual)) = drops::recent_and_usual(&number.history, window, learnt) else { continue };
            if drops::dropped(watched.kind, recent, usual, rules) {
                let started = first_in_window(&number.history, window, |v| drops::dropped(watched.kind, v, usual, rules)).unwrap_or(unix);
                let says = format!(
                    "{}: most of the last {} min it was {}; usually {}",
                    number.plain,
                    rules.get(&drops::DROP_MINUTES),
                    number.unit.reading(recent).text(),
                    number.unit.reading(usual).text()
                );
                self.events.start(watched.kind, &what, started, &says);
            } else {
                self.events.end(watched.kind, &what, unix);
            }
        }
    }

    /// The drops that started or ended since the last call, for the journal.
    pub fn take_news(&mut self) -> Vec<drops::News> {
        self.events.take_news()
    }

    /// Should the monitor start the auto check at `now` (a drop just
    /// started)? At most once per [`drops::AUTO_CHECK_GAP`]; a yes counts
    /// as a start.
    pub fn auto_check_due(&mut self, now: u64) -> bool {
        let gap = self.rules.get(&drops::AUTO_CHECK_GAP).saturating_mul(60);
        if self.last_auto.is_some_and(|last| now.saturating_sub(last) < gap) {
            return false;
        }
        self.last_auto = Some(now);
        true
    }

    /// Every drop kept, oldest first.
    pub fn events(&self) -> impl Iterator<Item = &drops::Event> {
        self.events.all()
    }

    /// Each check's name and answer times (checks without times left out).
    pub fn answer_times(&self) -> Vec<(&str, &Times)> {
        self.tracks.iter().filter_map(|t| t.times.as_ref().map(|times| (t.name.as_str(), times))).collect()
    }

    /// The watched numbers kept, in [`drops::WATCHED`]'s order of first reading.
    pub fn numbers(&self) -> &[Number] {
        &self.numbers
    }

    /// A watched number's usual value (the middle of what was read), with
    /// its unit, once the monitor has learnt it.
    pub fn usual(&self, job: &str, id: &str) -> Option<wick_core::metric::Reading> {
        let number = self.numbers.iter().find(|n| n.job == job && n.id == id)?;
        let every = self.rules.get(&drops::SAMPLE_EVERY).max(1);
        let summary = number.history.summary(0);
        let usual = summary.p50.filter(|_| summary.read >= self.rules.learnt(every))?;
        Some(number.unit.reading(usual))
    }

    /// The monitor's numbers in use.
    pub fn rules(&self) -> &drops::Rules {
        &self.rules
    }

    /// The bytes the histories take when every one is full, for the checks
    /// kept now ([`drops::bytes_at_fullest`]).
    pub fn bytes_at_fullest(&self) -> usize {
        drops::bytes_at_fullest(self.answer_times().len(), self.every.max(1), &self.rules)
    }

    /// The state file for these armed checks, at `now` (UTC).
    pub fn state(&self, armed: &Armed, now: &str) -> StateFile {
        let checks = armed
            .checks
            .iter()
            .map(|check| {
                let line = check.line();
                let track = self.tracks.iter().find(|t| t.line == line);
                let history: Vec<&Sample> = track.map(|t| t.history.iter().collect()).unwrap_or_default();
                let passed = history.iter().filter(|s| s.passed).count();
                let marks: String = history.iter().rev().take(MARKS_SHOWN).rev().map(|s| if s.passed { '+' } else { '-' }).collect();
                let times = track.and_then(|t| t.times.as_ref());
                CheckState {
                    name: check.name.to_string(),
                    kind: check.target.kind().into(),
                    target: check.target.written(),
                    via: check.target.via().map(String::from),
                    verdict: track.map(|t| t.health.verdict()).unwrap_or_default(),
                    since: track.and_then(|t| t.since.clone()),
                    last: history.last().map(|s| (*s).clone()),
                    passed_percent: (!history.is_empty()).then(|| (passed * 100 / history.len()) as u8),
                    marks,
                    hour: times.map(|t| t.detail.summary(0)).unwrap_or_default(),
                    day: times.map(|t| t.day.summary(0)).unwrap_or_default(),
                    slow: self.events.is_open(drops::Kind::Slowdown, check.name.as_str()),
                    lost_lately: times.and_then(|t| lost_lately(&t.detail, &self.rules).per_mille()),
                    jitter_ms: times.and_then(|t| drops::jitter(&t.detail)),
                }
            })
            .collect();
        StateFile { format: STATE_FORMAT.into(), version: 1, updated: now.into(), checks }
    }
}

/// Add one answer time (or a miss) to a check's histories; when it starts a
/// new step, the step before is closed into the day history and the check
/// is judged.
fn add_time(times: &mut Times, name: &str, sample: &Sample, unix: u64, rules: &drops::Rules, events: &mut drops::Events) {
    let value = match (sample.passed, sample.ms) {
        (true, Some(ms)) => Some(ms),
        (true, None) => return,
        (false, _) => None,
    };
    times.detail.push(unix, value);
    let pace = rules.get(&drops::DAY_PACE).max(1);
    let start = drops::step_start(unix, pace);
    if let Some(closed) = times.step.started.filter(|s| *s != start) {
        times.day.push(closed, times.step.value());
        times.step = drops::Step::default();
        judge_slowdown(times, name, closed, sample.passed, rules, events);
    }
    times.step.started = Some(start);
    if let Some(ms) = value {
        times.step.times.push(ms);
    }
}

/// After a step closed at `at`: is the check slow or lossy, or neither any
/// more? Slow is judged on the answers that came, against their usual p99,
/// once the monitor has learnt it; lossy on the share of tests lost since
/// the last outage ended, against "Lossy when tests lost". A run of
/// failures is an outage's to tell, not a loss (NET-3): while one is going
/// on the slowdown ends, and while the newest test (`latest_passed`) got no
/// answer, loss is not judged at all, so the slowdown neither starts nor
/// ends on it.
fn judge_slowdown(times: &Times, name: &str, at: u64, latest_passed: bool, rules: &drops::Rules, events: &mut drops::Events) {
    let pace = rules.get(&drops::DAY_PACE).max(1);
    let window = rules.window(pace);
    let minutes = rules.get(&drops::DROP_MINUTES);
    let slow =
        drops::recent_and_usual(&times.day, window, rules.learnt(pace)).filter(|(recent, usual)| drops::is_slow(*recent, *usual, rules));
    let outage_over = events.last_ended(drops::Kind::Outage, name).unwrap_or(0);
    let from = lately(&times.detail, rules).max(outage_over);
    let loss = drops::Loss::after(&times.detail, from);
    let outage = events.is_open(drops::Kind::Outage, name);
    let lossy = latest_passed && !outage && loss.is_lossy(rules);
    let mut says = Vec::new();
    let mut started = at;
    if lossy {
        says.push(loss.words(rules));
        let first_lost = times.detail.samples().find(|s| s.at > from && s.value.is_none()).map(|s| s.at);
        started = started.min(first_lost.unwrap_or(at));
    }
    if let Some((recent, usual)) = slow {
        says.push(format!("most of the last {minutes} min, 1 in 100 answers took {recent} ms or more; usually {usual} ms"));
        started = started.min(first_in_window(&times.day, window, |v| drops::is_slow(v, usual, rules)).unwrap_or(at));
    }
    if says.is_empty() {
        if latest_passed || outage {
            events.end(drops::Kind::Slowdown, name, at);
        }
    } else {
        events.start(drops::Kind::Slowdown, name, started, &says.join("; "));
    }
}

/// When "lately" starts for a check's full detail: "A drop lasts at least"
/// before its newest test (all of it, when less is kept).
fn lately(detail: &History, rules: &drops::Rules) -> u64 {
    let newest = detail.latest().map_or(0, |s| s.at);
    newest.saturating_sub(rules.get(&drops::DROP_MINUTES).saturating_mul(60))
}

/// The tests lost lately, for the results file.
fn lost_lately(detail: &History, rules: &drops::Rules) -> drops::Loss {
    drops::Loss::after(detail, lately(detail, rules))
}

/// How a watched number is named in a drop: by its job (`uplink`); the
/// kind of drop says which of the job's numbers it is ([`drops::WATCHED`]
/// holds one number per kind per job), and its words name it plainly.
fn label(job: &str, _metric: &str) -> String {
    job.to_string()
}

/// When the first of the newest `window` readings that passes `test` was taken.
fn first_in_window(history: &History, window: usize, test: impl Fn(u64) -> bool) -> Option<u64> {
    let samples: Vec<_> = history.samples().collect();
    let from = samples.len().saturating_sub(window);
    samples[from..].iter().find(|s| s.value.is_some_and(&test)).map(|s| s.at)
}

/// The same readings in a history of a new size: the newest that fit.
fn resized(history: &History, most: usize) -> History {
    let mut new = History::new(most);
    for s in history.samples() {
        new.push(s.at, s.value);
    }
    new
}

/// `up`, `down`, `unknown`.
pub fn verdict_word(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Up => "up",
        Verdict::Down => "down",
        Verdict::Unknown => "unknown",
    }
}

/// The UTC time now, as the state file writes it. (The page and the tick
/// pass the clock in; this helper is for the tick.)
pub fn utc_now() -> String {
    utc_timestamp(std::time::SystemTime::now())
}

fn draw_page(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut now = vec![Node::anchor("checks"), Node::anchor("history"), Node::heading("Checks now")];
    let armed_lines: Vec<String> = seen.armed.as_ref().map(|a| a.checks.iter().map(Check::line).collect()).unwrap_or_default();
    let wanted: Vec<String> = s.checks.iter().map(Check::line).collect();
    match (&seen.armed, &seen.state) {
        (None, _) if s.checks.is_empty() => now.push(Node::muted("No checks yet. Write some in the form below; the guide has examples.")),
        (None, _) => now.push(Node::row(vec![
            Node::badge("not armed", Status::Warning),
            Node::body("These checks are in the settings but not armed on the router yet: apply them to start testing."),
        ])),
        (Some(_), state) => {
            if armed_lines != wanted {
                now.push(Node::row(vec![
                    Node::badge("differs", Status::Warning),
                    Node::body("The armed list differs from the settings below (someone changed the file by hand?): apply to arm the settings again."),
                ]));
            }
            now.push(state_table(seen.armed.as_ref(), state.as_ref()));
            if let Some(state) = state {
                now.push(Node::muted(format!("Results written {} (UTC) by wickd's health tick.", state.updated)));
            } else {
                now.push(Node::muted("No results yet: wickd's health tick writes them a few seconds after it starts."));
            }
        }
    }
    now.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let rule = vec![
        Node::anchor("recovery"),
        Node::anchor("notify"),
        Node::heading("How up and down are decided"),
        Node::body(format!(
            "A check is down after {} failed tests in a row, and up again after {} passed tests in a row; one missed answer changes nothing. Tests run every {} s and wait {} s for an answer.",
            s.tuning.get(&DOWN_AFTER),
            s.tuning.get(&UP_AFTER),
            s.tuning.get(&TEST_EVERY),
            s.tuning.get(&WAIT_FOR_ANSWER)
        )),
        Node::muted("These checks only watch. Doing something by itself when a check is down (a watchdog: restart the uplink, at most a few times an hour, backing off) is designed but waits for your decision to let wick act without you (architecture O19); a reboot is never done because the internet upstream is down. Until then: when a check is down, open the page it names and apply the change yourself. Sending a notice is later too."),
        Node::link("Load balancing reads these results to stop using a failing uplink", Action::open("load-balancing")),
    ];
    Node::column(vec![Node::card(now), how_it_has_been(s, seen), Node::card(rule)])
}

/// The answer times of each check (p50, p95, p99, missed) for the last hour
/// and the last day, from the results file, with the anchors where wickd
/// draws each check's history and the uplink's (the server fills them from
/// its memory; a page drawn elsewhere shows the numbers alone).
fn how_it_has_been(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("how-it-has-been"), Node::heading("How it has been")];
    let timed: Vec<&CheckState> =
        seen.state.iter().flat_map(|state| state.checks.iter()).filter(|c| c.kind != "service" && seen.armed.is_some()).collect();
    if timed.is_empty() {
        card.push(Node::muted(
            "Answer times appear here once armed checks run (a service check has none: it only says whether a program runs).",
        ));
    } else {
        let ms = wick_core::metric::Reading::Milliseconds;
        let text = |v: Option<u64>| v.map_or_else(|| "-".to_string(), |v| ms(v).text());
        let columns = vec![
            ColumnName::new("check", "name"),
            ColumnName::new("usually", "p50, last hour"),
            ColumnName::new("1 in 20 takes", "p95"),
            ColumnName::new("1 in 100 takes", "p99"),
            ColumnName::new("slowest", "max"),
            ColumnName::new("missed", "tests without a good answer"),
            ColumnName::new("lost lately", "packet loss over the drop window"),
            ColumnName::new("jitter", "mean change between neighbouring answers"),
            ColumnName::new("last day, each minute", "per-step p99 of answers: p50 / max, steps with none"),
        ];
        let rows = timed
            .iter()
            .map(|c| {
                let day = match (c.day.read, c.day.missed) {
                    (0, 0) => "still learning".to_string(),
                    (_, missed) => format!("{} / {}, {missed} missed", text(c.day.p50), text(c.day.highest)),
                };
                vec![
                    Node::body(c.name.clone()),
                    Node::body(text(c.hour.p50)),
                    Node::body(text(c.hour.p95)),
                    Node::body(text(c.hour.p99)),
                    Node::body(text(c.hour.highest)),
                    Node::body(format!("{} of {}", c.hour.missed, c.hour.read + c.hour.missed)),
                    Node::body(c.lost_lately.map_or_else(|| "-".to_string(), |n| Reading::PerMille(n).text())),
                    Node::body(text(c.jitter_ms)),
                    Node::body(day),
                ]
            })
            .collect();
        card.push(Node::Table { columns, rows });
        for c in &timed {
            card.push(Node::body(format!("{}: {}.", c.name, drops::in_words(&c.hour, ms))));
            card.push(Node::anchor(&format!("picture-check-{}", c.name)));
        }
    }
    card.push(Node::anchor("picture-numbers"));
    let get = |p: &Parameter| s.tuning.get(p);
    card.push(Node::body(format!(
        "A check is slow when, for most of {} minutes, the p99 of its answers is {} % of its usual p99 or more and at least {} ms longer, or when, while it is up, {} % of its tests or more got no answer in that time. A speed drop is the uplink's Wi-Fi signal {} dB below its usual strength, or its link rate (the speed the radios agreed) at {} % of usual or below; traffic is never counted, so a quiet evening is no drop. Nothing is judged before {} minutes have been read.",
        get(&drops::DROP_MINUTES),
        get(&drops::SLOWER_PERCENT),
        get(&drops::SLOWER_BY_MS),
        get(&drops::LOSSY_PERCENT),
        get(&drops::SIGNAL_DROP_DB),
        get(&drops::RATE_DROP_PERCENT),
        get(&drops::LEARN_MINUTES)
    )));
    card.push(Node::muted("When a drop starts, wickd runs the auto check (read-only tests of the whole router) and writes what it found in the journal; it changes nothing (architecture A148, O19)."));
    card.push(Node::link("The timeline of drops and the auto check are on the Status page", Action::open("")));
    Node::card(card)
}

fn state_table(armed: Option<&Armed>, state: Option<&StateFile>) -> Node<Action> {
    let columns = vec![
        ColumnName::new("check", "name"),
        ColumnName::new("tests", "probe"),
        ColumnName::new("now", "verdict"),
        ColumnName::new("since", "last change (UTC)"),
        ColumnName::new("last answer", "latency / error"),
        ColumnName::new("newest results", "+ passed, - failed"),
    ];
    let checks = armed.map(|a| a.checks.clone()).unwrap_or_default();
    let rows = checks
        .iter()
        .map(|check| {
            let found = state.and_then(|s| s.checks.iter().find(|c| c.name == check.name.as_str()));
            let verdict = found.map_or(Verdict::Unknown, |c| c.verdict);
            let slow = found.is_some_and(|c| c.slow);
            let status = match verdict {
                Verdict::Up if slow => Status::Warning,
                Verdict::Up => Status::Ok,
                Verdict::Down => Status::Problem,
                Verdict::Unknown => Status::Neutral,
            };
            let last = found.and_then(|c| c.last.as_ref()).map_or("-".to_string(), |s| match s.ms {
                Some(ms) if s.passed => format!("{ms} ms"),
                _ => crate::net::safe_name(&s.says),
            });
            let percent = found.and_then(|c| c.passed_percent).map(|p| format!(" ({p} % passed)")).unwrap_or_default();
            vec![
                Node::body(check.name.to_string()),
                Node::code(format!("{} {}", check.target.kind(), check.target.written())),
                Node::badge(if slow && verdict == Verdict::Up { "up, slow" } else { verdict_word(verdict) }, status),
                Node::muted(found.and_then(|c| c.since.clone()).unwrap_or_else(|| "-".into())),
                Node::body(last),
                Node::code(format!("{}{percent}", found.map_or("", |c| c.marks.as_str()))),
            ]
        })
        .collect();
    Node::Table { columns, rows }
}

/// The concept: this job with its way.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(HealthChecks).way(native::Native).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UI-40: a web check's port is the scheme's own when left out (443 for
    /// https, 80 for http); a site named instead of its address is told where
    /// to find the address; the refusal reads "an HTTPS check".
    #[test]
    fn a_web_check_takes_the_schemes_port_and_says_how_to_find_an_address() {
        let Ok(Check { target: Target::Http { address, tls: true, .. }, .. }) = parse_check("site https 93.184.215.14 example.com") else {
            panic!("an https check with no port parses");
        };
        assert_eq!(address.port(), 443);
        let Ok(Check { target: Target::Http { address, tls: false, .. }, .. }) = parse_check("shop http 10.77.0.5 shop.home.arpa") else {
            panic!("an http check with no port parses");
        };
        assert_eq!(address.port(), 80);
        let named = parse_check("site https example.com").err().unwrap_or_default();
        assert!(named.contains("An HTTPS check") && named.contains("Diagnostics") && named.contains("example.com"), "{named}");
        let url = parse_check("site https https://example.com/").err().unwrap_or_default();
        assert!(url.contains("Diagnostics") && url.contains("example.com"), "{url}");
    }

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(matches!(on_board("checks_armed"), Some(Reading::Count(_))), "{:?}", on_board("checks_armed"));
    }

    /// K-66: on a router where nothing is armed yet, the form sent back
    /// unchanged plans nothing (it planned "Arm 0 health check(s)", a
    /// step for nobody's change).
    #[test]
    fn a_form_sent_back_unchanged_before_anything_was_armed_plans_nothing() {
        let concept = crate::simulated::test_board::adopted(concept());
        let typed: Vec<(String, String)> = concept.fields().into_iter().map(|f| (f.key, f.value)).collect();
        let proposal = concept.propose(&typed);
        assert!(proposal.problems().is_empty(), "{:?}", proposal.problems());
        assert!(proposal.plan().is_empty(), "{:?}", proposal.plan().steps.iter().map(|s| s.says.clone()).collect::<Vec<_>>());
        let one = vec![("checks".to_string(), "gateway ping 10.77.0.1".to_string())];
        assert!(!concept.propose(&one).plan().is_empty(), "a check added is armed");
    }

    #[test]
    fn before_any_result_the_verdicts_are_not_known() {
        let metrics = metrics(&Seen::default());
        for id in
            ["checks_up", "checks_down", "checks_undecided", "slowest_last_answer", "most_lost_lately", "most_jitter", "results_written"]
        {
            assert!(metrics.iter().any(|m| m.id == id && matches!(m.reading, Reading::Unknown(_))), "{id}");
        }
    }

    fn check(line: &str) -> Check {
        parse_check(line).unwrap_or_else(|e| panic!("{line}: {e}"))
    }

    fn says(problems: &[Problem]) -> String {
        problems.iter().map(|p| p.says.as_str()).collect::<Vec<_>>().join(" | ")
    }

    fn armed(lines: &[&str]) -> Armed {
        let s = Settings { checks: lines.iter().map(|l| check(l)).collect(), ..Settings::default() };
        Armed::from_settings(&s)
    }

    fn sample(passed: bool) -> Sample {
        Sample {
            at: "2026-12-01T00:35:58Z".into(),
            passed,
            ms: passed.then_some(3),
            says: if passed { "3 ms" } else { "no answer" }.into(),
        }
    }

    #[test]
    fn every_kind_of_check_reads_back_what_was_written() {
        for line in [
            "internet ping 1.1.1.1",
            "uplink-router ping 192.168.8.1 via wlx020000000a90",
            "ssh tcp 10.77.0.1:22",
            "ssh6 tcp [fd7a:115c:a1e0::10]:22",
            "web http 93.184.215.14:80 example.com /",
            "portal http 172.217.0.0:80 connectivitycheck.gstatic.com /generate_204 expect 204",
            "dns-home dns 10.77.0.1:53 example.com",
            "wifi service hostapd@wlp3s0.service",
        ] {
            assert_eq!(check(line).line(), line);
        }
        assert_eq!(check("wifi service hostapd@wlp3s0").line(), "wifi service hostapd@wlp3s0.service");
        assert_eq!(check("dns-up dns 1.1.1.1 Example.COM.").line(), "dns-up dns 1.1.1.1:53 example.com");
    }

    #[test]
    fn a_line_with_a_hidden_header_or_option_is_refused() {
        for bad in [
            "web http 93.184.215.14:80 example.com /x\u{d}\u{a}Host:evil",
            "web http 93.184.215.14:80 exa_mple.com /",
            "ping ping -c 1.1.1.1",
            "x ping 1.1.1.1 via -I",
            "x service --root=/tmp",
            "x service ../../etc/passwd",
            "Bad ping 1.1.1.1",
            "x ping example.com",
            "x ping 0.0.0.0",
            "x ping 255.255.255.255",
            "x tcp 10.77.0.1:0",
            "x telnet 10.77.0.1:23",
            "w http 1.1.1.1:80 example.com / expect 2xx",
            "w http 1.1.1.1:80 example.com / expect 99",
            "w http 1.1.1.1:80 example.com / expect 204 205",
        ] {
            assert!(parse_check(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_same_name_twice_is_a_problem() {
        let s = Settings { checks: vec![check("a ping 1.1.1.1"), check("a ping 9.9.9.9")], ..Settings::default() };
        assert!(says(&check_settings(&s)).contains("used twice"));
    }

    #[test]
    fn too_many_checks_is_a_problem() {
        let mut s = Settings { checks: vec![check("a ping 1.1.1.1"), check("b ping 9.9.9.9")], ..Settings::default() };
        s.tuning.set(&MOST_CHECKS, 1);
        assert!(says(&check_settings(&s)).contains("at most 1"));
    }

    #[test]
    fn waiting_as_long_as_the_interval_is_a_problem() {
        let mut s = Settings::default();
        s.tuning.set(&WAIT_FOR_ANSWER, 10);
        assert!(says(&check_settings(&s)).contains("must be shorter"));
    }

    #[test]
    fn a_check_is_down_only_after_the_failures_the_rule_asks_for() {
        let armed = armed(&["internet ping 1.1.1.1"]);
        let mut monitor = Monitor::new();
        let due = monitor.due(&armed, 0, 0);
        assert_eq!(due.len(), 1);
        assert_eq!(monitor.record(&armed, &due[0], sample(false), 0), None);
        assert_eq!(monitor.record(&armed, &due[0], sample(false), 0), None);
        let turned = monitor.record(&armed, &due[0], sample(false), 0);
        assert_eq!(turned.map(|t| t.verdict), Some(Verdict::Down), "down after 3 failures in a row by default");
        let state = monitor.state(&armed, "2026-12-01T00:36:28Z");
        assert_eq!((verdict_word(state.checks[0].verdict), state.checks[0].marks.as_str()), ("down", "---"));
        assert_eq!(state.checks[0].passed_percent, Some(0));
    }

    #[test]
    fn a_check_is_due_once_per_interval() {
        let armed = armed(&["internet ping 1.1.1.1"]);
        let mut monitor = Monitor::new();
        assert_eq!(monitor.due(&armed, 100, 100).len(), 1);
        assert!(monitor.due(&armed, 105, 105).is_empty());
        assert_eq!(monitor.sleep_for(105, 10), 5);
        assert_eq!(monitor.due(&armed, 110, 110).len(), 1);
    }

    #[test]
    fn the_history_ring_never_grows_past_its_parameter() {
        let mut armed = armed(&["internet ping 1.1.1.1"]);
        armed.history = 10;
        let mut monitor = Monitor::new();
        let due = monitor.due(&armed, 0, 0);
        for _ in 0..50 {
            monitor.record(&armed, &due[0], sample(true), 0);
        }
        assert_eq!(monitor.state(&armed, "x").checks[0].marks.len(), 10);
    }

    #[test]
    fn a_check_taken_off_the_list_is_forgotten() {
        let mut monitor = Monitor::new();
        let both = armed(&["a ping 1.1.1.1", "b ping 9.9.9.9"]);
        monitor.due(&both, 0, 0);
        let one = armed(&["b ping 9.9.9.9"]);
        monitor.due(&one, 0, 0);
        assert_eq!(monitor.tracks.len(), 1);
    }

    #[test]
    fn the_state_file_names_the_uplink_a_ping_is_bound_to() {
        let armed = armed(&["uplink-router ping 192.168.8.1 via wlx020000000a90"]);
        let state = Monitor::new().state(&armed, "2026-12-01T00:35:58Z");
        assert_eq!(state.checks[0].via.as_deref(), Some("wlx020000000a90"));
        assert_eq!(state.checks[0].verdict, Verdict::Unknown);
        let text = serde_json::to_string(&state).unwrap_or_default();
        assert_eq!(read_state(&text).ok(), Some(state));
    }

    fn timed(ms: Option<u64>) -> Sample {
        Sample { at: "x".into(), passed: ms.is_some(), ms, says: ms.map_or("no answer".into(), |ms| format!("{ms} ms")) }
    }

    /// Feed one check a reading every 10 s from `from` (seconds since 1970)
    /// for `count` readings, each from `answer(n)`.
    fn feed(monitor: &mut Monitor, armed: &Armed, from: u64, count: u64, answer: impl Fn(u64) -> Option<u64>) {
        for n in 0..count {
            let at = from + n * 10;
            for check in monitor.due(armed, at, at) {
                monitor.record(armed, &check, timed(answer(n)), at);
            }
        }
    }

    #[test]
    fn an_outage_runs_from_the_first_failed_test_to_the_first_passed_one() {
        let armed = armed(&["internet ping 1.1.1.1"]);
        let mut monitor = Monitor::new();
        feed(&mut monitor, &armed, 1_000, 3, |_| Some(12));
        feed(&mut monitor, &armed, 1_030, 4, |_| None);
        feed(&mut monitor, &armed, 1_070, 3, |_| Some(12));
        let news = monitor.take_news();
        assert!(matches!(&news[0], drops::News::Started(e) if e.kind == drops::Kind::Outage && e.started == 1_030));
        assert!(matches!(&news[1], drops::News::Ended(e) if e.ended == Some(1_070) && e.lasted(0) == 40));
    }

    #[test]
    fn a_slowdown_is_a_p99_well_above_its_usual_value_for_most_of_the_window() {
        let armed = armed(&["internet ping 1.1.1.1"]);
        let mut monitor = Monitor::new();
        let start = 1_800_000_000; // on the minute
                                   // 40 minutes at about 40 ms, then 6 minutes at 400 ms, then 40 ms again.
        feed(&mut monitor, &armed, start, 240, |n| Some(38 + n % 5));
        assert!(monitor.take_news().is_empty(), "40 calm minutes: nothing to say");
        feed(&mut monitor, &armed, start + 2_400, 36, |_| Some(400));
        let news = monitor.take_news();
        let started = news.iter().find_map(|n| match n {
            drops::News::Started(e) if e.kind == drops::Kind::Slowdown => Some(e.clone()),
            _ => None,
        });
        let started = started.unwrap_or_else(|| panic!("a slowdown: {news:?}"));
        assert_eq!(started.started, start + 2_400, "it started with the first slow minute");
        assert!(started.says.contains("400 ms or more; usually 42 ms"), "{}", started.says);
        assert!(monitor.state(&armed, "x").checks[0].slow);
        feed(&mut monitor, &armed, start + 2_760, 60, |_| Some(40));
        assert!(monitor.take_news().iter().any(|n| matches!(n, drops::News::Ended(e) if e.kind == drops::Kind::Slowdown)));
        let state = monitor.state(&armed, "x");
        assert!(!state.checks[0].slow);
        assert_eq!(state.checks[0].hour.p99, Some(400), "the last hour's p99 shows the slow minutes");
        assert_eq!(state.checks[0].hour.p50, Some(40));
    }

    /// The drops that started in `news`, with their words.
    fn started(news: &[drops::News]) -> Vec<(drops::Kind, String)> {
        news.iter()
            .filter_map(|n| match n {
                drops::News::Started(e) => Some((e.kind, e.says.clone())),
                drops::News::Ended(_) => None,
            })
            .collect()
    }

    /// NET-3: one test in four lost and the rest twenty times slower was
    /// neither slow nor down, because a minute with any lost test was a
    /// miss and most minutes had one.
    #[test]
    fn a_lossy_slow_link_is_judged_slow_from_the_answers_that_came() {
        let armed = armed(&["internet ping 1.1.1.1"]);
        let mut monitor = Monitor::new();
        let start = 1_800_000_000;
        feed(&mut monitor, &armed, start, 240, |_| Some(20));
        assert!(monitor.take_news().is_empty());
        feed(&mut monitor, &armed, start + 2_400, 60, |n| (n % 4 != 0).then_some(400));
        let news = started(&monitor.take_news());
        let slow = news.iter().find(|(kind, _)| *kind == drops::Kind::Slowdown);
        let (_, says) = slow.unwrap_or_else(|| panic!("a slowdown: {news:?}"));
        assert!(says.contains("400 ms or more; usually 20 ms"), "{says}");
        assert!(says.contains("% of the tests got no answer"), "{says}");
        let state = monitor.state(&armed, "x");
        let lost = state.checks[0].lost_lately.unwrap_or(0);
        assert!((230..=270).contains(&lost), "about 250 per mille over the last 5 minutes: {lost}");
    }

    /// NET-3: loss at the usual answer time is a drop of its own words.
    #[test]
    fn a_link_that_loses_tests_but_answers_quickly_is_lossy() {
        let armed = armed(&["internet ping 1.1.1.1"]);
        let mut monitor = Monitor::new();
        let start = 1_800_000_000;
        feed(&mut monitor, &armed, start, 240, |_| Some(20));
        feed(&mut monitor, &armed, start + 2_400, 60, |n| (n % 5 != 0).then_some(20));
        let news = started(&monitor.take_news());
        assert_eq!(news.len(), 1, "{news:?}");
        assert!(news[0].1.starts_with("10 % of the tests got no answer (3 of 30, limit 10 %)"), "{}", news[0].1);
        feed(&mut monitor, &armed, start + 3_000, 60, |_| Some(20));
        assert!(monitor.take_news().iter().any(|n| matches!(n, drops::News::Ended(e) if e.kind == drops::Kind::Slowdown)));
    }

    /// One lost test in thirty, or a whole outage, is not loss: the first
    /// is chance, the second is already an outage.
    #[test]
    fn a_lost_test_now_and_then_or_an_outage_is_not_called_lossy() {
        let armed = armed(&["internet ping 1.1.1.1"]);
        let mut monitor = Monitor::new();
        let start = 1_800_000_000;
        feed(&mut monitor, &armed, start, 300, |n| (n % 30 != 7).then_some(20));
        assert!(monitor.take_news().is_empty(), "one in thirty lost");
        feed(&mut monitor, &armed, start + 3_000, 12, |_| None);
        feed(&mut monitor, &armed, start + 3_120, 60, |_| Some(20));
        let news = started(&monitor.take_news());
        assert_eq!(news.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(), [drops::Kind::Outage], "{news:?}");
    }

    /// NET-17: jitter, read from the answer times already kept.
    #[test]
    fn the_results_say_how_much_answers_jump_from_one_to_the_next() {
        let armed = armed(&["internet ping 1.1.1.1"]);
        let mut monitor = Monitor::new();
        feed(&mut monitor, &armed, 1_800_000_000, 30, |n| Some(if n % 2 == 0 { 20 } else { 60 }));
        let state = monitor.state(&armed, "x");
        assert_eq!(state.checks[0].jitter_ms, Some(40), "20, 60, 20, 60: each answer 40 ms from the one before");
        assert_eq!(state.checks[0].hour.p50, Some(20), "the usual answer alone does not show it");
        let seen = Seen { armed: Some(armed), state: Some(state), ..Seen::default() };
        assert!(metrics(&seen).iter().any(|m| m.id == "most_jitter" && m.reading == Reading::Milliseconds(40)));
    }

    #[test]
    fn one_slow_answer_or_a_fast_home_network_is_no_slowdown() {
        let armed = armed(&["router ping 10.77.0.1"]);
        let mut monitor = Monitor::new();
        feed(&mut monitor, &armed, 6_000_000, 400, |n| {
            Some(if n == 300 {
                900
            } else if n > 330 {
                3
            } else {
                1
            })
        });
        assert!(monitor.take_news().is_empty(), "one spike, then 1 ms becoming 3 ms");
    }

    #[test]
    fn a_service_check_keeps_no_answer_times() {
        let armed = armed(&["wifi service hostapd@wlp3s0"]);
        let mut monitor = Monitor::new();
        let due = monitor.due(&armed, 0, 0);
        monitor.record(&armed, &due[0], sample(true), 0);
        assert!(monitor.answer_times().is_empty());
        assert_eq!(monitor.state(&armed, "x").checks[0].hour, Summary::default());
    }

    fn uplink(signal: Option<i32>, rate: u64) -> Vec<wick_core::Metric> {
        use wick_core::metric::Reading;
        let mut metrics = vec![Metric::new("uplink_addresses", "Addresses on the uplink", "IPv4 addresses", Reading::Count(1))];
        if let Some(dbm) = signal {
            metrics.push(Metric::new("uplink_signal", "Signal from the network", "RSSI", Reading::Dbm(dbm)));
            metrics.push(Metric::new("uplink_rate", "Link rate from the network", "rx bitrate", Reading::BitsPerSecond(rate)));
        }
        metrics
    }

    #[test]
    fn a_speed_drop_is_the_signal_or_link_rate_well_below_usual_never_traffic() {
        let rules = drops::Rules::default();
        let mut monitor = Monitor::new();
        let mut at = 0;
        let mut read = |monitor: &mut Monitor, minutes: u64, signal: i32, rate: u64| {
            for _ in 0..minutes {
                monitor.record_numbers(&rules, at, 1_000_000 + at, "uplink", &uplink(Some(signal), rate));
                at += 60;
            }
        };
        read(&mut monitor, 40, -63, 270_000_000);
        assert!(monitor.take_news().is_empty());
        assert_eq!(monitor.usual("uplink", "uplink_signal"), Some(wick_core::metric::Reading::Dbm(-63)));
        read(&mut monitor, 5, -79, 54_000_000);
        let news = monitor.take_news();
        let started: Vec<(drops::Kind, String)> = news
            .iter()
            .filter_map(|n| match n {
                drops::News::Started(e) => Some((e.kind, e.says.clone())),
                drops::News::Ended(_) => None,
            })
            .collect();
        assert_eq!(started.len(), 2, "{news:?}");
        assert_eq!(started[0].0, drops::Kind::SignalDrop);
        assert!(started[0].1.contains("it was -79 dBm; usually -63 dBm"), "{}", started[0].1);
        assert!(started[1].1.contains("54.0 Mbit/s; usually 270.0 Mbit/s"), "{}", started[1].1);
        read(&mut monitor, 5, -64, 260_000_000);
        assert_eq!(monitor.take_news().len(), 2, "both end");
        assert!(!monitor.sample_due(at - 90) && monitor.sample_due(at), "read once a minute by default");
        assert_eq!(monitor.numbers().len(), 2, "only the watched numbers are kept");
    }

    #[test]
    fn a_cable_uplink_has_no_signal_to_keep_and_ends_a_drop() {
        let rules = drops::Rules::default();
        let mut monitor = Monitor::new();
        monitor.record_numbers(&rules, 0, 0, "uplink", &uplink(None, 0));
        assert!(monitor.numbers().is_empty(), "a cable has no signal to keep");
        let unknown = vec![Metric::new("uplink_signal", "Signal", "RSSI", wick_core::metric::Reading::Unknown("iw".into()))];
        monitor.record_numbers(&rules, 60, 60, "uplink", &unknown);
        assert!(monitor.numbers().is_empty(), "an unknown first reading has no unit to keep it in");
        monitor.record_numbers(&rules, 120, 120, "uplink", &uplink(Some(-63), 1));
        monitor.record_numbers(&rules, 180, 180, "uplink", &unknown);
        assert_eq!(monitor.numbers()[0].history.summary(0).missed, 1, "then it counts as a miss");
    }

    #[test]
    fn the_auto_check_starts_at_most_once_per_gap() {
        let mut monitor = Monitor::new();
        assert!(monitor.auto_check_due(1_000));
        assert!(!monitor.auto_check_due(1_000 + 14 * 60));
        assert!(monitor.auto_check_due(1_000 + 15 * 60));
    }

    #[test]
    fn the_monitors_numbers_travel_in_the_armed_list_and_a_bad_one_is_refused() {
        let mut s = Settings { checks: vec![check("internet ping 1.1.1.1")], ..Settings::default() };
        s.tuning.set(&drops::SLOWER_PERCENT, 500);
        let armed = Armed::from_settings(&s);
        assert_eq!(read_armed(&armed.text()).map(|a| a.rules().get(&drops::SLOWER_PERCENT)), Ok(500));
        let old = armed.text().replace(",\n  \"monitor\": {\n    \"slower_percent\": 500\n  }", "");
        assert!(read_armed(&old).is_ok_and(|a| a.rules() == drops::Rules::default()), "a list from before the monitor: {old}");
        let bad = armed.text().replace("500", "5");
        assert!(read_armed(&bad).is_err_and(|e| e.contains("Slow when answers take")));
    }

    #[test]
    fn settings_whose_histories_would_outgrow_their_budget_are_refused() {
        let lines: Vec<String> = (0..60).map(|n| format!("c{n} ping 192.0.2.{}", n + 1)).collect();
        let mut s = Settings { checks: lines.iter().map(|l| check(l)).collect(), ..Settings::default() };
        s.tuning.set(&MOST_CHECKS, 64);
        assert!(says(&check_settings(&s)).contains("KiB of history"), "60 checks at the defaults");
        s.tuning.set(&drops::DAY_PACE, 300);
        assert!(!says(&check_settings(&s)).contains("KiB of history"), "a five-minute step fits");
    }

    #[test]
    fn an_armed_list_with_a_bad_line_does_not_load() {
        let text = armed(&["internet ping 1.1.1.1"]).text().replace("1.1.1.1", "1.1.1.1 ; rm");
        assert!(read_armed(&text).is_err());
    }
}
