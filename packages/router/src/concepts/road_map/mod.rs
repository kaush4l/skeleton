//! The road map job: for each destination, which way out a packet goes.
//!
//! In plain words: when a device sends something to an address, the router
//! looks at its road map. Each road says "to these addresses, go via this
//! next router, out through this connection". The road to "everywhere else"
//! (the default road) usually leads to the internet. If two roads fit, the
//! more exact one wins; if they are equally exact, the one with the lower
//! cost wins. There can be several road maps (tables); the road rules
//! (policy routing, not built yet) choose which map a packet uses.
//!
//! This file is the **job**: settings (the roads the owner added), form,
//! checks and page (every table, with plain column names and the expert
//! names beside them). One way does it today, [`iproute2`]: `ip route`.
//! (A later way: NetworkManager profile routes, which survive a restart.)
//!
//! Expert terms: routing tables (main = 254, local = 255, default = 253, and
//! numbered ones), routes with destination prefix, gateway (next hop),
//! output interface, metric and protocol; longest-prefix match (RFC 1812).

pub mod iproute2;

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Node, Parameter, Problem, Status, Tuning};

use crate::net::{is_interface_name, Cidr};
use crate::programs::ip::Route;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "road-map",
    title: "Road map",
    expert: "Routing tables and static routes (ip route; RFC 1812 forwarding)",
    summary: "For each destination, which way out a packet goes.",
    parameters: &[MOST_ROADS, ROWS_SHOWN],
    guide: include_str!("../../../../../docs/manual/road-map.md"),
    source: file!(),
};

pub const MOST_ROADS: Parameter = Parameter {
    key: "most_roads",
    label: "Most roads you can add",
    help: "How many roads the list of added roads may hold.",
    unit: "roads",
    default: 64,
    min: 1,
    max: 1_024,
};

pub const ROWS_SHOWN: Parameter = Parameter {
    key: "rows_shown",
    label: "Roads shown per table",
    help: "A router with a very large table (a full internet table) would make the page huge; show at most this many roads per table.",
    unit: "roads",
    default: 200,
    min: 10,
    max: 5_000,
};

pub struct RoadMap;

/// What the owner wants. Stored as `road-map.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The roads the owner added (static routes, marked `proto static` on
    /// the machine). Roads the kernel, DHCP or a VPN made are shown, never
    /// owned.
    pub roads: Vec<Road>,
    /// May a road replace the road to the internet (the default route in
    /// the main table)? Off unless the owner says so.
    pub may_change_internet_road: bool,
    #[serde(default)]
    pub tuning: Tuning,
}

/// One road the owner added.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Road {
    /// "default", or an address range like `10.20.0.0/24`.
    pub to: String,
    /// The next router, if any.
    pub via: Option<String>,
    /// The connection to leave through, if any.
    pub out: Option<String>,
    /// Lower wins between equal roads (metric). 0 when not given.
    pub cost: u32,
    /// "main", or a table number from 1 to 252.
    pub table: String,
}

impl Road {
    /// What makes a road the same road to the kernel: where to, which table,
    /// which cost.
    pub fn same_place(&self, other: &Road) -> bool {
        self.to == other.to && self.table == other.table && self.cost == other.cost
    }

    pub fn is_ipv6(&self) -> bool {
        self.to.contains(':') || self.via.as_deref().is_some_and(|v| v.contains(':'))
    }

    /// As the owner writes it: `10.20.0.0/24 via 10.77.0.5 out br-wick cost 10 table main`.
    pub fn line(&self) -> String {
        let mut words = vec![self.to.clone()];
        if let Some(via) = &self.via {
            words.extend(["via".into(), via.clone()]);
        }
        if let Some(out) = &self.out {
            words.extend(["out".into(), out.clone()]);
        }
        if self.cost != 0 {
            words.extend(["cost".into(), self.cost.to_string()]);
        }
        if self.table != "main" {
            words.extend(["table".into(), self.table.clone()]);
        }
        words.join(" ")
    }
}

/// What the machine is doing: every road in every table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub routes: Vec<Route>,
    pub source: String,
    pub notes: Vec<String>,
}

impl Seen {
    /// Is there a road exactly like this one?
    pub fn has(&self, road: &Road) -> bool {
        self.routes.iter().any(|r| as_road(r).is_some_and(|seen| seen == *road))
    }

    /// The road at the same place (destination, table, cost), if any.
    pub fn at_same_place(&self, road: &Road) -> Option<&Route> {
        self.routes.iter().find(|r| as_road(r).is_some_and(|seen| seen.same_place(road)))
    }
}

/// A route as a road (only main and numbered tables, unicast).
pub fn as_road(route: &Route) -> Option<Road> {
    if route.kind() != "unicast" {
        return None;
    }
    let to =
        if route.dst == "default" || route.dst == "0.0.0.0/0" || route.dst == "::/0" { "default".to_string() } else { route.dst.clone() };
    Some(Road { to, via: route.gateway.clone(), out: route.dev.clone(), cost: route.metric.unwrap_or(0), table: route.table().to_string() })
}

impl Job for RoadMap {
    type Settings = Settings;
    type Seen = Seen;

    fn about(&self) -> wick_core::About {
        ABOUT
    }

    fn page(&self, settings: &Settings, seen: &Seen) -> Node<Action> {
        page(settings, seen)
    }

    fn fields(&self, s: &Settings) -> Vec<Field> {
        let most = usize::try_from(s.tuning.get(&MOST_ROADS)).unwrap_or(0);
        let lines: Vec<String> = s.roads.iter().map(Road::line).collect();
        let mut fields = vec![
            Field::new(
                "roads",
                "Roads you added",
                "static routes: <to> [via <gateway>] [out <interface>] [cost <metric>] [table <id>]",
                "One road per line. Where it goes, then (if needed) via which next router, out through which connection, its cost and its table. The expert words dev and metric work too.",
                FieldKind::Lines { example: "10.20.0.0/24 via 10.77.0.5 out br-wick cost 10".into(), max_lines: most },
                lines.join("\n"),
            ),
            Field::new(
                "may_change_internet_road",
                "Allow changing the road to the internet",
                "replace the default route in the main table",
                "Off keeps the road to the internet (the default road the uplink made) safe from a typo. Turn it on only if you mean to change it.",
                FieldKind::Toggle,
                if s.may_change_internet_road { "on" } else { "off" },
            )
            .advanced(),
        ];
        fields.extend(s.tuning.fields(ABOUT.parameters));
        fields
    }

    fn take(&self, s: &mut Settings, changes: &Changes) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(lines) = changes.get("roads") {
            s.roads.clear();
            for (number, line) in lines.lines().enumerate() {
                match parse_road(line) {
                    Ok(road) => s.roads.push(road),
                    Err(why) => problems.push(Problem::about("roads", format!("Line {}: {why}", number + 1))),
                }
            }
        }
        if let Some(on) = changes.get("may_change_internet_road") {
            s.may_change_internet_road = on == "on";
        }
        s.tuning.apply(changes, ABOUT.parameters);
        problems
    }

    fn check(&self, settings: &Settings, seen: &Seen) -> Vec<Problem> {
        check(settings, seen)
    }

    fn check_file(&self, settings: &Settings) -> Vec<Problem> {
        settings.tuning.check(ABOUT.parameters)
    }
}

/// Read one line the owner typed. Plain words (`out`, `cost`) and expert
/// words (`dev`, `metric`) both work.
pub fn parse_road(line: &str) -> Result<Road, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let Some((to, rest)) = words.split_first() else { return Err("the line is empty.".into()) };
    let to = if *to == "default" {
        "default".to_string()
    } else {
        let cidr = Cidr::parse(to).ok_or_else(|| format!("\"{to}\" is not an address range like 10.20.0.0/24, or default."))?;
        if !cidr.is_network() {
            return Err(format!("{to} has bits set after the prefix; did you mean the range it belongs to?"));
        }
        cidr.to_string()
    };
    let mut road = Road { to, via: None, out: None, cost: 0, table: "main".into() };
    let mut rest = rest.iter();
    while let Some(word) = rest.next() {
        let value = rest.next().ok_or_else(|| format!("\"{word}\" needs a value after it."))?;
        match *word {
            "via" => road.via = Some(value.parse::<IpAddr>().map_err(|_| format!("\"{value}\" is not an address."))?.to_string()),
            "out" | "dev" => {
                if !is_interface_name(value) {
                    return Err(format!("\"{value}\" is not a connection (interface) name."));
                }
                road.out = Some(value.to_string());
            }
            "cost" | "metric" => road.cost = value.parse().map_err(|_| format!("\"{value}\" is not a whole number."))?,
            "table" => road.table = parse_table(value)?,
            other => return Err(format!("\"{other}\" is not a word a road understands (via, out, cost, table).")),
        }
    }
    if road.via.is_none() && road.out.is_none() {
        return Err("a road needs a next router (via) or a connection (out), or both.".into());
    }
    Ok(road)
}

/// "main", or a number from 1 to 252. The local (255) and default (253)
/// tables belong to the kernel.
fn parse_table(value: &str) -> Result<String, String> {
    if value == "main" || value == "254" {
        return Ok("main".into());
    }
    match value.parse::<u32>() {
        Ok(n) if (1..=252).contains(&n) => Ok(n.to_string()),
        _ => Err(format!("table \"{value}\" must be main or a number from 1 to 252.")),
    }
}

fn check(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (index, road) in s.roads.iter().enumerate() {
        let name = road.line();
        if s.roads[..index].iter().any(|other| other.same_place(road)) {
            problems.push(Problem::about(
                "roads",
                format!("Two roads go to {} in table {} with cost {}; keep one.", road.to, road.table, road.cost),
            ));
        }
        if let Some(via) = &road.via {
            if road.to != "default" && via.contains(':') != road.to.contains(':') {
                problems
                    .push(Problem::about("roads", format!("{name}: the next router and the destination must both be IPv4 or both IPv6.")));
            } else if !reachable(via, road.out.as_deref(), seen) {
                problems.push(Problem::about(
                    "roads",
                    format!(
                        "{name}: the next router {via} is not on any network this router is connected to{}.",
                        road.out.as_ref().map(|o| format!(" through {o}")).unwrap_or_default()
                    ),
                ));
            }
        }
        if road.to == "default" && road.table == "main" && !s.may_change_internet_road {
            problems.push(Problem::about(
                "roads",
                format!(
                    "{name} would change the road to the internet. Turn on \"Allow changing the road to the internet\" if you mean it."
                ),
            ));
        }
        if let Some(other) = seen.at_same_place(road) {
            // Roads the owner adds carry `proto static`; any other maker
            // (kernel, dhcp, a VPN) owns its road.
            let made_by = other.protocol.clone().unwrap_or_else(|| "boot".into());
            if made_by != "static" && !(road.to == "default" && s.may_change_internet_road) {
                problems.push(Problem::about("roads", format!("There is already a road to {} in table {} with cost {}, made by {made_by}; replacing it could cut a connection. Use another cost.", road.to, road.table, road.cost)));
            }
        }
    }
    problems
}

/// Is `via` inside a network the router is directly connected to (a road in
/// the main table with no next router), through `out` when given?
fn reachable(via: &str, out: Option<&str>, seen: &Seen) -> bool {
    let Ok(address) = via.parse::<IpAddr>() else { return false };
    seen.routes.iter().filter(|r| r.table() == "main" && r.gateway.is_none() && r.kind() == "unicast").any(|r| {
        let connected = Cidr::parse(&r.dst).is_some_and(|c| c.contains(address));
        connected && out.is_none_or(|o| r.dev.as_deref() == Some(o))
    })
}

fn page(s: &Settings, seen: &Seen) -> Node<Action> {
    let limit = usize::try_from(s.tuning.get(&ROWS_SHOWN)).unwrap_or(0);
    let mut tables: Vec<&str> = Vec::new();
    for route in &seen.routes {
        if !tables.contains(&route.table()) {
            tables.push(route.table());
        }
    }
    tables.sort_by_key(|t| match *t {
        "main" => 0,
        "local" => 2,
        _ => 1,
    });
    let mut children = Vec::new();
    for table in tables {
        let routes: Vec<&Route> = seen.routes.iter().filter(|r| r.table() == table).collect();
        let mut card = vec![Node::heading(format!("Table {table}")), Node::muted(table_says(table))];
        let rows = routes.iter().take(limit).map(|r| row(r, s)).collect();
        let columns = vec![
            ColumnName::new("to", "destination"),
            ColumnName::new("via", "gateway"),
            ColumnName::new("out through", "interface"),
            ColumnName::new("cost", "metric"),
            ColumnName::new("made by", "protocol"),
            ColumnName::new("kind", "type"),
        ];
        card.push(Node::Table { columns, rows });
        if routes.len() > limit {
            card.push(Node::muted(format!(
                "{} more roads in this table are not shown (see the parameter \"Roads shown per table\").",
                routes.len() - limit
            )));
        }
        children.push(Node::card(card));
    }
    let mut footer = vec![Node::muted(format!("Read from: {}.", seen.source))];
    for note in &seen.notes {
        footer.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    footer.push(Node::muted("Which table a packet uses is decided by the road rules (policy routing), which are not built yet."));
    children.push(Node::card(footer));
    Node::column(children)
}

fn row(route: &Route, s: &Settings) -> Vec<Node<Action>> {
    let to = if route.dst == "default" { "everywhere else (default)".to_string() } else { route.dst.clone() };
    let mut to_cell = vec![Node::body(to)];
    if route.dst == "default" && route.table() == "main" {
        to_cell.push(Node::badge("road to the internet", Status::Neutral));
    }
    if as_road(route).is_some_and(|road| s.roads.contains(&road)) {
        to_cell.push(Node::badge("you added this", Status::Ok));
    }
    if route.flags.iter().any(|f| f == "linkdown") {
        to_cell.push(Node::badge("link down", Status::Warning));
    }
    vec![
        Node::row(to_cell),
        Node::body(route.gateway.clone().unwrap_or_else(|| "-".into())),
        Node::body(route.dev.clone().unwrap_or_else(|| "-".into())),
        Node::body(route.metric.map_or("-".into(), |m| m.to_string())),
        Node::body(route.protocol.clone().unwrap_or_else(|| "boot".into())),
        Node::muted(route.kind().to_string()),
    ]
}

fn table_says(table: &str) -> &'static str {
    match table {
        "main" => "The map every packet uses unless a road rule says otherwise.",
        "local" => "The router's own addresses. The kernel keeps this table; nobody edits it.",
        "default" => "The last map the kernel tries; usually empty.",
        _ => "A map a program or a road rule made for some packets (a VPN often has one).",
    }
}

/// The concept: this job with its ways.
pub fn concept() -> crate::concept::Concept {
    crate::concept::Concept::new(RoadMap, vec![Box::new(iproute2::Iproute2)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::{fixture, ip};

    fn seen() -> Seen {
        let mut routes = ip::parse_routes(&fixture("ip-route-all.json")).unwrap_or_default();
        routes.extend(ip::parse_routes(&fixture("ip6-route-all.json")).unwrap_or_default());
        Seen { routes, source: "test".into(), notes: vec![] }
    }

    fn says(roads: &str, allow_internet: bool) -> String {
        let s = Settings {
            roads: roads.lines().filter_map(|l| parse_road(l).ok()).collect(),
            may_change_internet_road: allow_internet,
            ..Settings::default()
        };
        check(&s, &seen()).iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn a_road_line_reads_in_plain_or_expert_words() {
        let plain = parse_road("10.20.0.0/24 via 10.77.0.5 out br-wick cost 10");
        let expert = parse_road("10.20.0.0/24 via 10.77.0.5 dev br-wick metric 10 table main");
        assert_eq!(plain, expert);
        assert_eq!(plain.map(|r| r.line()), Ok("10.20.0.0/24 via 10.77.0.5 out br-wick cost 10".to_string()));
    }

    #[test]
    fn a_badly_written_road_says_what_is_wrong() {
        assert!(parse_road("10.20.0.5/24 via 10.77.0.5").is_err_and(|e| e.contains("bits set after the prefix")));
        assert!(parse_road("10.20.0.0/24").is_err_and(|e| e.contains("needs a next router")));
        assert!(parse_road("10.20.0.0/24 via 10.77.0.5 table local").is_err_and(|e| e.contains("main or a number")));
        assert!(parse_road("10.20.0.0/24 via 10.77.0.5 out -x").is_err());
        assert!(parse_road("10.20.0.0/24 via 10.77.0.5 onlink yes").is_err_and(|e| e.contains("not a word a road understands")));
    }

    #[test]
    fn a_next_router_must_be_on_a_connected_network() {
        assert_eq!(says("10.20.0.0/24 via 10.77.0.5", false), "");
        assert!(says("10.20.0.0/24 via 10.99.0.5", false).contains("not on any network"));
        assert!(says("10.20.0.0/24 via 10.77.0.5 out wlx020000000a90", false).contains("through wlx020000000a90"));
    }

    #[test]
    fn the_road_to_the_internet_is_safe_unless_explicitly_allowed() {
        assert!(says("default via 10.77.0.5", false).contains("would change the road to the internet"));
        assert_eq!(says("default via 10.77.0.5 cost 50", true), "");
    }

    #[test]
    fn a_road_the_kernel_made_cannot_be_replaced() {
        assert!(says("10.77.0.0/24 via 10.77.0.5 cost 425", false).contains("made by kernel"));
        assert_eq!(says("10.77.0.0/24 via 10.77.0.5 cost 50", false), "", "another cost is another road");
    }

    #[test]
    fn the_page_has_one_table_per_routing_table_with_both_names() {
        let text = page(&Settings::default(), &seen()).labels().join("\n");
        for expected in ["Table main", "Table local", "Table 52", "to", "out through", "cost", "road to the internet", "link down"] {
            assert!(text.contains(expected), "{expected}");
        }
        let main = text.find("Table main").unwrap_or(usize::MAX);
        let local = text.find("Table local").unwrap_or(0);
        assert!(main < local, "main comes first, local last");
    }
}
