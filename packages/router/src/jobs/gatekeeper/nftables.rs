//! The nftables way of keeping the gate: wick's own table,
//! `table inet wick_gatekeeper`.
//!
//! What it reads: the whole running ruleset (`nft -j list ruleset`, which
//! needs root), every interface and address (`ip -j addr`), the roads to the
//! internet (`ip -j -4|-6 route show table all`), who listens and who is
//! talking (`ss -H -t -u -a -n -p`), its own file, and the boot file.
//!
//! What it writes: one file, `/etc/wick/nftables/wick_gatekeeper.nft`,
//! holding two base chains, built from the zones in the settings:
//!
//! - `input` (knocks on the router itself), policy drop: loopback; broken
//!   packets dropped; replies accepted; the admin doors dropped from the
//!   uplink before anything else; home and tunnel accepted; from the uplink
//!   only a SYN-flood limit, DHCP and DHCPv6 replies, the error messages
//!   IPv4 and IPv6 need, neighbour discovery, the tunnel's door, pings if
//!   wanted and doors the owner opened, the rest rejected or dropped; from
//!   guests only DHCP, DNS and the essential ICMP; containers nothing.
//! - `forward` (traffic passing through), policy drop: broken packets
//!   dropped; replies accepted; `ct status dnat` accepted, so doors that
//!   door forwarding opens pass (A22); then home, tunnel, guest and
//!   containers to where their zone may go. Nothing new from the uplink.
//!
//! Every rule says why it is there (its comment). A connection in no zone
//! matches nothing and meets the policy: dropped (`docs/standard.md` B-10).
//!
//! What Apply does: write a scratch copy, check it with `nft -c -f`, write
//! the live file and load it with `nft -f` (one transaction that replaces
//! only this table: [`crate::programs::nft::load`]). Turning it off removes
//! the table and its file. Undo loads the old file again, or removes the
//! table if there was none. Every step is high impact.

use wick_core::{Allow, Answer, Answers, Change, Look, Need, Plan, Problem, Thing, Way, WayAbout};

use super::{
    first_settings, Gatekeeper, Knock, Seen, Settings, WireGuardDoor, Zone, ICMP_RATE, SYN_BURST, SYN_RATE, TUNNEL_PORT, WIREGUARD_NAMES,
};
use crate::firewall::{nft_list, nft_names};
use crate::net::IfName;
use crate::programs::nft::{self, NewChain, OwnTable, TableState};
use crate::programs::{ip, nmcli, ss};

pub const TABLE: OwnTable = OwnTable {
    name: crate::firewall::GUARD_TABLE,
    file: "/etc/wick/nftables/wick_gatekeeper.nft",
    check_file: "/etc/wick/nftables/wick_gatekeeper.check",
};

/// Where the fail-closed table is written at boot before it is loaded. Not
/// `*.nft`, so nothing loads it by accident.
pub const FAIL_CLOSED_FILE: &str = "/etc/wick/nftables/wick_gatekeeper.fail-closed";

/// The fail-closed table: what `wickd apply-kept` loads at boot when the
/// gatekeeper's kept file is there but will not load (docs/standard.md
/// B-02: the router ends blocking, not open). It does not know the owner's
/// zones, so it lets in only what keeps the owner in and the router
/// working: loopback, the home bridge `br-wick` (wick's own name for it)
/// and Tailscale (`tailscale0`, and its door on any connection), replies,
/// the router's own DHCP and DHCPv6 replies, and the ICMP and ICMPv6
/// messages RFC 4890 says must pass. Home devices keep the internet; nothing
/// new comes in. It has the same table's name, so the owner's next apply
/// replaces it in one step.
pub const FAIL_CLOSED: &str = "\
# Written by wickd at boot (gatekeeper): the fail-closed table, because the kept gatekeeper file would not load.
# It lets in only loopback, the home bridge br-wick and Tailscale. Fix the gatekeeper on its page, then apply.
table inet wick_gatekeeper
delete table inet wick_gatekeeper
table inet wick_gatekeeper {
\tchain input {
\t\ttype filter hook input priority filter; policy drop;
\t\tiifname \"lo\" accept comment \"the router talking to itself\"
\t\tct state invalid drop comment \"broken packets that belong to no conversation\"
\t\tct state { established, related } accept comment \"replies to conversations already allowed\"
\t\tiifname { \"br-wick\", \"tailscale0\" } accept comment \"fail-closed: only the home bridge and Tailscale may reach the router\"
\t\tudp sport 67 udp dport 68 accept comment \"DHCP replies that give the router its own address\"
\t\tip6 saddr fe80::/10 udp sport 547 udp dport 546 accept comment \"DHCPv6 replies for the router itself\"
\t\ticmp type { destination-unreachable, time-exceeded, parameter-problem } limit rate 1000/second accept comment \"error messages IPv4 needs\"
\t\ticmpv6 type { destination-unreachable, packet-too-big, time-exceeded, parameter-problem } limit rate 1000/second accept comment \"error messages IPv6 needs (RFC 4890)\"
\t\ticmpv6 type { nd-router-solicit, nd-router-advert, nd-neighbor-solicit, nd-neighbor-advert } ip6 hoplimit 255 accept comment \"neighbour discovery, from the link itself only (RFC 4861)\"
\t\tip6 saddr fe80::/10 icmpv6 type { mld-listener-query, mld-listener-report, mld-listener-done, mld2-listener-report } accept comment \"multicast listener discovery on the link\"
\t\tudp dport 41641 accept comment \"Tailscale's own door\"
\t}
\tchain forward {
\t\ttype filter hook forward priority filter; policy drop;
\t\tct state invalid drop comment \"broken packets that belong to no conversation\"
\t\tct state { established, related } accept comment \"replies to conversations already allowed\"
\t\tiifname \"br-wick\" accept comment \"fail-closed: home devices keep the internet, nothing new comes in\"
\t}
}
";

pub const WAY: WayAbout = WayAbout {
    job: "gatekeeper",
    id: "nftables",
    title: "nftables: wick's own table",
    trade_off: "One table holds IPv4 and IPv6 alike and loads in one step, and every rule says why it is there; other programs' tables (NetworkManager, Docker, Tailscale) still apply beside it, and reading the live rules needs root.",
    reads: &[
        nft::READ_RULESET,
        nft::READ_BOOT_FILE,
        ip::READ_ADDRESSES,
        ip::READ_ROUTES_V4,
        ip::READ_ROUTES_V6,
        ss::READ_SOCKETS,
        nmcli::READ_LIST,
        nmcli::READ_WIREGUARD,
    ],
    changes: &[
        Change::low(Allow::File { path: TABLE.check_file }, "writes the new rules to a scratch copy that nothing loads"),
        Change::low(Allow::Program { program: "nft", args: &["-c", "-f", TABLE.check_file] }, "checks the scratch copy without loading it; changes nothing"),
        Change::high(Allow::File { path: TABLE.file }, "writes the gatekeeper's rules, which load again at boot"),
        Change::high(
            Allow::Program { program: "nft", args: &["-f", TABLE.file] },
            "replaces the gatekeeper's rules in one step: a wrong zone can shut someone out or let strangers in",
        ),
        Change::high(
            Allow::Program { program: "nft", args: &["destroy", "table", "inet", TABLE.name] },
            "removes the gatekeeper: the router's own doors are open to the uplink again",
        ),
        Change::high(Allow::File { path: FAIL_CLOSED_FILE }, "writes the fail-closed table, used at boot only when the kept rules will not load"),
        Change::high(
            Allow::Program { program: "nft", args: &["-f", FAIL_CLOSED_FILE] },
            "loads the fail-closed table at boot: only home and Tailscale reach the router until the owner fixes the gatekeeper",
        ),
    ],
    needs: &[Need { thing: Thing::Program("nft"), why: "loads and reads the firewall's tables", install: "apt install nftables" }],
    source: file!(),
};

pub struct Nftables;

/// What only this way knows: its file as it is now, and where its table
/// stands ([`nft::TableState`]).
pub type Facts = TableState;

impl Way<Gatekeeper> for Nftables {
    type Own = ();
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &(), seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let mut looks = nft::table_looks(&TABLE);
        looks.extend([ip::addresses(), ip::routes_v4(), ip::routes_v6(), ss::sockets(), nmcli::list()]);
        // Round two: each WireGuard profile's port, once the list names them.
        looks.extend(seen.wireguard.iter().map(|w| nmcli::show(nmcli::WIREGUARD_FIELDS, &w.profile)));
        looks
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, Facts) {
        let facts = nft::see_table(&TABLE, answers);
        let mut seen = Seen {
            source: "nft -j list ruleset, ip -j addr, ip -j route, ss, and the gatekeeper's own file".into(),
            ruleset: facts.ruleset.clone(),
            running: facts.running(),
            drift: facts.drift.clone(),
            at_boot: facts.at_boot,
            notes: facts.notes.clone(),
            ..Seen::default()
        };
        match answers.text(&ip::addresses()).map(ip::parse_interfaces) {
            Some(Ok(interfaces)) => seen.interfaces = interfaces,
            Some(Err(why)) => seen.notes.push(why),
            None => seen.notes.push("The router's connections could not be read (ip -j addr).".into()),
        }
        let mut routes = Vec::new();
        for (look, ipv6) in [(ip::routes_v4(), false), (ip::routes_v6(), true)] {
            if let Some(Ok(more)) = answers.text(&look).map(|t| ip::parse_routes(t, ipv6)) {
                routes.extend(more);
            }
        }
        seen.uplinks_now = ip::uplinks(&routes);
        match answers.get(&ss::sockets()) {
            Some(Answer::Text(text)) => {
                let sockets = ss::parse_sockets(text);
                seen.admin_doors = ss::admin_doors(&sockets);
                seen.sockets = Some(sockets);
            }
            Some(Answer::Failed(why)) => {
                seen.admin_doors = ss::admin_doors(&[]);
                seen.notes.push(format!("Who listens and who is talking could not be read (ss): {why}"));
            }
            _ => seen.admin_doors = ss::admin_doors(&[]),
        }
        seen.wireguard = wireguard_doors(answers);
        (seen, facts)
    }

    fn in_use(&self, seen: &Seen, _facts: &Facts) -> bool {
        seen.running
    }

    fn adopt(&self, seen: &Seen, _facts: &Facts) -> (Settings, ()) {
        (first_settings(seen, seen.running), ())
    }

    fn check(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, facts: &Facts) -> Vec<Problem> {
        nft::plan_problems(&TABLE, facts)
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, facts: &Facts) -> Plan {
        if !new.on {
            let notice = "Only the other programs' tables guard the router now: its own doors (SSH among them) answer the uplink again.";
            return nft::plan_unload(&TABLE, facts, "Remove the gatekeeper's table and its file", notice);
        }
        let text = nft::table_text(&TABLE, "Gatekeeper", &body(new, &seen.admin_doors, &seen.wireguard));
        let notice = "New knocks are judged by the new rules at once; conversations already going on keep going. If this shuts you out, do nothing: without Keep, the old rules come back by themselves after the keep window.";
        nft::plan_load(&TABLE, facts, &text, "Load the gatekeeper's rules (one step, IPv4 and IPv6 together)", notice)
    }
}

/// The WireGuard profiles in NetworkManager's list, with the port each
/// listens on when its fields could be read (round two).
fn wireguard_doors(answers: &Answers) -> Vec<WireGuardDoor> {
    let profiles = answers.text(&nmcli::list()).map(nmcli::parse_list).unwrap_or_default();
    profiles
        .into_iter()
        .filter(|p| p.kind == "wireguard" && crate::net::is_interface_name(&p.name))
        .map(|p| {
            let fields = answers.text(&nmcli::show(nmcli::WIREGUARD_FIELDS, &p.name)).map(nmcli::parse_fields).unwrap_or_default();
            let interface = fields.get("connection.interface-name").filter(|i| crate::net::is_interface_name(i)).cloned();
            let port = fields.get("wireguard.listen-port").and_then(|v| crate::net::parse_port(v).ok());
            WireGuardDoor { profile: p.name, interface: interface.or(p.device), port }
        })
        .collect()
}

/// The inside of `table inet wick_gatekeeper`: the input and forward
/// chains for these settings. `admin_doors` are dropped from the uplink
/// first, whatever else is open; `wireguard` are the WireGuard tunnels on
/// the machine, whose doors open on the uplink.
pub fn body(s: &Settings, admin_doors: &[u16], wireguard: &[WireGuardDoor]) -> String {
    format!("{}{}", input(s, admin_doors, wireguard).text(), forward(s).text())
}

/// The nftables words that match a zone's connections: its list (`{
/// "br-wick", "br-lab" }`), and for the tunnel zone also every WireGuard
/// interface (`"wg*"`, a wildcard, so its own rule).
fn zone_matches(s: &Settings, zone: Zone) -> Vec<String> {
    let names = zone.members(s);
    let mut words: Vec<String> = if names.is_empty() { Vec::new() } else { vec![nft_names(names)] };
    if zone == Zone::Tunnel {
        words.push(format!("\"{WIREGUARD_NAMES}\""));
    }
    words
}

fn input(s: &Settings, admin_doors: &[u16], wireguard: &[WireGuardDoor]) -> NewChain {
    let mut c = NewChain::new("input", "type filter hook input priority filter; policy drop");
    c.rule("iifname \"lo\" accept", "the router talking to itself");
    c.rule("ct state invalid drop", "broken packets that belong to no conversation");
    c.rule("ct state { established, related } accept", "replies to conversations already allowed");
    let zone = |names: &[IfName]| (!names.is_empty()).then(|| nft_names(names));
    if let Some(uplink) = zone(&s.uplink) {
        let doors = nft_list(admin_doors.iter().map(u16::to_string).collect());
        c.rule(&format!("iifname {uplink} tcp dport {doors} drop"), "admin doors never open to the uplink");
    }
    if let Some(home) = zone(&s.home) {
        c.rule(&format!("iifname {home} accept"), "home devices may reach the router");
    }
    for tunnel in zone_matches(s, Zone::Tunnel) {
        c.rule(&format!("iifname {tunnel} accept"), "tunnel devices may reach the router");
    }
    if let Some(uplink) = zone(&s.uplink) {
        uplink_input(&mut c, s, &uplink, wireguard);
    }
    if let Some(guest) = zone(&s.guest) {
        c.rule(&format!("iifname {guest} udp dport {{ 67, 547 }} accept"), "guests may ask for an address (DHCP, DHCPv6)");
        c.rule(&format!("iifname {guest} meta l4proto {{ tcp, udp }} th dport 53 accept"), "guests may look up names (DNS)");
        c.rule(
            &format!("iifname {guest} icmp type {{ echo-request, destination-unreachable, time-exceeded, parameter-problem }} accept"),
            "guests may ping the router and get IPv4 error messages",
        );
        c.rule(
            &format!(
                "iifname {guest} icmpv6 type {{ destination-unreachable, packet-too-big, time-exceeded, parameter-problem, echo-request, nd-router-solicit, nd-neighbor-solicit, nd-neighbor-advert, mld-listener-report, mld2-listener-report }} accept"
            ),
            "guests' IPv6 needs these messages to work at all",
        );
        c.rule(&format!("iifname {guest} meta l4proto tcp reject with tcp reset"), "guests reach nothing else on the router");
        c.rule(&format!("iifname {guest} reject with icmpx admin-prohibited"), "guests reach nothing else on the router");
    }
    if let Some(containers) = zone(&s.containers) {
        c.rule(&format!("iifname {containers} reject with icmpx admin-prohibited"), "containers reach nothing on the router");
    }
    c
}

/// What the uplink may still bring in: the router's own needs, then the
/// doors the owner opened, then "closed" or silence.
fn uplink_input(c: &mut NewChain, s: &Settings, uplink: &str, wireguard: &[WireGuardDoor]) {
    let rate = s.tuning.get(&ICMP_RATE);
    c.rule(
        &format!(
            "iifname {uplink} tcp flags & (fin | syn | rst | ack) == syn limit rate over {}/second burst {} packets drop",
            s.tuning.get(&SYN_RATE),
            s.tuning.get(&SYN_BURST)
        ),
        "slow down a flood of new connections",
    );
    c.rule(&format!("iifname {uplink} udp sport 67 udp dport 68 accept"), "DHCP replies that give the router its own address");
    c.rule(&format!("iifname {uplink} ip6 saddr fe80::/10 udp sport 547 udp dport 546 accept"), "DHCPv6 replies for the router itself");
    c.rule(
        &format!(
            "iifname {uplink} icmp type {{ destination-unreachable, time-exceeded, parameter-problem }} limit rate {rate}/second accept"
        ),
        "error messages IPv4 needs, such as fragmentation needed",
    );
    c.rule(
        &format!(
            "iifname {uplink} icmpv6 type {{ destination-unreachable, packet-too-big, time-exceeded, parameter-problem }} limit rate {rate}/second accept"
        ),
        "error messages IPv6 needs (RFC 4890)",
    );
    c.rule(
        &format!(
            "iifname {uplink} icmpv6 type {{ nd-router-solicit, nd-router-advert, nd-neighbor-solicit, nd-neighbor-advert }} ip6 hoplimit 255 accept"
        ),
        "neighbour discovery, from the link itself only (RFC 4861)",
    );
    c.rule(
        &format!(
            "iifname {uplink} ip6 saddr fe80::/10 icmpv6 type {{ mld-listener-query, mld-listener-report, mld-listener-done, mld2-listener-report }} accept"
        ),
        "multicast listener discovery on the link",
    );
    if s.answer_pings {
        c.rule(&format!("iifname {uplink} icmp type echo-request limit rate {rate}/second accept"), "answer pings (IPv4)");
        c.rule(&format!("iifname {uplink} icmpv6 type echo-request limit rate {rate}/second accept"), "answer pings (IPv6)");
    }
    let tunnel_port = s.tuning.get(&TUNNEL_PORT);
    if tunnel_port > 0 {
        c.rule(&format!("iifname {uplink} udp dport {tunnel_port} accept"), "the tunnel's own door (Tailscale)");
    }
    for door in wireguard {
        if let Some(port) = door.port {
            c.rule(&format!("iifname {uplink} udp dport {port} accept"), &format!("a WireGuard tunnel's door ({})", door.profile));
        }
    }
    for door in &s.open_doors {
        c.rule(&format!("iifname {uplink} {} accept", door.protocol.nft_dport(door.ports)), &format!("a door you opened: {}", door.line()));
    }
    match s.knocks {
        Knock::Reject => {
            c.rule(&format!("iifname {uplink} meta l4proto tcp reject with tcp reset"), "strangers: closed");
            c.rule(&format!("iifname {uplink} reject with icmpx port-unreachable"), "strangers: closed");
        }
        Knock::Drop => c.rule(&format!("iifname {uplink} drop"), "strangers: no answer"),
    }
}

fn forward(s: &Settings) -> NewChain {
    let mut c = NewChain::new("forward", "type filter hook forward priority filter; policy drop");
    c.rule("ct state invalid drop", "broken packets that belong to no conversation");
    c.rule("ct state { established, related } accept", "replies to conversations already allowed");
    c.rule("ct status dnat accept", "knocks that door forwarding sent to a home device");
    let mut pass = |from: Zone, to: Zone, why: &str| {
        for a in zone_matches(s, from) {
            for b in zone_matches(s, to) {
                c.rule(&format!("iifname {a} oifname {b} accept"), why);
            }
        }
    };
    pass(Zone::Home, Zone::Uplink, "home devices may use the internet");
    pass(Zone::Home, Zone::Tunnel, "home devices may use the tunnel");
    pass(Zone::Home, Zone::Home, "home networks may reach each other");
    if s.tunnel_to_home {
        pass(Zone::Tunnel, Zone::Home, "tunnel devices may reach home devices");
    }
    if s.tunnel_to_uplink {
        pass(Zone::Tunnel, Zone::Uplink, "tunnel devices may use the uplink (exit node)");
    }
    pass(Zone::Guest, Zone::Uplink, "guests may use the internet");
    pass(Zone::Containers, Zone::Uplink, "containers may use the internet");
    pass(Zone::Containers, Zone::Containers, "containers may reach each other");
    c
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
        proposal
            .plan()
            .steps
            .iter()
            .flat_map(|s| &s.commands)
            .find_map(|c| match c {
                Command::WriteFile { path, content, .. } if path == TABLE.file => Some(content.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    #[test]
    fn the_board_adopts_the_gatekeeper_off_with_its_zones() {
        let concept = adopted();
        let settings = concept.settings();
        assert!(settings.contains("\"on\": false"), "{settings}");
        assert!(settings.contains("\"wlx020000000a90\"") && settings.contains("\"tailscale0\""));
    }

    #[test]
    fn turning_it_on_checks_a_scratch_copy_then_loads_the_table_and_is_high_impact() {
        let proposal = propose(&adopted(), &[("on", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let steps = &proposal.plan().steps;
        let shown: Vec<String> = steps.iter().flat_map(|s| s.commands.iter().map(Command::short)).collect();
        assert_eq!(shown[1], "nft -c -f /etc/wick/nftables/wick_gatekeeper.check");
        assert_eq!(shown[3], "nft -f /etc/wick/nftables/wick_gatekeeper.nft");
        assert_eq!(steps[1].undo[0].shown(), "nft destroy table inet wick_gatekeeper", "no table before: undo removes it");
        assert_eq!(steps[0].impact(), Impact::Low, "the check changes nothing");
        assert_eq!(steps[1].impact(), Impact::High);
        assert_eq!(proposal.impact(), Impact::High);
        assert!(steps[1].notice.as_deref().is_some_and(|n| n.contains("keep window")));
    }

    #[test]
    fn the_table_closes_admin_doors_to_the_uplink_and_lets_the_essentials_in() {
        let text = file_of(&propose(&adopted(), &[("on", "on")]));
        for expected in [
            "table inet wick_gatekeeper\ndelete table inet wick_gatekeeper\ntable inet wick_gatekeeper {",
            "type filter hook input priority filter; policy drop;",
            "iifname \"wlx020000000a90\" tcp dport { 22, 8088 } drop comment \"admin doors never open to the uplink\"",
            "iifname \"br-wick\" accept comment",
            "iifname \"tailscale0\" accept comment",
            "iifname \"wlx020000000a90\" udp sport 67 udp dport 68 accept",
            "ip6 saddr fe80::/10 udp sport 547 udp dport 546 accept",
            "nd-neighbor-solicit, nd-neighbor-advert } ip6 hoplimit 255 accept",
            "packet-too-big",
            "udp dport 41641 accept comment \"the tunnel's own door (Tailscale)\"",
            "iifname \"wlx020000000a90\" reject with icmpx port-unreachable",
            "type filter hook forward priority filter; policy drop;",
            "ct status dnat accept",
            "iifname \"br-wick\" oifname \"wlx020000000a90\" accept",
            "iifname { \"docker0\", \"br-a64306831755\", \"br-aee2f3cc9290\" } oifname \"wlx020000000a90\" accept",
        ] {
            assert!(text.contains(expected), "missing: {expected}\n{text}");
        }
        let admin = text.find("tcp dport { 22, 8088 } drop").unwrap_or(usize::MAX);
        let doors = text.find("udp dport 41641 accept").unwrap_or(0);
        assert!(admin < doors, "admin doors are closed before any door opens");
        assert!(!text.contains("iifname \"wlx020000000a90\" oifname"), "nothing new passes from the uplink");
        assert!(nft::comments_in(&text).len() == text.matches(" comment \"").count(), "every rule says why");
    }

    /// Inbound IPv6 from the uplink is denied like IPv4 (RFC 6092): one
    /// `inet` table, policy drop in both chains, nothing new forwarded from
    /// the uplink, and the uplink's input ends in "closed" for both
    /// families; only replies, ICMPv6 errors and neighbour discovery, and
    /// DHCPv6 replies from link-local addresses come in.
    #[test]
    fn inbound_ipv6_from_the_uplink_is_denied_like_ipv4() {
        let text = file_of(&propose(&adopted(), &[("on", "on")]));
        assert!(text.contains("table inet wick_gatekeeper {"), "one table for both families");
        assert_eq!(text.matches("policy drop;").count(), 2, "input and forward both drop what no rule takes");
        let uplink_rules: Vec<&str> = text.lines().filter(|l| l.contains("iifname \"wlx020000000a90\"")).collect();
        assert!(uplink_rules.iter().all(|l| !l.contains(" oifname ")), "nothing new is forwarded from the uplink");
        let v6: Vec<&&str> = uplink_rules.iter().filter(|l| l.contains("icmpv6") || l.contains("ip6 ")).collect();
        assert!(v6.iter().all(|l| l.contains("icmpv6 type") || l.contains("udp sport 547 udp dport 546")), "{v6:?}");
        assert!(uplink_rules.last().is_some_and(|l| l.contains("reject with icmpx")), "icmpx: the same answer for IPv4 and IPv6");
    }

    /// The tunnel job's WireGuard profile, as NetworkManager lists it
    /// (synthetic: the board has no WireGuard profile yet).
    fn with_wireguard(way: &WayAbout, look: &Look) -> Answer {
        let list = format!("{}wick-wg0:6f1c9b2e-0000-4000-8000-000000000001:wireguard:wg0:yes:/etc/NetworkManager/system-connections/wick-wg0.nmconnection\n", crate::programs::fixture("nmcli-connections-files.txt"));
        match look {
            _ if look == &nmcli::list() => Answer::Text(list),
            _ if look == &nmcli::show(nmcli::WIREGUARD_FIELDS, "wick-wg0") => {
                Answer::Text("connection.id:wick-wg0\nconnection.interface-name:wg0\nwireguard.listen-port:51820\n".into())
            }
            _ => Simulated::new().look(way, look),
        }
    }

    #[test]
    fn a_wireguard_tunnel_is_in_the_tunnel_zone_and_its_door_opens_on_the_uplink() {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut with_wireguard);
        concept.look(&mut with_wireguard);
        let text = file_of(&propose(&concept, &[("on", "on")]));
        assert!(text.contains("iifname \"wg*\" accept comment \"tunnel devices may reach the router\""), "{text}");
        assert!(text.contains("iifname \"wlx020000000a90\" udp dport 51820 accept comment \"a WireGuard tunnel's door (wick-wg0)\""));
        assert!(text.contains("iifname \"wg*\" oifname \"br-wick\" accept"), "tunnel devices reach home, as tailscale0's do");
        let admin = text.find("tcp dport { 22, 8088 } drop").unwrap_or(usize::MAX);
        assert!(admin < text.find("udp dport 51820").unwrap_or(0), "admin doors are closed first");
        assert!(concept.page().labels().join("\n").contains("A WireGuard tunnel's door: udp 51820 (wick-wg0, wg0)"));
    }

    #[test]
    fn a_wireguard_interface_in_another_zone_is_a_problem() {
        let proposal = propose(&adopted(), &[("on", "on"), ("home", "br-wick wg0")]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("wg0 is a WireGuard tunnel")), "{:?}", proposal.problems());
    }

    #[test]
    fn a_door_opened_to_the_internet_is_one_more_rule_after_the_admin_doors() {
        let text = file_of(&propose(&adopted(), &[("on", "on"), ("open_doors", "tcp 443\nudp 51820")]));
        assert!(text.contains("iifname \"wlx020000000a90\" tcp dport 443 accept comment \"a door you opened: tcp 443\""));
        assert!(text.contains("udp dport 51820 accept"));
    }

    #[test]
    fn silence_instead_of_closed_is_one_drop() {
        let text = file_of(&propose(&adopted(), &[("on", "on"), ("knocks", "drop")]));
        assert!(text.contains("iifname \"wlx020000000a90\" drop comment \"strangers: no answer\""));
        assert!(!text.contains("port-unreachable"));
    }

    #[test]
    fn a_plan_that_would_shut_out_the_ssh_session_is_refused() {
        let proposal = propose(&adopted(), &[("on", "on"), ("tunnel", "")]);
        assert!(!proposal.is_ready());
        assert!(proposal.problems().iter().any(|p| p.says.contains("100.71.1.33 on door 22")));
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        assert!(propose(&adopted(), &[("on", "off")]).plan().is_empty(), "off and not loaded: nothing to do");
    }

    /// A board where the gatekeeper's table is loaded from its file
    /// (synthetic: the running table is described by hand from the file).
    fn running_board(file: &str) -> impl FnMut(&WayAbout, &Look) -> Answer + '_ {
        move |way, look| {
            if look == &Look::file(TABLE.file) {
                return Answer::Text(file.to_string());
            }
            if look == &nft::ruleset() {
                let rules: Vec<String> = nft::comments_in(file)
                    .iter()
                    .map(|c| format!(r#"{{"rule": {{"family": "inet", "table": "wick_gatekeeper", "chain": "input", "expr": [{{"accept": null}}], "comment": "{c}"}}}}"#))
                    .collect();
                let board = include_str!("../../../fixtures/board/nft-ruleset.json").trim_end().trim_end_matches("]}");
                let mut text = format!("{board},\n{{\"table\": {{\"family\": \"inet\", \"name\": \"wick_gatekeeper\"}}}}");
                for rule in rules {
                    text.push_str(",\n");
                    text.push_str(&rule);
                }
                return Answer::Text(text + "\n]}\n");
            }
            Simulated::new().look(way, look)
        }
    }

    #[test]
    fn a_loaded_gatekeeper_is_adopted_on_and_planning_the_same_again_runs_nothing() {
        let file = file_of(&propose(&adopted(), &[("on", "on")]));
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut running_board(&file));
        concept.look(&mut running_board(&file));
        assert!(concept.settings().contains("\"on\": true"));
        assert!(propose(&concept, &[("on", "on")]).plan().is_empty(), "the same rules again: nothing to run");
        let off = propose(&concept, &[("on", "off")]);
        let step = &off.plan().steps[0];
        assert_eq!(step.commands[0].shown(), "nft destroy table inet wick_gatekeeper");
        assert_eq!(step.undo[0].shown(), "nft -f /etc/wick/nftables/wick_gatekeeper.nft", "undo loads the old file again");
        let pings_off = propose(&concept, &[("answer_pings", "off")]);
        assert_eq!(pings_off.plan().steps[1].undo[0].shown(), "nft -f /etc/wick/nftables/wick_gatekeeper.nft");
    }

    #[test]
    fn without_root_the_rules_cannot_be_read_and_nothing_is_planned() {
        let board = Simulated::new();
        let no_root = |way: &WayAbout, look: &Look| {
            if look == &nft::ruleset() {
                Answer::Failed("`nft -j list ruleset` failed (exit 1): Operation not permitted".into())
            } else {
                board.look(way, look)
            }
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { no_root });
        concept.look(&mut { no_root });
        let proposal = propose(&concept, &[("on", "on")]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("needs root")));
        assert!(concept.page().labels().join("\n").contains("Operation not permitted"));
    }

    #[test]
    fn the_applied_plan_writes_and_loads_through_the_simulated_board() {
        let board = Simulated::new();
        let proposal = propose(&adopted(), &[("on", "on")]);
        for command in proposal.plan().steps.iter().flat_map(|s| &s.commands) {
            assert!(board.run(&WAY, command).is_ok(), "{}", command.short());
        }
        assert!(board.file(TABLE.file).is_some_and(|f| f.contains("policy drop")));
    }
}
