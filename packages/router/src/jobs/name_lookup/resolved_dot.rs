//! The "DNS over TLS" way of name lookup: questions leave the router
//! encrypted, through systemd-resolved.
//!
//! dnsmasq cannot speak DNS over TLS (RFC 7858), but systemd-resolved can,
//! and the board already runs it (its stub on 127.0.0.53). So this way keeps
//! NetworkManager's dnsmasq answering the home network, lets it pass every
//! question to the stub (`/etc/resolv.conf`; no `server=` lines), and tells
//! resolved, in its own drop-in `/etc/systemd/resolved.conf.d/wick.conf`:
//!
//! ```text
//! [Resolve]
//! DNS=9.9.9.9#dns.quad9.net 149.112.112.112#dns.quad9.net
//! DNSOverTLS=yes
//! Domains=~.
//! ```
//!
//! resolved.conf(5) (systemd 255): each `DNS=` entry may carry a name after
//! `#`, used for Server Name Indication and to check the certificate;
//! `DNSOverTLS=yes` means "If the DNS server does not support DNS-over-TLS
//! all DNS requests will fail" (the strict profile of RFC 8310, never a
//! silent fall back to plain DNS); `Domains=~.` makes these servers the ones
//! asked for every name, so the uplink's own servers (the hotel's) are asked
//! only for their own domains. Tailscale keeps its `ts.net` route.
//!
//! Checking a certificate needs the right time, and the board has no
//! battery clock: until `timedatectl` says the clock was set from the
//! network, this way refuses to plan. And after a long power-off the clock
//! starts from the last time it was saved, which can be before a server's
//! certificate began: TLS then fails, every name fails, and the clock
//! service could not find its time servers by name either. So, while this
//! way is in use, it also gives `systemd-timesyncd` time servers by address
//! ([`TIME_SERVERS`], in `/etc/systemd/timesyncd.conf.d/`), which need no
//! name lookup: the clock can always be set, and then TLS works (round-2
//! judging, NW-14).
//!
//! What is read: everything the plain way reads, plus resolved's drop-in,
//! the time servers' drop-in, and `timedatectl show`.
//!
//! What Apply does: write resolved's drop-in and restart systemd-resolved
//! (high impact: every lookup on the router and at home stops for a moment,
//! and a wrong server breaks them all); then the dnsmasq part, as the plain
//! way does it ([`super::dnsmasq_common::dnsmasq_steps`]); and, when it is not there yet,
//! write the time servers' drop-in and restart systemd-timesyncd (low
//! impact: the clock keeps running). Undo puts the old files back and
//! restarts again.
//!
//! Not run on the board yet (it runs the plain way); tested with hand-written
//! answers.

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::dnsmasq_common::{self as common, DnsmasqFacts};
use super::{NameLookup, Seen, Server, Settings};
use crate::net::DomainName;
use crate::programs::dnsmasq;
use crate::programs::{hostapd, ip, iw, nmcli, resolvectl, timedatectl};

/// Where this way's dnsmasq sends what it cannot answer: no lines of its
/// own, so dnsmasq asks the router's resolver (`/etc/resolv.conf`, the stub
/// on 127.0.0.53), which asks the servers over TLS.
const ASK_THE_RESOLVER: &[String] = &[];

/// resolved's drop-in folder, read when systemd-resolved starts.
const RESOLVED_FILE: &str = "/etc/systemd/resolved.conf.d/wick.conf";

/// The time servers' drop-in, read when systemd-timesyncd starts.
const TIME_FILE: &str = "/etc/systemd/timesyncd.conf.d/wick-dns-over-tls.conf";

/// Time servers by address, so the clock can be set with no name lookup
/// at all: each provider publishes these addresses for its anycast time
/// service (time.google.com, time.cloudflare.com), so they do not change
/// with a provider's servers.
pub const TIME_SERVERS: &[(&str, &str)] = &[
    ("216.239.35.0", "time.google.com"),
    ("216.239.35.4", "time.google.com"),
    ("162.159.200.1", "time.cloudflare.com"),
    ("162.159.200.123", "time.cloudflare.com"),
];

pub const WAY: WayAbout = WayAbout {
    job: "name-lookup",
    id: "resolved-dot",
    title: "systemd-resolved, DNS over TLS upstream",
    trade_off: "Nobody between the router and the servers can read or change the questions; the servers you choose see them all, the clock must be set before anything resolves, a server without TLS breaks every lookup, and changes restart the resolver.",
    reads: &[
        nmcli::READ_PROFILE,
        ip::READ_ADDRESSES,
        iw::READ_DEVICES,
        dnsmasq::READ_DROP_IN,
        resolvectl::READ_STATUS,
        timedatectl::READ_SHOW,
        crate::programs::hostname::READ,
        Allow::File { path: crate::net::ADMIN_NAMES_FILE },
    ],
    changes: &[
        Change::low(
            Allow::File { path: TIME_FILE },
            "gives the clock time servers by address, so it can be set without a name lookup; the clock keeps running",
        ),
        Change::low(
            Allow::Program { program: "systemctl", args: &["restart", "systemd-timesyncd.service"] },
            "restarts the clock service so it reads its time servers; the clock keeps running",
        ),
        Change::high(
            Allow::File { path: RESOLVED_FILE },
            "sets the servers the router asks over TLS; a server without TLS breaks every lookup",
        ),
        Change::high(
            Allow::Program { program: "systemctl", args: &["restart", "systemd-resolved.service"] },
            "restarts the router's resolver: lookups stop for a moment",
        ),
        Change::high(
            Allow::File { path: super::HOSTS_FILE },
            "writes the local names: a name pointed somewhere else sends everyone at home there, so an agent's change waits for the owner (dnsmasq re-reads them by itself and nobody drops)",
        ),
        Change::low(Allow::File { path: super::CHECK_COPY }, "writes a copy of the new settings to check; nothing uses it"),
        Change::low(
            Allow::Program { program: "dnsmasq", args: &["--test", "--conf-file=/var/lib/wick-name-lookup/check.conf"] },
            "checks that copy; changes nothing",
        ),
        Change::high(
            Allow::File { path: super::DROP_IN },
            "sets the rebinding protection and the cache of the home network's name server",
        ),
        dnsmasq::MAKE_HOSTS_DIR,
        dnsmasq::MAKE_DHCP_HOSTS_DIR,
        dnsmasq::WRITE_DROP_IN,
        nmcli::BRING_UP,
        hostapd::RESTART,
    ],
    needs: &[
        Need { thing: Thing::Program("resolvectl"), why: "is systemd-resolved, which speaks DNS over TLS", install: "apt install systemd-resolved" },
        Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the home network's dnsmasq", install: "apt install network-manager" },
        Need { thing: Thing::Program("dnsmasq"), why: "answers the home network's name questions", install: "apt install dnsmasq-base" },
    ],
    source: file!(),
};

pub struct ResolvedDot;

/// This way's own setting: the home network's NetworkManager profile. Kept
/// in `name-lookup.json` under `way_settings`; empty means `wick-lan`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    pub profile: String,
}

impl Own {
    fn profile(&self) -> &str {
        if self.profile.is_empty() {
            dnsmasq::DEFAULT_PROFILE
        } else {
            &self.profile
        }
    }
}

/// What only this way needs: the dnsmasq facts, resolved's drop-in, the
/// clock, and whether `/etc/resolv.conf` points at resolved's stub.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub dnsmasq: DnsmasqFacts,
    pub resolved_file: Option<String>,
    /// The time servers' drop-in as it is now.
    pub time_file: Option<String>,
    pub clock_set: Option<bool>,
    pub stub: bool,
}

impl Way<NameLookup> for ResolvedDot {
    type Own = Own;
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, own: &Own, _seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let mut looks = common::dnsmasq_looks(own.profile());
        looks.extend([Look::file(RESOLVED_FILE), Look::file(TIME_FILE), timedatectl::show()]);
        looks
    }

    fn see(&self, _settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let (mut seen, dnsmasq) = common::see_dnsmasq(answers, own.profile());
        seen.source = format!("NetworkManager profile {}, wick's dnsmasq and resolved files, resolvectl and timedatectl", own.profile());
        let resolved_file = match answers.get(&Look::file(RESOLVED_FILE)) {
            Some(Answer::Text(text)) => Some(text.clone()),
            Some(Answer::Failed(why)) => {
                seen.notes.push(format!("{RESOLVED_FILE} could not be read: {why}"));
                None
            }
            _ => None,
        };
        if let (Some(written), Some(text)) = (seen.written.as_mut(), resolved_file.as_deref()) {
            written.servers = read_resolved(text);
        }
        let stub = answers
            .text(&resolvectl::status())
            .and_then(|t| resolvectl::parse_status(t).ok())
            .is_some_and(|s| s.global.resolv_conf_mode.as_deref() == Some("stub"));
        let clock_set = answers.text(&timedatectl::show()).and_then(|text| timedatectl::parse_show(text).ok()).map(|c| c.is_set());
        let time_file = answers.text(&Look::file(TIME_FILE)).map(String::from);
        (seen, Facts { dnsmasq, resolved_file, time_file, clock_set, stub })
    }

    fn in_use(&self, seen: &Seen, facts: &Facts) -> bool {
        seen.encrypted || facts.resolved_file.is_some()
    }

    fn adopt(&self, seen: &Seen, facts: &Facts) -> (Settings, Own) {
        let mut settings = seen.written.clone().unwrap_or_default();
        if let Some(text) = &facts.resolved_file {
            settings.servers = read_resolved(text);
        }
        (settings, Own { profile: dnsmasq::DEFAULT_PROFILE.to_string() })
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Problem> {
        let mut problems: Vec<Problem> = facts.dnsmasq.home.problem().map(Problem::general).into_iter().collect();
        if new.servers.is_empty() {
            problems.push(Problem::about(
                "servers",
                "DNS over TLS needs servers you choose, each with the name on its certificate, like 9.9.9.9 dns.quad9.net.",
            ));
        }
        for server in new.servers.iter().filter(|s| s.name.is_none()) {
            problems.push(Problem::about(
                "servers",
                format!("{}: write the server's name after its address; DNS over TLS checks the certificate against it.", server.address),
            ));
        }
        if facts.clock_set != Some(true) {
            problems.push(Problem::general(
                "The router's clock has not been set from the network yet (timedatectl), and certificates cannot be checked without it. Wait until it is.",
            ));
        }
        if !facts.stub {
            problems.push(Problem::general(
                "/etc/resolv.conf does not point at systemd-resolved's stub, so dnsmasq would not pass questions to it. This way needs resolved's stub mode.",
            ));
        }
        problems
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &Own, _seen: &Seen, facts: &Facts) -> Plan {
        let mut steps = Vec::new();
        let file = resolved_text(&new.servers);
        if facts.resolved_file.as_deref() != Some(file.as_str()) {
            let restart = || Command::program("systemctl", &["restart", "systemd-resolved.service"]);
            steps.push(
                Step::new("Give the router's resolver the servers to ask over TLS, and restart it")
                    .run(Command::write_file(RESOLVED_FILE, file))
                    .run(restart())
                    .undo(restart())
                    .notice("Name lookups stop for a second or two while the resolver restarts."),
            );
        }
        steps.extend(common::dnsmasq_steps(new, ASK_THE_RESOLVER, &facts.dnsmasq));
        let time = time_text();
        if facts.time_file.as_deref() != Some(time.as_str()) {
            let restart = || Command::program("systemctl", &["restart", "systemd-timesyncd.service"]);
            steps.push(
                Step::new("Give the clock time servers by address, so it can be set without a name lookup")
                    .run(Command::write_file(TIME_FILE, time))
                    .run(restart())
                    .undo(restart())
                    .notice("Nobody notices. Without a battery clock, a clock that starts too early would fail every TLS lookup, its own time servers' names included; these addresses need no lookup."),
            );
        }
        Plan::new(steps)
    }
}

/// The time servers' drop-in: [`TIME_SERVERS`], with why.
fn time_text() -> String {
    let addresses: Vec<&str> = TIME_SERVERS.iter().map(|(address, _)| *address).collect();
    let mut names: Vec<&str> = TIME_SERVERS.iter().map(|(_, name)| *name).collect();
    names.dedup();
    [
        "# Written by wick-router (name lookup, DNS over TLS). The board has no battery clock, and DNS over TLS needs the right time."
            .to_string(),
        format!("# Time servers by address ({}), so the clock can be set without a name lookup.", names.join(", ")),
        "[Time]".to_string(),
        format!("NTP={}", addresses.join(" ")),
    ]
    .join("\n")
        + "\n"
}

/// resolved's drop-in. Every server has a checked address and a checked
/// name, so `DNS=` can only hold `address#name` words.
fn resolved_text(servers: &[Server]) -> String {
    let entries: Vec<String> = servers
        .iter()
        .map(|s| match &s.name {
            Some(name) => format!("{}#{name}", s.address),
            None => s.address.to_string(),
        })
        .collect();
    [
        "# Written by wick-router (name lookup, DNS over TLS). wickd rewrites it; change it on the Name lookup page.",
        "[Resolve]",
        &format!("DNS={}", entries.join(" ")),
        "DNSOverTLS=yes",
        "Domains=~.",
    ]
    .join("\n")
        + "\n"
}

/// Read the `DNS=` line of a drop-in this way wrote.
fn read_resolved(text: &str) -> Vec<Server> {
    let Some(line) = text.lines().find_map(|l| l.trim().strip_prefix("DNS=")) else { return Vec::new() };
    line.split_whitespace()
        .filter_map(|word| {
            let (address, name) = match word.split_once('#') {
                Some((address, name)) => (address, Some(DomainName::parse(name).ok()?)),
                None => (word, None),
            };
            Some(Server { address: address.parse().ok()?, name })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    const RESOLVED: &str = "# Written by wick-router (name lookup, DNS over TLS). wickd rewrites it; change it on the Name lookup page.\n[Resolve]\nDNS=9.9.9.9#dns.quad9.net\nDNSOverTLS=yes\nDomains=~.\n";

    /// A machine already running this way (synthetic): resolved's drop-in
    /// is there, and so are wick's dnsmasq files. `clock` is what
    /// timedatectl says.
    fn running(clock: &'static str) -> Concept {
        running_with(clock, true)
    }

    /// The same, with or without the time servers' drop-in.
    fn running_with(clock: &'static str, time_file: bool) -> Concept {
        let board = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == RESOLVED_FILE => Answer::Text(RESOLVED.into()),
            Look::File { path } if path == TIME_FILE && time_file => Answer::Text(time_text()),
            Look::File { path } if path == dnsmasq::DROP_IN => Answer::Text(dnsmasq::drop_in()),
            Look::File { path } if path == super::super::DROP_IN => {
                Answer::Text(super::super::dnsmasq_common::drop_in_text(&Settings::default(), ASK_THE_RESOLVER))
            }
            _ if look == &timedatectl::show() => Answer::Text(format!("Timezone=Etc/UTC\nNTP=yes\nNTPSynchronized={clock}\n")),
            // resolved with this drop-in says so in its status.
            _ if look == &resolvectl::status() => match board.look(way, look) {
                Answer::Text(text) => Answer::Text(text.replacen("-DNSOverTLS", "+DNSOverTLS", 1)),
                other => other,
            },
            _ => board.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    #[test]
    fn with_resolveds_drop_in_this_way_is_adopted_with_its_servers() {
        let concept = running("yes");
        assert_eq!(concept.way().map(|w| w.id), Some("resolved-dot"));
        assert!(concept.settings().contains("\"name\": \"dns.quad9.net\""));
        assert!(propose(&concept, &[]).plan().is_empty(), "nothing changed, nothing to run");
    }

    #[test]
    fn a_new_server_rewrites_resolveds_file_and_restarts_it_at_high_impact() {
        let proposal = propose(&running("yes"), &[("servers", "9.9.9.9 dns.quad9.net\n2620:fe::fe dns.quad9.net")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert!(step.commands[0].shown().contains("\nDNS=9.9.9.9#dns.quad9.net 2620:fe::fe#dns.quad9.net\nDNSOverTLS=yes\nDomains=~.\n"));
        assert_eq!(step.commands[1].shown(), "systemctl restart systemd-resolved.service");
        assert_eq!(step.undo.iter().map(Command::shown).collect::<Vec<_>>(), ["systemctl restart systemd-resolved.service"]);
        assert_eq!(proposal.plan().steps.len(), 1, "dnsmasq's part did not change");
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn a_server_without_its_name_and_an_unset_clock_are_problems() {
        let says = |p: Proposal| p.problems().iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ");
        assert!(says(propose(&running("yes"), &[("servers", "9.9.9.9")])).contains("write the server's name after its address"));
        assert!(says(propose(&running("yes"), &[("servers", "")])).contains("needs servers you choose"));
        assert!(says(propose(&running("no"), &[])).contains("clock has not been set"));
    }

    #[test]
    fn dns_over_tls_gives_the_clock_time_servers_by_address_so_it_never_locks_itself_out() {
        let proposal = propose(&running_with("yes", false), &[]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = proposal.plan().steps.last().cloned().unwrap_or_else(|| Step::new("none"));
        let written = match &step.commands[0] {
            Command::WriteFile { path, content, .. } if path == TIME_FILE => content.clone(),
            other => panic!("{}", other.shown()),
        };
        assert!(written.ends_with("[Time]\nNTP=216.239.35.0 216.239.35.4 162.159.200.1 162.159.200.123\n"), "{written}");
        assert_eq!(step.commands[1].shown(), "systemctl restart systemd-timesyncd.service");
        assert_eq!(step.impact(), Impact::Low, "the clock keeps running");
        assert!(propose(&running("yes"), &[]).plan().is_empty(), "already there: nothing to run");
    }

    #[test]
    fn resolveds_file_reads_back_its_servers() {
        let servers = read_resolved(RESOLVED);
        assert_eq!(servers.len(), 1);
        assert_eq!(resolved_text(&servers), RESOLVED);
        assert!(read_resolved("[Resolve]\nDNS=9.9.9.9#-bad x\n").is_empty());
    }
}
