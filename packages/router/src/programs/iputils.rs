//! iputils: `ping` (does it answer?) and `tracepath` (which road does a
//! packet take?). The one reader of both: diagnostics asks them on demand,
//! the health checks ask `ping` on their clock.
//!
//! Both are asked as looks with fixed options and the target as one last
//! argument after `--`, so a target can never be read as an option (the
//! diagnostics job also checks it first: an address, or a
//! [`crate::net::DomainName`], never starting with `-`):
//!
//! - `ping -n -c <count> -w <seconds> -- <target>`: ICMP echo (RFC 792;
//!   ICMPv6, RFC 4443). `-n` prints numbers only (no reverse lookups);
//!   `-w` is a deadline for the whole run, so it always ends. ping exits 1
//!   when nothing answered and 2 on any other error; then wickd keeps only
//!   its error text, and [`ping_failed`] says which it was. The health
//!   checks add `-I <interface>` ([`ping_through`]), so a test of one uplink
//!   leaves by that uplink and not by whichever road the main table picks
//!   (docs/standard.md O-01). ICMP needs a raw or ping socket, which the
//!   standard library does not offer without `unsafe` code, so this stays a
//!   small program instead of a native probe.
//! - `tracepath -n -m <hops> -- <target>`: the road hop by hop, with the
//!   path MTU, without root (UDP probes with a rising TTL).
//!
//! Their output is text for people; these readers take only the lines whose
//! shape they know and skip the rest. They are tested against hand-written
//! (synthetic) answers in iputils 20240117's shapes: the board was not asked
//! to ping anyone when the fixtures were recorded.

use wick_core::{Allow, Look};

pub const READ_PING: Allow = Allow::Program { program: "ping", args: &["-n", "-c", "?", "-w", "?", "--", "?"] };
pub const READ_PING_THROUGH: Allow = Allow::Program { program: "ping", args: &["-n", "-c", "?", "-w", "?", "-I", "*", "--", "?"] };
pub const READ_TRACEPATH: Allow = Allow::Program { program: "tracepath", args: &["-n", "-m", "?", "--", "?"] };

/// `ping -n -c <count> -w <seconds> -- <target>`
pub fn ping(count: i64, seconds: i64, target: &str) -> Look {
    Look::command("ping", &["-n", "-c", &count.to_string(), "-w", &seconds.to_string(), "--", target])
}

/// What the board printed for this read, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] =
    &[super::Recorded { asks: || ping(1, 4, "192.168.8.1"), said: include_str!("../../fixtures/board/ping-uplink-router.txt") }];

/// `ping -n -c 1 -w <seconds> [-I <interface>] -- <address>`: one echo
/// request, leaving through `via` when given.
pub fn ping_through(address: &str, seconds: u64, via: Option<&str>) -> Look {
    let seconds = seconds.to_string();
    match via {
        Some(interface) => Look::command("ping", &["-n", "-c", "1", "-w", &seconds, "-I", interface, "--", address]),
        None => Look::command("ping", &["-n", "-c", "1", "-w", &seconds, "--", address]),
    }
}

/// The average round trip in whole milliseconds, when anything answered.
pub fn round_trip_ms(text: &str) -> Option<u64> {
    let pinged = parse_ping(text).filter(|p| p.answered > 0)?;
    let ms = pinged.average_ms.filter(|ms| ms.is_finite() && *ms >= 0.0)?;
    // A round trip fits in u64 milliseconds; the cast only drops the fraction.
    Some(ms.round() as u64)
}

/// `tracepath -n -m <hops> -- <target>`
pub fn tracepath(hops: i64, target: &str) -> Look {
    Look::command("tracepath", &["-n", "-m", &hops.to_string(), "--", target])
}

/// What one ping run says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pinged {
    pub sent: u32,
    pub answered: u32,
    /// The average round trip, in milliseconds.
    pub average_ms: Option<f64>,
}

/// Read ping's summary: `3 packets transmitted, 3 received, ...` and
/// `rtt min/avg/max/mdev = 1.1/2.2/3.3/0.4 ms`.
pub fn parse_ping(text: &str) -> Option<Pinged> {
    let summary = text.lines().find(|l| l.contains(" packets transmitted, "))?;
    let mut numbers = summary.split(',').filter_map(|part| part.split_whitespace().next()?.parse::<u32>().ok());
    let (sent, answered) = (numbers.next()?, numbers.next()?);
    let average_ms = text
        .lines()
        .find_map(|l| l.strip_prefix("rtt min/avg/max/mdev = ").or_else(|| l.strip_prefix("round-trip min/avg/max = ")))
        .and_then(|values| values.split('/').nth(1))
        .and_then(|avg| avg.trim().parse::<f64>().ok());
    Some(Pinged { sent, answered, average_ms })
}

/// What a failed ping means, from the failure sentence wickd made of it.
pub fn ping_failed(why: &str) -> String {
    if why.contains("(exit 1)") {
        "Nothing answered in time.".to_string()
    } else {
        format!("ping could not run: {why}")
    }
}

/// One hop of a tracepath.
#[derive(Clone, Debug, PartialEq)]
pub struct Hop {
    pub number: u32,
    /// The address that answered, or `None` for "no reply".
    pub address: Option<String>,
    pub ms: Option<f64>,
}

/// Read tracepath's hop lines (` 1:  192.168.8.1  1.234ms`), each hop once,
/// and its path MTU (`Resume: pmtu 1500 hops 3 back 3`).
pub fn parse_tracepath(text: &str) -> (Vec<Hop>, Option<u32>) {
    let mut hops: Vec<Hop> = Vec::new();
    let mut pmtu = None;
    for line in text.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("Resume: pmtu ") {
            pmtu = rest.split_whitespace().next().and_then(|v| v.parse().ok());
            continue;
        }
        let Some((number, rest)) = line.split_once(':') else { continue };
        let Ok(number) = number.parse::<u32>() else { continue };
        if hops.iter().any(|h| h.number == number) {
            continue;
        }
        let words: Vec<&str> = rest.split_whitespace().collect();
        let hop = match words.as_slice() {
            ["no", "reply", ..] => Hop { number, address: None, ms: None },
            [address, time, ..] if address.parse::<std::net::IpAddr>().is_ok() => {
                Hop { number, address: Some(address.to_string()), ms: time.strip_suffix("ms").and_then(|t| t.parse().ok()) }
            }
            _ => continue,
        };
        hops.push(hop);
    }
    (hops, pmtu)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Synthetic: iputils 20240117's shapes; the board was not asked.
    const PING: &str = "PING 9.9.9.9 (9.9.9.9) 56(84) bytes of data.\n64 bytes from 9.9.9.9: icmp_seq=1 ttl=58 time=21.4 ms\n\n--- 9.9.9.9 ping statistics ---\n3 packets transmitted, 3 received, 0% packet loss, time 2003ms\nrtt min/avg/max/mdev = 20.9/21.6/22.6/0.700 ms\n";
    const TRACE: &str = " 1?: [LOCALHOST]                      pmtu 1500\n 1:  192.168.8.1                                           2.345ms \n 1:  192.168.8.1                                           1.982ms \n 2:  no reply\n 3:  203.0.113.9                                          12.501ms asymm  4\n     Resume: pmtu 1500 hops 3 back 4 \n";

    #[test]
    fn ping_says_how_many_answered_and_how_fast() {
        assert_eq!(parse_ping(PING), Some(Pinged { sent: 3, answered: 3, average_ms: Some(21.6) }));
        assert_eq!(parse_ping("ping: -f: Name or service not known"), None);
    }

    #[test]
    fn a_ping_with_no_answer_is_told_apart_from_one_that_could_not_run() {
        assert_eq!(ping_failed("`ping -n -c 3 -w 5 -- 192.0.2.1` failed (exit 1): it said nothing"), "Nothing answered in time.");
        assert!(
            ping_failed("`ping ...` failed (exit 2): ping: nowhere.invalid: Name or service not known").starts_with("ping could not run")
        );
    }

    #[test]
    fn tracepath_gives_each_hop_once_and_the_path_mtu() {
        let (hops, pmtu) = parse_tracepath(TRACE);
        assert_eq!(hops.len(), 3);
        assert_eq!(hops[0], Hop { number: 1, address: Some("192.168.8.1".into()), ms: Some(2.345) });
        assert_eq!(hops[1].address, None, "no reply");
        assert_eq!(pmtu, Some(1500));
    }

    #[test]
    fn the_target_is_always_the_last_argument_after_a_double_dash() {
        assert_eq!(ping(3, 5, "example.com").shown(), "ping -n -c 3 -w 5 -- example.com");
        assert_eq!(tracepath(15, "2001:db8::1").shown(), "tracepath -n -m 15 -- 2001:db8::1");
        let via = ping_through("192.168.8.1", 4, Some("wlx020000000a90"));
        assert_eq!(via.shown(), "ping -n -c 1 -w 4 -I wlx020000000a90 -- 192.168.8.1");
        assert_eq!(ping_through("1.1.1.1", 4, None).shown(), "ping -n -c 1 -w 4 -- 1.1.1.1");
    }

    #[test]
    fn one_echo_gives_its_round_trip_in_whole_milliseconds() {
        assert_eq!(round_trip_ms(&crate::programs::fixture("ping-uplink-router.txt")), Some(3));
        assert_eq!(round_trip_ms(PING), Some(22));
        assert_eq!(round_trip_ms("1 packets transmitted, 0 received, 100% packet loss, time 0ms\n"), None);
    }
}
