//! Each uplink's own road back: a routing table per uplink, and a road rule
//! "what leaves from this uplink's address uses this uplink's table".
//!
//! In plain words: with two uplinks, the router has two addresses on the
//! internet side, one from each provider. A reply to a knock that came in
//! through the second uplink (a forwarded door, the tunnel's door) carries
//! the second uplink's address. Without a rule of its own it would leave by
//! the cheapest road, the first uplink, and the first provider would throw
//! it away: a stranger's address on its line. So each listed uplink gets a
//! table holding only its own road to the internet, and a road rule sends
//! everything from its address there (OpenWrt's mwan3 does the same).
//!
//! The numbers are parameters: the first uplink's table is
//! [`super::FIRST_TABLE`] (201), the next one more; its rule is
//! [`super::FIRST_SOURCE_RULE`] (9001), the next one more. The rules come
//! after Tailscale's (5210 to 5270) and before the road rules page's own
//! (10000 and up), and only rules and tables in these two ranges are ever
//! changed. This happens only when two or more uplinks are listed: with one
//! there is nothing to send back another way.
//!
//! An uplink whose address the provider changes needs a new plan (the page
//! of the load balancing job shows the rule it has and the address now);
//! a restart wipes rules and tables, and `wickd apply-kept` plans them again
//! once the network is up (the job's `AtRestart::PlannedAgain`).
//!
//! **Forwarded doors** (round-3 judging, NW3-10). A reply from a home
//! device to a door forwarded on the second uplink carries the device's own
//! address while it is routed (address sharing puts the uplink's address
//! back only as it leaves), so the source rule never matches it. So each
//! uplink also gets a mark: this job's own table, `table inet wick_balance`
//! ([`TABLE`], architecture A22), marks each new conversation that arrives
//! through an uplink with that uplink's number in the connection
//! (`ct mark`, in the bits [`ARRIVAL_MARK_MASK`]), and copies the number
//! onto every packet of the conversation coming from inside (the replies);
//! a road rule per uplink (`fwmark <n>/<mask> lookup <table>`) then sends
//! them out the uplink they came in by, as OpenWrt's mwan3 does with its
//! connection marks. The chain runs at `mangle - 5`, before the gatekeeper's
//! road marks, which keep these bits.
//!
//! Expert terms: source-based policy routing for multi-homing (one routing
//! table per WAN with its default route; `ip rule from <WAN address> lookup
//! <table>`), round-2 judging NW-09; connection marking (`ct mark`, restored
//! to the packet mark on replies) with `fwmark` rules.

use wick_core::{Command, Step};

use super::MOST_UPLINKS;
use crate::firewall::nft_strings;
use crate::programs::ip::{Route, Rule};
use crate::programs::nft::{NewChain, OwnTable};

/// This job's own table: the arrival marks (A22).
pub const TABLE: OwnTable =
    OwnTable { name: "wick_balance", file: "/etc/wick/nftables/wick_balance.nft", check_file: "/etc/wick/nftables/wick_balance.check" };

/// The connection-mark bits that say which uplink a conversation arrived
/// by: the uplink's place in the list plus one, in the top four bits
/// (`0x10000000` for the first). Clear of wick's road and door marks
/// (`0x0f000000`) and Tailscale's (`0x00ff0000`).
pub const ARRIVAL_MARK_MASK: u32 = 0xf000_0000;

/// How far the uplink's number is shifted into [`ARRIVAL_MARK_MASK`].
const ARRIVAL_MARK_SHIFT: u32 = 28;

/// One uplink's road back, as wanted or as found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoadBack {
    /// The uplink (`end0`).
    pub interface: String,
    /// Its next router (`198.51.100.1`).
    pub gateway: String,
    /// Its own IPv4 address (`198.51.100.7`).
    pub address: String,
    /// Its table and its rule's number.
    pub table: u32,
    pub priority: u32,
    /// Its arrival mark and the number of the rule that sends marked
    /// replies to its table; `None` when no such rule is there (found).
    pub arrival: Option<(u32, u32)>,
}

impl RoadBack {
    /// In words: `end0: from 198.51.100.7, table 202 via 198.51.100.1 (rule 9002)`.
    pub fn says(&self) -> String {
        format!("{}: from {}, table {} via {} (rule {})", self.interface, self.address, self.table, self.gateway, self.priority)
    }
}

/// The numbers this job may use: tables and rule numbers from the first,
/// one per uplink at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Numbers {
    pub first_table: u32,
    pub first_rule: u32,
}

impl Numbers {
    fn owns_table(&self, table: u32) -> bool {
        (self.first_table..self.first_table + MOST_UPLINKS as u32).contains(&table)
    }

    fn owns_rule(&self, priority: u32) -> bool {
        (self.first_rule..self.first_rule + MOST_UPLINKS as u32).contains(&priority)
    }

    /// The arrival-mark rules come right after the source rules.
    fn mark_rule(&self, place: u32) -> u32 {
        self.first_rule + MOST_UPLINKS as u32 + place
    }
}

/// The mark of the uplink at this place in the list.
fn arrival_mark(place: u32) -> u32 {
    (place + 1) << ARRIVAL_MARK_SHIFT
}

/// One listed uplink as the machine shows it: its next router and its
/// address, when it has both.
pub struct Listed<'a> {
    pub interface: &'a str,
    pub gateway: Option<&'a str>,
    pub address: Option<&'a str>,
}

/// The roads back the settings ask for: one per listed uplink, in the
/// owner's order, when two or more are listed; an uplink with no next
/// router or no address now is left out (the page says so).
pub fn wanted(listed: &[Listed], numbers: Numbers) -> Vec<RoadBack> {
    if listed.len() < 2 {
        return Vec::new();
    }
    listed
        .iter()
        .zip(0u32..)
        .filter_map(|(uplink, place)| {
            Some(RoadBack {
                interface: uplink.interface.to_string(),
                gateway: uplink.gateway?.to_string(),
                address: uplink.address?.to_string(),
                table: numbers.first_table + place,
                priority: numbers.first_rule + place,
                arrival: Some((arrival_mark(place), numbers.mark_rule(place))),
            })
        })
        .collect()
}

/// The roads back on the machine now: every rule in this job's range
/// (`from <address> lookup <table>`, its table in this job's range too)
/// whose table holds a road to the internet. A rule there without one is
/// not this job's whole road back, and is left alone.
pub fn found(rules: &[Rule], routes: &[Route], numbers: Numbers) -> Vec<RoadBack> {
    rules
        .iter()
        .filter(|r| !r.ipv6 && numbers.owns_rule(r.priority))
        .filter_map(|rule| {
            let table: u32 = rule.table.as_deref()?.parse().ok().filter(|t| numbers.owns_table(*t))?;
            let road = routes.iter().find(|r| !r.ipv6 && r.dst == "default" && r.table.as_deref() == Some(table.to_string().as_str()))?;
            Some(RoadBack {
                interface: road.dev.clone()?,
                gateway: road.gateway.clone()?,
                address: rule.src.clone().filter(|s| s != "all" && rule.srclen.is_none())?,
                table,
                priority: rule.priority,
                arrival: arrival_found(rules, rule.priority - numbers.first_rule, table, numbers),
            })
        })
        .collect()
}

/// The arrival-mark rule for the uplink at this place, when it is there
/// with its mark and table.
fn arrival_found(rules: &[Rule], place: u32, table: u32, numbers: Numbers) -> Option<(u32, u32)> {
    let priority = numbers.mark_rule(place);
    let rule = rules.iter().find(|r| !r.ipv6 && r.priority == priority)?;
    let number = |text: &str| u32::from_str_radix(text.trim_start_matches("0x"), 16).ok();
    let mark = rule.fwmark.as_deref().and_then(number)?;
    let fits = rule.fwmask.as_deref().and_then(number) == Some(ARRIVAL_MARK_MASK) && rule.table.as_deref() == Some(&table.to_string());
    fits.then_some((mark, priority))
}

/// The arrival marks' table: each new conversation arriving through a
/// listed uplink is marked with its number, and every packet of a marked
/// conversation coming from inside gets the number as its own mark.
pub fn table_body(wanted: &[RoadBack]) -> String {
    let mut chain = NewChain::new("arrivals", "type filter hook prerouting priority mangle - 5; policy accept");
    for road in wanted {
        let Some((mark, _)) = road.arrival else { continue };
        chain.rule(
            &format!("iifname \"{}\" ct state new ct mark set ct mark & {:#010x} | {mark:#010x}", road.interface, !ARRIVAL_MARK_MASK),
            &format!("a conversation that arrives through {} is that uplink's", road.interface),
        );
    }
    let uplinks: Vec<String> = wanted.iter().map(|r| r.interface.clone()).collect();
    chain.rule(
        &format!(
            "iifname != {} ct mark & {ARRIVAL_MARK_MASK:#010x} != 0 meta mark set ct mark & {ARRIVAL_MARK_MASK:#010x}",
            nft_strings(&uplinks)
        ),
        "its replies leave through the uplink it arrived by",
    );
    chain.text()
}

fn put(road: &RoadBack) -> Vec<Command> {
    let table = road.table.to_string();
    let mut commands = vec![
        Command::program(
            "ip",
            &["route", "replace", "default", "via", &road.gateway, "dev", &road.interface, "table", &table, "proto", "static"],
        ),
        Command::program("ip", &["rule", "add", "priority", &road.priority.to_string(), "from", &road.address, "lookup", &table]),
    ];
    if let Some((mark, priority)) = road.arrival {
        let mark = format!("{mark:#010x}/{ARRIVAL_MARK_MASK:#010x}");
        commands.push(Command::program("ip", &["rule", "add", "priority", &priority.to_string(), "fwmark", &mark, "lookup", &table]));
    }
    commands
}

fn remove(road: &RoadBack) -> Vec<Command> {
    let mut commands = vec![Command::program("ip", &["rule", "del", "priority", &road.priority.to_string()])];
    if let Some((_, priority)) = road.arrival {
        commands.push(Command::program("ip", &["rule", "del", "priority", &priority.to_string()]));
    }
    commands.push(Command::program("ip", &["route", "del", "default", "table", &road.table.to_string()]));
    commands
}

/// The step that makes the roads back what is wanted, or `None` when they
/// already are. Undo puts back exactly what was found.
pub fn step(wanted: &[RoadBack], found: &[RoadBack]) -> Option<Step> {
    if wanted == found {
        return None;
    }
    let mut step =
        Step::new("Give each uplink its own road back: replies from its address, and replies to what arrived through it, leave through it");
    for old in found.iter().filter(|f| !wanted.contains(f)) {
        step = remove(old).into_iter().fold(step, Step::run);
    }
    for new in wanted.iter().filter(|w| !found.contains(w)) {
        step = put(new).into_iter().fold(step, Step::run);
    }
    for new in wanted.iter().filter(|w| !found.contains(w)).rev() {
        step = remove(new).into_iter().fold(step, Step::undo);
    }
    for old in found.iter().filter(|f| !wanted.contains(f)).rev() {
        step = put(old).into_iter().fold(step, Step::undo);
    }
    Some(step.notice("Nobody notices now; replies to knocks that came in through a spare uplink, a forwarded door's included, leave through it from now on."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::ip;

    const NUMBERS: Numbers = Numbers { first_table: 201, first_rule: 9001 };

    fn listed() -> Vec<Listed<'static>> {
        vec![
            Listed { interface: "wlx020000000a90", gateway: Some("192.168.8.1"), address: Some("192.168.10.212") },
            Listed { interface: "end0", gateway: Some("198.51.100.1"), address: Some("198.51.100.7") },
        ]
    }

    #[test]
    fn two_listed_uplinks_get_a_table_and_a_rule_each_and_one_gets_none() {
        let wanted = wanted(&listed(), NUMBERS);
        assert_eq!(
            wanted.iter().map(RoadBack::says).collect::<Vec<_>>(),
            [
                "wlx020000000a90: from 192.168.10.212, table 201 via 192.168.8.1 (rule 9001)",
                "end0: from 198.51.100.7, table 202 via 198.51.100.1 (rule 9002)",
            ]
        );
        assert!(super::wanted(&listed()[..1], NUMBERS).is_empty(), "one uplink sends nothing back another way");
    }

    #[test]
    fn putting_them_in_is_undone_exactly_and_what_is_there_already_runs_nothing() {
        let wanted = wanted(&listed(), NUMBERS);
        let step = step(&wanted, &[]).unwrap_or_else(|| panic!("a step"));
        let shown: Vec<String> = step.commands.iter().map(Command::shown).collect();
        assert_eq!(
            shown[..3],
            [
                "ip route replace default via 192.168.8.1 dev wlx020000000a90 table 201 proto static",
                "ip rule add priority 9001 from 192.168.10.212 lookup 201",
                "ip rule add priority 9009 fwmark 0x10000000/0xf0000000 lookup 201",
            ]
        );
        let undo: Vec<String> = step.undo.iter().map(Command::shown).collect();
        assert_eq!(
            undo,
            [
                "ip rule del priority 9002",
                "ip rule del priority 9010",
                "ip route del default table 202",
                "ip rule del priority 9001",
                "ip rule del priority 9009",
                "ip route del default table 201",
            ]
        );
        assert!(super::step(&wanted, &wanted).is_none());
    }

    #[test]
    fn the_roads_back_are_read_from_the_rules_in_this_jobs_range_only() {
        let rules = ip::parse_rules(
            r#"[{"priority":5270,"src":"all","table":"52"},{"priority":9002,"src":"198.51.100.7","table":"202"},{"priority":10001,"src":"10.77.0.50","table":"100"}]"#,
            false,
        )
        .unwrap_or_default();
        let routes = ip::parse_routes(r#"[{"dst":"default","gateway":"198.51.100.1","dev":"end0","table":"202","flags":[]}]"#, false)
            .unwrap_or_default();
        let found = found(&rules, &routes, NUMBERS);
        assert_eq!(
            found.iter().map(RoadBack::says).collect::<Vec<_>>(),
            ["end0: from 198.51.100.7, table 202 via 198.51.100.1 (rule 9002)"]
        );
        let removed = step(&[], &found).unwrap_or_else(|| panic!("a step"));
        assert_eq!(
            removed.commands.iter().map(Command::shown).collect::<Vec<_>>(),
            ["ip rule del priority 9002", "ip route del default table 202"]
        );
        assert_eq!(
            removed.undo.iter().map(Command::shown).collect::<Vec<_>>(),
            [
                "ip route replace default via 198.51.100.1 dev end0 table 202 proto static",
                "ip rule add priority 9002 from 198.51.100.7 lookup 202",
            ]
        );
    }
}
