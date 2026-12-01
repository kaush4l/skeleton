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
//!   router (RFC 4787 REQ-9);
//! - with IPv6 doors, a `pinholes` chain (forward, priority `filter - 10`,
//!   so before the gatekeeper's forward chain at `filter`): for each door,
//!   a new connection from the uplink to the device's IPv6 address and door
//!   gets the pinhole bit on its connection mark
//!   (`ct mark set ct mark or 0x08000000`, [`PINHOLE_MARK`], keeping every
//!   other bit). Nothing is accepted or rewritten here.
//!
//! The gatekeeper's forward chain accepts `ct status dnat`, so the IPv4
//! knocks pass it, and connections whose mark holds the pinhole bit
//! (`ct mark & 0x08000000 == 0x08000000 accept`), so the IPv6 ones do. This
//! way reads whether it does from the running rules. What Apply does: check a scratch copy with `nft -c -f`,
//! then load the file with `nft -f` (one transaction, only this table). No
//! doors and no DMZ device: the table and its file are removed. Every step
//! is high impact: a door widens what the internet can reach.

use std::net::{IpAddr, Ipv4Addr};

use wick_core::{Allow, Answer, Answers, Change, Look, Need, Plan, Problem, Thing, Way, WayAbout};

use super::{warnings, DoorForwarding, Seen, Settings};
use crate::firewall::{
    interface_holding, ipv4_networks, networks_on, nft_list, nft_strings, own_addresses, CLIENT_REPLY_PORTS, GUARD_TABLE, PINHOLE_MARK,
};
use crate::net::is_interface_name;
use crate::programs::nft::{self, NewChain, OwnTable, TableState};
use crate::programs::{dnsmasq, ip, ss};

/// This job's own table (named in `programs/nft.rs`, which hosting reads).
pub const TABLE: OwnTable = nft::DOORS;

/// Where the IPv6 doors' chain runs: the forward hook, just before the
/// gatekeeper's forward chain (`filter`, 0), so the mark is on the
/// connection when the gatekeeper looks. nftables runs a hook's chains in
/// priority order, lowest first (nft(8), "CHAINS": "Chains are ordered by
/// priority").
pub const PINHOLE_PRIORITY: &str = "filter - 10";

/// [`PINHOLE_PRIORITY`] as a number (`filter` is 0).
pub const PINHOLE_PRIORITY_NUMBER: i64 = -10;

pub const WAY: WayAbout = WayAbout {
    job: "door-forwarding",
    id: "nftables",
    title: "nftables: wick's own table",
    trade_off: "Exact and visible: every door is one rule with its name, in one table that loads in one step; every IPv4 door must point at a fixed address, and IPv6 doors open only once the gatekeeper honours their mark.",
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
        seen.inside_v6 = home_v6_networks(&interfaces, &seen.uplinks_now);
        seen.pinholes_pass = facts.ruleset.as_ref().map(gatekeeper_takes_pinholes);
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
        if new.doors.is_empty() && new.dmz.is_none() && new.pinholes.is_empty() {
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
        let ipv4 = !new.doors.is_empty() || new.dmz.is_some();
        if ipv4 && seen.behind_another_nat() {
            notice.push_str(" The uplink is behind another router (double NAT), so IPv4 knocks from the internet will still not arrive.");
        }
        if !new.pinholes.is_empty() && seen.pinholes_pass != Some(true) {
            notice.push_str(" The gatekeeper does not let marked connections through yet, so the IPv6 doors open nothing until it does.");
        }
        for warning in warnings(new) {
            notice.push(' ');
            notice.push_str(&warning);
        }
        nft::plan_load(&TABLE, facts, &text, "Load the doors (one step)", &notice)
    }
}

/// The router's internet IPv6 networks on its home side: global
/// (2000::/3) networks on every interface but the uplinks, loopback and
/// tunnels, as network addresses with their connection.
fn home_v6_networks(interfaces: &[ip::Interface], uplinks: &[String]) -> Vec<(crate::net::Cidr, String)> {
    let global = crate::net::Cidr::parse("2000::/3");
    let mut found = Vec::new();
    for interface in interfaces {
        let name = interface.ifname.as_str();
        if name == "lo" || uplinks.iter().any(|u| u == name) || crate::firewall::is_tunnel_interface(name) || !is_interface_name(name) {
            continue;
        }
        for net in networks_on(interfaces, &[name], "inet6") {
            if global.is_some_and(|g| g.contains(net.address)) {
                found.push((net, interface.ifname.clone()));
            }
        }
    }
    found
}

/// Does the gatekeeper's running table accept connections that carry the
/// pinhole bit? A rule in `table inet wick_gatekeeper` that matches the
/// connection mark against [`PINHOLE_MARK`] and accepts.
fn gatekeeper_takes_pinholes(ruleset: &nft::Ruleset) -> bool {
    let bit = PINHOLE_MARK.to_string();
    ruleset.rules_of("inet", GUARD_TABLE).any(|rule| {
        let accepts = rule.expr.iter().any(|s| s.get("accept").is_some());
        let names_the_mark = rule.matches().iter().any(|(what, _, value)| what.contains("ct mark") && value.contains(&bit))
            || serde_json::to_string(&rule.expr).is_ok_and(|t| t.contains("\"mark\"") && t.contains(&bit));
        accepts && names_the_mark
    })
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
        // A door only for chosen senders matches their source first
        // (features 6.6): a knock from anyone else is not rewritten, so it
        // meets the gatekeeper's input chain as a knock on the router.
        let (only, for_whom) = match door.only_from {
            Some(senders) => (format!("ip saddr {senders} "), format!(", only from {senders}")),
            None => (String::new(), String::new()),
        };
        let knock = door.protocol.nft_dport(door.outside);
        dstnat.rule(
            &format!("meta nfproto ipv4 iifname {uplink} {only}{knock} dnat ip to {target}"),
            &format!("door {}{for_whom}", door.name),
        );
        let home = seen.network_of(door.to).map(|(_, dev)| dev.as_str());
        if let (true, false, Some(home)) = (s.hairpin, seen.uplink_addresses.is_empty(), home) {
            dstnat.rule(
                &format!("meta nfproto ipv4 iifname \"{home}\" {only}ip daddr {outside_addresses} {knock} dnat ip to {target}"),
                &format!("door {}, from home by the outside address", door.name),
            );
            if !looped.contains(&home) {
                looped.push(home);
            }
        }
    }
    let mut pinholes = NewChain::new("pinholes", &format!("type filter hook forward priority {PINHOLE_PRIORITY}; policy accept"));
    for hole in &s.pinholes {
        let knock = hole.protocol.nft_dport(hole.ports);
        pinholes.rule(
            &format!(
                "meta nfproto ipv6 iifname {uplink} ip6 daddr {} {knock} ct state new ct mark set ct mark or {PINHOLE_MARK:#010x}",
                hole.to
            ),
            &format!("IPv6 door {}: the gatekeeper lets marked connections in", hole.name),
        );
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
    if !pinholes.is_empty() {
        text.push_str(&pinholes.text());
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
        assert!(page.contains("The uplink has no IPv6 road to the internet now"), "{page}");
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
    fn a_door_for_chosen_senders_rewrites_only_their_knocks() {
        // F-21: a door only for chosen senders (features 6.6).
        let proposal = propose(&concept(false), &[("doors", "console tcp 8080 10.77.0.50:80 198.51.100.0/24")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let text = file_of(&proposal);
        assert!(
            text.contains("meta nfproto ipv4 iifname \"wlx020000000a90\" ip saddr 198.51.100.0/24 tcp dport 8080 dnat ip to 10.77.0.50:80 comment \"door console, only from 198.51.100.0/24\""),
            "{text}"
        );
        let one = file_of(&propose(&concept(false), &[("doors", "console tcp 8080 10.77.0.50:80 198.51.100.7")]));
        assert!(one.contains("ip saddr 198.51.100.7 tcp dport 8080"), "{one}");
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

    /// The board with internet IPv6 (synthetic: the hotel offers none): a
    /// global address on the home bridge, an IPv6 default route out of the
    /// uplink, no NetworkManager shared table, and the gatekeeper's table
    /// with or without its rule for the pinhole mark.
    fn ipv6_board(marked: bool) -> impl FnMut(&WayAbout, &Look) -> Answer {
        move |way, look| {
            if look == &ip::addresses() {
                let text = crate::programs::fixture("ip-addr.json");
                let bridge = text.find(r#""ifname":"br-wick""#).unwrap_or(0);
                let at = bridge + text[bridge..].find(r#""addr_info":["#).unwrap_or(0) + r#""addr_info":["#.len();
                let public = r#"{"family":"inet6","local":"2001:db8:77::1","prefixlen":64},"#;
                return Answer::Text(format!("{}{public}{}", &text[..at], &text[at..]));
            }
            if look == &ip::routes_v6() {
                let text = crate::programs::fixture("ip6-route-all.json");
                let road = r#"{"dst":"default","gateway":"fe80::1","dev":"wlx020000000a90","protocol":"ra","metric":600,"flags":[]},"#;
                return Answer::Text(text.replacen('[', &format!("[{road}"), 1));
            }
            if look == &nft::ruleset() {
                let rule = if marked {
                    r#",{"rule": {"family": "inet", "table": "wick_gatekeeper", "chain": "forward", "handle": 9, "comment": "IPv6 doors", "expr": [{"match": {"op": "==", "left": {"&": [{"ct": {"key": "mark"}}, 134217728]}, "right": 134217728}}, {"accept": null}]}}"#
                } else {
                    ""
                };
                return Answer::Text(format!(
                    r#"{{"nftables": [{{"metainfo": {{"version": "1.0.9", "release_name": "synthetic", "json_schema_version": 1}}}},
                    {{"table": {{"family": "inet", "name": "wick_gatekeeper"}}}},
                    {{"chain": {{"family": "inet", "table": "wick_gatekeeper", "name": "forward", "type": "filter", "hook": "forward", "prio": 0, "policy": "drop"}}}}{rule}]}}"#
                ));
            }
            Simulated::new().look(way, look)
        }
    }

    fn ipv6_concept(marked: bool) -> Concept {
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut ipv6_board(marked));
        concept.look(&mut ipv6_board(marked));
        concept
    }

    #[test]
    fn an_ipv6_door_marks_new_connections_in_a_chain_before_the_gatekeepers() {
        let proposal = propose(&ipv6_concept(true), &[("pinholes", "nas tcp 443 2001:db8:77::50")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let text = file_of(&proposal);
        assert!(text.contains("\tchain pinholes {\n\t\ttype filter hook forward priority filter - 10; policy accept;\n"), "{text}");
        assert!(
            text.contains(
                "meta nfproto ipv6 iifname \"wlx020000000a90\" ip6 daddr 2001:db8:77::50 tcp dport 443 ct state new ct mark set ct mark or 0x08000000 comment \"IPv6 door nas: the gatekeeper lets marked connections in\""
            ),
            "{text}"
        );
        assert!(!text.contains("dnat ip6") && !text.contains(" accept comment \"IPv6"), "nothing rewritten, nothing accepted here");
        assert_eq!(proposal.impact(), Impact::High);
        let notice = proposal.plan().steps[1].notice.clone().unwrap_or_default();
        assert!(!notice.contains("double NAT") && !notice.contains("does not let marked"), "{notice}");
    }

    #[test]
    fn the_mark_is_wicks_pinhole_bit_and_no_road_bit() {
        assert_eq!(format!("{PINHOLE_MARK:#010x}"), "0x08000000");
        assert_eq!(PINHOLE_MARK & crate::firewall::WICK_MARK_MASK, PINHOLE_MARK, "inside wick's own bits");
        assert_eq!(PINHOLE_MARK & crate::firewall::ROAD_MARK_MASK, 0, "never read as a road");
        assert_eq!(PINHOLE_MARK.count_ones(), 1, "one bit, so `or` keeps every other mark");
    }

    #[test]
    fn the_pinhole_chain_runs_before_the_gatekeepers_forward_chain() {
        let (word, offset) = PINHOLE_PRIORITY.split_once(" - ").unwrap_or(("", ""));
        assert_eq!((word, offset.parse::<i64>().map(|o| -o)), ("filter", Ok(PINHOLE_PRIORITY_NUMBER)));
        // nftables' `filter` priority is 0 (nft(8), "CHAINS", standard
        // priority names); the gatekeeper's forward chain is written at it.
        let gatekeeper = include_str!("../gatekeeper/nftables.rs");
        assert!(gatekeeper.contains("\"type filter hook forward priority filter; policy drop\""));
        let running = match ipv6_board(true)(&WAY, &nft::ruleset()) {
            Answer::Text(text) => nft::parse_ruleset(&text).unwrap_or_default(),
            _ => nft::Ruleset::default(),
        };
        let forward = running.chains.iter().find(|c| c.table == GUARD_TABLE && c.hook.as_deref() == Some("forward"));
        assert!(forward.and_then(|c| c.priority).is_some_and(|p| PINHOLE_PRIORITY_NUMBER < p), "a lower priority runs first");
        let mut doors = ipv6_concept(true);
        let marked = |way: &WayAbout, look: &Look| ipv6_board(true)(way, look);
        doors.look(&mut { marked });
        assert!(doors.page().labels().join("\n").contains("The gatekeeper lets connections an IPv6 door marked through"));
    }

    /// A base chain's priority as nft(8) "CHAINS" spells it (`filter`,
    /// `mangle`, `dstnat`, `filter - 10`), as a number for the inet family.
    fn priority_number(words: &str) -> Option<i64> {
        let mut parts = words.split_whitespace();
        let base = match parts.next()? {
            "raw" => -300,
            "mangle" => -150,
            "dstnat" => -100,
            "filter" => 0,
            "security" => 50,
            "srcnat" => 100,
            number => number.parse().ok()?,
        };
        match (parts.next(), parts.next().and_then(|n| n.parse::<i64>().ok())) {
            (None, _) => Some(base),
            (Some("+"), Some(n)) => Some(base + n),
            (Some("-"), Some(n)) => Some(base - n),
            _ => None,
        }
    }

    /// Each base chain of a table file: its name, hook and priority.
    fn base_chains(text: &str) -> Vec<(String, String, i64)> {
        let mut found = Vec::new();
        let mut chain = String::new();
        for line in text.lines().map(str::trim) {
            if let Some(name) = line.strip_prefix("chain ").and_then(|l| l.strip_suffix(" {")) {
                chain = name.to_string();
            }
            let Some(rest) = line.strip_prefix("type filter hook ") else { continue };
            let Some((hook, rest)) = rest.split_once(" priority ") else { continue };
            let Some(priority) = rest.split(';').next().and_then(priority_number) else { continue };
            found.push((chain.clone(), hook.to_string(), priority));
        }
        found
    }

    /// The contract across two tables (cross item 5 of batch 5): door
    /// forwarding marks an IPv6 door's first packet with
    /// `firewall::PINHOLE_MARK` in a forward chain that runs before the
    /// gatekeeper's, and the gatekeeper's forward chain accepts exactly that
    /// mark, after replies and the never-allowed sources, before its drops.
    /// Both files are the ones each job's plan would load.
    #[test]
    fn the_pinhole_mark_and_the_gatekeepers_accept_agree_on_value_and_order_across_both_tables() {
        let doors = file_of(&propose(&ipv6_concept(true), &[("pinholes", "nas tcp 443 2001:db8:77::50")]));
        let guard = {
            let board = Simulated::new();
            let mut gatekeeper = crate::jobs::gatekeeper::concept();
            gatekeeper.probe(&|thing| board.has(thing));
            gatekeeper.adopt(&mut |way, look| board.look(way, look));
            gatekeeper.look(&mut |way, look| board.look(way, look));
            let typed = [("on".to_string(), "on".to_string())];
            let proposal = gatekeeper.propose(&typed);
            assert!(proposal.is_ready(), "{:?}", proposal.problems());
            proposal
                .plan()
                .steps
                .iter()
                .flat_map(|s| &s.commands)
                .find_map(|c| match c {
                    Command::WriteFile { path, content, .. } if path == crate::jobs::gatekeeper::nftables::TABLE.file => {
                        Some(content.clone())
                    }
                    _ => None,
                })
                .unwrap_or_default()
        };
        let mark = format!("{PINHOLE_MARK:#010x}");
        assert!(doors.contains(&format!("ct state new ct mark set ct mark or {mark}")), "{doors}");
        assert!(guard.contains(&format!("ct mark & {mark} == {mark} accept")), "{guard}");
        let pinholes = base_chains(&doors).into_iter().find(|(name, _, _)| name == "pinholes");
        let forward = base_chains(&guard).into_iter().find(|(name, _, _)| name == "forward");
        let (Some((_, hook_a, mark_at)), Some((_, hook_b, accept_at))) = (pinholes, forward) else {
            panic!("both base chains are written:\n{doors}\n{guard}")
        };
        assert_eq!((hook_a.as_str(), hook_b.as_str()), ("forward", "forward"), "the same hook");
        assert!(mark_at < accept_at, "the mark ({mark_at}) is set before the accept ({accept_at}) is asked");
        let forward_text = guard.split("chain forward {").nth(1).and_then(|r| r.split("\n\t}").next()).unwrap_or_default();
        let at = |needle: &str| forward_text.find(needle).unwrap_or_else(|| panic!("{needle} in the forward chain:\n{forward_text}"));
        let accept = at(&format!("ct mark & {mark} == {mark} accept"));
        assert!(at("ct state { established, related } accept") < accept, "replies first");
        assert!(
            at(&format!("ip6 saddr {} drop", crate::firewall::UNIQUE_LOCAL_V6)) < accept,
            "unique local addresses never cross, marked or not"
        );
        assert!(at("policy drop") < accept, "the chain's own word is drop: only the mark lets a new IPv6 connection in");
        assert!(!guard.contains("ct mark set"), "the gatekeeper never sets the door mark itself");
        assert!(!doors.contains("meta mark set"), "door forwarding never sets a road mark");
    }

    #[test]
    fn without_the_gatekeepers_rule_the_page_and_the_plan_say_the_doors_open_nothing() {
        let concept = ipv6_concept(false);
        assert!(concept.page().labels().join("\n").contains("do not let marked connections through"));
        let proposal = propose(&concept, &[("pinholes", "nas tcp 443 2001:db8:77::50")]);
        let notice = proposal.plan().steps.iter().filter_map(|s| s.notice.clone()).collect::<String>();
        assert!(notice.contains("open nothing until it does"), "{notice}");
    }

    #[test]
    fn an_ipv6_door_leads_only_to_a_devices_internet_address_on_a_home_network() {
        let said = |line: &str| {
            propose(&ipv6_concept(true), &[("pinholes", line)]).problems().iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" ")
        };
        assert!(said("x tcp 22 fd4a:7f13:c290::5").contains("not an internet IPv6 address"));
        assert!(said("x tcp 22 fe80::5").contains("not an internet IPv6 address"));
        assert!(said("x tcp 22 2001:db8:77::1").contains("the router itself"));
        assert!(said("x tcp 22 2001:db8:99::5")
            .contains("not on any of the router's internet IPv6 home networks (2001:db8:77::/64 on br-wick)"));
        assert!(said("a tcp 80 2001:db8:77::50\nb both 80 2001:db8:77::50").contains("same door of the same device"));
        assert_eq!(said("a tcp 80 2001:db8:77::50\nb tcp 80 2001:db8:77::51"), "", "two devices may each have door 80");
        let board = propose(&concept(true), &[("pinholes", "nas tcp 443 2001:db8:77::50")]);
        assert!(board.problems().iter().any(|p| p.says.contains("no home network has an internet IPv6 address now")));
    }

    #[test]
    fn an_ipv6_door_line_reads_back_as_written() {
        let line = "games udp 3074-3076 2001:db8:77::51";
        assert_eq!(super::super::parse_pinhole(line).map(|p| p.line()), Ok(line.to_string()));
        assert!(super::super::parse_pinhole("nas tcp 443 10.77.0.50").is_err_and(|(_, e)| e.contains("not an IPv6 address")));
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
