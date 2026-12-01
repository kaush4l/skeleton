//! Where wickd may listen: never on the internet side.
//!
//! The admin pages and the MCP endpoint change the router, so they are only
//! offered where the internet cannot reach them. An address passes only if
//! both its **kind** and its **connection** are right:
//!
//! - loopback, `127.0.0.0/8` and `::1` (this machine only): always;
//! - a private home-network address (RFC 1918: `10.0.0.0/8`,
//!   `172.16.0.0/12`, `192.168.0.0/16`) held by one of the home network's
//!   interfaces (`home_interfaces` in `wickd.json`, `br-wick` by default);
//! - a `100.64.0.0/10` address (RFC 6598) held by Tailscale's interface,
//!   `tailscale0`. Internet providers use the same range for carrier-grade
//!   NAT, so on any other interface it is the internet side.
//!
//! An address on the uplink (any interface that holds a default road in the
//! main table) is refused even when it is a private one: behind another
//! router (double NAT, or a hotel's Wi-Fi as on the board) the uplink's
//! private network is someone else's. Which interface holds an address comes
//! from the machine itself (`ip -j addr`, `ip -j -4/-6 route`), asked with
//! wickd's own declaration ([`LOOK`]). If that cannot be read, only loopback
//! is allowed: when wickd cannot tell, it says no.
//!
//! Also refused, with a sentence: the "every address" wildcards (`0.0.0.0`,
//! `::`), port 0, and names (a name could later point anywhere). This is the
//! owner's standing rule for the board (docs/architecture.md, A7).

use std::net::{IpAddr, SocketAddr};

use wick_core::{Answer, WayAbout};
use wick_router::machine::Machine;
use wick_router::net::Cidr;
use wick_router::programs::ip;

/// Tailscale's interface on Linux (its default name).
pub const TAILSCALE_INTERFACE: &str = "tailscale0";

const LOOPBACK: &[&str] = &["127.0.0.0/8", "::1/128"];
const HOME_RANGES: &[&str] = &["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"];
const TAILSCALE_RANGE: &str = "100.64.0.0/10";

/// What wickd itself reads to apply this rule, declared like any way's
/// reach (it belongs to the planned admin-access job), so both machines
/// check it.
pub const LOOK: WayAbout = WayAbout {
    job: "admin-access",
    id: "listen-check",
    title: "Listen-address check",
    trade_off: "",
    reads: &[ip::READ_ADDRESSES, ip::READ_ROUTES_V4, ip::READ_ROUTES_V6],
    changes: &[],
    needs: &[],
    source: file!(),
};

/// The machine's addresses, by interface, and its uplinks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Connections {
    /// Every address the machine holds, with its interface.
    pub addresses: Vec<(IpAddr, String)>,
    /// Interfaces holding a default road in the main table.
    pub uplinks: Vec<String>,
}

impl Connections {
    /// Ask the machine, through wickd's own declaration. `None` when the
    /// address list cannot be read.
    pub fn read(machine: &dyn Machine) -> Option<Connections> {
        let text = match machine.look(&LOOK, &ip::addresses()) {
            Answer::Text(text) => text,
            _ => return None,
        };
        let mut connections = Connections::default();
        for interface in ip::parse_interfaces(&text).ok()? {
            for address in &interface.addr_info {
                if let Ok(ip) = address.local.parse::<IpAddr>() {
                    connections.addresses.push((ip, interface.ifname.clone()));
                }
            }
        }
        for (look, ipv6) in [(ip::routes_v4(), false), (ip::routes_v6(), true)] {
            if let Answer::Text(text) = machine.look(&LOOK, &look) {
                let routes = ip::parse_routes(&text, ipv6).unwrap_or_default();
                let defaults = routes.iter().filter(|r| r.dst == "default" && r.table() == "main").filter_map(|r| r.dev.clone());
                connections.uplinks.extend(defaults);
            }
        }
        Some(connections)
    }
}

fn in_any(ranges: &[&str], ip: IpAddr) -> bool {
    ranges.iter().filter_map(|range| Cidr::parse(range)).any(|range| range.contains(ip))
}

/// Read and check one `--listen` value against the machine's connections.
pub fn check(text: &str, home: &[String], connections: Option<&Connections>) -> Result<SocketAddr, String> {
    let address: SocketAddr = text
        .parse()
        .map_err(|_| format!("\"{text}\" is not an address and port like 127.0.0.1:8088 or [::1]:8088 (names are not allowed)."))?;
    if address.ip().is_unspecified() {
        return Err(format!("wickd will not listen on {text}: that means every address, including the internet side."));
    }
    if address.port() == 0 {
        return Err(format!("wickd needs a fixed port; {text} has port 0."));
    }
    let ip = match address.ip() {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(IpAddr::V6(v6)),
        v4 => v4,
    };
    if in_any(LOOPBACK, ip) {
        return Ok(address);
    }
    let home_kind = in_any(HOME_RANGES, ip);
    let tailscale_kind = in_any(&[TAILSCALE_RANGE], ip);
    if !home_kind && !tailscale_kind {
        return Err(format!(
            "wickd will not listen on {text}: only this machine (127.0.0.1, ::1), private home-network addresses (10.x, 172.16-31.x, 192.168.x) on the home network's interfaces, and Tailscale (100.64.0.0/10 on {TAILSCALE_INTERFACE}) are allowed."
        ));
    }
    let Some(connections) = connections else {
        return Err(format!(
            "wickd will not listen on {text}: it could not read this machine's addresses (ip -j addr), so it cannot tell which connection {ip} is on. Only loopback is allowed until it can."
        ));
    };
    let Some((_, interface)) = connections.addresses.iter().find(|(held, _)| *held == ip) else {
        return Err(format!("wickd will not listen on {text}: {ip} is not an address of this machine."));
    };
    if connections.uplinks.contains(interface) {
        return Err(format!(
            "wickd will not listen on {text}: {ip} is on {interface}, which holds the road to the internet (the uplink). A private address there belongs to the network upstream, not to the home network."
        ));
    }
    if tailscale_kind {
        if interface == TAILSCALE_INTERFACE {
            return Ok(address);
        }
        return Err(format!(
            "wickd will not listen on {text}: {ip} is in 100.64.0.0/10 but on {interface}, not {TAILSCALE_INTERFACE}. Internet providers use that range too (carrier-grade NAT), so there it is the internet side."
        ));
    }
    if home.iter().any(|h| h == interface) {
        return Ok(address);
    }
    Err(format!(
        "wickd will not listen on {text}: {ip} is on {interface}, which is not one of the home network's interfaces ({}; home_interfaces in wickd.json).",
        if home.is_empty() { "none set".to_string() } else { home.join(", ") }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_router::simulated::Simulated;

    fn board() -> Option<Connections> {
        Connections::read(&Simulated::new())
    }

    fn home() -> Vec<String> {
        vec!["br-wick".to_string()]
    }

    #[test]
    fn the_boards_home_bridge_tailscale_and_loopback_are_allowed() {
        let board = board();
        for ok in ["127.0.0.1:8088", "[::1]:8088", "10.77.0.1:8088", "100.64.0.10:8088"] {
            assert!(check(ok, &home(), board.as_ref()).is_ok(), "{ok}");
        }
    }

    #[test]
    fn the_boards_uplink_address_is_refused_although_it_is_private() {
        let refused = check("192.168.10.212:8088", &home(), board().as_ref());
        assert!(refused.is_err_and(|e| e.contains("wlx020000000a90") && e.contains("uplink")));
    }

    #[test]
    fn a_container_bridge_and_a_foreign_address_are_refused() {
        let board = board();
        assert!(check("172.17.0.1:8088", &home(), board.as_ref()).is_err_and(|e| e.contains("docker0")));
        assert!(check("10.99.0.1:8088", &home(), board.as_ref()).is_err_and(|e| e.contains("not an address of this machine")));
    }

    #[test]
    fn carrier_grade_nat_space_off_tailscale_is_refused() {
        let connections =
            Connections { addresses: vec![("100.70.1.2".parse().unwrap_or(IpAddr::from([0, 0, 0, 0])), "eth0".into())], uplinks: vec![] };
        assert!(check("100.70.1.2:8088", &home(), Some(&connections)).is_err_and(|e| e.contains("carrier-grade NAT")));
    }

    #[test]
    fn when_the_addresses_cannot_be_read_only_loopback_is_allowed() {
        assert!(check("127.0.0.1:8088", &home(), None).is_ok());
        assert!(check("10.77.0.1:8088", &home(), None).is_err_and(|e| e.contains("cannot tell")));
    }

    #[test]
    fn every_address_and_the_internet_are_refused() {
        for bad in ["0.0.0.0:8088", "[::]:8088", "8.8.8.8:80", "100.128.0.1:80", "172.32.0.1:80", "[2001:db8::1]:80", "[::ffff:8.8.8.8]:80"]
        {
            assert!(check(bad, &home(), board().as_ref()).is_err(), "{bad}");
        }
    }

    #[test]
    fn names_and_missing_ports_are_refused() {
        assert!(check("localhost:8088", &home(), None).is_err_and(|e| e.contains("names are not allowed")));
        assert!(check("127.0.0.1", &home(), None).is_err());
        assert!(check("127.0.0.1:0", &home(), None).is_err());
    }
}
