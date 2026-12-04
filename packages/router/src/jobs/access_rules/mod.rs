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
//! **Sites kept from one device** (architecture O18): a line names a
//! device and some sites (`homework 02:00:00:00:00:0e example.com`). This
//! job writes its own drop-in for the home network's dnsmasq (2.90 on the
//! board, built with nftset), `nftset=/example.com/4#inet#wick_access#...`:
//! whenever any device looks up that site (or a name under it), dnsmasq
//! puts the answer's addresses into a set in this job's table, and a rule
//! turns that device's traffic to the set away. Each address stays in the
//! set for a day unless changed (a parameter).
//!
//! Honest limits, also on the page: a device that changes its hardware
//! address (phones' "private address", or a new one by hand) escapes its
//! rule; so does one on mobile data or another network. A site is caught
//! only after a lookup through the router's dnsmasq: a device using its own
//! encrypted DNS (DNS over HTTPS in a browser) is never seen, an address
//! learned before the rule (or before a reload, which empties the sets)
//! works until looked up again, and a shared address (a big hosting or CDN
//! address) blocks every site on it for that device.
//!
//! This file is the **job**: settings, form, checks and page. One way does
//! it, [`nftables`]: its own table `table inet wick_access`, enforced by the
//! kernel even while wickd is stopped.
//!
//! Expert terms: per-device forwarding rules matched on the source MAC
//! address (`ether saddr`, IPv4 and IPv6 alike), with nftables time matching
//! (`meta day`, `meta hour`; nft(8) of the board's nftables 1.0.9 documents
//! both).
//!
//! **Time zones.** The owner writes windows on the router's clock. The
//! kernel compares `meta hour` in UTC (nft turns the times written in the
//! file into UTC when it loads it, with the router's offset at that moment),
//! but `meta day` on its own clock, which is UTC unless the battery clock
//! keeps local time (Linux `nft_meta.c`: the weekday uses `sys_tz`, which
//! systemd sets only then). So a window is cut where a day ends on either
//! clock and each piece names the kernel's days
//! ([`crate::clock::week_spans`]): "Monday to Friday, 21:00-07:00" in New
//! York becomes UTC's Tuesday to Saturday. The offset comes from
//! `date +%z`; a time window needs it unless the router keeps UTC. The file
//! records the offset it was written for; after a daylight-saving change
//! the page says the windows are an hour off and the plan to put them right
//! is ready (the kernel has no local-time clock: only loading the rules
//! again moves them, and that stays the owner's Apply).

pub mod nftables;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::clock::{week_spans, DaySpan, Days, TimeOfDay, UtcOffset, MINUTES_PER_DAY};
use crate::firewall::Label;
use crate::net::{DomainName, Mac};
use crate::programs::nft::Ruleset;
use crate::programs::timedatectl::Clock;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "access-rules",
    title: "Access rules",
    expert: "Per-device internet access by MAC address, with time windows (nftables meta day / meta hour)",
    summary: "Which devices may use the internet, and when.",
    parameters: &[MOST_RULES, SITE_SECONDS],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/access-rules.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd {
        at_restart: wick_core::AtRestart::FirewallTable { table_file: nftables::TABLE.file },
        ..wick_core::FromWickd::NOTHING
    },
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

pub const SITE_SECONDS: Parameter = Parameter {
    key: "site_address_seconds",
    label: "How long a site's address is kept",
    help: "After a site is looked up, its addresses stay in the device's blocked set this long, then are forgotten until the next lookup.",
    unit: "seconds",
    default: 86_400,
    min: 600,
    max: 604_800,
};

/// The most lines of sites, and the most sites on one line.
const MOST_SITE_LINES: usize = 32;
const MOST_SITES_PER_LINE: usize = 32;

pub struct AccessRules;

/// What the owner wants. Stored as `access-rules.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub tuning: Tuning,
    /// Sites kept from one device each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<Sites>,
}

/// Sites one device may not reach: `homework 02:00:00:00:00:0e example.com video.example`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Sites {
    pub name: Label,
    pub device: Mac,
    pub sites: Vec<DomainName>,
}

impl Sites {
    pub fn line(&self) -> String {
        let sites: Vec<&str> = self.sites.iter().map(DomainName::as_str).collect();
        format!("{} {} {}", self.name, self.device, sites.join(" "))
    }

    /// The nftables set of one family (`site_homework_v4`): dashes become
    /// underscores, and the check keeps two lines from meeting.
    pub fn set(&self, ipv6: bool) -> String {
        format!("site_{}_{}", self.name.as_str().replace('-', "_"), if ipv6 { "v6" } else { "v4" })
    }
}

/// Kept in the settings file as written, read back through [`parse_sites`].
impl TryFrom<String> for Sites {
    type Error = String;
    fn try_from(line: String) -> Result<Sites, String> {
        parse_sites(&line)
    }
}

impl From<Sites> for String {
    fn from(sites: Sites) -> String {
        sites.line()
    }
}

/// Read `homework 02:00:00:00:00:0e example.com video.example`.
pub fn parse_sites(line: &str) -> Result<Sites, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [name, device, sites @ ..] = words.as_slice() else {
        return Err("write a name, the device's MAC address, then sites: homework 02:00:00:00:00:0e example.com".into());
    };
    if sites.is_empty() || sites.len() > MOST_SITES_PER_LINE {
        return Err(format!("write 1 to {MOST_SITES_PER_LINE} sites after the device."));
    }
    let mut list = Vec::new();
    for site in sites {
        let site = DomainName::parse(site)?;
        if site.labels() < 2 {
            return Err(format!("{site} is a whole top-level domain or a single name; write a site, like example.com."));
        }
        list.push(site);
    }
    Ok(Sites { name: Label::parse(name)?, device: Mac::parse(device)?, sites: list })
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

/// The nftables value for these days: `"Monday"` or `{ "Monday",
/// "Tuesday" }` (nft(8), `meta day`, full English names).
fn nft_days(days: Days) -> String {
    crate::firewall::nft_list(days.full_names().iter().map(|name| format!("\"{name}\"")).collect())
}

/// A minute of the day as nftables' `meta hour` reads it: `21:00:00`.
fn nft_time(minute: u16) -> String {
    format!("{:02}:{:02}:00", minute / 60, minute % 60)
}

/// The last second before this minute (1 to 1440), as nftables reads it:
/// the end of a window is not part of it. 1440 (midnight) gives 23:59:59.
fn last_second_before(minute: u16) -> String {
    let last = minute.clamp(1, MINUTES_PER_DAY) - 1;
    format!("{:02}:{:02}:59", last / 60, last % 60)
}

/// The two clocks a time window is matched on: the router's (whose times
/// nft turns into UTC) and the kernel's day clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clocks {
    /// How far the router's clock is from UTC now.
    pub local: UtcOffset,
    /// The clock the kernel judges the weekday on: UTC, or the router's
    /// when the battery clock keeps local time.
    pub day: UtcOffset,
}

impl Clocks {
    /// A router that keeps UTC: both clocks are UTC.
    pub const UTC: Clocks = Clocks { local: UtcOffset::UTC, day: UtcOffset::UTC };
}

impl Window {
    /// The window as nftables time matches, one per piece (see the file
    /// header): `meta day { "Tuesday", "Wednesday" } meta hour
    /// "21:00:00"-"23:59:59"`, the days the kernel's, the times the
    /// router's.
    pub fn nft_pieces(&self, clocks: Clocks) -> Vec<String> {
        let piece = |span: &DaySpan| {
            format!("meta day {} meta hour \"{}\"-\"{}\"", nft_days(span.days), nft_time(span.from), last_second_before(span.until))
        };
        week_spans(self.days, self.from, self.until, clocks.local, clocks.day).iter().map(piece).collect()
    }
}

/// What the machine is doing, as this job sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The router's clock, if `timedatectl` could be read.
    pub clock: Option<Clock>,
    /// How far the router's clock is from UTC now (`date +%z`), asked only
    /// when it does not keep UTC.
    pub utc_offset: Option<UtcOffset>,
    /// Devices heard from recently: (hardware address, address).
    pub online: Vec<(String, String)>,
    /// Hardware addresses of devices talking to an admin door right now.
    pub admins: Vec<String>,
    /// The neighbour table and the socket list could be read: only then do
    /// "not heard from" and "not your device" mean anything (BD-05).
    pub neighbours_read: bool,
    pub sockets_read: bool,
    /// The offset from UTC the loaded rules' file was written for.
    pub written_for: Option<UtcOffset>,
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
        )
        .rows(&["name", "hardware address (MAC)", "always, or days", "time span (21:00-07:00)"])];
        fields.push(
            Field::new(
                "sites",
                "Sites kept from one device",
                "per-device domain blocking: dnsmasq nftset fills a set, forward rejects the device to it",
                "One line per device: a name, its hardware (MAC) address, then sites (example.com covers every name under it). Caught once the device looks the site up through the router.",
                FieldKind::Lines { example: "homework 02:00:00:00:00:0e example.com".into(), max_lines: MOST_SITE_LINES },
                s.sites.iter().map(Sites::line).collect::<Vec<_>>().join("\n"),
            )
            .rows(&["name", "hardware address (MAC)", "sites (example.com ...)"]),
        );
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        match changes.lines("rules", parse_rule) {
            Some(Ok(list)) => s.rules = list,
            Some(Err(bad)) => problems.extend(bad),
            None => {}
        }
        match changes.lines("sites", parse_sites) {
            Some(Ok(list)) => s.sites = list,
            Some(Err(bad)) => problems.extend(bad),
            None => {}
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
        for (index, line) in s.sites.iter().enumerate() {
            let set = line.set(false);
            if s.sites[..index].iter().any(|other| other.set(false) == set) || s.rules.iter().any(|r| r.name == line.name) {
                problems.push(Problem::about(
                    "sites",
                    format!("{}: another line has this name (or one that differs only by - and _).", line.line()),
                ));
            }
        }
        let timed = s.rules.iter().any(|r| r.window.is_some());
        if timed && seen.clock.is_none() {
            problems.push(Problem::general(
                "The router's clock could not be read (timedatectl), so time windows cannot be put on the right days. Nothing with a time window can be planned until it can (the reason is on the page).",
            ));
        }
        if timed && seen.clock.is_some() && clocks(seen).is_none() {
            problems.push(Problem::general(
                "The router's offset from UTC (date +%z) could not be read, so time windows cannot be put on the right days (the kernel judges the day in UTC). Try again; the System page shows the time zone.",
            ));
        }
        if timed && seen.clock.as_ref().is_some_and(|c| !c.is_set()) {
            problems.push(Problem::general(
                "The router's clock has not been set from the network yet (it has no battery clock, so until then it may think it is 1970). Time windows would start at the wrong time; wait until the clock is set (System page), then plan again.",
            ));
        }
        problems
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(settings, seen)
    }
}

/// The numbers access rules measure now: does the rules table run as the
/// rules ask, how many rules and kept sites there are, how many devices
/// were heard from, how many talk to an admin door now, and whether the
/// clock the times depend on was set from a time server. What could not
/// be read is not known (BD-05).
fn metrics(s: &Settings, seen: &Seen) -> Vec<Metric> {
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    let wanted = !s.rules.is_empty() || !s.sites.is_empty();
    let table = match seen.ruleset {
        None => Reading::Unknown("the running firewall rules could not be read (it needs root)".into()),
        Some(_) => Reading::State {
            words: match (seen.running, wanted) {
                (true, _) => "running",
                (false, true) => "not running, but rules are set",
                (false, false) => "not needed: no rules",
            }
            .into(),
            good: Some(seen.running || !wanted),
        },
    };
    let heard =
        if seen.neighbours_read { count(seen.online.len()) } else { Reading::Unknown("the neighbour table could not be read".into()) };
    let admins = if seen.sockets_read { count(seen.admins.len()) } else { Reading::Unknown("the socket list could not be read".into()) };
    let clock = match &seen.clock {
        Some(clock) => Reading::State {
            words: if clock.synchronized { "set from a time server" } else { "not set from a time server" }.into(),
            good: Some(clock.synchronized),
        },
        None => Reading::Unknown("timedatectl could not be read".into()),
    };
    vec![
        Metric::new("rules_table", "Rules table", "nftables table inet wick_access", table),
        Metric::new("access_rules", "Rules", "per-device access schedules", count(s.rules.len())),
        Metric::new("sites_kept", "Sites kept from a device", "per-device domain blocks", count(s.sites.len())),
        Metric::new("devices_heard", "Devices heard from", "neighbour entries (ip neigh)", heard),
        Metric::new("at_an_admin_door", "Devices at an admin door now", "established sockets to admin ports", admins),
        Metric::new("clock_for_rules", "The clock the times use", "system clock synchronised (NTP)", clock),
    ]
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

/// The clocks time windows are matched on, when they are known: a router
/// that keeps UTC needs nothing more; otherwise its offset from UTC now.
pub fn clocks(seen: &Seen) -> Option<Clocks> {
    let clock = seen.clock.as_ref()?;
    if clock.is_utc() {
        return Some(Clocks::UTC);
    }
    let local = seen.utc_offset?;
    Some(Clocks { local, day: if clock.local_rtc { local } else { UtcOffset::UTC } })
}

/// What the plan says: times and the router's clock, and the owner's own
/// device.
pub fn notices(s: &Settings, seen: &Seen) -> Vec<String> {
    let mut said = Vec::new();
    match (seen.clock.as_ref(), clocks(seen)) {
        (Some(clock), _) if clock.is_utc() => {
            said.push(format!("Times are the router's clock ({}): exactly as written, all year.", clock.time_zone))
        }
        (Some(clock), Some(clocks)) => said.push(format!(
            "Times are the router's clock ({}, {} now). The kernel judges the day in {}, so each window is written on the days it falls on there. After a daylight-saving change the windows are an hour off until the rules are applied again.",
            clock.time_zone, clocks.local, clocks.day
        )),
        _ => said.push("The router's time zone could not be read; times are written as on a router that keeps UTC.".into()),
    }
    if !seen.sockets_read && !s.rules.is_empty() {
        said.push("Who is talking to this page could not be read (ss), so whether a rule names your own device is not known.".into());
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
    let mut rules = vec![Node::anchor("block-device"), Node::heading("Devices off the internet")];
    if s.rules.is_empty() {
        rules.push(Node::muted("None: every device may use the internet at any time."));
    } else {
        let rows = s
            .rules
            .iter()
            .map(|r| {
                let mac = r.device.to_string();
                let online: Vec<&str> = seen.online.iter().filter(|(m, _)| *m == mac).map(|(_, a)| a.as_str()).collect();
                let now = match (seen.neighbours_read, online.is_empty()) {
                    (false, _) => "not known (the neighbour table could not be read)".to_string(),
                    (true, true) => "not heard from lately".to_string(),
                    (true, false) => format!("online at {}", online.join(", ")),
                };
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
            c.time_zone,
            if c.is_set() { "set from the network" } else { "not set from the network yet" }
        ),
        None => "The router's clock could not be read.".to_string(),
    };
    rules.push(Node::muted(clock));
    rules.push(Node::muted(
        "A rule never blocks the router itself or the devices on the same home network: only traffic going out through the router.",
    ));
    if let (Some(written), Some(now)) = (seen.written_for, clocks(seen).map(|c| c.local)) {
        if written != now && s.rules.iter().any(|r| r.window.is_some()) {
            rules.push(Node::row(vec![
                Node::badge("an hour off", Status::Warning),
                Node::body(format!("The windows were written for {written}; the router's clock is {now} now (daylight saving), so they start and end at the wrong time until applied again. The plan below puts them right.")),
            ]));
        }
    }
    let mut table = vec![Node::heading("The rules' table")];
    let (word, status) = match (seen.ruleset.is_some(), seen.running) {
        (false, _) => ("not known (the running rules could not be read)", Status::Neutral),
        (true, true) => ("loaded", Status::Ok),
        (true, false) => ("not loaded", Status::Neutral),
    };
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
        Node::body("Sites kept from one device are caught by name, through the home network's dnsmasq: it puts the addresses a listed site answers with into that device's set as they are looked up. So a device that uses its own encrypted DNS (DNS over HTTPS in a browser, or a VPN) is never seen; an address the device learned before the rule, or before the rules were loaded again (which empties the sets), works until it looks the site up again; and an address that a big hosting or CDN company shares between many sites blocks all of them for that device."),
        Node::link("Blocklist (a site for every device)", Action::open("blocklist")),
        Node::body("Blocking by keyword or web address inside pages: not planned; encryption (HTTPS) hides them."),
    ];
    Node::column(vec![Node::card(rules), sites_card(s), Node::card(table), Node::card(limits)])
}

/// The sites kept from each device (the `sites` place).
fn sites_card(s: &Settings) -> Node<Action> {
    let mut card = vec![Node::anchor("sites"), Node::heading("Sites kept from one device")];
    if s.sites.is_empty() {
        card.push(Node::muted("None."));
    }
    for line in &s.sites {
        let sites: Vec<&str> = line.sites.iter().map(DomainName::as_str).collect();
        card.push(Node::body(format!("{} ({}): {}, and every name under them.", line.name, line.device, sites.join(", "))));
    }
    card.push(Node::muted("Caught once the device looks the site up through the router (see \"What a rule cannot stop\")."));
    Node::card(card)
}

/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(AccessRules).way(nftables::Nftables).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(matches!(on_board("devices_heard"), Some(Reading::Count(n)) if n >= 1), "{:?}", on_board("devices_heard"));
        assert_eq!(on_board("access_rules"), Some(Reading::Count(0)));
        assert!(matches!(on_board("clock_for_rules"), Some(Reading::State { .. })));
    }

    #[test]
    fn what_nobody_could_read_is_not_known() {
        let metrics = metrics(&Settings::default(), &Seen::default());
        for id in ["rules_table", "devices_heard", "at_an_admin_door", "clock_for_rules"] {
            assert!(metrics.iter().any(|m| m.id == id && matches!(m.reading, Reading::Unknown(_))), "{id}");
        }
    }

    fn rule(line: &str) -> Rule {
        parse_rule(line).unwrap_or_else(|e| panic!("{line}: {e}"))
    }

    #[test]
    fn a_rule_line_reads_back_as_written() {
        for line in [
            "bedtime 02:00:00:00:00:0e sun-thu 21:00-07:00",
            "console 02:00:00:00:00:0f always",
            "lunch 02:00:00:00:00:0e weekends 12:00-13:00",
        ] {
            assert_eq!(rule(line).line(), line);
        }
        assert_eq!(rule("x 02:00:00:00:00:0e mon-fri 08:00-15:00").line(), "x 02:00:00:00:00:0e weekdays 08:00-15:00");
        assert_eq!(rule("x 02:00:00:00:00:0e daily 08:00-15:00").line(), "x 02:00:00:00:00:0e daily 08:00-15:00");
    }

    #[test]
    fn days_wrap_around_the_week() {
        assert_eq!(Days::parse("fri-mon").map(|d| d.to_string()), Ok("fri-mon".into()));
        assert_eq!(Days::parse("sun-thu").map(|d| d.next_days().to_string()), Ok("weekdays".into()));
        assert_eq!(Days::parse("sat").map(|d| d.next_days().to_string()), Ok("sun".into()));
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
            w.nft_pieces(Clocks::UTC),
            [
                "meta day { \"Monday\", \"Tuesday\", \"Wednesday\", \"Thursday\", \"Sunday\" } meta hour \"21:00:00\"-\"23:59:59\"",
                "meta day { \"Monday\", \"Tuesday\", \"Wednesday\", \"Thursday\", \"Friday\" } meta hour \"00:00:00\"-\"06:59:59\"",
            ]
        );
        let until_midnight = rule("x 02:00:00:00:00:0e sat 20:00-00:00").window.unwrap_or_else(|| panic!("a window"));
        assert_eq!(until_midnight.nft_pieces(Clocks::UTC), ["meta day \"Saturday\" meta hour \"20:00:00\"-\"23:59:59\""]);
    }

    #[test]
    fn west_of_utc_a_window_is_written_on_the_days_the_kernel_judges() {
        let w = rule("bedtime 02:00:00:00:00:0e mon-fri 21:00-07:00").window.unwrap_or_else(|| panic!("a window"));
        let new_york = Clocks { local: UtcOffset::parse("-0500").unwrap_or_default(), day: UtcOffset::UTC };
        let weekdays_after = "{ \"Tuesday\", \"Wednesday\", \"Thursday\", \"Friday\", \"Saturday\" }";
        assert_eq!(
            w.nft_pieces(new_york),
            [
                format!("meta day {weekdays_after} meta hour \"21:00:00\"-\"23:59:59\""),
                format!("meta day {weekdays_after} meta hour \"00:00:00\"-\"06:59:59\""),
            ],
            "Monday 21:00 in New York is Tuesday 02:00 in UTC"
        );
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
        let unset = Seen { clock: Some(Clock { time_zone: "Etc/UTC".into(), synchronized: false, ..Clock::default() }), ..Seen::default() };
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
    fn a_sites_line_reads_back_and_bad_ones_say_why() {
        let line = "homework 02:00:00:00:00:0e example.com video.example";
        assert_eq!(parse_sites(line).map(|l| l.line()), Ok(line.to_string()));
        assert_eq!(parse_sites(line).map(|l| l.set(true)), Ok("site_homework_v6".to_string()));
        assert!(parse_sites("x 02:00:00:00:00:0e com").is_err_and(|e| e.contains("top-level")));
        assert!(parse_sites("x 02:00:00:00:00:0e").is_err());
        assert!(parse_sites("x 02:00:00:00:00:0e exa/mple.com").is_err());
    }

    #[test]
    fn an_unread_clock_refuses_time_windows_and_unread_lists_say_not_known() {
        let s = Settings { rules: vec![rule("x 02:00:00:00:00:0e mon 10:00-11:00")], ..Settings::default() };
        assert!(AccessRules.check(&s, &Seen::default()).iter().any(|p| p.says.contains("clock could not be read")));
        let always = Settings { rules: vec![rule("x 02:00:00:00:00:0e always")], ..Settings::default() };
        assert!(AccessRules.check(&always, &Seen::default()).is_empty());
        let text = page(&always, &Seen::default()).labels().join("\n");
        assert!(
            text.contains("not known (the neighbour table could not be read)") && text.contains("not known (the running rules"),
            "{text}"
        );
        assert!(!text.contains("not heard from lately"));
        assert!(notices(&always, &Seen::default()).iter().any(|n| n.contains("whether a rule names your own device is not known")));
    }

    #[test]
    fn a_hand_edited_file_with_a_bad_time_does_not_load() {
        assert!(serde_json::from_str::<TimeOfDay>("\"24:00\"").is_err());
        assert!(serde_json::from_str::<Days>("\"\"").is_err());
        assert!(serde_json::from_str::<Days>("\"mon-fri\"").is_ok());
    }
}
