//! `ping`: one echo request, and how long the answer took.
//!
//! The health checks send one ICMP echo request (RFC 792; ICMPv6, RFC 4443)
//! with iputils' `ping`, because opening an ICMP socket needs a system call
//! the Rust standard library does not offer without `unsafe` code. `-n`
//! prints addresses, never names (no lookup); `-c 1` sends one request;
//! `-W` is the time limit in whole seconds; `-I <interface>` makes the
//! request leave through that interface (a probe of one uplink must not
//! follow the main routing table).
//!
//! ```text
//! PING 192.168.8.1 (192.168.8.1) 56(84) bytes of data.
//! 64 bytes from 192.168.8.1: icmp_seq=1 ttl=64 time=3.42 ms
//! ```
//!
//! No answer makes `ping` exit with 1, which the machine reports as a
//! failure; only the time is read from a success.

use wick_core::{Allow, Look};

/// One request to an address, with a time limit in seconds.
pub const READ_PING: Allow = Allow::Program { program: "ping", args: &["-n", "-c", "1", "-W", "*", "?"] };

/// The same, leaving through one interface.
pub const READ_PING_VIA: Allow = Allow::Program { program: "ping", args: &["-n", "-c", "1", "-W", "*", "-I", "*", "?"] };

/// One echo request to `address`, through `via` when given.
pub fn ping(address: &str, seconds: u64, via: Option<&str>) -> Look {
    let seconds = seconds.to_string();
    match via {
        Some(interface) => Look::command("ping", &["-n", "-c", "1", "-W", &seconds, "-I", interface, address]),
        None => Look::command("ping", &["-n", "-c", "1", "-W", &seconds, address]),
    }
}

/// The round-trip time in whole milliseconds, from the first reply line.
pub fn parse_time(text: &str) -> Option<u64> {
    let after = text.lines().find(|l| l.contains(" bytes from "))?.split("time=").nth(1)?;
    let number = after.split_whitespace().next()?;
    let ms: f64 = number.parse().ok()?;
    (ms.is_finite() && ms >= 0.0).then(|| ms.round() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_round_trip_time_is_read_from_the_reply_line() {
        let text = crate::programs::fixture("ping-uplink-router.txt");
        assert_eq!(parse_time(&text), Some(3));
        assert_eq!(parse_time("64 bytes from 1.1.1.1: icmp_seq=1 ttl=57 time=12.6 ms"), Some(13));
    }

    #[test]
    fn a_reply_without_a_time_is_not_a_time() {
        assert_eq!(parse_time("PING 10.0.0.9 (10.0.0.9) 56(84) bytes of data.\n"), None);
        assert_eq!(parse_time("64 bytes from x: time=NaN ms"), None);
        assert_eq!(parse_time("64 bytes from x: time=-3 ms"), None);
    }

    #[test]
    fn a_bound_ping_names_its_interface_before_the_address() {
        assert_eq!(ping("192.168.8.1", 4, Some("wlx020000000a90")).shown(), "ping -n -c 1 -W 4 -I wlx020000000a90 192.168.8.1");
        assert_eq!(ping("1.1.1.1", 4, None).shown(), "ping -n -c 1 -W 4 1.1.1.1");
    }
}
