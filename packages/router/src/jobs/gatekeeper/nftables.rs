//! The nftables way of keeping the gate: wick's own table,
//! `table inet wick_gatekeeper`.
//!
//! What it reads: the whole running ruleset (`nft -j list ruleset`, which
//! needs root), every interface and address (`ip -j addr`), the roads to the
//! internet (`ip -j -4|-6 route show table all`, every table), who listens
//! and who is talking (`ss -H -t -u -a -n -p`), its own file, the boot file,
//! the kernel's safety switches (`sysctl -n ...`) and their drop-in.
//!
//! What it writes: one file, `/etc/wick/nftables/wick_gatekeeper.nft`,
//! holding three base chains, built from the zones in the settings and the
//! machine's facts (the uplinks the roads leave by now, each network's own
//! addresses):
//!
//! - `input` (knocks on the router itself), policy drop: loopback; broken
//!   packets dropped; replies accepted; the admin doors dropped from every
//!   connection but loopback, home and the tunnels chosen for them, before
//!   anything else; from the uplink, new knocks from addresses that cannot
//!   come from the internet dropped; home and tunnel accepted; from the
//!   uplink only a SYN-flood limit, DHCP and DHCPv6 replies, the error
//!   messages IPv4 and IPv6 need, neighbour discovery, the tunnel's door,
//!   pings if wanted and doors the owner opened, the rest rejected or
//!   dropped; from guests only DHCP, DNS and the essential ICMP; containers
//!   nothing.
//! - `forward` (traffic passing through), policy drop: broken packets and
//!   unique local IPv6 across the uplink dropped; replies accepted; home
//!   devices may send out only from their own networks' addresses; new
//!   knocks from impossible addresses dropped; `ct status dnat` accepted, so
//!   doors that door forwarding opens pass (A22); IPv6 pings to home devices
//!   if wanted (RFC 4890); then home, tunnel, guest and containers to where
//!   their zone may go. Nothing else new from the uplink.
//! - `prerouting` (every packet as it arrives), policy accept: a packet from
//!   a home or guest connection whose source address that connection does
//!   not route back to is dropped (`fib saddr . iif oif missing`).
//!
//! Every rule says why it is there (its comment). A connection in no zone
//! matches nothing and meets the policy: dropped (`docs/standard.md` B-10).
//!
//! What Apply does: write a scratch copy, check it with `nft -c -f`, write
//! the live file and load it with `nft -f` (one transaction that replaces
//! only this table: [`crate::programs::nft::load`]); then, when they differ,
//! set the kernel's safety switches and keep them for every boot
//! ([`super::hardening`]). Turning it off removes the table and its file
//! (the switches stay: they only stop tricks). Undo loads the old file
//! again, or removes the table if there was none, and sets each switch back.
//! Every step is high impact.

use wick_core::{Allow, Answer, Answers, Change, Look, Need, Plan, Problem, Thing, Way, WayAbout};

use super::{
    first_settings, hardening, uplink_connections, Gatekeeper, Knock, Seen, Settings, WireGuardDoor, Zone, ICMP_RATE, SYN_BURST, SYN_RATE,
    TUNNEL_PORT,
};
use crate::firewall::{self, nft_list, nft_names, NEVER_FROM_THE_INTERNET_V6, NOT_INTERNET_V4, UNIQUE_LOCAL_V6};
use crate::net::{Cidr, IfName};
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
        hardening::READ,
        hardening::READ_ONE_RP_FILTER,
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
        Change::high(Allow::File { path: hardening::DROP_IN }, "keeps the kernel's network safety switches for every boot"),
        Change::high(SYSCTL[0], SYSCTL_DOES),
        Change::high(SYSCTL[1], SYSCTL_DOES),
        Change::high(SYSCTL[2], SYSCTL_DOES),
        Change::high(SYSCTL[3], SYSCTL_DOES),
        Change::high(SYSCTL[4], SYSCTL_DOES),
        Change::high(SYSCTL[5], SYSCTL_DOES),
        Change::high(SYSCTL[6], SYSCTL_DOES),
        Change::high(SYSCTL[7], SYSCTL_DOES),
        Change::high(SYSCTL[8], SYSCTL_DOES),
        Change::high(SYSCTL[9], SYSCTL_DOES),
        Change::high(
            SYSCTL[10],
            "sets the reverse-path check: a wrong value drops replies that come back by another uplink",
        ),
        Change::high(SYSCTL[11], "sets the reverse-path check for connections made later"),
    ],
    needs: &[Need { thing: Thing::Program("nft"), why: "loads and reads the firewall's tables", install: "apt install nftables" }],
    source: file!(),
};

/// `sysctl -w <key>=<value>` for each of [`hardening::SETTINGS`], in its
/// order (a test checks the two lists agree).
const SYSCTL: [Allow; 12] = [
    Allow::Program { program: "sysctl", args: &["-w", "net.ipv4.conf.all.accept_redirects=*"] },
    Allow::Program { program: "sysctl", args: &["-w", "net.ipv4.conf.default.accept_redirects=*"] },
    Allow::Program { program: "sysctl", args: &["-w", "net.ipv6.conf.all.accept_redirects=*"] },
    Allow::Program { program: "sysctl", args: &["-w", "net.ipv6.conf.default.accept_redirects=*"] },
    Allow::Program { program: "sysctl", args: &["-w", "net.ipv4.conf.all.send_redirects=*"] },
    Allow::Program { program: "sysctl", args: &["-w", "net.ipv4.conf.default.send_redirects=*"] },
    Allow::Program { program: "sysctl", args: &["-w", "net.ipv4.conf.all.accept_source_route=*"] },
    Allow::Program { program: "sysctl", args: &["-w", "net.ipv4.conf.default.accept_source_route=*"] },
    Allow::Program { program: "sysctl", args: &["-w", "net.ipv4.conf.all.log_martians=*"] },
    Allow::Program { program: "sysctl", args: &["-w", "net.ipv4.tcp_syncookies=*"] },
    Allow::Program { program: "sysctl", args: &["-w", "net.ipv4.conf.all.rp_filter=*"] },
    Allow::Program { program: "sysctl", args: &["-w", "net.ipv4.conf.default.rp_filter=*"] },
];

/// What setting one of the kernel's safety switches does to people.
const SYSCTL_DOES: &str =
    "sets one of the kernel's network safety switches (redirects, source routing, SYN cookies, martians); nobody is cut off";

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
        looks.extend([hardening::read(), Look::file(hardening::DROP_IN)]);
        // Round two: each WireGuard profile's port, once the list names them,
        // and each road out's own reverse-path value.
        looks.extend(seen.wireguard.iter().map(|w| nmcli::show(nmcli::WIREGUARD_FIELDS, &w.profile)));
        looks.extend(seen.uplinks_now.iter().map(|u| hardening::read_rp_filter(u)));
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
        seen.uplinks_now = firewall::roads_out(&routes);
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
        seen.hardening = answers.text(&hardening::read()).and_then(hardening::parse);
        seen.uplink_rp_filter = seen
            .uplinks_now
            .iter()
            .filter_map(|u| Some((u.clone(), answers.text(&hardening::read_rp_filter(u))?.trim().parse().ok()?)))
            .collect();
        seen.hardening_file = answers.text(&Look::file(hardening::DROP_IN)).map(String::from);
        seen.boot_file = answers.text(&Look::file(nft::BOOT_FILE)).map(String::from);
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
        let text = nft::table_text(&TABLE, "Gatekeeper", &body(new, seen));
        let notice = "New knocks are judged by the new rules at once; conversations already going on keep going. If this shuts you out, do nothing: without Keep, the old rules come back by themselves after the keep window.";
        let mut steps =
            nft::plan_load(&TABLE, facts, &text, "Load the gatekeeper's rules (one step, IPv4 and IPv6 together)", notice).steps;
        let switches = seen.hardening.as_ref().and_then(|now| hardening::step(now, seen.hardening_file.as_deref()));
        steps.extend(switches);
        Plan::new(steps)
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

/// What the machine shows that the table is built from, besides the
/// settings: read fresh at every plan, never stored (architecture A23).
struct Machine<'a> {
    /// The uplink connections: the owner's list and every road out now.
    uplinks: Vec<IfName>,
    /// The networks on the uplinks (`192.168.8.0/22`): a stranger there is
    /// a neighbour, so its private source address is allowed.
    uplink_networks: Vec<Cidr>,
    /// The home connections' own networks, IPv4 and IPv6 (link-local left
    /// out): the only sources home devices may send to the internet from.
    home_v4: Vec<Cidr>,
    home_v6: Vec<Cidr>,
    admin_doors: &'a [u16],
    wireguard: &'a [WireGuardDoor],
}

impl<'a> Machine<'a> {
    fn of(s: &Settings, seen: &'a Seen) -> Machine<'a> {
        let uplinks = uplink_connections(s, seen);
        let names = |list: &[IfName]| list.iter().map(IfName::as_str).map(String::from).collect::<Vec<_>>();
        let uplink_names = names(&uplinks);
        let home_names = names(&s.home);
        let on = |list: &[String], family: &str| {
            let names: Vec<&str> = list.iter().map(String::as_str).collect();
            firewall::networks_on(&seen.interfaces, &names, family)
        };
        Machine {
            uplink_networks: on(&uplink_names, "inet"),
            home_v4: on(&home_names, "inet"),
            home_v6: on(&home_names, "inet6"),
            uplinks,
            admin_doors: &seen.admin_doors,
            wireguard: &seen.wireguard,
        }
    }
}

/// The inside of `table inet wick_gatekeeper`: the input, forward and
/// prerouting chains for these settings and what the machine shows now.
pub fn body(s: &Settings, seen: &Seen) -> String {
    let facts = Machine::of(s, seen);
    let mut text = format!("{}{}", input(s, &facts).text(), forward(s, &facts).text());
    if let Some(chain) = prerouting(s) {
        text.push_str(&chain.text());
    }
    text
}

/// The nftables words that match a zone's connections (`{ "br-wick",
/// "br-lab" }`), or `None` for a zone with none. The uplink zone is the
/// owner's list and the roads out now.
fn zone_match(s: &Settings, facts: &Machine, zone: Zone) -> Option<String> {
    let names = if zone == Zone::Uplink { facts.uplinks.as_slice() } else { zone.members(s) };
    (!names.is_empty()).then(|| nft_names(names))
}

/// Networks as an nftables value: `10.77.0.0/24` or `{ a, b }`.
fn nft_networks(networks: &[Cidr]) -> String {
    nft_list(networks.iter().map(Cidr::to_string).collect())
}

fn input(s: &Settings, facts: &Machine) -> NewChain {
    let mut c = NewChain::new("input", "type filter hook input priority filter; policy drop");
    c.rule("iifname \"lo\" accept", "the router talking to itself");
    c.rule("ct state invalid drop", "broken packets that belong to no conversation");
    c.rule("ct state { established, related } accept", "replies to conversations already allowed");
    let doors = nft_list(facts.admin_doors.iter().map(u16::to_string).collect());
    let mut allowed: Vec<IfName> = vec![IfName::parse("lo").unwrap_or_default()];
    allowed.extend(s.home.iter().cloned());
    allowed.extend(s.admin_tunnels.iter().filter(|t| s.tunnel.contains(t)).cloned());
    c.rule(
        &format!("tcp dport {doors} iifname != {} drop", nft_names(&allowed)),
        "admin doors answer only loopback, home and the tunnels you chose, whatever address is knocked on",
    );
    let uplink = zone_match(s, facts, Zone::Uplink);
    if let Some(uplink) = &uplink {
        not_from_the_internet(&mut c, facts, uplink);
    }
    if let Some(home) = zone_match(s, facts, Zone::Home) {
        c.rule(&format!("iifname {home} accept"), "home devices may reach the router");
    }
    if let Some(tunnel) = zone_match(s, facts, Zone::Tunnel) {
        c.rule(&format!("iifname {tunnel} accept"), "tunnel devices may reach the router's services");
    }
    if let Some(uplink) = &uplink {
        uplink_input(&mut c, s, uplink, facts.wireguard);
    }
    if let Some(guest) = zone_match(s, facts, Zone::Guest) {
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
    if let Some(containers) = zone_match(s, facts, Zone::Containers) {
        c.rule(&format!("iifname {containers} reject with icmpx admin-prohibited"), "containers reach nothing on the router");
    }
    c
}

/// New knocks from the uplink whose source cannot be on the internet
/// (RFC 6890; RFC 6092 REC-3 and REC-6; docs/standard.md B-09) are dropped,
/// in input and forward alike. Replies came before (an answer from a
/// hotel's private name server is a reply), the uplink's own network is
/// left alone (a neighbour there has a private address, RFC 4787 REQ-7),
/// and ICMP is left alone (a router on the way with a private address may
/// say "too big", which path MTU discovery needs; unasked, it meets the
/// policy anyway).
fn not_from_the_internet(c: &mut NewChain, facts: &Machine, uplink: &str) {
    let bogons: Vec<String> = NOT_INTERNET_V4.iter().map(|(range, _)| range.to_string()).collect();
    let neighbours =
        if facts.uplink_networks.is_empty() { String::new() } else { format!(" ip saddr != {}", nft_networks(&facts.uplink_networks)) };
    c.rule(
        &format!("iifname {uplink} ip saddr {}{neighbours} meta l4proto != icmp drop", nft_list(bogons)),
        "addresses that cannot come from the internet (RFC 6890), unless from the uplink's own network",
    );
    let mut never: Vec<String> = NEVER_FROM_THE_INTERNET_V6.iter().map(|(range, _)| range.to_string()).collect();
    let listed: Vec<Cidr> = never.iter().filter_map(|r| Cidr::parse(r)).collect();
    for home in &facts.home_v6 {
        if !listed.iter().any(|range| range.contains(home.address)) {
            never.push(home.to_string());
        }
    }
    c.rule(
        &format!("iifname {uplink} ip6 saddr {} drop", nft_list(never)),
        "IPv6 addresses that cannot come from the internet, the home's own among them (RFC 6092 REC-3, REC-6)",
    );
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
        let zoned = door.interface.as_deref().is_some_and(|i| super::zone_of(s, i) == Some(Zone::Tunnel));
        if let (Some(port), true) = (door.port, zoned) {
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

fn forward(s: &Settings, facts: &Machine) -> NewChain {
    let mut c = NewChain::new("forward", "type filter hook forward priority filter; policy drop");
    c.rule("ct state invalid drop", "broken packets that belong to no conversation");
    let uplink = zone_match(s, facts, Zone::Uplink);
    if let Some(uplink) = &uplink {
        c.rule(
            &format!("oifname {uplink} ip6 saddr {UNIQUE_LOCAL_V6} drop"),
            "private IPv6 addresses never leave for the internet (RFC 6092 REC-7)",
        );
        c.rule(&format!("oifname {uplink} ip6 daddr {UNIQUE_LOCAL_V6} drop"), "nor is anything sent to them through the uplink");
        c.rule(&format!("iifname {uplink} ip6 saddr {UNIQUE_LOCAL_V6} drop"), "private IPv6 addresses never come in from the internet");
        c.rule(&format!("iifname {uplink} ip6 daddr {UNIQUE_LOCAL_V6} drop"), "nor does anything come in for them");
    }
    c.rule("ct state { established, related } accept", "replies to conversations already allowed");
    if let (Some(uplink), Some(home)) = (&uplink, zone_match(s, facts, Zone::Home)) {
        if !facts.home_v4.is_empty() {
            c.rule(
                &format!("iifname {home} oifname {uplink} ip saddr != {} drop", nft_networks(&facts.home_v4)),
                "home devices may send to the internet only from a home address (BCP 38, RFC 6092 REC-5)",
            );
        }
        if facts.home_v6.iter().any(|n| !Cidr::parse(UNIQUE_LOCAL_V6).is_some_and(|ula| ula.contains(n.address))) {
            let public: Vec<Cidr> = facts
                .home_v6
                .iter()
                .filter(|n| !Cidr::parse(UNIQUE_LOCAL_V6).is_some_and(|ula| ula.contains(n.address)))
                .cloned()
                .collect();
            c.rule(
                &format!("iifname {home} oifname {uplink} ip6 saddr != {} drop", nft_networks(&public)),
                "home devices may send IPv6 to the internet only from the home's own prefix (RFC 6092 REC-5)",
            );
        } else {
            c.rule(
                &format!("iifname {home} oifname {uplink} meta nfproto ipv6 drop"),
                "the home has no IPv6 prefix of its own from the uplink, so no IPv6 from home may leave (RFC 6092 REC-5)",
            );
        }
        not_from_the_internet(&mut c, facts, uplink);
    }
    c.rule("ct status dnat accept", "knocks that door forwarding sent to a home device");
    if let (Some(uplink), Some(home), true) = (&uplink, zone_match(s, facts, Zone::Home), s.answer_pings) {
        c.rule(
            &format!("iifname {uplink} oifname {home} icmpv6 type echo-request limit rate {}/second accept", s.tuning.get(&ICMP_RATE)),
            "pings to home devices' IPv6 addresses pass, rate-limited (RFC 4890 4.3.1)",
        );
    }
    let mut pass = |from: Zone, to: Zone, why: &str| {
        if let (Some(a), Some(b)) = (zone_match(s, facts, from), zone_match(s, facts, to)) {
            c.rule(&format!("iifname {a} oifname {b} accept"), why);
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

/// Every packet from a home or guest connection must come from an address
/// that connection routes back to (BCP 38, RFC 2827, strict reverse path,
/// IPv4 and IPv6 alike: the kernel's rp_filter covers IPv4 only). Devices
/// still choosing an address (DHCP from 0.0.0.0, the duplicate check from
/// `::`) are let past this check. `None` when there is no such connection.
fn prerouting(s: &Settings) -> Option<NewChain> {
    let inside: Vec<IfName> = s.home.iter().chain(&s.guest).cloned().collect();
    if inside.is_empty() {
        return None;
    }
    let inside = nft_names(&inside);
    let mut c = NewChain::new("prerouting", "type filter hook prerouting priority filter; policy accept");
    c.rule(&format!("iifname {inside} ip saddr 0.0.0.0 accept"), "devices still asking for an address (DHCP)");
    c.rule(&format!("iifname {inside} ip6 saddr :: accept"), "devices still checking their new IPv6 address (RFC 4862)");
    c.rule(
        &format!("iifname {inside} fib saddr . iif oif missing drop"),
        "a device sending from an address its own network does not route back (BCP 38)",
    );
    Some(c)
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
            "tcp dport { 22, 8088 } iifname != { \"lo\", \"br-wick\", \"tailscale0\" } drop comment \"admin doors answer only loopback, home and the tunnels you chose, whatever address is knocked on\"",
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
        let admin = text.find("tcp dport { 22, 8088 } iifname !=").unwrap_or(usize::MAX);
        let home = text.find("iifname \"br-wick\" accept").unwrap_or(0);
        let doors = text.find("udp dport 41641 accept").unwrap_or(0);
        assert!(admin < home && admin < doors, "admin doors are closed before anything opens");
        let new_from_uplink: Vec<&str> =
            text.lines().filter(|l| l.contains("iifname \"wlx020000000a90\" oifname") && l.contains(" accept ")).collect();
        assert!(
            new_from_uplink.iter().all(|l| l.contains("icmpv6 type echo-request limit rate")),
            "only IPv6 pings pass: {new_from_uplink:?}"
        );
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
        let input = text.split("chain forward").next().unwrap_or_default();
        let uplink_rules: Vec<&str> = input.lines().filter(|l| l.contains("iifname \"wlx020000000a90\"")).collect();
        let v6_accepts: Vec<&&str> =
            uplink_rules.iter().filter(|l| (l.contains("icmpv6") || l.contains("ip6 ")) && l.contains(" accept ")).collect();
        assert!(v6_accepts.iter().all(|l| l.contains("icmpv6 type") || l.contains("udp sport 547 udp dport 546")), "{v6_accepts:?}");
        assert!(uplink_rules.last().is_some_and(|l| l.contains("reject with icmpx")), "icmpx: the same answer for IPv4 and IPv6");
        let forward = text.split("chain forward").nth(1).unwrap_or_default();
        let new_in: Vec<&str> =
            forward.lines().filter(|l| l.contains("iifname \"wlx020000000a90\" oifname") && l.contains(" accept ")).collect();
        assert!(new_in.iter().all(|l| l.contains("icmpv6 type echo-request")), "nothing new but IPv6 pings is forwarded: {new_in:?}");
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

    fn with_wireguard_concept() -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut with_wireguard);
        concept.look(&mut with_wireguard);
        concept
    }

    #[test]
    fn a_wireguard_tunnel_listed_in_the_tunnel_zone_reaches_the_router_and_its_door_opens() {
        let concept = with_wireguard_concept();
        let text = file_of(&propose(&concept, &[("on", "on"), ("tunnel", "tailscale0 wg0")]));
        assert!(
            text.contains("iifname { \"tailscale0\", \"wg0\" } accept comment \"tunnel devices may reach the router's services\""),
            "{text}"
        );
        assert!(text.contains("iifname \"wlx020000000a90\" udp dport 51820 accept comment \"a WireGuard tunnel's door (wick-wg0)\""));
        assert!(!text.contains("\"wg*\""), "WireGuard is zoned by name, never by a wildcard (J-03)");
        let admin = text.find("tcp dport { 22, 8088 } iifname !=").unwrap_or(usize::MAX);
        assert!(admin < text.find("udp dport 51820").unwrap_or(0), "admin doors are closed first");
        assert!(concept.page().labels().join("\n").contains("listens on udp 51820, but wg0 is not in the tunnel zone"));
    }

    #[test]
    fn a_wireguard_peer_gets_neither_the_admin_doors_nor_the_home_by_default() {
        let concept = with_wireguard_concept();
        let text = file_of(&propose(&concept, &[("on", "on"), ("tunnel", "tailscale0 wg0")]));
        assert!(
            text.contains("tcp dport { 22, 8088 } iifname != { \"lo\", \"br-wick\", \"tailscale0\" } drop"),
            "wg0 is not let in to the admin doors"
        );
        assert!(
            !text.contains("oifname \"br-wick\" accept comment \"tunnel devices may reach home devices\""),
            "tunnel to home is off at first"
        );
        let granted = file_of(&propose(
            &concept,
            &[("on", "on"), ("tunnel", "tailscale0 wg0"), ("admin_tunnels", "tailscale0 wg0"), ("tunnel_to_home", "on")],
        ));
        assert!(granted.contains("iifname != { \"lo\", \"br-wick\", \"tailscale0\", \"wg0\" } drop"));
        assert!(granted
            .contains("iifname { \"tailscale0\", \"wg0\" } oifname \"br-wick\" accept comment \"tunnel devices may reach home devices\""));
    }

    #[test]
    fn a_wireguard_tunnel_in_no_zone_is_turned_away_and_its_door_stays_shut() {
        let text = file_of(&propose(&with_wireguard_concept(), &[("on", "on")]));
        assert!(!text.contains("wg0") && !text.contains("51820"), "{text}");
    }

    /// The board with a second uplink waiting as a spare (synthetic: `end0`
    /// with a cable and a default route of a higher cost).
    fn with_spare_uplink(way: &WayAbout, look: &Look) -> Answer {
        if look == &ip::routes_v4() {
            let routes = crate::programs::fixture("ip4-route-all.json");
            let spare = r#"{"dst":"default","gateway":"198.51.100.1","dev":"end0","protocol":"dhcp","metric":200,"flags":[]},"#;
            return Answer::Text(routes.replacen('[', &format!("[{spare}"), 1));
        }
        Simulated::new().look(way, look)
    }

    #[test]
    fn a_spare_uplink_with_a_road_out_is_in_the_uplink_zone_so_failover_is_not_dropped() {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut with_spare_uplink);
        concept.look(&mut with_spare_uplink);
        let text = file_of(&propose(&concept, &[("on", "on"), ("uplink", "wlx020000000a90")]));
        assert!(
            text.contains(
                "iifname \"br-wick\" oifname { \"wlx020000000a90\", \"end0\" } accept comment \"home devices may use the internet\""
            ),
            "{text}"
        );
        assert!(
            text.contains("iifname { \"wlx020000000a90\", \"end0\" } reject with icmpx port-unreachable"),
            "strangers are turned away on both"
        );
    }

    #[test]
    fn the_uplink_turns_away_impossible_sources_but_not_its_own_neighbours() {
        let text = file_of(&propose(&adopted(), &[("on", "on")]));
        assert!(text.contains(
            "iifname \"wlx020000000a90\" ip saddr { 0.0.0.0/8, 10.0.0.0/8, 100.64.0.0/10, 127.0.0.0/8, 169.254.0.0/16, 172.16.0.0/12, 192.168.0.0/16, 224.0.0.0/4, 240.0.0.0/4 } ip saddr != 192.168.8.0/22 meta l4proto != icmp drop"
        ), "{text}");
        assert!(text.contains("iifname \"wlx020000000a90\" ip6 saddr { ::1/128, ::ffff:0:0/96, fc00::/7, ff00::/8 } drop"));
        let replies = text.find("ct state { established, related } accept").unwrap_or(usize::MAX);
        assert!(replies < text.find("ip saddr { 0.0.0.0/8").unwrap_or(0), "a reply from a private name server is still a reply");
    }

    #[test]
    fn home_devices_send_out_only_from_home_addresses_and_unique_local_ipv6_never_crosses() {
        let text = file_of(&propose(&adopted(), &[("on", "on")]));
        let forward = text.split("chain forward").nth(1).unwrap_or_default();
        for expected in [
            "iifname \"br-wick\" oifname \"wlx020000000a90\" ip saddr != 10.77.0.0/24 drop",
            "iifname \"br-wick\" oifname \"wlx020000000a90\" meta nfproto ipv6 drop",
            "oifname \"wlx020000000a90\" ip6 saddr fc00::/7 drop",
            "oifname \"wlx020000000a90\" ip6 daddr fc00::/7 drop",
            "iifname \"wlx020000000a90\" ip6 saddr fc00::/7 drop",
        ] {
            assert!(forward.contains(expected), "missing: {expected}\n{forward}");
        }
        let accept_home = forward.find("iifname \"br-wick\" oifname \"wlx020000000a90\" accept").unwrap_or(0);
        assert!(forward.find("ip saddr != 10.77.0.0/24 drop").unwrap_or(usize::MAX) < accept_home, "the check comes first");
    }

    #[test]
    fn home_sources_are_checked_against_their_own_network_as_they_arrive() {
        let text = file_of(&propose(&adopted(), &[("on", "on")]));
        let prerouting = text.split("chain prerouting").nth(1).unwrap_or_default();
        assert!(prerouting.contains("type filter hook prerouting priority filter; policy accept;"));
        assert!(prerouting.contains("iifname \"br-wick\" ip saddr 0.0.0.0 accept"), "DHCP from devices without an address yet");
        assert!(prerouting.contains("iifname \"br-wick\" ip6 saddr :: accept"));
        assert!(prerouting.contains("iifname \"br-wick\" fib saddr . iif oif missing drop"));
    }

    #[test]
    fn ipv6_pings_to_home_devices_pass_rate_limited_only_while_pings_are_answered() {
        let ping = "iifname \"wlx020000000a90\" oifname \"br-wick\" icmpv6 type echo-request limit rate 1000/second accept";
        assert!(file_of(&propose(&adopted(), &[("on", "on")])).contains(ping));
        assert!(!file_of(&propose(&adopted(), &[("on", "on"), ("answer_pings", "off")])).contains(ping));
    }

    /// The board's kernel switches as `sysctl -n` would print them
    /// (synthetic: Ubuntu's defaults, which accept redirects).
    fn with_switches(way: &WayAbout, look: &Look) -> Answer {
        if look == &hardening::read() {
            return Answer::Text("1\n1\n1\n1\n1\n1\n0\n1\n0\n1\n2\n2\n".into());
        }
        Simulated::new().look(way, look)
    }

    #[test]
    fn the_kernels_safety_switches_that_differ_are_set_and_kept_for_every_boot() {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut with_switches);
        concept.look(&mut with_switches);
        let proposal = propose(&concept, &[("on", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = proposal.plan().steps.last().cloned().unwrap_or_else(|| wick_core::Step::new("none"));
        let shown: Vec<String> = step.commands.iter().map(Command::short).collect();
        assert!(shown[0].starts_with(&format!("write {}", hardening::DROP_IN)), "{shown:?}");
        assert!(shown.contains(&"sysctl -w net.ipv4.conf.all.accept_redirects=0".to_string()), "{shown:?}");
        assert!(shown.contains(&"sysctl -w net.ipv4.conf.default.accept_source_route=0".to_string()));
        assert!(!shown.iter().any(|c| c.contains("rp_filter")), "already loose: left alone");
        let undo: Vec<String> = step.undo.iter().map(Command::short).collect();
        assert!(undo.contains(&"sysctl -w net.ipv4.conf.all.accept_redirects=1".to_string()), "{undo:?}");
        assert_eq!(step.impact(), Impact::High);
        for command in proposal.plan().steps.iter().flat_map(|s| s.commands.iter().chain(&s.undo)) {
            assert!(board.run(&WAY, command).is_ok(), "declared: {}", command.short());
        }
    }

    #[test]
    fn without_readable_switches_the_table_still_loads_and_no_switch_is_changed() {
        let proposal = propose(&adopted(), &[("on", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert!(!proposal.plan().steps.iter().any(|s| s.commands.iter().any(|c| c.short().starts_with("sysctl"))));
        assert!(proposal.plan().steps.iter().any(|s| s.commands.iter().any(|c| c.short() == format!("nft -f {}", TABLE.file))));
    }

    #[test]
    fn every_sysctl_allowance_names_one_of_the_switches_in_order() {
        for (allow, setting) in SYSCTL.iter().zip(hardening::SETTINGS) {
            let Allow::Program { args, .. } = allow else { panic!("a program") };
            assert_eq!(args[1], format!("{}=*", setting.key));
        }
        assert_eq!(SYSCTL.len(), hardening::SETTINGS.len());
    }

    #[test]
    fn the_fail_closed_table_keeps_home_and_tailscale_in_and_everyone_else_out() {
        assert!(FAIL_CLOSED.contains("table inet wick_gatekeeper\ndelete table inet wick_gatekeeper\ntable inet wick_gatekeeper {"));
        assert_eq!(FAIL_CLOSED.matches("policy drop;").count(), 2, "input and forward drop what no rule takes");
        assert!(FAIL_CLOSED.contains("iifname { \"br-wick\", \"tailscale0\" } accept"));
        assert!(FAIL_CLOSED.contains("udp sport 67 udp dport 68 accept") && FAIL_CLOSED.contains("packet-too-big"));
        let rules = FAIL_CLOSED.lines().filter(|l| l.starts_with("\t\t") && !l.contains("type filter")).count();
        assert_eq!(nft::comments_in(FAIL_CLOSED).len(), rules, "every rule says why");
        assert!(!FAIL_CLOSED.contains("oifname"), "nothing new is forwarded to anyone but from home");
    }

    /// The board with Ubuntu's old advice in its boot file (synthetic).
    fn with_flushing_boot_file(way: &WayAbout, look: &Look) -> Answer {
        if look == &Look::file(nft::BOOT_FILE) {
            return Answer::Text(format!("#!/usr/sbin/nft -f\nflush ruleset\n{}\n", nft::BOOT_LINE));
        }
        Simulated::new().look(way, look)
    }

    #[test]
    fn a_boot_file_that_flushes_every_table_and_includes_wicks_files_is_warned_about() {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut with_flushing_boot_file);
        concept.look(&mut with_flushing_boot_file);
        let page = concept.page().labels().join("\n");
        assert!(page.contains("a reload of nftables.service later wipes NetworkManager's sharing table"), "{page}");
        assert!(adopted()
            .page()
            .labels()
            .join("\n")
            .contains("wick-apply-kept.service loads this table from its kept file before the network"));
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
