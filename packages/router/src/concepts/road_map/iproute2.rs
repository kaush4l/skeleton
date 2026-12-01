//! The iproute2 way of keeping the road map: `ip route`.
//!
//! What it reads: `ip -j route show table all`, and the same for IPv6.
//! What Apply does: one step per road that changes. A new or changed road
//! runs `ip route replace <road> proto static` (which adds it, or replaces
//! the road at the same destination, table and cost; `proto static` marks it
//! as the owner's); undo puts the old road back or deletes the new one. A road the owner removed runs `ip route del <road>`;
//! undo adds it again.
//!
//! The trade-off: changes take effect at once and need nothing else, but the
//! kernel forgets them when the router restarts. (A NetworkManager way, with
//! roads kept in connection profiles, would survive a restart.)

use wick_core::{Allow, Answer, Answers, Command, Look, Need, Plan, Step, Thing, Way, WayAbout};

use super::{Road, RoadMap, Seen, Settings};
use crate::programs::ip;

pub const WAY: WayAbout = WayAbout {
    job: "road-map",
    id: "iproute2",
    title: "iproute2 (ip route)",
    trade_off: "Takes effect at once with nothing extra installed; the kernel forgets added roads when the router restarts.",
    reads: &[ip::READ_ROUTES, ip::READ_ROUTES_V6],
    changes: &[
        Allow::Program { program: "ip", args: &["route", "replace", "…"] },
        Allow::Program { program: "ip", args: &["route", "del", "…"] },
        Allow::Program { program: "ip", args: &["-6", "route", "replace", "…"] },
        Allow::Program { program: "ip", args: &["-6", "route", "del", "…"] },
    ],
    needs: &[Need { thing: Thing::Program("ip"), why: "reads and changes the routing tables", install: "apt install iproute2" }],
    source: file!(),
};

pub struct Iproute2;

impl Way<RoadMap> for Iproute2 {
    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _seen: &Seen) -> Vec<Look> {
        vec![ip::routes(), ip::routes_v6()]
    }

    fn see(&self, _settings: &Settings, answers: &Answers) -> Seen {
        let mut seen = Seen { source: "ip -j route show table all (IPv4 and IPv6)".into(), ..Seen::default() };
        for look in [ip::routes(), ip::routes_v6()] {
            match answers.get(&look) {
                Some(Answer::Text(text)) => match ip::parse_routes(text) {
                    Ok(routes) => seen.routes.extend(routes),
                    Err(why) => seen.notes.push(why),
                },
                Some(Answer::Failed(why)) => seen.notes.push(why.clone()),
                _ => {}
            }
        }
        seen
    }

    fn in_use(&self, seen: &Seen) -> bool {
        !seen.routes.is_empty()
    }

    fn adopt(&self, seen: &Seen) -> Settings {
        // Roads someone added by hand (protocol "static") in tables we may
        // change become the owner's; roads the kernel, DHCP or a VPN made
        // stay theirs.
        let roads = seen
            .routes
            .iter()
            .filter(|r| r.protocol.as_deref() == Some("static"))
            .filter_map(super::as_road)
            .filter(|road| road.table == "main" || road.table.parse::<u32>().is_ok_and(|n| (1..=252).contains(&n)))
            .collect();
        Settings { roads, ..Settings::default() }
    }

    fn plan(&self, old: &Settings, new: &Settings, seen: &Seen) -> Plan {
        let mut steps = Vec::new();
        for road in &new.roads {
            if seen.has(road) {
                continue;
            }
            let previous = old.roads.iter().find(|r| r.same_place(road));
            let mut step = Step::new(format!("Add the road to {} ({})", road.to, road.line())).run(command("replace", road));
            step = match previous {
                Some(previous) => step.undo(command("replace", previous)),
                None => step.undo(command("del", road)),
            };
            // High impact (the default): a wrong road can cut a connection.
            steps.push(step);
        }
        for road in &old.roads {
            let kept = new.roads.iter().any(|r| r.same_place(road));
            if !kept && seen.has(road) {
                steps.push(
                    Step::new(format!("Remove the road to {} ({})", road.to, road.line()))
                        .run(command("del", road))
                        .undo(command("replace", road)),
                );
            }
        }
        Plan::new(steps)
    }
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
    fn a_road_with_a_problem_plans_nothing() {
        let proposal = propose(&adopted(), "default via 10.77.0.5");
        assert!(!proposal.is_ready());
        assert!(proposal.plan().is_empty());
    }
}
