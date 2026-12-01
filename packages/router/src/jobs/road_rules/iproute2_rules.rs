//! The iproute2 way of keeping road rules: `ip rule`.
//!
//! What it reads: `ip -j rule` and `ip -j -6 rule` (the two rule lists),
//! `ip -j -4 route show table all` and `ip -j -6 route show table all`
//! (which road maps have roads), `ip -j addr` (interface names),
//! `/proc/sys/net/ipv4/conf/all/rp_filter` (the reverse-path check), then
//! `conf/<interface>/rp_filter` for each uplink and each interface a rule
//! arrives on (the kernel uses the larger of `all` and the interface's own,
//! Linux `Documentation/networking/ip-sysctl.rst`, "rp_filter"; NW-11), and
//! `nft -j list ruleset` (which roads the gatekeeper marks now, by its
//! rules' reasons; it needs root, and without it the page says not known).
//!
//! Which rules are wick's: those whose number is in wick's range (the job's
//! two parameters, 10000 to 19999 unless changed). A rule there that uses a
//! selector this page does not know (`uidrange`, `ipproto`, `not`,
//! `suppress_prefixlength`...) is refused, never touched; every rule outside
//! the range is only shown.
//!
//! What Apply does: one step per kernel rule that changes, removals first,
//! then additions in number order (so a rule's "else block" comes after its
//! lookup). An added rule runs `ip [-6] rule add priority <n> [from ..] [to
//! ..] [iif ..] [fwmark v/m] lookup <table>` (or `unreachable` for else
//! block); undo deletes exactly that rule. A removed rule runs `ip [-6] rule
//! del ...` with its selectors as read; undo adds it back exactly so.
//!
//! The trade-off: changes take effect at once with nothing extra installed;
//! the kernel forgets the rules when the router restarts.

use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{hex, range, Mark, RoadRule, RoadRules, Seen, Settings};
use crate::address_plan::Prefix;
use crate::net::IfName;
use crate::programs::ip::{self, Rule};
use crate::programs::nft;

/// The kernel's reverse-path check for every interface.
const RP_FILTER: &str = "/proc/sys/net/ipv4/conf/all/rp_filter";

/// One interface's own reverse-path setting.
const RP_FILTER_OF: &str = "/proc/sys/net/ipv4/conf/*/rp_filter";

/// `/proc/sys/net/ipv4/conf/<interface>/rp_filter`, for a checked name.
fn rp_filter_of(interface: &str) -> Option<Look> {
    crate::net::is_interface_name(interface).then(|| Look::file(&RP_FILTER_OF.replace('*', interface)))
}

/// Fields `ip -j rule` prints that this way does not model: a rule with any
/// of them is not wick's to change.
const UNKNOWN_SELECTORS: &[&str] = &[
    "not",
    "oif",
    "uidrange",
    "ipproto",
    "sport",
    "dport",
    "suppress_prefixlength",
    "suppress_ifgroup",
    "goto",
    "realms",
    "tos",
    "l3mdev",
    "nat",
];

pub const WAY: WayAbout = WayAbout {
    job: "road-rules",
    id: "iproute2-rules",
    title: "iproute2 (ip rule)",
    trade_off: "Takes effect at once with nothing extra installed, and matches by sender, destination, arriving interface or firewall mark; the kernel forgets the rules when the router restarts.",
    reads: &[
        ip::READ_RULES_V4,
        ip::READ_RULES_V6,
        ip::READ_ROUTES_V4,
        ip::READ_ROUTES_V6,
        ip::READ_ADDRESSES,
        Allow::File { path: RP_FILTER },
        Allow::File { path: RP_FILTER_OF },
        nft::READ_RULESET,
    ],
    changes: &[
        Change::high(Allow::Program { program: "ip", args: &["rule", "add", "priority", "*", "…"] }, "sends matching traffic to another road map, or stops it"),
        Change::high(Allow::Program { program: "ip", args: &["rule", "del", "priority", "*", "…"] }, "removes a road rule: its traffic goes back to the main road map"),
        Change::high(Allow::Program { program: "ip", args: &["-6", "rule", "add", "priority", "*", "…"] }, "sends matching IPv6 traffic to another road map, or stops it"),
        Change::high(Allow::Program { program: "ip", args: &["-6", "rule", "del", "priority", "*", "…"] }, "removes an IPv6 road rule"),
    ],
    needs: &[Need { thing: Thing::Program("ip"), why: "reads and changes the road rules", install: "apt install iproute2" }],
    source: file!(),
};

pub struct Iproute2Rules;

/// What a kernel rule does.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Act {
    Lookup(String),
    Unreachable,
}

/// One kernel rule in the shape wick writes and compares: parsed values,
/// never text.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Spec {
    ipv6: bool,
    priority: u32,
    from: Option<String>,
    to: Option<String>,
    iif: Option<String>,
    mark: Option<Mark>,
    act: Act,
}

impl Spec {
    /// `[-6] rule <verb> priority <n> [from ..] [to ..] [iif ..] [fwmark ..] (lookup <t> | unreachable)`
    fn command(&self, verb: &str) -> Command {
        let mut args: Vec<String> = Vec::new();
        if self.ipv6 {
            args.push("-6".into());
        }
        args.extend(["rule".into(), verb.into(), "priority".into(), self.priority.to_string()]);
        for (word, value) in [("from", &self.from), ("to", &self.to), ("iif", &self.iif)] {
            if let Some(value) = value {
                args.extend([word.to_string(), value.clone()]);
            }
        }
        if let Some(mark) = &self.mark {
            args.extend(["fwmark".into(), mark.to_string()]);
        }
        match &self.act {
            Act::Lookup(table) => args.extend(["lookup".into(), table.clone()]),
            Act::Unreachable => args.push("unreachable".into()),
        }
        Command::program_with("ip", args)
    }

    fn says(&self) -> String {
        let shown = self.command("x").shown();
        shown.trim_start_matches("ip ").trim_start_matches("-6 ").trim_start_matches("rule x ").to_string()
    }
}

/// The kernel rules one road rule makes: its lookup, and "else block" as an
/// `unreachable` rule at the next number.
fn specs(rule: &RoadRule) -> Vec<Spec> {
    let base = Spec {
        ipv6: rule.ipv6,
        priority: rule.priority,
        from: rule.from.map(|p| p.network().to_string()),
        to: rule.to.map(|p| p.network().to_string()),
        iif: rule.arriving.as_ref().map(IfName::to_string),
        mark: rule.mark,
        act: Act::Lookup(rule.table.clone()),
    };
    let mut made = vec![base.clone()];
    if rule.else_block {
        made.push(Spec { priority: rule.priority.saturating_add(1), act: Act::Unreachable, ..base });
    }
    made
}

/// A rule as read, in wick's shape, when this way understands all of it.
fn from_seen(rule: &Rule) -> Option<Spec> {
    if UNKNOWN_SELECTORS.iter().any(|key| rule.other.contains_key(*key)) {
        return None;
    }
    let range = |text: Option<String>| -> Option<Option<String>> {
        match text {
            None => Some(None),
            Some(t) => Some(Some(Prefix::parse(&t).ok()?.network().to_string())),
        }
    };
    let mark = match (&rule.fwmark, &rule.fwmask) {
        (None, _) => None,
        (Some(value), mask) => Some(Mark { value: hex(value)?, mask: mask.as_deref().map_or(Some(u32::MAX), hex)? }),
    };
    let act = match (&rule.table, rule.action.as_deref()) {
        (Some(table), None) => Act::Lookup(table.clone()),
        (None, Some("unreachable")) => Act::Unreachable,
        _ => return None,
    };
    let iif = rule.iif.clone().filter(|i| crate::net::is_interface_name(i));
    if rule.iif.is_some() && iif.is_none() {
        return None;
    }
    Some(Spec { ipv6: rule.ipv6, priority: rule.priority, from: range(rule.from())?, to: range(rule.to())?, iif, mark, act })
}

/// Does this way understand every part of the rule?
pub fn understood(rule: &Rule) -> bool {
    from_seen(rule).is_some()
}

/// The road rules a list of wick's kernel rules makes: lookups, each with
/// "else block" when an `unreachable` rule with the same selectors follows.
fn as_road_rules(specs: &[Spec]) -> Vec<RoadRule> {
    let mut rules = Vec::new();
    for spec in specs {
        let Act::Lookup(table) = &spec.act else { continue };
        let else_block = specs
            .iter()
            .any(|s| s.act == Act::Unreachable && s.priority == spec.priority + 1 && s.ipv6 == spec.ipv6 && same_match(s, spec));
        let prefix = |t: &Option<String>| t.as_deref().and_then(|t| Prefix::parse(t).ok());
        rules.push(RoadRule {
            priority: spec.priority,
            ipv6: spec.ipv6,
            from: prefix(&spec.from),
            to: prefix(&spec.to),
            arriving: spec.iif.as_deref().and_then(|i| IfName::parse(i).ok()),
            mark: spec.mark,
            table: table.clone(),
            else_block,
        });
    }
    rules
}

fn same_match(a: &Spec, b: &Spec) -> bool {
    a.from == b.from && a.to == b.to && a.iif == b.iif && a.mark == b.mark
}

/// wick's kernel rules on the machine now (in its range, fully understood).
fn owned(settings: &Settings, seen: &Seen) -> Vec<Spec> {
    let wick = range(settings);
    seen.rules.iter().filter(|r| wick.contains(&r.priority)).filter_map(from_seen).collect()
}

impl Way<RoadRules> for Iproute2Rules {
    type Own = ();
    type Facts = ();

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Vec<Look> {
        let mut looks =
            vec![ip::rules_v4(), ip::rules_v6(), ip::routes_v4(), ip::routes_v6(), ip::addresses(), Look::file(RP_FILTER), nft::ruleset()];
        // Second round: each uplink's and each arriving interface's own.
        looks.extend(seen.checked_interfaces().iter().filter_map(|i| rp_filter_of(i)));
        looks
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, ()) {
        let mut seen = Seen {
            source: "ip -j rule, ip -j -6 rule, both families' routes, ip -j addr, rp_filter and the gatekeeper's marks".into(),
            rules_read: true,
            routes_read: true,
            ..Seen::default()
        };
        for (look, ipv6) in [(ip::rules_v4(), false), (ip::rules_v6(), true)] {
            match answers.get(&look) {
                Some(Answer::Text(text)) => match ip::parse_rules(text, ipv6) {
                    Ok(rules) => seen.rules.extend(rules),
                    Err(why) => {
                        seen.rules_read = false;
                        seen.notes.push(why);
                    }
                },
                Some(Answer::Failed(why)) => {
                    seen.rules_read = false;
                    seen.notes.push(why.clone());
                }
                _ => seen.rules_read = false,
            }
        }
        for (look, ipv6) in [(ip::routes_v4(), false), (ip::routes_v6(), true)] {
            let Some(Ok(routes)) = answers.text(&look).map(|t| ip::parse_routes(t, ipv6)) else {
                seen.routes_read = false;
                continue;
            };
            for route in routes {
                let entry = (ipv6, route.table().to_string());
                if !seen.tables_with_roads.contains(&entry) {
                    seen.tables_with_roads.push(entry);
                }
            }
        }
        let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
        seen.interfaces = interfaces.iter().map(|i| i.ifname.clone()).collect();
        seen.reverse_path_filter = answers.text(&Look::file(RP_FILTER)).and_then(|t| t.trim().parse().ok());
        let routes = answers.text(&ip::routes_v4()).and_then(|t| ip::parse_routes(t, false).ok()).unwrap_or_default();
        seen.uplinks = ip::uplinks(&routes);
        let public = |a: &ip::Address| {
            a.family == "inet6" && a.local.parse::<std::net::Ipv6Addr>().is_ok_and(|v6| v6.segments()[0] & 0xe000 == 0x2000)
        };
        seen.public_ipv6_at_home = interfaces
            .iter()
            .filter(|i| {
                !seen.uplinks.contains(&i.ifname) && !crate::firewall::is_tunnel_interface(&i.ifname) && i.addr_info.iter().any(public)
            })
            .map(|i| i.ifname.clone())
            .collect();
        for interface in seen.checked_interfaces() {
            let own: Option<u8> = rp_filter_of(&interface).and_then(|l| answers.text(&l)).and_then(|t| t.trim().parse().ok());
            // The kernel uses the larger of `all` and the interface's own.
            if let Some(used) = own.max(seen.reverse_path_filter).filter(|_| own.is_some()) {
                seen.reverse_path_by.push((interface, used));
            }
        }
        seen.marked = answers.text(&nft::ruleset()).and_then(|t| nft::parse_ruleset(t).ok()).map(|ruleset| {
            let marks = ruleset.rules_of(nft::FAMILY, crate::firewall::GUARD_TABLE).filter(|r| r.chain == "marks");
            let mut roads: Vec<String> = marks.filter_map(|r| r.comment.clone()).collect();
            roads.dedup();
            roads
        });
        (seen, ())
    }

    fn in_use(&self, seen: &Seen, _facts: &()) -> bool {
        !seen.rules.is_empty()
    }

    fn adopt(&self, seen: &Seen, _facts: &()) -> (Settings, ()) {
        let settings = Settings::default();
        let rules = as_road_rules(&owned(&settings, seen));
        (Settings { rules, ..settings }, ())
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Vec<Problem> {
        if !seen.rules_read {
            return vec![Problem::general(
                "The road rules on the machine could not be read (ip -j rule, ip -j -6 rule), so a plan could add a rule twice or miss one to remove. Nothing can be planned until they can.",
            )];
        }
        // A lone `unreachable` rule in wick's range cannot be written as a
        // road rule, so a plan would remove it: refuse instead.
        let mine = owned(new, seen);
        let lone = mine.iter().find(|s| {
            s.act == Act::Unreachable && !mine.iter().any(|l| l.priority + 1 == s.priority && l.ipv6 == s.ipv6 && same_match(l, s))
        });
        match lone {
            Some(spec) => vec![Problem::general(format!(
                "Rule {} in wick's range stops traffic on its own, which this page writes only as \"else block\" after a rule. Remove it by hand, or move wick's range.",
                spec.priority
            ))],
            None => Vec::new(),
        }
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Plan {
        let there = owned(new, seen);
        let mut wanted: Vec<Spec> = new.rules.iter().flat_map(specs).collect();
        wanted.sort_by_key(|s| (s.priority, s.ipv6));
        let mut steps = Vec::new();
        for spec in there.iter().filter(|s| !wanted.contains(s)) {
            steps.push(Step::new(format!("Remove road rule {}", spec.says())).run(spec.command("del")).undo(spec.command("add")));
        }
        for spec in wanted.iter().filter(|s| !there.contains(s)) {
            let step = Step::new(format!("Add road rule {}", spec.says())).run(spec.command("add")).undo(spec.command("del"));
            steps.push(step.notice("Matching traffic takes the new road at once; connections already open may stop and start again."));
        }
        Plan::new(steps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    fn adopted() -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    fn propose(concept: &Concept, rules: &str) -> Proposal {
        concept.propose(&[("rules".to_string(), rules.to_string())])
    }

    fn shown(commands: &[Command]) -> Vec<String> {
        commands.iter().map(Command::shown).collect()
    }

    #[test]
    fn the_board_has_no_rules_of_wicks_own() {
        let concept = adopted();
        assert!(concept.settings().contains("\"rules\": []"));
        let page = concept.page().labels().join("\n");
        assert!(page.contains("Tailscale") && page.contains("5270") && page.contains("IPv6"));
    }

    #[test]
    fn a_rule_with_a_kill_switch_adds_two_kernel_rules_each_undone_by_itself() {
        let proposal = propose(&adopted(), "10010 from 10.77.0.50/32 use 100 else block");
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let steps = &proposal.plan().steps;
        assert_eq!(steps.len(), 2);
        assert_eq!(shown(&steps[0].commands), ["ip rule add priority 10010 from 10.77.0.50/32 lookup 100"]);
        assert_eq!(shown(&steps[0].undo), ["ip rule del priority 10010 from 10.77.0.50/32 lookup 100"]);
        assert_eq!(shown(&steps[1].commands), ["ip rule add priority 10011 from 10.77.0.50/32 unreachable"]);
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn an_ipv6_rule_uses_ip_dash_6() {
        let proposal = propose(&adopted(), "10020 from fd4a:7f13:c290::/64 mark 0x100/0xff00 use main");
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(
            shown(&proposal.plan().steps[0].commands),
            ["ip -6 rule add priority 10020 from fd4a:7f13:c290::/64 fwmark 0x100/0xff00 lookup main"]
        );
    }

    #[test]
    fn rules_wick_does_not_own_are_never_removed() {
        let proposal = propose(&adopted(), "");
        assert!(proposal.is_ready() && proposal.plan().is_empty(), "Tailscale's and the kernel's rules are not wick's");
    }

    /// A board with wick's rules already in place (hand-written answer).
    fn with_rules() -> Concept {
        let rules = r#"[{"priority":0,"src":"all","table":"local"},{"priority":10010,"src":"10.77.0.50","table":"100"},{"priority":10011,"src":"10.77.0.50","action":"unreachable"},{"priority":32766,"src":"all","table":"main"}]"#;
        let answer = move |way: &WayAbout, look: &Look| {
            if look == &ip::rules_v4() {
                Answer::Text(rules.into())
            } else {
                Simulated::new().look(way, look)
            }
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        concept
    }

    #[test]
    fn wicks_rules_on_the_machine_are_adopted_with_their_kill_switch() {
        let concept = with_rules();
        assert!(concept.settings().contains("\"else_block\": true"), "{}", concept.settings());
        assert!(propose(&concept, "10010 from 10.77.0.50/32 use 100 else block").plan().is_empty(), "nothing changed, nothing to run");
    }

    #[test]
    fn removing_a_rule_deletes_it_as_read_and_undo_puts_it_back() {
        let proposal = propose(&with_rules(), "10010 from 10.77.0.50/32 use 100");
        let steps = &proposal.plan().steps;
        assert_eq!(steps.len(), 1);
        assert_eq!(shown(&steps[0].commands), ["ip rule del priority 10011 from 10.77.0.50/32 unreachable"]);
        assert_eq!(shown(&steps[0].undo), ["ip rule add priority 10011 from 10.77.0.50/32 unreachable"]);
    }

    #[test]
    fn a_road_rule_by_mark_is_one_kernel_rule_with_wicks_mask() {
        let proposal = propose(&adopted(), "10030 mark road 2 use 202 else block");
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(shown(&proposal.plan().steps[0].commands), ["ip rule add priority 10030 fwmark 0x02000000/0x07000000 lookup 202"]);
        assert_eq!(shown(&proposal.plan().steps[1].commands), ["ip rule add priority 10031 fwmark 0x02000000/0x07000000 unreachable"]);
        let page = adopted().page().labels().join("\n");
        assert!(page.contains("The gatekeeper marks no road now."), "{page}");
    }

    /// Ask this way's questions round by round, as the concept does.
    fn seen_with(answer: &dyn Fn(&Look) -> Answer) -> Seen {
        let (mut answers, mut seen) = (Answers::new(), Seen::default());
        for _ in 0..wick_core::LOOK_ROUNDS {
            for look in Iproute2Rules.looks(&Settings::default(), &(), &seen, &()) {
                assert!(wick_core::reach::check_look(&WAY, &look).is_ok(), "{} is declared", look.shown());
                answers.insert(look.clone(), answer(&look));
            }
            seen = Iproute2Rules.see(&Settings::default(), &(), &answers).0;
        }
        seen
    }

    #[test]
    fn a_strict_uplink_is_found_even_when_conf_all_is_off_nw_11() {
        let board = Simulated::new();
        let board = &board;
        let file = |all: &'static str, uplink: &'static str| {
            move |look: &Look| match look {
                Look::File { path } if path == RP_FILTER => Answer::Text(format!("{all}\n")),
                Look::File { path } if path == "/proc/sys/net/ipv4/conf/wlx020000000a90/rp_filter" => Answer::Text(format!("{uplink}\n")),
                _ => board.look(&WAY, look),
            }
        };
        let seen = seen_with(&file("0", "1"));
        assert_eq!(seen.uplinks, ["wlx020000000a90"]);
        assert_eq!(seen.strict_interfaces(), ["wlx020000000a90"], "the interface's own 1 wins over all's 0");
        assert!(seen_with(&file("2", "1")).strict_interfaces().is_empty(), "the larger, loose 2, is used");
        assert_eq!(seen_with(&file("1", "2")).strict_interfaces(), Vec::<String>::new(), "all 1, the uplink's own 2: loose there");
        assert_eq!(seen_with(&file("1", "1")).strict_interfaces(), ["wlx020000000a90"]);
    }

    #[test]
    fn with_the_rule_lists_unreadable_the_page_says_not_known_and_nothing_is_planned() {
        let answer = |way: &WayAbout, look: &Look| {
            if look == &ip::rules_v4() || look == &nft::ruleset() {
                Answer::Failed("`ip -j rule` failed: Operation not permitted".into())
            } else {
                Simulated::new().look(way, look)
            }
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        let proposal = propose(&concept, "10010 from 10.77.0.50/32 use 100");
        assert!(
            proposal.problems().iter().any(|p| p.says.contains("could not be read (ip -j rule, ip -j -6 rule)")),
            "{:?}",
            proposal.problems()
        );
        let page = concept.page().labels().join("\n");
        assert!(page.contains("not known") && page.contains("Which roads the gatekeeper marks now is not known"), "{page}");
    }

    #[test]
    fn a_rule_in_wicks_range_with_unknown_selectors_is_refused_not_touched() {
        let rules = r#"[{"priority":10050,"src":"all","uidrange":"1000-1000","table":"100"}]"#;
        let answer = move |way: &WayAbout, look: &Look| {
            if look == &ip::rules_v4() {
                Answer::Text(rules.into())
            } else {
                Simulated::new().look(way, look)
            }
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        let proposal = propose(&concept, "10010 from 10.77.0.50/32 use 100");
        assert!(proposal.problems().iter().any(|p| p.says.contains("Rule 10050 sits in wick's range")));
    }
}
