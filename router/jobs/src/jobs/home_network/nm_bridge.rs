//! The NetworkManager bridge way of running the home networks: bridge
//! profiles in shared mode, and VLAN profiles as their ports.
//!
//! On the board the main home network is the NetworkManager profile
//! `wick-lan`: a bridge, `br-wick`, with the address 10.77.0.1/24, in
//! "shared" mode, so NetworkManager also runs dnsmasq for it (addresses and
//! names) and shares the uplink with it (NAT). hostapd puts the Wi-Fi radio
//! `wlp3s0` into the bridge itself.
//!
//! Every other home network is made the same way: a bridge profile
//! `wick-net-<name>` with bridge `br-<name>`, shared mode, its own address,
//! IPv6 off, spanning tree off (`nmcli connection add type bridge ...`). So
//! each gets its own address pool and name server from NetworkManager, and
//! its own NAT table (`nm-shared-br-<name>`). A VLAN port is a VLAN profile
//! `wick-vlan-<id>` (interface `vlan<id>`, IEEE 802.1Q) on a cable port,
//! made a port of a network's bridge (`connection.master`); NetworkManager
//! brings it up by itself once the cable is there (autoconnect), so the
//! plan does not wait for a cable. The names are named once, in
//! `programs/nmcli.rs`.
//!
//! What only this way has: its own setting, the main profile's name
//! ([`Own`], `wick-lan` unless `home-network.json` says otherwise), and its
//! facts ([`Facts`]: every profile's fields as read, the access points in
//! each bridge, whether the address pool's own dnsmasq runs on a bridge).
//!
//! What it reads: the main profile's fields
//! (`nmcli -t -f connection.id,...,ipv6.addresses connection show wick-lan`),
//! the profile list, each `wick-net-*` profile's same fields, each
//! `wick-vlan-*` profile's VLAN fields, `ip -j addr`, the IPv4 routes (which
//! interface is the uplink), `iw dev`, NetworkManager's device list (which
//! cable ports exist), the address pool's fixed-address files, and
//! `systemctl show -p ActiveState --value wick-dnsmasq@<bridge>.service`.
//!
//! What Apply does, in up to six kinds of step, removals first:
//!
//! 1. take a VLAN port away: `nmcli connection delete wick-vlan-<id>`;
//! 2. take a network away: `nmcli connection delete wick-net-<name>`;
//! 3. the main network: `nmcli connection modify wick-lan ipv4.addresses
//!    <address> bridge.stp <yes|no>`, `nmcli connection up wick-lan`, and
//!    `systemctl restart hostapd@<radio>.service` for each access point in
//!    the bridge (bringing the profile up can rebuild the bridge without the
//!    radio), and the address pool's own dnsmasq if it runs there;
//! 4. move another network: `nmcli connection modify wick-net-<name>
//!    ipv4.addresses <address>`, then the same restarts for its bridge;
//! 5. add a network: `nmcli connection add type bridge ...`, `nmcli
//!    connection up wick-net-<name>`;
//! 6. add a VLAN port: `nmcli connection add type vlan ...`;
//! 7. wired out, a cable port taken out of the home bridge or joined to it:
//!    `nmcli connection delete wick-wired-<port>`, or `nmcli connection add
//!    type ethernet con-name wick-wired-<port> ifname <port>
//!    connection.master br-wick connection.slave-type bridge
//!    connection.autoconnect-priority 10` (NetworkManager joins the port when
//!    a cable is there; the priority wins over its own "Wired connection N").
//!
//! Undo puts back what was read: the old fields, a deleted profile made
//! again from its fields as read, a new profile deleted. Every step is high
//! impact; the main network's step can cut this page off.
//!
//! **Handing over** ([`Way::HANDOVER`], round-3 judging NW3-01): this way
//! and the routed way ([`super::routed`]) drive the same profiles; each says
//! it runs the job only from the main profile's IPv4 method (`shared` here,
//! `manual` there), and each one's plan first sets the method it runs on
//! (`nmcli connection modify wick-lan ipv4.method shared`, the bridge
//! brought up again with its access points and the pool's own dnsmasq).
//! So handing back from the routed way is this way's usual plan, and this
//! way's stop is empty: the routed way's start sets its own method.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{
    CablePort, HomeNetwork, HomeNetworkName, Joins, Member, Network, NetworkSeen, Seen, Settings, Vlan, VlanId, VlanSeen, WiredSeen,
};
use crate::address_plan::{self, Prefix};
use crate::net::IfName;
use crate::networks;
use crate::programs::nmcli::Profile;
use crate::programs::{dnsmasq, hostapd, ip, iw, nft, nmcli, systemctl};

/// The profile the board's home network uses, when the settings name none.
const DEFAULT_PROFILE: &str = networks::MAIN.profile;

/// What both NetworkManager ways read; the routed way adds whether Linux
/// forwards (ARCH-18: named once). The address pool's fixed-address files
/// and its unit's state are read only, so a new address never strands a
/// fixed address and a rebuilt bridge gets its pool back (A23: jobs meet on
/// the machine, never in each other's settings).
pub const READS: &[Allow] = &[
    nmcli::READ_HOME,
    nmcli::READ_LIST,
    nmcli::READ_VLAN,
    nmcli::READ_WIRED,
    nmcli::READ_PARENT,
    nmcli::READ_DEVICE_LIST,
    ip::READ_ADDRESSES,
    ip::READ_ROUTES_V4,
    iw::READ_DEVICES,
    dnsmasq::READ_FIXED_ADDRESSES,
    dnsmasq::READ_OLD_FIXED_ADDRESSES,
    dnsmasq::READ_OWN_FIXED_ADDRESSES,
    dnsmasq::READ_POOL_UNIT,
    dnsmasq::READ_IPV6_DROP_IN,
    dnsmasq::READ_TAILSCALE_DROP_IN,
    nft::READ_RULESET,
];

/// What both NetworkManager ways change; the routed way adds forwarding.
pub const CHANGES: &[Change] = &[
    nmcli::SET_HOME_METHOD,
    Change::high(
        Allow::Program { program: "nmcli", args: &["connection", "modify", "*", "ipv4.addresses", "?", "bridge.stp", "*"] },
        "changes the router's home address or loop protection: every device must ask for a new address",
    ),
    nmcli::BRING_UP,
    hostapd::RESTART,
    dnsmasq::RESTART_POOL_UNIT,
    nmcli::ADD_NETWORK,
    nmcli::CHANGE_NETWORK,
    nmcli::REMOVE_NETWORK,
    nmcli::ADD_VLAN,
    nmcli::REMOVE_VLAN,
    nmcli::ADD_WIRED,
    nmcli::REMOVE_WIRED,
];

pub const WAY: WayAbout = WayAbout {
    job: "home-network",
    id: "nm-bridge",
    title: "NetworkManager bridges, shared mode",
    trade_off: "One setting gives each network its bridge, address pool, local names and a share of the uplink, with nothing extra to install, and VLAN ports are NetworkManager profiles too; NetworkManager chooses dnsmasq's options and its own NAT rules, and every change to a network brings its whole bridge down and up (its devices drop for a few seconds).",
    reads: READS,
    changes: CHANGES,
    needs: &[Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the bridges", install: "apt install network-manager" }],
    source: file!(),
};

pub struct NmBridge;

/// This way's own setting: the main home profile's name. Empty means
/// `wick-lan`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    pub profile: String,
}

impl Own {
    pub(super) fn profile(&self) -> &str {
        if self.profile.is_empty() {
            DEFAULT_PROFILE
        } else {
            &self.profile
        }
    }
}

/// What only this way needs from the machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The main profile's fields as NetworkManager printed them.
    pub fields: BTreeMap<String, String>,
    /// Access points that are ports of the main bridge (restarted with it).
    pub access_points: Vec<String>,
    /// NetworkManager's profile list.
    pub list: Vec<Profile>,
    /// Each other network's profile fields, by network name.
    pub networks: BTreeMap<String, BTreeMap<String, String>>,
    /// Bridges the address pool's own dnsmasq runs on now.
    pub pool_units: Vec<String>,
    /// The IPv6 job's file in the shared folder holds `listen-address=`
    /// (`None`: it could not be read).
    pub ipv6_listens: Option<bool>,
    /// The blocklist's file in the shared folder makes dnsmasq answer on
    /// Tailscale (`None`: it could not be read).
    pub tailscale_listens: Option<bool>,
}

/// A bridge profile's fields as read and checked, so undo puts them back
/// exactly and nothing odd lands on a command line.
#[derive(Clone, Debug, PartialEq, Eq)]
struct BridgeNow {
    address: Prefix,
    method: String,
    ipv6_method: String,
    stp: &'static str,
}

/// The IPv4 and IPv6 methods NetworkManager has, which undo may put back.
const METHODS: &[&str] = &["auto", "dhcp", "manual", "ignore", "disabled", "link-local", "shared"];

fn bridge_now(fields: &BTreeMap<String, String>) -> Option<BridgeNow> {
    let address = fields.get("ipv4.addresses")?.split(',').next().map(str::trim).and_then(|a| Prefix::parse(a).ok())?;
    let stp = match fields.get("bridge.stp").map(String::as_str) {
        Some("yes") => "yes",
        Some("no") => "no",
        _ => return None,
    };
    let method = |key: &str| fields.get(key).map(|m| m.trim().to_string()).filter(|m| METHODS.contains(&m.as_str()));
    Some(BridgeNow { address, method: method("ipv4.method")?, ipv6_method: method("ipv6.method")?, stp })
}

impl Facts {
    /// The two fields this way changes on the main profile, as read and
    /// checked, for undo.
    fn now(&self) -> Option<(Prefix, &'static str)> {
        let address = self.fields.get("ipv4.addresses")?.split(',').next().map(str::trim).and_then(|a| Prefix::parse(a).ok())?;
        let stp = match self.fields.get("bridge.stp").map(String::as_str) {
            Some("yes") => "yes",
            Some("no") => "no",
            _ => return None,
        };
        Some((address, stp))
    }

    fn network(&self, name: &str) -> Option<BridgeNow> {
        self.networks.get(name).and_then(bridge_now)
    }

    fn pool_runs_on(&self, bridge: &str) -> bool {
        self.pool_units.iter().any(|b| b == bridge)
    }
}

/// Every bridge whose profile this way knows: the main one, then the other
/// networks' (by their profile names, so their looks go in the same round).
fn bridges(seen: &Seen, facts: &Facts) -> Vec<String> {
    let mut bridges: Vec<String> = seen.bridge.iter().cloned().collect();
    for profile in networks::network_profiles(&facts.list) {
        if let Some(name) = profile.name.strip_prefix(nmcli::NETWORK_PROFILE_PREFIX) {
            bridges.push(nmcli::network_bridge(name));
        }
    }
    bridges
}

impl Way<HomeNetwork> for NmBridge {
    type Own = Own;
    type Facts = Facts;
    const HANDOVER: bool = true;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Look> {
        let mut looks = vec![
            nmcli::show(nmcli::HOME_FIELDS, own.profile()),
            nmcli::list(),
            nmcli::device_list(),
            ip::addresses(),
            ip::routes_v4(),
            iw::devices(),
        ];
        let bridges = bridges(seen, facts);
        // The pool's fixed addresses, with the dnsmasq way's file for each
        // bridge once it is known, and whether its own dnsmasq runs there.
        looks.extend(dnsmasq::fixed_address_looks(&bridges));
        looks.extend(bridges.iter().filter(|b| crate::net::is_interface_name(b)).map(|b| dnsmasq::pool_unit_state(b)));
        looks.extend(networks::network_profiles(&facts.list).iter().map(|p| nmcli::show(nmcli::HOME_FIELDS, &p.name)));
        looks.extend(nmcli::vlan_profiles(&facts.list).iter().map(|p| nmcli::show(nmcli::VLAN_FIELDS, &p.name)));
        looks.extend(nmcli::wired_profiles(&facts.list).iter().map(|p| nmcli::show(nmcli::WIRED_FIELDS, &p.name)));
        looks.extend(uplink_profiles(&facts.list).iter().map(|p| nmcli::parent(&p.name)));
        looks.push(nft::ruleset());
        looks.push(Look::file(dnsmasq::IPV6_DROP_IN));
        looks.push(Look::file(dnsmasq::TAILSCALE_DROP_IN));
        looks
    }

    fn see(&self, _settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let profile = own.profile();
        let mut seen = Seen {
            profile: Some(profile.to_string()),
            source: format!("NetworkManager profiles {profile} and wick-net-*, ip and iw"),
            ..Seen::default()
        };
        let mut facts = Facts::default();
        see_main(&mut seen, &mut facts, answers, profile);
        facts.list = answers.text(&nmcli::list()).map(nmcli::parse_list).unwrap_or_default();
        let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
        let radios = answers.text(&iw::devices()).map(iw::parse_devices).unwrap_or_default();
        let devices = answers.text(&nmcli::device_list()).map(nmcli::parse_device_list).unwrap_or_default();
        let routes = answers.text(&ip::routes_v4()).and_then(|t| ip::parse_routes(t, false).ok()).unwrap_or_default();
        seen.uplink = routes.iter().find(|r| r.is_internet_road()).and_then(|r| r.dev.clone());
        seen.uplink_ports = uplink_ports(&routes, &facts.list, answers);
        seen.interfaces = interfaces.iter().map(|i| i.ifname.clone()).collect();
        let members = |bridge: &str| -> Vec<Member> {
            interfaces
                .iter()
                .filter(|i| i.master.as_deref() == Some(bridge))
                .map(|i| Member {
                    interface: i.ifname.clone(),
                    kind: member_kind(&i.ifname, &radios, &devices),
                    state: i.operstate.clone().unwrap_or_default(),
                })
                .collect()
        };
        if let Some(bridge) = seen.bridge.clone() {
            facts.access_points = iw::access_points_in(&bridge, &interfaces, &radios);
            seen.members = members(&bridge);
        }
        let ports = |bridge: &str| Ports { members: members(bridge), access_points: iw::access_points_in(bridge, &interfaces, &radios) };
        see_networks(&mut seen, &mut facts, answers, &ports);
        see_vlans(&mut seen, &facts, answers);
        see_wired(&mut seen, &facts, answers);
        seen.cable_ports = cable_ports(&devices, &interfaces);
        seen.claims = address_plan::seen_claims(&interfaces, &named_networks(&seen));
        let bridges = bridges(&seen, &facts);
        match dnsmasq::fixed_addresses(answers, &bridges) {
            Ok(found) => seen.fixed_addresses = found.into_iter().map(|f| f.address).collect(),
            Err(why) => seen.notes.extend(why.into_iter().map(|w| format!("The address pool's fixed addresses could not be read: {w}"))),
        }
        facts.pool_units =
            bridges.into_iter().filter(|b| systemctl::running(answers.get(&dnsmasq::pool_unit_state(b))) == Some(true)).collect();
        facts.ipv6_listens = dnsmasq::ipv6_listens(answers.get(&Look::file(dnsmasq::IPV6_DROP_IN)));
        facts.tailscale_listens = dnsmasq::answers_on_tailscale(answers.get(&Look::file(dnsmasq::TAILSCALE_DROP_IN)));
        seen.own_pool_runs = seen.bridge.as_ref().map(|b| facts.pool_runs_on(b));
        seen.shared_elsewhere = match (answers.get(&nft::ruleset()), seen.address) {
            (Some(Answer::Text(text)), Some(address)) => {
                nft::parse_ruleset(text).ok().map(|r| shared_by_another_table(&r, seen.bridge.as_deref().unwrap_or_default(), address))
            }
            _ => None,
        };
        (seen, facts)
    }

    /// A positive claim from the main profile (A32): it is in shared mode.
    fn in_use(&self, seen: &Seen, _facts: &Facts) -> bool {
        seen.bridge.is_some() && seen.address.is_some() && seen.method.as_deref() == Some(SHARED)
    }

    fn adopt(&self, seen: &Seen, _facts: &Facts) -> (Settings, Own) {
        let networks: Vec<Network> = seen
            .networks
            .iter()
            .filter_map(|n| Some(Network { name: HomeNetworkName::parse(&n.name).ok()?, address: n.address? }))
            .collect();
        let joins = |bridge: &str| -> Option<Joins> {
            if seen.bridge.as_deref() == Some(bridge) {
                return Some(Joins::Main);
            }
            networks.iter().find(|n| n.name.bridge() == bridge).map(|n| Joins::Other(n.name.clone()))
        };
        let vlans = seen
            .vlans
            .iter()
            .filter_map(|v| Some(Vlan { id: VlanId::try_from(v.id).ok()?, port: IfName::parse(&v.port).ok()?, joins: joins(&v.bridge)? }))
            .collect();
        let settings = Settings {
            address: seen.address,
            spanning_tree: seen.spanning_tree.unwrap_or(false),
            networks,
            vlans,
            wired_ports: seen
                .wired
                .iter()
                .filter(|w| seen.bridge.as_deref() == Some(w.bridge.as_str()))
                .filter_map(|w| IfName::parse(&w.port).ok())
                .collect(),
            tuning: Default::default(),
        };
        (settings, Own { profile: DEFAULT_PROFILE.to_string() })
    }

    fn check(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Problem> {
        bridge_problems(new, own, seen, facts)
    }

    fn plan(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Plan {
        let mut steps: Vec<Step> = method_step(SHARED, own, seen, facts).into_iter().collect();
        steps.extend(steps_for(new, own, seen, facts));
        Plan::new(steps)
    }
}

/// NetworkManager's IPv4 method for a home network it shares.
pub(super) const SHARED: &str = "shared";

/// The step that puts the main profile in `method` (`shared` or `manual`)
/// when it is not, and brings the bridge up again with what is bound to it;
/// undo puts the old method back the same way. `None` when it is already.
pub(super) fn method_step(method: &str, own: &Own, seen: &Seen, facts: &Facts) -> Option<Step> {
    let (Some(bridge), Some(before)) = (seen.bridge.as_deref(), seen.method.as_deref()) else { return None };
    if before == method || own.profile() != networks::MAIN.profile {
        return None;
    }
    let set = |method: &str| {
        let args = ["connection", "modify", networks::MAIN.profile, "ipv4.method", method];
        Command::program_with("nmcli", args.map(String::from).to_vec())
    };
    let restarts = restarts(own.profile(), bridge, &facts.access_points, facts);
    let says = if method == SHARED {
        format!("Put the home network ({bridge}) back in NetworkManager's shared mode and restart it")
    } else {
        format!("Take the home network ({bridge}) out of NetworkManager's shared mode: a plain routed bridge, and restart it")
    };
    let mut step = Step::new(says).run(set(method));
    for command in &restarts {
        step = step.run(command.clone());
    }
    step = step.undo(set(before));
    for command in restarts {
        step = step.undo(command);
    }
    Some(step)
}

/// What every plan of the home networks checks, whichever method the main
/// profile runs: its name, that it and its fields can be read (so undo is
/// exact), and each other network's fields before it is changed. The main
/// profile must be shared or a plain routed bridge.
pub(super) fn bridge_problems(new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Problem> {
    if !crate::net::is_interface_name(own.profile()) {
        return vec![Problem::general("The profile name in home-network.json (way_settings) must be a plain name like wick-lan.")];
    }
    if seen.bridge.is_none() {
        return vec![Problem::general(format!(
            "The home profile {} or its bridge could not be read, so nothing can be planned.",
            own.profile()
        ))];
    }
    let mut problems = Vec::new();
    if !matches!(seen.method.as_deref(), Some(SHARED) | Some(super::routed::MANUAL)) {
        problems.push(Problem::general(format!(
                "The profile {} runs IPv4 as {}; the home network's ways run only a bridge NetworkManager shares (shared) or a plain routed bridge (manual).",
                own.profile(),
                seen.method.clone().unwrap_or_else(|| "unknown".into())
            )));
    }
    if facts.now().is_none() {
        problems.push(Problem::general(
            "The profile's address or spanning-tree field could not be read, so a change could not be undone exactly.",
        ));
    }
    let adds_a_network = new.networks.iter().any(|n| !seen.networks.iter().any(|s| s.name == n.name.as_str()));
    match (adds_a_network, facts.ipv6_listens) {
        (true, Some(true)) => problems.push(Problem::about(
            "networks",
            "IPv6 answers names at the home network's own IPv6 address (listen-address in wick-ipv6.conf), and every network NetworkManager shares reads that file: a new network's dnsmasq would stop. Turn IPv6 off on the IPv6 page first, then add the network.",
        )),
        (true, None) => problems.push(Problem::about(
            "networks",
            format!("{} could not be read, so whether a new network's dnsmasq could start is not known.", dnsmasq::IPV6_DROP_IN),
        )),
        _ => {}
    }
    match (adds_a_network, facts.tailscale_listens) {
        (true, Some(true)) => problems.push(Problem::about(
            "networks",
            "The blocklist answers names on Tailscale (interface=tailscale0 in wick-tailscale.conf), and every network NetworkManager shares reads that file: a new network's dnsmasq would try the same address and stop. Turn \"Ad block everywhere through Tailscale\" off on the blocklist page first, then add the network.",
        )),
        (true, None) => problems.push(Problem::about(
            "networks",
            format!("{} could not be read, so whether a new network's dnsmasq could start is not known.", dnsmasq::TAILSCALE_DROP_IN),
        )),
        _ => {}
    }
    for network in &seen.networks {
        let wanted = new.networks.iter().find(|n| n.name.as_str() == network.name);
        let touched = wanted.is_none_or(|w| Some(w.address) != network.address);
        if touched && facts.network(&network.name).is_none() {
            problems.push(Problem::about(
                "networks",
                format!(
                    "The profile {}'s fields could not be read, so changing or removing it could not be undone exactly.",
                    network.profile
                ),
            ));
        }
    }
    problems
}

/// Every step but the method's: VLAN ports and networks going, the main
/// network, networks moving or coming, VLAN ports coming. Shared by both
/// ways: the other networks are made in shared mode whatever the main one
/// runs as.
pub(super) fn steps_for(new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Step> {
    let Some(main_bridge) = seen.bridge.clone() else { return Vec::new() };
    let mut steps = Vec::new();
    steps.extend(vlans_going(new, seen, &main_bridge).into_iter().map(remove_vlan_step));
    steps.extend(wired_going(new, seen).into_iter().map(remove_wired_step));
    for network in seen.networks.iter().filter(|n| !new.networks.iter().any(|w| w.name.as_str() == n.name)) {
        steps.extend(remove_network_step(network, facts));
    }
    steps.extend(main_step(new, own, seen, facts));
    for network in &new.networks {
        match seen.networks.iter().find(|n| n.name == network.name.as_str()) {
            Some(now) if now.address != Some(network.address) => steps.extend(move_network_step(network, now, facts)),
            Some(_) => {}
            None => steps.push(add_network_step(network)),
        }
    }
    steps.extend(vlans_coming(new, seen, &main_bridge).into_iter().map(|v| add_vlan_step(v, &main_bridge)));
    steps.extend(wired_coming(new, seen, &main_bridge).into_iter().map(|p| add_wired_step(p, &main_bridge)));
    steps
}

/// Does a table other than NetworkManager's shared one share the
/// addresses of this home network (a masquerade from its network, or one
/// that names its bridge)? Read from the running rules (A42's way: the
/// machine, never another job's settings).
pub(super) fn shared_by_another_table(ruleset: &nft::Ruleset, bridge: &str, address: Prefix) -> bool {
    let network = address.network().to_string();
    let names_bridge = |rule: &str| rule.split(|c: char| c.is_whitespace() || "\"{},".contains(c)).any(|word| word == bridge);
    ruleset
        .masquerades()
        .into_iter()
        .filter(|m| !m.table.starts_with("nm-shared-"))
        .any(|m| m.source.as_deref() == Some(network.as_str()) || (!bridge.is_empty() && names_bridge(&m.rule)))
}

/// Profiles that carry an uplink on top of a port: PPPoE logins and VLANs
/// other than the home's own VLAN ports.
fn uplink_profiles(list: &[Profile]) -> Vec<&Profile> {
    list.iter()
        .filter(|p| p.active && (p.kind == "pppoe" || (p.kind == "vlan" && !p.name.starts_with(nmcli::VLAN_PROFILE_PREFIX))))
        .collect()
}

/// Every interface an uplink rides on: those a road to the internet leaves
/// by in any routing table, and the ports under a PPPoE login or a
/// provider's VLAN, followed down (`ppp0` on `end0.7` on `end0`). A home
/// VLAN may ride on none of them (round-3 judging, NW3-12).
fn uplink_ports(routes: &[ip::Route], list: &[Profile], answers: &Answers) -> Vec<String> {
    let mut ports = crate::firewall::roads_out(routes);
    let parents: Vec<(String, String)> = uplink_profiles(list)
        .into_iter()
        .filter_map(|p| Some((p.device.clone()?, nmcli::parse_parent(answers.text(&nmcli::parent(&p.name))?)?)))
        .collect();
    let mut changed = true;
    while changed {
        changed = false;
        for (device, parent) in &parents {
            if ports.contains(device) && !ports.contains(parent) {
                ports.push(parent.clone());
                changed = true;
            }
        }
    }
    ports
}

/// The main profile's fields, and what the job sees of the main network.
fn see_main(seen: &mut Seen, facts: &mut Facts, answers: &Answers, profile: &str) {
    match answers.get(&nmcli::show(nmcli::HOME_FIELDS, profile)) {
        Some(Answer::Text(text)) => {
            facts.fields = nmcli::parse_fields(text);
            let get = |key: &str| facts.fields.get(key).cloned().unwrap_or_default();
            seen.bridge = Some(get("connection.interface-name")).filter(|b| crate::net::is_interface_name(b));
            seen.method = Some(get("ipv4.method")).filter(|m| !m.is_empty());
            seen.address = get("ipv4.addresses").split(',').next().and_then(|a| Prefix::parse(a.trim()).ok());
            seen.spanning_tree = match get("bridge.stp").as_str() {
                "yes" => Some(true),
                "no" => Some(false),
                _ => None,
            };
        }
        Some(Answer::Failed(why)) => seen.notes.push(format!("The profile {profile} could not be read: {why}")),
        _ => {}
    }
}

/// Each `wick-net-*` profile: its fields, bridge, ports and access points.
/// What is joined into one bridge: its ports, and which are access points.
struct Ports {
    members: Vec<Member>,
    access_points: Vec<String>,
}

fn see_networks(seen: &mut Seen, facts: &mut Facts, answers: &Answers, ports: &dyn Fn(&str) -> Ports) {
    for profile in networks::network_profiles(&facts.list.clone()) {
        let Some(name) = profile.name.strip_prefix(nmcli::NETWORK_PROFILE_PREFIX) else { continue };
        let fields = match answers.get(&nmcli::show(nmcli::HOME_FIELDS, &profile.name)) {
            Some(Answer::Text(text)) => nmcli::parse_fields(text),
            Some(Answer::Failed(why)) => {
                seen.notes.push(format!("The profile {} could not be read: {why}", profile.name));
                BTreeMap::new()
            }
            _ => BTreeMap::new(),
        };
        let bridge = fields
            .get("connection.interface-name")
            .filter(|b| crate::net::is_interface_name(b))
            .cloned()
            .unwrap_or_else(|| nmcli::network_bridge(name));
        let Ports { members, access_points } = ports(&bridge);
        seen.networks.push(NetworkSeen {
            name: name.to_string(),
            profile: profile.name.clone(),
            address: fields.get("ipv4.addresses").and_then(|a| Prefix::parse(a.split(',').next().unwrap_or_default().trim()).ok()),
            method: fields.get("ipv4.method").cloned().filter(|m| !m.is_empty()),
            bridge,
            active: profile.active,
            members,
            access_points,
        });
        facts.networks.insert(name.to_string(), fields);
    }
}

/// The router's cable ports: NetworkManager's Ethernet devices it manages
/// (a container's `veth` is unmanaged), and the bridge each is a plain port
/// of, if any.
fn cable_ports(devices: &[nmcli::Device], interfaces: &[ip::Interface]) -> Vec<CablePort> {
    let master = |name: &str| interfaces.iter().find(|i| i.ifname == name).and_then(|i| i.master.clone());
    devices
        .iter()
        .filter(|d| d.kind == "ethernet" && d.state != "unmanaged")
        .map(|d| CablePort { interface: d.interface.clone(), state: d.state.clone(), bridge: master(&d.interface) })
        .collect()
}

/// Words for the networks this job knows, for the address plan's claims.
fn named_networks(seen: &Seen) -> Vec<(String, String)> {
    let mut named: Vec<(String, String)> = seen.bridge.iter().map(|b| (b.clone(), "the home network".to_string())).collect();
    named.extend(seen.networks.iter().map(|n| (n.bridge.clone(), format!("the network {}", n.name))));
    named.extend(seen.uplink.iter().map(|u| (u.clone(), "the uplink".to_string())));
    named
}

/// Each `wick-vlan-*` profile: its id, cable port and bridge.
fn see_vlans(seen: &mut Seen, facts: &Facts, answers: &Answers) {
    for profile in nmcli::vlan_profiles(&facts.list) {
        let Some(Answer::Text(text)) = answers.get(&nmcli::show(nmcli::VLAN_FIELDS, &profile.name)) else {
            seen.notes.push(format!("The VLAN profile {} could not be read.", profile.name));
            continue;
        };
        let fields = nmcli::parse_fields(text);
        let get = |key: &str| fields.get(key).cloned().unwrap_or_default();
        let Ok(id) = get("vlan.id").parse::<u16>() else { continue };
        seen.vlans.push(VlanSeen {
            id,
            profile: profile.name.clone(),
            port: get("vlan.parent"),
            bridge: get("connection.master"),
            active: profile.active,
        });
    }
}

/// Each `wick-wired-*` profile: its cable port and bridge.
fn see_wired(seen: &mut Seen, facts: &Facts, answers: &Answers) {
    for profile in nmcli::wired_profiles(&facts.list) {
        let Some(Answer::Text(text)) = answers.get(&nmcli::show(nmcli::WIRED_FIELDS, &profile.name)) else {
            seen.notes.push(format!("The wired-out profile {} could not be read.", profile.name));
            continue;
        };
        let fields = nmcli::parse_fields(text);
        let get = |key: &str| fields.get(key).cloned().unwrap_or_default();
        seen.wired.push(WiredSeen {
            port: get("connection.interface-name"),
            profile: profile.name.clone(),
            bridge: get("connection.master"),
            active: profile.active,
        });
    }
}

/// The restarts a rebuilt bridge needs: bring its profile up, restart
/// hostapd for each access point in it (hostapd puts the radio back into
/// the bridge), and the address pool's own dnsmasq if it runs there (its
/// sockets were bound to the old bridge).
fn restarts(profile: &str, bridge: &str, access_points: &[String], facts: &Facts) -> Vec<Command> {
    let mut commands = nmcli::bring_up_bridge(profile, access_points);
    if facts.pool_runs_on(bridge) {
        commands.push(dnsmasq::restart_pool_unit(bridge));
    }
    commands
}

/// The main network's step, when its address or loop protection changes.
fn main_step(new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Option<Step> {
    let (wanted, (before, stp_before)) = (new.address?, facts.now()?);
    let bridge = seen.bridge.as_deref()?;
    let stp = if new.spanning_tree { "yes" } else { "no" };
    if wanted == before && stp == stp_before {
        return None;
    }
    let profile = own.profile().to_string();
    let modify = |address: &Prefix, stp: &str| {
        let args = ["connection", "modify", &profile, "ipv4.addresses", &address.to_string(), "bridge.stp", stp];
        Command::program_with("nmcli", args.map(String::from).to_vec())
    };
    let restarts = restarts(&profile, bridge, &facts.access_points, facts);
    let says = if wanted == before {
        format!("Turn cable-loop protection {} on the home network and restart it", if new.spanning_tree { "on" } else { "off" })
    } else {
        format!("Move the home network to {} (router {}) and restart it", wanted.network(), wanted.address())
    };
    let mut step = Step::new(says).run(modify(&wanted, stp));
    for command in &restarts {
        step = step.run(command.clone());
    }
    step = step.undo(modify(&before, stp_before));
    for command in restarts {
        step = step.undo(command);
    }
    Some(step.notice(notice(&before, &wanted, seen, new.spanning_tree)))
}

fn add_network_step(network: &Network) -> Step {
    let (profile, bridge) = (network.name.profile(), network.name.bridge());
    let add = nmcli::add_network(network.name.as_str(), "shared", &network.address.to_string(), "disabled", false);
    Step::new(format!("Make the network {} on {bridge} with the router at {}", network.name, network.address))
        .run(add)
        .run(Command::program_with("nmcli", vec!["connection".into(), "up".into(), profile.clone()]))
        .undo(nmcli::delete(&profile))
        .notice(format!(
            "A new network {bridge} ({}) appears, with nothing in it yet; nobody else notices. Its devices will get addresses from NetworkManager's pool there and share the internet. While the gatekeeper is on, they are turned away until {bridge} is named in one of its zones.",
            network.address.network()
        ))
}

fn move_network_step(network: &Network, now: &NetworkSeen, facts: &Facts) -> Option<Step> {
    let before = facts.network(&now.name)?;
    let restarts = restarts(&now.profile, &now.bridge, &now.access_points, facts);
    let mut step = Step::new(format!("Move the network {} to {} and restart it", network.name, network.address.network()))
        .run(nmcli::change_network(network.name.as_str(), &network.address.to_string()));
    for command in &restarts {
        step = step.run(command.clone());
    }
    step = step.undo(nmcli::change_network(network.name.as_str(), &before.address.to_string()));
    for command in restarts {
        step = step.undo(command);
    }
    Some(step.notice(format!(
        "Every device on {} drops for a few seconds and must ask for a new address in {}.",
        now.bridge,
        network.address.network()
    )))
}

fn remove_network_step(network: &NetworkSeen, facts: &Facts) -> Option<Step> {
    let before = facts.network(&network.name)?;
    let up = Command::program_with("nmcli", vec!["connection".into(), "up".into(), network.profile.clone()]);
    let again = nmcli::add_network(&network.name, &before.method, &before.address.to_string(), &before.ipv6_method, before.stp == "yes");
    Some(
        Step::new(format!("Remove the network {} ({})", network.name, network.bridge))
            .run(nmcli::delete(&network.profile))
            .undo(again)
            .undo(up)
            .notice(format!("Every device on {} ({}) loses its network.", network.bridge, before.address.network())),
    )
}

/// The VLAN ports to take away: gone from the settings, or on another port
/// or bridge now.
fn vlans_going<'a>(new: &Settings, seen: &'a Seen, main: &str) -> Vec<&'a VlanSeen> {
    let same = |v: &VlanSeen, w: &Vlan| v.id == w.id.get() && v.port == w.port.as_str() && v.bridge == Settings::bridge_of(&w.joins, main);
    seen.vlans.iter().filter(|v| !new.vlans.iter().any(|w| same(v, w))).collect()
}

/// The VLAN ports to make: new in the settings, or on another port or
/// bridge than now.
fn vlans_coming<'a>(new: &'a Settings, seen: &Seen, main: &str) -> Vec<&'a Vlan> {
    let same = |v: &VlanSeen, w: &Vlan| v.id == w.id.get() && v.port == w.port.as_str() && v.bridge == Settings::bridge_of(&w.joins, main);
    new.vlans.iter().filter(|w| !seen.vlans.iter().any(|v| same(v, w))).collect()
}

fn remove_vlan_step(vlan: &VlanSeen) -> Step {
    Step::new(format!("Take VLAN {} off {}", vlan.id, vlan.port))
        .run(nmcli::delete(&vlan.profile))
        .undo(nmcli::add_vlan(vlan.id, &vlan.port, &vlan.bridge))
        .notice(format!("Devices behind VLAN {} on {} lose their network ({}).", vlan.id, vlan.port, vlan.bridge))
}

fn add_vlan_step(vlan: &Vlan, main: &str) -> Step {
    let bridge = Settings::bridge_of(&vlan.joins, main);
    Step::new(format!("Join VLAN {} on {} to {bridge}", vlan.id, vlan.port))
        .run(nmcli::add_vlan(vlan.id.get(), vlan.port.as_str(), &bridge))
        .undo(nmcli::delete(&nmcli::vlan_profile(vlan.id.get())))
        .notice(format!(
            "Frames tagged {} on {} join {bridge} as soon as a cable is there; untagged frames on {} are not changed. The switch must tag the same number.",
            vlan.id, vlan.port, vlan.port
        ))
}

/// The wired-out ports to take away: gone from the settings.
fn wired_going<'a>(new: &Settings, seen: &'a Seen) -> Vec<&'a WiredSeen> {
    seen.wired
        .iter()
        .filter(|w| !new.wired_ports.iter().any(|p| p.as_str() == w.port) || Some(w.bridge.as_str()) != seen.bridge.as_deref())
        .collect()
}

/// The wired-out ports to make: new in the settings.
fn wired_coming<'a>(new: &'a Settings, seen: &Seen, main: &str) -> Vec<&'a IfName> {
    new.wired_ports.iter().filter(|p| !seen.wired.iter().any(|w| w.port == p.as_str() && w.bridge == main)).collect()
}

fn remove_wired_step(wired: &WiredSeen) -> Step {
    Step::new(format!("Take {} out of the home network (wired out)", wired.port))
        .run(nmcli::delete(&wired.profile))
        .undo(nmcli::add_wired(&wired.port, &wired.bridge))
        .notice(format!("Whatever is plugged into {} loses its home network ({}).", wired.port, wired.bridge))
}

fn add_wired_step(port: &IfName, main: &str) -> Step {
    Step::new(format!("Wired out: join {port} to {main}"))
        .run(nmcli::add_wired(port.as_str(), main))
        .undo(nmcli::delete(&nmcli::wired_profile(port.as_str())))
        .notice(format!(
            "A computer, switch or Wi-Fi access point plugged into {port} joins {main} as soon as a cable is there: it gets a home address and the blocklist's names over the cable. Nothing on the home network drops."
        ))
}

/// What people notice, with the lock-out warning when the address moves
/// (docs/standard.md E-07).
fn notice(before: &Prefix, wanted: &Prefix, seen: &Seen, stp: bool) -> String {
    let mut says = String::from("The home network restarts: every device drops for a few seconds, and Wi-Fi devices too, because the access point is restarted to rejoin the bridge.");
    if before.address() == wanted.address() && before.length() != wanted.length() {
        // Only the size changes (round-4 LN-2): the router keeps its
        // address, so nobody reaching this page through it is cut off.
        let (from, to) = (before.network(), wanted.network());
        says.push_str(&if wanted.length() < before.length() {
            format!(" The home network grows from {from} to {to}; the router stays at {}.", wanted.address())
        } else {
            format!(
                " The home network shrinks from {from} to {to}; the router stays at {}. A device whose address is outside {to} must ask again (reconnect it).",
                wanted.address()
            )
        });
    } else if before.address() != wanted.address() {
        says.push_str(&format!(
            " The router moves from {} to {}: devices keep their old addresses until they ask again (reconnect them). If you reach this page at {}, you are cut off: it answers only on the addresses wickd.json lists, so add {} there first or come back through Tailscale or the router itself; without Keep in time, everything goes back.",
            before.address(),
            wanted.address(),
            before.address(),
            wanted.address()
        ));
    }
    if stp && seen.spanning_tree != Some(true) {
        says.push_str(" With loop protection on, every port waits about 30 s before it carries anything.");
    }
    says
}

/// What a bridge port is, in plain words.
fn member_kind(interface: &str, radios: &[iw::Radio], devices: &[nmcli::Device]) -> String {
    if radios.iter().any(|r| r.interface == interface && r.is_access_point()) {
        return "Wi-Fi access point".to_string();
    }
    match devices.iter().find(|d| d.interface == interface).map(|d| d.kind.as_str()) {
        Some("ethernet") => "cable port".to_string(),
        Some("wifi") => "Wi-Fi radio".to_string(),
        Some("vlan") => "VLAN port".to_string(),
        Some(other) => other.to_string(),
        None => "port".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::concept as this_job;
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::test_board::{adopted, Board};

    use wick_core::{Impact, Proposal};

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        concept.propose(&typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>())
    }

    /// The board logged in over PPPoE (`dsl` on `ppp0`, on `end0`), with a
    /// spare uplink waiting on `enx020000000e70` in a table of its own.
    fn on_a_login() -> Board {
        let dsl = "dsl:00000000-0000-4000-8000-00000000000e:pppoe:ppp0:yes:/etc/NetworkManager/system-connections/dsl.nmconnection\n";
        Board::recorded()
            .changing(nmcli::list(), move |text| format!("{text}{dsl}"))
            .answer(nmcli::parent("dsl"), "connection.id:dsl\nconnection.type:pppoe\npppoe.parent:end0\n")
            .answer(ip::routes_v4(), r#"[{"dst":"default","dev":"ppp0","protocol":"static","metric":50,"flags":[]},{"dst":"default","dev":"enx020000000e70","table":"201","protocol":"static","flags":[]},{"dst":"10.77.0.0/24","dev":"br-wick","protocol":"kernel","scope":"link","flags":[]}]"#)
    }

    #[test]
    fn a_home_vlan_on_the_port_under_a_login_or_a_spare_uplink_is_refused() {
        let concept = on_a_login().adopted(this_job());
        for port in ["end0", "enx020000000e70"] {
            let line = format!("20 {port} home");
            let says: Vec<String> = propose(&concept, &[("vlans", &line)]).problems().iter().map(|p| p.says.clone()).collect();
            assert!(says.iter().any(|s| s.contains(&format!("{port} carries an uplink"))), "{port}: {says:?}");
        }
    }

    fn shown(proposal: &Proposal) -> Vec<Vec<String>> {
        proposal.plan().steps.iter().map(|s| s.commands.iter().map(Command::shown).collect()).collect()
    }

    // Synthetic (the board has no guest network yet): the board after this
    // way made `guest` (10.78.0.1/24) and VLAN 20 on end0 into it, with the
    // address pool's own dnsmasq running on br-wick. The list, the profiles'
    // fields and the new interfaces are written as NetworkManager 1.46 and
    // ip would print them.
    const LIST: &str = "wick-lan:00000000-0000-4000-8000-000000000001:bridge:br-wick:yes:/etc/NetworkManager/system-connections/wick-lan.nmconnection\nwick-net-guest:00000000-0000-4000-8000-000000000021:bridge:br-guest:yes:/etc/NetworkManager/system-connections/wick-net-guest.nmconnection\nwick-vlan-20:00000000-0000-4000-8000-000000000022:vlan:vlan20:yes:/etc/NetworkManager/system-connections/wick-vlan-20.nmconnection\n";
    const GUEST: &str = "connection.id:wick-net-guest\nconnection.uuid:00000000-0000-4000-8000-000000000021\nconnection.interface-name:br-guest\nipv4.method:shared\nipv4.addresses:10.78.0.1/24\nbridge.stp:no\nipv6.method:disabled\nipv6.addresses:\n";
    const VLAN: &str = "connection.id:wick-vlan-20\nconnection.interface-name:vlan20\nvlan.parent:end0\nvlan.id:20\nconnection.master:br-guest\nconnection.slave-type:bridge\n";

    fn with_guest_addresses() -> String {
        let mut interfaces: Vec<serde_json::Value> = serde_json::from_str(&crate::programs::fixture("ip-addr.json")).unwrap_or_default();
        interfaces.push(serde_json::json!({"ifname": "br-guest", "operstate": "UP", "addr_info": [{"family": "inet", "local": "10.78.0.1", "prefixlen": 24}]}));
        interfaces.push(serde_json::json!({"ifname": "vlan20", "operstate": "LOWERLAYERDOWN", "master": "br-guest", "addr_info": []}));
        serde_json::to_string(&interfaces).unwrap_or_default()
    }

    fn guest_board() -> Concept {
        Board::recorded()
            .answer(nmcli::list(), LIST)
            .answer(nmcli::show(nmcli::HOME_FIELDS, "wick-net-guest"), GUEST)
            .answer(nmcli::show(nmcli::VLAN_FIELDS, "wick-vlan-20"), VLAN)
            .answer(ip::addresses(), with_guest_addresses())
            .answer(dnsmasq::pool_unit_state("br-wick"), "active\n")
            .adopted(this_job())
    }

    #[test]
    fn the_boards_home_network_is_adopted_as_it_runs() {
        let concept = adopted(this_job());
        let settings = concept.settings();
        assert!(settings.contains("\"address\": \"10.77.0.1/24\"") && settings.contains("\"spanning_tree\": true"), "{settings}");
        assert!(settings.contains("\"networks\": []") && settings.contains("\"vlans\": []"), "the board has no other network yet");
        let page = concept.page().labels().join("\n");
        for expected in [
            "br-wick",
            "wick-lan",
            "10.77.0.0/24",
            "253 devices",
            "shared: NetworkManager",
            "wlp3s0",
            "Wi-Fi access point",
            "172.17.0.0/16",
            "a Docker bridge",
            "Cable ports: end0 (unavailable), enx020000000e70 (unavailable)",
            "bonding, IEEE 802.1AX",
        ] {
            assert!(page.contains(expected), "{expected} in {page}");
        }
        assert!(concept.page().anchors().contains(&"vlans"), "the old menus' Switch and VLAN items land on a real card");
    }

    #[test]
    fn moving_the_home_network_restarts_it_and_warns_of_the_lock_out() {
        let proposal = propose(&adopted(this_job()), &[("address", "10.78.0.1/24")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let shown: Vec<String> = step.commands.iter().map(Command::shown).collect();
        assert_eq!(
            shown,
            [
                "nmcli connection modify wick-lan ipv4.addresses 10.78.0.1/24 bridge.stp yes",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service"
            ]
        );
        let undo: Vec<String> = step.undo.iter().map(Command::shown).collect();
        assert_eq!(
            undo,
            [
                "nmcli connection modify wick-lan ipv4.addresses 10.77.0.1/24 bridge.stp yes",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service"
            ]
        );
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("you are cut off") && n.contains("wickd.json")));
        assert_eq!((step.impact(), proposal.impact()), (Impact::High, Impact::High));
    }

    /// LN-2: only the size changes, so the router stays where it is and
    /// nobody is cut off; the notice says the network grows or shrinks.
    #[test]
    fn changing_only_the_size_says_the_network_grows_and_the_router_stays() {
        let grows = propose(&adopted(this_job()), &[("address", "10.77.0.1/23")]);
        let notice = grows.plan().steps.first().and_then(|s| s.notice.clone()).unwrap_or_default();
        assert!(!notice.contains("moves from") && !notice.contains("cut off"), "{notice}");
        assert!(notice.contains("grows from 10.77.0.0/24 to 10.77.0.0/23") && notice.contains("stays at 10.77.0.1"), "{notice}");
        let shrinks = propose(&adopted(this_job()), &[("address", "10.77.0.1/25")]);
        let notice = shrinks.plan().steps.first().and_then(|s| s.notice.clone()).unwrap_or_default();
        assert!(notice.contains("shrinks") && notice.contains("reconnect"), "{notice}");
    }

    #[test]
    fn turning_loop_protection_off_keeps_the_address() {
        let proposal = propose(&adopted(this_job()), &[("spanning_tree", "off")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(step.commands[0].shown(), "nmcli connection modify wick-lan ipv4.addresses 10.77.0.1/24 bridge.stp no");
        assert!(step.notice.as_deref().is_some_and(|n| !n.contains("cut off")));
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        assert!(propose(&adopted(this_job()), &[("address", "10.77.0.1/24")]).plan().is_empty());
        let guest = guest_board();
        assert!(propose(&guest, &[("networks", "guest 10.78.0.1/24"), ("vlans", "20 end0 guest")]).plan().is_empty());
    }

    #[test]
    fn an_overlapping_or_public_address_plans_nothing() {
        for bad in ["192.168.9.1/24", "172.18.0.1/24", "8.8.8.1/24", "100.64.0.1/24"] {
            let proposal = propose(&adopted(this_job()), &[("address", bad)]);
            assert!(!proposal.is_ready() && proposal.plan().is_empty(), "{bad}");
        }
    }

    /// NW3-03 both ways: while the IPv6 job's file makes dnsmasq listen
    /// at the home network's own IPv6 address, a new network is refused
    /// (its dnsmasq would read that line and stop); changing the networks
    /// that exist is not.
    #[test]
    fn a_new_network_is_refused_while_ipv6_listens_at_the_home_address() {
        let with_ipv6 = |listening: bool| {
            let listen = if listening { "listen-address=fd4a:7f13:c290::1\n" } else { "" };
            Board::recorded().file(dnsmasq::IPV6_DROP_IN, format!("# synthetic\nenable-ra\n{listen}"))
        };
        let mut concept = with_ipv6(true).adopted(this_job());
        let refused = propose(&concept, &[("networks", "guest 10.78.0.1/24")]);
        let says: Vec<&str> = refused.problems().iter().map(|p| p.says.as_str()).collect();
        assert!(says.iter().any(|s| s.contains("listen-address") && s.contains("Turn IPv6 off")), "{says:?}");
        with_ipv6(false).look_again(&mut concept);
        assert!(propose(&concept, &[("networks", "guest 10.78.0.1/24")]).is_ready(), "IPv6 without listen-address lets it be added");
    }

    #[test]
    fn a_guest_network_on_the_board_is_one_new_shared_bridge_and_leaves_br_wick_alone() {
        let proposal = propose(&adopted(this_job()), &[("networks", "guest 10.78.0.1/24")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(
            shown(&proposal),
            [[
                "nmcli connection add type bridge con-name wick-net-guest ifname br-guest ipv4.method shared ipv4.addresses 10.78.0.1/24 ipv6.method disabled bridge.stp no",
                "nmcli connection up wick-net-guest",
            ]]
        );
        let step = &proposal.plan().steps[0];
        assert_eq!(step.undo.iter().map(Command::shown).collect::<Vec<_>>(), ["nmcli connection delete wick-net-guest"]);
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("gatekeeper") && n.contains("nobody else notices")));
        assert_eq!(proposal.impact(), Impact::High);
        let all = shown(&proposal).concat().join("\n");
        assert!(!all.contains("wick-lan") && !all.contains("hostapd"), "br-wick and its leases are not touched: {all}");
    }

    #[test]
    fn a_vlan_on_the_boards_cable_port_joins_a_new_network_after_the_network_is_made() {
        let proposal =
            propose(&adopted(this_job()), &[("networks", "cameras 10.79.0.1/24"), ("vlans", "20 end0 cameras\n30 enx020000000e70 home")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let steps = shown(&proposal);
        assert_eq!(steps.len(), 3);
        assert!(steps[0][0].starts_with("nmcli connection add type bridge con-name wick-net-cameras ifname br-cameras"));
        assert_eq!(
            steps[1],
            ["nmcli connection add type vlan con-name wick-vlan-20 ifname vlan20 vlan.parent end0 vlan.id 20 connection.master br-cameras connection.slave-type bridge"]
        );
        assert!(steps[2][0].ends_with("vlan.parent enx020000000e70 vlan.id 30 connection.master br-wick connection.slave-type bridge"));
        assert_eq!(proposal.plan().steps[1].undo[0].shown(), "nmcli connection delete wick-vlan-20");
        assert!(proposal.plan().steps.iter().all(|s| s.impact() == Impact::High));
    }

    #[test]
    fn another_network_and_its_vlan_are_seen_and_adopted() {
        let concept = guest_board();
        let settings = concept.settings();
        assert!(settings.contains("\"guest 10.78.0.1/24\"") && settings.contains("\"20 end0 guest\""), "{settings}");
        let page = concept.page().labels().join("\n");
        for expected in ["br-guest", "10.78.0.1/24", "vlan20", "VLAN port"] {
            assert!(page.contains(expected), "{expected} in {page}");
        }
    }

    #[test]
    fn moving_another_network_restarts_only_its_bridge() {
        let proposal = propose(&guest_board(), &[("networks", "guest 10.80.0.1/24")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(
            shown(&proposal),
            [["nmcli connection modify wick-net-guest ipv4.addresses 10.80.0.1/24", "nmcli connection up wick-net-guest"]]
        );
        let undo: Vec<String> = proposal.plan().steps[0].undo.iter().map(Command::shown).collect();
        assert_eq!(undo, ["nmcli connection modify wick-net-guest ipv4.addresses 10.78.0.1/24", "nmcli connection up wick-net-guest"]);
    }

    #[test]
    fn removing_a_network_removes_its_vlan_first_and_undo_makes_both_again_as_read() {
        let proposal = propose(&guest_board(), &[("networks", ""), ("vlans", "")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(shown(&proposal), [["nmcli connection delete wick-vlan-20"], ["nmcli connection delete wick-net-guest"]]);
        let undo: Vec<Vec<String>> = proposal.plan().steps.iter().map(|s| s.undo.iter().map(Command::shown).collect()).collect();
        assert_eq!(
            undo,
            [
                vec!["nmcli connection add type vlan con-name wick-vlan-20 ifname vlan20 vlan.parent end0 vlan.id 20 connection.master br-guest connection.slave-type bridge".to_string()],
                vec![
                    "nmcli connection add type bridge con-name wick-net-guest ifname br-guest ipv4.method shared ipv4.addresses 10.78.0.1/24 ipv6.method disabled bridge.stp no".to_string(),
                    "nmcli connection up wick-net-guest".to_string(),
                ]
            ]
        );
    }

    #[test]
    fn a_vlan_moved_to_another_network_is_taken_off_then_made_again() {
        let proposal = propose(&guest_board(), &[("vlans", "20 end0 home")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let steps = shown(&proposal);
        assert_eq!(steps[0], ["nmcli connection delete wick-vlan-20"]);
        assert!(steps[1][0].ends_with("vlan.id 20 connection.master br-wick connection.slave-type bridge"));
    }

    #[test]
    fn a_rebuilt_bridge_gets_the_address_pools_own_dnsmasq_back() {
        let proposal = propose(&guest_board(), &[("spanning_tree", "off")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(
            shown(&proposal)[0],
            [
                "nmcli connection modify wick-lan ipv4.addresses 10.77.0.1/24 bridge.stp no",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service",
                "systemctl restart wick-dnsmasq@br-wick.service",
            ]
        );
    }

    /// Wired out on the recorded board: both cable ports have no cable yet;
    /// joining end0 is one step that adds a bridge-port profile (nothing is
    /// restarted, nobody drops), and undo deletes it.
    #[test]
    fn wired_out_on_the_boards_cable_port_is_one_new_bridge_port_profile() {
        let proposal = propose(&adopted(this_job()), &[("wired_ports", "end0")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(
            shown(&proposal),
            [[
                "nmcli connection add type ethernet con-name wick-wired-end0 ifname end0 connection.master br-wick connection.slave-type bridge connection.autoconnect-priority 10"
            ]]
        );
        let step = &proposal.plan().steps[0];
        assert_eq!(step.undo[0].shown(), "nmcli connection delete wick-wired-end0");
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("Nothing on the home network drops")), "{:?}", step.notice);
        assert!(wick_core::reach::refused_commands(&WAY, proposal.plan()).is_empty());
        let both = propose(&adopted(this_job()), &[("wired_ports", "end0\nenx020000000e70")]);
        assert_eq!(both.plan().steps.len(), 2, "{:?}", both.problems());
    }

    #[test]
    fn wired_out_refuses_the_uplink_a_radio_a_port_twice_and_a_port_under_a_vlan() {
        let says = |concept: &Concept, typed: &[(&str, &str)]| -> String {
            propose(concept, typed).problems().iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ")
        };
        let board = adopted(this_job());
        assert!(says(&board, &[("wired_ports", "wlx020000000a90")]).contains("carries the uplink"));
        assert!(says(&board, &[("wired_ports", "wlp3s0")]).contains("not a cable port"));
        assert!(says(&board, &[("wired_ports", "end0\nend0")]).contains("listed twice"));
        assert!(says(&board, &[("wired_ports", "end0"), ("vlans", "20 end0 home")]).contains("carries a VLAN port"));
        let login = on_a_login().adopted(this_job());
        assert!(says(&login, &[("wired_ports", "end0")]).contains("carries the uplink"), "the port under a PPPoE login");
    }

    // Synthetic: the board after this way joined end0 (no cable yet).
    const WIRED_LIST: &str = "wick-lan:00000000-0000-4000-8000-000000000001:bridge:br-wick:yes:/etc/NetworkManager/system-connections/wick-lan.nmconnection\nwick-wired-end0:00000000-0000-4000-8000-000000000031:802-3-ethernet::no:/etc/NetworkManager/system-connections/wick-wired-end0.nmconnection\n";
    const WIRED: &str =
        "connection.id:wick-wired-end0\nconnection.interface-name:end0\nconnection.master:br-wick\nconnection.slave-type:bridge\n";

    #[test]
    fn a_wired_out_port_is_adopted_shown_and_taken_out_with_an_undo() {
        let concept = Board::recorded()
            .answer(nmcli::list(), WIRED_LIST)
            .answer(nmcli::show(nmcli::WIRED_FIELDS, "wick-wired-end0"), WIRED)
            .adopted(this_job());
        assert!(concept.settings().contains("\"wired_ports\": [\n      \"end0\"\n    ]"), "{}", concept.settings());
        let page = concept.page().labels().join("\n");
        assert!(page.contains(super::super::WIRED_LABEL) && page.contains("wired out (home network)"), "{page}");
        assert!(propose(&concept, &[("wired_ports", "end0")]).plan().is_empty());
        let out = propose(&concept, &[("wired_ports", "")]);
        assert_eq!(shown(&out), [["nmcli connection delete wick-wired-end0"]]);
        assert_eq!(
            out.plan().steps[0].undo[0].shown(),
            "nmcli connection add type ethernet con-name wick-wired-end0 ifname end0 connection.master br-wick connection.slave-type bridge connection.autoconnect-priority 10"
        );
    }

    /// The blocklist's Tailscale file is read by every shared dnsmasq: a
    /// new network is refused while it is there (as with IPv6's).
    #[test]
    fn a_new_network_is_refused_while_the_blocklist_answers_on_tailscale() {
        let concept = Board::recorded().file(dnsmasq::TAILSCALE_DROP_IN, dnsmasq::tailscale_drop_in()).adopted(this_job());
        let says: Vec<String> =
            propose(&concept, &[("networks", "guest 10.78.0.1/24")]).problems().iter().map(|p| p.says.clone()).collect();
        assert!(says.iter().any(|s| s.contains("tailscale0") && s.contains("blocklist page")), "{says:?}");
        assert!(propose(&concept, &[("wired_ports", "end0")]).is_ready(), "wired out is fine beside it");
    }

    #[test]
    fn every_plan_uses_only_what_the_way_declared() {
        for typed in [
            vec![("networks", "guest 10.78.0.1/24"), ("vlans", "20 end0 guest")],
            vec![("networks", ""), ("vlans", "")],
            vec![("address", "10.76.0.1/24")],
            vec![("wired_ports", "enx020000000e70")],
        ] {
            for board in [adopted(this_job()), guest_board()] {
                let proposal = propose(&board, &typed);
                let refused = wick_core::reach::refused_commands(&WAY, proposal.plan());
                assert!(refused.is_empty(), "{typed:?}: {refused:?}");
            }
        }
    }

    #[test]
    fn a_new_address_that_would_strand_a_fixed_address_the_pool_just_kept_is_refused() {
        // The address pool keeps a fixed address on the simulated board (its
        // NetworkManager way writes the shared folder's file); the home
        // network then reads it through the one reader.
        let board = Board::recorded();
        let pool = board.adopted(crate::jobs::address_pool::concept());
        let fixed = pool.propose(&[("fixed".to_string(), "02:00:00:00:00:0e 10.77.0.50 console".to_string())]);
        let way = fixed.way().copied().unwrap_or(WAY);
        for command in fixed.plan().steps.iter().flat_map(|s| &s.commands) {
            assert!(board.run(&way, command).is_ok(), "{}", command.short());
        }
        let home = board.adopted(this_job());
        let proposal = home.propose(&[("address".to_string(), "10.78.0.1/24".to_string())]);
        assert!(
            proposal.problems().iter().any(|p| p.says.contains("fixed addresses outside 10.78.0.0/24: 10.77.0.50")),
            "{:?}",
            proposal.problems()
        );
    }
}
