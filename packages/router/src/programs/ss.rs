//! `ss -tulpnH`: which programs listen on which addresses and ports.
//!
//! `ss` (iproute2's socket statistics) has no JSON output in the board's
//! version (6.1), so this reads its text, one socket per line, no header
//! (`-H`): TCP and UDP (`-t -u`), listening only (`-l`), with the process
//! when wickd may see it (`-p`; another user's process shows no name), as
//! numbers (`-n`):
//!
//! ```text
//! tcp LISTEN 0 4096 0.0.0.0:22 0.0.0.0:*
//! udp UNCONN 0 0 127.0.0.53%lo:53 0.0.0.0:*
//! tcp LISTEN 0 4096 [fd7a:115c:a1e0::0:10]%tailscale0:60490 [::]:*
//! tcp LISTEN 0 4096 127.0.0.1:8800 0.0.0.0:* users:(("arduino-app-cli",pid=2581,fd=7))
//! ```
//!
//! A local address of `0.0.0.0`, `[::]` or `*` means every address of the
//! machine, the internet side included. `%<interface>` ties a socket to one
//! interface. A line that cannot be read is skipped.

use std::net::IpAddr;

use wick_core::{Allow, Look};

pub const READ_LISTENING: Allow = Allow::Program { program: "ss", args: &["-tulpnH"] };

pub fn listening() -> Look {
    Look::command("ss", &["-tulpnH"])
}

/// One socket waiting for others to connect (TCP) or to send (UDP).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listener {
    /// `tcp` or `udp`.
    pub protocol: String,
    /// The address it listens on; `None` means every address.
    pub address: Option<IpAddr>,
    /// The interface it is tied to (`%tailscale0`), if any.
    pub interface: Option<String>,
    pub port: u16,
    /// The program, when `ss` could see it.
    pub program: Option<String>,
}

impl Listener {
    /// Listening on every address: reachable from every network, the
    /// uplink included, unless a firewall stops it.
    pub fn everywhere(&self) -> bool {
        self.address.is_none() && self.interface.is_none()
    }

    /// As a person reads it: `tcp 0.0.0.0:22 (every address)`.
    pub fn shown(&self) -> String {
        let place = match (&self.address, &self.interface) {
            (None, None) => "every address".to_string(),
            (None, Some(interface)) => format!("every address on {interface}"),
            (Some(address), Some(interface)) => format!("{address} on {interface}"),
            (Some(address), None) => address.to_string(),
        };
        format!("{} port {} ({place})", self.protocol, self.port)
    }
}

/// Read every line `ss -tulpnH` printed.
pub fn parse(text: &str) -> Vec<Listener> {
    text.lines().filter_map(parse_line).collect()
}

fn parse_line(line: &str) -> Option<Listener> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let protocol = match *words.first()? {
        "tcp" | "udp" => words[0].to_string(),
        _ => return None,
    };
    let local = words.get(4)?;
    let (host, port) = local.rsplit_once(':')?;
    let port: u16 = port.parse().ok()?;
    let (host, interface) = match host.split_once('%') {
        Some((host, interface)) if crate::net::is_interface_name(interface) => (host, Some(interface.to_string())),
        Some(_) => return None,
        None => (host, None),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let address = match host {
        "*" | "0.0.0.0" | "::" => None,
        other => Some(other.parse::<IpAddr>().ok()?),
    };
    let program = words
        .iter()
        .find_map(|w| w.strip_prefix("users:((\""))
        .and_then(|rest| rest.split('"').next())
        .map(crate::jobs::devices::safe_name);
    Some(Listener { protocol, address, interface, port, program })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boards_listeners_are_read_with_their_places() {
        let all = parse(&crate::programs::fixture("ss-tulpn.txt"));
        assert_eq!(all.len(), 26);
        let ssh: Vec<&Listener> = all.iter().filter(|l| l.protocol == "tcp" && l.port == 22).collect();
        assert_eq!(ssh.len(), 2, "sshd on 0.0.0.0:22 and [::]:22");
        assert!(ssh.iter().all(|l| l.everywhere()));
        let tailscale = all.iter().find(|l| l.port == 62214);
        assert_eq!(tailscale.and_then(|l| l.interface.as_deref()), Some("tailscale0"));
        assert_eq!(tailscale.and_then(|l| l.address), "100.64.0.10".parse().ok());
        let named = all.iter().find(|l| l.port == 8800).and_then(|l| l.program.clone());
        assert_eq!(named.as_deref(), Some("arduino-app-cli"));
    }

    #[test]
    fn a_line_that_cannot_be_read_is_skipped() {
        assert!(parse("garbage\ntcp LISTEN 0 1 nonsense 0.0.0.0:*\nraw UNCONN 0 0 *:1 *:*\n").is_empty());
        assert!(parse("tcp LISTEN 0 1 10.0.0.1%../x:22 0.0.0.0:*").is_empty(), "an interface is a plain name");
    }

    #[test]
    fn every_address_is_said_in_words() {
        let line = parse("tcp LISTEN 0 4096 [::]:22 [::]:*");
        assert_eq!(line[0].shown(), "tcp port 22 (every address)");
    }
}
