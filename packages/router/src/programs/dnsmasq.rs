//! dnsmasq: the lease file, and the folders wick's jobs share with
//! NetworkManager's dnsmasq.
//!
//! On the board, NetworkManager's "shared" mode runs dnsmasq for the home
//! bridge. That one dnsmasq is the address pool (DHCP, RFC 2131) and the
//! home network's name server (DNS, RFC 1034/1035). Several jobs need to
//! tell it something: fixed addresses (address pool), local names (name
//! lookup, hosting), blocked names (blocklist).
//!
//! **The leases.** dnsmasq keeps them in
//! `/var/lib/NetworkManager/dnsmasq-<interface>.leases` (the address pool's
//! own dnsmasq way: `/var/lib/wick-dnsmasq/<interface>.leases`). One line
//! per lease:
//!
//! ```text
//! 1796088963 02:00:00:00:00:0d 10.77.0.203 pixel-9 01:02:00:00:00:00:0d
//! <expires, seconds since 1970> <MAC> <address> <name or *> <client id or *>
//! ```
//!
//! **The shared folders** (docs/architecture.md, A24). NetworkManager starts
//! its dnsmasq with `--conf-dir=/etc/NetworkManager/dnsmasq-shared.d`. One
//! wick file there, [`DROP_IN`], turns on two folders:
//!
//! - `hostsdir=/etc/wick/dnsmasq/hosts.d`: hosts files (`<address> <name>
//!   [<name>...]`). dnsmasq(8), `--hostsdir`: "New or changed files are read
//!   automatically and modified and deleted files have removed records
//!   automatically deleted" (the noble manual page). So a name added,
//!   changed or removed there needs no restart.
//! - `dhcp-hostsdir=/etc/wick/dnsmasq/dhcp-hosts.d`: fixed addresses, one
//!   per line, "the same as text to the right of '=' in --dhcp-host"
//!   (`<mac>,<address>[,<name>]`). dnsmasq(8), `--dhcp-hostsdir`: "Changed
//!   or new files within the directory are read automatically, without the
//!   need to send SIGHUP", but a record from a file that is "deleted or
//!   changed after it has been read" stays "until dnsmasq receives a SIGHUP,
//!   or is restarted". So adding a fixed address needs no restart; changing
//!   or removing one does.
//!
//! The drop-in itself is read only when dnsmasq starts, and NetworkManager
//! starts it when the home profile comes up. So writing it is one
//! high-impact step ([`turn_on_folders`]): write the drop-in, bring the
//! home profile up again (every device drops for a few seconds), and
//! restart hostapd for every access point in the bridge, because on the
//! board hostapd puts the radio into `br-wick` itself and bringing the
//! profile up can rebuild the bridge without it. Every job that writes into
//! the folders adds this step to its plan until the drop-in is in place
//! ([`SharedHome::ready`]); after that, their files are low impact.
//!
//! Each job writes exactly one file of its own in a folder
//! (`hosts.d/name-lookup`, `hosts.d/blocklist`, `hosts.d/hosting`,
//! `dhcp-hosts.d/address-pool`), named exactly in its declaration, so one
//! job can never overwrite another's. The files hold no secrets and are
//! world-readable (0644), because NetworkManager's dnsmasq does not run as
//! root. Every value in them comes in a checked type ([`crate::net`]), so a
//! line can never carry a second line or an option.
//!
//! The address pool leaves two more files in NetworkManager's folder, and
//! a unit other jobs must know about (each named below, where it is used):
//! [`OPTIONS_DROP_IN`] (DHCP options for every shared network, each line
//! limited to one bridge by its tag), [`NO_POOL`] (one bridge whose
//! addresses another dnsmasq lends) and `wick-dnsmasq@<bridge>.service`
//! ([`pool_unit`]), which a job that rebuilds the bridge restarts.
//!
//! **To verify on the board** (NetworkManager 1.46, dnsmasq 2.90): that the
//! shared dnsmasq reads the drop-in, watches both folders and starts when a
//! folder holds only an empty file. Apply mode must not be used on the
//! board before this is checked.

use std::net::{IpAddr, Ipv4Addr};

use wick_core::{Allow, Answer, Answers, Change, Command, Look, Step};

use crate::net::{is_interface_name, mac_text, parse_mac, Cidr, DomainName, HostName, Mac};
use crate::programs::{ip, iw, nmcli, systemctl};

pub const READ_LEASES: Allow = Allow::File { path: "/var/lib/NetworkManager/dnsmasq-*.leases" };
pub const READ_OWN_LEASES: Allow = Allow::File { path: "/var/lib/wick-dnsmasq/*.leases" };

/// The board's home network profile, when a way's settings name none.
pub const DEFAULT_PROFILE: &str = nmcli::HOME_PROFILE;

/// Files one job leaves on the machine for others to read (architecture
/// A23: jobs meet on the machine, never in each other's settings). The job
/// that writes each names the same constant, and so does every reader, so
/// a moved file moves for all of them.
///
/// The address pool's fixed addresses, NetworkManager shared way: one
/// `<mac>,<address>[,<name>]` line each, in the shared folder.
pub const FIXED_ADDRESSES: &str = "/etc/wick/dnsmasq/dhcp-hosts.d/address-pool";
/// Where an older wick kept them: `dhcp-host=<mac>,<address>[,<name>]`
/// lines in a drop-in. Read until the pool's next change removes it.
pub const OLD_FIXED_ADDRESSES: &str = "/etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf";
/// The address pool's own dnsmasq way keeps them per home network, in
/// `/etc/wick-dnsmasq/<interface>.hosts` (one line each, as above).
pub const OWN_FIXED_ADDRESSES: &str = "/etc/wick-dnsmasq/*.hosts";

pub const READ_FIXED_ADDRESSES: Allow = Allow::File { path: FIXED_ADDRESSES };
pub const READ_OLD_FIXED_ADDRESSES: Allow = Allow::File { path: OLD_FIXED_ADDRESSES };
pub const READ_OWN_FIXED_ADDRESSES: Allow = Allow::File { path: OWN_FIXED_ADDRESSES };

/// The dnsmasq way's fixed-address file for one home network.
pub fn own_fixed_addresses(interface: &str) -> String {
    OWN_FIXED_ADDRESSES.replace('*', interface)
}

/// Name lookup's names for devices at home (`<address> <name>...` lines)
/// and its drop-in (`domain=` says the local domain).
pub const NAME_LOOKUP_HOSTS: &str = "/etc/wick/dnsmasq/hosts.d/name-lookup";
pub const NAME_LOOKUP_DROP_IN: &str = "/etc/NetworkManager/dnsmasq-shared.d/wick-name-lookup.conf";

/// The local domain when name lookup's drop-in names none: `home.arpa`,
/// the domain RFC 8375 sets aside for homes.
pub const HOME_ARPA: &str = "home.arpa";

/// The one wick file in NetworkManager's shared dnsmasq folder.
pub const DROP_IN: &str = "/etc/NetworkManager/dnsmasq-shared.d/wick.conf";

/// The IPv6 job's announcement settings in the shared folder. While it
/// holds a `listen-address=` line (names answered at the home network's
/// own IPv6 address), every other shared network's dnsmasq would read it
/// and stop, so the home network job adds no network meanwhile (round-3
/// NW3-03, both ways: the IPv6 job refuses the other order).
pub const IPV6_DROP_IN: &str = "/etc/NetworkManager/dnsmasq-shared.d/wick-ipv6.conf";
pub const READ_IPV6_DROP_IN: Allow = Allow::File { path: IPV6_DROP_IN };

/// Does the IPv6 job's file make dnsmasq listen at one network's own
/// address? `None` when it could not be read.
pub fn ipv6_listens(answer: Option<&wick_core::Answer>) -> Option<bool> {
    match answer {
        Some(wick_core::Answer::Text(text)) => Some(text.lines().any(|l| l.trim_start().starts_with("listen-address="))),
        Some(wick_core::Answer::NoSuchFile) => Some(false),
        _ => None,
    }
}
/// Hosts files, one per job (`hostsdir=`).
pub const HOSTS_DIR: &str = "/etc/wick/dnsmasq/hosts.d";
/// Fixed-address files, one per job (`dhcp-hostsdir=`).
pub const DHCP_HOSTS_DIR: &str = "/etc/wick/dnsmasq/dhcp-hosts.d";
/// An empty file in each folder, so the folder exists before dnsmasq starts
/// and is asked to watch it.
pub const HOSTS_MARKER: &str = "/etc/wick/dnsmasq/hosts.d/wick-folder";
pub const DHCP_HOSTS_MARKER: &str = "/etc/wick/dnsmasq/dhcp-hosts.d/wick-folder";

pub const READ_DROP_IN: Allow = Allow::File { path: DROP_IN };

/// Writing the drop-in. High: it is read when dnsmasq starts, and a wrong
/// one would stop the home network's dnsmasq (addresses and names) starting.
pub const WRITE_DROP_IN: Change = Change::high(
    Allow::File { path: DROP_IN },
    "turns on wick's two dnsmasq folders; read when the home network restarts, and a wrong file would stop its dnsmasq",
);
pub const MAKE_HOSTS_DIR: Change =
    Change::low(Allow::File { path: HOSTS_MARKER }, "makes the folder of name files (an empty file; nothing reads it)");
pub const MAKE_DHCP_HOSTS_DIR: Change =
    Change::low(Allow::File { path: DHCP_HOSTS_MARKER }, "makes the folder of fixed-address files (an empty file; nothing reads it)");

/// **DHCP options** (the address pool). With NetworkManager's shared mode,
/// one wick drop-in holds every home network's options, each line limited
/// to requests that arrive on that network's bridge by dnsmasq's own tag
/// for the interface (dnsmasq(8), NOTES: "a tag whose name is the name of
/// the interface on which the request arrived is also set"): so the one
/// folder every shared dnsmasq reads can hold options for each network.
/// Read when dnsmasq starts, so a change restarts the network it is for.
pub const OPTIONS_DROP_IN: &str = "/etc/NetworkManager/dnsmasq-shared.d/wick-dhcp-options.conf";
pub const READ_OPTIONS: Allow = Allow::File { path: OPTIONS_DROP_IN };
pub const WRITE_OPTIONS: Change = Change::high(
    Allow::File { path: OPTIONS_DROP_IN },
    "sets the extra things the address pool tells devices (gateway, name servers, time servers, boot server); read when a home network restarts, and a wrong file would stop its dnsmasq",
);

/// A copy of the options that `dnsmasq --test` checks before the real file
/// is written (docs/writing-a-job.md, rule 11). In the address pool's own
/// folder, outside `dnsmasq-shared.d`, which every shared dnsmasq reads.
pub const OPTIONS_CHECK_COPY: &str = "/etc/wick-dnsmasq/shared-options.check";
pub const WRITE_OPTIONS_CHECK_COPY: Change =
    Change::low(Allow::File { path: OPTIONS_CHECK_COPY }, "writes a copy of the options for dnsmasq to check; nothing uses it");
pub const CHECK_OPTIONS: Change = Change::low(
    Allow::Program { program: "dnsmasq", args: &["--test", "--conf-file=/etc/wick-dnsmasq/shared-options.check"] },
    "checks the copy's spelling; it changes nothing",
);

/// `dnsmasq --test --conf-file=<the options' check copy>`
pub fn check_options() -> Command {
    Command::program("dnsmasq", &["--test", "--conf-file=/etc/wick-dnsmasq/shared-options.check"])
}

/// **A home network whose addresses another dnsmasq lends** (the address
/// pool handed to its own dnsmasq, architecture O6). NetworkManager's shared
/// mode always starts its dnsmasq with a range for the bridge; this drop-in
/// makes that dnsmasq ignore every DHCPv4 request arriving on the bridge
/// (`dhcp-ignore=tag:<bridge>`, dnsmasq(8), with the interface's own tag),
/// while it keeps answering names and sending IPv6 router announcements
/// there. `wick-dnsmasq@<bridge>.service` lends the addresses. One file per
/// bridge, read when that home network restarts.
pub const NO_POOL: &str = "/etc/NetworkManager/dnsmasq-shared.d/wick-no-pool-*.conf";
pub const READ_NO_POOL: Allow = Allow::File { path: NO_POOL };
pub const WRITE_NO_POOL: Change = Change::high(
    Allow::File { path: NO_POOL },
    "stops NetworkManager's dnsmasq lending addresses on one home network (another dnsmasq lends them); read when that network restarts",
);

/// The no-pool drop-in of one bridge.
pub fn no_pool(bridge: &str) -> String {
    NO_POOL.replace('*', bridge)
}

/// The no-pool drop-in's text, exactly.
pub fn no_pool_text(bridge: &str) -> String {
    format!(
        "# Written by wick-router (address pool, handed to dnsmasq of its own). wickd rewrites it.\n# NetworkManager's dnsmasq still answers names and IPv6 announcements on {bridge}; wick-dnsmasq@{bridge}.service lends the addresses.\ndhcp-ignore=tag:{bridge}\n"
    )
}

/// **The address pool's own dnsmasq**, one unit per home network:
/// `wick-dnsmasq@<bridge>.service`. Other jobs that bring a home network up
/// again ask whether it runs there, and restart it after the bridge is
/// back: bringing a profile up rebuilds the bridge, and a dnsmasq bound to
/// the old one (`bind-interfaces`) would answer nobody.
pub const READ_POOL_UNIT: Allow =
    Allow::Program { program: "systemctl", args: &["show", "-p", "ActiveState", "--value", "wick-dnsmasq@*.service"] };
pub const RESTART_POOL_UNIT: Change = Change::high(
    Allow::Program { program: "systemctl", args: &["restart", "wick-dnsmasq@*.service"] },
    "restarts the address pool's own dnsmasq: devices asking for an address wait a few seconds",
);

/// Starting the pool's own dnsmasq on a bridge for good: now and at every
/// boot (the handover to the dnsmasq way).
pub const ENABLE_POOL_UNIT: Change = Change::high(
    Allow::Program { program: "systemctl", args: &["enable", "--now", "wick-dnsmasq@*.service"] },
    "starts the address pool's own dnsmasq on a home network, now and at every boot",
);

/// Stopping it for good (the handover back, or undoing the handover).
pub const DISABLE_POOL_UNIT: Change = Change::high(
    Allow::Program { program: "systemctl", args: &["disable", "--now", "wick-dnsmasq@*.service"] },
    "stops the address pool's own dnsmasq on a home network, now and at boot",
);

/// `systemctl enable --now wick-dnsmasq@<bridge>.service`
pub fn enable_pool_unit(bridge: &str) -> Command {
    Command::program_with("systemctl", vec!["enable".into(), "--now".into(), pool_unit(bridge)])
}

/// `systemctl disable --now wick-dnsmasq@<bridge>.service`
pub fn disable_pool_unit(bridge: &str) -> Command {
    Command::program_with("systemctl", vec!["disable".into(), "--now".into(), pool_unit(bridge)])
}

/// `wick-dnsmasq@<bridge>.service`
pub fn pool_unit(bridge: &str) -> String {
    format!("wick-dnsmasq@{bridge}.service")
}

/// Is the address pool's own dnsmasq running on this bridge?
pub fn pool_unit_state(bridge: &str) -> Look {
    systemctl::active_state(&pool_unit(bridge))
}

/// `systemctl restart wick-dnsmasq@<bridge>.service`
pub fn restart_pool_unit(bridge: &str) -> Command {
    Command::program_with("systemctl", vec!["restart".into(), pool_unit(bridge)])
}

/// The lease file of NetworkManager's pool on `interface`.
pub fn leases(interface: &str) -> Look {
    Look::file(&format!("/var/lib/NetworkManager/dnsmasq-{interface}.leases"))
}

/// The lease file of the address pool's own dnsmasq on `interface`.
pub fn own_leases(interface: &str) -> Look {
    Look::file(&format!("/var/lib/wick-dnsmasq/{interface}.leases"))
}

/// One address lent to one device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lease {
    /// When the lease runs out, in seconds since 1970 (0: never).
    pub expires: u64,
    pub mac: String,
    pub address: String,
    /// The name the device gave, if any.
    pub name: Option<String>,
}

/// Read the lease lines. A line that is not exactly a lease (a comment, a
/// DUID line from IPv6, a broken line) is skipped.
pub fn parse_leases(text: &str) -> Vec<Lease> {
    text.lines().filter_map(parse_line).collect()
}

fn parse_line(line: &str) -> Option<Lease> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    let [expires, mac, address, name, _client] = parts.as_slice() else { return None };
    let expires = expires.parse().ok()?;
    let mac = mac_text(parse_mac(mac)?);
    address.parse::<std::net::IpAddr>().ok()?;
    let name = (*name != "*").then(|| name.to_string());
    Some(Lease { expires, mac, address: address.to_string(), name })
}

/// The drop-in, exactly. Two lines turn on the folders; two more make
/// dnsmasq give no name to a device that calls itself `wpad` (Web Proxy
/// Auto-Discovery: a device with that name could see and change other
/// devices' web traffic), for every job's sake.
pub fn drop_in() -> String {
    [
        "# Written by wick-router (docs/architecture.md, A24). wickd rewrites it.",
        "# dnsmasq re-reads the files in these two folders by itself; each wick job writes one file there.",
        &format!("hostsdir={HOSTS_DIR}"),
        &format!("dhcp-hostsdir={DHCP_HOSTS_DIR}"),
        "dhcp-name-match=set:wpad-ignore,wpad",
        "dhcp-ignore-names=tag:wpad-ignore",
    ]
    .join("\n")
        + "\n"
}

/// NetworkManager's shared home network, as the jobs that write into the
/// shared folders see it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SharedHome {
    /// The profile (`wick-lan`).
    pub profile: String,
    /// It is in shared mode, so NetworkManager runs dnsmasq for it.
    pub shared: bool,
    /// Its bridge (`br-wick`), from the profile.
    pub bridge: Option<String>,
    /// The router's address on it, with the prefix (`10.77.0.1/24`).
    pub home: Option<Cidr>,
    /// Access points that are ports of the bridge (restarted with it).
    pub access_points: Vec<String>,
    /// The router's IPv6 addresses on the bridge that devices can use
    /// (unique local or global; link-local left out), from `ip -j addr`.
    pub home_v6: Vec<std::net::Ipv6Addr>,
    /// The drop-in as it is now (`None`: there is none).
    pub drop_in: Option<String>,
    /// The address pool's own dnsmasq runs on the bridge (after its
    /// handover from NetworkManager): bringing the profile up rebuilds the
    /// bridge and leaves it bound to the old one, so it is restarted too.
    pub pool_runs: bool,
    /// What could not be read.
    pub notes: Vec<String>,
}

impl SharedHome {
    /// Is the drop-in in place, exactly as wick writes it?
    pub fn ready(&self) -> bool {
        self.drop_in.as_deref() == Some(drop_in().as_str())
    }

    /// Bring the profile up again, then restart hostapd for each access
    /// point in the bridge (it puts the radio back into the bridge).
    /// And the address pool's own dnsmasq, when it runs there.
    pub fn restart_commands(&self) -> Vec<Command> {
        let mut commands = nmcli::bring_up_bridge(&self.profile, &self.access_points);
        if let (true, Some(bridge)) = (self.pool_runs, &self.bridge) {
            commands.push(restart_pool_unit(bridge));
        }
        commands
    }

    /// Why a plan that needs the shared dnsmasq cannot be made, if it cannot.
    pub fn problem(&self) -> Option<String> {
        if !is_interface_name(&self.profile) {
            return Some("The home profile's name in the settings file (way_settings) must be a plain name like wick-lan.".into());
        }
        if !self.shared {
            return Some(format!(
                "The home network's profile {} is not in NetworkManager's shared mode, so there is no shared dnsmasq to tell this to.",
                self.profile
            ));
        }
        if self.bridge.is_none() {
            return Some("The home network's bridge could not be read from its profile, so nothing can be planned.".into());
        }
        None
    }
}

/// The questions behind [`SharedHome`]: the profile, the addresses (to find
/// the bridge's ports), the radios (to find the access points), the
/// drop-in, and for the home profile whether the address pool's own
/// dnsmasq runs on its bridge. Every way that uses the shared folders
/// declares their five allowances: [`nmcli::READ_PROFILE`],
/// [`ip::READ_ADDRESSES`], [`iw::READ_DEVICES`], [`READ_DROP_IN`] and
/// [`READ_POOL_UNIT`] (and [`RESTART_POOL_UNIT`] to restart it).
pub fn shared_home_looks(profile: &str) -> Vec<Look> {
    let mut looks = vec![nmcli::profile(profile), ip::addresses(), iw::devices(), Look::file(DROP_IN)];
    looks.extend(pool_unit_look(profile));
    looks
}

/// Does the address pool's own dnsmasq run beside this profile? Asked only
/// for the home profile wick makes (`wick-lan` on `br-wick`, A33): the
/// address pool hands its pool over only there, so no other bridge has one.
pub fn pool_unit_look(profile: &str) -> Option<Look> {
    (profile == nmcli::HOME_PROFILE).then(|| pool_unit_state(nmcli::HOME_BRIDGE))
}

/// The answer to [`pool_unit_look`]: it runs (`false` when not asked or
/// not readable, so nothing is restarted that may not be running).
pub fn pool_runs(answers: &Answers, profile: &str) -> bool {
    pool_unit_look(profile).is_some_and(|look| systemctl::running(answers.get(&look)) == Some(true))
}

/// Read the answers to [`shared_home_looks`].
pub fn see_shared_home(answers: &Answers, profile: &str) -> SharedHome {
    let mut home = SharedHome { profile: profile.to_string(), ..SharedHome::default() };
    match answers.get(&nmcli::profile(profile)) {
        Some(Answer::Text(text)) => {
            let fields = nmcli::parse_fields(text);
            let get = |key: &str| fields.get(key).cloned().unwrap_or_default();
            home.shared = get("ipv4.method") == "shared";
            home.home = Cidr::parse(get("ipv4.addresses").split(',').next().unwrap_or_default().trim());
            home.bridge = Some(get("connection.interface-name")).filter(|b| is_interface_name(b));
        }
        Some(Answer::Failed(why)) => home.notes.push(format!("The home profile {profile} could not be read: {why}")),
        _ => {}
    }
    let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
    let radios = answers.text(&iw::devices()).map(iw::parse_devices).unwrap_or_default();
    if let Some(bridge) = interfaces.iter().find(|i| Some(&i.ifname) == home.bridge.as_ref()) {
        let v6 = bridge.addr_info.iter().filter(|a| a.family == "inet6").filter_map(|a| a.local.parse::<std::net::Ipv6Addr>().ok());
        home.home_v6 = v6.filter(|a| (a.segments()[0] & 0xffc0) != 0xfe80).collect();
    }
    home.access_points = radios
        .iter()
        .filter(|r| r.is_access_point())
        .filter(|r| interfaces.iter().any(|i| i.ifname == r.interface && i.master.is_some() && i.master == home.bridge))
        .map(|r| r.interface.clone())
        .collect();
    match answers.get(&Look::file(DROP_IN)) {
        Some(Answer::Text(text)) => home.drop_in = Some(text.clone()),
        Some(Answer::Failed(why)) => home.notes.push(format!("{DROP_IN} could not be read: {why}")),
        _ => {}
    }
    home.pool_runs = home.bridge.as_deref() == Some(nmcli::HOME_BRIDGE) && pool_runs(answers, profile);
    home
}

/// **The other networks whose dnsmasq reads the shared folder.**
/// NetworkManager starts one dnsmasq for each profile in shared mode and
/// hands each the same folder (`--conf-dir=/etc/NetworkManager/dnsmasq-shared.d`,
/// NetworkManager 1.46 `nm-dnsmasq-manager.c`; there is no folder per
/// network). So every line wick writes there is read by the guest
/// network's dnsmasq and every other network's too, and a change reaches
/// one only when that one restarts (round-3 judging NW3-03, NW3-11). The
/// home network job makes those networks as `wick-net-<name>` bridge
/// profiles on `br-<name>`, always shared (A72, named in `programs/nmcli.rs`),
/// so they are found by name in the profile list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OtherNetwork {
    /// Its profile (`wick-net-guest`).
    pub profile: String,
    /// Its bridge (`br-guest`).
    pub bridge: String,
    /// NetworkManager has it up now, so its dnsmasq runs.
    pub active: bool,
    /// Access points that are ports of its bridge (restarted with it).
    pub access_points: Vec<String>,
}

/// Reading the profile list, to find the other shared networks.
pub const READ_NETWORK_LIST: Allow = nmcli::READ_LIST;

/// The question behind [`see_other_networks`]; the bridges' ports and the
/// radios come from [`shared_home_looks`] (`ip -j addr`, `iw dev`).
pub fn other_networks_look() -> Look {
    nmcli::list()
}

/// The other shared networks wick made, from the answers to
/// [`other_networks_look`] and [`shared_home_looks`]. `Err` with why when
/// the profile list could not be read: then nobody can say no other
/// dnsmasq reads the folder.
pub fn see_other_networks(answers: &Answers) -> Result<Vec<OtherNetwork>, String> {
    let list = match answers.get(&other_networks_look()) {
        Some(Answer::Text(text)) => nmcli::parse_list(text),
        Some(Answer::Failed(why)) => return Err(format!("The profile list could not be read ({why}).")),
        _ => return Err("The profile list was not read.".into()),
    };
    let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
    let radios = answers.text(&iw::devices()).map(iw::parse_devices).unwrap_or_default();
    let networks = nmcli::network_profiles(&list).into_iter().filter_map(|profile| {
        let name = profile.name.strip_prefix(nmcli::NETWORK_PROFILE_PREFIX)?;
        let bridge = profile.device.clone().unwrap_or_else(|| nmcli::network_bridge(name));
        is_interface_name(&bridge).then(|| OtherNetwork {
            profile: profile.name.clone(),
            access_points: iw::access_points_in(&bridge, &interfaces, &radios),
            bridge,
            active: profile.active,
        })
    });
    Ok(networks.collect())
}

/// Bring the home profile and every other active shared network up again,
/// so each network's dnsmasq reads the shared folder as it is now; see
/// [`restart_networks`].
pub fn restart_every_network(home: &SharedHome, others: &[OtherNetwork]) -> Vec<Command> {
    restart_networks(Some(home), others)
}

/// Bring these networks' profiles up again (the home one when `home` is
/// given, then each active other one), so their dnsmasq reads the shared
/// folder as it is now; then restart hostapd once for each radio with an
/// access point in any of them (it puts each one back into its bridge),
/// and the address pool's own dnsmasq where it runs. Every profile comes
/// up before any radio, so a radio serving two networks (the home's and
/// the guest's names) is restarted once, after both bridges are back.
pub fn restart_networks(home: Option<&SharedHome>, others: &[OtherNetwork]) -> Vec<Command> {
    let active: Vec<&OtherNetwork> = others.iter().filter(|o| o.active).collect();
    let profiles = home.map(|h| h.profile.as_str()).into_iter().chain(active.iter().map(|o| o.profile.as_str()));
    let mut commands: Vec<Command> = profiles.flat_map(|profile| nmcli::bring_up_bridge(profile, &[])).collect();
    let home_points = home.map(|h| h.access_points.as_slice()).unwrap_or_default();
    let access_points = home_points.iter().chain(active.iter().flat_map(|o| o.access_points.iter()));
    for restart in access_points.map(|ap| crate::programs::hostapd::restart(ap)) {
        if !commands.contains(&restart) {
            commands.push(restart);
        }
    }
    if let Some(SharedHome { pool_runs: true, bridge: Some(bridge), .. }) = home {
        commands.push(restart_pool_unit(bridge));
    }
    commands
}

/// The words for a step that restarts the home network and every other
/// active one, for its sentence and notice: `the home network` or `the
/// home network and br-guest, br-iot`.
pub fn networks_words(others: &[OtherNetwork]) -> String {
    some_networks_words(true, others)
}

/// The start of a notice for a step that restarts the home network and
/// every other active one: `The home network restarts` or `The home
/// network and br-guest restart`.
pub fn restart_sentence(others: &[OtherNetwork]) -> String {
    let words = networks_words(others);
    let verb = if others.iter().any(|o| o.active) { "restart" } else { "restarts" };
    let mut letters = words.chars();
    let capital: String = letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default();
    format!("{capital} {verb}")
}

/// The words for the networks [`restart_networks`] restarts: `the home
/// network`, `br-guest`, or `the home network and br-guest`.
pub fn some_networks_words(home: bool, others: &[OtherNetwork]) -> String {
    let active: Vec<&str> = others.iter().filter(|o| o.active).map(|o| o.bridge.as_str()).collect();
    match (home, active.is_empty()) {
        (true, true) => "the home network".to_string(),
        (true, false) => format!("the home network and {}", active.join(", ")),
        (false, _) => active.join(", "),
    }
}

/// The one step that turns the shared folders on (A24): make both folders
/// (an empty file in each), write the drop-in, bring the home profile up
/// again and restart its access points. Undo: the applier puts the old
/// drop-in back (or removes it, and the two empty files), then the same
/// restarts run again. Idempotent: a plan adds it only when
/// [`SharedHome::ready`] is false.
pub fn turn_on_folders(home: &SharedHome) -> Step {
    let mut step = Step::new(format!("Turn on wick's dnsmasq folders and restart the home network ({}) once", home.profile));
    for command in folder_commands() {
        step = step.run(command);
    }
    for command in home.restart_commands() {
        step = step.run(command);
    }
    for command in home.restart_commands() {
        step = step.undo(command);
    }
    step.notice(
        "Once only: the home network restarts so its dnsmasq reads wick's folders. Every device drops for a few seconds, and Wi-Fi devices too, because the access point is restarted to rejoin the bridge. After this, names and new fixed addresses need no restart.",
    )
}

/// The writes that turn the folders on, without the restart: an empty file
/// in each folder, then the drop-in. A way that restarts the home network
/// for its own reasons (the address pool's new range) runs these first in
/// that same step, so the network restarts once.
pub fn folder_commands() -> Vec<Command> {
    vec![Command::write_file(HOSTS_MARKER, ""), Command::write_file(DHCP_HOSTS_MARKER, ""), Command::write_file(DROP_IN, drop_in())]
}

/// A hosts file for one job: a header line, then one `<address> <name>...`
/// line per entry. Names are checked types, so no line can hold anything
/// else.
pub fn hosts_text(header: &str, entries: &[(IpAddr, Vec<DomainName>)]) -> String {
    let mut text = format!("# {header}\n");
    for (address, names) in entries.iter().filter(|(_, names)| !names.is_empty()) {
        let names: Vec<&str> = names.iter().map(DomainName::as_str).collect();
        text.push_str(&format!("{address} {}\n", names.join(" ")));
    }
    text
}

/// Read a hosts file back: each line's address and names, in order. A
/// comment, or a line whose address or any name does not read, is skipped.
pub fn parse_hosts(text: &str) -> Vec<(IpAddr, Vec<DomainName>)> {
    let mut entries = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut words = line.split_whitespace();
        let Some(Ok(address)) = words.next().map(str::parse::<IpAddr>) else { continue };
        let names: Result<Vec<DomainName>, String> = words.map(DomainName::parse).collect();
        if let Some(names) = names.ok().filter(|n| !n.is_empty()) {
            entries.push((address, names));
        }
    }
    entries
}

/// Every fixed-address file the address pool may have left, for the home
/// networks on these interfaces: the shared-folder file, the older drop-in,
/// and the dnsmasq way's file for each interface.
pub fn fixed_address_looks(interfaces: &[String]) -> Vec<Look> {
    let mut looks = vec![Look::file(FIXED_ADDRESSES), Look::file(OLD_FIXED_ADDRESSES)];
    looks.extend(interfaces.iter().filter(|i| is_interface_name(i)).map(|i| Look::file(&own_fixed_addresses(i))));
    looks
}

/// One fixed address as the address pool left it: the device's hardware
/// address, the address it always gets, and its name, if it has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedAddress {
    pub mac: Mac,
    pub address: Ipv4Addr,
    pub name: Option<HostName>,
}

/// The fixed addresses the address pool left on the machine, from the
/// answers to [`fixed_address_looks`]: every line of every file that
/// exists, in either form (`<mac>,<address>[,<name>]` or a `dhcp-host=`
/// line). `Err` with the reasons when no file could be read at all (a
/// missing file is not a failure: it holds nothing).
pub fn fixed_addresses(answers: &Answers, interfaces: &[String]) -> Result<Vec<FixedAddress>, Vec<String>> {
    let mut found = Vec::new();
    let mut failures = Vec::new();
    let mut read_any = false;
    for look in fixed_address_looks(interfaces) {
        match answers.get(&look) {
            Some(Answer::Text(text)) => {
                read_any = true;
                found.extend(parse_fixed_lines(text));
            }
            Some(Answer::NoSuchFile) => read_any = true,
            Some(Answer::Failed(why)) => failures.push(format!("{}: {why}", look.shown())),
            None => {}
        }
    }
    if read_any {
        Ok(found)
    } else {
        Err(failures)
    }
}

/// Fixed-address lines in either form; comments and other lines skipped.
pub fn parse_fixed_lines(text: &str) -> Vec<FixedAddress> {
    let value = |line: &str| line.trim().strip_prefix("dhcp-host=").unwrap_or(line.trim()).to_string();
    let lines = text.lines().map(value).filter(|l| !l.is_empty() && !l.starts_with('#'));
    lines.filter_map(|l| parse_dhcp_host_line(&l)).map(|(mac, address, name)| FixedAddress { mac, address, name }).collect()
}

/// One fixed-address line for a `dhcp-hostsdir` file:
/// `<mac>,<address>[,<name>]`, the text right of `dhcp-host=` (dnsmasq(8)).
pub fn dhcp_host_line(mac: Mac, address: Ipv4Addr, name: Option<&HostName>) -> String {
    match name {
        Some(name) => format!("{mac},{address},{name}"),
        None => format!("{mac},{address}"),
    }
}

/// Read one fixed-address line back; anything else is `None`.
pub fn parse_dhcp_host_line(line: &str) -> Option<(Mac, Ipv4Addr, Option<HostName>)> {
    let parts: Vec<&str> = line.trim().split(',').collect();
    let (mac, address, name) = match parts.as_slice() {
        [mac, address] => (mac, address, None),
        [mac, address, name] => (mac, address, Some(HostName::parse(name).ok()?)),
        _ => return None,
    };
    Some((Mac::parse(mac).ok()?, address.parse().ok()?, name))
}

/// Synthetic board answers with a guest network beside the home one, as
/// the home network job and the wireless network job would leave it:
/// `wick-net-guest` up on `br-guest` (10.78.0.1/24), with the radio's
/// guest name `wlp3s0-guest` in it. Everything else as recorded. For the
/// tests of every job that writes into the shared folder.
#[cfg(test)]
pub fn with_guest_network(way: &wick_core::WayAbout, look: &Look) -> Answer {
    use crate::machine::Machine;
    let fixture = crate::programs::fixture;
    if look == &other_networks_look() {
        let guest = "wick-net-guest:00000000-0000-4000-8000-000000000021:bridge:br-guest:yes:/etc/NetworkManager/system-connections/wick-net-guest.nmconnection\n";
        return Answer::Text(fixture("nmcli-connections-files.txt") + guest);
    }
    if look == &ip::addresses() {
        let added = r#"{"ifindex":40,"ifname":"br-guest","flags":["UP"],"operstate":"UP","link_type":"ether","address":"02:00:00:00:00:20","addr_info":[{"family":"inet","local":"10.78.0.1","prefixlen":24}]},{"ifindex":41,"ifname":"wlp3s0-guest","flags":["UP"],"master":"br-guest","operstate":"UP","link_type":"ether","address":"06:00:00:00:00:04","addr_info":[]},"#;
        return Answer::Text(fixture("ip-addr.json").replacen('[', &format!("[{added}"), 1));
    }
    if look == &iw::devices() {
        // phy#0 is the recording's last radio: the guest's interface goes after wlp3s0.
        let guest =
            "\tInterface wlp3s0-guest\n\t\tifindex 41\n\t\twdev 0x2\n\t\taddr 06:00:00:00:00:04\n\t\tssid Wick Guest\n\t\ttype AP\n";
        return Answer::Text(fixture("iw-dev.txt") + guest);
    }
    crate::simulated::Simulated::new().look(way, look)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::Machine;
    use crate::programs::fixture;
    use crate::simulated::Simulated;
    use wick_core::WayAbout;

    #[test]
    fn the_synthetic_lease_file_has_three_leases() {
        let leases = parse_leases(&fixture("dnsmasq-br-wick.leases"));
        assert_eq!(leases.len(), 3, "the synthetic header line is skipped");
        assert_eq!(
            leases[0],
            Lease { expires: 1_796_088_963, mac: "02:00:00:00:00:0d".into(), address: "10.77.0.203".into(), name: Some("pixel-9".into()) }
        );
        assert_eq!(leases[2].name, None);
    }

    #[test]
    fn broken_lines_are_skipped() {
        assert_eq!(parse_leases("123 not-a-mac 10.0.0.1 x *\nduid 00:01:00:01\n"), []);
    }

    #[test]
    fn the_drop_in_turns_on_both_folders_and_nothing_else_that_listens() {
        let text = drop_in();
        assert!(text.contains("\nhostsdir=/etc/wick/dnsmasq/hosts.d\n"));
        assert!(text.contains("\ndhcp-hostsdir=/etc/wick/dnsmasq/dhcp-hosts.d\n"));
        for never in ["interface=", "listen-address=", "port=", "server=", "address="] {
            assert!(!text.lines().any(|l| l.starts_with(never)), "the drop-in must not change where dnsmasq answers: {never}");
        }
    }

    /// The board as the simulated machine has it, through a way that
    /// declares the four reads.
    fn board_home() -> SharedHome {
        const WAY: WayAbout = WayAbout {
            job: "test",
            id: "test",
            title: "test",
            trade_off: "",
            reads: &[nmcli::READ_PROFILE, ip::READ_ADDRESSES, iw::READ_DEVICES, READ_DROP_IN],
            changes: &[],
            needs: &[],
            source: "",
        };
        let board = Simulated::new();
        let mut answers = Answers::new();
        for look in shared_home_looks(DEFAULT_PROFILE) {
            answers.insert(look.clone(), board.look(&WAY, &look));
        }
        see_shared_home(&answers, DEFAULT_PROFILE)
    }

    #[test]
    fn after_the_pools_handover_bringing_the_home_profile_up_restarts_the_pools_own_dnsmasq() {
        let home = board_home();
        assert!(!home.pool_runs, "on the board NetworkManager lends the addresses");
        assert!(!home.restart_commands().iter().any(|c| c.shown().contains("wick-dnsmasq@")));
        let mut answers = Answers::new();
        answers.insert(pool_unit_state("br-wick"), Answer::Text("active\n".into()));
        let handed = SharedHome { pool_runs: pool_runs(&answers, DEFAULT_PROFILE), ..home };
        let shown: Vec<String> = handed.restart_commands().iter().map(Command::shown).collect();
        assert_eq!(
            shown,
            ["nmcli connection up wick-lan", "systemctl restart hostapd@wlp3s0.service", "systemctl restart wick-dnsmasq@br-wick.service"],
            "the pool's own dnsmasq was bound to the old bridge"
        );
        assert!(pool_unit_look("wick-net-iot").is_none(), "no other profile has the pool's own dnsmasq");
    }

    /// The home network as [`board_home`], read from the answers of
    /// [`with_guest_network`], with the other networks beside it.
    fn home_and_guest() -> (SharedHome, Vec<OtherNetwork>) {
        let mut answers = Answers::new();
        for look in shared_home_looks(DEFAULT_PROFILE).into_iter().chain([other_networks_look()]) {
            answers.insert(look.clone(), with_guest_network(&crate::jobs::name_lookup::upstream::WAY, &look));
        }
        let others = see_other_networks(&answers).unwrap_or_else(|why| panic!("{why}"));
        (see_shared_home(&answers, DEFAULT_PROFILE), others)
    }

    #[test]
    fn the_other_shared_networks_are_found_with_their_bridges_and_access_points() {
        let (home, others) = home_and_guest();
        assert_eq!(home.access_points, ["wlp3s0"]);
        let guest = OtherNetwork {
            profile: "wick-net-guest".into(),
            bridge: "br-guest".into(),
            active: true,
            access_points: vec!["wlp3s0-guest".into()],
        };
        assert_eq!(others, [guest]);
        assert!(see_other_networks(&Answers::new()).is_err(), "not read is not none");
    }

    /// NW3-11: every network's dnsmasq reads the shared folder, so each
    /// comes up again, then the radio once, after both bridges are back.
    #[test]
    fn restarting_every_network_brings_each_profile_up_then_restarts_each_radio_once() {
        let (home, others) = home_and_guest();
        let shown: Vec<String> = restart_every_network(&home, &others).iter().map(Command::shown).collect();
        assert_eq!(
            shown,
            ["nmcli connection up wick-lan", "nmcli connection up wick-net-guest", "systemctl restart hostapd@wlp3s0.service"]
        );
        assert_eq!(networks_words(&others), "the home network and br-guest");
        assert_eq!(restart_every_network(&home, &[]), home.restart_commands(), "alone, the home network restarts as before");
    }

    #[test]
    fn the_board_has_a_shared_home_with_one_access_point_and_no_drop_in_yet() {
        let home = board_home();
        assert!(home.shared && home.bridge.as_deref() == Some("br-wick"));
        assert_eq!(home.access_points, ["wlp3s0"]);
        assert!(!home.ready() && home.problem().is_none());
    }

    #[test]
    fn turning_on_the_folders_makes_them_writes_the_drop_in_and_restarts_the_bridge_and_its_radio() {
        let step = turn_on_folders(&board_home());
        let shown: Vec<String> = step.commands.iter().map(Command::short).collect();
        assert_eq!(
            shown,
            [
                "write /etc/wick/dnsmasq/hosts.d/wick-folder (0 lines)",
                "write /etc/wick/dnsmasq/dhcp-hosts.d/wick-folder (0 lines)",
                "write /etc/NetworkManager/dnsmasq-shared.d/wick.conf (6 lines)",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service",
            ]
        );
        let undo: Vec<String> = step.undo.iter().map(Command::shown).collect();
        assert_eq!(undo, ["nmcli connection up wick-lan", "systemctl restart hostapd@wlp3s0.service"]);
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("Wi-Fi devices too")));
    }

    #[test]
    fn the_no_pool_drop_in_ignores_dhcp_on_one_bridge_only_and_changes_nothing_that_listens() {
        assert_eq!(no_pool("br-wick"), "/etc/NetworkManager/dnsmasq-shared.d/wick-no-pool-br-wick.conf");
        let text = no_pool_text("br-wick");
        let settings: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
        assert_eq!(settings, ["dhcp-ignore=tag:br-wick"]);
        assert_eq!(restart_pool_unit("br-wick").shown(), "systemctl restart wick-dnsmasq@br-wick.service");
        assert_eq!(pool_unit_state("br-wick").shown(), "systemctl show -p ActiveState --value wick-dnsmasq@br-wick.service");
    }

    #[test]
    fn a_drop_in_that_differs_is_not_ready() {
        let mut home = board_home();
        home.drop_in = Some(drop_in());
        assert!(home.ready());
        home.drop_in = Some(drop_in().replace("hosts.d", "other.d"));
        assert!(!home.ready());
    }

    #[test]
    fn a_hosts_file_reads_back_what_it_wrote_and_skips_bad_lines() {
        let name = |t: &str| DomainName::parse(t).unwrap_or_else(|e| panic!("{e}"));
        let entries = vec![("10.77.0.50".parse().unwrap_or(IpAddr::from([0, 0, 0, 0])), vec![name("printer.home.arpa"), name("printer")])];
        let text = hosts_text("Written by wick-router (test).", &entries);
        assert_eq!(text, "# Written by wick-router (test).\n10.77.0.50 printer.home.arpa printer\n");
        assert_eq!(parse_hosts(&text), entries);
        assert!(parse_hosts("1.2.3.4 bad_name\nnot-an-address x.example\n# 1.2.3.4 x.example\n").is_empty());
    }

    #[test]
    fn fixed_addresses_read_from_every_kind_of_file_the_pool_leaves() {
        let text = "# fixed\ndhcp-name-match=set:wpad-ignore,wpad\ndhcp-host=02:00:00:00:00:0e,10.77.0.50,console\n02:00:00:00:00:0f,10.77.0.51\nbad\n";
        let addresses: Vec<Ipv4Addr> = parse_fixed_lines(text).into_iter().map(|f| f.address).collect();
        assert_eq!(addresses, [Ipv4Addr::new(10, 77, 0, 50), Ipv4Addr::new(10, 77, 0, 51)]);
        let home = vec!["br-wick".to_string()];
        let mut answers = Answers::new();
        for look in fixed_address_looks(&home) {
            answers.insert(look, Answer::NoSuchFile);
        }
        answers.insert(Look::file(&own_fixed_addresses("br-wick")), Answer::Text("02:00:00:00:00:0f,10.77.0.51\n".into()));
        assert_eq!(fixed_addresses(&answers, &home).map(|f| f.len()), Ok(1), "a missing file holds nothing; the others are read");
        let mut unreadable = Answers::new();
        for look in fixed_address_looks(&home) {
            unreadable.insert(look, Answer::Failed("permission denied".into()));
        }
        assert!(fixed_addresses(&unreadable, &home).is_err_and(|why| why.len() == 3), "nothing read is not the same as none kept");
    }

    #[test]
    fn a_fixed_address_line_reads_back_and_refuses_group_macs() {
        let mac = Mac::parse("02:00:00:00:00:0d").unwrap_or_else(|e| panic!("{e}"));
        let name = HostName::parse("pixel-9").ok();
        let line = dhcp_host_line(mac, Ipv4Addr::new(10, 77, 0, 50), name.as_ref());
        assert_eq!(line, "02:00:00:00:00:0d,10.77.0.50,pixel-9");
        assert_eq!(parse_dhcp_host_line(&line), Some((mac, Ipv4Addr::new(10, 77, 0, 50), name)));
        assert_eq!(parse_dhcp_host_line("ff:ff:ff:ff:ff:ff,10.77.0.5"), None);
        assert_eq!(parse_dhcp_host_line("02:00:00:00:00:0d,10.77.0.5,wpad"), None);
    }
}
