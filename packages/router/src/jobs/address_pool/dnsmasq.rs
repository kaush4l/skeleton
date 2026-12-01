//! The standalone dnsmasq way of running the address pool.
//!
//! For a machine whose home network is not a NetworkManager "shared"
//! profile, or when the owner wants to choose the range and the lease time
//! (NetworkManager before 1.52 cannot): wickd writes a dnsmasq configuration
//! of its own and one dnsmasq runs per home network, as the systemd unit
//! `wick-dnsmasq@<interface>.service`.
//!
//! Its files, one set per interface (`<if>` is the home bridge, `br-wick`
//! unless the settings file says otherwise):
//!
//! - `/etc/wick-dnsmasq/<if>.conf`: the interface, the range and the lease
//!   time; the lease file and the fixed-address file it uses; two lines that
//!   make dnsmasq ignore a device calling itself `wpad`.
//! - `/etc/wick-dnsmasq/<if>.hosts`: one fixed address per line
//!   (`<mac>,<address>[,<name>]`, dnsmasq's `dhcp-hostsfile`), which dnsmasq
//!   re-reads when it gets SIGHUP (`systemctl reload`), without dropping
//!   anyone.
//! - `/var/lib/wick-dnsmasq/<if>.leases`: who has which address now.
//!
//! The unit file is a **need**, not something this way writes: the guide
//! (`docs/manual/address-pool.md`, "The ways") gives it, to copy to
//! `/etc/systemd/system/wick-dnsmasq@.service`. Until it is there, this way
//! cannot be active, and the page says so.
//!
//! Like NetworkManager's shared mode, this dnsmasq also answers name lookups
//! on the home network, passing them on to the router's own resolver.
//!
//! What Apply does: a change to the range or the lease time writes the
//! configuration and restarts this dnsmasq (high impact: devices asking for
//! an address wait while it starts, and a wrong range changes what every
//! device gets). A change to the fixed addresses alone writes the hosts file
//! and reloads (low impact, as declared: dnsmasq re-reads the list and
//! nobody is dropped; the job already refused a fixed address another device
//! holds). Undo puts the old files back and restarts or reloads again.
//!
//! This way has not run on the board yet (the board uses NetworkManager's
//! shared mode); it is tested with hand-written answers.

use std::net::{IpAddr, Ipv4Addr};

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{router_names, AddressPool, Fixed, Seen, Settings};
use crate::net::{is_interface_name, Cidr};
use crate::programs::{dnsmasq, ip};

/// The home bridge this way serves, when the settings name none.
const DEFAULT_INTERFACE: &str = "br-wick";

/// The unit every instance runs from. The owner installs it (a need).
const UNIT_FILE: &str = "/etc/systemd/system/wick-dnsmasq@.service";

pub const WAY: WayAbout = WayAbout {
    job: "address-pool",
    id: "dnsmasq",
    title: "dnsmasq of its own",
    trade_off: "You choose the range and the lease time, and a new fixed address needs only a reload (nobody drops); it needs its own systemd unit installed, and the home network must not also be a NetworkManager shared profile.",
    reads: &[
        ip::READ_ADDRESSES,
        dnsmasq::READ_OWN_LEASES,
        Allow::File { path: "/etc/wick-dnsmasq/*.conf" },
        Allow::File { path: "/etc/wick-dnsmasq/*.hosts" },
        Allow::File { path: "/etc/hostname" },
        Allow::Program { program: "systemctl", args: &["show", "-p", "ActiveState", "--value", "wick-dnsmasq@*.service"] },
    ],
    changes: &[
        Change::high(Allow::File { path: "/etc/wick-dnsmasq/*.conf" }, "sets the range and lease time every device gets"),
        Change::high(
            Allow::Program { program: "systemctl", args: &["restart", "wick-dnsmasq@*.service"] },
            "restarts the address pool: devices asking for an address wait a few seconds",
        ),
        Change::low(Allow::File { path: "/etc/wick-dnsmasq/*.hosts" }, "writes the fixed-address list; nothing reads it until a reload"),
        Change::low(
            Allow::Program { program: "systemctl", args: &["reload", "wick-dnsmasq@*.service"] },
            "makes dnsmasq re-read its fixed-address list; nobody is dropped",
        ),
    ],
    needs: &[
        Need { thing: Thing::Program("dnsmasq"), why: "is the address pool", install: "apt install dnsmasq-base" },
        Need {
            thing: Thing::File(UNIT_FILE),
            why: "starts one dnsmasq per home network",
            install: "copy the unit from the guide (Address pool, The ways) to /etc/systemd/system/wick-dnsmasq@.service",
        },
    ],
    source: file!(),
};

pub struct Dnsmasq;

/// This way's own setting: the home interface it serves. Kept in
/// `address-pool.json` under `way_settings`; empty means `br-wick`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    pub interface: String,
}

impl Own {
    fn interface(&self) -> &str {
        if self.interface.is_empty() {
            DEFAULT_INTERFACE
        } else {
            &self.interface
        }
    }
}

/// What only this way needs to know: its two files as they are now, and
/// whether its dnsmasq runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub conf: Option<String>,
    pub hosts: Option<String>,
    pub running: bool,
}

fn conf_path(interface: &str) -> String {
    format!("/etc/wick-dnsmasq/{interface}.conf")
}

fn hosts_path(interface: &str) -> String {
    format!("/etc/wick-dnsmasq/{interface}.hosts")
}

fn unit(interface: &str) -> String {
    format!("wick-dnsmasq@{interface}.service")
}

fn state(interface: &str) -> Look {
    Look::command("systemctl", &["show", "-p", "ActiveState", "--value", &unit(interface)])
}

impl Way<AddressPool> for Dnsmasq {
    type Own = Own;
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, own: &Own, _seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let interface = own.interface();
        vec![
            ip::addresses(),
            Look::file(&conf_path(interface)),
            Look::file(&hosts_path(interface)),
            dnsmasq::own_leases(interface),
            Look::file("/etc/hostname"),
            state(interface),
        ]
    }

    fn see(&self, _settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let interface = own.interface();
        let mut seen = Seen { source: format!("dnsmasq's own files for {interface}"), ..Seen::default() };
        let mut facts = Facts::default();
        let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
        seen.home = interfaces
            .iter()
            .find(|i| i.ifname == interface)
            .and_then(|i| i.addr_info.iter().find(|a| a.family == "inet"))
            .and_then(|a| Cidr::parse(&format!("{}/{}", a.local, a.prefixlen)));
        seen.bridge = Some(interface.to_string());
        match answers.get(&Look::file(&conf_path(interface))) {
            Some(Answer::Text(text)) => {
                if let Some((range, lease)) = read_range(text) {
                    seen.range = Some(range);
                    seen.lease_seconds = Some(lease);
                }
                facts.conf = Some(text.clone());
            }
            Some(Answer::Failed(why)) => seen.notes.push(format!("The configuration could not be read: {why}")),
            _ => {}
        }
        match answers.get(&Look::file(&hosts_path(interface))) {
            Some(Answer::Text(text)) => {
                seen.fixed = text.lines().filter_map(Fixed::from_dhcp_host).collect();
                facts.hosts = Some(text.clone());
            }
            Some(Answer::Failed(why)) => seen.notes.push(format!("The fixed-address file could not be read: {why}")),
            _ => {}
        }
        match answers.get(&dnsmasq::own_leases(interface)) {
            Some(Answer::Text(text)) => seen.leases = Some(dnsmasq::parse_leases(text)),
            Some(Answer::NoSuchFile) => seen.leases = Some(Vec::new()),
            Some(Answer::Failed(why)) => seen.notes.push(format!("The lease file could not be read: {why}")),
            None => {}
        }
        seen.router_names = router_names(answers.text(&Look::file("/etc/hostname")));
        facts.running = answers.text(&state(interface)).is_some_and(|s| s.trim() == "active");
        (seen, facts)
    }

    fn in_use(&self, _seen: &Seen, facts: &Facts) -> bool {
        facts.running
    }

    fn adopt(&self, seen: &Seen, _facts: &Facts) -> (Settings, Own) {
        let (first, last) = seen.range.map_or((None, None), |(a, b)| (Some(a), Some(b)));
        let settings =
            Settings { first, last, lease_seconds: seen.lease_seconds.unwrap_or(0), fixed: seen.fixed.clone(), tuning: Default::default() };
        (settings, Own { interface: DEFAULT_INTERFACE.to_string() })
    }

    fn check(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, _facts: &Facts) -> Vec<Problem> {
        if !is_interface_name(own.interface()) {
            return vec![Problem::general("The interface in address-pool.json (way_settings) must be a plain name like br-wick.")];
        }
        if seen.home.is_none() {
            return vec![Problem::general(format!("{} has no IPv4 address, so this dnsmasq has nothing to serve.", own.interface()))];
        }
        if new.first.is_none() || new.last.is_none() {
            return vec![Problem::about("first", "The dnsmasq way needs the first and last address to lend (it has no range of its own).")];
        }
        Vec::new()
    }

    fn plan(&self, _old: &Settings, new: &Settings, own: &Own, _seen: &Seen, facts: &Facts) -> Plan {
        let interface = own.interface();
        let (Some(first), Some(last)) = (new.first, new.last) else { return Plan::empty() };
        let conf = conf_file(interface, first, last, new.lease_seconds);
        let hosts = hosts_file(&new.fixed);
        let conf_changes = facts.conf.as_deref() != Some(conf.as_str());
        let hosts_changes = facts.hosts.as_deref() != Some(hosts.as_str());
        let service = unit(interface);
        if conf_changes {
            let mut step = Step::new(format!("Write the pool's settings for {interface} and restart its dnsmasq"))
                .run(Command::write_file(&conf_path(interface), conf));
            if hosts_changes {
                step = step.run(Command::write_file(&hosts_path(interface), hosts));
            }
            let step = step
                .run(Command::program("systemctl", &["restart", &service]))
                .undo(Command::program("systemctl", &["restart", &service]))
                .notice("The pool restarts: devices asking for an address now wait a few seconds; devices that have one keep it.");
            return Plan::new(vec![step]);
        }
        if hosts_changes {
            let step = Step::new(format!("Write the fixed addresses for {interface} and have dnsmasq re-read them"))
                .run(Command::write_file(&hosts_path(interface), hosts))
                .run(Command::program("systemctl", &["reload", &service]))
                .undo(Command::program("systemctl", &["reload", &service]));
            return Plan::new(vec![step]);
        }
        Plan::empty()
    }
}

/// The configuration for one interface. Every value is a checked type (an
/// interface name, two IPv4 addresses, a number).
fn conf_file(interface: &str, first: Ipv4Addr, last: Ipv4Addr, lease_seconds: u32) -> String {
    let range = if lease_seconds == 0 { format!("{first},{last}") } else { format!("{first},{last},{lease_seconds}") };
    [
        "# Written by wick-router (address pool, dnsmasq way). wickd rewrites it; change the pool on its page.".to_string(),
        format!("interface={interface}"),
        "except-interface=lo".into(),
        "bind-interfaces".into(),
        format!("dhcp-range={range}"),
        format!("dhcp-leasefile=/var/lib/wick-dnsmasq/{interface}.leases"),
        format!("dhcp-hostsfile=/etc/wick-dnsmasq/{interface}.hosts"),
        "dhcp-name-match=set:wpad-ignore,wpad".into(),
        "dhcp-ignore-names=tag:wpad-ignore".into(),
    ]
    .join("\n")
        + "\n"
}

/// The fixed-address list: one `<mac>,<address>[,<name>]` per line.
fn hosts_file(fixed: &[Fixed]) -> String {
    fixed.iter().map(|f| f.dhcp_host() + "\n").collect()
}

/// Read back `dhcp-range=first,last[,lease]` (no lease: dnsmasq's one hour).
fn read_range(conf: &str) -> Option<((Ipv4Addr, Ipv4Addr), u32)> {
    let value = conf.lines().find_map(|l| l.trim().strip_prefix("dhcp-range="))?;
    let parts: Vec<&str> = value.split(',').collect();
    let (first, last, lease) = match parts.as_slice() {
        [first, last] => (first, last, "3600"),
        [first, last, lease] => (first, last, *lease),
        _ => return None,
    };
    let lease = lease.parse().ok()?;
    match (first.parse::<IpAddr>().ok()?, last.parse::<IpAddr>().ok()?) {
        (IpAddr::V4(first), IpAddr::V4(last)) => Some(((first, last), lease)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    // Written by hand (synthetic): the board does not run this way. The
    // addresses come from the board's recording (`ip -j addr`).
    const CONF: &str = "# Written by wick-router (address pool, dnsmasq way). wickd rewrites it; change the pool on its page.\ninterface=br-wick\nexcept-interface=lo\nbind-interfaces\ndhcp-range=10.77.0.100,10.77.0.200,3600\ndhcp-leasefile=/var/lib/wick-dnsmasq/br-wick.leases\ndhcp-hostsfile=/etc/wick-dnsmasq/br-wick.hosts\ndhcp-name-match=set:wpad-ignore,wpad\ndhcp-ignore-names=tag:wpad-ignore\n";
    const HOSTS: &str = "02:00:00:00:00:0d,10.77.0.203,pixel-9\n";
    const LEASES: &str = "1796088963 02:00:00:00:00:0d 10.77.0.203 pixel-9 01:02:00:00:00:00:0d\n";

    /// A machine running this way: the board's recordings, with this way's
    /// files and its running dnsmasq; NetworkManager is not installed.
    fn board(way: &WayAbout, look: &Look) -> Answer {
        match look {
            Look::File { path } if path == "/etc/wick-dnsmasq/br-wick.conf" => Answer::Text(CONF.into()),
            Look::File { path } if path == "/etc/wick-dnsmasq/br-wick.hosts" => Answer::Text(HOSTS.into()),
            Look::File { path } if path == "/var/lib/wick-dnsmasq/br-wick.leases" => Answer::Text(LEASES.into()),
            _ if look == &state("br-wick") => Answer::Text("active\n".into()),
            _ => Simulated::new().look(way, look),
        }
    }

    fn running() -> Concept {
        let mut concept = super::super::concept();
        concept.probe(&|thing| thing != &Thing::Program("nmcli"));
        concept.adopt(&mut board);
        concept.look(&mut board);
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    #[test]
    fn without_networkmanager_this_way_is_adopted_with_its_range() {
        let concept = running();
        assert_eq!(concept.way().map(|w| w.id), Some("dnsmasq"));
        let settings = concept.settings();
        assert!(settings.contains("\"first\": \"10.77.0.100\"") && settings.contains("\"lease_seconds\": 3600"));
        assert!(settings.contains("\"interface\": \"br-wick\""));
        assert!(concept.page().labels().join("\n").contains("10.77.0.100 to 10.77.0.200"));
    }

    #[test]
    fn a_new_fixed_address_only_reloads_and_is_low_impact() {
        let proposal = propose(&running(), &[("fixed", "02:00:00:00:00:0d 10.77.0.203 pixel-9\n02:00:00:00:00:0e 10.77.0.60 tablet")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let shown: Vec<String> = step.commands.iter().map(Command::short).collect();
        assert_eq!(shown, ["write /etc/wick-dnsmasq/br-wick.hosts (2 lines)", "systemctl reload wick-dnsmasq@br-wick.service"]);
        assert_eq!(step.impact(), Impact::Low, "a reload drops nobody, as the declaration says");
    }

    #[test]
    fn a_new_range_rewrites_the_configuration_restarts_and_is_high_impact() {
        let proposal = propose(&running(), &[("first", "10.77.0.50"), ("last", "10.77.0.99")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert!(step.commands[0].shown().contains("dhcp-range=10.77.0.50,10.77.0.99,3600"));
        assert_eq!(step.commands.last().map(Command::shown).as_deref(), Some("systemctl restart wick-dnsmasq@br-wick.service"));
        assert_eq!(step.impact(), Impact::High);
    }

    #[test]
    fn this_way_needs_a_range_of_its_own() {
        let proposal = propose(&running(), &[("first", ""), ("last", "")]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("needs the first and last address")));
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        assert!(propose(&running(), &[("lease_seconds", "3600")]).plan().is_empty());
    }

    #[test]
    fn on_the_board_it_waits_for_its_unit_and_says_what_to_install() {
        let board = Simulated::new().without(Thing::File(UNIT_FILE));
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        let ways = concept.ways();
        let mine = ways.iter().find(|w| w.about.id == "dnsmasq");
        assert!(mine.is_some_and(|w| w.missing.iter().any(|n| n.install.contains("wick-dnsmasq@.service"))));
    }

    #[test]
    fn the_configuration_reads_back_its_range() {
        let conf = conf_file("br-wick", Ipv4Addr::new(10, 77, 0, 100), Ipv4Addr::new(10, 77, 0, 200), 0);
        assert_eq!(read_range(&conf), Some(((Ipv4Addr::new(10, 77, 0, 100), Ipv4Addr::new(10, 77, 0, 200)), 3600)));
        assert_eq!(conf, CONF.replace(",3600", ""));
    }
}
