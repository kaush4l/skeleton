//! Where a fetch the router makes may go: the address a site's name had
//! when the router looked, checked, then pinned with curl's `--resolve`.
//!
//! In plain words: a name can point anywhere. `127.0.0.1.nip.io` points
//! at the router itself, and anyone can make a name that points at a
//! device at home. So before the router fetches a list (the blocklist) or
//! sends the provider's token (hosting), it looks the name up, refuses
//! when any answer is near the router, and then tells curl to use exactly
//! the address it checked, so a name that answers differently a moment
//! later (DNS rebinding) changes nothing.
//!
//! What the router can know, and so refuse: its own addresses; every
//! network one of its interfaces is on (each home network, and the
//! uplink's own network, where the modem lives); addresses that are not
//! on the internet (private, shared, loopback, link-local ...); and the
//! home's own public address when a job knows it (hosting's public name).
//! What it cannot know: a public address a router in front of it forwards
//! home, unless that is the home's public address it knows.
//!
//! Expert terms: SSRF guard by resolve-check-pin (curl `--resolve
//! host:port:address`), RFC 6890 special-purpose ranges, DNS rebinding.

use std::net::IpAddr;

use super::ip::Interface;
use crate::net::Cidr;

/// HTTPS: the only port these fetches use (`--proto =https`).
pub const HTTPS_PORT: u16 = 443;

/// The places near the router a fetch must never go.
#[derive(Clone, Copy, Debug, Default)]
pub struct Near<'a> {
    /// Every address on the router's own interfaces.
    pub router: &'a [IpAddr],
    /// Every network the router is on: the home networks and the uplink's.
    pub networks: &'a [Cidr],
    /// The home's own public address, when it is known.
    pub public: &'a [IpAddr],
}

/// Why a name gets no pin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The router found no address of the kind asked for (or none at all).
    NoAnswer,
    /// One answer is near the router, and why.
    Near { address: IpAddr, why: String },
}

impl Near<'_> {
    /// Why a fetch may not go to this address; `None` when it may.
    pub fn why_not(&self, address: IpAddr) -> Option<String> {
        if self.router.contains(&address) {
            return Some("the router's own".to_string());
        }
        if self.public.contains(&address) {
            return Some("the home's own public address".to_string());
        }
        if let Some(network) = self.networks.iter().find(|n| n.contains(address)) {
            return Some(format!("on a network the router is on, {}/{}", network.address, network.prefix));
        }
        (!on_the_internet(address)).then(|| "not on the internet".to_string())
    }

    /// curl's `--resolve` word for `host`: `<host>:<port>:<address>`, the
    /// first answer that `fits` (an address family), once every answer
    /// is checked: one bad answer refuses the name.
    pub fn pin(&self, host: &str, port: u16, answers: &[IpAddr], fits: fn(&IpAddr) -> bool) -> Result<String, Refused> {
        for address in answers {
            if let Some(why) = self.why_not(*address) {
                return Err(Refused::Near { address: *address, why });
            }
        }
        match answers.iter().find(|a| fits(a)).ok_or(Refused::NoAnswer)? {
            IpAddr::V4(v4) => Ok(format!("{host}:{port}:{v4}")),
            IpAddr::V6(v6) => Ok(format!("{host}:{port}:[{v6}]")),
        }
    }
}

/// Every address on these interfaces (`ip -j addr`).
pub fn addresses_of(interfaces: &[Interface]) -> Vec<IpAddr> {
    interfaces.iter().flat_map(|i| &i.addr_info).filter_map(|a| a.local.parse().ok()).collect()
}

/// Every network these interfaces are on, each address with its prefix:
/// the home bridges' networks, and the uplink's (the modem's) too.
pub fn networks_of(interfaces: &[Interface]) -> Vec<Cidr> {
    let on = |a: &super::ip::Address| Some(Cidr { address: a.local.parse().ok()?, prefix: a.prefixlen });
    interfaces.iter().flat_map(|i| &i.addr_info).filter_map(on).collect()
}

/// Is this address one a site on the internet may have? Not private,
/// shared (100.64.0.0/10), loopback, link-local, unspecified, broadcast,
/// multicast or reserved (IPv4); for IPv6 only global unicast, 2000::/3
/// (so no ULA, link-local, loopback or IPv4-mapped address).
pub fn on_the_internet(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => {
            let [first, second, ..] = v4.octets();
            let shared = first == 100 && (64..128).contains(&second);
            let special = v4.is_private() || v4.is_loopback() || v4.is_link_local() || v4.is_unspecified() || v4.is_broadcast();
            !(special || v4.is_multicast() || shared || first == 0 || first >= 240)
        }
        IpAddr::V6(v6) => (v6.segments()[0] & 0xe000) == 0x2000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))
    }

    fn cidr(text: &str) -> Cidr {
        Cidr::parse(text).unwrap_or(Cidr { address: ip("0.0.0.0"), prefix: 32 })
    }

    /// The board's uplink is a public /29 (a business line): the modem's
    /// own address there is on the internet, and on the router's network.
    #[test]
    fn every_place_near_the_router_is_refused_and_says_why() {
        let router = [ip("203.0.113.2"), ip("10.77.0.1")];
        let networks = [cidr("203.0.113.2/29"), cidr("10.77.0.1/24")];
        let public = [ip("198.51.100.7")];
        let near = Near { router: &router, networks: &networks, public: &public };
        for (address, why) in [
            ("203.0.113.2", "the router's own"),
            ("198.51.100.7", "the home's own public address"),
            ("203.0.113.1", "on a network the router is on, 203.0.113.2/29"),
            ("10.77.0.20", "on a network the router is on, 10.77.0.1/24"),
            ("127.0.0.1", "not on the internet"),
            ("192.168.1.1", "not on the internet"),
            ("100.64.0.10", "not on the internet"),
            ("fd4a:7f13:c290::5", "not on the internet"),
            ("::ffff:127.0.0.1", "not on the internet"),
        ] {
            assert_eq!(near.why_not(ip(address)).as_deref(), Some(why), "{address}");
        }
        assert_eq!(near.why_not(ip("192.0.2.10")), None);
        assert_eq!(near.why_not(ip("2001:db8::10")), None);
    }

    #[test]
    fn a_pin_is_the_first_answer_of_its_family_once_every_answer_is_checked() {
        let near = Near::default();
        let both = [ip("2001:db8::10"), ip("192.0.2.10")];
        assert_eq!(near.pin("dyn.example.net", HTTPS_PORT, &both, IpAddr::is_ipv4), Ok("dyn.example.net:443:192.0.2.10".into()));
        assert_eq!(near.pin("dyn.example.net", 8443, &both, IpAddr::is_ipv6), Ok("dyn.example.net:8443:[2001:db8::10]".into()));
        assert_eq!(near.pin("dyn.example.net", HTTPS_PORT, &both[1..], IpAddr::is_ipv6), Err(Refused::NoAnswer));
        assert_eq!(near.pin("dyn.example.net", HTTPS_PORT, &[], |_| true), Err(Refused::NoAnswer));
        let one_home = [ip("192.0.2.10"), ip("127.0.0.1")];
        let refused = near.pin("127.0.0.1.nip.io", HTTPS_PORT, &one_home, |_| true);
        assert_eq!(refused, Err(Refused::Near { address: ip("127.0.0.1"), why: "not on the internet".into() }));
    }
}
