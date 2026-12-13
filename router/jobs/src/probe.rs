//! Probes: the small network tests health checks ask the machine to do
//! itself, without starting a program.
//!
//! In plain words: to know whether something is working, the router knocks.
//! It can knock on a door (open a TCP connection and close it again), ask a
//! web server for a page and read only the first line of its reply, or ask a
//! name server for one name. Each knock has one time limit for the whole
//! knock, from the first byte sent to the last byte read (the health
//! checks' "Wait for an answer"), sends a few bytes and reads at most
//! [`MOST_READ`] bytes back. A server that answers slowly, a byte at a time,
//! or a stray packet that is not the answer, can never make a knock last
//! longer than its limit.
//!
//! Expert terms: a TCP connect test (SYN, SYN/ACK, close); an HTTP/1.1 `GET`
//! whose status line is read (RFC 9110, RFC 9112), plain HTTP only (HTTPS
//! needs a TLS library, which this pure-Rust build does not carry); a DNS
//! query for one A record over UDP (RFC 1035, section 4), with a random
//! query id and the reply's id, flags and question count checked; and one
//! PTR question (RFC 1035 3.5, the name of an address), read the same way,
//! whose first PTR answer is read as plain DNS letters.
//!
//! What is read: nothing from the machine. What it changes: nothing. A probe
//! leaves by the main routing table (the router's default road): binding a
//! socket to one interface (`SO_BINDTODEVICE`) needs a system call the Rust
//! standard library does not offer without `unsafe` code. The health-checks
//! job uses the `ping -I <interface>` program when a test must leave through
//! one uplink.
//!
//! The answer is text the health-checks job reads: `"12"` (milliseconds) for
//! TCP, `"200 34"` for HTTP, `"NOERROR 1 9"` for DNS (the reply code, the
//! number of answers, the milliseconds). A probe whose target is not well
//! formed ([`Probe::well_formed`]) is refused before a byte is sent.

use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, UdpSocket};
use std::time::{Duration, Instant};

use wick_core::{Answer, Probe};

/// The most bytes a probe reads back: enough for an HTTP status line or a
/// DNS reply to one question, and no more.
pub const MOST_READ: usize = 1024;

/// What the web probe says it is (some servers refuse requests without one).
const USER_AGENT: &str = "wick-router-health-check";

/// Do the probe on the real network.
pub fn run(probe: &Probe) -> Answer {
    if !probe.well_formed() {
        return Answer::Failed(format!("Refused: `{}` is not a well-formed probe.", probe.shown()));
    }
    let started = Instant::now();
    let deadline = started + Duration::from_millis(u64::from(probe.timeout_ms()));
    let result = match probe {
        Probe::Tcp { address, .. } => {
            time_left(deadline).and_then(|left| TcpStream::connect_timeout(address, left).map(|_| String::new()).map_err(|e| e.to_string()))
        }
        Probe::Http { address, host, path, .. } => http_status(address, host, path, deadline),
        Probe::Dns { server, name, .. } => dns_answer(server, name, deadline),
        Probe::Name { server, address, .. } => name_answer(server, address, deadline),
    };
    let ms = started.elapsed().as_millis();
    match result {
        Ok(said) if said.is_empty() => Answer::Text(ms.to_string()),
        Ok(said) => Answer::Text(format!("{said} {ms}")),
        Err(why) => Answer::Failed(format!("{} failed after {ms} ms: {why}", probe.shown())),
    }
}

/// The simulated board's answer: the board itself (its home address and
/// loopback) answers every probe at once; nothing else answers, because the
/// simulated board has no network. Hand-written (synthetic), so tests and
/// the laptop show a check that is up and one that is down.
pub fn simulated(probe: &Probe) -> Answer {
    if !probe.well_formed() {
        return Answer::Failed(format!("Refused: `{}` is not a well-formed probe.", probe.shown()));
    }
    let target = match probe {
        Probe::Tcp { address, .. } | Probe::Http { address, .. } => address,
        Probe::Dns { server, .. } | Probe::Name { server, .. } => server,
    };
    let own = target.ip().is_loopback() || target.ip() == std::net::IpAddr::from([10, 77, 0, 1]);
    match (own, probe) {
        (false, _) => Answer::Failed(format!("{} failed: the simulated board has no network beyond itself.", probe.shown())),
        (true, Probe::Tcp { .. }) => Answer::Text("1".into()),
        (true, Probe::Http { .. }) => Answer::Text("200 2".into()),
        (true, Probe::Dns { .. }) => Answer::Text("NOERROR 1 1".into()),
        // The lab's name server knows no device by its address: the lab
        // reads the names from its lease file.
        (true, Probe::Name { .. }) => Answer::Text("NXDOMAIN 1".into()),
    }
}

/// The time left before the deadline; an error when there is none, so a
/// knock never waits past its limit (and never asks the system for a
/// zero timeout, which means "wait for ever" to some calls).
fn time_left(deadline: Instant) -> Result<Duration, String> {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err("no whole answer within the time limit".to_string());
    }
    Ok(left)
}

/// A read that ran out of time says so in plain words (the system calls it
/// "would block" or "timed out", depending on the system).
fn waited_too_long(error: std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => "no whole answer within the time limit".to_string(),
        _ => error.to_string(),
    }
}

/// Send one `GET` and return the status code. Reads only until the status
/// line is whole, and never past the deadline.
fn http_status(address: &SocketAddr, host: &str, path: &str, deadline: Instant) -> Result<String, String> {
    let mut stream = TcpStream::connect_timeout(address, time_left(deadline)?).map_err(|e| e.to_string())?;
    stream.set_write_timeout(Some(time_left(deadline)?)).map_err(|e| e.to_string())?;
    let request = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: {USER_AGENT}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).map_err(|e| e.to_string())?;
    let mut reply = Vec::new();
    let mut chunk = [0u8; MOST_READ];
    while reply.len() < MOST_READ && !reply.contains(&b'\n') {
        stream.set_read_timeout(Some(time_left(deadline)?)).map_err(|e| e.to_string())?;
        let room = MOST_READ - reply.len();
        match stream.read(&mut chunk[..room]).map_err(waited_too_long)? {
            0 => break,
            read => reply.extend_from_slice(&chunk[..read]),
        }
    }
    status_code(&reply).ok_or_else(|| "the reply did not start with an HTTP status line".to_string())
}

/// `HTTP/1.1 200 OK` -> `200`.
fn status_code(reply: &[u8]) -> Option<String> {
    let line = reply.split(|b| *b == b'\n').next()?;
    let line = std::str::from_utf8(line).ok()?.trim_end();
    let mut words = line.split(' ');
    let version = words.next()?;
    let code = words.next()?;
    (version.starts_with("HTTP/1.") && code.len() == 3 && code.chars().all(|c| c.is_ascii_digit())).then(|| code.to_string())
}

/// Ask for one A record; return `<reply code> <answers>`. Packets that are
/// not the answer are skipped, but the deadline holds for all of them.
fn dns_answer(server: &SocketAddr, name: &str, deadline: Instant) -> Result<String, String> {
    let id = query_id()?;
    let query = dns_query(id, name).ok_or_else(|| format!("{name} cannot be written as a DNS question"))?;
    ask_once(server, &query, deadline, |reply| read_reply(reply, id))
}

/// Ask for the name of an address (one PTR record); return `<reply code>`,
/// then the name when the reply holds one.
fn name_answer(server: &SocketAddr, address: &IpAddr, deadline: Instant) -> Result<String, String> {
    let id = query_id()?;
    let query = question(id, &reverse_name(address), TYPE_PTR).ok_or_else(|| format!("{address} cannot be written as a DNS question"))?;
    ask_once(server, &query, deadline, |reply| {
        let said = read_reply(reply, id)?;
        let code = said.split(' ').next().unwrap_or("OTHER");
        Some(match first_ptr(reply) {
            Some(name) if code == "NOERROR" => format!("{code} {name}"),
            _ => code.to_string(),
        })
    })
}

/// Send one question and wait for the reply `read` accepts. Packets that are
/// not it are skipped, but the deadline holds for all of them.
fn ask_once(server: &SocketAddr, query: &[u8], deadline: Instant, read: impl Fn(&[u8]) -> Option<String>) -> Result<String, String> {
    let local: SocketAddr = if server.is_ipv4() { SocketAddr::from(([0, 0, 0, 0], 0)) } else { SocketAddr::from(([0u16; 8], 0)) };
    let socket = UdpSocket::bind(local).map_err(|e| e.to_string())?;
    socket.send_to(query, server).map_err(|e| e.to_string())?;
    let mut reply = [0u8; MOST_READ];
    loop {
        socket.set_read_timeout(Some(time_left(deadline)?)).map_err(|e| e.to_string())?;
        let (length, from) = socket.recv_from(&mut reply).map_err(waited_too_long)?;
        // Only the server asked may answer, and only to this question.
        if from == *server {
            if let Some(said) = read(&reply[..length]) {
                return Ok(said);
            }
        }
    }
}

/// A query id nobody can guess in advance (a fresh one each time, from the
/// kernel's random source), so a stray or forged packet is not taken for
/// the answer. Randomness only ever comes from the operating system: when
/// `/dev/urandom` cannot be read, the probe fails instead of using the clock
/// (a time-based id can be guessed, which is what spoofed answers need).
fn query_id() -> Result<u16, String> {
    let mut bytes = [0u8; 2];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(|e| format!("no random query id could be made (/dev/urandom: {e})"))?;
    Ok(u16::from_be_bytes(bytes))
}

/// A DNS query (RFC 1035, 4.1): header with recursion desired, one
/// question, type A, class IN. `None` when a label is empty or too long.
pub fn dns_query(id: u16, name: &str) -> Option<Vec<u8>> {
    question(id, name, TYPE_A)
}

/// The question types asked (RFC 1035, 3.2.2).
const TYPE_A: u16 = 1;
const TYPE_PTR: u16 = 12;

/// The name an address is asked by (RFC 1035 3.5; RFC 3596 2.5):
/// `203.0.77.10.in-addr.arpa`, or IPv6's nibbles under `ip6.arpa`.
pub fn reverse_name(address: &IpAddr) -> String {
    match address {
        IpAddr::V4(v4) => {
            let [a, b, c, d] = v4.octets();
            format!("{d}.{c}.{b}.{a}.in-addr.arpa")
        }
        IpAddr::V6(v6) => {
            let nibbles: Vec<String> =
                v6.octets().iter().rev().flat_map(|byte| [byte & 0x0f, byte >> 4]).map(|n| format!("{n:x}")).collect();
            format!("{}.ip6.arpa", nibbles.join("."))
        }
    }
}

/// The name in the reply's first PTR answer, read as plain DNS letters
/// (RFC 1035 4.1.4: a name may end in a pointer to one written earlier).
/// `None` when there is none, or it is not letters, digits, `-` and `.`.
pub fn first_ptr(reply: &[u8]) -> Option<String> {
    let mut at = skip_name(reply, 12)? + 4;
    for _ in 0..u16::from_be_bytes([*reply.get(6)?, *reply.get(7)?]) {
        at = skip_name(reply, at)?;
        let kind = u16::from_be_bytes([*reply.get(at)?, *reply.get(at + 1)?]);
        let length = usize::from(u16::from_be_bytes([*reply.get(at + 8)?, *reply.get(at + 9)?]));
        if kind == TYPE_PTR {
            let name = read_name(reply, at + 10)?;
            return (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')).then_some(name);
        }
        at += 10 + length;
    }
    None
}

/// Where the name written at `at` ends.
fn skip_name(packet: &[u8], mut at: usize) -> Option<usize> {
    loop {
        let length = *packet.get(at)?;
        match length {
            0 => return Some(at + 1),
            l if l & 0xc0 == 0xc0 => return Some(at + 2),
            l => at += 1 + usize::from(l),
        }
    }
}

/// The name written at `at`, following pointers; at most as many steps as
/// the packet has bytes, so a loop of pointers ends.
fn read_name(packet: &[u8], mut at: usize) -> Option<String> {
    let mut labels: Vec<String> = Vec::new();
    for _ in 0..packet.len() {
        let length = *packet.get(at)?;
        match length {
            0 => return Some(labels.join(".")),
            l if l & 0xc0 == 0xc0 => at = usize::from(u16::from_be_bytes([l & 0x3f, *packet.get(at + 1)?])),
            l => {
                let label = packet.get(at + 1..at + 1 + usize::from(l))?;
                labels.push(String::from_utf8_lossy(label).into_owned());
                at += 1 + usize::from(l);
            }
        }
    }
    None
}

/// One question of type `kind`, class IN, with recursion desired.
fn question(id: u16, name: &str, kind: u16) -> Option<Vec<u8>> {
    const LABEL_MOST: usize = 63;
    let mut packet = Vec::with_capacity(name.len() + 18);
    packet.extend_from_slice(&id.to_be_bytes());
    packet.extend_from_slice(&[0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0]);
    for label in name.trim_end_matches('.').split('.') {
        if label.is_empty() || label.len() > LABEL_MOST {
            return None;
        }
        packet.push(label.len() as u8);
        packet.extend_from_slice(label.as_bytes());
    }
    packet.push(0);
    packet.extend_from_slice(&kind.to_be_bytes());
    packet.extend_from_slice(&[0, 1]);
    Some(packet)
}

/// Read a reply's header: it must be a reply (QR set) to our id with one
/// question. Returns `<reply code> <answer count>`.
pub fn read_reply(reply: &[u8], id: u16) -> Option<String> {
    if reply.len() < 12 || u16::from_be_bytes([reply[0], reply[1]]) != id || reply[2] & 0x80 == 0 {
        return None;
    }
    if u16::from_be_bytes([reply[4], reply[5]]) != 1 {
        return None;
    }
    let code = match reply[3] & 0x0f {
        0 => "NOERROR",
        1 => "FORMERR",
        2 => "SERVFAIL",
        3 => "NXDOMAIN",
        4 => "NOTIMP",
        5 => "REFUSED",
        _ => "OTHER",
    };
    let answers = u16::from_be_bytes([reply[6], reply[7]]);
    Some(format!("{code} {answers}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_an_address_is_asked_backwards_and_read_through_a_pointer() {
        assert_eq!(reverse_name(&IpAddr::from([10, 77, 0, 203])), "203.0.77.10.in-addr.arpa");
        assert!(reverse_name(&"2001:db8::1".parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))).starts_with("1.0.0.0.0.0.0.0"));
        // Synthetic reply: one question, one PTR answer whose owner name is
        // a pointer to the question (0xc00c) and whose name is "pixel-9".
        let mut reply = question(7, "203.0.77.10.in-addr.arpa", TYPE_PTR).unwrap_or_default();
        reply[2] = 0x81;
        reply[3] = 0x80;
        reply[7] = 1;
        reply.extend_from_slice(&[0xc0, 0x0c, 0, 12, 0, 1, 0, 0, 0, 0, 0, 9, 7]);
        reply.extend_from_slice(b"pixel-9\x00");
        assert_eq!(first_ptr(&reply).as_deref(), Some("pixel-9"));
        assert_eq!(read_reply(&reply, 7).as_deref(), Some("NOERROR 1"));
        // A name with a character DNS letters never hold is not taken.
        let last = reply.len() - 2;
        reply[last] = b'\n';
        assert_eq!(first_ptr(&reply), None);
    }

    #[test]
    fn a_dns_question_is_written_as_labels() {
        let packet = dns_query(0x1234, "example.com").unwrap_or_default();
        assert_eq!(&packet[..2], &[0x12, 0x34]);
        assert_eq!(&packet[12..], b"\x07example\x03com\x00\x00\x01\x00\x01");
        assert_eq!(dns_query(1, "a..b"), None);
    }

    #[test]
    fn only_a_reply_to_our_question_counts() {
        let mut reply = vec![0x12, 0x34, 0x81, 0x80, 0, 1, 0, 2, 0, 0, 0, 0];
        assert_eq!(read_reply(&reply, 0x1234).as_deref(), Some("NOERROR 2"));
        assert_eq!(read_reply(&reply, 0x9999), None, "another id is not our answer");
        reply[2] = 0x01;
        assert_eq!(read_reply(&reply, 0x1234), None, "a question is not a reply");
        let refused = [0x12, 0x34, 0x81, 0x85, 0, 1, 0, 0, 0, 0, 0, 0];
        assert_eq!(read_reply(&refused, 0x1234).as_deref(), Some("REFUSED 0"));
    }

    #[test]
    fn only_a_real_status_line_is_a_status() {
        assert_eq!(status_code(b"HTTP/1.1 204 No Content\r\n\r\n").as_deref(), Some("204"));
        assert_eq!(status_code(b"SSH-2.0-OpenSSH_9.6\r\n"), None);
        assert_eq!(status_code(b"HTTP/1.1 2000 x\r\n"), None);
    }

    #[test]
    fn a_tcp_probe_to_a_listening_port_answers_with_its_time() {
        let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:0") else { return };
        let Ok(address) = listener.local_addr() else { return };
        let answer = run(&Probe::Tcp { address, timeout_ms: 2000 });
        assert!(matches!(answer, Answer::Text(ms) if ms.parse::<u64>().is_ok()));
    }

    #[test]
    fn an_http_probe_reads_only_the_status() {
        let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:0") else { return };
        let Ok(address) = listener.local_addr() else { return };
        let server = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 512];
                let _ = stream.read(&mut request);
                let _ = stream.write_all(b"HTTP/1.1 503 Busy\r\nContent-Length: 0\r\n\r\n");
            }
        });
        let answer = run(&Probe::Http { address, host: "router.lan".into(), path: "/".into(), timeout_ms: 2000 });
        let _ = server.join();
        assert!(matches!(answer, Answer::Text(said) if said.starts_with("503 ")));
    }

    /// How long a test allows past the limit before calling it a hang (the
    /// machine running the tests may be busy).
    const SLACK: Duration = Duration::from_millis(700);

    #[test]
    fn a_web_server_that_answers_a_byte_at_a_time_cannot_stretch_the_time_limit() {
        let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:0") else { return };
        let Ok(address) = listener.local_addr() else { return };
        let server = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 512];
                let _ = stream.read(&mut request);
                for byte in b"HTTP/1.1 200 OK but very slowly" {
                    if stream.write_all(&[*byte]).is_err() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(60));
                }
            }
        });
        let started = Instant::now();
        let answer = run(&Probe::Http { address, host: "router.lan".into(), path: "/".into(), timeout_ms: 300 });
        let took = started.elapsed();
        let _ = server.join();
        assert!(matches!(&answer, Answer::Failed(why) if why.contains("time limit")), "{answer:?}");
        assert!(took < Duration::from_millis(300) + SLACK, "took {took:?}");
    }

    #[test]
    fn stray_packets_cannot_stretch_a_name_servers_time_limit() {
        let Ok(stray) = UdpSocket::bind("127.0.0.1:0") else { return };
        let Ok(server) = stray.local_addr() else { return };
        let sender = std::thread::spawn(move || {
            let mut question = [0u8; 512];
            let Ok((_, asker)) = stray.recv_from(&mut question) else { return };
            for _ in 0..20 {
                // Not an answer: a reply to another question id.
                let _ = stray.send_to(&[0, 0, 0x81, 0x80, 0, 1, 0, 0, 0, 0, 0, 0], asker);
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        let started = Instant::now();
        let answer = run(&Probe::Dns { server, name: "example.com".into(), timeout_ms: 300 });
        let took = started.elapsed();
        let _ = sender.join();
        assert!(matches!(&answer, Answer::Failed(why) if why.contains("time limit")), "{answer:?}");
        assert!(took < Duration::from_millis(300) + SLACK, "took {took:?}");
    }

    #[test]
    fn a_probe_with_a_bad_target_is_refused_before_anything_is_sent() {
        let probe = Probe::Http {
            address: SocketAddr::from(([127, 0, 0, 1], 80)),
            host: "x\r\nEvil: 1".into(),
            path: "/".into(),
            timeout_ms: 1000,
        };
        assert!(matches!(run(&probe), Answer::Failed(why) if why.starts_with("Refused")));
    }

    #[test]
    fn the_simulated_board_answers_for_itself_only() {
        let own = Probe::Dns { server: SocketAddr::from(([10, 77, 0, 1], 53)), name: "example.com".into(), timeout_ms: 1000 };
        assert_eq!(simulated(&own), Answer::Text("NOERROR 1 1".into()));
        let far = Probe::Tcp { address: SocketAddr::from(([1, 1, 1, 1], 443)), timeout_ms: 1000 };
        assert!(matches!(simulated(&far), Answer::Failed(_)));
    }
}
