//! `ip`, from iproute2: the addresses, routes and neighbours of the machine.
//!
//! `ip -j` prints JSON, so these readers are serde structs with only the
//! fields we use; any other field is ignored, a missing optional one is
//! `None`. Expert names: `ip -j addr` lists interfaces and their addresses,
//! `ip -j -4 route show table all` and `ip -j -6 route show table all` every
//! routing table of each family, `ip -j neigh` the neighbour table (ARP for
//! IPv4, NDP for IPv6: which hardware address answered for which IP
//! address).
//!
//! Routes are always asked one family at a time: on iproute2 6.1 (the
//! board's) `ip -j route show table all` without `-4` already prints both
//! families, so asking it and `-6` listed every IPv6 route twice.

use serde::Deserialize;
use wick_core::{Allow, Look};

pub const READ_ADDRESSES: Allow = Allow::Program { program: "ip", args: &["-j", "addr"] };
pub const READ_ROUTES_V4: Allow = Allow::Program { program: "ip", args: &["-j", "-4", "route", "show", "table", "all"] };
pub const READ_ROUTES_V6: Allow = Allow::Program { program: "ip", args: &["-j", "-6", "route", "show", "table", "all"] };
pub const READ_NEIGHBOURS: Allow = Allow::Program { program: "ip", args: &["-j", "neigh"] };

pub fn addresses() -> Look {
    Look::command("ip", &["-j", "addr"])
}

pub fn routes_v4() -> Look {
    Look::command("ip", &["-j", "-4", "route", "show", "table", "all"])
}

pub fn routes_v6() -> Look {
    Look::command("ip", &["-j", "-6", "route", "show", "table", "all"])
}

pub fn neighbours() -> Look {
    Look::command("ip", &["-j", "neigh"])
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
    /// Which family's table it came from. `ip` writes "default" for both
    /// families, so this is what tells the two default routes apart.
    #[serde(skip)]
    pub ipv6: bool,
}

impl Route {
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
    fn output_that_is_not_json_is_a_sentence_not_a_crash() {
        assert!(parse_routes("Error: ipv4: FIB table does not exist.", false).is_err_and(|e| e.starts_with("Could not read")));
    }

    #[test]
    fn the_uplink_is_the_device_of_the_main_default_route() {
        let routes = parse_routes(&fixture("ip4-route-all.json"), false).unwrap_or_default();
        assert_eq!(default_route(&routes).and_then(|r| r.dev.as_deref()), Some("wlx020000000a90"));
        assert_eq!(default_route(&[]), None);
    }
}
