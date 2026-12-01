//! The route-cost way of balancing uplinks: each uplink's NetworkManager
//! profile gets a route cost (metric), and sharing adds one weighted
//! multipath road.
//!
//! In plain words: every uplink brings its own road to the internet. The
//! kernel takes the cheapest road that exists, so giving the preferred
//! uplink the lowest cost makes it the one used, and the others spares.
//! When an uplink's link goes down, its road disappears and the next
//! cheapest takes over by itself. Sharing adds one more road, cheaper than
//! all, that leads over every uplink at once, each new conversation going
//! one way by weight.
//!
//! What it reads: NetworkManager's device list (which interfaces could be
//! uplinks, and their profiles), each profile's route cost
//! (`nmcli -t -f connection.id,connection.interface-name,ipv4.route-metric,
//! ipv6.route-metric connection show <profile>`), the IPv4 routes (each uplink's road to the
//! internet, and the shared road), the multipath hash setting
//! (`/proc/sys/net/ipv4/fib_multipath_hash_policy`), whether a road whose
//! link is down is skipped (`/proc/sys/net/ipv4/conf/all/ignore_routes_with_linkdown`)
//! and, when the owner
//! turns it on, the internet check through each uplink.
//!
//! What Apply does: one step per uplink whose cost changes, `nmcli connection
//! modify <profile> ipv4.route-metric <cost> ipv6.route-metric <cost>` (the
//! same cost for both families, so IPv6 fails over in the same order as
//! IPv4; parity.md 3.3 row 78) and, when it is connected,
//! `nmcli device reapply <interface>` (the new cost without bringing it
//! down); undo sets the cost back as it was read (`""` for NetworkManager's
//! default) and reapplies. Sharing is one step: `sysctl -w
//! net.ipv4.fib_multipath_hash_policy=1` (conversations told apart by ports
//! too), `sysctl -w net.ipv4.conf.all.ignore_routes_with_linkdown=1` (new
//! conversations skip an uplink whose link is down: the shared road is
//! wick's, NetworkManager does not take it away, and the kernel only flags
//! that next hop `linkdown`; NET-20) and `ip route replace default proto
//! static metric <cost> nexthop via <gw> dev <if> weight <w> ...`; undo
//! deletes that road (or puts back the one that was there) and both settings
//! as they were. Never per packet.
//! With two or more uplinks listed, one more step gives each its own road
//! back ([`super::roads_back`]): `ip route replace default via <gw> dev <if>
//! table <n> proto static` and `ip rule add priority <n> from <address>
//! lookup <n>`, undone exactly; this reads `ip -j addr` (each uplink's
//! address) and `ip -j rule` too.

use std::collections::BTreeMap;

use serde::Deserialize;
use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Verdict, Way, WayAbout};

use super::{cost, Hop, LoadBalancing, Seen, Settings, SharedRoad, UplinkNow, CHECK_SECONDS, SHARED_COST};
use crate::programs::curl;
use crate::programs::nft::{self, TableState};
use crate::programs::{ip, nmcli, wickd};

/// The kernel's choice of what tells conversations apart for multipath:
/// 0 addresses only, 1 addresses and ports.
const HASH_POLICY: &str = "/proc/sys/net/ipv4/fib_multipath_hash_policy";

/// Whether the kernel skips a road whose link is down (no carrier) when it
/// chooses one: 0 no (the kernel's default), 1 yes. `all` is enough: the
/// kernel takes it or the interface's own (`IN_DEV_ORCONF`).
const LINKDOWN: &str = "/proc/sys/net/ipv4/conf/all/ignore_routes_with_linkdown";

pub const WAY: WayAbout = WayAbout {
    job: "load-balancing",
    id: "route-metric",
    title: "Route costs through NetworkManager",
    trade_off: "Simple and built from what is there: failover happens in the kernel the moment a link goes down, and a shared road skips that uplink at once (sharing turns on the kernel's ignore_routes_with_linkdown), with nothing to install; an uplink whose link stays up while its internet is dead is taken out by the next plan its health checks lead to, not by the kernel, and a shared road must be planned again when an uplink's next router changes.",
    reads: &[
        nmcli::READ_DEVICE_LIST,
        nmcli::READ_METRIC,
        ip::READ_ROUTES_V4,
        Allow::File { path: HASH_POLICY },
        Allow::File { path: LINKDOWN },
        curl::READ_PROBE,
        Allow::File { path: wickd::HEALTH_RESULTS },
        ip::READ_ADDRESSES,
        ip::READ_RULES_V4,
        nft::READ_RULESET,
        nft::READ_BOOT_FILE,
        Allow::File { path: super::roads_back::TABLE.file },
    ],
    changes: &[
        Change::high(
            Allow::Program { program: "nmcli", args: &["connection", "modify", "*", "ipv4.route-metric", "?", "ipv6.route-metric", "?"] },
            "changes an uplink's cost: which uplink carries the traffic",
        ),
        Change::high(
            Allow::Program { program: "nmcli", args: &["device", "reapply", "*"] },
            "applies the new cost to a connected uplink without bringing it down; its routes are made again",
        ),
        Change::high(
            Allow::Program { program: "ip", args: &["route", "replace", "default", "proto", "static", "metric", "*", "nexthop", "…"] },
            "puts in the shared road over several uplinks: new conversations are spread over them",
        ),
        Change::high(
            Allow::Program { program: "ip", args: &["route", "del", "default", "proto", "static", "metric", "*"] },
            "removes the shared road: the cheapest uplink carries everything again",
        ),
        Change::high(
            Allow::Program { program: "sysctl", args: &["-w", "net.ipv4.fib_multipath_hash_policy=*"] },
            "chooses whether ports count when spreading conversations; open ones may move once",
        ),
        Change::high(
            Allow::Program { program: "sysctl", args: &["-w", "net.ipv4.conf.all.ignore_routes_with_linkdown=*"] },
            "chooses whether new conversations skip an uplink whose link is down (its cable out, its Wi-Fi gone)",
        ),
        Change::high(
            Allow::Program { program: "ip", args: &["route", "replace", "default", "via", "?", "dev", "*", "table", "*", "proto", "static"] },
            "puts an uplink's own road in its own table, for replies from its address",
        ),
        Change::high(
            Allow::Program { program: "ip", args: &["route", "del", "default", "table", "*"] },
            "removes an uplink's own road from its table",
        ),
        Change::high(
            Allow::Program { program: "ip", args: &["rule", "add", "priority", "*", "from", "?", "lookup", "*"] },
            "sends what leaves from an uplink's address through that uplink's table",
        ),
        Change::high(
            Allow::Program { program: "ip", args: &["rule", "del", "priority", "*"] },
            "removes an uplink's road-back rule: its replies take the cheapest road again",
        ),
        Change::high(
            Allow::Program { program: "ip", args: &["rule", "add", "priority", "*", "fwmark", "?", "lookup", "*"] },
            "sends replies to what arrived through an uplink (a forwarded door's) back through that uplink's table",
        ),
        Change::low(
            Allow::File { path: super::roads_back::TABLE.check_file },
            "writes the arrival marks to a scratch copy that nothing loads",
        ),
        Change::low(
            Allow::Program { program: "nft", args: &["-c", "-f", super::roads_back::TABLE.check_file] },
            "checks the scratch copy without loading it; changes nothing",
        ),
        Change::high(Allow::File { path: super::roads_back::TABLE.file }, "writes the arrival marks, which load again with the roads"),
        Change::high(
            Allow::Program { program: "nft", args: &["-f", super::roads_back::TABLE.file] },
            "marks each conversation with the uplink it arrived by, so its replies leave there",
        ),
        Change::high(
            Allow::Program { program: "nft", args: &["destroy", "table", "inet", super::roads_back::TABLE.name] },
            "stops marking conversations by uplink: replies take the cheapest road again",
        ),
    ],
    needs: &[
        Need { thing: Thing::Program("nmcli"), why: "sets each uplink's cost in its profile", install: "apt install network-manager" },
        Need { thing: Thing::Program("ip"), why: "reads the roads and puts in the shared one", install: "apt install iproute2" },
    ],
    source: file!(),
};

pub struct RouteMetric;

/// What only this way needs from the machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// Each candidate uplink's profile, by interface.
    pub profiles: BTreeMap<String, String>,
    /// Each profile's cost as read (`-1`: NetworkManager's default).
    pub costs: BTreeMap<String, i64>,
    /// Each profile's IPv6 route cost as read (`-1`: NetworkManager's
    /// default), set to the same cost as IPv4's.
    pub costs_v6: BTreeMap<String, i64>,
    /// Interfaces NetworkManager has connected now.
    pub connected: Vec<String>,
    /// The shared road this page made, if it is there.
    pub shared: Option<SharedRoad>,
    /// Each candidate uplink's own IPv4 address, by interface.
    pub addresses: BTreeMap<String, String>,
    /// The roads back on the machine now (`None`: the rules could not be read).
    pub roads_back: Option<Vec<super::roads_back::RoadBack>>,
    /// The arrival marks' table, its file and whether it runs.
    pub arrivals: TableState,
}

/// Interfaces that could be uplinks: cable ports and Wi-Fi radios
/// NetworkManager manages (an access point it does not manage is not one).
fn candidates(devices: &[nmcli::Device]) -> Vec<&nmcli::Device> {
    devices.iter().filter(|d| (d.kind == "ethernet" || d.kind == "wifi") && d.state != "unmanaged").collect()
}

impl Way<LoadBalancing> for RouteMetric {
    type Own = ();
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, _own: &(), seen: &Seen, facts: &Facts) -> Vec<Look> {
        let mut looks = vec![
            nmcli::device_list(),
            ip::routes_v4(),
            Look::file(HASH_POLICY),
            Look::file(LINKDOWN),
            Look::file(wickd::HEALTH_RESULTS),
            ip::addresses(),
            ip::rules_v4(),
        ];
        looks.extend(nft::table_looks(&super::roads_back::TABLE));
        looks.extend(facts.profiles.values().map(|profile| nmcli::show(nmcli::METRIC_FIELDS, profile)));
        if settings.check_uplinks {
            let checked = seen.uplinks.iter().filter(|u| u.gateway.is_some());
            looks.extend(checked.map(|u| curl::probe(&u.interface, &settings.check_address, settings.tuning.get(&CHECK_SECONDS))));
        }
        looks
    }

    fn see(&self, settings: &Settings, _own: &(), answers: &Answers) -> (Seen, Facts) {
        let mut seen = Seen { source: "NetworkManager (nmcli), ip and the multipath hash setting".into(), ..Seen::default() };
        let mut facts = Facts::default();
        seen.devices_read = answers.text(&nmcli::device_list()).is_some();
        if !seen.devices_read {
            seen.notes.push("NetworkManager's device list could not be read (nmcli), so which uplinks exist is not known.".into());
        }
        let devices = answers.text(&nmcli::device_list()).map(nmcli::parse_device_list).unwrap_or_default();
        // A missing results file is a fact (no check runs); a file that
        // cannot be read is not known (round-2 board, BD-05).
        seen.health_read = true;
        let health = match answers.get(&Look::file(wickd::HEALTH_RESULTS)) {
            Some(Answer::Text(text)) => match read_verdicts(text) {
                Ok(checks) => checks,
                Err(why) => {
                    seen.health_read = false;
                    seen.notes.push(why);
                    Vec::new()
                }
            },
            Some(Answer::Failed(why)) => {
                seen.health_read = false;
                seen.notes.push(format!(
                    "The health checks' results could not be read, so whether an uplink's internet is dead is not known: {why}"
                ));
                Vec::new()
            }
            _ => Vec::new(),
        };
        let routes = match answers.text(&ip::routes_v4()).map(|t| ip::parse_routes(t, false)) {
            Some(Ok(routes)) => {
                seen.routes_read = true;
                routes
            }
            _ => {
                seen.notes
                    .push("The routes could not be read (ip -j -4 route), so each uplink's road to the internet is not known.".into());
                Vec::new()
            }
        };
        let defaults: Vec<&ip::Route> = routes.iter().filter(|r| r.is_internet_road()).collect();
        for device in candidates(&devices) {
            let road = defaults.iter().find(|r| r.dev.as_deref() == Some(device.interface.as_str()) && r.nexthops.is_empty());
            if let Some(profile) = device.profile.clone().filter(|p| crate::programs::nmcli::is_safe_profile_name(p)) {
                facts.profiles.insert(device.interface.clone(), profile);
            }
            if device.state == "connected" {
                facts.connected.push(device.interface.clone());
            }
            let probe = curl::probe(&device.interface, &settings.check_address, settings.tuning.get(&CHECK_SECONDS));
            seen.uplinks.push(UplinkNow {
                interface: device.interface.clone(),
                kind: if device.kind == "wifi" { "Wi-Fi".into() } else { "cable".into() },
                state: device.state.clone(),
                profile: device.profile.clone(),
                gateway: road.and_then(|r| r.gateway.clone()),
                metric: road.and_then(|r| r.metric),
                configured: None,
                internet: if settings.check_uplinks && answers.has(&probe) {
                    curl::verdict(answers.get(&probe))
                } else {
                    Default::default()
                },
                upstream: upstream_of(&health, &device.interface),
            });
        }
        for (interface, profile) in &facts.profiles {
            match answers.get(&nmcli::show(nmcli::METRIC_FIELDS, profile)) {
                Some(Answer::Text(text)) => {
                    let fields = nmcli::parse_fields(text);
                    let cost = fields.get("ipv4.route-metric").and_then(|m| m.trim().parse::<i64>().ok());
                    if let Some(cost_v6) = fields.get("ipv6.route-metric").and_then(|m| m.trim().parse::<i64>().ok()) {
                        facts.costs_v6.insert(profile.clone(), cost_v6);
                    }
                    if let Some(cost) = cost {
                        facts.costs.insert(profile.clone(), cost);
                        if let Some(uplink) = seen.uplinks.iter_mut().find(|u| &u.interface == interface) {
                            uplink.configured = Some(cost);
                        }
                    }
                }
                Some(Answer::Failed(why)) => seen.notes.push(format!("The cost of {profile} could not be read: {why}")),
                _ => {}
            }
        }
        (facts.shared, seen.links_down) = read_shared_road(&defaults);
        seen.shared = facts.shared.clone();
        read_kernel_settings(&mut seen, answers);
        let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
        for uplink in &seen.uplinks {
            let first = interfaces.iter().filter(|i| i.ifname == uplink.interface).flat_map(|i| &i.addr_info).find(|a| a.family == "inet");
            if let Some(address) = first {
                facts.addresses.insert(uplink.interface.clone(), address.local.clone());
            }
        }
        let numbers = numbers(settings);
        facts.roads_back = answers
            .text(&ip::rules_v4())
            .and_then(|t| ip::parse_rules(t, false).ok())
            .map(|rules| super::roads_back::found(&rules, &routes, numbers));
        seen.roads_back = facts.roads_back.iter().flatten().map(super::roads_back::RoadBack::says).collect();
        facts.arrivals = nft::see_table(&super::roads_back::TABLE, answers);
        if seen.routes_read && !seen.uplinks.iter().any(|u| u.gateway.is_some()) {
            seen.notes.push("No uplink has a road to the internet now.".into());
        }
        (seen, facts)
    }

    fn in_use(&self, seen: &Seen, _facts: &Facts) -> bool {
        !seen.uplinks.is_empty()
    }

    fn adopt(&self, _seen: &Seen, facts: &Facts) -> (Settings, ()) {
        // An empty list leaves every cost as NetworkManager chose it, so the
        // first start changes nothing. A shared road already there (only
        // this way makes one) is kept, with its uplinks and weights.
        let Some(road) = &facts.shared else { return (Settings::default(), ()) };
        let member = |hop: &Hop| {
            Some(super::Member { interface: crate::net::IfName::parse(&hop.interface).ok()?, weight: u16::try_from(hop.weight).ok()? })
        };
        (Settings { uplinks: road.hops.iter().filter_map(member).collect(), share: true, ..Settings::default() }, ())
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, facts: &Facts) -> Vec<Problem> {
        let mut problems = Vec::new();
        // Sharing may change the multipath hash setting; without its value
        // now, an undo could not put it back exactly (round-2 judging,
        // CD-08), so sharing waits until it can be read, as costs do.
        if new.uplinks.len() >= 2 && facts.roads_back.is_none() {
            problems.push(Problem::about(
                "uplinks",
                "The road rules could not be read (ip -j rule), so each uplink's road back could not be put in, or undone, exactly.",
            ));
        }
        if new.share && seen.hash_policy.is_none() {
            problems.push(Problem::about(
                "share",
                format!("The multipath hash setting ({HASH_POLICY}) could not be read, so a change to the shared road could not be undone exactly."),
            ));
        }
        if new.share && seen.ignore_linkdown.is_none() {
            problems.push(Problem::about(
                "share",
                format!("The setting that skips an uplink whose link is down ({LINKDOWN}) could not be read, so turning it on for the shared road could not be undone exactly."),
            ));
        }
        for member in &new.uplinks {
            match facts.profiles.get(member.interface.as_str()) {
                None => problems.push(Problem::about(
                    "uplinks",
                    format!("{} has no NetworkManager profile yet (a cable port gets one when a cable is first plugged in), so its cost cannot be set.", member.interface),
                )),
                Some(profile) if !facts.costs.contains_key(profile) || !facts.costs_v6.contains_key(profile) => {
                    problems.push(Problem::about("uplinks", format!("The cost of {profile} could not be read, so a change could not be undone exactly.")));
                }
                Some(_) => {}
            }
        }
        problems
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, facts: &Facts) -> Plan {
        let mut steps = Vec::new();
        for (place, member) in super::working_order(new, seen).into_iter().enumerate() {
            let interface = member.interface.as_str();
            let (Some(profile), wanted) = (facts.profiles.get(interface), cost(new, place)) else { continue };
            let (Some(&now), Some(&now_v6)) = (facts.costs.get(profile), facts.costs_v6.get(profile)) else { continue };
            if now == wanted && now_v6 == wanted {
                continue;
            }
            let modify = |v4: String, v6: String| {
                let args = ["connection", "modify", profile, "ipv4.route-metric", &v4, "ipv6.route-metric", &v6];
                Command::program_with("nmcli", args.map(String::from).to_vec())
            };
            let as_read = |cost: i64| if cost < 0 { String::new() } else { cost.to_string() };
            let reapply = Command::program_with("nmcli", vec!["device".into(), "reapply".into(), interface.to_string()]);
            let mut step = Step::new(format!("Make {interface} uplink number {} (cost {wanted}, IPv4 and IPv6)", place + 1))
                .run(modify(wanted.to_string(), wanted.to_string()));
            let connected = facts.connected.iter().any(|c| c == interface);
            if connected {
                step = step.run(reapply.clone());
            }
            step = step.undo(modify(as_read(now), as_read(now_v6)));
            if connected {
                step = step.undo(reapply);
            }
            let dead = seen.uplinks.iter().any(|u| u.interface == interface && u.upstream_dead());
            let why = if dead { " Its health checks say its internet is dead, so it goes after the uplinks that work." } else { "" };
            steps.push(step.notice(format!(
                "{interface}'s routes are made again with the new cost; connections through it may pause for a moment.{why}"
            )));
        }
        steps.extend(roads_back(new, seen, facts));
        steps.extend(arrival_marks(new, seen, facts));
        steps.extend(sharing(new, seen, facts));
        Plan::new(steps)
    }
}

/// Which tables and rule numbers this job's roads back use.
fn numbers(s: &Settings) -> super::roads_back::Numbers {
    let number = |p: &wick_core::Parameter| u32::try_from(s.tuning.get(p)).unwrap_or(0);
    super::roads_back::Numbers { first_table: number(&super::FIRST_TABLE), first_rule: number(&super::FIRST_SOURCE_RULE) }
}

/// The step that gives each listed uplink its own road back, when the
/// rules could be read and something differs.
fn roads_back(new: &Settings, seen: &Seen, facts: &Facts) -> Option<Step> {
    let found = facts.roads_back.as_ref()?;
    super::roads_back::step(&roads_back_wanted(new, seen, facts), found)
}

/// The roads back these settings want (none with fewer than two uplinks).
fn roads_back_wanted(new: &Settings, seen: &Seen, facts: &Facts) -> Vec<super::roads_back::RoadBack> {
    let listed: Vec<super::roads_back::Listed> = new
        .uplinks
        .iter()
        .map(|m| {
            let interface = m.interface.as_str();
            super::roads_back::Listed {
                interface,
                gateway: seen.uplinks.iter().find(|u| u.interface == interface).and_then(|u| u.gateway.as_deref()),
                address: facts.addresses.get(interface).map(String::as_str),
            }
        })
        .collect();
    super::roads_back::wanted(&listed, numbers(new))
}

/// The steps that load the arrival marks while two or more uplinks have
/// roads back, and take them away when none has (NW3-10). Nothing when
/// the running rules could not be read: the change could not be undone.
fn arrival_marks(new: &Settings, seen: &Seen, facts: &Facts) -> Vec<Step> {
    let table = &super::roads_back::TABLE;
    let state = &facts.arrivals;
    if state.ruleset.is_none() {
        return Vec::new();
    }
    let wanted = roads_back_wanted(new, seen, facts);
    if wanted.is_empty() {
        if !state.running() {
            return Vec::new();
        }
        return nft::plan_unload(table, state, "Stop marking conversations by the uplink they arrived by", "Nobody notices now.").steps;
    }
    let text = nft::table_text(table, "Load balancing", &super::roads_back::table_body(&wanted));
    nft::plan_load(
        table,
        state,
        &text,
        "Mark each conversation with the uplink it arrived by (one step)",
        "Nobody notices now; replies to a door forwarded on a spare uplink leave through that uplink from now on.",
    )
    .steps
}

/// The part of the health checks' results file this way reads: each
/// check's name, the uplink it is bound to, and its verdict as core's typed
/// [`Verdict`]. The jobs meet on the machine (architecture A23): the file is
/// what the health tick left there, not the health checks' settings.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct BoundCheck {
    pub name: String,
    pub via: Option<String>,
    pub verdict: Verdict,
}

#[derive(Deserialize)]
struct ResultsFile {
    format: String,
    version: u32,
    checks: Vec<BoundCheck>,
}

/// Read the results file. A verdict that is not `up`, `down` or `unknown`
/// makes the whole file unreadable, so a typo can never count as "up".
pub fn read_verdicts(text: &str) -> Result<Vec<BoundCheck>, String> {
    let file: ResultsFile = serde_json::from_str(text)
        .map_err(|e| format!("The health checks' results file {} cannot be read: {e}.", wickd::HEALTH_RESULTS))?;
    if file.format != "wick-health" || file.version != 1 {
        return Err(format!("{} is not a version 1 \"wick-health\" file.", wickd::HEALTH_RESULTS));
    }
    Ok(file.checks)
}

/// The health checks bound to this uplink (`via <interface>`), from the
/// results file; `None` when no check is bound to it.
fn upstream_of(checks: &[BoundCheck], interface: &str) -> Option<super::Upstream> {
    let bound: Vec<&BoundCheck> = checks.iter().filter(|c| c.via.as_deref() == Some(interface)).collect();
    (!bound.is_empty()).then(|| super::Upstream {
        checks: bound.iter().map(|c| c.name.clone()).collect(),
        verdicts: bound.iter().map(|c| c.verdict).collect(),
    })
}

/// The shared road this page made, if it is among the default roads (the
/// owner's `proto static` multipath one), and the connections of its next
/// routers the kernel flags `linkdown` (K-88).
fn read_shared_road(defaults: &[&ip::Route]) -> (Option<SharedRoad>, Vec<String>) {
    let Some(road) = defaults.iter().find(|r| r.protocol.as_deref() == Some("static") && !r.nexthops.is_empty()) else {
        return (None, Vec::new());
    };
    let hop = |h: &ip::Nexthop| Some(Hop { interface: h.dev.clone()?, gateway: h.gateway.clone()?, weight: h.weight.unwrap_or(1) });
    let hops = road.nexthops.iter().map(hop).collect::<Option<Vec<_>>>();
    let down = road.nexthops.iter().filter(|h| h.link_down()).filter_map(|h| h.dev.clone()).collect();
    (hops.map(|hops| SharedRoad { cost: road.metric.unwrap_or(0), hops }), down)
}

/// The two kernel settings sharing changes, as read: the multipath hash and
/// whether a road whose link is down is skipped. Not known when unreadable.
fn read_kernel_settings(seen: &mut Seen, answers: &Answers) {
    let number = |path: &str| answers.text(&Look::file(path)).and_then(|t| t.trim().parse().ok());
    seen.hash_policy = number(HASH_POLICY);
    seen.ignore_linkdown = number(LINKDOWN);
}

/// The step that puts in, changes or removes the shared road.
fn sharing(new: &Settings, seen: &Seen, facts: &Facts) -> Option<Step> {
    let hops: Vec<Hop> = if new.share {
        let road = |m: &super::Member| seen.uplinks.iter().find(|u| u.interface == m.interface.as_str()).and_then(|u| u.gateway.clone());
        let dead = |m: &super::Member| seen.uplinks.iter().any(|u| u.interface == m.interface.as_str() && u.upstream_dead());
        let all: Vec<Hop> = new
            .uplinks
            .iter()
            .filter_map(|m| Some(Hop { interface: m.interface.to_string(), gateway: road(m)?, weight: u32::from(m.weight) }))
            .collect();
        // An uplink whose health checks say its internet is dead is left
        // out of the shared road, unless every one is.
        let alive: Vec<Hop> =
            all.iter().filter(|h| !new.uplinks.iter().any(|m| m.interface.as_str() == h.interface && dead(m))).cloned().collect();
        if alive.is_empty() {
            all
        } else {
            alive
        }
    } else {
        Vec::new()
    };
    let wanted = (!hops.is_empty()).then(|| SharedRoad { cost: u32::try_from(new.tuning.get(&SHARED_COST)).unwrap_or(0), hops });
    if wanted == facts.shared {
        return None;
    }
    let replace = |road: &SharedRoad| {
        let mut args: Vec<String> = ["route", "replace", "default", "proto", "static", "metric"].map(String::from).to_vec();
        args.push(road.cost.to_string());
        for hop in &road.hops {
            args.extend([
                "nexthop".into(),
                "via".into(),
                hop.gateway.clone(),
                "dev".into(),
                hop.interface.clone(),
                "weight".into(),
                hop.weight.to_string(),
            ]);
        }
        Command::program_with("ip", args)
    };
    let delete = |cost: u32| {
        Command::program_with("ip", ["route", "del", "default", "proto", "static", "metric", &cost.to_string()].map(String::from).to_vec())
    };
    let hash = |value: u8| Command::program_with("sysctl", vec!["-w".into(), format!("net.ipv4.fib_multipath_hash_policy={value}")]);
    let linkdown =
        |value: u8| Command::program_with("sysctl", vec!["-w".into(), format!("net.ipv4.conf.all.ignore_routes_with_linkdown={value}")]);
    match (&wanted, &facts.shared) {
        (Some(road), before) => {
            let names: Vec<&str> = road.hops.iter().map(|h| h.interface.as_str()).collect();
            let mut step = Step::new(format!("Share new conversations over {}", names.join(" and ")));
            let hash_was = seen.hash_policy;
            if hash_was != Some(1) {
                step = step.run(hash(1));
            }
            // The kernel weighs a multipath road's next hops when the road
            // is made and when a link goes down or up, not when this setting
            // is written (fib_rebalance), so it is turned on first (NET-20).
            let linkdown_was = seen.ignore_linkdown;
            if linkdown_was != Some(1) {
                step = step.run(linkdown(1));
            }
            step = step.run(replace(road));
            step = match before {
                Some(old) if old.cost == road.cost => step.undo(replace(old)),
                Some(old) => step.undo(delete(road.cost)).undo(replace(old)),
                None => step.undo(delete(road.cost)),
            };
            if let (Some(old), true) = (linkdown_was, linkdown_was != Some(1)) {
                step = step.undo(linkdown(old));
            }
            if let (Some(old), true) = (hash_was, hash_was != Some(1)) {
                step = step.undo(hash(old));
            }
            Some(step.notice("New conversations are spread over the uplinks by weight, each one staying on its road; conversations already open keep theirs, or start again once."))
        }
        (None, Some(old)) => Some(
            Step::new("Stop sharing: the cheapest uplink carries everything again")
                .run(delete(old.cost))
                .undo(replace(old))
                .notice("Conversations that were on another uplink start again through the first one."),
        ),
        (None, None) => None,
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

    fn shown(commands: &[Command]) -> Vec<String> {
        commands.iter().map(Command::shown).collect()
    }

    #[test]
    fn the_board_has_one_uplink_up_and_two_cable_ports_waiting() {
        let concept = adopted();
        assert!(concept.settings().contains("\"uplinks\": []"), "the first start changes nothing");
        let page = concept.page().labels().join("\n");
        for expected in [
            "wlx020000000a90",
            "via 192.168.8.1, cost 100",
            "end0",
            "cable, unavailable",
            "Carrying the traffic now: wlx020000000a90",
            "Failover",
        ] {
            assert!(page.contains(expected), "{expected} in {page}");
        }
        assert!(propose(&concept, &[]).plan().is_empty());
    }

    #[test]
    fn listing_the_uplink_sets_its_cost_and_undo_puts_networkmanagers_default_back() {
        let proposal = propose(&adopted(), &[("uplinks", "wlx020000000a90")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(
            shown(&step.commands),
            ["nmcli connection modify guest-a9000 ipv4.route-metric 100 ipv6.route-metric 100", "nmcli device reapply wlx020000000a90"]
        );
        assert_eq!(
            shown(&step.undo),
            ["nmcli connection modify guest-a9000 ipv4.route-metric '' ipv6.route-metric ''", "nmcli device reapply wlx020000000a90"]
        );
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn a_cable_port_that_never_had_a_cable_has_no_cost_to_set() {
        let said: String = propose(&adopted(), &[("uplinks", "wlx020000000a90\nend0")]).problems().iter().map(|p| p.says.clone()).collect();
        assert!(said.contains("end0 has no NetworkManager profile yet"), "{said}");
    }

    #[test]
    fn the_internet_check_through_each_uplink_runs_only_when_on() {
        let mut concept = adopted();
        let text = concept.settings().replace("\"check_uplinks\": false", "\"check_uplinks\": true");
        assert!(concept.load(&text).is_ok());
        concept.look(&mut |way, look| Simulated::new().look(way, look));
        assert!(concept.page().labels().contains(&"works"));
    }

    /// A board with a cable uplink too (hand-written answers).
    fn two_uplinks(shared: bool) -> Concept {
        two_uplinks_with_health(shared, None)
    }

    /// The health checks' results file, as the health tick writes it
    /// (synthetic): `uplink-router` bound to the hotel Wi-Fi, with the
    /// given verdict, and `cable-router` bound to end0, up.
    fn health_file(hotel: &str) -> String {
        let check = |name: &str, via: &str, verdict: &str| {
            format!(
                r#"{{"name":"{name}","kind":"ping","target":"x","via":"{via}","verdict":"{verdict}","since":null,"last":null,"passed_percent":null,"marks":""}}"#
            )
        };
        format!(
            r#"{{"format":"wick-health","version":1,"updated":"2026-12-01T00:35:58Z","checks":[{},{}]}}"#,
            check("uplink-router", "wlx020000000a90", hotel),
            check("cable-router", "end0", "up")
        )
    }

    fn two_uplinks_with_health(shared: bool, health: Option<String>) -> Concept {
        two_uplinks_on(shared, health, true)
    }

    /// Two uplinks (synthetic), with the health results file given, and the
    /// multipath hash setting readable or not.
    fn two_uplinks_on(shared: bool, health: Option<String>, hash_readable: bool) -> Concept {
        two_uplinks_seen(shared, health, hash_readable, End0::Up, None)
    }

    /// Whether end0's cable is in, as NetworkManager and the kernel show it.
    #[derive(Clone, Copy, PartialEq)]
    enum End0 {
        Up,
        /// The cable is out: NetworkManager says "unavailable", and the
        /// kernel flags the shared road's next hop through end0 `linkdown`
        /// (its own road through end0 is gone).
        LinkDown,
        /// The kernel flags the next hop `linkdown` while NetworkManager
        /// still says "connected" (it has not caught up yet).
        DownByTheKernelOnly,
        /// NetworkManager says "unavailable" while the kernel's next hop
        /// carries no `linkdown` flag (the cable is back, NetworkManager
        /// has not caught up yet).
        DownByNetworkManagerOnly,
    }

    /// Two uplinks (synthetic), with end0's link up or down, and the
    /// linkdown setting answering `linkdown` (the simulated machine's when
    /// none is given).
    fn two_uplinks_seen(shared: bool, health: Option<String>, hash_readable: bool, end0: End0, linkdown: Option<Answer>) -> Concept {
        let down = end0 == End0::LinkDown;
        let devices = if down || end0 == End0::DownByNetworkManagerOnly {
            "wlx020000000a90:wifi:connected:guest-a9000\nend0:ethernet:unavailable:wired-uplink\nwlp3s0:wifi:unmanaged:\n"
        } else {
            "wlx020000000a90:wifi:connected:guest-a9000\nend0:ethernet:connected:wired-uplink\nwlp3s0:wifi:unmanaged:\n"
        };
        let mut routes =
            String::from(r#"[{"dst":"default","gateway":"192.168.8.1","dev":"wlx020000000a90","protocol":"dhcp","metric":100,"flags":[]}"#);
        if !down {
            routes.push_str(r#",{"dst":"default","gateway":"198.51.100.1","dev":"end0","protocol":"dhcp","metric":101,"flags":[]}"#);
        }
        if shared {
            let end0_flags = if down || end0 == End0::DownByTheKernelOnly { r#"["linkdown"]"# } else { "[]" };
            routes.push_str(&format!(r#",{{"dst":"default","protocol":"static","metric":50,"flags":[],"nexthops":[{{"gateway":"192.168.8.1","dev":"wlx020000000a90","weight":1,"flags":[]}},{{"gateway":"198.51.100.1","dev":"end0","weight":2,"flags":{end0_flags}}}]}}"#));
        }
        routes.push(']');
        let answer = move |way: &WayAbout, look: &Look| match look {
            _ if look == &Look::file(LINKDOWN) && linkdown.is_some() => linkdown.clone().unwrap_or(Answer::NoSuchFile),
            _ if look == &nmcli::device_list() => Answer::Text(devices.into()),
            _ if look == &ip::routes_v4() => Answer::Text(routes.clone()),
            _ if look == &nmcli::show(nmcli::METRIC_FIELDS, "wired-uplink") => {
                Answer::Text("ipv4.route-metric:-1\nipv6.route-metric:-1\n".into())
            }
            _ if look == &Look::file(wickd::HEALTH_RESULTS) => health.clone().map_or(Answer::NoSuchFile, Answer::Text),
            _ if look == &Look::file(HASH_POLICY) && !hash_readable => Answer::Failed("Permission denied".into()),
            // end0 has an address of its own from its provider (synthetic).
            _ if look == &ip::addresses() => match Simulated::new().look(way, look) {
                Answer::Text(text) => {
                    let end0 = text.find(r#""ifname":"end0""#).unwrap_or(0);
                    let empty = end0 + text[end0..].find(r#""addr_info":[]"#).unwrap_or(0);
                    let address = r#""addr_info":[{"family":"inet","local":"198.51.100.7","prefixlen":24}]"#;
                    Answer::Text(format!("{}{address}{}", &text[..empty], &text[empty + r#""addr_info":[]"#.len()..]))
                }
                other => other,
            },
            _ => Simulated::new().look(way, look),
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { answer.clone() });
        concept.look(&mut { answer });
        concept
    }

    #[test]
    fn an_uplink_whose_health_checks_say_down_goes_after_the_one_that_works() {
        let concept = two_uplinks_with_health(false, Some(health_file("down")));
        let proposal = propose(&concept, &[("uplinks", "wlx020000000a90\nend0")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let commands: Vec<String> = proposal.plan().steps.iter().flat_map(|s| shown(&s.commands)).collect();
        assert!(
            commands.contains(&"nmcli connection modify wired-uplink ipv4.route-metric 100 ipv6.route-metric 100".to_string()),
            "{commands:?}"
        );
        assert!(
            commands.contains(&"nmcli connection modify guest-a9000 ipv4.route-metric 200 ipv6.route-metric 200".to_string()),
            "{commands:?}"
        );
        assert!(proposal.plan().steps.iter().any(|s| s.notice.as_deref().is_some_and(|n| n.contains("internet is dead"))));
        let page = concept.page().labels().join("\n");
        assert!(page.contains("down (uplink-router)") && page.contains("taken out"), "{page}");
        let healthy = two_uplinks_with_health(false, Some(health_file("up")));
        let commands: Vec<String> =
            propose(&healthy, &[("uplinks", "wlx020000000a90\nend0")]).plan().steps.iter().flat_map(|s| shown(&s.commands)).collect();
        assert!(
            commands.contains(&"nmcli connection modify wired-uplink ipv4.route-metric 200 ipv6.route-metric 200".to_string()),
            "the owner's order stands"
        );
    }

    #[test]
    fn a_misspelt_verdict_in_the_results_file_is_an_error_and_never_counts_as_up() {
        let concept = two_uplinks_with_health(false, Some(health_file("dwon")));
        let page = concept.page().labels().join("\n");
        assert!(page.contains("cannot be read"), "{page}");
        assert!(read_verdicts(&health_file("dwon")).is_err());
        let read = read_verdicts(&health_file("down")).unwrap_or_default();
        assert_eq!(read.iter().map(|c| c.verdict).collect::<Vec<_>>(), [Verdict::Down, Verdict::Up]);
    }

    #[test]
    fn sharing_is_refused_when_the_hash_setting_cannot_be_read_so_undo_stays_exact() {
        let concept = two_uplinks_on(false, None, false);
        let proposal = propose(&concept, &[("uplinks", "wlx020000000a90\nend0 weight 2"), ("share", "on")]);
        let said: String = proposal.problems().iter().map(|p| p.says.clone()).collect();
        assert!(said.contains("multipath hash setting") && said.contains("undone exactly"), "{said}");
        let costs_only = propose(&concept, &[("uplinks", "end0\nwlx020000000a90")]);
        assert!(costs_only.is_ready(), "changing costs alone does not touch the hash setting: {:?}", costs_only.problems());
    }

    #[test]
    fn two_listed_uplinks_each_get_their_own_road_back_undone_exactly() {
        let proposal = propose(&two_uplinks(false), &[("uplinks", "wlx020000000a90\nend0")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let steps = &proposal.plan().steps;
        let step =
            steps.iter().find(|s| s.says.starts_with("Give each uplink its own road back")).cloned().unwrap_or_else(|| Step::new("none"));
        assert_eq!(
            shown(&step.commands),
            [
                "ip route replace default via 192.168.8.1 dev wlx020000000a90 table 201 proto static",
                "ip rule add priority 9001 from 192.168.10.212 lookup 201",
                "ip rule add priority 9009 fwmark 0x10000000/0xf0000000 lookup 201",
                "ip route replace default via 198.51.100.1 dev end0 table 202 proto static",
                "ip rule add priority 9002 from 198.51.100.7 lookup 202",
                "ip rule add priority 9010 fwmark 0x20000000/0xf0000000 lookup 202",
            ]
        );
        assert_eq!(
            shown(&step.undo),
            [
                "ip rule del priority 9002",
                "ip rule del priority 9010",
                "ip route del default table 202",
                "ip rule del priority 9001",
                "ip rule del priority 9009",
                "ip route del default table 201",
            ]
        );
        let marks = steps.last().map(|s| shown(&s.commands)).unwrap_or_default();
        let table = marks.first().cloned().unwrap_or_default();
        for rule in [
            "type filter hook prerouting priority mangle - 5; policy accept;",
            "iifname \"end0\" ct state new ct mark set ct mark & 0x0fffffff | 0x20000000",
            "iifname != { \"wlx020000000a90\", \"end0\" } ct mark & 0xf0000000 != 0 meta mark set ct mark & 0xf0000000",
        ] {
            assert!(table.contains(rule), "a forwarded door's replies leave by the uplink they came in by: {rule} in {table}");
        }
        let one = propose(&two_uplinks(false), &[("uplinks", "wlx020000000a90")]);
        assert!(!one.plan().steps.iter().any(|s| shown(&s.commands).iter().any(|c| c.starts_with("ip rule"))), "one uplink: no road back");
        for command in proposal.plan().steps.iter().flat_map(|s| s.commands.iter().chain(&s.undo)) {
            assert!(Simulated::new().run(&WAY, command).is_ok(), "declared: {}", command.short());
        }
    }

    #[test]
    fn a_dead_uplink_is_left_out_of_the_shared_road() {
        let concept = two_uplinks_with_health(false, Some(health_file("down")));
        let proposal = propose(&concept, &[("uplinks", "wlx020000000a90\nend0 weight 2"), ("share", "on")]);
        let road = proposal.plan().steps.last().map(|s| shown(&s.commands)).unwrap_or_default();
        assert_eq!(
            road.last().map(String::as_str),
            Some("ip route replace default proto static metric 50 nexthop via 198.51.100.1 dev end0 weight 2")
        );
    }

    #[test]
    fn with_no_results_file_nothing_is_taken_out_and_the_page_says_no_check_is_bound() {
        let concept = two_uplinks_with_health(false, None);
        assert!(concept.page().labels().contains(&"no check bound to it"));
    }

    #[test]
    fn sharing_spreads_conversations_by_weight_and_turns_on_the_port_hash() {
        let typed = [("uplinks", "wlx020000000a90\nend0 weight 2"), ("share", "on")];
        let proposal = propose(&two_uplinks(false), &typed);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let steps = &proposal.plan().steps;
        assert_eq!(steps.len(), 6, "two costs, the roads back, the arrival marks (checked, then loaded) and the shared road");
        assert_eq!(shown(&steps[1].commands)[0], "nmcli connection modify wired-uplink ipv4.route-metric 200 ipv6.route-metric 200");
        assert_eq!(
            shown(&steps[5].commands),
            [
                "sysctl -w net.ipv4.fib_multipath_hash_policy=1",
                "sysctl -w net.ipv4.conf.all.ignore_routes_with_linkdown=1",
                "ip route replace default proto static metric 50 nexthop via 192.168.8.1 dev wlx020000000a90 weight 1 nexthop via 198.51.100.1 dev end0 weight 2",
            ]
        );
        assert_eq!(
            shown(&steps[5].undo),
            [
                "ip route del default proto static metric 50",
                "sysctl -w net.ipv4.conf.all.ignore_routes_with_linkdown=0",
                "sysctl -w net.ipv4.fib_multipath_hash_policy=0",
            ]
        );
        assert_eq!(proposal.impact(), Impact::High, "sharing is an advanced switch and moves traffic");
    }

    #[test]
    fn turning_sharing_off_removes_the_road_and_undo_puts_it_back_as_it_was() {
        let concept = two_uplinks(true);
        assert!(concept.page().labels().join("\n").contains("end0 via 198.51.100.1 (weight 2)"));
        let proposal = propose(&concept, &[("share", "off")]);
        let step = proposal.plan().steps.last().cloned().unwrap_or_else(|| Step::new("none"));
        assert_eq!(shown(&step.commands), ["ip route del default proto static metric 50"]);
        assert_eq!(
            shown(&step.undo),
            ["ip route replace default proto static metric 50 nexthop via 192.168.8.1 dev wlx020000000a90 weight 1 nexthop via 198.51.100.1 dev end0 weight 2"]
        );
    }

    #[test]
    fn sharing_needs_two_working_uplinks() {
        let said: String =
            propose(&adopted(), &[("uplinks", "wlx020000000a90"), ("share", "on")]).problems().iter().map(|p| p.says.clone()).collect();
        assert!(said.contains("at least two uplinks"), "{said}");
    }

    /// NET-20: a shared road is one route wick adds, so when an uplink's
    /// cable is pulled the kernel only flags that next hop `linkdown`; with
    /// `ignore_routes_with_linkdown` at its default 0 it keeps sending new
    /// conversations there. Sharing turns it on, before the road is made,
    /// and undo puts it back as it was.
    #[test]
    fn sharing_skips_an_uplink_whose_link_is_down_and_undo_puts_the_setting_back() {
        let typed = [("uplinks", "wlx020000000a90\nend0 weight 2"), ("share", "on")];
        let proposal = propose(&two_uplinks(false), &typed);
        let step = proposal.plan().steps.last().cloned().unwrap_or_else(|| Step::new("none"));
        let commands = shown(&step.commands);
        let at = |c: &str| commands.iter().position(|x| x == c);
        let on = "sysctl -w net.ipv4.conf.all.ignore_routes_with_linkdown=1";
        assert!(at(on).is_some(), "the sharing step turns the setting on: {commands:?}");
        assert!(at(on) < commands.iter().position(|c| c.starts_with("ip route replace")), "before the road is made: {commands:?}");
        assert!(shown(&step.undo).contains(&"sysctl -w net.ipv4.conf.all.ignore_routes_with_linkdown=0".to_string()), "{:?}", step.undo);
        for command in step.commands.iter().chain(&step.undo) {
            assert!(Simulated::new().run(&WAY, command).is_ok(), "declared: {}", command.short());
        }

        let already = two_uplinks_seen(false, None, true, End0::Up, Some(Answer::Text("1\n".into())));
        let step = propose(&already, &typed).plan().steps.last().cloned().unwrap_or_else(|| Step::new("none"));
        assert!(!shown(&step.commands).iter().chain(&shown(&step.undo)).any(|c| c.contains("linkdown")), "already on: nothing to write");

        let unread = two_uplinks_seen(false, None, true, End0::Up, Some(Answer::Failed("Permission denied".into())));
        let said: String = propose(&unread, &typed).problems().iter().map(|p| p.says.clone()).collect();
        assert!(said.contains("ignore_routes_with_linkdown") && said.contains("undone exactly"), "{said}");
    }

    #[test]
    fn the_page_says_a_shared_uplink_whose_link_is_down_is_skipped() {
        let on = two_uplinks_seen(true, None, true, End0::LinkDown, Some(Answer::Text("1\n".into())));
        let page = on.page().labels().join("\n");
        assert!(page.contains("end0's link is down: new conversations skip it"), "{page}");
        let off = two_uplinks_seen(true, None, true, End0::LinkDown, Some(Answer::Text("0\n".into())));
        let page = off.page().labels().join("\n");
        assert!(page.contains("end0's link is down, but new conversations still go to it"), "{page}");
    }

    /// K-88: the kernel's flag on the next hop says the link is down, not
    /// NetworkManager's device state.
    #[test]
    fn the_page_takes_the_kernels_word_for_a_link_that_is_down() {
        let flagged = two_uplinks_seen(true, None, true, End0::DownByTheKernelOnly, Some(Answer::Text("1\n".into())));
        let page = flagged.page().labels().join("\n");
        assert!(page.contains("end0's link is down: new conversations skip it"), "{page}");
        let not_flagged = two_uplinks_seen(true, None, true, End0::DownByNetworkManagerOnly, Some(Answer::Text("1\n".into())));
        let page = not_flagged.page().labels().join("\n");
        assert!(!page.contains("link is down"), "{page}");
    }
}
