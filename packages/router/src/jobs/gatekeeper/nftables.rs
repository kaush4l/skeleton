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
//!   a home, guest or owner's zone whose source address that connection
//!   does not route back to is dropped (`fib saddr . iif oif missing`).
//! - `marks` (prerouting, priority mangle, before the routing decision),
//!   only with roads by port or protocol: `meta mark set meta mark &
//!   0xf8ffffff | <road>` on matching traffic from inside, never for the
//!   router's own networks. Only the bits of
//!   [`crate::firewall::ROAD_MARK_MASK`] change, so Tailscale's marks stay.
//!
//! The owner's lists add, in `forward`: the kill switches (a road's traffic
//! leaving by any other connection is dropped) and the turned-away lists,
//! both before replies so an open conversation stops too; the owner's rules
//! after the shields and before the zones; IPv6 doors door forwarding
//! opened (`ct mark & 0x08000000`, [`crate::firewall::PINHOLE_MARK`]) after
//! `ct status dnat`. Address lists are interval sets (`list_<name>_v4`,
//! `list_<name>_v6`). With logging on, a `limit rate .../minute log prefix
//! "wick-drop <tag>: "` rule comes before each turning away it reports.
//! Downloaded lists are fetched first, by a plan of their own (curl, HTTPS
//! only, size and time caps, into `/var/lib/wick-gatekeeper/<name>.download`,
//! which nothing reads until the next plan has checked every line).
//!
//! Every rule says why it is there (its comment). A connection in no zone
//! matches nothing and meets the policy: dropped (`docs/standard.md` B-10).
//! Base chains of other tables at the same hook still apply: an accept here
//! does not stop their drop, and a drop anywhere is final.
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

use super::rules::{self, Decision, Endpoint};
use super::{
    first_settings, hardening, uplink_connections, zone_members, FeedSeen, Gatekeeper, Knock, Seen, Settings, WireGuardDoor, Zone,
    ICMP_RATE, LIST_KIB, LIST_SECONDS, LOG_LINES, LOG_RATE, SYN_BURST, SYN_RATE, TUNNEL_PORT,
};
use crate::firewall::{
    self, nft_list, nft_names, Label, NEVER_FROM_THE_INTERNET_V6, NOT_INTERNET_V4, PINHOLE_MARK, ROAD_MARK_MASK, UNIQUE_LOCAL_V6,
};
use crate::net::{Cidr, IfName};
use crate::programs::nft::{self, NewChain, OwnTable, TableState};
use crate::programs::{ip, nmcli, ss};

pub const TABLE: OwnTable = OwnTable {
    name: crate::firewall::GUARD_TABLE,
    file: "/etc/wick/nftables/wick_gatekeeper.nft",
    check_file: "/etc/wick/nftables/wick_gatekeeper.check",
};

/// The options every list download uses, in the order the declaration
/// lists them: no curlrc (`--disable`, first), HTTPS only and TLS 1.2 or
/// later, an HTTP error is a failed step (curl(1)).
const FETCH: [&str; 7] = ["--disable", "--proto", "=https", "--tlsv1.2", "--fail", "--silent", "--show-error"];

/// A list's download file: one name in [`rules::DOWNLOADS`].
const DOWNLOAD: &str = "/var/lib/wick-gatekeeper/*.download";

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
        nft::READ_DROP_LOG,
        Allow::File { path: DOWNLOAD },
    ],
    changes: &[
        Change::low(
            Allow::Program {
                program: "curl",
                args: &[
                    FETCH[0], FETCH[1], FETCH[2], FETCH[3], FETCH[4], FETCH[5], FETCH[6], "--create-dirs", "--max-filesize", "?", "--max-time",
                    "?", "--output", DOWNLOAD, "?",
                ],
            },
            "downloads an address list you named into a file nothing reads until the next plan has checked it",
        ),
        Change::low(Allow::File { path: DOWNLOAD }, "removes a download nothing uses yet (when a download is undone)"),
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

    fn looks(&self, settings: &Settings, _own: &(), seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let mut looks = nft::table_looks(&TABLE);
        looks.extend([ip::addresses(), ip::routes_v4(), ip::routes_v6(), ss::sockets(), nmcli::list()]);
        looks.extend([hardening::read(), Look::file(hardening::DROP_IN)]);
        // Round two: each WireGuard profile's port, once the list names them,
        // and each road out's own reverse-path value.
        looks.extend(seen.wireguard.iter().map(|w| nmcli::show(nmcli::WIREGUARD_FIELDS, &w.profile)));
        looks.extend(seen.uplinks_now.iter().map(|u| hardening::read_rp_filter(u)));
        looks.push(nft::drop_log(log_lines(settings)));
        looks.extend(settings.feeds.iter().map(|f| Look::file(&f.download())));
        looks
    }

    fn see(&self, settings: &Settings, _own: &(), answers: &Answers) -> (Seen, Facts) {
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
            Some(Ok(interfaces)) => {
                seen.interfaces = interfaces;
                seen.interfaces_read = true;
            }
            Some(Err(why)) => seen.notes.push(why),
            None => seen.notes.push("The router's connections could not be read (ip -j addr).".into()),
        }
        let mut routes = Vec::new();
        seen.roads_read = true;
        for (look, ipv6) in [(ip::routes_v4(), false), (ip::routes_v6(), true)] {
            match answers.text(&look).map(|t| ip::parse_routes(t, ipv6)) {
                Some(Ok(more)) => routes.extend(more),
                Some(Err(why)) => {
                    seen.roads_read = false;
                    seen.notes.push(why);
                }
                None => {
                    seen.roads_read = false;
                    seen.notes.push(format!("The roads to the internet could not be read ({}).", look.shown()));
                }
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
        seen.wireguard_read = answers.text(&nmcli::list()).is_some();
        if !seen.wireguard_read {
            seen.notes
                .push("NetworkManager's list of connections could not be read (nmcli), so WireGuard tunnels' doors are not known.".into());
        }
        seen.wireguard = wireguard_doors(answers);
        seen.drops = match answers.get(&nft::drop_log(log_lines(settings))) {
            Some(Answer::Text(text)) => Some(nft::drops(text)),
            Some(Answer::Failed(why)) => Some(Err(why.clone())),
            _ => None,
        };
        seen.feeds = settings.feeds.iter().map(|f| (f.name.clone(), feed_seen(answers.get(&Look::file(&f.download()))))).collect();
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

    fn check(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, facts: &Facts) -> Vec<Problem> {
        let mut problems = nft::plan_problems(&TABLE, facts);
        if new.on {
            problems.extend(unread(new, seen));
        }
        problems
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, facts: &Facts) -> Plan {
        if !new.on {
            let notice = "Only the other programs' tables guard the router now: its own doors (SSH among them) answer the uplink again.";
            return nft::plan_unload(&TABLE, facts, "Remove the gatekeeper's table and its file", notice);
        }
        let fetch: Vec<&rules::Feed> = new.feeds.iter().filter(|f| new.fetch_lists || seen.feed(&f.name) == FeedSeen::Missing).collect();
        if !fetch.is_empty() {
            return Plan::new(fetch.into_iter().map(|f| download(new, f)).collect());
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

/// How many kernel lines to read for the logged drops.
fn log_lines(s: &Settings) -> u32 {
    u32::try_from(s.tuning.get(&LOG_LINES)).unwrap_or(200)
}

/// What a download's answer says: read and checked, refused, missing, or
/// not readable (then not known, never "empty": round-2 board, BD-05).
fn feed_seen(answer: Option<&Answer>) -> FeedSeen {
    match answer {
        Some(Answer::Text(text)) => match rules::read_download(text) {
            Ok(list) => FeedSeen::Read(list),
            Err(why) => FeedSeen::Refused(why),
        },
        Some(Answer::Failed(why)) => FeedSeen::Unreadable(why.clone()),
        Some(Answer::NoSuchFile) | None => FeedSeen::Missing,
    }
}

/// The step that downloads one list into its file. Low impact: nothing
/// reads that file until the next plan has checked it; undo removes it.
fn download(s: &Settings, feed: &rules::Feed) -> wick_core::Step {
    let bytes = (s.tuning.get(&LIST_KIB) * 1024).to_string();
    let seconds = s.tuning.get(&LIST_SECONDS).to_string();
    let path = feed.download();
    let mut args: Vec<String> = FETCH.iter().map(|w| w.to_string()).collect();
    args.extend(
        ["--create-dirs", "--max-filesize", &bytes, "--max-time", &seconds, "--output", &path, feed.url.to_string().as_str()]
            .map(String::from),
    );
    wick_core::Step::new(format!("Download the address list {} (it is used with the next Apply)", feed.name))
        .run(wick_core::Command::program_with("curl", args))
        .undo(wick_core::Command::remove_file(&path))
        .notice(format!("The router downloads the list from {}; that site learns the router's internet address. The rules change only with the next Apply, after every line is checked.", feed.url.host()))
}

/// What could not be read that the table is built from: then nothing is
/// planned, rather than a table built from a guess (round-2 board, BD-05).
fn unread(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    if !seen.roads_read {
        problems.push(Problem::general("The roads to the internet could not be read (ip -j route), so the uplink zone cannot follow them (a spare uplink would be turned away). Nothing can be planned until they can."));
    }
    if !seen.interfaces_read {
        problems.push(Problem::general("The router's connections could not be read (ip -j addr), so the home networks' own addresses (the shields) and who is talking through which connection are not known. Nothing can be planned until they can."));
    }
    if !seen.wireguard_read && s.tunnel.iter().any(|t| super::is_wireguard(t.as_str())) {
        problems.push(Problem::general("NetworkManager's connections could not be read (nmcli), so a WireGuard tunnel's door is not known and would close. Nothing can be planned until they can."));
    }
    problems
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
    /// Every connection in a zone but the uplink: where the inside starts.
    inside: Vec<IfName>,
    /// The networks on those connections: traffic for them is never marked
    /// for another road.
    inside_v4: Vec<Cidr>,
    inside_v6: Vec<Cidr>,
    /// Every address list with what it holds now.
    lists: Vec<(Label, Vec<Cidr>)>,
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
        let built_in = [Zone::Home, Zone::Tunnel, Zone::Guest, Zone::Containers].into_iter().flat_map(|z| z.members(s).iter().cloned());
        let inside: Vec<IfName> = built_in.chain(s.zones.iter().flat_map(|z| z.members.iter().cloned())).collect();
        let inside_names = names(&inside);
        Machine {
            uplink_networks: on(&uplink_names, "inet"),
            home_v4: on(&home_names, "inet"),
            home_v6: on(&home_names, "inet6"),
            uplinks,
            admin_doors: &seen.admin_doors,
            wireguard: &seen.wireguard,
            inside_v4: on(&inside_names, "inet"),
            inside_v6: on(&inside_names, "inet6"),
            inside,
            lists: rules::lists(s, seen),
        }
    }

    /// Does this list hold addresses of this family now?
    fn has(&self, list: &Label, ipv6: bool) -> bool {
        self.lists.iter().any(|(name, l)| name == list && l.iter().any(|c| c.address.is_ipv6() == ipv6))
    }
}

/// The inside of `table inet wick_gatekeeper`: the input, forward and
/// prerouting chains for these settings and what the machine shows now.
pub fn body(s: &Settings, seen: &Seen) -> String {
    let facts = Machine::of(s, seen);
    let mut text = sets(&facts);
    text.push_str(&input(s, &facts).text());
    text.push_str(&forward(s, &facts).text());
    if let Some(chain) = prerouting(s) {
        text.push_str(&chain.text());
    }
    if let Some(chain) = marks(s, &facts) {
        text.push_str(&chain.text());
    }
    text
}

/// One interval set per list and family that holds addresses: `set
/// list_nvr_v4 { type ipv4_addr; flags interval; auto-merge; elements = {
/// ... } }`. `auto-merge` joins ranges that touch or overlap, which an
/// interval set would otherwise refuse (nft(8), "Sets").
fn sets(facts: &Machine) -> String {
    let mut text = String::new();
    for (name, list) in &facts.lists {
        for ipv6 in [false, true] {
            let elements: Vec<String> = list.iter().filter(|c| c.address.is_ipv6() == ipv6).map(Cidr::to_string).collect();
            if elements.is_empty() {
                continue;
            }
            let kind = if ipv6 { "ipv6_addr" } else { "ipv4_addr" };
            text.push_str(&format!(
                "\tset {} {{\n\t\ttype {kind}\n\t\tflags interval\n\t\tauto-merge\n\t\telements = {{ {} }}\n\t}}\n",
                rules::set_name(name, ipv6),
                elements.join(", ")
            ));
        }
    }
    text
}

/// The nftables words for one end of a rule, one entry per way it can
/// match: `(Some(true), "ip6 saddr fd00::/64")` for an IPv6 address,
/// `(None, "iifname \"br-wick\"")` for a zone. Empty when the end matches
/// nothing now (a zone with no connection, a list with no address).
fn end_words(s: &Settings, facts: &Machine, end: &Endpoint, from: bool) -> Vec<(Option<bool>, String)> {
    let (side, dir) = if from { ("iifname", "saddr") } else { ("oifname", "daddr") };
    match end {
        Endpoint::Any => vec![(None, String::new())],
        Endpoint::Zone(zone) => match zone_members(s, &facts.uplinks, zone.as_str()) {
            Some(members) if !members.is_empty() => vec![(None, format!("{side} {}", nft_names(&members)))],
            _ => Vec::new(),
        },
        Endpoint::Address(cidr) => {
            let ipv6 = cidr.address.is_ipv6();
            vec![(Some(ipv6), format!("{} {dir} {end}", if ipv6 { "ip6" } else { "ip" }))]
        }
        Endpoint::List(list) => [false, true]
            .into_iter()
            .filter(|ipv6| facts.has(list, *ipv6))
            .map(|ipv6| (Some(ipv6), format!("{} {dir} @{}", if ipv6 { "ip6" } else { "ip" }, rules::set_name(list, ipv6))))
            .collect(),
    }
}

/// Every pairing of a from and a to of one family, as nftables words.
fn pairs(from: &[(Option<bool>, String)], to: &[(Option<bool>, String)]) -> Vec<(Option<bool>, String)> {
    let mut out = Vec::new();
    for (a, from) in from {
        for (b, to) in to {
            if let (Some(x), Some(y)) = (a, b) {
                if x != y {
                    continue;
                }
            }
            let words: Vec<&str> = [from.as_str(), to.as_str()].into_iter().filter(|w| !w.is_empty()).collect();
            out.push((a.or(*b), words.join(" ")));
        }
    }
    out
}

/// `limit rate 10/minute log prefix "wick-drop in: "`: one rate-limited
/// kernel line, before the turning away it reports (no verdict: the next
/// rule decides).
fn log_words(s: &Settings, tag: &str) -> String {
    format!("limit rate {}/minute log prefix \"{}{tag}: \"", s.tuning.get(&LOG_RATE), nft::DROP_PREFIX)
}

/// One owner's rule for traffic passing through, as nftables rules: one per
/// family pairing, with its log line first when it turns away. An accept
/// whose from is not a zone is held to the inside connections, so no rule
/// lets the uplink in.
fn forward_rule(c: &mut NewChain, s: &Settings, facts: &Machine, rule: &rules::ForwardRule) {
    let mut from = end_words(s, facts, &rule.from, true);
    if rule.decision == Decision::Accept && !matches!(rule.from, Endpoint::Zone(_)) {
        if facts.inside.is_empty() {
            return;
        }
        for (_, words) in &mut from {
            *words = format!("iifname {} {words}", nft_names(&facts.inside)).trim_end().to_string();
        }
    }
    let traffic = rule.traffic.nft();
    let why = format!("rule {}: {}", rule.name, rule.decision.word());
    for (_, matched) in pairs(&from, &end_words(s, facts, &rule.to, false)) {
        let words: Vec<&str> = [matched.as_str(), traffic.as_str()].into_iter().filter(|w| !w.is_empty()).collect();
        let matched = words.join(" ");
        if s.log_drops && rule.decision != Decision::Accept {
            c.rule(format!("{matched} {}", log_words(s, rule.name.as_str())).trim(), &format!("log what rule {} turns away", rule.name));
        }
        c.rule(format!("{matched} {}", rule.decision.nft()).trim(), &why);
    }
}

/// Address lists turned away through the uplink, both ways.
fn blocked(c: &mut NewChain, s: &Settings, facts: &Machine, uplink: &str, both_ways: bool) {
    for list in &s.blocked_lists {
        for ipv6 in [false, true].into_iter().filter(|v6| facts.has(list, *v6)) {
            let (ip, set) = (if ipv6 { "ip6" } else { "ip" }, rules::set_name(list, ipv6));
            c.rule(&format!("iifname {uplink} {ip} saddr @{set} drop"), &format!("the list {list} is turned away"));
            if both_ways {
                c.rule(&format!("oifname {uplink} {ip} daddr @{set} drop"), &format!("nothing is sent to the list {list}"));
            }
        }
    }
}

/// The road marks: traffic from inside that a road rule names gets its road
/// in [`ROAD_MARK_MASK`]'s bits, before the routing decision (prerouting,
/// priority mangle). Traffic for the router's own networks is left alone,
/// so a device on another road still reaches the printer.
fn marks(s: &Settings, facts: &Machine) -> Option<NewChain> {
    if s.mark_rules.is_empty() || facts.inside.is_empty() {
        return None;
    }
    let mut c = NewChain::new("marks", "type filter hook prerouting priority mangle; policy accept");
    let inside = format!("iifname {}", nft_names(&facts.inside));
    for rule in &s.mark_rules {
        let from = match &rule.from {
            Endpoint::Zone(_) => end_words(s, facts, &rule.from, true),
            _ => end_words(s, facts, &rule.from, true)
                .into_iter()
                .map(|(f, w)| (f, format!("{inside} {w}").trim_end().to_string()))
                .collect(),
        };
        let set = format!("meta mark set meta mark & {:#010x} | {:#010x}", !ROAD_MARK_MASK, rule.road.value());
        let why = format!("road {} for {}: {}", u8::from(rule.road), rule.name, rule.traffic.words());
        for (family, matched) in from {
            for ipv6 in [false, true].into_iter().filter(|v6| family.is_none_or(|f| f == *v6)) {
                let own = if ipv6 { &facts.inside_v6 } else { &facts.inside_v4 };
                let not_home = match (ipv6, own.is_empty()) {
                    (false, false) => format!("ip daddr != {}", nft_networks(own)),
                    (true, false) => format!("ip6 daddr != {}", nft_networks(own)),
                    (false, true) => "meta nfproto ipv4".to_string(),
                    (true, true) => "meta nfproto ipv6".to_string(),
                };
                let traffic = rule.traffic.nft();
                let words: Vec<&str> =
                    [matched.as_str(), not_home.as_str(), traffic.as_str(), set.as_str()].into_iter().filter(|w| !w.is_empty()).collect();
                c.rule(&words.join(" "), &why);
            }
        }
    }
    Some(c)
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
        blocked(&mut c, s, facts, uplink, false);
        not_from_the_internet(&mut c, facts, uplink);
    }
    if let Some(home) = zone_match(s, facts, Zone::Home) {
        c.rule(&format!("iifname {home} accept"), "home devices may reach the router");
    }
    if let Some(tunnel) = zone_match(s, facts, Zone::Tunnel) {
        c.rule(&format!("iifname {tunnel} accept"), "tunnel devices may reach the router's services");
    }
    for zone in s.zones.iter().filter(|z| z.like.zone() == Zone::Home) {
        c.rule(&format!("iifname {} accept", nft_names(&zone.members)), &format!("zone {}: may reach the router's services", zone.name));
    }
    if let Some(uplink) = &uplink {
        uplink_input(&mut c, s, uplink, facts.wireguard);
    }
    if let Some(guest) = zone_match(s, facts, Zone::Guest) {
        guest_input(&mut c, &guest, "guests");
    }
    for zone in s.zones.iter().filter(|z| z.like.zone() == Zone::Guest) {
        guest_input(&mut c, &nft_names(&zone.members), &format!("zone {}", zone.name));
    }
    if let Some(containers) = zone_match(s, facts, Zone::Containers) {
        c.rule(&format!("iifname {containers} reject with icmpx admin-prohibited"), "containers reach nothing on the router");
    }
    c
}

/// What a guest-like zone may ask of the router: an address, names, and
/// the messages IP needs; nothing else. `who` names it in the comments.
fn guest_input(c: &mut NewChain, guest: &str, who: &str) {
    {
        c.rule(&format!("iifname {guest} udp dport {{ 67, 547 }} accept"), &format!("{who} may ask for an address (DHCP, DHCPv6)"));
        c.rule(&format!("iifname {guest} meta l4proto {{ tcp, udp }} th dport 53 accept"), &format!("{who} may look up names (DNS)"));
        c.rule(
            &format!("iifname {guest} icmp type {{ echo-request, destination-unreachable, time-exceeded, parameter-problem }} accept"),
            &format!("{who} may ping the router and get IPv4 error messages"),
        );
        c.rule(
            &format!(
                "iifname {guest} icmpv6 type {{ destination-unreachable, packet-too-big, time-exceeded, parameter-problem, echo-request, nd-router-solicit, nd-neighbor-solicit, nd-neighbor-advert, mld-listener-report, mld2-listener-report }} accept"
            ),
            &format!("{who}: IPv6 needs these messages to work at all"),
        );
        c.rule(&format!("iifname {guest} meta l4proto tcp reject with tcp reset"), &format!("{who} reach nothing else on the router"));
        c.rule(&format!("iifname {guest} reject with icmpx admin-prohibited"), &format!("{who} reach nothing else on the router"));
    }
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
    if s.log_drops {
        c.rule(&format!("iifname {uplink} {}", log_words(s, "in")), "log the strangers turned away below");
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
    // Kill switches and turned-away lists come before replies, so a
    // conversation already open stops too.
    let mut killed: Vec<u8> = Vec::new();
    for rule in &s.mark_rules {
        if let (Some(only), false) = (&rule.only, killed.contains(&u8::from(rule.road))) {
            killed.push(u8::from(rule.road));
            c.rule(
                &format!("meta mark & {ROAD_MARK_MASK:#010x} == {:#010x} oifname != \"{only}\" drop", rule.road.value()),
                &format!("road {} leaves only through {only} (kill switch)", u8::from(rule.road)),
            );
        }
    }
    if let Some(uplink) = &uplink {
        blocked(&mut c, s, facts, uplink, true);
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
    for rule in &s.forward_rules {
        forward_rule(&mut c, s, facts, rule);
    }
    c.rule("ct status dnat accept", "knocks that door forwarding sent to a home device");
    c.rule(&format!("ct mark & {PINHOLE_MARK:#010x} == {PINHOLE_MARK:#010x} accept"), "IPv6 doors that door forwarding opened (pinholes)");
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
    for zone in &s.zones {
        let members = nft_names(&zone.members);
        let onward: &[Zone] = match zone.like.zone() {
            Zone::Home => &[Zone::Uplink, Zone::Tunnel],
            _ => &[Zone::Uplink],
        };
        for to in onward {
            if let Some(b) = zone_match(s, facts, *to) {
                c.rule(&format!("iifname {members} oifname {b} accept"), &format!("zone {} may use the {}", zone.name, to.word()));
            }
        }
    }
    if s.log_drops {
        c.rule(&log_words(s, "through"), "log what no rule above let through");
    }
    c
}

/// Every packet from a home or guest connection must come from an address
/// that connection routes back to (BCP 38, RFC 2827, strict reverse path,
/// IPv4 and IPv6 alike: the kernel's rp_filter covers IPv4 only). Devices
/// still choosing an address (DHCP from 0.0.0.0, the duplicate check from
/// `::`) are let past this check. `None` when there is no such connection.
fn prerouting(s: &Settings) -> Option<NewChain> {
    let inside: Vec<IfName> = s.home.iter().chain(&s.guest).chain(s.zones.iter().flat_map(|z| &z.members)).cloned().collect();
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

    /// The base chains of a table file wick wrote: (chain, hook, priority,
    /// policy), read from each chain's head line.
    fn base_chains(text: &str) -> Vec<(String, String, String, String)> {
        let mut out = Vec::new();
        let mut name = String::new();
        for line in text.lines().map(str::trim) {
            if let Some(rest) = line.strip_prefix("chain ") {
                name = rest.trim_end_matches(" {").to_string();
            } else if let Some(rest) = line.strip_prefix("type filter hook ") {
                let words: Vec<&str> = rest.trim_end_matches(';').split_whitespace().collect();
                // hook <h> priority <p>; policy <q>
                let policy = words.last().map(|p| p.trim_end_matches(';').to_string()).unwrap_or_default();
                out.push((name.clone(), words[0].to_string(), words[2].trim_end_matches(';').to_string(), policy));
            }
        }
        out
    }

    #[test]
    fn every_base_chain_has_the_hook_priority_and_policy_the_design_says() {
        let text = file_of(&propose(&adopted(), &[("on", "on"), ("mark_rules", "games home udp 3074 road 2")]));
        let chains = base_chains(&text);
        assert_eq!(
            chains,
            [
                ("input".into(), "input".into(), "filter".into(), "drop".into()),
                ("forward".into(), "forward".into(), "filter".into(), "drop".into()),
                ("prerouting".into(), "prerouting".into(), "filter".into(), "accept".into()),
                ("marks".into(), "prerouting".into(), "mangle".into(), "accept".into()),
            ],
            "{text}"
        );
        // The chains that accept everything they do not name only ever drop
        // or set a mark: an accept in a policy-accept chain would decide
        // nothing, and must not look as if it let anything in.
        let accepting = text.split("chain prerouting").nth(1).unwrap_or_default();
        assert!(accepting.lines().filter(|l| l.contains(" accept comment")).all(|l| l.contains("saddr 0.0.0.0") || l.contains("saddr ::")));
    }

    #[test]
    fn a_road_mark_is_set_before_routing_in_wicks_bits_only_and_never_for_home() {
        let text = file_of(&propose(
            &adopted(),
            &[("on", "on"), ("mark_rules", "games home udp 3074-3076 road 2\ntv 10.77.0.50 any - road 1 only wg0")],
        ));
        let marks = text.split("chain marks").nth(1).unwrap_or_default();
        let inside = "{ 100.64.0.10/32, 172.17.0.0/16, 172.19.0.0/16, 172.18.0.0/16, 10.77.0.0/24 }";
        assert!(marks.contains(&format!(
            "iifname \"br-wick\" ip daddr != {inside} udp dport 3074-3076 meta mark set meta mark & 0xf8ffffff | 0x02000000 comment \"road 2 for games: udp 3074-3076\""
        )), "the router's own networks (home, tunnel, containers) are never marked away: {marks}");
        assert!(marks.contains("iifname \"br-wick\" ip6 daddr != fd7a:115c:a1e0::10/128 udp dport 3074-3076 meta mark set"), "{marks}");
        assert!(
            marks.contains(&format!("ip saddr 10.77.0.50 ip daddr != {inside} meta mark set meta mark & 0xf8ffffff | 0x01000000")),
            "{marks}"
        );
        assert!(!marks.contains("wlx020000000a90"), "traffic from the uplink is never marked");
        let kill = "meta mark & 0x07000000 == 0x01000000 oifname != \"wg0\" drop";
        let forward = text.split("chain forward").nth(1).unwrap_or_default();
        assert!(
            forward.find(kill).unwrap_or(usize::MAX) < forward.find("ct state { established, related } accept").unwrap_or(0),
            "the kill switch stops open conversations too"
        );
    }

    #[test]
    fn ipv6_doors_door_forwarding_opened_pass_by_their_connection_mark() {
        let text = file_of(&propose(&adopted(), &[("on", "on")]));
        let forward = text.split("chain forward").nth(1).unwrap_or_default();
        let pinhole = "ct mark & 0x08000000 == 0x08000000 accept comment \"IPv6 doors that door forwarding opened (pinholes)\"";
        assert!(forward.contains(pinhole), "{forward}");
        assert!(
            forward.find("ip6 saddr fc00::/7 drop").unwrap_or(usize::MAX) < forward.find(pinhole).unwrap_or(0),
            "unique local IPv6 is dropped first"
        );
    }

    #[test]
    fn owners_rules_come_after_the_shields_before_the_zones_and_never_let_the_uplink_in() {
        let lines =
            "camera-nvr 10.77.0.20 10.77.0.30 tcp 554 accept\ncamera-out 10.77.0.20 uplink any - drop\nno-dns home uplink both 53 reject";
        let proposal = propose(&adopted(), &[("on", "on"), ("forward_rules", lines), ("log_drops", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let forward = file_of(&proposal).split("chain forward").nth(1).unwrap_or_default().to_string();
        let accept = "iifname { \"br-wick\", \"tailscale0\", \"docker0\", \"br-a64306831755\", \"br-aee2f3cc9290\" } ip saddr 10.77.0.20 ip daddr 10.77.0.30 tcp dport 554 accept";
        let drop = "ip saddr 10.77.0.20 oifname \"wlx020000000a90\" drop comment \"rule camera-out: drop\"";
        let reject =
            "iifname \"br-wick\" oifname \"wlx020000000a90\" meta l4proto { tcp, udp } th dport 53 reject with icmpx admin-prohibited";
        for expected in [
            accept,
            drop,
            reject,
            "ip saddr 10.77.0.20 oifname \"wlx020000000a90\" limit rate 10/minute log prefix \"wick-drop camera-out: \"",
        ] {
            assert!(forward.contains(expected), "missing {expected}\n{forward}");
        }
        let at = |t: &str| forward.find(t).unwrap_or(usize::MAX);
        assert!(at("ip saddr != 10.77.0.0/24 drop") < at(drop) && at(drop) < at("ct status dnat accept"));
        assert!(at(reject) < at("iifname \"br-wick\" oifname \"wlx020000000a90\" accept"), "before the zones");
        assert!(forward.trim_end().ends_with("}") && forward.contains("limit rate 10/minute log prefix \"wick-drop through: \""));
        let refused = propose(&adopted(), &[("on", "on"), ("forward_rules", "in-ssh uplink 10.77.0.20 tcp 22 accept")]);
        assert!(refused.problems().iter().any(|p| p.says.contains("never let it in")), "{:?}", refused.problems());
        let anywhere = propose(&adopted(), &[("on", "on"), ("forward_rules", "x any 10.77.0.20 tcp 22 accept")]);
        assert!(anywhere.problems().iter().any(|p| p.says.contains("never let it in")));
    }

    #[test]
    fn a_zone_of_the_owners_behaves_like_guests_and_never_reaches_the_admin_doors() {
        // Synthetic: a VLAN bridge br-iot with its own network.
        let board = |way: &WayAbout, look: &Look| {
            if look == &ip::addresses() {
                let extra = r#"{"ifindex":99,"ifname":"br-iot","flags":["UP"],"addr_info":[{"family":"inet","local":"10.78.0.1","prefixlen":24}]},"#;
                return Answer::Text(crate::programs::fixture("ip-addr.json").replacen('[', &format!("[{extra}"), 1));
            }
            Simulated::new().look(way, look)
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { board });
        concept.look(&mut { board });
        let proposal =
            propose(&concept, &[("on", "on"), ("zones", "iot guest br-iot"), ("forward_rules", "iot-nvr iot 10.77.0.30 tcp 554 accept")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let text = file_of(&proposal);
        for expected in [
            "iifname \"br-iot\" udp dport { 67, 547 } accept comment \"zone iot may ask for an address (DHCP, DHCPv6)\"",
            "iifname \"br-iot\" reject with icmpx admin-prohibited",
            "iifname \"br-iot\" oifname \"wlx020000000a90\" accept comment \"zone iot may use the uplink\"",
            "iifname \"br-iot\" ip daddr 10.77.0.30 tcp dport 554 accept",
            "iifname { \"br-wick\", \"br-iot\" } fib saddr . iif oif missing drop",
            "tcp dport { 22, 8088 } iifname != { \"lo\", \"br-wick\", \"tailscale0\" } drop",
        ] {
            assert!(text.contains(expected), "missing {expected}\n{text}");
        }
        let home_like = propose(&concept, &[("on", "on"), ("zones", "lab home br-iot")]);
        let file: serde_json::Value = serde_json::from_str(home_like.settings()).unwrap_or_default();
        let s: Settings = serde_json::from_value(file["settings"].clone()).unwrap_or_default();
        assert_eq!(s.zones.len(), 1, "{}", home_like.settings());
        assert!(
            !super::super::router_takes(&s, Some("br-iot"), 22, &[22]),
            "a home-like zone of the owner's never reaches the admin doors"
        );
        assert!(super::super::router_takes(&s, Some("br-iot"), 53, &[22]));
    }

    #[test]
    fn home_devices_may_ask_the_routers_time_server_and_the_uplink_and_guests_may_not() {
        // The time server (chrony) answers UDP 123 on the home networks it
        // allows; the gatekeeper's home input accepts every door but the
        // admin ones, so it needs no rule of its own for it. Guests and
        // isolated zones get only DHCP, DNS and ICMP; the uplink nothing.
        let proposal = propose(&adopted(), &[("on", "on")]);
        let text = file_of(&proposal);
        let home = text.find("iifname \"br-wick\" accept comment \"home devices may reach the router\"");
        assert!(home.is_some(), "{text}");
        assert!(!text.contains("dport 123"), "no door 123 is opened anywhere by name, so never on the uplink");
        let s = Settings { on: true, guest: crate::firewall::parse_names("br-guest").unwrap_or_default(), ..first_settings_on_board() };
        assert!(super::super::router_takes(&s, Some("br-wick"), 123, &[22]), "home: the time server's door");
        assert!(!super::super::router_takes(&s, Some("br-guest"), 123, &[22]), "guests: not");
        assert!(!super::super::router_takes(&s, Some("wlx020000000a90"), 123, &[22]), "the uplink: never");
    }

    fn first_settings_on_board() -> Settings {
        let file: serde_json::Value = serde_json::from_str(&adopted().settings()).unwrap_or_default();
        serde_json::from_value(file["settings"].clone()).unwrap_or_default()
    }

    #[test]
    fn an_isolated_zone_for_cameras_follows_the_guests_rules_and_reads_back_as_written() {
        let board = |way: &WayAbout, look: &Look| {
            if look == &ip::addresses() {
                let extra = r#"{"ifindex":99,"ifname":"br-cam","flags":["UP"],"addr_info":[{"family":"inet","local":"10.79.0.1","prefixlen":24}]},"#;
                return Answer::Text(crate::programs::fixture("ip-addr.json").replacen('[', &format!("[{extra}"), 1));
            }
            Simulated::new().look(way, look)
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { board });
        concept.look(&mut { board });
        let proposal = propose(&concept, &[("on", "on"), ("zones", "cameras isolated br-cam")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let text = file_of(&proposal);
        for expected in [
            "iifname \"br-cam\" udp dport { 67, 547 } accept comment \"zone cameras may ask for an address (DHCP, DHCPv6)\"",
            "iifname \"br-cam\" reject with icmpx admin-prohibited",
            "iifname \"br-cam\" oifname \"wlx020000000a90\" accept comment \"zone cameras may use the uplink\"",
        ] {
            assert!(text.contains(expected), "missing {expected}\n{text}");
        }
        assert!(!text.contains("iifname \"br-cam\" oifname \"br-wick\""), "an isolated zone never reaches the home network");
        assert!(!text.contains("iifname \"br-cam\" oifname \"tailscale0\""), "nor the tunnel");
        assert!(proposal.settings().contains("cameras isolated br-cam"), "the line reads back as written");
    }

    #[test]
    fn address_lists_are_interval_sets_turned_away_both_ways_before_replies() {
        let proposal =
            propose(&adopted(), &[("on", "on"), ("address_lists", "bad 203.0.113.0/24 2001:db8:bad::/48"), ("blocked_lists", "bad")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let text = file_of(&proposal);
        assert!(
            text.contains(
                "\tset list_bad_v4 {\n\t\ttype ipv4_addr\n\t\tflags interval\n\t\tauto-merge\n\t\telements = { 203.0.113.0/24 }\n\t}"
            ),
            "{text}"
        );
        assert!(text.contains("set list_bad_v6 {") && text.contains("elements = { 2001:db8:bad::/48 }"));
        let forward = text.split("chain forward").nth(1).unwrap_or_default();
        for expected in
            ["iifname \"wlx020000000a90\" ip saddr @list_bad_v4 drop", "oifname \"wlx020000000a90\" ip6 daddr @list_bad_v6 drop"]
        {
            assert!(
                forward.find(expected).unwrap_or(usize::MAX) < forward.find("ct state { established, related }").unwrap_or(0),
                "{expected}"
            );
        }
        let mine = propose(&adopted(), &[("on", "on"), ("address_lists", "oops 10.77.0.0/16"), ("blocked_lists", "oops")]);
        assert!(
            mine.problems().iter().any(|p| p.says.contains("oops holds 10.77.0.0/24, the network of the router's own br-wick")),
            "{:?}",
            mine.problems()
        );
        let talking = propose(&adopted(), &[("on", "on"), ("address_lists", "ts 100.71.1.33"), ("blocked_lists", "ts")]);
        assert!(
            talking.problems().iter().any(|p| p.says.contains("someone talking to the router's door 22 right now")),
            "{:?}",
            talking.problems()
        );
    }

    /// The board with a downloaded list (synthetic content) or none.
    fn with_download(text: Option<&'static str>) -> Concept {
        let board = move |way: &WayAbout, look: &Look| match (look, text) {
            (Look::File { path }, Some(text)) if path == "/var/lib/wick-gatekeeper/cn.download" => Answer::Text(text.into()),
            _ => Simulated::new().look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { board });
        concept.look(&mut { board });
        let typed = [("on", "on"), ("feeds", "cn https://example.org/zones/cn.zone"), ("blocked_lists", "cn")];
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let first = concept.propose(&typed);
        let loaded = concept.load(first.settings());
        assert!(loaded.is_ok(), "{loaded:?} {:?}", first.problems());
        concept.look(&mut { board });
        concept
    }

    #[test]
    fn a_downloaded_list_is_fetched_by_a_plan_of_its_own_then_checked_line_by_line_before_use() {
        let fetch = propose(&with_download(None), &[]);
        assert!(fetch.is_ready(), "{:?}", fetch.problems());
        let steps = &fetch.plan().steps;
        assert_eq!(steps.len(), 1, "only the download");
        assert_eq!(
            steps[0].commands[0].shown(),
            "curl --disable --proto =https --tlsv1.2 --fail --silent --show-error --create-dirs --max-filesize 1048576 --max-time 15 --output /var/lib/wick-gatekeeper/cn.download https://example.org/zones/cn.zone"
        );
        assert_eq!(steps[0].undo[0].shown(), "remove /var/lib/wick-gatekeeper/cn.download");
        assert_eq!(fetch.impact(), Impact::Low, "nothing reads the download yet");
        let used = propose(&with_download(Some("# synthetic\n203.0.113.0/24\n198.51.100.0/24\n")), &[]);
        assert!(used.is_ready(), "{:?}", used.problems());
        assert!(file_of(&used).contains("set list_cn_v4 {") && file_of(&used).contains("elements = { 198.51.100.0/24, 203.0.113.0/24 }"));
        let refused = propose(&with_download(Some("<html>blocked</html>\n")), &[]);
        assert!(refused.problems().iter().any(|p| p.says.contains("The download of cn was refused: line 1")), "{:?}", refused.problems());
        let again = propose(&with_download(Some("<html>blocked</html>\n")), &[("fetch_lists", "on")]);
        assert!(again.is_ready(), "a refused list can always be downloaded again: {:?}", again.problems());
        assert!(again.plan().steps[0].commands[0].shown().starts_with("curl "));
    }

    #[test]
    fn logging_writes_a_rate_limited_line_before_the_uplinks_last_word_and_the_page_shows_the_journal() {
        let concept = adopted();
        let text = file_of(&propose(&concept, &[("on", "on"), ("log_drops", "on")]));
        let input = text.split("chain forward").next().unwrap_or_default();
        let log = "iifname \"wlx020000000a90\" limit rate 10/minute log prefix \"wick-drop in: \"";
        assert!(input.find(log).unwrap_or(usize::MAX) < input.find("reject with icmpx port-unreachable").unwrap_or(0), "{input}");
        let page = concept.page().labels().join("\n");
        assert!(page.contains("198.51.100.7 > 192.168.10.212") && page.contains("camera-out"), "{page}");
        assert!(page.contains("2026-12-01T01:53:20Z"), "times in UTC: {page}");
    }

    #[test]
    fn an_unreadable_journal_or_ruleset_is_said_as_not_known() {
        let board = |way: &WayAbout, look: &Look| {
            if look == &nft::ruleset() || look == &nft::drop_log(200) {
                return Answer::Failed("Operation not permitted".into());
            }
            Simulated::new().look(way, look)
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { board });
        concept.look(&mut { board });
        let page = concept.page().labels().join("\n");
        assert!(page.contains("whether its rules are loaded is not known"), "{page}");
        assert!(!page.contains("wick guards nothing of its own"), "no conclusion from unread rules (BD-05)");
        assert!(page.contains("Not known: the running rules could not be read"));
        assert!(page.contains("The kernel's lines in the journal could not be read"));
    }

    #[test]
    fn with_the_routes_unreadable_nothing_is_planned() {
        let board = |way: &WayAbout, look: &Look| {
            if look == &ip::routes_v4() {
                return Answer::Failed("ip: permission denied".into());
            }
            Simulated::new().look(way, look)
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { board });
        concept.look(&mut { board });
        let proposal = propose(&concept, &[("on", "on")]);
        assert!(
            proposal.problems().iter().any(|p| p.says.contains("The roads to the internet could not be read")),
            "{:?}",
            proposal.problems()
        );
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
