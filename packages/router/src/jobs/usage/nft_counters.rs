//! The nft-counters way of counting usage: the connections' own counters,
//! plus one counter per device address in wick's own table,
//! `table inet wick_usage`.
//!
//! What it reads: what the link-counters way reads (`ip -j -s link`, the
//! routes), the running ruleset (its sets, with a counter on each element),
//! its own file, the boot file, and the neighbour table (`ip -j neigh`), to
//! join a device's IPv4 and IPv6 addresses under its hardware address.
//!
//! What it writes: `/etc/wick/nftables/wick_usage.nft`: four dynamic sets
//! (addresses that sent and that received, IPv4 and IPv6, each at most
//! "Most device addresses counted" big) and one chain on the forward hook
//! (policy accept: it only counts) that puts each packet's home-side
//! address in its set and adds the packet to that element's counter. The
//! chain runs after every firewall chain ([`COUNT_PRIORITY`]), so a packet
//! the gatekeeper, the guest wall or an access rule turned away is never
//! counted as used:
//!
//! ```text
//! iifname "br-wick" update @sent4 { ip saddr counter }
//! oifname "br-wick" update @got4 { ip daddr counter }
//! ```
//!
//! What Apply does: check a scratch copy with `nft -c -f`, load it with
//! `nft -f`. Loading the table again starts every counter from zero.
//! Counting off: the table and its file are removed. The counters live only
//! in the kernel; nothing is written to disk. Loading a table is rated high
//! like every firewall change, though this one only counts.

use std::collections::BTreeMap;

use wick_core::{Allow, Answers, Change, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::link_counters::{home_networks, see_links, SNAPSHOT_CHANGES};
use super::{DeviceUse, Seen, Settings, Usage, IPV6_FORGOTTEN_AFTER, MOST_DEVICES};
use crate::firewall::nft_names;
use crate::net::{mac_text, parse_mac};
use crate::programs::nft::{self, NewChain, OwnTable, Ruleset, TableState};
use crate::programs::{conntrack, ip};

pub const TABLE: OwnTable =
    OwnTable { name: "wick_usage", file: "/etc/wick/nftables/wick_usage.nft", check_file: "/etc/wick/nftables/wick_usage.check" };

/// When the counting chain runs on the forward hook: just after the
/// firewall's own chains (`filter`, priority 0, where the gatekeeper, the
/// guest wall and access rules turn traffic away). A drop in an earlier
/// chain is final, so only traffic that really passed is counted.
const COUNT_PRIORITY: &str = "filter + 10";

/// The table's sets: (name, address type, counts the source or the
/// destination, what it holds in plain words).
const SETS: [(&str, &str, &str, &str); 4] = [
    ("sent4", "ipv4_addr", "ip saddr", "addresses that sent (IPv4)"),
    ("got4", "ipv4_addr", "ip daddr", "addresses that received (IPv4)"),
    ("sent6", "ipv6_addr", "ip6 saddr", "addresses that sent (IPv6)"),
    ("got6", "ipv6_addr", "ip6 daddr", "addresses that received (IPv6)"),
];

pub const WAY: WayAbout = WayAbout {
    job: "usage",
    id: "nft-counters",
    title: "Per-device counters (nftables)",
    trade_off: "Counts each device as well as each connection, with nothing new to install; the counts live only in memory, start again at every load or restart, and are personal data.",
    reads: &[
        nft::READ_RULESET,
        nft::READ_BOOT_FILE,
        ip::READ_LINK_STATS,
        ip::READ_ROUTES_V4,
        ip::READ_ROUTES_V6,
        ip::READ_NEIGHBOURS,
        conntrack::READ_COUNT,
        conntrack::READ_MAX,
        conntrack::READ_LIST,
    ],
    changes: &[
        Change::low(Allow::File { path: TABLE.check_file }, "writes the counting table to a scratch copy that nothing loads"),
        Change::low(Allow::Program { program: "nft", args: &["-c", "-f", TABLE.check_file] }, "checks the scratch copy without loading it; changes nothing"),
        Change::high(Allow::File { path: TABLE.file }, "writes the counting table, which loads again at boot"),
        Change::high(
            Allow::Program { program: "nft", args: &["-f", TABLE.file] },
            "loads the counting table into the firewall's forward path; every counter starts from zero",
        ),
        Change::high(
            Allow::Program { program: "nft", args: &["destroy", "table", "inet", TABLE.name] },
            "stops counting devices and forgets every count",
        ),
        SNAPSHOT_CHANGES[0],
        SNAPSHOT_CHANGES[1],
    ],
    needs: &[Need { thing: Thing::Program("nft"), why: "loads the counting table and reads its counters", install: "apt install nftables" }],
    source: file!(),
};

pub struct NftCounters;

/// What only this way knows: its own table's state.
pub type Facts = TableState;

impl Way<Usage> for NftCounters {
    type Own = ();
    type Facts = Facts;
    // Moves to and from the connection counters (round-3 CD3-01): this
    // way's stop removes its counting table; its start loads it.
    const HANDOVER: bool = true;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, _own: &(), _seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let mut looks = nft::table_looks(&TABLE);
        looks.extend([ip::link_stats(), ip::routes_v4(), ip::routes_v6(), ip::neighbours()]);
        looks.extend(super::more_looks(settings));
        looks
    }

    fn see(&self, settings: &Settings, _own: &(), answers: &Answers) -> (Seen, Facts) {
        let facts = nft::see_table(&TABLE, answers);
        let mut seen = see_links(
            answers,
            "ip -j -s link, ip -j route, ip -j neigh, the counting table (nft -j list ruleset), the connection table and the history",
        );
        super::see_more(&mut seen, settings, answers);
        seen.notes.extend(facts.notes.clone());
        seen.counting = facts.running();
        seen.drift = facts.drift.clone();
        let neighbours = answers.text(&ip::neighbours()).and_then(|t| ip::parse_neighbours(t).ok()).unwrap_or_default();
        if let Some(ruleset) = &facts.ruleset {
            seen.devices = devices(ruleset, &neighbours);
            seen.full = full_sets(ruleset, settings.tuning.get(&MOST_DEVICES));
        }
        (seen, facts)
    }

    fn in_use(&self, seen: &Seen, _facts: &Facts) -> bool {
        seen.counting
    }

    fn adopt(&self, seen: &Seen, _facts: &Facts) -> (Settings, ()) {
        (Settings { count_devices: seen.counting, networks: home_networks(seen), ..Settings::default() }, ())
    }

    fn check(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, facts: &Facts) -> Vec<Problem> {
        nft::plan_problems(&TABLE, facts)
    }

    /// Handing the job to the connection counters: the counting table goes
    /// (undo loads it again from its file).
    fn stop(&self, _settings: &Settings, _own: &(), _seen: &Seen, facts: &Facts) -> Vec<Step> {
        nft::unload(
            &TABLE,
            facts.loaded,
            "Stop counting each device: remove the counting table and its file",
            "Every device's count is forgotten; each connection's own counters go on.",
        )
    }

    /// Taking the job from the connection counters means counting each
    /// device, so Count each device must be on.
    fn start(&self, old: &Settings, new: &Settings, own: &(), seen: &Seen, facts: &Facts) -> Result<Plan, Vec<Problem>> {
        if !new.count_devices {
            return Err(vec![Problem::about(
                "count_devices",
                "Per-device counters count each device: turn on Count each device to move to them.",
            )]);
        }
        Ok(self.plan(old, new, own, seen, facts))
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), _seen: &Seen, facts: &Facts) -> Plan {
        let mut plan = if new.count_devices {
            let text = nft::table_text(&TABLE, "Usage", &body(new));
            let notice = "Every device's count starts again from zero. Nobody's connection changes: this table only counts.";
            nft::plan_load(&TABLE, facts, &text, "Load the counting table (one step)", notice)
        } else {
            nft::plan_unload(
                &TABLE,
                facts,
                "Stop counting devices: remove the counting table and its file",
                "Every device's count is forgotten.",
            )
        };
        plan.steps.extend(super::snapshot_step(new));
        plan
    }
}

/// The inside of `table inet wick_usage`. The IPv6 sets forget a silent
/// address (NET-30): nft(8), "Sets": `flags timeout` lets elements expire,
/// `timeout` is how long one lives, and `update` from the packet path
/// starts its time again at every packet ("Set statement"). `size` bounds
/// each set; when one is full, `update` cannot add a new address, so that
/// address is not counted and the packet goes on (the chain only counts).
fn body(s: &Settings) -> String {
    let size = s.tuning.get(&MOST_DEVICES);
    let hours = s.tuning.get(&IPV6_FORGOTTEN_AFTER);
    let mut text = String::new();
    for (name, kind, _, _) in SETS {
        let forget = if kind == "ipv6_addr" { format!(", timeout; timeout {hours}h") } else { String::new() };
        text.push_str(&format!("\tset {name} {{\n\t\ttype {kind}; size {size}; flags dynamic{forget};\n\t}}\n"));
    }
    let mut count = NewChain::new("count", &format!("type filter hook forward priority {COUNT_PRIORITY}; policy accept"));
    let nets = nft_names(&s.networks);
    for (name, _, address, _) in SETS {
        let side = if address.ends_with("saddr") { "iifname" } else { "oifname" };
        let why = if side == "iifname" { "count what each home device sends" } else { "count what each home device receives" };
        count.rule(&format!("{side} {nets} update @{name} {{ {address} counter }}"), why);
    }
    text.push_str(&count.text());
    text
}

/// The plain words of each set that holds as many addresses as it may.
fn full_sets(ruleset: &Ruleset, most: i64) -> Vec<String> {
    let full = |name: &str| {
        ruleset.set(nft::FAMILY, TABLE.name, name).is_some_and(|set| i64::try_from(set.elements.len()).unwrap_or(i64::MAX) >= most)
    };
    SETS.iter().filter(|(name, ..)| full(name)).map(|(.., words)| (*words).to_string()).collect()
}

/// Each device's counts: every counted address, joined under its hardware
/// address when the neighbour table knows it. Busiest first.
fn devices(ruleset: &Ruleset, neighbours: &[ip::Neighbour]) -> Vec<DeviceUse> {
    let mut by_key: BTreeMap<String, DeviceUse> = BTreeMap::new();
    for (name, _, address, _) in SETS {
        let Some(set) = ruleset.set(nft::FAMILY, TABLE.name, name) else { continue };
        for element in &set.elements {
            let mac =
                neighbours.iter().find(|n| n.dst == element.value).and_then(|n| n.lladdr.as_deref()).and_then(parse_mac).map(mac_text);
            let key = mac.clone().unwrap_or_else(|| element.value.clone());
            let device = by_key.entry(key).or_insert_with(|| DeviceUse { mac, ..DeviceUse::default() });
            if !device.addresses.contains(&element.value) {
                device.addresses.push(element.value.clone());
            }
            let bytes = element.bytes.unwrap_or(0);
            if address.ends_with("saddr") {
                device.sent += bytes;
            } else {
                device.received += bytes;
            }
        }
    }
    let mut list: Vec<DeviceUse> = by_key.into_values().collect();
    list.sort_by_key(|d| std::cmp::Reverse(d.sent + d.received));
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Answer, Command, Impact, Proposal};

    fn adopted() -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    #[test]
    fn the_board_adopts_this_way_counting_links_only() {
        let concept = adopted();
        assert_eq!(concept.way().map(|w| w.id), Some("nft-counters"));
        let settings = concept.settings();
        assert!(settings.contains("\"count_devices\": false") && settings.contains("\"br-wick\""), "{settings}");
    }

    #[test]
    fn counting_devices_loads_four_counting_sets_and_one_chain() {
        let proposal = propose(&adopted(), &[("count_devices", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let text = proposal.plan().steps[0].commands[0].shown();
        assert!(text.contains("set sent4 {\n\t\ttype ipv4_addr; size 1024; flags dynamic;"));
        assert!(text.contains("type filter hook forward priority filter + 10; policy accept;"), "after the firewall's own chains");
        assert!(text.contains("iifname \"br-wick\" update @sent4 { ip saddr counter } comment \"count what each home device sends\""));
        assert!(text.contains("oifname \"br-wick\" update @got6 { ip6 daddr counter }"));
        assert_eq!(proposal.impact(), Impact::High, "every firewall load is rated high");
        assert!(proposal.plan().steps[1].notice.as_deref().is_some_and(|n| n.contains("starts again from zero")));
    }

    /// NET-30: a device makes a new temporary IPv6 address every day
    /// (RFC 8981), so the IPv6 sets forget an address after a silent day;
    /// IPv4 addresses, few and lasting, are kept.
    #[test]
    fn a_silent_ipv6_address_is_forgotten_so_the_sets_never_fill_with_old_ones() {
        let text = propose(&adopted(), &[("count_devices", "on")]).plan().steps[0].commands[0].shown();
        for name in ["sent6", "got6"] {
            assert!(
                text.contains(&format!("set {name} {{\n\t\ttype ipv6_addr; size 1024; flags dynamic, timeout; timeout 24h;")),
                "{text}"
            );
        }
        assert!(text.contains("set got4 {\n\t\ttype ipv4_addr; size 1024; flags dynamic;\n"), "{text}");
        let sooner = propose(&adopted(), &[("count_devices", "on"), ("ipv6_forgotten_after_hours", "6")]);
        assert!(sooner.plan().steps[0].commands[0].shown().contains("timeout 6h;"));
    }

    /// NET-30: a full set says so on the page: new addresses are not
    /// counted, and nobody's traffic is stopped.
    #[test]
    fn a_full_set_is_said_on_the_page() {
        let mut seen = Seen { counting: true, ..Seen::default() };
        seen.full = vec!["addresses that sent (IPv4)".into()];
        let text = super::super::page(&Settings { count_devices: true, ..Settings::default() }, &seen).labels().join("\n");
        assert!(text.contains("The table of addresses that sent (IPv4) is full"), "{text}");
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        assert!(propose(&adopted(), &[("count_devices", "off")]).plan().is_empty());
    }

    #[test]
    fn counts_are_joined_by_hardware_address_and_shown() {
        let file = propose(&adopted(), &[("count_devices", "on")]).plan().steps.iter().flat_map(|s| &s.commands).find_map(|c| match c {
            Command::WriteFile { path, content, .. } if path == TABLE.file => Some(content.clone()),
            _ => None,
        });
        let file = file.unwrap_or_default();
        // Synthetic: the counting table as nft would list it after the
        // phone (10.77.0.203, and one IPv6 address of an unknown device)
        // used the internet.
        let rules: String = nft::comments_in(&file)
            .iter()
            .map(|c| {
                format!(r#", {{"rule": {{"family": "inet", "table": "wick_usage", "chain": "count", "expr": [], "comment": "{c}"}}}}"#)
            })
            .collect();
        let listing = format!(
            r#"{{"nftables": [{{"table": {{"family": "inet", "name": "wick_usage"}}}},
            {{"set": {{"family": "inet", "table": "wick_usage", "name": "sent4", "type": "ipv4_addr", "elem": [{{"elem": {{"val": "10.77.0.203", "counter": {{"packets": 900, "bytes": 1200000}}}}}}]}}}},
            {{"set": {{"family": "inet", "table": "wick_usage", "name": "got4", "type": "ipv4_addr", "elem": [{{"elem": {{"val": "10.77.0.203", "counter": {{"packets": 4000, "bytes": 52000000}}}}}}]}}}},
            {{"set": {{"family": "inet", "table": "wick_usage", "name": "got6", "type": "ipv6_addr", "elem": [{{"elem": {{"val": "fd00::99", "counter": {{"packets": 3, "bytes": 300}}}}}}]}}}}{rules}]}}"#
        );
        let board = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| {
            if look == &nft::ruleset() {
                Answer::Text(listing.clone())
            } else if look == &Look::file(TABLE.file) {
                Answer::Text(file.clone())
            } else {
                board.look(way, look)
            }
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        assert!(concept.settings().contains("\"count_devices\": true"), "a loaded table is adopted as counting");
        let text = concept.page().labels().join("\n");
        assert!(text.contains("02:00:00:00:00:0d") && text.contains("52.0 MB") && text.contains("1.2 MB"), "{text}");
        assert!(text.contains("(not in the neighbour table)") && text.contains("fd00::99"));
        assert!(propose(&concept, &[("count_devices", "on")]).plan().is_empty(), "counting already, as the file says");
        // CD3-01: moving to the connection counters removes the counting
        // table, and undo loads it again from its file.
        let moved = propose(&concept, &[("way", "link-counters"), ("count_devices", "off")]);
        assert!(moved.is_ready(), "{:?}", moved.problems());
        let shown: Vec<String> = moved.plan().steps.iter().flat_map(|s| &s.commands).map(Command::shown).collect();
        assert_eq!(shown, ["nft destroy table inet wick_usage", "remove /etc/wick/nftables/wick_usage.nft"]);
        assert_eq!(moved.plan().steps[0].undo.iter().map(Command::shown).collect::<Vec<_>>(), ["nft -f /etc/wick/nftables/wick_usage.nft"]);
        let still = propose(&concept, &[("way", "link-counters"), ("count_devices", "on")]);
        assert!(still.problems().iter().any(|p| p.says.contains("counts per connection only")), "{:?}", still.problems());
    }

    /// CD3-01: the connection counters hand the job to the per-device
    /// counters, which then load their table; without Count each device
    /// the move is refused with what to do.
    #[test]
    fn the_connection_counters_hand_over_to_the_per_device_counters_with_count_each_device_on() {
        let board = Simulated::new();
        let mut concept = adopted();
        let kept = concept.settings().replace("\"way\": \"nft-counters\"", "\"way\": \"link-counters\"");
        assert!(concept.load(&kept).is_ok(), "{kept}");
        concept.look(&mut |way, look| board.look(way, look));
        assert_eq!(concept.way().map(|w| w.id), Some("link-counters"));
        let moved = propose(&concept, &[("way", "nft-counters"), ("count_devices", "on")]);
        assert!(moved.is_ready(), "{:?}", moved.problems());
        let shown: Vec<String> = moved.plan().steps.iter().flat_map(|s| &s.commands).map(Command::shown).collect();
        assert!(shown.iter().any(|c| c == "nft -f /etc/wick/nftables/wick_usage.nft"), "{shown:?}");
        let refused = propose(&concept, &[("way", "nft-counters"), ("count_devices", "off")]);
        assert!(refused.problems().iter().any(|p| p.says.contains("turn on Count each device")), "{:?}", refused.problems());
    }
}
