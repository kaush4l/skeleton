//! The nftables way of keeping devices off the internet: wick's own table,
//! `table inet wick_access`.
//!
//! What it reads: the running ruleset and its own file (where its table
//! stands), the boot file, the router's clock (`timedatectl show`: is it set,
//! which time zone), the neighbour table (`ip -j neigh`: which devices are
//! online, and the hardware address behind each address), and who is
//! talking to an admin door right now (`ss`), so the plan can say when a rule
//! names the owner's own device.
//!
//! What it writes: `/etc/wick/nftables/wick_access.nft`, one `forward`
//! chain (policy accept: it only ever turns traffic away) with one rule per
//! rule and window piece:
//!
//! ```text
//! ether saddr 02:00:00:00:00:0e meta day { "Sunday", ... } meta hour "21:00:00"-"23:59:59" reject with icmpx admin-prohibited
//! ```
//!
//! Matching the source hardware address covers IPv4 and IPv6 alike, and
//! every packet the device sends through the router, so conversations it
//! had open stop too. Packets to the router itself (input) and between
//! devices on the same network (bridged) never pass this chain.
//!
//! What Apply does: check a scratch copy with `nft -c -f`, load the file with
//! `nft -f` (one transaction, only this table). No rules: the table and its
//! file are removed. Every step is high impact: a rule cuts a device off.

use wick_core::{Allow, Answer, Answers, Change, Look, Need, Plan, Problem, Thing, Way, WayAbout};

use super::{notices, AccessRules, Seen, Settings};
use crate::net::{mac_text, parse_mac};
use crate::programs::nft::{self, NewChain, OwnTable, TableState};
use crate::programs::{ip, ss, timedatectl};

pub const TABLE: OwnTable =
    OwnTable { name: "wick_access", file: "/etc/wick/nftables/wick_access.nft", check_file: "/etc/wick/nftables/wick_access.check" };

pub const WAY: WayAbout = WayAbout {
    job: "access-rules",
    id: "nftables",
    title: "nftables: wick's own table",
    trade_off: "The kernel enforces the rules by itself, even while wickd is stopped, for IPv4 and IPv6 alike; a device that changes its hardware address escapes its rule, and times follow the router's clock and time zone.",
    reads: &[nft::READ_RULESET, nft::READ_BOOT_FILE, timedatectl::READ_SHOW, ip::READ_NEIGHBOURS, ss::READ_SOCKETS],
    changes: &[
        Change::low(Allow::File { path: TABLE.check_file }, "writes the new rules to a scratch copy that nothing loads"),
        Change::low(Allow::Program { program: "nft", args: &["-c", "-f", TABLE.check_file] }, "checks the scratch copy without loading it; changes nothing"),
        Change::high(Allow::File { path: TABLE.file }, "writes the access rules, which load again at boot"),
        Change::high(
            Allow::Program { program: "nft", args: &["-f", TABLE.file] },
            "replaces the access rules in one step: the devices named lose the internet in their windows",
        ),
        Change::high(
            Allow::Program { program: "nft", args: &["destroy", "table", "inet", TABLE.name] },
            "removes every access rule: every device may use the internet again",
        ),
    ],
    needs: &[Need { thing: Thing::Program("nft"), why: "loads and reads the firewall's tables", install: "apt install nftables" }],
    source: file!(),
};

pub struct Nftables;

/// What only this way knows: its own table's state.
pub type Facts = TableState;

impl Way<AccessRules> for Nftables {
    type Own = ();
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &(), _seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let mut looks = nft::table_looks(&TABLE);
        looks.extend([timedatectl::show(), ip::neighbours(), ss::sockets()]);
        looks
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, Facts) {
        let facts = nft::see_table(&TABLE, answers);
        let mut seen = Seen {
            source: "nft -j list ruleset, timedatectl show, ip -j neigh, ss, and the rules' own file".into(),
            ruleset: facts.ruleset.clone(),
            running: facts.running(),
            drift: facts.drift.clone(),
            at_boot: facts.at_boot,
            notes: facts.notes.clone(),
            ..Seen::default()
        };
        match answers.get(&timedatectl::show()) {
            Some(Answer::Text(text)) => match timedatectl::parse_show(text) {
                Ok(clock) => seen.clock = Some(clock),
                Err(why) => seen.notes.push(format!("The router's clock could not be read: {why}")),
            },
            Some(Answer::Failed(why)) => seen.notes.push(format!("The router's clock could not be read: {why}")),
            _ => {}
        }
        let neighbours = match answers.text(&ip::neighbours()).map(ip::parse_neighbours) {
            Some(Ok(list)) => list,
            Some(Err(why)) => {
                seen.notes.push(why);
                Vec::new()
            }
            None => Vec::new(),
        };
        let mac_of = |address: &str| {
            neighbours.iter().find(|n| n.dst == address).and_then(|n| n.lladdr.as_deref()).and_then(parse_mac).map(mac_text)
        };
        for n in &neighbours {
            let failed = n.state.iter().any(|s| s == "FAILED" || s == "INCOMPLETE");
            if let (false, Some(mac)) = (failed, n.lladdr.as_deref().and_then(parse_mac)) {
                seen.online.push((mac_text(mac), n.dst.clone()));
            }
        }
        if let Some(text) = answers.text(&ss::sockets()) {
            let sockets = ss::parse_sockets(text);
            let doors = ss::admin_doors(&sockets);
            for talk in ss::admin_conversations(&sockets, &doors) {
                if let Some(mac) = talk.peer.and_then(|p| mac_of(&p.to_string())) {
                    if !seen.admins.contains(&mac) {
                        seen.admins.push(mac);
                    }
                }
            }
        }
        (seen, facts)
    }

    fn in_use(&self, seen: &Seen, _facts: &Facts) -> bool {
        seen.running
    }

    fn check(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, facts: &Facts) -> Vec<Problem> {
        nft::plan_problems(&TABLE, facts)
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, facts: &Facts) -> Plan {
        if new.rules.is_empty() {
            return nft::plan_unload(
                &TABLE,
                facts,
                "Remove every access rule: the rules' table and its file",
                "Every device may use the internet again.",
            );
        }
        let text = nft::table_text(&TABLE, "Access rules", &body(new));
        let mut notice =
            String::from("A device in a rule loses the internet at once during its window, conversations it had open included.");
        for said in notices(new, seen) {
            notice.push(' ');
            notice.push_str(&said);
        }
        nft::plan_load(&TABLE, facts, &text, "Load the access rules (one step)", &notice)
    }
}

/// The inside of `table inet wick_access`.
fn body(s: &Settings) -> String {
    let mut forward = NewChain::new("forward", "type filter hook forward priority filter; policy accept");
    for rule in &s.rules {
        let why = format!("access rule {}: off the internet", rule.name);
        match &rule.window {
            None => forward.rule(&format!("ether saddr {} reject with icmpx admin-prohibited", rule.device), &why),
            Some(window) => {
                for piece in window.nft_pieces() {
                    forward.rule(&format!("ether saddr {} {piece} reject with icmpx admin-prohibited", rule.device), &why);
                }
            }
        }
    }
    forward.text()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Command, Impact, Proposal};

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

    fn file_of(proposal: &Proposal) -> String {
        let written = proposal.plan().steps.iter().flat_map(|s| &s.commands).find_map(|c| match c {
            Command::WriteFile { path, content, .. } if path == TABLE.file => Some(content.clone()),
            _ => None,
        });
        written.unwrap_or_default()
    }

    #[test]
    fn a_bedtime_rule_becomes_two_time_matched_rejects_and_is_high_impact() {
        let proposal = propose(&adopted(), "bedtime 02:00:00:00:00:0e sun-thu 21:00-07:00");
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let text = file_of(&proposal);
        assert!(text.contains("type filter hook forward priority filter; policy accept;"));
        assert!(text.contains(
            "ether saddr 02:00:00:00:00:0e meta day { \"Monday\", \"Tuesday\", \"Wednesday\", \"Thursday\", \"Sunday\" } meta hour \"21:00:00\"-\"23:59:59\" reject with icmpx admin-prohibited comment \"access rule bedtime: off the internet\""
        ));
        assert!(text.contains("meta hour \"00:00:00\"-\"06:59:59\" reject"));
        assert_eq!(proposal.impact(), Impact::High);
        let notice = proposal.plan().steps[1].notice.clone().unwrap_or_default();
        assert!(notice.contains("Times are the router's clock (Etc/UTC): exactly as written"), "{notice}");
    }

    #[test]
    fn a_rule_for_the_owners_phone_says_so_in_the_plan() {
        let proposal = propose(&adopted(), "phone 02:00:00:00:00:0d always");
        let text = file_of(&proposal);
        assert!(text.contains("ether saddr 02:00:00:00:00:0d reject with icmpx admin-prohibited"));
        let notice = proposal.plan().steps[1].notice.clone().unwrap_or_default();
        assert!(notice.contains("talking to this page right now (rule \"phone\")"), "{notice}");
    }

    #[test]
    fn no_rules_and_no_table_means_nothing_to_run() {
        assert!(propose(&adopted(), "").plan().is_empty());
    }

    #[test]
    fn the_page_shows_who_is_online_and_what_a_rule_cannot_stop() {
        let concept = adopted();
        let proposal = propose(&concept, "phone 02:00:00:00:00:0d always");
        assert!(proposal.is_ready());
        let text = concept.page().labels().join("\n");
        assert!(text.contains("Etc/UTC, set from the network"));
        assert!(text.contains("Blocking websites for one device is not built") && text.contains("own encrypted DNS"));
        assert!(text.contains("private address"));
    }

    #[test]
    fn the_plan_runs_through_the_simulated_board() {
        let sim = Simulated::new();
        let proposal = propose(&adopted(), "bedtime 02:00:00:00:00:0e sun-thu 21:00-07:00");
        for command in proposal.plan().steps.iter().flat_map(|s| &s.commands) {
            assert!(sim.run(&WAY, command).is_ok(), "{}", command.short());
        }
    }
}
