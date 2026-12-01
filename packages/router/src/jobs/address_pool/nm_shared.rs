//! The NetworkManager "shared" way of running the address pool.
//!
//! On the board, the home network is a NetworkManager profile (`wick-lan`,
//! bridge `br-wick`, address 10.77.0.1/24) in "shared" mode: NetworkManager
//! starts its own dnsmasq for the bridge, and that dnsmasq is the pool.
//!
//! **Fixed addresses** go in one file of wick's shared folder,
//! `/etc/wick/dnsmasq/dhcp-hosts.d/address-pool`, one
//! `<mac>,<address>[,<name>]` line each (docs/architecture.md, A24; the
//! folder and its rules are in [`crate::programs::dnsmasq`]). dnsmasq reads
//! new lines there by itself, so **adding** a fixed address is one
//! low-impact file write: nobody drops. Changing or removing one is not:
//! dnsmasq keeps a record it already read until it restarts (dnsmasq(8),
//! `--dhcp-hostsdir`), so that plan also restarts the home network (high
//! impact). The very first plan also turns the shared folders on, which
//! restarts the home network once. An older wick wrote fixed addresses into
//! `/etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf`; this
//! way still reads that file, and removes it (with a restart) the next time
//! the pool changes.
//!
//! **The range and the lease time.** NetworkManager before 1.52 (the board
//! runs 1.46) has no setting for them: it lends a range it works out from the
//! profile's address, for one hour (see [`networkmanager_range`]). So this
//! way asks `nmcli --version` first, reads only the profile fields that
//! version has, shows NetworkManager's own range, and refuses to change the
//! range or the lease, pointing at the dnsmasq way, which can. From 1.52 on
//! (`ipv4.shared-dhcp-range`, `ipv4.shared-dhcp-lease-time`) it reads and
//! changes them.
//!
//! What only this way has: its own setting, the profile's name ([`Own`],
//! `wick-lan` unless the settings file says otherwise), and its own facts
//! ([`Facts`]: the version, the profile's pool fields, the fixed-address
//! files as they are, and the shared home network: its bridge, its access
//! points and wick's drop-in).
//!
//! What Apply does, in up to two steps: write the fixed-address file (low
//! impact); then, only when it is needed, one high-impact step that turns
//! the folders on (the first time), removes the old file, changes the pool
//! fields (1.52 and later), brings the profile up again so its dnsmasq
//! restarts, and restarts hostapd for every access point in the bridge.
//! That last part matters: on the board, hostapd adds the radio to `br-wick`
//! itself, and bringing the profile up again can rebuild the bridge without
//! the radio. Undo puts the old files back, sets the old values, and brings
//! everything up again.

use std::net::{IpAddr, Ipv4Addr};

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{AddressPool, Fixed, Seen, Settings};
use crate::net::Cidr;
use crate::programs::dnsmasq::{self, SharedHome};
use crate::programs::nmcli::{self, Version, POOL_FIELDS_SINCE};
use crate::programs::{hostapd, hostname, ip, iw};

/// This way's file in wick's shared fixed-address folder. Named in
/// `programs/dnsmasq.rs`, because door forwarding and the home network
/// read it too.
const FIXED_FILE: &str = dnsmasq::FIXED_ADDRESSES;

/// Where an older wick kept fixed addresses (`dhcp-host=` lines in a
/// dnsmasq configuration file, read only when dnsmasq starts).
const OLD_FIXED_FILE: &str = dnsmasq::OLD_FIXED_ADDRESSES;

/// How long NetworkManager's shared mode lends an address when it is not
/// told otherwise: `--dhcp-range=%s,%s,60m` in
/// `src/core/dnsmasq/nm-dnsmasq-manager.c` (NetworkManager 1.46.0).
const NETWORKMANAGER_LEASE_SECONDS: u32 = 3600;

pub const WAY: WayAbout = WayAbout {
    job: "address-pool",
    id: "nm-shared",
    title: "NetworkManager shared mode (dnsmasq)",
    trade_off: "Nothing extra to install and it follows the home network's profile; a new fixed address needs no restart, but changing or removing one restarts the home network for a few seconds, and before NetworkManager 1.52 the range and lease are NetworkManager's own.",
    reads: &[
        nmcli::READ_VERSION,
        nmcli::READ_PROFILE,
        nmcli::READ_POOL,
        ip::READ_ADDRESSES,
        iw::READ_DEVICES,
        dnsmasq::READ_LEASES,
        dnsmasq::READ_DROP_IN,
        Allow::File { path: OLD_FIXED_FILE },
        hostname::READ,
    ],
    changes: &[
        Change::low(
            Allow::File { path: FIXED_FILE },
            "writes the fixed-address list; dnsmasq reads new lines by itself and nobody drops (an address another device holds is refused first)",
        ),
        Change::high(
            Allow::File { path: OLD_FIXED_FILE },
            "removes the fixed-address file an older wick wrote; dnsmasq forgets it when the home network restarts",
        ),
        dnsmasq::MAKE_HOSTS_DIR,
        dnsmasq::MAKE_DHCP_HOSTS_DIR,
        dnsmasq::WRITE_DROP_IN,
        Change::high(
            Allow::Program {
                program: "nmcli",
                args: &["connection", "modify", "*", "ipv4.shared-dhcp-range", "?", "ipv4.shared-dhcp-lease-time", "?"],
            },
            "changes the range and lease time every device gets",
        ),
        nmcli::BRING_UP,
        hostapd::RESTART,
    ],
    needs: &[
        Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the pool", install: "apt install network-manager" },
        Need { thing: Thing::Program("dnsmasq"), why: "is the pool NetworkManager starts", install: "apt install dnsmasq-base" },
    ],
    source: file!(),
};

pub struct NmShared;

/// This way's own setting: the NetworkManager profile of the home network.
/// Kept in `address-pool.json` under `way_settings`; empty means `wick-lan`.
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

/// What only this way needs to know from the machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// NetworkManager's version, if `nmcli --version` could be read.
    pub version: Option<Version>,
    /// The profile's pool fields (1.52 and later): the range as written
    /// (`first,last` or empty) and the lease (0: the default).
    pub pool: Option<(String, u32)>,
    /// The fixed-address file as it is now (`None`: there is none).
    pub fixed_file: Option<String>,
    /// The fixed addresses dnsmasq has read now: this way's file, and the
    /// old file if it is still there.
    pub fixed_now: Vec<Fixed>,
    /// The older wick's fixed-address file, if it is still there.
    pub old_file: Option<String>,
    /// The shared home network: profile, bridge, access points, drop-in.
    pub home: SharedHome,
}

impl Facts {
    /// Does this NetworkManager have the pool fields?
    fn has_pool_fields(&self) -> bool {
        self.version.is_some_and(|v| v >= POOL_FIELDS_SINCE)
    }
}

/// The range NetworkManager's shared mode lends when it is not told one,
/// worked out the way NetworkManager 1.46.0 does it
/// (`nm_dnsmasq_utils_get_range`, `src/core/dnsmasq/nm-dnsmasq-utils.c`):
///
/// - a prefix longer than /30 gets no pool; a shorter one than /24 is
///   treated as the /24 the router's address is in;
/// - the range is on the larger side of the router's address (above it when
///   the address is in the lower half of the network), skips up to 8
///   addresses next to the router (a tenth of that side) for fixed ones, and
///   holds at most 256 addresses.
///
/// For the board's 10.77.0.1/24 that is 10.77.0.10 to 10.77.0.254.
pub fn networkmanager_range(home: Cidr) -> Option<(Ipv4Addr, Ipv4Addr)> {
    const MOST: u32 = 256;
    const RESERVED_MOST: u32 = 8;
    let IpAddr::V4(address) = home.address else { return None };
    if home.prefix > 30 {
        return None;
    }
    let prefix = home.prefix.max(24);
    let mask = u32::MAX << (32 - u32::from(prefix));
    let mut host = u32::from(address);
    if host == host & mask {
        host += 1;
    } else if host == host | !mask {
        host -= 1;
    }
    let first = (host & mask) + 1;
    let last = (host | !mask) - 1;
    // First and last share their network bits, so their middle is the
    // network plus the middle of their host bits.
    let mid = (host & mask) | (((first & !mask) + (last & !mask)) / 2);
    let (first, last) = if host > mid {
        let last = host - 1 - ((host - first) / 10).min(RESERVED_MOST);
        (first.max(last.saturating_sub(MOST)), last)
    } else {
        let first = host + 1 + ((last - host) / 10).min(RESERVED_MOST);
        (first, last.min(first.saturating_add(MOST)))
    };
    Some((Ipv4Addr::from(first), Ipv4Addr::from(last)))
}

impl Way<AddressPool> for NmShared {
    type Own = Own;
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Look> {
        let mut looks = dnsmasq::shared_home_looks(own.profile());
        looks.extend([nmcli::version(), Look::file(FIXED_FILE), Look::file(OLD_FIXED_FILE), hostname::look()]);
        if let Some(bridge) = &seen.bridge {
            looks.push(dnsmasq::leases(bridge));
        }
        // Asked only when this NetworkManager has the fields: asking for a
        // field it does not know fails the whole command.
        if facts.has_pool_fields() {
            looks.push(nmcli::pool(own.profile()));
        }
        looks
    }

    fn see(&self, _settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let profile = own.profile();
        let home = dnsmasq::see_shared_home(answers, profile);
        let mut seen = Seen {
            source: format!("NetworkManager profile {profile}"),
            home: home.home,
            bridge: home.bridge.clone(),
            notes: home.notes.clone(),
            ..Seen::default()
        };
        if answers.has(&nmcli::profile(profile)) && !home.shared && home.notes.is_empty() {
            seen.notes.push(format!("The profile {profile} is not in shared mode, so NetworkManager runs no pool for it."));
        }
        let mut facts = Facts { version: answers.text(&nmcli::version()).and_then(nmcli::parse_version), home, ..Facts::default() };
        if let Some(Answer::Text(text)) = answers.get(&nmcli::pool(profile)) {
            let fields = nmcli::parse_fields(text);
            let range = fields.get("ipv4.shared-dhcp-range").cloned().unwrap_or_default();
            let lease = fields.get("ipv4.shared-dhcp-lease-time").and_then(|v| v.parse().ok()).unwrap_or(0);
            facts.pool = Some((range, lease));
        }
        see_pool(&mut seen, &facts);
        match answers.get(&Look::file(FIXED_FILE)) {
            Some(Answer::Text(text)) => {
                facts.fixed_now = text.lines().filter_map(Fixed::from_dhcp_host).collect();
                facts.fixed_file = Some(text.clone());
            }
            Some(Answer::Failed(why)) => seen.notes.push(format!("The fixed-address file could not be read: {why}")),
            _ => {}
        }
        match answers.get(&Look::file(OLD_FIXED_FILE)) {
            Some(Answer::Text(text)) => {
                let old = text.lines().filter_map(|l| l.trim().strip_prefix("dhcp-host=")).filter_map(Fixed::from_dhcp_host);
                for fixed in old {
                    if !facts.fixed_now.iter().any(|f| f.mac == fixed.mac) {
                        facts.fixed_now.push(fixed);
                    }
                }
                facts.old_file = Some(text.clone());
            }
            Some(Answer::Failed(why)) => seen.notes.push(format!("The older fixed-address file could not be read: {why}")),
            _ => {}
        }
        seen.fixed = facts.fixed_now.clone();
        seen.router_names = hostname::router_names(answers.text(&hostname::look()));
        if let Some(bridge) = &seen.bridge {
            match answers.get(&dnsmasq::leases(bridge)) {
                Some(Answer::Text(text)) => seen.leases = Some(dnsmasq::parse_leases(text)),
                Some(Answer::Failed(why)) => seen.notes.push(format!("The lease file could not be read: {why}")),
                _ => {}
            }
        }
        (seen, facts)
    }

    fn in_use(&self, seen: &Seen, facts: &Facts) -> bool {
        facts.home.shared && seen.home.is_some()
    }

    fn adopt(&self, seen: &Seen, facts: &Facts) -> (Settings, Own) {
        let (first, last, lease_seconds) = match &facts.pool {
            Some((range, lease)) => {
                let (first, last) = parse_range(range);
                (first, last, *lease)
            }
            None => (None, None, 0),
        };
        let settings = Settings { first, last, lease_seconds, fixed: seen.fixed.clone(), tuning: Default::default() };
        (settings, Own { profile: dnsmasq::DEFAULT_PROFILE.to_string() })
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &Own, seen: &Seen, facts: &Facts) -> Vec<Problem> {
        if let Some(says) = facts.home.problem() {
            return vec![Problem::general(says)];
        }
        let wants_own_pool = new.first.is_some() || new.last.is_some() || new.lease_seconds != 0;
        if wants_own_pool && !facts.has_pool_fields() {
            let version = facts.version.map_or("of unknown version".to_string(), |v| v.to_string());
            let range = seen.range.map(|(a, b)| format!(" ({a} to {b}, for an hour)")).unwrap_or_default();
            let says = format!(
                "NetworkManager {version} chooses the range and the lease time itself{range}: it has no setting for them before version {POOL_FIELDS_SINCE}. Leave the range and lease empty (0) with this way, or use the dnsmasq way, which runs its own dnsmasq with the range and lease you choose."
            );
            return vec![Problem::about("first", says)];
        }
        Vec::new()
    }

    fn plan(&self, _old: &Settings, new: &Settings, own: &Own, _seen: &Seen, facts: &Facts) -> Plan {
        let profile = own.profile().to_string();
        let file = fixed_text(&new.fixed);
        let file_changes = facts.fixed_file.as_deref().map_or(!new.fixed.is_empty(), |current| current != file);
        // dnsmasq reads new lines by itself, but keeps every line it already
        // read until it restarts: a change or a removal needs a restart.
        let only_additions = facts.fixed_now.iter().all(|now| new.fixed.contains(now));
        let new_range = match (new.first, new.last) {
            (Some(first), Some(last)) => format!("{first},{last}"),
            _ => String::new(),
        };
        let (old_range, old_lease) = facts.pool.clone().unwrap_or_default();
        let pool_changes = facts.has_pool_fields() && (new_range != old_range || new.lease_seconds != old_lease);
        let folders_off = !facts.home.ready();
        let restart = pool_changes
            || facts.old_file.is_some()
            || (file_changes && !only_additions)
            || (folders_off && (file_changes || !new.fixed.is_empty()));
        let mut steps = Vec::new();
        if file_changes {
            steps.push(Step::new("Write the fixed addresses into wick's dnsmasq folder").run(Command::write_file(FIXED_FILE, file)));
        }
        if restart {
            steps.push(restart_step(&profile, new, &new_range, (&old_range, old_lease), pool_changes, facts));
        }
        Plan::new(steps)
    }
}

/// The one high-impact step: whatever needs dnsmasq to start again, then
/// the restart of the home network and its access points.
fn restart_step(profile: &str, new: &Settings, new_range: &str, old: (&str, u32), pool_changes: bool, facts: &Facts) -> Step {
    let modify = |range: &str, lease: u32| {
        let args = ["connection", "modify", profile, "ipv4.shared-dhcp-range", range, "ipv4.shared-dhcp-lease-time", &lease.to_string()]
            .map(String::from);
        Command::program_with("nmcli", args.to_vec())
    };
    let mut step = Step::new(format!("Restart the home network ({profile}) so its dnsmasq reads the pool again"));
    if !facts.home.ready() {
        for command in dnsmasq::folder_commands() {
            step = step.run(command);
        }
    }
    if facts.old_file.is_some() {
        step = step.run(Command::remove_file(OLD_FIXED_FILE));
    }
    if pool_changes {
        step = step.run(modify(new_range, new.lease_seconds)).undo(modify(old.0, old.1));
    }
    for command in facts.home.restart_commands() {
        step = step.run(command);
    }
    for command in facts.home.restart_commands() {
        step = step.undo(command);
    }
    step.notice(
        "The home network restarts: every device drops for a few seconds, and Wi-Fi devices too, because the access point is restarted to rejoin the bridge. Devices keep their addresses until their lease ends.",
    )
}

/// The range and lease lent now: the profile's own (1.52 and later, when
/// set), or NetworkManager's.
fn see_pool(seen: &mut Seen, facts: &Facts) {
    let configured = facts.pool.as_ref().and_then(|(range, lease)| match parse_range(range) {
        (Some(first), Some(last)) => Some(((first, last), *lease)),
        _ => None,
    });
    match configured {
        Some((range, lease)) => {
            seen.range = Some(range);
            seen.lease_seconds = Some(if lease == 0 { NETWORKMANAGER_LEASE_SECONDS } else { lease });
        }
        None => {
            seen.range = seen.home.and_then(networkmanager_range);
            seen.lease_seconds =
                Some(facts.pool.as_ref().map_or(0, |(_, lease)| *lease)).filter(|l| *l != 0).or(Some(NETWORKMANAGER_LEASE_SECONDS));
            let version = facts.version.map_or("NetworkManager".to_string(), |v| format!("NetworkManager {v}"));
            seen.chosen_by = Some(version);
        }
    }
}

/// `10.77.0.100,10.77.0.200` (or empty) into its two addresses.
fn parse_range(text: &str) -> (Option<Ipv4Addr>, Option<Ipv4Addr>) {
    match text.split_once(',') {
        Some((first, last)) => (first.trim().parse().ok(), last.trim().parse().ok()),
        None => (None, None),
    }
}

/// The fixed-address file: one `<mac>,<address>[,<name>]` line per device,
/// nothing else (the manual page documents no comments in these files).
/// Every value comes in a checked type (a unicast MAC, an IPv4 address, a
/// host name that is not reserved), so none can start a new line or a new
/// option. The `wpad` safety lines live in wick's drop-in, for every job.
fn fixed_text(fixed: &[Fixed]) -> String {
    fixed.iter().map(|f| f.dhcp_host() + "\n").collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    fn adopted() -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    /// The board after the folders were turned on, with one fixed address
    /// already in this way's file (synthetic: the board has not applied yet).
    fn folders_on() -> Concept {
        let board = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == dnsmasq::DROP_IN => Answer::Text(dnsmasq::drop_in()),
            Look::File { path } if path == FIXED_FILE => Answer::Text("02:00:00:00:00:0d,10.77.0.203,pixel-9\n".into()),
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

    fn shown(proposal: &Proposal) -> Vec<String> {
        proposal.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::short)).collect()
    }

    fn cidr(text: &str) -> Cidr {
        Cidr::parse(text).unwrap_or_else(|| panic!("{text}"))
    }

    #[test]
    fn networkmanager_lends_ten_to_254_of_the_boards_network() {
        let range = |home: &str| networkmanager_range(cidr(home)).map(|(a, b)| format!("{a}-{b}"));
        assert_eq!(range("10.77.0.1/24").as_deref(), Some("10.77.0.10-10.77.0.254"));
        assert_eq!(range("10.77.0.254/24").as_deref(), Some("10.77.0.1-10.77.0.245"), "below a router at the top");
        assert_eq!(range("192.168.0.100/16").as_deref(), Some("192.168.0.109-192.168.0.254"), "a /16 is treated as its /24");
        assert_eq!(range("10.0.0.1/31"), None, "too small for a pool");
    }

    #[test]
    fn the_board_pool_is_adopted_and_only_fields_1_46_has_are_asked() {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        let answers = concept.look(&mut |way, look| board.look(way, look));
        assert!(answers.iter().all(|(look, _)| !look.shown().contains("shared-dhcp")), "NetworkManager 1.46 has no pool fields");
        assert!(answers.iter().all(|(_, answer)| !matches!(answer, Answer::Failed(_))), "every question is one the board answers");
        let settings = concept.settings();
        assert!(settings.contains("\"first\": null") && settings.contains("\"lease_seconds\": 0"));
        assert!(settings.contains("\"way_settings\"") && settings.contains("\"profile\": \"wick-lan\""));
    }

    #[test]
    fn the_page_shows_networkmanagers_own_range_and_the_leases() {
        let text = adopted().page().labels().join("\n");
        assert!(text.contains("10.77.0.1/24") && text.contains("br-wick"));
        assert!(text.contains("10.77.0.10 to 10.77.0.254 (chosen by NetworkManager 1.46.0)"));
        assert!(text.contains("3600 s (chosen by NetworkManager 1.46.0)"));
        assert!(text.lines().any(|l| l == "3"), "three leases in the synthetic lease file");
    }

    #[test]
    fn a_range_or_lease_change_is_refused_and_points_at_the_dnsmasq_way() {
        let proposal = propose(&adopted(), &[("first", "10.77.0.100"), ("last", "10.77.0.200")]);
        let says = proposal.problems().iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" ");
        assert!(says.contains("NetworkManager 1.46.0 chooses the range") && says.contains("dnsmasq way"), "{says}");
        assert!(!propose(&adopted(), &[("lease_seconds", "3600")]).is_ready());
    }

    #[test]
    fn on_networkmanager_1_52_the_range_can_change() {
        let board = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| {
            if look == &nmcli::version() {
                Answer::Text("nmcli tool, version 1.52.0\n".into())
            } else if look == &nmcli::pool("wick-lan") {
                Answer::Text("ipv4.shared-dhcp-range:\nipv4.shared-dhcp-lease-time:0\n".into())
            } else if look == &Look::file(dnsmasq::DROP_IN) {
                Answer::Text(dnsmasq::drop_in())
            } else {
                board.look(way, look)
            }
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        let proposal = propose(&concept, &[("first", "10.77.0.100"), ("last", "10.77.0.200"), ("lease_seconds", "3600")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(
            shown(&proposal),
            [
                "nmcli connection modify wick-lan ipv4.shared-dhcp-range 10.77.0.100,10.77.0.200 ipv4.shared-dhcp-lease-time 3600",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service",
            ]
        );
        assert!(proposal.plan().steps[0].undo[0].shown().ends_with("ipv4.shared-dhcp-range '' ipv4.shared-dhcp-lease-time 0"));
    }

    #[test]
    fn the_first_fixed_address_on_the_board_also_turns_the_folders_on_once() {
        let proposal = propose(&adopted(), &[("fixed", "02:00:00:00:00:0e 10.77.0.50 tablet")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(
            shown(&proposal),
            [
                "write /etc/wick/dnsmasq/dhcp-hosts.d/address-pool (1 lines)",
                "write /etc/wick/dnsmasq/hosts.d/wick-folder (0 lines)",
                "write /etc/wick/dnsmasq/dhcp-hosts.d/wick-folder (0 lines)",
                "write /etc/NetworkManager/dnsmasq-shared.d/wick.conf (6 lines)",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service",
            ]
        );
        assert!(proposal.plan().steps[0].commands[0].shown().ends_with("02:00:00:00:00:0e,10.77.0.50,tablet\n"));
        assert_eq!(proposal.plan().steps[0].impact(), Impact::Low);
        let restart = &proposal.plan().steps[1];
        assert_eq!(restart.impact(), Impact::High, "bringing the bridge up restarts the home network");
        assert!(restart.notice.as_deref().is_some_and(|n| n.contains("Wi-Fi devices too")));
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn once_the_folders_are_on_a_new_fixed_address_is_one_low_impact_write() {
        let proposal = propose(&folders_on(), &[("fixed", "02:00:00:00:00:0d 10.77.0.203 pixel-9\n02:00:00:00:00:0e 10.77.0.50 tablet")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(shown(&proposal), ["write /etc/wick/dnsmasq/dhcp-hosts.d/address-pool (2 lines)"]);
        assert!(proposal.plan().steps[0].undo.is_empty(), "the applier puts the old file back; nothing to restart");
        assert_eq!(proposal.impact(), Impact::Low, "an agent may add a fixed address itself");
    }

    #[test]
    fn removing_or_changing_a_fixed_address_restarts_because_dnsmasq_keeps_what_it_read() {
        for typed in ["", "02:00:00:00:00:0d 10.77.0.204 pixel-9"] {
            let proposal = propose(&folders_on(), &[("fixed", typed)]);
            assert!(proposal.is_ready(), "{:?}", proposal.problems());
            let commands = shown(&proposal);
            assert_eq!(commands[0], format!("write /etc/wick/dnsmasq/dhcp-hosts.d/address-pool ({} lines)", typed.lines().count()));
            assert!(commands.contains(&"nmcli connection up wick-lan".to_string()), "{typed:?}: {commands:?}");
            assert_eq!(proposal.impact(), Impact::High);
        }
    }

    #[test]
    fn an_older_wicks_fixed_file_is_read_and_removed_with_a_restart() {
        let board = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == dnsmasq::DROP_IN => Answer::Text(dnsmasq::drop_in()),
            Look::File { path } if path == OLD_FIXED_FILE => {
                Answer::Text("# old\ndhcp-name-match=set:wpad-ignore,wpad\ndhcp-host=02:00:00:00:00:0d,10.77.0.203,pixel-9\n".into())
            }
            _ => board.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        assert!(concept.settings().contains("02:00:00:00:00:0d"), "the old file's fixed address is adopted");
        let proposal = propose(&concept, &[]);
        let commands = shown(&proposal);
        assert_eq!(commands[0], "write /etc/wick/dnsmasq/dhcp-hosts.d/address-pool (1 lines)");
        assert!(commands.contains(&format!("remove {OLD_FIXED_FILE}")) && commands.contains(&"nmcli connection up wick-lan".to_string()));
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        let proposal = propose(&adopted(), &[("lease_seconds", "0")]);
        assert!(proposal.is_ready() && proposal.plan().is_empty());
        let proposal = propose(&folders_on(), &[("fixed", "02:00:00:00:00:0d 10.77.0.203 pixel-9")]);
        assert!(proposal.is_ready() && proposal.plan().is_empty());
    }

    #[test]
    fn the_fixed_file_reads_back_what_it_wrote() {
        let fixed = vec![Fixed {
            mac: crate::net::Mac::parse("02:00:00:00:00:0d").unwrap_or_else(|e| panic!("{e}")),
            address: Ipv4Addr::new(10, 77, 0, 50),
            name: crate::net::HostName::parse("pixel-9").ok(),
        }];
        let text = fixed_text(&fixed);
        assert_eq!(text, "02:00:00:00:00:0d,10.77.0.50,pixel-9\n");
        let back: Vec<Fixed> = text.lines().filter_map(Fixed::from_dhcp_host).collect();
        assert_eq!(back, fixed);
    }
}
