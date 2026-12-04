//! The schedules job: changes that happen by the clock.
//!
//! In plain words: some things should happen at set times. Hide the Wi-Fi
//! at 23:00 and show it again at 07:00; restart the router on Sunday at
//! 04:00. You write each one down once, as a line in a timetable: a name,
//! which days, what time (or from when to when), which page, and which
//! setting to change. When you press Apply, you see what each line would do
//! and approve it, once. After that, at the right time, the router makes the
//! change by itself, exactly the way you would make it on that page, and
//! writes it in the journal.
//!
//! This file is the **job**: the timetable's grammar, its checks, the page
//! and the rules every way shares (when a line is due). Two ways arm it,
//! each in its own file:
//!
//! - [`systemd_timers`]: one systemd timer per line. systemd keeps the time,
//!   so a timer still fires after wickd restarts; when it fires it only
//!   leaves a note (a "due file") that wickd picks up on its next tick.
//! - [`wickd_clock`]: wickd's own clock follows the timetable file. Nothing
//!   to install, but nothing happens while wickd is not running.
//!
//! Expert terms: timed actions (cron in DD-WRT and OpenWrt, wifischedule,
//! watchcat's periodic reboot), systemd calendar timers (`OnCalendar=`),
//! local wall-clock time with daylight saving (docs/standard.md N-08), a
//! clock with no battery (L-08).
//!
//! **What a line may do.** Nothing typed here ever reaches a shell or a
//! crontab (P-01). A line names a built job and the same `key=value` pairs
//! that job's form takes; every part has a strict grammar ([`parse_entry`]),
//! so a value can never carry a space, a quote or a second command. When the
//! time comes, wickd proposes those pairs to that job through the same
//! propose -> check -> plan -> apply path as the owner (server side, not in
//! this file), and runs the plan only if it is the plan the owner approved
//! when the line was made; otherwise it does nothing and says so (D-07).
//! Four jobs can never be scheduled: this one, backup, admin access and
//! software (see [`NOT_SCHEDULABLE`]).
//!
//! **What is read**: the timetable file wickd follows ([`TIMETABLE`]), the
//! router's local time and whether it is synced (to show "next at ..."), and,
//! for the systemd way, its timer and service files and which timers run.
//!
//! **What Apply does**: writes the timetable file, and for the systemd way
//! the timer and service files, then reloads systemd and starts or stops the
//! timers. Every step is high impact: it arms changes that run when nobody
//! watches. Undo puts every file back and starts or stops the timers again.

pub mod systemd_timers;
pub mod wickd_clock;

use std::fmt;

use serde::{Deserialize, Serialize};
use wick_core::{
    Action, Answer, Answers, Changes, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning,
};

use crate::clock::{Days, TimeOfDay, DAY_WORDS, MINUTES_PER_DAY};
use crate::programs::{date, timedatectl};

pub const ABOUT: wick_core::About = wick_core::About {
    id: "schedules",
    title: "Schedules",
    expert: "timed changes: systemd calendar timers or wickd's own clock (cron, wifischedule, periodic reboot)",
    summary: "Do something at set times (Wi-Fi hidden at night, a restart on Sunday at 4), as a change you approved once.",
    parameters: &[MOST_ENTRIES, MOST_SETTINGS],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/schedules.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd {
        card: Some(wick_core::WickdCard::TimetableApprovals),
        after_keep: wick_core::AfterKeep::StoreTimetableApprovals,
        ..wick_core::FromWickd::NOTHING
    },
};

pub const MOST_ENTRIES: Parameter = Parameter {
    key: "most_entries",
    label: "Most timetable entries",
    help:
        "How many lines the timetable may hold. Each line is a change that runs when nobody watches, so keep the list short enough to read.",
    unit: "entries",
    default: 32,
    min: 1,
    max: 256,
};

pub const MOST_SETTINGS: Parameter = Parameter {
    key: "most_settings_per_entry",
    label: "Most settings per entry",
    help: "How many key=value pairs one line may change at once.",
    unit: "settings",
    default: 8,
    min: 1,
    max: 32,
};

/// The file wickd follows, written by both ways: `{"entries": ["<line>", ...]}`.
/// wickd reads it on its tick to know which lines are armed (and, for the
/// wickd-clock way, when they are due).
pub const TIMETABLE: &str = "/var/lib/wick/schedules/timetable.json";

/// Jobs a line may never name, and why. A schedule runs when nobody
/// watches, so it may not change the things that decide who may change the
/// router, replace every setting at once, or install software.
pub const NOT_SCHEDULABLE: &[(&str, &str)] = &[
    ("schedules", "a schedule cannot change the schedules themselves"),
    ("backup", "restoring a backup replaces every job's settings, which must never happen when nobody watches"),
    ("admin-access", "who may change the router is never changed by the clock"),
    ("software", "an upgrade is never automatic: each one is a plan the owner reads"),
];

/// The longest name of a line: `[a-z0-9][a-z0-9-]{0,31}`.
const NAME_MOST: usize = 32;
/// The longest key or value in a line.
const WORD_MOST: usize = 64;
/// The longest job id a line may name (the ids in `GLOSSARY.md` are shorter).
const JOB_ID_MOST: usize = 64;
/// What a window's second unit and due file add to the name.
pub const END_SUFFIX: &str = "-end";
/// Local times that daylight saving can skip or repeat in most zones
/// (01:00 to 02:59): the page warns about them.
const DAYLIGHT_SAVING_HOURS: std::ops::Range<u16> = 60..180;

pub struct Schedules;

/// What the owner wants. Stored as `schedules.json`; each entry is stored
/// as its line, so a hand-edited file goes through the same grammar.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default)]
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub tuning: Tuning,
}

/// What the machine is doing, as this job sees it. Both ways fill it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The lines armed now, from the timetable file. `None`: no file.
    pub armed: Option<Vec<Entry>>,
    /// The router's local weekday (1 = Monday) and minute, if read.
    pub now: Option<(u8, u16)>,
    /// Whether the clock is synced with internet time, if read.
    pub synced: Option<bool>,
    pub source: String,
    pub notes: Vec<String>,
}

/// One line of the timetable. Every part is a checked type or a word that
/// passed a strict grammar, so a line can only ever say what it says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Entry {
    pub name: EntryName,
    pub days: Days,
    pub start: TimeOfDay,
    /// The end of a window; `None` for a one-shot entry.
    pub end: Option<TimeOfDay>,
    /// The job the line changes: a job id, `wireless-network`.
    pub job: String,
    pub settings: Vec<Setting>,
}

/// One `key=value[/end value]` pair of a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    /// A field key of the job: `hidden`.
    pub key: String,
    /// The value at the start: `on`.
    pub start: String,
    /// The value at the end of a window: `off`.
    pub end: Option<String>,
}

/// Which end of a line is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Start,
    End,
}

/// The name of a line: `[a-z0-9][a-z0-9-]{0,31}`, not ending in `-end`
/// (a window's second timer and note use that suffix). It becomes part of
/// a unit name and a file name, so nothing else is allowed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EntryName(String);

impl EntryName {
    pub fn parse(text: &str) -> Result<EntryName, String> {
        let shape = text.len() <= NAME_MOST
            && text.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !shape {
            return Err(format!(
                "\"{}\" is not a name for a line: use small letters, digits and -, up to {NAME_MOST}, starting with a letter or digit.",
                shown(text)
            ));
        }
        if text.ends_with(END_SUFFIX) {
            return Err(format!("\"{text}\" ends in {END_SUFFIX}, which is kept for the end of a window; choose another name."));
        }
        Ok(EntryName(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for EntryName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Entry {
    /// The line in its one canonical spelling. wickd approves lines by this
    /// text, so two spellings of the same line are the same line.
    pub fn line(&self) -> String {
        let when = match self.end {
            Some(end) => format!("{}-{end}", self.start),
            None => self.start.to_string(),
        };
        let pairs = self.settings.iter().map(|s| match &s.end {
            Some(end) => format!("{}={}/{end}", s.key, s.start),
            None => format!("{}={}", s.key, s.start),
        });
        let mut words = vec![self.name.to_string(), self.days.to_string(), when, self.job.clone()];
        words.extend(pairs);
        words.join(" ")
    }

    /// The `key = value` pairs to propose to the job at the start or the end
    /// of the line, exactly as its form would send them.
    pub fn typed(&self, edge: Edge) -> Vec<(String, String)> {
        self.settings
            .iter()
            .filter_map(|s| match edge {
                Edge::Start => Some((s.key.clone(), s.start.clone())),
                Edge::End => s.end.clone().map(|end| (s.key.clone(), end)),
            })
            .collect()
    }

    /// The days the end fires on: the same days when the end is later than
    /// the start, the next days when the window crosses midnight.
    pub fn end_days(&self) -> Days {
        match self.end {
            Some(end) if end <= self.start => self.days.next_days(),
            _ => self.days,
        }
    }

    /// When, in plain words: "every day from 23:00 to 07:00 the next day".
    pub fn when_words(&self) -> String {
        match self.end {
            None => format!("{} at {}", self.days.words(), self.start),
            Some(end) if end <= self.start => format!("{} from {} to {end} the next day", self.days.words(), self.start),
            Some(end) => format!("{} from {} to {end}", self.days.words(), self.start),
        }
    }

    /// What it changes, in plain words: "hidden: on, then off at the end".
    pub fn change_words(&self) -> String {
        let one = |s: &Setting| match &s.end {
            Some(end) => format!("{}: {}, then {end} at the end", s.key, s.start),
            None => format!("{}: {}", s.key, s.start),
        };
        self.settings.iter().map(one).collect::<Vec<_>>().join("; ")
    }
}

impl TryFrom<String> for Entry {
    type Error = String;
    fn try_from(text: String) -> Result<Entry, String> {
        parse_entry(&text)
    }
}

impl From<Entry> for String {
    fn from(entry: Entry) -> String {
        entry.line()
    }
}

/// Read one line:
/// `<name> <days> <HH:MM>[-<HH:MM>] <job-id> <key>=<value>[/<end value>] ...`.
///
/// Strict: every word has its own grammar, a window needs an end value for
/// every key, a one-shot line may not have any, and a key may appear once.
/// Whether the job exists and may be scheduled is checked later, against
/// the jobs this program has ([`Job::check`]).
pub fn parse_entry(line: &str) -> Result<Entry, String> {
    if line.chars().any(char::is_control) {
        return Err("a line cannot hold a line break or any other control character.".into());
    }
    let words: Vec<&str> = line.split_whitespace().collect();
    let [name, days, when, job, pairs @ ..] = words.as_slice() else {
        return Err("write a name, the days, the time, a job and at least one key=value, separated by spaces.".into());
    };
    if pairs.is_empty() {
        return Err("say what to change: at least one key=value after the job.".into());
    }
    let name = EntryName::parse(name)?;
    let days = Days::parse(days)?;
    let (start, end) = match when.split_once('-') {
        Some((start, end)) => (TimeOfDay::parse(start)?, Some(TimeOfDay::parse(end)?)),
        None => (TimeOfDay::parse(when)?, None),
    };
    if !is_job_id(job) {
        return Err(format!("\"{}\" is not a job id like wireless-network.", shown(job)));
    }
    let mut settings: Vec<Setting> = Vec::new();
    for pair in pairs {
        let setting = parse_setting(pair)?;
        if settings.iter().any(|s| s.key == setting.key) {
            return Err(format!("{} is changed twice in one line.", setting.key));
        }
        match (end, &setting.end) {
            (Some(_), None) => {
                return Err(format!(
                    "{} needs a value for the end of the window too, like {}={}/off.",
                    setting.key, setting.key, setting.start
                ))
            }
            (None, Some(_)) => {
                return Err(format!("{} has an end value, but the line has no end time: write a window like 23:00-07:00.", setting.key))
            }
            _ => {}
        }
        settings.push(setting);
    }
    Ok(Entry { name, days, start, end, job: job.to_string(), settings })
}

/// `key=value` or `key=value/end`: key `[a-z0-9_]{1,64}`, values
/// `[A-Za-z0-9._:-]{1,64}`. No space, quote, slash (but the one between the
/// two values), `$` or `;` can get through.
fn parse_setting(pair: &str) -> Result<Setting, String> {
    let wrong = || format!("\"{}\" is not key=value (or key=value/value for a window).", shown(pair));
    let (key, values) = pair.split_once('=').ok_or_else(wrong)?;
    let key_ok = (1..=WORD_MOST).contains(&key.len()) && key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !key_ok {
        return Err(format!("\"{}\" is not a setting key (small letters, digits and _).", shown(key)));
    }
    let (start, end) = match values.split_once('/') {
        Some((start, end)) => (start, Some(end)),
        None => (values, None),
    };
    for value in std::iter::once(start).chain(end) {
        if !is_value(value) {
            return Err(format!(
                "\"{}\" is not a value a timetable may set: letters, digits and . _ : - only, up to {WORD_MOST}.",
                shown(value)
            ));
        }
    }
    Ok(Setting { key: key.to_string(), start: start.to_string(), end: end.map(str::to_string) })
}

fn is_value(value: &str) -> bool {
    (1..=WORD_MOST).contains(&value.len()) && value.chars().all(|c| c.is_ascii_alphanumeric() || "._:-".contains(c))
}

fn is_job_id(id: &str) -> bool {
    (1..=JOB_ID_MOST).contains(&id.len())
        && !id.starts_with('-')
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A word typed by someone, cut and cleaned so a problem can repeat it.
fn shown(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(WORD_MOST).collect()
}

/// The lines due at this local weekday (1 = Monday) and minute (0 to 1439),
/// and which end of each: a start fires on the line's days; the end of a
/// window fires the same day, or the next day when it crosses midnight.
pub fn due(entries: &[Entry], weekday: u8, minute: u16) -> Vec<(Entry, Edge)> {
    let mut due = Vec::new();
    for entry in entries {
        if entry.start.minute() == minute && entry.days.has(weekday) {
            due.push((entry.clone(), Edge::Start));
        }
        if let Some(end) = entry.end {
            if end.minute() == minute && entry.end_days().has(weekday) {
                due.push((entry.clone(), Edge::End));
            }
        }
    }
    due
}

/// From a local weekday and minute, how long until this line next starts:
/// `(weekday, minute, minutes from now)`. Now itself counts as "now".
pub fn next_start(entry: &Entry, weekday: u8, minute: u16) -> Option<(u8, u16, u32)> {
    next_on(entry.days, entry.start, weekday, minute)
}

/// The same, for the end of a window.
pub fn next_end(entry: &Entry, weekday: u8, minute: u16) -> Option<(u8, u16, u32)> {
    next_on(entry.end_days(), entry.end?, weekday, minute)
}

fn next_on(days: Days, at: TimeOfDay, weekday: u8, minute: u16) -> Option<(u8, u16, u32)> {
    if !(1..=7).contains(&weekday) || minute >= MINUTES_PER_DAY {
        return None;
    }
    (0..8u32).find_map(|ahead| {
        let day = ((u32::from(weekday) - 1 + ahead) % 7 + 1) as u8;
        let later_today = ahead > 0 || at.minute() >= minute;
        (days.has(day) && later_today).then(|| {
            let minutes = ahead * u32::from(MINUTES_PER_DAY) + u32::from(at.minute()) - u32::from(minute);
            (day, at.minute(), minutes)
        })
    })
}

/// The timetable file as both ways write it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TimetableFile {
    entries: Vec<String>,
}

/// The timetable file's text for these entries.
pub fn timetable_text(entries: &[Entry]) -> String {
    let file = TimetableFile { entries: entries.iter().map(Entry::line).collect() };
    serde_json::to_string_pretty(&file).unwrap_or_default() + "\n"
}

/// Read the timetable file: every line through [`parse_entry`]. One bad
/// line refuses the whole file, saying which.
pub fn read_timetable(text: &str) -> Result<Vec<Entry>, String> {
    let file: TimetableFile = serde_json::from_str(text).map_err(|e| format!("The timetable file is not what wickd writes: {e}."))?;
    file.entries
        .iter()
        .enumerate()
        .map(|(number, line)| parse_entry(line).map_err(|why| format!("Timetable line {}: {why}", number + 1)))
        .collect()
}

/// What both ways read the same way: the timetable, the local time, the
/// clock's sync state.
fn see_common(answers: &Answers, seen: &mut Seen) {
    match answers.get(&wick_core::Look::file(TIMETABLE)) {
        Some(Answer::Text(text)) => match read_timetable(text) {
            Ok(entries) => seen.armed = Some(entries),
            Err(why) => seen.notes.push(why),
        },
        Some(Answer::Failed(why)) => seen.notes.push(format!("The timetable file could not be read: {why}")),
        _ => {}
    }
    seen.now = answers.text(&date::local_time()).and_then(date::parse_local_time);
    seen.synced = answers.text(&timedatectl::show()).map(|text| timedatectl::parse_show(text).is_ok_and(|c| c.is_set()));
}

impl Job for Schedules {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        draw_page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let most = usize::try_from(s.tuning.get(&MOST_ENTRIES)).unwrap_or(0);
        let lines: Vec<String> = s.entries.iter().map(Entry::line).collect();
        let mut fields = vec![Field::new(
            "entries",
            "Timetable",
            "timed changes: <name> <days> <HH:MM>[-<HH:MM>] <job> <key>=<value>[/<end value>]",
            "One change per line: a name, the days (daily, weekdays, weekends or mon,tue,...), a time or a window like 23:00-07:00, the page's job id, and the settings to change, as that page's form keys. A window needs the value to put back at its end after a /.",
            FieldKind::Lines { example: "wifi-off daily 23:00-07:00 wireless-network on=off/on".into(), max_lines: most },
            lines.join("\n"),
        )
        // The last word takes the rest of a line, so a line with several
        // changes still fits.
        .rows(&["name", "days", "time (HH:MM or HH:MM-HH:MM)", "page (job)", "change (key=value/end value)"])];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(lines) = changes.get("entries") {
            s.entries.clear();
            for (number, line) in lines.lines().enumerate() {
                match parse_entry(line) {
                    Ok(entry) => s.entries.push(entry),
                    Err(why) => problems.push(Problem::about("entries", format!("Line {}: {why}", number + 1))),
                }
            }
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, _seen: &Seen) -> Vec<Problem> {
        let built: Vec<&'static str> = crate::registry::built().iter().map(|c| c.about().id).collect();
        check_settings(settings, &built)
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        let mut problems = settings.tuning.check(ABOUT.parameters);
        problems.extend(check_sizes(settings));
        problems
    }

    fn metrics(&self, settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(settings, seen)
    }
}

/// The numbers schedules measure now: the lines in the timetable and how
/// many are armed on the machine, when the next one starts, and whether
/// the clock they run by is right. Without the router's clock, the next
/// start is not known.
fn metrics(s: &Settings, seen: &Seen) -> Vec<Metric> {
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    let armed = seen.armed.as_deref().unwrap_or_default();
    let next = match seen.now {
        None => Reading::Unknown("the router's clock could not be read".into()),
        Some((weekday, minute)) => {
            match armed.iter().filter_map(|e| next_start(e, weekday, minute).map(|n| (n.2, e))).min_by_key(|(m, _)| *m) {
                Some((minutes, entry)) => Reading::State { words: format!("{} in {minutes} min", entry.name), good: None },
                None => Reading::State { words: "nothing armed".into(), good: None },
            }
        }
    };
    let clock = match seen.synced {
        Some(synced) => Reading::State {
            words: if synced { "set from a time server" } else { "not set from a time server" }.into(),
            good: Some(synced),
        },
        None => Reading::Unknown("timedatectl could not be read".into()),
    };
    vec![
        Metric::new("timetable_lines", "Lines in the timetable", "schedule entries (settings)", count(s.entries.len())),
        Metric::new("lines_armed", "Lines armed", "entries in the timetable file wickd runs", count(armed.len())),
        Metric::new("next_start", "Next to start", "next scheduled change (local time)", next),
        Metric::new("clock_for_schedules", "The clock they run by", "system clock synchronised (NTP)", clock),
    ]
}

/// The rules for every way: sizes, unique names, a real window, and a job
/// that is built and may be scheduled. `built` is the ids of the jobs this
/// program has (passed in, so the rule is tested with plain values).
fn check_settings(s: &Settings, built: &[&str]) -> Vec<Problem> {
    let problem = |says: String| Problem::about("entries", says);
    let mut problems = check_sizes(s);
    for (index, entry) in s.entries.iter().enumerate() {
        let name = &entry.name;
        if s.entries[..index].iter().any(|other| &other.name == name) {
            problems.push(problem(format!("The name {name} is used by two lines; each line needs its own name.")));
        }
        if entry.end.is_some_and(|end| end == entry.start) {
            problems.push(problem(format!("{name}: the window ends at the moment it starts; give it a different end time.")));
        }
        if let Some((_, why)) = NOT_SCHEDULABLE.iter().find(|(id, _)| *id == entry.job) {
            problems.push(problem(format!("{name}: {} cannot be scheduled: {why}.", entry.job)));
        } else if !built.contains(&entry.job.as_str()) {
            let known = crate::registry::PLANNED.iter().any(|a| a.id == entry.job);
            problems.push(problem(if known {
                format!("{name}: {} is planned but not built yet, so there is nothing to change at a set time.", entry.job)
            } else {
                format!("{name}: there is no job called {}.", entry.job)
            }));
        }
    }
    problems
}

/// The limits the parameters set; also checked on a hand-edited file.
fn check_sizes(s: &Settings) -> Vec<Problem> {
    let mut problems = Vec::new();
    let most_entries = usize::try_from(s.tuning.get(&MOST_ENTRIES)).unwrap_or(0);
    if s.entries.len() > most_entries {
        problems.push(Problem::about(
            "entries",
            format!("The timetable has {} lines; at most {most_entries} are allowed (\"{}\").", s.entries.len(), MOST_ENTRIES.label),
        ));
    }
    let most_settings = usize::try_from(s.tuning.get(&MOST_SETTINGS)).unwrap_or(0);
    for entry in s.entries.iter().filter(|e| e.settings.len() > most_settings) {
        problems.push(Problem::about(
            "entries",
            format!(
                "{} changes {} settings; at most {most_settings} are allowed (\"{}\").",
                entry.name,
                entry.settings.len(),
                MOST_SETTINGS.label
            ),
        ));
    }
    problems
}

/// "in 22 h 25 min (Tuesday 23:00)", from minutes ahead.
fn in_words((day, minute, ahead): (u8, u16, u32)) -> String {
    let when = format!(
        "{} {}",
        DAY_WORDS[usize::from(day.clamp(1, 7) - 1)],
        TimeOfDay::from_minute(minute % MINUTES_PER_DAY).unwrap_or(TimeOfDay::MIDNIGHT)
    );
    match (ahead / 60, ahead % 60) {
        (0, 0) => format!("now ({when})"),
        (0, m) => format!("in {m} min ({when})"),
        (h, m) => format!("in {h} h {m} min ({when})"),
    }
}

fn draw_page(s: &Settings, seen: &Seen) -> Node<Action> {
    Node::column(vec![
        clock_card(seen),
        timetable_card(s, seen),
        job_card(s, "wifi-off", "Wi-Fi at night", "wireless-network", WIFI_OFF_SAYS),
        job_card(s, "reboot", "Restart on a timetable", "system", REBOOT_SAYS),
        Node::card(vec![
            Node::anchor("device-bedtime"),
            Node::heading("A device off the internet at bedtime"),
            Node::body("That is a rule about one device, not a change to a whole page, so it belongs to the access rules job: a rule with a time window, like \"tablet 02:00:00:00:00:0e sun-thu 21:00-07:00\", which the kernel follows by itself."),
            Node::link("Access rules", Action::open("access-rules")),
        ]),
    ])
}

const WIFI_OFF_SAYS: &str = "A window like \"wifi-off daily 23:00-07:00 wireless-network on=off/on\" switches the Wi-Fi off at night and on again in the morning, through the Wireless network page's own \"Wi-Fi on\" switch. \"hidden=on/off\" instead only hides its name.";
const REBOOT_SAYS: &str = "A line like \"sunday-restart sun 04:00 system reboot=on\" restarts the router every Sunday at 04:00, through the System page's own restart.";

fn clock_card(seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::heading("The router's clock")];
    match seen.now {
        Some((day, minute)) => card.push(Node::body(format!(
            "It is {} {} on the router's clock (its local time zone; the System page sets it).",
            DAY_WORDS[usize::from(day.clamp(1, 7) - 1)],
            TimeOfDay::from_minute(minute % MINUTES_PER_DAY).unwrap_or(TimeOfDay::MIDNIGHT)
        ))),
        None => card.push(Node::muted("The router's local time could not be read.")),
    }
    match seen.synced {
        Some(true) => card.push(Node::row(vec![Node::badge("synced", Status::Ok), Node::body("The clock agrees with internet time.")])),
        Some(false) => card.push(Node::row(vec![
            Node::badge("not synced", Status::Warning),
            Node::body("This board has no battery clock, so its time is only right after it synced with internet time. wickd runs no line until it is."),
        ])),
        None => card.push(Node::muted("Whether the clock is synced could not be read.")),
    }
    Node::card(card)
}

fn timetable_card(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut card = vec![Node::anchor("timetable"), Node::heading(format!("Timetable ({} lines)", s.entries.len()))];
    if s.entries.is_empty() {
        card.push(Node::muted("Nothing happens by the clock yet. Add a line in the form below."));
    } else {
        let columns = vec![
            ColumnName::new("name", "entry"),
            ColumnName::new("when", "days and local time"),
            ColumnName::new("page", "job"),
            ColumnName::new("what changes", "key: start value, end value"),
            ColumnName::new("next", "next start / end"),
            ColumnName::new("armed", "in the timetable file"),
        ];
        let rows = s.entries.iter().map(|e| entry_row(e, seen)).collect();
        card.push(Node::Table { columns, rows });
    }
    let armed_only: Vec<&Entry> = seen.armed.iter().flatten().filter(|a| !s.entries.iter().any(|e| e.line() == a.line())).collect();
    for entry in armed_only {
        card.push(Node::row(vec![Node::badge("armed, not in your settings", Status::Warning), Node::code(entry.line())]));
    }
    for entry in s.entries.iter().filter(|e| touches_daylight_saving(e)) {
        card.push(Node::row(vec![
            Node::badge("daylight saving", Status::Neutral),
            Node::body(format!(
                "{}: a time between 01:00 and 02:59 may be skipped on the night the clocks go forward and come twice when they go back. Choose another time if your zone changes its clocks.",
                entry.name
            )),
        ]));
    }
    card.push(Node::muted(
        "wickd adds below which lines the owner approved, and their last runs. A line runs only if its plan is the one approved when it was made.",
    ));
    card.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        card.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    Node::card(card)
}

fn touches_daylight_saving(entry: &Entry) -> bool {
    std::iter::once(entry.start).chain(entry.end).any(|t| DAYLIGHT_SAVING_HOURS.contains(&t.minute()))
}

fn entry_row(e: &Entry, seen: &Seen) -> Vec<Node<Action>> {
    let next = match seen.now {
        Some((day, minute)) => {
            let start = next_start(e, day, minute).map(|n| format!("starts {}", in_words(n)));
            let end = next_end(e, day, minute).map(|n| format!("ends {}", in_words(n)));
            start.into_iter().chain(end).collect::<Vec<_>>().join("; ")
        }
        None => "-".into(),
    };
    let armed = match &seen.armed {
        Some(armed) if armed.iter().any(|a| a.line() == e.line()) => Node::badge("armed", Status::Ok),
        _ => Node::badge("not armed yet", Status::Neutral),
    };
    vec![
        Node::code(e.name.to_string()),
        Node::body(e.when_words()),
        Node::link(e.job.clone(), Action::open(&e.job)),
        Node::body(e.change_words()),
        Node::muted(next),
        armed,
    ]
}

/// A card for one of the old menus' sections: what it is for, and the
/// lines that change that job.
fn job_card(s: &Settings, anchor: &str, title: &str, job: &str, says: &str) -> Node<Action> {
    let mut card = vec![Node::anchor(anchor), Node::heading(title), Node::body(says)];
    let lines: Vec<&Entry> = s.entries.iter().filter(|e| e.job == job).collect();
    if lines.is_empty() {
        card.push(Node::muted("No line in the timetable changes this page yet."));
    }
    for entry in lines {
        card.push(Node::row(vec![
            Node::code(entry.name.to_string()),
            Node::body(format!("{}: {}", entry.when_words(), entry.change_words())),
        ]));
    }
    Node::card(card)
}

/// The concept: this job with its ways, best first.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(Schedules).way(systemd_timers::SystemdTimers).way(wickd_clock::WickdClock).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert_eq!(on_board("lines_armed"), Some(Reading::Count(0)));
        assert!(matches!(on_board("clock_for_schedules"), Some(Reading::State { .. })), "{:?}", on_board("clock_for_schedules"));
    }

    #[test]
    fn the_next_start_is_the_soonest_armed_line_and_not_known_without_the_clock() {
        let Ok(entry) = parse_entry("lights mon 21:00-07:00 wireless-network hidden=on/off") else { panic!("a good line") };
        let seen = Seen { armed: Some(vec![entry]), now: Some((1, 20 * 60)), ..Seen::default() };
        let next = metrics(&Settings::default(), &seen).remove(2).reading;
        assert_eq!(next, Reading::State { words: "lights in 60 min".into(), good: None });
        assert!(matches!(metrics(&Settings::default(), &Seen::default()).remove(2).reading, Reading::Unknown(_)));
    }

    fn entry(line: &str) -> Entry {
        parse_entry(line).unwrap_or_else(|e| panic!("{line}: {e}"))
    }

    fn says(problems: &[Problem]) -> String {
        problems.iter().map(|p| p.says.as_str()).collect::<Vec<_>>().join(" | ")
    }

    const BUILT: &[&str] = &["wireless-network", "address-pool", "road-map", "devices", "system", "schedules"];

    fn with(lines: &[&str]) -> Settings {
        Settings { entries: lines.iter().map(|l| entry(l)).collect(), tuning: Tuning::default() }
    }

    #[test]
    fn an_entry_reads_back_as_one_canonical_line() {
        let e = entry("night-hide   Mon,Tue,Wed,Thu,Fri  23:00-07:00 wireless-network hidden=on/off");
        assert_eq!(e.line(), "night-hide weekdays 23:00-07:00 wireless-network hidden=on/off");
        assert_eq!(entry(&e.line()), e);
        assert_eq!(
            entry("x mon,sun 04:00 system reboot=on").line(),
            "x sun,mon 04:00 system reboot=on",
            "a run past Sunday reads in order"
        );
    }

    #[test]
    fn a_window_needs_an_end_value_for_every_setting() {
        assert!(parse_entry("n daily 23:00-07:00 wireless-network hidden=on").is_err_and(|e| e.contains("end of the window")));
        assert!(parse_entry("n daily 23:00-07:00 wireless-network hidden=on/off channel=36")
            .is_err_and(|e| e.contains("channel needs a value for the end")));
    }

    #[test]
    fn a_one_shot_entry_may_not_have_end_values() {
        assert!(parse_entry("n daily 04:00 system reboot=on/off").is_err_and(|e| e.contains("no end time")));
    }

    #[test]
    fn badly_shaped_words_are_refused() {
        for (line, why) in [
            ("Night daily 23:00 system reboot=on", "not a name"),
            ("-n daily 23:00 system reboot=on", "not a name"),
            ("thirty-three-characters-long-name daily 23:00 system reboot=on", "not a name"),
            ("night-end daily 23:00 system reboot=on", "kept for the end"),
            ("n everyday 23:00 system reboot=on", "not a day list"),
            ("n mon,mon 23:00 system reboot=on", "listed twice"),
            ("n daily 24:00 system reboot=on", "not a time"),
            ("n daily 7:00 system reboot=on", "not a time"),
            ("n daily 07:60 system reboot=on", "not a time"),
            ("n daily 23:00 System reboot=on", "not a job id"),
            ("n daily 23:00 system Reboot=on", "not a setting key"),
            ("n daily 23:00 system reboot", "not key=value"),
            ("n daily 23:00 system", "at least one key=value"),
            ("n daily", "separated by spaces"),
        ] {
            assert!(parse_entry(line).is_err_and(|e| e.contains(why)), "{line}: expected \"{why}\"");
        }
    }

    #[test]
    fn a_value_can_never_carry_a_space_a_quote_or_a_second_command() {
        for value in ["on;reboot", "'on'", "$(reboot)", "on`x`", "a/b/c", "on\\n", "x\"y"] {
            let line = format!("n daily 23:00 wireless-network name={value}");
            assert!(parse_entry(&line).is_err(), "{value}");
        }
        assert!(parse_entry("n daily 23:00 wireless-network name=Wick").is_ok());
        assert!(parse_entry("n daily 23:00 wireless-network name=Wick\nfoo=1").is_err(), "one line is one entry");
    }

    #[test]
    fn a_key_may_be_changed_once_per_line() {
        assert!(parse_entry("n daily 23:00 wireless-network hidden=on hidden=off").is_err_and(|e| e.contains("changed twice")));
    }

    #[test]
    fn two_lines_with_one_name_are_a_problem() {
        let s = with(&["n daily 23:00 system reboot=on", "n sun 04:00 system reboot=on"]);
        assert!(says(&check_settings(&s, BUILT)).contains("used by two lines"));
    }

    #[test]
    fn a_window_that_ends_when_it_starts_is_a_problem() {
        let s = with(&["n daily 23:00-23:00 wireless-network hidden=on/off"]);
        assert!(says(&check_settings(&s, BUILT)).contains("ends at the moment it starts"));
    }

    #[test]
    fn wifi_off_at_night_is_a_window_on_the_wireless_networks_own_switch() {
        let s = with(&["wifi-off daily 23:00-07:00 wireless-network on=off/on"]);
        assert!(check_settings(&s, BUILT).is_empty(), "{:?}", check_settings(&s, BUILT));
        let wifi = crate::jobs::wireless_network::concept();
        assert!(wifi.fields().iter().any(|f| f.key == "on" && f.kind == FieldKind::Toggle), "the switch the line names exists");
    }

    #[test]
    fn an_unknown_job_is_refused() {
        let s = with(&["n daily 23:00 no-such-job x=1"]);
        assert!(says(&check_settings(&s, BUILT)).contains("there is no job called no-such-job"));
    }

    #[test]
    fn schedules_backup_admin_access_and_software_cannot_be_scheduled() {
        for job in ["schedules", "backup", "admin-access", "software"] {
            let s = with(&[&format!("n daily 23:00 {job} x=1")]);
            assert!(says(&check_settings(&s, &[job])).contains("cannot be scheduled"), "{job}");
        }
    }

    #[test]
    fn a_good_timetable_has_no_problems() {
        let s = with(&["night-hide daily 23:00-07:00 wireless-network hidden=on/off", "sunday-restart sun 04:00 system reboot=on"]);
        assert!(check_settings(&s, BUILT).is_empty(), "{:?}", check_settings(&s, BUILT));
    }

    #[test]
    fn more_lines_or_settings_than_the_parameters_allow_is_a_problem() {
        let mut s = with(&["a daily 01:00 devices x=1", "b daily 02:00 devices x=1"]);
        s.tuning.set(&MOST_ENTRIES, 1);
        assert!(says(&Schedules.check_file(&s)).contains("at most 1 are allowed"));
        let mut s = with(&["a daily 01:00 devices x=1 y=2"]);
        s.tuning.set(&MOST_SETTINGS, 1);
        assert!(says(&check_settings(&s, BUILT)).contains("changes 2 settings"));
    }

    #[test]
    fn a_start_fires_on_its_days_and_a_window_over_midnight_ends_the_next_day() {
        let entries = vec![entry("night daily 23:00-07:00 wireless-network hidden=on/off"), entry("restart sun 04:00 system reboot=on")];
        let names = |found: Vec<(Entry, Edge)>| found.into_iter().map(|(e, edge)| (e.name.to_string(), edge)).collect::<Vec<_>>();
        assert_eq!(names(due(&entries, 2, 23 * 60)), [("night".to_string(), Edge::Start)]);
        assert_eq!(names(due(&entries, 3, 7 * 60)), [("night".to_string(), Edge::End)]);
        assert_eq!(names(due(&entries, 7, 4 * 60)), [("restart".to_string(), Edge::Start)]);
        assert!(due(&entries, 6, 4 * 60).is_empty(), "Saturday is not Sunday");
        let weekdays = vec![entry("w weekdays 22:00-06:30 wireless-network hidden=on/off")];
        assert_eq!(names(due(&weekdays, 6, 6 * 60 + 30)), [("w".to_string(), Edge::End)], "Friday night ends on Saturday");
        assert!(due(&weekdays, 1, 6 * 60 + 30).is_empty(), "nothing started on Sunday night");
        let same_day = vec![entry("d mon 09:00-17:00 wireless-network hidden=on/off")];
        assert_eq!(names(due(&same_day, 1, 17 * 60)), [("d".to_string(), Edge::End)]);
    }

    #[test]
    fn typed_pairs_are_the_start_values_or_the_end_values() {
        let e = entry("n daily 23:00-07:00 wireless-network hidden=on/off channel=36/149");
        let pair = |k: &str, v: &str| (k.to_string(), v.to_string());
        assert_eq!(e.typed(Edge::Start), [pair("hidden", "on"), pair("channel", "36")]);
        assert_eq!(e.typed(Edge::End), [pair("hidden", "off"), pair("channel", "149")]);
        assert!(entry("r sun 04:00 system reboot=on").typed(Edge::End).is_empty());
    }

    #[test]
    fn the_timetable_file_reads_back_its_lines_and_refuses_a_bad_one() {
        let entries = vec![entry("night daily 23:00-07:00 wireless-network hidden=on/off"), entry("restart sun 04:00 system reboot=on")];
        let text = timetable_text(&entries);
        assert_eq!(read_timetable(&text), Ok(entries));
        assert!(read_timetable("{\"entries\": [\"x daily 23:00 system reboot=$(id)\"]}").is_err_and(|e| e.contains("Timetable line 1")));
        assert!(read_timetable("{\"entries\": [], \"extra\": 1}").is_err());
        assert!(read_timetable("not json").is_err());
    }

    #[test]
    fn a_hand_edited_settings_file_with_a_bad_line_does_not_load() {
        assert!(serde_json::from_str::<Settings>("{\"entries\": [\"n daily 23:00 system reboot=on\"]}").is_ok());
        assert!(serde_json::from_str::<Settings>("{\"entries\": [\"n daily 25:00 system reboot=on\"]}").is_err());
        assert!(serde_json::from_str::<Settings>("{\"entries\": [\"n daily 23:00 system reboot=on;id\"]}").is_err());
    }

    #[test]
    fn the_next_start_and_end_are_said_in_plain_words() {
        let night = entry("night daily 23:00-07:00 wireless-network hidden=on/off");
        let restart = entry("restart sun 04:00 system reboot=on");
        // Tuesday 00:35, the board's recorded time.
        assert_eq!(next_start(&night, 2, 35).map(in_words).as_deref(), Some("in 22 h 25 min (Tuesday 23:00)"));
        assert_eq!(next_end(&night, 2, 35).map(in_words).as_deref(), Some("in 6 h 25 min (Tuesday 07:00)"));
        assert_eq!(next_start(&restart, 2, 35).map(in_words).as_deref(), Some("in 123 h 25 min (Sunday 04:00)"));
        assert_eq!(next_start(&restart, 7, 4 * 60).map(in_words).as_deref(), Some("now (Sunday 04:00)"));
        assert_eq!(night.when_words(), "every day from 23:00 to 07:00 the next day");
        assert_eq!(night.change_words(), "hidden: on, then off at the end");
    }

    #[test]
    fn days_move_to_the_next_day_with_sunday_wrapping_to_monday() {
        assert_eq!(Days::parse("sun").map(Days::next_days).map(|d| d.to_string()).as_deref(), Ok("mon"));
        assert_eq!(Days::parse("weekdays").map(Days::next_days).map(|d| d.systemd()).as_deref(), Ok("Tue,Wed,Thu,Fri,Sat"));
        assert_eq!(Days::parse("daily").map(Days::systemd).as_deref(), Ok(""));
    }

    #[test]
    fn a_time_daylight_saving_can_skip_is_flagged_on_the_page() {
        assert!(touches_daylight_saving(&entry("n daily 02:30 system reboot=on")));
        assert!(!touches_daylight_saving(&entry("n daily 04:00 system reboot=on")));
    }
}
