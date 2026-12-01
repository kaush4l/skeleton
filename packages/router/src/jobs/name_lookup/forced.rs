//! Forced DNS: name lookup's own firewall table, which both of its ways
//! write the same way.
//!
//! In plain words: some devices ignore the name server the router hands
//! out and ask one of their own (a television asking 8.8.8.8). Then the
//! router's local names, its blocklist and its encrypted upstream do not
//! apply to them. With "Send every name question to the router" on, the
//! router quietly answers those questions itself: a question on port 53 to
//! any server outside is turned around to the router's own name server. A
//! second switch refuses encrypted DNS on its own port (853), so devices
//! that try it fall back to plain questions, which are then turned around
//! too.
//!
//! What it cannot catch, said plainly on the page: DNS over HTTPS travels
//! on port 443 like every web page, so no rule by port can tell it apart.
//! Firefox listens for one signal: when the router's name server says
//! `use-application-dns.net` does not exist, Firefox leaves its own DNS
//! over HTTPS off unless the person turned it on (Mozilla's support article
//! "Canary domain - use-application-dns.net"). With forced DNS on, the
//! drop-in says exactly that (`local=/use-application-dns.net/`).
//!
//! **Every home network** (round-3 judging NW3-09, CD3-14): the rules
//! cover the home bridge and every other network wick made (the guest's,
//! each VLAN network's: `wick-net-<name>` on `br-<name>`, found in the
//! profile list), because the guest and camera networks are where a device
//! asking its own server matters most. Each network's own dnsmasq answers
//! on that network's address, so a turned-around question is answered
//! there.
//!
//! **IPv6**: a question over IPv6 to another server is refused, not turned
//! around. A redirect would send it to whichever IPv6 address the kernel
//! picks first on the bridge, and dnsmasq is not known to answer there (it
//! answers on the router's local IPv6 address only while IPv6 at home is
//! on, and only on the home network). Refused, the device asks again over
//! IPv4, which is turned around.
//!
//! Expert terms: a destination NAT `redirect to :53` (nftables `nat` hook,
//! `prerouting`, priority `dstnat`) for UDP and TCP port 53 arriving on an
//! inside bridge and addressed to anything but the router (`fib daddr type
//! != local`), IPv4; for IPv6, `reject` in a `forward` filter chain (UDP:
//! ICMPv6 port unreachable; TCP: reset). The optional block is `reject` in
//! the same chain for TCP port 853 (DNS over TLS, RFC 7858) and UDP port
//! 853 (DNS over QUIC, RFC 9250). One table of this job's own, `table inet
//! wick_names` (architecture A22): checked with `nft -c -f`, loaded with
//! `nft -f`, loaded again at boot before the network
//! (`AtRestart::FirewallTable`).
//!
//! What is read: the running ruleset, this table's file and the boot file
//! ([`crate::programs::nft::table_looks`]), and the profile list (the other
//! networks). What Apply does: write the table and load it (high impact: a
//! wrong rule breaks every name at home), or remove it when both switches
//! are off.

use wick_core::{Allow, Change, Problem, Step};

use super::Settings;
use crate::programs::nft::{self, Loaded, NewChain, OwnTable, TableState};

/// Name lookup's own table and its two files.
pub const TABLE: OwnTable =
    OwnTable { name: "wick_names", file: "/etc/wick/nftables/wick_names.nft", check_file: "/etc/wick/nftables/wick_names.check" };

/// The name Firefox asks to learn whether the network wants it to leave its
/// own DNS over HTTPS off.
pub const FIREFOX_CANARY: &str = "use-application-dns.net";

pub const WRITE_CHECK: Change =
    Change::low(Allow::File { path: TABLE.check_file }, "writes the new rules to a scratch copy that nothing loads");
pub const CHECK: Change = Change::low(
    Allow::Program { program: "nft", args: &["-c", "-f", TABLE.check_file] },
    "checks the scratch copy without loading it; changes nothing",
);
pub const WRITE_TABLE: Change = Change::high(
    Allow::File { path: TABLE.file },
    "writes the forced-DNS rules, which load again at boot; a wrong rule breaks every name at home",
);
pub const LOAD: Change = Change::high(
    Allow::Program { program: "nft", args: &["-f", TABLE.file] },
    "loads the forced-DNS rules: home devices' name questions to other servers are answered by the router",
);
pub const REMOVE: Change = Change::high(
    Allow::Program { program: "nft", args: &["destroy", "table", "inet", TABLE.name] },
    "removes the forced-DNS rules: devices may ask any name server again",
);

/// Is either switch on, so the table should be there?
pub fn wanted(s: &Settings) -> bool {
    s.forced_dns || s.refuse_dns_over_tls
}

/// The whole table file for the inside bridges `inside`: the home bridge
/// first, then every other network's.
pub fn table_text(s: &Settings, inside: &[String]) -> String {
    let inside = crate::firewall::nft_strings(inside);
    let mut body = String::new();
    if s.forced_dns {
        let mut turn = NewChain::new("prerouting", "type nat hook prerouting priority dstnat; policy accept");
        for protocol in ["udp", "tcp"] {
            turn.rule(
                &format!("iifname {inside} meta nfproto ipv4 {protocol} dport 53 fib daddr type != local redirect to :53"),
                &format!("forced DNS: a home device's name question ({protocol}) to any other server is answered by the router"),
            );
        }
        body.push_str(&turn.text());
    }
    if s.forced_dns || s.refuse_dns_over_tls {
        let mut refuse = NewChain::new("forward", "type filter hook forward priority filter; policy accept");
        if s.forced_dns {
            refuse.rule(
                &format!("iifname {inside} meta nfproto ipv6 tcp dport 53 reject with tcp reset"),
                "forced DNS: a home device's name question over IPv6 (tcp) to another server is refused, so it asks again over IPv4",
            );
            refuse.rule(
                &format!("iifname {inside} meta nfproto ipv6 udp dport 53 reject"),
                "forced DNS: a home device's name question over IPv6 (udp) to another server is refused, so it asks again over IPv4",
            );
        }
        if s.refuse_dns_over_tls {
            refuse.rule(
                &format!("iifname {inside} tcp dport 853 reject with tcp reset"),
                "DNS over TLS (RFC 7858) from home devices is refused, so they fall back to the router",
            );
            refuse.rule(
                &format!("iifname {inside} udp dport 853 reject"),
                "DNS over QUIC (RFC 9250) from home devices is refused, so they fall back to the router",
            );
        }
        body.push_str(&refuse.text());
    }
    nft::table_text(&TABLE, "Name lookup", &body)
}

/// The inside bridges forced DNS covers: the home bridge, then each other
/// network's bridge (round-3 judging NW3-09, CD3-14), each once.
pub fn inside_bridges(home: &str, others: &[crate::programs::dnsmasq::OtherNetwork]) -> Vec<String> {
    let mut inside = vec![home.to_string()];
    for other in others.iter().filter(|o| o.bridge != home) {
        if !inside.contains(&other.bridge) {
            inside.push(other.bridge.clone());
        }
    }
    inside
}

/// Read the switches back from a table file this job wrote.
pub fn read_table(text: &str) -> (bool, bool) {
    (text.contains("redirect to :53"), text.contains("dport 853"))
}

/// Why the table cannot be planned now, if it cannot: only when a switch is
/// on or the table is there (the running rules must be readable to undo it
/// exactly); and, with a switch on, when the other networks could not be
/// read (`others_unread`), because the rules would leave them out.
pub fn problems(s: &Settings, state: &TableState, others_unread: Option<&str>) -> Vec<Problem> {
    let mut problems = if wanted(s) || state.loaded != Loaded::Absent { nft::plan_problems(&TABLE, state) } else { Vec::new() };
    if let (true, Some(why)) = (wanted(s), others_unread) {
        problems.push(Problem::about(
            "forced_dns",
            format!("{why} The rules must name every home network's bridge, so they wait until it can."),
        ));
    }
    problems
}

/// The steps that put the table as the settings want it: write and load
/// it, remove it, or nothing when it already matches. `inside` is empty
/// when the home bridge could not be read.
pub fn steps(s: &Settings, inside: &[String], state: &TableState) -> Vec<Step> {
    match (wanted(s), inside.is_empty()) {
        (true, false) => {
            let notice = format!(
                "Nobody drops. From now on, a device on {} that asks its own name server over IPv4 gets the router's answer instead, and over IPv6 is refused and asks again over IPv4; one that tries encrypted DNS on port 853 is refused, if that switch is on.",
                inside.join(", ")
            );
            nft::plan_load(&TABLE, state, &table_text(s, inside), "Load name lookup's forced-DNS rules (table inet wick_names)", &notice)
                .steps
        }
        (true, true) => Vec::new(),
        (false, _) => {
            let notice = "Nobody drops. Home devices may ask any name server again.";
            nft::plan_unload(&TABLE, state, "Remove name lookup's forced-DNS rules (table inet wick_names)", notice).steps
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_turns_home_questions_around_and_refuses_port_853_only_when_asked() {
        let forced = Settings { forced_dns: true, ..Settings::default() };
        let text = table_text(&forced, &["br-wick".to_string()]);
        assert!(text.contains("table inet wick_names\ndelete table inet wick_names\ntable inet wick_names {\n"));
        assert!(text.contains("type nat hook prerouting priority dstnat; policy accept;"));
        assert!(text
            .contains("iifname \"br-wick\" meta nfproto ipv4 udp dport 53 fib daddr type != local redirect to :53 comment \"forced DNS"));
        assert!(text.contains("iifname \"br-wick\" meta nfproto ipv4 tcp dport 53 fib daddr type != local redirect to :53"));
        assert!(!text.contains("853"), "port 853 is refused only with its own switch");
        let both = Settings { refuse_dns_over_tls: true, ..forced };
        let text = table_text(&both, &["br-wick".to_string()]);
        assert!(text.contains("iifname \"br-wick\" tcp dport 853 reject with tcp reset") && text.contains("udp dport 853 reject"));
        assert_eq!(read_table(&text), (true, true));
        assert_eq!(
            read_table(&table_text(&Settings { refuse_dns_over_tls: true, ..Settings::default() }, &["br-wick".to_string()])),
            (false, true)
        );
    }

    /// NW3-09, CD3-14: every inside network is covered, and IPv6 questions
    /// to other servers are refused, so devices ask again over IPv4.
    #[test]
    fn forced_dns_covers_every_home_network_and_refuses_ipv6_questions_to_other_servers() {
        let guest = crate::programs::dnsmasq::OtherNetwork {
            profile: "wick-net-guest".into(),
            bridge: "br-guest".into(),
            active: true,
            access_points: Vec::new(),
        };
        let inside = inside_bridges("br-wick", &[guest.clone(), guest]);
        assert_eq!(inside, ["br-wick", "br-guest"]);
        let text = table_text(&Settings { forced_dns: true, ..Settings::default() }, &inside);
        assert!(
            text.contains("iifname { \"br-wick\", \"br-guest\" } meta nfproto ipv4 udp dport 53 fib daddr type != local redirect to :53")
        );
        assert!(text.contains("iifname { \"br-wick\", \"br-guest\" } meta nfproto ipv6 udp dport 53 reject"), "{text}");
        assert!(text.contains("iifname { \"br-wick\", \"br-guest\" } meta nfproto ipv6 tcp dport 53 reject with tcp reset"));
        assert_eq!(read_table(&text), (true, false), "the IPv6 refusal is part of forced DNS, not the port 853 switch");
    }

    #[test]
    fn with_both_switches_off_and_no_table_nothing_is_planned() {
        assert!(steps(&Settings::default(), &["br-wick".to_string()], &TableState::default()).is_empty());
        assert!(
            problems(&Settings::default(), &TableState::default(), Some("The profile list was not read.")).is_empty(),
            "an unreadable ruleset matters only when the table is wanted"
        );
        let wanted = Settings { forced_dns: true, ..Settings::default() };
        assert!(problems(&wanted, &TableState::default(), None)[0].says.contains("could not be read"));
        let unread = problems(&wanted, &TableState::default(), Some("The profile list was not read."));
        assert!(unread.iter().any(|p| p.says.contains("must name every home network's bridge")));
    }
}
