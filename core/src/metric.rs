//! A metric: one number a job measures now, in plain words and expert terms.
//!
//! A router is full of numbers worth watching: how many devices joined the
//! Wi-Fi, how loud the radio next door is, how many bytes went out today, how
//! many names the ad block turned away. Each job knows its own numbers. A
//! [`Metric`] is one of them, named twice (plain words for a child, the expert
//! term for an engineer), with a [`Reading`] that carries its unit, so every
//! page, the concepts list and an agent asking through MCP show the same
//! number the same way.
//!
//! A number the job could not read is [`Reading::Unknown`] with the reason,
//! never a zero: a page must not draw a conclusion from a source it could not
//! read (docs/judging round2-board.md, BD-05).
//!
//! Expert terms: gauge (a value now) and counter (a total that only grows),
//! SI prefixes (k = 1000, M = 1000 k; this file never uses 1024), dBm
//! (decibels relative to one milliwatt).

use serde::{Deserialize, Serialize};

/// One number a job measures now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Metric {
    /// A stable key, the same on every page and in MCP (`devices_joined`).
    pub id: String,
    /// Plain words a child can read ("Devices on the Wi-Fi").
    pub plain: String,
    /// The expert term ("associated stations").
    pub term: String,
    /// The value with its unit.
    pub reading: Reading,
}

impl Metric {
    /// A metric from its key, its two names and its reading.
    pub fn new(id: &str, plain: &str, term: &str, reading: Reading) -> Metric {
        Metric { id: id.to_string(), plain: plain.to_string(), term: term.to_string(), reading }
    }
}

/// A value and its unit. Whole numbers only, so a reading compares and
/// stores exactly; a share is kept in tenths of a percent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "unit", content = "value", rename_all = "snake_case")]
pub enum Reading {
    /// How many of something (devices, rules, names turned away).
    Count(u64),
    /// An amount of data, in bytes.
    Bytes(u64),
    /// A speed, in bits per second.
    BitsPerSecond(u64),
    /// A share, in tenths of a percent (`425` is 42.5 %).
    PerMille(u16),
    /// A radio strength, in dBm (`-41` is strong, `-85` is weak).
    Dbm(i32),
    /// A very short time, in microseconds (how long wickd took to answer:
    /// most answers take well under a millisecond).
    Microseconds(u64),
    /// A short time, in milliseconds (how long an answer took).
    Milliseconds(u64),
    /// A longer time, in seconds (how long something has been up).
    Seconds(u64),
    /// A radio frequency, in megahertz (`5745` is Wi-Fi channel 149).
    Megahertz(u32),
    /// A temperature, in thousandths of a degree Celsius, as Linux counts
    /// it (`48312` is 48.3 °C; the thermal zones' `temp`).
    MilliCelsius(i32),
    /// A state in words ("on", "synced"), and whether it is good news.
    State { words: String, good: Option<bool> },
    /// Not known, and why (the source needs root, the program is missing).
    Unknown(String),
}

impl Reading {
    /// The value as a person reads it: "12.3 MB", "-41 dBm", "42.5 %".
    pub fn text(&self) -> String {
        match self {
            Reading::Count(n) => n.to_string(),
            Reading::Bytes(n) => scaled(*n, "B"),
            Reading::BitsPerSecond(n) => scaled(*n, "bit/s"),
            Reading::PerMille(n) => format!("{}.{} %", n / 10, n % 10),
            Reading::Dbm(n) => format!("{n} dBm"),
            Reading::Microseconds(n) => short_time(*n),
            Reading::Milliseconds(n) => format!("{n} ms"),
            Reading::Seconds(n) => longer_time(*n),
            Reading::Megahertz(n) => format!("{n} MHz"),
            Reading::MilliCelsius(n) => celsius(*n),
            Reading::State { words, .. } => words.clone(),
            Reading::Unknown(why) => format!("not known: {why}"),
        }
    }
}

/// A very short time in milliseconds, with as many decimals as say
/// something: "0.12 ms", "4.07 ms", "38.4 ms", "250 ms". Under 10
/// microseconds it is "under 0.01 ms", never a zero.
fn short_time(micros: u64) -> String {
    match micros {
        0..10 => "under 0.01 ms".to_string(),
        10..10_000 => format!("{}.{:02} ms", micros / 1000, micros % 1000 / 10),
        10_000..100_000 => format!("{}.{} ms", micros / 1000, micros % 1000 / 100),
        _ => format!("{} ms", micros / 1000),
    }
}

/// A longer time the way a person says it, the two largest units first, with
/// the exact seconds after for an expert: "21 h 3 min (75816 s)". Under a
/// minute it is just the seconds: "45 s".
fn longer_time(seconds: u64) -> String {
    const UNITS: [(u64, &str); 4] = [(86_400, "d"), (3_600, "h"), (60, "min"), (1, "s")];
    if seconds < 60 {
        return format!("{seconds} s");
    }
    let mut left = seconds;
    let mut parts = Vec::new();
    for (size, name) in UNITS {
        let whole = left / size;
        left %= size;
        if whole > 0 || !parts.is_empty() {
            parts.push(format!("{whole} {name}"));
        }
        if parts.len() == 2 {
            break;
        }
    }
    let said: Vec<String> = parts.into_iter().filter(|p| !p.starts_with("0 ")).collect();
    format!("{} ({seconds} s)", said.join(" "))
}

/// Thousandths of a degree as a person says it, to one decimal, cut not
/// rounded: `48312` is "48.3 °C", `-5500` is "-5.5 °C".
fn celsius(milli: i32) -> String {
    let tenths = milli.unsigned_abs() / 100;
    let sign = if milli < 0 && tenths > 0 { "-" } else { "" };
    format!("{sign}{}.{} °C", tenths / 10, tenths % 10)
}

/// A whole number of some unit with an SI prefix and one decimal:
/// `12_345_678` bytes is "12.3 MB". Below 1000 the number is shown as is.
fn scaled(n: u64, unit: &str) -> String {
    const STEP: u64 = 1000;
    const PREFIXES: [&str; 6] = ["k", "M", "G", "T", "P", "E"];
    if n < STEP {
        return format!("{n} {unit}");
    }
    let mut whole = n;
    let mut prefix = 0;
    while whole >= STEP * STEP && prefix + 1 < PREFIXES.len() {
        whole /= STEP;
        prefix += 1;
    }
    let tenths = whole * 10 / STEP;
    format!("{}.{} {}{unit}", tenths / 10, tenths % 10, PREFIXES[prefix])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readings_read_the_way_a_person_says_them() {
        assert_eq!(Reading::Count(3).text(), "3");
        assert_eq!(Reading::Bytes(999).text(), "999 B");
        assert_eq!(Reading::Bytes(12_345_678).text(), "12.3 MB");
        assert_eq!(Reading::BitsPerSecond(1_500_000_000).text(), "1.5 Gbit/s");
        assert_eq!(Reading::PerMille(425).text(), "42.5 %");
        assert_eq!(Reading::Dbm(-41).text(), "-41 dBm");
        assert_eq!(Reading::Megahertz(5745).text(), "5745 MHz");
        assert_eq!(Reading::MilliCelsius(48_312).text(), "48.3 °C");
        assert_eq!(Reading::MilliCelsius(-5_500).text(), "-5.5 °C");
        assert_eq!(Reading::MilliCelsius(-50).text(), "0.0 °C", "no minus on a zero");
        assert_eq!(Reading::Seconds(45).text(), "45 s");
        assert_eq!(Reading::Seconds(75_816).text(), "21 h 3 min (75816 s)");
        assert_eq!(Reading::Seconds(3_600).text(), "1 h (3600 s)");
        assert_eq!(Reading::Seconds(432_000).text(), "5 d (432000 s)");
        assert_eq!(Reading::Seconds(90_061).text(), "1 d 1 h (90061 s)");
        assert_eq!(Reading::Unknown("it needs root".into()).text(), "not known: it needs root");
        assert_eq!(Reading::Microseconds(120).text(), "0.12 ms", "RUN-6: an answer under 1 ms is not shown as 1 ms");
        assert_eq!(Reading::Microseconds(4_071).text(), "4.07 ms");
        assert_eq!(Reading::Microseconds(38_450).text(), "38.4 ms");
        assert_eq!(Reading::Microseconds(250_000).text(), "250 ms");
        assert_eq!(Reading::Microseconds(3).text(), "under 0.01 ms", "never a zero");
    }

    #[test]
    fn a_metric_keeps_both_names_and_its_reading() {
        let m = Metric::new("devices_joined", "Devices on the Wi-Fi", "associated stations", Reading::Count(2));
        assert_eq!((m.id.as_str(), m.plain.as_str(), m.term.as_str()), ("devices_joined", "Devices on the Wi-Fi", "associated stations"));
        assert_eq!(m.reading, Reading::Count(2));
    }
}
