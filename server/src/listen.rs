//! Where wickd may listen: never on the internet side.
//!
//! The admin pages and the MCP endpoint change the router, so they are only
//! offered on addresses the internet cannot reach:
//!
//! - loopback: `127.0.0.0/8` and `::1` (this machine only);
//! - private home-network addresses: `10.0.0.0/8`, `172.16.0.0/12`,
//!   `192.168.0.0/16` (RFC 1918);
//! - the Tailscale range `100.64.0.0/10` (shared address space, RFC 6598,
//!   which Tailscale uses for its private network).
//!
//! Anything else is refused at start, with a sentence saying why: the
//! "every address" wildcards (`0.0.0.0`, `::`), public addresses, and names
//! (a name could later point anywhere). This is the owner's standing rule
//! for the board (docs/architecture.md, A7).

use std::net::{IpAddr, SocketAddr};

use wick_router::net::Cidr;

/// The ranges wickd may listen in.
const ALLOWED: &[&str] = &["127.0.0.0/8", "::1/128", "10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "100.64.0.0/10"];

/// Read and check one `--listen` value: an IP address and a port.
pub fn check(text: &str) -> Result<SocketAddr, String> {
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
    if ALLOWED.iter().filter_map(|range| Cidr::parse(range)).any(|range| range.contains(ip)) {
        Ok(address)
    } else {
        Err(format!(
            "wickd will not listen on {text}: only this machine (127.0.0.1, ::1), private home-network addresses (10.x, 172.16-31.x, 192.168.x) and Tailscale (100.64.0.0/10) are allowed."
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_private_and_tailscale_addresses_are_allowed() {
        for ok in
            ["127.0.0.1:8088", "[::1]:8088", "10.77.0.1:8088", "172.16.5.4:80", "192.168.1.1:80", "100.64.0.10:8088", "100.127.255.254:1"]
        {
            assert!(check(ok).is_ok(), "{ok}");
        }
    }

    #[test]
    fn every_address_and_the_internet_are_refused() {
        for bad in ["0.0.0.0:8088", "[::]:8088", "8.8.8.8:80", "100.128.0.1:80", "172.32.0.1:80", "[2001:db8::1]:80", "[::ffff:8.8.8.8]:80"]
        {
            assert!(check(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn names_and_missing_ports_are_refused() {
        assert!(check("localhost:8088").is_err_and(|e| e.contains("names are not allowed")));
        assert!(check("127.0.0.1").is_err());
        assert!(check("127.0.0.1:0").is_err());
    }
}
