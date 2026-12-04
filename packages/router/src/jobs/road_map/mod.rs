//! The road map job: for each destination, which way out a packet goes.
//!
//! In plain words: when a device sends something to an address, the router
//! looks at its road map. Each road says "to these addresses, go via this
//! next router, out through this connection". The road to "everywhere else"
//! (the default road) usually leads to the internet. If two roads fit, the
//! more exact one wins; if they are equally exact, the one with the lower
//! cost wins. There can be several road maps (tables); the road rules
//! (policy routing, its own job) choose which map a packet uses.
//!
//! This file is the **job**: settings (the roads the owner added), form,
//! checks and page (every table, with plain column names and the expert
//! names beside them). One way does it today, [`iproute2`]: `ip route`.
//! (A later way: NetworkManager profile routes, which survive a restart.)
//!
//! Expert terms: routing tables (main = 254, local = 255, default = 253, and
//! numbered ones), routes with destination prefix, gateway (next hop),
//! output interface, metric and protocol; longest-prefix match (RFC 1812).
//!
//! Destinations are compared as prefixes, never as text: `default`,
//! `0.0.0.0/0` and `0/0`-like spellings are one road (IPv6: `::/0`), and a
//! road wider than a /8 (IPv4) or a /16 (IPv6) counts as a road to the
//! internet too (two halves, `0.0.0.0/1` and `128.0.0.0/1`, take over the
//! default road without touching it). Changing any of these in the main
//! table needs the owner's explicit switch.

pub mod iproute2;

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use wick_core::{Action, Changes, ColumnName, Field, FieldKind, Job, Metric, Node, Parameter, Problem, Reading, Status, Tuning};

use crate::net::{is_interface_name, Cidr};
use crate::programs::ip::Route;

pub const ABOUT: wick_core::About = wick_core::About {
    id: "road-map",
    title: "Road map",
    expert: "Routing tables and static routes (ip route; RFC 1812 forwarding)",
    summary: "For each destination, which way out a packet goes.",
    parameters: &[MOST_ROADS, ROWS_SHOWN],
    guide: if cfg!(feature = "guides") { include_str!("../../../../../docs/manual/road-map.md") } else { "" },
    source: file!(),
    wickd: wick_core::FromWickd {
        at_restart: wick_core::AtRestart::PlannedAgain { why: "roads added with ip route live in the kernel", watched: false },
        ..wick_core::FromWickd::NOTHING
    },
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

/// The table numbers an owner may put roads in: 1 to 252. 253 (default),
/// 254 (main, spelt "main") and 255 (local) belong to the kernel.
const OWNER_TABLES: std::ops::RangeInclusive<u32> = 1..=252;

/// A road at least this wide (a shorter prefix) reaches most of the
/// internet, so it counts as a road to the internet: more than one /8 of
/// IPv4 addresses (16 million), or more than one /16 of IPv6.
const WIDEST_IPV4: u8 = 8;
const WIDEST_IPV6: u8 = 16;

/// Destinations no road may lead to: this machine itself (loopback),
/// link-local addresses (never routed), group addresses (multicast) and the
/// limited broadcast address.
const NOT_DESTINATIONS: &[(&str, &str)] = &[
    ("127.0.0.0/8", "this machine itself (loopback)"),
    ("::1/128", "this machine itself (loopback)"),
    ("169.254.0.0/16", "link-local addresses, which are never routed"),
    ("fe80::/10", "link-local addresses, which are never routed"),
    ("224.0.0.0/4", "group (multicast) addresses"),
    ("ff00::/8", "group (multicast) addresses"),
    ("255.255.255.255/32", "the broadcast address"),
];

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
    /// An address range in its one written form, `10.20.0.0/24`; the road
    /// to everywhere else is `0.0.0.0/0` (IPv6: `::/0`), shown as "default".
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
        self.to.contains(':')
    }

    /// The destination as a prefix.
    pub fn prefix(&self) -> Option<Cidr> {
        Cidr::parse(&self.to)
    }

    /// The road to everywhere else (prefix length 0).
    pub fn is_default(&self) -> bool {
        self.prefix().is_some_and(|p| p.prefix == 0)
    }

    /// Wide enough to take over the road to the internet (see the header).
    pub fn reaches_the_internet(&self) -> bool {
        self.prefix().is_some_and(|p| p.prefix < if self.is_ipv6() { WIDEST_IPV6 } else { WIDEST_IPV4 })
    }

    /// As the owner writes it: `10.20.0.0/24 via 10.77.0.5 out br-wick cost 10 table main`.
    pub fn line(&self) -> String {
        let to = if self.is_default() { "default".to_string() } else { self.to.clone() };
        let mut words = vec![to];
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
    /// The IPv4 and IPv6 route lists were read (each may fail alone).
    pub read_v4: bool,
    pub read_v6: bool,
    pub source: String,
    pub notes: Vec<String>,
}

impl Seen {
    /// Is there a road like this one, as the owner typed it? The kernel
    /// always names a road's connection, so a road typed without `out`
    /// matches whatever connection the kernel chose for it.
    pub fn has(&self, road: &Road) -> bool {
        self.routes.iter().filter_map(as_road).any(|seen| {
            let out = if road.out.is_some() { seen.out } else { None };
            Road { out, ..seen } == *road
        })
    }

    /// The road at the same place (destination, table, cost), if any.
    pub fn at_same_place(&self, road: &Road) -> Option<&Route> {
        self.routes.iter().find(|r| as_road(r).is_some_and(|seen| seen.same_place(road)))
    }
}

/// A route as a road (unicast only), with its destination in the one
/// written form roads use.
pub fn as_road(route: &Route) -> Option<Road> {
    if route.kind() != "unicast" {
        return None;
    }
    let to = destination(&route.dst, route.ipv6)?;
    Some(Road { to, via: route.gateway.clone(), out: route.dev.clone(), cost: route.metric.unwrap_or(0), table: route.table().to_string() })
}

/// A destination in its one written form: `default` becomes `0.0.0.0/0`
/// (or `::/0`), a bare address gets its /32 (or /128), and a prefix is
/// written the way [`Cidr`] writes it.
fn destination(text: &str, ipv6: bool) -> Option<String> {
    if text == "default" {
        return Some(if ipv6 { "::/0" } else { "0.0.0.0/0" }.to_string());
    }
    Cidr::parse(text).map(|c| c.to_string())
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
                FieldKind::Lines { example: format!("10.20.0.0/24 via 10.77.0.5 out {} cost 10", crate::networks::MAIN.bridge), max_lines: most },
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
        match changes.lines("roads", parse_road) {
            Some(Ok(list)) => s.roads = list,
            Some(Err(bad)) => problems.extend(bad),
            None => {}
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
        let mut problems = settings.tuning.check(ABOUT.parameters);
        // A road is kept as words; a hand-edited file must still say exactly
        // what the form would accept, through the same reader, so a bad
        // interface name or range never reaches a command line.
        for road in &settings.roads {
            match parse_road(&road.line()) {
                Ok(read) if read == *road => {}
                Ok(_) => problems
                    .push(Problem::about("roads", format!("{}: not written in its one form; type it on the form again.", road.line()))),
                Err(why) => problems.push(Problem::about("roads", format!("{}: {why}", road.line()))),
            }
        }
        problems
    }

    fn metrics(&self, _settings: &Settings, seen: &Seen) -> Vec<Metric> {
        metrics(seen)
    }
}

/// The numbers the road map measures now: how many roads there are, how
/// many lead to the internet, and how many road maps hold them. When a
/// route list could not be read, its numbers are not known.
fn metrics(seen: &Seen) -> Vec<Metric> {
    let unread = match (seen.read_v4, seen.read_v6) {
        (true, true) => None,
        (false, true) => Some("the IPv4 roads could not be read"),
        (true, false) => Some("the IPv6 roads could not be read"),
        (false, false) => Some("the roads could not be read"),
    };
    let count = |n: usize| match unread {
        None => Reading::Count(u64::try_from(n).unwrap_or(u64::MAX)),
        Some(why) => Reading::Unknown(why.to_string()),
    };
    let mut tables: Vec<&str> = seen.routes.iter().map(Route::table).collect();
    tables.sort_unstable();
    tables.dedup();
    vec![
        Metric::new("roads", "Roads", "routes (IPv4 and IPv6, every table)", count(seen.routes.len())),
        Metric::new(
            "roads_out",
            "Roads to the internet",
            "default routes in the main table",
            count(seen.routes.iter().filter(|r| r.is_internet_road()).count()),
        ),
        Metric::new("road_maps", "Road maps in use", "routing tables with routes", count(tables.len())),
    ]
}

/// Read one line the owner typed. Plain words (`out`, `cost`) and expert
/// words (`dev`, `metric`) both work.
pub fn parse_road(line: &str) -> Result<Road, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let Some((to, rest)) = words.split_first() else { return Err("the line is empty.".into()) };
    let to_word = *to;
    let mut road = Road { to: String::new(), via: None, out: None, cost: 0, table: "main".into() };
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
    // "default" is IPv6 when the next router is; anything else says its
    // family itself.
    let ipv6 = road.via.as_deref().is_some_and(|v| v.contains(':'));
    road.to = if to_word == "default" {
        destination("default", ipv6).unwrap_or_default()
    } else {
        let cidr = Cidr::parse(to_word).ok_or_else(|| format!("\"{to_word}\" is not an address range like 10.20.0.0/24, or default."))?;
        if !cidr.is_network() {
            return Err(format!("{to_word} has bits set after the prefix; did you mean the range it belongs to?"));
        }
        cidr.to_string()
    };
    Ok(road)
}

/// "main", or a number from 1 to 252. The local (255) and default (253)
/// tables belong to the kernel.
fn parse_table(value: &str) -> Result<String, String> {
    if value == "main" || value == "254" {
        return Ok("main".into());
    }
    match value.parse::<u32>() {
        Ok(n) if OWNER_TABLES.contains(&n) && n.to_string() == value => Ok(n.to_string()),
        _ => Err(format!("table \"{value}\" must be main or a number from 1 to 252.")),
    }
}

fn check(s: &Settings, seen: &Seen) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (index, road) in s.roads.iter().enumerate() {
        let problem = |says: String| Problem::about("roads", says);
        let name = road.line();
        if s.roads[..index].iter().any(|other| other.same_place(road)) {
            problems.push(problem(format!("Two roads go to {} in table {} with cost {}; keep one.", road.to, road.table, road.cost)));
        }
        problems.extend(check_destination(road, seen).map(|why| problem(format!("{name}: {why}"))));
        if let Some(via) = &road.via {
            if via.contains(':') != road.is_ipv6() {
                problems.push(problem(format!("{name}: the next router and the destination must both be IPv4 or both IPv6.")));
            } else if let Some(why) = check_next_router(via, road.out.as_deref(), seen) {
                problems.push(problem(format!("{name}: {why}")));
            }
        } else if let Some(out) = &road.out {
            if !knows_interface(out, seen) {
                problems.push(problem(format!("{name}: {out} is not a connection this router has.")));
            }
        }
        if road.table == "main" && road.reaches_the_internet() && !s.may_change_internet_road {
            problems.push(problem(format!(
                "{name} would change the road to the internet{}. Turn on \"Allow changing the road to the internet\" if you mean it.",
                if road.is_default() { "" } else { " (it covers so much of the internet that it takes over from the default road)" }
            )));
        }
        if road.table != "main" {
            let maker = |r: &Route| r.protocol.clone().unwrap_or_else(|| "boot".into());
            if let Some(owner) = seen.routes.iter().filter(|r| r.table() == road.table).map(maker).find(|p| p != "static") {
                problems.push(problem(format!(
                    "{name}: table {} belongs to another program (its roads are made by {owner}); choose a table of your own.",
                    road.table
                )));
            }
        }
        if let Some(other) = seen.at_same_place(road) {
            // Roads the owner adds carry `proto static`; any other maker
            // (kernel, dhcp, a VPN) owns its road.
            let made_by = other.protocol.clone().unwrap_or_else(|| "boot".into());
            if made_by != "static" && !(road.is_default() && s.may_change_internet_road) {
                problems.push(problem(format!("There is already a road to {} in table {} with cost {}, made by {made_by}; replacing it could cut a connection. Use another cost.", road.line(), road.table, road.cost)));
            }
        }
    }
    problems
}

/// Why a road may not lead to its destination, if it may not: a special
/// address range, one of the router's own addresses, or a network the
/// router reaches directly (a road there would pull that network's traffic
/// away).
fn check_destination(road: &Road, seen: &Seen) -> Option<String> {
    let to = road.prefix()?;
    for (range, what) in NOT_DESTINATIONS {
        if Cidr::parse(range).is_some_and(|special| special.contains(to.address)) {
            return Some(format!("{} is in {range}, {what}; no road may lead there.", road.to));
        }
    }
    let host = if to.address.is_ipv6() { 128 } else { 32 };
    let own = |r: &&Route| r.table() == "local" && r.kind() == "local" && Cidr::parse(&r.dst).is_some_and(|own| own.address == to.address);
    if to.prefix == host && seen.routes.iter().any(|r| own(&r)) {
        return Some(format!("{} is one of the router's own addresses.", road.to));
    }
    let inside = connected(seen).find(|(net, _)| net.prefix <= to.prefix && net.contains(to.address) && !road.is_default());
    inside.map(|(net, dev)| {
        format!(
            "{} is inside {net}, which the router reaches directly through {dev}; a road there would pull that network's traffic away.",
            road.to
        )
    })
}

/// Why a next router cannot be used, if it cannot: not on a connected
/// network (through `out`, when given), the router itself, the network's
/// first or last address, or a special address. A link-local next router
/// (`fe80::1`) needs `out`, and is then reached on that connection.
fn check_next_router(via: &str, out: Option<&str>, seen: &Seen) -> Option<String> {
    let Ok(address) = via.parse::<IpAddr>() else { return Some(format!("{via} is not an address.")) };
    if address.is_unspecified() || address.is_loopback() || address.is_multicast() {
        return Some(format!("the next router {via} is not a single other machine."));
    }
    if let Some(out) = out {
        if !knows_interface(out, seen) {
            return Some(format!("{out} is not a connection this router has."));
        }
    }
    if seen
        .routes
        .iter()
        .any(|r| r.table() == "local" && r.kind() == "local" && Cidr::parse(&r.dst).is_some_and(|own| own.address == address))
    {
        return Some(format!("the next router {via} is this router itself."));
    }
    let link_local = Cidr::parse(if address.is_ipv6() { "fe80::/10" } else { "169.254.0.0/16" }).is_some_and(|ll| ll.contains(address));
    if link_local {
        return match out {
            Some(_) => None,
            None => Some(format!("the next router {via} is a link-local address, so the road needs a connection (out).")),
        };
    }
    let on = connected(seen).find(|(net, dev)| net.contains(address) && out.is_none_or(|o| o == *dev));
    match on {
        None => Some(format!(
            "the next router {via} is not on any network this router is connected to{}.",
            out.map(|o| format!(" through {o}")).unwrap_or_default()
        )),
        Some((net, _)) => match net.ipv4_bounds() {
            Some((first, last)) if [first, last].contains(&ipv4_number(address)) && net.prefix < 31 => {
                Some(format!("the next router {via} is the first or last address of {net}, not a machine on it."))
            }
            _ => None,
        },
    }
}

fn ipv4_number(address: IpAddr) -> u32 {
    match address {
        IpAddr::V4(a) => u32::from(a),
        IpAddr::V6(_) => 0,
    }
}

/// The networks the router reaches directly: main-table roads with no next
/// router, and the connection each goes out through.
fn connected(seen: &Seen) -> impl Iterator<Item = (Cidr, &str)> {
    seen.routes
        .iter()
        .filter(|r| r.table() == "main" && r.gateway.is_none() && r.kind() == "unicast" && r.dst != "default")
        .filter_map(|r| Some((Cidr::parse(&r.dst)?, r.dev.as_deref()?)))
}

/// A connection the router has: some road goes out through it.
fn knows_interface(name: &str, seen: &Seen) -> bool {
    seen.routes.iter().any(|r| r.dev.as_deref() == Some(name))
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
    let mut children = vec![Node::anchor("table")];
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
    let mut footer = vec![
        Node::anchor("routes"),
        Node::body(
            "The roads you add are the \"Roads you added\" setting below; in the tables above they are the ones made by \"static\".",
        ),
        Node::muted(format!("Read from: {}.", seen.source)),
    ];
    for note in &seen.notes {
        footer.push(Node::row(vec![Node::badge("could not read", Status::Warning), Node::body(note.clone())]));
    }
    footer.push(Node::muted("Which table a packet uses is decided by the road rules (policy routing)."));
    footer.push(Node::link("The road rules", Action::open("road-rules")));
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
    crate::concept::Concept::new(RoadMap).way(iproute2::Iproute2).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_come_from_the_recorded_board() {
        let on_board = crate::simulated::test_board::on_the_board(concept());
        assert!(matches!(on_board("roads"), Some(Reading::Count(n)) if n > 5));
        assert!(matches!(on_board("roads_out"), Some(Reading::Count(n)) if n >= 1));
        assert!(matches!(on_board("road_maps"), Some(Reading::Count(n)) if n >= 2), "main and local at least");
    }

    #[test]
    fn roads_nobody_could_read_are_not_known() {
        let metrics = metrics(&Seen { read_v4: true, ..Seen::default() });
        assert!(metrics.iter().all(|m| matches!(&m.reading, Reading::Unknown(why) if why.contains("IPv6"))));
    }
    use crate::programs::{fixture, ip};

    fn seen() -> Seen {
        let mut routes = ip::parse_routes(&fixture("ip4-route-all.json"), false).unwrap_or_default();
        routes.extend(ip::parse_routes(&fixture("ip6-route-all.json"), true).unwrap_or_default());
        Seen { routes, read_v4: true, read_v6: true, source: "test".into(), notes: vec![] }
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
    fn a_hand_edited_road_with_a_bad_connection_name_is_refused() {
        let good = parse_road("10.20.0.0/24 via 10.77.0.9").unwrap_or_else(|e| panic!("{e}"));
        let settings = Settings { roads: vec![good.clone()], ..Settings::default() };
        assert!(RoadMap.check_file(&settings).is_empty());
        let bad = Road { out: Some("-x".into()), ..good.clone() };
        assert!(!RoadMap.check_file(&Settings { roads: vec![bad], ..Settings::default() }).is_empty());
        let odd = Road { to: "10.20.0.5/24".into(), ..good };
        assert!(!RoadMap.check_file(&Settings { roads: vec![odd], ..Settings::default() }).is_empty());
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
    fn every_spelling_of_the_default_road_is_the_same_road() {
        for spelling in [
            "default via 192.168.8.1 out wlx020000000a90 cost 100",
            "0.0.0.0/0 via 192.168.8.1 out wlx020000000a90 cost 100",
            "0.0.0.0/0 via 10.77.0.5",
            "0.0.0.0/0 via 10.77.0.5 cost 7",
            "0.0.0.0/1 via 10.77.0.5",
            "128.0.0.0/1 via 10.77.0.5",
            "64.0.0.0/2 via 10.77.0.5",
            "::/0 via fe80::1 out br-wick",
            "default via fe80::1 out br-wick",
        ] {
            assert!(says(spelling, false).contains("would change the road to the internet"), "{spelling}");
        }
        assert_eq!(parse_road("0.0.0.0/0 via 10.77.0.5").map(|r| r.line()), Ok("default via 10.77.0.5".to_string()));
        assert_eq!(parse_road("default via fe80::1 out br-wick").map(|r| r.to), Ok("::/0".to_string()));
    }

    #[test]
    fn the_dhcp_default_road_cannot_be_replaced_unless_the_owner_allows_it() {
        let said = says("0.0.0.0/0 via 192.168.8.1 out wlx020000000a90 cost 100", false);
        assert!(said.contains("made by dhcp"), "{said}");
    }

    #[test]
    fn a_road_the_kernel_made_cannot_be_replaced() {
        assert!(says("10.77.0.0/24 via 10.77.0.5 cost 425", false).contains("made by kernel"));
    }

    #[test]
    fn a_road_into_a_directly_connected_network_is_refused() {
        assert!(says("10.77.0.0/24 via 10.77.0.5 cost 50", false).contains("reaches directly through br-wick"));
        assert!(says("192.168.8.0/22 via 10.77.0.5", false).contains("reaches directly through wlx020000000a90"));
        assert!(says("10.77.0.128/25 via 10.77.0.5", false).contains("inside 10.77.0.0/24"));
    }

    #[test]
    fn special_destinations_and_the_routers_own_address_are_refused() {
        for (road, why) in [
            ("127.0.0.0/8 via 10.77.0.5", "loopback"),
            ("224.0.0.0/4 via 10.77.0.5", "multicast"),
            ("255.255.255.255/32 via 10.77.0.5", "broadcast"),
            ("fe80::/64 via fe80::1 out br-wick", "link-local"),
            ("10.77.0.1/32 via 10.77.0.5", "router's own addresses"),
        ] {
            assert!(says(road, false).contains(why), "{road}");
        }
    }

    #[test]
    fn a_next_router_must_be_another_machine_on_a_known_connection() {
        assert!(says("10.20.0.0/24 via 10.77.0.1", false).contains("this router itself"));
        assert!(says("10.20.0.0/24 via 10.77.0.0", false).contains("first or last address"));
        assert!(says("10.20.0.0/24 via 10.77.0.255", false).contains("first or last address"));
        assert!(says("10.20.0.0/24 via 10.77.0.5 out nosuchif0", false).contains("not a connection this router has"));
        assert!(says("fd00:1::/64 via fe80::1", false).contains("needs a connection (out)"));
        assert_eq!(says("fd00:1::/64 via fe80::1 out br-wick", false), "", "a link-local next router is reached on its connection");
    }

    #[test]
    fn a_table_another_program_made_is_not_the_owners() {
        assert!(says("10.20.0.0/24 via 10.77.0.5 table 52", false).contains("table 52 belongs to another program"));
        assert_eq!(says("10.20.0.0/24 via 10.77.0.5 table 100", false), "");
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
