//! The iproute2 way of keeping the road map: `ip route`.
//!
//! What it reads: `ip -j -4 route show table all` and `ip -j -6 route show
//! table all`, one family each (iproute2 6.1 prints both families when `-4`
//! is left out, which listed IPv6 roads twice).
//!
//! What Apply does: one step per road that changes. A new or changed road
//! runs `ip route replace <road> proto static` (which adds it, or replaces
//! the road at the same destination, table and cost; `proto static` marks it
//! as the owner's). Undo puts back **exactly the road that was there** (its
//! next router, connection, source address and maker, as it was read), or
//! deletes the new one when there was none: so undoing a change to the
//! default road restores the router's real default road, never deletes it. A
//! road the owner removed runs `ip route del <road>`; undo puts it back as it
//! was read. Every route change is high impact (declared below).
//!
//! The trade-off: changes take effect at once and need nothing else, but the
//! kernel forgets them when the router restarts. (A NetworkManager way, with
//! roads kept in connection profiles, would survive a restart.)

use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{Road, RoadMap, Seen, Settings, OWNER_TABLES};
use crate::net::Cidr;
use crate::programs::ip::{self, Route};

pub const WAY: WayAbout = WayAbout {
    job: "road-map",
    id: "iproute2",
    title: "iproute2 (ip route)",
    trade_off: "Takes effect at once with nothing extra installed; the kernel forgets added roads when the router restarts.",
    reads: &[ip::READ_ROUTES_V4, ip::READ_ROUTES_V6],
    changes: &[
        Change::high(
            Allow::Program { program: "ip", args: &["route", "replace", "…"] },
            "changes where packets go; a wrong road cuts a connection",
        ),
        Change::high(
            Allow::Program { program: "ip", args: &["route", "del", "…"] },
            "removes a road; its traffic takes another way or none",
        ),
        Change::high(Allow::Program { program: "ip", args: &["-6", "route", "replace", "…"] }, "changes where IPv6 packets go"),
        Change::high(Allow::Program { program: "ip", args: &["-6", "route", "del", "…"] }, "removes an IPv6 road"),
    ],
    needs: &[Need { thing: Thing::Program("ip"), why: "reads and changes the routing tables", install: "apt install iproute2" }],
    source: file!(),
};

pub struct Iproute2;

impl Way<RoadMap> for Iproute2 {
    type Own = ();
    type Facts = ();

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Look> {
        vec![ip::routes_v4(), ip::routes_v6()]
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, ()) {
        let mut seen = Seen { source: "ip -j -4 and -6 route show table all".into(), ..Seen::default() };
        for (look, ipv6) in [(ip::routes_v4(), false), (ip::routes_v6(), true)] {
            match answers.get(&look) {
                Some(Answer::Text(text)) => match ip::parse_routes(text, ipv6) {
                    Ok(routes) => {
                        seen.routes.extend(routes);
                        if ipv6 {
                            seen.read_v6 = true;
                        } else {
                            seen.read_v4 = true;
                        }
                    }
                    Err(why) => seen.notes.push(why),
                },
                Some(Answer::Failed(why)) => seen.notes.push(why.clone()),
                _ => {}
            }
        }
        (seen, ())
    }

    fn in_use(&self, seen: &Seen, _facts: &()) -> bool {
        !seen.routes.is_empty()
    }

    fn adopt(&self, seen: &Seen, _facts: &()) -> (Settings, ()) {
        // Roads someone added by hand (protocol "static") in tables we may
        // change become the owner's; roads the kernel, DHCP or a VPN made
        // stay theirs.
        let roads = seen
            .routes
            .iter()
            .filter(|r| r.protocol.as_deref() == Some("static"))
            .filter_map(super::as_road)
            .filter(|road| road.table == "main" || road.table.parse::<u32>().is_ok_and(|n| OWNER_TABLES.contains(&n)))
            .collect();
        (Settings { roads, ..Settings::default() }, ())
    }

    fn check(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Problem> {
        // `ip route` can do every road the job allows.
        Vec::new()
    }

    fn plan(&self, old: &Settings, new: &Settings, _own: &(), seen: &Seen, _facts: &()) -> Plan {
        let mut steps = Vec::new();
        for road in &new.roads {
            if seen.has(road) {
                continue;
            }
            let step = Step::new(format!("Add the road to {} ({})", road.to, road.line())).run(command("replace", road));
            let step = match seen.at_same_place(road) {
                Some(there) => step.undo(restore(there)),
                None => step.undo(command("del", road)),
            };
            let step = match behind_a_device(road, seen) {
                Some(connection) => step.notice(what_else_changes(road, &connection)),
                None => step,
            };
            steps.push(step);
        }
        for road in &old.roads {
            let kept = new.roads.iter().any(|r| r.same_place(road));
            if let (false, Some(there)) = (kept, seen.at_same_place(road).filter(|_| seen.has(road))) {
                steps.push(
                    Step::new(format!("Remove the road to {} ({})", road.to, road.line())).run(command("del", road)).undo(restore(there)),
                );
            }
        }
        Plan::new(steps)
    }
}

/// The connection a road leaves through when it leads to a network behind
/// a device at home (NET-24): a road in the main table, not one to the
/// internet, out through a connection no road to the internet leaves by.
/// The connection is the road's own, or the one whose network holds its
/// next router. `None` for any other road.
fn behind_a_device(road: &Road, seen: &Seen) -> Option<String> {
    if road.table != "main" || road.reaches_the_internet() {
        return None;
    }
    let on_link = |via: &String| {
        let next = via.parse::<std::net::IpAddr>().ok()?;
        let routes = seen.routes.iter().filter(|r| r.table() == "main" && r.gateway.is_none() && r.dst != "default");
        routes.filter(|r| Cidr::parse(&r.dst).is_some_and(|c| c.prefix > 0 && c.contains(next))).find_map(|r| r.dev.clone())
    };
    let connection = road.out.clone().or_else(|| road.via.as_ref().and_then(on_link))?;
    (!crate::firewall::roads_out(&seen.routes).contains(&connection)).then_some(connection)
}

/// What else must change before a network behind a home device reaches
/// the internet: the gatekeeper lets out only the sources the owner's
/// roads name, address sharing shares only those, and NetworkManager's
/// shared mode shares the home's own network alone.
fn what_else_changes(road: &Road, connection: &str) -> String {
    if road.is_ipv6() {
        return format!(
            "{to} is a network behind a device on {connection}. Its devices reach the internet only once the Gatekeeper plans again: it reads this road and then lets {to} out. IPv6 is not shared, so your provider must route {to} to this router, and the device at {via} must route it on.",
            to = road.to,
            via = road.via.as_deref().unwrap_or("the far end"),
        );
    }
    format!(
        "{to} is a network behind a device on {connection}. Its devices reach the internet only once the Gatekeeper and Address sharing plan again: each reads this road, the gatekeeper then lets {to} out and wick's own sharing table shares it. NetworkManager's shared mode shares only the home's own network and turns {to} away: choose \"nftables: wick's own table\" on Address sharing (Way, under Advanced details). The device at {via} must route {to} back to this router.",
        to = road.to,
        via = road.via.as_deref().unwrap_or("the far end"),
    )
}

/// The command that puts a road back exactly as it was read: destination,
/// next router, connection, source address, cost, table and maker.
fn restore(route: &Route) -> Command {
    let mut args: Vec<String> = Vec::new();
    if route.ipv6 {
        args.push("-6".into());
    }
    args.extend(["route".into(), "replace".into(), route.dst.clone()]);
    if let Some(via) = &route.gateway {
        args.extend(["via".into(), via.clone()]);
    }
    if let Some(dev) = &route.dev {
        args.extend(["dev".into(), dev.clone()]);
    }
    if let Some(source) = &route.prefsrc {
        args.extend(["src".into(), source.clone()]);
    }
    if let Some(metric) = route.metric {
        args.extend(["metric".into(), metric.to_string()]);
    }
    args.extend(["table".into(), route.table().to_string(), "proto".into(), route.protocol.clone().unwrap_or_else(|| "boot".into())]);
    Command::program_with("ip", args)
}

/// `ip [-6] route <verb> <to> [via <gw>] [dev <if>] metric <n> table <t> proto static`.
/// `proto static` marks the road as the owner's, so the next look knows it.
fn command(verb: &str, road: &Road) -> Command {
    let mut args: Vec<String> = Vec::new();
    if road.is_ipv6() {
        args.push("-6".into());
    }
    args.extend(["route".into(), verb.into(), road.to.clone()]);
    if let Some(via) = &road.via {
        args.extend(["via".into(), via.clone()]);
    }
    if let Some(out) = &road.out {
        args.extend(["dev".into(), out.clone()]);
    }
    args.extend(["metric".into(), road.cost.to_string(), "table".into(), road.table.clone(), "proto".into(), "static".into()]);
    Command::program_with("ip", args)
}

#[cfg(test)]
mod tests {
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::Proposal;

    fn adopted() -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    fn propose(concept: &Concept, roads: &str) -> Proposal {
        concept.propose(&[("roads".to_string(), roads.to_string())])
    }

    #[test]
    fn the_board_has_no_roads_of_the_owners_own() {
        assert!(adopted().settings().contains("\"roads\": []"));
    }

    #[test]
    fn a_new_road_is_replaced_in_and_deleted_on_undo() {
        let proposal = propose(&adopted(), "10.20.0.0/24 via 10.77.0.5 out br-wick cost 10");
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(step.commands[0].shown(), "ip route replace 10.20.0.0/24 via 10.77.0.5 dev br-wick metric 10 table main proto static");
        assert_eq!(step.undo[0].shown(), "ip route del 10.20.0.0/24 via 10.77.0.5 dev br-wick metric 10 table main proto static");
    }

    /// NET-24: a road to a network behind a home device says how that
    /// network reaches the internet; a road out through the uplink does not.
    #[test]
    fn a_road_behind_a_home_device_says_what_else_must_change_for_the_internet() {
        let proposal = propose(&adopted(), "192.168.50.0/24 via 10.77.0.20\n203.0.113.0/24 via 192.168.8.5");
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let notices: Vec<String> = proposal.plan().steps.iter().map(|s| s.notice.clone().unwrap_or_default()).collect();
        assert!(notices[0].contains("192.168.50.0/24 is a network behind a device on br-wick"), "{notices:?}");
        assert!(notices[0].contains("Gatekeeper") && notices[0].contains("Address sharing"), "{notices:?}");
        assert!(notices[0].contains("NetworkManager's shared mode shares only"), "{notices:?}");
        assert!(notices[1].is_empty(), "a road out through the uplink needs nothing more: {notices:?}");
    }

    #[test]
    fn an_ipv6_road_uses_ip_dash_6() {
        let proposal = propose(&adopted(), "fd00:1::/64 out tailscale0");
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert!(proposal.plan().steps[0].commands[0].shown().starts_with("ip -6 route replace fd00:1::/64 dev tailscale0"));
    }

    #[test]
    fn replacing_the_default_road_is_undone_by_putting_the_real_one_back() {
        let typed = [
            ("roads".to_string(), "0.0.0.0/0 via 10.77.0.5 out br-wick cost 100".to_string()),
            ("may_change_internet_road".to_string(), "on".to_string()),
        ];
        let proposal = adopted().propose(&typed);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(step.commands[0].shown(), "ip route replace 0.0.0.0/0 via 10.77.0.5 dev br-wick metric 100 table main proto static");
        assert_eq!(
            step.undo[0].shown(),
            "ip route replace default via 192.168.8.1 dev wlx020000000a90 src 192.168.10.212 metric 100 table main proto dhcp",
            "the undo restores the dhcp default road, it never deletes it"
        );
        assert_eq!(proposal.impact(), wick_core::Impact::High);
    }

    #[test]
    fn a_road_with_a_problem_plans_nothing() {
        let proposal = propose(&adopted(), "default via 10.77.0.5");
        assert!(!proposal.is_ready());
        assert!(proposal.plan().is_empty());
    }

    /// A road typed without `out` is the road the kernel shows with its
    /// connection named: once applied and kept, the next look plans nothing,
    /// and removing it plans its removal.
    #[test]
    fn a_road_typed_without_out_once_applied_plans_nothing_again() {
        use super::super::{parse_road, Seen, Settings};
        use super::Iproute2;
        use wick_core::Way;
        let typed = parse_road("10.20.0.0/24 via 10.77.0.5 cost 10").unwrap_or_else(|e| panic!("{e}"));
        let in_the_kernel = crate::programs::ip::Route {
            dst: "10.20.0.0/24".into(),
            gateway: Some("10.77.0.5".into()),
            dev: Some("br-wick".into()),
            protocol: Some("static".into()),
            metric: Some(10),
            ..Default::default()
        };
        let seen = Seen { routes: vec![in_the_kernel], read_v4: true, read_v6: true, ..Seen::default() };
        let kept = Settings { roads: vec![typed], ..Settings::default() };
        assert!(Iproute2.plan(&kept, &kept, &(), &seen, &()).is_empty(), "the kept road is planned again");
        let removed = Iproute2.plan(&kept, &Settings::default(), &(), &seen, &());
        assert_eq!(removed.steps.len(), 1, "removing it plans its removal");
        let other_connection = parse_road("10.20.0.0/24 via 10.77.0.5 out eth9 cost 10").unwrap_or_else(|e| panic!("{e}"));
        let moved = Settings { roads: vec![other_connection], ..Settings::default() };
        assert_eq!(
            Iproute2.plan(&kept, &moved, &(), &seen, &()).steps.len(),
            1,
            "a road whose connection was typed is still compared whole"
        );
    }
}
