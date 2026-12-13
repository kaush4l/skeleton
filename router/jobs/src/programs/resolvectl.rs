//! `resolvectl`: systemd-resolved, the router's own name resolver.
//!
//! On the board (Ubuntu 24.04, systemd 255) every program on the router
//! itself asks resolved, through its stub on 127.0.0.53 (`/etc/resolv.conf`
//! points there). NetworkManager's dnsmasq, which answers the home network,
//! also reads `/etc/resolv.conf`, so it passes questions on to the same
//! stub. resolved then asks the servers it knows: global ones (from its
//! configuration) and per-link ones (each uplink's DHCP servers, Tailscale's
//! 100.100.100.100 for its own domains).
//!
//! Two questions, both read-only:
//!
//! - `resolvectl status`: text, one block for "Global" and one per link,
//!   `Key: value` lines; a long value (the list of routing domains)
//!   continues on lines that have no key. There is no JSON form of this in
//!   systemd 255, so the reader is strict about the shape it knows and
//!   skips the rest.
//! - `resolvectl query --legend=no -- <name>`: one lookup, through resolved,
//!   as the router's own programs see it. Each answer line holds addresses;
//!   `--legend=no` leaves out the "Information acquired via..." lines. The
//!   `--` makes sure the name can never be read as an option (the name is
//!   also checked by [`crate::net::DomainName`] first).

use std::net::IpAddr;

use wick_core::state::{Column, Row, Shown, Table};
use wick_core::{Allow, Look};

pub const READ_STATUS: Allow = Allow::Program { program: "resolvectl", args: &["status"] };
pub const READ_QUERY: Allow = Allow::Program { program: "resolvectl", args: &["query", "--legend=no", "--", "?"] };

/// `resolvectl status`
pub fn status() -> Look {
    Look::command("resolvectl", &["status"])
}

/// What the board printed for this read, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[super::Recorded { asks: status, said: include_str!("../../fixtures/board/resolvectl.txt") }];

/// `resolvectl query --legend=no -- <name>`: the name must already be a
/// checked [`crate::net::DomainName`] (or an address, for a reverse lookup).
pub fn query(name: &str) -> Look {
    Look::command("resolvectl", &["query", "--legend=no", "--", name])
}

/// One block of `resolvectl status`: "Global", or one link.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Block {
    /// "Global", or the link's interface name (`wlx020000000a90`).
    pub name: String,
    /// The protocol flags as printed: `+DefaultRoute`, `-DNSOverTLS`.
    pub protocols: Vec<String>,
    pub current_server: Option<String>,
    pub servers: Vec<String>,
    /// Search and routing domains as printed (`~ts.net` routes only).
    pub domains: Vec<String>,
    /// Global only: `stub`, `foreign`, ...
    pub resolv_conf_mode: Option<String>,
}

impl Block {
    /// A `+Name` / `-Name` flag: `Some(true)`, `Some(false)`, or `None` when
    /// it is not printed.
    pub fn flag(&self, name: &str) -> Option<bool> {
        self.protocols.iter().find_map(|p| match p.split_at_checked(1) {
            Some(("+", rest)) if rest == name => Some(true),
            Some(("-", rest)) if rest == name => Some(false),
            _ => None,
        })
    }

    /// DNS over TLS as printed: `+DNSOverTLS`, or `DNSOverTLS=opportunistic`.
    pub fn dns_over_tls(&self) -> bool {
        self.flag("DNSOverTLS") == Some(true) || self.protocols.iter().any(|p| p == "DNSOverTLS=opportunistic" || p == "DNSOverTLS=yes")
    }

    /// Domains that only route questions to this block's servers (`~ts.net`),
    /// without the leading `~`, leaving out `.` and the reverse-lookup zones.
    pub fn routing_domains(&self) -> Vec<String> {
        self.domains.iter().filter_map(|d| d.strip_prefix('~')).filter(|d| *d != "." && !d.ends_with(".arpa")).map(str::to_string).collect()
    }
}

/// Everything `resolvectl status` printed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub global: Block,
    pub links: Vec<Block>,
}

impl Status {
    /// The links that take questions for any name (`+DefaultRoute`) and know
    /// a server: on the board, the uplink.
    pub fn default_links(&self) -> impl Iterator<Item = &Block> {
        self.links.iter().filter(|l| l.flag("DefaultRoute") == Some(true) && !l.servers.is_empty())
    }
}

/// Read `resolvectl status`. Lines it does not know are skipped; text
/// without a "Global" block is an error sentence.
pub fn parse_status(text: &str) -> Result<Status, String> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut last_key = String::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if line == "Global" {
            blocks.push(Block { name: "Global".into(), ..Block::default() });
            continue;
        }
        if let Some(name) = link_name(line) {
            blocks.push(Block { name, ..Block::default() });
            continue;
        }
        let Some(block) = blocks.last_mut() else { continue };
        let (key, value) = match line.trim().split_once(": ") {
            Some((key, value)) if !key.contains(' ') || KNOWN_KEYS.contains(&key) => (key.to_string(), value),
            _ => (last_key.clone(), line.trim()),
        };
        let words = value.split_whitespace().map(str::to_string);
        match key.as_str() {
            "Protocols" => block.protocols.extend(words),
            "Current DNS Server" => block.current_server = value.split_whitespace().next().map(str::to_string),
            "DNS Servers" => block.servers.extend(words),
            "DNS Domain" => block.domains.extend(words),
            "resolv.conf mode" => block.resolv_conf_mode = Some(value.trim().to_string()),
            _ => {}
        }
        last_key = key;
    }
    let mut blocks = blocks.into_iter();
    match blocks.next() {
        Some(global) if global.name == "Global" => Ok(Status { global, links: blocks.collect() }),
        _ => Err("Could not read the output of `resolvectl status`: it has no Global part.".into()),
    }
}

/// The keys `resolvectl status` prints that hold spaces.
const KNOWN_KEYS: &[&str] =
    &["Current Scopes", "Current DNS Server", "DNS Servers", "Fallback DNS Servers", "DNS Domain", "resolv.conf mode"];

/// `Link 148 (wlx020000000a90)` gives `wlx020000000a90`.
fn link_name(line: &str) -> Option<String> {
    let rest = line.strip_prefix("Link ")?;
    let (number, name) = rest.split_once(" (")?;
    number.chars().all(|c| c.is_ascii_digit()).then_some(())?;
    name.strip_suffix(')').map(str::to_string)
}

/// The addresses in an answer of `resolvectl query --legend=no`.
pub fn parse_query(text: &str) -> Vec<IpAddr> {
    let mut found: Vec<IpAddr> = Vec::new();
    for word in text.split_whitespace() {
        if let Ok(address) = word.parse::<IpAddr>() {
            if !found.contains(&address) {
                found.push(address);
            }
        }
    }
    found
}

// ------------------------------------------------ the state view (ST-2)

/// `resolvectl status`: who answers the router's own questions for names,
/// for the whole system and for each link.
pub static NAME_SERVERS: Table = super::machine_table(
    [
        "name-servers",
        "Who answers names",
        "resolvectl status",
        "one link (or Global): its name servers, the one in use, its search names and its switches",
    ],
    &[
        Column { key: "link", plain: "Link", expert: "Link", shown: Shown::Open },
        Column { key: "servers", plain: "Name servers", expert: "DNS Servers", shown: Shown::Open },
        Column { key: "current", plain: "In use", expert: "Current DNS Server", shown: Shown::Open },
        Column { key: "names", plain: "Search names", expert: "DNS Domain", shown: Shown::Open },
        Column { key: "switches", plain: "Switches", expert: "Protocols", shown: Shown::Open },
    ],
    &super::read_at_look("status", "parse_status"),
    file!(),
);

/// The rows of [`NAME_SERVERS`]: Global first, then each link.
pub fn name_servers_rows(text: &str) -> Result<Vec<Row>, String> {
    let status = parse_status(text)?;
    let row = |b: Block| {
        Row::new()
            .cell("link", b.name)
            .cell("servers", b.servers.join(" "))
            .cell("current", super::or_dash(b.current_server))
            .cell("names", b.domains.join(" "))
            .cell("switches", b.protocols.join(" "))
    };
    Ok(std::iter::once(status.global).chain(status.links).map(row).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    fn board() -> Status {
        parse_status(&fixture("resolvectl.txt")).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn the_board_runs_the_stub_without_dns_over_tls() {
        let status = board();
        assert_eq!(status.global.resolv_conf_mode.as_deref(), Some("stub"));
        assert!(!status.global.dns_over_tls());
        assert_eq!(status.global.flag("DNSOverTLS"), Some(false));
        assert!(status.global.servers.is_empty(), "no global servers are configured on the board");
    }

    #[test]
    fn the_uplink_is_the_one_default_link_with_the_hotels_server() {
        let status = board();
        let links: Vec<&Block> = status.default_links().collect();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].name, "wlx020000000a90");
        assert_eq!(links[0].current_server.as_deref(), Some("192.168.8.1"));
    }

    #[test]
    fn tailscale_routes_its_own_domains_and_long_lists_continue_on_unkeyed_lines() {
        let status = board();
        let tailscale = status.links.iter().find(|l| l.name == "tailscale0").unwrap_or_else(|| panic!("no tailscale0"));
        assert_eq!(tailscale.servers, ["100.100.100.100", "fd7a:115c:a1e0::53"]);
        assert!(tailscale.domains.contains(&"~ts.net".to_string()), "the last continuation line is read too");
        assert_eq!(tailscale.routing_domains(), ["ts.net"]);
        assert!(tailscale.domains.contains(&"example.ts.net".to_string()));
    }

    #[test]
    fn text_without_a_global_part_is_a_sentence() {
        assert!(parse_status("Failed to get global data: Connection refused").is_err_and(|e| e.contains("no Global part")));
    }

    #[test]
    fn a_query_answer_gives_its_addresses_once() {
        // Synthetic: the shape `resolvectl query --legend=no` prints (systemd 255).
        let text =
            "example.com: 192.0.2.7                       -- link: wlx020000000a90\n             2001:db8::7 -- link: wlx020000000a90\n";
        let shown: Vec<String> = parse_query(text).iter().map(IpAddr::to_string).collect();
        assert_eq!(shown, ["192.0.2.7", "2001:db8::7"]);
        assert!(parse_query("example.invalid: resolve call failed: 'example.invalid' not found\n").is_empty());
    }
}
