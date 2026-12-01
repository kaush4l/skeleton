//! `ss`, from iproute2: which doors the router listens on, and who is
//! talking to them right now.
//!
//! In plain words: every program on the router that waits for visitors
//! opens a door (a TCP or UDP port) on one of the router's addresses. `ss`
//! lists those doors, and every conversation going on through them. The
//! gatekeeper uses it twice: to find the admin doors (SSH, and wickd's own
//! page), and to find the owner's own conversation with them right now, so
//! a plan that would shut the owner out is refused before it runs.
//!
//! The question is `ss -H -t -u -a -n -p`: no header line (`-H`), TCP and
//! UDP (`-t -u`), listening and connected sockets (`-a`), numbers instead of
//! names (`-n`), and the program behind each socket (`-p`; another user's
//! programs only show when wickd runs as root). There is no JSON mode, so
//! this reads columns: `Netid State Recv-Q Send-Q Local:Port Peer:Port
//! Process`. A line it cannot read is skipped.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use wick_core::{Allow, Look};

use crate::firewall::SSH_PORT;

pub const READ_SOCKETS: Allow = Allow::Program { program: "ss", args: &["-H", "-t", "-u", "-a", "-n", "-p"] };

pub fn sockets() -> Look {
    Look::command("ss", &["-H", "-t", "-u", "-a", "-n", "-p"])
}

/// The programs that are admin doors when they listen: the SSH server and
/// wickd itself.
pub const ADMIN_PROGRAMS: [&str; 2] = ["sshd", "wickd"];

/// One socket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Socket {
    /// `tcp` or `udp`.
    pub protocol: String,
    /// `LISTEN`, `ESTAB`, `UNCONN`, `TIME-WAIT`...
    pub state: String,
    /// The router's side. An unspecified address (`0.0.0.0`, `::`) means
    /// every address.
    pub local: IpAddr,
    pub local_port: u16,
    /// The other side, for a conversation.
    pub peer: Option<IpAddr>,
    pub peer_port: Option<u16>,
    /// The programs holding it (`sshd`), when `ss` could tell.
    pub programs: Vec<String>,
}

impl Socket {
    pub fn is_listening(&self) -> bool {
        self.state == "LISTEN" || (self.protocol == "udp" && self.state == "UNCONN")
    }

    pub fn is_talking(&self) -> bool {
        self.state == "ESTAB"
    }
}

/// Read what `ss -H -t -u -a -n -p` printed.
pub fn parse_sockets(text: &str) -> Vec<Socket> {
    text.lines().filter_map(parse_line).collect()
}

fn parse_line(line: &str) -> Option<Socket> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [protocol, state, _recv, _send, local, peer, rest @ ..] = words.as_slice() else { return None };
    if *protocol != "tcp" && *protocol != "udp" {
        return None;
    }
    let (local, local_port) = endpoint(local)?;
    let (peer, peer_port) = match endpoint(peer) {
        Some((address, port)) if !address.is_unspecified() => (Some(address), port),
        _ => (None, None),
    };
    Some(Socket {
        protocol: protocol.to_string(),
        state: state.to_string(),
        local,
        local_port: local_port?,
        peer,
        peer_port,
        programs: programs(&rest.join(" ")),
    })
}

/// `10.77.0.1:8088`, `127.0.0.53%lo:53`, `[::]:22`, `[fd7a::10]%tailscale0:60490`,
/// `0.0.0.0:*`, `*:22`. An IPv4 address written as IPv6 (`::ffff:a.b.c.d`)
/// becomes IPv4.
fn endpoint(text: &str) -> Option<(IpAddr, Option<u16>)> {
    let (host, port) = text.rsplit_once(':')?;
    let port = if port == "*" { None } else { Some(port.parse().ok()?) };
    let host = host.split('%').next()?.trim_start_matches('[').trim_end_matches(']');
    let address = match host {
        "*" => IpAddr::V6(Ipv6Addr::UNSPECIFIED),
        _ => host.parse().ok()?,
    };
    let address = match address {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
        v4 => v4,
    };
    Some((address, port))
}

/// `users:(("sshd",pid=4410,fd=4),("sshd",pid=4377,fd=4))` -> `["sshd"]`.
fn programs(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for part in text.split("(\"").skip(1) {
        if let Some((name, _)) = part.split_once('"') {
            if !name.is_empty() && !names.iter().any(|n| n == name) {
                names.push(name.chars().filter(|c| !c.is_control()).take(32).collect());
            }
        }
    }
    names
}

/// The admin doors: TCP port 22, and every TCP port the SSH server or wickd
/// listens on. Sorted, each once.
pub fn admin_doors(sockets: &[Socket]) -> Vec<u16> {
    let mut doors = vec![SSH_PORT];
    for socket in sockets.iter().filter(|s| s.protocol == "tcp" && s.is_listening()) {
        if socket.programs.iter().any(|p| ADMIN_PROGRAMS.contains(&p.as_str())) {
            doors.push(socket.local_port);
        }
    }
    doors.sort_unstable();
    doors.dedup();
    doors
}

/// The conversations with an admin door going on right now.
pub fn admin_conversations<'a>(sockets: &'a [Socket], doors: &[u16]) -> Vec<&'a Socket> {
    sockets.iter().filter(|s| s.protocol == "tcp" && s.is_talking() && doors.contains(&s.local_port)).collect()
}

/// The listening sockets a knock from outside could reach: those on every
/// address, or on one of these (the uplink's) addresses.
pub fn facing<'a>(sockets: &'a [Socket], addresses: &[IpAddr]) -> Vec<&'a Socket> {
    sockets.iter().filter(|s| s.is_listening() && (on_every_address(s) || addresses.contains(&s.local))).collect()
}

/// Does this listening socket answer on every address (`0.0.0.0`, `::`)?
pub fn on_every_address(socket: &Socket) -> bool {
    socket.local == IpAddr::V4(Ipv4Addr::UNSPECIFIED) || socket.local == IpAddr::V6(Ipv6Addr::UNSPECIFIED)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    fn board() -> Vec<Socket> {
        parse_sockets(&fixture("ss-tuanp.txt"))
    }

    #[test]
    fn every_line_of_the_recording_reads_and_the_comment_is_skipped() {
        let sockets = board();
        assert_eq!(sockets.len(), 29);
        let ssh = sockets.iter().find(|s| s.local_port == 22 && s.is_listening());
        assert!(ssh.is_some_and(|s| on_every_address(s) && s.programs == ["sshd"]));
    }

    #[test]
    fn the_admin_doors_are_ssh_and_wickds_own() {
        assert_eq!(admin_doors(&board()), [22, 8088]);
        assert_eq!(admin_doors(&[]), [22], "SSH's door is guarded even when ss could not tell who listens");
    }

    #[test]
    fn the_owners_conversations_are_the_phone_and_the_ssh_session() {
        let sockets = board();
        let talking = admin_conversations(&sockets, &[22, 8088]);
        let peers: Vec<String> = talking.iter().map(|s| format!("{:?}->{}", s.peer, s.local_port)).collect();
        assert_eq!(peers, ["Some(10.77.0.203)->8088", "Some(100.71.1.33)->22"]);
    }

    #[test]
    fn addresses_with_a_scope_and_in_brackets_read() {
        assert_eq!(endpoint("127.0.0.53%lo:53"), Some(("127.0.0.53".parse().unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)), Some(53))));
        assert!(endpoint("[fd7a:115c:a1e0::0:10]%tailscale0:60490").is_some_and(|(a, p)| a.is_ipv6() && p == Some(60490)));
        assert_eq!(endpoint("[::ffff:10.77.0.1]:8088").map(|(a, _)| a.to_string()).as_deref(), Some("10.77.0.1"));
        assert_eq!(endpoint("0.0.0.0:*").map(|(_, p)| p), Some(None));
        assert_eq!(endpoint("nonsense"), None);
    }

    #[test]
    fn a_program_name_from_ss_is_cut_and_cleaned() {
        assert_eq!(programs("users:((\"sshd\",pid=1,fd=3),(\"sshd\",pid=2,fd=4))"), ["sshd"]);
        assert_eq!(programs("users:((\"a\u{7}b\",pid=1,fd=3))"), ["ab"]);
    }
}
