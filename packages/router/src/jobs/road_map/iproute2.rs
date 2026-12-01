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
}
