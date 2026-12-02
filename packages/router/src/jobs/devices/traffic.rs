//! What each device on the Wi-Fi got and sent, how fast now, and when the
//! access point last heard it.
//!
//! In plain words: the access point counts every byte it hands to a phone
//! and every byte it gets from it, from the moment the phone joined. Two
//! counts a little apart give the speed: the bytes between them over the
//! seconds between them. The seconds come from the same list (how long the
//! phone has been joined), so the router's clock is never asked, and an
//! answer read twice gives no made-up speed.
//!
//! These counts need no root: anyone may ask the access point for its
//! list (`iw dev <ap> station dump`), which this job already reads for the
//! signal. Devices on a cable have no such list; the Usage page counts
//! every device, on a cable too, when its counting table is loaded.
//!
//! Expert terms: nl80211 station info (`tx bytes`, `rx bytes`, `connected
//! time`, `inactive time`); throughput as the difference of two counter
//! samples (as `bmon` or `vnstat --live` do).

use wick_core::{Metric, Node, Reading};

use super::{Device, Seen};

/// Bits in a byte, for a speed in bit/s.
const BITS_PER_BYTE: u64 = 8;

/// What the access point counted for one device since it joined.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counted {
    /// Bytes the access point handed to the device (its download).
    pub got: u64,
    /// Bytes the access point got from the device (its upload).
    pub sent: u64,
}

/// How fast a device is downloading and uploading now, in bit/s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rate {
    pub down: u64,
    pub up: u64,
}

/// Each device's speed from the look before and this one, by hardware
/// address: the bytes between the two counts over the joined seconds
/// between them. The same count again (an answer reused) keeps the speed
/// it had; a device that joined again (its seconds went back) has none
/// until the next look.
pub fn carry(before: &Seen, now: &mut Seen) {
    for device in &mut now.devices {
        let Some(earlier) = before.devices.iter().find(|d| d.mac == device.mac) else { continue };
        device.rate = rate(earlier, device);
    }
}

fn rate(earlier: &Device, now: &Device) -> Option<Rate> {
    let (Some(was), Some(is)) = (earlier.counted, now.counted) else { return None };
    let (Some(then), Some(seconds)) = (earlier.connected_seconds, now.connected_seconds) else { return None };
    let between = seconds.checked_sub(then)?;
    if between == 0 {
        return (was == is).then_some(earlier.rate).flatten();
    }
    let down = is.got.checked_sub(was.got)?;
    let up = is.sent.checked_sub(was.sent)?;
    Some(Rate { down: down.saturating_mul(BITS_PER_BYTE) / between, up: up.saturating_mul(BITS_PER_BYTE) / between })
}

/// Every Wi-Fi device's counts added up, and their speeds when any has one.
fn house(seen: &Seen) -> (Counted, Option<Rate>) {
    let mut total = Counted::default();
    let mut speed: Option<Rate> = None;
    for device in &seen.devices {
        if let Some(counted) = device.counted {
            total.got = total.got.saturating_add(counted.got);
            total.sent = total.sent.saturating_add(counted.sent);
        }
        if let Some(rate) = device.rate {
            let sum = speed.get_or_insert_with(Rate::default);
            sum.down = sum.down.saturating_add(rate.down);
            sum.up = sum.up.saturating_add(rate.up);
        }
    }
    (total, speed)
}

/// Why a speed is not known yet.
const NO_RATE_YET: &str = "a speed needs two looks of the access point's list; the next look has one";

/// The house's numbers: what the Wi-Fi devices got and sent, and how fast.
pub fn metrics(seen: &Seen) -> Vec<Metric> {
    let (total, speed) = house(seen);
    let per_second = |pick: fn(&Rate) -> u64| match &speed {
        Some(rate) => Reading::BitsPerSecond(pick(rate)),
        None => Reading::Unknown(NO_RATE_YET.into()),
    };
    vec![
        Metric::new("house_down", "Got by the Wi-Fi devices", "sum of station tx bytes since each joined", Reading::Bytes(total.got)),
        Metric::new("house_up", "Sent by the Wi-Fi devices", "sum of station rx bytes since each joined", Reading::Bytes(total.sent)),
        Metric::new("house_down_rate", "Download now", "sum of station tx throughput", per_second(|r| r.down)),
        Metric::new("house_up_rate", "Upload now", "sum of station rx throughput", per_second(|r| r.up)),
    ]
}

/// The line under the table: the house's totals in words.
pub fn house_line(seen: &Seen) -> Option<Node<wick_core::Action>> {
    if !seen.devices.iter().any(|d| d.counted.is_some()) {
        return None;
    }
    let (total, speed) = house(seen);
    let now = match speed {
        Some(rate) => format!("now {} down, {} up", Reading::BitsPerSecond(rate.down).text(), Reading::BitsPerSecond(rate.up).text()),
        None => "the speed shows from the next look".into(),
    };
    Some(Node::body(format!(
        "The whole house on the Wi-Fi: got {}, sent {}; {now}. Devices on a cable are counted on the Usage page, when it counts each device.",
        Reading::Bytes(total.got).text(),
        Reading::Bytes(total.sent).text()
    )))
}

/// A device's cells: got / sent, the speed now, how long it has been
/// joined, and when the access point last heard it.
pub fn cells(d: &Device) -> [Node<wick_core::Action>; 4] {
    let dash = || Node::muted("-");
    let counted = match d.counted {
        Some(c) => Node::body(format!("{} / {}", Reading::Bytes(c.got).text(), Reading::Bytes(c.sent).text())),
        None => dash(),
    };
    let rate = match d.rate {
        Some(r) => Node::body(format!("{} / {}", Reading::BitsPerSecond(r.down).text(), Reading::BitsPerSecond(r.up).text())),
        None => dash(),
    };
    let joined = d.connected_seconds.map_or_else(dash, |s| Node::body(Reading::Seconds(s).text()));
    let heard = match (d.inactive_ms, d.neighbour_state.as_deref()) {
        (Some(ms), _) => Node::body(format!("{} ago", Reading::Seconds(ms.saturating_add(500) / 1000).text())),
        (None, Some("REACHABLE")) => Node::body("answering now"),
        (None, Some("STALE" | "DELAY" | "PROBE")) => Node::muted("a while ago"),
        _ => dash(),
    };
    [counted, rate, joined, heard]
}
