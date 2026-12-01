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
//! What is read: both rule lists, both families' routes (which tables have
//! roads), `ip -j addr` (interface names) and the reverse-path filter
//! setting. What Apply does: one `ip [-6] rule add` or `del` per rule that
//! changes; undo puts back exactly what was there. Always high impact.

pub mod iproute2_rules;

use std::fmt;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Node, Parameter, Problem, Status, Tuning};

use crate::address_plan::Prefix;
use crate::net::IfName;
use crate::programs::ip::Rule;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "road-rules",
    title: "Road rules",
    expert: "Policy routing: ip rule priorities, selectors (from, to, iif, fwmark) and tables (RPDB)",
    summary: "Pick a different road map by who is sending or what kind of traffic it is.",
    parameters: &[FIRST_NUMBER, LAST_NUMBER, MOST_RULES],
    guide: include_str!("../../../../../docs/manual/road-rules.md"),
    source: file!(),
    wickd: wick_core::FromWickd {
        at_restart: wick_core::AtRestart::PlannedAgain { why: "ip rules live in the kernel" },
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
    /// Read `0x100/0xff00` or `0x100` (all bits count).
    pub fn parse(text: &str) -> Result<Mark, String> {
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
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:#x}/{:#x}", self.value, self.mask)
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
        if let Some(mark) = &self.mark {
            words.extend(["mark".into(), mark.to_string()]);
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
    pub source: String,
    pub notes: Vec<String>,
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
        if let Some(lines) = changes.get("rules") {
            s.rules.clear();
            for (number, line) in lines.lines().enumerate() {
                match parse_rule(line) {
                    Ok(rule) => s.rules.push(rule),
                    Err(why) => problems.push(Problem::about("rules", format!("Line {}: {why}", number + 1))),
                }
            }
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
            if mark.mask & foreign_masks != 0 {
                problems.push(problem(format!(
                    "its mask {:#x} shares bits with marks another program uses ({foreign_masks:#x}, Tailscale's on the board); choose bits nobody else uses, like 0xff00.",
                    mark.mask
                )));
            }
        }
    }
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
                matches.push(format!("mark {mark}/{}", r.fwmask.clone().unwrap_or_else(|| "0xffffffff".into())));
            }
            let then = match (&r.table, &r.action) {
                (Some(table), _) => {
                    let empty = table != "local" && table != "main" && table != "default" && !seen.has_roads(r.ipv6, table);
                    format!("use road map {table}{}", if empty { " (it has no roads: falls through to the next rule)" } else { "" })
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
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    let mut more = vec![Node::heading("Worth knowing")];
    if seen.reverse_path_filter == Some(1) && s.rules.iter().any(|r| r.from.is_some()) {
        more.push(Node::row(vec![
            Node::badge("strict check", Status::Warning),
            Node::body("The kernel's reverse-path check is strict (rp_filter 1): replies that come back on another road than the one their sender would use are dropped. With rules by sender, loose (2) is usually needed."),
        ]));
    }
    more.push(Node::body("A road map with no road for a packet lets it fall through to the next rule (in the end, the main map). \"else block\" stops it instead: use it for traffic that must never leave any other way."));
    more.push(Node::link("The road maps themselves (road map)", Action::open("road-map")));
    Node::column(vec![Node::card(now), Node::card(more)])
}

/// Typed text, made safe to repeat in a sentence.
fn shorten(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(60).collect()
}

/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(RoadRules).way(iproute2_rules::Iproute2Rules).build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::{fixture, ip};

    fn seen() -> Seen {
        let mut rules = ip::parse_rules(&fixture("ip-rule.json"), false).unwrap_or_default();
        rules.extend(ip::parse_rules(&fixture("ip-6-rule.json"), true).unwrap_or_default());
        Seen {
            rules,
            tables_with_roads: vec![(false, "52".into()), (false, "main".into())],
            interfaces: vec!["br-wick".into(), "wlx020000000a90".into(), "tailscale0".into()],
            ..Seen::default()
        }
    }

    fn says(lines: &str) -> String {
        let s = Settings { rules: lines.lines().filter_map(|l| parse_rule(l).ok()).collect(), ..Settings::default() };
        check(&s, &seen()).iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ")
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
