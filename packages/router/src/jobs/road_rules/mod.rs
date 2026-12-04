//! The road rules job: choose a different road map for some traffic.
//!
//! In plain words: the router can keep more than one road map (the road map
//! page shows them all). Road rules say which map a packet uses, by who sent
//! it or what kind of traffic it is: "the TV's traffic uses map 100, which
//! leads into the tunnel". The router reads the rules in order, by their
//! number, and the first rule that fits decides. A rule can also say "and if
//! that map has no road, stop the packet" (a kill switch), so the TV never
//! slips out the normal way when the tunnel is down.
//!
//! This file is the **job**: settings (the rules the owner added, and the
//! range of rule numbers wick may use), the form, the checks and the page
//! (every rule, whose it is). One way does it today, [`iproute2_rules`]:
//! `ip rule`.
//!
//! Expert terms: policy routing, the routing policy database (RPDB): rules
//! with a priority, selectors (`from`, `to`, `iif`, `fwmark/mask`) and an
//! action (`lookup <table>`, `unreachable`). The kernel's own rules are 0
//! (local), 32766 (main) and 32767 (default); Tailscale uses 5210 to 5270
//! and table 52 on the board. wick's rules live only in their own range
//! (10000 to 19999 unless changed), so they never collide with those, and a
//! rule wick does not own is never changed or removed (docs/standard.md
//! I-05). IPv4 and IPv6 have separate rule lists. A rule whose table has no
//! road falls through to the next rule, unless it says "else block".
//!
//! **Road marks** (architecture O17). The gatekeeper's "Roads by port or
//! protocol" put a road number 1 to 7 on traffic by its kind (games on
//! line 2, the TV through the tunnel), in the bits wick keeps for it
//! ([`crate::firewall::ROAD_MARK_MASK`]). A rule here matches one with
//! `mark road 2`, written to the kernel as `fwmark 0x02000000/0x07000000`
//! ([`crate::firewall::RoadMark::with_mask`]). The page names each road and
//! what the gatekeeper marks with it now. Other marks may not use wick's
//! bits, nor another program's (Tailscale's `0x00ff0000`).
//!
//! What is read: both rule lists, both families' routes (which tables have
//! roads), `ip -j addr` (interface names), the reverse-path filter setting
//! and the running firewall rules (which roads the gatekeeper marks). What
//! Apply does: one `ip [-6] rule add` or `del` per rule that changes; undo
//! puts back exactly what was there. Always high impact. With a rule list
//! that could not be read, nothing is planned and the page says "not
//! known" (a plan from an unread list could add a rule twice; round-2
//! board, BD-05).

pub mod iproute2_rules;

use std::fmt;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::address_plan::Prefix;
use crate::firewall::{RoadMark, ROAD_MARK_MASK, WICK_MARK_MASK};
use crate::net::IfName;
use crate::programs::ip::Rule;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "road-rules",
    title: "Road rules",
    expert: "Policy routing: ip rule priorities, selectors (from, to, iif, fwmark) and tables (RPDB)",
    summary: "Pick a different road map by who is sending or what kind of traffic it is.",
    parameters: &[FIRST_NUMBER, LAST_NUMBER, MOST_RULES],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/road-rules.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd {
        at_restart: wick_core::AtRestart::PlannedAgain { why: "ip rules live in the kernel", watched: false },
        // The gatekeeper's marks chain sets the road marks these rules match.
        needs_guard: Some("rules that match mark road 1 to 7 (the gatekeeper marks that traffic)"),
        ..wick_core::FromWickd::NOTHING
    },
};

pub const FIRST_NUMBER: Parameter = Parameter {
    key: "first_rule_number",
    label: "First rule number wick may use",
    help: "wick's road rules use numbers from here to the last one below, and never any other: the kernel's own rules (0, 32766, 32767) and other programs' (Tailscale: 5210 to 5270) stay theirs.",
    unit: "priority",
    default: 10_000,
    min: 1,
    max: 32_765,
};

pub const LAST_NUMBER: Parameter = Parameter {
    key: "last_rule_number",
    label: "Last rule number wick may use",
    help: "The end of wick's own range of rule numbers.",
    unit: "priority",
    default: 19_999,
    min: 1,
    max: 32_765,
};

pub const MOST_RULES: Parameter = Parameter {
    key: "most_rules",
    label: "Most road rules",
    help: "How many rules the list may hold.",
    unit: "rules",
    default: 64,
    min: 1,
    max: 1_024,
};

/// Rule numbers that belong to the kernel: local, main, default.
pub const KERNEL_RULES: [u32; 3] = [0, 32_766, 32_767];

/// The table numbers an owner may name: 1 to 252 (253 default, 254 main,
/// 255 local belong to the kernel), and "main".
const OWNER_TABLES: std::ops::RangeInclusive<u32> = 1..=252;

pub struct RoadRules;

/// A firewall mark and the bits of it that count: `0x100/0xff00`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub value: u32,
    pub mask: u32,
}

impl Mark {
    /// The mark of a road the gatekeeper sets (`mark road 2`).
    pub fn road(road: RoadMark) -> Mark {
        Mark { value: road.value(), mask: ROAD_MARK_MASK }
    }

    /// The road this mark is, if it is exactly one.
    pub fn as_road(&self) -> Option<RoadMark> {
        let number = u8::try_from(self.value >> ROAD_MARK_MASK.trailing_zeros()).ok()?;
        RoadMark::try_from(number).ok().filter(|road| Mark::road(*road) == *self)
    }

    /// Read `road 2` (two words), `0x100/0xff00` or `0x100` (all bits count).
    pub fn parse(text: &str) -> Result<Mark, String> {
        if let Some(number) = text.strip_prefix("road ") {
            let number: u8 = number.trim().parse().map_err(|_| format!("\"{}\" is not a road number from 1 to 7.", shorten(text)))?;
            return RoadMark::try_from(number).map(Mark::road);
        }
        let hex = |t: &str| t.strip_prefix("0x").filter(|h| !h.is_empty() && h.len() <= 8).and_then(|h| u32::from_str_radix(h, 16).ok());
        let (value, mask) = match text.split_once('/') {
            Some((v, m)) => (hex(v), hex(m)),
            None => (hex(text), Some(u32::MAX)),
        };
        let bad = || format!("\"{}\" is not a mark like 0x100/0xff00.", shorten(text));
        let (Some(value), Some(mask)) = (value, mask) else { return Err(bad()) };
        if mask == 0 || value & !mask != 0 || value == 0 {
            return Err(format!("{text}: the mark must be non-zero and fit inside its mask."));
        }
        Ok(Mark { value, mask })
    }
}

impl fmt::Display for Mark {
    /// As `ip rule` takes it: a road's mark as [`RoadMark::with_mask`]
    /// writes it, any other as `0x100/0xff00`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.as_road() {
            Some(road) => f.write_str(&road.with_mask()),
            None => write!(f, "{:#x}/{:#x}", self.value, self.mask),
        }
    }
}

/// One road rule the owner added.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadRule {
    /// Its number: lower is read first.
    pub priority: u32,
    /// An IPv6 rule (IPv4 otherwise).
    pub ipv6: bool,
    /// Packets from these addresses.
    pub from: Option<Prefix>,
    /// Packets to these addresses.
    pub to: Option<Prefix>,
    /// Packets arriving on this interface.
    pub arriving: Option<IfName>,
    /// Packets a firewall marked so.
    pub mark: Option<Mark>,
    /// The road map to use: "main" or 1 to 252.
    pub table: String,
    /// When that map has no road, stop the packet (an `unreachable` rule
    /// right after, at priority + 1): the kill switch.
    pub else_block: bool,
}

impl RoadRule {
    /// As the owner writes it: `10010 from 10.77.0.50/32 use 100 else block`.
    pub fn line(&self) -> String {
        let mut words = vec![self.priority.to_string()];
        if let Some(from) = &self.from {
            words.extend(["from".into(), from.to_string()]);
        }
        if let Some(to) = &self.to {
            words.extend(["to".into(), to.to_string()]);
        }
        if let Some(arriving) = &self.arriving {
            words.extend(["in".into(), arriving.to_string()]);
        }
        match self.mark.as_ref().map(|m| (m, m.as_road())) {
            Some((_, Some(road))) => words.extend(["mark".into(), "road".into(), u8::from(road).to_string()]),
            Some((mark, None)) => words.extend(["mark".into(), mark.to_string()]),
            None => {}
        }
        words.extend(["use".into(), self.table.clone()]);
        if self.else_block {
            words.extend(["else".into(), "block".into()]);
        }
        if self.ipv6 && self.from.is_none() && self.to.is_none() {
            words.push("ipv6".into());
        }
        words.join(" ")
    }
}

/// Read one line. Plain words (`in`, `mark`, `use`) and expert ones (`iif`,
/// `fwmark`, `lookup`, `table`) both work.
pub fn parse_rule(line: &str) -> Result<RoadRule, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let Some((number, rest)) = words.split_first() else { return Err("the line is empty.".into()) };
    let priority =
        number.parse::<u32>().map_err(|_| format!("a rule starts with its number, like 10010; \"{}\" is not one.", shorten(number)))?;
    let mut rule =
        RoadRule { priority, ipv6: false, from: None, to: None, arriving: None, mark: None, table: String::new(), else_block: false };
    let mut rest = rest.iter();
    while let Some(word) = rest.next() {
        if *word == "ipv6" {
            rule.ipv6 = true;
            continue;
        }
        let value = rest.next().ok_or_else(|| format!("\"{}\" needs a value after it.", shorten(word)))?;
        match *word {
            "from" => rule.from = Some(Prefix::parse(value)?),
            "to" => rule.to = Some(Prefix::parse(value)?),
            "in" | "iif" => rule.arriving = Some(IfName::parse(value)?),
            "mark" | "fwmark" if *value == "road" => {
                let number = rest.next().ok_or("\"mark road\" needs a road number from 1 to 7 after it.")?;
                rule.mark = Some(Mark::parse(&format!("road {number}"))?);
            }
            "mark" | "fwmark" => rule.mark = Some(Mark::parse(value)?),
            "use" | "lookup" | "table" => rule.table = parse_table(value)?,
            "else" if *value == "block" => rule.else_block = true,
            other => {
                return Err(format!("\"{}\" is not a word a rule understands (from, to, in, mark, use, else block, ipv6).", shorten(other)))
            }
        }
    }
    if rule.table.is_empty() {
        return Err("say which road map to use: use main, or use 100.".into());
    }
    if rule.from.is_none() && rule.to.is_none() && rule.arriving.is_none() && rule.mark.is_none() {
        return Err("a rule needs something to match (from, to, in or mark); one that matches everything would move all traffic.".into());
    }
    let families: Vec<bool> = [rule.from, rule.to].iter().flatten().map(Prefix::is_ipv6).collect();
    if families.windows(2).any(|w| w[0] != w[1]) {
        return Err("from and to must both be IPv4 or both IPv6.".into());
    }
    if let Some(first) = families.first() {
        if rule.ipv6 && !first {
            return Err("an ipv6 rule cannot match IPv4 addresses.".into());
        }
        rule.ipv6 = *first;
    }
    Ok(rule)
}

/// "main" (or 254), or a number from 1 to 252.
fn parse_table(value: &str) -> Result<String, String> {
    if value == "main" || value == "254" {
        return Ok("main".into());
    }
    match value.parse::<u32>() {
        Ok(n) if OWNER_TABLES.contains(&n) && n.to_string() == value => Ok(n.to_string()),
        _ => Err(format!("road map \"{}\" must be main or a number from 1 to 252.", shorten(value))),
    }
}

/// What the owner wants. Stored as `road-rules.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub rules: Vec<RoadRule>,
    #[serde(default)]
    pub tuning: Tuning,
}

/// What the machine is doing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// Every rule, both families.
    pub rules: Vec<Rule>,
    /// Tables that hold at least one road, per family: (ipv6, table).
    pub tables_with_roads: Vec<(bool, String)>,
    /// The machine's interfaces.
    pub interfaces: Vec<String>,
    /// `net.ipv4.conf.all.rp_filter`: 1 is strict, 2 loose.
    pub reverse_path_filter: Option<u8>,
    /// The connections the roads to the internet leave by.
    pub uplinks: Vec<String>,
    /// The router's own networks that hold a public IPv6 address
    /// (2000::/3) on a connection that is not an uplink: then their
    /// devices have public IPv6 addresses too.
    pub public_ipv6_at_home: Vec<String>,
    /// The check the kernel uses on each uplink and each interface a rule
    /// arrives on: the larger of `all` and the interface's own (NW-11).
    pub reverse_path_by: Vec<(String, u8)>,
    /// Both rule lists could be read: only then is a missing rule a fact.
    pub rules_read: bool,
    /// Both families' routes could be read: only then is an empty table a fact.
    pub routes_read: bool,
    /// The roads the gatekeeper marks now, from its running rules' reasons
    /// (`road 2 for games: udp 3074-3076`); `None` when they could not be read.
    pub marked: Option<Vec<String>>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Seen {
    /// The interfaces whose own reverse-path setting counts: each uplink and
    /// each interface a rule arrives on (`iif`), once each.
    pub fn checked_interfaces(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for name in self.uplinks.iter().chain(self.rules.iter().filter_map(|r| r.iif.as_ref())) {
            if !out.contains(name) {
                out.push(name.clone());
            }
        }
        out
    }

    /// Where the check is strict: `all` itself, or each interface whose
    /// larger value is 1 (the kernel's rule, ip-sysctl.rst "rp_filter").
    pub fn strict_interfaces(&self) -> Vec<String> {
        let mut strict: Vec<String> = self.reverse_path_by.iter().filter(|(_, v)| *v == 1).map(|(i, _)| i.clone()).collect();
        if self.reverse_path_by.is_empty() && self.reverse_path_filter == Some(1) {
            strict.push("every interface (conf/all)".into());
        }
        strict
    }
}

impl Seen {
    fn has_roads(&self, ipv6: bool, table: &str) -> bool {
        self.tables_with_roads.iter().any(|(family, t)| *family == ipv6 && t == table)
    }
}

impl Job for RoadRules {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let lines: Vec<String> = s.rules.iter().map(RoadRule::line).collect();
        let most = usize::try_from(s.tuning.get(&MOST_RULES)).unwrap_or(0);
        let mut fields = vec![Field::new(
            "rules",
            "Your road rules",
            "ip rule: <priority> [from <prefix>] [to <prefix>] [iif <if>] [fwmark <v/m>] lookup <table> [else block] [ipv6]",
            "One rule per line: its number (lower is read first), what it matches (from, to, in, mark), which road map to use, and \"else block\" to stop the traffic when that map has no road.",
            FieldKind::Lines { example: "10010 from 10.77.0.50/32 use 100 else block".into(), max_lines: most },
            lines.join("\n"),
        )];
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
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        check(settings, seen)
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(settings, seen)
    }
}

/// The numbers road rules measure now: the rules on the machine and the
/// owner's, the road maps that hold roads, the roads the gatekeeper marks,
/// and how strictly the kernel checks where packets come from. Each is not
/// known when its source could not be read.
fn metrics(s: &Settings, seen: &Seen) -> Vec<Metric> {
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    let rules = if seen.rules_read { count(seen.rules.len()) } else { Reading::Unknown("the rule lists could not be read".into()) };
    let maps = if seen.routes_read {
        let mut tables: Vec<&str> = seen.tables_with_roads.iter().map(|(_, t)| t.as_str()).collect();
        tables.sort_unstable();
        tables.dedup();
        count(tables.len())
    } else {
        Reading::Unknown("the roads could not be read".into())
    };
    let marked = match &seen.marked {
        Some(marked) => count(marked.len()),
        None => Reading::Unknown("the gatekeeper's running rules could not be read".into()),
    };
    let check = match seen.reverse_path_filter {
        Some(0) => Reading::State { words: "off".into(), good: None },
        Some(1) => Reading::State { words: "strict".into(), good: None },
        Some(2) => Reading::State { words: "loose".into(), good: None },
        Some(other) => Reading::State { words: other.to_string(), good: None },
        None => Reading::Unknown("net.ipv4.conf.all.rp_filter could not be read".into()),
    };
    vec![
        Metric::new("rules_on_machine", "Rules on the machine", "policy routing rules (ip rule, both families)", rules),
        Metric::new("rules_owned", "Your rules", "road rules in this job's settings", count(s.rules.len())),
        Metric::new("road_maps_with_roads", "Road maps with roads", "routing tables holding routes", maps),
        Metric::new("roads_marked", "Roads the gatekeeper marks", "fwmark rules in table inet wick_gatekeeper", marked),
        Metric::new("source_check", "Where-from check", "reverse path filter (rp_filter, all)", check),
    ]
}

/// A kill switch by a device's IPv4 address leaks its IPv6 traffic while
/// the home has public IPv6: those packets match no IPv4 rule and leave
/// the normal way (round-3 judging, NW3-08). Each IPv4 rule from an address
/// with "else block" then needs an IPv6 rule to the same road map with
/// "else block" too.
fn ipv6_leaks(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let Some(home) = seen.public_ipv6_at_home.first() else { return Vec::new() };
    let covered = |table: &str| s.rules.iter().any(|r| r.ipv6 && r.else_block && r.table == table);
    s.rules
        .iter()
        .filter(|r| !r.ipv6 && r.else_block && r.from.is_some() && !covered(&r.table))
        .map(|r| {
            Problem::about(
                "rules",
                format!(
                    "{}: the kill switch holds IPv4 only, but the home has public IPv6 ({home} holds an address in 2000::/3), so this device's IPv6 traffic would leave the normal way. Add the same rule for its IPv6 addresses (ipv6 ... use {} else block), or mark the device by its hardware address on the Gatekeeper page (Roads by port or protocol) and match mark road N here, which holds both families, or turn public IPv6 off for the home (Next-generation addresses).",
                    r.line(),
                    r.table
                ),
            )
        })
        .collect()
}

/// wick's range of rule numbers, from the parameters.
pub fn range(s: &Settings) -> std::ops::RangeInclusive<u32> {
    let number = |p: &Parameter| u32::try_from(s.tuning.get(p)).unwrap_or(0);
    number(&FIRST_NUMBER)..=number(&LAST_NUMBER)
}

/// Who a rule belongs to, in words.
pub fn owner(rule: &Rule, wick: &std::ops::RangeInclusive<u32>) -> &'static str {
    if wick.contains(&rule.priority) {
        "wick"
    } else if KERNEL_RULES.contains(&rule.priority) {
        "the kernel"
    } else if (5_210..=5_270).contains(&rule.priority) || rule.table.as_deref() == Some("52") {
        "Tailscale"
    } else {
        "another program"
    }
}

fn check(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    let wick = range(s);
    if wick.is_empty() {
        return vec![Problem::about("first_rule_number", "The first rule number must not be after the last.")];
    }
    if let Some(taken) = KERNEL_RULES.iter().find(|n| wick.contains(n)) {
        problems.push(Problem::about("first_rule_number", format!("wick's range holds {taken}, one of the kernel's own rules.")));
    }
    if let Some(foreign) = seen.rules.iter().find(|r| wick.contains(&r.priority) && !iproute2_rules::understood(r)) {
        problems.push(Problem::about(
            "first_rule_number",
            format!("Rule {} sits in wick's range but uses selectors this page does not know; it is not wick's. Move wick's range, or move that rule.", foreign.priority),
        ));
    }
    let foreign_masks: u32 = seen
        .rules
        .iter()
        .filter(|r| !wick.contains(&r.priority))
        .filter_map(|r| r.fwmask.as_deref().and_then(hex))
        .fold(0, |all, m| all | m);
    for (index, rule) in s.rules.iter().enumerate() {
        let problem = |says: String| Problem::about("rules", format!("{}: {says}", rule.line()));
        let numbers: Vec<u32> = if rule.else_block { vec![rule.priority, rule.priority.saturating_add(1)] } else { vec![rule.priority] };
        if numbers.iter().any(|n| !wick.contains(n)) {
            problems.push(problem(format!(
                "its number must be from {} to {} (wick's range{}).",
                wick.start(),
                wick.end(),
                if rule.else_block { "; else block also takes the next number" } else { "" }
            )));
        }
        let taken_by_another = s.rules[..index].iter().filter(|r| r.ipv6 == rule.ipv6).any(|r| {
            let theirs: Vec<u32> = if r.else_block { vec![r.priority, r.priority + 1] } else { vec![r.priority] };
            theirs.iter().any(|n| numbers.contains(n))
        });
        if taken_by_another {
            problems.push(problem("another rule of the same family already uses this number.".into()));
        }
        for range in [rule.from, rule.to].iter().flatten() {
            if !range.is_network() {
                problems
                    .push(problem(format!("{range} has bits set after the prefix; write the whole network, like {}.", range.network())));
            }
        }
        if let Some(arriving) = &rule.arriving {
            if !seen.interfaces.iter().any(|i| i == arriving.as_str()) {
                problems.push(problem(format!("{arriving} is not an interface this router has.")));
            }
        }
        if let Some(mark) = &rule.mark {
            if mark.as_road().is_none() && mark.mask & WICK_MARK_MASK != 0 {
                problems.push(problem(format!(
                    "its mask {:#x} uses the bits wick keeps for its own marks ({WICK_MARK_MASK:#010x}); for a road the gatekeeper marks, write mark road 1 to 7.",
                    mark.mask
                )));
            }
            if mark.mask & foreign_masks != 0 {
                problems.push(problem(format!(
                    "its mask {:#x} shares bits with marks another program uses ({foreign_masks:#x}, Tailscale's on the board); choose bits nobody else uses, like 0xff00.",
                    mark.mask
                )));
            }
        }
    }
    problems.extend(ipv6_leaks(s, seen));
    let most = usize::try_from(s.tuning.get(&MOST_RULES)).unwrap_or(0);
    if s.rules.len() > most {
        problems.push(Problem::about("rules", format!("At most {most} rules (the parameter \"Most road rules\").")));
    }
    problems
}

/// `0x80000` as a number.
pub fn hex(text: &str) -> Option<u32> {
    u32::from_str_radix(text.strip_prefix("0x")?, 16).ok()
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let wick = range(s);
    let mut rules: Vec<&Rule> = seen.rules.iter().collect();
    rules.sort_by_key(|r| (r.priority, r.ipv6));
    let rows = rules
        .iter()
        .map(|r| {
            let mut matches = Vec::new();
            if let Some(from) = r.from() {
                matches.push(format!("from {from}"));
            }
            if let Some(to) = r.to() {
                matches.push(format!("to {to}"));
            }
            if let Some(iif) = &r.iif {
                matches.push(format!("arriving on {iif}"));
            }
            if let Some(mark) = &r.fwmark {
                let mask = r.fwmask.clone().unwrap_or_else(|| "0xffffffff".into());
                let road = hex(mark).zip(hex(&mask)).and_then(|(value, mask)| Mark { value, mask }.as_road());
                matches.push(match road {
                    Some(road) => format!("mark road {} ({})", u8::from(road), road.with_mask()),
                    None => format!("mark {mark}/{mask}"),
                });
            }
            let then = match (&r.table, &r.action) {
                (Some(table), _) => {
                    let special = table == "local" || table == "main" || table == "default";
                    let empty = !special && seen.routes_read && !seen.has_roads(r.ipv6, table);
                    let unknown = !special && !seen.routes_read;
                    let note = if empty {
                        " (it has no roads: falls through to the next rule)"
                    } else if unknown {
                        " (whether it has roads is not known: the routes could not be read)"
                    } else {
                        ""
                    };
                    format!("use road map {table}{note}")
                }
                (None, Some(action)) => format!("stop ({action})"),
                _ => "?".to_string(),
            };
            let who = owner(r, &wick);
            vec![
                Node::body(r.priority.to_string()),
                Node::muted(if r.ipv6 { "IPv6" } else { "IPv4" }),
                Node::body(if matches.is_empty() { "everything".to_string() } else { matches.join(", ") }),
                Node::body(then),
                Node::badge(who, if who == "wick" { Status::Ok } else { Status::Neutral }),
            ]
        })
        .collect();
    let columns = vec![
        ColumnName::new("number", "priority"),
        ColumnName::new("family", "family"),
        ColumnName::new("matches", "selector"),
        ColumnName::new("then", "action"),
        ColumnName::new("whose", "owner"),
    ];
    let mut now = vec![
        Node::anchor("by-device"),
        Node::heading("Road rules now, in the order they are read"),
        Node::Table { columns, rows },
        Node::muted(format!("wick's rules use numbers {} to {}; every other rule is shown and never changed.", wick.start(), wick.end())),
        Node::muted(format!("Read from: {}.", seen.source)),
    ];
    if !seen.rules_read {
        now.push(Node::row(vec![
            Node::badge("not known", Status::Neutral),
            Node::body("The rule lists could not be read, so the table above may miss rules; nothing can be planned until they can."),
        ]));
    }
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let mut more = vec![Node::anchor("marks"), Node::heading("Roads by mark")];
    more.push(Node::body(format!(
        "The gatekeeper's \"Roads by port or protocol\" put road 1 to 7 on traffic by its kind, in the bits {ROAD_MARK_MASK:#010x}. A rule here with mark road 2 (fwmark {}) picks that road's map; with else block, that traffic never leaves another way.",
        RoadMark::try_from(2).map(RoadMark::with_mask).unwrap_or_default()
    )));
    match &seen.marked {
        Some(roads) if roads.is_empty() => more.push(Node::muted("The gatekeeper marks no road now.")),
        Some(roads) => more.push(Node::body(format!("The gatekeeper marks now: {}.", roads.join("; ")))),
        None => more.push(Node::muted("Which roads the gatekeeper marks now is not known: the running firewall rules could not be read.")),
    }
    more.push(Node::link("The gatekeeper's roads by port or protocol", Action::open("gatekeeper")));
    more.push(Node::heading("Worth knowing"));
    let strict = seen.strict_interfaces();
    if !strict.is_empty() && s.rules.iter().any(|r| r.from.is_some()) {
        more.push(Node::row(vec![
            Node::badge("strict check", Status::Warning),
            Node::body(format!("The kernel's reverse-path check is strict (rp_filter 1) on {}: replies that come back on another road than the one their sender would use are dropped. With rules by sender, loose (2) is usually needed.", strict.join(", "))),
        ]));
    }
    more.push(Node::body("A road map with no road for a packet lets it fall through to the next rule (in the end, the main map). \"else block\" stops it instead: use it for traffic that must never leave any other way."));
    more.push(Node::link("The road maps themselves (road map)", Action::open("road-map")));
    Node::column(vec![Node::card(now), Node::card(more)])
}

/// Typed text, made safe to repeat in a sentence.
fn shorten(text: &str) -> String {
    wick_core::plan::shown(text, wick_core::plan::ECHO_MOST)
}

/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(RoadRules).way(iproute2_rules::Iproute2Rules).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(matches!(on_board("rules_on_machine"), Some(Reading::Count(n)) if n >= 3), "{:?}", on_board("rules_on_machine"));
        assert_eq!(on_board("rules_owned"), Some(Reading::Count(0)));
    }

    #[test]
    fn rules_nobody_could_read_are_not_known() {
        let metrics = metrics(&Settings::default(), &Seen::default());
        for id in ["rules_on_machine", "road_maps_with_roads", "roads_marked", "source_check"] {
            assert!(metrics.iter().any(|m| m.id == id && matches!(m.reading, Reading::Unknown(_))), "{id}");
        }
    }
    use crate::programs::{fixture, ip};

    fn seen() -> Seen {
        let mut rules = ip::parse_rules(&fixture("ip-rule.json"), false).unwrap_or_default();
        rules.extend(ip::parse_rules(&fixture("ip-6-rule.json"), true).unwrap_or_default());
        Seen {
            rules,
            tables_with_roads: vec![(false, "52".into()), (false, "main".into())],
            interfaces: vec!["br-wick".into(), "wlx020000000a90".into(), "tailscale0".into()],
            rules_read: true,
            routes_read: true,
            ..Seen::default()
        }
    }

    fn says(lines: &str) -> String {
        let s = Settings { rules: lines.lines().filter_map(|l| parse_rule(l).ok()).collect(), ..Settings::default() };
        check(&s, &seen()).iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn an_ipv4_kill_switch_is_refused_while_the_home_has_public_ipv6_unless_an_ipv6_rule_holds_it_too() {
        let rules = |lines: &str| Settings { rules: lines.lines().filter_map(|l| parse_rule(l).ok()).collect(), ..Settings::default() };
        let public = Seen { public_ipv6_at_home: vec!["br-wick".into()], ..seen() };
        let ipv4_only = rules("10010 from 10.77.0.50/32 use 100 else block");
        let said: Vec<String> = check(&ipv4_only, &public).into_iter().map(|p| p.says).collect();
        assert!(said.iter().any(|s| s.contains("the kill switch holds IPv4 only")), "{said:?}");
        assert!(check(&ipv4_only, &seen()).is_empty(), "no public IPv6 at home, no leak");
        let both = rules("10010 from 10.77.0.50/32 use 100 else block\n10012 from 2001:db8:1::50/128 use 100 else block");
        let said: Vec<String> = check(&both, &public).into_iter().map(|p| p.says).collect();
        assert!(!said.iter().any(|s| s.contains("IPv4 only")), "{said:?}");
    }

    #[test]
    fn a_rule_reads_in_plain_or_expert_words() {
        let plain = parse_rule("10010 from 10.77.0.50/32 in br-wick mark 0x100/0xff00 use 100 else block");
        let expert = parse_rule("10010 from 10.77.0.50/32 iif br-wick fwmark 0x100/0xff00 lookup 100 else block");
        assert_eq!(plain, expert);
        assert_eq!(plain.map(|r| r.line()), Ok("10010 from 10.77.0.50/32 in br-wick mark 0x100/0xff00 use 100 else block".to_string()));
        assert_eq!(parse_rule("10020 from fd00::/64 use main").map(|r| r.ipv6), Ok(true));
    }

    #[test]
    fn a_badly_written_rule_says_what_is_wrong() {
        assert!(parse_rule("10010 use 100").is_err_and(|e| e.contains("needs something to match")));
        assert!(parse_rule("10010 from 10.77.0.50/32").is_err_and(|e| e.contains("which road map")));
        assert!(parse_rule("10010 from 10.77.0.50/32 use 255").is_err_and(|e| e.contains("main or a number")));
        assert!(parse_rule("10010 from 10.77.0.50/32 to fd00::/64 use 100").is_err_and(|e| e.contains("both be IPv4 or both IPv6")));
        assert!(parse_rule("10010 from 10.77.0.50/32 mark 0x100/0x0f use 100").is_err_and(|e| e.contains("fit inside its mask")));
        assert!(parse_rule("x from 10.77.0.50/32 use 100").is_err_and(|e| e.contains("starts with its number")));
        assert!(parse_rule("10010 in ../../etc use 100").is_err());
        assert!(parse_rule("10010 from 10.77.0.50/32 use 100 goto 5").is_err_and(|e| e.contains("not a word")));
    }

    #[test]
    fn a_good_rule_in_wicks_range_passes() {
        assert_eq!(says("10010 from 10.77.0.50/32 use 100 else block"), "");
    }

    #[test]
    fn numbers_outside_wicks_range_are_refused_so_tailscales_and_the_kernels_stay_theirs() {
        assert!(says("5230 from 10.77.0.50/32 use 100").contains("must be from 10000 to 19999"));
        assert!(says("32766 from 10.77.0.50/32 use 100").contains("must be from 10000 to 19999"));
        assert!(says("19999 from 10.77.0.50/32 use 100 else block").contains("also takes the next number"));
    }

    #[test]
    fn two_rules_of_one_family_cannot_share_a_number() {
        assert!(says("10010 from 10.77.0.50/32 use 100 else block\n10011 from 10.77.0.51/32 use 100").contains("already uses this number"));
        assert_eq!(says("10010 from 10.77.0.50/32 use 100\n10010 from fd00::/64 use 100"), "", "IPv4 and IPv6 have separate lists");
    }

    #[test]
    fn a_mark_may_not_share_bits_with_tailscales() {
        assert!(says("10010 mark 0x10000/0xff0000 use 100").contains("shares bits with marks another program uses (0xff0000"));
        assert_eq!(says("10010 mark 0x100/0xff00 use 100"), "");
    }

    #[test]
    fn a_road_mark_reads_as_mark_road_and_goes_to_the_kernel_with_wicks_mask() {
        let rule = parse_rule("10030 mark road 2 use 202 else block").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(rule.mark, Some(Mark { value: 0x0200_0000, mask: 0x0700_0000 }));
        assert_eq!(rule.line(), "10030 mark road 2 use 202 else block");
        assert_eq!(rule.mark.map(|m| m.to_string()), RoadMark::try_from(2).map(|r| r.with_mask()).ok());
        assert_eq!(parse_rule("10030 fwmark 0x2000000/0x7000000 use 202").map(|r| r.line()), Ok("10030 mark road 2 use 202".into()));
        assert!(parse_rule("10030 mark road 9 use 202").is_err());
        assert!(parse_rule("10030 mark road").is_err());
        assert_eq!(says("10030 mark road 2 use 100"), "");
        assert!(says("10030 mark 0x1000000/0xf000000 use 100").contains("the bits wick keeps for its own marks"));
        assert!(
            says("10030 mark 0x10000000/0xf0000000 use 100").contains("the bits wick keeps for its own marks"),
            "load balancing's arrival marks are wick's too"
        );
    }

    #[test]
    fn host_bits_and_unknown_interfaces_are_refused() {
        assert!(says("10010 from 10.77.0.5/24 use 100").contains("bits set after the prefix"));
        assert!(says("10010 in eth9 use 100").contains("not an interface this router has"));
    }

    #[test]
    fn wicks_range_must_run_forward_and_may_end_just_below_the_kernels() {
        let mut s = Settings::default();
        s.tuning.set(&LAST_NUMBER, 32_765);
        s.tuning.set(&FIRST_NUMBER, 30_000);
        assert!(check(&s, &seen()).is_empty());
        let mut t = Settings::default();
        t.tuning.set(&FIRST_NUMBER, 20_000);
        assert!(check(&t, &seen())[0].says.contains("must not be after the last"));
    }

    #[test]
    fn the_page_shows_every_rule_with_its_owner_and_empty_tables() {
        let mut s = seen();
        s.rules.extend(ip::parse_rules(r#"[{"priority":10010,"src":"10.77.0.50","table":"100"}]"#, false).unwrap_or_default());
        let text = page(&Settings::default(), &s).labels().join("\n");
        for expected in [
            "Tailscale",
            "the kernel",
            "wick",
            "use road map 52",
            "stop (unreachable)",
            "mark 0x80000/0xff0000",
            "use road map 100 (it has no roads",
        ] {
            assert!(text.contains(expected), "{expected} in {text}");
        }
    }
}
