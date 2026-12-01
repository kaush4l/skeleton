//! The nftables way of forwarding doors: wick's own table,
//! `table inet wick_doors`.
//!
//! What it reads: the running ruleset (`nft -j list ruleset`, to see its own
//! table and any other table that would turn the knocks away), its own
//! file, the boot file, `ip -j addr` and the roads to the internet (the
//! uplink and its address, the home networks), `ss` (the router's own doors,
//! never forwarded), and the fixed addresses the address pool left on the
//! machine (read with [`dnsmasq::fixed_addresses`], the one reader of them;
//! formerly only `/etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf`
//! and `/etc/wick-dnsmasq/<home>.hosts` (A23: what the other job left on the
//! machine, never its settings).
//!
//! What it writes: `/etc/wick/nftables/wick_doors.nft`, with
//!
//! - a `dstnat` chain (prerouting, priority dstnat): one `dnat ip to` rule
//!   per door for knocks arriving on the uplink; with hairpin on, one more
//!   per door for home devices knocking on the uplink's address; then the
//!   DMZ device's two catch-all rules (TCP and UDP), each leaving out every
//!   door the router itself answers on;
//! - with hairpin on, a `srcnat` chain (postrouting, priority srcnat) that
//!   masquerades looped-back knocks, so the answer comes back through the
//!   router (RFC 4787 REQ-9).
//!
//! The gatekeeper's forward chain accepts `ct status dnat`, so these
//! knocks pass it. What Apply does: check a scratch copy with `nft -c -f`,
//! then load the file with `nft -f` (one transaction, only this table). No
//! doors and no DMZ device: the table and its file are removed. Every step
//! is high impact: a door widens what the internet can reach.

use std::net::{IpAddr, Ipv4Addr};

use wick_core::{Allow, Answer, Answers, Change, Look, Need, Plan, Problem, Thing, Way, WayAbout};

use super::{warnings, DoorForwarding, Seen, Settings};
use crate::firewall::{interface_holding, ipv4_networks, nft_list, nft_strings, own_addresses, CLIENT_REPLY_PORTS};
use crate::net::is_interface_name;
use crate::programs::nft::{self, NewChain, OwnTable, TableState};
use crate::programs::{dnsmasq, ip, ss};

/// This job's own table (named in `programs/nft.rs`, which hosting reads).
pub const TABLE: OwnTable = nft::DOORS;

pub const WAY: WayAbout = WayAbout {
    job: "door-forwarding",
    id: "nftables",
    title: "nftables: wick's own table",
    trade_off: "Exact and visible: every door is one rule with its name, in one table that loads in one step; IPv4 only, and every door must point at a fixed address.",
    reads: &[
        nft::READ_RULESET,
        nft::READ_BOOT_FILE,
        ip::READ_ADDRESSES,
        ip::READ_ROUTES_V4,
        ip::READ_ROUTES_V6,
        ss::READ_SOCKETS,
        dnsmasq::READ_FIXED_ADDRESSES,
        dnsmasq::READ_OLD_FIXED_ADDRESSES,
        dnsmasq::READ_OWN_FIXED_ADDRESSES,
    ],
    changes: &[
        Change::low(Allow::File { path: TABLE.check_file }, "writes the new doors to a scratch copy that nothing loads"),
        Change::low(Allow::Program { program: "nft", args: &["-c", "-f", TABLE.check_file] }, "checks the scratch copy without loading it; changes nothing"),
        Change::high(Allow::File { path: TABLE.file }, "writes the doors, which load again at boot"),
        Change::high(
            Allow::Program { program: "nft", args: &["-f", TABLE.file] },
            "opens or changes doors in one step: the internet can then reach those home devices",
        ),
        Change::high(
            Allow::Program { program: "nft", args: &["destroy", "table", "inet", TABLE.name] },
            "closes every door: whoever used them from outside is cut off",
        ),
    ],
    needs: &[Need { thing: Thing::Program("nft"), why: "loads and reads the firewall's tables", install: "apt install nftables" }],
    source: file!(),
};

pub struct Nftables;

/// What only this way knows: its own table's state.
pub type Facts = TableState;

impl Way<DoorForwarding> for Nftables {
    type Own = ();
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &(), seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let mut looks = nft::table_looks(&TABLE);
        looks.extend([ip::addresses(), ip::routes_v4(), ip::routes_v6(), ss::sockets()]);
        // The address pool's fixed-address files; in the second round also
        // the dnsmasq way's, one per home network found in the first.
        looks.extend(dnsmasq::fixed_address_looks(&home_interfaces(seen)));
        looks
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, Facts) {
        let facts = nft::see_table(&TABLE, answers);
        let mut seen = Seen {
            source: "nft -j list ruleset, ip -j addr, ip -j route, ss, the address pool's fixed-address files, and the doors' own file"
                .into(),
            ruleset: facts.ruleset.clone(),
            running: facts.running(),
            drift: facts.drift.clone(),
            at_boot: facts.at_boot,
            notes: facts.notes.clone(),
            ..Seen::default()
        };
        let interfaces = match answers.text(&ip::addresses()).map(ip::parse_interfaces) {
            Some(Ok(interfaces)) => interfaces,
            Some(Err(why)) => {
                seen.notes.push(why);
                Vec::new()
            }
            None => Vec::new(),
        };
        let mut routes = Vec::new();
        for (look, ipv6) in [(ip::routes_v4(), false), (ip::routes_v6(), true)] {
            if let Some(Ok(more)) = answers.text(&look).map(|t| ip::parse_routes(t, ipv6)) {
                routes.extend(more);
            }
        }
        seen.uplinks_now = ip::uplinks(&routes);
        seen.ipv6_upstream = routes.iter().any(|r| r.ipv6 && r.is_internet_road());
        seen.ipv6_home_global = interfaces
            .iter()
            .filter(|i| !seen.uplinks_now.contains(&i.ifname) && i.ifname != "lo")
            .flat_map(|i| &i.addr_info)
            .filter_map(|a| a.local.parse::<std::net::Ipv6Addr>().ok())
            .any(|a| (a.segments()[0] & 0xe000) == 0x2000);
        seen.own_addresses = own_addresses(&interfaces);
        for (net, dev) in ipv4_networks(&interfaces) {
            match net.address {
                IpAddr::V4(address) if seen.uplinks_now.contains(&dev) => seen.uplink_addresses.push(address),
                _ if dev == "lo" || !is_interface_name(&dev) => {}
                _ => seen.inside.push((net, dev)),
            }
        }
        see_fixed(&mut seen, answers);
        let uplink_ips: Vec<IpAddr> = seen.uplink_addresses.iter().map(|a| IpAddr::V4(*a)).collect();
        match answers.get(&ss::sockets()) {
            Some(Answer::Text(text)) => {
                let sockets = ss::parse_sockets(text);
                for socket in ss::facing(&sockets, &uplink_ips) {
                    let program = socket.programs.first().cloned().unwrap_or_else(|| "a program ss could not name".into());
                    let door = (socket.protocol.clone(), socket.local_port, program);
                    if !seen.router_doors.contains(&door) && interface_holding(&interfaces, socket.local).is_none_or(|i| i != "lo") {
                        seen.router_doors.push(door);
                    }
                }
            }
            Some(Answer::Failed(why)) => seen.notes.push(format!("The router's own doors could not be read (ss): {why}")),
            _ => {}
        }
        for port in CLIENT_REPLY_PORTS {
            seen.router_doors.push(("udp".into(), port, "the router's own DHCP and DHCPv6 replies".into()));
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
        if new.doors.is_empty() && new.dmz.is_none() {
            return nft::plan_unload(
                &TABLE,
                facts,
                "Close every door: remove the doors' table and its file",
                "Anyone using a door from outside is cut off.",
            );
        }
        let text = nft::table_text(&TABLE, "Door forwarding", &body(new, seen));
        let mut notice =
            String::from("New knocks follow the new doors at once; conversations already going on keep their old way until they end.");
        if seen.behind_another_nat() {
            notice.push_str(" The uplink is behind another router (double NAT), so knocks from the internet will still not arrive.");
        }
        for warning in warnings(new) {
            notice.push(' ');
            notice.push_str(&warning);
        }
        nft::plan_load(&TABLE, facts, &text, "Load the doors (one step)", &notice)
    }
}

/// The home networks' interfaces seen so far.
fn home_interfaces(seen: &Seen) -> Vec<String> {
    seen.inside.iter().map(|(_, dev)| dev.clone()).collect()
}

/// The fixed addresses the address pool left, through the one reader of
/// them ([`dnsmasq::fixed_addresses`]). `None` only when no file could be
/// read.
fn see_fixed(seen: &mut Seen, answers: &Answers) {
    match dnsmasq::fixed_addresses(answers, &home_interfaces(seen)) {
        Ok(found) => seen.fixed = Some(found.into_iter().map(|f| f.address).collect::<Vec<Ipv4Addr>>()),
        Err(why) => {
            seen.notes.extend(why.into_iter().map(|w| format!("The address pool's fixed addresses could not be read: {w}")));
            seen.fixed = None;
        }
    }
}

/// The inside of `table inet wick_doors`.
fn body(s: &Settings, seen: &Seen) -> String {
    let mut dstnat = NewChain::new("dstnat", "type nat hook prerouting priority dstnat; policy accept");
    let mut srcnat = NewChain::new("srcnat", "type nat hook postrouting priority srcnat; policy accept");
    if seen.uplinks_now.is_empty() {
        return String::new();
    }
    let uplink = nft_strings(&seen.uplinks_now);
    let outside_addresses = nft_list(seen.uplink_addresses.iter().map(Ipv4Addr::to_string).collect());
    let mut looped: Vec<&str> = Vec::new();
    for door in &s.doors {
        let target = match door.inside {
            Some(port) => format!("{}:{port}", door.to),
            None => door.to.to_string(),
        };
        let knock = door.protocol.nft_dport(door.outside);
        dstnat.rule(&format!("meta nfproto ipv4 iifname {uplink} {knock} dnat ip to {target}"), &format!("door {}", door.name));
        let home = seen.network_of(door.to).map(|(_, dev)| dev.as_str());
        if let (true, false, Some(home)) = (s.hairpin, seen.uplink_addresses.is_empty(), home) {
            dstnat.rule(
                &format!("meta nfproto ipv4 iifname \"{home}\" ip daddr {outside_addresses} {knock} dnat ip to {target}"),
                &format!("door {}, from home by the outside address", door.name),
            );
            if !looped.contains(&home) {
                looped.push(home);
            }
        }
    }
    if let Some(dmz) = s.dmz {
        for protocol in ["tcp", "udp"] {
            let own: Vec<String> =
                seen.router_doors.iter().filter(|(p, _, _)| p == protocol).map(|(_, port, _)| port.to_string()).collect();
            let rule = if own.is_empty() {
                format!("meta nfproto ipv4 iifname {uplink} meta l4proto {protocol} dnat ip to {dmz}")
            } else {
                let mut own = own;
                own.sort_by_key(|p| p.parse::<u16>().unwrap_or(0));
                own.dedup();
                format!("meta nfproto ipv4 iifname {uplink} {protocol} dport != {} dnat ip to {dmz}", nft_list(own))
            };
            dstnat.rule(&rule, &format!("every other {} knock goes to the DMZ device", protocol.to_uppercase()));
        }
    }
    for home in looped {
        srcnat.rule(
            &format!("iifname \"{home}\" oifname \"{home}\" ct status dnat masquerade"),
            "hairpin: answers come back through the router",
        );
    }
    let mut text = dstnat.text();
    if !srcnat.is_empty() {
        text.push_str(&srcnat.text());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Command, Impact, Proposal};

    /// The board, with a fixed address for 10.77.0.50 in the address
    /// pool's NetworkManager file and, when `nm_shared` is false, without
    /// NetworkManager's shared table (synthetic: a home network that is not
    /// in shared mode). The uplink stays the hotel's.
    fn board(nm_shared: bool) -> impl FnMut(&WayAbout, &Look) -> Answer {
        move |way, look| {
            if look == &Look::file(dnsmasq::OLD_FIXED_ADDRESSES) {
                return Answer::Text("dhcp-host=02:00:00:00:00:0e,10.77.0.50,console\n".into());
            }
            if look == &nft::ruleset() && !nm_shared {
                return Answer::Text(
                    r#"{"nftables": [{"metainfo": {"version": "1.0.9", "release_name": "synthetic", "json_schema_version": 1}}]}"#.into(),
                );
            }
            Simulated::new().look(way, look)
        }
    }

    fn concept(nm_shared: bool) -> Concept {
        let sim = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| sim.has(thing));
        concept.adopt(&mut board(nm_shared));
        concept.look(&mut board(nm_shared));
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    fn file_of(proposal: &Proposal) -> String {
        let written = proposal.plan().steps.iter().flat_map(|s| &s.commands).find_map(|c| match c {
            Command::WriteFile { path, content, .. } if path == TABLE.file => Some(content.clone()),
            _ => None,
        });
        written.unwrap_or_default()
    }

    #[test]
    fn the_board_has_no_ipv6_road_so_the_page_says_no_ipv6_door_can_matter() {
        let page = concept(true).page().labels().join("\n");
        assert!(page.contains("the uplink has no IPv6 road to the internet now"), "{page}");
    }

    #[test]
    fn on_the_board_networkmanagers_table_would_turn_every_door_away() {
        let proposal = propose(&concept(true), &[("doors", "console tcp 8080 10.77.0.50:80")]);
        let says: Vec<&str> = proposal.problems().iter().map(|p| p.says.as_str()).collect();
        assert!(says.iter().any(|s| s.contains("table ip nm-shared-br-wick turns away every new connection into br-wick")), "{says:?}");
    }

    #[test]
    fn a_door_becomes_one_dnat_rule_on_the_uplink_and_is_high_impact() {
        let proposal = propose(&concept(false), &[("doors", "console tcp 8080 10.77.0.50:80")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let text = file_of(&proposal);
        assert!(text.contains("type nat hook prerouting priority dstnat; policy accept;"));
        assert!(
            text.contains("meta nfproto ipv4 iifname \"wlx020000000a90\" tcp dport 8080 dnat ip to 10.77.0.50:80 comment \"door console\"")
        );
        assert!(!text.contains("srcnat"), "no hairpin unless asked");
        assert_eq!(proposal.impact(), Impact::High);
        let notice = proposal.plan().steps[1].notice.clone().unwrap_or_default();
        assert!(notice.contains("double NAT"), "the plan says knocks will still not arrive: {notice}");
    }

    #[test]
    fn hairpin_adds_a_loop_back_rule_and_a_masquerade() {
        let proposal = propose(&concept(false), &[("doors", "console tcp 8080 10.77.0.50:80"), ("hairpin", "on")]);
        let text = file_of(&proposal);
        assert!(text.contains("iifname \"br-wick\" ip daddr 192.168.10.212 tcp dport 8080 dnat ip to 10.77.0.50:80"));
        assert!(text.contains("iifname \"br-wick\" oifname \"br-wick\" ct status dnat masquerade"));
        assert_eq!(proposal.advanced_changes(), ["Reach doors from home by the outside address"]);
    }

    #[test]
    fn the_dmz_device_never_gets_the_routers_own_doors() {
        let proposal = propose(&concept(false), &[("dmz", "10.77.0.50")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let text = file_of(&proposal);
        assert!(text.contains("iifname \"wlx020000000a90\" tcp dport != 22 dnat ip to 10.77.0.50"), "{text}");
        assert!(text.contains("udp dport != { 67, 68, 546, 5353, 41641, 59138 } dnat ip to 10.77.0.50"), "{text}");
    }

    #[test]
    fn closing_every_door_runs_nothing_when_there_were_none() {
        assert!(propose(&concept(false), &[("doors", ""), ("dmz", "")]).plan().is_empty());
    }

    #[test]
    fn a_door_to_an_address_that_is_not_fixed_is_refused() {
        let proposal = propose(&concept(false), &[("doors", "cam tcp 8443 10.77.0.70:443")]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("not a fixed address yet")));
    }

    #[test]
    fn the_board_page_says_double_nat() {
        assert!(concept(true).page().labels().join("\n").contains("no: double NAT"));
    }

    #[test]
    fn a_fixed_address_the_pool_just_kept_is_one_a_door_may_point_at() {
        // The address pool (NetworkManager shared way) plans a fixed address
        // on the simulated board, and its plan runs there; door forwarding
        // then looks at the same board through the one reader.
        let board = Simulated::new();
        let mut pool = crate::jobs::address_pool::concept();
        pool.probe(&|thing| board.has(thing));
        pool.adopt(&mut |way, look| board.look(way, look));
        pool.look(&mut |way, look| board.look(way, look));
        let fixed = pool.propose(&[("fixed".to_string(), "02:00:00:00:00:0e 10.77.0.50 console".to_string())]);
        assert!(fixed.is_ready(), "{:?}", fixed.problems());
        let way = fixed.way().copied().unwrap_or(WAY);
        for command in fixed.plan().steps.iter().flat_map(|s| &s.commands) {
            assert!(board.run(&way, command).is_ok(), "{}", command.short());
        }
        assert!(board.file(dnsmasq::FIXED_ADDRESSES).is_some_and(|f| f.contains("10.77.0.50")), "the pool wrote the shared file");
        let mut doors = super::super::concept();
        doors.probe(&|thing| board.has(thing));
        doors.adopt(&mut |way, look| board.look(way, look));
        doors.look(&mut |way, look| board.look(way, look));
        let proposal = propose(&doors, &[("doors", "console tcp 8080 10.77.0.50:80")]);
        assert!(!proposal.problems().iter().any(|p| p.says.contains("not a fixed address")), "{:?}", proposal.problems());
    }

    #[test]
    fn the_plan_runs_through_the_simulated_board() {
        let sim = Simulated::new();
        let proposal = propose(&concept(false), &[("doors", "console tcp 8080 10.77.0.50:80")]);
        for command in proposal.plan().steps.iter().flat_map(|s| &s.commands) {
            assert!(sim.run(&WAY, command).is_ok(), "{}", command.short());
        }
    }
}
