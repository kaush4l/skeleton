//! The system job: the router's own housekeeping.
//!
//! In plain words: this page is about the router itself, not the network.
//! How long it has been switched on and how busy it is; its name; the clock
//! (which time it is, which time zone it lives in, and whether it asked a
//! time server for the right time); what its programs wrote in their diary
//! (the system log) and what wickd changed (its journal); and a button to
//! switch it off and on again.
//!
//! This file is the **job**: settings, form, checks and page. One way does
//! it, in its own file:
//!
//! - [`systemd`]: the tools Ubuntu already runs: `hostnamectl`,
//!   `timedatectl`, the journal (`journalctl`), `systemctl reboot`, and the
//!   kernel's `/proc` files.
//!
//! Expert terms: static host name (`/etc/hostname`, RFC 1123 label); IANA
//! time zone database names (`Europe/Berlin`); time sync over NTP (RFC 5905)
//! through systemd-timesyncd, an SNTP client; the battery clock (RTC); the
//! systemd journal and syslog priorities (RFC 5424); load average.
//!
//! What is read: `/etc/hostname`, `/proc/uptime`, `/proc/loadavg`,
//! `/proc/meminfo`, `timedatectl show`, `timedatectl list-timezones`, the
//! newest lines of the system log, and wickd's own journal of changes.
//!
//! What Apply does: renames the router (`hostnamectl set-hostname`, low
//! impact), changes the time zone or switches time sync on or off
//! (`timedatectl`, high impact: schedules and certificate checks follow the
//! clock), or restarts the router (`systemctl reboot`, high impact, never
//! stored, and with nothing to undo). Undo puts back the name, time zone and
//! time sync the machine had, as read just before. It can also send a copy
//! of the system log to another computer (parity.md 3.3 row 94): one rsyslog drop-in,
//! `/etc/rsyslog.d/60-wick-remote.conf`, checked with `rsyslogd -N1` before
//! rsyslog restarts; high impact, since a wrong address would hand the
//! router's diary to a stranger.
//!
//! The board has no battery for its clock: it starts in 1970 and is right
//! only after time sync. The page says so plainly (docs/standard.md L-08).

pub mod systemd;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, Choice, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::journal::utc_timestamp;
use crate::net::HostName;
use crate::programs::journalctl::{self, Entry};
use crate::programs::proc::{Load, Memory};
use crate::programs::rsyslog::LogServer;
use crate::programs::timedatectl::{self, Clock};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "system",
    title: "System",
    expert: "hostname, time zone and NTP, status, system log, remote syslog, reboot",
    summary: "The router's own housekeeping: its name, the time, how it is feeling, what happened.",
    parameters: &[LOG_LINES, CHANGE_LINES],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/system.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd { card: Some(wick_core::WickdCard::JournalChain), ..wick_core::FromWickd::NOTHING },
};

pub const LOG_LINES: Parameter = Parameter {
    key: "log_lines_shown",
    label: "System log lines shown",
    help: "How many of the newest system log lines the page reads and shows. More is slower to read and longer to scroll.",
    unit: "lines",
    default: 200,
    min: 10,
    max: 1_000,
};

pub const CHANGE_LINES: Parameter = Parameter {
    key: "change_lines_shown",
    label: "Change journal lines shown",
    help: "How many of the newest lines of wickd's own journal of changes the page shows.",
    unit: "lines",
    default: 20,
    min: 1,
    max: 200,
};

/// Where wickd keeps its journal of changes on the board (the default
/// state folder, `/var/lib/wick`).
pub const CHANGE_JOURNAL: &str = "/var/lib/wick/journal.log";

/// A battery-clock reading before this year cannot be a real date: a board
/// without a clock battery starts counting from 1970 at every power-on.
const FIRST_REAL_YEAR: i32 = 2000;

/// The longest time zone name accepted (the IANA names are at most about
/// 30 bytes; `America/Argentina/ComodRivadavia` is 32).
const LONGEST_TIME_ZONE: usize = 64;

/// The most `/`-separated parts in a time zone name
/// (`America/Argentina/Buenos_Aires` has three).
const ZONE_PARTS_MOST: usize = 3;

/// The longest part of a time zone name between two `/`.
const ZONE_PART_MOST: usize = 32;

/// The most time zone names the clock card lists, from the region the
/// router's zone is in (America alone has about 150).
const ZONES_SHOWN: usize = 160;

/// How many hex characters of a journal line's chain hash the page shows.
const CHAIN_SHOWN: usize = 8;

/// The length of a chain hash at the end of a journal line (64 hex).
const CHAIN_HEX: usize = 64;

/// The longest journal line shown (the journal's own limit is 600).
const LONGEST_CHANGE_LINE: usize = 600;

pub struct System;

/// An IANA time zone name, like `Europe/Berlin` or `Etc/UTC`. One to three
/// parts separated by `/`, each starting with a letter and holding only
/// letters, digits, `_`, `+` and `-`. So it can never be a path out of the
/// zone folder (no `.`), never an option (no leading `-`), and never more
/// than one argument. Whether this router knows it is checked against
/// `timedatectl list-timezones`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TimeZone(String);

impl TimeZone {
    pub fn parse(text: &str) -> Result<TimeZone, String> {
        let part_ok = |part: &str| {
            (1..=ZONE_PART_MOST).contains(&part.len())
                && part.starts_with(|c: char| c.is_ascii_alphabetic())
                && part.chars().all(|c| c.is_ascii_alphanumeric() || "_+-".contains(c))
        };
        let parts: Vec<&str> = text.split('/').collect();
        if text.len() > LONGEST_TIME_ZONE || parts.len() > ZONE_PARTS_MOST || !parts.iter().all(|p| part_ok(p)) {
            let shown: String = text.chars().filter(|c| !c.is_control()).take(LONGEST_TIME_ZONE).collect();
            return Err(format!("\"{shown}\" is not a time zone name like Europe/Berlin or Etc/UTC."));
        }
        Ok(TimeZone(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for TimeZone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for TimeZone {
    type Error = String;
    fn try_from(text: String) -> Result<TimeZone, String> {
        TimeZone::parse(&text)
    }
}

impl From<TimeZone> for String {
    fn from(zone: TimeZone) -> String {
        zone.0
    }
}

/// What the owner wants. Stored as `system.json`. A restart is asked for
/// with `reboot`, which is never stored: it is a one-time action, so after
/// the router comes back the form shows it off again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The router's name. `None`: leave it as the machine has it.
    pub hostname: Option<HostName>,
    /// The time zone. `None`: leave it as the machine has it.
    pub time_zone: Option<TimeZone>,
    /// Set the clock from time servers (NTP).
    pub ntp: bool,
    /// Restart the router now. Never written to the settings file.
    #[serde(skip)]
    pub reboot: bool,
    /// Send a copy of the system log here (rsyslog). `None`: keep it on the
    /// router only.
    #[serde(default)]
    pub log_server: Option<LogServer>,
    #[serde(default)]
    pub tuning: Tuning,
}

impl Default for Settings {
    /// Time sync on: Ubuntu's own default, and the only way a board without
    /// a clock battery knows the time.
    fn default() -> Settings {
        Settings { hostname: None, time_zone: None, ntp: true, reboot: false, log_server: None, tuning: Tuning::default() }
    }
}

/// What the machine is doing, as this job sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The first line of `/etc/hostname`, cleaned.
    pub hostname: Option<String>,
    pub clock: Option<Clock>,
    /// Every time zone the machine knows.
    pub zones: Option<Vec<String>>,
    /// Seconds since the router started.
    pub uptime: Option<u64>,
    pub load: Option<Load>,
    pub memory: Option<Memory>,
    /// The newest system log lines, oldest first.
    pub logs: Option<Vec<Entry>>,
    /// The newest lines of wickd's journal of changes, oldest first.
    pub changes: Option<Vec<String>>,
    /// rsyslog is installed (`/etc/rsyslog.conf` is there). `None`: could
    /// not tell.
    pub rsyslog: Option<bool>,
    /// wick's rsyslog drop-in as it is now (`None`: not there).
    pub remote_log: Option<String>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Job for System {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        draw_page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let text = |value: Option<String>| value.unwrap_or_default();
        let mut fields = vec![
            Field::new(
                "hostname",
                "The router's name",
                "static host name (hostnamectl set-hostname)",
                "Letters, digits and -, like home-router. Leave it empty to keep the name the router has.",
                FieldKind::Text { max_len: crate::net::LABEL_MOST },
                text(s.hostname.as_ref().map(HostName::to_string)),
            )
            .empty_keeps(),
            Field::new(
                "time_zone",
                "Time zone",
                "IANA time zone (timedatectl set-timezone)",
                "Where the router lives, like Europe/Berlin or America/New_York, so schedules run at your local hour. Etc/UTC is world time.",
                FieldKind::Text { max_len: LONGEST_TIME_ZONE },
                text(s.time_zone.as_ref().map(TimeZone::to_string)),
            ),
            Field::new(
                "ntp",
                "Set the clock from the internet",
                "NTP time sync (systemd-timesyncd)",
                "Keep this on. The router has no battery clock, so without it the time is wrong after every start.",
                FieldKind::Toggle,
                if s.ntp { "on" } else { "off" },
            ),
            Field::new(
                "log_server",
                "Send the system log to",
                "remote syslog (rsyslog omfwd; RFC 5424, 5426, 6587)",
                "Another computer at home that keeps a copy of every log line, like 192.168.1.20 or nas.home.arpa:514. Empty: the log stays on the router only.",
                FieldKind::Text { max_len: crate::net::NAME_MOST + 8 },
                s.log_server.as_ref().map(LogServer::target).unwrap_or_default(),
            ),
            Field::new(
                "log_protocol",
                "Log server protocol",
                "syslog transport: UDP (RFC 5426) or TCP (RFC 6587)",
                "UDP is what most log servers take; TCP does not lose lines when the network is busy, and rsyslog keeps up to 10000 lines while the server is away.",
                FieldKind::Choice { options: vec![Choice::new("udp", "UDP"), Choice::new("tcp", "TCP")] },
                if s.log_server.as_ref().is_some_and(LogServer::is_tcp) { "tcp" } else { "udp" },
            ),
            Field::new(
                "reboot",
                "Restart the router now",
                "systemctl reboot (never stored)",
                "Switches the router off and on again. Everyone is cut off for about a minute. It is not remembered: after the restart this is off again.",
                FieldKind::Toggle,
                "off",
            ),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        match changes.get("hostname").map(str::trim) {
            None => {}
            Some("") => s.hostname = None,
            Some(text) => match HostName::parse(text) {
                Ok(name) => s.hostname = Some(name),
                Err(why) => problems.push(Problem::about("hostname", why)),
            },
        }
        match changes.get("time_zone").map(str::trim) {
            None => {}
            Some("") => s.time_zone = None,
            Some(text) => match TimeZone::parse(text) {
                Ok(zone) => s.time_zone = Some(zone),
                Err(why) => problems.push(Problem::about("time_zone", why)),
            },
        }
        if let Some(on) = changes.get("ntp") {
            s.ntp = on == "on";
        }
        if let Some(on) = changes.get("reboot") {
            s.reboot = on == "on";
        }
        let tcp = match changes.get("log_protocol") {
            Some(protocol) => protocol == "tcp",
            None => s.log_server.as_ref().is_some_and(LogServer::is_tcp),
        };
        let target = changes.get("log_server").map(str::to_string).or_else(|| s.log_server.as_ref().map(LogServer::target));
        match target.as_deref().map(str::trim) {
            None | Some("") => s.log_server = None,
            Some(text) => match LogServer::parse(text, tcp) {
                Ok(server) => s.log_server = Some(server),
                Err(why) => problems.push(Problem::about("log_server", why)),
            },
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        check_settings(settings, seen)
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(seen)
    }
}

/// The numbers the router measures about itself now: how long it has run,
/// how busy it is, its memory, the problems in its log, and whether its
/// clock was set from a time server. A file that could not be read makes
/// its number not known.
fn metrics(seen: &Seen) -> Vec<Metric> {
    let unread = |what: &str| Reading::Unknown(format!("{what} could not be read"));
    let uptime = seen.uptime.map_or_else(|| unread("/proc/uptime"), Reading::Seconds);
    let busy = seen.load.as_ref().map_or_else(
        || unread("/proc/loadavg"),
        |l| Reading::State { words: format!("{:.2}, {:.2}, {:.2}", l.averages[0], l.averages[1], l.averages[2]), good: None },
    );
    let tasks = seen.load.as_ref().map_or_else(|| unread("/proc/loadavg"), |l| Reading::Count(l.tasks));
    let (free, used) = match &seen.memory {
        Some(m) if m.total_kib > 0 => (
            Reading::Bytes(m.available_kib.saturating_mul(1024)),
            Reading::PerMille(
                u16::try_from((m.total_kib.saturating_sub(m.available_kib).saturating_mul(1000) / m.total_kib).min(1000)).unwrap_or(1000),
            ),
        ),
        _ => (unread("/proc/meminfo"), unread("/proc/meminfo")),
    };
    let problems = seen.logs.as_ref().map_or_else(
        || unread("the journal"),
        |logs| Reading::Count(u64::try_from(logs.iter().filter(|e| e.priority.is_some_and(|p| p <= 3)).count()).unwrap_or(u64::MAX)),
    );
    let clock = seen.clock.as_ref().map_or_else(
        || unread("timedatectl"),
        |c| Reading::State {
            words: if c.synchronized { "set from a time server" } else { "not set from a time server" }.into(),
            good: Some(c.synchronized),
        },
    );
    vec![
        Metric::new("uptime", "Running for", "uptime", uptime),
        Metric::new("busy", "How busy (1, 5 and 15 minutes)", "load average", busy),
        Metric::new("tasks", "Tasks", "processes and threads", tasks),
        Metric::new("memory_free", "Memory programs can still get", "MemAvailable", free),
        Metric::new("memory_used", "Memory in use", "1 - MemAvailable / MemTotal", used),
        Metric::new("log_problems", "Problems in the recent log", "journal entries at priority err or worse", problems),
        Metric::new("clock_set", "Clock", "system clock synchronised (NTP)", clock),
    ]
}

/// The new name, when it differs from the machine's name as read.
pub fn name_change<'a>(s: &'a Settings, seen: &Seen) -> Option<&'a HostName> {
    let wanted = s.hostname.as_ref()?;
    let now = seen.hostname.as_deref()?;
    (wanted.as_str() != now.to_ascii_lowercase()).then_some(wanted)
}

/// The new time zone, when it differs from the machine's as read.
pub fn zone_change<'a>(s: &'a Settings, seen: &Seen) -> Option<&'a TimeZone> {
    let wanted = s.time_zone.as_ref()?;
    let now = seen.clock.as_ref()?;
    (wanted.as_str() != now.time_zone).then_some(wanted)
}

/// The new time-sync switch, when it differs from the machine's as read.
pub fn ntp_change(s: &Settings, seen: &Seen) -> Option<bool> {
    let now = seen.clock.as_ref()?;
    (s.ntp != now.ntp).then_some(s.ntp)
}

fn check_settings(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    if let Some(zone) = zone_change(s, seen) {
        match &seen.zones {
            None => problems.push(Problem::about(
                "time_zone",
                "The list of time zones (timedatectl list-timezones) could not be read, so a new time zone cannot be checked.",
            )),
            Some(zones) if !zones.iter().any(|z| z == zone.as_str()) => problems.push(Problem::about(
                "time_zone",
                format!("{zone} is not a time zone this router knows (timedatectl list-timezones). Write it like Europe/Berlin."),
            )),
            Some(_) => {}
        }
    }
    if s.log_server.is_some() && seen.rsyslog == Some(false) {
        problems
            .push(Problem::about("log_server", "rsyslog is not installed here (apt install rsyslog), so the log cannot be sent anywhere."));
    }
    let others = name_change(s, seen).is_some() || zone_change(s, seen).is_some() || ntp_change(s, seen).is_some();
    if s.reboot && others {
        problems.push(Problem::about(
            "reboot",
            "Restart the router as a change of its own. Nobody could press Keep while it restarts, so the other changes would be undone when it comes back. Apply and keep them first, then restart.",
        ));
    }
    problems
}

/// A line of wickd's journal as the page shows it: a chain hash at its end
/// (` #` and 64 hex) is shortened, control characters become spaces.
pub fn change_line(line: &str) -> String {
    let shown = match line.rsplit_once(" #") {
        Some((head, hash)) if hash.len() == CHAIN_HEX && hash.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()) => {
            format!("{head} #{}", &hash[..CHAIN_SHOWN])
        }
        _ => line.to_string(),
    };
    journalctl::tidy(&shown, LONGEST_CHANGE_LINE)
}

fn draw_page(s: &Settings, seen: &Seen) -> Node<Action> {
    Node::column(vec![
        status_card(seen),
        name_card(s, seen),
        clock_card(seen),
        logs_card(s, seen),
        changes_card(s, seen),
        Node::card(vec![
            Node::anchor("reboot"),
            Node::heading("Restart"),
            Node::body("To switch the router off and on again, turn on \"Restart the router now\" in the form below and read the plan first. Everyone is cut off for about a minute."),
            Node::muted("A restart has no undo: if nobody presses Keep, the router has restarted anyway. wickd writes in its journal that the change was never kept when it starts again."),
        ]),
        Node::card(vec![
            Node::anchor("look"),
            Node::heading("How these pages look"),
            Node::body("The layout (DD-WRT tabs, OpenWrt side menu, or simple) and the colours are picked at the top of every page. Your browser keeps the choice; the router stores nothing for it."),
            Node::muted("Choosing the language of the pages is planned for later."),
        ]),
    ])
}

fn table(rows: Vec<(&str, &str, Node<Action>)>) -> Node<Action> {
    let rows = rows.into_iter().map(|(plain, expert, value)| vec![Node::body(plain), Node::muted(expert), value]).collect();
    let columns = vec![ColumnName::new("what", "setting"), ColumnName::term(), ColumnName::new("now", "value")];
    Node::Table { columns, rows }
}

fn unknown() -> Node<Action> {
    Node::muted("unknown")
}

fn status_card(seen: &Seen) -> Node<Action> {
    let uptime = seen.uptime.map_or_else(unknown, |s| Node::body(duration_words(s)));
    let load = seen.load.as_ref().map_or_else(unknown, |l| {
        Node::body(format!(
            "{:.2}, {:.2}, {:.2} ({} of {} tasks running now)",
            l.averages[0], l.averages[1], l.averages[2], l.running, l.tasks
        ))
    });
    let memory = seen.memory.map_or_else(unknown, |m| {
        let used = m.total_kib.saturating_sub(m.available_kib);
        let percent = used.saturating_mul(100).checked_div(m.total_kib).unwrap_or(0);
        Node::body(format!("{} free of {} ({percent} % in use)", gib(m.available_kib), gib(m.total_kib)))
    });
    let mut card = vec![
        Node::anchor("status"),
        Node::heading("How the router is doing"),
        table(vec![
            ("Switched on for", "uptime", uptime),
            ("How busy", "load average over 1, 5 and 15 minutes", load),
            ("Memory", "MemAvailable of MemTotal", memory),
            ("This program", "wickd --version", Node::code(format!("wickd {}", crate::programs::wickd::version()))),
        ]),
        Node::muted(
            "A load near the number of processor cores means the router is fully busy; much higher means programs wait their turn.",
        ),
        Node::anchor("processes"),
        Node::muted("A list of the programs running (processes) is planned for later."),
        Node::muted(format!("Read from: {}.", seen.source)),
    ];
    for note in &seen.notes {
        card.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    Node::card(card)
}

fn name_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let now = seen.hostname.clone().map_or_else(unknown, Node::code);
    let mut card = vec![
        Node::anchor("name"),
        Node::heading("Its name"),
        table(vec![("Name", "static host name", now)]),
        Node::muted("Devices on the home network may find the router by this name. The address pool never gives it to a device."),
    ];
    if let Some(wanted) = name_change(s, seen) {
        card.push(Node::row(vec![Node::badge("differs", Status::Warning), Node::body(format!("The settings ask for {wanted}."))]));
    }
    Node::card(card)
}

fn clock_card(seen: &Seen) -> Node<Action> {
    let Some(clock) = &seen.clock else {
        return Node::card(vec![
            Node::anchor("clock"),
            Node::heading("The clock"),
            Node::row(vec![Node::badge("unknown", Status::Warning), Node::body("timedatectl could not be asked, so the time is unknown.")]),
        ]);
    };
    let on_off = |on: bool| if on { "on" } else { "off" };
    let synced = if clock.synchronized {
        Node::badge("yes", Status::Ok)
    } else {
        Node::row(vec![Node::badge("not yet", Status::Problem), Node::muted("the time may be wrong right now")])
    };
    let rtc = clock.rtc_time.clone().map_or_else(|| Node::muted("none found"), Node::body);
    let mut card = vec![
        Node::anchor("clock"),
        Node::heading("The clock"),
        table(vec![
            ("Time now", "system clock (UTC and local)", Node::body(clock.time.clone())),
            ("Time zone", "IANA time zone", Node::code(clock.time_zone.clone())),
            ("Set from the internet", "NTP (systemd-timesyncd)", Node::body(on_off(clock.ntp))),
            ("Set right since the start", "NTPSynchronized", synced),
            ("Battery clock", "RTC", rtc),
        ]),
    ];
    let no_battery = clock.rtc_time.as_deref().and_then(timedatectl::year).is_none_or(|year| year < FIRST_REAL_YEAR);
    if no_battery {
        card.push(Node::row(vec![
            Node::badge("no battery clock", Status::Warning),
            Node::body("This board's own clock does not keep the time while it is off: it starts in 1970. The time is only right after the router has reached a time server. Until then, schedules may run at the wrong hour and certificates cannot be checked."),
        ]));
    }
    if !clock.synchronized {
        card.push(Node::row(vec![
            Node::badge("not synchronized", Status::Problem),
            Node::body(if clock.ntp {
                "Time sync is on but has not worked yet: the router may not reach the internet, or no time server answered."
            } else {
                "Time sync is off, so nothing sets this clock. Turn on \"Set the clock from the internet\"."
            }),
        ]));
    }
    if clock.local_rtc {
        card.push(Node::muted("The battery clock keeps local time, not UTC; daylight-saving changes can then move the clock."));
    }
    card.extend(zone_names(seen, &clock.time_zone));
    Node::card(card)
}

/// The names "Time zone" accepts, so nobody has to guess the spelling: the
/// regions every name starts with, and every name in the router's own
/// region (`timedatectl list-timezones`).
fn zone_names(seen: &Seen, now: &str) -> Vec<Node<Action>> {
    let Some(zones) = &seen.zones else { return Vec::new() };
    let mut regions: Vec<&str> = zones.iter().filter_map(|zone| zone.split_once('/').map(|(region, _)| region)).collect();
    regions.dedup();
    let mut nodes =
        vec![Node::muted(format!("\"Time zone\" takes a name this router knows, written Region/City. Regions: {}.", regions.join(", ")))];
    let region = now.split_once('/').map_or(now, |(region, _)| region);
    let nearby: Vec<&str> = zones.iter().map(String::as_str).filter(|zone| zone.starts_with(&format!("{region}/"))).collect();
    if !nearby.is_empty() && region != "Etc" {
        let more = nearby.len().saturating_sub(ZONES_SHOWN);
        let listed = nearby.iter().take(ZONES_SHOWN).copied().collect::<Vec<_>>().join(", ");
        let tail = if more > 0 { format!(" and {more} more") } else { String::new() };
        nodes.push(Node::muted(format!("In {region}: {listed}{tail}.")));
    }
    nodes
}

fn logs_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let limit = usize::try_from(s.tuning.get(&LOG_LINES)).unwrap_or(0);
    let mut card = vec![Node::anchor("logs"), Node::heading("System log, newest first")];
    match &seen.logs {
        None => card.push(Node::muted("The system log could not be read (see below what could not be read).")),
        Some(entries) if entries.is_empty() => card.push(Node::muted("The system log has no lines.")),
        Some(entries) => {
            let columns = vec![
                ColumnName::new("when", "time (UTC)"),
                ColumnName::new("importance", "syslog priority"),
                ColumnName::new("from", "identifier or unit"),
                ColumnName::new("what it said", "MESSAGE"),
            ];
            let rows = entries.iter().rev().take(limit).map(log_row).collect();
            card.push(Node::Table { columns, rows });
        }
    }
    card.push(Node::muted("Kernel messages are here too (from: kernel). A line can carry text from the network, like a name someone tried over SSH: it is shown as text and never acted on."));
    card.push(Node::anchor("remote-log"));
    let sent = seen.remote_log.as_deref().and_then(crate::programs::rsyslog::parse_drop_in);
    card.push(match (sent, seen.rsyslog) {
        (Some(server), _) => {
            Node::row(vec![Node::badge("copied", Status::Ok), Node::body(format!("A copy of every line goes to {server} (rsyslog)."))])
        }
        (None, Some(false)) => Node::muted("rsyslog is not installed, so the log cannot be copied elsewhere (apt install rsyslog)."),
        (None, _) => Node::muted("The log stays on the router only: set \"Send the system log to\" to keep a copy on another computer."),
    });
    Node::card(card)
}

fn log_row(entry: &Entry) -> Vec<Node<Action>> {
    let when = entry
        .at
        .and_then(|at| std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(at)))
        .map_or("-".to_string(), utc_timestamp);
    let importance = match entry.priority {
        Some(p) => {
            let status = match p {
                0..=3 => Status::Problem,
                4 => Status::Warning,
                _ => Status::Neutral,
            };
            Node::badge(journalctl::priority_word(p), status)
        }
        None => Node::muted("-"),
    };
    vec![Node::muted(when), importance, Node::body(entry.source.clone()), Node::body(entry.message.clone())]
}

fn changes_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let limit = usize::try_from(s.tuning.get(&CHANGE_LINES)).unwrap_or(0);
    let mut card = vec![Node::heading("Changes wickd made, newest first")];
    match &seen.changes {
        Some(lines) if !lines.is_empty() => {
            let newest: Vec<String> = lines.iter().rev().take(limit).cloned().collect();
            card.push(Node::code(newest.join("\n")));
        }
        Some(_) => card.push(Node::muted("wickd's journal has no lines yet.")),
        None => card.push(Node::muted(format!(
            "wickd's journal is not at {CHANGE_JOURNAL} (wickd may keep it in another state folder; the overview page shows its newest lines)."
        ))),
    }
    card.push(Node::muted("One line for every apply, step, keep and undo, login and agent call. Each line ends with a link in a chain of hashes (shortened here), so a line taken out or changed later shows."));
    Node::card(card)
}

/// `21 h 3 min`, `3 days 2 h`.
fn duration_words(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86_400, seconds % 86_400 / 3_600, seconds % 3_600 / 60);
    match days {
        0 => format!("{hours} h {minutes} min"),
        1 => format!("1 day {hours} h"),
        _ => format!("{days} days {hours} h"),
    }
}

/// KiB as GiB with one decimal: `14.9 GiB`.
fn gib(kib: u64) -> String {
    let tenths = kib.saturating_mul(10) / (1024 * 1024);
    format!("{}.{} GiB", tenths / 10, tenths % 10)
}

/// What wickd found when it checked its journal's hash chain (the server
/// checks it: the hash function is the server's, BLAKE2b-256).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChainFacts {
    /// Chained lines whose hash followed from the line before.
    pub checked: usize,
    /// Lines written before the chain started.
    pub unchained: usize,
    /// The first line that does not follow, and why (1 = the oldest kept).
    pub broken: Option<(usize, String)>,
    /// The newest line's hash: write it down to notice lines cut off later.
    pub head: String,
    /// How many journal files were read (the put-aside ones and the current).
    pub files: usize,
}

/// The card that says whether wickd's journal is whole (docs/standard.md
/// E-10): drawn here, from what the server found.
pub fn chain_card(facts: Option<&ChainFacts>) -> Node<Action> {
    let mut card = vec![Node::heading("Is the journal whole?")];
    let Some(facts) = facts else {
        card.push(Node::muted("This wickd keeps its journal in memory (tests), so there is no chain to check."));
        return Node::card(card);
    };
    match &facts.broken {
        None => card.push(Node::row(vec![
            Node::badge("whole", Status::Ok),
            Node::body(format!(
                "All {} chained lines in {} file(s) follow from the line before them: none was edited, removed or moved.",
                facts.checked, facts.files
            )),
        ])),
        Some((line, why)) => card.push(Node::row(vec![
            Node::badge("broken", Status::Problem),
            Node::body(format!(
                "Line {line} (counting from the oldest line kept) breaks the chain: {why}. Lines from there on may have been changed."
            )),
        ])),
    }
    if facts.unchained > 0 {
        card.push(Node::muted(format!("{} older lines were written before the chain started.", facts.unchained)));
    }
    card.push(Node::body(format!("Newest hash (the chain's head): {}", facts.head)));
    card.push(Node::muted(
        "Each line ends with a hash of the line before it and itself, so changing any line shows. A chain cannot show lines cut off the end: write the head down now and then, and compare.",
    ));
    Node::card(card)
}

/// The concept: this job with its one way.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(System).way(systemd::Systemd).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(matches!(on_board("uptime"), Some(Reading::Seconds(n)) if n > 0), "{:?}", on_board("uptime"));
        assert!(matches!(on_board("memory_used"), Some(Reading::PerMille(n)) if n > 0 && n < 1000));
        assert!(matches!(on_board("busy"), Some(Reading::State { .. })));
    }

    #[test]
    fn files_nobody_could_read_are_not_known_never_zero() {
        assert!(metrics(&Seen::default()).iter().all(|m| matches!(m.reading, Reading::Unknown(_))));
    }

    fn seen() -> Seen {
        Seen {
            hostname: Some("wick-board".into()),
            clock: timedatectl::parse_show(&crate::programs::fixture("timedatectl.txt")).ok(),
            zones: Some(timedatectl::parse_zones(&crate::programs::fixture("timedatectl-list-timezones.txt"))),
            ..Seen::default()
        }
    }

    fn says(problems: &[Problem]) -> String {
        problems.iter().map(|p| p.says.as_str()).collect::<Vec<_>>().join(" | ")
    }

    fn with_zone(zone: &str) -> Settings {
        Settings { time_zone: TimeZone::parse(zone).ok(), ..Settings::default() }
    }

    #[test]
    fn the_clock_card_lists_the_zones_of_the_routers_own_region() {
        let zones = ["Africa/Abidjan", "America/Los_Angeles", "America/New_York", "Etc/UTC", "Europe/Berlin"];
        let seen = Seen { zones: Some(zones.iter().map(|z| z.to_string()).collect()), ..Seen::default() };
        let text = Node::column(zone_names(&seen, "America/New_York")).labels().join("\n");
        assert!(text.contains("Regions: Africa, America, Etc, Europe."), "{text}");
        assert!(text.contains("In America: America/Los_Angeles, America/New_York."), "{text}");
        let utc = Node::column(zone_names(&seen, "Etc/UTC")).labels().join("\n");
        assert!(!utc.contains("In Etc"), "the Etc names are not places: {utc}");
    }
    #[test]
    fn a_time_zone_the_router_does_not_know_is_a_problem() {
        assert!(says(&check_settings(&with_zone("Mars/Olympus_Mons"), &seen())).contains("not a time zone this router knows"));
        assert!(check_settings(&with_zone("Europe/Berlin"), &seen()).is_empty());
    }

    #[test]
    fn without_the_list_of_time_zones_a_new_one_cannot_be_checked() {
        let blind = Seen { zones: None, ..seen() };
        assert!(says(&check_settings(&with_zone("Europe/Berlin"), &blind)).contains("could not be read"));
        assert!(check_settings(&with_zone("Etc/UTC"), &blind).is_empty(), "keeping the zone needs no list");
    }

    #[test]
    fn a_restart_together_with_other_changes_is_a_problem() {
        let both = Settings { reboot: true, ..with_zone("Europe/Berlin") };
        assert!(says(&check_settings(&both, &seen())).contains("as a change of its own"));
        let alone = Settings { reboot: true, ..with_zone("Etc/UTC") };
        assert!(check_settings(&alone, &seen()).is_empty());
    }

    #[test]
    fn a_time_zone_name_can_never_be_a_path_an_option_or_two_arguments() {
        for bad in ["../../etc/shadow", "-h", "Europe/Berlin now", "Etc/UTC;reboot", "", "/UTC", "A/B/C/D", "Europe/.."] {
            assert!(TimeZone::parse(bad).is_err(), "{bad:?}");
        }
        for good in ["UTC", "Etc/UTC", "Etc/GMT+5", "America/Argentina/Buenos_Aires", "America/Port-au-Prince"] {
            assert!(TimeZone::parse(good).is_ok(), "{good:?}");
        }
    }

    #[test]
    fn a_hand_edited_file_with_a_bad_time_zone_does_not_load() {
        let text = r#"{"hostname": "wick-board", "time_zone": "../../../etc/passwd", "ntp": true}"#;
        assert!(serde_json::from_str::<Settings>(text).is_err());
    }

    #[test]
    fn a_restart_is_never_written_to_the_settings_file() {
        let s = Settings { reboot: true, ..Settings::default() };
        let text = serde_json::to_string(&s).unwrap_or_default();
        assert!(!text.contains("reboot"));
        assert!(serde_json::from_str::<Settings>(&text).is_ok_and(|back| !back.reboot));
    }

    #[test]
    fn a_chain_hash_at_the_end_of_a_journal_line_is_shortened() {
        let hash = "0123456789abcdef".repeat(4);
        assert_eq!(change_line(&format!("2026-12-01T00:35:12Z p-3 kept #{hash}")), "2026-12-01T00:35:12Z p-3 kept #01234567");
        assert_eq!(change_line("2026-12-01T00:35:12Z p-3 kept"), "2026-12-01T00:35:12Z p-3 kept");
        assert_eq!(change_line("x #ABC"), "x #ABC", "not a chain hash: left as it is");
    }

    #[test]
    fn durations_and_sizes_read_plainly() {
        assert_eq!(duration_words(75_816), "21 h 3 min");
        assert_eq!(duration_words(90_000), "1 day 1 h");
        assert_eq!(gib(15_651_824), "14.9 GiB");
    }
}
