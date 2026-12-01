//! The nftables way of walling in the guest network: wick's own table,
//! `table inet wick_guest`.
//!
//! What it reads: the running ruleset (its own table, the gatekeeper's, and
//! NetworkManager's shared table for the guest bridge), its own file, the
//! boot file, `ip -j addr` (the guest bridge, its address and ports, the
//! other networks), `iw dev` (an access point in the guest bridge is the
//! guest Wi-Fi), whether an address pool runs there (NetworkManager's
//! shared table for the bridge, or the address pool's own dnsmasq unit
//! `wick-dnsmasq@<bridge>.service`) and the roads to the internet (where
//! guests may go).
//!
//! What it writes: `/etc/wick/nftables/wick_guest.nft`, two chains that
//! touch only traffic from or to the guest bridge (their policy is accept,
//! so everything else is left to the other tables):
//!
//! - `input`: guests may ask for an address (DHCP 67, DHCPv6 547), look up
//!   names (DNS 53), and send the ICMP and ICMPv6 messages a network needs;
//!   everything else they send to the router is refused, the admin pages
//!   included.
//! - `forward`: replies come back to guests, nobody starts a conversation
//!   with one; a guest pretending to have another address is dropped
//!   (BCP 38); private, shared, link-local and unique-local destinations are
//!   dropped (the home, the hotel's network, Tailscale, containers); the rest
//!   may go out through the uplink; anything else is dropped.
//!
//! The wall stands alone: it keeps guests in whether the gatekeeper is on
//! or off (a drop in any table wins). What Apply does: check a scratch copy
//! with `nft -c -f`, load it with `nft -f` (one transaction, only this
//! table). Off: the table and its file are removed. Every step is high
//! impact: a wrong wall lets guests into the home.

use wick_core::{Allow, Answers, Change, Look, Need, Plan, Problem, Thing, Way, WayAbout};

use super::{GuestNetwork, Seen, Settings};
use crate::address_plan;
use crate::firewall::{nft_list, nft_strings, NOT_INTERNET_V4, NOT_INTERNET_V6};
use crate::net::Cidr;
use crate::programs::nft::{self, NewChain, OwnTable, TableState};
use crate::programs::{ip, iw, systemctl};

/// The address pool's own dnsmasq for one network (the address pool job's
/// dnsmasq way runs one per network). Read, never changed.
fn pool_unit(bridge: &str) -> String {
    format!("wick-dnsmasq@{bridge}.service")
}

/// The wall's table, named in `programs/nft.rs` because the wireless
/// network reads it too.
pub const TABLE: OwnTable = nft::GUEST;

/// The gatekeeper's table, read (never changed) to see whether it knows
/// the guest bridge (A23: what another job left on the machine).
const GATEKEEPER_TABLE: &str = "wick_gatekeeper";

pub const WAY: WayAbout = WayAbout {
    job: "guest-network",
    id: "nftables",
    title: "nftables: wick's own table",
    trade_off: "A wall of its own that keeps guests in whether or not the gatekeeper is on, for IPv4 and IPv6, ready before the guest network exists; the guest network itself and its Wi-Fi name come from other jobs.",
    reads: &[
        nft::READ_RULESET,
        nft::READ_BOOT_FILE,
        ip::READ_ADDRESSES,
        ip::READ_ROUTES_V4,
        ip::READ_ROUTES_V6,
        iw::READ_DEVICES,
        Allow::Program { program: "systemctl", args: &["show", "-p", "ActiveState", "--value", "wick-dnsmasq@*.service"] },
    ],
    changes: &[
        Change::low(Allow::File { path: TABLE.check_file }, "writes the new wall to a scratch copy that nothing loads"),
        Change::low(Allow::Program { program: "nft", args: &["-c", "-f", TABLE.check_file] }, "checks the scratch copy without loading it; changes nothing"),
        Change::high(Allow::File { path: TABLE.file }, "writes the guest wall, which loads again at boot"),
        Change::high(
            Allow::Program { program: "nft", args: &["-f", TABLE.file] },
            "replaces the guest wall in one step: a wrong one lets guests into the home",
        ),
        Change::high(
            Allow::Program { program: "nft", args: &["destroy", "table", "inet", TABLE.name] },
            "takes the guest wall down: only the gatekeeper then keeps guests in",
        ),
    ],
    needs: &[Need { thing: Thing::Program("nft"), why: "loads and reads the firewall's tables", install: "apt install nftables" }],
    source: file!(),
};

pub struct Nftables;

/// What only this way knows: its own table's state.
pub type Facts = TableState;

impl Way<GuestNetwork> for Nftables {
    type Own = ();
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, _own: &(), _seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let mut looks = nft::table_looks(&TABLE);
        looks.extend([ip::addresses(), ip::routes_v4(), ip::routes_v6(), iw::devices()]);
        looks.push(systemctl::active_state(&pool_unit(&settings.bridge())));
        looks
    }

    fn see(&self, settings: &Settings, _own: &(), answers: &Answers) -> (Seen, Facts) {
        let facts = nft::see_table(&TABLE, answers);
        let bridge = settings.bridge();
        let mut seen = Seen {
            source: "nft -j list ruleset, ip -j addr, ip -j route, iw dev, and the wall's own file".into(),
            running: facts.running(),
            ruleset_read: facts.ruleset.is_some(),
            drift: facts.drift.clone(),
            at_boot: facts.at_boot,
            notes: facts.notes.clone(),
            ..Seen::default()
        };
        let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
        if let Some(found) = interfaces.iter().find(|i| i.ifname == bridge) {
            let addresses = found
                .addr_info
                .iter()
                .filter(|a| a.family == "inet")
                .filter_map(|a| Cidr::parse(&format!("{}/{}", a.local, a.prefixlen)))
                .collect();
            seen.bridge_addresses = Some(addresses);
        }
        let radios = answers.text(&iw::devices()).map(iw::parse_devices).unwrap_or_default();
        seen.access_points = radios
            .iter()
            .filter(|r| r.is_access_point())
            .filter(|r| interfaces.iter().any(|i| i.ifname == r.interface && i.master.as_deref() == Some(bridge.as_str())))
            .map(|r| r.interface.clone())
            .collect();
        let mut routes = Vec::new();
        for (look, ipv6) in [(ip::routes_v4(), false), (ip::routes_v6(), true)] {
            if let Some(Ok(more)) = answers.text(&look).map(|t| ip::parse_routes(t, ipv6)) {
                routes.extend(more);
            }
        }
        seen.uplinks_now = ip::uplinks(&routes);
        let named: Vec<(String, String)> = seen.uplinks_now.iter().map(|u| (u.clone(), "the uplink".to_string())).collect();
        seen.claims = address_plan::seen_claims(&interfaces, &named);
        let own_pool = systemctl::running(answers.get(&systemctl::active_state(&pool_unit(&bridge)))) == Some(true);
        seen.pool = own_pool;
        if let Some(ruleset) = &facts.ruleset {
            seen.pool |= ruleset.has_table("ip", &format!("nm-shared-{bridge}"));
            seen.gatekeeper_knows = ruleset
                .has_table(nft::FAMILY, GATEKEEPER_TABLE)
                .then(|| ruleset.interfaces_in(nft::FAMILY, GATEKEEPER_TABLE).contains(&bridge));
        }
        (seen, facts)
    }

    fn in_use(&self, seen: &Seen, _facts: &Facts) -> bool {
        seen.running
    }

    fn adopt(&self, seen: &Seen, _facts: &Facts) -> (Settings, ()) {
        (Settings { on: seen.running, ..Settings::default() }, ())
    }

    fn check(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, facts: &Facts) -> Vec<Problem> {
        nft::plan_problems(&TABLE, facts)
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, facts: &Facts) -> Plan {
        if !new.on {
            return nft::plan_unload(
                &TABLE,
                facts,
                "Take the guest wall down: remove its table and its file",
                "Only the gatekeeper's guest zone, if any, keeps guests in now.",
            );
        }
        let text = nft::table_text(&TABLE, "Guest network", &body(new, &seen.uplinks_now));
        let mut notice = String::from("Guests' new conversations follow the new wall at once; home devices notice nothing.");
        if seen.bridge_addresses.is_none() {
            notice.push_str(&format!(" {} does not exist yet: the wall is ready for it.", new.bridge()));
        }
        nft::plan_load(&TABLE, facts, &text, "Load the guest wall (one step)", &notice)
    }
}

/// The inside of `table inet wick_guest`.
fn body(s: &Settings, uplinks: &[String]) -> String {
    let guest = format!("\"{}\"", s.bridge());
    let mut input = NewChain::new("input", "type filter hook input priority filter; policy accept");
    input.rule(
        &format!("iifname {guest} ct state {{ established, related }} accept"),
        "replies to guests' own conversations with the router",
    );
    input.rule(&format!("iifname {guest} udp dport {{ 67, 547 }} accept"), "guests may ask for an address (DHCP, DHCPv6)");
    input.rule(&format!("iifname {guest} meta l4proto {{ tcp, udp }} th dport 53 accept"), "guests may look up names (DNS)");
    input.rule(
        &format!("iifname {guest} icmp type {{ echo-request, destination-unreachable, time-exceeded, parameter-problem }} accept"),
        "guests may ping the router and get IPv4 error messages",
    );
    input.rule(
        &format!(
            "iifname {guest} icmpv6 type {{ destination-unreachable, packet-too-big, time-exceeded, parameter-problem, echo-request, nd-router-solicit, nd-neighbor-solicit, nd-neighbor-advert, mld-listener-report, mld2-listener-report }} accept"
        ),
        "guests' IPv6 needs these messages to work at all",
    );
    input.rule(
        &format!("iifname {guest} meta l4proto tcp reject with tcp reset"),
        "guests reach nothing else on the router, its pages included",
    );
    input.rule(
        &format!("iifname {guest} reject with icmpx admin-prohibited"),
        "guests reach nothing else on the router, its pages included",
    );
    let mut forward = NewChain::new("forward", "type filter hook forward priority filter; policy accept");
    forward.rule(&format!("oifname {guest} ct state {{ established, related }} accept"), "replies to what guests started");
    forward.rule(&format!("oifname {guest} drop"), "nobody may start a conversation with a guest");
    forward.rule(&format!("iifname {guest} ip saddr != {} drop", s.address().network()), "a guest pretending to be someone else (BCP 38)");
    let v4 = nft_list(NOT_INTERNET_V4.iter().map(|(range, _)| range.to_string()).collect());
    let v6 = nft_list(NOT_INTERNET_V6.iter().map(|(range, _)| range.to_string()).collect());
    forward
        .rule(&format!("iifname {guest} ip daddr {v4} drop"), "internet only: not the home, the hotel's network, Tailscale or containers");
    forward.rule(&format!("iifname {guest} ip6 daddr {v6} drop"), "internet only: no private or link-local IPv6 addresses");
    if !uplinks.is_empty() {
        forward.rule(&format!("iifname {guest} oifname {} accept", nft_strings(uplinks)), "guests may use the internet");
    }
    forward.rule(&format!("iifname {guest} drop"), "guests reach nothing else");
    format!("{}{}", input.text(), forward.text())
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
    fn the_board_has_no_guest_network_yet_and_starts_off() {
        let concept = adopted();
        assert!(concept.settings().contains("\"on\": false"));
        let text = concept.page().labels().join("\n");
        assert!(text.contains("needs a second network") && text.contains("needs a second Wi-Fi name"));
    }

    #[test]
    fn the_wall_goes_up_before_the_guest_network_exists_and_is_high_impact() {
        let proposal = propose(&adopted(), &[("on", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let text = file_of(&proposal);
        for expected in [
            "iifname \"br-guest\" udp dport { 67, 547 } accept",
            "iifname \"br-guest\" meta l4proto { tcp, udp } th dport 53 accept",
            "iifname \"br-guest\" reject with icmpx admin-prohibited",
            "oifname \"br-guest\" ct state { established, related } accept",
            "oifname \"br-guest\" drop",
            "iifname \"br-guest\" ip saddr != 10.78.0.0/24 drop",
            "ip daddr { 0.0.0.0/8, 10.0.0.0/8, 100.64.0.0/10, 127.0.0.0/8, 169.254.0.0/16, 172.16.0.0/12, 192.168.0.0/16, 224.0.0.0/4, 240.0.0.0/4 } drop",
            "ip6 daddr { fc00::/7, fe80::/10 } drop",
            "iifname \"br-guest\" oifname \"wlx020000000a90\" accept",
        ] {
            assert!(text.contains(expected), "missing: {expected}\n{text}");
        }
        let private = text.find("ip daddr {").unwrap_or(usize::MAX);
        let out = text.find("oifname \"wlx020000000a90\" accept").unwrap_or(0);
        assert!(private < out, "private destinations are dropped before guests may go out");
        assert_eq!(proposal.impact(), Impact::High);
        assert!(proposal.plan().steps[1].notice.as_deref().is_some_and(|n| n.contains("does not exist yet")));
    }

    #[test]
    fn another_guest_range_moves_the_spoofing_check() {
        let text = file_of(&propose(&adopted(), &[("on", "on"), ("address", "192.168.50.1/24")]));
        assert!(text.contains("ip saddr != 192.168.50.0/24 drop"));
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        assert!(propose(&adopted(), &[("on", "off")]).plan().is_empty());
    }

    #[test]
    fn the_plan_runs_through_the_simulated_board() {
        let sim = Simulated::new();
        for command in propose(&adopted(), &[("on", "on")]).plan().steps.iter().flat_map(|s| &s.commands) {
            assert!(sim.run(&WAY, command).is_ok(), "{}", command.short());
        }
    }
}
