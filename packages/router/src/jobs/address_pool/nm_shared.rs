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
//! **Other home networks.** Every other bridge NetworkManager keeps on disk
//! and runs in shared mode (the guest network `br-guest`, a VLAN's network)
//! has its own dnsmasq, started the same way. This way finds them in the
//! profile list, shows each one's pool (NetworkManager's own range, one
//! hour), lets fixed addresses sit on any of them (the one fixed-address
//! file is read by every shared dnsmasq, and each serves only its own
//! subnet), and restarts each one whose options change.
//!
//! **DHCP options** go in one more drop-in,
//! `/etc/NetworkManager/dnsmasq-shared.d/wick-dhcp-options.conf`, each line
//! limited to its network by the bridge's tag (see [`super::options`]).
//! dnsmasq reads it only when it starts, so a change is checked first
//! (`dnsmasq --test` on a copy), then restarts each network whose lines
//! changed (high impact). This works on NetworkManager 1.46: options are
//! not one of the things it fixes itself.
//!
//! **Handed over.** When the pool on the bridge was handed to the dnsmasq
//! way, the drop-in `wick-no-pool-<bridge>.conf` makes NetworkManager's
//! dnsmasq ignore DHCP there; this way then says it does not run the pool
//! (`Way::in_use` is a positive claim, A32). The move is the concept's
//! handover (A67, A74), each half with its own way's declaration (round-3
//! judging, CD3-03): this way's **stop** writes that drop-in, takes its own
//! fixed-address and options files off (they move into the dnsmasq way's
//! files) and brings the bridge up again with its access points; then the
//! dnsmasq way's start runs. Handing back, the dnsmasq way's stop turns its
//! unit off, then this way's **start** puts its files back, removes the
//! drop-in and brings the bridge up: NetworkManager lends again. Offered only
//! for `wick-lan` on `br-wick` (A33).
//!
//! What only this way has: its own setting, the profile's name ([`Own`],
//! `wick-lan` unless the settings file says otherwise), and its own facts
//! ([`Facts`]: the version, the profile's pool fields, the fixed-address
//! files as they are, the options file, the other shared networks, and the
//! shared home network: its bridge, its access points and wick's drop-in).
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

use super::options::{self, DhcpOption};
use super::{AddressPool, Fixed, OtherPool, Seen, Settings};
use crate::net::Cidr;
use crate::programs::dnsmasq::{self, SharedHome};
use crate::programs::nmcli::{self, Profile, Version, POOL_FIELDS_SINCE};
use crate::programs::{chrony, hostapd, hostname, ip, iw};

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
        chrony::READ_DROP_IN,
        chrony::READ_STATE,
        dnsmasq::READ_POOL_UNIT,
        nmcli::READ_VERSION,
        nmcli::READ_PROFILE,
        nmcli::READ_POOL,
        ip::READ_ADDRESSES,
        iw::READ_DEVICES,
        dnsmasq::READ_LEASES,
        dnsmasq::READ_DROP_IN,
        Allow::File { path: OLD_FIXED_FILE },
        hostname::READ,
        nmcli::READ_LIST,
        dnsmasq::READ_OPTIONS,
        dnsmasq::READ_NO_POOL,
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
        dnsmasq::RESTART_POOL_UNIT,
        dnsmasq::WRITE_OPTIONS_CHECK_COPY,
        dnsmasq::CHECK_OPTIONS,
        dnsmasq::WRITE_OPTIONS,
        // Handing the pool over and back: NetworkManager's dnsmasq stops
        // or starts lending on the bridge (its own drop-in folder only).
        dnsmasq::WRITE_NO_POOL,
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
    /// The options drop-in as it is now (`None`: there is none).
    pub options_file: Option<String>,
    /// NetworkManager's profile list.
    pub list: Vec<Profile>,
    /// The other shared home networks.
    pub others: Vec<OtherHome>,
    /// The pool on the main bridge was handed to the dnsmasq way: the
    /// no-pool drop-in for it is there.
    pub handed_over: bool,
    /// The subnets the router serves the time to (a machine fact,
    /// `programs::chrony::served`): their networks get DHCP option 42.
    pub time_served: Vec<Cidr>,
}

/// Another shared home network, as this way restarts it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OtherHome {
    pub profile: String,
    pub bridge: String,
    pub access_points: Vec<String>,
}

/// The other bridges NetworkManager keeps on disk and runs (the only ones
/// that can be shared), the main profile left out.
fn other_profiles<'a>(list: &'a [Profile], main: &str) -> Vec<&'a Profile> {
    nmcli::active_bridges_on_disk(list).into_iter().filter(|p| p.name != main).collect()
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
    /// The pool may be handed to the dnsmasq way and back (`stop` and
    /// `start` below; the dnsmasq way's in `dnsmasq`).
    const HANDOVER: bool = true;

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
        looks.extend([nmcli::list(), Look::file(dnsmasq::OPTIONS_DROP_IN)]);
        looks.extend(chrony::looks());
        if let Some(bridge) = &seen.bridge {
            looks.push(Look::file(&dnsmasq::no_pool(bridge)));
        }
        looks.extend(other_profiles(&facts.list, own.profile()).iter().map(|p| nmcli::profile(&p.name)));
        looks.extend(facts.others.iter().map(|o| dnsmasq::leases(&o.bridge)));
        looks
    }

    fn see(&self, settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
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
            facts.handed_over = matches!(answers.get(&Look::file(&dnsmasq::no_pool(bridge))), Some(Answer::Text(_)));
        }
        match answers.get(&Look::file(dnsmasq::OPTIONS_DROP_IN)) {
            Some(Answer::Text(text)) => facts.options_file = Some(text.clone()),
            Some(Answer::Failed(why)) => seen.notes.push(format!("The DHCP options file could not be read: {why}")),
            _ => {}
        }
        facts.list = answers.text(&nmcli::list()).map(nmcli::parse_list).unwrap_or_default();
        see_others(&mut seen, &mut facts, answers, profile);
        facts.time_served = chrony::served(answers);
        let automatic = options::time_options(&facts.time_served, &pool_networks(&facts, &seen), &settings.options);
        seen.notes.extend(options::time_note(&automatic, facts.options_file.as_deref()));
        (seen, facts)
    }

    fn in_use(&self, seen: &Seen, facts: &Facts) -> bool {
        // A positive claim (A32): NetworkManager's dnsmasq lends addresses
        // on the bridge, unless the pool there was handed over.
        facts.home.shared && seen.home.is_some() && !facts.handed_over
    }

    fn adopt(&self, seen: &Seen, facts: &Facts) -> (Settings, Own) {
        let (first, last, lease_seconds) = match &facts.pool {
            Some((range, lease)) => {
                let (first, last) = parse_range(range);
                (first, last, *lease)
            }
            None => (None, None, 0),
        };
        let options: Vec<DhcpOption> = options::owners_part(facts.options_file.as_deref().unwrap_or_default())
            .lines()
            .filter_map(options::from_dnsmasq_line)
            .collect();
        let settings = Settings { first, last, lease_seconds, fixed: seen.fixed.clone(), options, tuning: Default::default() };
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
                "NetworkManager {version} chooses the range and the lease time itself{range}: it has no setting for them before version {POOL_FIELDS_SINCE}. Leave the range and lease empty (0) with this way, or choose the dnsmasq way under Advanced details › Way: one handover plan moves the pool to a dnsmasq of its own, with the range and lease you choose."
            );
            // The problem sits at the setting the owner typed: the range, or
            // only the lease time (round-3 UI3-13).
            let at = if new.first.is_some() || new.last.is_some() { "first" } else { "lease_seconds" };
            return vec![Problem::about(at, says)];
        }
        Vec::new()
    }

    /// Hand the pool to the dnsmasq way: NetworkManager's dnsmasq stops
    /// lending on the bridge (the no-pool drop-in), this way's own files go
    /// (the dnsmasq way's start writes the fixed addresses and options into
    /// its own), and the bridge comes up again with its access points so
    /// NetworkManager's dnsmasq reads the drop-in. Only for the bridge wick
    /// makes (`wick-lan` on `br-wick`, A33). Undo puts the files back and
    /// brings the bridge up again: NetworkManager lends as before.
    fn stop(&self, _settings: &Settings, own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Step> {
        let home = &facts.home;
        let (false, Some(bridge), true) = (facts.handed_over, home.bridge.clone(), own.profile() == dnsmasq::DEFAULT_PROFILE) else {
            return Vec::new();
        };
        let mut step =
            Step::new(format!("NetworkManager stops lending addresses on {bridge}; it keeps the bridge, the names and the sharing"))
                .run(Command::write_file(&dnsmasq::no_pool(&bridge), dnsmasq::no_pool_text(&bridge)));
        if facts.fixed_file.is_some() {
            step = step.run(Command::remove_file(FIXED_FILE));
        }
        if facts.options_file.is_some() {
            step = step.run(Command::remove_file(dnsmasq::OPTIONS_DROP_IN));
        }
        let restarts = home.restart_commands();
        for command in &restarts {
            step = step.run(command.clone());
        }
        for command in restarts {
            step = step.undo(command);
        }
        vec![step.notice(
            "The home network restarts: every device drops for a few seconds, Wi-Fi devices too; the next step starts the new pool from the leases lent now.",
        )]
    }

    /// Take the pool back from the dnsmasq way, once its stop has turned
    /// its unit off: this way's fixed-address and options files back, the
    /// no-pool drop-in removed, the bridge up again. Planned as if the
    /// other dnsmasq had already stopped, so bringing the bridge up never
    /// starts it again. NetworkManager's dnsmasq does not know the leases
    /// the other one gave, but it pings an address before lending it
    /// (dnsmasq(8), `--no-ping` is not set) and accepts a device renewing a
    /// free address in its range, so devices keep theirs.
    fn start(&self, _old: &Settings, new: &Settings, _own: &Own, _seen: &Seen, facts: &Facts) -> Result<Plan, Vec<Problem>> {
        let home = SharedHome { pool_runs: false, ..facts.home.clone() };
        if let Some(says) = home.problem() {
            return Err(vec![Problem::general(says)]);
        }
        let Some(bridge) = home.bridge.clone() else { return Err(Vec::new()) };
        let mut step = Step::new(format!("NetworkManager lends addresses on {bridge} again ({})", home.profile));
        if !home.ready() {
            for command in dnsmasq::folder_commands() {
                step = step.run(command);
            }
        }
        if !new.fixed.is_empty() {
            step = step.run(Command::write_file(FIXED_FILE, fixed_text(&new.fixed)));
        }
        if !new.options.is_empty() {
            let text = options::file_text(&new.options);
            step = step
                .run(Command::write_file(dnsmasq::OPTIONS_CHECK_COPY, text.clone()))
                .run(dnsmasq::check_options())
                .run(Command::write_file(dnsmasq::OPTIONS_DROP_IN, text));
        }
        step = step.run(Command::remove_file(&dnsmasq::no_pool(&bridge)));
        let restarts = home.restart_commands();
        for command in &restarts {
            step = step.run(command.clone());
        }
        for command in restarts {
            step = step.undo(command);
        }
        Ok(Plan::new(vec![step.notice(
            "The home network restarts: every device drops for a few seconds, Wi-Fi devices too. Then NetworkManager lends the addresses again, in its own range for an hour; devices keep their addresses (it pings an address before lending it).",
        )]))
    }

    fn plan(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Plan {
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
        let automatic = options::time_options(&facts.time_served, &pool_networks(facts, seen), &new.options);
        let options = OptionsChange::of(new, &automatic, facts);
        let main_bridge = facts.home.bridge.clone().unwrap_or_default();
        let restart = pool_changes
            || facts.old_file.is_some()
            || (file_changes && !only_additions)
            || (folders_off && (file_changes || !new.fixed.is_empty()))
            || options.networks.contains(&main_bridge);
        let mut steps = Vec::new();
        if file_changes {
            steps.push(Step::new("Write the fixed addresses into wick's dnsmasq folder").run(Command::write_file(FIXED_FILE, file)));
        }
        let mut writes = options.commands();
        if restart {
            let first = std::mem::take(&mut writes);
            steps.push(restart_step(&profile, new, &new_range, (&old_range, old_lease), pool_changes, facts, first));
        }
        for other in facts.others.iter().filter(|o| options.networks.contains(&o.bridge)) {
            steps.push(restart_other_step(other, std::mem::take(&mut writes)));
        }
        if !writes.is_empty() {
            let step = writes.into_iter().fold(Step::new("Write the DHCP options"), Step::run);
            steps.push(step.notice("Nobody notices: no network that is up reads these lines."));
        }
        Plan::new(steps)
    }
}

/// What a change to the DHCP options does: the file's new text (`None`: no
/// options, so no file) and the bridges whose lines differ.
struct OptionsChange {
    text: Option<String>,
    changes: bool,
    networks: Vec<String>,
}

impl OptionsChange {
    /// The owner's options, then wick's `automatic` ones (option 42 while
    /// the time server runs).
    fn of(new: &Settings, automatic: &[DhcpOption], facts: &Facts) -> OptionsChange {
        let wanted = !new.options.is_empty() || !automatic.is_empty();
        let text = wanted.then(|| options::file_text(&new.options) + &options::automatic_text(automatic));
        let changes = text != facts.options_file;
        let networks = if changes {
            options::networks_changed(facts.options_file.as_deref().unwrap_or_default(), text.as_deref().unwrap_or_default())
        } else {
            Vec::new()
        };
        OptionsChange { text, changes, networks }
    }

    /// Check a copy, then write the file (or remove it when the list is
    /// empty). Nothing when nothing changes.
    fn commands(&self) -> Vec<Command> {
        match (&self.text, self.changes) {
            (_, false) => Vec::new(),
            (Some(text), true) => vec![
                Command::write_file(dnsmasq::OPTIONS_CHECK_COPY, text.clone()),
                dnsmasq::check_options(),
                Command::write_file(dnsmasq::OPTIONS_DROP_IN, text.clone()),
            ],
            (None, true) => vec![Command::remove_file(dnsmasq::OPTIONS_DROP_IN)],
        }
    }
}

/// Each network this pool lends on: its bridge and the router's IPv4
/// address there (the main one, then the others).
fn pool_networks(facts: &Facts, seen: &Seen) -> Vec<(String, Ipv4Addr)> {
    let v4 = |address: IpAddr| match address {
        IpAddr::V4(a) => Some(a),
        IpAddr::V6(_) => None,
    };
    let main = facts.home.bridge.clone().zip(facts.home.home.and_then(|h| v4(h.address)));
    let others = seen.others.iter().filter_map(|o| Some((o.bridge.clone(), v4(o.home.address)?)));
    main.into_iter().chain(others).collect()
}

/// Restart another shared network so its dnsmasq reads the new options,
/// after `first` (the options' writes, when this is the first such step).
fn restart_other_step(other: &OtherHome, first: Vec<Command>) -> Step {
    let restarts = nmcli::bring_up_bridge(&other.profile, &other.access_points);
    let mut step = Step::new(format!("Restart the network {} ({}) so its dnsmasq reads the new DHCP options", other.bridge, other.profile));
    for command in first.into_iter().chain(restarts.iter().cloned()) {
        step = step.run(command);
    }
    for command in restarts {
        step = step.undo(command);
    }
    step.notice(format!("Every device on {} drops for a few seconds; devices keep their addresses.", other.bridge))
}

/// The other bridges in shared mode: their pools for the page, and what
/// restarting them needs.
fn see_others(seen: &mut Seen, facts: &mut Facts, answers: &Answers, main: &str) {
    let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
    let radios = answers.text(&iw::devices()).map(iw::parse_devices).unwrap_or_default();
    for profile in other_profiles(&facts.list.clone(), main) {
        let Some(Answer::Text(text)) = answers.get(&nmcli::profile(&profile.name)) else { continue };
        let fields = nmcli::parse_fields(text);
        let get = |key: &str| fields.get(key).cloned().unwrap_or_default();
        let bridge = get("connection.interface-name");
        let home = Cidr::parse(get("ipv4.addresses").split(',').next().unwrap_or_default().trim());
        let (Some(home), true, true) = (home, get("ipv4.method") == "shared", crate::net::is_interface_name(&bridge)) else { continue };
        let leases = match answers.get(&dnsmasq::leases(&bridge)) {
            Some(Answer::Text(text)) => Some(dnsmasq::parse_leases(text)),
            Some(Answer::NoSuchFile) => Some(Vec::new()),
            _ => None,
        };
        let chosen_by = facts.version.map_or("NetworkManager".to_string(), |v| format!("NetworkManager {v}"));
        seen.others.push(OtherPool {
            bridge: bridge.clone(),
            home,
            range: networkmanager_range(home),
            lease_seconds: Some(NETWORKMANAGER_LEASE_SECONDS),
            chosen_by: Some(chosen_by),
            leases,
        });
        let access_points = iw::access_points_in(&bridge, &interfaces, &radios);
        facts.others.push(OtherHome { profile: profile.name.clone(), bridge, access_points });
    }
}

/// The one high-impact step: whatever needs dnsmasq to start again (`first`:
/// the options' writes, when they change), then the restart of the home
/// network and its access points.
fn restart_step(
    profile: &str,
    new: &Settings,
    new_range: &str,
    old: (&str, u32),
    pool_changes: bool,
    facts: &Facts,
    first: Vec<Command>,
) -> Step {
    let modify = |range: &str, lease: u32| {
        let args = ["connection", "modify", profile, "ipv4.shared-dhcp-range", range, "ipv4.shared-dhcp-lease-time", &lease.to_string()]
            .map(String::from);
        Command::program_with("nmcli", args.to_vec())
    };
    let mut step = Step::new(format!("Restart the home network ({profile}) so its dnsmasq reads the pool again"));
    for command in first {
        step = step.run(command);
    }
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

    // Synthetic (the board has no second network yet): the board with the
    // guest network the home network page makes (`wick-net-guest`, shared,
    // 10.78.0.1/24 on br-guest), as NetworkManager 1.46 would list it, with
    // one lease on it.
    const GUEST_LIST: &str = "wick-lan:00000000-0000-4000-8000-000000000001:bridge:br-wick:yes:/etc/NetworkManager/system-connections/wick-lan.nmconnection\nwick-net-guest:00000000-0000-4000-8000-000000000021:bridge:br-guest:yes:/etc/NetworkManager/system-connections/wick-net-guest.nmconnection\ndocker0:00000000-0000-4000-8000-000000000004:bridge:docker0:yes:\n";
    const GUEST_PROFILE: &str = "connection.interface-name:br-guest\nipv4.method:shared\nipv4.addresses:10.78.0.1/24\n";
    const GUEST_LEASES: &str = "1796088963 02:00:00:00:00:21 10.78.0.37 visitor *\n";

    fn with_guest(options_file: Option<&'static str>) -> Concept {
        let board = Simulated::new();
        let board = &board;
        let answer = move |way: &WayAbout, look: &Look| {
            if look == &nmcli::list() {
                Answer::Text(GUEST_LIST.into())
            } else if look == &nmcli::profile("wick-net-guest") {
                Answer::Text(GUEST_PROFILE.into())
            } else if look == &dnsmasq::leases("br-guest") {
                Answer::Text(GUEST_LEASES.into())
            } else if look == &Look::file(dnsmasq::DROP_IN) {
                Answer::Text(dnsmasq::drop_in())
            } else if let (Look::File { path }, Some(text)) = (look, options_file) {
                if path == dnsmasq::OPTIONS_DROP_IN {
                    Answer::Text(text.into())
                } else {
                    board.look(way, look)
                }
            } else {
                board.look(way, look)
            }
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        concept
    }

    #[test]
    fn the_guest_networks_pool_is_shown_and_docker_is_never_asked() {
        let board = Simulated::new();
        let mut asked = Vec::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| {
            asked.push(look.shown());
            board.look(way, look)
        });
        assert!(asked.iter().all(|l| !l.contains("docker0")), "Docker's in-memory profiles are not asked: {asked:?}");
        let text = with_guest(None).page().labels().join("\n");
        for expected in
            ["Pools on the other home networks", "br-guest", "10.78.0.1/24", "10.78.0.10 to 10.78.0.254 (chosen by NetworkManager 1.46.0)"]
        {
            assert!(text.contains(expected), "{expected} in {text}");
        }
    }

    #[test]
    fn a_fixed_address_on_the_guest_network_is_one_more_line_in_the_same_file() {
        let proposal = propose(&with_guest(None), &[("fixed", "02:00:00:00:00:21 10.78.0.37 visitor-laptop")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(shown(&proposal), ["write /etc/wick/dnsmasq/dhcp-hosts.d/address-pool (1 lines)"]);
        let taken = propose(&with_guest(None), &[("fixed", "02:00:00:00:00:22 10.78.0.37")]);
        assert!(
            taken.problems().iter().any(|p| p.says.contains("lent right now to another device (02:00:00:00:00:21)")),
            "leases on every network count"
        );
        let nowhere = propose(&with_guest(None), &[("fixed", "02:00:00:00:00:22 10.79.0.5")]);
        assert!(
            nowhere.problems().iter().any(|p| p.says.contains("a home network (10.77.0.1/24, 10.78.0.1/24)")),
            "{:?}",
            nowhere.problems()
        );
    }

    #[test]
    fn options_on_the_boards_networkmanager_are_checked_written_and_restart_only_their_network() {
        let proposal = propose(&with_guest(None), &[("options", "br-guest dns 10.78.0.1,192.0.2.53")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(
            shown(&proposal),
            [
                "write /etc/wick-dnsmasq/shared-options.check (2 lines)",
                "dnsmasq --test --conf-file=/etc/wick-dnsmasq/shared-options.check",
                "write /etc/NetworkManager/dnsmasq-shared.d/wick-dhcp-options.conf (2 lines)",
                "nmcli connection up wick-net-guest",
            ]
        );
        assert!(proposal.plan().steps[0].commands[2].shown().contains("dhcp-option=tag:br-guest,option:dns-server,10.78.0.1,192.0.2.53"));
        assert_eq!(proposal.plan().steps[0].undo.iter().map(Command::shown).collect::<Vec<_>>(), ["nmcli connection up wick-net-guest"]);
        assert_eq!(proposal.impact(), Impact::High, "every network reading new options restarts");
        let all = shown(&proposal).join("\n");
        assert!(!all.contains("wick-lan"), "br-wick and its leases are not touched");
    }

    /// The names fixer's checker over the pool's files in the shared folder
    /// (round-3 NW3-03): every network's dnsmasq reads the options file and
    /// the no-pool drop-in as this way writes them, and each takes every
    /// line, because each line names its network's tag.
    #[test]
    fn every_file_the_pool_puts_in_the_shared_folder_is_one_each_networks_dnsmasq_takes() {
        use crate::programs::dnsmasq_conf::{network_problems, Network};
        let typed = "br-guest dns 10.78.0.1,192.0.2.53\nbr-wick ntp 10.77.0.5\nbr-wick boot pxelinux.0 nas 10.77.0.5";
        let proposal = propose(&with_guest(None), &[("options", typed)]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let mut files: Vec<(String, String)> = proposal
            .plan()
            .steps
            .iter()
            .flat_map(|step| &step.commands)
            .filter_map(|command| match command {
                Command::WriteFile { path, content, .. } if path.starts_with("/etc/NetworkManager/dnsmasq-shared.d/") => {
                    Some((path.clone(), content.clone()))
                }
                _ => None,
            })
            .collect();
        assert_eq!(files.len(), 1, "the options file: {files:?}");
        files.push((dnsmasq::no_pool("br-wick"), dnsmasq::no_pool_text("br-wick")));
        let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
        let address = |text: &str| text.parse().map_or_else(|_| Vec::new(), |a| vec![a]);
        for network in [
            Network { bridge: "br-wick".into(), addresses: address("10.77.0.1") },
            Network { bridge: "br-guest".into(), addresses: address("10.78.0.1") },
        ] {
            assert_eq!(network_problems(&network, &files), Vec::<String>::new(), "{}", network.bridge);
        }
    }

    /// The board once the time server runs and serves the home network
    /// (synthetic: chrony is not installed on the board).
    fn serving_time(options_file: Option<&'static str>) -> Concept {
        let board = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == chrony::DROP_IN => {
                Answer::Text("# Written by wick-router (time server)\nallow 10.77.0.0/24\n".into())
            }
            Look::File { path } if path == dnsmasq::OPTIONS_DROP_IN => options_file.map_or(Answer::NoSuchFile, |t| Answer::Text(t.into())),
            _ if look == &crate::programs::systemctl::active_state(chrony::UNIT) => Answer::Text("active\n".into()),
            _ => board.look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        concept
    }

    #[test]
    fn while_the_time_server_runs_devices_are_told_to_ask_the_router_for_the_time() {
        let concept = serving_time(None);
        assert!(
            concept.page().labels().join("\n").contains("tells devices on br-wick to ask the router for the time"),
            "the page says a plan waits"
        );
        let proposal = propose(&concept, &[]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let commands = shown(&proposal);
        assert!(commands.contains(&"nmcli connection up wick-lan".to_string()), "the home network restarts once: {commands:?}");
        let file =
            proposal.plan().steps[0].commands.iter().map(Command::shown).find(|c| c.contains("wick-dhcp-options.conf")).unwrap_or_default();
        assert!(file.contains(options::AUTOMATIC_MARK) && file.contains("dhcp-option=tag:br-wick,option:ntp-server,10.77.0.1"), "{file}");
        assert!(!proposal.settings().contains("ntp"), "never the owner's setting: a machine fact");
        let owners = propose(&concept, &[("options", "br-wick ntp 10.77.0.5")]);
        let text = owners
            .plan()
            .steps
            .iter()
            .flat_map(|s| &s.commands)
            .map(Command::shown)
            .find(|c| c.contains("wick-dhcp-options.conf"))
            .unwrap_or_default();
        assert!(
            text.contains("ntp-server,10.77.0.5") && !text.contains("ntp-server,10.77.0.1"),
            "the owner's own time server wins: {text}"
        );
    }

    #[test]
    fn wicks_own_time_line_is_never_adopted_as_the_owners_and_once_written_plans_nothing() {
        const WRITTEN: &str = "# Written by wick-router (address pool: DHCP options). wickd rewrites it; change them on the Address pool page.\n# Added by wick from the machine, not from settings: the time server runs, so devices are told to ask the router for the time.\ndhcp-option=tag:br-wick,option:ntp-server,10.77.0.1\n";
        let concept = serving_time(Some(WRITTEN));
        assert!(!concept.settings().contains("ntp"), "{}", concept.settings());
        assert!(!concept.page().labels().join("\n").contains("next plan on this page tells devices"));
        assert!(propose(&concept, &[]).plan().is_empty(), "nothing to change while the time server runs as written");
    }

    #[test]
    fn an_option_for_the_home_network_restarts_it_once_with_the_folders() {
        let proposal = propose(&adopted(), &[("options", "br-wick ntp 10.77.0.5\nbr-wick boot pxelinux.0 nas 10.77.0.5")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let commands = shown(&proposal);
        assert_eq!(commands[0], "write /etc/wick-dnsmasq/shared-options.check (3 lines)");
        assert!(
            commands.contains(&"nmcli connection up wick-lan".to_string())
                && commands.contains(&"systemctl restart hostapd@wlp3s0.service".to_string())
        );
        assert_eq!(proposal.plan().steps.len(), 1, "one restart of the home network");
        let file = proposal.plan().steps[0].commands[2].shown();
        assert!(file.contains("dhcp-boot=tag:br-wick,pxelinux.0,nas,10.77.0.5"), "{file}");
    }

    #[test]
    fn options_read_back_from_their_file_and_unchanged_options_plan_nothing() {
        let file = "# Written by wick-router (address pool: DHCP options). wickd rewrites it; change them on the Address pool page.\ndhcp-option=tag:br-guest,option:ntp-server,10.78.0.1\n";
        let concept = with_guest(Some(file));
        assert!(concept.settings().contains("br-guest ntp 10.78.0.1"), "{}", concept.settings());
        assert!(propose(&concept, &[("options", "br-guest ntp 10.78.0.1")]).plan().is_empty());
        let removed = propose(&concept, &[("options", "")]);
        assert_eq!(
            shown(&removed),
            ["remove /etc/NetworkManager/dnsmasq-shared.d/wick-dhcp-options.conf", "nmcli connection up wick-net-guest"]
        );
    }

    #[test]
    fn options_for_a_network_the_pool_does_not_serve_or_a_gateway_elsewhere_are_refused() {
        let says = |typed: &str| {
            let p = propose(&with_guest(None), &[("options", typed)]);
            p.problems().iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ")
        };
        assert!(says("br-cameras ntp 10.79.0.1").contains("not a network this pool serves (br-wick, br-guest)"));
        assert!(says("br-guest router 10.77.0.1").contains("not on br-guest's network"));
        assert!(says("br-wick ntp 10.77.0.5\nbr-wick ntp 10.77.0.6").contains("two ntp lines"));
    }

    #[test]
    fn a_pool_handed_to_dnsmasq_is_not_claimed_by_networkmanager() {
        let board = Simulated::new();
        let handed = Command::write_file(&dnsmasq::no_pool("br-wick"), dnsmasq::no_pool_text("br-wick"));
        assert!(board.run(&WAY, &handed).is_ok());
        let mut facts_seen = None;
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| {
            if way.id == "nm-shared" && look == &Look::file(&dnsmasq::no_pool("br-wick")) {
                facts_seen = Some(board.look(way, look));
            }
            board.look(way, look)
        });
        assert!(matches!(facts_seen, Some(Answer::Text(_))), "the NetworkManager way asks for the no-pool drop-in");
        assert!(concept.way_note().is_none(), "no way says it runs, and NetworkManager's is no longer one: {:?}", concept.way_note());
        concept.look(&mut |way, look| board.look(way, look));
        let p = propose(&concept, &[("fixed", "02:00:00:00:00:0e 10.77.0.50")]);
        assert!(p.is_ready(), "nothing runs the pool, so the first way can still plan: {:?}", p.problems());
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
