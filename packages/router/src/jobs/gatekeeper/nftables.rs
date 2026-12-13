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
//!   come from the internet dropped; home (each device holding at most so
//!   many connections to the router) and tunnel accepted; from the
//!   uplink only a SYN-flood limit counted per sender, DHCP and DHCPv6 replies, the error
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

use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Thing, Way, WayAbout};

use super::presets;
use super::rules::{self, Decision, Endpoint};
use super::{
    first_settings, hardening, uplink_connections, zone_members, FeedSeen, Gatekeeper, Knock, Seen, Settings, WireGuardDoor, Zone,
    HOME_CONNECTIONS, ICMP_RATE, LIST_KIB, LIST_SECONDS, LOG_LINES, LOG_RATE, SYN_BURST, SYN_RATE, SYN_SENDERS, SYN_SENDER_SECONDS,
    TUNNEL_PORT,
};
use crate::firewall::{
    self, nft_list, nft_names, Label, NEVER_FROM_THE_INTERNET_V6, NOT_INTERNET_V4, PINHOLE_MARK, ROAD_MARK_MASK, UNIQUE_LOCAL_V6,
};
use crate::net::{is_interface_name, Cidr, IfName};
use crate::programs::fetch_pin::{self, Near, Refused};
use crate::programs::nft::{self, NewChain, OwnTable, TableState};
use crate::programs::{date, ip, nmcli, resolvectl, ss, stat};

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

/// Where the install puts the first guard (README, "Run it on the
/// board"): a root-owned file outside every folder wick may write, so
/// nothing wick runs as can change what the router boots with. Its text is
/// [`FIRST_GUARD`]; `server/systemd/first-guard.nft` is the same text, and
/// a test keeps the two equal.
pub const FIRST_GUARD_FILE: &str = "/usr/lib/wick/first-guard.nft";

/// The first guard: the firewall every boot starts with (round-3 judging
/// WB3-01, WB3-02; docs/standard.md B-01, B-02). `wick-first-guard.service`
/// loads it as root with one `nft -f`, before the network, in every mode,
/// observe mode included, and without reading anything of wick's (no
/// settings, no helper), so a typo in `wickd.json`, a missing kept file or
/// a helper that does not start can never leave the router open.
/// The unit loads the smaller [`FALLBACK_GUARD`] just before it, so a first
/// guard that will not load leaves the fallback; NetworkManager waits for
/// the unit but never needs it, so Tailscale always comes up.
///
/// It is this table under the same name, so the gatekeeper's own rules,
/// once the owner keeps them, replace it in one step (at boot,
/// `wickd apply-kept` loads the kept file over it). It does not know the
/// owner's zones, so it lets in only what keeps the owner in and the router
/// working: loopback, the home bridge `br-wick` (wick's own name for it)
/// and Tailscale (`tailscale0`, and its door on any connection), replies,
/// the router's own DHCP and DHCPv6 replies, and the ICMP and ICMPv6
/// messages RFC 4890 says must pass (pings answered, rate-limited, as the
/// gatekeeper does by default). Home devices keep the internet; nothing new
/// comes in from the uplink, so sshd stops answering there (reach the
/// router from home or Tailscale). Only `"without_wicks_firewall": true` in
/// `wickd.json` takes it down at boot (`server/src/boot.rs`).
pub const FIRST_GUARD: &str = "\
# wick-router's first guard (gatekeeper): the firewall every boot starts with.
# Loaded as root by wick-first-guard.service before the network; the gatekeeper's kept rules replace it.
# It lets in only loopback, the home bridge br-wick and Tailscale. Change the gatekeeper on its page, then apply.
table inet wick_gatekeeper
delete table inet wick_gatekeeper
table inet wick_gatekeeper {
\tchain input {
\t\ttype filter hook input priority filter; policy drop;
\t\tiifname \"lo\" accept comment \"first guard: the router talking to itself\"
\t\tct state invalid drop comment \"first guard: broken packets that belong to no conversation\"
\t\tct state { established, related } accept comment \"first guard: replies to conversations already allowed\"
\t\tiifname { \"br-wick\", \"tailscale0\" } accept comment \"first guard: only the home bridge and Tailscale may reach the router\"
\t\tudp sport 67 udp dport 68 accept comment \"first guard: DHCP replies that give the router its own address\"
\t\tip6 saddr fe80::/10 udp sport 547 udp dport 546 accept comment \"first guard: DHCPv6 replies for the router itself\"
\t\ticmp type { destination-unreachable, time-exceeded, parameter-problem } limit rate 1000/second accept comment \"first guard: error messages IPv4 needs\"
\t\ticmpv6 type { destination-unreachable, packet-too-big, time-exceeded, parameter-problem } limit rate 1000/second accept comment \"first guard: error messages IPv6 needs (RFC 4890)\"
\t\ticmpv6 type { nd-router-solicit, nd-router-advert, nd-neighbor-solicit, nd-neighbor-advert } ip6 hoplimit 255 accept comment \"first guard: neighbour discovery, from the link itself only (RFC 4861)\"
\t\tip6 saddr fe80::/10 icmpv6 type { mld-listener-query, mld-listener-report, mld-listener-done, mld2-listener-report } accept comment \"first guard: multicast listener discovery on the link\"
\t\ticmp type echo-request limit rate 1000/second accept comment \"first guard: pings, rate-limited\"
\t\ticmpv6 type echo-request limit rate 1000/second accept comment \"first guard: IPv6 pings, rate-limited (RFC 4890)\"
\t\tudp dport 41641 accept comment \"first guard: Tailscale's own door\"
\t}
\tchain forward {
\t\ttype filter hook forward priority filter; policy drop;
\t\tct state invalid drop comment \"first guard: broken packets that belong to no conversation\"
\t\tct state { established, related } accept comment \"first guard: replies to conversations already allowed\"
\t\tiifname \"br-wick\" accept comment \"first guard: home devices keep the internet, nothing new comes in\"
\t}
}
";

/// Where the install puts the fallback guard, beside the first guard
/// (README, "Run it on the board"). Its text is [`FALLBACK_GUARD`];
/// `server/systemd/first-guard-fallback.nft` is the same text, and a test
/// keeps the two equal.
pub const FALLBACK_GUARD_FILE: &str = "/usr/lib/wick/first-guard-fallback.nft";

/// The fallback guard: an even smaller table, so the board is guarded and
/// reachable over Tailscale even when the first guard will not load (a
/// kernel without the `limit` module, a typo in an edited copy).
///
/// `wick-first-guard.service` loads it first and then the first guard over
/// it (each `nft -f` is one step: all of a file or none of it), so the
/// fallback stays only when the first guard fails. NetworkManager only
/// waits for that unit and never needs it (`After=` and `Wants=`), so even
/// if both fail the network still comes up and Tailscale still answers:
/// a board the owner can reach and fix is better than one only the console
/// can open (integration of round 3, the lock-out safety of the first
/// guard).
///
/// It uses the plainest rules nftables has: numeric priorities, no rate
/// limits, no hop-limit match. Nothing new comes in from outside the home;
/// in come only loopback, replies, the home bridge `br-wick`, Tailscale
/// (`tailscale0` and its UDP door), the router's own DHCP and DHCPv6
/// replies, and the ICMP and ICMPv6 messages the internet needs (errors,
/// "too big", pings, neighbour discovery, multicast listeners).
pub const FALLBACK_GUARD: &str = "\
# wick-router's fallback guard (gatekeeper): the smaller table loaded first at every boot.
# wick-first-guard.service loads the first guard over it; it stays only when the first guard will not load.
# It lets in only loopback, the home bridge br-wick and Tailscale. Change the gatekeeper on its page, then apply.
table inet wick_gatekeeper
delete table inet wick_gatekeeper
table inet wick_gatekeeper {
\tchain input {
\t\ttype filter hook input priority 0; policy drop;
\t\tiifname \"lo\" accept comment \"fallback guard: the router talking to itself\"
\t\tct state { established, related } accept comment \"fallback guard: replies to conversations already allowed\"
\t\tiifname \"br-wick\" accept comment \"fallback guard: the home bridge reaches the router\"
\t\tiifname \"tailscale0\" accept comment \"fallback guard: Tailscale reaches the router\"
\t\tudp dport 41641 accept comment \"fallback guard: Tailscale's own door\"
\t\tudp sport 67 udp dport 68 accept comment \"fallback guard: DHCP replies that give the router its own address\"
\t\tudp sport 547 udp dport 546 accept comment \"fallback guard: DHCPv6 replies for the router itself\"
\t\ticmp type { destination-unreachable, time-exceeded, parameter-problem, echo-request } accept comment \"fallback guard: the ICMP messages IPv4 needs\"
\t\ticmpv6 type { destination-unreachable, packet-too-big, time-exceeded, parameter-problem, echo-request, nd-router-advert, nd-neighbor-solicit, nd-neighbor-advert, mld-listener-query } accept comment \"fallback guard: the ICMPv6 messages IPv6 needs\"
\t}
\tchain forward {
\t\ttype filter hook forward priority 0; policy drop;
\t\tct state { established, related } accept comment \"fallback guard: replies to conversations already allowed\"
\t\tiifname \"br-wick\" accept comment \"fallback guard: home devices keep the internet, nothing new comes in\"
\t}
}
";

/// The home bridge of a board whose own bridge is not wick's `br-wick`,
/// by its device tree name (`compatible`, the key of `board/profiles.rs`):
/// OpenWrt's netifd makes the LAN bridge `br-lan` on every board it runs
/// on, and the Xiaomi Redmi AX6S is one (AX6S-8). The first guard names
/// the home bridge, so on such a board a guard that says `br-wick` would
/// let in nothing, cut off ssh and the pages at every boot, and leave the
/// router reachable by serial only.
pub const OPENWRT_BRIDGE: &str = "br-lan";

/// wick's own home bridge, the one [`FIRST_GUARD`] and [`FALLBACK_GUARD`]
/// name (`programs/nmcli.rs`); a test keeps the texts and this name equal.
pub const WICKS_BRIDGE: &str = crate::networks::MAIN.bridge;
pub const BOARD_BRIDGES: &[(&str, &str)] = &[("xiaomi,redmi-router-ax6s", OPENWRT_BRIDGE)];

/// The home bridge the first guard names on the board with one of these
/// device tree names: its entry in [`BOARD_BRIDGES`], else wick's own.
pub fn home_bridge_of(compatible: &[String]) -> &'static str {
    BOARD_BRIDGES.iter().find(|(name, _)| compatible.iter().any(|c| c == name)).map_or(WICKS_BRIDGE, |(_, bridge)| bridge)
}

/// The first guard written for this home bridge (the text of
/// [`FIRST_GUARD`] with the bridge's name in its place); `None` for a name
/// that is not an interface name, which could not be written into a rule.
pub fn first_guard(bridge: &str) -> Option<String> {
    is_interface_name(bridge).then(|| FIRST_GUARD.replace(WICKS_BRIDGE, bridge))
}

/// The fallback guard for this home bridge ([`first_guard`]).
pub fn fallback_guard(bridge: &str) -> Option<String> {
    is_interface_name(bridge).then(|| FALLBACK_GUARD.replace(WICKS_BRIDGE, bridge))
}

/// `nft -f /usr/lib/wick/first-guard.nft`: put the first guard back (at
/// boot when the kept rules cannot be used, and as the undo of the step
/// that replaces or removes it).
pub fn load_first_guard() -> Command {
    Command::program("nft", &["-f", FIRST_GUARD_FILE])
}

/// Is the running gatekeeper table one the install loads at boot (the
/// first guard or its fallback), not the gatekeeper's own rules? Its rules
/// say so, comment for comment (every rule of each has one). The comments
/// never name the bridge, so a guard written for `br-lan` is known too.
pub fn is_first_guard(ruleset: &nft::Ruleset) -> bool {
    runs_exactly(ruleset, FIRST_GUARD) || is_fallback_guard(ruleset)
}

/// Is the running gatekeeper table the fallback guard, so the first guard
/// did not load at this boot?
pub fn is_fallback_guard(ruleset: &nft::Ruleset) -> bool {
    runs_exactly(ruleset, FALLBACK_GUARD)
}

/// The gatekeeper's running table has exactly the rules of this text,
/// comment for comment.
fn runs_exactly(ruleset: &nft::Ruleset, text: &str) -> bool {
    let mut running: Vec<String> = ruleset.rules_of("inet", TABLE.name).filter_map(|r| r.comment.clone()).collect();
    let mut expected = nft::comments_in(text);
    running.sort();
    expected.sort();
    ruleset.has_table("inet", TABLE.name) && running == expected
}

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
        hardening::READ_ONE_SEND_REDIRECTS,
        nft::READ_DROP_LOG,
        Allow::File { path: DOWNLOAD },
        Allow::Program { program: "stat", args: &["--format=%Y", DOWNLOAD] },
        date::READ_UTC_NOW,
        resolvectl::READ_QUERY,
    ],
    changes: &[
        Change::low(
            Allow::Program {
                program: "curl",
                args: &[
                    FETCH[0], FETCH[1], FETCH[2], FETCH[3], FETCH[4], FETCH[5], FETCH[6], "--resolve", "?", "--create-dirs", "--max-filesize", "?",
                    "--max-time", "?", "--output", DOWNLOAD, "?",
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
        Change::high(
            Allow::Program { program: "nft", args: &["-f", FIRST_GUARD_FILE] },
            "puts the first guard back (at boot when the kept rules cannot be used, or as an undo): only home and Tailscale reach the router",
        ),
        Change::high(Allow::File { path: hardening::DROP_IN }, "keeps the kernel's network safety switches for every boot"),
        Change::high(hardening::WRITE_ONE_SEND_REDIRECTS[0], SYSCTL_DOES),
        Change::high(hardening::WRITE_ONE_SEND_REDIRECTS[1], SYSCTL_DOES),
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
        // And each connection's own send_redirects (NET-10).
        looks.extend(
            seen.interfaces.iter().filter(|i| crate::net::is_interface_name(&i.ifname)).map(|i| hardening::read_send_redirects(&i.ifname)),
        );
        looks.push(nft::drop_log(log_lines(settings)));
        looks.push(date::utc_now());
        let feeds = settings.all_feeds();
        looks.extend(feeds.iter().map(|f| Look::file(&f.download())));
        looks.extend(list_sites(settings).iter().map(|host| resolvectl::query(host)));
        // Round two: when each download that is there was made.
        looks.extend(feeds.iter().filter(|f| seen.feed(&f.name) != FeedSeen::Missing).map(|f| stat::modified(&f.download())));
        looks
    }

    fn see(&self, settings: &Settings, _own: &(), answers: &Answers) -> (Seen, Facts) {
        let mut facts = first_guard_facts(nft::see_table(&TABLE, answers));
        if facts.drift.is_none() {
            if let (Some(ruleset), Some(file)) = (&facts.ruleset, &facts.file) {
                facts.drift = chains_drift(ruleset, file);
            }
        }
        let mut seen = Seen {
            source: "nft -j list ruleset, ip -j addr, ip -j route, ss, and the gatekeeper's own file".into(),
            ruleset: facts.ruleset.clone(),
            running: facts.running() || facts.ruleset.as_ref().is_some_and(is_first_guard),
            first_guard: facts.ruleset.as_ref().is_some_and(is_first_guard),
            fallback_guard: facts.ruleset.as_ref().is_some_and(is_fallback_guard),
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
        seen.routes = routes;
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
        let feeds = settings.all_feeds();
        seen.feeds = feeds.iter().map(|f| (f.name.clone(), feed_seen(answers.get(&Look::file(&f.download()))))).collect();
        seen.feeds_made = feeds
            .iter()
            .filter_map(|f| Some((f.name.clone(), answers.text(&stat::modified(&f.download())).and_then(stat::parse_modified)?)))
            .collect();
        for host in list_sites(settings) {
            let found = answers.text(&resolvectl::query(&host)).map(resolvectl::parse_query).unwrap_or_default();
            if found.is_empty() {
                seen.notes.push(format!("{host} has no address the router could find, so no list is downloaded from it until it has one."));
            }
            seen.list_sites.push((host, found));
        }
        seen.now = answers.text(&date::utc_now()).and_then(stat::seconds_since_1970);
        seen.hardening = answers.text(&hardening::read()).and_then(hardening::parse);
        seen.uplink_rp_filter = seen
            .uplinks_now
            .iter()
            .filter_map(|u| Some((u.clone(), answers.text(&hardening::read_rp_filter(u))?.trim().parse().ok()?)))
            .collect();
        seen.send_redirects = seen
            .interfaces
            .iter()
            .filter_map(|i| {
                let value = answers.text(&hardening::read_send_redirects(&i.ifname))?.trim();
                (!value.is_empty() && value.chars().all(|c| c.is_ascii_digit())).then(|| (i.ifname.clone(), value.to_string()))
            })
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
            problems.extend(list_site_problems(new, seen));
        }
        problems
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, facts: &Facts) -> Plan {
        if !new.on {
            if seen.first_guard {
                return Plan::new(vec![remove_first_guard()]);
            }
            return nft::plan_unload(&TABLE, facts, "Remove the gatekeeper's table and its file", OFF_NOTICE);
        }
        let feeds = new.all_feeds();
        // Only from the address checked at the last look (K-108, A200): a
        // list named just now is looked up first, so its download waits.
        let wanted: Vec<&rules::Feed> = feeds.iter().filter(|f| new.fetch_lists || seen.feed(&f.name) == FeedSeen::Missing).collect();
        if !wanted.is_empty() {
            let pinned = wanted.into_iter().filter_map(|f| Some((f, list_pin(seen, f).ok()?)));
            return Plan::new(pinned.map(|(f, pin)| download(new, f, pin)).collect());
        }
        let text = nft::table_text(&TABLE, "Gatekeeper", &body(new, seen));
        let notice = "New knocks are judged by the new rules at once; conversations already going on keep going. If this shuts you out, do nothing: without Keep, the old rules come back by themselves after the keep window.";
        let says = if seen.first_guard {
            "Load the gatekeeper's rules in place of the first guard (one step, IPv4 and IPv6 together)"
        } else {
            "Load the gatekeeper's rules (one step, IPv4 and IPv6 together)"
        };
        let mut steps = nft::plan_load(&TABLE, facts, &text, says, notice).steps;
        if seen.first_guard {
            undo_to_the_first_guard(&mut steps);
        }
        let switches = seen.hardening.as_ref().and_then(|now| hardening::step(now, seen.hardening_file.as_deref(), &seen.send_redirects));
        steps.extend(switches);
        Plan::new(steps)
    }
}

/// What a person notices when the gatekeeper's table goes: the uplink
/// reaches the router's doors and, without NetworkManager's IPv6 sharing
/// guarding them, home devices with public IPv6 addresses (round-3 judging
/// WB3-14); and at the next restart the first guard comes back.
const OFF_NOTICE: &str = "Only the other programs' tables guard the router now: its own doors (SSH among them) answer the uplink again, and home devices with public IPv6 addresses can be reached from the internet. At the next restart wick's first guard goes up again, unless wickd.json says \"without_wicks_firewall\": true.";

/// How the running table's chains differ from its file's, beyond the rule
/// comments the shared check compares: a chain's hook or policy changed
/// (`policy accept` typed in by hand), a chain added or removed, or a rule
/// moved to another chain (round-3 judging WB3-13). `None` when they agree.
/// A rule's body changed under its own comment is still not seen here: that
/// needs the running rules compared statement by statement
/// (`programs/nft.rs`, listed in the round-3 fixes record).
pub fn chains_drift(ruleset: &nft::Ruleset, file: &str) -> Option<String> {
    let wanted = chains_in(file);
    let running: Vec<&nft::Chain> = ruleset.chains.iter().filter(|c| c.family == "inet" && c.table == TABLE.name).collect();
    if running.len() != wanted.len() {
        return Some(format!(
            "{} runs {} chains, but its file has {}: someone changed it by hand. Applying again puts the file's chains back.",
            TABLE.shown(),
            running.len(),
            wanted.len()
        ));
    }
    for FileChain { name, hook, policy, comments } in &wanted {
        let Some(chain) = running.iter().find(|c| &c.name == name) else {
            return Some(format!("{} has no chain {name}, but its file does. Applying again puts it back.", TABLE.shown()));
        };
        if &chain.hook != hook || &chain.policy != policy {
            return Some(format!(
                "The chain {name} of {} runs with policy {}, but its file says {}: someone changed it by hand. Applying again puts the file's back.",
                TABLE.shown(),
                chain.policy.as_deref().unwrap_or("none"),
                policy.as_deref().unwrap_or("none")
            ));
        }
        let mut have: Vec<String> =
            ruleset.rules_of("inet", TABLE.name).filter(|r| &r.chain == name).filter_map(|r| r.comment.clone()).collect();
        let mut want = comments.clone();
        have.sort();
        want.sort();
        if have != want {
            return Some(format!(
                "The chain {name} of {} holds other rules than its file: someone changed it by hand. Applying again puts the file's back.",
                TABLE.shown()
            ));
        }
    }
    None
}

/// One chain as a table file writes it.
struct FileChain {
    name: String,
    hook: Option<String>,
    policy: Option<String>,
    /// Its rules' comments, in order.
    comments: Vec<String>,
}

/// The chains a table file writes: `chain input {`, its
/// `type filter hook input priority filter; policy drop;` line, its rules.
/// A set's block is the table's, wherever it stands: its `type ipv4_addr`
/// is never read as a chain's (K-50).
fn chains_in(file: &str) -> Vec<FileChain> {
    let mut chains: Vec<FileChain> = Vec::new();
    let mut in_chain = false;
    for line in file.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix("chain ").and_then(|rest| rest.strip_suffix(" {")) {
            chains.push(FileChain { name: name.to_string(), hook: None, policy: None, comments: Vec::new() });
            in_chain = true;
        } else if line.starts_with("set ") || line.starts_with("map ") {
            in_chain = false;
        } else if let Some(chain) = chains.last_mut().filter(|_| in_chain) {
            if let Some(head) = line.strip_prefix("type ") {
                chain.hook = head.split(" hook ").nth(1).and_then(|h| h.split_whitespace().next()).map(String::from);
                chain.policy = head.split("policy ").nth(1).map(|p| p.trim_end_matches(';').trim().to_string());
            } else {
                chain.comments.extend(nft::comments_in(line));
            }
        }
    }
    chains
}

/// The table facts with the first guard taken for what it is: the table
/// runs, but it is the install's, not the gatekeeper's kept rules, so it
/// has no file of the gatekeeper's and has not drifted. Without this the
/// table would read as "loaded without its file" and nothing could be
/// planned (`nft::cannot_undo`).
fn first_guard_facts(mut facts: Facts) -> Facts {
    if facts.ruleset.as_ref().is_some_and(is_first_guard) && facts.file.is_none() {
        facts.loaded = nft::Loaded::Absent;
        facts.drift = None;
    }
    facts
}

/// The step that takes the first guard down when the owner turns the
/// gatekeeper off; undo puts it back.
fn remove_first_guard() -> wick_core::Step {
    wick_core::Step::new("Remove wick's first guard (the firewall the router booted with)")
        .run(Command::program("nft", &["destroy", "table", "inet", TABLE.name]))
        .undo(load_first_guard())
        .notice(OFF_NOTICE)
}

/// When the first guard runs, undoing the load puts the first guard back,
/// never no table at all.
fn undo_to_the_first_guard(steps: &mut [wick_core::Step]) {
    let loads = |c: &Command| matches!(c, Command::Run { program, args, .. } if program == "nft" && *args == ["-f", TABLE.file]);
    for step in steps.iter_mut().filter(|s| s.commands.iter().any(loads)) {
        step.undo = vec![load_first_guard()];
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
fn download(s: &Settings, feed: &rules::Feed, pin: String) -> wick_core::Step {
    let bytes = (s.tuning.get(&LIST_KIB) * 1024).to_string();
    let seconds = s.tuning.get(&LIST_SECONDS).to_string();
    let path = feed.download();
    let mut args: Vec<String> = FETCH.iter().map(|w| w.to_string()).collect();
    args.extend(
        [
            "--resolve",
            &pin,
            "--create-dirs",
            "--max-filesize",
            &bytes,
            "--max-time",
            &seconds,
            "--output",
            &path,
            feed.url.to_string().as_str(),
        ]
        .map(String::from),
    );
    wick_core::Step::new(format!("Download the address list {} (it is used with the next Apply)", feed.name))
        .run(wick_core::Command::program_with("curl", args))
        .undo(wick_core::Command::remove_file(&path))
        .notice(format!("The router downloads the list from {}; that site learns the router's internet address. The rules change only with the next Apply, after every line is checked.", feed.url.host()))
}

/// Each downloaded list's site, once.
fn list_sites(s: &Settings) -> Vec<String> {
    let mut hosts: Vec<String> = s.all_feeds().iter().map(|f| f.url.host().to_string()).collect();
    hosts.sort();
    hosts.dedup();
    hosts
}

/// curl's `--resolve` pin for a list's download: the address its site's
/// name had at the last look, once every answer was checked against the
/// places near the router ([`fetch_pin::Near`], A200).
fn list_pin(seen: &Seen, feed: &rules::Feed) -> Result<String, Refused> {
    let host = feed.url.host();
    let answers = seen.list_sites.iter().find(|(h, _)| h == host).map(|(_, a)| a.as_slice()).unwrap_or_default();
    let (router, networks) = (fetch_pin::addresses_of(&seen.interfaces), fetch_pin::networks_of(&seen.interfaces));
    Near { router: &router, networks: &networks, public: &[] }.pin(host, fetch_pin::HTTPS_PORT, answers, |_| true)
}

/// A list whose site points near the router is refused (K-108): the
/// router would fetch it from itself or a device at home. So is a site
/// not written in small letters: the pin names it as written.
fn list_site_problems(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    for feed in s.all_feeds() {
        let host = feed.url.host();
        let says = if host != host.to_ascii_lowercase() {
            format!("Write the site of the list {} in small letters ({host}): the router checks and pins the name as written.", feed.name)
        } else if let Err(Refused::Near { address, why }) = list_pin(seen, &feed) {
            format!("{host} points at {address} ({why}): address lists are downloaded from the internet only, never from the router or a device at home.")
        } else {
            continue;
        };
        problems.push(if s.feeds.contains(&feed) { Problem::about("feeds", says) } else { Problem::general(says) });
    }
    problems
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
    /// out), and the networks behind a home device that the owner's roads
    /// name (NET-24): the only sources home devices may send to the
    /// internet from.
    home_v4: Vec<Cidr>,
    home_v6: Vec<Cidr>,
    admin_doors: &'a [u16],
    wireguard: &'a [WireGuardDoor],
    /// Every connection in a zone but the uplink: where the inside starts.
    inside: Vec<IfName>,
    /// Where door forwarding may send a knock from the uplink: home, guest
    /// and the owner's zones; never the tunnel or containers, so another
    /// program's address rewriting (Docker's published ports) does not open
    /// a way in (round-3 judging WB3-09).
    door_targets: Vec<IfName>,
    /// The networks on those connections: traffic for them is never marked
    /// for another road.
    inside_v4: Vec<Cidr>,
    inside_v6: Vec<Cidr>,
    /// Every address list with what it holds now.
    lists: Vec<(Label, Vec<Cidr>)>,
    /// The router's own IPv4 addresses on the home, guest and owner's
    /// connections: a question asked of one of them, which the router then
    /// sent on, is the router's own business (the presets let it pass).
    own_v4: Vec<String>,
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
        let door_targets: Vec<IfName> = s.home.iter().chain(&s.guest).chain(s.zones.iter().flat_map(|z| &z.members)).cloned().collect();
        let door_target_names = names(&door_targets);
        let tailnet = inside.iter().any(|i| i.as_str().starts_with("tailscale"));
        // A network behind a home device is inside only because the
        // owner's road names it: it joins the home's own networks, never
        // any source (NET-24).
        let with_behind = |mut own: Vec<Cidr>, ipv6: bool| {
            let names: Vec<&str> = home_names.iter().map(String::as_str).collect();
            own.extend(firewall::networks_behind(&seen.routes, &names, ipv6).into_iter().filter(|n| !own.contains(n)).collect::<Vec<_>>());
            own
        };
        Machine {
            door_targets,
            uplink_networks: on(&uplink_names, "inet"),
            home_v4: with_behind(on(&home_names, "inet"), false),
            home_v6: with_behind(on(&home_names, "inet6"), true),
            uplinks,
            admin_doors: &seen.admin_doors,
            wireguard: &seen.wireguard,
            inside_v4: with_behind(with_the_tailnet(on(&inside_names, "inet"), tailnet, TAILNET_V4), false),
            inside_v6: with_behind(with_the_tailnet(on(&inside_names, "inet6"), tailnet, TAILNET_V6), true),
            own_v4: own_addresses(seen, &door_target_names, "inet"),
            inside,
            lists: rules::lists(s, seen),
        }
    }

    /// Does this list hold addresses of this family now?
    fn has(&self, list: &Label, ipv6: bool) -> bool {
        self.lists.iter().any(|(name, l)| name == list && l.iter().any(|c| c.address.is_ipv6() == ipv6))
    }
}

/// The router's own addresses of one family on these connections
/// (`10.77.0.1`), as written in `ip -j addr`.
fn own_addresses(seen: &Seen, names: &[String], family: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for interface in seen.interfaces.iter().filter(|i| names.contains(&i.ifname)) {
        for address in interface.addr_info.iter().filter(|a| a.family == family) {
            if address.local.parse::<std::net::IpAddr>().is_ok() && !out.contains(&address.local) {
                out.push(address.local.clone());
            }
        }
    }
    out
}

/// Tailscale's whole network (RFC 6598's shared space, and its IPv6
/// range): behind `tailscale0` are all the owner's tailnet devices, not
/// only the router's own address (round-3 judging NW3-18).
const TAILNET_V4: &str = "100.64.0.0/10";
const TAILNET_V6: &str = "fd7a:115c:a1e0::/48";

/// The inside networks, with Tailscale's whole range in place of the
/// router's own address in it, when a Tailscale connection is inside.
fn with_the_tailnet(mut networks: Vec<Cidr>, tailnet: bool, range: &str) -> Vec<Cidr> {
    let Some(range) = Cidr::parse(range).filter(|_| tailnet) else { return networks };
    networks.retain(|n| !range.contains(n.address));
    networks.push(range);
    networks
}

/// The inside of `table inet wick_gatekeeper`: the input, forward, output
/// and prerouting chains for these settings and what the machine shows now.
pub fn body(s: &Settings, seen: &Seen) -> String {
    let facts = Machine::of(s, seen);
    let mut text = sender_sets(s);
    text.push_str(&sets(&facts));
    text.push_str(&input(s, &facts).text());
    text.push_str(&forward(s, &facts).text());
    if let Some(chain) = output(s, &facts) {
        text.push_str(&chain.text());
    }
    if let Some(chain) = prerouting(s) {
        text.push_str(&chain.text());
    }
    if let Some(chain) = marks(s, &facts) {
        text.push_str(&chain.text());
    }
    text
}

/// The sets that count each sender on its own, one per family:
///
/// - `syn_senders_*`: the SYN-flood shield, so one sender past the limit is
///   slowed, not everyone (networking NET-11). `timeout` forgets a quiet
///   sender.
/// - `home_connections_*`: how many connections each home device holds open
///   to the router (`ct count`, architecture O16). Elements whose count
///   falls to nothing are removed by the kernel, so no timeout.
///
/// `dynamic` lets a rule add elements; `size` bounds each set (nft(8),
/// "Sets" and "Set statement"; the nftables wiki, "Meters" and
/// "Connlimits").
fn sender_sets(s: &Settings) -> String {
    let (size, seconds) = (s.tuning.get(&SYN_SENDERS), s.tuning.get(&SYN_SENDER_SECONDS));
    let mut text = String::new();
    for (family, kind) in [("v4", "ipv4_addr"), ("v6", "ipv6_addr")] {
        text.push_str(&format!(
            "\tset {FLOOD_SENDERS}_{family} {{\n\t\ttype {kind}\n\t\tflags dynamic, timeout\n\t\ttimeout {seconds}s\n\t\tsize {size}\n\t}}\n"
        ));
        text.push_str(&format!("\tset {HOME_SENDERS}_{family} {{\n\t\ttype {kind}\n\t\tflags dynamic\n\t\tsize {size}\n\t}}\n"));
    }
    text
}

/// One IPv6 sender for the flood limit is its whole /64, the mask that
/// keeps an address's first 64 bits (NET-27). An interface identifier is
/// 64 bits (RFC 4291 section 2.5.1, the /64 boundary of RFC 7421), and one
/// host may send from any address of its /64 (temporary addresses, RFC
/// 8981; a site gets a /48 or /56, RFC 6177): keyed on the address, each
/// new one would get a fresh bucket. nft(8) writes the key as `ip6 saddr
/// and <mask>` (binary operations, "Set statement"); the nftables wiki's
/// "Meters" page keys an IPv6 meter the same way.
const IPV6_SENDER_MASK: &str = "ffff:ffff:ffff:ffff::";

/// The name both flood sets start with: `syn_senders_v4`, `syn_senders_v6`.
const FLOOD_SENDERS: &str = "syn_senders";

/// The name both sets of home devices' open connections start with.
const HOME_SENDERS: &str = "home_connections";

/// Each home device may hold at most so many TCP connections to the router
/// itself; a new one past that is refused with a reset at once (architecture
/// O16). Traffic passing through to the internet is in the forward chain
/// and not counted.
fn home_connection_limit(c: &mut NewChain, s: &Settings, home: &str) {
    let most = s.tuning.get(&HOME_CONNECTIONS);
    for (family, nfproto, address, words) in [("v4", "ipv4", "ip saddr", "IPv4"), ("v6", "ipv6", "ip6 saddr", "IPv6")] {
        c.rule(
            &format!(
                "iifname {home} meta nfproto {nfproto} meta l4proto tcp ct state new add @{HOME_SENDERS}_{family} {{ {address} ct count over {most} }} reject with tcp reset"
            ),
            &format!("one home device may hold at most {most} connections to the router ({words})"),
        );
    }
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
        // Both families from one line each (NW3-08); a "to" never names a
        // device (the check refuses it).
        Endpoint::Device(mac) if from => vec![(None, format!("ether saddr {mac}"))],
        Endpoint::Device(_) => Vec::new(),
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

/// Address lists turned away through the uplink, both ways: the owner's
/// and the known lists that are on. Each rule counts what it turns away.
fn blocked(c: &mut NewChain, s: &Settings, facts: &Machine, uplink: &str, both_ways: bool) {
    for list in &s.turned_away_lists() {
        for ipv6 in [false, true].into_iter().filter(|v6| facts.has(list, *v6)) {
            let (ip, set) = (if ipv6 { "ip6" } else { "ip" }, rules::set_name(list, ipv6));
            c.rule(&format!("iifname {uplink} {ip} saddr @{set} counter drop"), &format!("the list {list} is turned away"));
            if both_ways {
                c.rule(&format!("oifname {uplink} {ip} daddr @{set} counter drop"), &format!("nothing is sent to the list {list}"));
            }
        }
    }
}

/// The rules of the presets that are on, for one direction, in one chain:
/// [`presets::Toward::In`] rules match what arrives from the uplink and are
/// dropped without a word; [`presets::Toward::Out`] rules match what home
/// devices (home, guest and the owner's zones) send out through it and are
/// refused ("not allowed"), so a program fails at once. Each rule counts
/// what it turns away and says which preset it is (`preset <id>: ...`).
fn preset_rules(c: &mut NewChain, s: &Settings, facts: &Machine, uplink: &str, toward: presets::Toward) {
    let devices = (!facts.door_targets.is_empty()).then(|| nft_names(&facts.door_targets));
    for preset in s.presets_on() {
        for rule in preset.rules.iter().filter(|r| r.toward == toward) {
            let matched = presets::matches(rule);
            let why = format!("{}: {}", presets::tag(preset), matched);
            match toward {
                presets::Toward::In => c.rule(&format!("iifname {uplink} {matched} counter drop"), &why),
                presets::Toward::Out => {
                    let Some(devices) = &devices else { continue };
                    let asked = if rule.asked_of_router_passes && !facts.own_v4.is_empty() {
                        format!(" ct original ip daddr != {}", nft_list(facts.own_v4.clone()))
                    } else {
                        String::new()
                    };
                    c.rule(
                        &format!("iifname {devices} oifname {uplink} {matched}{asked} counter reject with icmpx admin-prohibited"),
                        &why,
                    );
                }
            }
        }
    }
}

/// The router's own traffic: nothing it sends goes to a turned-away list
/// through the uplink (round-3 judging NW3-19), as the lists' help says
/// ("either way"). Policy accept: only the lists are turned away. `None`
/// with no list to turn away.
fn output(s: &Settings, facts: &Machine) -> Option<NewChain> {
    let uplink = zone_match(s, facts, Zone::Uplink)?;
    let mut c = NewChain::new("output", "type filter hook output priority filter; policy accept");
    for list in &s.turned_away_lists() {
        for ipv6 in [false, true].into_iter().filter(|v6| facts.has(list, *v6)) {
            let (ip, set) = (if ipv6 { "ip6" } else { "ip" }, rules::set_name(list, ipv6));
            c.rule(
                &format!("oifname {uplink} {ip} daddr @{set} counter drop"),
                &format!("the router itself sends nothing to the list {list}"),
            );
        }
    }
    (!c.is_empty()).then_some(c)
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
        dhcp_replies(&mut c, uplink);
        not_from_the_internet(&mut c, facts, uplink);
        preset_rules(&mut c, s, facts, uplink, presets::Toward::In);
    }
    if let Some(home) = zone_match(s, facts, Zone::Home) {
        home_connection_limit(&mut c, s, &home);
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

/// More IPv6 ranges RFC 6092 REC-3 says never come from the internet, on
/// top of the shared list ([`NEVER_FROM_THE_INTERNET_V6`]) (round-3 judging
/// NW3-13).
const ALSO_NEVER_FROM_THE_INTERNET_V6: &[(&str, &str)] = &[
    ("::/96", "IPv4-compatible addresses, retired (RFC 4291)"),
    ("2001:db8::/32", "documentation only (RFC 3849)"),
    ("2001:10::/28", "ORCHID, retired (RFC 4843)"),
    ("fec0::/10", "site-local, retired (RFC 3879)"),
];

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
    let mut never: Vec<String> =
        NEVER_FROM_THE_INTERNET_V6.iter().chain(ALSO_NEVER_FROM_THE_INTERNET_V6).map(|(range, _)| range.to_string()).collect();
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

/// DHCP replies that give the router its own address. They come before the
/// bogon drop (NET-1): a server on a private network that is not the
/// uplink's own listed network (a hotel, a carrier-grade NAT) would
/// otherwise never get the router a lease. Narrow: only the DHCP ports.
fn dhcp_replies(c: &mut NewChain, uplink: &str) {
    c.rule(&format!("iifname {uplink} udp sport 67 udp dport 68 accept"), "DHCP replies that give the router its own address");
    c.rule(&format!("iifname {uplink} ip6 saddr fe80::/10 udp sport 547 udp dport 546 accept"), "DHCPv6 replies for the router itself");
}

/// What the uplink may still bring in: the router's own needs, then the
/// doors the owner opened, then "closed" or silence.
fn uplink_input(c: &mut NewChain, s: &Settings, uplink: &str, wireguard: &[WireGuardDoor]) {
    let rate = s.tuning.get(&ICMP_RATE);
    // Counted per sender (NET-11): one shared count let a single sender
    // past the limit turn away every other new connection. SYN cookies
    // (hardening.rs) still meet a flood from many senders (RFC 4987, 3.6).
    let (syn_rate, syn_burst) = (s.tuning.get(&SYN_RATE), s.tuning.get(&SYN_BURST));
    // The family is matched first, so the sender's address is read from the
    // right header in this inet table. An IPv6 sender is its /64 (NET-27).
    let v6_sender = format!("ip6 saddr and {IPV6_SENDER_MASK}");
    for (family, nfproto, address, words) in [("v4", "ipv4", "ip saddr", "IPv4"), ("v6", "ipv6", v6_sender.as_str(), "IPv6")] {
        c.rule(
            &format!(
                "iifname {uplink} meta nfproto {nfproto} tcp flags & (fin | syn | rst | ack) == syn update @{FLOOD_SENDERS}_{family} {{ {address} limit rate over {syn_rate}/second burst {syn_burst} packets }} drop"
            ),
            &format!("slow down a flood of new connections from one sender ({words})"),
        );
    }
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
        c.rule(
            &format!("iifname {uplink} {} accept", door.protocol.nft_dport(door.ports)),
            &format!("{}: {}", firewall::OPENED_DOOR, door.line()),
        );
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
                "home devices send out only from a home address or a network a road names behind one (BCP 38, RFC 6092 REC-5)",
            );
        }
        // No literal prefix: the ISP can rotate it, and a baked-in one would
        // drop home IPv6 until the next Apply. The kernel's routes follow the
        // delegated prefix, so ask them: the source must route back to the
        // interface the packet came in on (strict reverse path, BCP 38).
        c.rule(
            &format!("iifname {home} oifname {uplink} meta nfproto ipv6 fib saddr . iif oif missing drop"),
            "home devices send IPv6 out only from an address home routes back to, whatever prefix the uplink hands out now (RFC 6092 REC-5)",
        );
        not_from_the_internet(&mut c, facts, uplink);
    }
    for rule in &s.forward_rules {
        forward_rule(&mut c, s, facts, rule);
    }
    // The presets come after the owner's own rules (one device can be let
    // through) and before door forwarding and the zones.
    if let Some(uplink) = &uplink {
        preset_rules(&mut c, s, facts, uplink, presets::Toward::In);
        preset_rules(&mut c, s, facts, uplink, presets::Toward::Out);
    }
    if let (Some(uplink), false) = (&uplink, facts.door_targets.is_empty()) {
        c.rule(
            &format!("iifname {uplink} oifname {} ct status dnat accept", nft_names(&facts.door_targets)),
            "knocks from the uplink that door forwarding sent to a device inside",
        );
    }
    c.rule(&format!("ct mark & {PINHOLE_MARK:#010x} == {PINHOLE_MARK:#010x} accept"), "IPv6 doors that door forwarding opened (pinholes)");
    if let (Some(uplink), Some(home), true) = (&uplink, zone_match(s, facts, Zone::Home), s.ipsec_to_home) {
        c.rule(
            &format!("iifname {uplink} oifname {home} meta l4proto {{ esp, ah }} meta nfproto ipv6 accept"),
            "IPsec (ESP and AH) to home devices' IPv6 addresses (RFC 6092 REC-21, REC-22)",
        );
        c.rule(
            &format!("iifname {uplink} oifname {home} meta nfproto ipv6 udp dport {{ 500, 4500 }} accept"),
            "IPsec key exchange (IKE, UDP 500 and 4500) to home devices' IPv6 addresses (RFC 6092 REC-24)",
        );
    }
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
    use super::super::concept as this_job;
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::test_board::{adopted, Board};
    use crate::simulated::Simulated;
    use wick_core::{Command, Impact, Proposal};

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

    /// The board after a boot with the first guard loaded (synthetic: the
    /// recorded ruleset plus the first guard's table, chains and rules, one
    /// rule per comment, as `nft -j list ruleset` shows them).
    fn with_first_guard() -> Board {
        running(Board::recorded(), FIRST_GUARD)
    }

    /// The board's ruleset with this table file loaded too (synthetic).
    fn running(board: Board, file: &str) -> Board {
        let file = file.to_string();
        board.changing(nft::ruleset(), move |text| {
            let mut root: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
            if let Some(items) = root.get_mut("nftables").and_then(serde_json::Value::as_array_mut) {
                items.extend(running_items(&file));
            }
            root.to_string()
        })
    }

    /// The gatekeeper's table as `nft -j list ruleset` shows it once this
    /// file is loaded (synthetic): the table, each chain with its hook and
    /// policy, each rule in its chain with its comment.
    fn running_items(file: &str) -> Vec<serde_json::Value> {
        let mut items = vec![serde_json::json!({ "table": { "family": "inet", "name": TABLE.name } })];
        let mut chain = String::new();
        for line in file.lines().map(str::trim) {
            if let Some(name) = line.strip_prefix("chain ").and_then(|r| r.strip_suffix(" {")) {
                chain = name.to_string();
            } else if let Some(head) = line.strip_prefix("type ").filter(|_| !chain.is_empty()) {
                // A set's `type ipv4_addr` comes before the first chain.
                let hook = head.split(" hook ").nth(1).and_then(|h| h.split_whitespace().next()).unwrap_or_default();
                let policy = head.split("policy ").nth(1).map(|p| p.trim_end_matches(';').trim()).unwrap_or_default();
                items.push(serde_json::json!({ "chain": { "family": "inet", "table": TABLE.name, "name": chain, "type": "filter", "hook": hook, "prio": 0, "policy": policy } }));
            } else if let Some(comment) = nft::comments_in(line).first() {
                items.push(serde_json::json!({ "rule": { "family": "inet", "table": TABLE.name, "chain": chain, "expr": [], "comment": comment } }));
            }
        }
        items
    }

    #[test]
    fn a_chain_policy_or_a_rule_moved_by_hand_is_drift_even_with_the_same_comments() {
        let file = "table inet wick_gatekeeper {\n\tchain input {\n\t\ttype filter hook input priority filter; policy drop;\n\t\tiifname \"lo\" accept comment \"a\"\n\t}\n\tchain forward {\n\t\ttype filter hook forward priority filter; policy drop;\n\t\tct state invalid drop comment \"b\"\n\t}\n}\n";
        let running = |input_policy: &str, a_in: &str| {
            let json = serde_json::json!({ "nftables": [
                { "table": { "family": "inet", "name": TABLE.name } },
                { "chain": { "family": "inet", "table": TABLE.name, "name": "input", "type": "filter", "hook": "input", "prio": 0, "policy": input_policy } },
                { "chain": { "family": "inet", "table": TABLE.name, "name": "forward", "type": "filter", "hook": "forward", "prio": 0, "policy": "drop" } },
                { "rule": { "family": "inet", "table": TABLE.name, "chain": a_in, "expr": [], "comment": "a" } },
                { "rule": { "family": "inet", "table": TABLE.name, "chain": "forward", "expr": [], "comment": "b" } },
            ]});
            nft::parse_ruleset(&json.to_string()).unwrap_or_default()
        };
        assert_eq!(chains_drift(&running("drop", "input"), file), None, "as kept");
        assert!(chains_drift(&running("accept", "input"), file).is_some_and(|d| d.contains("policy accept")), "policy typed in by hand");
        assert!(chains_drift(&running("drop", "forward"), file).is_some(), "a rule moved to another chain");
        assert_eq!(nft::drift(&running("accept", "input"), &TABLE, Some(file)), None, "the shared check sees comments only");
    }

    #[test]
    fn the_first_guard_is_seen_as_wicks_guard_so_the_settings_start_on() {
        let concept = with_first_guard().adopted(this_job());
        assert!(concept.settings().contains("\"on\": true"), "{}", concept.settings());
        let page = concept.page().labels().join("\n");
        assert!(page.contains("wick's first guard runs"), "{page}");
        assert!(!page.contains("changed by hand"), "the first guard is not drift: {page}");
        let mut ruleset = String::new();
        if let Answer::Text(text) = with_first_guard().look(&WAY, &nft::ruleset()) {
            ruleset = text;
        }
        let parsed = nft::parse_ruleset(&ruleset).unwrap_or_default();
        assert!(is_first_guard(&parsed) && crate::firewall::guards_inbound(&parsed), "the server's guard check counts it");
    }

    #[test]
    fn applying_over_the_first_guard_loads_the_gatekeepers_rules_and_undo_brings_the_first_guard_back() {
        let proposal = propose(&with_first_guard().adopted(this_job()), &[]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let steps = &proposal.plan().steps;
        let load = steps.iter().find(|s| s.says.contains("in place of the first guard")).unwrap_or_else(|| panic!("{steps:#?}"));
        assert_eq!(load.undo.iter().map(Command::shown).collect::<Vec<_>>(), ["nft -f /usr/lib/wick/first-guard.nft"]);
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn turning_the_gatekeeper_off_takes_the_first_guard_down_and_says_it_comes_back_at_boot() {
        let proposal = propose(&with_first_guard().adopted(this_job()), &[("on", "off")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let steps = &proposal.plan().steps;
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].commands[0].shown(), "nft destroy table inet wick_gatekeeper");
        assert_eq!(steps[0].undo[0].shown(), "nft -f /usr/lib/wick/first-guard.nft");
        let notice = steps[0].notice.clone().unwrap_or_default();
        assert!(notice.contains("without_wicks_firewall") && notice.contains("public IPv6"), "{notice}");
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn the_syn_flood_limit_counts_each_sender_on_its_own() {
        // NET-11: one shared count let one sender at 26 new connections a
        // second turn away every other new connection from the uplink.
        let text = file_of(&propose(&adopted(this_job()), &[("on", "on")]));
        for (family, kind, key) in [("v4", "ipv4_addr", "ip saddr"), ("v6", "ipv6_addr", "ip6 saddr and ffff:ffff:ffff:ffff::")] {
            assert!(
                text.contains(&format!(
                    "\tset syn_senders_{family} {{\n\t\ttype {kind}\n\t\tflags dynamic, timeout\n\t\ttimeout 60s\n\t\tsize 65535\n\t}}\n"
                )),
                "{text}"
            );
            assert!(
                text.contains(&format!("update @syn_senders_{family} {{ {key} limit rate over 25/second burst 50 packets }} drop comment")),
                "the limit is keyed on the sender: {text}"
            );
        }
        assert!(!text.contains("== syn limit rate over"), "no limit shared by every sender: {text}");
    }

    /// K-50: a set written after a chain is the table's, not the chain's:
    /// its `type ipv4_addr` line is not read as the chain's hook line.
    #[test]
    fn a_set_written_after_a_chain_is_not_read_as_the_chains_own() {
        let file = "table inet wick_gatekeeper {\n\tchain input {\n\t\ttype filter hook input priority filter; policy drop;\n\t\tiifname \"lo\" accept comment \"a\"\n\t}\n\tset late_v4 {\n\t\ttype ipv4_addr\n\t\tflags dynamic\n\t}\n}\n";
        let chains = chains_in(file);
        assert_eq!(chains.len(), 1);
        assert_eq!((chains[0].hook.as_deref(), chains[0].policy.as_deref()), (Some("input"), Some("drop")));
        assert_eq!(chains[0].comments, vec!["a".to_string()]);
    }

    #[test]
    fn one_home_device_may_hold_only_so_many_connections_to_the_router() {
        // O16: nothing limited how many connections one home device opened
        // to the router; each cost the web server an accept.
        let text = file_of(&propose(&adopted(this_job()), &[("on", "on")]));
        let input = text.split("chain input").nth(1).and_then(|rest| rest.split("chain forward").next()).unwrap_or_default();
        for (family, kind, key) in [("v4", "ipv4_addr", "ip saddr"), ("v6", "ipv6_addr", "ip6 saddr")] {
            assert!(
                text.contains(&format!("\tset home_connections_{family} {{\n\t\ttype {kind}\n\t\tflags dynamic\n\t\tsize 65535\n\t}}\n")),
                "{text}"
            );
            let limit = format!(
                "iifname \"br-wick\" meta nfproto ip{} meta l4proto tcp ct state new add @home_connections_{family} {{ {key} ct count over 256 }} reject with tcp reset",
                if family == "v4" { "v4" } else { "v6" }
            );
            let at = input.find(&limit).unwrap_or_else(|| panic!("missing: {limit}\n{input}"));
            assert!(at < input.find("iifname \"br-wick\" accept").unwrap_or(0), "counted before home is let in");
        }
        let fewer = file_of(&propose(&adopted(this_job()), &[("on", "on"), ("most_connections_per_home_device", "64")]));
        assert!(fewer.contains("ct count over 64 }"), "the limit is the owner's parameter");
    }

    #[test]
    fn the_board_adopts_the_gatekeeper_off_with_its_zones() {
        let concept = adopted(this_job());
        let settings = concept.settings();
        assert!(settings.contains("\"on\": false"), "{settings}");
        assert!(settings.contains("\"wlx020000000a90\"") && settings.contains("\"tailscale0\""));
    }

    #[test]
    fn turning_it_on_checks_a_scratch_copy_then_loads_the_table_and_is_high_impact() {
        let proposal = propose(&adopted(this_job()), &[("on", "on")]);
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
        let text = file_of(&propose(&adopted(this_job()), &[("on", "on")]));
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
            new_from_uplink.iter().all(|l| l.contains("icmpv6 type echo-request limit rate") || allowed_in_from_the_uplink(l)),
            "only IPv6 pings, IPsec to home IPv6 and doors door forwarding opened pass: {new_from_uplink:?}"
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
        let text = file_of(&propose(&adopted(this_job()), &[("on", "on")]));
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
        assert!(
            new_in.iter().all(|l| l.contains("icmpv6 type echo-request") || allowed_in_from_the_uplink(l)),
            "nothing new but IPv6 pings, IPsec to home IPv6 and forwarded doors: {new_in:?}"
        );
    }

    /// What may come in new from the uplink and pass through besides pings:
    /// a door door forwarding opened (address rewritten, to the inside
    /// only), and IPsec to home devices' IPv6 addresses (RFC 6092).
    fn allowed_in_from_the_uplink(line: &str) -> bool {
        line.contains("oifname \"br-wick\" ct status dnat accept")
            || (line.contains("meta nfproto ipv6") && (line.contains("{ esp, ah }") || line.contains("udp dport { 500, 4500 }")))
    }

    #[test]
    fn only_door_forwarding_from_the_uplink_to_the_inside_passes_as_rewritten() {
        let text = file_of(&propose(&adopted(this_job()), &[("on", "on")]));
        let dnat: Vec<&str> = text.lines().filter(|l| l.contains("ct status dnat")).collect();
        assert_eq!(dnat.len(), 1, "{dnat:?}");
        assert!(dnat[0].contains("iifname \"wlx020000000a90\" oifname \"br-wick\" ct status dnat accept"), "{dnat:?}");
        assert!(
            !dnat[0].contains("docker0") && !dnat[0].contains("tailscale0"),
            "not containers' published doors, not the tunnel (WB3-09)"
        );
    }

    #[test]
    fn ipsec_reaches_home_ipv6_by_default_and_the_owner_can_turn_it_off() {
        let on = file_of(&propose(&adopted(this_job()), &[("on", "on")]));
        assert!(on.contains("meta l4proto { esp, ah } meta nfproto ipv6 accept") && on.contains("udp dport { 500, 4500 } accept"), "{on}");
        let off = file_of(&propose(&adopted(this_job()), &[("on", "on"), ("ipsec_to_home", "off")]));
        assert!(!off.contains("esp, ah") && !off.contains("500, 4500"), "{off}");
    }

    #[test]
    fn a_turned_away_list_also_stops_what_the_router_itself_sends() {
        let text =
            file_of(&propose(&adopted(this_job()), &[("on", "on"), ("address_lists", "bad 203.0.113.0/24"), ("blocked_lists", "bad")]));
        let output = text.split("chain output").nth(1).unwrap_or_default();
        assert!(output.contains("policy accept;"), "{text}");
        assert!(output.contains("oifname \"wlx020000000a90\" ip daddr @list_bad_v4 counter drop"), "{text}");
        let none = file_of(&propose(&adopted(this_job()), &[("on", "on")]));
        assert!(!none.contains("chain output"), "no list, no output chain");
    }

    /// The tunnel job's WireGuard profile, as NetworkManager lists it
    /// (synthetic: the board has no WireGuard profile yet).
    fn with_wireguard_concept() -> Concept {
        let profile = "wick-wg0:6f1c9b2e-0000-4000-8000-000000000001:wireguard:wg0:yes:/etc/NetworkManager/system-connections/wick-wg0.nmconnection\n";
        Board::recorded()
            .changing(nmcli::list(), move |text| format!("{text}{profile}"))
            .answer(
                nmcli::show(nmcli::WIREGUARD_FIELDS, "wick-wg0"),
                "connection.id:wick-wg0\nconnection.interface-name:wg0\nwireguard.listen-port:51820\n",
            )
            .adopted(this_job())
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
    fn with_spare_uplink() -> Board {
        let spare = r#"{"dst":"default","gateway":"198.51.100.1","dev":"end0","protocol":"dhcp","metric":200,"flags":[]},"#;
        Board::recorded().listing_first(ip::routes_v4(), spare)
    }

    #[test]
    fn a_spare_uplink_with_a_road_out_is_in_the_uplink_zone_so_failover_is_not_dropped() {
        let concept = with_spare_uplink().adopted(this_job());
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
        let text = file_of(&propose(&adopted(this_job()), &[("on", "on")]));
        assert!(text.contains(
            "iifname \"wlx020000000a90\" ip saddr { 0.0.0.0/8, 10.0.0.0/8, 100.64.0.0/10, 127.0.0.0/8, 169.254.0.0/16, 172.16.0.0/12, 192.168.0.0/16, 224.0.0.0/4, 240.0.0.0/4 } ip saddr != 192.168.8.0/22 meta l4proto != icmp drop"
        ), "{text}");
        assert!(text.contains(
            "iifname \"wlx020000000a90\" ip6 saddr { ::1/128, ::ffff:0:0/96, fc00::/7, ff00::/8, ::/96, 2001:db8::/32, 2001:10::/28, fec0::/10 } drop"
        ), "RFC 6092 REC-3 in full (NW3-13): {text}");
        let replies = text.find("ct state { established, related } accept").unwrap_or(usize::MAX);
        assert!(replies < text.find("ip saddr { 0.0.0.0/8").unwrap_or(0), "a reply from a private name server is still a reply");
    }

    /// NET-1: a DHCP offer from a private server outside the uplink's listed
    /// networks must not meet the bogon drop first.
    #[test]
    fn dhcp_replies_on_the_uplink_are_accepted_before_the_bogon_drop() {
        let text = file_of(&propose(&adopted(this_job()), &[("on", "on")]));
        let input = text.split("chain input").nth(1).unwrap_or_default().split("chain forward").next().unwrap_or_default();
        let bogon = input.find("ip saddr { 0.0.0.0/8").unwrap_or(0);
        let v4 = input.find("udp sport 67 udp dport 68 accept").unwrap_or(usize::MAX);
        let v6 = input.find("udp sport 547 udp dport 546 accept").unwrap_or(usize::MAX);
        assert!(bogon > 0 && v4 < bogon && v6 < bogon, "DHCPv4 {v4} and DHCPv6 {v6} before the bogon drop {bogon}:\n{input}");
    }

    /// NET-2: no literal home prefix in the forward chain; the check asks
    /// the routes, so a rotated prefix keeps working without an Apply.
    #[test]
    fn home_ipv6_out_is_checked_by_route_not_by_a_prefix_written_into_the_rules() {
        let text = file_of(&propose(&adopted(this_job()), &[("on", "on")]));
        let forward = text.split("chain forward").nth(1).unwrap_or_default();
        assert!(forward.contains("meta nfproto ipv6 fib saddr . iif oif missing drop"), "{forward}");
        assert!(!forward.contains("ip6 saddr !="), "no baked prefix: {forward}");
    }

    #[test]
    fn home_devices_send_out_only_from_home_addresses_and_unique_local_ipv6_never_crosses() {
        let text = file_of(&propose(&adopted(this_job()), &[("on", "on")]));
        let forward = text.split("chain forward").nth(1).unwrap_or_default();
        for expected in [
            "iifname \"br-wick\" oifname \"wlx020000000a90\" ip saddr != 10.77.0.0/24 drop",
            "iifname \"br-wick\" oifname \"wlx020000000a90\" meta nfproto ipv6 fib saddr . iif oif missing drop",
            "oifname \"wlx020000000a90\" ip6 saddr fc00::/7 drop",
            "oifname \"wlx020000000a90\" ip6 daddr fc00::/7 drop",
            "iifname \"wlx020000000a90\" ip6 saddr fc00::/7 drop",
        ] {
            assert!(forward.contains(expected), "missing: {expected}\n{forward}");
        }
        let accept_home = forward.find("iifname \"br-wick\" oifname \"wlx020000000a90\" accept").unwrap_or(0);
        assert!(forward.find("ip saddr != 10.77.0.0/24 drop").unwrap_or(usize::MAX) < accept_home, "the check comes first");
    }

    /// The board with roads to networks behind home devices (synthetic):
    /// one the owner added on the Road map (`proto static`), one DHCP
    /// made, one too wide to be anything but a road to the internet, one in
    /// a table of its own, one through the uplink, and an IPv6 one.
    fn with_roads_behind_home() -> Board {
        Board::recorded()
            .listing_first(
                ip::routes_v4(),
                r#"{"dst":"192.168.50.0/24","gateway":"10.77.0.20","dev":"br-wick","protocol":"static","flags":[]},
                {"dst":"192.168.60.0/24","gateway":"10.77.0.21","dev":"br-wick","protocol":"dhcp","flags":[]},
                {"dst":"0.0.0.0/1","gateway":"10.77.0.20","dev":"br-wick","protocol":"static","flags":[]},
                {"dst":"192.168.70.0/24","gateway":"10.77.0.22","dev":"br-wick","protocol":"static","table":"100","flags":[]},
                {"dst":"203.0.113.0/24","gateway":"192.168.8.5","dev":"wlx020000000a90","protocol":"static","flags":[]},"#,
            )
            .listing_first(
                ip::routes_v6(),
                r#"{"dst":"3fff:50::/48","gateway":"fe80::20","dev":"br-wick","protocol":"static","flags":[]},"#,
            )
    }

    /// NET-24: a network behind a home device reaches the internet only
    /// when the owner's road names it; any other source from home is still
    /// dropped (BCP 38), and the network is never taken for the internet.
    #[test]
    fn a_network_behind_a_home_device_that_a_road_names_may_go_out_and_no_other_source_may() {
        let concept = with_roads_behind_home().adopted(this_job());
        let text = file_of(&propose(&concept, &[("on", "on")]));
        let forward = text.split("chain forward").nth(1).unwrap_or_default();
        assert!(
            forward.contains("iifname \"br-wick\" oifname \"wlx020000000a90\" ip saddr != { 10.77.0.0/24, 192.168.50.0/24 } drop"),
            "only the owner's road joins the home's own network; 192.168.60.0/24 (DHCP's), 0.0.0.0/1, table 100's and the uplink's road stay out, so their sources are dropped:\n{forward}"
        );
        assert!(
            forward.contains("iifname \"br-wick\" oifname \"wlx020000000a90\" meta nfproto ipv6 fib saddr . iif oif missing drop"),
            "{forward}"
        );
        assert!(text.contains("3fff:50::/48 } drop"), "the network behind home never comes from the internet: {text}");
    }

    #[test]
    fn home_sources_are_checked_against_their_own_network_as_they_arrive() {
        let text = file_of(&propose(&adopted(this_job()), &[("on", "on")]));
        let prerouting = text.split("chain prerouting").nth(1).unwrap_or_default();
        assert!(prerouting.contains("type filter hook prerouting priority filter; policy accept;"));
        assert!(prerouting.contains("iifname \"br-wick\" ip saddr 0.0.0.0 accept"), "DHCP from devices without an address yet");
        assert!(prerouting.contains("iifname \"br-wick\" ip6 saddr :: accept"));
        assert!(prerouting.contains("iifname \"br-wick\" fib saddr . iif oif missing drop"));
    }

    #[test]
    fn ipv6_pings_to_home_devices_pass_rate_limited_only_while_pings_are_answered() {
        let ping = "iifname \"wlx020000000a90\" oifname \"br-wick\" icmpv6 type echo-request limit rate 1000/second accept";
        assert!(file_of(&propose(&adopted(this_job()), &[("on", "on")])).contains(ping));
        assert!(!file_of(&propose(&adopted(this_job()), &[("on", "on"), ("answer_pings", "off")])).contains(ping));
    }

    /// The board's kernel switches as `sysctl -n` would print them
    /// (synthetic: Ubuntu's defaults, which accept redirects).
    fn with_switches() -> Board {
        Board::recorded()
            .answer(hardening::read(), "1\n1\n1\n1\n1\n1\n0\n1\n0\n1\n2\n2\n")
            .answer(hardening::read_send_redirects("br-wick"), "1\n")
    }

    #[test]
    fn the_kernels_safety_switches_that_differ_are_set_and_kept_for_every_boot() {
        let board = with_switches();
        let concept = board.adopted(this_job());
        let proposal = propose(&concept, &[("on", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = proposal.plan().steps.last().cloned().unwrap_or_else(|| wick_core::Step::new("none"));
        let shown: Vec<String> = step.commands.iter().map(Command::short).collect();
        assert!(shown[0].starts_with(&format!("write {}", hardening::DROP_IN)), "{shown:?}");
        assert!(shown.contains(&"sysctl -w net.ipv4.conf.all.accept_redirects=0".to_string()), "{shown:?}");
        assert!(shown.contains(&"sysctl -w net.ipv4.conf.default.accept_source_route=0".to_string()));
        assert!(!shown.iter().any(|c| c.contains("rp_filter")), "already loose: left alone");
        assert!(shown.contains(&"sysctl -w net/ipv4/conf/br-wick/send_redirects=0".to_string()), "all=0 alone leaves it on (NET-10)");
        let undo: Vec<String> = step.undo.iter().map(Command::short).collect();
        assert!(undo.contains(&"sysctl -w net.ipv4.conf.all.accept_redirects=1".to_string()), "{undo:?}");
        assert!(undo.contains(&"sysctl -w net/ipv4/conf/br-wick/send_redirects=1".to_string()), "{undo:?}");
        assert_eq!(step.impact(), Impact::High);
        for command in proposal.plan().steps.iter().flat_map(|s| s.commands.iter().chain(&s.undo)) {
            assert!(board.run(&WAY, command).is_ok(), "declared: {}", command.short());
        }
    }

    #[test]
    fn without_readable_switches_the_table_still_loads_and_no_switch_is_changed() {
        let proposal = propose(&adopted(this_job()), &[("on", "on")]);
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

    /// The two guards are fixed files the install ships (the server keeps
    /// each equal to its copy in `server/systemd/`), so the main bridge's
    /// name is written in them; this ties every place they name it to the
    /// networks module, which owns that name (ARCH-1).
    #[test]
    fn both_guards_let_in_the_networks_modules_main_bridge_and_name_no_other() {
        let main = crate::networks::MAIN.bridge;
        for guard in [FIRST_GUARD, FALLBACK_GUARD] {
            let quoted = guard.matches(&format!("\"{main}\"")).count();
            assert!(quoted >= 2, "the input and forward chains let the main bridge in");
            assert_eq!(guard.matches("\"br-").count(), quoted, "no other bridge is named");
            assert!(guard.contains(&format!("the home bridge {main} and Tailscale")));
        }
    }

    /// AX6S-8: the guard names the board's home bridge, not always `br-wick`.
    #[test]
    fn the_first_guard_names_the_boards_home_bridge() {
        assert_eq!(WICKS_BRIDGE, "br-wick");
        assert!(
            FIRST_GUARD.contains("\"br-wick\"") && FALLBACK_GUARD.contains("\"br-wick\""),
            "the texts are written for wick's own bridge"
        );
        let ax6s = ["xiaomi,redmi-router-ax6s".to_string()];
        assert_eq!(home_bridge_of(&ax6s), "br-lan", "OpenWrt's netifd names the LAN bridge br-lan");
        assert_eq!(home_bridge_of(&["raspberrypi,4-model-b".to_string()]), "br-wick");
        assert_eq!(home_bridge_of(&[]), "br-wick", "a board not listed keeps wick's own");
        assert_eq!(first_guard("br-wick").as_deref(), Some(FIRST_GUARD));
        assert_eq!(fallback_guard("br-wick").as_deref(), Some(FALLBACK_GUARD));
        let lan = first_guard("br-lan").unwrap_or_default();
        assert!(lan.contains("iifname { \"br-lan\", \"tailscale0\" } accept") && lan.contains("iifname \"br-lan\" accept"));
        assert!(!lan.contains("br-wick"), "nothing of wick's bridge is left on a board without it");
        let fallback = fallback_guard("br-lan").unwrap_or_default();
        assert!(fallback.contains("iifname \"br-lan\" accept") && !fallback.contains("br-wick"));
        assert_eq!(nft::comments_in(&lan), nft::comments_in(FIRST_GUARD), "the same rules, one name changed");
        assert!(first_guard("br lan\" accept").is_none() && fallback_guard("").is_none(), "only an interface name goes into a rule");
        // The files the OpenWrt package ships beside the systemd ones.
        assert_eq!(include_str!("../../../../../server/systemd/first-guard-br-lan.nft"), lan);
        assert_eq!(include_str!("../../../../../server/systemd/first-guard-fallback-br-lan.nft"), fallback);
    }

    #[test]
    fn a_running_first_guard_is_known_by_whichever_bridge_it_was_written_for() {
        for text in [first_guard("br-lan").unwrap_or_default(), fallback_guard("br-lan").unwrap_or_default()] {
            let board = running(Board::recorded(), &text);
            let ruleset = match board.look(&WAY, &nft::ruleset()) {
                Answer::Text(text) => text,
                _ => String::new(),
            };
            let parsed = nft::parse_ruleset(&ruleset).unwrap_or_default();
            assert!(is_first_guard(&parsed), "the comments are the same for every bridge");
        }
    }

    #[test]
    fn the_first_guard_keeps_home_and_tailscale_in_and_everyone_else_out() {
        assert!(FIRST_GUARD.contains("table inet wick_gatekeeper\ndelete table inet wick_gatekeeper\ntable inet wick_gatekeeper {"));
        assert_eq!(FIRST_GUARD.matches("policy drop;").count(), 2, "input and forward drop what no rule takes");
        assert!(FIRST_GUARD.contains("iifname { \"br-wick\", \"tailscale0\" } accept"));
        assert!(FIRST_GUARD.contains("udp sport 67 udp dport 68 accept") && FIRST_GUARD.contains("packet-too-big"));
        assert!(FIRST_GUARD.contains("udp dport 41641 accept"), "Tailscale's own door, so the tunnel still reaches the router");
        let rules = FIRST_GUARD.lines().filter(|l| l.starts_with("\t\t") && !l.contains("type filter")).count();
        let comments = nft::comments_in(FIRST_GUARD);
        assert_eq!(comments.len(), rules, "every rule says why");
        assert!(comments.iter().all(|c| c.starts_with("first guard: ") && c.len() <= nft::LONGEST_COMMENT), "{comments:#?}");
        assert!(!FIRST_GUARD.contains("oifname"), "nothing new is forwarded to anyone but from home");
        assert!(!FIRST_GUARD.contains("tcp dport"), "no door is open to the uplink, SSH's included");
    }

    /// The fallback guard (integration of round 3): what must hold for the
    /// board to stay guarded and reachable over Tailscale when the first
    /// guard will not load.
    #[test]
    fn the_fallback_guard_is_smaller_and_still_keeps_home_and_tailscale_in_and_everyone_else_out() {
        let g = FALLBACK_GUARD;
        assert!(
            g.contains("table inet wick_gatekeeper\ndelete table inet wick_gatekeeper\ntable inet wick_gatekeeper {"),
            "one step, same table"
        );
        assert_eq!(g.matches("policy drop;").count(), 2, "input and forward drop every new knock from outside the home");
        for needed in [
            "iifname \"lo\" accept",
            "ct state { established, related } accept",
            "iifname \"br-wick\" accept",
            "iifname \"tailscale0\" accept",
            "udp dport 41641 accept",
            "udp sport 67 udp dport 68 accept",
            "udp sport 547 udp dport 546 accept",
            "packet-too-big",
            "nd-neighbor-solicit",
            "nd-router-advert",
        ] {
            assert!(g.contains(needed), "the fallback guard needs {needed}");
        }
        for plainest in ["limit rate", "hoplimit", "priority filter", "oifname", "tcp dport", "ip6 saddr"] {
            assert!(!g.contains(plainest), "the fallback guard keeps to the plainest rules: no {plainest}");
        }
        let rules = |text: &str| text.lines().filter(|l| l.starts_with("\t\t") && !l.contains("type filter")).count();
        assert!(rules(g) < rules(FIRST_GUARD), "even smaller than the first guard");
        let comments = nft::comments_in(g);
        assert_eq!(comments.len(), rules(g), "every rule says why");
        assert!(comments.iter().all(|c| c.starts_with("fallback guard: ") && c.len() <= nft::LONGEST_COMMENT), "{comments:#?}");
    }

    #[test]
    fn the_fallback_guard_is_seen_as_wicks_guard_and_its_page_says_the_first_guard_did_not_load() {
        let with_fallback = running(Board::recorded(), FALLBACK_GUARD);
        let mut ruleset = String::new();
        if let Answer::Text(text) = with_fallback.look(&WAY, &nft::ruleset()) {
            ruleset = text;
        }
        let parsed = nft::parse_ruleset(&ruleset).unwrap_or_default();
        assert!(is_fallback_guard(&parsed) && is_first_guard(&parsed), "the gatekeeper adopts it like the first guard");
        assert!(crate::firewall::guards_inbound(&parsed), "the server's guard check counts it");
        let concept = with_fallback.adopted(this_job());
        assert!(concept.settings().contains("\"on\": true"), "{}", concept.settings());
        let page = concept.page().labels().join("\n");
        assert!(page.contains("wick's fallback guard runs") && page.contains("journalctl -u wick-first-guard"), "{page}");
        let proposal = propose(&concept, &[]);
        assert!(proposal.is_ready(), "the gatekeeper's own rules can still be loaded in its place: {:?}", proposal.problems());
    }

    /// The board with Ubuntu's old advice in its boot file (synthetic).
    fn with_flushing_boot_file() -> Board {
        Board::recorded().file(nft::BOOT_FILE, format!("#!/usr/sbin/nft -f\nflush ruleset\n{}\n", nft::BOOT_LINE))
    }

    #[test]
    fn a_boot_file_that_flushes_every_table_and_includes_wicks_files_is_warned_about() {
        let concept = with_flushing_boot_file().adopted(this_job());
        let page = concept.page().labels().join("\n");
        assert!(page.contains("a reload of nftables.service later wipes NetworkManager's sharing table"), "{page}");
        assert!(adopted(this_job()).page().labels().join("\n").contains(
            "wick-first-guard.service loads wick's first guard, then wick-apply-kept.service loads this table from its kept file"
        ));
    }

    #[test]
    fn a_wireguard_interface_in_another_zone_is_a_problem() {
        let proposal = propose(&adopted(this_job()), &[("on", "on"), ("home", "br-wick wg0")]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("wg0 is a WireGuard tunnel")), "{:?}", proposal.problems());
    }

    #[test]
    fn a_door_opened_to_the_internet_is_one_more_rule_after_the_admin_doors() {
        let text = file_of(&propose(&adopted(this_job()), &[("on", "on"), ("open_doors", "tcp 443\nudp 51820")]));
        assert!(text.contains("iifname \"wlx020000000a90\" tcp dport 443 accept comment \"a door you opened: tcp 443\""));
        assert!(text.contains("udp dport 51820 accept"));
    }

    #[test]
    fn silence_instead_of_closed_is_one_drop() {
        let text = file_of(&propose(&adopted(this_job()), &[("on", "on"), ("knocks", "drop")]));
        assert!(text.contains("iifname \"wlx020000000a90\" drop comment \"strangers: no answer\""));
        assert!(!text.contains("port-unreachable"));
    }

    #[test]
    fn a_plan_that_would_shut_out_the_ssh_session_is_refused() {
        let proposal = propose(&adopted(this_job()), &[("on", "on"), ("tunnel", "")]);
        assert!(!proposal.is_ready());
        assert!(proposal.problems().iter().any(|p| p.says.contains("100.71.1.33 on door 22")));
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        assert!(propose(&adopted(this_job()), &[("on", "off")]).plan().is_empty(), "off and not loaded: nothing to do");
    }

    /// A board where the gatekeeper's table is loaded from its file
    /// (synthetic: the running table is described by hand from the file).
    fn running_board(file: &str) -> Board {
        running(Board::recorded().file(TABLE.file, file), file)
    }

    #[test]
    fn a_loaded_gatekeeper_is_adopted_on_and_planning_the_same_again_runs_nothing() {
        let file = file_of(&propose(&adopted(this_job()), &[("on", "on")]));
        let concept = running_board(&file).adopted(this_job());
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
        let no_root = Board::recorded()
            .answer_with(nft::ruleset(), Answer::Failed("`nft -j list ruleset` failed (exit 1): Operation not permitted".into()));
        let concept = no_root.adopted(this_job());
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
        let text = file_of(&propose(&adopted(this_job()), &[("on", "on"), ("mark_rules", "games home udp 3074 road 2")]));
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
            &adopted(this_job()),
            &[("on", "on"), ("mark_rules", "games home udp 3074-3076 road 2\ntv 10.77.0.50 any - road 1 only wg0")],
        ));
        let marks = text.split("chain marks").nth(1).unwrap_or_default();
        let inside = "{ 172.17.0.0/16, 172.19.0.0/16, 172.18.0.0/16, 10.77.0.0/24, 100.64.0.0/10 }";
        assert!(marks.contains(&format!(
            "iifname \"br-wick\" ip daddr != {inside} udp dport 3074-3076 meta mark set meta mark & 0xf8ffffff | 0x02000000 comment \"road 2 for games: udp 3074-3076\""
        )), "the router's own networks (home, tunnel, containers) are never marked away: {marks}");
        assert!(
            marks.contains("iifname \"br-wick\" ip6 daddr != fd7a:115c:a1e0::/48 udp dport 3074-3076 meta mark set"),
            "the whole tailnet, not the router's own address (NW3-18): {marks}"
        );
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

    /// NW3-08: a road for one device by its hardware address marks its
    /// IPv4 and its IPv6 alike, so its kill switch leaks over neither.
    #[test]
    fn a_road_for_a_device_by_its_hardware_address_marks_both_families() {
        let text = file_of(&propose(&adopted(this_job()), &[("on", "on"), ("mark_rules", "tv 02:00:00:00:00:0d any - road 1 only wg0")]));
        let marks = text.split("chain marks").nth(1).unwrap_or_default();
        let lines: Vec<&str> = marks.lines().filter(|l| l.contains("ether saddr 02:00:00:00:00:0d")).collect();
        assert_eq!(lines.len(), 2, "one line per family: {marks}");
        assert!(lines.iter().any(|l| l.contains(" ip daddr != ")) && lines.iter().any(|l| l.contains(" ip6 daddr != ")), "{lines:#?}");
        assert!(lines.iter().all(|l| l.contains("\"br-wick\"") && !l.contains("wlx020000000a90")), "only from inside: {lines:#?}");
        let forward = propose(&adopted(this_job()), &[("on", "on"), ("forward_rules", "x home 02:00:00:00:00:0d any - drop")]);
        let says: Vec<&str> = forward.problems().iter().map(|p| p.says.as_str()).collect();
        assert!(says.iter().any(|s| s.contains("never where it goes")), "{says:?}");
    }

    #[test]
    fn ipv6_doors_door_forwarding_opened_pass_by_their_connection_mark() {
        let text = file_of(&propose(&adopted(this_job()), &[("on", "on")]));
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
        let proposal = propose(&adopted(this_job()), &[("on", "on"), ("forward_rules", lines), ("log_drops", "on")]);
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
        let refused = propose(&adopted(this_job()), &[("on", "on"), ("forward_rules", "in-ssh uplink 10.77.0.20 tcp 22 accept")]);
        assert!(refused.problems().iter().any(|p| p.says.contains("never let it in")), "{:?}", refused.problems());
        let anywhere = propose(&adopted(this_job()), &[("on", "on"), ("forward_rules", "x any 10.77.0.20 tcp 22 accept")]);
        assert!(anywhere.problems().iter().any(|p| p.says.contains("never let it in")));
    }

    #[test]
    fn a_zone_of_the_owners_behaves_like_guests_and_never_reaches_the_admin_doors() {
        // Synthetic: a VLAN bridge br-iot with its own network.
        let extra =
            r#"{"ifindex":99,"ifname":"br-iot","flags":["UP"],"addr_info":[{"family":"inet","local":"10.78.0.1","prefixlen":24}]},"#;
        let concept = Board::recorded().listing_first(ip::addresses(), extra).adopted(this_job());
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
        let proposal = propose(&adopted(this_job()), &[("on", "on")]);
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
        let file: serde_json::Value = serde_json::from_str(&adopted(this_job()).settings()).unwrap_or_default();
        serde_json::from_value(file["settings"].clone()).unwrap_or_default()
    }

    #[test]
    fn an_isolated_zone_for_cameras_follows_the_guests_rules_and_reads_back_as_written() {
        let extra =
            r#"{"ifindex":99,"ifname":"br-cam","flags":["UP"],"addr_info":[{"family":"inet","local":"10.79.0.1","prefixlen":24}]},"#;
        let concept = Board::recorded().listing_first(ip::addresses(), extra).adopted(this_job());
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
        let proposal = propose(
            &adopted(this_job()),
            &[("on", "on"), ("address_lists", "bad 203.0.113.0/24 2001:db8:bad::/48"), ("blocked_lists", "bad")],
        );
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
        for expected in [
            "iifname \"wlx020000000a90\" ip saddr @list_bad_v4 counter drop",
            "oifname \"wlx020000000a90\" ip6 daddr @list_bad_v6 counter drop",
        ] {
            assert!(
                forward.find(expected).unwrap_or(usize::MAX) < forward.find("ct state { established, related }").unwrap_or(0),
                "{expected}"
            );
        }
        let mine = propose(&adopted(this_job()), &[("on", "on"), ("address_lists", "oops 10.77.0.0/16"), ("blocked_lists", "oops")]);
        assert!(
            mine.problems().iter().any(|p| p.says.contains("oops holds 10.77.0.0/24, the network of the router's own br-wick")),
            "{:?}",
            mine.problems()
        );
        let talking = propose(&adopted(this_job()), &[("on", "on"), ("address_lists", "ts 100.71.1.33"), ("blocked_lists", "ts")]);
        assert!(
            talking.problems().iter().any(|p| p.says.contains("someone talking to the router's door 22 right now")),
            "{:?}",
            talking.problems()
        );
    }

    /// The board with a downloaded list (synthetic content) or none.
    fn with_download(text: Option<&'static str>) -> Concept {
        let board = match text {
            Some(text) => Board::recorded().file("/var/lib/wick-gatekeeper/cn.download", text),
            None => Board::recorded(),
        };
        let board = resolves(board, "example.org", "192.0.2.10");
        let mut concept = board.adopted(this_job());
        let typed = [("on", "on"), ("feeds", "cn https://example.org/zones/cn.zone"), ("blocked_lists", "cn")];
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let first = concept.propose(&typed);
        let loaded = concept.load(first.settings());
        assert!(loaded.is_ok(), "{loaded:?} {:?}", first.problems());
        board.look_again(&mut concept);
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
            "curl --disable --proto =https --tlsv1.2 --fail --silent --show-error --resolve example.org:443:192.0.2.10 --create-dirs --max-filesize 1048576 --max-time 15 --output /var/lib/wick-gatekeeper/cn.download https://example.org/zones/cn.zone"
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

    /// resolvectl's answer for a name (synthetic), as the board prints it.
    fn resolves(board: Board, name: &str, address: &str) -> Board {
        board.answer(crate::programs::resolvectl::query(name), format!("{name}: {address}                      -- link: wlx020000000a90\n"))
    }

    /// K-108 (A200): a downloaded list is fetched only after its site's
    /// name was looked up, from an address on the internet, pinned with
    /// `--resolve`; a name that points near the router is refused at the
    /// field, and a name with no answer is said on the page.
    #[test]
    fn a_downloaded_list_is_fetched_only_from_an_address_on_the_internet_pinned_there() {
        let board = resolves(resolves(Board::recorded(), "example.org", "192.0.2.10"), "127.0.0.1.nip.io", "127.0.0.1");
        let listed = |line: &str| {
            let mut concept = board.adopted(this_job());
            let first = propose(&concept, &[("on", "on"), ("feeds", line), ("blocked_lists", "cn")]);
            let shown: Vec<String> = first.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::shown)).collect();
            assert!(!shown.iter().any(|c| c.starts_with("curl ")), "looked up before anything is fetched: {shown:?}");
            assert!(concept.load(first.settings()).is_ok(), "{:?}", first.problems());
            board.look_again(&mut concept);
            concept
        };
        let fetch = propose(&listed("cn https://example.org/zones/cn.zone"), &[]);
        let curl = fetch.plan().steps.first().map(|s| s.commands[0].shown()).unwrap_or_default();
        assert!(curl.contains(" --resolve example.org:443:192.0.2.10 "), "{curl} {:?}", fetch.problems());
        let near = propose(&listed("cn https://127.0.0.1.nip.io/cn.zone"), &[]);
        let at_field = near
            .problems()
            .iter()
            .any(|p| p.setting.as_deref() == Some("feeds") && p.says.contains("127.0.0.1.nip.io points at 127.0.0.1"));
        assert!(at_field && !near.is_ready(), "{:?}", near.problems());
        let silent = listed("cn https://silent.example.net/cn.zone");
        assert!(silent.page().labels().join("\n").contains("silent.example.net has no address the router could find"));
        let shown: Vec<String> = propose(&silent, &[]).plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::shown)).collect();
        assert!(!shown.iter().any(|c| c.starts_with("curl ")), "{shown:?}");
    }

    #[test]
    fn logging_writes_a_rate_limited_line_before_the_uplinks_last_word_and_the_page_shows_the_journal() {
        let concept = adopted(this_job());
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
        let unread = Answer::Failed("Operation not permitted".into());
        let board = Board::recorded().answer_with(nft::ruleset(), unread.clone()).answer_with(nft::drop_log(200), unread);
        let concept = board.adopted(this_job());
        let page = concept.page().labels().join("\n");
        assert!(page.contains("whether its rules are loaded is not known"), "{page}");
        assert!(!page.contains("wick guards nothing of its own"), "no conclusion from unread rules (BD-05)");
        assert!(page.contains("Not known: the running rules could not be read"));
        assert!(page.contains("The kernel's lines in the journal could not be read"));
    }

    #[test]
    fn with_the_routes_unreadable_nothing_is_planned() {
        let concept = Board::recorded().answer_with(ip::routes_v4(), Answer::Failed("ip: permission denied".into())).adopted(this_job());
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
        let proposal = propose(&adopted(this_job()), &[("on", "on")]);
        for command in proposal.plan().steps.iter().flat_map(|s| &s.commands) {
            assert!(board.run(&WAY, command).is_ok(), "{}", command.short());
        }
        assert!(board.file(TABLE.file).is_some_and(|f| f.contains("policy drop")));
    }

    /// Every preset turned on at once, on the recorded board.
    fn every_preset() -> Vec<(&'static str, &'static str)> {
        let mut typed = vec![("on", "on")];
        typed.extend(presets::PRESETS.iter().map(|p| (p.key, "on")));
        typed
    }

    fn position(text: &str, needle: &str) -> usize {
        text.find(needle).unwrap_or_else(|| panic!("missing: {needle}\n{text}"))
    }

    #[test]
    fn every_preset_rule_sits_after_the_admin_doors_and_replies_and_before_doors_and_zones() {
        let proposal = propose(&adopted(this_job()), &every_preset());
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let text = file_of(&proposal);
        let (input, forward) = text.split_once("chain forward").unwrap_or_default();
        // input: In presets after the admin doors, replies and shields, before every door.
        let admin = position(input, "tcp dport { 22, 8088 } iifname !=");
        let replies = position(input, "ct state { established, related } accept");
        let discovery = position(input, "iifname \"wlx020000000a90\" udp dport { 1900, 5350, 5351, 5353, 5355 } counter drop");
        let tunnel_door = position(input, "udp dport 41641 accept");
        assert!(replies < admin && admin < discovery && discovery < tunnel_door, "{input}");
        assert!(position(input, "tcp dport 2869 counter drop") < tunnel_door);
        assert!(!input.contains("preset smb-stays-home"), "Out presets are for traffic passing through only");
        // forward: after replies and the owner's rules, before door forwarding and the zones.
        let replies = position(forward, "ct state { established, related } accept");
        let dnat = position(forward, "ct status dnat accept");
        let zones = position(forward, "iifname \"br-wick\" oifname \"wlx020000000a90\" accept");
        for rule in [
            "iifname \"br-wick\" oifname \"wlx020000000a90\" tcp dport { 139, 445 } counter reject with icmpx admin-prohibited",
            "iifname \"br-wick\" oifname \"wlx020000000a90\" udp dport { 137, 138 } counter reject with icmpx admin-prohibited",
            "iifname \"br-wick\" oifname \"wlx020000000a90\" tcp dport { 23, 2323 } counter reject",
            "iifname \"br-wick\" oifname \"wlx020000000a90\" tcp dport 25 counter reject",
            "iifname \"wlx020000000a90\" udp dport { 1900, 5350, 5351, 5353, 5355 } counter drop",
            "meta nfproto ipv4 meta l4proto { tcp, udp } th dport { 53, 853 } ct original ip daddr != 10.77.0.1 counter reject",
            "meta nfproto ipv6 meta l4proto { tcp, udp } th dport { 53, 853 } counter reject",
            "meta nfproto ipv4 meta l4proto 41 counter reject",
            "udp dport 3544 counter reject",
        ] {
            let at = position(forward, rule);
            assert!(replies < at && at < dnat && dnat < zones, "{rule}\n{forward}");
        }
        let preset_lines: Vec<&str> = text.lines().filter(|l| l.contains("comment \"preset ")).collect();
        assert_eq!(preset_lines.len(), 12, "two In rules in input, two in forward, eight Out rules: {preset_lines:?}");
        assert!(preset_lines.iter().all(|l| l.contains(" counter ")), "every preset rule counts what it turns away");
        assert_eq!(
            base_chains(&text)
                .iter()
                .map(|(name, hook, priority, policy)| format!("{name} {hook} {priority} {policy}"))
                .collect::<Vec<_>>(),
            ["input input filter drop", "forward forward filter drop", "prerouting prerouting filter accept"],
            "presets add rules, never chains or policies"
        );
    }

    #[test]
    fn with_every_preset_on_the_lock_out_check_still_keeps_the_owner_in() {
        let proposal = propose(&adopted(this_job()), &every_preset());
        assert!(proposal.is_ready(), "the phone on br-wick and the SSH session over Tailscale stay in: {:?}", proposal.problems());
        let text = file_of(&proposal);
        assert!(text.contains(
            "tcp dport { 22, 8088 } iifname != { \"lo\", \"br-wick\", \"tailscale0\" } drop comment \"admin doors answer only loopback, home and the tunnels you chose"
        ));
        let mut s = Settings { on: true, ..first_settings(&seen_on_the_board(), false) };
        s.presets = presets::PRESETS.iter().map(presets::PresetChoice::of).collect();
        assert!(super::super::router_takes(&s, Some("br-wick"), 22, &[22, 8088]));
        assert!(super::super::router_takes(&s, Some("tailscale0"), 8088, &[22, 8088]));
        let mut typed = every_preset();
        typed.push(("tunnel", ""));
        let shut_out = propose(&adopted(this_job()), &typed);
        assert!(
            shut_out.problems().iter().any(|p| p.says.contains("through tailscale0, which these settings put in no zone")),
            "the lock-out check still refuses: {:?}",
            shut_out.problems()
        );
    }

    /// The gatekeeper's facts on the recorded board.
    fn seen_on_the_board() -> Seen {
        let board = Board::recorded();
        let answers = |way: &WayAbout, look: &Look| board.look(way, look);
        let mut seen = Seen::default();
        let mut facts = Facts::default();
        for _ in 0..3 {
            let looks = Nftables.looks(&Settings::default(), &(), &seen, &facts);
            let mut got = wick_core::Answers::default();
            for look in looks {
                got.insert(look.clone(), answers(&WAY, &look));
            }
            (seen, facts) = Nftables.see(&Settings::default(), &(), &got);
        }
        seen
    }

    #[test]
    fn a_door_a_preset_drops_is_a_problem_and_the_lock_out_model_knows_it() {
        let both = propose(&adopted(this_job()), &[("on", "on"), ("open_doors", "tcp 2869"), ("preset_discovery_stays_home", "on")]);
        assert!(both.problems().iter().any(|p| p.says.contains("drops these doors from the internet")), "{:?}", both.problems());
        let mut s = Settings {
            on: true,
            open_doors: vec![super::super::OpenDoor {
                protocol: crate::firewall::Protocol::Tcp,
                ports: crate::firewall::Ports::parse("2869").unwrap_or_else(|e| panic!("{e}")),
            }],
            ..Settings::default()
        };
        s.uplink = vec![IfName::parse("wlx020000000a90").unwrap_or_default()];
        assert!(super::super::router_takes(&s, Some("wlx020000000a90"), 2869, &[22]), "opened, no preset");
        s.presets = vec![presets::PresetChoice::of(&presets::DISCOVERY_STAYS_HOME)];
        assert!(!super::super::router_takes(&s, Some("wlx020000000a90"), 2869, &[22]), "the preset drops it first");
    }

    #[test]
    fn an_owners_rule_comes_before_the_presets_so_one_device_can_still_send_mail() {
        let text = file_of(&propose(
            &adopted(this_job()),
            &[("on", "on"), ("forward_rules", "mail 10.77.0.9 uplink tcp 25 accept"), ("preset_no_mail_from_devices", "on")],
        ));
        assert!(position(&text, "comment \"rule mail: accept\"") < position(&text, "comment \"preset no-mail-from-devices"), "{text}");
    }

    /// The board with Spamhaus DROP downloaded (synthetic, in its shape),
    /// made `made` seconds since 1970.
    fn with_spamhaus(download: Option<&'static str>, made: Option<u64>) -> Concept {
        const DOWNLOAD: &str = "/var/lib/wick-gatekeeper/spamhaus-drop.download";
        let mut board = Board::recorded().answer_with(
            stat::modified(DOWNLOAD),
            made.map_or(Answer::Failed("stat: No such file".into()), |at| Answer::Text(format!("{at}\n"))),
        );
        if let Some(text) = download {
            board = board.file(DOWNLOAD, text);
        }
        let board = resolves(board, "www.spamhaus.org", "192.0.2.11");
        let mut concept = board.adopted(this_job());
        let first = propose(&concept, &[("on", "on"), ("known_spamhaus_drop", "on")]);
        let loaded = concept.load(first.settings());
        assert!(loaded.is_ok(), "{loaded:?}");
        board.look_again(&mut concept);
        concept
    }

    const SPAMHAUS: &str = "; Spamhaus DROP List 2026/12/01 - (c) 2026 The Spamhaus Project SLU\n; https://www.spamhaus.org/drop/drop.txt\n203.0.113.0/24 ; SBL000001\n198.51.100.0/24 ; SBL000002\n; EOF\n";

    #[test]
    fn a_known_list_is_fetched_by_its_own_plan_then_turned_away_both_ways_and_counted() {
        let fetch = propose(&with_spamhaus(None, None), &[]);
        assert!(fetch.is_ready(), "{:?}", fetch.problems());
        assert_eq!(
            fetch.plan().steps[0].commands[0].shown(),
            "curl --disable --proto =https --tlsv1.2 --fail --silent --show-error --resolve www.spamhaus.org:443:192.0.2.11 --create-dirs --max-filesize 1048576 --max-time 15 --output /var/lib/wick-gatekeeper/spamhaus-drop.download https://www.spamhaus.org/drop/drop.txt"
        );
        assert_eq!(fetch.impact(), Impact::Low, "nothing reads the download yet");
        let used = propose(&with_spamhaus(Some(SPAMHAUS), Some(1_796_080_000)), &[]);
        assert!(used.is_ready(), "{:?}", used.problems());
        let text = file_of(&used);
        assert!(text.contains("set list_spamhaus_drop_v4 {") && text.contains("elements = { 198.51.100.0/24, 203.0.113.0/24 }"), "{text}");
        assert!(text.contains("iifname \"wlx020000000a90\" ip saddr @list_spamhaus_drop_v4 counter drop"), "{text}");
        assert!(text.contains("oifname \"wlx020000000a90\" ip daddr @list_spamhaus_drop_v4 counter drop"), "{text}");
        let page = with_spamhaus(Some(SPAMHAUS), Some(1_796_080_000)).page().labels().join("\n");
        assert!(page.contains("2 networks, fetched 89 min ago"), "{page}");
    }

    #[test]
    fn a_known_list_is_never_fetched_again_within_the_hour_its_keeper_asks() {
        let soon = propose(&with_spamhaus(Some(SPAMHAUS), Some(1_796_085_000)), &[("fetch_lists", "on")]);
        assert!(soon.problems().iter().any(|p| p.says.contains("at least 1 hour(s) between downloads")), "{:?}", soon.problems());
        let later = propose(&with_spamhaus(Some(SPAMHAUS), Some(1_796_000_000)), &[("fetch_lists", "on")]);
        assert!(later.is_ready(), "{:?}", later.problems());
    }

    #[test]
    fn an_owners_list_cannot_take_a_known_lists_name() {
        let clash = propose(&adopted(this_job()), &[("on", "on"), ("address_lists", "spamhaus-drop 203.0.113.0/24")]);
        assert!(clash.problems().iter().any(|p| p.says.contains("is the name of a known list")), "{:?}", clash.problems());
    }

    #[test]
    fn what_each_preset_turned_away_comes_from_its_counters_and_is_not_known_without_root() {
        let json = serde_json::json!({ "nftables": [
            { "table": { "family": "inet", "name": TABLE.name } },
            { "rule": { "family": "inet", "table": TABLE.name, "chain": "forward", "comment": "preset smb-stays-home: tcp dport { 139, 445 }",
                "expr": [ { "counter": { "packets": 7, "bytes": 420 } }, { "reject": null } ] } },
            { "rule": { "family": "inet", "table": TABLE.name, "chain": "forward", "comment": "preset smb-stays-home: udp dport { 137, 138 }",
                "expr": [ { "counter": { "packets": 2, "bytes": 156 } }, { "reject": null } ] } },
        ]});
        let ruleset = nft::parse_ruleset(&json.to_string()).ok();
        let s = Settings { presets: vec![presets::PresetChoice::of(&presets::SMB_STAYS_HOME)], ..Settings::default() };
        let read = |seen: &Seen, id: &str| super::super::metrics(&s, seen).into_iter().find(|m| m.id == id).map(|m| m.reading);
        let seen = Seen { ruleset, ..Seen::default() };
        assert_eq!(read(&seen, "preset_drops_smb_stays_home"), Some(wick_core::Reading::Count(9)));
        assert!(matches!(read(&seen, "preset_drops_no_telnet_out"), Some(wick_core::Reading::State { .. })), "off says off");
        let unread = Seen::default();
        assert!(matches!(read(&unread, "preset_drops_smb_stays_home"), Some(wick_core::Reading::Unknown(why)) if why.contains("root")));
    }

    #[test]
    fn the_page_shows_each_preset_with_why_what_breaks_and_its_risk() {
        let page = adopted(this_job()).page().labels().join("\n");
        for preset in presets::PRESETS {
            assert!(page.contains(preset.title) && page.contains(preset.breaks), "{}", preset.id);
        }
        assert!(page.contains("high risk") && page.contains("Spamhaus DROP (IPv4)"), "{page}");
    }
}
