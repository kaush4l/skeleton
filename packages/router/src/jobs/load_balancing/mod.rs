//! The load balancing job: more than one road to the internet.
//!
//! In plain words: a router can have two uplinks, say the hotel Wi-Fi and a
//! phone on a cable. Then it can keep one as a spare (failover): use the
//! first while it works, and the second when the first is gone. Or it can
//! share: send some new conversations one way and some the other. Each
//! conversation stays on the road it started on, because a web page that
//! suddenly comes from a different address breaks.
//!
//! This file is the **job**: settings (the uplinks in the order you prefer
//! them, sharing on or off with each uplink's share, the per-uplink internet
//! check), the form, the checks and the page. One way does it today,
//! [`route_metric`]: each uplink's road to the internet gets a cost
//! (metric), lowest first, through its NetworkManager profile; sharing adds
//! one road with several next routers (weighted multipath).
//!
//! Expert terms: multi-WAN failover by route metric (the kernel uses the
//! default route with the lowest metric, and drops a route when its link
//! goes down); per-flow load sharing with a weighted ECMP route and the
//! layer-4 multipath hash (`net.ipv4.fib_multipath_hash_policy=1`), never
//! per packet (docs/standard.md O-02, O-03), and a next hop whose link is
//! down skipped (`net.ipv4.conf.all.ignore_routes_with_linkdown=1`). The kernel does not test an
//! upstream for itself: an uplink whose link is up but whose internet is dead
//! keeps its road. So this job reads the health checks' results file
//! (`/var/lib/wick/health/state.json`, architecture A23: what that job left
//! on the machine, never its settings): a check bound to an uplink (`via
//! <interface>`) that says "down" takes that uplink out. Failover puts it
//! after the uplinks that work; sharing leaves it out of the shared road
//! (unless every uplink is down). The plan says so before it runs, like any
//! other change. The page can also run the uplink page's internet check
//! through each uplink, and shows what it finds.
//!
//! With two or more uplinks listed, each also gets its own road back
//! ([`roads_back`]: a table per uplink and a rule "from its address, use its
//! table"), so a reply from a spare uplink's address leaves through it.
//!
//! What is read and what Apply does is the way's. Changing which uplink
//! carries the traffic is always high impact.

pub mod roads_back;
pub mod route_metric;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning, Verdict};

use crate::net::IfName;
use crate::programs::curl::{self, Internet, ProbeUrl};
use crate::programs::internet_check;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "load-balancing",
    title: "Load balancing",
    expert: "Multi-WAN: failover by route metric; per-flow sharing over weighted ECMP next hops, never per packet",
    summary: "Spread traffic over several uplinks, and stop using one that fails.",
    parameters: &[FIRST_COST, COST_STEP, SHARED_COST, CHECK_SECONDS, FIRST_TABLE, FIRST_SOURCE_RULE],
    guide: include_str!("../../../../../docs/manual/load-balancing.md"),
    source: file!(),
    wickd: wick_core::FromWickd {
        at_restart: wick_core::AtRestart::PlannedAgain {
            why: "the shared road, each uplink's road back and the multipath hash setting live in the kernel",
            watched: false,
        },
        ..wick_core::FromWickd::NOTHING
    },
};

pub const FIRST_COST: Parameter = Parameter {
    key: "first_uplink_cost",
    label: "Cost of the first uplink",
    help: "The route cost (metric) the uplink you prefer gets. The kernel uses the road with the lowest cost.",
    unit: "metric",
    default: 100,
    min: 1,
    max: 30_000,
};

pub const COST_STEP: Parameter = Parameter {
    key: "uplink_cost_step",
    label: "Cost added for each next uplink",
    help: "The second uplink costs this much more than the first, the third twice as much more, and so on.",
    unit: "metric",
    default: 100,
    min: 1,
    max: 10_000,
};

pub const SHARED_COST: Parameter = Parameter {
    key: "shared_road_cost",
    label: "Cost of the shared road",
    help: "When sharing is on, the one road over every uplink gets this cost. It must be lower than every uplink's own, so it is used first while it exists.",
    unit: "metric",
    default: 50,
    min: 1,
    max: 30_000,
};

pub const CHECK_SECONDS: Parameter = Parameter {
    key: "uplink_check_seconds",
    label: "Longest each uplink check waits",
    help: "How long the internet check through each uplink waits for an answer.",
    unit: "seconds",
    default: 5,
    min: 1,
    max: 15,
};

pub const FIRST_TABLE: Parameter = Parameter {
    key: "first_uplink_table",
    label: "Table of the first uplink",
    help: "With two or more uplinks, each gets a routing table of its own holding only its road out: the first uplink's has this number, the next one more. Pick numbers no other program uses (Tailscale uses 52; 253 to 255 are the kernel's own).",
    unit: "table number",
    default: 201,
    min: 100,
    max: 240,
};

pub const FIRST_SOURCE_RULE: Parameter = Parameter {
    key: "first_source_rule",
    label: "Rule number of the first uplink's road back",
    help: "Each uplink's road rule (from its own address, use its own table) has this number, the next uplink one more. It must come after Tailscale's rules (5210 to 5270) and before the road rules page's own (10000 and up).",
    unit: "rule number",
    default: 9001,
    min: 5300,
    max: 9900,
};

/// A next hop's weight in a multipath route: 1 to 256 (the kernel stores it
/// as one byte, weight minus one).
pub const MOST_WEIGHT: u16 = 256;

/// The most uplinks the list takes.
pub const MOST_UPLINKS: usize = 8;

pub struct LoadBalancing;

/// One uplink in the mix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    pub interface: IfName,
    /// Its share of new conversations when sharing is on (1 to 256).
    pub weight: u16,
}

impl Member {
    pub fn line(&self) -> String {
        if self.weight == 1 {
            self.interface.to_string()
        } else {
            format!("{} weight {}", self.interface, self.weight)
        }
    }
}

/// Read `wlx020000000a90` or `end0 weight 3`.
pub fn parse_member(line: &str) -> Result<Member, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let (interface, weight) = match words.as_slice() {
        [interface] => (interface, 1),
        [interface, "weight", weight] => (
            interface,
            weight
                .parse::<u16>()
                .ok()
                .filter(|w| (1..=MOST_WEIGHT).contains(w))
                .ok_or_else(|| format!("weight must be a whole number from 1 to {MOST_WEIGHT}."))?,
        ),
        _ => return Err("write an uplink's interface, and \"weight <n>\" if you like, like end0 weight 3.".into()),
    };
    Ok(Member { interface: IfName::parse(interface)?, weight })
}

/// What the owner wants. Stored as `load-balancing.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The uplinks, the one you prefer first. Empty: this page leaves the
    /// costs as NetworkManager chose them.
    pub uplinks: Vec<Member>,
    /// Share new conversations over every uplink instead of keeping spares.
    pub share: bool,
    /// Run the internet check through each uplink when the page is looked at.
    pub check_uplinks: bool,
    #[serde(default)]
    pub check_address: ProbeUrl,
    #[serde(default)]
    pub tuning: Tuning,
}

/// One uplink as the machine shows it now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UplinkNow {
    pub interface: String,
    /// "Wi-Fi" or "cable".
    pub kind: String,
    /// NetworkManager's word for it: connected, unavailable (no cable)...
    pub state: String,
    pub profile: Option<String>,
    /// Its road to the internet now: the next router and the cost.
    pub gateway: Option<String>,
    pub metric: Option<u32>,
    /// The cost its profile sets (-1: NetworkManager's default).
    pub configured: Option<i64>,
    pub internet: Internet,
    /// What the health checks bound to it (`via <interface>`) last said.
    pub upstream: Option<Upstream>,
}

/// The health checks bound to one uplink, from their results file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Upstream {
    /// The checks' names.
    pub checks: Vec<String>,
    /// Each check's verdict, typed (core's [`Verdict`]): a word the results
    /// file misspells is a reading error, never a silent "up".
    pub verdicts: Vec<Verdict>,
}

impl Upstream {
    /// Dead: at least one check has a verdict, and every check with one
    /// says down (one passing check is enough to keep the uplink).
    pub fn is_dead(&self) -> bool {
        let said: Vec<&Verdict> = self.verdicts.iter().filter(|v| **v != Verdict::Unknown).collect();
        !said.is_empty() && said.iter().all(|v| **v == Verdict::Down)
    }

    /// In words: `down (uplink-router)`.
    pub fn says(&self) -> String {
        let word = if self.is_dead() {
            "down"
        } else if self.verdicts.contains(&Verdict::Up) {
            "up"
        } else {
            "not known yet"
        };
        format!("{word} ({})", self.checks.join(", "))
    }
}

impl UplinkNow {
    /// The health checks say its internet is dead.
    pub fn upstream_dead(&self) -> bool {
        self.upstream.as_ref().is_some_and(Upstream::is_dead)
    }

    /// Its link is down, by NetworkManager's word: "unavailable" is a
    /// device with no carrier (a cable out), and a Wi-Fi client that is
    /// "disconnected" has no network to carry it. The kernel then flags a
    /// shared road's next hop through it `linkdown`.
    pub fn link_down(&self) -> bool {
        self.state == "unavailable" || (self.kind == "Wi-Fi" && self.state == "disconnected")
    }
}

/// The uplinks in the order the plan uses: the owner's order, with every
/// uplink whose upstream the health checks find dead moved after the ones
/// that work. When every uplink is dead, the owner's order stands (moving
/// them all helps nobody).
pub fn working_order<'a>(s: &'a Settings, seen: &Seen) -> Vec<&'a Member> {
    let dead = |m: &Member| seen.uplinks.iter().any(|u| u.interface == m.interface.as_str() && u.upstream_dead());
    let (alive, down): (Vec<&Member>, Vec<&Member>) = s.uplinks.iter().partition(|m| !dead(m));
    if alive.is_empty() {
        return s.uplinks.iter().collect();
    }
    alive.into_iter().chain(down).collect()
}

/// One next router of the shared road.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hop {
    pub interface: String,
    pub gateway: String,
    /// Its share of new conversations.
    pub weight: u32,
}

/// The shared road: one default route over several uplinks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedRoad {
    /// Its cost (metric).
    pub cost: u32,
    pub hops: Vec<Hop>,
}

/// What the machine is doing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// Every interface that could be an uplink (a cable port, a Wi-Fi client).
    pub uplinks: Vec<UplinkNow>,
    /// NetworkManager's device list, the routes and the health checks'
    /// results could be read: only then is "none", "no road" or "no check
    /// bound" a fact (round-2 board, BD-05).
    pub devices_read: bool,
    pub routes_read: bool,
    pub health_read: bool,
    /// The shared road this page made, if it is there: its next routers.
    pub shared: Option<SharedRoad>,
    /// `net.ipv4.fib_multipath_hash_policy`: 0 by addresses, 1 also by ports.
    pub hash_policy: Option<u8>,
    /// `net.ipv4.conf.all.ignore_routes_with_linkdown`: 1 when new
    /// conversations skip a road whose link is down, 0 when they do not.
    pub ignore_linkdown: Option<u8>,
    /// Each uplink's own road back now ([`roads_back`]), in words.
    pub roads_back: Vec<String>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Job for LoadBalancing {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let lines: Vec<String> = s.uplinks.iter().map(Member::line).collect();
        let mut fields = vec![
            Field::new(
                "uplinks",
                "Uplinks, preferred first",
                "WAN members in order of metric: <interface> [weight <1-256>]",
                "One uplink per line, the one you prefer first, like wlx020000000a90 then end0. With sharing on, \"weight 3\" gives an uplink three shares of the new conversations. Empty leaves the order as NetworkManager chose it.",
                FieldKind::Lines { example: "wlx020000000a90\nend0 weight 2".into(), max_lines: MOST_UPLINKS },
                lines.join("\n"),
            ),
            Field::new(
                "share",
                "Share new conversations",
                "per-flow load sharing: weighted multipath default route, L4 hash",
                "Off: the first uplink carries everything and the next ones wait as spares. On: new conversations are spread over every uplink by weight; each one stays on its road. Needs two uplinks that work now.",
                FieldKind::Toggle,
                if s.share { "on" } else { "off" },
            )
            .advanced(),
            Field::new(
                "check_uplinks",
                "Check each uplink's internet",
                "connectivity probe per WAN interface (HTTP 204)",
                "When on, each time this page is looked at the router asks the check address once through each uplink, to show which ones really reach the internet. That address learns the router's public addresses.",
                FieldKind::Toggle,
                if s.check_uplinks { "on" } else { "off" },
            ),
            Field::new(
                "check_address",
                "Uplink check address",
                "probe URL; must answer HTTP 204 with no content",
                "The web address each check asks; it must answer \"204, no content\".",
                FieldKind::Text { max_len: curl::URL_MOST },
                s.check_address.as_str(),
            )
            .advanced(),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(lines) = changes.get("uplinks") {
            s.uplinks.clear();
            for (number, line) in lines.lines().enumerate() {
                match parse_member(line) {
                    Ok(member) => s.uplinks.push(member),
                    Err(why) => problems.push(Problem::about("uplinks", format!("Line {}: {why}", number + 1))),
                }
            }
        }
        if let Some(on) = changes.get("share") {
            s.share = on == "on";
        }
        if let Some(on) = changes.get("check_uplinks") {
            s.check_uplinks = on == "on";
        }
        internet_check::take(changes, &mut s.check_address, &mut problems);
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        check(settings, seen)
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(seen)
    }
}

/// The numbers load balancing measures now: the possible uplinks, how many
/// are connected, how many have a road out, and which road the internet
/// traffic takes (one uplink, or shared over several). A list that could
/// not be read makes its numbers not known (BD-05).
fn metrics(seen: &Seen) -> Vec<Metric> {
    let count = |n: usize| Reading::Count(u64::try_from(n).unwrap_or(u64::MAX));
    let devices = |n: usize| {
        if seen.devices_read {
            count(n)
        } else {
            Reading::Unknown("NetworkManager's device list could not be read".into())
        }
    };
    let no_routes = || Reading::Unknown("the roads could not be read".into());
    let with_road: Vec<&UplinkNow> = seen.uplinks.iter().filter(|u| u.gateway.is_some()).collect();
    let in_use = match (&seen.shared, seen.routes_read) {
        (_, false) => no_routes(),
        (Some(shared), true) => Reading::State { words: format!("shared over {}", shared.hops.len()), good: Some(true) },
        (None, true) => match with_road.iter().min_by_key(|u| u.metric.unwrap_or(u32::MAX)) {
            Some(uplink) => Reading::State { words: uplink.interface.clone(), good: Some(true) },
            None => Reading::State { words: "none".into(), good: Some(false) },
        },
    };
    vec![
        Metric::new(
            "possible_uplinks",
            "Possible uplinks",
            "WAN-capable interfaces (cable ports, Wi-Fi clients)",
            devices(seen.uplinks.len()),
        ),
        Metric::new(
            "uplinks_connected",
            "Uplinks connected",
            "WAN interfaces NetworkManager calls connected",
            devices(seen.uplinks.iter().filter(|u| u.state == "connected").count()),
        ),
        Metric::new(
            "uplinks_with_road",
            "Uplinks with a road out",
            "interfaces with a default route",
            if seen.routes_read { count(with_road.len()) } else { no_routes() },
        ),
        Metric::new("road_in_use", "Road in use", "lowest-cost default route, or the multipath route", in_use),
    ]
}

/// The routing table of the uplink at this place in the list (its road
/// back's table).
pub fn uplink_table(s: &Settings, place: usize) -> i64 {
    s.tuning.get(&FIRST_TABLE) + i64::try_from(place).unwrap_or(0)
}

/// The cost the uplink at this place in the list gets.
pub fn cost(s: &Settings, place: usize) -> i64 {
    s.tuning.get(&FIRST_COST) + i64::try_from(place).unwrap_or(0) * s.tuning.get(&COST_STEP)
}

/// Rules for every way: known uplinks, each once; sharing needs two that
/// work now; the shared road must cost less than every uplink's own.
fn check(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    if !s.uplinks.is_empty() && !seen.devices_read {
        return vec![Problem::about(
            "uplinks",
            "NetworkManager's device list could not be read (nmcli), so which uplinks exist is not known. Nothing can be planned until it can.",
        )];
    }
    if (s.share || s.uplinks.len() >= 2) && !seen.routes_read {
        problems.push(Problem::about(
            "uplinks",
            "The routes could not be read (ip -j route), so each uplink's next router, the shared road and the roads back are not known. Nothing can be planned until they can.",
        ));
    }
    for (index, member) in s.uplinks.iter().enumerate() {
        if s.uplinks[..index].iter().any(|m| m.interface == member.interface) {
            problems.push(Problem::about("uplinks", format!("{} is listed twice.", member.interface)));
        }
        if !seen.uplinks.iter().any(|u| u.interface == member.interface.as_str()) {
            let known: Vec<&str> = seen.uplinks.iter().map(|u| u.interface.as_str()).collect();
            problems.push(Problem::about(
                "uplinks",
                format!(
                    "{} is not a cable port or Wi-Fi client NetworkManager knows; the ones it knows: {}.",
                    member.interface,
                    if known.is_empty() { "none".into() } else { known.join(", ") }
                ),
            ));
        }
    }
    if s.share {
        let working: Vec<&Member> =
            s.uplinks.iter().filter(|m| seen.uplinks.iter().any(|u| u.interface == m.interface.as_str() && u.gateway.is_some())).collect();
        if working.len() < 2 {
            problems.push(Problem::about("share", "Sharing needs at least two uplinks in the list with a road to the internet now (a next router). One is not enough to share."));
        }
        if s.tuning.get(&SHARED_COST) >= s.tuning.get(&FIRST_COST) {
            problems.push(Problem::about("shared_road_cost", "The shared road must cost less than the first uplink, or it is never used."));
        }
    }
    problems
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let carrying = seen.shared.as_ref().map(|_| "the shared road".to_string()).or_else(|| {
        let mut live: Vec<&UplinkNow> = seen.uplinks.iter().filter(|u| u.gateway.is_some()).collect();
        live.sort_by_key(|u| u.metric.unwrap_or(u32::MAX));
        live.first().map(|u| u.interface.clone())
    });
    let rows = seen
        .uplinks
        .iter()
        .map(|u| {
            let place = working_order(s, seen).iter().position(|m| m.interface.as_str() == u.interface);
            let (badge, status) = match &u.internet {
                Internet::Works => ("works", Status::Ok),
                Internet::SignIn { .. } => ("sign-in page", Status::Warning),
                Internet::NoAnswer(_) => ("no answer", Status::Problem),
                Internet::NotChecked(_) => ("not checked", Status::Neutral),
            };
            vec![
                Node::body(place.map_or("not in the list".to_string(), |p| format!("{} (cost {})", p + 1, cost(s, p)))),
                Node::code(u.interface.clone()),
                Node::body(format!("{}, {}", u.kind, u.state)),
                Node::body(match (&u.gateway, u.metric) {
                    (Some(gateway), Some(metric)) => format!("via {gateway}, cost {metric}"),
                    (Some(gateway), None) => format!("via {gateway}"),
                    _ => "none now".to_string(),
                }),
                Node::badge(badge, status),
                match &u.upstream {
                    Some(up) if up.is_dead() => Node::badge(up.says(), Status::Problem),
                    Some(up) => Node::body(up.says()),
                    None if !seen.health_read => Node::muted("not known (the results could not be read)"),
                    None => Node::muted("no check bound to it"),
                },
            ]
        })
        .collect();
    let columns = vec![
        ColumnName::new("place", "preference (metric)"),
        ColumnName::new("uplink", "WAN interface"),
        ColumnName::new("what and state", "type, NetworkManager state"),
        ColumnName::new("road to the internet", "default route"),
        ColumnName::new("internet", "probe"),
        ColumnName::new("health checks", "upstream verdict"),
    ];
    let mut now = vec![
        Node::anchor("uplinks"),
        Node::anchor("status"),
        Node::heading("The uplinks"),
        Node::Table { columns, rows },
        Node::body(format!("Carrying the traffic now: {}.", carrying.unwrap_or_else(|| "nothing (no road to the internet)".into()))),
        Node::muted(format!("Read from: {}.", seen.source)),
    ];
    for note in &seen.notes {
        now.push(Node::row(vec![Node::badge("note", Status::Warning), Node::body(note.clone())]));
    }
    let mut how = vec![Node::anchor("policy"), Node::anchor("rules"), Node::heading("How traffic is spread")];
    match (&seen.shared, s.share) {
        (Some(road), _) => how.extend(shared_road(road, seen)),
        (None, true) => how.push(Node::body("Sharing is chosen but the shared road is not there now.")),
        (None, false) => how.push(Node::body("Failover: the uplink with the lowest cost carries everything; the others wait as spares.")),
    }
    how.push(Node::muted(match seen.hash_policy {
        Some(1) => "New conversations are told apart by addresses and ports (layer-4 hash), so they spread well. Never packet by packet.",
        Some(0) => {
            "New conversations are told apart by addresses only (layer-3 hash); sharing turns on the layer-4 hash. Never packet by packet."
        }
        _ => "Never packet by packet: each conversation stays on its road.",
    }));
    for u in seen.uplinks.iter().filter(|u| u.upstream_dead()) {
        how.push(Node::row(vec![
            Node::badge("taken out", Status::Warning),
            Node::body(format!(
                "{}'s internet is dead by its health checks ({}): plans put it after the uplinks that work, and leave it out of a shared road. The plan that does it is ready below: apply it to make it so. Taking it out without you is not done: that is a standing approval only the owner can give (architecture O19).",
                u.interface,
                u.upstream.as_ref().map(|up| up.checks.join(", ")).unwrap_or_default()
            )),
        ]));
    }
    how.push(Node::muted(
        "The kernel drops an uplink's road only when its link goes down. An uplink whose link is up but whose internet is dead is found by a health check bound to it (on Health checks: <name> ping <address> via <uplink>).",
    ));
    if seen.roads_back.is_empty() {
        how.push(Node::muted("Roads back: none. With two or more uplinks listed, each gets a table and a rule of its own, so replies from its address leave through it."));
    } else {
        how.push(Node::body(format!("Roads back (replies from each uplink's address leave through it): {}.", seen.roads_back.join("; "))));
    }
    let tables: Vec<String> =
        s.uplinks.iter().enumerate().map(|(i, m)| format!("{} uses table {}", m.interface, uplink_table(s, i))).collect();
    if s.uplinks.len() >= 2 {
        how.push(Node::body(format!(
            "Traffic by its kind on one uplink (games on line 2): the Gatekeeper's \"Roads by port or protocol\" marks it (road 2), and a Road rules line sends that road to the uplink's own table (10030 mark road 2 use <table>). Tables: {}.",
            tables.join(", ")
        )));
        how.push(Node::link("Road rules", Action::open("road-rules")));
    }
    how.push(Node::link("Health checks", Action::open("health-checks")));
    Node::column(vec![
        Node::card(now),
        Node::card(how),
        Node::card(vec![Node::link("The uplink itself", Action::open("uplink")), Node::link("The road map", Action::open("road-map"))]),
    ])
}

/// The shared road in words: its next routers, and each one whose link is
/// down, with whether new conversations skip it (NET-20).
fn shared_road(road: &SharedRoad, seen: &Seen) -> Vec<Node<Action>> {
    let parts: Vec<String> = road.hops.iter().map(|h| format!("{} via {} (weight {})", h.interface, h.gateway, h.weight)).collect();
    let mut lines = vec![Node::body(format!("Shared, conversation by conversation: {}.", parts.join(", ")))];
    let down = seen.uplinks.iter().filter(|u| u.link_down() && road.hops.iter().any(|h| h.interface == u.interface));
    for u in down {
        let says = if seen.ignore_linkdown == Some(1) {
            format!("{}'s link is down: new conversations skip it until it comes back.", u.interface)
        } else {
            format!(
                "{}'s link is down, but new conversations still go to it: the kernel's setting that skips it (ignore_routes_with_linkdown) is off. Apply sharing again to turn it on.",
                u.interface
            )
        };
        lines.push(Node::row(vec![Node::badge("link down", Status::Warning), Node::body(says)]));
    }
    lines
}

/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(LoadBalancing).way(route_metric::RouteMetric).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::on_the_board(concept());
        assert!(matches!(on_board("possible_uplinks"), Some(Reading::Count(n)) if n >= 1));
        assert_eq!(on_board("uplinks_with_road"), Some(Reading::Count(1)));
        assert!(matches!(on_board("road_in_use"), Some(Reading::State { good: Some(true), .. })));
    }

    #[test]
    fn lists_nobody_could_read_are_not_known() {
        assert!(metrics(&Seen::default()).iter().all(|m| matches!(m.reading, Reading::Unknown(_))));
    }

    fn seen() -> Seen {
        let uplink = |interface: &str, kind: &str, gateway: Option<&str>| UplinkNow {
            interface: interface.into(),
            kind: kind.into(),
            state: "connected".into(),
            gateway: gateway.map(String::from),
            ..UplinkNow::default()
        };
        Seen {
            uplinks: vec![uplink("wlx020000000a90", "Wi-Fi", Some("192.168.8.1")), uplink("end0", "cable", None)],
            devices_read: true,
            routes_read: true,
            health_read: true,
            ..Seen::default()
        }
    }

    fn settings(lines: &str, share: bool) -> Settings {
        Settings { uplinks: lines.lines().filter_map(|l| parse_member(l).ok()).collect(), share, ..Settings::default() }
    }

    fn says(s: &Settings) -> String {
        check(s, &seen()).iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn an_uplink_line_reads_its_interface_and_weight() {
        assert_eq!(parse_member("end0 weight 3").map(|m| (m.interface.to_string(), m.weight)), Ok(("end0".into(), 3)));
        assert_eq!(parse_member("end0").map(|m| m.weight), Ok(1));
        assert!(parse_member("end0 weight 0").is_err() && parse_member("end0 weight 257").is_err());
        assert!(parse_member("../x").is_err() && parse_member("end0 cost 3").is_err());
    }

    #[test]
    fn the_cost_grows_down_the_list() {
        let s = Settings::default();
        assert_eq!((cost(&s, 0), cost(&s, 1), cost(&s, 2)), (100, 200, 300));
    }

    #[test]
    fn unknown_or_doubled_uplinks_are_refused() {
        assert!(says(&settings("eth9", false))
            .contains("eth9 is not a cable port or Wi-Fi client NetworkManager knows; the ones it knows: wlx020000000a90, end0"));
        assert!(says(&settings("end0\nend0", false)).contains("listed twice"));
        assert_eq!(says(&settings("wlx020000000a90\nend0", false)), "");
    }

    #[test]
    fn sharing_needs_two_uplinks_that_work_now() {
        assert!(says(&settings("wlx020000000a90\nend0", true)).contains("at least two uplinks"));
    }

    #[test]
    fn unread_device_lists_routes_and_health_results_are_not_known_never_none() {
        let unread = Seen { uplinks: seen().uplinks, ..Seen::default() };
        assert!(says(&settings("wlx020000000a90", false)).is_empty());
        let s = settings("wlx020000000a90\nend0", false);
        let said = check(&s, &unread).iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ");
        assert!(said.contains("device list could not be read") && !said.contains("the ones it knows: none"), "{said}");
        let text = page(&s, &unread).labels().join("\n");
        assert!(text.contains("not known (the results could not be read)") && !text.contains("no check bound to it"), "{text}");
        assert!(text.contains("end0 uses table 202"), "each uplink's table is named for road rules: {text}");
    }

    #[test]
    fn the_shared_road_must_cost_less_than_the_first_uplink() {
        let mut s = settings("wlx020000000a90\nend0", true);
        s.tuning.set(&SHARED_COST, 150);
        assert!(says(&s).contains("must cost less than the first uplink"));
    }
}
