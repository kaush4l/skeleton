//! The NetworkManager-and-dnsmasq way of running IPv6 at home.
//!
//! The home profile (`wick-lan`, bridge `br-wick`) gets the local prefix's
//! first address (`<prefix>::1/64`) with `ipv6.method manual`, and the
//! dnsmasq that NetworkManager already runs for the home network (shared
//! mode) sends the router advertisements, from one drop-in file of its own:
//! `/etc/NetworkManager/dnsmasq-shared.d/wick-ipv6.conf`. That file says:
//! announce the bridge's prefix so devices make their own addresses (SLAAC,
//! `ra-only`), with the address lifetime and interval from the parameters,
//! and a router lifetime of 0, so no device takes this router for an IPv6
//! road to the internet (RFC 7084 G-4, L-4).
//!
//! With "Also answer DHCPv6", the same line hands out more: `ra-stateless`
//! (the O flag: devices ask for the name server, addresses stay SLAAC) or
//! a range with `slaac` (the M flag: addresses from `::1000` to `::1fff`
//! of the home /64 over DHCPv6, and the A flag kept, so devices without
//! DHCPv6 still make their own). dnsmasq's man page, `--dhcp-range` and
//! `--enable-ra`.
//!
//! With "Public prefix from the uplink" the home profile shares IPv6
//! instead (`ipv6.method shared`, the local prefix's address kept in
//! `ipv6.addresses`): NetworkManager 1.46 asks the device holding the best
//! IPv6 default route for a prefix (DHCPv6 prefix delegation), puts a /64
//! of it on the bridge, and sends the announcements itself (router
//! lifetime 900 s, no DHCPv6 server). The drop-in then keeps only
//! `listen-address`, so dnsmasq never announces as well. To confirm on a
//! board whose uplink has IPv6 (the hotel's has none): that a prefix
//! arrives, that NetworkManager sends nothing with a non-zero router
//! lifetime before it does (RFC 7084 L-4), and which name server its
//! announcements carry (NetworkManager copies the uplink's).
//!
//! What only this way has: its own setting, the home profile's name
//! ([`Own`]), and its facts ([`Facts`]: the profile's fields, the drop-in as
//! it is, the access points in the bridge, fresh random bits).
//!
//! What it reads: the home profile's fields, `ip -j addr`, the IPv4 routes
//! (to find the uplink), the IPv6 routes (an IPv6 road to the internet, if
//! any), `iw dev`, the drop-in, the running firewall rules (is wick's
//! gatekeeper guarding inbound IPv6?), and random bytes only while no local
//! prefix is chosen.
//!
//! What Apply does, to turn IPv6 on, as one step: write a copy of the
//! drop-in where nothing reads it and check it with `dnsmasq --test` (both
//! low impact), write the drop-in, `nmcli connection modify wick-lan
//! ipv6.method manual ipv6.addresses <prefix>::1/64`, bring the profile up
//! and restart the access points (dnsmasq reads its files only when it
//! starts); with a public prefix the method is `shared`. To turn it off:
//! remove the drop-in, set `ipv6.method disabled`,
//! bring it up. Undo puts the files back and the two fields as they were
//! read. Restarting the home network drops every device: high impact.
//!
//! **One folder for every shared network** (round-3 judging NW3-03).
//! NetworkManager gives every shared network's dnsmasq the same folder, so
//! the guest's and each VLAN network's dnsmasq read this drop-in too. The
//! lines that announce and answer DHCPv6 each name the home bridge
//! (`constructor:br-wick`, `ra-param=br-wick`, `tag:br-wick`), so they do
//! nothing elsewhere; `listen-address=<router>::1` cannot: every other
//! dnsmasq would try to listen there too, find it taken, and stop. So the
//! profile list is read (`nmcli connection show`) and IPv6 is refused
//! while another `wick-net-*` network exists; the page warns if both are
//! found running.
//!
//! What it cannot do: say "this prefix is gone" when it changes (RFC 7084
//! L-13), answer DHCPv6 next to a delegated prefix (NetworkManager runs
//! no DHCPv6 server for shared IPv6), or run beside another shared network
//! (above). Whether dnsmasq also names itself as
//! a name server in the announcements (RDNSS) is unverified on the board;
//! names keep working over IPv4.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv6Addr};

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{Dhcpv6, Ipv6, LocalPrefix, Seen, Settings, ADDRESS_LIFETIME, ANNOUNCE_EVERY, SITE_PREFIX};
use crate::address_plan::{self, Prefix};
use crate::net::Cidr;
use crate::networks;
use crate::programs::{dnsmasq, hostapd, ip, iw, nft, nmcli, od};

/// The profile the board's home network uses, when the settings name none.
const DEFAULT_PROFILE: &str = networks::MAIN.profile;

/// The announcement settings NetworkManager's dnsmasq reads at start
/// (named in `programs/dnsmasq.rs`, where the home network job reads it
/// too).
const DROP_IN: &str = dnsmasq::IPV6_DROP_IN;

/// A copy dnsmasq checks before the real file is written. Outside
/// `dnsmasq-shared.d`, because dnsmasq reads every file in that folder.
const CHECK_COPY: &str = "/var/lib/wick-ipv6/announce.conf";

/// The host part of the DHCPv6 address range in the home /64: 4096
/// addresses, away from `::1` (the router). A /64 has room for any home,
/// so this is a fixed choice, not a parameter.
const DHCPV6_RANGE: &str = "::1000,::1fff";

/// The IPv6 methods NetworkManager has, which undo may put back.
const METHODS: &[&str] = &["auto", "dhcp", "manual", "ignore", "disabled", "link-local", "shared"];

pub const WAY: WayAbout = WayAbout {
    job: "ipv6",
    id: "nm-dnsmasq",
    title: "NetworkManager address, dnsmasq announcements",
    trade_off: "Uses the dnsmasq NetworkManager already runs for the home network, with nothing to install, and announces exactly what this page shows (a public prefix from the uplink through NetworkManager's own announcements); it needs the home network in shared mode, and every change restarts the home network.",
    reads: &[
        dnsmasq::READ_POOL_UNIT,
        nmcli::READ_HOME,
        ip::READ_ADDRESSES,
        ip::READ_ROUTES_V4,
        ip::READ_ROUTES_V6,
        iw::READ_DEVICES,
        od::READ_RANDOM,
        Allow::File { path: DROP_IN },
        nft::READ_RULESET,
        networks::READ_NETWORK_LIST,
    ],
    changes: &[
        Change::low(Allow::File { path: CHECK_COPY }, "writes a copy of the announcement settings for dnsmasq to check; nothing uses it"),
        Change::low(
            Allow::Program { program: "dnsmasq", args: &["--test", "--conf-file=/var/lib/wick-ipv6/announce.conf"] },
            "checks the copy's spelling; it changes nothing",
        ),
        Change::high(
            Allow::File { path: DROP_IN },
            "turns IPv6 announcements on the home network on or off, from the next restart of the home network",
        ),
        Change::high(
            Allow::Program {
                program: "nmcli",
                args: &["connection", "modify", "*", "ipv6.method", "*", "ipv6.addresses", "?", "ipv6.dns", "?", "ipv6.ignore-auto-dns", "*"],
            },
            "gives the home bridge its IPv6 address and the name server its announcements name, or takes them away",
        ),
        nmcli::BRING_UP,
        hostapd::RESTART,
        dnsmasq::RESTART_POOL_UNIT,
    ],
    needs: &[
        Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the home network", install: "apt install network-manager" },
        Need { thing: Thing::Program("dnsmasq"), why: "sends the announcements and checks their file", install: "apt install dnsmasq-base" },
    ],
    source: file!(),
};

pub struct NmDnsmasq;

/// This way's own setting: the home profile's name. Empty means `wick-lan`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    pub profile: String,
}

impl Own {
    fn profile(&self) -> &str {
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
    pub fields: BTreeMap<String, String>,
    /// The drop-in as it is now (`None`: there is none).
    pub drop_in: Option<String>,
    pub access_points: Vec<String>,
    /// The address pool's own dnsmasq runs on the home bridge: restarted
    /// after the profile is brought up (it was bound to the old bridge).
    pub pool_runs: bool,
    /// The other shared networks: turning IPv6 off brings them up again
    /// too, so a dnsmasq the old drop-in stopped starts again.
    pub others: Vec<networks::OtherNetwork>,
}

/// The profile's IPv6 fields as read and checked, so undo puts them back
/// exactly and nothing odd lands on a command line.
fn ipv6_now(fields: &BTreeMap<String, String>) -> Option<(String, Vec<Prefix>)> {
    let method = fields.get("ipv6.method")?.trim().to_string();
    if !METHODS.contains(&method.as_str()) {
        return None;
    }
    let text = fields.get("ipv6.addresses").cloned().unwrap_or_default();
    let addresses = text.split(',').map(str::trim).filter(|a| !a.is_empty()).map(|a| Prefix::parse(a).ok()).collect::<Option<Vec<_>>>()?;
    Some((method, addresses))
}

/// The name servers the profile's own announcements name (`ipv6.dns`) and
/// whether it ignores the ones learnt from elsewhere
/// (`ipv6.ignore-auto-dns`), as read and checked: `None` when either is
/// missing or odd, so nothing is planned from an unread value (BD-05).
fn dns_now(fields: &BTreeMap<String, String>) -> Option<(Vec<Ipv6Addr>, bool)> {
    let text = fields.get("ipv6.dns")?;
    let servers = text.split(',').map(str::trim).filter(|a| !a.is_empty()).map(|a| a.parse().ok()).collect::<Option<Vec<_>>>()?;
    let ignore = match fields.get("ipv6.ignore-auto-dns")?.trim() {
        "yes" => true,
        "no" => false,
        _ => return None,
    };
    Some((servers, ignore))
}

/// With a delegated prefix NetworkManager sends the announcements, and the
/// name servers in them (RDNSS, RFC 8106) are the home profile's own
/// `ipv6.dns` plus, unless `ipv6.ignore-auto-dns` is on, the ones it
/// copies from the uplink (NetworkManager 1.46.0,
/// `nm_device_copy_ip6_dns_config` in `src/core/devices/nm-device.c`: "The
/// ipv6.method=shared devices just reuse its DNS configuration"; and
/// `nm_ndisc_set_config` in `src/core/ndisc/nm-ndisc.c`, which announces
/// the device's merged name servers). So home devices would ask the
/// uplink's servers, past dnsmasq and the blocklist. Delegated: the router
/// (its local address, where dnsmasq listens) and nothing copied.
/// Otherwise dnsmasq announces itself, and the profile names none.
fn dns_wanted(delegated: bool, router: &Prefix) -> (Vec<Ipv6Addr>, bool) {
    match (delegated, router.address()) {
        (true, IpAddr::V6(address)) => (vec![address], true),
        _ => (Vec::new(), false),
    }
}

/// The drop-in's text, from checked values only: the bridge is an
/// interface name, the numbers are parameters. With a delegated prefix
/// NetworkManager announces it itself, so the file keeps only the name
/// lookup line.
fn announcement(bridge: &str, s: &Settings) -> String {
    let lifetime = s.tuning.get(&ADDRESS_LIFETIME);
    let every = s.tuning.get(&ANNOUNCE_EVERY);
    let mut text = String::from(
        "# Written by wick-router (next-generation addresses). NetworkManager's dnsmasq reads it when the home network starts.\n",
    );
    if s.delegated {
        text.push_str("# NetworkManager announces the prefix it is delegated itself (ipv6.method shared): dnsmasq announces nothing.\n");
    } else {
        let range = match s.dhcpv6 {
            Dhcpv6::Off => format!("::,constructor:{bridge},ra-only"),
            Dhcpv6::Stateless => format!("::,constructor:{bridge},ra-stateless"),
            Dhcpv6::Addresses => format!("{DHCPV6_RANGE},constructor:{bridge},slaac"),
        };
        text.push_str(&format!(
            "# Announce the home network's local prefix; devices make their own addresses from it (SLAAC, RFC 4862).\n\
             # ra-only: no DHCPv6; ra-stateless: DHCPv6 for the name server (O flag); slaac with a range: DHCPv6 addresses too (M flag).\n\
             enable-ra\n\
             dhcp-range={range},64,{lifetime}\n\
             # Router lifetime 0: \"I am not a road to the internet\" (RFC 7084 G-4, L-4). One announcement every {every} s.\n\
             ra-param={bridge},{every},0\n"
        ));
    }
    // Name lookup over IPv6: NetworkManager starts dnsmasq listening on the
    // bridge's IPv4 address only, so it is told to answer on the router's
    // IPv6 address too, and to announce that address as the name server
    // (RDNSS, RFC 8106), keeping IPv4 and IPv6 name lookups in step. The
    // announcement and DHCPv6 lines name the bridge (`constructor:`,
    // `ra-param=`, `tag:`); `listen-address` and `enable-ra` cannot, so
    // the job refuses IPv6 while another shared network reads this folder
    // (round-3 judging NW3-03).
    if let Some(router) = s.local_prefix.and_then(|p| p.router()) {
        let address = router.address();
        text.push_str(&format!(
            "# Answer name lookups over IPv6 too, at the router's own local address.\n\
             listen-address={address}\n"
        ));
        if !s.delegated {
            text.push_str(&format!(
                "# Name that address as the name server, in announcements (RDNSS, RFC 8106) and DHCPv6, on {bridge} only.\n\
                 dhcp-option=tag:{bridge},option6:dns-server,[{address}]\n"
            ));
        }
    }
    text
}

impl Way<Ipv6> for NmDnsmasq {
    type Own = Own;
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, own: &Own, _seen: &Seen, _facts: &Facts) -> Vec<Look> {
        let mut looks = vec![
            nmcli::show(nmcli::HOME_FIELDS, own.profile()),
            ip::addresses(),
            ip::routes_v4(),
            ip::routes_v6(),
            iw::devices(),
            Look::file(DROP_IN),
            nft::ruleset(),
            networks::other_networks_look(),
        ];
        if settings.local_prefix.is_none() {
            looks.push(od::random());
        }
        looks.extend(dnsmasq::pool_unit_look(own.profile()));
        looks
    }

    fn see(&self, _settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let profile = own.profile();
        let mut seen = Seen { source: format!("NetworkManager profile {profile}, ip, iw and {DROP_IN}"), ..Seen::default() };
        let mut facts = Facts::default();
        match answers.get(&nmcli::show(nmcli::HOME_FIELDS, profile)) {
            Some(Answer::Text(text)) => {
                facts.fields = nmcli::parse_fields(text);
                let get = |key: &str| facts.fields.get(key).cloned().filter(|v| !v.is_empty());
                seen.bridge = get("connection.interface-name").filter(|b| crate::net::is_interface_name(b));
                seen.ipv4_method = get("ipv4.method");
                seen.ipv6_method = get("ipv6.method");
            }
            Some(Answer::Failed(why)) => seen.notes.push(format!("The profile {profile} could not be read: {why}")),
            _ => {}
        }
        match answers.get(&Look::file(DROP_IN)) {
            Some(Answer::Text(text)) => facts.drop_in = Some(text.clone()),
            Some(Answer::Failed(why)) => seen.notes.push(format!("{DROP_IN} could not be read: {why}")),
            _ => {}
        }
        seen.announcing = facts.drop_in.is_some();
        let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
        let radios = answers.text(&iw::devices()).map(iw::parse_devices).unwrap_or_default();
        let v6 = |ifname: &str| -> Vec<Cidr> {
            let found = interfaces.iter().filter(|i| i.ifname == ifname).flat_map(|i| &i.addr_info);
            found.filter(|a| a.family == "inet6").filter_map(|a| Cidr::parse(&format!("{}/{}", a.local, a.prefixlen))).collect()
        };
        let link_local = Cidr::parse("fe80::/10");
        let global = Cidr::parse("2000::/3");
        if let Some(bridge) = &seen.bridge {
            seen.home_addresses = v6(bridge).into_iter().filter(|a| !link_local.is_some_and(|ll| ll.contains(a.address))).collect();
            facts.access_points = iw::access_points_in(bridge, &interfaces, &radios);
        }
        let v4_routes = answers.text(&ip::routes_v4()).and_then(|t| ip::parse_routes(t, false).ok()).unwrap_or_default();
        seen.uplink = v4_routes.iter().find(|r| r.is_internet_road()).and_then(|r| r.dev.clone());
        if let Some(uplink) = &seen.uplink {
            seen.uplink_global = v6(uplink).into_iter().filter(|a| global.is_some_and(|g| g.contains(a.address))).collect();
        }
        let v6_routes = answers.text(&ip::routes_v6()).and_then(|t| ip::parse_routes(t, true).ok()).unwrap_or_default();
        seen.ipv6_road = v6_routes.iter().find(|r| r.is_internet_road()).and_then(|r| r.dev.clone());
        seen.suggested = answers.text(&od::random()).and_then(od::parse_random).and_then(|bytes| LocalPrefix::from_random(&bytes));
        seen.inbound_guarded =
            answers.text(&nft::ruleset()).and_then(|t| nft::parse_ruleset(t).ok()).map(|r| crate::firewall::guards_inbound(&r));
        let named: Vec<(String, String)> = seen.bridge.iter().map(|b| (b.clone(), "the home network".to_string())).collect();
        seen.claims = address_plan::seen_claims(&interfaces, &named);
        facts.pool_runs = seen.bridge.as_deref() == Some(networks::MAIN.bridge) && dnsmasq::pool_runs(answers, own.profile());
        seen.other_networks = match networks::see_other_networks(answers) {
            Ok(others) => {
                facts.others = others.into_iter().filter(|o| Some(&o.bridge) != seen.bridge.as_ref()).collect();
                Some(facts.others.iter().map(|o| o.bridge.clone()).collect())
            }
            Err(why) => {
                seen.notes.push(why);
                None
            }
        };
        (seen, facts)
    }

    fn in_use(&self, seen: &Seen, _facts: &Facts) -> bool {
        seen.bridge.is_some() && seen.ipv4_method.as_deref() == Some("shared")
    }

    fn adopt(&self, seen: &Seen, facts: &Facts) -> (Settings, Own) {
        let configured = ipv6_now(&facts.fields).map(|(_, addresses)| addresses).unwrap_or_default();
        let site = |a: &Prefix| address_plan::network(Cidr { address: a.address(), prefix: SITE_PREFIX }).to_string();
        let from_profile = configured.iter().find_map(|a| LocalPrefix::parse(&site(a)).ok());
        let method = seen.ipv6_method.as_deref();
        let enabled = seen.announcing && matches!(method, Some("manual" | "shared")) && from_profile.is_some();
        let file = facts.drop_in.as_deref().unwrap_or_default();
        let dhcpv6 = if file.contains(",ra-stateless,") {
            Dhcpv6::Stateless
        } else if file.contains(",slaac,") {
            Dhcpv6::Addresses
        } else {
            Dhcpv6::Off
        };
        let settings = Settings {
            enabled,
            local_prefix: from_profile.or(seen.suggested),
            delegated: method == Some("shared"),
            dhcpv6,
            tuning: Default::default(),
        };
        (settings, Own { profile: DEFAULT_PROFILE.to_string() })
    }

    fn check(&self, _old: &Settings, _new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Problem> {
        if !crate::net::is_interface_name(own.profile()) {
            return vec![Problem::general("The profile name in ipv6.json (way_settings) must be a plain name like wick-lan.")];
        }
        let mut problems = Vec::new();
        if seen.bridge.is_none() {
            problems.push(Problem::general(format!(
                "The home profile {} or its bridge could not be read, so nothing can be planned.",
                own.profile()
            )));
        }
        if seen.ipv4_method.as_deref() != Some("shared") {
            problems.push(Problem::general(
                "NetworkManager runs dnsmasq for the home network only in shared mode, and this way's announcements come from that dnsmasq; the home profile is not in shared mode.",
            ));
        }
        if ipv6_now(&facts.fields).is_none() {
            problems.push(Problem::general("The home profile's IPv6 fields could not be read, so a change could not be undone exactly."));
        }
        problems
    }

    fn plan(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Plan {
        let (Some(bridge), Some((method, addresses)), Some(dns)) = (&seen.bridge, ipv6_now(&facts.fields), dns_now(&facts.fields)) else {
            return Plan::empty();
        };
        let profile = own.profile().to_string();
        let modify = |method: &str, addresses: &[Prefix], (servers, ignore): &(Vec<Ipv6Addr>, bool)| {
            let list: Vec<String> = addresses.iter().map(Prefix::to_string).collect();
            let servers: Vec<String> = servers.iter().map(Ipv6Addr::to_string).collect();
            let ignore = if *ignore { "yes" } else { "no" };
            let args = [
                "connection",
                "modify",
                &profile,
                "ipv6.method",
                method,
                "ipv6.addresses",
                &list.join(","),
                "ipv6.dns",
                &servers.join(","),
                "ipv6.ignore-auto-dns",
                ignore,
            ];
            Command::program_with("nmcli", args.map(String::from).to_vec())
        };
        // The home network restarts; turning IPv6 off restarts every other
        // shared network too, whose dnsmasq the old drop-in may have
        // stopped (round-3 judging NW3-03).
        let home = dnsmasq::SharedHome {
            profile: profile.clone(),
            bridge: Some(bridge.clone()),
            access_points: facts.access_points.clone(),
            pool_runs: facts.pool_runs,
            ..dnsmasq::SharedHome::default()
        };
        let others = if new.enabled { &[][..] } else { facts.others.as_slice() };
        let restarts = networks::restart_networks(Some(&home), others);
        let step = if new.enabled {
            let Some(router) = new.local_prefix.and_then(|p| p.router()) else { return Plan::empty() };
            let text = announcement(bridge, new);
            let wanted = if new.delegated { "shared" } else { "manual" };
            let wanted_dns = dns_wanted(new.delegated, &router);
            if method == wanted && addresses == [router] && dns == wanted_dns && facts.drop_in.as_deref() == Some(text.as_str()) {
                return Plan::empty();
            }
            let (says, notice) = if new.delegated {
                (
                    format!("Ask the uplink for a public IPv6 prefix and hand it to the home network (the local prefix {} stays)", router.network()),
                    format!(
                        "The home network restarts: every device drops for a few seconds, Wi-Fi devices too. NetworkManager then asks the uplink for a prefix; devices get public IPv6 addresses, reachable from the internet where the gatekeeper allows, once it hands one out. Its announcements name the router ({}) as the name server, never the uplink's, so lookups still pass the router's own name server and blocklist.{}",
                        router.address(),
                        if seen.has_upstream() { "" } else { " The uplink has no IPv6 now, so none will arrive until it has." }
                    ),
                )
            } else {
                (
                    format!("Give the home network the local IPv6 prefix {} and announce it", router.network()),
                    "The home network restarts: every device drops for a few seconds, Wi-Fi devices too. Devices then make IPv6 addresses from the local prefix; the internet stays on the old addresses.".to_string(),
                )
            };
            Step::new(says)
                .run(Command::write_file(CHECK_COPY, text.clone()))
                .run(Command::program("dnsmasq", &["--test", "--conf-file=/var/lib/wick-ipv6/announce.conf"]))
                .run(Command::write_file(DROP_IN, text))
                .run(modify(wanted, &[router], &wanted_dns))
                .notice(notice)
        } else {
            if facts.drop_in.is_none() {
                return Plan::empty();
            }
            Step::new("Stop announcing IPv6 on the home network and take the bridge's IPv6 address away")
                .run(Command::remove_file(DROP_IN))
                .run(modify("disabled", &[], &(Vec::new(), false)))
                .notice(format!("{}: every device on it drops for a few seconds. Devices keep their local IPv6 addresses until they expire, then use only the old addresses.", networks::restart_sentence(others)))
        };
        let mut step = step;
        for command in &restarts {
            step = step.run(command.clone());
        }
        step = step.undo(modify(&method, &addresses, &dns));
        for command in restarts {
            step = step.undo(command);
        }
        Plan::new(vec![step])
    }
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

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        concept.propose(&typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>())
    }

    /// The board with a public IPv6 address on the home bridge (synthetic:
    /// put there by hand or by another program), and the gatekeeper's
    /// table loaded or not.
    fn with_public_home(guarded: bool) -> impl FnMut(&WayAbout, &Look) -> Answer + Clone {
        move |way, look| {
            if look == &ip::addresses() {
                let text = crate::programs::fixture("ip-addr.json");
                let bridge = text.find(r#""ifname":"br-wick""#).unwrap_or(0);
                let addresses = bridge + text[bridge..].find(r#""addr_info":["#).unwrap_or(0) + r#""addr_info":["#.len();
                let public = r#"{"family":"inet6","local":"2001:db8:77::1","prefixlen":64},"#;
                return Answer::Text(format!("{}{public}{}", &text[..addresses], &text[addresses..]));
            }
            if look == &nft::ruleset() && guarded {
                return Answer::Text(
                    r#"{"nftables": [{"table": {"family": "inet", "name": "wick_gatekeeper"}},
                    {"chain": {"family": "inet", "table": "wick_gatekeeper", "name": "input", "type": "filter", "hook": "input", "prio": 0, "policy": "drop"}},
                    {"chain": {"family": "inet", "table": "wick_gatekeeper", "name": "forward", "type": "filter", "hook": "forward", "prio": 0, "policy": "drop"}}]}"#
                        .into(),
                );
            }
            Simulated::new().look(way, look)
        }
    }

    /// The board with the gatekeeper's table loaded (synthetic), and no
    /// public address at home.
    fn guarded_board() -> impl FnMut(&WayAbout, &Look) -> Answer + Clone {
        let mut guarded = with_public_home(true);
        move |way: &WayAbout, look: &Look| if look == &ip::addresses() { Simulated::new().look(way, look) } else { guarded(way, look) }
    }

    fn on_board(answer: impl FnMut(&WayAbout, &Look) -> Answer + Clone) -> Concept {
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut answer.clone());
        concept.look(&mut answer.clone());
        concept
    }

    #[test]
    fn public_ipv6_on_the_home_network_is_refused_while_the_gatekeepers_table_is_not_running() {
        let unguarded = propose(&on_board(with_public_home(false)), &[("enabled", "on")]);
        let said: String = unguarded.problems().iter().map(|p| p.says.clone()).collect();
        assert!(said.contains("public IPv6 addresses (2001:db8:77::1/64)") && said.contains("Turn the gatekeeper on first"), "{said}");
        let guarded = propose(&on_board(with_public_home(true)), &[("enabled", "on")]);
        assert!(!guarded.problems().iter().any(|p| p.says.contains("public IPv6")), "{:?}", guarded.problems());
        assert!(on_board(with_public_home(true)).page().labels().join("\n").contains("wick's gatekeeper table runs"));
    }

    #[test]
    fn the_board_adopts_ipv6_off_with_a_local_prefix_made_once_from_random_bits() {
        let concept = adopted();
        let settings = concept.settings();
        assert!(settings.contains("\"enabled\": false") && settings.contains("\"local_prefix\": \"fd4a:7f13:c290::/48\""), "{settings}");
        let page = concept.page().labels().join("\n");
        assert!(page.contains("The uplink (wlx020000000a90) offers no IPv6 prefix"), "{page}");
    }

    #[test]
    fn a_chosen_prefix_stops_asking_for_random_bits() {
        let mut concept = adopted();
        let answers = concept.look(&mut |way, look| Simulated::new().look(way, look));
        assert!(answers.iter().all(|(look, _)| !look.shown().starts_with("od ")), "the prefix is kept, so no random bits are read again");
    }

    #[test]
    fn with_a_local_prefix_names_are_answered_and_announced_over_ipv6_too() {
        let proposal = propose(&adopted(), &[("enabled", "on")]);
        let file = proposal.plan().steps[0].commands[0].shown();
        assert!(file.contains("\nlisten-address=fd4a:7f13:c290::1\n"), "{file}");
        assert!(file.contains("\ndhcp-option=tag:br-wick,option6:dns-server,[fd4a:7f13:c290::1]\n"), "{file}");
    }

    /// NW3-03: the line that makes the home network's dnsmasq answer at the
    /// router's IPv6 address is read by every shared network's dnsmasq, and
    /// would stop theirs; so IPv6 is refused while another network is
    /// shared, and turning it off never is.
    #[test]
    fn ipv6_is_refused_while_another_network_shares_the_folder_and_off_is_always_allowed() {
        let concept = on_board(dnsmasq::with_guest_network);
        let says: String = propose(&concept, &[("enabled", "on")]).problems().iter().map(|p| p.says.clone()).collect();
        assert!(says.contains("cannot be on while another network is shared (br-guest)"), "{says}");
        assert!(propose(&concept, &[("enabled", "off")]).is_ready());
        assert!(propose(&adopted(), &[("enabled", "on")]).is_ready(), "the board has no other network");
        let unread = |way: &WayAbout, look: &Look| {
            if look == &nmcli::list() {
                return Answer::Failed("nmcli: not running".into());
            }
            Simulated::new().look(way, look)
        };
        let says: String = propose(&on_board(unread), &[("enabled", "on")]).problems().iter().map(|p| p.says.clone()).collect();
        assert!(says.contains("The profile list could not be read"), "{says}");
    }

    /// Turning IPv6 off beside another network also brings that network up
    /// again, so a dnsmasq the old drop-in stopped starts again.
    #[test]
    fn turning_ipv6_off_beside_another_network_restarts_that_network_too() {
        let on = announcement("br-wick", &Settings { local_prefix: LocalPrefix::parse("fd4a:7f13:c290::/48").ok(), ..Settings::default() });
        let board = move |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == DROP_IN => Answer::Text(on.clone()),
            _ if look == &nmcli::show(nmcli::HOME_FIELDS, "wick-lan") => Answer::Text(
                include_str!("../../../fixtures/board/nmcli-wick-lan-more.txt")
                    .replace("ipv6.method:disabled", "ipv6.method:manual")
                    .replace("ipv6.addresses:", "ipv6.addresses:fd4a:7f13:c290::1/64"),
            ),
            _ => dnsmasq::with_guest_network(way, look),
        };
        let proposal = propose(&on_board(board), &[("enabled", "off")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let shown: Vec<String> =
            proposal.plan().steps[0].commands.iter().map(Command::shown).filter(|c| !c.starts_with("remove")).collect();
        assert_eq!(
            shown[1..],
            ["nmcli connection up wick-lan", "nmcli connection up wick-net-guest", "systemctl restart hostapd@wlp3s0.service"]
        );
    }

    #[test]
    fn the_page_warns_when_ipv6_runs_beside_another_shared_network() {
        let on = announcement("br-wick", &Settings { local_prefix: LocalPrefix::parse("fd4a:7f13:c290::/48").ok(), ..Settings::default() });
        let board = move |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == DROP_IN => Answer::Text(on.clone()),
            _ => dnsmasq::with_guest_network(way, look),
        };
        let page = on_board(board).page().labels().join("\n");
        assert!(page.contains("stops other networks") && page.contains("br-guest cannot answer names"), "{page}");
    }

    #[test]
    fn turning_ipv6_on_checks_the_file_then_writes_it_and_restarts_the_home_network() {
        let proposal = propose(&adopted(), &[("enabled", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let shown: Vec<String> = step.commands.iter().map(Command::short).collect();
        assert_eq!(
            shown,
            [
                "write /var/lib/wick-ipv6/announce.conf (11 lines)",
                "dnsmasq --test --conf-file=/var/lib/wick-ipv6/announce.conf",
                "write /etc/NetworkManager/dnsmasq-shared.d/wick-ipv6.conf (11 lines)",
                "nmcli connection modify wick-lan ipv6.method manual ipv6.addresses fd4a:7f13:c290::1/64 ipv6.dns '' ipv6.ignore-auto-dns no",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service",
            ]
        );
        let file = step.commands[2].shown();
        assert!(file.contains("dhcp-range=::,constructor:br-wick,ra-only,64,2700") && file.contains("ra-param=br-wick,600,0"), "{file}");
        let undo: Vec<String> = step.undo.iter().map(Command::shown).collect();
        assert_eq!(
            undo,
            [
                "nmcli connection modify wick-lan ipv6.method disabled ipv6.addresses '' ipv6.dns '' ipv6.ignore-auto-dns no",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service"
            ]
        );
        assert_eq!(step.impact(), Impact::High);
    }

    #[test]
    fn dhcpv6_answers_the_name_server_or_hands_out_addresses_from_the_same_line() {
        let file = |mode: &str| propose(&adopted(), &[("enabled", "on"), ("dhcpv6", mode)]).plan().steps[0].commands[2].shown();
        assert!(file("stateless").contains("\ndhcp-range=::,constructor:br-wick,ra-stateless,64,2700\n"));
        let addresses = file("addresses");
        assert!(addresses.contains("\ndhcp-range=::1000,::1fff,constructor:br-wick,slaac,64,2700\n"), "{addresses}");
        assert!(addresses.contains("ra-param=br-wick,600,0") && addresses.contains("option6:dns-server"), "{addresses}");
        let page = adopted().page().labels().join("\n");
        assert!(page.contains("L-8") && page.contains("Off: devices make their own addresses"), "{page}");
    }

    #[test]
    fn a_dhcpv6_mode_is_adopted_from_the_file_wick_wrote() {
        let on = announcement("br-wick", &Settings { dhcpv6: Dhcpv6::Stateless, ..Settings::default() });
        let board = move |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == DROP_IN => Answer::Text(on.clone()),
            _ if look == &nmcli::show(nmcli::HOME_FIELDS, "wick-lan") => Answer::Text(
                include_str!("../../../fixtures/board/nmcli-wick-lan-more.txt")
                    .replace("ipv6.method:disabled", "ipv6.method:manual")
                    .replace("ipv6.addresses:", "ipv6.addresses:fd4a:7f13:c290::1/64"),
            ),
            _ => Simulated::new().look(way, look),
        };
        let concept = on_board(board);
        assert!(concept.settings().contains("\"dhcpv6\": \"stateless\""), "{}", concept.settings());
    }

    #[test]
    fn a_public_prefix_from_the_uplink_waits_for_the_gatekeeper() {
        let unguarded = propose(&adopted(), &[("enabled", "on"), ("delegated", "on")]);
        let said: String = unguarded.problems().iter().map(|p| p.says.clone()).collect();
        assert!(
            said.contains("a public prefix from the uplink (prefix delegation)") && said.contains("Turn the gatekeeper on first"),
            "{said}"
        );
    }

    #[test]
    fn a_public_prefix_from_the_uplink_shares_ipv6_and_networkmanager_announces_it() {
        let proposal = propose(&on_board(guarded_board()), &[("enabled", "on"), ("delegated", "on")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let file = step.commands[2].shown();
        assert!(
            !file.contains("enable-ra") && !file.contains("dhcp-range") && file.contains("\nlisten-address=fd4a:7f13:c290::1\n"),
            "{file}"
        );
        assert_eq!(
            step.commands[3].shown(),
            "nmcli connection modify wick-lan ipv6.method shared ipv6.addresses fd4a:7f13:c290::1/64 ipv6.dns fd4a:7f13:c290::1 ipv6.ignore-auto-dns yes",
            "its announcements name the router as the name server, never the uplink's copied ones"
        );
        assert_eq!(
            step.undo[0].shown(),
            "nmcli connection modify wick-lan ipv6.method disabled ipv6.addresses '' ipv6.dns '' ipv6.ignore-auto-dns no"
        );
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("name the router (fd4a:7f13:c290::1) as the name server")));
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("The uplink has no IPv6 now")), "the hotel offers none");
        assert_eq!(proposal.impact(), Impact::High);
        let both = propose(&on_board(guarded_board()), &[("enabled", "on"), ("delegated", "on"), ("dhcpv6", "stateless")]);
        assert!(both.problems().iter().any(|p| p.says.contains("runs no DHCPv6 server there")));
    }

    #[test]
    fn a_shared_home_profile_is_adopted_as_a_delegated_prefix() {
        let on = announcement(
            "br-wick",
            &Settings { delegated: true, local_prefix: LocalPrefix::parse("fd4a:7f13:c290::/48").ok(), ..Settings::default() },
        );
        let board = move |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == DROP_IN => Answer::Text(on.clone()),
            _ if look == &nmcli::show(nmcli::HOME_FIELDS, "wick-lan") => Answer::Text(
                include_str!("../../../fixtures/board/nmcli-wick-lan-more.txt")
                    .replace("ipv6.method:disabled", "ipv6.method:shared")
                    .replace("ipv6.addresses:", "ipv6.addresses:fd4a:7f13:c290::1/64")
                    .replace("ipv6.dns:", "ipv6.dns:fd4a:7f13:c290::1")
                    .replace("ipv6.ignore-auto-dns:no", "ipv6.ignore-auto-dns:yes"),
            ),
            _ => guarded_board()(way, look),
        };
        let concept = on_board(board);
        let settings = concept.settings();
        assert!(settings.contains("\"enabled\": true") && settings.contains("\"delegated\": true"), "{settings}");
        assert!(propose(&concept, &[("enabled", "on")]).plan().is_empty(), "the file and the profile already say it");
        assert!(concept.page().labels().join("\n").contains("NetworkManager asks the uplink for a prefix (ipv6.method shared"));
    }

    #[test]
    fn checking_the_copy_is_low_impact_on_its_own() {
        let copy = Command::write_file(CHECK_COPY, "x");
        let test = Command::program("dnsmasq", &["--test", "--conf-file=/var/lib/wick-ipv6/announce.conf"]);
        assert_eq!((wick_core::reach::impact_of(&WAY, &copy), wick_core::reach::impact_of(&WAY, &test)), (Impact::Low, Impact::Low));
    }

    #[test]
    fn off_and_never_on_means_nothing_to_run() {
        assert!(propose(&adopted(), &[("enabled", "off")]).plan().is_empty());
    }

    #[test]
    fn turning_it_off_removes_only_our_file() {
        let on = announcement("br-wick", &Settings::default());
        let board = move |way: &WayAbout, look: &Look| match look {
            Look::File { path } if path == DROP_IN => Answer::Text(on.clone()),
            _ if look == &nmcli::show(nmcli::HOME_FIELDS, "wick-lan") => Answer::Text(
                include_str!("../../../fixtures/board/nmcli-wick-lan-more.txt")
                    .replace("ipv6.method:disabled", "ipv6.method:manual")
                    .replace("ipv6.addresses:", "ipv6.addresses:fd4a:7f13:c290::1/64"),
            ),
            _ => Simulated::new().look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { board.clone() });
        concept.look(&mut { board });
        assert!(concept.settings().contains("\"enabled\": true"));
        let proposal = propose(&concept, &[("enabled", "off")]);
        let shown: Vec<String> = proposal.plan().steps[0].commands.iter().map(Command::short).collect();
        assert_eq!(
            shown[..2],
            [
                "remove /etc/NetworkManager/dnsmasq-shared.d/wick-ipv6.conf",
                "nmcli connection modify wick-lan ipv6.method disabled ipv6.addresses '' ipv6.dns '' ipv6.ignore-auto-dns no"
            ]
        );
        assert!(proposal.plan().steps[0].undo[0]
            .shown()
            .ends_with("ipv6.method manual ipv6.addresses fd4a:7f13:c290::1/64 ipv6.dns '' ipv6.ignore-auto-dns no"));
    }
}
