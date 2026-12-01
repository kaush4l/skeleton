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
//! network, this way refuses to plan, and while it is in use the clock is
//! given time servers by address, which need no name lookup (round-2
//! judging NW-14; [`super::dnsmasq_common::clock_steps`]).
//!
//! DNSSEC, this way's: resolved checks the signatures itself
//! (`DNSSEC=yes` in its drop-in, resolved.conf(5)), with the root zone's
//! keys written as trust anchors in `/etc/dnssec-trust-anchors.d/wick.positive`
//! (dnssec-trust-anchors.d(5): a positive anchor for the root replaces the
//! built-in one, which in systemd 255 predates the root's 2024 key). A
//! signature that does not check out fails the name. dnsmasq passes the
//! answers on unchecked: they come from resolved, which checked them.
//!
//! Handing over ([`Way::HANDOVER`]): this way's own work is resolved's
//! drop-in and the trust anchors; its stop removes both and restarts
//! resolved, so the router's resolver asks the uplink's servers again. The
//! dnsmasq drop-in both ways write is left to the way taking over.
//!
//! What is read: everything the plain way reads, plus resolved's drop-in
//! and the trust anchors file.
//!
//! What Apply does: write resolved's drop-in (and the trust anchors, or
//! remove them) and restart systemd-resolved (high impact: every lookup on
//! the router and at home stops for a moment, and a wrong server breaks
//! them all); then the parts both ways share
//! ([`super::dnsmasq_common::shared_steps`]): dnsmasq's files, the
//! forced-DNS table, and the time servers by address. Undo puts the old
//! files back and restarts again.
//!
//! Not run on the board yet (it runs the plain way); tested with hand-written
//! answers, and through the handover from the recorded board.

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::dnsmasq_common::{self as common, DnsmasqFacts, ROOT_ANCHORS};
use super::{forced, NameLookup, Seen, Server, Settings};
use crate::net::DomainName;
use crate::programs::{dnsmasq, dnsmasq_build, nft};
use crate::programs::{hostapd, ip, iw, nmcli, resolvectl, timedatectl};

/// Where this way's dnsmasq sends what it cannot answer: no lines of its
/// own, so dnsmasq asks the router's resolver (`/etc/resolv.conf`, the stub
/// on 127.0.0.53), which asks the servers over TLS.
const ASK_THE_RESOLVER: &[String] = &[];

/// resolved's drop-in folder, read when systemd-resolved starts.
const RESOLVED_FILE: &str = "/etc/systemd/resolved.conf.d/wick.conf";

/// resolved's trust anchors for the root zone, read when it starts.
const ANCHORS_FILE: &str = "/etc/dnssec-trust-anchors.d/wick.positive";

const RESTART_RESOLVED: Change = Change::high(
    Allow::Program { program: "systemctl", args: &["restart", "systemd-resolved.service"] },
    "restarts the router's resolver: lookups stop for a moment",
);

pub const WAY: WayAbout = WayAbout {
    job: "name-lookup",
    id: "resolved-dot",
    title: "systemd-resolved, DNS over TLS upstream",
    trade_off: "Nobody between the router and the servers can read or change the questions; the servers you choose see them all, the clock must be set before anything resolves, a server without TLS breaks every lookup, and changes restart the resolver.",
    reads: &[
        dnsmasq::READ_POOL_UNIT,
        nmcli::READ_PROFILE,
        ip::READ_ADDRESSES,
        iw::READ_DEVICES,
        dnsmasq::READ_DROP_IN,
        resolvectl::READ_STATUS,
        timedatectl::READ_SHOW,
        crate::programs::hostname::READ,
        Allow::File { path: crate::net::ADMIN_NAMES_FILE },
        dnsmasq_build::READ_VERSION,
        nft::READ_RULESET,
        nft::READ_BOOT_FILE,
        dnsmasq::READ_NETWORK_LIST,
    ],
    changes: &[
        common::WRITE_TIME_FILE,
        common::RESTART_TIMESYNCD,
        Change::high(
            Allow::File { path: RESOLVED_FILE },
            "sets the servers the router asks over TLS, and whether it checks signatures; a server without TLS breaks every lookup",
        ),
        Change::high(
            Allow::File { path: ANCHORS_FILE },
            "sets the root keys signatures are checked against; a wrong key fails every name while signatures are checked",
        ),
        RESTART_RESOLVED,
        common::WRITE_HOSTS,
        common::WRITE_CHECK_COPY,
        common::CHECK_THE_COPY,
        Change::high(
            Allow::File { path: super::DROP_IN },
            "sets the per-domain servers, the rebinding protection and the cache of the home network's name server",
        ),
        dnsmasq::MAKE_HOSTS_DIR,
        dnsmasq::MAKE_DHCP_HOSTS_DIR,
        dnsmasq::WRITE_DROP_IN,
        nmcli::BRING_UP,
        hostapd::RESTART,
        dnsmasq::RESTART_POOL_UNIT,
        forced::WRITE_CHECK,
        forced::CHECK,
        forced::WRITE_TABLE,
        forced::LOAD,
        forced::REMOVE,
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

/// What only this way needs: the dnsmasq facts, resolved's drop-in and
/// trust anchors, and whether `/etc/resolv.conf` points at resolved's stub.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub dnsmasq: DnsmasqFacts,
    pub resolved_file: Option<String>,
    pub anchors_file: Option<String>,
    pub stub: bool,
}

impl Way<NameLookup> for ResolvedDot {
    type Own = Own;
    type Facts = Facts;
    const HANDOVER: bool = true;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, own: &Own, _seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let mut looks = common::dnsmasq_looks(own.profile());
        looks.extend([Look::file(RESOLVED_FILE), Look::file(ANCHORS_FILE)]);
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
            written.dnssec = checks_signatures(text);
        }
        let stub = answers
            .text(&resolvectl::status())
            .and_then(|t| resolvectl::parse_status(t).ok())
            .is_some_and(|s| s.global.resolv_conf_mode.as_deref() == Some("stub"));
        let anchors_file = answers.text(&Look::file(ANCHORS_FILE)).map(String::from);
        (seen, Facts { dnsmasq, resolved_file, anchors_file, stub })
    }

    fn in_use(&self, seen: &Seen, facts: &Facts) -> bool {
        seen.encrypted || facts.resolved_file.is_some()
    }

    fn adopt(&self, seen: &Seen, facts: &Facts) -> (Settings, Own) {
        let mut settings = seen.written.clone().unwrap_or_else(|| Settings::first(seen));
        if let Some(text) = &facts.resolved_file {
            settings.servers = read_resolved(text);
            settings.dnssec = checks_signatures(text);
        }
        (settings, Own { profile: dnsmasq::DEFAULT_PROFILE.to_string() })
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Problem> {
        let mut problems: Vec<Problem> = facts.dnsmasq.home.problem().map(Problem::general).into_iter().collect();
        problems.extend(forced::problems(new, &facts.dnsmasq.table, facts.dnsmasq.others_unread.as_deref()));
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
        problems.extend(common::clock_problem(&facts.dnsmasq, "a certificate"));
        if !facts.stub {
            problems.push(Problem::general(
                "/etc/resolv.conf does not point at systemd-resolved's stub, so dnsmasq would not pass questions to it. This way needs resolved's stub mode.",
            ));
        }
        problems
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &Own, _seen: &Seen, facts: &Facts) -> Plan {
        let mut steps = Vec::new();
        let file = resolved_text(&new.servers, new.dnssec);
        let anchors = new.dnssec.then(anchors_text);
        if facts.resolved_file.as_deref() != Some(file.as_str()) || facts.anchors_file != anchors {
            let mut step = Step::new("Give the router's resolver the servers to ask over TLS, and restart it")
                .run(Command::write_file(RESOLVED_FILE, file));
            match (anchors, &facts.anchors_file) {
                (Some(text), now) if now.as_deref() != Some(text.as_str()) => step = step.run(Command::write_file(ANCHORS_FILE, text)),
                (None, Some(_)) => step = step.run(Command::remove_file(ANCHORS_FILE)),
                _ => {}
            }
            let restart = || Command::program("systemctl", &["restart", "systemd-resolved.service"]);
            steps.push(step.run(restart()).undo(restart()).notice("Name lookups stop for a second or two while the resolver restarts."));
        }
        steps.extend(common::shared_steps(new, ASK_THE_RESOLVER, &facts.dnsmasq, true));
        Plan::new(steps)
    }

    /// Take DNS over TLS off the router's resolver: remove resolved's
    /// drop-in and the trust anchors, if they are there, and restart it, so
    /// it asks the uplink's servers again.
    fn stop(&self, _settings: &Settings, _own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Step> {
        let mut step = Step::new("Take DNS over TLS off the router's resolver, and restart it");
        if facts.resolved_file.is_some() {
            step = step.run(Command::remove_file(RESOLVED_FILE));
        }
        if facts.anchors_file.is_some() {
            step = step.run(Command::remove_file(ANCHORS_FILE));
        }
        if step.commands.is_empty() {
            return Vec::new();
        }
        let restart = || Command::program("systemctl", &["restart", "systemd-resolved.service"]);
        vec![step.run(restart()).undo(restart()).notice("Name lookups stop for a second or two while the resolver restarts.")]
    }
}

/// resolved's drop-in. Every server has a checked address and a checked
/// name, so `DNS=` can only hold `address#name` words.
fn resolved_text(servers: &[Server], dnssec: bool) -> String {
    let entries: Vec<String> = servers
        .iter()
        .map(|s| match &s.name {
            Some(name) => format!("{}#{name}", s.address),
            None => s.address.to_string(),
        })
        .collect();
    let mut lines = vec![
        "# Written by wick-router (name lookup, DNS over TLS). wickd rewrites it; change it on the Name lookup page.".to_string(),
        "[Resolve]".to_string(),
        format!("DNS={}", entries.join(" ")),
        "DNSOverTLS=yes".to_string(),
        "Domains=~.".to_string(),
    ];
    if dnssec {
        lines.push("DNSSEC=yes".to_string());
    }
    lines.join("\n") + "\n"
}

/// The trust anchors file: one DS record per root key
/// (dnssec-trust-anchors.d(5); `;` starts a comment).
fn anchors_text() -> String {
    let mut text =
        "; Written by wick-router (name lookup). The root zone's keys, as IANA publishes them (data.iana.org/root-anchors).\n".to_string();
    for (tag, digest) in ROOT_ANCHORS {
        text.push_str(&format!(". IN DS {tag} 8 2 {digest}\n"));
    }
    text
}

/// Does a drop-in this way wrote check signatures?
fn checks_signatures(text: &str) -> bool {
    text.lines().any(|l| l.trim() == "DNSSEC=yes")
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
    use super::super::dnsmasq_common::{time_text, TIME_FILE};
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
    fn dnssec_through_resolved_writes_dnssec_yes_and_both_root_keys() {
        let proposal = propose(&running("yes"), &[("dnssec", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert!(step.commands[0].shown().ends_with("Domains=~.\nDNSSEC=yes\n"), "{}", step.commands[0].shown());
        let anchors = step.commands[1].shown();
        assert!(anchors.starts_with("write /etc/dnssec-trust-anchors.d/wick.positive:"), "{anchors}");
        assert!(anchors.contains(". IN DS 20326 8 2 E06D44B8") && anchors.contains(". IN DS 38696 8 2 683D2D0A"), "{anchors}");
        assert_eq!(step.commands[2].shown(), "systemctl restart systemd-resolved.service");
        assert!(read_drop_in_back(&step.commands[0].shown()), "the switch reads back from resolved's file");
    }

    fn read_drop_in_back(shown: &str) -> bool {
        checks_signatures(shown.split_once(':').map(|(_, text)| text).unwrap_or_default())
    }

    /// The simulated board after this way was applied there: its files are
    /// on the board, so a handover away can be applied and undone for real.
    fn board_running_dot() -> Simulated {
        let board = Simulated::new();
        let dot = WAY;
        let files = [
            (RESOLVED_FILE, RESOLVED.to_string()),
            (TIME_FILE, time_text()),
            (dnsmasq::DROP_IN, dnsmasq::drop_in()),
            (super::super::DROP_IN, super::super::dnsmasq_common::drop_in_text(&Settings::default(), ASK_THE_RESOLVER)),
        ];
        for (path, text) in files {
            assert!(board.run(&dot, &Command::write_file(path, text)).is_ok(), "{path}");
        }
        board
    }

    #[test]
    fn handing_back_to_plain_dns_stops_dns_over_tls_as_this_way_then_starts_the_plain_way() {
        let board = board_running_dot();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        assert_eq!(concept.way().map(|w| w.id), Some("resolved-dot"));
        let proposal = propose(&concept, &[("way", "upstream"), ("servers", "9.9.9.9")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let first = &proposal.plan().steps[0];
        assert_eq!(first.way().map(|w| w.id), Some("resolved-dot"), "the stop runs as this way");
        assert_eq!(
            first.commands.iter().map(Command::short).collect::<Vec<_>>(),
            ["remove /etc/systemd/resolved.conf.d/wick.conf", "systemctl restart systemd-resolved.service"]
        );
        assert!(proposal.plan().steps[1..].iter().all(|s| s.way().is_none()), "the plain way's start runs as the plan's way");
        let shown: Vec<String> = proposal.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::short)).collect();
        assert!(
            shown.contains(&"remove /etc/systemd/timesyncd.conf.d/wick-name-lookup.conf".to_string()),
            "nothing needs the clock's way out now: {shown:?}"
        );
        let journal = crate::journal::Journal::in_memory();
        let pending = crate::applier::Pending::nowhere();
        let way = *proposal.way().unwrap_or(&WAY);
        let applied =
            crate::applier::apply(&board, &journal, &pending, "p-back", &way, proposal.plan()).unwrap_or_else(|f| panic!("{}", f.says));
        assert_eq!(board.file(RESOLVED_FILE), None);
        assert!(board.file(super::super::DROP_IN).is_some_and(|f| f.contains("server=9.9.9.9")));
        assert!(crate::applier::undo(&board, &journal, &pending, applied, "nobody pressed Keep").complete());
        assert_eq!(board.file(RESOLVED_FILE).as_deref(), Some(RESOLVED), "undo put DNS over TLS back, as this way");
        assert!(board.file(super::super::DROP_IN).is_some_and(|f| !f.contains("server=9.9.9.9")));
    }

    #[test]
    fn resolveds_file_reads_back_its_servers() {
        let servers = read_resolved(RESOLVED);
        assert_eq!(servers.len(), 1);
        assert_eq!(resolved_text(&servers, false), RESOLVED);
        assert!(read_resolved("[Resolve]\nDNS=9.9.9.9#-bad x\n").is_empty());
    }
}
