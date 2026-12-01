//! The "upstream" way of name lookup: NetworkManager's dnsmasq asks the
//! servers you choose, in plain DNS.
//!
//! On the board, NetworkManager's shared mode runs dnsmasq for the home
//! bridge; it answers 10.77.0.1:53 on `br-wick` only. Without settings of
//! ours it reads `/etc/resolv.conf` and passes every question to the
//! router's own resolver (systemd-resolved's stub on 127.0.0.53), which asks
//! the uplink's servers (the hotel's 192.168.8.1 in the recording). With
//! servers chosen, this way adds `no-resolv` and one `server=` line each, so
//! dnsmasq asks them directly.
//!
//! What is read: the home profile, addresses and radios (to restart the
//! bridge and its access points), wick's shared drop-in, this job's own two
//! files, `resolvectl status` (where the router's resolver asks) and
//! `/etc/hostname`.
//!
//! What Apply does (the steps are built in the job's
//! [`super::dnsmasq_steps`], shared with the DNS-over-TLS way): local names
//! alone are one file write in wick's hosts folder, which dnsmasq re-reads
//! by itself; it is rated high, because a name pointed elsewhere sends
//! everyone at home there, so an agent's change waits for the owner
//! (round-2 judging, WB2-13). Anything else (servers, rebinding protection, the
//! cache, the local domain) changes this job's drop-in, which dnsmasq reads
//! only when it starts: the new file is checked with `dnsmasq --test`, then
//! written, then the home network is brought up again and hostapd
//! restarted for its access points (high impact). Undo puts the old files
//! back and restarts again.
//!
//! Plain DNS can be read and changed by anyone on the way (the hotel's
//! network, the provider). The other way of this job encrypts it.

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answers, Change, Look, Need, Plan, Problem, Thing, Way, WayAbout};

use super::dnsmasq_common::{self as common, DnsmasqFacts};
use super::{NameLookup, Seen, Settings};
use crate::programs::dnsmasq;
use crate::programs::{hostapd, ip, iw, nmcli, resolvectl};

pub const WAY: WayAbout = WayAbout {
    job: "name-lookup",
    id: "upstream",
    title: "NetworkManager's dnsmasq, plain DNS upstream",
    trade_off: "Nothing extra to install and the board already runs it; questions to the servers travel unencrypted, so the hotel or the provider can read them, and a change to anything but local names restarts the home network for a few seconds.",
    reads: &[
        nmcli::READ_PROFILE,
        ip::READ_ADDRESSES,
        iw::READ_DEVICES,
        dnsmasq::READ_DROP_IN,
        resolvectl::READ_STATUS,
        crate::programs::hostname::READ,
        Allow::File { path: crate::net::ADMIN_NAMES_FILE },
    ],
    changes: &[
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
            "sets the servers, the rebinding protection and the cache; a wrong server breaks every lookup at home",
        ),
        dnsmasq::MAKE_HOSTS_DIR,
        dnsmasq::MAKE_DHCP_HOSTS_DIR,
        dnsmasq::WRITE_DROP_IN,
        nmcli::BRING_UP,
        hostapd::RESTART,
    ],
    needs: &[
        Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the home network's dnsmasq", install: "apt install network-manager" },
        Need { thing: Thing::Program("dnsmasq"), why: "answers the home network's name questions", install: "apt install dnsmasq-base" },
    ],
    source: file!(),
};

pub struct Upstream;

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

/// Where this way sends what dnsmasq cannot answer itself: the servers in
/// the settings, as plain DNS (`no-resolv`, then one `server=` line each);
/// with none, nothing, so dnsmasq asks the router's own resolver as
/// `/etc/resolv.conf` says.
pub fn plain_servers(s: &Settings) -> Vec<String> {
    if s.servers.is_empty() {
        return Vec::new();
    }
    let mut lines = vec!["no-resolv".to_string()];
    lines.extend(s.servers.iter().map(|server| format!("server={}", server.address)));
    lines
}

impl Way<NameLookup> for Upstream {
    type Own = Own;
    type Facts = DnsmasqFacts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, own: &Own, _seen: &Seen, _facts: &DnsmasqFacts) -> Vec<Look> {
        common::dnsmasq_looks(own.profile())
    }

    fn see(&self, _settings: &Settings, own: &Own, answers: &Answers) -> (Seen, DnsmasqFacts) {
        let (mut seen, facts) = common::see_dnsmasq(answers, own.profile());
        seen.source = format!("NetworkManager profile {}, wick's dnsmasq files and resolvectl", own.profile());
        (seen, facts)
    }

    /// In use when wick's name-lookup drop-in is there and forwards to the
    /// plain servers this way wrote (`server=` lines): what its own file
    /// shows, never "the other way is not running" (CD-04). With no servers
    /// written, no way claims the job and the first that can run is used.
    fn in_use(&self, _seen: &Seen, facts: &DnsmasqFacts) -> bool {
        facts.drop_in.as_deref().is_some_and(|text| text.lines().any(|line| line.starts_with("server=")))
    }

    fn adopt(&self, seen: &Seen, _facts: &DnsmasqFacts) -> (Settings, Own) {
        (seen.written.clone().unwrap_or_default(), Own { profile: dnsmasq::DEFAULT_PROFILE.to_string() })
    }

    fn check(&self, _old: &Settings, _new: &Settings, _own: &Own, _seen: &Seen, facts: &DnsmasqFacts) -> Vec<Problem> {
        facts.home.problem().map(Problem::general).into_iter().collect()
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &Own, _seen: &Seen, facts: &DnsmasqFacts) -> Plan {
        Plan::new(common::dnsmasq_steps(new, &plain_servers(new), facts))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Answer, Command, Impact, Proposal};

    /// CD-04: the plain way claims the job only for what its own file
    /// shows (its drop-in forwards to servers it wrote), so the
    /// DNS-over-TLS way, or a third, never has to be "not running" for it.
    #[test]
    fn the_plain_way_says_it_runs_only_when_its_own_drop_in_names_servers() {
        let seen = Seen::default();
        let with = |drop_in: Option<&str>| DnsmasqFacts { drop_in: drop_in.map(str::to_string), ..DnsmasqFacts::default() };
        assert!(!Upstream.in_use(&seen, &with(None)), "no drop-in of wick's");
        assert!(!Upstream.in_use(&seen, &with(Some("domain-needed\nlocal=/home.arpa/\n"))), "a drop-in that forwards nowhere of its own");
        assert!(Upstream.in_use(&seen, &with(Some("domain-needed\nno-resolv\nserver=9.9.9.9\n"))));
        let s = Settings {
            servers: vec![super::super::Server { address: "9.9.9.9".parse().unwrap_or(std::net::IpAddr::from([9, 9, 9, 9])), name: None }],
            ..Settings::default()
        };
        assert_eq!(plain_servers(&s), ["no-resolv", "server=9.9.9.9"]);
        assert!(plain_servers(&Settings::default()).is_empty(), "no servers: dnsmasq asks the router's resolver");
    }

    fn adopted() -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    /// The board after wick wrote both files once (synthetic answers).
    fn written(drop_in: String, hosts: &'static str) -> Concept {
        let board = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == dnsmasq::DROP_IN => Answer::Text(dnsmasq::drop_in()),
            Look::File { path } if path == super::super::DROP_IN => Answer::Text(drop_in.clone()),
            Look::File { path } if path == super::super::HOSTS_FILE => Answer::Text(hosts.into()),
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

    fn short(proposal: &Proposal) -> Vec<String> {
        proposal.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::short)).collect()
    }

    const DEFAULT_DROP_IN: &str = "# Written by wick-router (name lookup). wickd rewrites it; change it on the Name lookup page.\ndomain-needed\nbogus-priv\nlocal=/home.arpa/\ndomain=home.arpa\ncache-size=150\n";

    const NO_NAMES: &str = "# Written by wick-router (name lookup). Local names; change them on the Name lookup page.\n";

    #[test]
    fn the_board_is_adopted_as_it_runs_with_the_hotels_server_shown() {
        let concept = adopted();
        assert_eq!(concept.way().map(|w| w.id), Some("upstream"));
        let text = concept.page().labels().join("\n");
        assert!(text
            .contains("10.77.0.1 on br-wick (no IPv6 address there: the Next-generation addresses page gives one); the home network only"));
        assert!(text.contains("asks 192.168.8.1 (wlx020000000a90)"), "{text}");
        assert!(text.contains("readable on the way") && text.contains("off (wick has written no settings yet)"));
    }

    #[test]
    fn choosing_servers_checks_the_file_writes_it_and_restarts_once_at_high_impact() {
        let proposal = propose(&adopted(), &[("servers", "9.9.9.9\n149.112.112.112"), ("rebinding_protection", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(
            short(&proposal),
            [
                "write /var/lib/wick-name-lookup/check.conf (10 lines)",
                "dnsmasq --test --conf-file=/var/lib/wick-name-lookup/check.conf",
                "write /etc/wick/dnsmasq/hosts.d/wick-folder (0 lines)",
                "write /etc/wick/dnsmasq/dhcp-hosts.d/wick-folder (0 lines)",
                "write /etc/NetworkManager/dnsmasq-shared.d/wick.conf (6 lines)",
                "write /etc/NetworkManager/dnsmasq-shared.d/wick-name-lookup.conf (10 lines)",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service",
            ]
        );
        let step = &proposal.plan().steps[0];
        assert!(step.commands[5].shown().contains("stop-dns-rebind\nno-resolv\nserver=9.9.9.9\nserver=149.112.112.112\n"));
        let undo: Vec<String> = step.undo.iter().map(Command::shown).collect();
        assert_eq!(undo, ["nmcli connection up wick-lan", "systemctl restart hostapd@wlp3s0.service"]);
        assert_eq!(step.impact(), Impact::High);
    }

    #[test]
    fn once_written_a_new_local_name_is_one_write_that_waits_for_the_owner_when_an_agent_asks() {
        let concept = written(DEFAULT_DROP_IN.into(), NO_NAMES);
        let proposal = propose(&concept, &[("local_names", "printer 10.77.0.50")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(short(&proposal), ["write /etc/wick/dnsmasq/hosts.d/name-lookup (2 lines)"]);
        assert!(proposal.plan().steps[0].commands[0].shown().ends_with("10.77.0.50 printer.home.arpa printer\n"));
        assert_eq!(proposal.impact(), Impact::High, "a local name can send everyone elsewhere, so an agent cannot do it alone (WB2-13)");
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        let concept = written(DEFAULT_DROP_IN.into(), NO_NAMES);
        assert!(concept.settings().contains("\"rebinding_protection\": false"));
        let proposal = propose(&concept, &[("servers", "")]);
        assert!(proposal.is_ready() && proposal.plan().is_empty(), "{:?}", proposal.plan());
    }

    #[test]
    fn changing_the_cache_is_an_advanced_change_and_restarts() {
        let concept = written(DEFAULT_DROP_IN.into(), NO_NAMES);
        let proposal = propose(&concept, &[("names_remembered", "1000")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert!(short(&proposal).contains(&"nmcli connection up wick-lan".to_string()));
        assert_eq!(proposal.advanced_changes(), ["Names remembered"]);
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn a_dash_or_a_new_line_can_never_reach_a_file() {
        for (key, value) in
            [("servers", "-9.9.9.9"), ("local_names", "-x 10.77.0.5"), ("rebinding_exceptions", "x.example\nserver=1.1.1.1")]
        {
            assert!(!propose(&adopted(), &[(key, value)]).is_ready(), "{key}: {value:?}");
        }
    }
}
