//! The Tailscale way of running the tunnel: the mesh VPN the board runs.
//!
//! In plain words: Tailscale joins the router to a private network of the
//! owner's devices (laptops, phones, other routers) wherever they are, with
//! no port to open. This page shows that network and changes three things
//! about the router's place in it: whether its internet goes out through
//! another device (an exit node), whether it uses home networks other
//! devices offer, and which of its own networks it offers.
//!
//! On the board Tailscale runs (`tailscale0`, 100.64.0.10), with its own
//! routing table (52) and road rules (priorities 5210 to 5270), which the
//! road rules page shows and never changes.
//!
//! What only this way has: its own settings ([`Own`]: the exit node, accept
//! routes, routes to offer), on the form under the job's fields.
//!
//! What it reads: `tailscale status --json` (state, this router, the other
//! devices), `tailscale debug prefs` (the router's current preferences,
//! keys removed by tailscaled; a debug command, so the way says so when it
//! cannot read it), `ip -j addr` and the IPv4 routes (which networks the
//! router could offer, and which is the uplink), and the running firewall
//! rules (`nft -j list ruleset`): a network whose connection another
//! program's table closes to new connections from outside (NetworkManager's
//! shared mode does, for its bridge) cannot usefully be offered, because
//! the other devices would reach the router and no device there (round-2
//! judging, NW-01).
//!
//! What Apply does, as one step: `tailscale set --exit-node <address>
//! --exit-node-allow-lan-access=<yes/no> --accept-routes=<yes/no>
//! --advertise-routes <ranges>`. With an exit node, local networks stay
//! reachable (LAN access on), or the router would lose its own home network.
//! Undo runs the same command with the preferences as they were read.
//!
//! The trade-off, said plainly: Tailscale's coordination server decides
//! which devices' keys the router trusts; and offering a network still needs
//! approval in Tailscale's admin page.

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use wick_core::{
    Allow, Answer, Answers, Change, Changes, Command, Field, FieldKind, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout,
};

use super::{full_tunnel_refused, PeerNow, Seen, Settings, Tunnel};
use crate::address_plan::{self, Claim, Prefix};
use crate::programs::ip;
use crate::programs::nft::{self, Ruleset};
use crate::programs::tailscale::{self as ts, Node, Prefs, Status};

/// The most lines the form's list of offered networks takes.
const OFFERED_MOST: usize = 32;

pub const WAY: WayAbout = WayAbout {
    job: "tunnel",
    id: "tailscale",
    title: "Tailscale (mesh VPN)",
    trade_off: "No port to open and every device finds every other, even behind hotel networks; a company's coordination server decides which devices' keys the router trusts, and the tailscale program must be installed and logged in.",
    reads: &[ts::READ_STATUS, ts::READ_PREFS, ip::READ_ADDRESSES, ip::READ_ROUTES_V4, nft::READ_RULESET],
    changes: &[Change::high(
        Allow::Program {
            program: "tailscale",
            args: &["set", "--exit-node", "?", "--exit-node-allow-lan-access=*", "--accept-routes=*", "--advertise-routes", "?"],
        },
        "changes where the router's traffic goes and which home networks other Tailscale devices may reach",
    )],
    needs: &[Need { thing: Thing::Program("tailscale"), why: "runs the mesh VPN", install: "curl -fsSL https://tailscale.com/install.sh | sh (Tailscale's own instructions)" }],
    source: file!(),
};

pub struct Tailscale;

/// Another device named on the form: its Tailscale name (`studio`) or one
/// of its Tailscale addresses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DeviceRef(String);

impl DeviceRef {
    pub fn parse(text: &str) -> Result<DeviceRef, String> {
        // A Tailscale device name is one DNS label (MagicDNS), read by the
        // one label rule (`net::is_host_name`).
        if crate::net::is_host_name(text) || text.parse::<IpAddr>().is_ok() {
            Ok(DeviceRef(text.to_ascii_lowercase()))
        } else {
            Err(format!(
                "\"{}\" is not a Tailscale device's name or address.",
                text.chars().filter(|c| !c.is_control()).take(60).collect::<String>()
            ))
        }
    }

    /// Is this the device? By name or by any of its addresses.
    fn names(&self, node: &Node) -> bool {
        node.name().eq_ignore_ascii_case(&self.0) || node.addresses.iter().any(|a| a.eq_ignore_ascii_case(&self.0))
    }
}

impl TryFrom<String> for DeviceRef {
    type Error = String;
    fn try_from(text: String) -> Result<DeviceRef, String> {
        DeviceRef::parse(&text)
    }
}

impl From<DeviceRef> for String {
    fn from(device: DeviceRef) -> String {
        device.0
    }
}

/// This way's own settings. Stored in `tunnel.json` under `way_settings`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    /// The device the router's internet goes out through; none: its own uplink.
    pub exit_node: Option<DeviceRef>,
    /// Use the home networks other devices offer (`--accept-routes`).
    pub accept_routes: bool,
    /// The router's own networks it offers to other devices.
    pub offer: Vec<Prefix>,
}

/// What only this way needs from the machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub status: Option<Status>,
    pub prefs: Option<Prefs>,
    /// Networks on this router's interfaces (what it could offer).
    pub claims: Vec<Claim>,
    /// The uplink's interface (never offered).
    pub uplink: Option<String>,
    /// The running firewall rules, if they could be read (it needs root).
    pub ruleset: Option<Ruleset>,
}

/// The preferences as read, checked, so undo can put them back.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Now {
    exit: Option<String>,
    lan_access: bool,
    accept_routes: bool,
    offer: Vec<Prefix>,
}

impl Facts {
    /// The preferences now, or `None` when they could not be read or hold
    /// something undo could not put back (an exit node no peer has).
    fn now(&self) -> Option<Now> {
        let prefs = self.prefs.as_ref()?;
        let exit = if prefs.exit_node_id.is_empty() && prefs.exit_node_ip.is_empty() {
            None
        } else if let Ok(address) = prefs.exit_node_ip.parse::<IpAddr>() {
            Some(address.to_string())
        } else {
            let peers = self.status.as_ref().map(|s| s.peers.values().collect::<Vec<_>>()).unwrap_or_default();
            Some(peers.into_iter().find(|p| p.id == prefs.exit_node_id)?.ipv4()?.to_string())
        };
        let offer = prefs.advertise_routes.clone().unwrap_or_default().iter().map(|r| Prefix::parse(r).ok()).collect::<Option<Vec<_>>>()?;
        Some(Now { exit, lan_access: prefs.lan_access, accept_routes: prefs.accept_routes, offer })
    }

    fn peers(&self) -> Vec<&Node> {
        self.status.as_ref().map(|s| s.peers.values().collect()).unwrap_or_default()
    }

    /// The exit node the owner named, if a peer is it.
    fn exit_peer(&self, wanted: &DeviceRef) -> Option<&Node> {
        self.peers().into_iter().find(|p| wanted.names(p))
    }
}

/// An exit node or a default route offered: that is not a home network.
fn is_everything(range: &Prefix) -> bool {
    range.length() == 0
}

impl Way<Tunnel> for Tailscale {
    type Own = Own;
    type Facts = Facts;
    const HANDOVER: bool = true;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &Own, _seen: &Seen, _facts: &Facts) -> Vec<Look> {
        vec![ts::status(), ts::prefs(), ip::addresses(), ip::routes_v4(), nft::ruleset()]
    }

    fn see(&self, _settings: &Settings, _own: &Own, answers: &Answers) -> (Seen, Facts) {
        let mut seen = Seen {
            kind: "Tailscale".into(),
            interface: Some("tailscale0".into()),
            source: "tailscale status --json, tailscale debug prefs and ip".into(),
            ..Seen::default()
        };
        let mut facts = Facts::default();
        match answers.get(&ts::status()) {
            Some(Answer::Text(text)) => match ts::parse_status(text) {
                Ok(status) => facts.status = Some(status),
                Err(why) => seen.notes.push(why),
            },
            Some(Answer::Failed(why)) => seen.notes.push(format!("Tailscale's status could not be read: {why}")),
            _ => {}
        }
        match answers.get(&ts::prefs()) {
            Some(Answer::Text(text)) => match ts::parse_prefs(text) {
                Ok(prefs) => facts.prefs = Some(prefs),
                Err(why) => seen.notes.push(why),
            },
            Some(Answer::Failed(why)) => seen.notes.push(format!("Tailscale's preferences could not be read (tailscale debug prefs, a debug command that may change between versions): {why}")),
            _ => {}
        }
        let routes = answers.text(&ip::routes_v4()).and_then(|t| ip::parse_routes(t, false).ok()).unwrap_or_default();
        facts.uplink = routes.iter().find(|r| r.is_internet_road()).and_then(|r| r.dev.clone());
        facts.ruleset = answers.text(&nft::ruleset()).and_then(|t| nft::parse_ruleset(t).ok());
        if let Some(interfaces) = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()) {
            let named: Vec<(String, String)> = facts.uplink.iter().map(|u| (u.clone(), "the uplink".to_string())).collect();
            facts.claims = address_plan::seen_claims(&interfaces, &named);
            seen.claims = facts.claims.clone();
        }
        if let Some(status) = &facts.status {
            seen.running = Some(status.state == "Running");
            if status.state != "Running" {
                seen.notes.push(format!("Tailscale is not running (its state: {}).", safe(&status.state)));
            }
            if let Some(me) = &status.me {
                seen.addresses = me.addresses.iter().map(|a| safe(a)).collect();
                seen.name = Some(safe(me.dns_name.trim_end_matches('.')));
            }
            seen.peers = status.peers.values().map(peer_now).collect();
            for problem in status.health.iter().flatten() {
                seen.notes.push(format!("Tailscale says: {}", safe(problem)));
            }
        }
        if let Some(now) = facts.now() {
            if let Some(exit) = &now.exit {
                let name =
                    facts.peers().into_iter().find(|p| p.addresses.contains(exit)).map(|p| safe(&p.name())).unwrap_or_else(|| exit.clone());
                seen.carries.push(format!(
                    "Everything: the router's internet goes out through the exit node {name} (a full tunnel){}.",
                    if now.lan_access { ", local networks still directly" } else { "" }
                ));
            }
            if now.accept_routes {
                seen.carries.push("Home networks other Tailscale devices offer, when the router uses them (accept routes is on).".into());
            }
            for range in &now.offer {
                seen.carries
                    .push(format!("This router offers {range} to the other Tailscale devices (once approved in Tailscale's admin page)."));
            }
        }
        (seen, facts)
    }

    fn in_use(&self, _seen: &Seen, facts: &Facts) -> bool {
        facts.status.as_ref().is_some_and(|s| s.state == "Running")
    }

    /// Hand the job to another way (WireGuard): nothing to take off.
    /// Tailscale keeps running as it is, with the settings it has: it may
    /// be the road the owner uses to reach these pages (an admin tunnel),
    /// so wick never stops it; it only stops changing it. The one step runs
    /// nothing: it tells the owner so on the plan (round-3 judging, UI3-01).
    fn stop(&self, _settings: &Settings, _own: &Own, _seen: &Seen, _facts: &Facts) -> Vec<wick_core::Step> {
        vec![wick_core::Step::new(
            "Tailscale keeps running as it is, with the settings it has (it may be your own way in from far away); wick only stops changing it. Turn it off or log it out yourself, with tailscale on the router, if you no longer want it.",
        )
        .notice("Nothing of Tailscale's changes: devices reached through it stay reachable.")]
    }

    fn adopt(&self, _seen: &Seen, facts: &Facts) -> (Settings, Own) {
        let Some(now) = facts.now() else { return (Settings::default(), Own::default()) };
        let exit_node = now.exit.as_ref().and_then(|exit| {
            let name = facts.peers().into_iter().find(|p| p.addresses.contains(exit)).map(|p| p.name()).unwrap_or_else(|| exit.clone());
            DeviceRef::parse(&name).ok()
        });
        let own = Own { exit_node, accept_routes: now.accept_routes, offer: now.offer.into_iter().filter(|r| !is_everything(r)).collect() };
        let settings = Settings { full_tunnel_allowed: own.exit_node.is_some(), tuning: Default::default() };
        (settings, own)
    }

    fn fields(&self, own: &Own) -> Vec<Field> {
        let offered: Vec<String> = own.offer.iter().map(Prefix::to_string).collect();
        vec![
            Field::new(
                "ts_exit_node",
                "Exit node",
                "tailscale set --exit-node (a peer with ExitNodeOption)",
                "Another Tailscale device to send the router's whole internet through, by its name or address. Empty: the router's own uplink. Local networks stay reachable directly.",
                FieldKind::Text { max_len: 63 },
                own.exit_node.clone().map(String::from).unwrap_or_default(),
            ),
            Field::new(
                "ts_accept_routes",
                "Use networks other devices offer",
                "tailscale set --accept-routes",
                "When on, the router can reach home networks other Tailscale devices offer (a friend's or an office's), through them.",
                FieldKind::Toggle,
                if own.accept_routes { "on" } else { "off" },
            ),
            Field::new(
                "ts_offer",
                "Networks to offer",
                "tailscale set --advertise-routes (subnet router)",
                "This router's own networks other Tailscale devices may reach through it, one per line, like 10.77.0.0/24. Each needs approval in Tailscale's admin page too.",
                FieldKind::Lines { example: "10.77.0.0/24".into(), max_lines: OFFERED_MOST },
                offered.join("\n"),
            ),
        ]
    }

    fn take(&self, own: &mut Own, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        match changes.get("ts_exit_node").map(str::trim) {
            None => {}
            Some("") => own.exit_node = None,
            Some(text) => match DeviceRef::parse(text) {
                Ok(device) => own.exit_node = Some(device),
                Err(why) => problems.push(Problem::about("ts_exit_node", why)),
            },
        }
        if let Some(on) = changes.get("ts_accept_routes") {
            own.accept_routes = on == "on";
        }
        if let Some(lines) = changes.get("ts_offer") {
            own.offer.clear();
            for (number, line) in lines.lines().enumerate() {
                match Prefix::parse(line.trim()) {
                    Ok(range) => own.offer.push(range),
                    Err(why) => problems.push(Problem::about("ts_offer", format!("Line {}: {why}", number + 1))),
                }
            }
        }
        problems
    }

    fn check(&self, _old: &Settings, new: &Settings, own: &Own, _seen: &Seen, facts: &Facts) -> Vec<Problem> {
        let Some(now) = facts.now() else {
            return vec![Problem::general(
                "Tailscale's current preferences could not be read (tailscale debug prefs), so a change could not be undone exactly. Nothing can be planned until they can.",
            )];
        };
        if wanted(own, facts, &now) == Some(now.clone()) {
            return Vec::new();
        }
        let mut problems = Vec::new();
        if !facts.status.as_ref().is_some_and(|s| s.state == "Running") {
            problems.push(Problem::general("Tailscale is not running here; start it and log in first (sudo tailscale up)."));
        }
        if let Some(exit) = &own.exit_node {
            match facts.exit_peer(exit) {
                None => {
                    problems.push(Problem::about("ts_exit_node", format!("No Tailscale device is called {}.", String::from(exit.clone()))))
                }
                Some(peer) if !peer.offers_exit => {
                    problems.push(Problem::about("ts_exit_node", format!("{} does not offer itself as an exit node.", safe(&peer.name()))))
                }
                Some(peer) if peer.ipv4().is_none() => problems
                    .push(Problem::about("ts_exit_node", format!("{} has no Tailscale IPv4 address to name it by.", safe(&peer.name())))),
                Some(peer) => {
                    problems.extend(full_tunnel_refused(new, "ts_exit_node", &format!("Using {} as the exit node", safe(&peer.name()))))
                }
            }
        }
        problems.extend(check_offer(own, facts));
        problems
    }

    fn plan(&self, _old: &Settings, _new: &Settings, own: &Own, _seen: &Seen, facts: &Facts) -> Plan {
        let (Some(now), Some(wanted)) = (facts.now(), facts.now().and_then(|now| wanted(own, facts, &now))) else { return Plan::empty() };
        if wanted == now {
            return Plan::empty();
        }
        let says = match &own.exit_node {
            Some(exit) => format!(
                "Send the router's internet out through the exit node {} and update Tailscale's preferences",
                String::from(exit.clone())
            ),
            None => "Update Tailscale's preferences (exit node, routes used and offered)".to_string(),
        };
        let mut step = Step::new(says).run(set(&wanted)).undo(set(&now));
        step = step.notice(if wanted.exit.is_some() {
            "The router's internet now goes out through the exit node: if it is slow or goes away, so does the internet. Local networks stay reachable directly. Press Keep only if the internet works."
        } else {
            "Connections through Tailscale may pause for a moment while it changes its routes."
        });
        Plan::new(vec![step])
    }
}

/// The preferences the owner's settings lead to. LAN access is turned on
/// with an exit node (or the router would lose its own home network) and
/// otherwise left as it is.
fn wanted(own: &Own, facts: &Facts, now: &Now) -> Option<Now> {
    let exit = match &own.exit_node {
        None => None,
        Some(exit) => Some(facts.exit_peer(exit)?.ipv4()?.to_string()),
    };
    let lan_access = exit.is_some() || now.lan_access;
    Some(Now { exit, lan_access, accept_routes: own.accept_routes, offer: own.offer.clone() })
}

/// `tailscale set --exit-node <a> --exit-node-allow-lan-access=<b> --accept-routes=<b> --advertise-routes <ranges>`
fn set(prefs: &Now) -> Command {
    let ranges: Vec<String> = prefs.offer.iter().map(Prefix::to_string).collect();
    let args = vec![
        "set".to_string(),
        "--exit-node".into(),
        prefs.exit.clone().unwrap_or_default(),
        format!("--exit-node-allow-lan-access={}", prefs.lan_access),
        format!("--accept-routes={}", prefs.accept_routes),
        "--advertise-routes".into(),
        ranges.join(","),
    ];
    Command::program_with("tailscale", args)
}

/// Networks to offer: whole networks this router is on, never the uplink's,
/// never everything, never Tailscale's own.
fn check_offer(own: &Own, facts: &Facts) -> Vec<Problem> {
    let problem = |says: String| Problem::about("ts_offer", says);
    let mut problems = Vec::new();
    for range in &own.offer {
        if is_everything(range) {
            problems.push(problem(format!("{range} would offer this router as an exit node, which this page does not do yet.")));
            continue;
        }
        if !range.is_network() {
            problems.push(problem(format!("{range} has bits set after the prefix; write the whole network, like {}.", range.network())));
            continue;
        }
        problems.extend(address_plan::reserved(&range.cidr(), "a network to offer").into_iter().map(&problem));
        let on = |c: &&Claim| address_plan::overlaps(&c.range, &range.cidr()) && c.range.prefix <= range.length();
        match facts.claims.iter().find(on) {
            Some(claim) if claim.interface.is_some() && claim.interface == facts.uplink => problems.push(problem(format!(
                "{range} is the uplink's network ({}): offering it would let other Tailscale devices into someone else's network.",
                claim.what
            ))),
            Some(claim) => {
                let closed = claim.interface.as_deref().and_then(|i| Some((i, facts.ruleset.as_ref()?.refuses_new_into(i)?)));
                if let Some((interface, table)) = closed {
                    problems.push(problem(format!(
                        "{range} is on {interface}, and {table} turns away every new connection into {interface} that did not start there (NetworkManager's shared mode), so other Tailscale devices would reach the router and no device on it. To offer it, take that network out of shared mode first: the Home network page leads through the three plans (the address pool, address sharing, then the home network's routed way)."
                    )));
                }
            }
            None => problems.push(problem(format!("{range} is not a network this router is on, so it cannot offer it."))),
        }
    }
    problems
}

fn peer_now(node: &Node) -> PeerNow {
    let note = match (node.exit_node, node.offers_exit) {
        (true, _) => "exit node in use",
        (false, true) => "offers an exit node",
        _ => "",
    };
    PeerNow {
        name: safe(&node.name()),
        addresses: node.addresses.iter().map(|a| safe(a)).collect::<Vec<_>>().join(", "),
        reach: if node.online { "online".into() } else { "offline".into() },
        note: note.into(),
    }
}

/// Names come from other people's devices: no control characters, cut short.
fn safe(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(80).collect()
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

    fn says(proposal: &Proposal) -> String {
        proposal.problems().iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn the_board_runs_tailscale_so_it_is_adopted() {
        let concept = adopted();
        assert_eq!(concept.way().map(|w| w.id), Some("tailscale"));
        let page = concept.page().labels().join("\n");
        for expected in ["running", "100.64.0.10", "wick-board.example.ts.net", "studio", "100.71.1.33", "offers an exit node", "online"] {
            assert!(page.contains(expected), "{expected} in {page}");
        }
    }

    #[test]
    fn offering_a_network_networkmanager_closes_to_new_connections_is_refused_and_says_why() {
        let said = says(&propose(&adopted(), &[("ts_offer", "10.77.0.0/24")]));
        assert!(said.contains("table ip nm-shared-br-wick turns away every new connection into br-wick"), "{said}");
        assert!(said.contains("reach the router and no device on it"));
    }

    /// The board with the home network shared by wick's own table, so no
    /// NetworkManager table closes it (synthetic: an empty ruleset).
    fn adopted_without_networkmanagers_table() -> Concept {
        let answer = |way: &WayAbout, look: &Look| {
            if look == &nft::ruleset() {
                return Answer::Text(
                    r#"{"nftables": [{"metainfo": {"version": "1.0.9", "release_name": "synthetic", "json_schema_version": 1}}]}"#.into(),
                );
            }
            Simulated::new().look(way, look)
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        concept
    }

    #[test]
    fn offering_the_home_network_is_one_set_command_undone_with_what_was_read() {
        let proposal = propose(&adopted_without_networkmanagers_table(), &[("ts_offer", "10.77.0.0/24")]);
        assert!(proposal.is_ready(), "{}", says(&proposal));
        let step = &proposal.plan().steps[0];
        assert_eq!(
            step.commands[0].shown(),
            "tailscale set --exit-node '' --exit-node-allow-lan-access=false --accept-routes=false --advertise-routes 10.77.0.0/24"
        );
        assert_eq!(
            step.undo[0].shown(),
            "tailscale set --exit-node '' --exit-node-allow-lan-access=false --accept-routes=false --advertise-routes ''"
        );
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn an_exit_node_needs_the_full_tunnel_switch_and_keeps_local_networks_reachable() {
        assert!(says(&propose(&adopted(), &[("ts_exit_node", "studio")])).contains("Allow carrying all internet traffic"));
        let proposal = propose(&adopted(), &[("ts_exit_node", "studio"), ("full_tunnel_allowed", "on")]);
        assert!(proposal.is_ready(), "{}", says(&proposal));
        let step = &proposal.plan().steps[0];
        assert!(step.commands[0].shown().starts_with("tailscale set --exit-node 100.71.1.33 --exit-node-allow-lan-access=true"));
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("Press Keep only if the internet works")));
    }

    #[test]
    fn an_unknown_device_or_one_that_offers_no_exit_is_refused() {
        assert!(says(&propose(&adopted(), &[("ts_exit_node", "nowhere"), ("full_tunnel_allowed", "on")]))
            .contains("No Tailscale device is called nowhere"));
        assert!(propose(&adopted(), &[("ts_exit_node", "studio; rm -rf /")])
            .problems()
            .iter()
            .any(|p| p.says.contains("not a Tailscale device's name")));
    }

    #[test]
    fn only_networks_this_router_is_on_may_be_offered_and_never_the_uplinks() {
        assert!(says(&propose(&adopted(), &[("ts_offer", "192.168.8.0/22")])).contains("uplink's network"));
        assert!(says(&propose(&adopted(), &[("ts_offer", "10.99.0.0/24")])).contains("not a network this router is on"));
        assert!(says(&propose(&adopted(), &[("ts_offer", "0.0.0.0/0")])).contains("exit node"));
        assert!(says(&propose(&adopted(), &[("ts_offer", "10.77.0.1/24")])).contains("bits set after the prefix"));
        assert!(says(&propose(&adopted(), &[("ts_offer", "100.64.0.0/10")])).contains("RFC 6598"));
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        let proposal = propose(&adopted(), &[("ts_accept_routes", "off")]);
        assert!(proposal.is_ready() && proposal.plan().is_empty());
    }

    #[test]
    fn without_readable_preferences_nothing_is_planned() {
        let board = |way: &WayAbout, look: &Look| {
            if look == &ts::prefs() {
                Answer::Failed("unknown command".into())
            } else {
                Simulated::new().look(way, look)
            }
        };
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut { board });
        concept.look(&mut { board });
        assert!(says(&propose(&concept, &[("ts_accept_routes", "on")])).contains("could not be read"));
        assert!(concept.page().labels().join("\n").contains("a debug command"));
    }
}
