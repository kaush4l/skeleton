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

use wick_core::{Allow, Answer, Answers, Change, Command, WayAbout};
pub use wick_router::jobs::admin_access::Connections;
use wick_router::jobs::admin_access::{listen_rule, wickd};
use wick_router::machine::Machine;
use wick_router::programs::ip;

use crate::guard::{is_tailscale, Peers};

/// What wickd itself reads to apply this rule, declared like any way's
/// reach (it belongs to the admin-access job, whose page shows the same
/// rule for every address), so both machines check it.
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

/// wickd's own declaration for publishing the names its pages answer to
/// (`hostnames` in `wickd.json`) where name lookup reads them as a fact of
/// the machine (`net::ADMIN_NAMES_FILE`, `/run/wick/admin-names`), so no
/// local name can take one (docs/judging WB2-13). Name lookup never reads
/// `wickd.json` (A23). On the board the root helper writes the file: this
/// declaration is in its compiled-in list.
pub const PUBLISH: WayAbout = WayAbout {
    job: "admin-access",
    id: "admin-names",
    title: "The names wickd answers to",
    trade_off: "",
    reads: &[],
    changes: &[Change::low(
        Allow::File { path: wick_router::net::ADMIN_NAMES_FILE },
        "tells name lookup the names wickd's pages use, so no local name can take one",
    )],
    needs: &[],
    source: file!(),
};

/// Write the names wickd answers to, one a line, at start. An empty list
/// writes an empty file, so names from an earlier start do not linger.
pub fn publish_names(machine: &dyn Machine, hostnames: &[String]) -> Result<(), String> {
    let mut text = String::from("# Written by wickd at start: the names its pages answer to (hostnames in wickd.json).\n");
    for name in hostnames {
        text.push_str(name.trim());
        text.push('\n');
    }
    crate::lifecycle::outside_a_plan(
        machine,
        crate::lifecycle::OutsideAPlan::AdminNames,
        &PUBLISH,
        &Command::write_file(wick_router::net::ADMIN_NAMES_FILE, text),
    )
    .map(|_| ())
}

/// Ask the machine, through wickd's own declaration: the addresses by
/// interface and the uplinks. `None` when the address list cannot be read.
pub fn read(machine: &dyn Machine) -> Option<Connections> {
    let mut answers = Answers::new();
    for look in [ip::addresses(), ip::routes_v4(), ip::routes_v6()] {
        let answer = machine.look(&LOOK, &look);
        answers.insert(look, answer);
    }
    let Some(Answer::Text(addresses)) = answers.get(&ip::addresses()).cloned() else { return None };
    wickd::connections(&addresses, &answers)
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
    match listen_rule(address.ip(), home, connections) {
        Ok(_) => Ok(address),
        Err(why) => Err(format!("wickd will not listen on {text}: {why}.")),
    }
}

/// Who may connect at all (docs/judging WB2-02): each home address wickd
/// listens on gives its network (the address with its prefix length, from
/// `ip -j addr`); a Tailscale address lets Tailscale's ranges in. Loopback
/// is always let in. When the addresses cannot be read, only loopback.
pub fn peers(machine: &dyn Machine, listen: &[SocketAddr]) -> Peers {
    let Answer::Text(text) = machine.look(&LOOK, &ip::addresses()) else { return Peers::default() };
    let interfaces = ip::parse_interfaces(&text).unwrap_or_default();
    let mut home = Vec::new();
    let mut tailscale = false;
    for wanted in listen.iter().map(SocketAddr::ip).filter(|ip| !ip.is_loopback()) {
        if is_tailscale(wanted) {
            tailscale = true;
            continue;
        }
        let held = interfaces.iter().flat_map(|i| &i.addr_info).find(|a| a.local.parse::<IpAddr>().ok() == Some(wanted));
        if let Some(address) = held {
            home.push((wanted, address.prefixlen));
        }
    }
    Peers::new(home, tailscale)
}

/// Why the rule allowed an address wickd listens on, for the Admin access
/// page (worked out once, at start).
pub fn why_allowed(ip: IpAddr, home: &[String], connections: Option<&Connections>) -> String {
    listen_rule(ip, home, connections).unwrap_or_else(|why| why)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_router::simulated::Simulated;

    fn board() -> Option<Connections> {
        read(&Simulated::new())
    }

    fn home() -> Vec<String> {
        vec!["br-wick".to_string()]
    }

    #[test]
    fn wickds_names_are_published_where_name_lookup_reads_them() {
        let board = Simulated::new();
        assert!(publish_names(&board, &["Router.lan".to_string(), "wick".to_string()]).is_ok());
        let written = board.file(wick_router::net::ADMIN_NAMES_FILE);
        assert_eq!(wick_router::net::admin_names(written.as_deref()), ["router.lan", "wick"]);
        let helper = crate::helper::known_ways();
        assert!(helper.contains(&PUBLISH), "the root helper writes it on the board");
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
    fn the_home_bridge_lets_its_own_network_connect_and_nothing_else() {
        let listen: Vec<SocketAddr> = ["127.0.0.1:8088", "10.77.0.1:8088"].iter().filter_map(|a| a.parse().ok()).collect();
        let peers = peers(&Simulated::new(), &listen);
        let ip = |text: &str| text.parse::<IpAddr>().unwrap_or(IpAddr::from([0, 0, 0, 0]));
        assert!(peers.allows(ip("10.77.0.150")) && peers.allows(ip("127.0.0.1")));
        assert!(!peers.allows(ip("192.168.10.1")), "the board's uplink network");
        assert!(!peers.allows(ip("100.101.102.103")), "no Tailscale address is listened on");
    }

    #[test]
    fn names_and_missing_ports_are_refused() {
        assert!(check("localhost:8088", &home(), None).is_err_and(|e| e.contains("names are not allowed")));
        assert!(check("127.0.0.1", &home(), None).is_err());
        assert!(check("127.0.0.1:0", &home(), None).is_err());
    }
}
