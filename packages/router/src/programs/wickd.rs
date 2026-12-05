//! `wickd` itself, as a program a plan may run: its version, and the two
//! small jobs it does for a plan step when the board has no program that
//! does them.
//!
//! In plain words: sometimes a page needs one small thing done that no
//! program on the board does. Waking a sleeping computer is one: it needs a
//! "magic packet" sent on the home network, and the board has no
//! Wake-on-LAN program (`etherwake`, `wakeonlan`: not installed, recorded
//! 2026-12-01). So wickd does it itself, as `wickd wake <MAC> <broadcast>`.
//! A plan names that command like any other: the page shows it, the root
//! helper checks it against the way's declaration, and the journal keeps it.
//! The same goes for the usage job's daily snapshot of the link counters
//! (`wickd usage-snapshot <months>`), whose words stay the same every day,
//! so a timetable line approved once can run it each night.
//!
//! - [`version`]: the version and the commit it was built from (round 2
//!   board finding BD-07): `wickd --version`, the System page, MCP's
//!   `serverInfo`.
//! - [`wake_command`], [`magic_packet`], [`send_wake`]: Wake-on-LAN.
//! - [`snapshot_command`], [`take_snapshot`]: the link counters' history.
//! - [`HEALTH_RESULTS`]: the health checks' results file wickd's health tick
//!   writes, which the health checks job shows and load balancing reads
//!   with a look of its own (named here once, so neither job imports the
//!   other: A33, round-3 CD3-02).
//!
//! Expert terms: Wake-on-LAN's magic packet (AMD, "Magic Packet Technology",
//! white paper 20213, 1995): six bytes 0xFF, then the target's hardware
//! address sixteen times, 102 bytes, sent here as one UDP datagram to the
//! home network's directed broadcast address (RFC 919, RFC 922), port 9
//! (the discard port, RFC 863, which nothing answers). The network card
//! matches the pattern anywhere in the frame, so UDP carries it as well as
//! a raw Ethernet frame would, and needs no raw socket. Link counters:
//! `/proc/net/dev` (proc(5)), bytes received and sent per interface since
//! it came up.
//!
//! What this file does on the machine: [`send_wake`] opens one UDP socket
//! and sends one datagram; [`take_snapshot`] reads `/proc/net/dev` and the
//! history file, and writes the history file whole. Both run only as the
//! `wickd` program a plan step names (`server/src/cli.rs`), never on a look.

use std::fmt::Write as _;
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};

use wick_core::{Allow, Command};

use crate::net::Mac;

/// The health checks' latest results, written by wickd's health tick
/// (`server/src/health.rs`); shape: the health checks job's `StateFile`.
pub const HEALTH_RESULTS: &str = "/var/lib/wick/health/state.json";

/// Where the units install wickd (`server/systemd/*.service`).
pub const PATH: &str = "/usr/local/bin/wickd";

/// The version and the commit this wickd was built from, as `0.1.0 (commit
/// 3f1c2a9b7d10)`. The commit is written down at build time by
/// `packages/router/build.rs`; a build without git says so.
pub fn version() -> String {
    let commit = option_env!("WICK_COMMIT").map_or_else(|| "commit not recorded at build".to_string(), |c| format!("commit {c}"));
    format!("{} ({commit})", env!("CARGO_PKG_VERSION"))
}

/// The public key a wickd release must be signed with (parity.md 3.3 row 99), pinned in
/// the program at build time, as the one key line of minisign's public key
/// file (`RWQ...`, base64). `None` today: the owner has not made the release
/// key yet (docs/release-signing.md, "The owner's one step"), so wickd
/// refuses to update itself, and says so. While it is `None`, `wickd
/// verify-release` reads the key from the root-owned file
/// `/etc/wick/release.pub` instead. The check itself is built
/// (`crate::release`): Ed25519 over the release's BLAKE2b-512, a signed note
/// with its version and target, the key id, never older than installed. Not
/// built yet: the fetch over HTTPS, `wickd.previous` and the swap with the
/// keep window (docs/manual/software.md, "wickd updating itself").
pub const RELEASE_SIGNING_KEY: Option<&str> = None;

// ---- Wake-on-LAN ------------------------------------------------------------

/// `wickd wake <MAC> <broadcast address>`: send one magic packet.
pub const WAKE: Allow = Allow::Program { program: PATH, args: &["wake", "?", "?"] };

/// The UDP port the packet goes to: 9, the discard port (RFC 863), which
/// nothing on a home network answers; the card reads the pattern anyway.
pub const WAKE_PORT: u16 = 9;

/// How many times the hardware address is repeated after the six 0xFF
/// bytes (AMD's Magic Packet white paper).
const WAKE_REPEATS: usize = 16;

/// The magic packet's length: 6 + 16 x 6 bytes.
pub const MAGIC_PACKET_BYTES: usize = 6 + WAKE_REPEATS * 6;

/// The plan step's command: wake `mac` through the broadcast address of
/// its home network.
pub fn wake_command(mac: Mac, broadcast: Ipv4Addr) -> Command {
    Command::program_with(PATH, vec!["wake".into(), mac.to_string(), broadcast.to_string()])
}

/// Six bytes 0xFF, then the hardware address sixteen times.
pub fn magic_packet(mac: Mac) -> [u8; MAGIC_PACKET_BYTES] {
    let mut packet = [0xFF; MAGIC_PACKET_BYTES];
    for copy in 0..WAKE_REPEATS {
        let at = 6 + copy * 6;
        packet[at..at + 6].copy_from_slice(&mac.bytes());
    }
    packet
}

/// Read `wickd wake`'s two words strictly: a device's own hardware address
/// and an IPv4 address that is a broadcast address (its last byte odd, so
/// never a network's first address; neither every address nor loopback).
pub fn wake_words(mac: &str, broadcast: &str) -> Result<(Mac, Ipv4Addr), String> {
    let mac = Mac::parse(mac)?;
    let broadcast: Ipv4Addr = broadcast.parse().map_err(|_| format!("\"{broadcast}\" is not an IPv4 address."))?;
    if broadcast.is_unspecified() || broadcast.is_loopback() || broadcast.is_multicast() || broadcast.octets()[3] & 1 == 0 {
        return Err(format!("{broadcast} is not the broadcast address of a home network."));
    }
    Ok((mac, broadcast))
}

/// Send the magic packet for `mac` to `broadcast`, port [`WAKE_PORT`].
/// One datagram from any local address; the kernel sends it out of the
/// network that holds `broadcast`.
pub fn send_wake(mac: Mac, broadcast: Ipv4Addr) -> Result<String, String> {
    let socket = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)).map_err(|e| format!("Could not open a UDP socket: {e}."))?;
    socket.set_broadcast(true).map_err(|e| format!("Could not allow broadcast on the socket: {e}."))?;
    let to = SocketAddrV4::new(broadcast, WAKE_PORT);
    let sent = socket.send_to(&magic_packet(mac), to).map_err(|e| format!("Could not send the wake-up packet to {to}: {e}."))?;
    if sent != MAGIC_PACKET_BYTES {
        return Err(format!("Only {sent} of {MAGIC_PACKET_BYTES} bytes of the wake-up packet were sent."));
    }
    Ok(format!("Sent a wake-up packet for {mac} to {to}.\n"))
}

// ---- The link counters' history ---------------------------------------------

/// `wickd usage-snapshot <months>`: add today's link counters to the
/// history file and forget lines older than `<months>`.
pub const SNAPSHOT: Allow = Allow::Program { program: PATH, args: &["usage-snapshot", "?"] };

/// The history file: one line per interface per snapshot,
/// `<unix seconds> <interface> <bytes received> <bytes sent>`. Written by
/// [`take_snapshot`] (as root, through the helper, owner-only: what each
/// link carried is the household's business), read by the usage job
/// through the helper.
pub const HISTORY_FILE: &str = "/var/lib/wick/usage/history";

/// The kernel's link counters (proc(5), `/proc/net/dev`).
pub const LINK_COUNTERS_FILE: &str = "/proc/net/dev";

/// The most lines the history keeps whatever the months say, so the file
/// stays far below wickd's answer limit: about 30 interfaces a day for 25
/// months.
pub const HISTORY_MOST_LINES: usize = 25_000;

/// The seconds in one month as the history counts it (30 days).
pub const MONTH_SECONDS: u64 = 30 * 86_400;

/// The plan step's command.
pub fn snapshot_command(months: u32) -> Command {
    Command::program_with(PATH, vec!["usage-snapshot".into(), months.to_string()])
}

/// One interface's totals at one moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sample {
    /// Seconds since 1970 (UTC).
    pub at: u64,
    pub interface: String,
    pub received: u64,
    pub sent: u64,
}

/// Read `/proc/net/dev`: two heading lines, then `name: rx_bytes ... (8
/// numbers) tx_bytes ...`. Loopback is left out; a line not in that shape
/// is skipped.
pub fn parse_link_counters(text: &str, at: u64) -> Vec<Sample> {
    text.lines()
        .filter_map(|line| {
            let (name, numbers) = line.split_once(':')?;
            let name = name.trim();
            let numbers: Vec<u64> = numbers.split_whitespace().map(|n| n.parse().ok()).collect::<Option<_>>()?;
            let plain = crate::net::is_interface_name(name) && name != "lo" && numbers.len() >= 16;
            plain.then(|| Sample { at, interface: name.to_string(), received: numbers[0], sent: numbers[8] })
        })
        .collect()
}

/// Read the history file; lines not in its shape are skipped.
pub fn parse_history(text: &str) -> Vec<Sample> {
    text.lines()
        .filter_map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            let [at, interface, received, sent] = words.as_slice() else { return None };
            let sample = Sample {
                at: at.parse().ok()?,
                interface: interface.to_string(),
                received: received.parse().ok()?,
                sent: sent.parse().ok()?,
            };
            crate::net::is_interface_name(interface).then_some(sample)
        })
        .collect()
}

/// The history with `now`'s samples added, lines older than `months`
/// forgotten, and at most [`HISTORY_MOST_LINES`] kept (the newest).
pub fn history_text(old: &[Sample], now: &[Sample], months: u32, at: u64) -> String {
    let oldest = at.saturating_sub(u64::from(months).saturating_mul(MONTH_SECONDS));
    let kept: Vec<&Sample> = old.iter().chain(now).filter(|s| s.at >= oldest && s.at <= at).collect();
    let mut text = String::new();
    for s in kept.iter().skip(kept.len().saturating_sub(HISTORY_MOST_LINES)) {
        let _ = writeln!(text, "{} {} {} {}", s.at, s.interface, s.received, s.sent);
    }
    text
}

/// The earliest time a snapshot is believed: 2026-01-01. The board has no
/// battery clock and reads 1970 until it has synced (docs/standard.md
/// L-08); a snapshot then would date every line wrong.
pub const CLOCK_SET_AFTER: u64 = 1_767_225_600;

/// Take a snapshot: read the counters and the history, write the history
/// back whole (a new file renamed over the old one). Refused while the
/// clock is plainly unset.
pub fn take_snapshot(months: u32, at: u64) -> Result<String, String> {
    if at < CLOCK_SET_AFTER {
        return Err("The clock is not set (it reads before 2026), so no snapshot was taken; it is taken once the time is synced.".into());
    }
    if months == 0 {
        return Err("Keep at least one month of history.".into());
    }
    let counters = std::fs::read_to_string(LINK_COUNTERS_FILE).map_err(|e| format!("Could not read {LINK_COUNTERS_FILE}: {e}."))?;
    let now = parse_link_counters(&counters, at);
    let old = match std::fs::read_to_string(HISTORY_FILE) {
        Ok(text) => parse_history(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(format!("Could not read {HISTORY_FILE}: {e}.")),
    };
    let text = history_text(&old, &now, months, at);
    crate::files::write_private(std::path::Path::new(HISTORY_FILE), &text)?;
    Ok(format!("Added {} interfaces' counters to {HISTORY_FILE}.\n", now.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mac() -> Mac {
        Mac::parse("02:00:00:00:00:0d").unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn a_magic_packet_is_six_ff_then_the_address_sixteen_times() {
        let packet = magic_packet(mac());
        assert_eq!(packet.len(), 102);
        assert_eq!(&packet[..6], &[0xFF; 6]);
        for copy in packet[6..].chunks(6) {
            assert_eq!(copy, &[0x02, 0, 0, 0, 0, 0x0d]);
        }
    }

    #[test]
    fn the_wake_command_is_the_declared_shape() {
        let command = wake_command(mac(), Ipv4Addr::new(10, 77, 0, 255));
        assert_eq!(command.shown(), "/usr/local/bin/wickd wake 02:00:00:00:00:0d 10.77.0.255");
    }

    #[test]
    fn wake_takes_only_a_devices_own_address_and_a_broadcast_address() {
        assert!(wake_words("02:00:00:00:00:0d", "10.77.0.255").is_ok());
        assert!(wake_words("ff:ff:ff:ff:ff:ff", "10.77.0.255").is_err(), "a group address");
        assert!(wake_words("02:00:00:00:00:0d", "10.77.0.0").is_err(), "a network's first address");
        assert!(wake_words("02:00:00:00:00:0d", "127.0.0.255").is_err(), "loopback");
        assert!(wake_words("02:00:00:00:00:0d", "0.0.0.0").is_err());
        assert!(wake_words("02:00:00:00:00:0d", "example.com").is_err());
    }

    #[test]
    fn a_wake_packet_reaches_a_listener_as_102_bytes() {
        // Sent to loopback's own address here (a test machine has no home
        // network); the function is the same one `wickd wake` calls.
        let listener = UdpSocket::bind("127.0.0.1:0").unwrap_or_else(|e| panic!("{e}"));
        let at = listener.local_addr().unwrap_or_else(|e| panic!("{e}"));
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap_or_else(|e| panic!("{e}"));
        socket.send_to(&magic_packet(mac()), at).unwrap_or_else(|e| panic!("{e}"));
        let mut got = [0u8; 200];
        let (n, _) = listener.recv_from(&mut got).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(n, MAGIC_PACKET_BYTES);
        assert_eq!(&got[..n], &magic_packet(mac())[..]);
    }

    #[test]
    fn the_link_counters_read_bytes_received_and_sent_and_skip_loopback() {
        let samples = parse_link_counters(&crate::programs::fixture("proc-net-dev.txt"), CLOCK_SET_AFTER);
        assert!(samples.iter().all(|s| s.interface != "lo"));
        let radio = samples.iter().find(|s| s.interface == "wlp3s0");
        assert_eq!(radio.map(|s| (s.received, s.sent)), Some((318_849_442_341, 9_898_208_362)));
    }

    #[test]
    fn the_history_forgets_lines_older_than_the_months_kept() {
        let at = CLOCK_SET_AFTER + 400 * 86_400;
        let sample = |days_ago: u64| Sample { at: at - days_ago * 86_400, interface: "br-wick".into(), received: 1, sent: 2 };
        let text = history_text(&[sample(100), sample(20)], &[sample(0)], 2, at);
        let back = parse_history(&text);
        assert_eq!(back.len(), 2, "100 days ago is older than two months: {text}");
        assert_eq!(back[1].at, at);
    }

    #[test]
    fn a_snapshot_is_refused_while_the_clock_reads_1970() {
        assert!(take_snapshot(12, 3_600).is_err_and(|e| e.contains("clock is not set")));
    }

    #[test]
    fn the_version_names_the_crate_version() {
        assert!(version().starts_with(env!("CARGO_PKG_VERSION")));
    }
}
