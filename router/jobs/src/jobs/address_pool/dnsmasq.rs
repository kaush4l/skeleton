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
//!   make dnsmasq ignore a device calling itself `wpad`; then the owner's
//!   DHCP options for this network ([`super::options`]). It is checked first:
//!   a copy, `/etc/wick-dnsmasq/<if>.check`, goes through `dnsmasq --test`
//!   before the real file is written (docs/writing-a-job.md, rule 11).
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
//! **Handed over from NetworkManager** (the concept's handover seam,
//! architecture A67, A74): on a bridge NetworkManager still shares (it
//! keeps the bridge, the NAT, the names and the IPv6 announcements), the
//! NetworkManager way's stop has already written its drop-in
//! `wick-no-pool-<if>.conf` (its dnsmasq ignores DHCP there) and brought
//! the bridge up again; this way's start then writes its own files, with
//! NetworkManager's leases carried across so every device keeps its
//! address, and starts its unit (`systemctl enable --now`). Each half runs
//! with its own way's declaration, so this way never runs NetworkManager's
//! commands (round-3 judging, CD3-03). While NetworkManager shares the
//! bridge, this dnsmasq lends the addresses only: `port=0` (no name server:
//! NetworkManager's answers on the router's address), so it must name that
//! name server itself (`dhcp-option=option:dns-server,<router>`): dnsmasq
//! names itself only when it answers names on port 53. Once the bridge is
//! out of shared mode (the home network's routed way), its next plan drops
//! `port=0` and answers names too. Its stop, handing back, is
//! `systemctl disable --now` its unit; its files stay for a return.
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

use super::options::{self, DhcpOption};
use super::{nm_shared, AddressPool, Fixed, Seen, Settings};
use crate::net::{is_interface_name, Cidr};
use crate::programs::service_manager::{self as manager, Action};
use crate::programs::{chrony, dnsmasq, hostname, ip, nmcli, systemctl};

/// The home bridge this way serves, when the settings name none.
const DEFAULT_INTERFACE: &str = crate::networks::MAIN.bridge;

/// The unit every instance runs from. The owner installs it (a need).
pub const UNIT_FILE: &str = "/etc/systemd/system/wick-dnsmasq@.service";

/// The lease file this dnsmasq keeps, per interface. Taking the pool over writes
/// NetworkManager's leases there before it starts, so devices keep their
/// addresses.
pub const OWN_LEASES: &str = "/var/lib/wick-dnsmasq/*.leases";

pub const WAY: WayAbout = WayAbout {
    job: "address-pool",
    id: "dnsmasq",
    title: "dnsmasq of its own",
    trade_off: "You choose the range and the lease time, and a new fixed address needs only a reload (nobody drops); it needs its own systemd unit installed, and the home network must not also be a NetworkManager shared profile.",
    reads: &[
        chrony::READ_DROP_IN,
        chrony::READ_STATE,
        ip::READ_ADDRESSES,
        dnsmasq::READ_OWN_LEASES,
        Allow::File { path: "/etc/wick-dnsmasq/*.conf" },
        dnsmasq::READ_OWN_FIXED_ADDRESSES,
        hostname::READ,
        dnsmasq::READ_POOL_UNIT,
        dnsmasq::READ_NO_POOL,
        // Whether NetworkManager shares the bridge (then it answers names
        // and this dnsmasq lends only), and its leases, carried across
        // when this way takes the pool over.
        nmcli::READ_PROFILE,
        dnsmasq::READ_LEASES,
    ],
    changes: &[
        Change::low(Allow::File { path: "/etc/wick-dnsmasq/*.check" }, "writes a copy of the settings for dnsmasq to check; nothing uses it"),
        Change::low(
            Allow::Program { program: "dnsmasq", args: &["--test", "--conf-file=/etc/wick-dnsmasq/*.check"] },
            "checks the copy's spelling; it changes nothing",
        ),
        Change::high(Allow::File { path: "/etc/wick-dnsmasq/*.conf" }, "sets the range, lease time and options every device gets"),
        dnsmasq::RESTART_POOL_UNIT,
        Change::low(Allow::File { path: dnsmasq::OWN_FIXED_ADDRESSES }, "writes the fixed-address list; nothing reads it until a reload"),
        Change::low(
            Allow::Program { program: "systemctl", args: &["reload", "wick-dnsmasq@*.service"] },
            "makes dnsmasq re-read its fixed-address list; nobody is dropped",
        ),
        // Taking the pool over, and handing it back: only this way's own
        // lease file and unit (round-3 judging, CD3-03).
        Change::high(
            Allow::File { path: OWN_LEASES },
            "carries the addresses lent now over to this dnsmasq, which reads them when it starts",
        ),
        dnsmasq::ENABLE_POOL_UNIT,
        dnsmasq::DISABLE_POOL_UNIT,
        dnsmasq::MAKE_HOSTS_DIR,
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

/// What only this way needs to know: its two files as they are now,
/// whether its dnsmasq runs, and whether NetworkManager shares the bridge
/// (then NetworkManager's dnsmasq answers names there).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub conf: Option<String>,
    pub hosts: Option<String>,
    pub running: bool,
    /// NetworkManager's home profile on this bridge is in shared mode.
    pub shared_by_nm: bool,
    /// NetworkManager's dnsmasq was told not to lend on this bridge (the
    /// no-pool drop-in is there): the pool was handed to this way.
    pub handed_over: bool,
    /// NetworkManager's lease file on this bridge, while this way's
    /// dnsmasq does not run: its text, or why it could not be read. A
    /// missing file is no leases (`Ok("")`).
    pub nm_leases: Option<Result<String, String>>,
    /// The subnets the router serves the time to (a machine fact,
    /// `programs::chrony::served`): its network gets DHCP option 42.
    pub time_served: Vec<Cidr>,
}

fn conf_path(interface: &str) -> String {
    format!("/etc/wick-dnsmasq/{interface}.conf")
}

fn check_path(interface: &str) -> String {
    format!("/etc/wick-dnsmasq/{interface}.check")
}

/// `dnsmasq --test --conf-file=/etc/wick-dnsmasq/<if>.check`
pub fn check(interface: &str) -> Command {
    Command::program_with("dnsmasq", vec!["--test".into(), format!("--conf-file={}", check_path(interface))])
}

/// The lease file of this dnsmasq on one interface.
pub fn own_leases_path(interface: &str) -> String {
    OWN_LEASES.replace('*', interface)
}

/// The fixed-address file other jobs read too (`programs::dnsmasq`).
fn hosts_path(interface: &str) -> String {
    dnsmasq::own_fixed_addresses(interface)
}

fn unit(interface: &str) -> String {
    dnsmasq::pool_unit(interface)
}

fn state(interface: &str) -> Look {
    dnsmasq::pool_unit_state(interface)
}

impl Way<AddressPool> for Dnsmasq {
    type Own = Own;
    type Facts = Facts;
    /// NetworkManager's pool may be handed to this way and back (its
    /// `start` and `stop` below, the NetworkManager way's in `nm_shared`).
    const HANDOVER: bool = true;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Look> {
        let interface = own.interface();
        let mut looks = vec![
            ip::addresses(),
            Look::file(&conf_path(interface)),
            Look::file(&hosts_path(interface)),
            dnsmasq::own_leases(interface),
            hostname::look(),
            state(interface),
            Look::file(&dnsmasq::no_pool(interface)),
        ];
        looks.extend(chrony::looks());
        // Only the bridge wick makes has NetworkManager's home profile on
        // it (A33).
        if interface == DEFAULT_INTERFACE {
            looks.push(nmcli::profile(dnsmasq::DEFAULT_PROFILE));
        }
        if may_be_handed_the_pool(seen, facts) {
            looks.push(dnsmasq::leases(interface));
        }
        looks
    }

    fn see(&self, settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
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
        seen.router_names = hostname::router_names(answers.text(&hostname::look()));
        facts.running = systemctl::running(answers.get(&state(interface))) == Some(true);
        let home = dnsmasq::see_shared_home(answers, dnsmasq::DEFAULT_PROFILE);
        facts.shared_by_nm = home.shared && home.bridge.as_deref() == Some(interface);
        facts.handed_over = matches!(answers.get(&Look::file(&dnsmasq::no_pool(interface))), Some(Answer::Text(_)));
        facts.nm_leases = match answers.get(&dnsmasq::leases(interface)) {
            Some(Answer::Text(text)) => Some(Ok(text.clone())),
            Some(Answer::NoSuchFile) => Some(Ok(String::new())),
            Some(Answer::Failed(why)) => Some(Err(why.clone())),
            None => None,
        };
        facts.time_served = chrony::served(answers);
        if facts.conf.is_some() {
            let automatic = time_options(interface, &seen, &facts.time_served, &settings.options);
            seen.notes.extend(options::time_note(&automatic, facts.conf.as_deref()));
        }
        (seen, facts)
    }

    fn in_use(&self, _seen: &Seen, facts: &Facts) -> bool {
        facts.running
    }

    /// Take the pool over from NetworkManager, once its stop (run first,
    /// with its own declaration) has silenced its DHCP on the bridge and
    /// brought the bridge up again: write this way's files, with the
    /// fixed addresses and NetworkManager's leases carried across, and
    /// start its unit now and at every boot. One step, this way's own
    /// commands only (round-3 judging, CD3-03).
    fn start(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Result<Plan, Vec<Problem>> {
        let interface = own.interface();
        let problems = takeover_problems(interface, new, seen);
        if !problems.is_empty() {
            return Err(problems);
        }
        let leases = match &facts.nm_leases {
            Some(Ok(text)) => text.clone(),
            Some(Err(why)) => {
                return Err(vec![Problem::general(format!(
                    "NetworkManager's leases on {interface} could not be read ({why}); without them the new pool could lend an address a device holds."
                ))])
            }
            None => return Err(vec![Problem::general(format!("NetworkManager's leases on {interface} were not read yet. Open the page again."))]),
        };
        let router = match seen.home.map(|h| h.address) {
            Some(IpAddr::V4(router)) => router,
            _ => return Err(vec![Problem::general(format!("{interface} has no IPv4 address; the pool lends IPv4 addresses only."))]),
        };
        let new = &ranged(new, seen);
        let automatic = time_options(interface, seen, &facts.time_served, &new.options);
        let names_by = facts.shared_by_nm.then_some(router);
        let Some(conf) = conf_text(interface, new, names_by, &automatic) else { return Err(Vec::new()) };
        let step = names_folder(
            Step::new(format!("Start dnsmasq of its own on {interface}, from the fixed addresses and the leases lent now")),
            &conf,
        )
        .run(Command::write_file(&check_path(interface), conf.clone()))
        .run(check(interface))
        .run(Command::write_file(&conf_path(interface), conf))
        .run(Command::write_file(&hosts_path(interface), hosts_file(&new.fixed)))
        .run(Command::write_file(&own_leases_path(interface), leases))
        .run(dnsmasq::enable_pool_unit(interface))
        .undo(dnsmasq::disable_pool_unit(interface));
        let range =
            format!("{} to {}", new.first.map(|a| a.to_string()).unwrap_or_default(), new.last.map(|a| a.to_string()).unwrap_or_default());
        let names = if facts.shared_by_nm {
            format!(" NetworkManager keeps answering names on {router}; names devices give themselves are no longer answered by the router (give a name that matters a line on the Name lookup page).")
        } else {
            String::new()
        };
        Ok(Plan::new(vec![step.notice(format!(
            "wick-dnsmasq@{interface} lends addresses ({range}), starting from the leases lent now, so devices keep their addresses.{names}"
        ))]))
    }

    /// Hand the pool back to NetworkManager: stop this dnsmasq now and at
    /// boot. Its files stay, for a return. Undo starts it again.
    fn stop(&self, _settings: &Settings, own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Step> {
        if !facts.running {
            return Vec::new();
        }
        let interface = own.interface();
        vec![Step::new(format!("Stop dnsmasq of its own on {interface}, now and at boot; its files stay"))
            .run(dnsmasq::disable_pool_unit(interface))
            .undo(dnsmasq::enable_pool_unit(interface))
            .notice("Devices asking for an address wait until the next step's pool lends again (a few seconds).")]
    }

    fn adopt(&self, seen: &Seen, facts: &Facts) -> (Settings, Own) {
        let (first, last) = seen.range.map_or((None, None), |(a, b)| (Some(a), Some(b)));
        let options =
            options::owners_part(facts.conf.as_deref().unwrap_or_default()).lines().filter_map(options::from_dnsmasq_line).collect();
        let settings = Settings {
            first,
            last,
            lease_seconds: seen.lease_seconds.unwrap_or(0),
            fixed: seen.fixed.clone(),
            options,
            tuning: Default::default(),
        };
        (settings, Own { interface: DEFAULT_INTERFACE.to_string() })
    }

    fn check(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, _facts: &Facts) -> Vec<Problem> {
        if !is_interface_name(own.interface()) {
            return vec![Problem::general("The interface in address-pool.json (way_settings) must be a plain name like br-wick.")];
        }
        if seen.home.is_none() {
            return vec![Problem::general(format!("{} has no IPv4 address, so this dnsmasq has nothing to serve.", own.interface()))];
        }
        if ranged(new, seen).first.is_none() {
            return vec![Problem::about("first", NO_RANGE)];
        }
        Vec::new()
    }

    fn plan(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Plan {
        let interface = own.interface();
        let new = &ranged(new, seen);
        let automatic = time_options(interface, seen, &facts.time_served, &new.options);
        let Some(conf) = conf_text(interface, new, handed_over_router(seen, facts), &automatic) else { return Plan::empty() };
        let hosts = hosts_file(&new.fixed);
        let conf_changes = facts.conf.as_deref() != Some(conf.as_str());
        let hosts_changes = facts.hosts.as_deref() != Some(hosts.as_str());
        let service = unit(interface);
        if conf_changes {
            let mut step = names_folder(Step::new(format!("Write the pool's settings for {interface} and restart its dnsmasq")), &conf)
                .run(Command::write_file(&check_path(interface), conf.clone()))
                .run(check(interface))
                .run(Command::write_file(&conf_path(interface), conf));
            if hosts_changes {
                step = step.run(Command::write_file(&hosts_path(interface), hosts));
            }
            let step = step
                .run(manager::systemd(Action::Restart, &service))
                .undo(manager::systemd(Action::Restart, &service))
                .notice("The pool restarts: devices asking for an address now wait a few seconds; devices that have one keep it.");
            return Plan::new(vec![step]);
        }
        if hosts_changes {
            let step = Step::new(format!("Write the fixed addresses for {interface} and have dnsmasq re-read them"))
                .run(Command::write_file(&hosts_path(interface), hosts))
                .run(manager::systemd(Action::Reload, &service))
                .undo(manager::systemd(Action::Reload, &service));
            return Plan::new(vec![step]);
        }
        Plan::empty()
    }
}

/// May this way be handed the pool from NetworkManager? After its own
/// first round of questions (its `see` always names the bridge) and only
/// while its own dnsmasq does not run: then it also asks for
/// NetworkManager's leases, to carry them across. While it runs, they would
/// be asked for nothing.
fn may_be_handed_the_pool(seen: &Seen, facts: &Facts) -> bool {
    seen.bridge.is_some() && !facts.running
}

/// The router's address on the bridge, when NetworkManager answers names
/// there: it shares the bridge, and only lending was handed to this way
/// (its no-pool drop-in is there). Once the bridge leaves shared mode,
/// NetworkManager's dnsmasq is gone and this one answers names itself.
fn handed_over_router(seen: &Seen, facts: &Facts) -> Option<Ipv4Addr> {
    match (facts.shared_by_nm && facts.handed_over, seen.home.map(|h| h.address)) {
        (true, Some(IpAddr::V4(router))) => Some(router),
        _ => None,
    }
}

/// Why no range can be lent: neither one typed nor one worked out.
const NO_RANGE: &str = "Give the first and last address to lend: no range could be worked out from the network's address.";

/// The settings with the range to lend: the one typed, or, with both left
/// empty, the one NetworkManager's shared mode lends in this network
/// ([`nm_shared::networkmanager_range`]), so a pool handed over from it
/// lends the same addresses and devices keep theirs (round-5 UI-18). Both
/// stay empty when the network's address is not known.
fn ranged(new: &Settings, seen: &Seen) -> Settings {
    let mut ranged = new.clone();
    if let (None, None, Some((first, last))) = (new.first, new.last, seen.home.and_then(nm_shared::networkmanager_range)) {
        (ranged.first, ranged.last) = (Some(first), Some(last));
    }
    ranged
}

/// A configuration that answers names reads wick's names folder
/// (`hostsdir=`): the folder is made first (an empty marker file), so
/// dnsmasq finds it when it checks and starts.
fn names_folder(step: Step, conf: &str) -> Step {
    if conf.lines().any(|line| line == format!("hostsdir={}", dnsmasq::HOSTS_DIR)) {
        step.run(Command::write_file(dnsmasq::HOSTS_MARKER, ""))
    } else {
        step
    }
}

/// What must hold before this way takes the pool over on `interface`: a
/// range (typed, or NetworkManager's own), and every fixed address and option
/// on that one network (this dnsmasq serves one).
fn takeover_problems(interface: &str, new: &Settings, seen: &Seen) -> Vec<Problem> {
    let Some(network) = seen.home else {
        return vec![Problem::general(format!("{interface}'s address could not be read, so nothing can be planned."))];
    };
    let mut problems = Vec::new();
    if ranged(new, seen).first.is_none() {
        problems.push(Problem::about("first", NO_RANGE));
    }
    for fixed in new.fixed.iter().filter(|f| !network.contains(IpAddr::V4(f.address))) {
        problems.push(Problem::about(
            "fixed",
            format!(
                "dnsmasq of its own serves only {interface} ({network}); the fixed address {} is on another network. Remove it first.",
                fixed.address
            ),
        ));
    }
    for option in new.options.iter().filter(|o| o.network.as_str() != interface) {
        problems.push(Problem::about(
            "options",
            format!(
                "dnsmasq of its own serves only {interface}; the option for {} stays with NetworkManager. Remove it first.",
                option.network
            ),
        ));
    }
    problems
}

/// Option 42 for this way's one network while the time server serves it
/// (`options::time_options`).
fn time_options(interface: &str, seen: &Seen, served: &[Cidr], owners: &[DhcpOption]) -> Vec<DhcpOption> {
    let Some(IpAddr::V4(router)) = seen.home.map(|h| h.address) else { return Vec::new() };
    options::time_options(served, &[(interface.to_string(), router)], owners)
}

/// The configuration for one interface, from the settings: `None` without
/// a range (this way has none of its own). With `names_by` (the router's
/// address, when NetworkManager's dnsmasq answers names on the bridge) this
/// dnsmasq lends addresses only and names that name server itself.
/// `automatic`: wick's own options after the owner's (option 42 while the
/// time server runs), behind `options::AUTOMATIC_MARK`.
pub fn conf_text(interface: &str, new: &Settings, names_by: Option<Ipv4Addr>, automatic: &[DhcpOption]) -> Option<String> {
    let (first, last) = (new.first?, new.last?);
    let mut text = conf_file(interface, first, last, new.lease_seconds);
    if let Some(router) = names_by {
        text.push_str(
            "# NetworkManager's dnsmasq answers names here; this one lends addresses only (wick-no-pool drop-in).
",
        );
        text.push_str(
            "port=0
",
        );
        let owners_own = new.options.iter().any(|o| o.network.as_str() == interface && matches!(o.says, options::Says::NameServers(_)));
        if !owners_own {
            text.push_str(&format!(
                "dhcp-option=option:dns-server,{router}
"
            ));
        }
    } else {
        // It answers names itself: the names wick's jobs keep (local names,
        // the blocklist's exact names) are in wick's folder, which it
        // re-reads by itself, as NetworkManager's dnsmasq did (UI-35).
        text.push_str(&format!("hostsdir={}\n", dnsmasq::HOSTS_DIR));
    }
    let mine: Vec<&DhcpOption> = new.options.iter().filter(|o| o.network.as_str() == interface).collect();
    for option in mine {
        text.push_str(&option.dnsmasq_line());
        text.push('\n');
    }
    text.push_str(&options::automatic_text(automatic));
    Some(text)
}

/// The configuration's first lines for one interface. Every value is a
/// checked type (an interface name, two IPv4 addresses, a number).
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
pub fn hosts_file(fixed: &[Fixed]) -> String {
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
    use super::super::concept as this_job;
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::test_board::Board;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    // Written by hand (synthetic): the board does not run this way. The
    // addresses come from the board's recording (`ip -j addr`).
    /// The lines every configuration starts with.
    const FIRST_LINES: &str = "# Written by wick-router (address pool, dnsmasq way). wickd rewrites it; change the pool on its page.\ninterface=br-wick\nexcept-interface=lo\nbind-interfaces\ndhcp-range=10.77.0.100,10.77.0.200,3600\ndhcp-leasefile=/var/lib/wick-dnsmasq/br-wick.leases\ndhcp-hostsfile=/etc/wick-dnsmasq/br-wick.hosts\ndhcp-name-match=set:wpad-ignore,wpad\ndhcp-ignore-names=tag:wpad-ignore\n";
    /// The whole configuration of a pool that answers names (UI-35).
    const CONF: &str = "# Written by wick-router (address pool, dnsmasq way). wickd rewrites it; change the pool on its page.\ninterface=br-wick\nexcept-interface=lo\nbind-interfaces\ndhcp-range=10.77.0.100,10.77.0.200,3600\ndhcp-leasefile=/var/lib/wick-dnsmasq/br-wick.leases\ndhcp-hostsfile=/etc/wick-dnsmasq/br-wick.hosts\ndhcp-name-match=set:wpad-ignore,wpad\ndhcp-ignore-names=tag:wpad-ignore\nhostsdir=/etc/wick/dnsmasq/hosts.d\n";
    const HOSTS: &str = "02:00:00:00:00:0d,10.77.0.203,pixel-9\n";
    const LEASES: &str = "1796088963 02:00:00:00:00:0d 10.77.0.203 pixel-9 01:02:00:00:00:00:0d\n";

    /// A machine running this way: the board's recordings, with this way's
    /// files and its running dnsmasq; NetworkManager is not installed.
    fn board() -> Board {
        Board::recorded()
            .without(Thing::Program("nmcli"))
            .file("/etc/wick-dnsmasq/br-wick.conf", CONF)
            .file("/etc/wick-dnsmasq/br-wick.hosts", HOSTS)
            .file("/var/lib/wick-dnsmasq/br-wick.leases", LEASES)
            .answer(state("br-wick"), "active\n")
            .answer_with(nmcli::profile(dnsmasq::DEFAULT_PROFILE), Answer::Failed("nmcli is not installed".into()))
    }

    fn running() -> Concept {
        board().adopted(this_job())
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
        // The names folder first (it answers names), then the checked copy.
        assert!(step.commands[1].shown().contains("dhcp-range=10.77.0.50,10.77.0.99,3600"));
        assert_eq!(step.commands.last().map(Command::shown).as_deref(), Some("systemctl restart wick-dnsmasq@br-wick.service"));
        assert_eq!(step.impact(), Impact::High);
    }

    /// UI-18: with the range left empty this way lends the range
    /// NetworkManager's shared mode would lend in the network.
    #[test]
    fn an_empty_range_is_the_one_networkmanager_lends_in_the_network() {
        let proposal = propose(&running(), &[("first", ""), ("last", "")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert!(step.commands[1].shown().contains("dhcp-range=10.77.0.10,10.77.0.254,3600"), "{}", step.commands[1].shown());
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
    fn options_go_into_its_own_file_checked_first_and_read_back() {
        let proposal = propose(&running(), &[("options", "br-wick ntp 10.77.0.5\nbr-wick boot pxelinux.0 nas 10.77.0.5")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let shown: Vec<String> = proposal.plan().steps[0].commands.iter().map(Command::short).collect();
        assert_eq!(
            shown,
            [
                "write /etc/wick/dnsmasq/hosts.d/wick-folder (0 lines)",
                "write /etc/wick-dnsmasq/br-wick.check (12 lines)",
                "dnsmasq --test --conf-file=/etc/wick-dnsmasq/br-wick.check",
                "write /etc/wick-dnsmasq/br-wick.conf (12 lines)",
                "systemctl restart wick-dnsmasq@br-wick.service",
            ]
        );
        let conf = proposal.plan().steps[0].commands[3].shown();
        assert!(
            conf.ends_with("dhcp-option=tag:br-wick,option:ntp-server,10.77.0.5\ndhcp-boot=tag:br-wick,pxelinux.0,nas,10.77.0.5\n"),
            "{conf}"
        );
        let settings = Settings {
            first: Some(Ipv4Addr::new(10, 77, 0, 100)),
            last: Some(Ipv4Addr::new(10, 77, 0, 200)),
            options: vec![options::DhcpOption::parse("br-wick ntp 10.77.0.5").unwrap_or_else(|e| panic!("{e}"))],
            ..Settings::default()
        };
        let text = conf_text("br-wick", &settings, None, &[]).unwrap_or_default();
        let back: Vec<DhcpOption> = text.lines().filter_map(options::from_dnsmasq_line).collect();
        assert_eq!(back, settings.options);
    }

    #[test]
    fn an_option_for_another_network_is_refused_because_this_dnsmasq_serves_one() {
        let proposal = propose(&running(), &[("options", "br-guest ntp 10.78.0.1")]);
        assert!(
            proposal.problems().iter().any(|p| p.says.contains("not a network this pool serves (br-wick)")),
            "{:?}",
            proposal.problems()
        );
    }

    #[test]
    fn handed_over_from_networkmanager_it_lends_addresses_only_and_names_the_name_server() {
        let settings =
            Settings { first: Some(Ipv4Addr::new(10, 77, 0, 100)), last: Some(Ipv4Addr::new(10, 77, 0, 200)), ..Settings::default() };
        let conf = conf_text("br-wick", &settings, Some(Ipv4Addr::new(10, 77, 0, 1)), &[]).unwrap_or_default();
        assert!(conf.starts_with(&FIRST_LINES.replace(",3600", "")), "the first lines are the same as ever");
        assert!(!conf.contains("hostsdir="), "names are NetworkManager's to answer");
        assert!(conf.ends_with("port=0\ndhcp-option=option:dns-server,10.77.0.1\n"), "{conf}");
        let own_dns =
            Settings { options: vec![options::DhcpOption::parse("br-wick dns 192.0.2.53").unwrap_or_else(|e| panic!("{e}"))], ..settings };
        let conf = conf_text("br-wick", &own_dns, Some(Ipv4Addr::new(10, 77, 0, 1)), &[]).unwrap_or_default();
        assert!(
            !conf.contains("option:dns-server,10.77.0.1") && conf.contains("option:dns-server,192.0.2.53"),
            "the owner's name servers win"
        );
    }

    #[test]
    fn the_configuration_reads_back_its_range() {
        let conf = conf_file("br-wick", Ipv4Addr::new(10, 77, 0, 100), Ipv4Addr::new(10, 77, 0, 200), 0);
        assert_eq!(read_range(&conf), Some(((Ipv4Addr::new(10, 77, 0, 100), Ipv4Addr::new(10, 77, 0, 200)), 3600)));
        assert_eq!(conf, FIRST_LINES.replace(",3600", ""));
    }
}
