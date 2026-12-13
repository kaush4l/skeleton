//! Traffic shaping's own firewall table, `table inet wick_shaping`, shared
//! by both ways: a speed limit for one device (parity.md 3.3 row 70), and priority marks
//! by device or door (parity.md 3.3 row 71).
//!
//! In plain words: the queue on the uplink keeps the line smooth and shares
//! it fairly. Sometimes the owner wants more: "the kids' tablet never gets
//! more than 5 Mbit/s", or "video calls go first, the backup box last".
//! This table does both for traffic passing the router: a speed cap per
//! device, and a priority label on some traffic that the CAKE queue reads.
//!
//! Expert terms:
//!
//! - **Per-device limits** are policers, as LuCI's "QoS over Nftables"
//!   (nft-qos) writes them: `ip daddr <device> limit rate over <rate>
//!   bytes/second burst <bytes> bytes drop` (nft(8), LIMIT STATEMENT), one
//!   rule per device and direction in the forward hook, after address
//!   sharing has put the device's own address back on what comes in. A
//!   policer drops what is over the rate; TCP slows down by itself. It
//!   works the same with either way's queue. IPv4 only: a device's IPv6
//!   addresses change by themselves (privacy addresses, RFC 8981), and wick
//!   hands out no public IPv6 today.
//! - **Priority marks** set the DSCP field of what a home device sends out
//!   (RFC 2474): `ef` for voice (RFC 3246), `af41` for video (RFC 2597),
//!   `cs1` for bulk (RFC 4594's "low-priority data"; CAKE puts CS1 and LE,
//!   RFC 8622, in its Bulk tin). CAKE's `diffserv4` reads them into its four
//!   tins (tc-cake(8)). No packet mark is set: the brief keeps marks to
//!   `firewall::WICK_MARK_MASK`, and DSCP needs none. The HTB way has one
//!   queue, so it refuses marks (they would change nothing here).
//!
//! The table is checked with `nft -c -f` on a scratch copy, then loaded in
//! one `nft -f` (`programs/nft.rs`); empty lists remove it. Rated high like
//! every firewall table. A restart forgets it; at boot the job is planned
//! again from kept settings (`AtRestart::PlannedAgain`), which loads it.

use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Change, Problem, Step};

use super::{Settings, SLOWEST};
use crate::address_plan;
use crate::firewall::{Ports, Protocol};
use crate::programs::nft::{self, NewChain, OwnTable, TableState};

pub const TABLE: OwnTable =
    OwnTable { name: "wick_shaping", file: "/etc/wick/nftables/wick_shaping.nft", check_file: "/etc/wick/nftables/wick_shaping.check" };

/// What both ways may change for the table.
pub const CHANGES: [Change; 5] = [
    Change::low(Allow::File { path: TABLE.check_file }, "writes the limits and marks to a scratch copy that nothing loads"),
    Change::low(Allow::Program { program: "nft", args: &["-c", "-f", TABLE.check_file] }, "checks the scratch copy without loading it"),
    Change::high(Allow::File { path: TABLE.file }, "writes the per-device limits and priority marks, loaded again at boot"),
    Change::high(
        Allow::Program { program: "nft", args: &["-f", TABLE.file] },
        "loads the per-device limits and marks into the forward path; a limit set too low slows that device",
    ),
    Change::high(
        Allow::Program { program: "nft", args: &["destroy", "table", "inet", TABLE.name] },
        "removes every per-device limit and mark",
    ),
];

/// The most lines each list takes.
pub const MOST_LINES: usize = 64;

/// How much a policer lets through at once, in milliseconds of its rate:
/// enough for a burst of full packets, short enough to stay a limit.
const BURST_MS: u64 = 100;

/// The smallest burst, in bytes: ten full Ethernet frames.
const BURST_LEAST: u64 = 15_140;

/// One device's caps: `10.77.0.50 20000 5000` (download, upload, kbit/s; 0:
/// no cap that way).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DeviceLimit {
    pub device: Ipv4Addr,
    pub download_kbit: u32,
    pub upload_kbit: u32,
}

impl DeviceLimit {
    pub fn parse(line: &str) -> Result<DeviceLimit, String> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let [device, down, up] = words.as_slice() else {
            return Err("Write a device's address, its download and its upload limit in kbit/s: 10.77.0.50 20000 5000.".into());
        };
        let device: Ipv4Addr = device.parse().map_err(|_| format!("\"{device}\" is not an IPv4 address."))?;
        if !address_plan::is_private_v4(device.into()) {
            return Err(format!("{device} is not a home address (10.x, 172.16-31.x, 192.168.x)."));
        }
        let kbit = |w: &str| w.parse::<u32>().map_err(|_| format!("\"{w}\" is not a whole number of kbit/s."));
        let limit = DeviceLimit { device, download_kbit: kbit(down)?, upload_kbit: kbit(up)? };
        if limit.download_kbit == 0 && limit.upload_kbit == 0 {
            return Err(format!("{device}: give at least one limit above 0."));
        }
        Ok(limit)
    }
}

impl std::fmt::Display for DeviceLimit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {} {}", self.device, self.download_kbit, self.upload_kbit)
    }
}

impl TryFrom<String> for DeviceLimit {
    type Error = String;
    fn try_from(text: String) -> Result<DeviceLimit, String> {
        DeviceLimit::parse(&text)
    }
}

impl From<DeviceLimit> for String {
    fn from(limit: DeviceLimit) -> String {
        limit.to_string()
    }
}

/// A priority class, as CAKE's diffserv4 tins name them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    Voice,
    Video,
    Bulk,
}

impl Class {
    fn parse(word: &str) -> Result<Class, String> {
        match word {
            "voice" => Ok(Class::Voice),
            "video" => Ok(Class::Video),
            "bulk" => Ok(Class::Bulk),
            _ => Err(format!("\"{word}\" is not voice, video or bulk.")),
        }
    }

    fn word(self) -> &'static str {
        match self {
            Class::Voice => "voice",
            Class::Video => "video",
            Class::Bulk => "bulk",
        }
    }

    /// The DSCP name nftables sets (RFC 3246, RFC 2597, RFC 4594).
    fn dscp(self) -> &'static str {
        match self {
            Class::Voice => "ef",
            Class::Video => "af41",
            Class::Bulk => "cs1",
        }
    }
}

/// What a priority line matches: one device's traffic out, or a door.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Matches {
    Device(Ipv4Addr),
    Door(Protocol, Ports),
}

/// `voice udp 3478-3481`, `bulk 10.77.0.60`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PriorityRule {
    pub class: Class,
    pub matches: Matches,
}

impl PriorityRule {
    pub fn parse(line: &str) -> Result<PriorityRule, String> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let matches = match words.as_slice() {
            [_, device] => {
                let device: Ipv4Addr = device.parse().map_err(|_| format!("\"{device}\" is not an IPv4 address."))?;
                if !address_plan::is_private_v4(device.into()) {
                    return Err(format!("{device} is not a home address."));
                }
                Matches::Device(device)
            }
            [_, protocol, ports] => Matches::Door(Protocol::parse(protocol)?, Ports::parse(ports)?),
            _ => return Err("Write a class and a device or a door: voice udp 3478-3481, or bulk 10.77.0.60.".into()),
        };
        Ok(PriorityRule { class: Class::parse(words[0])?, matches })
    }
}

impl std::fmt::Display for PriorityRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.matches {
            Matches::Device(device) => write!(f, "{} {device}", self.class.word()),
            Matches::Door(protocol, ports) => write!(f, "{} {} {ports}", self.class.word(), protocol.word()),
        }
    }
}

impl TryFrom<String> for PriorityRule {
    type Error = String;
    fn try_from(text: String) -> Result<PriorityRule, String> {
        PriorityRule::parse(&text)
    }
}

impl From<PriorityRule> for String {
    fn from(rule: PriorityRule) -> String {
        rule.to_string()
    }
}

/// The lists' checks, the same for both ways.
pub fn check(s: &Settings) -> Vec<Problem> {
    let slowest = s.tuning.get(&SLOWEST);
    let mut problems = Vec::new();
    for limit in &s.limits {
        for kbit in [limit.download_kbit, limit.upload_kbit] {
            if kbit != 0 && i64::from(kbit) < slowest {
                problems.push(Problem::about(
                    "limits",
                    format!("{}: a limit must be 0 (none) or at least {slowest} kbit/s (Slowest speed allowed).", limit.device),
                ));
            }
        }
        if s.limits.iter().filter(|other| other.device == limit.device).count() > 1 {
            problems.push(Problem::about("limits", format!("{} is listed twice.", limit.device)));
        }
    }
    problems
}

/// The table's body: one forward chain, policy accept (it only limits and
/// labels; it lets everything else pass).
pub fn body(s: &Settings) -> String {
    let mut chain = NewChain::new("shape", "type filter hook forward priority mangle; policy accept");
    for limit in &s.limits {
        let device = limit.device;
        for (kbit, side, way) in [(limit.download_kbit, "daddr", "to"), (limit.upload_kbit, "saddr", "from")] {
            if kbit == 0 {
                continue;
            }
            let rate = u64::from(kbit) * 1000 / 8;
            let burst = (rate * BURST_MS / 1000).max(BURST_LEAST);
            chain.rule(
                &format!("ip {side} {device} limit rate over {rate} bytes/second burst {burst} bytes drop"),
                &format!("at most {kbit} kbit/s {way} {device}"),
            );
        }
    }
    for rule in &s.priorities {
        let (class, dscp) = (rule.class.word(), rule.class.dscp());
        match &rule.matches {
            Matches::Device(device) => {
                chain.rule(&format!("ip saddr {device} ip dscp set {dscp}"), &format!("{class}: what {device} sends"))
            }
            Matches::Door(protocol, ports) => {
                let door = protocol.nft_dport(*ports);
                chain.rule(&format!("meta nfproto ipv4 {door} ip dscp set {dscp}"), &format!("{class}: {} {ports} out", protocol.word()));
                chain.rule(
                    &format!("meta nfproto ipv6 {door} ip6 dscp set {dscp}"),
                    &format!("{class}: {} {ports} out, IPv6", protocol.word()),
                );
            }
        }
    }
    chain.text()
}

/// Does the table need to be there, or be removed?
pub fn wanted(s: &Settings) -> bool {
    !s.limits.is_empty() || !s.priorities.is_empty()
}

/// Why the table cannot be planned now: only asked when it would change.
pub fn problems(s: &Settings, state: &TableState) -> Vec<Problem> {
    if wanted(s) || state.running() {
        nft::plan_problems(&TABLE, state)
    } else {
        Vec::new()
    }
}

/// The steps that make the table what the settings say.
pub fn steps(s: &Settings, state: &TableState) -> Vec<Step> {
    if wanted(s) {
        let text = nft::table_text(&TABLE, "Traffic shaping", &body(s));
        let notice = "Nobody is cut off. A device over its limit slows down; marked traffic goes in its class's queue.";
        nft::plan_load(&TABLE, state, &text, "Load the per-device limits and priority marks", notice).steps
    } else {
        nft::plan_unload(&TABLE, state, "Remove the per-device limits and priority marks", "Every device may use the whole line again.")
            .steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_limit_is_an_address_and_two_speeds() {
        let limit = DeviceLimit::parse("10.77.0.50 20000 5000").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(limit.to_string(), "10.77.0.50 20000 5000");
        assert!(DeviceLimit::parse("10.77.0.50 0 0").is_err(), "at least one limit");
        assert!(DeviceLimit::parse("8.8.8.8 1000 1000").is_err(), "a home address");
        assert!(DeviceLimit::parse("10.77.0.50 fast 1000").is_err());
    }

    #[test]
    fn a_priority_line_is_a_class_and_a_device_or_a_door() {
        assert_eq!(PriorityRule::parse("voice udp 3478-3481").map(|r| r.to_string()), Ok("voice udp 3478-3481".into()));
        assert_eq!(PriorityRule::parse("bulk 10.77.0.60").map(|r| r.to_string()), Ok("bulk 10.77.0.60".into()));
        assert!(PriorityRule::parse("urgent tcp 443").is_err());
        assert!(PriorityRule::parse("voice tcp 0").is_err());
    }

    #[test]
    fn limits_police_each_direction_and_marks_set_dscp_never_a_packet_mark() {
        let s = Settings {
            limits: vec![DeviceLimit::parse("10.77.0.50 20000 0").unwrap_or_else(|e| panic!("{e}"))],
            priorities: vec![
                PriorityRule::parse("voice udp 3478-3481").unwrap_or_else(|e| panic!("{e}")),
                PriorityRule::parse("bulk 10.77.0.60").unwrap_or_else(|e| panic!("{e}")),
            ],
            ..Settings::default()
        };
        let text = body(&s);
        assert!(text.contains("type filter hook forward priority mangle; policy accept"));
        assert!(text.contains("ip daddr 10.77.0.50 limit rate over 2500000 bytes/second burst 250000 bytes drop"), "{text}");
        assert!(!text.contains("ip saddr 10.77.0.50"), "no upload cap was asked");
        assert!(text.contains("meta nfproto ipv4 udp dport 3478-3481 ip dscp set ef"));
        assert!(text.contains("meta nfproto ipv6 udp dport 3478-3481 ip6 dscp set ef"));
        assert!(text.contains("ip saddr 10.77.0.60 ip dscp set cs1"));
        assert!(!text.contains("mark set"), "DSCP only, never a packet mark");
    }
}
