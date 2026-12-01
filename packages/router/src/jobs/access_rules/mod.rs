//! The access rules job: which devices may use the internet, and when.
//!
//! In plain words: a family wants the child's tablet off the internet at
//! bedtime on school nights, or a game console off it all the time, without
//! touching the device. Each **rule** names one device (by its hardware
//! address) and when it is off the internet: always, or in a **time
//! window** ("Sunday to Thursday, 21:00 to 07:00"). While a rule holds, the
//! router turns that device's traffic away at the door to the outside; the
//! device can still reach the router itself and the other devices at home
//! (the printer still prints).
//!
//! Honest limits, also on the page: a device that changes its hardware
//! address (phones' "private address", or a new one by hand) escapes its
//! rule; so does one on mobile data or another network. Blocking websites
//! for a device needs name lookup (not built yet), and even then the
//! device's own encrypted DNS can get around it.
//!
//! This file is the **job**: settings, form, checks and page. One way does
//! it, [`nftables`]: its own table `table inet wick_access`, enforced by the
//! kernel even while wickd is stopped.
//!
//! Expert terms: per-device forwarding rules matched on the source MAC
//! address (`ether saddr`, IPv4 and IPv6 alike), with nftables time matching
//! (`meta day`, `meta hour`; nft(8) of the board's nftables 1.0.9 documents
//! both).
//! The kernel compares times in UTC; nft turns the local times written in
//! the file into UTC when the file loads, using the router's time zone.

pub mod nftables;

use std::fmt;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Node, Parameter, Problem, Status, Tuning};

use crate::firewall::Label;
use crate::net::Mac;
use crate::programs::nft::Ruleset;
use crate::programs::timedatectl::Clock;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "access-rules",
    title: "Access rules",
    expert: "Per-device internet access by MAC address, with time windows (nftables meta day / meta hour)",
    summary: "Which devices may use the internet, and when.",
    parameters: &[MOST_RULES],
    guide: include_str!("../../../../../docs/manual/access-rules.md"),
    source: file!(),
};

pub const MOST_RULES: Parameter = Parameter {
    key: "most_rules",
    label: "Most rules",
    help: "How many rules the list may hold.",
    unit: "rules",
    default: 64,
    min: 1,
    max: 1_024,
};

/// Minutes in a day.
const DAY_MINUTES: u16 = 24 * 60;

/// Day names as nftables reads them, in its order: 0 is Sunday (nft(8),
/// `meta day`).
pub const DAY_NAMES: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

pub struct AccessRules;

/// What the owner wants. Stored as `access-rules.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub tuning: Tuning,
}

/// One device off the internet, always or in a time window.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub name: Label,
    pub device: Mac,
    /// `None`: always.
    pub window: Option<Window>,
}

impl Rule {
    /// As the owner writes it: `bedtime 02:00:00:00:00:0e sun-thu 21:00-07:00`.
    pub fn line(&self) -> String {
        match &self.window {
            None => format!("{} {} always", self.name, self.device),
            Some(w) => format!("{} {} {} {}-{}", self.name, self.device, w.days, w.from, w.until),
        }
    }
}

/// Days of the week and a time span. `from` after `until` crosses midnight:
/// the part after midnight belongs to the next day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub days: Days,
    pub from: TimeOfDay,
    pub until: TimeOfDay,
}

/// Days of the week, one bit each, Sunday first (bit 0), as nftables
/// numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Days(u8);

impl Days {
    const SHORT: [&'static str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
    pub const ALL: Days = Days(0b111_1111);

    /// `daily`, `weekdays`, `weekends`, or days and ranges separated by
    /// commas: `mon-fri`, `sun-thu`, `fri-mon`, `sat,sun`.
    pub fn parse(text: &str) -> Result<Days, String> {
        let text = text.to_ascii_lowercase();
        match text.as_str() {
            "daily" => return Ok(Days::ALL),
            "weekdays" => return Days::parse("mon-fri"),
            "weekends" => return Days::parse("sat,sun"),
            _ => {}
        }
        let day = |word: &str| -> Result<usize, String> {
            let found = Days::SHORT.iter().position(|d| *d == word).or_else(|| DAY_NAMES.iter().position(|d| d.eq_ignore_ascii_case(word)));
            found.ok_or_else(|| format!("\"{word}\" is not a day (sun, mon, tue, wed, thu, fri, sat)."))
        };
        let mut bits = 0u8;
        for part in text.split(',') {
            match part.split_once('-') {
                Some((first, last)) => {
                    let (first, last) = (day(first)?, day(last)?);
                    let mut d = first;
                    loop {
                        bits |= 1 << d;
                        if d == last {
                            break;
                        }
                        d = (d + 1) % 7;
                    }
                }
                None => bits |= 1 << day(part)?,
            }
        }
        Ok(Days(bits))
    }

    pub fn has(self, day: usize) -> bool {
        self.0 & (1 << day) != 0
    }

    /// The day after each of these days (Saturday's is Sunday).
    pub fn next(self) -> Days {
        Days(((self.0 << 1) | (self.0 >> 6)) & 0b111_1111)
    }

    /// nftables' value: `"Monday"` or `{ "Monday", "Tuesday" }`.
    pub fn nft(self) -> String {
        let names: Vec<String> = (0..7).filter(|d| self.has(*d)).map(|d| format!("\"{}\"", DAY_NAMES[d])).collect();
        crate::firewall::nft_list(names)
    }
}

impl fmt::Display for Days {
    /// `daily`, `sat,sun`, or runs of three or more as ranges: `mon-fri`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if *self == Days::ALL {
            return f.write_str("daily");
        }
        if *self == Days(0b100_0001) {
            return f.write_str("sat,sun");
        }
        let mut parts: Vec<String> = Vec::new();
        let mut d = 0;
        while d < 7 {
            if !self.has(d) {
                d += 1;
                continue;
            }
            let start = d;
            while d + 1 < 7 && self.has(d + 1) {
                d += 1;
            }
            match d - start {
                0 => parts.push(Days::SHORT[start].to_string()),
                1 => parts.extend([Days::SHORT[start].to_string(), Days::SHORT[d].to_string()]),
                _ => parts.push(format!("{}-{}", Days::SHORT[start], Days::SHORT[d])),
            }
            d += 1;
        }
        f.write_str(&parts.join(","))
    }
}

impl TryFrom<String> for Days {
    type Error = String;
    fn try_from(text: String) -> Result<Days, String> {
        let days = Days::parse(&text)?;
        if days.0 == 0 {
            return Err("no days".into());
        }
        Ok(days)
    }
}

impl From<Days> for String {
    fn from(days: Days) -> String {
        days.to_string()
    }
}

/// A time of day, `HH:MM`, 00:00 to 23:59.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TimeOfDay(u16);

impl TimeOfDay {
    pub fn parse(text: &str) -> Result<TimeOfDay, String> {
        let bad = || format!("\"{text}\" is not a time like 21:00 (00:00 to 23:59).");
        let (h, m) = text.split_once(':').ok_or_else(bad)?;
        let two = |w: &str| w.len() == 2 && w.chars().all(|c| c.is_ascii_digit());
        if !two(h) || !two(m) {
            return Err(bad());
        }
        let (h, m): (u16, u16) = (h.parse().map_err(|_| bad())?, m.parse().map_err(|_| bad())?);
        if h > 23 || m > 59 {
            return Err(bad());
        }
        Ok(TimeOfDay(h * 60 + m))
    }

    pub fn minutes(self) -> u16 {
        self.0
    }

    /// The last second before this time, as nftables reads it: the end of
    /// a window is not part of it. 00:00 is the end of the day before.
    fn last_second_before(self) -> String {
        let minutes = if self.0 == 0 { DAY_MINUTES } else { self.0 } - 1;
        format!("{:02}:{:02}:59", minutes / 60, minutes % 60)
    }

    fn nft(self) -> String {
        format!("{:02}:{:02}:00", self.0 / 60, self.0 % 60)
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

impl TryFrom<String> for TimeOfDay {
    type Error = String;
    fn try_from(text: String) -> Result<TimeOfDay, String> {
        TimeOfDay::parse(&text)
    }
}

impl From<TimeOfDay> for String {
    fn from(time: TimeOfDay) -> String {
        time.to_string()
    }
}

impl Window {
    /// The window as nftables time matches, one per piece: a window that
    /// crosses midnight is two pieces, the second on the next days.
    /// `meta day { "Sunday" } meta hour "21:00:00"-"23:59:59"`.
    pub fn nft_pieces(&self) -> Vec<String> {
        let piece = |days: Days, from: TimeOfDay, until: TimeOfDay| {
            format!("meta day {} meta hour \"{}\"-\"{}\"", days.nft(), from.nft(), until.last_second_before())
        };
        if self.from < self.until {
            return vec![piece(self.days, self.from, self.until)];
        }
        let mut pieces = vec![piece(self.days, self.from, TimeOfDay(0))];
        if self.until.0 > 0 {
            pieces.push(piece(self.days.next(), TimeOfDay(0), self.until));
        }
        pieces
    }
}

/// What the machine is doing, as this job sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The router's clock, if `timedatectl` could be read.
    pub clock: Option<Clock>,
    /// Devices heard from recently: (hardware address, address).
    pub online: Vec<(String, String)>,
    /// Hardware addresses of devices talking to an admin door right now.
    pub admins: Vec<String>,
    pub ruleset: Option<Ruleset>,
    pub running: bool,
    pub drift: Option<String>,
    pub at_boot: bool,
    pub source: String,
    pub notes: Vec<String>,
}

impl Job for AccessRules {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let lines: Vec<String> = s.rules.iter().map(Rule::line).collect();
        let most = usize::try_from(s.tuning.get(&MOST_RULES)).unwrap_or(0);
        let mut fields = vec![Field::new(
            "rules",
            "Devices off the internet",
            "per-device rules: <name> <MAC> always | <name> <MAC> <days> <HH:MM>-<HH:MM>",
            "One rule per line: a name, the device's hardware (MAC) address, then always, or the days (daily, weekdays, mon-fri, sat,sun) and the time span. 21:00-07:00 runs past midnight.",
            FieldKind::Lines { example: "bedtime 02:00:00:00:00:0e sun-thu 21:00-07:00".into(), max_lines: most },
            lines.join("\n"),
        )];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(lines) = changes.get("rules") {
            s.rules.clear();
            for (number, line) in lines.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
                match parse_rule(line) {
                    Ok(rule) => s.rules.push(rule),
                    Err(why) => problems.push(Problem::about("rules", format!("Line {}: {why}", number + 1))),
                }
            }
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, s: &Settings, seen: &Seen) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (index, rule) in s.rules.iter().enumerate() {
            if s.rules[..index].iter().any(|other| other.name == rule.name) {
                problems.push(Problem::about("rules", format!("{}: another rule has this name; give each its own.", rule.line())));
            }
            if let Some(w) = &rule.window {
                if w.from == w.until {
                    problems.push(Problem::about(
                        "rules",
                        format!("{}: the window starts and ends at the same time; write always instead.", rule.line()),
                    ));
                }
            }
        }
        let timed = s.rules.iter().any(|r| r.window.is_some());
        if timed && seen.clock.as_ref().is_some_and(|c| !c.synchronised) {
            problems.push(Problem::general(
                "The router's clock has not been set from the network yet (it has no battery clock, so until then it may think it is 1970). Time windows would start at the wrong time; wait until the clock is set (System page), then plan again.",
            ));
        }
        problems
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }
}

/// `bedtime 02:00:00:00:00:0e sun-thu 21:00-07:00`, or `console 02:00:00:00:00:0f always`.
pub fn parse_rule(line: &str) -> Result<Rule, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let (name, device, window) = match words.as_slice() {
        [name, device, always] if always.eq_ignore_ascii_case("always") => (name, device, None),
        [name, device, days, span] => {
            let (from, until) = span.split_once('-').ok_or_else(|| format!("\"{span}\" is not a time span like 21:00-07:00."))?;
            let window = Window { days: Days::try_from(days.to_string())?, from: TimeOfDay::parse(from)?, until: TimeOfDay::parse(until)? };
            (name, device, Some(window))
        }
        _ => return Err(
            "write a name, the device's MAC address, then always, or days and a time span: bedtime 02:00:00:00:00:0e sun-thu 21:00-07:00"
                .into(),
        ),
    };
    Ok(Rule { name: Label::parse(name)?, device: Mac::parse(device)?, window })
}

/// What the plan says: times and the router's clock, and the owner's own
/// device.
pub fn notices(s: &Settings, seen: &Seen) -> Vec<String> {
    let mut said = Vec::new();
    match seen.clock.as_ref().and_then(|c| c.zone.clone()) {
        Some(zone) if seen.clock.as_ref().is_some_and(Clock::is_utc) => {
            said.push(format!("Times are the router's clock ({zone}): exactly as written, all year."))
        }
        Some(zone) => said.push(format!(
            "Times are the router's clock ({zone}). nftables turns them into UTC when the rules load, so after a daylight-saving change they are an hour off until the rules are applied again."
        )),
        None => said.push("The router's time zone could not be read; nftables uses whatever zone the router has when the rules load.".into()),
    }
    for rule in s.rules.iter().filter(|r| seen.admins.contains(&r.device.to_string())) {
        said.push(format!(
            "{} is the device talking to this page right now (rule \"{}\"). Rules never block the router itself, so it keeps reaching this page; only the internet is cut.",
            rule.device, rule.name
        ));
    }
    said
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let mut rules = vec![Node::heading("Devices off the internet")];
    if s.rules.is_empty() {
        rules.push(Node::muted("None: every device may use the internet at any time."));
    } else {
        let rows = s
            .rules
            .iter()
            .map(|r| {
                let mac = r.device.to_string();
                let online: Vec<&str> = seen.online.iter().filter(|(m, _)| *m == mac).map(|(_, a)| a.as_str()).collect();
                let now = if online.is_empty() { "not heard from lately".to_string() } else { format!("online at {}", online.join(", ")) };
                let when = match &r.window {
                    None => "always".to_string(),
                    Some(w) => format!("{} {}-{}", w.days, w.from, w.until),
                };
                vec![Node::body(r.name.to_string()), Node::code(mac), Node::body(when), Node::muted(now)]
            })
            .collect();
        let columns = vec![
            ColumnName::new("rule", "name"),
            ColumnName::new("device", "MAC address"),
            ColumnName::new("off the internet", "time window"),
            ColumnName::new("now", "neighbour table"),
        ];
        rules.push(Node::Table { columns, rows });
    }
    let clock = match &seen.clock {
        Some(c) => format!(
            "The router's clock: {}, {}.",
            c.zone.clone().unwrap_or_else(|| "zone unknown".into()),
            if c.synchronised { "set from the network" } else { "not set from the network yet" }
        ),
        None => "The router's clock could not be read.".to_string(),
    };
    rules.push(Node::muted(clock));
    rules.push(Node::muted(
        "A rule never blocks the router itself or the devices on the same home network: only traffic going out through the router.",
    ));
    let mut table = vec![Node::heading("The rules' table")];
    let (word, status) = if seen.running { ("loaded", Status::Ok) } else { ("not loaded", Status::Neutral) };
    table.push(Node::row(vec![Node::badge(word, status), Node::muted("table inet wick_access")]));
    if let Some(drift) = &seen.drift {
        table.push(Node::row(vec![Node::badge("changed by hand", Status::Warning), Node::body(drift.clone())]));
    }
    if seen.running && !seen.at_boot {
        table.push(Node::badge("not loaded at boot: see the Gatekeeper guide, \"At boot\"", Status::Warning));
    }
    table.push(Node::muted(format!("Read from: {}.", seen.source)));
    for note in &seen.notes {
        table.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let limits = vec![
        Node::heading("What a rule cannot stop"),
        Node::body("A device that changes its hardware address (a phone's \"private address\" for this Wi-Fi, or one set by hand) is a new device to the router."),
        Node::body("A device on mobile data or another network is not passing through this router at all."),
        Node::body("Blocking websites for a device: needs name-lookup (not built yet). Even then, a device using its own encrypted DNS gets around it."),
        Node::body("Blocking by keyword or web address inside pages: not planned; encryption (HTTPS) hides them."),
    ];
    Node::column(vec![Node::card(rules), Node::card(table), Node::card(limits)])
}

/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(AccessRules).way(nftables::Nftables).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(line: &str) -> Rule {
        parse_rule(line).unwrap_or_else(|e| panic!("{line}: {e}"))
    }

    #[test]
    fn a_rule_line_reads_back_as_written() {
        for line in [
            "bedtime 02:00:00:00:00:0e sun-thu 21:00-07:00",
            "console 02:00:00:00:00:0f always",
            "lunch 02:00:00:00:00:0e sat,sun 12:00-13:00",
        ] {
            assert_eq!(rule(line).line(), line);
        }
        assert_eq!(rule("x 02:00:00:00:00:0e weekdays 08:00-15:00").line(), "x 02:00:00:00:00:0e mon-fri 08:00-15:00");
        assert_eq!(rule("x 02:00:00:00:00:0e daily 08:00-15:00").line(), "x 02:00:00:00:00:0e daily 08:00-15:00");
    }

    #[test]
    fn days_wrap_around_the_week() {
        assert_eq!(Days::parse("fri-mon").map(|d| d.to_string()), Ok("sun,mon,fri,sat".into()));
        assert_eq!(Days::parse("sun-thu").map(|d| d.next().to_string()), Ok("mon-fri".into()));
        assert_eq!(Days::parse("sat").map(|d| d.next().to_string()), Ok("sun".into()));
        assert!(Days::parse("someday").is_err());
    }

    #[test]
    fn badly_written_rules_say_what_is_wrong() {
        assert!(parse_rule("x 02:00:00:00:00:0e mon 25:00-07:00").is_err_and(|e| e.contains("not a time")));
        assert!(parse_rule("x 02:00:00:00:00:0e mon 9:00-10:00").is_err(), "two digits each");
        assert!(parse_rule("x ff:ff:ff:ff:ff:ff always").is_err_and(|e| e.contains("group")));
        assert!(parse_rule("x 02:00:00:00:00:0e").is_err());
        assert!(parse_rule("a\"b 02:00:00:00:00:0e always").is_err(), "a name cannot carry a quote into a comment");
    }

    #[test]
    fn a_window_across_midnight_is_two_pieces_the_second_on_the_next_days() {
        let w = rule("bedtime 02:00:00:00:00:0e sun-thu 21:00-07:00").window.unwrap_or_else(|| panic!("a window"));
        assert_eq!(
            w.nft_pieces(),
            [
                "meta day { \"Sunday\", \"Monday\", \"Tuesday\", \"Wednesday\", \"Thursday\" } meta hour \"21:00:00\"-\"23:59:59\"",
                "meta day { \"Monday\", \"Tuesday\", \"Wednesday\", \"Thursday\", \"Friday\" } meta hour \"00:00:00\"-\"06:59:59\"",
            ]
        );
        let until_midnight = rule("x 02:00:00:00:00:0e sat 20:00-00:00").window.unwrap_or_else(|| panic!("a window"));
        assert_eq!(until_midnight.nft_pieces(), ["meta day \"Saturday\" meta hour \"20:00:00\"-\"23:59:59\""]);
    }

    #[test]
    fn a_window_of_no_length_and_two_rules_with_one_name_are_problems() {
        let s = Settings {
            rules: vec![rule("x 02:00:00:00:00:0e mon 10:00-10:00"), rule("x 02:00:00:00:00:0f always")],
            ..Settings::default()
        };
        let said: Vec<String> = AccessRules.check(&s, &Seen::default()).iter().map(|p| p.says.clone()).collect();
        assert!(said.iter().any(|p| p.contains("same time")) && said.iter().any(|p| p.contains("another rule has this name")));
    }

    #[test]
    fn time_windows_wait_for_a_set_clock() {
        let s = Settings { rules: vec![rule("x 02:00:00:00:00:0e mon 10:00-11:00")], ..Settings::default() };
        let unset = Seen { clock: Some(Clock { zone: Some("Etc/UTC".into()), synchronised: false }), ..Seen::default() };
        assert!(AccessRules.check(&s, &unset).iter().any(|p| p.says.contains("1970")));
        let always = Settings { rules: vec![rule("x 02:00:00:00:00:0e always")], ..Settings::default() };
        assert!(AccessRules.check(&always, &unset).is_empty(), "always needs no clock");
    }

    #[test]
    fn the_plan_says_when_the_owners_own_device_is_in_a_rule() {
        let s = Settings { rules: vec![rule("phone 02:00:00:00:00:0d always")], ..Settings::default() };
        let seen = Seen { admins: vec!["02:00:00:00:00:0d".into()], ..Seen::default() };
        assert!(notices(&s, &seen).iter().any(|n| n.contains("talking to this page right now")));
    }

    #[test]
    fn a_hand_edited_file_with_a_bad_time_does_not_load() {
        assert!(serde_json::from_str::<TimeOfDay>("\"24:00\"").is_err());
        assert!(serde_json::from_str::<Days>("\"\"").is_err());
        assert!(serde_json::from_str::<Days>("\"mon-fri\"").is_ok());
    }
}
