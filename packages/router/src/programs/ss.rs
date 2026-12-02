//! `ss`, from iproute2: which doors the router listens on, and who is
//! talking to them right now.
//!
//! In plain words: every program on the router that waits for visitors
//! opens a door (a TCP or UDP port) on one of the router's addresses. `ss`
//! lists those doors, and every conversation going on through them. The
//! gatekeeper uses it to find the admin doors (SSH, and wickd's own page)
//! and the owner's own conversation with them right now, so a plan that
//! would shut the owner out is refused before it runs; door forwarding uses
//! it to refuse a door the router itself answers on; admin access lists
//! every door, and says which ones answer on every address.
//!
//! The one question is `ss -H -t -u -a -n -p`: no header line (`-H`), TCP
//! and UDP (`-t -u`), listening and connected sockets (`-a`), numbers
//! instead of names (`-n`), and the program behind each socket (`-p`;
//! another user's programs only show when wickd runs as root). There is no
//! JSON mode in the board's version (6.1), so this reads columns:
//!
//! ```text
//! Netid State  Recv-Q Send-Q Local:Port                          Peer:Port  Process
//! tcp   LISTEN 0      4096   0.0.0.0:22                          0.0.0.0:*  users:(("sshd",pid=4377,fd=3))
//! udp   UNCONN 0      0      127.0.0.53%lo:53                    0.0.0.0:*
//! tcp   LISTEN 0      4096   [fd7a:115c:a1e0::0:10]%tailscale0:60490 [::]:*
//! ```
//!
//! A local address of `0.0.0.0`, `[::]` or `*` means every address of the
//! machine, the internet side included. `%<interface>` ties a socket to one
//! interface. A line it cannot read is skipped.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use wick_core::state::{Column, Row, Shown, Table};
use wick_core::{Allow, Look};

use crate::net::is_interface_name;

pub const READ_SOCKETS: Allow = Allow::Program { program: "ss", args: &["-H", "-t", "-u", "-a", "-n", "-p"] };

pub fn sockets() -> Look {
    Look::command("ss", &["-H", "-t", "-u", "-a", "-n", "-p"])
}

/// What the board printed for this read, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[super::Recorded { asks: sockets, said: include_str!("../../fixtures/board/ss-tuanp.txt") }];

/// The programs that are admin doors when they listen: the SSH server and
/// wickd itself.
pub const ADMIN_PROGRAMS: [&str; 2] = ["sshd", "wickd"];

/// The port sshd listens on unless told otherwise (IANA "ssh", RFC 4251):
/// an admin door even before `ss` has seen it. Kept here, with the other
/// admin doors, so this file names nothing above `programs/` (ARCH-14);
/// `firewall` hands it on.
pub const SSH_PORT: u16 = 22;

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
    /// The interface the router's side is tied to (`%tailscale0`), if any.
    pub interface: Option<String>,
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

    /// As a person reads it: `tcp port 22 (every address)`.
    pub fn shown(&self) -> String {
        let place = match (on_every_address(self), &self.interface) {
            (true, None) => "every address".to_string(),
            (true, Some(interface)) => format!("every address on {interface}"),
            (false, Some(interface)) => format!("{} on {interface}", self.local),
            (false, None) => self.local.to_string(),
        };
        format!("{} port {} ({place})", self.protocol, self.local_port)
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
    let (local, interface, local_port) = endpoint(local)?;
    let (peer, peer_port) = match endpoint(peer) {
        Some((address, _, port)) if !address.is_unspecified() => (Some(address), port),
        _ => (None, None),
    };
    Some(Socket {
        protocol: protocol.to_string(),
        state: state.to_string(),
        local,
        local_port: local_port?,
        interface,
        peer,
        peer_port,
        programs: programs(&rest.join(" ")),
    })
}

/// `10.77.0.1:8088`, `127.0.0.53%lo:53`, `[::]:22`, `[fd7a::10]%tailscale0:60490`,
/// `0.0.0.0:*`, `*:22`. An IPv4 address written as IPv6 (`::ffff:a.b.c.d`)
/// becomes IPv4. An interface that is not a plain name makes the whole
/// endpoint unreadable.
fn endpoint(text: &str) -> Option<(IpAddr, Option<String>, Option<u16>)> {
    let (host, port) = text.rsplit_once(':')?;
    let port = if port == "*" { None } else { Some(port.parse().ok()?) };
    let (host, interface) = match host.split_once('%') {
        Some((host, interface)) if is_interface_name(interface) => (host, Some(interface.to_string())),
        Some(_) => return None,
        None => (host, None),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let address = match host {
        "*" => IpAddr::V6(Ipv6Addr::UNSPECIFIED),
        _ => host.parse().ok()?,
    };
    let address = match address {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
        v4 => v4,
    };
    Some((address, interface, port))
}

/// The most of a program's name shown: Linux keeps 15 characters of a
/// process name (`TASK_COMM_LEN`); 32 leaves room and still fits a table.
const PROGRAM_NAME_MOST: usize = 32;

/// `users:(("sshd",pid=4410,fd=4),("sshd",pid=4377,fd=4))` -> `["sshd"]`.
fn programs(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for part in text.split("(\"").skip(1) {
        if let Some((name, _)) = part.split_once('"') {
            if !name.is_empty() && !names.iter().any(|n| n == name) {
                names.push(wick_core::plan::shown(name, PROGRAM_NAME_MOST));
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
    sockets.iter().filter(|s| s.is_listening() && (everywhere(s) || addresses.contains(&s.local))).collect()
}

/// Is the router's side an unspecified address (`0.0.0.0`, `::`)?
pub fn on_every_address(socket: &Socket) -> bool {
    socket.local == IpAddr::V4(Ipv4Addr::UNSPECIFIED) || socket.local == IpAddr::V6(Ipv6Addr::UNSPECIFIED)
}

/// Does this socket answer on every address of every interface, the uplink
/// included (unless a firewall stops it)? `0.0.0.0%lo` is tied to one
/// interface, so it does not.
pub fn everywhere(socket: &Socket) -> bool {
    on_every_address(socket) && socket.interface.is_none()
}

// ------------------------------------------------ the state view (ST-2)

/// `ss -H -t -u -a -n -p`: what listens on the router itself (UI-37: not
/// the doors forwarded to devices). Only the doors that listen are rows; who talks to them is never copied out.
pub static DOORS: Table = super::machine_table(
    [
        "listening",
        "Listening on the router: its own services",
        "ss -H -t -u -a -n -p",
        "one door a program on the router listens on: the protocol, the address and number, and the program (the doors forwarded to devices are Door forwarding's)",
    ],
    &[
        Column { key: "protocol", plain: "Protocol", expert: "Netid", shown: Shown::Open },
        Column { key: "address", plain: "Address", expert: "Local Address", shown: Shown::Open },
        Column { key: "door", plain: "Door", expert: "port", shown: Shown::Open },
        Column { key: "interface", plain: "Only on", expert: "%interface", shown: Shown::Open },
        Column { key: "program", plain: "Program", expert: "users", shown: Shown::Open },
    ],
    &super::read_at_look("sockets", "parse_sockets"),
    file!(),
);

/// The rows of [`DOORS`]: the listening doors only.
pub fn doors_rows(text: &str) -> Result<Vec<Row>, String> {
    let row = |s: Socket| {
        Row::new()
            .cell("protocol", s.protocol)
            .cell("address", s.local.to_string())
            .cell("door", s.local_port.to_string())
            .cell("interface", super::or_dash(s.interface))
            .cell("program", s.programs.join(", "))
    };
    Ok(parse_sockets(text).into_iter().filter(Socket::is_listening).map(row).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UI-37: "doors" names the doors a person opens to a device (Door
    /// forwarding); this table is what listens on the router itself.
    #[test]
    fn the_routers_own_listening_is_not_called_doors() {
        assert_eq!((DOORS.id, DOORS.plain), ("listening", "Listening on the router: its own services"));
        assert!(DOORS.row.contains("Door forwarding"), "{}", DOORS.row);
    }
    use crate::programs::fixture;

    fn board() -> Vec<Socket> {
        parse_sockets(&fixture("ss-tuanp.txt"))
    }

    #[test]
    fn every_line_of_the_recording_reads_and_the_comment_is_skipped() {
        let sockets = board();
        assert_eq!(sockets.len(), 29);
        let ssh = sockets.iter().find(|s| s.local_port == 22 && s.is_listening());
        assert!(ssh.is_some_and(|s| everywhere(s) && s.programs == ["sshd"]));
    }

    #[test]
    fn the_real_listening_recording_reads_with_its_places() {
        let all = parse_sockets(&fixture("ss-tulpn.txt"));
        assert_eq!(all.len(), 26);
        let ssh: Vec<&Socket> = all.iter().filter(|s| s.protocol == "tcp" && s.local_port == 22).collect();
        assert_eq!(ssh.len(), 2, "sshd on 0.0.0.0:22 and [::]:22");
        assert!(ssh.iter().all(|s| everywhere(s)));
        let tailscale = all.iter().find(|s| s.local_port == 62214);
        assert_eq!(tailscale.and_then(|s| s.interface.as_deref()), Some("tailscale0"));
        assert_eq!(tailscale.map(|s| s.local), "100.64.0.10".parse().ok());
        let named = all.iter().find(|s| s.local_port == 8800).and_then(|s| s.programs.first().cloned());
        assert_eq!(named.as_deref(), Some("arduino-app-cli"));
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
        let dns = endpoint("127.0.0.53%lo:53");
        assert_eq!(dns, Some(("127.0.0.53".parse().unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)), Some("lo".to_string()), Some(53))));
        assert!(endpoint("[fd7a:115c:a1e0::0:10]%tailscale0:60490").is_some_and(|(a, _, p)| a.is_ipv6() && p == Some(60490)));
        assert_eq!(endpoint("[::ffff:10.77.0.1]:8088").map(|(a, _, _)| a.to_string()).as_deref(), Some("10.77.0.1"));
        assert_eq!(endpoint("0.0.0.0:*").map(|(_, _, p)| p), Some(None));
        assert_eq!(endpoint("nonsense"), None);
    }

    #[test]
    fn a_line_that_cannot_be_read_is_skipped() {
        assert!(parse_sockets("garbage\ntcp LISTEN 0 1 nonsense 0.0.0.0:*\nraw UNCONN 0 0 *:1 *:*\n").is_empty());
        assert!(parse_sockets("tcp LISTEN 0 1 10.0.0.1%../x:22 0.0.0.0:*").is_empty(), "an interface is a plain name");
    }

    #[test]
    fn a_socket_tied_to_one_interface_is_not_everywhere() {
        let lo = parse_sockets("udp UNCONN 0 0 0.0.0.0%lo:53 0.0.0.0:*");
        assert!(lo.first().is_some_and(|s| on_every_address(s) && !everywhere(s)));
        assert_eq!(lo.first().map(Socket::shown).as_deref(), Some("udp port 53 (every address on lo)"));
    }

    #[test]
    fn every_address_is_said_in_words() {
        let line = parse_sockets("tcp LISTEN 0 4096 [::]:22 [::]:*");
        assert_eq!(line.first().map(Socket::shown).as_deref(), Some("tcp port 22 (every address)"));
    }

    #[test]
    fn a_program_name_from_ss_is_cut_and_cleaned() {
        assert_eq!(programs("users:((\"sshd\",pid=1,fd=3),(\"sshd\",pid=2,fd=4))"), ["sshd"]);
        assert_eq!(programs("users:((\"a\u{7}b\",pid=1,fd=3))"), ["ab"]);
    }
}
