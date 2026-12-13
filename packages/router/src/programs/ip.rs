//! `ip`, from iproute2: the addresses, routes, neighbours and road rules of
//! the machine.
//!
//! `ip -j` prints JSON, so these readers are serde structs with only the
//! fields we use; any other field is ignored, a missing optional one is
//! `None`. Expert names: `ip -j addr` lists interfaces and their addresses,
//! `ip -j -4 route show table all` and `ip -j -6 route show table all` every
//! routing table of each family (a multipath route lists its next hops, each
//! with a weight), `ip -j neigh` the neighbour table (ARP for IPv4, NDP for
//! IPv6: which hardware address answered for which IP address), and `ip -j
//! rule` / `ip -j -6 rule` the road rules (the routing policy database; `ip
//! rule` lists IPv4 unless told `-6`). A rule keeps every field this reader
//! does not model, so a job can tell a rule it understands from one it does
//! not.
//!
//! Routes are always asked one family at a time: on iproute2 6.1 (the
//! board's) `ip -j route show table all` without `-4` already prints both
//! families, so asking it and `-6` listed every IPv6 route twice.

use serde::Deserialize;
use wick_core::state::{Column, Row, Shown, Table};
use wick_core::{Allow, Look};

use super::{machine_table, or_dash, read_at_look};

pub const READ_ADDRESSES: Allow = Allow::Program { program: "ip", args: &["-j", "addr"] };
pub const READ_ROUTES_V4: Allow = Allow::Program { program: "ip", args: &["-j", "-4", "route", "show", "table", "all"] };
pub const READ_ROUTES_V6: Allow = Allow::Program { program: "ip", args: &["-j", "-6", "route", "show", "table", "all"] };
pub const READ_NEIGHBOURS: Allow = Allow::Program { program: "ip", args: &["-j", "neigh"] };
pub const READ_RULES_V4: Allow = Allow::Program { program: "ip", args: &["-j", "rule"] };
pub const READ_RULES_V6: Allow = Allow::Program { program: "ip", args: &["-j", "-6", "rule"] };

pub fn addresses() -> Look {
    Look::command("ip", &["-j", "addr"])
}

/// What the board printed for these reads, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[
    super::Recorded { asks: addresses, said: include_str!("../../fixtures/board/ip-addr.json") },
    super::Recorded { asks: links, said: include_str!("../../fixtures/board/ip-link.json") },
    super::Recorded { asks: neighbours, said: include_str!("../../fixtures/board/ip-neigh.json") },
    super::Recorded { asks: routes_v4, said: include_str!("../../fixtures/board/ip4-route-all.json") },
    super::Recorded { asks: routes_v6, said: include_str!("../../fixtures/board/ip6-route-all.json") },
    super::Recorded { asks: rules_v4, said: include_str!("../../fixtures/board/ip-rule.json") },
    super::Recorded { asks: rules_v6, said: include_str!("../../fixtures/board/ip-6-rule.json") },
    super::Recorded { asks: link_stats, said: include_str!("../../fixtures/board/ip-link-stats.json") },
];

pub fn routes_v4() -> Look {
    Look::command("ip", &["-j", "-4", "route", "show", "table", "all"])
}

pub fn routes_v6() -> Look {
    Look::command("ip", &["-j", "-6", "route", "show", "table", "all"])
}

pub fn neighbours() -> Look {
    Look::command("ip", &["-j", "neigh"])
}

/// `ip -j rule`: the IPv4 road rules (`ip rule` lists IPv4 unless told `-6`).
pub fn rules_v4() -> Look {
    Look::command("ip", &["-j", "rule"])
}

/// `ip -j -6 rule`: the IPv6 road rules.
pub fn rules_v6() -> Look {
    Look::command("ip", &["-j", "-6", "rule"])
}

/// One interface from `ip -j addr`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Interface {
    pub ifname: String,
    #[serde(default)]
    pub operstate: Option<String>,
    /// The bridge this interface is a port of, if any.
    #[serde(default)]
    pub master: Option<String>,
    #[serde(default)]
    pub addr_info: Vec<Address>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Address {
    /// "inet" (IPv4) or "inet6".
    pub family: String,
    pub local: String,
    pub prefixlen: u8,
}

/// One route from `ip -j route show table all`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Route {
    /// "default", an address range, or one address.
    pub dst: String,
    #[serde(default)]
    pub gateway: Option<String>,
    #[serde(default)]
    pub dev: Option<String>,
    /// Who made it: "kernel", "dhcp", "static", "boot", or a number.
    #[serde(default)]
    pub protocol: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub prefsrc: Option<String>,
    #[serde(default)]
    pub metric: Option<u32>,
    /// Missing means the main table.
    #[serde(default)]
    pub table: Option<String>,
    /// "unicast" when missing; "local", "broadcast", "unreachable"...
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub flags: Vec<String>,
    /// The next routers of a route over several ways at once (multipath),
    /// each with its weight. Empty for an ordinary route.
    #[serde(default)]
    pub nexthops: Vec<Nexthop>,
    /// Which family's table it came from. `ip` writes "default" for both
    /// families, so this is what tells the two default routes apart.
    #[serde(skip)]
    pub ipv6: bool,
}

/// One next router of a multipath route.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Nexthop {
    #[serde(default)]
    pub gateway: Option<String>,
    #[serde(default)]
    pub dev: Option<String>,
    /// How large a share of new flows it gets (1 to 256).
    #[serde(default)]
    pub weight: Option<u32>,
    /// The kernel's flags on this next router alone, as `ip -j route`
    /// prints them in each next hop's own `flags` list (iproute2's
    /// `print_rta_multipath` calls `print_rt_flags` per next hop):
    /// `linkdown` (its link has no carrier), `dead`, `onlink` (ip-route(8),
    /// NHFLAGS) and the rest of that function's words.
    #[serde(default)]
    pub flags: Vec<String>,
}

impl Nexthop {
    /// The kernel says this next router's link is down (no carrier).
    pub fn link_down(&self) -> bool {
        self.flags.iter().any(|f| f == "linkdown")
    }
}

impl Route {
    /// A road to the internet: a unicast default route in the main table
    /// (IPv4 or IPv6). The one rule every job uses to find the uplink.
    pub fn is_internet_road(&self) -> bool {
        self.dst == "default" && self.table() == "main" && self.kind() == "unicast"
    }

    /// The table's name, with the main table spelt out.
    pub fn table(&self) -> &str {
        self.table.as_deref().unwrap_or("main")
    }

    pub fn kind(&self) -> &str {
        self.kind.as_deref().unwrap_or("unicast")
    }
}

/// One entry of `ip -j neigh`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Neighbour {
    pub dst: String,
    pub dev: String,
    /// The hardware (MAC) address; missing while unresolved or failed.
    #[serde(default)]
    pub lladdr: Option<String>,
    /// "REACHABLE", "STALE", "FAILED"...
    #[serde(default)]
    pub state: Vec<String>,
}

/// One road rule from `ip -j rule` (policy routing). `ip` leaves out a
/// selector that is not set, writes `"src": "all"` for "from anywhere", and
/// leaves out `srclen` / `dstlen` when the range is one whole address.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Rule {
    pub priority: u32,
    #[serde(default)]
    pub src: Option<String>,
    #[serde(default)]
    pub srclen: Option<u8>,
    #[serde(default)]
    pub dst: Option<String>,
    #[serde(default)]
    pub dstlen: Option<u8>,
    /// Packets arriving on this interface.
    #[serde(default)]
    pub iif: Option<String>,
    #[serde(default)]
    pub oif: Option<String>,
    /// The mark a firewall put on the packet, and the bits that count.
    #[serde(default)]
    pub fwmark: Option<String>,
    #[serde(default)]
    pub fwmask: Option<String>,
    /// The table to look in, when the rule looks one up.
    #[serde(default)]
    pub table: Option<String>,
    /// What the rule does when it does not look up a table: "unreachable",
    /// "blackhole", "prohibit", "goto"...
    #[serde(default)]
    pub action: Option<String>,
    /// Which family's list it came from.
    #[serde(skip)]
    pub ipv6: bool,
    /// Every other field `ip` printed (`suppress_prefixlength`, `uidrange`,
    /// `ipproto`, `not`...), so a reader can tell a rule it fully
    /// understands from one it does not.
    #[serde(flatten)]
    pub other: std::collections::BTreeMap<String, serde_json::Value>,
}

impl Rule {
    /// The source range, with the whole-address length filled in.
    pub fn from(&self) -> Option<String> {
        self.range(self.src.as_deref(), self.srclen)
    }

    /// The destination range, with the whole-address length filled in.
    pub fn to(&self) -> Option<String> {
        self.range(self.dst.as_deref(), self.dstlen)
    }

    fn range(&self, address: Option<&str>, length: Option<u8>) -> Option<String> {
        let address = address.filter(|a| *a != "all")?;
        let whole = if self.ipv6 { 128 } else { 32 };
        Some(format!("{address}/{}", length.unwrap_or(whole)))
    }
}

/// Read `ip -j rule` or `ip -j -6 rule`; `ipv6` says which was asked.
pub fn parse_rules(text: &str, ipv6: bool) -> Result<Vec<Rule>, String> {
    let mut rules: Vec<Rule> = serde_json::from_str(text).map_err(|e| format!("Could not read the output of `ip -j rule`: {e}."))?;
    for rule in &mut rules {
        rule.ipv6 = ipv6;
    }
    Ok(rules)
}

pub fn parse_interfaces(text: &str) -> Result<Vec<Interface>, String> {
    serde_json::from_str(text).map_err(|e| format!("Could not read the output of `ip -j addr`: {e}."))
}

/// Read `ip -j -4|-6 route show table all`; `ipv6` says which was asked.
pub fn parse_routes(text: &str, ipv6: bool) -> Result<Vec<Route>, String> {
    let mut routes: Vec<Route> = serde_json::from_str(text).map_err(|e| format!("Could not read the output of `ip -j route`: {e}."))?;
    for route in &mut routes {
        route.ipv6 = ipv6;
    }
    Ok(routes)
}

/// The road to the internet: the main table's IPv4 default route with the
/// lowest metric (no metric counts as 0, as the kernel does). Its `dev` is
/// the uplink (A7 in docs/architecture.md uses the same rule).
pub fn default_route(routes: &[Route]) -> Option<&Route> {
    routes.iter().filter(|r| r.dst == "default" && r.table() == "main" && !r.ipv6 && r.dev.is_some()).min_by_key(|r| r.metric.unwrap_or(0))
}

/// The interfaces the roads to the internet leave by now (IPv4 and IPv6),
/// each once, in the order the routes came: what this router uses as its
/// uplink now.
pub fn uplinks(routes: &[Route]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for dev in routes.iter().filter(|r| r.is_internet_road()).filter_map(|r| r.dev.as_ref()) {
        if crate::net::is_interface_name(dev) && !out.contains(dev) {
            out.push(dev.clone());
        }
    }
    out
}

pub fn parse_neighbours(text: &str) -> Result<Vec<Neighbour>, String> {
    serde_json::from_str(text).map_err(|e| format!("Could not read the output of `ip -j neigh`: {e}."))
}

pub const READ_LINK_STATS: Allow = Allow::Program { program: "ip", args: &["-j", "-s", "link"] };

/// `ip -j -s link`: every interface with its byte and packet counters
/// since it came up (64-bit, `stats64`).
pub fn link_stats() -> Look {
    Look::command("ip", &["-j", "-s", "link"])
}

/// One interface's counters from `ip -j -s link`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct LinkStats {
    pub ifname: String,
    /// The bridge this interface is a port of, if any.
    #[serde(default)]
    pub master: Option<String>,
    #[serde(default)]
    pub stats64: Option<Stats64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Stats64 {
    pub rx: Counts,
    pub tx: Counts,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Counts {
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub packets: u64,
}

pub fn parse_link_stats(text: &str) -> Result<Vec<LinkStats>, String> {
    serde_json::from_str(text).map_err(|e| format!("Could not read the output of `ip -j -s link`: {e}."))
}

/// `ip -j link`: every interface with its kind and state, no addresses
/// (added for the board facts, `packages/router/src/board/`).
pub const READ_LINKS: Allow = Allow::Program { program: "ip", args: &["-j", "link"] };

/// `ip -j link`: every interface, its kind (`link_type`) and its flags.
pub fn links() -> Look {
    Look::command("ip", &["-j", "link"])
}

/// One interface from `ip -j link`: what it is and whether a cable is in.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct LinkInfo {
    /// `end0`.
    pub ifname: String,
    /// The kernel's flags: `UP`, `LOWER_UP` (a link: a cable in, or the
    /// radio joined), `NO-CARRIER` (switched on, nothing at the other end).
    #[serde(default)]
    pub flags: Vec<String>,
    /// `ether` (Ethernet and Wi-Fi), `loopback`, `none` (a tunnel).
    #[serde(default)]
    pub link_type: Option<String>,
    /// The interface it is stacked on (a VLAN's port), if any.
    #[serde(default)]
    pub link: Option<String>,
    /// The number of the interface it is paired or stacked with (a veth's
    /// other end), if any.
    #[serde(default)]
    pub link_index: Option<u32>,
}

impl LinkInfo {
    /// Is something at the other end? `Some(true)` with `LOWER_UP`,
    /// `Some(false)` with `NO-CARRIER`, `None` when the interface is off
    /// and the kernel says neither.
    pub fn has_carrier(&self) -> Option<bool> {
        let has = |flag: &str| self.flags.iter().any(|f| f == flag);
        if has("LOWER_UP") {
            Some(true)
        } else if has("NO-CARRIER") {
            Some(false)
        } else {
            None
        }
    }

    /// Is it stacked on, or paired with, another interface (a VLAN, a
    /// veth)? Such an interface is never a port of its own.
    pub fn is_stacked(&self) -> bool {
        self.link.is_some() || self.link_index.is_some()
    }
}

/// Read `ip -j link`.
///
/// # Errors
///
/// A sentence naming the command when the text is not its JSON.
pub fn parse_links(text: &str) -> Result<Vec<LinkInfo>, String> {
    serde_json::from_str(text).map_err(|e| format!("Could not read the output of `ip -j link`: {e}."))
}

// ------------------------------------------------ the state view (ST-2)

/// `ip -j addr`: the router's interfaces and the addresses on each.
pub static ADDRESSES: Table = machine_table(
    ["addresses", "Interfaces and their addresses", "ip -j addr", "one network interface and the addresses on it"],
    &[
        Column { key: "interface", plain: "Interface", expert: "ifname", shown: Shown::Open },
        Column { key: "state", plain: "Up or down", expert: "operstate", shown: Shown::Open },
        Column { key: "bridge", plain: "Port of", expert: "master", shown: Shown::Open },
        Column { key: "addresses", plain: "Addresses", expert: "addr_info: local/prefixlen", shown: Shown::Open },
    ],
    &read_at_look("addresses", "parse_interfaces"),
    file!(),
);

/// The rows of [`ADDRESSES`], from `ip -j addr`'s answer.
pub fn addresses_rows(text: &str) -> Result<Vec<Row>, String> {
    let row = |i: Interface| {
        let addresses: Vec<String> = i.addr_info.iter().map(|a| format!("{}/{}", a.local, a.prefixlen)).collect();
        Row::new()
            .cell("interface", i.ifname)
            .cell("state", or_dash(i.operstate))
            .cell("bridge", or_dash(i.master))
            .cell("addresses", addresses.join(" "))
    };
    Ok(parse_interfaces(text)?.into_iter().map(row).collect())
}

/// A road's columns, the same for both families. Where a road goes, and
/// through which router, may be one device (a Tailscale peer's /32, a
/// WireGuard peer, a home device), so both are personal (SEC-19).
const ROAD_COLUMNS: &[Column] = &[
    Column { key: "to", plain: "Where to", expert: "dst", shown: Shown::Personal },
    Column { key: "via", plain: "Next router", expert: "gateway", shown: Shown::Personal },
    Column { key: "interface", plain: "Leaves by", expert: "dev", shown: Shown::Open },
    Column { key: "metric", plain: "Cost", expert: "metric", shown: Shown::Open },
    Column { key: "table", plain: "Table", expert: "table", shown: Shown::Open },
    Column { key: "kind", plain: "Kind", expert: "type", shown: Shown::Open },
    Column { key: "by", plain: "Made by", expert: "protocol", shown: Shown::Open },
];

/// `ip -j -4 route show table all`: the IPv4 road map, every table.
pub static ROADS: Table = machine_table(
    ["roads", "The road map (IPv4)", "ip -j -4 route show table all", "one road: where to, and through which router and interface"],
    ROAD_COLUMNS,
    &read_at_look("routes_v4", "parse_routes"),
    file!(),
);

/// `ip -j -6 route show table all`: the IPv6 road map, every table.
pub static ROADS_V6: Table = machine_table(
    ["roads-v6", "The road map (IPv6)", "ip -j -6 route show table all", "one road: where to, and through which router and interface"],
    ROAD_COLUMNS,
    &read_at_look("routes_v6", "parse_routes"),
    file!(),
);

/// The rows of [`ROADS`].
pub fn roads_rows(text: &str) -> Result<Vec<Row>, String> {
    road_rows(text, false)
}

/// The rows of [`ROADS_V6`].
pub fn roads_v6_rows(text: &str) -> Result<Vec<Row>, String> {
    road_rows(text, true)
}

fn road_rows(text: &str, ipv6: bool) -> Result<Vec<Row>, String> {
    let row = |r: Route| {
        let via = r.gateway.clone().or_else(|| (!r.nexthops.is_empty()).then(|| format!("{} next routers", r.nexthops.len())));
        Row::new()
            .cell("to", r.dst.clone())
            .cell("via", or_dash(via))
            .cell("interface", or_dash(r.dev.clone()))
            .cell("metric", or_dash(r.metric))
            .cell("table", r.table())
            .cell("kind", r.kind())
            .cell("by", or_dash(r.protocol))
    };
    Ok(parse_routes(text, ipv6)?.into_iter().map(row).collect())
}

/// A road rule's columns, the same for both families. A rule from or to
/// one address (a fixed address's own road) names a device: personal.
const RULE_COLUMNS: &[Column] = &[
    Column { key: "order", plain: "Order", expert: "priority", shown: Shown::Open },
    Column { key: "from", plain: "From", expert: "src/srclen", shown: Shown::Personal },
    Column { key: "to", plain: "To", expert: "dst/dstlen", shown: Shown::Personal },
    Column { key: "mark", plain: "Mark", expert: "fwmark/fwmask", shown: Shown::Open },
    Column { key: "then", plain: "Then", expert: "table or action", shown: Shown::Open },
];

/// `ip -j rule`: the IPv4 road rules (the routing policy).
pub static ROAD_RULES: Table = machine_table(
    ["road-rules", "The road rules (IPv4)", "ip -j rule", "one rule: its place in the order, what it matches, and the table it sends to"],
    RULE_COLUMNS,
    &read_at_look("rules_v4", "parse_rules"),
    file!(),
);

/// `ip -j -6 rule`: the IPv6 road rules.
pub static ROAD_RULES_V6: Table = machine_table(
    [
        "road-rules-v6",
        "The road rules (IPv6)",
        "ip -j -6 rule",
        "one rule: its place in the order, what it matches, and the table it sends to",
    ],
    RULE_COLUMNS,
    &read_at_look("rules_v6", "parse_rules"),
    file!(),
);

/// The rows of [`ROAD_RULES`].
pub fn road_rules_rows(text: &str) -> Result<Vec<Row>, String> {
    rule_rows(text, false)
}

/// The rows of [`ROAD_RULES_V6`].
pub fn road_rules_v6_rows(text: &str) -> Result<Vec<Row>, String> {
    rule_rows(text, true)
}

fn rule_rows(text: &str, ipv6: bool) -> Result<Vec<Row>, String> {
    let row = |r: Rule| {
        let mark = r.fwmark.as_ref().map(|m| format!("{m}/{}", r.fwmask.as_deref().unwrap_or("-")));
        let then = r.table.clone().map(|t| format!("table {t}")).or_else(|| r.action.clone());
        Row::new()
            .cell("order", r.priority.to_string())
            .cell("from", or_dash(r.from()))
            .cell("to", or_dash(r.to()))
            .cell("mark", or_dash(mark))
            .cell("then", or_dash(then))
    };
    Ok(parse_rules(text, ipv6)?.into_iter().map(row).collect())
}

/// `ip -j neigh`: the devices the router saw nearby. Each row says which
/// address a device has, so its address columns are personal.
pub static NEIGHBOURS: Table = machine_table(
    [
        "neighbours",
        "Devices seen nearby",
        "ip -j neigh (ARP and NDP)",
        "one device the router heard: its address, its hardware address, and how sure the kernel is",
    ],
    &[
        Column { key: "address", plain: "Address", expert: "dst", shown: Shown::Personal },
        Column { key: "hardware", plain: "Hardware address", expert: "lladdr", shown: Shown::Personal },
        Column { key: "interface", plain: "On", expert: "dev", shown: Shown::Open },
        Column { key: "state", plain: "How sure", expert: "state", shown: Shown::Open },
    ],
    &read_at_look("neighbours", "parse_neighbours"),
    file!(),
);

/// The rows of [`NEIGHBOURS`].
pub fn neighbours_rows(text: &str) -> Result<Vec<Row>, String> {
    let row = |n: Neighbour| {
        Row::new().cell("address", n.dst).cell("hardware", or_dash(n.lladdr)).cell("interface", n.dev).cell("state", n.state.join(" "))
    };
    Ok(parse_neighbours(text)?.into_iter().map(row).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn the_board_has_its_home_bridge_with_the_wifi_port_in_it() {
        let interfaces = parse_interfaces(&fixture("ip-addr.json")).unwrap_or_default();
        let bridge = interfaces.iter().find(|i| i.ifname == "br-wick");
        assert!(bridge.is_some_and(|b| b.addr_info.iter().any(|a| a.local == "10.77.0.1" && a.prefixlen == 24)));
        let wifi = interfaces.iter().find(|i| i.ifname == "wlp3s0");
        assert_eq!(wifi.and_then(|w| w.master.as_deref()), Some("br-wick"));
    }

    #[test]
    fn routes_without_a_table_are_in_the_main_table() {
        let routes = parse_routes(&fixture("ip4-route-all.json"), false).unwrap_or_default();
        let default = routes.iter().find(|r| r.dst == "default");
        assert!(default.is_some_and(|r| r.table() == "main" && r.gateway.as_deref() == Some("192.168.8.1") && r.metric == Some(100)));
        assert!(routes.iter().any(|r| r.table() == "52" && r.dev.as_deref() == Some("tailscale0")));
        assert!(routes.iter().any(|r| r.table() == "local" && r.kind() == "broadcast"));
    }

    #[test]
    fn a_multipath_route_lists_its_next_routers_with_weights() {
        let text = r#"[{"dst":"default","protocol":"static","metric":50,"flags":[],"nexthops":[{"gateway":"192.168.8.1","dev":"wlx020000000a90","weight":3,"flags":[]},{"gateway":"198.51.100.1","dev":"end0","weight":1,"flags":[]}]}]"#;
        let routes = parse_routes(text, false).unwrap_or_default();
        assert_eq!(routes[0].nexthops.len(), 2);
        assert_eq!(routes[0].nexthops[0].weight, Some(3));
        assert_eq!(routes[0].nexthops[1].dev.as_deref(), Some("end0"));
    }

    #[test]
    fn ipv6_routes_read_the_same_way() {
        let routes = parse_routes(&fixture("ip6-route-all.json"), true).unwrap_or_default();
        assert!(routes.iter().any(|r| r.dst == "fd7a:115c:a1e0::/48" && r.table() == "52" && r.ipv6));
    }

    #[test]
    fn the_ipv4_recording_holds_no_ipv6_route() {
        let routes = parse_routes(&fixture("ip4-route-all.json"), false).unwrap_or_default();
        assert!(
            !routes.is_empty() && routes.iter().all(|r| !r.dst.contains(':') && !r.gateway.as_deref().unwrap_or_default().contains(':'))
        );
    }

    #[test]
    fn failed_neighbours_have_no_hardware_address() {
        let neighbours = parse_neighbours(&fixture("ip-neigh.json")).unwrap_or_default();
        assert_eq!(neighbours.len(), 5);
        let failed = neighbours.iter().find(|n| n.dst == "192.168.11.71");
        assert!(failed.is_some_and(|n| n.lladdr.is_none() && n.state == ["FAILED"]));
    }

    #[test]
    fn link_counters_read_with_64_bit_bytes() {
        let links = parse_link_stats(&fixture("ip-link-stats.json")).unwrap_or_default();
        let wifi = links.iter().find(|l| l.ifname == "wlp3s0").and_then(|l| l.stats64.clone());
        assert_eq!(wifi.map(|s| (s.rx.bytes, s.tx.bytes)), Some((318_849_442_341, 9_898_208_362)));
        assert!(links.iter().any(|l| l.ifname == "vethfa59ed0" && l.master.as_deref() == Some("docker0")));
    }

    #[test]
    fn the_board_has_the_kernels_rules_and_tailscales_five() {
        let rules = parse_rules(&fixture("ip-rule.json"), false).unwrap_or_default();
        let priorities: Vec<u32> = rules.iter().map(|r| r.priority).collect();
        assert_eq!(priorities, [0, 5210, 5230, 5250, 5270, 32766, 32767]);
        let mark = rules.iter().find(|r| r.priority == 5210);
        assert!(mark.is_some_and(|r| r.fwmark.as_deref() == Some("0x80000") && r.fwmask.as_deref() == Some("0xff0000")));
        assert!(rules.iter().any(|r| r.priority == 5250 && r.action.as_deref() == Some("unreachable") && r.table.is_none()));
        assert!(rules.iter().all(|r| r.from().is_none()), "every board rule is from anywhere");
    }

    #[test]
    fn a_rule_for_one_address_gets_its_whole_length() {
        let rules = parse_rules(
            r#"[{"priority":10010,"src":"10.77.0.50","table":"100"},{"priority":10020,"src":"10.77.0.0","srclen":24,"table":"100"}]"#,
            false,
        );
        let rules = rules.unwrap_or_default();
        assert_eq!(rules[0].from().as_deref(), Some("10.77.0.50/32"));
        assert_eq!(rules[1].from().as_deref(), Some("10.77.0.0/24"));
    }

    #[test]
    fn output_that_is_not_json_is_a_sentence_not_a_crash() {
        assert!(parse_routes("Error: ipv4: FIB table does not exist.", false).is_err_and(|e| e.starts_with("Could not read")));
    }

    #[test]
    fn the_uplink_is_the_device_of_the_main_default_route() {
        let routes = parse_routes(&fixture("ip4-route-all.json"), false).unwrap_or_default();
        assert_eq!(default_route(&routes).and_then(|r| r.dev.as_deref()), Some("wlx020000000a90"));
        assert_eq!(default_route(&[]), None);
    }

    #[test]
    fn the_boards_links_say_which_have_a_cable_and_which_are_stacked() {
        let links = match parse_links(&fixture("ip-link.json")) {
            Ok(links) => links,
            Err(why) => panic!("{why}"),
        };
        let find = |name: &str| links.iter().find(|l| l.ifname == name);
        assert!(find("end0").is_some_and(|l| l.has_carrier() == Some(false) && !l.is_stacked()), "no cable in end0");
        assert!(find("wlp3s0").is_some_and(|l| l.has_carrier() == Some(true)));
        assert!(find("vethfa59ed0").is_some_and(LinkInfo::is_stacked), "a veth is paired with its other end");
        assert_eq!(find("lo").and_then(|l| l.link_type.as_deref()), Some("loopback"));
        assert!(parse_links("not json").is_err_and(|why| why.contains("ip -j link")));
    }
}
