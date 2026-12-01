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
//! machine does itself (TCP connect, HTTP status, DNS question), `ping`, and
//! `systemctl show -p ActiveState --value` for programs on the router.
//!
//! Expert terms: connectivity and service monitoring with hysteresis
//! (mwan3track's `up`/`down` counts, watchcat), ICMP echo (RFC 792, RFC
//! 4443), TCP connect, HTTP status (RFC 9110), a DNS query for one A record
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
//! **What is read**: the armed list and the state file. **What Apply does**:
//! writes the armed list (high impact: it decides what the router tests,
//! and where it sends tests, every few seconds); undo puts the old list back.
//! Recovery actions (restart the uplink, reboot) are designed, not built:
//! acting without the owner needs the owner's standing approval (O19), so
//! these checks only watch (docs/manual/health-checks.md, "A watchdog").

pub mod native;

use std::collections::VecDeque;
use std::fmt;
use std::net::{IpAddr, SocketAddr};

use serde::{Deserialize, Serialize};
use wick_core::health::{DOWN_AFTER, UP_AFTER};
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
    parameters: &[TEST_EVERY, WAIT_FOR_ANSWER, DOWN_AFTER, UP_AFTER, HISTORY_KEPT, MOST_CHECKS],
    guide: include_str!("../../../../../docs/manual/health-checks.md"),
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
    /// Ask a web server for a path; up when the status is below 400.
    Http { address: SocketAddr, host: String, path: String },
    /// Ask a name server for a name; up when it answers NOERROR.
    Dns { server: SocketAddr, name: String },
    /// A program on the router, as a systemd unit; up when it is active.
    Service { unit: String },
}

impl Target {
    /// `ping`, `tcp`, `http`, `dns`, `service`.
    pub fn kind(&self) -> &'static str {
        match self {
            Target::Ping { .. } => "ping",
            Target::Tcp { .. } => "tcp",
            Target::Http { .. } => "http",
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
            Target::Http { address, host, path } => format!("{address} {host} {path}"),
            Target::Dns { server, name } => format!("{server} {name}"),
            Target::Service { unit } => unit.clone(),
        }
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
        }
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
            "probes: ping, tcp, http, dns, service",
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
/// how many are up, down or not decided yet, the slowest last answer, and
/// when the results were written. Before the health tick has written any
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
        Metric::new("results_written", "Results written at", "state file timestamp (UTC)", written),
    ]
}

/// Read one line: `<name> <kind> <what>`.
///
/// - `<name> ping <address> [via <interface>]`
/// - `<name> tcp <address>:<port>` (IPv6 as `[fd00::1]:22`)
/// - `<name> http <address>:<port> <host> [<path>]` (the path is `/` when left out)
/// - `<name> dns <server>[:<port>] <name to look up>`
/// - `<name> service <unit>` (`.service` is added when left out)
pub fn parse_check(line: &str) -> Result<Check, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [name, kind, rest @ ..] = words.as_slice() else {
        return Err("write a name, a kind of test (ping, tcp, http, dns, service) and what to test, separated by spaces.".into());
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
        ("http", [address, host]) => Target::Http { address: socket_to_test(address, None)?, host: dns_name(host)?, path: "/".into() },
        ("http", [address, host, path]) => {
            Target::Http { address: socket_to_test(address, None)?, host: dns_name(host)?, path: web_path(path)? }
        }
        ("dns", [server, name]) => Target::Dns { server: socket_to_test(server, Some(DNS_PORT))?, name: dns_name(name)? },
        ("service", [unit]) => Target::Service { unit: unit_name(unit)? },
        ("ping" | "tcp" | "http" | "dns" | "service", _) => return Err(format!("a {kind} check is written: {}.", shape(kind))),
        _ => return Err(format!("\"{kind}\" is not a kind of test; use ping, tcp, http, dns or service.")),
    };
    Ok(Check { name, target })
}

fn shape(kind: &str) -> &'static str {
    match kind {
        "ping" => "<name> ping <address> [via <interface>]",
        "tcp" => "<name> tcp <address>:<port>",
        "http" => "<name> http <address>:<port> <host> [<path>]",
        "dns" => "<name> dns <server> <name to look up>",
        _ => "<name> service <unit>",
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
    if s.tuning.get(&WAIT_FOR_ANSWER) >= s.tuning.get(&TEST_EVERY) {
        problems.push(Problem::about(
            WAIT_FOR_ANSWER.key,
            "\"Wait for an answer\" must be shorter than \"Test every\", or one test would still wait when the next starts.",
        ));
    }
    problems
}

/// The running tally of every armed check: core's up/down rule and the
/// newest results, kept in memory by the server's health tick. Pure: the
/// tick hands in the time and the answers.
#[derive(Debug, Default)]
pub struct Monitor {
    tracks: Vec<Track>,
}

#[derive(Debug)]
struct Track {
    /// The check's line: a check whose line changes starts afresh.
    line: String,
    health: Health,
    /// When the verdict last changed (UTC).
    since: Option<String>,
    history: VecDeque<Sample>,
    /// Seconds since the server started when it is next due.
    due: u64,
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
    /// forgotten.
    pub fn due(&mut self, armed: &Armed, now: u64) -> Vec<Check> {
        let lines: Vec<String> = armed.checks.iter().map(Check::line).collect();
        self.tracks.retain(|t| lines.contains(&t.line));
        let mut due = Vec::new();
        for check in &armed.checks {
            let line = check.line();
            let track = match self.tracks.iter().position(|t| t.line == line) {
                Some(index) => &mut self.tracks[index],
                None => {
                    self.tracks.push(Track { line, health: Health::default(), since: None, history: VecDeque::new(), due: now });
                    let last = self.tracks.len() - 1;
                    &mut self.tracks[last]
                }
            };
            if track.due <= now {
                track.due = now.saturating_add(armed.every_seconds.max(1));
                due.push(check.clone());
            }
        }
        due
    }

    /// Seconds until the next check is due (at least 1).
    pub fn sleep_for(&self, now: u64, every: u64) -> u64 {
        self.tracks.iter().map(|t| t.due.saturating_sub(now)).min().unwrap_or(every).max(1)
    }

    /// Count one result. Returns the change of verdict, if it changed.
    pub fn record(&mut self, armed: &Armed, check: &Check, sample: Sample) -> Option<Turned> {
        let line = check.line();
        let track = self.tracks.iter_mut().find(|t| t.line == line)?;
        let says = sample.says.clone();
        let at = sample.at.clone();
        let turned = track.health.record(sample.passed, &armed.rule());
        track.history.push_back(sample);
        while track.history.len() > armed.history.max(1) {
            track.history.pop_front();
        }
        let verdict = turned?;
        track.since = Some(at);
        Some(Turned { check: check.name.to_string(), verdict, says })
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
                }
            })
            .collect();
        StateFile { format: STATE_FORMAT.into(), version: 1, updated: now.into(), checks }
    }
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
    Node::column(vec![Node::card(now), Node::card(rule)])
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
            let status = match verdict {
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
                Node::badge(verdict_word(verdict), status),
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

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::on_the_board(concept());
        assert!(matches!(on_board("checks_armed"), Some(Reading::Count(_))), "{:?}", on_board("checks_armed"));
    }

    #[test]
    fn before_any_result_the_verdicts_are_not_known() {
        let metrics = metrics(&Seen::default());
        for id in ["checks_up", "checks_down", "checks_undecided", "slowest_last_answer", "results_written"] {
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
        let due = monitor.due(&armed, 0);
        assert_eq!(due.len(), 1);
        assert_eq!(monitor.record(&armed, &due[0], sample(false)), None);
        assert_eq!(monitor.record(&armed, &due[0], sample(false)), None);
        let turned = monitor.record(&armed, &due[0], sample(false));
        assert_eq!(turned.map(|t| t.verdict), Some(Verdict::Down), "down after 3 failures in a row by default");
        let state = monitor.state(&armed, "2026-12-01T00:36:28Z");
        assert_eq!((verdict_word(state.checks[0].verdict), state.checks[0].marks.as_str()), ("down", "---"));
        assert_eq!(state.checks[0].passed_percent, Some(0));
    }

    #[test]
    fn a_check_is_due_once_per_interval() {
        let armed = armed(&["internet ping 1.1.1.1"]);
        let mut monitor = Monitor::new();
        assert_eq!(monitor.due(&armed, 100).len(), 1);
        assert!(monitor.due(&armed, 105).is_empty());
        assert_eq!(monitor.sleep_for(105, 10), 5);
        assert_eq!(monitor.due(&armed, 110).len(), 1);
    }

    #[test]
    fn the_history_ring_never_grows_past_its_parameter() {
        let mut armed = armed(&["internet ping 1.1.1.1"]);
        armed.history = 10;
        let mut monitor = Monitor::new();
        let due = monitor.due(&armed, 0);
        for _ in 0..50 {
            monitor.record(&armed, &due[0], sample(true));
        }
        assert_eq!(monitor.state(&armed, "x").checks[0].marks.len(), 10);
    }

    #[test]
    fn a_check_taken_off_the_list_is_forgotten() {
        let mut monitor = Monitor::new();
        let both = armed(&["a ping 1.1.1.1", "b ping 9.9.9.9"]);
        monitor.due(&both, 0);
        let one = armed(&["b ping 9.9.9.9"]);
        monitor.due(&one, 0);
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

    #[test]
    fn an_armed_list_with_a_bad_line_does_not_load() {
        let text = armed(&["internet ping 1.1.1.1"]).text().replace("1.1.1.1", "1.1.1.1 ; rm");
        assert!(read_armed(&text).is_err());
    }
}
